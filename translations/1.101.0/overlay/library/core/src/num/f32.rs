//! `f32` 单精度浮点类型（用 32 个二进制位表示带小数的数）的常量。
//!
//! *[另请参阅 `f32` 基本类型][f32]。*
//!
//! 在数学上有重要意义的数，都放在 `consts` 子模块里。
//!
//! 对于直接定义在本模块里的常量
//! （它们和定义在 `consts` 子模块里的常量不是一回事），
//! 新代码应该改用关联常量（直接属于类型本身的常量），它们直接定义在
//! `f32` 类型上。

#![stable(feature = "rust1", since = "1.0.0")]
#![expect(clippy::approx_constant, reason = "this module defines f32 constants")]

use crate::convert::{FloatToFloat, FloatToInt};
use crate::num::FpCategory;
use crate::num::float_macros::float_impl;
use crate::panic::const_assert;
use crate::{cfg_select, intrinsics, mem};

/// `f32` 内部表示所用的基数（radix，也叫“底数”，即逢几进一）。
/// 请改用 [`f32::RADIX`]。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let r = std::f32::RADIX;
///
/// // intended way
/// let r = f32::RADIX;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.99.0", note = "replaced by the `RADIX` associated constant on `f32`")]
#[rustc_diagnostic_item = "f32_legacy_const_radix"]
pub const RADIX: u32 = f32::RADIX;

/// 二进制下的有效位数。
/// 请改用 [`f32::MANTISSA_DIGITS`]。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let d = std::f32::MANTISSA_DIGITS;
///
/// // intended way
/// let d = f32::MANTISSA_DIGITS;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(
    since = "1.99.0",
    note = "replaced by the `MANTISSA_DIGITS` associated constant on `f32`"
)]
#[rustc_diagnostic_item = "f32_legacy_const_mantissa_dig"]
pub const MANTISSA_DIGITS: u32 = f32::MANTISSA_DIGITS;

/// 十进制下的有效数字的大致个数。
/// 请改用 [`f32::DIGITS`]。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let d = std::f32::DIGITS;
///
/// // intended way
/// let d = f32::DIGITS;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.99.0", note = "replaced by the `DIGITS` associated constant on `f32`")]
#[rustc_diagnostic_item = "f32_legacy_const_digits"]
pub const DIGITS: u32 = f32::DIGITS;

/// `f32` 的[机器 epsilon（machine epsilon）][Machine epsilon]值。
/// 请改用 [`f32::EPSILON`]。
///
/// 它是 `1.0` 与下一个比它大、且能被表示出来的数之间的差。
///
/// [Machine epsilon]: https://en.wikipedia.org/wiki/Machine_epsilon
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let e = std::f32::EPSILON;
///
/// // intended way
/// let e = f32::EPSILON;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.99.0", note = "replaced by the `EPSILON` associated constant on `f32`")]
#[rustc_diagnostic_item = "f32_legacy_const_epsilon"]
pub const EPSILON: f32 = f32::EPSILON;

/// 最小的有限 `f32` 值。
/// 请改用 [`f32::MIN`]。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let min = std::f32::MIN;
///
/// // intended way
/// let min = f32::MIN;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.99.0", note = "replaced by the `MIN` associated constant on `f32`")]
#[rustc_diagnostic_item = "f32_legacy_const_min"]
pub const MIN: f32 = f32::MIN;

/// 最小的正 `f32` 正规数（normal，按常规方式表示、能用满全部精度的浮点数）。
/// 请改用 [`f32::MIN_POSITIVE`]。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let min = std::f32::MIN_POSITIVE;
///
/// // intended way
/// let min = f32::MIN_POSITIVE;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(
    since = "1.99.0",
    note = "replaced by the `MIN_POSITIVE` associated constant on `f32`"
)]
#[rustc_diagnostic_item = "f32_legacy_const_min_positive"]
pub const MIN_POSITIVE: f32 = f32::MIN_POSITIVE;

/// 最大的有限 `f32` 值。
/// 请改用 [`f32::MAX`]。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let max = std::f32::MAX;
///
/// // intended way
/// let max = f32::MAX;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.99.0", note = "replaced by the `MAX` associated constant on `f32`")]
#[rustc_diagnostic_item = "f32_legacy_const_max"]
pub const MAX: f32 = f32::MAX;

/// 比正规数可能取到的最小指数（以 2 为底的幂的指数）大 1。
/// 请改用 [`f32::MIN_EXP`]。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let min = std::f32::MIN_EXP;
///
/// // intended way
/// let min = f32::MIN_EXP;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.99.0", note = "replaced by the `MIN_EXP` associated constant on `f32`")]
#[rustc_diagnostic_item = "f32_legacy_const_min_exp"]
pub const MIN_EXP: i32 = f32::MIN_EXP;

/// 以 2 为底的幂可能取到的最大指数。
/// 请改用 [`f32::MAX_EXP`]。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let max = std::f32::MAX_EXP;
///
/// // intended way
/// let max = f32::MAX_EXP;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.99.0", note = "replaced by the `MAX_EXP` associated constant on `f32`")]
#[rustc_diagnostic_item = "f32_legacy_const_max_exp"]
pub const MAX_EXP: i32 = f32::MAX_EXP;

/// 正规数以 10 为底的幂可能取到的最小指数。
/// 请改用 [`f32::MIN_10_EXP`]。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let min = std::f32::MIN_10_EXP;
///
/// // intended way
/// let min = f32::MIN_10_EXP;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.99.0", note = "replaced by the `MIN_10_EXP` associated constant on `f32`")]
#[rustc_diagnostic_item = "f32_legacy_const_min_10_exp"]
pub const MIN_10_EXP: i32 = f32::MIN_10_EXP;

/// 以 10 为底的幂可能取到的最大指数。
/// 请改用 [`f32::MAX_10_EXP`]。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let max = std::f32::MAX_10_EXP;
///
/// // intended way
/// let max = f32::MAX_10_EXP;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.99.0", note = "replaced by the `MAX_10_EXP` associated constant on `f32`")]
#[rustc_diagnostic_item = "f32_legacy_const_max_10_exp"]
pub const MAX_10_EXP: i32 = f32::MAX_10_EXP;

/// 非数字（NaN，Not a Number，表示“不是有效数字”的特殊值）。
/// 请改用 [`f32::NAN`]。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let nan = std::f32::NAN;
///
/// // intended way
/// let nan = f32::NAN;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.99.0", note = "replaced by the `NAN` associated constant on `f32`")]
#[rustc_diagnostic_item = "f32_legacy_const_nan"]
pub const NAN: f32 = f32::NAN;

/// 无穷大（∞）。
/// 请改用 [`f32::INFINITY`]。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let inf = std::f32::INFINITY;
///
/// // intended way
/// let inf = f32::INFINITY;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.99.0", note = "replaced by the `INFINITY` associated constant on `f32`")]
#[rustc_diagnostic_item = "f32_legacy_const_infinity"]
pub const INFINITY: f32 = f32::INFINITY;

/// 负无穷大（−∞）。
/// 请改用 [`f32::NEG_INFINITY`]。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// // deprecated way
/// # #[allow(deprecated)]
/// let ninf = std::f32::NEG_INFINITY;
///
/// // intended way
/// let ninf = f32::NEG_INFINITY;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(
    since = "1.99.0",
    note = "replaced by the `NEG_INFINITY` associated constant on `f32`"
)]
#[rustc_diagnostic_item = "f32_legacy_const_neg_infinity"]
pub const NEG_INFINITY: f32 = f32::NEG_INFINITY;

/// 常用的数学常量。
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "f32_consts_mod"]
pub mod consts {
    // FIXME: replace with mathematical constants from cmath.

    /// 阿基米德常数（π）
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const PI: f32 = 3.14159265358979323846264338327950288_f32;

    /// 全圆常数（τ）
    ///
    /// 等于 2π。
    #[stable(feature = "tau_constant", since = "1.47.0")]
    pub const TAU: f32 = 6.28318530717958647692528676655900577_f32;

    /// 黄金分割比（φ）
    #[doc(alias = "phi")]
    #[stable(feature = "euler_gamma_golden_ratio", since = "1.94.0")]
    pub const GOLDEN_RATIO: f32 = 1.618033988749894848204586834365638118_f32;

    /// 欧拉-马歇罗尼常数（γ）
    #[stable(feature = "euler_gamma_golden_ratio", since = "1.94.0")]
    pub const EULER_GAMMA: f32 = 0.577215664901532860606512090082402431_f32;

    /// π/2
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const FRAC_PI_2: f32 = 1.57079632679489661923132169163975144_f32;

    /// π/3
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const FRAC_PI_3: f32 = 1.04719755119659774615421446109316763_f32;

    /// π/4
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const FRAC_PI_4: f32 = 0.785398163397448309615660845819875721_f32;

    /// π/6
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const FRAC_PI_6: f32 = 0.52359877559829887307710723054658381_f32;

    /// π/8
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const FRAC_PI_8: f32 = 0.39269908169872415480783042290993786_f32;

    /// 1/π
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const FRAC_1_PI: f32 = 0.318309886183790671537767526745028724_f32;

    /// 1/sqrt(π)
    #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const FRAC_1_SQRT_PI: f32 = 0.564189583547756286948079451560772586_f32;

    /// 1/sqrt(2π)
    #[doc(alias = "FRAC_1_SQRT_TAU")]
    #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const FRAC_1_SQRT_2PI: f32 = 0.398942280401432677939946059934381868_f32;

    /// 2/π
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const FRAC_2_PI: f32 = 0.636619772367581343075535053490057448_f32;

    /// 2/sqrt(π)
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const FRAC_2_SQRT_PI: f32 = 1.12837916709551257389615890312154517_f32;

    /// sqrt(2)
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const SQRT_2: f32 = 1.41421356237309504880168872420969808_f32;

    /// 1/sqrt(2)
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const FRAC_1_SQRT_2: f32 = 0.707106781186547524400844362104849039_f32;

    /// sqrt(3)
    #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const SQRT_3: f32 = 1.732050807568877293527446341505872367_f32;

    /// 1/sqrt(3)
    #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const FRAC_1_SQRT_3: f32 = 0.577350269189625764509148780501957456_f32;

    /// sqrt(5)
    #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const SQRT_5: f32 = 2.23606797749978969640917366873127623_f32;

    /// 1/sqrt(5)
    #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const FRAC_1_SQRT_5: f32 = 0.44721359549995793928183473374625524_f32;

    /// 欧拉数（e）
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const E: f32 = 2.71828182845904523536028747135266250_f32;

    /// log<sub>2</sub>(e)
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const LOG2_E: f32 = 1.44269504088896340735992468100189214_f32;

    /// log<sub>2</sub>(10)
    #[stable(feature = "extra_log_consts", since = "1.43.0")]
    pub const LOG2_10: f32 = 3.32192809488736234787031942948939018_f32;

    /// log<sub>10</sub>(e)
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const LOG10_E: f32 = 0.434294481903251827651128918916605082_f32;

    /// log<sub>10</sub>(2)
    #[stable(feature = "extra_log_consts", since = "1.43.0")]
    pub const LOG10_2: f32 = 0.301029995663981195213738894724493027_f32;

    /// ln(2)
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const LN_2: f32 = 0.693147180559945309417232121458176568_f32;

    /// ln(10)
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const LN_10: f32 = 2.30258509299404568401799145468436421_f32;
}

#[doc(test(attr(allow(unused_features))))]
impl f32 {
    float_impl! {
        Self = f32,
        Bits = u32,
        SignedBits = i32,
        BITS = 32,
        MANTISSA_DIGITS = 24,
        DIGITS = 6,
        EPSILON = 1.1920929e-07_f32,
        MIN = -3.4028235e+38_f32,
        MIN_POSITIVE = 1.1754944e-38_f32,
        MAX = 3.4028235e+38_f32,
        MIN_EXP = -125,
        MAX_EXP = 128,
        MIN_10_EXP = -37,
        MAX_10_EXP = 38,
        SIGN_MASK = 0x8000_0000,
        EXPONENT_MASK = 0x7f80_0000,
        MANTISSA_MASK = 0x007f_ffff,
        exponent_bias = 127,
        assoc_int_consts = #[stable(feature = "assoc_int_consts", since = "1.43.0")],
        float_bits_const = #[stable(feature = "float_bits_const", since = "1.102.0")],
    }

    /// 如果这个值是 NaN（非数字），就返回 `true`。
    ///
    /// ```
    /// let nan = f32::NAN;
    /// let f = 7.0_f32;
    ///
    /// assert!(nan.is_nan());
    /// assert!(!f.is_nan());
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_classify", since = "1.83.0")]
    #[inline]
    #[allow(clippy::eq_op)] // > if you intended to check if the operand is NaN, use `.is_nan()` instead :)
    pub const fn is_nan(self) -> bool {
        self != self
    }

    /// 如果这个值是正无穷大或负无穷大，就返回 `true`，
    /// 否则返回 `false`。
    ///
    /// ```
    /// let f = 7.0f32;
    /// let inf = f32::INFINITY;
    /// let neg_inf = f32::NEG_INFINITY;
    /// let nan = f32::NAN;
    ///
    /// assert!(!f.is_infinite());
    /// assert!(!nan.is_infinite());
    ///
    /// assert!(inf.is_infinite());
    /// assert!(neg_inf.is_infinite());
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_classify", since = "1.83.0")]
    #[inline]
    pub const fn is_infinite(self) -> bool {
        // Getting clever with transmutation can result in incorrect answers on some FPUs
        // FIXME: alter the Rust <-> Rust calling convention to prevent this problem.
        // See https://github.com/rust-lang/rust/issues/72327
        (self == f32::INFINITY) | (self == f32::NEG_INFINITY)
    }

    /// 如果这个数既不是无穷大，也不是 NaN，就返回 `true`。
    ///
    /// ```
    /// let f = 7.0f32;
    /// let inf = f32::INFINITY;
    /// let neg_inf = f32::NEG_INFINITY;
    /// let nan = f32::NAN;
    ///
    /// assert!(f.is_finite());
    ///
    /// assert!(!nan.is_finite());
    /// assert!(!inf.is_finite());
    /// assert!(!neg_inf.is_finite());
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_classify", since = "1.83.0")]
    #[inline]
    pub const fn is_finite(self) -> bool {
        // There's no need to handle NaN separately: if self is NaN,
        // the comparison is not true, exactly as desired.
        self.abs() < Self::INFINITY
    }

    /// 如果这个数是[次正规数（subnormal，绝对值比最小的正规数还小、精度会降低的数）][subnormal]，就返回 `true`。
    ///
    /// ```
    /// let min = f32::MIN_POSITIVE; // 1.17549435e-38f32
    /// let max = f32::MAX;
    /// let lower_than_min = 1.0e-40_f32;
    /// let zero = 0.0_f32;
    ///
    /// assert!(!min.is_subnormal());
    /// assert!(!max.is_subnormal());
    ///
    /// assert!(!zero.is_subnormal());
    /// assert!(!f32::NAN.is_subnormal());
    /// assert!(!f32::INFINITY.is_subnormal());
    /// // Values between `0` and `min` are Subnormal.
    /// assert!(lower_than_min.is_subnormal());
    /// ```
    /// [subnormal]: https://en.wikipedia.org/wiki/Denormal_number
    #[must_use]
    #[stable(feature = "is_subnormal", since = "1.53.0")]
    #[rustc_const_stable(feature = "const_float_classify", since = "1.83.0")]
    #[inline]
    pub const fn is_subnormal(self) -> bool {
        matches!(self.classify(), FpCategory::Subnormal)
    }

    /// 在下面的情况下返回 `true`：这个数既不是零、无穷大、
    /// [次正规数][subnormal]，也不是 NaN。
    ///
    /// ```
    /// let min = f32::MIN_POSITIVE; // 1.17549435e-38f32
    /// let max = f32::MAX;
    /// let lower_than_min = 1.0e-40_f32;
    /// let zero = 0.0_f32;
    ///
    /// assert!(min.is_normal());
    /// assert!(max.is_normal());
    ///
    /// assert!(!zero.is_normal());
    /// assert!(!f32::NAN.is_normal());
    /// assert!(!f32::INFINITY.is_normal());
    /// // Values between `0` and `min` are Subnormal.
    /// assert!(!lower_than_min.is_normal());
    /// ```
    /// [subnormal]: https://en.wikipedia.org/wiki/Denormal_number
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_classify", since = "1.83.0")]
    #[inline]
    pub const fn is_normal(self) -> bool {
        matches!(self.classify(), FpCategory::Normal)
    }

    /// 返回这个数的浮点类别。如果你只想检验其中某一种性质，
    /// 那么通常改用专门的判断函数（predicate）
    /// 会更快。
    ///
    /// ```
    /// use std::num::FpCategory;
    ///
    /// let num = 12.4_f32;
    /// let inf = f32::INFINITY;
    ///
    /// assert_eq!(num.classify(), FpCategory::Normal);
    /// assert_eq!(inf.classify(), FpCategory::Infinite);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_classify", since = "1.83.0")]
    #[must_use]
    pub const fn classify(self) -> FpCategory {
        // We used to have complicated logic here that avoids the simple bit-based tests to work
        // around buggy codegen for x87 targets (see
        // https://github.com/rust-lang/rust/issues/114479). However, some LLVM versions later, none
        // of our tests is able to find any difference between the complicated and the naive
        // version, so now we are back to the naive version.
        let b = self.to_bits();
        match (b & Self::MANTISSA_MASK, b & Self::EXPONENT_MASK) {
            (0, Self::EXPONENT_MASK) => FpCategory::Infinite,
            (_, Self::EXPONENT_MASK) => FpCategory::Nan,
            (0, 0) => FpCategory::Zero,
            (_, 0) => FpCategory::Subnormal,
            _ => FpCategory::Normal,
        }
    }

    /// 如果 `self` 的符号为正，就返回 `true`，其中包括 `+0.0`、符号位为正的 NaN
    /// 以及正无穷大。
    ///
    /// 请注意，IEEE 754 并没有规定 NaN 的符号位有什么含义；而且由于
    /// Rust 不保证 NaN 的位模式（bit pattern，即这个数在内存里的二进制样子）
    /// 在算术运算过程中保持不变，所以对 NaN 调用 `is_sign_positive`
    /// 可能得到意料之外或者不可移植（换到别的平台上结果可能不同）的结果。更多信息请看 [关于 NaN
    /// 位模式的规定](f32#nan-bit-patterns)。如果你需要完全可移植的行为，请改用 `self.signum() == 1.0`，
    /// 它对所有 NaN 都会得到 `false`。
    ///
    /// ```
    /// let f = 7.0_f32;
    /// let g = -7.0_f32;
    ///
    /// assert!(f.is_sign_positive());
    /// assert!(!g.is_sign_positive());
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_classify", since = "1.83.0")]
    #[inline]
    pub const fn is_sign_positive(self) -> bool {
        !self.is_sign_negative()
    }

    /// 如果 `self` 的符号为负，就返回 `true`，其中包括 `-0.0`、符号位为负的 NaN
    /// 以及负无穷大。
    ///
    /// 请注意，IEEE 754 并没有规定 NaN 的符号位有什么含义；而且由于
    /// Rust 不保证 NaN 的位模式（bit pattern，即这个数在内存里的二进制样子）
    /// 在算术运算过程中保持不变，所以对 NaN 调用 `is_sign_negative`
    /// 可能得到意料之外或者不可移植（换到别的平台上结果可能不同）的结果。更多信息请看 [关于 NaN
    /// 位模式的规定](f32#nan-bit-patterns)。如果你需要完全可移植的行为，请改用 `self.signum() == -1.0`，
    /// 它对所有 NaN 都会得到 `false`。
    ///
    /// ```
    /// let f = 7.0f32;
    /// let g = -7.0f32;
    ///
    /// assert!(!f.is_sign_negative());
    /// assert!(g.is_sign_negative());
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_classify", since = "1.83.0")]
    #[inline]
    pub const fn is_sign_negative(self) -> bool {
        // IEEE754 says: isSignMinus(x) is true if and only if x has negative sign. isSignMinus
        // applies to zeros and NaNs as well.
        self.to_bits() & 0x8000_0000 != 0
    }

    /// 返回大于 `self` 的最小的数。
    ///
    /// 设 `TINY` 是能表示出来的最小的正 `f32` 值。那么：
    ///  - 如果 `self.is_nan()`，返回 `self`；
    ///  - 如果 `self` 是 [`NEG_INFINITY`]，返回 [`MIN`]；
    ///  - 如果 `self` 是 `-TINY`，返回 -0.0；
    ///  - 如果 `self` 是 -0.0 或 +0.0，返回 `TINY`；
    ///  - 如果 `self` 是 [`MAX`] 或 [`INFINITY`]，返回 [`INFINITY`]；
    ///  - 其他情况下，返回大于 `self` 的那个唯一的最小值。
    ///
    /// 对所有不是 NaN 的 `x`，等式 `x.next_up() == -(-x).next_down()` 都成立。当 `x`
    /// 是有限值时，`x == x.next_up().next_down()` 也成立。
    ///
    /// ```rust
    /// // f32::EPSILON is the difference between 1.0 and the next number up.
    /// assert_eq!(1.0f32.next_up(), 1.0 + f32::EPSILON);
    /// // But not for most numbers.
    /// assert!(0.1f32.next_up() < 0.1 + f32::EPSILON);
    /// assert_eq!(16777216f32.next_up(), 16777218.0);
    /// ```
    ///
    /// 这个运算对应 IEEE-754 的 `nextUp`。
    ///
    /// [`NEG_INFINITY`]: Self::NEG_INFINITY
    /// [`INFINITY`]: Self::INFINITY
    /// [`MIN`]: Self::MIN
    /// [`MAX`]: Self::MAX
    #[inline]
    #[doc(alias = "nextUp")]
    #[stable(feature = "float_next_up_down", since = "1.86.0")]
    #[rustc_const_stable(feature = "float_next_up_down", since = "1.86.0")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn next_up(self) -> Self {
        // Some targets violate Rust's assumption of IEEE semantics, e.g. by flushing
        // denormals to zero. This is in general unsound and unsupported, but here
        // we do our best to still produce the correct result on such targets.
        let bits = self.to_bits();
        if self.is_nan() || bits == Self::INFINITY.to_bits() {
            return self;
        }

        let abs = bits & !Self::SIGN_MASK;
        let next_bits = if abs == 0 {
            Self::TINY_BITS
        } else if bits == abs {
            bits + 1
        } else {
            bits - 1
        };
        Self::from_bits(next_bits)
    }

    /// 返回小于 `self` 的最大的数。
    ///
    /// 设 `TINY` 是能表示出来的最小的正 `f32` 值。那么：
    ///  - 如果 `self.is_nan()`，返回 `self`；
    ///  - 如果 `self` 是 [`INFINITY`]，返回 [`MAX`]；
    ///  - 如果 `self` 是 `TINY`，返回 0.0；
    ///  - 如果 `self` 是 -0.0 或 +0.0，返回 `-TINY`；
    ///  - 如果 `self` 是 [`MIN`] 或 [`NEG_INFINITY`]，返回 [`NEG_INFINITY`]；
    ///  - 其他情况下，返回小于 `self` 的那个唯一的最大值。
    ///
    /// 对所有不是 NaN 的 `x`，等式 `x.next_down() == -(-x).next_up()` 都成立。当 `x`
    /// 是有限值时，`x == x.next_down().next_up()` 也成立。
    ///
    /// ```rust
    /// let x = 1.0f32;
    /// // Clamp value into range [0, 1).
    /// let clamped = x.clamp(0.0, 1.0f32.next_down());
    /// assert!(clamped < 1.0);
    /// assert_eq!(clamped.next_up(), 1.0);
    /// ```
    ///
    /// 这个运算对应 IEEE-754 的 `nextDown`。
    ///
    /// [`NEG_INFINITY`]: Self::NEG_INFINITY
    /// [`INFINITY`]: Self::INFINITY
    /// [`MIN`]: Self::MIN
    /// [`MAX`]: Self::MAX
    #[inline]
    #[doc(alias = "nextDown")]
    #[stable(feature = "float_next_up_down", since = "1.86.0")]
    #[rustc_const_stable(feature = "float_next_up_down", since = "1.86.0")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn next_down(self) -> Self {
        // Some targets violate Rust's assumption of IEEE semantics, e.g. by flushing
        // denormals to zero. This is in general unsound and unsupported, but here
        // we do our best to still produce the correct result on such targets.
        let bits = self.to_bits();
        if self.is_nan() || bits == Self::NEG_INFINITY.to_bits() {
            return self;
        }

        let abs = bits & !Self::SIGN_MASK;
        let next_bits = if abs == 0 {
            Self::NEG_TINY_BITS
        } else if bits == abs {
            bits - 1
        } else {
            bits + 1
        };
        Self::from_bits(next_bits)
    }

    /// 求一个数的倒数（reciprocal，也就是 `1/x`）。
    ///
    /// ```
    /// let x = 2.0_f32;
    /// let abs_difference = (x.recip() - (1.0 / x)).abs();
    ///
    /// assert!(abs_difference <= f32::EPSILON);
    /// ```
    #[must_use = "this returns the result of the operation, without modifying the original"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_methods", since = "1.85.0")]
    #[inline]
    pub const fn recip(self) -> f32 {
        1.0 / self
    }

    /// 把弧度转换成角度（degrees）。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 此函数的精度不确定，也就是说，它会因平台和
    /// Rust 版本而异，甚至在同一次运行中，两次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let angle = std::f32::consts::PI;
    ///
    /// let abs_difference = (angle.to_degrees() - 180.0).abs();
    /// # #[cfg(any(not(target_arch = "x86"), target_feature = "sse2"))]
    /// assert!(abs_difference <= f32::EPSILON);
    /// ```
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "f32_deg_rad_conversions", since = "1.7.0")]
    #[rustc_const_stable(feature = "const_float_methods", since = "1.85.0")]
    #[inline]
    pub const fn to_degrees(self) -> f32 {
        // Use a literal to avoid double rounding, consts::PI is already rounded,
        // and dividing would round again.
        const PIS_IN_180: f32 = 57.2957795130823208767981548141051703_f32;
        self * PIS_IN_180
    }

    /// 把角度转换成弧度（radians）。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 此函数的精度不确定，也就是说，它会因平台和
    /// Rust 版本而异，甚至在同一次运行中，两次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let angle = 180.0f32;
    ///
    /// let abs_difference = (angle.to_radians() - std::f32::consts::PI).abs();
    ///
    /// assert!(abs_difference <= f32::EPSILON);
    /// ```
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "f32_deg_rad_conversions", since = "1.7.0")]
    #[rustc_const_stable(feature = "const_float_methods", since = "1.85.0")]
    #[inline]
    pub const fn to_radians(self) -> f32 {
        // The division here is correctly rounded with respect to the true value of π/180.
        // Although π is irrational and already rounded, the double rounding happens
        // to produce correct result for f32.
        const RADS_PER_DEG: f32 = consts::PI / 180.0;
        self * RADS_PER_DEG
    }

    /// 返回两个数中较大的那个，并忽略 NaN。
    ///
    /// 如果两个参数中恰好有一个是 NaN（无论是静默 NaN 还是信号 NaN），就返回
    /// 另一个参数。如果两个参数都是 NaN，返回值是 NaN，它的位模式（bit pattern）则按照
    /// [算术运算的通常规则](f32#nan-bit-patterns)来选取。如果两个输入
    /// 比较起来相等（比如 `+0.0` 和 `-0.0` 的情况），那么返回哪一个都有可能，
    /// 这是不确定的（不是每次都一样）。
    ///
    /// 对 NaN 的处理遵循 IEEE 754-2019 中 `maximumNumber` 的语义（规则的含义）：对所有
    /// NaN 一视同仁，以保证这个运算满足结合律（怎么分组来算，结果都一样）。对带符号的零的处理
    /// 则遵循 IEEE 754-2008 中 `maxNum` 的语义。
    ///
    /// ```
    /// let x = 1.0f32;
    /// let y = 2.0f32;
    ///
    /// assert_eq!(x.max(y), y);
    /// assert_eq!(x.max(f32::NAN), x);
    /// ```
    #[must_use = "this returns the result of the comparison, without modifying either input"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_methods", since = "1.85.0")]
    #[inline]
    pub const fn max(self, other: f32) -> f32 {
        intrinsics::maximum_number_nsz(self, other)
    }

    /// 返回两个数中较小的那个，并忽略 NaN。
    ///
    /// 如果两个参数中恰好有一个是 NaN（无论是静默 NaN 还是信号 NaN），就返回
    /// 另一个参数。如果两个参数都是 NaN，返回值是 NaN，它的位模式（bit pattern）则按照
    /// [算术运算的通常规则](f32#nan-bit-patterns)来选取。如果两个输入
    /// 比较起来相等（比如 `+0.0` 和 `-0.0` 的情况），那么返回哪一个都有可能，
    /// 这是不确定的（不是每次都一样）。
    ///
    /// 对 NaN 的处理遵循 IEEE 754-2019 中 `minimumNumber` 的语义（规则的含义）：对所有
    /// NaN 一视同仁，以保证这个运算满足结合律（怎么分组来算，结果都一样）。对带符号的零的处理
    /// 则遵循 IEEE 754-2008 中 `minNum` 的语义。
    ///
    /// ```
    /// let x = 1.0f32;
    /// let y = 2.0f32;
    ///
    /// assert_eq!(x.min(y), x);
    /// assert_eq!(x.min(f32::NAN), x);
    /// ```
    #[must_use = "this returns the result of the comparison, without modifying either input"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_methods", since = "1.85.0")]
    #[inline]
    pub const fn min(self, other: f32) -> f32 {
        intrinsics::minimum_number_nsz(self, other)
    }

    /// 返回两个数中较大的那个，并传播 NaN。
    ///
    /// 只要参数中至少有一个是 NaN，返回值就是 NaN，它的位模式（bit pattern）
    /// 按照[算术运算的通常规则](f32#nan-bit-patterns)来选取。此外，
    /// `-0.0` 被认为小于 `+0.0`，这使得这个函数对于
    /// 不是 NaN 的输入来说是完全确定的。
    ///
    /// 这一点和 [`f32::max`] 不同：后者只有在*两个*参数都是 NaN 时才返回 NaN，
    /// 而且它不能可靠地排出 `-0.0` 和 `+0.0` 的大小顺序。
    ///
    /// 这遵循 IEEE 754-2019 中 `maximum` 的语义。
    ///
    /// ```
    /// #![feature(float_minimum_maximum)]
    /// let x = 1.0f32;
    /// let y = 2.0f32;
    ///
    /// assert_eq!(x.maximum(y), y);
    /// assert!(x.maximum(f32::NAN).is_nan());
    /// ```
    #[must_use = "this returns the result of the comparison, without modifying either input"]
    #[unstable(feature = "float_minimum_maximum", issue = "91079")]
    #[rustc_const_unstable(feature = "float_minimum_maximum", issue = "91079")]
    #[inline]
    pub const fn maximum(self, other: f32) -> f32 {
        intrinsics::maximum(self, other)
    }

    /// 返回两个数中较小的那个，并传播 NaN。
    ///
    /// 只要参数中至少有一个是 NaN，返回值就是 NaN，它的位模式（bit pattern）
    /// 按照[算术运算的通常规则](f32#nan-bit-patterns)来选取。此外，
    /// `-0.0` 被认为小于 `+0.0`，这使得这个函数对于
    /// 不是 NaN 的输入来说是完全确定的。
    ///
    /// 这一点和 [`f32::min`] 不同：后者只有在*两个*参数都是 NaN 时才返回 NaN，
    /// 而且它不能可靠地排出 `-0.0` 和 `+0.0` 的大小顺序。
    ///
    /// 这遵循 IEEE 754-2019 中 `minimum` 的语义。
    ///
    /// ```
    /// #![feature(float_minimum_maximum)]
    /// let x = 1.0f32;
    /// let y = 2.0f32;
    ///
    /// assert_eq!(x.minimum(y), x);
    /// assert!(x.minimum(f32::NAN).is_nan());
    /// ```
    #[must_use = "this returns the result of the comparison, without modifying either input"]
    #[unstable(feature = "float_minimum_maximum", issue = "91079")]
    #[rustc_const_unstable(feature = "float_minimum_maximum", issue = "91079")]
    #[inline]
    pub const fn minimum(self, other: f32) -> f32 {
        intrinsics::minimum(self, other)
    }

    /// 计算 `self` 和 `rhs` 的中点（也就是平均值）。
    ///
    /// 当*任意一个*参数是 NaN，或者传入的参数是
    /// +inf（正无穷大）和 -inf（负无穷大）的组合时，会返回 NaN。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(1f32.midpoint(4.0), 2.5);
    /// assert_eq!((-5.5f32).midpoint(8.0), 1.25);
    /// ```
    #[inline]
    #[doc(alias = "average")]
    #[stable(feature = "num_midpoint", since = "1.85.0")]
    #[rustc_const_stable(feature = "num_midpoint", since = "1.85.0")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    pub const fn midpoint(self, other: f32) -> f32 {
        cfg_select! {
            // Allow faster implementation that have known good 64-bit float
            // implementations. Falling back to the branchy code on targets that don't
            // have 64-bit hardware floats or buggy implementations.
            // https://github.com/rust-lang/rust/pull/121062#issuecomment-2123408114
            any(
                target_arch = "x86_64",
                target_arch = "aarch64",
                all(any(target_arch = "riscv32", target_arch = "riscv64"), target_feature = "d"),
                all(target_arch = "loongarch64", target_feature = "d"),
                all(target_arch = "arm", target_feature = "vfp2"),
                target_arch = "wasm32",
                target_arch = "wasm64",
            ) => ((self as f64 + other as f64) * 0.5) as f32,
            _ => {
                let (a, b) = (self, other);
                let s = a + b;
                if s.is_finite() { s * 0.5 } else { a * 0.5 + b * 0.5 }
            }
        }
    }

    /// 向零舍入（朝 0 的方向取整），并转换成任意一种基本整数类型，
    /// 前提是这个值是有限值，并且能放进那种类型里。
    ///
    /// ```
    /// let value = 4.6_f32;
    /// let rounded = unsafe { value.to_int_unchecked::<u16>() };
    /// assert_eq!(rounded, 4);
    ///
    /// let value = -128.9_f32;
    /// let rounded = unsafe { value.to_int_unchecked::<i8>() };
    /// assert_eq!(rounded, i8::MIN);
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个值必须：
    ///
    /// * 不是 `NaN`
    /// * 不是无穷大
    /// * 在截掉小数部分之后，能在返回类型 `Int` 里表示出来
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "float_approx_unchecked_to", since = "1.44.0")]
    #[inline]
    pub unsafe fn to_int_unchecked<Int>(self) -> Int
    where
        Self: FloatToInt<Int>,
    {
        // SAFETY: the caller must uphold the safety contract for
        // `FloatToInt::to_int_unchecked`.
        unsafe { FloatToInt::<Int>::to_int_unchecked(self) }
    }

    /// 转换成目标浮点类型，舍入方式按 IEEE 754 的规定。
    ///
    /// 这等价于 `self as Flt`。收窄（转换成更小的类型）可能会
    /// 得到无穷大。
    ///
    /// ```
    /// #![feature(float_conversions)]
    ///
    /// let x = 1.5_f32;
    /// assert_eq!(x.cast::<f64>(), 1.5_f64);
    /// ```
    #[unstable(feature = "float_conversions", issue = "159913")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub fn cast<Flt>(self) -> Flt
    where
        Self: FloatToFloat<Flt>,
    {
        FloatToFloat::<Flt>::cast(self)
    }

    /// 向零舍入（朝 0 的方向取整），并转换成任意一种基本整数类型；超出范围时会停在
    /// 该类型的边界上（饱和，saturating），并把 `NaN` 变成零。
    ///
    /// 这等价于 `self as Int`。
    ///
    /// ```
    /// #![feature(float_conversions)]
    ///
    /// assert_eq!(255.5_f32.to_int_saturating::<u8>(), 255);
    /// assert_eq!(300.0_f32.to_int_saturating::<u8>(), 255);
    /// assert_eq!((-1.0_f32).to_int_saturating::<u8>(), 0);
    /// assert_eq!(f32::NAN.to_int_saturating::<u8>(), 0);
    /// ```
    #[unstable(feature = "float_conversions", issue = "159913")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub fn to_int_saturating<Int>(self) -> Int
    where
        Self: FloatToInt<Int>,
    {
        FloatToInt::<Int>::to_int_saturating(self)
    }

    /// 向零舍入（朝 0 的方向取整），并转换成任意一种基本整数类型；
    /// 如果这个值是 `NaN`、无穷大，或者放不进目标类型，就返回 `None`。
    ///
    /// ```
    /// #![feature(float_conversions)]
    ///
    /// assert_eq!(255.5_f32.to_int_checked::<u8>(), Some(255));
    /// assert_eq!(256.0_f32.to_int_checked::<u8>(), None);
    /// assert_eq!(f32::NAN.to_int_checked::<u8>(), None);
    /// ```
    #[unstable(feature = "float_conversions", issue = "159913")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub fn to_int_checked<Int>(self) -> Option<Int>
    where
        Self: FloatToInt<Int>,
    {
        FloatToInt::<Int>::to_int_checked(self)
    }

    /// 向零舍入（朝 0 的方向取整），并转换成任意一种基本整数类型。
    ///
    /// 这等价于 `self.to_int_checked().unwrap()`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值是 `NaN`、无穷大，或者放不进目标类型，就会 panic（程序报错并退出）。
    ///
    /// ```
    /// #![feature(float_conversions)]
    ///
    /// assert_eq!(255.5_f32.to_int_strict::<u8>(), 255);
    /// ```
    #[unstable(feature = "float_conversions", issue = "159913")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    #[track_caller]
    pub fn to_int_strict<Int>(self) -> Int
    where
        Self: FloatToInt<Int>,
    {
        self.to_int_checked::<Int>()
            .expect("the value cannot be represented in the target integer type")
    }

    /// 按位原样转换（transmute，把内存里的位直接当成另一种类型来读）为 `u32`。
    ///
    /// 目前在所有平台上，这都和 `transmute::<f32, u32>(self)` 完全相同。
    ///
    /// 关于这个运算的可移植性，请看 [`from_bits`](Self::from_bits) 里的
    /// 一些讨论（几乎没有什么问题）。
    ///
    /// 请注意，这个函数和 `as` 强制转换不同：后者试图
    /// 保留的是*数值*，而不是按位的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_ne!((1f32).to_bits(), 1f32 as u32); // to_bits() is not casting!
    /// assert_eq!((12.5f32).to_bits(), 0x41480000);
    ///
    /// ```
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "float_bits_conv", since = "1.20.0")]
    #[rustc_const_stable(feature = "const_float_bits_conv", since = "1.83.0")]
    #[inline]
    #[allow(unnecessary_transmutes)]
    pub const fn to_bits(self) -> u32 {
        // SAFETY: `u32` is a plain old datatype so we can always transmute to it.
        unsafe { mem::transmute(self) }
    }

    /// 按位原样转换自 `u32`。
    ///
    /// 目前在所有平台上，这都和 `transmute::<u32, f32>(v)` 完全相同。
    /// 事实证明，这个运算的可移植性非常好，原因有两个：
    ///
    /// * 在所有受支持的平台上，浮点数和整数的字节序（endianness，即多字节的数据在内存里哪个字节排在前面）都相同。
    /// * IEEE 754 非常精确地规定了浮点数的位布局（各个二进制位怎么排列）。
    ///
    /// 不过有一点要注意：在 2008 版的 IEEE 754 之前，
    /// 并没有真正规定该怎样解释 NaN 的信号位。大多数平台
    /// （尤其是 x86 和 ARM）选择了后来在 2008 年最终
    /// 被定为标准的那种解释，但有些平台没有这样做（尤其是 MIPS）。结果是，
    /// MIPS 上的所有信号 NaN 在 x86 上都是静默 NaN，反过来也一样。
    ///
    /// 这个实现没有试图跨平台保留“是不是信号 NaN”这一点，
    /// 而是优先保留精确的位。这意味着，
    /// NaN 里编码的任何载荷（payload，NaN 中附带的信息）都会被保留，即使这个方法的
    /// 结果通过网络从一台 x86 机器传到一台 MIPS 机器上，也是如此。
    ///
    /// 如果这个方法的结果只由生成它的同一种
    /// 架构（architecture，即 CPU 的种类）来处理，那就不用担心可移植性问题。
    ///
    /// 如果输入不是 NaN，那就不用担心可移植性问题。
    ///
    /// 如果你不关心“是不是信号 NaN”（很可能如此），那就不用
    /// 担心可移植性问题。
    ///
    /// 请注意，这个函数和 `as` 强制转换不同：后者试图
    /// 保留的是*数值*，而不是按位的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = f32::from_bits(0x41480000);
    /// assert_eq!(v, 12.5);
    /// ```
    #[stable(feature = "float_bits_conv", since = "1.20.0")]
    #[rustc_const_stable(feature = "const_float_bits_conv", since = "1.83.0")]
    #[must_use]
    #[inline]
    #[allow(unnecessary_transmutes)]
    pub const fn from_bits(v: u32) -> Self {
        // It turns out the safety issues with sNaN were overblown! Hooray!
        // SAFETY: `u32` is a plain old datatype so we can always transmute from it.
        unsafe { mem::transmute(v) }
    }

    /// 把这个浮点数在内存中的表示以字节数组的形式返回，
    /// 采用大端（big-endian，高位字节排在前面）字节序，也就是网络字节序。
    ///
    /// 关于这个运算的可移植性，请看 [`from_bits`](Self::from_bits) 里的
    /// 一些讨论（几乎没有什么问题）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let bytes = 12.5f32.to_be_bytes();
    /// assert_eq!(bytes, [0x41, 0x48, 0x00, 0x00]);
    /// ```
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "float_to_from_bytes", since = "1.40.0")]
    #[rustc_const_stable(feature = "const_float_bits_conv", since = "1.83.0")]
    #[inline]
    pub const fn to_be_bytes(self) -> [u8; 4] {
        self.to_bits().to_be_bytes()
    }

    /// 把这个浮点数在内存中的表示以字节数组的形式返回，
    /// 采用小端（little-endian，低位字节排在前面）字节序。
    ///
    /// 关于这个运算的可移植性，请看 [`from_bits`](Self::from_bits) 里的
    /// 一些讨论（几乎没有什么问题）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let bytes = 12.5f32.to_le_bytes();
    /// assert_eq!(bytes, [0x00, 0x00, 0x48, 0x41]);
    /// ```
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "float_to_from_bytes", since = "1.40.0")]
    #[rustc_const_stable(feature = "const_float_bits_conv", since = "1.83.0")]
    #[inline]
    pub const fn to_le_bytes(self) -> [u8; 4] {
        self.to_bits().to_le_bytes()
    }

    /// 把这个浮点数在内存中的表示以字节数组的形式返回，
    /// 采用本机字节序（目标平台自带的字节顺序）。
    ///
    /// 由于这里用的是目标平台本机的字节序，想要可移植的代码
    /// 应该视情况改用 [`to_be_bytes`] 或 [`to_le_bytes`]。
    ///
    /// [`to_be_bytes`]: f32::to_be_bytes
    /// [`to_le_bytes`]: f32::to_le_bytes
    ///
    /// 关于这个运算的可移植性，请看 [`from_bits`](Self::from_bits) 里的
    /// 一些讨论（几乎没有什么问题）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let bytes = 12.5f32.to_ne_bytes();
    /// assert_eq!(
    ///     bytes,
    ///     if cfg!(target_endian = "big") {
    ///         [0x41, 0x48, 0x00, 0x00]
    ///     } else {
    ///         [0x00, 0x00, 0x48, 0x41]
    ///     }
    /// );
    /// ```
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "float_to_from_bytes", since = "1.40.0")]
    #[rustc_const_stable(feature = "const_float_bits_conv", since = "1.83.0")]
    #[inline]
    pub const fn to_ne_bytes(self) -> [u8; 4] {
        self.to_bits().to_ne_bytes()
    }

    /// 根据一个以大端（big-endian）字节序排列的字节数组表示，创建一个浮点数值。
    ///
    /// 关于这个运算的可移植性，请看 [`from_bits`](Self::from_bits) 里的
    /// 一些讨论（几乎没有什么问题）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let value = f32::from_be_bytes([0x41, 0x48, 0x00, 0x00]);
    /// assert_eq!(value, 12.5);
    /// ```
    #[stable(feature = "float_to_from_bytes", since = "1.40.0")]
    #[rustc_const_stable(feature = "const_float_bits_conv", since = "1.83.0")]
    #[must_use]
    #[inline]
    pub const fn from_be_bytes(bytes: [u8; 4]) -> Self {
        Self::from_bits(u32::from_be_bytes(bytes))
    }

    /// 根据一个以小端（little-endian）字节序排列的字节数组表示，创建一个浮点数值。
    ///
    /// 关于这个操作的可移植性（换到别的机器上还能不能正常工作），可以看看 [`from_bits`](Self::from_bits) 中的一些讨论：
    /// 这个操作几乎没有这方面的问题。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let value = f32::from_le_bytes([0x00, 0x00, 0x48, 0x41]);
    /// assert_eq!(value, 12.5);
    /// ```
    #[stable(feature = "float_to_from_bytes", since = "1.40.0")]
    #[rustc_const_stable(feature = "const_float_bits_conv", since = "1.83.0")]
    #[must_use]
    #[inline]
    pub const fn from_le_bytes(bytes: [u8; 4]) -> Self {
        Self::from_bits(u32::from_le_bytes(bytes))
    }

    /// 用字节数组的形式创建一个浮点数值，数组中的字节按本机字节序（这台机器保存多字节数据时用的排列顺序）排列。
    ///
    /// 由于这里用的是目标平台（编译出来的程序要运行的那类机器）的本机字节序，可移植（换到别的机器上也能正常工作）的代码
    /// 多半会想改用 [`from_be_bytes`] 或 [`from_le_bytes`]，
    /// 哪个合适就用哪个。
    ///
    /// [`from_be_bytes`]: f32::from_be_bytes
    /// [`from_le_bytes`]: f32::from_le_bytes
    ///
    /// 关于这个操作的可移植性（换到别的机器上还能不能正常工作），可以看看 [`from_bits`](Self::from_bits) 中的一些讨论：
    /// 这个操作几乎没有这方面的问题。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let value = f32::from_ne_bytes(if cfg!(target_endian = "big") {
    ///     [0x41, 0x48, 0x00, 0x00]
    /// } else {
    ///     [0x00, 0x00, 0x48, 0x41]
    /// });
    /// assert_eq!(value, 12.5);
    /// ```
    #[stable(feature = "float_to_from_bytes", since = "1.40.0")]
    #[rustc_const_stable(feature = "const_float_bits_conv", since = "1.83.0")]
    #[must_use]
    #[inline]
    pub const fn from_ne_bytes(bytes: [u8; 4]) -> Self {
        Self::from_bits(u32::from_ne_bytes(bytes))
    }

    /// 返回 `self` 和 `other` 之间的先后顺序。
    ///
    /// 和浮点数之间标准的部分比较（有些值之间比不出大小）不同，
    /// 这里的比较总能给出一个确定的顺序，它遵循的是
    /// `totalOrder` 判定规则，这个规则定义在 IEEE 754（2008 年修订版）
    /// 浮点数标准中。各种值按下面的先后顺序排列：
    ///
    /// - 负的静默 NaN（quiet NaN）
    /// - 负的信号 NaN（signaling NaN）
    /// - 负无穷大
    /// - 负数
    /// - 负的次正规数（subnormal，绝对值非常小、精度会降低的数）
    /// - 负零
    /// - 正零
    /// - 正的次正规数
    /// - 正数
    /// - 正无穷大
    /// - 正的信号 NaN
    /// - 正的静默 NaN。
    ///
    /// 这个函数所确定的先后顺序，并不总是和
    /// `f32` 的 [`PartialOrd`] 和 [`PartialEq`] 实现一致。举个例子，
    /// 它们认为负零和正零相等，而 `total_cmp`
    /// 不这样认为。
    ///
    /// 对信号 NaN 位的理解，遵循的是
    /// IEEE 754 标准中的定义；一些较旧的、
    /// 不符合该标准的硬件实现（例如 MIPS）对此的理解可能与此不同。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// struct GoodBoy {
    ///     name: String,
    ///     weight: f32,
    /// }
    ///
    /// let mut bois = vec![
    ///     GoodBoy { name: "Pucci".to_owned(), weight: 0.1 },
    ///     GoodBoy { name: "Woofer".to_owned(), weight: 99.0 },
    ///     GoodBoy { name: "Yapper".to_owned(), weight: 10.0 },
    ///     GoodBoy { name: "Chonk".to_owned(), weight: f32::INFINITY },
    ///     GoodBoy { name: "Abs. Unit".to_owned(), weight: f32::NAN },
    ///     GoodBoy { name: "Floaty".to_owned(), weight: -5.0 },
    /// ];
    ///
    /// bois.sort_by(|a, b| a.weight.total_cmp(&b.weight));
    ///
    /// // `f32::NAN` could be positive or negative, which will affect the sort order.
    /// if f32::NAN.is_sign_negative() {
    ///     assert!(bois.into_iter().map(|b| b.weight)
    ///         .zip([f32::NAN, -5.0, 0.1, 10.0, 99.0, f32::INFINITY].iter())
    ///         .all(|(a, b)| a.to_bits() == b.to_bits()))
    /// } else {
    ///     assert!(bois.into_iter().map(|b| b.weight)
    ///         .zip([-5.0, 0.1, 10.0, 99.0, f32::INFINITY, f32::NAN].iter())
    ///         .all(|(a, b)| a.to_bits() == b.to_bits()))
    /// }
    /// ```
    #[stable(feature = "total_cmp", since = "1.62.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    #[must_use]
    #[inline]
    pub const fn total_cmp(&self, other: &Self) -> crate::cmp::Ordering {
        let mut left = self.to_bits() as i32;
        let mut right = other.to_bits() as i32;

        // In case of negatives, flip all the bits except the sign
        // to achieve a similar layout as two's complement integers
        //
        // Why does this work? IEEE 754 floats consist of three fields:
        // Sign bit, exponent and mantissa. The set of exponent and mantissa
        // fields as a whole have the property that their bitwise order is
        // equal to the numeric magnitude where the magnitude is defined.
        // The magnitude is not normally defined on NaN values, but
        // IEEE 754 totalOrder defines the NaN values also to follow the
        // bitwise order. This leads to order explained in the doc comment.
        // However, the representation of magnitude is the same for negative
        // and positive numbers – only the sign bit is different.
        // To easily compare the floats as signed integers, we need to
        // flip the exponent and mantissa bits in case of negative numbers.
        // We effectively convert the numbers to "two's complement" form.
        //
        // To do the flipping, we construct a mask and XOR against it.
        // We branchlessly calculate an "all-ones except for the sign bit"
        // mask from negative-signed values: right shifting sign-extends
        // the integer, so we "fill" the mask with sign bits, and then
        // convert to unsigned to push one more zero bit.
        // On positive values, the mask is all zeros, so it's a no-op.
        left ^= (((left >> 31) as u32) >> 1) as i32;
        right ^= (((right >> 31) as u32) >> 1) as i32;

        left.cmp(&right)
    }

    /// 把一个值限制在某个范围内，除非它是 NaN。
    ///
    /// 如果 `self` 大于 `max`，就返回 `max`；如果 `self` 小于 `min`，
    /// 就返回 `min`。否则返回 `self`。
    ///
    /// 注意，如果最初的值就是 NaN，这个函数也会返回 NaN。
    /// 另外，如果结果是零，而三个输入 `self`、`min`、`max` 中
    /// 同时有符号不同的零，那么返回 `0.0` 还是 `-0.0` 是不确定的（事先没法知道会是哪个）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `min > max`、`min` 是 NaN，或者 `max` 是 NaN，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert!((-3.0f32).clamp(-2.0, 1.0) == -2.0);
    /// assert!((0.0f32).clamp(-2.0, 1.0) == 0.0);
    /// assert!((2.0f32).clamp(-2.0, 1.0) == 1.0);
    /// assert!((f32::NAN).clamp(-2.0, 1.0).is_nan());
    ///
    /// // These always returns zero, but the sign (which is ignored by `==`) is non-deterministic.
    /// assert!((0.0f32).clamp(-0.0, -0.0) == 0.0);
    /// assert!((1.0f32).clamp(-0.0, 0.0) == 0.0);
    /// // This is definitely a negative zero.
    /// assert!((-1.0f32).clamp(-0.0, 1.0).is_sign_negative());
    /// ```
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "clamp", since = "1.50.0")]
    #[rustc_const_stable(feature = "const_float_methods", since = "1.85.0")]
    #[inline]
    #[expect(clippy::neg_cmp_op_on_partial_ord, reason = "Nan is also invalid")]
    pub const fn clamp(mut self, min: f32, max: f32) -> f32 {
        const_assert!(
            min <= max,
            "min > max, or either was NaN",
            "min > max, or either was NaN. min = {min:?}, max = {max:?}",
            min: f32,
            max: f32,
        );

        if self < min {
            self = min;
        }
        if self > max {
            self = max;
        }
        self
    }

    /// 把这个数限制（clamp，也就是夹在某个范围之内）在一个以 0 为中心的对称范围里。
    ///
    /// 这个方法会把这个数的大小（也就是绝对值）限制为不超过 `limit`。
    ///
    /// 它在功能上等同于 `self.clamp(-limit, limit)`，但更能
    /// 清楚地表明你的意图。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `limit` 是负数或 NaN，就会 panic，因为这说明代码的逻辑有错。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clamp_magnitude)]
    /// assert_eq!(5.0f32.clamp_magnitude(3.0), 3.0);
    /// assert_eq!((-5.0f32).clamp_magnitude(3.0), -3.0);
    /// assert_eq!(2.0f32.clamp_magnitude(3.0), 2.0);
    /// assert_eq!((-2.0f32).clamp_magnitude(3.0), -2.0);
    /// ```
    #[inline]
    #[unstable(feature = "clamp_magnitude", issue = "148519")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[expect(clippy::neg_cmp_op_on_partial_ord, reason = "NaN is also invalid")]
    pub const fn clamp_magnitude(self, limit: f32) -> f32 {
        assert!(limit >= 0.0, "limit must be non-negative and not NaN");
        let limit = limit.abs(); // Canonicalises -0.0 to 0.0
        self.clamp(-limit, limit)
    }

    /// 把一个值限制在某个范围内，除非它是 NaN。
    ///
    /// 这个方法大体上等同于 `max`、`min` 或 `clamp`，具体是哪一个取决于传入的范围是
    /// `min..`、`..=max` 还是 `min..=max`（依次对应）。不过，和 `max`、`min` 不同，如果
    /// 有任何一个边界是 NaN，它就会 panic。
    ///
    /// 注意，如果最初的值就是 NaN，
    /// 这个函数也会返回 NaN。
    ///
    /// 不允许使用开区间（exclusive range，不包含端点的范围）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 对于 `min..=max`，如果 `min > max`，或者任何一个边界是 NaN，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clamp_to)]
    /// assert_eq!((-3.0f32).clamp_to(-2.0..=1.0), -2.0);
    /// assert_eq!(0.0f32.clamp_to(-2.0..=1.0), 0.0);
    /// assert_eq!(2.0f32.clamp_to(..=1.0), 1.0);
    /// assert_eq!(5.0f32.clamp_to(7.0..), 7.0);
    /// assert!(f32::NAN.clamp_to(1.0..=2.0).is_nan());
    /// ```
    #[must_use]
    #[inline]
    #[unstable(feature = "clamp_to", issue = "147781")]
    pub fn clamp_to<R>(self, range: R) -> Self
    where
        R: crate::cmp::ClampBounds<Self>,
    {
        range.clamp(self)
    }

    /// 计算 `self` 的绝对值。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 3.5_f32;
    /// let y = -3.5_f32;
    ///
    /// assert_eq!(x.abs(), x);
    /// assert_eq!(y.abs(), -y);
    ///
    /// assert!(f32::NAN.abs().is_nan());
    /// ```
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_methods", since = "1.85.0")]
    #[inline]
    pub const fn abs(self) -> f32 {
        intrinsics::fabs(self)
    }

    /// 返回一个表示 `self` 的符号（正还是负）的数。
    ///
    /// - 如果这个数是正数、`+0.0` 或 `INFINITY`，返回 `1.0`
    /// - 如果这个数是负数、`-0.0` 或 `NEG_INFINITY`，返回 `-1.0`
    /// - 如果这个数是 NaN，返回 NaN
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let f = 3.5_f32;
    ///
    /// assert_eq!(f.signum(), 1.0);
    /// assert_eq!(f32::NEG_INFINITY.signum(), -1.0);
    ///
    /// assert!(f32::NAN.signum().is_nan());
    /// ```
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_methods", since = "1.85.0")]
    #[inline]
    pub const fn signum(self) -> f32 {
        if self.is_nan() { Self::NAN } else { 1.0_f32.copysign(self) }
    }

    /// 返回一个数，它由 `self` 的大小（绝对值）和
    /// `sign` 的符号组成。
    ///
    /// 如果 `self` 和 `sign` 的符号相同，结果就等于 `self`，否则等于 `-self`。
    /// 如果 `self` 是 NaN，那么会得到一个 NaN，它的负载（payload，NaN 里用来携带数据的那串二进制位）和 `self` 相同，符号位则取自 `sign`，并把它
    /// 返回。
    ///
    /// 如果 `sign` 是 NaN，这个操作仍然会把它的符号带到结果中。注意，
    /// IEEE 754 并没有规定 NaN 的符号位有什么含义；而且 Rust 也
    /// 不保证 NaN 的位模式（bit pattern，内存里的那串二进制位）在算术运算中保持不变，所以
    /// 当 `sign` 是 NaN 时，`copysign` 的结果可能出乎意料，或者
    /// 不可移植（换到别的机器上结果可能不同）。想了解更多，请看 [NaN 位模式的规定](primitive@f32#nan-bit-patterns)，那里有更多
    /// 信息。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let f = 3.5_f32;
    ///
    /// assert_eq!(f.copysign(0.42), 3.5_f32);
    /// assert_eq!(f.copysign(-0.42), -3.5_f32);
    /// assert_eq!((-f).copysign(0.42), 3.5_f32);
    /// assert_eq!((-f).copysign(-0.42), -3.5_f32);
    ///
    /// assert!(f32::NAN.copysign(1.0).is_nan());
    /// ```
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[inline]
    #[stable(feature = "copysign", since = "1.35.0")]
    #[rustc_const_stable(feature = "const_float_methods", since = "1.85.0")]
    pub const fn copysign(self, sign: f32) -> f32 {
        intrinsics::copysign(self, sign)
    }

    /// 高效且准确地计算 `self * 2.powi(exponent)`。
    ///
    /// 这个操作比 [`powi`] 快，也不会遇到浮点数精度
    /// 问题，所以在值为整数的情况下，用它可能比 `2.0.powi(n)` 或 `x.exp2()` 更好。
    ///
    /// 这个函数在边界情况（edge cases，即输入是特殊值的情况）下的行为如下：
    ///
    /// * `(±0.0).scalbn(n)` 原样返回这个零
    /// * `(±∞).scalbn(n)` 原样返回这个无穷大
    /// * `NaN.scalbn(n)` 返回 NaN
    /// * `x.scalbn(0)` 返回 x
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// ```
    /// #![feature(float_exponent_methods)]
    ///
    /// assert_eq!(3.0_f32.scalbn(4), 48_f32); // = 3 * 2.powi(4) = 48
    /// assert_eq!(3.0_f32.scalbn(-1), 1.5_f32); // = 3 * 2.powi(-1) = 1.5
    ///
    /// assert_eq!(0.0_f32.scalbn(4), 0.0_f32);
    /// assert_eq!(4.0_f32.scalbn(0), 4.0_f32);
    ///
    /// assert_eq!(f32::INFINITY.scalbn(4), f32::INFINITY);
    /// assert_eq!(f32::NEG_INFINITY.scalbn(4), f32::NEG_INFINITY);
    ///
    /// assert!(f32::NAN.scalbn(4).is_nan());
    /// ```
    ///
    /// [`powi`]: ../std/primitive.f32.html#method.powi
    #[inline]
    #[doc(alias = "ldexp")]
    #[unstable(feature = "float_exponent_methods", issue = "163184")]
    #[rustc_const_unstable(feature = "float_exponent_methods", issue = "163184")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn scalbn(self, exponent: i32) -> f32 {
        intrinsics::scalbn(self, exponent)
    }

    /// 提取输入值的无偏指数（unbiased exponent，指数的真实值，而不是存储时加了偏移量的那个数），并忽略符号。
    ///
    /// 当 `self` 是 NaN 时返回 `None`，当 `self` 是零时返回 [`i32::MIN`]，
    /// 当 `self` 是无穷大时返回 [`i32::MAX`]。
    ///
    /// 对于不是 NaN 的值，结果会接近 `x.abs().log2() as i32`（通常相差不超过 1），
    /// 不过由于 `log2` 本身不精确，这一点并不总能保证。
    ///
    /// ```
    /// #![feature(float_exponent_methods)]
    ///
    /// assert_eq!(8.0_f32.ilogb(), Some(3));
    /// assert_eq!((-8.0_f32).ilogb(), Some(3));
    ///
    /// assert_eq!(15.0_f32.ilogb(), Some(3));
    /// assert_eq!(16.0_f32.ilogb(), Some(4));
    ///
    /// assert_eq!(0.5_f32.ilogb(), Some(-1));
    ///
    /// assert_eq!(f32::INFINITY.ilogb(), Some(i32::MAX));
    /// assert_eq!(0.0_f32.ilogb(), Some(i32::MIN));
    /// assert_eq!(f32::NAN.ilogb(), None);
    /// ```
    #[inline]
    #[unstable(feature = "float_exponent_methods", issue = "163184")]
    #[rustc_const_unstable(feature = "float_exponent_methods", issue = "163184")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn ilogb(self) -> Option<i32> {
        if self.is_nan() {
            None
        } else if self == 0.0 {
            Some(i32::MIN)
        } else {
            // SAFETY: the input is not zero or NaN.
            Some(unsafe { intrinsics::ilogb(self) })
        }
    }

    /// 浮点加法，允许按代数规则（algebraic rules，比如交换律、结合律）做优化。
    ///
    /// 更多信息请看[代数运算符](primitive@f32#algebraic-operators)。
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "float_algebraic", since = "1.98.0")]
    #[rustc_const_stable(feature = "float_algebraic", since = "1.98.0")]
    #[inline]
    pub const fn algebraic_add(self, rhs: f32) -> f32 {
        intrinsics::fadd_algebraic(self, rhs)
    }

    /// 浮点减法，允许按代数规则做优化。
    ///
    /// 更多信息请看[代数运算符](primitive@f32#algebraic-operators)。
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "float_algebraic", since = "1.98.0")]
    #[rustc_const_stable(feature = "float_algebraic", since = "1.98.0")]
    #[inline]
    pub const fn algebraic_sub(self, rhs: f32) -> f32 {
        intrinsics::fsub_algebraic(self, rhs)
    }

    /// 浮点乘法，允许按代数规则做优化。
    ///
    /// 更多信息请看[代数运算符](primitive@f32#algebraic-operators)。
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "float_algebraic", since = "1.98.0")]
    #[rustc_const_stable(feature = "float_algebraic", since = "1.98.0")]
    #[inline]
    pub const fn algebraic_mul(self, rhs: f32) -> f32 {
        intrinsics::fmul_algebraic(self, rhs)
    }

    /// 浮点除法，允许按代数规则做优化。
    ///
    /// 更多信息请看[代数运算符](primitive@f32#algebraic-operators)。
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "float_algebraic", since = "1.98.0")]
    #[rustc_const_stable(feature = "float_algebraic", since = "1.98.0")]
    #[inline]
    pub const fn algebraic_div(self, rhs: f32) -> f32 {
        intrinsics::fdiv_algebraic(self, rhs)
    }

    /// 浮点取余（求余数）运算，允许按代数规则做优化。
    ///
    /// 更多信息请看[代数运算符](primitive@f32#algebraic-operators)。
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "float_algebraic", since = "1.98.0")]
    #[rustc_const_stable(feature = "float_algebraic", since = "1.98.0")]
    #[inline]
    pub const fn algebraic_rem(self, rhs: f32) -> f32 {
        intrinsics::frem_algebraic(self, rhs)
    }

    /// 计算 `(self * a) + b`，但舍入方式（怎么把结果取成近似值）并不确定。
    ///
    /// 这个运算和 [`mul_add`] 类似，但中间结果可能会
    /// 按不同的方式舍入，具体取决于实现。这个运算
    /// 要么作为一条融合乘加（fused multiply-add，把乘法和加法合成一步完成的运算）指令来执行，要么作为
    /// 分开的一条乘法指令和一条加法指令来执行。
    ///
    /// 具体用哪一种，既没有明确规定，也不确定（不是每次都一样）：
    /// 它可能随目标平台、优化级别和周围的代码而变化；而且，
    /// 即使两次调用这个运算时输入完全相同，
    /// 得到的结果也可能不同。
    ///
    /// # <a id="precision"></a>精度
    ///
    /// 这个运算的结果是没有保证的：它要么是
    /// [`mul_add`] 的结果（只对无限精度的结果做一次舍入），要么是
    /// `self * a + b` 的结果（做两次舍入，其中会先对乘积做一次中间
    /// 舍入）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(float_mul_add_relaxed)]
    ///
    /// // When the fused and unfused operations round differently, either
    /// // result may be returned:
    /// // - 5.2154064e-10 is the fused result (one rounding)
    /// // - 9.313226e-10 is the unfused result (two roundings)
    /// let r = 0.1_f32.mul_add_relaxed(0.1_f32, -0.01_f32);
    /// assert!(r == 5.2154064e-10 || r == 9.313226e-10);
    /// ```
    ///
    /// [`mul_add`]: ../std/primitive.f32.html#method.mul_add
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[doc(alias = "fmuladd")]
    #[unstable(feature = "float_mul_add_relaxed", issue = "151770")]
    #[inline]
    pub const fn mul_add_relaxed(self, a: f32, b: f32) -> f32 {
        intrinsics::fmuladd(self, a, b)
    }

    /// 如果这个值不是 NaN，就返回 `self`，否则返回 `replacement`，
    /// 也就是 `self` 是 NaN 的时候。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(float_nan_to)]
    ///
    /// let n = f32::NAN;
    /// let x = 2.0f32;
    /// let y = f32::INFINITY;
    ///
    /// assert_eq!(n.nan_to(0.0f32), 0.0f32);
    /// assert_eq!(x.nan_to(0.0f32), 2.0f32);
    /// assert_eq!(y.nan_to(0.0f32), f32::INFINITY);
    /// ```
    #[must_use = "method returns a new float and does not mutate the original value"]
    #[unstable(feature = "float_nan_to", issue = "161248")]
    #[rustc_const_unstable(feature = "float_nan_to", issue = "161248")]
    #[inline]
    pub const fn nan_to(self, replacement: f32) -> f32 {
        if self.is_nan() { replacement } else { self }
    }
}

/// `core` 中浮点函数的实验性实现。
///
/// _这个模块里的独立函数只用于测试。
/// 它们将来会作为固有方法（类型自己带的方法）稳定下来，成为正式功能。_
#[unstable(feature = "core_float_math", issue = "137578")]
pub mod math {
    use crate::intrinsics;
    use crate::num::imp::libm;

    /// `floor` 在 `core` 中的实验性版本。详情请看 [`f32::floor`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(core_float_math)]
    ///
    /// use core::f32;
    ///
    /// let f = 3.7_f32;
    /// let g = 3.0_f32;
    /// let h = -3.7_f32;
    ///
    /// assert_eq!(f32::math::floor(f), 3.0);
    /// assert_eq!(f32::math::floor(g), 3.0);
    /// assert_eq!(f32::math::floor(h), -4.0);
    /// ```
    ///
    /// _这个独立函数只用于测试。
    /// 它将来会作为一个固有方法（类型自己带的方法）稳定下来，成为正式功能。_
    ///
    /// [`f32::floor`]: ../../../std/primitive.f32.html#method.floor
    #[inline]
    #[unstable(feature = "core_float_math", issue = "137578")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn floor(x: f32) -> f32 {
        intrinsics::floor(x)
    }

    /// `ceil` 在 `core` 中的实验性版本。详情请看 [`f32::ceil`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(core_float_math)]
    ///
    /// use core::f32;
    ///
    /// let f = 3.01_f32;
    /// let g = 4.0_f32;
    ///
    /// assert_eq!(f32::math::ceil(f), 4.0);
    /// assert_eq!(f32::math::ceil(g), 4.0);
    /// ```
    ///
    /// _这个独立函数只用于测试。
    /// 它将来会作为一个固有方法（类型自己带的方法）稳定下来，成为正式功能。_
    ///
    /// [`f32::ceil`]: ../../../std/primitive.f32.html#method.ceil
    #[inline]
    #[doc(alias = "ceiling")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "core_float_math", issue = "137578")]
    pub const fn ceil(x: f32) -> f32 {
        intrinsics::ceil(x)
    }

    /// `round` 在 `core` 中的实验性版本。详情请看 [`f32::round`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(core_float_math)]
    ///
    /// use core::f32;
    ///
    /// let f = 3.3_f32;
    /// let g = -3.3_f32;
    /// let h = -3.7_f32;
    /// let i = 3.5_f32;
    /// let j = 4.5_f32;
    ///
    /// assert_eq!(f32::math::round(f), 3.0);
    /// assert_eq!(f32::math::round(g), -3.0);
    /// assert_eq!(f32::math::round(h), -4.0);
    /// assert_eq!(f32::math::round(i), 4.0);
    /// assert_eq!(f32::math::round(j), 5.0);
    /// ```
    ///
    /// _这个独立函数只用于测试。
    /// 它将来会作为一个固有方法（类型自己带的方法）稳定下来，成为正式功能。_
    ///
    /// [`f32::round`]: ../../../std/primitive.f32.html#method.round
    #[inline]
    #[unstable(feature = "core_float_math", issue = "137578")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn round(x: f32) -> f32 {
        intrinsics::round(x)
    }

    /// `round_ties_even` 在 `core` 中的实验性版本。具体细节请看 [`f32::round_ties_even`] 的
    /// 说明。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(core_float_math)]
    ///
    /// use core::f32;
    ///
    /// let f = 3.3_f32;
    /// let g = -3.3_f32;
    /// let h = 3.5_f32;
    /// let i = 4.5_f32;
    ///
    /// assert_eq!(f32::math::round_ties_even(f), 3.0);
    /// assert_eq!(f32::math::round_ties_even(g), -3.0);
    /// assert_eq!(f32::math::round_ties_even(h), 4.0);
    /// assert_eq!(f32::math::round_ties_even(i), 4.0);
    /// ```
    ///
    /// _这个独立函数只用于测试。
    /// 它将来会作为一个固有方法（类型自己带的方法）稳定下来，成为正式功能。_
    ///
    /// [`f32::round_ties_even`]: ../../../std/primitive.f32.html#method.round_ties_even
    #[inline]
    #[unstable(feature = "core_float_math", issue = "137578")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn round_ties_even(x: f32) -> f32 {
        intrinsics::round_ties_even(x)
    }

    /// `trunc` 在 `core` 中的实验性版本。详情请看 [`f32::trunc`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(core_float_math)]
    ///
    /// use core::f32;
    ///
    /// let f = 3.7_f32;
    /// let g = 3.0_f32;
    /// let h = -3.7_f32;
    ///
    /// assert_eq!(f32::math::trunc(f), 3.0);
    /// assert_eq!(f32::math::trunc(g), 3.0);
    /// assert_eq!(f32::math::trunc(h), -3.0);
    /// ```
    ///
    /// _这个独立函数只用于测试。
    /// 它将来会作为一个固有方法（类型自己带的方法）稳定下来，成为正式功能。_
    ///
    /// [`f32::trunc`]: ../../../std/primitive.f32.html#method.trunc
    #[inline]
    #[doc(alias = "truncate")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "core_float_math", issue = "137578")]
    pub const fn trunc(x: f32) -> f32 {
        intrinsics::trunc(x)
    }

    /// `fract` 在 `core` 中的实验性版本。详情请看 [`f32::fract`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(core_float_math)]
    ///
    /// use core::f32;
    ///
    /// let x = 3.6_f32;
    /// let y = -3.6_f32;
    /// let abs_difference_x = (f32::math::fract(x) - 0.6).abs();
    /// let abs_difference_y = (f32::math::fract(y) - (-0.6)).abs();
    ///
    /// assert!(abs_difference_x <= f32::EPSILON);
    /// assert!(abs_difference_y <= f32::EPSILON);
    /// ```
    ///
    /// _这个独立函数只用于测试。
    /// 它将来会作为一个固有方法（类型自己带的方法）稳定下来，成为正式功能。_
    ///
    /// [`f32::fract`]: ../../../std/primitive.f32.html#method.fract
    #[inline]
    #[unstable(feature = "core_float_math", issue = "137578")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn fract(x: f32) -> f32 {
        x - trunc(x)
    }

    /// `mul_add` 在 `core` 中的实验性版本。详情请看 [`f32::mul_add`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # #![allow(unused_features)]
    /// #![feature(core_float_math)]
    ///
    /// # // FIXME(#140515): mingw has an incorrect fma
    /// # // https://sourceforge.net/p/mingw-w64/bugs/848/
    /// # #[cfg(all(target_os = "windows", target_env = "gnu", not(target_abi = "llvm")))] {
    /// use core::f32;
    ///
    /// let m = 10.0_f32;
    /// let x = 4.0_f32;
    /// let b = 60.0_f32;
    ///
    /// assert_eq!(f32::math::mul_add(m, x, b), 100.0);
    /// assert_eq!(m * x + b, 100.0);
    ///
    /// let one_plus_eps = 1.0_f32 + f32::EPSILON;
    /// let one_minus_eps = 1.0_f32 - f32::EPSILON;
    /// let minus_one = -1.0_f32;
    ///
    /// // The exact result (1 + eps) * (1 - eps) = 1 - eps * eps.
    /// assert_eq!(
    ///     f32::math::mul_add(one_plus_eps, one_minus_eps, minus_one),
    ///     -f32::EPSILON * f32::EPSILON
    /// );
    /// // Different rounding with the non-fused multiply and add.
    /// assert_eq!(one_plus_eps * one_minus_eps + minus_one, 0.0);
    /// # }
    /// ```
    ///
    /// _这个独立函数只用于测试。
    /// 它将来会作为一个固有方法（类型自己带的方法）稳定下来，成为正式功能。_
    ///
    /// [`f32::mul_add`]: ../../../std/primitive.f32.html#method.mul_add
    #[inline]
    #[doc(alias = "fmaf", alias = "fusedMultiplyAdd")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "core_float_math", issue = "137578")]
    pub const fn mul_add(x: f32, y: f32, z: f32) -> f32 {
        intrinsics::fma(x, y, z)
    }

    /// `div_euclid` 在 `core` 中的实验性版本。详情请看 [`f32::div_euclid`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(core_float_math)]
    ///
    /// use core::f32;
    ///
    /// let a: f32 = 7.0;
    /// let b = 4.0;
    /// assert_eq!(f32::math::div_euclid(a, b), 1.0); // 7.0 > 4.0 * 1.0
    /// assert_eq!(f32::math::div_euclid(-a, b), -2.0); // -7.0 >= 4.0 * -2.0
    /// assert_eq!(f32::math::div_euclid(a, -b), -1.0); // 7.0 >= -4.0 * -1.0
    /// assert_eq!(f32::math::div_euclid(-a, -b), 2.0); // -7.0 >= -4.0 * 2.0
    /// ```
    ///
    /// _这个独立函数只用于测试。
    /// 它将来会作为一个固有方法（类型自己带的方法）稳定下来，成为正式功能。_
    ///
    /// [`f32::div_euclid`]: ../../../std/primitive.f32.html#method.div_euclid
    #[inline]
    #[unstable(feature = "core_float_math", issue = "137578")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn div_euclid(x: f32, rhs: f32) -> f32 {
        let q = trunc(x / rhs);
        if x % rhs < 0.0 {
            return if rhs > 0.0 { q - 1.0 } else { q + 1.0 };
        }
        q
    }

    /// `rem_euclid` 在 `core` 中的实验性版本。详情请看 [`f32::rem_euclid`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(core_float_math)]
    ///
    /// use core::f32;
    ///
    /// let a: f32 = 7.0;
    /// let b = 4.0;
    /// assert_eq!(f32::math::rem_euclid(a, b), 3.0);
    /// assert_eq!(f32::math::rem_euclid(-a, b), 1.0);
    /// assert_eq!(f32::math::rem_euclid(a, -b), 3.0);
    /// assert_eq!(f32::math::rem_euclid(-a, -b), 1.0);
    /// // limitation due to round-off error
    /// assert!(f32::math::rem_euclid(-f32::EPSILON, 3.0) != 0.0);
    /// ```
    ///
    /// _这个独立函数只用于测试。
    /// 它将来会作为一个固有方法（类型自己带的方法）稳定下来，成为正式功能。_
    ///
    /// [`f32::rem_euclid`]: ../../../std/primitive.f32.html#method.rem_euclid
    #[inline]
    #[doc(alias = "modulo", alias = "mod")]
    #[unstable(feature = "core_float_math", issue = "137578")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn rem_euclid(x: f32, rhs: f32) -> f32 {
        let r = x % rhs;
        if r < 0.0 { r + rhs.abs() } else { r }
    }

    /// `powi` 在 `core` 中的实验性版本。详情请看 [`f32::powi`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(core_float_math)]
    ///
    /// use core::f32;
    ///
    /// let x = 2.0_f32;
    /// let abs_difference = (f32::math::powi(x, 2) - (x * x)).abs();
    /// assert!(abs_difference <= 1e-5);
    ///
    /// assert_eq!(f32::math::powi(f32::NAN, 0), 1.0);
    /// ```
    ///
    /// _这个独立函数只用于测试。
    /// 它将来会作为一个固有方法（类型自己带的方法）稳定下来，成为正式功能。_
    ///
    /// [`f32::powi`]: ../../../std/primitive.f32.html#method.powi
    #[inline]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "core_float_math", issue = "137578")]
    pub fn powi(x: f32, n: i32) -> f32 {
        intrinsics::powi(x, n)
    }

    /// `sqrt` 在 `core` 中的实验性版本。详情请看 [`f32::sqrt`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(core_float_math)]
    ///
    /// use core::f32;
    ///
    /// let positive = 4.0_f32;
    /// let negative = -4.0_f32;
    /// let negative_zero = -0.0_f32;
    ///
    /// assert_eq!(f32::math::sqrt(positive), 2.0);
    /// assert!(f32::math::sqrt(negative).is_nan());
    /// assert_eq!(f32::math::sqrt(negative_zero), negative_zero);
    /// ```
    ///
    /// _这个独立函数只用于测试。
    /// 它将来会作为一个固有方法（类型自己带的方法）稳定下来，成为正式功能。_
    ///
    /// [`f32::sqrt`]: ../../../std/primitive.f32.html#method.sqrt
    #[inline]
    #[doc(alias = "squareRoot")]
    #[unstable(feature = "core_float_math", issue = "137578")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn sqrt(x: f32) -> f32 {
        intrinsics::sqrt(x)
    }

    /// `abs_sub` 在 `core` 中的实验性版本。详情请看 [`f32::abs_sub`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(core_float_math)]
    ///
    /// use core::f32;
    ///
    /// let x = 3.0f32;
    /// let y = -3.0f32;
    ///
    /// let abs_difference_x = (f32::math::abs_sub(x, 1.0) - 2.0).abs();
    /// let abs_difference_y = (f32::math::abs_sub(y, 1.0) - 0.0).abs();
    ///
    /// assert!(abs_difference_x <= 1e-6);
    /// assert!(abs_difference_y <= 1e-6);
    /// ```
    ///
    /// _这个独立函数只用于测试。
    /// 它将来会作为一个固有方法（类型自己带的方法）稳定下来，成为正式功能。_
    ///
    /// [`f32::abs_sub`]: ../../../std/primitive.f32.html#method.abs_sub
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[deprecated(
        since = "1.10.0",
        note = "you probably meant `(self - other).abs()`: \
            this operation is `(self - other).max(0.0)` \
            except that `abs_sub` also propagates NaNs (also \
            known as `fdimf` in C). If you truly need the positive \
            difference, consider using that expression or the C function \
            `fdimf`, depending on how you wish to handle NaN (please consider \
            filing an issue describing your use-case too)."
    )]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn abs_sub(x: f32, other: f32) -> f32 {
        libm::fdimf(x, other)
    }

    /// `cbrt` 在 `core` 中的实验性版本。详情请看 [`f32::cbrt`]。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的（每次不一定相同）。也就是说，它会随平台、Rust 版本而变化，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应 Unix 和 Windows 上 libc 里的 `cbrtf`。
    /// 注意，将来这可能会改变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(core_float_math)]
    ///
    /// use core::f32;
    ///
    /// let x = 8.0f32;
    ///
    /// // x^(1/3) - 2 == 0
    /// let abs_difference = (f32::math::cbrt(x) - 2.0).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    ///
    /// _这个独立函数只用于测试。
    /// 它将来会作为一个固有方法（类型自己带的方法）稳定下来，成为正式功能。_
    ///
    /// [`f32::cbrt`]: ../../../std/primitive.f32.html#method.cbrt
    #[inline]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "core_float_math", issue = "137578")]
    pub fn cbrt(x: f32) -> f32 {
        libm::cbrtf(x)
    }
}
