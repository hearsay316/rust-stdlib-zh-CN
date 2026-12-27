#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(
    test,
    not(any(
        target_os = "emscripten",
        all(target_os = "wasi", target_env = "p1"),
        target_os = "xous",
        target_os = "trusty",
        target_os = "l4re",
    ))
))]
mod tests;

use crate::fmt;
use crate::io::prelude::*;
use crate::io::{self, BorrowedCursor, IoSlice, IoSliceMut};
use crate::iter::FusedIterator;
use crate::net::{Shutdown, SocketAddr, ToSocketAddrs};
use crate::sys::{AsInner, FromInner, IntoInner, net as net_imp};
use crate::time::Duration;

/// 一个本地套接字和远程套接字之间的 TCP 流。
///
/// 通过 [`connect`] 到远程主机来创建一个 `TcpStream`，或者
/// 在 [`TcpListener`] 上 [`accept`] 一个连接来创建它之后，就可以
/// 通过[读][reading]和[写][writing]它来传输数据。
///
/// 这个值被丢弃时，连接会被关闭。连接的读和写
/// 这两部分也可以用 [`shutdown`]
/// 方法单独关闭。
///
/// 传输控制协议（Transmission Control Protocol）在 [IETF RFC 793] 中规定。
///
/// [`accept`]: TcpListener::accept
/// [`connect`]: TcpStream::connect
/// [IETF RFC 793]: https://tools.ietf.org/html/rfc793
/// [reading]: Read
/// [`shutdown`]: TcpStream::shutdown
/// [writing]: Write
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::io::prelude::*;
/// use std::net::TcpStream;
///
/// fn main() -> std::io::Result<()> {
///     let mut stream = TcpStream::connect("127.0.0.1:34254")?;
///
///     stream.write(&[1])?;
///     stream.read(&mut [0; 128])?;
///     Ok(())
/// } // the stream is closed here
/// ```
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 在 Unix 上，写入处于 `SOCK_STREAM` 模式的底层套接字时会带上
/// `MSG_NOSIGNAL` 标志。这会阻止发出 `SIGPIPE` 信号，也就是向
/// 已断开的套接字写入时。在某些情况下，收到 `SIGPIPE` 会导致进程终止。
#[stable(feature = "rust1", since = "1.0.0")]
pub struct TcpStream(net_imp::TcpStream);

/// 一个 TCP 套接字服务器，监听连接。
///
/// 通过 [`bind`] 把 `TcpListener` 绑定到某个套接字地址来创建它之后，它就会监听
/// 到来的 TCP 连接。可以调用 [`accept`] 来接受这些连接，也可以
/// 遍历由 [`incoming`][`TcpListener::incoming`] 返回的 [`Incoming`] 迭代器。
///
/// 这个值被丢弃时，套接字会被关闭。
///
/// 传输控制协议（Transmission Control Protocol）在 [IETF RFC 793] 中规定。
///
/// [`accept`]: TcpListener::accept
/// [`bind`]: TcpListener::bind
/// [IETF RFC 793]: https://tools.ietf.org/html/rfc793
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::net::{TcpListener, TcpStream};
///
/// fn handle_client(stream: TcpStream) {
///     // ...
/// }
///
/// fn main() -> std::io::Result<()> {
///     let listener = TcpListener::bind("127.0.0.1:80")?;
///
///     // accept connections and process them serially
///     for stream in listener.incoming() {
///         handle_client(stream?);
///     }
///     Ok(())
/// }
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
pub struct TcpListener(net_imp::TcpListener);

/// 一个迭代器，在 [`TcpListener`] 上无限地 [`accept`] 连接。
///
/// 这个 `struct` 是由 [`TcpListener::incoming`] 方法创建的。
/// 更多信息请参阅它的文档。
///
/// [`accept`]: TcpListener::accept
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Debug)]
pub struct Incoming<'a> {
    listener: &'a TcpListener,
}

/// 一个迭代器，在 [`TcpListener`] 上无限地 [`accept`] 连接。
///
/// 这个 `struct` 是由 [`TcpListener::into_incoming`] 方法创建的。
/// 更多信息请参阅它的文档。
///
/// [`accept`]: TcpListener::accept
#[derive(Debug)]
#[unstable(feature = "tcplistener_into_incoming", issue = "88373")]
pub struct IntoIncoming {
    listener: TcpListener,
}

impl TcpStream {
    /// 打开一条到远程主机的 TCP 连接。
    ///
    /// `addr` 是远程主机的地址。任何实现了
    /// [`ToSocketAddrs`] trait 的类型都可以作为这个地址；具体的例子请参阅这个 trait
    /// 的文档。
    ///
    /// 如果 `addr` 对应多个地址，就会对每个地址尝试 `connect`，
    /// 直到有一个连接成功。如果没有任何
    /// 地址能成功连接，那么会返回
    /// 最后一次连接尝试（最后一个地址）所返回的错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 打开一条到 `127.0.0.1:8080` 的 TCP 连接：
    ///
    /// ```no_run
    /// use std::net::TcpStream;
    ///
    /// if let Ok(stream) = TcpStream::connect("127.0.0.1:8080") {
    ///     println!("Connected to the server!");
    /// } else {
    ///     println!("Couldn't connect to server...");
    /// }
    /// ```
    ///
    /// 打开一条到 `127.0.0.1:8080` 的 TCP 连接。如果连接失败，就打开
    /// 一条到 `127.0.0.1:8081` 的 TCP 连接：
    ///
    /// ```no_run
    /// use std::net::{SocketAddr, TcpStream};
    ///
    /// let addrs = [
    ///     SocketAddr::from(([127, 0, 0, 1], 8080)),
    ///     SocketAddr::from(([127, 0, 0, 1], 8081)),
    /// ];
    /// if let Ok(stream) = TcpStream::connect(&addrs[..]) {
    ///     println!("Connected to the server!");
    /// } else {
    ///     println!("Couldn't connect to server...");
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn connect<A: ToSocketAddrs>(addr: A) -> io::Result<TcpStream> {
        net_imp::TcpStream::connect(addr).map(TcpStream)
    }

    /// 打开一条到远程主机的 TCP 连接，并带有超时。
    ///
    /// 和 `connect` 不同，`connect_timeout` 只接受一个单独的 [`SocketAddr`]，因为
    /// 超时必须应用到各个地址上。
    ///
    /// 给这个函数传入零值的 `Duration` 是一个错误。
    ///
    /// 和 `TcpStream` 上的其他方法不同，这个方法并不对应于
    /// 某一个单独的系统调用。它是在非阻塞模式下调用 `connect`，
    /// 然后用一种操作系统特有的机制来等待
    /// 连接请求完成。
    #[stable(feature = "tcpstream_connect_timeout", since = "1.21.0")]
    pub fn connect_timeout(addr: &SocketAddr, timeout: Duration) -> io::Result<TcpStream> {
        net_imp::TcpStream::connect_timeout(addr, timeout).map(TcpStream)
    }

    /// 返回这个 TCP 连接的远程对方的套接字地址。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream};
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// assert_eq!(stream.peer_addr().unwrap(),
    ///            SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 8080)));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn peer_addr(&self) -> io::Result<SocketAddr> {
        self.0.peer_addr()
    }

    /// 返回这个 TCP 连接的本地一端的套接字地址。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::{IpAddr, Ipv4Addr, TcpStream};
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// assert_eq!(stream.local_addr().unwrap().ip(),
    ///            IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.0.socket_addr()
    }

    /// 关闭这个连接的读的一半、写的一半，或者两半都关闭。
    ///
    /// 这个函数会让指定的那部分上所有正在进行和将来的 I/O
    /// 立即返回一个合适的值（参见
    /// [`Shutdown`] 的文档）。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 多次调用这个函数可能产生不同的行为，
    /// 这取决于操作系统。在 Linux 上，第二次调用会
    /// 返回 `Ok(())`，但在 macOS 上，它会返回 `ErrorKind::NotConnected`。
    /// 将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::{Shutdown, TcpStream};
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.shutdown(Shutdown::Both).expect("shutdown should succeed");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn shutdown(&self, how: Shutdown) -> io::Result<()> {
        self.0.shutdown(how)
    }

    /// 创建一个新的、独立持有的底层套接字句柄。
    ///
    /// 返回的 `TcpStream` 指向的是同一个流，和这个
    /// 对象引用的是同一个。两个句柄读写的是同一条
    /// 数据流，在一个流上设置的选项会传播到另一个
    /// 流。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// let stream_clone = stream.try_clone().expect("clone should succeed");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn try_clone(&self) -> io::Result<TcpStream> {
        self.0.duplicate().map(TcpStream)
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
    /// [`read`]: Read::read
    /// [`WouldBlock`]: io::ErrorKind::WouldBlock
    /// [`TimedOut`]: io::ErrorKind::TimedOut
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.set_read_timeout(None).expect("set_read_timeout should succeed");
    /// ```
    ///
    /// 如果给这个方法传入零值的 [`Duration`]，会返回 [`Err`]；
    /// 也就是说，不能传零时长：
    ///
    /// ```no_run
    /// use std::io;
    /// use std::net::TcpStream;
    /// use std::time::Duration;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080").unwrap();
    /// let result = stream.set_read_timeout(Some(Duration::new(0, 0)));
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
    /// [`write`]: Write::write
    /// [`WouldBlock`]: io::ErrorKind::WouldBlock
    /// [`TimedOut`]: io::ErrorKind::TimedOut
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.set_write_timeout(None).expect("set_write_timeout should succeed");
    /// ```
    ///
    /// 如果给这个方法传入零值的 [`Duration`]，会返回 [`Err`]；
    /// 也就是说，不能传零时长：
    ///
    /// ```no_run
    /// use std::io;
    /// use std::net::TcpStream;
    /// use std::time::Duration;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080").unwrap();
    /// let result = stream.set_write_timeout(Some(Duration::new(0, 0)));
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
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 有些平台不提供获取当前超时时间的途径。
    ///
    /// [`read`]: Read::read
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.set_read_timeout(None).expect("set_read_timeout should succeed");
    /// assert_eq!(stream.read_timeout().unwrap(), None);
    /// ```
    #[stable(feature = "socket_timeout", since = "1.4.0")]
    pub fn read_timeout(&self) -> io::Result<Option<Duration>> {
        self.0.read_timeout()
    }

    /// 返回这个套接字的写入超时时间。
    ///
    /// 如果超时时间是 [`None`]，那么 [`write`] 调用会无限期地阻塞（停下来等待）。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 有些平台不提供获取当前超时时间的途径。
    ///
    /// [`write`]: Write::write
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.set_write_timeout(None).expect("set_write_timeout should succeed");
    /// assert_eq!(stream.write_timeout().unwrap(), None);
    /// ```
    #[stable(feature = "socket_timeout", since = "1.4.0")]
    pub fn write_timeout(&self) -> io::Result<Option<Duration>> {
        self.0.write_timeout()
    }

    /// 在这个套接字上接收来自它所连接的远程地址的数据，
    /// 但不会把这些数据从队列里移走。成功时，
    /// 返回窥视到的字节数。
    ///
    /// 连续调用会返回相同的数据。这是通过传入
    /// `MSG_PEEK` 标志给底层的 `recv` 系统调用来实现的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8000")
    ///                        .expect("Couldn't connect to the server...");
    /// let mut buf = [0; 10];
    /// let len = stream.peek(&mut buf).expect("peek should succeed");
    /// ```
    #[stable(feature = "peek", since = "1.18.0")]
    pub fn peek(&self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.peek(buf)
    }

    /// 设置这个套接字的 `SO_LINGER` 选项的值。
    ///
    /// 这个值控制当还有数据
    /// 没有发送完时，套接字如何关闭。如果设置了 `SO_LINGER`，套接字会保持打开
    /// 指定的时间，与此同时系统会尝试发送剩下的数据。
    /// 否则，系统可能会立即关闭套接字，也可能会等待一个
    /// 默认的超时时间。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(tcp_linger)]
    ///
    /// use std::net::TcpStream;
    /// use std::time::Duration;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.set_linger(Some(Duration::from_secs(0))).expect("set_linger should succeed");
    /// ```
    #[unstable(feature = "tcp_linger", issue = "88494")]
    pub fn set_linger(&self, linger: Option<Duration>) -> io::Result<()> {
        self.0.set_linger(linger)
    }

    /// 获取这个套接字的 `SO_LINGER` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`TcpStream::set_linger`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(tcp_linger)]
    ///
    /// use std::net::TcpStream;
    /// use std::time::Duration;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.set_linger(Some(Duration::from_secs(0))).expect("set_linger should succeed");
    /// assert_eq!(stream.linger().unwrap(), Some(Duration::from_secs(0)));
    /// ```
    #[unstable(feature = "tcp_linger", issue = "88494")]
    pub fn linger(&self) -> io::Result<Option<Duration>> {
        self.0.linger()
    }

    /// 设置这个套接字的 `SO_KEEPALIVE` 选项的值。
    ///
    /// 如果设置为 `true`，操作系统会在空闲连接上定期发送保活探测
    /// （keepalive probes），以确认远程对方仍然
    /// 可以到达。如果在系统设定的探测次数之后对方仍然没有响应，
    /// 连接就会被认为已经断开，之后的 I/O 调用
    /// 会返回一个错误。
    ///
    /// 这对于在长期存活的连接上检测已经死掉的对方很有用，这种连接上
    /// 不会交换应用层的流量，例如数据库或 SSH
    /// 连接。
    ///
    /// 这个方法不会改变保活探测的时间和频率。要改变这些，
    /// 请参阅 [`TcpStream::set_keepalive_idle_time`]、[`TcpStream::set_keepalive_interval`] 和
    /// [`TcpStream::set_keepalive_retries`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(tcp_keepalive)]
    ///
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.set_keepalive(true).expect("set_keepalive should succeed");
    /// ```
    #[unstable(feature = "tcp_keepalive", issue = "155889")]
    pub fn set_keepalive(&self, keepalive: bool) -> io::Result<()> {
        self.0.set_keepalive(keepalive)
    }

    /// 获取这个套接字的 `SO_KEEPALIVE` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`TcpStream::set_keepalive`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(tcp_keepalive)]
    ///
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.set_keepalive(true).expect("set_keepalive should succeed");
    /// assert_eq!(stream.keepalive().unwrap_or(false), true);
    /// ```
    #[unstable(feature = "tcp_keepalive", issue = "155889")]
    pub fn keepalive(&self) -> io::Result<bool> {
        self.0.keepalive()
    }

    /// 设置这个套接字在开始发送保活探测（keepalive）之前的空闲时间。
    ///
    /// 更多信息请参阅 [`TcpStream::set_keepalive`]。只有启用了保活探测，
    /// 它才会生效。
    ///
    /// 这个值会向下舍入到平台支持的粒度，最小值
    /// 为平台支持的最小值。如果这个值太大，这个方法会
    /// 返回一个错误。如果这个值为零，这个方法可能会产生一个 OS 错误，也可能会设置一个
    /// 平台特有的值（例如系统默认值）。
    ///
    /// 在不支持这个功能的平台上，这会返回一个 `ErrorKind::Unsupported` 错误。
    ///
    /// 对于 Windows，所需的接口存在于 Windows 10 1709 或以后的版本（发布于
    /// 2017-10-17），或 Windows Server 1709 及以后的版本中。
    #[unstable(feature = "tcp_keepalive_options", issue = "167283")]
    pub fn set_keepalive_idle_time(&self, idle_time: Duration) -> io::Result<()> {
        self.0.set_keepalive_idle_time(idle_time)
    }

    /// 获取这个套接字在开始发送保活探测（keepalive）之前的空闲时间。
    ///
    /// 关于这个选项的更多信息，请参阅 [`TcpStream::set_keepalive`]。
    ///
    /// 在不支持这个功能的平台上，这会返回一个 `ErrorKind::Unsupported` 错误。
    ///
    /// 对于 Windows，所需的接口存在于 Windows 10 1709 或以后的版本（发布于
    /// 2017-10-17），或 Windows Server 1709 及以后的版本中。
    #[unstable(feature = "tcp_keepalive_options", issue = "167283")]
    pub fn keepalive_idle_time(&self) -> io::Result<Duration> {
        self.0.keepalive_idle_time()
    }

    /// 设置这个套接字的保活探测之间的间隔。
    ///
    /// 更多信息请参阅 [`TcpStream::set_keepalive`]。只有启用了保活探测，
    /// 它才会生效。
    ///
    /// 这个值会向下舍入到平台支持的粒度，最小值
    /// 为平台支持的最小值。如果这个值太大，这个方法会
    /// 返回一个错误。如果这个值为零，这个方法可能会产生一个 OS 错误，也可能会设置一个
    /// 平台特有的值（例如系统默认值）。
    ///
    /// 在不支持这个功能的平台上，这会返回一个 `ErrorKind::Unsupported` 错误。
    ///
    /// 对于 Windows，所需的接口存在于 Windows 10 1709 或以后的版本（发布于
    /// 2017-10-17），或 Windows Server 1709 及以后的版本中。
    #[unstable(feature = "tcp_keepalive_options", issue = "167283")]
    pub fn set_keepalive_interval(&self, interval: Duration) -> io::Result<()> {
        self.0.set_keepalive_interval(interval)
    }

    /// 获取这个套接字的保活探测之间的间隔。
    ///
    /// 关于这个选项的更多信息，请参阅 [`TcpStream::set_keepalive`]。
    ///
    /// 在不支持这个功能的平台上，这会返回一个 `ErrorKind::Unsupported` 错误。
    ///
    /// 对于 Windows，所需的接口存在于 Windows 10 1709 或以后的版本（发布于
    /// 2017-10-17），或 Windows Server 1709 及以后的版本中。
    #[unstable(feature = "tcp_keepalive_options", issue = "167283")]
    pub fn keepalive_interval(&self) -> io::Result<Duration> {
        self.0.keepalive_interval()
    }

    /// 设置这个套接字在放弃之前允许的未得到应答的保活探测最大次数。
    ///
    /// 更多信息请参阅 [`TcpStream::set_keepalive`]。只有启用了保活探测，
    /// 它才会生效。
    ///
    /// 如果这个值太大，这个方法会返回一个错误。如果这个值为零，
    /// 这个方法可能会产生一个 OS 错误，也可能会设置一个平台特有的值（例如系统
    /// 默认值）。
    ///
    /// 在不支持这个功能的平台上，这会返回一个 `ErrorKind::Unsupported` 错误。
    ///
    /// 对于 Windows，所需的接口存在于 Windows 10 1703 或以后的版本（发布于
    /// 2017-04-11），或 Windows Server 1709 及以后的版本中。（注意，这比支持间隔或空闲时间的
    /// 版本稍微早一点。）
    #[unstable(feature = "tcp_keepalive_options", issue = "167283")]
    pub fn set_keepalive_retries(&self, retries: u32) -> io::Result<()> {
        self.0.set_keepalive_retries(retries)
    }

    /// 获取这个套接字在放弃之前允许的未得到应答的保活探测（keepalive）最大次数。
    ///
    /// 关于这个选项的更多信息，请参阅 [`TcpStream::set_keepalive`]。
    ///
    /// 在不支持这个功能的平台上，这会返回一个 `ErrorKind::Unsupported` 错误。
    ///
    /// 对于 Windows，所需的接口存在于 Windows 10 1703 或以后的版本（发布于
    /// 2017-04-11），或 Windows Server 1709 及以后的版本中。（注意，这比支持间隔或空闲时间的
    /// 版本稍微早一点。）
    #[unstable(feature = "tcp_keepalive_options", issue = "167283")]
    pub fn keepalive_retries(&self) -> io::Result<u32> {
        self.0.keepalive_retries()
    }

    /// 设置这个套接字的 `TCP_NODELAY` 选项的值。
    ///
    /// 设置之后，这个选项会禁用 Nagle 算法。这意味着
    /// 数据段总是会尽快发送，即使只有
    /// 少量数据也是如此。不设置时，数据会被缓冲起来，直到
    /// 有足够的数据可以发出去，从而避免频繁地发送
    /// 小数据包。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.set_nodelay(true).expect("set_nodelay should succeed");
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn set_nodelay(&self, nodelay: bool) -> io::Result<()> {
        self.0.set_nodelay(nodelay)
    }

    /// 获取这个套接字的 `TCP_NODELAY` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`TcpStream::set_nodelay`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.set_nodelay(true).expect("set_nodelay should succeed");
    /// assert_eq!(stream.nodelay().unwrap_or(false), true);
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn nodelay(&self) -> io::Result<bool> {
        self.0.nodelay()
    }

    /// 设置这个套接字的 `IP_TTL` 选项的值。
    ///
    /// 这个值设置了每个数据包里使用的生存时间（time-to-live，TTL）字段，这些数据包是从
    /// 这个套接字发送的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.set_ttl(100).expect("set_ttl should succeed");
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn set_ttl(&self, ttl: u32) -> io::Result<()> {
        self.0.set_ttl(ttl)
    }

    /// 获取这个套接字的 `IP_TTL` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`TcpStream::set_ttl`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.set_ttl(100).expect("set_ttl should succeed");
    /// assert_eq!(stream.ttl().unwrap_or(0), 100);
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
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("[::1]:12345")
    ///     .expect("Couldn't connect to the server...");
    /// stream.set_hop_limit_v6(88).expect("set_hop_limit_v6 call failed");
    /// ```
    #[unstable(feature = "ipv6_hop_limit", issue = "139166")]
    pub fn set_hop_limit_v6(&self, limit: u8) -> io::Result<()> {
        self.0.set_hop_limit_v6(limit)
    }

    /// 获取这个套接字的 `IPV6_UNICAST_HOPS` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`TcpStream::set_hop_limit_v6`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(ipv6_hop_limit)]
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("[::1]:12345")
    ///     .expect("Couldn't connect to the server...");
    /// stream.set_hop_limit_v6(88).expect("set_hop_limit_v6 call failed");
    /// assert_eq!(stream.hop_limit_v6().unwrap(), 88);
    /// ```
    #[unstable(feature = "ipv6_hop_limit", issue = "139166")]
    pub fn hop_limit_v6(&self) -> io::Result<u8> {
        self.0.hop_limit_v6()
    }

    /// 获取这个套接字的 `SO_ERROR` 选项的值。
    ///
    /// 这会取出底层套接字里存储的错误，同时
    /// 清除这个字段。这对于检查
    /// 调用之间的错误很有用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpStream;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///                        .expect("Couldn't connect to the server...");
    /// stream.take_error().expect("No error was expected...");
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn take_error(&self) -> io::Result<Option<io::Error>> {
        self.0.take_error()
    }

    /// 把这个 TCP 流移入或移出非阻塞模式。
    ///
    /// 这会让 `read`、`write`、`recv` 和 `send` 这些系统操作
    /// 变成非阻塞的，也就是说，调用会立即返回。
    /// 如果 IO 操作成功，就返回 `Ok`，不需要
    /// 再做别的事情。如果 IO 操作无法完成、需要
    /// 重试，就返回一个类型为 [`io::ErrorKind::WouldBlock`] 的
    /// 错误。
    ///
    /// 在大多数 Unix 平台上，调用这个方法相当于调用 `ioctl`
    /// `FIONBIO`。在 Windows 上，调用这个方法相当于调用
    /// `ioctlsocket` `FIONBIO`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 以非阻塞模式从 TCP 流读取字节：
    ///
    /// ```no_run
    /// use std::io::{self, Read};
    /// use std::net::TcpStream;
    ///
    /// let mut stream = TcpStream::connect("127.0.0.1:7878")
    ///     .expect("Couldn't connect to the server...");
    /// stream.set_nonblocking(true).expect("set_nonblocking should succeed");
    ///
    /// # fn wait_for_fd() { unimplemented!() }
    /// let mut buf = vec![];
    /// loop {
    ///     match stream.read_to_end(&mut buf) {
    ///         Ok(_) => break,
    ///         Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
    ///             // wait until network socket is ready, typically implemented
    ///             // via platform-specific APIs such as epoll or IOCP
    ///             wait_for_fd();
    ///         }
    ///         Err(e) => panic!("encountered IO error: {e}"),
    ///     };
    /// };
    /// println!("bytes: {buf:?}");
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
        self.0.set_nonblocking(nonblocking)
    }
}

// In addition to the `impl`s here, `TcpStream` also has `impl`s for
// `AsFd`/`From<OwnedFd>`/`Into<OwnedFd>` and
// `AsRawFd`/`IntoRawFd`/`FromRawFd`, on Unix and WASI, and
// `AsSocket`/`From<OwnedSocket>`/`Into<OwnedSocket>` and
// `AsRawSocket`/`IntoRawSocket`/`FromRawSocket` on Windows.

#[stable(feature = "rust1", since = "1.0.0")]
impl Read for TcpStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }

    fn read_buf(&mut self, buf: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.0.read_buf(buf)
    }

    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        self.0.read_vectored(bufs)
    }

    #[inline]
    fn is_read_vectored(&self) -> bool {
        self.0.is_read_vectored()
    }
}
#[stable(feature = "rust1", since = "1.0.0")]
impl Write for TcpStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.0.write_vectored(bufs)
    }

    #[inline]
    fn is_write_vectored(&self) -> bool {
        self.0.is_write_vectored()
    }

    #[inline]
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
#[stable(feature = "rust1", since = "1.0.0")]
impl Read for &TcpStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }

    fn read_buf(&mut self, buf: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.0.read_buf(buf)
    }

    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        self.0.read_vectored(bufs)
    }

    #[inline]
    fn is_read_vectored(&self) -> bool {
        self.0.is_read_vectored()
    }
}
#[stable(feature = "rust1", since = "1.0.0")]
impl Write for &TcpStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.0.write_vectored(bufs)
    }

    #[inline]
    fn is_write_vectored(&self) -> bool {
        self.0.is_write_vectored()
    }

    #[inline]
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl AsInner<net_imp::TcpStream> for TcpStream {
    #[inline]
    fn as_inner(&self) -> &net_imp::TcpStream {
        &self.0
    }
}

impl FromInner<net_imp::TcpStream> for TcpStream {
    fn from_inner(inner: net_imp::TcpStream) -> TcpStream {
        TcpStream(inner)
    }
}

impl IntoInner<net_imp::TcpStream> for TcpStream {
    fn into_inner(self) -> net_imp::TcpStream {
        self.0
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for TcpStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl TcpListener {
    /// 创建一个新的 `TcpListener`，它会绑定到指定的
    /// 地址。
    ///
    /// 返回的监听器已经可以接受连接了。
    ///
    /// 用端口号 0 绑定会请求操作系统为
    /// 这个监听器分配一个端口。分配到的端口可以通过
    /// [`TcpListener::local_addr`] 方法查询。
    ///
    /// 地址类型可以是任何实现了 [`ToSocketAddrs`] trait 的类型。具体的
    /// 例子请参阅它的文档。
    ///
    /// 如果 `addr` 对应多个地址，就会对每个地址尝试 `bind`，
    /// 直到有一个成功并返回监听器。如果没有任何
    /// 地址成功创建了监听器，那么会返回
    /// 最后一次尝试（最后一个地址）所返回的错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 创建一个绑定到 `127.0.0.1:80` 的 TCP 监听器：
    ///
    /// ```no_run
    /// use std::net::TcpListener;
    ///
    /// let listener = TcpListener::bind("127.0.0.1:80").unwrap();
    /// ```
    ///
    /// 创建一个绑定到 `127.0.0.1:80` 的 TCP 监听器。如果失败了，就创建一个
    /// 绑定到 `127.0.0.1:443` 的 TCP 监听器：
    ///
    /// ```no_run
    /// use std::net::{SocketAddr, TcpListener};
    ///
    /// let addrs = [
    ///     SocketAddr::from(([127, 0, 0, 1], 80)),
    ///     SocketAddr::from(([127, 0, 0, 1], 443)),
    /// ];
    /// let listener = TcpListener::bind(&addrs[..]).unwrap();
    /// ```
    ///
    /// 创建一个 TCP 监听器，绑定到操作系统在
    /// `127.0.0.1` 上分配的端口。
    ///
    /// ```no_run
    /// use std::net::TcpListener;
    ///
    /// let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn bind<A: ToSocketAddrs>(addr: A) -> io::Result<TcpListener> {
        net_imp::TcpListener::bind(addr).map(TcpListener)
    }

    /// 返回这个监听器的本地套接字地址。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener};
    ///
    /// let listener = TcpListener::bind("127.0.0.1:8080").unwrap();
    /// assert_eq!(listener.local_addr().unwrap(),
    ///            SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 8080)));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.0.socket_addr()
    }

    /// 创建一个新的、独立持有的底层套接字句柄。
    ///
    /// 返回的 [`TcpListener`] 指向的是同一个套接字，和这个
    /// 对象引用的是同一个。两个句柄都可以用来接收
    /// 到来的连接，在一个监听器上设置的选项会影响另一个。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpListener;
    ///
    /// let listener = TcpListener::bind("127.0.0.1:8080").unwrap();
    /// let listener_clone = listener.try_clone().unwrap();
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn try_clone(&self) -> io::Result<TcpListener> {
        self.0.duplicate().map(TcpListener)
    }

    /// 从这个监听器接受一个新的到来连接。
    ///
    /// 这个函数会阻塞（停下来等待）调用它的线程，直到有一条新的 TCP 连接
    /// 建立起来。连接建立后，会返回对应的 [`TcpStream`] 和
    /// 远程对方的地址。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数返回的一些错误并不表示
    /// 监听器本身出了问题，使用长期运行的监听器的程序通常
    /// 会希望处理这些错误并继续接受连接，而不是
    /// 把它们当作致命错误。这些错误包括（但不限于）：
    ///
    /// - 只和某一条到来连接有关的错误：这条连接在
    ///   被接受之前就失败了，例如被对方中止的连接
    ///   （[`ConnectionAborted`]）。之后的调用可能会立即成功。
    /// - 因为达到了每个进程或整个系统的打开文件
    ///   描述符数量上限而产生的错误。等其他文件描述符
    ///   被关闭之后（通常是在短暂的延迟之后），可以重试这个调用。
    /// - 在接受连接时因为分配内存失败而产生的错误
    ///   （[`OutOfMemory`]）。
    ///
    /// 可能出现哪些错误取决于平台。在 Unix 上，[`Interrupted`]
    /// 错误会在内部重试，而不会被返回。
    ///
    /// [`ConnectionAborted`]: io::ErrorKind::ConnectionAborted
    /// [`OutOfMemory`]: io::ErrorKind::OutOfMemory
    /// [`Interrupted`]: io::ErrorKind::Interrupted
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpListener;
    ///
    /// let listener = TcpListener::bind("127.0.0.1:8080").unwrap();
    /// match listener.accept() {
    ///     Ok((_socket, addr)) => println!("new client: {addr:?}"),
    ///     Err(e) => println!("couldn't get client: {e:?}"),
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn accept(&self) -> io::Result<(TcpStream, SocketAddr)> {
        // On wasm*-unknown-unknown, `TcpStream` is uninhabited (as it's
        // unsupported) and so the `a` variable here is technically unused.
        #[cfg_attr(all(target_family = "wasm", target_os = "unknown"), allow(unused_variables))]
        self.0.accept().map(|(a, b)| (TcpStream(a), b))
    }

    /// 返回一个迭代器，遍历在这个
    /// 监听器上接收到的连接。
    ///
    /// 返回的迭代器永远不会返回 [`None`]，也不会给出
    /// 对方的 [`SocketAddr`] 结构。对它进行迭代相当于
    /// 在循环里调用 [`TcpListener::accept`]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个迭代器给出的每个连接都可能因为和
    /// [`TcpListener::accept`] 相同的原因而失败；详情请参阅它的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::{TcpListener, TcpStream};
    ///
    /// fn handle_connection(stream: TcpStream) {
    ///    //...
    /// }
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let listener = TcpListener::bind("127.0.0.1:80")?;
    ///
    ///     for stream in listener.incoming() {
    ///         match stream {
    ///             Ok(stream) => {
    ///                 handle_connection(stream);
    ///             }
    ///             Err(e) => { /* connection failed */ }
    ///         }
    ///     }
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn incoming(&self) -> Incoming<'_> {
        Incoming { listener: self }
    }

    /// 把它变成一个迭代器，遍历在这个
    /// 监听器上接收到的连接。
    ///
    /// 返回的迭代器永远不会返回 [`None`]，也不会给出
    /// 对方的 [`SocketAddr`] 结构。对它进行迭代相当于
    /// 在循环里调用 [`TcpListener::accept`]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个迭代器给出的每个连接都可能因为和
    /// [`TcpListener::accept`] 相同的原因而失败；详情请参阅它的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(tcplistener_into_incoming)]
    /// use std::net::{TcpListener, TcpStream};
    ///
    /// fn listen_on(port: u16) -> impl Iterator<Item = TcpStream> {
    ///     let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    ///     listener.into_incoming()
    ///         .filter_map(Result::ok) /* Ignore failed connections */
    /// }
    ///
    /// fn main() -> std::io::Result<()> {
    ///     for stream in listen_on(80) {
    ///         /* handle the connection here */
    ///     }
    ///     Ok(())
    /// }
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[unstable(feature = "tcplistener_into_incoming", issue = "88373")]
    pub fn into_incoming(self) -> IntoIncoming {
        IntoIncoming { listener: self }
    }

    /// 设置这个套接字的 `IP_TTL` 选项的值。
    ///
    /// 这个值设置了每个数据包里使用的生存时间（time-to-live，TTL）字段，这些数据包是从
    /// 这个套接字发送的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpListener;
    ///
    /// let listener = TcpListener::bind("127.0.0.1:80").unwrap();
    /// listener.set_ttl(100).expect("set_ttl should succeed");
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn set_ttl(&self, ttl: u32) -> io::Result<()> {
        self.0.set_ttl(ttl)
    }

    /// 获取这个套接字的 `IP_TTL` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`TcpListener::set_ttl`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpListener;
    ///
    /// let listener = TcpListener::bind("127.0.0.1:80").unwrap();
    /// listener.set_ttl(100).expect("set_ttl should succeed");
    /// assert_eq!(listener.ttl().unwrap_or(0), 100);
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
    /// use std::net::TcpListener;
    ///
    /// let listener = TcpListener::bind("[::1]:12345").unwrap();
    /// listener.set_hop_limit_v6(88).expect("set_hop_limit_v6 call failed");
    /// ```
    #[unstable(feature = "ipv6_hop_limit", issue = "139166")]
    pub fn set_hop_limit_v6(&self, limit: u8) -> io::Result<()> {
        self.0.set_hop_limit_v6(limit)
    }

    /// 获取这个套接字的 `IPV6_UNICAST_HOPS` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`TcpListener::set_hop_limit_v6`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(ipv6_hop_limit)]
    /// use std::net::TcpListener;
    ///
    /// let listener = TcpListener::bind("[::1]:12345").unwrap();
    /// listener.set_hop_limit_v6(88).expect("set_hop_limit_v6 call failed");
    /// assert_eq!(listener.hop_limit_v6().unwrap(), 88);
    /// ```
    #[unstable(feature = "ipv6_hop_limit", issue = "139166")]
    pub fn hop_limit_v6(&self) -> io::Result<u8> {
        self.0.hop_limit_v6()
    }

    /// 只允许这个套接字使用 v6。
    ///
    /// ⚠️：这个选项只能在套接字绑定之前设置。
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    #[deprecated(since = "1.16.0", note = "this option can only be set before the socket is bound")]
    pub fn set_only_v6(&self, only_v6: bool) -> io::Result<()> {
        self.0.set_only_v6(only_v6)
    }

    /// 检查这个套接字是否只允许使用 v6。
    ///
    /// ⚠️：这个选项只能在套接字绑定之前设置。
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    #[deprecated(since = "1.16.0", note = "this option can only be set before the socket is bound")]
    pub fn only_v6(&self) -> io::Result<bool> {
        self.0.only_v6()
    }

    /// 获取这个套接字的 `SO_ERROR` 选项的值。
    ///
    /// 这会取出底层套接字里存储的错误，同时
    /// 清除这个字段。这对于检查
    /// 调用之间的错误很有用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::net::TcpListener;
    ///
    /// let listener = TcpListener::bind("127.0.0.1:80").unwrap();
    /// listener.take_error().expect("`take_error` should succeed");
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn take_error(&self) -> io::Result<Option<io::Error>> {
        self.0.take_error()
    }

    /// 把这个 TCP 流移入或移出非阻塞模式。
    ///
    /// 这会让 `accept` 操作变成非阻塞的，
    /// 也就是说，调用会立即返回。如果 IO 操作
    /// 成功，就返回 `Ok`，不需要再做别的事情。如果
    /// IO 操作无法完成、需要重试，就返回一个
    /// 类型为 [`io::ErrorKind::WouldBlock`] 的错误。
    ///
    /// 在大多数 Unix 平台上，调用这个方法相当于调用 `ioctl`
    /// `FIONBIO`。在 Windows 上，调用这个方法相当于调用
    /// `ioctlsocket` `FIONBIO`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 把一个 TCP 监听器绑定到某个地址，监听连接，并以
    /// 非阻塞模式读取字节：
    ///
    /// ```no_run
    /// use std::io;
    /// use std::net::TcpListener;
    ///
    /// let listener = TcpListener::bind("127.0.0.1:7878").unwrap();
    /// listener.set_nonblocking(true).expect("set_nonblocking should succeed");
    ///
    /// # fn wait_for_fd() { unimplemented!() }
    /// # fn handle_connection(stream: std::net::TcpStream) { unimplemented!() }
    /// for stream in listener.incoming() {
    ///     match stream {
    ///         Ok(s) => {
    ///             // do something with the TcpStream
    ///             handle_connection(s);
    ///         }
    ///         Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
    ///             // wait until network socket is ready, typically implemented
    ///             // via platform-specific APIs such as epoll or IOCP
    ///             wait_for_fd();
    ///             continue;
    ///         }
    ///         Err(e) => panic!("encountered IO error: {e}"),
    ///     }
    /// }
    /// ```
    #[stable(feature = "net2_mutators", since = "1.9.0")]
    pub fn set_nonblocking(&self, nonblocking: bool) -> io::Result<()> {
        self.0.set_nonblocking(nonblocking)
    }
}

// In addition to the `impl`s here, `TcpListener` also has `impl`s for
// `AsFd`/`From<OwnedFd>`/`Into<OwnedFd>` and
// `AsRawFd`/`IntoRawFd`/`FromRawFd`, on Unix and WASI, and
// `AsSocket`/`From<OwnedSocket>`/`Into<OwnedSocket>` and
// `AsRawSocket`/`IntoRawSocket`/`FromRawSocket` on Windows.

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> Iterator for Incoming<'a> {
    type Item = io::Result<TcpStream>;
    fn next(&mut self) -> Option<io::Result<TcpStream>> {
        Some(self.listener.accept().map(|p| p.0))
    }
}

#[stable(feature = "tcp_listener_incoming_fused_iterator", since = "1.64.0")]
impl FusedIterator for Incoming<'_> {}

#[unstable(feature = "tcplistener_into_incoming", issue = "88373")]
impl Iterator for IntoIncoming {
    type Item = io::Result<TcpStream>;
    fn next(&mut self) -> Option<io::Result<TcpStream>> {
        Some(self.listener.accept().map(|p| p.0))
    }
}

#[unstable(feature = "tcplistener_into_incoming", issue = "88373")]
impl FusedIterator for IntoIncoming {}

impl AsInner<net_imp::TcpListener> for TcpListener {
    #[inline]
    fn as_inner(&self) -> &net_imp::TcpListener {
        &self.0
    }
}

impl FromInner<net_imp::TcpListener> for TcpListener {
    fn from_inner(inner: net_imp::TcpListener) -> TcpListener {
        TcpListener(inner)
    }
}

impl IntoInner<net_imp::TcpListener> for TcpListener {
    fn into_inner(self) -> net_imp::TcpListener {
        self.0
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for TcpListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
