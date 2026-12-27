//! 对 [`std::process`] 模块中基本类型的 Unix 特有扩展。
//!
//! [`std::process`]: crate::process

#![stable(feature = "rust1", since = "1.0.0")]

use crate::ffi::OsStr;
use crate::macros::rustdoc_skip_body;
use crate::os::unix::io::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
use crate::path::Path;
#[cfg(doc)]
use crate::process::{ExitStatus, ExitStatusError};
use crate::sys::process::ChildPipe;
use crate::sys::{AsInner, AsInnerMut, FromInner, IntoInner};
use crate::{io, process, sys};

cfg_select! {
    any(target_os = "vxworks", target_os = "espidf", target_os = "horizon", target_os = "vita") => {
        type UserId = u16;
        type GroupId = u16;
    }
    any(target_os = "nto", target_os = "qnx") => {
        // Both IDs are signed, see `sys/target_nto.h` of the QNX SDP.
        // Only positive values should be used, see e.g.
        // https://www.qnx.com/developers/docs/7.1/com.qnx.doc.neutrino.lib_ref/topic/s/setuid.html
        type UserId = i32;
        type GroupId = i32;
    }
    _ => {
        type UserId = u32;
        type GroupId = u32;
    }
}

/// 对 [`process::Command`] 构建器的 Unix 特有扩展。
#[stable(feature = "rust1", since = "1.0.0")]
pub impl(self) trait CommandExt {
    /// 设置子进程的用户 ID。这会转换成子进程中的
    /// 一次 `setuid` 调用。如果 `setuid`
    /// 调用失败，会导致启动失败。
    ///
    /// # <a id="notes"></a>注意
    ///
    /// 在没有指定任何组的情况下，这还会触发一次 `setgroups(0, NULL)` 调用，在子
    /// 进程中。
    /// 这会移除补充组（supplementary groups），它们可能给子
    /// 进程带来了不想要的权限。
    #[stable(feature = "rust1", since = "1.0.0")]
    fn uid(&mut self, id: UserId) -> &mut process::Command;

    /// 和 `uid` 类似，但设置的是子进程的组 ID。它的
    /// 语义和 `uid` 字段相同。
    #[stable(feature = "rust1", since = "1.0.0")]
    fn gid(&mut self, id: GroupId) -> &mut process::Command;

    /// 设置调用进程的补充组 ID。这会转换成
    /// 子进程中的一次 `setgroups` 调用。
    #[unstable(feature = "setgroups", issue = "90747")]
    fn groups(&mut self, groups: &[GroupId]) -> &mut process::Command;

    /// 安排一个闭包，在 `exec` 函数被
    /// 调用之前运行。
    ///
    /// 这个闭包可以返回一个 I/O 错误，它的操作系统错误码会
    /// 传回给父进程，并在请求启动
    /// 的地方作为一个错误返回。
    ///
    /// 可以登记多个闭包，它们会按照
    /// 登记的顺序被调用。如果一个闭包返回 `Err`，那么后面的闭包
    /// 都不会再被调用，启动操作会立即以
    /// 失败返回。
    ///
    /// # <a id="notes-and-safety"></a>注意和安全性
    ///
    /// 这个闭包会在子进程的上下文中运行，即在
    /// `fork` 之后。这主要意味着，这个闭包对内存所做的任何修改都**不会**
    /// 对父进程可见。
    /// 这里通常是一个非常受限的环境，常规操作
    /// （像 `malloc`、通过 [`std::env`] 访问环境变量、
    /// 或者获取一个互斥锁）都不保证能工作（因为
    /// 运行 `fork` 时其他线程可能还在运行）。
    ///
    /// 注意，会分配内存的函数的列表里包括 [`Error::new`] 和
    /// [`Error::other`]。要表示一个不平凡的错误，优先使用 [`panic!`]。
    ///
    /// 更多细节请参阅 [POSIX fork() 规范][POSIX fork() specification]
    /// 以及你所针对的任何平台的
    /// 等价文档，特别是关于*异步信号安全*（async-signal-safety）的要求。
    ///
    /// 这也意味着所有资源，例如文件描述符和
    /// 内存映射区域，都被复制了一份。你有责任确保
    /// 这个闭包不会因为无效地使用这些副本
    /// 而违反库的不变量（invariant，库内部必须始终保持成立的规则）。
    ///
    /// 在闭包里 panic 只有在 panic 消息的
    /// 所有格式化参数都能被安全地格式化时才是安全的；这是因为虽然
    /// `Command` 会在调用 pre_exec 钩子之前调用 [`std::panic::always_abort`](crate::panic::always_abort)，
    /// 但 panic 仍然会尝试格式化
    /// panic 消息。
    ///
    /// 当这个闭包运行时，标准 I/O 文件描述符和
    /// 工作目录之类的东西已经被成功修改了，所以输出到这些
    /// 地方的内容可能不会出现在你期望的位置。
    ///
    /// [POSIX fork() specification]:
    ///     https://pubs.opengroup.org/onlinepubs/9799919799/functions/fork.html
    /// [`std::env`]: mod@crate::env
    /// [`Error::new`]: ../../../io/struct.Error.html#method.new
    /// [`Error::other`]: ../../../io/struct.Error.html#method.other
    #[stable(feature = "process_pre_exec", since = "1.34.0")]
    unsafe fn pre_exec<F>(&mut self, f: F) -> &mut process::Command
    where
        F: FnMut() -> io::Result<()> + Send + Sync + 'static;

    /// 安排一个闭包，在 `exec` 函数被
    /// 调用之前运行。
    ///
    /// `before_exec` 以前是一个安全的方法，但它必须是 unsafe 的，因为这个闭包只能
    /// 执行*异步信号安全*的操作。因此它被弃用了，取而代之的是
    /// unsafe 的 [`pre_exec`]。与此同时，Rust 获得了在新版次（edition）中把现有的安全方法
    /// 变成完全 unsafe 的能力，`before_exec` 就是这样变成 `unsafe` 的。它仍然
    /// 处于弃用状态；应该改用 `pre_exec`。
    ///
    /// [`pre_exec`]: CommandExt::pre_exec
    #[stable(feature = "process_exec", since = "1.15.0")]
    #[deprecated(since = "1.37.0", note = "should be unsafe, use `pre_exec` instead")]
    #[rustc_deprecated_safe_2024(audit_that = "the closure is async-signal-safe")]
    unsafe fn before_exec<F>(&mut self, f: F) -> &mut process::Command
    where
        F: FnMut() -> io::Result<()> + Send + Sync + 'static,
    {
        unsafe { self.pre_exec(f) }
    }

    /// 执行这个 `Command` 所要求的全部设置，然后调用
    /// `execvp` 系统调用。
    ///
    /// 成功时这个函数不会返回；否则它会返回
    /// 一个错误，说明 exec（或者设置
    /// `Command` 的其他部分）失败的原因。
    ///
    /// `exec` 不返回的含义和调用
    /// [`process::exit`] 相同——当前栈或者任何其他
    /// 线程的栈上的析构函数都不会运行。因此，建议只在
    /// 不运行任何析构函数也没问题的地方调用 `exec`。注意，
    /// `execvp` 系统调用独立地保证所有内存都会被
    /// 释放，所有带 `CLOEXEC` 选项的文件描述符（标准库打开的
    /// 所有文件描述符默认都带这个选项）都会被关闭。
    ///
    /// 和 `spawn` 不同，这个函数**不会** `fork` 进程来创建
    /// 一个新的子进程。不过和 spawn 一样，标准 I/O
    /// 描述符的默认行为是从当前进程继承它们。
    ///
    /// # <a id="notes"></a>注意
    ///
    /// 如果这个函数返回
    /// 错误，进程可能处于“损坏状态”。例如工作目录、环境变量、信号
    /// 处理设置、各种用户/组信息，或者标准 I/O
    /// 文件描述符的某些方面可能已经改变。如果需要“事务性的启动”
    /// 来优雅地处理错误，建议改用
    /// 跨平台的 `spawn`。
    #[stable(feature = "process_exec2", since = "1.9.0")]
    #[must_use]
    fn exec(&mut self) -> io::Error;

    /// 设置可执行文件参数
    ///
    /// 把第一个进程参数 `argv[0]` 设为
    /// 默认可执行文件路径之外的东西。
    #[stable(feature = "process_set_argv0", since = "1.45.0")]
    fn arg0<S>(&mut self, arg: S) -> &mut process::Command
    where
        S: AsRef<OsStr>;

    /// 设置子进程的进程组 ID（PGID）。相当于在子进程中的
    /// 一次 `setpgid` 调用，但可能更高效。
    ///
    /// 进程组决定了哪些进程会收到信号。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 在终端里按 Ctrl-C 会把 SIGINT 发送给
    /// 当前前台进程组里的所有进程。通过在一个新的进程组里启动 `sleep`
    /// 子进程，它就不会收到来自
    /// 终端的 SIGINT。
    ///
    /// 父进程可以安装一个信号处理函数，按照
    /// 自己的方式来管理子进程。
    ///
    /// 进程组 ID 为 0 时，会使用进程 ID 作为 PGID。
    ///
    #[cfg_attr(target_family = "unix", doc = "```no_run")]
    #[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
    /// use std::process::Command;
    /// use std::os::unix::process::CommandExt;
    ///
    /// Command::new("sleep")
    ///     .arg("10")
    ///     .process_group(0)
    ///     .spawn()?
    ///     .wait()?;
    /// #
    /// # Ok::<_, Box<dyn std::error::Error>>(())
    /// ```
    #[stable(feature = "process_set_process_group", since = "1.64.0")]
    fn process_group(&mut self, pgroup: i32) -> &mut process::Command;

    /// 设置子进程的根目录。这会在子进程中调用 `chroot`，在执行
    /// 命令之前。
    ///
    /// 这发生在切换到用
    /// [`process::Command::current_dir`] 指定的目录之前，并且那个目录是相对于新的根目录的。
    ///
    /// 如果没有用 [`process::Command::current_dir`] 指定目录，这会把
    /// 目录设为 `/`，以避免让当前目录留在 chroot 之外。（这是
    /// 和底层 `chroot` 系统调用有意不同的一点。）
    ///
    /// 这通常需要特权，例如 root 或某个特定的能力（capability）。
    ///
    /// 注意，`chroot` 不保证在所有操作系统上都是异步信号安全的，而在
    /// `fork` 和 `exec` 之间调用的函数必须是异步信号安全的。不过，在实践中，
    /// 先 `fork`、再 `chroot`、再 `exec` 的能力是 Rust 的目标平台
    /// 广泛提供、并且被众多程序依赖的。
    ///
    /// `chroot` 本身并不是一个完整的安全或沙盒措施。它可以构成
    /// 某种隔离机制的一部分，但要完全隔离一个进程还需要额外的步骤。
    ///
    /// 更多细节请参阅 [`chroot`] 的手册页。
    ///
    /// [`chroot`]: https://man7.org/linux/man-pages/man2/chroot.2.html
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_family = "unix", doc = "```no_run")]
    #[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
    /// #![feature(process_chroot)]
    /// use std::process::Command;
    /// use std::os::unix::process::CommandExt;
    ///
    /// Command::new("binary-within-new-root")
    ///    .chroot("/new-root")
    ///    .spawn()?
    ///    .wait()?;
    /// #
    /// # Ok::<_, Box<dyn std::error::Error>>(())
    #[doc = "```"]
    #[unstable(feature = "process_chroot", issue = "141298")]
    fn chroot<P: AsRef<Path>>(&mut self, dir: P) -> &mut process::Command;

    #[unstable(feature = "process_setsid", issue = "105376")]
    fn setsid(&mut self, setsid: bool) -> &mut process::Command;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl CommandExt for process::Command {
    #[rustdoc_skip_body]
    fn uid(&mut self, id: UserId) -> &mut process::Command {
        self.as_inner_mut().uid(id);
        self
    }

    #[rustdoc_skip_body]
    fn gid(&mut self, id: GroupId) -> &mut process::Command {
        self.as_inner_mut().gid(id);
        self
    }

    #[rustdoc_skip_body]
    fn groups(&mut self, groups: &[GroupId]) -> &mut process::Command {
        self.as_inner_mut().groups(groups);
        self
    }

    #[rustdoc_skip_body]
    unsafe fn pre_exec<F>(&mut self, f: F) -> &mut process::Command
    where
        F: FnMut() -> io::Result<()> + Send + Sync + 'static,
    {
        self.as_inner_mut().pre_exec(Box::new(f));
        self
    }

    #[rustdoc_skip_body]
    fn exec(&mut self) -> io::Error {
        // NOTE: This may *not* be safe to call after `libc::fork`, because it
        // may allocate. That may be worth fixing at some point in the future.
        self.as_inner_mut().exec(sys::process::Stdio::Inherit)
    }

    #[rustdoc_skip_body]
    fn arg0<S>(&mut self, arg: S) -> &mut process::Command
    where
        S: AsRef<OsStr>,
    {
        self.as_inner_mut().set_arg_0(arg.as_ref());
        self
    }

    #[rustdoc_skip_body]
    fn process_group(&mut self, pgroup: i32) -> &mut process::Command {
        self.as_inner_mut().pgroup(pgroup);
        self
    }

    #[rustdoc_skip_body]
    fn chroot<P: AsRef<Path>>(&mut self, dir: P) -> &mut process::Command {
        self.as_inner_mut().chroot(dir.as_ref());
        self
    }

    #[rustdoc_skip_body]
    fn setsid(&mut self, setsid: bool) -> &mut process::Command {
        self.as_inner_mut().setsid(setsid);
        self
    }
}

/// 对 [`ExitStatus`] 和 [`ExitStatusError`] 的 Unix 特有扩展。
///
/// 在 Unix 上，[`ExitStatus`] **不一定表示一个退出状态**（exit status，
/// 也就是传给 `_exit` 系统调用或者由
/// [`ExitStatus::code()`](ExitStatus::code) 返回的那种）。它表示**任意 wait 状态**，
/// 也就是 [`wait`] 系列系统
/// 调用之一返回的状态。
///
/// 一个 Unix wait 状态（也就是 Rust 的 [`ExitStatus`]）可以表示一个 Unix 退出状态，但也可以
/// 表示其他种类的进程事件。
///
/// [`wait`]: https://pubs.opengroup.org/onlinepubs/9799919799/functions/wait.html
#[stable(feature = "rust1", since = "1.0.0")]
pub impl(self) trait ExitStatusExt {
    /// 用底层的原始整数状态值创建一个新的 [`ExitStatus`] 或 [`ExitStatusError`]，
    /// 这个值来自 [`wait`]。
    ///
    /// 这个值应该是一个 **wait 状态，而不是退出状态**。
    ///
    /// # <a id="example"></a>示例
    ///
    /// 一个因信号而终止的 [`wait`] 状态带着信号编号，[`ExitStatus::signal`]
    /// 用平台的 [`WTERMSIG`][`wait`] 宏把它恢复出来。注意，wait 状态的
    /// 位布局**没有**被 POSIX 规定，它是平台特有的。按照大多数
    /// Unix 平台上的惯例，信号编号占据低 7 位，退出码字节留为
    /// 零，所以一个 1 到 126 之间的单纯的信号编号会被当作一个因信号而终止的 wait
    /// 状态。下面的例子依赖这个惯例，因此不保证
    /// 在每个目标上都成立：
    ///
    #[cfg_attr(target_family = "unix", doc = "```no_run")]
    #[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
    /// # if cfg!(target_os = "fuchsia") { return; }
    /// use std::os::unix::process::ExitStatusExt;
    /// use std::process::ExitStatus;
    ///
    /// let signal = 15; // SIGTERM
    /// assert!(signal > 0 && signal < 0x7f, "not a valid Unix termination signal: {signal}");
    ///
    /// let status = ExitStatus::from_raw(signal);
    /// assert!(!status.success());
    /// assert_eq!(status.code(), None);
    /// assert_eq!(status.signal(), Some(15));
    /// ```
    ///
    /// 生成一个带有给定退出码（0-255）的 [`ExitStatus`] 是和系统有关的。
    /// [`ExitStatus::code`] 返回的值被规定为来自对
    /// [`WEXITSTATUS`][`wait`] 宏的应用，但是没有 POSIX 规定的构造函数，位
    /// 布局也没有被规定。几乎所有的 Unix libc 都按照
    /// 普遍的惯例把 8 位退出码存在第 8..16 位里，所以用 `(code & 0xff) << 8` 构造的状态通常
    /// 能往返转换回原来的退出码：
    ///
    #[cfg_attr(target_family = "unix", doc = "```no_run")]
    #[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
    /// # if cfg!(target_os = "fuchsia") { return; }
    /// use std::os::unix::process::ExitStatusExt;
    /// use std::process::ExitStatus;
    ///
    /// let code = 41;
    /// let status = ExitStatus::from_raw((code & 0xff) << 8);
    /// assert_eq!(status.code(), Some(41));
    /// assert!(!status.success());
    /// ```
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// - `ExitStatusError::from_raw` 在试图创建一个 [`ExitStatusError`] 时会 panic，前提是
    ///    用来创建的 [`wait`] 状态为 `0`。
    /// - `ExitStatus::from_raw` 总是成功，永远不会 panic。
    ///
    /// [`wait`]: https://pubs.opengroup.org/onlinepubs/9799919799/functions/wait.html
    #[stable(feature = "exit_status_from", since = "1.12.0")]
    fn from_raw(raw: i32) -> Self;

    /// 如果进程是被信号终止的，就返回那个信号。
    ///
    /// 换句话说，如果 [`WIFSIGNALED`][`wait`]，这就返回 [`WTERMSIG`][`wait`]。对于这样的状态，
    /// [`ExitStatus::code`] 返回 `None`：
    ///
    #[cfg_attr(target_family = "unix", doc = "```no_run")]
    #[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
    /// # if cfg!(target_os = "fuchsia") { return; }
    /// use std::os::unix::process::ExitStatusExt;
    /// use std::process::ExitStatus;
    ///
    /// let sigterm = 15;
    /// let status = ExitStatus::from_raw(sigterm);
    /// assert_eq!(status.code(), None);
    /// assert_eq!(status.signal(), Some(sigterm));
    /// ```
    ///
    /// 一个收到信号的进程可能捕获并处理它，然后带着
    /// 退出码正常退出。这时，`signal` 返回 `None`。
    ///
    /// Rust 不会通过 shell（例如 `bash` 和 `sh`）来运行命令，但
    /// 可以手动这样做。调用 shell 时，信号值表示
    /// 顶层 shell 本身是否收到了终止信号。相反，如果是被调用的 shell *内部*的
    /// 一个命令收到了终止信号，许多 shell 会把信号编号加上
    /// 128 转换成退出码。例如，在 `sh` 下运行的一个命令收到了
    /// [`SIGTERM`]，按惯例 shell 会报告退出码 `15 + 128`，也就是 `143`。
    ///
    /// [`SIGTERM`]: https://pubs.opengroup.org/onlinepubs/9799919799/utilities/kill.html
    /// [`wait`]: https://pubs.opengroup.org/onlinepubs/9799919799/functions/wait.html
    #[stable(feature = "rust1", since = "1.0.0")]
    fn signal(&self) -> Option<i32>;

    /// 如果进程是被信号终止的，说明它是否转储了核心（core dump）。
    #[stable(feature = "unix_process_wait_more", since = "1.58.0")]
    fn core_dumped(&self) -> bool;

    /// 如果进程是被信号停止的，就返回那个信号。
    ///
    /// 换句话说，如果 [`WIFSTOPPED`][`wait`]，这就返回 [`WSTOPSIG`][`wait`]。只有当这个状态来自一个
    /// 传入了 [`WUNTRACED`][`wait`] 的 [`wait`] 系统调用，然后又被转换成 [`ExitStatus`] 时，这才有可能。
    ///
    /// [`wait`]: https://pubs.opengroup.org/onlinepubs/9799919799/functions/wait.html
    #[stable(feature = "unix_process_wait_more", since = "1.58.0")]
    fn stopped_signal(&self) -> Option<i32>;

    /// 进程是否从一个停止状态继续运行了。
    ///
    /// 也就是 [`WIFCONTINUED`][`wait`]。只有当这个状态来自一个 [`wait`] 系统调用，
    /// 并且它传入了 [`WCONTINUED`][`wait`]，然后又被转换成 [`ExitStatus`] 时，这才有可能。
    ///
    /// [`wait`]: https://pubs.opengroup.org/onlinepubs/9799919799/functions/wait.html
    #[stable(feature = "unix_process_wait_more", since = "1.58.0")]
    fn continued(&self) -> bool;

    /// 返回底层的原始 [`wait`] 状态。
    ///
    /// 返回的整数是一个 **wait 状态，而不是退出状态**。
    ///
    /// [`wait`]: https://pubs.opengroup.org/onlinepubs/9799919799/functions/wait.html
    #[stable(feature = "unix_process_wait_more", since = "1.58.0")]
    fn into_raw(self) -> i32;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl ExitStatusExt for process::ExitStatus {
    #[rustdoc_skip_body]
    fn from_raw(raw: i32) -> Self {
        process::ExitStatus::from_inner(From::from(raw))
    }

    #[rustdoc_skip_body]
    fn signal(&self) -> Option<i32> {
        self.as_inner().signal()
    }

    #[rustdoc_skip_body]
    fn core_dumped(&self) -> bool {
        self.as_inner().core_dumped()
    }

    #[rustdoc_skip_body]
    fn stopped_signal(&self) -> Option<i32> {
        self.as_inner().stopped_signal()
    }

    #[rustdoc_skip_body]
    fn continued(&self) -> bool {
        self.as_inner().continued()
    }

    #[rustdoc_skip_body]
    fn into_raw(self) -> i32 {
        self.as_inner().into_raw().into()
    }
}

#[unstable(feature = "exit_status_error", issue = "84908")]
impl ExitStatusExt for process::ExitStatusError {
    fn from_raw(raw: i32) -> Self {
        process::ExitStatus::from_raw(raw)
            .exit_ok()
            .expect_err("<ExitStatusError as ExitStatusExt>::from_raw(0) but zero is not an error")
    }

    fn signal(&self) -> Option<i32> {
        self.into_status().signal()
    }

    fn core_dumped(&self) -> bool {
        self.into_status().core_dumped()
    }

    fn stopped_signal(&self) -> Option<i32> {
        self.into_status().stopped_signal()
    }

    fn continued(&self) -> bool {
        self.into_status().continued()
    }

    fn into_raw(self) -> i32 {
        self.into_status().into_raw()
    }
}

#[unstable(feature = "unix_send_signal", issue = "141975")]
pub impl(self) trait ChildExt {
    /// 向一个子进程发送信号。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果信号无效，这个函数会返回一个错误。信号对应的
    /// 整数值是和实现有关的，所以建议使用提供
    /// posix 绑定的 crate。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_family = "unix", doc = "```no_run")]
    #[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
    /// #![feature(unix_send_signal)]
    ///
    /// use std::{io, os::unix::process::ChildExt, process::{Command, Stdio}};
    ///
    /// use libc::SIGTERM;
    ///
    /// fn main() -> io::Result<()> {
    ///     # if cfg!(not(all(target_vendor = "apple", not(target_os = "macos")))) {
    ///     let child = Command::new("cat").stdin(Stdio::piped()).spawn()?;
    ///     child.send_signal(SIGTERM)?;
    ///     # }
    ///     Ok(())
    /// }
    /// ```
    fn send_signal(&self, signal: i32) -> io::Result<()>;

    /// 向一个子进程的进程组发送信号。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果信号无效，或者
    /// 子进程没有进程组，这个函数会返回一个错误。信号对应的
    /// 整数值是和实现有关的，所以建议
    /// 使用提供 posix 绑定的 crate。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_family = "unix", doc = "```no_run")]
    #[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
    /// #![feature(unix_send_signal)]
    ///
    /// use std::{io, os::unix::process::{ChildExt, CommandExt}, process::{Command, Stdio}};
    ///
    /// use libc::SIGTERM;
    ///
    /// fn main() -> io::Result<()> {
    ///     # if cfg!(not(all(target_vendor = "apple", not(target_os = "macos")))) {
    ///     let child = Command::new("cat")
    ///         .stdin(Stdio::piped())
    ///         .process_group(0)
    ///         .spawn()?;
    ///     child.send_process_group_signal(SIGTERM)?;
    ///     # }
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "unix_send_signal", issue = "141975")]
    fn send_process_group_signal(&self, signal: i32) -> io::Result<()>;

    /// 强制子进程的进程组退出。
    ///
    /// 这类似于 [`Child::kill`]，但作用于
    /// 子进程的进程组里的每一个进程。
    ///
    /// 用 [`CommandExt::process_group`] 把一个子进程分配到一个
    /// 已有的进程组，或者让它成为新进程组的组长。
    /// 默认情况下，启动的进程处于父进程的进程组里。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_family = "unix", doc = "```no_run")]
    #[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
    /// #![feature(unix_kill_process_group)]
    ///
    /// use std::{os::unix::process::{ChildExt, CommandExt}, process::{Command, Stdio}};
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut child = Command::new("cat")
    ///         .stdin(Stdio::piped())
    ///         .process_group(0)
    ///         .spawn()?;
    ///     child.kill_process_group()?;
    ///     Ok(())
    /// }
    /// ```
    ///
    /// [`Child::kill`]: process::Child::kill
    #[unstable(feature = "unix_kill_process_group", issue = "156537")]
    fn kill_process_group(&self) -> io::Result<()>;
}

#[unstable(feature = "unix_send_signal", issue = "141975")]
impl ChildExt for process::Child {
    #[rustdoc_skip_body]
    fn send_signal(&self, signal: i32) -> io::Result<()> {
        self.handle.send_signal(signal)
    }

    #[rustdoc_skip_body]
    fn send_process_group_signal(&self, signal: i32) -> io::Result<()> {
        self.handle.send_process_group_signal(signal)
    }

    #[cfg(not(target_os = "espidf"))]
    #[rustdoc_skip_body]
    fn kill_process_group(&self) -> io::Result<()> {
        self.handle.send_process_group_signal(libc::SIGKILL)
    }

    #[cfg(target_os = "espidf")]
    fn kill_process_group(&self) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "process groups are not supported on espidf",
        ))
    }
}

#[stable(feature = "process_extensions", since = "1.2.0")]
impl FromRawFd for process::Stdio {
    #[inline]
    #[rustdoc_skip_body]
    unsafe fn from_raw_fd(fd: RawFd) -> process::Stdio {
        let fd = sys::fd::FileDesc::from_raw_fd(fd);
        let io = sys::process::Stdio::Fd(fd);
        process::Stdio::from_inner(io)
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<OwnedFd> for process::Stdio {
    /// 接管一个文件描述符的所有权，返回一个 [`Stdio`](process::Stdio)，
    /// 它可以把一个流附加到这个文件描述符上。
    #[inline]
    #[rustdoc_skip_body]
    fn from(fd: OwnedFd) -> process::Stdio {
        let fd = sys::fd::FileDesc::from_inner(fd);
        let io = sys::process::Stdio::Fd(fd);
        process::Stdio::from_inner(io)
    }
}

#[stable(feature = "process_extensions", since = "1.2.0")]
impl AsRawFd for process::ChildStdin {
    #[inline]
    #[rustdoc_skip_body]
    fn as_raw_fd(&self) -> RawFd {
        self.as_inner().as_raw_fd()
    }
}

#[stable(feature = "process_extensions", since = "1.2.0")]
impl AsRawFd for process::ChildStdout {
    #[inline]
    #[rustdoc_skip_body]
    fn as_raw_fd(&self) -> RawFd {
        self.as_inner().as_raw_fd()
    }
}

#[stable(feature = "process_extensions", since = "1.2.0")]
impl AsRawFd for process::ChildStderr {
    #[inline]
    #[rustdoc_skip_body]
    fn as_raw_fd(&self) -> RawFd {
        self.as_inner().as_raw_fd()
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawFd for process::ChildStdin {
    #[inline]
    #[rustdoc_skip_body]
    fn into_raw_fd(self) -> RawFd {
        self.into_inner().into_inner().into_raw_fd()
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawFd for process::ChildStdout {
    #[inline]
    #[rustdoc_skip_body]
    fn into_raw_fd(self) -> RawFd {
        self.into_inner().into_inner().into_raw_fd()
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawFd for process::ChildStderr {
    #[inline]
    #[rustdoc_skip_body]
    fn into_raw_fd(self) -> RawFd {
        self.into_inner().into_inner().into_raw_fd()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsFd for crate::process::ChildStdin {
    #[inline]
    #[rustdoc_skip_body]
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.as_inner().as_fd()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<crate::process::ChildStdin> for OwnedFd {
    /// 接管一个 [`ChildStdin`](crate::process::ChildStdin) 的文件描述符的所有权。
    #[inline]
    #[rustdoc_skip_body]
    fn from(child_stdin: crate::process::ChildStdin) -> OwnedFd {
        child_stdin.into_inner().into_inner()
    }
}

/// 用提供的 `OwnedFd` 创建一个 `ChildStdin`。
///
/// 提供的文件描述符必须指向一个管道，
/// 并且带有 `CLOEXEC` 标志。
#[stable(feature = "child_stream_from_fd", since = "1.74.0")]
impl From<OwnedFd> for process::ChildStdin {
    #[inline]
    #[rustdoc_skip_body]
    fn from(fd: OwnedFd) -> process::ChildStdin {
        let pipe = ChildPipe::from_inner(fd);
        process::ChildStdin::from_inner(pipe)
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsFd for crate::process::ChildStdout {
    #[inline]
    #[rustdoc_skip_body]
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.as_inner().as_fd()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<crate::process::ChildStdout> for OwnedFd {
    /// 接管一个 [`ChildStdout`](crate::process::ChildStdout) 的文件描述符的所有权。
    #[inline]
    #[rustdoc_skip_body]
    fn from(child_stdout: crate::process::ChildStdout) -> OwnedFd {
        child_stdout.into_inner().into_inner()
    }
}

/// 用提供的 `OwnedFd` 创建一个 `ChildStdout`。
///
/// 提供的文件描述符必须指向一个管道，
/// 并且带有 `CLOEXEC` 标志。
#[stable(feature = "child_stream_from_fd", since = "1.74.0")]
impl From<OwnedFd> for process::ChildStdout {
    #[inline]
    #[rustdoc_skip_body]
    fn from(fd: OwnedFd) -> process::ChildStdout {
        let pipe = ChildPipe::from_inner(fd);
        process::ChildStdout::from_inner(pipe)
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsFd for crate::process::ChildStderr {
    #[inline]
    #[rustdoc_skip_body]
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.as_inner().as_fd()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<crate::process::ChildStderr> for OwnedFd {
    /// 接管一个 [`ChildStderr`](crate::process::ChildStderr) 的文件描述符的所有权。
    #[inline]
    #[rustdoc_skip_body]
    fn from(child_stderr: crate::process::ChildStderr) -> OwnedFd {
        child_stderr.into_inner().into_inner()
    }
}

/// 用提供的 `OwnedFd` 创建一个 `ChildStderr`。
///
/// 提供的文件描述符必须指向一个管道，
/// 并且带有 `CLOEXEC` 标志。
#[stable(feature = "child_stream_from_fd", since = "1.74.0")]
impl From<OwnedFd> for process::ChildStderr {
    #[inline]
    #[rustdoc_skip_body]
    fn from(fd: OwnedFd) -> process::ChildStderr {
        let pipe = ChildPipe::from_inner(fd);
        process::ChildStderr::from_inner(pipe)
    }
}

/// 返回操作系统分配的、和这个进程的父进程相关联的进程标识符。
///
/// # <a id="example"></a>示例
///
#[cfg_attr(target_family = "unix", doc = "```")]
#[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
/// # if cfg!(skip_unsupported_miri_tests) { return; }
/// use std::os::unix::process;
/// let parent = process::parent_id();
/// println!("The parent process has ID {}", parent);
/// ```
#[must_use]
#[stable(feature = "unix_ppid", since = "1.27.0")]
pub fn parent_id() -> u32 {
    sys::process::getppid()
}

/// 返回当前进程的实际用户 ID（real user ID）。
///
/// # <a id="example"></a>示例
///
#[cfg_attr(target_family = "unix", doc = "```")]
#[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
/// #![feature(unix_process_user_group_ids)]
/// use std::os::unix::process;
///
/// fn main() {
///     let uid = process::uid();
///     println!("The current process has UID {}", uid);
/// }
/// ```
#[must_use]
#[unstable(feature = "unix_process_user_group_ids", issue = "166252")]
pub fn uid() -> u32 {
    sys::process::getuid()
}

/// 返回当前进程的有效用户 ID（effective user ID）。
///
/// # <a id="example"></a>示例
///
#[cfg_attr(target_family = "unix", doc = "```")]
#[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
/// #![feature(unix_process_user_group_ids)]
/// use std::os::unix::process;
///
/// fn main() {
///     let euid = process::effective_uid();
///     println!("The current process has effective UID {}", euid);
/// }
/// ```
#[must_use]
#[unstable(feature = "unix_process_user_group_ids", issue = "166252")]
pub fn effective_uid() -> u32 {
    sys::process::geteuid()
}

/// 返回当前进程的实际组 ID（real group ID）。
///
/// # <a id="example"></a>示例
///
#[cfg_attr(target_family = "unix", doc = "```")]
#[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
/// #![feature(unix_process_user_group_ids)]
/// use std::os::unix::process;
///
/// fn main() {
/// #     if cfg!(skip_unsupported_miri_tests) { return; }
///     let gid = process::gid();
///     println!("The current process has GID {}", gid);
/// }
/// ```
#[must_use]
#[unstable(feature = "unix_process_user_group_ids", issue = "166252")]
pub fn gid() -> u32 {
    sys::process::getgid()
}

/// 返回当前进程的有效组 ID（effective group ID）。
///
/// # <a id="example"></a>示例
///
#[cfg_attr(target_family = "unix", doc = "```")]
#[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
/// #![feature(unix_process_user_group_ids)]
/// use std::os::unix::process;
///
/// fn main() {
/// #     if cfg!(skip_unsupported_miri_tests) { return; }
///     let egid = process::effective_gid();
///     println!("The current process has effective GID {}", egid);
/// }
/// ```
#[must_use]
#[unstable(feature = "unix_process_user_group_ids", issue = "166252")]
pub fn effective_gid() -> u32 {
    sys::process::getegid()
}

/// 返回当前进程的补充组 ID（supplementary group IDs）。
///
/// Unix 的用户和进程都是一个主要组的成员，此外还可以是任意数量的额外组的成员，这些额外的组被称为“补充组”（supplementary groups）。
/// 这个函数返回当前进程所属的那些补充组的 ID。
///
/// 这个列表可能是空的。它是否包含[有效组 ID](effective_gid)，
/// 取决于平台。
///
/// # <a id="errors"></a>错误
///
/// 如果操作系统没能提供组 ID，这个函数会返回一个错误。
///
/// # <a id="example"></a>示例
///
#[cfg_attr(target_family = "unix", doc = "```")]
#[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
/// #![feature(unix_supplementary_groups)]
/// use std::os::unix::process;
///
/// # if cfg!(skip_unsupported_miri_tests) { return; }
/// let groups = process::supplementary_groups().expect("failed to query supplementary groups");
/// println!("The current process has supplementary group IDs {groups:?}");
/// ```
#[unstable(feature = "unix_supplementary_groups", issue = "166559")]
pub fn supplementary_groups() -> io::Result<Vec<u32>> {
    sys::process::getgroups()
}
