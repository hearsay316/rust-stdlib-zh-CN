//! `f16` 半精度浮点类型的常量。
//!
//! *[另请参阅 `f16` 基本类型](primitive@f16)。*
//!
//! 数学上有重要意义的数在 `consts` 子模块里提供。

#![unstable(feature = "f16", issue = "116909")]
#![doc(test(attr(feature(cfg_target_has_reliable_f16_f128), expect(internal_features))))]

#[unstable(feature = "f16", issue = "116909")]
pub use core::f16::consts;

#[cfg(not(test))]
use crate::intrinsics;
#[cfg(not(test))]
use crate::sys::cmath;

#[cfg(not(test))]
#[doc(test(attr(allow(unused_features))))]
impl f16 {
    /// 求一个数的浮点数次幂。
    ///
    /// 注意，这个函数很特别：对于 NaN 输入，它可以返回不是 NaN 的结果。例如，
    /// `f16::powf(f16::NAN, 0.0)` 会返回 `1.0`。不过，如果某个输入是*会发信号的*
    /// NaN（signaling NaN），那么结果是不确定的：要么是一个 NaN，要么是
    /// 对应的静默 NaN（quiet NaN）会产生的结果。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = 2.0_f16;
    /// let abs_difference = (x.powf(2.0) - (x * x)).abs();
    /// assert!(abs_difference <= 1e-1);
    ///
    /// assert_eq!(f16::powf(1.0, f16::NAN), 1.0);
    /// assert_eq!(f16::powf(f16::NAN, 0.0), 1.0);
    /// assert_eq!(f16::powf(0.0, 0.0), 1.0);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn powf(self, n: f16) -> f16 {
        intrinsics::powf(self, n)
    }

    /// 返回 `e^(self)`（指数函数）。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let one = 1.0f16;
    /// // e^1
    /// let e = one.exp();
    ///
    /// // ln(e) - 1 == 0
    /// let abs_difference = (e.ln() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-2);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn exp(self) -> f16 {
        intrinsics::exp(self)
    }

    /// 返回 `2^(self)`。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let f = 2.0f16;
    ///
    /// // 2^2 - 4 == 0
    /// let abs_difference = (f.exp2() - 4.0).abs();
    ///
    /// assert!(abs_difference <= 1e-1);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn exp2(self) -> f16 {
        intrinsics::exp2(self)
    }

    /// 返回这个数的自然对数。
    ///
    /// 当这个数是负数时返回 NaN，当这个数是零时返回负无穷。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let one = 1.0f16;
    /// // e^1
    /// let e = one.exp();
    ///
    /// // ln(e) - 1 == 0
    /// let abs_difference = (e.ln() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-2);
    /// # }
    /// ```
    ///
    /// 非正的值：
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// assert_eq!(0_f16.ln(), f16::NEG_INFINITY);
    /// assert!((-42_f16).ln().is_nan());
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn ln(self) -> f16 {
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
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let five = 5.0f16;
    ///
    /// // log5(5) - 1 == 0
    /// let abs_difference = (five.log(5.0) - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-2);
    /// # }
    /// ```
    ///
    /// 非正的值：
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// assert_eq!(0_f16.log(10.0), f16::NEG_INFINITY);
    /// assert!((-42_f16).log(10.0).is_nan());
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn log(self, base: f16) -> f16 {
        self.ln() / base.ln()
    }

    /// 返回这个数以 2 为底的对数。
    ///
    /// 当这个数是负数时返回 NaN，当这个数是零时返回负无穷。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let two = 2.0f16;
    ///
    /// // log2(2) - 1 == 0
    /// let abs_difference = (two.log2() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-2);
    /// # }
    /// ```
    ///
    /// 非正的值：
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// assert_eq!(0_f16.log2(), f16::NEG_INFINITY);
    /// assert!((-42_f16).log2().is_nan());
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn log2(self) -> f16 {
        intrinsics::log2(self)
    }

    /// 返回这个数以 10 为底的对数。
    ///
    /// 当这个数是负数时返回 NaN，当这个数是零时返回负无穷。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let ten = 10.0f16;
    ///
    /// // log10(10) - 1 == 0
    /// let abs_difference = (ten.log10() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-2);
    /// # }
    /// ```
    ///
    /// 非正的值：
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// assert_eq!(0_f16.log10(), f16::NEG_INFINITY);
    /// assert!((-42_f16).log10().is_nan());
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn log10(self) -> f16 {
        intrinsics::log10(self)
    }

    /// 计算原点和欧几里得平面上的一个点（`x`，`y`）之间的
    /// 距离。等价地说，就是计算一个直角三角形的斜边长度，
    /// 这个直角三角形的另外两条边的长度是 `x.abs()` 和
    /// `y.abs()`。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `hypotf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = 2.0f16;
    /// let y = 3.0f16;
    ///
    /// // sqrt(x^2 + y^2)
    /// let abs_difference = (x.hypot(y) - (x.powi(2) + y.powi(2)).sqrt()).abs();
    ///
    /// assert!(abs_difference <= 1e-2);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn hypot(self, other: f16) -> f16 {
        cmath::hypotf(self as f32, other as f32) as f16
    }

    /// 计算一个数的正弦（单位是弧度）。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = std::f16::consts::FRAC_PI_2;
    ///
    /// let abs_difference = (x.sin() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-2);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn sin(self) -> f16 {
        intrinsics::sin(self)
    }

    /// 计算一个数的余弦（单位是弧度）。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = 2.0 * std::f16::consts::PI;
    ///
    /// let abs_difference = (x.cos() - 1.0).abs();
    ///
    /// assert!(abs_difference <= 1e-2);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn cos(self) -> f16 {
        intrinsics::cos(self)
    }

    /// 计算一个数的正切（单位是弧度）。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `tanf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = std::f16::consts::FRAC_PI_4;
    /// let abs_difference = (x.tan() - 1.0).abs();
    ///
    /// assert!(abs_difference <= f16::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn tan(self) -> f16 {
        cmath::tanf(self as f32) as f16
    }

    /// 计算一个数的反正弦。返回值是以弧度表示的，
    /// 范围是 [-pi/2, pi/2]；如果这个数超出了范围
    /// [-1, 1]，就返回 NaN。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `asinf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let f = std::f16::consts::FRAC_PI_4;
    ///
    /// // asin(sin(pi/2))
    /// let abs_difference = (f.sin().asin() - f).abs();
    ///
    /// assert!(abs_difference <= 1e-2);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "arcsin")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn asin(self) -> f16 {
        cmath::asinf(self as f32) as f16
    }

    /// 计算一个数的反余弦。返回值是以弧度表示的，
    /// 范围是 [0, pi]；如果这个数超出了范围
    /// [-1, 1]，就返回 NaN。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `acosf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let f = std::f16::consts::FRAC_PI_4;
    ///
    /// // acos(cos(pi/4))
    /// let abs_difference = (f.cos().acos() - std::f16::consts::FRAC_PI_4).abs();
    ///
    /// assert!(abs_difference <= 1e-2);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "arccos")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn acos(self) -> f16 {
        cmath::acosf(self as f32) as f16
    }

    /// 计算一个数的反正切。返回值是以弧度表示的，
    /// 范围是 [-pi/2, pi/2]；
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `atanf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let f = 1.0f16;
    ///
    /// // atan(tan(1))
    /// let abs_difference = (f.tan().atan() - 1.0).abs();
    ///
    /// assert!(abs_difference <= f16::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "arctan")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn atan(self) -> f16 {
        cmath::atanf(self as f32) as f16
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
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `atan2f`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// // Positive angles measured counter-clockwise
    /// // from positive x axis
    /// // -pi/4 radians (45 deg clockwise)
    /// let x1 = 3.0f16;
    /// let y1 = -3.0f16;
    ///
    /// // 3pi/4 radians (135 deg counter-clockwise)
    /// let x2 = -3.0f16;
    /// let y2 = 3.0f16;
    ///
    /// let abs_difference_1 = (y1.atan2(x1) - (-std::f16::consts::FRAC_PI_4)).abs();
    /// let abs_difference_2 = (y2.atan2(x2) - (3.0 * std::f16::consts::FRAC_PI_4)).abs();
    ///
    /// assert!(abs_difference_1 <= f16::EPSILON);
    /// assert!(abs_difference_2 <= f16::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn atan2(self, other: f16) -> f16 {
        cmath::atan2f(self as f32, other as f32) as f16
    }

    /// 同时计算数 `x` 的正弦和余弦。返回
    /// `(sin(x), cos(x))`。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 `(f16::sin(x),
    /// f16::cos(x))`。注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = std::f16::consts::FRAC_PI_4;
    /// let f = x.sin_cos();
    ///
    /// let abs_difference_0 = (f.0 - x.sin()).abs();
    /// let abs_difference_1 = (f.1 - x.cos()).abs();
    ///
    /// assert!(abs_difference_0 <= 1e-2);
    /// assert!(abs_difference_1 <= 1e-2);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "sincos")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub fn sin_cos(self) -> (f16, f16) {
        (self.sin(), self.cos())
    }

    /// 返回 `e^(self) - 1`，即使
    /// 这个数接近零也很精确。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `expm1f`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = 1e-4_f16;
    ///
    /// // for very small x, e^x is approximately 1 + x + x^2 / 2
    /// let approx = x + x * x / 2.0;
    /// let abs_difference = (x.exp_m1() - approx).abs();
    ///
    /// assert!(abs_difference < 1e-4);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn exp_m1(self) -> f16 {
        cmath::expm1f(self as f32) as f16
    }

    /// 返回 `ln(1+n)`（自然对数），比把
    /// 这些运算分开来做更精确。
    ///
    /// 当 `n < -1.0` 时返回 NaN，当 `n == -1.0` 时返回负无穷。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `log1pf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = 1e-4_f16;
    ///
    /// // for very small x, ln(1 + x) is approximately x - x^2 / 2
    /// let approx = x - x * x / 2.0;
    /// let abs_difference = (x.ln_1p() - approx).abs();
    ///
    /// assert!(abs_difference < 1e-4);
    /// # }
    /// ```
    ///
    /// 超出范围的值：
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// assert_eq!((-1.0_f16).ln_1p(), f16::NEG_INFINITY);
    /// assert!((-2.0_f16).ln_1p().is_nan());
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "log1p")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn ln_1p(self) -> f16 {
        cmath::log1pf(self as f32) as f16
    }

    /// 双曲正弦函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `sinhf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let e = std::f16::consts::E;
    /// let x = 1.0f16;
    ///
    /// let f = x.sinh();
    /// // Solving sinh() at 1 gives `(e^2-1)/(2e)`
    /// let g = ((e * e) - 1.0) / (2.0 * e);
    /// let abs_difference = (f - g).abs();
    ///
    /// assert!(abs_difference <= f16::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn sinh(self) -> f16 {
        cmath::sinhf(self as f32) as f16
    }

    /// 双曲余弦函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `coshf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let e = std::f16::consts::E;
    /// let x = 1.0f16;
    /// let f = x.cosh();
    /// // Solving cosh() at 1 gives this result
    /// let g = ((e * e) + 1.0) / (2.0 * e);
    /// let abs_difference = (f - g).abs();
    ///
    /// // Same result
    /// assert!(abs_difference <= f16::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn cosh(self) -> f16 {
        cmath::coshf(self as f32) as f16
    }

    /// 双曲正切函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `tanhf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let e = std::f16::consts::E;
    /// let x = 1.0f16;
    ///
    /// let f = x.tanh();
    /// // Solving tanh() at 1 gives `(1 - e^(-2))/(1 + e^(-2))`
    /// let g = (1.0 - e.powi(-2)) / (1.0 + e.powi(-2));
    /// let abs_difference = (f - g).abs();
    ///
    /// assert!(abs_difference <= f16::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn tanh(self) -> f16 {
        cmath::tanhf(self as f32) as f16
    }

    /// 反双曲正弦函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = 1.0f16;
    /// let f = x.sinh().asinh();
    ///
    /// let abs_difference = (f - x).abs();
    ///
    /// assert!(abs_difference <= f16::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "arcsinh")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn asinh(self) -> f16 {
        cmath::asinhf(self as f32) as f16
    }

    /// 反双曲余弦函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = 1.0f16;
    /// let f = x.cosh().acosh();
    ///
    /// let abs_difference = (f - x).abs();
    ///
    /// assert!(abs_difference <= f16::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "arccosh")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn acosh(self) -> f16 {
        cmath::acoshf(self as f32) as f16
    }

    /// 反双曲正切函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = std::f16::consts::FRAC_PI_6;
    /// let f = x.tanh().atanh();
    ///
    /// let abs_difference = (f - x).abs();
    ///
    /// assert!(abs_difference <= 0.01);
    /// # }
    /// ```
    #[inline]
    #[doc(alias = "arctanh")]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn atanh(self) -> f16 {
        0.5 * ((2.0 * self) / (1.0 - self)).ln_1p()
    }

    /// 伽马函数。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `tgammaf`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = 5.0f16;
    ///
    /// let abs_difference = (x.gamma() - 24.0).abs();
    ///
    /// assert!(abs_difference <= f16::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    // #[unstable(feature = "float_gamma", issue = "99842")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn gamma(self) -> f16 {
        cmath::tgammaf(self as f32) as f16
    }

    /// 伽马函数绝对值的自然对数。
    ///
    /// 元组里的整数部分表示伽马函数的符号。
    ///
    /// # <a id="unspecified-precision"></a>未规定的精度
    ///
    /// 这个函数的精度是不确定的。也就是说，它会因平台、
    /// Rust 版本而异，甚至在同一次运行中，这一次调用和下一次调用的结果也可能不同。
    ///
    /// 这个函数目前对应于 Unix 和 Windows 上 libc 里的 `lgamma_r`。
    /// 注意，将来这可能会变。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    ///
    /// let x = 2.0f16;
    ///
    /// let abs_difference = (x.ln_gamma().0 - 0.0).abs();
    ///
    /// assert!(abs_difference <= f16::EPSILON);
    /// # }
    /// ```
    #[inline]
    #[rustc_allow_incoherent_impl]
    #[unstable(feature = "f16", issue = "116909")]
    // #[unstable(feature = "float_gamma", issue = "99842")]
    #[must_use = "method returns a new number and does not mutate the original value"]
    pub fn ln_gamma(self) -> (f16, i32) {
        let mut signgamp: i32 = 0;
        let x = cmath::lgammaf_r(self as f32, &mut signgamp) as f16;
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
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    /// /// The error function relates what percent of a normal distribution lies
    /// /// within `x` standard deviations (scaled by `1/sqrt(2)`).
    /// fn within_standard_deviations(x: f16) -> f16 {
    ///     (x * std::f16::consts::FRAC_1_SQRT_2).erf() * 100.0
    /// }
    ///
    /// // 68% of a normal distribution is within one standard deviation
    /// assert!((within_standard_deviations(1.0) - 68.269).abs() < 0.1);
    /// // 95% of a normal distribution is within two standard deviations
    /// assert!((within_standard_deviations(2.0) - 95.450).abs() < 0.1);
    /// // 99.7% of a normal distribution is within three standard deviations
    /// assert!((within_standard_deviations(3.0) - 99.730).abs() < 0.1);
    /// # }
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "f16", issue = "116909")]
    // #[unstable(feature = "float_erf", issue = "136321")]
    #[inline]
    pub fn erf(self) -> f16 {
        cmath::erff(self as f32) as f16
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
    /// #![feature(f16)]
    /// # #[cfg(target_has_reliable_f16_math)] {
    /// let x: f16 = 0.123;
    ///
    /// let one = x.erf() + x.erfc();
    /// let abs_difference = (one - 1.0).abs();
    ///
    /// assert!(abs_difference <= f16::EPSILON);
    /// # }
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "method returns a new number and does not mutate the original value"]
    #[unstable(feature = "f16", issue = "116909")]
    // #[unstable(feature = "float_erf", issue = "136321")]
    #[inline]
    pub fn erfc(self) -> f16 {
        cmath::erfcf(self as f32) as f16
    }
}
