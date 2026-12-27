use crate::num::imp::libm::complex::*;
use crate::ops::{Add, Div, Mul, Neg, Sub};

/// 以直角坐标形式（rectangular form，也就是写成“实部 + 虚部”的形式）表示的[复数][complex number]。
///
/// # <a id="basic-operations"></a>基本运算
///
/// 当 `T` 支持加法、减法和取负时，`Complex<T>` 也支持这些运算。求共轭（conjugation，也就是把虚部的正负号反过来）
/// 则要求 `T` 支持取负。
///
/// ```
/// #![feature(complex_numbers)]
///
/// use std::num::Complex;
///
/// let x = Complex { re: 5.0, im: 9.0 };
/// let y = Complex::new(2.0, 3.0);
///
/// // Scalar addition and subtraction operate on the real component.
/// assert_eq!(x + 1.0, Complex::new(6.0, 9.0));
/// assert_eq!(x - 1.0, Complex::new(4.0, 9.0));
///
/// // Complex addition and subtraction operate on each component separately.
/// assert_eq!(x + y, Complex::new(7.0, 12.0));
/// assert_eq!(x - y, Complex::new(3.0, 6.0));
///
/// // Negation occurs on both components.
/// // Geometrically this is a rotation by 180 degrees.
/// assert_eq!(-x, Complex::new(-5.0, -9.0));
///
/// // The conjugate negates only the imaginary component.
/// // Geometrically this is a reflection across the real axis.
/// assert_eq!(x.conjugate(), Complex::new(5.0, -9.0));
/// ```
///
/// # <a id="complex-multiplication-and-division-of-floating-points"></a>浮点复数的乘法和除法
///
/// 乘法和除法按照教科书上的公式来做，只是它们会试图
/// 修正计算过程中间步骤的溢出（结果超出了能表示的范围）。
///
/// 这种做法和 C 标准是一致的，不过这个标准并没有明确规定应该在什么时候
/// 对输出进行修正。因此，确切的输出可能随平台的不同而不同。
///
/// ```
/// #![feature(complex_numbers)]
///
/// use std::num::Complex;
///
/// assert_eq!(Complex::new(1.0, 2.0) * Complex::new(3.0, 4.0), Complex::new(-5.0, 10.0));
/// assert_eq!(Complex::new(2.0, 11.0) / Complex::new(2.0, 1.0), Complex::new(3.0, 4.0));
///
/// // The textbook algorithm would return NaN + NaNi for these inputs.
/// assert_eq!(
///     Complex::new(1.0, 0.0) * Complex::new(f64::INFINITY, f64::INFINITY),
///     Complex::new(f64::INFINITY, f64::INFINITY)
/// );
/// assert_eq!(
///     Complex::new(1.0, 1.0) / Complex::new(f64::INFINITY, 0.0),
///     Complex::new(0.0, 0.0)
/// );
/// ```
///
/// # <a id="ffi-compatibility"></a>FFI 兼容性
///
/// 下面这些类型保证在布局（数据在内存里怎样排布）和 ABI（二进制接口，编译好的代码之间互相调用、传递数据时要遵守的约定）两方面，都与平台上的 `_Complex` 完全一致：
///
/// - `Complex<`[`c_float`]`>`
/// - `Complex<`[`c_double`]`>`
///
/// 对于其他任何 `Complex<T>`，都不保证 ABI 兼容。
///
/// [complex number]: https://en.wikipedia.org/wiki/Complex_number
/// [`c_float`]: crate::ffi::c_float
/// [`c_double`]: crate::ffi::c_double
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[unstable(feature = "complex_numbers", issue = "154023")]
#[repr(C)]
#[lang = "complex"]
pub struct Complex<T> {
    /// 实部。
    pub re: T,
    /// 虚部。
    pub im: T,
}

#[unstable(feature = "complex_numbers", issue = "154023")]
impl<T> Complex<T> {
    /// 用一个实部和一个虚部创建一个新的复数。
    #[must_use]
    pub const fn new(re: T, im: T) -> Complex<T> {
        Complex { re, im }
    }
}

#[unstable(feature = "complex_numbers", issue = "154023")]
impl<T: Default> Default for Complex<T> {
    fn default() -> Self {
        Self { re: Default::default(), im: Default::default() }
    }
}

#[unstable(feature = "complex_numbers", issue = "154023")]
impl<T> Complex<T>
where
    T: Neg<Output = T>,
{
    /// 复数的共轭复数（complex conjugate）。
    ///
    /// `a + bi` 的共轭是 `a - bi`：也就是把虚部取负。
    /// 从几何上看，这是关于实轴的一次镜像对称。
    ///
    /// ```
    /// #![feature(complex_numbers)]
    ///
    /// use std::num::Complex;
    ///
    /// assert_eq!(Complex::new(3.0, 2.0).conjugate(), Complex::new(3.0, -2.0));
    /// assert_eq!(Complex::new(-3.0, -2.0).conjugate(), Complex::new(-3.0, 2.0));
    /// ```
    #[must_use]
    pub fn conjugate(self) -> Self {
        Complex { re: self.re, im: -self.im }
    }
}

#[unstable(feature = "complex_numbers", issue = "154023")]
impl<T: Neg> Neg for Complex<T> {
    type Output = Complex<T::Output>;

    /// 对复数取负。
    ///
    /// `a + bi` 取负后是 `-a - bi`：实部和虚部都取负。
    /// 从几何上看，这是旋转 180°。
    ///
    /// ```
    /// #![feature(complex_numbers)]
    ///
    /// use std::num::Complex;
    ///
    /// assert_eq!(-Complex::new(3.0, 2.0), Complex::new(-3.0, -2.0));
    /// ```
    fn neg(self) -> Self::Output {
        Complex::new(-self.re, -self.im)
    }
}

#[unstable(feature = "complex_numbers", issue = "154023")]
impl<T: Add> Add<Self> for Complex<T> {
    type Output = Complex<T::Output>;

    /// 复数加法分别作用于实部和虚部。
    ///
    /// ```
    /// #![feature(complex_numbers)]
    ///
    /// use std::num::Complex;
    ///
    /// assert_eq!(Complex::new(2.0, 3.0) + Complex::new(5.0, 9.0), Complex::new(7.0, 12.0));
    /// ```
    fn add(self, rhs: Self) -> Self::Output {
        Complex::new(self.re + rhs.re, self.im + rhs.im)
    }
}

#[unstable(feature = "complex_numbers", issue = "154023")]
impl<T: Add<Output = T>> Add<T> for Complex<T> {
    type Output = Complex<T::Output>;

    /// 与标量（普通数）相加时，只对实部进行运算。
    ///
    /// ```
    /// #![feature(complex_numbers)]
    ///
    /// use std::num::Complex;
    ///
    /// assert_eq!(Complex::new(2.0, 3.0) + 10.0, Complex::new(12.0, 3.0));
    /// ```
    fn add(self, rhs: T) -> Self::Output {
        Complex::new(self.re + rhs, self.im)
    }
}

#[unstable(feature = "complex_numbers", issue = "154023")]
impl<T: Sub> Sub<Self> for Complex<T> {
    type Output = Complex<T::Output>;

    /// 复数减法分别作用于实部和虚部。
    ///
    /// ```
    /// #![feature(complex_numbers)]
    ///
    /// use std::num::Complex;
    ///
    /// assert_eq!(Complex::new(2.0, 3.0) - Complex::new(5.0, 9.0), Complex::new(-3.0, -6.0));
    /// ```
    fn sub(self, rhs: Self) -> Self::Output {
        Complex::new(self.re - rhs.re, self.im - rhs.im)
    }
}

#[unstable(feature = "complex_numbers", issue = "154023")]
impl<T: Sub<Output = T>> Sub<T> for Complex<T> {
    type Output = Complex<T::Output>;

    /// 与标量（普通数）相减时，只对实部进行运算。
    ///
    /// ```
    /// #![feature(complex_numbers)]
    ///
    /// use std::num::Complex;
    ///
    /// assert_eq!(Complex::new(2.0, 3.0) - 10.0, Complex::new(-8.0, 3.0));
    /// ```
    fn sub(self, rhs: T) -> Self::Output {
        Complex::new(self.re - rhs, self.im)
    }
}

macro_rules! impl_complex_mul_div {
    ($ty:ty, $mul:ident, $div:ident) => {
        #[unstable(feature = "complex_numbers", issue = "154023")]
        impl Mul for Complex<$ty> {
            type Output = Self;

            #[inline]
            fn mul(self, rhs: Self) -> Self::Output {
                let Complex { re: a, im: b } = self;
                let Complex { re: c, im: d } = rhs;

                let ac = a * c;
                let bd = b * d;
                let ad = a * d;
                let bc = b * c;

                let z = Complex::new(ac - bd, ad + bc);

                // Only call the libcall when both components are NaN.
                //
                // The naive algorithm would return NaN + NaNi for an input like
                // (1 + 0i) * (inf + infi). The libcall instead returns inf + infi.
                //
                // We duplicate the fast path here so that it can be inlined. We use a libcall
                // for the NaN correction to reduce the size of `core`.
                if z.re.is_nan() && z.im.is_nan() {
                    crate::hint::cold_path();
                    $mul(a, b, c, d)
                } else {
                    z
                }
            }
        }

        #[unstable(feature = "complex_numbers", issue = "154023")]
        impl Div for Complex<$ty> {
            type Output = Self;

            #[inline]
            fn div(self, rhs: Self) -> Self::Output {
                $div(self.re, self.im, rhs.re, rhs.im)
            }
        }
    };
}

impl_complex_mul_div!(f16, __rust_mulhc3, __rust_divhc3);
impl_complex_mul_div!(f32, __mulsc3, __divsc3);
impl_complex_mul_div!(f64, __muldc3, __divdc3);
impl_complex_mul_div!(f128, __rust_multc3, __rust_divtc3);
