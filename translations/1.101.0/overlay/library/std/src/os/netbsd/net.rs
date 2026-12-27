//! NetBSD 特有的网络功能。

#![unstable(feature = "unix_socket_ancillary_data", issue = "76915")]

use crate::io;
use crate::os::unix::net;
use crate::sys::AsInner;

/// NetBSD 特有的、针对 `AF_UNIX` 套接字 [`UnixDatagram`]
/// 和 [`UnixStream`] 的功能。
///
/// [`UnixDatagram`]: net::UnixDatagram
/// [`UnixStream`]: net::UnixStream
#[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
pub impl(self) trait UnixSocketExt {
    /// 查询套接字选项 `LOCAL_CREDS` 的当前设置。
    #[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
    fn local_creds(&self) -> io::Result<bool>;

    /// 启用或禁用套接字选项 `LOCAL_CREDS`。
    ///
    /// 这个选项让发送进程的凭据（credentials，表明发送者身份的信息）能够
    /// 作为一条控制消息在 [`AncillaryData`] 中被收到。
    ///
    /// [`AncillaryData`]: net::AncillaryData
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "netbsd", doc = "```no_run")]
    #[cfg_attr(not(target_os = "netbsd"), doc = "```ignore (needs netbsd)")]
    /// #![feature(unix_socket_ancillary_data)]
    /// use std::os::netbsd::net::UnixSocketExt;
    /// use std::os::unix::net::UnixDatagram;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let sock = UnixDatagram::unbound()?;
    ///     sock.set_local_creds(true).expect("set_local_creds failed");
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
    fn set_local_creds(&self, local_creds: bool) -> io::Result<()>;
}

#[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
impl UnixSocketExt for net::UnixDatagram {
    fn local_creds(&self) -> io::Result<bool> {
        self.as_inner().local_creds()
    }

    fn set_local_creds(&self, local_creds: bool) -> io::Result<()> {
        self.as_inner().set_local_creds(local_creds)
    }
}

#[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
impl UnixSocketExt for net::UnixStream {
    fn local_creds(&self) -> io::Result<bool> {
        self.as_inner().local_creds()
    }

    fn set_local_creds(&self, local_creds: bool) -> io::Result<()> {
        self.as_inner().set_local_creds(local_creds)
    }
}
