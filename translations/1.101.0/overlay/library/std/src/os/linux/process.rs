//! 对 [`std::process`] 模块中基本类型的 Linux 特有扩展。
//!
//! [`std::process`]: crate::process

#![unstable(feature = "linux_pidfd", issue = "82971")]

use crate::io::Result;
use crate::macros::rustdoc_skip_body;
use crate::os::unix::io::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
use crate::process::{self, ExitStatus};
use crate::sys::{AsInner, AsInnerMut, FromInner, IntoInner};
#[cfg(not(doc))]
use crate::sys::{fd::FileDesc, process::PidFd as InnerPidFd};

#[cfg(doc)]
struct InnerPidFd;

/// 这个类型表示一个指向某个进程的文件描述符。
///
/// `PidFd` 可以通过在 [`Command`] 上设置相应的选项来获得，
/// 即 [`create_pidfd`]。随后，创建出来的 pidfd（进程文件描述符）可以
/// 通过调用 [`pidfd`] 或 [`into_pidfd`] 从 [`Child`] 那里取回。
///
/// # <a id="examples"></a>示例
///
#[cfg_attr(target_os = "linux", doc = "```no_run")]
#[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
/// #![feature(linux_pidfd)]
/// use std::os::linux::process::{CommandExt, ChildExt};
/// use std::process::Command;
///
/// let mut child = Command::new("echo")
///     .create_pidfd(true)
///     .spawn()
///     .expect("Failed to spawn child");
///
/// let pidfd = child
///     .into_pidfd()
///     .expect("Failed to retrieve pidfd");
///
/// // The file descriptor will be closed when `pidfd` is dropped.
/// ```
/// 更多细节请参阅 [`pidfd_open(2)`] 的手册页（man page）。
///
/// [`Command`]: process::Command
/// [`create_pidfd`]: CommandExt::create_pidfd
/// [`Child`]: process::Child
/// [`pidfd`]: fn@ChildExt::pidfd
/// [`into_pidfd`]: ChildExt::into_pidfd
/// [`pidfd_open(2)`]: https://man7.org/linux/man-pages/man2/pidfd_open.2.html
#[derive(Debug)]
#[repr(transparent)]
pub struct PidFd {
    inner: InnerPidFd,
}

impl PidFd {
    /// 强制子进程退出。
    ///
    /// 和 [`Child::kill`] 不同，它甚至可以尝试杀死
    /// 已经被回收（reaped，已经被父进程取走退出状态）的子进程，因为 PidFd 不会受到 pid 回收
    /// 竞态的影响。但这样做会返回一个错误。
    ///
    /// [`Child::kill`]: process::Child::kill
    #[rustdoc_skip_body]
    pub fn kill(&self) -> Result<()> {
        self.inner.kill()
    }

    /// 等待子进程完全退出，返回它退出时的状态。
    ///
    /// 和 [`Child::wait`] 不同，它不保证关闭标准输入（stdin）的句柄。
    ///
    /// 另外，在 6.15 之前的内核上，只有第一次尝试
    /// 回收子进程会返回一个 ExitStatus，之后再尝试
    /// 都会返回一个错误。
    ///
    /// [`Child::wait`]: process::Child::wait
    #[rustdoc_skip_body]
    pub fn wait(&self) -> Result<ExitStatus> {
        self.inner.wait().map(FromInner::from_inner)
    }

    /// 如果子进程已经退出，尝试获取它的退出状态。
    ///
    /// 在 6.15 之前的内核上，和 [`Child::try_wait`] 不同，只有第一次尝试
    /// 回收子进程会返回一个 ExitStatus，之后再尝试都会返回一个错误。
    ///
    /// [`Child::try_wait`]: process::Child::try_wait
    #[rustdoc_skip_body]
    pub fn try_wait(&self) -> Result<Option<ExitStatus>> {
        Ok(self.inner.try_wait()?.map(FromInner::from_inner))
    }
}

impl AsInner<InnerPidFd> for PidFd {
    #[inline]
    fn as_inner(&self) -> &InnerPidFd {
        &self.inner
    }
}

impl FromInner<InnerPidFd> for PidFd {
    fn from_inner(inner: InnerPidFd) -> PidFd {
        PidFd { inner }
    }
}

impl IntoInner<InnerPidFd> for PidFd {
    fn into_inner(self) -> InnerPidFd {
        self.inner
    }
}

impl AsRawFd for PidFd {
    #[inline]
    #[rustdoc_skip_body]
    fn as_raw_fd(&self) -> RawFd {
        self.as_inner().as_inner().as_raw_fd()
    }
}

impl FromRawFd for PidFd {
    #[rustdoc_skip_body]
    unsafe fn from_raw_fd(fd: RawFd) -> Self {
        Self::from_inner(InnerPidFd::from_raw_fd(fd))
    }
}

impl IntoRawFd for PidFd {
    #[rustdoc_skip_body]
    fn into_raw_fd(self) -> RawFd {
        self.into_inner().into_inner().into_raw_fd()
    }
}

impl AsFd for PidFd {
    #[rustdoc_skip_body]
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.as_inner().as_inner().as_fd()
    }
}

impl From<OwnedFd> for PidFd {
    #[rustdoc_skip_body]
    fn from(fd: OwnedFd) -> Self {
        Self::from_inner(InnerPidFd::from_inner(FileDesc::from_inner(fd)))
    }
}

impl From<PidFd> for OwnedFd {
    #[rustdoc_skip_body]
    fn from(pid_fd: PidFd) -> Self {
        pid_fd.into_inner().into_inner().into_inner()
    }
}

/// 针对 [`Child`] 的操作系统特有扩展
///
/// [`Child`]: process::Child
pub impl(crate) trait ChildExt {
    /// 获取为这个 [`Child`] 创建的 [`PidFd`] 的一个引用，如果有的话。
    ///
    /// 只有在创建对应的命令时用
    /// [`create_pidfd`] 请求创建它（也就是创建对应的 [`Command`] 的时候），pidfd 才会可用。
    ///
    /// 即使请求了，pidfd 也可能不可用，原因可能是使用的是较旧
    /// 版本的 Linux，或者发生了其他某个错误。
    ///
    /// [`Command`]: process::Command
    /// [`create_pidfd`]: CommandExt::create_pidfd
    /// [`Child`]: process::Child
    fn pidfd(&self) -> Result<&PidFd>;

    /// 返回为这个 [`Child`] 创建的 [`PidFd`]，如果有的话。
    /// 否则返回 self 本身。
    ///
    /// 只有当 pidfd 的创建已经被请求时，它才会可用，也就是在
    /// 创建对应的 [`Command`] 时用 [`create_pidfd`] 请求了创建。
    ///
    /// 取走 PidFd 的所有权会消耗 Child，这是为了避免 pid 复用
    /// 竞态。如果你还不想拆开 Child，请使用 [`pidfd`] 和 [`BorrowedFd::try_clone_to_owned`]，
    /// 这样就不用拆开 Child。
    ///
    /// 即使请求了，pidfd 也可能不可用，原因可能是使用的是较旧
    /// 版本的 Linux，或者发生了其他某个错误。
    ///
    /// [`Command`]: process::Command
    /// [`create_pidfd`]: CommandExt::create_pidfd
    /// [`pidfd`]: ChildExt::pidfd
    /// [`Child`]: process::Child
    fn into_pidfd(self) -> crate::result::Result<PidFd, Self>
    where
        Self: Sized;
}

/// 对 [`Command`] 的操作系统特有扩展
///
/// [`Command`]: process::Command
pub impl(self) trait CommandExt {
    /// 设置是否应该为由这个命令启动的 [`Child`] 创建一个 [`PidFd`](struct@PidFd)，
    /// 这个命令就是这里的 [`Command`]。
    /// 默认情况下，不会创建 pidfd。
    ///
    /// 可以用 [`pidfd`] 或 [`into_pidfd`] 从子进程那里取回 pidfd。
    ///
    /// 只有在能够以一种有保证的、没有竞态的方式创建 pidfd 时，
    /// 它才会被创建。否则，[`pidfd`] 会返回一个错误。
    ///
    /// 如果 pidfd 已经被成功创建，并且还没有从 `Child` 那里被取走，
    /// 那么对 `kill()`、`wait()` 和 `try_wait()` 的调用会使用 pidfd，
    /// 而不是 pid。这可以防止 pid 复用竞态，例如
    /// 同一进程中的恶意库过早回收僵尸子进程
    /// （zombie children）所造成的竞态，它们是通过 `waitpid(-1, ...)` 调用来回收的。
    ///
    /// [`Command`]: process::Command
    /// [`Child`]: process::Child
    /// [`pidfd`]: fn@ChildExt::pidfd
    /// [`into_pidfd`]: ChildExt::into_pidfd
    fn create_pidfd(&mut self, val: bool) -> &mut process::Command;
}

impl CommandExt for process::Command {
    #[rustdoc_skip_body]
    fn create_pidfd(&mut self, val: bool) -> &mut process::Command {
        self.as_inner_mut().create_pidfd(val);
        self
    }
}
