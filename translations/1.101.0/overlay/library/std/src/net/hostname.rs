use crate::ffi::OsString;

/// 返回系统的主机名。
///
/// 在平台特有的错误情况下，这可能会返回错误；
/// 例如 uefi 和 wasm，它们不支持
/// 主机名。
///
/// # <a id="underlying-system-calls"></a>底层使用的系统调用
///
/// | 平台         | 系统调用                                                                                               |
/// |--------------|---------------------------------------------------------------------------------------------------------|
/// | UNIX         | [`gethostname`](https://www.man7.org/linux/man-pages/man2/gethostname.2.html)                           |
/// | Windows (8+) | [`GetHostNameW`](https://learn.microsoft.com/en-us/windows/win32/api/winsock2/nf-winsock2-gethostnamew) |
///
/// 注意，平台特有的行为[将来可能会变][changes]。
///
/// [changes]: crate::io#platform-specific-behavior
#[unstable(feature = "gethostname", issue = "135142")]
pub fn hostname() -> crate::io::Result<OsString> {
    crate::sys::net::hostname()
}
