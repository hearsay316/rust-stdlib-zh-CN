//! Linux 和 Android 特有的套接字功能。

use crate::io;
use crate::macros::rustdoc_skip_body;
use crate::os::unix::net;
use crate::sys::AsInner;

/// Linux 特有的、针对 `AF_UNIX` 套接字 [`UnixDatagram`]
/// 和 [`UnixStream`] 的功能。
///
/// [`UnixDatagram`]: net::UnixDatagram
/// [`UnixStream`]: net::UnixStream
#[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
pub impl(self) trait UnixSocketExt {
    /// 查询套接字选项 `SO_PASSCRED` 的当前设置。
    #[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
    fn passcred(&self) -> io::Result<bool>;

    /// 启用或禁用套接字选项 `SO_PASSCRED`。
    ///
    /// 这个选项让发送进程的凭据（credentials，表明发送者身份的信息）能够
    /// 作为一条控制消息在 [`AncillaryData`] 中被收到。
    ///
    /// [`AncillaryData`]: net::AncillaryData
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(
        any(target_os = "linux", target_os = "android", target_os = "cygwin"),
        doc = "```no_run"
    )]
    #[cfg_attr(
        not(any(target_os = "linux", target_os = "android", target_os = "cygwin")),
        doc = "```ignore (needs linux)"
    )]
    /// #![feature(unix_socket_ancillary_data)]
    /// #[cfg(target_os = "linux")]
    /// use std::os::linux::net::UnixSocketExt;
    /// #[cfg(target_os = "android")]
    /// use std::os::android::net::UnixSocketExt;
    /// use std::os::unix::net::UnixDatagram;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let sock = UnixDatagram::unbound()?;
    ///     sock.set_passcred(true).expect("set_passcred failed");
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
    fn set_passcred(&self, passcred: bool) -> io::Result<()>;
}

#[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
impl UnixSocketExt for net::UnixDatagram {
    #[rustdoc_skip_body]
    fn passcred(&self) -> io::Result<bool> {
        self.as_inner().passcred()
    }

    #[rustdoc_skip_body]
    fn set_passcred(&self, passcred: bool) -> io::Result<()> {
        self.as_inner().set_passcred(passcred)
    }
}

#[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
impl UnixSocketExt for net::UnixStream {
    #[rustdoc_skip_body]
    fn passcred(&self) -> io::Result<bool> {
        self.as_inner().passcred()
    }

    #[rustdoc_skip_body]
    fn set_passcred(&self, passcred: bool) -> io::Result<()> {
        self.as_inner().set_passcred(passcred)
    }
}
