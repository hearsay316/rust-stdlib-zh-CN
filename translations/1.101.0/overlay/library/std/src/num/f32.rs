//! `f32` 单精度浮点类型的常量。
//!
//! *[另请参阅 `f32` 基本类型](primitive@f32)。*
//!
//! 数学上有重要意义的数在 `consts` 子模块里提供。
//!
//! 对于直接定义在这个模块里的常量
//! （和定义在 `consts` 子模块里的那些不同），
//! 新代码应该改用
//! 直接定义在 `f32` 类型上的关联常量。

#![stable(feature = "rust1", since = "1.0.0")]

#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use core::f32::{
    DIGITS, EPSILON, INFINITY, MANTISSA_DIGITS, MAX, MAX_10_EXP, MAX_EXP, MIN, MIN_10_EXP, MIN_EXP,
    MIN_POSITIVE, NAN, NEG_INFINITY, RADIX, consts,
};

#[cfg(not(test))]
use crate::intrinsics;
#[cfg(not(test))]
use crate::sys::cmath;

#[cfg(not(test))]
impl f32 {
    /// 返回小于或等于 `self` 的最大整数。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let f = 3.7_f32;
    /// let g = 3.0_f32;
    /// let h = -3.7_f32;
    ///
    /// assert_eq!(f.floor(), 3.0);
    /// assert_eq!(g.floor(), 3.0);
    /// assert_eq!(h.floor(), -4.0);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_round_methods", since = "1.90.0")]
    #[inline]
    pub const fn floor(self) -> f32 {
        core::f32::math::floor(self)
    }

    /// 返回大于或等于 `self` 的最小整数。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let f = 3.01_f32;
    /// let g = 4.0_f32;
    /// let h = -3.01_f32;
    ///
    /// assert_eq!(f.ceil(), 4.0);
    /// assert_eq!(g.ceil(), 4.0);
    /// assert_eq!(h.ceil(), -3.0);
    /// ```
    #[doc(alias = "ceiling")]
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_round_methods", since = "1.90.0")]
    #[inline]
    pub const fn ceil(self) -> f32 {
        core::f32::math::ceil(self)
    }

    /// 返回离 `self` 最近的整数。如果某个值正好在两个
    /// 整数的正中间，就向远离 `0.0` 的方向舍入。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// 在大多数硬件平台上，[`round_ties_even`](Self::round_ties_even) 可能执行得
    /// 比 `round` 快。如果两种舍入方法都适合你的场景，可以考虑使用 `round_ties_even`。
    /// 注意，对于正好在两个
    /// 整数正中间的值，这两个方法采用的舍入规则不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let f = 3.3_f32;
    /// let g = -3.3_f32;
    /// let h = -3.7_f32;
    /// let i = 3.5_f32;
    /// let j = 4.5_f32;
    ///
    /// assert_eq!(f.round(), 3.0);
    /// assert_eq!(g.round(), -3.0);
    /// assert_eq!(h.round(), -4.0);
    /// assert_eq!(i.round(), 4.0);
    /// assert_eq!(j.round(), 5.0);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_round_methods", since = "1.90.0")]
    #[inline]
    pub const fn round(self) -> f32 {
        core::f32::math::round(self)
    }

    /// 返回离一个数最近的整数。对于正中间的情况，舍入到
    /// 最低位数字是偶数的那个数。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let f = 3.3_f32;
    /// let g = -3.3_f32;
    /// let h = 3.5_f32;
    /// let i = 4.5_f32;
    ///
    /// assert_eq!(f.round_ties_even(), 3.0);
    /// assert_eq!(g.round_ties_even(), -3.0);
    /// assert_eq!(h.round_ties_even(), 4.0);
    /// assert_eq!(i.round_ties_even(), 4.0);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "round_ties_even", since = "1.77.0")]
    #[rustc_const_stable(feature = "const_float_round_methods", since = "1.90.0")]
    #[inline]
    pub const fn round_ties_even(self) -> f32 {
        core::f32::math::round_ties_even(self)
    }

    /// 返回 `self` 的整数部分。
    /// 这意味着非整数总是向零的方向截断。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let f = 3.7_f32;
    /// let g = 3.0_f32;
    /// let h = -3.7_f32;
    ///
    /// assert_eq!(f.trunc(), 3.0);
    /// assert_eq!(g.trunc(), 3.0);
    /// assert_eq!(h.trunc(), -3.0);
    /// ```
    #[doc(alias = "truncate")]
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_round_methods", since = "1.90.0")]
    #[inline]
    pub const fn trunc(self) -> f32 {
        core::f32::math::trunc(self)
    }

    /// 返回 `self` 的小数部分。
    ///
    /// 这个函数总是返回精确的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 3.6_f32;
    /// let y = -3.6_f32;
    /// let abs_difference_x = (x.fract() - 0.6).abs();
    /// let abs_difference_y = (y.fract() - (-0.6)).abs();
    ///
    /// assert!(abs_difference_x <= f32::EPSILON);
    /// assert!(abs_difference_y <= f32::EPSILON);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_float_round_methods", since = "1.90.0")]
    #[inline]
    pub const fn fract(self) -> f32 {
        core::f32::math::fract(self)
    }

    /// 融合乘加（fused multiply-add）。计算 `(self * a) + b`，只产生一次
    /// 舍入误差，所以结果比非融合的乘加更精确。
    ///
    /// 使用 `mul_add` *可能*比非融合的乘加性能更好，前提是
    /// 目标架构有专门的 `fma` CPU 指令。不过，
    /// 情况并不总是如此，这在很大程度上取决于
    /// 设计算法时是否针对特定的目标硬件做了考虑。
    ///
    /// # <a id="precision"></a>精度
    ///
    /// 这个操作的结果保证是
    /// 无限精度结果经过舍入后的值。IEEE 754 把它规定为
    /// `fusedMultiplyAdd`，而且保证不会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let m = 10.0_f32;
    /// let x = 4.0_f32;
    /// let b = 60.0_f32;
    ///
    /// assert_eq!(m.mul_add(x, b), 100.0);
    /// assert_eq!(m * x + b, 100.0);
    ///
    /// let one_plus_eps = 1.0_f32 + f32::EPSILON;
    /// let one_minus_eps = 1.0_f32 - f32::EPSILON;
    /// let minus_one = -1.0_f32;
    ///
    /// // The exact result (1 + eps) * (1 - eps) = 1 - eps * eps.
    /// assert_eq!(one_plus_eps.mul_add(one_minus_eps, minus_one), -f32::EPSILON * f32::EPSILON);
    /// // Different rounding with the non-fused multiply and add.
    /// assert_eq!(one_plus_eps * one_minus_eps + minus_one, 0.0);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[doc(alias = "fmaf", alias = "fusedMultiplyAdd")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    #[rustc_const_stable(feature = "const_mul_add", since = "1.94.0")]
    pub const fn mul_add(self, a: f32, b: f32) -> f32 {
        core::f32::math::mul_add(self, a, b)
    }

    /// 计算欧几里得除法，也就是和 `rem_euclid` 配对的方法。
    ///
    /// 它计算出满足下面式子的整数 `n`：
    /// `self = n * rhs + self.rem_euclid(rhs)`。
    /// 换句话说，结果就是 `self / rhs` 舍入到某个整数 `n`，
    /// 使得 `self >= n * rhs`。
    ///
    /// # <a id="precision"></a>精度
    ///
    /// 这个操作的结果保证是
    /// 无限精度结果经过舍入后的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a: f32 = 7.0;
    /// let b = 4.0;
    /// assert_eq!(a.div_euclid(b), 1.0); // 7.0 > 4.0 * 1.0
    /// assert_eq!((-a).div_euclid(b), -2.0); // -7.0 >= 4.0 * -2.0
    /// assert_eq!(a.div_euclid(-b), -1.0); // 7.0 >= -4.0 * -1.0
    /// assert_eq!((-a).div_euclid(-b), 2.0); // -7.0 >= -4.0 * 2.0
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[inline]
    #[stable(feature = "euclidean_division", since = "1.38.0")]
    pub fn div_euclid(self, rhs: f32) -> f32 {
        core::f32::math::div_euclid(self, rhs)
    }

    /// 计算 `self` 除以
    /// `rhs` 时最小的非负余数。
    ///
    /// 具体来说，在大多数情况下，返回值 `r` 满足 `0.0 <= r < rhs.abs()`。不过，由于浮点舍入误差，
    /// 结果可能是
    /// `r == rhs.abs()`，违反了数学定义，这种情况发生在
    /// `self` 的绝对值比 `rhs.abs()` 小得多并且 `self < 0.0` 的时候。
    /// 这个结果不属于这个函数的值域（codomain，所有可能的输出组成的集合），但它是
    /// 实数里最接近的浮点数，因此近似地满足
    /// `self == self.div_euclid(rhs) * rhs + self.rem_euclid(rhs)`
    /// 这个性质。
    ///
    /// # <a id="precision"></a>精度
    ///
    /// 这个操作的结果保证是
    /// 无限精度结果经过舍入后的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a: f32 = 7.0;
    /// let b = 4.0;
    /// assert_eq!(a.rem_euclid(b), 3.0);
    /// assert_eq!((-a).rem_euclid(b), 1.0);
    /// assert_eq!(a.rem_euclid(-b), 3.0);
    /// assert_eq!((-a).rem_euclid(-b), 1.0);
    /// // limitation due to round-off error
    /// assert!((-f32::EPSILON).rem_euclid(3.0) != 0.0);
    /// ```
    #[doc(alias = "modulo", alias = "mod")]
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[inline]
    #[stable(feature = "euclidean_division", since = "1.38.0")]
    pub fn rem_euclid(self, rhs: f32) -> f32 {
        core::f32::math::rem_euclid(self, rhs)
    }

    /// 求一个数的整数次幂。
    ///
    /// 使用这个函数通常比使用 `powf` 快。
    /// 它的舍入操作顺序可能和 `powf` 不同，
    /// 所以不保证两者的结果一致。
    ///
    /// 注意，这个函数很特别：对于 NaN 输入，它可以返回不是 NaN 的结果。例如，
    /// `f32::powi(f32::NAN, 0)` 会返回 `1.0`。不过，如果某个输入是*会发信号的*
    /// NaN（signaling NaN），那么结果是不确定的：要么是一个 NaN，要么是
    /// 对应的静默 NaN（quiet NaN）会产生的结果。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 2.0_f32;
    /// let abs_difference = (x.powi(2) - (x * x)).abs();
    /// assert!(abs_difference <= 1e-5);
    ///
    /// assert_eq!(f32::powi(f32::NAN, 0), 1.0);
    /// assert_eq!(f32::powi(0.0, 0), 1.0);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn powi(self, n: i32) -> f32 {
        core::f32::math::powi(self, n)
    }

    /// 求一个数的浮点数次幂。
    ///
    /// 注意，这个函数很特别：对于 NaN 输入，它可以返回不是 NaN 的结果。例如，
    /// `f32::powf(f32::NAN, 0.0)` 会返回 `1.0`。不过，如果某个输入是*会发信号的*
    /// NaN（signaling NaN），那么结果是不确定的：要么是一个 NaN，要么是
    /// 对应的静默 NaN（quiet NaN）会产生的结果。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 2.0_f32;
    /// let abs_difference = (x.powf(2.0) - (x * x)).abs();
    /// assert!(abs_difference <= 1e-5);
    ///
    /// assert_eq!(f32::powf(1.0, f32::NAN), 1.0);
    /// assert_eq!(f32::powf(f32::NAN, 0.0), 1.0);
    /// assert_eq!(f32::powf(0.0, 0.0), 1.0);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn powf(self, n: f32) -> f32 {
        intrinsics::powf(self, n)
    }

    /// 返回一个数的平方根。
    ///
    /// 如果 `self` 是除 `-0.0` 以外的负数，就返回 NaN。
    ///
    /// # <a id="precision"></a>精度
    ///
    /// 这个操作的结果保证是
    /// 无限精度结果经过舍入后的值。IEEE 754 把它规定为 `squareRoot`，
    /// 而且保证不会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let positive = 4.0_f32;
    /// let negative = -4.0_f32;
    /// let negative_zero = -0.0_f32;
    ///
    /// assert_eq!(positive.sqrt(), 2.0);
    /// assert!(negative.sqrt().is_nan());
    /// assert!(negative_zero.sqrt() == negative_zero);
    /// ```
    #[doc(alias = "squareRoot")]
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn sqrt(self) -> f32 {
        core::f32::math::sqrt(self)
    }

    /// 返回 `e^(self)`（指数函数）。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let one = 1.0f32;
    /// // e^1
    /// let e = one.exp();
    ///
    /// // ln(e) - 1 == 0
    /// let abs_difference = (e.ln() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn exp(self) -> f32 {
        intrinsics::exp(self)
    }

    /// 返回 `2^(self)`。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let f = 2.0f32;
    ///
    /// // 2^2 - 4 == 0
    /// let abs_difference = (f.exp2() - 4.0).abs();
    ///
    /// assert!(abs_difference <= 1e-5);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn exp2(self) -> f32 {
        intrinsics::exp2(self)
    }

    /// 返回这个数的自然对数。
    ///
    /// 当这个数是负数时返回 NaN，当这个数是零时返回负无穷。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let one = 1.0f32;
    /// // e^1
    /// let e = one.exp();
    ///
    /// // ln(e) - 1 == 0
    /// let abs_difference = (e.ln() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    ///
    /// 非正的值：
    /// ```
    /// assert_eq!(0_f32.ln(), f32::NEG_INFINITY);
    /// assert!((-42_f32).ln().is_nan());
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn ln(self) -> f32 {
        intrinsics::log(self)
    }

    /// 返回这个数以任意底数的对数。
    ///
    /// 当这个数是负数时返回 NaN，当这个数是零时返回负无穷。
    ///
    /// 由于实现细节的原因，结果可能没有被正确舍入；
    /// 对于以 2 为底，`self.log2()` 能给出更精确的结果，
    /// 对于以 10 为底，`self.log10()` 能给出更精确的结果。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let five = 5.0f32;
    ///
    /// // log5(5) - 1 == 0
    /// let abs_difference = (five.log(5.0) - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    ///
    /// 非正的值：
    /// ```
    /// assert_eq!(0_f32.log(10.0), f32::NEG_INFINITY);
    /// assert!((-42_f32).log(10.0).is_nan());
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn log(self, base: f32) -> f32 {
        self.ln() / base.ln()
    }

    /// 返回这个数以 2 为底的对数。
    ///
    /// 当这个数是负数时返回 NaN，当这个数是零时返回负无穷。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let two = 2.0f32;
    ///
    /// // log2(2) - 1 == 0
    /// let abs_difference = (two.log2() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    ///
    /// 非正的值：
    /// ```
    /// assert_eq!(0_f32.log2(), f32::NEG_INFINITY);
    /// assert!((-42_f32).log2().is_nan());
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn log2(self) -> f32 {
        intrinsics::log2(self)
    }

    /// 返回这个数以 10 为底的对数。
    ///
    /// 当这个数是负数时返回 NaN，当这个数是零时返回负无穷。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let ten = 10.0f32;
    ///
    /// // log10(10) - 1 == 0
    /// let abs_difference = (ten.log10() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    ///
    /// 非正的值：
    /// ```
    /// assert_eq!(0_f32.log10(), f32::NEG_INFINITY);
    /// assert!((-42_f32).log10().is_nan());
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn log10(self) -> f32 {
        intrinsics::log10(self)
    }

    /// 两个数的正差。
    ///
    /// * 如果 `self <= other`：`0.0`
    /// * 否则：`self - other`
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `fdimf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 3.0f32;
    /// let y = -3.0f32;
    ///
    /// let abs_difference_x = (x.abs_sub(1.0) - 2.0).abs();
    /// let abs_difference_y = (y.abs_sub(1.0) - 0.0).abs();
    ///
    /// assert!(abs_difference_x <= 1e-6);
    /// assert!(abs_difference_y <= 1e-6);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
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
    pub fn abs_sub(self, other: f32) -> f32 {
        #[allow(deprecated)]
        core::f32::math::abs_sub(self, other)
    }

    /// 返回一个数的立方根。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `cbrtf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 8.0f32;
    ///
    /// // x^(1/3) - 2 == 0
    /// let abs_difference = (x.cbrt() - 2.0).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn cbrt(self) -> f32 {
        core::f32::math::cbrt(self)
    }

    /// 计算原点和欧几里得平面上的一个点（`x`，`y`）之间的
    /// 距离。等价地说，就是计算一个直角三角形的斜边长度，
    /// 这个直角三角形的另外两条边的长度是 `x.abs()` 和
    /// `y.abs()`。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `hypotf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 2.0f32;
    /// let y = 3.0f32;
    ///
    /// // sqrt(x^2 + y^2)
    /// let abs_difference = (x.hypot(y) - (x.powi(2) + y.powi(2)).sqrt()).abs();
    ///
    /// assert!(abs_difference <= 1e-5);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn hypot(self, other: f32) -> f32 {
        cmath::hypotf(self, other)
    }

    /// 计算一个数的正弦（单位是弧度）。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = std::f32::consts::FRAC_PI_2;
    ///
    /// let abs_difference = (x.sin() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn sin(self) -> f32 {
        intrinsics::sin(self)
    }

    /// 计算一个数的余弦（单位是弧度）。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 2.0 * std::f32::consts::PI;
    ///
    /// let abs_difference = (x.cos() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn cos(self) -> f32 {
        intrinsics::cos(self)
    }

    /// 计算一个数的正切（单位是弧度）。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `tanf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = std::f32::consts::FRAC_PI_4;
    /// let abs_difference = (x.tan() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn tan(self) -> f32 {
        cmath::tanf(self)
    }

    /// 计算一个数的反正弦。返回值是以弧度表示的，
    /// 范围是 [-pi/2, pi/2]；如果这个数超出了范围
    /// [-1, 1]，就返回 NaN。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `asinf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let f = std::f32::consts::FRAC_PI_4;
    ///
    /// // asin(sin(pi/2))
    /// let abs_difference = (f.sin().asin() - f).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[doc(alias = "arcsin")]
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn asin(self) -> f32 {
        cmath::asinf(self)
    }

    /// 计算一个数的反余弦。返回值是以弧度表示的，
    /// 范围是 [0, pi]；如果这个数超出了范围
    /// [-1, 1]，就返回 NaN。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `acosf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let f = std::f32::consts::FRAC_PI_4;
    ///
    /// // acos(cos(pi/4))
    /// let abs_difference = (f.cos().acos() - std::f32::consts::FRAC_PI_4).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[doc(alias = "arccos")]
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn acos(self) -> f32 {
        cmath::acosf(self)
    }

    /// 计算一个数的反正切。返回值是以弧度表示的，
    /// 范围是 [-pi/2, pi/2]；
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `atanf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let f = 1.0f32;
    ///
    /// // atan(tan(1))
    /// let abs_difference = (f.tan().atan() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[doc(alias = "arctan")]
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn atan(self) -> f32 {
        cmath::atanf(self)
    }

    /// 计算 `self`（`y`）和 `other`（`x`）的四象限反正切，单位是弧度。
    ///
    ///  | `x`     | `y`     | 分段定义             | 范围          |
    ///  |---------|---------|----------------------|---------------|
    ///  | `>= +0` | `>= +0` | `arctan(y/x)`        | `[+0, +pi/2]` |
    ///  | `>= +0` | `<= -0` | `arctan(y/x)`        | `[-pi/2, -0]` |
    ///  | `<= -0` | `>= +0` | `arctan(y/x) + pi`   | `[+pi/2, +pi]`|
    ///  | `<= -0` | `<= -0` | `arctan(y/x) - pi`   | `[-pi, -pi/2]`|
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `atan2f`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // Positive angles measured counter-clockwise
    /// // from positive x axis
    /// // -pi/4 radians (45 deg clockwise)
    /// let x1 = 3.0f32;
    /// let y1 = -3.0f32;
    ///
    /// // 3pi/4 radians (135 deg counter-clockwise)
    /// let x2 = -3.0f32;
    /// let y2 = 3.0f32;
    ///
    /// let abs_difference_1 = (y1.atan2(x1) - (-std::f32::consts::FRAC_PI_4)).abs();
    /// let abs_difference_2 = (y2.atan2(x2) - (3.0 * std::f32::consts::FRAC_PI_4)).abs();
    ///
    /// assert!(abs_difference_1 <= 1e-5);
    /// assert!(abs_difference_2 <= 1e-5);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn atan2(self, other: f32) -> f32 {
        cmath::atan2f(self, other)
    }

    /// 同时计算数 `x` 的正弦和余弦。返回
    /// `(sin(x), cos(x))`。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 `(f32::sin(x),
    /// f32::cos(x))`。注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = std::f32::consts::FRAC_PI_4;
    /// let f = x.sin_cos();
    ///
    /// let abs_difference_0 = (f.0 - x.sin()).abs();
    /// let abs_difference_1 = (f.1 - x.cos()).abs();
    ///
    /// assert!(abs_difference_0 <= 1e-4);
    /// assert!(abs_difference_1 <= 1e-4);
    /// ```
    #[doc(alias = "sincos")]
    #[rustc_allow_incoherent_impl]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub fn sin_cos(self) -> (f32, f32) {
        (self.sin(), self.cos())
    }

    /// 返回 `e^(self) - 1`，即使
    /// 这个数接近零也很精确。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `expm1f`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 1e-8_f32;
    ///
    /// // for very small x, e^x is approximately 1 + x + x^2 / 2
    /// let approx = x + x * x / 2.0;
    /// let abs_difference = (x.exp_m1() - approx).abs();
    ///
    /// assert!(abs_difference < 1e-10);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn exp_m1(self) -> f32 {
        cmath::expm1f(self)
    }

    /// 返回 `ln(1+n)`（自然对数），比把
    /// 这些运算分开来做更精确。
    ///
    /// 当 `n < -1.0` 时返回 NaN，当 `n == -1.0` 时返回负无穷。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `log1pf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 1e-8_f32;
    ///
    /// // for very small x, ln(1 + x) is approximately x - x^2 / 2
    /// let approx = x - x * x / 2.0;
    /// let abs_difference = (x.ln_1p() - approx).abs();
    ///
    /// assert!(abs_difference < 1e-10);
    /// ```
    ///
    /// 超出范围的值：
    /// ```
    /// assert_eq!((-1.0_f32).ln_1p(), f32::NEG_INFINITY);
    /// assert!((-2.0_f32).ln_1p().is_nan());
    /// ```
    #[doc(alias = "log1p")]
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn ln_1p(self) -> f32 {
        cmath::log1pf(self)
    }

    /// 双曲正弦函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `sinhf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let e = std::f32::consts::E;
    /// let x = 1.0f32;
    ///
    /// let f = x.sinh();
    /// // Solving sinh() at 1 gives `(e^2-1)/(2e)`
    /// let g = ((e * e) - 1.0) / (2.0 * e);
    /// let abs_difference = (f - g).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn sinh(self) -> f32 {
        cmath::sinhf(self)
    }

    /// 双曲余弦函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `coshf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let e = std::f32::consts::E;
    /// let x = 1.0f32;
    /// let f = x.cosh();
    /// // Solving cosh() at 1 gives this result
    /// let g = ((e * e) + 1.0) / (2.0 * e);
    /// let abs_difference = (f - g).abs();
    ///
    /// // Same result
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn cosh(self) -> f32 {
        cmath::coshf(self)
    }

    /// 双曲正切函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `tanhf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let e = std::f32::consts::E;
    /// let x = 1.0f32;
    ///
    /// let f = x.tanh();
    /// // Solving tanh() at 1 gives `(1 - e^(-2))/(1 + e^(-2))`
    /// let g = (1.0 - e.powi(-2)) / (1.0 + e.powi(-2));
    /// let abs_difference = (f - g).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn tanh(self) -> f32 {
        cmath::tanhf(self)
    }

    /// 反双曲正弦函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 1.0f32;
    /// let f = x.sinh().asinh();
    ///
    /// let abs_difference = (f - x).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[doc(alias = "arcsinh")]
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn asinh(self) -> f32 {
        cmath::asinhf(self)
    }

    /// 反双曲余弦函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 1.0f32;
    /// let f = x.cosh().acosh();
    ///
    /// let abs_difference = (f - x).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[doc(alias = "arccosh")]
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn acosh(self) -> f32 {
        cmath::acoshf(self)
    }

    /// 反双曲正切函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = std::f32::consts::FRAC_PI_6;
    /// let f = x.tanh().atanh();
    ///
    /// let abs_difference = (f - x).abs();
    ///
    /// assert!(abs_difference <= 1e-5);
    /// ```
    #[doc(alias = "arctanh")]
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn atanh(self) -> f32 {
        0.5 * ((2.0 * self) / (1.0 - self)).ln_1p()
    }

    /// 伽马函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `tgammaf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(float_gamma)]
    /// let x = 5.0f32;
    ///
    /// let abs_difference = (x.gamma() - 24.0).abs();
    ///
    /// assert!(abs_difference <= 1e-5);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "float_gamma", issue = "99842")]
    #[inline]
    pub fn gamma(self) -> f32 {
        cmath::tgammaf(self)
    }

    /// 伽马函数绝对值的自然对数。
    ///
    /// 元组里的整数部分表示伽马函数的符号。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、Rust 版本而异，
    /// 甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `lgamma_r`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(float_gamma)]
    /// let x = 2.0f32;
    ///
    /// let abs_difference = (x.ln_gamma().0 - 0.0).abs();
    ///
    /// assert!(abs_difference <= f32::EPSILON);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "float_gamma", issue = "99842")]
    #[inline]
    pub fn ln_gamma(self) -> (f32, i32) {
        let mut signgamp: i32 = 0;
        let x = cmath::lgammaf_r(self, &mut signgamp);
        (x, signgamp)
    }

    /// 误差函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `erff`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(float_erf)]
    /// /// The error function relates what percent of a normal distribution lies
    /// /// within `x` standard deviations (scaled by `1/sqrt(2)`).
    /// fn within_standard_deviations(x: f32) -> f32 {
    ///     (x * std::f32::consts::FRAC_1_SQRT_2).erf() * 100.0
    /// }
    ///
    /// // 68% of a normal distribution is within one standard deviation
    /// assert!((within_standard_deviations(1.0) - 68.269).abs() < 0.01);
    /// // 95% of a normal distribution is within two standard deviations
    /// assert!((within_standard_deviations(2.0) - 95.450).abs() < 0.01);
    /// // 99.7% of a normal distribution is within three standard deviations
    /// assert!((within_standard_deviations(3.0) - 99.730).abs() < 0.01);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "float_erf", issue = "136321")]
    #[inline]
    pub fn erf(self) -> f32 {
        cmath::erff(self)
    }

    /// 互补误差函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `erfcf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(float_erf)]
    /// let x: f32 = 0.123;
    ///
    /// let one = x.erf() + x.erfc();
    /// let abs_difference = (one - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-6);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "float_erf", issue = "136321")]
    #[inline]
    pub fn erfc(self) -> f32 {
        cmath::erfcf(self)
    }
}
