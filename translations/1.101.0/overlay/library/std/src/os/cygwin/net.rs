//! Cygwin 特有的网络功能。
//!
//! 在 Cygwin 上，Unix 域套接字有一些限制：
//! * 系统调用 `accept` 和 `connect` 需要
//! [握手](https://inbox.sourceware.org/cygwin/Z_UERXFI1g-1v3p2@calimero.vinschen.de/T/#t)。
//! * 不能绑定到抽象地址。
//! * 无界（Unbounded）unix 套接字有一个抽象的本地地址。
//! * 不支持带控制数据的 recvmsg。

#![stable(feature = "unix_socket_abstract", since = "1.70.0")]

#[stable(feature = "unix_socket_abstract", since = "1.70.0")]
pub use crate::os::net::linux_ext::addr::SocketAddrExt;
#[unstable(feature = "unix_socket_ancillary_data", issue = "76915")]
pub use crate::os::net::linux_ext::socket::UnixSocketExt;
#[stable(feature = "tcp_quickack", since = "1.89.0")]
pub use crate::os::net::linux_ext::tcp::TcpStreamExt;
