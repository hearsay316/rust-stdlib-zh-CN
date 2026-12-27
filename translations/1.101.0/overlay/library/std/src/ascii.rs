//! 针对 ASCII 字符串和字符的操作。
//!
//! Rust 中的大多数字符串操作都作用于 UTF-8 字符串。不过，有时
//! 对某个特定操作来说，只考虑 ASCII 字符集更
//! 有意义。
//!
//! [`AsciiExt`] trait 提供了一些方法，允许进行只作用于 ASCII 子集的
//! 字符操作，而不动非 ASCII
//! 字符。
//!
//! [`escape_default`] 函数提供一个迭代器，它遍历给定字符
//! 转义版本的字节。

#![stable(feature = "rust1", since = "1.0.0")]

#[unstable(feature = "ascii_char", issue = "110998")]
pub use core::ascii::Char;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::ascii::{EscapeDefault, escape_default};

/// 只针对 ASCII 子集的操作的扩展方法。
///
/// 要注意，对看起来不是 ASCII 的字符进行操作有时
/// 会得到出乎意料的结果。看这个例子：
///
/// ```
/// use std::ascii::AsciiExt;
///
/// assert_eq!(AsciiExt::to_ascii_uppercase("café"), "CAFÉ");
/// assert_eq!(AsciiExt::to_ascii_uppercase("café"), "CAFé");
/// ```
///
/// 在第一个例子里，转成小写后的字符串表示为 `"cafe\u{301}"`
/// （最后一个字符是锐音符，一个[组合字符][combining character]）。和字符串里的
/// 其他字符不同，这个组合字符不会被映射成
/// 大写版本，结果是 `"CAFE\u{301}"`。在第二个
/// 例子中，转成小写后的字符串表示为 `"caf\u{e9}"`（最后一个
/// 字符是单个 Unicode 字符，表示一个带锐音符的 'e'）。
/// 由于最后一个字符定义在 ASCII 的范围之外，
/// 它不会被映射成大写版本，结果是 `"CAF\u{e9}"`。
///
/// [combining character]: https://en.wikipedia.org/wiki/Combining_character
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.26.0", note = "use inherent methods instead")]
pub trait AsciiExt {
    /// 用来存放复制出来的 ASCII 字符的容器类型。
    #[stable(feature = "rust1", since = "1.0.0")]
    type Owned;

    /// 检查这个值是否在 ASCII 范围内。
    ///
    /// # <a id="note"></a>注意
    ///
    /// 这个方法已被弃用，请改用同名的
    /// 固有方法，它们在 `u8`、`char`、`[u8]` 和 `str` 上。
    #[stable(feature = "rust1", since = "1.0.0")]
    fn is_ascii(&self) -> bool;

    /// 做一份这个值的副本，并转换成它的大写 ASCII 形式。
    ///
    /// ASCII 字母 'a' 到 'z' 会被映射成 'A' 到 'Z'，
    /// 但非 ASCII 字母保持不变。
    ///
    /// 要就地（in-place）把这个值转成大写，请使用 [`make_ascii_uppercase`]。
    ///
    /// 要连同非 ASCII 字符一起转成大写，请使用
    /// [`str::to_uppercase`]。
    ///
    /// # <a id="note"></a>注意
    ///
    /// 这个方法已被弃用，请改用同名的
    /// 固有方法，它们在 `u8`、`char`、`[u8]` 和 `str` 上。
    ///
    /// [`make_ascii_uppercase`]: AsciiExt::make_ascii_uppercase
    #[stable(feature = "rust1", since = "1.0.0")]
    #[allow(deprecated)]
    fn to_ascii_uppercase(&self) -> Self::Owned;

    /// 做一份这个值的副本，并转换成它的小写 ASCII 形式。
    ///
    /// ASCII 字母 'A' 到 'Z' 会被映射成 'a' 到 'z'，
    /// 但非 ASCII 字母保持不变。
    ///
    /// 要就地（in-place）把这个值转成小写，请使用 [`make_ascii_lowercase`]。
    ///
    /// 要连同非 ASCII 字符一起转成小写，请使用
    /// [`str::to_lowercase`]。
    ///
    /// # <a id="note"></a>注意
    ///
    /// 这个方法已被弃用，请改用同名的
    /// 固有方法，它们在 `u8`、`char`、`[u8]` 和 `str` 上。
    ///
    /// [`make_ascii_lowercase`]: AsciiExt::make_ascii_lowercase
    #[stable(feature = "rust1", since = "1.0.0")]
    #[allow(deprecated)]
    fn to_ascii_lowercase(&self) -> Self::Owned;

    /// 检查两个值在忽略 ASCII 大小写的情况下是否相同。
    ///
    /// 和 `to_ascii_lowercase(a) == to_ascii_lowercase(b)` 一样，
    /// 但不需要分配内存和复制临时值。
    ///
    /// # <a id="note"></a>注意
    ///
    /// 这个方法已被弃用，请改用同名的
    /// 固有方法，它们在 `u8`、`char`、`[u8]` 和 `str` 上。
    #[stable(feature = "rust1", since = "1.0.0")]
    fn eq_ignore_ascii_case(&self, other: &Self) -> bool;

    /// 就地（in-place）把这个类型转换成它的大写 ASCII 形式。
    ///
    /// ASCII 字母 'a' 到 'z' 会被映射成 'A' 到 'Z'，
    /// 但非 ASCII 字母保持不变。
    ///
    /// 要在不修改现有值的情况下得到一个新的大写值，请使用
    /// [`to_ascii_uppercase`]。
    ///
    /// # <a id="note"></a>注意
    ///
    /// 这个方法已被弃用，请改用同名的
    /// 固有方法，它们在 `u8`、`char`、`[u8]` 和 `str` 上。
    ///
    /// [`to_ascii_uppercase`]: AsciiExt::to_ascii_uppercase
    #[stable(feature = "ascii", since = "1.9.0")]
    fn make_ascii_uppercase(&mut self);

    /// 就地（in-place）把这个类型转换成它的小写 ASCII 形式。
    ///
    /// ASCII 字母 'A' 到 'Z' 会被映射成 'a' 到 'z'，
    /// 但非 ASCII 字母保持不变。
    ///
    /// 要在不修改现有值的情况下得到一个新的小写值，请使用
    /// [`to_ascii_lowercase`]。
    ///
    /// # <a id="note"></a>注意
    ///
    /// 这个方法已被弃用，请改用同名的
    /// 固有方法，它们在 `u8`、`char`、`[u8]` 和 `str` 上。
    ///
    /// [`to_ascii_lowercase`]: AsciiExt::to_ascii_lowercase
    #[stable(feature = "ascii", since = "1.9.0")]
    fn make_ascii_lowercase(&mut self);
}

macro_rules! delegating_ascii_methods {
    () => {
        #[inline]
        fn is_ascii(&self) -> bool {
            self.is_ascii()
        }

        #[inline]
        fn to_ascii_uppercase(&self) -> Self::Owned {
            self.to_ascii_uppercase()
        }

        #[inline]
        fn to_ascii_lowercase(&self) -> Self::Owned {
            self.to_ascii_lowercase()
        }

        #[inline]
        fn eq_ignore_ascii_case(&self, o: &Self) -> bool {
            self.eq_ignore_ascii_case(o)
        }

        #[inline]
        fn make_ascii_uppercase(&mut self) {
            self.make_ascii_uppercase();
        }

        #[inline]
        fn make_ascii_lowercase(&mut self) {
            self.make_ascii_lowercase();
        }
    };
}

#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated)]
impl AsciiExt for u8 {
    type Owned = u8;

    delegating_ascii_methods!();
}

#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated)]
impl AsciiExt for char {
    type Owned = char;

    delegating_ascii_methods!();
}

#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated)]
impl AsciiExt for [u8] {
    type Owned = Vec<u8>;

    delegating_ascii_methods!();
}

#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated)]
impl AsciiExt for str {
    type Owned = String;

    delegating_ascii_methods!();
}
