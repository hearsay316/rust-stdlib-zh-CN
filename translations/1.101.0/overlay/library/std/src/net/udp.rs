#[cfg(all(
    test,
    not(any(
        target_os = "emscripten",
        all(target_os = "wasi", target_env = "p1"),
        target_env = "sgx",
        target_os = "xous",
        target_os = "trusty",
        target_os = "l4re",
    ))
))]
mod tests;

use crate::fmt;
use crate::io::{self, ErrorKind};
use crate::net::{Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs};
use crate::sys::{AsInner, FromInner, IntoInner, net as net_imp};
use crate::time::Duration;

/// 一个 UDP 套接字。
///
/// 通过 [`bind`] 把 `UdpSocket` 绑定到某个套接字地址来创建它之后，就可以
/// [发送到][sent to]和[接收自][received from]任何其他套接字地址。
///
/// 虽然 UDP 是一种无连接的协议，但这个实现提供了一个接口，
/// 用来设置一个发送和接收数据的地址。设置了远程
/// 地址（通过 [`connect`]）之后，就可以用
/// [`send`] 和 [`recv`] 向这个地址发送数据、从它接收数据。
///
/// 正如用户数据报协议（User Datagram Protocol）的规范 [IETF RFC 768] 所述，UDP 是
/// 一种无序、不可靠的协议；如果要用 TCP，请参阅 [`TcpListener`] 和 [`TcpStream`]，
/// 它们就是 TCP 的原语（primitive，最基础的构建模块）。
///
/// [`bind`]: UdpSocket::bind
/// [`connect`]: UdpSocket::connect
/// [IETF RFC 768]: https://tools.ietf.org/html/rfc768
/// [`recv`]: UdpSocket::recv
/// [received from]: UdpSocket::recv_from
/// [`send`]: UdpSocket::send
/// [sent to]: UdpSocket::send_to
/// [`TcpListener`]: crate::net::TcpListener
/// [`TcpStream`]: crate::net::TcpStream
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::net::UdpSocket;
///
/// fn main() -> std::io::Result<()> {
///     {
///         let socket = UdpSocket::bind("127.0.0.1:34254")?;
///
///         // Receives a single datagram message on the socket. If `buf` is too small to hold
///         // the message, it will be cut off.
///         let mut buf = [0; 10];
///         let (amt, src) = socket.recv_from(&mut buf)?;
///
///         // Redeclare `buf` as slice of the received data and send reverse data back to origin.
///         let buf = &mut buf[..amt];
///         buf.reverse();
///         socket.send_to(buf, &src)?;
///     } // the socket is closed here
///     Ok(())
/// }
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
pub struct UdpSocket(net_imp::UdpSocket);

impl UdpSocket {
    /// 用给定的地址创建一个 UDP 套接字。
    ///
    /// 地址类型可以是任何实现了 [`ToSocketAddrs`] trait 的类型。具体的
    /// 例子请参阅它的文档。
    ///
    /// 如果 `addr` 对应多个地址，就会对每个地址尝试 `bind`，
    /// 直到有一个成功并返回套接字。如果没有任何
    /// 地址成功创建了套接字，那么会返回
    /// 最后一次尝试（最后一个地址）所返回的错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 创建一个绑定到 `127.0.0.1:3400` 的 UDP 套接字：
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:3400").expect("bind should succeed");
    /// ```
    ///
    /// 创建一个绑定到 `127.0.0.1:3400` 的 UDP 套接字。如果这个套接字无法
    /// 绑定到那个地址，就创建一个绑定到 `127.0.0.1:3401` 的 UDP 套接字：
    ///
    /// ```no_run
    /// use std::net::{SocketAddr, UdpSocket};
    ///
    /// let addrs = [
    ///     SocketAddr::from(([127, 0, 0, 1], 3400)),
    ///     SocketAddr::from(([127, 0, 0, 1], 3401)),
    /// ];
    /// let socket = UdpSocket::bind(&addrs[..]).expect("bind should succeed");
    /// ```
    ///
    /// 创建一个 UDP 套接字，绑定到操作系统在
    /// `127.0.0.1` 上分配的端口。
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    /// ```
    ///
    /// 注意，`bind` 声明了你的网络连接的范围。
    /// 你只能从这个网络视图里的
    /// 参与者那里接收数据报，以及向它们发送数据报。
    /// 例如，像上面的例子那样绑定到环回地址，
    /// 会让你无法向本地网络中的另一台
    /// 设备发送数据报。
    ///
    /// 为了让你的网络视图受到最少的限制，请 `bind` 到
    /// [`Ipv4Addr::UNSPECIFIED`] 或 [`Ipv6Addr::UNSPECIFIED`]。
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn bind<A: ToSocketAddrs>(addr: A) -> io::Result<UdpSocket> {
        net_imp::UdpSocket::bind(addr).map(UdpSocket)
    }

    /// 在这个套接字上接收一条数据报消息。成功时返回读取的
    /// 字节数和来源地址。
    ///
    /// 调用这个函数时必须传入一个有效且足够大的字节数组 `buf`，
    /// 能装得下消息的字节。如果消息太长，放不进提供的缓冲区，
    /// 多出来的字节可能会被丢弃。
    ///
    /// 请参阅这个函数针对各平台的文档；如果底层系统
    /// 调用是这样的，那么它的行为和 [`UdpSocket::recv`] 不同被认为是
    /// 正确的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// let mut buf = [0; 10];
    /// let (number_of_bytes, src_addr) = socket.recv_from(&mut buf)
    ///                                         .expect("recv_from should succeed");
    /// let filled_buf = &mut buf[..number_of_bytes];
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn recv_from(&self, buf: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
        self.0.recv_from(buf)
    }

    /// 在这个套接字上接收一条数据报消息，但不会把它从
    /// 队列里移走。成功时返回读取的字节数和来源地址。
    ///
    /// 调用这个函数时必须传入一个有效且足够大的字节数组 `buf`，
    /// 能装得下消息的字节。如果消息太长，放不进提供的缓冲区，
    /// 那么只有放得下的字节会被复制到 `buf` 里；多出来的字节不会由
    /// 这次调用返回。数据报本身会完整地留在队列里，所以之后用
    /// 足够大的缓冲区调用 [`UdpSocket::recv_from`] 仍然能收到完整的
    /// 消息。
    ///
    /// 用太小的缓冲区窥视时，是成功并返回被截断的长度，
    /// 还是失败，取决于平台。例如，Windows 在这种情况下会返回一个错误
    /// （`WSAEMSGSIZE`）。
    ///
    /// 连续调用会返回相同的数据。这是通过传入
    /// `MSG_PEEK` 标志给底层的 `recvfrom` 系统调用来实现的。
    ///
    /// 不要用这个函数来实现忙等（busy waiting，不停地循环检查），而应该使用 `libc::poll` 来
    /// 同步一个或多个套接字上的 IO 事件。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// let mut buf = [0; 10];
    /// let (number_of_bytes, src_addr) = socket.peek_from(&mut buf)
    ///                                         .expect("recv_from should succeed");
    /// let filled_buf = &mut buf[..number_of_bytes];
    /// ```
    #[stable(feature = "peek", since = "1.18.0")]
    pub fn peek_from(&self, buf: &mut [u8]) -> io::Result<(usize, SocketAddr)> {
        self.0.peek_from(buf)
    }

    /// 通过这个套接字把数据发送到给定的地址。成功时返回写入的
    /// 字节数。注意，操作系统可能会拒绝
    /// 大于 65507 的缓冲区。不过，只有当缓冲区大小超过
    /// `i32::MAX` 时才有可能出现部分写入。
    ///
    /// 地址类型可以是任何实现了 [`ToSocketAddrs`] trait 的类型。具体的
    /// 例子请参阅它的文档。
    ///
    /// `addr` 可能对应多个地址，但 `send_to`
    /// 只会把数据发送到 `addr` 给出的第一个地址。
    ///
    /// 当本地套接字的 IP 版本
    /// 和 [`ToSocketAddrs`] 返回的不一致时，这会返回一个错误。
    ///
    /// 更多细节请参阅[问题 #34202][Issue #34202]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.send_to(&[0; 10], "127.0.0.1:4242").expect("send_to should succeed");
    /// ```
    ///
    /// [Issue #34202]: https://github.com/rust-lang/rust/issues/34202
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn send_to<A: ToSocketAddrs>(&self, buf: &[u8], addr: A) -> io::Result<usize> {
        match addr.to_socket_addrs()?.next() {
            Some(addr) => self.0.send_to(buf, &addr),
            None => Err(io::const_error!(ErrorKind::InvalidInput, "no addresses to send data to")),
        }
    }

    /// 返回这个套接字所连接的远程对方的套接字地址。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.connect("192.168.0.1:41203").expect("connect should succeed");
    /// assert_eq!(socket.peer_addr().unwrap(),
    ///            SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(192, 168, 0, 1), 41203)));
    /// ```
    ///
    /// 如果套接字没有连接，它会返回一个 [`NotConnected`] 错误。
    ///
    /// [`NotConnected`]: io::ErrorKind::NotConnected
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// assert_eq!(socket.peer_addr().unwrap_err().kind(),
    ///            std::io::ErrorKind::NotConnected);
    /// ```
    #[stable(feature = "udp_peer_addr", since = "1.40.0")]
    pub fn peer_addr(&self) -> io::Result<SocketAddr> {
        self.0.peer_addr()
    }

    /// 返回创建这个套接字时用的套接字地址。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, UdpSocket};
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// assert_eq!(socket.local_addr().unwrap(),
    ///            SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 34254)));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.0.socket_addr()
    }

    /// 创建一个新的、独立持有的底层套接字句柄。
    ///
    /// 返回的 `UdpSocket` 指向的是同一个套接字，和这个
    /// 对象引用的是同一个。两个句柄读写的是同一个端口，
    /// 在一个套接字上设置的选项会传播到另一个。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// let socket_clone = socket.try_clone().expect("try_clone should succeed");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn try_clone(&self) -> io::Result<UdpSocket> {
        self.0.duplicate().map(UdpSocket)
    }

    /// 把读取超时时间设置为指定的值。
    ///
    /// 如果指定的值是 [`None`]，那么 [`read`] 调用会
    /// 无限期地阻塞（停下来等待）。如果把零值的 [`Duration`] 传给这个方法，就会返回一个 [`Err`]，
    /// 也就是说零时长是不允许的。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 每当读取超时时，各平台可能返回不同的错误码，
    /// 这是设置这个选项的结果。例如 Unix 通常返回一个
    /// [`WouldBlock`] 类型的错误，但 Windows 可能返回 [`TimedOut`]。
    ///
    /// [`read`]: io::Read::read
    /// [`WouldBlock`]: io::ErrorKind::WouldBlock
    /// [`TimedOut`]: io::ErrorKind::TimedOut
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.set_read_timeout(None).expect("set_read_timeout should succeed");
    /// ```
    ///
    /// 如果给这个方法传入零值的 [`Duration`]，会返回 [`Err`]；
    /// 也就是说，不能传零时长：
    ///
    /// ```no_run
    /// use std::io;
    /// use std::net::UdpSocket;
    /// use std::time::Duration;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").unwrap();
    /// let result = socket.set_read_timeout(Some(Duration::new(0, 0)));
    /// let err = result.unwrap_err();
    /// assert_eq!(err.kind(), io::ErrorKind::InvalidInput)
    /// ```
    #[stable(feature = "socket_timeout", since = "1.4.0")]
    pub fn set_read_timeout(&self, dur: Option<Duration>) -> io::Result<()> {
        self.0.set_read_timeout(dur)
    }

    /// 把写入超时时间设置为指定的值。
    ///
    /// 如果指定的值是 [`None`]，那么 [`write`] 调用会
    /// 无限期地阻塞（停下来等待）。如果把零值的 [`Duration`] 传给这个方法，就会返回一个 [`Err`]，
    /// 也就是说零时长是不允许的。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 每当写入超时时，各平台可能返回不同的错误码，
    /// 这是设置这个选项的结果。例如 Unix 通常返回一个
    /// [`WouldBlock`] 类型的错误，但 Windows 可能返回 [`TimedOut`]。
    ///
    /// [`write`]: io::Write::write
    /// [`WouldBlock`]: io::ErrorKind::WouldBlock
    /// [`TimedOut`]: io::ErrorKind::TimedOut
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.set_write_timeout(None).expect("set_write_timeout should succeed");
    /// ```
    ///
    /// 如果给这个方法传入零值的 [`Duration`]，会返回 [`Err`]；
    /// 也就是说，不能传零时长：
    ///
    /// ```no_run
    /// use std::io;
    /// use std::net::UdpSocket;
    /// use std::time::Duration;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").unwrap();
    /// let result = socket.set_write_timeout(Some(Duration::new(0, 0)));
    /// let err = result.unwrap_err();
    /// assert_eq!(err.kind(), io::ErrorKind::InvalidInput)
    /// ```
    #[stable(feature = "socket_timeout", since = "1.4.0")]
    pub fn set_write_timeout(&self, dur: Option<Duration>) -> io::Result<()> {
        self.0.set_write_timeout(dur)
    }

    /// 返回这个套接字的读取超时时间。
    ///
    /// 如果超时时间是 [`None`]，那么 [`read`] 调用会无限期地阻塞（停下来等待）。
    ///
    /// [`read`]: io::Read::read
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.set_read_timeout(None).expect("set_read_timeout should succeed");
    /// assert_eq!(socket.read_timeout().unwrap(), None);
    /// ```
    #[stable(feature = "socket_timeout", since = "1.4.0")]
    pub fn read_timeout(&self) -> io::Result<Option<Duration>> {
        self.0.read_timeout()
    }

    /// 返回这个套接字的写入超时时间。
    ///
    /// 如果超时时间是 [`None`]，那么 [`write`] 调用会无限期地阻塞（停下来等待）。
    ///
    /// [`write`]: io::Write::write
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.set_write_timeout(None).expect("set_write_timeout should succeed");
    /// assert_eq!(socket.write_timeout().unwrap(), None);
    /// ```
    #[stable(feature = "socket_timeout", since = "1.4.0")]
    pub fn write_timeout(&self) -> io::Result<Option<Duration>> {
        self.0.write_timeout()
    }

    /// 设置这个套接字的 `SO_BROADCAST` 选项的值。
    ///
    /// 启用之后，这个套接字就可以向广播
    /// 地址发送数据包。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.set_broadcast(false).expect("set_broadcast should succeed");
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn set_broadcast(&self, broadcast: bool) -> io::Result<()> {
        self.0.set_broadcast(broadcast)
    }

    /// 获取这个套接字的 `SO_BROADCAST` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`UdpSocket::set_broadcast`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.set_broadcast(false).expect("set_broadcast should succeed");
    /// assert_eq!(socket.broadcast().unwrap(), false);
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn broadcast(&self) -> io::Result<bool> {
        self.0.broadcast()
    }

    /// 设置这个套接字的 `IP_MULTICAST_LOOP` 选项的值。
    ///
    /// 启用之后，多播数据包会被环回到本地套接字。
    /// 注意，这对 IPv6 套接字可能没有任何影响。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.set_multicast_loop_v4(false).expect("set_multicast_loop_v4 should succeed");
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn set_multicast_loop_v4(&self, multicast_loop_v4: bool) -> io::Result<()> {
        self.0.set_multicast_loop_v4(multicast_loop_v4)
    }

    /// 获取这个套接字的 `IP_MULTICAST_LOOP` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`UdpSocket::set_multicast_loop_v4`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.set_multicast_loop_v4(false).expect("set_multicast_loop_v4 should succeed");
    /// assert_eq!(socket.multicast_loop_v4().unwrap(), false);
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn multicast_loop_v4(&self) -> io::Result<bool> {
        self.0.multicast_loop_v4()
    }

    /// 设置这个套接字的 `IP_MULTICAST_TTL` 选项的值。
    ///
    /// 它表示从这个套接字发出的
    /// 多播数据包的生存时间值。默认值是 1，这意味着多播数据包
    /// 不会离开本地网络，除非明确要求。
    ///
    /// 注意，这对 IPv6 套接字可能没有任何影响。
    ///
    /// 由于底层的套接字选项值只有一个字节那么大，
    /// 任何大于 255 的值都会导致错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.set_multicast_ttl_v4(42).expect("set_multicast_ttl_v4 should succeed");
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn set_multicast_ttl_v4(&self, multicast_ttl_v4: u32) -> io::Result<()> {
        self.0.set_multicast_ttl_v4(multicast_ttl_v4)
    }

    /// 获取这个套接字的 `IP_MULTICAST_TTL` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`UdpSocket::set_multicast_ttl_v4`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.set_multicast_ttl_v4(42).expect("set_multicast_ttl_v4 should succeed");
    /// assert_eq!(socket.multicast_ttl_v4().unwrap(), 42);
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn multicast_ttl_v4(&self) -> io::Result<u32> {
        self.0.multicast_ttl_v4()
    }

    /// 设置这个套接字的 `IPV6_MULTICAST_LOOP` 选项的值。
    ///
    /// 控制这个套接字能否看到它自己发送的多播数据包。
    /// 注意，这对 IPv4 套接字可能没有任何影响。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("[::1]:34254").expect("bind should succeed");
    /// socket.set_multicast_loop_v6(false).expect("set_multicast_loop_v6 should succeed");
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn set_multicast_loop_v6(&self, multicast_loop_v6: bool) -> io::Result<()> {
        self.0.set_multicast_loop_v6(multicast_loop_v6)
    }

    /// 获取这个套接字的 `IPV6_MULTICAST_LOOP` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`UdpSocket::set_multicast_loop_v6`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("[::1]:34254").expect("bind should succeed");
    /// socket.set_multicast_loop_v6(false).expect("set_multicast_loop_v6 should succeed");
    /// assert_eq!(socket.multicast_loop_v6().unwrap(), false);
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn multicast_loop_v6(&self) -> io::Result<bool> {
        self.0.multicast_loop_v6()
    }

    /// 设置这个套接字的 `IP_TTL` 选项的值。
    ///
    /// 这个值设置了每个数据包里使用的生存时间（time-to-live，TTL）字段，这些数据包是从
    /// 这个套接字发送的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.set_ttl(42).expect("set_ttl should succeed");
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn set_ttl(&self, ttl: u32) -> io::Result<()> {
        self.0.set_ttl(ttl)
    }

    /// 获取这个套接字的 `IP_TTL` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`UdpSocket::set_ttl`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.set_ttl(42).expect("set_ttl should succeed");
    /// assert_eq!(socket.ttl().unwrap(), 42);
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn ttl(&self) -> io::Result<u32> {
        self.0.ttl()
    }

    /// 设置这个套接字的 `IPV6_UNICAST_HOPS` 选项的值。
    ///
    /// 这个值设置了每个数据包里使用的单播跳数限制字段，这些数据包是从
    /// 这个套接字发送的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(ipv6_hop_limit)]
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("[::1]:12345").expect("couldn't bind to address");
    /// socket.set_hop_limit_v6(88).expect("set_hop_limit_v6 call failed");
    /// ```
    #[unstable(feature = "ipv6_hop_limit", issue = "139166")]
    pub fn set_hop_limit_v6(&self, limit: u8) -> io::Result<()> {
        self.0.set_hop_limit_v6(limit)
    }

    /// 获取这个套接字的 `IPV6_UNICAST_HOPS` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`UdpSocket::set_hop_limit_v6`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(ipv6_hop_limit)]
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("[::1]:12345").expect("couldn't bind to address");
    /// socket.set_hop_limit_v6(88).expect("set_hop_limit_v6 call failed");
    /// assert_eq!(socket.hop_limit_v6().unwrap(), 88);
    /// ```
    #[unstable(feature = "ipv6_hop_limit", issue = "139166")]
    pub fn hop_limit_v6(&self) -> io::Result<u8> {
        self.0.hop_limit_v6()
    }

    /// 设置这个套接字的 `IPV6_MULTICAST_HOPS` 选项的值。
    ///
    /// 这个值设置了外发多播数据包的跳数限制字段，这些数据包是从
    /// 这个套接字发送的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(ipv6_hop_limit)]
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("[::1]:12345").expect("couldn't bind to address");
    /// socket.set_multicast_hop_limit_v6(88).expect("set_multicast_hop_limit_v6 call failed");
    /// ```
    #[unstable(feature = "ipv6_hop_limit", issue = "139166")]
    pub fn set_multicast_hop_limit_v6(&self, limit: u8) -> io::Result<()> {
        self.0.set_multicast_hop_limit_v6(limit)
    }

    /// 获取这个套接字的 `IPV6_MULTICAST_HOPS` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`UdpSocket::set_multicast_hop_limit_v6`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(ipv6_hop_limit)]
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("[::1]:12345").expect("couldn't bind to address");
    /// socket.set_multicast_hop_limit_v6(88).expect("set_multicast_hop_limit_v6 call failed");
    /// assert_eq!(socket.multicast_hop_limit_v6().unwrap(), 88);
    /// ```
    #[unstable(feature = "ipv6_hop_limit", issue = "139166")]
    pub fn multicast_hop_limit_v6(&self) -> io::Result<u8> {
        self.0.multicast_hop_limit_v6()
    }

    /// 执行一个 `IP_ADD_MEMBERSHIP` 类型的操作。
    ///
    /// 这个函数为这个套接字指定一个要加入的新多播组。
    /// 地址必须是一个有效的多播地址，而 `interface` 是
    /// 系统用来加入
    /// 多播组的本地网络接口的地址。如果它等于 [`UNSPECIFIED`](Ipv4Addr::UNSPECIFIED)，
    /// 那么系统会选择一个合适的接口。
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn join_multicast_v4(&self, multiaddr: &Ipv4Addr, interface: &Ipv4Addr) -> io::Result<()> {
        self.0.join_multicast_v4(multiaddr, interface)
    }

    /// 执行一个 `IPV6_ADD_MEMBERSHIP` 类型的操作。
    ///
    /// 这个函数为这个套接字指定一个要加入的新多播组。
    /// 地址必须是一个有效的多播地址，而 `interface` 是
    /// 要加入或离开的网络接口的索引（或者填 0，表示任意接口）。
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn join_multicast_v6(&self, multiaddr: &Ipv6Addr, interface: u32) -> io::Result<()> {
        self.0.join_multicast_v6(multiaddr, interface)
    }

    /// 执行一个 `IP_DROP_MEMBERSHIP` 类型的操作。
    ///
    /// 关于这个选项的更多信息，请参阅 [`UdpSocket::join_multicast_v4`]。
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn leave_multicast_v4(&self, multiaddr: &Ipv4Addr, interface: &Ipv4Addr) -> io::Result<()> {
        self.0.leave_multicast_v4(multiaddr, interface)
    }

    /// 执行一个 `IPV6_DROP_MEMBERSHIP` 类型的操作。
    ///
    /// 关于这个选项的更多信息，请参阅 [`UdpSocket::join_multicast_v6`]。
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn leave_multicast_v6(&self, multiaddr: &Ipv6Addr, interface: u32) -> io::Result<()> {
        self.0.leave_multicast_v6(multiaddr, interface)
    }

    /// 获取这个套接字上 `SO_ERROR` 选项的值。
    ///
    /// 这会取出底层套接字里存储的错误，同时
    /// 清除这个字段。这对于在两次
    /// 调用之间检查错误很有用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// match socket.take_error() {
    ///     Ok(Some(error)) => println!("UdpSocket error: {error:?}"),
    ///     Ok(None) => println!("No error"),
    ///     Err(error) => println!("UdpSocket.take_error failed: {error:?}"),
    /// }
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn take_error(&self) -> io::Result<Option<io::Error>> {
        self.0.take_error()
    }

    /// 把这个 UDP 套接字连接到一个远程地址，这样就可以用 `send` 和
    /// `recv` 系统调用来发送数据，同时还会设置过滤器，只
    /// 接收来自指定地址的数据。
    ///
    /// 如果 `addr` 对应多个地址，就会对每个地址尝试 `connect`，
    /// 直到底层的操作系统函数不再
    /// 返回错误。注意，通常 `connect` 调用成功并不说明
    /// 远程有服务器在监听这个端口，这种
    /// 错误只会在第一次发送之后才被发现。如果操作系统对
    /// 每个指定的地址都返回了错误，那么会返回
    /// 最后一次连接尝试（最后一个地址）所返回的错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 创建一个绑定到 `127.0.0.1:3400` 的 UDP 套接字，并把它连接到
    /// `127.0.0.1:8080`：
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:3400").expect("bind should succeed");
    /// socket.connect("127.0.0.1:8080").expect("connect should succeed");
    /// ```
    ///
    /// 和 TCP 的情况不同，给 UDP 套接字的 `connect`
    /// 函数传入一组地址并没有什么用：操作系统
    /// 无法判断远程
    /// 地址上是否有东西在监听，除非应用程序发送数据。
    ///
    /// 如果你第一次 `connect` 的是环回地址（loopback，本机自己），那么之后
    /// `connect` 到非环回地址可能会失败，取决于
    /// 平台。
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn connect<A: ToSocketAddrs>(&self, addr: A) -> io::Result<()> {
        self.0.connect(addr)
    }

    /// 通过这个套接字把数据发送到它所连接的远程地址。
    /// 成功时返回写入的字节数。注意，
    /// 操作系统可能会拒绝大于 65507 的缓冲区。不过，只有当缓冲区大小超过
    /// `i32::MAX` 时才有可能出现部分写入。
    ///
    /// [`UdpSocket::connect`] 会把这个套接字连接到一个远程地址。如果
    /// 套接字没有连接，这个方法会失败。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.connect("127.0.0.1:8080").expect("connect should succeed");
    /// socket.send(&[0, 1, 2]).expect("send should succeed");
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn send(&self, buf: &[u8]) -> io::Result<usize> {
        self.0.send(buf)
    }

    /// 在这个套接字上接收一条来自它所连接的
    /// 远程地址的数据报消息。成功时返回读取的字节数。
    ///
    /// 调用这个函数时必须传入一个有效且足够大的字节数组 `buf`，
    /// 能装得下消息的字节。如果消息太长，放不进提供的缓冲区，
    /// 多出来的字节可能会被丢弃。
    ///
    /// [`UdpSocket::connect`] 会把这个套接字连接到一个远程地址。如果
    /// 套接字没有连接，这个方法会失败。
    ///
    /// 请参阅这个函数针对各平台的文档；如果底层的
    /// 系统调用是这样的，那么它的行为和 [`UdpSocket::recv_from`] 不同被认为是
    /// 正确的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.connect("127.0.0.1:8080").expect("connect should succeed");
    /// let mut buf = [0; 10];
    /// match socket.recv(&mut buf) {
    ///     Ok(received) => println!("received {received} bytes {:?}", &buf[..received]),
    ///     Err(e) => println!("recv function failed: {e:?}"),
    /// }
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn recv(&self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.recv(buf)
    }

    /// 在这个套接字上接收一条来自它所连接的
    /// 远程地址的数据报，但不会把这条消息从输入队列里移走。成功时
    /// 返回窥视到的字节数。
    ///
    /// 调用这个函数时必须传入一个有效且足够大的字节数组 `buf`，
    /// 能装得下消息的字节。如果消息太长，放不进提供的缓冲区，
    /// 那么只有放得下的字节会被复制到 `buf` 里；多出来的字节不会由
    /// 这次调用返回。数据报本身会完整地留在队列里，所以之后用
    /// 足够大的缓冲区调用 [`UdpSocket::recv`] 仍然能收到完整的
    /// 消息。
    ///
    /// 用太小的缓冲区窥视时，是成功并返回被截断的长度，
    /// 还是失败，取决于平台。例如，Windows 在这种情况下会返回一个错误
    /// （`WSAEMSGSIZE`）。
    ///
    /// 连续调用会返回相同的数据。这是通过传入
    /// `MSG_PEEK` 标志给底层的 `recv` 系统调用来实现的。
    ///
    /// 不要用这个函数来实现忙等（busy waiting，不停地循环检查），而应该使用 `libc::poll` 来
    /// 同步一个或多个套接字上的 IO 事件。
    ///
    /// [`UdpSocket::connect`] 会把这个套接字连接到一个远程地址。如果
    /// 套接字没有连接，这个方法会失败。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果套接字没有连接，这个方法会失败。`connect` 方法
    /// 会把这个套接字连接到一个远程地址。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:34254").expect("bind should succeed");
    /// socket.connect("127.0.0.1:8080").expect("connect should succeed");
    /// let mut buf = [0; 10];
    /// match socket.peek(&mut buf) {
    ///     Ok(received) => println!("received {received} bytes"),
    ///     Err(e) => println!("peek function failed: {e:?}"),
    /// }
    /// ```
    #[stable(feature = "peek", since = "1.18.0")]
    pub fn peek(&self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.peek(buf)
    }

    /// 把这个 UDP 套接字切换到非阻塞模式，或者从非阻塞模式切换出来。
    ///
    /// 这会让 `recv`、`recv_from`、`send` 和 `send_to` 这些系统
    /// 操作变成非阻塞的，也就是说，它们的调用会立即
    /// 返回。如果 IO 操作成功了，就返回 `Ok`，不需要
    /// 再做任何事。如果 IO 操作无法完成
    /// 而需要重试，就会返回一个类型为
    /// [`io::ErrorKind::WouldBlock`] 的错误。
    ///
    /// 在大多数 Unix 平台上，调用这个方法相当于调用 `ioctl`
    /// `FIONBIO`。在 Windows 上，调用这个方法相当于调用
    /// `ioctlsocket` `FIONBIO`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 创建一个绑定到 `127.0.0.1:7878` 的 UDP 套接字，并以
    /// 非阻塞模式读取字节：
    ///
    /// ```no_run
    /// use std::io;
    /// use std::net::UdpSocket;
    ///
    /// let socket = UdpSocket::bind("127.0.0.1:7878").unwrap();
    /// socket.set_nonblocking(true).unwrap();
    ///
    /// # fn wait_for_fd() { unimplemented!() }
    /// let mut buf = [0; 10];
    /// let (num_bytes_read, _) = loop {
    ///     match socket.recv_from(&mut buf) {
    ///         Ok(n) => break n,
    ///         Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
    ///             // wait until network socket is ready, typically implemented
    ///             // via platform-specific APIs such as epoll or IOCP
    ///             wait_for_fd();
    ///         }
    ///         Err(e) => panic!("encountered IO error: {e}"),
    ///     }
    /// };
    /// println!("bytes: {:?}", &buf[..num_bytes_read]);
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
        self.0.set_nonblocking(nonblocking)
    }
}

// In addition to the `impl`s here, `UdpSocket` also has `impl`s for
// `AsFd`/`From<OwnedFd>`/`Into<OwnedFd>` and
// `AsRawFd`/`IntoRawFd`/`FromRawFd`, on Unix and WASI, and
// `AsSocket`/`From<OwnedSocket>`/`Into<OwnedSocket>` and
// `AsRawSocket`/`IntoRawSocket`/`FromRawSocket` on Windows.

impl AsInner<net_imp::UdpSocket> for UdpSocket {
    #[inline]
    fn as_inner(&self) -> &net_imp::UdpSocket {
        &self.0
    }
}

impl FromInner<net_imp::UdpSocket> for UdpSocket {
    fn from_inner(inner: net_imp::UdpSocket) -> UdpSocket {
        UdpSocket(inner)
    }
}

impl IntoInner<net_imp::UdpSocket> for UdpSocket {
    fn into_inner(self) -> net_imp::UdpSocket {
        self.0
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for UdpSocket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
