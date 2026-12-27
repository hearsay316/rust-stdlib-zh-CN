use super::display_buffer::DisplayBuffer;
use crate::cmp::Ordering;
use crate::fmt::{self, Write};
use crate::hash::{Hash, Hasher};
use crate::mem::transmute;
use crate::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not};

/// IP 地址（用来标识网络通信位置的地址），可以是 IPv4 或 IPv6。
///
/// 这个枚举（可在几种形式中选一种的类型）可装下 [`Ipv4Addr`] 或 [`Ipv6Addr`]。
/// 想了解细节，请看这两个类型各自的文档。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
///
/// let localhost_v4 = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
/// let localhost_v6 = IpAddr::V6(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1));
///
/// assert_eq!("127.0.0.1".parse(), Ok(localhost_v4));
/// assert_eq!("::1".parse(), Ok(localhost_v6));
///
/// assert_eq!(localhost_v4.is_ipv6(), false);
/// assert_eq!(localhost_v4.is_ipv4(), true);
/// ```
#[rustc_diagnostic_item = "IpAddr"]
#[stable(feature = "ip_addr", since = "1.7.0")]
#[derive(Copy, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub enum IpAddr {
    /// IPv4 地址。
    #[stable(feature = "ip_addr", since = "1.7.0")]
    V4(#[stable(feature = "ip_addr", since = "1.7.0")] Ipv4Addr),
    /// IPv6 地址。
    #[stable(feature = "ip_addr", since = "1.7.0")]
    V6(#[stable(feature = "ip_addr", since = "1.7.0")] Ipv6Addr),
}

/// IPv4 地址。
///
/// [IETF RFC 791] 将 IPv4 地址定义为 32 位整数。
/// 这种地址通常写成四个八位组（每组有 8 个二进制位）。
///
/// [`IpAddr`] 是一个能同时表示 IPv4 和 IPv6 地址的类型。
///
/// [IETF RFC 791]: https://tools.ietf.org/html/rfc791
///
/// # <a id="textual-representation"></a>文本写法
///
/// `Ipv4Addr` 实现了 [`FromStr`]（可从字符串读出地址）。四个八位组都用十进制
/// 来写，中间用 `.` 分开。这叫“点分十进制”。
/// 特别要注意：八进制数（以 `0` 开头）和十六进制数（
/// 以 `0x` 开头）都不允许。这是 [IETF RFC 6943] 的规定。
///
/// [IETF RFC 6943]: https://tools.ietf.org/html/rfc6943#section-3.1.1
/// [`FromStr`]: crate::str::FromStr
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::net::Ipv4Addr;
///
/// let localhost = Ipv4Addr::new(127, 0, 0, 1);
/// assert_eq!("127.0.0.1".parse(), Ok(localhost));
/// assert_eq!(localhost.is_loopback(), true);
/// assert!("012.004.002.000".parse::<Ipv4Addr>().is_err()); // all octets are in octal
/// assert!("0000000.0.0.0".parse::<Ipv4Addr>().is_err()); // first octet is a zero in octal
/// assert!("0xcb.0x0.0x71.0x00".parse::<Ipv4Addr>().is_err()); // all octets are in hex
/// ```
#[rustc_diagnostic_item = "Ipv4Addr"]
#[derive(Copy)]
#[derive_const(Clone, PartialEq, Eq)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct Ipv4Addr {
    octets: [u8; 4],
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Hash for Ipv4Addr {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Hashers are often more efficient at hashing a fixed-width integer
        // than a bytestring, so convert before hashing. We don't use to_bits()
        // here as that may involve a byteswap which is unnecessary.
        u32::from_ne_bytes(self.octets).hash(state);
    }
}

/// IPv6 地址。
///
/// [IETF RFC 4291] 将 IPv6 地址定义为 128 位整数。
/// 这种地址通常写成八段，每段 16 位。
///
/// [IETF RFC 4291]: https://tools.ietf.org/html/rfc4291
///
/// # <a id="embedding-ipv4-addresses"></a>嵌入 IPv4 地址
///
/// [`IpAddr`] 是一个能同时表示 IPv4 和 IPv6 地址的类型。
///
/// 为了方便从 IPv4 过渡到 IPv6，标准定义了两种 IPv6 地址。它们内部都含有一个 IPv4 地址：
/// IPv4 兼容地址和 IPv4 映射地址。IPv4 兼容地址已被正式弃用（不再推荐使用）。
///
/// 除了相关标准规定的含义，本实现不给这两类地址赋予任何特殊含义。
/// 所以，例如 `::ffff:127.0.0.1`，
/// 虽然代表一个 IPv4 回环地址（把网络数据发回本机的地址），却不是 IPv6 回环地址。只有 `::1` 才是。
/// 要按 IPv4 处理这些“嵌在 IPv6 中的 IPv4 地址”，必须先把它们转回对应的 IPv4 地址。
///
/// ### <a id="ipv4-compatible-ipv6-addresses"></a>IPv4 兼容的 IPv6 地址
///
/// 这类地址由 [IETF RFC 4291 Section 2.5.5.1] 定义，且已被正式弃用。
/// 该 RFC（标准文档）给出的“IPv4 兼容的 IPv6 地址”格式如下：
///
/// ```text
/// |                80 bits               | 16 |      32 bits        |
/// +--------------------------------------+--------------------------+
/// |0000..............................0000|0000|    IPv4 address     |
/// +--------------------------------------+----+---------------------+
/// ```
/// 因此，`::a.b.c.d` 是表示 IPv4 地址 `a.b.c.d` 的 IPv4 兼容地址。
///
/// 要把 IPv4 地址转成这种兼容地址，请用 [`Ipv4Addr::to_ipv6_compatible`]。
/// 要把这种兼容地址转回对应的 IPv4 地址，请用 [`Ipv6Addr::to_ipv4`]。
///
/// [IETF RFC 4291 Section 2.5.5.1]: https://datatracker.ietf.org/doc/html/rfc4291#section-2.5.5.1
///
/// ### <a id="ipv4-mapped-ipv6-addresses"></a>IPv4 映射的 IPv6 地址
///
/// 这类地址由 [IETF RFC 4291 Section 2.5.5.2] 定义。
/// 该 RFC 给出的“IPv4 映射的 IPv6 地址”格式如下：
///
/// ```text
/// |                80 bits               | 16 |      32 bits        |
/// +--------------------------------------+--------------------------+
/// |0000..............................0000|FFFF|    IPv4 address     |
/// +--------------------------------------+----+---------------------+
/// ```
/// 因此，`::ffff:a.b.c.d` 是表示 IPv4 地址 `a.b.c.d` 的 IPv4 映射地址。
///
/// 要把 IPv4 地址转成这种映射地址，请用 [`Ipv4Addr::to_ipv6_mapped`]。
/// 要把这种映射地址转回对应的 IPv4 地址，请用 [`Ipv6Addr::to_ipv4_mapped`]。
/// [`Ipv6Addr::to_ipv4`] 也能转换 IPv4 映射地址。除此之外，它还能转换 IPv4 兼容地址。
/// 例如，IPv6 的未指定地址 `::` 转成 `0.0.0.0`，回环地址
/// `::1` 转成 `0.0.0.1`。
///
/// [IETF RFC 4291 Section 2.5.5.2]: https://datatracker.ietf.org/doc/html/rfc4291#section-2.5.5.2
///
/// # <a id="textual-representation"></a>文本写法
///
/// `Ipv6Addr` 实现了 [`FromStr`]（可从字符串读出地址）。IPv6 地址的文本写法有多种。
/// 一般来说，每一段用十六进制（用 0–9 和 A–F 表示数字）书写，
/// 各段之间用 `:` 分开。可接受的写法见
/// [IETF RFC 4291 section 2.2]。推荐的规范写法见 [IETF RFC 5952]。
///
/// [`FromStr`]: crate::str::FromStr
/// [IETF RFC 4291 section 2.2]: https://tools.ietf.org/html/rfc4291#section-2.2
/// [IETF RFC 5952]: https://tools.ietf.org/html/rfc5952
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::net::Ipv6Addr;
///
/// let localhost = Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1);
/// assert_eq!("::1".parse(), Ok(localhost));
/// assert_eq!(localhost.is_loopback(), true);
/// ```
#[rustc_diagnostic_item = "Ipv6Addr"]
#[derive(Copy)]
#[derive_const(Clone, PartialEq, Eq)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct Ipv6Addr {
    octets: [u8; 16],
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Hash for Ipv6Addr {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Hashers are often more efficient at hashing a fixed-width integer
        // than a bytestring, so convert before hashing. We don't use to_bits()
        // here as that may involve unnecessary byteswaps.
        u128::from_ne_bytes(self.octets).hash(state);
    }
}

/// [IPv6 组播地址][IPv6 multicast address]（用来向一组接收者发送数据的地址）的作用域（数据可以传到的范围）。定义见 [IETF RFC 7346 section 2]，
/// 它更新了 [IETF RFC 4291 section 2.7]。
///
/// # <a id="stability-guarantees"></a>稳定性保证
///
/// IETF 目前保留作用域 0 和 F，将来可能会为它们指定用途。
/// 所以，目前不能用名字直接引用这两项枚举变体（枚举的两种取值）。
/// 你仍可在代码中用 `as` 转成数字，再检查是不是这两项。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(ip)]
///
/// use std::net::Ipv6Addr;
/// use std::net::Ipv6MulticastScope::*;
///
/// // An IPv6 multicast address with global scope (`ff0e::`).
/// let address = Ipv6Addr::new(0xff0e, 0, 0, 0, 0, 0, 0, 0);
///
/// // Will print "Global scope".
/// match address.multicast_scope() {
///     Some(InterfaceLocal) => println!("Interface-Local scope"),
///     Some(LinkLocal) => println!("Link-Local scope"),
///     Some(RealmLocal) => println!("Realm-Local scope"),
///     Some(AdminLocal) => println!("Admin-Local scope"),
///     Some(SiteLocal) => println!("Site-Local scope"),
///     Some(OrganizationLocal) => println!("Organization-Local scope"),
///     Some(Global) => println!("Global scope"),
///     Some(s) => {
///         let snum = s as u8;
///         if matches!(snum, 0x0 | 0xF) {
///             println!("Reserved scope {snum:X}")
///         } else {
///             println!("Unassigned scope {snum:X}")
///         }
///     }
///     None => println!("Not a multicast address!")
/// }
/// ```
///
/// [IPv6 multicast address]: Ipv6Addr
/// [IETF RFC 7346 section 2]: https://tools.ietf.org/html/rfc7346#section-2
/// [IETF RFC 4291 section 2.7]: https://datatracker.ietf.org/doc/html/rfc4291#section-2.7
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[unstable(feature = "ip", issue = "27709")]
pub enum Ipv6MulticastScope {
    /// 由 IETF 保留。
    #[doc(hidden)]
    #[unstable(
        feature = "ip_multicast_reserved",
        reason = "not yet assigned by IETF",
        issue = "none"
    )]
    Reserved0 = 0x0,
    /// 仅限本接口。
    InterfaceLocal = 0x1,
    /// 仅限本链路。
    LinkLocal = 0x2,
    /// 仅限本域。
    RealmLocal = 0x3,
    /// 仅限本管理域。
    AdminLocal = 0x4,
    /// 仅限本站点。
    SiteLocal = 0x5,

    /// 作用域 6 尚未分配。管理员可以用它
    /// 划定额外的组播区域。
    Unassigned6 = 0x6,
    /// 作用域 7 尚未分配。管理员可以用它
    /// 划定额外的组播区域。
    Unassigned7 = 0x7,
    /// 仅限本组织。
    OrganizationLocal = 0x8,
    /// 作用域 9 尚未分配。管理员可以用它
    /// 划定额外的组播区域。
    Unassigned9 = 0x9,
    /// 作用域 A 尚未分配。管理员可以用它
    /// 划定额外的组播区域。
    UnassignedA = 0xA,
    /// 作用域 B 尚未分配。管理员可以用它
    /// 划定额外的组播区域。
    UnassignedB = 0xB,
    /// 作用域 C 尚未分配。管理员可以用它
    /// 划定额外的组播区域。
    UnassignedC = 0xC,
    /// 作用域 D 尚未分配。管理员可以用它
    /// 划定额外的组播区域。
    UnassignedD = 0xD,
    /// 全局作用域。
    Global = 0xE,
    /// 由 IETF 保留。
    #[doc(hidden)]
    #[unstable(
        feature = "ip_multicast_reserved",
        reason = "not yet assigned by IETF",
        issue = "none"
    )]
    ReservedF = 0xF,
}

impl IpAddr {
    /// 如果这是特殊的未指定地址（没有指定具体 IP 的地址），就返回 [`true`]。
    ///
    /// 详情请看 [`Ipv4Addr::is_unspecified()`] 和
    /// [`Ipv6Addr::is_unspecified()`] 的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    ///
    /// assert_eq!(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)).is_unspecified(), true);
    /// assert_eq!(IpAddr::V6(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 0)).is_unspecified(), true);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(feature = "ip_shared", since = "1.12.0")]
    #[must_use]
    #[inline]
    pub const fn is_unspecified(&self) -> bool {
        match self {
            IpAddr::V4(ip) => ip.is_unspecified(),
            IpAddr::V6(ip) => ip.is_unspecified(),
        }
    }

    /// 返回同一 IP 版本的未指定地址。
    ///
    /// IPv4 返回 `0.0.0.0`，IPv6 返回 `::`。
    ///
    /// 当你需要把套接字（程序收发网络数据的接口）绑定到本地的未指定地址，
    /// 且要让该地址与远端地址使用相同的 IP 版本时，请用这个方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(addr_unspecified_from)]
    /// use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    ///
    /// let ipv4 = IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1));
    /// assert_eq!(IpAddr::unspecified_from(ipv4), IpAddr::V4(Ipv4Addr::UNSPECIFIED));
    ///
    /// let ipv6 = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1));
    /// assert_eq!(IpAddr::unspecified_from(ipv6), IpAddr::V6(Ipv6Addr::UNSPECIFIED));
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "addr_unspecified_from", issue = "158975")]
    pub const fn unspecified_from(this: Self) -> Self {
        match this {
            Self::V4(_) => Self::V4(Ipv4Addr::UNSPECIFIED),
            Self::V6(_) => Self::V6(Ipv6Addr::UNSPECIFIED),
        }
    }

    /// 如果这是回环地址（把网络数据发回本机的地址），就返回 [`true`]。
    ///
    /// 详情请看 [`Ipv4Addr::is_loopback()`] 和
    /// [`Ipv6Addr::is_loopback()`] 的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    ///
    /// assert_eq!(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)).is_loopback(), true);
    /// assert_eq!(IpAddr::V6(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 0x1)).is_loopback(), true);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(feature = "ip_shared", since = "1.12.0")]
    #[must_use]
    #[inline]
    pub const fn is_loopback(&self) -> bool {
        match self {
            IpAddr::V4(ip) => ip.is_loopback(),
            IpAddr::V6(ip) => ip.is_loopback(),
        }
    }

    /// 如果这个地址看起来可以在全球网络中路由（转发数据），就返回 [`true`]。
    ///
    /// 详情请看 [`Ipv4Addr::is_global()`] 和
    /// [`Ipv6Addr::is_global()`] 的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip)]
    ///
    /// use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    ///
    /// assert_eq!(IpAddr::V4(Ipv4Addr::new(80, 9, 12, 3)).is_global(), true);
    /// assert_eq!(IpAddr::V6(Ipv6Addr::new(0, 0, 0x1c9, 0, 0, 0xafc8, 0, 0x1)).is_global(), true);
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn is_global(&self) -> bool {
        match self {
            IpAddr::V4(ip) => ip.is_global(),
            IpAddr::V6(ip) => ip.is_global(),
        }
    }

    /// 如果这是组播地址（向一组接收者发送数据的地址），就返回 [`true`]。
    ///
    /// 详情请看 [`Ipv4Addr::is_multicast()`] 和
    /// [`Ipv6Addr::is_multicast()`] 的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    ///
    /// assert_eq!(IpAddr::V4(Ipv4Addr::new(224, 254, 0, 0)).is_multicast(), true);
    /// assert_eq!(IpAddr::V6(Ipv6Addr::new(0xff00, 0, 0, 0, 0, 0, 0, 0)).is_multicast(), true);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(feature = "ip_shared", since = "1.12.0")]
    #[must_use]
    #[inline]
    pub const fn is_multicast(&self) -> bool {
        match self {
            IpAddr::V4(ip) => ip.is_multicast(),
            IpAddr::V6(ip) => ip.is_multicast(),
        }
    }

    /// 如果这个地址在专供文档示例使用的范围内，就返回 [`true`]。
    ///
    /// 详情请看 [`Ipv4Addr::is_documentation()`] 和
    /// [`Ipv6Addr::is_documentation()`] 的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip)]
    ///
    /// use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    ///
    /// assert_eq!(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 6)).is_documentation(), true);
    /// assert_eq!(
    ///     IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0)).is_documentation(),
    ///     true
    /// );
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn is_documentation(&self) -> bool {
        match self {
            IpAddr::V4(ip) => ip.is_documentation(),
            IpAddr::V6(ip) => ip.is_documentation(),
        }
    }

    /// 如果这个地址在专供基准测试（用统一方法测量性能）的范围内，就返回 [`true`]。
    ///
    /// 详情请看 [`Ipv4Addr::is_benchmarking()`] 和
    /// [`Ipv6Addr::is_benchmarking()`] 的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip)]
    ///
    /// use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    ///
    /// assert_eq!(IpAddr::V4(Ipv4Addr::new(198, 19, 255, 255)).is_benchmarking(), true);
    /// assert_eq!(IpAddr::V6(Ipv6Addr::new(0x2001, 0x2, 0, 0, 0, 0, 0, 0)).is_benchmarking(), true);
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn is_benchmarking(&self) -> bool {
        match self {
            IpAddr::V4(ip) => ip.is_benchmarking(),
            IpAddr::V6(ip) => ip.is_benchmarking(),
        }
    }

    /// 返回 [`true`] 表示这是 [`IPv4` 地址][`IPv4` address]，返回 [`false`] 表示
    /// 不是这种地址。
    ///
    /// [`IPv4` address]: IpAddr::V4
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    ///
    /// assert_eq!(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 6)).is_ipv4(), true);
    /// assert_eq!(IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0)).is_ipv4(), false);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(feature = "ipaddr_checker", since = "1.16.0")]
    #[must_use]
    #[inline]
    pub const fn is_ipv4(&self) -> bool {
        matches!(self, IpAddr::V4(_))
    }

    /// 返回 [`true`] 表示这是 [`IPv6` 地址][`IPv6` address]，返回 [`false`] 表示
    /// 不是这种地址。
    ///
    /// [`IPv6` address]: IpAddr::V6
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    ///
    /// assert_eq!(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 6)).is_ipv6(), false);
    /// assert_eq!(IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0)).is_ipv6(), true);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(feature = "ipaddr_checker", since = "1.16.0")]
    #[must_use]
    #[inline]
    pub const fn is_ipv6(&self) -> bool {
        matches!(self, IpAddr::V6(_))
    }

    /// 如果这是 IPv4 映射的 IPv6 地址（内部包含 IPv4 地址），就把它转成 `IpAddr::V4`；
    /// 否则原样返回 `self`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    ///
    /// let localhost_v4 = Ipv4Addr::new(127, 0, 0, 1);
    ///
    /// assert_eq!(IpAddr::V4(localhost_v4).to_canonical(), localhost_v4);
    /// assert_eq!(IpAddr::V6(localhost_v4.to_ipv6_mapped()).to_canonical(), localhost_v4);
    /// assert_eq!(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)).to_canonical().is_loopback(), true);
    /// assert_eq!(IpAddr::V6(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0x7f00, 0x1)).is_loopback(), false);
    /// assert_eq!(IpAddr::V6(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0x7f00, 0x1)).to_canonical().is_loopback(), true);
    /// ```
    #[inline]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "ip_to_canonical", since = "1.75.0")]
    #[rustc_const_stable(feature = "ip_to_canonical", since = "1.75.0")]
    pub const fn to_canonical(&self) -> IpAddr {
        match self {
            IpAddr::V4(_) => *self,
            IpAddr::V6(v6) => v6.to_canonical(),
        }
    }

    /// 返回组成此地址的各个 8 位整数，结果是切片（访问连续一段元素的视图）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip_as_octets)]
    ///
    /// use std::net::{Ipv4Addr, Ipv6Addr, IpAddr};
    ///
    /// assert_eq!(IpAddr::V4(Ipv4Addr::LOCALHOST).as_octets(), &[127, 0, 0, 1]);
    /// assert_eq!(IpAddr::V6(Ipv6Addr::LOCALHOST).as_octets(),
    ///            &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1])
    /// ```
    #[unstable(feature = "ip_as_octets", issue = "137259")]
    #[must_use]
    #[inline]
    pub const fn as_octets(&self) -> &[u8] {
        match self {
            IpAddr::V4(ip) => ip.as_octets().as_slice(),
            IpAddr::V6(ip) => ip.as_octets().as_slice(),
        }
    }
}

impl Ipv4Addr {
    /// 用四个八位组（每组 8 位）创建一个 IPv4 地址。
    ///
    /// 结果表示 IP 地址 `a`.`b`.`c`.`d`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// let addr = Ipv4Addr::new(127, 0, 0, 1);
    /// ```
    #[rustc_const_stable(feature = "const_ip_32", since = "1.32.0")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub const fn new(a: u8, b: u8, c: u8, d: u8) -> Ipv4Addr {
        Ipv4Addr { octets: [a, b, c, d] }
    }

    /// IPv4 地址占用的二进制位数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// assert_eq!(Ipv4Addr::BITS, 32);
    /// ```
    #[stable(feature = "ip_bits", since = "1.80.0")]
    pub const BITS: u32 = 32;

    /// 把 IPv4 地址转换成 `u32` 整数，按本机字节序（平台排列字节的顺序）存放。
    ///
    /// IPv4 地址使用大端字节序（高位字节在前），但得到的 `u32` 使用目标平台的
    /// 本机字节序。也就是说，`u32` 表示的是整个 IPv4 地址的数值，
    /// 而不是把地址的大端位串原封不动地读成整数。因此，
    /// 用 `0xffffff00` 作掩码（按位与，把选中的位清零）处理这个 `u32`，总会把地址的最后一个八位组
    /// 置为 0，不论目标平台用的是哪种字节序。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// let addr = Ipv4Addr::new(0x12, 0x34, 0x56, 0x78);
    /// assert_eq!(0x12345678, addr.to_bits());
    /// ```
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// let addr = Ipv4Addr::new(0x12, 0x34, 0x56, 0x78);
    /// let addr_bits = addr.to_bits() & 0xffffff00;
    /// assert_eq!(Ipv4Addr::new(0x12, 0x34, 0x56, 0x00), Ipv4Addr::from_bits(addr_bits));
    ///
    /// ```
    #[rustc_const_stable(feature = "ip_bits", since = "1.80.0")]
    #[stable(feature = "ip_bits", since = "1.80.0")]
    #[must_use]
    #[inline]
    pub const fn to_bits(self) -> u32 {
        u32::from_be_bytes(self.octets)
    }

    /// 将使用本机字节序的 `u32` 转成 IPv4 地址。
    ///
    /// 关于字节序的解释，见 [`Ipv4Addr::to_bits`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// let addr = Ipv4Addr::from_bits(0x12345678);
    /// assert_eq!(Ipv4Addr::new(0x12, 0x34, 0x56, 0x78), addr);
    /// ```
    #[rustc_const_stable(feature = "ip_bits", since = "1.80.0")]
    #[stable(feature = "ip_bits", since = "1.80.0")]
    #[must_use]
    #[inline]
    pub const fn from_bits(bits: u32) -> Ipv4Addr {
        Ipv4Addr { octets: bits.to_be_bytes() }
    }

    /// 指向本机的 IPv4 地址：`127.0.0.1`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// let addr = Ipv4Addr::LOCALHOST;
    /// assert_eq!(addr, Ipv4Addr::new(127, 0, 0, 1));
    /// ```
    #[stable(feature = "ip_constructors", since = "1.30.0")]
    pub const LOCALHOST: Self = Ipv4Addr::new(127, 0, 0, 1);

    /// 表示未指定地址的 IPv4 地址：`0.0.0.0`。
    ///
    /// 这对应其他语言里的常量 `INADDR_ANY`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// let addr = Ipv4Addr::UNSPECIFIED;
    /// assert_eq!(addr, Ipv4Addr::new(0, 0, 0, 0));
    /// ```
    #[doc(alias = "INADDR_ANY")]
    #[stable(feature = "ip_constructors", since = "1.30.0")]
    pub const UNSPECIFIED: Self = Ipv4Addr::new(0, 0, 0, 0);

    /// 表示广播地址（向网络上的所有接收者发送数据的地址）的 IPv4 地址：`255.255.255.255`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// let addr = Ipv4Addr::BROADCAST;
    /// assert_eq!(addr, Ipv4Addr::new(255, 255, 255, 255));
    /// ```
    #[stable(feature = "ip_constructors", since = "1.30.0")]
    pub const BROADCAST: Self = Ipv4Addr::new(255, 255, 255, 255);

    /// 返回组成这个地址的四个 8 位整数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// let addr = Ipv4Addr::new(127, 0, 0, 1);
    /// assert_eq!(addr.octets(), [127, 0, 0, 1]);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub const fn octets(&self) -> [u8; 4] {
        self.octets
    }

    /// 用包含四个字节的数组创建一个 `Ipv4Addr`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// let addr = Ipv4Addr::from_octets([13u8, 12u8, 11u8, 10u8]);
    /// assert_eq!(Ipv4Addr::new(13, 12, 11, 10), addr);
    /// ```
    #[stable(feature = "ip_from", since = "1.91.0")]
    #[rustc_const_stable(feature = "ip_from", since = "1.91.0")]
    #[must_use]
    #[inline]
    pub const fn from_octets(octets: [u8; 4]) -> Ipv4Addr {
        Ipv4Addr { octets }
    }

    /// 返回组成这个地址的四个 8 位整数。
    /// 结果是切片（可访问连续一段元素的视图）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip_as_octets)]
    ///
    /// use std::net::Ipv4Addr;
    ///
    /// let addr = Ipv4Addr::new(127, 0, 0, 1);
    /// assert_eq!(addr.as_octets(), &[127, 0, 0, 1]);
    /// ```
    #[unstable(feature = "ip_as_octets", issue = "137259")]
    #[must_use]
    #[inline]
    pub const fn as_octets(&self) -> &[u8; 4] {
        &self.octets
    }

    /// 如果地址是特殊的未指定地址 `0.0.0.0`，就返回 [`true`]。
    ///
    /// 这项性质见 _UNIX Network Programming, Second Edition_，
    /// 作者 W. Richard Stevens，第 891 页。也可参见 [ip7]。
    ///
    /// [ip7]: https://man7.org/linux/man-pages/man7/ip.7.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// assert_eq!(Ipv4Addr::new(0, 0, 0, 0).is_unspecified(), true);
    /// assert_eq!(Ipv4Addr::new(45, 22, 13, 197).is_unspecified(), false);
    /// ```
    #[rustc_const_stable(feature = "const_ip_32", since = "1.32.0")]
    #[stable(feature = "ip_shared", since = "1.12.0")]
    #[must_use]
    #[inline]
    pub const fn is_unspecified(&self) -> bool {
        u32::from_be_bytes(self.octets) == 0
    }

    /// 如果这是回环地址（把网络数据发回本机的地址，范围为 `127.0.0.0/8`），就返回 [`true`]。
    ///
    /// 定义见 [IETF RFC 1122]。
    ///
    /// [IETF RFC 1122]: https://tools.ietf.org/html/rfc1122
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// assert_eq!(Ipv4Addr::new(127, 0, 0, 1).is_loopback(), true);
    /// assert_eq!(Ipv4Addr::new(45, 22, 13, 197).is_loopback(), false);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(since = "1.7.0", feature = "ip_17")]
    #[must_use]
    #[inline]
    pub const fn is_loopback(&self) -> bool {
        self.octets()[0] == 127
    }

    /// 如果这是私有地址（供内部网络使用的地址），就返回 [`true`]。
    ///
    /// [IETF RFC 1918] 将以下范围划为私有地址：
    ///
    ///  - `10.0.0.0/8`
    ///  - `172.16.0.0/12`
    ///  - `192.168.0.0/16`
    ///
    /// [IETF RFC 1918]: https://tools.ietf.org/html/rfc1918
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// assert_eq!(Ipv4Addr::new(10, 0, 0, 1).is_private(), true);
    /// assert_eq!(Ipv4Addr::new(10, 10, 10, 10).is_private(), true);
    /// assert_eq!(Ipv4Addr::new(172, 16, 10, 10).is_private(), true);
    /// assert_eq!(Ipv4Addr::new(172, 29, 45, 14).is_private(), true);
    /// assert_eq!(Ipv4Addr::new(172, 32, 0, 2).is_private(), false);
    /// assert_eq!(Ipv4Addr::new(192, 168, 0, 2).is_private(), true);
    /// assert_eq!(Ipv4Addr::new(192, 169, 0, 2).is_private(), false);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(since = "1.7.0", feature = "ip_17")]
    #[must_use]
    #[inline]
    pub const fn is_private(&self) -> bool {
        match self.octets() {
            [10, ..] => true,
            [172, b, ..] if b >= 16 && b <= 31 => true,
            [192, 168, ..] => true,
            _ => false,
        }
    }

    /// 如果这是链路本地地址（只在同一网络链路内使用，范围为 `169.254.0.0/16`），就返回 [`true`]。
    ///
    /// 定义见 [IETF RFC 3927]。
    ///
    /// [IETF RFC 3927]: https://tools.ietf.org/html/rfc3927
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// assert_eq!(Ipv4Addr::new(169, 254, 0, 0).is_link_local(), true);
    /// assert_eq!(Ipv4Addr::new(169, 254, 10, 65).is_link_local(), true);
    /// assert_eq!(Ipv4Addr::new(16, 89, 10, 65).is_link_local(), false);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(since = "1.7.0", feature = "ip_17")]
    #[must_use]
    #[inline]
    pub const fn is_link_local(&self) -> bool {
        matches!(self.octets(), [169, 254, ..])
    }

    /// 如果这个地址按下面的登记表判断，看起来可以从全球网络访问，就返回 [`true`]。
    /// 判断依据是 [IANA IPv4 特殊用途地址登记表][IANA IPv4 Special-Purpose Address Registry]。
    ///
    /// 一个地址在实际中能不能访问，取决于你的
    /// 网络配置。大多数 IPv4 地址在全球都可访问，
    /// 除非它们被明确划定为*不能*在全球访问。
    ///
    /// 以下是一些常见的全球不可访问地址。列表并不完整：
    ///
    /// - [未指定地址][unspecified address]（[`is_unspecified`](Ipv4Addr::is_unspecified)）
    /// - 保留给私有网络使用的地址（[`is_private`](Ipv4Addr::is_private)）
    /// - 共享地址空间（多个网络共用的一段地址）中的地址（[`is_shared`](Ipv4Addr::is_shared)）
    /// - 回环地址（[`is_loopback`](Ipv4Addr::is_loopback)）
    /// - 链路本地地址（[`is_link_local`](Ipv4Addr::is_link_local)）
    /// - 保留给文档示例的地址（[`is_documentation`](Ipv4Addr::is_documentation)）
    /// - 保留给基准测试的地址（[`is_benchmarking`](Ipv4Addr::is_benchmarking)）
    /// - 保留地址（[`is_reserved`](Ipv4Addr::is_reserved)）
    /// - [广播地址][broadcast address]（[`is_broadcast`](Ipv4Addr::is_broadcast)）
    ///
    /// 想完整了解哪些地址可以在全球访问，请查看 [IANA IPv4 特殊用途地址登记表][IANA IPv4 Special-Purpose Address Registry]。
    ///
    /// [IANA IPv4 Special-Purpose Address Registry]: https://www.iana.org/assignments/iana-ipv4-special-registry/iana-ipv4-special-registry.xhtml
    /// [unspecified address]: Ipv4Addr::UNSPECIFIED
    /// [broadcast address]: Ipv4Addr::BROADCAST
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip)]
    ///
    /// use std::net::Ipv4Addr;
    ///
    /// // Most IPv4 addresses are globally reachable:
    /// assert_eq!(Ipv4Addr::new(80, 9, 12, 3).is_global(), true);
    ///
    /// // However some addresses have been assigned a special meaning
    /// // that makes them not globally reachable. Some examples are:
    ///
    /// // The unspecified address (`0.0.0.0`)
    /// assert_eq!(Ipv4Addr::UNSPECIFIED.is_global(), false);
    ///
    /// // Addresses reserved for private use (`10.0.0.0/8`, `172.16.0.0/12`, 192.168.0.0/16)
    /// assert_eq!(Ipv4Addr::new(10, 254, 0, 0).is_global(), false);
    /// assert_eq!(Ipv4Addr::new(192, 168, 10, 65).is_global(), false);
    /// assert_eq!(Ipv4Addr::new(172, 16, 10, 65).is_global(), false);
    ///
    /// // Addresses in the shared address space (`100.64.0.0/10`)
    /// assert_eq!(Ipv4Addr::new(100, 100, 0, 0).is_global(), false);
    ///
    /// // The loopback addresses (`127.0.0.0/8`)
    /// assert_eq!(Ipv4Addr::LOCALHOST.is_global(), false);
    ///
    /// // Link-local addresses (`169.254.0.0/16`)
    /// assert_eq!(Ipv4Addr::new(169, 254, 45, 1).is_global(), false);
    ///
    /// // Addresses reserved for documentation (`192.0.2.0/24`, `198.51.100.0/24`, `203.0.113.0/24`)
    /// assert_eq!(Ipv4Addr::new(192, 0, 2, 255).is_global(), false);
    /// assert_eq!(Ipv4Addr::new(198, 51, 100, 65).is_global(), false);
    /// assert_eq!(Ipv4Addr::new(203, 0, 113, 6).is_global(), false);
    ///
    /// // Addresses reserved for benchmarking (`198.18.0.0/15`)
    /// assert_eq!(Ipv4Addr::new(198, 18, 0, 0).is_global(), false);
    ///
    /// // Reserved addresses (`240.0.0.0/4`)
    /// assert_eq!(Ipv4Addr::new(250, 10, 20, 30).is_global(), false);
    ///
    /// // The broadcast address (`255.255.255.255`)
    /// assert_eq!(Ipv4Addr::BROADCAST.is_global(), false);
    ///
    /// // For a complete overview see the IANA IPv4 Special-Purpose Address Registry.
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn is_global(&self) -> bool {
        !(self.octets()[0] == 0 // "This network"
            || self.is_private()
            || self.is_shared()
            || self.is_loopback()
            || self.is_link_local()
            // addresses reserved for future protocols (`192.0.0.0/24`)
            // .9 and .10 are documented as globally reachable so they're excluded
            || (
                self.octets()[0] == 192 && self.octets()[1] == 0 && self.octets()[2] == 0
                && self.octets()[3] != 9 && self.octets()[3] != 10
            )
            // 6a44-relay anycast address (`192.88.99.2/32`)
            || matches!(self.octets(), [192, 88, 99, 2])
            || self.is_documentation()
            || self.is_benchmarking()
            || self.is_reserved()
            || self.is_broadcast())
    }

    /// 如果地址属于下列标准定义的共享地址空间，就返回 [`true`]：
    /// [IETF RFC 6598]（范围是 `100.64.0.0/10`）。
    ///
    /// [IETF RFC 6598]: https://tools.ietf.org/html/rfc6598
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip)]
    /// use std::net::Ipv4Addr;
    ///
    /// assert_eq!(Ipv4Addr::new(100, 64, 0, 0).is_shared(), true);
    /// assert_eq!(Ipv4Addr::new(100, 127, 255, 255).is_shared(), true);
    /// assert_eq!(Ipv4Addr::new(100, 128, 0, 0).is_shared(), false);
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn is_shared(&self) -> bool {
        self.octets()[0] == 100 && (self.octets()[1] & 0b1100_0000 == 0b0100_0000)
    }

    /// 如果地址属于 `198.18.0.0/15`，就返回 [`true`]。
    /// 这段地址保留给网络设备做基准测试（以统一方式比较性能）。
    ///
    /// [IETF RFC 2544] 把这段地址写成从 `192.18.0.0` 到
    /// `198.19.255.255`，但[勘误 423][errata 423] 把它更正为 `198.18.0.0/15`。
    ///
    /// [IETF RFC 2544]: https://tools.ietf.org/html/rfc2544
    /// [errata 423]: https://www.rfc-editor.org/errata/eid423
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip)]
    /// use std::net::Ipv4Addr;
    ///
    /// assert_eq!(Ipv4Addr::new(198, 17, 255, 255).is_benchmarking(), false);
    /// assert_eq!(Ipv4Addr::new(198, 18, 0, 0).is_benchmarking(), true);
    /// assert_eq!(Ipv4Addr::new(198, 19, 255, 255).is_benchmarking(), true);
    /// assert_eq!(Ipv4Addr::new(198, 20, 0, 0).is_benchmarking(), false);
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn is_benchmarking(&self) -> bool {
        self.octets()[0] == 198 && (self.octets()[1] & 0xfe) == 18
    }

    /// 如果此地址由 IANA 保留以供将来使用，就返回 [`true`]。
    ///
    /// [IETF RFC 1112] 将 `240.0.0.0/4` 定义为保留地址段。
    /// 这段地址本来包含广播地址 `255.255.255.255`，
    /// 但这个实现明确把广播地址排除在外，因为它已经有用途，
    /// 并不是留着以后再用的。
    ///
    /// [IETF RFC 1112]: https://tools.ietf.org/html/rfc1112
    ///
    /// # <a id="warning"></a>警告
    ///
    /// IANA 分配新地址时，
    /// 这个方法也会更新。如果代码仍在使用旧版方法，
    /// 就可能把已经不再保留的地址
    /// 当成保留地址。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip)]
    /// use std::net::Ipv4Addr;
    ///
    /// assert_eq!(Ipv4Addr::new(240, 0, 0, 0).is_reserved(), true);
    /// assert_eq!(Ipv4Addr::new(255, 255, 255, 254).is_reserved(), true);
    ///
    /// assert_eq!(Ipv4Addr::new(239, 255, 255, 255).is_reserved(), false);
    /// // The broadcast address is not considered as reserved for future use by this implementation
    /// assert_eq!(Ipv4Addr::new(255, 255, 255, 255).is_reserved(), false);
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn is_reserved(&self) -> bool {
        self.octets()[0] & 240 == 240 && !self.is_broadcast()
    }

    /// 如果这是组播地址（`224.0.0.0/4`），就返回 [`true`]。
    ///
    /// 组播地址最高位的八位组取值在 `224` 到 `239` 之间，
    /// 定义见 [IETF RFC 5771]。
    ///
    /// [IETF RFC 5771]: https://tools.ietf.org/html/rfc5771
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// assert_eq!(Ipv4Addr::new(224, 254, 0, 0).is_multicast(), true);
    /// assert_eq!(Ipv4Addr::new(236, 168, 10, 65).is_multicast(), true);
    /// assert_eq!(Ipv4Addr::new(172, 16, 10, 65).is_multicast(), false);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(since = "1.7.0", feature = "ip_17")]
    #[must_use]
    #[inline]
    pub const fn is_multicast(&self) -> bool {
        self.octets()[0] >= 224 && self.octets()[0] <= 239
    }

    /// 如果这是广播地址（`255.255.255.255`），就返回 [`true`]。
    ///
    /// 按照 [IETF RFC 919] 的定义，广播地址的每个八位组都是 `255`。
    ///
    /// [IETF RFC 919]: https://tools.ietf.org/html/rfc919
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// assert_eq!(Ipv4Addr::new(255, 255, 255, 255).is_broadcast(), true);
    /// assert_eq!(Ipv4Addr::new(236, 168, 10, 65).is_broadcast(), false);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(since = "1.7.0", feature = "ip_17")]
    #[must_use]
    #[inline]
    pub const fn is_broadcast(&self) -> bool {
        u32::from_be_bytes(self.octets()) == u32::from_be_bytes(Self::BROADCAST.octets())
    }

    /// 如果这个地址在专供文档示例使用的范围内，就返回 [`true`]。
    ///
    /// [IETF RFC 5737] 定义的范围如下：
    ///
    /// - `192.0.2.0/24`（TEST-NET-1）
    /// - `198.51.100.0/24`（TEST-NET-2）
    /// - `203.0.113.0/24`（TEST-NET-3）
    ///
    /// [IETF RFC 5737]: https://tools.ietf.org/html/rfc5737
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// assert_eq!(Ipv4Addr::new(192, 0, 2, 255).is_documentation(), true);
    /// assert_eq!(Ipv4Addr::new(198, 51, 100, 65).is_documentation(), true);
    /// assert_eq!(Ipv4Addr::new(203, 0, 113, 6).is_documentation(), true);
    /// assert_eq!(Ipv4Addr::new(193, 34, 17, 19).is_documentation(), false);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(since = "1.7.0", feature = "ip_17")]
    #[must_use]
    #[inline]
    pub const fn is_documentation(&self) -> bool {
        matches!(self.octets(), [192, 0, 2, _] | [198, 51, 100, _] | [203, 0, 113, _])
    }

    /// 把这个地址转换成 [IPv4 兼容][IPv4-compatible]的 [`IPv6` 地址][`IPv6` address]。
    ///
    /// `a.b.c.d` 会变成 `::a.b.c.d`。
    ///
    /// 请注意，IPv4 兼容地址已被正式弃用。
    /// 如果不是为了和旧系统配合，必须用 IPv4 兼容地址，可以考虑改用 `to_ipv6_mapped`。
    ///
    /// [IPv4-compatible]: Ipv6Addr#ipv4-compatible-ipv6-addresses
    /// [`IPv6` address]: Ipv6Addr
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{Ipv4Addr, Ipv6Addr};
    ///
    /// assert_eq!(
    ///     Ipv4Addr::new(192, 0, 2, 255).to_ipv6_compatible(),
    ///     Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0xc000, 0x2ff)
    /// );
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub const fn to_ipv6_compatible(&self) -> Ipv6Addr {
        let [a, b, c, d] = self.octets();
        Ipv6Addr { octets: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, a, b, c, d] }
    }

    /// 把这个地址转换成 [IPv4 映射][IPv4-mapped]的 [`IPv6` 地址][`IPv6` address]。
    ///
    /// `a.b.c.d` 会变成 `::ffff:a.b.c.d`。
    ///
    /// [IPv4-mapped]: Ipv6Addr#ipv4-mapped-ipv6-addresses
    /// [`IPv6` address]: Ipv6Addr
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{Ipv4Addr, Ipv6Addr};
    ///
    /// assert_eq!(Ipv4Addr::new(192, 0, 2, 255).to_ipv6_mapped(),
    ///            Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc000, 0x2ff));
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub const fn to_ipv6_mapped(&self) -> Ipv6Addr {
        let [a, b, c, d] = self.octets();
        Ipv6Addr { octets: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF, a, b, c, d] }
    }
}

#[stable(feature = "ip_addr", since = "1.7.0")]
impl fmt::Display for IpAddr {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IpAddr::V4(ip) => ip.fmt(fmt),
            IpAddr::V6(ip) => ip.fmt(fmt),
        }
    }
}

#[stable(feature = "ip_addr", since = "1.7.0")]
impl fmt::Debug for IpAddr {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, fmt)
    }
}

#[stable(feature = "ip_from_ip", since = "1.16.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<Ipv4Addr> for IpAddr {
    /// 将这个地址复制到一个新的 `IpAddr::V4` 中。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr};
    ///
    /// let addr = Ipv4Addr::new(127, 0, 0, 1);
    ///
    /// assert_eq!(
    ///     IpAddr::V4(addr),
    ///     IpAddr::from(addr)
    /// )
    /// ```
    #[inline]
    fn from(ipv4: Ipv4Addr) -> IpAddr {
        IpAddr::V4(ipv4)
    }
}

#[stable(feature = "ip_from_ip", since = "1.16.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<Ipv6Addr> for IpAddr {
    /// 将这个地址复制到一个新的 `IpAddr::V6` 中。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv6Addr};
    ///
    /// let addr = Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff);
    ///
    /// assert_eq!(
    ///     IpAddr::V6(addr),
    ///     IpAddr::from(addr)
    /// );
    /// ```
    #[inline]
    fn from(ipv6: Ipv6Addr) -> IpAddr {
        IpAddr::V6(ipv6)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for Ipv4Addr {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        let octets = self.octets();

        // If there are no alignment requirements, write the IP address directly to `f`.
        // Otherwise, write it to a local buffer and then use `f.pad`.
        if fmt.precision().is_none() && fmt.width().is_none() {
            write!(fmt, "{}.{}.{}.{}", octets[0], octets[1], octets[2], octets[3])
        } else {
            const LONGEST_IPV4_ADDR: &str = "255.255.255.255";

            let mut buf = DisplayBuffer::buffer::<{ LONGEST_IPV4_ADDR.len() }>();
            let mut buf = DisplayBuffer::new(&mut buf);
            // Buffer is long enough for the longest possible IPv4 address, so this should never fail.
            write!(buf, "{}.{}.{}.{}", octets[0], octets[1], octets[2], octets[3]).unwrap();

            fmt.pad(buf.as_str())
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for Ipv4Addr {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, fmt)
    }
}

#[stable(feature = "ip_cmp", since = "1.16.0")]
impl PartialEq<Ipv4Addr> for IpAddr {
    #[inline]
    fn eq(&self, other: &Ipv4Addr) -> bool {
        match self {
            IpAddr::V4(v4) => v4 == other,
            IpAddr::V6(_) => false,
        }
    }
}

#[stable(feature = "ip_cmp", since = "1.16.0")]
impl PartialEq<IpAddr> for Ipv4Addr {
    #[inline]
    fn eq(&self, other: &IpAddr) -> bool {
        match other {
            IpAddr::V4(v4) => self == v4,
            IpAddr::V6(_) => false,
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl PartialOrd for Ipv4Addr {
    #[inline]
    fn partial_cmp(&self, other: &Ipv4Addr) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[stable(feature = "ip_cmp", since = "1.16.0")]
impl PartialOrd<Ipv4Addr> for IpAddr {
    #[inline]
    fn partial_cmp(&self, other: &Ipv4Addr) -> Option<Ordering> {
        match self {
            IpAddr::V4(v4) => v4.partial_cmp(other),
            IpAddr::V6(_) => Some(Ordering::Greater),
        }
    }
}

#[stable(feature = "ip_cmp", since = "1.16.0")]
impl PartialOrd<IpAddr> for Ipv4Addr {
    #[inline]
    fn partial_cmp(&self, other: &IpAddr) -> Option<Ordering> {
        match other {
            IpAddr::V4(v4) => self.partial_cmp(v4),
            IpAddr::V6(_) => Some(Ordering::Less),
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl Ord for Ipv4Addr {
    #[inline]
    fn cmp(&self, other: &Ipv4Addr) -> Ordering {
        self.octets.cmp(&other.octets)
    }
}

#[stable(feature = "ip_u32", since = "1.1.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<Ipv4Addr> for u32 {
    /// 用 [`Ipv4Addr::to_bits`] 将 IPv4 地址转成采用本机字节序（本机排列字节的顺序）的 `u32`。
    #[inline]
    fn from(ip: Ipv4Addr) -> u32 {
        ip.to_bits()
    }
}

#[stable(feature = "ip_u32", since = "1.1.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<u32> for Ipv4Addr {
    /// 用 [`Ipv4Addr::from_bits`] 将采用本机字节序的 `u32` 转成 IPv4 地址。
    #[inline]
    fn from(ip: u32) -> Ipv4Addr {
        Ipv4Addr::from_bits(ip)
    }
}

#[stable(feature = "from_slice_v4", since = "1.9.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<[u8; 4]> for Ipv4Addr {
    /// 用包含四个字节的数组创建一个 `Ipv4Addr`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv4Addr;
    ///
    /// let addr = Ipv4Addr::from([13u8, 12u8, 11u8, 10u8]);
    /// assert_eq!(Ipv4Addr::new(13, 12, 11, 10), addr);
    /// ```
    #[inline]
    fn from(octets: [u8; 4]) -> Ipv4Addr {
        Ipv4Addr { octets }
    }
}

#[stable(feature = "ip_from_slice", since = "1.17.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<[u8; 4]> for IpAddr {
    /// 用包含四个字节的数组创建一个 `IpAddr::V4`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv4Addr};
    ///
    /// let addr = IpAddr::from([13u8, 12u8, 11u8, 10u8]);
    /// assert_eq!(IpAddr::V4(Ipv4Addr::new(13, 12, 11, 10)), addr);
    /// ```
    #[inline]
    fn from(octets: [u8; 4]) -> IpAddr {
        IpAddr::V4(Ipv4Addr::from(octets))
    }
}

impl Ipv6Addr {
    /// 用八个 16 位整数创建一个新的 IPv6 地址。
    ///
    /// 结果表示 IP 地址 `a:b:c:d:e:f:g:h`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// let addr = Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff);
    /// ```
    #[rustc_const_stable(feature = "const_ip_32", since = "1.32.0")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub const fn new(a: u16, b: u16, c: u16, d: u16, e: u16, f: u16, g: u16, h: u16) -> Ipv6Addr {
        let addr16 = [
            a.to_be(),
            b.to_be(),
            c.to_be(),
            d.to_be(),
            e.to_be(),
            f.to_be(),
            g.to_be(),
            h.to_be(),
        ];
        Ipv6Addr {
            // All elements in `addr16` are big endian.
            // SAFETY: `[u16; 8]` is always safe to transmute to `[u8; 16]`.
            octets: unsafe { transmute::<_, [u8; 16]>(addr16) },
        }
    }

    /// IPv6 地址占用的二进制位数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// assert_eq!(Ipv6Addr::BITS, 128);
    /// ```
    #[stable(feature = "ip_bits", since = "1.80.0")]
    pub const BITS: u32 = 128;

    /// 把 IPv6 地址转换成 `u128` 整数，按本机字节序存放。
    ///
    /// IPv6 地址使用大端字节序（高位字节在前），但得到的 `u128` 使用目标平台的
    /// 本机字节序。也就是说，`u128` 表示的是整个 IPv6 地址的数值，
    /// 而不是把地址的大端位串原封不动地读成整数。因此，
    /// 用 `0xffffffffffffffffffffffffffff0000_u128` 作掩码（按位与，把选中的位清零）处理这个 `u128`，
    /// 总会把地址最后一段置为 0，不论目标平台用的是哪种字节序。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// let addr = Ipv6Addr::new(
    ///     0x1020, 0x3040, 0x5060, 0x7080,
    ///     0x90A0, 0xB0C0, 0xD0E0, 0xF00D,
    /// );
    /// assert_eq!(0x102030405060708090A0B0C0D0E0F00D_u128, addr.to_bits());
    /// ```
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// let addr = Ipv6Addr::new(
    ///     0x1020, 0x3040, 0x5060, 0x7080,
    ///     0x90A0, 0xB0C0, 0xD0E0, 0xF00D,
    /// );
    /// let addr_bits = addr.to_bits() & 0xffffffffffffffffffffffffffff0000_u128;
    /// assert_eq!(
    ///     Ipv6Addr::new(
    ///         0x1020, 0x3040, 0x5060, 0x7080,
    ///         0x90A0, 0xB0C0, 0xD0E0, 0x0000,
    ///     ),
    ///     Ipv6Addr::from_bits(addr_bits));
    ///
    /// ```
    #[rustc_const_stable(feature = "ip_bits", since = "1.80.0")]
    #[stable(feature = "ip_bits", since = "1.80.0")]
    #[must_use]
    #[inline]
    pub const fn to_bits(self) -> u128 {
        u128::from_be_bytes(self.octets)
    }

    /// 将使用本机字节序的 `u128` 转成 IPv6 地址。
    ///
    /// 关于字节序的解释，见 [`Ipv6Addr::to_bits`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// let addr = Ipv6Addr::from_bits(0x102030405060708090A0B0C0D0E0F00D_u128);
    /// assert_eq!(
    ///     Ipv6Addr::new(
    ///         0x1020, 0x3040, 0x5060, 0x7080,
    ///         0x90A0, 0xB0C0, 0xD0E0, 0xF00D,
    ///     ),
    ///     addr);
    /// ```
    #[rustc_const_stable(feature = "ip_bits", since = "1.80.0")]
    #[stable(feature = "ip_bits", since = "1.80.0")]
    #[must_use]
    #[inline]
    pub const fn from_bits(bits: u128) -> Ipv6Addr {
        Ipv6Addr { octets: bits.to_be_bytes() }
    }

    /// 指向本机的 IPv6 地址：`::1`。
    ///
    /// 这对应其他编程语言里的常量 `IN6ADDR_LOOPBACK_INIT` 或 `in6addr_loopback`，
    /// 具体用哪个名称取决于语言。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// let addr = Ipv6Addr::LOCALHOST;
    /// assert_eq!(addr, Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1));
    /// ```
    #[doc(alias = "IN6ADDR_LOOPBACK_INIT")]
    #[doc(alias = "in6addr_loopback")]
    #[stable(feature = "ip_constructors", since = "1.30.0")]
    pub const LOCALHOST: Self = Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1);

    /// 表示未指定地址的 IPv6 地址：`::`。
    ///
    /// 这对应其他语言里的常量 `IN6ADDR_ANY_INIT` 或 `in6addr_any`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// let addr = Ipv6Addr::UNSPECIFIED;
    /// assert_eq!(addr, Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 0));
    /// ```
    #[doc(alias = "IN6ADDR_ANY_INIT")]
    #[doc(alias = "in6addr_any")]
    #[stable(feature = "ip_constructors", since = "1.30.0")]
    pub const UNSPECIFIED: Self = Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 0);

    /// 返回组成这个地址的八个 16 位整数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff).segments(),
    ///            [0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff]);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub const fn segments(&self) -> [u16; 8] {
        // All elements in `self.octets` must be big endian.
        // SAFETY: `[u8; 16]` is always safe to transmute to `[u16; 8]`.
        let [a, b, c, d, e, f, g, h] = unsafe { transmute::<_, [u16; 8]>(self.octets) };
        // We want native endian u16
        [
            u16::from_be(a),
            u16::from_be(b),
            u16::from_be(c),
            u16::from_be(d),
            u16::from_be(e),
            u16::from_be(f),
            u16::from_be(g),
            u16::from_be(h),
        ]
    }

    /// 用包含八个 16 位整数的数组创建一个 `Ipv6Addr`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// let addr = Ipv6Addr::from_segments([
    ///     0x20du16, 0x20cu16, 0x20bu16, 0x20au16,
    ///     0x209u16, 0x208u16, 0x207u16, 0x206u16,
    /// ]);
    /// assert_eq!(
    ///     Ipv6Addr::new(
    ///         0x20d, 0x20c, 0x20b, 0x20a,
    ///         0x209, 0x208, 0x207, 0x206,
    ///     ),
    ///     addr
    /// );
    /// ```
    #[stable(feature = "ip_from", since = "1.91.0")]
    #[rustc_const_stable(feature = "ip_from", since = "1.91.0")]
    #[must_use]
    #[inline]
    pub const fn from_segments(segments: [u16; 8]) -> Ipv6Addr {
        let [a, b, c, d, e, f, g, h] = segments;
        Ipv6Addr::new(a, b, c, d, e, f, g, h)
    }

    /// 如果这是特殊的未指定地址 `::`，就返回 [`true`]。
    ///
    /// 定义见 [IETF RFC 4291 section 2.5.2]。
    ///
    /// [IETF RFC 4291 section 2.5.2]: https://tools.ietf.org/html/rfc4291#section-2.5.2
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff).is_unspecified(), false);
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 0).is_unspecified(), true);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(since = "1.7.0", feature = "ip_17")]
    #[must_use]
    #[inline]
    pub const fn is_unspecified(&self) -> bool {
        u128::from_be_bytes(self.octets()) == u128::from_be_bytes(Ipv6Addr::UNSPECIFIED.octets())
    }

    /// 如果这是[回环地址][loopback address]（`::1`），就返回 [`true`]。
    /// 地址的定义见 [IETF RFC 4291 section 2.5.3]。
    ///
    /// 和 IPv4 不同，IPv6 只有一个回环地址。
    ///
    /// [loopback address]: Ipv6Addr::LOCALHOST
    /// [IETF RFC 4291 section 2.5.3]: https://tools.ietf.org/html/rfc4291#section-2.5.3
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff).is_loopback(), false);
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 0x1).is_loopback(), true);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(since = "1.7.0", feature = "ip_17")]
    #[must_use]
    #[inline]
    pub const fn is_loopback(&self) -> bool {
        u128::from_be_bytes(self.octets()) == u128::from_be_bytes(Ipv6Addr::LOCALHOST.octets())
    }

    /// 如果这个地址按下面的登记表判断，看起来可以从全球网络访问，就返回 [`true`]。
    /// 判断依据是 [IANA IPv6 特殊用途地址登记表][IANA IPv6 Special-Purpose Address Registry]。
    ///
    /// 一个地址在实际中能不能访问，取决于你的
    /// 网络配置。大多数 IPv6 地址在全球都可访问，
    /// 除非它们被明确划定为*不能*在全球访问。
    ///
    /// 以下是一些常见的全球不可访问地址。列表并不完整：
    /// - [未指定地址][unspecified address]（[`is_unspecified`](Ipv6Addr::is_unspecified)）
    /// - [回环地址][loopback address]（[`is_loopback`](Ipv6Addr::is_loopback)）
    /// - IPv4 映射地址
    /// - 保留给基准测试的地址（[`is_benchmarking`](Ipv6Addr::is_benchmarking)）
    /// - 保留给文档示例的地址（[`is_documentation`](Ipv6Addr::is_documentation)）
    /// - 唯一本地地址（仅供内部通信的地址；[`is_unique_local`](Ipv6Addr::is_unique_local)）
    /// - 链路本地作用域的单播地址（只在一条链路内向一个接收者发送数据；[`is_unicast_link_local`](Ipv6Addr::is_unicast_link_local)）
    ///
    /// 想完整了解哪些地址可以在全球访问，请查看 [IANA IPv6 特殊用途地址登记表][IANA IPv6 Special-Purpose Address Registry]。
    ///
    /// 注意，地址的作用域是全局，并不等于全球都可访问。
    /// 这两件事没有直接关系。有的地址虽然是全局作用域，
    /// 却不能在全球访问，例如唯一本地地址。
    /// 有的地址在全球都可访问，却不是全局作用域，
    /// 例如作用域不是全局的组播地址。
    ///
    /// [IANA IPv6 Special-Purpose Address Registry]: https://www.iana.org/assignments/iana-ipv6-special-registry/iana-ipv6-special-registry.xhtml
    /// [unspecified address]: Ipv6Addr::UNSPECIFIED
    /// [loopback address]: Ipv6Addr::LOCALHOST
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip)]
    ///
    /// use std::net::Ipv6Addr;
    ///
    /// // Most IPv6 addresses are globally reachable:
    /// assert_eq!(Ipv6Addr::new(0x26, 0, 0x1c9, 0, 0, 0xafc8, 0x10, 0x1).is_global(), true);
    ///
    /// // However some addresses have been assigned a special meaning
    /// // that makes them not globally reachable. Some examples are:
    ///
    /// // The unspecified address (`::`)
    /// assert_eq!(Ipv6Addr::UNSPECIFIED.is_global(), false);
    ///
    /// // The loopback address (`::1`)
    /// assert_eq!(Ipv6Addr::LOCALHOST.is_global(), false);
    ///
    /// // IPv4-mapped addresses (`::ffff:0:0/96`)
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff).is_global(), false);
    ///
    /// // Addresses reserved for benchmarking (`2001:2::/48`)
    /// assert_eq!(Ipv6Addr::new(0x2001, 2, 0, 0, 0, 0, 0, 1).is_global(), false);
    ///
    /// // Addresses reserved for documentation (`2001:db8::/32` and `3fff::/20`)
    /// assert_eq!(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1).is_global(), false);
    /// assert_eq!(Ipv6Addr::new(0x3fff, 0, 0, 0, 0, 0, 0, 0).is_global(), false);
    ///
    /// // Unique local addresses (`fc00::/7`)
    /// assert_eq!(Ipv6Addr::new(0xfc02, 0, 0, 0, 0, 0, 0, 1).is_global(), false);
    ///
    /// // Unicast addresses with link-local scope (`fe80::/10`)
    /// assert_eq!(Ipv6Addr::new(0xfe81, 0, 0, 0, 0, 0, 0, 1).is_global(), false);
    ///
    /// // For a complete overview see the IANA IPv6 Special-Purpose Address Registry.
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn is_global(&self) -> bool {
        !(self.is_unspecified()
            || self.is_loopback()
            // IPv4-mapped Address (`::ffff:0:0/96`)
            || matches!(self.segments(), [0, 0, 0, 0, 0, 0xffff, _, _])
            // IPv4-IPv6 Translat. (`64:ff9b:1::/48`)
            || matches!(self.segments(), [0x64, 0xff9b, 1, _, _, _, _, _])
            // Discard-Only Address Block (`100::/64`)
            || matches!(self.segments(), [0x100, 0, 0, 0, _, _, _, _])
            // Dummy IPv6 Prefix (`100:0:0:1::/64`)
            || matches!(self.segments(), [0x100, 0, 0, 1, _, _, _, _])
            // IETF Protocol Assignments (`2001::/23`)
            || (matches!(self.segments(), [0x2001, b, _, _, _, _, _, _] if b < 0x200)
                && !(
                    // Port Control Protocol Anycast (`2001:1::1`)
                    u128::from_be_bytes(self.octets()) == 0x2001_0001_0000_0000_0000_0000_0000_0001
                    // Traversal Using Relays around NAT Anycast (`2001:1::2`)
                    || u128::from_be_bytes(self.octets()) == 0x2001_0001_0000_0000_0000_0000_0000_0002
                    // DNS-SD Service Registration Protocol Anycast (`2001:1::3`)
                    || u128::from_be_bytes(self.octets()) == 0x2001_0001_0000_0000_0000_0000_0000_0003
                    // AMT (`2001:3::/32`)
                    || matches!(self.segments(), [0x2001, 3, _, _, _, _, _, _])
                    // AS112-v6 (`2001:4:112::/48`)
                    || matches!(self.segments(), [0x2001, 4, 0x112, _, _, _, _, _])
                    // ORCHIDv2 (`2001:20::/28`)
                    // Drone Remote ID Protocol Entity Tags (DETs) Prefix (`2001:30::/28`)
                    || matches!(self.segments(), [0x2001, b, _, _, _, _, _, _] if b >= 0x20 && b <= 0x3F)
                ))
            // 6to4 (`2002::/16`) – it's not explicitly documented as globally reachable,
            // IANA says N/A.
            || matches!(self.segments(), [0x2002, _, _, _, _, _, _, _])
            || self.is_documentation()
            // Segment Routing (SRv6) SIDs (`5f00::/16`)
            || matches!(self.segments(), [0x5f00, ..])
            || self.is_unique_local()
            || self.is_unicast_link_local())
    }

    /// 如果这是唯一本地地址（仅供内部通信的地址，范围为 `fc00::/7`），就返回 [`true`]。
    ///
    /// 定义见 [IETF RFC 4193 section 3.1]。
    ///
    /// [IETF RFC 4193 section 3.1]: https://tools.ietf.org/html/rfc4193#section-3.1
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff).is_unique_local(), false);
    /// assert_eq!(Ipv6Addr::new(0xfc02, 0, 0, 0, 0, 0, 0, 0).is_unique_local(), true);
    /// ```
    #[must_use]
    #[inline]
    #[stable(feature = "ipv6_is_unique_local", since = "1.84.0")]
    #[rustc_const_stable(feature = "ipv6_is_unique_local", since = "1.84.0")]
    pub const fn is_unique_local(&self) -> bool {
        (self.segments()[0] & 0xfe00) == 0xfc00
    }

    /// 如果这是单播地址（向一个接收者发送数据的地址），就返回 [`true`]。定义见 [IETF RFC 4291 section 2.4]。
    /// 凡是不属于[组播地址][multicast address]（`ff00::/8`）的地址，都是单播地址。
    ///
    /// [IETF RFC 4291 section 2.4]: https://tools.ietf.org/html/rfc4291#section-2.4
    /// [multicast address]: Ipv6Addr::is_multicast
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip)]
    ///
    /// use std::net::Ipv6Addr;
    ///
    /// // The unspecified and loopback addresses are unicast.
    /// assert_eq!(Ipv6Addr::UNSPECIFIED.is_unicast(), true);
    /// assert_eq!(Ipv6Addr::LOCALHOST.is_unicast(), true);
    ///
    /// // Any address that is not a multicast address (`ff00::/8`) is unicast.
    /// assert_eq!(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0).is_unicast(), true);
    /// assert_eq!(Ipv6Addr::new(0xff00, 0, 0, 0, 0, 0, 0, 0).is_unicast(), false);
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn is_unicast(&self) -> bool {
        !self.is_multicast()
    }

    /// 如果这是链路本地作用域的单播地址（只能在同一条链路内使用），就返回 `true`。
    /// 定义见 [RFC 4291]。
    ///
    /// 按 [RFC 4291 section 2.4] 的规定，如果单播地址的前缀（地址开头的共同部分）是 `fe80::/10`，它就属于链路本地作用域。
    /// 注意，这个范围比 [RFC 4291 section 2.5.6] 定义的地址范围更大。
    /// 该小节规定了“IPv6 链路本地单播地址”的格式，要求更严格，如下：
    ///
    /// ```text
    /// | 10 bits  |         54 bits         |          64 bits           |
    /// +----------+-------------------------+----------------------------+
    /// |1111111010|           0             |       interface ID         |
    /// +----------+-------------------------+----------------------------+
    /// ```
    /// 因此，虽然目前程序能遇到的链路本地作用域地址都在 `fe80::/64` 内，
    /// 但新标准发布后可能会有变化。`fe80::/10` 内可能会分配更多地址，
    /// 那些地址也属于链路本地作用域。
    ///
    /// 还要注意：[RFC 4291 section 2.5.3] 说[回环地址][loopback address]（`::1`）“按链路本地作用域对待”，
    /// 但这不表示它真的属于链路本地作用域。这个方法对回环地址返回 `false`。
    ///
    /// [RFC 4291]: https://tools.ietf.org/html/rfc4291
    /// [RFC 4291 section 2.4]: https://tools.ietf.org/html/rfc4291#section-2.4
    /// [RFC 4291 section 2.5.3]: https://tools.ietf.org/html/rfc4291#section-2.5.3
    /// [RFC 4291 section 2.5.6]: https://tools.ietf.org/html/rfc4291#section-2.5.6
    /// [loopback address]: Ipv6Addr::LOCALHOST
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// // The loopback address (`::1`) does not actually have link-local scope.
    /// assert_eq!(Ipv6Addr::LOCALHOST.is_unicast_link_local(), false);
    ///
    /// // Only addresses in `fe80::/10` have link-local scope.
    /// assert_eq!(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0).is_unicast_link_local(), false);
    /// assert_eq!(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 0).is_unicast_link_local(), true);
    ///
    /// // Addresses outside the stricter `fe80::/64` also have link-local scope.
    /// assert_eq!(Ipv6Addr::new(0xfe80, 0, 0, 1, 0, 0, 0, 0).is_unicast_link_local(), true);
    /// assert_eq!(Ipv6Addr::new(0xfe81, 0, 0, 0, 0, 0, 0, 0).is_unicast_link_local(), true);
    /// ```
    #[must_use]
    #[inline]
    #[stable(feature = "ipv6_is_unique_local", since = "1.84.0")]
    #[rustc_const_stable(feature = "ipv6_is_unique_local", since = "1.84.0")]
    pub const fn is_unicast_link_local(&self) -> bool {
        (self.segments()[0] & 0xffc0) == 0xfe80
    }

    /// 如果地址在下列范围内，就返回 [`true`]。这些地址保留给文档示例使用：
    /// `2001:db8::/32` 和 `3fff::/20`。
    ///
    /// 定义见 [IETF RFC 3849 section 2] 和 [IETF RFC 9637 section 6]。
    ///
    /// [IETF RFC 3849 section 2]: https://tools.ietf.org/html/rfc3849#section-2
    /// [IETF RFC 9637 section 6]: https://tools.ietf.org/html/rfc9637#section-6
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip)]
    ///
    /// use std::net::Ipv6Addr;
    ///
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff).is_documentation(), false);
    /// assert_eq!(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0).is_documentation(), true);
    /// assert_eq!(Ipv6Addr::new(0x3fff, 0, 0, 0, 0, 0, 0, 0).is_documentation(), true);
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn is_documentation(&self) -> bool {
        matches!(self.segments(), [0x2001, 0xdb8, ..] | [0x3fff, 0..=0x0fff, ..])
    }

    /// 如果地址保留给基准测试（用统一方法测量性能），也就是在 `2001:2::/48` 内，就返回 [`true`]。
    ///
    /// 定义见 [IETF RFC 5180 section 8]。该小节误把范围写成了 `2001:0200::/48`。
    /// [IETF RFC 勘误 1752][IETF RFC Errata 1752] 将它更正为 `2001:0002::/48`。
    ///
    /// [IETF RFC 5180 section 8]: https://tools.ietf.org/html/rfc5180#section-8
    /// [IETF RFC Errata 1752]: https://www.rfc-editor.org/errata/eid1752
    ///
    /// ```
    /// #![feature(ip)]
    ///
    /// use std::net::Ipv6Addr;
    ///
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc613, 0x0).is_benchmarking(), false);
    /// assert_eq!(Ipv6Addr::new(0x2001, 0x2, 0, 0, 0, 0, 0, 0).is_benchmarking(), true);
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn is_benchmarking(&self) -> bool {
        (self.segments()[0] == 0x2001) && (self.segments()[1] == 0x2) && (self.segments()[2] == 0)
    }

    /// 如果这是可以在全球网络中路由（转发数据）的单播地址，就返回 [`true`]。
    ///
    /// 以下地址会返回 false：
    ///
    /// - 组播地址
    /// - 回环地址
    /// - 链路本地地址
    /// - 唯一本地地址
    /// - 未指定地址
    /// - 保留给文档示例的地址范围
    /// - 保留给基准测试的地址范围
    ///
    /// 注意，和 [`is_global`](Ipv6Addr::is_global) 不同，这个方法不会排除其他
    /// 特殊用途的地址，例如 IPv4 映射地址。
    ///
    /// 按 [RFC 4291 section 2.5.7] 的规定，这个方法对站点本地地址返回 [`true`]：
    ///
    /// > [RFC3513] 为 \[站点本地单播\] 前缀定义的特殊行为，新实现不得
    /// > 再支持（也就是说，新实现必须把这个前缀
    /// > 当作全局单播地址处理）。
    ///
    /// [RFC 4291 section 2.5.7]: https://tools.ietf.org/html/rfc4291#section-2.5.7
    /// [RFC3513]: https://tools.ietf.org/html/rfc3513
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip)]
    ///
    /// use std::net::Ipv6Addr;
    ///
    /// assert_eq!(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0).is_unicast_global(), false);
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff).is_unicast_global(), true);
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn is_unicast_global(&self) -> bool {
        self.is_unicast()
            && !self.is_loopback()
            && !self.is_unicast_link_local()
            && !self.is_unique_local()
            && !self.is_unspecified()
            && !self.is_documentation()
            && !self.is_benchmarking()
    }

    /// 如果是组播地址，就返回它的组播作用域（数据可以传到的范围）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip)]
    ///
    /// use std::net::{Ipv6Addr, Ipv6MulticastScope};
    ///
    /// assert_eq!(
    ///     Ipv6Addr::new(0xff0e, 0, 0, 0, 0, 0, 0, 0).multicast_scope(),
    ///     Some(Ipv6MulticastScope::Global)
    /// );
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff).multicast_scope(), None);
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn multicast_scope(&self) -> Option<Ipv6MulticastScope> {
        if self.is_multicast() {
            match self.segments()[0] & 0x000f {
                0x0 => Some(Ipv6MulticastScope::Reserved0),
                0x1 => Some(Ipv6MulticastScope::InterfaceLocal),
                0x2 => Some(Ipv6MulticastScope::LinkLocal),
                0x3 => Some(Ipv6MulticastScope::RealmLocal),
                0x4 => Some(Ipv6MulticastScope::AdminLocal),
                0x5 => Some(Ipv6MulticastScope::SiteLocal),
                0x6 => Some(Ipv6MulticastScope::Unassigned6),
                0x7 => Some(Ipv6MulticastScope::Unassigned7),
                0x8 => Some(Ipv6MulticastScope::OrganizationLocal),
                0x9 => Some(Ipv6MulticastScope::Unassigned9),
                0xA => Some(Ipv6MulticastScope::UnassignedA),
                0xB => Some(Ipv6MulticastScope::UnassignedB),
                0xC => Some(Ipv6MulticastScope::UnassignedC),
                0xD => Some(Ipv6MulticastScope::UnassignedD),
                0xE => Some(Ipv6MulticastScope::Global),
                0xF => Some(Ipv6MulticastScope::ReservedF),
                _ => unreachable!(),
            }
        } else {
            None
        }
    }

    /// 如果这是组播地址（`ff00::/8`），就返回 [`true`]。
    ///
    /// 定义见 [IETF RFC 4291 section 2.7]。
    ///
    /// [IETF RFC 4291 section 2.7]: https://tools.ietf.org/html/rfc4291#section-2.7
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// assert_eq!(Ipv6Addr::new(0xff00, 0, 0, 0, 0, 0, 0, 0).is_multicast(), true);
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff).is_multicast(), false);
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(since = "1.7.0", feature = "ip_17")]
    #[must_use]
    #[inline]
    pub const fn is_multicast(&self) -> bool {
        (self.segments()[0] & 0xff00) == 0xff00
    }

    /// 如果这是 IPv4 映射地址（`::ffff:0:0/96`），就返回 [`true`]。
    ///
    /// 要把 IPv4 映射地址转回对应的 IPv4 地址，可以用
    /// [`to_ipv4_mapped`](Ipv6Addr::to_ipv4_mapped)。
    ///
    /// # <a id="examples"></a>示例
    /// ```
    /// #![feature(ip)]
    ///
    /// use std::net::{Ipv4Addr, Ipv6Addr};
    ///
    /// let ipv4_mapped = Ipv4Addr::new(192, 0, 2, 255).to_ipv6_mapped();
    /// assert_eq!(ipv4_mapped.is_ipv4_mapped(), true);
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc000, 0x2ff).is_ipv4_mapped(), true);
    ///
    /// assert_eq!(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 0).is_ipv4_mapped(), false);
    /// ```
    #[unstable(feature = "ip", issue = "27709")]
    #[must_use]
    #[inline]
    pub const fn is_ipv4_mapped(&self) -> bool {
        matches!(self.segments(), [0, 0, 0, 0, 0, 0xffff, _, _])
    }

    /// 如果这是 [IPv4 映射][IPv4-mapped]地址，就把它转成 [`IPv4` 地址][`IPv4` address]。
    /// 定义见 [IETF RFC 4291 section 2.5.5.2]。不是这种地址就返回 [`None`]。
    ///
    /// `::ffff:a.b.c.d` 会变成 `a.b.c.d`。
    /// 所有*不*以 `::ffff` 开头的地址都会得到 `None`。
    ///
    /// [`IPv4` address]: Ipv4Addr
    /// [IPv4-mapped]: Ipv6Addr#ipv4-mapped-ipv6-addresses
    /// [IETF RFC 4291 section 2.5.5.2]: https://tools.ietf.org/html/rfc4291#section-2.5.5.2
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{Ipv4Addr, Ipv6Addr};
    ///
    /// assert_eq!(Ipv6Addr::new(0xff00, 0, 0, 0, 0, 0, 0, 0).to_ipv4_mapped(), None);
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff).to_ipv4_mapped(),
    ///            Some(Ipv4Addr::new(192, 10, 2, 255)));
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1).to_ipv4_mapped(), None);
    /// ```
    #[inline]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "ipv6_to_ipv4_mapped", since = "1.63.0")]
    #[rustc_const_stable(feature = "const_ipv6_to_ipv4_mapped", since = "1.75.0")]
    pub const fn to_ipv4_mapped(&self) -> Option<Ipv4Addr> {
        match self.octets() {
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, a, b, c, d] => {
                Some(Ipv4Addr::new(a, b, c, d))
            }
            _ => None,
        }
    }

    /// 把这个地址转成 [`IPv4` 地址][`IPv4` address]的条件是，它属于以下两种之一：
    /// [IETF RFC 4291 section 2.5.5.1] 定义的 [IPv4 兼容][IPv4-compatible]地址，
    /// 或 [IETF RFC 4291 section 2.5.5.2] 定义的 [IPv4 映射][IPv4-mapped]地址。
    /// 否则返回 [`None`]。
    ///
    /// 注意，IPv6 回环地址 `::1` 也会得到一个 [`IPv4` 地址][`IPv4` address]。要避免这一点，
    /// 请用 [`Ipv6Addr::to_ipv4_mapped`]。
    ///
    /// `::a.b.c.d` 和 `::ffff:a.b.c.d` 都会变成 `a.b.c.d`。`::1` 会变成 `0.0.0.1`。
    /// 开头既*不是*全零，也不是 `::ffff` 的地址，都会得到 `None`。
    ///
    /// [`IPv4` address]: Ipv4Addr
    /// [IPv4-compatible]: Ipv6Addr#ipv4-compatible-ipv6-addresses
    /// [IPv4-mapped]: Ipv6Addr#ipv4-mapped-ipv6-addresses
    /// [IETF RFC 4291 section 2.5.5.1]: https://tools.ietf.org/html/rfc4291#section-2.5.5.1
    /// [IETF RFC 4291 section 2.5.5.2]: https://tools.ietf.org/html/rfc4291#section-2.5.5.2
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{Ipv4Addr, Ipv6Addr};
    ///
    /// assert_eq!(Ipv6Addr::new(0xff00, 0, 0, 0, 0, 0, 0, 0).to_ipv4(), None);
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0xc00a, 0x2ff).to_ipv4(),
    ///            Some(Ipv4Addr::new(192, 10, 2, 255)));
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1).to_ipv4(),
    ///            Some(Ipv4Addr::new(0, 0, 0, 1)));
    /// ```
    #[rustc_const_stable(feature = "const_ip_50", since = "1.50.0")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub const fn to_ipv4(&self) -> Option<Ipv4Addr> {
        if let [0, 0, 0, 0, 0, 0 | 0xffff, ab, cd] = self.segments() {
            let [a, b] = ab.to_be_bytes();
            let [c, d] = cd.to_be_bytes();
            Some(Ipv4Addr::new(a, b, c, d))
        } else {
            None
        }
    }

    /// 如果这是 IPv4 映射地址，就把它转成 `IpAddr::V4`；
    /// 否则把 self 放进 `IpAddr::V6` 再返回。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0x7f00, 0x1).is_loopback(), false);
    /// assert_eq!(Ipv6Addr::new(0, 0, 0, 0, 0, 0xffff, 0x7f00, 0x1).to_canonical().is_loopback(), true);
    /// ```
    #[inline]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "ip_to_canonical", since = "1.75.0")]
    #[rustc_const_stable(feature = "ip_to_canonical", since = "1.75.0")]
    pub const fn to_canonical(&self) -> IpAddr {
        if let Some(mapped) = self.to_ipv4_mapped() {
            return IpAddr::V4(mapped);
        }
        IpAddr::V6(*self)
    }

    /// 返回组成这个 IPv6 地址的 16 个 8 位整数。
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// assert_eq!(Ipv6Addr::new(0xff00, 0, 0, 0, 0, 0, 0, 0).octets(),
    ///            [0xff, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    /// ```
    #[rustc_const_stable(feature = "const_ip_32", since = "1.32.0")]
    #[stable(feature = "ipv6_to_octets", since = "1.12.0")]
    #[must_use]
    #[inline]
    pub const fn octets(&self) -> [u8; 16] {
        self.octets
    }

    /// 用包含 16 个字节的数组创建一个 `Ipv6Addr`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// let addr = Ipv6Addr::from_octets([
    ///     0x19u8, 0x18u8, 0x17u8, 0x16u8, 0x15u8, 0x14u8, 0x13u8, 0x12u8,
    ///     0x11u8, 0x10u8, 0x0fu8, 0x0eu8, 0x0du8, 0x0cu8, 0x0bu8, 0x0au8,
    /// ]);
    /// assert_eq!(
    ///     Ipv6Addr::new(
    ///         0x1918, 0x1716, 0x1514, 0x1312,
    ///         0x1110, 0x0f0e, 0x0d0c, 0x0b0a,
    ///     ),
    ///     addr
    /// );
    /// ```
    #[stable(feature = "ip_from", since = "1.91.0")]
    #[rustc_const_stable(feature = "ip_from", since = "1.91.0")]
    #[must_use]
    #[inline]
    pub const fn from_octets(octets: [u8; 16]) -> Ipv6Addr {
        Ipv6Addr { octets }
    }

    /// 返回组成这个 IPv6 地址的 16 个 8 位整数。
    /// 结果是切片（可访问连续一段元素的视图）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ip_as_octets)]
    ///
    /// use std::net::Ipv6Addr;
    ///
    /// assert_eq!(Ipv6Addr::new(0xff00, 0, 0, 0, 0, 0, 0, 0).as_octets(),
    ///            &[255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    /// ```
    #[unstable(feature = "ip_as_octets", issue = "137259")]
    #[must_use]
    #[inline]
    pub const fn as_octets(&self) -> &[u8; 16] {
        &self.octets
    }
}

/// 写出 Ipv6Addr。使用的规范格式见
/// [RFC 5952 第 4 节](https://tools.ietf.org/html/rfc5952#section-4). IPv4 映射地址
/// 则采用 [第 5 节](https://tools.ietf.org/html/rfc5952#section-5).
#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for Ipv6Addr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // If there are no alignment requirements, write the IP address directly to `f`.
        // Otherwise, write it to a local buffer and then use `f.pad`.
        if f.precision().is_none() && f.width().is_none() {
            let segments = self.segments();

            if let Some(ipv4) = self.to_ipv4_mapped() {
                write!(f, "::ffff:{}", ipv4)
            } else {
                #[derive(Copy, Clone, Default)]
                struct Span {
                    start: usize,
                    len: usize,
                }

                // Find the inner 0 span
                let zeroes = {
                    let mut longest = Span::default();
                    let mut current = Span::default();

                    for (i, &segment) in segments.iter().enumerate() {
                        if segment == 0 {
                            if current.len == 0 {
                                current.start = i;
                            }

                            current.len += 1;

                            if current.len > longest.len {
                                longest = current;
                            }
                        } else {
                            current = Span::default();
                        }
                    }

                    longest
                };

                /// 写出地址中用冒号隔开的一段。
                #[inline]
                fn fmt_subslice(f: &mut fmt::Formatter<'_>, chunk: &[u16]) -> fmt::Result {
                    if let Some((first, tail)) = chunk.split_first() {
                        write!(f, "{:x}", first)?;
                        for segment in tail {
                            f.write_char(':')?;
                            write!(f, "{:x}", segment)?;
                        }
                    }
                    Ok(())
                }

                if zeroes.len > 1 {
                    fmt_subslice(f, &segments[..zeroes.start])?;
                    f.write_str("::")?;
                    fmt_subslice(f, &segments[zeroes.start + zeroes.len..])
                } else {
                    fmt_subslice(f, &segments)
                }
            }
        } else {
            const LONGEST_IPV6_ADDR: &str = "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff";

            let mut buf = DisplayBuffer::buffer::<{ LONGEST_IPV6_ADDR.len() }>();
            let mut buf = DisplayBuffer::new(&mut buf);
            // Buffer is long enough for the longest possible IPv6 address, so this should never fail.
            write!(buf, "{}", self).unwrap();

            f.pad(buf.as_str())
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for Ipv6Addr {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, fmt)
    }
}

#[stable(feature = "ip_cmp", since = "1.16.0")]
impl PartialEq<IpAddr> for Ipv6Addr {
    #[inline]
    fn eq(&self, other: &IpAddr) -> bool {
        match other {
            IpAddr::V4(_) => false,
            IpAddr::V6(v6) => self == v6,
        }
    }
}

#[stable(feature = "ip_cmp", since = "1.16.0")]
impl PartialEq<Ipv6Addr> for IpAddr {
    #[inline]
    fn eq(&self, other: &Ipv6Addr) -> bool {
        match self {
            IpAddr::V4(_) => false,
            IpAddr::V6(v6) => v6 == other,
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl PartialOrd for Ipv6Addr {
    #[inline]
    fn partial_cmp(&self, other: &Ipv6Addr) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[stable(feature = "ip_cmp", since = "1.16.0")]
impl PartialOrd<Ipv6Addr> for IpAddr {
    #[inline]
    fn partial_cmp(&self, other: &Ipv6Addr) -> Option<Ordering> {
        match self {
            IpAddr::V4(_) => Some(Ordering::Less),
            IpAddr::V6(v6) => v6.partial_cmp(other),
        }
    }
}

#[stable(feature = "ip_cmp", since = "1.16.0")]
impl PartialOrd<IpAddr> for Ipv6Addr {
    #[inline]
    fn partial_cmp(&self, other: &IpAddr) -> Option<Ordering> {
        match other {
            IpAddr::V4(_) => Some(Ordering::Greater),
            IpAddr::V6(v6) => self.partial_cmp(v6),
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl Ord for Ipv6Addr {
    #[inline]
    fn cmp(&self, other: &Ipv6Addr) -> Ordering {
        self.segments().cmp(&other.segments())
    }
}

#[stable(feature = "i128", since = "1.26.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<Ipv6Addr> for u128 {
    /// 用 [`Ipv6Addr::to_bits`] 将 IPv6 地址转成采用本机字节序（本机排列字节的顺序）的 `u128`。
    #[inline]
    fn from(ip: Ipv6Addr) -> u128 {
        ip.to_bits()
    }
}
#[stable(feature = "i128", since = "1.26.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<u128> for Ipv6Addr {
    /// 用 [`Ipv6Addr::from_bits`] 将采用本机字节序的 `u128` 转成 IPv6 地址。
    #[inline]
    fn from(ip: u128) -> Ipv6Addr {
        Ipv6Addr::from_bits(ip)
    }
}

#[stable(feature = "ipv6_from_octets", since = "1.9.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<[u8; 16]> for Ipv6Addr {
    /// 用包含 16 个字节的数组创建一个 `Ipv6Addr`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// let addr = Ipv6Addr::from([
    ///     0x19u8, 0x18u8, 0x17u8, 0x16u8, 0x15u8, 0x14u8, 0x13u8, 0x12u8,
    ///     0x11u8, 0x10u8, 0x0fu8, 0x0eu8, 0x0du8, 0x0cu8, 0x0bu8, 0x0au8,
    /// ]);
    /// assert_eq!(
    ///     Ipv6Addr::new(
    ///         0x1918, 0x1716, 0x1514, 0x1312,
    ///         0x1110, 0x0f0e, 0x0d0c, 0x0b0a,
    ///     ),
    ///     addr
    /// );
    /// ```
    #[inline]
    fn from(octets: [u8; 16]) -> Ipv6Addr {
        Ipv6Addr { octets }
    }
}

#[stable(feature = "ipv6_from_segments", since = "1.16.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<[u16; 8]> for Ipv6Addr {
    /// 用包含八个 16 位整数的数组创建一个 `Ipv6Addr`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::Ipv6Addr;
    ///
    /// let addr = Ipv6Addr::from([
    ///     0x20du16, 0x20cu16, 0x20bu16, 0x20au16,
    ///     0x209u16, 0x208u16, 0x207u16, 0x206u16,
    /// ]);
    /// assert_eq!(
    ///     Ipv6Addr::new(
    ///         0x20d, 0x20c, 0x20b, 0x20a,
    ///         0x209, 0x208, 0x207, 0x206,
    ///     ),
    ///     addr
    /// );
    /// ```
    #[inline]
    fn from(segments: [u16; 8]) -> Ipv6Addr {
        let [a, b, c, d, e, f, g, h] = segments;
        Ipv6Addr::new(a, b, c, d, e, f, g, h)
    }
}

#[stable(feature = "ip_from_slice", since = "1.17.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<[u8; 16]> for IpAddr {
    /// 用包含 16 个字节的数组创建一个 `IpAddr::V6`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv6Addr};
    ///
    /// let addr = IpAddr::from([
    ///     0x19u8, 0x18u8, 0x17u8, 0x16u8, 0x15u8, 0x14u8, 0x13u8, 0x12u8,
    ///     0x11u8, 0x10u8, 0x0fu8, 0x0eu8, 0x0du8, 0x0cu8, 0x0bu8, 0x0au8,
    /// ]);
    /// assert_eq!(
    ///     IpAddr::V6(Ipv6Addr::new(
    ///         0x1918, 0x1716, 0x1514, 0x1312,
    ///         0x1110, 0x0f0e, 0x0d0c, 0x0b0a,
    ///     )),
    ///     addr
    /// );
    /// ```
    #[inline]
    fn from(octets: [u8; 16]) -> IpAddr {
        IpAddr::V6(Ipv6Addr::from(octets))
    }
}

#[stable(feature = "ip_from_slice", since = "1.17.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<[u16; 8]> for IpAddr {
    /// 用包含八个 16 位整数的数组创建一个 `IpAddr::V6`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::net::{IpAddr, Ipv6Addr};
    ///
    /// let addr = IpAddr::from([
    ///     0x20du16, 0x20cu16, 0x20bu16, 0x20au16,
    ///     0x209u16, 0x208u16, 0x207u16, 0x206u16,
    /// ]);
    /// assert_eq!(
    ///     IpAddr::V6(Ipv6Addr::new(
    ///         0x20d, 0x20c, 0x20b, 0x20a,
    ///         0x209, 0x208, 0x207, 0x206,
    ///     )),
    ///     addr
    /// );
    /// ```
    #[inline]
    fn from(segments: [u16; 8]) -> IpAddr {
        IpAddr::V6(Ipv6Addr::from(segments))
    }
}

#[stable(feature = "ip_bitops", since = "1.75.0")]
#[rustc_const_unstable(feature = "const_ops", issue = "143802")]
const impl Not for Ipv4Addr {
    type Output = Ipv4Addr;

    #[inline]
    fn not(mut self) -> Ipv4Addr {
        let mut idx = 0;
        while idx < 4 {
            self.octets[idx] = !self.octets[idx];
            idx += 1;
        }
        self
    }
}

#[stable(feature = "ip_bitops", since = "1.75.0")]
#[rustc_const_unstable(feature = "const_ops", issue = "143802")]
const impl Not for &'_ Ipv4Addr {
    type Output = Ipv4Addr;

    #[inline]
    fn not(self) -> Ipv4Addr {
        !*self
    }
}

#[stable(feature = "ip_bitops", since = "1.75.0")]
#[rustc_const_unstable(feature = "const_ops", issue = "143802")]
const impl Not for Ipv6Addr {
    type Output = Ipv6Addr;

    #[inline]
    fn not(mut self) -> Ipv6Addr {
        let mut idx = 0;
        while idx < 16 {
            self.octets[idx] = !self.octets[idx];
            idx += 1;
        }
        self
    }
}

#[stable(feature = "ip_bitops", since = "1.75.0")]
#[rustc_const_unstable(feature = "const_ops", issue = "143802")]
const impl Not for &'_ Ipv6Addr {
    type Output = Ipv6Addr;

    #[inline]
    fn not(self) -> Ipv6Addr {
        !*self
    }
}

macro_rules! bitop_impls {
    ($(
        $(#[$attr:meta])*
        impl ($BitOp:ident, $BitOpAssign:ident) for $ty:ty = ($bitop:ident, $bitop_assign:ident);
    )*) => {
        $(
            $(#[$attr])*
            const impl $BitOpAssign for $ty {
                fn $bitop_assign(&mut self, rhs: $ty) {
                    let mut idx = 0;
                    while idx < self.octets.len() {
                        self.octets[idx].$bitop_assign(rhs.octets[idx]);
                        idx += 1;
                    }
                }
            }

            $(#[$attr])*
            const impl $BitOpAssign<&'_ $ty> for $ty {
                fn $bitop_assign(&mut self, rhs: &'_ $ty) {
                    self.$bitop_assign(*rhs);
                }
            }

            $(#[$attr])*
            const impl $BitOp for $ty {
                type Output = $ty;

                #[inline]
                fn $bitop(mut self, rhs: $ty) -> $ty {
                    self.$bitop_assign(rhs);
                    self
                }
            }

            $(#[$attr])*
            const impl $BitOp<&'_ $ty> for $ty {
                type Output = $ty;

                #[inline]
                fn $bitop(mut self, rhs: &'_ $ty) -> $ty {
                    self.$bitop_assign(*rhs);
                    self
                }
            }

            $(#[$attr])*
            const impl $BitOp<$ty> for &'_ $ty {
                type Output = $ty;

                #[inline]
                fn $bitop(self, rhs: $ty) -> $ty {
                    let mut lhs = *self;
                    lhs.$bitop_assign(rhs);
                    lhs
                }
            }

            $(#[$attr])*
            const impl $BitOp<&'_ $ty> for &'_ $ty {
                type Output = $ty;

                #[inline]
                fn $bitop(self, rhs: &'_ $ty) -> $ty {
                    let mut lhs = *self;
                    lhs.$bitop_assign(*rhs);
                    lhs
                }
            }
        )*
    };
}

bitop_impls! {
    #[stable(feature = "ip_bitops", since = "1.75.0")]
    #[rustc_const_unstable(feature = "const_ops", issue = "143802")]
    impl (BitAnd, BitAndAssign) for Ipv4Addr = (bitand, bitand_assign);
    #[stable(feature = "ip_bitops", since = "1.75.0")]
    #[rustc_const_unstable(feature = "const_ops", issue = "143802")]
    impl (BitOr, BitOrAssign) for Ipv4Addr = (bitor, bitor_assign);

    #[stable(feature = "ip_bitops", since = "1.75.0")]
    #[rustc_const_unstable(feature = "const_ops", issue = "143802")]
    impl (BitAnd, BitAndAssign) for Ipv6Addr = (bitand, bitand_assign);
    #[stable(feature = "ip_bitops", since = "1.75.0")]
    #[rustc_const_unstable(feature = "const_ops", issue = "143802")]
    impl (BitOr, BitOrAssign) for Ipv6Addr = (bitor, bitor_assign);
}
