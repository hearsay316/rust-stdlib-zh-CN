//! 对通用 I/O 基本类型的 Unix 特有扩展。
//!
//! 就像裸指针一样，原始文件描述符指向
//! 生命周期是动态的资源，如果它们比所指向的资源
//! 活得更久，它们就会悬空；如果它们是用无效的值创建的，就可能是伪造的。
//!
//! 这个模块提供三种类型来表示文件描述符，
//! 它们有不同的所有权属性：原始的（raw）、借用的（borrowed）和拥有的（owned），
//! 这和用来表示指针的类型类似。这些类型反映了 Unix 上 [I/O
//! 安全][io-safety] 的概念。
//!
//! | 类型               | 类似于 |
//! | ------------------ | ------------ |
//! | [`RawFd`]          | `*const _`   |
//! | [`BorrowedFd<'a>`] | `&'a Arc<_>` |
//! | [`OwnedFd`]        | `Arc<_>`     |
//!
//! 就像裸指针一样，`RawFd` 值是基本类型的值。而在新代码中，
//! 应该认为用它们做 I/O 是不安全的（类似于对它们解引用）。
//! Rust 并不是一直都有这条指导，所以 Rust 生态系统中已有的代码
//! 常常没有把 `RawFd` 的使用标为不安全。
//! 我们鼓励各个库迁移，
//! 做法是给解引用 `RawFd` 值的 API 加上 `unsafe`，或者
//! 改用 `BorrowedFd` 或 `OwnedFd`。
//!
//! 对借用的/拥有的文件描述符使用 `Arc` 可能让人感到意外。Unix 文件描述符
//! 只是对内核内部对象（称为“打开文件描述”，open file descriptions）的引用，同一个
//! 打开文件描述可以被多个文件描述符引用（例如使用了 `dup` 的话）。
//! 像文件内偏移量这样的状态，在所有引用同一个
//! 打开文件描述的文件描述符之间是共享的，内核在内部做引用计数，只有在所有引用它的
//! 文件描述符都关闭之后才关闭底层的资源。这就是为什么 `Arc`（而
//! 不是 `Box`）是 Rust 中最接近“拥有的”文件描述符的类比。
//!
//! 就像引用一样，`BorrowedFd` 值和一个生命周期绑定，以确保
//! 它们不会比所指向的资源活得更久。它们可以安全地
//! 使用。`BorrowedFd` 值可以用在能够安全访问
//! 任何系统调用的 API 中，除了以下这些：
//!
//!  - `close`，因为这会结束资源的动态生命周期，
//!    却没有结束文件描述符的生命周期。（等价地说：
//!    一个 `&Arc<_>` 不能被 `drop`。）
//!
//!  - `dup2`/`dup3`，在第二个参数上，因为这个参数
//!    会被关闭并被赋予一个新的资源，这可能会破坏
//!    其他使用那个文件描述符的代码的假设。
//!
//! `BorrowedFd` 值可以用在能够安全访问 `dup` 系统调用的 API 中，所以
//! 处理 `OwnedFd` 的代码不能假定自己对底层打开文件
//! 描述拥有独占访问。（等价地说：`&Arc` 可以用在能够安全访问 `clone` 的 API 中，所以
//! 处理 `Arc` 的代码不能假定引用计数是 1。）
//!
//! `BorrowedFd` 值也可以和 `mmap` 一起使用，因为 `mmap` 使用
//! 传给它的文件描述符的方式和 `dup` 类似，不要求
//! 传给它的 `BorrowedFd` 在产生的
//! 映射的整个生命周期内一直存活。话虽如此，`mmap` 因为其他原因是不安全的：它操作的是裸
//! 指针，而且如果底层的存储被
//! 修改，它可能有未定义行为。修改可能来自其他进程，也可能来自同一个进程，
//! 如果该 API 提供了 `BorrowedFd` 访问的话，因为如前所述，
//! `BorrowedFd` 值可以用在能够安全访问任何
//! 系统调用的 API 中。因此，使用 `mmap` 并对外提供安全 API 的代码必须
//! 承担全部责任，确保安全的 Rust 代码不能通过它
//! 引发未定义行为。
//!
//! 就像 `Arc` 一样，`OwnedFd` 值在概念上拥有对它所指向资源的一个引用，
//! 并在 drop 时（通过调用 `close`）把引用计数减一。
//! 当引用计数降到 0 时，底层的打开文件描述会由
//! 内核释放。
//!
//! 关于 I/O 安全的一般性说明，请参阅 [`io` 模块的文档][io-safety]。
//!
//! ## <a id="procselfmem-and-similar-os-features"></a>`/proc/self/mem` 和类似的操作系统特性
//!
//! 有些平台有一些特殊的文件，例如 `/proc/self/mem`，它们
//! 提供对进程内存的读写访问。这样的读取
//! 和写入发生在 Rust 编译器的控制之外，所以它们不
//! 维护 Rust 的内存安全保证。
//!
//! 这并不意味着所有可能允许打开 `/proc/self/mem`
//! 并从中读取或向其中写入的 API 都必须是 `unsafe`。Rust 的安全保证
//! 只覆盖程序自己能做的事，而不覆盖程序之外的
//! 实体能对它做的事。`/proc/self/mem` 被认为是这样的
//! 外部实体，还有 `/proc/self/fd/*`、调试接口，以及能够物理
//! 接触硬件的人。即使在程序控制着那个外部
//! 实体的情况下也是如此。
//!
//! 如果你想全面地阻止程序伸出手去、
//! 让外部实体反过来侵犯内存安全，就
//! 需要使用*沙盒*（sandboxing），这超出了 `std` 的范围。
//!
//! [`BorrowedFd<'a>`]: crate::os::unix::io::BorrowedFd
//! [io-safety]: crate::io#io-safety

#![stable(feature = "rust1", since = "1.0.0")]

use crate::io::{self, Stderr, StderrLock, Stdin, StdinLock, Stdout, StdoutLock, Write};
use crate::macros::rustdoc_skip_body;
#[stable(feature = "rust1", since = "1.0.0")]
pub use crate::os::fd::*;
#[allow(unused_imports)] // not used on all targets
use crate::sys::cvt;

// Tests for this module
#[cfg(test)]
mod tests;

#[unstable(feature = "stdio_swap", issue = "150667")]
pub impl(self) trait StdioExt {
    /// 把标准 I/O 的文件描述符重定向，使它指向支撑着 `fd` 的那个文件描述。
    ///
    /// Rust 的 std::io 写缓冲区（如果有的话）会被刷新，但其他运行时
    /// （例如 C 的 stdio）或者获取了这个文件描述符的副本的库
    /// 不会知道这个改变。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个功能[目前][currently]是通过以下方式实现的：
    ///
    /// - wasip1 上的 `fd_renumber`
    /// - 大多数 unix 上的 `dup2`
    ///
    /// [currently]: crate::io#platform-specific-behavior
    ///
    #[cfg_attr(target_family = "unix", doc = "```")]
    #[cfg_attr(not(target_family = "unix"), doc = "```ignore (needs unix)")]
    /// #![feature(stdio_swap)]
    /// use std::io::{self, Read, Write};
    /// use std::os::unix::io::StdioExt;
    ///
    /// fn main() -> io::Result<()> {
    ///    let (reader, mut writer) = io::pipe()?;
    ///    let mut stdin = io::stdin();
    ///    stdin.set_fd(reader)?;
    ///    writer.write_all(b"Hello, world!")?;
    ///    let mut buffer = vec![0; 13];
    ///    assert_eq!(stdin.read(&mut buffer)?, 13);
    ///    assert_eq!(&buffer, b"Hello, world!");
    ///    Ok(())
    /// }
    /// ```
    fn set_fd<T: Into<OwnedFd>>(&mut self, fd: T) -> io::Result<()>;

    /// 重定向标准 I/O 的文件描述符，并返回一个新的 `OwnedFd`，
    /// 它背后是原来的文件描述。
    ///
    /// 细节请参阅 [`set_fd()`]。
    ///
    /// [`set_fd()`]: StdioExt::set_fd
    fn replace_fd<T: Into<OwnedFd>>(&mut self, replace_with: T) -> io::Result<OwnedFd>;

    /// 把标准 I/O 的文件描述符重定向到空设备（`/dev/null`），
    /// 并返回一个新的 `OwnedFd`，它背后是原来的文件描述。
    ///
    /// 通过标准 I/O 传递结构化数据的程序，可以在 `main()` 的开头用这个方法
    /// 把这些文件描述符取出来，把它们当作其他 I/O 类型来处理（`File`、`UnixStream` 等），
    /// 应用自定义的缓冲，或者避免程序后面使用标准 I/O 带来的干扰。
    ///
    /// 更多细节请参阅 [`set_fd()`]。
    ///
    /// [`set_fd()`]: StdioExt::set_fd
    fn take_fd(&mut self) -> io::Result<OwnedFd>;
}

macro io_ext_impl($stdio_ty:ty, $stdio_lock_ty:ty, $writer:literal) {
    #[unstable(feature = "stdio_swap", issue = "150667")]
    impl StdioExt for $stdio_ty {
        fn set_fd<T: Into<OwnedFd>>(&mut self, fd: T) -> io::Result<()> {
            self.lock().set_fd(fd)
        }

        fn take_fd(&mut self) -> io::Result<OwnedFd> {
            self.lock().take_fd()
        }

        fn replace_fd<T: Into<OwnedFd>>(&mut self, replace_with: T) -> io::Result<OwnedFd> {
            self.lock().replace_fd(replace_with)
        }
    }

    #[unstable(feature = "stdio_swap", issue = "150667")]
    impl StdioExt for $stdio_lock_ty {
        fn set_fd<T: Into<OwnedFd>>(&mut self, fd: T) -> io::Result<()> {
            #[cfg($writer)]
            self.flush()?;
            replace_stdio_fd(self.as_fd(), fd.into())
        }

        fn take_fd(&mut self) -> io::Result<OwnedFd> {
            let null = null_fd()?;
            let cloned = self.as_fd().try_clone_to_owned()?;
            self.set_fd(null)?;
            Ok(cloned)
        }

        fn replace_fd<T: Into<OwnedFd>>(&mut self, replace_with: T) -> io::Result<OwnedFd> {
            let cloned = self.as_fd().try_clone_to_owned()?;
            self.set_fd(replace_with)?;
            Ok(cloned)
        }
    }
}

io_ext_impl!(Stdout, StdoutLock<'_>, true);
io_ext_impl!(Stdin, StdinLock<'_>, false);
io_ext_impl!(Stderr, StderrLock<'_>, true);

fn null_fd() -> io::Result<OwnedFd> {
    let null_dev = crate::fs::OpenOptions::new().read(true).write(true).open("/dev/null")?;
    Ok(null_dev.into())
}

/// 用 `other` 里的文件描述符替换底层的文件描述符。
/// 不设置 CLOEXEC。
#[rustdoc_skip_body]
fn replace_stdio_fd(this: BorrowedFd<'_>, other: OwnedFd) -> io::Result<()> {
    cfg_select! {
        all(target_os = "wasi", target_env = "p1") => {
            cvt(unsafe { libc::__wasilibc_fd_renumber(other.as_raw_fd(), this.as_raw_fd()) })
                .map(|_| ())
        }
        not(any(
            all(
                target_family = "wasm",
                not(any(target_os = "emscripten", target_os = "wasi", target_os = "web",)),
            ),
            target_os = "hermit",
            target_os = "trusty",
            target_os = "motor"
        )) => cvt(unsafe { libc::dup2(other.as_raw_fd(), this.as_raw_fd()) }).map(|_| ()),
        _ => {
            let _ = (this, other);
            Err(io::Error::UNSUPPORTED_PLATFORM)
        }
    }
}
