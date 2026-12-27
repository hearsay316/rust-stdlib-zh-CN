#![cfg_attr(test, allow(unused))]

#[cfg(test)]
mod tests;

use crate::cell::{Cell, RefCell};
use crate::fmt;
use crate::fs::File;
use crate::io::prelude::*;
use crate::io::{
    self, BorrowedCursor, BufReader, IoSlice, IoSliceMut, LineWriter, Lines, SpecReadByte,
};
use crate::panic::{RefUnwindSafe, UnwindSafe};
use crate::sync::atomic::{Atomic, AtomicBool, Ordering};
use crate::sync::{Arc, Mutex, MutexGuard, OnceLock, ReentrantLock, ReentrantLockGuard};
use crate::sys::stdio;
use crate::thread::AccessError;

type LocalStream = Arc<Mutex<Vec<u8>>>;

thread_local! {
    /// 测试 crate 用它来捕获打印宏的输出和 panic。
    static OUTPUT_CAPTURE: Cell<Option<LocalStream>> = const {
        Cell::new(None)
    }
}

/// 用来表示 OUTPUT_CAPTURE 正在被使用的标志。
///
/// 如果它是 None，而且从没有在任何线程上被设置过，这个标志就被设为 false，
/// 于是在所有线程上都可以安全地忽略 OUTPUT_CAPTURE，节省一些时间
/// 和内存，不用去注册一个用不到的线程局部变量。
///
/// 关于内存顺序的说明：这里包含了
/// 某个线程局部变量是否可能正在被使用的信息。虽然这是一个全局标志，
/// 但线程之间的内存顺序并不重要：我们只希望这个标志
/// 在 set_output_capture 和 print_to 之间有一个一致的顺序，而且是在*同一个
/// 线程内*。在同一个线程里，事情总是有一个完全
/// 一致的顺序。所以 Ordering::Relaxed 就可以了。
static OUTPUT_CAPTURE_USED: Atomic<bool> = AtomicBool::new(false);

/// 一个句柄，指向这个进程的标准输入流的一个原始（raw）实例。
///
/// 这个句柄不以任何方式同步或缓冲。通过
/// `std::io::stdio::stdin_raw` 函数构造。
struct StdinRaw(stdio::Stdin);

/// 一个句柄，指向这个进程的标准输出流的一个原始（raw）实例。
///
/// 这个句柄不以任何方式同步或缓冲。通过
/// `std::io::stdio::stdout_raw` 函数构造。
struct StdoutRaw(stdio::Stdout);

/// 一个句柄，指向这个进程的标准输出流的一个原始（raw）实例。
///
/// 这个句柄不以任何方式同步或缓冲。通过
/// `std::io::stdio::stderr_raw` 函数构造。
struct StderrRaw(stdio::Stderr);

/// 创建一个新的原始句柄，指向这个进程的标准输入。
///
/// 返回的句柄不会和任何其他创建的句柄交互，也不会和
/// `std::io::stdin` 返回的句柄交互。`std::io::stdin` 句柄缓冲的
/// 数据，对从该函数返回的原始句柄来说是**不**可用的。
///
/// 返回的句柄没有任何外部的同步或缓冲。
#[unstable(feature = "libstd_sys_internals", issue = "none")]
const fn stdin_raw() -> StdinRaw {
    StdinRaw(stdio::Stdin::new())
}

/// 创建一个新的原始句柄，指向这个进程的标准输出流。
///
/// 返回的句柄不会和任何其他创建的句柄交互，也不会和
/// `std::io::stdout` 返回的句柄交互。注意，数据会被
/// `std::io::stdout` 句柄缓冲，所以通过这个原始句柄进行的写入
/// 可能会出现在之前的写入之前。
///
/// 返回的句柄没有在上面叠加任何
/// 外部同步或缓冲。
#[unstable(feature = "libstd_sys_internals", issue = "none")]
const fn stdout_raw() -> StdoutRaw {
    StdoutRaw(stdio::Stdout::new())
}

/// 创建一个新的原始句柄，指向这个进程的标准错误流。
///
/// 返回的句柄不会和任何其他创建的句柄交互，也不会和
/// `std::io::stderr` 返回的句柄交互。
///
/// 返回的句柄没有在上面叠加任何
/// 外部同步或缓冲。
#[unstable(feature = "libstd_sys_internals", issue = "none")]
const fn stderr_raw() -> StderrRaw {
    StderrRaw(stdio::Stderr::new())
}

impl Read for StdinRaw {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }

    fn read_buf(&mut self, buf: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.0.read_buf(buf)
    }

    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        self.0.read_vectored(bufs)
    }

    #[inline]
    fn is_read_vectored(&self) -> bool {
        self.0.is_read_vectored()
    }

    fn read_exact(&mut self, buf: &mut [u8]) -> io::Result<()> {
        if buf.is_empty() {
            return Ok(());
        }
        self.0.read_exact(buf)
    }

    fn read_buf_exact(&mut self, buf: BorrowedCursor<'_, u8>) -> io::Result<()> {
        if buf.capacity() == 0 {
            return Ok(());
        }
        self.0.read_buf_exact(buf)
    }

    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        self.0.read_to_end(buf)
    }

    fn read_to_string(&mut self, buf: &mut String) -> io::Result<usize> {
        self.0.read_to_string(buf)
    }
}

impl Write for StdoutRaw {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.0.write_vectored(bufs)
    }

    #[inline]
    fn is_write_vectored(&self) -> bool {
        self.0.is_write_vectored()
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }

    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.0.write_all(buf)
    }

    fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> io::Result<()> {
        self.0.write_all_vectored(bufs)
    }

    fn write_fmt(&mut self, fmt: fmt::Arguments<'_>) -> io::Result<()> {
        self.0.write_fmt(fmt)
    }
}

impl Write for StderrRaw {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.0.write_vectored(bufs)
    }

    #[inline]
    fn is_write_vectored(&self) -> bool {
        self.0.is_write_vectored()
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }

    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.0.write_all(buf)
    }

    fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> io::Result<()> {
        self.0.write_all_vectored(bufs)
    }

    fn write_fmt(&mut self, fmt: fmt::Arguments<'_>) -> io::Result<()> {
        self.0.write_fmt(fmt)
    }
}

/// 一个进程的标准输入流的句柄。
///
/// 每个句柄都是一个共享引用，指向这个
/// 进程的输入数据的一个全局缓冲区。可以对句柄调用 `lock` 来获得对 [`BufRead`] 方法的
/// 完全访问（例如 `.lines()`）。除此之外，对这个句柄的读取
/// 相对于其他读取是加锁的。
///
/// 这个句柄实现了 `Read` trait，但要注意，
/// 对 `Stdin` 的并发读取必须小心地执行。
///
/// 由 [`io::stdin`] 方法创建。
///
/// [`io::stdin`]: stdin
///
/// ### <a id="note-windows-portability-considerations"></a>注意：Windows 上的可移植性考虑
///
/// 在控制台中运行时，这个流的 Windows 实现不支持
/// 非 UTF-8 的字节序列。尝试读取不是有效 UTF-8 的字节会返回
/// 一个错误。
///
/// 在一个没有附加控制台的进程中（例如使用了
/// `#![windows_subsystem = "windows"]` 的进程），或者在由这样的进程派生的子进程中，
/// 所包含的句柄会是 null。在这种情况下，标准库的 `Read` 和
/// `Write` 什么也不做，并悄悄地成功。所有其他的 I/O 操作，无论是通过
/// 标准库还是通过直接的 Windows API 调用，都会失败。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::io;
///
/// fn main() -> io::Result<()> {
///     let mut buffer = String::new();
///     let stdin = io::stdin(); // We get `Stdin` here.
///     stdin.read_line(&mut buffer)?;
///     Ok(())
/// }
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "Stdin")]
pub struct Stdin {
    inner: &'static Mutex<BufReader<StdinRaw>>,
}

/// 对 [`Stdin`] 句柄的一个加锁引用。
///
/// 这个句柄同时实现了 [`Read`] 和 [`BufRead`] trait，
/// 并且是通过 [`Stdin::lock`] 方法构造的。
///
/// ### <a id="note-windows-portability-considerations"></a>注意：Windows 上的可移植性考虑
///
/// 在控制台中运行时，这个流的 Windows 实现不支持
/// 非 UTF-8 的字节序列。尝试读取不是有效 UTF-8 的字节会返回
/// 一个错误。
///
/// 在一个没有附加控制台的进程中（例如使用了
/// `#![windows_subsystem = "windows"]` 的进程），或者在由这样的进程派生的子进程中，
/// 所包含的句柄会是 null。在这种情况下，标准库的 `Read` 和
/// `Write` 什么也不做，并悄悄地成功。所有其他的 I/O 操作，无论是通过
/// 标准库还是通过直接的 Windows API 调用，都会失败。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::io::{self, BufRead};
///
/// fn main() -> io::Result<()> {
///     let mut buffer = String::new();
///     let stdin = io::stdin(); // We get `Stdin` here.
///     {
///         let mut handle = stdin.lock(); // We get `StdinLock` here.
///         handle.read_line(&mut buffer)?;
///     } // `StdinLock` is dropped here.
///     Ok(())
/// }
/// ```
#[must_use = "if unused stdin will immediately unlock"]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "StdinLock")]
pub struct StdinLock<'a> {
    inner: MutexGuard<'a, BufReader<StdinRaw>>,
}

/// 创建一个新的句柄，指向当前进程的标准输入。
///
/// 返回的每个句柄都是一个共享的全局缓冲区的引用，
/// 对它的访问通过一个互斥锁来同步。如果你需要更明确地
/// 控制加锁，请参阅 [`Stdin::lock`] 方法。
///
/// ### <a id="note-windows-portability-considerations"></a>注意：Windows 上的可移植性考虑
///
/// 在控制台中运行时，这个流的 Windows 实现不支持
/// 非 UTF-8 的字节序列。尝试读取不是有效 UTF-8 的字节会返回
/// 一个错误。
///
/// 在一个没有附加控制台的进程中（例如使用了
/// `#![windows_subsystem = "windows"]` 的进程），或者在由这样的进程派生的子进程中，
/// 所包含的句柄会是 null。在这种情况下，标准库的 `Read` 和
/// `Write` 什么也不做，并悄悄地成功。所有其他的 I/O 操作，无论是通过
/// 标准库还是通过直接的 Windows API 调用，都会失败。
///
/// # <a id="examples"></a>示例
///
/// 使用隐式同步：
///
/// ```no_run
/// use std::io;
///
/// fn main() -> io::Result<()> {
///     let mut buffer = String::new();
///     io::stdin().read_line(&mut buffer)?;
///     Ok(())
/// }
/// ```
///
/// 使用显式同步：
///
/// ```no_run
/// use std::io::{self, BufRead};
///
/// fn main() -> io::Result<()> {
///     let mut buffer = String::new();
///     let stdin = io::stdin();
///     let mut handle = stdin.lock();
///
///     handle.read_line(&mut buffer)?;
///     Ok(())
/// }
/// ```
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
pub fn stdin() -> Stdin {
    static INSTANCE: OnceLock<Mutex<BufReader<StdinRaw>>> = OnceLock::new();
    Stdin {
        inner: INSTANCE.get_or_init(|| {
            Mutex::new(BufReader::with_capacity(stdio::STDIN_BUF_SIZE, stdin_raw()))
        }),
    }
}

impl Stdin {
    /// 锁定这个标准输入流的句柄，返回一个可读的
    /// 守卫。
    ///
    /// 返回的锁离开作用域时，锁就会被释放。
    /// 返回的守卫也实现了 [`Read`] 和 [`BufRead`] trait，
    /// 可以用来访问底层的数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::io::{self, BufRead};
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut buffer = String::new();
    ///     let stdin = io::stdin();
    ///     let mut handle = stdin.lock();
    ///
    ///     handle.read_line(&mut buffer)?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn lock(&self) -> StdinLock<'static> {
        // Locks this handle with 'static lifetime. This depends on the
        // implementation detail that the underlying `Mutex` is static.
        StdinLock { inner: self.inner.lock().unwrap_or_else(|e| e.into_inner()) }
    }

    /// 锁定这个句柄并读取一行输入，把它追加到指定的缓冲区里。
    ///
    /// 关于这个方法的详细语义，请参阅
    /// [`BufRead::read_line`] 的文档。特别是：
    /// * 缓冲区里原来的内容会被保留。要避免
    ///   追加到缓冲区，你需要先 [`clear`] 它。
    /// * 如果有末尾的换行符，它也会被包含在缓冲区里。
    ///
    /// [`clear`]: String::clear
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::io;
    ///
    /// let mut input = String::new();
    /// match io::stdin().read_line(&mut input) {
    ///     Ok(n) => {
    ///         println!("{n} bytes read");
    ///         println!("{input}");
    ///     }
    ///     Err(error) => println!("error: {error}"),
    /// }
    /// ```
    ///
    /// 这个例子可以用两种方式之一来运行：
    ///
    /// - 通过管道把一些文本传给它，例如 `printf foo | path/to/executable`
    /// - 直接运行这个可执行文件，以交互方式给它文本，
    ///   在这种情况下，它会等待按下 Enter 键，然后才
    ///   继续
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_confusables("get_line")]
    pub fn read_line(&self, buf: &mut String) -> io::Result<usize> {
        self.lock().read_line(buf)
    }

    /// 消耗这个句柄，返回一个遍历输入行的迭代器。
    ///
    /// 关于这个方法的详细语义，请参阅
    /// [`BufRead::lines`] 的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::io;
    ///
    /// let lines = io::stdin().lines();
    /// for line in lines {
    ///     println!("got a line: {}", line.unwrap());
    /// }
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "stdin_forwarders", since = "1.62.0")]
    pub fn lines(self) -> Lines<StdinLock<'static>> {
        self.lock().lines()
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for Stdin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stdin").finish_non_exhaustive()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Read for Stdin {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.lock().read(buf)
    }
    fn read_buf(&mut self, buf: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.lock().read_buf(buf)
    }
    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        self.lock().read_vectored(bufs)
    }
    #[inline]
    fn is_read_vectored(&self) -> bool {
        self.lock().is_read_vectored()
    }
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        self.lock().read_to_end(buf)
    }
    fn read_to_string(&mut self, buf: &mut String) -> io::Result<usize> {
        self.lock().read_to_string(buf)
    }
    fn read_exact(&mut self, buf: &mut [u8]) -> io::Result<()> {
        self.lock().read_exact(buf)
    }
    fn read_buf_exact(&mut self, cursor: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.lock().read_buf_exact(cursor)
    }
}

#[stable(feature = "read_shared_stdin", since = "1.78.0")]
impl Read for &Stdin {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.lock().read(buf)
    }
    fn read_buf(&mut self, buf: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.lock().read_buf(buf)
    }
    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        self.lock().read_vectored(bufs)
    }
    #[inline]
    fn is_read_vectored(&self) -> bool {
        self.lock().is_read_vectored()
    }
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        self.lock().read_to_end(buf)
    }
    fn read_to_string(&mut self, buf: &mut String) -> io::Result<usize> {
        self.lock().read_to_string(buf)
    }
    fn read_exact(&mut self, buf: &mut [u8]) -> io::Result<()> {
        self.lock().read_exact(buf)
    }
    fn read_buf_exact(&mut self, cursor: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.lock().read_buf_exact(cursor)
    }
}

// only used by platform-dependent io::copy specializations, i.e. unused on some platforms
#[cfg(any(target_os = "linux", target_os = "android"))]
impl StdinLock<'_> {
    pub(crate) fn as_mut_buf(&mut self) -> &mut BufReader<impl Read> {
        &mut self.inner
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Read for StdinLock<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }

    fn read_buf(&mut self, buf: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.inner.read_buf(buf)
    }

    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        self.inner.read_vectored(bufs)
    }

    #[inline]
    fn is_read_vectored(&self) -> bool {
        self.inner.is_read_vectored()
    }

    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        self.inner.read_to_end(buf)
    }

    fn read_to_string(&mut self, buf: &mut String) -> io::Result<usize> {
        self.inner.read_to_string(buf)
    }

    fn read_exact(&mut self, buf: &mut [u8]) -> io::Result<()> {
        self.inner.read_exact(buf)
    }

    fn read_buf_exact(&mut self, cursor: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.inner.read_buf_exact(cursor)
    }
}

#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
impl SpecReadByte for StdinLock<'_> {
    #[inline]
    fn spec_read_byte(&mut self) -> Option<io::Result<u8>> {
        BufReader::spec_read_byte(&mut *self.inner)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl BufRead for StdinLock<'_> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.inner.fill_buf()
    }

    fn consume(&mut self, n: usize) {
        self.inner.consume(n)
    }

    fn read_until(&mut self, byte: u8, buf: &mut Vec<u8>) -> io::Result<usize> {
        self.inner.read_until(byte, buf)
    }

    fn read_line(&mut self, buf: &mut String) -> io::Result<usize> {
        self.inner.read_line(buf)
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for StdinLock<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StdinLock").finish_non_exhaustive()
    }
}

/// 一个句柄，指向当前进程的全局标准输出流。
///
/// 每个句柄共享一个全局缓冲区，里面是要写入
/// 标准输出流的数据。访问也通过一个锁来同步，还可以
/// 通过 [`lock`] 方法来显式地控制加锁。
///
/// 默认情况下，当这个句柄连接到终端时，它是按行缓冲的，这
/// 意味着遇到换行符（`\n`）时它会自动刷新。要立即
/// 输出，你可以手动调用 [`flush`] 方法。当这个句柄离开
/// 作用域时，缓冲区会被自动刷新。
///
/// 由 [`io::stdout`] 方法创建。
///
/// ### <a id="note-windows-portability-considerations"></a>注意：Windows 上的可移植性考虑
///
/// 在控制台中运行时，这个流的 Windows 实现会把字节
/// 解码为 UTF-8，并把格式错误的序列替换成 Unicode 替换字符（U+FFFD）。
///
/// 在一个没有附加控制台的进程中（例如使用了
/// `#![windows_subsystem = "windows"]` 的进程），或者在由这样的进程派生的子进程中，
/// 所包含的句柄会是 null。在这种情况下，标准库的 `Read` 和
/// `Write` 什么也不做，并悄悄地成功。所有其他的 I/O 操作，无论是通过
/// 标准库还是通过直接的 Windows API 调用，都会失败。
///
/// [`lock`]: Stdout::lock
/// [`flush`]: Write::flush
/// [`io::stdout`]: stdout
#[stable(feature = "rust1", since = "1.0.0")]
pub struct Stdout {
    // FIXME: this should be LineWriter or BufWriter depending on the state of
    //        stdout (tty or not). Note that if this is not line buffered it
    //        should also flush-on-panic or some form of flush-on-abort.
    inner: &'static ReentrantLock<RefCell<LineWriter<StdoutRaw>>>,
}

/// 对 [`Stdout`] 句柄的一个加锁引用。
///
/// 这个句柄实现了 [`Write`] trait，是通过
/// [`Stdout::lock`] 方法构造的。更多信息请参阅它的文档。
///
/// 默认情况下，当这个句柄连接到终端时，它是按行缓冲的，这
/// 意味着遇到换行符（`\n`）时它会自动刷新。要立即
/// 输出，你可以手动调用 [`flush`] 方法。当这个句柄离开
/// 作用域时，缓冲区会被自动刷新。
///
/// ### <a id="note-windows-portability-considerations"></a>注意：Windows 上的可移植性考虑
///
/// 在控制台中运行时，这个流的 Windows 实现会把字节
/// 解码为 UTF-8，并把格式错误的序列替换成 Unicode 替换字符（U+FFFD）。
///
/// 在一个没有附加控制台的进程中（例如使用了
/// `#![windows_subsystem = "windows"]` 的进程），或者在由这样的进程派生的子进程中，
/// 所包含的句柄会是 null。在这种情况下，标准库的 `Read` 和
/// `Write` 什么也不做，并悄悄地成功。所有其他的 I/O 操作，无论是通过
/// 标准库还是通过直接的 Windows API 调用，都会失败。
///
/// [`flush`]: Write::flush
#[must_use = "if unused stdout will immediately unlock"]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct StdoutLock<'a> {
    inner: ReentrantLockGuard<'a, RefCell<LineWriter<StdoutRaw>>>,
}

static STDOUT: OnceLock<ReentrantLock<RefCell<LineWriter<StdoutRaw>>>> = OnceLock::new();

/// 创建一个新的句柄，指向当前进程的标准输出。
///
/// 返回的每个句柄都是一个共享的全局缓冲区的引用，
/// 对它的访问通过一个互斥锁来同步。如果你需要更明确地
/// 控制加锁，请参阅 [`Stdout::lock`] 方法。
///
/// 默认情况下，当这个句柄连接到终端时，它是按行缓冲的，这
/// 意味着遇到换行符（`\n`）时它会自动刷新。要立即
/// 输出，你可以手动调用 [`flush`] 方法。当这个句柄离开
/// 作用域时，缓冲区会被自动刷新。
///
/// ### <a id="note-windows-portability-considerations"></a>注意：Windows 上的可移植性考虑
///
/// 在控制台中运行时，这个流的 Windows 实现会把字节
/// 解码为 UTF-8，并把格式错误的序列替换成 Unicode 替换字符（U+FFFD）。
///
/// 在一个没有附加控制台的进程中（例如使用了
/// `#![windows_subsystem = "windows"]` 的进程），或者在由这样的进程派生的子进程中，
/// 所包含的句柄会是 null。在这种情况下，标准库的 `Read` 和
/// `Write` 什么也不做，并悄悄地成功。所有其他的 I/O 操作，无论是通过
/// 标准库还是通过直接的 Windows API 调用，都会失败。
///
/// # <a id="examples"></a>示例
///
/// 使用隐式同步：
///
/// ```no_run
/// use std::io::{self, Write};
///
/// fn main() -> io::Result<()> {
///     io::stdout().write_all(b"hello world")?;
///
///     Ok(())
/// }
/// ```
///
/// 使用显式同步：
///
/// ```no_run
/// use std::io::{self, Write};
///
/// fn main() -> io::Result<()> {
///     let stdout = io::stdout();
///     let mut handle = stdout.lock();
///
///     handle.write_all(b"hello world")?;
///
///     Ok(())
/// }
/// ```
///
/// 确保输出被立即刷新：
///
/// ```no_run
/// use std::io::{self, Write};
///
/// fn main() -> io::Result<()> {
///     let mut stdout = io::stdout();
///     stdout.write_all(b"hello, ")?;
///     stdout.flush()?;                // Manual flush
///     stdout.write_all(b"world!\n")?; // Automatically flushed
///     Ok(())
/// }
/// ```
///
/// [`flush`]: Write::flush
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "io_stdout")]
pub fn stdout() -> Stdout {
    Stdout {
        inner: STDOUT
            .get_or_init(|| ReentrantLock::new(RefCell::new(LineWriter::new(stdout_raw())))),
    }
}

// Flush the data and disable buffering during shutdown
// by replacing the line writer by one with zero
// buffering capacity.
pub(crate) fn cleanup() {
    let mut initialized = false;
    let stdout = STDOUT.get_or_init(|| {
        initialized = true;
        ReentrantLock::new(RefCell::new(LineWriter::with_capacity(0, stdout_raw())))
    });

    if !initialized {
        // The buffer was previously initialized, overwrite it here.
        // We use try_lock() instead of lock(), because someone
        // might have leaked a StdoutLock, which would
        // otherwise cause a deadlock here.
        if let Some(lock) = stdout.try_lock() {
            *lock.borrow_mut() = LineWriter::with_capacity(0, stdout_raw());
        }
    }
}

impl Stdout {
    /// 锁定这个标准输出流的句柄，返回一个可写的
    /// 守卫。
    ///
    /// 返回的锁离开作用域时，锁就会被释放。
    /// 返回的守卫也实现了 `Write` trait，可以用来写数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::io::{self, Write};
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut stdout = io::stdout().lock();
    ///
    ///     stdout.write_all(b"hello world")?;
    ///
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn lock(&self) -> StdoutLock<'static> {
        // Locks this handle with 'static lifetime. This depends on the
        // implementation detail that the underlying `ReentrantMutex` is
        // static.
        StdoutLock { inner: self.inner.lock() }
    }
}

#[stable(feature = "catch_unwind", since = "1.9.0")]
impl UnwindSafe for Stdout {}

#[stable(feature = "catch_unwind", since = "1.9.0")]
impl RefUnwindSafe for Stdout {}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for Stdout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stdout").finish_non_exhaustive()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Write for Stdout {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&*self).write(buf)
    }
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        (&*self).write_vectored(bufs)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        io::Write::is_write_vectored(&self)
    }
    fn flush(&mut self) -> io::Result<()> {
        (&*self).flush()
    }
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        (&*self).write_all(buf)
    }
    fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> io::Result<()> {
        (&*self).write_all_vectored(bufs)
    }
    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> io::Result<()> {
        (&*self).write_fmt(args)
    }
}

#[stable(feature = "write_mt", since = "1.48.0")]
impl Write for &Stdout {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.lock().write(buf)
    }
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.lock().write_vectored(bufs)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        self.lock().is_write_vectored()
    }
    fn flush(&mut self) -> io::Result<()> {
        self.lock().flush()
    }
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.lock().write_all(buf)
    }
    fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> io::Result<()> {
        self.lock().write_all_vectored(bufs)
    }
    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> io::Result<()> {
        self.lock().write_fmt(args)
    }
}

#[stable(feature = "catch_unwind", since = "1.9.0")]
impl UnwindSafe for StdoutLock<'_> {}

#[stable(feature = "catch_unwind", since = "1.9.0")]
impl RefUnwindSafe for StdoutLock<'_> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl Write for StdoutLock<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.borrow_mut().write(buf)
    }
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.inner.borrow_mut().write_vectored(bufs)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        self.inner.borrow_mut().is_write_vectored()
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.borrow_mut().flush()
    }
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.inner.borrow_mut().write_all(buf)
    }
    fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> io::Result<()> {
        self.inner.borrow_mut().write_all_vectored(bufs)
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for StdoutLock<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StdoutLock").finish_non_exhaustive()
    }
}

/// 一个进程的标准错误流的句柄。
///
/// 更多信息请参阅 [`io::stderr`] 方法。
///
/// [`io::stderr`]: stderr
///
/// ### <a id="note-windows-portability-considerations"></a>注意：Windows 上的可移植性考虑
///
/// 在控制台中运行时，这个流的 Windows 实现会把字节
/// 解码为 UTF-8，并把格式错误的序列替换成 Unicode 替换字符（U+FFFD）。
///
/// 在一个没有附加控制台的进程中（例如使用了
/// `#![windows_subsystem = "windows"]` 的进程），或者在由这样的进程派生的子进程中，
/// 所包含的句柄会是 null。在这种情况下，标准库的 `Read` 和
/// `Write` 什么也不做，并悄悄地成功。所有其他的 I/O 操作，无论是通过
/// 标准库还是通过直接的 Windows API 调用，都会失败。
#[stable(feature = "rust1", since = "1.0.0")]
pub struct Stderr {
    inner: &'static ReentrantLock<RefCell<StderrRaw>>,
}

/// 对 [`Stderr`] 句柄的一个加锁引用。
///
/// 这个句柄实现了 [`Write`] trait，是通过
/// [`Stderr::lock`] 方法构造的。更多信息请参阅它的文档。
///
/// ### <a id="note-windows-portability-considerations"></a>注意：Windows 上的可移植性考虑
///
/// 在控制台中运行时，这个流的 Windows 实现会把字节
/// 解码为 UTF-8，并把格式错误的序列替换成 Unicode 替换字符（U+FFFD）。
///
/// 在一个没有附加控制台的进程中（例如使用了
/// `#![windows_subsystem = "windows"]` 的进程），或者在由这样的进程派生的子进程中，
/// 所包含的句柄会是 null。在这种情况下，标准库的 `Read` 和
/// `Write` 什么也不做，并悄悄地成功。所有其他的 I/O 操作，无论是通过
/// 标准库还是通过直接的 Windows API 调用，都会失败。
#[must_use = "if unused stderr will immediately unlock"]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct StderrLock<'a> {
    inner: ReentrantLockGuard<'a, RefCell<StderrRaw>>,
}

/// 创建一个新的句柄，指向当前进程的标准错误。
///
/// 这个句柄不带缓冲。
///
/// ### <a id="note-windows-portability-considerations"></a>注意：Windows 上的可移植性考虑
///
/// 在控制台中运行时，这个流的 Windows 实现会把字节
/// 解码为 UTF-8，并把格式错误的序列替换成 Unicode 替换字符（U+FFFD）。
///
/// 在一个没有附加控制台的进程中（例如使用了
/// `#![windows_subsystem = "windows"]`，或者在由这样的进程派生的子进程中，
/// 所包含的句柄会是 null。在这种情况下，标准库的 `Read` 和
/// `Write` 什么也不做，并悄悄地成功。所有其他的 I/O 操作，无论是通过
/// 标准库还是通过直接的 Windows API 调用，都会失败。
///
/// # <a id="examples"></a>示例
///
/// 使用隐式同步：
///
/// ```no_run
/// use std::io::{self, Write};
///
/// fn main() -> io::Result<()> {
///     io::stderr().write_all(b"hello world")?;
///
///     Ok(())
/// }
/// ```
///
/// 使用显式同步：
///
/// ```no_run
/// use std::io::{self, Write};
///
/// fn main() -> io::Result<()> {
///     let stderr = io::stderr();
///     let mut handle = stderr.lock();
///
///     handle.write_all(b"hello world")?;
///
///     Ok(())
/// }
/// ```
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "io_stderr")]
pub fn stderr() -> Stderr {
    // Note that unlike `stdout()` we don't use `at_exit` here to register a
    // destructor. Stderr is not buffered, so there's no need to run a
    // destructor for flushing the buffer
    static INSTANCE: ReentrantLock<RefCell<StderrRaw>> =
        ReentrantLock::new(RefCell::new(stderr_raw()));

    Stderr { inner: &INSTANCE }
}

impl Stderr {
    /// 锁定这个标准错误流的句柄，返回一个可写的
    /// 守卫。
    ///
    /// 返回的锁离开作用域时，锁就会被释放。
    /// 返回的守卫也实现了 [`Write`] trait，可以用来写数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::io::{self, Write};
    ///
    /// fn foo() -> io::Result<()> {
    ///     let stderr = io::stderr();
    ///     let mut handle = stderr.lock();
    ///
    ///     handle.write_all(b"hello world")?;
    ///
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn lock(&self) -> StderrLock<'static> {
        // Locks this handle with 'static lifetime. This depends on the
        // implementation detail that the underlying `ReentrantMutex` is
        // static.
        StderrLock { inner: self.inner.lock() }
    }
}

#[stable(feature = "catch_unwind", since = "1.9.0")]
impl UnwindSafe for Stderr {}

#[stable(feature = "catch_unwind", since = "1.9.0")]
impl RefUnwindSafe for Stderr {}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for Stderr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stderr").finish_non_exhaustive()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Write for Stderr {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&*self).write(buf)
    }
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        (&*self).write_vectored(bufs)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        io::Write::is_write_vectored(&self)
    }
    fn flush(&mut self) -> io::Result<()> {
        (&*self).flush()
    }
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        (&*self).write_all(buf)
    }
    fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> io::Result<()> {
        (&*self).write_all_vectored(bufs)
    }
    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> io::Result<()> {
        (&*self).write_fmt(args)
    }
}

#[stable(feature = "write_mt", since = "1.48.0")]
impl Write for &Stderr {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.lock().write(buf)
    }
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.lock().write_vectored(bufs)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        self.lock().is_write_vectored()
    }
    fn flush(&mut self) -> io::Result<()> {
        self.lock().flush()
    }
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.lock().write_all(buf)
    }
    fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> io::Result<()> {
        self.lock().write_all_vectored(bufs)
    }
    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> io::Result<()> {
        self.lock().write_fmt(args)
    }
}

#[stable(feature = "catch_unwind", since = "1.9.0")]
impl UnwindSafe for StderrLock<'_> {}

#[stable(feature = "catch_unwind", since = "1.9.0")]
impl RefUnwindSafe for StderrLock<'_> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl Write for StderrLock<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.borrow_mut().write(buf)
    }
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.inner.borrow_mut().write_vectored(bufs)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        self.inner.borrow_mut().is_write_vectored()
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.borrow_mut().flush()
    }
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.inner.borrow_mut().write_all(buf)
    }
    fn write_all_vectored(&mut self, bufs: &mut [IoSlice<'_>]) -> io::Result<()> {
        self.inner.borrow_mut().write_all_vectored(bufs)
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for StderrLock<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StderrLock").finish_non_exhaustive()
    }
}

/// 设置线程局部的输出捕获缓冲区，并返回原来的那个。
#[unstable(
    feature = "internal_output_capture",
    reason = "this function is meant for use in the test crate \
        and may disappear in the future",
    issue = "none"
)]
#[doc(hidden)]
pub fn set_output_capture(sink: Option<LocalStream>) -> Option<LocalStream> {
    try_set_output_capture(sink).expect(
        "cannot access a Thread Local Storage value \
         during or after destruction",
    )
}

/// 尝试设置线程局部的输出捕获缓冲区，并返回原来的那个。
/// 一旦线程局部析构函数被调用，这就可能失败。它在 panic
/// 处理中使用，用来代替 `set_output_capture`。
#[unstable(
    feature = "internal_output_capture",
    reason = "this function is meant for use in the test crate \
    and may disappear in the future",
    issue = "none"
)]
#[doc(hidden)]
pub fn try_set_output_capture(
    sink: Option<LocalStream>,
) -> Result<Option<LocalStream>, AccessError> {
    if sink.is_none() && !OUTPUT_CAPTURE_USED.load(Ordering::Relaxed) {
        // OUTPUT_CAPTURE is definitely None since OUTPUT_CAPTURE_USED is false.
        return Ok(None);
    }
    OUTPUT_CAPTURE_USED.store(true, Ordering::Relaxed);
    OUTPUT_CAPTURE.try_with(move |slot| slot.replace(sink))
}

/// 如果启用了捕获并且可能，就把 `args` 写入捕获缓冲区，否则写入 `global_s`。
/// `label` 在 panic 消息里用来标识这个流。
///
/// 这个函数用来打印错误消息，所以它会格外
/// 小心，避免在 `OUTPUT_CAPTURE` 不可用时引发 panic。
/// 例如，如果用于输出捕获的 TLS 键已经被销毁，
/// 或者本地的流正在被另一个线程使用，它就会直接退回到
/// 使用全局的流。
///
/// 不过，如果实际的 I/O 导致了错误，这个函数确实会 panic。
///
/// 向非阻塞的标准输出/标准错误写入可能导致错误，这会让
/// 这个函数 panic。
fn print_to<T>(args: fmt::Arguments<'_>, global_s: fn() -> T, label: &str)
where
    T: Write,
{
    if print_to_buffer_if_capture_used(args) {
        // Successfully wrote to capture buffer.
        return;
    }

    if let Err(e) = global_s().write_fmt(args)
        && !stdio::is_ebadf(&e)
    {
        panic!("failed printing to {label}: {e}");
    }
}

fn print_to_buffer_if_capture_used(args: fmt::Arguments<'_>) -> bool {
    OUTPUT_CAPTURE_USED.load(Ordering::Relaxed)
        && OUTPUT_CAPTURE.try_with(|s| {
            // Note that we completely remove a local sink to write to in case
            // our printing recursively panics/prints, so the recursive
            // panic/print goes to the global sink instead of our local sink.
            s.take().map(|w| {
                let _ = w.lock().unwrap_or_else(|e| e.into_inner()).write_fmt(args);
                s.set(Some(w));
            })
        }) == Ok(Some(()))
}

/// 由 Result 的 Termination 实现使用，用来在 `main` 或测试
/// 返回之后打印错误。它应该避免 panic，不过如果 args 里的
/// 某个 Display 实现非要 panic，我们也没有办法。
pub(crate) fn attempt_print_to_stderr(args: fmt::Arguments<'_>) {
    if print_to_buffer_if_capture_used(args) {
        return;
    }

    // Ignore error if the write fails, for example because stderr is already
    // closed. There is not much point panicking at this point.
    let _ = stderr().write_fmt(args);
}

/// 用来判断一个描述符/句柄是否指向终端（terminal/tty）的 trait。
#[stable(feature = "is_terminal", since = "1.70.0")]
pub impl(crate) trait IsTerminal {
    /// 如果这个描述符/句柄指向终端，就返回 `true`。
    ///
    /// 在 Rust 还不知道如何检测终端的平台上，这会返回
    /// `false`。如果发生了意外的错误，也会返回 `false`，例如
    /// 传入了无效的文件描述符。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 在 Windows 上，除了检测控制台之外，目前这还会用一些启发式规则来
    /// 根据设备名检测较老的 msys/cygwin/mingw 伪终端：名字
    /// 以 `msys-` 或 `cygwin-` 开头、以 `-pty` 结尾的设备会被认为是终端。
    /// 注意，这一点[将来可能会变][changes]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 一个实现了 `IsTerminal` 的类型的例子是 [`Stdin`]：
    ///
    /// ```no_run
    /// use std::io::{self, IsTerminal, Write};
    ///
    /// fn main() -> io::Result<()> {
    ///     let stdin = io::stdin();
    ///
    ///     // Indicate that the user is prompted for input, if this is a terminal.
    ///     if stdin.is_terminal() {
    ///         print!("> ");
    ///         io::stdout().flush()?;
    ///     }
    ///
    ///     let mut name = String::new();
    ///     let _ = stdin.read_line(&mut name)?;
    ///
    ///     println!("Hello {}", name.trim_end());
    ///
    ///     Ok(())
    /// }
    /// ```
    ///
    /// 这个例子可以用两种方式运行：
    ///
    /// - 如果你通过管道把一些文本传给它来运行这个例子，例如 `echo "foo" | path/to/executable`，
    ///   它会打印：`Hello foo`。
    /// - 如果你改为直接运行 `path/to/executable`，以交互方式运行这个例子，它会
    ///   提示你输入。
    ///
    /// [changes]: io#platform-specific-behavior
    /// [`Stdin`]: crate::io::Stdin
    #[doc(alias = "isatty", alias = "atty")]
    #[stable(feature = "is_terminal", since = "1.70.0")]
    fn is_terminal(&self) -> bool;
}

macro_rules! impl_is_terminal {
    ($($t:ty),*$(,)?) => {$(
        #[stable(feature = "is_terminal", since = "1.70.0")]
        impl IsTerminal for $t {
            #[inline]
            fn is_terminal(&self) -> bool {
                crate::sys::io::is_terminal(self)
            }
        }
    )*}
}

impl_is_terminal!(File, Stdin, StdinLock<'_>, Stdout, StdoutLock<'_>, Stderr, StderrLock<'_>);

#[unstable(
    feature = "print_internals",
    reason = "implementation detail which may disappear or be replaced at any time",
    issue = "none"
)]
#[doc(hidden)]
#[cfg(not(test))]
pub fn _print(args: fmt::Arguments<'_>) {
    print_to(args, stdout, "stdout");
}

#[unstable(
    feature = "print_internals",
    reason = "implementation detail which may disappear or be replaced at any time",
    issue = "none"
)]
#[doc(hidden)]
#[cfg(not(test))]
pub fn _eprint(args: fmt::Arguments<'_>) {
    print_to(args, stderr, "stderr");
}

#[cfg(test)]
pub use realstd::io::{_eprint, _print};
