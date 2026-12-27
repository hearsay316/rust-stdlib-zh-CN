//! impl char {}

#![expect(clippy::manual_is_ascii_check, reason = "this module implements various is_ascii checks")]

use super::*;
use crate::panic::const_panic;
use crate::slice;
use crate::str::from_utf8_unchecked_mut;
use crate::ub_checks::assert_unsafe_precondition;
use crate::unicode::{self, conversions};

impl char {
    /// `char` 的最小有效码位（Unicode 中为字符分配的编号）是 `'\0'`。
    ///
    /// 和整数类型不同，`char` 的取值范围中间缺了一段。
    /// 也就是说，`char` 的可能取值
    /// 比你想的少。遍历 `char` 范围时，
    /// 会自动跳过这段空缺：
    ///
    /// ```
    /// let dist = u32::from(char::MAX) - u32::from(char::MIN);
    /// let size = (char::MIN..=char::MAX).count() as u32;
    /// assert!(size < dist);
    /// ```
    ///
    /// 虽然中间有空缺，仍可以用 `MIN` 和 [`MAX`] 作为边界，
    /// 框出所有 `char` 值。
    ///
    /// [`MAX`]: char::MAX
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # fn something_which_returns_char() -> char { 'a' }
    /// let c: char = something_which_returns_char();
    /// assert!(char::MIN <= c);
    ///
    /// let value_at_min = u32::from(char::MIN);
    /// assert_eq!(char::from_u32(value_at_min), Some('\0'));
    /// ```
    #[stable(feature = "char_min", since = "1.83.0")]
    pub const MIN: char = '\0';

    /// `char` 的最大有效码位（Unicode 中为字符分配的编号）是 `'\u{10FFFF}'`。
    ///
    /// 和整数类型不同，`char` 的取值范围中间缺了一段。
    /// 也就是说，`char` 的可能取值
    /// 比你想的少。遍历 `char` 范围时，
    /// 会自动跳过这段空缺：
    ///
    /// ```
    /// let dist = u32::from(char::MAX) - u32::from(char::MIN);
    /// let size = (char::MIN..=char::MAX).count() as u32;
    /// assert!(size < dist);
    /// ```
    ///
    /// 虽然中间有空缺，仍可以用 [`MIN`] 和 `MAX` 作为边界，
    /// 框出所有 `char` 值。
    ///
    /// [`MIN`]: char::MIN
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # fn something_which_returns_char() -> char { 'a' }
    /// let c: char = something_which_returns_char();
    /// assert!(c <= char::MAX);
    ///
    /// let value_at_max = u32::from(char::MAX);
    /// assert_eq!(char::from_u32(value_at_max), Some('\u{10FFFF}'));
    /// assert_eq!(char::from_u32(value_at_max + 1), None);
    /// ```
    #[stable(feature = "assoc_char_consts", since = "1.52.0")]
    pub const MAX: char = '\u{10FFFF}';

    /// 把一个 `char` [编码](char::encode_utf8)为 UTF-8 时，
    /// 最多需要的字节数。
    #[stable(feature = "char_max_len_assoc", since = "1.93.0")]
    pub const MAX_LEN_UTF8: usize = 4;

    /// 把一个 `char` [编码](char::encode_utf16)为 UTF-16 时，
    /// 最多需要多少个双字节单元（每个单元占两个字节）。
    #[stable(feature = "char_max_len_assoc", since = "1.93.0")]
    pub const MAX_LEN_UTF16: usize = 2;

    /// Unicode 用 `U+FFFD REPLACEMENT CHARACTER`（�，替换字符）来表示
    /// 解码错误（无法从输入数据还原字符）。
    ///
    /// 例如，把格式不正确的 UTF-8 字节传给
    /// [`String::from_utf8_lossy`](../std/string/struct.String.html#method.from_utf8_lossy) 时，就可能出现这个字符。
    #[stable(feature = "assoc_char_consts", since = "1.52.0")]
    pub const REPLACEMENT_CHARACTER: char = '\u{FFFD}';

    /// 这是标准库所依据的 [Unicode](https://www.unicode.org/) 版本号，
    /// 适用于 `char` 和 `str` 中依赖 Unicode 的方法。
    ///
    /// Unicode 会定期发布新版本。随后，标准库里所有
    /// 依赖 Unicode 的方法都会更新。因此，
    /// 一些 `char` 和 `str` 方法的行为，以及这个常量的值，
    /// 可能会随时间改变，但不会超出 Unicode [稳定性政策][stability policies]允许的范围。
    /// 这*不*算破坏性变更（让原有用法失效的改动）。
    ///
    /// [stability policies]: https://www.unicode.org/policies/stability_policy.html
    ///
    /// 版本号的规则见
    /// Unicode 标准的[第 3.1 节（版本编号）][Section 3.1 (Version Numbering)]。
    ///
    /// [Section 3.1 (Version Numbering)]: https://www.unicode.org/versions/latest/core-spec/chapter-3/#G49512
    #[stable(feature = "assoc_char_consts", since = "1.52.0")]
    pub const UNICODE_VERSION: (u8, u8, u8) = crate::unicode::UNICODE_VERSION;

    /// 创建一个迭代器（逐项取出数据的工具），解读 `iter` 中按本机字节序（当前机器排列字节的顺序）编码的 UTF-16 码位。
    /// 如果遇到未配对的代理码元（UTF-16 中需要成对使用的 16 位数值），就返回 `Err`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// // 𝄞mus<invalid>ic<invalid>
    /// let v = [
    ///     0xD834, 0xDD1E, 0x006d, 0x0075, 0x0073, 0xDD1E, 0x0069, 0x0063, 0xD834,
    /// ];
    ///
    /// assert_eq!(
    ///     char::decode_utf16(v)
    ///         .map(|r| r.map_err(|e| e.unpaired_surrogate()))
    ///         .collect::<Vec<_>>(),
    ///     vec![
    ///         Ok('𝄞'),
    ///         Ok('m'), Ok('u'), Ok('s'),
    ///         Err(0xDD1E),
    ///         Ok('i'), Ok('c'),
    ///         Err(0xD834)
    ///     ]
    /// );
    /// ```
    ///
    /// 要实现有损解码（出错时不保留原始内容），可以把 `Err` 结果换成替换字符：
    ///
    /// ```
    /// // 𝄞mus<invalid>ic<invalid>
    /// let v = [
    ///     0xD834, 0xDD1E, 0x006d, 0x0075, 0x0073, 0xDD1E, 0x0069, 0x0063, 0xD834,
    /// ];
    ///
    /// assert_eq!(
    ///     char::decode_utf16(v)
    ///        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
    ///        .collect::<String>(),
    ///     "𝄞mus�ic�"
    /// );
    /// ```
    #[stable(feature = "assoc_char_funcs", since = "1.52.0")]
    #[inline]
    pub fn decode_utf16<I: IntoIterator<Item = u16>>(iter: I) -> DecodeUtf16<I::IntoIter> {
        super::decode::decode_utf16(iter)
    }

    /// 将 `u32` 转换为 `char`。
    ///
    /// 注意，所有 `char` 都能用有效的 [`u32`] 值表示。转换时可以使用
    /// [`as`](../std/keyword.as.html)：
    ///
    /// ```
    /// let c = '💯';
    /// let i = c as u32;
    ///
    /// assert_eq!(128175, i);
    /// ```
    ///
    /// 但反过来不成立：并不是每个有效的 [`u32`] 都是有效的
    /// `char`。`from_u32()` 会在以下情况返回 `None`：
    /// 输入不是这个 `char` 类型允许的值。
    ///
    /// 如果想使用不做这些检查的不安全版本，请看
    /// [`from_u32_unchecked`]。
    ///
    /// [`from_u32_unchecked`]: #method.from_u32_unchecked
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let c = char::from_u32(0x2764);
    ///
    /// assert_eq!(Some('❤'), c);
    /// ```
    ///
    /// 如果输入不是有效的 `char`，就返回 `None`：
    ///
    /// ```
    /// let c = char::from_u32(0x110000);
    ///
    /// assert_eq!(None, c);
    /// ```
    #[stable(feature = "assoc_char_funcs", since = "1.52.0")]
    #[rustc_const_stable(feature = "const_char_convert", since = "1.67.0")]
    #[must_use]
    #[inline]
    pub const fn from_u32(i: u32) -> Option<char> {
        super::convert::from_u32(i)
    }

    /// 将 `u32` 转换为 `char`，不检查值是否有效。
    ///
    /// 注意，所有 `char` 都能用有效的 [`u32`] 值表示。转换时可以使用
    /// `as`：
    ///
    /// ```
    /// let c = '💯';
    /// let i = c as u32;
    ///
    /// assert_eq!(128175, i);
    /// ```
    ///
    /// 但反过来不成立：并不是每个有效的 [`u32`] 都是有效的
    /// `char`。`from_u32_unchecked()` 不做检查，直接转换成
    /// `char`，因此可能会造出无效的值。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数不安全，因为它可能构造出无效的 `char` 值。
    ///
    /// 如果需要安全版本，请看 [`from_u32`] 函数。
    ///
    /// [`from_u32`]: #method.from_u32
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let c = unsafe { char::from_u32_unchecked(0x2764) };
    ///
    /// assert_eq!('❤', c);
    /// ```
    #[stable(feature = "assoc_char_funcs", since = "1.52.0")]
    #[rustc_const_stable(feature = "const_char_from_u32_unchecked", since = "1.81.0")]
    #[must_use]
    #[inline]
    pub const unsafe fn from_u32_unchecked(i: u32) -> char {
        // SAFETY: the safety contract must be upheld by the caller.
        unsafe { super::convert::from_u32_unchecked(i) }
    }

    /// 将给定进制（数到几就进一位）中的一位数字转换为 `char`。
    ///
    /// 这里说的“进制”是按基数来定的。例如，基数为 2，
    /// 就是二进制；基数为 10，就是十进制；基数为
    /// 16，就是十六进制。这些只是几个常见的例子，
    /// 也支持其他进制。
    ///
    /// 如果输入不是一位数字，`from_digit()` 就返回 `None`。
    /// 这里要按给定的进制判断。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果进制的基数大于 36，就会触发panic（中断正常执行）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let c = char::from_digit(4, 10);
    ///
    /// assert_eq!(Some('4'), c);
    ///
    /// // Decimal 11 is a single digit in base 16
    /// let c = char::from_digit(11, 16);
    ///
    /// assert_eq!(Some('b'), c);
    /// ```
    ///
    /// 如果输入不是一位数字，返回 `None`：
    ///
    /// ```
    /// let c = char::from_digit(20, 10);
    ///
    /// assert_eq!(None, c);
    /// ```
    ///
    /// 传入过大的基数，触发panic：
    ///
    /// ```should_panic
    /// // this panics
    /// let _c = char::from_digit(1, 37);
    /// ```
    #[stable(feature = "assoc_char_funcs", since = "1.52.0")]
    #[rustc_const_stable(feature = "const_char_convert", since = "1.67.0")]
    #[must_use]
    #[inline]
    pub const fn from_digit(num: u32, radix: u32) -> Option<char> {
        super::convert::from_digit(num, radix)
    }

    /// 检查 `char` 是否是给定进制（数到几就进一位）中的一位数字。
    ///
    /// 这里说的“进制”是按基数来定的。例如，基数为 2，
    /// 就是二进制；基数为 10，就是十进制；基数为
    /// 16，就是十六进制。这些只是几个常见的例子，
    /// 也支持其他进制。
    ///
    /// 与 [`is_numeric()`] 不同，这个函数只识别下列字符：
    /// `0-9`、`a-z` 和 `A-Z`。
    ///
    /// 这里的“数字”只包括以下字符：
    ///
    /// * `0-9`
    /// * `a-z`
    /// * `A-Z`
    ///
    /// 要了解更广义的“数字”，请看 [`is_numeric()`]。
    ///
    /// [`is_numeric()`]: #method.is_numeric
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果进制的基数小于 2 或大于 36，就会触发panic（中断正常执行）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// assert!('1'.is_digit(10));
    /// assert!('f'.is_digit(16));
    /// assert!(!'f'.is_digit(10));
    /// ```
    ///
    /// 传入过大的基数，触发panic：
    ///
    /// ```should_panic
    /// // this panics
    /// '1'.is_digit(37);
    /// ```
    ///
    /// 传入过小的基数，触发panic：
    ///
    /// ```should_panic
    /// // this panics
    /// '1'.is_digit(1);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_char_classify", since = "1.87.0")]
    #[expect(clippy::to_digit_is_some, reason = "implements is_digit")]
    #[inline]
    pub const fn is_digit(self, radix: u32) -> bool {
        self.to_digit(radix).is_some()
    }

    /// 将 `char` 转换为给定进制（数到几就进一位）中的一位数字。
    ///
    /// 这里说的“进制”是按基数来定的。例如，基数为 2，
    /// 就是二进制；基数为 10，就是十进制；基数为
    /// 16，就是十六进制。这些只是几个常见的例子，
    /// 也支持其他进制。
    ///
    /// 这里的“数字”只包括以下字符：
    ///
    /// * `0-9`
    /// * `a-z`
    /// * `A-Z`
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果这个 `char` 在给定的进制下不是一位数字，就返回 `None`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果给定的进制基数小于 2 或大于 36，就会发生 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// assert_eq!('1'.to_digit(10), Some(1));
    /// assert_eq!('f'.to_digit(16), Some(15));
    /// ```
    ///
    /// 传入一个不是数字的字符，结果就是失败：
    ///
    /// ```
    /// assert_eq!('f'.to_digit(10), None);
    /// assert_eq!('z'.to_digit(16), None);
    /// ```
    ///
    /// 传入过大的基数，导致 panic：
    ///
    /// ```should_panic
    /// // this panics
    /// let _ = '1'.to_digit(37);
    /// ```
    /// 传入过小的基数，导致 panic：
    ///
    /// ```should_panic
    /// // this panics
    /// let _ = '1'.to_digit(1);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_char_convert", since = "1.67.0")]
    #[rustc_diagnostic_item = "char_to_digit"]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub const fn to_digit(self, radix: u32) -> Option<u32> {
        assert!(
            radix >= 2 && radix <= 36,
            "to_digit: invalid radix -- radix must be in the range 2 to 36 inclusive"
        );
        // check radix to remove letter handling code when radix is a known constant
        let value = if self > '9' && radix > 10 {
            // mask to convert ASCII letters to uppercase
            const TO_UPPERCASE_MASK: u32 = !0b0010_0000;
            // Converts an ASCII letter to its corresponding integer value:
            // A-Z => 10-35, a-z => 10-35. Other characters produce values >= 36.
            //
            // Add Overflow Safety:
            // By applying the mask after the subtraction, the first addendum is
            // constrained such that it never exceeds u32::MAX - 0x20.
            ((self as u32).wrapping_sub('A' as u32) & TO_UPPERCASE_MASK) + 10
        } else {
            // convert digit to value, non-digits wrap to values > 36
            (self as u32).wrapping_sub('0' as u32)
        };
        // FIXME(const-hack): once then_some is const fn, use it here
        if value < radix { Some(value) } else { None }
    }

    /// 返回一个迭代器（逐个提供元素的工具），它给出某个字符的
    /// 十六进制 Unicode 转义（把字符改写成普通字符组成的写法），结果以 `char` 为单位逐个给出。
    ///
    /// 它会按 Rust 的语法，把字符转义成下面这种形式：
    /// `\u{NNNNNN}`，其中 `NNNNNN` 是十六进制的表示形式。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 当作迭代器使用：
    ///
    /// ```
    /// for c in '❤'.escape_unicode() {
    ///     print!("{c}");
    /// }
    /// println!();
    /// ```
    ///
    /// 直接使用 `println!`：
    ///
    /// ```
    /// println!("{}", '❤'.escape_unicode());
    /// ```
    ///
    /// 两种写法都等同于：
    ///
    /// ```
    /// println!("\\u{{2764}}");
    /// ```
    ///
    /// 使用 [`to_string`](../std/string/trait.ToString.html#tymethod.to_string)：
    ///
    /// ```
    /// assert_eq!('❤'.escape_unicode().to_string(), "\\u{2764}");
    /// ```
    #[must_use = "this returns the escaped char as an iterator, \
                  without modifying the original"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn escape_unicode(self) -> EscapeUnicode {
        EscapeUnicode::new(self)
    }

    /// `escape_debug` 的扩展版本，它可以选择把单引号和双引号
    /// 也转义（转义就是把特殊字符改写成普通字符组成的写法）。这样，单个字符里的单引号
    /// 和字符串里的双引号就都能被转义了。
    #[inline]
    pub(crate) fn escape_debug_ext(self, args: EscapeDebugExtArgs) -> EscapeDebug {
        match self {
            // Special escapes
            '\"' if args.escape_double_quote => EscapeDebug::backslash(ascii::Char::QuotationMark),
            '\'' if args.escape_single_quote => EscapeDebug::backslash(ascii::Char::Apostrophe),
            '\\' => EscapeDebug::backslash(ascii::Char::ReverseSolidus),
            '\n' => EscapeDebug::backslash(ascii::Char::SmallN),
            '\t' => EscapeDebug::backslash(ascii::Char::SmallT),
            '\r' => EscapeDebug::backslash(ascii::Char::SmallR),
            '\0' => EscapeDebug::backslash(ascii::Char::Digit0),

            // ASCII fast path,
            // plus U+FF9E HALFWIDTH KATAKANA VOICED SOUND MARK
            // and U+FF9F HALFWIDTH KATAKANA SEMI-VOICED SOUND MARK
            // which should not be escaped despite being grapheme extenders.
            '\x20'..='\x7E' | '\u{FF9E}' | '\u{FF9F}' => EscapeDebug::printable(self),

            _ if self.is_control()
                || self.is_private_use()
                || self.is_whitespace()
                || self.is_grapheme_extender()
                || self.is_default_ignorable()
                || self.is_format_control()
                || !self.is_assigned() =>
            {
                EscapeDebug::unicode(self)
            }

            _ => EscapeDebug::printable(self),
        }
    }

    /// 返回一个迭代器（逐个提供元素的工具），它给出某个字符经转义
    /// （把特殊字符改写成普通字符组成的写法）后的字面写法，每一项都是 `char`。
    ///
    /// 这里转义字符的方式，和 [`Debug`](core::fmt::Debug) 在
    /// `str` 或 `char` 上的实现类似。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 当作迭代器使用：
    ///
    /// ```
    /// for c in '\n'.escape_debug() {
    ///     print!("{c}");
    /// }
    /// println!();
    /// ```
    ///
    /// 直接使用 `println!`：
    ///
    /// ```
    /// println!("{}", '\n'.escape_debug());
    /// ```
    ///
    /// 两种写法都等同于：
    ///
    /// ```
    /// println!("\\n");
    /// ```
    ///
    /// 使用 [`to_string`](../std/string/trait.ToString.html#tymethod.to_string)：
    ///
    /// ```
    /// assert_eq!('\n'.escape_debug().to_string(), "\\n");
    /// ```
    #[must_use = "this returns the escaped char as an iterator, \
                  without modifying the original"]
    #[stable(feature = "char_escape_debug", since = "1.20.0")]
    #[inline]
    pub fn escape_debug(self) -> EscapeDebug {
        self.escape_debug_ext(EscapeDebugExtArgs::ESCAPE_ALL)
    }

    /// 返回一个迭代器（逐个提供元素的工具），它给出某个字符经转义
    /// （把特殊字符改写成普通字符组成的写法）后的字面写法，每一项都是 `char`。
    ///
    /// 这里的默认规则，是优先让生成的字面量（代码里直接写出来的字符或字符串）在
    /// 多种语言里都合法，包括 C++11 和类似的 C 系
    /// 语言。具体规则如下：
    ///
    /// * 制表符（Tab）被转义成 `\t`。
    /// * 回车符被转义成 `\r`。
    /// * 换行符被转义成 `\n`。
    /// * 单引号被转义成 `\'`。
    /// * 双引号被转义成 `\"`。
    /// * 反斜杠被转义成 `\\`。
    /// * 处于“可打印 ASCII”范围 `0x20` .. `0x7e` 之内的任何字符
    ///   （包括两端）都不会被转义。
    /// * 其他所有字符都会用十六进制 Unicode 转义来表示；详见
    ///   [`escape_unicode`]。
    ///
    /// [`escape_unicode`]: #method.escape_unicode
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 当作迭代器使用：
    ///
    /// ```
    /// for c in '"'.escape_default() {
    ///     print!("{c}");
    /// }
    /// println!();
    /// ```
    ///
    /// 直接使用 `println!`：
    ///
    /// ```
    /// println!("{}", '"'.escape_default());
    /// ```
    ///
    /// 两种写法都等同于：
    ///
    /// ```
    /// println!("\\\"");
    /// ```
    ///
    /// 使用 [`to_string`](../std/string/trait.ToString.html#tymethod.to_string)：
    ///
    /// ```
    /// assert_eq!('"'.escape_default().to_string(), "\\\"");
    /// ```
    #[must_use = "this returns the escaped char as an iterator, \
                  without modifying the original"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn escape_default(self) -> EscapeDefault {
        match self {
            '\t' => EscapeDefault::backslash(ascii::Char::SmallT),
            '\r' => EscapeDefault::backslash(ascii::Char::SmallR),
            '\n' => EscapeDefault::backslash(ascii::Char::SmallN),
            '\\' | '\'' | '\"' => EscapeDefault::backslash(self.as_ascii().unwrap()),
            '\x20'..='\x7e' => EscapeDefault::printable(self.as_ascii().unwrap()),
            _ => EscapeDefault::unicode(self),
        }
    }

    /// 返回这个 `char` 用 UTF-8 编码（把字符变成字节）后需要多少个字节。
    ///
    /// 这个字节数总是在 1 到 4 之间（包括 1 和 4）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let len = 'A'.len_utf8();
    /// assert_eq!(len, 1);
    ///
    /// let len = 'ß'.len_utf8();
    /// assert_eq!(len, 2);
    ///
    /// let len = 'ℝ'.len_utf8();
    /// assert_eq!(len, 3);
    ///
    /// let len = '💣'.len_utf8();
    /// assert_eq!(len, 4);
    /// ```
    ///
    /// `&str` 类型保证它的内容是 UTF-8 编码的，所以我们可以比较两种长度：一是把每个码点（code point，一个字符的编码）都表示成一个
    /// `char` 时一共占多长，二是这些内容直接放在 `&str` 本身里时占多长：
    ///
    /// ```
    /// // as chars
    /// let eastern = '東';
    /// let capital = '京';
    ///
    /// // both can be represented as three bytes
    /// assert_eq!(3, eastern.len_utf8());
    /// assert_eq!(3, capital.len_utf8());
    ///
    /// // as a &str, these two are encoded in UTF-8
    /// let tokyo = "東京";
    ///
    /// let len = eastern.len_utf8() + capital.len_utf8();
    ///
    /// // we can see that they take six bytes total...
    /// assert_eq!(6, tokyo.len());
    ///
    /// // ... just like the &str
    /// assert_eq!(len, tokyo.len());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_char_len_utf", since = "1.52.0")]
    #[inline]
    #[must_use]
    pub const fn len_utf8(self) -> usize {
        len_utf8(self as u32)
    }

    /// 返回这个 `char` 如果用 UTF-16 编码，需要多少个 16 位的
    /// 码元（code unit，编码的基本单位）。
    ///
    /// 对于 Unicode 标量值（scalar value，可以单独当作一个字符的编号）来说，这个数量总是 1 个或 2 个：
    /// 位于[基本多文种平面][basic multilingual plane]里的是 1 个，位于[辅助平面][supplementary planes]里的是 2 个。
    ///
    /// 关于这个概念的更多说明，请看 [`len_utf8()`] 的文档，
    /// 这个函数是它的镜像版本，只不过针对的是 UTF-16 而不是 UTF-8。
    ///
    /// [basic multilingual plane]: http://www.unicode.org/glossary/#basic_multilingual_plane
    /// [supplementary planes]: http://www.unicode.org/glossary/#supplementary_planes
    /// [`len_utf8()`]: #method.len_utf8
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let n = 'ß'.len_utf16();
    /// assert_eq!(n, 1);
    ///
    /// let len = '💣'.len_utf16();
    /// assert_eq!(len, 2);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_char_len_utf", since = "1.52.0")]
    #[inline]
    #[must_use]
    pub const fn len_utf16(self) -> usize {
        len_utf16(self as u32)
    }

    /// 把这个字符用 UTF-8 编码，写进提供的字节缓冲区（存放字节的内存块）里，
    /// 然后返回缓冲区里装着编码后字符的那一段子切片（从原数据里切出来的连续小段）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果缓冲区不够大，就会发生 panic（程序报错并中止）。
    /// 长度为 4 的缓冲区足以编码任何 `char`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 在下面两个例子中，'ß' 都要用两个字节来编码。
    ///
    /// ```
    /// let mut b = [0; 2];
    ///
    /// let result = 'ß'.encode_utf8(&mut b);
    ///
    /// assert_eq!(result, "ß");
    ///
    /// assert_eq!(result.len(), 2);
    /// ```
    ///
    /// 缓冲区太小的情况：
    ///
    /// ```should_panic
    /// let mut b = [0; 1];
    ///
    /// // this panics
    /// 'ß'.encode_utf8(&mut b);
    /// ```
    #[stable(feature = "unicode_encode_char", since = "1.15.0")]
    #[rustc_const_stable(feature = "const_char_encode_utf8", since = "1.83.0")]
    #[inline]
    pub const fn encode_utf8(self, dst: &mut [u8]) -> &mut str {
        // SAFETY: `char` is not a surrogate, so this is valid UTF-8.
        unsafe { from_utf8_unchecked_mut(encode_utf8_raw(self as u32, dst)) }
    }

    /// 把这个字符按本机字节序（这台机器保存多字节数据时用的排列顺序）编码成 UTF-16，写进提供的 `u16` 缓冲区，
    /// 然后返回缓冲区里装着编码后字符的那一段子切片（从原数据里切出来的连续小段）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果缓冲区不够大，就会发生 panic（程序报错并中止）。
    /// 长度为 2 的缓冲区足以编码任何 `char`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 在下面两个例子中，'𝕊' 都要用两个 `u16` 来编码。
    ///
    /// ```
    /// let mut b = [0; 2];
    ///
    /// let result = '𝕊'.encode_utf16(&mut b);
    ///
    /// assert_eq!(result.len(), 2);
    /// ```
    ///
    /// 缓冲区太小的情况：
    ///
    /// ```should_panic
    /// let mut b = [0; 1];
    ///
    /// // this panics
    /// '𝕊'.encode_utf16(&mut b);
    /// ```
    #[stable(feature = "unicode_encode_char", since = "1.15.0")]
    #[rustc_const_stable(feature = "const_char_encode_utf16", since = "1.84.0")]
    #[inline]
    pub const fn encode_utf16(self, dst: &mut [u16]) -> &mut [u16] {
        encode_utf16_raw(self as u32, dst)
    }

    /// 如果这个 `char` 具有 `Alphabetic`（字母）属性，就返回 `true`。
    ///
    /// `Alphabetic` 的[介绍][described]在 Unicode 标准第 4 章（字符属性）中，
    /// [规定][specified]则在 Unicode 字符数据库（Unicode 官方的字符属性资料表）的 [`DerivedCoreProperties.txt`] 里。
    ///
    /// [described]: https://www.unicode.org/versions/latest/core-spec/chapter-4/#G32524
    /// [specified]: https://www.unicode.org/reports/tr44/#Alphabetic
    /// [`DerivedCoreProperties.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// assert!('a'.is_alphabetic());
    /// assert!('京'.is_alphabetic());
    ///
    /// let c = '💝';
    /// // love is many things, but it is not alphabetic
    /// assert!(!c.is_alphabetic());
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn is_alphabetic(self) -> bool {
        match self {
            'a'..='z' | 'A'..='Z' => true,
            '\0'..='\u{A9}' => false,
            _ => unicode::Alphabetic(self),
        }
    }

    /// 如果这个 `char` 具有 `Cased`（有大小写）属性，就返回 `true`。
    /// 一个字符有大小写，当且仅当（意思是两个方向都成立）它是大写、小写或标题式（titlecase，可以理解成首字母大写的形式）的。
    ///
    /// `Cased` 的[介绍][described]在 Unicode 标准第 3 章（字符属性）中，
    /// [规定][specified]则在 Unicode 字符数据库（Unicode 官方的字符属性资料表）的 [`DerivedCoreProperties.txt`] 里。
    ///
    /// [described]: https://www.unicode.org/versions/latest/core-spec/chapter-3/#G44595
    /// [specified]: https://www.unicode.org/reports/tr44/#Cased
    /// [`DerivedCoreProperties.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// assert!('A'.is_cased());
    /// assert!('a'.is_cased());
    /// assert!(!'京'.is_cased());
    /// ```
    #[must_use]
    #[stable(feature = "titlecase", since = "1.102.0")]
    #[inline]
    pub fn is_cased(self) -> bool {
        match self {
            'a'..='z' | 'A'..='Z' => true,
            '\0'..='\u{A9}' => false,
            _ => unicode::Lowercase(self) || unicode::Uppercase(self) || unicode::Lt(self),
        }
    }

    /// 返回这个字符的大小写情况：
    /// 如果 [`self.is_uppercase()`][`char::is_uppercase`]，就返回 [`Some(CharCase::Upper)`][`CharCase::Upper`]；
    /// 如果 [`self.is_lowercase()`][`char::is_lowercase`]，就返回 [`Some(CharCase::Lower)`][`CharCase::Lower`]；
    /// 如果 [`self.is_titlecase()`][`char::is_titlecase`]，就返回 [`Some(CharCase::Title)`][`CharCase::Title`]；
    /// 如果 [`!self.is_cased()`][`char::is_cased`]，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(char_case)]
    /// use core::char::CharCase;
    /// assert_eq!('a'.case(), Some(CharCase::Lower));
    /// assert_eq!('δ'.case(), Some(CharCase::Lower));
    /// assert_eq!('A'.case(), Some(CharCase::Upper));
    /// assert_eq!('Δ'.case(), Some(CharCase::Upper));
    /// assert_eq!('ǅ'.case(), Some(CharCase::Title));
    /// assert_eq!('中'.case(), None);
    /// ```
    #[must_use]
    #[unstable(feature = "char_case", issue = "166360")]
    #[inline]
    pub fn case(self) -> Option<CharCase> {
        match self {
            'a'..='z' => Some(CharCase::Lower),
            'A'..='Z' => Some(CharCase::Upper),
            '\0'..='\u{A9}' => None,
            _ if unicode::Lowercase(self) => Some(CharCase::Lower),
            _ if unicode::Uppercase(self) => Some(CharCase::Upper),
            _ if unicode::Lt(self) => Some(CharCase::Title),
            _ => None,
        }
    }

    /// 如果这个 `char` 具有 `Lowercase`（小写）属性，就返回 `true`。
    ///
    /// `Lowercase` 的[介绍][described]在 Unicode 标准第 4 章（字符属性）中，
    /// [规定][specified]则在 Unicode 字符数据库（Unicode 官方的字符属性资料表）的 [`DerivedCoreProperties.txt`] 里。
    ///
    /// [described]: https://www.unicode.org/versions/latest/core-spec/chapter-4/#G136255
    /// [specified]: https://www.unicode.org/reports/tr44/#Lowercase
    /// [`DerivedCoreProperties.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// assert!('a'.is_lowercase());
    /// assert!('δ'.is_lowercase());
    /// assert!(!'A'.is_lowercase());
    /// assert!(!'Δ'.is_lowercase());
    ///
    /// // The various Chinese scripts and punctuation do not have case, and so:
    /// assert!(!'中'.is_lowercase());
    /// assert!(!' '.is_lowercase());
    /// ```
    ///
    /// 在 const 上下文（编译时就能求值的地方）中使用：
    ///
    /// ```
    /// const CAPITAL_DELTA_IS_LOWERCASE: bool = 'Δ'.is_lowercase();
    /// assert!(!CAPITAL_DELTA_IS_LOWERCASE);
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_unicode_case_lookup", since = "1.84.0")]
    #[inline]
    pub const fn is_lowercase(self) -> bool {
        match self {
            'a'..='z' => true,
            '\0'..='\u{A9}' => false,
            _ => unicode::Lowercase(self),
        }
    }

    /// 如果这个 `char` 的通用类别（Unicode 给每个字符分的大类）是标题式字母（titlecase letter），就返回 `true`。
    /// 从概念上讲，这类字符由一个大写的部分加上后面一个小写的部分组成。
    ///
    /// 标题式字母（也就是通用类别为 `Lt` 的码点，码点可以理解成字符的编号）的[介绍][described]在 Unicode 标准第 4 章
    /// （字符属性）中，[规定][specified]则在 Unicode 字符数据库
    /// （Unicode 官方的字符属性资料表）的 [`UnicodeData.txt`] 里。
    ///
    /// [described]: https://www.unicode.org/versions/latest/core-spec/chapter-4/#G124722
    /// [specified]: https://www.unicode.org/reports/tr44/#GC_Values_Table
    /// [`UnicodeData.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/UnicodeData.txt
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// assert!('ǅ'.is_titlecase());
    /// assert!('ῼ'.is_titlecase());
    /// assert!(!'D'.is_titlecase());
    /// assert!(!'z'.is_titlecase());
    /// assert!(!'中'.is_titlecase());
    /// assert!(!' '.is_titlecase());
    /// ```
    #[must_use]
    #[stable(feature = "titlecase", since = "1.102.0")]
    #[inline]
    pub fn is_titlecase(self) -> bool {
        match self {
            '\0'..='\u{01C4}' => false,
            _ => unicode::Lt(self),
        }
    }

    /// 如果这个 `char` 具有 `Uppercase`（大写）属性，就返回 `true`。
    ///
    /// `Uppercase` 的[介绍][described]在 Unicode 标准第 4 章（字符属性）中，
    /// [规定][specified]则在 Unicode 字符数据库（Unicode 官方的字符属性资料表）的 [`DerivedCoreProperties.txt`] 里。
    ///
    /// [described]: https://www.unicode.org/versions/latest/core-spec/chapter-4/#G136255
    /// [specified]: https://www.unicode.org/reports/tr44/#Uppercase
    /// [`DerivedCoreProperties.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// assert!(!'a'.is_uppercase());
    /// assert!(!'δ'.is_uppercase());
    /// assert!('A'.is_uppercase());
    /// assert!('Δ'.is_uppercase());
    ///
    /// // The various Chinese scripts and punctuation do not have case, and so:
    /// assert!(!'中'.is_uppercase());
    /// assert!(!' '.is_uppercase());
    /// ```
    ///
    /// 在 const 上下文（编译时就能求值的地方）中使用：
    ///
    /// ```
    /// const CAPITAL_DELTA_IS_UPPERCASE: bool = 'Δ'.is_uppercase();
    /// assert!(CAPITAL_DELTA_IS_UPPERCASE);
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_unicode_case_lookup", since = "1.84.0")]
    #[inline]
    pub const fn is_uppercase(self) -> bool {
        match self {
            'A'..='Z' => true,
            '\0'..='\u{BF}' => false,
            _ => unicode::Uppercase(self),
        }
    }

    /// 如果这个 `char` 的通用类别（Unicode 给每个字符分的大类）是数字类的某一种，就返回 `true`。
    ///
    /// 数字类的通用类别（`Nd` 表示十进制数字，`Nl` 表示形似字母的数字
    /// 字符，`No` 表示其他数字字符）是在 Unicode 字符数据库（Unicode 官方的字符属性资料表）中[规定][specified]的，
    /// 见其中的 [`UnicodeData.txt`] 文件。
    ///
    /// 这个方法并不能涵盖所有可以算作数字的字符，例如 '三' 这样的表意数字（汉字里的数字）。
    /// 如果你想要完整的判断，连那些用途重叠的字符也算上，那么可以用
    /// 一个能提供相应字符属性的 Unicode 库或语言处理库
    /// （例如 [`Numeric_Type`]），而不是只看 Unicode 类别。
    ///
    /// 如果你想解析 ASCII 十进制数字（0-9）或 ASCII 的 N 进制数字，请用
    /// `is_ascii_digit` 或 `is_digit`。
    ///
    /// [specified]: https://www.unicode.org/reports/tr44/#GC_Values_Table
    /// [`UnicodeData.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/UnicodeData.txt
    /// [`Numeric_Type`]: https://www.unicode.org/reports/tr44/#Numeric_Type
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// assert!('٣'.is_numeric());
    /// assert!('7'.is_numeric());
    /// assert!('৬'.is_numeric());
    /// assert!('¾'.is_numeric());
    /// assert!('①'.is_numeric());
    /// assert!(!'K'.is_numeric());
    /// assert!(!'و'.is_numeric());
    /// assert!(!'藏'.is_numeric());
    /// assert!(!'三'.is_numeric());
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn is_numeric(self) -> bool {
        match self {
            '0'..='9' => true,
            '\0'..='\u{B1}' => false,
            _ => unicode::N(self),
        }
    }

    /// 如果这个 `char` 满足 [`is_alphabetic()`] 或 [`is_numeric()`] 中的任何一个，就返回 `true`。
    ///
    /// [`is_alphabetic()`]: Self::is_alphabetic
    /// [`is_numeric()`]: Self::is_numeric
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// assert!('٣'.is_alphanumeric());
    /// assert!('7'.is_alphanumeric());
    /// assert!('৬'.is_alphanumeric());
    /// assert!('¾'.is_alphanumeric());
    /// assert!('①'.is_alphanumeric());
    /// assert!('K'.is_alphanumeric());
    /// assert!('و'.is_alphanumeric());
    /// assert!('藏'.is_alphanumeric());
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn is_alphanumeric(self) -> bool {
        match self {
            'a'..='z' | 'A'..='Z' | '0'..='9' => true,
            '\0'..='\u{A9}' => false,
            _ => unicode::Alphabetic(self) || unicode::N(self),
        }
    }

    /// 如果这个 `char` 具有 `White_Space`（空白字符）属性，就返回 `true`。
    ///
    /// `White_Space` 在 Unicode 字符数据库（Unicode 官方的字符属性资料表）的 [`PropList.txt`] 中[规定][specified]。
    ///
    /// [specified]: https://www.unicode.org/reports/tr44/#White_Space
    /// [`PropList.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/PropList.txt
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// assert!(' '.is_whitespace());
    ///
    /// // line break
    /// assert!('\n'.is_whitespace());
    ///
    /// // a non-breaking space
    /// assert!('\u{A0}'.is_whitespace());
    ///
    /// assert!(!'越'.is_whitespace());
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_char_classify", since = "1.87.0")]
    #[inline]
    pub const fn is_whitespace(self) -> bool {
        match self {
            ' ' | '\x09'..='\x0d' => true,
            '\0'..='\u{84}' => false,
            _ => unicode::White_Space(self),
        }
    }

    /// 如果这个 `char` 具有 `XID_Continue` 属性，就返回 `true`。
    ///
    /// `XID_Continue` 在 Unicode 字符数据库（Unicode 官方的字符属性资料表）的 [`DerivedCoreProperties.txt`] 中[规定][specified]。
    ///
    /// [specified]: https://www.unicode.org/reports/tr31
    /// [`DerivedCoreProperties.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt
    ///
    /// 新版 Unicode 可能会按照它的[稳定性政策][stability policy]，往这个集合里加入新字符。
    /// 这*不*算[破坏性变更][breaking change]（让原有用法失效的改动）。
    ///
    /// [stability policy]: https://www.unicode.org/policies/stability_policy.html#Identifier
    /// [breaking change]: char::UNICODE_VERSION
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(char_is_xid)]
    ///
    /// assert!('A'.is_xid_continue());
    /// assert!('9'.is_xid_continue());
    /// assert!('_'.is_xid_continue());
    ///
    /// assert!(!' '.is_xid_continue());
    /// ```
    #[must_use]
    #[unstable(feature = "char_is_xid", issue = "164841")]
    #[inline]
    pub fn is_xid_continue(self) -> bool {
        match self {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '_' => true,
            '\0'..='\u{A9}' => false,
            _ => unicode::XID_Continue(self),
        }
    }

    /// 如果这个 `char` 具有 `XID_Start` 属性，就返回 `true`。
    ///
    /// `XID_Start` 在 Unicode 字符数据库（Unicode 官方的字符属性资料表）的 [`DerivedCoreProperties.txt`] 中[规定][specified]。
    ///
    /// [specified]: https://www.unicode.org/reports/tr31
    /// [`DerivedCoreProperties.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt
    ///
    /// 新版 Unicode 可能会按照它的[稳定性政策][stability policy]，往这个集合里加入新字符。
    /// 这*不*算[破坏性变更][breaking change]（让原有用法失效的改动）。
    ///
    /// [stability policy]: https://www.unicode.org/policies/stability_policy.html#Identifier
    /// [breaking change]: char::UNICODE_VERSION
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(char_is_xid)]
    ///
    /// assert!('A'.is_xid_start());
    ///
    /// assert!(!' '.is_xid_start());
    /// assert!(!'9'.is_xid_start());
    /// assert!(!'_'.is_xid_start());
    /// ```
    #[must_use]
    #[unstable(feature = "char_is_xid", issue = "164841")]
    #[inline]
    pub fn is_xid_start(self) -> bool {
        match self {
            'a'..='z' | 'A'..='Z' => true,
            '\0'..='\u{A9}' => false,
            _ => unicode::XID_Start(self),
        }
    }

    /// 如果这个 `char` 的通用类别（Unicode 给每个字符分的大类）是控制码（不显示成文字、用来表示控制动作的字符），就返回 `true`。
    ///
    /// 控制码（通用类别为 `Cc` 的码位，即 Unicode 给字符分配的编号）的[介绍][described]在 Unicode 标准第 23 章
    /// （特殊区域和格式字符）中，[规定][specified]则在 Unicode 字符
    /// 数据库（Unicode 官方的字符属性资料表）的 [`UnicodeData.txt`] 里。Unicode 控制码的完整集合是
    /// `'\0'..='\x1f' | '\x7f'..='\u{9f}'`，而且永远不会改变。
    ///
    /// [described]: https://www.unicode.org/versions/latest/core-spec/chapter-23/#G20365
    /// [specified]: https://www.unicode.org/reports/tr44/#GC_Values_Table
    /// [`UnicodeData.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/UnicodeData.txt
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// assert!('\t'.is_control());
    /// assert!('\n'.is_control());
    /// assert!('\u{9C}'.is_control()); // STRING TERMINATOR
    /// assert!(!'q'.is_control());
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_is_control", since = "1.97.0")]
    #[inline]
    pub const fn is_control(self) -> bool {
        // According to
        // https://www.unicode.org/policies/stability_policy.html#Property_Value,
        // the set of codepoints in `Cc` will never change.
        // So we can just hard-code the patterns to match against instead of using a table.
        matches!(self, '\0'..='\x1f' | '\x7f'..='\u{9f}')
    }

    /// 如果这个 `char` 的通用类别（Unicode 给每个字符分的大类）是[私用字符][private-use characters]，就返回 `true`。
    /// 这些字符的含义不由 Unicode 规定；各个程序
    /// 和用户可以随意给它们指定任何含义。
    ///
    /// [private-use characters]: https://www.unicode.org/faq/private_use#private_use
    ///
    /// 私用字符（通用类别为 `Co` 的码位，即 Unicode 给字符分配的编号）的[介绍][described]在 Unicode 标准第 23 章
    /// （特殊区域和格式字符）中，[规定][specified]则在
    /// Unicode 字符数据库（Unicode 官方的字符属性资料表）的 [`UnicodeData.txt`] 里。私用字符的完整集合是
    /// `'\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{FFFFD}' | '\u{100000}'..='\u{10FFFD}'`，
    /// 而且永远不会改变。
    ///
    /// [described]: https://www.unicode.org/versions/latest/core-spec/chapter-23/#G19184
    /// [specified]: https://www.unicode.org/reports/tr44/#GC_Values_Table
    /// [`UnicodeData.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/UnicodeData.txt
    ///
    #[must_use]
    #[unstable(feature = "char_unassigned_private_use", issue = "158322")]
    #[inline]
    pub const fn is_private_use(self) -> bool {
        // According to
        // https://www.unicode.org/policies/stability_policy.html#Property_Value,
        // the set of codepoints in `Co` will never change.
        // So we can just hard-code the patterns to match against instead of using a table.
        matches!(self, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{FFFFD}' | '\u{100000}'..='\u{10FFFD}')
    }

    /// 如果这个 `char` 的通用类别（Unicode 给每个字符分的大类）是格式控制符（本身不显示、用来影响文字排版方式的字符），就返回 `true`。
    ///
    /// 格式控制符（通用类别为 `Cf` 的码位，即 Unicode 给字符分配的编号）的[介绍][described]在 Unicode 标准第 4 章
    /// （字符属性）中，[规定][specified]则在 Unicode 字符
    /// 数据库（Unicode 官方的字符属性资料表）的 [`UnicodeData.txt`] 里。
    ///
    /// [described]: https://www.unicode.org/versions/latest/core-spec/chapter-4/#G134153
    /// [specified]: https://www.unicode.org/reports/tr44/#GC_Values_Table
    /// [`UnicodeData.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/UnicodeData.txt
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```ignore(private)
    /// assert!('\u{AD}'.is_format_control()); // SOFT HYPHEN
    /// assert!('\u{200B}'.is_format_control()); // ZERO WIDTH SPACE
    /// assert!('\u{E0041}'.is_format_control()); // TAG LATIN CAPITAL LETTER A
    /// assert!('۝'.is_format_control()); // ARABIC END OF AYAH
    /// assert!('𓐲'.is_format_control()); // EGYPTIAN HIEROGLYPH INSERT AT TOP START
    /// assert!(!'q'.is_format_control());
    /// ```
    #[must_use]
    #[inline]
    fn is_format_control(self) -> bool {
        self > '\u{AC}' && unicode::Cf(self)
    }

    /// 如果截至下面这个版本，Unicode 已经赋予了这个 `char` 含义，就返回 `true`：
    /// [`UNICODE_VERSION`]。
    ///
    /// [`UNICODE_VERSION`]: Self::UNICODE_VERSION
    ///
    /// Unicode 的许多[稳定性政策][stability policies]只对已分配（已有含义）的字符适用。
    ///
    /// [stability policies]: https://www.unicode.org/policies/stability_policy.html
    ///
    /// 目前尚未分配的字符（也就是这个方法对它返回 `false` 的字符）
    /// 在未来的 Unicode 版本中可能会被赋予含义，
    /// 但 66 个[非字符][noncharacters]（永远不当作字符使用的码位）除外，它们永远不会被赋予含义。
    ///
    /// [noncharacters]: https://www.unicode.org/faq/private_use.html#noncharacters
    ///
    /// 一个字符如果出现在 [`UnicodeData.txt`] 里，就算作已分配。
    /// 未分配的字符的通用类别是 `Cn`，相关[介绍][described]在 Unicode 标准第 4 章
    /// （字符属性）中。
    ///
    /// [`UnicodeData.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/UnicodeData.txt
    /// [described]: https://www.unicode.org/versions/latest/core-spec/chapter-4/#G134153
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(char_unassigned_private_use)]
    /// assert!('γ'.is_assigned()); // once a character is assigned, it stays assigned forever
    /// assert!(!'\u{FFFE}'.is_assigned()); // noncharacter, will never be assigned
    ///
    /// // Not currently assigned, but may be in the future,
    /// // so we shouldn't rely on the current status
    /// /* assert!(!'\u{7AAAA}'.is_assigned()); */
    /// ```
    #[must_use]
    #[unstable(feature = "char_unassigned_private_use", issue = "158322")]
    #[inline]
    pub fn is_assigned(self) -> bool {
        match self {
            '\0'..='\u{377}' => true,
            '\u{378}'..='\u{3FFFD}' => !unicode::Cn_planes_0_3(self),
            // Assigned character ranges in planes 4 and above.
            // `src/tools/unicode-table-generator/src/main.rs` asserts that this is correct
            '\u{E0001}'
            | '\u{E0020}'..='\u{E007F}'
            | '\u{E0100}'..='\u{E01EF}'
            | '\u{F0000}'..='\u{FFFFD}'
            | '\u{100000}'..='\u{10FFFD}' => true,
            _ => false,
        }
    }

    /// 如果这个 `char` 具有 `Default_Ignorable_Code_Point`（默认可忽略码位）属性，就返回 `true`。
    /// 这些字符[在后备显示（无法正常显示字符时采用的替代方式）中应当显示为不可见](https://www.unicode.org/faq/unsup_char#3)。
    ///
    /// `Default_Ignorable_Code_Point` 的[介绍][described]在 Unicode 标准第 5 章（实现指南）中，
    /// [规定][specified]则在 Unicode 字符数据库（Unicode 官方的字符属性资料表）的 [`DerivedCoreProperties.txt`] 里。
    ///
    /// [described]: https://www.unicode.org/versions/latest/core-spec/chapter-5/#G40120
    /// [specified]: https://www.unicode.org/reports/tr44/#Default_Ignorable_Code_Point
    /// [`DerivedCoreProperties.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(default_ignorable)]
    /// assert!('\u{AD}'.is_default_ignorable()); // SOFT HYPHEN
    /// assert!('\u{115F}'.is_default_ignorable()); // HANGUL CHOSEONG FILLER
    /// assert!('\u{200B}'.is_default_ignorable()); // ZERO WIDTH SPACE
    /// assert!('\u{E0041}'.is_default_ignorable()); // TAG LATIN CAPITAL LETTER A
    /// assert!(!'۝'.is_default_ignorable()); // ARABIC END OF AYAH
    /// assert!(!'𓐲'.is_default_ignorable()); // EGYPTIAN HIEROGLYPH INSERT AT TOP START
    /// assert!(!' '.is_default_ignorable());
    /// assert!(!'\n'.is_default_ignorable());
    /// assert!(!'\0'.is_default_ignorable());
    /// assert!(!'q'.is_default_ignorable());
    /// ```
    #[must_use]
    #[unstable(feature = "default_ignorable", issue = "160583")]
    #[inline]
    pub fn is_default_ignorable(self) -> bool {
        self > '\u{AC}' && unicode::Default_Ignorable_Code_Point(self)
    }

    /// 如果这个 `char` 具有 `Grapheme_Extend`（字素扩展：依附在前一个字符上的附加符号）属性，就返回 `true`。
    ///
    /// `Grapheme_Extend` 的[介绍][described]在 Unicode 标准第 3 章（一致性）中，
    /// [规定][specified]则在 Unicode 字符数据库（Unicode 官方的字符属性资料表）的 [`DerivedCoreProperties.txt`] 里。
    ///
    /// [described]: https://www.unicode.org/versions/latest/core-spec/chapter-3/#G41165
    /// [specified]: https://www.unicode.org/reports/tr44/#Grapheme_Extend
    /// [`DerivedCoreProperties.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt
    #[must_use]
    #[inline]
    fn is_grapheme_extender(self) -> bool {
        self > '\u{02FF}' && unicode::Grapheme_Extend(self)
    }

    /// 如果这个 `char` 具有 `Case_Ignorable`（大小写可忽略）属性，就返回 `true`。这个只在少数地方用到的属性
    /// 用来实现希腊字母 sigma（大写 'Σ'）那套取决于上下文的大小写转换，
    /// 因为它有两种小写形式。
    ///
    /// `Case_Ignorable` 的[介绍][described]在 Unicode 核心规范第 3 章（一致性）中，
    /// [规定][specified]则在 Unicode 字符数据库（Unicode 官方的字符属性资料表）的 [`DerivedCoreProperties.txt`] 里。
    /// 更多信息请看上述资料，以及 [`to_lowercase()`] 的文档。
    ///
    /// [described]: https://www.unicode.org/versions/latest/core-spec/chapter-3/#G63116
    /// [specified]: https://www.unicode.org/reports/tr44/#Case_Ignorable
    /// [`DerivedCoreProperties.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/DerivedCoreProperties.txt
    /// [`to_lowercase()`]: Self::to_lowercase()
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// assert!('.'.is_case_ignorable());
    /// assert!('\u{AD}'.is_case_ignorable()); // SOFT HYPHEN
    /// assert!('ʰ'.is_case_ignorable()); // MODIFIER LETTER SMALL H
    /// assert!('\u{0300}'.is_case_ignorable()); // COMBINING GRAVE ACCENT
    /// assert!('\u{0345}'.is_case_ignorable()); // COMBINING GREEK YPOGEGRAMMENI
    /// assert!(!'a'.is_case_ignorable());
    /// assert!(!' '.is_case_ignorable());
    /// assert!(!';'.is_case_ignorable());
    /// ```
    #[must_use]
    #[inline]
    #[stable(feature = "case_ignorable", since = "1.102.0")]
    pub fn is_case_ignorable(self) -> bool {
        if self.is_ascii() {
            matches!(self, '\'' | '.' | ':' | '^' | '`')
        } else {
            unicode::Case_Ignorable(self)
        }
    }

    /// 返回一个迭代器（逐项取出数据的工具），它给出这个 `char` 的小写映射，形式为一个或多个
    /// `char`。
    ///
    /// 如果这个 `char` 没有小写映射，迭代器就给出同一个 `char`。
    ///
    /// 如果这个 `char` 有一个一对一的小写映射，而且它是由 [Unicode 字符
    /// 数据库][ucd]（Unicode 官方的字符属性资料表）的 [`UnicodeData.txt`] 给出的，那么迭代器就给出那个 `char`。
    ///
    /// [ucd]: https://www.unicode.org/reports/tr44/
    /// [`UnicodeData.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/UnicodeData.txt
    ///
    /// 如果这个 `char` 会展开成多个 `char`，迭代器就给出那些 `char`，它们由
    /// [`SpecialCasing.txt`] 给出。一次大小写映射中 `char` 的数量最多是 3。
    ///
    /// 这个操作执行的是无条件的映射，不做本地化调整（tailoring，按语言或地区修改规则）。也就是说，转换
    /// 与上下文和语言无关。更多信息请看[下文](#notes-on-context-and-locale)
    /// 的说明。
    ///
    /// 在 [Unicode 标准][Unicode Standard] 中，第 4 章（字符属性）总体讨论大小写映射，
    /// 第 3 章（一致性）讨论大小写转换的默认算法。
    ///
    /// [Unicode Standard]: https://www.unicode.org/versions/latest/
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 作为迭代器使用：
    ///
    /// ```
    /// for c in 'İ'.to_lowercase() {
    ///     print!("{c}");
    /// }
    /// println!();
    /// ```
    ///
    /// 直接使用 `println!`：
    ///
    /// ```
    /// println!("{}", 'İ'.to_lowercase());
    /// ```
    ///
    /// 这两种写法都等同于：
    ///
    /// ```
    /// println!("i\u{307}");
    /// ```
    ///
    /// 使用 [`to_string`](../std/string/trait.ToString.html#tymethod.to_string)：
    ///
    /// ```
    /// assert_eq!('C'.to_lowercase().to_string(), "c");
    ///
    /// // Sometimes the result is more than one character:
    /// assert_eq!('İ'.to_lowercase().to_string(), "i\u{307}");
    ///
    /// // Characters that do not have both uppercase and lowercase
    /// // convert into themselves.
    /// assert_eq!('山'.to_lowercase().to_string(), "山");
    /// ```
    /// # <a id="notes-on-context-and-locale"></a>关于上下文和区域设置的说明
    ///
    /// 正如前面所说，这个方法不会考虑语言或上下文。
    /// 下面是一些可能相关的情形，列得并不全面。
    /// 如果你的代码需要处理依赖区域设置（locale，语言和地区的设定）的大小写转换，可以考虑使用
    /// 外部 crate（Rust 代码包），比如 [`icu_casemap`](https://crates.io/crates/icu_casemap)，
    /// 它由 Unicode 开发。
    ///
    /// ## <a id="greek-sigma"></a>希腊字母 sigma
    ///
    /// 在希腊语中，字母 sigma（大写 'Σ'）有两种小写形式：
    /// 'σ' 用于大多数情况，而 'ς' 只
    /// 出现在词尾。[`char::to_lowercase()`] 总是使用第一种形式：
    ///
    /// ```
    /// assert_eq!('Σ'.to_lowercase().to_string(), "σ");
    /// ```
    ///
    /// `str::to_lowercase()`（仅当有 `alloc` crate 时可用）
    /// *确实*能正确处理这种依赖上下文的映射，
    /// 所以如果可以，请优先使用那个方法。另外，你也可以用
    /// [`is_cased()`] 和 [`is_case_ignorable()`] 自己实现它。
    /// 更多细节请看 Unicode 标准的[表 3.17][Table 3.17]中的 `Final_Sigma`，
    /// 以及 [`SpecialCasing.txt`]。
    ///
    /// [`is_cased()`]: Self::is_cased()
    /// [`is_case_ignorable()`]: Self::is_case_ignorable()
    /// [Table 3.17]: https://www.unicode.org/versions/latest/core-spec/chapter-3/#G54277
    ///
    /// ## <a id="turkish-and-azeri-iıİi"></a>土耳其语和阿塞拜疆语的 I/ı/İ/i
    ///
    /// 在土耳其语和阿塞拜疆语中，与拉丁字母 'i' 相当的字母有五种形式，而不是两种：
    ///
    /// * “无点”的：I / ı，有时写作 ï
    /// * “有点”的：İ / i
    ///
    /// 注意，无点的大写 'I' 和拉丁字母中的那个 'I' 是同一个码位（Unicode 给字符分配的编号）。因此：
    ///
    /// ```
    /// let lower_i = 'I'.to_lowercase().to_string();
    /// ```
    ///
    /// `'I'` 的正确小写形式取决于文本所用的语言：如果文本是
    /// `en-US`（美式英语），应该是 `"i"`；但如果是 `tr-TR`（土耳其语）或 `az-AZ`（阿塞拜疆语），应该
    /// 是 `"ı"`。`to_lowercase()` 没有考虑这一点，所以：
    ///
    /// ```
    /// let lower_i = 'I'.to_lowercase().to_string();
    ///
    /// assert_eq!(lower_i, "i");
    /// ```
    ///
    /// 这一点在各种语言里都成立。
    ///
    /// [`SpecialCasing.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/SpecialCasing.txt
    #[must_use = "this returns the lowercased character as a new iterator, \
                  without modifying the original"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn to_lowercase(self) -> ToLowercase {
        ToLowercase(CaseMappingIter::new(conversions::to_lower(self)))
    }

    /// 返回一个迭代器（逐项取出数据的工具），它给出这个 `char` 的标题式（titlecase）映射，形式为一个或多个
    /// `char`。
    ///
    /// 它通常（但并非总是）等同于
    /// [`to_uppercase()`] 返回的大写映射。想把一个词的
    /// 首字母（Only The First Letter）大写时，请优先用这个方法；想要全大写（ALL CAPS）时，请用 [`to_uppercase()`]。
    /// 请看[下文](#difference-from-uppercase)，
    /// 那里详细解释了这两个方法的区别。
    ///
    /// 如果这个 `char` 没有标题式映射，迭代器就给出同一个 `char`。
    ///
    /// 如果这个 `char` 有一个一对一的标题式映射，而且它是由 [Unicode 字符
    /// 数据库][ucd]（Unicode 官方的字符属性资料表）的 [`UnicodeData.txt`] 给出的，那么迭代器就给出那个 `char`。
    ///
    /// [ucd]: https://www.unicode.org/reports/tr44/
    /// [`UnicodeData.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/UnicodeData.txt
    ///
    /// 如果这个 `char` 会展开成多个 `char`，迭代器就给出那些 `char`，它们由
    /// [`SpecialCasing.txt`] 给出。一次大小写映射中 `char` 的数量最多是 3。
    ///
    /// [`SpecialCasing.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/SpecialCasing.txt
    ///
    /// 这个操作执行的是无条件的映射，不做本地化调整（tailoring，按语言或地区修改规则）。也就是说，转换
    /// 与上下文和语言无关。更多信息请看[下文](#note-on-locale)
    /// 的说明。
    ///
    /// 在 [Unicode 标准][Unicode Standard] 中，第 4 章（字符属性）总体讨论大小写映射，
    /// 第 3 章（一致性）讨论大小写转换的默认算法。
    ///
    /// [Unicode Standard]: https://www.unicode.org/versions/latest/
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 作为迭代器使用：
    ///
    /// ```
    /// for c in 'ß'.to_titlecase() {
    ///     print!("{c}");
    /// }
    /// println!();
    /// ```
    ///
    /// 直接使用 `println!`：
    ///
    /// ```
    /// println!("{}", 'ß'.to_titlecase());
    /// ```
    ///
    /// 这两种写法都等同于：
    ///
    /// ```
    /// println!("Ss");
    /// ```
    ///
    /// 使用 [`to_string`](../std/string/trait.ToString.html#tymethod.to_string)：
    ///
    /// ```
    /// assert_eq!('c'.to_titlecase().to_string(), "C");
    /// assert_eq!('ა'.to_titlecase().to_string(), "ა");
    /// assert_eq!('ǆ'.to_titlecase().to_string(), "ǅ");
    /// assert_eq!('ᾨ'.to_titlecase().to_string(), "ᾨ");
    ///
    /// // Sometimes the result is more than one character:
    /// assert_eq!('ß'.to_titlecase().to_string(), "Ss");
    ///
    /// // Characters that do not have separate cased forms
    /// // convert into themselves.
    /// assert_eq!('山'.to_titlecase().to_string(), "山");
    /// ```
    ///
    /// # <a id="difference-from-uppercase"></a>与大写形式的区别
    ///
    /// 目前有三类字符，[`to_uppercase()`]
    /// 和 `to_titlecase()` 会给出不同的结果：
    ///
    /// ## <a id="georgian-script"></a>格鲁吉亚文
    ///
    /// 现代格鲁吉亚字母表中的每个字母都可以写成两种形式之一：
    /// 常见的类似小写的 "mkhedruli" 形式，以及一种类似大写的 "mtavruli"
    /// 形式。不过，和大多数有大小写之分的文字里的大写字母不同，在普通正文中，mtavruli 通常不用来
    /// 开头句子、表示专有名词（人名、地名等），或用于其他任何用途。
    /// 它只用在标题和小标题里，而这些标题会完全
    /// 用 mtavruli 写成。因此，对一个格鲁吉亚字母使用 [`to_uppercase()`]，
    /// 得到的是 mtavruli 形式，而 `to_titlecase()` 得到的是 mkhedruli 形式。
    ///
    /// ```
    /// let ani = 'ა'; // First letter of the Georgian alphabet, in mkhedruli form
    ///
    /// // Titlecasing mkhedruli maps it to itself...
    /// assert_eq!(ani.to_titlecase().to_string(), ani.to_string());
    ///
    /// // but uppercasing it maps it to mtavruli
    /// assert_eq!(ani.to_uppercase().to_string(), "Ა");
    /// ```
    ///
    /// ## <a id="compatibility-digraphs-for-latin-alphabet-serbo-croatian"></a>塞尔维亚-克罗地亚语（拉丁字母）的兼容性二合字母
    ///
    /// 塞尔维亚-克罗地亚语（波斯尼亚语、克罗地亚语、黑山语和塞尔维亚语）的
    /// 标准拉丁字母表包含
    /// 三个二合字母（两个字母合起来表示一个音）：Dž、Lj 和 Nj。它们通常写成
    /// 两个字符。不过，为了兼容旧的字符集，
    /// Unicode 也收录了这些二合字母的单字符版本。
    /// 每一个都有大写、标题式和小写三个版本：
    ///
    /// - `'Ǆ'`、`'ǅ'`、`'ǆ'`
    /// - `'Ǉ'`、`'ǈ'`、`'ǉ'`
    /// - `'Ǌ'`、`'ǋ'`、`'ǌ'`
    ///
    /// Unicode 还为 Dz 二合字母额外编码了一组大小写三件套（大写、标题式、小写各一个），
    /// 这里是不带 caron（字母上方的 ˇ 符号）的：`'Ǳ'`、`'ǲ'`、`'ǳ'`。
    ///
    /// ## <a id="iota-subscritped-greek-vowels"></a>带 iota 下标的希腊语元音
    ///
    /// 在古希腊语中，长元音 alpha（α）、eta（η）和 omega（ω）
    /// 后面有时会跟着一个 iota（ι），构成双元音（两个元音合在一起读）。随着时间推移，
    /// 这种双元音的读音慢慢消失了，iota 变成了不发音的字母。
    /// 最终，ι 也从拼写中消失了。
    /// 不过，人们仍然需要如实表示古代文本。
    ///
    /// 现代出版的古希腊语文本通常用一个缩小版的
    /// ι 符号来表示不发音的 iota，同时把它们和那些
    /// 仍然影响发音的 ι 区分开。具体的标准
    /// 因出版物而异。有的把不发音的 ι 画在它所属元音的
    /// 下方（下标，subscript），也有的把它放在该元音的右边（旁置，adscript）。
    /// 不发音的 ι 符号在大小写转换中如何处理，也各不相同。
    ///
    /// Unicode 标准在它的默认大小写规则中，选择把
    /// 带 iota 下标的小写希腊语元音（例如 `'ᾠ'`）的标题式定为带
    /// iota 下标的大写元音（`'ᾨ'`），而把大写定为大写元音后面跟上
    /// 全尺寸的大写 iota（`"ὨΙ"`）。这只是众多约定中的一种，
    /// 也是常见的做法之一，不过 Unicode 最终选定的是这一种，
    /// 所以这个方法也照它来做。
    ///
    /// # <a id="note-on-locale"></a>关于区域设置的说明
    ///
    /// 如上所述，这个方法不受区域设置（locale，语言和地区的设定）的影响。
    /// 如果你需要区域设置方面的支持，可以考虑使用外部 crate（Rust 代码包），
    /// 比如 [`icu_casemap`](https://crates.io/crates/icu_casemap)，
    /// 它由 Unicode 开发。下面说明一个常见的
    /// 与区域设置有关的大小写问题（此外还有别的问题）：
    ///
    /// 在土耳其语和阿塞拜疆语中，与拉丁字母 'i' 相当的字母有五种形式，而不是两种：
    ///
    /// * 'Dotless'（不带点的）：I / ı，有时写作 ï
    /// * 'Dotted'（带点的）：İ / i
    ///
    /// 注意，小写的带点 'i' 和拉丁字母中的那个 'i' 是同一个码位（Unicode 给字符分配的编号）。因此：
    ///
    /// ```
    /// let upper_i = 'i'.to_titlecase().to_string();
    /// ```
    ///
    /// `'i'` 的正确标题式取决于文本所用的语言：如果文本是
    /// `en-US`（美式英语），应该是 `"I"`；但如果是 `tr-TR`（土耳其语）或 `az-AZ`（阿塞拜疆语），应该
    /// 是 `"İ"`。`to_titlecase()` 没有考虑这一点，所以：
    ///
    /// ```
    /// let upper_i = 'i'.to_titlecase().to_string();
    ///
    /// assert_eq!(upper_i, "I");
    /// ```
    ///
    /// 这一点在各种语言里都成立。
    ///
    /// [`to_uppercase()`]: Self::to_uppercase()
    #[must_use = "this returns the titlecased character as a new iterator, \
                  without modifying the original"]
    #[stable(feature = "titlecase", since = "1.102.0")]
    #[inline]
    pub fn to_titlecase(self) -> ToTitlecase {
        ToTitlecase(CaseMappingIter::new(conversions::to_title(self)))
    }

    /// 返回一个迭代器（逐项取出数据的工具），它给出这个 `char` 的大写映射，形式为一个或多个
    /// `char`。
    ///
    /// 把一个单词转成全大写（ALL CAPS）时，优先用这个方法；但如果你想只大写第一个字母（Only The First Letter），可以考虑改用 [`to_titlecase()`]。
    /// 想进一步了解两者的区别，请看那个方法的
    /// 文档，那里有更多信息。
    ///
    /// 如果这个 `char` 没有大写映射，迭代器就给出同一个 `char`。
    ///
    /// 如果这个 `char` 有一个一对一的大写映射，而且它是由 [Unicode 字符
    /// 数据库][ucd]（Unicode 官方的字符属性资料表）的 [`UnicodeData.txt`] 给出的，那么迭代器就给出那个 `char`。
    ///
    /// [ucd]: https://www.unicode.org/reports/tr44/
    /// [`UnicodeData.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/UnicodeData.txt
    ///
    /// 如果这个 `char` 会展开成多个 `char`，迭代器就给出那些 `char`，它们由
    /// [`SpecialCasing.txt`] 给出。一次大小写映射中 `char` 的数量最多是 3。
    ///
    /// [`SpecialCasing.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/SpecialCasing.txt
    ///
    /// 这个操作执行的是无条件的映射，不做本地化调整（tailoring，按语言或地区修改规则）。也就是说，转换
    /// 与上下文和语言无关。更多信息请看[下文](#note-on-locale)
    /// 的说明。
    ///
    /// 在 [Unicode 标准][Unicode Standard] 中，第 4 章（字符属性）总体讨论大小写映射，
    /// 第 3 章（一致性）讨论大小写转换的默认算法。
    ///
    /// [Unicode Standard]: https://www.unicode.org/versions/latest/
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `'ﬅ'`（U+FB05）是单个 Unicode 码位（一个连字，也就是把几个字母连写成一个字符），它的大写映射是 "ST"。
    ///
    /// 作为迭代器使用：
    ///
    /// ```
    /// for c in 'ﬅ'.to_uppercase() {
    ///     print!("{c}");
    /// }
    /// println!();
    /// ```
    ///
    /// 直接使用 `println!`：
    ///
    /// ```
    /// println!("{}", 'ﬅ'.to_uppercase());
    /// ```
    ///
    /// 这两种写法都等同于：
    ///
    /// ```
    /// println!("ST");
    /// ```
    ///
    /// 使用 [`to_string`](../std/string/trait.ToString.html#tymethod.to_string)：
    ///
    /// ```
    /// assert_eq!('c'.to_uppercase().to_string(), "C");
    /// assert_eq!('ა'.to_uppercase().to_string(), "Ა");
    /// assert_eq!('ǆ'.to_uppercase().to_string(), "Ǆ");
    ///
    /// // Sometimes the result is more than one character:
    /// assert_eq!('ﬅ'.to_uppercase().to_string(), "ST");
    /// assert_eq!('ᾨ'.to_uppercase().to_string(), "ὨΙ");
    ///
    /// // Characters that do not have both uppercase and lowercase
    /// // convert into themselves.
    /// assert_eq!('山'.to_uppercase().to_string(), "山");
    /// ```
    ///
    /// # <a id="note-on-locale"></a>关于区域设置的说明
    ///
    /// 如上所述，这个方法不受区域设置（locale，语言和地区的设定）的影响。
    /// 如果你需要区域设置方面的支持，可以考虑使用外部 crate（Rust 代码包），
    /// 比如 [`icu_casemap`](https://crates.io/crates/icu_casemap)，
    /// 它由 Unicode 开发。下面说明一个常见的
    /// 与区域设置有关的大小写问题（此外还有别的问题）：
    ///
    /// 在土耳其语和阿塞拜疆语中，与拉丁字母 'i' 相当的字母有五种形式，而不是两种：
    ///
    /// * 'Dotless'（不带点的）：I / ı，有时写作 ï
    /// * 'Dotted'（带点的）：İ / i
    ///
    /// 注意，小写的带点 'i' 和拉丁字母中的那个 'i' 是同一个码位（Unicode 给字符分配的编号）。因此：
    ///
    /// ```
    /// let upper_i = 'i'.to_uppercase().to_string();
    /// ```
    ///
    /// `'i'` 的正确大写形式取决于文本所用的语言：如果文本是
    /// `en-US`（美式英语），应该是 `"I"`；但如果是 `tr-TR`（土耳其语）或 `az-AZ`（阿塞拜疆语），应该
    /// 是 `"İ"`。`to_uppercase()` 没有考虑这一点，所以：
    ///
    /// ```
    /// let upper_i = 'i'.to_uppercase().to_string();
    ///
    /// assert_eq!(upper_i, "I");
    /// ```
    ///
    /// 这一点在各种语言里都成立。
    ///
    /// [`to_titlecase()`]: Self::to_titlecase()
    #[must_use = "this returns the uppercased character as a new iterator, \
                  without modifying the original"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn to_uppercase(self) -> ToUppercase {
        ToUppercase(CaseMappingIter::new(conversions::to_upper(self)))
    }

    /// 返回一个迭代器（逐项取出数据的工具），它给出这个 `char` 的大小写折叠（case folding）结果，形式为一个或多个
    /// `char`。
    ///
    /// 大小写折叠是为了做不区分大小写的字符串比较而设计的。
    /// 折叠后的字符串通常不应该直接展示给用户。对大多数
    /// （但不是全部）字符来说，大小写折叠映射和小写映射是一样的。
    ///
    /// 这个迭代器给出这个 `char` 按通用（common）或完整（full）大小写折叠得到的 `char`（可能不止一个），
    /// 结果由 [Unicode 字符数据库][ucd]（Unicode 官方的字符属性资料表）的 [`CaseFolding.txt`] 给出。
    /// 一次大小写折叠中 `char` 的数量最多是 3。
    ///
    /// [ucd]: https://www.unicode.org/reports/tr44/
    /// [`CaseFolding.txt`]: https://www.unicode.org/Public/UCD/latest/ucd/CaseFolding.txt
    ///
    ///
    /// 这个方法不做[规范化][normalization]（normalization，例如 NFC），所以看起来一样、意思也一样的字符，
    /// 大小写折叠的结果仍可能不同。例如，`'ά'`（U+03AC，带 tonos 重音号的希腊小写字母 alpha）
    /// 和 `'ά'`（U+1F71，带 oxia 重音号的希腊小写字母 alpha）被当成不同的字符，
    /// 尽管 Unicode 认为它们是规范化等价（canonically equivalent，按标准应看作同一个字符）的。
    ///
    /// 此外，这个方法与语言/区域设置无关，
    /// 所以土耳其语和阿塞拜疆语里 I/ı/İ/i 的特殊行为不会被处理。
    ///
    /// 在 [Unicode 标准][Unicode Standard] 中，第 4 章（字符属性）总体讨论大小写折叠，
    /// 第 3 章（一致性）讨论大小写折叠的默认算法。
    ///
    /// [Unicode Standard]: https://www.unicode.org/versions/latest/
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 德语的 sharp S，也就是 `'ß'`（U+DF），是单个 Unicode 码位，
    /// 大小写折叠的结果是 `"ss"`。它的大写形式 '`ẞ`'（U+1E9E）
    /// 也有相同的大小写折叠结果。
    ///
    /// 作为迭代器使用：
    ///
    /// ```
    /// #![feature(casefold)]
    /// assert!('ß'.to_casefold_unnormalized().eq(['s', 's']));
    /// assert!('ẞ'.to_casefold_unnormalized().eq(['s', 's']));
    /// ```
    ///
    /// 使用 [`to_string`](../std/string/trait.ToString.html#tymethod.to_string)：
    ///
    /// ```
    /// #![feature(casefold)]
    /// assert_eq!('ß'.to_casefold_unnormalized().to_string(), "ss");
    /// assert_eq!('ẞ'.to_casefold_unnormalized().to_string(), "ss");
    /// ```
    ///
    /// 不做[规范化][normalization]：
    ///
    /// ```rust
    /// #![feature(casefold)]
    /// // These two characters are visually and semantically identical;
    /// // Unicode considers them to be canonically equivalent.
    /// let alpha_tonos = 'ά';
    /// let alpha_oxia = 'ά';
    ///
    /// // However, they are different codepoints:
    /// assert_eq!(alpha_tonos, '\u{03AC}');
    /// assert_eq!(alpha_oxia, '\u{1F71}');
    ///
    /// // Their case-foldings are likewise unequal:
    /// assert!(alpha_tonos.to_casefold_unnormalized().eq(['\u{03AC}']));
    /// assert!(alpha_oxia.to_casefold_unnormalized().eq(['\u{1F71}']));
    /// ```
    ///
    /// # <a id="note-on-locale"></a>关于区域设置的说明
    ///
    /// 在土耳其语和阿塞拜疆语中，与拉丁字母 'i' 相当的字母有五种形式，而不是两种：
    ///
    /// * 'Dotless'（不带点的）：I / ı，有时写作 ï
    /// * 'Dotted'（带点的）：İ / i
    ///
    /// 注意，不带点的大写 'I' 和拉丁字母中的那个 'I' 是同一个码位（Unicode 给字符分配的编号）。因此：
    ///
    /// ```
    /// #![feature(casefold)]
    /// let casefold_i = 'I'.to_casefold_unnormalized().to_string();
    /// ```
    ///
    /// `'I'` 的正确大小写折叠结果取决于文本所用的语言：如果文本是
    /// `en-US`（美式英语），应该是 `"i"`；但如果是 `tr-TR`（土耳其语）或 `az-AZ`（阿塞拜疆语），应该
    /// 是 `"ı"`。`to_casefold_unnormalized()` 没有考虑这一点，所以：
    ///
    /// ```
    /// #![feature(casefold)]
    /// let casefold_i = 'I'.to_casefold_unnormalized().to_string();
    ///
    /// assert_eq!(casefold_i, "i");
    /// ```
    ///
    /// 这一点在各种语言里都成立。
    ///
    /// [normalization]: https://www.unicode.org/faq/normalization.html
    #[must_use = "this returns the case-folded character as a new iterator, \
                  without modifying the original"]
    #[unstable(feature = "casefold", issue = "157000")]
    #[inline]
    pub fn to_casefold_unnormalized(self) -> ToCasefold {
        ToCasefold(CaseMappingIter::new(conversions::to_casefold(self)))
    }

    /// 以 `u32` 的形式返回码位值（code point，即 Unicode 给字符分配的编号）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(char_to_u32)]
    ///
    /// let ascii = 'a';
    /// let heart = '❤';
    ///
    /// assert_eq!(ascii.to_u32(), 97_u32);
    /// assert_eq!(heart.to_u32(), 0x2764_u32);
    /// ```
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[unstable(feature = "char_to_u32", issue = "158938")]
    #[rustc_const_unstable(feature = "char_to_u32", issue = "158938")]
    #[inline(always)]
    pub const fn to_u32(self) -> u32 {
        self as u32
    }

    /// 检查这个值是否在 ASCII 范围内。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let ascii = 'a';
    /// let non_ascii = '❤';
    ///
    /// assert!(ascii.is_ascii());
    /// assert!(!non_ascii.is_ascii());
    /// ```
    #[must_use]
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_char_is_ascii", since = "1.32.0")]
    #[rustc_diagnostic_item = "char_is_ascii"]
    #[inline]
    pub const fn is_ascii(&self) -> bool {
        *self as u32 <= 0x7F
    }

    /// 如果这个值在 ASCII 范围内，就返回 `Some`，
    /// 否则返回 `None`。
    ///
    /// 当你要把这个值继续传给别的东西时，比起 [`Self::is_ascii`]，更推荐用这个方法：
    /// 只要对方能接收 [`ascii::Char`]，
    /// 它就不需要自己再检查一遍这个值是否为 ASCII。
    #[must_use]
    #[unstable(feature = "ascii_char", issue = "110998")]
    #[inline]
    pub const fn as_ascii(&self) -> Option<ascii::Char> {
        if self.is_ascii() {
            // SAFETY: Just checked that this is ASCII.
            Some(unsafe { ascii::Char::from_u8_unchecked(*self as u8) })
        } else {
            None
        }
    }

    /// 把这个 char 转换成 [ASCII 字符](`ascii::Char`)，但
    /// 不检查它是否有效。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个 char 必须在 ASCII 范围内，否则就是未定义行为（UB，Rust 不规定会发生什么）。
    #[must_use]
    #[unstable(feature = "ascii_char", issue = "110998")]
    #[inline]
    pub const unsafe fn as_ascii_unchecked(&self) -> ascii::Char {
        assert_unsafe_precondition!(
            check_library_ub,
            "as_ascii_unchecked requires that the char is valid ASCII",
            (it: &char = self) => it.is_ascii()
        );

        // SAFETY: the caller promised that this char is ASCII.
        unsafe { ascii::Char::from_u8_unchecked(*self as u8) }
    }

    /// 返回这个值的副本，并换成对应的 ASCII 大写形式。
    ///
    /// ASCII 字母 'a' 到 'z' 会换成 'A' 到 'Z'，
    /// 但非 ASCII 的字母保持不变。
    ///
    /// 要想就地改成大写（直接修改原来的值，而不是复制一份），请使用 [`make_ascii_uppercase()`]。
    ///
    /// 如果除了 ASCII 字符之外，还想把非 ASCII 字符也改成大写，请使用
    /// [`to_uppercase()`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let ascii = 'a';
    /// let non_ascii = '❤';
    ///
    /// assert_eq!('A', ascii.to_ascii_uppercase());
    /// assert_eq!('❤', non_ascii.to_ascii_uppercase());
    /// ```
    ///
    /// [`make_ascii_uppercase()`]: #method.make_ascii_uppercase
    /// [`to_uppercase()`]: #method.to_uppercase
    #[must_use = "to uppercase the value in-place, use `make_ascii_uppercase()`"]
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_ascii_methods_on_intrinsics", since = "1.52.0")]
    #[inline]
    pub const fn to_ascii_uppercase(&self) -> char {
        if self.is_ascii_lowercase() {
            (*self as u8).ascii_change_case_unchecked() as char
        } else {
            *self
        }
    }

    /// 返回这个值的副本，并换成对应的 ASCII 小写形式。
    ///
    /// ASCII 字母 'A' 到 'Z' 会换成 'a' 到 'z'，
    /// 但非 ASCII 的字母保持不变。
    ///
    /// 要想就地改成小写（直接修改原来的值，而不是复制一份），请使用 [`make_ascii_lowercase()`]。
    ///
    /// 如果除了 ASCII 字符之外，还想把非 ASCII 字符也改成小写，请使用
    /// [`to_lowercase()`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let ascii = 'A';
    /// let non_ascii = '❤';
    ///
    /// assert_eq!('a', ascii.to_ascii_lowercase());
    /// assert_eq!('❤', non_ascii.to_ascii_lowercase());
    /// ```
    ///
    /// [`make_ascii_lowercase()`]: #method.make_ascii_lowercase
    /// [`to_lowercase()`]: #method.to_lowercase
    #[must_use = "to lowercase the value in-place, use `make_ascii_lowercase()`"]
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_ascii_methods_on_intrinsics", since = "1.52.0")]
    #[inline]
    pub const fn to_ascii_lowercase(&self) -> char {
        if self.is_ascii_uppercase() {
            (*self as u8).ascii_change_case_unchecked() as char
        } else {
            *self
        }
    }

    /// 检查两个值在忽略 ASCII 大小写的情况下是否相等。
    ///
    /// 等同于 <code>[to_ascii_lowercase]\(a) == [to_ascii_lowercase]\(b)</code>。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let upper_a = 'A';
    /// let lower_a = 'a';
    /// let lower_z = 'z';
    ///
    /// assert!(upper_a.eq_ignore_ascii_case(&lower_a));
    /// assert!(upper_a.eq_ignore_ascii_case(&upper_a));
    /// assert!(!upper_a.eq_ignore_ascii_case(&lower_z));
    /// ```
    ///
    /// [to_ascii_lowercase]: #method.to_ascii_lowercase
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_ascii_methods_on_intrinsics", since = "1.52.0")]
    #[expect(clippy::manual_ignore_case_cmp, reason = "implements eq_ignore_ascii_case")]
    #[inline]
    pub const fn eq_ignore_ascii_case(&self, other: &char) -> bool {
        self.to_ascii_lowercase() == other.to_ascii_lowercase()
    }

    /// 就地（直接修改原来的值）把这个值换成对应的 ASCII 大写形式。
    ///
    /// ASCII 字母 'a' 到 'z' 会换成 'A' 到 'Z'，
    /// 但非 ASCII 的字母保持不变。
    ///
    /// 如果想在不修改现有值的情况下得到一个转成大写后的新值，请用
    /// [`to_ascii_uppercase()`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut ascii = 'a';
    ///
    /// ascii.make_ascii_uppercase();
    ///
    /// assert_eq!('A', ascii);
    /// ```
    ///
    /// [`to_ascii_uppercase()`]: #method.to_ascii_uppercase
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_make_ascii", since = "1.84.0")]
    #[inline]
    pub const fn make_ascii_uppercase(&mut self) {
        *self = self.to_ascii_uppercase();
    }

    /// 就地（直接修改原来的值）把这个值换成对应的 ASCII 小写形式。
    ///
    /// ASCII 字母 'A' 到 'Z' 会换成 'a' 到 'z'，
    /// 但非 ASCII 的字母保持不变。
    ///
    /// 如果想在不修改现有值的情况下得到一个转成小写后的新值，请用
    /// [`to_ascii_lowercase()`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut ascii = 'A';
    ///
    /// ascii.make_ascii_lowercase();
    ///
    /// assert_eq!('a', ascii);
    /// ```
    ///
    /// [`to_ascii_lowercase()`]: #method.to_ascii_lowercase
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_make_ascii", since = "1.84.0")]
    #[inline]
    pub const fn make_ascii_lowercase(&mut self) {
        *self = self.to_ascii_lowercase();
    }

    /// 检查这个值是不是 ASCII 字母：
    ///
    /// - U+0041 'A' ..= U+005A 'Z'，或
    /// - U+0061 'a' ..= U+007A 'z'。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let uppercase_a = 'A';
    /// let uppercase_g = 'G';
    /// let a = 'a';
    /// let g = 'g';
    /// let zero = '0';
    /// let percent = '%';
    /// let space = ' ';
    /// let lf = '\n';
    /// let esc = '\x1b';
    ///
    /// assert!(uppercase_a.is_ascii_alphabetic());
    /// assert!(uppercase_g.is_ascii_alphabetic());
    /// assert!(a.is_ascii_alphabetic());
    /// assert!(g.is_ascii_alphabetic());
    /// assert!(!zero.is_ascii_alphabetic());
    /// assert!(!percent.is_ascii_alphabetic());
    /// assert!(!space.is_ascii_alphabetic());
    /// assert!(!lf.is_ascii_alphabetic());
    /// assert!(!esc.is_ascii_alphabetic());
    /// ```
    #[must_use]
    #[stable(feature = "ascii_ctype_on_intrinsics", since = "1.24.0")]
    #[rustc_const_stable(feature = "const_ascii_ctype_on_intrinsics", since = "1.47.0")]
    #[inline]
    pub const fn is_ascii_alphabetic(&self) -> bool {
        matches!(*self, 'a'..='z' | 'A'..='Z')
    }

    /// 检查这个值是不是 ASCII 大写字母：
    /// U+0041 'A' ..= U+005A 'Z'。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let uppercase_a = 'A';
    /// let uppercase_g = 'G';
    /// let a = 'a';
    /// let g = 'g';
    /// let zero = '0';
    /// let percent = '%';
    /// let space = ' ';
    /// let lf = '\n';
    /// let esc = '\x1b';
    ///
    /// assert!(uppercase_a.is_ascii_uppercase());
    /// assert!(uppercase_g.is_ascii_uppercase());
    /// assert!(!a.is_ascii_uppercase());
    /// assert!(!g.is_ascii_uppercase());
    /// assert!(!zero.is_ascii_uppercase());
    /// assert!(!percent.is_ascii_uppercase());
    /// assert!(!space.is_ascii_uppercase());
    /// assert!(!lf.is_ascii_uppercase());
    /// assert!(!esc.is_ascii_uppercase());
    /// ```
    #[must_use]
    #[stable(feature = "ascii_ctype_on_intrinsics", since = "1.24.0")]
    #[rustc_const_stable(feature = "const_ascii_ctype_on_intrinsics", since = "1.47.0")]
    #[inline]
    pub const fn is_ascii_uppercase(&self) -> bool {
        matches!(*self, 'A'..='Z')
    }

    /// 检查这个值是不是 ASCII 小写字母：
    /// U+0061 'a' ..= U+007A 'z'。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let uppercase_a = 'A';
    /// let uppercase_g = 'G';
    /// let a = 'a';
    /// let g = 'g';
    /// let zero = '0';
    /// let percent = '%';
    /// let space = ' ';
    /// let lf = '\n';
    /// let esc = '\x1b';
    ///
    /// assert!(!uppercase_a.is_ascii_lowercase());
    /// assert!(!uppercase_g.is_ascii_lowercase());
    /// assert!(a.is_ascii_lowercase());
    /// assert!(g.is_ascii_lowercase());
    /// assert!(!zero.is_ascii_lowercase());
    /// assert!(!percent.is_ascii_lowercase());
    /// assert!(!space.is_ascii_lowercase());
    /// assert!(!lf.is_ascii_lowercase());
    /// assert!(!esc.is_ascii_lowercase());
    /// ```
    #[must_use]
    #[stable(feature = "ascii_ctype_on_intrinsics", since = "1.24.0")]
    #[rustc_const_stable(feature = "const_ascii_ctype_on_intrinsics", since = "1.47.0")]
    #[inline]
    pub const fn is_ascii_lowercase(&self) -> bool {
        matches!(*self, 'a'..='z')
    }

    /// 检查这个值是不是 ASCII 字母或数字：
    ///
    /// - U+0041 'A' ..= U+005A 'Z'，或
    /// - U+0061 'a' ..= U+007A 'z'，或
    /// - U+0030 '0' ..= U+0039 '9'。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let uppercase_a = 'A';
    /// let uppercase_g = 'G';
    /// let a = 'a';
    /// let g = 'g';
    /// let zero = '0';
    /// let percent = '%';
    /// let space = ' ';
    /// let lf = '\n';
    /// let esc = '\x1b';
    ///
    /// assert!(uppercase_a.is_ascii_alphanumeric());
    /// assert!(uppercase_g.is_ascii_alphanumeric());
    /// assert!(a.is_ascii_alphanumeric());
    /// assert!(g.is_ascii_alphanumeric());
    /// assert!(zero.is_ascii_alphanumeric());
    /// assert!(!percent.is_ascii_alphanumeric());
    /// assert!(!space.is_ascii_alphanumeric());
    /// assert!(!lf.is_ascii_alphanumeric());
    /// assert!(!esc.is_ascii_alphanumeric());
    /// ```
    #[must_use]
    #[stable(feature = "ascii_ctype_on_intrinsics", since = "1.24.0")]
    #[rustc_const_stable(feature = "const_ascii_ctype_on_intrinsics", since = "1.47.0")]
    #[inline]
    pub const fn is_ascii_alphanumeric(&self) -> bool {
        matches!(*self, '0'..='9') | matches!(*self, 'A'..='Z') | matches!(*self, 'a'..='z')
    }

    /// 检查这个值是不是 ASCII 十进制数字：
    /// U+0030 '0' ..= U+0039 '9'。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let uppercase_a = 'A';
    /// let uppercase_g = 'G';
    /// let a = 'a';
    /// let g = 'g';
    /// let zero = '0';
    /// let percent = '%';
    /// let space = ' ';
    /// let lf = '\n';
    /// let esc = '\x1b';
    ///
    /// assert!(!uppercase_a.is_ascii_digit());
    /// assert!(!uppercase_g.is_ascii_digit());
    /// assert!(!a.is_ascii_digit());
    /// assert!(!g.is_ascii_digit());
    /// assert!(zero.is_ascii_digit());
    /// assert!(!percent.is_ascii_digit());
    /// assert!(!space.is_ascii_digit());
    /// assert!(!lf.is_ascii_digit());
    /// assert!(!esc.is_ascii_digit());
    /// ```
    #[must_use]
    #[stable(feature = "ascii_ctype_on_intrinsics", since = "1.24.0")]
    #[rustc_const_stable(feature = "const_ascii_ctype_on_intrinsics", since = "1.47.0")]
    #[inline]
    pub const fn is_ascii_digit(&self) -> bool {
        matches!(*self, '0'..='9')
    }

    /// 检查这个值是不是 ASCII 八进制数字：
    /// U+0030 '0' ..= U+0037 '7'。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(is_ascii_octdigit)]
    ///
    /// let uppercase_a = 'A';
    /// let a = 'a';
    /// let zero = '0';
    /// let seven = '7';
    /// let nine = '9';
    /// let percent = '%';
    /// let lf = '\n';
    ///
    /// assert!(!uppercase_a.is_ascii_octdigit());
    /// assert!(!a.is_ascii_octdigit());
    /// assert!(zero.is_ascii_octdigit());
    /// assert!(seven.is_ascii_octdigit());
    /// assert!(!nine.is_ascii_octdigit());
    /// assert!(!percent.is_ascii_octdigit());
    /// assert!(!lf.is_ascii_octdigit());
    /// ```
    #[must_use]
    #[unstable(feature = "is_ascii_octdigit", issue = "101288")]
    #[inline]
    pub const fn is_ascii_octdigit(&self) -> bool {
        matches!(*self, '0'..='7')
    }

    /// 检查这个值是不是 ASCII 十六进制数字：
    ///
    /// - U+0030 '0' ..= U+0039 '9'，或
    /// - U+0041 'A' ..= U+0046 'F'，或
    /// - U+0061 'a' ..= U+0066 'f'。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let uppercase_a = 'A';
    /// let uppercase_g = 'G';
    /// let a = 'a';
    /// let g = 'g';
    /// let zero = '0';
    /// let percent = '%';
    /// let space = ' ';
    /// let lf = '\n';
    /// let esc = '\x1b';
    ///
    /// assert!(uppercase_a.is_ascii_hexdigit());
    /// assert!(!uppercase_g.is_ascii_hexdigit());
    /// assert!(a.is_ascii_hexdigit());
    /// assert!(!g.is_ascii_hexdigit());
    /// assert!(zero.is_ascii_hexdigit());
    /// assert!(!percent.is_ascii_hexdigit());
    /// assert!(!space.is_ascii_hexdigit());
    /// assert!(!lf.is_ascii_hexdigit());
    /// assert!(!esc.is_ascii_hexdigit());
    /// ```
    #[must_use]
    #[stable(feature = "ascii_ctype_on_intrinsics", since = "1.24.0")]
    #[rustc_const_stable(feature = "const_ascii_ctype_on_intrinsics", since = "1.47.0")]
    #[inline]
    pub const fn is_ascii_hexdigit(&self) -> bool {
        matches!(*self, '0'..='9') | matches!(*self, 'A'..='F') | matches!(*self, 'a'..='f')
    }

    /// 检查这个值是不是 ASCII 标点符号或符号字符
    /// （也就是说，不是字母数字、空白字符或控制字符）：
    ///
    /// - U+0021 ..= U+002F `! " # $ % & ' ( ) * + , - . /`，或者
    /// - U+003A ..= U+0040 `: ; < = > ? @`，或者
    /// - U+005B ..= U+0060 ``[ \ ] ^ _ ` ``，或者
    /// - U+007B ..= U+007E `{ | } ~`
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let uppercase_a = 'A';
    /// let uppercase_g = 'G';
    /// let a = 'a';
    /// let g = 'g';
    /// let zero = '0';
    /// let percent = '%';
    /// let space = ' ';
    /// let lf = '\n';
    /// let esc = '\x1b';
    ///
    /// assert!(!uppercase_a.is_ascii_punctuation());
    /// assert!(!uppercase_g.is_ascii_punctuation());
    /// assert!(!a.is_ascii_punctuation());
    /// assert!(!g.is_ascii_punctuation());
    /// assert!(!zero.is_ascii_punctuation());
    /// assert!(percent.is_ascii_punctuation());
    /// assert!(!space.is_ascii_punctuation());
    /// assert!(!lf.is_ascii_punctuation());
    /// assert!(!esc.is_ascii_punctuation());
    /// ```
    #[must_use]
    #[stable(feature = "ascii_ctype_on_intrinsics", since = "1.24.0")]
    #[rustc_const_stable(feature = "const_ascii_ctype_on_intrinsics", since = "1.47.0")]
    #[inline]
    pub const fn is_ascii_punctuation(&self) -> bool {
        matches!(*self, '!'..='/')
            | matches!(*self, ':'..='@')
            | matches!(*self, '['..='`')
            | matches!(*self, '{'..='~')
    }

    /// 检查这个值是不是 ASCII 图形字符
    /// （也就是说，不是空白字符或控制字符）：
    /// U+0021 '!' ..= U+007E '~'。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let uppercase_a = 'A';
    /// let uppercase_g = 'G';
    /// let a = 'a';
    /// let g = 'g';
    /// let zero = '0';
    /// let percent = '%';
    /// let space = ' ';
    /// let lf = '\n';
    /// let esc = '\x1b';
    ///
    /// assert!(uppercase_a.is_ascii_graphic());
    /// assert!(uppercase_g.is_ascii_graphic());
    /// assert!(a.is_ascii_graphic());
    /// assert!(g.is_ascii_graphic());
    /// assert!(zero.is_ascii_graphic());
    /// assert!(percent.is_ascii_graphic());
    /// assert!(!space.is_ascii_graphic());
    /// assert!(!lf.is_ascii_graphic());
    /// assert!(!esc.is_ascii_graphic());
    /// ```
    #[must_use]
    #[stable(feature = "ascii_ctype_on_intrinsics", since = "1.24.0")]
    #[rustc_const_stable(feature = "const_ascii_ctype_on_intrinsics", since = "1.47.0")]
    #[inline]
    pub const fn is_ascii_graphic(&self) -> bool {
        matches!(*self, '!'..='~')
    }

    /// 检查这个值是不是 ASCII 空白字符：
    /// U+0020 SPACE（空格）、U+0009 HORIZONTAL TAB（水平制表符）、U+000A LINE FEED（换行符），
    /// U+000C FORM FEED（换页符），或者 U+000D CARRIAGE RETURN（回车符）。
    ///
    /// **警告：** 由于上面的列表不包含 U+000B VERTICAL TAB（垂直制表符），
    /// `c.is_ascii_whitespace()` **并不**等同于 `c.is_ascii() && c.is_whitespace()`。
    ///
    /// Rust 采用的是 WhatWG Infra 标准对 [ASCII 空白字符
    /// 的定义][infra-aw]。此外还有好几种别的定义也在
    /// 被广泛使用。例如，[POSIX 区域设置][pct] 不仅包含
    /// 上面列出的所有字符，还把 U+000B VERTICAL TAB（垂直制表符）算进去，
    /// 但——偏偏出自同一份规范——[Bourne shell 中“字段拆分”（field splitting，把一行文字按空白切成几段）的
    /// 默认规则][bfs]却*只*把
    /// SPACE、HORIZONTAL TAB 和 LINE FEED 当作空白字符。
    ///
    /// 如果你要写的程序需要处理某种已有的
    /// 文件格式，请先弄清楚这种格式对空白字符的定义是什么，
    /// 然后再使用这个函数。
    ///
    /// [infra-aw]: https://infra.spec.whatwg.org/#ascii-whitespace
    /// [pct]: https://pubs.opengroup.org/onlinepubs/9799919799/basedefs/V1_chap07.html#tag_07_03_01
    /// [bfs]: https://pubs.opengroup.org/onlinepubs/9799919799/utilities/V3_chap02.html#tag_19_06_05
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let uppercase_a = 'A';
    /// let uppercase_g = 'G';
    /// let a = 'a';
    /// let g = 'g';
    /// let zero = '0';
    /// let percent = '%';
    /// let space = ' ';
    /// let lf = '\n';
    /// let esc = '\x1b';
    ///
    /// assert!(!uppercase_a.is_ascii_whitespace());
    /// assert!(!uppercase_g.is_ascii_whitespace());
    /// assert!(!a.is_ascii_whitespace());
    /// assert!(!g.is_ascii_whitespace());
    /// assert!(!zero.is_ascii_whitespace());
    /// assert!(!percent.is_ascii_whitespace());
    /// assert!(space.is_ascii_whitespace());
    /// assert!(lf.is_ascii_whitespace());
    /// assert!(!esc.is_ascii_whitespace());
    /// ```
    #[must_use]
    #[stable(feature = "ascii_ctype_on_intrinsics", since = "1.24.0")]
    #[rustc_const_stable(feature = "const_ascii_ctype_on_intrinsics", since = "1.47.0")]
    #[inline]
    pub const fn is_ascii_whitespace(&self) -> bool {
        matches!(*self, '\t' | '\n' | '\x0C' | '\r' | ' ')
    }

    /// 检查这个值是不是 ASCII 控制字符：
    /// U+0000 NUL（空字符）..= U+001F UNIT SEPARATOR（单元分隔符），或者 U+007F DELETE（删除）。
    /// 注意，大多数 ASCII 空白字符都是控制
    /// 字符，但 SPACE（空格）不是。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let uppercase_a = 'A';
    /// let uppercase_g = 'G';
    /// let a = 'a';
    /// let g = 'g';
    /// let zero = '0';
    /// let percent = '%';
    /// let space = ' ';
    /// let lf = '\n';
    /// let esc = '\x1b';
    ///
    /// assert!(!uppercase_a.is_ascii_control());
    /// assert!(!uppercase_g.is_ascii_control());
    /// assert!(!a.is_ascii_control());
    /// assert!(!g.is_ascii_control());
    /// assert!(!zero.is_ascii_control());
    /// assert!(!percent.is_ascii_control());
    /// assert!(!space.is_ascii_control());
    /// assert!(lf.is_ascii_control());
    /// assert!(esc.is_ascii_control());
    /// ```
    #[must_use]
    #[stable(feature = "ascii_ctype_on_intrinsics", since = "1.24.0")]
    #[rustc_const_stable(feature = "const_ascii_ctype_on_intrinsics", since = "1.47.0")]
    #[inline]
    pub const fn is_ascii_control(&self) -> bool {
        matches!(*self, '\0'..='\x1F' | '\x7F')
    }
}

pub(crate) struct EscapeDebugExtArgs {
    /// 是否转义单引号？
    pub(crate) escape_single_quote: bool,

    /// 是否转义双引号？
    pub(crate) escape_double_quote: bool,
}

impl EscapeDebugExtArgs {
    pub(crate) const ESCAPE_ALL: Self =
        Self { escape_single_quote: true, escape_double_quote: true };
}

#[inline]
#[must_use]
const fn len_utf8(code: u32) -> usize {
    match code {
        ..MAX_ONE_B => 1,
        ..MAX_TWO_B => 2,
        ..MAX_THREE_B => 3,
        _ => 4,
    }
}

#[inline]
#[must_use]
const fn len_utf16(code: u32) -> usize {
    if (code & 0xFFFF) == code { 1 } else { 2 }
}

/// 把一个原始的 `u32` 值编码成 UTF-8，写进提供的字节缓冲区，
/// 然后返回缓冲区里装着编码后字符的那一段子切片（从原数据里切出来的连续小段）。
///
/// 与 `char::encode_utf8` 不同，这个方法还能处理代理区（surrogate range，UTF-16 中需要成对使用的特殊码元所在的那段编号范围）内的码位。
/// （创建代理区内的 `char` 属于未定义行为，也就是 UB。）
/// 得到的结果是合法的[广义 UTF-8][generalized UTF-8]，但不是合法的 UTF-8。
///
/// [generalized UTF-8]: https://simonsapin.github.io/wtf-8/#generalized-utf8
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果缓冲区不够大，就会发生 panic（程序报错并中止）。
/// 长度为 4 的缓冲区足以编码任何 `char`。
#[unstable(feature = "char_internals", reason = "exposed only for libstd", issue = "none")]
#[doc(hidden)]
#[inline]
pub const fn encode_utf8_raw(code: u32, dst: &mut [u8]) -> &mut [u8] {
    let len = len_utf8(code);
    if dst.len() < len {
        const_panic!(
            "encode_utf8: buffer does not have enough bytes to encode code point",
            "encode_utf8: need {len} bytes to encode U+{code:04X} but buffer has just {dst_len}",
            code: u32 = code,
            len: usize = len,
            dst_len: usize = dst.len(),
        );
    }

    // SAFETY: `dst` is checked to be at least the length needed to encode the codepoint.
    unsafe { encode_utf8_raw_unchecked(code, dst.as_mut_ptr()) };

    // SAFETY: `<&mut [u8]>::as_mut_ptr` is guaranteed to return a valid pointer and `len` has been tested to be within bounds.
    unsafe { slice::from_raw_parts_mut(dst.as_mut_ptr(), len) }
}

/// 把一个原始的 `u32` 值编码成 UTF-8，写进 `dst` 所指向的字节缓冲区。
///
/// 与 `char::encode_utf8` 不同，这个方法还能处理代理区（surrogate range，UTF-16 中需要成对使用的特殊码元所在的那段编号范围）内的码位。
/// （创建代理区内的 `char` 属于未定义行为，也就是 UB。）
/// 得到的结果是合法的[广义 UTF-8][generalized UTF-8]，但不是合法的 UTF-8。
///
/// [generalized UTF-8]: https://simonsapin.github.io/wtf-8/#generalized-utf8
///
/// # <a id="safety"></a>安全要求
///
/// 如果 `dst` 所指向的缓冲区不够大，装不下
/// 编码后的码位，行为就是未定义的。长度为 4 的缓冲区
/// 足以编码任何 `char`。
///
/// 想要这个函数的安全版本，请看 [`encode_utf8_raw`] 函数。
#[unstable(feature = "char_internals", reason = "exposed only for libstd", issue = "none")]
#[doc(hidden)]
#[inline]
pub const unsafe fn encode_utf8_raw_unchecked(code: u32, dst: *mut u8) {
    let len = len_utf8(code);
    // SAFETY: The caller must guarantee that the buffer pointed to by `dst`
    // is at least `len` bytes long.
    unsafe {
        if len == 1 {
            *dst = code as u8;
            return;
        }

        let last1 = (code >> 0 & 0x3F) as u8 | TAG_CONT;
        let last2 = (code >> 6 & 0x3F) as u8 | TAG_CONT;
        let last3 = (code >> 12 & 0x3F) as u8 | TAG_CONT;
        let last4 = (code >> 18 & 0x3F) as u8 | TAG_FOUR_B;

        if len == 2 {
            *dst = last2 | TAG_TWO_B;
            *dst.add(1) = last1;
            return;
        }

        if len == 3 {
            *dst = last3 | TAG_THREE_B;
            *dst.add(1) = last2;
            *dst.add(2) = last1;
            return;
        }

        *dst = last4;
        *dst.add(1) = last3;
        *dst.add(2) = last2;
        *dst.add(3) = last1;
    }
}

/// 把一个原始的 `u32` 值编码成本机字节序（这台机器保存多字节数据时用的排列顺序）的 UTF-16，写进提供的 `u16` 缓冲区，
/// 然后返回缓冲区里装着编码后字符的那一段子切片（从原数据里切出来的连续小段）。
///
/// 与 `char::encode_utf16` 不同，这个方法还能处理代理区（surrogate range，UTF-16 中需要成对使用的特殊码元所在的那段编号范围）内的码位。
/// （创建代理区内的 `char` 属于未定义行为，也就是 UB。）
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果缓冲区不够大，就会发生 panic（程序报错并中止）。
/// 长度为 2 的缓冲区足以编码任何 `char`。
#[unstable(feature = "char_internals", reason = "exposed only for libstd", issue = "none")]
#[doc(hidden)]
#[inline]
pub const fn encode_utf16_raw(mut code: u32, dst: &mut [u16]) -> &mut [u16] {
    let len = len_utf16(code);
    match (len, &mut *dst) {
        (1, [a, ..]) => {
            *a = code as u16;
        }
        (2, [a, b, ..]) => {
            code -= 0x1_0000;
            *a = (code >> 10) as u16 | 0xD800;
            *b = (code & 0x3FF) as u16 | 0xDC00;
        }
        _ => {
            const_panic!(
                "encode_utf16: buffer does not have enough bytes to encode code point",
                "encode_utf16: need {len} bytes to encode U+{code:04X} but buffer has just {dst_len}",
                code: u32 = code,
                len: usize = len,
                dst_len: usize = dst.len(),
            )
        }
    };
    // SAFETY: `<&mut [u16]>::as_mut_ptr` is guaranteed to return a valid pointer and `len` has been tested to be within bounds.
    unsafe { slice::from_raw_parts_mut(dst.as_mut_ptr(), len) }
}
