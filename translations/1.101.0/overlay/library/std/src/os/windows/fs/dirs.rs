use crate::fs::{HomeDirs, MediaDirs};
use crate::io::{ErrorKind, const_error};
use crate::path::PathBuf;
use crate::{env, io};

/// 对 [`fs::HomeDirs`](HomeDirs) 的 Windows 特有扩展。
#[unstable(feature = "fs_home_dirs", issue = "162082")]
pub impl(self) trait HomeDirsExt: Sized {
    /// 从环境变量加载已知的用户文件夹路径。
    ///
    /// 加载的已知文件夹有：
    ///
    /// | `HomeDirs` | 环境变量 |
    /// | ---------- | -------------------- |
    /// | [`cache_home`] | `%LOCALAPPDATA%` (`%USERPROFILE%\AppData\Local`) |
    /// | [`config_home`] | `%APPDATA%` (`%USERPROFILE%\AppData\Roaming`) |
    /// | [`data_home`] | `%APPDATA%` (`%USERPROFILE%\AppData\Roaming`) |
    /// | [`state_home`] | `%LOCALAPPDATA%` (`%USERPROFILE%\AppData\Local`) |
    ///
    /// 注意，缓存/状态都放在 `AppData\Local` 里，而配置/数据
    /// 放在 `AppData\Roaming` 里。多个用户目录总是有可能
    /// 被配置成同一个路径，而这是 Windows 平台上常见的
    /// 配置，所以不要假定不同用户目录中的文件
    /// 不可能互为别名，就更加重要了。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `%APPDATA%` 或 `%LOCALAPPDATA%` 没有被设为绝对路径，就会返回错误。
    ///
    /// # <a id="implementation-specific-behavior"></a>实现特有的行为
    ///
    /// Windows 会保持这些环境变量更新，让它们包含
    /// 已配置的文件夹路径，但环境
    /// 变量有可能和底层系统不一致，例如当用户或
    /// 某个程序直接修改了环境，或者配置
    /// 在环境块从系统复制过来之后发生了改变。
    ///
    /// 和 [`known_folders`](Self::known_folders) 不同，这不需要
    /// `Shell32.dll`，因此不会带来链接
    /// 额外 DLL 的开销，那些 DLL 可能让 Windows 把这个应用程序当作
    /// 图形应用程序。
    ///
    /// 这个行为将来可能会改变。我们明确保留
    /// 去做的一种改变是：加载这个列表中目前没有的
    /// 其他常用目录。
    ///
    /// [`cache_home`]: HomeDirs::cache_home
    /// [`config_home`]: HomeDirs::config_home
    /// [`data_home`]: HomeDirs::data_home
    /// [`state_home`]: HomeDirs::state_home
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    fn appdata_env() -> io::Result<Self>;

    /// 使用 [已知文件夹][Known Folders] API 加载已知的用户文件夹路径。
    ///
    /// 加载的已知文件夹有：
    ///
    /// | `HomeDirs` | [`KNOWNFOLDERID`] |
    /// | ---------- | ----------------- |
    /// | [`cache_home`] | [`FOLDERID_LocalAppData`] (`%LOCALAPPDATA%`) |
    /// | [`config_home`] | [`FOLDERID_RoamingAppData`] (`%APPDATA%`) |
    /// | [`data_home`] | [`FOLDERID_RoamingAppData`] (`%APPDATA%`) |
    /// | [`state_home`] | [`FOLDERID_LocalAppData`] (`%LOCALAPPDATA%`) |
    ///
    /// 注意，缓存/状态都放在 LocalAppData 里，而配置/数据
    /// 放在 RoamingAppData 里。多个用户目录总是有可能
    /// 被配置成同一个路径，而这是 Windows 平台上常见的
    /// 配置，所以不要假定不同用户目录中的文件
    /// 不可能互为别名，就更加重要了。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果底层系统的发现 API 返回错误，就会返回错误。
    /// 没有配置路径不算错误，会得到一个
    /// `None` 值。
    ///
    /// # <a id="implementation-specific-behavior"></a>实现特有的行为
    ///
    /// 对当前用户，每个已知文件夹调用一次 [`SHGetKnownFolderPath`]。
    /// 如果文件夹不存在，不会创建它。
    ///
    /// 调用这个函数的线程上应该先初始化
    /// COM，否则它可能返回意外的错误。
    ///
    /// 这个行为将来可能会改变。我们明确保留
    /// 去做的一种改变是：加载这个列表中目前没有的
    /// 其他常用目录。
    ///
    /// [Known Folders]: https://learn.microsoft.com/en-us/windows/win32/shell/known-folders
    /// [`SHGetKnownFolderPath`]: https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shgetknownfolderpath
    /// [`KNOWNFOLDERID`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid
    /// [`FOLDERID_LocalAppData`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_localappdata
    /// [`FOLDERID_RoamingAppData`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_roamingappdata
    /// [`cache_home`]: HomeDirs::cache_home
    /// [`config_home`]: HomeDirs::config_home
    /// [`data_home`]: HomeDirs::data_home
    /// [`state_home`]: HomeDirs::state_home
    #[unstable(feature = "fs_home_dirs", issue = "162082")]
    fn known_folders() -> io::Result<Self>;
}

/// 对 [`fs::MediaDirs`](MediaDirs) 的 Windows 特有扩展。
#[unstable(feature = "fs_media_dirs", issue = "162083")]
pub impl(self) trait MediaDirsExt: Sized {
    /// 使用 [已知文件夹][Known Folders] API 加载已知的用户文件夹路径。
    ///
    /// 加载的已知文件夹有：
    ///
    /// | `MediaDirs` | [`KNOWNFOLDERID`] |
    /// | ---------- | ----------------- |
    /// | [`desktop`] | [`FOLDERID_Desktop`] (`%USERPROFILE%\Desktop`) |
    /// | [`documents`] | [`FOLDERID_Documents`] (`%USERPROFILE%\Documents`) |
    /// | [`downloads`] | [`FOLDERID_Downloads`] (`%USERPROFILE%\Downloads`) |
    /// | [`music`] | [`FOLDERID_Music`] (`%USERPROFILE%\Music`) |
    /// | [`pictures`] | [`FOLDERID_Pictures`] (`%USERPROFILE%\Pictures`) |
    /// | [`videos`] | [`FOLDERID_Videos`] (`%USERPROFILE%\Videos`) |
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果底层系统的发现 API 返回错误，就会返回错误。
    /// 没有配置路径不算错误，会得到一个
    /// `None` 值。
    ///
    /// # <a id="implementation-specific-behavior"></a>实现特有的行为
    ///
    /// 对当前用户，每个已知文件夹调用一次 [`SHGetKnownFolderPath`]。
    /// 如果文件夹不存在，不会创建它。
    ///
    /// 调用这个函数的线程上应该先初始化
    /// COM，否则它可能返回意外的错误。
    ///
    /// 这个行为将来可能会改变。我们明确保留
    /// 去做的一种改变是：加载这个列表中目前没有的
    /// 其他常用目录。
    ///
    /// [Known Folders]: https://learn.microsoft.com/en-us/windows/win32/shell/known-folders
    /// [`SHGetKnownFolderPath`]: https://learn.microsoft.com/en-us/windows/win32/api/shlobj_core/nf-shlobj_core-shgetknownfolderpath
    /// [`KNOWNFOLDERID`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid
    /// [`FOLDERID_Desktop`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_desktop
    /// [`FOLDERID_Documents`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_documents
    /// [`FOLDERID_Downloads`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_downloads
    /// [`FOLDERID_Music`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_music
    /// [`FOLDERID_Pictures`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_pictures
    /// [`FOLDERID_Videos`]: https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid#folderid_videos
    /// [`desktop`]: MediaDirs::desktop
    /// [`documents`]: MediaDirs::documents
    /// [`downloads`]: MediaDirs::downloads
    /// [`music`]: MediaDirs::music
    /// [`pictures`]: MediaDirs::pictures
    /// [`videos`]: MediaDirs::videos
    #[unstable(feature = "fs_media_dirs", issue = "162083")]
    fn known_folders() -> io::Result<Self>;
}

#[cfg(windows)]
#[unstable(feature = "fs_home_dirs", issue = "162082")]
impl HomeDirsExt for HomeDirs {
    fn appdata_env() -> io::Result<Self> {
        let roaming_app_data = env::var_os("APPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or(const_error!(ErrorKind::InvalidData, "non-absolute %APPDATA%"))?;
        let local_app_data = env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .ok_or(const_error!(ErrorKind::InvalidData, "non-absolute %LOCALAPPDATA%"))?;

        // AppData/Local -- system-local, doesn't make sense to sync to another
        // AppData/Roaming -- data that makes sense to sync across machines

        let mut dirs = HomeDirs::empty();

        dirs.cache = Some(local_app_data.clone());
        dirs.config = Some(roaming_app_data.clone());
        dirs.data = Some(roaming_app_data);
        dirs.state = Some(local_app_data);

        Ok(dirs)
    }

    fn known_folders() -> io::Result<Self> {
        use crate::sys::c;

        let local_app_data = sys::get_known_folder_path(&c::FOLDERID_LocalAppData)?;
        let roaming_app_data = sys::get_known_folder_path(&c::FOLDERID_RoamingAppData)?;

        // AppData/Local -- system-local, doesn't make sense to sync to another
        // AppData/Roaming -- data that makes sense to sync across machines

        let mut dirs = HomeDirs::empty();

        dirs.cache = local_app_data.clone();
        dirs.config = roaming_app_data.clone();
        dirs.data = roaming_app_data;
        dirs.state = local_app_data;

        Ok(dirs)
    }
}

#[cfg(windows)]
#[unstable(feature = "fs_media_dirs", issue = "162083")]
impl MediaDirsExt for MediaDirs {
    fn known_folders() -> io::Result<Self> {
        use crate::sys::c;

        let desktop = sys::get_known_folder_path(&c::FOLDERID_Desktop)?;
        let documents = sys::get_known_folder_path(&c::FOLDERID_Documents)?;
        let downloads = sys::get_known_folder_path(&c::FOLDERID_Downloads)?;
        let music = sys::get_known_folder_path(&c::FOLDERID_Music)?;
        let pictures = sys::get_known_folder_path(&c::FOLDERID_Pictures)?;
        let videos = sys::get_known_folder_path(&c::FOLDERID_Videos)?;

        let mut dirs = MediaDirs::empty();

        dirs.desktop = desktop;
        dirs.documents = documents;
        dirs.downloads = downloads;
        dirs.music = music;
        dirs.pictures = pictures;
        dirs.videos = videos;

        Ok(dirs)
    }
}

#[cfg(windows)]
mod sys {
    use crate::io::{self, ErrorKind, const_error};
    use crate::path::PathBuf;
    use crate::sys::{c, os2path};
    use crate::{ptr, slice};

    /// 从 Windows API 取回一个已知的文件夹路径。
    pub fn get_known_folder_path(id: &c::GUID) -> io::Result<Option<PathBuf>> {
        // Get the known folder path. hToken = NULL requests the current user
        // scope, and we set KF_FLAG_DONT_VERIFY because it's a bit faster and
        // we don't guarantee that the directories at the paths exist.
        let mut pszPath = ptr::null_mut();
        // SAFETY: rfid/ppszPath are valid pointers, flags are appropriate, and
        //   a NULL hToken is supported by SHGetKnownFolderPath.
        let hr = unsafe {
            c::SHGetKnownFolderPath(
                /* rfid */ id,
                /* dwFlags */ c::KF_FLAG_DONT_VERIFY as _,
                /* hToken */ ptr::null_mut(),
                /* ppszPath */ &mut pszPath,
            )
        };

        let result = match hr {
            c::S_OK => {
                // SAFETY: pszPath was populated by a successful call to SHGetKnownFolderPath
                //   and is valid up to and including its nul terminator
                let len = unsafe { c::lstrlenW(pszPath) };
                // SAFETY: *pszPath is valid up to and including its nul terminator
                Ok(Some(os2path(unsafe { slice::from_raw_parts(pszPath, len as usize) })))
            }
            c::E_FAIL => {
                // This known folder id exists but does not have a path
                if cfg!(debug_assertions) {
                    unreachable!("should not call get_known_folder_path on a virtual folder");
                } else {
                    Err(const_error!(
                        ErrorKind::InvalidInput,
                        "virtual known folders do not have paths"
                    ))
                }
            }
            c::E_INVALIDARG => {
                // This known folder id is not present on the system
                Ok(None)
            }
            _ => {
                // Miscellaneous error
                Err(io::Error::from_raw_os_error(hr))
            }
        };

        // SAFETY: The caller is responsible for freeing the path returned by
        //   SHGetKnownFolderPath by calling CoTaskMemFree, whether it
        //   succeeds or not.
        unsafe { c::CoTaskMemFree(pszPath.cast()) };

        result
    }
}

#[cfg(test)]
#[cfg(not(skip_unsupported_miri_tests))] // Windows known directory APIs are not supported in Miri
mod tests {
    use super::*;

    #[test]
    fn can_fetch_known_folder_paths() {
        let dirs = HomeDirs::known_folders().unwrap();
        assert!(dirs.cache_home().is_some());
        assert!(dirs.config_home().is_some());
        assert!(dirs.data_home().is_some());
        assert!(dirs.state_home().is_some());

        let dirs = MediaDirs::known_folders().unwrap();
        assert!(dirs.desktop().is_some());
        assert!(dirs.documents().is_some());
        assert!(dirs.downloads().is_some());
        assert!(dirs.music().is_some());
        assert!(dirs.pictures().is_some());
        assert!(dirs.videos().is_some());
    }
}
