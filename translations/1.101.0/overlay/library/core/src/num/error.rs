//! 转换成整数类型时用到的错误类型。

use crate::error::Error;
use crate::fmt;

/// 当带检查的（checked）整数类型转换失败时返回的错误类型。
#[stable(feature = "try_from", since = "1.34.0")]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct TryFromIntError(pub(crate) IntErrorKind);

impl TryFromIntError {
    /// 输出整数转换失败的具体原因。
    #[must_use]
    #[unstable(feature = "try_from_int_error_kind", issue = "153978")]
    pub const fn kind(&self) -> IntErrorKind {
        self.0
    }
}

#[stable(feature = "try_from", since = "1.34.0")]
impl fmt::Display for TryFromIntError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            IntErrorKind::Empty | IntErrorKind::InvalidDigit => unreachable!(),
            IntErrorKind::PosOverflow => "number too large to fit in target type",
            IntErrorKind::NegOverflow => "number too small to fit in target type",
            IntErrorKind::Zero => "number would be zero for non-zero type",
            IntErrorKind::NotAPowerOfTwo => "number is not a power of two",
        }
        .fmt(f)
    }
}

#[stable(feature = "try_from", since = "1.34.0")]
impl Error for TryFromIntError {}

#[stable(feature = "never_type", since = "1.100.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<!> for TryFromIntError {
    #[inline]
    fn from(never: !) -> TryFromIntError {
        never
    }
}

/// 解析整数时可能返回的一种错误。
///
/// 例如，基本整数类型上的 `from_str_radix()` 函数就会返回这种错误
/// （比如 [`i8::from_str_radix`]），
/// 这些函数的 [`FromStr`] 实现也把它用作错误类型。
///
/// [`FromStr`]: crate::str::FromStr
///
/// # <a id="potential-causes"></a>可能的原因
///
/// 除了别的原因之外，字符串的开头或结尾有空白字符（whitespace，比如空格、换行）时也会得到 `ParseIntError`，
/// 比如当这个字符串是从标准输入读进来的时候。
/// 先用 [`str::trim()`] 方法处理一下，就能保证解析之前不再残留任何空白字符。
///
/// # <a id="example"></a>示例
///
/// ```
/// if let Err(e) = i32::from_str_radix("a12", 10) {
///     println!("Failed conversion to i32: {e}");
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct ParseIntError {
    pub(super) kind: IntErrorKind,
}

/// 用来存放各种错误类型的枚举（enum，一种把几种可能的取值列在一起的类型），这些错误都会导致整数解析或转换失败。
///
/// # <a id="example"></a>示例
///
/// ```
/// # fn main() {
/// if let Err(e) = i32::from_str_radix("a12", 10) {
///     println!("Failed conversion to i32: {:?}", e.kind());
/// }
/// # }
/// ```
#[stable(feature = "int_error_matching", since = "1.55.0")]
#[derive(Debug, Clone, PartialEq, Eq, Copy, Hash)]
#[non_exhaustive]
pub enum IntErrorKind {
    /// 要解析的值是空的。
    ///
    /// 解析空字符串时，会构造出这个变体。
    #[stable(feature = "int_error_matching", since = "1.55.0")]
    Empty,

    /// 在所处的内容中包含一个无效的数字字符。
    ///
    /// 除了其他原因之外，当要解析的字符串里
    /// 含有非 ASCII 字符时，也会构造出这个变体。
    ///
    /// 当字符串里的 `+` 或 `-` 放错了位置时，也会构造出这个变体，
    /// 比如单独出现，或者夹在数字中间。
    #[stable(feature = "int_error_matching", since = "1.55.0")]
    InvalidDigit,

    /// 整数太大，目标整数类型存不下。
    #[stable(feature = "int_error_matching", since = "1.55.0")]
    PosOverflow,

    /// 整数太小，目标整数类型存不下。
    #[stable(feature = "int_error_matching", since = "1.55.0")]
    NegOverflow,

    /// 值为零。
    ///
    /// 当要解析的字符串或者要转换的整数
    /// 的值为零时，就会返回这个变体；而对非零类型来说，零是不允许的。
    #[stable(feature = "int_error_matching", since = "1.55.0")]
    Zero,

    /// 值不是 2 的幂（也就是 1、2、4、8……这样的数）。
    ///
    /// 转换一个不是 2 的幂的整数时，就会返回这个变体。
    /// 有些场合要求这个值必须是 2 的幂，比如构造 [`Alignment`] 时。
    ///
    /// [`Alignment`]: core::mem::Alignment "mem::Alignment"
    #[unstable(feature = "try_from_int_error_kind", issue = "153978")]
    NotAPowerOfTwo,
}

impl ParseIntError {
    /// 输出整数解析失败的具体原因。
    #[must_use]
    #[rustc_const_stable(feature = "const_int_from_str", since = "1.82.0")]
    #[stable(feature = "int_error_matching", since = "1.55.0")]
    pub const fn kind(&self) -> &IntErrorKind {
        &self.kind
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for ParseIntError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            IntErrorKind::Empty => "cannot parse integer from empty string",
            IntErrorKind::InvalidDigit => "invalid digit found in string",
            IntErrorKind::PosOverflow => "number too large to fit in target type",
            IntErrorKind::NegOverflow => "number too small to fit in target type",
            IntErrorKind::Zero => "number would be zero for non-zero type",
            IntErrorKind::NotAPowerOfTwo => "number is not a power of two",
        }
        .fmt(f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Error for ParseIntError {}
