//! `f16` 半精度浮点类型（用 16 个二进制位表示带小数的数）的常量。
//!
//! *[另请参阅 `f16` 基本类型][f16]。*
//!
//! 在数学上有重要意义的数，都放在 `consts` 子模块里。
//!
//! 对于直接定义在本模块里的常量
//! （它们和定义在 `consts` 子模块里的常量不是一回事），
//! 新代码应该改用关联常量（直接属于类型本身的常量），它们直接定义在
//! `f16` 类型上。

#![unstable(feature = "f16", issue = "116909")]
#![expect(clippy::approx_constant, reason = "this module defines f16 constants")]

use crate::convert::{FloatToFloat, FloatToInt};
use crate::num::FpCategory;
use crate::num::float_macros::float_impl;
#[cfg(not(test))]
use crate::num::imp::libm;
use crate::panic::const_assert;
use crate::{intrinsics, mem};

/// 常用的数学常量。
#[unstable(feature = "f16", issue = "116909")]
#[rustc_diagnostic_item = "f16_consts_mod"]
pub mod consts {
    // FIXME: replace with mathematical constants from cmath.

    /// 阿基米德常数（π）
    #[unstable(feature = "f16", issue = "116909")]
    pub const PI: f16 = 3.14159265358979323846264338327950288_f16;

    /// 全圆常数（τ）
    ///
    /// 等于 2π。
    #[unstable(feature = "f16", issue = "116909")]
    pub const TAU: f16 = 6.28318530717958647692528676655900577_f16;

    /// 黄金分割比（φ）
    #[doc(alias = "phi")]
    #[unstable(feature = "f16", issue = "116909")]
    pub const GOLDEN_RATIO: f16 = 1.618033988749894848204586834365638118_f16;

    /// 欧拉-马歇罗尼常数（γ）
    #[unstable(feature = "f16", issue = "116909")]
    pub const EULER_GAMMA: f16 = 0.577215664901532860606512090082402431_f16;

    /// π/2
    #[unstable(feature = "f16", issue = "116909")]
    pub const FRAC_PI_2: f16 = 1.57079632679489661923132169163975144_f16;

    /// π/3
    #[unstable(feature = "f16", issue = "116909")]
    pub const FRAC_PI_3: f16 = 1.04719755119659774615421446109316763_f16;

    /// π/4
    #[unstable(feature = "f16", issue = "116909")]
    pub const FRAC_PI_4: f16 = 0.785398163397448309615660845819875721_f16;

    /// π/6
    #[unstable(feature = "f16", issue = "116909")]
    pub const FRAC_PI_6: f16 = 0.52359877559829887307710723054658381_f16;

    /// π/8
    #[unstable(feature = "f16", issue = "116909")]
    pub const FRAC_PI_8: f16 = 0.39269908169872415480783042290993786_f16;

    /// 1/π
    #[unstable(feature = "f16", issue = "116909")]
    pub const FRAC_1_PI: f16 = 0.318309886183790671537767526745028724_f16;

    /// 1/sqrt(π)
    #[unstable(feature = "f16", issue = "116909")]
    // Also, #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const FRAC_1_SQRT_PI: f16 = 0.564189583547756286948079451560772586_f16;

    /// 1/sqrt(2π)
    #[doc(alias = "FRAC_1_SQRT_TAU")]
    #[unstable(feature = "f16", issue = "116909")]
    // Also, #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const FRAC_1_SQRT_2PI: f16 = 0.398942280401432677939946059934381868_f16;

    /// 2/π
    #[unstable(feature = "f16", issue = "116909")]
    pub const FRAC_2_PI: f16 = 0.636619772367581343075535053490057448_f16;

    /// 2/sqrt(π)
    #[unstable(feature = "f16", issue = "116909")]
    pub const FRAC_2_SQRT_PI: f16 = 1.12837916709551257389615890312154517_f16;

    /// sqrt(2)
    #[unstable(feature = "f16", issue = "116909")]
    pub const SQRT_2: f16 = 1.41421356237309504880168872420969808_f16;

    /// 1/sqrt(2)
    #[unstable(feature = "f16", issue = "116909")]
    pub const FRAC_1_SQRT_2: f16 = 0.707106781186547524400844362104849039_f16;

    /// sqrt(3)
    #[unstable(feature = "f16", issue = "116909")]
    // Also, #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const SQRT_3: f16 = 1.732050807568877293527446341505872367_f16;

    /// 1/sqrt(3)
    #[unstable(feature = "f16", issue = "116909")]
    // Also, #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const FRAC_1_SQRT_3: f16 = 0.577350269189625764509148780501957456_f16;

    /// sqrt(5)
    #[unstable(feature = "more_float_constants", issue = "146939")]
    // Also, #[unstable(feature = "f16", issue = "116909")]
    pub const SQRT_5: f16 = 2.23606797749978969640917366873127623_f16;

    /// 1/sqrt(5)
    #[unstable(feature = "more_float_constants", issue = "146939")]
    // Also, #[unstable(feature = "f16", issue = "116909")]
    pub const FRAC_1_SQRT_5: f16 = 0.44721359549995793928183473374625524_f16;

    /// 欧拉数（e）
    #[unstable(feature = "f16", issue = "116909")]
    pub const E: f16 = 2.71828182845904523536028747135266250_f16;

    /// log<sub>2</sub>(10)
    #[unstable(feature = "f16", issue = "116909")]
    pub const LOG2_10: f16 = 3.32192809488736234787031942948939018_f16;

    /// log<sub>2</sub>(e)
    #[unstable(feature = "f16", issue = "116909")]
    pub const LOG2_E: f16 = 1.44269504088896340735992468100189214_f16;

    /// log<sub>10</sub>(2)
    #[unstable(feature = "f16", issue = "116909")]
    pub const LOG10_2: f16 = 0.301029995663981195213738894724493027_f16;

    /// log<sub>10</sub>(e)
    #[unstable(feature = "f16", issue = "116909")]
    pub const LOG10_E: f16 = 0.434294481903251827651128918916605082_f16;

    /// ln(2)
    #[unstable(feature = "f16", issue = "116909")]
    pub const LN_2: f16 = 0.693147180559945309417232121458176568_f16;

    /// ln(10)
    #[unstable(feature = "f16", issue = "116909")]
    pub const LN_10: f16 = 2.30258509299404568401799145468436421_f16;
}

#[doc(test(attr(
    feature(cfg_target_has_reliable_f16_f128),
    allow(internal_features, unused_features)
)))]
impl f16 {
    float_impl! {
        Self = f16,
        Bits = u16,
        SignedBits = i16,
        BITS = 16,
        MANTISSA_DIGITS = 11,
        DIGITS = 3,
        EPSILON = 9.7656e-4_f16,
        MIN = -6.5504e+4_f16,
        MIN_POSITIVE = 6.1035e-5_f16,
        MAX = 6.5504e+4_f16,
        MIN_EXP = -13,
        MAX_EXP = 16,
        MIN_10_EXP = -4,
        MAX_10_EXP = 4,
        SIGN_MASK = 0x8000,
        EXPONENT_MASK = 0x7c00,
        MANTISSA_MASK = 0x03ff,
        exponent_bias = 15,
        assoc_int_consts = #[unstable(feature = "f16", issue = "116909")],
        float_bits_const = #[unstable(feature = "f16", issue = "116909")],
        feature = f16,
        has_reliable_cfg = target_has_reliable_f16,
        has_reliable_math_cfg = target_has_reliable_f16_math,
    }

    /// 如果这个值是 NaN（非数字），就返回 `true`。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let nan = f16::NAN;
    /// let f = 7.0_f16;
    ///
    /// assert!(nan.is_nan());
    /// assert!(!f.is_nan());
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f16", issue = "116909")]
    #[allow(clippy::eq_op)] // > if you intended to check if the operand is NaN, use `.is_nan()` instead :)
    pub const fn is_nan(self) -> bool {
        self != self
    }

    /// 如果这个值是正无穷大或负无穷大，就返回 `true`，
    /// 否则返回 `false`。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let f = 7.0f16;
    /// let inf = f16::INFINITY;
    /// let neg_inf = f16::NEG_INFINITY;
    /// let nan = f16::NAN;
    ///
    /// assert!(!f.is_infinite());
    /// assert!(!nan.is_infinite());
    ///
    /// assert!(inf.is_infinite());
    /// assert!(neg_inf.is_infinite());
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f16", issue = "116909")]
    pub const fn is_infinite(self) -> bool {
        (self == f16::INFINITY) | (self == f16::NEG_INFINITY)
    }

    /// 如果这个数既不是无穷大，也不是 NaN（非数字），就返回 `true`。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let f = 7.0f16;
    /// let inf: f16 = f16::INFINITY;
    /// let neg_inf: f16 = f16::NEG_INFINITY;
    /// let nan: f16 = f16::NAN;
    ///
    /// assert!(f.is_finite());
    ///
    /// assert!(!nan.is_finite());
    /// assert!(!inf.is_finite());
    /// assert!(!neg_inf.is_finite());
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    pub const fn is_finite(self) -> bool {
        // There's no need to handle NaN separately: if self is NaN,
        // the comparison is not true, exactly as desired.
        self.abs() < Self::INFINITY
    }

    /// 如果这个数是[次正规数][subnormal]（subnormal，绝对值比最小的正规数还小、精度会降低的数），就返回 `true`。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let min = f16::MIN_POSITIVE; // 6.1035e-5
    /// let max = f16::MAX;
    /// let lower_than_min = 1.0e-7_f16;
    /// let zero = 0.0_f16;
    ///
    /// assert!(!min.is_subnormal());
    /// assert!(!max.is_subnormal());
    ///
    /// assert!(!zero.is_subnormal());
    /// assert!(!f16::NAN.is_subnormal());
    /// assert!(!f16::INFINITY.is_subnormal());
    /// // Values between `0` and `min` are Subnormal.
    /// assert!(lower_than_min.is_subnormal());
    /// # }
    /// ```
    /// [subnormal]: https://en.wikipedia.org/wiki/Denormal_number
    #[inline]
    #[must_use]
    #[unstable(feature = "f16", issue = "116909")]
    pub const fn is_subnormal(self) -> bool {
        matches!(self.classify(), FpCategory::Subnormal)
    }

    /// 如果这个数既不是零、无穷大、[次正规数][subnormal]，也不是 NaN（非数字），就返回 `true`。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let min = f16::MIN_POSITIVE; // 6.1035e-5
    /// let max = f16::MAX;
    /// let lower_than_min = 1.0e-7_f16;
    /// let zero = 0.0_f16;
    ///
    /// assert!(min.is_normal());
    /// assert!(max.is_normal());
    ///
    /// assert!(!zero.is_normal());
    /// assert!(!f16::NAN.is_normal());
    /// assert!(!f16::INFINITY.is_normal());
    /// // Values between `0` and `min` are Subnormal.
    /// assert!(!lower_than_min.is_normal());
    /// # }
    /// ```
    /// [subnormal]: https://en.wikipedia.org/wiki/Denormal_number
    #[inline]
    #[must_use]
    #[unstable(feature = "f16", issue = "116909")]
    pub const fn is_normal(self) -> bool {
        matches!(self.classify(), FpCategory::Normal)
    }

    /// 返回这个数的浮点类别。如果你只想检验其中某一种性质，
    /// 那么通常改用专门的判断函数（predicate，也就是只返回真或假的函数）
    /// 会更快。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// use std::num::FpCategory;
    ///
    /// let num = 12.4_f16;
    /// let inf = f16::INFINITY;
    ///
    /// assert_eq!(num.classify(), FpCategory::Normal);
    /// assert_eq!(inf.classify(), FpCategory::Infinite);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use]
    pub const fn classify(self) -> FpCategory {
        let b = self.to_bits();
        match (b & Self::MANTISSA_MASK, b & Self::EXPONENT_MASK) {
            (0, Self::EXPONENT_MASK) => FpCategory::Infinite,
            (_, Self::EXPONENT_MASK) => FpCategory::Nan,
            (0, 0) => FpCategory::Zero,
            (_, 0) => FpCategory::Subnormal,
            _ => FpCategory::Normal,
        }
    }

    /// 如果 `self` 的符号为正，就返回 `true`，其中包括 `+0.0`、符号位（表示正负的那一位）为正的 NaN（非数字）
    /// 以及正无穷大。
    ///
    /// 请注意，IEEE 754 并没有规定 NaN 的符号位有什么含义；另外，Rust 也不保证 NaN 的位模式
    /// （bit pattern，即这个数在内存里的二进制样子）
    /// 在算术运算过程中保持不变，所以对 NaN 调用 `is_sign_positive`
    /// 可能得到意料之外或者不可移植（换到别的平台上结果可能不同）的结果。更多信息请看 [关于 NaN
    /// 位模式的规定](f32#nan-bit-patterns)。如果你需要完全可移植的行为，请改用 `self.signum() == 1.0`，
    /// 它对所有 NaN 都会得到 `false`。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let f = 7.0_f16;
    /// let g = -7.0_f16;
    ///
    /// assert!(f.is_sign_positive());
    /// assert!(!g.is_sign_positive());
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f16", issue = "116909")]
    pub const fn is_sign_positive(self) -> bool {
        !self.is_sign_negative()
    }

    /// 如果 `self` 的符号为负，就返回 `true`，其中包括 `-0.0`、符号位（表示正负的那一位）为负的 NaN（非数字）
    /// 以及负无穷大。
    ///
    /// 请注意，IEEE 754 并没有规定 NaN 的符号位有什么含义；另外，Rust 也不保证 NaN 的位模式
    /// （bit pattern，即这个数在内存里的二进制样子）
    /// 在算术运算中会保持不变；调用 `is_sign_negative` 检查
    /// NaN 时，可能得到意外或不兼容的平台结果。更多信息请看 [NaN 位模式的规范
    /// ](f32#nan-bit-patterns)。如果需要完全可移植的行为，请用 `self.signum() == -1.0`
    /// （对所有 NaN 都会得到 `false`）。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let f = 7.0_f16;
    /// let g = -7.0_f16;
    ///
    /// assert!(!f.is_sign_negative());
    /// assert!(g.is_sign_negative());
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f16", issue = "116909")]
    pub const fn is_sign_negative(self) -> bool {
        // IEEE754 says: isSignMinus(x) is true if and only if x has negative sign. isSignMinus
        // applies to zeros and NaNs as well.
        // SAFETY: This is just transmuting to get the sign bit, it's fine.
        (self.to_bits() & (1 << 15)) != 0
    }

    /// 返回比 `self` 大的最小数。
    ///
    /// 设 `TINY` 是能表示的最小正 `f16`。那么：
    ///  - 如果 `self.is_nan()`，则返回 `self`；
    ///  - 如果 `self` 是 [`NEG_INFINITY`]，则返回 [`MIN`]；
    ///  - 如果 `self` 是 `-TINY`，则返回 -0.0；
    ///  - 如果 `self` 是 -0.0 或 +0.0，则返回 `TINY`；
    ///  - 如果 `self` 是 [`MAX`] 或 [`INFINITY`]，则返回 [`INFINITY`]；
    ///  - 其他情况下，返回比 `self` 大的唯一最小值。
    ///
    /// 对所有非 NaN 的 `x`，恒等式 `x.next_up() == -(-x).next_down()` 都成立。如果 `x`
    /// 是有限数，`x == x.next_up().next_down()` 也成立。
    ///
    /// ```rust
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// // f16::EPSILON is the difference between 1.0 and the next number up.
    /// assert_eq!(1.0f16.next_up(), 1.0 + f16::EPSILON);
    /// // But not for most numbers.
    /// assert!(0.1f16.next_up() < 0.1 + f16::EPSILON);
    /// assert_eq!(4356f16.next_up(), 4360.0);
    /// # }
    /// ```
    ///
    /// 此操作对应 IEEE-754 的 `nextUp`。
    ///
    /// [`NEG_INFINITY`]: Self::NEG_INFINITY
    /// [`INFINITY`]: Self::INFINITY
    /// [`MIN`]: Self::MIN
    /// [`MAX`]: Self::MAX
    #[inline]
    #[doc(alias = "nextUp")]
    #[unstable(feature = "f16", issue = "116909")]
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

    /// 返回比 `self` 小的最大数。
    ///
    /// 设 `TINY` 是能表示的最小正 `f16`。那么：
    ///  - 如果 `self.is_nan()`，则返回 `self`；
    ///  - 如果 `self` 是 [`INFINITY`]，则返回 [`MAX`]；
    ///  - 如果 `self` 是 `TINY`，则返回 0.0；
    ///  - 如果 `self` 是 -0.0 或 +0.0，则返回 `-TINY`；
    ///  - 如果 `self` 是 [`MIN`] 或 [`NEG_INFINITY`]，则返回 [`NEG_INFINITY`]；
    ///  - 其他情况下，返回比 `self` 小的唯一最大值。
    ///
    /// 对所有非 NaN 的 `x`，恒等式 `x.next_down() == -(-x).next_up()` 都成立。如果 `x`
    /// 是有限数，`x == x.next_down().next_up()` 也成立。
    ///
    /// ```rust
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let x = 1.0f16;
    /// // Clamp value into range [0, 1).
    /// let clamped = x.clamp(0.0, 1.0f16.next_down());
    /// assert!(clamped < 1.0);
    /// assert_eq!(clamped.next_up(), 1.0);
    /// # }
    /// ```
    ///
    /// 此操作对应 IEEE-754 的 `nextDown`。
    ///
    /// [`NEG_INFINITY`]: Self::NEG_INFINITY
    /// [`INFINITY`]: Self::INFINITY
    /// [`MIN`]: Self::MIN
    /// [`MAX`]: Self::MAX
    #[inline]
    #[doc(alias = "nextDown")]
    #[unstable(feature = "f16", issue = "116909")]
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

    /// 求一个数的倒数（用 1 除以这个数），也就是 `1/x`。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let x = 2.0_f16;
    /// let abs_difference = (x.recip() - (1.0 / x)).abs();
    ///
    /// assert!(abs_difference <= f16::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn recip(self) -> Self {
        1.0 / self
    }

    /// 把弧度（角度的一种单位）转换为度。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 此函数的精度不确定，也就是说，它会因平台和
    /// Rust 版本而异，甚至在同一次运行中，两次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let angle = std::f16::consts::PI;
    ///
    /// let abs_difference = (angle.to_degrees() - 180.0).abs();
    /// assert!(abs_difference <= 0.5);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn to_degrees(self) -> Self {
        // Use a literal to avoid double rounding, consts::PI is already rounded,
        // and dividing would round again.
        const PIS_IN_180: f16 = 57.2957795130823208767981548141051703_f16;
        self * PIS_IN_180
    }

    /// 把度转换为弧度。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 此函数的精度不确定，也就是说，它会因平台和
    /// Rust 版本而异，甚至在同一次运行中，两次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let angle = 180.0f16;
    ///
    /// let abs_difference = (angle.to_radians() - std::f16::consts::PI).abs();
    ///
    /// assert!(abs_difference <= 0.01);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn to_radians(self) -> f16 {
        // Use a literal to avoid double rounding, consts::PI is already rounded,
        // and dividing would round again.
        const RADS_PER_DEG: f16 = 0.017453292519943295769236907684886_f16;
        self * RADS_PER_DEG
    }

    /// 返回两个数中的较大值，并忽略 NaN。
    ///
    /// 如果恰好一个参数是 NaN（静默 NaN 或信号 NaN），就返回另一个参数。
    /// 如果两个参数都是 NaN，返回值也是 NaN；它的位模式会按
    /// 通常的[算术运算规则](f32#nan-bit-patterns)选出。如果两个输入
    /// 比较相等（例如 `+0.0` 和 `-0.0`），则会以不确定的方式
    /// 返回其中一个。
    ///
    /// NaN 的处理遵循 IEEE 754-2019 对 `maximumNumber` 的规定：所有
    /// NaN 都按相同方式处理，以确保运算满足结合律（先算哪一对都不影响结果）。带符号零的处理
    /// 遵循 IEEE 754-2008 对 `maxNum` 的规定。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let x = 1.0f16;
    /// let y = 2.0f16;
    ///
    /// assert_eq!(x.max(y), y);
    /// assert_eq!(x.max(f16::NAN), x);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[must_use = "this returns the result of the comparison, without modifying either input"]
    pub const fn max(self, other: f16) -> f16 {
        intrinsics::maximum_number_nsz(self, other)
    }

    /// 返回两个数中的较小值，并忽略 NaN。
    ///
    /// 如果恰好一个参数是 NaN（静默 NaN 或信号 NaN），就返回另一个参数。
    /// 如果两个参数都是 NaN，返回值也是 NaN；它的位模式会按
    /// 通常的[算术运算规则](f32#nan-bit-patterns)选出。如果两个输入
    /// 比较相等（例如 `+0.0` 和 `-0.0`），则会以不确定的方式
    /// 返回其中一个。
    ///
    /// NaN 的处理遵循 IEEE 754-2019 对 `minimumNumber` 的规定：所有
    /// NaN 都按相同方式处理，以确保运算满足结合律（先算哪一对都不影响结果）。带符号零的处理
    /// 遵循 IEEE 754-2008 对 `minNum` 的规定。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let x = 1.0f16;
    /// let y = 2.0f16;
    ///
    /// assert_eq!(x.min(y), x);
    /// assert_eq!(x.min(f16::NAN), x);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[must_use = "this returns the result of the comparison, without modifying either input"]
    pub const fn min(self, other: f16) -> f16 {
        intrinsics::minimum_number_nsz(self, other)
    }

    /// 返回两个数中的较大值，并传播 NaN。
    ///
    /// 如果至少一个参数是 NaN，返回值就是 NaN；它的位模式
    /// 会按通常的[算术运算规则](f32#nan-bit-patterns)选出。此外，
    /// `-0.0` 被视为小于 `+0.0`，因此对于
    /// 非 NaN 输入，此函数的结果完全确定。
    ///
    /// 这与 [`f16::max`] 不同：只有两个参数都是 NaN 时它才返回 NaN，
    /// 而且它不一定会把 `-0.0` 排在 `+0.0` 前面。
    ///
    /// 此函数遵循 IEEE 754-2019 对 `maximum` 的规定。
    ///
    /// ```
    /// #![feature(f16)]
    /// #![feature(float_minimum_maximum)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let x = 1.0f16;
    /// let y = 2.0f16;
    ///
    /// assert_eq!(x.maximum(y), y);
    /// assert!(x.maximum(f16::NAN).is_nan());
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    // #[unstable(feature = "float_minimum_maximum", issue = "91079")]
    #[must_use = "this returns the result of the comparison, without modifying either input"]
    pub const fn maximum(self, other: f16) -> f16 {
        intrinsics::maximum(self, other)
    }

    /// 返回两个数中的较小值，并传播 NaN。
    ///
    /// 如果至少一个参数是 NaN，返回值就是 NaN；它的位模式
    /// 会按通常的[算术运算规则](f32#nan-bit-patterns)选出。此外，
    /// `-0.0` 被视为小于 `+0.0`，因此对于
    /// 非 NaN 输入，此函数的结果完全确定。
    ///
    /// 这与 [`f16::min`] 不同：只有两个参数都是 NaN 时它才返回 NaN，
    /// 而且它不一定会把 `-0.0` 排在 `+0.0` 前面。
    ///
    /// 此函数遵循 IEEE 754-2019 对 `minimum` 的规定。
    ///
    /// ```
    /// #![feature(f16)]
    /// #![feature(float_minimum_maximum)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let x = 1.0f16;
    /// let y = 2.0f16;
    ///
    /// assert_eq!(x.minimum(y), x);
    /// assert!(x.minimum(f16::NAN).is_nan());
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    // #[unstable(feature = "float_minimum_maximum", issue = "91079")]
    #[must_use = "this returns the result of the comparison, without modifying either input"]
    pub const fn minimum(self, other: f16) -> f16 {
        intrinsics::minimum(self, other)
    }

    /// 计算 `self` 和 `rhs` 的中点（平均值）。
    ///
    /// 如果任一参数是 NaN，或参数中同时有
    /// +inf 和 -inf，此函数会返回 NaN。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// assert_eq!(1f16.midpoint(4.0), 2.5);
    /// assert_eq!((-5.5f16).midpoint(8.0), 1.25);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "average")]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    pub const fn midpoint(self, other: f16) -> f16 {
        let (a, b) = (self, other);
        let s = a + b;
        if s.is_finite() { s * 0.5 } else { a * 0.5 + b * 0.5 }
    }

    /// 向零舍入，然后转换为任意基本整数类型，
    /// 前提是该值有限，且能用该类型表示。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let value = 4.6_f16;
    /// let rounded = unsafe { value.to_int_unchecked::<u16>() };
    /// assert_eq!(rounded, 4);
    ///
    /// let value = -128.9_f16;
    /// let rounded = unsafe { value.to_int_unchecked::<i8>() };
    /// assert_eq!(rounded, i8::MIN);
    /// # }
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 该值必须满足以下条件：
    ///
    /// * 不能是 `NaN`
    /// * 不能是无穷大
    /// * 去掉小数部分后，必须能用返回类型 `Int` 表示
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub unsafe fn to_int_unchecked<Int>(self) -> Int
    where
        Self: FloatToInt<Int>,
    {
        // SAFETY: the caller must uphold the safety contract for
        // `FloatToInt::to_int_unchecked`.
        unsafe { FloatToInt::<Int>::to_int_unchecked(self) }
    }

    /// 转换为目标浮点类型，并按 IEEE 754 的规则舍入。
    ///
    /// 这等同于 `self as Flt`。转换到更小的类型时，结果可能
    /// 变成无穷大。
    ///
    /// ```
    /// #![feature(float_conversions, f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let x = 1.5_f16;
    /// assert_eq!(x.cast::<f32>(), 1.5_f32);
    /// # }
    /// ```
    #[unstable(feature = "float_conversions", issue = "159913")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    #[inline]
    pub fn cast<Flt>(self) -> Flt
    where
        Self: FloatToFloat<Flt>,
    {
        FloatToFloat::<Flt>::cast(self)
    }

    /// 向零舍入，然后转换为任意基本整数类型；超出范围时取边界值，
    /// 并把 `NaN` 转换为零。
    ///
    /// 这等同于 `self as Int`。
    ///
    /// ```
    /// #![feature(float_conversions, f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// assert_eq!(4.6_f16.to_int_saturating::<u8>(), 4);
    /// assert_eq!(f16::NAN.to_int_saturating::<u8>(), 0);
    /// # }
    /// ```
    #[unstable(feature = "float_conversions", issue = "159913")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    #[inline]
    pub fn to_int_saturating<Int>(self) -> Int
    where
        Self: FloatToInt<Int>,
    {
        FloatToInt::<Int>::to_int_saturating(self)
    }

    /// 向零舍入，然后转换为任意基本整数类型；
    /// 如果该值是 `NaN`、无穷大，或者超出目标类型能表示的范围，则返回 `None`。
    ///
    /// ```
    /// #![feature(float_conversions, f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// assert_eq!(4.6_f16.to_int_checked::<u8>(), Some(4));
    /// assert_eq!(f16::NAN.to_int_checked::<u8>(), None);
    /// # }
    /// ```
    #[unstable(feature = "float_conversions", issue = "159913")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    #[inline]
    pub fn to_int_checked<Int>(self) -> Option<Int>
    where
        Self: FloatToInt<Int>,
    {
        FloatToInt::<Int>::to_int_checked(self)
    }

    /// 向零舍入，然后转换为任意基本整数类型。
    ///
    /// 这等同于 `self.to_int_checked().unwrap()`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果该值是 `NaN`、无穷大，或者超出目标类型能表示的范围，就会 panic（程序因出错而中断）。
    ///
    /// ```
    /// #![feature(float_conversions, f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// assert_eq!(4.6_f16.to_int_strict::<u8>(), 4);
    /// # }
    /// ```
    #[unstable(feature = "float_conversions", issue = "159913")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    #[inline]
    #[track_caller]
    pub fn to_int_strict<Int>(self) -> Int
    where
        Self: FloatToInt<Int>,
    {
        self.to_int_checked::<Int>()
            .expect("the value cannot be represented in the target integer type")
    }

    /// 按位重解释（直接把内存里的二进制位当作另一种类型来看，不做数值转换）为 `u16`。
    ///
    /// 目前在所有平台上，它都和 `transmute::<f16, u16>(self)` 完全一样。
    ///
    /// 关于这个操作的可移植性（换到别的机器上还能不能正常工作），请参见 [`from_bits`](#method.from_bits) 中的讨论；
    /// 其实这方面几乎没有任何问题。
    ///
    /// 注意，这个函数和 `as` 转换不一样：后者试图保留的是
    /// *数值*，而不是二进制位。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// assert_ne!((1f16).to_bits(), 1f16 as u16); // to_bits() is not casting!
    /// assert_eq!((12.5f16).to_bits(), 0x4a40);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    #[allow(unnecessary_transmutes)]
    pub const fn to_bits(self) -> u16 {
        // SAFETY: `u16` is a plain old datatype so we can always transmute to it.
        unsafe { mem::transmute(self) }
    }

    /// 把 `u16` 按位重解释（直接把内存里的二进制位当作另一种类型来看，不做数值转换）为本类型。
    ///
    /// 目前在所有平台上，它都和 `transmute::<u16, f16>(v)` 完全一样。
    /// 事实证明，这个操作的可移植性非常好，原因有两个：
    ///
    /// * 在所有受支持的平台上，浮点数和整数的字节序（endianness，多字节数据中各个字节的排列顺序）相同。
    /// * IEEE 754 非常精确地规定了浮点数的位布局（每个二进制位的含义和排列方式）。
    ///
    /// 不过有一点要注意：在 2008 版的 IEEE 754 之前，
    /// NaN 的信号位（signaling bit）该怎么解释，其实并没有规定。大多数平台
    /// （尤其是 x86 和 ARM）选择了最终在 2008 年写进标准的解释方式，
    /// 但有些平台（尤其是 MIPS）没有。结果就是，
    /// MIPS 上的信号 NaN（signaling NaN）在 x86 上全都是静默 NaN（quiet NaN），反过来也一样。
    ///
    /// 与其设法让“是不是信号 NaN”这一性质在各种平台上都保持不变，这个
    /// 实现更倾向于原样保留每一位。这意味着，
    /// 即使这个方法的结果通过网络从 x86 机器发到了 MIPS 机器上，
    /// NaN 里编码的任何附加数据（payload）也都会保留下来。
    ///
    /// 如果这个方法的结果只在生成它的同一种处理器架构（architecture，指 CPU 的类型）上处理，
    /// 那就没有可移植性方面的问题。
    ///
    /// 如果输入不是 NaN，那就没有可移植性方面的问题。
    ///
    /// 如果你不关心“是不是信号 NaN”（很可能你并不关心），那就没有
    /// 可移植性方面的问题。
    ///
    /// 注意，这个函数和 `as` 转换不一样：后者试图保留的是
    /// *数值*，而不是二进制位。
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let v = f16::from_bits(0x4a40);
    /// assert_eq!(v, 12.5);
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f16", issue = "116909")]
    #[allow(unnecessary_transmutes)]
    pub const fn from_bits(v: u16) -> Self {
        // It turns out the safety issues with sNaN were overblown! Hooray!
        // SAFETY: `u16` is a plain old datatype so we can always transmute from it.
        unsafe { mem::transmute(v) }
    }

    /// 把这个浮点数在内存中的表示以字节数组的形式返回，
    /// 采用大端（big-endian，高位字节排在前面）字节序，也就是网络字节序。
    ///
    /// 关于这个操作的可移植性，请参见 [`from_bits`](Self::from_bits) 中的讨论；
    /// 其实这方面几乎没有任何问题。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let bytes = 12.5f16.to_be_bytes();
    /// assert_eq!(bytes, [0x4a, 0x40]);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn to_be_bytes(self) -> [u8; 2] {
        self.to_bits().to_be_bytes()
    }

    /// 把这个浮点数在内存中的表示以字节数组的形式返回，
    /// 采用小端（little-endian，低位字节排在前面）字节序。
    ///
    /// 关于这个操作的可移植性，请参见 [`from_bits`](Self::from_bits) 中的讨论；
    /// 其实这方面几乎没有任何问题。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let bytes = 12.5f16.to_le_bytes();
    /// assert_eq!(bytes, [0x40, 0x4a]);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn to_le_bytes(self) -> [u8; 2] {
        self.to_bits().to_le_bytes()
    }

    /// 把这个浮点数在内存中的表示以字节数组的形式返回，
    /// 采用本机字节序（目标平台自己的字节排列顺序）。
    ///
    /// 由于这里用的是目标平台本机的字节序，想要可移植的代码
    /// 应该视情况改用 [`to_be_bytes`] 或 [`to_le_bytes`]。
    ///
    /// [`to_be_bytes`]: f16::to_be_bytes
    /// [`to_le_bytes`]: f16::to_le_bytes
    ///
    /// 关于这个操作的可移植性，请参见 [`from_bits`](Self::from_bits) 中的讨论；
    /// 其实这方面几乎没有任何问题。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let bytes = 12.5f16.to_ne_bytes();
    /// assert_eq!(
    ///     bytes,
    ///     if cfg!(target_endian = "big") {
    ///         [0x4a, 0x40]
    ///     } else {
    ///         [0x40, 0x4a]
    ///     }
    /// );
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn to_ne_bytes(self) -> [u8; 2] {
        self.to_bits().to_ne_bytes()
    }

    /// 根据一个以大端（big-endian，高位字节排在前面）字节序排列的字节数组表示，创建一个浮点数值。
    ///
    /// 关于这个操作的可移植性，请参见 [`from_bits`](Self::from_bits) 中的讨论；
    /// 其实这方面几乎没有任何问题。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let value = f16::from_be_bytes([0x4a, 0x40]);
    /// assert_eq!(value, 12.5);
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f16", issue = "116909")]
    pub const fn from_be_bytes(bytes: [u8; 2]) -> Self {
        Self::from_bits(u16::from_be_bytes(bytes))
    }

    /// 根据一个以小端（little-endian，低位字节排在前面）字节序排列的字节数组表示，创建一个浮点数值。
    ///
    /// 关于这个操作的可移植性，请参见 [`from_bits`](Self::from_bits) 中的讨论；
    /// 其实这方面几乎没有任何问题。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let value = f16::from_le_bytes([0x40, 0x4a]);
    /// assert_eq!(value, 12.5);
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f16", issue = "116909")]
    pub const fn from_le_bytes(bytes: [u8; 2]) -> Self {
        Self::from_bits(u16::from_le_bytes(bytes))
    }

    /// 用字节数组的形式创建一个浮点数值，数组中的字节按本机字节序（这台机器保存多字节数据时用的排列顺序）排列。
    ///
    /// 由于这里用的是目标平台本机的字节序，想要可移植的代码
    /// 多半会想改用 [`from_be_bytes`] 或 [`from_le_bytes`]，
    /// 哪个合适就用哪个。
    ///
    /// [`from_be_bytes`]: f16::from_be_bytes
    /// [`from_le_bytes`]: f16::from_le_bytes
    ///
    /// 关于这个操作的可移植性，请参见 [`from_bits`](Self::from_bits) 中的讨论；
    /// 其实这方面几乎没有任何问题。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let value = f16::from_ne_bytes(if cfg!(target_endian = "big") {
    ///     [0x4a, 0x40]
    /// } else {
    ///     [0x40, 0x4a]
    /// });
    /// assert_eq!(value, 12.5);
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f16", issue = "116909")]
    pub const fn from_ne_bytes(bytes: [u8; 2]) -> Self {
        Self::from_bits(u16::from_ne_bytes(bytes))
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
    /// `f16` 的 [`PartialOrd`] 和 [`PartialEq`] 实现一致。举个例子，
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
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// struct GoodBoy {
    ///     name: &'static str,
    ///     weight: f16,
    /// }
    ///
    /// let mut bois = vec![
    ///     GoodBoy { name: "Pucci", weight: 0.1 },
    ///     GoodBoy { name: "Woofer", weight: 99.0 },
    ///     GoodBoy { name: "Yapper", weight: 10.0 },
    ///     GoodBoy { name: "Chonk", weight: f16::INFINITY },
    ///     GoodBoy { name: "Abs. Unit", weight: f16::NAN },
    ///     GoodBoy { name: "Floaty", weight: -5.0 },
    /// ];
    ///
    /// bois.sort_by(|a, b| a.weight.total_cmp(&b.weight));
    ///
    /// // `f16::NAN` could be positive or negative, which will affect the sort order.
    /// if f16::NAN.is_sign_negative() {
    ///     bois.into_iter().map(|b| b.weight)
    ///         .zip([f16::NAN, -5.0, 0.1, 10.0, 99.0, f16::INFINITY].iter())
    ///         .for_each(|(a, b)| assert_eq!(a.to_bits(), b.to_bits()))
    /// } else {
    ///     bois.into_iter().map(|b| b.weight)
    ///         .zip([-5.0, 0.1, 10.0, 99.0, f16::INFINITY, f16::NAN].iter())
    ///         .for_each(|(a, b)| assert_eq!(a.to_bits(), b.to_bits()))
    /// }
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    pub const fn total_cmp(&self, other: &Self) -> crate::cmp::Ordering {
        let mut left = self.to_bits() as i16;
        let mut right = other.to_bits() as i16;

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
        left ^= (((left >> 15) as u16) >> 1) as i16;
        right ^= (((right >> 15) as u16) >> 1) as i16;

        left.cmp(&right)
    }

    /// 把一个值限制在某个区间内，除非它是 NaN。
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
    /// 如果 `min > max`、`min` 是 NaN，或者 `max` 是 NaN，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// assert!((-3.0f16).clamp(-2.0, 1.0) == -2.0);
    /// assert!((0.0f16).clamp(-2.0, 1.0) == 0.0);
    /// assert!((2.0f16).clamp(-2.0, 1.0) == 1.0);
    /// assert!((f16::NAN).clamp(-2.0, 1.0).is_nan());
    ///
    /// // These always returns zero, but the sign (which is ignored by `==`) is non-deterministic.
    /// assert!((0.0f16).clamp(-0.0, -0.0) == 0.0);
    /// assert!((1.0f16).clamp(-0.0, 0.0) == 0.0);
    /// // This is definitely a negative zero.
    /// assert!((-1.0f16).clamp(-0.0, 1.0).is_sign_negative());
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[expect(clippy::neg_cmp_op_on_partial_ord, reason = "NaN is also invalid")]
    pub const fn clamp(mut self, min: f16, max: f16) -> f16 {
        const_assert!(
            min <= max,
            "min > max, or either was NaN",
            "min > max, or either was NaN. min = {min:?}, max = {max:?}",
            min: f16,
            max: f16,
        );

        if self < min {
            self = min;
        }
        if self > max {
            self = max;
        }
        self
    }

    /// 把这个数限制（clamp，也就是夹在某个范围之内）在一个以零为中心的对称范围里。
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
    /// #![feature(f16)]
    /// #![feature(clamp_magnitude)]
    /// # #[cfg(target_has_reliable_f16)] {
    /// assert_eq!(5.0f16.clamp_magnitude(3.0), 3.0);
    /// assert_eq!((-5.0f16).clamp_magnitude(3.0), -3.0);
    /// assert_eq!(2.0f16.clamp_magnitude(3.0), 2.0);
    /// assert_eq!((-2.0f16).clamp_magnitude(3.0), -2.0);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "clamp_magnitude", issue = "148519")]
    #[rustc_const_unstable(feature = "clamp_magnitude", issue = "148519")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[expect(clippy::neg_cmp_op_on_partial_ord, reason = "NaN is also invalid")]
    pub const fn clamp_magnitude(self, limit: f16) -> f16 {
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
    /// 不允许使用不包含结束值的范围（exclusive range）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 对于 `min..=max`，如果 `min > max`，或者任何一个边界是 NaN，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16, clamp_to)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    /// assert_eq!((-3.0f16).clamp_to(-2.0..=1.0), -2.0);
    /// assert_eq!(0.0f16.clamp_to(-2.0..=1.0), 0.0);
    /// assert_eq!(2.0f16.clamp_to(..=1.0), 1.0);
    /// assert_eq!(5.0f16.clamp_to(7.0..), 7.0);
    /// assert!(f16::NAN.clamp_to(1.0..=2.0).is_nan());
    /// # }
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
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let x = 3.5_f16;
    /// let y = -3.5_f16;
    ///
    /// assert_eq!(x.abs(), x);
    /// assert_eq!(y.abs(), -y);
    ///
    /// assert!(f16::NAN.abs().is_nan());
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn abs(self) -> Self {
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
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let f = 3.5_f16;
    ///
    /// assert_eq!(f.signum(), 1.0);
    /// assert_eq!(f16::NEG_INFINITY.signum(), -1.0);
    ///
    /// assert!(f16::NAN.signum().is_nan());
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn signum(self) -> f16 {
        if self.is_nan() { Self::NAN } else { 1.0_f16.copysign(self) }
    }

    /// 返回一个数，它由 `self` 的大小（绝对值）和
    /// `sign` 的符号组成。
    ///
    /// 如果 `self` 和 `sign` 的符号相同，结果就等于 `self`，否则等于 `-self`。
    /// 如果 `self` 是 NaN，那么会得到一个 NaN，它的附加数据（payload，NaN 里用来携带数据的那串二进制位）和 `self` 相同，符号位则取自 `sign`，并把它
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
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let f = 3.5_f16;
    ///
    /// assert_eq!(f.copysign(0.42), 3.5_f16);
    /// assert_eq!(f.copysign(-0.42), -3.5_f16);
    /// assert_eq!((-f).copysign(0.42), 3.5_f16);
    /// assert_eq!((-f).copysign(-0.42), -3.5_f16);
    ///
    /// assert!(f16::NAN.copysign(1.0).is_nan());
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn copysign(self, sign: f16) -> f16 {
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
    /// #![feature(f16)]
    /// #![feature(float_exponent_methods)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// assert_eq!(3.0_f16.scalbn(4), 48_f16); // = 3 * 2.powi(4) = 48
    /// assert_eq!(3.0_f16.scalbn(-1), 1.5_f16); // = 3 * 2.powi(-1) = 1.5
    ///
    /// assert_eq!(0.0_f16.scalbn(4), 0.0_f16);
    /// assert_eq!(4.0_f16.scalbn(0), 4.0_f16);
    ///
    /// assert_eq!(f16::INFINITY.scalbn(4), f16::INFINITY);
    /// assert_eq!(f16::NEG_INFINITY.scalbn(4), f16::NEG_INFINITY);
    ///
    /// assert!(f16::NAN.scalbn(4).is_nan());
    /// # }
    /// ```
    ///
    /// [`powi`]: ../std/primitive.f16.html#method.powi
    #[inline]
    #[doc(alias = "ldexp")]
    #[unstable(feature = "float_exponent_methods", issue = "163184")]
    #[rustc_const_unstable(feature = "float_exponent_methods", issue = "163184")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn scalbn(self, exponent: i32) -> f16 {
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
    /// #![feature(f16)]
    /// #![feature(float_exponent_methods)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// assert_eq!(8.0_f16.ilogb(), Some(3));
    /// assert_eq!((-8.0_f16).ilogb(), Some(3));
    ///
    /// assert_eq!(15.0_f16.ilogb(), Some(3));
    /// assert_eq!(16.0_f16.ilogb(), Some(4));
    ///
    /// assert_eq!(0.5_f16.ilogb(), Some(-1));
    ///
    /// assert_eq!(f16::INFINITY.ilogb(), Some(i32::MAX));
    /// assert_eq!(0.0_f16.ilogb(), Some(i32::MIN));
    /// assert_eq!(f16::NAN.ilogb(), None);
    /// # }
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
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[inline]
    pub const fn algebraic_add(self, rhs: f16) -> f16 {
        intrinsics::fadd_algebraic(self, rhs)
    }

    /// 浮点减法，允许按代数规则做优化。
    ///
    /// 更多信息请看[代数运算符](primitive@f32#algebraic-operators)。
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[inline]
    pub const fn algebraic_sub(self, rhs: f16) -> f16 {
        intrinsics::fsub_algebraic(self, rhs)
    }

    /// 浮点乘法，允许按代数规则做优化。
    ///
    /// 更多信息请看[代数运算符](primitive@f32#algebraic-operators)。
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[inline]
    pub const fn algebraic_mul(self, rhs: f16) -> f16 {
        intrinsics::fmul_algebraic(self, rhs)
    }

    /// 浮点除法，允许按代数规则做优化。
    ///
    /// 更多信息请看[代数运算符](primitive@f32#algebraic-operators)。
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[inline]
    pub const fn algebraic_div(self, rhs: f16) -> f16 {
        intrinsics::fdiv_algebraic(self, rhs)
    }

    /// 浮点取余（求余数）运算，允许按代数规则做优化。
    ///
    /// 更多信息请看[代数运算符](primitive@f32#algebraic-operators)。
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[inline]
    pub const fn algebraic_rem(self, rhs: f16) -> f16 {
        intrinsics::frem_algebraic(self, rhs)
    }

    /// 如果这个值不是 NaN，就返回 `self`，否则返回 `replacement`，
    /// 也就是当 `self` 是 NaN 时。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// #![feature(float_nan_to)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let n = f16::NAN;
    /// let x = 2.0f16;
    /// let y = f16::INFINITY;
    ///
    /// assert_eq!(n.nan_to(0.0f16), 0.0f16);
    /// assert_eq!(x.nan_to(0.0f16), 2.0f16);
    /// assert_eq!(y.nan_to(0.0f16), f16::INFINITY);
    /// # }
    /// ```
    #[must_use = "method returns a new float and does not mutate the original value"]
    #[unstable(feature = "float_nan_to", issue = "161248")]
    #[rustc_const_unstable(feature = "float_nan_to", issue = "161248")]
    #[inline]
    pub const fn nan_to(self, replacement: f16) -> f16 {
        if self.is_nan() { replacement } else { self }
    }
}

// Functions in this module fall into `core_float_math`
// #[unstable(feature = "core_float_math", issue = "137578")]
#[cfg(not(test))]
#[doc(test(attr(
    feature(cfg_target_has_reliable_f16_f128),
    expect(internal_features),
    allow(unused_features)
)))]
impl f16 {
    /// 返回小于或等于 `self` 的最大整数。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let f = 3.7_f16;
    /// let g = 3.0_f16;
    /// let h = -3.7_f16;
    ///
    /// assert_eq!(f.floor(), 3.0);
    /// assert_eq!(g.floor(), 3.0);
    /// assert_eq!(h.floor(), -4.0);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn floor(self) -> f16 {
        intrinsics::floor(self)
    }

    /// 返回大于或等于 `self` 的最小整数。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let f = 3.01_f16;
    /// let g = 4.0_f16;
    ///
    /// assert_eq!(f.ceil(), 4.0);
    /// assert_eq!(g.ceil(), 4.0);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "ceiling")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn ceil(self) -> f16 {
        intrinsics::ceil(self)
    }

    /// 返回离 `self` 最近的整数。如果一个数恰好落在两个整数
    /// 的正中间，就向远离 `0.0` 的方向舍入。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let f = 3.3_f16;
    /// let g = -3.3_f16;
    /// let h = -3.7_f16;
    /// let i = 3.5_f16;
    /// let j = 4.5_f16;
    ///
    /// assert_eq!(f.round(), 3.0);
    /// assert_eq!(g.round(), -3.0);
    /// assert_eq!(h.round(), -4.0);
    /// assert_eq!(i.round(), 4.0);
    /// assert_eq!(j.round(), 5.0);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn round(self) -> f16 {
        intrinsics::round(self)
    }

    /// 返回离一个数最近的整数。恰好落在两个整数正中间时，舍入到
    /// 末位数字是偶数的那个数。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let f = 3.3_f16;
    /// let g = -3.3_f16;
    /// let h = 3.5_f16;
    /// let i = 4.5_f16;
    ///
    /// assert_eq!(f.round_ties_even(), 3.0);
    /// assert_eq!(g.round_ties_even(), -3.0);
    /// assert_eq!(h.round_ties_even(), 4.0);
    /// assert_eq!(i.round_ties_even(), 4.0);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn round_ties_even(self) -> f16 {
        intrinsics::round_ties_even(self)
    }

    /// 返回 `self` 的整数部分。
    /// 这意味着，不是整数的数总是向零的方向截断。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let f = 3.7_f16;
    /// let g = 3.0_f16;
    /// let h = -3.7_f16;
    ///
    /// assert_eq!(f.trunc(), 3.0);
    /// assert_eq!(g.trunc(), 3.0);
    /// assert_eq!(h.trunc(), -3.0);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "truncate")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn trunc(self) -> f16 {
        intrinsics::trunc(self)
    }

    /// 返回 `self` 的小数部分。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let x = 3.6_f16;
    /// let y = -3.6_f16;
    /// let abs_difference_x = (x.fract() - 0.6).abs();
    /// let abs_difference_y = (y.fract() - (-0.6)).abs();
    ///
    /// assert!(abs_difference_x <= f16::EPSILON);
    /// assert!(abs_difference_y <= f16::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[rustc_const_unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn fract(self) -> f16 {
        self - self.trunc()
    }

    /// 融合乘加（fused multiply-add，把乘法和加法合成一步完成的运算）。计算 `(self * a) + b`，只产生一次舍入
    /// 误差，结果比非融合的乘加更准确。
    ///
    /// 使用 `mul_add` *可能*比非融合的乘加性能更好，前提是
    /// 目标架构有专门的 `fma` CPU 指令。不过，
    /// 这并不总是成立，而且在很大程度上取决于设计
    /// 算法时是否把特定的目标硬件考虑在内。
    ///
    /// # <a id="precision"></a>精度
    ///
    /// 保证这个操作的结果就是舍入后的
    /// 无限精度结果。IEEE 754 把它规定为
    /// `fusedMultiplyAdd`，并保证这一点不会改变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let m = 10.0_f16;
    /// let x = 4.0_f16;
    /// let b = 60.0_f16;
    ///
    /// assert_eq!(m.mul_add(x, b), 100.0);
    /// assert_eq!(m * x + b, 100.0);
    ///
    /// let one_plus_eps = 1.0_f16 + f16::EPSILON;
    /// let one_minus_eps = 1.0_f16 - f16::EPSILON;
    /// let minus_one = -1.0_f16;
    ///
    /// // The exact result (1 + eps) * (1 - eps) = 1 - eps * eps.
    /// assert_eq!(one_plus_eps.mul_add(one_minus_eps, minus_one), -f16::EPSILON * f16::EPSILON);
    /// // Different rounding with the non-fused multiply and add.
    /// assert_eq!(one_plus_eps * one_minus_eps + minus_one, 0.0);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[doc(alias = "fmaf16", alias = "fusedMultiplyAdd")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn mul_add(self, a: f16, b: f16) -> f16 {
        intrinsics::fma(self, a, b)
    }

    /// 计算 `(self * a) + b`，但舍入方式（怎么把结果取成近似值）并不确定。
    ///
    /// 这个操作和 [`mul_add`](Self::mul_add) 类似，但中间
    /// 结果可能会按不同的方式舍入，具体取决于实现。
    /// 这个操作要么作为一条融合乘加
    /// 指令来执行，要么作为分开的一条乘法指令和一条加法指令来执行。
    ///
    /// 具体用哪一种，既没有明确规定，也不确定（不是每次都一样）：
    /// 它可能随目标平台、优化级别和周围的代码而变化；而且，
    /// 即使两次调用这个操作时输入完全相同，
    /// 得到的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// #![feature(float_mul_add_relaxed)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// // When the fused and unfused operations round differently, either
    /// // result may be returned:
    /// // - -7.03e-6 is the fused result (one rounding)
    /// // - -7.6e-6 is the unfused result (two roundings)
    /// let r = 0.1_f16.mul_add_relaxed(0.1_f16, -0.01_f16);
    /// assert!(r == -7.03e-6 || r == -7.6e-6);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[doc(alias = "fmuladd")]
    #[unstable(feature = "float_mul_add_relaxed", issue = "151770")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn mul_add_relaxed(self, a: f16, b: f16) -> f16 {
        intrinsics::fmuladd(self, a, b)
    }

    /// 计算欧几里得除法（Euclidean division，余数总为非负数的除法），它是与 `rem_euclid` 配套的方法。
    ///
    /// 它计算出整数 `n`，使得
    /// `self = n * rhs + self.rem_euclid(rhs)`。
    /// 换句话说，结果就是把 `self / rhs` 舍入后得到的整数 `n`，
    /// 并且满足 `self >= n * rhs`。
    ///
    /// # <a id="precision"></a>精度
    ///
    /// 保证这个操作的结果就是舍入后的
    /// 无限精度结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let a: f16 = 7.0;
    /// let b = 4.0;
    /// assert_eq!(a.div_euclid(b), 1.0); // 7.0 > 4.0 * 1.0
    /// assert_eq!((-a).div_euclid(b), -2.0); // -7.0 >= 4.0 * -2.0
    /// assert_eq!(a.div_euclid(-b), -1.0); // 7.0 >= -4.0 * -1.0
    /// assert_eq!((-a).div_euclid(-b), 2.0); // -7.0 >= -4.0 * 2.0
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn div_euclid(self, rhs: f16) -> f16 {
        let q = (self / rhs).trunc();
        if self % rhs < 0.0 {
            return if rhs > 0.0 { q - 1.0 } else { q + 1.0 };
        }
        q
    }

    /// 计算 `self` 除以
    /// `rhs` 时最小的非负余数。
    ///
    /// 具体来说，返回值 `r` 在大多数情况下满足 `0.0 <= r < rhs.abs()`。
    /// 然而，由于浮点数的舍入误差，
    /// 可能会得到 `r == rhs.abs()` 的结果，这不符合数学上的定义，条件是
    /// `self` 的绝对值远小于 `rhs.abs()`，并且 `self < 0.0`。
    /// 这个结果并不在该函数的值域（codomain，函数所有可能取到的输出值）之内，但它是
    /// 实数中最接近的浮点数，因此满足下面的
    /// 性质 `self == self.div_euclid(rhs) * rhs + self.rem_euclid(rhs)`，
    /// 只不过是近似成立。
    ///
    /// # <a id="precision"></a>精度
    ///
    /// 保证这个操作的结果就是舍入后的
    /// 无限精度结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let a: f16 = 7.0;
    /// let b = 4.0;
    /// assert_eq!(a.rem_euclid(b), 3.0);
    /// assert_eq!((-a).rem_euclid(b), 1.0);
    /// assert_eq!(a.rem_euclid(-b), 3.0);
    /// assert_eq!((-a).rem_euclid(-b), 1.0);
    /// // limitation due to round-off error
    /// assert!((-f16::EPSILON).rem_euclid(3.0) != 0.0);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[doc(alias = "modulo", alias = "mod")]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn rem_euclid(self, rhs: f16) -> f16 {
        let r = self % rhs;
        if r < 0.0 { r + rhs.abs() } else { r }
    }

    /// 求一个数的整数次幂。
    ///
    /// 用这个函数通常比用 `powf` 更快。
    /// 它的舍入操作顺序可能和 `powf` 不同，
    /// 所以不保证两者的结果一致。
    ///
    /// 请注意，这个函数很特别：输入是 NaN 时，它也可能返回不是 NaN 的结果。比如
    /// `f16::powi(f16::NAN, 0)` 会返回 `1.0`。不过，如果某个输入是*信号*
    /// NaN（signaling，会发出信号的 NaN），那么结果并不确定：可能得到 NaN，也可能得到
    /// 对应的静默 NaN（quiet NaN）会得到的结果。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 此函数的精度不确定，也就是说，它会因平台和
    /// Rust 版本而异，甚至在同一次运行中，两次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = 2.0_f16;
    /// let abs_difference = (x.powi(2) - (x * x)).abs();
    /// assert!(abs_difference <= 0.1);
    ///
    /// assert_eq!(f16::powi(f16::NAN, 0), 1.0);
    /// assert_eq!(f16::powi(0.0, 0), 1.0);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn powi(self, n: i32) -> f16 {
        intrinsics::powi(self, n)
    }

    /// 返回一个数的平方根。
    ///
    /// 如果 `self` 是 `-0.0` 以外的负数，则返回 NaN。
    ///
    /// # <a id="precision"></a>精度
    ///
    /// 此操作的结果保证是把无限精度的计算结果
    /// 舍入后得到的值。IEEE 754 把它规定为 `squareRoot`，
    /// 并且保证不会改变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let positive = 4.0_f16;
    /// let negative = -4.0_f16;
    /// let negative_zero = -0.0_f16;
    ///
    /// assert_eq!(positive.sqrt(), 2.0);
    /// assert!(negative.sqrt().is_nan());
    /// assert!(negative_zero.sqrt() == negative_zero);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "squareRoot")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn sqrt(self) -> f16 {
        intrinsics::sqrt(self)
    }

    /// 返回一个数的立方根。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 此函数的精度不确定，也就是说，它会因平台和
    /// Rust 版本而异，甚至在同一次运行中，两次调用的结果也可能不同。
    ///
    /// 目前，此函数对应 Unix 和 Windows 上 libc 里的 `cbrtf`。
    /// 请注意，这将来可能改变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16)] {
    ///
    /// let x = 8.0f16;
    ///
    /// // x^(1/3) - 2 == 0
    /// let abs_difference = (x.cbrt() - 2.0).abs();
    ///
    /// assert!(abs_difference <= f16::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn cbrt(self) -> f16 {
        libm::cbrtf(self as f32) as f16
    }
}
