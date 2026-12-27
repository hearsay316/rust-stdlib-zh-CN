//! 一个用来处理进程的模块。
//!
//! 这个模块主要关心的是启动子进程以及和子
//! 进程交互，不过它也提供了 [`abort`] 和 [`exit`]，用来终止
//! 当前进程。
//!
//! # <a id="spawning-a-process"></a>启动进程
//!
//! [`Command`] 结构用来配置和启动进程：
//!
//! ```no_run
//! use std::process::Command;
//!
//! let output = Command::new("echo")
//!     .arg("Hello world")
//!     .output()
//!     .expect("echo command should execute successfully");
//!
//! assert_eq!(b"Hello world\n", output.stdout.as_slice());
//! ```
//!
//! [`Command`] 上的几个方法，例如 [`spawn`] 和 [`output`]，可以用来
//! 启动一个进程。特别是，[`output`] 会启动子进程并
//! 等待直到进程终止，而 [`spawn`] 会返回一个 [`Child`]，
//! 它代表被启动的子进程。
//!
//! 在以下情况下，启动一个命令可能会返回错误：
//! - 这个命令不存在，或者不在平台特有的 PATH 搜索列表里。
//! - 达到了平台特有的内存、进程数或线程数限制。
//! - 当前进程没有足够的权限来启动这个命令。
//! - 找不到这个命令需要的某个动态库。
//!
//! 这个列表并不完整。根据平台的不同，还可能发生其他错误。
//!
//! 注意，只有在尝试启动子进程时这个函数才会报错。如果子进程
//! 被成功启动了，之后发生的任何错误都会通过
//! 它的 [`ExitStatus`] 来报告。
//!
//! # <a id="handling-io"></a>处理 I/O
//!
//! 子进程的 [`stdout`]、[`stdin`] 和 [`stderr`] 可以
//! 通过把一个 [`Stdio`] 传给对应的方法来配置，这个方法在
//! [`Command`] 上。子进程启动之后，可以从 [`Child`] 访问它们。例如，
//! 把一个命令的输出通过管道传给另一个命令可以这样
//! 做：
//!
//! ```no_run
//! use std::process::{Command, Stdio};
//!
//! // stdout must be configured with `Stdio::piped` in order to use
//! // `echo_child.stdout`
//! let echo_child = Command::new("echo")
//!     .arg("Oh no, a tpyo!")
//!     .stdout(Stdio::piped())
//!     .spawn()
//!     .expect("echo command should start");
//!
//! // Note that `echo_child` is moved here, but we won't be needing
//! // `echo_child` anymore
//! let echo_out = echo_child.stdout.expect("child stdout should open");
//!
//! let mut sed_child = Command::new("sed")
//!     .arg("s/tpyo/typo/")
//!     .stdin(Stdio::from(echo_out))
//!     .stdout(Stdio::piped())
//!     .spawn()
//!     .expect("sed command should start");
//!
//! let output = sed_child.wait_with_output().expect("wait_with_output on sed should succeed");
//! assert_eq!(b"Oh no, a typo!\n", output.stdout.as_slice());
//! ```
//!
//! 注意，[`ChildStderr`] 和 [`ChildStdout`] 实现了 [`Read`]，
//! [`ChildStdin`] 实现了 [`Write`]：
//!
//! ```no_run
//! use std::process::{Command, Stdio};
//! use std::io::Write;
//!
//! let mut child = Command::new("/bin/cat")
//!     .stdin(Stdio::piped())
//!     .stdout(Stdio::piped())
//!     .spawn()
//!     .expect("child should start");
//!
//! // If the child process fills its stdout buffer, it may end up
//! // waiting until the parent reads the stdout, and not be able to
//! // read stdin in the meantime, causing a deadlock.
//! // Writing from another thread ensures that stdout is being read
//! // at the same time, avoiding the problem.
//! let mut stdin = child.stdin.take().expect("stdin should be able to be retrieved");
//! std::thread::spawn(move || {
//!     stdin.write_all(b"test").expect("writing to stdin should succeed");
//! });
//!
//! let output = child
//!     .wait_with_output()
//!     .expect("wait_with_output on child should succeed");
//!
//! assert_eq!(b"test", output.stdout.as_slice());
//! ```
//!
//! # <a id="windows-argument-splitting"></a>Windows 上的参数拆分
//!
//! 在 Unix 系统上，参数是作为一个字符串数组传给新进程的，
//! 但在 Windows 上，参数是作为一个单独的命令行字符串传递的，
//! 由子进程负责把它解析成一个数组。因此，父进程和
//! 子进程必须就命令行字符串的编码方式达成一致。
//!
//! 大多数程序使用标准的 C 运行时 `argv`，这在实践中会
//! 带来一致的参数处理。不过，有些程序有它们自己解析
//! 命令行字符串的方式。在这些情况下，使用 [`arg`] 或 [`args`] 可能
//! 会让子进程看到的参数数组和
//! 父进程想要的不一样。
//!
//! 缓解这个问题的两种办法是：
//!
//! * 校验不受信任的输入，只允许一个安全的子集。
//! * 使用 [`raw_arg`] 来构造自定义的命令行。这绕过了
//!   [`arg`] 所使用的转义规则，所以使用时应当格外小心。
//!
//! `cmd.exe` 和 `.bat` 文件使用非标准的参数解析方式，尤其
//! 容易受到恶意输入的攻击，因为它们可能被用来运行任意的 shell
//! 命令。不受信任的参数应该尽可能加以限制。
//! 关于如何处理这种情况的示例，请参阅 [`raw_arg`]。
//!
//! ### <a id="batch-file-special-handling"></a>批处理文件的特殊处理
//!
//! 在 Windows 上，`Command` 使用 Windows API 函数 [`CreateProcessW`] 来
//! 启动新进程。这个函数有一个没有写进文档的特性：
//! 当给它一个 `.bat` 文件作为要运行的应用程序时，它会自动
//! 把它转换成运行 `cmd.exe /c`，并把批处理文件作为下一个参数。
//!
//! 由于历史原因，Rust 目前保留了这个行为，在使用
//! [`Command::new`] 时，并按照 `cmd.exe` 的规则对参数进行转义。
//! 由于 `cmd.exe` 的参数处理很复杂，可能无法
//! 安全地转义某些特殊字符，使用它们会导致
//! 在启动进程时返回一个错误。无法转义的
//! 特殊字符的集合在不同版本之间可能会有变化。
//!
//! 还要注意，以这种方式运行批处理脚本将来可能会被移除，
//! 所以不应该依赖它。
//!
//! [`spawn`]: Command::spawn
//! [`output`]: Command::output
//!
//! [`stdout`]: Command::stdout
//! [`stdin`]: Command::stdin
//! [`stderr`]: Command::stderr
//!
//! [`Write`]: io::Write
//! [`Read`]: io::Read
//!
//! [`arg`]: Command::arg
//! [`args`]: Command::args
//! [`raw_arg`]: crate::os::windows::process::CommandExt::raw_arg
//!
//! [`CreateProcessW`]: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createprocessw

#![stable(feature = "process", since = "1.0.0")]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(
    test,
    not(any(
        target_os = "emscripten",
        target_os = "wasi",
        target_env = "sgx",
        target_os = "xous",
        target_os = "trusty",
        target_os = "hermit",
        target_os = "l4re",
    ))
))]
mod tests;

use core::intrinsics;

use crate::ffi::OsStr;
use crate::io::prelude::*;
use crate::io::{self, BorrowedCursor, IoSlice, IoSliceMut};
use crate::num::NonZero;
use crate::path::Path;
use crate::sys::{AsInner, AsInnerMut, FromInner, IntoInner, process as imp};
use crate::{fmt, format_args_nl, fs, str};

/// 对一个正在运行或已经退出的子进程的表示。
///
/// 这个结构用来表示和管理子进程。子
/// 进程是通过 [`Command`] 结构创建的，它配置
/// 启动进程的过程，并且它本身可以用建造者（builder）风格的
/// 接口来构造。
///
/// 子进程没有 [`Drop`] 的实现，
/// 所以如果你不确保这个 `Child` 已经退出，它就会继续
/// 运行，即使在指向子进程的 `Child` 句柄已经离开了
/// 作用域之后。
///
/// 调用 [`wait`]（或者包装了它的其他函数）会让
/// 父进程等待，直到子进程真正退出，然后才
/// 继续。
///
/// # <a id="warning"></a>警告
///
/// 在有些系统上，必须调用 [`wait`] 或类似的函数，操作系统才会
/// 释放资源。一个已经终止但还没有被等待的进程
/// 仍然以“僵尸”的形式存在。留下太多僵尸可能会耗尽
/// 全局资源（例如进程 ID）。
///
/// 标准库*不会*自动等待子进程（即使
/// `Child` 被 drop 了也不会），这要由应用程序的开发者来
/// 做。因此，在没有先等待子进程的情况下就 drop `Child` 句柄，
/// 在长时间运行的应用程序中是不推荐的。
///
/// # <a id="examples"></a>示例
///
/// ```should_panic
/// use std::process::Command;
///
/// let mut child = Command::new("/bin/cat")
///     .arg("file.txt")
///     .spawn()
///     .expect("child should spawn");
///
/// let ecode = child.wait().expect("child should be running");
///
/// assert!(ecode.success());
/// ```
///
/// [`wait`]: Child::wait
#[stable(feature = "process", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "Child")]
pub struct Child {
    pub(crate) handle: imp::Process,

    /// 用来向子进程的标准输入（stdin）写入的句柄，如果它
    /// 已被捕获的话。你可能会发现这样做很有帮助：
    ///
    /// ```ignore (incomplete)
    /// let stdin = child.stdin.take().expect("handle should be present");
    /// ```
    ///
    /// 这样可以避免部分移动 `child`，从而避免把自己挡住，不能调用
    /// `child` 上的函数，同时使用 `stdin`。
    #[stable(feature = "process", since = "1.0.0")]
    pub stdin: Option<ChildStdin>,

    /// 用来从子进程的标准输出（stdout）读取的句柄，如果它
    /// 已被捕获的话。你可能会发现这样做很有帮助：
    ///
    /// ```ignore (incomplete)
    /// let stdout = child.stdout.take().expect("handle should be present");
    /// ```
    ///
    /// 这样可以避免部分移动 `child`，从而避免把自己挡住，不能调用
    /// `child` 上的函数，同时使用 `stdout`。
    #[stable(feature = "process", since = "1.0.0")]
    pub stdout: Option<ChildStdout>,

    /// 用来从子进程的标准错误（stderr）读取的句柄，如果它
    /// 已被捕获的话。你可能会发现这样做很有帮助：
    ///
    /// ```ignore (incomplete)
    /// let stderr = child.stderr.take().expect("handle should be present");
    /// ```
    ///
    /// 这样可以避免部分移动 `child`，从而避免把自己挡住，不能调用
    /// `child` 上的函数，同时使用 `stderr`。
    #[stable(feature = "process", since = "1.0.0")]
    pub stderr: Option<ChildStderr>,
}

impl AsInner<imp::Process> for Child {
    #[inline]
    fn as_inner(&self) -> &imp::Process {
        &self.handle
    }
}

impl FromInner<(imp::Process, StdioPipes)> for Child {
    fn from_inner((handle, io): (imp::Process, StdioPipes)) -> Child {
        Child {
            handle,
            stdin: io.stdin.map(ChildStdin::from_inner),
            stdout: io.stdout.map(ChildStdout::from_inner),
            stderr: io.stderr.map(ChildStderr::from_inner),
        }
    }
}

impl IntoInner<imp::Process> for Child {
    fn into_inner(self) -> imp::Process {
        self.handle
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for Child {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Child")
            .field("stdin", &self.stdin)
            .field("stdout", &self.stdout)
            .field("stderr", &self.stderr)
            .finish_non_exhaustive()
    }
}

/// 连接到一个被启动的进程的管道。
///
/// 用来在这个模块和 [`imp`] 之间传递管道句柄。
pub(crate) struct StdioPipes {
    pub stdin: Option<imp::ChildPipe>,
    pub stdout: Option<imp::ChildPipe>,
    pub stderr: Option<imp::ChildPipe>,
}

/// 指向子进程标准输入（stdin）的一个句柄。
///
/// 这个结构用在 [`Child`] 的 [`stdin`] 字段里。
///
/// 当一个 `ChildStdin` 实例被 [drop][dropped] 时，这个 `ChildStdin` 底层的
/// 文件句柄会被关闭。如果子进程在此之前阻塞在输入上，
/// drop 之后它就会被解除阻塞。
///
/// [`stdin`]: Child::stdin
/// [dropped]: Drop
#[stable(feature = "process", since = "1.0.0")]
pub struct ChildStdin {
    inner: imp::ChildPipe,
}

// In addition to the `impl`s here, `ChildStdin` also has `impl`s for
// `AsFd`/`From<OwnedFd>`/`Into<OwnedFd>` and
// `AsRawFd`/`IntoRawFd`/`FromRawFd`, on Unix and WASI, and
// `AsHandle`/`From<OwnedHandle>`/`Into<OwnedHandle>` and
// `AsRawHandle`/`IntoRawHandle`/`FromRawHandle` on Windows.

#[stable(feature = "process", since = "1.0.0")]
impl Write for ChildStdin {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&*self).write(buf)
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        (&*self).write_vectored(bufs)
    }

    fn is_write_vectored(&self) -> bool {
        io::Write::is_write_vectored(&self)
    }

    #[inline]
    fn flush(&mut self) -> io::Result<()> {
        (&*self).flush()
    }
}

#[stable(feature = "write_mt", since = "1.48.0")]
impl Write for &ChildStdin {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.inner.write_vectored(bufs)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    #[inline]
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl AsInner<imp::ChildPipe> for ChildStdin {
    #[inline]
    fn as_inner(&self) -> &imp::ChildPipe {
        &self.inner
    }
}

impl IntoInner<imp::ChildPipe> for ChildStdin {
    fn into_inner(self) -> imp::ChildPipe {
        self.inner
    }
}

impl FromInner<imp::ChildPipe> for ChildStdin {
    fn from_inner(pipe: imp::ChildPipe) -> ChildStdin {
        ChildStdin { inner: pipe }
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for ChildStdin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChildStdin").finish_non_exhaustive()
    }
}

/// 指向子进程标准输出（stdout）的一个句柄。
///
/// 这个结构用在 [`Child`] 的 [`stdout`] 字段里。
///
/// 当一个 `ChildStdout` 实例被 [drop][dropped] 时，这个 `ChildStdout`
/// 底层的文件句柄会被关闭。
///
/// [`stdout`]: Child::stdout
/// [dropped]: Drop
#[stable(feature = "process", since = "1.0.0")]
pub struct ChildStdout {
    inner: imp::ChildPipe,
}

// In addition to the `impl`s here, `ChildStdout` also has `impl`s for
// `AsFd`/`From<OwnedFd>`/`Into<OwnedFd>` and
// `AsRawFd`/`IntoRawFd`/`FromRawFd`, on Unix and WASI, and
// `AsHandle`/`From<OwnedHandle>`/`Into<OwnedHandle>` and
// `AsRawHandle`/`IntoRawHandle`/`FromRawHandle` on Windows.

#[stable(feature = "process", since = "1.0.0")]
impl Read for ChildStdout {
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
}

impl AsInner<imp::ChildPipe> for ChildStdout {
    #[inline]
    fn as_inner(&self) -> &imp::ChildPipe {
        &self.inner
    }
}

impl IntoInner<imp::ChildPipe> for ChildStdout {
    fn into_inner(self) -> imp::ChildPipe {
        self.inner
    }
}

impl FromInner<imp::ChildPipe> for ChildStdout {
    fn from_inner(pipe: imp::ChildPipe) -> ChildStdout {
        ChildStdout { inner: pipe }
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for ChildStdout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChildStdout").finish_non_exhaustive()
    }
}

/// 指向子进程标准错误的一个句柄。
///
/// 这个结构用在 [`Child`] 的 [`stderr`] 字段里。
///
/// 当一个 `ChildStderr` 实例被 [drop][dropped] 时，这个 `ChildStderr`
/// 底层的文件句柄会被关闭。
///
/// [`stderr`]: Child::stderr
/// [dropped]: Drop
#[stable(feature = "process", since = "1.0.0")]
pub struct ChildStderr {
    inner: imp::ChildPipe,
}

// In addition to the `impl`s here, `ChildStderr` also has `impl`s for
// `AsFd`/`From<OwnedFd>`/`Into<OwnedFd>` and
// `AsRawFd`/`IntoRawFd`/`FromRawFd`, on Unix and WASI, and
// `AsHandle`/`From<OwnedHandle>`/`Into<OwnedHandle>` and
// `AsRawHandle`/`IntoRawHandle`/`FromRawHandle` on Windows.

#[stable(feature = "process", since = "1.0.0")]
impl Read for ChildStderr {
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
}

impl AsInner<imp::ChildPipe> for ChildStderr {
    #[inline]
    fn as_inner(&self) -> &imp::ChildPipe {
        &self.inner
    }
}

impl IntoInner<imp::ChildPipe> for ChildStderr {
    fn into_inner(self) -> imp::ChildPipe {
        self.inner
    }
}

impl FromInner<imp::ChildPipe> for ChildStderr {
    fn from_inner(pipe: imp::ChildPipe) -> ChildStderr {
        ChildStderr { inner: pipe }
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for ChildStderr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChildStderr").finish_non_exhaustive()
    }
}

/// 一个进程建造者，提供精细的控制，
/// 决定一个新进程应该怎样被启动。
///
/// 默认的配置可以
/// 用 `Command::new(program)` 来生成，其中 `program` 给出要执行的
/// 程序的路径。在启动之前，额外的建造者方法可以
/// 改变配置（例如添加参数）：
///
/// ```
/// # if cfg!(all(not(all(target_vendor = "apple", not(target_os = "macos"))), not(skip_unsupported_miri_tests))) {
/// use std::process::Command;
///
/// let output = if cfg!(target_os = "windows") {
///     Command::new("cmd")
///         .args(["/C", "echo hello"])
///         .output()
///         .expect("process should execute successfully")
/// } else {
///     Command::new("sh")
///         .arg("-c")
///         .arg("echo hello")
///         .output()
///         .expect("process should execute successfully")
/// };
///
/// let hello = output.stdout;
/// # }
/// ```
///
/// `Command` 可以被复用来启动多个进程。建造者方法
/// 改变命令，而不需要立即启动进程。
///
/// ```no_run
/// use std::process::Command;
///
/// let mut echo_hello = Command::new("sh");
/// echo_hello.arg("-c").arg("echo hello");
/// let hello_1 = echo_hello.output().expect("process should execute successfully");
/// let hello_2 = echo_hello.output().expect("process should execute successfully");
/// ```
///
/// 类似地，你可以在启动了一个进程之后调用建造者方法，然后
/// 用修改后的设置启动一个新的进程。
///
/// ```no_run
/// use std::process::Command;
///
/// let mut list_dir = Command::new("ls");
///
/// // Execute `ls` in the current directory of the program.
/// list_dir.status().expect("process should execute successfully");
///
/// println!();
///
/// // Change `ls` to execute in the root directory.
/// list_dir.current_dir("/");
///
/// // And then execute `ls` again but in the root directory.
/// list_dir.status().expect("process should execute successfully");
/// ```
#[stable(feature = "process", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "Command")]
pub struct Command {
    inner: imp::Command,
}

impl Command {
    /// 构造一个新的 `Command`，用来启动位于
    /// 路径 `program` 的程序，默认配置如下：
    ///
    /// * 不带任何参数
    /// * 继承当前进程的环境
    /// * 继承当前进程的工作目录
    /// * 对 [`spawn`] 或 [`status`] 继承标准输入/输出/错误，但对 [`output`] 创建管道
    ///
    /// [`spawn`]: Self::spawn
    /// [`status`]: Self::status
    /// [`output`]: Self::output
    ///
    /// 提供建造者方法来改变这些默认值，
    /// 或者用其他方式配置进程。
    ///
    /// 如果 `program` 包含路径分隔符，它会被解释为一个绝对
    /// 路径，或者一个从当前工作目录开始的相对路径。
    /// 如果 `program` 不包含路径分隔符，`PATH` 环境变量
    /// 会以操作系统定义的方式被搜索。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 下面的细节描述的是目前的行为，但这些细节
    /// 在将来的 Rust 版本中可能会改变。
    ///
    /// 在 Unix 上，搜索的 `PATH` 来自子进程的环境：
    ///
    /// - 如果环境没有被修改，子进程会继承父进程的
    ///   `PATH`，搜索的就是它。
    /// - 如果通过 [`env`] 显式设置了 `PATH`，搜索的就是这个新值。
    /// - 如果 [`env_clear`] 或 [`env_remove`] 移除了 `PATH` 而
    ///   没有替代值，`execvp` 会回退到一个操作系统定义的默认值（通常是
    ///   `/bin:/usr/bin`），而**不是**父进程的 `PATH`。这可能找不到
    ///   依赖父进程 `PATH` 的程序。
    ///
    /// 为了避免意外，请使用绝对路径，或者显式设置 `PATH`，
    /// 在修改子进程的环境时，在 `Command` 上设置。
    ///
    /// 在 Windows 上，Rust 会在启动之前解析可执行文件的路径，而不是
    /// 把名字交给 `CreateProcessW` 去解析。当
    /// `program` 不包含路径分隔符时，会搜索以下位置，
    /// 顺序是：
    ///
    /// 1. 子进程的 `PATH`，如果通过 [`env`] 显式设置了的话。
    /// 2. 当前可执行文件所在的目录。
    /// 3. 系统目录（`GetSystemDirectoryW`）。
    /// 4. Windows 目录（`GetWindowsDirectoryW`）。
    /// 5. 父进程的 `PATH`。
    ///
    /// 注意：当 `PATH` 通过 [`env_clear`] 或 [`env_remove`] 被清空时，
    /// 在 Windows 上，会跳过第 1 步，但父进程的 `PATH` 仍然会
    /// 在第 5 步被搜索，这和 Unix 上不同。
    ///
    /// 对于可执行文件，可以省略 `.exe` 扩展名。带有
    /// 其他扩展名的文件必须带上扩展名，否则它们不会被
    /// 找到。注意，这个行为有一些已知的限制
    /// （见 issue #37519）。
    ///
    /// [`env`]: Self::env
    /// [`env_remove`]: Self::env_remove
    /// [`env_clear`]: Self::env_clear
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// Command::new("sh")
    ///     .spawn()
    ///     .expect("sh command should start");
    /// ```
    ///
    /// # <a id="caveats"></a>注意事项
    ///
    /// [`Command::new`] 只打算接受程序的路径。如果你把程序
    /// 路径和参数一起传入，例如 `Command::new("ls -l").spawn()`，它会试图按字面
    /// 搜索 `ls -l`。参数需要单独传递，例如通过 [`arg`] 或
    /// [`args`]。
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// Command::new("ls")
    ///     .arg("-l") // arg passed separately
    ///     .spawn()
    ///     .expect("ls command should start");
    /// ```
    ///
    /// [`arg`]: Self::arg
    /// [`args`]: Self::args
    #[stable(feature = "process", since = "1.0.0")]
    pub fn new<S: AsRef<OsStr>>(program: S) -> Command {
        Command { inner: imp::Command::new(program.as_ref()) }
    }

    /// 添加一个要传给程序的参数。
    ///
    /// 每次使用只能传递一个参数。所以不要这样写：
    ///
    /// ```no_run
    /// # std::process::Command::new("sh")
    /// .arg("-C /path/to/repo")
    /// # ;
    /// ```
    ///
    /// 而应该这样用：
    ///
    /// ```no_run
    /// # std::process::Command::new("sh")
    /// .arg("-C")
    /// .arg("/path/to/repo")
    /// # ;
    /// ```
    ///
    /// 要传递多个参数，请参阅 [`args`]。
    ///
    /// [`args`]: Command::args
    ///
    /// 注意，参数不会经过 shell，而是
    /// 按字面传给程序。这意味着像引号、
    /// 转义字符、单词拆分、通配符模式、变量替换
    /// 等这样的 shell 语法都没有效果。
    ///
    /// <div class="warning">
    ///
    /// 在 Windows 上，对不受信任的输入要小心。大多数应用程序使用
    /// 标准的约定来解码传给它们的参数。这些应用程序可以
    /// 安全地对它们使用 `arg`。不过，有些应用程序，例如 `cmd.exe` 和 `.bat` 文件，
    /// 使用非标准的参数解码方式。因此它们容易受到
    /// 恶意输入的攻击。
    ///
    /// 对于 `cmd.exe`，这一点尤其重要，因为恶意的
    /// 参数可能会运行任意的 shell 命令。
    ///
    /// 更多细节请参阅 [Windows 参数拆分][windows-args]，
    /// 如果要手动实现非标准的参数编码，请参阅 [`raw_arg`]。
    ///
    /// [`raw_arg`]: crate::os::windows::process::CommandExt::raw_arg
    /// [windows-args]: crate::process#windows-argument-splitting
    ///
    /// </div>
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// Command::new("ls")
    ///     .arg("-l")
    ///     .arg("-a")
    ///     .spawn()
    ///     .expect("ls command should start");
    /// ```
    #[stable(feature = "process", since = "1.0.0")]
    pub fn arg<S: AsRef<OsStr>>(&mut self, arg: S) -> &mut Command {
        self.inner.arg(arg.as_ref());
        self
    }

    /// 添加多个要传给程序的参数。
    ///
    /// 要传递单个参数，请参阅 [`arg`]。
    ///
    /// [`arg`]: Command::arg
    ///
    /// 注意，这些参数不会经过 shell，而是
    /// 按字面传给程序。这意味着像引号、
    /// 转义字符、单词拆分、通配符模式、变量替换
    /// 等这样的 shell 语法都没有效果。
    ///
    /// <div class="warning">
    ///
    /// 在 Windows 上，对不受信任的输入要小心。大多数应用程序使用
    /// 标准的约定来解码传给它们的参数。这些应用程序可以
    /// 安全地对它们使用 `arg`。不过，有些应用程序，例如 `cmd.exe` 和 `.bat` 文件，
    /// 使用非标准的参数解码方式。因此它们容易受到
    /// 恶意输入的攻击。
    ///
    /// 对于 `cmd.exe`，这一点尤其重要，因为恶意的
    /// 参数可能会运行任意的 shell 命令。
    ///
    /// 更多细节请参阅 [Windows 参数拆分][windows-args]，
    /// 如果要手动实现非标准的参数编码，请参阅 [`raw_arg`]。
    ///
    /// [`raw_arg`]: crate::os::windows::process::CommandExt::raw_arg
    /// [windows-args]: crate::process#windows-argument-splitting
    ///
    /// </div>
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// Command::new("ls")
    ///     .args(["-l", "-a"])
    ///     .spawn()
    ///     .expect("ls command should start");
    /// ```
    #[stable(feature = "process", since = "1.0.0")]
    pub fn args<I, S>(&mut self, args: I) -> &mut Command
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        for arg in args {
            self.arg(arg.as_ref());
        }
        self
    }

    /// 插入或更新一个显式的环境变量映射。
    ///
    /// 这个方法让你可以为被启动的进程添加一个环境变量映射，或者
    /// 覆盖之前设置的值。你可以用 [`Command::envs`] 同时设置多个环境
    /// 变量。
    ///
    /// 默认情况下，子进程会从它们的父进程继承环境变量。
    /// 用 [`Command::env`] 显式设置的环境变量优先于继承的
    /// 变量。你可以完全禁用环境变量的继承，使用
    /// [`Command::env_clear`]，或者对单个键使用 [`Command::env_remove`]。
    ///
    /// 注意，在 Windows 上，环境变量的名字不区分大小写（但
    /// 保留大小写），在所有其他平台上区分大小写。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// Command::new("ls")
    ///     .env("PATH", "/bin")
    ///     .spawn()
    ///     .expect("ls command should start");
    /// ```
    #[stable(feature = "process", since = "1.0.0")]
    pub fn env<K, V>(&mut self, key: K, val: V) -> &mut Command
    where
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
    {
        self.inner.env_mut().set(key.as_ref(), val.as_ref());
        self
    }

    /// 插入或更新多个显式的环境变量映射。
    ///
    /// 这个方法让你可以为被启动的进程添加多个环境变量映射，
    /// 或者覆盖之前设置的值。你可以用 [`Command::env`] 设置单个环境
    /// 变量。
    ///
    /// 默认情况下，子进程会从它们的父进程继承环境变量。
    /// 用 [`Command::envs`] 显式设置的环境变量优先于继承的
    /// 变量。你可以完全禁用环境变量的继承，使用
    /// [`Command::env_clear`]，或者对单个键使用 [`Command::env_remove`]。
    ///
    /// 注意，在 Windows 上，环境变量的名字不区分大小写（但保留大小写），
    /// 在所有其他平台上区分大小写。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::{Command, Stdio};
    /// use std::env;
    /// use std::collections::HashMap;
    ///
    /// let filtered_env : HashMap<String, String> =
    ///     env::vars().filter(|&(ref k, _)|
    ///         k == "TERM" || k == "TZ" || k == "LANG" || k == "PATH"
    ///     ).collect();
    ///
    /// Command::new("printenv")
    ///     .stdin(Stdio::null())
    ///     .stdout(Stdio::inherit())
    ///     .env_clear()
    ///     .envs(&filtered_env)
    ///     .spawn()
    ///     .expect("printenv command should start");
    /// ```
    #[stable(feature = "command_envs", since = "1.19.0")]
    pub fn envs<I, K, V>(&mut self, vars: I) -> &mut Command
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<OsStr>,
        V: AsRef<OsStr>,
    {
        for (ref key, ref val) in vars {
            self.inner.env_mut().set(key.as_ref(), val.as_ref());
        }
        self
    }

    /// 移除一个显式设置的环境变量，并阻止从父
    /// 进程继承它。
    ///
    /// 这个方法会移除通过
    /// [`Command::env`] 或 [`Command::envs`] 设置的某个环境变量的显式值。此外，它还会阻止被启动的子
    /// 进程从它的父进程继承那个环境变量。
    ///
    /// 在调用 [`Command::env_remove`] 之后，来自
    /// [`Command::get_envs`] 的和它的键关联的值会是 [`None`]。
    ///
    /// 要清除所有显式设置的环境变量并禁用所有环境变量的
    /// 继承，你可以使用 [`Command::env_clear`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 防止任何继承来的 `GIT_DIR` 变量改变 `git` 命令的目标，
    /// 同时允许所有其他变量，例如 `GIT_AUTHOR_NAME`。
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// Command::new("git")
    ///     .arg("commit")
    ///     .env_remove("GIT_DIR")
    ///     .spawn()?;
    /// # std::io::Result::Ok(())
    /// ```
    #[stable(feature = "process", since = "1.0.0")]
    pub fn env_remove<K: AsRef<OsStr>>(&mut self, key: K) -> &mut Command {
        self.inner.env_mut().remove(key.as_ref());
        self
    }

    /// 清除所有显式设置的环境变量，并阻止继承任何父进程
    /// 环境变量。
    ///
    /// 这个方法会移除所有通过 [`Command::env`]
    /// 或 [`Command::envs`] 显式添加的环境变量。此外，它还会阻止被启动的子进程
    /// 从它的父进程继承任何环境变量。
    ///
    /// 在调用 [`Command::env_clear`] 之后，来自 [`Command::get_envs`] 的迭代器
    /// 会是空的。
    ///
    /// 你可以用 [`Command::env_remove`] 来清除单个映射。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `sort` 的行为会受到 `LANG` 和 `LC_*` 环境变量的影响。
    /// 清空环境会让 `sort` 的行为不再依赖于父进程的语言。
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// Command::new("sort")
    ///     .arg("file.txt")
    ///     .env_clear()
    ///     .spawn()?;
    /// # std::io::Result::Ok(())
    /// ```
    #[stable(feature = "process", since = "1.0.0")]
    pub fn env_clear(&mut self) -> &mut Command {
        self.inner.env_mut().clear();
        self
    }

    /// 设置子进程的工作目录。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 如果程序路径是相对的（例如，`"./script.sh"`），那么
    /// 它应该被解释为相对于父进程的工作目录，还是
    /// 相对于 `current_dir`，是有歧义的。这种情况下的
    /// 行为是平台特有的，而且不稳定，建议改用
    /// [`canonicalize`] 来得到一个绝对的程序路径。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// Command::new("ls")
    ///     .current_dir("/bin")
    ///     .spawn()
    ///     .expect("ls command should start");
    /// ```
    ///
    /// [`canonicalize`]: crate::fs::canonicalize
    #[stable(feature = "process", since = "1.0.0")]
    pub fn current_dir<P: AsRef<Path>>(&mut self, dir: P) -> &mut Command {
        self.inner.cwd(dir.as_ref().as_ref());
        self
    }

    /// 对子进程的标准输入（stdin）句柄的配置。
    ///
    /// 和 [`spawn`] 或 [`status`] 一起使用时默认为 [`inherit`]，
    /// 和 [`output`] 一起使用时默认为 [`piped`]。
    ///
    /// [`inherit`]: Stdio::inherit
    /// [`piped`]: Stdio::piped
    /// [`spawn`]: Self::spawn
    /// [`status`]: Self::status
    /// [`output`]: Self::output
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::{Command, Stdio};
    ///
    /// Command::new("ls")
    ///     .stdin(Stdio::null())
    ///     .spawn()
    ///     .expect("ls command should start");
    /// ```
    #[stable(feature = "process", since = "1.0.0")]
    pub fn stdin<T: Into<Stdio>>(&mut self, cfg: T) -> &mut Command {
        self.inner.stdin(cfg.into().0);
        self
    }

    /// 对子进程的标准输出（stdout）句柄的配置。
    ///
    /// 和 [`spawn`] 或 [`status`] 一起使用时默认为 [`inherit`]，
    /// 和 [`output`] 一起使用时默认为 [`piped`]。
    ///
    /// [`inherit`]: Stdio::inherit
    /// [`piped`]: Stdio::piped
    /// [`spawn`]: Self::spawn
    /// [`status`]: Self::status
    /// [`output`]: Self::output
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::{Command, Stdio};
    ///
    /// Command::new("ls")
    ///     .stdout(Stdio::null())
    ///     .spawn()
    ///     .expect("ls command should start");
    /// ```
    #[stable(feature = "process", since = "1.0.0")]
    pub fn stdout<T: Into<Stdio>>(&mut self, cfg: T) -> &mut Command {
        self.inner.stdout(cfg.into().0);
        self
    }

    /// 对子进程的标准错误（stderr）句柄的配置。
    ///
    /// 和 [`spawn`] 或 [`status`] 一起使用时默认为 [`inherit`]，
    /// 和 [`output`] 一起使用时默认为 [`piped`]。
    ///
    /// [`inherit`]: Stdio::inherit
    /// [`piped`]: Stdio::piped
    /// [`spawn`]: Self::spawn
    /// [`status`]: Self::status
    /// [`output`]: Self::output
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::{Command, Stdio};
    ///
    /// Command::new("ls")
    ///     .stderr(Stdio::null())
    ///     .spawn()
    ///     .expect("ls command should start");
    /// ```
    #[stable(feature = "process", since = "1.0.0")]
    pub fn stderr<T: Into<Stdio>>(&mut self, cfg: T) -> &mut Command {
        self.inner.stderr(cfg.into().0);
        self
    }

    /// 把这个命令作为子进程执行，返回指向它的句柄。
    ///
    /// 默认情况下，标准输入、标准输出和标准错误都从父进程继承。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果子进程无法被启动，这个方法会返回一个 [`io::Error`]。
    /// 常见的原因包括：
    ///
    /// * 找不到这个程序（例如，它不存在，或者，
    ///   当给定的是一个不带路径的名字时，它不在 `PATH` 里）；
    /// * 当前进程没有执行这个程序的权限
    ///   （例如，这个文件没有被标为可执行，或者执行
    ///   被 `seccomp` 之类的安全策略拒绝了）；
    /// * 操作系统无法创建新进程，因为
    ///   资源耗尽（例如，达到了进程数的
    ///   限制）。
    ///
    /// 只有在子进程被启动
    /// 的过程中发生的失败才会返回错误。一旦子进程成功启动了，之后
    /// 发生在它身上的任何事情——包括被信号终止——都会
    /// 通过它的 [`ExitStatus`] 来报告，而不是作为启动
    /// 方法的错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// Command::new("ls")
    ///     .spawn()
    ///     .expect("ls command should start");
    /// ```
    #[stable(feature = "process", since = "1.0.0")]
    pub fn spawn(&mut self) -> io::Result<Child> {
        self.inner.spawn(imp::Stdio::Inherit, true).map(Child::from_inner)
    }

    /// 把这个命令作为子进程执行，等待它结束，并
    /// 收集它的所有输出。
    ///
    /// 默认情况下，标准输出和标准错误会被捕获（并用来提供
    /// 得到的输出）。标准输入不从父进程继承，子进程
    /// 任何试图从标准输入流读取的行为，都会导致
    /// 这个流立即关闭。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 和 [`spawn`] 一样，如果子进程无法被启动，这个方法会返回一个 [`io::Error`]；
    /// 常见的原因请参阅 [`spawn`]。
    /// 如果读取子进程的输出或者等待子进程
    /// 失败，它也可能返回一个错误。
    ///
    /// 注意，如果子进程运行了
    /// 然后不成功地退出，或者被信号终止，这个方法**不会**返回错误。在这些情况下，
    /// 它仍然返回 [`Ok`]，结果体现在
    /// 返回的 [`Output`] 里存的 [`ExitStatus`] 中。
    ///
    /// [`spawn`]: Command::spawn
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```should_panic
    /// use std::process::Command;
    /// use std::io::{self, Write};
    /// let output = Command::new("/bin/cat")
    ///     .arg("file.txt")
    ///     .output()?;
    ///
    /// println!("status: {}", output.status);
    /// io::stdout().write_all(&output.stdout)?;
    /// io::stderr().write_all(&output.stderr)?;
    ///
    /// assert!(output.status.success());
    /// # io::Result::Ok(())
    /// ```
    #[stable(feature = "process", since = "1.0.0")]
    pub fn output(&mut self) -> io::Result<Output> {
        let (status, stdout, stderr) = imp::output(&mut self.inner)?;
        Ok(Output { status: ExitStatus(status), stdout, stderr })
    }

    /// 把一个命令作为子进程执行，等待它结束，并
    /// 收集它的状态。
    ///
    /// 默认情况下，标准输入、标准输出和标准错误都从父进程继承。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 和 [`spawn`] 一样，如果子进程无法被启动，这个方法会返回一个 [`io::Error`]；
    /// 常见的原因请参阅 [`spawn`]。
    /// 如果等待子进程失败，它也可能返回一个错误。
    ///
    /// 注意，如果子进程运行了
    /// 然后不成功地退出，或者被信号终止，这个方法**不会**返回错误。在这些情况下，
    /// 它仍然返回 [`Ok`]，结果体现在返回的
    /// [`ExitStatus`] 中。
    ///
    /// [`spawn`]: Command::spawn
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```should_panic
    /// use std::process::Command;
    ///
    /// let status = Command::new("/bin/cat")
    ///     .arg("file.txt")
    ///     .status()
    ///     .expect("process should execute successfully");
    ///
    /// println!("process finished with: {status}");
    ///
    /// assert!(status.success());
    /// ```
    #[stable(feature = "process", since = "1.0.0")]
    pub fn status(&mut self) -> io::Result<ExitStatus> {
        imp::status(&mut self.inner).map(ExitStatus)
    }

    /// 返回传给 [`Command::new`] 的程序路径。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::process::Command;
    ///
    /// let cmd = Command::new("echo");
    /// assert_eq!(cmd.get_program(), "echo");
    /// ```
    #[must_use]
    #[stable(feature = "command_access", since = "1.57.0")]
    pub fn get_program(&self) -> &OsStr {
        self.inner.get_program()
    }

    /// 返回一个迭代器，遍历将被传给程序的参数。
    ///
    /// 这不包括作为第一个参数的程序路径；
    /// 它只包括用 [`Command::arg`] 和
    /// [`Command::args`] 指定的参数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsStr;
    /// use std::process::Command;
    ///
    /// let mut cmd = Command::new("echo");
    /// cmd.arg("first").arg("second");
    /// let args: Vec<&OsStr> = cmd.get_args().collect();
    /// assert_eq!(args, &["first", "second"]);
    /// ```
    #[stable(feature = "command_access", since = "1.57.0")]
    pub fn get_args(&self) -> CommandArgs<'_> {
        CommandArgs { inner: self.inner.get_args() }
    }

    /// 返回一个迭代器，遍历为子进程显式设置的环境变量。
    ///
    /// 用 [`Command::env`]、[`Command::envs`] 和
    /// [`Command::env_remove`] 显式设置的环境变量可以用这个方法取回。
    ///
    /// 注意，这个输出不包括从父
    /// 进程继承的环境变量。要查看包括从父进程继承的
    /// 环境变量在内的完整环境变量列表，请使用 [`Command::get_resolved_envs`]。
    ///
    /// 每个元素是一个键/值元组 `(&OsStr, Option<&OsStr>)`。[`None`] 值
    /// 表示它的键是通过 [`Command::env_remove`] 显式移除的。和
    /// [`None`] 值关联的键将不再从它的父进程继承。
    ///
    /// 空的迭代器可能表示没有添加任何显式映射，也可能表示
    /// 调用过 [`Command::env_clear`]。在调用 [`Command::env_clear`] 之后，子进程
    /// 将不会从它的父进程继承任何环境变量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # if cfg!(all(windows, skip_unsupported_miri_tests)) { return; }
    /// use std::ffi::OsStr;
    /// use std::process::Command;
    ///
    /// let mut cmd = Command::new("ls");
    /// cmd.env("TERM", "dumb").env_remove("TZ");
    /// let envs: Vec<(&OsStr, Option<&OsStr>)> = cmd.get_envs().collect();
    /// assert_eq!(envs, &[
    ///     (OsStr::new("TERM"), Some(OsStr::new("dumb"))),
    ///     (OsStr::new("TZ"), None)
    /// ]);
    /// ```
    #[stable(feature = "command_access", since = "1.57.0")]
    pub fn get_envs(&self) -> CommandEnvs<'_> {
        CommandEnvs { iter: self.inner.get_envs() }
    }

    /// 返回一个迭代器，遍历进程启动时将被设置的环境变量。
    ///
    /// 这返回的是如果在调用这个方法的那一刻执行这个命令，环境会是什么样子。
    /// 返回的环境包括：
    /// - 从父进程继承的所有环境变量（除非调用过 [`Command::env_clear`]）
    /// - 通过 [`Command::env`] 或 [`Command::envs`] 显式设置的所有环境变量
    /// - 不包括通过 [`Command::env_remove`] 移除的任何环境变量
    ///
    /// 注意，返回的环境是调用这个方法那一刻的一个快照，不会
    /// 反映 `Command` 或父进程的环境之后
    /// 的任何改变。此外，它也不会反映在 `pre_exec` 钩子中所做的改变（在 Unix 平台上）。
    ///
    /// 每个元素是一个元组 `(OsString, OsString)`，表示一个环境变量的键和值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(command_resolved_envs)]
    /// # if cfg!(all(windows, skip_unsupported_miri_tests)) { return; }
    /// use std::process::Command;
    /// use std::ffi::{OsString, OsStr};
    /// use std::env;
    /// use std::collections::HashMap;
    ///
    /// let mut cmd = Command::new("ls");
    /// cmd.env("TZ", "UTC");
    /// unsafe { env::set_var("EDITOR", "vim"); }
    ///
    /// let resolved: HashMap<OsString, OsString> = cmd.get_resolved_envs().collect();
    /// assert_eq!(resolved.get(OsStr::new("TZ")), Some(&OsString::from("UTC")));
    /// assert_eq!(resolved.get(OsStr::new("EDITOR")), Some(&OsString::from("vim")));
    /// ```
    #[unstable(feature = "command_resolved_envs", issue = "149070")]
    pub fn get_resolved_envs(&self) -> CommandResolvedEnvs {
        self.inner.get_resolved_envs()
    }

    /// 返回子进程的工作目录。
    ///
    /// 如果工作目录不会被改变，这就返回 [`None`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    /// use std::process::Command;
    ///
    /// let mut cmd = Command::new("ls");
    /// assert_eq!(cmd.get_current_dir(), None);
    /// cmd.current_dir("/bin");
    /// assert_eq!(cmd.get_current_dir(), Some(Path::new("/bin")));
    /// ```
    #[must_use]
    #[stable(feature = "command_access", since = "1.57.0")]
    pub fn get_current_dir(&self) -> Option<&Path> {
        self.inner.get_current_dir()
    }

    /// 返回是否会为子进程清空环境。
    ///
    /// 如果调用过 [`Command::env_clear`]，这就返回 `true`，否则返回 `false`。
    /// 为 `true` 时，子进程将不会从
    /// 它的父进程继承任何环境变量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(command_resolved_envs)]
    /// use std::process::Command;
    ///
    /// let mut cmd = Command::new("ls");
    /// assert_eq!(cmd.get_env_clear(), false);
    ///
    /// cmd.env_clear();
    /// assert_eq!(cmd.get_env_clear(), true);
    /// ```
    #[must_use]
    #[unstable(feature = "command_resolved_envs", issue = "149070")]
    pub fn get_env_clear(&self) -> bool {
        self.inner.get_env_clear()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for Command {
    /// 把一个 Command 的程序和参数格式化后用于显示。任何
    /// 非 utf8 数据都会被转义，或者用
    /// [utf8 替换字符][utf8 replacement character] 有损地转换。
    ///
    /// 默认的格式近似于在 shell 中调用这个程序及其
    /// 参数的样子。它不包括大多数其他命令属性。输出不保证能用
    /// （例如，因为缺少 shell 转义，或者路径解析上的差异）。
    /// 在有些平台上，你可以使用[替代语法][the alternate syntax]来显示更多的字段。
    ///
    /// 注意，debug 的实现是平台特有的。
    ///
    /// [the alternate syntax]: fmt#sign0
    /// [utf8 replacement character]: char::REPLACEMENT_CHARACTER
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

impl AsInner<imp::Command> for Command {
    #[inline]
    fn as_inner(&self) -> &imp::Command {
        &self.inner
    }
}

impl AsInnerMut<imp::Command> for Command {
    #[inline]
    fn as_inner_mut(&mut self) -> &mut imp::Command {
        &mut self.inner
    }
}

/// 一个遍历命令参数的迭代器。
///
/// 这个结构是由 [`Command::get_args`] 创建的。更多信息
/// 请参阅它的文档。
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[stable(feature = "command_access", since = "1.57.0")]
#[derive(Debug)]
pub struct CommandArgs<'a> {
    inner: imp::CommandArgs<'a>,
}

#[stable(feature = "command_access", since = "1.57.0")]
impl<'a> Iterator for CommandArgs<'a> {
    type Item = &'a OsStr;
    fn next(&mut self) -> Option<&'a OsStr> {
        self.inner.next()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

#[stable(feature = "command_access", since = "1.57.0")]
impl<'a> ExactSizeIterator for CommandArgs<'a> {
    fn len(&self) -> usize {
        self.inner.len()
    }
    fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

const fn assert_send<T: core::marker::Send>() {}
const fn assert_sync<T: core::marker::Sync>() {}

const _: () = assert_send::<CommandArgs<'static>>();
const _: () = assert_sync::<CommandArgs<'static>>();

/// 一个遍历命令环境变量的迭代器。
///
/// 这个结构是由
/// [`Command::get_envs`][crate::process::Command::get_envs] 创建的。更多信息
/// 请参阅它的文档。
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[stable(feature = "command_access", since = "1.57.0")]
pub struct CommandEnvs<'a> {
    iter: imp::CommandEnvs<'a>,
}

#[stable(feature = "command_access", since = "1.57.0")]
impl<'a> Iterator for CommandEnvs<'a> {
    type Item = (&'a OsStr, Option<&'a OsStr>);

    fn next(&mut self) -> Option<Self::Item> {
        self.iter.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

#[stable(feature = "command_access", since = "1.57.0")]
impl<'a> ExactSizeIterator for CommandEnvs<'a> {
    fn len(&self) -> usize {
        self.iter.len()
    }

    fn is_empty(&self) -> bool {
        self.iter.is_empty()
    }
}

#[stable(feature = "command_access", since = "1.57.0")]
impl<'a> fmt::Debug for CommandEnvs<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.iter.fmt(f)
    }
}

#[unstable(feature = "command_resolved_envs", issue = "149070")]
pub use imp::CommandResolvedEnvs;

/// 一个已经结束的进程的输出。
///
/// 这是在一个 Result 里返回的：要么是 [`output`] 方法的返回值，
/// 这个方法属于 [`Command`]；要么是一个 [`Child`] 进程的 [`wait_with_output`] 方法的
/// 返回值。
///
/// [`output`]: Command::output
/// [`wait_with_output`]: Child::wait_with_output
#[derive(PartialEq, Eq, Clone)]
#[stable(feature = "process", since = "1.0.0")]
pub struct Output {
    /// 进程的状态（退出码）。
    #[stable(feature = "process", since = "1.0.0")]
    pub status: ExitStatus,
    /// 进程写到 stdout 的数据。
    #[stable(feature = "process", since = "1.0.0")]
    pub stdout: Vec<u8>,
    /// 进程写到 stderr 的数据。
    #[stable(feature = "process", since = "1.0.0")]
    pub stderr: Vec<u8>,
}

impl Output {
    /// 如果收到的是非零的退出状态，就返回一个错误。
    ///
    /// 如果 [`Command`] 成功退出了，
    /// 就返回 `self`。
    ///
    /// 这相当于调用 [`exit_ok`](ExitStatus::exit_ok)，
    /// 作用在 [`Output.status`](Output::status) 上。
    ///
    /// 注意，在出错的情况下，这会丢掉 [`Output::stderr`] 字段。
    /// 如果子进程向 stderr 输出了有用的信息，你可以：
    /// * 使用 `cmd.stderr(Stdio::inherit())` 把子进程的
    ///   stderr 转发给父进程的 stderr，
    ///   通常这会把它打印到用户能看到它的控制台上。
    ///   对于命令行应用程序，这通常是正确的做法。
    /// * 用一个自定义的错误类型捕获 `stderr`。
    ///   对于库，这通常是正确的做法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # #![allow(unused_features)]
    /// #![feature(exit_status_error)]
    /// # #[cfg(all(unix, not(target_os = "android"), not(all(target_vendor = "apple", not(target_os = "macos"))), not(skip_unsupported_miri_tests)))] {
    /// use std::process::Command;
    /// assert!(Command::new("false").output().unwrap().exit_ok().is_err());
    /// # }
    /// ```
    #[unstable(feature = "exit_status_error", issue = "84908")]
    pub fn exit_ok(self) -> Result<Self, ExitStatusError> {
        self.status.exit_ok()?;
        Ok(self)
    }
}

// If either stderr or stdout are valid utf8 strings it prints the valid
// strings, otherwise it prints the byte sequence instead
#[stable(feature = "process_output_debug", since = "1.7.0")]
impl fmt::Debug for Output {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        let stdout_utf8 = str::from_utf8(&self.stdout);
        let stdout_debug: &dyn fmt::Debug = match stdout_utf8 {
            Ok(ref s) => s,
            Err(_) => &self.stdout,
        };

        let stderr_utf8 = str::from_utf8(&self.stderr);
        let stderr_debug: &dyn fmt::Debug = match stderr_utf8 {
            Ok(ref s) => s,
            Err(_) => &self.stderr,
        };

        fmt.debug_struct("Output")
            .field("status", &self.status)
            .field("stdout", stdout_debug)
            .field("stderr", stderr_debug)
            .finish()
    }
}

/// 描述对于一个子进程的标准 I/O 流，当把它传给
/// [`Command`] 的 [`stdin`]、[`stdout`] 和 [`stderr`] 方法时，应该怎样处理它。
///
/// [`stdin`]: Command::stdin
/// [`stdout`]: Command::stdout
/// [`stderr`]: Command::stderr
#[stable(feature = "process", since = "1.0.0")]
pub struct Stdio(imp::Stdio);

impl Stdio {
    /// 应该安排一个新的管道来连接父进程和子进程。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 用 stdout 的情况：
    ///
    /// ```no_run
    /// use std::process::{Command, Stdio};
    ///
    /// let output = Command::new("echo")
    ///     .arg("Hello, world!")
    ///     .stdout(Stdio::piped())
    ///     .output()
    ///     .expect("process should execute successfully");
    ///
    /// assert_eq!(String::from_utf8_lossy(&output.stdout), "Hello, world!\n");
    /// // Nothing echoed to console
    /// ```
    ///
    /// 用 stdin 的情况：
    ///
    /// ```no_run
    /// use std::io::Write;
    /// use std::process::{Command, Stdio};
    ///
    /// let mut child = Command::new("rev")
    ///     .stdin(Stdio::piped())
    ///     .stdout(Stdio::piped())
    ///     .spawn()
    ///     .expect("rev command should start");
    ///
    /// let mut stdin = child.stdin.take().expect("child stdin should be retrievable");
    /// std::thread::spawn(move || {
    ///     stdin.write_all("Hello, world!".as_bytes()).expect("writing to child stdin should succeed");
    /// });
    ///
    /// let output = child.wait_with_output().expect("child stdout should be able to be read");
    /// assert_eq!(String::from_utf8_lossy(&output.stdout), "!dlrow ,olleH");
    /// ```
    ///
    /// 向 stdin 写入超过一个管道缓冲区的输入，而不同时读取
    /// stdout 和 stderr，可能会导致死锁。
    /// 对于任何不保证在读
    /// 完整个 stdin 之前不会写入超过一个管道缓冲区输出的程序，这都会是一个问题。
    /// 管道缓冲区的大小在不同的目标平台上不一样。
    ///
    #[must_use]
    #[stable(feature = "process", since = "1.0.0")]
    pub fn piped() -> Stdio {
        Stdio(imp::Stdio::MakePipe)
    }

    /// 子进程继承对应的父进程描述符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 用 stdout 的情况：
    ///
    /// ```no_run
    /// use std::process::{Command, Stdio};
    ///
    /// let output = Command::new("echo")
    ///     .arg("Hello, world!")
    ///     .stdout(Stdio::inherit())
    ///     .output()
    ///     .expect("process should execute successfully");
    ///
    /// assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    /// // "Hello, world!" echoed to console
    /// ```
    ///
    /// 用 stdin 的情况：
    ///
    /// ```no_run
    /// use std::process::{Command, Stdio};
    /// use std::io::{self, Write};
    ///
    /// let output = Command::new("rev")
    ///     .stdin(Stdio::inherit())
    ///     .stdout(Stdio::piped())
    ///     .output()?;
    ///
    /// print!("You piped in the reverse of: ");
    /// io::stdout().write_all(&output.stdout)?;
    /// # io::Result::Ok(())
    /// ```
    #[must_use]
    #[stable(feature = "process", since = "1.0.0")]
    pub fn inherit() -> Stdio {
        Stdio(imp::Stdio::Inherit)
    }

    /// 这个流会被忽略。这相当于把这个流
    /// 附加到 `/dev/null`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 用 stdout 的情况：
    ///
    /// ```no_run
    /// use std::process::{Command, Stdio};
    ///
    /// let output = Command::new("echo")
    ///     .arg("Hello, world!")
    ///     .stdout(Stdio::null())
    ///     .output()
    ///     .expect("process should execute successfully");
    ///
    /// assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    /// // Nothing echoed to console
    /// ```
    ///
    /// 用 stdin 的情况：
    ///
    /// ```no_run
    /// use std::process::{Command, Stdio};
    ///
    /// let output = Command::new("rev")
    ///     .stdin(Stdio::null())
    ///     .stdout(Stdio::piped())
    ///     .output()
    ///     .expect("process should execute successfully");
    ///
    /// assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    /// // Ignores any piped-in input
    /// ```
    #[must_use]
    #[stable(feature = "process", since = "1.0.0")]
    pub fn null() -> Stdio {
        Stdio(imp::Stdio::Null)
    }

    /// 如果这需要 [`Command`] 创建一个新的管道，就返回 `true`。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// #![feature(stdio_makes_pipe)]
    /// use std::process::Stdio;
    ///
    /// let io = Stdio::piped();
    /// assert_eq!(io.makes_pipe(), true);
    /// ```
    #[unstable(feature = "stdio_makes_pipe", issue = "98288")]
    pub fn makes_pipe(&self) -> bool {
        matches!(self.0, imp::Stdio::MakePipe)
    }
}

impl FromInner<imp::Stdio> for Stdio {
    fn from_inner(inner: imp::Stdio) -> Stdio {
        Stdio(inner)
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for Stdio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stdio").finish_non_exhaustive()
    }
}

#[stable(feature = "stdio_from", since = "1.20.0")]
impl From<ChildStdin> for Stdio {
    /// 把一个 [`ChildStdin`] 转换成一个 [`Stdio`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `ChildStdin` 在底层会使用 `Stdio::from` 转换成 `Stdio`。
    ///
    /// ```rust,no_run
    /// use std::process::{Command, Stdio};
    ///
    /// let reverse = Command::new("rev")
    ///     .stdin(Stdio::piped())
    ///     .spawn()
    ///     .expect("rev command should start");
    ///
    /// let _echo = Command::new("echo")
    ///     .arg("Hello, world!")
    ///     .stdout(reverse.stdin.unwrap()) // Converted into a Stdio here
    ///     .output()
    ///     .expect("echo command should execute successfully");
    ///
    /// // "!dlrow ,olleH" echoed to console
    /// ```
    fn from(child: ChildStdin) -> Stdio {
        Stdio::from_inner(child.into_inner().into())
    }
}

#[stable(feature = "stdio_from", since = "1.20.0")]
impl From<ChildStdout> for Stdio {
    /// 把一个 [`ChildStdout`] 转换成一个 [`Stdio`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `ChildStdout` 在底层会使用 `Stdio::from` 转换成 `Stdio`。
    ///
    /// ```rust,no_run
    /// use std::process::{Command, Stdio};
    ///
    /// let hello = Command::new("echo")
    ///     .arg("Hello, world!")
    ///     .stdout(Stdio::piped())
    ///     .spawn()
    ///     .expect("echo command should start");
    ///
    /// let reverse = Command::new("rev")
    ///     .stdin(hello.stdout.unwrap())  // Converted into a Stdio here
    ///     .output()
    ///     .expect("rev command should execute successfully");
    ///
    /// assert_eq!(reverse.stdout, b"!dlrow ,olleH\n");
    /// ```
    fn from(child: ChildStdout) -> Stdio {
        Stdio::from_inner(child.into_inner().into())
    }
}

#[stable(feature = "stdio_from", since = "1.20.0")]
impl From<ChildStderr> for Stdio {
    /// 把一个 [`ChildStderr`] 转换成一个 [`Stdio`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust,no_run
    /// use std::process::{Command, Stdio};
    ///
    /// let reverse = Command::new("rev")
    ///     .arg("non_existing_file.txt")
    ///     .stderr(Stdio::piped())
    ///     .spawn()
    ///     .expect("rev command should start");
    ///
    /// let cat = Command::new("cat")
    ///     .arg("-")
    ///     .stdin(reverse.stderr.unwrap()) // Converted into a Stdio here
    ///     .output()
    ///     .expect("cat command should execute successfully");
    ///
    /// assert_eq!(
    ///     String::from_utf8_lossy(&cat.stdout),
    ///     "rev: cannot open non_existing_file.txt: No such file or directory\n"
    /// );
    /// ```
    fn from(child: ChildStderr) -> Stdio {
        Stdio::from_inner(child.into_inner().into())
    }
}

#[stable(feature = "stdio_from", since = "1.20.0")]
impl From<fs::File> for Stdio {
    /// 把一个 [`File`](fs::File) 转换成一个 [`Stdio`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `File` 在底层会使用 `Stdio::from` 转换成 `Stdio`。
    ///
    /// ```rust,no_run
    /// use std::fs::File;
    /// use std::process::Command;
    ///
    /// // With the `foo.txt` file containing "Hello, world!"
    /// let file = File::open("foo.txt")?;
    ///
    /// let reverse = Command::new("rev")
    ///     .stdin(file)  // Implicit File conversion into a Stdio
    ///     .output()?;
    ///
    /// assert_eq!(reverse.stdout, b"!dlrow ,olleH");
    /// # std::io::Result::Ok(())
    /// ```
    fn from(file: fs::File) -> Stdio {
        Stdio::from_inner(file.into_inner().into())
    }
}

#[stable(feature = "stdio_from_stdio", since = "1.74.0")]
impl From<io::Stdout> for Stdio {
    /// 把命令的 stdout/stderr 重定向到我们的 stdout
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// #![feature(exit_status_error)]
    /// use std::io;
    /// use std::process::Command;
    ///
    /// # fn test() -> Result<(), Box<dyn std::error::Error>> {
    /// let output = Command::new("whoami")
    // "whoami" is a command which exists on both Unix and Windows,
    // and which succeeds, producing some stdout output but no stderr.
    ///     .stdout(io::stdout())
    ///     .output()?;
    /// output.status.exit_ok()?;
    /// assert!(output.stdout.is_empty());
    /// # Ok(())
    /// # }
    /// #
    /// # if cfg!(all(unix, not(target_os = "android"), not(all(target_vendor = "apple", not(target_os = "macos"))), not(skip_unsupported_miri_tests))) {
    /// #     test().unwrap();
    /// # }
    /// ```
    fn from(inherit: io::Stdout) -> Stdio {
        Stdio::from_inner(inherit.into())
    }
}

#[stable(feature = "stdio_from_stdio", since = "1.74.0")]
impl From<io::Stderr> for Stdio {
    /// 把命令的 stdout/stderr 重定向到我们的 stderr
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// #![feature(exit_status_error)]
    /// use std::io;
    /// use std::process::Command;
    ///
    /// # fn test() -> Result<(), Box<dyn std::error::Error>> {
    /// let output = Command::new("whoami")
    ///     .stdout(io::stderr())
    ///     .output()?;
    /// output.status.exit_ok()?;
    /// assert!(output.stdout.is_empty());
    /// # Ok(())
    /// # }
    /// #
    /// # if cfg!(all(unix, not(target_os = "android"), not(all(target_vendor = "apple", not(target_os = "macos"))), not(skip_unsupported_miri_tests))) {
    /// #     test().unwrap();
    /// # }
    /// ```
    fn from(inherit: io::Stderr) -> Stdio {
        Stdio::from_inner(inherit.into())
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl From<io::PipeWriter> for Stdio {
    fn from(pipe: io::PipeWriter) -> Self {
        Stdio::from_inner(pipe.into_inner().into())
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl From<io::PipeReader> for Stdio {
    fn from(pipe: io::PipeReader) -> Self {
        Stdio::from_inner(pipe.into_inner().into())
    }
}

/// 描述一个进程结束后的结果。
///
/// 这个 `struct` 用来表示一个子进程的退出状态或其他终止情况。
/// 子进程是通过 [`Command`] 结构创建的，它们的退出
/// 状态通过 [`status`] 方法，或者 [`wait`] 方法暴露出来，
/// 后者属于 [`Child`] 进程。
///
/// 一个 `ExitStatus` 表示进程所有可能的结果。在 Unix 上，
/// 这就是**wait 状态**。它*不只是*一个*退出状态*（传给 `exit` 的值）。
///
/// 为了正确地报告失败的进程，请打印 `ExitStatus` 或者
/// `ExitStatusError` 的值，使用它们各自的 [`Display`](crate::fmt::Display) 实现。
///
/// # <a id="differences-from-exitcode"></a>和 `ExitCode` 的区别
///
/// [`ExitCode`] 是用来通过
/// `Termination` trait 终止当前正在运行的进程的，而 `ExitStatus` 表示的
/// 是一个子进程的终止。这些 API 是分开的，因为平台
/// 兼容性上的差异以及它们的预期用法；一般
/// 不可能在事后从一个子进程的 `ExitStatus` 为当前
/// 进程精确地重现它。
///
/// [`status`]: Command::status
/// [`wait`]: Child::wait
//
// We speak slightly loosely (here and in various other places in the stdlib docs) about `exit`
// vs `_exit`.  Naming of Unix system calls is not standardised across Unices, so terminology is a
// matter of convention and tradition.  For clarity we usually speak of `exit`, even when we might
// mean an underlying system call such as `_exit`.
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
#[stable(feature = "process", since = "1.0.0")]
pub struct ExitStatus(imp::ExitStatus);

/// 默认值是一个表示成功完成的值。
#[stable(feature = "process_exitstatus_default", since = "1.73.0")]
impl Default for ExitStatus {
    fn default() -> Self {
        // Ideally this would be done by ExitCode::default().into() but that is complicated.
        ExitStatus::from_inner(imp::ExitStatus::default())
    }
}

impl ExitStatus {
    /// 终止是成功的吗？返回一个 `Result`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(exit_status_error)]
    /// # if cfg!(all(unix, not(all(target_vendor = "apple", not(target_os = "macos"))), not(skip_unsupported_miri_tests))) {
    /// use std::process::Command;
    ///
    /// let status = Command::new("ls")
    ///     .arg("/dev/nonexistent")
    ///     .status()
    ///     .expect("ls command should execute successfully");
    ///
    /// println!("ls: {status}");
    /// status.exit_ok().expect_err("/dev/nonexistent could be listed!");
    /// # } // cfg!(unix)
    /// ```
    #[unstable(feature = "exit_status_error", issue = "84908")]
    pub fn exit_ok(&self) -> Result<(), ExitStatusError> {
        self.0.exit_ok().map_err(ExitStatusError)
    }

    /// 终止是成功的吗？被信号终止不算
    /// 成功，成功被定义为零退出状态。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust,no_run
    /// use std::process::Command;
    ///
    /// let status = Command::new("mkdir")
    ///     .arg("projects")
    ///     .status()
    ///     .expect("mkdir command should execute successfully");
    ///
    /// if status.success() {
    ///     println!("'projects/' directory created");
    /// } else {
    ///     println!("failed to create 'projects/' directory: {status}");
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "process", since = "1.0.0")]
    pub fn success(&self) -> bool {
        self.0.exit_ok().is_ok()
    }

    /// 返回进程的退出码，如果有的话。
    ///
    /// 用 Unix 的术语说，返回值是**退出状态**：也就是传给 `exit` 的值，如果
    /// 进程是通过调用 `exit` 结束的。注意，在 Unix 上退出状态会被截断到 8
    /// 位，而且不是来自程序调用 `exit` 的值可能是
    /// 运行时系统编造出来的（例如，常见的有 255、254、127 或 126）。
    ///
    /// 在 Unix 上，如果进程是被信号终止的，这会返回 `None`。
    /// [`ExitStatusExt`](crate::os::unix::process::ExitStatusExt) 是一个
    /// 扩展 trait，用来从 `ExitStatus` 中提取任何这样的信号以及其他细节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// let status = Command::new("mkdir")
    ///     .arg("projects")
    ///     .status()
    ///     .expect("mkdir command should execute successfully");
    ///
    /// match status.code() {
    ///     Some(code) => println!("Exited with status code: {code}"),
    ///     None => println!("Process terminated by signal")
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "process", since = "1.0.0")]
    pub fn code(&self) -> Option<i32> {
        self.0.code()
    }

    /// 返回进程的退出码，如果有的话，以 [`ExitCode`] 的形式。
    ///
    /// 在 Unix 上，如果进程是被信号终止的，这会返回 `None`。
    /// 更多细节请参阅 [`ExitStatus::code`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(exitstatus_to_exitcode)]
    /// use std::process::{Command, ExitCode};
    ///
    /// fn main() -> ExitCode {
    ///     let status = Command::new("mkdir")
    ///         .arg("projects")
    ///         .status()
    ///         .expect("mkdir command should execute successfully");
    ///
    ///     status.exit_code().unwrap_or(ExitCode::FAILURE)
    /// }
    /// ```
    #[unstable(feature = "exitstatus_to_exitcode", issue = "152049")]
    pub fn exit_code(self) -> Option<ExitCode> {
        self.0.exit_code().map(ExitCode)
    }
}

impl AsInner<imp::ExitStatus> for ExitStatus {
    #[inline]
    fn as_inner(&self) -> &imp::ExitStatus {
        &self.0
    }
}

impl FromInner<imp::ExitStatus> for ExitStatus {
    fn from_inner(s: imp::ExitStatus) -> ExitStatus {
        ExitStatus(s)
    }
}

#[stable(feature = "process", since = "1.0.0")]
impl fmt::Display for ExitStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// 描述一个进程失败后的结果。
///
/// 由 [`ExitStatus`] 上的 [`.exit_ok`](ExitStatus::exit_ok) 方法产生。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(exit_status_error)]
/// # if cfg!(all(unix, not(target_os = "android"), not(all(target_vendor = "apple", not(target_os = "macos"))), not(skip_unsupported_miri_tests))) {
/// use std::process::{Command, ExitStatusError};
///
/// fn run(cmd: &str) -> Result<(), ExitStatusError> {
///     Command::new(cmd).status().unwrap().exit_ok()?;
///     Ok(())
/// }
///
/// run("true").unwrap();
/// run("false").unwrap_err();
/// # } // cfg!(unix)
/// ```
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
#[unstable(feature = "exit_status_error", issue = "84908")]
// The definition of imp::ExitStatusError should ideally be such that
// Result<(), imp::ExitStatusError> has an identical representation to imp::ExitStatus.
pub struct ExitStatusError(imp::ExitStatusError);

#[unstable(feature = "exit_status_error", issue = "84908")]
#[doc(test(attr(allow(unused_features))))]
impl ExitStatusError {
    /// 报告一个 `ExitStatusError` 的退出码，如果适用的话。
    ///
    /// 用 Unix 的术语说，返回值是**退出状态**：也就是传给 `exit` 的值，如果
    /// 进程是通过调用 `exit` 结束的。注意，在 Unix 上退出状态会被截断到 8
    /// 位，而且不是来自程序调用 `exit` 的值可能是
    /// 运行时系统编造出来的（例如，常见的有 255、254、127 或 126）。
    ///
    /// 在 Unix 上，如果进程是被信号终止的，这会返回 `None`。如果你想
    /// 特别处理这种情况，可以考虑使用
    /// [`ExitStatusExt`](crate::os::unix::process::ExitStatusExt) 中的方法。
    ///
    /// 如果进程是通过用非零值调用 `exit` 结束的，这会返回
    /// 那个退出状态。
    ///
    /// 如果错误是别的东西，它会返回 `None`。
    ///
    /// 如果进程成功地退出了（也就是通过调用 `exit(0)`），就没有
    /// `ExitStatusError`。所以 `ExitStatusError::code()` 的返回值总是非零的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(exit_status_error)]
    /// # #[cfg(all(unix, not(target_os = "android"), not(all(target_vendor = "apple", not(target_os = "macos"))), not(skip_unsupported_miri_tests)))] {
    /// use std::process::Command;
    ///
    /// let bad = Command::new("false").status().unwrap().exit_ok().unwrap_err();
    /// assert_eq!(bad.code(), Some(1));
    /// # } // #[cfg(unix)]
    /// ```
    #[must_use]
    pub fn code(&self) -> Option<i32> {
        self.code_nonzero().map(Into::into)
    }

    /// 报告一个 `ExitStatusError` 的退出码，如果适用的话，以 [`NonZero`] 的形式。
    ///
    /// 这和 [`code()`](Self::code) 完全一样，只不过它返回的是 <code>[NonZero]<[i32]></code>。
    ///
    /// 之所以提供返回普通整数的普通 `code`，是因为它通常更方便。
    /// `code()` 的返回值也确实是非零的；请使用 `code_nonzero()`，当你想要
    /// 类型层面的非零保证时。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(exit_status_error)]
    ///
    /// # if cfg!(all(unix, not(target_os = "android"), not(all(target_vendor = "apple", not(target_os = "macos"))), not(skip_unsupported_miri_tests))) {
    /// use std::num::NonZero;
    /// use std::process::Command;
    ///
    /// let bad = Command::new("false").status().unwrap().exit_ok().unwrap_err();
    /// assert_eq!(bad.code_nonzero().unwrap(), NonZero::new(1).unwrap());
    /// # } // cfg!(unix)
    /// ```
    #[must_use]
    pub fn code_nonzero(&self) -> Option<NonZero<i32>> {
        self.0.code()
    }

    /// 把一个 `ExitStatusError`（重新）转换成一个 `ExitStatus`。
    #[must_use]
    pub fn into_status(&self) -> ExitStatus {
        ExitStatus(self.0.into())
    }
}

#[unstable(feature = "exit_status_error", issue = "84908")]
impl From<ExitStatusError> for ExitStatus {
    fn from(error: ExitStatusError) -> Self {
        Self(error.0.into())
    }
}

#[unstable(feature = "exit_status_error", issue = "84908")]
impl fmt::Display for ExitStatusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "process exited unsuccessfully: {}", self.into_status())
    }
}

#[unstable(feature = "exit_status_error", issue = "84908")]
impl crate::error::Error for ExitStatusError {}

/// 这个类型表示当前进程在正常终止时
/// 可以返回给它父进程的状态码。
///
/// `ExitCode` 只打算由标准库来使用（通过
/// [`Termination::report()`]）。为了和可能
/// 不寻常的目标平台保持向前兼容，这个类型目前不提供 `Eq`、`Hash`，也
/// 不提供对原始值的访问。这个类型确实提供了 `PartialEq` 用于
/// 比较，但注意可能存在多个失败
/// 码，其中有一些*不会*和 `ExitCode::FAILURE` 比较相等。
/// 标准库提供了规范的 `SUCCESS` 和 `FAILURE`
/// 退出码，以及 `From<u8> for ExitCode`，用来构造其他
/// 任意退出码。
///
/// # <a id="portability"></a>可移植性
///
/// 这个类型中使用的数值没有可移植的含义，
/// 不同的平台可能会屏蔽掉其中不同数量的位。
///
/// 关于平台规范的成功和不成功的码，请参阅
/// [`SUCCESS`] 和 [`FAILURE`] 关联项。
///
/// [`SUCCESS`]: ExitCode::SUCCESS
/// [`FAILURE`]: ExitCode::FAILURE
///
/// # <a id="differences-from-exitstatus"></a>和 `ExitStatus` 的区别
///
/// `ExitCode` 是用来通过
/// `Termination` trait 终止当前正在运行的进程的，而 [`ExitStatus`] 表示的
/// 是一个子进程的终止。这些 API 是分开的，因为平台
/// 兼容性上的差异以及它们的预期用法；一般
/// 不可能在事后从一个子进程的 `ExitStatus` 为当前
/// 进程精确地重现它。
///
/// # <a id="examples"></a>示例
///
/// `ExitCode` 可以从 crate 的 `main` 函数返回，因为它实现了
/// [`Termination`]：
///
/// ```
/// use std::process::ExitCode;
/// # fn check_foo() -> bool { true }
///
/// fn main() -> ExitCode {
///     if !check_foo() {
///         return ExitCode::from(42);
///     }
///
///     ExitCode::SUCCESS
/// }
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
#[stable(feature = "process_exitcode", since = "1.61.0")]
#[must_use]
pub struct ExitCode(imp::ExitCode);

#[stable(feature = "process_exitcode", since = "1.61.0")]
impl ExitCode {
    /// 这个平台上表示成功终止的规范 `ExitCode`。
    ///
    /// 注意，返回 `()` 的 `main` 隐含地会成功
    /// 终止，所以没有必要从 `main` 返回它，除非
    /// 你还会返回其他可能的码。
    #[stable(feature = "process_exitcode", since = "1.61.0")]
    pub const SUCCESS: ExitCode = ExitCode(imp::ExitCode::SUCCESS);

    /// 这个平台上表示不成功终止的规范 `ExitCode`。
    ///
    /// 如果你从 `main` 只返回它和 `SUCCESS`，请考虑
    /// 改为分别返回 `Err(_)` 和 `Ok(())`，它们会
    /// 返回同样的码（但还会 `eprintln!` 这个错误）。
    #[stable(feature = "process_exitcode", since = "1.61.0")]
    pub const FAILURE: ExitCode = ExitCode(imp::ExitCode::FAILURE);

    /// 用给定的 `ExitCode` 退出当前进程。
    ///
    /// 注意，这和 [`process::exit()`][exit] 有同样的注意事项，也就是这个函数
    /// 会立即终止进程，所以当前栈或者任何其他
    /// 线程的栈上的析构函数都不会运行。关于和 C 代码
    /// 互操作的一些重要说明，也请参阅那边的文档。如果需要干净地关闭，建议简单地返回这个 ExitCode，从
    /// `main` 函数返回，就像[类型文档](#examples)里演示的那样。
    ///
    /// # <a id="differences-from-processexit"></a>和 `process::exit()` 的区别
    ///
    /// `process::exit()` 接受任何 `i32` 值作为进程的退出码；不过，
    /// 有些平台只使用这个值的一个子集（请参阅[`process::exit` 的平台特有
    /// 行为][exit#platform-specific-behavior]）。`ExitCode` 就是因为这个而存在的；只能
    /// 创建我们大多数平台都支持的 `ExitCode`，所以这些
    /// 问题在这个方法里（基本上）不存在。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(exitcode_exit_method)]
    /// # use std::process::ExitCode;
    /// # use std::fmt;
    /// # enum UhOhError { GenericProblem, Specific, WithCode { exit_code: ExitCode, _x: () } }
    /// # impl fmt::Display for UhOhError {
    /// #     fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result { unimplemented!() }
    /// # }
    /// // there's no way to gracefully recover from an UhOhError, so we just
    /// // print a message and exit
    /// fn handle_unrecoverable_error(err: UhOhError) -> ! {
    ///     eprintln!("UH OH! {err}");
    ///     let code = match err {
    ///         UhOhError::GenericProblem => ExitCode::FAILURE,
    ///         UhOhError::Specific => ExitCode::from(3),
    ///         UhOhError::WithCode { exit_code, .. } => exit_code,
    ///     };
    ///     code.exit_process()
    /// }
    /// ```
    #[unstable(feature = "exitcode_exit_method", issue = "97100")]
    pub fn exit_process(self) -> ! {
        exit(self.to_i32())
    }
}

impl ExitCode {
    // This is private/perma-unstable because ExitCode is opaque; we don't know that i32 will serve
    // all usecases, for example windows seems to use u32, unix uses the 8-15th bits of an i32, we
    // likely want to isolate users anything that could restrict the platform specific
    // representation of an ExitCode
    //
    // More info: https://internals.rust-lang.org/t/mini-pre-rfc-redesigning-process-exitstatus/5426
    /// 把一个 `ExitCode` 转换成一个 i32
    #[unstable(
        feature = "process_exitcode_internals",
        reason = "exposed only for libstd",
        issue = "none"
    )]
    #[inline]
    #[doc(hidden)]
    pub fn to_i32(self) -> i32 {
        self.0.as_i32()
    }
}

/// 默认值是 [`ExitCode::SUCCESS`]
#[stable(feature = "process_exitcode_default", since = "1.75.0")]
impl Default for ExitCode {
    fn default() -> Self {
        ExitCode::SUCCESS
    }
}

#[stable(feature = "process_exitcode", since = "1.61.0")]
impl From<u8> for ExitCode {
    /// 用一个任意的 u8 值构造一个 `ExitCode`。
    fn from(code: u8) -> Self {
        ExitCode(imp::ExitCode::from(code))
    }
}

impl AsInner<imp::ExitCode> for ExitCode {
    #[inline]
    fn as_inner(&self) -> &imp::ExitCode {
        &self.0
    }
}

impl FromInner<imp::ExitCode> for ExitCode {
    fn from_inner(s: imp::ExitCode) -> ExitCode {
        ExitCode(s)
    }
}

impl Child {
    /// 强制子进程退出。如果子进程已经退出了，就返回 `Ok(())`
    /// （也就是成功）。
    ///
    /// 到 [`ErrorKind`] 的映射并不属于这个函数的兼容性契约的一部分。
    ///
    /// 这相当于在 Unix 平台上发送一个 SIGKILL。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// let mut command = Command::new("yes");
    /// if let Ok(mut child) = command.spawn() {
    ///     child.kill().expect("process should be killed");
    /// } else {
    ///     println!("yes command didn't start");
    /// }
    /// ```
    ///
    /// [`ErrorKind`]: io::ErrorKind
    /// [`InvalidInput`]: io::ErrorKind::InvalidInput
    #[stable(feature = "process", since = "1.0.0")]
    #[cfg_attr(not(test), rustc_diagnostic_item = "child_kill")]
    pub fn kill(&mut self) -> io::Result<()> {
        self.handle.kill()
    }

    /// 返回操作系统分配的、和这个子进程相关联的进程标识符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// let mut command = Command::new("ls");
    /// if let Ok(child) = command.spawn() {
    ///     println!("Child's ID is {}", child.id());
    /// } else {
    ///     println!("ls command didn't start");
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "process_id", since = "1.3.0")]
    #[cfg_attr(not(test), rustc_diagnostic_item = "child_id")]
    pub fn id(&self) -> u32 {
        self.handle.id()
    }

    /// 等待子进程完全退出，返回它
    /// 退出时的状态。在至少被调用过一次之后，这个函数会一直返回
    /// 同样的返回值。
    ///
    /// 指向子进程的标准输入句柄（如果有的话）会被关闭，
    /// 然后才等待。这有助于避免死锁：它确保
    /// 子进程不会因为等待父进程的输入而阻塞，
    /// 与此同时父进程在等待子进程退出。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// let mut command = Command::new("ls");
    /// if let Ok(mut child) = command.spawn() {
    ///     child.wait().expect("child should be running");
    ///     println!("Child has finished its execution!");
    /// } else {
    ///     println!("ls command didn't start");
    /// }
    /// ```
    #[stable(feature = "process", since = "1.0.0")]
    pub fn wait(&mut self) -> io::Result<ExitStatus> {
        drop(self.stdin.take());
        self.handle.wait().map(ExitStatus)
    }

    /// 如果子进程已经
    /// 退出，尝试收集它的退出状态。
    ///
    /// 这个函数不会阻塞调用它的线程，只会
    /// 检查子进程是否已经退出。如果子进程已经
    /// 退出，那么在 Unix 上这个进程 ID 会被回收。这个函数
    /// 保证会反复返回一个成功的退出状态，只要
    /// 子进程已经退出。
    ///
    /// 如果子进程已经退出，就返回 `Ok(Some(status))`。如果
    /// 此刻拿不到退出状态，就返回 `Ok(None)`。
    /// 如果发生了错误，就返回那个错误。
    ///
    /// 注意，和 `wait` 不同，这个函数不会尝试 drop 标准输入。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::process::Command;
    ///
    /// let mut child = Command::new("ls").spawn()?;
    ///
    /// match child.try_wait() {
    ///     Ok(Some(status)) => println!("exited with: {status}"),
    ///     Ok(None) => {
    ///         println!("status not ready yet, let's really wait");
    ///         let res = child.wait();
    ///         println!("result: {res:?}");
    ///     }
    ///     Err(e) => println!("error attempting to wait: {e}"),
    /// }
    /// # std::io::Result::Ok(())
    /// ```
    #[stable(feature = "process_try_wait", since = "1.18.0")]
    pub fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        Ok(self.handle.try_wait()?.map(ExitStatus))
    }

    /// 同时等待子进程退出，并收集 stdout/stderr 句柄上
    /// 所有剩下的输出，返回一个 `Output`
    /// 实例。
    ///
    /// 指向子进程的标准输入句柄（如果有的话）会被关闭，
    /// 然后才等待。这有助于避免死锁：它确保
    /// 子进程不会因为等待父进程的输入而阻塞，
    /// 与此同时父进程在等待子进程退出。
    ///
    /// 默认情况下，标准输入、标准输出和标准错误都从父进程继承。
    /// 为了把输出捕获到这个 `Result<Output>` 里，
    /// 必须在父进程和子进程之间创建新的管道。请
    /// 分别使用 `stdout(Stdio::piped())` 或 `stderr(Stdio::piped())`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```should_panic
    /// use std::process::{Command, Stdio};
    ///
    /// let child = Command::new("/bin/cat")
    ///     .arg("file.txt")
    ///     .stdout(Stdio::piped())
    ///     .spawn()
    ///     .expect("child should spawn");
    ///
    /// let output = child
    ///     .wait_with_output()
    ///     .expect("wait_with_output on child should succeed");
    ///
    /// assert!(output.status.success());
    /// ```
    ///
    #[stable(feature = "process", since = "1.0.0")]
    pub fn wait_with_output(mut self) -> io::Result<Output> {
        drop(self.stdin.take());

        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        match (self.stdout.take(), self.stderr.take()) {
            (None, None) => {}
            (Some(mut out), None) => {
                let res = out.read_to_end(&mut stdout);
                res.unwrap();
            }
            (None, Some(mut err)) => {
                let res = err.read_to_end(&mut stderr);
                res.unwrap();
            }
            (Some(out), Some(err)) => {
                let res = imp::read_output(out.inner, &mut stdout, err.inner, &mut stderr);
                res.unwrap();
            }
        }

        let status = self.wait()?;
        Ok(Output { status, stdout, stderr })
    }
}

/// 用指定的退出码终止当前进程。
///
/// 这个函数永远不会返回，它会立即终止当前
/// 进程。退出码会被传给底层操作系统，
/// 可以被另一个进程使用。
///
/// 注意，因为这个函数永远不会返回，而且它会终止
/// 进程，所以当前栈或者任何其他线程的栈上的析构函数
/// 都不会运行。如果需要干净地关闭，建议只在一个
/// 已知的、不再有析构函数需要运行的点调用这个函数；
/// 或者更好的做法是，直接返回一个实现了 [`Termination`]
/// 的类型（例如 [`ExitCode`] 或 `Result`），从 `main` 函数返回，并完全避免使用这个
/// 函数：
///
/// ```
/// # use std::io::Error as MyError;
/// fn main() -> Result<(), MyError> {
///     // ...
///     Ok(())
/// }
/// ```
///
/// 在目前的实现中，这个函数会执行用 `atexit` 登记的退出处理函数，
/// 以及其他平台特有的退出处理函数（例如 ELF 共享对象的 `fini` 节）。
/// 这意味着 Rust 要求所有退出处理函数在任何时候都能安全地执行。
/// 特别是，如果某个退出处理函数会清理一些可能被其他
/// 线程并发访问的状态，就要求这个退出处理函数和那些
/// 线程做适当的同步。（如果不提这个要求，另一种做法就是完全不运行退出处理函数，
/// 而这被认为是不可取的。注意，从 `main` 返回也会调用 `exit`，所以把 `exit` 变成一个
/// unsafe 操作也不是一个选项。）
///
/// ## <a id="platform-specific-behavior"></a>平台特有的行为
///
/// **Unix**：在类 Unix 平台上，检查退出码的父进程不太可能看到 `exit`
/// 的全部 32 位。在大多数
/// 类 Unix 平台上，只考虑最低的 8 位。
///
/// 例如，这个例子的退出码在 Linux 上会是 `0`，但 `256`
/// 是在 Windows 上：
///
/// ```no_run
/// use std::process;
///
/// process::exit(0x0100);
/// ```
///
/// ### <a id="safe-interop-with-c-code"></a>和 C 代码安全地互操作
///
/// 在 Unix 上，这个函数目前是用 C 函数 `exit` [`exit`][C-exit] 实现的。截至
/// C23，C 标准并不允许多个线程并发地调用 `exit`。Rust
/// 用一把锁来缓解这个问题，但如果 C 代码调用 `exit`，仍然可能导致未定义行为。
/// 注意，从 `main` 返回等价于调用 `exit`。
///
/// 因此，让两个并发线程在没有同步的情况下
/// 做下面这些事情，是未定义行为：
/// - 一个线程调用 Rust 的 `exit` 函数，或者从 Rust 的 `main` 函数返回
/// - 另一个线程调用 C 函数 `exit` 或 `quick_exit`，或者从 C 的 `main` 函数返回
///
/// 注意，如果一个二进制文件包含 Rust 运行时的多个副本（例如，
/// 组合多个 `cdylib` 或 `staticlib` 时），它们各自有自己单独的锁，所以从
/// 在其中一个 Rust 运行时里运行的代码的角度看，“外面的” Rust 代码基本上就是 C
/// 代码，并发的 `exit` 同样会导致未定义行为。
///
/// 个别 C 实现可能提供比标准更多的保证，允许并发
/// 调用 `exit`；详情请查阅你所用的 C 实现的文档。
///
/// 关于让 `exit` 在 C 中线程安全化的一些正在进行的讨论，请参阅：
/// - [Rust 的 issue #126600](https://github.com/rust-lang/rust/issues/126600)
/// - [Austin Group 的 Bugzilla（针对 POSIX）](https://austingroupbugs.net/view.php?id=1845)
/// - [GNU C 库的 Bugzilla](https://sourceware.org/bugzilla/show_bug.cgi?id=31997)
///
/// [C-exit]: https://en.cppreference.com/w/c/program/exit
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "process_exit")]
pub fn exit(code: i32) -> ! {
    crate::rt::cleanup();
    crate::sys::exit::exit(code)
}

/// 以一种反常的方式终止进程。
///
/// 这个函数永远不会返回，它会立即以一种平台特有的“反常”方式终止当前
/// 进程。因此，
/// 当前栈或者任何其他线程的栈上的析构函数
/// 都不会运行，Rust 的 I/O 缓冲区（例如来自 `BufWriter` 的）不会被刷新，
/// C 的 stdio 缓冲区（在大多数平台上）也不会被刷新。
///
/// 这和 [`panic!`] 的默认行为不同，后者会展开
/// 当前线程的栈，并调用所有的析构函数。
/// 当设置了 `panic="abort"` 时（无论是作为 `rustc` 的参数，还是在
/// crate 的 Cargo.toml 中），[`panic!`] 和 `abort` 是类似的。不过，
/// [`panic!`] 仍然会调用 [panic 钩子][panic hook]，而 `abort` 不会。
///
/// 如果需要干净地关闭，建议只在一个
/// 已知的、不再有析构函数需要运行的点调用
/// 这个函数。
///
/// 进程的终止方式和 C 的 `abort()` 函数
/// 类似。在 Unix 上，进程会以信号 `SIGABRT` 终止，这
/// 通常意味着 shell 会打印“Aborted”。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::process;
///
/// fn main() {
///     println!("aborting");
///
///     process::abort();
///
///     // execution never gets here
/// }
/// ```
///
/// `abort` 函数会终止进程，所以在下面的例子中，析构函数不会
/// 被运行：
///
/// ```no_run
/// use std::process;
///
/// struct HasDrop;
///
/// impl Drop for HasDrop {
///     fn drop(&mut self) {
///         println!("This will never be printed!");
///     }
/// }
///
/// fn main() {
///     let _x = HasDrop;
///     process::abort();
///     // the destructor implemented for HasDrop will never get run
/// }
/// ```
///
/// [panic hook]: crate::panic::set_hook
#[stable(feature = "process_abort", since = "1.17.0")]
#[rustc_const_unstable(feature = "const_abort", issue = "166193")]
#[cold]
#[cfg_attr(not(test), rustc_diagnostic_item = "process_abort")]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
pub const fn abort() -> ! {
    // Some code uses `abort` as a non-unwinding alternative to `panic`. That
    // should work in const, but `sys` code invokes native host functions. So we
    // invoke `intrinsics::crash` instead to safely hard-abort execution.
    intrinsics::const_eval_select((), crash, crate::sys::abort_internal)
}

#[doc(inline)]
#[unstable(feature = "abort_immediate", issue = "154601")]
pub use core::process::crash;
#[doc(inline)]
#[unstable(feature = "breakpoint", issue = "133724")]
pub use core::process::resumable_breakpoint;

/// 返回操作系统分配的、和这个进程相关联的进程标识符。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::process;
///
/// println!("My pid is {}", process::id());
/// ```
#[must_use]
#[stable(feature = "getpid", since = "1.26.0")]
pub fn id() -> u32 {
    imp::getpid()
}

/// 一个用来在 `main` 函数中实现任意返回类型的 trait。
///
/// C 的 main 函数只支持返回整数。
/// 所以，每个实现了 `Termination` trait 的类型都必须被转换
/// 成一个整数。
///
/// 默认的实现返回 `libc::EXIT_SUCCESS` 来表示
/// 执行成功。在失败的情况下，返回 `libc::EXIT_FAILURE`。
///
/// 因为不同的运行时对返回值
/// （也就是 `main` 函数的返回值）有不同的规定，为了方便，这个 trait 可能只在
/// 标准库的运行时上可用。并不要求其他运行时
/// 提供类似的功能。
#[cfg_attr(not(any(test, doctest)), lang = "termination")]
#[stable(feature = "termination_trait_lib", since = "1.61.0")]
#[rustc_on_unimplemented(on(
    cause = "MainFunctionType",
    message = "`main` has invalid return type `{Self}`",
    label = "`main` can only return types that implement `{this}`"
))]
pub trait Termination {
    /// 把 `self` 转换成一个可以被操作系统解释的 [`ExitCode`]。在
    /// `Result` 的情况下，这包括向用户“报告”任何错误，也就是把
    /// `Err` 情况的 debug 格式化输出写到 stderr。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::process::{ExitCode, Termination};
    ///
    /// let result: Result<(), &'static str> = Err("uh oh!");
    ///
    /// // Will also print 'Error: "uh oh!"' (including double quotes) to stderr
    /// assert_eq!(ExitCode::FAILURE, result.report());
    /// ```
    #[stable(feature = "termination_trait_lib", since = "1.61.0")]
    fn report(self) -> ExitCode;
}

#[stable(feature = "termination_trait_lib", since = "1.61.0")]
impl Termination for () {
    #[inline]
    fn report(self) -> ExitCode {
        ExitCode::SUCCESS
    }
}

#[stable(feature = "termination_trait_lib", since = "1.61.0")]
impl Termination for ! {
    fn report(self) -> ExitCode {
        self
    }
}

#[stable(feature = "termination_trait_lib", since = "1.61.0")]
impl Termination for ExitCode {
    #[inline]
    fn report(self) -> ExitCode {
        self
    }
}

#[stable(feature = "termination_trait_lib", since = "1.61.0")]
impl<T: Termination, E: fmt::Debug> Termination for Result<T, E> {
    fn report(self) -> ExitCode {
        match self {
            Ok(val) => val.report(),
            Err(err) => {
                io::attempt_print_to_stderr(format_args_nl!("Error: {err:?}"));
                ExitCode::FAILURE
            }
        }
    }
}
