//! 对 [`std::net`] 模块中基本类型的 Linux 和 Android 特有 tcp 扩展。
//!
//! [`std::net`]: crate::net

use crate::macros::rustdoc_skip_body;
use crate::sys::AsInner;
#[cfg(target_os = "linux")]
use crate::time::Duration;
use crate::{io, net};

/// 对 [`TcpStream`] 的操作系统特有扩展
///
/// [`TcpStream`]: net::TcpStream
#[stable(feature = "tcp_quickack", since = "1.89.0")]
pub impl(self) trait TcpStreamExt {
    /// 启用或禁用 `TCP_QUICKACK`。
    ///
    /// 这个标志让 Linux 积极地发送 ACK（确认字符），而不是推迟发送。
    /// 在这个套接字上进行更多操作之后，Linux 可能会重置这个标志。
    ///
    /// 更多信息请参阅 [`man 7 tcp`](https://man7.org/linux/man-pages/man7/tcp.7.html) 和
    /// [TCP 延迟确认（delayed acknowledgement）](https://en.wikipedia.org/wiki/TCP_delayed_acknowledgment)，
    /// 了解更多信息。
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
    /// use std::net::TcpStream;
    /// #[cfg(target_os = "linux")]
    /// use std::os::linux::net::TcpStreamExt;
    /// #[cfg(target_os = "android")]
    /// use std::os::android::net::TcpStreamExt;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///         .expect("Couldn't connect to the server...");
    /// stream.set_quickack(true).expect("set_quickack call failed");
    /// ```
    #[stable(feature = "tcp_quickack", since = "1.89.0")]
    fn set_quickack(&self, quickack: bool) -> io::Result<()>;

    /// 获取这个套接字上 `TCP_QUICKACK` 选项的值。
    ///
    /// 关于这个选项的更多信息，请参阅 [`TcpStreamExt::set_quickack`]。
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
    /// use std::net::TcpStream;
    /// #[cfg(target_os = "linux")]
    /// use std::os::linux::net::TcpStreamExt;
    /// #[cfg(target_os = "android")]
    /// use std::os::android::net::TcpStreamExt;
    ///
    /// let stream = TcpStream::connect("127.0.0.1:8080")
    ///         .expect("Couldn't connect to the server...");
    /// stream.set_quickack(true).expect("set_quickack call failed");
    /// assert_eq!(stream.quickack().unwrap_or(false), true);
    /// ```
    #[stable(feature = "tcp_quickack", since = "1.89.0")]
    fn quickack(&self) -> io::Result<bool>;

    /// 配置这个套接字上的 `TCP_DEFER_ACCEPT` 选项。
    ///
    /// 这会推迟接受还没有收到数据的传入连接。
    /// `timeout` 参数指定超时时间的下限。实际的
    /// 延迟可能明显更长或更短。
    ///
    /// 目前，标准库会把这个时长向下取整到整秒，
    /// 上限是 `c_int::MAX` 秒。如果底层 API 变得
    /// 更有表现力，这一点可能会改变。传入 [`Duration::ZERO`] 会禁用这个选项。
    ///
    /// 这个选项用来限制 TCP 为完成一个连接而尝试的
    /// 次数，所以如果需要更多的重传，连接可能会被丢弃。
    ///
    /// 和其他平台上等价的 `SO_ACCEPTFILTER` 选项不同，这个选项
    /// 可以在调用 `listen` 之前或之后设置。
    ///
    /// 更多信息请参阅 [`man 7 tcp`](https://man7.org/linux/man-pages/man7/tcp.7.html)。
    #[unstable(feature = "tcp_deferaccept", issue = "119639")]
    #[cfg(target_os = "linux")]
    fn set_defer_accept(&self, timeout: Duration) -> io::Result<()>;

    /// 获取 `TCP_DEFER_ACCEPT` 选项的接受延迟值。
    ///
    /// 如果这个选项被禁用了，就返回 [`None`]；否则返回一个 [`Some`]，里面是延迟值，
    /// 返回的时长可能和请求的时长不一样，原因是
    /// 取整。
    ///
    /// 关于这个选项的更多信息，请参阅 [`TcpStreamExt::set_defer_accept`]。
    #[unstable(feature = "tcp_deferaccept", issue = "119639")]
    #[cfg(target_os = "linux")]
    fn defer_accept(&self) -> io::Result<Option<Duration>>;
}

#[stable(feature = "tcp_quickack", since = "1.89.0")]
impl TcpStreamExt for net::TcpStream {
    #[rustdoc_skip_body]
    fn set_quickack(&self, quickack: bool) -> io::Result<()> {
        self.as_inner().as_inner().set_quickack(quickack)
    }

    #[rustdoc_skip_body]
    fn quickack(&self) -> io::Result<bool> {
        self.as_inner().as_inner().quickack()
    }

    #[cfg(target_os = "linux")]
    fn set_defer_accept(&self, timeout: Duration) -> io::Result<()> {
        self.as_inner().as_inner().set_defer_accept(timeout)
    }

    #[cfg(target_os = "linux")]
    fn defer_accept(&self) -> io::Result<Option<Duration>> {
        self.as_inner().as_inner().defer_accept()
    }
}
