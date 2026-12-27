//! 用于 TCP/UDP 通信的网络原语。
//!
//! 这个模块为传输控制协议和用户
//! 数据报协议提供网络功能，还提供了 IP 地址和套接字地址的类型，以及
//! 和网络属性有关的函数。
//!
//! # <a id="organization"></a>模块结构
//!
//! * [`TcpListener`] 和 [`TcpStream`] 提供通过 TCP 通信的功能
//! * [`UdpSocket`] 提供通过 UDP 通信的功能
//! * [`IpAddr`] 表示 IPv4 或 IPv6 的 IP 地址；[`Ipv4Addr`] 和
//!   [`Ipv6Addr`] 分别是 IPv4 和 IPv6 地址
//! * [`SocketAddr`] 表示 IPv4 或 IPv6 的套接字地址；[`SocketAddrV4`]
//!   和 [`SocketAddrV6`] 分别是 IPv4 和 IPv6 套接字地址
//! * [`ToSocketAddrs`] 是一个 trait，用于在
//!   和 [`TcpListener`]、[`TcpStream`] 或 [`UdpSocket`] 这样的网络对象打交道时进行通用的地址解析
//! * 其他的类型是这个模块里各种方法的返回类型或参数类型
//!
//! 在可能的情况下，Rust 默认禁止子进程继承套接字对象。例如，
//! 在 UNIX 系统里使用 `CLOEXEC` 标志，在 Windows 上使用 `HANDLE_FLAG_INHERIT`
//! 标志。

#![stable(feature = "rust1", since = "1.0.0")]

#[stable(feature = "rust1", since = "1.0.0")]
pub use core::net::AddrParseError;

#[unstable(feature = "gethostname", issue = "135142")]
pub use self::hostname::hostname;
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::ip_addr::{IpAddr, Ipv4Addr, Ipv6Addr, Ipv6MulticastScope};
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::socket_addr::{SocketAddr, SocketAddrV4, SocketAddrV6, ToSocketAddrs};
#[unstable(feature = "tcplistener_into_incoming", issue = "88373")]
pub use self::tcp::IntoIncoming;
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::tcp::{Incoming, TcpListener, TcpStream};
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::udp::UdpSocket;

mod hostname;
mod ip_addr;
mod socket_addr;
mod tcp;
#[cfg(all(test, not(target_os = "l4re")))]
pub(crate) mod tests;
mod udp;

/// 可以传给 [`TcpStream::shutdown`] 方法的可能的值。
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
#[stable(feature = "rust1", since = "1.0.0")]
pub enum Shutdown {
    /// [`TcpStream`] 的读的那一部分应该被关闭。
    ///
    /// 所有当前被阻塞的和将来的[读][reads]都会返回 <code>[Ok]\(0)</code>。
    ///
    /// [reads]: crate::io::Read "io::Read"
    #[stable(feature = "rust1", since = "1.0.0")]
    Read,
    /// [`TcpStream`] 的写的那一部分应该被关闭。
    ///
    /// 所有当前被阻塞的和将来的[写][writes]都会返回一个错误。
    ///
    /// [writes]: crate::io::Write "io::Write"
    #[stable(feature = "rust1", since = "1.0.0")]
    Write,
    /// [`TcpStream`] 的读和写这两部分都应该被关闭。
    ///
    /// 更多信息请参阅 [`Shutdown::Read`] 和 [`Shutdown::Write`]。
    #[stable(feature = "rust1", since = "1.0.0")]
    Both,
}
