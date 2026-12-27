//! 拥有（owned）和借用（borrowed）的类 Unix 文件描述符。

#![stable(feature = "io_safety", since = "1.63.0")]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(target_os = "motor")]
use moto_rt::libc;

use super::raw::{AsRawFd, FromRawFd, IntoRawFd, RawFd};
use crate::alloc::Allocator;
#[cfg(not(target_os = "trusty"))]
use crate::fs;
use crate::macros::rustdoc_skip_body;
use crate::marker::PhantomData;
use crate::mem::ManuallyDrop;
#[cfg(not(any(
    all(target_family = "wasm", not(target_os = "emscripten")),
    target_env = "sgx",
    target_os = "trusty",
    target_os = "motor"
)))]
use crate::sys::cvt;
#[cfg(not(target_os = "trusty"))]
use crate::sys::{AsInner, FromInner, IntoInner};
use crate::{fmt, io};

type ValidRawFd = core::num::niche_types::NotAllOnes<RawFd>;

/// 一个借用的文件描述符。
///
/// 它有一个生命周期参数，把它和拥有这个文件
/// 描述符的某个东西的生命周期绑在一起。在这个生命周期内，保证没有人会关闭这个文件
/// 描述符。
///
/// 它使用 `repr(transparent)`，内存表示和宿主（host）的文件
/// 描述符相同，所以在 FFI 中，凡是把文件描述符
/// 当作参数传递（不会被保存，也不会被消耗）的地方都可以使用它，而且它的值永远不会是
/// `-1`。
///
/// 这个类型没有 [`ToOwned`][crate::borrow::ToOwned]
/// 实现。在一个这种类型的变量上调用 `.to_owned()`，实际上是在
/// `&BorrowedFd` 上调用它，并像 `ToOwned` 一直做的那样使用 `Clone::clone()`，对所有
/// 实现了 `Clone` 的类型都是如此。得到的结果是一个在
/// 同一个生命周期下借用的描述符。
///
/// 要得到一个 [`OwnedFd`]，你可以使用 [`BorrowedFd::try_clone_to_owned`]，
/// 但这并非在所有平台上都受支持。
#[derive(Copy, Clone)]
#[repr(transparent)]
#[rustc_nonnull_optimization_guaranteed]
#[stable(feature = "io_safety", since = "1.63.0")]
pub struct BorrowedFd<'fd> {
    fd: ValidRawFd,
    _phantom: PhantomData<&'fd OwnedFd>,
}

/// 一个拥有的文件描述符。
///
/// 它在 drop 时会关闭这个文件描述符。保证不会有别人关闭这个文件
/// 描述符。
///
/// 它使用 `repr(transparent)`，内存表示和宿主（host）的文件
/// 描述符相同，所以在 FFI 中，凡是把文件描述符
/// 当作被消耗的参数传递，或者当作拥有的值返回的地方都可以使用它，而且它永远
/// 不会有 `-1` 这个值。
///
/// 你可以使用 [`AsFd::as_fd`] 来得到一个 [`BorrowedFd`]。
#[repr(transparent)]
#[rustc_nonnull_optimization_guaranteed]
#[stable(feature = "io_safety", since = "1.63.0")]
pub struct OwnedFd {
    fd: ValidRawFd,
}

impl BorrowedFd<'_> {
    /// 返回一个持有给定原始文件描述符的 `BorrowedFd`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `fd` 所指向的资源在这个
    /// 返回的 `BorrowedFd` 存续期间必须保持打开。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果原始文件描述符的值是 `-1`，就会 panic。
    #[inline]
    #[track_caller]
    #[rustc_const_stable(feature = "io_safety", since = "1.63.0")]
    #[stable(feature = "io_safety", since = "1.63.0")]
    pub const unsafe fn borrow_raw(fd: RawFd) -> Self {
        Self { fd: ValidRawFd::new(fd).expect("fd != -1"), _phantom: PhantomData }
    }

    /// 把一个 `BorrowedFd` 转换成指向一个类文件类型的引用。
    ///
    #[cfg_attr(unix, doc = "```")]
    #[cfg_attr(not(unix), doc = "```ignore (needs unix)")]
    /// # #![feature(fd_view)]
    /// # use std::fs::File;
    /// # use std::io;
    /// # use std::os::fd::AsFd;
    /// let meta = io::stdout().as_fd().to_view::<File>().metadata().unwrap();
    /// if meta.is_file() {
    ///     println!("stdout is a regular file");
    /// }
    /// ```
    #[unstable(feature = "fd_view", issue = "160402")]
    pub fn to_view<T>(&self) -> &T
    where
        Self: AsRef<T>,
    {
        self.as_ref()
    }
}

impl OwnedFd {
    /// 创建一个新的 `OwnedFd` 实例，它共享同一个底层文件
    /// 描述符，和已有的 `OwnedFd` 实例一样。
    #[stable(feature = "io_safety", since = "1.63.0")]
    pub fn try_clone(&self) -> io::Result<Self> {
        self.as_fd().try_clone_to_owned()
    }
}

impl BorrowedFd<'_> {
    /// 创建一个新的 `OwnedFd` 实例，它共享同一个底层文件
    /// 描述符，和已有的 `BorrowedFd` 实例一样。
    #[stable(feature = "io_safety", since = "1.63.0")]
    pub fn try_clone_to_owned(&self) -> io::Result<OwnedFd> {
        cfg_select! {
            any(all(target_family = "wasm", not(target_os = "emscripten")), target_os = "trusty") => {
                Err(io::Error::UNSUPPORTED_PLATFORM)
            }
            target_os = "hermit" => {
                let fd = cvt(unsafe { hermit_abi::dup(self.as_raw_fd()) })?;
                Ok(unsafe { OwnedFd::from_raw_fd(fd) })
            }
            target_os = "motor" => {
                let fd = moto_rt::fs::duplicate(self.as_raw_fd())
                    .map_err(crate::sys::map_motor_error)?;
                Ok(unsafe { OwnedFd::from_raw_fd(fd) })
            }
            unix => {
                // We want to atomically duplicate this file descriptor and set the
                // CLOEXEC flag, and currently that's done via F_DUPFD_CLOEXEC. This
                // is a POSIX flag that was added to Linux in 2.6.24.
                #[cfg(not(any(target_os = "espidf", target_os = "vita")))]
                let cmd = libc::F_DUPFD_CLOEXEC;

                // For ESP-IDF, F_DUPFD is used instead, because the CLOEXEC semantics
                // will never be supported, as this is a bare metal framework with
                // no capabilities for multi-process execution. While F_DUPFD is also
                // not supported yet, it might be (currently it returns ENOSYS).
                #[cfg(any(target_os = "espidf", target_os = "vita"))]
                let cmd = libc::F_DUPFD;

                // Avoid using file descriptors below 3 as they are used for stdio
                let fd = cvt(unsafe { libc::fcntl(self.as_raw_fd(), cmd, 3) })?;
                Ok(unsafe { OwnedFd::from_raw_fd(fd) })
            }
            doc => loop {},
        }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsRawFd for BorrowedFd<'_> {
    #[inline]
    fn as_raw_fd(&self) -> RawFd {
        self.fd.as_inner()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsRawFd for OwnedFd {
    #[inline]
    fn as_raw_fd(&self) -> RawFd {
        self.fd.as_inner()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl IntoRawFd for OwnedFd {
    #[inline]
    fn into_raw_fd(self) -> RawFd {
        ManuallyDrop::new(self).fd.as_inner()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl FromRawFd for OwnedFd {
    /// 用给定的原始文件描述符构造一个 `Self` 的新实例。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `fd` 所指向的资源必须是打开的，并且适合接管
    /// [所有权][io-safety]。这个资源必须不需要 `close` 之外的任何清理。
    ///
    /// [io-safety]: io#io-safety
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果原始文件描述符的值是 `-1`，就会 panic。
    #[inline]
    #[track_caller]
    unsafe fn from_raw_fd(fd: RawFd) -> Self {
        Self { fd: ValidRawFd::new(fd).expect("fd != -1") }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl Drop for OwnedFd {
    #[inline]
    #[rustdoc_skip_body]
    fn drop(&mut self) {
        unsafe {
            // Note that errors are ignored when closing a file descriptor. According to POSIX 2024,
            // we can and indeed should retry `close` on `EINTR`
            // (https://pubs.opengroup.org/onlinepubs/9799919799/functions/close.html),
            // but it is not clear yet how well widely-used implementations are conforming with this
            // mandate since older versions of POSIX left the state of the FD after an `EINTR`
            // unspecified. Ignoring errors is "fine" because some of the major Unices (in
            // particular, Linux) do make sure to always close the FD, even when `close()` is
            // interrupted, and the scenario is rare to begin with. If we retried on a
            // not-POSIX-compliant implementation, the consequences could be really bad since we may
            // close the wrong FD. Helpful link to an epic discussion by POSIX workgroup that led to
            // the latest POSIX wording: http://austingroupbugs.net/view.php?id=529
            #[cfg(not(target_os = "hermit"))]
            {
                #[cfg(unix)]
                crate::sys::fs::debug_assert_fd_is_open(self.fd.as_inner());

                let _ = libc::close(self.fd.as_inner());
            }
            #[cfg(target_os = "hermit")]
            let _ = hermit_abi::close(self.fd.as_inner());
        }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl fmt::Debug for BorrowedFd<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BorrowedFd").field("fd", &self.fd).finish()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl fmt::Debug for OwnedFd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnedFd").field("fd", &self.fd).finish()
    }
}

macro_rules! impl_is_terminal {
    ($($t:ty),*$(,)?) => {$(
        #[stable(feature = "is_terminal", since = "1.70.0")]
        impl io::IsTerminal for $t {
            #[inline]
            fn is_terminal(&self) -> bool {
                crate::sys::io::is_terminal(self)
            }
        }
    )*}
}

impl_is_terminal!(BorrowedFd<'_>, OwnedFd);

/// 一个从底层对象借用文件描述符的 trait。
///
/// 它只在 unix 平台上可用，而且必须先导入才能
/// 调用这个方法。Windows 平台有对应的 `AsHandle` 和
/// `AsSocket` 这组 trait。
#[stable(feature = "io_safety", since = "1.63.0")]
pub trait AsFd {
    /// 借用文件描述符。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```rust,no_run
    /// use std::fs::File;
    /// # use std::io;
    /// # #[cfg(any(unix, target_os = "wasi"))]
    /// # use std::os::fd::{AsFd, BorrowedFd};
    ///
    /// let mut f = File::open("foo.txt")?;
    /// # #[cfg(any(unix, target_os = "wasi"))]
    /// let borrowed_fd: BorrowedFd<'_> = f.as_fd();
    /// # Ok::<(), io::Error>(())
    /// ```
    #[stable(feature = "io_safety", since = "1.63.0")]
    fn as_fd(&self) -> BorrowedFd<'_>;
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<T: AsFd + ?Sized> AsFd for &T {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        T::as_fd(self)
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<T: AsFd + ?Sized> AsFd for &mut T {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        T::as_fd(self)
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsFd for BorrowedFd<'_> {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        *self
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsFd for OwnedFd {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        // Safety: `OwnedFd` and `BorrowedFd` have the same validity
        // invariants, and the `BorrowedFd` is bounded by the lifetime
        // of `&self`.
        unsafe { BorrowedFd::borrow_raw(self.as_raw_fd()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
#[cfg(not(target_os = "trusty"))]
impl AsFd for fs::File {
    #[inline]
    #[rustdoc_skip_body]
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.as_inner().as_fd()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
#[cfg(not(target_os = "trusty"))]
impl From<fs::File> for OwnedFd {
    /// 接管一个 [`File`](fs::File) 的底层文件描述符的所有权。
    #[inline]
    #[rustdoc_skip_body]
    fn from(file: fs::File) -> OwnedFd {
        file.into_inner().into_inner().into_inner()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
#[cfg(not(target_os = "trusty"))]
impl From<OwnedFd> for fs::File {
    /// 返回一个 [`File`](fs::File)，它接管给定的
    /// 文件描述符的所有权。
    #[inline]
    #[rustdoc_skip_body]
    fn from(owned_fd: OwnedFd) -> Self {
        Self::from_inner(FromInner::from_inner(FromInner::from_inner(owned_fd)))
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
#[cfg(not(target_os = "trusty"))]
impl AsFd for crate::net::TcpStream {
    #[inline]
    #[rustdoc_skip_body]
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.as_inner().socket().as_fd()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
#[cfg(not(target_os = "trusty"))]
impl From<crate::net::TcpStream> for OwnedFd {
    /// 接管一个 [`TcpStream`](crate::net::TcpStream) 的套接字文件描述符的所有权。
    #[inline]
    #[rustdoc_skip_body]
    fn from(tcp_stream: crate::net::TcpStream) -> OwnedFd {
        tcp_stream.into_inner().into_socket().into_inner().into_inner()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
#[cfg(not(target_os = "trusty"))]
impl From<OwnedFd> for crate::net::TcpStream {
    #[inline]
    #[rustdoc_skip_body]
    fn from(owned_fd: OwnedFd) -> Self {
        Self::from_inner(FromInner::from_inner(FromInner::from_inner(FromInner::from_inner(
            owned_fd,
        ))))
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
#[cfg(not(target_os = "trusty"))]
impl AsFd for crate::net::TcpListener {
    #[inline]
    #[rustdoc_skip_body]
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.as_inner().socket().as_fd()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
#[cfg(not(target_os = "trusty"))]
impl From<crate::net::TcpListener> for OwnedFd {
    /// 接管一个 [`TcpListener`](crate::net::TcpListener) 的套接字文件描述符的所有权。
    #[inline]
    #[rustdoc_skip_body]
    fn from(tcp_listener: crate::net::TcpListener) -> OwnedFd {
        tcp_listener.into_inner().into_socket().into_inner().into_inner()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
#[cfg(not(target_os = "trusty"))]
impl From<OwnedFd> for crate::net::TcpListener {
    #[inline]
    #[rustdoc_skip_body]
    fn from(owned_fd: OwnedFd) -> Self {
        Self::from_inner(FromInner::from_inner(FromInner::from_inner(FromInner::from_inner(
            owned_fd,
        ))))
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
#[cfg(not(target_os = "trusty"))]
impl AsFd for crate::net::UdpSocket {
    #[inline]
    #[rustdoc_skip_body]
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.as_inner().socket().as_fd()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
#[cfg(not(target_os = "trusty"))]
impl From<crate::net::UdpSocket> for OwnedFd {
    /// 接管一个 [`UdpSocket`](crate::net::UdpSocket) 的文件描述符的所有权。
    #[inline]
    #[rustdoc_skip_body]
    fn from(udp_socket: crate::net::UdpSocket) -> OwnedFd {
        udp_socket.into_inner().into_socket().into_inner().into_inner()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
#[cfg(not(target_os = "trusty"))]
impl From<OwnedFd> for crate::net::UdpSocket {
    #[inline]
    #[rustdoc_skip_body]
    fn from(owned_fd: OwnedFd) -> Self {
        Self::from_inner(FromInner::from_inner(FromInner::from_inner(FromInner::from_inner(
            owned_fd,
        ))))
    }
}

/// 实现从 `BorrowedFd` 到指定类型的 `AsRef<$t>` 转换。
///
/// # <a id="safety"></a>安全要求
///
/// 把 `&BorrowedFd` transmute 成 `&$t` 必须是健全的。
///
/// 这通常意味着：
///
/// - $t 必须是一个包装类型，其中 `BorrowedFd`、`OwnedFd` 或 `RawFd` 是唯一的非 ZST 字段。
///   名义上它还要求 repr(transparent)，但 std 可以作弊，因为我们可以
///   和 rustc 的布局实现细节保持同步。
/// - `&$t` 不能有任何允许关闭文件描述符的方法。
/// - `&$t` 的实现必须容忍实例从任何种类的文件描述符创建出来，而不
///   经过某个专门的构造函数，类似于 `From<OwnedFd>` 是一个空操作（noop）的
///   转换。
pub(crate) macro unsafe_impl_fd_asrefs {
    ($($t:ty),*$(,)?) => {$(
        #[unstable(feature = "fd_view", issue = "160402")]
        #[unstable_feature_bound(fd_view)]
        impl AsRef<$t> for BorrowedFd<'_> {
            #[inline]
            fn as_ref(&self) -> &$t {
                use core::mem;

                // These are neither necessary nor sufficient, but generally
                // a type that implements them is more likely to have the required behavior.
                fn type_check<T: From<OwnedFd> + Into<OwnedFd> + AsFd>() {}

                // sanity check in case layouts change
                const {
                    assert!(mem::size_of::<RawFd>() == mem::size_of::<$t>());
                    assert!(mem::size_of::<RawFd>() == mem::size_of::<BorrowedFd<'_>>());
                }
                type_check::<$t>();
                // SAFETY: See macro-level requirements.
                unsafe { mem::transmute::<&BorrowedFd<'_>, &$t>(self) }
            }
        }
    )*}
}

#[cfg(not(target_os = "trusty"))]
unsafe_impl_fd_asrefs!(
    crate::fs::File,
    crate::net::TcpStream,
    crate::net::TcpListener,
    crate::net::UdpSocket,
);

#[cfg(unix)]
unsafe_impl_fd_asrefs!(io::PipeWriter, io::PipeReader);

#[stable(feature = "asfd_ptrs", since = "1.64.0")]
/// 这个实现让我们可以在 Arc 上实现需要 `AsFd` 的 trait。
/// ```
/// # #[cfg(any(unix, target_os = "wasi"))] mod group_cfg {
/// # #[cfg(target_os = "wasi")]
/// # use std::os::wasi::io::AsFd;
/// # #[cfg(unix)]
/// # use std::os::unix::io::AsFd;
/// use std::net::UdpSocket;
/// use std::sync::Arc;
///
/// trait MyTrait: AsFd {}
/// impl MyTrait for Arc<UdpSocket> {}
/// impl MyTrait for Box<UdpSocket> {}
/// # }
/// ```
impl<T: AsFd + ?Sized> AsFd for crate::sync::Arc<T> {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        (**self).as_fd()
    }
}

#[stable(feature = "asfd_rc", since = "1.69.0")]
impl<T: AsFd + ?Sized> AsFd for crate::rc::Rc<T> {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        (**self).as_fd()
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: AsFd + ?Sized> AsFd for crate::rc::UniqueRc<T> {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        (**self).as_fd()
    }
}

#[stable(feature = "asfd_ptrs", since = "1.64.0")]
impl<T: AsFd + ?Sized, A: Allocator> AsFd for Box<T, A> {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        (**self).as_fd()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsFd for io::Stdin {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        unsafe { BorrowedFd::borrow_raw(0) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<'a> AsFd for io::StdinLock<'a> {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        // SAFETY: user code should not close stdin out from under the standard library
        unsafe { BorrowedFd::borrow_raw(0) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsFd for io::Stdout {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        unsafe { BorrowedFd::borrow_raw(1) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<'a> AsFd for io::StdoutLock<'a> {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        // SAFETY: user code should not close stdout out from under the standard library
        unsafe { BorrowedFd::borrow_raw(1) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsFd for io::Stderr {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        unsafe { BorrowedFd::borrow_raw(2) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<'a> AsFd for io::StderrLock<'a> {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        // SAFETY: user code should not close stderr out from under the standard library
        unsafe { BorrowedFd::borrow_raw(2) }
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
#[cfg(not(target_os = "trusty"))]
impl AsFd for io::PipeReader {
    #[rustdoc_skip_body]
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
#[cfg(not(target_os = "trusty"))]
impl From<io::PipeReader> for OwnedFd {
    #[rustdoc_skip_body]
    fn from(pipe: io::PipeReader) -> Self {
        pipe.0.into_inner()
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
#[cfg(not(target_os = "trusty"))]
impl AsFd for io::PipeWriter {
    #[rustdoc_skip_body]
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.0.as_fd()
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
#[cfg(not(target_os = "trusty"))]
impl From<io::PipeWriter> for OwnedFd {
    #[rustdoc_skip_body]
    fn from(pipe: io::PipeWriter) -> Self {
        pipe.0.into_inner()
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
#[cfg(not(target_os = "trusty"))]
impl From<OwnedFd> for io::PipeReader {
    fn from(owned_fd: OwnedFd) -> Self {
        Self(FromInner::from_inner(owned_fd))
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
#[cfg(not(target_os = "trusty"))]
impl From<OwnedFd> for io::PipeWriter {
    fn from(owned_fd: OwnedFd) -> Self {
        Self(FromInner::from_inner(owned_fd))
    }
}
