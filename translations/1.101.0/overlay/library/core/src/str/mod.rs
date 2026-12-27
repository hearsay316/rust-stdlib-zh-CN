//! 字符串操作。
//!
//! 更多细节请参阅 [`std::str`] 模块。
//!
//! [`std::str`]: ../../std/str/index.html

#![stable(feature = "rust1", since = "1.0.0")]

mod converts;
mod count;
mod error;
mod iter;
mod traits;
mod validations;

use self::pattern::{DoubleEndedSearcher, Pattern, ReverseSearcher, Searcher};
use crate::char::{self, EscapeDebugExtArgs};
use crate::hint::assert_unchecked;
use crate::range::Range;
use crate::slice::{self, SliceIndex};
use crate::ub_checks::assert_unsafe_precondition;
use crate::{ascii, mem};

pub mod pattern;

mod lossy;
#[unstable(feature = "str_from_raw_parts", issue = "119206")]
pub use converts::{from_raw_parts, from_raw_parts_mut};
#[stable(feature = "rust1", since = "1.0.0")]
pub use converts::{from_utf8, from_utf8_unchecked};
#[stable(feature = "str_mut_extras", since = "1.20.0")]
pub use converts::{from_utf8_mut, from_utf8_unchecked_mut};
#[stable(feature = "rust1", since = "1.0.0")]
pub use error::{ParseBoolError, Utf8Error};
#[stable(feature = "encode_utf16", since = "1.8.0")]
pub use iter::EncodeUtf16;
#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated)]
pub use iter::LinesAny;
#[stable(feature = "split_ascii_whitespace", since = "1.34.0")]
pub use iter::SplitAsciiWhitespace;
#[stable(feature = "split_inclusive", since = "1.51.0")]
pub use iter::SplitInclusive;
#[stable(feature = "rust1", since = "1.0.0")]
pub use iter::{Bytes, CharIndices, Chars, Lines, SplitWhitespace};
#[stable(feature = "str_escape", since = "1.34.0")]
pub use iter::{EscapeDebug, EscapeDefault, EscapeUnicode};
#[stable(feature = "str_match_indices", since = "1.5.0")]
pub use iter::{MatchIndices, RMatchIndices};
use iter::{MatchIndicesInternal, MatchesInternal, SplitInternal, SplitNInternal};
#[stable(feature = "str_matches", since = "1.2.0")]
pub use iter::{Matches, RMatches};
#[stable(feature = "rust1", since = "1.0.0")]
pub use iter::{RSplit, RSplitTerminator, Split, SplitTerminator};
#[stable(feature = "rust1", since = "1.0.0")]
pub use iter::{RSplitN, SplitN};
#[stable(feature = "utf8_chunks", since = "1.79.0")]
pub use lossy::{Utf8Chunk, Utf8Chunks};
#[stable(feature = "rust1", since = "1.0.0")]
pub use traits::FromStr;
#[unstable(feature = "str_internals", issue = "none")]
pub use validations::{next_code_point, utf8_char_width};

#[inline(never)]
#[cold]
#[track_caller]
#[rustc_allow_const_fn_unstable(const_eval_select)]
#[cfg(not(panic = "immediate-abort"))]
const fn slice_error_fail(s: &str, begin: usize, end: usize) -> ! {
    crate::intrinsics::const_eval_select((s, begin, end), slice_error_fail_ct, slice_error_fail_rt)
}

#[cfg(panic = "immediate-abort")]
const fn slice_error_fail(s: &str, begin: usize, end: usize) -> ! {
    slice_error_fail_ct(s, begin, end)
}

#[track_caller]
const fn slice_error_fail_ct(_: &str, _: usize, _: usize) -> ! {
    panic!("failed to slice string");
}

#[track_caller]
fn slice_error_fail_rt(s: &str, begin: usize, end: usize) -> ! {
    let len = s.len();

    // 1. begin is OOB.
    if begin > len {
        panic!("start byte index {begin} is out of bounds for string of length {len}");
    }

    // 2. end is OOB.
    if end > len {
        panic!("end byte index {end} is out of bounds for string of length {len}");
    }

    // 3. range is backwards.
    if begin > end {
        panic!("byte range starts at {begin} but ends at {end}");
    }

    // 4. begin is inside a character.
    if !s.is_char_boundary(begin) {
        let floor = s.floor_char_boundary(begin);
        let ceil = s.ceil_char_boundary(begin);
        let range = floor..ceil;
        let ch = s[floor..ceil].chars().next().unwrap();
        panic!(
            "start byte index {begin} is not a char boundary; it is inside {ch:?} (bytes {range:?} of string)"
        )
    }

    // 5. end is inside a character.
    if !s.is_char_boundary(end) {
        let floor = s.floor_char_boundary(end);
        let ceil = s.ceil_char_boundary(end);
        let range = floor..ceil;
        let ch = s[floor..ceil].chars().next().unwrap();
        panic!(
            "end byte index {end} is not a char boundary; it is inside {ch:?} (bytes {range:?} of string)"
        )
    }

    // 6. end is OOB and range is inclusive (end == len).
    // This test cannot be combined with 2. above because for cases like
    // `"abcαβγ"[4..9]` the error is that 4 is inside 'α', not that 9 is OOB.
    debug_assert_eq!(end, len);
    panic!("end byte index {end} is out of bounds for string of length {len}");
}

impl str {
    /// 返回 `self` 的长度。
    ///
    /// 这个长度以字节计，而不是 [`char`] 或字素。换句话说，
    /// 它可能不是人类所认为的这个字符串的长度。
    ///
    /// [`char`]: prim@char
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let len = "foo".len();
    /// assert_eq!(3, len);
    ///
    /// assert_eq!("ƒoo".len(), 4); // fancy f!
    /// assert_eq!("ƒoo".chars().count(), 3);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_str_len", since = "1.39.0")]
    #[rustc_diagnostic_item = "str_len"]
    #[lint::no_implicit_autorefs]
    #[must_use]
    #[inline]
    #[allow(clippy::needless_as_bytes)]
    pub const fn len(&self) -> usize {
        self.as_bytes().len()
    }

    /// 如果 `self` 的长度为零字节，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "";
    /// assert!(s.is_empty());
    ///
    /// let s = "not empty";
    /// assert!(!s.is_empty());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_str_is_empty", since = "1.39.0")]
    #[lint::no_implicit_autorefs]
    #[must_use]
    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 把一个字节切片转换成一个字符串切片。
    ///
    /// 字符串切片（[`&str`]）由字节（[`u8`]）组成，字节切片
    /// （[`&[u8]`][byteslice]）也由字节组成，所以这个函数是在
    /// 两者之间转换。不过，并不是所有字节切片都是有效的字符串切片：[`&str`] 要求
    /// 它是有效的 UTF-8。`from_utf8()` 会检查确保这些字节是有效的
    /// UTF-8，然后再做转换。
    ///
    /// [`&str`]: str
    /// [byteslice]: prim@slice
    ///
    /// 如果你确定这个字节切片是有效的 UTF-8，并且不想
    /// 承担有效性检查的开销，这个函数有一个不安全的版本
    /// [`from_utf8_unchecked`]，它的行为相同，
    /// 但跳过检查。
    ///
    /// 如果你需要的是一个 `String` 而不是 `&str`，请考虑
    /// [`String::from_utf8`][string]。
    ///
    /// [string]: ../std/string/struct.String.html#method.from_utf8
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
    /// // some bytes, in a vector
    /// let sparkle_heart = vec![240, 159, 146, 150];
    ///
    /// // We can use the ? (try) operator to check if the bytes are valid
    /// let sparkle_heart = str::from_utf8(&sparkle_heart)?;
    ///
    /// assert_eq!("💖", sparkle_heart);
    /// # Ok::<_, std::str::Utf8Error>(())
    /// ```
    ///
    /// 不正确的字节：
    ///
    /// ```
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
    /// // some bytes, in a stack-allocated array
    /// let sparkle_heart = [240, 159, 146, 150];
    ///
    /// // We know these bytes are valid, so just use `unwrap()`.
    /// let sparkle_heart: &str = str::from_utf8(&sparkle_heart).unwrap();
    ///
    /// assert_eq!("💖", sparkle_heart);
    /// ```
    #[stable(feature = "inherent_str_constructors", since = "1.87.0")]
    #[rustc_const_stable(feature = "inherent_str_constructors", since = "1.87.0")]
    #[rustc_diagnostic_item = "str_inherent_from_utf8"]
    pub const fn from_utf8(v: &[u8]) -> Result<&str, Utf8Error> {
        converts::from_utf8(v)
    }

    /// 把一个可变字节切片转换成一个可变字符串切片。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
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
    /// // Some invalid bytes in a mutable vector
    /// let mut invalid = vec![128, 223];
    ///
    /// assert!(str::from_utf8_mut(&mut invalid).is_err());
    /// ```
    /// 关于可能返回的错误种类，更多细节请参阅 [`Utf8Error`] 的
    /// 文档。
    #[stable(feature = "inherent_str_constructors", since = "1.87.0")]
    #[rustc_const_stable(feature = "const_str_from_utf8", since = "1.87.0")]
    #[rustc_diagnostic_item = "str_inherent_from_utf8_mut"]
    pub const fn from_utf8_mut(v: &mut [u8]) -> Result<&mut str, Utf8Error> {
        converts::from_utf8_mut(v)
    }

    /// 把一个字节切片转换成一个字符串切片，不检查
    /// 这个字符串是否包含有效的 UTF-8。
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
    #[stable(feature = "inherent_str_constructors", since = "1.87.0")]
    #[rustc_const_stable(feature = "inherent_str_constructors", since = "1.87.0")]
    #[rustc_diagnostic_item = "str_inherent_from_utf8_unchecked"]
    pub const unsafe fn from_utf8_unchecked(v: &[u8]) -> &str {
        // SAFETY: converts::from_utf8_unchecked has the same safety requirements as this function.
        unsafe { converts::from_utf8_unchecked(v) }
    }

    /// 把一个字节切片转换成一个字符串切片，不检查
    /// 这个字符串是否包含有效的 UTF-8；这是可变版本。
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
    /// let mut heart = vec![240, 159, 146, 150];
    /// let heart = unsafe { str::from_utf8_unchecked_mut(&mut heart) };
    ///
    /// assert_eq!("💖", heart);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "inherent_str_constructors", since = "1.87.0")]
    #[rustc_const_stable(feature = "inherent_str_constructors", since = "1.87.0")]
    #[rustc_diagnostic_item = "str_inherent_from_utf8_unchecked_mut"]
    pub const unsafe fn from_utf8_unchecked_mut(v: &mut [u8]) -> &mut str {
        // SAFETY: converts::from_utf8_unchecked_mut has the same safety requirements as this function.
        unsafe { converts::from_utf8_unchecked_mut(v) }
    }

    /// 检查第 `index` 个字节是不是一个 UTF-8 码点序列的第一个字节，
    /// 或者是不是字符串的末尾。
    ///
    /// 字符串的开头和结尾（当 `index == self.len()` 时）
    /// 被认为是边界。
    ///
    /// 如果 `index` 大于 `self.len()`，就返回 `false`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "Löwe 老虎 Léopard";
    /// assert!(s.is_char_boundary(0));
    /// // start of `老`
    /// assert!(s.is_char_boundary(6));
    /// assert!(s.is_char_boundary(s.len()));
    ///
    /// // second byte of `ö`
    /// assert!(!s.is_char_boundary(2));
    ///
    /// // third byte of `老`
    /// assert!(!s.is_char_boundary(8));
    /// ```
    #[must_use]
    #[stable(feature = "is_char_boundary", since = "1.9.0")]
    #[rustc_const_stable(feature = "const_is_char_boundary", since = "1.86.0")]
    #[inline]
    pub const fn is_char_boundary(&self, index: usize) -> bool {
        // 0 is always ok.
        // Test for 0 explicitly so that it can optimize out the check
        // easily and skip reading string data for that case.
        // Note that optimizing `self.get(..index)` relies on this.
        if index == 0 {
            return true;
        }

        if index >= self.len() {
            // For `true` we have two options:
            //
            // - index == self.len()
            //   Empty strings are valid, so return true
            // - index > self.len()
            //   In this case return false
            //
            // The check is placed exactly here, because it improves generated
            // code on higher opt-levels. See PR #84751 for more details.
            index == self.len()
        } else {
            self.as_bytes()[index].is_utf8_char_boundary()
        }
    }

    /// 查找不超过 `index` 的、离它最近的 `x`，使得 [`is_char_boundary(x)`] 为 `true`。
    ///
    /// 这个方法可以帮你截断一个字符串，使它仍然是有效的 UTF-8，但
    /// 不超过给定的字节数。注意，这纯粹是在字符层面做的，
    /// 仍然可能在视觉上把字素切开，尽管底层的字符并没有
    /// 被切开。例如，表情符号 🧑‍🔬（科学家）可能被切开，使得字符串只
    /// 包含 🧑（人）。
    ///
    /// [`is_char_boundary(x)`]: Self::is_char_boundary
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "❤️🧡💛💚💙💜";
    /// assert_eq!(s.len(), 26);
    /// assert!(!s.is_char_boundary(13));
    ///
    /// let closest = s.floor_char_boundary(13);
    /// assert_eq!(closest, 10);
    /// assert_eq!(&s[..closest], "❤️🧡");
    /// ```
    #[stable(feature = "round_char_boundary", since = "1.91.0")]
    #[rustc_const_stable(feature = "round_char_boundary", since = "1.91.0")]
    #[inline]
    pub const fn floor_char_boundary(&self, index: usize) -> usize {
        if index >= self.len() {
            return self.len();
        }
        if self.as_bytes()[index].is_utf8_char_boundary() {
            return index;
        }
        // Unlike `ceil_char_boundary`, the loop is unrolled manually to prevent the compiler from
        // generating excessive unrolled loop bodies when `index` is statically known.

        // The first byte of `&str` must always be a char boundary, so we can assume `i > 0` below
        // for any `i` where `self.as_bytes()[i]` is not a char boundary.
        debug_assert!(self.as_bytes()[0].is_utf8_char_boundary());

        // SAFETY: `self.as_bytes()[0]` is always a char boundary with valid `&str`
        unsafe { assert_unchecked(index >= 1) };
        if self.as_bytes()[index - 1].is_utf8_char_boundary() {
            return index - 1;
        }

        // SAFETY: `self.as_bytes()[0]` is always a char boundary with valid `&str`
        unsafe { assert_unchecked(index >= 2) };
        if self.as_bytes()[index - 2].is_utf8_char_boundary() {
            return index - 2;
        }

        // `self.as_bytes()[0]` is always a char boundary with valid `&str`
        debug_assert!(index >= 3);
        // The character boundary will be within four bytes of the index
        debug_assert!(self.as_bytes()[index - 3].is_utf8_char_boundary());
        index - 3
    }

    /// 查找不低于 `index` 的、离它最近的 `x`，使得 [`is_char_boundary(x)`] 为 `true`。
    ///
    /// 如果 `index` 大于字符串的长度，这个方法返回字符串的长度。
    ///
    /// 这个方法是 [`floor_char_boundary`] 的自然补充。更多细节
    /// 请参阅那个方法。
    ///
    /// [`floor_char_boundary`]: str::floor_char_boundary
    /// [`is_char_boundary(x)`]: Self::is_char_boundary
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "❤️🧡💛💚💙💜";
    /// assert_eq!(s.len(), 26);
    /// assert!(!s.is_char_boundary(13));
    ///
    /// let closest = s.ceil_char_boundary(13);
    /// assert_eq!(closest, 14);
    /// assert_eq!(&s[..closest], "❤️🧡💛");
    /// ```
    #[stable(feature = "round_char_boundary", since = "1.91.0")]
    #[rustc_const_stable(feature = "round_char_boundary", since = "1.91.0")]
    #[inline]
    pub const fn ceil_char_boundary(&self, index: usize) -> usize {
        if index >= self.len() {
            self.len()
        } else {
            let mut i = index;
            while !self.as_bytes()[i].is_utf8_char_boundary() {
                i += 1;
                if i >= self.len() {
                    break;
                }
            }

            // The character boundary will be within four bytes of the index
            debug_assert!(i <= index + 3);

            i
        }
    }

    /// 把一个字符串切片转换成一个字节切片。要把这个字节切片再转换回
    /// 字符串切片，请使用 [`from_utf8`] 函数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let bytes = "bors".as_bytes();
    /// assert_eq!(b"bors", bytes);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "str_as_bytes", since = "1.39.0")]
    #[must_use]
    #[inline(always)]
    pub const fn as_bytes(&self) -> &[u8] {
        // SAFETY: const sound because we transmute two types with the same layout
        unsafe { mem::transmute(self) }
    }

    /// 把一个可变字符串切片转换成一个可变字节切片。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须确保这个切片的内容是有效的 UTF-8，
    /// 这要在借用结束并且底层的 `str` 被使用之前保证。
    ///
    /// 使用内容不是有效 UTF-8 的 `str` 是未定义行为。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let mut s = String::from("Hello");
    /// let bytes = unsafe { s.as_bytes_mut() };
    ///
    /// assert_eq!(b"Hello", bytes);
    /// ```
    ///
    /// 可变性：
    ///
    /// ```
    /// let mut s = String::from("🗻∈🌏");
    ///
    /// unsafe {
    ///     let bytes = s.as_bytes_mut();
    ///
    ///     bytes[0] = 0xF0;
    ///     bytes[1] = 0x9F;
    ///     bytes[2] = 0x8D;
    ///     bytes[3] = 0x94;
    /// }
    ///
    /// assert_eq!("🍔∈🌏", s);
    /// ```
    #[stable(feature = "str_mut_extras", since = "1.20.0")]
    #[rustc_const_stable(feature = "const_str_as_mut", since = "1.83.0")]
    #[must_use]
    #[inline(always)]
    pub const unsafe fn as_bytes_mut(&mut self) -> &mut [u8] {
        // SAFETY: the cast from `&str` to `&[u8]` is safe since `str`
        // has the same layout as `&[u8]` (only std can make this guarantee).
        // The pointer dereference is safe since it comes from a mutable reference which
        // is guaranteed to be valid for writes.
        unsafe { &mut *(self as *mut str as *mut [u8]) }
    }

    /// 把一个字符串切片转换成一个裸指针。
    ///
    /// 由于字符串切片是一个字节切片，这个裸指针指向一个
    /// [`u8`]。这个指针会指向字符串切片的第一个
    /// 字节。
    ///
    /// 调用者必须确保永远不会向返回的指针写入。
    /// 如果你需要修改字符串切片的内容，请使用 [`as_mut_ptr`]。
    ///
    /// [`as_mut_ptr`]: str::as_mut_ptr
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "Hello";
    /// let ptr = s.as_ptr();
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "rustc_str_as_ptr", since = "1.32.0")]
    #[must_use]
    #[inline(always)]
    #[lint::as_ptr]
    #[lint::never_returns_null_ptr]
    pub const fn as_ptr(&self) -> *const u8 {
        self as *const str as *const u8
    }

    /// 把一个可变字符串切片转换成一个裸指针。
    ///
    /// 由于字符串切片是一个字节切片，这个裸指针指向一个
    /// [`u8`]。这个指针会指向字符串切片的第一个
    /// 字节。
    ///
    /// 你有责任确保这个字符串切片只会
    /// 以保持它是有效 UTF-8 的方式被修改。
    #[stable(feature = "str_as_mut_ptr", since = "1.36.0")]
    #[rustc_const_stable(feature = "const_str_as_mut", since = "1.83.0")]
    #[must_use]
    #[inline(always)]
    #[rustc_no_writable]
    #[lint::as_ptr]
    #[lint::never_returns_null_ptr]
    pub const fn as_mut_ptr(&mut self) -> *mut u8 {
        self as *mut str as *mut u8
    }

    /// 返回 `str` 的一个子切片。
    ///
    /// 这是对 `str` 进行索引的不 panic 的替代方案。
    /// 只要等价的索引操作会 panic，它就返回 [`None`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = String::from("🗻∈🌏");
    ///
    /// assert_eq!(Some("🗻"), v.get(0..4));
    ///
    /// // indices not on UTF-8 sequence boundaries
    /// assert!(v.get(1..).is_none());
    /// assert!(v.get(..8).is_none());
    ///
    /// // out of bounds
    /// assert!(v.get(..42).is_none());
    /// ```
    #[stable(feature = "str_checked_slicing", since = "1.20.0")]
    #[rustc_const_unstable(feature = "const_index", issue = "143775")]
    #[inline]
    pub const fn get<I: [const] SliceIndex<str>>(&self, i: I) -> Option<&I::Output> {
        i.get(self)
    }

    /// 返回 `str` 的一个可变子切片。
    ///
    /// 这是对 `str` 进行索引的不 panic 的替代方案。
    /// 只要等价的索引操作会 panic，它就返回 [`None`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = String::from("hello");
    /// // correct length
    /// assert!(v.get_mut(0..5).is_some());
    /// // out of bounds
    /// assert!(v.get_mut(..42).is_none());
    /// assert_eq!(Some("he"), v.get_mut(0..2).map(|v| &*v));
    ///
    /// assert_eq!("hello", v);
    /// {
    ///     let s = v.get_mut(0..2);
    ///     let s = s.map(|s| {
    ///         s.make_ascii_uppercase();
    ///         &*s
    ///     });
    ///     assert_eq!(Some("HE"), s);
    /// }
    /// assert_eq!("HEllo", v);
    /// ```
    #[stable(feature = "str_checked_slicing", since = "1.20.0")]
    #[rustc_const_unstable(feature = "const_index", issue = "143775")]
    #[inline]
    pub const fn get_mut<I: [const] SliceIndex<str>>(&mut self, i: I) -> Option<&mut I::Output> {
        i.get_mut(self)
    }

    /// 返回 `str` 的一个不做检查的子切片。
    ///
    /// 这是对 `str` 进行索引的不做检查的替代方案。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数的调用者要负责确保下面这些前提条件
    /// 得到满足：
    ///
    /// * 起始下标不能超过结束下标；
    /// * 下标必须在原来切片的边界内；
    /// * 下标必须落在 UTF-8 序列的边界上。
    ///
    /// 否则，返回的字符串切片可能引用无效的内存，或者
    /// 违反 `str` 类型所传达的不变量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = "🗻∈🌏";
    /// unsafe {
    ///     assert_eq!("🗻", v.get_unchecked(0..4));
    ///     assert_eq!("∈", v.get_unchecked(4..7));
    ///     assert_eq!("🌏", v.get_unchecked(7..11));
    /// }
    /// ```
    #[stable(feature = "str_checked_slicing", since = "1.20.0")]
    #[inline]
    pub unsafe fn get_unchecked<I: SliceIndex<str>>(&self, i: I) -> &I::Output {
        // SAFETY: the caller must uphold the safety contract for `get_unchecked`;
        // the slice is dereferenceable because `self` is a safe reference.
        // The returned pointer is safe because impls of `SliceIndex` have to guarantee that it is.
        unsafe { &*i.get_unchecked(self) }
    }

    /// 返回 `str` 的一个可变的、不做检查的子切片。
    ///
    /// 这是对 `str` 进行索引的不做检查的替代方案。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数的调用者要负责确保下面这些前提条件
    /// 得到满足：
    ///
    /// * 起始下标不能超过结束下标；
    /// * 下标必须在原来切片的边界内；
    /// * 下标必须落在 UTF-8 序列的边界上。
    ///
    /// 否则，返回的字符串切片可能引用无效的内存，或者
    /// 违反 `str` 类型所传达的不变量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = String::from("🗻∈🌏");
    /// unsafe {
    ///     assert_eq!("🗻", v.get_unchecked_mut(0..4));
    ///     assert_eq!("∈", v.get_unchecked_mut(4..7));
    ///     assert_eq!("🌏", v.get_unchecked_mut(7..11));
    /// }
    /// ```
    #[stable(feature = "str_checked_slicing", since = "1.20.0")]
    #[inline]
    pub unsafe fn get_unchecked_mut<I: SliceIndex<str>>(&mut self, i: I) -> &mut I::Output {
        // SAFETY: the caller must uphold the safety contract for `get_unchecked_mut`;
        // the slice is dereferenceable because `self` is a safe reference.
        // The returned pointer is safe because impls of `SliceIndex` have to guarantee that it is.
        unsafe { &mut *i.get_unchecked_mut(self) }
    }

    /// 从另一个字符串切片创建一个字符串切片，绕过安全
    /// 检查。
    ///
    /// 通常不推荐这样做，请谨慎使用！安全的
    /// 替代方案请参阅 [`str`] 和 [`Index`]。
    ///
    /// [`Index`]: crate::ops::Index
    ///
    /// 这个新切片从 `begin` 到 `end`，包括 `begin`，但
    /// 不包括 `end`。
    ///
    /// 要改为得到可变字符串切片，请参阅
    /// [`slice_mut_unchecked`] 方法。
    ///
    /// [`slice_mut_unchecked`]: str::slice_mut_unchecked
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数的调用者要负责确保下面三个前提条件
    /// 得到满足：
    ///
    /// * `begin` 不能超过 `end`。
    /// * `begin` 和 `end` 必须是字符串切片内的字节位置。
    /// * `begin` 和 `end` 必须落在 UTF-8 序列的边界上。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "Löwe 老虎 Léopard";
    ///
    /// unsafe {
    ///     assert_eq!("Löwe 老虎 Léopard", s.slice_unchecked(0, 21));
    /// }
    ///
    /// let s = "Hello, world!";
    ///
    /// unsafe {
    ///     assert_eq!("world", s.slice_unchecked(7, 12));
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[deprecated(since = "1.29.0", note = "use `get_unchecked(begin..end)` instead")]
    #[must_use]
    #[inline]
    pub unsafe fn slice_unchecked(&self, begin: usize, end: usize) -> &str {
        // SAFETY: the caller must uphold the safety contract for `get_unchecked`;
        // the slice is dereferenceable because `self` is a safe reference.
        // The returned pointer is safe because impls of `SliceIndex` have to guarantee that it is.
        unsafe { &*(begin..end).get_unchecked(self) }
    }

    /// 从另一个字符串切片创建一个字符串切片，绕过安全
    /// 检查。
    ///
    /// 通常不推荐这样做，请谨慎使用！安全的
    /// 替代方案请参阅 [`str`] 和 [`IndexMut`]。
    ///
    /// [`IndexMut`]: crate::ops::IndexMut
    ///
    /// 这个新切片从 `begin` 到 `end`，包括 `begin`，但
    /// 不包括 `end`。
    ///
    /// 要改为得到不可变字符串切片，请参阅
    /// [`slice_unchecked`] 方法。
    ///
    /// [`slice_unchecked`]: str::slice_unchecked
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数的调用者要负责确保下面三个前提条件
    /// 得到满足：
    ///
    /// * `begin` 不能超过 `end`。
    /// * `begin` 和 `end` 必须是字符串切片内的字节位置。
    /// * `begin` 和 `end` 必须落在 UTF-8 序列的边界上。
    #[stable(feature = "str_slice_mut", since = "1.5.0")]
    #[deprecated(since = "1.29.0", note = "use `get_unchecked_mut(begin..end)` instead")]
    #[inline]
    pub unsafe fn slice_mut_unchecked(&mut self, begin: usize, end: usize) -> &mut str {
        // SAFETY: the caller must uphold the safety contract for `get_unchecked_mut`;
        // the slice is dereferenceable because `self` is a safe reference.
        // The returned pointer is safe because impls of `SliceIndex` have to guarantee that it is.
        unsafe { &mut *(begin..end).get_unchecked_mut(self) }
    }

    /// 在某个字节偏移处把一个字符串切片分成两半。
    ///
    /// 参数 `mid` 应该是从字符串开头算起的一个字节偏移量。
    /// 它还必须位于一个 UTF-8 码点的边界上。
    ///
    /// 返回的第一个切片恰好包含前 `mid` 个字节，
    /// 第二个包含剩下的所有字节。
    ///
    /// 要改为得到可变字符串切片，请参阅 [`split_at_mut`]
    /// 方法。
    ///
    /// [`split_at_mut`]: str::split_at_mut
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `mid` 不在 UTF-8 码点的边界上，或者它超过了
    /// 字符串切片最后一个码点的末尾，就会触发 panic。不会 panic 的
    /// 替代方案请参阅 [`split_at_checked`](str::split_at_checked)。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "Per Martin-Löf";
    ///
    /// let (first, last) = s.split_at(3);
    ///
    /// assert_eq!("Per", first);
    /// assert_eq!(" Martin-Löf", last);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "str_split_at", since = "1.4.0")]
    #[rustc_const_stable(feature = "const_str_split_at", since = "1.86.0")]
    pub const fn split_at(&self, mid: usize) -> (&str, &str) {
        match self.split_at_checked(mid) {
            None => slice_error_fail(self, 0, mid),
            Some(pair) => pair,
        }
    }

    /// 在某个字节偏移处把一个可变字符串切片分成两半。
    ///
    /// 参数 `mid` 应该是从字符串开头算起的一个字节偏移量。
    /// 它还必须位于一个 UTF-8 码点的边界上。
    ///
    /// 返回的第一个切片恰好包含前 `mid` 个字节，
    /// 第二个包含剩下的所有字节。
    ///
    /// 要改为得到不可变字符串切片，请参阅 [`split_at`] 方法。
    ///
    /// [`split_at`]: str::split_at
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `mid` 不在 UTF-8 码点的边界上，或者它超过了
    /// 字符串切片最后一个码点的末尾，就会触发 panic。不会 panic 的
    /// 替代方案请参阅 [`split_at_mut_checked`](str::split_at_mut_checked)。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = "Per Martin-Löf".to_string();
    /// {
    ///     let (first, last) = s.split_at_mut(3);
    ///     first.make_ascii_uppercase();
    ///     assert_eq!("PER", first);
    ///     assert_eq!(" Martin-Löf", last);
    /// }
    /// assert_eq!("PER Martin-Löf", s);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "str_split_at", since = "1.4.0")]
    #[rustc_const_stable(feature = "const_str_split_at", since = "1.86.0")]
    pub const fn split_at_mut(&mut self, mid: usize) -> (&mut str, &mut str) {
        // is_char_boundary checks that the index is in [0, .len()]
        if self.is_char_boundary(mid) {
            // SAFETY: just checked that `mid` is on a char boundary.
            unsafe { self.split_at_mut_unchecked(mid) }
        } else {
            slice_error_fail(self, 0, mid)
        }
    }

    /// 在某个字节偏移处把一个字符串切片分成两半。
    ///
    /// 参数 `mid` 应该是从字符串开头算起的一个有效的字节偏移量。
    /// 它还必须位于一个 UTF-8 码点的边界上。如果不是
    /// 这样，这个方法会返回 `None`。
    ///
    /// 返回的第一个切片恰好包含前 `mid` 个字节，
    /// 第二个包含剩下的所有字节。
    ///
    /// 要改为得到可变字符串切片，请参阅 [`split_at_mut_checked`]
    /// 方法。
    ///
    /// [`split_at_mut_checked`]: str::split_at_mut_checked
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "Per Martin-Löf";
    ///
    /// let (first, last) = s.split_at_checked(3).unwrap();
    /// assert_eq!("Per", first);
    /// assert_eq!(" Martin-Löf", last);
    ///
    /// assert_eq!(None, s.split_at_checked(13));  // Inside “ö”
    /// assert_eq!(None, s.split_at_checked(16));  // Beyond the string length
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "split_at_checked", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_str_split_at", since = "1.86.0")]
    pub const fn split_at_checked(&self, mid: usize) -> Option<(&str, &str)> {
        // is_char_boundary checks that the index is in [0, .len()]
        if self.is_char_boundary(mid) {
            // SAFETY: just checked that `mid` is on a char boundary.
            Some(unsafe { self.split_at_unchecked(mid) })
        } else {
            None
        }
    }

    /// 在某个字节偏移处把一个可变字符串切片分成两半。
    ///
    /// 参数 `mid` 应该是从字符串开头算起的一个有效的字节偏移量。
    /// 它还必须位于一个 UTF-8 码点的边界上。如果不是
    /// 这样，这个方法会返回 `None`。
    ///
    /// 返回的第一个切片恰好包含前 `mid` 个字节，
    /// 第二个包含剩下的所有字节。
    ///
    /// 要改为得到不可变字符串切片，请参阅 [`split_at_checked`] 方法。
    ///
    /// [`split_at_checked`]: str::split_at_checked
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = "Per Martin-Löf".to_string();
    /// if let Some((first, last)) = s.split_at_mut_checked(3) {
    ///     first.make_ascii_uppercase();
    ///     assert_eq!("PER", first);
    ///     assert_eq!(" Martin-Löf", last);
    /// }
    /// assert_eq!("PER Martin-Löf", s);
    ///
    /// assert_eq!(None, s.split_at_mut_checked(13));  // Inside “ö”
    /// assert_eq!(None, s.split_at_mut_checked(16));  // Beyond the string length
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "split_at_checked", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_str_split_at", since = "1.86.0")]
    pub const fn split_at_mut_checked(&mut self, mid: usize) -> Option<(&mut str, &mut str)> {
        // is_char_boundary checks that the index is in [0, .len()]
        if self.is_char_boundary(mid) {
            // SAFETY: just checked that `mid` is on a char boundary.
            Some(unsafe { self.split_at_mut_unchecked(mid) })
        } else {
            None
        }
    }

    /// 在某个字节偏移处把一个字符串切片分成两半。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须确保 `mid` 是从字符串开头算起的一个有效的字节偏移量，
    /// 并且落在一个 UTF-8 码点的边界上。
    #[inline]
    #[must_use]
    #[unstable(feature = "str_split_at_unchecked", issue = "165545")]
    pub const unsafe fn split_at_unchecked(&self, mid: usize) -> (&str, &str) {
        let len = self.len();
        let ptr = self.as_ptr();

        assert_unsafe_precondition!(
            check_library_ub,
            "str::split_at_unchecked requires the index to be on a UTF-8 boundary",
            (it: &str = self, mid: usize = mid) => it.is_char_boundary(mid),
        );

        // SAFETY: caller guarantees `mid` is on a char boundary.
        unsafe {
            (
                from_utf8_unchecked(slice::from_raw_parts(ptr, mid)),
                from_utf8_unchecked(slice::from_raw_parts(ptr.add(mid), len - mid)),
            )
        }
    }

    /// 在某个字节偏移处把一个可变字符串切片分成两半。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须确保 `mid` 是从字符串开头算起的一个有效的字节偏移量，
    /// 并且落在一个 UTF-8 码点的边界上。
    #[inline]
    #[must_use]
    #[unstable(feature = "str_split_at_unchecked", issue = "165545")]
    pub const unsafe fn split_at_mut_unchecked(&mut self, mid: usize) -> (&mut str, &mut str) {
        let len = self.len();
        let ptr = self.as_mut_ptr();

        assert_unsafe_precondition!(
            check_library_ub,
            "str::split_at_mut_unchecked requires the index to be on a UTF-8 boundary",
            (it: &str = self, mid: usize = mid) => it.is_char_boundary(mid),
        );

        // SAFETY: caller guarantees `mid` is on a char boundary.
        unsafe {
            (
                from_utf8_unchecked_mut(slice::from_raw_parts_mut(ptr, mid)),
                from_utf8_unchecked_mut(slice::from_raw_parts_mut(ptr.add(mid), len - mid)),
            )
        }
    }

    /// 返回一个遍历字符串切片中各个 [`char`] 的迭代器。
    ///
    /// 由于字符串切片由有效的 UTF-8 组成，我们可以按
    /// [`char`] 遍历字符串切片。这个方法返回的就是这样一个迭代器。
    ///
    /// 一定要记住，[`char`] 表示的是一个 Unicode 标量值，
    /// 它可能和你对“字符”的理解不一致。遍历
    /// 字素簇（grapheme cluster）可能才是你真正想要的。Rust 的标准库
    /// 不提供这个功能，请到 crates.io 上找。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let word = "goodbye";
    ///
    /// let count = word.chars().count();
    /// assert_eq!(7, count);
    ///
    /// let mut chars = word.chars();
    ///
    /// assert_eq!(Some('g'), chars.next());
    /// assert_eq!(Some('o'), chars.next());
    /// assert_eq!(Some('o'), chars.next());
    /// assert_eq!(Some('d'), chars.next());
    /// assert_eq!(Some('b'), chars.next());
    /// assert_eq!(Some('y'), chars.next());
    /// assert_eq!(Some('e'), chars.next());
    ///
    /// assert_eq!(None, chars.next());
    /// ```
    ///
    /// 记住，[`char`] 可能和你对“字符”的直觉不一致：
    ///
    /// [`char`]: prim@char
    ///
    /// ```
    /// let y = "y̆";
    ///
    /// let mut chars = y.chars();
    ///
    /// assert_eq!(Some('y'), chars.next()); // not 'y̆'
    /// assert_eq!(Some('\u{0306}'), chars.next());
    ///
    /// assert_eq!(None, chars.next());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    #[rustc_diagnostic_item = "str_chars"]
    pub fn chars(&self) -> Chars<'_> {
        Chars { iter: self.as_bytes().iter() }
    }

    /// 返回一个迭代器，它遍历一个字符串切片的各个 [`char`]，以及它们的
    /// 位置。
    ///
    /// 由于字符串切片由有效的 UTF-8 组成，我们可以按
    /// [`char`] 遍历字符串切片。这个方法返回一个迭代器，它既产出这些
    /// [`char`]，也产出它们的字节位置。
    ///
    /// 迭代器产出元组。位置在前，[`char`]
    /// 在后。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let word = "goodbye";
    ///
    /// let count = word.char_indices().count();
    /// assert_eq!(7, count);
    ///
    /// let mut char_indices = word.char_indices();
    ///
    /// assert_eq!(Some((0, 'g')), char_indices.next());
    /// assert_eq!(Some((1, 'o')), char_indices.next());
    /// assert_eq!(Some((2, 'o')), char_indices.next());
    /// assert_eq!(Some((3, 'd')), char_indices.next());
    /// assert_eq!(Some((4, 'b')), char_indices.next());
    /// assert_eq!(Some((5, 'y')), char_indices.next());
    /// assert_eq!(Some((6, 'e')), char_indices.next());
    ///
    /// assert_eq!(None, char_indices.next());
    /// ```
    ///
    /// 记住，[`char`] 可能和你对“字符”的直觉不一致：
    ///
    /// [`char`]: prim@char
    ///
    /// ```
    /// let yes = "y̆es";
    ///
    /// let mut char_indices = yes.char_indices();
    ///
    /// assert_eq!(Some((0, 'y')), char_indices.next()); // not (0, 'y̆')
    /// assert_eq!(Some((1, '\u{0306}')), char_indices.next());
    ///
    /// // note the 3 here - the previous character took up two bytes
    /// assert_eq!(Some((3, 'e')), char_indices.next());
    /// assert_eq!(Some((4, 's')), char_indices.next());
    ///
    /// assert_eq!(None, char_indices.next());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn char_indices(&self) -> CharIndices<'_> {
        CharIndices { front_offset: 0, iter: self.chars() }
    }

    /// 返回一个遍历字符串切片中各个字节的迭代器。
    ///
    /// 由于字符串切片由一个字节序列组成，我们可以
    /// 按字节遍历字符串切片。这个方法返回的就是这样一个迭代器。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut bytes = "bors".bytes();
    ///
    /// assert_eq!(Some(b'b'), bytes.next());
    /// assert_eq!(Some(b'o'), bytes.next());
    /// assert_eq!(Some(b'r'), bytes.next());
    /// assert_eq!(Some(b's'), bytes.next());
    ///
    /// assert_eq!(None, bytes.next());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn bytes(&self) -> Bytes<'_> {
        Bytes(self.as_bytes().iter().copied())
    }

    /// 按空白切分字符串切片。
    ///
    /// 返回的迭代器会产出一些字符串切片，它们都是
    /// 原来字符串切片的子切片，由任意数量的空白分隔。
    ///
    /// 这里的“空白”是按照 Unicode 派生
    /// 核心属性 `White_Space` 定义的。如果你只想按 ASCII 空白
    /// 切分，请改用 [`split_ascii_whitespace`]。
    ///
    /// [`split_ascii_whitespace`]: str::split_ascii_whitespace
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let mut iter = "A few words".split_whitespace();
    ///
    /// assert_eq!(Some("A"), iter.next());
    /// assert_eq!(Some("few"), iter.next());
    /// assert_eq!(Some("words"), iter.next());
    ///
    /// assert_eq!(None, iter.next());
    /// ```
    ///
    /// 各种空白都会被考虑：
    ///
    /// ```
    /// let mut iter = " Mary   had\ta\u{2009}little  \n\t lamb".split_whitespace();
    /// assert_eq!(Some("Mary"), iter.next());
    /// assert_eq!(Some("had"), iter.next());
    /// assert_eq!(Some("a"), iter.next());
    /// assert_eq!(Some("little"), iter.next());
    /// assert_eq!(Some("lamb"), iter.next());
    ///
    /// assert_eq!(None, iter.next());
    /// ```
    ///
    /// 如果字符串是空的或者全是空白，迭代器不会产出任何字符串切片：
    /// ```
    /// assert_eq!("".split_whitespace().next(), None);
    /// assert_eq!("   ".split_whitespace().next(), None);
    /// ```
    #[must_use = "this returns the split string as an iterator, \
                  without modifying the original"]
    #[stable(feature = "split_whitespace", since = "1.1.0")]
    #[rustc_diagnostic_item = "str_split_whitespace"]
    #[inline]
    pub fn split_whitespace(&self) -> SplitWhitespace<'_> {
        SplitWhitespace { inner: self.split(IsWhitespace).filter(IsNotEmpty) }
    }

    /// 按 ASCII 空白切分字符串切片。
    ///
    /// 返回的迭代器会产出一些字符串切片，它们都是
    /// 原来字符串切片的子切片，由任意数量的 ASCII 空白分隔。
    ///
    /// 它使用的定义和 [`char::is_ascii_whitespace`] 相同。
    /// 要改为按 Unicode `Whitespace` 切分，请使用 [`split_whitespace`]。
    /// 注意，由于这个定义上的差异，即使 `s.is_ascii()`
    /// 是 `true`，`s.split_ascii_whitespace()` 的行为也会和 `s.split_whitespace()`
    /// 不同，只要 `s` 含有 U+000B 垂直制表符。
    ///
    /// [`split_whitespace`]: str::split_whitespace
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let mut iter = "A few words".split_ascii_whitespace();
    ///
    /// assert_eq!(Some("A"), iter.next());
    /// assert_eq!(Some("few"), iter.next());
    /// assert_eq!(Some("words"), iter.next());
    ///
    /// assert_eq!(None, iter.next());
    /// ```
    ///
    /// 各种 ASCII 空白都会被考虑
    /// （见 [`char::is_ascii_whitespace`]）：
    ///
    /// ```
    /// let mut iter = " Mary   had\ta little  \n\t lamb".split_ascii_whitespace();
    /// assert_eq!(Some("Mary"), iter.next());
    /// assert_eq!(Some("had"), iter.next());
    /// assert_eq!(Some("a"), iter.next());
    /// assert_eq!(Some("little"), iter.next());
    /// assert_eq!(Some("lamb"), iter.next());
    ///
    /// assert_eq!(None, iter.next());
    /// ```
    ///
    /// 如果字符串是空的或者全是 ASCII 空白，迭代器不会产出任何字符串切片：
    /// ```
    /// assert_eq!("".split_ascii_whitespace().next(), None);
    /// assert_eq!("   ".split_ascii_whitespace().next(), None);
    /// ```
    #[must_use = "this returns the split string as an iterator, \
                  without modifying the original"]
    #[stable(feature = "split_ascii_whitespace", since = "1.34.0")]
    #[inline]
    pub fn split_ascii_whitespace(&self) -> SplitAsciiWhitespace<'_> {
        let inner = self.as_bytes().split_ascii_whitespace().inner.map(UnsafeBytesToStr);
        SplitAsciiWhitespace { inner }
    }

    /// 返回一个迭代器，它以字符串切片的形式遍历一个字符串的各行。
    ///
    /// 行在行结束符处被切开，行结束符可以是换行符（`\n`），也可以是
    /// 一个回车符后面跟一个换行符（`\r\n`）。
    ///
    /// 行终止符不会包含在迭代器返回的各行里。
    ///
    /// 注意，任何回车符（`\r`），如果它后面没有立即
    /// 跟着换行符（`\n`），都不会切分一行。这些回车符
    /// 因此会被包含在产出的各行里。
    ///
    /// 最后一个行结束符是可选的。以一个行结束符结尾的字符串
    /// 返回的各行，和另一个相同但
    /// 没有最后那个行结束符的字符串返回的各行一样。
    ///
    /// 空字符串返回一个空迭代器。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let text = "foo\r\nbar\n\nbaz\r";
    /// let mut lines = text.lines();
    ///
    /// assert_eq!(Some("foo"), lines.next());
    /// assert_eq!(Some("bar"), lines.next());
    /// assert_eq!(Some(""), lines.next());
    /// // Trailing carriage return is included in the last line
    /// assert_eq!(Some("baz\r"), lines.next());
    ///
    /// assert_eq!(None, lines.next());
    /// ```
    ///
    /// 最后一行不需要任何结束符：
    ///
    /// ```
    /// let text = "foo\nbar\n\r\nbaz";
    /// let mut lines = text.lines();
    ///
    /// assert_eq!(Some("foo"), lines.next());
    /// assert_eq!(Some("bar"), lines.next());
    /// assert_eq!(Some(""), lines.next());
    /// assert_eq!(Some("baz"), lines.next());
    ///
    /// assert_eq!(None, lines.next());
    /// ```
    ///
    /// 空字符串返回一个空迭代器：
    ///
    /// ```
    /// let text = "";
    /// let mut lines = text.lines();
    ///
    /// assert_eq!(lines.next(), None);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn lines(&self) -> Lines<'_> {
        Lines(self.split_inclusive('\n').map(LinesMap))
    }

    /// 返回一个遍历字符串各行的迭代器。
    #[stable(feature = "rust1", since = "1.0.0")]
    #[deprecated(since = "1.4.0", note = "use lines() instead now", suggestion = "lines")]
    #[inline]
    #[allow(deprecated)]
    pub fn lines_any(&self) -> LinesAny<'_> {
        LinesAny(self.lines())
    }

    /// 返回一个 `u16` 迭代器，遍历按
    /// 本机字节序的 UTF-16 编码的字符串（不带字节序标记）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let text = "Zażółć gęślą jaźń";
    ///
    /// let utf8_len = text.len();
    /// let utf16_len = text.encode_utf16().count();
    ///
    /// assert!(utf16_len <= utf8_len);
    /// ```
    #[must_use = "this returns the encoded string as an iterator, \
                  without modifying the original"]
    #[stable(feature = "encode_utf16", since = "1.8.0")]
    pub fn encode_utf16(&self) -> EncodeUtf16<'_> {
        EncodeUtf16 { chars: self.chars(), extra: 0 }
    }

    /// 如果给定的模式匹配这个字符串切片的某个子切片，就返回 `true`，
    /// 也就是出现在这个字符串切片内部的情况。
    ///
    /// 如果不匹配，就返回 `false`。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let bananas = "bananas";
    ///
    /// assert!(bananas.contains("nana"));
    /// assert!(!bananas.contains("apples"));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn contains<P: Pattern>(&self, pat: P) -> bool {
        pat.is_contained_in(self)
    }

    /// 如果给定的模式匹配这个字符串切片的某个前缀，就返回 `true`，
    /// 也就是出现在这个字符串切片开头的情况。
    ///
    /// 如果不匹配，就返回 `false`。
    ///
    /// [模式][pattern]可以是一个 `&str`，这种情况下，如果
    /// 这个 `&str` 是这个字符串切片的前缀，这个函数就返回 true。
    ///
    /// [模式][pattern]也可以是一个 [`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    /// 这些只会和这个字符串切片的第一个字符进行比较。
    /// 关于 [`char`] 切片的行为，请看下面的第二个例子。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let bananas = "bananas";
    ///
    /// assert!(bananas.starts_with("bana"));
    /// assert!(!bananas.starts_with("nana"));
    /// ```
    ///
    /// ```
    /// let bananas = "bananas";
    ///
    /// // Note that both of these assert successfully.
    /// assert!(bananas.starts_with(&['b', 'a', 'n', 'a']));
    /// assert!(bananas.starts_with(&['a', 'b', 'c', 'd']));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "str_starts_with"]
    pub fn starts_with<P: Pattern>(&self, pat: P) -> bool {
        pat.is_prefix_of(self)
    }

    /// 如果给定的模式匹配这个字符串切片的某个后缀，就返回 `true`，
    /// 也就是匹配它末尾的那一段。
    ///
    /// 如果不匹配，就返回 `false`。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let bananas = "bananas";
    ///
    /// assert!(bananas.ends_with("anas"));
    /// assert!(!bananas.ends_with("nana"));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "str_ends_with"]
    pub fn ends_with<P: Pattern>(&self, pat: P) -> bool
    where
        for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
    {
        pat.is_suffix_of(self)
    }

    /// 返回这个字符串切片中第一个匹配该模式的字符的
    /// 字节下标。
    ///
    /// 如果模式不匹配，就返回 [`None`]。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 简单的模式：
    ///
    /// ```
    /// let s = "Löwe 老虎 Léopard Gepardi";
    ///
    /// assert_eq!(s.find('L'), Some(0));
    /// assert_eq!(s.find('é'), Some(14));
    /// assert_eq!(s.find("pard"), Some(17));
    /// ```
    ///
    /// 用无点风格（point-free style）和闭包写成的更复杂的模式：
    ///
    /// ```
    /// let s = "Löwe 老虎 Léopard";
    ///
    /// assert_eq!(s.find(char::is_whitespace), Some(5));
    /// assert_eq!(s.find(char::is_lowercase), Some(1));
    /// assert_eq!(s.find(|c: char| c.is_whitespace() || c.is_lowercase()), Some(1));
    /// assert_eq!(s.find(|c: char| (c < 'o') && (c > 'a')), Some(4));
    /// ```
    ///
    /// 没有找到模式：
    ///
    /// ```
    /// let s = "Löwe 老虎 Léopard";
    /// let x: &[_] = &['1', '2'];
    ///
    /// assert_eq!(s.find(x), None);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn find<P: Pattern>(&self, pat: P) -> Option<usize> {
        pat.into_searcher(self).next_match().map(|(i, _)| i)
    }

    /// 返回该模式在这个
    /// 字符串切片中最后一次匹配的第一个字符的字节下标。
    ///
    /// 如果模式不匹配，就返回 [`None`]。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 简单的模式：
    ///
    /// ```
    /// let s = "Löwe 老虎 Léopard Gepardi";
    ///
    /// assert_eq!(s.rfind('L'), Some(13));
    /// assert_eq!(s.rfind('é'), Some(14));
    /// assert_eq!(s.rfind("pard"), Some(24));
    /// ```
    ///
    /// 用闭包写成的更复杂的模式：
    ///
    /// ```
    /// let s = "Löwe 老虎 Léopard";
    ///
    /// assert_eq!(s.rfind(char::is_whitespace), Some(12));
    /// assert_eq!(s.rfind(char::is_lowercase), Some(20));
    /// ```
    ///
    /// 没有找到模式：
    ///
    /// ```
    /// let s = "Löwe 老虎 Léopard";
    /// let x: &[_] = &['1', '2'];
    ///
    /// assert_eq!(s.rfind(x), None);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn rfind<P: Pattern>(&self, pat: P) -> Option<usize>
    where
        for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
    {
        pat.into_searcher(self).next_match_back().map(|(i, _)| i)
    }

    /// 返回一个迭代器，它遍历这个字符串切片的子串，子串由
    /// 匹配某个模式的字符分隔。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// 如果没有任何匹配，整个字符串切片会作为迭代器中唯一的一项
    /// 被返回。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="iterator-behavior"></a>迭代器行为
    ///
    /// 如果模式允许反向搜索，并且正向/反向搜索产出的元素相同，返回的迭代器就是一个 [`DoubleEndedIterator`]。
    /// 对于某些模式来说确实如此，
    /// 例如 [`char`]，但 `&str` 不是。
    ///
    /// 如果模式允许反向搜索，但它的结果可能和
    /// 正向搜索的结果不同，可以使用 [`rsplit`] 方法。
    ///
    /// [`rsplit`]: str::rsplit
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 简单的模式：
    ///
    /// ```
    /// let v: Vec<&str> = "Mary had a little lamb".split(' ').collect();
    /// assert_eq!(v, ["Mary", "had", "a", "little", "lamb"]);
    ///
    /// let v: Vec<&str> = "".split('X').collect();
    /// assert_eq!(v, [""]);
    ///
    /// let v: Vec<&str> = "lionXXtigerXleopard".split('X').collect();
    /// assert_eq!(v, ["lion", "", "tiger", "leopard"]);
    ///
    /// let v: Vec<&str> = "lion::tiger::leopard".split("::").collect();
    /// assert_eq!(v, ["lion", "tiger", "leopard"]);
    ///
    /// let v: Vec<&str> = "AABBCC".split("DD").collect();
    /// assert_eq!(v, ["AABBCC"]);
    ///
    /// let v: Vec<&str> = "abc1def2ghi".split(char::is_numeric).collect();
    /// assert_eq!(v, ["abc", "def", "ghi"]);
    ///
    /// let v: Vec<&str> = "lionXtigerXleopard".split(char::is_uppercase).collect();
    /// assert_eq!(v, ["lion", "tiger", "leopard"]);
    /// ```
    ///
    /// 如果模式是一个字符切片，那么在其中任意一个字符每次出现的地方切分：
    ///
    /// ```
    /// let v: Vec<&str> = "2020-11-03 23:59".split(&['-', ' ', ':', '@'][..]).collect();
    /// assert_eq!(v, ["2020", "11", "03", "23", "59"]);
    /// ```
    ///
    /// 一个更复杂的模式，使用闭包：
    ///
    /// ```
    /// let v: Vec<&str> = "abc1defXghi".split(|c| c == '1' || c == 'X').collect();
    /// assert_eq!(v, ["abc", "def", "ghi"]);
    /// ```
    ///
    /// 如果一个字符串含有多个连续的分隔符，输出里
    /// 会出现空字符串：
    ///
    /// ```
    /// let x = "||||a||b|c".to_string();
    /// let d: Vec<_> = x.split('|').collect();
    ///
    /// assert_eq!(d, &["", "", "", "", "a", "", "b", "c"]);
    /// ```
    ///
    /// 连续的分隔符之间隔着空字符串。
    ///
    /// ```
    /// let x = "(///)".to_string();
    /// let d: Vec<_> = x.split('/').collect();
    ///
    /// assert_eq!(d, &["(", "", "", ")"]);
    /// ```
    ///
    /// 字符串开头或末尾的分隔符，旁边
    /// 是空字符串。
    ///
    /// ```
    /// let d: Vec<_> = "010".split("0").collect();
    /// assert_eq!(d, &["", "1", ""]);
    /// ```
    ///
    /// 当用空字符串作为分隔符时，它会把
    /// 字符串中的每个字符都分开，连同字符串的开头
    /// 和末尾。
    ///
    /// ```
    /// let f: Vec<_> = "rust".split("").collect();
    /// assert_eq!(f, &["", "r", "u", "s", "t", ""]);
    /// ```
    ///
    /// 当用空白作为分隔符时，连续的分隔符可能导致可能令人意外的
    /// 行为。下面这段代码是正确的：
    ///
    /// ```
    /// let x = "    a  b c".to_string();
    /// let d: Vec<_> = x.split(' ').collect();
    ///
    /// assert_eq!(d, &["", "", "", "", "a", "", "b", "c"]);
    /// ```
    ///
    /// 它*不会*给你：
    ///
    /// ```,ignore
    /// assert_eq!(d, &["a", "b", "c"]);
    /// ```
    ///
    /// 想要这种行为，请使用 [`split_whitespace`]。
    ///
    /// [`split_whitespace`]: str::split_whitespace
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn split<P: Pattern>(&self, pat: P) -> Split<'_, P> {
        Split(SplitInternal {
            start: 0,
            end: self.len(),
            matcher: pat.into_searcher(self),
            allow_trailing_empty: true,
            finished: false,
        })
    }

    /// 返回一个迭代器，它遍历这个字符串切片的子串，子串由
    /// 匹配某个模式的字符分隔。
    ///
    /// 它和 `split` 产生的迭代器的不同之处在于，`split_inclusive`
    /// 并把匹配到的部分作为子串的终止符留下。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v: Vec<&str> = "Mary had a little lamb\nlittle lamb\nlittle lamb."
    ///     .split_inclusive('\n').collect();
    /// assert_eq!(v, ["Mary had a little lamb\n", "little lamb\n", "little lamb."]);
    /// ```
    ///
    /// 如果这个字符串的最后一个元素被匹配到了，
    /// 那个元素会被视为它前面那个子串的终止符。
    /// 那个子串会是迭代器返回的最后一项。
    ///
    /// ```
    /// let v: Vec<&str> = "Mary had a little lamb\nlittle lamb\nlittle lamb.\n"
    ///     .split_inclusive('\n').collect();
    /// assert_eq!(v, ["Mary had a little lamb\n", "little lamb\n", "little lamb.\n"]);
    /// ```
    #[stable(feature = "split_inclusive", since = "1.51.0")]
    #[inline]
    pub fn split_inclusive<P: Pattern>(&self, pat: P) -> SplitInclusive<'_, P> {
        SplitInclusive(SplitInternal {
            start: 0,
            end: self.len(),
            matcher: pat.into_searcher(self),
            allow_trailing_empty: false,
            finished: false,
        })
    }

    /// 返回一个迭代器，它遍历给定字符串切片的子串，子串由
    /// 匹配某个模式的字符分隔，并按相反的顺序产出。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="iterator-behavior"></a>迭代器行为
    ///
    /// 返回的迭代器要求模式支持反向
    /// 搜索，并且如果正向/反向搜索产出的元素相同，它就是一个 [`DoubleEndedIterator`]；
    /// 这和本模块中其他迭代器的规则是一样的。
    ///
    /// 要从前往后迭代，可以使用 [`split`] 方法。
    ///
    /// [`split`]: str::split
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 简单的模式：
    ///
    /// ```
    /// let v: Vec<&str> = "Mary had a little lamb".rsplit(' ').collect();
    /// assert_eq!(v, ["lamb", "little", "a", "had", "Mary"]);
    ///
    /// let v: Vec<&str> = "".rsplit('X').collect();
    /// assert_eq!(v, [""]);
    ///
    /// let v: Vec<&str> = "lionXXtigerXleopard".rsplit('X').collect();
    /// assert_eq!(v, ["leopard", "tiger", "", "lion"]);
    ///
    /// let v: Vec<&str> = "lion::tiger::leopard".rsplit("::").collect();
    /// assert_eq!(v, ["leopard", "tiger", "lion"]);
    /// ```
    ///
    /// 一个更复杂的模式，使用闭包：
    ///
    /// ```
    /// let v: Vec<&str> = "abc1defXghi".rsplit(|c| c == '1' || c == 'X').collect();
    /// assert_eq!(v, ["ghi", "def", "abc"]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn rsplit<P: Pattern>(&self, pat: P) -> RSplit<'_, P>
    where
        for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
    {
        RSplit(self.split(pat).0)
    }

    /// 返回一个迭代器，它遍历给定字符串切片的子串，子串由
    /// 匹配某个模式的字符分隔。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// 和 [`split`] 等价，只不过如果末尾的子串
    /// 是空的，它会被跳过。
    ///
    /// [`split`]: str::split
    ///
    /// 这个方法可用于那种由模式*终止*
    /// 而不是由模式*分隔*的字符串数据。
    ///
    /// # <a id="iterator-behavior"></a>迭代器行为
    ///
    /// 如果模式允许反向搜索，并且正向/反向搜索产出的元素相同，返回的迭代器就是一个 [`DoubleEndedIterator`]。
    /// 对于某些模式来说确实如此，
    /// 例如 [`char`]，但 `&str` 不是。
    ///
    /// 如果模式允许反向搜索，但它的结果可能和
    /// 正向搜索的结果不同，可以使用 [`rsplit_terminator`] 方法。
    ///
    /// [`rsplit_terminator`]: str::rsplit_terminator
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v: Vec<&str> = "A.B.".split_terminator('.').collect();
    /// assert_eq!(v, ["A", "B"]);
    ///
    /// let v: Vec<&str> = "A..B..".split_terminator(".").collect();
    /// assert_eq!(v, ["A", "", "B", ""]);
    ///
    /// let v: Vec<&str> = "A.B:C.D".split_terminator(&['.', ':'][..]).collect();
    /// assert_eq!(v, ["A", "B", "C", "D"]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn split_terminator<P: Pattern>(&self, pat: P) -> SplitTerminator<'_, P> {
        SplitTerminator(SplitInternal { allow_trailing_empty: false, ..self.split(pat).0 })
    }

    /// 返回一个迭代器，它遍历 `self` 的子串，子串由匹配某个
    /// 模式的字符分隔，并按相反的顺序产出。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// 和 [`split`] 等价，只不过如果末尾的子串
    /// 是空的，它会被跳过。
    ///
    /// [`split`]: str::split
    ///
    /// 这个方法可用于那种由模式*终止*
    /// 而不是由模式*分隔*的字符串数据。
    ///
    /// # <a id="iterator-behavior"></a>迭代器行为
    ///
    /// 返回的迭代器要求模式支持
    /// 反向搜索，并且如果正向/反向搜索产出的元素相同，它就是双端的；
    /// 这和本模块中其他迭代器的规则是一样的。
    ///
    /// 要从前往后迭代，可以使用 [`split_terminator`]
    /// 方法。
    ///
    /// [`split_terminator`]: str::split_terminator
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v: Vec<&str> = "A.B.".rsplit_terminator('.').collect();
    /// assert_eq!(v, ["B", "A"]);
    ///
    /// let v: Vec<&str> = "A..B..".rsplit_terminator(".").collect();
    /// assert_eq!(v, ["", "B", "", "A"]);
    ///
    /// let v: Vec<&str> = "A.B:C.D".rsplit_terminator(&['.', ':'][..]).collect();
    /// assert_eq!(v, ["D", "C", "B", "A"]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn rsplit_terminator<P: Pattern>(&self, pat: P) -> RSplitTerminator<'_, P>
    where
        for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
    {
        RSplitTerminator(self.split_terminator(pat).0)
    }

    /// 返回一个迭代器，它遍历给定字符串切片的子串，由某个
    /// 模式分隔，最多返回 `n` 项。
    ///
    /// 如果返回了 `n` 个子串，那么最后一个子串（第 `n` 个子串）
    /// 会包含这个字符串的剩余部分。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="iterator-behavior"></a>迭代器行为
    ///
    /// 返回的迭代器不会是双端的，因为
    /// 支持双端并不高效。
    ///
    /// 如果模式允许反向搜索，可以使用 [`rsplitn`]
    /// 方法。
    ///
    /// [`rsplitn`]: str::rsplitn
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 简单的模式：
    ///
    /// ```
    /// let v: Vec<&str> = "Mary had a little lambda".splitn(3, ' ').collect();
    /// assert_eq!(v, ["Mary", "had", "a little lambda"]);
    ///
    /// let v: Vec<&str> = "lionXXtigerXleopard".splitn(3, "X").collect();
    /// assert_eq!(v, ["lion", "", "tigerXleopard"]);
    ///
    /// let v: Vec<&str> = "abcXdef".splitn(1, 'X').collect();
    /// assert_eq!(v, ["abcXdef"]);
    ///
    /// let v: Vec<&str> = "".splitn(1, 'X').collect();
    /// assert_eq!(v, [""]);
    /// ```
    ///
    /// 一个更复杂的模式，使用闭包：
    ///
    /// ```
    /// let v: Vec<&str> = "abc1defXghi".splitn(2, |c| c == '1' || c == 'X').collect();
    /// assert_eq!(v, ["abc", "defXghi"]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn splitn<P: Pattern>(&self, n: usize, pat: P) -> SplitN<'_, P> {
        SplitN(SplitNInternal { iter: self.split(pat).0, count: n })
    }

    /// 返回一个迭代器，它遍历这个字符串切片的子串，子串由某个
    /// 模式分隔，从字符串的末尾开始，最多返回
    /// `n` 项。
    ///
    /// 如果返回了 `n` 个子串，那么最后一个子串（第 `n` 个子串）
    /// 会包含这个字符串的剩余部分。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="iterator-behavior"></a>迭代器行为
    ///
    /// 返回的迭代器不会是双端的，因为支持
    /// 双端并不高效。
    ///
    /// 要从前往后切分，可以使用 [`splitn`] 方法。
    ///
    /// [`splitn`]: str::splitn
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 简单的模式：
    ///
    /// ```
    /// let v: Vec<&str> = "Mary had a little lamb".rsplitn(3, ' ').collect();
    /// assert_eq!(v, ["lamb", "little", "Mary had a"]);
    ///
    /// let v: Vec<&str> = "lionXXtigerXleopard".rsplitn(3, 'X').collect();
    /// assert_eq!(v, ["leopard", "tiger", "lionX"]);
    ///
    /// let v: Vec<&str> = "lion::tiger::leopard".rsplitn(2, "::").collect();
    /// assert_eq!(v, ["leopard", "lion::tiger"]);
    /// ```
    ///
    /// 一个更复杂的模式，使用闭包：
    ///
    /// ```
    /// let v: Vec<&str> = "abc1defXghi".rsplitn(2, |c| c == '1' || c == 'X').collect();
    /// assert_eq!(v, ["ghi", "abc1def"]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn rsplitn<P: Pattern>(&self, n: usize, pat: P) -> RSplitN<'_, P>
    where
        for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
    {
        RSplitN(self.splitn(n, pat).0)
    }

    /// 在指定的分隔符第一次出现的位置切分这个字符串，并
    /// 返回分隔符之前的前缀和分隔符之后的后缀。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!("cfg".split_once('='), None);
    /// assert_eq!("cfg=".split_once('='), Some(("cfg", "")));
    /// assert_eq!("cfg=foo".split_once('='), Some(("cfg", "foo")));
    /// assert_eq!("cfg=foo=bar".split_once('='), Some(("cfg", "foo=bar")));
    /// ```
    #[stable(feature = "str_split_once", since = "1.52.0")]
    #[inline]
    pub fn split_once<P: Pattern>(&self, delimiter: P) -> Option<(&'_ str, &'_ str)> {
        let (start, end) = delimiter.into_searcher(self).next_match()?;
        // SAFETY: `Searcher` is known to return valid indices.
        unsafe { Some((self.get_unchecked(..start), self.get_unchecked(end..))) }
    }

    /// 在指定的分隔符最后一次出现的位置切分这个字符串，并
    /// 返回分隔符之前的前缀和分隔符之后的后缀。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!("cfg".rsplit_once('='), None);
    /// assert_eq!("cfg=".rsplit_once('='), Some(("cfg", "")));
    /// assert_eq!("cfg=foo".rsplit_once('='), Some(("cfg", "foo")));
    /// assert_eq!("cfg=foo=bar".rsplit_once('='), Some(("cfg=foo", "bar")));
    /// ```
    #[stable(feature = "str_split_once", since = "1.52.0")]
    #[inline]
    pub fn rsplit_once<P: Pattern>(&self, delimiter: P) -> Option<(&'_ str, &'_ str)>
    where
        for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
    {
        let (start, end) = delimiter.into_searcher(self).next_match_back()?;
        // SAFETY: `Searcher` is known to return valid indices.
        unsafe { Some((self.get_unchecked(..start), self.get_unchecked(end..))) }
    }

    /// 返回一个迭代器，它遍历某个模式在给定的
    /// 字符串切片中互不重叠的匹配。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="iterator-behavior"></a>迭代器行为
    ///
    /// 如果模式允许反向搜索，并且正向/反向搜索产出的元素相同，返回的迭代器就是一个 [`DoubleEndedIterator`]。
    /// 对于某些模式来说确实如此，
    /// 例如 [`char`]，但 `&str` 不是。
    ///
    /// 如果模式允许反向搜索，但它的结果可能和
    /// 正向搜索的结果不同，可以使用 [`rmatches`] 方法。
    ///
    /// [`rmatches`]: str::rmatches
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v: Vec<&str> = "abcXXXabcYYYabc".matches("abc").collect();
    /// assert_eq!(v, ["abc", "abc", "abc"]);
    ///
    /// let v: Vec<&str> = "1abc2abc3".matches(char::is_numeric).collect();
    /// assert_eq!(v, ["1", "2", "3"]);
    /// ```
    #[stable(feature = "str_matches", since = "1.2.0")]
    #[inline]
    pub fn matches<P: Pattern>(&self, pat: P) -> Matches<'_, P> {
        Matches(MatchesInternal(pat.into_searcher(self)))
    }

    /// 返回一个迭代器，它遍历某个模式在这个字符串切片中
    /// 互不重叠的匹配，按相反的顺序产出。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="iterator-behavior"></a>迭代器行为
    ///
    /// 返回的迭代器要求模式支持反向搜索，
    /// 并且如果正向/反向搜索产出的元素相同，它就是一个 [`DoubleEndedIterator`]；
    /// 这和本模块中其他匹配迭代器的规则是一样的。
    ///
    /// 要从前往后迭代，可以使用 [`matches`] 方法。
    ///
    /// [`matches`]: str::matches
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v: Vec<&str> = "abcXXXabcYYYabc".rmatches("abc").collect();
    /// assert_eq!(v, ["abc", "abc", "abc"]);
    ///
    /// let v: Vec<&str> = "1abc2abc3".rmatches(char::is_numeric).collect();
    /// assert_eq!(v, ["3", "2", "1"]);
    /// ```
    #[stable(feature = "str_matches", since = "1.2.0")]
    #[inline]
    pub fn rmatches<P: Pattern>(&self, pat: P) -> RMatches<'_, P>
    where
        for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
    {
        RMatches(self.matches(pat).0)
    }

    /// 返回一个迭代器，它遍历某个模式在这个字符串切片中
    /// 互不重叠的匹配，以及匹配开始处的下标。
    ///
    /// 对于 `pat` 在 `self` 中相互重叠的匹配，只返回
    /// 对应第一个匹配的那些下标。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="iterator-behavior"></a>迭代器行为
    ///
    /// 如果模式允许反向搜索，并且正向/反向搜索产出的元素相同，返回的迭代器就是一个 [`DoubleEndedIterator`]。
    /// 对于某些模式来说确实如此，
    /// 例如 [`char`]，但 `&str` 不是。
    ///
    /// 如果模式允许反向搜索，但它的结果可能和
    /// 正向搜索的结果不同，可以使用 [`rmatch_indices`] 方法。
    ///
    /// [`rmatch_indices`]: str::rmatch_indices
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v: Vec<_> = "abcXXXabcYYYabc".match_indices("abc").collect();
    /// assert_eq!(v, [(0, "abc"), (6, "abc"), (12, "abc")]);
    ///
    /// let v: Vec<_> = "1abcabc2".match_indices("abc").collect();
    /// assert_eq!(v, [(1, "abc"), (4, "abc")]);
    ///
    /// let v: Vec<_> = "ababa".match_indices("aba").collect();
    /// assert_eq!(v, [(0, "aba")]); // only the first `aba`
    /// ```
    #[stable(feature = "str_match_indices", since = "1.5.0")]
    #[inline]
    pub fn match_indices<P: Pattern>(&self, pat: P) -> MatchIndices<'_, P> {
        MatchIndices(MatchIndicesInternal(pat.into_searcher(self)))
    }

    /// 返回一个迭代器，它遍历某个模式在 `self` 中
    /// 互不重叠的匹配，按相反的顺序产出，并带上匹配的下标。
    ///
    /// 对于 `pat` 在 `self` 中相互重叠的匹配，只返回
    /// 对应最后一个匹配的那些下标。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="iterator-behavior"></a>迭代器行为
    ///
    /// 返回的迭代器要求模式支持反向搜索，
    /// 并且如果正向/反向搜索产出的元素相同，它就是一个 [`DoubleEndedIterator`]；
    /// 这和本模块中其他匹配迭代器的规则是一样的。
    ///
    /// 要从前往后迭代，可以使用 [`match_indices`] 方法。
    ///
    /// [`match_indices`]: str::match_indices
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v: Vec<_> = "abcXXXabcYYYabc".rmatch_indices("abc").collect();
    /// assert_eq!(v, [(12, "abc"), (6, "abc"), (0, "abc")]);
    ///
    /// let v: Vec<_> = "1abcabc2".rmatch_indices("abc").collect();
    /// assert_eq!(v, [(4, "abc"), (1, "abc")]);
    ///
    /// let v: Vec<_> = "ababa".rmatch_indices("aba").collect();
    /// assert_eq!(v, [(2, "aba")]); // only the last `aba`
    /// ```
    #[stable(feature = "str_match_indices", since = "1.5.0")]
    #[inline]
    pub fn rmatch_indices<P: Pattern>(&self, pat: P) -> RMatchIndices<'_, P>
    where
        for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
    {
        RMatchIndices(self.match_indices(pat).0)
    }

    /// 返回一个去掉了开头和末尾空白的字符串切片。
    ///
    /// 这里的“空白”是按照 Unicode 派生核心属性
    /// `White_Space` 定义的，它包括换行符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "\n Hello\tworld\t\n";
    ///
    /// assert_eq!("Hello\tworld", s.trim());
    /// ```
    #[inline]
    #[must_use = "this returns the trimmed string as a slice, \
                  without modifying the original"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "str_trim"]
    pub fn trim(&self) -> &str {
        self.trim_matches(char::is_whitespace)
    }

    /// 返回一个去掉了开头空白的字符串切片。
    ///
    /// 这里的“空白”是按照 Unicode 派生核心属性
    /// `White_Space` 定义的，它包括换行符。
    ///
    /// # <a id="text-directionality"></a>文本方向
    ///
    /// 字符串是一个字节序列。这里的 `start` 指的是这个字节串的第一个
    /// 位置；对于像英语或俄语这样从左到右的语言，
    /// 这会是左边，而对于像阿拉伯语或希伯来语这样从右到左的语言，
    /// 这会是右边。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let s = "\n Hello\tworld\t\n";
    /// assert_eq!("Hello\tworld\t\n", s.trim_start());
    /// ```
    ///
    /// 方向：
    ///
    /// ```
    /// let s = "  English  ";
    /// assert!(Some('E') == s.trim_start().chars().next());
    ///
    /// let s = "  עברית  ";
    /// assert!(Some('ע') == s.trim_start().chars().next());
    /// ```
    #[inline]
    #[must_use = "this returns the trimmed string as a new slice, \
                  without modifying the original"]
    #[stable(feature = "trim_direction", since = "1.30.0")]
    #[rustc_diagnostic_item = "str_trim_start"]
    pub fn trim_start(&self) -> &str {
        self.trim_start_matches(char::is_whitespace)
    }

    /// 返回一个去掉了末尾空白的字符串切片。
    ///
    /// 这里的“空白”是按照 Unicode 派生的
    /// `White_Space` 定义的，它包括换行符。
    ///
    /// # <a id="text-directionality"></a>文本方向
    ///
    /// 字符串是一个字节序列。这里的 `end` 指的是这个字节串的最后一个
    /// 位置；对于像英语或俄语这样从左到右的语言，
    /// 这会是右边，而对于像阿拉伯语或希伯来语这样从右到左的语言，
    /// 这会是左边。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let s = "\n Hello\tworld\t\n";
    /// assert_eq!("\n Hello\tworld", s.trim_end());
    /// ```
    ///
    /// 方向：
    ///
    /// ```
    /// let s = "  English  ";
    /// assert!(Some('h') == s.trim_end().chars().rev().next());
    ///
    /// let s = "  עברית  ";
    /// assert!(Some('ת') == s.trim_end().chars().rev().next());
    /// ```
    #[inline]
    #[must_use = "this returns the trimmed string as a new slice, \
                  without modifying the original"]
    #[stable(feature = "trim_direction", since = "1.30.0")]
    #[rustc_diagnostic_item = "str_trim_end"]
    pub fn trim_end(&self) -> &str {
        self.trim_end_matches(char::is_whitespace)
    }

    /// 返回一个去掉了开头空白的字符串切片。
    ///
    /// 这里的“空白”是按照 Unicode 的派生
    /// 核心属性 `White_Space` 定义的。
    ///
    /// # <a id="text-directionality"></a>文本方向
    ///
    /// 字符串是一个字节序列。这里的“左”指的是这个字节串的第一个
    /// 位置；对于像阿拉伯语或希伯来语这样
    /// “从右到左”而不是“从左到右”的语言，这会是
    /// *右*边，而不是左边。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let s = " Hello\tworld\t";
    ///
    /// assert_eq!("Hello\tworld\t", s.trim_left());
    /// ```
    ///
    /// 方向：
    ///
    /// ```
    /// let s = "  English";
    /// assert!(Some('E') == s.trim_left().chars().next());
    ///
    /// let s = "  עברית";
    /// assert!(Some('ע') == s.trim_left().chars().next());
    /// ```
    #[must_use = "this returns the trimmed string as a new slice, \
                  without modifying the original"]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[deprecated(since = "1.33.0", note = "superseded by `trim_start`", suggestion = "trim_start")]
    pub fn trim_left(&self) -> &str {
        self.trim_start()
    }

    /// 返回一个去掉了末尾空白的字符串切片。
    ///
    /// 这里的“空白”是按照 Unicode 的派生
    /// 核心属性 `White_Space` 定义的。
    ///
    /// # <a id="text-directionality"></a>文本方向
    ///
    /// 字符串是一个字节序列。这里的“右”指的是这个字节串的最后一个
    /// 位置；对于像阿拉伯语或希伯来语这样
    /// “从右到左”而不是“从左到右”的语言，这会是
    /// *左*边，而不是右边。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let s = " Hello\tworld\t";
    ///
    /// assert_eq!(" Hello\tworld", s.trim_right());
    /// ```
    ///
    /// 方向：
    ///
    /// ```
    /// let s = "English  ";
    /// assert!(Some('h') == s.trim_right().chars().rev().next());
    ///
    /// let s = "עברית  ";
    /// assert!(Some('ת') == s.trim_right().chars().rev().next());
    /// ```
    #[must_use = "this returns the trimmed string as a new slice, \
                  without modifying the original"]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[deprecated(since = "1.33.0", note = "superseded by `trim_end`", suggestion = "trim_end")]
    pub fn trim_right(&self) -> &str {
        self.trim_end()
    }

    /// 返回一个字符串切片，其中所有匹配某个
    /// 模式的前缀和后缀都已被反复去掉。
    ///
    /// [模式][pattern]可以是一个 [`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 简单的模式：
    ///
    /// ```
    /// assert_eq!("11foo1bar11".trim_matches('1'), "foo1bar");
    /// assert_eq!("123foo1bar123".trim_matches(char::is_numeric), "foo1bar");
    ///
    /// let x: &[_] = &['1', '2'];
    /// assert_eq!("12foo1bar12".trim_matches(x), "foo1bar");
    /// ```
    ///
    /// 一个更复杂的模式，使用闭包：
    ///
    /// ```
    /// assert_eq!("1foo1barXX".trim_matches(|c| c == '1' || c == 'X'), "foo1bar");
    /// ```
    #[must_use = "this returns the trimmed string as a new slice, \
                  without modifying the original"]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn trim_matches<P: Pattern>(&self, pat: P) -> &str
    where
        for<'a> P::Searcher<'a>: DoubleEndedSearcher<'a>,
    {
        let mut i = 0;
        let mut j = 0;
        let mut matcher = pat.into_searcher(self);
        if let Some((a, b)) = matcher.next_reject() {
            i = a;
            j = b; // Remember earliest known match, correct it below if
            // last match is different
        }
        if let Some((_, b)) = matcher.next_reject_back() {
            j = b;
        }
        // SAFETY: `Searcher` is known to return valid indices.
        unsafe { self.get_unchecked(i..j) }
    }

    /// 返回一个字符串切片，其中所有匹配某个模式的前缀
    /// 都已被反复去掉。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="text-directionality"></a>文本方向
    ///
    /// 字符串是一个字节序列。这里的 `start` 指的是这个字节串的第一个
    /// 位置；对于像英语或俄语这样从左到右的语言，
    /// 这会是左边，而对于像阿拉伯语或希伯来语这样从右到左的语言，
    /// 这会是右边。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!("11foo1bar11".trim_start_matches('1'), "foo1bar11");
    /// assert_eq!("123foo1bar123".trim_start_matches(char::is_numeric), "foo1bar123");
    ///
    /// let x: &[_] = &['1', '2'];
    /// assert_eq!("12foo1bar12".trim_start_matches(x), "foo1bar12");
    /// ```
    #[must_use = "this returns the trimmed string as a new slice, \
                  without modifying the original"]
    #[stable(feature = "trim_direction", since = "1.30.0")]
    pub fn trim_start_matches<P: Pattern>(&self, pat: P) -> &str {
        let mut i = self.len();
        let mut matcher = pat.into_searcher(self);
        if let Some((a, _)) = matcher.next_reject() {
            i = a;
        }
        // SAFETY: `Searcher` is known to return valid indices.
        unsafe { self.get_unchecked(i..self.len()) }
    }

    /// 返回一个去掉了前缀的字符串切片。
    ///
    /// 如果这个字符串以模式 `prefix` 开头，就返回前缀之后的子串，
    /// 包在 `Some` 里。和 [`trim_start_matches`] 不同，这个方法只去掉前缀一次。
    ///
    /// 如果这个字符串不以 `prefix` 开头，就返回 `None`。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    /// [`trim_start_matches`]: Self::trim_start_matches
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!("foo:bar".strip_prefix("foo:"), Some("bar"));
    /// assert_eq!("foo:bar".strip_prefix("bar"), None);
    /// assert_eq!("foofoo".strip_prefix("foo"), Some("foo"));
    /// ```
    #[must_use = "this returns the remaining substring as a new slice, \
                  without modifying the original"]
    #[stable(feature = "str_strip", since = "1.45.0")]
    pub fn strip_prefix<P: Pattern>(&self, prefix: P) -> Option<&str> {
        prefix.strip_prefix_of(self)
    }

    /// 返回一个去掉了后缀的字符串切片。
    ///
    /// 如果这个字符串以模式 `suffix` 结尾，就返回后缀之前的子串，
    /// 包在 `Some` 里。和 [`trim_end_matches`] 不同，这个方法只去掉后缀一次。
    ///
    /// 如果这个字符串不以 `suffix` 结尾，就返回 `None`。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    /// [`trim_end_matches`]: Self::trim_end_matches
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!("bar:foo".strip_suffix(":foo"), Some("bar"));
    /// assert_eq!("bar:foo".strip_suffix("bar"), None);
    /// assert_eq!("foofoo".strip_suffix("foo"), Some("foo"));
    /// ```
    #[must_use = "this returns the remaining substring as a new slice, \
                  without modifying the original"]
    #[stable(feature = "str_strip", since = "1.45.0")]
    pub fn strip_suffix<P: Pattern>(&self, suffix: P) -> Option<&str>
    where
        for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
    {
        suffix.strip_suffix_of(self)
    }

    /// 返回一个去掉了前缀和后缀的字符串切片。
    ///
    /// 如果这个字符串以模式 `prefix` 开头，并且以
    /// 模式 `suffix` 结尾，而且前缀和后缀不重叠，就返回
    /// 前缀之后、后缀之前的子串，包在 `Some` 里。
    /// 和 [`trim_start_matches`] 和 [`trim_end_matches`] 不同，这个方法对前缀
    /// 和后缀都只去掉一次。
    ///
    /// 如果这个字符串不以 `prefix` 开头，不以 `suffix` 结尾，
    /// 或者前缀和后缀在这个字符串中重叠，就返回 `None`。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    /// [`trim_start_matches`]: Self::trim_start_matches
    /// [`trim_end_matches`]: Self::trim_end_matches
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!("bar:hello:foo".strip_circumfix("bar:", ":foo"), Some("hello"));
    /// assert_eq!("bar:foo".strip_circumfix("foo", "foo"), None);
    /// assert_eq!("foo:bar;".strip_circumfix("foo:", ';'), Some("bar"));
    /// assert_eq!("foo:bar:baz".strip_circumfix("foo:bar:", ":bar:baz"), None);
    /// ```
    #[must_use = "this returns the remaining substring as a new slice, \
                  without modifying the original"]
    #[stable(feature = "strip_circumfix", since = "1.98.0")]
    pub fn strip_circumfix<P: Pattern, S: Pattern>(&self, prefix: P, suffix: S) -> Option<&str>
    where
        for<'a> S::Searcher<'a>: ReverseSearcher<'a>,
    {
        self.strip_prefix(prefix)?.strip_suffix(suffix)
    }

    /// 返回一个去掉了可选前缀的字符串切片。
    ///
    /// 如果这个字符串以模式 `prefix` 开头，就返回前缀之后的子串。
    /// 和 [`strip_prefix`] 不同，这个方法总是返回 `&str`，方便链式调用，
    /// 而不是返回 [`Option<&str>`]。
    ///
    /// 如果这个字符串不以 `prefix` 开头，就原样返回原来的字符串。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    /// [`strip_prefix`]: Self::strip_prefix
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // Prefix present - removes it
    /// assert_eq!("foo:bar".trim_prefix("foo:"), "bar");
    /// assert_eq!("foofoo".trim_prefix("foo"), "foo");
    ///
    /// // Prefix absent - returns original string
    /// assert_eq!("foo:bar".trim_prefix("bar"), "foo:bar");
    ///
    /// // Method chaining example
    /// assert_eq!("<https://example.com/>".trim_prefix('<').trim_suffix('>'), "https://example.com/");
    /// ```
    #[must_use = "this returns the remaining substring as a new slice, \
                  without modifying the original"]
    #[stable(feature = "trim_prefix_suffix", since = "1.100.0")]
    pub fn trim_prefix<P: Pattern>(&self, prefix: P) -> &str {
        prefix.strip_prefix_of(self).unwrap_or(self)
    }

    /// 返回一个去掉了可选后缀的字符串切片。
    ///
    /// 如果这个字符串以模式 `suffix` 结尾，就返回后缀之前的子串。
    /// 和 [`strip_suffix`] 不同，这个方法总是返回 `&str`，方便链式调用，
    /// 而不是返回 [`Option<&str>`]。
    ///
    /// 如果这个字符串不以 `suffix` 结尾，就原样返回原来的字符串。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    /// [`strip_suffix`]: Self::strip_suffix
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // Suffix present - removes it
    /// assert_eq!("bar:foo".trim_suffix(":foo"), "bar");
    /// assert_eq!("foofoo".trim_suffix("foo"), "foo");
    ///
    /// // Suffix absent - returns original string
    /// assert_eq!("bar:foo".trim_suffix("bar"), "bar:foo");
    ///
    /// // Method chaining example
    /// assert_eq!("<https://example.com/>".trim_prefix('<').trim_suffix('>'), "https://example.com/");
    /// ```
    #[must_use = "this returns the remaining substring as a new slice, \
                  without modifying the original"]
    #[stable(feature = "trim_prefix_suffix", since = "1.100.0")]
    pub fn trim_suffix<P: Pattern>(&self, suffix: P) -> &str
    where
        for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
    {
        suffix.strip_suffix_of(self).unwrap_or(self)
    }

    /// 返回一个字符串切片，其中所有匹配某个模式的后缀
    /// 都已被反复去掉。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="text-directionality"></a>文本方向
    ///
    /// 字符串是一个字节序列。这里的 `end` 指的是这个字节串的最后一个
    /// 位置；对于像英语或俄语这样从左到右的语言，
    /// 这会是右边，而对于像阿拉伯语或希伯来语这样从右到左的语言，
    /// 这会是左边。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 简单的模式：
    ///
    /// ```
    /// assert_eq!("11foo1bar11".trim_end_matches('1'), "11foo1bar");
    /// assert_eq!("123foo1bar123".trim_end_matches(char::is_numeric), "123foo1bar");
    ///
    /// let x: &[_] = &['1', '2'];
    /// assert_eq!("12foo1bar12".trim_end_matches(x), "12foo1bar");
    /// ```
    ///
    /// 一个更复杂的模式，使用闭包：
    ///
    /// ```
    /// assert_eq!("1fooX".trim_end_matches(|c| c == '1' || c == 'X'), "1foo");
    /// ```
    #[must_use = "this returns the trimmed string as a new slice, \
                  without modifying the original"]
    #[stable(feature = "trim_direction", since = "1.30.0")]
    pub fn trim_end_matches<P: Pattern>(&self, pat: P) -> &str
    where
        for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
    {
        let mut j = 0;
        let mut matcher = pat.into_searcher(self);
        if let Some((_, b)) = matcher.next_reject_back() {
            j = b;
        }
        // SAFETY: `Searcher` is known to return valid indices.
        unsafe { self.get_unchecked(0..j) }
    }

    /// 返回一个字符串切片，其中所有匹配某个模式的前缀
    /// 都已被反复去掉。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="text-directionality"></a>文本方向
    ///
    /// 字符串是一个字节序列。这里的“左”指的是这个字节串的第一个
    /// 位置；对于像阿拉伯语或希伯来语这样
    /// “从右到左”而不是“从左到右”的语言，这会是
    /// *右*边，而不是左边。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!("11foo1bar11".trim_left_matches('1'), "foo1bar11");
    /// assert_eq!("123foo1bar123".trim_left_matches(char::is_numeric), "foo1bar123");
    ///
    /// let x: &[_] = &['1', '2'];
    /// assert_eq!("12foo1bar12".trim_left_matches(x), "foo1bar12");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[deprecated(
        since = "1.33.0",
        note = "superseded by `trim_start_matches`",
        suggestion = "trim_start_matches"
    )]
    pub fn trim_left_matches<P: Pattern>(&self, pat: P) -> &str {
        self.trim_start_matches(pat)
    }

    /// 返回一个字符串切片，其中所有匹配某个模式的后缀
    /// 都已被反复去掉。
    ///
    /// [模式][pattern]可以是一个 `&str`、[`char`]、一个 [`char`] 切片，或者一个
    /// 判断某个字符是否匹配的函数或闭包。
    ///
    /// [`char`]: prim@char
    /// [pattern]: self::pattern
    ///
    /// # <a id="text-directionality"></a>文本方向
    ///
    /// 字符串是一个字节序列。这里的“右”指的是这个字节串的最后一个
    /// 位置；对于像阿拉伯语或希伯来语这样
    /// “从右到左”而不是“从左到右”的语言，这会是
    /// *左*边，而不是右边。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 简单的模式：
    ///
    /// ```
    /// assert_eq!("11foo1bar11".trim_right_matches('1'), "11foo1bar");
    /// assert_eq!("123foo1bar123".trim_right_matches(char::is_numeric), "123foo1bar");
    ///
    /// let x: &[_] = &['1', '2'];
    /// assert_eq!("12foo1bar12".trim_right_matches(x), "12foo1bar");
    /// ```
    ///
    /// 一个更复杂的模式，使用闭包：
    ///
    /// ```
    /// assert_eq!("1fooX".trim_right_matches(|c| c == '1' || c == 'X'), "1foo");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[deprecated(
        since = "1.33.0",
        note = "superseded by `trim_end_matches`",
        suggestion = "trim_end_matches"
    )]
    pub fn trim_right_matches<P: Pattern>(&self, pat: P) -> &str
    where
        for<'a> P::Searcher<'a>: ReverseSearcher<'a>,
    {
        self.trim_end_matches(pat)
    }

    /// 把这个字符串切片解析成另一种类型。
    ///
    /// 因为 `parse` 非常通用，它可能会给类型
    /// 推断带来问题。因此，`parse` 是你少数几次会看到
    /// 那个被亲切地称为“turbofish”（涡轮鱼）的语法 `::<>` 的地方之一。这
    /// 能帮助推断算法明白你具体想要
    /// 解析成哪种类型。
    ///
    /// `parse` 可以解析成任何实现了 [`FromStr`] trait 的类型。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果不可能把这个字符串切片解析成想要的类型，就会返回 [`Err`]；
    /// 这就是解析失败的情况。
    ///
    /// [`Err`]: FromStr::Err
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let four: u32 = "4".parse().unwrap();
    ///
    /// assert_eq!(4, four);
    /// ```
    ///
    /// 用“turbofish”代替给 `four` 标注类型：
    ///
    /// ```
    /// let four = "4".parse::<u32>();
    ///
    /// assert_eq!(Ok(4), four);
    /// ```
    ///
    /// 解析失败：
    ///
    /// ```
    /// let nope = "j".parse::<u32>();
    ///
    /// assert!(nope.is_err());
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn parse<F: FromStr>(&self) -> Result<F, F::Err> {
        FromStr::from_str(self)
    }

    /// 检查这个字符串里的所有字符是否都在 ASCII 范围内。
    ///
    /// 空字符串会返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let ascii = "hello!\n";
    /// let non_ascii = "Grüße, Jürgen ❤";
    ///
    /// assert!(ascii.is_ascii());
    /// assert!(!non_ascii.is_ascii());
    /// ```
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_slice_is_ascii", since = "1.74.0")]
    #[must_use]
    #[inline]
    pub const fn is_ascii(&self) -> bool {
        // We can treat each byte as character here: all multibyte characters
        // start with a byte that is not in the ASCII range, so we will stop
        // there already.
        self.as_bytes().is_ascii()
    }

    /// 如果这个字符串切片 [`is_ascii`](Self::is_ascii)，就把它作为一个
    /// [ASCII 字符](`ascii::Char`) 切片返回，否则返回 `None`。
    #[unstable(feature = "ascii_char", issue = "110998")]
    #[must_use]
    #[inline]
    pub const fn as_ascii(&self) -> Option<&[ascii::Char]> {
        // Like in `is_ascii`, we can work on the bytes directly.
        self.as_bytes().as_ascii()
    }

    /// 把这个字符串切片转换成一个 [ASCII 字符](ascii::Char) 切片，
    /// 不检查它们是否有效。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个字符串中的每个字符都必须是 ASCII，否则这就是 UB（未定义行为）。
    #[unstable(feature = "ascii_char", issue = "110998")]
    #[must_use]
    #[inline]
    pub const unsafe fn as_ascii_unchecked(&self) -> &[ascii::Char] {
        assert_unsafe_precondition!(
            check_library_ub,
            "as_ascii_unchecked requires that the string is valid ASCII",
            (it: &str = self) => it.is_ascii()
        );

        // SAFETY: the caller promised that every byte of this string slice
        // is ASCII.
        unsafe { self.as_bytes().as_ascii_unchecked() }
    }

    /// 检查两个字符串在忽略 ASCII 大小写的情况下是否相同。
    ///
    /// 和 `to_ascii_lowercase(a) == to_ascii_lowercase(b)` 一样，
    /// 但不需要分配内存和复制临时值。
    ///
    /// 对于能正确处理 Unicode 的不区分大小写的匹配，请考虑
    /// [`str::eq_ignore_case_unnormalized`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert!("Ferris".eq_ignore_ascii_case("FERRIS"));
    /// assert!("Ferrös".eq_ignore_ascii_case("FERRöS"));
    /// assert!(!"Ferrös".eq_ignore_ascii_case("FERRÖS"));
    /// ```
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_eq_ignore_ascii_case", since = "1.89.0")]
    #[must_use]
    #[inline]
    pub const fn eq_ignore_ascii_case(&self, other: &str) -> bool {
        self.as_bytes().eq_ignore_ascii_case(other.as_bytes())
    }

    /// 按照 Unicode 标准第 3 章中的
    /// [定义 144][Definition 144]，检查两个字符串是否大小写无关地匹配。
    ///
    /// [Definition 144]: https://www.unicode.org/versions/latest/core-spec/chapter-3/#G53513
    ///
    /// 和 `a.to_casefold_unnormalized() == b.to_casefold_unnormalized()` 一样，
    /// 但不需要分配内存。关于大小写折叠的更多信息，
    /// 请参阅那个方法的文档以及 [`char::to_casefold_unnormalized()`]
    /// 的文档。
    ///
    /// 不进行任何[规范化][normalization]（例如 NFC），所以在视觉上和语义上相同的字符串
    /// 仍可能比较出不相等。例如，`"Å"`（U+00C5，带圆圈的大写拉丁字母 A）
    /// 会被认为和 `"Å"`（A 后面跟着 U+030A 组合用圆圈）不同，
    /// 尽管 Unicode 认为它们是规范等价的。
    ///
    /// 此外，这个方法和语言/地区无关，
    /// 所以土耳其语和阿塞拜疆语中 I/ı/İ/i 的特殊行为不会被处理。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(casefold)]
    /// assert!("Ferris".eq_ignore_case_unnormalized("FERRIS"));
    /// assert!("Ferrös".eq_ignore_case_unnormalized("FERRÖS"));
    /// assert!("ẞ".eq_ignore_case_unnormalized("ss"));
    /// ```
    ///
    /// 不进行 NFC [规范化][normalization]：
    ///
    /// ```rust
    /// #![feature(casefold)]
    /// // These two strings are visually and semantically identical...
    /// let comp = "Å";
    /// let decomp = "Å";
    ///
    /// // ... but not codepoint-for-codepoint equal.
    /// assert_eq!(comp, "\u{C5}");
    /// assert_eq!(decomp, "A\u{030A}");
    ///
    /// // Their case-foldings are likewise unequal:
    /// assert!(!comp.eq_ignore_case_unnormalized(decomp));
    /// ```
    ///
    /// [normalization]: https://www.unicode.org/faq/normalization.html
    #[unstable(feature = "casefold", issue = "157000")]
    #[must_use]
    #[inline]
    pub fn eq_ignore_case_unnormalized(&self, other: &str) -> bool {
        self.chars()
            .flat_map(char::to_casefold_unnormalized)
            .eq(other.chars().flat_map(char::to_casefold_unnormalized))
    }

    /// 就地（in-place）把这个字符串转换成它的大写 ASCII 形式。
    ///
    /// ASCII 字母 'a' 到 'z' 会被映射成 'A' 到 'Z'，
    /// 但所有其他字符保持不变。
    ///
    /// 要在不修改现有值的情况下得到一个新的大写值，请使用
    /// [`to_ascii_uppercase()`]。
    ///
    /// [`to_ascii_uppercase()`]: #method.to_ascii_uppercase
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("Grüße, Jürgen ❤");
    ///
    /// s.make_ascii_uppercase();
    ///
    /// assert_eq!("GRüßE, JüRGEN ❤", s);
    /// ```
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_make_ascii", since = "1.84.0")]
    #[inline]
    pub const fn make_ascii_uppercase(&mut self) {
        // SAFETY: changing ASCII letters only does not invalidate UTF-8.
        let me = unsafe { self.as_bytes_mut() };
        me.make_ascii_uppercase()
    }

    /// 就地（in-place）把这个字符串转换成它的小写 ASCII 形式。
    ///
    /// ASCII 字母 'A' 到 'Z' 会被映射成 'a' 到 'z'，
    /// 但所有其他字符保持不变。
    ///
    /// 要在不修改现有值的情况下得到一个新的小写值，请使用
    /// [`to_ascii_lowercase()`]。
    ///
    /// [`to_ascii_lowercase()`]: #method.to_ascii_lowercase
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("GRÜßE, JÜRGEN ❤");
    ///
    /// s.make_ascii_lowercase();
    ///
    /// assert_eq!("grÜße, jÜrgen ❤", s);
    /// ```
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_make_ascii", since = "1.84.0")]
    #[inline]
    pub const fn make_ascii_lowercase(&mut self) {
        // SAFETY: changing ASCII letters only does not invalidate UTF-8.
        let me = unsafe { self.as_bytes_mut() };
        me.make_ascii_lowercase()
    }

    /// 用 memcpy 把 `src` 中的字符串复制到 `self` 里。
    ///
    /// `src` 的长度必须和 `self` 相同。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个字符串的长度不同，这个函数就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(str_copy_from_str)]
    /// let src = "Saludos";
    /// let mut dst = String::from("Grüße, Jürgen");
    ///
    /// // Because the strings have to be the same length,
    /// // we slice the destination slice from sixteen bytes
    /// // to seven. It will panic if we don't do this.
    /// dst[..7].copy_from_str(src);
    ///
    /// assert_eq!(src, "Saludos");
    /// assert_eq!(dst, "Saludos, Jürgen");
    /// ```
    ///
    /// Rust 强制规定，在某个特定作用域内，对某一份数据
    /// 只能存在一个可变引用，且不能同时存在不可变引用。因此，试着对同一个
    /// 字符串使用 `copy_from_str` 会导致
    /// 编译失败：
    ///
    /// ```compile_fail
    /// #![feature(str_copy_from_str)]
    /// let mut string = String::from("Abcde");
    ///
    /// string[..2].copy_from_str(&string[3..]); // compile fail!
    /// ```
    ///
    /// 要解决这个问题，我们可以用 [`split_at_mut`] 从一个字符串里创建两个不同的
    /// 子切片：
    ///
    /// ```
    /// #![feature(str_copy_from_str)]
    /// let mut string = String::from("Abcde");
    ///
    /// {
    ///     let (left, right) = string.split_at_mut(2);
    ///     left.copy_from_str(&right[1..]);
    /// }
    ///
    /// assert_eq!(string, "decde");
    /// ```
    ///
    /// [`split_at_mut`]: str::split_at_mut
    #[doc(alias = "memcpy")]
    #[inline]
    #[unstable(feature = "str_copy_from_str", issue = "159841")]
    #[track_caller]
    pub const fn copy_from_str(&mut self, src: &str) {
        // SAFETY: `copy_from_slice` panics unless the lengths are equal, and copying same-length
        // UTF-8 into a `str` keeps it valid UTF-8.
        let me = unsafe { self.as_bytes_mut() };
        me.copy_from_slice(src.as_bytes());
    }

    /// 返回一个去掉了开头的 ASCII 空白的字符串切片。
    ///
    /// 这里的“空白”指的是下面的方法所使用的定义：
    /// [`u8::is_ascii_whitespace`]。重要的是，这个定义不包括
    /// U+000B 码点，尽管它具有 Unicode 的 [`White_Space`] 属性，
    /// 并且会被 [`str::trim_start`] 去掉。
    ///
    /// [`u8::is_ascii_whitespace`]: u8::is_ascii_whitespace
    /// [`White_Space`]: https://www.unicode.org/reports/tr44/#White_Space
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(" \t \u{3000}hello world\n".trim_ascii_start(), "\u{3000}hello world\n");
    /// assert_eq!("  ".trim_ascii_start(), "");
    /// assert_eq!("".trim_ascii_start(), "");
    /// ```
    #[must_use = "this returns the trimmed string as a new slice, \
                  without modifying the original"]
    #[stable(feature = "byte_slice_trim_ascii", since = "1.80.0")]
    #[rustc_const_stable(feature = "byte_slice_trim_ascii", since = "1.80.0")]
    #[inline]
    pub const fn trim_ascii_start(&self) -> &str {
        // SAFETY: Removing ASCII characters from a `&str` does not invalidate
        // UTF-8.
        unsafe { core::str::from_utf8_unchecked(self.as_bytes().trim_ascii_start()) }
    }

    /// 返回一个去掉了末尾的 ASCII 空白的字符串切片。
    ///
    /// 这里的“空白”指的是下面的方法所使用的定义：
    /// [`u8::is_ascii_whitespace`]。重要的是，这个定义不包括
    /// U+000B 码点，尽管它具有 Unicode 的 [`White_Space`] 属性，
    /// 并且会被 [`str::trim_end`] 去掉。
    ///
    /// [`u8::is_ascii_whitespace`]: u8::is_ascii_whitespace
    /// [`White_Space`]: https://www.unicode.org/reports/tr44/#White_Space
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!("\r hello world\u{3000}\n ".trim_ascii_end(), "\r hello world\u{3000}");
    /// assert_eq!("  ".trim_ascii_end(), "");
    /// assert_eq!("".trim_ascii_end(), "");
    /// ```
    #[must_use = "this returns the trimmed string as a new slice, \
                  without modifying the original"]
    #[stable(feature = "byte_slice_trim_ascii", since = "1.80.0")]
    #[rustc_const_stable(feature = "byte_slice_trim_ascii", since = "1.80.0")]
    #[inline]
    pub const fn trim_ascii_end(&self) -> &str {
        // SAFETY: Removing ASCII characters from a `&str` does not invalidate
        // UTF-8.
        unsafe { core::str::from_utf8_unchecked(self.as_bytes().trim_ascii_end()) }
    }

    /// 返回一个去掉了开头和末尾的 ASCII 空白的字符串
    /// 切片。
    ///
    /// 这里的“空白”指的是下面的方法所使用的定义：
    /// [`u8::is_ascii_whitespace`]。重要的是，这个定义不包括
    /// U+000B 码点，尽管它具有 Unicode 的 [`White_Space`] 属性
    /// 并且会被 [`str::trim`] 去掉。
    ///
    /// [`u8::is_ascii_whitespace`]: u8::is_ascii_whitespace
    /// [`White_Space`]: https://www.unicode.org/reports/tr44/#White_Space
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!("\r hello world\n ".trim_ascii(), "hello world");
    /// assert_eq!("  ".trim_ascii(), "");
    /// assert_eq!("".trim_ascii(), "");
    /// ```
    #[must_use = "this returns the trimmed string as a new slice, \
                  without modifying the original"]
    #[stable(feature = "byte_slice_trim_ascii", since = "1.80.0")]
    #[rustc_const_stable(feature = "byte_slice_trim_ascii", since = "1.80.0")]
    #[inline]
    pub const fn trim_ascii(&self) -> &str {
        // SAFETY: Removing ASCII characters from a `&str` does not invalidate
        // UTF-8.
        unsafe { core::str::from_utf8_unchecked(self.as_bytes().trim_ascii()) }
    }

    /// 返回一个迭代器，它用 [`char::escape_debug`] 转义 `self` 中的每个字符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 作为迭代器使用：
    ///
    /// ```
    /// for c in "❤\n!".escape_debug() {
    ///     print!("{c}");
    /// }
    /// println!();
    /// ```
    ///
    /// 直接使用 `println!`：
    ///
    /// ```
    /// println!("{}", "❤\n!".escape_debug());
    /// ```
    ///
    ///
    /// 这两种写法都等价于：
    ///
    /// ```
    /// println!("❤\\n!");
    /// ```
    ///
    /// 使用 `to_string`：
    ///
    /// ```
    /// assert_eq!("❤\n!".escape_debug().to_string(), "❤\\n!");
    /// ```
    #[must_use = "this returns the escaped string as an iterator, \
                  without modifying the original"]
    #[stable(feature = "str_escape", since = "1.34.0")]
    pub fn escape_debug(&self) -> EscapeDebug<'_> {
        EscapeDebug { inner: self.chars().flat_map(CharEscapeDebug) }
    }

    /// 返回一个迭代器，它用 [`char::escape_default`] 转义 `self` 中的每个字符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 作为迭代器使用：
    ///
    /// ```
    /// for c in "❤\n!".escape_default() {
    ///     print!("{c}");
    /// }
    /// println!();
    /// ```
    ///
    /// 直接使用 `println!`：
    ///
    /// ```
    /// println!("{}", "❤\n!".escape_default());
    /// ```
    ///
    ///
    /// 这两种写法都等价于：
    ///
    /// ```
    /// println!("\\u{{2764}}\\n!");
    /// ```
    ///
    /// 使用 `to_string`：
    ///
    /// ```
    /// assert_eq!("❤\n!".escape_default().to_string(), "\\u{2764}\\n!");
    /// ```
    #[must_use = "this returns the escaped string as an iterator, \
                  without modifying the original"]
    #[stable(feature = "str_escape", since = "1.34.0")]
    pub fn escape_default(&self) -> EscapeDefault<'_> {
        EscapeDefault { inner: self.chars().flat_map(CharEscapeDefault) }
    }

    /// 返回一个迭代器，它用 [`char::escape_unicode`] 转义 `self` 中的每个字符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 作为迭代器使用：
    ///
    /// ```
    /// for c in "❤\n!".escape_unicode() {
    ///     print!("{c}");
    /// }
    /// println!();
    /// ```
    ///
    /// 直接使用 `println!`：
    ///
    /// ```
    /// println!("{}", "❤\n!".escape_unicode());
    /// ```
    ///
    ///
    /// 这两种写法都等价于：
    ///
    /// ```
    /// println!("\\u{{2764}}\\u{{a}}\\u{{21}}");
    /// ```
    ///
    /// 使用 `to_string`：
    ///
    /// ```
    /// assert_eq!("❤\n!".escape_unicode().to_string(), "\\u{2764}\\u{a}\\u{21}");
    /// ```
    #[must_use = "this returns the escaped string as an iterator, \
                  without modifying the original"]
    #[stable(feature = "str_escape", since = "1.34.0")]
    pub fn escape_unicode(&self) -> EscapeUnicode<'_> {
        EscapeUnicode { inner: self.chars().flat_map(CharEscapeUnicode) }
    }

    /// 返回一个子串所指向的范围。
    ///
    /// 如果 `substr` 没有指向 `self` 内部，就返回 `None`。
    ///
    /// 和 [`str::find`] 不同，**这个方法不会在字符串中搜索**。
    /// 而是使用指针运算来找出在字符串的
    /// 哪个位置派生出了 `substr`。
    ///
    /// 这对于扩展 [`str::split`] 以及类似的方法很有用。
    ///
    /// 注意，这个方法可能返回误判（通常是
    /// `Some(0..0)` 或 `Some(self.len()..self.len())`），如果 `substr` 是一个
    /// 长度为零的 `str`，并且它指向另一个独立的
    /// `str` 的开头或末尾。
    ///
    /// # <a id="examples"></a>示例
    /// ```
    /// use core::range::Range;
    ///
    /// let data = "a, b, b, a";
    /// let mut iter = data.split(", ").map(|s| data.substr_range(s).unwrap());
    ///
    /// assert_eq!(iter.next(), Some(Range { start: 0, end: 1 }));
    /// assert_eq!(iter.next(), Some(Range { start: 3, end: 4 }));
    /// assert_eq!(iter.next(), Some(Range { start: 6, end: 7 }));
    /// assert_eq!(iter.next(), Some(Range { start: 9, end: 10 }));
    /// ```
    #[must_use]
    #[stable(feature = "substr_range", since = "1.98.0")]
    pub fn substr_range(&self, substr: &str) -> Option<Range<usize>> {
        self.as_bytes().subslice_range(substr.as_bytes())
    }

    /// 以字符串切片 `&str` 的形式返回同样的字符串。
    ///
    /// 直接在 `&str` 上使用时，这个方法是多余的，但
    /// 它有助于把其他类似字符串的类型解引用成字符串切片，
    /// 比如指向 `Box<str>` 或 `Arc<str>` 的引用。
    #[inline]
    #[unstable(feature = "str_as_str", issue = "130366")]
    pub const fn as_str(&self) -> &str {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl AsRef<[u8]> for str {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl Default for &str {
    /// 创建一个空的 str
    #[inline]
    fn default() -> Self {
        ""
    }
}

#[stable(feature = "default_mut_str", since = "1.28.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl Default for &mut str {
    /// 创建一个空的可变 str
    #[inline]
    fn default() -> Self {
        // SAFETY: The empty string is valid UTF-8.
        unsafe { from_utf8_unchecked_mut(&mut []) }
    }
}

impl_fn_for_zst! {
    /// 可命名、可克隆（复制）的 fn 类型
    #[derive(Clone)]
    struct LinesMap impl<'a> Fn = |line: &'a str| -> &'a str {
        let Some(line) = line.strip_suffix('\n') else { return line };
        let Some(line) = line.strip_suffix('\r') else { return line };
        line
    };

    #[derive(Clone)]
    struct CharEscapeDebug impl Fn = |c: char| -> char::EscapeDebug {
        c.escape_debug_ext(EscapeDebugExtArgs::ESCAPE_ALL)
    };

    #[derive(Clone)]
    struct CharEscapeUnicode impl Fn = |c: char| -> char::EscapeUnicode {
        c.escape_unicode()
    };
    #[derive(Clone)]
    struct CharEscapeDefault impl Fn = |c: char| -> char::EscapeDefault {
        c.escape_default()
    };

    #[derive(Clone)]
    struct IsWhitespace impl Fn = |c: char| -> bool {
        c.is_whitespace()
    };

    #[derive(Clone)]
    pub(crate) struct IsAsciiWhitespace impl Fn = |byte: &u8| -> bool {
        byte.is_ascii_whitespace()
    };

    #[derive(Clone)]
    struct IsNotEmpty impl<'a, 'b> Fn = |s: &'a &'b str| -> bool {
        !s.is_empty()
    };

    #[derive(Clone)]
    pub(crate) struct BytesIsNotEmpty impl<'a, 'b> Fn = |s: &'a &'b [u8]| -> bool {
        !s.is_empty()
    };

    #[derive(Clone)]
    struct UnsafeBytesToStr impl<'a> Fn = |bytes: &'a [u8]| -> &'a str {
        // SAFETY: not safe
        unsafe { from_utf8_unchecked(bytes) }
    };
}

// This is required to make `impl From<&str> for Box<dyn Error>` and `impl<E> From<E> for Box<dyn Error>` not overlap.
#[stable(feature = "error_in_core_neg_impl", since = "1.65.0")]
impl !crate::error::Error for &str {}
