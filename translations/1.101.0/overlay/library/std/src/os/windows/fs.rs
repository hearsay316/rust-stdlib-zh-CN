//! 对 [`std::fs`] 模块中基本类型的 Windows 特有扩展。
//!
//! [`std::fs`]: crate::fs

#![stable(feature = "rust1", since = "1.0.0")]

use crate::fs::{self, Metadata, OpenOptions, Permissions};
use crate::io::BorrowedCursor;
use crate::macros::rustdoc_skip_body;
use crate::path::Path;
use crate::sys::{AsInner, AsInnerMut, FromInner, IntoInner};
use crate::time::SystemTime;
use crate::{io, sys};

mod dirs;

#[unstable(feature = "fs_home_dirs", issue = "162082")]
pub use dirs::HomeDirsExt;
#[unstable(feature = "fs_media_dirs", issue = "162083")]
pub use dirs::MediaDirsExt;

/// 对 [`fs::File`] 的 Windows 特有扩展。
#[stable(feature = "file_offset", since = "1.15.0")]
pub trait FileExt {
    /// 定位到给定的位置并读取一些字节。
    ///
    /// 返回读取的字节数。
    ///
    /// 这个偏移量是相对于文件开头的，因此
    /// 和当前光标无关。当前的光标**会**受这个
    /// 函数影响，它会被设到读取的末尾。
    ///
    /// 读取超出文件末尾的位置时，总是返回长度
    /// 0\.
    ///
    /// 注意，和 `File::read` 类似，返回的
    /// 字节比要求的少并不算错误。从这样一次较短的读取返回时，文件指针
    /// 仍然会被更新。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// use std::io;
    /// use std::fs::File;
    /// use std::os::windows::prelude::*;
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut file = File::open("foo.txt")?;
    ///     let mut buffer = [0; 10];
    ///
    ///     // Read 10 bytes, starting 72 bytes from the
    ///     // start of the file.
    ///     file.seek_read(&mut buffer[..], 72)?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "file_offset", since = "1.15.0")]
    fn seek_read(&self, buf: &mut [u8], offset: u64) -> io::Result<usize>;

    /// 定位到给定的位置，读取填满 `buf` 所需要的确切字节数。
    ///
    /// 这个偏移量是相对于文件开头的，因此
    /// 和当前光标无关。当前的光标**会**受这个
    /// 函数影响，它会被设到读取的末尾。
    ///
    /// 和 [`io::Read::read_exact`] 类似，但用的是 [`seek_read`] 而不是 `read`。
    ///
    /// [`seek_read`]: FileExt::seek_read
    ///
    /// # <a id="errors"></a>错误
    ///
    ///
    /// 如果这个函数在完全填满
    /// 缓冲区之前遇到了“文件结束”（end of file），它会返回一个 [`io::ErrorKind::UnexpectedEof`] 类型的错误。
    /// 在这种情况下，`buf` 的内容是未指定的。
    ///
    /// 如果遇到了任何其他的读取错误，这个函数会立即
    /// 返回。在这种情况下，`buf` 的内容是未指定的。
    ///
    /// 如果这个函数返回一个错误，那么它已经读了多少字节是
    /// 未指定的，但它读取的字节数永远不会超过
    /// 完全填满缓冲区所需要的。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// #![feature(seek_read_exact_seek_write_all)]
    ///
    /// use std::io;
    /// use std::fs::File;
    /// use std::os::windows::prelude::*;
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut file = File::open("foo.txt")?;
    ///     let mut buffer = [0; 10];
    ///
    ///     // Read 10 bytes, starting 72 bytes from the
    ///     // start of the file.
    ///     file.seek_read_exact(&mut buffer[..], 72)?;
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "seek_read_exact_seek_write_all", issue = "162868")]
    fn seek_read_exact(&self, mut buf: &mut [u8], mut offset: u64) -> io::Result<()> {
        while !buf.is_empty() {
            match self.seek_read(buf, offset) {
                Ok(0) => break,
                Ok(n) => {
                    buf = &mut buf[n..];
                    offset += n as u64;
                }
                Err(e) => return Err(e),
            }
        }
        if !buf.is_empty() { Err(io::Error::READ_EXACT_EOF) } else { Ok(()) }
    }

    /// 定位到给定的位置，读取一些字节到缓冲区里。
    ///
    /// 这相当于 [`seek_read`](FileExt::seek_read) 方法，只是传给它的
    /// 是一个 [`BorrowedCursor`] 而不是 `&mut [u8]`，以便能和未初始化的缓冲区一起使用。新的
    /// 数据会被追加到 `buf` 已有的内容后面。
    ///
    /// 读取超出文件末尾的位置时，总是会成功，不读取任何字节。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// #![feature(core_io_borrowed_buf)]
    /// #![feature(read_buf_at)]
    ///
    /// use std::io;
    /// use std::io::BorrowedBuf;
    /// use std::fs::File;
    /// use std::mem::MaybeUninit;
    /// use std::os::windows::prelude::*;
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut file = File::open("pi.txt")?;
    ///
    ///     // Read some bytes starting from offset 2
    ///     let mut buf: [MaybeUninit<u8>; 10] = [MaybeUninit::uninit(); 10];
    ///     let mut buf = BorrowedBuf::from(buf.as_mut_slice());
    ///     file.seek_read_buf(buf.unfilled(), 2)?;
    ///
    ///     assert!(buf.filled().starts_with(b"1"));
    ///
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "read_buf_at", issue = "140771")]
    fn seek_read_buf(&self, buf: BorrowedCursor<'_, u8>, offset: u64) -> io::Result<()> {
        io::default_read_buf(|b| self.seek_read(b, offset), buf)
    }

    /// 定位到给定的位置，读取填满 `buf` 所需要的确切字节数。
    ///
    /// 这相当于 [`seek_read_exact`](FileExt::seek_read_exact) 方法，只是
    /// 传给它的是一个 [`BorrowedCursor`] 而不是 `&mut [u8]`，以便能和
    /// 未初始化的缓冲区一起使用。新的数据会被追加到 `buf` 已有的内容后面。
    ///
    /// 读取超出文件末尾的位置时，总是会成功，不读取任何字节。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// #![feature(core_io_borrowed_buf)]
    /// #![feature(seek_read_exact_seek_write_all)]
    ///
    /// use std::io;
    /// use std::io::BorrowedBuf;
    /// use std::fs::File;
    /// use std::mem::MaybeUninit;
    /// use std::os::windows::prelude::*;
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut file = File::open("pi.txt")?;
    ///
    ///     // Read some bytes starting from offset 2
    ///     let mut buf: [MaybeUninit<u8>; 10] = [MaybeUninit::uninit(); 10];
    ///     let mut buf = BorrowedBuf::from(buf.as_mut_slice());
    ///     file.seek_read_buf_exact(buf.unfilled(), 2)?;
    ///
    ///     assert!(buf.filled().starts_with(b"1"));
    ///
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "seek_read_exact_seek_write_all", issue = "162868")]
    fn seek_read_buf_exact(
        &self,
        mut buf: BorrowedCursor<'_, u8>,
        mut offset: u64,
    ) -> io::Result<()> {
        while buf.capacity() > 0 {
            let prev_written = buf.written();
            match self.seek_read_buf(buf.reborrow(), offset) {
                Ok(()) => {}
                Err(e) => return Err(e),
            }
            let n = buf.written() - prev_written;
            offset += n as u64;
            if n == 0 {
                return Err(io::Error::READ_EXACT_EOF);
            }
        }
        Ok(())
    }

    /// 定位到给定的位置并写入一些字节。
    ///
    /// 返回写入的字节数。
    ///
    /// 这个偏移量是相对于文件开头的，因此
    /// 和当前光标无关。当前的光标**会**受这个
    /// 函数影响，它会被设到写入的末尾。
    ///
    /// 如果文件是以追加模式打开的（通过 [`OpenOptions::append`]），这就相当于
    /// `write`：`offset` 会被忽略，`buf` 会被追加到文件末尾。
    ///
    /// 当写入的位置超出了文件末尾时，文件会被相应地
    /// 扩展，中间的那些字节会被设为零。
    ///
    /// 注意，和 `File::write` 类似，返回的
    /// 字节比要求的少并不算错误。从这样一次较短的写入返回时，文件指针
    /// 仍然会被更新。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// use std::fs::File;
    /// use std::os::windows::prelude::*;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut buffer = File::create("foo.txt")?;
    ///
    ///     // Write a byte string starting 72 bytes from
    ///     // the start of the file.
    ///     buffer.seek_write(b"some bytes", 72)?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "file_offset", since = "1.15.0")]
    fn seek_write(&self, buf: &[u8], offset: u64) -> io::Result<usize>;

    /// 定位到给定的位置，尝试写入整个缓冲区。
    ///
    /// 这个偏移量是相对于文件开头的，因此
    /// 和当前光标无关。当前的光标**会**受这个
    /// 函数影响，它会被设到写入的末尾。
    ///
    /// 这个方法会不断地调用 [`seek_write`]，直到没有更多
    /// 数据可写，或者返回了一个非 [`io::ErrorKind::Interrupted`] 类型的
    /// 错误。在整个缓冲区被成功写入或者发生这样的错误之前，这个方法不会
    /// 返回。这个方法产生的第一个
    /// 非 [`io::ErrorKind::Interrupted`] 类型的错误会被
    /// 返回。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数会返回 [`seek_write`] 返回的第一个错误。
    ///
    /// [`seek_write`]: FileExt::seek_write
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// #![feature(seek_read_exact_seek_write_all)]
    ///
    /// use std::fs::File;
    /// use std::os::windows::prelude::*;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut buffer = File::create("foo.txt")?;
    ///
    ///     // Write a byte string starting 72 bytes from
    ///     // the start of the file.
    ///     buffer.seek_write_all(b"some bytes", 72)?;
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "seek_read_exact_seek_write_all", issue = "162868")]
    fn seek_write_all(&self, mut buf: &[u8], mut offset: u64) -> io::Result<()> {
        while !buf.is_empty() {
            match self.seek_write(buf, offset) {
                Ok(0) => {
                    return Err(io::Error::WRITE_ALL_EOF);
                }
                Ok(n) => {
                    buf = &buf[n..];
                    offset += n as u64
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

#[stable(feature = "file_offset", since = "1.15.0")]
impl FileExt for fs::File {
    fn seek_read(&self, buf: &mut [u8], offset: u64) -> io::Result<usize> {
        self.as_inner().read_at(buf, offset)
    }

    fn seek_read_buf(&self, buf: BorrowedCursor<'_, u8>, offset: u64) -> io::Result<()> {
        self.as_inner().read_buf_at(buf, offset)
    }

    fn seek_write(&self, buf: &[u8], offset: u64) -> io::Result<usize> {
        self.as_inner().write_at(buf, offset)
    }
}

/// 对 [`fs::OpenOptions`] 的 Windows 特有扩展。
// WARNING: This trait is not sealed. DON'T add any new methods!
// Add them to OpenOptionsExt2 instead.
#[stable(feature = "open_options_ext", since = "1.10.0")]
pub trait OpenOptionsExt {
    /// 把调用 [`CreateFile`] 时的 `dwDesiredAccess` 参数
    /// 覆盖为指定的值。
    ///
    /// 这会覆盖 `read`、`write` 和 `append` 标志，它们在
    /// `OpenOptions` 结构体上。这个方法提供了对
    /// 读、写和追加数据的权限、属性（例如隐藏
    /// 和系统）以及扩展属性的精细控制。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// use std::fs::OpenOptions;
    /// use std::os::windows::prelude::*;
    ///
    /// // Open without read and write permission, for example if you only need
    /// // to call `stat` on the file
    /// let file = OpenOptions::new().access_mode(0).open("foo.txt");
    /// ```
    ///
    /// [`CreateFile`]: https://docs.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilea
    #[stable(feature = "open_options_ext", since = "1.10.0")]
    fn access_mode(&mut self, access: u32) -> &mut Self;

    /// 把调用 [`CreateFile`] 时的 `dwShareMode` 参数
    /// 覆盖为指定的值。
    ///
    /// 默认情况下，`share_mode` 被设为
    /// `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`。这让
    /// 其他进程可以读取、写入以及删除/重命名同一个文件，
    /// 只要它还开着。移除其中任何标志都会阻止其他
    /// 进程执行相应的操作，直到这个文件的
    /// 句柄被关闭。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// use std::fs::OpenOptions;
    /// use std::os::windows::prelude::*;
    ///
    /// // Do not allow others to read or modify this file while we have it open
    /// // for writing.
    /// let file = OpenOptions::new()
    ///     .write(true)
    ///     .share_mode(0)
    ///     .open("foo.txt");
    /// ```
    ///
    /// [`CreateFile`]: https://docs.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilea
    #[stable(feature = "open_options_ext", since = "1.10.0")]
    fn share_mode(&mut self, val: u32) -> &mut Self;

    /// 给 `dwFileFlags` 参数设置额外的标志，这个参数用于调用
    /// [`CreateFile2`] 时，设为指定的值（或者把它和
    /// `attributes` 和 `security_qos_flags` 组合起来，设置 `dwFlagsAndAttributes`，
    /// 用于 [`CreateFile`]）。
    ///
    /// 自定义标志只能设置标志，不能移除由 Rust 的选项设置的标志。
    /// 这个选项会覆盖之前设置的任何自定义标志。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// # #![allow(unexpected_cfgs)]
    /// use std::fs::OpenOptions;
    /// use std::os::windows::prelude::*;
    ///
    /// # pub const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x04000000;
    ///
    /// let file = OpenOptions::new()
    ///     .create(true)
    ///     .write(true)
    ///     .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
    ///     .open("foo.txt");
    /// ```
    ///
    /// [`CreateFile`]: https://docs.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilea
    /// [`CreateFile2`]: https://docs.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfile2
    #[stable(feature = "open_options_ext", since = "1.10.0")]
    fn custom_flags(&mut self, flags: u32) -> &mut Self;

    /// 把调用 [`CreateFile2`] 时的 `dwFileAttributes` 参数
    /// 设为指定的值（或者把它和 `custom_flags` 以及
    /// `security_qos_flags` 组合起来，设置 `dwFlagsAndAttributes`，用于
    /// [`CreateFile`]）。
    ///
    /// 如果因为文件还不存在而创建了一个*新*文件，并且
    /// 指定了 `.create(true)` 或 `.create_new(true)`，这个新文件会
    /// 赋予通过 `.attributes()` 声明的属性。
    ///
    /// 如果用 `.create(true).truncate(true)` 打开一个*已存在的*文件，它
    /// 原有的属性会被保留，并与通过
    /// `.attributes()` 声明的属性合并。
    ///
    /// 在所有其他情况下，这些属性会被忽略。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// # #![allow(unexpected_cfgs)]
    /// use std::fs::OpenOptions;
    /// use std::os::windows::prelude::*;
    ///
    /// # pub const FILE_ATTRIBUTE_HIDDEN: u32 = 2;
    ///
    /// let file = OpenOptions::new()
    ///     .write(true)
    ///     .create(true)
    ///     .attributes(FILE_ATTRIBUTE_HIDDEN)
    ///     .open("foo.txt");
    /// ```
    ///
    /// [`CreateFile`]: https://docs.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilea
    /// [`CreateFile2`]: https://docs.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfile2
    #[stable(feature = "open_options_ext", since = "1.10.0")]
    fn attributes(&mut self, val: u32) -> &mut Self;

    /// 把调用 [`CreateFile2`] 时的 `dwSecurityQosFlags` 参数
    /// 设为指定的值（或者把它与 `custom_flags` 和 `attributes`
    /// 组合起来，用来设置 [`CreateFile`] 的 `dwFlagsAndAttributes`）。
    ///
    /// 默认情况下 `security_qos_flags` 没有被设置。打开命名管道
    /// （named pipe，一种让进程之间互相通信的特殊通道）时应该指定它，以便控制服务端进程
    /// 能在多大程度上代替客户端进程行事（即安全模拟级别）。
    ///
    /// 如果不设置 `security_qos_flags`，那么当一个高权限的 Rust 进程允许打开
    /// 用户指定的路径时，恶意程序可以骗它去打开一个命名管道，
    /// 从而获得该进程的提升权限（比普通用户更大的权力）。所以
    /// 可以说，在打开任意路径时也应该设置 `security_qos_flags`。
    /// 不过，这样一来这些位可能会与其他标志冲突，特别是
    /// `FILE_FLAG_OPEN_NO_RECALL`。
    ///
    /// 关于可以取哪些值，请参见 Windows 开发者中心网站上的 [Impersonation Levels]。
    /// 使用这个方法时，`SECURITY_SQOS_PRESENT` 标志
    /// 会被自动设置。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// # #![allow(unexpected_cfgs)]
    /// use std::fs::OpenOptions;
    /// use std::os::windows::prelude::*;
    ///
    /// # pub const SECURITY_IDENTIFICATION: u32 = 0;
    ///
    /// let file = OpenOptions::new()
    ///     .write(true)
    ///     .create(true)
    ///     .security_qos_flags(SECURITY_IDENTIFICATION)
    ///     .open(r"\\.\pipe\MyPipe");
    /// ```
    ///
    /// [`CreateFile`]: https://docs.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilea
    /// [`CreateFile2`]: https://docs.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfile2
    /// [Impersonation Levels]:
    ///     https://docs.microsoft.com/en-us/windows/win32/api/winnt/ne-winnt-security_impersonation_level
    #[stable(feature = "open_options_ext", since = "1.10.0")]
    fn security_qos_flags(&mut self, flags: u32) -> &mut Self;
}

#[stable(feature = "open_options_ext", since = "1.10.0")]
impl OpenOptionsExt for OpenOptions {
    #[rustdoc_skip_body]
    fn access_mode(&mut self, access: u32) -> &mut OpenOptions {
        self.as_inner_mut().access_mode(access);
        self
    }

    #[rustdoc_skip_body]
    fn share_mode(&mut self, share: u32) -> &mut OpenOptions {
        self.as_inner_mut().share_mode(share);
        self
    }

    #[rustdoc_skip_body]
    fn custom_flags(&mut self, flags: u32) -> &mut OpenOptions {
        self.as_inner_mut().custom_flags(flags);
        self
    }

    #[rustdoc_skip_body]
    fn attributes(&mut self, attributes: u32) -> &mut OpenOptions {
        self.as_inner_mut().attributes(attributes);
        self
    }

    #[rustdoc_skip_body]
    fn security_qos_flags(&mut self, flags: u32) -> &mut OpenOptions {
        self.as_inner_mut().security_qos_flags(flags);
        self
    }
}

#[unstable(feature = "windows_freeze_file_times", issue = "149715")]
pub impl(self) trait OpenOptionsExt2 {
    /// 如果设置为 `true`，则阻止文件的“最后访问时间”被改变。
    ///
    /// 默认为 `false`。
    #[unstable(feature = "windows_freeze_file_times", issue = "149715")]
    fn freeze_last_access_time(&mut self, freeze: bool) -> &mut Self;

    /// 如果设为 `true`，可以防止文件的“最后写入时间”被改变。
    ///
    /// 默认为 `false`。
    #[unstable(feature = "windows_freeze_file_times", issue = "149715")]
    fn freeze_last_write_time(&mut self, freeze: bool) -> &mut Self;
}

#[unstable(feature = "windows_freeze_file_times", issue = "149715")]
impl OpenOptionsExt2 for OpenOptions {
    #[rustdoc_skip_body]
    fn freeze_last_access_time(&mut self, freeze: bool) -> &mut Self {
        self.as_inner_mut().freeze_last_access_time(freeze);
        self
    }

    #[rustdoc_skip_body]
    fn freeze_last_write_time(&mut self, freeze: bool) -> &mut Self {
        self.as_inner_mut().freeze_last_write_time(freeze);
        self
    }
}

/// 对 [`fs::Permissions`] 的 Windows 特有扩展。这个扩展 trait
/// 提供了额外的工具，用来查看哪些 Windows 文件属性在
/// [`Permissions`] 中被启用了，以及手动在 [`Permissions`] 上设置文件属性。
///
/// 请参阅微软的 [`File Attribute Constants`] 页面，以了解 Windows
/// 文件上定义和存储了哪些文件属性元数据。
///
/// [`Permissions`]: fs::Permissions
/// [`File Attribute Constants`]:
///     https://learn.microsoft.com/en-us/windows/win32/fileio/file-attribute-constants
///
/// # <a id="example"></a>示例
///
#[cfg_attr(windows, doc = "```no_run")]
#[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
/// #![feature(windows_permissions_ext)]
/// use std::fs::Permissions;
/// use std::os::windows::fs::PermissionsExt;
///
/// const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
/// const FILE_ATTRIBUTE_ARCHIVE: u32 = 0x20;
/// let my_file_attr = FILE_ATTRIBUTE_SYSTEM | FILE_ATTRIBUTE_ARCHIVE;
/// let mut permissions = Permissions::from_file_attributes(my_file_attr);
/// assert_eq!(permissions.file_attributes(), my_file_attr);
///
/// const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
/// let new_file_attr = permissions.file_attributes() | FILE_ATTRIBUTE_HIDDEN;
/// permissions.set_file_attributes(new_file_attr);
/// assert_eq!(permissions.file_attributes(), new_file_attr);
/// ```
#[unstable(feature = "windows_permissions_ext", issue = "152956")]
pub impl(self) trait PermissionsExt {
    /// 返回文件属性位。
    #[unstable(feature = "windows_permissions_ext", issue = "152956")]
    fn file_attributes(&self) -> u32;

    /// 设置文件属性位。
    #[unstable(feature = "windows_permissions_ext", issue = "152956")]
    fn set_file_attributes(&mut self, mask: u32);

    /// 用给定的文件属性位创建一个新实例。
    #[unstable(feature = "windows_permissions_ext", issue = "152956")]
    fn from_file_attributes(mask: u32) -> Self;
}

#[unstable(feature = "windows_permissions_ext", issue = "152956")]
impl PermissionsExt for fs::Permissions {
    #[rustdoc_skip_body]
    fn file_attributes(&self) -> u32 {
        self.as_inner().file_attributes()
    }

    fn set_file_attributes(&mut self, mask: u32) {
        *self = Permissions::from_inner(FromInner::from_inner(mask));
    }

    fn from_file_attributes(mask: u32) -> Self {
        Permissions::from_inner(FromInner::from_inner(mask))
    }
}

/// 对 [`fs::Metadata`] 的 Windows 特有扩展。
///
/// 这个 trait 暴露的数据成员对应于
/// [`BY_HANDLE_FILE_INFORMATION`] 结构的成员。
///
/// [`BY_HANDLE_FILE_INFORMATION`]:
///     https://docs.microsoft.com/windows/win32/api/fileapi/ns-fileapi-by_handle_file_information
#[stable(feature = "metadata_ext", since = "1.1.0")]
pub trait MetadataExt {
    /// 返回这个元数据的 `dwFileAttributes` 字段的值。
    ///
    /// 这个字段包含一个文件或目录的文件系统属性信息。
    /// 关于可能的值及其说明，请参阅 Windows 开发人员中心里的
    /// [文件属性常量][File Attribute Constants]。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// use std::io;
    /// use std::fs;
    /// use std::os::windows::prelude::*;
    ///
    /// fn main() -> io::Result<()> {
    ///     let metadata = fs::metadata("foo.txt")?;
    ///     let attributes = metadata.file_attributes();
    ///     Ok(())
    /// }
    /// ```
    ///
    /// [File Attribute Constants]:
    ///     https://docs.microsoft.com/windows/win32/fileio/file-attribute-constants
    #[stable(feature = "metadata_ext", since = "1.1.0")]
    fn file_attributes(&self) -> u32;

    /// 返回这个元数据的 `ftCreationTime` 字段的值。
    ///
    /// 返回的 64 位值相当于一个 [`FILETIME`] 结构，
    /// 它表示自 1601 年 1 月 1 日（UTC）以来经过的
    /// 100 纳秒间隔数。这个结构会自动
    /// 被转换成一个 `u64` 值，因为这是推荐的
    /// 使用方式。
    ///
    /// 如果底层文件系统不支持创建时间，
    /// 返回的值就是 0。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// use std::io;
    /// use std::fs;
    /// use std::os::windows::prelude::*;
    ///
    /// fn main() -> io::Result<()> {
    ///     let metadata = fs::metadata("foo.txt")?;
    ///     let creation_time = metadata.creation_time();
    ///     Ok(())
    /// }
    /// ```
    ///
    /// [`FILETIME`]: https://docs.microsoft.com/windows/win32/api/minwinbase/ns-minwinbase-filetime
    #[stable(feature = "metadata_ext", since = "1.1.0")]
    fn creation_time(&self) -> u64;

    /// 返回这个元数据的 `ftLastAccessTime` 字段的值。
    ///
    /// 返回的 64 位值相当于一个 [`FILETIME`] 结构，
    /// 它表示自 1601 年 1 月 1 日（UTC）以来经过的
    /// 100 纳秒间隔数。这个结构会自动
    /// 被转换成一个 `u64` 值，因为这是推荐的
    /// 使用方式。
    ///
    /// 对于文件，这个值指定了文件最后一次被读取
    /// 或写入的时间。对于目录，这个值指定了目录
    /// 被创建的时间。对于文件和目录，
    /// 指定的日期都是正确的，但时间部分总是被设为
    /// 午夜。
    ///
    /// 如果底层文件系统不支持最后访问时间，
    /// 返回的值就是 0。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// use std::io;
    /// use std::fs;
    /// use std::os::windows::prelude::*;
    ///
    /// fn main() -> io::Result<()> {
    ///     let metadata = fs::metadata("foo.txt")?;
    ///     let last_access_time = metadata.last_access_time();
    ///     Ok(())
    /// }
    /// ```
    ///
    /// [`FILETIME`]: https://docs.microsoft.com/windows/win32/api/minwinbase/ns-minwinbase-filetime
    #[stable(feature = "metadata_ext", since = "1.1.0")]
    fn last_access_time(&self) -> u64;

    /// 返回这个元数据的 `ftLastWriteTime` 字段的值。
    ///
    /// 返回的 64 位值相当于一个 [`FILETIME`] 结构，
    /// 它表示自 1601 年 1 月 1 日（UTC）以来经过的
    /// 100 纳秒间隔数。这个结构会自动
    /// 被转换成一个 `u64` 值，因为这是推荐的
    /// 使用方式。
    ///
    /// 对于文件，这个值指定了文件最后一次被写入
    /// 的时间。对于目录，这个结构指定了目录被
    /// 创建的时间。
    ///
    /// 如果底层文件系统不支持最后写入时间，
    /// 返回的值就是 0。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// use std::io;
    /// use std::fs;
    /// use std::os::windows::prelude::*;
    ///
    /// fn main() -> io::Result<()> {
    ///     let metadata = fs::metadata("foo.txt")?;
    ///     let last_write_time = metadata.last_write_time();
    ///     Ok(())
    /// }
    /// ```
    ///
    /// [`FILETIME`]: https://docs.microsoft.com/windows/win32/api/minwinbase/ns-minwinbase-filetime
    #[stable(feature = "metadata_ext", since = "1.1.0")]
    fn last_write_time(&self) -> u64;

    /// 返回这个元数据的 `nFileSize` 字段的
    /// 值。
    ///
    /// 对于目录，返回的值没有意义。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// use std::io;
    /// use std::fs;
    /// use std::os::windows::prelude::*;
    ///
    /// fn main() -> io::Result<()> {
    ///     let metadata = fs::metadata("foo.txt")?;
    ///     let file_size = metadata.file_size();
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext", since = "1.1.0")]
    fn file_size(&self) -> u64;

    /// 返回这个元数据的 `dwVolumeSerialNumber` 字段
    /// 的值。
    ///
    /// 这会返回 `None`，如果这个 `Metadata` 实例是从
    /// 一次 `DirEntry::metadata` 调用创建的。如果这个 `Metadata` 是用
    /// `fs::metadata` 或 `File::metadata` 创建的，那么这会返回 `Some`。
    #[unstable(feature = "windows_by_handle", issue = "63010")]
    fn volume_serial_number(&self) -> Option<u32>;

    /// 返回这个元数据的 `nNumberOfLinks` 字段
    /// 的值。
    ///
    /// 这会返回 `None`，如果这个 `Metadata` 实例是从
    /// 一次 `DirEntry::metadata` 调用创建的。如果这个 `Metadata` 是用
    /// `fs::metadata` 或 `File::metadata` 创建的，那么这会返回 `Some`。
    #[unstable(feature = "windows_by_handle", issue = "63010")]
    fn number_of_links(&self) -> Option<u32>;

    /// 返回这个元数据的 `nFileIndex` 字段
    /// 的值。
    ///
    /// 这会返回 `None`，如果这个 `Metadata` 实例是从
    /// 一次 `DirEntry::metadata` 调用创建的。如果这个 `Metadata` 是用
    /// `fs::metadata` 或 `File::metadata` 创建的，那么这会返回 `Some`。
    #[unstable(feature = "windows_by_handle", issue = "63010")]
    fn file_index(&self) -> Option<u64>;

    /// 返回这个元数据的 `ChangeTime` 字段的值。
    ///
    /// `ChangeTime` 是文件元数据最后一次被改变的时间，例如
    /// 重命名、属性等。
    ///
    /// 这会返回 `None`，如果 `Metadata` 实例是从一次
    /// `DirEntry::metadata` 调用创建的，或者 `target_vendor` 超出了当前平台
    /// 对这个 API 的支持范围。
    #[unstable(feature = "windows_change_time", issue = "121478")]
    fn change_time(&self) -> Option<u64>;
}

#[stable(feature = "metadata_ext", since = "1.1.0")]
impl MetadataExt for Metadata {
    #[rustdoc_skip_body]
    fn file_attributes(&self) -> u32 {
        self.as_inner().attrs()
    }
    #[rustdoc_skip_body]
    fn creation_time(&self) -> u64 {
        self.as_inner().created_u64()
    }
    #[rustdoc_skip_body]
    fn last_access_time(&self) -> u64 {
        self.as_inner().accessed_u64()
    }
    #[rustdoc_skip_body]
    fn last_write_time(&self) -> u64 {
        self.as_inner().modified_u64()
    }
    #[rustdoc_skip_body]
    fn file_size(&self) -> u64 {
        self.as_inner().size()
    }
    #[rustdoc_skip_body]
    fn volume_serial_number(&self) -> Option<u32> {
        self.as_inner().volume_serial_number()
    }
    #[rustdoc_skip_body]
    fn number_of_links(&self) -> Option<u32> {
        self.as_inner().number_of_links()
    }
    #[rustdoc_skip_body]
    fn file_index(&self) -> Option<u64> {
        self.as_inner().file_index()
    }
    #[rustdoc_skip_body]
    fn change_time(&self) -> Option<u64> {
        self.as_inner().changed_u64()
    }
}

/// 对 [`fs::FileType`] 的 Windows 特有扩展。
///
/// 在 Windows 上，符号链接知道自己是文件还是目录。
#[stable(feature = "windows_file_type_ext", since = "1.64.0")]
pub impl(self) trait FileTypeExt {
    /// 如果这个文件类型是一个同时也是目录的符号链接，就返回 `true`。
    #[stable(feature = "windows_file_type_ext", since = "1.64.0")]
    fn is_symlink_dir(&self) -> bool;
    /// 如果这个文件类型是一个同时也是文件的符号链接，就返回 `true`。
    #[stable(feature = "windows_file_type_ext", since = "1.64.0")]
    fn is_symlink_file(&self) -> bool;
}

#[stable(feature = "windows_file_type_ext", since = "1.64.0")]
impl FileTypeExt for fs::FileType {
    #[rustdoc_skip_body]
    fn is_symlink_dir(&self) -> bool {
        self.as_inner().is_symlink_dir()
    }
    #[rustdoc_skip_body]
    fn is_symlink_file(&self) -> bool {
        self.as_inner().is_symlink_file()
    }
}

/// 对 [`fs::FileTimes`] 的 Windows 特有扩展。
#[stable(feature = "file_set_times", since = "1.75.0")]
pub impl(self) trait FileTimesExt {
    /// 设置一个文件的创建时间。
    #[stable(feature = "file_set_times", since = "1.75.0")]
    fn set_created(self, t: SystemTime) -> Self;
}

#[stable(feature = "file_set_times", since = "1.75.0")]
impl FileTimesExt for fs::FileTimes {
    #[rustdoc_skip_body]
    fn set_created(mut self, t: SystemTime) -> Self {
        self.as_inner_mut().set_created(t.into_inner());
        self
    }
}

/// 在文件系统上创建一个指向非目录文件的新符号链接。
///
/// `link` 路径会成为一个指向 `original`
/// 路径的文件符号链接。
///
/// `original` 路径不应该是一个目录或指向目录的符号链接，
/// 否则这个符号链接会是坏的。对目录请使用 [`symlink_dir`]。
///
/// 这个函数目前对应于 [`CreateSymbolicLinkW`][CreateSymbolicLinkW]。
/// 注意，这一点[将来可能会变][changes]。
///
/// [CreateSymbolicLinkW]: https://docs.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-createsymboliclinkw
/// [changes]: io#platform-specific-behavior
///
/// # <a id="examples"></a>示例
///
#[cfg_attr(windows, doc = "```no_run")]
#[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
/// use std::os::windows::fs;
///
/// fn main() -> std::io::Result<()> {
///     fs::symlink_file("a.txt", "b.txt")?;
///     Ok(())
/// }
/// ```
///
/// # <a id="limitations"></a>限制
///
/// Windows 把创建符号链接当作一项[特权操作][symlink-security]，
/// 因此这个函数很可能会失败，除非用户修改了
/// 他们的系统以允许创建符号链接。用户可以尝试启用开发者
/// 模式、授予 `SeCreateSymbolicLinkPrivilege` 特权，或者以管理员身份
/// 运行这个进程。
///
/// [symlink-security]: https://docs.microsoft.com/en-us/windows/security/threat-protection/security-policy-settings/create-symbolic-links
#[doc(alias = "CreateSymbolicLink", alias = "CreateSymbolicLinkW")]
#[stable(feature = "symlink", since = "1.1.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_symlink_file")]
#[rustdoc_skip_body]
pub fn symlink_file<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
    sys::fs::symlink_inner(original.as_ref(), link.as_ref(), false)
}

/// 在文件系统上创建一个指向目录的新符号链接。
///
/// `link` 路径会成为一个指向 `original`
/// 路径的目录符号链接。
///
/// `original` 路径必须是一个目录或指向目录的符号链接，
/// 否则这个符号链接会是坏的。对其他文件请使用 [`symlink_file`]。
///
/// 这个函数目前对应于 [`CreateSymbolicLinkW`][CreateSymbolicLinkW]。
/// 注意，这一点[将来可能会变][changes]。
///
/// [CreateSymbolicLinkW]: https://docs.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-createsymboliclinkw
/// [changes]: io#platform-specific-behavior
///
/// # <a id="examples"></a>示例
///
#[cfg_attr(windows, doc = "```no_run")]
#[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
/// use std::os::windows::fs;
///
/// fn main() -> std::io::Result<()> {
///     fs::symlink_dir("a", "b")?;
///     Ok(())
/// }
/// ```
///
/// # <a id="limitations"></a>限制
///
/// Windows 把创建符号链接当作一项[特权操作][symlink-security]，
/// 因此这个函数很可能会失败，除非用户修改了
/// 他们的系统以允许创建符号链接。用户可以尝试启用开发者
/// 模式、授予 `SeCreateSymbolicLinkPrivilege` 特权，或者以管理员身份
/// 运行这个进程。
///
/// [symlink-security]: https://docs.microsoft.com/en-us/windows/security/threat-protection/security-policy-settings/create-symbolic-links
#[doc(alias = "CreateSymbolicLink", alias = "CreateSymbolicLinkW")]
#[stable(feature = "symlink", since = "1.1.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_symlink_dir")]
#[rustdoc_skip_body]
pub fn symlink_dir<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
    sys::fs::symlink_inner(original.as_ref(), link.as_ref(), true)
}

/// 创建一个联接点（junction point）。
///
/// `link` 路径会成为一个指向原始路径的目录联接（directory junction）。
/// 如果 `link` 是一个相对路径，那么在创建联接点之前它会被转成绝对路径。
/// `original` 路径必须是一个目录或指向目录的链接，否则这个联接点会是坏的。
///
/// 如果这两个路径中有任何一个不是本地文件路径，这就会失败。
#[unstable(feature = "junction_point", issue = "121709")]
#[rustdoc_skip_body]
pub fn junction_point<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
    sys::fs::junction_point(original.as_ref(), link.as_ref())
}
