//! 与 core 的 `wtf8` 模块相对应、但数据分配在堆上的版本。
#![unstable(
    feature = "wtf8_internals",
    issue = "none",
    reason = "this is internal code for representing OsStr on some platforms and not a public API"
)]
// rustdoc bug: doc(hidden) on the module won't stop types in the module from showing up in trait
// implementations, so, we'll have to add more doc(hidden)s anyway
#![doc(hidden)]

// Note: This module is also included in the alloctests crate using #[path] to
// run the tests. See the comment there for an explanation why this is the case.

#[cfg(test)]
mod tests;

use core::char::encode_utf8_raw;
use core::hash::{Hash, Hasher};
pub use core::wtf8::{CodePoint, Wtf8};
#[cfg(not(test))]
pub use core::wtf8::{EncodeWide, Wtf8CodePoints};
use core::{fmt, mem, ops, str};

use crate::borrow::{Cow, ToOwned};
use crate::boxed::Box;
use crate::collections::TryReserveError;
#[cfg(not(test))]
use crate::rc::Rc;
use crate::string::String;
#[cfg(all(not(test), target_has_atomic = "ptr"))]
use crate::sync::Arc;
use crate::vec::Vec;

/// 一个自己拥有数据、可以增长的字符串，内容是[格式正确（well-formed）的 WTF-8](https://wtf-8.codeberg.page/#well-formed)数据。
///
/// 和 `String` 类似，但还能额外包含代理码元（surrogate，UTF-16 中需要成对使用的特殊值），
/// 前提是它们没有组成代理对（surrogate pair）。
#[derive(Eq, PartialEq, Ord, PartialOrd, Clone)]
#[doc(hidden)]
pub struct Wtf8Buf {
    bytes: Vec<u8>,

    /// 我们是否确知 `bytes` 里存的是合法的 UTF-8 编码？有一种情况很容易
    /// 确认这一点：我们是由 `String` 或 `&str` 构造出来的。
    ///
    /// `bytes` 里也可能是合法的 UTF-8，但这个标记并没有被设置，比如我们在拼接多个
    /// `&Wtf8`，而其中的代理码元恰好配成了对的时候——因为我们不会费事去重新扫描整个
    /// 字符串。
    is_known_utf8: bool,
}

impl ops::Deref for Wtf8Buf {
    type Target = Wtf8;

    fn deref(&self) -> &Wtf8 {
        self.as_slice()
    }
}

impl ops::DerefMut for Wtf8Buf {
    fn deref_mut(&mut self) -> &mut Wtf8 {
        self.as_mut_slice()
    }
}

/// 把字符串格式化（按一定规则转成文字），两端加上双引号，其中的字符按照
/// [`char::escape_debug`] 的规则转义，没有配对的代理码元则写成 `\u{xxxx}`，
/// 其中每个 `x` 都是一个十六进制数字。
///
/// 例如，码元（code unit，编码的基本单位）[U+0061, U+D800, U+000A] 会被格式化成
/// `"a\u{D800}\n"`。
impl fmt::Debug for Wtf8Buf {
    #[inline]
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, formatter)
    }
}

/// 格式化这个字符串，并把其中没有配对的代理码元替换为替换字符，即
/// U+FFFD。
impl fmt::Display for Wtf8Buf {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(s) = self.as_known_utf8() {
            fmt::Display::fmt(s, formatter)
        } else {
            fmt::Display::fmt(&**self, formatter)
        }
    }
}

#[cfg_attr(test, allow(dead_code))]
impl Wtf8Buf {
    /// 创建一个新的空 WTF-8 字符串。
    #[inline]
    pub fn new() -> Wtf8Buf {
        Wtf8Buf { bytes: Vec::new(), is_known_utf8: true }
    }

    /// 创建一个新的空 WTF-8 字符串，并预先分配好 `capacity` 字节的容量。
    #[inline]
    pub fn with_capacity(capacity: usize) -> Wtf8Buf {
        Wtf8Buf { bytes: Vec::with_capacity(capacity), is_known_utf8: true }
    }

    /// 用一个装着 WTF-8 字节的向量（Vec）创建一个 WTF-8 字符串。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `value` 必须包含[格式正确（well-formed）的 WTF-8](https://wtf-8.codeberg.page/#well-formed)。
    #[inline]
    pub unsafe fn from_bytes_unchecked(value: Vec<u8>) -> Wtf8Buf {
        Wtf8Buf { bytes: value, is_known_utf8: false }
    }

    /// 用一个 UTF-8 的 `String` 创建一个 WTF-8 字符串。
    ///
    /// 这会取得 `String` 的所有权（负责管理它的资格），不会复制数据。
    ///
    /// 因为 WTF-8 是 UTF-8 的超集，所以这总是能成功。
    #[inline]
    pub const fn from_string(string: String) -> Wtf8Buf {
        Wtf8Buf { bytes: string.into_bytes(), is_known_utf8: true }
    }

    /// 用一个 UTF-8 的 `&str` 切片创建一个 WTF-8 字符串。
    ///
    /// 这会复制切片的内容。
    ///
    /// 因为 WTF-8 是 UTF-8 的超集，所以这总是能成功。
    #[inline]
    pub fn from_str(s: &str) -> Wtf8Buf {
        Wtf8Buf { bytes: s.as_bytes().to_vec(), is_known_utf8: true }
    }

    pub fn clear(&mut self) {
        self.bytes.clear();
        self.is_known_utf8 = true;
    }

    /// 用一个 UTF-16 切片创建一个 WTF-8 字符串，切片由 16 位的码元（code unit，编码的基本单位）组成，而且可能格式不正确。
    ///
    /// 这个转换不会丢失信息：对得到的字符串调用 `.encode_wide()`，
    /// 得到的总是原来的码元。
    pub fn from_wide(v: &[u16]) -> Wtf8Buf {
        let mut string = Wtf8Buf::with_capacity(v.len());
        for item in char::decode_utf16(v.iter().cloned()) {
            match item {
                Ok(ch) => string.push_char(ch),
                Err(surrogate) => {
                    let surrogate = surrogate.unpaired_surrogate();
                    // SAFETY: Surrogates are known to be in the code point range.
                    let code_point = unsafe { CodePoint::from_u32_unchecked(surrogate as u32) };
                    // The string will now contain an unpaired surrogate.
                    string.is_known_utf8 = false;
                    // SAFETY: `decode_utf16` reports only unpaired surrogates here,
                    // so this code point cannot form a surrogate pair with the
                    // preceding and succeeding contents. The existing buffer is
                    // well-formed WTF-8, and appending this encoded surrogate
                    // preserves that invariant.
                    unsafe {
                        string.push_code_point_unchecked(code_point);
                    }
                }
            }
        }
        string
    }

    /// 把给定的 `char` 追加到这个字符串的末尾。
    /// 这里**不**包括 WTF-8 拼接检查，也不包括 `is_known_utf8` 检查。
    /// 照搬自 String::push。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `self` 必须包含[格式正确（well-formed）的 WTF-8](https://wtf-8.codeberg.page/#well-formed)，
    /// 而且追加 `code_point` 之后，这个条件必须依然成立。特别是，
    /// 如果 `self` 以前导代理码元（leading surrogate，代理对里的前一半）结尾，那么 `code_point` 就不能是后尾代理码元（trailing surrogate，代理对里的后一半）。
    ///
    /// 如果 `self.is_known_utf8` 为 true，那么 `code_point` 就不能是代理码元。
    unsafe fn push_code_point_unchecked(&mut self, code_point: CodePoint) {
        let mut bytes = [0; char::MAX_LEN_UTF8];
        let bytes = encode_utf8_raw(code_point.to_u32(), &mut bytes);
        self.bytes.extend_from_slice(bytes)
    }

    #[inline]
    pub fn as_slice(&self) -> &Wtf8 {
        // SAFETY: `self` maintains `bytes` as well-formed WTF-8.
        unsafe { Wtf8::from_bytes_unchecked(&self.bytes) }
    }

    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut Wtf8 {
        // SAFETY: `self` maintains `bytes` as well-formed WTF-8.
        unsafe { Wtf8::from_mut_bytes_unchecked(&mut self.bytes) }
    }

    /// 如果这个字符串是由合法的 UTF-8 创建的，就不做校验，直接把它
    /// 转换成 UTF-8。
    #[inline]
    fn as_known_utf8(&self) -> Option<&str> {
        if self.is_known_utf8 {
            // SAFETY: The buffer is known to be valid UTF-8.
            Some(unsafe { str::from_utf8_unchecked(self.as_bytes()) })
        } else {
            None
        }
    }

    /// 预留容量，至少能再插入 `additional` 个字节，这些字节会插入到给定的
    /// `Wtf8Buf` 中。
    /// 这个集合可能会多预留一些空间，以避免频繁地重新分配内存。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新的容量超过了 `isize::MAX` 字节，就会 panic（程序报错并中止）。
    #[inline]
    pub fn reserve(&mut self, additional: usize) {
        self.bytes.reserve(additional)
    }

    /// 尝试预留容量，至少能再插入 `additional` 个字节，这些字节会
    /// 插入到给定的 `Wtf8Buf` 中。`Wtf8Buf` 可能会预留更多空间，
    /// 以避免频繁地重新分配内存。调用 `try_reserve` 之后，容量将会
    /// 大于或等于 `self.len() + additional`。如果
    /// 容量已经足够，这个方法就什么也不做。这个方法会保留原有的内容，
    /// 即使发生了错误也是如此。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果容量溢出（超出了能表示的最大值），或者分配器（负责申请内存的部件）报告失败，就会返回
    /// 一个错误。
    #[inline]
    pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
        self.bytes.try_reserve(additional)
    }

    #[inline]
    pub fn reserve_exact(&mut self, additional: usize) {
        self.bytes.reserve_exact(additional)
    }

    /// 尝试预留最小的容量，恰好能再多插入 `additional` 个
    /// 字节到给定的 `Wtf8Buf` 中。调用完
    /// `try_reserve_exact` 之后，容量将会大于或等于
    /// `self.len() + additional`，前提是它返回的是 `Ok(())`。
    /// 如果容量已经足够，就什么也不做。
    ///
    /// 注意，分配器给 `Wtf8Buf` 的空间可能比它
    /// 请求的要多。因此，不能指望容量恰好是
    /// 最低需要的大小。如果以后还会插入数据，建议改用 [`try_reserve`]。
    ///
    /// [`try_reserve`]: Wtf8Buf::try_reserve
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果容量溢出（超出了能表示的最大值），或者分配器（负责申请内存的部件）报告失败，就会返回
    /// 一个错误。
    #[inline]
    pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
        self.bytes.try_reserve_exact(additional)
    }

    #[inline]
    pub fn shrink_to_fit(&mut self) {
        self.bytes.shrink_to_fit()
    }

    #[inline]
    pub fn shrink_to(&mut self, min_capacity: usize) {
        self.bytes.shrink_to(min_capacity)
    }

    #[inline]
    pub fn leak<'a>(self) -> &'a mut Wtf8 {
        // SAFETY: `self` maintains `bytes` as well-formed WTF-8.
        unsafe { Wtf8::from_mut_bytes_unchecked(self.bytes.leak()) }
    }

    /// 返回这个字符串缓冲区在不重新分配内存的情况下能容纳的字节数。
    #[inline]
    pub fn capacity(&self) -> usize {
        self.bytes.capacity()
    }

    /// 把一个 UTF-8 切片追加到字符串末尾。
    #[inline]
    pub fn push_str(&mut self, other: &str) {
        self.bytes.extend_from_slice(other.as_bytes())
    }

    /// 把一个 WTF-8 切片追加到字符串末尾。
    ///
    /// 这个方法会把边界处（两段相接的地方）新配成对的代理码元，
    /// 替换成一个增补码点（supplementary code point，要用两个 UTF-16 码元才能表示的码点），
    /// 效果上就像拼接格式不正确的 UTF-16 字符串时会有的那样。
    #[inline]
    pub fn push_wtf8(&mut self, other: &Wtf8) {
        match ((*self).final_lead_surrogate(), other.initial_trail_surrogate()) {
            // Replace newly paired surrogates by a supplementary code point.
            (Some(lead), Some(trail)) => {
                let len_without_lead_surrogate = self.len() - 3;
                self.bytes.truncate(len_without_lead_surrogate);
                let other_without_trail_surrogate = &other.as_bytes()[3..];
                // 4 bytes for the supplementary code point
                self.bytes.reserve(4 + other_without_trail_surrogate.len());
                self.push_char(decode_surrogate_pair(lead, trail));
                self.bytes.extend_from_slice(other_without_trail_surrogate);
            }
            _ => {
                // If we'll be pushing a string containing a surrogate, we may
                // no longer have UTF-8.
                if self.is_known_utf8 && other.next_surrogate(0).is_some() {
                    self.is_known_utf8 = false;
                }

                self.bytes.extend_from_slice(other.as_bytes());
            }
        }
    }

    /// 把一个 Unicode 标量值（Unicode scalar value，可以粗略理解成 Unicode 给字符编的号）追加到字符串末尾。
    #[inline]
    pub fn push_char(&mut self, c: char) {
        // SAFETY: It's always safe to push a char.
        unsafe { self.push_code_point_unchecked(CodePoint::from_char(c)) }
    }

    /// 把一个码点（code point，一个字符的编码）追加到字符串末尾。
    ///
    /// 这个方法会把边界处（两段相接的地方）新配成对的代理码元，
    /// 替换成一个增补码点，
    /// 效果上就像拼接格式不正确的 UTF-16 字符串时会有的那样。
    #[inline]
    pub fn push(&mut self, code_point: CodePoint) {
        if let Some(trail) = code_point.to_trail_surrogate() {
            if let Some(lead) = (*self).final_lead_surrogate() {
                let len_without_lead_surrogate = self.len() - 3;
                self.bytes.truncate(len_without_lead_surrogate);
                self.push_char(decode_surrogate_pair(lead, trail));
                return;
            }

            // We're pushing a trailing surrogate.
            self.is_known_utf8 = false;
        } else if code_point.to_lead_surrogate().is_some() {
            // We're pushing a leading surrogate.
            self.is_known_utf8 = false;
        }

        // SAFETY: We have checked that no newly paired surrogates at the boundary.
        unsafe { self.push_code_point_unchecked(code_point) }
    }

    /// 把字符串截短到指定的长度。
    ///
    /// 如果 `new_len` 大于或等于字符串当前的长度，
    /// 这个操作不会有任何效果。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `new_len` 不在码点边界上（也就是切在了某个码点的中间），就会 panic（程序报错并中止）。
    #[inline]
    pub fn truncate(&mut self, new_len: usize) {
        if new_len >= self.len() {
            return;
        }
        assert!(self.is_code_point_boundary(new_len));
        self.bytes.truncate(new_len)
    }

    /// 消耗这个 WTF-8 字符串（调用后不能再用原来的字符串），并尝试把它转换成字节向量（Vec）。
    #[inline]
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// 消耗这个 WTF-8 字符串（调用后不能再用原来的字符串），并尝试把它转换成 UTF-8。
    ///
    /// 这不会复制数据。
    ///
    /// 如果内容不是格式正确（well-formed）的 UTF-8
    /// （也就是字符串里含有代理码元），
    /// 那么会改为返回原来的 WTF-8 字符串。
    pub fn into_string(self) -> Result<String, Wtf8Buf> {
        if self.is_known_utf8 || self.next_surrogate(0).is_none() {
            // SAFETY: We have checked that `self.bytes` contains valid UTF-8.
            Ok(unsafe { String::from_utf8_unchecked(self.bytes) })
        } else {
            Err(self)
        }
    }

    /// 消耗这个 WTF-8 字符串（调用后不能再用原来的字符串），并把它有损地（lossily，可能丢失部分信息）转换成 UTF-8。
    ///
    /// 这不会复制数据（不过可能会就地改写其中的一部分）。
    ///
    /// 代理码元会被替换成 `"\u{FFFD}"`（替换字符“�”）
    pub fn into_string_lossy(mut self) -> String {
        if !self.is_known_utf8 {
            let mut pos = 0;
            while let Some((surrogate_pos, _)) = self.next_surrogate(pos) {
                pos = surrogate_pos + 3;
                // Surrogates and the replacement character are all 3 bytes, so
                // they can substituted in-place.
                self.bytes[surrogate_pos..pos].copy_from_slice("\u{FFFD}".as_bytes());
            }
        }
        // SAFETY: Now `self.bytes` contains valid UTF-8.
        unsafe { String::from_utf8_unchecked(self.bytes) }
    }

    /// 把这个 `Wtf8Buf` 转换成装在盒子里的 `Wtf8`。
    #[inline]
    pub fn into_box(self) -> Box<Wtf8> {
        // SAFETY: `Wtf8` is a transparent wrapper around `[u8]`, and
        // `self.bytes.into_boxed_slice()` returns a `Box<[u8]>`.
        // Therefore, transmuting `Box<[u8]>` to `Box<Wtf8>` is safe.
        unsafe { mem::transmute(self.bytes.into_boxed_slice()) }
    }

    /// 把 `Box<Wtf8>` 转换成 `Wtf8Buf`。
    pub fn from_box(boxed: Box<Wtf8>) -> Wtf8Buf {
        // SAFETY: `Wtf8` is a transparent wrapper around `[u8]`, and `boxed` is
        // a `Box<Wtf8>`. Therefore, transmuting `Box<Wtf8>` to `Box<[u8]>` is safe.
        let bytes: Box<[u8]> = unsafe { mem::transmute(boxed) };
        Wtf8Buf { bytes: bytes.into_vec(), is_known_utf8: false }
    }

    /// 为 core 的 `Vec::extend_from_slice` 提供底层支持。
    /// 这样做比让外层类型能
    /// 完全可变地访问内部的 `Vec` 更规矩。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `self` 和 `other` 都必须包含[格式正确（well-formed）的 WTF-8](https://wtf-8.codeberg.page/#well-formed)，
    /// 而且把 `other` 追加到 `self` 之后，这个条件必须依然成立。
    /// 特别是，`self` 不能以前导代理码元（leading surrogate，代理对里的前一半）结尾，
    /// 或者 `other` 不能以后尾代理码元（trailing surrogate，代理对里的后一半）开头。
    #[inline]
    pub unsafe fn extend_from_slice_unchecked(&mut self, other: &[u8]) {
        self.bytes.extend_from_slice(other);
        self.is_known_utf8 = false;
    }
}

/// 用一个产出码点的迭代器创建一个新的 WTF-8 字符串。
///
/// 这会把成对的代理码点替换成增补码点（supplementary code point，要用两个 UTF-16 码元才能表示的码点），
/// 效果上就像拼接格式不正确的 UTF-16 字符串时会有的那样。
impl FromIterator<CodePoint> for Wtf8Buf {
    fn from_iter<I: IntoIterator<Item = CodePoint>>(iter: I) -> Wtf8Buf {
        let mut string = Wtf8Buf::new();
        string.extend(iter);
        string
    }
}

/// 把迭代器产出的码点追加到字符串末尾。
///
/// 这会把成对的代理码点替换成增补码点，
/// 效果上就像拼接格式不正确的 UTF-16 字符串时会有的那样。
impl Extend<CodePoint> for Wtf8Buf {
    fn extend<I: IntoIterator<Item = CodePoint>>(&mut self, iter: I) {
        let iterator = iter.into_iter();
        let (low, _high) = iterator.size_hint();
        // Lower bound of one byte per code point (ASCII only)
        self.bytes.reserve(low);
        iterator.for_each(move |code_point| self.push(code_point));
    }

    #[inline]
    fn extend_one(&mut self, code_point: CodePoint) {
        self.push(code_point);
    }

    #[inline]
    fn extend_reserve(&mut self, additional: usize) {
        // Lower bound of one byte per code point (ASCII only)
        self.bytes.reserve(additional);
    }
}

/// 用一个借来的 `Wtf8` 创建一个自己拥有数据的 `Wtf8Buf`。
pub(super) fn to_owned(slice: &Wtf8) -> Wtf8Buf {
    Wtf8Buf { bytes: slice.as_bytes().to_vec(), is_known_utf8: false }
}

/// 把这个字符串有损地（可能丢失部分信息）转换成 UTF-8。
/// 如果内容是格式正确的 UTF-8，就返回一个 UTF-8 的 `&str` 切片。
///
/// 代理码元会被替换成 `"\u{FFFD}"`（替换字符“�”）。
///
/// 只有在必要的时候才会复制数据（也就是字符串里含有代理码元的时候）。
pub(super) fn to_string_lossy(slice: &Wtf8) -> Cow<'_, str> {
    let Some((surrogate_pos, _)) = slice.next_surrogate(0) else {
        // SAFETY: `next_surrogate` found no surrogate, so the well-formed WTF-8
        // bytes are valid UTF-8.
        return Cow::Borrowed(unsafe { str::from_utf8_unchecked(slice.as_bytes()) });
    };
    let wtf8_bytes = slice.as_bytes();
    let mut utf8_bytes = Vec::with_capacity(slice.len());
    utf8_bytes.extend_from_slice(&wtf8_bytes[..surrogate_pos]);
    utf8_bytes.extend_from_slice("\u{FFFD}".as_bytes());
    let mut pos = surrogate_pos + 3;
    loop {
        match slice.next_surrogate(pos) {
            Some((surrogate_pos, _)) => {
                utf8_bytes.extend_from_slice(&wtf8_bytes[pos..surrogate_pos]);
                utf8_bytes.extend_from_slice("\u{FFFD}".as_bytes());
                pos = surrogate_pos + 3;
            }
            None => {
                utf8_bytes.extend_from_slice(&wtf8_bytes[pos..]);
                // SAFETY: Every surrogate was replaced with `"\u{FFFD}"`,
                // and the remaining bytes are valid UTF-8, so `utf8_bytes` is valid UTF-8.
                return Cow::Owned(unsafe { String::from_utf8_unchecked(utf8_bytes) });
            }
        }
    }
}

#[inline]
pub(super) fn clone_into(slice: &Wtf8, buf: &mut Wtf8Buf) {
    buf.is_known_utf8 = false;
    slice.as_bytes().clone_into(&mut buf.bytes);
}

#[cfg(not(test))]
impl Wtf8 {
    #[rustc_allow_incoherent_impl]
    pub fn to_owned(&self) -> Wtf8Buf {
        to_owned(self)
    }

    #[rustc_allow_incoherent_impl]
    pub fn clone_into(&self, buf: &mut Wtf8Buf) {
        clone_into(self, buf)
    }

    #[rustc_allow_incoherent_impl]
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        to_string_lossy(self)
    }

    #[rustc_allow_incoherent_impl]
    pub fn into_box(&self) -> Box<Wtf8> {
        let boxed: Box<[u8]> = self.as_bytes().into();
        // SAFETY: `Wtf8` is a transparent wrapper around `[u8]`, and `boxed` is
        // a `Box<[u8]>`. Therefore, transmuting `Box<[u8]>` to `Box<Wtf8>` is safe.
        unsafe { mem::transmute(boxed) }
    }

    #[rustc_allow_incoherent_impl]
    pub fn empty_box() -> Box<Wtf8> {
        let boxed: Box<[u8]> = Default::default();
        // SAFETY: `Wtf8` is a transparent wrapper around `[u8]`, and `boxed` is
        // an empty `Box<[u8]>`. Therefore, transmuting it to `Box<Wtf8>` is safe.
        unsafe { mem::transmute(boxed) }
    }

    #[cfg(target_has_atomic = "ptr")]
    #[rustc_allow_incoherent_impl]
    pub fn into_arc(&self) -> Arc<Wtf8> {
        let arc: Arc<[u8]> = Arc::from(self.as_bytes());
        // SAFETY: `Wtf8` is a transparent wrapper around `[u8]`.
        unsafe { Arc::from_raw(Arc::into_raw(arc) as *const Wtf8) }
    }

    #[rustc_allow_incoherent_impl]
    pub fn into_rc(&self) -> Rc<Wtf8> {
        let rc: Rc<[u8]> = Rc::from(self.as_bytes());
        // SAFETY: `Wtf8` is a transparent wrapper around `[u8]`.
        unsafe { Rc::from_raw(Rc::into_raw(rc) as *const Wtf8) }
    }

    #[inline]
    #[rustc_allow_incoherent_impl]
    pub fn to_ascii_lowercase(&self) -> Wtf8Buf {
        Wtf8Buf { bytes: self.as_bytes().to_ascii_lowercase(), is_known_utf8: false }
    }

    #[inline]
    #[rustc_allow_incoherent_impl]
    pub fn to_ascii_uppercase(&self) -> Wtf8Buf {
        Wtf8Buf { bytes: self.as_bytes().to_ascii_uppercase(), is_known_utf8: false }
    }
}

#[inline]
fn decode_surrogate_pair(lead: u16, trail: u16) -> char {
    let code_point = 0x10000 + ((((lead - 0xD800) as u32) << 10) | (trail - 0xDC00) as u32);
    // SAFETY: The computed `code_point` is in 0x10000..=0x10FFFF and is not a surrogate.
    unsafe { char::from_u32_unchecked(code_point) }
}

impl Hash for Wtf8Buf {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write(&self.bytes);
        0xfeu8.hash(state)
    }
}
