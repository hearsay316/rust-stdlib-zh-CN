//! 对 [`std::ffi`] 模块中基本类型的 Windows 特有扩展。
//!
//! # <a id="overview"></a>概述
//!
//! 由于历史原因，Windows API 对字符串使用的是一种
//! 可能格式错误的 UTF-16 编码。具体来说，Windows 字符串中的 16 位
//! 码元可能包含[没有配对在一起的孤立代理码
//! 点][ill-formed-utf-16]。
//! Unicode 标准要求代理码点（U+D800 到
//! U+DFFF 范围内的那些）总是*成对出现*，因为在 UTF-16
//! 编码中，一个*代理码元对*被用来编码单个
//! 字符。为了和那些不强制
//! 这种配对的代码兼容，Windows 也不强制它们。
//!
//! 虽然并不总是能把这样的字符串无损地转换成
//! 一个有效的 UTF-16 字符串（甚至 UTF-8），但人们常常希望能够
//! 让这样的字符串在 Windows API 之间
//! 无损地往返。例如，某些 Rust 代码可能在把一些
//! Windows API“桥接”在一起，只是在这些 API 之间传递 `WCHAR` 字符串，
//! 从不真正查看字符串的内容。
//!
//! 如果 Rust 代码*确实*需要查看这些字符串，它
//! 可以把它们转换成有效的 UTF-8（可能是有损的），做法是把
//! 无效的序列换成 [`U+FFFD REPLACEMENT CHARACTER`][U+FFFD]，这也是
//! 其他处理字符串
//! 编码的 Rust API 中惯常的做法。
//!
//! # <a id="osstringext-and-osstrext"></a>`OsStringExt` 和 `OsStrExt`
//!
//! [`OsString`] 是 Rust 中对拥有的字符串的包装，采用的是操作系统
//! 首选的表示形式。在 Windows 上，
//! 这个结构体增加了
//! [`OsStringExt`] trait 的一个实现，它有一个 [`OsStringExt::from_wide`] 方法。这
//! 让你能用一个 `&[u16]` 切片创建一个 [`OsString`]；这个切片
//! 大概是从某个 `WCHAR` Windows API 那里得到的。
//!
//! 类似地，[`OsStr`] 是 Rust 中对借用的字符串的包装，采用的是
//! 操作系统首选的表示形式。在 Windows 上，
//! [`OsStrExt`] trait 提供了 [`OsStrExt::encode_wide`] 方法，它
//! 输出一个 [`EncodeWide`] 迭代器。你可以把它 [`collect`]
//! 成一个迭代器，例如为了得到一个 `Vec<u16>`；之后你可以得到一个
//! 指向这个向量内容的指针，并把它传给 Windows API。
//!
//! 这些 trait 和 [`OsString`]、[`OsStr`] 一起
//! 协同工作，使得字符串可以**往返**于
//! Windows 和 Rust 之间而不丢失数据，即使这些字符串是
//! 格式错误的 UTF-16。
//!
//! [ill-formed-utf-16]: https://simonsapin.github.io/wtf-8/#ill-formed-utf-16
//! [`collect`]: crate::iter::Iterator::collect
//! [U+FFFD]: char::REPLACEMENT_CHARACTER
//! [`std::ffi`]: crate::ffi

#![stable(feature = "rust1", since = "1.0.0")]

use alloc::wtf8::Wtf8Buf;

use crate::ffi::{OsStr, OsString};
use crate::fmt;
use crate::iter::FusedIterator;
use crate::macros::rustdoc_skip_body;
use crate::sys::os_str::Buf;
use crate::sys::{AsInner, FromInner};

/// 对 [`OsString`] 的 Windows 特有扩展。
#[stable(feature = "rust1", since = "1.0.0")]
pub impl(self) trait OsStringExt {
    /// 用一个可能格式错误的 UTF-16 切片创建一个 `OsString`，这个切片由
    /// 16 位码元组成。
    ///
    /// 这是无损的：对得到的字符串调用 [`OsStrExt::encode_wide`]
    /// 总是会返回原来的码元。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// use std::ffi::OsString;
    /// use std::os::windows::prelude::*;
    ///
    /// // UTF-16 encoding for "Unicode".
    /// let source = [0x0055, 0x006E, 0x0069, 0x0063, 0x006F, 0x0064, 0x0065];
    ///
    /// let string = OsString::from_wide(&source[..]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn from_wide(wide: &[u16]) -> Self;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl OsStringExt for OsString {
    #[rustdoc_skip_body]
    fn from_wide(wide: &[u16]) -> OsString {
        FromInner::from_inner(Buf { inner: Wtf8Buf::from_wide(wide) })
    }
}

/// 对 [`OsStr`] 的 Windows 特有扩展。
#[stable(feature = "rust1", since = "1.0.0")]
pub impl(self) trait OsStrExt {
    /// 把一个 `OsStr` 重新编码为宽字符序列，也就是可能
    /// 格式错误的 UTF-16。
    ///
    /// 这是无损的：先对结果调用 [`OsStringExt::from_wide`]，
    /// 再调用 `encode_wide`，会得到原来的码元。
    /// 注意，这个编码不会添加结尾的空终止符。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// use std::ffi::OsString;
    /// use std::os::windows::prelude::*;
    ///
    /// // UTF-16 encoding for "Unicode".
    /// let source = [0x0055, 0x006E, 0x0069, 0x0063, 0x006F, 0x0064, 0x0065];
    ///
    /// let string = OsString::from_wide(&source[..]);
    ///
    /// let result: Vec<u16> = string.encode_wide().collect();
    /// assert_eq!(&source[..], &result[..]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn encode_wide(&self) -> EncodeWide<'_>;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl OsStrExt for OsStr {
    #[inline]
    #[rustdoc_skip_body]
    fn encode_wide(&self) -> EncodeWide<'_> {
        EncodeWide { inner: self.as_inner().inner.encode_wide() }
    }
}

/// 由 [`OsStrExt::encode_wide`] 返回的迭代器。
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Clone)]
pub struct EncodeWide<'a> {
    inner: alloc::wtf8::EncodeWide<'a>,
}
#[stable(feature = "encode_wide_debug", since = "1.91.0")]
impl fmt::Debug for EncodeWide<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, f)
    }
}
#[stable(feature = "rust1", since = "1.0.0")]
impl Iterator for EncodeWide<'_> {
    type Item = u16;

    #[inline]
    fn next(&mut self) -> Option<u16> {
        self.inner.next()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}
#[stable(feature = "encode_wide_fused_iterator", since = "1.62.0")]
impl FusedIterator for EncodeWide<'_> {}
