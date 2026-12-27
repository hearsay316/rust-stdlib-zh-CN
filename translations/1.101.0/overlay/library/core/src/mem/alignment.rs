#![allow(clippy::enum_clike_unportable_variant)]

use crate::num::NonZero;
use crate::ub_checks::assert_unsafe_precondition;
use crate::{cmp, fmt, hash, mem, num};

/// 一种类型，它保存的是一个 2 的幂（即 1、2、4、8……这样的数）的 `usize`，因此
/// 表示 Rust 抽象机（Rust 用来描述程序行为的一种理想化机器）中一种可能的对齐值（alignment，数据在内存里的地址必须是它的倍数）。
///
/// 注意，特别大的对齐值虽然能用这个类型表示，
/// 但实际的分配器（allocator，负责申请和释放内存的部件）和链接器（linker，把编译结果拼成最终程序的工具）很可能并不支持。
#[stable(feature = "alignment_type", since = "1.102.0")]
#[derive(Copy)]
#[derive_const(Clone, PartialEq, Eq)]
#[repr(transparent)]
pub struct Alignment {
    // This field is never used directly (nor is the enum),
    // as it's just there to convey the validity invariant.
    // (Hopefully it'll eventually be a pattern type instead.)
    _inner_repr_trick: AlignmentEnum,
}

// Alignment is `repr(usize)`, but via extra steps.
const _: () = assert!(size_of::<Alignment>() == size_of::<usize>());
const _: () = assert!(align_of::<Alignment>() == align_of::<usize>());

fn _alignment_can_be_structurally_matched(a: Alignment) -> bool {
    matches!(a, Alignment::MIN)
}

impl Alignment {
    /// 可能的最小对齐值，即 1。
    ///
    /// 所有地址始终至少按这个值对齐。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::mem::Alignment;
    ///
    /// assert_eq!(Alignment::MIN.as_usize(), 1);
    /// ```
    #[stable(feature = "alignment_type", since = "1.102.0")]
    pub const MIN: Self = Self::new(1).unwrap();

    /// 返回某个类型的对齐值。
    ///
    /// 它给出的数值和 [`align_of`] 相同，
    /// 只是类型是 `Alignment`，而不是 `usize`。
    #[stable(feature = "alignment_type", since = "1.102.0")]
    #[rustc_const_stable(feature = "alignment_type", since = "1.102.0")]
    #[inline]
    #[must_use]
    pub const fn of<T>() -> Self {
        <T as mem::SizedTypeProperties>::ALIGNMENT
    }

    /// 返回 `val` 所指向的值的类型按 [ABI]（应用二进制接口，规定了编译好的代码怎样排布数据、怎样互相调用）必须至少具有的对齐值。
    ///
    /// 这个函数和 [`Alignment::of::<T>()`][Self::of] 完全相同，前提是
    /// <code>T: [Sized]</code>（也就是说，这个类型的大小在编译时就已经确定），
    /// 但它还能用来确定 `dyn Trait` 值（trait 对象，背后真正的类型可以各不相同）所需要的对齐值，也就是
    /// 它背后那个具体类型的对齐值。
    ///
    /// 它给出的数值和 [`align_of_val`] 相同，
    /// 只是类型是 `Alignment`，而不是 `usize`。
    ///
    /// [ABI]: https://en.wikipedia.org/wiki/Application_binary_interface
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::mem::Alignment;
    ///
    /// assert_eq!(Alignment::of_val(&5i32).as_usize(), 4);
    /// ```
    ///
    /// （注意：`i32` 的对齐值[并不保证][type-layout]一定是 `4`；
    /// 也就是说，上面这句断言（检查某个条件是否成立的语句）并不是在所有平台上都能通过。）
    ///
    /// `dyn` 类型的不同值，对齐值可能各不相同；
    /// 可以用 `Alignment::of_val()` 查出这些对齐值：
    ///
    /// ```
    /// use std::mem::Alignment;
    ///
    /// let a: &dyn ToString = &1234u16;
    /// let b: &dyn ToString = &String::from("abcd");
    ///
    /// assert_eq!(Alignment::of_val(a), Alignment::of::<u16>());
    /// assert_eq!(Alignment::of_val(b), Alignment::of::<String>());
    /// ```
    ///
    /// [type-layout]: ../../reference/type-layout.html#r-layout.primitive
    #[inline]
    #[must_use]
    #[stable(feature = "alignment_type", since = "1.102.0")]
    #[rustc_const_stable(feature = "alignment_type", since = "1.102.0")]
    pub const fn of_val<T: ?Sized>(val: &T) -> Self {
        let align = mem::align_of_val(val);
        // SAFETY: `align_of_val` returns valid alignment
        unsafe { Alignment::new_unchecked(align) }
    }

    /// 返回 `val` 所指向的值的类型按 [ABI] 规定必须至少具有的对齐值。
    ///
    /// 这个函数和 [`Alignment::of_val()`] 完全相同，区别只在于它可以用裸指针（raw
    /// pointer，限制比引用少的指针），用在这样的场合：把指针转换成
    /// [`&` 引用][primitive@reference] 并因此受随之而来的别名规则（关于多个指针或引用能否同时访问同一份数据的规定）约束，会不健全（可能破坏内存安全），或者并不合适。
    ///
    /// [ABI]: https://en.wikipedia.org/wiki/Application_binary_interface
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果把这个指针再借用（reborrow，从已有的指针或引用出发再借出一个新的引用）为 `&T` 是安全的，那么调用这个函数就是安全的，
    /// （这种情况下，你也可以直接调用 [`of_val`][Self::of_val]）。
    /// 否则，必须满足下面这些条件：
    ///
    /// - 如果 `T` 是 `Sized`，那么调用这个函数总是安全的。
    /// - 如果 `T` 的不定长尾部（unsized tail，即类型末尾那段大小不固定的部分）是：
    ///     - [切片][slice]，那么这个切片尾部的长度必须是一个已经初始化的
    ///       整数，并且*整个值*的大小
    ///       （不定长尾部的长度 + 定长前缀）必须能用 `isize` 表示。
    ///       对于不定长尾部长度为 0 的特殊情况，调用这个函数
    ///       是安全的。
    ///     - [trait 对象][trait object]，那么指针里的虚表（vtable，一种记录类型大小、对齐方式等信息的表）部分必须指向
    ///       一个有效的虚表，且它必须是通过 unsizing 强制转换（把定长类型转成不定长类型的自动转换）得到的；并且
    ///       *整个值*的大小（不定长尾部的长度 + 定长前缀）
    ///       必须能用 `isize` 表示。
    ///     - [外部类型][extern type]（extern type，尚不稳定的特性），那么调用这个函数总是
    ///       安全的，但它可能会 panic（异常中断），也可能返回错误的值，因为
    ///       外部类型的内存布局（数据在内存里的摆放方式）是未知的。这和
    ///       对“尾部是外部类型的类型”的引用调用 [`Alignment::of_val`] 时的行为相同。
    ///     - 其他情况：出于保守考虑，不允许调用这个函数。
    ///
    /// [trait object]: ../../book/ch17-02-trait-objects.html
    /// [extern type]: ../../unstable-book/language-features/extern-types.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::mem::Alignment;
    ///
    /// assert_eq!(unsafe { Alignment::of_val_raw(&5i32) }.as_usize(), 4);
    /// ```
    ///
    /// （注意：`i32` 的对齐值[并不保证][type-layout]一定是 `4`；
    /// 也就是说，上面这句断言（检查某个条件是否成立的语句）并不是在所有平台上都能通过。）
    ///
    /// [type-layout]: ../../reference/type-layout.html#r-layout.primitive
    #[inline]
    #[must_use]
    #[stable(feature = "alignment_type", since = "1.102.0")]
    #[rustc_const_stable(feature = "alignment_type", since = "1.102.0")]
    pub const unsafe fn of_val_raw<T: ?Sized>(val: *const T) -> Self {
        // SAFETY: precondition propagated to the caller
        let align = unsafe { mem::align_of_val_raw(val) };
        // SAFETY: `align_of_val_raw` returns valid alignment
        unsafe { Alignment::new_unchecked(align) }
    }

    /// 用一个 `usize` 创建 `Alignment`；如果不成功，就返回 `None`。不成功是指这个值
    /// 不是 2 的幂。
    ///
    /// 注意，`0` 不是 2 的幂，也不是有效的对齐值。
    #[stable(feature = "alignment_type", since = "1.102.0")]
    #[rustc_const_stable(feature = "alignment_type", since = "1.102.0")]
    #[inline]
    pub const fn new(align: usize) -> Option<Self> {
        if align.is_power_of_two() {
            // SAFETY: Just checked it only has one bit set
            Some(unsafe { Self::new_unchecked(align) })
        } else {
            None
        }
    }

    /// 用一个值为 2 的幂的 `usize` 创建 `Alignment`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `align` 必须是 2 的幂。
    ///
    /// 换句话说，它必须等于 `1 << exp`，其中 `exp` 是 `0..usize::BITS` 范围内的某个值。
    /// 它*不能*是零。
    #[stable(feature = "alignment_type", since = "1.102.0")]
    #[rustc_const_stable(feature = "alignment_type", since = "1.102.0")]
    #[inline]
    #[track_caller]
    pub const unsafe fn new_unchecked(align: usize) -> Self {
        assert_unsafe_precondition!(
            check_language_ub,
            "Alignment::new_unchecked requires a power of two",
            (align: usize = align) => align.is_power_of_two()
        );

        // SAFETY: By precondition, this must be a power of two, and
        // our variants encompass all possible powers of two.
        unsafe { mem::transmute::<usize, Alignment>(align) }
    }

    /// 以 [`usize`] 的形式返回对齐值。
    #[stable(feature = "alignment_type", since = "1.102.0")]
    #[rustc_const_stable(feature = "alignment_type", since = "1.102.0")]
    #[inline]
    pub const fn as_usize(self) -> usize {
        // Going through `as_nonzero_usize` helps this be more clearly the inverse of
        // `new_unchecked`, letting MIR optimizations fold it away.

        self.as_nonzero_usize().get()
    }

    /// 以 <code>[NonZero]<[usize]></code> 的形式返回对齐值。
    #[stable(feature = "alignment_type", since = "1.102.0")]
    #[rustc_const_stable(feature = "alignment_type", since = "1.102.0")]
    #[inline]
    pub const fn as_nonzero_usize(self) -> NonZero<usize> {
        // This transmutes directly to avoid the UbCheck in `NonZero::new_unchecked`
        // since there's no way for the user to trip that check anyway -- the
        // validity invariant of the type would have to have been broken earlier --
        // and emitting it in an otherwise simple method is bad for compile time.

        // SAFETY: All the discriminants are non-zero.
        unsafe { mem::transmute::<Alignment, NonZero<usize>>(self) }
    }

    /// 返回对齐值以 2 为底的对数。
    ///
    /// 由于 `self` 表示的是一个 2 的幂，所以这个结果总是精确的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ptr_alignment_type)]
    /// use std::mem::Alignment;
    ///
    /// assert_eq!(Alignment::of::<u8>().log2(), 0);
    /// assert_eq!(Alignment::new(1024).unwrap().log2(), 10);
    /// ```
    #[unstable(feature = "ptr_alignment_type", issue = "165719")]
    #[inline]
    pub const fn log2(self) -> u32 {
        self.as_nonzero_usize().trailing_zeros()
    }

    /// 返回一个位掩码（bit mask，用来按二进制位做比较的一串 0 和 1），可以用它来匹配这个对齐值。
    ///
    /// 它等于 `!(self.as_usize() - 1)`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ptr_alignment_type, ptr_mask)]
    /// use std::mem::Alignment;
    /// use std::ptr::NonNull;
    ///
    /// #[repr(align(1))] struct Align1(u8);
    /// #[repr(align(2))] struct Align2(u16);
    /// #[repr(align(4))] struct Align4(u32);
    /// let one = <NonNull<Align1>>::dangling().as_ptr();
    /// let two = <NonNull<Align2>>::dangling().as_ptr();
    /// let four = <NonNull<Align4>>::dangling().as_ptr();
    ///
    /// assert_eq!(four.mask(Alignment::of::<Align1>().mask()), four);
    /// assert_eq!(four.mask(Alignment::of::<Align2>().mask()), four);
    /// assert_eq!(four.mask(Alignment::of::<Align4>().mask()), four);
    /// assert_ne!(one.mask(Alignment::of::<Align4>().mask()), one);
    /// ```
    #[unstable(feature = "ptr_alignment_type", issue = "165719")]
    // Also #[unstable(feature = "ptr_mask", issue = "98290")]
    #[inline]
    pub const fn mask(self) -> usize {
        // SAFETY: The alignment is always nonzero, and therefore decrementing won't overflow.
        !(unsafe { self.as_usize().unchecked_sub(1) })
    }

    // FIXME(const-hack) Remove me once `Ord::max` is usable in const
    pub(crate) const fn max(a: Self, b: Self) -> Self {
        if a.as_usize() > b.as_usize() { a } else { b }
    }
}

#[stable(feature = "alignment_type", since = "1.102.0")]
impl fmt::Debug for Alignment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} (1 << {:?})", self.as_nonzero_usize(), self.log2())
    }
}

#[stable(feature = "alignment_type", since = "1.102.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl TryFrom<NonZero<usize>> for Alignment {
    type Error = num::TryFromIntError;

    #[inline]
    fn try_from(align: NonZero<usize>) -> Result<Alignment, Self::Error> {
        align.get().try_into()
    }
}

#[stable(feature = "alignment_type", since = "1.102.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl TryFrom<usize> for Alignment {
    type Error = num::TryFromIntError;

    #[inline]
    fn try_from(align: usize) -> Result<Alignment, Self::Error> {
        Self::new(align).ok_or(num::TryFromIntError(num::IntErrorKind::NotAPowerOfTwo))
    }
}

#[stable(feature = "alignment_type", since = "1.102.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<Alignment> for NonZero<usize> {
    #[inline]
    fn from(align: Alignment) -> NonZero<usize> {
        align.as_nonzero_usize()
    }
}

#[stable(feature = "alignment_type", since = "1.102.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<Alignment> for usize {
    #[inline]
    fn from(align: Alignment) -> usize {
        align.as_usize()
    }
}

#[stable(feature = "alignment_type", since = "1.102.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl cmp::Ord for Alignment {
    #[inline]
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        self.as_nonzero_usize().cmp(&other.as_nonzero_usize())
    }
}

#[stable(feature = "alignment_type", since = "1.102.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl cmp::PartialOrd for Alignment {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[stable(feature = "alignment_type", since = "1.102.0")]
impl hash::Hash for Alignment {
    #[inline]
    fn hash<H: hash::Hasher>(&self, state: &mut H) {
        self.as_nonzero_usize().hash(state)
    }
}

/// 返回 [`Alignment::MIN`]，它对任何类型都有效。
#[stable(feature = "alignment_type", since = "1.102.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl Default for Alignment {
    fn default() -> Alignment {
        Alignment::MIN
    }
}

#[cfg(target_pointer_width = "16")]
#[derive(Copy)]
#[derive_const(Clone, PartialEq, Eq)]
#[repr(usize)]
enum AlignmentEnum {
    _Align1Shl0 = 1 << 0,
    _Align1Shl1 = 1 << 1,
    _Align1Shl2 = 1 << 2,
    _Align1Shl3 = 1 << 3,
    _Align1Shl4 = 1 << 4,
    _Align1Shl5 = 1 << 5,
    _Align1Shl6 = 1 << 6,
    _Align1Shl7 = 1 << 7,
    _Align1Shl8 = 1 << 8,
    _Align1Shl9 = 1 << 9,
    _Align1Shl10 = 1 << 10,
    _Align1Shl11 = 1 << 11,
    _Align1Shl12 = 1 << 12,
    _Align1Shl13 = 1 << 13,
    _Align1Shl14 = 1 << 14,
    _Align1Shl15 = 1 << 15,
}

#[cfg(target_pointer_width = "32")]
#[derive(Copy)]
#[derive_const(Clone, PartialEq, Eq)]
#[repr(usize)]
enum AlignmentEnum {
    _Align1Shl0 = 1 << 0,
    _Align1Shl1 = 1 << 1,
    _Align1Shl2 = 1 << 2,
    _Align1Shl3 = 1 << 3,
    _Align1Shl4 = 1 << 4,
    _Align1Shl5 = 1 << 5,
    _Align1Shl6 = 1 << 6,
    _Align1Shl7 = 1 << 7,
    _Align1Shl8 = 1 << 8,
    _Align1Shl9 = 1 << 9,
    _Align1Shl10 = 1 << 10,
    _Align1Shl11 = 1 << 11,
    _Align1Shl12 = 1 << 12,
    _Align1Shl13 = 1 << 13,
    _Align1Shl14 = 1 << 14,
    _Align1Shl15 = 1 << 15,
    _Align1Shl16 = 1 << 16,
    _Align1Shl17 = 1 << 17,
    _Align1Shl18 = 1 << 18,
    _Align1Shl19 = 1 << 19,
    _Align1Shl20 = 1 << 20,
    _Align1Shl21 = 1 << 21,
    _Align1Shl22 = 1 << 22,
    _Align1Shl23 = 1 << 23,
    _Align1Shl24 = 1 << 24,
    _Align1Shl25 = 1 << 25,
    _Align1Shl26 = 1 << 26,
    _Align1Shl27 = 1 << 27,
    _Align1Shl28 = 1 << 28,
    _Align1Shl29 = 1 << 29,
    _Align1Shl30 = 1 << 30,
    _Align1Shl31 = 1 << 31,
}

#[cfg(target_pointer_width = "64")]
#[derive(Copy)]
#[derive_const(Clone, PartialEq, Eq)]
#[repr(usize)]
enum AlignmentEnum {
    _Align1Shl0 = 1 << 0,
    _Align1Shl1 = 1 << 1,
    _Align1Shl2 = 1 << 2,
    _Align1Shl3 = 1 << 3,
    _Align1Shl4 = 1 << 4,
    _Align1Shl5 = 1 << 5,
    _Align1Shl6 = 1 << 6,
    _Align1Shl7 = 1 << 7,
    _Align1Shl8 = 1 << 8,
    _Align1Shl9 = 1 << 9,
    _Align1Shl10 = 1 << 10,
    _Align1Shl11 = 1 << 11,
    _Align1Shl12 = 1 << 12,
    _Align1Shl13 = 1 << 13,
    _Align1Shl14 = 1 << 14,
    _Align1Shl15 = 1 << 15,
    _Align1Shl16 = 1 << 16,
    _Align1Shl17 = 1 << 17,
    _Align1Shl18 = 1 << 18,
    _Align1Shl19 = 1 << 19,
    _Align1Shl20 = 1 << 20,
    _Align1Shl21 = 1 << 21,
    _Align1Shl22 = 1 << 22,
    _Align1Shl23 = 1 << 23,
    _Align1Shl24 = 1 << 24,
    _Align1Shl25 = 1 << 25,
    _Align1Shl26 = 1 << 26,
    _Align1Shl27 = 1 << 27,
    _Align1Shl28 = 1 << 28,
    _Align1Shl29 = 1 << 29,
    _Align1Shl30 = 1 << 30,
    _Align1Shl31 = 1 << 31,
    _Align1Shl32 = 1 << 32,
    _Align1Shl33 = 1 << 33,
    _Align1Shl34 = 1 << 34,
    _Align1Shl35 = 1 << 35,
    _Align1Shl36 = 1 << 36,
    _Align1Shl37 = 1 << 37,
    _Align1Shl38 = 1 << 38,
    _Align1Shl39 = 1 << 39,
    _Align1Shl40 = 1 << 40,
    _Align1Shl41 = 1 << 41,
    _Align1Shl42 = 1 << 42,
    _Align1Shl43 = 1 << 43,
    _Align1Shl44 = 1 << 44,
    _Align1Shl45 = 1 << 45,
    _Align1Shl46 = 1 << 46,
    _Align1Shl47 = 1 << 47,
    _Align1Shl48 = 1 << 48,
    _Align1Shl49 = 1 << 49,
    _Align1Shl50 = 1 << 50,
    _Align1Shl51 = 1 << 51,
    _Align1Shl52 = 1 << 52,
    _Align1Shl53 = 1 << 53,
    _Align1Shl54 = 1 << 54,
    _Align1Shl55 = 1 << 55,
    _Align1Shl56 = 1 << 56,
    _Align1Shl57 = 1 << 57,
    _Align1Shl58 = 1 << 58,
    _Align1Shl59 = 1 << 59,
    _Align1Shl60 = 1 << 60,
    _Align1Shl61 = 1 << 61,
    _Align1Shl62 = 1 << 62,
    _Align1Shl63 = 1 << 63,
}
