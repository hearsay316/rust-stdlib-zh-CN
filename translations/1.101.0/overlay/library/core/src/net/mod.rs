//! 用于 IP 通信的基础网络类型。
//!
//! 这个模块提供表示 IP 地址和套接字地址（程序收发网络数据所用的地址）的类型。
//!
//! # <a id="organization"></a>模块结构
//!
//! * [`IpAddr`] 可以表示 IPv4 或 IPv6 地址；[`Ipv4Addr`] 和
//!   [`Ipv6Addr`] 分别表示 IPv4 和 IPv6 地址。
//! * [`SocketAddr`] 可以表示 IPv4 或 IPv6 套接字地址；[`SocketAddrV4`]
//!   和 [`SocketAddrV6`] 分别表示 IPv4 和 IPv6 套接字地址。

#![stable(feature = "ip_in_core", since = "1.77.0")]

#[stable(feature = "rust1", since = "1.0.0")]
pub use self::ip_addr::{IpAddr, Ipv4Addr, Ipv6Addr, Ipv6MulticastScope};
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::parser::AddrParseError;
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::socket_addr::{SocketAddr, SocketAddrV4, SocketAddrV6};

mod display_buffer;
mod ip_addr;
mod parser;
mod socket_addr;
