//! 对通用 I/O 基本类型的 SOLID 特有扩展
//!
//! 就像裸指针一样，原始的 SOLID 套接字文件描述符指向
//! 生命周期是动态的资源，如果它们比
//! 所指向的资源活得更久，它们就会悬空；如果它们是用无效的值创建的，就可能是伪造的。
//!
//! 这个模块提供三种类型来表示原始文件描述符，
//! 它们有不同的所有权属性：原始的（raw）、借用的（borrowed）和拥有的（owned），
//! 这和用来表示指针的类型类似：
//!
//! | 类型               | 类似于 |
//! | ------------------ | ------------ |
//! | [`RawFd`]          | `*const _`   |
//! | [`BorrowedFd<'a>`] | `&'a _`      |
//! | [`OwnedFd`]        | `Box<_>`     |
//!
//! 就像裸指针一样，`RawFd` 值是基本类型的值。而在新代码中，
//! 应该认为用它们做 I/O 是不安全的（类似于对它们解引用）。
//! Rust 并不是一直都有这条指导，所以 Rust 生态系统中已有的代码
//! 常常没有把 `RawFd` 的使用标为不安全。等到
//! `io_safety` 特性稳定之后，会鼓励各个库迁移，
//! 做法是给解引用 `RawFd` 值的 API 加上 `unsafe`，或者
//! 改用 `BorrowedFd` 或 `OwnedFd`。
//!
//! 就像引用一样，`BorrowedFd` 值和一个生命周期绑定，以确保
//! 它们不会比所指向的资源活得更久。它们可以安全地
//! 使用。`BorrowedFd` 值可以用在能够安全访问
//! 任何系统调用的 API 中，除了以下这些：
//!
//!  - `close`，因为这会结束资源的动态生命周期，
//!    却没有结束文件描述符的生命周期。
//!
//!  - `dup2`/`dup3`，在第二个参数上，因为这个参数
//!    会被关闭并被赋予一个新的资源，这可能会破坏
//!    其他使用那个文件描述符的代码的假设。
//!
//! `BorrowedFd` 值可以用在能够安全访问 `dup`
//! 系统调用的 API 中，所以实现 `AsFd` 或 `From<OwnedFd>` 的类型不应该
//! 假定自己总是对底层文件
//! 描述符拥有独占访问。
//!
//! 就像盒子一样，`OwnedFd` 值在概念上拥有它所指向的资源，
//! 并在 drop 时释放（关闭）它。
//!
//! [`BorrowedFd<'a>`]: crate::os::solid::io::BorrowedFd

#![unstable(feature = "solid_ext", issue = "none")]

use crate::alloc::Allocator;
use crate::marker::PhantomData;
use crate::mem::ManuallyDrop;
use crate::sys::{AsInner, FromInner, IntoInner};
use crate::{fmt, io, net, sys};

/// 原始文件描述符。
pub type RawFd = i32;

// The max of this is -2, in two's complement. -1 is `SOLID_NET_INVALID_FD`.
type ValidRawFd = core::num::niche_types::NotAllOnes<RawFd>;

/// 一个借用的 SOLID 套接字文件描述符。
///
/// 它有一个生命周期参数，把它和拥有这个套接字的某个东西的
/// 生命周期绑在一起。
///
/// 它使用 `repr(transparent)`，内存表示和宿主（host）的文件
/// 描述符相同，所以在 FFI 中，凡是把套接字当作
/// 参数传递（不会被保存，也不会被消耗）的地方都可以使用它，而且它的值永远不会是
/// `SOLID_NET_INVALID_FD`。
///
/// 这个类型的 `.to_owned()` 实现返回的是另一个 `BorrowedFd`，
/// 而不是一个 `OwnedFd`。它只是对原始
/// 套接字做一次简单的复制，然后这个副本在同一个生命周期下被借用。
#[derive(Copy, Clone)]
#[repr(transparent)]
#[rustc_nonnull_optimization_guaranteed]
pub struct BorrowedFd<'socket> {
    fd: ValidRawFd,
    _phantom: PhantomData<&'socket OwnedFd>,
}

/// 一个拥有的 SOLID 套接字文件描述符。
///
/// 它在 drop 时会关闭这个文件描述符。
///
/// 它使用 `repr(transparent)`，内存表示和宿主（host）的文件
/// 描述符相同，所以在 FFI 中，凡是把套接字当作
/// 参数传递（不会被保存，也不会被消耗）的地方都可以使用它，而且它的值永远不会是
/// `SOLID_NET_INVALID_FD`。
#[repr(transparent)]
#[rustc_nonnull_optimization_guaranteed]
pub struct OwnedFd {
    fd: ValidRawFd,
}

impl BorrowedFd<'_> {
    /// 返回一个持有给定原始文件描述符的 `BorrowedFd`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `fd` 所指向的资源在这个
    /// 返回的 `BorrowedFd` 存续期间必须保持打开，而且它不能具有
    /// `SOLID_NET_INVALID_FD` 这个值。
    #[inline]
    #[track_caller]
    pub const unsafe fn borrow_raw(fd: RawFd) -> Self {
        Self { fd: ValidRawFd::new(fd).expect("fd != -1"), _phantom: PhantomData }
    }
}

impl OwnedFd {
    /// 创建一个新的 `OwnedFd` 实例，它共享同一个底层文件
    /// 描述符，和已有的 `OwnedFd` 实例一样。
    pub fn try_clone(&self) -> io::Result<Self> {
        self.as_fd().try_clone_to_owned()
    }
}

impl BorrowedFd<'_> {
    /// 创建一个新的 `OwnedFd` 实例，它共享同一个底层文件
    /// 描述符，和已有的 `BorrowedFd` 实例一样。
    pub fn try_clone_to_owned(&self) -> io::Result<OwnedFd> {
        let fd = sys::net::cvt(unsafe { crate::sys::abi::sockets::dup(self.as_raw_fd()) })?;
        Ok(unsafe { OwnedFd::from_raw_fd(fd) })
    }
}

impl AsRawFd for BorrowedFd<'_> {
    #[inline]
    fn as_raw_fd(&self) -> RawFd {
        self.fd.as_inner()
    }
}

impl AsRawFd for OwnedFd {
    #[inline]
    fn as_raw_fd(&self) -> RawFd {
        self.fd.as_inner()
    }
}

impl IntoRawFd for OwnedFd {
    #[inline]
    fn into_raw_fd(self) -> RawFd {
        ManuallyDrop::new(self).fd.as_inner()
    }
}

impl FromRawFd for OwnedFd {
    /// 用给定的原始文件描述符构造一个 `Self` 的新实例。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `fd` 所指向的资源必须是打开的，并且适合接管
    /// 所有权。这个资源必须不需要 `close` 之外的任何清理。
    #[inline]
    #[track_caller]
    unsafe fn from_raw_fd(fd: RawFd) -> Self {
        Self { fd: ValidRawFd::new(fd).expect("fd != -1") }
    }
}

impl Drop for OwnedFd {
    #[inline]
    fn drop(&mut self) {
        unsafe { crate::sys::abi::sockets::close(self.fd.as_inner()) };
    }
}

impl fmt::Debug for BorrowedFd<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BorrowedFd").field("fd", &self.fd).finish()
    }
}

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

/// 一个从底层对象借用 SOLID 套接字文件描述符的
/// trait。
pub trait AsFd {
    /// 借用文件描述符。
    fn as_fd(&self) -> BorrowedFd<'_>;
}

impl<T: AsFd> AsFd for &T {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        T::as_fd(self)
    }
}

impl<T: AsFd> AsFd for &mut T {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        T::as_fd(self)
    }
}

impl AsFd for BorrowedFd<'_> {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        *self
    }
}

impl AsFd for OwnedFd {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        // Safety: `OwnedFd` and `BorrowedFd` have the same validity
        // invariants, and the `BorrowedFd` is bounded by the lifetime
        // of `&self`.
        unsafe { BorrowedFd::borrow_raw(self.as_raw_fd()) }
    }
}

macro_rules! impl_owned_fd_traits {
    ($($t:ident)*) => {$(
        impl AsFd for net::$t {
            #[inline]
            fn as_fd(&self) -> BorrowedFd<'_> {
                self.as_inner().socket().as_fd()
            }
        }

        impl From<net::$t> for OwnedFd {
            #[inline]
            fn from(socket: net::$t) -> OwnedFd {
                socket.into_inner().into_socket().into_inner()
            }
        }

        impl From<OwnedFd> for net::$t {
            #[inline]
            fn from(owned_fd: OwnedFd) -> Self {
                Self::from_inner(FromInner::from_inner(FromInner::from_inner(owned_fd)))
            }
        }
    )*};
}
impl_owned_fd_traits! { TcpStream TcpListener UdpSocket }

/// 这个实现让我们可以在 Arc 上实现需要 `AsFd` 的 trait。
#[cfg_attr(target_os = "solid_asp3", doc = "```")]
#[cfg_attr(not(target_os = "solid_asp3"), doc = "```ignore (needs solid)")]
/// # #[cfg(target_os = "solid_asp3")] mod group_cfg {
/// # use std::os::solid::io::AsFd;
/// use std::net::UdpSocket;
/// use std::sync::Arc;
///
/// trait MyTrait: AsFd {}
/// impl MyTrait for Arc<UdpSocket> {}
/// impl MyTrait for Box<UdpSocket> {}
/// # }
/// ```
impl<T: AsFd> AsFd for crate::sync::Arc<T> {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        (**self).as_fd()
    }
}

impl<T: AsFd> AsFd for crate::rc::Rc<T> {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        (**self).as_fd()
    }
}

impl<T: AsFd, A: Allocator> AsFd for Box<T, A> {
    #[inline]
    fn as_fd(&self) -> BorrowedFd<'_> {
        (**self).as_fd()
    }
}

/// 一个从底层对象提取原始 SOLID 套接字文件描述符的
/// trait。
pub trait AsRawFd {
    /// 提取原始文件描述符。
    ///
    /// 这个方法**不会**把原始文件描述符的所有权
    /// 交给调用者。只保证这个描述符在
    /// 原对象还没有被销毁期间是有效的。
    fn as_raw_fd(&self) -> RawFd;
}

/// 一个 trait，表示能够用原始文件
/// 描述符构造一个对象。
pub trait FromRawFd {
    /// 构造一个 `Self` 的新实例，它对应给定的原始文件
    /// 描述符。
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
    ///
    /// [io-safety]: io#io-safety
    unsafe fn from_raw_fd(fd: RawFd) -> Self;
}

/// 一个 trait，表示能够消耗一个对象并获得
/// 它的原始文件描述符。
pub trait IntoRawFd {
    /// 消耗这个对象，返回底层的原始文件描述符。
    ///
    /// 这个函数把底层文件描述符的**所有权转移**
    /// 给调用者。调用者就成了这个文件描述符的唯一所有者，
    /// 必须在不再需要这个描述符时关闭它。
    #[must_use = "losing the raw file descriptor may leak resources"]
    fn into_raw_fd(self) -> RawFd;
}

#[stable(feature = "raw_fd_reflexive_traits", since = "1.48.0")]
impl AsRawFd for RawFd {
    #[inline]
    fn as_raw_fd(&self) -> RawFd {
        *self
    }
}
#[stable(feature = "raw_fd_reflexive_traits", since = "1.48.0")]
impl IntoRawFd for RawFd {
    #[inline]
    fn into_raw_fd(self) -> RawFd {
        self
    }
}
#[stable(feature = "raw_fd_reflexive_traits", since = "1.48.0")]
impl FromRawFd for RawFd {
    #[inline]
    unsafe fn from_raw_fd(fd: RawFd) -> RawFd {
        fd
    }
}

macro_rules! impl_as_raw_fd {
    ($($t:ident)*) => {$(
        #[stable(feature = "rust1", since = "1.0.0")]
        impl AsRawFd for net::$t {
            #[inline]
            fn as_raw_fd(&self) -> RawFd {
                self.as_inner().socket().as_raw_fd()
            }
        }
    )*};
}
impl_as_raw_fd! { TcpStream TcpListener UdpSocket }

macro_rules! impl_from_raw_fd {
    ($($t:ident)*) => {$(
        #[stable(feature = "from_raw_os", since = "1.1.0")]
        impl FromRawFd for net::$t {
            #[inline]
            unsafe fn from_raw_fd(fd: RawFd) -> net::$t {
                let socket = unsafe { sys::net::Socket::from_raw_fd(fd) };
                net::$t::from_inner(sys::net::$t::from_inner(socket))
            }
        }
    )*};
}
impl_from_raw_fd! { TcpStream TcpListener UdpSocket }

macro_rules! impl_into_raw_fd {
    ($($t:ident)*) => {$(
        #[stable(feature = "into_raw_os", since = "1.4.0")]
        impl IntoRawFd for net::$t {
            #[inline]
            fn into_raw_fd(self) -> RawFd {
                self.into_inner().into_socket().into_raw_fd()
            }
        }
    )*};
}
impl_into_raw_fd! { TcpStream TcpListener UdpSocket }
