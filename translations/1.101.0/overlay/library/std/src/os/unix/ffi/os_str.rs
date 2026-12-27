use crate::ffi::{OsStr, OsString};
use crate::macros::rustdoc_skip_body;
use crate::mem;
use crate::sys::os_str::Buf;
use crate::sys::{AsInner, FromInner, IntoInner};

// Note: this file is currently reused in other `std::os::{platform}::ffi` modules to reduce duplication.
// Keep this in mind when applying changes to this file that only apply to `unix`.

/// 对 [`OsString`] 的平台特有扩展。
#[stable(feature = "rust1", since = "1.0.0")]
pub impl(self) trait OsStringExt {
    /// 用一个字节向量创建一个 [`OsString`]。
    ///
    /// 示例请参阅模块文档。
    #[stable(feature = "rust1", since = "1.0.0")]
    fn from_vec(vec: Vec<u8>) -> Self;

    /// 返回这个 [`OsString`] 底层的字节向量。
    ///
    /// 示例请参阅模块文档。
    #[stable(feature = "rust1", since = "1.0.0")]
    fn into_vec(self) -> Vec<u8>;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl OsStringExt for OsString {
    #[inline]
    fn from_vec(vec: Vec<u8>) -> OsString {
        FromInner::from_inner(Buf { inner: vec })
    }
    #[inline]
    #[rustdoc_skip_body]
    fn into_vec(self) -> Vec<u8> {
        self.into_inner().inner
    }
}

/// 对 [`OsStr`] 的平台特有扩展。
#[stable(feature = "rust1", since = "1.0.0")]
pub impl(self) trait OsStrExt {
    #[stable(feature = "rust1", since = "1.0.0")]
    /// 用一个字节切片创建一个 [`OsStr`]。
    ///
    /// 示例请参阅模块文档。
    fn from_bytes(slice: &[u8]) -> &Self;

    /// 获取 [`OsStr`] 切片底层的字节视图。
    ///
    /// 示例请参阅模块文档。
    #[stable(feature = "rust1", since = "1.0.0")]
    fn as_bytes(&self) -> &[u8];
}

#[stable(feature = "rust1", since = "1.0.0")]
impl OsStrExt for OsStr {
    #[inline]
    fn from_bytes(slice: &[u8]) -> &OsStr {
        unsafe { mem::transmute(slice) }
    }
    #[inline]
    #[rustdoc_skip_body]
    fn as_bytes(&self) -> &[u8] {
        &self.as_inner().inner
    }
}
