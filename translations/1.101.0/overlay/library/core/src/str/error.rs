//! 定义 utf8 错误类型。

use crate::error::Error;
use crate::fmt;

/// 试图把一段 [`u8`] 序列解释为
/// 字符串时可能发生的错误。
///
/// 因此，`from_utf8` 这一族的函数和方法，对 [`String`]
/// 和 [`&str`] 来说，都使用了这个错误。
///
/// [`String`]: ../../std/string/struct.String.html#method.from_utf8
/// [`&str`]: super::from_utf8
///
/// # <a id="examples"></a>示例
///
/// 这个错误类型的方法可以用来实现和
/// `String::from_utf8_lossy` 类似的功能，但不需要分配堆内存：
///
/// ```
/// fn from_utf8_lossy<F>(mut input: &[u8], mut push: F) where F: FnMut(&str) {
///     loop {
///         match std::str::from_utf8(input) {
///             Ok(valid) => {
///                 push(valid);
///                 break
///             }
///             Err(error) => {
///                 let (valid, after_valid) = input.split_at(error.valid_up_to());
///                 unsafe {
///                     push(std::str::from_utf8_unchecked(valid))
///                 }
///                 push("\u{FFFD}");
///
///                 if let Some(invalid_sequence_length) = error.error_len() {
///                     input = &after_valid[invalid_sequence_length..]
///                 } else {
///                     break
///                 }
///             }
///         }
///     }
/// }
/// ```
#[derive(Copy, Eq, PartialEq, Clone, Debug)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct Utf8Error {
    pub(super) valid_up_to: usize,
    pub(super) error_len: Option<u8>,
}

impl Utf8Error {
    /// 返回一个下标，在给定的字符串中，直到这个下标为止的部分
    /// 都已被验证是有效的 UTF-8。
    ///
    /// 它是满足 `from_utf8(&input[..index])`
    /// 会返回 `Ok(_)` 的最大下标。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// use std::str;
    ///
    /// // some invalid bytes, in a vector
    /// let sparkle_heart = vec![0, 159, 146, 150];
    ///
    /// // std::str::from_utf8 returns a Utf8Error
    /// let error = str::from_utf8(&sparkle_heart).unwrap_err();
    ///
    /// // the second byte is invalid here
    /// assert_eq!(1, error.valid_up_to());
    /// ```
    #[stable(feature = "utf8_error", since = "1.5.0")]
    #[rustc_const_stable(feature = "const_str_from_utf8_shared", since = "1.63.0")]
    #[must_use]
    #[inline]
    pub const fn valid_up_to(&self) -> usize {
        self.valid_up_to
    }

    /// 提供关于失败的更多信息：
    ///
    /// * `None`：意外地到达了输入的末尾。
    ///   `self.valid_up_to()` 距离输入的末尾还有 1 到 3 个字节。
    ///   如果正在增量地解码一个字节流（比如一个文件或一个网络套接字），
    ///   这可能是一个有效的 `char`，它的 UTF-8 字节序列跨越了多个块。
    ///
    /// * `Some(len)`：遇到了一个意料之外的字节。
    ///   提供的长度是那个无效字节序列的长度，
    ///   这个序列从 `valid_up_to()` 给出的下标开始。
    ///   解码应该在这个序列之后继续
    ///   （在有损解码的情况下，要先插入一个 [`U+FFFD REPLACEMENT CHARACTER`][U+FFFD]，
    ///   也就是把无效序列替换掉）。
    ///
    /// [U+FFFD]: ../../std/char/constant.REPLACEMENT_CHARACTER.html
    #[stable(feature = "utf8_error_error_len", since = "1.20.0")]
    #[rustc_const_stable(feature = "const_str_from_utf8_shared", since = "1.63.0")]
    #[must_use]
    #[inline]
    pub const fn error_len(&self) -> Option<usize> {
        // FIXME(const-hack): This should become `map` again, once it's `const`
        match self.error_len {
            Some(len) => Some(len as usize),
            None => None,
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for Utf8Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(error_len) = self.error_len {
            write!(
                f,
                "invalid utf-8 sequence of {} bytes from index {}",
                error_len, self.valid_up_to
            )
        } else {
            write!(f, "incomplete utf-8 byte sequence from index {}", self.valid_up_to)
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Error for Utf8Error {}

/// 用 [`from_str`] 解析一个 `bool` 失败时返回的一个错误
///
/// [`from_str`]: super::FromStr::from_str
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct ParseBoolError;

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for ParseBoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        "provided string was not `true` or `false`".fmt(f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Error for ParseBoolError {}
