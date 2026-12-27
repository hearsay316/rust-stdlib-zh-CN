use super::display_buffer::DisplayBuffer;
use crate::fmt::{self, Write};
use crate::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// 互联网套接字地址（程序收发网络数据使用的地址），可以是 IPv4 或 IPv6。
///
/// 互联网套接字地址由 [IP 地址][IP address]和一个 16 位端口号组成，
/// 还可能带有随 IP 版本而定的额外信息。详情请看 [`SocketAddrV4`] 和
/// [`SocketAddrV6`] 各自的文档。
///
/// [IP address]: IpAddr
///
/// # <a id="portability"></a>可移植性
///
/// `SocketAddr` 的设计目的是让套接字地址能在不同平台上用同一种类型表示。
/// 它很可能不同于目标操作系统 API（系统提供给程序调用的接口）内部用的套接字地址类型。
/// 和所有 `repr(Rust)` 结构体一样，它的确切内存布局（字段在内存中的排列方式）没有规定，
/// 不能指望不同次构建得到相同的布局。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::net::{IpAddr, Ipv4Addr, SocketAddr};
///
/// let socket = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
///
/// assert_eq!("127.0.0.1:8080".parse(), Ok(socket));
/// assert_eq!(socket.port(), 8080);
/// assert_eq!(socket.is_ipv4(), true);
/// ```
#[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[stable(feature = "rust1", since = "1.0.0")]
pub enum SocketAddr {
    /// IPv4 套接字地址。
    #[stable(feature = "rust1", since = "1.0.0")]
    V4(#[stable(feature = "rust1", since = "1.0.0")] SocketAddrV4),
    /// IPv6 套接字地址。
    #[stable(feature = "rust1", since = "1.0.0")]
    V6(#[stable(feature = "rust1", since = "1.0.0")] SocketAddrV6),
}

/// IPv4 套接字地址。
///
/// IPv4 套接字地址由 [`IPv4` 地址][`IPv4` address]和一个 16 位端口号组成。
/// 参见 [IETF RFC 793]。
///
/// [`SocketAddr`] 是一个能同时表示 IPv4 和 IPv6 套接字地址的类型。
///
/// [IETF RFC 793]: https://tools.ietf.org/html/rfc793
/// [`IPv4` address]: Ipv4Addr
///
/// # <a id="portability"></a>可移植性
///
/// `SocketAddrV4` 的设计目的是让套接字地址能在不同平台上用同一种类型表示。
/// 它很可能不同于目标操作系统 API 内部用的套接字地址类型。
/// 和所有 `repr(Rust)` 结构体一样，它的确切内存布局没有规定，
/// 不能指望不同次构建得到相同的布局。
///
/// # <a id="textual-representation"></a>文本写法
///
/// `SocketAddrV4` 实现了 [`FromStr`](crate::str::FromStr)（可从字符串读出地址）。
/// 输入先是按[文本写法][textual representation]书写的 IPv4 地址，
/// 再接一个 `:` 和十进制端口号。
/// 其他格式都不接受。
///
/// [textual representation]: Ipv4Addr#textual-representation
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::net::{Ipv4Addr, SocketAddrV4};
///
/// let socket = SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 8080);
///
/// assert_eq!("127.0.0.1:8080".parse(), Ok(socket));
/// assert_eq!(socket.ip(), &Ipv4Addr::new(127, 0, 0, 1));
/// assert_eq!(socket.port(), 8080);
/// ```
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct SocketAddrV4 {
    ip: Ipv4Addr,
    port: u16,
}

/// IPv6 套接字地址。
///
/// IPv6 套接字地址由 [`IPv6` 地址][`IPv6` address]和一个 16 位端口号组成，
/// 另外还有记录流信息（与数据流有关的信息）和作用域标识符（区分地址在哪个范围内有效的编号）的字段。
/// （详情见 [IETF RFC 3493, Section 3.3]。）
///
/// [`SocketAddr`] 是一个能同时表示 IPv4 和 IPv6 套接字地址的类型。
///
/// [IETF RFC 3493, Section 3.3]: https://tools.ietf.org/html/rfc3493#section-3.3
/// [`IPv6` address]: Ipv6Addr
///
/// # <a id="portability"></a>可移植性
///
/// `SocketAddrV6` 的设计目的是让套接字地址能在不同平台上用同一种类型表示。
/// 它很可能不同于目标操作系统 API 内部用的套接字地址类型。
/// 和所有 `repr(Rust)` 结构体一样，它的确切内存布局没有规定，
/// 不能指望不同次构建得到相同的布局。
///
/// # <a id="textual-representation"></a>文本写法
///
/// `SocketAddrV6` 实现了 [`FromStr`](crate::str::FromStr)（可从字符串读出地址）。
/// 它使用 [IETF RFC 5952] 推荐的方括号格式，
/// 作用域标识符则按 [IETF RFC 4007] 的规定书写。
///
/// 它接受按下列顺序组成的地址：
///   - 一个左方括号（`[`）
///   - 按[文本写法][textual representation]书写的 IPv6 地址
///   - _可选_：一个百分号（`%`），紧跟作用域标识符，
///     标识符写成十进制整数
///   - 一个右方括号（`]`）
///   - 一个冒号（`:`）
///   - 用十进制整数表示的端口号。
///
/// 例如，字符串 `[2001:db8::413]:443` 表示一个 `SocketAddrV6`，
/// 其地址为 `2001:db8::413`，端口号为 `443`。字符串
/// `[2001:db8::413%612]:443` 表示同一个地址和端口，
/// 只是多了作用域标识符 `612`。
///
/// 其他格式都不接受。
///
/// [IETF RFC 5952]: https://tools.ietf.org/html/rfc5952#section-6
/// [IETF RFC 4007]: https://tools.ietf.org/html/rfc4007#section-11
/// [textual representation]: Ipv6Addr#textual-representation
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::net::{Ipv6Addr, SocketAddrV6};
///
/// let socket = SocketAddrV6::new(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1), 8080, 0, 0);
///
/// assert_eq!("[2001:db8::1]:8080".parse(), Ok(socket));
/// assert_eq!(socket.ip(), &Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1));
/// assert_eq!(socket.port(), 8080);
///
/// let mut with_scope = socket.clone();
/// with_scope.set_scope_id(3);
/// assert_eq!("[2001:db8::1%3]:8080".parse(), Ok(with_scope));
/// ```
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct SocketAddrV6 {
    ip: Ipv6Addr,
    port: u16,
    flowinfo: u32,
    scope_id: u32,
}

impl SocketAddr {
    /// 用一个 [IP 地址][IP address] 和一个端口号创建新的套接字地址（程序收发网络数据使用的地址）。
    ///
    /// [IP address]: IpAddr
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    ///
    /// let socket = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
    /// assert_eq!(socket.ip(), IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)));
    /// assert_eq!(socket.port(), 8080);
    /// ```
    #[stable(feature = "ip_addr", since = "1.7.0")]
    #[must_use]
    #[rustc_const_stable(feature = "const_socketaddr", since = "1.69.0")]
    #[inline]
    pub const fn new(ip: IpAddr, port: u16) -> SocketAddr {
        match ip {
            IpAddr::V4(a) => SocketAddr::V4(SocketAddrV4::new(a, port)),
            IpAddr::V6(a) => SocketAddr::V6(SocketAddrV6::new(a, port, 0, 0)),
        }
    }

    /// 返回这个套接字地址关联的 IP 地址。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    ///
    /// let socket = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
    /// assert_eq!(socket.ip(), IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)));
    /// ```
    #[must_use]
    #[stable(feature = "ip_addr", since = "1.7.0")]
    #[rustc_const_stable(feature = "const_socketaddr", since = "1.69.0")]
    #[inline]
    pub const fn ip(&self) -> IpAddr {
        match *self {
            SocketAddr::V4(ref a) => IpAddr::V4(*a.ip()),
            SocketAddr::V6(ref a) => IpAddr::V6(*a.ip()),
        }
    }

    /// 修改这个套接字地址关联的 IP 地址。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    ///
    /// let mut socket = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
    /// socket.set_ip(IpAddr::V4(Ipv4Addr::new(10, 10, 0, 1)));
    /// assert_eq!(socket.ip(), IpAddr::V4(Ipv4Addr::new(10, 10, 0, 1)));
    /// ```
    #[inline]
    #[stable(feature = "sockaddr_setters", since = "1.9.0")]
    #[rustc_const_stable(feature = "const_sockaddr_setters", since = "1.87.0")]
    pub const fn set_ip(&mut self, new_ip: IpAddr) {
        // `match (*self, new_ip)` would have us mutate a copy of self only to throw it away.
        match (self, new_ip) {
            (&mut SocketAddr::V4(ref mut a), IpAddr::V4(new_ip)) => a.set_ip(new_ip),
            (&mut SocketAddr::V6(ref mut a), IpAddr::V6(new_ip)) => a.set_ip(new_ip),
            (self_, new_ip) => *self_ = Self::new(new_ip, self_.port()),
        }
    }

    /// 返回这个套接字地址关联的端口号。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    ///
    /// let socket = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
    /// assert_eq!(socket.port(), 8080);
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_socketaddr", since = "1.69.0")]
    #[inline]
    pub const fn port(&self) -> u16 {
        match *self {
            SocketAddr::V4(ref a) => a.port(),
            SocketAddr::V6(ref a) => a.port(),
        }
    }

    /// 修改这个套接字地址关联的端口号。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    ///
    /// let mut socket = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
    /// socket.set_port(1025);
    /// assert_eq!(socket.port(), 1025);
    /// ```
    #[inline]
    #[stable(feature = "sockaddr_setters", since = "1.9.0")]
    #[rustc_const_stable(feature = "const_sockaddr_setters", since = "1.87.0")]
    pub const fn set_port(&mut self, new_port: u16) {
        match *self {
            SocketAddr::V4(ref mut a) => a.set_port(new_port),
            SocketAddr::V6(ref mut a) => a.set_port(new_port),
        }
    }

    /// 返回 [`true`] 的条件是：这个 `SocketAddr` 里的 [IP 地址][IP address] 是一个
    /// [`IPv4` 地址][`IPv4` address]；其他情况都返回 [`false`]。
    ///
    /// [IP address]: IpAddr
    /// [`IPv4` address]: IpAddr::V4
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr, SocketAddr};
    ///
    /// let socket = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 8080);
    /// assert_eq!(socket.is_ipv4(), true);
    /// assert_eq!(socket.is_ipv6(), false);
    /// ```
    #[must_use]
    #[stable(feature = "sockaddr_checker", since = "1.16.0")]
    #[rustc_const_stable(feature = "const_socketaddr", since = "1.69.0")]
    #[inline]
    pub const fn is_ipv4(&self) -> bool {
        matches!(*self, SocketAddr::V4(_))
    }

    /// 返回 [`true`] 的条件是：这个 `SocketAddr` 里的 [IP 地址][IP address] 是一个
    /// [`IPv6` 地址][`IPv6` address]；其他情况都返回 [`false`]。
    ///
    /// [IP address]: IpAddr
    /// [`IPv6` address]: IpAddr::V6
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv6Addr, SocketAddr};
    ///
    /// let socket = SocketAddr::new(IpAddr::V6(Ipv6Addr::new(0, 0, 0, 0, 0, 65535, 0, 1)), 8080);
    /// assert_eq!(socket.is_ipv4(), false);
    /// assert_eq!(socket.is_ipv6(), true);
    /// ```
    #[must_use]
    #[stable(feature = "sockaddr_checker", since = "1.16.0")]
    #[rustc_const_stable(feature = "const_socketaddr", since = "1.69.0")]
    #[inline]
    pub const fn is_ipv6(&self) -> bool {
        matches!(*self, SocketAddr::V6(_))
    }

    /// 返回同一 IP 版本的未指定套接字地址。
    ///
    /// 对 IPv4 返回 `0.0.0.0:0`，对 IPv6 返回 `[::]:0`。对于 IPv6，这个
    /// 方法会保留流信息（与数据流有关的信息）和作用域 ID（标明地址在哪个范围内有效的编号）。
    ///
    /// 当你必须把套接字绑定到本地的未指定地址，
    /// 且要让该地址与远端地址使用相同的 IP 版本时，就用这个方法。
    ///
    /// # <a id="examples"></a>示例
    /// ```
    /// #![feature(addr_unspecified_from)]
    /// use std::net::{SocketAddr, SocketAddrV4, SocketAddrV6, Ipv4Addr, Ipv6Addr};
    ///
    /// let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 3000));
    /// assert_eq!(
    ///     SocketAddr::unspecified_from(addr),
    ///     SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))
    /// );
    ///
    /// let addr = SocketAddr::V6(SocketAddrV6::new(
    ///     Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1),
    ///     443,
    ///     0x1234,
    ///     5,
    /// ));
    ///
    /// let unspecified = SocketAddr::unspecified_from(addr);
    /// assert_eq!(unspecified.ip(), Ipv6Addr::UNSPECIFIED);
    /// if let SocketAddr::V6(v6) = unspecified {
    ///     assert_eq!(v6.flowinfo(), 0x1234);
    ///     assert_eq!(v6.scope_id(), 5);
    /// }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "addr_unspecified_from", issue = "158975")]
    pub const fn unspecified_from(this: Self) -> Self {
        match this {
            Self::V4(_) => Self::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)),
            Self::V6(addr) => Self::V6(SocketAddrV6::new(
                Ipv6Addr::UNSPECIFIED,
                0,
                addr.flowinfo(),
                addr.scope_id(),
            )),
        }
    }
}

impl SocketAddrV4 {
    /// 用一个 [`IPv4` 地址][`IPv4` address] 和一个端口号创建新的套接字地址。
    ///
    /// [`IPv4` address]: Ipv4Addr
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV4, Ipv4Addr};
    ///
    /// let socket = SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 8080);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[rustc_const_stable(feature = "const_socketaddr", since = "1.69.0")]
    #[inline]
    pub const fn new(ip: Ipv4Addr, port: u16) -> SocketAddrV4 {
        SocketAddrV4 { ip, port }
    }

    /// 返回这个套接字地址关联的 IP 地址。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV4, Ipv4Addr};
    ///
    /// let socket = SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 8080);
    /// assert_eq!(socket.ip(), &Ipv4Addr::new(127, 0, 0, 1));
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_socketaddr", since = "1.69.0")]
    #[inline]
    pub const fn ip(&self) -> &Ipv4Addr {
        &self.ip
    }

    /// 修改这个套接字地址关联的 IP 地址。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV4, Ipv4Addr};
    ///
    /// let mut socket = SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 8080);
    /// socket.set_ip(Ipv4Addr::new(192, 168, 0, 1));
    /// assert_eq!(socket.ip(), &Ipv4Addr::new(192, 168, 0, 1));
    /// ```
    #[inline]
    #[stable(feature = "sockaddr_setters", since = "1.9.0")]
    #[rustc_const_stable(feature = "const_sockaddr_setters", since = "1.87.0")]
    pub const fn set_ip(&mut self, new_ip: Ipv4Addr) {
        self.ip = new_ip;
    }

    /// 返回这个套接字地址关联的端口号。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV4, Ipv4Addr};
    ///
    /// let socket = SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 8080);
    /// assert_eq!(socket.port(), 8080);
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_socketaddr", since = "1.69.0")]
    #[inline]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// 修改这个套接字地址关联的端口号。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV4, Ipv4Addr};
    ///
    /// let mut socket = SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 8080);
    /// socket.set_port(4242);
    /// assert_eq!(socket.port(), 4242);
    /// ```
    #[inline]
    #[stable(feature = "sockaddr_setters", since = "1.9.0")]
    #[rustc_const_stable(feature = "const_sockaddr_setters", since = "1.87.0")]
    pub const fn set_port(&mut self, new_port: u16) {
        self.port = new_port;
    }
}

impl SocketAddrV6 {
    /// 创建新的套接字地址，需要给出一个 [`IPv6` 地址][`IPv6` address]、一个 16 位的端口号，
    /// 以及 `flowinfo` 和 `scope_id` 字段。
    ///
    /// `flowinfo` 和 `scope_id` 两个参数的更多信息见
    /// [IETF RFC 3493, Section 3.3]。`flowinfo` 的含义和字节序（排列字节的顺序）取决于
    /// 操作系统。详情见 [`SocketAddrV6::flowinfo`]。
    ///
    /// [IETF RFC 3493, Section 3.3]: https://tools.ietf.org/html/rfc3493#section-3.3
    /// [`IPv6` address]: Ipv6Addr
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV6, Ipv6Addr};
    ///
    /// let socket = SocketAddrV6::new(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1), 8080, 0, 0);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[rustc_const_stable(feature = "const_socketaddr", since = "1.69.0")]
    #[inline]
    pub const fn new(ip: Ipv6Addr, port: u16, flowinfo: u32, scope_id: u32) -> SocketAddrV6 {
        SocketAddrV6 { ip, port, flowinfo, scope_id }
    }

    /// 返回这个套接字地址关联的 IP 地址。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV6, Ipv6Addr};
    ///
    /// let socket = SocketAddrV6::new(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1), 8080, 0, 0);
    /// assert_eq!(socket.ip(), &Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1));
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_socketaddr", since = "1.69.0")]
    #[inline]
    pub const fn ip(&self) -> &Ipv6Addr {
        &self.ip
    }

    /// 修改这个套接字地址关联的 IP 地址。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV6, Ipv6Addr};
    ///
    /// let mut socket = SocketAddrV6::new(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1), 8080, 0, 0);
    /// socket.set_ip(Ipv6Addr::new(76, 45, 0, 0, 0, 0, 0, 0));
    /// assert_eq!(socket.ip(), &Ipv6Addr::new(76, 45, 0, 0, 0, 0, 0, 0));
    /// ```
    #[inline]
    #[stable(feature = "sockaddr_setters", since = "1.9.0")]
    #[rustc_const_stable(feature = "const_sockaddr_setters", since = "1.87.0")]
    pub const fn set_ip(&mut self, new_ip: Ipv6Addr) {
        self.ip = new_ip;
    }

    /// 返回这个套接字地址关联的端口号。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV6, Ipv6Addr};
    ///
    /// let socket = SocketAddrV6::new(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1), 8080, 0, 0);
    /// assert_eq!(socket.port(), 8080);
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_socketaddr", since = "1.69.0")]
    #[inline]
    pub const fn port(&self) -> u16 {
        self.port
    }

    /// 修改这个套接字地址关联的端口号。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV6, Ipv6Addr};
    ///
    /// let mut socket = SocketAddrV6::new(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1), 8080, 0, 0);
    /// socket.set_port(4242);
    /// assert_eq!(socket.port(), 4242);
    /// ```
    #[inline]
    #[stable(feature = "sockaddr_setters", since = "1.9.0")]
    #[rustc_const_stable(feature = "const_sockaddr_setters", since = "1.87.0")]
    pub const fn set_port(&mut self, new_port: u16) {
        self.port = new_port;
    }

    /// 返回这个地址关联的流信息（关于如何处理这股网络数据的信息）。
    ///
    /// 它对应 C 语言 `netinet/in.h` 中的 `sin6_flowinfo` 字段。
    /// 这一字段见 [IETF RFC 3493, Section 3.3]。
    /// 早期的 [IETF RFC 2553, Section 3.3] 把这个字段定义为两部分：
    /// 流标签（标记属于同一股数据的包）和流量类别（标记数据应如何处理）。两部分分别见 [IETF RFC 2460] 的
    /// [第 6 节][Section 6]和[第 7 节][Section 7]。[IETF RFC 3493, Section 9] 把完整的定义留给
    /// 将来的规范。
    ///
    /// [IETF RFC 3493, Section 3.3]: https://tools.ietf.org/html/rfc3493#section-3.3
    /// [IETF RFC 3493, Section 9]: https://tools.ietf.org/html/rfc3493#section-9
    /// [IETF RFC 2553, Section 3.3]: https://tools.ietf.org/html/rfc2553#section-3.3
    /// [IETF RFC 2460]: https://tools.ietf.org/html/rfc2460
    /// [Section 6]: https://tools.ietf.org/html/rfc2460#section-6
    /// [Section 7]: https://tools.ietf.org/html/rfc2460#section-7
    ///
    /// # <a id="portability"></a>可移植性
    ///
    /// 这个值的含义和字节序由操作系统决定。Rust 标准库
    /// 向操作系统传入或从它接收这个值时，都不会改变字节序。
    ///
    /// 存入值时，请用操作系统要求的字节序。如果需要
    /// 大端字节序（网络字节序，高位字节在前），用 [`u32::to_be`] 转换后再存入，
    /// 用 [`u32::from_be`] 读取。如果需要小端字节序（低位字节在前），改用 [`u32::to_le`] 和
    /// [`u32::from_le`]。如果需要本机字节序，就不要转换。
    ///
    /// 操作系统可能忽略非零值，也可能只在某些操作中使用它，
    /// 还可能等到程序设置了某个套接字选项才使用它。
    ///
    /// [IETF RFC 3493, Section 3.3] 没规定该字段怎样对应到数据包的内容。
    /// 在用途明确之前，这份 RFC 建议应用程序把字段设为零，
    /// 并忽略系统返回的地址中的这个字段。因此，目前只有零
    /// 能在不同平台上通用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV6, Ipv6Addr};
    ///
    /// let socket = SocketAddrV6::new(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1), 8080, 10, 0);
    /// assert_eq!(socket.flowinfo(), 10);
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_socketaddr", since = "1.69.0")]
    #[inline]
    pub const fn flowinfo(&self) -> u32 {
        self.flowinfo
    }

    /// 修改这个套接字地址关联的流信息。
    ///
    /// 这个值的含义和字节序由操作系统决定。
    /// 详情见 [`SocketAddrV6::flowinfo`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV6, Ipv6Addr};
    ///
    /// let mut socket = SocketAddrV6::new(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1), 8080, 10, 0);
    /// socket.set_flowinfo(56);
    /// assert_eq!(socket.flowinfo(), 56);
    /// ```
    #[inline]
    #[stable(feature = "sockaddr_setters", since = "1.9.0")]
    #[rustc_const_stable(feature = "const_sockaddr_setters", since = "1.87.0")]
    pub const fn set_flowinfo(&mut self, new_flowinfo: u32) {
        self.flowinfo = new_flowinfo;
    }

    /// 返回这个地址关联的作用域 ID（标明地址在哪个范围内有效的编号）。
    ///
    /// 它对应 C 语言 `netinet/in.h` 中的 `sin6_scope_id` 字段。
    /// 这一字段见 [IETF RFC 3493, Section 3.3]。
    ///
    /// [IETF RFC 3493, Section 3.3]: https://tools.ietf.org/html/rfc3493#section-3.3
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV6, Ipv6Addr};
    ///
    /// let socket = SocketAddrV6::new(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1), 8080, 0, 78);
    /// assert_eq!(socket.scope_id(), 78);
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_socketaddr", since = "1.69.0")]
    #[inline]
    pub const fn scope_id(&self) -> u32 {
        self.scope_id
    }

    /// 修改这个套接字地址关联的作用域 ID。
    ///
    /// 详情见 [`SocketAddrV6::scope_id`] 的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{SocketAddrV6, Ipv6Addr};
    ///
    /// let mut socket = SocketAddrV6::new(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1), 8080, 0, 78);
    /// socket.set_scope_id(42);
    /// assert_eq!(socket.scope_id(), 42);
    /// ```
    #[inline]
    #[stable(feature = "sockaddr_setters", since = "1.9.0")]
    #[rustc_const_stable(feature = "const_sockaddr_setters", since = "1.87.0")]
    pub const fn set_scope_id(&mut self, new_scope_id: u32) {
        self.scope_id = new_scope_id;
    }
}

#[stable(feature = "ip_from_ip", since = "1.16.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<SocketAddrV4> for SocketAddr {
    /// 把 [`SocketAddrV4`] 转成 [`SocketAddr::V4`]。
    #[inline]
    fn from(sock4: SocketAddrV4) -> SocketAddr {
        SocketAddr::V4(sock4)
    }
}

#[stable(feature = "ip_from_ip", since = "1.16.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<SocketAddrV6> for SocketAddr {
    /// 把 [`SocketAddrV6`] 转成 [`SocketAddr::V6`]。
    #[inline]
    fn from(sock6: SocketAddrV6) -> SocketAddr {
        SocketAddr::V6(sock6)
    }
}

#[stable(feature = "addr_from_into_ip", since = "1.17.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<I: [const] Into<IpAddr>> From<(I, u16)> for SocketAddr {
    /// 把元组结构体（字段按位置排列的结构体）(Into<[`IpAddr`]>, `u16`) 转成 [`SocketAddr`]。
    ///
    /// 输入是 [`IpAddr::V4`] 时，创建 [`SocketAddr::V4`]；
    /// 输入是 [`IpAddr::V6`] 时，创建 [`SocketAddr::V6`]。
    ///
    /// `u16` 作为新建的 [`SocketAddr`] 的端口号。
    fn from(pieces: (I, u16)) -> SocketAddr {
        SocketAddr::new(pieces.0.into(), pieces.1)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for SocketAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            SocketAddr::V4(ref a) => a.fmt(f),
            SocketAddr::V6(ref a) => a.fmt(f),
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for SocketAddr {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, fmt)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for SocketAddrV4 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // If there are no alignment requirements, write the socket address directly to `f`.
        // Otherwise, write it to a local buffer and then use `f.pad`.
        if f.precision().is_none() && f.width().is_none() {
            write!(f, "{}:{}", self.ip(), self.port())
        } else {
            const LONGEST_IPV4_SOCKET_ADDR: &str = "255.255.255.255:65535";

            let mut buf = DisplayBuffer::buffer::<{ LONGEST_IPV4_SOCKET_ADDR.len() }>();
            let mut buf = DisplayBuffer::new(&mut buf);
            // Buffer is long enough for the longest possible IPv4 socket address, so this should never fail.
            write!(buf, "{}:{}", self.ip(), self.port()).unwrap();

            f.pad(buf.as_str())
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for SocketAddrV4 {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, fmt)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for SocketAddrV6 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // If there are no alignment requirements, write the socket address directly to `f`.
        // Otherwise, write it to a local buffer and then use `f.pad`.
        if f.precision().is_none() && f.width().is_none() {
            match self.scope_id() {
                0 => write!(f, "[{}]:{}", self.ip(), self.port()),
                scope_id => write!(f, "[{}%{}]:{}", self.ip(), scope_id, self.port()),
            }
        } else {
            const LONGEST_IPV6_SOCKET_ADDR: &str =
                "[ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff%4294967295]:65535";

            let mut buf = DisplayBuffer::buffer::<{ LONGEST_IPV6_SOCKET_ADDR.len() }>();
            let mut buf = DisplayBuffer::new(&mut buf);
            match self.scope_id() {
                0 => write!(buf, "[{}]:{}", self.ip(), self.port()),
                scope_id => write!(buf, "[{}%{}]:{}", self.ip(), scope_id, self.port()),
            }
            // Buffer is long enough for the longest possible IPv6 socket address, so this should never fail.
            .unwrap();

            f.pad(buf.as_str())
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for SocketAddrV6 {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, fmt)
    }
}
