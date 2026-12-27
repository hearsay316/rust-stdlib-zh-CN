//! 标准库中的 panic 支持。

#![stable(feature = "std_panic", since = "1.9.0")]

use crate::any::Any;
use crate::sync::atomic::{Atomic, AtomicU8, Ordering};
use crate::sync::{Condvar, Mutex, RwLock};
use crate::thread::Result;
use crate::{collections, fmt, panicking};

#[stable(feature = "panic_hooks", since = "1.10.0")]
#[deprecated(
    since = "1.82.0",
    note = "use `PanicHookInfo` instead",
    suggestion = "std::panic::PanicHookInfo"
)]
/// 一个提供关于某次 panic 的信息的结构。
///
/// `PanicInfo` 已经被改名为 [`PanicHookInfo`]，以免和
/// [`core::panic::PanicInfo`] 混淆。
pub type PanicInfo<'a> = PanicHookInfo<'a>;

/// 一个提供关于某次 panic 的信息的结构。
///
/// `PanicHookInfo` 结构会被传给由 [`set_hook`] 函数设置的 panic 钩子。
///
/// # <a id="examples"></a>示例
///
/// ```should_panic
/// use std::panic;
///
/// panic::set_hook(Box::new(|panic_info| {
///     println!("panic occurred: {panic_info}");
/// }));
///
/// panic!("critical system failure");
/// ```
///
/// [`set_hook`]: ../../std/panic/fn.set_hook.html
#[stable(feature = "panic_hook_info", since = "1.81.0")]
#[derive(Debug)]
pub struct PanicHookInfo<'a> {
    payload: &'a (dyn Any + Send),
    location: &'static Location<'static>,
    can_unwind: bool,
    force_no_backtrace: bool,
}

impl<'a> PanicHookInfo<'a> {
    #[inline]
    pub(crate) fn new(
        location: &'static Location<'static>,
        payload: &'a (dyn Any + Send),
        can_unwind: bool,
        force_no_backtrace: bool,
    ) -> Self {
        PanicHookInfo { payload, location, can_unwind, force_no_backtrace }
    }

    /// 返回和这次 panic 相关联的载荷（payload）。
    ///
    /// 它通常是（但不总是）一个 `&'static str` 或 [`String`]。
    /// 如果你只关心这样的载荷，请改用 [`payload_as_str`]。
    ///
    /// 在 Rust 2021 及以后的版本中，调用 `panic!()` 宏总会得到一个
    /// 类型为 `&'static str` 或 `String` 的 panic 载荷。
    ///
    /// 只有调用 [`panic_any`]
    /// （或者在 Rust 2018 及更早的版本中，`panic!(x)` 里的 `x` 不是字符串）
    /// 才可能得到 `&'static str` 或 `String` 之外的 panic 载荷。
    ///
    /// [`String`]: ../../std/string/struct.String.html
    /// [`payload_as_str`]: PanicHookInfo::payload_as_str
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```should_panic
    /// use std::panic;
    ///
    /// panic::set_hook(Box::new(|panic_info| {
    ///     if let Some(s) = panic_info.payload().downcast_ref::<&str>() {
    ///         println!("panic occurred: {s:?}");
    ///     } else if let Some(s) = panic_info.payload().downcast_ref::<String>() {
    ///         println!("panic occurred: {s:?}");
    ///     } else {
    ///         println!("panic occurred");
    ///     }
    /// }));
    ///
    /// panic!("Normal panic");
    /// ```
    #[must_use]
    #[inline]
    #[stable(feature = "panic_hooks", since = "1.10.0")]
    pub fn payload(&self) -> &(dyn Any + Send) {
        self.payload
    }

    /// 返回和这次 panic 相关联的载荷，如果它是一个字符串的话。
    ///
    /// 如果载荷的类型是 `&'static str` 或 `String`，就返回它。
    ///
    /// 在 Rust 2021 及以后的版本中，调用 `panic!()` 宏总会得到一个
    /// `payload_as_str` 返回 `Some` 的 panic 载荷。
    ///
    /// 只有调用 [`panic_any`]
    /// （或者在 Rust 2018 及更早的版本中，`panic!(x)` 里的 `x` 不是字符串）
    /// 才可能得到 `payload_as_str` 返回 `None` 的 panic 载荷。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```should_panic
    /// std::panic::set_hook(Box::new(|panic_info| {
    ///     if let Some(s) = panic_info.payload_as_str() {
    ///         println!("panic occurred: {s:?}");
    ///     } else {
    ///         println!("panic occurred");
    ///     }
    /// }));
    ///
    /// panic!("Normal panic");
    /// ```
    #[must_use]
    #[inline]
    #[stable(feature = "panic_payload_as_str", since = "1.91.0")]
    pub fn payload_as_str(&self) -> Option<&str> {
        if let Some(s) = self.payload.downcast_ref::<&str>() {
            Some(s)
        } else if let Some(s) = self.payload.downcast_ref::<String>() {
            Some(s)
        } else {
            None
        }
    }

    /// 返回关于 panic 起源位置的信息，
    /// 如果有的话。
    ///
    /// 这个方法目前总是返回 [`Some`]，但这一点在
    /// 未来的版本中可能会改变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```should_panic
    /// use std::panic;
    ///
    /// panic::set_hook(Box::new(|panic_info| {
    ///     if let Some(location) = panic_info.location() {
    ///         println!("panic occurred in file '{}' at line {}",
    ///             location.file(),
    ///             location.line(),
    ///         );
    ///     } else {
    ///         println!("panicked at unknown location");
    ///     }
    /// }));
    ///
    /// panic!("Normal panic");
    /// ```
    #[must_use]
    #[inline]
    #[stable(feature = "panic_hooks", since = "1.10.0")]
    pub fn location(&self) -> Option<&'static Location<'static>> {
        // NOTE: If this is changed to sometimes return None,
        // deal with that case in std::panicking::default_hook and std::panicking::panic_with_hook.
        Some(self.location)
    }

    /// 返回是否允许 panic 处理函数从
    /// 发生 panic 的地方开始展开（unwind）栈。
    ///
    /// 对于大多数种类的 panic，这都是 true，例外是
    /// 试图从 `Drop` 实现或者 ABI 不支持展开的函数中
    /// 展开出去所导致的 panic。
    ///
    /// 即使这个函数返回的是 false，panic 处理函数展开也是
    /// 安全的，不过这样做只会让 panic 处理函数
    /// 再被调用一次。
    #[must_use]
    #[inline]
    #[unstable(feature = "panic_can_unwind", issue = "92988")]
    pub fn can_unwind(&self) -> bool {
        self.can_unwind
    }

    #[unstable(
        feature = "panic_internals",
        reason = "internal details of the implementation of the `panic!` and related macros",
        issue = "none"
    )]
    #[doc(hidden)]
    #[inline]
    pub fn force_no_backtrace(&self) -> bool {
        self.force_no_backtrace
    }
}

#[stable(feature = "panic_hook_display", since = "1.26.0")]
impl fmt::Display for PanicHookInfo<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("panicked at ")?;
        self.location.fmt(formatter)?;
        if let Some(payload) = self.payload_as_str() {
            formatter.write_str(":\n")?;
            formatter.write_str(payload)?;
        }
        Ok(())
    }
}

#[doc(hidden)]
#[unstable(feature = "edition_panic", issue = "none", reason = "use panic!() instead")]
#[allow_internal_unstable(libstd_sys_internals, const_format_args, panic_internals, rt)]
#[cfg_attr(not(test), rustc_diagnostic_item = "std_panic_2015_macro")]
#[rustc_macro_transparency = "semiopaque"]
pub macro panic_2015 {
    () => ({
        $crate::rt::begin_panic("explicit panic")
    }),
    ($msg:expr $(,)?) => ({
        $crate::rt::begin_panic($msg);
    }),
    // Special-case the single-argument case for const_panic.
    ("{}", $arg:expr $(,)?) => ({
        $crate::rt::panic_display(&$arg);
    }),
    ($fmt:expr, $($arg:tt)+) => ({
        // Semicolon to prevent temporaries inside the formatting machinery from
        // being considered alive in the caller after the panic_fmt call.
        $crate::rt::panic_fmt($crate::const_format_args!($fmt, $($arg)+));
    }),
}

#[stable(feature = "panic_hooks", since = "1.10.0")]
pub use core::panic::Location;
#[doc(hidden)]
#[unstable(feature = "edition_panic", issue = "none", reason = "use panic!() instead")]
pub use core::panic::panic_2021;
#[stable(feature = "catch_unwind", since = "1.9.0")]
pub use core::panic::{AssertUnwindSafe, RefUnwindSafe, UnwindSafe};

#[unstable(feature = "panic_update_hook", issue = "92649")]
pub use crate::panicking::update_hook;
#[stable(feature = "panic_hooks", since = "1.10.0")]
pub use crate::panicking::{set_hook, take_hook};

/// 让当前线程 panic，并把给定的消息作为 panic 载荷。
///
/// 消息可以是任何（`Any + Send`）类型，不只是字符串。
///
/// 消息会被包装在一个 `Box<'static + Any + Send>` 里，之后
/// 可以用 [`PanicHookInfo::payload`] 访问它。
///
/// 关于 panic 的更多信息，请参阅 [`panic!`] 宏。
#[stable(feature = "panic_any", since = "1.51.0")]
#[inline]
#[track_caller]
#[cfg_attr(not(test), rustc_diagnostic_item = "panic_any")]
pub fn panic_any<M: 'static + Any + Send>(msg: M) -> ! {
    crate::panicking::begin_panic(msg);
}

#[stable(feature = "catch_unwind", since = "1.9.0")]
impl<T: ?Sized> UnwindSafe for Mutex<T> {}
#[stable(feature = "catch_unwind", since = "1.9.0")]
impl<T: ?Sized> UnwindSafe for RwLock<T> {}
#[stable(feature = "catch_unwind", since = "1.9.0")]
impl UnwindSafe for Condvar {}

#[stable(feature = "unwind_safe_lock_refs", since = "1.12.0")]
impl<T: ?Sized> RefUnwindSafe for Mutex<T> {}
#[stable(feature = "unwind_safe_lock_refs", since = "1.12.0")]
impl<T: ?Sized> RefUnwindSafe for RwLock<T> {}
#[stable(feature = "unwind_safe_lock_refs", since = "1.12.0")]
impl RefUnwindSafe for Condvar {}

// https://github.com/rust-lang/rust/issues/62301
#[stable(feature = "hashbrown", since = "1.36.0")]
impl<K, V, S> UnwindSafe for collections::HashMap<K, V, S>
where
    K: UnwindSafe,
    V: UnwindSafe,
    S: UnwindSafe,
{
}

#[unstable(feature = "abort_unwind", issue = "130338")]
pub use core::panic::abort_on_unwind;

/// 调用一个闭包，如果发生了展开式 panic，就捕获它的原因。
///
/// 如果闭包没有 panic，这个函数会返回 `Ok`，里面是闭包的结果；
/// 如果闭包 panic 了，就返回 `Err(cause)`。返回的 `cause`
/// 就是最初调用 panic 时使用的那个对象。
///
/// 预期会被不支持展开的外部代码
/// （例如用 `-fno-exceptions` 编译的 C 代码）调用的 Rust 函数，应该
/// 用 `extern "C"` 定义，这能确保 Rust 代码 panic 时，它
/// 会被自动捕获，进程被中止。如果这就是你想要的
/// 行为，就没有必要显式使用 `catch_unwind`。当
/// 需要更优雅的错误处理时，才应该使用这个函数。
///
/// **不**建议把这个函数用作通用的 try/catch
/// 机制。对于可能经常失败的函数，用 [`Result`] 类型更
/// 合适。另外，并不保证这个函数能捕获所有的
/// panic，请参阅下面的“注意”部分。
///
/// 提供的闭包必须遵守 [`UnwindSafe`] trait，以
/// 确保所有被捕获的变量都可以安全地跨越这个边界。这个
/// 约束的目的是在类型系统中编码[异常安全][rfc]的概念。大多数
/// 对这个函数的使用都不需要担心
/// 这个约束，因为不含 `unsafe` 代码的程序天然就是展开安全的。如果
/// 它成了问题，可以用 [`AssertUnwindSafe`] 包装结构
/// 来快速断言这里的使用确实是展开安全的。
///
/// [rfc]: https://rust-lang.github.io/rfcs/1236-stabilize-catch-panic.html
///
/// # <a id="notes"></a>注意
///
/// 这个函数**可能不会捕获所有的 Rust panic**。Rust panic
/// 并不总是通过展开来实现的，也可以通过中止
/// 进程来实现。这个函数*只*捕获展开式 panic，不捕获
/// 那些中止进程的 panic。
///
/// 如果设置了自定义的 panic 钩子，它会在 panic 被捕获之前
/// 被调用，也就是在展开之前。
///
/// 虽然允许把外来异常展开进 Rust 代码（例如
/// 从 C++ 代码抛出的异常，或者用不同运行时编译或链接的 Rust 代码中的 `panic!`），
/// 通过合适的 ABI（例如 `"C-unwind"`），
/// 但是用这个函数捕获这样的异常会有以下
/// 两种行为之一，而且具体是哪一种是未指定的：
///
/// * 在执行完 `f` 及其调用的函数的所有析构函数之后，
///   进程中止。
/// * 函数返回一个 `Result::Err`，里面是一个不透明类型。
///
/// 最后，**一定要小心处理这个函数返回值的 drop**。如果它
/// 是 `Err`，它就包含 panic 载荷，而 drop 它又可能
/// 引发 panic！
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::panic;
///
/// let result = panic::catch_unwind(|| {
///     println!("hello!");
/// });
/// assert!(result.is_ok());
///
/// let result = panic::catch_unwind(|| {
///     panic!("oh no!");
/// });
/// assert!(result.is_err());
/// ```
#[stable(feature = "catch_unwind", since = "1.9.0")]
pub fn catch_unwind<F: FnOnce() -> R + UnwindSafe, R>(f: F) -> Result<R> {
    unsafe { panicking::catch_unwind(f) }
}

/// 不调用 panic 钩子就触发一次 panic。
///
/// 它的设计目的是和 [`catch_unwind`] 配合使用，例如
/// 把一次 panic 带过一层 C 代码。
///
/// # <a id="notes"></a>注意
///
/// 注意，Rust 中的 panic 并不总是通过展开来实现的，
/// 也可能通过中止进程来实现。如果在
/// panic 是这样实现的话，这个函数会中止进程，
/// 而不是触发展开。
///
/// # <a id="examples"></a>示例
///
/// ```should_panic
/// use std::panic;
///
/// let result = panic::catch_unwind(|| {
///     if 1 != 2 {
///         panic!("oh no!");
///     }
/// });
///
/// if let Err(err) = result {
///     panic::resume_unwind(err);
/// }
/// ```
#[stable(feature = "resume_unwind", since = "1.9.0")]
pub fn resume_unwind(payload: Box<dyn Any + Send>) -> ! {
    panicking::resume_unwind(payload)
}

/// 让之后所有的 panic 都直接中止，不运行 panic 钩子，也不展开。
///
/// 没有办法撤销这一点；这个效果会持续到进程退出或者
/// exec（或者等价的操作）为止。
///
/// # <a id="use-after-fork"></a>在 fork 之后使用
///
/// 这个函数特别适合在 `libc::fork` 之后调用。在多线程程序中，`fork` 之后
/// （在许多平台上）调用分配器是不安全的。
/// 让展开越过 `fork` 一般也是极不可取的，因为那样展开会
/// 传播到一些原本只希望在父进程中运行的代码里。
///
/// `panic::always_abort()` 有助于避免这两个问题。它直接避免了任何进一步的展开，
/// 而且如果发生 panic，只要 panic 的参数能
/// 在不分配内存的情况下被格式化，中止就不会分配内存。
///
/// 示例
///
/// ```no_run
/// #![feature(panic_always_abort)]
/// use std::panic;
///
/// panic::always_abort();
///
/// let _ = panic::catch_unwind(|| {
///     panic!("inside the catch");
/// });
///
/// // We will have aborted already, due to the panic.
/// unreachable!();
/// ```
#[unstable(feature = "panic_always_abort", issue = "84438")]
pub fn always_abort() {
    crate::panicking::panic_count::set_always_abort();
}

/// 关于默认 panic 钩子是否以及如何捕获
/// 并显示回溯（backtrace）的配置。
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[unstable(feature = "panic_backtrace_config", issue = "93346")]
#[non_exhaustive]
pub enum BacktraceStyle {
    /// 打印一份更简短的回溯，理想情况下只包含相关的
    /// 信息。
    Short,
    /// 打印一份包含所有可能信息的回溯。
    Full,
    /// 禁用回溯的收集和显示。
    Off,
}

impl BacktraceStyle {
    pub(crate) fn full() -> Option<Self> {
        if cfg!(feature = "backtrace") { Some(BacktraceStyle::Full) } else { None }
    }

    fn as_u8(self) -> u8 {
        match self {
            BacktraceStyle::Short => 1,
            BacktraceStyle::Full => 2,
            BacktraceStyle::Off => 3,
        }
    }

    fn from_u8(s: u8) -> Option<Self> {
        match s {
            1 => Some(BacktraceStyle::Short),
            2 => Some(BacktraceStyle::Full),
            3 => Some(BacktraceStyle::Off),
            _ => None,
        }
    }
}

// Tracks whether we should/can capture a backtrace, and how we should display
// that backtrace.
//
// Internally stores equivalent of an Option<BacktraceStyle>.
static SHOULD_CAPTURE: Atomic<u8> = AtomicU8::new(0);

/// 配置默认 panic 钩子是否捕获并显示
/// 回溯。
///
/// 这个设置的默认值可以由 `RUST_BACKTRACE`
/// 环境变量设置；细节请参阅 [`get_backtrace_style`]。
#[unstable(feature = "panic_backtrace_config", issue = "93346")]
pub fn set_backtrace_style(style: BacktraceStyle) {
    if cfg!(feature = "backtrace") {
        // If the `backtrace` feature of this crate is enabled, set the backtrace style.
        SHOULD_CAPTURE.store(style.as_u8(), Ordering::Relaxed);
    }
}

/// 检查标准库的 panic 钩子是否会捕获并打印
/// 回溯。
///
/// 如果没有通过
/// [`set_backtrace_style`] 设置回溯风格，这个函数会读取环境变量 `RUST_BACKTRACE` 来
/// 决定回溯格式的一个默认值：
///
/// 对 `get_backtrace_style` 的第一次调用可能会读取 `RUST_BACKTRACE`
/// 环境变量，如果没有调用 `set_backtrace_style` 来
/// 覆盖默认值的话。在调用 `set_backtrace_style` 或
/// `get_backtrace_style` 之后，对 `RUST_BACKTRACE` 的任何改变都不会有影响。
///
/// `RUST_BACKTRACE` 是按照这些规则读取的：
///
/// * `0` 对应 `BacktraceStyle::Off`
/// * `full` 对应 `BacktraceStyle::Full`
/// * `1` 对应 `BacktraceStyle::Short`
/// * 其他值目前对应 `BacktraceStyle::Short`，但这一点将来可能
///   会改变
///
/// 如果目前不支持回溯，就返回 `None`。
#[unstable(feature = "panic_backtrace_config", issue = "93346")]
pub fn get_backtrace_style() -> Option<BacktraceStyle> {
    if !cfg!(feature = "backtrace") {
        // If the `backtrace` feature of this crate isn't enabled quickly return
        // `Unsupported` so this can be constant propagated all over the place
        // to optimize away callers.
        return None;
    }

    let current = SHOULD_CAPTURE.load(Ordering::Relaxed);
    if let Some(style) = BacktraceStyle::from_u8(current) {
        return Some(style);
    }

    let format = match crate::env::var_os("RUST_BACKTRACE") {
        Some(x) if &x == "0" => BacktraceStyle::Off,
        Some(x) if &x == "full" => BacktraceStyle::Full,
        Some(_) => BacktraceStyle::Short,
        None if crate::sys::backtrace::FULL_BACKTRACE_DEFAULT => BacktraceStyle::Full,
        None => BacktraceStyle::Off,
    };

    match SHOULD_CAPTURE.compare_exchange(0, format.as_u8(), Ordering::Relaxed, Ordering::Relaxed) {
        Ok(_) => Some(format),
        Err(new) => BacktraceStyle::from_u8(new),
    }
}
