//! 字符转换。

use crate::char::TryFromCharError;
use crate::error::Error;
use crate::fmt;
use crate::mem::transmute;
use crate::str::FromStr;
use crate::ub_checks::assert_unsafe_precondition;

/// 将 `u32` 转换为 `char`。请见 [`char::from_u32`]。
#[must_use]
#[inline]
pub(super) const fn from_u32(i: u32) -> Option<char> {
    // FIXME(const-hack): once Result::ok is const fn, use it here
    match char_try_from_u32(i) {
        Ok(c) => Some(c),
        Err(_) => None,
    }
}

/// 将 `u32` 转换为 `char`，不检查值是否有效。请见 [`char::from_u32_unchecked`]。
#[inline]
#[must_use]
#[allow(unnecessary_transmutes)]
#[track_caller]
pub(super) const unsafe fn from_u32_unchecked(i: u32) -> char {
    // SAFETY: the caller must guarantee that `i` is a valid char value.
    unsafe {
        assert_unsafe_precondition!(
            check_language_ub,
            "invalid value for `char`",
            (i: u32 = i) => char_try_from_u32(i).is_ok()
        );
        transmute(i)
    }
}

#[stable(feature = "char_convert", since = "1.13.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<char> for u32 {
    /// 将 [`char`] 转换为 [`u32`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let c = 'c';
    /// let u = u32::from(c);
    ///
    /// assert!(4 == size_of_val(&u))
    /// ```
    #[inline]
    fn from(c: char) -> Self {
        c as u32
    }
}

#[stable(feature = "more_char_conversions", since = "1.51.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<char> for u64 {
    /// 将 [`char`] 转换为 [`u64`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let c = '👤';
    /// let u = u64::from(c);
    ///
    /// assert!(8 == size_of_val(&u))
    /// ```
    #[inline]
    fn from(c: char) -> Self {
        // The char is casted to the value of the code point, then zero-extended to 64 bit.
        // See [https://doc.rust-lang.org/reference/expressions/operator-expr.html#semantics]
        c as u64
    }
}

#[stable(feature = "more_char_conversions", since = "1.51.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<char> for u128 {
    /// 将 [`char`] 转换为 [`u128`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let c = '⚙';
    /// let u = u128::from(c);
    ///
    /// assert!(16 == size_of_val(&u))
    /// ```
    #[inline]
    fn from(c: char) -> Self {
        // The char is casted to the value of the code point, then zero-extended to 128 bit.
        // See [https://doc.rust-lang.org/reference/expressions/operator-expr.html#semantics]
        c as u128
    }
}

/// 如果 `char` 的码位（Unicode 中为字符分配的编号）在 U+0000 到 U+00FF 之间（包括两端），就转换成 `0x00..=0xFF` 中的一个字节。
/// 字节和码位的数值相同。如果码位超过 U+00FF，转换就会失败。
///
/// 编码的详细说明见 [`impl From<u8> for char`](char#impl-From<u8>-for-char)。
#[stable(feature = "u8_from_char", since = "1.59.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl TryFrom<char> for u8 {
    type Error = TryFromCharError;

    /// 尝试将 [`char`] 转换为 [`u8`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = 'ÿ'; // U+00FF
    /// let b = 'Ā'; // U+0100
    ///
    /// assert_eq!(u8::try_from(a), Ok(0xFF_u8));
    /// assert!(u8::try_from(b).is_err());
    /// ```
    #[inline]
    fn try_from(c: char) -> Result<u8, Self::Error> {
        // FIXME(const-hack): this should use map_err instead
        match u8::try_from(u32::from(c)) {
            Ok(b) => Ok(b),
            Err(_) => Err(TryFromCharError(())),
        }
    }
}

/// 如果 `char` 的码位（Unicode 中为字符分配的编号）在 U+0000 到 U+FFFF 之间（包括两端），就转换成 `0x0000..=0xFFFF` 中的 `u16`。
/// 转换前后的数值相同。如果码位超过 U+FFFF，转换就会失败。
///
/// 这对应 ISO/IEC 10646:2003 规定的 UCS-2 编码。
#[stable(feature = "u16_from_char", since = "1.74.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl TryFrom<char> for u16 {
    type Error = TryFromCharError;

    /// 尝试将 [`char`] 转换为 [`u16`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let trans_rights = '⚧'; // U+26A7
    /// let ninjas = '🥷'; // U+1F977
    ///
    /// assert_eq!(u16::try_from(trans_rights), Ok(0x26A7_u16));
    /// assert!(u16::try_from(ninjas).is_err());
    /// ```
    #[inline]
    fn try_from(c: char) -> Result<u16, Self::Error> {
        // FIXME(const-hack): this should use map_err instead
        match u16::try_from(u32::from(c)) {
            Ok(x) => Ok(x),
            Err(_) => Err(TryFromCharError(())),
        }
    }
}

/// 如果 `char` 的码位（Unicode 中为字符分配的编号）在 U+0000 到 U+10FFFF 之间（包括两端），就转换成一个 `usize`。
/// 它在 `0x0000..=0x10FFFF` 范围内，数值和码位相同。如果最终的数值超出
/// `usize` 能表示的范围，转换就会失败。
///
/// 一般来说，这次转换就是取出字符对应的
/// UTF-32 码位，只要指针地址能表示那么大的数值。
#[stable(feature = "usize_try_from_char", since = "1.94.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl TryFrom<char> for usize {
    type Error = TryFromCharError;

    /// 尝试将 [`char`] 转换为 [`usize`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = '\u{FFFF}'; // Always succeeds.
    /// let b = '\u{10FFFF}'; // Conditionally succeeds.
    ///
    /// assert_eq!(usize::try_from(a), Ok(0xFFFF));
    ///
    /// if size_of::<usize>() >= size_of::<u32>() {
    ///     assert_eq!(usize::try_from(b), Ok(0x10FFFF));
    /// } else {
    ///     assert!(matches!(usize::try_from(b), Err(_)));
    /// }
    /// ```
    #[inline]
    fn try_from(c: char) -> Result<usize, Self::Error> {
        // FIXME(const-hack): this should use map_err instead
        match usize::try_from(u32::from(c)) {
            Ok(x) => Ok(x),
            Err(_) => Err(TryFromCharError(())),
        }
    }
}

/// 把 `0x00..=0xFF` 中的一个字节转换为 `char`。转换后码位（Unicode 中为字符分配的编号）的数值不变，落在 U+0000 到 U+00FF 之间
/// （包括两端）。
///
/// Unicode 就是这样设计的，所以这个转换实际上是按一种字符编码（数字和字符之间的对应规则）解读字节。
/// IANA 把这种编码叫作 ISO-8859-1。
/// 这种编码和 ASCII 兼容。
///
/// 注意，它与 ISO/IEC 8859-1（也叫 ISO 8859-1，比前面少一个连字符）不同。
/// 后者留了一些“空位”，也就是没有分配给任何字符的字节值。
/// 而 ISO-8859-1（IANA 命名的那个）把这些空位分配给了 C0 和 C1 控制码（控制处理方式的编码）。
///
/// 注意，它和 Windows-1252（也叫代码页 1252）*也*不同。
/// Windows-1252 是 ISO/IEC 8859-1 的超集（保留原有内容，再加新内容）。它把其中一些空位（不是全部！）
/// 分给了标点和不同的拉丁字符。
///
/// 更容易让人混淆的是，在 [Web](https://encoding.spec.whatwg.org/) 上，
/// `ascii`、`iso-8859-1` 和 `windows-1252` 都是同一种编码的别名。
/// 这种编码是 Windows-1252 的超集，用对应的控制码填补了剩下的空位，
/// 这些控制码属于 C0 和 C1。
#[stable(feature = "char_convert", since = "1.13.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<u8> for char {
    /// 将 [`u8`] 转换为 [`char`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let u = 32 as u8;
    /// let c = char::from(u);
    ///
    /// assert!(4 == size_of_val(&c))
    /// ```
    #[inline]
    fn from(i: u8) -> Self {
        i as char
    }
}

/// 解析字符（把文本读成字符值）时可能返回的错误。
///
/// 使用 [`char::from_str`] 方法时会创建这个 `struct`。
#[stable(feature = "char_from_str", since = "1.20.0")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseCharError {
    kind: CharErrorKind,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum CharErrorKind {
    EmptyString,
    TooManyChars,
}

#[stable(feature = "char_from_str", since = "1.20.0")]
impl Error for ParseCharError {}

#[stable(feature = "char_from_str", since = "1.20.0")]
impl fmt::Display for ParseCharError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            CharErrorKind::EmptyString => "cannot parse char from empty string",
            CharErrorKind::TooManyChars => "too many characters in string",
        }
        .fmt(f)
    }
}

#[stable(feature = "char_from_str", since = "1.20.0")]
impl FromStr for char {
    type Err = ParseCharError;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut chars = s.chars();
        match (chars.next(), chars.next()) {
            (None, _) => Err(ParseCharError { kind: CharErrorKind::EmptyString }),
            (Some(c), None) => Ok(c),
            _ => Err(ParseCharError { kind: CharErrorKind::TooManyChars }),
        }
    }
}

#[inline]
#[allow(unnecessary_transmutes)]
const fn char_try_from_u32(i: u32) -> Result<char, CharTryFromError> {
    // This is an optimized version of the check
    // (i > MAX as u32) || (i >= 0xD800 && i <= 0xDFFF),
    // which can also be written as
    // i >= 0x110000 || (i >= 0xD800 && i < 0xE000).
    //
    // The XOR with 0xD800 permutes the ranges such that 0xD800..0xE000 is
    // mapped to 0x0000..0x0800, while keeping all the high bits outside 0xFFFF the same.
    // In particular, numbers >= 0x110000 stay in this range.
    //
    // Subtracting 0x800 causes 0x0000..0x0800 to wrap, meaning that a single
    // unsigned comparison against 0x110000 - 0x800 will detect both the wrapped
    // surrogate range as well as the numbers originally larger than 0x110000.
    if (i ^ 0xD800).wrapping_sub(0x800) >= 0x110000 - 0x800 {
        Err(CharTryFromError(()))
    } else {
        // SAFETY: checked that it's a legal unicode value
        Ok(unsafe { transmute(i) })
    }
}

#[stable(feature = "try_from", since = "1.34.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl TryFrom<u32> for char {
    type Error = CharTryFromError;

    #[inline]
    fn try_from(i: u32) -> Result<Self, Self::Error> {
        char_try_from_u32(i)
    }
}

/// 将 [`prim@u32`] 转换为 [`prim@char`] 失败时返回的错误类型。
///
/// 这个 `struct` 由 [`char::try_from<u32>`](char#impl-TryFrom<u32>-for-char) 方法创建。
/// 更多说明见该方法的文档。
#[stable(feature = "try_from", since = "1.34.0")]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CharTryFromError(());

#[stable(feature = "try_from", since = "1.34.0")]
impl fmt::Display for CharTryFromError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        "converted integer out of range for `char`".fmt(f)
    }
}

/// 将给定进制（数到几就进一位）中的一位数字转换为 `char`。请见 [`char::from_digit`]。
#[inline]
#[must_use]
pub(super) const fn from_digit(num: u32, radix: u32) -> Option<char> {
    if radix > 36 {
        panic!("from_digit: radix is too high (maximum 36)");
    }
    if num < radix {
        let num = num as u8;
        if num < 10 { Some((b'0' + num) as char) } else { Some((b'a' + num - 10) as char) }
    } else {
        None
    }
}
