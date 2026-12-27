//! 对捕获操作系统线程的栈回溯（stack backtrace）的支持
//!
//! 这个模块包含了必要的支持，用来从操作系统线程自身捕获它的栈回溯。
//! [`Backtrace`] 类型支持捕获栈跟踪，方式是使用
//! [`Backtrace::capture`] 和
//! [`Backtrace::force_capture`] 函数。
//!
//! 回溯通常很适合附加到错误上（例如实现了
//! [`std::error::Error`](crate::error::Error) 的类型），用来得到错误
//! 产生地点的因果链。
//!
//! ## <a id="accuracy"></a>准确性
//!
//! 回溯会尽量做到准确，但不保证
//! 回溯完全准确。指令指针、
//! 符号名、文件名、行号等在被报告时都可能是错的。
//! 准确性是尽力而为的，不过，欢迎随时提交 bug
//! 报告，指出可以改进的地方！
//!
//! 在大多数平台上，要得到带文件名/行号的回溯，要求
//! 程序编译时带有调试信息。没有调试信息，
//! 就不会报告文件名/行号。
//!
//! ## <a id="platform-support"></a>平台支持
//!
//! 并非 std 能编译运行的所有平台都支持捕获回溯。有些
//! 平台在捕获回溯时只是什么都不做。要检查某个
//! 平台是否支持捕获回溯，你可以查看
//! [`Backtrace::status`] 返回的 [`BacktraceStatus`] 枚举。
//!
//! 和上面说的准确性一样，平台支持也是尽力而为的。
//! 有时某些库在运行时可能不可用，或者出了
//! 某些问题，导致回溯没有被捕获。不过，对于
//! 无法捕获回溯的平台，欢迎随时报告问题！
//!
//! ## <a id="environment-variables"></a>环境变量
//!
//! [`Backtrace::capture`] 函数在默认情况下可能并不会真的捕获回溯。
//! 它的行为由两个环境变量控制：
//!
//! * `RUST_LIB_BACKTRACE` - 如果把它设为 `0`，那么 [`Backtrace::capture`]
//!   永远不会捕获回溯。设置成其他任何值都会启用
//!   [`Backtrace::capture`]。
//!
//! * `RUST_BACKTRACE` - 如果没有设置 `RUST_LIB_BACKTRACE`，那么就会
//!   按照和 `RUST_LIB_BACKTRACE` 相同的规则来查看这个变量。
//!
//! * 如果上面两个环境变量都没有设置，那么 [`Backtrace::capture`] 就
//!   会被禁用。
//!
//! 捕获回溯可能是一个相当昂贵的运行时操作，所以
//! 这些环境变量让你可以强制关掉这个运行时
//! 性能损失，或者只在某些程序里选择性地启用它。
//!
//! 注意，[`Backtrace::force_capture`] 函数可以用来忽略
//! 这些环境变量。还要注意，环境变量的状态
//! 会在第一次调用 [`Backtrace::capture`] 时被缓存，所以在那之后修改
//! `RUST_LIB_BACKTRACE` 或 `RUST_BACKTRACE` 并不会改变
//! 捕获回溯的方式。

#![stable(feature = "backtrace", since = "1.65.0")]

#[cfg(test)]
mod tests;

// NB: A note on resolution of a backtrace:
//
// Backtraces primarily happen in two steps, one is where we actually capture
// the stack backtrace, giving us a list of instruction pointers corresponding
// to stack frames. Next we take these instruction pointers and, one-by-one,
// turn them into a human readable name (like `main`).
//
// The first phase can be somewhat expensive (walking the stack), especially
// on MSVC where debug information is consulted to return inline frames each as
// their own frame. The second phase, however, is almost always extremely
// expensive (on the order of milliseconds sometimes) when it's consulting debug
// information.
//
// We attempt to amortize this cost as much as possible by delaying resolution
// of an address to a human readable name for as long as possible. When
// `Backtrace::create` is called to capture a backtrace it doesn't actually
// perform any symbol resolution, but rather we lazily resolve symbols only just
// before they're needed for printing. This way we can make capturing a
// backtrace and throwing it away much cheaper, but actually printing a
// backtrace is still basically the same cost.
//
// This strategy comes at the cost of some synchronization required inside of a
// `Backtrace`, but that's a relatively small price to pay relative to capturing
// a backtrace or actually symbolizing it.

use crate::backtrace_rs::{self, BytesOrWideString};
use crate::ffi::c_void;
use crate::panic::UnwindSafe;
use crate::sync::LazyLock;
use crate::sync::atomic::Ordering::Relaxed;
use crate::sync::atomic::{Atomic, AtomicU8};
use crate::sys::backtrace::{lock, output_filename, set_image_base};
use crate::{env, fmt};

/// 一个捕获到的操作系统线程栈回溯。
///
/// 这个类型表示某个操作系统线程在一个
/// 先前的时刻被捕获的栈回溯。在某些情况下，`Backtrace` 类型可能
/// 由于配置的原因在内部是空的。更多信息请参阅
/// [`Backtrace::capture`]。
///
/// # <a id="examples"></a>示例
///
/// 把回溯保存在一个错误里：
///
/// ```
/// use std::backtrace::Backtrace;
///
/// struct ParseError {
///     line: usize,
///     backtrace: Backtrace,
/// }
///
/// impl ParseError {
///     fn new(line: usize) -> Self {
///         let backtrace = Backtrace::capture();
///         Self { line, backtrace }
///     }
/// }
///
/// let error = ParseError::new(7);
/// eprintln!("error on line {}", error.line);
/// eprintln!("{}", error.backtrace);
/// ```
#[stable(feature = "backtrace", since = "1.65.0")]
#[must_use]
pub struct Backtrace {
    inner: Inner,
}

/// 回溯的当前状态，表明它是被捕获了，还是
/// 因为别的原因而是空的。
#[stable(feature = "backtrace", since = "1.65.0")]
#[non_exhaustive]
#[derive(Debug, PartialEq, Eq)]
pub enum BacktraceStatus {
    /// 不支持捕获回溯，很可能是因为当前平台
    /// 没有实现它。
    #[stable(feature = "backtrace", since = "1.65.0")]
    Unsupported,
    /// 捕获回溯已经通过下面两个环境变量之一
    /// （`RUST_LIB_BACKTRACE` 或 `RUST_BACKTRACE`）被禁用了。
    #[stable(feature = "backtrace", since = "1.65.0")]
    Disabled,
    /// 已经捕获到一个回溯，渲染时 [`Backtrace`] 应该会打印出
    /// 合理的信息。
    #[stable(feature = "backtrace", since = "1.65.0")]
    Captured,
}

enum Inner {
    Unsupported,
    Disabled,
    Captured(LazyLock<Capture, LazyResolve>),
}

struct Capture {
    actual_start: usize,
    frames: Vec<BacktraceFrame>,
}

fn _assert_send_sync() {
    fn _assert<T: Send + Sync>() {}
    _assert::<Backtrace>();
}

/// 回溯中的单个栈帧。
#[unstable(feature = "backtrace_frames", issue = "79676")]
pub struct BacktraceFrame {
    frame: RawFrame,
    symbols: Vec<BacktraceSymbol>,
}

#[derive(Debug)]
enum RawFrame {
    Actual(backtrace_rs::Frame),
    #[cfg(test)]
    Fake,
}

struct BacktraceSymbol {
    name: Option<Vec<u8>>,
    filename: Option<BytesOrWide>,
    lineno: Option<u32>,
    colno: Option<u32>,
}

enum BytesOrWide {
    Bytes(Vec<u8>),
    Wide(Vec<u16>),
}

#[stable(feature = "backtrace", since = "1.65.0")]
impl fmt::Debug for Backtrace {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        let capture = match &self.inner {
            Inner::Unsupported => return fmt.write_str("<unsupported>"),
            Inner::Disabled => return fmt.write_str("<disabled>"),
            Inner::Captured(c) => &**c,
        };

        let frames = &capture.frames[capture.actual_start..];

        write!(fmt, "Backtrace ")?;

        let mut dbg = fmt.debug_list();

        for frame in frames {
            if frame.frame.ip().is_null() {
                continue;
            }

            dbg.entries(&frame.symbols);
        }

        dbg.finish()
    }
}

#[unstable(feature = "backtrace_frames", issue = "79676")]
impl fmt::Debug for BacktraceFrame {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut dbg = fmt.debug_list();
        dbg.entries(&self.symbols);
        dbg.finish()
    }
}

impl fmt::Debug for BacktraceSymbol {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        // FIXME: improve formatting: https://github.com/rust-lang/rust/issues/65280
        // FIXME: Also, include column numbers into the debug format as Display already has them.
        // Until there are stable per-frame accessors, the format shouldn't be changed:
        // https://github.com/rust-lang/rust/issues/65280#issuecomment-638966585
        write!(fmt, "{{ ")?;

        if let Some(fn_name) = self.name.as_ref().map(|b| backtrace_rs::SymbolName::new(b)) {
            write!(fmt, "fn: \"{:#}\"", fn_name)?;
        } else {
            write!(fmt, "fn: <unknown>")?;
        }

        if let Some(fname) = self.filename.as_ref() {
            write!(fmt, ", file: \"{:?}\"", fname)?;
        }

        if let Some(line) = self.lineno {
            write!(fmt, ", line: {:?}", line)?;
        }

        write!(fmt, " }}")
    }
}

impl fmt::Debug for BytesOrWide {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        output_filename(
            fmt,
            match self {
                BytesOrWide::Bytes(w) => BytesOrWideString::Bytes(w),
                BytesOrWide::Wide(w) => BytesOrWideString::Wide(w),
            },
            backtrace_rs::PrintFmt::Short,
            crate::env::current_dir().as_ref().ok(),
        )
    }
}

impl Backtrace {
    /// 返回回溯捕获是否通过环境
    /// 变量启用了。
    fn enabled() -> bool {
        // Cache the result of reading the environment variables to make
        // backtrace captures speedy, because otherwise reading environment
        // variables every time can be somewhat slow.
        static ENABLED: Atomic<u8> = AtomicU8::new(0);
        match ENABLED.load(Relaxed) {
            0 => {}
            1 => return false,
            _ => return true,
        }
        let enabled = match env::var("RUST_LIB_BACKTRACE") {
            Ok(s) => s != "0",
            Err(_) => match env::var("RUST_BACKTRACE") {
                Ok(s) => s != "0",
                Err(_) => false,
            },
        };
        ENABLED.store(enabled as u8 + 1, Relaxed);
        enabled
    }

    /// 捕获当前线程的栈回溯。
    ///
    /// 这个函数会捕获当前正在执行的操作系统线程的栈回溯，
    /// 返回一个 `Backtrace` 类型，之后可以用它来打印
    /// 整个栈跟踪，或者把它渲染成字符串。
    ///
    /// 如果 `RUST_BACKTRACE` 和
    /// `RUST_LIB_BACKTRACE` 这两个回溯变量都没有设置，这个函数就什么也不做。如果
    /// 任何一个环境变量被设置并启用了，这个函数就会真的
    /// 捕获回溯。捕获回溯可能既耗内存
    /// 又慢，所以这些环境变量让你可以放心地使用
    /// `Backtrace::capture`，只有在环境
    /// 变量被设置时才会变慢。
    ///
    /// 要不管环境变量如何都强制捕获回溯，请使用
    /// [`Backtrace::force_capture`] 函数。
    #[stable(feature = "backtrace", since = "1.65.0")]
    #[inline(never)] // want to make sure there's a frame here to remove
    pub fn capture() -> Backtrace {
        if !Backtrace::enabled() {
            return Backtrace { inner: Inner::Disabled };
        }
        Backtrace::create(Backtrace::capture as fn() -> Backtrace as usize)
    }

    /// 强制捕获一个完整的回溯，不管环境变量的
    /// 配置如何。
    ///
    /// 这个函数的行为和 [`capture`](Self::capture) 相同，只不过
    /// 它会忽略 `RUST_BACKTRACE` 和 `RUST_LIB_BACKTRACE`
    /// 环境变量的值，总是会捕获回溯。
    ///
    /// 注意，在一些平台上捕获回溯可能是一个昂贵的操作，所以在
    /// 性能敏感的代码部分
    /// 应该谨慎使用它。
    #[stable(feature = "backtrace", since = "1.65.0")]
    #[inline(never)] // want to make sure there's a frame here to remove
    pub fn force_capture() -> Backtrace {
        Backtrace::create(Backtrace::force_capture as fn() -> Backtrace as usize)
    }

    /// 返回一个空的回溯，其状态为
    /// [`BacktraceStatus::Disabled`]，不管环境变量的
    /// 配置如何。
    #[stable(feature = "backtrace", since = "1.65.0")]
    #[rustc_const_stable(feature = "backtrace", since = "1.65.0")]
    pub const fn disabled() -> Backtrace {
        Backtrace { inner: Inner::Disabled }
    }

    // Capture a backtrace which start just before the function addressed by
    // `ip`
    fn create(ip: usize) -> Backtrace {
        let _lock = lock();
        let mut frames = Vec::new();
        let mut actual_start = None;
        set_image_base();
        unsafe {
            backtrace_rs::trace_unsynchronized(|frame| {
                frames.push(BacktraceFrame {
                    frame: RawFrame::Actual(frame.clone()),
                    symbols: Vec::new(),
                });
                if frame.symbol_address().addr() == ip && actual_start.is_none() {
                    actual_start = Some(frames.len());
                }
                true
            });
        }

        // If no frames came out assume that this is an unsupported platform
        // since `backtrace` doesn't provide a way of learning this right now,
        // and this should be a good enough approximation.
        let inner = if frames.is_empty() {
            Inner::Unsupported
        } else {
            Inner::Captured(LazyLock::new(lazy_resolve(Capture {
                actual_start: actual_start.unwrap_or(0),
                frames,
            })))
        };

        Backtrace { inner }
    }

    /// 返回这个回溯的状态，表明这个回溯
    /// 请求是不受支持的、被禁用的，还是真的捕获到了
    /// 栈跟踪。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 只有在捕获到了回溯时才打印它：
    ///
    /// ```
    /// use std::backtrace::{Backtrace, BacktraceStatus};
    ///
    /// let trace = Backtrace::capture();
    /// if trace.status() == BacktraceStatus::Captured {
    ///     eprintln!("{trace}");
    /// }
    /// ```
    #[stable(feature = "backtrace", since = "1.65.0")]
    #[must_use]
    pub fn status(&self) -> BacktraceStatus {
        match self.inner {
            Inner::Unsupported => BacktraceStatus::Unsupported,
            Inner::Disabled => BacktraceStatus::Disabled,
            Inner::Captured(_) => BacktraceStatus::Captured,
        }
    }
}

impl<'a> Backtrace {
    /// 返回一个由回溯的各个栈帧组成的切片。
    #[must_use]
    #[unstable(feature = "backtrace_frames", issue = "79676")]
    pub fn frames(&'a self) -> &'a [BacktraceFrame] {
        if let Inner::Captured(c) = &self.inner { &c.frames } else { &[] }
    }
}

#[stable(feature = "backtrace", since = "1.65.0")]
impl fmt::Display for Backtrace {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        let capture = match &self.inner {
            Inner::Unsupported => return fmt.write_str("unsupported backtrace"),
            Inner::Disabled => return fmt.write_str("disabled backtrace"),
            Inner::Captured(c) => &**c,
        };

        let full = fmt.alternate();
        let (frames, style) = if full {
            (&capture.frames[..], backtrace_rs::PrintFmt::Full)
        } else {
            (&capture.frames[capture.actual_start..], backtrace_rs::PrintFmt::Short)
        };

        // When printing paths we try to strip the cwd if it exists, otherwise
        // we just print the path as-is. Note that we also only do this for the
        // short format, because if it's full we presumably want to print
        // everything.
        let cwd = crate::env::current_dir();
        let mut print_path = move |fmt: &mut fmt::Formatter<'_>, path: BytesOrWideString<'_>| {
            output_filename(fmt, path, style, cwd.as_ref().ok())
        };

        let mut f = backtrace_rs::BacktraceFmt::new(fmt, style, &mut print_path);
        f.add_context()?;
        for frame in frames {
            if frame.symbols.is_empty() {
                f.frame().print_raw(frame.frame.ip(), None, None, None)?;
            } else {
                for symbol in frame.symbols.iter() {
                    f.frame().print_raw_with_column(
                        frame.frame.ip(),
                        symbol.name.as_ref().map(|b| backtrace_rs::SymbolName::new(b)),
                        symbol.filename.as_ref().map(|b| match b {
                            BytesOrWide::Bytes(w) => BytesOrWideString::Bytes(w),
                            BytesOrWide::Wide(w) => BytesOrWideString::Wide(w),
                        }),
                        symbol.lineno,
                        symbol.colno,
                    )?;
                }
            }
        }
        f.finish()?;
        Ok(())
    }
}

mod helper {
    use super::*;
    pub(super) type LazyResolve = impl (FnOnce() -> Capture) + Send + Sync + UnwindSafe;

    #[define_opaque(LazyResolve)]
    pub(super) fn lazy_resolve(mut capture: Capture) -> LazyResolve {
        move || {
            // Use the global backtrace lock to synchronize this as it's a
            // requirement of the `backtrace` crate, and then actually resolve
            // everything.
            let _lock = lock();
            for frame in capture.frames.iter_mut() {
                let symbols = &mut frame.symbols;
                let frame = match &frame.frame {
                    RawFrame::Actual(frame) => frame,
                    #[cfg(test)]
                    RawFrame::Fake => unimplemented!(),
                };
                unsafe {
                    backtrace_rs::resolve_frame_unsynchronized(frame, |symbol| {
                        symbols.push(BacktraceSymbol {
                            name: symbol.name().map(|m| m.as_bytes().to_vec()),
                            filename: symbol.filename_raw().map(|b| match b {
                                BytesOrWideString::Bytes(b) => BytesOrWide::Bytes(b.to_owned()),
                                BytesOrWideString::Wide(b) => BytesOrWide::Wide(b.to_owned()),
                            }),
                            lineno: symbol.lineno(),
                            colno: symbol.colno(),
                        });
                    });
                }
            }

            capture
        }
    }
}
use helper::*;

impl RawFrame {
    fn ip(&self) -> *mut c_void {
        match self {
            RawFrame::Actual(frame) => frame.ip(),
            #[cfg(test)]
            RawFrame::Fake => crate::ptr::without_provenance_mut(1),
        }
    }
}
