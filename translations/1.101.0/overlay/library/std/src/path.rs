//! 跨平台的路径操作。
//!
//! 本模块提供了两个类型，[`PathBuf`] 和 [`Path`]（类似于 [`String`]
//! 和 [`str`]），用来以抽象的方式处理路径。这两个类型是很薄的一层包装，
//! 分别包住了 [`OsString`] 和 [`OsStr`]，也就是说它们直接
//! 按照本地平台的路径语法处理字符串。
//!
//! 路径可以被解析成一个个 [`Component`]（组成部分），方法是遍历
//! [`Path`] 上的 [`components`] 方法所返回的结构。[`Component`] 大致
//! 对应于路径分隔符（`/` 或 `\`）之间的子字符串。你可以
//! 用这些组成部分重新构造出一个等价的路径，方法是调用 [`push`] 方法（它位于
//! [`PathBuf`] 上）；注意，按照
//! [`components`] 方法文档中所述的规范化处理，两条路径在写法上可能有所不同。
//!
//! ## <a id="case-sensitivity"></a>大小写敏感性
//!
//! 除非另有说明，不访问文件系统的路径方法，
//! 例如 [`Path::starts_with`] 和 [`Path::ends_with`]，都区分大小写，无论
//! 是什么平台或文件系统都一样。不过 Windows 的
//! 盘符（drive letters）是一个例外。
//!
//! ## <a id="path-normalization"></a>路径规范化
//!
//! 本模块中有若干方法会做基本的路径规范化（把路径整理成统一的写法），做法是忽略
//! 重复的分隔符、不在开头的 `.` 组成部分以及末尾的分隔符。这些方法包括：
//! - 用于迭代（逐个取出）的方法，例如 [`Path::components`] 和 [`Path::iter`]
//! - 用于查看路径信息的方法，例如 [`Path::has_root`]
//! - 使用 [`PartialEq`]、[`PartialOrd`] 和 [`Ord`] 进行的比较
//!
//! [`Path::join`] 和 [`PathBuf::push`] 也会忽略末尾的斜杠。
//!
// FIXME(normalize_lexically): mention normalize_lexically once stable
//! 这些方法**不会**解析 `..` 组成部分或符号链接（symlink）。想要完整的规范化
//! （包括解析 `..`），请使用 [`Path::canonicalize`]（它确实会访问文件系统）。
//!
//! ## <a id="simple-usage"></a>简单用法
//!
//! 路径操作既包括从字符串切片中解析出各个组成部分，也包括
//! 构建新的拥有所有权的路径。
//!
//! 要解析一条路径，你可以从一个 [`str`] 切片创建出一个 [`Path`] 切片，
//! 然后开始向它提问：
//!
//! ```
//! use std::path::Path;
//! use std::ffi::OsStr;
//!
//! let path = Path::new("/tmp/foo/bar.txt");
//!
//! let parent = path.parent();
//! assert_eq!(parent, Some(Path::new("/tmp/foo")));
//!
//! let file_stem = path.file_stem();
//! assert_eq!(file_stem, Some(OsStr::new("bar")));
//!
//! let extension = path.extension();
//! assert_eq!(extension, Some(OsStr::new("txt")));
//! ```
//!
//! 要构建或修改路径，请使用 [`PathBuf`]：
//!
//! ```
//! use std::path::PathBuf;
//!
//! // This way works...
//! let mut path = PathBuf::from("c:\\");
//!
//! path.push("windows");
//! path.push("system32");
//!
//! path.set_extension("dll");
//!
//! // ... but push is best used if you don't know everything up
//! // front. If you do, this way is better:
//! let path: PathBuf = ["c:\\", "windows", "system32.dll"].iter().collect();
//! ```
//!
//! [`components`]: Path::components
//! [`push`]: PathBuf::push

#![stable(feature = "rust1", since = "1.0.0")]
#![deny(unsafe_op_in_unsafe_fn)]

use core::clone::CloneToUninit;

use crate::alloc::Allocator;
use crate::borrow::{Borrow, Cow};
use crate::collections::TryReserveError;
use crate::error::Error;
use crate::ffi::{OsStr, OsString, os_str};
use crate::hash::{Hash, Hasher};
use crate::iter::FusedIterator;
use crate::ops::{self, Deref};
use crate::rc::Rc;
use crate::str::FromStr;
use crate::sync::Arc;
use crate::sys::path::{HAS_PREFIXES, is_sep_byte, is_verbatim_sep, parse_prefix};
use crate::{cmp, fmt, fs, io, sys};

////////////////////////////////////////////////////////////////////////////////
// GENERAL NOTES
////////////////////////////////////////////////////////////////////////////////
//
// Parsing in this module is done by directly transmuting OsStr to [u8] slices,
// taking advantage of the fact that OsStr always encodes ASCII characters
// as-is.  Eventually, this transmutation should be replaced by direct uses of
// OsStr APIs for parsing, but it will take a while for those to become
// available.

////////////////////////////////////////////////////////////////////////////////
// Windows Prefixes
////////////////////////////////////////////////////////////////////////////////

/// Windows 路径前缀，例如 `C:` 或 `\\server\share`。
///
/// Windows 使用多种样式的路径前缀，包括指向驱动器
/// 卷（例如 `C:`）、网络共享文件夹（例如 `\\server\share`）以及
/// 其他一些。此外，有些路径前缀是“逐字”（verbatim）的（也就是说，以
/// `\\?\` 开头），在这种情况下 `/` *不会*被当作分隔符，并且基本上
/// 不做任何规范化处理。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::path::{Component, Path, Prefix};
/// use std::path::Prefix::*;
/// use std::ffi::OsStr;
///
/// fn get_path_prefix(s: &str) -> Prefix<'_> {
///     let path = Path::new(s);
///     match path.components().next().unwrap() {
///         Component::Prefix(prefix_component) => prefix_component.kind(),
///         _ => panic!(),
///     }
/// }
///
/// # if cfg!(windows) {
/// assert_eq!(Verbatim(OsStr::new("pictures")),
///            get_path_prefix(r"\\?\pictures\kittens"));
/// assert_eq!(VerbatimUNC(OsStr::new("server"), OsStr::new("share")),
///            get_path_prefix(r"\\?\UNC\server\share"));
/// assert_eq!(VerbatimDisk(b'C'), get_path_prefix(r"\\?\c:\"));
/// assert_eq!(DeviceNS(OsStr::new("BrainInterface")),
///            get_path_prefix(r"\\.\BrainInterface"));
/// assert_eq!(UNC(OsStr::new("server"), OsStr::new("share")),
///            get_path_prefix(r"\\server\share"));
/// assert_eq!(Disk(b'C'), get_path_prefix(r"C:\Users\Rust\Pictures\Ferris"));
/// # }
/// ```
#[derive(Copy, Clone, Debug, Hash, PartialOrd, Ord, PartialEq, Eq)]
#[stable(feature = "rust1", since = "1.0.0")]
pub enum Prefix<'a> {
    /// 逐字前缀，例如 `\\?\cat_pics`。
    ///
    /// 逐字前缀由 `\\?\` 加上紧随其后的给定
    /// 组成部分构成。
    #[stable(feature = "rust1", since = "1.0.0")]
    Verbatim(#[stable(feature = "rust1", since = "1.0.0")] &'a OsStr),

    /// 使用 Windows 的*​**U**niform **N**aming **C**onvention*（统一命名约定）的逐字前缀，
    /// 例如 `\\?\UNC\server\share`。
    ///
    /// 逐字 UNC 前缀由 `\\?\UNC\` 加上紧随其后的
    /// 服务器主机名和一个共享名构成。
    #[stable(feature = "rust1", since = "1.0.0")]
    VerbatimUNC(
        #[stable(feature = "rust1", since = "1.0.0")] &'a OsStr,
        #[stable(feature = "rust1", since = "1.0.0")] &'a OsStr,
    ),

    /// 逐字磁盘前缀，例如 `\\?\C:`。
    ///
    /// 逐字磁盘前缀由 `\\?\` 加上紧随其后的
    /// 盘符和 `:` 构成。
    #[stable(feature = "rust1", since = "1.0.0")]
    VerbatimDisk(#[stable(feature = "rust1", since = "1.0.0")] u8),

    /// 设备命名空间前缀，例如 `\\.\COM42`。
    ///
    /// 设备命名空间前缀由 `\\.\`（也可能用 `/`
    /// 代替 `\`）加上紧随其后的设备名构成。
    #[stable(feature = "rust1", since = "1.0.0")]
    DeviceNS(#[stable(feature = "rust1", since = "1.0.0")] &'a OsStr),

    /// 使用 Windows 的*​**U**niform **N**aming **C**onvention*（统一命名约定）的前缀，例如
    /// `\\server\share`。
    ///
    /// UNC 前缀由服务器的主机名和一个共享名构成。
    #[stable(feature = "rust1", since = "1.0.0")]
    UNC(
        #[stable(feature = "rust1", since = "1.0.0")] &'a OsStr,
        #[stable(feature = "rust1", since = "1.0.0")] &'a OsStr,
    ),

    /// 给定磁盘驱动器的前缀 `C:`。
    #[stable(feature = "rust1", since = "1.0.0")]
    Disk(#[stable(feature = "rust1", since = "1.0.0")] u8),
}

impl<'a> Prefix<'a> {
    #[inline]
    fn len(&self) -> usize {
        use self::Prefix::*;
        fn os_str_len(s: &OsStr) -> usize {
            s.as_encoded_bytes().len()
        }
        match *self {
            Verbatim(x) => 4 + os_str_len(x),
            VerbatimUNC(x, y) => {
                8 + os_str_len(x) + if os_str_len(y) > 0 { 1 + os_str_len(y) } else { 0 }
            }
            VerbatimDisk(_) => 6,
            UNC(x, y) => 2 + os_str_len(x) + if os_str_len(y) > 0 { 1 + os_str_len(y) } else { 0 },
            DeviceNS(x) => 4 + os_str_len(x),
            Disk(_) => 2,
        }
    }

    /// 判断该前缀是否是逐字的，也就是说，是否以 `\\?\` 开头。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Prefix::*;
    /// use std::ffi::OsStr;
    ///
    /// assert!(Verbatim(OsStr::new("pictures")).is_verbatim());
    /// assert!(VerbatimUNC(OsStr::new("server"), OsStr::new("share")).is_verbatim());
    /// assert!(VerbatimDisk(b'C').is_verbatim());
    /// assert!(!DeviceNS(OsStr::new("BrainInterface")).is_verbatim());
    /// assert!(!UNC(OsStr::new("server"), OsStr::new("share")).is_verbatim());
    /// assert!(!Disk(b'C').is_verbatim());
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn is_verbatim(&self) -> bool {
        use self::Prefix::*;
        matches!(*self, Verbatim(_) | VerbatimDisk(_) | VerbatimUNC(..))
    }

    #[inline]
    fn is_drive(&self) -> bool {
        matches!(*self, Prefix::Disk(_))
    }

    #[inline]
    fn has_implicit_root(&self) -> bool {
        !self.is_drive()
    }
}

////////////////////////////////////////////////////////////////////////////////
// Exposed parsing helpers
////////////////////////////////////////////////////////////////////////////////

/// 判断该字符是否是当前平台
/// 允许使用的路径分隔符之一。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::path;
///
/// assert!(path::is_separator('/')); // '/' works for both Unix and Windows
/// assert!(!path::is_separator('❤'));
/// ```
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_path_separators", issue = "153106")]
pub const fn is_separator(c: char) -> bool {
    c.is_ascii() && is_sep_byte(c as u8)
}

/// 当前平台能识别的所有路径分隔符，以 [`char`] 的形式表示；例如，
/// 在 Unix 上它是 `&['/'][..]`，在 Windows 上是 `&['\\', '/'][..]`。[主
/// 分隔符](MAIN_SEPARATOR)总是这个切片的第 0 个元素。
#[unstable(feature = "const_path_separators", issue = "153106")]
pub const SEPARATORS: &[char] = crate::sys::path::SEPARATORS;

/// 当前平台识别的所有路径分隔符，以 [`&str`] 的形式表示；例如，
/// 在 Unix 上这是 `&["/"][..]`，在 Windows 上这是 `&["\\", "/"][..]`。[主要的
/// 分隔符](MAIN_SEPARATOR_STR) 总是这个切片的第 0 个元素。
#[unstable(feature = "const_path_separators", issue = "153106")]
pub const SEPARATORS_STR: &[&str] = crate::sys::path::SEPARATORS_STR;

/// 当前平台的路径组件主分隔符，以 [`char`] 的形式表示；
/// 例如，在 Unix 上这是 `'/'`，在 Windows 上这是 `'\\'`。
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "path_main_separator")]
pub const MAIN_SEPARATOR: char = SEPARATORS[0];

/// 当前平台的路径组件主分隔符，以 [`&str`] 的形式表示；
/// 例如，在 Unix 上这是 `"/"`，在 Windows 上这是 `"\\"`。
#[stable(feature = "main_separator_str", since = "1.68.0")]
pub const MAIN_SEPARATOR_STR: &str = SEPARATORS_STR[0];

////////////////////////////////////////////////////////////////////////////////
// Misc helpers
////////////////////////////////////////////////////////////////////////////////

// Iterate through `iter` while it matches `prefix`; return `None` if `prefix`
// is not a prefix of `iter`, otherwise return `Some(iter_after_prefix)` giving
// `iter` after having exhausted `prefix`.
fn iter_after<'a, 'b, I, J>(mut iter: I, mut prefix: J) -> Option<I>
where
    I: Iterator<Item = Component<'a>> + Clone,
    J: Iterator<Item = Component<'b>>,
{
    loop {
        let mut iter_next = iter.clone();
        match (iter_next.next(), prefix.next()) {
            (Some(ref x), Some(ref y)) if x == y => (),
            (Some(_), Some(_)) => return None,
            (Some(_), None) => return Some(iter),
            (None, None) => return Some(iter),
            (None, Some(_)) => return None,
        }
        iter = iter_next;
    }
}

////////////////////////////////////////////////////////////////////////////////
// Cross-platform, iterator-independent parsing
////////////////////////////////////////////////////////////////////////////////

/// 说明前缀之后的第一个字节是不是分隔符。
fn has_physical_root(s: &[u8], prefix: Option<Prefix<'_>>) -> bool {
    let path = if let Some(p) = prefix { &s[p.len()..] } else { s };
    !path.is_empty() && is_sep_byte(path[0])
}

// basic workhorse for splitting stem and extension
fn rsplit_file_at_dot(file: &OsStr) -> (Option<&OsStr>, Option<&OsStr>) {
    if file.as_encoded_bytes() == b".." {
        return (Some(file), None);
    }

    // The unsafety here stems from converting between &OsStr and &[u8]
    // and back. This is safe to do because (1) we only look at ASCII
    // contents of the encoding and (2) new &OsStr values are produced
    // only from ASCII-bounded slices of existing &OsStr values.
    let mut iter = file.as_encoded_bytes().rsplitn(2, |b| *b == b'.');
    let after = iter.next();
    let before = iter.next();
    if before == Some(b"") {
        (Some(file), None)
    } else {
        unsafe {
            (
                before.map(|s| OsStr::from_encoded_bytes_unchecked(s)),
                after.map(|s| OsStr::from_encoded_bytes_unchecked(s)),
            )
        }
    }
}

fn split_file_at_dot(file: &OsStr) -> (&OsStr, Option<&OsStr>) {
    let slice = file.as_encoded_bytes();
    if slice == b".." {
        return (file, None);
    }

    // The unsafety here stems from converting between &OsStr and &[u8]
    // and back. This is safe to do because (1) we only look at ASCII
    // contents of the encoding and (2) new &OsStr values are produced
    // only from ASCII-bounded slices of existing &OsStr values.
    let i = match slice[1..].iter().position(|b| *b == b'.') {
        Some(i) => i + 1,
        None => return (file, None),
    };
    let before = &slice[..i];
    let after = &slice[i + 1..];
    unsafe {
        (
            OsStr::from_encoded_bytes_unchecked(before),
            Some(OsStr::from_encoded_bytes_unchecked(after)),
        )
    }
}

/// 检查这个字符串是否可以作为文件扩展名，否则 panic。
fn validate_extension(extension: &OsStr) {
    for &b in extension.as_encoded_bytes() {
        if is_sep_byte(b) {
            panic!("extension cannot contain path separators: {extension:?}");
        }
    }
}

////////////////////////////////////////////////////////////////////////////////
// The core iterators
////////////////////////////////////////////////////////////////////////////////

/// 组件解析是通过一个双端状态机工作的；路径
/// 前端和后端的游标各自记录着路径的哪些部分
/// 已经被消费了。
///
/// 从前到后看，一个路径由一个前缀、一个起始
/// 目录组件和一个主体（由普通组件组成）构成
#[derive(Copy, Clone, PartialEq, PartialOrd, Debug)]
enum State {
    Prefix = 0,   // c:
    StartDir = 1, // / or . or nothing
    Body = 2,     // foo/bar/baz
    Done = 3,
}

/// 一个把 Windows 路径前缀及其未解析的字符串
/// 表示包装起来的结构。
///
/// 除了由 [`kind`] 返回的已解析的 [`Prefix`] 信息之外，
/// `PrefixComponent` 还持有原始的、未解析的 [`OsStr`] 切片，
/// 它由 [`as_os_str`] 返回。
///
/// 这个 `struct` 的实例可以通过对
/// [`Component`] 的 [`Prefix` 变体][`Prefix` variant] 进行匹配来得到。
///
/// 不会在 Unix 上出现。
///
/// # <a id="examples"></a>示例
///
/// ```
/// # if cfg!(windows) {
/// use std::path::{Component, Path, Prefix};
/// use std::ffi::OsStr;
///
/// let path = Path::new(r"c:\you\later\");
/// match path.components().next().unwrap() {
///     Component::Prefix(prefix_component) => {
///         assert_eq!(Prefix::Disk(b'C'), prefix_component.kind());
///         assert_eq!(OsStr::new("c:"), prefix_component.as_os_str());
///     }
///     _ => unreachable!(),
/// }
/// # }
/// ```
///
/// [`as_os_str`]: PrefixComponent::as_os_str
/// [`kind`]: PrefixComponent::kind
/// [`Prefix` variant]: Component::Prefix
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Copy, Clone, Eq, Debug)]
pub struct PrefixComponent<'a> {
    /// 这个前缀，作为一个未解析的 `OsStr` 切片。
    raw: &'a OsStr,

    /// 已解析的前缀数据。
    parsed: Prefix<'a>,
}

impl<'a> PrefixComponent<'a> {
    /// 返回已解析的前缀数据。
    ///
    /// 关于各种前缀的更多信息，请参阅 [`Prefix`] 的
    /// 文档。
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub fn kind(&self) -> Prefix<'a> {
        self.parsed
    }

    /// 返回这个前缀的原始 [`OsStr`] 切片。
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub fn as_os_str(&self) -> &'a OsStr {
        self.raw
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> PartialEq for PrefixComponent<'a> {
    #[inline]
    fn eq(&self, other: &PrefixComponent<'a>) -> bool {
        self.parsed == other.parsed
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> PartialOrd for PrefixComponent<'a> {
    #[inline]
    fn partial_cmp(&self, other: &PrefixComponent<'a>) -> Option<cmp::Ordering> {
        PartialOrd::partial_cmp(&self.parsed, &other.parsed)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Ord for PrefixComponent<'_> {
    #[inline]
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        Ord::cmp(&self.parsed, &other.parsed)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Hash for PrefixComponent<'_> {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.parsed.hash(h);
    }
}

/// 路径的单个组件。
///
/// 一个 `Component` 大致对应于路径分隔符
/// （`/` 或 `\`）之间的一个子串。
///
/// 这个 `enum` 是通过迭代 [`Components`] 创建的，而后者又是
/// 由 [`Path`] 上的 [`components`](Path::components) 方法创建的。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// use std::path::{Component, Path};
///
/// let path = Path::new("/tmp/foo/bar.txt");
/// let components = path.components().collect::<Vec<_>>();
/// assert_eq!(&components, &[
///     Component::RootDir,
///     Component::Normal("tmp".as_ref()),
///     Component::Normal("foo".as_ref()),
///     Component::Normal("bar.txt".as_ref()),
/// ]);
/// ```
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[stable(feature = "rust1", since = "1.0.0")]
pub enum Component<'a> {
    /// 一个 Windows 路径前缀，例如 `C:` 或 `\\server\share`。
    ///
    /// 前缀类型有很多种，更多信息请参阅 [`Prefix`] 的
    /// 文档。
    ///
    /// 不会在 Unix 上出现。
    #[stable(feature = "rust1", since = "1.0.0")]
    Prefix(#[stable(feature = "rust1", since = "1.0.0")] PrefixComponent<'a>),

    /// 根目录组件，出现在任何前缀之后、其他任何东西之前。
    ///
    /// 它表示一个分隔符，指明路径是从根开始的。
    #[stable(feature = "rust1", since = "1.0.0")]
    RootDir,

    /// 对当前目录的引用，也就是 `.`。
    #[stable(feature = "rust1", since = "1.0.0")]
    CurDir,

    /// 对父目录的引用，也就是 `..`。
    #[stable(feature = "rust1", since = "1.0.0")]
    ParentDir,

    /// 一个普通组件，例如 `a/b` 里的 `a` 和 `b`。
    ///
    /// 这个变体是最常见的，它表示对文件
    /// 或目录的引用。
    #[stable(feature = "rust1", since = "1.0.0")]
    Normal(#[stable(feature = "rust1", since = "1.0.0")] &'a OsStr),
}

impl<'a> Component<'a> {
    /// 提取底层的 [`OsStr`] 切片。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let path = Path::new("./tmp/foo/bar.txt");
    /// let components: Vec<_> = path.components().map(|comp| comp.as_os_str()).collect();
    /// assert_eq!(&components, &[".", "tmp", "foo", "bar.txt"]);
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn as_os_str(self) -> &'a OsStr {
        match self {
            Component::Prefix(p) => p.as_os_str(),
            Component::RootDir => OsStr::new(MAIN_SEPARATOR_STR),
            Component::CurDir => OsStr::new("."),
            Component::ParentDir => OsStr::new(".."),
            Component::Normal(path) => path,
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<OsStr> for Component<'_> {
    #[inline]
    fn as_ref(&self) -> &OsStr {
        self.as_os_str()
    }
}

#[stable(feature = "path_component_asref", since = "1.25.0")]
impl AsRef<Path> for Component<'_> {
    #[inline]
    fn as_ref(&self) -> &Path {
        self.as_os_str().as_ref()
    }
}

/// 一个对 [`Path`] 的各个 [`Component`] 进行迭代的迭代器。
///
/// 这个 `struct` 是由 [`Path`] 上的 [`components`] 方法创建的。
/// 更多信息请参阅它的文档。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::path::Path;
///
/// let path = Path::new("/tmp/foo/bar.txt");
///
/// for component in path.components() {
///     println!("{component:?}");
/// }
/// ```
///
/// [`components`]: Path::components
#[derive(Clone)]
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct Components<'a> {
    // The path left to parse components from
    path: &'a [u8],

    // The prefix as it was originally parsed, if any
    prefix: Option<Prefix<'a>>,

    // true if path *physically* has a root separator; for most Windows
    // prefixes, it may have a "logical" root separator for the purposes of
    // normalization, e.g., \\server\share == \\server\share\.
    has_physical_root: bool,

    // The iterator is double-ended, and these two states keep track of what has
    // been produced from either end
    front: State,
    back: State,
}

/// 一个对 [`Path`] 的各个 [`Component`] 进行迭代的迭代器，以 [`OsStr`] 切片的形式。
///
/// 这个 `struct` 是由 [`Path`] 上的 [`iter`] 方法创建的。
/// 更多信息请参阅它的文档。
///
/// [`iter`]: Path::iter
#[derive(Clone)]
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct Iter<'a> {
    inner: Components<'a>,
}

#[stable(feature = "path_components_debug", since = "1.13.0")]
impl fmt::Debug for Components<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        struct DebugHelper<'a>(&'a Path);

        impl fmt::Debug for DebugHelper<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_list().entries(self.0.components()).finish()
            }
        }

        f.debug_tuple("Components").field(&DebugHelper(self.as_path())).finish()
    }
}

impl<'a> Components<'a> {
    // how long is the prefix, if any?
    #[inline]
    fn prefix_len(&self) -> usize {
        if !HAS_PREFIXES {
            return 0;
        }
        self.prefix.as_ref().map(Prefix::len).unwrap_or(0)
    }

    #[inline]
    fn prefix_verbatim(&self) -> bool {
        if !HAS_PREFIXES {
            return false;
        }
        self.prefix.as_ref().map(Prefix::is_verbatim).unwrap_or(false)
    }

    /// 从迭代的角度看，前缀还剩多少？
    #[inline]
    fn prefix_remaining(&self) -> usize {
        if !HAS_PREFIXES {
            return 0;
        }
        if self.front == State::Prefix { self.prefix_len() } else { 0 }
    }

    // Given the iteration so far, how much of the pre-State::Body path is left?
    #[inline]
    fn len_before_body(&self) -> usize {
        let root = if self.front <= State::StartDir && self.has_physical_root { 1 } else { 0 };
        let cur_dir = if self.front <= State::StartDir && self.include_cur_dir() { 1 } else { 0 };
        self.prefix_remaining() + root + cur_dir
    }

    // is the iteration complete?
    #[inline]
    fn finished(&self) -> bool {
        self.front == State::Done || self.back == State::Done || self.front > self.back
    }

    #[inline]
    fn is_sep_byte(&self, b: u8) -> bool {
        if self.prefix_verbatim() { is_verbatim_sep(b) } else { is_sep_byte(b) }
    }

    /// 提取一个切片，对应于路径中留待迭代的那一部分。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let mut components = Path::new("/tmp/foo/bar.txt").components();
    /// components.next();
    /// components.next();
    ///
    /// assert_eq!(Path::new("foo/bar.txt"), components.as_path());
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn as_path(&self) -> &'a Path {
        let mut comps = self.clone();
        if comps.front == State::Body {
            comps.trim_left();
        }
        if comps.back == State::Body {
            comps.trim_right();
        }
        unsafe { Path::from_u8_slice(comps.path) }
    }

    /// *原来的*路径是不是有根的？
    fn has_root(&self) -> bool {
        if self.has_physical_root {
            return true;
        }
        if HAS_PREFIXES && let Some(p) = self.prefix {
            if p.has_implicit_root() {
                return true;
            }
        }
        false
    }

    /// 规范化后的路径是否应该包含开头的 . ？
    fn include_cur_dir(&self) -> bool {
        if self.has_root() {
            return false;
        }
        let slice = &self.path[self.prefix_remaining()..];
        match slice {
            [b'.'] => true,
            [b'.', b, ..] => self.is_sep_byte(*b),
            _ => false,
        }
    }

    // parse a given byte sequence following the OsStr encoding into the
    // corresponding path component
    unsafe fn parse_single_component<'b>(&self, comp: &'b [u8]) -> Option<Component<'b>> {
        match comp {
            b"." if HAS_PREFIXES && self.prefix_verbatim() => Some(Component::CurDir),
            b"." => None, // . components are normalized away, except at
            // the beginning of a path, which is treated
            // separately via `include_cur_dir`
            b".." => Some(Component::ParentDir),
            b"" => None,
            _ => Some(Component::Normal(unsafe { OsStr::from_encoded_bytes_unchecked(comp) })),
        }
    }

    // parse a component from the left, saying how many bytes to consume to
    // remove the component
    fn parse_next_component(&self) -> (usize, Option<Component<'a>>) {
        debug_assert!(self.front == State::Body);
        let (extra, comp) = match self.path.iter().position(|b| self.is_sep_byte(*b)) {
            None => (0, self.path),
            Some(i) => (1, &self.path[..i]),
        };
        // SAFETY: `comp` is a valid substring, since it is split on a separator.
        (comp.len() + extra, unsafe { self.parse_single_component(comp) })
    }

    // parse a component from the right, saying how many bytes to consume to
    // remove the component
    fn parse_next_component_back(&self) -> (usize, Option<Component<'a>>) {
        debug_assert!(self.back == State::Body);
        let start = self.len_before_body();
        let (extra, comp) = match self.path[start..].iter().rposition(|b| self.is_sep_byte(*b)) {
            None => (0, &self.path[start..]),
            Some(i) => (1, &self.path[start + i + 1..]),
        };
        // SAFETY: `comp` is a valid substring, since it is split on a separator.
        (comp.len() + extra, unsafe { self.parse_single_component(comp) })
    }

    // trim away repeated separators (i.e., empty components) on the left
    fn trim_left(&mut self) {
        while !self.path.is_empty() {
            let (size, comp) = self.parse_next_component();
            if comp.is_some() {
                return;
            } else {
                self.path = &self.path[size..];
            }
        }
    }

    // trim away repeated separators (i.e., empty components) on the right
    fn trim_right(&mut self) {
        while self.path.len() > self.len_before_body() {
            let (size, comp) = self.parse_next_component_back();
            if comp.is_some() {
                return;
            } else {
                self.path = &self.path[..self.path.len() - size];
            }
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<Path> for Components<'_> {
    #[inline]
    fn as_ref(&self) -> &Path {
        self.as_path()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<OsStr> for Components<'_> {
    #[inline]
    fn as_ref(&self) -> &OsStr {
        self.as_path().as_os_str()
    }
}

#[stable(feature = "path_iter_debug", since = "1.13.0")]
impl fmt::Debug for Iter<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        struct DebugHelper<'a>(&'a Path);

        impl fmt::Debug for DebugHelper<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.debug_list().entries(self.0.iter()).finish()
            }
        }

        f.debug_tuple("Iter").field(&DebugHelper(self.as_path())).finish()
    }
}

impl<'a> Iter<'a> {
    /// 提取一个切片，对应于路径中留待迭代的那一部分。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let mut iter = Path::new("/tmp/foo/bar.txt").iter();
    /// iter.next();
    /// iter.next();
    ///
    /// assert_eq!(Path::new("foo/bar.txt"), iter.as_path());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub fn as_path(&self) -> &'a Path {
        self.inner.as_path()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<Path> for Iter<'_> {
    #[inline]
    fn as_ref(&self) -> &Path {
        self.as_path()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<OsStr> for Iter<'_> {
    #[inline]
    fn as_ref(&self) -> &OsStr {
        self.as_path().as_os_str()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> Iterator for Iter<'a> {
    type Item = &'a OsStr;

    #[inline]
    fn next(&mut self) -> Option<&'a OsStr> {
        self.inner.next().map(Component::as_os_str)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> DoubleEndedIterator for Iter<'a> {
    #[inline]
    fn next_back(&mut self) -> Option<&'a OsStr> {
        self.inner.next_back().map(Component::as_os_str)
    }
}

#[stable(feature = "fused", since = "1.26.0")]
impl FusedIterator for Iter<'_> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> Iterator for Components<'a> {
    type Item = Component<'a>;

    fn next(&mut self) -> Option<Component<'a>> {
        while !self.finished() {
            match self.front {
                // most likely case first
                State::Body if !self.path.is_empty() => {
                    let (size, comp) = self.parse_next_component();
                    self.path = &self.path[size..];
                    if comp.is_some() {
                        return comp;
                    }
                }
                State::Body => {
                    self.front = State::Done;
                }
                State::StartDir => {
                    self.front = State::Body;
                    if self.has_physical_root {
                        debug_assert!(!self.path.is_empty());
                        self.path = &self.path[1..];
                        return Some(Component::RootDir);
                    } else if HAS_PREFIXES && let Some(p) = self.prefix {
                        if p.has_implicit_root() && !p.is_verbatim() {
                            return Some(Component::RootDir);
                        }
                    } else if self.include_cur_dir() {
                        debug_assert!(!self.path.is_empty());
                        self.path = &self.path[1..];
                        return Some(Component::CurDir);
                    }
                }
                _ if const { !HAS_PREFIXES } => unreachable!(),
                State::Prefix if self.prefix_len() == 0 => {
                    self.front = State::StartDir;
                }
                State::Prefix => {
                    self.front = State::StartDir;
                    debug_assert!(self.prefix_len() <= self.path.len());
                    let raw = &self.path[..self.prefix_len()];
                    self.path = &self.path[self.prefix_len()..];
                    return Some(Component::Prefix(PrefixComponent {
                        raw: unsafe { OsStr::from_encoded_bytes_unchecked(raw) },
                        parsed: self.prefix.unwrap(),
                    }));
                }
                State::Done => unreachable!(),
            }
        }
        None
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> DoubleEndedIterator for Components<'a> {
    fn next_back(&mut self) -> Option<Component<'a>> {
        while !self.finished() {
            match self.back {
                State::Body if self.path.len() > self.len_before_body() => {
                    let (size, comp) = self.parse_next_component_back();
                    self.path = &self.path[..self.path.len() - size];
                    if comp.is_some() {
                        return comp;
                    }
                }
                State::Body => {
                    self.back = State::StartDir;
                }
                State::StartDir => {
                    self.back = if HAS_PREFIXES { State::Prefix } else { State::Done };
                    if self.has_physical_root {
                        self.path = &self.path[..self.path.len() - 1];
                        return Some(Component::RootDir);
                    } else if HAS_PREFIXES && let Some(p) = self.prefix {
                        if p.has_implicit_root() && !p.is_verbatim() {
                            return Some(Component::RootDir);
                        }
                    } else if self.include_cur_dir() {
                        self.path = &self.path[..self.path.len() - 1];
                        return Some(Component::CurDir);
                    }
                }
                _ if !HAS_PREFIXES => unreachable!(),
                State::Prefix if self.prefix_len() > 0 => {
                    self.back = State::Done;
                    return Some(Component::Prefix(PrefixComponent {
                        raw: unsafe { OsStr::from_encoded_bytes_unchecked(self.path) },
                        parsed: self.prefix.unwrap(),
                    }));
                }
                State::Prefix => {
                    self.back = State::Done;
                    return None;
                }
                State::Done => unreachable!(),
            }
        }
        None
    }
}

#[stable(feature = "fused", since = "1.26.0")]
impl FusedIterator for Components<'_> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> PartialEq for Components<'a> {
    #[inline]
    fn eq(&self, other: &Components<'a>) -> bool {
        let Components { path: _, front: _, back: _, has_physical_root: _, prefix: _ } = self;

        // Fast path for exact matches, e.g. for hashmap lookups.
        // Don't explicitly compare the prefix or has_physical_root fields since they'll
        // either be covered by the `path` buffer or are only relevant for `prefix_verbatim()`.
        if self.path.len() == other.path.len()
            && self.front == other.front
            && self.back == State::Body
            && other.back == State::Body
            && self.prefix_verbatim() == other.prefix_verbatim()
        {
            // possible future improvement: this could bail out earlier if there were a
            // reverse memcmp/bcmp comparing back to front
            if self.path == other.path {
                return true;
            }
        }

        // compare back to front since absolute paths often share long prefixes
        Iterator::eq(self.clone().rev(), other.clone().rev())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Eq for Components<'_> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> PartialOrd for Components<'a> {
    #[inline]
    fn partial_cmp(&self, other: &Components<'a>) -> Option<cmp::Ordering> {
        Some(compare_components(self.clone(), other.clone()))
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Ord for Components<'_> {
    #[inline]
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        compare_components(self.clone(), other.clone())
    }
}

fn compare_components(mut left: Components<'_>, mut right: Components<'_>) -> cmp::Ordering {
    // Fast path for long shared prefixes
    //
    // - compare raw bytes to find first mismatch
    // - backtrack to find separator before mismatch to avoid ambiguous parsings of '.' or '..' characters
    // - if found update state to only do a component-wise comparison on the remainder,
    //   otherwise do it on the full path
    //
    // The fast path isn't taken for paths with a PrefixComponent to avoid backtracking into
    // the middle of one
    if left.prefix.is_none() && right.prefix.is_none() && left.front == right.front {
        // possible future improvement: a [u8]::first_mismatch simd implementation
        let first_difference = match left.path.iter().zip(right.path).position(|(&a, &b)| a != b) {
            None if left.path.len() == right.path.len() => return cmp::Ordering::Equal,
            None => left.path.len().min(right.path.len()),
            Some(diff) => diff,
        };

        if let Some(previous_sep) =
            left.path[..first_difference].iter().rposition(|&b| left.is_sep_byte(b))
        {
            let mismatched_component_start = previous_sep + 1;
            left.path = &left.path[mismatched_component_start..];
            left.front = State::Body;
            right.path = &right.path[mismatched_component_start..];
            right.front = State::Body;
        }
    }

    Iterator::cmp(left, right)
}

/// 一个对 [`Path`] 及其所有祖先目录进行迭代的迭代器。
///
/// 这个 `struct` 是由 [`Path`] 上的 [`ancestors`] 方法创建的。
/// 更多信息请参阅它的文档。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::path::Path;
///
/// let path = Path::new("/foo/bar");
///
/// for ancestor in path.ancestors() {
///     println!("{}", ancestor.display());
/// }
/// ```
///
/// [`ancestors`]: Path::ancestors
#[derive(Copy, Clone, Debug)]
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[stable(feature = "path_ancestors", since = "1.28.0")]
pub struct Ancestors<'a> {
    next: Option<&'a Path>,
}

#[stable(feature = "path_ancestors", since = "1.28.0")]
impl<'a> Iterator for Ancestors<'a> {
    type Item = &'a Path;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let next = self.next;
        self.next = next.and_then(Path::parent);
        next
    }
}

#[stable(feature = "path_ancestors", since = "1.28.0")]
impl FusedIterator for Ancestors<'_> {}

////////////////////////////////////////////////////////////////////////////////
// Basic types and traits
////////////////////////////////////////////////////////////////////////////////

/// 一个拥有的、可变的路径（类似于 [`String`]）。
///
/// 这个类型提供了像 [`push`] 和 [`set_extension`] 这样的方法来原地
/// 修改路径。它还实现了 [`Deref`] 到 [`Path`]，这意味着
/// [`Path`] 切片上的所有方法也都可以用在 `PathBuf` 值上。
///
/// [`push`]: PathBuf::push
/// [`set_extension`]: PathBuf::set_extension
///
/// 关于总体做法的更多细节，可以在
/// [模块文档](self) 中找到。
///
/// # <a id="examples"></a>示例
///
/// 你可以用 [`push`] 从一些组件拼出一个 `PathBuf`，
/// 这些组件是：
///
/// ```
/// use std::path::PathBuf;
///
/// let mut path = PathBuf::new();
///
/// path.push(r"C:\");
/// path.push("windows");
/// path.push("system32");
///
/// path.set_extension("dll");
/// ```
///
/// 不过，[`push`] 最适合用在动态的场合。如果你事先知道所有的组件，
/// 下面是更好的做法：
///
/// ```
/// use std::path::PathBuf;
///
/// let path: PathBuf = [r"C:\", "windows", "system32.dll"].iter().collect();
/// ```
///
/// 我们还可以做得更好！既然这些都是字符串，我们可以用
/// `From::from`：
///
/// ```
/// use std::path::PathBuf;
///
/// let path = PathBuf::from(r"C:\windows\system32.dll");
/// ```
///
/// 哪种方法最好，取决于你所处的情况。
///
/// 注意，`PathBuf` 并不总是会清理它的参数，例如
/// [`push`] 允许用包含分隔符的字符串构造路径：
///
/// ```
/// use std::path::PathBuf;
///
/// let mut path = PathBuf::new();
///
/// path.push(r"C:\");
/// path.push("windows");
/// path.push(r"..\otherdir");
/// path.push("system32");
/// ```
///
/// 对于这样的输入，`PathBuf` 的行为将来可能会改成 panic。
/// 要添加由多个部分组成的路径，应该使用 [`Extend::extend`]。
#[cfg_attr(not(test), rustc_diagnostic_item = "PathBuf")]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct PathBuf {
    inner: OsString,
}

impl PathBuf {
    /// 分配一个空的 `PathBuf`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::PathBuf;
    ///
    /// let path = PathBuf::new();
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    #[rustc_const_stable(feature = "const_pathbuf_osstring_new", since = "1.91.0")]
    pub const fn new() -> PathBuf {
        PathBuf { inner: OsString::new() }
    }

    /// 创建一个新的 `PathBuf`，它带有一个给定的容量，用来创建
    /// 内部的 [`OsString`]。请参阅 [`OsString`] 上定义的 [`with_capacity`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::PathBuf;
    ///
    /// let mut path = PathBuf::with_capacity(10);
    /// let capacity = path.capacity();
    ///
    /// // This push is done without reallocating
    /// path.push(r"C:\");
    ///
    /// assert_eq!(capacity, path.capacity());
    /// ```
    ///
    /// [`with_capacity`]: OsString::with_capacity
    #[stable(feature = "path_buf_capacity", since = "1.44.0")]
    #[must_use]
    #[inline]
    pub fn with_capacity(capacity: usize) -> PathBuf {
        PathBuf { inner: OsString::with_capacity(capacity) }
    }

    /// 强制转换成一个 [`Path`] 切片。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    ///
    /// let p = PathBuf::from("/test");
    /// assert_eq!(Path::new("/test"), p.as_path());
    /// ```
    #[cfg_attr(not(test), rustc_diagnostic_item = "pathbuf_as_path")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub fn as_path(&self) -> &Path {
        self
    }

    /// 消耗并泄漏这个 `PathBuf`，返回一个指向其内容的可变引用，
    /// 也就是 `&'a mut Path`。
    ///
    /// 返回的生命周期由调用者自由选择，包括 'static。
    /// 实际上，这个函数最适合用于在程序剩余生命期内
    /// 一直存活的数据，因为 drop 返回的引用会导致内存泄漏。
    ///
    /// 它不会重新分配或缩小这个 `PathBuf`，所以泄漏的那块分配可能包含
    /// 不属于返回切片的多余容量。如果你想丢弃多余的
    /// 容量，请调用 [`into_boxed_path`]，然后再调用 [`Box::leak`]。
    /// 不过，要记住，修剪容量可能会导致一次重新分配和复制。
    ///
    /// [`into_boxed_path`]: Self::into_boxed_path
    #[stable(feature = "os_string_pathbuf_leak", since = "1.89.0")]
    #[inline]
    pub fn leak<'a>(self) -> &'a mut Path {
        Path::from_inner_mut(self.inner.leak())
    }

    /// 用 `path` 扩展 `self`。
    ///
    /// 如果 `path` 是绝对路径，它会替换当前的路径。
    ///
    /// 在 Windows 上：
    ///
    /// * 如果 `path` 有根但没有前缀（例如，`\windows`），它
    ///   替换 `self` 中除前缀（如果有的话）之外的所有内容。
    /// * 如果 `path` 有前缀但没有根，它会替换 `self`。
    /// * 如果 `self` 有一个原样前缀（verbatim prefix，例如 `\\?\C:\windows`）
    ///   并且 `path` 不为空，新路径会被规范化：所有
    ///   对 `.` 和 `..` 的引用都会被移除。
    ///
    /// 如果你需要的是一个新的 `PathBuf`，请考虑使用 [`Path::join`]，
    /// 而不是在一个克隆出来的 `PathBuf` 上使用这个函数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 压入一个相对路径会扩展现有的路径：
    ///
    /// ```
    /// use std::path::PathBuf;
    ///
    /// let mut path = PathBuf::from("/tmp");
    /// path.push("file.bk");
    /// assert_eq!(path, PathBuf::from("/tmp/file.bk"));
    /// ```
    ///
    /// 压入一个绝对路径会替换现有的路径：
    ///
    /// ```
    /// use std::path::PathBuf;
    ///
    /// let mut path = PathBuf::from("/tmp");
    /// path.push("/etc");
    /// assert_eq!(path, PathBuf::from("/etc"));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_confusables("append", "put")]
    pub fn push<P: AsRef<Path>>(&mut self, path: P) {
        self._push(path.as_ref())
    }

    fn _push(&mut self, path: &Path) {
        // in general, a separator is needed if the rightmost byte is not a separator
        let buf = self.inner.as_encoded_bytes();
        let mut need_sep = buf.last().map(|c| !is_sep_byte(*c)).unwrap_or(false);

        let self_comps = self.components();
        let self_prefix_len = self_comps.prefix_len();

        // in the special case of `C:` on Windows, do *not* add a separator
        if self_prefix_len > 0
            && self_prefix_len == self_comps.path.len()
            && self_comps.prefix.unwrap().is_drive()
        {
            need_sep = false
        }

        let path_comps = path.components();

        let need_clear = if cfg!(any(target_os = "windows", target_os = "cygwin")) {
            // Windows/Cygwin: If path is absolute and its prefix is none, it is like `\foo`
            // (Windows) or `/foo` (Cygwin), and will be handled below.
            path_comps.prefix.is_some()
        } else {
            // On Unix: prefix is always None.
            path.is_absolute() || path_comps.prefix.is_some()
        };

        // absolute `path` replaces `self`
        if need_clear {
            self.inner.clear();

        // verbatim paths need . and .. removed
        } else if self_comps.prefix_verbatim() && !path.inner.is_empty() {
            let mut buf: Vec<_> = self_comps.collect();
            for c in path_comps {
                match c {
                    Component::RootDir => {
                        buf.truncate(1);
                        buf.push(c);
                    }
                    Component::CurDir => (),
                    Component::ParentDir => {
                        if let Some(Component::Normal(_)) = buf.last() {
                            buf.pop();
                        }
                    }
                    _ => buf.push(c),
                }
            }

            let mut res = OsString::new();
            let mut need_sep = false;

            for c in buf {
                if need_sep && c != Component::RootDir {
                    res.push(MAIN_SEPARATOR_STR);
                }
                res.push(c.as_os_str());
                need_sep = c != Component::RootDir;
            }

            self.inner = res;
            return;

        // `path` has a root but no prefix, e.g., `\windows` (Windows only)
        } else if path_comps.has_root() {
            self.inner.truncate(self_prefix_len);

        // `path` is a pure relative path
        } else if need_sep {
            self.inner.push(MAIN_SEPARATOR_STR);
        }

        self.inner.push(path);
    }

    /// 把 `self` 截断到 [`self.parent`]。
    ///
    /// 如果 [`self.parent`] 是 [`None`]，就返回 `false`，什么也不做。
    /// 否则，返回 `true`。
    ///
    /// [`self.parent`]: Path::parent
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    ///
    /// let mut p = PathBuf::from("/spirited/away.rs");
    ///
    /// p.pop();
    /// assert_eq!(Path::new("/spirited"), p);
    /// p.pop();
    /// assert_eq!(Path::new("/"), p);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn pop(&mut self) -> bool {
        match self.parent().map(|p| p.as_u8_slice().len()) {
            Some(len) => {
                self.inner.truncate(len);
                true
            }
            None => false,
        }
    }

    /// 设置这个路径是否带有一个结尾的[分隔符](MAIN_SEPARATOR)。
    ///
    /// 如果可能，[`has_trailing_sep`](Path::has_trailing_sep) 返回的值会
    /// 和提供的值相同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(path_trailing_sep)]
    /// use std::path::PathBuf;
    ///
    /// let mut p = PathBuf::from("dir");
    ///
    /// assert!(!p.has_trailing_sep());
    /// p.set_trailing_sep(false);
    /// assert!(!p.has_trailing_sep());
    /// p.set_trailing_sep(true);
    /// assert!(p.has_trailing_sep());
    /// p.set_trailing_sep(false);
    /// assert!(!p.has_trailing_sep());
    ///
    /// p = PathBuf::from("/");
    /// assert!(p.has_trailing_sep());
    /// p.set_trailing_sep(false);
    /// assert!(p.has_trailing_sep());
    /// ```
    #[unstable(feature = "path_trailing_sep", issue = "142503")]
    pub fn set_trailing_sep(&mut self, trailing_sep: bool) {
        if trailing_sep { self.push_trailing_sep() } else { self.pop_trailing_sep() }
    }

    /// 给这个路径添加一个结尾的[分隔符](MAIN_SEPARATOR)。
    ///
    /// 这和 [`Path::with_trailing_sep`] 的作用类似，但它修改的是底层的 `PathBuf`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(path_trailing_sep)]
    /// use std::ffi::OsStr;
    /// use std::path::PathBuf;
    ///
    /// let mut p = PathBuf::from("dir");
    ///
    /// assert!(!p.has_trailing_sep());
    /// p.push_trailing_sep();
    /// assert!(p.has_trailing_sep());
    /// p.push_trailing_sep();
    /// assert!(p.has_trailing_sep());
    ///
    /// p = PathBuf::from("dir/");
    /// p.push_trailing_sep();
    /// assert_eq!(p.as_os_str(), OsStr::new("dir/"));
    /// ```
    #[unstable(feature = "path_trailing_sep", issue = "142503")]
    pub fn push_trailing_sep(&mut self) {
        if !self.has_trailing_sep() {
            self.push("");
        }
    }

    /// 如果可能，从路径中移除一个结尾的[分隔符](MAIN_SEPARATOR)。
    ///
    /// 这和 [`Path::trim_trailing_sep`] 的作用类似，但它修改的是底层的 `PathBuf`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(path_trailing_sep)]
    /// use std::ffi::OsStr;
    /// use std::path::PathBuf;
    ///
    /// let mut p = PathBuf::from("dir//");
    ///
    /// assert!(p.has_trailing_sep());
    /// assert_eq!(p.as_os_str(), OsStr::new("dir//"));
    /// p.pop_trailing_sep();
    /// assert!(!p.has_trailing_sep());
    /// assert_eq!(p.as_os_str(), OsStr::new("dir"));
    /// p.pop_trailing_sep();
    /// assert!(!p.has_trailing_sep());
    /// assert_eq!(p.as_os_str(), OsStr::new("dir"));
    ///
    /// p = PathBuf::from("/");
    /// assert!(p.has_trailing_sep());
    /// p.pop_trailing_sep();
    /// assert!(p.has_trailing_sep());
    /// ```
    #[unstable(feature = "path_trailing_sep", issue = "142503")]
    pub fn pop_trailing_sep(&mut self) {
        self.inner.truncate(self.trim_trailing_sep().as_os_str().len());
    }

    /// 把 [`self.file_name`] 更新为 `file_name`。
    ///
    /// 如果 [`self.file_name`] 原来是 [`None`]，这相当于压入
    /// `file_name`。
    ///
    /// 否则，这相当于调用 [`pop`]，然后压入
    /// `file_name`。新路径会是原路径的一个兄弟。（也就是说，
    /// 它们会有同一个父目录。）
    ///
    /// 这个参数不会被清理，所以可以包含分隔符。这个
    /// 行为将来可能会改成 panic。
    ///
    /// [`self.file_name`]: Path::file_name
    /// [`pop`]: PathBuf::pop
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::PathBuf;
    ///
    /// let mut buf = PathBuf::from("/");
    /// assert!(buf.file_name() == None);
    ///
    /// buf.set_file_name("foo.txt");
    /// assert!(buf == PathBuf::from("/foo.txt"));
    /// assert!(buf.file_name().is_some());
    ///
    /// buf.set_file_name("bar.txt");
    /// assert!(buf == PathBuf::from("/bar.txt"));
    ///
    /// buf.set_file_name("baz");
    /// assert!(buf == PathBuf::from("/baz"));
    ///
    /// buf.set_file_name("../b/c.txt");
    /// assert!(buf == PathBuf::from("/../b/c.txt"));
    ///
    /// buf.set_file_name("baz");
    /// assert!(buf == PathBuf::from("/../b/baz"));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn set_file_name<S: AsRef<OsStr>>(&mut self, file_name: S) {
        self._set_file_name(file_name.as_ref())
    }

    fn _set_file_name(&mut self, file_name: &OsStr) {
        if self.file_name().is_some() {
            let popped = self.pop();
            debug_assert!(popped);
        }
        self.push(file_name);
    }

    /// 把 [`self.extension`] 更新为 `Some(extension)`，或者更新为 `None`，条件是
    /// `extension` 为空。
    ///
    /// 如果 [`self.file_name`] 是 [`None`]，就返回 `false`，什么也不做；
    /// 否则，返回 `true` 并更新扩展名。
    ///
    /// 如果 [`self.extension`] 是 [`None`]，就添加扩展名；否则
    /// 就替换它。
    ///
    /// 如果 `extension` 是空字符串，之后 [`self.extension`] 会是 [`None`]，
    /// 而不是 `Some("")`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果传入的扩展名包含路径分隔符（请参阅
    /// [`is_separator`]），就会 panic。
    ///
    /// # <a id="caveats"></a>注意事项
    ///
    /// 新的 `extension` 可以包含点，并且会被完整地使用，
    /// 但只有最后一个点之后的那部分会体现在
    /// [`self.extension`] 中。
    ///
    /// 如果文件主干（file stem）内部包含点，并且 `extension` 为空，
    /// 旧文件主干的一部分会被当作新的 [`self.extension`]。
    ///
    /// 请参阅下面的示例。
    ///
    /// [`self.file_name`]: Path::file_name
    /// [`self.extension`]: Path::extension
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    ///
    /// let mut p = PathBuf::from("/feel/the");
    ///
    /// p.set_extension("force");
    /// assert_eq!(Path::new("/feel/the.force"), p.as_path());
    ///
    /// p.set_extension("dark.side");
    /// assert_eq!(Path::new("/feel/the.dark.side"), p.as_path());
    ///
    /// p.set_extension("cookie");
    /// assert_eq!(Path::new("/feel/the.dark.cookie"), p.as_path());
    ///
    /// p.set_extension("");
    /// assert_eq!(Path::new("/feel/the.dark"), p.as_path());
    ///
    /// p.set_extension("");
    /// assert_eq!(Path::new("/feel/the"), p.as_path());
    ///
    /// p.set_extension("");
    /// assert_eq!(Path::new("/feel/the"), p.as_path());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn set_extension<S: AsRef<OsStr>>(&mut self, extension: S) -> bool {
        self._set_extension(extension.as_ref())
    }

    fn _set_extension(&mut self, extension: &OsStr) -> bool {
        validate_extension(extension);

        let file_stem = match self.file_stem() {
            None => return false,
            Some(f) => f.as_encoded_bytes(),
        };

        // truncate until right after the file stem
        let end_file_stem = file_stem[file_stem.len()..].as_ptr().addr();
        let start = self.inner.as_encoded_bytes().as_ptr().addr();
        self.inner.truncate(end_file_stem.wrapping_sub(start));

        // add the new extension, if any
        let new = extension.as_encoded_bytes();
        if !new.is_empty() {
            self.inner.reserve_exact(new.len() + 1);
            self.inner.push(".");
            // SAFETY: Since a UTF-8 string was just pushed, it is not possible
            // for the buffer to end with a surrogate half.
            unsafe { self.inner.extend_from_slice_unchecked(new) };
        }

        true
    }

    /// 把 `extension` 追加到 [`self.extension`] 后面。
    ///
    /// 如果 [`self.file_name`] 是 [`None`]，就返回 `false`，什么也不做；
    /// 否则，返回 `true` 并更新扩展名。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果传入的扩展名包含路径分隔符（请参阅
    /// [`is_separator`]），就会 panic。
    ///
    /// # <a id="caveats"></a>注意事项
    ///
    /// 追加的 `extension` 可以包含点，并且会被完整地使用，
    /// 但只有最后一个点之后的那部分会体现在
    /// [`self.extension`] 中。
    ///
    /// 请参阅下面的示例。
    ///
    /// [`self.file_name`]: Path::file_name
    /// [`self.extension`]: Path::extension
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    ///
    /// let mut p = PathBuf::from("/feel/the");
    ///
    /// p.add_extension("formatted");
    /// assert_eq!(Path::new("/feel/the.formatted"), p.as_path());
    ///
    /// p.add_extension("dark.side");
    /// assert_eq!(Path::new("/feel/the.formatted.dark.side"), p.as_path());
    ///
    /// p.set_extension("cookie");
    /// assert_eq!(Path::new("/feel/the.formatted.dark.cookie"), p.as_path());
    ///
    /// p.set_extension("");
    /// assert_eq!(Path::new("/feel/the.formatted.dark"), p.as_path());
    ///
    /// p.add_extension("");
    /// assert_eq!(Path::new("/feel/the.formatted.dark"), p.as_path());
    /// ```
    #[stable(feature = "path_add_extension", since = "1.91.0")]
    pub fn add_extension<S: AsRef<OsStr>>(&mut self, extension: S) -> bool {
        self._add_extension(extension.as_ref())
    }

    fn _add_extension(&mut self, extension: &OsStr) -> bool {
        validate_extension(extension);

        let file_name = match self.file_name() {
            None => return false,
            Some(f) => f.as_encoded_bytes(),
        };

        let new = extension.as_encoded_bytes();
        if !new.is_empty() {
            // truncate until right after the file name
            // this is necessary for trimming the trailing separator
            let end_file_name = file_name[file_name.len()..].as_ptr().addr();
            let start = self.inner.as_encoded_bytes().as_ptr().addr();
            self.inner.truncate(end_file_name.wrapping_sub(start));

            // append the new extension
            self.inner.reserve_exact(new.len() + 1);
            self.inner.push(".");
            // SAFETY: Since a UTF-8 string was just pushed, it is not possible
            // for the buffer to end with a surrogate half.
            unsafe { self.inner.extend_from_slice_unchecked(new) };
        }

        true
    }

    /// 返回一个指向底层 [`OsString`] 实例的可变引用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    ///
    /// let mut path = PathBuf::from("/foo");
    ///
    /// path.push("bar");
    /// assert_eq!(path, Path::new("/foo/bar"));
    ///
    /// // OsString's `push` does not add a separator.
    /// path.as_mut_os_string().push("baz");
    /// assert_eq!(path, Path::new("/foo/barbaz"));
    /// ```
    #[stable(feature = "path_as_mut_os_str", since = "1.70.0")]
    #[must_use]
    #[inline]
    pub fn as_mut_os_string(&mut self) -> &mut OsString {
        &mut self.inner
    }

    /// 消耗这个 `PathBuf`，交出它内部的 [`OsString`] 存储。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::PathBuf;
    ///
    /// let p = PathBuf::from("/the/head");
    /// let os_str = p.into_os_string();
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[inline]
    pub fn into_os_string(self) -> OsString {
        self.inner
    }

    /// 如果这个 `PathBuf` 包含有效的 Unicode 数据，就把它转换成 `String`。
    ///
    /// 失败时，会返回原来的 `PathBuf` 的所有权。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::PathBuf;
    ///
    /// let path_buf = PathBuf::from("foo");
    /// let string = path_buf.into_string();
    /// assert_eq!(string, Ok(String::from("foo")));
    /// ```
    #[stable(feature = "pathbuf_into_string", since = "1.98.0")]
    pub fn into_string(self) -> Result<String, PathBuf> {
        self.into_os_string().into_string().map_err(PathBuf::from)
    }

    /// 把这个 `PathBuf` 转换成一个[装进盒子里的](Box) [`Path`]。
    #[stable(feature = "into_boxed_path", since = "1.20.0")]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[inline]
    pub fn into_boxed_path(self) -> Box<Path> {
        let rw = Box::into_raw(self.inner.into_boxed_os_str()) as *mut Path;
        unsafe { Box::from_raw(rw) }
    }

    /// 在底层的 [`OsString`] 实例上调用 [`capacity`]。
    ///
    /// [`capacity`]: OsString::capacity
    #[stable(feature = "path_buf_capacity", since = "1.44.0")]
    #[must_use]
    #[inline]
    pub fn capacity(&self) -> usize {
        self.inner.capacity()
    }

    /// 在底层的 [`OsString`] 实例上调用 [`clear`]。
    ///
    /// [`clear`]: OsString::clear
    #[stable(feature = "path_buf_capacity", since = "1.44.0")]
    #[inline]
    pub fn clear(&mut self) {
        self.inner.clear()
    }

    /// 在底层的 [`OsString`] 实例上调用 [`reserve`]。
    ///
    /// [`reserve`]: OsString::reserve
    #[stable(feature = "path_buf_capacity", since = "1.44.0")]
    #[inline]
    pub fn reserve(&mut self, additional: usize) {
        self.inner.reserve(additional)
    }

    /// 在底层的 [`OsString`] 实例上调用 [`try_reserve`]。
    ///
    /// [`try_reserve`]: OsString::try_reserve
    #[stable(feature = "try_reserve_2", since = "1.63.0")]
    #[inline]
    pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
        self.inner.try_reserve(additional)
    }

    /// 在底层的 [`OsString`] 实例上调用 [`reserve_exact`]。
    ///
    /// [`reserve_exact`]: OsString::reserve_exact
    #[stable(feature = "path_buf_capacity", since = "1.44.0")]
    #[inline]
    pub fn reserve_exact(&mut self, additional: usize) {
        self.inner.reserve_exact(additional)
    }

    /// 在底层的 [`OsString`] 实例上调用 [`try_reserve_exact`]。
    ///
    /// [`try_reserve_exact`]: OsString::try_reserve_exact
    #[stable(feature = "try_reserve_2", since = "1.63.0")]
    #[inline]
    pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
        self.inner.try_reserve_exact(additional)
    }

    /// 在底层的 [`OsString`] 实例上调用 [`shrink_to_fit`]。
    ///
    /// [`shrink_to_fit`]: OsString::shrink_to_fit
    #[stable(feature = "path_buf_capacity", since = "1.44.0")]
    #[inline]
    pub fn shrink_to_fit(&mut self) {
        self.inner.shrink_to_fit()
    }

    /// 在底层的 [`OsString`] 实例上调用 [`shrink_to`]。
    ///
    /// [`shrink_to`]: OsString::shrink_to
    #[stable(feature = "shrink_to", since = "1.56.0")]
    #[inline]
    pub fn shrink_to(&mut self, min_capacity: usize) {
        self.inner.shrink_to(min_capacity)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Clone for PathBuf {
    #[inline]
    fn clone(&self) -> Self {
        PathBuf { inner: self.inner.clone() }
    }

    /// 把 `source` 的内容克隆到 `self` 里。
    ///
    /// 这个方法比直接把 `source.clone()` 赋值给 `self` 更好，
    /// 因为它在可能的时候会避免重新分配。
    #[inline]
    fn clone_from(&mut self, source: &Self) {
        self.inner.clone_from(&source.inner)
    }
}

#[stable(feature = "box_from_path", since = "1.17.0")]
impl From<&Path> for Box<Path> {
    /// 从一个引用创建一个装进盒子的 [`Path`]。
    ///
    /// 这会分配内存，并把 `path` 克隆进去。
    fn from(path: &Path) -> Box<Path> {
        Box::clone_from_ref(path)
    }
}

#[stable(feature = "box_from_mut_slice", since = "1.84.0")]
impl From<&mut Path> for Box<Path> {
    /// 从一个引用创建一个装进盒子的 [`Path`]。
    ///
    /// 这会分配内存，并把 `path` 克隆进去。
    fn from(path: &mut Path) -> Box<Path> {
        Self::from(&*path)
    }
}

#[stable(feature = "box_from_cow", since = "1.45.0")]
impl From<Cow<'_, Path>> for Box<Path> {
    /// 从一个写时复制（clone-on-write）指针创建一个装进盒子的 [`Path`]。
    ///
    /// 从 `Cow::Owned` 转换不会克隆，也不会分配。
    #[inline]
    fn from(cow: Cow<'_, Path>) -> Box<Path> {
        match cow {
            Cow::Borrowed(path) => Box::from(path),
            Cow::Owned(path) => Box::from(path),
        }
    }
}

#[stable(feature = "path_buf_from_box", since = "1.18.0")]
impl From<Box<Path>> for PathBuf {
    /// 把一个 <code>[Box]&lt;[Path]&gt;</code> 转换成 [`PathBuf`]。
    ///
    /// 这个转换不会分配内存，也不会复制内存。
    #[inline]
    fn from(boxed: Box<Path>) -> PathBuf {
        boxed.into_path_buf()
    }
}

#[stable(feature = "box_from_path_buf", since = "1.20.0")]
impl From<PathBuf> for Box<Path> {
    /// 把一个 [`PathBuf`] 转换成 <code>[Box]&lt;[Path]&gt;</code>。
    ///
    /// 这个转换目前应该不会分配内存，
    /// 但并不保证在所有平台上或在将来所有版本中都是这样。
    #[inline]
    fn from(p: PathBuf) -> Box<Path> {
        p.into_boxed_path()
    }
}

#[stable(feature = "more_box_slice_clone", since = "1.29.0")]
impl<A: Allocator + Clone> Clone for Box<Path, A> {
    #[inline]
    fn clone(&self) -> Self {
        Box::clone_from_ref_in(&**self, Self::allocator(self).clone())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + AsRef<OsStr>> From<&T> for PathBuf {
    /// 把一个借用的 [`OsStr`] 转换成 [`PathBuf`]。
    ///
    /// 这会分配一个 [`PathBuf`]，并把数据复制进去。
    #[inline]
    fn from(s: &T) -> PathBuf {
        PathBuf::from(s.as_ref().to_os_string())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl From<OsString> for PathBuf {
    /// 把一个 [`OsString`] 转换成 [`PathBuf`]。
    ///
    /// 这个转换不会分配内存，也不会复制内存。
    #[inline]
    fn from(s: OsString) -> PathBuf {
        PathBuf { inner: s }
    }
}

#[stable(feature = "from_path_buf_for_os_string", since = "1.14.0")]
impl From<PathBuf> for OsString {
    /// 把一个 [`PathBuf`] 转换成 [`OsString`]。
    ///
    /// 这个转换不会分配内存，也不会复制内存。
    #[inline]
    fn from(path_buf: PathBuf) -> OsString {
        path_buf.inner
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl From<String> for PathBuf {
    /// 把一个 [`String`] 转换成 [`PathBuf`]。
    ///
    /// 这个转换不会分配内存，也不会复制内存。
    #[inline]
    fn from(s: String) -> PathBuf {
        PathBuf::from(OsString::from(s))
    }
}

#[stable(feature = "path_from_str", since = "1.32.0")]
impl FromStr for PathBuf {
    type Err = !;

    #[inline]
    fn from_str(s: &str) -> Result<Self, !> {
        Ok(PathBuf::from(s))
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<P: AsRef<Path>> FromIterator<P> for PathBuf {
    /// 用一个迭代器里的 [`Path`] 元素创建一个新的 `PathBuf`。
    ///
    /// 它用 [`push`](Self::push) 来添加每个元素，所以可以用来拼接多个路径
    /// [组件](Components)。
    ///
    /// # <a id="examples"></a>示例
    /// ```
    /// # use std::path::PathBuf;
    /// let path = PathBuf::from_iter(["/tmp", "foo", "bar"]);
    /// assert_eq!(path, PathBuf::from("/tmp/foo/bar"));
    /// ```
    ///
    /// 关于路径是怎样构造的更多细节，请参阅 [`push`](Self::push) 的文档。
    fn from_iter<I: IntoIterator<Item = P>>(iter: I) -> PathBuf {
        let mut buf = PathBuf::new();
        buf.extend(iter);
        buf
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<P: AsRef<Path>> Extend<P> for PathBuf {
    /// 用来自 `iter` 的 [`Path`] 元素扩展 `self`。
    ///
    /// 它用 [`push`](Self::push) 来添加每个元素，所以可以用来拼接多个路径
    /// [组件](Components)。
    ///
    /// # <a id="examples"></a>示例
    /// ```
    /// # use std::path::PathBuf;
    /// let mut path = PathBuf::from("/tmp");
    /// path.extend(["foo", "bar", "file.txt"]);
    /// assert_eq!(path, PathBuf::from("/tmp/foo/bar/file.txt"));
    /// ```
    ///
    /// 关于路径是怎样构造的更多细节，请参阅 [`push`](Self::push) 的文档。
    fn extend<I: IntoIterator<Item = P>>(&mut self, iter: I) {
        iter.into_iter().for_each(move |p| self.push(p.as_ref()));
    }

    #[inline]
    fn extend_one(&mut self, p: P) {
        self.push(p.as_ref());
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for PathBuf {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, formatter)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl ops::Deref for PathBuf {
    type Target = Path;
    #[inline]
    fn deref(&self) -> &Path {
        Path::new(&self.inner)
    }
}

#[stable(feature = "path_buf_deref_mut", since = "1.68.0")]
impl ops::DerefMut for PathBuf {
    #[inline]
    fn deref_mut(&mut self) -> &mut Path {
        Path::from_inner_mut(&mut self.inner)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Borrow<Path> for PathBuf {
    #[inline]
    fn borrow(&self) -> &Path {
        self.deref()
    }
}

#[stable(feature = "default_for_pathbuf", since = "1.17.0")]
impl Default for PathBuf {
    #[inline]
    fn default() -> Self {
        PathBuf::new()
    }
}

#[stable(feature = "cow_from_path", since = "1.6.0")]
impl<'a> From<&'a Path> for Cow<'a, Path> {
    /// 从一个指向
    /// [`Path`] 的引用创建一个写时复制指针。
    ///
    /// 这个转换不会克隆，也不会分配。
    #[inline]
    fn from(s: &'a Path) -> Cow<'a, Path> {
        Cow::Borrowed(s)
    }
}

#[stable(feature = "cow_from_path", since = "1.6.0")]
impl<'a> From<PathBuf> for Cow<'a, Path> {
    /// 从一个拥有的
    /// [`PathBuf`] 实例创建一个写时复制指针。
    ///
    /// 这个转换不会克隆，也不会分配。
    #[inline]
    fn from(s: PathBuf) -> Cow<'a, Path> {
        Cow::Owned(s)
    }
}

#[stable(feature = "cow_from_pathbuf_ref", since = "1.28.0")]
impl<'a> From<&'a PathBuf> for Cow<'a, Path> {
    /// 从一个指向
    /// [`PathBuf`] 的引用创建一个写时复制指针。
    ///
    /// 这个转换不会克隆，也不会分配。
    #[inline]
    fn from(p: &'a PathBuf) -> Cow<'a, Path> {
        Cow::Borrowed(p.as_path())
    }
}

#[stable(feature = "pathbuf_from_cow_path", since = "1.28.0")]
impl<'a> From<Cow<'a, Path>> for PathBuf {
    /// 把一个写时复制指针转换成一个拥有的路径。
    ///
    /// 从 `Cow::Owned` 转换不会克隆，也不会分配。
    #[inline]
    fn from(p: Cow<'a, Path>) -> Self {
        p.into_owned()
    }
}

#[stable(feature = "shared_from_slice2", since = "1.24.0")]
impl From<PathBuf> for Arc<Path> {
    /// 把一个 [`PathBuf`] 转换成 <code>[Arc]<[Path]></code>，做法是把 [`PathBuf`] 的数据
    /// 移进一个新的 [`Arc`] 缓冲区。
    #[inline]
    fn from(s: PathBuf) -> Arc<Path> {
        let arc: Arc<OsStr> = Arc::from(s.into_os_string());
        unsafe { Arc::from_raw(Arc::into_raw(arc) as *const Path) }
    }
}

#[stable(feature = "shared_from_slice2", since = "1.24.0")]
impl From<&Path> for Arc<Path> {
    /// 把一个 [`Path`] 转换成 [`Arc`]，做法是把 [`Path`] 的数据复制进一个新的 [`Arc`] 缓冲区。
    #[inline]
    fn from(s: &Path) -> Arc<Path> {
        let arc: Arc<OsStr> = Arc::from(s.as_os_str());
        unsafe { Arc::from_raw(Arc::into_raw(arc) as *const Path) }
    }
}

#[stable(feature = "shared_from_mut_slice", since = "1.84.0")]
impl From<&mut Path> for Arc<Path> {
    /// 把一个 [`Path`] 转换成 [`Arc`]，做法是把 [`Path`] 的数据复制进一个新的 [`Arc`] 缓冲区。
    #[inline]
    fn from(s: &mut Path) -> Arc<Path> {
        Arc::from(&*s)
    }
}

#[stable(feature = "shared_from_slice2", since = "1.24.0")]
impl From<PathBuf> for Rc<Path> {
    /// 把一个 [`PathBuf`] 转换成 <code>[Rc]<[Path]></code>，做法是把 [`PathBuf`] 的数据移进
    /// 一个新的 [`Rc`] 缓冲区。
    #[inline]
    fn from(s: PathBuf) -> Rc<Path> {
        let rc: Rc<OsStr> = Rc::from(s.into_os_string());
        unsafe { Rc::from_raw(Rc::into_raw(rc) as *const Path) }
    }
}

#[stable(feature = "shared_from_slice2", since = "1.24.0")]
impl From<&Path> for Rc<Path> {
    /// 把一个 [`Path`] 转换成 [`Rc`]，做法是把 [`Path`] 的数据复制进一个新的 [`Rc`] 缓冲区。
    #[inline]
    fn from(s: &Path) -> Rc<Path> {
        let rc: Rc<OsStr> = Rc::from(s.as_os_str());
        unsafe { Rc::from_raw(Rc::into_raw(rc) as *const Path) }
    }
}

#[stable(feature = "shared_from_mut_slice", since = "1.84.0")]
impl From<&mut Path> for Rc<Path> {
    /// 把一个 [`Path`] 转换成 [`Rc`]，做法是把 [`Path`] 的数据复制进一个新的 [`Rc`] 缓冲区。
    #[inline]
    fn from(s: &mut Path) -> Rc<Path> {
        Rc::from(&*s)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl ToOwned for Path {
    type Owned = PathBuf;
    #[inline]
    fn to_owned(&self) -> PathBuf {
        self.to_path_buf()
    }
    #[inline]
    fn clone_into(&self, target: &mut PathBuf) {
        self.inner.clone_into(&mut target.inner);
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialEq for PathBuf {
    #[inline]
    fn eq(&self, other: &PathBuf) -> bool {
        self.components() == other.components()
    }
}

#[stable(feature = "eq_str_for_path", since = "1.91.0")]
impl cmp::PartialEq<str> for PathBuf {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        self.as_path() == other
    }
}

#[stable(feature = "eq_str_for_path", since = "1.91.0")]
impl cmp::PartialEq<PathBuf> for str {
    #[inline]
    fn eq(&self, other: &PathBuf) -> bool {
        self == other.as_path()
    }
}

#[stable(feature = "eq_str_for_path", since = "1.91.0")]
impl cmp::PartialEq<String> for PathBuf {
    #[inline]
    fn eq(&self, other: &String) -> bool {
        self.as_path() == other.as_str()
    }
}

#[stable(feature = "eq_str_for_path", since = "1.91.0")]
impl cmp::PartialEq<PathBuf> for String {
    #[inline]
    fn eq(&self, other: &PathBuf) -> bool {
        self.as_str() == other.as_path()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Hash for PathBuf {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.as_path().hash(h)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Eq for PathBuf {}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialOrd for PathBuf {
    #[inline]
    fn partial_cmp(&self, other: &PathBuf) -> Option<cmp::Ordering> {
        Some(compare_components(self.components(), other.components()))
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Ord for PathBuf {
    #[inline]
    fn cmp(&self, other: &PathBuf) -> cmp::Ordering {
        compare_components(self.components(), other.components())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<OsStr> for PathBuf {
    #[inline]
    fn as_ref(&self) -> &OsStr {
        &self.inner[..]
    }
}

/// 路径的一个切片（类似于 [`str`]）。
///
/// 这个类型支持许多用来检查路径的操作，包括
/// 把路径拆成各个组件（在 Unix 上用 `/` 分隔，在 Windows 上用
/// `/` 或 `\` 分隔）、提取文件名、判断路径
/// 是不是绝对路径，等等。
///
/// 这是一个*无固定大小*（unsized）的类型，也就是说它必须总是用在
/// 某种指针后面，比如 `&` 或者 [`Box`]。关于这个类型的拥有版本，
/// 请参阅 [`PathBuf`]。
///
/// 关于总体做法的更多细节，可以在
/// [模块文档](self) 中找到。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::path::Path;
/// use std::ffi::OsStr;
///
/// // Note: this example does work on Windows
/// let path = Path::new("./foo/bar.txt");
///
/// let parent = path.parent();
/// assert_eq!(parent, Some(Path::new("./foo")));
///
/// let file_stem = path.file_stem();
/// assert_eq!(file_stem, Some(OsStr::new("bar")));
///
/// let extension = path.extension();
/// assert_eq!(extension, Some(OsStr::new("txt")));
/// ```
#[cfg_attr(not(test), rustc_diagnostic_item = "Path")]
#[stable(feature = "rust1", since = "1.0.0")]
// `Path::new` and `impl CloneToUninit for Path` current implementation relies
// on `Path` being layout-compatible with `OsStr`.
// However, `Path` layout is considered an implementation detail and must not be relied upon.
#[repr(transparent)]
pub struct Path {
    inner: OsStr,
}

/// 如果没有找到前缀，[`Path::strip_prefix`] 会返回这个错误。
///
/// 这个 `struct` 是由 [`Path`] 上的 [`strip_prefix`] 方法创建的。
/// 更多信息请参阅它的文档。
///
/// [`strip_prefix`]: Path::strip_prefix
#[derive(Debug, Clone, PartialEq, Eq)]
#[stable(since = "1.7.0", feature = "strip_prefix")]
pub struct StripPrefixError(());

/// [`Path::normalize_lexically`] 在一个 `..` 父目录引用
/// 会超出路径的范围时返回的错误。
#[unstable(feature = "normalize_lexically", issue = "134694")]
#[derive(Debug, PartialEq)]
#[non_exhaustive]
pub struct NormalizeError;

impl Path {
    // The following (private!) function allows construction of a path from a u8
    // slice, which is only safe when it is known to follow the OsStr encoding.
    pub(crate) unsafe fn from_u8_slice(s: &[u8]) -> &Path {
        unsafe { Path::new(OsStr::from_encoded_bytes_unchecked(s)) }
    }
    // The following (private!) function reveals the byte encoding used for OsStr.
    pub(crate) fn as_u8_slice(&self) -> &[u8] {
        self.inner.as_encoded_bytes()
    }

    /// 把一个字符串切片直接包装成一个 `Path` 切片。
    ///
    /// 这是一个没有任何开销的转换。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// Path::new("foo.txt");
    /// ```
    ///
    /// 你可以用 `String` 创建 `Path`，甚至用其他 `Path` 来创建：
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let string = String::from("foo.txt");
    /// let from_string = Path::new(&string);
    /// let from_path = Path::new(&from_string);
    /// assert_eq!(from_string, from_path);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    pub const fn new<S: [const] AsRef<OsStr> + ?Sized>(s: &S) -> &Path {
        unsafe { &*(s.as_ref() as *const OsStr as *const Path) }
    }

    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    const fn from_inner_mut(inner: &mut OsStr) -> &mut Path {
        // SAFETY: Path is just a wrapper around OsStr,
        // therefore converting &mut OsStr to &mut Path is safe.
        unsafe { &mut *(inner as *mut OsStr as *mut Path) }
    }

    /// 交出底层的 [`OsStr`] 切片。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let os_str = Path::new("foo.txt").as_os_str();
    /// assert_eq!(os_str, std::ffi::OsStr::new("foo.txt"));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub fn as_os_str(&self) -> &OsStr {
        &self.inner
    }

    /// 返回一个指向底层 [`OsStr`] 切片的可变引用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    ///
    /// let mut path = PathBuf::from("Foo.TXT");
    ///
    /// assert_ne!(path, Path::new("foo.txt"));
    ///
    /// path.as_mut_os_str().make_ascii_lowercase();
    /// assert_eq!(path, Path::new("foo.txt"));
    /// ```
    #[stable(feature = "path_as_mut_os_str", since = "1.70.0")]
    #[must_use]
    #[inline]
    pub fn as_mut_os_str(&mut self) -> &mut OsStr {
        &mut self.inner
    }

    /// 如果这个 `Path` 是有效的 Unicode，就交出一个 [`&str`] 切片。
    ///
    /// 这个转换可能需要做一次 UTF-8 有效性检查。
    /// 注意，做这个检查是因为非 UTF-8 字符串在
    /// 某些操作系统上是完全合法的。
    ///
    /// [`&str`]: str
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let path = Path::new("foo.txt");
    /// assert_eq!(path.to_str(), Some("foo.txt"));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub fn to_str(&self) -> Option<&str> {
        self.inner.to_str()
    }

    /// 把一个 `Path` 转换成一个 [`Cow<str>`]。
    ///
    /// 所有非 UTF-8 序列都会被替换成
    /// [`U+FFFD REPLACEMENT CHARACTER`][U+FFFD]。
    ///
    /// [U+FFFD]: char::REPLACEMENT_CHARACTER
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 对一个带有有效 Unicode 的 `Path` 调用 `to_string_lossy`：
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let path = Path::new("foo.txt");
    /// assert_eq!(path.to_string_lossy(), "foo.txt");
    /// ```
    ///
    /// 如果 `path` 包含无效的 Unicode，`to_string_lossy` 调用可能
    /// 会返回 `"fo�.txt"`。
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        self.inner.to_string_lossy()
    }

    /// 把一个 `Path` 转换成一个拥有的 [`PathBuf`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    ///
    /// let path_buf = Path::new("foo.txt").to_path_buf();
    /// assert_eq!(path_buf, PathBuf::from("foo.txt"));
    /// ```
    #[rustc_conversion_suggestion]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[cfg_attr(not(test), rustc_diagnostic_item = "path_to_pathbuf")]
    pub fn to_path_buf(&self) -> PathBuf {
        PathBuf::from(self.inner.to_os_string())
    }

    /// 如果这个 `Path` 是绝对路径，就返回 `true`，也就是说，它独立于
    /// 当前目录。
    ///
    /// * 在 Unix 上，如果路径以根开头，它就是绝对路径，所以
    /// `is_absolute` 和 [`has_root`] 是等价的。
    ///
    /// * 在 Windows 上，如果路径有前缀并且以根开头，它就是绝对路径：
    /// `c:\windows` 是绝对路径，而 `c:temp` 和 `\temp` 不是。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// assert!(!Path::new("foo.txt").is_absolute());
    /// ```
    ///
    /// [`has_root`]: Path::has_root
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[allow(deprecated)]
    pub fn is_absolute(&self) -> bool {
        sys::path::is_absolute(self)
    }

    /// 如果这个 `Path` 是相对路径，就返回 `true`，也就是说，不是绝对路径。
    ///
    /// 更多细节请参阅 [`is_absolute`] 的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// assert!(Path::new("foo.txt").is_relative());
    /// ```
    ///
    /// [`is_absolute`]: Path::is_absolute
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub fn is_relative(&self) -> bool {
        !self.is_absolute()
    }

    #[cfg(not(target_os = "uefi"))]
    pub(crate) fn prefix(&self) -> Option<Prefix<'_>> {
        self.components().prefix
    }

    /// 如果这个 `Path` 有根，就返回 `true`。
    ///
    /// * 在 Unix 上，如果路径以 `/` 开头，它就有根。
    ///
    /// * 在 Windows 上，如果路径满足以下条件，它就有根：
    ///     * 没有前缀，并且以分隔符开头，例如，`\windows`
    ///     * 有前缀，后面跟着分隔符，例如，`c:\windows` 有根，但 `c:windows` 没有
    ///     * 有任何非磁盘前缀，例如，`\\server\share`
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// assert!(Path::new("/etc/passwd").has_root());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub fn has_root(&self) -> bool {
        self.components().has_root()
    }

    /// 返回去掉最后一个组件（如果有的话）之后的 `Path`。
    ///
    /// 这意味着，对于只有一个组件的相对路径，它返回 `Some("")`。
    ///
    /// 如果路径以根或前缀结尾，就返回 [`None`]，或者如果它是
    /// 空字符串。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let path = Path::new("/foo/bar");
    /// let parent = path.parent().unwrap();
    /// assert_eq!(parent, Path::new("/foo"));
    ///
    /// let grand_parent = parent.parent().unwrap();
    /// assert_eq!(grand_parent, Path::new("/"));
    /// assert_eq!(grand_parent.parent(), None);
    ///
    /// let relative_path = Path::new("foo/bar");
    /// let parent = relative_path.parent();
    /// assert_eq!(parent, Some(Path::new("foo")));
    /// let grand_parent = parent.and_then(Path::parent);
    /// assert_eq!(grand_parent, Some(Path::new("")));
    /// let great_grand_parent = grand_parent.and_then(Path::parent);
    /// assert_eq!(great_grand_parent, None);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[doc(alias = "dirname")]
    #[must_use]
    pub fn parent(&self) -> Option<&Path> {
        let mut comps = self.components();
        let comp = comps.next_back();
        comp.and_then(|p| match p {
            Component::Normal(_) | Component::CurDir | Component::ParentDir => {
                Some(comps.as_path())
            }
            _ => None,
        })
    }

    /// 产生一个对 `Path` 及其所有祖先目录进行迭代的迭代器。
    ///
    /// 这个迭代器会给出把 [`parent`] 方法使用零次或多次后返回的 `Path`。
    /// 如果 [`parent`] 方法返回 [`None`]，迭代器也会同样做。
    /// 这个迭代器总是至少给出一个值，也就是 `Some(&self)`。接着它会给出
    /// `&self.parent()`、`&self.parent().and_then(Path::parent)`，依此类推。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let mut ancestors = Path::new("/foo/bar").ancestors();
    /// assert_eq!(ancestors.next(), Some(Path::new("/foo/bar")));
    /// assert_eq!(ancestors.next(), Some(Path::new("/foo")));
    /// assert_eq!(ancestors.next(), Some(Path::new("/")));
    /// assert_eq!(ancestors.next(), None);
    ///
    /// let mut ancestors = Path::new("../foo/bar").ancestors();
    /// assert_eq!(ancestors.next(), Some(Path::new("../foo/bar")));
    /// assert_eq!(ancestors.next(), Some(Path::new("../foo")));
    /// assert_eq!(ancestors.next(), Some(Path::new("..")));
    /// assert_eq!(ancestors.next(), Some(Path::new("")));
    /// assert_eq!(ancestors.next(), None);
    /// ```
    ///
    /// [`parent`]: Path::parent
    #[stable(feature = "path_ancestors", since = "1.28.0")]
    #[inline]
    pub fn ancestors(&self) -> Ancestors<'_> {
        Ancestors { next: Some(self) }
    }

    /// 返回这个 `Path` 的最后一个组件，如果有的话。
    ///
    /// 如果这个路径是一个普通文件，这就是文件名。如果它是一个目录的路径，这
    /// 就是目录名。
    ///
    /// 如果路径以 `..` 结尾，就返回 [`None`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    /// use std::ffi::OsStr;
    ///
    /// assert_eq!(Some(OsStr::new("bin")), Path::new("/usr/bin/").file_name());
    /// assert_eq!(Some(OsStr::new("foo.txt")), Path::new("tmp/foo.txt").file_name());
    /// assert_eq!(Some(OsStr::new("foo.txt")), Path::new("foo.txt/.").file_name());
    /// assert_eq!(Some(OsStr::new("foo.txt")), Path::new("foo.txt/.//").file_name());
    /// assert_eq!(None, Path::new("foo.txt/..").file_name());
    /// assert_eq!(None, Path::new("/").file_name());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[doc(alias = "basename")]
    #[must_use]
    pub fn file_name(&self) -> Option<&OsStr> {
        self.components().next_back().and_then(|p| match p {
            Component::Normal(p) => Some(p),
            _ => None,
        })
    }

    /// 返回一个路径，当它拼接到 `base` 上时，会得到 `self`。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `base` 不是 `self` 的前缀（也就是说，[`starts_with`]
    /// 返回 `false`），就返回 [`Err`]。
    ///
    /// [`starts_with`]: Path::starts_with
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    ///
    /// let path = Path::new("/test/haha/foo.txt");
    ///
    /// assert_eq!(path.strip_prefix("/"), Ok(Path::new("test/haha/foo.txt")));
    /// assert_eq!(path.strip_prefix("/test"), Ok(Path::new("haha/foo.txt")));
    /// assert_eq!(path.strip_prefix("/test/"), Ok(Path::new("haha/foo.txt")));
    /// assert_eq!(path.strip_prefix("/test/haha/foo.txt"), Ok(Path::new("")));
    /// assert_eq!(path.strip_prefix("/test/haha/foo.txt/"), Ok(Path::new("")));
    ///
    /// assert!(path.strip_prefix("test").is_err());
    /// assert!(path.strip_prefix("/te").is_err());
    /// assert!(path.strip_prefix("/haha").is_err());
    ///
    /// let prefix = PathBuf::from("/test/");
    /// assert_eq!(path.strip_prefix(prefix), Ok(Path::new("haha/foo.txt")));
    /// ```
    #[stable(since = "1.7.0", feature = "path_strip_prefix")]
    pub fn strip_prefix<P>(&self, base: P) -> Result<&Path, StripPrefixError>
    where
        P: AsRef<Path>,
    {
        self._strip_prefix(base.as_ref())
    }

    /// 返回去掉了可选前缀之后的路径。
    ///
    /// 如果 `base` 不是 `self` 的前缀（也就是说，[`starts_with`] 返回 `false`），就返回原来的路径（`self`）
    ///
    /// [`starts_with`]: Path::starts_with
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let path = Path::new("/test/haha/foo.txt");
    ///
    /// // Prefix present - remove it
    /// assert_eq!(path.trim_prefix("/"), Path::new("test/haha/foo.txt"));
    /// assert_eq!(path.trim_prefix("/test"), Path::new("haha/foo.txt"));
    /// assert_eq!(path.trim_prefix("/test/"), Path::new("haha/foo.txt"));
    /// assert_eq!(path.trim_prefix("/test/haha/foo.txt"), Path::new(""));
    /// assert_eq!(path.trim_prefix("/test/haha/foo.txt/"), Path::new(""));
    ///
    /// // Prefix absent - return original
    /// assert_eq!(path.trim_prefix("test"), path);
    /// assert_eq!(path.trim_prefix("/te"), path);
    /// assert_eq!(path.trim_prefix("/haha"), path);
    /// ```
    #[must_use = "this returns the remaining path as a new path, without modifying the original"]
    #[stable(feature = "trim_prefix_suffix", since = "1.100.0")]
    pub fn trim_prefix<P>(&self, base: P) -> &Path
    where
        P: AsRef<Path>,
    {
        self._strip_prefix(base.as_ref()).unwrap_or(self)
    }

    fn _strip_prefix(&self, base: &Path) -> Result<&Path, StripPrefixError> {
        iter_after(self.components(), base.components())
            .map(|c| c.as_path())
            .ok_or(StripPrefixError(()))
    }

    /// 判断 `base` 是不是 `self` 的前缀。
    ///
    /// 只把完整的路径组件当作匹配。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let path = Path::new("/etc/passwd");
    ///
    /// assert!(path.starts_with("/etc"));
    /// assert!(path.starts_with("/etc/"));
    /// assert!(path.starts_with("/etc/passwd"));
    /// assert!(path.starts_with("/etc/passwd/")); // extra slash is okay
    /// assert!(path.starts_with("/etc/passwd///")); // multiple extra slashes are okay
    ///
    /// assert!(!path.starts_with("/e"));
    /// assert!(!path.starts_with("/etc/passwd.txt"));
    ///
    /// assert!(!Path::new("/etc/foo.rs").starts_with("/etc/foo"));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub fn starts_with<P: AsRef<Path>>(&self, base: P) -> bool {
        self._starts_with(base.as_ref())
    }

    fn _starts_with(&self, base: &Path) -> bool {
        iter_after(self.components(), base.components()).is_some()
    }

    /// 判断 `child` 是不是 `self` 的后缀。
    ///
    /// 只把完整的路径组件当作匹配。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let path = Path::new("/etc/resolv.conf");
    ///
    /// assert!(path.ends_with("resolv.conf"));
    /// assert!(path.ends_with("etc/resolv.conf"));
    /// assert!(path.ends_with("/etc/resolv.conf"));
    ///
    /// assert!(!path.ends_with("/resolv.conf"));
    /// assert!(!path.ends_with("conf")); // use .extension() instead
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub fn ends_with<P: AsRef<Path>>(&self, child: P) -> bool {
        self._ends_with(child.as_ref())
    }

    fn _ends_with(&self, child: &Path) -> bool {
        iter_after(self.components().rev(), child.components().rev()).is_some()
    }

    /// 检查这个 `Path` 是不是空的。
    ///
    /// 把一个空路径传给大多数操作系统文件系统 API 总是会导致一个错误。
    ///
    /// [压入][PathBuf::push]一个空路径到一个已有的路径上，会追加一个目录分隔符，除非它已经以分隔符结尾，或者那个已有的路径本身就是空的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let path = Path::new("");
    /// assert!(path.is_empty());
    ///
    /// let path = Path::new("foo");
    /// assert!(!path.is_empty());
    ///
    /// let path = Path::new(".");
    /// assert!(!path.is_empty());
    /// ```
    #[stable(feature = "path_is_empty", since = "1.98.0")]
    pub fn is_empty(&self) -> bool {
        self.as_os_str().is_empty()
    }

    /// 提取 [`self.file_name`] 的主干（stem，不含扩展名）部分。
    ///
    /// [`self.file_name`]: Path::file_name
    ///
    /// 主干是：
    ///
    /// * [`None`]，如果没有文件名；
    /// * 整个文件名，如果其中没有嵌入的 `.`；
    /// * 整个文件名，如果文件名以 `.` 开头并且里面没有其他的 `.`；
    /// * 否则，就是文件名中最后一个 `.` 之前的那部分
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// assert_eq!("foo", Path::new("foo.rs").file_stem().unwrap());
    /// assert_eq!("foo.tar", Path::new("foo.tar.gz").file_stem().unwrap());
    /// ```
    ///
    /// # <a id="see-also"></a>另请参阅
    /// 这个方法和 [`Path::file_prefix`] 类似，后者提取的是文件名中
    /// *第一个* `.` 之前的那部分
    ///
    /// [`Path::file_prefix`]: Path::file_prefix
    ///
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub fn file_stem(&self) -> Option<&OsStr> {
        self.file_name().map(rsplit_file_at_dot).and_then(|(before, after)| before.or(after))
    }

    /// 提取 [`self.file_name`] 的前缀。
    ///
    /// 前缀是：
    ///
    /// * [`None`]，如果没有文件名；
    /// * 整个文件名，如果其中没有嵌入的 `.`；
    /// * 文件名中第一个非开头的 `.` 之前的那部分；
    /// * 整个文件名，如果文件名以 `.` 开头并且里面没有其他的 `.`；
    /// * 文件名中第二个 `.` 之前的那部分，如果文件名以 `.` 开头
    ///
    /// [`self.file_name`]: Path::file_name
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// assert_eq!("foo", Path::new("foo.rs").file_prefix().unwrap());
    /// assert_eq!("foo", Path::new("foo.tar.gz").file_prefix().unwrap());
    /// assert_eq!(".config", Path::new(".config").file_prefix().unwrap());
    /// assert_eq!(".config", Path::new(".config.toml").file_prefix().unwrap());
    /// ```
    ///
    /// # <a id="see-also"></a>另请参阅
    /// 这个方法和 [`Path::file_stem`] 类似，后者提取的是文件名中
    /// *最后一个* `.` 之前的那部分
    ///
    /// [`Path::file_stem`]: Path::file_stem
    ///
    #[stable(feature = "path_file_prefix", since = "1.91.0")]
    #[must_use]
    pub fn file_prefix(&self) -> Option<&OsStr> {
        self.file_name().map(split_file_at_dot).map(|(before, _after)| before)
    }

    /// 如果可能，提取 [`self.file_name`] 的扩展名（不包括开头的点）。
    ///
    /// 扩展名是：
    ///
    /// * [`None`]，如果没有文件名；
    /// * [`None`]：文件名中没有夹着 `.`；
    /// * [`None`]：文件名以 `.` 开头，且其中没有别的 `.`；
    /// * 其他情况下，是文件名中最后一个 `.` 之后的那部分
    ///
    /// [`self.file_name`]: Path::file_name
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// assert_eq!("rs", Path::new("foo.rs").extension().unwrap());
    /// assert_eq!("gz", Path::new("foo.tar.gz").extension().unwrap());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub fn extension(&self) -> Option<&OsStr> {
        self.file_name().map(rsplit_file_at_dot).and_then(|(before, after)| before.and(after))
    }

    /// 检查路径的结尾是否是一个[分隔符](MAIN_SEPARATOR)。
    ///
    /// 这样做的目的通常是为了确保路径被当作目录而不是文件来对待，
    /// 尽管它实际上并不能保证这样的路径在底层
    /// 文件系统中就是一个目录。
    ///
    /// 尽管有这样的行为，在 Rust 中，两个路径无论有没有
    /// 结尾分隔符，仍然被视为相同的路径。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(path_trailing_sep)]
    /// use std::path::Path;
    ///
    /// assert!(Path::new("dir/").has_trailing_sep());
    /// assert!(!Path::new("file.rs").has_trailing_sep());
    /// ```
    #[unstable(feature = "path_trailing_sep", issue = "142503")]
    #[must_use]
    #[inline]
    pub fn has_trailing_sep(&self) -> bool {
        let comps = self.components();
        self.as_os_str().as_encoded_bytes().last().copied().is_some_and(|b| comps.is_sep_byte(b))
    }

    /// 确保路径带有一个结尾[分隔符](MAIN_SEPARATOR)，
    /// 必要时会分配一个 [`PathBuf`]。
    ///
    /// 得到的路径调用 [`has_trailing_sep`](Self::has_trailing_sep) 会返回 true。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(path_trailing_sep)]
    /// use std::ffi::OsStr;
    /// use std::path::Path;
    ///
    /// assert_eq!(Path::new("dir//").with_trailing_sep().as_os_str(), OsStr::new("dir//"));
    /// assert_eq!(Path::new("dir/").with_trailing_sep().as_os_str(), OsStr::new("dir/"));
    /// assert!(!Path::new("dir").has_trailing_sep());
    /// assert!(Path::new("dir").with_trailing_sep().has_trailing_sep());
    /// ```
    #[unstable(feature = "path_trailing_sep", issue = "142503")]
    #[must_use]
    #[inline]
    pub fn with_trailing_sep(&self) -> Cow<'_, Path> {
        if self.has_trailing_sep() { Cow::Borrowed(self) } else { Cow::Owned(self.join("")) }
    }

    /// 如果可能，去掉路径结尾的[分隔符](MAIN_SEPARATOR)。
    ///
    /// 对于绝大多数路径，得到的路径调用 [`has_trailing_sep`](Self::has_trailing_sep)
    /// 都会返回 false。
    ///
    /// 有些路径（例如 `/`）无法用这种方式去掉结尾分隔符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(path_trailing_sep)]
    /// use std::ffi::OsStr;
    /// use std::path::Path;
    ///
    /// assert_eq!(Path::new("dir//").trim_trailing_sep().as_os_str(), OsStr::new("dir"));
    /// assert_eq!(Path::new("dir/").trim_trailing_sep().as_os_str(), OsStr::new("dir"));
    /// assert_eq!(Path::new("dir").trim_trailing_sep().as_os_str(), OsStr::new("dir"));
    /// assert_eq!(Path::new("/").trim_trailing_sep().as_os_str(), OsStr::new("/"));
    /// assert_eq!(Path::new("//").trim_trailing_sep().as_os_str(), OsStr::new("//"));
    /// ```
    #[unstable(feature = "path_trailing_sep", issue = "142503")]
    #[must_use]
    #[inline]
    pub fn trim_trailing_sep(&self) -> &Path {
        let comps = self.components();
        if self.has_trailing_sep() && (!self.has_root() || self.parent().is_some()) {
            let mut bytes = self.inner.as_encoded_bytes();
            while let Some((last, init)) = bytes.split_last()
                && comps.is_sep_byte(*last)
            {
                bytes = init;
            }

            // SAFETY: Trimming trailing ASCII bytes will retain the validity of the string.
            Path::new(unsafe { OsStr::from_encoded_bytes_unchecked(bytes) })
        } else {
            self
        }
    }

    /// 创建一个拥有所有权的 [`PathBuf`]，内容是把 `path` 拼接到 `self` 之后的结果。
    ///
    /// 如果 `path` 是绝对路径，它会替换当前路径。
    ///
    /// 在 Windows 上：
    ///
    /// * 如果 `path` 有根目录但没有前缀（例如 `\windows`），那么它
    ///   会替换 `self` 中除前缀（如果有的话）以外的所有内容，并返回结果。
    /// * 如果 `path` 有前缀但没有根目录，则忽略 `self`，直接返回 `path`。
    /// * 如果 `self` 带有逐字前缀（verbatim prefix，表示路径会原样交给系统、不做任何解析）（例如 `\\?\C:\windows`）
    ///   且 `path` 不为空，那么新路径会被规范化（整理成标准写法）：其中所有
    ///   指向 `.` 和 `..` 的引用都会被去掉。
    ///
    /// 关于“拼接路径”到底是什么意思，更多细节见 [`PathBuf::push`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    ///
    /// assert_eq!(Path::new("/etc").join("passwd"), PathBuf::from("/etc/passwd"));
    /// assert_eq!(Path::new("/etc").join("/bin/sh"), PathBuf::from("/bin/sh"));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub fn join<P: AsRef<Path>>(&self, path: P) -> PathBuf {
        self._join(path.as_ref())
    }

    fn _join(&self, path: &Path) -> PathBuf {
        let mut buf = self.to_path_buf();
        buf.push(path);
        buf
    }

    /// 创建一个拥有所有权的 [`PathBuf`]，它和 `self` 相同，只是文件名换成了指定的名称。
    ///
    /// 更多细节见 [`PathBuf::set_file_name`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    ///
    /// let path = Path::new("/tmp/foo.png");
    /// assert_eq!(path.with_file_name("bar"), PathBuf::from("/tmp/bar"));
    /// assert_eq!(path.with_file_name("bar.txt"), PathBuf::from("/tmp/bar.txt"));
    ///
    /// let path = Path::new("/tmp");
    /// assert_eq!(path.with_file_name("var"), PathBuf::from("/var"));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub fn with_file_name<S: AsRef<OsStr>>(&self, file_name: S) -> PathBuf {
        self._with_file_name(file_name.as_ref())
    }

    fn _with_file_name(&self, file_name: &OsStr) -> PathBuf {
        let mut buf = self.to_path_buf();
        buf.set_file_name(file_name);
        buf
    }

    /// 创建一个拥有所有权的 [`PathBuf`]，它和 `self` 相同，只是扩展名换成了指定的值。
    ///
    /// 更多细节见 [`PathBuf::set_extension`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let path = Path::new("foo.rs");
    /// assert_eq!(path.with_extension("txt"), Path::new("foo.txt"));
    /// assert_eq!(path.with_extension(""), Path::new("foo"));
    /// ```
    ///
    /// 处理多个扩展名：
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let path = Path::new("foo.tar.gz");
    /// assert_eq!(path.with_extension("xz"), Path::new("foo.tar.xz"));
    /// assert_eq!(path.with_extension("").with_extension("txt"), Path::new("foo.txt"));
    /// ```
    ///
    /// 在原本没有扩展名的情况下添加扩展名：
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let path = Path::new("foo");
    /// assert_eq!(path.with_extension("rs"), Path::new("foo.rs"));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn with_extension<S: AsRef<OsStr>>(&self, extension: S) -> PathBuf {
        self._with_extension(extension.as_ref())
    }

    fn _with_extension(&self, extension: &OsStr) -> PathBuf {
        let self_len = self.as_os_str().len();
        let self_bytes = self.as_os_str().as_encoded_bytes();

        let (new_capacity, slice_to_copy) = match self.extension() {
            None => {
                // Enough capacity for the extension and the dot
                let capacity = self_len + extension.len() + 1;
                let whole_path = self_bytes;
                (capacity, whole_path)
            }
            Some(previous_extension) => {
                let capacity = self_len + extension.len() - previous_extension.len();
                let path_till_dot = &self_bytes[..self_len - previous_extension.len()];
                (capacity, path_till_dot)
            }
        };

        let mut new_path = PathBuf::with_capacity(new_capacity);
        // SAFETY: The path is empty, so cannot have surrogate halves.
        unsafe { new_path.inner.extend_from_slice_unchecked(slice_to_copy) };
        new_path.set_extension(extension);
        new_path
    }

    /// 创建一个拥有所有权的 [`PathBuf`]，它和 `self` 相同，只是添加了扩展名。
    ///
    /// 更多细节见 [`PathBuf::add_extension`]。这里会忽略
    /// [`PathBuf::add_extension`] 的返回值，也就是说，对于没有
    /// [`Path::file_name`] 的路径，不会添加任何扩展名。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::{Path, PathBuf};
    ///
    /// let path = Path::new("foo.rs");
    /// assert_eq!(path.with_added_extension("txt"), PathBuf::from("foo.rs.txt"));
    ///
    /// let path = Path::new("foo.tar.gz");
    /// assert_eq!(path.with_added_extension(""), PathBuf::from("foo.tar.gz"));
    /// assert_eq!(path.with_added_extension("xz"), PathBuf::from("foo.tar.gz.xz"));
    /// assert_eq!(path.with_added_extension("").with_added_extension("txt"), PathBuf::from("foo.tar.gz.txt"));
    ///
    /// let path = Path::new("/");
    /// assert_eq!(path.with_added_extension("gz"), PathBuf::from("/"));
    /// let path = Path::new("/dir/");
    /// assert_eq!(path.with_added_extension("gz"), PathBuf::from("/dir.gz"));
    /// let path = Path::new("/dir/..");
    /// assert_eq!(path.with_added_extension("gz"), PathBuf::from("/dir/.."));
    /// ```
    #[stable(feature = "path_add_extension", since = "1.91.0")]
    pub fn with_added_extension<S: AsRef<OsStr>>(&self, extension: S) -> PathBuf {
        let mut new_path = self.to_path_buf();
        new_path.add_extension(extension);
        new_path
    }

    /// 生成一个迭代器（逐个取出元素的对象），用来遍历路径的各个 [`Component`]。
    ///
    /// 解析路径时会做少量的规范化（整理成统一的写法）：
    ///
    /// * 重复的分隔符会被忽略，所以 `a/b` 和 `a//b` 的组成部分
    ///   都是 `a` 和 `b`。
    ///
    /// * 出现的 `.` 会被规范化掉，除非它们位于路径
    ///   的开头。例如 `a/./b`、`a/b/`、`a/b/.` 和
    ///   `a/b` 的组成部分都是 `a` 和 `b`，而 `./a/b` 的开头
    ///   会多出一个 [`CurDir`] 组成部分。
    ///
    /// * 结尾的分隔符会被规范化掉，所以 `/a/b` 和 `/a/b/` 是等价的。
    ///
    /// 注意，除此之外不会做任何其他规范化；特别地，`a/c`
    /// 和 `a/b/../c` 是不同的路径，这是考虑到 `b`
    /// 有可能是一个符号链接（symlink，相当于指向别处的快捷方式）（所以它的父目录并不是 `a`）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::{Path, Component};
    /// use std::ffi::OsStr;
    ///
    /// let mut components = Path::new("/tmp/foo.txt").components();
    ///
    /// assert_eq!(components.next(), Some(Component::RootDir));
    /// assert_eq!(components.next(), Some(Component::Normal(OsStr::new("tmp"))));
    /// assert_eq!(components.next(), Some(Component::Normal(OsStr::new("foo.txt"))));
    /// assert_eq!(components.next(), None)
    /// ```
    ///
    /// [`CurDir`]: Component::CurDir
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn components(&self) -> Components<'_> {
        let prefix = parse_prefix(self.as_os_str());
        Components {
            path: self.as_u8_slice(),
            prefix,
            has_physical_root: has_physical_root(self.as_u8_slice(), prefix),
            // use a platform-specific initial state to avoid one turn of
            // the state-machine when the platform doesn't have a Prefix.
            front: const { if HAS_PREFIXES { State::Prefix } else { State::StartDir } },
            back: State::Body,
        }
    }

    /// 生成一个迭代器，把路径的各个组成部分当作 [`OsStr`]
    /// 切片来看待。
    ///
    /// 关于路径是如何被拆分成各个组成部分的具体细节，
    /// 请参阅 [`components`]。
    ///
    /// [`components`]: Path::components
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::{self, Path};
    /// use std::ffi::OsStr;
    ///
    /// let mut it = Path::new("/tmp/foo.txt").iter();
    /// assert_eq!(it.next(), Some(OsStr::new(&path::MAIN_SEPARATOR.to_string())));
    /// assert_eq!(it.next(), Some(OsStr::new("tmp")));
    /// assert_eq!(it.next(), Some(OsStr::new("foo.txt")));
    /// assert_eq!(it.next(), None)
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn iter(&self) -> Iter<'_> {
        Iter { inner: self.components() }
    }

    /// 返回一个实现了 [`Display`] 的对象，用来安全地打印
    /// 可能含有非 Unicode 数据的路径。这可能会进行有损转换
    /// （丢失部分内容），具体取决于平台。如果你希望使用一种
    /// 会对路径进行转义（escape，用特殊写法表示特殊字符）的实现，请改用 [`Debug`]。
    ///
    /// [`Display`]: fmt::Display
    /// [`Debug`]: fmt::Debug
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::path::Path;
    ///
    /// let path = Path::new("/tmp/foo.rs");
    ///
    /// println!("{}", path.display());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "this does not display the path, \
                  it returns an object that can be displayed"]
    #[inline]
    pub fn display(&self) -> Display<'_> {
        Display { inner: self.inner.display() }
    }

    /// 返回和 `&Path` 相同的路径。
    ///
    /// 这个方法直接用在 `&Path` 上是多余的，但
    /// 它有助于把其他类似 `PathBuf` 的类型解引用成 `Path`，
    /// 例如指向 `Box<Path>` 或 `Arc<Path>` 的引用。
    #[inline]
    #[unstable(feature = "str_as_str", issue = "130366")]
    pub const fn as_path(&self) -> &Path {
        self
    }

    /// 查询文件系统，以获取关于一个文件、目录等的信息。
    ///
    /// 这个函数会穿过符号链接去查询
    /// 目标文件的信息。
    ///
    /// 这是 [`fs::metadata`] 的别名。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::path::Path;
    ///
    /// let path = Path::new("/Minas/tirith");
    /// let metadata = path.metadata().expect("the path should point to an existing file or directory");
    /// println!("{:?}", metadata.file_type());
    /// ```
    #[stable(feature = "path_ext", since = "1.5.0")]
    #[inline]
    pub fn metadata(&self) -> io::Result<fs::Metadata> {
        fs::metadata(self)
    }

    /// 在不跟随符号链接的情况下查询一个文件的元数据。
    ///
    /// 这是 [`fs::symlink_metadata`] 的别名。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::path::Path;
    ///
    /// let path = Path::new("/Minas/tirith");
    /// let metadata = path.symlink_metadata().expect("the path should exist");
    /// println!("{:?}", metadata.file_type());
    /// ```
    #[stable(feature = "path_ext", since = "1.5.0")]
    #[inline]
    pub fn symlink_metadata(&self) -> io::Result<fs::Metadata> {
        fs::symlink_metadata(self)
    }

    /// 返回这个路径的规范的绝对形式，所有中间
    /// 组件都被规范化，符号链接也被解析。
    ///
    /// 这是 [`fs::canonicalize`] 的别名。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个方法在以下情况下会返回一个错误，但并不
    /// 限于这些情况：
    ///
    /// * `path` 不存在。
    /// * 路径中某个不是最后的组件不是目录。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::path::{Path, PathBuf};
    ///
    /// let path = Path::new("/foo/test/../test/bar.rs");
    /// assert_eq!(path.canonicalize().unwrap(), PathBuf::from("/foo/test/bar.rs"));
    /// ```
    #[stable(feature = "path_ext", since = "1.5.0")]
    #[inline]
    pub fn canonicalize(&self) -> io::Result<PathBuf> {
        fs::canonicalize(self)
    }

    /// 在不访问文件系统的情况下把这个路径变成绝对路径。
    ///
    /// 这是 [`path::absolute`](absolute) 的别名。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数在以下情况下可能会返回一个错误：
    ///
    /// * 如果路径在语法上是无效的；特别是，如果它是空的。
    /// * 如果获取[当前目录][crate::env::current_dir]失败。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(path_absolute_method)]
    /// use std::path::Path;
    ///
    /// let path = Path::new("foo/./bar");
    /// let absolute = path.absolute()?;
    /// assert!(absolute.is_absolute());
    /// # Ok::<(), std::io::Error>(())
    /// ```
    #[unstable(feature = "path_absolute_method", issue = "153328")]
    #[inline]
    pub fn absolute(&self) -> io::Result<PathBuf> {
        absolute(self)
    }

    /// 规范化一个路径，包括 `..`，而不遍历文件系统。
    ///
    /// 如果规范化之后会留下开头的 `..` 组件，就返回一个错误。
    ///
    /// <div class="warning">
    ///
    /// 这个函数总是把 `..` 解析成“字面上的”父目录。
    /// 也就是说，"a/b/../c" 总是会被解析为 `a/c`，这可能改变路径的含义。
    /// 特别是，`a/c` 和 `a/b/../c` 在许多系统上是不同的，因为 `b` 可能是一个符号链接，所以它的父目录不是 `a`。
    ///
    /// </div>
    ///
    /// 在 Windows 上，这会把所有的 `/` 转换成 `\`，除非给定的是一个[原样](Prefix::is_verbatim())路径。
    ///
    /// [`path::absolute`](absolute) 是一个保留 `..` 的替代方案。
    /// 或者可以使用 [`Path::canonicalize`]，它通过查询文件系统来解析所有的 `..`。
    #[unstable(feature = "normalize_lexically", issue = "134694")]
    pub fn normalize_lexically(&self) -> Result<PathBuf, NormalizeError> {
        let mut lexical = PathBuf::new();
        let mut iter = self.components().peekable();

        // Find the root, if any, and add it to the lexical path.
        // Here we treat the Windows path "C:\" as a single "root" even though
        // `components` splits it into two: (Prefix, RootDir).
        let root = match iter.peek() {
            Some(Component::ParentDir) => return Err(NormalizeError),
            Some(p @ Component::RootDir) | Some(p @ Component::CurDir) => {
                lexical.push(p);
                iter.next();
                lexical.as_os_str().len()
            }
            Some(Component::Prefix(prefix)) => {
                lexical.push(prefix.as_os_str());
                iter.next();
                if let Some(p @ Component::RootDir) = iter.peek() {
                    lexical.push(p);
                    iter.next();
                }
                lexical.as_os_str().len()
            }
            None => return Ok(PathBuf::new()),
            Some(Component::Normal(_)) => 0,
        };

        for component in iter {
            match component {
                Component::RootDir => unreachable!(),
                Component::Prefix(_) => return Err(NormalizeError),
                Component::CurDir => continue,
                Component::ParentDir => {
                    // It's an error if ParentDir causes us to go above the "root".
                    if lexical.as_os_str().len() == root {
                        return Err(NormalizeError);
                    } else {
                        lexical.pop();
                    }
                }
                Component::Normal(path) => lexical.push(path),
            }
        }
        Ok(lexical)
    }

    /// 读取一个符号链接，返回这个链接所指向的文件。
    ///
    /// 这是 [`fs::read_link`] 的别名。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::path::Path;
    ///
    /// let path = Path::new("/laputa/sky_castle.rs");
    /// let path_link = path.read_link().expect("the path should be an existing symbolic link");
    /// ```
    #[stable(feature = "path_ext", since = "1.5.0")]
    #[inline]
    pub fn read_link(&self) -> io::Result<PathBuf> {
        fs::read_link(self)
    }

    /// 返回一个对目录内各个条目进行迭代的迭代器。
    ///
    /// 这个迭代器会给出 <code>[io::Result]<[fs::DirEntry]></code> 的实例。在迭代器最初被构造之后，
    /// 还可能遇到新的错误。
    ///
    /// 这是 [`fs::read_dir`] 的别名。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::path::Path;
    ///
    /// let path = Path::new("/laputa");
    /// for entry in path.read_dir().expect("the path should point to an existing directory") {
    ///     if let Ok(entry) = entry {
    ///         println!("{:?}", entry.path());
    ///     }
    /// }
    /// ```
    #[stable(feature = "path_ext", since = "1.5.0")]
    #[inline]
    pub fn read_dir(&self) -> io::Result<fs::ReadDir> {
        fs::read_dir(self)
    }

    /// 如果这个路径指向一个存在的实体，就返回 `true`。
    ///
    /// 警告：这个方法容易出错，请考虑改用 [`try_exists()`]！
    /// 它还有引入“检查时间到使用时间”（[TOCTOU]）bug 的风险。
    ///
    /// 这个函数会穿过符号链接去查询
    /// 目标文件的信息。
    ///
    /// 如果你无法访问这个文件的元数据，例如因为
    /// 权限错误或者符号链接坏了，这会返回 `false`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::path::Path;
    /// assert!(!Path::new("does_not_exist.txt").exists());
    /// ```
    ///
    /// # <a id="see-also"></a>另请参阅
    ///
    /// 这是一个把错误都当成 false 的便捷函数。如果你想
    /// 检查错误，请调用 [`Path::try_exists`]。
    ///
    /// [`try_exists()`]: Self::try_exists
    /// [TOCTOU]: fs#time-of-check-to-time-of-use-toctou
    #[stable(feature = "path_ext", since = "1.5.0")]
    #[must_use]
    #[inline]
    pub fn exists(&self) -> bool {
        fs::metadata(self).is_ok()
    }

    /// 如果这个路径指向一个存在的实体，就返回 `Ok(true)`。
    ///
    /// 这个函数会穿过符号链接去查询
    /// 目标文件的信息。如果符号链接坏了，这会返回 `Ok(false)`。
    ///
    /// [`Path::exists()`] 只检查一个路径是否既被找到又可读。相
    /// 比之下，`try_exists` 会分别返回 `Ok(true)` 或 `Ok(false)`，如果一个路径
    /// 被*证实*是存在或不存在的话。如果它的存在性既不能被确认也不能
    /// 被否认，它就会传播一个 `Err(_)`。例如，当
    /// 某个父目录的列出权限被拒绝时，就可能是这种情况。
    ///
    /// 注意，虽然这避免了 `exists()` 方法的一些坑，它仍然不能
    /// 防止“检查时间到使用时间”（[TOCTOU]）bug。你应该只在
    /// 这些 bug 不成问题的场合使用它。
    ///
    /// 这是 [`std::fs::exists`](crate::fs::exists) 的别名。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::path::Path;
    /// assert!(!Path::new("does_not_exist.txt").try_exists().expect("the path's existence should be verifiable"));
    /// assert!(Path::new("/root/secret_file.txt").try_exists().is_err());
    /// ```
    ///
    /// [TOCTOU]: fs#time-of-check-to-time-of-use-toctou
    /// [`exists()`]: Self::exists
    #[stable(feature = "path_try_exists", since = "1.63.0")]
    #[inline]
    pub fn try_exists(&self) -> io::Result<bool> {
        fs::exists(self)
    }

    /// 如果这个路径在磁盘上存在，并且指向一个普通文件，就返回 `true`。
    ///
    /// 这个函数会穿过符号链接去查询
    /// 目标文件的信息。
    ///
    /// 如果你无法访问这个文件的元数据，例如因为
    /// 权限错误或者符号链接坏了，这会返回 `false`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::path::Path;
    /// assert_eq!(Path::new("./is_a_directory/").is_file(), false);
    /// assert_eq!(Path::new("a_file.txt").is_file(), true);
    /// ```
    ///
    /// # <a id="see-also"></a>另请参阅
    ///
    /// 这是一个把错误都当成 false 的便捷函数。如果你想
    /// 检查错误，请调用 [`fs::metadata`] 并处理它的 [`Result`]。然后再调用
    /// [`fs::Metadata::is_file`]，如果结果是 [`Ok`] 的话。
    ///
    /// 当目的只是从源读取（或向源写入）时，最
    /// 可靠的测试这个源能否被读取（或写入）的方式是打开
    /// 它。例如，在类 Unix 系统上，只使用 `is_file` 可能会破坏像 `diff <( prog_a )` 这样的
    /// 工作流程。请参阅 [`fs::File::open`] 或
    /// [`fs::OpenOptions::open`]，了解更多信息。
    #[stable(feature = "path_ext", since = "1.5.0")]
    #[must_use]
    pub fn is_file(&self) -> bool {
        fs::metadata(self).map(|m| m.is_file()).unwrap_or(false)
    }

    /// 如果这个路径在磁盘上存在，并且指向一个目录，就返回 `true`。
    ///
    /// 这个函数会穿过符号链接去查询
    /// 目标文件的信息。
    ///
    /// 如果你无法访问这个文件的元数据，例如因为
    /// 权限错误或者符号链接坏了，这会返回 `false`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::path::Path;
    /// assert_eq!(Path::new("./is_a_directory/").is_dir(), true);
    /// assert_eq!(Path::new("a_file.txt").is_dir(), false);
    /// ```
    ///
    /// # <a id="see-also"></a>另请参阅
    ///
    /// 这是一个把错误都当成 false 的便捷函数。如果你想
    /// 检查错误，请调用 [`fs::metadata`] 并处理它的 [`Result`]。然后再调用
    /// [`fs::Metadata::is_dir`]，如果结果是 [`Ok`] 的话。
    #[stable(feature = "path_ext", since = "1.5.0")]
    #[must_use]
    pub fn is_dir(&self) -> bool {
        fs::metadata(self).map(|m| m.is_dir()).unwrap_or(false)
    }

    /// 如果这个路径在磁盘上存在，并且指向一个符号链接，就返回 `true`。
    ///
    /// 这个函数不会穿过符号链接。
    /// 如果是一个坏掉的符号链接，这也会返回 true。
    ///
    /// 如果你无法访问包含这个文件的目录，例如因为
    /// 权限错误，这会返回 false。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust,no_run
    /// # #[cfg(unix)] {
    /// use std::path::Path;
    /// use std::os::unix::fs::symlink;
    ///
    /// let link_path = Path::new("link");
    /// symlink("/origin_does_not_exist/", link_path).unwrap();
    /// assert_eq!(link_path.is_symlink(), true);
    /// assert_eq!(link_path.exists(), false);
    /// # }
    /// ```
    ///
    /// # <a id="see-also"></a>另请参阅
    ///
    /// 这是一个把错误都当成 false 的便捷函数。如果你想
    /// 检查错误，请调用 [`fs::symlink_metadata`] 并处理它的 [`Result`]。然后再调用
    /// [`fs::Metadata::is_symlink`]，如果结果是 [`Ok`] 的话。
    #[must_use]
    #[stable(feature = "is_symlink", since = "1.58.0")]
    pub fn is_symlink(&self) -> bool {
        fs::symlink_metadata(self).map(|m| m.is_symlink()).unwrap_or(false)
    }

    /// 把一个 [`Box<Path>`](Box) 转换成 [`PathBuf`]，不复制，也不
    /// 分配。
    #[stable(feature = "into_boxed_path", since = "1.20.0")]
    #[must_use = "`self` will be dropped if the result is not used"]
    pub fn into_path_buf(self: Box<Self>) -> PathBuf {
        let rw = Box::into_raw(self) as *mut OsStr;
        let inner = unsafe { Box::from_raw(rw) };
        PathBuf { inner: OsString::from(inner) }
    }
}

#[unstable(feature = "clone_to_uninit", issue = "126799")]
unsafe impl CloneToUninit for Path {
    #[inline]
    #[cfg_attr(debug_assertions, track_caller)]
    unsafe fn clone_to_uninit(&self, dst: *mut u8) {
        // SAFETY: Path is just a transparent wrapper around OsStr
        unsafe { self.inner.clone_to_uninit(dst) }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl AsRef<OsStr> for Path {
    #[inline]
    fn as_ref(&self) -> &OsStr {
        &self.inner
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for Path {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, formatter)
    }
}

/// 一个辅助结构，用来配合 [`format!`] 和 `{}` 安全地打印路径。
///
/// 一个 [`Path`] 可能包含非 Unicode 数据。这个 `struct` 实现了
/// [`Display`] trait，以一种能缓解这个问题的方式。它是由
/// [`Path`] 上的 [`display`](Path::display) 方法创建的。根据平台的不同，这可能做有损
/// 转换。如果你想要一个对路径进行转义的实现，
/// 请改用 [`Debug`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::path::Path;
///
/// let path = Path::new("/tmp/foo.rs");
///
/// println!("{}", path.display());
/// ```
///
/// [`Display`]: fmt::Display
/// [`format!`]: crate::format
#[stable(feature = "rust1", since = "1.0.0")]
pub struct Display<'a> {
    inner: os_str::Display<'a>,
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for Display<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for Display<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.inner, f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialEq for Path {
    #[inline]
    fn eq(&self, other: &Path) -> bool {
        self.components() == other.components()
    }
}

#[stable(feature = "eq_str_for_path", since = "1.91.0")]
impl cmp::PartialEq<str> for Path {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        let other: &OsStr = other.as_ref();
        self == other
    }
}

#[stable(feature = "eq_str_for_path", since = "1.91.0")]
impl cmp::PartialEq<Path> for str {
    #[inline]
    fn eq(&self, other: &Path) -> bool {
        other == self
    }
}

#[stable(feature = "eq_str_for_path", since = "1.91.0")]
impl cmp::PartialEq<String> for Path {
    #[inline]
    fn eq(&self, other: &String) -> bool {
        self == other.as_str()
    }
}

#[stable(feature = "eq_str_for_path", since = "1.91.0")]
impl cmp::PartialEq<Path> for String {
    #[inline]
    fn eq(&self, other: &Path) -> bool {
        self.as_str() == other
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Hash for Path {
    fn hash<H: Hasher>(&self, h: &mut H) {
        let bytes = self.as_u8_slice();
        let (prefix_len, verbatim) = match parse_prefix(&self.inner) {
            Some(prefix) => {
                prefix.hash(h);
                (prefix.len(), prefix.is_verbatim())
            }
            None => (0, false),
        };
        let bytes = &bytes[prefix_len..];

        let mut component_start = 0;

        for i in 0..bytes.len() {
            let is_sep = if verbatim { is_verbatim_sep(bytes[i]) } else { is_sep_byte(bytes[i]) };
            if is_sep {
                if i > component_start {
                    let to_hash = &bytes[component_start..i];
                    // for each path segment, include the length of the segment in the hash
                    // this avoids cases where the path "foo/bar" is equivalent to "foobar"
                    h.write_length_prefix(to_hash.len());
                    h.write(to_hash);
                }

                // skip over separator and optionally a following CurDir item
                // since components() would normalize these away.
                component_start = i + 1;

                let tail = &bytes[component_start..];

                if !verbatim {
                    component_start += match tail {
                        [b'.'] => 1,
                        [b'.', sep, ..] if is_sep_byte(*sep) => 1,
                        _ => 0,
                    };
                }
            }
        }

        if component_start < bytes.len() {
            let to_hash = &bytes[component_start..];
            h.write_length_prefix(to_hash.len());
            h.write(to_hash);
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Eq for Path {}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialOrd for Path {
    #[inline]
    fn partial_cmp(&self, other: &Path) -> Option<cmp::Ordering> {
        Some(compare_components(self.components(), other.components()))
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Ord for Path {
    #[inline]
    fn cmp(&self, other: &Path) -> cmp::Ordering {
        compare_components(self.components(), other.components())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl AsRef<Path> for Path {
    #[inline]
    fn as_ref(&self) -> &Path {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl AsRef<Path> for OsStr {
    #[inline]
    fn as_ref(&self) -> &Path {
        Path::new(self)
    }
}

#[stable(feature = "cow_os_str_as_ref_path", since = "1.8.0")]
impl AsRef<Path> for Cow<'_, OsStr> {
    #[inline]
    fn as_ref(&self) -> &Path {
        Path::new(self)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<Path> for OsString {
    #[inline]
    fn as_ref(&self) -> &Path {
        Path::new(self)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<Path> for str {
    #[inline]
    fn as_ref(&self) -> &Path {
        Path::new(self)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<Path> for String {
    #[inline]
    fn as_ref(&self) -> &Path {
        Path::new(self)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<Path> for PathBuf {
    #[inline]
    fn as_ref(&self) -> &Path {
        self
    }
}

#[stable(feature = "path_into_iter", since = "1.6.0")]
impl<'a> IntoIterator for &'a PathBuf {
    type Item = &'a OsStr;
    type IntoIter = Iter<'a>;
    #[inline]
    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

#[stable(feature = "path_into_iter", since = "1.6.0")]
impl<'a> IntoIterator for &'a Path {
    type Item = &'a OsStr;
    type IntoIter = Iter<'a>;
    #[inline]
    fn into_iter(self) -> Iter<'a> {
        self.iter()
    }
}

macro_rules! impl_cmp {
    ($lhs:ty, $rhs: ty) => {
        #[stable(feature = "partialeq_path", since = "1.6.0")]
        impl PartialEq<$rhs> for $lhs {
            #[inline]
            fn eq(&self, other: &$rhs) -> bool {
                <Path as PartialEq>::eq(self, other)
            }
        }

        #[stable(feature = "partialeq_path", since = "1.6.0")]
        impl PartialEq<$lhs> for $rhs {
            #[inline]
            fn eq(&self, other: &$lhs) -> bool {
                <Path as PartialEq>::eq(self, other)
            }
        }

        #[stable(feature = "cmp_path", since = "1.8.0")]
        impl PartialOrd<$rhs> for $lhs {
            #[inline]
            fn partial_cmp(&self, other: &$rhs) -> Option<cmp::Ordering> {
                <Path as PartialOrd>::partial_cmp(self, other)
            }
        }

        #[stable(feature = "cmp_path", since = "1.8.0")]
        impl PartialOrd<$lhs> for $rhs {
            #[inline]
            fn partial_cmp(&self, other: &$lhs) -> Option<cmp::Ordering> {
                <Path as PartialOrd>::partial_cmp(self, other)
            }
        }
    };
}

impl_cmp!(PathBuf, Path);
impl_cmp!(PathBuf, &Path);
impl_cmp!(Cow<'_, Path>, Path);
impl_cmp!(Cow<'_, Path>, &Path);
impl_cmp!(Cow<'_, Path>, PathBuf);

macro_rules! impl_cmp_os_str {
    ($lhs:ty, $rhs: ty) => {
        #[stable(feature = "cmp_path", since = "1.8.0")]
        impl PartialEq<$rhs> for $lhs {
            #[inline]
            fn eq(&self, other: &$rhs) -> bool {
                <Path as PartialEq>::eq(self, other.as_ref())
            }
        }

        #[stable(feature = "cmp_path", since = "1.8.0")]
        impl PartialEq<$lhs> for $rhs {
            #[inline]
            fn eq(&self, other: &$lhs) -> bool {
                <Path as PartialEq>::eq(self.as_ref(), other)
            }
        }

        #[stable(feature = "cmp_path", since = "1.8.0")]
        impl PartialOrd<$rhs> for $lhs {
            #[inline]
            fn partial_cmp(&self, other: &$rhs) -> Option<cmp::Ordering> {
                <Path as PartialOrd>::partial_cmp(self, other.as_ref())
            }
        }

        #[stable(feature = "cmp_path", since = "1.8.0")]
        impl PartialOrd<$lhs> for $rhs {
            #[inline]
            fn partial_cmp(&self, other: &$lhs) -> Option<cmp::Ordering> {
                <Path as PartialOrd>::partial_cmp(self.as_ref(), other)
            }
        }
    };
}

impl_cmp_os_str!(PathBuf, OsStr);
impl_cmp_os_str!(PathBuf, &OsStr);
impl_cmp_os_str!(PathBuf, Cow<'_, OsStr>);
impl_cmp_os_str!(PathBuf, OsString);
impl_cmp_os_str!(Path, OsStr);
impl_cmp_os_str!(Path, &OsStr);
impl_cmp_os_str!(Path, Cow<'_, OsStr>);
impl_cmp_os_str!(Path, OsString);
impl_cmp_os_str!(&Path, OsStr);
impl_cmp_os_str!(&Path, Cow<'_, OsStr>);
impl_cmp_os_str!(&Path, OsString);
impl_cmp_os_str!(Cow<'_, Path>, OsStr);
impl_cmp_os_str!(Cow<'_, Path>, &OsStr);
impl_cmp_os_str!(Cow<'_, Path>, OsString);

#[stable(since = "1.7.0", feature = "strip_prefix")]
impl fmt::Display for StripPrefixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        "prefix not found".fmt(f)
    }
}

#[stable(since = "1.7.0", feature = "strip_prefix")]
impl Error for StripPrefixError {}

#[unstable(feature = "normalize_lexically", issue = "134694")]
impl fmt::Display for NormalizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("parent reference `..` points outside of base directory")
    }
}
#[unstable(feature = "normalize_lexically", issue = "134694")]
impl Error for NormalizeError {}

/// 在不访问文件系统的情况下把这个路径变成绝对路径。
///
/// 如果这个路径是相对路径，就把当前目录用作基准目录。
/// 所有中间组件都会按照平台特有的
/// 规则来解析，但和 [`canonicalize`][crate::fs::canonicalize] 不同，这
/// 不会解析符号链接，即使路径不存在也可能成功。
///
/// 如果 `path` 是空的，或者获取
/// [当前目录][crate::env::current_dir] 失败，就会
/// 返回一个错误。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 在 POSIX 平台上，路径是按照 [POSIX 语义][posix-semantics] 解析的，
/// 只是它不会去解析符号链接。这意味着它会保留 `..`
/// 组件和结尾的分隔符。
///
/// 在 Windows 上，对于原样（verbatim）路径，这会直接返回给定的路径。对于其他
/// 路径，这目前相当于调用
/// [`GetFullPathNameW`][windows-path]。
///
/// 在 Cygwin 上，这目前相当于调用 [`cygwin_conv_path`][cygwin-path]，
/// 模式为 `CCP_WIN_A_TO_POSIX`，然后像其他 POSIX 平台那样处理。
/// 如果给定的是一个 Windows 路径，它会被转换成一个绝对的 POSIX 路径，而不
/// 保留 `..`。
///
/// 注意，这一点[将来可能会变][changes]。
///
/// # <a id="errors"></a>错误
///
/// 这个函数在以下情况下可能会返回一个错误：
///
/// * 如果 `path` 在语法上是无效的；特别是，如果它是空的。
/// * 如果获取[当前目录][crate::env::current_dir] 失败。
///
/// # <a id="examples"></a>示例
///
/// ## <a id="posix-paths"></a>POSIX 路径
///
/// ```
/// # #[cfg(unix)]
/// fn main() -> std::io::Result<()> {
///     use std::path::{self, Path};
///
///     // Relative to absolute
///     let absolute = path::absolute("foo/./bar")?;
///     assert!(absolute.ends_with("foo/bar"));
///
///     // Absolute to absolute
///     let absolute = path::absolute("/foo//test/.././bar.rs")?;
///     assert_eq!(absolute, Path::new("/foo/test/../bar.rs"));
///     Ok(())
/// }
/// # #[cfg(not(unix))]
/// # fn main() {}
/// ```
///
/// ## <a id="windows-paths"></a>Windows 路径
///
/// ```
/// # #[cfg(windows)]
/// fn main() -> std::io::Result<()> {
///     use std::path::{self, Path};
///
///     // Relative to absolute
///     let absolute = path::absolute("foo/./bar")?;
///     assert!(absolute.ends_with(r"foo\bar"));
///
///     // Absolute to absolute
///     let absolute = path::absolute(r"C:\foo//test\..\./bar.rs")?;
///
///     assert_eq!(absolute, Path::new(r"C:\foo\bar.rs"));
///     Ok(())
/// }
/// # #[cfg(not(windows))]
/// # fn main() {}
/// ```
///
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
/// [posix-semantics]: https://pubs.opengroup.org/onlinepubs/9799919799/basedefs/V1_chap04.html#tag_04_16
/// [windows-path]: https://docs.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getfullpathnamew
/// [cygwin-path]: https://cygwin.com/cygwin-api/func-cygwin-conv-path.html
#[stable(feature = "absolute_path", since = "1.79.0")]
pub fn absolute<P: AsRef<Path>>(path: P) -> io::Result<PathBuf> {
    let path = path.as_ref();
    if path.as_os_str().is_empty() {
        Err(io::const_error!(io::ErrorKind::InvalidInput, "cannot make an empty path absolute"))
    } else {
        sys::path::absolute(path)
    }
}
