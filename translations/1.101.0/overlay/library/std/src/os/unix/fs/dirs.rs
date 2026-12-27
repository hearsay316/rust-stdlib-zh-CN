use crate::env::{self, SplitPathsRef};
use crate::ffi::{OsStr, OsString};
use crate::fs::{self, HomeDirs, MediaDirs};
use crate::io::{self, ErrorKind, const_error};
use crate::macros::rustdoc_skip_body;
use crate::path::{Path, PathBuf};

#[derive(Debug, Default, Clone)]
#[non_exhaustive]
pub struct ExtraHomeDirs {
    runtime: Option<PathBuf>,
    config_path: Option<OsString>,
    data_path: Option<OsString>,
}

#[derive(Debug, Default, Clone)]
#[non_exhaustive]
pub struct ExtraMediaDirs {
    templates: Option<PathBuf>,
}

/// 对 [`fs::HomeDirs`](HomeDirs) 的 XDG 特有扩展。
///
/// XDG 约定是由 Freedesktop.org 项目在
/// [XDG 基本目录规范][xdg-basedir] 中定义的。这些约定已经
/// 被各个 Linux 发行版广泛采用。
///
/// XDG 约定的写法让它可以在任何类 Unix 文件系统上使用，
/// 因此这个扩展提供在 `os::unix` 里，而不是 `os::linux` 里。
/// 不过，虽然有些工具在 macOS 上确实使用 XDG 约定，但要注意
/// macOS 对用户目录有它自己的一套约定。请仔细
/// 考虑你的用户会期望你的应用程序遵循
/// 哪套约定，以及你可能需要支持的任何旧路径兼容性。
///
/// [xdg-basedir]: https://specifications.freedesktop.org/basedir/
#[unstable(feature = "fs_home_dirs", issue = "162082")]
pub impl(self) trait HomeDirsExt: Sized {
    /// 按照
    /// [XDG 基本目录规范][xdg-basedir] 加载用户目录路径。
    ///
    /// 每个基准目录路径都被设为它对应的
    /// `XDG_*` 环境变量的值（如果它被设置了且不为空），否则设为
    /// 规范中定义的默认值。
    ///
    /// | 字段 | 环境变量 | 默认值 |
    /// | ----- | -------------------- | ------------- |
    /// | [`cache_home`] | `XDG_CACHE_HOME` | `$HOME/.cache` |
    /// | [`config_home`] | `XDG_CONFIG_HOME` | `$HOME/.config` |
    /// | [`data_home`] | `XDG_DATA_HOME` | `$HOME/.local/share` |
    /// | [`state_home`] | `XDG_STATE_HOME` | `$HOME/.local/state` |
    /// | [`runtime_home`] | `XDG_RUNTIME_DIR` | （见各方法的文档） |
    /// | [`config_dirs`] | `XDG_CONFIG_DIRS` | `/etc/xdg` |
    /// | [`data_dirs`] | `XDG_DATA_DIRS` | `/usr/local/share/`, `/usr/share/` |
    ///
    /// 注意，这里的 `$HOME` 指的是 [`env::home_dir`]，它
    /// 在 `$HOME` 被设置且不为空时使用它，但在它没有被设置时
    /// 会回退到系统密码数据库。
    ///
    /// 所有路径都必须是绝对路径。如果环境变量配置了
    /// 一个相对路径，它会被忽略，并改用默认值。
    ///
    /// `config_dirs` 和 `data_dirs` 是一个用
    /// [`env::split_paths`] 的分隔符分隔的路径列表。如果列表中只有一部分（而不是全部）路径是
    /// 相对的，那些相对路径会被忽略，剩下的绝对
    /// 路径会被使用。如果没有任何有效的绝对路径，就
    /// 改用默认值。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果无法确定用户的主目录，就会返回错误。
    ///
    /// [xdg-basedir]: https://specifications.freedesktop.org/basedir/
    /// [`cache_home`]: HomeDirs::cache_home
    /// [`config_home`]: HomeDirs::config_home
    /// [`data_home`]: HomeDirs::data_home
    /// [`state_home`]: HomeDirs::state_home
    /// [`runtime_home`]: HomeDirsExt::runtime_home
    /// [`config_dirs`]: HomeDirsExt::config_dirs
    /// [`data_dirs`]: HomeDirsExt::data_dirs
    /// [`env::split_paths`]: crate::env::split_paths
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    fn xdg() -> io::Result<Self>;

    /// 一个基准目录，用户特有的运行时文件
    /// （例如套接字、命名管道等）应该相对于它来存放。
    ///
    /// 这个目录里的文件可能会被定期清理。
    /// 较大的文件不应该放在这里，因为它可能位于
    /// 运行内存中，不一定能换出到磁盘。
    ///
    /// 如果没有设置，这个路径没有默认值。如果它没有被设置，
    /// 应用程序应该回退到一个具有类似能力的替代目录，
    /// 并打印一条警告消息。
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    fn runtime_home(&self) -> Option<&Path>;

    /// 一个按偏好顺序排列的基准目录列表，用来搜索配置
    /// 文件，这是*在* [`config_home`] *之外*的补充。
    ///
    /// 目录的顺序表示它们的重要性；第一个目录
    /// 是最重要的。相对于更重要的
    /// 基准目录定义的信息优先。[`config_home`] 不一定
    /// 出现在这个列表中，并且被认为比
    /// 这个列表中的任何基准目录都更重要。
    ///
    /// [`config_home`]: HomeDirs::config_home
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    fn config_dirs(&self) -> Option<XdgDirs<'_>>;

    /// 一个按偏好顺序排列的基准目录列表，用来搜索数据
    /// 文件，这是*在* [`data_home`] *之外*的补充。
    ///
    /// 目录的顺序表示它们的重要性；第一个目录
    /// 是最重要的。相对于更重要的
    /// 基准目录定义的信息优先。[`data_home`] 不一定
    /// 出现在这个列表中，并且被认为比
    /// 这个列表中的任何基准目录都更重要。
    ///
    /// [`data_home`]: HomeDirs::data_home
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    fn data_dirs(&self) -> Option<XdgDirs<'_>>;

    /// 设置 [Self::runtime_home] 的路径。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    fn set_runtime_home(&mut self, path: PathBuf) -> &mut Self;

    /// 设置 [Self::config_dirs] 的路径。
    ///
    /// 接受一个或多个路径，它们已经用适合 `PATH` 环境变量的方式
    /// 拼接起来，就像 [`env::join_paths`] 所做的那样。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的任何路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    fn set_config_dirs(&mut self, paths: OsString) -> &mut Self;

    /// 设置 [Self::data_dirs] 的路径。
    ///
    /// 接受一个或多个路径，它们已经用适合 `PATH` 环境变量的方式
    /// 拼接起来，就像 [`env::join_paths`] 所做的那样。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的任何路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    fn set_data_dirs(&mut self, paths: OsString) -> &mut Self;
}

/// 对 [`fs::MediaDirs`](MediaDirs) 的 XDG 特有扩展。
///
/// XDG 约定是由 Freedesktop.org 项目通过
/// [xdg-user-dirs] 工具定义的。这个配置一般存在于桌面版
/// Linux 发行版上，不过它的普及程度不如基本
/// 目录规范。
///
/// XDG 约定的写法让它可以在任何类 Unix 文件系统上使用，
/// 因此这个扩展提供在 `os::unix` 里，而不是 `os::linux` 里。
/// 不过，虽然有些工具在 macOS 上确实使用 XDG 约定，但要注意
/// macOS 对用户目录有它自己的一套约定。请仔细
/// 考虑你的用户会期望你的应用程序遵循
/// 哪套约定，以及你可能需要支持的任何旧路径兼容性。
///
/// [xdg-user-dirs]: https://www.freedesktop.org/wiki/Software/xdg-user-dirs/
#[unstable(feature = "fs_media_dirs", issue = "162083")]
pub impl(self) trait MediaDirsExt: Sized {
    /// 按照 [xdg-user-dirs] 工具的约定加载用户目录路径。
    ///
    /// 它直接读取并解析 `$XDG_CONFIG_HOME/user-dirs.dirs`
    /// 文件，这个文件是由 [xdg-user-dirs] 工具定义和维护的。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果无法确定用户的主目录，或者
    /// 无法读取 `$XDG_CONFIG_HOME/user-dirs.dirs` 文件，就会返回错误。
    ///
    /// # <a id="implementation-specific-behavior"></a>实现特有的行为
    ///
    /// 只支持 xdg-user-dirs-update 维护的格式。任何
    /// 不符合预期格式的配置都会导致
    /// 那个目录被加载为一个未指定的路径或 `None`。更
    /// 具体地说：
    ///
    /// - 任何不是 `XDG_{NAME}_DIR={path}` 格式的行都会被忽略，其中 `{NAME}`
    ///   是 `DESKTOP`、`DOWNLOAD`、`TEMPLATES`、`PUBLICSHARE`、
    ///   `DOCUMENTS`、`MUSIC`、`PICTURES` 或 `VIDEOS` 之一。
    /// - `{path}` 必须是一个用 `"` 括起来的、经过 shell 转义的路径。
    /// - `{path}` 只能以 `/` 或 `$HOME/` 开头。相对于主目录的路径
    ///   会相对于 [`env::home_dir`] 返回；不会进行
    ///   shell 展开。
    /// - 一个目录如果只被设为 `$HOME`，就表示它被移除了，会导致
    ///   那个路径得到一个 `None` 值。
    /// - 如果存在除开头的 `$HOME` 之外的 shell 展开语法，
    ///   产生的目录路径就是未指定的。按照 xdg-user-dirs 工具的说法，这是
    ///   无效的配置。
    ///
    /// 这个行为将来可能会改变。我们明确保留
    /// 去做的一种改变是：加载我们目前
    /// 忽略的路径，例如那些不是 xdg-user-dirs 正式支持的、
    /// 但可能出现在手动编辑的 `user-dirs.dirs` 里的路径格式。
    ///
    /// [xdg-user-dirs]: https://www.freedesktop.org/wiki/Software/xdg-user-dirs/
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    fn xdg() -> io::Result<Self>;

    /// 操作系统认可的“模板”（Templates）用户目录，通常就是用户主目录里的 `Templates`
    /// 文件夹。
    ///
    /// 作为一个媒体目录，它通常应该被用作
    /// 文件选择对话框的默认路径，而不是用来自动访问文件路径。
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    fn templates(&self) -> Option<&Path>;

    /// 设置 [Self::templates] 的路径。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    fn set_templates(&mut self, path: PathBuf) -> &mut Self;
}

#[unstable(feature = "fs_home_dirs", issue = "162082")]
#[derive(Debug)]
pub struct XdgDirs<'a>(SplitPathsRef<'a>);

#[unstable(feature = "fs_home_dirs", issue = "162082")]
impl HomeDirsExt for HomeDirs {
    fn xdg() -> io::Result<Self> {
        let mut dirs = HomeDirs::empty();
        let user_home = xdg::user_home()?;

        dirs.set_cache_home(xdg::dir_or_else(|| user_home.join(".cache"), "XDG_CACHE_HOME"));
        dirs.set_config_home(xdg::dir_or_else(|| user_home.join(".config"), "XDG_CONFIG_HOME"));
        dirs.set_data_home(xdg::dir_or_else(|| user_home.join(".local/share"), "XDG_DATA_HOME"));
        dirs.set_state_home(xdg::dir_or_else(|| user_home.join(".local/state"), "XDG_STATE_HOME"));
        if let Some(runtime) = xdg::dir("XDG_RUNTIME_DIR") {
            dirs.set_runtime_home(runtime);
        }

        dirs.set_config_dirs(xdg::dirs_or("/etc/xdg", "XDG_CONFIG_DIRS"));
        dirs.set_data_dirs(xdg::dirs_or("/usr/local/share/:/usr/share/", "XDG_DATA_DIRS"));

        Ok(dirs)
    }

    #[rustdoc_skip_body]
    fn runtime_home(&self) -> Option<&Path> {
        self.extra.runtime.as_deref()
    }

    #[rustdoc_skip_body]
    fn config_dirs(&self) -> Option<XdgDirs<'_>> {
        self.extra.config_path.as_deref().map(XdgDirs::new)
    }

    #[rustdoc_skip_body]
    fn data_dirs(&self) -> Option<XdgDirs<'_>> {
        self.extra.data_path.as_deref().map(XdgDirs::new)
    }

    fn set_runtime_home(&mut self, path: PathBuf) -> &mut Self {
        assert!(path.is_absolute(), "runtime directory path must be absolute");
        self.extra.runtime = Some(path);
        self
    }

    fn set_config_dirs(&mut self, paths: OsString) -> &mut Self {
        for path in split_paths_ref(&paths) {
            assert!(path.is_absolute(), "config directory paths must be absolute");
        }
        self.extra.config_path = Some(paths);
        self
    }

    fn set_data_dirs(&mut self, paths: OsString) -> &mut Self {
        for path in split_paths_ref(&paths) {
            assert!(path.is_absolute(), "data directory paths must be absolute");
        }
        self.extra.data_path = Some(paths);
        self
    }
}

#[unstable(feature = "fs_media_dirs", issue = "162083")]
impl MediaDirsExt for MediaDirs {
    fn xdg() -> io::Result<Self> {
        let user_home = xdg::user_home()?;
        let config_home = xdg::dir_or_else(|| user_home.join(".config"), "XDG_CONFIG_HOME");

        let spec = match fs::read(config_home.join("user-dirs.dirs")) {
            Ok(spec) => spec,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                return Err(const_error!(
                    ErrorKind::NotFound,
                    "missing `$XDG_CONFIG_HOME/user-dirs.dirs`",
                ));
            }
            Err(e) => return Err(e),
        };

        Ok(xdg::parse_user_dirs(&spec, &user_home))
    }

    #[rustdoc_skip_body]
    fn templates(&self) -> Option<&Path> {
        self.extra.templates.as_deref()
    }

    fn set_templates(&mut self, path: PathBuf) -> &mut Self {
        assert!(path.is_absolute(), "templates directory path must be absolute");
        self.extra.templates = Some(path);
        self
    }
}

impl<'a> XdgDirs<'a> {
    fn new(paths: &'a OsStr) -> Self {
        XdgDirs(split_paths_ref(paths))
    }
}

#[unstable(feature = "fs_home_dirs", issue = "162082")]
impl<'a> Iterator for XdgDirs<'a> {
    type Item = &'a Path;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }
}

fn split_paths_ref<'a>(paths: &'a OsStr) -> SplitPathsRef<'a> {
    // returns Some on cfg(unix)
    env::split_paths_ref(paths).unwrap()
}

mod xdg {
    use super::{MediaDirs, split_paths_ref};
    use crate::env::{self, join_paths, var_os};
    use crate::ffi::OsString;
    use crate::io::{self, ErrorKind, const_error};
    use crate::macros::rustdoc_skip_body;
    use crate::ops::Deref;
    use crate::os::unix::ffi::{OsStrExt, OsStringExt};
    use crate::path::{Path, PathBuf};

    pub fn user_home() -> io::Result<PathBuf> {
        env::home_dir()
            .filter(|p| p.is_absolute())
            .ok_or(const_error!(ErrorKind::InvalidData, "user home directory path not absolute"))
    }

    pub fn dir(env: &str) -> Option<PathBuf> {
        var_os(env).filter(|s| !s.is_empty()).map(PathBuf::from).filter(|path| path.is_absolute())
    }

    pub fn dir_or_else(fallback: impl FnOnce() -> PathBuf, env: &str) -> PathBuf {
        dir(env).unwrap_or_else(fallback)
    }

    fn dirs(env: &str) -> Option<OsString> {
        let dirs = var_os(env).filter(|s| !s.is_empty())?;
        if split_paths_ref(&dirs).all(|p| p.is_absolute()) {
            return Some(dirs);
        }

        struct DerefAsRef<T>(pub T);
        impl<T: Deref<Target: AsRef<U>>, U: ?Sized> AsRef<U> for DerefAsRef<T> {
            fn as_ref(&self) -> &U {
                (*self.0).as_ref()
            }
        }

        let paths = split_paths_ref(&dirs).filter(|p| p.is_absolute()).map(DerefAsRef);
        join_paths(paths).ok().filter(|s| !s.is_empty())
    }

    pub fn dirs_or(fallback: impl Into<OsString>, env: &str) -> OsString {
        dirs(env).unwrap_or_else(|| fallback.into())
    }

    #[rustdoc_skip_body]
    pub fn parse_user_dirs<'a>(spec: &'a [u8], user_home: &Path) -> MediaDirs {
        let mut dirs = MediaDirs::empty();

        for (xdg, path) in
            spec.split(|&b| b == b'\n').flat_map(|line| parse_user_dirs_line(line, user_home))
        {
            // load the known user directories
            match xdg {
                b"XDG_DESKTOP_DIR" => dirs.desktop = path,
                b"XDG_DOCUMENTS_DIR" => dirs.documents = path,
                b"XDG_DOWNLOAD_DIR" => dirs.downloads = path,
                b"XDG_MUSIC_DIR" => dirs.music = path,
                b"XDG_PICTURES_DIR" => dirs.pictures = path,
                b"XDG_VIDEOS_DIR" => dirs.videos = path,
                b"XDG_TEMPLATES_DIR" => dirs.extra.templates = path,
                b"XDG_PUBLICSHARE_DIR" => {
                    // we don't expose this directory yet as Windows also has a "public" directory
                    // and it's not yet clear if we want to expose this at the target-agnostic level
                }
                _ => {
                    // ignore unknown variable assignment
                }
            }
        }

        dirs
    }

    fn parse_user_dirs_line<'a>(
        line: &'a [u8],
        user_home: &Path,
    ) -> Option<(&'a [u8], Option<PathBuf>)> {
        // trim whitespace
        let trimmed = line.trim_ascii();
        // skip empty lines and comments
        if trimmed.is_empty() || trimmed.starts_with(&[b'#']) {
            return None;
        }

        // only variable assignment lines are allowed; split on `=`
        let mut split = trimmed.splitn(2, |&b| b == b'=');
        // extract assignment parts; ignore lines not in this format
        let var = split.next()?;
        let val = split.next()?;
        debug_assert_eq!(split.next(), None);

        // the path value is quoted; unquote it
        let path = unquote(val, user_home)?;

        let path = Some(path)
            // ignore non-absolute paths
            .filter(|path| path.is_absolute())
            // setting to the home dir disables the directory configuration
            .filter(|path| path != user_home);

        Some((var, path))
    }

    fn unquote(bytes: &[u8], user_home: &Path) -> Option<PathBuf> {
        let [b'"', rest @ .., b'"'] = bytes else { return None };

        // setting to the home dir disables the directory configuration;
        // if done symbolically, return None here and bypass later work
        if matches!(rest, b"$HOME" | b"$HOME/") {
            return None;
        }

        let mut rest = rest;
        let mut s = Vec::with_capacity(rest.len());

        // expand leading $HOME
        if rest.starts_with(b"$HOME/") {
            s.extend_from_slice(user_home.as_os_str().as_bytes());
            if !user_home.has_trailing_sep() {
                s.push(b'/');
            }
            rest = &rest[6..];
        }

        loop {
            let i = rest
                .iter()
                .position(|&b| matches!(b, b'"' | b'\\' | b'$' | b'`'))
                .unwrap_or(rest.len());
            s.extend_from_slice(&rest[..i]);
            match &rest[i..] {
                [] => break,
                [b'\\', c @ (b'"' | b'\\' | b'$' | b'`'), tail @ ..] => {
                    // supported escapes
                    s.push(*c);
                    rest = tail;
                }
                [b'"' | b'\\' | b'$' | b'`', ..] => {
                    // unsupported shell syntax
                    return None;
                }
                _ => {
                    if cfg!(debug_assertions) {
                        unreachable!()
                    } else {
                        return None;
                    }
                }
            }
        }

        Some(PathBuf::from(OsString::from_vec(s)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn can_fetch_xdg_base_dirs() {
        let dirs = HomeDirs::xdg().unwrap();

        assert!(dirs.cache_home().is_some());
        assert!(dirs.config_home().is_some());
        assert!(dirs.data_home().is_some());
        assert!(dirs.state_home().is_some());
        // dirs.runtime() may not exist
        assert!(dirs.config_dirs().is_some());
        assert!(dirs.data_dirs().is_some());
    }

    #[test]
    fn can_fetch_xdg_media_dirs() {
        let dirs = match MediaDirs::xdg() {
            Ok(dirs) => dirs,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                // xdg-user-dirs not initialized on this system, skip the test
                return;
            }
            Err(e) => panic!("failed to fetch xdg user dirs: {e:?}"),
        };

        // even when user-dirs.dirs is present, directories may be unset,
        // so we can't assert anything about the dir paths here
        let _ = dirs;
    }

    #[test]
    fn test_well_user_dirs_parsing() {
        const TEST_USERDIRS: &'static str = r#"
# This file is written by xdg-user-dirs-update
# If you want to change or add directories, just edit the line you're
# interested in. All local changes will be retained on the next run.
# Format is XDG_xxx_DIR="$HOME/yyy", where yyy is a shell-escaped
# homedir-relative path, or XDG_xxx_DIR="/yyy", where /yyy is an
# absolute path. No other format is supported.
#
XDG_DESKTOP_DIR="$HOME/Desktop"
XDG_DOWNLOAD_DIR="$HOME/Downloads"
XDG_TEMPLATES_DIR="/pub/Templates"
XDG_PUBLICSHARE_DIR="/pub"
XDG_DOCUMENTS_DIR="$HOME/Documents"
XDG_MUSIC_DIR="$HOME/My \"Music\""
XDG_PICTURES_DIR="$HOME/Pictures"
XDG_VIDEOS_DIR="$HOME"
"#;

        let dirs = xdg::parse_user_dirs(TEST_USERDIRS.as_bytes(), Path::new("/home/ferris"));

        assert_eq!(dirs.desktop(), Some("/home/ferris/Desktop".as_ref()));
        assert_eq!(dirs.downloads(), Some("/home/ferris/Downloads".as_ref()));
        assert_eq!(dirs.templates(), Some("/pub/Templates".as_ref()));
        assert_eq!(dirs.documents(), Some("/home/ferris/Documents".as_ref()));
        assert_eq!(dirs.music(), Some("/home/ferris/My \"Music\"".as_ref()));
        assert_eq!(dirs.pictures(), Some("/home/ferris/Pictures".as_ref()));
        assert_eq!(dirs.videos(), None);
    }

    #[test]
    fn test_ill_user_dirs_parsing() {
        const TEST_USERDIRS: &'static str = r#"
# unquoted
XDG_DESKTOP_DIR=$HOME/Desktop
# mixed quoting
XDG_DOWNLOAD_DIR="$HOME"/"Downloads"
# non-HOME env
XDG_TEMPLATES_DIR="/home/$USER/Templates"
# missing PUBLICSHARE
# command substitution
XDG_DOCUMENTS_DIR="`pwd`/Documents"
# non-symbolic homedir disabled
XDG_MUSIC_DIR="/home/ferris"
# set multiple times
XDG_PICTURES_DIR="$HOME/Pictures1"
XDG_PICTURES_DIR="$HOME/Pictures2"
# relative path
XDG_VIDEOS_DIR="Videos"
"#;

        let dirs = xdg::parse_user_dirs(TEST_USERDIRS.as_bytes(), Path::new("/home/ferris"));

        assert_eq!(dirs.desktop(), None);
        assert_eq!(dirs.downloads(), None);
        assert_eq!(dirs.templates(), None);
        assert_eq!(dirs.documents(), None);
        assert_eq!(dirs.music(), None);
        assert_eq!(dirs.pictures(), Some("/home/ferris/Pictures2".as_ref()));
        assert_eq!(dirs.videos(), None);
    }
}
