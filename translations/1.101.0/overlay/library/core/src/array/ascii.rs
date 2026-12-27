use crate::ascii;

impl<const N: usize> [u8; N] {
    /// 把这个字节数组转换成 ASCII 字符（编号从 0 到 127 的基本英文字符）数组，
    /// 如果其中任何一个字符不是 ASCII 字符，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ascii_char)]
    ///
    /// const HEX_DIGITS: [std::ascii::Char; 16] =
    ///     *b"0123456789abcdef".as_ascii().unwrap();
    ///
    /// assert_eq!(HEX_DIGITS[1].as_str(), "1");
    /// assert_eq!(HEX_DIGITS[10].as_str(), "a");
    /// ```
    #[unstable(feature = "ascii_char", issue = "110998")]
    #[must_use]
    #[inline]
    pub const fn as_ascii(&self) -> Option<&[ascii::Char; N]> {
        if self.is_ascii() {
            // SAFETY: Just checked that it's ASCII
            Some(unsafe { self.as_ascii_unchecked() })
        } else {
            None
        }
    }

    /// 把这个字节数组转换成 ASCII 字符数组，
    /// 不检查这些字符是否合法。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 数组中的每一个字节都必须在 `0..=127` 之内，否则这就是未定义行为（UB，Rust 不规定会发生什么）。
    #[unstable(feature = "ascii_char", issue = "110998")]
    #[must_use]
    #[inline]
    pub const unsafe fn as_ascii_unchecked(&self) -> &[ascii::Char; N] {
        let byte_ptr: *const [u8; N] = self;
        let ascii_ptr = byte_ptr as *const [ascii::Char; N];
        // SAFETY: The caller promised all the bytes are ASCII
        unsafe { &*ascii_ptr }
    }
}
