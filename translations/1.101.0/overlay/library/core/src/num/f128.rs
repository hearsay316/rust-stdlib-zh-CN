//! `f128` 四精度浮点类型（用 128 个二进制位表示带小数的数）的常量。
//!
//! *[另请参阅 `f128` 基本类型][f128]。*
//!
//! 在数学上有重要意义的数，都放在 `consts` 子模块里。
//!
//! 对于直接定义在本模块里的常量
//! （它们和定义在 `consts` 子模块里的常量不是一回事），
//! 新代码应该改用关联常量（直接属于类型本身的常量），它们直接定义在
//! `f128` 类型上。

#![unstable(feature = "f128", issue = "116909")]
#![expect(clippy::approx_constant, reason = "this module defines f128 constants")]

use crate::convert::{FloatToFloat, FloatToInt};
use crate::num::FpCategory;
use crate::num::float_macros::float_impl;
use crate::panic::const_assert;
use crate::{intrinsics, mem};

/// 常用的数学常量。
#[unstable(feature = "f128", issue = "116909")]
#[rustc_diagnostic_item = "f128_consts_mod"]
pub mod consts {
    // FIXME: replace with mathematical constants from cmath.

    /// 阿基米德常数（π）
    #[unstable(feature = "f128", issue = "116909")]
    pub const PI: f128 = 3.14159265358979323846264338327950288419716939937510582097494_f128;

    /// 全圆常数（τ）
    ///
    /// 等于 2π。
    #[unstable(feature = "f128", issue = "116909")]
    pub const TAU: f128 = 6.28318530717958647692528676655900576839433879875021164194989_f128;

    /// 黄金分割比（φ）
    #[doc(alias = "phi")]
    #[unstable(feature = "f128", issue = "116909")]
    pub const GOLDEN_RATIO: f128 =
        1.61803398874989484820458683436563811772030917980576286213545_f128;

    /// 欧拉-马歇罗尼常数（γ）
    #[unstable(feature = "f128", issue = "116909")]
    pub const EULER_GAMMA: f128 =
        0.577215664901532860606512090082402431042159335939923598805767_f128;

    /// π/2
    #[unstable(feature = "f128", issue = "116909")]
    pub const FRAC_PI_2: f128 = 1.57079632679489661923132169163975144209858469968755291048747_f128;

    /// π/3
    #[unstable(feature = "f128", issue = "116909")]
    pub const FRAC_PI_3: f128 = 1.04719755119659774615421446109316762806572313312503527365831_f128;

    /// π/4
    #[unstable(feature = "f128", issue = "116909")]
    pub const FRAC_PI_4: f128 = 0.785398163397448309615660845819875721049292349843776455243736_f128;

    /// π/6
    #[unstable(feature = "f128", issue = "116909")]
    pub const FRAC_PI_6: f128 = 0.523598775598298873077107230546583814032861566562517636829157_f128;

    /// π/8
    #[unstable(feature = "f128", issue = "116909")]
    pub const FRAC_PI_8: f128 = 0.392699081698724154807830422909937860524646174921888227621868_f128;

    /// 1/π
    #[unstable(feature = "f128", issue = "116909")]
    pub const FRAC_1_PI: f128 = 0.318309886183790671537767526745028724068919291480912897495335_f128;

    /// 1/sqrt(π)
    #[unstable(feature = "f128", issue = "116909")]
    // Also, #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const FRAC_1_SQRT_PI: f128 =
        0.564189583547756286948079451560772585844050629328998856844086_f128;

    /// 1/sqrt(2π)
    #[doc(alias = "FRAC_1_SQRT_TAU")]
    #[unstable(feature = "f128", issue = "116909")]
    // Also, #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const FRAC_1_SQRT_2PI: f128 =
        0.398942280401432677939946059934381868475858631164934657665926_f128;

    /// 2/π
    #[unstable(feature = "f128", issue = "116909")]
    pub const FRAC_2_PI: f128 = 0.636619772367581343075535053490057448137838582961825794990669_f128;

    /// 2/sqrt(π)
    #[unstable(feature = "f128", issue = "116909")]
    pub const FRAC_2_SQRT_PI: f128 =
        1.12837916709551257389615890312154517168810125865799771368817_f128;

    /// sqrt(2)
    #[unstable(feature = "f128", issue = "116909")]
    pub const SQRT_2: f128 = 1.41421356237309504880168872420969807856967187537694807317668_f128;

    /// 1/sqrt(2)
    #[unstable(feature = "f128", issue = "116909")]
    pub const FRAC_1_SQRT_2: f128 =
        0.707106781186547524400844362104849039284835937688474036588340_f128;

    /// sqrt(3)
    #[unstable(feature = "f128", issue = "116909")]
    // Also, #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const SQRT_3: f128 = 1.73205080756887729352744634150587236694280525381038062805581_f128;

    /// 1/sqrt(3)
    #[unstable(feature = "f128", issue = "116909")]
    // Also, #[unstable(feature = "more_float_constants", issue = "146939")]
    pub const FRAC_1_SQRT_3: f128 =
        0.577350269189625764509148780501957455647601751270126876018602_f128;

    /// sqrt(5)
    #[unstable(feature = "more_float_constants", issue = "146939")]
    // Also, #[unstable(feature = "f128", issue = "116909")]
    pub const SQRT_5: f128 = 2.23606797749978969640917366873127623544061835961152572427089_f128;

    /// 1/sqrt(5)
    #[unstable(feature = "more_float_constants", issue = "146939")]
    // Also, #[unstable(feature = "f128", issue = "116909")]
    pub const FRAC_1_SQRT_5: f128 =
        0.447213595499957939281834733746255247088123671922305144854179_f128;

    /// 欧拉数（e）
    #[unstable(feature = "f128", issue = "116909")]
    pub const E: f128 = 2.71828182845904523536028747135266249775724709369995957496697_f128;

    /// log<sub>2</sub>(10)
    #[unstable(feature = "f128", issue = "116909")]
    pub const LOG2_10: f128 = 3.32192809488736234787031942948939017586483139302458061205476_f128;

    /// log<sub>2</sub>(e)
    #[unstable(feature = "f128", issue = "116909")]
    pub const LOG2_E: f128 = 1.44269504088896340735992468100189213742664595415298593413545_f128;

    /// log<sub>10</sub>(2)
    #[unstable(feature = "f128", issue = "116909")]
    pub const LOG10_2: f128 = 0.301029995663981195213738894724493026768189881462108541310427_f128;

    /// log<sub>10</sub>(e)
    #[unstable(feature = "f128", issue = "116909")]
    pub const LOG10_E: f128 = 0.434294481903251827651128918916605082294397005803666566114454_f128;

    /// ln(2)
    #[unstable(feature = "f128", issue = "116909")]
    pub const LN_2: f128 = 0.693147180559945309417232121458176568075500134360255254120680_f128;

    /// ln(10)
    #[unstable(feature = "f128", issue = "116909")]
    pub const LN_10: f128 = 2.30258509299404568401799145468436420760110148862877297603333_f128;
}

#[doc(test(attr(
    feature(cfg_target_has_reliable_f16_f128),
    allow(internal_features, unused_features)
)))]
impl f128 {
    float_impl! {
        Self = f128,
        Bits = u128,
        SignedBits = i128,
        BITS = 128,
        MANTISSA_DIGITS = 113,
        DIGITS = 33,
        EPSILON = 1.92592994438723585305597794258492732e-34_f128,
        MIN = -1.18973149535723176508575932662800702e+4932_f128,
        MIN_POSITIVE = 3.36210314311209350626267781732175260e-4932_f128,
        MAX = 1.18973149535723176508575932662800702e+4932_f128,
        MIN_EXP = -16_381,
        MAX_EXP = 16_384,
        MIN_10_EXP = -4_931,
        MAX_10_EXP = 4_932,
        SIGN_MASK = 0x8000_0000_0000_0000_0000_0000_0000_0000,
        EXPONENT_MASK = 0x7fff_0000_0000_0000_0000_0000_0000_0000,
        MANTISSA_MASK = 0x0000_ffff_ffff_ffff_ffff_ffff_ffff_ffff,
        exponent_bias = 16383,
        assoc_int_consts = #[unstable(feature = "f128", issue = "116909")],
        float_bits_const = #[unstable(feature = "f128", issue = "116909")],
        feature = f128,
        has_reliable_cfg = target_has_reliable_f128,
        has_reliable_math_cfg = target_has_reliable_f128_math,
    }

    /// 如果这个值是 NaN（非数字），就返回 `true`。
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let nan = f128::NAN;
    /// let f = 7.0_f128;
    ///
    /// assert!(nan.is_nan());
    /// assert!(!f.is_nan());
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f128", issue = "116909")]
    #[allow(clippy::eq_op)] // > if you intended to check if the operand is NaN, use `.is_nan()` instead :)
    pub const fn is_nan(self) -> bool {
        self != self
    }

    /// 如果这个值是正无穷大或负无穷大，就返回 `true`，
    /// 否则返回 `false`。
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let f = 7.0f128;
    /// let inf = f128::INFINITY;
    /// let neg_inf = f128::NEG_INFINITY;
    /// let nan = f128::NAN;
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
    #[unstable(feature = "f128", issue = "116909")]
    pub const fn is_infinite(self) -> bool {
        (self == f128::INFINITY) | (self == f128::NEG_INFINITY)
    }

    /// 如果这个数既不是无穷大，也不是 NaN，就返回 `true`。
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let f = 7.0f128;
    /// let inf: f128 = f128::INFINITY;
    /// let neg_inf: f128 = f128::NEG_INFINITY;
    /// let nan: f128 = f128::NAN;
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
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    pub const fn is_finite(self) -> bool {
        // There's no need to handle NaN separately: if self is NaN,
        // the comparison is not true, exactly as desired.
        self.abs() < Self::INFINITY
    }

    /// 如果这个数是[次正规数（subnormal，绝对值比最小的正规数还小、精度会降低的数）][subnormal]，就返回 `true`。
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let min = f128::MIN_POSITIVE; // 3.362103143e-4932f128
    /// let max = f128::MAX;
    /// let lower_than_min = 1.0e-4960_f128;
    /// let zero = 0.0_f128;
    ///
    /// assert!(!min.is_subnormal());
    /// assert!(!max.is_subnormal());
    ///
    /// assert!(!zero.is_subnormal());
    /// assert!(!f128::NAN.is_subnormal());
    /// assert!(!f128::INFINITY.is_subnormal());
    /// // Values between `0` and `min` are Subnormal.
    /// assert!(lower_than_min.is_subnormal());
    /// # }
    /// ```
    ///
    /// [subnormal]: https://en.wikipedia.org/wiki/Denormal_number
    #[inline]
    #[must_use]
    #[unstable(feature = "f128", issue = "116909")]
    pub const fn is_subnormal(self) -> bool {
        matches!(self.classify(), FpCategory::Subnormal)
    }

    /// 如果这个数既不是零、无穷大、[次正规数][subnormal]，也不是 NaN，就返回 `true`。
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let min = f128::MIN_POSITIVE; // 3.362103143e-4932f128
    /// let max = f128::MAX;
    /// let lower_than_min = 1.0e-4960_f128;
    /// let zero = 0.0_f128;
    ///
    /// assert!(min.is_normal());
    /// assert!(max.is_normal());
    ///
    /// assert!(!zero.is_normal());
    /// assert!(!f128::NAN.is_normal());
    /// assert!(!f128::INFINITY.is_normal());
    /// // Values between `0` and `min` are Subnormal.
    /// assert!(!lower_than_min.is_normal());
    /// # }
    /// ```
    ///
    /// [subnormal]: https://en.wikipedia.org/wiki/Denormal_number
    #[inline]
    #[must_use]
    #[unstable(feature = "f128", issue = "116909")]
    pub const fn is_normal(self) -> bool {
        matches!(self.classify(), FpCategory::Normal)
    }

    /// 返回这个数的浮点类别。如果你只想检验其中某一种性质，
    /// 那么通常改用专门的判断函数（predicate）
    /// 会更快。
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// use std::num::FpCategory;
    ///
    /// let num = 12.4_f128;
    /// let inf = f128::INFINITY;
    ///
    /// assert_eq!(num.classify(), FpCategory::Normal);
    /// assert_eq!(inf.classify(), FpCategory::Infinite);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use]
    pub const fn classify(self) -> FpCategory {
        let bits = self.to_bits();
        match (bits & Self::MANTISSA_MASK, bits & Self::EXPONENT_MASK) {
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
    /// #![feature(f128)]
    ///
    /// let f = 7.0_f128;
    /// let g = -7.0_f128;
    ///
    /// assert!(f.is_sign_positive());
    /// assert!(!g.is_sign_positive());
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f128", issue = "116909")]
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
    /// #![feature(f128)]
    ///
    /// let f = 7.0_f128;
    /// let g = -7.0_f128;
    ///
    /// assert!(!f.is_sign_negative());
    /// assert!(g.is_sign_negative());
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f128", issue = "116909")]
    pub const fn is_sign_negative(self) -> bool {
        // IEEE754 says: isSignMinus(x) is true if and only if x has negative sign. isSignMinus
        // applies to zeros and NaNs as well.
        // SAFETY: This is just transmuting to get the sign bit, it's fine.
        (self.to_bits() & (1 << 127)) != 0
    }

    /// 返回大于 `self` 的最小的数。
    ///
    /// 设 `TINY` 是能表示出来的最小的正 `f128` 值。那么：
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
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// // f128::EPSILON is the difference between 1.0 and the next number up.
    /// assert_eq!(1.0f128.next_up(), 1.0 + f128::EPSILON);
    /// // But not for most numbers.
    /// assert!(0.1f128.next_up() < 0.1 + f128::EPSILON);
    /// assert_eq!(4611686018427387904f128.next_up(), 4611686018427387904.000000000000001);
    /// # }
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
    #[unstable(feature = "f128", issue = "116909")]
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
    /// 设 `TINY` 是能表示出来的最小的正 `f128` 值。那么：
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
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let x = 1.0f128;
    /// // Clamp value into range [0, 1).
    /// let clamped = x.clamp(0.0, 1.0f128.next_down());
    /// assert!(clamped < 1.0);
    /// assert_eq!(clamped.next_up(), 1.0);
    /// # }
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
    #[unstable(feature = "f128", issue = "116909")]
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
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let x = 2.0_f128;
    /// let abs_difference = (x.recip() - (1.0 / x)).abs();
    ///
    /// assert!(abs_difference <= f128::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn recip(self) -> Self {
        1.0 / self
    }

    /// 把弧度（角度的一种单位）转换为度。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 此函数的精度不确定（每次不一定相同）。也就是说，它会因平台和
    /// Rust 版本而异，甚至在同一次运行中，两次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let angle = std::f128::consts::PI;
    ///
    /// let abs_difference = (angle.to_degrees() - 180.0).abs();
    /// assert!(abs_difference <= f128::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn to_degrees(self) -> Self {
        // The division here is correctly rounded with respect to the true value of 180/π.
        // Although π is irrational and already rounded, the double rounding happens
        // to produce correct result for f128.
        const PIS_IN_180: f128 = 180.0 / consts::PI;
        self * PIS_IN_180
    }

    /// 把度转换为弧度（角度的一种单位）。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 此函数的精度不确定（每次不一定相同）。也就是说，它会因平台和
    /// Rust 版本而异，甚至在同一次运行中，两次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let angle = 180.0f128;
    ///
    /// let abs_difference = (angle.to_radians() - std::f128::consts::PI).abs();
    ///
    /// assert!(abs_difference <= 1e-30);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn to_radians(self) -> f128 {
        // Use a literal to avoid double rounding, consts::PI is already rounded,
        // and dividing would round again.
        const RADS_PER_DEG: f128 =
            0.0174532925199432957692369076848861271344287188854172545609719_f128;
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
    /// #![feature(f128)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let x = 1.0f128;
    /// let y = 2.0f128;
    ///
    /// assert_eq!(x.max(y), y);
    /// assert_eq!(x.max(f128::NAN), x);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[must_use = "this returns the result of the comparison, without modifying either input"]
    pub const fn max(self, other: f128) -> f128 {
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
    /// #![feature(f128)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let x = 1.0f128;
    /// let y = 2.0f128;
    ///
    /// assert_eq!(x.min(y), x);
    /// assert_eq!(x.min(f128::NAN), x);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[must_use = "this returns the result of the comparison, without modifying either input"]
    pub const fn min(self, other: f128) -> f128 {
        intrinsics::minimum_number_nsz(self, other)
    }

    /// 返回两个数中较大的那个，并传播 NaN（只要参数里有 NaN，结果就是 NaN）。
    ///
    /// 只要参数中至少有一个是 NaN，返回值就是 NaN，它的位模式（bit pattern）
    /// 按照[算术运算的通常规则](f32#nan-bit-patterns)来选取。此外，
    /// `-0.0` 被认为小于 `+0.0`，这使得这个函数对于
    /// 不是 NaN 的输入来说是完全确定的。
    ///
    /// 这一点和 [`f128::max`] 不同：后者只有在*两个*参数都是 NaN 时才返回 NaN，
    /// 而且它不能可靠地排出 `-0.0` 和 `+0.0` 的大小顺序。
    ///
    /// 这遵循 IEEE 754-2019 中 `maximum` 的语义。
    ///
    /// ```
    /// #![feature(f128)]
    /// #![feature(float_minimum_maximum)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let x = 1.0f128;
    /// let y = 2.0f128;
    ///
    /// assert_eq!(x.maximum(y), y);
    /// assert!(x.maximum(f128::NAN).is_nan());
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    // #[unstable(feature = "float_minimum_maximum", issue = "91079")]
    #[must_use = "this returns the result of the comparison, without modifying either input"]
    pub const fn maximum(self, other: f128) -> f128 {
        intrinsics::maximum(self, other)
    }

    /// 返回两个数中较小的那个，并传播 NaN（只要参数里有 NaN，结果就是 NaN）。
    ///
    /// 只要参数中至少有一个是 NaN，返回值就是 NaN，它的位模式（bit pattern）
    /// 按照[算术运算的通常规则](f32#nan-bit-patterns)来选取。此外，
    /// `-0.0` 被认为小于 `+0.0`，这使得这个函数对于
    /// 不是 NaN 的输入来说是完全确定的。
    ///
    /// 这一点和 [`f128::min`] 不同：后者只有在*两个*参数都是 NaN 时才返回 NaN，
    /// 而且它不能可靠地排出 `-0.0` 和 `+0.0` 的大小顺序。
    ///
    /// 这遵循 IEEE 754-2019 中 `minimum` 的语义。
    ///
    /// ```
    /// #![feature(f128)]
    /// #![feature(float_minimum_maximum)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let x = 1.0f128;
    /// let y = 2.0f128;
    ///
    /// assert_eq!(x.minimum(y), x);
    /// assert!(x.minimum(f128::NAN).is_nan());
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    // #[unstable(feature = "float_minimum_maximum", issue = "91079")]
    #[must_use = "this returns the result of the comparison, without modifying either input"]
    pub const fn minimum(self, other: f128) -> f128 {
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
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// assert_eq!(1f128.midpoint(4.0), 2.5);
    /// assert_eq!((-5.5f128).midpoint(8.0), 1.25);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "average")]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    pub const fn midpoint(self, other: f128) -> f128 {
        let (a, b) = (self, other);
        let s = a + b;
        if s.is_finite() { s * 0.5 } else { a * 0.5 + b * 0.5 }
    }

    /// 向零舍入（朝 0 的方向取整），并转换成任意一种基本整数类型，
    /// 前提是这个值是有限值，并且能放进那种类型里。
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let value = 4.6_f128;
    /// let rounded = unsafe { value.to_int_unchecked::<u16>() };
    /// assert_eq!(rounded, 4);
    ///
    /// let value = -128.9_f128;
    /// let rounded = unsafe { value.to_int_unchecked::<i8>() };
    /// assert_eq!(rounded, i8::MIN);
    /// # }
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个值必须：
    ///
    /// * 不是 `NaN`
    /// * 不是无穷大
    /// * 在截掉小数部分之后，能在返回类型 `Int` 里表示出来
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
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
    /// #![feature(float_conversions, f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let x = 1.5_f128;
    /// assert_eq!(x.cast::<f64>(), 1.5_f64);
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

    /// 向零舍入（朝 0 的方向取整），并转换成任意一种基本整数类型；超出范围时会停在
    /// 该类型的边界上（饱和，saturating），并把 `NaN` 变成零。
    ///
    /// 这等价于 `self as Int`。
    ///
    /// ```
    /// #![feature(float_conversions, f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// assert_eq!(4.6_f128.to_int_saturating::<u8>(), 4);
    /// assert_eq!(f128::NAN.to_int_saturating::<u8>(), 0);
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

    /// 向零舍入（朝 0 的方向取整），并转换成任意一种基本整数类型；
    /// 如果这个值是 `NaN`、无穷大，或者放不进目标类型，就返回 `None`。
    ///
    /// ```
    /// #![feature(float_conversions, f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// assert_eq!(4.6_f128.to_int_checked::<u8>(), Some(4));
    /// assert_eq!(f128::NAN.to_int_checked::<u8>(), None);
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

    /// 向零舍入（朝 0 的方向取整），并转换成任意一种基本整数类型。
    ///
    /// 这等价于 `self.to_int_checked().unwrap()`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值是 `NaN`、无穷大，或者放不进目标类型，就会 panic（程序报错并退出）。
    ///
    /// ```
    /// #![feature(float_conversions, f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// assert_eq!(4.6_f128.to_int_strict::<u8>(), 4);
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

    /// 按位重解释（直接把内存里的二进制位当作另一种类型来看，不做数值转换）为 `u128`。
    ///
    /// 目前在所有平台上，这都和 `transmute::<f128, u128>(self)` 完全相同。
    ///
    /// 关于这个运算的可移植性，请看 [`from_bits`](#method.from_bits) 里的
    /// 一些讨论（几乎没有什么问题）。
    ///
    /// 请注意，这个函数和用 `as` 做的类型转换不同：后者试图
    /// 保留的是*数值*，而不是按位的值。
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// assert_ne!((1f128).to_bits(), 1f128 as u128); // to_bits() is not casting!
    /// assert_eq!((12.5f128).to_bits(), 0x40029000000000000000000000000000);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    #[allow(unnecessary_transmutes)]
    pub const fn to_bits(self) -> u128 {
        // SAFETY: `u128` is a plain old datatype so we can always transmute to it.
        unsafe { mem::transmute(self) }
    }

    /// 把 `u128` 按位重解释（直接把内存里的二进制位当作另一种类型来看，不做数值转换）为本类型。
    ///
    /// 目前在所有平台上，这都和 `transmute::<u128, f128>(v)` 完全相同。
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
    /// 请注意，这个函数和用 `as` 做的类型转换不同：后者试图
    /// 保留的是*数值*，而不是按位的值。
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let v = f128::from_bits(0x40029000000000000000000000000000);
    /// assert_eq!(v, 12.5);
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f128", issue = "116909")]
    #[allow(unnecessary_transmutes)]
    pub const fn from_bits(v: u128) -> Self {
        // It turns out the safety issues with sNaN were overblown! Hooray!
        // SAFETY: `u128` is a plain old datatype so we can always transmute from it.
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
    /// #![feature(f128)]
    ///
    /// let bytes = 12.5f128.to_be_bytes();
    /// assert_eq!(
    ///     bytes,
    ///     [0x40, 0x02, 0x90, 0x00, 0x00, 0x00, 0x00, 0x00,
    ///      0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
    /// );
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn to_be_bytes(self) -> [u8; 16] {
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
    /// #![feature(f128)]
    ///
    /// let bytes = 12.5f128.to_le_bytes();
    /// assert_eq!(
    ///     bytes,
    ///     [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ///      0x00, 0x00, 0x00, 0x00, 0x00, 0x90, 0x02, 0x40]
    /// );
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn to_le_bytes(self) -> [u8; 16] {
        self.to_bits().to_le_bytes()
    }

    /// 把这个浮点数在内存中的表示以字节数组的形式返回，
    /// 采用本机字节序（目标平台自己排列字节的顺序）。
    ///
    /// 由于这里用的是目标平台的本机字节序，可移植（换到别的平台上也能正常工作）的代码
    /// 应该视情况改用 [`to_be_bytes`] 或 [`to_le_bytes`]。
    ///
    /// [`to_be_bytes`]: f128::to_be_bytes
    /// [`to_le_bytes`]: f128::to_le_bytes
    ///
    /// 关于这个运算的可移植性，请看 [`from_bits`](Self::from_bits) 里的
    /// 一些讨论（几乎没有什么问题）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    ///
    /// let bytes = 12.5f128.to_ne_bytes();
    /// assert_eq!(
    ///     bytes,
    ///     if cfg!(target_endian = "big") {
    ///         [0x40, 0x02, 0x90, 0x00, 0x00, 0x00, 0x00, 0x00,
    ///          0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
    ///     } else {
    ///         [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ///          0x00, 0x00, 0x00, 0x00, 0x00, 0x90, 0x02, 0x40]
    ///     }
    /// );
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn to_ne_bytes(self) -> [u8; 16] {
        self.to_bits().to_ne_bytes()
    }

    /// 根据一个以大端（big-endian，高位字节排在前面）字节序排列的字节数组表示，创建一个浮点数值。
    ///
    /// 关于这个运算的可移植性，请看 [`from_bits`](Self::from_bits) 里的
    /// 一些讨论（几乎没有什么问题）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let value = f128::from_be_bytes(
    ///     [0x40, 0x02, 0x90, 0x00, 0x00, 0x00, 0x00, 0x00,
    ///      0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
    /// );
    /// assert_eq!(value, 12.5);
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f128", issue = "116909")]
    pub const fn from_be_bytes(bytes: [u8; 16]) -> Self {
        Self::from_bits(u128::from_be_bytes(bytes))
    }

    /// 根据一个以小端（little-endian，低位字节排在前面）字节序排列的字节数组表示，创建一个浮点数值。
    ///
    /// 关于这个运算的可移植性，请看 [`from_bits`](Self::from_bits) 里的
    /// 一些讨论（几乎没有什么问题）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let value = f128::from_le_bytes(
    ///     [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ///      0x00, 0x00, 0x00, 0x00, 0x00, 0x90, 0x02, 0x40]
    /// );
    /// assert_eq!(value, 12.5);
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f128", issue = "116909")]
    pub const fn from_le_bytes(bytes: [u8; 16]) -> Self {
        Self::from_bits(u128::from_le_bytes(bytes))
    }

    /// 根据一个以本机字节序（目标平台自己排列字节的顺序）排列的字节数组表示，创建一个浮点数值。
    ///
    /// 由于这里用的是目标平台的本机字节序，可移植（换到别的平台上也能正常工作）的代码
    /// 多半会想改用 [`from_be_bytes`] 或 [`from_le_bytes`]，
    /// 哪个合适就用哪个。
    ///
    /// [`from_be_bytes`]: f128::from_be_bytes
    /// [`from_le_bytes`]: f128::from_le_bytes
    ///
    /// 关于这个运算的可移植性，请看 [`from_bits`](Self::from_bits) 里的
    /// 一些讨论（几乎没有什么问题）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let value = f128::from_ne_bytes(if cfg!(target_endian = "big") {
    ///     [0x40, 0x02, 0x90, 0x00, 0x00, 0x00, 0x00, 0x00,
    ///      0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]
    /// } else {
    ///     [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    ///      0x00, 0x00, 0x00, 0x00, 0x00, 0x90, 0x02, 0x40]
    /// });
    /// assert_eq!(value, 12.5);
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f128", issue = "116909")]
    pub const fn from_ne_bytes(bytes: [u8; 16]) -> Self {
        Self::from_bits(u128::from_ne_bytes(bytes))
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
    /// `f128` 的 [`PartialOrd`] 和 [`PartialEq`] 实现一致。举个例子，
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
    /// #![feature(f128)]
    ///
    /// struct GoodBoy {
    ///     name: &'static str,
    ///     weight: f128,
    /// }
    ///
    /// let mut bois = vec![
    ///     GoodBoy { name: "Pucci", weight: 0.1 },
    ///     GoodBoy { name: "Woofer", weight: 99.0 },
    ///     GoodBoy { name: "Yapper", weight: 10.0 },
    ///     GoodBoy { name: "Chonk", weight: f128::INFINITY },
    ///     GoodBoy { name: "Abs. Unit", weight: f128::NAN },
    ///     GoodBoy { name: "Floaty", weight: -5.0 },
    /// ];
    ///
    /// bois.sort_by(|a, b| a.weight.total_cmp(&b.weight));
    ///
    /// // `f128::NAN` could be positive or negative, which will affect the sort order.
    /// if f128::NAN.is_sign_negative() {
    ///     bois.into_iter().map(|b| b.weight)
    ///         .zip([f128::NAN, -5.0, 0.1, 10.0, 99.0, f128::INFINITY].iter())
    ///         .for_each(|(a, b)| assert_eq!(a.to_bits(), b.to_bits()))
    /// } else {
    ///     bois.into_iter().map(|b| b.weight)
    ///         .zip([-5.0, 0.1, 10.0, 99.0, f128::INFINITY, f128::NAN].iter())
    ///         .for_each(|(a, b)| assert_eq!(a.to_bits(), b.to_bits()))
    /// }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    pub const fn total_cmp(&self, other: &Self) -> crate::cmp::Ordering {
        let mut left = self.to_bits() as i128;
        let mut right = other.to_bits() as i128;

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
        left ^= (((left >> 127) as u128) >> 1) as i128;
        right ^= (((right >> 127) as u128) >> 1) as i128;

        left.cmp(&right)
    }

    /// 把一个值限制在某个范围内，除非它是 NaN。
    ///
    /// 如果 `self` 大于 `max`，就返回 `max`；如果 `self` 小于 `min`，
    /// 就返回 `min`。否则返回 `self`。
    ///
    /// 注意，如果最初的值就是 NaN，这个函数也会返回 NaN。
    /// 另外，如果结果是零，而且 `self`、`min`、`max` 这三个输入中
    /// 有符号不同的零，那么返回 `0.0` 还是 `-0.0` 是不确定的。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `min > max`、`min` 是 NaN，或者 `max` 是 NaN，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128_math)] {
    ///
    /// assert!((-3.0f128).clamp(-2.0, 1.0) == -2.0);
    /// assert!((0.0f128).clamp(-2.0, 1.0) == 0.0);
    /// assert!((2.0f128).clamp(-2.0, 1.0) == 1.0);
    /// assert!((f128::NAN).clamp(-2.0, 1.0).is_nan());
    ///
    /// // These always returns zero, but the sign (which is ignored by `==`) is non-deterministic.
    /// assert!((0.0f128).clamp(-0.0, -0.0) == 0.0);
    /// assert!((1.0f128).clamp(-0.0, 0.0) == 0.0);
    /// // This is definitely a negative zero.
    /// assert!((-1.0f128).clamp(-0.0, 1.0).is_sign_negative());
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[expect(clippy::neg_cmp_op_on_partial_ord, reason = "NaN is also invalid")]
    pub const fn clamp(mut self, min: f128, max: f128) -> f128 {
        const_assert!(
            min <= max,
            "min > max, or either was NaN",
            "min > max, or either was NaN. min = {min:?}, max = {max:?}",
            min: f128,
            max: f128,
        );

        if self < min {
            self = min;
        }
        if self > max {
            self = max;
        }
        self
    }

    /// 把这个数限制在一个以零为中心、左右对称的范围内。
    ///
    /// 这个方法会把这个数的绝对值（不管正负号时的大小）限制为不超过 `limit`。
    ///
    /// 它在效果上等同于 `self.clamp(-limit, limit)`，但是更能
    /// 清楚地表明你的意图。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `limit` 是负数或者是 NaN（非数字），就会 panic（程序报错并中止），因为这说明代码的逻辑出了错。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// #![feature(clamp_magnitude)]
    /// # #[cfg(all(target_arch = "x86_64", target_os = "linux"))] {
    /// assert_eq!(5.0f128.clamp_magnitude(3.0), 3.0);
    /// assert_eq!((-5.0f128).clamp_magnitude(3.0), -3.0);
    /// assert_eq!(2.0f128.clamp_magnitude(3.0), 2.0);
    /// assert_eq!((-2.0f128).clamp_magnitude(3.0), -2.0);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "clamp_magnitude", issue = "148519")]
    #[rustc_const_unstable(feature = "clamp_magnitude", issue = "148519")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[expect(clippy::neg_cmp_op_on_partial_ord, reason = "NaN is also invalid")]
    pub const fn clamp_magnitude(self, limit: f128) -> f128 {
        assert!(limit >= 0.0, "limit must be non-negative and not NaN");
        let limit = limit.abs(); // Canonicalises -0.0 to 0.0
        self.clamp(-limit, limit)
    }

    /// 把一个值限制在某个范围内，但如果它是 NaN（非数字），就不限制。
    ///
    /// 它大体上等同于 `max`、`min` 或 `clamp`，具体是哪一个，取决于这个范围是
    /// `min..`、`..=max` 还是 `min..=max`（按这个顺序一一对应）。不过，和 `max`、`min` 不同，如果
    /// 任何一个边界是 NaN，它就会 panic（程序报错并中止）。
    ///
    /// 注意，如果初始值是 NaN，这个函数返回的也
    /// 会是 NaN。
    ///
    /// 不允许使用不含端点的范围。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 对于 `min..=max`，如果 `min > max`，或者任何一个边界是 NaN，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128, clamp_to)]
    /// # #[cfg(target_has_reliable_f128_math)] {
    /// assert_eq!((-3.0f128).clamp_to(-2.0..=1.0), -2.0);
    /// assert_eq!(0.0f128.clamp_to(-2.0..=1.0), 0.0);
    /// assert_eq!(2.0f128.clamp_to(..=1.0), 1.0);
    /// assert_eq!(5.0f128.clamp_to(7.0..), 7.0);
    /// assert!(f128::NAN.clamp_to(1.0..=2.0).is_nan());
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
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let x = 3.5_f128;
    /// let y = -3.5_f128;
    ///
    /// assert_eq!(x.abs(), x);
    /// assert_eq!(y.abs(), -y);
    ///
    /// assert!(f128::NAN.abs().is_nan());
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn abs(self) -> Self {
        intrinsics::fabs(self)
    }

    /// 返回一个表示 `self` 正负号的数字。
    ///
    /// - 如果这个数是正数、`+0.0` 或 `INFINITY`，则为 `1.0`
    /// - 如果这个数是负数、`-0.0` 或 `NEG_INFINITY`，则为 `-1.0`
    /// - 如果这个数是 NaN（非数字），则为 NaN
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let f = 3.5_f128;
    ///
    /// assert_eq!(f.signum(), 1.0);
    /// assert_eq!(f128::NEG_INFINITY.signum(), -1.0);
    ///
    /// assert!(f128::NAN.signum().is_nan());
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn signum(self) -> f128 {
        if self.is_nan() { Self::NAN } else { 1.0_f128.copysign(self) }
    }

    /// 返回一个数，它由 `self` 的绝对值（不管正负号时的大小）和
    /// `sign` 的正负号组成。
    ///
    /// 如果 `self` 和 `sign` 的正负号相同，结果就等于 `self`，否则等于 `-self`。
    /// 如果 `self` 是 NaN（非数字），那么一个与 `self` 载荷（payload，NaN 里附带的信息）相同、并带有 `sign` 的符号位（表示正负的那一位）的 NaN 会
    /// 被返回。
    ///
    /// 如果 `sign` 是 NaN，这个运算仍然会把它的正负号带到结果中。注意，
    /// IEEE 754 并没有规定 NaN 的符号位有什么含义；而且 Rust 也
    /// 不保证 NaN 的位模式（bit pattern，内存里的那串二进制位）在算术运算中保持不变，所以
    /// 当 `sign` 是 NaN 时，`copysign` 的结果可能出乎意料，或者
    /// 不可移植（换到别的机器上结果可能不同）。想了解更多，请看 [NaN 位模式的规定](primitive@f32#nan-bit-patterns)，那里有更多
    /// 信息。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let f = 3.5_f128;
    ///
    /// assert_eq!(f.copysign(0.42), 3.5_f128);
    /// assert_eq!(f.copysign(-0.42), -3.5_f128);
    /// assert_eq!((-f).copysign(0.42), 3.5_f128);
    /// assert_eq!((-f).copysign(-0.42), -3.5_f128);
    ///
    /// assert!(f128::NAN.copysign(1.0).is_nan());
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn copysign(self, sign: f128) -> f128 {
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
    /// * `NaN.scalbn(n)` 返回 NaN（非数字）
    /// * `x.scalbn(0)` 返回 x
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// ```
    /// #![feature(f128)]
    /// #![feature(float_exponent_methods)]
    /// # #[cfg(target_has_reliable_f128_math)] {
    ///
    /// assert_eq!(3.0_f128.scalbn(4), 48_f128); // = 3 * 2.powi(4) = 48
    /// assert_eq!(3.0_f128.scalbn(-1), 1.5_f128); // = 3 * 2.powi(-1) = 1.5
    ///
    /// assert_eq!(0.0_f128.scalbn(4), 0.0_f128);
    /// assert_eq!(4.0_f128.scalbn(0), 4.0_f128);
    ///
    /// assert_eq!(f128::INFINITY.scalbn(4), f128::INFINITY);
    /// assert_eq!(f128::NEG_INFINITY.scalbn(4), f128::NEG_INFINITY);
    ///
    /// assert!(f128::NAN.scalbn(4).is_nan());
    /// # }
    /// ```
    ///
    /// [`powi`]: ../std/primitive.f128.html#method.powi
    #[inline]
    #[doc(alias = "ldexp")]
    #[unstable(feature = "float_exponent_methods", issue = "163184")]
    #[rustc_const_unstable(feature = "float_exponent_methods", issue = "163184")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn scalbn(self, exponent: i32) -> f128 {
        intrinsics::scalbn(self, exponent)
    }

    /// 提取输入值的无偏指数（unbiased exponent，指数的真实值，而不是存储时加了偏移量的那个数），并忽略符号。
    ///
    /// 当 `self` 是 NaN（非数字）时返回 `None`，当 `self` 是零时返回 [`i32::MIN`]，
    /// 当 `self` 是无穷大时返回 [`i32::MAX`]。
    ///
    /// 对于不是 NaN 的值，结果会接近 `x.abs().log2() as i32`（通常相差不超过 1），
    /// 不过由于 `log2` 本身不精确，这一点并不总能保证。
    ///
    /// ```
    /// #![feature(f128)]
    /// #![feature(float_exponent_methods)]
    /// # #[cfg(target_has_reliable_f128_math)] {
    ///
    /// assert_eq!(8.0_f128.ilogb(), Some(3));
    /// assert_eq!((-8.0_f128).ilogb(), Some(3));
    ///
    /// assert_eq!(15.0_f128.ilogb(), Some(3));
    /// assert_eq!(16.0_f128.ilogb(), Some(4));
    ///
    /// assert_eq!(0.5_f128.ilogb(), Some(-1));
    ///
    /// assert_eq!(f128::INFINITY.ilogb(), Some(i32::MAX));
    /// assert_eq!(0.0_f128.ilogb(), Some(i32::MIN));
    /// assert_eq!(f128::NAN.ilogb(), None);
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
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[inline]
    pub const fn algebraic_add(self, rhs: f128) -> f128 {
        intrinsics::fadd_algebraic(self, rhs)
    }

    /// 浮点减法，允许按代数规则做优化。
    ///
    /// 更多信息请看[代数运算符](primitive@f32#algebraic-operators)。
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[inline]
    pub const fn algebraic_sub(self, rhs: f128) -> f128 {
        intrinsics::fsub_algebraic(self, rhs)
    }

    /// 浮点乘法，允许按代数规则做优化。
    ///
    /// 更多信息请看[代数运算符](primitive@f32#algebraic-operators)。
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[inline]
    pub const fn algebraic_mul(self, rhs: f128) -> f128 {
        intrinsics::fmul_algebraic(self, rhs)
    }

    /// 浮点除法，允许按代数规则做优化。
    ///
    /// 更多信息请看[代数运算符](primitive@f32#algebraic-operators)。
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[inline]
    pub const fn algebraic_div(self, rhs: f128) -> f128 {
        intrinsics::fdiv_algebraic(self, rhs)
    }

    /// 浮点取余（求余数）运算，允许按代数规则做优化。
    ///
    /// 更多信息请看[代数运算符](primitive@f32#algebraic-operators)。
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[inline]
    pub const fn algebraic_rem(self, rhs: f128) -> f128 {
        intrinsics::frem_algebraic(self, rhs)
    }

    /// 如果这个值不是 NaN（非数字），就返回 `self`；否则返回 `replacement`，
    /// 也就是当 `self` 是 NaN 的时候。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// #![feature(float_nan_to)]
    /// # #[cfg(target_has_reliable_f128)] {
    ///
    /// let n = f128::NAN;
    /// let x = 2.0f128;
    /// let y = f128::INFINITY;
    ///
    /// assert_eq!(n.nan_to(0.0f128), 0.0f128);
    /// assert_eq!(x.nan_to(0.0f128), 2.0f128);
    /// assert_eq!(y.nan_to(0.0f128), f128::INFINITY);
    /// # }
    /// ```
    #[must_use = "method returns a new float and does not mutate the original value"]
    #[unstable(feature = "float_nan_to", issue = "161248")]
    #[rustc_const_unstable(feature = "float_nan_to", issue = "161248")]
    #[inline]
    pub const fn nan_to(self, replacement: f128) -> f128 {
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
impl f128 {
    /// 返回小于或等于 `self` 的最大整数。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let f = 3.7_f128;
    /// let g = 3.0_f128;
    /// let h = -3.7_f128;
    ///
    /// assert_eq!(f.floor(), 3.0);
    /// assert_eq!(g.floor(), 3.0);
    /// assert_eq!(h.floor(), -4.0);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn floor(self) -> f128 {
        intrinsics::floor(self)
    }

    /// 返回大于或等于 `self` 的最小整数。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let f = 3.01_f128;
    /// let g = 4.0_f128;
    ///
    /// assert_eq!(f.ceil(), 4.0);
    /// assert_eq!(g.ceil(), 4.0);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "ceiling")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn ceil(self) -> f128 {
        intrinsics::ceil(self)
    }

    /// 返回离 `self` 最近的整数。如果一个数正好落在两个
    /// 整数的正中间，就向远离 `0.0` 的方向取整。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let f = 3.3_f128;
    /// let g = -3.3_f128;
    /// let h = -3.7_f128;
    /// let i = 3.5_f128;
    /// let j = 4.5_f128;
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
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn round(self) -> f128 {
        intrinsics::round(self)
    }

    /// 返回离这个数最近的整数。恰好落在两个整数正中间时，取
    /// 末位数字是偶数的那个整数。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let f = 3.3_f128;
    /// let g = -3.3_f128;
    /// let h = 3.5_f128;
    /// let i = 4.5_f128;
    ///
    /// assert_eq!(f.round_ties_even(), 3.0);
    /// assert_eq!(g.round_ties_even(), -3.0);
    /// assert_eq!(h.round_ties_even(), 4.0);
    /// assert_eq!(i.round_ties_even(), 4.0);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn round_ties_even(self) -> f128 {
        intrinsics::round_ties_even(self)
    }

    /// 返回 `self` 的整数部分。
    /// 这就是说，不是整数的数总是朝零的方向截断（直接去掉小数部分）。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let f = 3.7_f128;
    /// let g = 3.0_f128;
    /// let h = -3.7_f128;
    ///
    /// assert_eq!(f.trunc(), 3.0);
    /// assert_eq!(g.trunc(), 3.0);
    /// assert_eq!(h.trunc(), -3.0);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "truncate")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn trunc(self) -> f128 {
        intrinsics::trunc(self)
    }

    /// 返回 `self` 的小数部分。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let x = 3.6_f128;
    /// let y = -3.6_f128;
    /// let abs_difference_x = (x.fract() - 0.6).abs();
    /// let abs_difference_y = (y.fract() - (-0.6)).abs();
    ///
    /// assert!(abs_difference_x <= f128::EPSILON);
    /// assert!(abs_difference_y <= f128::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f128", issue = "116909")]
    #[rustc_const_unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn fract(self) -> f128 {
        self - self.trunc()
    }

    /// 融合乘加（fused multiply-add，把乘法和加法合成一步完成的运算）。计算 `(self * a) + b`，并且只产生一次舍入（把结果取成近似值）
    /// 误差，所以结果比未融合的乘加更准确。
    ///
    /// 使用 `mul_add` *可能*比未融合的乘加性能更好，前提是
    /// 目标架构（程序要运行的那类处理器）有专门的 `fma` CPU 指令。不过，
    /// 情况并不总是这样，而且在很大程度上取决于设计
    /// 算法时有没有把特定的目标硬件考虑在内。
    ///
    /// # <a id="precision"></a>精度
    ///
    /// 此操作的结果保证是把无限精度的计算结果
    /// 舍入后得到的值。IEEE 754 把它规定为
    /// `fusedMultiplyAdd`，并且保证不会改变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let m = 10.0_f128;
    /// let x = 4.0_f128;
    /// let b = 60.0_f128;
    ///
    /// assert_eq!(m.mul_add(x, b), 100.0);
    /// assert_eq!(m * x + b, 100.0);
    ///
    /// let one_plus_eps = 1.0_f128 + f128::EPSILON;
    /// let one_minus_eps = 1.0_f128 - f128::EPSILON;
    /// let minus_one = -1.0_f128;
    ///
    /// // The exact result (1 + eps) * (1 - eps) = 1 - eps * eps.
    /// assert_eq!(one_plus_eps.mul_add(one_minus_eps, minus_one), -f128::EPSILON * f128::EPSILON);
    /// // Different rounding with the non-fused multiply and add.
    /// assert_eq!(one_plus_eps * one_minus_eps + minus_one, 0.0);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[doc(alias = "fmaf128", alias = "fusedMultiplyAdd")]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn mul_add(self, a: f128, b: f128) -> f128 {
        intrinsics::fma(self, a, b)
    }

    /// 计算 `(self * a) + b`，但舍入方式（怎么把结果取成近似值）并不确定。
    ///
    /// 这个运算和 [`mul_add`](Self::mul_add) 类似，但中间结果可能会
    /// 按不同的方式舍入，具体取决于实现。
    /// 这个操作要么作为一条融合乘加（fused multiply-add，把乘法和加法合成一步完成的运算）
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
    /// #![feature(f128)]
    /// #![feature(float_mul_add_relaxed)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// // When the fused and unfused operations round differently, either
    /// // result may be returned:
    /// // - 7.824090399073145653039910391751267e-37 is the fused result (one rounding)
    /// // - 1.5046327690525280101999827676444745e-36 is the unfused result (two roundings)
    /// let r = 0.1_f128.mul_add_relaxed(0.1_f128, -0.01_f128);
    /// assert!(
    ///     r == 7.824090399073145653039910391751267e-37
    ///         || r == 1.5046327690525280101999827676444745e-36
    /// );
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[doc(alias = "fmuladd")]
    #[unstable(feature = "float_mul_add_relaxed", issue = "151770")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub const fn mul_add_relaxed(self, a: f128, b: f128) -> f128 {
        intrinsics::fmuladd(self, a, b)
    }

    /// 计算欧几里得除法（Euclidean division，余数总为非负数的除法），它是与 `rem_euclid` 配套的方法。
    ///
    /// 它计算出整数 `n`，使得
    /// `self = n * rhs + self.rem_euclid(rhs)`。
    /// 换句话说，结果就是把 `self / rhs` 舍入（取近似值）后得到的整数 `n`，
    /// 并且满足 `self >= n * rhs`。
    ///
    /// # <a id="precision"></a>精度
    ///
    /// 此操作的结果保证是把无限精度的计算结果
    /// 舍入后得到的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let a: f128 = 7.0;
    /// let b = 4.0;
    /// assert_eq!(a.div_euclid(b), 1.0); // 7.0 > 4.0 * 1.0
    /// assert_eq!((-a).div_euclid(b), -2.0); // -7.0 >= 4.0 * -2.0
    /// assert_eq!(a.div_euclid(-b), -1.0); // 7.0 >= -4.0 * -1.0
    /// assert_eq!((-a).div_euclid(-b), 2.0); // -7.0 >= -4.0 * 2.0
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn div_euclid(self, rhs: f128) -> f128 {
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
    /// 然而，由于浮点数的舍入误差（取近似值时产生的误差），
    /// 可能会得到 `r == rhs.abs()` 的结果，这不符合数学上的定义，条件是
    /// `self` 的绝对值远小于 `rhs.abs()`，并且 `self < 0.0`。
    /// 这个结果并不在该函数的值域（codomain，函数所有可能取到的输出值）之内，但它是
    /// 实数里最接近的那个浮点数，因此满足下面的
    /// 性质 `self == self.div_euclid(rhs) * rhs + self.rem_euclid(rhs)`，
    /// 只不过是近似成立。
    ///
    /// # <a id="precision"></a>精度
    ///
    /// 此操作的结果保证是把无限精度的计算结果
    /// 舍入后得到的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f128)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let a: f128 = 7.0;
    /// let b = 4.0;
    /// assert_eq!(a.rem_euclid(b), 3.0);
    /// assert_eq!((-a).rem_euclid(b), 1.0);
    /// assert_eq!(a.rem_euclid(-b), 3.0);
    /// assert_eq!((-a).rem_euclid(-b), 1.0);
    /// // limitation due to round-off error
    /// assert!((-f128::EPSILON).rem_euclid(3.0) != 0.0);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[doc(alias = "modulo", alias = "mod")]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn rem_euclid(self, rhs: f128) -> f128 {
        let r = self % rhs;
        if r < 0.0 { r + rhs.abs() } else { r }
    }

    /// 求一个数的整数次幂（幂指的是同一个数连续相乘的结果）。
    ///
    /// 用这个函数通常比用 `powf` 更快。
    /// 它的舍入操作顺序可能和 `powf` 不同，
    /// 所以不保证两者的结果一致。
    ///
    /// 请注意，这个函数很特别：输入是 NaN（非数字）时，它也可能返回不是 NaN 的结果。比如
    /// `f128::powi(f128::NAN, 0)` 会返回 `1.0`。不过，如果某个输入是*信号*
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
    /// #![feature(f128)]
    /// # #[cfg(target_has_reliable_f128_math)] {
    ///
    /// let x = 2.0_f128;
    /// let abs_difference = (x.powi(2) - (x * x)).abs();
    /// assert!(abs_difference <= 1e-9);
    ///
    /// assert_eq!(f128::powi(f128::NAN, 0), 1.0);
    /// assert_eq!(f128::powi(0.0, 0), 1.0);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn powi(self, n: i32) -> f128 {
        intrinsics::powi(self, n)
    }

    /// 返回一个数的平方根。
    ///
    /// 如果 `self` 是 `-0.0` 以外的负数，则返回 NaN（非数字）。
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
    /// #![feature(f128)]
    /// # #[cfg(any(miri, target_has_reliable_f128_math))] { // Miri uses softfloats, always works
    ///
    /// let positive = 4.0_f128;
    /// let negative = -4.0_f128;
    /// let negative_zero = -0.0_f128;
    ///
    /// assert_eq!(positive.sqrt(), 2.0);
    /// assert!(negative.sqrt().is_nan());
    /// assert!(negative_zero.sqrt() == negative_zero);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "squareRoot")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f128", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn sqrt(self) -> f128 {
        intrinsics::sqrt(self)
    }
}
