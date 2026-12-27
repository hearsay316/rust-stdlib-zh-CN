//! 对 [`std::ffi`] 模块中基本类型的 Motor OS 特有扩展。
#![unstable(feature = "motor_ext", issue = "147456")]

use crate::ffi::{OsStr, OsString};
use crate::sys::{AsInner, IntoInner};

/// 对 [`OsString`] 的 Motor OS 特有扩展。
pub impl(self) trait OsStringExt {
    /// 返回这个 [`OsString`] 底层的 UTF-8 字符串。
    ///
    /// Motor OS 上的操作系统字符串保证是 UTF-8 的，所以就是普通字符串。
    fn into_string(self) -> String;
}

impl OsStringExt for OsString {
    #[inline]
    fn into_string(self) -> String {
        self.into_inner().inner
    }
}

/// 对 [`OsString`] 的 Motor OS 特有扩展。
pub impl(self) trait OsStrExt {
    /// 获取 [`OsStr`] 切片底层的 UTF-8 字符串视图。
    ///
    /// Motor OS 上的操作系统字符串保证是 UTF-8 的，所以就是普通字符串。
    fn as_str(&self) -> &str;
}

impl OsStrExt for OsStr {
    #[inline]
    fn as_str(&self) -> &str {
        &self.as_inner().inner
    }
}
