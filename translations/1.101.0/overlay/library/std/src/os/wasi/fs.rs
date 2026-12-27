//! 对 [`std::fs`] 模块中基本类型的 WASIp1 特有扩展。
//!
//! [`std::fs`]: crate::fs

#![unstable(feature = "wasi_ext", issue = "71213")]

// Used for `File::read` on intra-doc links
#[allow(unused_imports)]
use io::{Read, Write};

#[cfg(target_env = "p1")]
use crate::ffi::OsStr;
use crate::fs::{self, File, OpenOptions};
use crate::io::{self, BorrowedCursor, IoSlice, IoSliceMut};
use crate::macros::rustdoc_skip_body;
#[cfg(target_env = "p1")]
use crate::os::fd::AsRawFd;
use crate::path::Path;
#[cfg(target_env = "p1")]
use crate::sys::err2io;
use crate::sys::{AsInner, AsInnerMut};

/// 对 [`File`] 的 WASI 特有扩展。
pub trait FileExt {
    /// 从给定的偏移量开始读取一些字节。
    ///
    /// 返回读取的字节数。
    ///
    /// 这个偏移量是相对于文件开头的，因此
    /// 和当前光标无关。
    ///
    /// 这个函数不影响文件当前的光标。
    ///
    /// 注意，和 [`File::read`] 类似，返回的
    /// 字节比要求的少并不算错误。
    fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize>;

    /// 从给定的偏移量开始读取一些字节。
    ///
    /// 返回读取的字节数。
    ///
    /// 这个偏移量是相对于文件开头的，因此
    /// 和当前光标无关。
    ///
    /// 这个函数不影响文件当前的光标。
    ///
    /// 注意，和 [`File::read_vectored`] 类似，返回的
    /// 字节比要求的少并不算错误。
    fn read_vectored_at(&self, bufs: &mut [IoSliceMut<'_>], offset: u64) -> io::Result<usize>;

    /// 从给定的偏移量开始读取一些字节到缓冲区里。
    ///
    /// 这相当于 [`read_at`](FileExt::read_at) 方法，只是传给它的
    /// 是一个 [`BorrowedCursor`] 而不是 `&mut [u8]`，以便能和未初始化的缓冲区一起使用。新的
    /// 数据会被追加到 `buf` 已有的内容后面。
    fn read_buf_at(&self, buf: BorrowedCursor<'_, u8>, offset: u64) -> io::Result<()>;

    /// 从给定的偏移量读取填满 `buf` 所需要的确切字节数。
    ///
    /// 这个偏移量是相对于文件开头的，因此
    /// 和当前光标无关。
    ///
    /// 这个函数不影响文件当前的光标。
    ///
    /// 和 [`Read::read_exact`] 类似，但用的是 [`read_at`] 而不是 `read`。
    ///
    /// [`read_at`]: FileExt::read_at
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果这个函数遇到了
    /// [`io::ErrorKind::Interrupted`] 类型的错误，这个错误会被忽略，操作
    /// 会继续进行。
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
    fn read_exact_at(&self, mut buf: &mut [u8], mut offset: u64) -> io::Result<()> {
        while !buf.is_empty() {
            match self.read_at(buf, offset) {
                Ok(0) => break,
                Ok(n) => {
                    let tmp = buf;
                    buf = &mut tmp[n..];
                    offset += n as u64;
                }
                Err(ref e) if e.is_interrupted() => {}
                Err(e) => return Err(e),
            }
        }
        if !buf.is_empty() { Err(io::Error::READ_EXACT_EOF) } else { Ok(()) }
    }

    /// 从给定的偏移量开始写入一些字节。
    ///
    /// 返回写入的字节数。
    ///
    /// 这个偏移量是相对于文件开头的，因此
    /// 和当前光标无关。
    ///
    /// 这个函数不影响文件当前的光标。
    ///
    /// 当写入的位置超出了文件末尾时，文件会被相应地
    /// 扩展，中间的那些字节会被初始化为值 0。
    ///
    /// 注意，和 [`File::write`] 类似，返回的
    /// 字节比要求的少并不算错误。
    fn write_at(&self, buf: &[u8], offset: u64) -> io::Result<usize>;

    /// 从给定的偏移量开始写入一些字节。
    ///
    /// 返回写入的字节数。
    ///
    /// 这个偏移量是相对于文件开头的，因此
    /// 和当前光标无关。
    ///
    /// 这个函数不影响文件当前的光标。
    ///
    /// 当写入的位置超出了文件末尾时，文件会被相应地
    /// 扩展，中间的那些字节会被初始化为值 0。
    ///
    /// 注意，和 [`File::write_vectored`] 类似，返回的
    /// 字节比要求的少并不算错误。
    fn write_vectored_at(&self, bufs: &[IoSlice<'_>], offset: u64) -> io::Result<usize>;

    /// 尝试从给定的偏移量开始写入整个缓冲区。
    ///
    /// 这个偏移量是相对于文件开头的，因此
    /// 和当前光标无关。
    ///
    /// 这个函数不影响文件当前的光标。
    ///
    /// 这个方法会不断地调用 [`write_at`]，直到没有更多
    /// 数据可写，或者返回了一个非 [`io::ErrorKind::Interrupted`] 类型的
    /// 错误。在整个缓冲区被成功写入或者发生这样的错误之前，这个方法不会
    /// 返回。这个方法产生的第一个
    /// 非 [`io::ErrorKind::Interrupted`] 类型的错误会被
    /// 返回。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数会返回第一个
    /// 非 [`io::ErrorKind::Interrupted`] 类型的错误，也就是 [`write_at`] 返回的那个。
    ///
    /// [`write_at`]: FileExt::write_at
    fn write_all_at(&self, mut buf: &[u8], mut offset: u64) -> io::Result<()> {
        while !buf.is_empty() {
            match self.write_at(buf, offset) {
                Ok(0) => {
                    return Err(io::Error::WRITE_ALL_EOF);
                }
                Ok(n) => {
                    buf = &buf[n..];
                    offset += n as u64
                }
                Err(ref e) if e.is_interrupted() => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// 调整和这个文件相关联的标志。
    ///
    /// 这对应于 `fd_fdstat_set_flags` 系统调用。
    #[doc(alias = "fd_fdstat_set_flags")]
    #[cfg(target_env = "p1")]
    fn fdstat_set_flags(&self, flags: u16) -> io::Result<()>;

    /// 调整和这个文件相关联的权限。
    ///
    /// 这对应于 `fd_fdstat_set_rights` 系统调用。
    #[doc(alias = "fd_fdstat_set_rights")]
    #[cfg(target_env = "p1")]
    fn fdstat_set_rights(&self, rights: u64, inheriting: u64) -> io::Result<()>;

    /// 为一个文件描述符提供文件的建议信息（advisory information）。
    ///
    /// 这对应于 `fd_advise` 系统调用。
    #[doc(alias = "fd_advise")]
    #[cfg(target_env = "p1")]
    fn advise(&self, offset: u64, len: u64, advice: u8) -> io::Result<()>;

    /// 强制为一个文件分配空间。
    ///
    /// 这对应于 `fd_allocate` 系统调用。
    #[doc(alias = "fd_allocate")]
    #[cfg(target_env = "p1")]
    fn allocate(&self, offset: u64, len: u64) -> io::Result<()>;

    /// 创建一个目录。
    ///
    /// 这对应于 `path_create_directory` 系统调用。
    #[doc(alias = "path_create_directory")]
    #[cfg(target_env = "p1")]
    fn create_directory<P: AsRef<Path>>(&self, dir: P) -> io::Result<()>;

    /// 删除（unlink）一个文件。
    ///
    /// 这对应于 `path_unlink_file` 系统调用。
    #[doc(alias = "path_unlink_file")]
    #[cfg(target_env = "p1")]
    fn remove_file<P: AsRef<Path>>(&self, path: P) -> io::Result<()>;

    /// 删除一个目录。
    ///
    /// 这对应于 `path_remove_directory` 系统调用。
    #[doc(alias = "path_remove_directory")]
    #[cfg(target_env = "p1")]
    fn remove_directory<P: AsRef<Path>>(&self, path: P) -> io::Result<()>;
}

// FIXME: bind fd_fdstat_get - need to define a custom return type
// FIXME: bind fd_readdir - can't return `ReadDir` since we only have entry name
// FIXME: bind fd_filestat_set_times maybe? - on crates.io for unix
// FIXME: bind path_filestat_set_times maybe? - on crates.io for unix
// FIXME: bind poll_oneoff maybe? - probably should wait for I/O to settle
// FIXME: bind random_get maybe? - on crates.io for unix

impl FileExt for File {
    fn read_at(&self, buf: &mut [u8], offset: u64) -> io::Result<usize> {
        self.as_inner().read_at(buf, offset)
    }

    fn read_buf_at(&self, buf: BorrowedCursor<'_, u8>, offset: u64) -> io::Result<()> {
        self.as_inner().read_buf_at(buf, offset)
    }

    #[rustdoc_skip_body]
    fn read_vectored_at(&self, bufs: &mut [IoSliceMut<'_>], offset: u64) -> io::Result<usize> {
        self.as_inner().read_vectored_at(bufs, offset)
    }

    fn write_at(&self, buf: &[u8], offset: u64) -> io::Result<usize> {
        self.as_inner().write_at(buf, offset)
    }

    #[rustdoc_skip_body]
    fn write_vectored_at(&self, bufs: &[IoSlice<'_>], offset: u64) -> io::Result<usize> {
        self.as_inner().write_vectored_at(bufs, offset)
    }

    #[cfg(target_env = "p1")]
    fn fdstat_set_flags(&self, flags: u16) -> io::Result<()> {
        unsafe {
            wasip1::fd_fdstat_set_flags(self.as_raw_fd() as wasip1::Fd, flags).map_err(err2io)
        }
    }

    #[cfg(target_env = "p1")]
    fn fdstat_set_rights(&self, rights: u64, inheriting: u64) -> io::Result<()> {
        unsafe {
            wasip1::fd_fdstat_set_rights(self.as_raw_fd() as wasip1::Fd, rights, inheriting)
                .map_err(err2io)
        }
    }

    #[cfg(target_env = "p1")]
    fn advise(&self, offset: u64, len: u64, advice: u8) -> io::Result<()> {
        let advice = match advice {
            a if a == wasip1::ADVICE_NORMAL.raw() => wasip1::ADVICE_NORMAL,
            a if a == wasip1::ADVICE_SEQUENTIAL.raw() => wasip1::ADVICE_SEQUENTIAL,
            a if a == wasip1::ADVICE_RANDOM.raw() => wasip1::ADVICE_RANDOM,
            a if a == wasip1::ADVICE_WILLNEED.raw() => wasip1::ADVICE_WILLNEED,
            a if a == wasip1::ADVICE_DONTNEED.raw() => wasip1::ADVICE_DONTNEED,
            a if a == wasip1::ADVICE_NOREUSE.raw() => wasip1::ADVICE_NOREUSE,
            _ => {
                return Err(io::const_error!(
                    io::ErrorKind::InvalidInput,
                    "invalid parameter 'advice'",
                ));
            }
        };

        unsafe {
            wasip1::fd_advise(self.as_raw_fd() as wasip1::Fd, offset, len, advice).map_err(err2io)
        }
    }

    #[cfg(target_env = "p1")]
    fn allocate(&self, offset: u64, len: u64) -> io::Result<()> {
        unsafe { wasip1::fd_allocate(self.as_raw_fd() as wasip1::Fd, offset, len).map_err(err2io) }
    }

    #[cfg(target_env = "p1")]
    fn create_directory<P: AsRef<Path>>(&self, dir: P) -> io::Result<()> {
        let path = osstr2str(dir.as_ref().as_ref())?;
        unsafe {
            wasip1::path_create_directory(self.as_raw_fd() as wasip1::Fd, path).map_err(err2io)
        }
    }

    #[cfg(target_env = "p1")]
    fn remove_file<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
        let path = osstr2str(path.as_ref().as_ref())?;
        unsafe { wasip1::path_unlink_file(self.as_raw_fd() as wasip1::Fd, path).map_err(err2io) }
    }

    #[cfg(target_env = "p1")]
    fn remove_directory<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
        let path = osstr2str(path.as_ref().as_ref())?;
        unsafe {
            wasip1::path_remove_directory(self.as_raw_fd() as wasip1::Fd, path).map_err(err2io)
        }
    }
}

/// 对 [`OpenOptions`] 的 WASI 特有扩展。
pub trait OpenOptionsExt {
    /// 把自定义标志传给 `open` 的 `flags` 参数。
    fn custom_flags(&mut self, flags: i32) -> &mut Self;
}

impl OpenOptionsExt for OpenOptions {
    #[rustdoc_skip_body]
    fn custom_flags(&mut self, flags: i32) -> &mut OpenOptions {
        self.as_inner_mut().custom_flags(flags);
        self
    }
}

/// 对 [`fs::Metadata`] 的 WASI 特有扩展。
pub trait MetadataExt {
    /// 返回内部 `filestat_t` 的 `st_dev` 字段
    fn dev(&self) -> u64;
    /// 返回内部 `filestat_t` 的 `st_ino` 字段
    fn ino(&self) -> u64;
    /// 返回内部 `filestat_t` 的 `st_nlink` 字段
    fn nlink(&self) -> u64;
}

impl MetadataExt for fs::Metadata {
    #[rustdoc_skip_body]
    fn dev(&self) -> u64 {
        self.as_inner().as_inner().st_dev
    }
    #[rustdoc_skip_body]
    fn ino(&self) -> u64 {
        self.as_inner().as_inner().st_ino
    }
    #[rustdoc_skip_body]
    fn nlink(&self) -> u64 {
        self.as_inner().as_inner().st_nlink
    }
}

/// 针对 [`fs::FileType`] 的 WASI 特有扩展。
///
/// 增加对特殊 WASI 文件类型的支持，例如块设备/字符设备、
/// 管道和套接字。
pub trait FileTypeExt {
    /// 如果这个文件类型是块设备，就返回 `true`。
    fn is_block_device(&self) -> bool;
    /// 如果这个文件类型是字符设备，就返回 `true`。
    fn is_char_device(&self) -> bool;
    /// 如果这个文件类型是任何一种套接字，就返回 `true`。
    fn is_socket(&self) -> bool;
}

impl FileTypeExt for fs::FileType {
    #[rustdoc_skip_body]
    fn is_block_device(&self) -> bool {
        self.as_inner().is(libc::S_IFBLK)
    }
    #[rustdoc_skip_body]
    fn is_char_device(&self) -> bool {
        self.as_inner().is(libc::S_IFCHR)
    }
    #[rustdoc_skip_body]
    fn is_socket(&self) -> bool {
        self.as_inner().is(libc::S_IFSOCK)
    }
}

/// 针对 [`fs::DirEntry`] 的 WASI 特有扩展方法。
pub trait DirEntryExt {
    /// 返回 `dirent_t` 底层的 `d_ino` 字段，
    fn ino(&self) -> u64;
}

impl DirEntryExt for fs::DirEntry {
    #[rustdoc_skip_body]
    fn ino(&self) -> u64 {
        self.as_inner().ino()
    }
}

/// 创建一个硬链接。
///
/// 这对应于 `path_link` 系统调用。
#[doc(alias = "path_link")]
#[cfg(target_env = "p1")]
pub fn link<P: AsRef<Path>, U: AsRef<Path>>(
    old_fd: &File,
    old_flags: u32,
    old_path: P,
    new_fd: &File,
    new_path: U,
) -> io::Result<()> {
    unsafe {
        wasip1::path_link(
            old_fd.as_raw_fd() as wasip1::Fd,
            old_flags,
            osstr2str(old_path.as_ref().as_ref())?,
            new_fd.as_raw_fd() as wasip1::Fd,
            osstr2str(new_path.as_ref().as_ref())?,
        )
        .map_err(err2io)
    }
}

/// 重命名一个文件或目录。
///
/// 这对应于 `path_rename` 系统调用。
#[doc(alias = "path_rename")]
#[cfg(target_env = "p1")]
pub fn rename<P: AsRef<Path>, U: AsRef<Path>>(
    old_fd: &File,
    old_path: P,
    new_fd: &File,
    new_path: U,
) -> io::Result<()> {
    unsafe {
        wasip1::path_rename(
            old_fd.as_raw_fd() as wasip1::Fd,
            osstr2str(old_path.as_ref().as_ref())?,
            new_fd.as_raw_fd() as wasip1::Fd,
            osstr2str(new_path.as_ref().as_ref())?,
        )
        .map_err(err2io)
    }
}

/// 创建一个符号链接。
///
/// 这对应于 `path_symlink` 系统调用。
#[doc(alias = "path_symlink")]
#[cfg(target_env = "p1")]
pub fn symlink<P: AsRef<Path>, U: AsRef<Path>>(
    old_path: P,
    fd: &File,
    new_path: U,
) -> io::Result<()> {
    unsafe {
        wasip1::path_symlink(
            osstr2str(old_path.as_ref().as_ref())?,
            fd.as_raw_fd() as wasip1::Fd,
            osstr2str(new_path.as_ref().as_ref())?,
        )
        .map_err(err2io)
    }
}

/// 创建一个符号链接。
///
/// 这是一个便捷 API，类似于 `std::os::unix::fs::symlink`、
/// `std::os::windows::fs::symlink_file` 和 `std::os::windows::fs::symlink_dir`。
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_symlink_path")]
pub fn symlink_path<P: AsRef<Path>, U: AsRef<Path>>(old_path: P, new_path: U) -> io::Result<()> {
    crate::sys::fs::symlink(old_path.as_ref(), new_path.as_ref())
}

#[cfg(target_env = "p1")]
fn osstr2str(f: &OsStr) -> io::Result<&str> {
    f.to_str().ok_or_else(|| io::const_error!(io::ErrorKind::Uncategorized, "input must be utf-8"))
}
