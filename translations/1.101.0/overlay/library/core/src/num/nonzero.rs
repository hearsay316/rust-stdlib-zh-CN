//! 定义了已知不等于零的整数类型。

use super::{IntErrorKind, ParseIntError, TryFromIntError};
use crate::clone::{TrivialClone, UseCloned};
use crate::cmp::Ordering;
use crate::hash::{Hash, Hasher};
use crate::marker::{Destruct, Freeze, StructuralPartialEq};
use crate::num::imp;
use crate::ops::{BitOr, BitOrAssign, Div, DivAssign, Neg, Rem, RemAssign};
use crate::panic::{RefUnwindSafe, UnwindSafe};
use crate::str::FromStr;
use crate::{fmt, intrinsics, ptr, slice, ub_checks};

/// 一个标记 trait（marker trait，没有任何方法，只是给类型贴个标签），用于可以为零的基本类型。
///
/// 这是 <code>[NonZero]\<T></code> 的实现细节，随时可能被删除或替换。
///
/// # <a id="safety"></a>安全要求
///
/// 实现这个 trait 的类型必须是基本类型，而且清零之后仍然是有效值。
///
/// 关联类型 `Self::NonZeroInner` 必须和 `Self` 有相同的大小和对齐（align，对内存地址的倍数要求），
/// 但它要带有一个空位（niche，类型里用不到的取值），并且位有效性要能保证下面这些 `transmutes`（把内存重新解释成另一种类型）是健全的（不会导致未定义行为）：
///
/// - 从 `Self::NonZeroInner` 到 `Option<Self::NonZeroInner>`
/// - 从 `Option<Self::NonZeroInner>` 到 `Self`
///
/// （因此，从 `Self::NonZeroInner` 到 `Self` 的转换也成立。）
#[unstable(
    feature = "nonzero_internals",
    reason = "implementation detail which may disappear or be replaced at any time",
    issue = "none"
)]
pub impl(self) unsafe trait ZeroablePrimitive: Sized + Copy {
    /// 一个和 `Self` 类似、但空位（niche）里包含零的类型。
    type NonZeroInner: Sized + Copy;
}

macro_rules! impl_zeroable_primitive {
    ($($NonZeroInner:ident ( $primitive:ty )),+ $(,)?) => {
        $(
            #[unstable(
                feature = "nonzero_internals",
                reason = "implementation detail which may disappear or be replaced at any time",
                issue = "none"
            )]
            unsafe impl ZeroablePrimitive for $primitive {
                type NonZeroInner = super::niche_types::$NonZeroInner;
            }
        )+
    };
}

impl_zeroable_primitive!(
    NonZeroU8Inner(u8),
    NonZeroU16Inner(u16),
    NonZeroU32Inner(u32),
    NonZeroU64Inner(u64),
    NonZeroU128Inner(u128),
    NonZeroUsizeInner(usize),
    NonZeroI8Inner(i8),
    NonZeroI16Inner(i16),
    NonZeroI32Inner(i32),
    NonZeroI64Inner(i64),
    NonZeroI128Inner(i128),
    NonZeroIsizeInner(isize),
    NonZeroCharInner(char),
);

/// 一个已知不等于零的值。
///
/// 这样就能在内存布局（数据在内存里的摆放方式）上做一些优化。
/// 例如，`Option<NonZero<u32>>` 和 `u32` 的大小相同：
///
/// ```
/// use core::num::NonZero;
///
/// assert_eq!(size_of::<Option<NonZero<u32>>>(), size_of::<u32>());
/// ```
///
/// # <a id="layout-1"></a>布局
///
/// `NonZero<T>` 保证与 `T` 有相同的布局和位有效性（bit validity，哪些二进制位组合算是有效的值），
/// 例外是全零的位模式（内存里的那串二进制位）无效。
/// `Option<NonZero<T>>` 保证与 `T` 的 ABI（应用二进制接口，规定编译后的程序怎样表示和传递数据）兼容，包括在
/// FFI（外部函数接口，即和其他编程语言互相调用）中。
///
/// 多亏了[空指针优化][null pointer optimization]，`NonZero<T>` 和
/// `Option<NonZero<T>>` 保证具有相同的大小和对齐：
///
/// ```
/// use std::num::NonZero;
///
/// assert_eq!(size_of::<NonZero<u32>>(), size_of::<Option<NonZero<u32>>>());
/// assert_eq!(align_of::<NonZero<u32>>(), align_of::<Option<NonZero<u32>>>());
/// ```
///
/// [null pointer optimization]: crate::option#representation
///
/// # <a id="note-on-generic-usage"></a>关于泛型用法的说明
///
/// `NonZero<T>` 只能和标准库里的一些基本类型
/// （例如 `u8`、`i32` 等）一起使用。类型参数 `T` 必须实现
/// 内部 trait [`ZeroablePrimitive`]；目前计划让它永远保持不稳定（unstable），
/// 并且不允许用户自己实现。因此，你不能把 `NonZero<T>`
/// 用在你自己的类型上，也不能为所有的 `NonZero<T>` 统一实现 trait，
/// 只能为具体的类型实现。
#[stable(feature = "generic_nonzero", since = "1.79.0")]
#[repr(transparent)]
#[rustc_nonnull_optimization_guaranteed]
#[rustc_diagnostic_item = "NonZero"]
pub struct NonZero<T: ZeroablePrimitive>(T::NonZeroInner);

macro_rules! impl_nonzero_fmt {
    ($(#[$Attribute:meta] $Trait:ident)*) => {
        $(
            #[$Attribute]
            impl<T> fmt::$Trait for NonZero<T>
            where
                T: ZeroablePrimitive + fmt::$Trait,
            {
                #[inline]
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    self.get().fmt(f)
                }
            }
        )*
    };
}

impl_nonzero_fmt! {
    #[stable(feature = "nonzero", since = "1.28.0")]
    Debug
    #[stable(feature = "nonzero", since = "1.28.0")]
    Display
    #[stable(feature = "nonzero", since = "1.28.0")]
    Binary
    #[stable(feature = "nonzero", since = "1.28.0")]
    Octal
    #[stable(feature = "nonzero", since = "1.28.0")]
    LowerHex
    #[stable(feature = "nonzero", since = "1.28.0")]
    UpperHex
    #[stable(feature = "nonzero_fmt_exp", since = "1.84.0")]
    LowerExp
    #[stable(feature = "nonzero_fmt_exp", since = "1.84.0")]
    UpperExp
}

macro_rules! impl_nonzero_auto_trait {
    (unsafe $Trait:ident) => {
        #[stable(feature = "nonzero", since = "1.28.0")]
        unsafe impl<T> $Trait for NonZero<T> where T: ZeroablePrimitive + $Trait {}
    };
    ($Trait:ident) => {
        #[stable(feature = "nonzero", since = "1.28.0")]
        impl<T> $Trait for NonZero<T> where T: ZeroablePrimitive + $Trait {}
    };
}

// Implement auto-traits manually based on `T` to avoid docs exposing
// the `ZeroablePrimitive::NonZeroInner` implementation detail.
impl_nonzero_auto_trait!(unsafe Freeze);
impl_nonzero_auto_trait!(RefUnwindSafe);
impl_nonzero_auto_trait!(unsafe Send);
impl_nonzero_auto_trait!(unsafe Sync);
impl_nonzero_auto_trait!(Unpin);
impl_nonzero_auto_trait!(UnwindSafe);

#[stable(feature = "nonzero", since = "1.28.0")]
#[rustc_const_unstable(feature = "const_clone", issue = "142757")]
const impl<T> Clone for NonZero<T>
where
    T: ZeroablePrimitive,
{
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

#[unstable(feature = "ergonomic_clones", issue = "132290")]
impl<T> UseCloned for NonZero<T> where T: ZeroablePrimitive {}

#[stable(feature = "nonzero", since = "1.28.0")]
impl<T> Copy for NonZero<T> where T: ZeroablePrimitive {}

#[doc(hidden)]
#[unstable(feature = "trivial_clone", issue = "none")]
#[rustc_const_unstable(feature = "const_clone", issue = "142757")]
const unsafe impl<T> TrivialClone for NonZero<T> where T: ZeroablePrimitive {}

#[stable(feature = "nonzero", since = "1.28.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T> PartialEq for NonZero<T>
where
    T: ZeroablePrimitive + [const] PartialEq,
{
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.get() == other.get()
    }

    #[inline]
    fn ne(&self, other: &Self) -> bool {
        self.get() != other.get()
    }
}

#[unstable(feature = "structural_match", issue = "31434")]
impl<T> StructuralPartialEq for NonZero<T> where T: ZeroablePrimitive + StructuralPartialEq {}

#[stable(feature = "nonzero", since = "1.28.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T> Eq for NonZero<T> where T: ZeroablePrimitive + [const] Eq {}

#[stable(feature = "nonzero", since = "1.28.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T> PartialOrd for NonZero<T>
where
    T: ZeroablePrimitive + [const] PartialOrd,
{
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.get().partial_cmp(&other.get())
    }

    #[inline]
    fn lt(&self, other: &Self) -> bool {
        self.get() < other.get()
    }

    #[inline]
    fn le(&self, other: &Self) -> bool {
        self.get() <= other.get()
    }

    #[inline]
    fn gt(&self, other: &Self) -> bool {
        self.get() > other.get()
    }

    #[inline]
    fn ge(&self, other: &Self) -> bool {
        self.get() >= other.get()
    }
}

#[stable(feature = "nonzero", since = "1.28.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T> Ord for NonZero<T>
where
    // FIXME(const_hack): the T: ~const Destruct should be inferred from the Self: ~const Destruct.
    // See https://github.com/rust-lang/rust/issues/144207
    T: ZeroablePrimitive + [const] Ord + [const] Destruct,
{
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.get().cmp(&other.get())
    }

    #[inline]
    fn max(self, other: Self) -> Self {
        // SAFETY: The maximum of two non-zero values is still non-zero.
        unsafe { Self::new_unchecked(self.get().max(other.get())) }
    }

    #[inline]
    fn min(self, other: Self) -> Self {
        // SAFETY: The minimum of two non-zero values is still non-zero.
        unsafe { Self::new_unchecked(self.get().min(other.get())) }
    }

    #[inline]
    fn clamp(self, min: Self, max: Self) -> Self {
        // SAFETY: A non-zero value clamped between two non-zero values is still non-zero.
        unsafe { Self::new_unchecked(self.get().clamp(min.get(), max.get())) }
    }
}

#[stable(feature = "nonzero", since = "1.28.0")]
impl<T> Hash for NonZero<T>
where
    T: ZeroablePrimitive + Hash,
{
    #[inline]
    fn hash<H>(&self, state: &mut H)
    where
        H: Hasher,
    {
        self.get().hash(state)
    }
}

#[stable(feature = "from_nonzero", since = "1.31.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<NonZero<T>> for T
where
    T: ZeroablePrimitive,
{
    #[inline]
    fn from(nonzero: NonZero<T>) -> Self {
        // Call `get` method to keep range information.
        nonzero.get()
    }
}

#[stable(feature = "more_from_nonzero", since = "1.101.0")]
impl<'a, T> From<&'a NonZero<T>> for &'a T
where
    T: ZeroablePrimitive,
{
    #[inline]
    fn from(nonzero: &'a NonZero<T>) -> &'a T {
        nonzero.as_ref()
    }
}

// FIXME: see library/std/tests/slice-from-array-issue-113238.rs
/*
#[stable(feature = "more_from_nonzero", since = "1.101.0")]
impl<'a, T> From<&'a [NonZero<T>]> for &'a [T]
where
    T: ZeroablePrimitive,
{
    #[inline]
    fn from(nonzero: &'a [NonZero<T>]) -> &'a [T] {
        nonzero.as_zeroable()
    }
}
impl<T> [NonZero<T>]
where
    T: ZeroablePrimitive,
{
    /// Implementation of `From<&[NonZero<T>]> for &[T]`.
    #[must_use]
    #[inline]
    fn as_zeroable(&self) -> &[T] {
        // SAFETY: `repr(transparent)` ensures that `NonZero<T>` has same layout as `T`, and thus
        //   `[NonZero<T>]` has same layout as `[T]`
        unsafe { &*(slice::from_raw_parts(self.as_ptr().cast::<T>(), self.len())) }
    }
}
*/

#[stable(feature = "more_from_nonzero", since = "1.101.0")]
impl<T, const N: usize> From<[NonZero<T>; N]> for [T; N]
where
    T: ZeroablePrimitive,
{
    #[inline]
    fn from(nonzero: [NonZero<T>; N]) -> [T; N] {
        nonzero.into_zeroable()
    }
}

// FIXME: can't detect that ZeroablePrimitive is a sealed trait
macro_rules! impl_ref_try_from {
    ($($t:ty),* $(,)?) => {
        $(
            #[stable(feature = "more_from_nonzero", since = "1.101.0")]
            impl<'a> TryFrom<&'a $t> for &'a NonZero<$t> {
                type Error = TryFromIntError;

                #[inline]
                fn try_from(zeroable: &'a $t) -> Result<&'a NonZero<$t>, TryFromIntError> {
                    NonZero::from_ref(zeroable).ok_or(TryFromIntError(IntErrorKind::Zero))
                }
            }
        )*
    }
}

impl_ref_try_from! {
    u8,
    u16,
    u32,
    u64,
    u128,
    usize,
    i8,
    i16,
    i32,
    i64,
    i128,
    isize,
    char,
}

#[stable(feature = "more_from_nonzero", since = "1.101.0")]
impl<'a, T> TryFrom<&'a [T]> for &'a [NonZero<T>]
where
    T: ZeroablePrimitive,
{
    type Error = TryFromIntError;

    #[inline]
    fn try_from(zeroable: &'a [T]) -> Result<&'a [NonZero<T>], TryFromIntError> {
        NonZero::from_slice(zeroable).ok_or(TryFromIntError(IntErrorKind::Zero))
    }
}

#[stable(feature = "more_from_nonzero", since = "1.101.0")]
impl<T, const N: usize> TryFrom<[T; N]> for [NonZero<T>; N]
where
    T: ZeroablePrimitive,
{
    type Error = TryFromIntError;

    #[inline]
    fn try_from(zeroable: [T; N]) -> Result<[NonZero<T>; N], TryFromIntError> {
        NonZero::from_array(zeroable).ok_or(TryFromIntError(IntErrorKind::Zero))
    }
}

#[stable(feature = "nonzero_bitor", since = "1.45.0")]
#[rustc_const_unstable(feature = "const_ops", issue = "143802")]
const impl<T> BitOr for NonZero<T>
where
    T: ZeroablePrimitive + [const] BitOr<Output = T>,
{
    type Output = Self;

    #[inline]
    fn bitor(self, rhs: Self) -> Self::Output {
        // SAFETY: Bitwise OR of two non-zero values is still non-zero.
        unsafe { Self::new_unchecked(self.get() | rhs.get()) }
    }
}

#[stable(feature = "nonzero_bitor", since = "1.45.0")]
#[rustc_const_unstable(feature = "const_ops", issue = "143802")]
const impl<T> BitOr<T> for NonZero<T>
where
    T: ZeroablePrimitive + [const] BitOr<Output = T>,
{
    type Output = Self;

    #[inline]
    fn bitor(self, rhs: T) -> Self::Output {
        // SAFETY: Bitwise OR of a non-zero value with anything is still non-zero.
        unsafe { Self::new_unchecked(self.get() | rhs) }
    }
}

#[stable(feature = "nonzero_bitor", since = "1.45.0")]
#[rustc_const_unstable(feature = "const_ops", issue = "143802")]
const impl<T> BitOr<NonZero<T>> for T
where
    T: ZeroablePrimitive + [const] BitOr<Output = T>,
{
    type Output = NonZero<T>;

    #[inline]
    fn bitor(self, rhs: NonZero<T>) -> Self::Output {
        // SAFETY: Bitwise OR of anything with a non-zero value is still non-zero.
        unsafe { NonZero::new_unchecked(self | rhs.get()) }
    }
}

#[stable(feature = "nonzero_bitor", since = "1.45.0")]
#[rustc_const_unstable(feature = "const_ops", issue = "143802")]
const impl<T> BitOrAssign for NonZero<T>
where
    T: ZeroablePrimitive,
    Self: [const] BitOr<Output = Self>,
{
    #[inline]
    fn bitor_assign(&mut self, rhs: Self) {
        *self = *self | rhs;
    }
}

#[stable(feature = "nonzero_bitor", since = "1.45.0")]
#[rustc_const_unstable(feature = "const_ops", issue = "143802")]
const impl<T> BitOrAssign<T> for NonZero<T>
where
    T: ZeroablePrimitive,
    Self: [const] BitOr<T, Output = Self>,
{
    #[inline]
    fn bitor_assign(&mut self, rhs: T) {
        *self = *self | rhs;
    }
}

impl<T> NonZero<T>
where
    T: ZeroablePrimitive,
{
    /// 如果给定的值不是零，就创建一个非零值。
    #[stable(feature = "nonzero", since = "1.28.0")]
    #[rustc_const_stable(feature = "const_nonzero_int_methods", since = "1.47.0")]
    #[must_use]
    #[inline]
    pub const fn new(n: T) -> Option<Self> {
        // SAFETY: Memory layout optimization guarantees that `Option<NonZero<T>>` has
        //         the same layout and size as `T`, with `0` representing `None`.
        unsafe { intrinsics::transmute_unchecked(n) }
    }

    /// 创建一个非零值，但不检查这个值是不是非零的。
    /// 如果这个值是零，就会导致未定义行为（UB）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个值不能是零。
    #[stable(feature = "nonzero", since = "1.28.0")]
    #[rustc_const_stable(feature = "nonzero", since = "1.28.0")]
    #[must_use]
    #[inline]
    #[track_caller]
    pub const unsafe fn new_unchecked(n: T) -> Self {
        match Self::new(n) {
            Some(n) => n,
            None => {
                // SAFETY: The caller guarantees that `n` is non-zero, so this is unreachable.
                unsafe {
                    ub_checks::assert_unsafe_precondition!(
                        check_language_ub,
                        "NonZero::new_unchecked requires the argument to be non-zero",
                        () => false,
                    );
                    intrinsics::unreachable()
                }
            }
        }
    }

    /// 把指向非零整数的引用转换成可变引用，
    /// 前提是被引用的值不是零。
    #[unstable(feature = "nonzero_from_mut", issue = "106290")]
    #[must_use]
    #[inline]
    pub fn from_mut(n: &mut T) -> Option<&mut Self> {
        // SAFETY: Memory layout optimization guarantees that `Option<NonZero<T>>` has
        //         the same layout and size as `T`, with `0` representing `None`.
        let opt_n = unsafe { &mut *(ptr::from_mut(n).cast::<Option<Self>>()) };

        opt_n.as_mut()
    }

    /// 把指向非零整数的可变引用转换成可变引用，
    /// 但不检查被引用的值是不是非零的。
    /// 如果被引用的值是零，就会导致未定义行为（UB）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 被引用的值不能是零。
    #[unstable(feature = "nonzero_from_mut", issue = "106290")]
    #[must_use]
    #[inline]
    #[track_caller]
    pub unsafe fn from_mut_unchecked(n: &mut T) -> &mut Self {
        match Self::from_mut(n) {
            Some(n) => n,
            None => {
                // SAFETY: The caller guarantees that `n` references a value that is non-zero, so this is unreachable.
                unsafe {
                    ub_checks::assert_unsafe_precondition!(
                        check_library_ub,
                        "NonZero::from_mut_unchecked requires the argument to dereference as non-zero",
                        () => false,
                    );
                    intrinsics::unreachable()
                }
            }
        }
    }

    /// `From<&NonZero<T>> for &T` 的实现。
    #[must_use]
    #[inline]
    fn as_ref(&self) -> &T {
        // SAFETY: `repr(transparent)` ensures that `NonZero<T>` has same layout as `T`
        unsafe { &*(ptr::from_ref(self).cast::<T>()) }
    }

    /// `TryFrom<&T> for &NonZero<T>` 的实现。
    #[must_use]
    #[inline]
    fn from_ref(n: &T) -> Option<&Self> {
        // SAFETY: Memory layout optimization guarantees that `Option<NonZero<T>>` has
        //         the same layout and size as `T`, with `0` representing `None`.
        let opt_n = unsafe { &*(ptr::from_ref(n).cast::<Option<Self>>()) };

        opt_n.as_ref()
    }

    /// `TryFrom<&[T]> for &[NonZero<T>]` 的实现。
    #[must_use]
    #[inline]
    fn from_slice(n: &[T]) -> Option<&[Self]> {
        if n.iter().all(|x| NonZero::new(*x).is_some()) {
            // SAFETY: We explicitly checked that all elements are nonzero, and because of `repr(transparent)`
            //   the layout remains unchanged
            Some(unsafe { slice::from_raw_parts(n.as_ptr().cast::<NonZero<T>>(), n.len()) })
        } else {
            None
        }
    }

    /// `TryFrom<[T; N]> for [NonZero<T>; N]` 的实现。
    #[must_use]
    #[inline]
    fn from_array<const N: usize>(n: [T; N]) -> Option<[Self; N]> {
        n.try_map(NonZero::new)
    }

    /// 以基本类型的形式返回里面保存的值。
    #[stable(feature = "nonzero", since = "1.28.0")]
    #[rustc_const_stable(feature = "const_nonzero_get", since = "1.34.0")]
    #[inline]
    pub const fn get(self) -> T {
        // Rustc can set range metadata only if it loads `self` from
        // memory somewhere. If the value of `self` was from by-value argument
        // of some not-inlined function, LLVM don't have range metadata
        // to understand that the value cannot be zero.
        //
        // Using the transmute `assume`s the range at runtime.
        //
        // Even once LLVM supports `!range` metadata for function arguments
        // (see <https://github.com/llvm/llvm-project/issues/76628>), this can't
        // be `.0` because MCP#807 bans field-projecting into `scalar_valid_range`
        // types, and it arguably wouldn't want to be anyway because if this is
        // MIR-inlined, there's no opportunity to put that argument metadata anywhere.
        //
        // The good answer here will eventually be pattern types, which will hopefully
        // allow it to go back to `.0`, maybe with a cast of some sort.
        //
        // SAFETY: `ZeroablePrimitive` guarantees that the size and bit validity
        // of `.0` is such that this transmute is sound.
        unsafe { intrinsics::transmute_unchecked(self) }
    }
}

impl<T, const N: usize> [NonZero<T>; N]
where
    T: ZeroablePrimitive,
{
    /// `From<[NonZero<T>; N]> for [T; N]` 的实现。
    #[must_use]
    #[inline]
    fn into_zeroable(self) -> [T; N] {
        self.map(NonZero::get)
    }
}

macro_rules! nonzero_integer {
    (
        #[$stability:meta]
        Self = $Ty:ident,
        Primitive = $signedness:ident $Int:ident,
        SignedPrimitive = $Sint:ty,
        UnsignedPrimitive = $Uint:ty,

        // Used in doc comments.
        rot = $rot:literal,
        rot_op = $rot_op:literal,
        rot_result = $rot_result:literal,
        swap_op = $swap_op:literal,
        swapped = $swapped:literal,
        reversed = $reversed:literal,
        leading_zeros_test = $leading_zeros_test:expr,
    ) => {
        #[doc = sign_dependent_expr!{
            $signedness ?
            if signed {
                concat!("An [`", stringify!($Int), "`] that is known not to equal zero.")
            }
            if unsigned {
                concat!("A [`", stringify!($Int), "`] that is known not to equal zero.")
            }
        }]
        ///
        /// 这样就能在内存布局（数据在内存里的摆放方式）上做一些优化。
        #[doc = concat!("例如，`Option<", stringify!($Ty), ">` 和 `", stringify!($Int), "` 的大小相同：")]
        ///
        /// ```rust
        #[doc = concat!("assert_eq!(size_of::<Option<core::num::", stringify!($Ty), ">>(), size_of::<", stringify!($Int), ">());")]
        /// ```
        ///
        /// # <a id="layout-1"></a>布局
        ///
        #[doc = concat!("保证 `", stringify!($Ty), "` 和 `", stringify!($Int), "` 具有相同的布局（layout，数据在内存里的排列方式）和位有效性（bit validity，哪些二进制位的组合算是合法的值），")]
        /// 例外是 `0` 不是有效实例。
        #[doc = concat!("保证 `Option<", stringify!($Ty), ">` 和 `", stringify!($Int), "` 是 ABI 兼容（ABI-compatible，在机器层面的内存布局和调用方式上完全相同）的，")]
        /// 包括在 FFI（外部函数接口，即和其他编程语言互相调用）中。
        ///
        /// 多亏了[空指针优化][null pointer optimization]，
        #[doc = concat!("`", stringify!($Ty), "` 和 `Option<", stringify!($Ty), ">`")]
        /// 保证具有相同的大小和对齐：
        ///
        /// ```
        #[doc = concat!("use std::num::", stringify!($Ty), ";")]
        ///
        #[doc = concat!("assert_eq!(size_of::<", stringify!($Ty), ">(), size_of::<Option<", stringify!($Ty), ">>());")]
        #[doc = concat!("assert_eq!(align_of::<", stringify!($Ty), ">(), align_of::<Option<", stringify!($Ty), ">>());")]
        /// ```
        ///
        /// # <a id="compile-time-creation"></a>编译期创建
        ///
        /// 由于 [`Option::unwrap()`] 和 [`Option::expect()`] 都是 `const` 的（可以在编译期调用），所以能在编译期
        /// 定义一个新的
        #[doc = concat!("`", stringify!($Ty), "`")]
        /// ，写法如下：
        /// ```
        #[doc = concat!("use std::num::", stringify!($Ty), ";")]
        ///
        #[doc = concat!("const TEN: ", stringify!($Ty), " = ", stringify!($Ty) , r#"::new(10).expect("ten is non-zero");"#)]
        /// ```
        ///
        /// [null pointer optimization]: crate::option#representation
        #[$stability]
        pub type $Ty = NonZero<$Int>;

        impl NonZero<$Int> {
            /// 这个非零整数类型的大小，以位（bit）为单位。
            ///
            #[doc = concat!("这个值等于 [`", stringify!($Int), "::BITS`]。")]
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::BITS, ", stringify!($Int), "::BITS);")]
            /// ```
            #[stable(feature = "nonzero_bits", since = "1.67.0")]
            pub const BITS: u32 = <$Int>::BITS;

            /// 返回 `self` 的二进制表示中前导零（leading zeros，从最高位开始连续出现的 0）的个数。
            ///
            /// 在许多处理器架构上，这个函数可以比基本整数类型上的 `leading_zeros()`
            /// 表现得更好，因为可以省去对零的特殊处理。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let n = NonZero::<", stringify!($Int), ">::new(", $leading_zeros_test, ")?;")]
            ///
            /// assert_eq!(n.leading_zeros(), 0);
            /// # Some(())
            /// # }
            /// ```
            #[stable(feature = "nonzero_leading_trailing_zeros", since = "1.53.0")]
            #[rustc_const_stable(feature = "nonzero_leading_trailing_zeros", since = "1.53.0")]
            #[must_use = "this returns the result of the operation, \
                          without modifying the original"]
            #[inline]
            pub const fn leading_zeros(self) -> u32 {
                // SAFETY: since `self` cannot be zero, it is safe to call `ctlz_nonzero`.
                unsafe {
                    intrinsics::ctlz_nonzero(self.get() as $Uint)
                }
            }

            /// 返回二进制表示中末尾零（trailing zeros，从最低位开始连续出现的 0）的个数，这里的二进制表示指
            /// `self` 的二进制表示。
            ///
            /// 在许多处理器架构上，这个函数可以比基本整数类型上的 `trailing_zeros()`
            /// 表现得更好，因为可以省去对零的特殊处理。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let n = NonZero::<", stringify!($Int), ">::new(0b0101000)?;")]
            ///
            /// assert_eq!(n.trailing_zeros(), 3);
            /// # Some(())
            /// # }
            /// ```
            #[stable(feature = "nonzero_leading_trailing_zeros", since = "1.53.0")]
            #[rustc_const_stable(feature = "nonzero_leading_trailing_zeros", since = "1.53.0")]
            #[must_use = "this returns the result of the operation, \
                          without modifying the original"]
            #[inline]
            pub const fn trailing_zeros(self) -> u32 {
                // SAFETY: since `self` cannot be zero, it is safe to call `cttz_nonzero`.
                unsafe {
                    intrinsics::cttz_nonzero(self.get() as $Uint)
                }
            }

            /// 返回 `self` 只保留最高有效位（最高的那一位）后的值。
            ///
            /// # <a id="example"></a>示例
            ///
            /// ```
            /// # use core::num::NonZero;
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let a = NonZero::<", stringify!($Int), ">::new(0b_01100100)?;")]
            #[doc = concat!("let b = NonZero::<", stringify!($Int), ">::new(0b_01000000)?;")]
            ///
            /// assert_eq!(a.isolate_highest_one(), b);
            /// # Some(())
            /// # }
            /// ```
            #[stable(feature = "isolate_most_least_significant_one", since = "1.97.0")]
            #[rustc_const_stable(feature = "isolate_most_least_significant_one", since = "1.97.0")]
            #[must_use = "this returns the result of the operation, \
                        without modifying the original"]
            #[inline(always)]
            pub const fn isolate_highest_one(self) -> Self {
                // SAFETY:
                // `self` is non-zero, so masking to preserve only the most
                // significant set bit will result in a non-zero `n`.
                // and self.leading_zeros() is always < $INT::BITS since
                // at least one of the bits in the number is not zero
                unsafe {
                    let bit = (((1 as $Uint) << (<$Uint>::BITS - 1)).unchecked_shr(self.leading_zeros()));
                    NonZero::new_unchecked(bit as $Int)
                }
            }

            /// 返回 `self` 只保留最低有效位（最低的那一位）后的值。
            ///
            /// # <a id="example"></a>示例
            ///
            /// ```
            /// # use core::num::NonZero;
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let a = NonZero::<", stringify!($Int), ">::new(0b_01100100)?;")]
            #[doc = concat!("let b = NonZero::<", stringify!($Int), ">::new(0b_00000100)?;")]
            ///
            /// assert_eq!(a.isolate_lowest_one(), b);
            /// # Some(())
            /// # }
            /// ```
            #[stable(feature = "isolate_most_least_significant_one", since = "1.97.0")]
            #[rustc_const_stable(feature = "isolate_most_least_significant_one", since = "1.97.0")]
            #[must_use = "this returns the result of the operation, \
                        without modifying the original"]
            #[inline(always)]
            pub const fn isolate_lowest_one(self) -> Self {
                let n = self.get();
                let n = n & n.wrapping_neg();

                // SAFETY: `self` is non-zero, so `self` with only its least
                // significant set bit will remain non-zero.
                unsafe { NonZero::new_unchecked(n) }
            }

            /// 返回 `self` 中被设为 1 的最高那一位的下标。
            ///
            #[doc = sign_dependent_expr!{
                $signedness ?
                if signed {
                    ""
                }
                if unsigned {
                    "Note that this is equivalent to [`ilog2`](Self::ilog2)."
                }
            }]
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use core::num::NonZero;
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::new(0b1)?.highest_one(), 0);")]
            #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::new(0b1_0000)?.highest_one(), 4);")]
            #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::new(0b1_1111)?.highest_one(), 4);")]
            /// # Some(())
            /// # }
            /// ```
            #[stable(feature = "int_lowest_highest_one", since = "1.97.0")]
            #[rustc_const_stable(feature = "int_lowest_highest_one", since = "1.97.0")]
            #[must_use = "this returns the result of the operation, \
                          without modifying the original"]
            #[inline(always)]
            pub const fn highest_one(self) -> u32 {
                Self::BITS - 1 - self.leading_zeros()
            }

            /// 返回 `self` 中被设为 1 的最低那一位的下标。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use core::num::NonZero;
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::new(0b1)?.lowest_one(), 0);")]
            #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::new(0b1_0000)?.lowest_one(), 4);")]
            #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::new(0b1_1111)?.lowest_one(), 0);")]
            /// # Some(())
            /// # }
            /// ```
            #[stable(feature = "int_lowest_highest_one", since = "1.97.0")]
            #[rustc_const_stable(feature = "int_lowest_highest_one", since = "1.97.0")]
            #[must_use = "this returns the result of the operation, \
                          without modifying the original"]
            #[inline(always)]
            pub const fn lowest_one(self) -> u32 {
                self.trailing_zeros()
            }

            /// 返回 `self` 的二进制表示中 1 的个数。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let a = NonZero::<", stringify!($Int), ">::new(0b100_0000)?;")]
            #[doc = concat!("let b = NonZero::<", stringify!($Int), ">::new(0b100_0011)?;")]
            ///
            /// assert_eq!(a.count_ones(), NonZero::new(1)?);
            /// assert_eq!(b.count_ones(), NonZero::new(3)?);
            /// # Some(())
            /// # }
            /// ```
            ///
            #[stable(feature = "non_zero_count_ones", since = "1.86.0")]
            #[rustc_const_stable(feature = "non_zero_count_ones", since = "1.86.0")]
            #[doc(alias = "popcount")]
            #[doc(alias = "popcnt")]
            #[must_use = "this returns the result of the operation, \
                        without modifying the original"]
            #[inline(always)]
            pub const fn count_ones(self) -> NonZero<u32> {
                // SAFETY:
                // `self` is non-zero, which means it has at least one bit set, which means
                // that the result of `count_ones` is non-zero.
                unsafe { NonZero::new_unchecked(self.get().count_ones()) }
            }

            /// 把这些位循环左移指定的位数 `n`，
            /// 从左端移出去而被截掉的位会绕回来，接到结果整数的末尾。
            ///
            /// 请注意，这和移位运算符 `<<` 不是同一个操作！
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// #![feature(nonzero_bitwise)]
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let n = NonZero::new(", $rot_op, stringify!($Int), ")?;")]
            #[doc = concat!("let m = NonZero::new(", $rot_result, ")?;")]
            ///
            #[doc = concat!("assert_eq!(n.rotate_left(", $rot, "), m);")]
            /// # Some(())
            /// # }
            /// ```
            #[unstable(feature = "nonzero_bitwise", issue = "128281")]
            #[must_use = "this returns the result of the operation, \
                        without modifying the original"]
            #[inline(always)]
            pub const fn rotate_left(self, n: u32) -> Self {
                let result = self.get().rotate_left(n);
                // SAFETY: Rotating bits preserves the property int > 0.
                unsafe { Self::new_unchecked(result) }
            }

            /// 把这些位循环右移指定的位数 `n`，
            /// 从右端移出去而被截掉的位会绕回来，接到结果整数的开头。
            ///
            /// 请注意，这和移位运算符 `>>` 不是同一个操作！
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// #![feature(nonzero_bitwise)]
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let n = NonZero::new(", $rot_result, stringify!($Int), ")?;")]
            #[doc = concat!("let m = NonZero::new(", $rot_op, ")?;")]
            ///
            #[doc = concat!("assert_eq!(n.rotate_right(", $rot, "), m);")]
            /// # Some(())
            /// # }
            /// ```
            #[unstable(feature = "nonzero_bitwise", issue = "128281")]
            #[must_use = "this returns the result of the operation, \
                        without modifying the original"]
            #[inline(always)]
            pub const fn rotate_right(self, n: u32) -> Self {
                let result = self.get().rotate_right(n);
                // SAFETY: Rotating bits preserves the property int > 0.
                unsafe { Self::new_unchecked(result) }
            }

            /// 反转这个整数的字节顺序。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// #![feature(nonzero_bitwise)]
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let n = NonZero::new(", $swap_op, stringify!($Int), ")?;")]
            /// let m = n.swap_bytes();
            ///
            #[doc = concat!("assert_eq!(m, NonZero::new(", $swapped, ")?);")]
            /// # Some(())
            /// # }
            /// ```
            #[doc(alias = "reverse_bytes")]
            #[unstable(feature = "nonzero_bitwise", issue = "128281")]
            #[must_use = "this returns the result of the operation, \
                        without modifying the original"]
            #[inline(always)]
            pub const fn swap_bytes(self) -> Self {
                let result = self.get().swap_bytes();
                // SAFETY: Shuffling bytes preserves the property int > 0.
                unsafe { Self::new_unchecked(result) }
            }

            /// 反转这个整数的位顺序。最低有效位变成最高有效位，
            /// 第二低的位变成第二高的位，依此类推。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// #![feature(nonzero_bitwise)]
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let n = NonZero::new(", $swap_op, stringify!($Int), ")?;")]
            /// let m = n.reverse_bits();
            ///
            #[doc = concat!("assert_eq!(m, NonZero::new(", $reversed, ")?);")]
            /// # Some(())
            /// # }
            /// ```
            #[unstable(feature = "nonzero_bitwise", issue = "128281")]
            #[must_use = "this returns the result of the operation, \
                        without modifying the original"]
            #[inline(always)]
            pub const fn reverse_bits(self) -> Self {
                let result = self.get().reverse_bits();
                // SAFETY: Reversing bits preserves the property int > 0.
                unsafe { Self::new_unchecked(result) }
            }

            /// 把一个大端序（big endian，高位字节排在前面）的整数转换成目标平台的字节序（endianness，指多字节数据在内存里哪个字节排在前面）。
            ///
            /// 在大端序平台上这什么都不做；在小端序（little endian，低位字节排在前面）平台上则会交换字节顺序。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// #![feature(nonzero_bitwise)]
            /// # use std::num::NonZero;
            #[doc = concat!("use std::num::", stringify!($Ty), ";")]
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let n = NonZero::new(0x1A", stringify!($Int), ")?;")]
            ///
            /// if cfg!(target_endian = "big") {
            #[doc = concat!("    assert_eq!(", stringify!($Ty), "::from_be(n), n)")]
            /// } else {
            #[doc = concat!("    assert_eq!(", stringify!($Ty), "::from_be(n), n.swap_bytes())")]
            /// }
            /// # Some(())
            /// # }
            /// ```
            #[unstable(feature = "nonzero_bitwise", issue = "128281")]
            #[must_use]
            #[inline(always)]
            pub const fn from_be(x: Self) -> Self {
                let result = $Int::from_be(x.get());
                // SAFETY: Shuffling bytes preserves the property int > 0.
                unsafe { Self::new_unchecked(result) }
            }

            /// 把一个小端序的整数转换成目标平台的字节序。
            ///
            /// 在小端序平台上这什么都不做；在大端序平台上则会交换字节顺序。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// #![feature(nonzero_bitwise)]
            /// # use std::num::NonZero;
            #[doc = concat!("use std::num::", stringify!($Ty), ";")]
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let n = NonZero::new(0x1A", stringify!($Int), ")?;")]
            ///
            /// if cfg!(target_endian = "little") {
            #[doc = concat!("    assert_eq!(", stringify!($Ty), "::from_le(n), n)")]
            /// } else {
            #[doc = concat!("    assert_eq!(", stringify!($Ty), "::from_le(n), n.swap_bytes())")]
            /// }
            /// # Some(())
            /// # }
            /// ```
            #[unstable(feature = "nonzero_bitwise", issue = "128281")]
            #[must_use]
            #[inline(always)]
            pub const fn from_le(x: Self) -> Self {
                let result = $Int::from_le(x.get());
                // SAFETY: Shuffling bytes preserves the property int > 0.
                unsafe { Self::new_unchecked(result) }
            }

            /// 把 `self` 从目标平台的字节序转换成大端序。
            ///
            /// 在大端序平台上这什么都不做；在小端序平台上则会交换字节顺序。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// #![feature(nonzero_bitwise)]
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let n = NonZero::new(0x1A", stringify!($Int), ")?;")]
            ///
            /// if cfg!(target_endian = "big") {
            ///     assert_eq!(n.to_be(), n)
            /// } else {
            ///     assert_eq!(n.to_be(), n.swap_bytes())
            /// }
            /// # Some(())
            /// # }
            /// ```
            #[unstable(feature = "nonzero_bitwise", issue = "128281")]
            #[must_use = "this returns the result of the operation, \
                        without modifying the original"]
            #[inline(always)]
            pub const fn to_be(self) -> Self {
                let result = self.get().to_be();
                // SAFETY: Shuffling bytes preserves the property int > 0.
                unsafe { Self::new_unchecked(result) }
            }

            /// 把 `self` 从目标平台的字节序转换成小端序。
            ///
            /// 在小端序平台上这什么都不做；在大端序平台上则会交换字节顺序。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// #![feature(nonzero_bitwise)]
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let n = NonZero::new(0x1A", stringify!($Int), ")?;")]
            ///
            /// if cfg!(target_endian = "little") {
            ///     assert_eq!(n.to_le(), n)
            /// } else {
            ///     assert_eq!(n.to_le(), n.swap_bytes())
            /// }
            /// # Some(())
            /// # }
            /// ```
            #[unstable(feature = "nonzero_bitwise", issue = "128281")]
            #[must_use = "this returns the result of the operation, \
                        without modifying the original"]
            #[inline(always)]
            pub const fn to_le(self) -> Self {
                let result = self.get().to_le();
                // SAFETY: Shuffling bytes preserves the property int > 0.
                unsafe { Self::new_unchecked(result) }
            }

            nonzero_integer_signedness_dependent_methods! {
                Primitive = $signedness $Int,
                SignedPrimitive = $Sint,
                UnsignedPrimitive = $Uint,
            }

            /// 把两个非零整数相乘，溢出时返回 [`None`]。
            ///
            /// 因此，结果不可能回绕（wrap，超出范围后从另一头绕回来）变成零。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let two = NonZero::new(2", stringify!($Int), ")?;")]
            #[doc = concat!("let four = NonZero::new(4", stringify!($Int), ")?;")]
            #[doc = concat!("let max = NonZero::new(", stringify!($Int), "::MAX)?;")]
            ///
            /// assert_eq!(Some(four), two.checked_mul(two));
            /// assert_eq!(None, max.checked_mul(two));
            /// # Some(())
            /// # }
            /// ```
            #[stable(feature = "nonzero_checked_ops", since = "1.64.0")]
            #[rustc_const_stable(feature = "const_nonzero_checked_ops", since = "1.64.0")]
            #[must_use = "this returns the result of the operation, \
                          without modifying the original"]
            #[inline]
            pub const fn checked_mul(self, other: Self) -> Option<Self> {
                if let Some(result) = self.get().checked_mul(other.get()) {
                    // SAFETY:
                    // - `checked_mul` returns `None` on overflow
                    // - `self` and `other` are non-zero
                    // - the only way to get zero from a multiplication without overflow is for one
                    //   of the sides to be zero
                    //
                    // So the result cannot be zero.
                    Some(unsafe { Self::new_unchecked(result) })
                } else {
                    None
                }
            }

            /// 把两个非零整数相乘，如果发生溢出，就会 panic（程序报错并中止）。
            ///
            /// # <a id="panics"></a>可能引发 panic 的情况
            ///
            /// ## <a id="overflow-behavior"></a>溢出时的行为
            ///
            /// 溢出时这个函数总是会 panic，不管有没有
            /// 启用溢出检查。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// #![feature(nonzero_strict_ops)]
            ///
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let three = NonZero::new(3", stringify!($Int), ")?;")]
            #[doc = concat!("let nine = NonZero::new(9", stringify!($Int), ")?;")]
            ///
            /// assert_eq!(nine, three.strict_mul(three));
            /// # Some(())
            /// # }
            /// ```
            ///
            /// 下面的例子会因为溢出而 panic：
            ///
            /// ```should_panic
            /// #![feature(nonzero_strict_ops)]
            ///
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let two = NonZero::new(2", stringify!($Int), ")?;")]
            #[doc = concat!("let max = NonZero::new(", stringify!($Int), "::MAX)?;")]
            ///
            /// let _ = max.strict_mul(two);
            /// # Some(())
            /// # }
            /// ```
            #[unstable(feature = "nonzero_strict_ops", issue = "164850")]
            #[rustc_const_unstable(feature = "const_nonzero_strict_ops", issue = "164850")]
            #[must_use = "this returns the result of the operation, \
                          without modifying the original"]
            #[inline]
            #[track_caller]
            pub const fn strict_mul(self, other: Self) -> Self {
                // SAFETY:
                // - `$Int::strict_mul` panics on overflow;
                // - `self` and `other` are nonzero;
                // - the only way to get zero from a multiplication without
                //   overflow is for either operand to be zero.
                //
                // So the result cannot be zero.
                unsafe { Self::new_unchecked(self.get().strict_mul(other.get())) }
            }

            /// 把两个非零整数相乘。
            ///
            #[doc = concat!("发生溢出时返回 [`NonZero::<", stringify!($Int), ">::MAX`]。")]
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let two = NonZero::new(2", stringify!($Int), ")?;")]
            #[doc = concat!("let four = NonZero::new(4", stringify!($Int), ")?;")]
            #[doc = concat!("let max = NonZero::new(", stringify!($Int), "::MAX)?;")]
            ///
            /// assert_eq!(four, two.saturating_mul(two));
            /// assert_eq!(max, four.saturating_mul(max));
            /// # Some(())
            /// # }
            /// ```
            #[stable(feature = "nonzero_checked_ops", since = "1.64.0")]
            #[rustc_const_stable(feature = "const_nonzero_checked_ops", since = "1.64.0")]
            #[must_use = "this returns the result of the operation, \
                          without modifying the original"]
            #[inline]
            pub const fn saturating_mul(self, other: Self) -> Self {
                // SAFETY:
                // - `saturating_mul` returns `u*::MAX`/`i*::MAX`/`i*::MIN` on overflow/underflow,
                //   all of which are non-zero
                // - `self` and `other` are non-zero
                // - the only way to get zero from a multiplication without overflow is for one
                //   of the sides to be zero
                //
                // So the result cannot be zero.
                unsafe { Self::new_unchecked(self.get().saturating_mul(other.get())) }
            }

            /// 把两个非零整数相乘，
            /// 并假定不会发生溢出。
            ///
            /// 这里不检查溢出，而且发生溢出属于未定义行为（UB），
            /// *即使结果会回绕成非零值*也是如此。
            ///
            /// # <a id="safety"></a>安全要求
            ///
            /// 发生溢出会导致未定义行为，也就是说，
            /// 当 [`checked_mul`] 会返回 `None` 的时候。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let two = NonZero::new(2", stringify!($Int), ")?;")]
            #[doc = concat!("let four = NonZero::new(4", stringify!($Int), ")?;")]
            ///
            /// assert_eq!(four, unsafe { two.unchecked_mul(two) });
            /// # Some(())
            /// # }
            /// ```
            ///
            /// [`checked_mul`]: Self::checked_mul
            #[stable(feature = "nonzero_ops", since = "1.102.0")]
            #[rustc_const_stable(feature = "nonzero_ops", since = "1.102.0")]
            #[must_use = "this returns the result of the operation, \
                          without modifying the original"]
            #[inline]
            pub const unsafe fn unchecked_mul(self, other: Self) -> Self {
                // SAFETY:
                // - the caller promises that the multiplication does not overflow;
                // - `self` and `other` are non-zero;
                // - the only way to get zero from a multiplication without overflow
                //   is for either factor to be zero.
                unsafe { Self::new_unchecked(self.get().unchecked_mul(other.get())) }
            }

            /// 求一个非零值的整数次幂，溢出时返回 [`None`]。
            ///
            /// 因此，结果不可能回绕成零。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let three = NonZero::new(3", stringify!($Int), ")?;")]
            #[doc = concat!("let twenty_seven = NonZero::new(27", stringify!($Int), ")?;")]
            #[doc = concat!("let half_max = NonZero::new(", stringify!($Int), "::MAX / 2)?;")]
            ///
            /// assert_eq!(Some(twenty_seven), three.checked_pow(3));
            /// assert_eq!(None, half_max.checked_pow(3));
            /// # Some(())
            /// # }
            /// ```
            #[stable(feature = "nonzero_checked_ops", since = "1.64.0")]
            #[rustc_const_stable(feature = "const_nonzero_checked_ops", since = "1.64.0")]
            #[must_use = "this returns the result of the operation, \
                          without modifying the original"]
            #[inline]
            pub const fn checked_pow(self, other: u32) -> Option<Self> {
                if let Some(result) = self.get().checked_pow(other) {
                    // SAFETY:
                    // - `checked_pow` returns `None` on overflow/underflow
                    // - `self` is non-zero
                    // - the only way to get zero from an exponentiation without overflow is
                    //   for base to be zero
                    //
                    // So the result cannot be zero.
                    Some(unsafe { Self::new_unchecked(result) })
                } else {
                    None
                }
            }

            /// 求一个非零值的整数次幂，发生溢出时会 panic。
            ///
            /// # <a id="panics"></a>可能引发 panic 的情况
            ///
            /// ## <a id="overflow-behavior"></a>溢出时的行为
            ///
            /// 溢出时这个函数总是会 panic，不管有没有
            /// 启用溢出检查。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// #![feature(nonzero_strict_ops)]
            ///
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let two = NonZero::new(2", stringify!($Int), ")?;")]
            #[doc = concat!("let sixteen = NonZero::new(16", stringify!($Int), ")?;")]
            ///
            /// assert_eq!(sixteen, two.strict_pow(4));
            /// # Some(())
            /// # }
            /// ```
            ///
            /// 下面这段代码会因为溢出而 panic：
            ///
            /// ```should_panic
            /// #![feature(nonzero_strict_ops)]
            ///
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let half_max = NonZero::new(", stringify!($Int), "::MAX / 2)?;")]
            ///
            /// let _ = half_max.strict_pow(2);
            /// # Some(())
            /// # }
            /// ```
            #[unstable(feature = "nonzero_strict_ops", issue = "164850")]
            #[rustc_const_unstable(feature = "const_nonzero_strict_ops", issue = "164850")]
            #[must_use = "this returns the result of the operation, \
                          without modifying the original"]
            #[inline]
            #[track_caller]
            pub const fn strict_pow(self, exp: u32) -> Self {
                // SAFETY:
                // - `$Int::strict_pow` panics on overflow;
                // - `self` is nonzero;
                // - the only way to get zero from an exponentiation without
                //   overflow is for the base to be zero.
                //
                // So the result cannot be zero.
                unsafe { Self::new_unchecked(self.get().strict_pow(exp)) }
            }

            /// 求一个非零值的整数次幂。
            #[doc = sign_dependent_expr!{
                $signedness ?
                if signed {
                    concat!("Return [`NonZero::<", stringify!($Int), ">::MIN`] ",
                                "or [`NonZero::<", stringify!($Int), ">::MAX`] on overflow.")
                }
                if unsigned {
                    concat!("Return [`NonZero::<", stringify!($Int), ">::MAX`] on overflow.")
                }
            }]
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("let three = NonZero::new(3", stringify!($Int), ")?;")]
            #[doc = concat!("let twenty_seven = NonZero::new(27", stringify!($Int), ")?;")]
            #[doc = concat!("let max = NonZero::new(", stringify!($Int), "::MAX)?;")]
            ///
            /// assert_eq!(twenty_seven, three.saturating_pow(3));
            /// assert_eq!(max, max.saturating_pow(3));
            /// # Some(())
            /// # }
            /// ```
            #[stable(feature = "nonzero_checked_ops", since = "1.64.0")]
            #[rustc_const_stable(feature = "const_nonzero_checked_ops", since = "1.64.0")]
            #[must_use = "this returns the result of the operation, \
                          without modifying the original"]
            #[inline]
            pub const fn saturating_pow(self, other: u32) -> Self {
                // SAFETY:
                // - `saturating_pow` returns `u*::MAX`/`i*::MAX`/`i*::MIN` on overflow/underflow,
                //   all of which are non-zero
                // - `self` is non-zero
                // - the only way to get zero from an exponentiation without overflow is
                //   for base to be zero
                //
                // So the result cannot be zero.
                unsafe { Self::new_unchecked(self.get().saturating_pow(other)) }
            }

            /// 从 ASCII 字节切片中解析出一个非零整数，切片里的数字是十进制的。
            ///
            /// 这些字符应当是一个可选的
            #[doc = sign_dependent_expr!{
                $signedness ?
                if signed {
                    " `+` or `-` "
                }
                if unsigned {
                    " `+` "
                }
            }]
            /// 符号，后面只跟着数字。开头和结尾处的非数字字符（包括
            /// 空白字符）都算错误。下划线（Rust 字面量，也就是代码里直接写出来的值，里面是允许用它的）
            /// 同样算错误。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::from_ascii_bytes(b\"+10\"), Ok(NonZero::new(10)?));")]
            /// # Some(())
            /// # }
            /// ```
            ///
            /// 末尾带空格会返回错误：
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            #[doc = concat!("assert!(NonZero::<", stringify!($Int), ">::from_ascii_bytes(b\"1 \").is_err());")]
            /// ```
            #[stable(feature = "int_from_ascii", since = "1.102.0")]
            #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
            #[inline]
            pub const fn from_ascii_bytes<T>(src: T) -> Result<Self, ParseIntError>
            where
                T: [const] AsRef<[u8]> + [const] crate::marker::Destruct
            {
                Self::from_ascii_bytes_radix_impl(src.as_ref(), 10)
            }

            /// 从 ASCII 字节切片中解析出一个非零整数，其中的数字采用给定的进制。
            ///
            /// 这些字符应当是一个可选的
            #[doc = sign_dependent_expr!{
                $signedness ?
                if signed {
                    " `+` or `-` "
                }
                if unsigned {
                    " `+` "
                }
            }]
            /// 符号，后面只跟着数字。开头和结尾处的非数字字符（包括
            /// 空白字符）都算错误。下划线（Rust 字面量里允许使用下划线）
            /// 同样算错误。
            ///
            /// 数字只会用到下面这些字符中的一部分，具体用到哪些取决于 `radix`（进制）：
            ///
            /// - `0-9`
            /// - `a-z`
            /// - `A-Z`
            ///
            /// # <a id="panics"></a>可能引发 panic 的情况
            ///
            /// 如果 `radix` 不在 2 到 36 的范围内，这个方法就会 panic。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::from_ascii_bytes_radix(b\"A\", 16), Ok(NonZero::new(10)?));")]
            /// # Some(())
            /// # }
            /// ```
            ///
            /// 末尾带空格会返回错误：
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            #[doc = concat!("assert!(NonZero::<", stringify!($Int), ">::from_ascii_bytes_radix(b\"1 \", 10).is_err());")]
            /// ```
            #[stable(feature = "int_from_ascii", since = "1.102.0")]
            #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
            #[inline]
            pub const fn from_ascii_bytes_radix<T>(src: T, radix: u32) -> Result<Self, ParseIntError>
            where
                T: [const] AsRef<[u8]> + [const] crate::marker::Destruct
            {
                Self::from_ascii_bytes_radix_impl(src.as_ref(), radix)
            }

            #[inline]
            const fn from_ascii_bytes_radix_impl(src: &[u8], radix: u32) -> Result<Self, ParseIntError> {
                // FIXME(const-hack): This should use `?` again, once it's `const`
                let n = match <$Int>::from_ascii_bytes_radix_impl(src, radix) {
                    Ok(n) => n,
                    Err(err) => return Err(err),
                };
                // FIXME(const-hack): This should use `Option::ok_or` again, once it's `const`
                if let Some(n) = Self::new(n) {
                    Ok(n)
                } else {
                    Err(ParseIntError { kind: IntErrorKind::Zero })
                }
            }

            /// 从字符串切片中解析出一个非零整数，其中的数字采用给定的进制。
            ///
            /// 这个字符串应当是一个可选的
            #[doc = sign_dependent_expr!{
                $signedness ?
                if signed {
                    " `+` or `-` "
                }
                if unsigned {
                    " `+` "
                }
            }]
            /// 符号，后面只跟着数字。开头和结尾处的非数字字符（包括
            /// 空白字符）都算错误。下划线（Rust 字面量里允许使用下划线）
            /// 同样算错误。
            ///
            /// 数字只会用到下面这些字符中的一部分，具体用到哪些取决于 `radix`：
            ///
            /// - `0-9`
            /// - `a-z`
            /// - `A-Z`
            ///
            /// # <a id="panics"></a>可能引发 panic 的情况
            ///
            /// 如果 `radix` 不在 2 到 36 的范围内，这个方法就会 panic。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            /// # fn main() { test().unwrap(); }
            /// # fn test() -> Option<()> {
            #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::from_str_radix(\"A\", 16), Ok(NonZero::new(10)?));")]
            /// # Some(())
            /// # }
            /// ```
            ///
            /// 末尾带空格会返回错误：
            ///
            /// ```
            /// # use std::num::NonZero;
            /// #
            #[doc = concat!("assert!(NonZero::<", stringify!($Int), ">::from_str_radix(\"1 \", 10).is_err());")]
            /// ```
            #[stable(feature = "nonzero_from_str_radix", since = "1.98.0")]
            #[rustc_const_stable(feature = "nonzero_from_str_radix", since = "1.98.0")]
            #[inline]
            pub const fn from_str_radix(src: &str, radix: u32) -> Result<Self, ParseIntError> {
                Self::from_ascii_bytes_radix_impl(src.as_bytes(), radix)
            }
        }

        #[stable(feature = "nonzero_parse", since = "1.35.0")]
        #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
        const impl FromStr for NonZero<$Int> {
            type Err = ParseIntError;

            /// 从字符串切片中解析出一个非零整数，其中的数字是十进制的。
            ///
            /// 这些字符应当是一个可选的
            #[doc = sign_dependent_expr!{
                $signedness ?
                if signed {
                    " `+` or `-` "
                }
                if unsigned {
                    " `+` "
                }
            }]
            /// 符号，后面只跟着数字。开头和结尾处的非数字字符（包括
            /// 空白字符）都算错误。下划线（Rust 字面量里允许使用下划线）
            /// 同样算错误。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```
            /// use std::num::NonZero;
            /// use std::str::FromStr;
            ///
            #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::from_str(\"+10\"), Ok(NonZero::new(10).unwrap()));")]
            /// ```
            ///
            /// 末尾带空格会返回错误：
            ///
            /// ```
            /// use std::num::NonZero;
            /// use std::str::FromStr;
            ///
            #[doc = concat!("assert!(NonZero::<", stringify!($Int), ">::from_str(\"1 \").is_err());")]
            /// ```
            #[inline]
            fn from_str(src: &str) -> Result<Self, Self::Err> {
                Self::from_str_radix(src, 10)
            }
        }

        nonzero_integer_signedness_dependent_impls!($signedness $Int);
    };

    (
        Self = $Ty:ident,
        Primitive = unsigned $Int:ident,
        SignedPrimitive = $Sint:ident,
        rot = $rot:literal,
        rot_op = $rot_op:literal,
        rot_result = $rot_result:literal,
        swap_op = $swap_op:literal,
        swapped = $swapped:literal,
        reversed = $reversed:literal,
        $(,)?
    ) => {
        nonzero_integer! {
            #[stable(feature = "nonzero", since = "1.28.0")]
            Self = $Ty,
            Primitive = unsigned $Int,
            SignedPrimitive = $Sint,
            UnsignedPrimitive = $Int,
            rot = $rot,
            rot_op = $rot_op,
            rot_result = $rot_result,
            swap_op = $swap_op,
            swapped = $swapped,
            reversed = $reversed,
            leading_zeros_test = concat!(stringify!($Int), "::MAX"),
        }
    };

    (
        Self = $Ty:ident,
        Primitive = signed $Int:ident,
        UnsignedPrimitive = $Uint:ident,
        rot = $rot:literal,
        rot_op = $rot_op:literal,
        rot_result = $rot_result:literal,
        swap_op = $swap_op:literal,
        swapped = $swapped:literal,
        reversed = $reversed:literal,
    ) => {
        nonzero_integer! {
            #[stable(feature = "signed_nonzero", since = "1.34.0")]
            Self = $Ty,
            Primitive = signed $Int,
            SignedPrimitive = $Int,
            UnsignedPrimitive = $Uint,
            rot = $rot,
            rot_op = $rot_op,
            rot_result = $rot_result,
            swap_op = $swap_op,
            swapped = $swapped,
            reversed = $reversed,
            leading_zeros_test = concat!("-1", stringify!($Int)),
        }
    };
}

macro_rules! nonzero_integer_signedness_dependent_impls {
    // Impls for unsigned nonzero types only.
    (unsigned $Int:ty) => {
        #[stable(feature = "nonzero_div", since = "1.51.0")]
        #[rustc_const_unstable(feature = "const_ops", issue = "143802")]
        const impl Div<NonZero<$Int>> for $Int {
            type Output = $Int;

            /// 和 `self / other.get()` 相同，但因为 `other` 是一个 `NonZero<_>`，
            /// 所以从来都不需要在运行时检查除以零的情况。
            ///
            /// 这个操作向零取整，会舍去精确结果中的小数
            /// 部分，并且不可能 panic。
            #[doc(alias = "unchecked_div")]
            #[inline]
            fn div(self, other: NonZero<$Int>) -> $Int {
                // SAFETY: Division by zero is checked because `other` is non-zero,
                // and MIN/-1 is checked because `self` is an unsigned int.
                unsafe { intrinsics::unchecked_div(self, other.get()) }
            }
        }

        #[stable(feature = "nonzero_div_assign", since = "1.79.0")]
        #[rustc_const_unstable(feature = "const_ops", issue = "143802")]
        const impl DivAssign<NonZero<$Int>> for $Int {
            /// 和 `self /= other.get()` 相同，但因为 `other` 是一个 `NonZero<_>`，
            /// 所以从来都不需要在运行时检查除以零的情况。
            ///
            /// 这个操作向零取整，会舍去精确结果中的小数
            /// 部分，并且不可能 panic。
            #[inline]
            fn div_assign(&mut self, other: NonZero<$Int>) {
                *self = *self / other;
            }
        }

        #[stable(feature = "nonzero_div", since = "1.51.0")]
        #[rustc_const_unstable(feature = "const_ops", issue = "143802")]
        const impl Rem<NonZero<$Int>> for $Int {
            type Output = $Int;

            /// 这个操作满足 `n % d == n - (n / d) * d`，并且不可能 panic。
            #[inline]
            fn rem(self, other: NonZero<$Int>) -> $Int {
                // SAFETY: Remainder by zero is checked because `other` is non-zero,
                // and MIN/-1 is checked because `self` is an unsigned int.
                unsafe { intrinsics::unchecked_rem(self, other.get()) }
            }
        }

        #[stable(feature = "nonzero_div_assign", since = "1.79.0")]
        #[rustc_const_unstable(feature = "const_ops", issue = "143802")]
        const impl RemAssign<NonZero<$Int>> for $Int {
            /// 这个操作满足 `n % d == n - (n / d) * d`，并且不可能 panic。
            #[inline]
            fn rem_assign(&mut self, other: NonZero<$Int>) {
                *self = *self % other;
            }
        }
    };
    // Impls for signed nonzero types only.
    (signed $Int:ty) => {
        #[stable(feature = "signed_nonzero_neg", since = "1.71.0")]
        #[rustc_const_unstable(feature = "const_ops", issue = "143802")]
        const impl Neg for NonZero<$Int> {
            type Output = Self;

            #[inline]
            fn neg(self) -> Self {
                // SAFETY: negation of nonzero cannot yield zero values.
                unsafe { Self::new_unchecked(self.get().neg()) }
            }
        }

        forward_ref_unop! { impl Neg, neg for NonZero<$Int>,
        #[stable(feature = "signed_nonzero_neg", since = "1.71.0")]
        #[rustc_const_unstable(feature = "const_ops", issue = "143802")] }
    };
}

#[rustfmt::skip] // https://github.com/rust-lang/rustfmt/issues/5974
macro_rules! nonzero_integer_signedness_dependent_methods {
    // Associated items for unsigned nonzero types only.
    (
        Primitive = unsigned $Int:ident,
        SignedPrimitive = $Sint:ty,
        UnsignedPrimitive = $Uint:ty,
    ) => {
        /// 这个非零整数类型能表示的最小值：1。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::MIN.get(), 1", stringify!($Int), ");")]
        /// ```
        #[stable(feature = "nonzero_min_max", since = "1.70.0")]
        pub const MIN: Self = Self::new(1).unwrap();

        /// 这个非零整数类型能表示的最大值，
        #[doc = concat!("也就是 [`", stringify!($Int), "::MAX`]。")]
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::MAX.get(), ", stringify!($Int), "::MAX);")]
        /// ```
        #[stable(feature = "nonzero_min_max", since = "1.70.0")]
        pub const MAX: Self = Self::new(<$Int>::MAX).unwrap();

        /// 给一个非零值加上一个无符号整数，溢出时返回 [`None`]。
        ///
        /// 因此，结果不可能回绕成零。
        ///
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let one = NonZero::new(1", stringify!($Int), ")?;")]
        #[doc = concat!("let two = NonZero::new(2", stringify!($Int), ")?;")]
        #[doc = concat!("let max = NonZero::new(", stringify!($Int), "::MAX)?;")]
        ///
        /// assert_eq!(Some(two), one.checked_add(1));
        /// assert_eq!(None, max.checked_add(1));
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "nonzero_checked_ops", since = "1.64.0")]
        #[rustc_const_stable(feature = "const_nonzero_checked_ops", since = "1.64.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const fn checked_add(self, other: $Int) -> Option<Self> {
            if let Some(result) = self.get().checked_add(other) {
                // SAFETY:
                // - `checked_add` returns `None` on overflow
                // - `self` is non-zero
                // - the only way to get zero from an addition without overflow is for both
                //   sides to be zero
                //
                // So the result cannot be zero.
                Some(unsafe { Self::new_unchecked(result) })
            } else {
                None
            }
        }

        /// 给一个非零值加上一个无符号整数，发生溢出时会 panic。
        ///
        /// # <a id="panics"></a>可能引发 panic 的情况
        ///
        /// ## <a id="overflow-behavior"></a>溢出时的行为
        ///
        /// 溢出时这个函数总是会 panic，不管有没有
        /// 启用溢出检查。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// #![feature(nonzero_strict_ops)]
        ///
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let two = NonZero::new(2", stringify!($Int), ")?;")]
        #[doc = concat!("let three = NonZero::new(3", stringify!($Int), ")?;")]
        ///
        /// assert_eq!(three, two.strict_add(1));
        /// # Some(())
        /// # }
        /// ```
        ///
        /// 下面这段代码会因为溢出而 panic：
        ///
        /// ```should_panic
        /// #![feature(nonzero_strict_ops)]
        ///
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let max = NonZero::new(", stringify!($Int), "::MAX)?;")]
        ///
        /// let _ = max.strict_add(1);
        /// # Some(())
        /// # }
        /// ```
        #[unstable(feature = "nonzero_strict_ops", issue = "164850")]
        #[rustc_const_unstable(feature = "const_nonzero_strict_ops", issue = "164850")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        #[track_caller]
        pub const fn strict_add(self, other: $Int) -> Self {
            // SAFETY:
            // - `$Int::strict_add` panics on overflow;
            // - `self` is nonzero;
            // - the only way to get zero from an unsigned addition without
            //   overflow is for both addends to be zero.
            //
            // So the result cannot be zero.
            unsafe { Self::new_unchecked(self.get().strict_add(other)) }
        }

        /// 给一个非零值加上一个无符号整数。
        #[doc = concat!("发生溢出时返回 [`NonZero::<", stringify!($Int), ">::MAX`]。")]
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let one = NonZero::new(1", stringify!($Int), ")?;")]
        #[doc = concat!("let two = NonZero::new(2", stringify!($Int), ")?;")]
        #[doc = concat!("let max = NonZero::new(", stringify!($Int), "::MAX)?;")]
        ///
        /// assert_eq!(two, one.saturating_add(1));
        /// assert_eq!(max, max.saturating_add(1));
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "nonzero_checked_ops", since = "1.64.0")]
        #[rustc_const_stable(feature = "const_nonzero_checked_ops", since = "1.64.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const fn saturating_add(self, other: $Int) -> Self {
            // SAFETY:
            // - `saturating_add` returns `u*::MAX` on overflow, which is non-zero
            // - `self` is non-zero
            // - the only way to get zero from an addition without overflow is for both
            //   sides to be zero
            //
            // So the result cannot be zero.
            unsafe { Self::new_unchecked(self.get().saturating_add(other)) }
        }

        /// 给一个非零值加上一个无符号整数，并假定不会发生溢出。
        ///
        /// 这里不检查溢出，而且发生溢出属于未定义行为（UB），
        /// *即使结果会回绕成非零值*也是如此。
        ///
        /// # <a id="safety"></a>安全要求
        ///
        /// 发生溢出会导致未定义行为，也就是说，当
        /// [`checked_add`] 会返回 `None` 的时候。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let one = NonZero::new(1", stringify!($Int), ")?;")]
        #[doc = concat!("let two = NonZero::new(2", stringify!($Int), ")?;")]
        ///
        /// assert_eq!(two, unsafe { one.unchecked_add(1) });
        /// # Some(())
        /// # }
        /// ```
        ///
        /// [`checked_add`]: Self::checked_add
        #[stable(feature = "nonzero_ops", since = "1.102.0")]
        #[rustc_const_stable(feature = "nonzero_ops", since = "1.102.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const unsafe fn unchecked_add(self, other: $Int) -> Self {
            // SAFETY:
            // - the caller promises that the addition does not overflow;
            // - `self` is non-zero;
            // - the only way to get zero from an addition of unsigned integers
            //   without overflow is for both addends to be zero.
            unsafe { Self::new_unchecked(self.get().unchecked_add(other)) }
        }

        /// 计算 `self` 除以 `rhs` 的商，结果向正无穷方向取整。
        ///
        /// 结果保证不为零。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        #[doc = concat!("let one = NonZero::new(1", stringify!($Int), ").unwrap();")]
        #[doc = concat!("let max = NonZero::new(", stringify!($Int), "::MAX).unwrap();")]
        /// assert_eq!(one.div_ceil(max), one);
        ///
        #[doc = concat!("let two = NonZero::new(2", stringify!($Int), ").unwrap();")]
        #[doc = concat!("let three = NonZero::new(3", stringify!($Int), ").unwrap();")]
        /// assert_eq!(three.div_ceil(two), two);
        /// ```
        #[stable(feature = "unsigned_nonzero_div_ceil", since = "1.92.0")]
        #[rustc_const_stable(feature = "unsigned_nonzero_div_ceil", since = "1.92.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const fn div_ceil(self, rhs: Self) -> Self {
            // An implementation of the function without calculating the remainder.
            // It is better than the implementation for normal integers, but it can only
            // be used here because of the possibility to subtract by one without overflow.
            let v = (self.get() - 1) / rhs.get() + 1;
            // SAFETY: ceiled division of two positive integers can never be zero.
            unsafe { Self::new_unchecked(v) }
        }

        /// 返回大于或等于 `self` 的最小 2 的幂（2 的某次方）。
        ///
        /// 它会检查溢出，并返回 [`None`]，
        /// 前提是下一个 2 的幂大于这个类型的最大值。
        /// 因此，结果不可能回绕成零。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let two = NonZero::new(2", stringify!($Int), ")?;")]
        #[doc = concat!("let three = NonZero::new(3", stringify!($Int), ")?;")]
        #[doc = concat!("let four = NonZero::new(4", stringify!($Int), ")?;")]
        #[doc = concat!("let max = NonZero::new(", stringify!($Int), "::MAX)?;")]
        ///
        /// assert_eq!(Some(two), two.checked_next_power_of_two() );
        /// assert_eq!(Some(four), three.checked_next_power_of_two() );
        /// assert_eq!(None, max.checked_next_power_of_two() );
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "nonzero_checked_ops", since = "1.64.0")]
        #[rustc_const_stable(feature = "const_nonzero_checked_ops", since = "1.64.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const fn checked_next_power_of_two(self) -> Option<Self> {
            if let Some(nz) = self.get().checked_next_power_of_two() {
                // SAFETY: The next power of two is positive
                // and overflow is checked.
                Some(unsafe { Self::new_unchecked(nz) })
            } else {
                None
            }
        }

        /// 返回这个数以 2 为底的对数（logarithm，也就是“2 的几次方等于这个数”），向下取整。
        ///
        /// 这个操作和
        #[doc = concat!("[`", stringify!($Int), "::ilog2`] ")]
        /// 相同，只是你不用担心任何失败的情况，
        /// 因为这个值永远不可能是零。
        ///
        /// 注意，这和 [`highest_one`](Self::highest_one) 是等价的。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("assert_eq!(NonZero::new(7", stringify!($Int), ")?.ilog2(), 2);")]
        #[doc = concat!("assert_eq!(NonZero::new(8", stringify!($Int), ")?.ilog2(), 3);")]
        #[doc = concat!("assert_eq!(NonZero::new(9", stringify!($Int), ")?.ilog2(), 3);")]
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "int_log", since = "1.67.0")]
        #[rustc_const_stable(feature = "int_log", since = "1.67.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const fn ilog2(self) -> u32 {
            Self::BITS - 1 - self.leading_zeros()
        }

        /// 返回这个数以 10 为底的对数，向下取整。
        ///
        /// 这个操作和
        #[doc = concat!("[`", stringify!($Int), "::ilog10`] ")]
        /// 相同，只是你不用担心任何失败的情况，
        /// 因为这个值永远不可能是零。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("assert_eq!(NonZero::new(99", stringify!($Int), ")?.ilog10(), 1);")]
        #[doc = concat!("assert_eq!(NonZero::new(100", stringify!($Int), ")?.ilog10(), 2);")]
        #[doc = concat!("assert_eq!(NonZero::new(101", stringify!($Int), ")?.ilog10(), 2);")]
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "int_log", since = "1.67.0")]
        #[rustc_const_stable(feature = "int_log", since = "1.67.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const fn ilog10(self) -> u32 {
            imp::int_log10::$Int(self)
        }

        /// 计算 `self` 和 `rhs` 的中点（平均值）。
        ///
        /// `midpoint(a, b)` 就是 `(a + b) >> 1`，相当于在一个
        /// 足够大的有符号整数类型（能表示正数、零和负数的整数）中进行这次计算。这意味着结果
        /// 总是向负无穷方向取整，而且永远不会发生溢出。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let one = NonZero::new(1", stringify!($Int), ")?;")]
        #[doc = concat!("let two = NonZero::new(2", stringify!($Int), ")?;")]
        #[doc = concat!("let four = NonZero::new(4", stringify!($Int), ")?;")]
        ///
        /// assert_eq!(one.midpoint(four), two);
        /// assert_eq!(four.midpoint(one), two);
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "num_midpoint", since = "1.85.0")]
        #[rustc_const_stable(feature = "num_midpoint", since = "1.85.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[doc(alias = "average_floor")]
        #[doc(alias = "average")]
        #[inline]
        pub const fn midpoint(self, rhs: Self) -> Self {
            // SAFETY: The only way to get `0` with midpoint is to have two opposite or
            // near opposite numbers: (-5, 5), (0, 1), (0, 0) which is impossible because
            // of the unsignedness of this number and also because `Self` is guaranteed to
            // never being 0.
            unsafe { Self::new_unchecked(self.get().midpoint(rhs.get())) }
        }

        /// 当且仅当（意思是两个方向都成立）存在某个 `k` 让 `self == (1 << k)` 时，返回 `true`。
        ///
        /// 在许多处理器架构上，这个函数可以比基本整数类型上的 `is_power_of_two()`
        /// 表现得更好，因为可以省去对零的特殊处理。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let eight = NonZero::new(8", stringify!($Int), ")?;")]
        /// assert!(eight.is_power_of_two());
        #[doc = concat!("let ten = NonZero::new(10", stringify!($Int), ")?;")]
        /// assert!(!ten.is_power_of_two());
        /// # Some(())
        /// # }
        /// ```
        #[must_use]
        #[stable(feature = "nonzero_is_power_of_two", since = "1.59.0")]
        #[rustc_const_stable(feature = "nonzero_is_power_of_two", since = "1.59.0")]
        #[inline]
        pub const fn is_power_of_two(self) -> bool {
            // LLVM 11 normalizes `unchecked_sub(x, 1) & x == 0` to the implementation seen here.
            // On the basic x86-64 target, this saves 3 instructions for the zero check.
            // On x86_64 with BMI1, being nonzero lets it codegen to `BLSR`, which saves an instruction
            // compared to the `POPCNT` implementation on the underlying integer type.

            intrinsics::ctpop(self.get()) < 2
        }

        /// 返回这个数的平方根，向下取整。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let ten = NonZero::new(10", stringify!($Int), ")?;")]
        #[doc = concat!("let three = NonZero::new(3", stringify!($Int), ")?;")]
        ///
        /// assert_eq!(ten.isqrt(), three);
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "isqrt", since = "1.84.0")]
        #[rustc_const_stable(feature = "isqrt", since = "1.84.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const fn isqrt(self) -> Self {
            let result = self.get().isqrt();

            // SAFETY: Integer square root is a monotonically nondecreasing
            // function, which means that increasing the input will never cause
            // the output to decrease. Thus, since the input for nonzero
            // unsigned integers has a lower bound of 1, the lower bound of the
            // results will be sqrt(1), which is 1, so a result can't be zero.
            unsafe { Self::new_unchecked(result) }
        }

        /// 返回把 `self` 的位模式（内存里的那串二进制位）重新解释成同样大小的有符号整数后得到的值。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        ///
        #[doc = concat!("let n = NonZero::<", stringify!($Int), ">::MAX;")]
        ///
        #[doc = concat!("assert_eq!(n.cast_signed(), NonZero::new(-1", stringify!($Sint), ").unwrap());")]
        /// ```
        #[stable(feature = "integer_sign_cast", since = "1.87.0")]
        #[rustc_const_stable(feature = "integer_sign_cast", since = "1.87.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline(always)]
        pub const fn cast_signed(self) -> NonZero<$Sint> {
            // SAFETY: `self.get()` can't be zero
            unsafe { NonZero::new_unchecked(self.get().cast_signed()) }
        }

        /// 返回表示 `self` 至少需要多少位。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use core::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::new(0b1)?.bit_width(), NonZero::new(1)?);")]
        #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::new(0b111)?.bit_width(), NonZero::new(3)?);")]
        #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::new(0b1110)?.bit_width(), NonZero::new(4)?);")]
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "uint_bit_width", since = "1.97.0")]
        #[rustc_const_stable(feature = "uint_bit_width", since = "1.97.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline(always)]
        pub const fn bit_width(self) -> NonZero<u32> {
            // SAFETY: Since `self.leading_zeros()` is always less than
            // `Self::BITS`, this subtraction can never be zero.
            unsafe { NonZero::new_unchecked(Self::BITS - self.leading_zeros()) }
        }
    };

    // Associated items for signed nonzero types only.
    (
        Primitive = signed $Int:ident,
        SignedPrimitive = $Sint:ty,
        UnsignedPrimitive = $Uint:ty,
    ) => {
        /// 这种非零
        /// 整数类型能表示的最小值，
        #[doc = concat!("也就是 [`", stringify!($Int), "::MIN`]。")]
        ///
        /// 注意：虽然大多数整数类型都包含了
        /// `MIN` 到 `MAX` 之间的每一个整数，但有符号的非零整数
        /// 是个特例：它们在 0 处有一个“缺口”。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::MIN.get(), ", stringify!($Int), "::MIN);")]
        /// ```
        #[stable(feature = "nonzero_min_max", since = "1.70.0")]
        pub const MIN: Self = Self::new(<$Int>::MIN).unwrap();

        /// 这种非零
        /// 整数类型能表示的最大值，
        #[doc = concat!("也就是 [`", stringify!($Int), "::MAX`]。")]
        ///
        /// 注意：虽然大多数整数类型都包含了
        /// `MIN` 到 `MAX` 之间的每一个整数，但有符号的非零整数
        /// 是个特例：它们在 0 处有一个“缺口”。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        #[doc = concat!("assert_eq!(NonZero::<", stringify!($Int), ">::MAX.get(), ", stringify!($Int), "::MAX);")]
        /// ```
        #[stable(feature = "nonzero_min_max", since = "1.70.0")]
        pub const MAX: Self = Self::new(<$Int>::MAX).unwrap();

        /// 计算 self 的绝对值。
        ///
        #[doc = concat!("请参见 [`", stringify!($Int), "::abs`]")]
        /// （那里讲解了溢出时的行为；溢出就是结果超出了类型能表示的范围）。
        ///
        /// # <a id="example"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let pos = NonZero::new(1", stringify!($Int), ")?;")]
        #[doc = concat!("let neg = NonZero::new(-1", stringify!($Int), ")?;")]
        ///
        /// assert_eq!(pos, pos.abs());
        /// assert_eq!(pos, neg.abs());
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "nonzero_checked_ops", since = "1.64.0")]
        #[rustc_const_stable(feature = "const_nonzero_checked_ops", since = "1.64.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const fn abs(self) -> Self {
            // SAFETY: This cannot overflow to zero.
            unsafe { Self::new_unchecked(self.get().abs()) }
        }

        /// 计算 self 的绝对值；如果满足下列条件，就返回 [`None`]：
        #[doc = concat!("`self == NonZero::<", stringify!($Int), ">::MIN`.")]
        ///
        /// 结果不可能是零。
        ///
        /// # <a id="example"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let pos = NonZero::new(1", stringify!($Int), ")?;")]
        #[doc = concat!("let neg = NonZero::new(-1", stringify!($Int), ")?;")]
        #[doc = concat!("let min = NonZero::new(", stringify!($Int), "::MIN)?;")]
        ///
        /// assert_eq!(Some(pos), neg.checked_abs());
        /// assert_eq!(None, min.checked_abs());
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "nonzero_checked_ops", since = "1.64.0")]
        #[rustc_const_stable(feature = "const_nonzero_checked_ops", since = "1.64.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const fn checked_abs(self) -> Option<Self> {
            if let Some(nz) = self.get().checked_abs() {
                // SAFETY: absolute value of nonzero cannot yield zero values.
                Some(unsafe { Self::new_unchecked(nz) })
            } else {
                None
            }
        }

        /// 计算 self 的绝对值，同时告诉你结果有没有发生溢出（overflow，指结果超出了类型能表示的范围）。
        ///
        /// 请参见
        #[doc = concat!("[`", stringify!($Int), "::overflowing_abs`]。")]
        /// 那里有更多说明。
        ///
        /// # <a id="example"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let pos = NonZero::new(1", stringify!($Int), ")?;")]
        #[doc = concat!("let neg = NonZero::new(-1", stringify!($Int), ")?;")]
        #[doc = concat!("let min = NonZero::new(", stringify!($Int), "::MIN)?;")]
        ///
        /// assert_eq!((pos, false), pos.overflowing_abs());
        /// assert_eq!((pos, false), neg.overflowing_abs());
        /// assert_eq!((min, true), min.overflowing_abs());
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "nonzero_checked_ops", since = "1.64.0")]
        #[rustc_const_stable(feature = "const_nonzero_checked_ops", since = "1.64.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const fn overflowing_abs(self) -> (Self, bool) {
            let (nz, flag) = self.get().overflowing_abs();
            (
                // SAFETY: absolute value of nonzero cannot yield zero values.
                unsafe { Self::new_unchecked(nz) },
                flag,
            )
        }

        /// 饱和绝对值（saturating，结果超出范围时就停在边界值上），请参见
        #[doc = concat!("[`", stringify!($Int), "::saturating_abs`]。")]
        ///
        /// # <a id="example"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let pos = NonZero::new(1", stringify!($Int), ")?;")]
        #[doc = concat!("let neg = NonZero::new(-1", stringify!($Int), ")?;")]
        #[doc = concat!("let min = NonZero::new(", stringify!($Int), "::MIN)?;")]
        #[doc = concat!("let min_plus = NonZero::new(", stringify!($Int), "::MIN + 1)?;")]
        #[doc = concat!("let max = NonZero::new(", stringify!($Int), "::MAX)?;")]
        ///
        /// assert_eq!(pos, pos.saturating_abs());
        /// assert_eq!(pos, neg.saturating_abs());
        /// assert_eq!(max, min.saturating_abs());
        /// assert_eq!(max, min_plus.saturating_abs());
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "nonzero_checked_ops", since = "1.64.0")]
        #[rustc_const_stable(feature = "const_nonzero_checked_ops", since = "1.64.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const fn saturating_abs(self) -> Self {
            // SAFETY: absolute value of nonzero cannot yield zero values.
            unsafe { Self::new_unchecked(self.get().saturating_abs()) }
        }

        /// 回绕绝对值（wrapping，超出范围时从另一头接着算），请参见
        #[doc = concat!("[`", stringify!($Int), "::wrapping_abs`]。")]
        ///
        /// # <a id="example"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let pos = NonZero::new(1", stringify!($Int), ")?;")]
        #[doc = concat!("let neg = NonZero::new(-1", stringify!($Int), ")?;")]
        #[doc = concat!("let min = NonZero::new(", stringify!($Int), "::MIN)?;")]
        #[doc = concat!("# let max = NonZero::new(", stringify!($Int), "::MAX)?;")]
        ///
        /// assert_eq!(pos, pos.wrapping_abs());
        /// assert_eq!(pos, neg.wrapping_abs());
        /// assert_eq!(min, min.wrapping_abs());
        /// assert_eq!(max, (-max).wrapping_abs());
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "nonzero_checked_ops", since = "1.64.0")]
        #[rustc_const_stable(feature = "const_nonzero_checked_ops", since = "1.64.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const fn wrapping_abs(self) -> Self {
            // SAFETY: absolute value of nonzero cannot yield zero values.
            unsafe { Self::new_unchecked(self.get().wrapping_abs()) }
        }

        /// 计算 self 的绝对值，既不会回绕，也不会 panic（程序报错并中止）。
        ///
        /// # <a id="example"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let u_pos = NonZero::new(1", stringify!($Uint), ")?;")]
        #[doc = concat!("let i_pos = NonZero::new(1", stringify!($Int), ")?;")]
        #[doc = concat!("let i_neg = NonZero::new(-1", stringify!($Int), ")?;")]
        #[doc = concat!("let i_min = NonZero::new(", stringify!($Int), "::MIN)?;")]
        #[doc = concat!("let u_max = NonZero::new(", stringify!($Uint), "::MAX / 2 + 1)?;")]
        ///
        /// assert_eq!(u_pos, i_pos.unsigned_abs());
        /// assert_eq!(u_pos, i_neg.unsigned_abs());
        /// assert_eq!(u_max, i_min.unsigned_abs());
        /// # Some(())
        /// # }
        /// ```
        #[stable(feature = "nonzero_checked_ops", since = "1.64.0")]
        #[rustc_const_stable(feature = "const_nonzero_checked_ops", since = "1.64.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        pub const fn unsigned_abs(self) -> NonZero<$Uint> {
            // SAFETY: absolute value of nonzero cannot yield zero values.
            unsafe { NonZero::new_unchecked(self.get().unsigned_abs()) }
        }

        /// 如果 `self` 是正数，就返回 `true`；如果这个数是负数，就返回 `false`。
        ///
        /// # <a id="example"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let pos_five = NonZero::new(5", stringify!($Int), ")?;")]
        #[doc = concat!("let neg_five = NonZero::new(-5", stringify!($Int), ")?;")]
        ///
        /// assert!(pos_five.is_positive());
        /// assert!(!neg_five.is_positive());
        /// # Some(())
        /// # }
        /// ```
        #[must_use]
        #[inline]
        #[stable(feature = "nonzero_negation_ops", since = "1.71.0")]
        #[rustc_const_stable(feature = "nonzero_negation_ops", since = "1.71.0")]
        pub const fn is_positive(self) -> bool {
            self.get().is_positive()
        }

        /// 如果 `self` 是负数，就返回 `true`；如果这个数是正数，就返回 `false`。
        ///
        /// # <a id="example"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let pos_five = NonZero::new(5", stringify!($Int), ")?;")]
        #[doc = concat!("let neg_five = NonZero::new(-5", stringify!($Int), ")?;")]
        ///
        /// assert!(neg_five.is_negative());
        /// assert!(!pos_five.is_negative());
        /// # Some(())
        /// # }
        /// ```
        #[must_use]
        #[inline]
        #[stable(feature = "nonzero_negation_ops", since = "1.71.0")]
        #[rustc_const_stable(feature = "nonzero_negation_ops", since = "1.71.0")]
        pub const fn is_negative(self) -> bool {
            self.get().is_negative()
        }

        /// 带检查的取相反数（checked，结果超出类型能表示的范围时返回 None，而不是报错）。计算 `-self`，
        #[doc = concat!("返回 `None`，条件是 `self == NonZero::<", stringify!($Int), ">::MIN`。")]
        ///
        /// # <a id="example"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let pos_five = NonZero::new(5", stringify!($Int), ")?;")]
        #[doc = concat!("let neg_five = NonZero::new(-5", stringify!($Int), ")?;")]
        #[doc = concat!("let min = NonZero::new(", stringify!($Int), "::MIN)?;")]
        ///
        /// assert_eq!(pos_five.checked_neg(), Some(neg_five));
        /// assert_eq!(min.checked_neg(), None);
        /// # Some(())
        /// # }
        /// ```
        #[inline]
        #[stable(feature = "nonzero_negation_ops", since = "1.71.0")]
        #[rustc_const_stable(feature = "nonzero_negation_ops", since = "1.71.0")]
        pub const fn checked_neg(self) -> Option<Self> {
            if let Some(result) = self.get().checked_neg() {
                // SAFETY: negation of nonzero cannot yield zero values.
                return Some(unsafe { Self::new_unchecked(result) });
            }
            None
        }

        /// 带检查的取相反数。计算 `-self`，如果 `self == MIN`，就会 panic（程序报错并中止）。
        ///
        /// # <a id="panics"></a>可能引发 panic 的情况
        ///
        /// ## <a id="overflow-behavior"></a>溢出时的行为
        ///
        /// 发生溢出（结果超出类型能表示的范围）时，这个函数总是会 panic，不管有没有
        /// 启用溢出检查。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// #![feature(nonzero_strict_ops)]
        ///
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let pos_six = NonZero::new(6", stringify!($Int), ")?;")]
        #[doc = concat!("let neg_six = NonZero::new(-6", stringify!($Int), ")?;")]
        ///
        /// assert_eq!(pos_six.strict_neg(), neg_six);
        /// # Some(())
        /// # }
        /// ```
        ///
        /// 下面这段代码会因为溢出而 panic：
        ///
        /// ```should_panic
        /// #![feature(nonzero_strict_ops)]
        ///
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let min = NonZero::new(", stringify!($Int), "::MIN)?;")]
        ///
        /// let _ = min.strict_neg();
        /// # Some(())
        /// # }
        /// ```
        #[unstable(feature = "nonzero_strict_ops", issue = "164850")]
        #[rustc_const_unstable(feature = "const_nonzero_strict_ops", issue = "164850")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline]
        #[track_caller]
        pub const fn strict_neg(self) -> Self {
            // SAFETY:
            // - `$Int::strict_neg` panics on overflow;
            // - `self` is nonzero;
            // - the only way to get zero from a negation without overflow
            //   is for the input to be zero.
            //
            // So the result cannot be zero.
            unsafe { Self::new_unchecked(self.get().strict_neg()) }
        }

        /// 对 self 取相反数；如果它等于最小值，就会发生溢出（结果超出类型能表示的范围）。
        ///
        #[doc = concat!("请参见 [`", stringify!($Int), "::overflowing_neg`]")]
        /// （那里讲解了溢出时的行为）。
        ///
        /// # <a id="example"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let pos_five = NonZero::new(5", stringify!($Int), ")?;")]
        #[doc = concat!("let neg_five = NonZero::new(-5", stringify!($Int), ")?;")]
        #[doc = concat!("let min = NonZero::new(", stringify!($Int), "::MIN)?;")]
        ///
        /// assert_eq!(pos_five.overflowing_neg(), (neg_five, false));
        /// assert_eq!(min.overflowing_neg(), (min, true));
        /// # Some(())
        /// # }
        /// ```
        #[inline]
        #[stable(feature = "nonzero_negation_ops", since = "1.71.0")]
        #[rustc_const_stable(feature = "nonzero_negation_ops", since = "1.71.0")]
        pub const fn overflowing_neg(self) -> (Self, bool) {
            let (result, overflow) = self.get().overflowing_neg();
            // SAFETY: negation of nonzero cannot yield zero values.
            ((unsafe { Self::new_unchecked(result) }), overflow)
        }

        /// 饱和取相反数（saturating，结果超出范围时就停在边界值上）。计算 `-self`，
        #[doc = concat!("返回 [`NonZero::<", stringify!($Int), ">::MAX`],")]
        #[doc = concat!("前提是 `self == NonZero::<", stringify!($Int), ">::MIN`。")]
        /// 而不是发生溢出。
        ///
        /// # <a id="example"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let pos_five = NonZero::new(5", stringify!($Int), ")?;")]
        #[doc = concat!("let neg_five = NonZero::new(-5", stringify!($Int), ")?;")]
        #[doc = concat!("let min = NonZero::new(", stringify!($Int), "::MIN)?;")]
        #[doc = concat!("let min_plus_one = NonZero::new(", stringify!($Int), "::MIN + 1)?;")]
        #[doc = concat!("let max = NonZero::new(", stringify!($Int), "::MAX)?;")]
        ///
        /// assert_eq!(pos_five.saturating_neg(), neg_five);
        /// assert_eq!(min.saturating_neg(), max);
        /// assert_eq!(max.saturating_neg(), min_plus_one);
        /// # Some(())
        /// # }
        /// ```
        #[inline]
        #[stable(feature = "nonzero_negation_ops", since = "1.71.0")]
        #[rustc_const_stable(feature = "nonzero_negation_ops", since = "1.71.0")]
        pub const fn saturating_neg(self) -> Self {
            if let Some(result) = self.checked_neg() {
                return result;
            }
            Self::MAX
        }

        /// 回绕（按模运算，超出范围时从另一头接着算）取相反数。计算 `-self`，到达类型的边界时
        /// 就绕回去。
        ///
        #[doc = concat!("请参见 [`", stringify!($Int), "::wrapping_neg`]")]
        /// （那里讲解了溢出时的行为；溢出就是结果超出了类型能表示的范围）。
        ///
        /// # <a id="example"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        /// #
        /// # fn main() { test().unwrap(); }
        /// # fn test() -> Option<()> {
        #[doc = concat!("let pos_five = NonZero::new(5", stringify!($Int), ")?;")]
        #[doc = concat!("let neg_five = NonZero::new(-5", stringify!($Int), ")?;")]
        #[doc = concat!("let min = NonZero::new(", stringify!($Int), "::MIN)?;")]
        ///
        /// assert_eq!(pos_five.wrapping_neg(), neg_five);
        /// assert_eq!(min.wrapping_neg(), min);
        /// # Some(())
        /// # }
        /// ```
        #[inline]
        #[stable(feature = "nonzero_negation_ops", since = "1.71.0")]
        #[rustc_const_stable(feature = "nonzero_negation_ops", since = "1.71.0")]
        pub const fn wrapping_neg(self) -> Self {
            let result = self.get().wrapping_neg();
            // SAFETY: negation of nonzero cannot yield zero values.
            unsafe { Self::new_unchecked(result) }
        }

        /// 把 `self` 的位模式（内存里的那串二进制位）重新解释为同样大小的无符号整数，并返回它。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// # use std::num::NonZero;
        ///
        #[doc = concat!("let n = NonZero::new(-1", stringify!($Int), ").unwrap();")]
        ///
        #[doc = concat!("assert_eq!(n.cast_unsigned(), NonZero::<", stringify!($Uint), ">::MAX);")]
        /// ```
        #[stable(feature = "integer_sign_cast", since = "1.87.0")]
        #[rustc_const_stable(feature = "integer_sign_cast", since = "1.87.0")]
        #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
        #[inline(always)]
        pub const fn cast_unsigned(self) -> NonZero<$Uint> {
            // SAFETY: `self.get()` can't be zero
            unsafe { NonZero::new_unchecked(self.get().cast_unsigned()) }
        }

        /// 把这个数限制（clamp）在以 0 为中心的对称范围内。
        ///
        /// 这个方法会把这个数的绝对值（不管正负号时的大小）限制为不超过 `limit`。
        ///
        /// 这在功能上等同于 `self.clamp(-limit, limit)`，但能更
        /// 清楚地表明你的意图。
        ///
        /// # <a id="examples"></a>示例
        ///
        /// ```
        /// #![feature(clamp_magnitude)]
        /// # use std::num::NonZero;
        /// #
        #[doc = concat!("let limit = NonZero::<", stringify!($Uint), ">::new(100).unwrap();")]
        ///
        /// assert_eq!(
        #[doc = concat!("    NonZero::<", stringify!($Int), ">::new(120).unwrap().clamp_magnitude(limit),")]
        #[doc = concat!("    NonZero::<", stringify!($Int), ">::new(100).unwrap(),")]
        /// );
        ///
        /// assert_eq!(
        #[doc = concat!("    NonZero::<", stringify!($Int), ">::new(-120).unwrap().clamp_magnitude(limit),")]
        #[doc = concat!("    NonZero::<", stringify!($Int), ">::new(-100).unwrap(),")]
        /// );
        ///
        /// assert_eq!(
        #[doc = concat!("    NonZero::<", stringify!($Int), ">::new(80).unwrap().clamp_magnitude(limit),")]
        #[doc = concat!("    NonZero::<", stringify!($Int), ">::new(80).unwrap(),")]
        /// );
        ///
        /// assert_eq!(
        #[doc = concat!("    NonZero::<", stringify!($Int), ">::new(-80).unwrap().clamp_magnitude(limit),")]
        #[doc = concat!("    NonZero::<", stringify!($Int), ">::new(-80).unwrap(),")]
        /// );
        /// ```
        #[inline]
        #[must_use = "method returns a new number and does not mutate the original value"]
        #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
        #[unstable(feature = "clamp_magnitude", issue = "148519")]
        pub const fn clamp_magnitude(self, limit: NonZero<$Uint>) -> Self {
            // SAFETY: a non-zero value clamped to the magnitude of a non-zero value is still non-zero.
            unsafe { Self::new_unchecked(self.get().clamp_magnitude(limit.get())) }
        }

    };
}

nonzero_integer! {
    Self = NonZeroU8,
    Primitive = unsigned u8,
    SignedPrimitive = i8,
    rot = 2,
    rot_op = "0x82",
    rot_result = "0xa",
    swap_op = "0x12",
    swapped = "0x12",
    reversed = "0x48",
}

nonzero_integer! {
    Self = NonZeroU16,
    Primitive = unsigned u16,
    SignedPrimitive = i16,
    rot = 4,
    rot_op = "0xa003",
    rot_result = "0x3a",
    swap_op = "0x1234",
    swapped = "0x3412",
    reversed = "0x2c48",
}

nonzero_integer! {
    Self = NonZeroU32,
    Primitive = unsigned u32,
    SignedPrimitive = i32,
    rot = 8,
    rot_op = "0x10000b3",
    rot_result = "0xb301",
    swap_op = "0x12345678",
    swapped = "0x78563412",
    reversed = "0x1e6a2c48",
}

nonzero_integer! {
    Self = NonZeroU64,
    Primitive = unsigned u64,
    SignedPrimitive = i64,
    rot = 12,
    rot_op = "0xaa00000000006e1",
    rot_result = "0x6e10aa",
    swap_op = "0x1234567890123456",
    swapped = "0x5634129078563412",
    reversed = "0x6a2c48091e6a2c48",
}

nonzero_integer! {
    Self = NonZeroU128,
    Primitive = unsigned u128,
    SignedPrimitive = i128,
    rot = 16,
    rot_op = "0x13f40000000000000000000000004f76",
    rot_result = "0x4f7613f4",
    swap_op = "0x12345678901234567890123456789012",
    swapped = "0x12907856341290785634129078563412",
    reversed = "0x48091e6a2c48091e6a2c48091e6a2c48",
}

#[cfg(target_pointer_width = "16")]
nonzero_integer! {
    Self = NonZeroUsize,
    Primitive = unsigned usize,
    SignedPrimitive = isize,
    rot = 4,
    rot_op = "0xa003",
    rot_result = "0x3a",
    swap_op = "0x1234",
    swapped = "0x3412",
    reversed = "0x2c48",
}

#[cfg(target_pointer_width = "32")]
nonzero_integer! {
    Self = NonZeroUsize,
    Primitive = unsigned usize,
    SignedPrimitive = isize,
    rot = 8,
    rot_op = "0x10000b3",
    rot_result = "0xb301",
    swap_op = "0x12345678",
    swapped = "0x78563412",
    reversed = "0x1e6a2c48",
}

#[cfg(target_pointer_width = "64")]
nonzero_integer! {
    Self = NonZeroUsize,
    Primitive = unsigned usize,
    SignedPrimitive = isize,
    rot = 12,
    rot_op = "0xaa00000000006e1",
    rot_result = "0x6e10aa",
    swap_op = "0x1234567890123456",
    swapped = "0x5634129078563412",
    reversed = "0x6a2c48091e6a2c48",
}

nonzero_integer! {
    Self = NonZeroI8,
    Primitive = signed i8,
    UnsignedPrimitive = u8,
    rot = 2,
    rot_op = "-0x7e",
    rot_result = "0xa",
    swap_op = "0x12",
    swapped = "0x12",
    reversed = "0x48",
}

nonzero_integer! {
    Self = NonZeroI16,
    Primitive = signed i16,
    UnsignedPrimitive = u16,
    rot = 4,
    rot_op = "-0x5ffd",
    rot_result = "0x3a",
    swap_op = "0x1234",
    swapped = "0x3412",
    reversed = "0x2c48",
}

nonzero_integer! {
    Self = NonZeroI32,
    Primitive = signed i32,
    UnsignedPrimitive = u32,
    rot = 8,
    rot_op = "0x10000b3",
    rot_result = "0xb301",
    swap_op = "0x12345678",
    swapped = "0x78563412",
    reversed = "0x1e6a2c48",
}

nonzero_integer! {
    Self = NonZeroI64,
    Primitive = signed i64,
    UnsignedPrimitive = u64,
    rot = 12,
    rot_op = "0xaa00000000006e1",
    rot_result = "0x6e10aa",
    swap_op = "0x1234567890123456",
    swapped = "0x5634129078563412",
    reversed = "0x6a2c48091e6a2c48",
}

nonzero_integer! {
    Self = NonZeroI128,
    Primitive = signed i128,
    UnsignedPrimitive = u128,
    rot = 16,
    rot_op = "0x13f40000000000000000000000004f76",
    rot_result = "0x4f7613f4",
    swap_op = "0x12345678901234567890123456789012",
    swapped = "0x12907856341290785634129078563412",
    reversed = "0x48091e6a2c48091e6a2c48091e6a2c48",
}

#[cfg(target_pointer_width = "16")]
nonzero_integer! {
    Self = NonZeroIsize,
    Primitive = signed isize,
    UnsignedPrimitive = usize,
    rot = 4,
    rot_op = "-0x5ffd",
    rot_result = "0x3a",
    swap_op = "0x1234",
    swapped = "0x3412",
    reversed = "0x2c48",
}

#[cfg(target_pointer_width = "32")]
nonzero_integer! {
    Self = NonZeroIsize,
    Primitive = signed isize,
    UnsignedPrimitive = usize,
    rot = 8,
    rot_op = "0x10000b3",
    rot_result = "0xb301",
    swap_op = "0x12345678",
    swapped = "0x78563412",
    reversed = "0x1e6a2c48",
}

#[cfg(target_pointer_width = "64")]
nonzero_integer! {
    Self = NonZeroIsize,
    Primitive = signed isize,
    UnsignedPrimitive = usize,
    rot = 12,
    rot_op = "0xaa00000000006e1",
    rot_result = "0x6e10aa",
    swap_op = "0x1234567890123456",
    swapped = "0x5634129078563412",
    reversed = "0x6a2c48091e6a2c48",
}
