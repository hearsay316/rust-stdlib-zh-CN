#![forbid(unsafe_op_in_unsafe_fn)]
use crate::ffi::OsStr;
use crate::io;
use crate::path::{Path, PathBuf, Prefix};
use crate::sys::pal::helpers;
use crate::sys::unsupported_err;

path_separator_bytes!(b'\\');

const FORWARD_SLASH: u8 = b'/';
const COLON: u8 = b':';

#[inline]
pub const fn is_verbatim_sep(b: u8) -> bool {
    is_sep_byte(b)
}

pub fn parse_prefix(_: &OsStr) -> Option<Prefix<'_>> {
    None
}

pub const HAS_PREFIXES: bool = true;

#[inline]
pub fn with_native_path<T>(path: &Path, f: &dyn Fn(&Path) -> io::Result<T>) -> io::Result<T> {
    let path = absolute(path)?;
    f(path.as_ref())
}

/// UEFI 路径可以有 4 种类型：
///
/// 1. 绝对 Shell 路径：使用 Shell 映射（例如 `FS0:`）。如果不存在 UEFI Shell，这种路径也就不存在。
///    可以通过 `:` 来识别它。
///    例如：FS0:\abc\run.efi
///
/// 2. 绝对设备路径：这正是我们想要的
///    可以通过 `/` 来识别它。
///    例如：PciRoot(0x0)/Pci(0x1,0x1)/Ata(Secondary,Slave,0x0)/\abc\run.efi
///
/// 3: 相对根路径（Relative root）：相对于当前卷的路径。
///    它以 `\` 开头。
///    例如：\abc\run.efi
///
/// 4: 相对路径
///    例如：run.efi
///
/// 这个算法大部分取自 edk2 的 UEFI Shell 实现，
/// 相当简单：按顺序检查路径属于哪一种类型。
///
/// 绝对 Shell 路径里的卷映射（不包括路径的其余部分）可以转换成设备
/// 路径协议（Device Path Protocol），方法是使用 `EFI_SHELL->GetDevicePathFromMap`。路径的其余部分（相对根
/// 路径），直接追加到剩下的路径后面就行了。
///
/// 对于相对根路径（Relative root），我们获取当前卷（它要么是 Shell 映射，要么是设备路径协议（Device Path Protocol
/// 的形式），再把它和相对根路径拼接起来。然后我们递归调用这个函数，来解析 Shell
/// 映射（如果存在的话）。
///
/// 对于相对路径（Relative），我们用当前工作目录来构造
/// 新路径，然后递归调用这个函数，来解析 Shell 映射（如果存在的话）。
///
/// 最后，我们得到的是第 2 种形式，也就是绝对设备路径（Absolute Device Path），它可以用于
/// 常规的 UEFI API，比如文件、进程等方面的 API。
/// 例如：PciRoot(0x0)/Pci(0x1,0x1)/Ata(Secondary,Slave,0x0)/\abc\run.efi
pub(crate) fn absolute(path: &Path) -> io::Result<PathBuf> {
    // Absolute Shell Path
    if path.as_os_str().as_encoded_bytes().contains(&COLON) {
        let mut path_components = path.components();
        // Since path is not empty, it has at least one Component
        let prefix = path_components.next().unwrap();

        let dev_path = helpers::get_device_path_from_map(prefix.as_ref())?;
        let mut dev_path_text = dev_path.to_text().map_err(|_| unsupported_err())?;

        // UEFI Shell does not seem to end device path with `/`
        if *dev_path_text.as_encoded_bytes().last().unwrap() != FORWARD_SLASH {
            dev_path_text.push("/");
        }

        let mut ans = PathBuf::from(dev_path_text);
        ans.push(path_components);

        return Ok(ans);
    }

    // Absolute Device Path
    if path.as_os_str().as_encoded_bytes().contains(&FORWARD_SLASH) {
        return Ok(path.to_path_buf());
    }

    // cur_dir() always returns something
    let cur_dir = crate::env::current_dir().unwrap();
    let mut path_components = path.components();

    // Relative Root
    if path_components.next().unwrap() == crate::path::Component::RootDir {
        let mut ans = PathBuf::new();
        ans.push(cur_dir.components().next().unwrap());
        ans.push(path_components);
        return absolute(&ans);
    }

    absolute(&cur_dir.join(path))
}

pub(crate) fn is_absolute(path: &Path) -> bool {
    let temp = path.as_os_str().as_encoded_bytes();
    temp.contains(&COLON) || temp.contains(&FORWARD_SLASH)
}
