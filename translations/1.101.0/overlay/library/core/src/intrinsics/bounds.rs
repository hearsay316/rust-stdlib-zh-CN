//! 一系列 trait，用来把内在函数（intrinsic，由编译器直接实现的函数）限制在“不是完全错误的”类型上。

use crate::marker::PointeeSized;

/// 在运行时 MIR（Rust 的一种中间表示，也就是编译器在生成机器码之前用的一种代码形式）里有内建解引用（顺着指针取到它所指的值）运算符的类型，
/// 也就是引用和裸指针（没有普通引用那种安全保证的指针）。
///
/// # <a id="safety"></a>安全要求
/// 必须真的*是*这样的类型。
pub unsafe trait BuiltinDeref: Sized {
    type Pointee: PointeeSized;
}

unsafe impl<T: PointeeSized> BuiltinDeref for &mut T {
    type Pointee = T;
}
unsafe impl<T: PointeeSized> BuiltinDeref for &T {
    type Pointee = T;
}
unsafe impl<T: PointeeSized> BuiltinDeref for *mut T {
    type Pointee = T;
}
unsafe impl<T: PointeeSized> BuiltinDeref for *const T {
    type Pointee = T;
}

pub trait ChangePointee<U: PointeeSized>: BuiltinDeref {
    type Output;
}
impl<'a, T: PointeeSized + 'a, U: PointeeSized + 'a> ChangePointee<U> for &'a mut T {
    type Output = &'a mut U;
}
impl<'a, T: PointeeSized + 'a, U: PointeeSized + 'a> ChangePointee<U> for &'a T {
    type Output = &'a U;
}
impl<T: PointeeSized, U: PointeeSized> ChangePointee<U> for *mut T {
    type Output = *mut U;
}
impl<T: PointeeSized, U: PointeeSized> ChangePointee<U> for *const T {
    type Output = *const U;
}

/// 内建的浮点类型（f16、f32、f64 和 f128）。
///
/// # <a id="safety"></a>安全要求
/// 必须真的*是*这样的类型。
pub unsafe trait FloatPrimitive:
    Sized + Copy + PartialOrd + core::ops::Mul<Output = Self> + core::ops::Add<Output = Self>
{
    type UInt: core::ops::BitOr<Output = Self::UInt>
        + core::ops::BitAnd<Output = Self::UInt>
        + core::ops::Not<Output = Self::UInt>;
    const SIGN_MASK: Self::UInt;
    fn to_bits(self) -> Self::UInt;
    fn from_bits(bits: Self::UInt) -> Self;
    fn is_nan(self) -> bool;
    fn is_sign_positive(self) -> bool;
    fn is_sign_negative(self) -> bool;
}

macro_rules! impl_float_primitive {
    ($($float:ident => $bits:ident),+) => {$(
        unsafe impl FloatPrimitive for $float {
            type UInt = $bits;
            const SIGN_MASK: Self::UInt = $float::SIGN_MASK;
            #[inline]
            fn to_bits(self) -> Self::UInt {
                $float::to_bits(self)
            }
            #[inline]
            fn from_bits(bits: Self::UInt) -> Self {
                $float::from_bits(bits)
            }
            #[inline]
            fn is_nan(self) -> bool {
                $float::is_nan(self)
            }
            #[inline]
            fn is_sign_positive(self) -> bool {
                $float::is_sign_positive(self)
            }
            #[inline]
            fn is_sign_negative(self) -> bool {
                $float::is_sign_negative(self)
            }
        }
    )+};
}
impl_float_primitive!(f16 => u16, f32 => u32, f64 => u64, f128 => u128);

/// 内建的整数类型（i8、i16、……、i128、isize、u8、u16、……、u128、usize）。
///
/// 有意不包含其他以整数形式存储（integer-repr）的类型，比如 `bool` 或 `char`。
///
/// # <a id="safety"></a>安全要求
/// 必须真的*是*这样的类型。
#[rustc_const_unstable(feature = "core_intrinsics", issue = "none")]
pub const unsafe trait IntegerPrimitive: Copy + [const] Ord {}

macro_rules! impl_integer_primitive {
    ($($t:ty),*) => {$(
        #[rustc_const_unstable(feature = "core_intrinsics", issue = "none")]
        const unsafe impl IntegerPrimitive for $t {}
    )*};
}
impl_integer_primitive!(i8, i16, i32, i64, i128, isize);
impl_integer_primitive!(u8, u16, u32, u64, u128, usize);
