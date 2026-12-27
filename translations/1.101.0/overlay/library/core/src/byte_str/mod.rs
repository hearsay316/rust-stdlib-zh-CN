//! `ByteStr` 类型以及为它实现的各个 trait（特征，也就是规定一组方法的接口）。

mod traits;

#[unstable(feature = "byte_str_internals", issue = "none")]
pub use traits::{impl_partial_eq, impl_partial_eq_n, impl_partial_eq_ord};

use crate::borrow::{Borrow, BorrowMut};
use crate::fmt::{self, Alignment};
use crate::ops::{Deref, DerefMut, DerefPure};

/// 对 `&[u8]` 的一层包装，表示一段给人看的字符串，它通常（但并非总是）是
/// UTF-8 编码的。
///
/// 与 `&str` 不同，这个类型允许不是 UTF-8 的内容，所以它适合用来表示用户输入、
/// 非本平台的文件名（因为 `Path` 只支持本平台的文件名），以及其他一些需要
/// 把用户提供的任何数据原样来回传递的场合。
///
/// 如果你需要一个拥有所有权、可以增长的字节字符串缓冲区，请使用
/// [`ByteString`](../../std/byte_str/struct.ByteString.html)。
///
/// `ByteStr` 实现了 `Deref`，可以解引用为 `[u8]`，所以 `[u8]` 上能用的方法在
/// `ByteStr` 上也都能用。
///
/// # <a id="representation"></a>内存布局
///
/// `&ByteStr` 和 `&str` 的内存布局相同。也就是说，`&ByteStr` 是一个宽指针
/// （除了地址还带着额外信息的指针），它包含一个指向某些字节的指针和一个长度。
///
/// # <a id="trait-implementations-1"></a>trait 实现
///
/// `ByteStr` 类型有许多 trait 实现，其中特别定义了
/// `&ByteStr`、`&str` 和 `&[u8]` 之间的相等判断和大小比较，为的是方便使用。
///
/// `ByteStr` 的 `Debug` 实现会把它的字节显示成一个普通的字符串，其中无效的 UTF-8
/// 会显示成十六进制转义符（用十六进制数表示字节的写法）。
///
/// `Display` 实现的效果，就像是先把 `ByteStr` 有损转换（不保证保留全部原始内容）成
/// `str`，其中无效的 UTF-8 会显示成 Unicode 替换字符（�）。
#[unstable(feature = "byte_str", issue = "134915")]
#[rustc_has_incoherent_inherent_impls]
#[repr(transparent)]
#[doc(alias = "BStr")]
pub struct ByteStr(pub [u8]);

impl ByteStr {
    /// 用任何可以转换成字节切片的东西创建一个 `ByteStr` 切片。
    ///
    /// 这是一个零开销的转换。
    ///
    /// # <a id="example"></a>示例
    ///
    /// 你可以用字节数组、字节切片或字符串切片来创建 `ByteStr`：
    ///
    /// ```
    /// # #![feature(byte_str)]
    /// # use std::byte_str::ByteStr;
    /// let a = ByteStr::new(b"abc");
    /// let b = ByteStr::new(&b"abc"[..]);
    /// let c = ByteStr::new("abc");
    ///
    /// assert_eq!(a, b);
    /// assert_eq!(a, c);
    /// ```
    #[inline]
    #[unstable(feature = "byte_str", issue = "134915")]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    pub const fn new<B: ?Sized + [const] AsRef<[u8]>>(bytes: &B) -> &Self {
        ByteStr::from_bytes(bytes.as_ref())
    }

    /// 以 `&ByteStr` 的形式返回同一个字符串。
    ///
    /// 直接在 `&ByteStr` 上使用时，这个方法是多余的，但
    /// 它能帮助你对其他“容器”类型做解引用，
    /// 例如 `Box<ByteStr>` 或 `Arc<ByteStr>`。
    #[inline]
    // #[unstable(feature = "str_as_str", issue = "130366")]
    #[unstable(feature = "byte_str", issue = "134915")]
    pub const fn as_byte_str(&self) -> &ByteStr {
        self
    }

    /// 以 `&mut ByteStr` 的形式返回同一个字符串。
    ///
    /// 直接在 `&mut ByteStr` 上使用时，这个方法是多余的，但
    /// 它能帮助你对其他“容器”类型做解引用，
    /// 例如 `Box<ByteStr>` 或 `MutexGuard<ByteStr>`。
    #[inline]
    // #[unstable(feature = "str_as_str", issue = "130366")]
    #[unstable(feature = "byte_str", issue = "134915")]
    pub const fn as_mut_byte_str(&mut self) -> &mut ByteStr {
        self
    }

    #[doc(hidden)]
    #[unstable(feature = "byte_str_internals", issue = "none")]
    #[inline]
    #[rustc_const_unstable(feature = "byte_str_internals", issue = "none")]
    pub const fn from_bytes(slice: &[u8]) -> &Self {
        // SAFETY: `ByteStr` is a transparent wrapper around `[u8]`, so we can turn a reference to
        // the wrapped type into a reference to the wrapper type.
        unsafe { &*(slice as *const [u8] as *const Self) }
    }

    #[doc(hidden)]
    #[unstable(feature = "byte_str_internals", issue = "none")]
    #[inline]
    #[rustc_const_unstable(feature = "byte_str_internals", issue = "none")]
    pub const fn from_bytes_mut(slice: &mut [u8]) -> &mut Self {
        // SAFETY: `ByteStr` is a transparent wrapper around `[u8]`, so we can turn a reference to
        // the wrapped type into a reference to the wrapper type.
        unsafe { &mut *(slice as *mut [u8] as *mut Self) }
    }

    #[doc(hidden)]
    #[unstable(feature = "byte_str_internals", issue = "none")]
    #[inline]
    #[rustc_const_unstable(feature = "byte_str_internals", issue = "none")]
    pub const fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    #[doc(hidden)]
    #[unstable(feature = "byte_str_internals", issue = "none")]
    #[inline]
    #[rustc_const_unstable(feature = "byte_str_internals", issue = "none")]
    pub const fn as_bytes_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }
}

#[unstable(feature = "byte_str", issue = "134915")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl Deref for ByteStr {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        &self.0
    }
}

#[unstable(feature = "byte_str", issue = "134915")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl DerefMut for ByteStr {
    #[inline]
    fn deref_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }
}

#[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl DerefPure for ByteStr {}

#[unstable(feature = "byte_str", issue = "134915")]
impl fmt::Debug for ByteStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"")?;
        for chunk in self.utf8_chunks() {
            for c in chunk.valid().chars() {
                match c {
                    '\0' => write!(f, "\\0")?,
                    '\x01'..='\x7f' => write!(f, "{}", (c as u8).escape_ascii())?,
                    _ => write!(f, "{}", c.escape_debug())?,
                }
            }
            write!(f, "{}", chunk.invalid().escape_ascii())?;
        }
        write!(f, "\"")?;
        Ok(())
    }
}

#[unstable(feature = "byte_str_to_string", issue = "134915")]
impl fmt::Display for ByteStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fn emit(byte_str: &ByteStr, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            for chunk in byte_str.utf8_chunks() {
                f.write_str(chunk.valid())?;
                if !chunk.invalid().is_empty() {
                    f.write_str("\u{FFFD}")?;
                }
            }

            Ok(())
        }

        let requested_width = f.width().unwrap_or(0);
        if requested_width == 0 && f.precision().is_none() {
            // Avoid counting the characters if no truncation or padding was
            // requested.
            return emit(self, f);
        }

        let (truncated, actual_width) = match f.precision() {
            // The entire string is truncated away. Weird, but ok.
            Some(0) => (ByteStr::new(&[]), 0),
            // Advance through string until we run out of space.
            Some(precision) => {
                let mut remaining_width = precision;
                let mut chunks = self.utf8_chunks();
                let mut current_width = 0;
                let mut offset = 0;
                loop {
                    let Some(chunk) = chunks.next() else {
                        // We reached the end of the string without running out
                        // of space, so print the entire string.
                        break (self, current_width);
                    };

                    let mut chars = chunk.valid().char_indices();
                    let Err(remaining) = chars.advance_by(remaining_width) else {
                        // We've counted off `precision` characters, so truncate
                        // the string at the current offset.
                        break (&self[..offset + chars.offset()], precision);
                    };

                    offset += chunk.valid().len();
                    current_width += remaining_width - remaining.get();
                    remaining_width = remaining.get();

                    // `remaining_width` cannot be zero, there is still space
                    // remaining. So next, count the � character emitted for
                    // the invalid chunk (if it exists).
                    if !chunk.invalid().is_empty() {
                        offset += chunk.invalid().len();
                        current_width += 1;
                        remaining_width -= 1;

                        if remaining_width == 0 {
                            break (&self[..offset], precision);
                        }
                    }
                }
            }
            // The string shouldn't be truncated at all, so just count the number
            // of characters to calculate the padding.
            None => {
                let actual_width = self
                    .utf8_chunks()
                    .map(|chunk| {
                        chunk.valid().chars().count()
                            + if chunk.invalid().is_empty() { 0 } else { 1 }
                    })
                    .sum();
                (self, actual_width)
            }
        };

        // The width is originally stored as a 16-bit number, so this cannot fail.
        let padding = u16::try_from(requested_width.saturating_sub(actual_width)).unwrap();

        let post_padding = f.padding(padding, Alignment::Left)?;
        emit(truncated, f)?;
        post_padding.write(f)
    }
}

#[unstable(feature = "byte_str", issue = "134915")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl AsRef<[u8]> for ByteStr {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

#[unstable(feature = "byte_str", issue = "134915")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl AsRef<ByteStr> for ByteStr {
    #[inline]
    fn as_ref(&self) -> &ByteStr {
        self
    }
}

// `impl AsRef<ByteStr> for [u8]` omitted to avoid widespread inference failures

#[unstable(feature = "byte_str", issue = "134915")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl AsRef<ByteStr> for str {
    #[inline]
    fn as_ref(&self) -> &ByteStr {
        ByteStr::new(self)
    }
}

#[unstable(feature = "byte_str", issue = "134915")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl AsMut<[u8]> for ByteStr {
    #[inline]
    fn as_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }
}

// `impl AsMut<ByteStr> for [u8]` omitted to avoid widespread inference failures

// `impl Borrow<ByteStr> for [u8]` omitted to avoid widespread inference failures

// `impl Borrow<ByteStr> for str` omitted to avoid widespread inference failures

#[unstable(feature = "byte_str", issue = "134915")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl Borrow<[u8]> for ByteStr {
    #[inline]
    fn borrow(&self) -> &[u8] {
        &self.0
    }
}

// `impl BorrowMut<ByteStr> for [u8]` omitted to avoid widespread inference failures

#[unstable(feature = "byte_str", issue = "134915")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl BorrowMut<[u8]> for ByteStr {
    #[inline]
    fn borrow_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }
}

#[unstable(feature = "byte_str", issue = "134915")]
impl<'a> Default for &'a ByteStr {
    fn default() -> Self {
        ByteStr::from_bytes(b"")
    }
}

#[unstable(feature = "byte_str", issue = "134915")]
impl<'a> Default for &'a mut ByteStr {
    fn default() -> Self {
        ByteStr::from_bytes_mut(&mut [])
    }
}

// Omitted due to inference failures
//
// #[unstable(feature = "byte_str", issue = "134915")]
// impl<'a, const N: usize> From<&'a [u8; N]> for &'a ByteStr {
//     #[inline]
//     fn from(s: &'a [u8; N]) -> Self {
//         ByteStr::from_bytes(s)
//     }
// }
//
// #[unstable(feature = "byte_str", issue = "134915")]
// impl<'a> From<&'a [u8]> for &'a ByteStr {
//     #[inline]
//     fn from(s: &'a [u8]) -> Self {
//         ByteStr::from_bytes(s)
//     }
// }

// Omitted due to slice-from-array-issue-113238:
//
// #[unstable(feature = "byte_str", issue = "134915")]
// impl<'a> From<&'a ByteStr> for &'a [u8] {
//     #[inline]
//     fn from(s: &'a ByteStr) -> Self {
//         &s.0
//     }
// }
//
// #[unstable(feature = "byte_str", issue = "134915")]
// impl<'a> From<&'a mut ByteStr> for &'a mut [u8] {
//     #[inline]
//     fn from(s: &'a mut ByteStr) -> Self {
//         &mut s.0
//     }
// }

// Omitted due to inference failures
//
// #[unstable(feature = "byte_str", issue = "134915")]
// impl<'a> From<&'a str> for &'a ByteStr {
//     #[inline]
//     fn from(s: &'a str) -> Self {
//         ByteStr::from_bytes(s.as_bytes())
//     }
// }

#[unstable(feature = "byte_str", issue = "134915")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<'a> TryFrom<&'a ByteStr> for &'a str {
    type Error = crate::str::Utf8Error;

    #[inline]
    fn try_from(s: &'a ByteStr) -> Result<Self, Self::Error> {
        crate::str::from_utf8(&s.0)
    }
}

#[unstable(feature = "byte_str", issue = "134915")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<'a> TryFrom<&'a mut ByteStr> for &'a mut str {
    type Error = crate::str::Utf8Error;

    #[inline]
    fn try_from(s: &'a mut ByteStr) -> Result<Self, Self::Error> {
        crate::str::from_utf8_mut(&mut s.0)
    }
}
