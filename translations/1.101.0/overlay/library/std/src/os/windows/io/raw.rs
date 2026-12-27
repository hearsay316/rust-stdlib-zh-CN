//! 对通用 I/O 基本类型的 Windows 特有扩展。

#![stable(feature = "rust1", since = "1.0.0")]

use crate::macros::rustdoc_skip_body;
#[cfg(doc)]
use crate::os::windows::io::{AsHandle, AsSocket};
use crate::os::windows::io::{OwnedHandle, OwnedSocket};
use crate::os::windows::raw;
use crate::sys::{AsInner, FromInner, IntoInner};
use crate::{fs, io, net, ptr, sys};

/// 原始的 HANDLE（句柄）。
#[stable(feature = "rust1", since = "1.0.0")]
pub type RawHandle = raw::HANDLE;

/// 原始的 SOCKET（套接字）。
#[stable(feature = "rust1", since = "1.0.0")]
pub type RawSocket = raw::SOCKET;

/// 提取原始句柄。
#[stable(feature = "rust1", since = "1.0.0")]
pub trait AsRawHandle {
    /// 提取原始句柄。
    ///
    /// 这个函数通常用来**借用**一个拥有的句柄。
    /// 这样使用时，这个方法**不会**把
    /// 原始句柄的所有权交给调用者，而且只
    /// 保证这个句柄在原对象还没有被销毁期间是有效的。
    ///
    /// 这个函数可能返回 null，例如在控制台被分离时对 [`Stdin`]、
    /// [`Stdout`] 或 [`Stderr`] 调用它。
    ///
    /// 不过，并不严格要求借用。请参阅 [`AsHandle::as_handle`]，
    /// 它是一个严格借用句柄的 API。
    ///
    /// [`Stdin`]: io::Stdin
    /// [`Stdout`]: io::Stdout
    /// [`Stderr`]: io::Stderr
    #[stable(feature = "rust1", since = "1.0.0")]
    fn as_raw_handle(&self) -> RawHandle;
}

/// 用原始句柄构造 I/O 对象。
#[stable(feature = "from_raw_os", since = "1.1.0")]
pub trait FromRawHandle {
    /// 用指定的原始句柄构造一个新的 I/O 对象。
    ///
    /// 这个函数通常用来**消耗所有权**，对象是
    /// 给定的句柄，把关闭句柄的责任交给返回的
    /// 对象。这样使用时，返回的对象会
    /// 负责关闭它，时机是这个对象离开
    /// 作用域的时候。
    ///
    /// 不过，并不严格要求消耗所有权。请使用
    /// `From<OwnedHandle>::from` 实现，它是严格
    /// 消耗所有权的 API。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 传入的 `handle` 必须：
    ///   - 是一个[拥有的句柄][io-safety]；特别是，它必须是打开的。
    ///   - 是一个可以用 [`CloseHandle`] 释放的资源的句柄，
    ///     （而不是用 `RegCloseKey` 或其他关闭函数）。
    ///
    /// 注意，这个句柄*可能*具有值 `INVALID_HANDLE_VALUE`（-1），
    /// 它有时是一个有效的句柄值。完整的情况请参阅[这里][here]。
    ///
    /// [`CloseHandle`]: https://docs.microsoft.com/en-us/windows/win32/api/handleapi/nf-handleapi-closehandle
    /// [here]: https://devblogs.microsoft.com/oldnewthing/20040302-00/?p=40443
    /// [io-safety]: io#io-safety
    #[stable(feature = "from_raw_os", since = "1.1.0")]
    unsafe fn from_raw_handle(handle: RawHandle) -> Self;
}

/// 一个 trait，表示能够消耗一个对象并获得
/// 它的原始 `HANDLE` 的所有权。
#[stable(feature = "into_raw_os", since = "1.4.0")]
pub trait IntoRawHandle {
    /// 消耗这个对象，返回底层的原始句柄。
    ///
    /// 这个函数通常用来把底层句柄的**所有权转移**
    /// 给调用者。这样使用时，调用者就成了这个句柄的唯一
    /// 所有者，必须在不再需要它时关闭它。
    ///
    /// 不过，并不严格要求转移所有权。请使用
    /// `Into<OwnedHandle>::into` 实现，它是严格
    /// 转移所有权的 API。
    #[must_use = "losing the raw handle may leak resources"]
    #[stable(feature = "into_raw_os", since = "1.4.0")]
    fn into_raw_handle(self) -> RawHandle;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRawHandle for fs::File {
    #[inline]
    #[rustdoc_skip_body]
    fn as_raw_handle(&self) -> RawHandle {
        self.as_inner().as_raw_handle() as RawHandle
    }
}

#[stable(feature = "asraw_stdio", since = "1.21.0")]
impl AsRawHandle for io::Stdin {
    fn as_raw_handle(&self) -> RawHandle {
        stdio_handle(unsafe { sys::c::GetStdHandle(sys::c::STD_INPUT_HANDLE) as RawHandle })
    }
}

#[stable(feature = "asraw_stdio", since = "1.21.0")]
impl AsRawHandle for io::Stdout {
    fn as_raw_handle(&self) -> RawHandle {
        stdio_handle(unsafe { sys::c::GetStdHandle(sys::c::STD_OUTPUT_HANDLE) as RawHandle })
    }
}

#[stable(feature = "asraw_stdio", since = "1.21.0")]
impl AsRawHandle for io::Stderr {
    fn as_raw_handle(&self) -> RawHandle {
        stdio_handle(unsafe { sys::c::GetStdHandle(sys::c::STD_ERROR_HANDLE) as RawHandle })
    }
}

#[stable(feature = "asraw_stdio_locks", since = "1.35.0")]
impl<'a> AsRawHandle for io::StdinLock<'a> {
    fn as_raw_handle(&self) -> RawHandle {
        stdio_handle(unsafe { sys::c::GetStdHandle(sys::c::STD_INPUT_HANDLE) as RawHandle })
    }
}

#[stable(feature = "asraw_stdio_locks", since = "1.35.0")]
impl<'a> AsRawHandle for io::StdoutLock<'a> {
    fn as_raw_handle(&self) -> RawHandle {
        stdio_handle(unsafe { sys::c::GetStdHandle(sys::c::STD_OUTPUT_HANDLE) as RawHandle })
    }
}

#[stable(feature = "asraw_stdio_locks", since = "1.35.0")]
impl<'a> AsRawHandle for io::StderrLock<'a> {
    fn as_raw_handle(&self) -> RawHandle {
        stdio_handle(unsafe { sys::c::GetStdHandle(sys::c::STD_ERROR_HANDLE) as RawHandle })
    }
}

// Translate a handle returned from `GetStdHandle` into a handle to return to
// the user.
pub(super) fn stdio_handle(raw: RawHandle) -> RawHandle {
    // `GetStdHandle` isn't expected to actually fail, so when it returns
    // `INVALID_HANDLE_VALUE`, it means we were launched from a parent which
    // didn't provide us with stdio handles, such as a parent with a detached
    // console. In that case, return null to the user, which is consistent
    // with what they'd get in the parent, and which avoids the problem that
    // `INVALID_HANDLE_VALUE` aliases the current process handle.
    if raw == sys::c::INVALID_HANDLE_VALUE { ptr::null_mut() } else { raw }
}

#[stable(feature = "from_raw_os", since = "1.1.0")]
impl FromRawHandle for fs::File {
    #[inline]
    #[rustdoc_skip_body]
    unsafe fn from_raw_handle(handle: RawHandle) -> fs::File {
        unsafe {
            let handle = handle as sys::c::HANDLE;
            fs::File::from_inner(sys::fs::File::from_inner(FromInner::from_inner(
                OwnedHandle::from_raw_handle(handle),
            )))
        }
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawHandle for fs::File {
    #[inline]
    #[rustdoc_skip_body]
    fn into_raw_handle(self) -> RawHandle {
        self.into_inner().into_raw_handle() as *mut _
    }
}

/// 提取原始套接字。
#[stable(feature = "rust1", since = "1.0.0")]
pub trait AsRawSocket {
    /// 提取原始套接字。
    ///
    /// 这个函数通常用来**借用**一个拥有的套接字。
    /// 这样使用时，这个方法**不会**把
    /// 原始套接字的所有权交给调用者，而且只
    /// 保证这个套接字在原对象还没有被销毁期间是有效的。
    ///
    /// 不过，并不严格要求借用。请参阅 [`AsSocket::as_socket`]，
    /// 它是一个严格借用套接字的 API。
    #[stable(feature = "rust1", since = "1.0.0")]
    fn as_raw_socket(&self) -> RawSocket;
}

/// 用原始套接字创建 I/O 对象。
#[stable(feature = "from_raw_os", since = "1.1.0")]
pub trait FromRawSocket {
    /// 用指定的原始套接字构造一个新的 I/O 对象。
    ///
    /// 这个函数通常用来**消耗所有权**，对象是
    /// 给定的套接字，把关闭套接字的责任交给返回的
    /// 对象。这样使用时，返回的对象会
    /// 负责关闭它，时机是这个对象离开
    /// 作用域的时候。
    ///
    /// 不过，并不严格要求消耗所有权。请使用
    /// `From<OwnedSocket>::from` 实现，它是严格
    /// 消耗所有权的 API。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 传入的 `socket` 必须：
    ///   - 是一个[拥有的套接字][io-safety]；特别是，它必须是打开的。
    ///   - 是一个可以通过 [`closesocket`] 释放的套接字。
    ///
    /// [`closesocket`]: https://docs.microsoft.com/en-us/windows/win32/api/winsock2/nf-winsock2-closesocket
    /// [io-safety]: io#io-safety
    #[stable(feature = "from_raw_os", since = "1.1.0")]
    unsafe fn from_raw_socket(sock: RawSocket) -> Self;
}

/// 一个 trait，用来表达一种能力：消费一个对象并获得
/// 它的原始 `SOCKET` 的所有权。
#[stable(feature = "into_raw_os", since = "1.4.0")]
pub trait IntoRawSocket {
    /// 消费这个对象，返回底层的原始套接字。
    ///
    /// 这个函数通常用来把底层套接字的**所有权转移**给
    /// 调用者。这样使用时，调用者就是这个套接字的唯一
    /// 所有者，一旦不再需要它，就必须把它关闭。
    ///
    /// 不过，并不严格要求转移所有权。请用一个
    /// `Into<OwnedSocket>::into` 实现，来表示一个严格
    /// 转移所有权的 API。
    #[must_use = "losing the raw socket may leak resources"]
    #[stable(feature = "into_raw_os", since = "1.4.0")]
    fn into_raw_socket(self) -> RawSocket;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRawSocket for net::TcpStream {
    #[inline]
    #[rustdoc_skip_body]
    fn as_raw_socket(&self) -> RawSocket {
        self.as_inner().socket().as_raw_socket()
    }
}
#[stable(feature = "rust1", since = "1.0.0")]
impl AsRawSocket for net::TcpListener {
    #[inline]
    #[rustdoc_skip_body]
    fn as_raw_socket(&self) -> RawSocket {
        self.as_inner().socket().as_raw_socket()
    }
}
#[stable(feature = "rust1", since = "1.0.0")]
impl AsRawSocket for net::UdpSocket {
    #[inline]
    #[rustdoc_skip_body]
    fn as_raw_socket(&self) -> RawSocket {
        self.as_inner().socket().as_raw_socket()
    }
}

#[stable(feature = "from_raw_os", since = "1.1.0")]
impl FromRawSocket for net::TcpStream {
    #[inline]
    #[rustdoc_skip_body]
    unsafe fn from_raw_socket(sock: RawSocket) -> net::TcpStream {
        unsafe {
            let sock = sys::net::Socket::from_inner(OwnedSocket::from_raw_socket(sock));
            net::TcpStream::from_inner(sys::net::TcpStream::from_inner(sock))
        }
    }
}
#[stable(feature = "from_raw_os", since = "1.1.0")]
impl FromRawSocket for net::TcpListener {
    #[inline]
    #[rustdoc_skip_body]
    unsafe fn from_raw_socket(sock: RawSocket) -> net::TcpListener {
        unsafe {
            let sock = sys::net::Socket::from_inner(OwnedSocket::from_raw_socket(sock));
            net::TcpListener::from_inner(sys::net::TcpListener::from_inner(sock))
        }
    }
}
#[stable(feature = "from_raw_os", since = "1.1.0")]
impl FromRawSocket for net::UdpSocket {
    #[inline]
    #[rustdoc_skip_body]
    unsafe fn from_raw_socket(sock: RawSocket) -> net::UdpSocket {
        unsafe {
            let sock = sys::net::Socket::from_inner(OwnedSocket::from_raw_socket(sock));
            net::UdpSocket::from_inner(sys::net::UdpSocket::from_inner(sock))
        }
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawSocket for net::TcpStream {
    #[inline]
    #[rustdoc_skip_body]
    fn into_raw_socket(self) -> RawSocket {
        self.into_inner().into_socket().into_inner().into_raw_socket()
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawSocket for net::TcpListener {
    #[inline]
    #[rustdoc_skip_body]
    fn into_raw_socket(self) -> RawSocket {
        self.into_inner().into_socket().into_inner().into_raw_socket()
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawSocket for net::UdpSocket {
    #[inline]
    #[rustdoc_skip_body]
    fn into_raw_socket(self) -> RawSocket {
        self.into_inner().into_socket().into_inner().into_raw_socket()
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl AsRawHandle for io::PipeReader {
    #[rustdoc_skip_body]
    fn as_raw_handle(&self) -> RawHandle {
        self.0.as_raw_handle()
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl FromRawHandle for io::PipeReader {
    #[rustdoc_skip_body]
    unsafe fn from_raw_handle(raw_handle: RawHandle) -> Self {
        unsafe { Self::from_inner(FromRawHandle::from_raw_handle(raw_handle)) }
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl IntoRawHandle for io::PipeReader {
    #[rustdoc_skip_body]
    fn into_raw_handle(self) -> RawHandle {
        self.0.into_raw_handle()
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl AsRawHandle for io::PipeWriter {
    #[rustdoc_skip_body]
    fn as_raw_handle(&self) -> RawHandle {
        self.0.as_raw_handle()
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl FromRawHandle for io::PipeWriter {
    #[rustdoc_skip_body]
    unsafe fn from_raw_handle(raw_handle: RawHandle) -> Self {
        unsafe { Self::from_inner(FromRawHandle::from_raw_handle(raw_handle)) }
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl IntoRawHandle for io::PipeWriter {
    #[rustdoc_skip_body]
    fn into_raw_handle(self) -> RawHandle {
        self.0.into_raw_handle()
    }
}
