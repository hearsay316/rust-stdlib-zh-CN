//! 对 [`std::fs`] 模块中基本类型的 Linux 特有扩展。
//!
//! [`std::fs`]: crate::fs

#![stable(feature = "metadata_ext", since = "1.1.0")]

use crate::fs::Metadata;
use crate::macros::rustdoc_skip_body;
#[allow(deprecated)]
use crate::os::linux::raw;
use crate::sys::AsInner;

/// 对 [`fs::Metadata`] 的操作系统特有扩展。
///
/// [`fs::Metadata`]: crate::fs::Metadata
#[stable(feature = "metadata_ext", since = "1.1.0")]
pub trait MetadataExt {
    /// 获取对底层 `stat` 结构的引用，它包含
    /// 操作系统返回的原始信息。
    ///
    /// 返回的 [`stat`] 的内容**并不**在各个
    /// Unix 平台上一致。`os::unix::fs::MetadataExt` trait 包含
    /// 原始 stat 中包含的跨 Unix 抽象。
    ///
    /// [`stat`]: struct@crate::os::linux::raw::stat
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     let stat = meta.as_raw_stat();
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext", since = "1.1.0")]
    #[deprecated(since = "1.8.0", note = "other methods of this trait are now preferred")]
    #[allow(deprecated)]
    fn as_raw_stat(&self) -> &raw::stat;

    /// 返回这个文件所在的设备 ID。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_dev());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_dev(&self) -> u64;
    /// 返回 inode（索引节点）编号。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_ino());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_ino(&self) -> u64;
    /// 返回文件类型和模式。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_mode());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_mode(&self) -> u32;
    /// 返回指向这个文件的硬链接数量。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_nlink());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_nlink(&self) -> u64;
    /// 返回文件所有者的用户 ID。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_uid());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_uid(&self) -> u32;
    /// 返回文件所有者的组 ID。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_gid());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_gid(&self) -> u32;
    /// 返回这个文件所代表的设备 ID。只对特殊文件有意义。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_rdev());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_rdev(&self) -> u64;
    /// 返回文件的大小，以字节为单位（如果它是普通文件或符号链接）。
    ///
    /// 符号链接的大小是它所包含的路径名的长度，
    /// 不包括结尾的空字节（null byte）。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_size());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_size(&self) -> u64;
    /// 返回文件的最后访问时间，以自 Unix 纪元（Unix Epoch）以来的秒数计。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_atime());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_atime(&self) -> i64;
    /// 返回文件的最后访问时间，以自 [`st_atime`] 以来的纳秒数计。
    ///
    /// [`st_atime`]: Self::st_atime
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_atime_nsec());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_atime_nsec(&self) -> i64;
    /// 返回文件的最后修改时间，以自 Unix 纪元以来的秒数计。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_mtime());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_mtime(&self) -> i64;
    /// 返回文件的最后修改时间，以自 [`st_mtime`] 以来的纳秒数计。
    ///
    /// [`st_mtime`]: Self::st_mtime
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_mtime_nsec());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_mtime_nsec(&self) -> i64;
    /// 返回文件的最后状态改变时间，以自 Unix 纪元以来的秒数计。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_ctime());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_ctime(&self) -> i64;
    /// 返回文件的最后状态改变时间，以自 [`st_ctime`] 以来的纳秒数计。
    ///
    /// [`st_ctime`]: Self::st_ctime
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_ctime_nsec());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_ctime_nsec(&self) -> i64;
    /// 返回进行高效文件系统 I/O 的“首选”块大小。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_blksize());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_blksize(&self) -> u64;
    /// 返回分配给这个文件的块数，以 512 字节为单位。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(target_os = "linux", doc = "```no_run")]
    #[cfg_attr(not(target_os = "linux"), doc = "```ignore (needs linux)")]
    /// use std::fs;
    /// use std::io;
    /// use std::os::linux::fs::MetadataExt;
    ///
    /// fn main() -> io::Result<()> {
    ///     let meta = fs::metadata("some_file")?;
    ///     println!("{}", meta.st_blocks());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "metadata_ext2", since = "1.8.0")]
    fn st_blocks(&self) -> u64;
}

#[stable(feature = "metadata_ext", since = "1.1.0")]
impl MetadataExt for Metadata {
    #[allow(deprecated)]
    #[rustdoc_skip_body]
    fn as_raw_stat(&self) -> &raw::stat {
        #[cfg(target_env = "musl")]
        unsafe {
            &*(self.as_inner().as_inner() as *const libc::stat as *const raw::stat)
        }
        #[cfg(not(target_env = "musl"))]
        unsafe {
            &*(self.as_inner().as_inner() as *const libc::stat64 as *const raw::stat)
        }
    }
    #[rustdoc_skip_body]
    fn st_dev(&self) -> u64 {
        self.as_inner().as_inner().st_dev as u64
    }
    #[rustdoc_skip_body]
    fn st_ino(&self) -> u64 {
        self.as_inner().as_inner().st_ino as u64
    }
    #[rustdoc_skip_body]
    fn st_mode(&self) -> u32 {
        self.as_inner().as_inner().st_mode as u32
    }
    #[rustdoc_skip_body]
    fn st_nlink(&self) -> u64 {
        self.as_inner().as_inner().st_nlink as u64
    }
    #[rustdoc_skip_body]
    fn st_uid(&self) -> u32 {
        self.as_inner().as_inner().st_uid as u32
    }
    #[rustdoc_skip_body]
    fn st_gid(&self) -> u32 {
        self.as_inner().as_inner().st_gid as u32
    }
    #[rustdoc_skip_body]
    fn st_rdev(&self) -> u64 {
        self.as_inner().as_inner().st_rdev as u64
    }
    #[rustdoc_skip_body]
    fn st_size(&self) -> u64 {
        self.as_inner().as_inner().st_size as u64
    }
    #[rustdoc_skip_body]
    fn st_atime(&self) -> i64 {
        let file_attr = self.as_inner();
        #[cfg(all(target_env = "gnu", target_pointer_width = "32"))]
        if let Some(atime) = file_attr.stx_atime() {
            return atime.tv_sec;
        }
        file_attr.as_inner().st_atime as i64
    }
    #[rustdoc_skip_body]
    fn st_atime_nsec(&self) -> i64 {
        self.as_inner().as_inner().st_atime_nsec as i64
    }
    #[rustdoc_skip_body]
    fn st_mtime(&self) -> i64 {
        let file_attr = self.as_inner();
        #[cfg(all(target_env = "gnu", target_pointer_width = "32"))]
        if let Some(mtime) = file_attr.stx_mtime() {
            return mtime.tv_sec;
        }
        file_attr.as_inner().st_mtime as i64
    }
    #[rustdoc_skip_body]
    fn st_mtime_nsec(&self) -> i64 {
        self.as_inner().as_inner().st_mtime_nsec as i64
    }
    #[rustdoc_skip_body]
    fn st_ctime(&self) -> i64 {
        let file_attr = self.as_inner();
        #[cfg(all(target_env = "gnu", target_pointer_width = "32"))]
        if let Some(ctime) = file_attr.stx_ctime() {
            return ctime.tv_sec;
        }
        file_attr.as_inner().st_ctime as i64
    }
    #[rustdoc_skip_body]
    fn st_ctime_nsec(&self) -> i64 {
        self.as_inner().as_inner().st_ctime_nsec as i64
    }
    #[rustdoc_skip_body]
    fn st_blksize(&self) -> u64 {
        self.as_inner().as_inner().st_blksize as u64
    }
    #[rustdoc_skip_body]
    fn st_blocks(&self) -> u64 {
        self.as_inner().as_inner().st_blocks as u64
    }
}
