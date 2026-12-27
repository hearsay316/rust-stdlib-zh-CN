//! 对通用 I/O 基本类型的 Windows 特有扩展。
//!
//! 就像裸指针一样，原始的 Windows 句柄和套接字指向
//! 生命周期是动态的资源，如果它们比所指向的资源
//! 活得更久，它们就会悬空；如果它们是用无效的值创建的，就可能是伪造的。
//!
//! 这个模块提供三种类型来表示原始句柄和套接字，
//! 它们有不同的所有权属性：原始的（raw）、借用的（borrowed）和拥有的（owned），
//! 这和用来表示指针的类型类似。这些类型反映了 Windows 上 [I/O
//! 安全][io-safety] 的概念。
//!
//! | 类型                   | 类似于 |
//! | ---------------------- | ------------ |
//! | [`RawHandle`]          | `*const _`   |
//! | [`RawSocket`]          | `*const _`   |
//! |                        |              |
//! | [`BorrowedHandle<'a>`] | `&'a _`      |
//! | [`BorrowedSocket<'a>`] | `&'a _`      |
//! |                        |              |
//! | [`OwnedHandle`]        | `Box<_>`     |
//! | [`OwnedSocket`]        | `Box<_>`     |
//!
//! 就像裸指针一样，`RawHandle` 和 `RawSocket` 值是基本类型的值。
//! 而在新代码中，应该认为用它们做 I/O 是不安全的（类似于
//! 对它们解引用）。Rust 并不是一直都有这条指导，所以
//! Rust 生态系统中已有的代码常常没有把 `RawHandle` 和
//! `RawSocket` 的使用标为不安全。
//! 我们鼓励各个库迁移，做法是给 API 加上 `unsafe`，这些 API
//! 会解引用 `RawHandle` 和 `RawSocket` 值，或者
//! 改用 `BorrowedHandle`、`BorrowedSocket`、`OwnedHandle` 或 `OwnedSocket`。
//!
//! 就像引用一样，`BorrowedHandle` 和 `BorrowedSocket` 值和一个
//! 生命周期绑定，以确保它们不会比所指向的资源活得更久。
//! 它们可以安全地使用。`BorrowedHandle` 和 `BorrowedSocket` 值可以
//! 用在能够安全访问任何系统调用的 API 中，除了
//! `CloseHandle`、`closesocket`，或者任何其他会结束
//! 资源的动态生命周期、却不结束
//! 句柄或套接字的生命周期的调用。
//!
//! `BorrowedHandle` 和 `BorrowedSocket` 值可以用在
//! 能够安全访问 `DuplicateHandle` 和 `WSADuplicateSocketW` 以及
//! 相关函数的 API 中，所以实现 `AsHandle`、`AsSocket`、
//! `From<OwnedHandle>` 或 `From<OwnedSocket>` 的类型不应该
//! 假定自己总是对底层对象拥有独占访问。
//!
//! 就像盒子一样，`OwnedHandle` 和 `OwnedSocket` 值在概念上拥有
//! 它们所指向的资源，并在 drop 时释放（关闭）它。
//!
//! 关于 I/O 安全的一般性说明，请参阅 [`io` 模块的文档][io-safety]。
//!
//! [`BorrowedHandle<'a>`]: crate::os::windows::io::BorrowedHandle
//! [`BorrowedSocket<'a>`]: crate::os::windows::io::BorrowedSocket
//! [io-safety]: crate::io#io-safety

#![stable(feature = "rust1", since = "1.0.0")]

mod handle;
mod raw;
mod socket;

#[stable(feature = "io_safety", since = "1.63.0")]
pub use handle::*;
#[stable(feature = "rust1", since = "1.0.0")]
pub use raw::*;
#[stable(feature = "io_safety", since = "1.63.0")]
pub use socket::*;

use crate::io::{self, Stderr, StderrLock, Stdin, StdinLock, Stdout, StdoutLock, Write};
use crate::ptr;
#[cfg(not(doc))]
use crate::sys::c;

#[cfg(test)]
mod tests;

#[unstable(feature = "stdio_swap", issue = "150667", reason = "recently added")]
pub impl(self) trait StdioExt {
    /// 把标准 I/O 的控制台句柄设为 `handle`，如果它是 `None`，就设为 `NULL`。
    /// 原来的句柄（如果有的话）不会被关闭，也就是说它被泄漏了，因为
    /// 控制台句柄是共享的全局资源。
    ///
    /// Rust 的 std::io 写缓冲区（如果有的话）会被刷新，但其他运行时
    /// （例如 C 的 stdio）或者获取了这个文件句柄的副本的库
    /// 不会知道这个改变。
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// #![feature(stdio_swap)]
    /// use std::io::{self, Read, Write};
    /// use std::os::windows::io::StdioExt;
    ///
    /// fn main() -> io::Result<()> {
    ///    let (reader, mut writer) = io::pipe()?;
    ///    let mut stdin = io::stdin();
    ///    stdin.set_handle(Some(reader))?;
    ///    writer.write_all(b"Hello, world!")?;
    ///    let mut buffer = vec![0; 13];
    ///    assert_eq!(stdin.read(&mut buffer)?, 13);
    ///    assert_eq!(&buffer, b"Hello, world!");
    ///    Ok(())
    /// }
    /// ```
    fn set_handle<T: Into<OwnedHandle>>(&mut self, handle: Option<T>) -> io::Result<()>;

    /// 把标准 I/O 的控制台句柄设为 `replace_with`。返回原来的句柄，
    /// 如果它原来是 `NULL`，就返回 `None`。
    ///
    /// 返回的句柄是一个 `BorrowedHandle<'static>`，因为控制台句柄是共享的全局资源，
    /// 可能已经被其他函数或线程获取了。
    /// 只有在你已经确保程序的其他部分没有借用这个句柄的情况下，你才能把它转换成
    /// 一个 `OwnedHandle` 并 drop 它来关闭它。
    ///
    /// 和 `set_handle()` 一样，Rust 的 std::io 写缓冲区（如果有的话）会被刷新。
    fn replace_handle<T: Into<OwnedHandle>>(
        &mut self,
        replace_with: T,
    ) -> io::Result<Option<BorrowedHandle<'static>>>;

    /// 把标准 I/O 的控制台句柄设为 `NULL`，并返回原来的句柄
    ///
    /// 更多细节请参阅 [`set_handle()`]。
    ///
    /// [`set_handle()`]: StdioExt::set_handle
    fn take_handle(&mut self) -> io::Result<Option<BorrowedHandle<'static>>>;
}

macro io_ext_impl($stdio_ty:ty, $stdio_lock_ty:ty, $handle:path, $writer:literal) {
    #[unstable(feature = "stdio_swap", issue = "150667", reason = "recently added")]
    impl StdioExt for $stdio_ty {
        fn set_handle<T: Into<OwnedHandle>>(&mut self, handle: Option<T>) -> io::Result<()> {
            self.lock().set_handle(handle)
        }

        fn replace_handle<T: Into<OwnedHandle>>(
            &mut self,
            replace_with: T,
        ) -> io::Result<Option<BorrowedHandle<'static>>> {
            self.lock().replace_handle(replace_with)
        }

        fn take_handle(&mut self) -> io::Result<Option<BorrowedHandle<'static>>> {
            self.lock().take_handle()
        }
    }

    #[unstable(feature = "stdio_swap", issue = "150667", reason = "recently added")]
    impl StdioExt for $stdio_lock_ty {
        fn set_handle<T: Into<OwnedHandle>>(&mut self, handle: Option<T>) -> io::Result<()> {
            #[cfg($writer)]
            self.flush()?;
            let raw = handle.map(|h| h.into().into_raw_handle()).unwrap_or(ptr::null_mut());
            unsafe { c::SetStdHandle($handle, raw) };
            Ok(())
        }

        fn replace_handle<T: Into<OwnedHandle>>(
            &mut self,
            replace_with: T,
        ) -> io::Result<Option<BorrowedHandle<'static>>> {
            let old = unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) };
            self.set_handle(Some(replace_with))?;
            let handle = if old.as_raw_handle().is_null() { None } else { Some(old) };
            Ok(handle)
        }

        fn take_handle(&mut self) -> io::Result<Option<BorrowedHandle<'static>>> {
            let old = unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) };
            #[cfg($writer)]
            self.flush()?;
            unsafe { c::SetStdHandle($handle, ptr::null_mut()) };
            let handle = if old.as_raw_handle().is_null() { None } else { Some(old) };
            Ok(handle)
        }
    }
}

io_ext_impl!(Stdout, StdoutLock<'_>, c::STD_OUTPUT_HANDLE, true);
io_ext_impl!(Stdin, StdinLock<'_>, c::STD_INPUT_HANDLE, false);
io_ext_impl!(Stderr, StderrLock<'_>, c::STD_ERROR_HANDLE, true);
