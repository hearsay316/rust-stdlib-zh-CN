//! 文件系统操作。
//!
//! 这个模块包含一些操作本地文件系统内容的
//! 基本方法。这个模块里的所有方法都代表跨平台的文件系统
//! 操作。额外的平台特有功能可以在
//! `std::os::$platform` 的扩展 trait 里找到。
//!
//! # <a id="time-of-check-to-time-of-use-toctou"></a>检查时间到使用时间（Time of Check to Time of Use，TOCTOU）
//!
//! 许多文件系统操作都受一种叫“检查时间到使用时间”
//! （TOCTOU）的竞争条件的影响。当程序检查了一个条件（比如文件是否存在、有什么权限），
//! 然后用这次检查的结果来做决定，但条件可能在检查
//! 和使用之间已经改变了，这时就会发生这种问题。
//!
//! 例如，先检查一个文件是否存在、不存在就创建它，这种做法很容易受到
//! TOCTOU 的影响——另一个进程可能会在你的检查和创建尝试之间创建这个文件。
//!
//! 另一个例子和符号链接有关：删除一个目录时，如果另一个进程
//! 在检查和删除操作之间把这个目录换成了一个符号链接，那么删除操作
//! 可能会影响到错误的位置。这就是为什么像 [`remove_dir_all`] 这样的操作需要使用
//! 原子操作来防止这类竞争条件。
//!
//! 要避免 TOCTOU 问题：
//! - 要知道元数据操作（比如 [`metadata`] 或 [`symlink_metadata`]）可能会受到
//! 其他进程所做的改变的影响。
//! - 尽可能使用原子操作（比如用 [`File::create_new`]，而不是先检查是否存在再创建）。
//! - 在操作进行期间保持文件处于打开状态。

#![stable(feature = "rust1", since = "1.0.0")]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(
    test,
    not(any(
        target_os = "emscripten",
        target_os = "wasi",
        target_env = "sgx",
        target_os = "xous",
        target_os = "trusty",
        target_os = "l4re",
    ))
))]
mod tests;

use crate::ffi::OsString;
use crate::io::{self, BorrowedCursor, IoSlice, IoSliceMut, Read, Seek, SeekFrom, Write};
use crate::path::{Path, PathBuf};
use crate::sys::{AsInner, AsInnerMut, FromInner, IntoInner, fs as fs_imp};
use crate::time::SystemTime;
use crate::{error, fmt};

pub(crate) mod dirs;

#[unstable(feature = "fs_home_dirs", issue = "162082")]
pub use self::dirs::HomeDirs;
#[unstable(feature = "fs_media_dirs", issue = "162083")]
pub use self::dirs::MediaDirs;

/// 一个提供对文件系统中已打开文件的访问的对象。
///
/// 一个 `File` 实例能否读取和/或写入，取决于它打开时
/// 用的是什么选项。文件还实现了 [`Seek`]，用来改变
/// 文件内部保存的逻辑光标。
///
/// 文件在离开作用域时会自动关闭。关闭时检测到的
/// 错误会被 `Drop` 的实现忽略。如果必须手动处理这些错误，
/// 请使用 [`sync_all`] 方法。
///
/// `File` 不会对读写进行缓冲。为了提高效率，可以考虑把文件
/// 包在 [`BufReader`] 或 [`BufWriter`] 里，尤其是在要进行很多次小的 [`read`]
/// 或 [`write`] 调用时，除非你确实需要不带缓冲的读写。
///
/// # <a id="examples"></a>示例
///
/// 创建一个新文件并向它写入一些字节（你也可以用 [`write`]）：
///
/// ```no_run
/// use std::fs::File;
/// use std::io::prelude::*;
///
/// fn main() -> std::io::Result<()> {
///     let mut file = File::create("foo.txt")?;
///     file.write_all(b"Hello, world!")?;
///     Ok(())
/// }
/// ```
///
/// 把一个文件的内容读进一个 [`String`]（你也可以用 [`read`]）：
///
/// ```no_run
/// use std::fs::File;
/// use std::io::prelude::*;
///
/// fn main() -> std::io::Result<()> {
///     let mut file = File::open("foo.txt")?;
///     let mut contents = String::new();
///     file.read_to_string(&mut contents)?;
///     assert_eq!(contents, "Hello, world!");
///     Ok(())
/// }
/// ```
///
/// 用一个带缓冲的 [`Read`] 读取器：
///
/// ```no_run
/// use std::fs::File;
/// use std::io::BufReader;
/// use std::io::prelude::*;
///
/// fn main() -> std::io::Result<()> {
///     let file = File::open("foo.txt")?;
///     let mut buf_reader = BufReader::new(file);
///     let mut contents = String::new();
///     buf_reader.read_to_string(&mut contents)?;
///     assert_eq!(contents, "Hello, world!");
///     Ok(())
/// }
/// ```
///
/// 注意，尽管读写方法需要一个 `&mut File`，但
/// 由于 [`Read`] 和 [`Write`] 的接口设计，持有 `&File` 的人仍然
/// 可以修改这个文件，要么通过接受 `&File` 的方法，要么通过
/// 取出底层的操作系统对象，然后用那种方式修改文件。
/// 此外，许多操作系统允许不同的进程同时修改文件。
/// 不要以为持有 `&File` 就意味着
/// 文件不会改变。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 在 Windows 上，为 `File` 实现的 [`Read`] 和 [`Write`] trait
/// 执行的是同步 I/O 操作。因此，底层文件不能
/// 是为异步 I/O 而打开的（例如使用了 `FILE_FLAG_OVERLAPPED`）。
///
/// [`BufReader`]: io::BufReader
/// [`BufWriter`]: io::BufWriter
/// [`sync_all`]: File::sync_all
/// [`write`]: File::write
/// [`read`]: File::read
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "File")]
#[diagnostic::on_move(note = "you can use `File::try_clone` to duplicate a `File` instance")]
pub struct File {
    inner: fs_imp::File,
}

/// 一个枚举，列出了尝试获取锁时可能发生的错误，获取是通过
/// [`File`] 上的 [`try_lock`] 方法和 [`try_lock_shared`] 方法进行的。
///
/// [`try_lock`]: File::try_lock
/// [`try_lock_shared`]: File::try_lock_shared
#[stable(feature = "file_lock", since = "1.89.0")]
pub enum TryLockError {
    /// 由于文件上发生了 I/O 错误，无法获取这把锁。标准库不会在
    /// [`TryLockError::Error`] 里返回 [`ErrorKind::WouldBlock`] 错误。
    ///
    /// [`ErrorKind::WouldBlock`]: io::ErrorKind::WouldBlock
    Error(io::Error),
    /// 此刻无法获取这把锁，因为它正被另一个句柄/进程持有。
    WouldBlock,
}

/// 一个提供对文件系统中某个目录的访问的对象。
///
/// 目录在离开作用域时会自动关闭。关闭时检测到的错误
/// 会被 `Drop` 的实现忽略。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 在支持的系统上（包括 Windows 和一些基于 UNIX 的操作系统），这个函数会为目录获取一个
/// 句柄/文件描述符。这让 [`Dir::open_file`] 之类的函数能够在
/// 目录本身被移动时避免出现 [TOCTOU] 错误。
///
/// 在其他系统上，它会保存一个绝对路径（见 [`canonicalize()`]）。在后一种情况下，
/// 不提供任何 [TOCTOU] 保证。
///
/// # <a id="examples"></a>示例
///
/// 打开一个目录，然后再打开其中的一个文件。
///
/// ```no_run
/// #![feature(dirfd)]
/// use std::{fs::Dir, io};
///
/// fn main() -> std::io::Result<()> {
///     let dir = Dir::open("foo")?;
///     let mut file = dir.open_file("bar.txt")?;
///     let contents = io::read_to_string(file)?;
///     assert_eq!(contents, "Hello, world!");
///     Ok(())
/// }
/// ```
///
/// [TOCTOU]: self#time-of-check-to-time-of-use-toctou
#[unstable(feature = "dirfd", issue = "120426")]
#[cfg_attr(not(test), rustc_diagnostic_item = "FsDir")]
pub struct Dir {
    inner: fs_imp::Dir,
}

/// 关于一个文件的元数据（metadata，描述文件本身的信息）。
///
/// 这个结构由 [`metadata`] 或
/// [`symlink_metadata`] 函数或方法返回，表示已经知道的
/// 关于某个文件的元数据，比如它的权限、大小、修改
/// 时间等。
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Clone)]
#[cfg_attr(not(test), rustc_diagnostic_item = "FsMetadata")]
pub struct Metadata(fs_imp::FileAttr);

/// 遍历目录中各个条目的迭代器。
///
/// 这个迭代器由本模块的 [`read_dir`] 函数返回，
/// 它会产出 <code>[io::Result]<[DirEntry]></code> 类型的值。通过一个 [`DirEntry`]
/// 可以了解到这个条目的路径等信息，也可能
/// 还有其他元数据。
///
/// 这个迭代器返回条目的顺序取决于平台和
/// 文件系统。
///
/// # <a id="errors"></a>错误
/// 这个 [`io::Result`] 会是一个 [`Err`]，如果在从操作系统获取
/// 下一个条目时发生了错误的话。
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Debug)]
#[cfg_attr(not(test), rustc_diagnostic_item = "FsReadDir")]
pub struct ReadDir(fs_imp::ReadDir);

/// 由 [`ReadDir`] 迭代器返回的条目。
///
/// 一个 `DirEntry` 实例表示文件系统中某个目录里的一个
/// 条目。可以通过各种方法来查看每个条目，了解它的完整
/// 路径，或者通过各平台特有的扩展 trait 了解其他元数据。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 在 Unix 上，`DirEntry` 结构里含有一个指向已打开的
/// 目录的内部引用。持有 `DirEntry` 对象会占用一个文件句柄，即使
/// `ReadDir` 迭代器已经被 drop 了，也是如此。
///
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "FsDirEntry")]
pub struct DirEntry(fs_imp::DirEntry);

/// 可以用来配置文件如何被打开的选项和标志。
///
/// 这个构建器（builder）让你能够配置一个 [`File`] 以什么方式打开，以及
/// 对打开的文件允许进行哪些操作。使用这个构建器时，[`File::open`] 和
/// [`File::create`] 方法是常用选项组合的别名，它们内部就是用这个
/// 构建器的。
///
/// 一般来说，使用 `OpenOptions` 时，你会先调用
/// [`OpenOptions::new`]，然后链式调用各个方法来设置每个选项，再
/// 调用 [`OpenOptions::open`]，传入你想打开的文件的
/// 路径。它会给你一个里面装有 [`File`] 的 [`io::Result`]，你可以
/// 继续对它进行操作。
///
/// # <a id="examples"></a>示例
///
/// 打开一个文件来读取：
///
/// ```no_run
/// use std::fs::OpenOptions;
///
/// let file = OpenOptions::new().read(true).open("foo.txt");
/// ```
///
/// 打开一个文件，既读又写，同时如果它
/// 不存在就创建它：
///
/// ```no_run
/// use std::fs::OpenOptions;
///
/// let file = OpenOptions::new()
///             .read(true)
///             .write(true)
///             .create(true)
///             .open("foo.txt");
/// ```
#[derive(Clone, Debug)]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "FsOpenOptions")]
pub struct OpenOptions(fs_imp::OpenOptions);

/// 表示一个文件上各种时间戳的类型。
#[derive(Copy, Clone, Debug, Default)]
#[stable(feature = "file_set_times", since = "1.75.0")]
#[must_use = "must be applied to a file via `File::set_times` to have any effect"]
pub struct FileTimes(fs_imp::FileTimes);

/// 表示一个文件上各种权限的类型。
///
/// 这个模块目前只提供一位信息，
/// 即 [`Permissions::readonly`]，所有目前支持的
/// 平台都提供它。Unix 特有的功能，比如模式位（mode bits），可以通过
/// [`PermissionsExt`] trait 使用。
///
/// [`PermissionsExt`]: crate::os::unix::fs::PermissionsExt
#[derive(Clone, PartialEq, Eq, Debug)]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "FsPermissions")]
pub struct Permissions(fs_imp::FilePermissions);

/// 一个表示文件类型的结构，带有针对每种文件类型的访问方法。
/// 它由 [`Metadata::file_type`] 方法返回。
#[stable(feature = "file_type", since = "1.1.0")]
#[derive(Copy, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(not(test), rustc_diagnostic_item = "FileType")]
pub struct FileType(fs_imp::FileType);

/// 一个用来以各种方式创建目录的构建器。
///
/// 这个构建器也支持平台特有的选项。
#[stable(feature = "dir_builder", since = "1.6.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "DirBuilder")]
#[derive(Debug)]
pub struct DirBuilder {
    inner: fs_imp::DirBuilder,
    recursive: bool,
}

/// 把一个文件的全部内容读进一个字节向量。
///
/// 这是一个方便的函数，用更少的导入就能使用 [`File::open`] 和 [`read_to_end`]，
/// 而且不需要中间变量。
///
/// [`read_to_end`]: Read::read_to_end
///
/// # <a id="errors"></a>错误
///
/// 如果 `path` 还不存在，这个函数会返回一个错误。
/// 根据 [`OpenOptions::open`]，也可能会返回其他错误。
///
/// 从文件读取时，这个函数会处理 [`io::ErrorKind::Interrupted`]，
/// 自动进行重试。细节请参阅 [io::Read] 的文档。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> Result<(), Box<dyn std::error::Error + 'static>> {
///     let data: Vec<u8> = fs::read("image.jpg")?;
///     assert_eq!(data[0..3], [0xFF, 0xD8, 0xFF]);
///     Ok(())
/// }
/// ```
#[stable(feature = "fs_read_write_bytes", since = "1.26.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_read")]
pub fn read<P: AsRef<Path>>(path: P) -> io::Result<Vec<u8>> {
    fn inner(path: &Path) -> io::Result<Vec<u8>> {
        let mut file = File::open(path)?;
        let size = file.metadata().map(|m| usize::try_from(m.len()).unwrap_or(usize::MAX)).ok();
        let mut bytes = Vec::try_with_capacity(size.unwrap_or(0))?;
        io::default_read_to_end(&mut file, &mut bytes, size)?;
        Ok(bytes)
    }
    inner(path.as_ref())
}

/// 把一个文件的全部内容读进一个字符串。
///
/// 这是一个方便的函数，用更少的导入就能使用 [`File::open`] 和 [`read_to_string`]，
/// 而且不需要中间变量。
///
/// [`read_to_string`]: Read::read_to_string
///
/// # <a id="errors"></a>错误
///
/// 如果 `path` 还不存在，这个函数会返回一个错误。
/// 根据 [`OpenOptions::open`]，也可能会返回其他错误。
///
/// 如果文件的内容不是有效的 UTF-8，也会返回
/// 一个错误。
///
/// 从文件读取时，这个函数会处理 [`io::ErrorKind::Interrupted`]，
/// 自动进行重试。细节请参阅 [io::Read] 的文档。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
/// use std::error::Error;
///
/// fn main() -> Result<(), Box<dyn Error>> {
///     let message: String = fs::read_to_string("message.txt")?;
///     println!("{}", message);
///     Ok(())
/// }
/// ```
#[stable(feature = "fs_read_write", since = "1.26.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_read_to_string")]
pub fn read_to_string<P: AsRef<Path>>(path: P) -> io::Result<String> {
    fn inner(path: &Path) -> io::Result<String> {
        let mut file = File::open(path)?;
        let size = file.metadata().map(|m| usize::try_from(m.len()).unwrap_or(usize::MAX)).ok();
        let mut string = String::new();
        string.try_reserve_exact(size.unwrap_or(0))?;
        io::default_read_to_string(&mut file, &mut string, size)?;
        Ok(string)
    }
    inner(path.as_ref())
}

/// 把一个切片作为文件的全部内容写进去。
///
/// 如果文件不存在，这个函数会创建它，
/// 如果文件已存在，则会把它原来的内容全部替换掉。
///
/// 在某些平台上，如果完整的目录路径
/// 不存在，这个函数可能会失败。
///
/// 这是一个方便的函数，它让你使用 [`File::create`] 和 [`write_all`] 时
/// 需要导入的东西更少。
///
/// [`write_all`]: Write::write_all
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     fs::write("foo.txt", b"Lorem ipsum")?;
///     fs::write("bar.txt", "dolor sit")?;
///     Ok(())
/// }
/// ```
#[stable(feature = "fs_read_write_bytes", since = "1.26.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_write")]
pub fn write<P: AsRef<Path>, C: AsRef<[u8]>>(path: P, contents: C) -> io::Result<()> {
    fn inner(path: &Path, contents: &[u8]) -> io::Result<()> {
        File::create(path)?.write_all(contents)
    }
    inner(path.as_ref(), contents.as_ref())
}

/// 修改位于指定路径的文件或目录的时间戳。
///
/// 这个函数会尝试把访问时间和修改时间
/// 设置成指定的时间。如果这个路径指向的是一个符号链接，这个函数
/// 会顺着链接走下去，修改目标文件的时间戳。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Unix 平台上的 `utimensat` 函数、
/// Apple 平台上的 `setattrlist` 函数，以及 Windows 上的 `SetFileTime` 函数。
///
/// # <a id="errors"></a>错误
///
/// 如果用户没有权限修改目标文件或符号链接的时间戳，
/// 这个函数会返回一个错误。如果操作系统不支持这个操作，它也可能返回一个错误。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs::{self, FileTimes};
/// use std::time::SystemTime;
///
/// fn main() -> std::io::Result<()> {
///     let now = SystemTime::now();
///     let times = FileTimes::new()
///         .set_accessed(now)
///         .set_modified(now);
///     fs::set_times("foo.txt", times)?;
///     Ok(())
/// }
/// ```
#[stable(feature = "fs_set_times", since = "1.99.0")]
#[doc(alias = "utimens")]
#[doc(alias = "utimes")]
#[doc(alias = "utime")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_set_times")]
pub fn set_times<P: AsRef<Path>>(path: P, times: FileTimes) -> io::Result<()> {
    fs_imp::set_times(path.as_ref(), times.0)
}

/// 修改位于指定路径的文件或符号链接的时间戳。
///
/// 此函数会尝试把访问时间和修改时间
/// 设为指定值。与 `set_times` 不同，如果路径指向符号链接（指向另一个文件的链接），
/// 它改的是链接本身的时间戳（记录的时间），而不是目标文件的时间戳。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 此函数目前在 Unix 平台上对应带 `AT_SYMLINK_NOFOLLOW` 标志的 `utimensat` 函数，
/// 在 Apple 平台上对应带 `FSOPT_NOFOLLOW` 标志的 `setattrlist` 函数，
/// 在 Windows 上对应 `SetFileTime` 函数。
///
/// # <a id="errors"></a>错误
///
/// 如果用户没有权限修改目标文件或符号链接的时间戳，
/// 此函数会返回错误。如果操作系统不支持此操作，也可能返回错误。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs::{self, FileTimes};
/// use std::time::SystemTime;
///
/// fn main() -> std::io::Result<()> {
///     let now = SystemTime::now();
///     let times = FileTimes::new()
///         .set_accessed(now)
///         .set_modified(now);
///     fs::set_times_nofollow("symlink.txt", times)?;
///     Ok(())
/// }
/// ```
#[stable(feature = "fs_set_times", since = "1.99.0")]
#[doc(alias = "utimensat")]
#[doc(alias = "lutimens")]
#[doc(alias = "lutimes")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_set_times_nofollow")]
pub fn set_times_nofollow<P: AsRef<Path>>(path: P, times: FileTimes) -> io::Result<()> {
    fs_imp::set_times_nofollow(path.as_ref(), times.0)
}

#[stable(feature = "file_lock", since = "1.89.0")]
impl error::Error for TryLockError {}

#[stable(feature = "file_lock", since = "1.89.0")]
impl fmt::Debug for TryLockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TryLockError::Error(err) => err.fmt(f),
            TryLockError::WouldBlock => "WouldBlock".fmt(f),
        }
    }
}

#[stable(feature = "file_lock", since = "1.89.0")]
impl fmt::Display for TryLockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TryLockError::Error(_) => "lock acquisition failed due to I/O error",
            TryLockError::WouldBlock => "lock acquisition failed because the operation would block",
        }
        .fmt(f)
    }
}

#[stable(feature = "file_lock", since = "1.89.0")]
impl From<TryLockError> for io::Error {
    fn from(err: TryLockError) -> io::Error {
        match err {
            TryLockError::Error(err) => err,
            TryLockError::WouldBlock => io::ErrorKind::WouldBlock.into(),
        }
    }
}

impl File {
    /// 尝试以只读模式（只能读，不能写）打开文件。
    ///
    /// 详情见 [`OpenOptions::open`] 方法。
    ///
    /// 如果只想一次读出文件的全部内容，
    /// 可以改用 [`std::fs::read()`][self::read] 或
    /// [`std::fs::read_to_string()`][self::read_to_string]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `path` 不存在，此函数就会返回错误。
    /// 还可能返回 [`OpenOptions::open`] 所列的其他错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::File;
    /// use std::io::Read;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut f = File::open("foo.txt")?;
    ///     let mut data = vec![];
    ///     f.read_to_end(&mut data)?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn open<P: AsRef<Path>>(path: P) -> io::Result<File> {
        OpenOptions::new().read(true).open(path.as_ref())
    }

    /// 尝试以只读模式打开文件，并使用缓冲（先在内存里存一批读到的数据）。
    ///
    /// 详情见 [`OpenOptions::open`] 方法、[`BufReader`][io::BufReader] 类型，
    /// 以及 [`BufRead`][io::BufRead] trait（约定类型要提供哪些功能）。
    ///
    /// 如果只想一次读出文件的全部内容，
    /// 可以改用 [`std::fs::read()`][self::read] 或
    /// [`std::fs::read_to_string()`][self::read_to_string]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `path` 不存在，或无法给新缓冲区分配内存，
    /// 此函数就会返回错误。
    /// 还可能返回 [`OpenOptions::open`] 所列的其他错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(file_buffered)]
    /// use std::fs::File;
    /// use std::io::BufRead;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut f = File::open_buffered("foo.txt")?;
    ///     assert!(f.capacity() > 0);
    ///     for (line, i) in f.lines().zip(1..) {
    ///         println!("{i:6}: {}", line?);
    ///     }
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "file_buffered", issue = "130804")]
    pub fn open_buffered<P: AsRef<Path>>(path: P) -> io::Result<io::BufReader<File>> {
        // Allocate the buffer *first* so we don't affect the filesystem otherwise.
        io::BufReader::try_new_with(|| File::open(path))
    }

    /// 以只写模式（只能写，不能读）打开文件。
    ///
    /// 文件不存在时，此函数会创建文件；
    /// 如果文件已存在，就截断它（把原有内容清空）。
    ///
    /// 如果完整的目录路径不存在，
    /// 这个函数就可能会失败（取决于平台）。
    /// 更多细节请参阅 [`OpenOptions::open`] 函数。
    ///
    /// 另请参阅 [`std::fs::write()`][self::write]，它是一个简单的函数，用来
    /// 用给定的数据创建一个文件。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::File;
    /// use std::io::Write;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut f = File::create("foo.txt")?;
    ///     f.write_all(&1234_u32.to_be_bytes())?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn create<P: AsRef<Path>>(path: P) -> io::Result<File> {
        OpenOptions::new().write(true).create(true).truncate(true).open(path.as_ref())
    }

    /// 以只写模式打开一个文件，并带缓冲。
    ///
    /// 如果文件不存在，这个函数会创建它，
    /// 如果文件已存在，则会把它截断为空。
    ///
    /// 在某些平台上，如果完整的目录路径
    /// 不存在，这个函数可能会失败。
    ///
    /// 更多细节请参阅 [`OpenOptions::open`] 方法和
    /// [`BufWriter`][io::BufWriter] 类型。
    ///
    /// 另请参阅 [`std::fs::write()`][self::write]，它是一个简单的函数，用来
    /// 用给定的数据创建一个文件。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(file_buffered)]
    /// use std::fs::File;
    /// use std::io::Write;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut f = File::create_buffered("foo.txt")?;
    ///     assert!(f.capacity() > 0);
    ///     for i in 0..100 {
    ///         writeln!(&mut f, "{i}")?;
    ///     }
    ///     f.flush()?;
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "file_buffered", issue = "130804")]
    pub fn create_buffered<P: AsRef<Path>>(path: P) -> io::Result<io::BufWriter<File>> {
        // Allocate the buffer *first* so we don't affect the filesystem otherwise.
        io::BufWriter::try_new_with(|| File::create(path))
    }

    /// 以读写模式创建一个新文件；如果文件已存在则报错。
    ///
    /// 如果文件不存在，这个函数会创建它；如果文件已存在，则返回一个错误。这样
    /// 一来，如果调用成功，就能保证返回的文件是新的。
    /// 如果目标位置已经有一个文件，创建新文件就会失败，返回 [`AlreadyExists`]
    /// 或者根据具体情况返回其他错误。请参阅 [`OpenOptions::open`]，了解可能出现的错误的
    /// 不完整的列表。
    ///
    /// 这个选项很有用，因为它是原子的。否则，在检查某个文件是否
    /// 存在和创建新文件之间，这个文件可能已经被另一个进程创建了（一种 [TOCTOU]
    /// 竞争条件/攻击）。
    ///
    /// 这也可以写成
    /// `File::options().read(true).write(true).create_new(true).open(...)`。
    ///
    /// [`AlreadyExists`]: crate::io::ErrorKind::AlreadyExists
    /// [TOCTOU]: self#time-of-check-to-time-of-use-toctou
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::File;
    /// use std::io::Write;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut f = File::create_new("foo.txt")?;
    ///     f.write_all("Hello, world!".as_bytes())?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "file_create_new", since = "1.77.0")]
    pub fn create_new<P: AsRef<Path>>(path: P) -> io::Result<File> {
        OpenOptions::new().read(true).write(true).create_new(true).open(path.as_ref())
    }

    /// 返回一个新的 OpenOptions 对象。
    ///
    /// 这个函数返回一个新的 OpenOptions 对象，你可以用它来以特定的选项打开或
    /// 创建文件，前提是 `open()` 或 `create()`
    /// 都不合适。
    ///
    /// 它和 `OpenOptions::new()` 等价，但让你能写出更
    /// 易读的代码。你不用写
    /// `OpenOptions::new().append(true).open("example.log")`，
    /// 而可以写 `File::options().append(true).open("example.log")`。这样
    /// 还省去了导入 `OpenOptions` 的麻烦。
    ///
    /// 更多细节请参阅 [`OpenOptions::new`] 函数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::File;
    /// use std::io::Write;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut f = File::options().append(true).open("example.log")?;
    ///     writeln!(&mut f, "new line")?;
    ///     Ok(())
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "with_options", since = "1.58.0")]
    #[cfg_attr(not(test), rustc_diagnostic_item = "file_options")]
    pub fn options() -> OpenOptions {
        OpenOptions::new()
    }

    /// 尝试把操作系统内部的所有文件内容和元数据同步到磁盘上。
    ///
    /// 这个函数会尝试确保所有内存中的数据在返回之前都已经写到了
    /// 文件系统里。
    ///
    /// 可以用它来处理那些原本只有在关闭
    /// `File` 时才会被发现的错误，因为 drop 掉一个 `File` 会忽略所有错误。
    /// 不过要注意，`sync_all` 一般比通过 drop 来关闭文件更昂贵，
    /// 因为后者并不要求一直阻塞到数据已经
    /// 写入文件系统为止。
    ///
    /// 如果不需要同步元数据，请改用 [`sync_data`]。
    ///
    /// [`sync_data`]: File::sync_data
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::File;
    /// use std::io::prelude::*;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut f = File::create("foo.txt")?;
    ///     f.write_all(b"Hello, world!")?;
    ///
    ///     f.sync_all()?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[doc(alias = "fsync")]
    pub fn sync_all(&self) -> io::Result<()> {
        self.inner.fsync()
    }

    /// 这个函数和 [`sync_all`] 类似，只不过它可能不会
    /// 把文件的元数据同步到文件系统。
    ///
    /// 这是为那些必须同步内容、但不需要磁盘上
    /// 的元数据的用法准备的。这个方法的目的是减少磁盘
    /// 操作。
    ///
    /// 注意，在一些平台上，它可能只是简单地通过
    /// [`sync_all`] 来实现的。
    ///
    /// [`sync_all`]: File::sync_all
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::File;
    /// use std::io::prelude::*;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut f = File::create("foo.txt")?;
    ///     f.write_all(b"Hello, world!")?;
    ///
    ///     f.sync_data()?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[doc(alias = "fdatasync")]
    pub fn sync_data(&self) -> io::Result<()> {
        self.inner.datasync()
    }

    /// 获取这个文件的独占锁（exclusive lock）。会阻塞到能够获取这把锁为止。
    ///
    /// 这会获取一把独占锁。在这个进程或任何其他进程中，都不能通过*其他*
    /// 文件句柄为这个文件获取另一把锁。
    /// 如果这个文件句柄/描述符（或它的一个副本）已经持有了一把锁，确切的行为
    /// 是未指定的，并且取决于平台，其中包括有可能死锁。
    /// 不过，如果这个方法返回了，那就是已经持有了独占锁。
    ///
    /// 这可能是建议锁（由程序自愿遵守），也可能是强制锁（由系统强制执行）。它是为配合 [`lock`]、
    /// [`try_lock`]、[`lock_shared`]、[`try_lock_shared`] 和 [`unlock`] 使用而设计的。它会怎样影响
    /// [`read`] 和 [`write`] 等其他方法，取决于平台。不持有锁的一方
    /// 可能需要等待，也可能不需要。
    ///
    /// 如果文件打开时没有写权限，此函数是否返回错误并无规定。
    ///
    /// 关闭这个文件（连同从它复制或继承的其他文件描述符或句柄），
    /// 或调用 [`unlock`] 方法，都会释放这个锁。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 此函数目前在 Unix 上对应带 `LOCK_EX` 标志的 `flock` 函数，
    /// 在 Windows 上对应带 `LOCKFILE_EXCLUSIVE_LOCK` 标志的 `LockFileEx` 函数。注意，
    /// 这在[未来可能改变][changes]。
    ///
    /// 在 Windows 上，如果打开文件时只启用了追加模式（只能在末尾写入），就不能加锁。要加锁，
    /// 打开文件时请使用 `.read(true)`、`.read(true).append(true)` 或 `.write(true)`。
    ///
    /// [changes]: io#platform-specific-behavior
    ///
    /// [`lock`]: File::lock
    /// [`lock_shared`]: File::lock_shared
    /// [`try_lock`]: File::try_lock
    /// [`try_lock_shared`]: File::try_lock_shared
    /// [`unlock`]: File::unlock
    /// [`read`]: Read::read
    /// [`write`]: Write::write
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let f = File::create("foo.txt")?;
    ///     f.lock()?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "file_lock", since = "1.89.0")]
    pub fn lock(&self) -> io::Result<()> {
        self.inner.lock()
    }

    /// 获取文件的共享锁（不是独占锁，允许多个句柄同时持有）。如果暂时拿不到，就一直等。
    ///
    /// 此方法会获取共享锁。本进程或其他进程中，指向同一文件的多个文件句柄（访问文件的凭据）
    /// 可以同时持有共享锁，但*其他*文件句柄不能同时
    /// 持有独占锁。
    /// 如果这个文件句柄或文件描述符（系统给文件的编号），或它的副本，已经持有锁，
    /// 具体会怎样并无规定，取决于平台，也可能
    /// 死锁（一直等下去）。但只要此方法返回成功，就已经拿到了共享锁。
    ///
    /// 这可能是建议锁（由程序自愿遵守），也可能是强制锁（由系统强制执行）。它是为配合 [`lock`]、
    /// [`try_lock`]、[`lock_shared`]、[`try_lock_shared`] 和 [`unlock`] 使用而设计的。它会怎样影响
    /// [`read`] 和 [`write`] 等其他方法，取决于平台。不持有锁的一方
    /// 可能会阻塞，也可能不会。
    ///
    /// 当这个文件（以及从它复制或继承的任何其他文件描述符/句柄）
    /// 被关闭时，或者当 [`unlock`] 方法被调用时，锁就会被释放。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前对应于 Unix 上的 `flock` 函数（带 `LOCK_SH` 标志），
    /// 以及 Windows 上的 `LockFileEx` 函数。注意，这一点
    /// [将来可能会变][changes]。
    ///
    /// 在 Windows 上，如果文件只是以追加模式打开的，给它加锁就会失败。要给一个文件加锁，
    /// 请用 `.read(true)`、`.read(true).append(true)` 或 `.write(true)` 之一打开它。
    ///
    /// [changes]: io#platform-specific-behavior
    ///
    /// [`lock`]: File::lock
    /// [`lock_shared`]: File::lock_shared
    /// [`try_lock`]: File::try_lock
    /// [`try_lock_shared`]: File::try_lock_shared
    /// [`unlock`]: File::unlock
    /// [`read`]: Read::read
    /// [`write`]: Write::write
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let f = File::open("foo.txt")?;
    ///     f.lock_shared()?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "file_lock", since = "1.89.0")]
    pub fn lock_shared(&self) -> io::Result<()> {
        self.inner.lock_shared()
    }

    /// 尝试获取这个文件上的一个独占锁。
    ///
    /// 如果这个文件上已经持有了一个不同的锁，就返回 `Err(TryLockError::WouldBlock)`，前提是这个锁是
    /// 通过另一个句柄/描述符持有的。
    ///
    /// 这会获取一个独占锁；在这个进程或任何其他
    /// 进程中，指向这个文件的其他文件句柄都不能获取另一个锁。
    ///
    /// 这个锁可能是建议锁（由程序自愿遵守），也可能是强制锁（由系统强制执行）。这个锁旨在和 [`lock`]、
    /// [`try_lock`]、[`lock_shared`]、[`try_lock_shared`] 和 [`unlock`] 配合使用。它和
    /// 其他方法（例如 [`read`] 和 [`write`]）的交互是平台特有的，它可能
    /// 导致没有持锁者阻塞，也可能不会。
    ///
    /// 如果这个文件句柄/描述符或它的一个克隆已经持有一个锁，确切的行为
    /// 是未指定的，并且取决于平台，包括可能发生死锁。
    /// 不过，如果这个方法返回 `Ok(())`，那么它就已经获取了一个独占锁。
    ///
    /// 如果这个文件不是以写模式打开的，这个函数是否返回一个错误是未指定的。
    ///
    /// 当这个文件（以及从它复制或继承的任何其他文件描述符/句柄）
    /// 被关闭时，或者当 [`unlock`] 方法被调用时，锁就会被释放。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前对应于 Unix 上的 `flock` 函数（带 `LOCK_EX` 和
    /// `LOCK_NB` 标志），以及 Windows 上的 `LockFileEx` 函数（带 `LOCKFILE_EXCLUSIVE_LOCK`
    /// 和 `LOCKFILE_FAIL_IMMEDIATELY` 标志）。注意，这一点
    /// [将来可能会变][changes]。
    ///
    /// 在 Windows 上，如果文件只是以追加模式打开的，给它加锁就会失败。要给一个文件加锁，
    /// 请用 `.read(true)`、`.read(true).append(true)` 或 `.write(true)` 之一打开它。
    ///
    /// [changes]: io#platform-specific-behavior
    ///
    /// [`lock`]: File::lock
    /// [`lock_shared`]: File::lock_shared
    /// [`try_lock`]: File::try_lock
    /// [`try_lock_shared`]: File::try_lock_shared
    /// [`unlock`]: File::unlock
    /// [`read`]: Read::read
    /// [`write`]: Write::write
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::{File, TryLockError};
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let f = File::create("foo.txt")?;
    ///     // Explicit handling of the WouldBlock error
    ///     match f.try_lock() {
    ///         Ok(_) => (),
    ///         Err(TryLockError::WouldBlock) => (), // Lock not acquired
    ///         Err(TryLockError::Error(err)) => return Err(err),
    ///     }
    ///     // Alternately, propagate the error as an io::Error
    ///     f.try_lock()?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "file_lock", since = "1.89.0")]
    pub fn try_lock(&self) -> Result<(), TryLockError> {
        self.inner.try_lock()
    }

    /// 尝试获取这个文件上的一个共享（非独占）锁。
    ///
    /// 如果这个文件上已经持有了一个不同的锁，就返回 `Err(TryLockError::WouldBlock)`，前提是这个锁是
    /// 通过另一个句柄/描述符持有的。
    ///
    /// 这会获取一个共享锁；在这个进程或任何其他进程中，可以有多个
    /// 文件句柄持有一个共享锁，但同一时刻不能有任何句柄持有独占锁。
    ///
    /// 这个锁可能是建议锁（由程序自愿遵守），也可能是强制锁（由系统强制执行）。这个锁旨在和 [`lock`]、
    /// [`try_lock`]、[`lock_shared`]、[`try_lock_shared`] 和 [`unlock`] 配合使用。它和
    /// 其他方法（例如 [`read`] 和 [`write`]）的交互是平台特有的，它可能
    /// 导致没有持锁者阻塞，也可能不会。
    ///
    /// 如果这个文件句柄或它的一个克隆已经持有一个锁，确切的行为
    /// 是未指定的，并且取决于平台，包括可能发生死锁。
    /// 不过，如果这个方法返回 `Ok(())`，那么它就已经获取了一个共享锁。
    ///
    /// 当这个文件（以及从它复制或继承的任何其他文件描述符/句柄）
    /// 被关闭时，或者当 [`unlock`] 方法被调用时，锁就会被释放。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前对应于 Unix 上的 `flock` 函数（带 `LOCK_SH` 和
    /// `LOCK_NB` 标志），以及 Windows 上的 `LockFileEx` 函数（带
    /// `LOCKFILE_FAIL_IMMEDIATELY` 标志）。注意，这一点
    /// [将来可能会变][changes]。
    ///
    /// 在 Windows 上，如果文件只是以追加模式打开的，给它加锁就会失败。要给一个文件加锁，
    /// 请用 `.read(true)`、`.read(true).append(true)` 或 `.write(true)` 之一打开它。
    ///
    /// [changes]: io#platform-specific-behavior
    ///
    /// [`lock`]: File::lock
    /// [`lock_shared`]: File::lock_shared
    /// [`try_lock`]: File::try_lock
    /// [`try_lock_shared`]: File::try_lock_shared
    /// [`unlock`]: File::unlock
    /// [`read`]: Read::read
    /// [`write`]: Write::write
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::{File, TryLockError};
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let f = File::open("foo.txt")?;
    ///     // Explicit handling of the WouldBlock error
    ///     match f.try_lock_shared() {
    ///         Ok(_) => (),
    ///         Err(TryLockError::WouldBlock) => (), // Lock not acquired
    ///         Err(TryLockError::Error(err)) => return Err(err),
    ///     }
    ///     // Alternately, propagate the error as an io::Error
    ///     f.try_lock_shared()?;
    ///
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "file_lock", since = "1.89.0")]
    pub fn try_lock_shared(&self) -> Result<(), TryLockError> {
        self.inner.try_lock_shared()
    }

    /// 释放这个文件上的所有锁。
    ///
    /// 当这个文件（以及从它复制或继承的任何其他文件描述符/句柄）
    /// 被关闭时，所有的锁都会被释放。这个方法允许在不关闭
    /// 文件的情况下释放锁。
    ///
    /// 如果目前没有通过这个文件描述符/句柄持有任何锁，这个方法可能会返回一个
    /// 错误，也可能不做任何动作就成功返回。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前对应于 Unix 上带 `LOCK_UN` 标志的 `flock` 函数，
    /// 以及 Windows 上的 `UnlockFile` 函数。注意，这一点
    /// [将来可能会变][changes]。
    ///
    /// 在 Windows 上，如果文件只是以追加模式打开的，给它加锁就会失败。要给一个文件加锁，
    /// 请用 `.read(true)`、`.read(true).append(true)` 或 `.write(true)` 之一打开它。
    ///
    /// [changes]: io#platform-specific-behavior
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let f = File::open("foo.txt")?;
    ///     f.lock()?;
    ///     f.unlock()?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "file_lock", since = "1.89.0")]
    pub fn unlock(&self) -> io::Result<()> {
        self.inner.unlock()
    }

    /// 截断或扩展底层文件，把这个
    /// 文件的大小更新为 `size`。
    ///
    /// 如果 `size` 小于文件当前的大小，那么文件会
    /// 被缩小。如果它大于文件当前的大小，那么文件会
    /// 被扩展到 `size`，并且所有中间的数据会被
    /// 用 0 来填充。
    ///
    /// 文件的光标不会被改变。特别是，如果光标原来在
    /// 末尾，而文件被这个操作缩小了，那么光标现在就会
    /// 超出末尾。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果这个文件不是以写模式打开的，这个函数会返回一个错误。
    /// 另外，如果所需的长度会导致溢出，就会返回 [`std::io::ErrorKind::InvalidInput`](crate::io::ErrorKind::InvalidInput) 错误，
    /// 这种溢出是由于实现的具体细节
    /// 而产生的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut f = File::create("foo.txt")?;
    ///     f.set_len(10)?;
    ///     Ok(())
    /// }
    /// ```
    ///
    /// 注意，这个方法会修改底层文件的内容，
    /// 尽管它的参数是 `&self` 而不是 `&mut self`。
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn set_len(&self, size: u64) -> io::Result<()> {
        self.inner.truncate(size)
    }

    /// 查询底层文件的元数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut f = File::open("foo.txt")?;
    ///     let metadata = f.metadata()?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn metadata(&self) -> io::Result<Metadata> {
        self.inner.file_attr().map(Metadata)
    }

    /// 创建一个新的 `File` 实例，它带有一个不同的操作系统句柄，指向
    /// 和已有的 `File` 实例相同的底层系统资源。
    /// 读取、写入和定位会同时影响这两个 `File` 实例。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 为一个名为 `foo.txt` 的文件创建两个句柄：
    ///
    /// ```no_run
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut file = File::open("foo.txt")?;
    ///     let file_copy = file.try_clone()?;
    ///     Ok(())
    /// }
    /// ```
    ///
    /// 假设有一个名为 `foo.txt` 的文件，内容是 `abcdef\n`，创建
    /// 两个句柄，对其中一个进行定位，然后从
    /// 另一个句柄读取剩下的字节：
    ///
    /// ```no_run
    /// use std::fs::File;
    /// use std::io::SeekFrom;
    /// use std::io::prelude::*;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut file = File::open("foo.txt")?;
    ///     let mut file_copy = file.try_clone()?;
    ///
    ///     file.seek(SeekFrom::Start(3))?;
    ///
    ///     let mut contents = vec![];
    ///     file_copy.read_to_end(&mut contents)?;
    ///     assert_eq!(contents, b"def\n");
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "file_try_clone", since = "1.9.0")]
    pub fn try_clone(&self) -> io::Result<File> {
        Ok(File { inner: self.inner.duplicate()? })
    }

    /// 修改底层文件的权限。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前对应于 Unix 上的 `fchmod` 函数
    /// 和 Windows 上的 `SetFileInformationByHandle` 函数。注意，这一点
    /// [将来可能会变][changes]。
    ///
    /// [changes]: io#platform-specific-behavior
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果用户没有修改底层文件属性的权限，这个函数会返回一个错误。
    /// 在其他一些操作系统特有的、
    /// 未明确说明的情况下，它也可能返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// fn main() -> std::io::Result<()> {
    ///     use std::fs::File;
    ///
    ///     let file = File::open("foo.txt")?;
    ///     let mut perms = file.metadata()?.permissions();
    ///     perms.set_readonly(true);
    ///     file.set_permissions(perms)?;
    ///     Ok(())
    /// }
    /// ```
    ///
    /// 注意，这个方法会修改底层文件的权限，
    /// 尽管它的参数是 `&self` 而不是 `&mut self`。
    #[doc(alias = "fchmod", alias = "SetFileInformationByHandle")]
    #[stable(feature = "set_permissions_atomic", since = "1.16.0")]
    pub fn set_permissions(&self, perm: Permissions) -> io::Result<()> {
        self.inner.set_permissions(perm.0)
    }

    /// 修改底层文件的时间戳。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前对应于 Unix 上的 `futimens` 函数（在 10.13 之前的
    /// macOS 上回退到 `futimes`）和 Windows 上的 `SetFileTime` 函数。注意，这一点
    /// [将来可能会变][changes]。
    ///
    /// 在包括 UNIX 和 Windows 在内的大多数平台上，这个函数也可以修改
    /// 目录的时间戳。要得到一个代表目录的 `File` 以便调用
    /// `set_times`，请用 `File::open` 打开这个目录，不要尝试获取写
    /// 权限。
    ///
    /// [changes]: io#platform-specific-behavior
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果用户没有修改底层文件时间戳的权限，这个函数会返回一个错误。
    /// 在其他一些操作系统特有的、未明确说明的情况下，它也可能返回一个错误。
    ///
    /// 如果操作系统不支持修改一个或多个
    /// 在 `FileTimes` 结构中设置的时间戳，这个函数可能会返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// fn main() -> std::io::Result<()> {
    ///     use std::fs::{self, File, FileTimes};
    ///
    ///     let src = fs::metadata("src")?;
    ///     let dest = File::open("dest")?;
    ///     let times = FileTimes::new()
    ///         .set_accessed(src.accessed()?)
    ///         .set_modified(src.modified()?);
    ///     dest.set_times(times)?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "file_set_times", since = "1.75.0")]
    #[doc(alias = "futimens")]
    #[doc(alias = "futimes")]
    #[doc(alias = "SetFileTime")]
    #[doc(alias = "filetime")]
    pub fn set_times(&self, times: FileTimes) -> io::Result<()> {
        self.inner.set_times(times.0)
    }

    /// 修改底层文件的修改时间。
    ///
    /// 这是 `set_times(FileTimes::new().set_modified(time))` 的别名。
    #[stable(feature = "file_set_times", since = "1.75.0")]
    #[inline]
    pub fn set_modified(&self, time: SystemTime) -> io::Result<()> {
        self.set_times(FileTimes::new().set_modified(time))
    }
}

// In addition to the `impl`s here, `File` also has `impl`s for
// `AsFd`/`From<OwnedFd>`/`Into<OwnedFd>` and
// `AsRawFd`/`IntoRawFd`/`FromRawFd`, on Unix and WASI, and
// `AsHandle`/`From<OwnedHandle>`/`Into<OwnedHandle>` and
// `AsRawHandle`/`IntoRawHandle`/`FromRawHandle` on Windows.

impl AsInner<fs_imp::File> for File {
    #[inline]
    fn as_inner(&self) -> &fs_imp::File {
        &self.inner
    }
}
impl FromInner<fs_imp::File> for File {
    fn from_inner(f: fs_imp::File) -> File {
        File { inner: f }
    }
}
impl IntoInner<fs_imp::File> for File {
    fn into_inner(self) -> fs_imp::File {
        self.inner
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for File {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

/// 表明读完这个文件的剩余部分还需要多少额外的容量。
fn buffer_capacity_required(mut file: &File) -> Option<usize> {
    let size = file.metadata().map(|m| m.len()).ok()?;
    let pos = file.stream_position().ok()?;
    // Don't worry about `usize` overflow because reading will fail regardless
    // in that case.
    Some(size.saturating_sub(pos) as usize)
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Read for &File {
    /// 从这个文件读取一些字节。
    ///
    /// 更多信息请参阅 [`Read::read`] 的文档。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前对应于 Unix 上的 `read` 函数
    /// 和 Windows 上的 `NtReadFile` 函数。注意，这一点[将来
    /// 可能会变][changes]。
    ///
    /// [changes]: io#platform-specific-behavior
    #[inline]
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }

    /// 和 `read` 类似，只是它读取到一个由缓冲区组成的切片里。
    ///
    /// 更多信息请参阅 [`Read::read_vectored`] 的文档。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前对应于 Unix 上的 `readv` 函数，
    /// 在 Windows 上则回退到 `read` 的实现。注意，这一点
    /// [将来可能会变][changes]。
    ///
    /// [changes]: io#platform-specific-behavior
    #[inline]
    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        self.inner.read_vectored(bufs)
    }

    #[inline]
    fn read_buf(&mut self, cursor: BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.inner.read_buf(cursor)
    }

    /// 判断 `File` 是否有一个高效的 `read_vectored` 实现。
    ///
    /// 更多信息请参阅 [`Read::is_read_vectored`] 的文档。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前在 Unix 上返回 `true`，在 Windows 上返回 `false`。
    /// 注意，这一点[将来可能会变][changes]。
    ///
    /// [changes]: io#platform-specific-behavior
    #[inline]
    fn is_read_vectored(&self) -> bool {
        self.inner.is_read_vectored()
    }

    // Reserves space in the buffer based on the file size when available.
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        let size = buffer_capacity_required(self);
        buf.try_reserve(size.unwrap_or(0))?;
        io::default_read_to_end(self, buf, size)
    }

    // Reserves space in the buffer based on the file size when available.
    fn read_to_string(&mut self, buf: &mut String) -> io::Result<usize> {
        let size = buffer_capacity_required(self);
        buf.try_reserve(size.unwrap_or(0))?;
        io::default_read_to_string(self, buf, size)
    }
}
#[stable(feature = "rust1", since = "1.0.0")]
impl Write for &File {
    /// 向这个文件写入一些字节。
    ///
    /// 更多信息请参阅 [`Write::write`] 的文档。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前对应于 Unix 上的 `write` 函数
    /// 和 Windows 上的 `NtWriteFile` 函数。注意，这一点[将来
    /// 可能会变][changes]。
    ///
    /// [changes]: io#platform-specific-behavior
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    /// 和 `write` 类似，只是它写入的是一个由缓冲区组成的切片。
    ///
    /// 更多信息请参阅 [`Write::write_vectored`] 的文档。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前对应于 Unix 上的 `writev` 函数，
    /// 在 Windows 上则回退到 `write` 的实现。注意，这一点
    /// [将来可能会变][changes]。
    ///
    /// [changes]: io#platform-specific-behavior
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.inner.write_vectored(bufs)
    }

    /// 判断 `File` 是否有一个高效的 `write_vectored` 实现。
    ///
    /// 更多信息请参阅 [`Write::is_write_vectored`] 的文档。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前在 Unix 上返回 `true`，在 Windows 上返回 `false`。
    /// 注意，这一点[将来可能会变][changes]。
    ///
    /// [changes]: io#platform-specific-behavior
    #[inline]
    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    /// 刷新这个文件，确保所有被中途缓冲起来的内容
    /// 都到达它们的目的地。
    ///
    /// 更多信息请参阅 [`Write::flush`] 的文档。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 由于 `File` 结构体不包含任何缓冲区，这个函数
    /// 目前在 Unix 和 Windows 上什么也不做。注意，这一点[将来
    /// 可能会变][changes]。
    ///
    /// [changes]: io#platform-specific-behavior
    #[inline]
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
#[stable(feature = "rust1", since = "1.0.0")]
impl Seek for &File {
    /// 在一个文件中定位（seek）到某个以字节计的偏移量。
    ///
    /// 更多信息请参阅 [`Seek::seek`] 的文档。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前对应于 Unix 上的 `lseek64` 函数
    /// 和 Windows 上的 `SetFilePointerEx` 函数。注意，这一点[将来
    /// 可能会变][changes]。
    ///
    /// [changes]: io#platform-specific-behavior
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.inner.seek(pos)
    }

    /// 返回这个文件的长度（以字节计）。
    ///
    /// 更多信息请参阅 [`Seek::stream_len`] 的文档。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 这个函数目前对应于 Linux 上的 `statx` 函数
    /// （带有回退方案）和 Windows 上的 `GetFileSizeEx` 函数。注意，这一点
    /// [将来可能会变][changes]。
    ///
    /// [changes]: io#platform-specific-behavior
    fn stream_len(&mut self) -> io::Result<u64> {
        if let Some(result) = self.inner.size() {
            return result;
        }
        io::stream_len_default(self)
    }

    fn stream_position(&mut self) -> io::Result<u64> {
        self.inner.tell()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Read for File {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        (&*self).read(buf)
    }
    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        (&*self).read_vectored(bufs)
    }
    fn read_buf(&mut self, cursor: BorrowedCursor<'_, u8>) -> io::Result<()> {
        (&*self).read_buf(cursor)
    }
    #[inline]
    fn is_read_vectored(&self) -> bool {
        (&self).is_read_vectored()
    }
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        (&*self).read_to_end(buf)
    }
    fn read_to_string(&mut self, buf: &mut String) -> io::Result<usize> {
        (&*self).read_to_string(buf)
    }
}
#[stable(feature = "rust1", since = "1.0.0")]
impl Write for File {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&*self).write(buf)
    }
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        (&*self).write_vectored(bufs)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        (&self).is_write_vectored()
    }
    #[inline]
    fn flush(&mut self) -> io::Result<()> {
        (&*self).flush()
    }
}
#[stable(feature = "rust1", since = "1.0.0")]
impl Seek for File {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        (&*self).seek(pos)
    }
    fn stream_len(&mut self) -> io::Result<u64> {
        (&*self).stream_len()
    }
    fn stream_position(&mut self) -> io::Result<u64> {
        (&*self).stream_position()
    }
}
#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
impl crate::io::IoHandle for File {}

impl Dir {
    /// 尝试以只读模式打开位于 `path` 的目录。
    ///
    /// 这个函数打开的是一个目录。要打开文件，请参阅 [`File::open`]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `path` 指向的不是一个已存在的目录，这个函数会返回一个错误。
    /// 也可能按照 [`OpenOptions::open`] 的说明返回其他错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::{fs::Dir, io};
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let dir = Dir::open("foo")?;
    ///     let mut f = dir.open_file("bar.txt")?;
    ///     let contents = io::read_to_string(f)?;
    ///     assert_eq!(contents, "Hello, world!");
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn open<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        fs_imp::Dir::open(path.as_ref(), &OpenOptions::new().read(true).0)
            .map(|inner| Self { inner })
    }

    /// 尝试按照 `opts` 打开位于 `path` 的目录。
    ///
    /// 这个函数打开的是一个目录。要打开文件，请参阅 [`File::open`]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `path` 指向的不是一个已存在的目录，这个函数会返回一个错误。
    /// 也可能按照 [`OpenOptions::open`] 的说明返回其他错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::{fs::{Dir, OpenOptions}, io};
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let dir = Dir::open_with("foo", &OpenOptions::new().read(true))?;
    ///     let mut f = dir.open_file("bar.txt")?;
    ///     let contents = io::read_to_string(f)?;
    ///     assert_eq!(contents, "Hello, world!");
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn open_with<P: AsRef<Path>>(path: P, opts: &OpenOptions) -> io::Result<Self> {
        fs_imp::Dir::open(path.as_ref(), &opts.0).map(|inner| Self { inner })
    }

    /// 尝试以遍历所需的最低权限打开位于 `path` 的目录。
    ///
    /// 这个函数请求的权限保证足以打开一个子
    /// 文件或文件夹，但不一定足以列出所有的子项。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数可能会按照 [`OpenOptions::open`] 的说明返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::{fs::Dir, io};
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let foo = Dir::open_for_traversal("foo")?;
    ///     let foobar = foo.open_dir("bar")?;
    ///     let mut foobarbaz = foobar.open_file("baz")?;
    ///     let contents = io::read_to_string(foobarbaz)?;
    ///     assert_eq!(contents, "Hello, world!");
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn open_for_traversal<P: AsRef<Path>>(path: P) -> io::Result<Self> {
        fs_imp::Dir::open_for_traversal(path.as_ref()).map(|inner| Self { inner })
    }

    /// 查询底层目录的元数据。
    ///
    /// 这相当于 `dir.metadata(".")`，但可能更高效。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::fs::Dir;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let dir = Dir::open("foo")?;
    ///     let metadata = dir.self_metadata()?;
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn self_metadata(&self) -> io::Result<Metadata> {
        self.inner.self_metadata().map(Metadata)
    }

    /// 尝试以只读模式打开一个相对于这个目录的文件。
    ///
    /// 这个函数把 `path` 解释为相对于 `self` 提供的目录的路径。要打开一个
    /// 相对于当前工作目录的文件，或者位于绝对路径的文件，请参阅 [`File::open`]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `path` 指向的不是一个已存在的文件，这个函数会返回一个错误。
    /// 也可能按照 [`OpenOptions::open`] 的说明返回其他错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::{fs::Dir, io};
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let dir = Dir::open("foo")?;
    ///     let mut f = dir.open_file("bar.txt")?;
    ///     let contents = io::read_to_string(f)?;
    ///     assert_eq!(contents, "Hello, world!");
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn open_file<P: AsRef<Path>>(&self, path: P) -> io::Result<File> {
        self.inner
            .open_file(path.as_ref(), &OpenOptions::new().read(true).0)
            .map(|f| File { inner: f })
    }

    /// 尝试按照 `opts` 打开一个相对于这个目录的文件。
    ///
    /// 这个函数把 `path` 解释为相对于 `self` 提供的目录的路径。要打开一个
    /// 相对于当前工作目录的文件，或者位于绝对路径的文件，请参阅 [`File::open`]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `path` 指向的不是一个已存在的文件，这个函数会返回一个错误。
    /// 也可能按照 [`OpenOptions::open`] 的说明返回其他错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::{fs::{Dir, OpenOptions}, io::{self, Write}};
    ///
    /// fn main() -> io::Result<()> {
    ///     let dir = Dir::open("foo")?;
    ///     let mut opts = OpenOptions::new();
    ///     opts.read(true).write(true);
    ///     let mut f = dir.open_file_with("bar.txt", &opts)?;
    ///     f.write_all(b"Hello, world!")?;
    ///     let contents = io::read_to_string(f)?;
    ///     assert_eq!(contents, "Hello, world!");
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn open_file_with<P: AsRef<Path>>(&self, path: P, opts: &OpenOptions) -> io::Result<File> {
        self.inner.open_file(path.as_ref(), &opts.0).map(|f| File { inner: f })
    }

    /// 尝试删除一个相对于这个目录的文件。
    ///
    /// 这个函数把 `path` 解释为相对于 `self` 提供的目录的路径。要删除一个
    /// 相对于当前工作目录的文件，或者位于绝对路径的文件，请参阅 [`fs::remove_file`][remove_file]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `path` 指向的不是一个已存在的文件，这个函数会返回一个错误。
    /// 也可能按照 [`OpenOptions::open`] 的说明返回其他错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::fs::Dir;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let dir = Dir::open("foo")?;
    ///     dir.remove_file("bar.txt")?;
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn remove_file<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
        self.inner.remove_file(path.as_ref())
    }

    /// 尝试把一个相对于这个目录的文件或目录重命名为新的名字，如果
    /// 目标文件存在就替换它。
    ///
    /// 这个函数把 `from` 解释为相对于 `self` 提供的目录的路径，把 `to` 解释为相对于
    /// `to_dir` 提供的目录的路径。要重命名一个相对于当前工作目录的文件，或者位于绝对路径的文件，请参阅 [`fs::rename`][rename]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `from` 指向的不是一个已存在的文件或目录，这个函数会返回一个错误。
    /// 也可能按照 [`OpenOptions::open`] 的说明返回其他错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::fs::Dir;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let dir = Dir::open("foo")?;
    ///     dir.rename("bar.txt", &dir, "quux.txt")?;
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(
        &self,
        from: P,
        to_dir: &Self,
        to: Q,
    ) -> io::Result<()> {
        self.inner.rename(from.as_ref(), &to_dir.inner, to.as_ref())
    }

    /// 尝试创建一个相对于这个目录的目录。
    ///
    /// 这个函数把 `path` 解释为相对于 `self` 提供的目录的路径。要创建一个
    /// 相对于当前工作目录的目录，或者位于绝对路径的目录，请参阅
    /// [`fs::create_dir`][crate::fs::create_dir]。
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn create_dir<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
        self.inner.create_dir(path.as_ref())
    }

    /// 尝试以只读模式打开一个相对于这个目录的目录。
    ///
    /// 这个函数把 `path` 解释为相对于 `self` 提供的目录的路径。要打开一个
    /// 相对于当前工作目录的目录，或者位于绝对路径的目录，请参阅 [`Dir::open`]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `path` 指向的不是一个已存在的目录，这个函数会返回一个错误。
    /// 也可能按照 [`OpenOptions::open`] 的说明返回其他错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::{fs::Dir};
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let dir = Dir::open("foo")?;
    ///     let foobar = dir.open_dir("bar")?;
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn open_dir<P: AsRef<Path>>(&self, path: P) -> io::Result<Self> {
        self.inner
            .open_dir(path.as_ref(), &OpenOptions::new().read(true).0)
            .map(|inner| Self { inner })
    }

    /// 尝试按照 `opts` 打开一个相对于这个目录的目录。
    ///
    /// 这个函数把 `path` 解释为相对于 `self` 提供的目录的路径。要打开一个
    /// 相对于当前工作目录的目录，或者位于绝对路径的目录，请参阅 [`Dir::open`]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数会按照 [`OpenOptions::open`] 的说明返回错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::fs::{Dir, OpenOptions};
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let dir = Dir::open("foo")?;
    ///     let foobar_w = dir.open_dir_with("bar", &OpenOptions::new().write(true))?;
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn open_dir_with<P: AsRef<Path>>(&self, path: P, opts: &OpenOptions) -> io::Result<Self> {
        self.inner.open_dir(path.as_ref(), &opts.0).map(|inner| Self { inner })
    }

    /// 尝试删除一个相对于这个目录的目录。
    ///
    /// 这个函数把 `path` 解释为相对于 `self` 提供的目录的路径。要删除一个
    /// 相对于当前工作目录的目录，或者位于绝对路径的目录，请参阅
    /// [`fs::remove_dir`][crate::fs::remove_dir]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `path` 指向的不是一个已存在的目录，这个函数会返回一个错误。
    /// 也可能按照 [`OpenOptions::open`] 的说明返回其他错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::{fs::Dir};
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let dir = Dir::open("foo")?;
    ///     dir.remove_dir("bar")?;
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn remove_dir<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
        self.inner.remove_dir(path.as_ref())
    }

    /// 创建一个新的 `Dir` 实例，它和已有的
    /// `Dir` 实例共享同一个底层目录句柄。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 为一个名为 `foo` 的目录创建两个句柄：
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::fs::Dir;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let dir = Dir::open("foo")?;
    ///     let dir_copy = dir.try_clone()?;
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn try_clone(&self) -> io::Result<Self> {
        Ok(Dir { inner: self.inner.duplicate()? })
    }

    /// 查询文件系统，以获取一个文件、目录等相对于这个
    /// 目录的信息。
    ///
    /// 这个函数会穿过符号链接去查询目标文件的信息。
    /// 要在不跟随符号链接的情况下查询路径本身的元数据，请使用
    /// [`symlink_metadata`][Self::symlink_metadata]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::fs::Dir;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let dir = Dir::open("foo")?;
    ///     let metadata = dir.metadata("subdir/file.txt")?;
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn metadata<P: AsRef<Path>>(&self, path: P) -> io::Result<Metadata> {
        self.inner.metadata(path.as_ref()).map(Metadata)
    }

    /// 查询文件系统，以获取一个文件、目录等相对于这个
    /// 目录的信息。
    ///
    /// 这个函数会返回这个路径本身的 [`Metadata`]，而不会穿过
    /// 符号链接去到解析后的目标文件。对一个是文件或
    /// 目录（不是符号链接）的路径使用这个函数，它的行为和 [`metadata`][Self::metadata] 相同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(dirfd)]
    /// use std::fs::Dir;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let dir = Dir::open("foo")?;
    ///     let metadata = dir.symlink_metadata("subdir/file.txt")?;
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn symlink_metadata<P: AsRef<Path>>(&self, path: P) -> io::Result<Metadata> {
        self.inner.symlink_metadata(path.as_ref()).map(Metadata)
    }
}

impl AsInner<fs_imp::Dir> for Dir {
    #[inline]
    fn as_inner(&self) -> &fs_imp::Dir {
        &self.inner
    }
}
impl FromInner<fs_imp::Dir> for Dir {
    fn from_inner(f: fs_imp::Dir) -> Dir {
        Dir { inner: f }
    }
}
impl IntoInner<fs_imp::Dir> for Dir {
    fn into_inner(self) -> fs_imp::Dir {
        self.inner
    }
}

#[unstable(feature = "dirfd", issue = "120426")]
impl fmt::Debug for Dir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

impl OpenOptions {
    /// 创建一套空白的、可以配置的新选项。
    ///
    /// 所有选项最初都被设为 `false`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::OpenOptions;
    ///
    /// let mut options = OpenOptions::new();
    /// let file = options.read(true).open("foo.txt");
    /// ```
    #[cfg_attr(not(test), rustc_diagnostic_item = "open_options_new")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub fn new() -> Self {
        OpenOptions(fs_imp::OpenOptions::new())
    }

    /// 设置读权限的选项。
    ///
    /// 这个选项为 true 时，表示文件在打开后应该
    /// 是 `read`（可读）的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::OpenOptions;
    ///
    /// let file = OpenOptions::new().read(true).open("foo.txt");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn read(&mut self, read: bool) -> &mut Self {
        self.0.read(read);
        self
    }

    /// 设置写权限的选项。
    ///
    /// 这个选项为 true 时，表示文件在打开后应该
    /// 是 `write`（可写）的。
    ///
    /// 如果这个文件已经存在，对它的任何写调用都会覆盖它的
    /// 内容，而不截断它。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::OpenOptions;
    ///
    /// let file = OpenOptions::new().write(true).open("foo.txt");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn write(&mut self, write: bool) -> &mut Self {
        self.0.write(write);
        self
    }

    /// 设置追加模式的选项。
    ///
    /// 这个选项为 true 时，意味着写入会追加到文件末尾，而不是覆盖
    /// 原来的内容。当 `append` 为 true 时，`write` 设置会被忽略，也就是说，
    /// `.write(true).append(true).open(...)` 和 `.append(true).open(...)` 的效果相同。
    ///
    /// 追加模式保证写入会被定位到文件当前的末尾，
    /// 即使有其他进程或线程在往同一个文件追加内容。这是
    /// <code>[seek]\([SeekFrom]::[End]\(0))</code> 后面跟一个 `write()` 的无竞态版本，
    /// 即使有并发的写者也能正确工作。
    ///
    /// 请记住，这不一定会保证由
    /// 不同进程或线程追加的数据不会交错。一次
    /// 单独的 `write()` 调用接受的数据量取决于操作系统和文件系统。
    /// 一次成功的 `write()` 可以只写入给定数据的一部分，所以即使
    /// 你小心地在一次 `write()` 调用中提供整条消息，
    /// 也不保证它会完整地被写出去。如果你依赖文件系统
    /// 在一次写入中接受整条消息，请确保所有属于
    /// 一起的数据都在一次操作中被写入。这可以通过在把字符串传给
    /// [`write()`] 之前把它们拼接起来做到。
    ///
    /// 如果一个文件同时以读权限和追加权限打开，要注意在打开之后，
    /// 以及在每次写入之后，读取的位置可能被设在
    /// 文件末尾。所以，在写入之前，请保存当前位置（使用
    /// <code>[Seek]::[stream_position]</code>），并在下一次读取之前恢复它。
    ///
    /// ## <a id="note"></a>注意
    ///
    /// 如果这个文件不存在，这个函数不会创建它。要创建它，请使用
    /// [`OpenOptions::create`] 方法。
    ///
    /// [`write()`]: Write::write "io::Write::write"
    /// [`flush()`]: Write::flush "io::Write::flush"
    /// [stream_position]: Seek::stream_position "io::Seek::stream_position"
    /// [seek]: Seek::seek "io::Seek::seek"
    /// [Current]: SeekFrom::Current "io::SeekFrom::Current"
    /// [End]: SeekFrom::End "io::SeekFrom::End"
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::OpenOptions;
    ///
    /// let file = OpenOptions::new().append(true).open("foo.txt");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn append(&mut self, append: bool) -> &mut Self {
        self.0.append(append);
        self
    }

    /// 设置截断一个已有文件的选项。
    ///
    /// 如果在把这个选项设为 true 的情况下成功打开了一个文件，而它已经存在，
    /// 就会把这个文件截断为 0 长度。
    ///
    /// 截断要起作用，文件必须以写权限打开。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::OpenOptions;
    ///
    /// let file = OpenOptions::new().write(true).truncate(true).open("foo.txt");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn truncate(&mut self, truncate: bool) -> &mut Self {
        self.0.truncate(truncate);
        self
    }

    /// 设置创建一个新文件的选项，如果它已经存在就打开它。
    ///
    /// 要让文件被创建，必须使用 [`OpenOptions::write`] 或
    /// [`OpenOptions::append`] 访问权限。
    ///
    /// 另请参阅 [`std::fs::write()`][self::write]，这是一个简单的函数，
    /// 用来创建一个带有给定数据的文件。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果设置了 `.create(true)` 却没有设置 `.write(true)` 或 `.append(true)`，
    /// 调用 [`open`](Self::open) 会失败，并返回一个 [`InvalidInput`](io::ErrorKind::InvalidInput) 错误。
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::OpenOptions;
    ///
    /// let file = OpenOptions::new().write(true).create(true).open("foo.txt");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn create(&mut self, create: bool) -> &mut Self {
        self.0.create(create);
        self
    }

    /// 设置创建一个新文件的选项，如果它已经存在就失败。
    ///
    /// 目标位置不允许存在任何文件，也不允许存在（悬空的）符号链接。这样，
    /// 如果调用成功，就能保证返回的文件是新的。
    /// 如果目标位置已经存在一个文件，创建新文件就会失败，并返回 [`AlreadyExists`]
    /// 或者根据具体情况返回另一个错误。请参阅 [`OpenOptions::open`]，
    /// 那里有一个不完整的可能错误列表。
    ///
    /// 这个选项很有用，因为它是原子的。否则，在检查
    /// 某个文件是否存在和创建一个新文件之间，这个文件可能已经被
    /// 另一个进程创建了（这是一种 [TOCTOU] 竞态条件 / 攻击）。
    ///
    /// 如果设置了 `.create_new(true)`，[`.create()`] 和 [`.truncate()`] 会被
    /// 忽略。
    ///
    /// 要创建
    /// 一个新文件，文件必须以写权限或追加权限打开。
    ///
    /// [`.create()`]: OpenOptions::create
    /// [`.truncate()`]: OpenOptions::truncate
    /// [`AlreadyExists`]: io::ErrorKind::AlreadyExists
    /// [TOCTOU]: self#time-of-check-to-time-of-use-toctou
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::OpenOptions;
    ///
    /// let file = OpenOptions::new().write(true)
    ///                              .create_new(true)
    ///                              .open("foo.txt");
    /// ```
    #[stable(feature = "expand_open_options2", since = "1.9.0")]
    pub fn create_new(&mut self, create_new: bool) -> &mut Self {
        self.0.create_new(create_new);
        self
    }

    /// 设置打开文件时*不*跟随符号链接的选项。
    ///
    /// 如果设置了这个选项，那么当文件是一个符号链接时，打开它就会失败。
    /// 这只影响路径的最后一个组件；路径中更前面的目录符号链接
    /// 仍然会像平常一样工作。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 在支持的系统上（包括 Windows 和一些基于 UNIX 的操作系统），这个检查会
    /// 作为文件名解析的一部分原子地进行。具体来说，在 UNIX 上这是通过
    /// `O_NOFOLLOW` 标志实现的，在 Windows 上则是通过 `FILE_FLAG_OPEN_REPARSE_POINT` 标志，
    /// 然后在文件打开后做一次符号链接检查。
    ///
    /// 在不支持这样做的时候，这个检查会在打开文件之前进行。在后一种
    /// 情况下，不提供任何 [TOCTOU] 保证。
    ///
    /// [TOCTOU]: self#time-of-check-to-time-of-use-toctou
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(open_options_nofollow)]
    /// use std::fs::OpenOptions;
    ///
    /// let file = OpenOptions::new().read(true).nofollow(true).open("foo.txt");
    /// ```
    #[unstable(feature = "open_options_nofollow", issue = "166352")]
    pub fn nofollow(&mut self, nofollow: bool) -> &mut Self {
        self.0.nofollow(nofollow);
        self
    }

    /// 用 `self` 指定的选项打开位于 `path` 的文件。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数在许多不同的情况下会返回错误。
    /// 这里列出了其中的一些错误条件，以及
    /// 它们对应的 [`io::ErrorKind`]。到 [`io::ErrorKind`] 的映射并不
    /// 属于这个函数的兼容性契约的一部分。
    ///
    /// * [`NotFound`]：指定的文件不存在，而且既没有设置 `create`
    ///   也没有设置 `create_new`。
    /// * [`NotFound`]：文件路径中的某个目录组件
    ///   不存在。
    /// * [`PermissionDenied`]：用户没有权限为这个文件获得指定的
    ///   访问权限。
    /// * [`PermissionDenied`]：用户没有打开指定路径的
    ///   某个目录组件的权限。
    /// * [`AlreadyExists`]：指定了 `create_new`，而这个文件已经
    ///   存在。
    /// * [`InvalidInput`]：无效的打开选项组合（在没有写
    ///   没有写权限、创建时没有写权限或追加权限、
    ///   没有设置任何访问模式等）。
    ///
    /// 下面的这些错误目前不对应任何已有的 [`io::ErrorKind`]：
    /// * 指定的文件路径中的某个目录组件
    ///   实际上并不是目录。
    /// * 文件系统层面的错误：磁盘已满、在只读的文件系统上请求
    ///   写权限、超出磁盘配额、打开的
    ///   文件太多、文件名太长、
    ///   指定路径里的符号链接太多（仅限类 Unix 系统）等。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::OpenOptions;
    ///
    /// let file = OpenOptions::new().read(true).open("foo.txt");
    /// ```
    ///
    /// [`AlreadyExists`]: io::ErrorKind::AlreadyExists
    /// [`InvalidInput`]: io::ErrorKind::InvalidInput
    /// [`NotFound`]: io::ErrorKind::NotFound
    /// [`PermissionDenied`]: io::ErrorKind::PermissionDenied
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn open<P: AsRef<Path>>(&self, path: P) -> io::Result<File> {
        self._open(path.as_ref())
    }

    fn _open(&self, path: &Path) -> io::Result<File> {
        fs_imp::File::open(path, &self.0).map(|inner| File { inner })
    }
}

impl AsInner<fs_imp::OpenOptions> for OpenOptions {
    #[inline]
    fn as_inner(&self) -> &fs_imp::OpenOptions {
        &self.0
    }
}

impl AsInnerMut<fs_imp::OpenOptions> for OpenOptions {
    #[inline]
    fn as_inner_mut(&mut self) -> &mut fs_imp::OpenOptions {
        &mut self.0
    }
}

impl Metadata {
    /// 返回这个元数据对应的文件类型。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// fn main() -> std::io::Result<()> {
    ///     use std::fs;
    ///
    ///     let metadata = fs::metadata("foo.txt")?;
    ///
    ///     println!("{:?}", metadata.file_type());
    ///     Ok(())
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "file_type", since = "1.1.0")]
    pub fn file_type(&self) -> FileType {
        FileType(self.0.file_type())
    }

    /// 如果这个元数据对应的是一个目录，就返回 `true`。这个结果和
    /// [`Metadata::is_file`] 和 [`Metadata::is_symlink`] 的结果是互斥的（也就是说，这三个
    /// 方法中最多只有一个会返回 `true`）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// fn main() -> std::io::Result<()> {
    ///     use std::fs;
    ///
    ///     let metadata = fs::metadata("foo.txt")?;
    ///
    ///     assert!(!metadata.is_dir());
    ///     Ok(())
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn is_dir(&self) -> bool {
        self.file_type().is_dir()
    }

    /// 如果这个元数据对应的是一个普通文件，就返回 `true`。这个结果和
    /// [`Metadata::is_dir`] 和 [`Metadata::is_symlink`] 的结果是互斥的（也就是说，这三个
    /// 方法中最多有一个会返回 `true`）。
    ///
    /// 当目的只是从源读取（或向源写入）时，最
    /// 可靠的测试这个源能否被读取（或写入）的方式是打开
    /// 它。只使用 `is_file` 可能会破坏像 `diff <( prog_a )` 这样的工作流程（例如在
    /// 类 Unix 系统上）。请参阅 [`File::open`] 或
    /// [`OpenOptions::open`]，了解更多信息。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let metadata = fs::metadata("foo.txt")?;
    ///
    ///     assert!(metadata.is_file());
    ///     Ok(())
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn is_file(&self) -> bool {
        self.file_type().is_file()
    }

    /// 如果这个元数据对应的是一个符号链接，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(unix, doc = "```no_run")]
    #[cfg_attr(not(unix), doc = "```ignore")]
    /// use std::fs;
    /// use std::path::Path;
    /// use std::os::unix::fs::symlink;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let link_path = Path::new("link");
    ///     symlink("/origin_does_not_exist/", link_path)?;
    ///
    ///     let metadata = fs::symlink_metadata(link_path)?;
    ///
    ///     assert!(metadata.is_symlink());
    ///     Ok(())
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "is_symlink", since = "1.58.0")]
    pub fn is_symlink(&self) -> bool {
        self.file_type().is_symlink()
    }

    /// 返回这个元数据对应的文件的大小，以字节为单位。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let metadata = fs::metadata("foo.txt")?;
    ///
    ///     assert_eq!(0, metadata.len());
    ///     Ok(())
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn len(&self) -> u64 {
        self.0.size()
    }

    /// 返回这个元数据对应的文件的权限。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let metadata = fs::metadata("foo.txt")?;
    ///
    ///     assert!(!metadata.permissions().readonly());
    ///     Ok(())
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn permissions(&self) -> Permissions {
        Permissions(self.0.perm())
    }

    /// 返回这个元数据里列出的最后修改时间。
    ///
    /// 返回的值对应于 Unix 平台上 `stat` 的 `mtime` 字段
    /// 和 Windows 平台上的 `ftLastWriteTime` 字段。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个字段并非在所有平台上都可用，在不可用的平台上会
    /// 返回一个 `Err`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let metadata = fs::metadata("foo.txt")?;
    ///
    ///     if let Ok(time) = metadata.modified() {
    ///         println!("{time:?}");
    ///     } else {
    ///         println!("Not supported on this platform");
    ///     }
    ///     Ok(())
    /// }
    /// ```
    #[doc(alias = "mtime", alias = "ftLastWriteTime")]
    #[stable(feature = "fs_time", since = "1.10.0")]
    pub fn modified(&self) -> io::Result<SystemTime> {
        self.0.modified().map(FromInner::from_inner)
    }

    /// 返回这个元数据的最后访问时间。
    ///
    /// 返回的值对应于 Unix 平台上 `stat` 的 `atime` 字段
    /// 和 Windows 平台上的 `ftLastAccessTime` 字段。
    ///
    /// 注意，并非所有平台都会更新文件元数据中的
    /// 这个字段，例如 Windows 有一个选项可以禁用在访问文件时
    /// 更新这个时间，Linux 也有类似的 `noatime`。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个字段并非在所有平台上都可用，在不可用的平台上会
    /// 返回一个 `Err`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let metadata = fs::metadata("foo.txt")?;
    ///
    ///     if let Ok(time) = metadata.accessed() {
    ///         println!("{time:?}");
    ///     } else {
    ///         println!("Not supported on this platform");
    ///     }
    ///     Ok(())
    /// }
    /// ```
    #[doc(alias = "atime", alias = "ftLastAccessTime")]
    #[stable(feature = "fs_time", since = "1.10.0")]
    pub fn accessed(&self) -> io::Result<SystemTime> {
        self.0.accessed().map(FromInner::from_inner)
    }

    /// 返回这个元数据里列出的创建时间。
    ///
    /// 返回的值对应于 `statx` 的 `btime` 字段（在
    /// 从 4.11 起的 Linux 内核上）、其他 Unix 平台上 `stat` 的 `birthtime` 字段，
    /// 以及 Windows 平台上的 `ftCreationTime` 字段。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个字段并非在所有平台上都可用，在不可用的平台或文件系统上会
    /// 返回一个 `Err`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let metadata = fs::metadata("foo.txt")?;
    ///
    ///     if let Ok(time) = metadata.created() {
    ///         println!("{time:?}");
    ///     } else {
    ///         println!("Not supported on this platform or filesystem");
    ///     }
    ///     Ok(())
    /// }
    /// ```
    #[doc(alias = "btime", alias = "birthtime", alias = "ftCreationTime")]
    #[stable(feature = "fs_time", since = "1.10.0")]
    pub fn created(&self) -> io::Result<SystemTime> {
        self.0.created().map(FromInner::from_inner)
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for Metadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("Metadata");
        debug.field("file_type", &self.file_type());
        debug.field("permissions", &self.permissions());
        debug.field("len", &self.len());
        if let Ok(modified) = self.modified() {
            debug.field("modified", &modified);
        }
        if let Ok(accessed) = self.accessed() {
            debug.field("accessed", &accessed);
        }
        if let Ok(created) = self.created() {
            debug.field("created", &created);
        }
        debug.finish_non_exhaustive()
    }
}

impl IntoInner<fs_imp::FileAttr> for Metadata {
    fn into_inner(self) -> fs_imp::FileAttr {
        self.0
    }
}

impl AsInner<fs_imp::FileAttr> for Metadata {
    #[inline]
    fn as_inner(&self) -> &fs_imp::FileAttr {
        &self.0
    }
}

impl FromInner<fs_imp::FileAttr> for Metadata {
    fn from_inner(attr: fs_imp::FileAttr) -> Metadata {
        Metadata(attr)
    }
}

impl FileTimes {
    /// 创建一个没有设置任何时间的新的 `FileTimes`。
    ///
    /// 在 [`File::set_times`] 中使用得到的 `FileTimes` 不会修改任何时间戳。
    #[stable(feature = "file_set_times", since = "1.75.0")]
    pub fn new() -> Self {
        Self::default()
    }

    /// 设置一个文件的最后访问时间。
    #[stable(feature = "file_set_times", since = "1.75.0")]
    pub fn set_accessed(mut self, t: SystemTime) -> Self {
        self.0.set_accessed(t.into_inner());
        self
    }

    /// 设置一个文件的最后修改时间。
    #[stable(feature = "file_set_times", since = "1.75.0")]
    pub fn set_modified(mut self, t: SystemTime) -> Self {
        self.0.set_modified(t.into_inner());
        self
    }
}

impl AsInnerMut<fs_imp::FileTimes> for FileTimes {
    fn as_inner_mut(&mut self) -> &mut fs_imp::FileTimes {
        &mut self.0
    }
}

impl Permissions {
    /// 如果这组权限描述的是一个只读（不可写）的文件，就返回 `true`。
    ///
    /// # <a id="note"></a>注意
    ///
    /// 这个函数不考虑访问控制列表（ACL）、Unix 的组
    /// 成员关系以及其他细微的因素。
    /// 因此，不能依靠这个函数的返回值
    /// 来预测读取或写入这个文件的尝试是否真的会成功。
    ///
    /// # Windows
    ///
    /// 在 Windows 上，这会返回 [`FILE_ATTRIBUTE_READONLY`](https://docs.microsoft.com/en-us/windows/win32/fileio/file-attribute-constants)。
    /// 如果设置了 `FILE_ATTRIBUTE_READONLY`，那么对这个文件的写入会失败，
    /// 但用户可能仍然有修改这个标志的权限。如果
    /// *没有*设置 `FILE_ATTRIBUTE_READONLY`，那么写入仍然可能失败，
    /// 原因是缺少写权限。
    /// 这个属性对目录的行为取决于 Windows
    /// 的版本。
    ///
    /// # <a id="unix-including-macos"></a>Unix（包括 macOS）
    ///
    /// 在基于 Unix 的平台上，这会检查所有者、组或其他人中是否有*任何一方*的
    /// 写权限位被设置。它不考虑其他任何因素，包括：
    ///
    /// * 当前用户是否属于这个文件所属的组。
    /// * 由 ACL（访问控制列表）授予的权限。
    /// * `root` 用户可以写入没有设置任何写位的文件。
    /// * 挂载为只读的文件系统上的可写文件。
    ///
    /// [`PermissionsExt`] trait 提供了对权限位的直接访问，
    /// 但它也不读取 ACL。
    ///
    /// [`PermissionsExt`]: crate::os::unix::fs::PermissionsExt
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut f = File::create("foo.txt")?;
    ///     let metadata = f.metadata()?;
    ///
    ///     assert_eq!(false, metadata.permissions().readonly());
    ///     Ok(())
    /// }
    /// ```
    #[must_use = "call `set_readonly` to modify the readonly flag"]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn readonly(&self) -> bool {
        self.0.readonly()
    }

    /// 修改这组权限的只读标志。如果
    /// `readonly` 参数是 `true`，使用得到的 `Permission` 就会
    /// 更新文件权限以禁止写入。反过来，如果它是 `false`，
    /// 使用得到的 `Permission` 就会更新文件权限以允许
    /// 写入。
    ///
    /// 这个操作**不会**修改文件的属性。它只会
    /// 修改这个 `Permissions` 实例中这些属性在内存里的值。
    /// 要修改文件的属性，请使用 [`set_permissions`]
    /// 函数，它把这些属性的修改提交到文件。
    ///
    /// # <a id="note"></a>注意
    ///
    /// 在 Unix 上，`set_readonly(false)` 会让文件变得*所有人可写*。
    /// 在 Unix 上，你可以使用 [`PermissionsExt`] trait 来避免这个问题。
    ///
    /// 它也不考虑访问控制列表（ACL）或 Unix 的组
    /// 成员关系。
    ///
    /// # Windows
    ///
    /// 在 Windows 上，这会设置或清除 [`FILE_ATTRIBUTE_READONLY`](https://docs.microsoft.com/en-us/windows/win32/fileio/file-attribute-constants)。
    /// 如果设置了 `FILE_ATTRIBUTE_READONLY`，那么对这个文件的写入会失败，
    /// 但用户可能仍然有修改这个标志的权限。如果
    /// *没有*设置 `FILE_ATTRIBUTE_READONLY`，那么当
    /// 用户没有写入这个文件的权限时，写入仍然可能失败。
    ///
    /// 在 Windows 7 及更早的版本中，这个属性会阻止删除空
    /// 目录。它不会阻止修改目录的内容。
    /// 在更新的 Windows 版本中，这个属性对目录会被忽略。
    ///
    /// # <a id="unix-including-macos"></a>Unix（包括 macOS）
    ///
    /// 在基于 Unix 的平台上，这会设置或清除
    /// 所有者、组*以及*其他人的写访问位，分别相当于 `chmod a+w <file>`
    /// 或 `chmod a-w <file>`。后者会把写权限
    /// 授予所有用户！在 Unix 上，你可以使用 [`PermissionsExt`] trait
    /// 来避免这个问题。
    ///
    /// [`PermissionsExt`]: crate::os::unix::fs::PermissionsExt
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let f = File::create("foo.txt")?;
    ///     let metadata = f.metadata()?;
    ///     let mut permissions = metadata.permissions();
    ///
    ///     permissions.set_readonly(true);
    ///
    ///     // filesystem doesn't change, only the in memory state of the
    ///     // readonly permission
    ///     assert_eq!(false, metadata.permissions().readonly());
    ///
    ///     // just this particular `permissions`.
    ///     assert_eq!(true, permissions.readonly());
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn set_readonly(&mut self, readonly: bool) {
        self.0.set_readonly(readonly)
    }
}

impl FileType {
    /// 测试这个文件类型是否表示一个目录。
    /// 这个结果和
    /// [`is_file`] 和 [`is_symlink`] 的结果是互斥的；这些
    /// 测试中只有零个或一个能通过。
    ///
    /// [`is_file`]: FileType::is_file
    /// [`is_symlink`]: FileType::is_symlink
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// fn main() -> std::io::Result<()> {
    ///     use std::fs;
    ///
    ///     let metadata = fs::metadata("foo.txt")?;
    ///     let file_type = metadata.file_type();
    ///
    ///     assert_eq!(file_type.is_dir(), false);
    ///     Ok(())
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "file_type", since = "1.1.0")]
    pub fn is_dir(&self) -> bool {
        self.0.is_dir()
    }

    /// 测试这个文件类型是否表示一个普通文件。
    /// 这个结果和
    /// [`is_dir`] 和 [`is_symlink`] 的结果是互斥的；这些
    /// 测试中只有零个或一个能通过。
    ///
    /// 当目的只是从源读取（或向源写入）时，最
    /// 可靠的测试这个源能否被读取（或写入）的方式是打开
    /// 它。只使用 `is_file` 可能会破坏像 `diff <( prog_a )` 这样的工作流程（例如在
    /// 类 Unix 系统上）。请参阅 [`File::open`] 或
    /// [`OpenOptions::open`]，了解更多信息。
    ///
    /// [`is_dir`]: FileType::is_dir
    /// [`is_symlink`]: FileType::is_symlink
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// fn main() -> std::io::Result<()> {
    ///     use std::fs;
    ///
    ///     let metadata = fs::metadata("foo.txt")?;
    ///     let file_type = metadata.file_type();
    ///
    ///     assert_eq!(file_type.is_file(), true);
    ///     Ok(())
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "file_type", since = "1.1.0")]
    pub fn is_file(&self) -> bool {
        self.0.is_file()
    }

    /// 测试这个文件类型是否表示一个符号链接。
    /// 这个结果和
    /// [`is_dir`] 和 [`is_file`] 的结果是互斥的；这些
    /// 测试中只有零个或一个能通过。
    ///
    /// 底层的 [`Metadata`] 结构体需要
    /// 用 [`fs::symlink_metadata`] 函数来获取，而不是
    /// [`fs::metadata`] 函数。[`fs::metadata`] 函数
    /// 会跟随符号链接，所以对于目标文件，[`is_symlink`] 总是
    /// 返回 `false`。
    ///
    /// [`fs::metadata`]: metadata
    /// [`fs::symlink_metadata`]: symlink_metadata
    /// [`is_dir`]: FileType::is_dir
    /// [`is_file`]: FileType::is_file
    /// [`is_symlink`]: FileType::is_symlink
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let metadata = fs::symlink_metadata("foo.txt")?;
    ///     let file_type = metadata.file_type();
    ///
    ///     assert_eq!(file_type.is_symlink(), false);
    ///     Ok(())
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "file_type", since = "1.1.0")]
    pub fn is_symlink(&self) -> bool {
        self.0.is_symlink()
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for FileType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FileType")
            .field("is_file", &self.is_file())
            .field("is_dir", &self.is_dir())
            .field("is_symlink", &self.is_symlink())
            .finish_non_exhaustive()
    }
}

impl AsInner<fs_imp::FileType> for FileType {
    #[inline]
    fn as_inner(&self) -> &fs_imp::FileType {
        &self.0
    }
}

impl FromInner<fs_imp::FilePermissions> for Permissions {
    fn from_inner(f: fs_imp::FilePermissions) -> Permissions {
        Permissions(f)
    }
}

impl AsInner<fs_imp::FilePermissions> for Permissions {
    #[inline]
    fn as_inner(&self) -> &fs_imp::FilePermissions {
        &self.0
    }
}

impl ReadDir {
    /// 返回这个 `ReadDir` 正在读取的目录的一个句柄。
    ///
    /// 只要可能，新的句柄都会以一种无竞态的方式，用
    /// `ReadDir` 所使用的底层句柄来创建。不过，这可能回退到根据
    /// 路径打开一个新句柄，如果文件系统自从 `ReadDir`
    /// 被创建以来发生了变化，这就会有竞态条件。
    // FIXME: before stabilization, ensure that we have a race-free implementation on Windows!
    #[unstable(feature = "dirfd", issue = "120426")]
    pub fn dir(&self) -> io::Result<Dir> {
        self.0.dir().map(|d| Dir { inner: d })
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Iterator for ReadDir {
    type Item = io::Result<DirEntry>;

    fn next(&mut self) -> Option<io::Result<DirEntry>> {
        self.0.next().map(|entry| entry.map(DirEntry))
    }
}

impl DirEntry {
    /// 返回这个条目所代表的文件的完整路径。
    ///
    /// 完整路径是把传给 `read_dir` 的原始路径
    /// 和这个条目的文件名拼接起来得到的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     for entry in fs::read_dir(".")? {
    ///         let dir = entry?;
    ///         println!("{:?}", dir.path());
    ///     }
    ///     Ok(())
    /// }
    /// ```
    ///
    /// 这会打印出类似这样的输出：
    ///
    /// ```text
    /// "./whatever.txt"
    /// "./foo.html"
    /// "./hello_world.rs"
    /// ```
    ///
    /// 当然，确切的文本取决于你在 `.` 里有哪些文件。
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn path(&self) -> PathBuf {
        self.0.path()
    }

    /// 返回这个条目所指向的文件的元数据。
    ///
    /// 如果这个条目指向的是一个符号链接，
    /// 这个函数不会穿过符号链接。要穿过符号链接，请使用 [`fs::metadata`] 或 [`fs::File::metadata`]。
    ///
    /// [`fs::metadata`]: metadata
    /// [`fs::File::metadata`]: File::metadata
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 在 Windows 上，调用这个函数的开销很小（不需要
    /// 额外的系统调用），但在 Unix 平台上，这个函数相当于
    /// 对这个路径调用 `symlink_metadata`。在这种情况下，如果文件已经被重命名或
    /// 替换（自从这个 `DirEntry` 被创建以来），这可能失败，或者返回另一个
    /// 文件的元数据！
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # if cfg!(all(windows, skip_unsupported_miri_tests)) { return; }
    /// use std::fs;
    ///
    /// if let Ok(entries) = fs::read_dir(".") {
    ///     for entry in entries {
    ///         if let Ok(entry) = entry {
    ///             // Here, `entry` is a `DirEntry`.
    ///             if let Ok(metadata) = entry.metadata() {
    ///                 // Now let's show our entry's permissions!
    ///                 println!("{:?}: {:?}", entry.path(), metadata.permissions());
    ///             } else {
    ///                 println!("Couldn't get metadata for {:?}", entry.path());
    ///             }
    ///         }
    ///     }
    /// }
    /// ```
    #[stable(feature = "dir_entry_ext", since = "1.1.0")]
    pub fn metadata(&self) -> io::Result<Metadata> {
        self.0.metadata().map(Metadata)
    }

    /// 返回这个条目所指向的文件的文件类型。
    ///
    /// 如果这个条目指向的是一个符号链接，
    /// 这个函数不会穿过符号链接。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 在 Windows 和大多数 Unix 平台及文件系统上，这个函数没有开销（不需要
    /// 额外的系统调用），但有些 Unix 平台或文件系统可能需要相当于
    /// 调用 `symlink_metadata` 的操作来了解目标文件的类型。在这种情况下，如果
    /// 文件已经被重命名或替换（自从这个 `DirEntry` 被创建以来），这可能失败，或者返回
    /// 另一个文件的文件类型！
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # if cfg!(all(windows, skip_unsupported_miri_tests)) { return; }
    /// use std::fs;
    ///
    /// if let Ok(entries) = fs::read_dir(".") {
    ///     for entry in entries {
    ///         if let Ok(entry) = entry {
    ///             // Here, `entry` is a `DirEntry`.
    ///             if let Ok(file_type) = entry.file_type() {
    ///                 // Now let's show our entry's file type!
    ///                 println!("{:?}: {:?}", entry.path(), file_type);
    ///             } else {
    ///                 println!("Couldn't get file type for {:?}", entry.path());
    ///             }
    ///         }
    ///     }
    /// }
    /// ```
    #[stable(feature = "dir_entry_ext", since = "1.1.0")]
    pub fn file_type(&self) -> io::Result<FileType> {
        self.0.file_type().map(FileType)
    }

    /// 返回这个目录条目的文件名，不包括任何
    /// 前面的路径组件。
    ///
    /// 举个例子，
    /// 对于以下所有路径，这个函数的输出都是 "foo"：
    /// - "./foo"
    /// - "/the/foo"
    /// - "../../foo"
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # if cfg!(all(windows, skip_unsupported_miri_tests)) { return; }
    /// use std::fs;
    ///
    /// if let Ok(entries) = fs::read_dir(".") {
    ///     for entry in entries {
    ///         if let Ok(entry) = entry {
    ///             // Here, `entry` is a `DirEntry`.
    ///             println!("{:?}", entry.file_name());
    ///         }
    ///     }
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "dir_entry_ext", since = "1.1.0")]
    pub fn file_name(&self) -> OsString {
        self.0.file_name()
    }
}

#[stable(feature = "dir_entry_debug", since = "1.13.0")]
impl fmt::Debug for DirEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("DirEntry").field(&self.path()).finish()
    }
}

impl AsInner<fs_imp::DirEntry> for DirEntry {
    #[inline]
    fn as_inner(&self) -> &fs_imp::DirEntry {
        &self.0
    }
}

/// 从文件系统上删除一个文件。
///
/// 注意，并不
/// 保证这个文件会立即被删除（例如，取决于
/// 平台，其他打开的文件描述符可能会阻止立即删除）。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Unix 上的 `unlink` 函数。
/// 在 Windows 上，使用 `DeleteFile`，对于只读文件则使用 `CreateFileW` 和 `SetInformationByHandle`。
/// 注意，这一点[将来可能会变][changes]。
///
/// 在 Windows 上，目前不能用这个函数删除指向目录的符号链接。
/// 请使用 [`remove_dir`] 来做这件事。
///
/// [changes]: io#platform-specific-behavior
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * `path` 指向一个目录。
/// * 这个文件不存在。
/// * 用户没有删除这个文件的权限。
///
/// 这个函数只会返回 `NotFound` 类型的错误，前提是给定的
/// 路径不存在。注意，反过来不成立，
/// 也就是说，如果某个路径不存在，删除它也可能因为
/// 一些原因而失败，例如权限不足。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     fs::remove_file("a.txt")?;
///     Ok(())
/// }
/// ```
#[doc(alias = "rm", alias = "unlink", alias = "DeleteFile")]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_remove_file")]
pub fn remove_file<P: AsRef<Path>>(path: P) -> io::Result<()> {
    fs_imp::remove_file(path.as_ref())
}

/// 给定一个路径，查询文件系统以获取关于一个文件、
/// 目录等的信息。
///
/// 这个函数会穿过符号链接去查询
/// 目标文件的信息。要在不跟随
/// 符号链接的情况下查询路径本身的元数据，请使用 [`symlink_metadata`]。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Unix 上的 `stat` 函数
/// 和 Windows 上的 `GetFileInformationByHandle` 函数。
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * 用户没有对 `path` 执行 `metadata` 调用的权限。
/// * `path` 不存在。
/// * `path` 是一个符号链接，但目标文件无法被解析。
///
/// # <a id="examples"></a>示例
///
/// ```rust,no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     let attr = fs::metadata("/some/file/path.txt")?;
///     // inspect attr ...
///     Ok(())
/// }
/// ```
#[doc(alias = "stat", alias = "GetFileAttributes", alias = "GetFileAttributesEx")]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_metadata")]
pub fn metadata<P: AsRef<Path>>(path: P) -> io::Result<Metadata> {
    fs_imp::metadata(path.as_ref()).map(Metadata)
}

/// 在不跟随符号链接的情况下查询一个文件的元数据。
///
/// 这个函数会返回这个路径本身的 [`Metadata`]，
/// 而不会穿过符号链接去到解析后的目标文件。如果对
/// 一个是文件或目录（不是符号链接）的路径使用这个函数，它的行为
/// 和 [`metadata`] 相同。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Unix 上的 `lstat` 函数
/// 和 Windows 上的 `GetFileInformationByHandle` 函数。
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * 用户没有对 `path` 执行 `metadata` 调用的权限。
/// * `path` 不存在。
///
/// # <a id="examples"></a>示例
///
/// ```rust,no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     let attr = fs::symlink_metadata("/some/file/path.txt")?;
///     // inspect attr ...
///     Ok(())
/// }
/// ```
#[doc(alias = "lstat", alias = "GetFileAttributes", alias = "GetFileAttributesEx")]
#[stable(feature = "symlink_metadata", since = "1.1.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_symlink_metadata")]
pub fn symlink_metadata<P: AsRef<Path>>(path: P) -> io::Result<Metadata> {
    fs_imp::symlink_metadata(path.as_ref()).map(Metadata)
}

/// 把一个文件或目录重命名为新的名字，如果
/// `to` 已经存在，就替换原来的文件。
///
/// 如果新的名字在不同的挂载点上，这是行不通的。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Unix 上的 [rename] 函数，
/// 以及 Windows 上的 `MoveFileExW`（回退到 `SetFileInformationByHandle`）。
/// 确切的行为有所不同：
///
/// - 如果 `to` 不存在，`from` 可以是任何东西。
/// - 在 Unix 上，当 `from` 是一个目录且 `to` 存在时，`to` 必须是一个空目录。
/// - 在 Unix 上，当 `from` 不是一个目录且 `to` 存在时，`to` 不能是一个目录。
/// - 在 Windows 10 版本 1607 及以上，如果
///   文件系统支持 `FileRenameInfoEx`，行为就和 Unix 相同。
/// - 否则，在 Windows 上，`from` 可以是任何东西，但 `to` 不能是一个目录。
///
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
/// [rename]: https://pubs.opengroup.org/onlinepubs/9799919799/functions/rename.html
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * `from` 不存在。
/// * 用户没有查看内容的权限。
/// * `from` 和 `to` 在不同的文件系统上。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     fs::rename("a.txt", "b.txt")?; // Rename a.txt to b.txt
///     Ok(())
/// }
/// ```
#[doc(alias = "mv", alias = "MoveFile", alias = "MoveFileEx")]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_rename")]
pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<()> {
    fs_imp::rename(from.as_ref(), to.as_ref())
}

/// 把一个文件或目录重命名为新的名字，返回 [`AlreadyExists`] 的条件是 `to` 已经
/// 存在。
///
/// 和 [`fs::rename`] 不同，目标永远不会被覆盖。这个检查是作为
/// 同一个操作的一部分进行的，这避免了先检查再重命名的竞态。
///
/// 如果系统在中途崩溃，最后有可能两份文件
/// 都存在，但不应该出现零份副本或者写了一半的文件的情况。
///
/// 如果新的名字在不同的挂载点上，这是行不通的。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于：
///
/// * 在 Linux 和 Android 上，带 `RENAME_NOREPLACE` 的 [renameat2]
/// * 在 Apple 平台上，带 `RENAME_EXCL` 的 `renamex_np`
/// * 在 Windows 上，不带 `MOVEFILE_REPLACE_EXISTING` 标志的 [MoveFileExW]，回退到
///   `SetFileInformationByHandle`
/// * 在其他 Unix 平台和 WASI 上，先 `link` 再 `unlink`
/// * 否则，这个函数返回 [`Unsupported`]
///
/// 在 Linux、Android 和 Apple 平台上，`link` 再 `unlink` 的回退方案也会在运行时
/// 被使用（当内核或文件系统不支持这个标志时），所以适用的是哪一种
/// 在同一台机器的不同文件系统上可能不同。
///
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
/// [renameat2]: https://man7.org/linux/man-pages/man2/renameat2.2.html
/// [MoveFileExW]: https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-movefileexw
/// [`AlreadyExists`]: crate::io::ErrorKind::AlreadyExists
/// [`Unsupported`]: crate::io::ErrorKind::Unsupported
/// [`fs::rename`]: crate::fs::rename
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * `from` 不存在。
/// * 用户没有查看内容的权限。
/// * `from` 和 `to` 在不同的文件系统上。
/// * `to` 已经存在。
/// * 平台不支持这个操作。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// #![feature(rename_noreplace)]
/// use std::fs;
/// use std::io::ErrorKind;
///
/// fn main() -> std::io::Result<()> {
///     // Renames a.txt to b.txt, b.txt does not exist yet.
///     fs::rename_noreplace("a.txt", "b.txt")?;
///
///     // b.txt exists now, so this fails instead of silently overwriting it.
///     let err = fs::rename_noreplace("c.txt", "b.txt").unwrap_err();
///     assert_eq!(err.kind(), ErrorKind::AlreadyExists);
///     Ok(())
/// }
/// ```
#[doc(alias = "renameat2", alias = "renamex_np", alias = "MoveFileEx", alias = "RENAME_NOREPLACE")]
#[unstable(feature = "rename_noreplace", issue = "161427")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_rename_noreplace")]
pub fn rename_noreplace<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<()> {
    fs_imp::rename_noreplace(from.as_ref(), to.as_ref())
}

/// 把一个文件的内容复制到另一个文件。这个函数还会
/// 把原始文件的权限位复制到目标文件。
///
/// 这个函数会**覆盖** `to` 的内容。
///
/// 注意，如果 `from` 和 `to` 指向的是同一个文件，那么这个文件
/// 很可能会被这个操作截断。
///
/// 成功时，会返回复制的总字节数，它等于
/// `metadata` 所报告的 `to` 文件的长度。
///
/// 如果你想把一个文件的内容复制到另一个文件，并且你
/// 使用的是 [`File`]，请参阅 [`io::copy`](io::copy()) 函数。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Unix 中的 `open` 函数，
/// 对 `from` 使用 `O_RDONLY`，对 `to` 使用 `O_WRONLY`、`O_CREAT` 和 `O_TRUNC`。
/// 返回的文件描述符会设置 `O_CLOEXEC`。
///
/// 在 Linux（包括 Android）上，如果可能，这个函数会使用 copy_file_range(2)、
/// sendfile(2) 或 splice(2) 系统调用在文件之间直接
/// 移动数据。
///
/// 在 Windows 上，这个函数目前对应于 `CopyFileEx`。备用
/// NTFS 数据流也会被复制，但只有主流的大小会被
/// 这个函数返回。
///
/// 在 MacOS 上，这个函数对应于 `fclonefileat` 和 `fcopyfile`。
///
/// 注意，平台特有的行为[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * `from` 既不是普通文件，也不是指向普通文件的符号链接。
/// * `from` 不存在。
/// * 当前进程没有读取
///   `from` 或写入 `to` 的权限。
/// * `to` 的父目录不存在。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     fs::copy("foo.txt", "bar.txt")?;  // Copy foo.txt to bar.txt
///     Ok(())
/// }
/// ```
#[doc(alias = "cp")]
#[doc(alias = "copy_file_range")]
#[doc(alias = "CopyFile", alias = "CopyFileEx")]
#[doc(alias = "fclonefileat", alias = "fcopyfile")]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_copy")]
pub fn copy<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<u64> {
    fs_imp::copy(from.as_ref(), to.as_ref())
}

/// 在文件系统上创建一个新的硬链接。
///
/// `link` 路径会是一个指向 `original` 路径的链接。注意，
/// 系统通常要求这两个路径都位于同一个
/// 文件系统上。
///
/// 如果 `original` 指的是一个符号链接，是否跟随
/// 这个符号链接取决于平台。在可以不跟随
/// 它的平台上，它不会被跟随，创建的硬链接指向
/// 符号链接本身。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Windows 上的 `CreateHardLink` 函数。
/// 在大多数 Unix 系统上，它对应于不带任何标志的 `linkat` 函数。
/// 在 VxWorks 和 Redox 上，它对应的是 `link` 函数。
/// 在 MacOS 上，如果 `linkat` 函数可用，它就使用这个函数，但在非常老的
/// 没有 `linkat` 的系统上，会在运行时改为选择 `link`。
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * `original` 路径不是一个文件，或者不存在。
/// * 'link' 路径已经存在。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     fs::hard_link("a.txt", "b.txt")?; // Hard link a.txt to b.txt
///     Ok(())
/// }
/// ```
#[doc(alias = "CreateHardLink", alias = "linkat")]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_hard_link")]
pub fn hard_link<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
    fs_imp::hard_link(original.as_ref(), link.as_ref())
}

/// 在文件系统上创建一个新的符号链接。
///
/// `link` 路径会是一个指向 `original` 路径的符号链接。
/// 在 Windows 上，这会是一个文件符号链接，而不是目录符号链接；
/// 因此，应该改用针对特定平台的 [`std::os::unix::fs::symlink`]
/// 和 [`std::os::windows::fs::symlink_file`] 或 [`symlink_dir`]，
/// 以便把意图表达清楚。
///
/// [`std::os::unix::fs::symlink`]: crate::os::unix::fs::symlink
/// [`std::os::windows::fs::symlink_file`]: crate::os::windows::fs::symlink_file
/// [`symlink_dir`]: crate::os::windows::fs::symlink_dir
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     fs::soft_link("a.txt", "b.txt")?;
///     Ok(())
/// }
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(
    since = "1.1.0",
    note = "replaced with std::os::unix::fs::symlink and \
            std::os::windows::fs::{symlink_file, symlink_dir}"
)]
pub fn soft_link<P: AsRef<Path>, Q: AsRef<Path>>(original: P, link: Q) -> io::Result<()> {
    fs_imp::symlink(original.as_ref(), link.as_ref())
}

/// 读取一个符号链接，返回这个链接所指向的文件。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Unix 上的 `readlink` 函数
/// 和 Windows 上的 `CreateFile` 函数（带 `FILE_FLAG_OPEN_REPARSE_POINT` 和
/// `FILE_FLAG_BACKUP_SEMANTICS` 标志）。
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * `path` 不是一个符号链接。
/// * `path` 不存在。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     let path = fs::read_link("a.txt")?;
///     Ok(())
/// }
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_read_link")]
pub fn read_link<P: AsRef<Path>>(path: P) -> io::Result<PathBuf> {
    fs_imp::read_link(path.as_ref())
}

/// 返回一个路径的规范化的绝对形式，其中所有中间
/// 组件都被规范化，符号链接都被解析。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Unix 上的 `realpath` 函数
/// 和 Windows 上的 `CreateFile` 和 `GetFinalPathNameByHandle` 函数。
/// 注意，这一点[将来可能会变][changes]。
///
/// 在 Windows 上，这会把路径转换成[扩展长度路径][path]
/// 语法，这让你的程序可以使用更长的路径名，但也意味着你
/// 只能把用反斜杠分隔的路径拼接上去，而且它可能
/// 和其他应用程序不兼容（如果在命令行上把它传给应用程序，
/// 或者把它写入一个别的应用程序可能会读取的文件）。
///
/// [changes]: io#platform-specific-behavior
/// [path]: https://docs.microsoft.com/en-us/windows/win32/fileio/naming-a-file
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * `path` 不存在。
/// * 路径中一个非末尾的组件不是一个目录。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     let path = fs::canonicalize("../a/../foo.txt")?;
///     Ok(())
/// }
/// ```
#[doc(alias = "realpath")]
#[doc(alias = "GetFinalPathNameByHandle")]
#[stable(feature = "fs_canonicalize", since = "1.5.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_canonicalize")]
pub fn canonicalize<P: AsRef<Path>>(path: P) -> io::Result<PathBuf> {
    fs_imp::canonicalize(path.as_ref())
}

/// 在提供的路径上创建一个新的空目录。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Unix 上的 `mkdir` 函数
/// 和 Windows 上的 `CreateDirectoryW` 函数。
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
///
/// **注意**：如果给定路径的某个父目录不存在，这个函数会
/// 返回一个错误。要同时创建一个目录和它所有
/// 缺失的父目录，请使用 [`create_dir_all`] 函数。
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * 用户没有在 `path` 处创建目录的权限。
/// * 给定路径的一个父目录不存在。（要同时创建一个目录和它
///   所有缺失的父目录，请使用 [`create_dir_all`]
///   函数。）
/// * `path` 已经存在。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     fs::create_dir("/some/dir")?;
///     Ok(())
/// }
/// ```
#[doc(alias = "mkdir", alias = "CreateDirectory")]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_create_dir")]
pub fn create_dir<P: AsRef<Path>>(path: P) -> io::Result<()> {
    DirBuilder::new().create(path.as_ref())
}

/// 递归地创建一个目录以及它所有的父组件（如果它们
/// 缺失的话）。
///
/// 这个函数不是原子的。如果它返回一个错误，它已经成功创建的父组件
/// 会保留下来。
///
/// 如果把空路径传给这个函数，它总是会成功，并且不会
/// 创建任何目录。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于在 Unix 上多次调用 `mkdir`
/// 函数，以及在 Windows 上调用 `CreateDirectoryW` 函数。
///
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
///
/// # <a id="errors"></a>错误
///
/// 如果路径中指定的任何目录不存在，并且
/// 无法被创建，这个函数就会返回一个错误。可能还有其他的错误情况；详情请参阅 [`fs::create_dir`]。
///
/// 有一个值得注意的例外情况：
/// `path` 中指定的任何目录由于正在被并发地创建而无法创建，就属于这种情况。
/// 这些情况被认为是成功的。也就是说，调用 `create_dir_all`
/// 时，从多个线程或进程并发调用保证不会
/// 因为和它自己的竞态条件而失败。
///
/// [`fs::create_dir`]: create_dir
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     fs::create_dir_all("/some/dir")?;
///     Ok(())
/// }
/// ```
#[doc(alias = "mkdir", alias = "CreateDirectory")]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_create_dir_all")]
pub fn create_dir_all<P: AsRef<Path>>(path: P) -> io::Result<()> {
    DirBuilder::new().recursive(true).create(path.as_ref())
}

/// 删除一个空目录。
///
/// 如果你想删除一个非空目录，以及
/// 递归地删除它的所有内容，请考虑使用 [`remove_dir_all`]
/// 来代替。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Unix 上的 `rmdir` 函数
/// 和 Windows 上的 `RemoveDirectory` 函数。
/// 注意，这一点[将来可能会变][changes]。
///
/// 在 Windows 上，这也可以用来删除指向目录的符号链接。
/// 在 Unix 上，必须使用 [`remove_file`] 来做这件事。
///
/// [changes]: io#platform-specific-behavior
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * `path` 不存在。
/// * `path` 不是一个目录。
/// * 用户没有删除提供的 `path` 处的目录的权限。
/// * 这个目录不是空的。
///
/// 这个函数只会返回 `NotFound` 类型的错误，前提是给定的
/// 路径不存在。注意，反过来不成立，
/// 也就是说，如果某个路径不存在，删除它也可能因为
/// 一些原因而失败，例如权限不足。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     fs::remove_dir("/some/dir")?;
///     Ok(())
/// }
/// ```
#[doc(alias = "rmdir", alias = "RemoveDirectory")]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_remove_dir")]
pub fn remove_dir<P: AsRef<Path>>(path: P) -> io::Result<()> {
    fs_imp::remove_dir(path.as_ref())
}

/// 删除这个路径下的一个目录，在此之前会先删除它的所有内容。请
/// 小心使用！
///
/// 这个函数**不会**跟随符号链接，它会直接删除
/// 符号链接本身。如果 `path` 本身是一个指向目录的符号链接，它会被
/// 删除。如果它是一个指向文件的符号链接，行为取决于平台：
/// 目前，在类 Unix 系统上它会被删除，但在 Windows 上不会。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这些实现细节[将来可能会变][changes]。
///
/// - “类 Unix”：默认情况下，这个函数目前对应于
/// `openat`、`fdopendir`、`unlinkat` 和 `lstat`，
/// 用在 Unix 系列平台上，除非另有说明。
/// - “Windows”：这个函数目前对应于 `CreateFileW`、
/// `GetFileInformationByHandleEx`、`SetFileInformationByHandle` 和 `NtCreateFile`。
///
/// ## <a id="time-of-check-to-time-of-use-toctou-race-conditions"></a>检查时间到使用时间（TOCTOU）竞态条件
/// 请参阅[模块级的 TOCTOU 说明](self#time-of-check-to-time-of-use-toctou)。
///
/// 在大多数平台上，`fs::remove_dir_all` 默认会防止符号链接的 TOCTOU 竞态。
/// 不过，在以下平台上，不提供这种保护，因此不应该
/// 在对安全敏感的场景中使用这个函数：
/// - **Miri**：即使在模拟那些底层实现会防止
///   TOCTOU 竞态的目标时，Miri 也不会这样做。
/// - **ESP-IDF**、**Horizon**、**PS Vita**、**QNX**、**Redox OS**、**VxWorks**：这个函数
///   不会防止 TOCTOU 竞态，因为底层平台没有实现
///   所需的平台支持。
///
/// [TOCTOU]: self#time-of-check-to-time-of-use-toctou
/// [changes]: io#platform-specific-behavior
///
/// # <a id="errors"></a>错误
///
/// 请参阅 [`fs::remove_file`] 和 [`fs::remove_dir`]。
///
/// 如果在*任何一个*组成路径上，[`remove_dir_all`] 调用 [`remove_dir`] 或 [`remove_file`] 失败了，
/// （*包括*根 `path`），它就会失败。因此，
///
/// - 你要删除的目录*必须*存在，这意味着这个函数*不是幂等的*。
/// - 如果 `path` *不是*一个目录，[`remove_dir_all`] 就会失败。
///
/// 如果你的使用场景不需要确认删除成功，可以考虑忽略这个错误。
///
/// 如果有别的代码并发地往这个目录里写入，这个函数可能会返回 [`io::ErrorKind::DirectoryNotEmpty`]，
/// 这通常表示有一些内容被删除了，但没有全部删除。
/// 只有在没有发生任何删除时，才会返回 [`io::ErrorKind::NotFound`]。
///
/// [`fs::remove_file`]: remove_file
/// [`fs::remove_dir`]: remove_dir
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     fs::remove_dir_all("/some/dir")?;
///     Ok(())
/// }
/// ```
#[doc(alias = "rm")]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_remove_dir_all")]
pub fn remove_dir_all<P: AsRef<Path>>(path: P) -> io::Result<()> {
    fs_imp::remove_dir_all(path.as_ref())
}

/// 返回一个迭代器，遍历一个目录里的条目。
///
/// 这个迭代器会产生 <code>[io::Result]<[DirEntry]></code> 的实例。
/// 在迭代器最初构造之后，可能会遇到新的错误。
/// 当前目录和父目录的条目（通常是 `.` 和 `..`）会被
/// 跳过。
///
/// `read_dir` 返回条目的顺序在不同调用之间可能改变。如果需要可重现的
/// 顺序，就应该显式地对条目排序。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Unix 上的 `opendir` 函数
/// 和 Windows 上的 `FindFirstFileEx` 函数。推进迭代器
/// 目前对应于 Unix 上的 `readdir` 和 Windows 上的 `FindNextFile`。
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
///
/// 这个迭代器返回条目的顺序取决于平台和
/// 文件系统。
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * 提供的 `path` 不存在。
/// * 这个进程没有查看内容的权限。
/// * `path` 指向的是一个非目录的文件。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::io;
/// use std::fs::{self, DirEntry};
/// use std::path::Path;
///
/// // one possible implementation of walking a directory only visiting files
/// fn visit_dirs(dir: &Path, cb: &dyn Fn(&DirEntry)) -> io::Result<()> {
///     if dir.is_dir() {
///         for entry in fs::read_dir(dir)? {
///             let entry = entry?;
///             let path = entry.path();
///             if path.is_dir() {
///                 visit_dirs(&path, cb)?;
///             } else {
///                 cb(&entry);
///             }
///         }
///     }
///     Ok(())
/// }
/// ```
///
/// ```rust,no_run
/// use std::{fs, io};
///
/// fn main() -> io::Result<()> {
///     let mut entries = fs::read_dir(".")?
///         .map(|res| res.map(|e| e.path()))
///         .collect::<Result<Vec<_>, io::Error>>()?;
///
///     // The order in which `read_dir` returns entries is not guaranteed. If reproducible
///     // ordering is required the entries should be explicitly sorted.
///
///     entries.sort();
///
///     // The entries have now been sorted by their path.
///
///     Ok(())
/// }
/// ```
#[doc(alias = "ls", alias = "opendir", alias = "FindFirstFile", alias = "FindNextFile")]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_read_dir")]
pub fn read_dir<P: AsRef<Path>>(path: P) -> io::Result<ReadDir> {
    fs_imp::read_dir(path.as_ref()).map(ReadDir)
}

/// 修改一个文件或目录上的权限。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Unix 上的 `chmod` 函数
/// 和 Windows 上的 `SetFileAttributes` 函数。
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
///
/// ## <a id="symlinks"></a>符号链接
/// 在类 UNIX 系统上，这个函数会更新
/// 符号链接所指向的文件的权限位。
///
/// 注意，这种行为可能导致权限提升漏洞：
/// 在一个目录里创建符号链接的能力，让你可以
/// 导致另一个文件或目录的权限被修改。
///
/// 因此，应该避免把这个函数用在符号链接上。
/// 在可能的情况下，应该在创建时就设置好权限。
///
/// # <a id="rationale"></a>理由
/// POSIX 没有规定 `lchmod` 函数，
/// 而且无论设置了什么权限位，符号链接都可以被跟随。
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * `path` 不存在。
/// * 用户没有修改这个文件属性的权限。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     let mut perms = fs::metadata("foo.txt")?.permissions();
///     perms.set_readonly(true);
///     fs::set_permissions("foo.txt", perms)?;
///     Ok(())
/// }
/// ```
#[doc(alias = "chmod", alias = "SetFileAttributes")]
#[stable(feature = "set_permissions", since = "1.1.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_set_permissions")]
pub fn set_permissions<P: AsRef<Path>>(path: P, perm: Permissions) -> io::Result<()> {
    fs_imp::set_permissions(path.as_ref(), perm.0)
}

/// 修改一个文件或目录上的权限。在某些平台上，如果这个
/// 文件是符号链接，它会修改符号链接本身的权限位，而不是
/// 目标的权限位（例如 Windows、BSD、MacOS）。在其他平台上，
/// 试图修改符号链接的权限会导致一个错误（例如 Linux）。
///
/// 注意，路径中非末尾的元素允许是符号链接。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于以下底层操作：
/// * Unix：只要可能，我们就使用带 `AT_SYMLINK_NOFOLLOW` 的 `fchmodat`。
///   这应该能在 Linux（Android 除外）、基于 BSD 的平台、QNX、NTO 和 NuttX 上工作。
///   如果这不受支持，我们就回退到：
///   * 支持符号链接的基于 Unix 的平台：带 `O_NOFOLLOW` 的 `open`，然后
///   调用 [`File::set_permissions`]。
///   * 不支持符号链接的基于 Unix 的平台：`open`，然后调用 [`File::set_permissions`]。
/// * Windows：带 `FILE_FLAG_OPEN_REPARSE_POINT` 的 `CreateFileW`，然后
///   调用 `SetFileInformationByHandle`。
///
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
///
/// [`fs::set_permissions`]: crate::fs::set_permissions
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下会返回一个错误，但并不
/// 限于这些情况：
///
/// * `path` 不存在。
/// * 用户没有修改这个文件属性的权限。
///
/// 注意：在 Linux 和其他支持符号链接的基于 Unix 的平台（非 BSD）上，
/// 如果最后一个元素是符号链接，这会导致一个 [`Unsupported`] 错误。
///
/// [`Unsupported`]: crate::io::ErrorKind::Unsupported
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// #![feature(set_permissions_nofollow)]
/// use std::fs;
///
/// fn main() -> std::io::Result<()> {
///     let mut perms = fs::symlink_metadata("foo.txt")?.permissions();
///     perms.set_readonly(true);
///     // This should result in an error on certain platforms or
///     // succeed in modifying the permissions of a symlink
///     fs::set_permissions_nofollow("foo.txt", perms)?;
///     Ok(())
/// }
/// ```
#[doc(alias = "fchmodat", alias = "SetFileInformationByHandle")]
#[unstable(feature = "set_permissions_nofollow", issue = "141607")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_set_permissions_nofollow")]
pub fn set_permissions_nofollow<P: AsRef<Path>>(path: P, perm: Permissions) -> io::Result<()> {
    fs_imp::set_permissions_nofollow(path.as_ref(), perm.0)
}

impl DirBuilder {
    /// 创建一组新的选项，对所有
    /// 平台使用默认的模式/安全设置，并且是非递归的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::fs::DirBuilder;
    ///
    /// let builder = DirBuilder::new();
    /// ```
    #[stable(feature = "dir_builder", since = "1.6.0")]
    #[must_use]
    pub fn new() -> DirBuilder {
        DirBuilder { inner: fs_imp::DirBuilder::new(), recursive: false }
    }

    /// 表示应该递归地创建目录，把所有
    /// 父目录都创建出来。不存在的父目录会用相同的
    /// 安全和权限设置来创建。
    ///
    /// 这个选项默认为 `false`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::fs::DirBuilder;
    ///
    /// let mut builder = DirBuilder::new();
    /// builder.recursive(true);
    /// ```
    #[stable(feature = "dir_builder", since = "1.6.0")]
    pub fn recursive(&mut self, recursive: bool) -> &mut Self {
        self.recursive = recursive;
        self
    }

    /// 用在这个
    /// 构建器里配置的选项创建指定的目录。
    ///
    /// 如果目录已经存在，这会被视为一个错误，除非
    /// 启用了递归模式。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::fs::{self, DirBuilder};
    ///
    /// let path = "/tmp/foo/bar/baz";
    /// DirBuilder::new()
    ///     .recursive(true)
    ///     .create(path).unwrap();
    ///
    /// assert!(fs::metadata(path).unwrap().is_dir());
    /// ```
    #[stable(feature = "dir_builder", since = "1.6.0")]
    pub fn create<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
        self._create(path.as_ref())
    }

    fn _create(&self, path: &Path) -> io::Result<()> {
        if self.recursive { self.create_dir_all(path) } else { self.inner.mkdir(path) }
    }

    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        // if path's parent is None, it is "/" path, which should
        // return Ok immediately
        if path.is_empty() || path.parent().is_none() {
            return Ok(());
        }

        // For certain platforms, a path like "/tmp/foo/.", while the "/tmp" directory exists,
        // the mkdir function may produce a `NotFound` error on that path instead of succeeding
        // due to viewing the "foo" and "." as two separate missing components.
        // See https://github.com/rust-lang/rust/issues/162243
        let path = path.components().as_path();
        let ancestors = path.ancestors();
        let mut uncreated_dirs = 0;

        for ancestor in ancestors {
            // for relative paths like "foo/bar", the parent of
            // "foo" will be "" which there's no need to invoke
            // a mkdir syscall on
            if ancestor.is_empty() || ancestor.parent().is_none() {
                break;
            }

            match self.inner.mkdir(ancestor) {
                Ok(()) => break,
                Err(e) if e.kind() == io::ErrorKind::NotFound => uncreated_dirs += 1,
                // we check if the err is AlreadyExists for two reasons
                //    - in case the path exists as a *file*
                //    - and to avoid calls to .is_dir() in case of other errs
                //      (i.e. PermissionDenied)
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && ancestor.is_dir() => break,
                Err(e) => return Err(e),
            }
        }

        // collect only the uncreated directories w/o letting the vec resize
        let mut uncreated_dirs_vec = Vec::with_capacity(uncreated_dirs);
        uncreated_dirs_vec.extend(ancestors.take(uncreated_dirs));

        for uncreated_dir in uncreated_dirs_vec.iter().rev() {
            if let Err(e) = self.inner.mkdir(uncreated_dir) {
                if e.kind() != io::ErrorKind::AlreadyExists || !uncreated_dir.is_dir() {
                    return Err(e);
                }
            }
        }

        Ok(())
    }
}

impl AsInnerMut<fs_imp::DirBuilder> for DirBuilder {
    #[inline]
    fn as_inner_mut(&mut self) -> &mut fs_imp::DirBuilder {
        &mut self.inner
    }
}

/// 如果这个路径指向一个存在的实体，就返回 `Ok(true)`。
///
/// 这个函数会穿过符号链接去查询
/// 目标文件的信息。如果符号链接是坏的，这会返回 `Ok(false)`。
///
/// 和 [`Path::exists`] 方法不同，这个函数只会返回 `Ok(true)` 或 `Ok(false)`，前提是
/// 这个路径是*经证实*存在还是不存在。如果它的存在既不能被确认，
/// 也不能被否认，就会改为传播一个 `Err(_)`。例如，当
/// 对其中一个父目录的列出权限被拒绝时，就可能是这种情况。
///
/// 注意，虽然这避免了 `exists()` 方法的一些陷阱，但它仍然不能
/// 防止检查时间到使用时间（[TOCTOU]）的 bug。你应该只在
/// 这些 bug 不是问题的场景中使用它。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::fs;
///
/// assert!(!fs::exists("does_not_exist.txt").expect("Can't check existence of file does_not_exist.txt"));
/// assert!(fs::exists("/root/secret_file.txt").is_err());
/// ```
///
/// [`Path::exists`]: crate::path::Path::exists
/// [TOCTOU]: self#time-of-check-to-time-of-use-toctou
#[stable(feature = "fs_try_exists", since = "1.81.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "fs_exists")]
#[inline]
pub fn exists<P: AsRef<Path>>(path: P) -> io::Result<bool> {
    fs_imp::exists(path.as_ref())
}
