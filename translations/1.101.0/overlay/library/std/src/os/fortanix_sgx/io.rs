//! SGX 特有的通用 I/O 基本类型的扩展
//!
//! SGX 的文件描述符的行为和 Unix 的文件描述符不同。更多
//! 细节请参阅 [`TryIntoRawFd`] 的说明。
#![unstable(feature = "sgx_platform", issue = "56975")]

use crate::net;
pub use crate::sys::abi::usercalls::raw::Fd as RawFd;
use crate::sys::{self, AsInner, FromInner, IntoInner, TryIntoInner};

/// 一个从底层对象中提取原始 SGX 文件描述符的
/// trait。
#[unstable(feature = "sgx_platform", issue = "56975")]
pub trait AsRawFd {
    /// 提取原始文件描述符。
    ///
    /// 这个方法**不会**把原始文件描述符的所有权
    /// 交给调用者。只保证这个描述符在
    /// 原对象还没有被销毁期间是有效的。
    #[unstable(feature = "sgx_platform", issue = "56975")]
    fn as_raw_fd(&self) -> RawFd;
}

/// 一个 trait，表示能够用原始文件
/// 描述符构造一个对象。
#[unstable(feature = "sgx_platform", issue = "56975")]
pub trait FromRawFd {
    /// 一个关联类型，包含和 `Self` 相关的元数据。
    type Metadata: Default;

    /// 构造一个 `Self` 的新实例，使用给定的原始文件
    /// 描述符和元数据。
    ///
    /// 这个函数通常用来**消耗所有权**，对象是
    /// 指定的文件描述符。这样使用时，返回的对象会
    /// 负责关闭它，时机是这个对象离开
    /// 作用域的时候。
    ///
    /// 不过，并不严格要求消耗所有权。请使用
    /// [`From<OwnedFd>::from`] 实现，它是严格
    /// 消耗所有权的 API。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 传入的 `fd` 必须是一个[拥有的文件描述符][io-safety]；
    /// 特别是，它必须是打开的。
    // FIXME: say something about `metadata`.
    ///
    /// [io-safety]: io#io-safety
    #[unstable(feature = "sgx_platform", issue = "56975")]
    unsafe fn from_raw_fd(fd: RawFd, metadata: Self::Metadata) -> Self;
}

/// 一个 trait，表示能够消耗一个对象并获得
/// 它的原始文件描述符的所有权。
#[unstable(feature = "sgx_platform", issue = "56975")]
pub trait TryIntoRawFd: Sized {
    /// 消耗这个对象，返回底层的原始文件描述符，前提是
    /// 这个对象没有被克隆。
    ///
    /// 这个函数把底层文件描述符的**所有权转移**
    /// 给调用者。调用者就成了这个文件描述符的唯一所有者，
    /// 必须在不再需要这个描述符时关闭它。
    ///
    /// 和其他平台不同，在 SGX 上，文件描述符在一个对象的所有
    /// 克隆之间共享。为了避免竞态条件（几个执行者同时操作，结果取决于谁先谁后），这个函数只
    /// 会在最后一个克隆上调用时返回 `Ok`。
    #[unstable(feature = "sgx_platform", issue = "56975")]
    fn try_into_raw_fd(self) -> Result<RawFd, Self>;
}

impl AsRawFd for net::TcpStream {
    #[inline]
    fn as_raw_fd(&self) -> RawFd {
        *self.as_inner().as_inner().as_inner().as_inner()
    }
}

impl AsRawFd for net::TcpListener {
    #[inline]
    fn as_raw_fd(&self) -> RawFd {
        *self.as_inner().as_inner().as_inner().as_inner()
    }
}

/// `TcpStream` 的元数据。
#[derive(Debug, Clone, Default)]
#[unstable(feature = "sgx_platform", issue = "56975")]
pub struct TcpStreamMetadata {
    /// TCP 流的本地地址
    pub local_addr: Option<String>,
    /// TCP 流的对端地址
    pub peer_addr: Option<String>,
}

impl FromRawFd for net::TcpStream {
    type Metadata = TcpStreamMetadata;

    #[inline]
    unsafe fn from_raw_fd(fd: RawFd, metadata: Self::Metadata) -> net::TcpStream {
        let fd = sys::fd::FileDesc::from_inner(fd);
        let socket = sys::net::Socket::from_inner((fd, metadata.local_addr));
        net::TcpStream::from_inner(sys::net::TcpStream::from_inner((socket, metadata.peer_addr)))
    }
}

/// `TcpListener` 的元数据。
#[derive(Debug, Clone, Default)]
#[unstable(feature = "sgx_platform", issue = "56975")]
pub struct TcpListenerMetadata {
    /// TCP 监听器的本地地址
    pub local_addr: Option<String>,
}

impl FromRawFd for net::TcpListener {
    type Metadata = TcpListenerMetadata;

    #[inline]
    unsafe fn from_raw_fd(fd: RawFd, metadata: Self::Metadata) -> net::TcpListener {
        let fd = sys::fd::FileDesc::from_inner(fd);
        let socket = sys::net::Socket::from_inner((fd, metadata.local_addr));
        net::TcpListener::from_inner(sys::net::TcpListener::from_inner(socket))
    }
}

impl TryIntoRawFd for net::TcpStream {
    #[inline]
    fn try_into_raw_fd(self) -> Result<RawFd, Self> {
        let (socket, peer_addr) = self.into_inner().into_inner();
        match socket.try_into_inner() {
            Ok(fd) => Ok(fd.into_inner()),
            Err(socket) => {
                let sys = sys::net::TcpStream::from_inner((socket, peer_addr));
                Err(net::TcpStream::from_inner(sys))
            }
        }
    }
}

impl TryIntoRawFd for net::TcpListener {
    #[inline]
    fn try_into_raw_fd(self) -> Result<RawFd, Self> {
        match self.into_inner().into_inner().try_into_inner() {
            Ok(fd) => Ok(fd.into_inner()),
            Err(socket) => {
                let sys = sys::net::TcpListener::from_inner(socket);
                Err(net::TcpListener::from_inner(sys))
            }
        }
    }
}
