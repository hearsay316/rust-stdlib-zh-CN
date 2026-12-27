//! FreeBSD 特有的网络功能。

#![unstable(feature = "unix_socket_ancillary_data", issue = "76915")]

use crate::io;
use crate::os::unix::net;
use crate::sys::AsInner;

/// FreeBSD 特有的、针对 `AF_UNIX` 套接字 [`UnixDatagram`]
/// 和 [`UnixStream`] 的功能。
///
/// [`UnixDatagram`]: net::UnixDatagram
/// [`UnixStream`]: net::UnixStream
#[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
pub impl(self) trait UnixSocketExt {
    /// 查询套接字选项 `LOCAL_CREDS_PERSISTENT` 的当前设置。
    #[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
    fn local_creds_persistent(&self) -> io::Result<bool>;

    /// 启用或禁用套接字选项 `LOCAL_CREDS_PERSISTENT`。
    ///
    /// 这个选项让发送进程的凭据（credentials，表明发送者身份的信息）能够
    /// 作为一条控制消息在 [`AncillaryData`] 中被收到。
    ///
    /// [`AncillaryData`]: net::AncillaryData
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "freebsd", doc = "```no_run")]
    #[cfg_attr(not(target_os = "freebsd"), doc = "```ignore (needs freebsd)")]
    /// #![feature(unix_socket_ancillary_data)]
    /// use std::os::freebsd::net::UnixSocketExt;
    /// use std::os::unix::net::UnixDatagram;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let sock = UnixDatagram::unbound()?;
    ///     sock.set_local_creds_persistent(true).expect("set_local_creds_persistent failed");
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
    fn set_local_creds_persistent(&self, local_creds_persistent: bool) -> io::Result<()>;
}

#[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
impl UnixSocketExt for net::UnixDatagram {
    fn local_creds_persistent(&self) -> io::Result<bool> {
        self.as_inner().local_creds_persistent()
    }

    fn set_local_creds_persistent(&self, local_creds_persistent: bool) -> io::Result<()> {
        self.as_inner().set_local_creds_persistent(local_creds_persistent)
    }
}

#[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
impl UnixSocketExt for net::UnixStream {
    fn local_creds_persistent(&self) -> io::Result<bool> {
        self.as_inner().local_creds_persistent()
    }

    fn set_local_creds_persistent(&self, local_creds_persistent: bool) -> io::Result<()> {
        self.as_inner().set_local_creds_persistent(local_creds_persistent)
    }
}
