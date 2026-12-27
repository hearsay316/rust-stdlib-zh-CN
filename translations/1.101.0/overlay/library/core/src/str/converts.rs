//! 从字节切片创建 `str` 的各种方式。

use super::Utf8Error;
use super::validations::run_utf8_validation;
use crate::{mem, ptr};

/// 把一个字节切片转换成一个字符串切片。
///
/// 这是 [`str::from_utf8`] 的别名。
///
/// 字符串切片（[`&str`]）由字节（[`u8`]）组成，字节切片
/// （[`&[u8]`][byteslice]）也由字节组成，所以这个函数是在
/// 两者之间转换。不过，并不是所有字节切片都是有效的字符串切片：[`&str`] 要求
/// 它是有效的 UTF-8。`from_utf8()` 会检查确保这些字节是有效的
/// UTF-8，然后再做转换。
///
/// [`&str`]: str
/// [byteslice]: slice
///
/// 如果你确定这个字节切片是有效的 UTF-8，并且不想
/// 承担有效性检查的开销，这个函数有一个不安全的版本
/// [`from_utf8_unchecked`]，它的行为相同，
/// 但跳过检查。
///
/// 如果你需要的是一个 `String` 而不是 `&str`，请考虑
/// [`String::from_utf8`][string]。
///
/// [string]: ../../std/string/struct.String.html#method.from_utf8
///
/// 由于你可以在栈上分配一个 `[u8; N]`，并且可以取得它的
/// 一个 [`&[u8]`][byteslice]，这个函数是得到一个
/// 栈上分配的字符串的一种办法。在下面的
/// 示例一节里就有这样一个例子。
///
/// [byteslice]: slice
///
/// # <a id="errors"></a>错误
///
/// 如果这个切片不是 UTF-8，就返回 `Err`，并附带一段说明，
/// 解释为什么提供的这个切片不是 UTF-8。
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// use std::str;
///
/// // some bytes, in a vector
/// let sparkle_heart = vec![240, 159, 146, 150];
///
/// // We can use the ? (try) operator to check if the bytes are valid
/// let sparkle_heart = str::from_utf8(&sparkle_heart)?;
///
/// assert_eq!("💖", sparkle_heart);
/// # Ok::<_, str::Utf8Error>(())
/// ```
///
/// 不正确的字节：
///
/// ```
/// use std::str;
///
/// // some invalid bytes, in a vector
/// let sparkle_heart = vec![0, 159, 146, 150];
///
/// assert!(str::from_utf8(&sparkle_heart).is_err());
/// ```
///
/// 关于可能返回的错误种类，更多细节请参阅 [`Utf8Error`] 的
/// 文档。
///
/// 一个“栈上分配的字符串”：
///
/// ```
/// use std::str;
///
/// // some bytes, in a stack-allocated array
/// let sparkle_heart = [240, 159, 146, 150];
///
/// // We know these bytes are valid, so just use `unwrap()`.
/// let sparkle_heart: &str = str::from_utf8(&sparkle_heart).unwrap();
///
/// assert_eq!("💖", sparkle_heart);
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_str_from_utf8_shared", since = "1.63.0")]
#[rustc_diagnostic_item = "str_from_utf8"]
pub const fn from_utf8(v: &[u8]) -> Result<&str, Utf8Error> {
    // FIXME(const-hack): This should use `?` again, once it's `const`
    match run_utf8_validation(v) {
        Ok(_) => {
            // SAFETY: validation succeeded.
            Ok(unsafe { from_utf8_unchecked(v) })
        }
        Err(err) => Err(err),
    }
}

/// 把一个可变字节切片转换成一个可变字符串切片。
///
/// 这是 [`str::from_utf8_mut`] 的别名。
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// use std::str;
///
/// // "Hello, Rust!" as a mutable vector
/// let mut hellorust = vec![72, 101, 108, 108, 111, 44, 32, 82, 117, 115, 116, 33];
///
/// // As we know these bytes are valid, we can use `unwrap()`
/// let outstr = str::from_utf8_mut(&mut hellorust).unwrap();
///
/// assert_eq!("Hello, Rust!", outstr);
/// ```
///
/// 不正确的字节：
///
/// ```
/// use std::str;
///
/// // Some invalid bytes in a mutable vector
/// let mut invalid = vec![128, 223];
///
/// assert!(str::from_utf8_mut(&mut invalid).is_err());
/// ```
/// 关于可能返回的错误种类，更多细节请参阅 [`Utf8Error`] 的
/// 文档。
#[stable(feature = "str_mut_extras", since = "1.20.0")]
#[rustc_const_stable(feature = "const_str_from_utf8", since = "1.87.0")]
#[rustc_diagnostic_item = "str_from_utf8_mut"]
pub const fn from_utf8_mut(v: &mut [u8]) -> Result<&mut str, Utf8Error> {
    // FIXME(const-hack): This should use `?` again, once it's `const`
    match run_utf8_validation(v) {
        Ok(_) => {
            // SAFETY: validation succeeded.
            Ok(unsafe { from_utf8_unchecked_mut(v) })
        }
        Err(err) => Err(err),
    }
}

/// 把一个字节切片转换成一个字符串切片，不检查
/// 这个字符串是否包含有效的 UTF-8。
///
/// 这是 [`str::from_utf8_unchecked`] 的别名。
///
/// 更多信息请参阅安全版本 [`from_utf8`]。
///
/// # <a id="safety"></a>安全要求
///
/// 传入的字节必须是有效的 UTF-8。
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// use std::str;
///
/// // some bytes, in a vector
/// let sparkle_heart = vec![240, 159, 146, 150];
///
/// let sparkle_heart = unsafe {
///     str::from_utf8_unchecked(&sparkle_heart)
/// };
///
/// assert_eq!("💖", sparkle_heart);
/// ```
#[inline]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_str_from_utf8_unchecked", since = "1.55.0")]
#[rustc_diagnostic_item = "str_from_utf8_unchecked"]
pub const unsafe fn from_utf8_unchecked(v: &[u8]) -> &str {
    // SAFETY: the caller must guarantee that the bytes `v` are valid UTF-8.
    // Also relies on `&str` and `&[u8]` having the same layout.
    unsafe { mem::transmute(v) }
}

/// 把一个字节切片转换成一个字符串切片，不检查
/// 这个字符串是否包含有效的 UTF-8；这是可变版本。
///
/// 这是 [`str::from_utf8_unchecked_mut`] 的别名。
///
/// # <a id="safety"></a>安全要求
///
/// 文档和安全要求请参阅不可变版本 [`from_utf8_unchecked()`]。
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// use std::str;
///
/// let mut heart = vec![240, 159, 146, 150];
/// let heart = unsafe { str::from_utf8_unchecked_mut(&mut heart) };
///
/// assert_eq!("💖", heart);
/// ```
#[inline]
#[must_use]
#[stable(feature = "str_mut_extras", since = "1.20.0")]
#[rustc_const_stable(feature = "const_str_from_utf8_unchecked_mut", since = "1.83.0")]
#[rustc_diagnostic_item = "str_from_utf8_unchecked_mut"]
pub const unsafe fn from_utf8_unchecked_mut(v: &mut [u8]) -> &mut str {
    // SAFETY: the caller must guarantee that the bytes `v`
    // are valid UTF-8, thus the cast to `*mut str` is safe.
    // Also, the pointer dereference is safe because that pointer
    // comes from a reference which is guaranteed to be valid for writes.
    unsafe { &mut *(v as *mut [u8] as *mut str) }
}

/// 用一个指针和一个长度创建一个 `&str`。
///
/// 被指向的字节必须是有效的 UTF-8。
/// 如果可能不是这样，请使用 `str::from_utf8(slice::from_raw_parts(ptr, len))`，
/// 如果数据不是有效的 UTF-8，它会返回一个 `Err`。
///
/// # <a id="safety"></a>安全要求
///
/// 这个函数是 `str` 版本的 [`slice::from_raw_parts`](crate::slice::from_raw_parts)。
/// 关于安全方面的考虑和示例，请参阅那个函数的文档。
///
/// 这个函数的可变版本是 [`from_raw_parts_mut`]。
#[inline]
#[must_use]
#[unstable(feature = "str_from_raw_parts", issue = "119206")]
pub const unsafe fn from_raw_parts<'a>(ptr: *const u8, len: usize) -> &'a str {
    // SAFETY: the caller must uphold the safety contract for `from_raw_parts`.
    unsafe { &*ptr::from_raw_parts(ptr, len) }
}

/// 用一个指针和一个长度创建一个 `&mut str`。
///
/// 被指向的字节必须是有效的 UTF-8。
/// 如果可能不是这样，请使用 `str::from_utf8_mut(slice::from_raw_parts_mut(ptr, len))`，
/// 如果数据不是有效的 UTF-8，它会返回一个 `Err`。
///
/// # <a id="safety"></a>安全要求
///
/// 这个函数是 `str` 版本的 [`slice::from_raw_parts_mut`](crate::slice::from_raw_parts_mut)。
/// 关于安全方面的考虑和示例，请参阅那个函数的文档。
///
/// 这个函数的不可变版本是 [`from_raw_parts`]。
#[inline]
#[must_use]
#[unstable(feature = "str_from_raw_parts", issue = "119206")]
pub const unsafe fn from_raw_parts_mut<'a>(ptr: *mut u8, len: usize) -> &'a mut str {
    // SAFETY: the caller must uphold the safety contract for `from_raw_parts_mut`.
    unsafe { &mut *ptr::from_raw_parts_mut(ptr, len) }
}
