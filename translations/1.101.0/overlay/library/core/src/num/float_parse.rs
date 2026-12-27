//! 面向用户的浮点数解析（把文本转成数）API。

use crate::error::Error;
use crate::fmt;
use crate::num::imp::dec2flt;
use crate::str::FromStr;

macro_rules! from_str_float_impl {
    ($t:ty) => {
        #[stable(feature = "rust1", since = "1.0.0")]
        impl FromStr for $t {
            type Err = ParseFloatError;

            /// 把一个十进制字符串转换成浮点数。
            /// 可以带一个可选的十进制指数。
            ///
            /// 这个函数接受下面这样的字符串：
            ///
            /// * '3.14'
            /// * '-3.14'
            /// * '2.5E10'，或者等价地写成 '2.5e10'
            /// * '2.5E-10'
            /// * '5.'
            /// * '.5'，或者等价地写成 '0.5'
            /// * '7'
            /// * '007'
            /// * 'inf'、'-inf'、'+infinity'、'NaN'
            ///
            /// 注意，字母不区分大小写。
            ///
            /// 开头和结尾的空白字符（whitespace，如空格）会导致错误。
            ///
            /// # <a id="grammar"></a>语法
            ///
            /// 所有字符串，只要转成小写后符合下面的 [EBNF] 语法，
            /// 都会让函数返回 [`Ok`]：
            ///
            /// ```txt
            /// Float  ::= Sign? ( 'inf' | 'infinity' | 'nan' | Number )
            /// Number ::= ( Digit+ |
            ///              Digit+ '.' Digit* |
            ///              Digit* '.' Digit+ ) Exp?
            /// Exp    ::= 'e' Sign? Digit+
            /// Sign   ::= [+-]
            /// Digit  ::= [0-9]
            /// ```
            ///
            /// [EBNF]: https://www.w3.org/TR/REC-xml/#sec-notation
            ///
            /// # <a id="arguments"></a>参数
            ///
            /// * src - 一个字符串
            ///
            /// # <a id="return-value"></a>返回值
            ///
            /// 字符串表示的不是一个有效的数时，返回 `Err(ParseFloatError)`。
            /// 否则返回 `Ok(n)`，其中 `n` 是能够表示出来的浮点数里，
            /// 最接近下面这个数的那一个：这个数由
            /// `src` 表示（舍入时遵循的规则，和
            /// 基本运算的结果所用的舍入规则相同）。
            // We add the `#[inline(never)]` attribute, since its content will
            // be filled with that of `dec2flt`, which has #[inline(always)].
            // Since `dec2flt` is generic, a normal inline attribute on this function
            // with `dec2flt` having no attributes results in heavily repeated
            // generation of `dec2flt`, despite the fact only a maximum of 2
            // possible instances can ever exist. Adding #[inline(never)] avoids this.
            #[inline(never)]
            fn from_str(src: &str) -> Result<Self, ParseFloatError> {
                dec2flt::dec2flt(src)
            }
        }
    };
}

#[cfg(target_has_reliable_f16)]
from_str_float_impl!(f16);
from_str_float_impl!(f32);
from_str_float_impl!(f64);

// FIXME(f16): A fallback is used when the backend+target does not support f16 well, in order
// to avoid ICEs.

#[cfg(not(target_has_reliable_f16))]
#[expect(ineffective_unstable_trait_impl, reason = "stable trait on unstable type")]
#[unstable(feature = "f16", issue = "116909")]
impl FromStr for f16 {
    type Err = ParseFloatError;

    #[inline]
    fn from_str(_src: &str) -> Result<Self, ParseFloatError> {
        unimplemented!("requires target_has_reliable_f16")
    }
}

/// 解析浮点数时可能返回的一种错误。
///
/// 实现 [`FromStr`] 时，这个错误被用作错误类型，针对的是
/// [`f32`] 和 [`f64`]。
///
/// # <a id="example"></a>示例
///
/// ```
/// use std::str::FromStr;
///
/// if let Err(e) = f64::from_str("a.12") {
///     println!("Failed conversion to f64: {e}");
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct ParseFloatError {
    pub(super) kind: FloatErrorKind,
}

/// 解析浮点数时可能返回的一种错误种类。
///
/// 实现 [`FromStr`] 时，[`ParseFloatError`] 里存放的内部错误就是这种错误种类，针对的是
/// [`f32`] 和 [`f64`]。
///
/// # <a id="example"></a>示例
///
/// ```
/// #![feature(extended_float_error_kind)]
///
/// use std::str::FromStr;
///
/// if let Err(e) = f64::from_str("a.12") {
///     println!("Failed conversion to f64: {:?}", e.kind());
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Copy, Hash)]
#[unstable(feature = "extended_float_error_kind", issue = "164793")]
#[non_exhaustive]
pub enum FloatErrorKind {
    /// 无法从空字符串解析出浮点数。
    #[unstable(feature = "extended_float_error_kind", issue = "164793")]
    Empty,
    /// 无效的浮点数字面量（literal，直接写在代码里的数）。
    #[unstable(feature = "extended_float_error_kind", issue = "164793")]
    Invalid,
}

impl ParseFloatError {
    /// 给出浮点数解析失败的具体原因。
    #[must_use]
    #[inline]
    #[rustc_const_unstable(feature = "extended_float_error_kind", issue = "164793")]
    #[unstable(feature = "extended_float_error_kind", issue = "164793")]
    pub const fn kind(&self) -> FloatErrorKind {
        self.kind
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Error for ParseFloatError {}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for ParseFloatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            FloatErrorKind::Empty => "cannot parse float from empty string",
            FloatErrorKind::Invalid => "invalid float literal",
        }
        .fmt(f)
    }
}
