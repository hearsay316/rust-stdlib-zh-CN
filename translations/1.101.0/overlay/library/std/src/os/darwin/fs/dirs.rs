use crate::env;
use crate::fs::{HomeDirs, MediaDirs};
use crate::io::{self, ErrorKind, const_error};
use crate::path::PathBuf;

/// 对 [`fs::HomeDirs`](HomeDirs) 的 Darwin 特有扩展。
#[unstable(feature = "fs_home_dirs", issue = "162082")]
pub impl(self) trait HomeDirsExt: Sized {
    /// 加载当前用户的标准用户目录路径。
    ///
    /// 在 iOS、tvOS、watchOS、visionOS 以及沙盒化的 macOS 应用程序中，
    /// 这些目录位于应用程序的容器（container）之内。在
    /// 沙盒之外，这些是 macOS 上 `~/Library` 目录的
    /// 子目录。
    ///
    /// 不保证产生的目录路径就是这些目录的规范
    /// 路径；只要目录在那里可以访问，它们允许是被沙盒重定向的
    /// 路径。
    ///
    /// 加载的常用目录有：
    ///
    /// | `HomeDirs` | [`NSSearchPathDirectory`] |
    /// | ---------- | ----------------------- |
    /// | [`cache_home`] | [`NSCachesDirectory`] (`~/Library/Caches`) |
    /// | [`config_home`] | [`NSApplicationSupportDirectory`] (`~/Library/Application Support`) |
    /// | [`data_home`] | [`NSApplicationSupportDirectory`] (`~/Library/Application Support`) |
    /// | [`state_home`] | [`NSApplicationSupportDirectory`] (`~/Library/Application Support`) |
    ///
    /// 注意，Application Support 目录被用作 config、
    /// data 和 state 目录。多个用户目录总是有可能
    /// 被配置成同一个路径，而这是 Apple 平台上常见的
    /// 配置，所以不要
    /// 假定不同用户目录中的文件不可能互为别名，就更加重要了。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果无法确定[用户主目录](env::home_dir)，就会返回错误。
    //  Errors due to the underlying sysdir(3) API should never occur, as
    //  - the user domain only has one directory for each search path;
    //  - the user domain always returns subdirectory paths of `~`; and
    //  - the username and OS defined path segments are always valid UTF-8.
    ///
    /// # <a id="implementation-specific-behavior"></a>实现特有的行为
    ///
    /// 使用 `libSystem` 中的 `sysdir(3)` API 来发现标准的
    /// 用户目录。
    ///
    /// 这个行为将来可能会改变。我们明确保留
    /// 去做的一种改变是：加载这个列表中目前没有的
    /// 其他常用目录。
    ///
    /// [`cache_home`]: HomeDirs::cache_home
    /// [`config_home`]: HomeDirs::config_home
    /// [`data_home`]: HomeDirs::data_home
    /// [`state_home`]: HomeDirs::state_home
    ///
    /// [`NSSearchPathDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory?language=objc
    /// [`NSCachesDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/cachesdirectory?language=objc
    /// [`NSApplicationSupportDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/applicationsupportdirectory?language=objc
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    fn sysdir() -> io::Result<Self>;
}

/// 对 [`fs::MediaDirs`](MediaDirs) 的 Darwin 特有扩展。
#[unstable(feature = "fs_media_dirs", issue = "162083")]
pub impl(self) trait MediaDirsExt: Sized {
    /// 加载当前用户的标准用户目录路径。
    ///
    /// 不保证产生的目录路径就是这些目录的规范
    /// 路径；只要目录在那里可以访问，它们允许是被沙盒重定向的
    /// 路径。
    ///
    /// 加载的常用目录有：
    ///
    /// | `MediaDirs` | [`NSSearchPathDirectory`] |
    /// | ---------- | ----------------------- |
    /// | [`desktop`] | [`NSDesktopDirectory`] (`~/Desktop`) |
    /// | [`documents`] | [`NSDocumentDirectory`] (`~/Documents`) |
    /// | [`downloads`] | [`NSDownloadsDirectory`] (`~/Downloads`) |
    /// | [`music`] | [`NSMusicDirectory`] (`~/Music`) |
    /// | [`pictures`] | [`NSPicturesDirectory`] (`~/Pictures`) |
    /// | [`videos`] | [`NSMoviesDirectory`] (`~/Movies`) |
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果无法确定[用户主目录](env::home_dir)，就会返回错误。
    //  Errors due to the underlying sysdir(3) API should never occur, as
    //  - the user domain only has one directory for each search path;
    //  - the user domain always returns subdirectory paths of `~`;
    //  - the username plus OS defined path segments cannot exceed PATH_MAX; and
    //  - the username and OS defined path segments are always valid UTF-8.
    ///
    /// # <a id="implementation-specific-behavior"></a>实现特有的行为
    ///
    /// 使用 `libSystem` 中的 `sysdir(3)` API 来发现标准的
    /// 用户目录。
    ///
    /// 这个行为将来可能会改变。我们明确保留
    /// 去做的一种改变是：加载这个列表中目前没有的
    /// 其他常用目录。
    ///
    /// [`desktop`]: MediaDirs::desktop
    /// [`documents`]: MediaDirs::documents
    /// [`downloads`]: MediaDirs::downloads
    /// [`music`]: MediaDirs::music
    /// [`pictures`]: MediaDirs::pictures
    /// [`videos`]: MediaDirs::videos
    ///
    /// [`NSSearchPathDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory?language=objc
    /// [`NSDesktopDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/desktopdirectory?language=objc
    /// [`NSDocumentDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/documentdirectory?language=objc
    /// [`NSDownloadsDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/downloadsdirectory?language=objc
    /// [`NSMusicDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/musicdirectory?language=objc
    /// [`NSPicturesDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/picturesdirectory?language=objc
    /// [`NSMoviesDirectory`]: https://developer.apple.com/documentation/foundation/filemanager/searchpathdirectory/moviesdirectory?language=objc
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    fn sysdir() -> io::Result<Self>;
}

fn user_home() -> io::Result<PathBuf> {
    env::home_dir()
        .filter(|p| p.is_absolute())
        .ok_or(const_error!(ErrorKind::InvalidData, "home path not absolute"))
}

#[unstable(feature = "fs_home_dirs", issue = "162082")]
#[cfg(target_vendor = "apple")]
impl HomeDirsExt for HomeDirs {
    fn sysdir() -> io::Result<Self> {
        use libc::sysdir_search_path_directory_t::*;

        let mut dirs = HomeDirs::empty();
        let home = user_home()?;

        let caches = sys::get_user_dir(&home, SYSDIR_DIRECTORY_CACHES)?;
        let application_support = sys::get_user_dir(&home, SYSDIR_DIRECTORY_APPLICATION_SUPPORT)?;

        dirs.cache = caches;
        // Apple puts config/data/state all in Application Support
        dirs.config = application_support.clone();
        dirs.data = application_support.clone();
        dirs.state = application_support;

        Ok(dirs)
    }
}

#[unstable(feature = "fs_media_dirs", issue = "162083")]
#[cfg(target_vendor = "apple")]
impl MediaDirsExt for MediaDirs {
    fn sysdir() -> io::Result<Self> {
        use libc::sysdir_search_path_directory_t::*;

        let mut dirs = MediaDirs::empty();
        let home = user_home()?;

        let desktop = sys::get_user_dir(&home, SYSDIR_DIRECTORY_DESKTOP)?;
        let documents = sys::get_user_dir(&home, SYSDIR_DIRECTORY_DOCUMENT)?;
        let downloads = sys::get_user_dir(&home, SYSDIR_DIRECTORY_DOWNLOADS)?;
        let movies = sys::get_user_dir(&home, SYSDIR_DIRECTORY_MOVIES)?;
        let music = sys::get_user_dir(&home, SYSDIR_DIRECTORY_MUSIC)?;
        let pictures = sys::get_user_dir(&home, SYSDIR_DIRECTORY_PICTURES)?;

        dirs.desktop = desktop;
        dirs.documents = documents;
        dirs.downloads = downloads;
        dirs.music = music;
        dirs.pictures = pictures;
        dirs.videos = movies;

        Ok(dirs)
    }
}

/// 对 sysdir(3) API 的更安全的封装
#[cfg(target_vendor = "apple")]
mod sys {
    use crate::ffi::{CStr, c_char};
    use crate::io::{self, ErrorKind, const_error};
    use crate::path::{Path, PathBuf};

    /// 使用 `sysdir(3)` 获取某个系统目录的路径。
    pub fn get_user_dir(
        home: &Path,
        kind: libc::sysdir_search_path_directory_t,
    ) -> io::Result<Option<PathBuf>> {
        use libc::sysdir_search_path_domain_mask_t::SYSDIR_DOMAIN_MASK_USER;

        // SAFETY: SYSDIR_DOMAIN_MASK_USER < SYSDIR_DOMAIN_MASK_ALL
        let mut iter = unsafe { Iter::new(home, kind, SYSDIR_DOMAIN_MASK_USER) };
        let Some(path) = iter.next() else {
            return Ok(None);
        };
        let path = path?;

        if iter.next().is_some() {
            // more than one path returned (shouldn't happen for SYSDIR_DOMAIN_MASK_USER)
            return Err(const_error!(
                ErrorKind::InvalidData,
                "multiple paths returned for standard user directory",
            ));
        }

        Ok(Some(path))
    }

    struct Iter<'a> {
        home: &'a Path,
        state: libc::sysdir_search_path_enumeration_state,
    }

    impl Drop for Iter<'_> {
        fn drop(&mut self) {
            for _ in self {}
        }
    }

    impl<'a> Iter<'a> {
        // SAFETY: `mask` must be <= `SYSDIR_DOMAIN_MASK_ALL`
        pub unsafe fn new(
            home: &'a Path,
            kind: libc::sysdir_search_path_directory_t,
            mask: libc::sysdir_search_path_domain_mask_t,
        ) -> Self {
            // SAFETY: forwarded to the caller
            let state = unsafe { libc::sysdir_start_search_path_enumeration(kind, mask) };
            Self { home, state }
        }
    }

    impl Iterator for Iter<'_> {
        type Item = io::Result<PathBuf>;

        fn next(&mut self) -> Option<io::Result<PathBuf>> {
            let mut buf = [0u8; libc::PATH_MAX as usize];
            if self.state != 0 {
                // SAFETY: `self.state` is nonzero and comes from prior sysdir_{start|get_next}_search_path_enumeration call
                // SAFETY: sysdir_get_next_search_path_enumeration will write at most `PATH_MAX` bytes to `path`
                self.state = unsafe {
                    libc::sysdir_get_next_search_path_enumeration(
                        self.state,
                        buf.as_mut_ptr() as *mut c_char,
                    )
                };
            }

            if self.state == 0 {
                // exhausted
                return None;
            }

            let Ok(path) = CStr::from_bytes_until_nul(&buf) else {
                // should be impossible given home-relative paths, but be defensive
                return Some(Err(const_error!(
                    ErrorKind::InvalidData,
                    "standard user directory path too long",
                )));
            };

            let Ok(path) = path.to_str() else {
                // should be impossible on a working system, but be defensive
                return Some(Err(const_error!(
                    ErrorKind::InvalidData,
                    "standard user directory path not valid UTF-8",
                )));
            };

            // expand `~` shorthand
            Some(match path {
                "~" => Ok(self.home.into()),
                _ if path.starts_with("~/") => Ok(self.home.join(&path[2..])),
                _ if path.starts_with("~") => Err(const_error!(
                    ErrorKind::InvalidData,
                    "standard user directory relative to different user",
                )),
                _ => {
                    let path = PathBuf::from(path);
                    if path.is_relative() {
                        Err(const_error!(
                            ErrorKind::InvalidData,
                            "standard user directory path not absolute",
                        ))
                    } else {
                        Ok(path)
                    }
                }
            })
        }
    }
}

#[cfg(test)]
#[cfg(target_vendor = "apple")]
#[cfg(not(skip_unsupported_miri_tests))] // macOS sysdir APIs are not supported in Miri
mod tests {
    use super::*;

    #[test]
    fn can_fetch_sysdir_paths() {
        let dirs = HomeDirs::sysdir().unwrap();
        assert!(dirs.cache_home().is_some());
        assert!(dirs.config_home().is_some());
        assert!(dirs.data_home().is_some());
        assert!(dirs.state_home().is_some());

        let dirs = MediaDirs::sysdir().unwrap();
        assert!(dirs.desktop().is_some());
        assert!(dirs.documents().is_some());
        assert!(dirs.downloads().is_some());
        assert!(dirs.music().is_some());
        assert!(dirs.pictures().is_some());
        assert!(dirs.videos().is_some());
    }
}
