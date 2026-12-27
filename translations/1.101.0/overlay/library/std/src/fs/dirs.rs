use crate::path::{Path, PathBuf};
use crate::sys::fs::{ExtraHomeDirs, ExtraMediaDirs};

/// 用于用户特有的应用程序文件的常用用户目录路径。
///
/// 并不要求当前用户能够访问这些用户目录，
/// 也不要求那个路径上存在一个目录。一个健壮的应用程序
/// 应该处理用户目录被错误配置的情况。
///
/// 即使配置正确，多个路径也可能指向同一个位置。
/// 你不应该假设相对于某一个目录写入的文件不会
/// 和另一个主目录中相同的相对路径冲突。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 由于用于发现目录的文件系统约定在
/// 各操作系统之间有所不同，使用宿主平台约定的 `HomeDirs`
/// 构造函数以扩展 trait 的形式提供在 `std::os` 模块下。
#[unstable(feature = "fs_home_dirs", issue = "162082")]
#[derive(Debug, Clone)]
pub struct HomeDirs {
    pub(crate) cache: Option<PathBuf>,
    pub(crate) config: Option<PathBuf>,
    pub(crate) data: Option<PathBuf>,
    pub(crate) state: Option<PathBuf>,
    #[cfg_attr(not(unix), expect(dead_code, reason = "no extra home dirs"))]
    pub(crate) extra: ExtraHomeDirs,
}

/// 用于用户特有的媒体文件的常用用户目录路径。
///
/// 并不要求当前用户能够访问这些媒体目录，
/// 也不要求那个路径上存在一个目录。一个健壮的应用程序
/// 应该处理媒体目录被错误配置的情况。
///
/// 即使配置正确，多个路径也可能指向同一个位置。
/// 你不应该假设相对于某一个目录写入的文件不会
/// 和另一个媒体目录中相同的相对路径冲突。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 由于用于发现目录的文件系统约定在
/// 各操作系统之间有所不同，使用宿主平台约定的 `MediaDirs`
/// 构造函数以扩展 trait 的形式提供在 `std::os` 模块下。
#[unstable(feature = "fs_media_dirs", issue = "162083")]
#[derive(Debug, Clone)]
pub struct MediaDirs {
    pub(crate) desktop: Option<PathBuf>,
    pub(crate) documents: Option<PathBuf>,
    pub(crate) downloads: Option<PathBuf>,
    pub(crate) music: Option<PathBuf>,
    pub(crate) pictures: Option<PathBuf>,
    pub(crate) videos: Option<PathBuf>,
    #[cfg_attr(not(unix), expect(dead_code, reason = "no extra media dirs"))]
    pub(crate) extra: ExtraMediaDirs,
}

// NB: HomeDirs and MediaDirs intentionally do not implement Default. Self::empty()
//     is a logical default, but users may also intuit the default to use default
//     platform conventions. Omitting Default pushes users to explicitly choose.

impl HomeDirs {
    /// 创建一个不包含任何已知目录的已知用户目录集合。
    ///
    /// 这和构建器的 `set_*` 方法配合使用很有用，可以创建一个 `HomeDirs`，
    /// 里面正好是你想要的目录，没有任何其他默认值。
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    pub fn empty() -> Self {
        Self { cache: None, config: None, data: None, state: None, extra: Default::default() }
    }

    /// 一个基准目录，用户特有的非必需
    /// 缓存数据文件应该相对于它来存放。
    ///
    /// “缓存”文件是临时数据，可以用来缓存
    /// 应用程序的冗余工作成果，但它们可以随时被丢弃，
    /// 并在必要时重新创建。这个目录里的文件可能会
    /// 在没有被打开的时候随时被自动清除，也
    /// 可能不会，这取决于系统配置。一个健壮的应用程序
    /// 应该确保它的缓存不会无限制地增长。
    ///
    /// 所有应用程序用的都是同一个目录。应用程序应该
    /// 使用一个子目录来存放应用程序特有的缓存文件。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 用平台特有的约定构造时，这个值是：
    ///
    /// | 操作系统 | 路径 |
    /// | -- | ---- |
    /// | [XDG] (Linux) | `${XDG_CACHE_HOME:-$HOME/.cache}` |
    /// | [Darwin] (macOS) | [`NSCachesDirectory`] (`$HOME/Library/Caches`) |
    /// | [Windows] | [`{FOLDERID_LocalAppData}`] (`%LOCALAPPDATA%`) |
    ///
    /// 其他路径可以通过 [`set_cache_home`](Self::set_cache_home) 来配置。
    ///
    /// [XDG]: crate::os::unix::fs::HomeDirsExt
    /// [Darwin]: crate::os::darwin::fs::HomeDirsExt
    /// [Windows]: crate::os::windows::fs::HomeDirsExt
    /// [`NSCachesDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/cachesdirectory?language=objc
    /// [`{FOLDERID_LocalAppData}`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_localappdata
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    pub fn cache_home(&self) -> Option<&Path> {
        self.cache.as_deref()
    }

    /// 一个基准目录，用户特有的配置文件
    /// 应该相对于它来存放。
    ///
    /// “配置”文件是由用户管理的配置，用户可以直接编辑
    /// 这些文件，也可以通过一个管理应用程序来管理。配置
    /// 通常被认为对用户有意义，并且足够可移植，可以
    /// 备份，并在多个
    /// 系统上同一个用户的账户之间同步。
    ///
    /// 所有应用程序用的都是同一个目录。应用程序应该
    /// 使用一个子目录来存放应用程序特有的配置文件。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 用平台特有的约定构造时，这个值是：
    ///
    /// | 操作系统 | 路径 |
    /// | -- | ---- |
    /// | [XDG] (Linux) | `${XDG_CONFIG_HOME:-$HOME/.config}` |
    /// | [Darwin] (macOS) | [`NSApplicationSupportDirectory`] (`$HOME/Library/Application Support`) |
    /// | [Windows] | [`{FOLDERID_RoamingAppData}`] (`%APPDATA%`) |
    ///
    /// 其他路径可以通过 [`set_config_home`](Self::set_config_home) 来配置。
    ///
    /// [XDG]: crate::os::unix::fs::HomeDirsExt
    /// [Darwin]: crate::os::darwin::fs::HomeDirsExt
    /// [Windows]: crate::os::windows::fs::HomeDirsExt
    /// [`NSApplicationSupportDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/applicationsupportdirectory?language=objc
    /// [`{FOLDERID_RoamingAppData}`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_roamingappdata
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    pub fn config_home(&self) -> Option<&Path> {
        self.config.as_deref()
    }

    /// 一个基准目录，用户特有的数据文件应该相对于
    /// 它来存放。
    ///
    /// “数据”文件是应用程序特有的数据，这些数据在
    /// 某种意义上对用户有意义，并且不隐式地依赖系统配置
    /// 或应用程序的安装细节等对用户来说无关紧要的
    /// 东西。因此，备份数据并在
    /// 多个系统上同一个用户的账户之间同步数据是有意义的。如果一个文件是
    /// 特定于某一台机器的，那它很可能是[状态](Self::state_home)。
    ///
    /// 所有应用程序用的都是同一个目录。应用程序应该
    /// 使用一个子目录来存放应用程序特有的数据文件。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 用平台特有的约定构造时，这个值是：
    ///
    /// | 操作系统 | 路径 |
    /// | -- | ---- |
    /// | [XDG] (Linux) | `${XDG_DATA_HOME:-$HOME/.local/share}` |
    /// | [Darwin] (macOS) | [`NSApplicationSupportDirectory`] (`$HOME/Library/Application Support`) |
    /// | [Windows] | [`{FOLDERID_RoamingAppData}`] (`%APPDATA%`) |
    ///
    /// 其他路径可以通过 [`set_data_home`](Self::set_data_home) 来配置。
    ///
    /// [XDG]: crate::os::unix::fs::HomeDirsExt
    /// [Darwin]: crate::os::darwin::fs::HomeDirsExt
    /// [Windows]: crate::os::windows::fs::HomeDirsExt
    /// [`NSApplicationSupportDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/applicationsupportdirectory?language=objc
    /// [`{FOLDERID_RoamingAppData}`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_roamingappdata
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    pub fn data_home(&self) -> Option<&Path> {
        self.data.as_deref()
    }

    /// 一个基准目录，用户特有的状态文件应该相对于
    /// 它来存放。
    ///
    /// “状态”文件是应该在应用程序重启之间保留下来的数据，
    /// 但它们对用户来说既不够重要、也不够可移植，不值得像
    /// [数据](Self::data_home) 那样在多个系统之间同步。常见的例子
    /// 包括历史记录（例如日志、最近使用的文件等），以及
    /// 应用程序应该被复用的当前
    /// 状态（例如视图、布局、打开的文件、撤销历史等）。
    ///
    /// 所有应用程序用的都是同一个目录。应用程序应该
    /// 使用一个子目录来存放应用程序特有的状态文件。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 用平台特有的约定构造时，这个值是：
    ///
    /// | 操作系统 | 路径 |
    /// | -- | ---- |
    /// | [XDG] (Linux) | `${XDG_STATE_HOME:-$HOME/.local/state}` |
    /// | [Darwin] (macOS) | [`NSApplicationSupportDirectory`] (`$HOME/Library/Application Support`) |
    /// | [Windows] | [`{FOLDERID_LocalAppData}`] (`%LOCALAPPDATA%`) |
    ///
    /// 其他路径可以通过 [`set_state_home`](Self::set_state_home) 来配置。
    ///
    /// [XDG]: crate::os::unix::fs::HomeDirsExt
    /// [Darwin]: crate::os::darwin::fs::HomeDirsExt
    /// [Windows]: crate::os::windows::fs::HomeDirsExt
    /// [`NSApplicationSupportDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/applicationsupportdirectory?language=objc
    /// [`{FOLDERID_LocalAppData}`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_localappdata
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    pub fn state_home(&self) -> Option<&Path> {
        self.state.as_deref()
    }
}

impl MediaDirs {
    /// 创建一个不包含任何已知目录的已知用户目录集合。
    ///
    /// 这和构建器的 `set_*` 方法配合使用很有用，可以创建一个 `MediaDirs`，
    /// 里面正好是你想要的目录，没有任何其他默认值。
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    pub fn empty() -> Self {
        Self {
            desktop: None,
            documents: None,
            downloads: None,
            music: None,
            pictures: None,
            videos: None,
            extra: Default::default(),
        }
    }

    /// 操作系统认可的用户“桌面”（Desktop）目录，通常就是用户主目录里的 `Desktop`
    /// 文件夹。
    ///
    /// 作为一个媒体目录，它通常应该被用作
    /// 文件选择对话框的默认路径，而不是用来自动访问文件。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 用平台特有的约定构造时，这个值是：
    ///
    /// | 操作系统 | 路径 |
    /// | -- | ---- |
    /// | [XDG] (Linux) | `xdg-user-dir DESKTOP` (`$HOME/Desktop`) |
    /// | [Darwin] (macOS) | [`NSDesktopDirectory`] (`$HOME/Desktop`) |
    /// | [Windows] | [`{FOLDERID_Desktop}`] (`%USERPROFILE%\Desktop`) |
    ///
    /// 其他路径可以通过 [`set_desktop`](Self::set_desktop) 来配置。
    ///
    /// [XDG]: crate::os::unix::fs::MediaDirsExt
    /// [Darwin]: crate::os::darwin::fs::MediaDirsExt
    /// [Windows]: crate::os::windows::fs::MediaDirsExt
    /// [`NSDesktopDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/desktopdirectory?language=objc
    /// [`{FOLDERID_Desktop}`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_desktop
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    pub fn desktop(&self) -> Option<&Path> {
        self.desktop.as_deref()
    }

    /// 操作系统认可的用户“文档”（Documents）目录，通常就是用户主目录里的 `Documents`
    /// 文件夹。
    ///
    /// 作为一个媒体目录，它通常应该被用作
    /// 文件选择对话框的默认路径，而不是用来自动访问文件。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 用平台特有的约定构造时，这个值是：
    ///
    /// | 操作系统 | 路径 |
    /// | -- | ---- |
    /// | [XDG] (Linux) | `xdg-user-dir DOCUMENTS` (`$HOME/Documents`) |
    /// | [Darwin] (macOS) | [`NSDocumentDirectory`] (`$HOME/Documents`) |
    /// | [Windows] | [`{FOLDERID_Documents}`] (`%USERPROFILE%\Documents`) |
    ///
    /// 其他路径可以通过 [`set_documents`](Self::set_documents) 来配置。
    ///
    /// [XDG]: crate::os::unix::fs::MediaDirsExt
    /// [Darwin]: crate::os::darwin::fs::MediaDirsExt
    /// [Windows]: crate::os::windows::fs::MediaDirsExt
    /// [`NSDocumentDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/documentdirectory?language=objc
    /// [`{FOLDERID_Documents}`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_documents
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    pub fn documents(&self) -> Option<&Path> {
        self.documents.as_deref()
    }

    /// 操作系统认可的用户“下载”（Downloads）目录，通常就是用户主目录里的 `Downloads`
    /// 文件夹。
    ///
    /// 作为一个媒体目录，它通常应该被用作
    /// 文件选择对话框的默认路径，而不是用来自动访问文件。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 用平台特有的约定构造时，这个值是：
    ///
    /// | 操作系统 | 路径 |
    /// | -- | ---- |
    /// | [XDG] (Linux) | `xdg-user-dir DOWNLOAD` (`$HOME/Downloads`) |
    /// | [Darwin] (macOS) | [`NSDownloadsDirectory`] (`$HOME/Downloads`) |
    /// | [Windows] | [`{FOLDERID_Downloads}`] (`%USERPROFILE%\Downloads`) |
    ///
    /// 其他路径可以通过 [`set_downloads`](Self::set_downloads) 来配置。
    ///
    /// [XDG]: crate::os::unix::fs::MediaDirsExt
    /// [Darwin]: crate::os::darwin::fs::MediaDirsExt
    /// [Windows]: crate::os::windows::fs::MediaDirsExt
    /// [`NSDownloadsDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/downloadsdirectory?language=objc
    /// [`{FOLDERID_Downloads}`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_downloads
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    pub fn downloads(&self) -> Option<&Path> {
        self.downloads.as_deref()
    }

    /// 操作系统认可的用户“音乐”（Music）目录，通常就是用户主目录里的 `Music`
    /// 文件夹。
    ///
    /// 作为一个媒体目录，它通常应该被用作
    /// 文件选择对话框的默认路径，而不是用来自动访问文件。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 用平台特有的约定构造时，这个值是：
    ///
    /// | 操作系统 | 路径 |
    /// | -- | ---- |
    /// | [XDG] (Linux) | `xdg-user-dir MUSIC` (`$HOME/Music`) |
    /// | [Darwin] (macOS) | [`NSMusicDirectory`] (`$HOME/Music`) |
    /// | [Windows] | [`{FOLDERID_Music}`] (`%USERPROFILE%\Music`) |
    ///
    /// 其他路径可以通过 [`set_music`](Self::set_music) 来配置。
    ///
    /// [XDG]: crate::os::unix::fs::MediaDirsExt
    /// [Darwin]: crate::os::darwin::fs::MediaDirsExt
    /// [Windows]: crate::os::windows::fs::MediaDirsExt
    /// [`NSMusicDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/musicdirectory?language=objc
    /// [`{FOLDERID_Music}`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_music
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    pub fn music(&self) -> Option<&Path> {
        self.music.as_deref()
    }

    /// 操作系统认可的用户“图片”（Pictures）目录，通常就是用户主目录里的 `Pictures`
    /// 文件夹。
    ///
    /// 作为一个媒体目录，它通常应该被用作
    /// 文件选择对话框的默认路径，而不是用来自动访问文件。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 用平台特有的约定构造时，这个值是：
    ///
    /// | 操作系统 | 路径 |
    /// | -- | ---- |
    /// | [XDG] (Linux) | `xdg-user-dir PICTURES` (`$HOME/Pictures`) |
    /// | [Darwin] (macOS) | [`NSPicturesDirectory`] (`$HOME/Pictures`) |
    /// | [Windows] | [`{FOLDERID_Pictures}`] (`%USERPROFILE%\Pictures`) |
    ///
    /// 其他路径可以通过 [`set_pictures`](Self::set_pictures) 来配置。
    ///
    /// [XDG]: crate::os::unix::fs::MediaDirsExt
    /// [Darwin]: crate::os::darwin::fs::MediaDirsExt
    /// [Windows]: crate::os::windows::fs::MediaDirsExt
    /// [`NSPicturesDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/picturesdirectory?language=objc
    /// [`{FOLDERID_Pictures}`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_pictures
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    pub fn pictures(&self) -> Option<&Path> {
        self.pictures.as_deref()
    }

    /// 操作系统认可的用户“视频”（Videos）目录，通常就是用户主目录里的 `Videos`
    /// 文件夹。
    ///
    /// 作为一个媒体目录，它通常应该被用作
    /// 文件选择对话框的默认路径，而不是用来自动访问文件。
    ///
    /// # <a id="platform-specific-behavior"></a>平台特有的行为
    ///
    /// 用平台特有的约定构造时，这个值是：
    ///
    /// | 操作系统 | 路径 |
    /// | -- | ---- |
    /// | [XDG] (Linux) | `xdg-user-dir VIDEOS` (`$HOME/Videos`) |
    /// | [Darwin] (macOS) | [`NSMoviesDirectory`] (`$HOME/Movies`) |
    /// | [Windows] | [`{FOLDERID_Videos}`] (`%USERPROFILE%\Videos`) |
    ///
    /// 其他路径可以通过 [`set_videos`](Self::set_videos) 来配置。
    ///
    /// [XDG]: crate::os::unix::fs::MediaDirsExt
    /// [Darwin]: crate::os::darwin::fs::MediaDirsExt
    /// [Windows]: crate::os::windows::fs::MediaDirsExt
    /// [`NSMoviesDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/moviesdirectory?language=objc
    /// [`{FOLDERID_Videos}`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_videos
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    pub fn videos(&self) -> Option<&Path> {
        self.videos.as_deref()
    }
}

impl HomeDirs {
    /// 设置 [Self::cache_home] 的路径。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    pub fn set_cache_home(&mut self, path: PathBuf) -> &mut Self {
        assert!(path.is_absolute(), "cache home directory path must be absolute");
        self.cache = Some(path);
        self
    }

    /// 设置 [Self::config_home] 的路径。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    pub fn set_config_home(&mut self, path: PathBuf) -> &mut Self {
        assert!(path.is_absolute(), "config home directory path must be absolute");
        self.config = Some(path);
        self
    }

    /// 设置 [Self::data_home] 的路径。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    pub fn set_data_home(&mut self, path: PathBuf) -> &mut Self {
        assert!(path.is_absolute(), "data home directory path must be absolute");
        self.data = Some(path);
        self
    }

    /// 设置 [Self::state_home] 的路径。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    pub fn set_state_home(&mut self, path: PathBuf) -> &mut Self {
        assert!(path.is_absolute(), "state home directory path must be absolute");
        self.state = Some(path);
        self
    }
}

impl MediaDirs {
    /// 设置 [Self::desktop] 的路径。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    pub fn set_desktop(&mut self, path: PathBuf) -> &mut Self {
        assert!(path.is_absolute(), "desktop directory path must be absolute");
        self.desktop = Some(path);
        self
    }

    /// 设置 [Self::documents] 的路径。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    pub fn set_documents(&mut self, path: PathBuf) -> &mut Self {
        assert!(path.is_absolute(), "documents directory path must be absolute");
        self.documents = Some(path);
        self
    }

    /// 设置 [Self::downloads] 的路径。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    pub fn set_downloads(&mut self, path: PathBuf) -> &mut Self {
        assert!(path.is_absolute(), "downloads directory path must be absolute");
        self.downloads = Some(path);
        self
    }

    /// 设置 [Self::music] 的路径。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    pub fn set_music(&mut self, path: PathBuf) -> &mut Self {
        assert!(path.is_absolute(), "music directory path must be absolute");
        self.music = Some(path);
        self
    }

    /// 设置 [Self::pictures] 的路径。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    pub fn set_pictures(&mut self, path: PathBuf) -> &mut Self {
        assert!(path.is_absolute(), "pictures directory path must be absolute");
        self.pictures = Some(path);
        self
    }

    /// 设置 [Self::videos] 的路径。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果提供的路径不是绝对路径，会 panic。
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    pub fn set_videos(&mut self, path: PathBuf) -> &mut Self {
        assert!(path.is_absolute(), "videos directory path must be absolute");
        self.videos = Some(path);
        self
    }
}
