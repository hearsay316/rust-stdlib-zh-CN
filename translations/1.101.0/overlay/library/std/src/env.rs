//! 对进程环境的查看和操作。
//!
//! 这个模块包含一些函数，用来查看方方面面的东西，比如
//! 环境变量、进程参数、当前目录，以及其他
//! 一些重要的目录。
//!
//! 这个模块里有几个函数和结构体，它们都有
//! 一个以 `os` 结尾的对应版本。以 `os` 结尾的会返回一个 [`OsString`]，
//! 其余的会返回一个 [`String`]。

#![stable(feature = "env", since = "1.0.0")]

use crate::error::Error;
use crate::ffi::{OsStr, OsString};
use crate::num::NonZero;
use crate::ops::Try;
use crate::path::{Path, PathBuf};
use crate::sys::{env as env_imp, paths as paths_imp};
use crate::{array, fmt, io, sys};

/// 以 [`PathBuf`] 的形式返回当前工作目录。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数[目前][currently]对应于 Unix 上的 `getcwd` 函数，
/// 以及 Windows 上的 `GetCurrentDirectoryW` 函数。
///
/// [currently]: crate::io#platform-specific-behavior
///
/// # <a id="errors"></a>错误
///
/// 如果当前工作目录的值是无效的，就返回一个 [`Err`]。
/// 可能的情况有：
///
/// * 当前目录不存在。
/// * 没有足够的权限访问当前目录。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::env;
///
/// fn main() -> std::io::Result<()> {
///     let path = env::current_dir()?;
///     println!("The current directory is {}", path.display());
///     Ok(())
/// }
/// ```
#[doc(alias = "pwd")]
#[doc(alias = "getcwd")]
#[doc(alias = "GetCurrentDirectory")]
#[stable(feature = "env", since = "1.0.0")]
pub fn current_dir() -> io::Result<PathBuf> {
    paths_imp::getcwd()
}

/// 把当前工作目录切换到指定的路径。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数[目前][currently]对应于 Unix 上的 `chdir` 函数，
/// 以及 Windows 上的 `SetCurrentDirectoryW` 函数。
///
/// 如果操作失败，就返回一个 [`Err`]。
///
/// [currently]: crate::io#platform-specific-behavior
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::env;
/// use std::path::Path;
///
/// let root = Path::new("/");
/// assert!(env::set_current_dir(&root).is_ok());
/// println!("Successfully changed working directory to {}!", root.display());
/// ```
#[doc(alias = "cd", alias = "chdir", alias = "SetCurrentDirectory", alias = "SetCurrentDirectoryW")]
#[stable(feature = "env", since = "1.0.0")]
pub fn set_current_dir<P: AsRef<Path>>(path: P) -> io::Result<()> {
    paths_imp::chdir(path.as_ref())
}

/// 一个遍历这个进程环境变量快照的迭代器。
///
/// 这个结构由 [`env::vars()`] 创建。更多信息请参阅它的文档。
///
/// [`env::vars()`]: vars
#[stable(feature = "env", since = "1.0.0")]
pub struct Vars {
    inner: VarsOs,
}

/// 一个遍历这个进程环境变量快照的迭代器。
///
/// 这个结构由 [`env::vars_os()`] 创建。更多信息请参阅它的文档。
///
/// [`env::vars_os()`]: vars_os
#[stable(feature = "env", since = "1.0.0")]
pub struct VarsOs {
    inner: env_imp::Env,
}

#[stable(feature = "env_vars_unimpl_send_sync", since = "1.98.0")]
impl !Send for VarsOs {}

#[stable(feature = "env_vars_unimpl_send_sync", since = "1.98.0")]
impl !Sync for VarsOs {}

/// 返回一个迭代器，为下面的东西产出（变量，值）形式的字符串对：
/// 当前进程的所有环境变量。
///
/// 返回的迭代器包含这次调用时
/// 进程环境变量的一个快照。之后对环境变量的
/// 修改不会反映在返回的迭代器里。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 在遍历时，如果环境里有任何键或值
/// 不是有效的 Unicode，返回的迭代器就会触发 panic。如果不希望这样，请考虑使用
/// [`env::vars_os()`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// // Print all environment variables.
/// for (key, value) in std::env::vars() {
///     println!("{key}: {value}");
/// }
/// ```
///
/// [`env::vars_os()`]: vars_os
#[must_use]
#[stable(feature = "env", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "env_vars")]
pub fn vars() -> Vars {
    Vars { inner: vars_os() }
}

/// 返回一个迭代器，为下面的东西产出（变量，值）形式的操作系统字符串对：
/// 当前进程的所有环境变量。
///
/// 返回的迭代器包含这次调用时
/// 进程环境变量的一个快照。之后对环境变量的
/// 修改不会反映在返回的迭代器里。
///
/// 注意，返回的迭代器不会检查环境变量
/// 是否是有效的 Unicode。如果你想遇到无效的 UTF-8 时 panic，
/// 请改用 [`vars`] 函数。
///
/// # <a id="examples"></a>示例
///
/// ```
/// // Print all environment variables.
/// for (key, value) in std::env::vars_os() {
///     println!("{key:?}: {value:?}");
/// }
/// ```
#[must_use]
#[stable(feature = "env", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "env_vars_os")]
pub fn vars_os() -> VarsOs {
    VarsOs { inner: env_imp::env() }
}

#[stable(feature = "env", since = "1.0.0")]
impl Iterator for Vars {
    type Item = (String, String);
    fn next(&mut self) -> Option<(String, String)> {
        self.inner.next().map(|(a, b)| (a.into_string().unwrap(), b.into_string().unwrap()))
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for Vars {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { inner: VarsOs { inner } } = self;
        f.debug_struct("Vars").field("inner", inner).finish()
    }
}

#[stable(feature = "env", since = "1.0.0")]
impl Iterator for VarsOs {
    type Item = (OsString, OsString);
    fn next(&mut self) -> Option<(OsString, OsString)> {
        self.inner.next()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for VarsOs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { inner } = self;
        f.debug_struct("VarsOs").field("inner", inner).finish()
    }
}

/// 从当前进程获取环境变量 `key`。
///
/// # <a id="errors"></a>错误
///
/// 在下面的情况下返回 [`VarError::NotPresent`]：
/// - 这个变量没有被设置。
/// - 这个变量的名字含有等号或 NUL 字符（`'='` 或 `'\0'`）。
///
/// 如果这个变量的值不是有效的 Unicode，就返回 [`VarError::NotUnicode`]。
/// 如果不希望这样，请考虑使用 [`var_os`]。
///
/// 请改用 [`env!`] 或 [`option_env!`]，如果你想
/// 在编译时检查环境变量。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::env;
///
/// let key = "HOME";
/// match env::var(key) {
///     Ok(val) => println!("{key}: {val:?}"),
///     Err(e) => println!("couldn't interpret {key}: {e}"),
/// }
/// ```
#[stable(feature = "env", since = "1.0.0")]
pub fn var<K: AsRef<OsStr>>(key: K) -> Result<String, VarError> {
    fn inner(key: &OsStr) -> Result<String, VarError> {
        env_imp::getenv(key)
            .ok_or(VarError::NotPresent)?
            .into_string()
            .map_err(VarError::NotUnicode)
    }
    inner(key.as_ref())
}

/// 从当前进程获取环境变量 `key`，如果这个变量没有被设置
/// 或者发生了其他错误，就返回 [`None`]。
///
/// 它可能返回 `None`，如果环境变量的名字含有
/// 等号字符（`=`）或 NUL 字符。
///
/// 注意，这个函数不会检查环境变量
/// 是否是有效的 Unicode。如果你想遇到无效的 UTF-8 时得到一个错误，
/// 请改用 [`var`] 函数。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::env;
///
/// let key = "HOME";
/// match env::var_os(key) {
///     Some(val) => println!("{key}: {val:?}"),
///     None => println!("{key} is not defined in the environment.")
/// }
/// ```
///
/// 如果期望的是一个带分隔符的变量（比如 `PATH`），可以用 [`split_paths`]
/// 把各个项分开。
#[must_use]
#[stable(feature = "env", since = "1.0.0")]
pub fn var_os<K: AsRef<OsStr>>(key: K) -> Option<OsString> {
    env_imp::getenv(key.as_ref())
}

/// 和环境变量打交道时可能出现的错误的类型。
/// 可能由 [`env::var()`] 返回。
///
/// [`env::var()`]: var
#[derive(Debug, PartialEq, Eq, Clone)]
#[stable(feature = "env", since = "1.0.0")]
pub enum VarError {
    /// 指定的环境变量在当前
    /// 进程的环境里不存在。
    #[stable(feature = "env", since = "1.0.0")]
    NotPresent,

    /// 找到了指定的环境变量，但它不包含
    /// 有效的 Unicode 数据。找到的数据会作为这个
    /// 变体的负载数据返回。
    #[stable(feature = "env", since = "1.0.0")]
    NotUnicode(#[stable(feature = "env", since = "1.0.0")] OsString),
}

#[stable(feature = "env", since = "1.0.0")]
impl fmt::Display for VarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            VarError::NotPresent => write!(f, "environment variable not found"),
            VarError::NotUnicode(ref s) => {
                write!(f, "environment variable was not valid unicode: {:?}", s)
            }
        }
    }
}

#[stable(feature = "env", since = "1.0.0")]
impl Error for VarError {}

/// 把环境变量 `key` 设置为值 `value`，这是为当前正在运行的
/// 进程设置的。
///
/// # <a id="safety"></a>安全要求
///
/// 在单线程程序中调用这个函数是健全的。
///
/// 在 Windows 上，无论是单线程
/// 还是多线程程序，调用这个函数也总是健全的。
///
/// 在其他操作系统的多线程程序中，唯一健全的选择是
/// 完全不使用 `set_var` 或 `remove_var`。
///
/// 确切的要求是：你
/// 必须确保没有其他线程在同时写入或
/// *读取*（！）环境，用的不是
/// 这个模块里的那些函数或全局变量。问题在于，这些操作系统
/// 不提供线程安全的读取环境的方式，而大多数 C
/// 库（包括 libc 本身）都不说明哪些函数会读取
/// 环境。即使是 Rust 标准库里的函数也可能
/// 不经过这个模块就读取环境，例如为了做 DNS
/// 查询，见 [`std::net::ToSocketAddrs`]。对于
/// 一个库将来的版本中哪些函数可能读取环境，没有做出稳定的
/// 保证。这一切使得你实际上不可能保证
/// 没有其他线程会读取环境，所以唯一健全的选择是
/// 在多线程程序中完全不使用 `set_var` 或 `remove_var`。
///
/// 关于 Unix 上这种不安全性的讨论可以在下面找到：
///
///  - [Austin Group 的 Bugzilla（针对 POSIX）](https://austingroupbugs.net/view.php?id=188)
///  - [GNU C 库的 Bugzilla](https://sourceware.org/bugzilla/show_bug.cgi?id=15607#c2)
///
/// 要把一个环境变量传给子进程，你可以改用 [`Command::env`]。
///
/// [`std::net::ToSocketAddrs`]: crate::net::ToSocketAddrs
/// [`Command::env`]: crate::process::Command::env
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果 `key` 是空的、含有 ASCII 等号 `'='`
/// 或 NUL 字符 `'\0'`，或者 `value` 含有 NUL 字符，这个函数就可能触发 panic。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::env;
///
/// let key = "KEY";
/// unsafe {
///     env::set_var(key, "VALUE");
/// }
/// assert_eq!(env::var(key), Ok("VALUE".to_string()));
/// ```
#[rustc_deprecated_safe_2024(
    audit_that = "the environment access only happens in single-threaded code"
)]
#[stable(feature = "env", since = "1.0.0")]
pub unsafe fn set_var<K: AsRef<OsStr>, V: AsRef<OsStr>>(key: K, value: V) {
    let (key, value) = (key.as_ref(), value.as_ref());
    unsafe { env_imp::setenv(key, value) }.unwrap_or_else(|e| {
        panic!("failed to set environment variable `{key:?}` to `{value:?}`: {e}")
    })
}

/// 从当前正在运行的进程的环境中移除一个环境变量。
///
/// # <a id="safety"></a>安全要求
///
/// 在单线程程序中调用这个函数是健全的。
///
/// 在 Windows 上，无论是单线程
/// 还是多线程程序，调用这个函数也总是健全的。
///
/// 在其他操作系统的多线程程序中，唯一健全的选择是
/// 完全不使用 `set_var` 或 `remove_var`。
///
/// 确切的要求是：你
/// 必须确保没有其他线程在同时写入或
/// *读取*（！）环境，用的不是
/// 这个模块里的那些函数或全局变量。问题在于，这些操作系统
/// 不提供线程安全的读取环境的方式，而大多数 C
/// 库（包括 libc 本身）都不说明哪些函数会读取
/// 环境。即使是 Rust 标准库里的函数也可能
/// 不经过这个模块就读取环境，例如为了做 DNS
/// 查询，见 [`std::net::ToSocketAddrs`]。对于
/// 一个库将来的版本中哪些函数可能读取环境，没有做出稳定的
/// 保证。这一切使得你实际上不可能保证
/// 没有其他线程会读取环境，所以唯一健全的选择是
/// 在多线程程序中完全不使用 `set_var` 或 `remove_var`。
///
/// 关于 Unix 上这种不安全性的讨论可以在下面找到：
///
///  - [Austin Group 的 Bugzilla](https://austingroupbugs.net/view.php?id=188)
///  - [GNU C 库的 Bugzilla](https://sourceware.org/bugzilla/show_bug.cgi?id=15607#c2)
///
/// 要防止子进程继承某个环境变量，你可以
/// 改用 [`Command::env_remove`] 或 [`Command::env_clear`]。
///
/// [`std::net::ToSocketAddrs`]: crate::net::ToSocketAddrs
/// [`Command::env_remove`]: crate::process::Command::env_remove
/// [`Command::env_clear`]: crate::process::Command::env_clear
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果 `key` 是空的、含有 ASCII 等号
/// `'='` 或 NUL 字符 `'\0'`，或者值含有 NUL
/// 字符，这个函数就可能触发 panic。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::env;
///
/// let key = "KEY";
/// unsafe {
///     env::set_var(key, "VALUE");
/// }
/// assert_eq!(env::var(key), Ok("VALUE".to_string()));
///
/// unsafe {
///     env::remove_var(key);
/// }
/// assert!(env::var(key).is_err());
/// ```
#[rustc_deprecated_safe_2024(
    audit_that = "the environment access only happens in single-threaded code"
)]
#[stable(feature = "env", since = "1.0.0")]
pub unsafe fn remove_var<K: AsRef<OsStr>>(key: K) {
    let key = key.as_ref();
    unsafe { env_imp::unsetenv(key) }
        .unwrap_or_else(|e| panic!("failed to remove environment variable `{key:?}`: {e}"))
}

/// 一个迭代器，它按照平台特有的约定把一个环境变量拆分成多个
/// 路径。
///
/// 迭代器的元素类型是 [`PathBuf`]。
///
/// 这个结构由 [`env::split_paths()`] 创建。更多信息
/// 请参阅它的文档。
///
/// [`env::split_paths()`]: split_paths
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[stable(feature = "env", since = "1.0.0")]
pub struct SplitPaths<'a> {
    inner: paths_imp::SplitPaths<'a>,
}

/// 按照平台对 `PATH` 环境变量的约定
/// 解析输入。
///
/// 返回一个遍历 `unparsed` 中包含的各个路径的迭代器。迭代器的
/// 元素类型是 [`PathBuf`]。
///
/// 在大多数 Unix 平台上，分隔符是 `:`，在 Windows 上则是 `;`。它
/// 在 Windows 上还会去掉引号。
///
/// 可以用 [`join_paths`] 把各个项重新合并起来。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 在没有带分隔符的 `PATH` 变量的系统上
/// （比如 UEFI），这会触发 panic。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::env;
///
/// let key = "PATH";
/// match env::var_os(key) {
///     Some(paths) => {
///         for path in env::split_paths(&paths) {
///             println!("'{}'", path.display());
///         }
///     }
///     None => println!("{key} is not defined in the environment.")
/// }
/// ```
#[stable(feature = "env", since = "1.0.0")]
pub fn split_paths<T: AsRef<OsStr> + ?Sized>(unparsed: &T) -> SplitPaths<'_> {
    SplitPaths { inner: paths_imp::split_paths(unparsed.as_ref()) }
}

#[stable(feature = "env", since = "1.0.0")]
impl<'a> Iterator for SplitPaths<'a> {
    type Item = PathBuf;
    fn next(&mut self) -> Option<PathBuf> {
        self.inner.next()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for SplitPaths<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SplitPaths").finish_non_exhaustive()
    }
}

/// 一个迭代器，它按照平台特有的约定把一个环境变量拆分成多个
/// 路径。
///
/// 迭代器的元素类型是 <code>&[Path]</code>。
///
/// 这个结构由 [`env::split_paths_ref()`] 创建。更多信息
/// 请参阅它的文档。
///
/// [`env::split_paths_ref()`]: split_paths_ref
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[unstable(feature = "env_split_paths_ref", issue = "none")]
pub struct SplitPathsRef<'a> {
    inner: paths_imp::SplitPathsRef<'a>,
}

/// 按照平台对 `PATH` 环境变量的约定
/// 解析输入。
///
/// 和 [`split_paths`] 不同，这个函数不进行分配，而是产出
/// 从 `unparsed` 借来的 [`Path`]。它会返回 `None`，如果所在的平台可能
/// 需要分配内存才能处理 `PATH` 拆分约定的话。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 在 Unix 平台上返回 `Some`，在所有其他平台上返回 `None`。
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
#[unstable(feature = "env_split_paths_ref", issue = "none")]
pub fn split_paths_ref<T: AsRef<OsStr> + ?Sized>(unparsed: &T) -> Option<SplitPathsRef<'_>> {
    Some(SplitPathsRef { inner: paths_imp::split_paths_ref(unparsed.as_ref())? })
}

#[unstable(feature = "env_split_paths_ref", issue = "none")]
impl<'a> Iterator for SplitPathsRef<'a> {
    type Item = &'a Path;
    fn next(&mut self) -> Option<&'a Path> {
        self.inner.next()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

#[unstable(feature = "env_split_paths_ref", issue = "none")]
impl fmt::Debug for SplitPathsRef<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SplitPathsRef").finish_non_exhaustive()
    }
}

/// 对 `PATH` 变量进行操作时可能出现的错误的类型。可能由
/// [`env::join_paths()`] 返回。
///
/// [`env::join_paths()`]: join_paths
#[derive(Debug)]
#[stable(feature = "env", since = "1.0.0")]
pub struct JoinPathsError {
    inner: paths_imp::JoinPathsError,
}

/// 把一组 [`Path`] 适当地连接起来，以便用在 `PATH`
/// 环境变量里。
///
/// # <a id="errors"></a>错误
///
/// 在下面的情况下返回一个 [`Err`]（其中包含一条错误消息）：输入的
/// 某个 [`Path`] 含有不能用来构造 `PATH`
/// 变量的无效字符（在 Windows 上是双引号，在 Unix 上是冒号，在
/// UEFI 上是分号），或者系统没有类似 `PATH` 的变量（比如 WASI）。
///
/// # <a id="examples"></a>示例
///
/// 在类 Unix 平台上连接路径：
///
/// ```
/// use std::env;
/// use std::ffi::OsString;
/// use std::path::Path;
///
/// fn main() -> Result<(), env::JoinPathsError> {
/// # if cfg!(unix) {
///     let paths = [Path::new("/bin"), Path::new("/usr/bin")];
///     let path_os_string = env::join_paths(paths.iter())?;
///     assert_eq!(path_os_string, OsString::from("/bin:/usr/bin"));
/// # }
///     Ok(())
/// }
/// ```
///
/// 在类 Unix 平台上连接一个含有冒号的路径会
/// 导致一个错误：
///
/// ```
/// # if cfg!(unix) {
/// use std::env;
/// use std::path::Path;
///
/// let paths = [Path::new("/bin"), Path::new("/usr/bi:n")];
/// assert!(env::join_paths(paths.iter()).is_err());
/// # }
/// ```
///
/// 把 `env::join_paths()` 和 [`env::split_paths()`] 一起用来向
/// `PATH` 环境变量追加一项：
///
/// ```
/// use std::env;
/// use std::path::PathBuf;
///
/// fn main() -> Result<(), env::JoinPathsError> {
///     if let Some(path) = env::var_os("PATH") {
///         let mut paths = env::split_paths(&path).collect::<Vec<_>>();
///         paths.push(PathBuf::from("/home/xyz/bin"));
///         let new_path = env::join_paths(paths)?;
///         unsafe { env::set_var("PATH", &new_path); }
///     }
///
///     Ok(())
/// }
/// ```
///
/// [`env::split_paths()`]: split_paths
#[stable(feature = "env", since = "1.0.0")]
pub fn join_paths<I, T>(paths: I) -> Result<OsString, JoinPathsError>
where
    I: IntoIterator<Item = T>,
    T: AsRef<OsStr>,
{
    paths_imp::join_paths(paths.into_iter()).map_err(|e| JoinPathsError { inner: e })
}

#[stable(feature = "env", since = "1.0.0")]
impl fmt::Display for JoinPathsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.fmt(f)
    }
}

#[stable(feature = "env", since = "1.0.0")]
impl Error for JoinPathsError {
    #[allow(deprecated)]
    fn description(&self) -> &str {
        self.inner.description()
    }
}

/// 如果知道当前用户的主目录，就返回它的路径。
///
/// 如果获取这个目录失败，或者这个平台没有用户主目录，它可能返回 `None`。
///
/// 对于存储用户数据和配置，通常更好的做法是使用更具体的目录。
/// 例如，Unix 上的 [XDG 基础目录][XDG Base Directories]，或者 Windows 上的 `LOCALAPPDATA` 和 `APPDATA` 环境变量。
///
/// [XDG Base Directories]: https://specifications.freedesktop.org/basedir-spec/latest/
///
/// # Unix
///
/// - 如果 'HOME' 环境变量已经设置
///   （并且不是空字符串），就返回它的值。
/// - 否则，它会尝试调用 `getpwuid_r` 函数来确定主目录，
///   用的是当前用户的 UID。从
///   `getpwuid_r` 函数返回的空主目录字段会被视为一个有效的值。
/// - 如果当前用户在 /etc/passwd 文件里没有条目，就返回 `None`。
///
/// # Windows
///
/// - 如果 'USERPROFILE' 环境变量已经设置，并且不是空字符串，就返回它的值。
/// - 否则，会用 [`GetUserProfileDirectory`][msdn] 来返回路径。这一点将来可能会变。
///
/// [msdn]: https://docs.microsoft.com/en-us/windows/win32/api/userenv/nf-userenv-getuserprofiledirectorya
///
/// 在 UWP（通用 Windows 平台）目标上，这个函数没有实现，总是返回 `None`。
///
/// 在 Rust 1.85.0 之前，这个函数在 Windows 上
/// 返回的是 'HOME' 环境变量的值，在 Cygwin 或 Mingw 环境中，它可能返回像 `/home/you`
/// 这样的非标准路径，而不是 `C:\Users\you`。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::env;
///
/// match env::home_dir() {
///     Some(path) => println!("Your home directory, probably: {}", path.display()),
///     None => println!("Impossible to get your home dir!"),
/// }
/// ```
#[must_use]
#[stable(feature = "env", since = "1.0.0")]
#[doc(alias = "home")]
pub fn home_dir() -> Option<PathBuf> {
    paths_imp::home_dir()
}

/// 返回一个临时目录的路径。
///
/// 这个临时目录可能在多个用户之间共享，或者在具有不同
/// 权限的进程之间共享；因此，在临时目录里创建任何文件或目录
/// 都必须使用一种安全的方法来创建名字唯一的
/// 文件。用一个固定或可预测的名字创建文件或目录
/// 可能导致“不安全的临时文件”这类安全漏洞。请考虑
/// 使用一个能安全创建临时文件或目录的 crate。
///
/// 注意，返回的值可能是一个符号链接，而不是一个目录。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 在 Unix 上，如果 `TMPDIR` 环境变量已经设置，就返回它的值，
/// 否则，返回的值取决于操作系统：
/// - 在 Android 上，没有全局的临时文件夹（它通常是
///   按应用分配的）；如果程序运行在应用的命名空间里，并且系统版本是 Android 13（或更高），
///   它会返回应用的缓存目录，否则
///   返回 `/data/local/tmp`。
/// - 在基于 Darwin 的操作系统（macOS、iOS 等）上，它返回
///   `confstr(_CS_DARWIN_USER_TEMP_DIR, ...)` 提供的目录，这是 [Apple 的
///   安全指南][appledoc]所推荐的。
/// - 在所有其他基于 Unix 的操作系统上，它返回 `/tmp`。
///
/// 在 Windows 上，这个行为和 [`GetTempPath2`][GetTempPath2] /
/// [`GetTempPath`][GetTempPath] 的等价，这个函数内部使用的就是它们。
/// 具体来说，对于非 SYSTEM 的进程，这个函数会检查
/// 下面这些环境变量，并返回找到的第一个路径：
///
/// 1. `TMP` 环境变量指定的路径。
/// 2. `TEMP` 环境变量指定的路径。
/// 3. `USERPROFILE` 环境变量指定的路径。
/// 4. Windows 目录。
///
/// 当从一个以 SYSTEM 身份运行的进程中调用时，
/// [`GetTempPath2`][GetTempPath2] 会返回 `C:\Windows\SystemTemp`，
/// 而不管环境变量如何。
///
/// 注意，这一点[将来可能会变][changes]。
///
/// [changes]: io#platform-specific-behavior
/// [GetTempPath2]: https://docs.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-gettemppath2a
/// [GetTempPath]: https://docs.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-gettemppatha
/// [appledoc]: https://developer.apple.com/library/archive/documentation/Security/Conceptual/SecureCodingGuide/Articles/RaceConditions.html#//apple_ref/doc/uid/TP40002585-SW10
///
/// ```
/// use std::env;
///
/// fn main() {
///     let dir = env::temp_dir();
///     println!("Temporary directory: {}", dir.display());
/// }
/// ```
#[must_use]
#[doc(alias = "GetTempPath", alias = "GetTempPath2")]
#[stable(feature = "env", since = "1.0.0")]
pub fn temp_dir() -> PathBuf {
    paths_imp::temp_dir()
}

/// 返回当前正在运行的可执行文件的完整文件系统路径。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 如果这个可执行文件是通过一个符号链接被调用的，有些平台会
/// 返回这个符号链接的路径，另一些平台会返回
/// 这个符号链接所指向的目标的路径。
///
/// 如果这个可执行文件在运行期间被重命名了，各平台可能返回
/// 它被加载时的路径，而不是新的路径。
///
/// 在 Linux 上，如果这个可执行文件在运行期间被删除了，这个函数
/// 可能返回追加了字符串 `" (deleted)"` 的路径。
///
/// 注意，这些平台特有的行为[将来可能会变][changes]。
///
/// # <a id="errors"></a>错误
///
/// 获取当前可执行文件的路径是一个平台特有的操作，
/// 它可能因为很多原因而失败。一些错误可能包括（但不限于）
/// 文件系统操作失败或者一般的系统调用失败。
///
/// # <a id="security"></a>安全性
///
/// 这个函数的输出必须小心对待，以避免安全
/// 漏洞，在以高于用户的权限运行的进程中尤其如此，
/// 比如 setuid 或 setgid 程序。
///
/// 例如，在一些 Unix 平台上，这个结果是
/// 通过在 `$PATH` 中搜索一个和 `argv[0]` 匹配的可执行文件来算出的，但
/// 环境和参数都可以被调用这个程序的用户
/// 任意设置。
///
/// 在 Linux 上，如果没有设置 `fs.secure_hardlinks`，一个能
/// 为这个可执行文件创建硬链接的攻击者也许能让这个函数
/// 返回一个由攻击者控制的路径，之后他们再把它替换成
/// 另一个程序。
///
/// 这些示例性的攻击并不全面。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::env;
///
/// match env::current_exe() {
///     Ok(exe_path) => println!("Path of this executable is: {}",
///                              exe_path.display()),
///     Err(e) => println!("failed to get current exe path: {e}"),
/// };
/// ```
///
/// [changes]: crate::io#platform-specific-behavior
#[stable(feature = "env", since = "1.0.0")]
pub fn current_exe() -> io::Result<PathBuf> {
    paths_imp::current_exe()
}

/// 一个遍历进程各个参数的迭代器，为每个参数产出一个 [`String`]
/// 值。
///
/// 这个结构由 [`env::args()`] 创建。更多信息
/// 请参阅它的文档。
///
/// 第一个元素按照惯例是可执行文件的路径，但它可以被
/// 设置成任意文本，甚至可能根本不存在。这意味着出于安全目的，
/// 不应该依赖这个性质。
///
/// [`env::args()`]: args
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[stable(feature = "env", since = "1.0.0")]
pub struct Args {
    inner: ArgsOs,
}

/// 一个遍历进程各个参数的迭代器，为每个参数产出一个 [`OsString`]
/// 值。
///
/// 这个结构由 [`env::args_os()`] 创建。更多信息
/// 请参阅它的文档。
///
/// 第一个元素按照惯例是可执行文件的路径，但它可以被
/// 设置成任意文本，甚至可能根本不存在。这意味着出于安全目的，
/// 不应该依赖这个性质。
///
/// [`env::args_os()`]: args_os
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[stable(feature = "env", since = "1.0.0")]
pub struct ArgsOs {
    inner: sys::args::Args,
}

/// 返回这个程序启动时所带的参数（通常是通过
/// 命令行传入的）。
///
/// 第一个元素按照惯例是可执行文件的路径，但它可以被
/// 设置成任意文本，甚至可能根本不存在。这意味着出于安全目的
/// 不应该依赖这个性质。
///
/// 在 Unix 系统上，shell 通常会展开带有通配符模式的
/// 未加引号的参数（比如 `*` 和 `?`）。在 Windows 上不会这样做，这样的参数
/// 会原样传入。
///
/// 在使用 glibc 的 Linux 系统上，参数是通过把一个函数放进 `.init_array` 里来获取的。
/// glibc 会把 `argc`、`argv` 和 `envp` 传给 `.init_array` 里的函数，这是一种非标准的
/// 扩展。这让 `std::env::args` 即使在 `cdylib` 或 `staticlib` 里也能工作，
/// 就像在 macOS 和 Windows 上一样。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果传给进程的任何参数不是有效的 Unicode，返回的迭代器在迭代时
/// 就会触发 panic。如果不希望这样，
/// 请改用 [`args_os`] 函数。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::env;
///
/// // Prints each argument on a separate line
/// for argument in env::args() {
///     println!("{argument}");
/// }
/// ```
#[stable(feature = "env", since = "1.0.0")]
pub fn args() -> Args {
    Args { inner: args_os() }
}

/// 返回这个程序启动时所带的参数（通常是通过
/// 命令行传入的）。
///
/// 第一个元素按照惯例是可执行文件的路径，但它可以被
/// 设置成任意文本，甚至可能根本不存在。这意味着出于安全目的
/// 不应该依赖这个性质。
///
/// 在 Unix 系统上，shell 通常会展开带有通配符模式的
/// 未加引号的参数（比如 `*` 和 `?`）。在 Windows 上不会这样做，这样的参数
/// 会原样传入。
///
/// 在使用 glibc 的 Linux 系统上，参数是通过把一个函数放进 `.init_array` 里来获取的。
/// glibc 会把 `argc`、`argv` 和 `envp` 传给 `.init_array` 里的函数，这是一种非标准的
/// 扩展。这让 `std::env::args_os` 即使在 `cdylib` 或 `staticlib` 里也能工作，
/// 就像在 macOS 和 Windows 上一样。
///
/// 注意，返回的迭代器不会检查传给进程的参数
/// 是否是有效的 Unicode。如果你想遇到无效的 UTF-8 时 panic，
/// 请改用 [`args`] 函数。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::env;
///
/// // Prints each argument on a separate line
/// for argument in env::args_os() {
///     println!("{argument:?}");
/// }
/// ```
#[stable(feature = "env", since = "1.0.0")]
pub fn args_os() -> ArgsOs {
    ArgsOs { inner: sys::args::args() }
}

#[stable(feature = "env_unimpl_send_sync", since = "1.26.0")]
impl !Send for Args {}

#[stable(feature = "env_unimpl_send_sync", since = "1.26.0")]
impl !Sync for Args {}

#[stable(feature = "env", since = "1.0.0")]
impl Iterator for Args {
    type Item = String;

    fn next(&mut self) -> Option<String> {
        self.inner.next().map(|s| s.into_string().unwrap())
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }

    // Methods which skip args cannot simply delegate to the inner iterator,
    // because `env::args` states that we will "panic during iteration if any
    // argument to the process is not valid Unicode".
    //
    // This offers two possible interpretations:
    // - a skipped argument is never encountered "during iteration"
    // - even a skipped argument is encountered "during iteration"
    //
    // As a panic can be observed, we err towards validating even skipped
    // arguments for now, though this is not explicitly promised by the API.
}

#[stable(feature = "env", since = "1.0.0")]
impl ExactSizeIterator for Args {
    #[inline]
    fn len(&self) -> usize {
        self.inner.len()
    }

    #[inline]
    fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

#[stable(feature = "env_iterators", since = "1.12.0")]
impl DoubleEndedIterator for Args {
    fn next_back(&mut self) -> Option<String> {
        self.inner.next_back().map(|s| s.into_string().unwrap())
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for Args {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { inner: ArgsOs { inner } } = self;
        f.debug_struct("Args").field("inner", inner).finish()
    }
}

#[stable(feature = "env_unimpl_send_sync", since = "1.26.0")]
impl !Send for ArgsOs {}

#[stable(feature = "env_unimpl_send_sync", since = "1.26.0")]
impl !Sync for ArgsOs {}

#[stable(feature = "env", since = "1.0.0")]
impl Iterator for ArgsOs {
    type Item = OsString;

    #[inline]
    fn next(&mut self) -> Option<OsString> {
        self.inner.next()
    }

    #[inline]
    fn next_chunk<const N: usize>(
        &mut self,
    ) -> Result<[OsString; N], array::IntoIter<OsString, N>> {
        self.inner.next_chunk()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }

    #[inline]
    fn count(self) -> usize {
        self.inner.len()
    }

    #[inline]
    fn last(self) -> Option<OsString> {
        self.inner.last()
    }

    #[inline]
    fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
        self.inner.advance_by(n)
    }

    #[inline]
    fn try_fold<B, F, R>(&mut self, init: B, f: F) -> R
    where
        F: FnMut(B, Self::Item) -> R,
        R: Try<Output = B>,
    {
        self.inner.try_fold(init, f)
    }

    #[inline]
    fn fold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.inner.fold(init, f)
    }
}

#[stable(feature = "env", since = "1.0.0")]
impl ExactSizeIterator for ArgsOs {
    #[inline]
    fn len(&self) -> usize {
        self.inner.len()
    }

    #[inline]
    fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

#[stable(feature = "env_iterators", since = "1.12.0")]
impl DoubleEndedIterator for ArgsOs {
    #[inline]
    fn next_back(&mut self) -> Option<OsString> {
        self.inner.next_back()
    }

    #[inline]
    fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
        self.inner.advance_back_by(n)
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for ArgsOs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { inner } = self;
        f.debug_struct("ArgsOs").field("inner", inner).finish()
    }
}

/// 和当前目标平台相关的常量
#[stable(feature = "env", since = "1.0.0")]
pub mod consts {
    use crate::sys::env_consts::os;

    /// 一个描述当前所用 CPU 架构的字符串。
    /// 一个可能的示例值是：`"x86"`、`"arm"` 或 `"riscv64"`。
    ///
    /// <details><summary>所有可能取值的完整列表</summary>
    ///
    /// * `"x86"`
    /// * `"x86_64"`
    /// * `"arm"`
    /// * `"aarch64"`
    /// * `"m68k"`
    /// * `"mips"`
    /// * `"mips32r6"`
    /// * `"mips64"`
    /// * `"mips64r6"`
    /// * `"csky"`
    /// * `"powerpc"`
    /// * `"powerpc64"`
    /// * `"riscv32"`
    /// * `"riscv64"`
    /// * `"s390x"`
    /// * `"sparc"`
    /// * `"sparc64"`
    /// * `"hexagon"`
    /// * `"loongarch32"`
    /// * `"loongarch64"`
    ///
    /// </details>
    #[stable(feature = "env", since = "1.0.0")]
    pub const ARCH: &str = env!("STD_ENV_ARCH");

    /// 一个描述操作系统家族的字符串。
    /// 一个可能的示例值是：`"unix"` 或 `"windows"`。
    ///
    /// 如果家族未知，这个值可能是空字符串。
    ///
    /// <details><summary>所有可能取值的完整列表</summary>
    ///
    /// * `"unix"`
    /// * `"windows"`
    /// * `"itron"`
    /// * `"wasm"`
    /// * `""`
    ///
    /// </details>
    #[stable(feature = "env", since = "1.0.0")]
    pub const FAMILY: &str = os::FAMILY;

    /// 一个描述正在使用的具体操作系统的字符串。
    /// 一个可能的示例值是：`"linux"` 或 `"freebsd"`。
    ///
    /// <details><summary>所有可能取值的完整列表</summary>
    ///
    // tidy-alphabetical-start
    /// * `"aix"`
    /// * `"android"`
    /// * `"apple"`
    /// * `"dragonfly"`
    /// * `"emscripten"`
    /// * `"espidf"`
    /// * `"fortanix"`
    /// * `"freebsd"`
    /// * `"fuchsia"`
    /// * `"haiku"`
    /// * `"hermit"`
    /// * `"horizon"`
    /// * `"hurd"`
    /// * `"illumos"`
    /// * `"ios"`
    /// * `"l4re"`
    /// * `"linux"`
    /// * `"macos"`
    /// * `"netbsd"`
    /// * `"nto"`
    /// * `"openbsd"`
    /// * `"qnx"`
    /// * `"redox"`
    /// * `"solaris"`
    /// * `"solid_asp3"`
    /// * `"tvos"`
    /// * `"uefi"`
    /// * `"vexos"`
    /// * `"visionos"`
    /// * `"vita"`
    /// * `"vxworks"`
    /// * `"wasi"`
    /// * `"watchos"`
    /// * `"web"`
    /// * `"windows"`
    /// * `"xous"`
    // tidy-alphabetical-end
    ///
    /// </details>
    #[stable(feature = "env", since = "1.0.0")]
    pub const OS: &str = os::OS;

    /// 指定这个平台上共享库所用的文件名前缀（如果有的话）。
    /// 它要么是 `"lib"`，要么是空字符串（`""`）。
    #[stable(feature = "env", since = "1.0.0")]
    pub const DLL_PREFIX: &str = os::DLL_PREFIX;

    /// 指定这个平台上共享库所用的文件名后缀（如果有的话）。
    /// 一个可能的示例值是：`".so"`、`".elf"` 或 `".dll"`。
    ///
    /// 可能的取值和 [`DLL_EXTENSION`] 的相同，只是包含了开头的句点。
    #[stable(feature = "env", since = "1.0.0")]
    pub const DLL_SUFFIX: &str = os::DLL_SUFFIX;

    /// 指定这个平台上共享库所用的文件扩展名（如果有的话），也就是点号后面的部分。
    /// 一个可能的示例值是：`"so"`、`"elf"` 或 `"dll"`。
    ///
    /// <details><summary>所有可能取值的完整列表</summary>
    ///
    /// * `"so"`
    /// * `"dylib"`
    /// * `"dll"`
    /// * `"sgxs"`
    /// * `"a"`
    /// * `"elf"`
    /// * `"wasm"`
    /// * `""`（一个空字符串）
    ///
    /// </details>
    #[stable(feature = "env", since = "1.0.0")]
    pub const DLL_EXTENSION: &str = os::DLL_EXTENSION;

    /// 指定这个平台上可执行文件所用的文件名后缀（如果有的话）。
    /// 一个可能的示例值是：`".exe"` 或 `".efi"`。
    ///
    /// 可能的取值和 [`EXE_EXTENSION`] 的相同，只是包含了开头的句点。
    #[stable(feature = "env", since = "1.0.0")]
    pub const EXE_SUFFIX: &str = os::EXE_SUFFIX;

    /// 指定这个平台上可执行文件所用的文件扩展名（如果有的话）。
    /// 一个可能的示例值是：`"exe"`，或者空字符串（`""`）。
    ///
    /// <details><summary>所有可能取值的完整列表</summary>
    ///
    /// * `"bin"`
    /// * `"exe"`
    /// * `"efi"`
    /// * `"js"`
    /// * `"sgxs"`
    /// * `"elf"`
    /// * `"wasm"`
    /// * `""`（一个空字符串）
    ///
    /// </details>
    #[stable(feature = "env", since = "1.0.0")]
    pub const EXE_EXTENSION: &str = os::EXE_EXTENSION;
}
