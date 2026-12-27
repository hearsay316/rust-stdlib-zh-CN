//! # <a id="replacement-range-types"></a>替换用的范围类型
//!
//! 这个模块中的类型旨在将来的某个 edition 中取代旧式的 `Range`、
//! `RangeInclusive`、`RangeToInclusive` 和 `RangeFrom` 类型。
//!
//! ```
//! use core::range::{Range, RangeFrom, RangeInclusive, RangeToInclusive};
//!
//! let arr = [0, 1, 2, 3, 4];
//! assert_eq!(arr[                        ..   ], [0, 1, 2, 3, 4]);
//! assert_eq!(arr[                        .. 3 ], [0, 1, 2      ]);
//! assert_eq!(arr[RangeToInclusive::from( ..=3)], [0, 1, 2, 3   ]);
//! assert_eq!(arr[       RangeFrom::from(1..  )], [   1, 2, 3, 4]);
//! assert_eq!(arr[           Range::from(1..3 )], [   1, 2      ]);
//! assert_eq!(arr[  RangeInclusive::from(1..=3)], [   1, 2, 3   ]);
//! ```

use crate::fmt;
use crate::hash::Hash;
use crate::marker::Destruct;

mod iter;

#[stable(feature = "new_range_api_legacy", since = "1.98.0")]
pub mod legacy;

use core::ops::Bound::{self, Excluded, Included, Unbounded};

#[doc(inline)]
#[stable(feature = "new_range_from_api", since = "1.96.0")]
pub use iter::RangeFromIter;
#[doc(inline)]
#[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
pub use iter::RangeInclusiveIter;
#[doc(inline)]
#[stable(feature = "new_range_api", since = "1.96.0")]
pub use iter::RangeIter;

use crate::iter::Step;
// FIXME(one_sided_range): These types should move into this module.
// FIXME(range_into_bounds): Ditto. Also consider re-exporting `RangeBounds` and related.
use crate::ops::{IntoBounds, OneSidedRange, OneSidedRangeBound, RangeBounds};
#[doc(inline)]
#[stable(feature = "new_range_api_exports", since = "1.98.0")]
pub use crate::ops::{RangeFull, RangeTo};

/// 一个（半开的）范围，它的下界是包含的，上界是不包含的。
///
/// `Range` 包含所有满足 `start <= x < end` 的值。
/// 如果 `start >= end`，它就是空的。
///
/// 注意，这个类型并不适合表示所有可能的范围。例如，`Range<u8>`
/// 不能表示覆盖整个 `u8` 的范围。如果你需要，请使用 [`(Bound<T>, Bound<T>)`][Bound]，
/// 它是一个能存储任意范围的类型。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use core::range::Range;
///
/// assert_eq!(Range::from(3..5), Range { start: 3, end: 5 });
/// assert_eq!(3 + 4 + 5, Range::from(3..6).into_iter().sum());
/// ```
///
/// # <a id="edition-notes"></a>Edition 说明
///
/// 计划在将来的某个 edition 中让语法 `start..end` 构造这个
/// 类型，但目前它还不这样做。
#[lang = "RangeCopy"]
#[derive(Copy, Hash)]
#[derive_const(Clone, Default, PartialEq, Eq)]
#[stable(feature = "new_range_api", since = "1.96.0")]
pub struct Range<Idx> {
    /// 范围的下界（包含）。
    #[stable(feature = "new_range_api", since = "1.96.0")]
    pub start: Idx,
    /// 范围的上界（不包含）。
    #[stable(feature = "new_range_api", since = "1.96.0")]
    pub end: Idx,
}

#[stable(feature = "new_range_api", since = "1.96.0")]
impl<Idx: fmt::Debug> fmt::Debug for Range<Idx> {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.start.fmt(fmt)?;
        write!(fmt, "..")?;
        self.end.fmt(fmt)?;
        Ok(())
    }
}

impl<Idx: Step> Range<Idx> {
    /// 创建一个遍历这个范围内的元素的迭代器。
    ///
    /// `.clone().into_iter()` 的简写
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::range::Range;
    ///
    /// let mut i = Range::from(3..9).iter().map(|n| n*n);
    /// assert_eq!(i.next(), Some(9));
    /// assert_eq!(i.next(), Some(16));
    /// assert_eq!(i.next(), Some(25));
    /// ```
    #[stable(feature = "new_range_api", since = "1.96.0")]
    #[inline]
    pub fn iter(&self) -> RangeIter<Idx> {
        self.clone().into_iter()
    }
}

impl<Idx: PartialOrd<Idx>> Range<Idx> {
    /// 如果 `item` 包含在这个范围内，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::range::Range;
    ///
    /// assert!(!Range::from(3..5).contains(&2));
    /// assert!( Range::from(3..5).contains(&3));
    /// assert!( Range::from(3..5).contains(&4));
    /// assert!(!Range::from(3..5).contains(&5));
    ///
    /// assert!(!Range::from(3..3).contains(&3));
    /// assert!(!Range::from(3..2).contains(&3));
    ///
    /// assert!( Range::from(0.0..1.0).contains(&0.5));
    /// assert!(!Range::from(0.0..1.0).contains(&f32::NAN));
    /// assert!(!Range::from(0.0..f32::NAN).contains(&0.5));
    /// assert!(!Range::from(f32::NAN..1.0).contains(&0.5));
    /// ```
    #[inline]
    #[stable(feature = "new_range_api", since = "1.96.0")]
    #[rustc_const_unstable(feature = "const_range", issue = "none")]
    pub const fn contains<U>(&self, item: &U) -> bool
    where
        Idx: [const] PartialOrd<U>,
        U: ?Sized + [const] PartialOrd<Idx>,
    {
        <Self as RangeBounds<Idx>>::contains(self, item)
    }

    /// 如果这个范围不包含任何元素，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::range::Range;
    ///
    /// assert!(!Range::from(3..5).is_empty());
    /// assert!( Range::from(3..3).is_empty());
    /// assert!( Range::from(3..2).is_empty());
    /// ```
    ///
    /// 如果任何一边是不可比较的，这个范围就是空的：
    ///
    /// ```
    /// use core::range::Range;
    ///
    /// assert!(!Range::from(3.0..5.0).is_empty());
    /// assert!( Range::from(3.0..f32::NAN).is_empty());
    /// assert!( Range::from(f32::NAN..5.0).is_empty());
    /// ```
    #[inline]
    #[stable(feature = "new_range_api", since = "1.96.0")]
    #[rustc_const_unstable(feature = "const_range", issue = "none")]
    #[expect(clippy::neg_cmp_op_on_partial_ord, reason = "incomparable ranges are empty")]
    pub const fn is_empty(&self) -> bool
    where
        Idx: [const] PartialOrd,
    {
        !(self.start < self.end)
    }
}

#[stable(feature = "new_range_api", since = "1.96.0")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeBounds<T> for Range<T> {
    fn start_bound(&self) -> Bound<&T> {
        Included(&self.start)
    }
    fn end_bound(&self) -> Bound<&T> {
        Excluded(&self.end)
    }
}

// This impl intentionally does not have `T: ?Sized`;
// see https://github.com/rust-lang/rust/pull/61584 for discussion of why.
//
/// 如果你需要在 `T` 是无大小类型的地方使用这个实现，
/// 请考虑对 [`Bound<&T>`][Bound] 的二元组使用 `RangeBounds` 实现，
/// 也就是把 `start..end` 替换为 `(Bound::Included(start), Bound::Excluded(end))`。
#[stable(feature = "new_range_api", since = "1.96.0")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeBounds<T> for Range<&T> {
    fn start_bound(&self) -> Bound<&T> {
        Included(self.start)
    }
    fn end_bound(&self) -> Bound<&T> {
        Excluded(self.end)
    }
}

#[unstable(feature = "range_into_bounds", issue = "136903")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> IntoBounds<T> for Range<T> {
    fn into_bounds(self) -> (Bound<T>, Bound<T>) {
        (Included(self.start), Excluded(self.end))
    }
}

#[stable(feature = "new_range_api", since = "1.96.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<Range<T>> for legacy::Range<T> {
    #[inline]
    fn from(value: Range<T>) -> Self {
        Self { start: value.start, end: value.end }
    }
}
#[stable(feature = "new_range_api", since = "1.96.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<legacy::Range<T>> for Range<T> {
    #[inline]
    fn from(value: legacy::Range<T>) -> Self {
        Self { start: value.start, end: value.end }
    }
}

/// 一个下界和上界都包含的范围。
///
/// `RangeInclusive` 包含所有满足 `x >= start`
/// 且 `x <= last` 的值。除非 `start <= last`，否则它是空的。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use core::range::RangeInclusive;
///
/// assert_eq!(RangeInclusive::from(3..=5), RangeInclusive { start: 3, last: 5 });
/// assert_eq!(3 + 4 + 5, RangeInclusive::from(3..=5).into_iter().sum());
/// ```
///
/// # <a id="edition-notes"></a>Edition 说明
///
/// 计划在将来的某个 edition 中让语法 `start..=last` 构造这个
/// 类型，但目前它还不这样做。
#[lang = "RangeInclusiveCopy"]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
pub struct RangeInclusive<Idx> {
    /// 范围的下界（包含）。
    #[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
    pub start: Idx,
    /// 范围的上界（包含）。
    #[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
    pub last: Idx,
}

#[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
impl<Idx: fmt::Debug> fmt::Debug for RangeInclusive<Idx> {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.start.fmt(fmt)?;
        write!(fmt, "..=")?;
        self.last.fmt(fmt)?;
        Ok(())
    }
}

impl<Idx: PartialOrd<Idx>> RangeInclusive<Idx> {
    /// 如果 `item` 包含在这个范围内，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::range::RangeInclusive;
    ///
    /// assert!(!RangeInclusive::from(3..=5).contains(&2));
    /// assert!( RangeInclusive::from(3..=5).contains(&3));
    /// assert!( RangeInclusive::from(3..=5).contains(&4));
    /// assert!( RangeInclusive::from(3..=5).contains(&5));
    /// assert!(!RangeInclusive::from(3..=5).contains(&6));
    ///
    /// assert!( RangeInclusive::from(3..=3).contains(&3));
    /// assert!(!RangeInclusive::from(3..=2).contains(&3));
    ///
    /// assert!( RangeInclusive::from(0.0..=1.0).contains(&1.0));
    /// assert!(!RangeInclusive::from(0.0..=1.0).contains(&f32::NAN));
    /// assert!(!RangeInclusive::from(0.0..=f32::NAN).contains(&0.0));
    /// assert!(!RangeInclusive::from(f32::NAN..=1.0).contains(&1.0));
    /// ```
    #[inline]
    #[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
    #[rustc_const_unstable(feature = "const_range", issue = "none")]
    pub const fn contains<U>(&self, item: &U) -> bool
    where
        Idx: [const] PartialOrd<U>,
        U: ?Sized + [const] PartialOrd<Idx>,
    {
        <Self as RangeBounds<Idx>>::contains(self, item)
    }

    /// 如果这个范围不包含任何元素，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::range::RangeInclusive;
    ///
    /// assert!(!RangeInclusive::from(3..=5).is_empty());
    /// assert!(!RangeInclusive::from(3..=3).is_empty());
    /// assert!( RangeInclusive::from(3..=2).is_empty());
    /// ```
    ///
    /// 如果任何一边是不可比较的，这个范围就是空的：
    ///
    /// ```
    /// use core::range::RangeInclusive;
    ///
    /// assert!(!RangeInclusive::from(3.0..=5.0).is_empty());
    /// assert!( RangeInclusive::from(3.0..=f32::NAN).is_empty());
    /// assert!( RangeInclusive::from(f32::NAN..=5.0).is_empty());
    /// ```
    #[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
    #[inline]
    #[rustc_const_unstable(feature = "const_range", issue = "none")]
    #[expect(clippy::neg_cmp_op_on_partial_ord, reason = "incomparable ranges are empty")]
    pub const fn is_empty(&self) -> bool
    where
        Idx: [const] PartialOrd,
    {
        !(self.start <= self.last)
    }
}

impl<Idx: Step> RangeInclusive<Idx> {
    /// 创建一个遍历这个范围内的元素的迭代器。
    ///
    /// `.clone().into_iter()` 的简写
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::range::RangeInclusive;
    ///
    /// let mut i = RangeInclusive::from(3..=8).iter().map(|n| n*n);
    /// assert_eq!(i.next(), Some(9));
    /// assert_eq!(i.next(), Some(16));
    /// assert_eq!(i.next(), Some(25));
    /// ```
    #[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
    #[inline]
    pub fn iter(&self) -> RangeInclusiveIter<Idx> {
        self.clone().into_iter()
    }
}

#[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeBounds<T> for RangeInclusive<T> {
    fn start_bound(&self) -> Bound<&T> {
        Included(&self.start)
    }
    fn end_bound(&self) -> Bound<&T> {
        Included(&self.last)
    }
}

// This impl intentionally does not have `T: ?Sized`;
// see https://github.com/rust-lang/rust/pull/61584 for discussion of why.
//
/// 如果你需要在 `T` 是无大小类型的地方使用这个实现，
/// 请考虑对 [`Bound<&T>`][Bound] 的二元组使用 `RangeBounds` 实现，
/// 也就是把 `start..=end` 替换为 `(Bound::Included(start), Bound::Included(end))`。
#[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeBounds<T> for RangeInclusive<&T> {
    fn start_bound(&self) -> Bound<&T> {
        Included(self.start)
    }
    fn end_bound(&self) -> Bound<&T> {
        Included(self.last)
    }
}

// #[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
#[unstable(feature = "range_into_bounds", issue = "136903")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> IntoBounds<T> for RangeInclusive<T> {
    fn into_bounds(self) -> (Bound<T>, Bound<T>) {
        (Included(self.start), Included(self.last))
    }
}

#[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<RangeInclusive<T>> for legacy::RangeInclusive<T> {
    #[inline]
    fn from(value: RangeInclusive<T>) -> Self {
        Self::new(value.start, value.last)
    }
}
#[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<legacy::RangeInclusive<T>> for RangeInclusive<T> {
    /// 把一个旧式的范围转换为一个非旧式的范围，可能会 panic。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个旧式的范围迭代器已经耗尽，
    /// 这个函数要么 panic，要么返回一个空的范围。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::range::legacy;
    /// use core::range::RangeInclusive;
    ///
    /// let single: legacy::RangeInclusive<i32> = 0..=1;
    /// let single = RangeInclusive::from(single);
    /// assert_eq!((single.start, single.last), (0, 1));
    ///
    /// let empty: legacy::RangeInclusive<i32> = 0..=0;
    /// let empty = RangeInclusive::from(empty);
    /// assert_eq!((empty.start, empty.last), (0, 0));
    /// ```
    ///
    /// ```
    /// # // This test requires unwinding to work.
    /// # // Disable it when unwinding isn't available.
    /// # #[cfg(panic = "unwind")]
    /// # fn main() {
    /// use core::range::legacy;
    /// use core::range::RangeInclusive;
    /// use std::panic::catch_unwind;
    ///
    /// let mut exhausted: legacy::RangeInclusive<i32> = 0..=0;
    /// exhausted.next();
    /// let result = catch_unwind(|| RangeInclusive::from(exhausted));
    /// // The `from` call either panicked or returned an empty range.
    /// assert!(result.is_err() || result.is_ok_and(|range| range.is_empty()));
    /// # }
    /// # #[cfg(not(panic = "unwind"))]
    /// # fn main() {}
    /// ```
    #[inline]
    fn from(value: legacy::RangeInclusive<T>) -> Self {
        assert!(
            !value.exhausted,
            "attempted to convert from an exhausted `legacy::RangeInclusive`"
        );

        let (start, last) = value.into_inner();
        RangeInclusive { start, last }
    }
}

/// 一个只有下界（包含）的范围。
///
/// `RangeFrom` 包含所有满足 `x >= start` 的值。
///
/// *注意*：在 [`IntoIterator`] 实现中发生的溢出（当所包含的
/// 数据类型达到它的数值极限时）可以 panic、回绕或者
/// 饱和。这种行为由 [`Step`] trait 的实现
/// 定义。对于基本整数类型，这遵循通常的规则，并且
/// 遵循溢出检查配置（调试模式下 panic，发布模式下回绕）。和
/// 它的旧式对应物不同，这个迭代器只会在产出了
/// 最大值之后才 panic（在启用溢出检查时）。
///
/// [`Step`]: crate::iter::Step
///
/// # <a id="examples"></a>示例
///
/// ```
/// use core::range::RangeFrom;
///
/// assert_eq!(RangeFrom::from(2..), core::range::RangeFrom { start: 2 });
/// assert_eq!(2 + 3 + 4, RangeFrom::from(2..).into_iter().take(3).sum());
/// ```
///
/// # <a id="edition-notes"></a>Edition 说明
///
/// 计划在将来的某个 edition 中让语法 `start..` 构造这个
/// 类型，但目前它还不这样做。
#[lang = "RangeFromCopy"]
#[derive(Copy, Hash)]
#[derive_const(Clone, PartialEq, Eq)]
#[stable(feature = "new_range_from_api", since = "1.96.0")]
pub struct RangeFrom<Idx> {
    /// 范围的下界（包含）。
    #[stable(feature = "new_range_from_api", since = "1.96.0")]
    pub start: Idx,
}

#[stable(feature = "new_range_from_api", since = "1.96.0")]
impl<Idx: fmt::Debug> fmt::Debug for RangeFrom<Idx> {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.start.fmt(fmt)?;
        write!(fmt, "..")?;
        Ok(())
    }
}

impl<Idx: Step> RangeFrom<Idx> {
    /// 创建一个遍历这个范围内的元素的迭代器。
    ///
    /// `.clone().into_iter()` 的简写
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::range::RangeFrom;
    ///
    /// let mut i = RangeFrom::from(3..).iter().map(|n| n*n);
    /// assert_eq!(i.next(), Some(9));
    /// assert_eq!(i.next(), Some(16));
    /// assert_eq!(i.next(), Some(25));
    /// ```
    #[stable(feature = "new_range_from_api", since = "1.96.0")]
    #[inline]
    pub fn iter(&self) -> RangeFromIter<Idx> {
        self.clone().into_iter()
    }
}

impl<Idx: PartialOrd<Idx>> RangeFrom<Idx> {
    /// 如果 `item` 包含在这个范围内，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::range::RangeFrom;
    ///
    /// assert!(!RangeFrom::from(3..).contains(&2));
    /// assert!( RangeFrom::from(3..).contains(&3));
    /// assert!( RangeFrom::from(3..).contains(&1_000_000_000));
    ///
    /// assert!( RangeFrom::from(0.0..).contains(&0.5));
    /// assert!(!RangeFrom::from(0.0..).contains(&f32::NAN));
    /// assert!(!RangeFrom::from(f32::NAN..).contains(&0.5));
    /// ```
    #[inline]
    #[stable(feature = "new_range_from_api", since = "1.96.0")]
    #[rustc_const_unstable(feature = "const_range", issue = "none")]
    pub const fn contains<U>(&self, item: &U) -> bool
    where
        Idx: [const] PartialOrd<U>,
        U: ?Sized + [const] PartialOrd<Idx>,
    {
        <Self as RangeBounds<Idx>>::contains(self, item)
    }
}

#[stable(feature = "new_range_from_api", since = "1.96.0")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeBounds<T> for RangeFrom<T> {
    fn start_bound(&self) -> Bound<&T> {
        Included(&self.start)
    }
    fn end_bound(&self) -> Bound<&T> {
        Unbounded
    }
}

// This impl intentionally does not have `T: ?Sized`;
// see https://github.com/rust-lang/rust/pull/61584 for discussion of why.
//
/// 如果你需要在 `T` 是无大小类型的地方使用这个实现，
/// 请考虑对 [`Bound<&T>`][Bound] 的二元组使用 `RangeBounds` 实现，
/// 也就是把 `start..` 替换为 `(Bound::Included(start), Bound::Unbounded)`。
#[stable(feature = "new_range_from_api", since = "1.96.0")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeBounds<T> for RangeFrom<&T> {
    fn start_bound(&self) -> Bound<&T> {
        Included(self.start)
    }
    fn end_bound(&self) -> Bound<&T> {
        Unbounded
    }
}

#[unstable(feature = "range_into_bounds", issue = "136903")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> IntoBounds<T> for RangeFrom<T> {
    fn into_bounds(self) -> (Bound<T>, Bound<T>) {
        (Included(self.start), Unbounded)
    }
}

#[unstable(feature = "one_sided_range", issue = "69780")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> OneSidedRange<T> for RangeFrom<T>
where
    Self: RangeBounds<T>,
{
    fn bound(self) -> (OneSidedRangeBound, T) {
        (OneSidedRangeBound::StartInclusive, self.start)
    }
}

#[stable(feature = "new_range_from_api", since = "1.96.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const impl<T> From<RangeFrom<T>> for legacy::RangeFrom<T> {
    #[inline]
    fn from(value: RangeFrom<T>) -> Self {
        Self { start: value.start }
    }
}
#[stable(feature = "new_range_from_api", since = "1.96.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const impl<T> From<legacy::RangeFrom<T>> for RangeFrom<T> {
    #[inline]
    fn from(value: legacy::RangeFrom<T>) -> Self {
        Self { start: value.start }
    }
}

/// 一个只有上界（包含）的范围。
///
/// `RangeToInclusive` 包含所有满足 `x <= last` 的值。
/// 它不能用作 [`Iterator`]，因为它没有起点。
///
/// # <a id="examples"></a>示例
///
/// ```standalone_crate
/// #![feature(new_range)]
/// assert_eq!((..=5), std::range::RangeToInclusive { last: 5 });
/// ```
///
/// 它没有 [`IntoIterator`] 实现，所以你不能直接在
/// `for` 循环中使用它。这样是编译不过的：
///
/// ```compile_fail,E0277
/// // error[E0277]: the trait bound `std::range::RangeToInclusive<{integer}>:
/// // std::iter::Iterator` is not satisfied
/// for i in ..=5 {
///     // ...
/// }
/// ```
///
/// 当用作[切片索引][slicing index]时，`RangeToInclusive` 会产生一个切片，包含
/// 数组中直到（并包括）`last` 所指示的下标的所有元素。
///
/// ```
/// let arr = [0, 1, 2, 3, 4];
/// assert_eq!(arr[ ..  ], [0, 1, 2, 3, 4]);
/// assert_eq!(arr[ .. 3], [0, 1, 2      ]);
/// assert_eq!(arr[ ..=3], [0, 1, 2, 3   ]); // This is a `RangeToInclusive`
/// assert_eq!(arr[1..  ], [   1, 2, 3, 4]);
/// assert_eq!(arr[1.. 3], [   1, 2      ]);
/// assert_eq!(arr[1..=3], [   1, 2, 3   ]);
/// ```
///
/// [slicing index]: crate::slice::SliceIndex
///
/// # <a id="edition-notes"></a>Edition 说明
///
/// 计划在将来的某个 edition 中让语法 `..=last` 构造这个
/// 类型，但目前它还不这样做。
#[lang = "RangeToInclusiveCopy"]
#[doc(alias = "..=")]
#[derive(Copy, Clone, PartialEq, Eq, Hash)]
#[stable(feature = "new_range_to_inclusive_api", since = "1.96.0")]
pub struct RangeToInclusive<Idx> {
    /// 范围的上界（包含）
    #[stable(feature = "new_range_to_inclusive_api", since = "1.96.0")]
    pub last: Idx,
}

#[stable(feature = "new_range_to_inclusive_api", since = "1.96.0")]
impl<Idx: fmt::Debug> fmt::Debug for RangeToInclusive<Idx> {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(fmt, "..=")?;
        self.last.fmt(fmt)?;
        Ok(())
    }
}

impl<Idx: PartialOrd<Idx>> RangeToInclusive<Idx> {
    /// 如果 `item` 包含在这个范围内，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert!( (..=5).contains(&-1_000_000_000));
    /// assert!( (..=5).contains(&5));
    /// assert!(!(..=5).contains(&6));
    ///
    /// assert!( (..=1.0).contains(&1.0));
    /// assert!(!(..=1.0).contains(&f32::NAN));
    /// assert!(!(..=f32::NAN).contains(&0.5));
    /// ```
    #[inline]
    #[stable(feature = "new_range_to_inclusive_api", since = "1.96.0")]
    #[rustc_const_unstable(feature = "const_range", issue = "none")]
    pub const fn contains<U>(&self, item: &U) -> bool
    where
        Idx: [const] PartialOrd<U>,
        U: ?Sized + [const] PartialOrd<Idx>,
    {
        <Self as RangeBounds<Idx>>::contains(self, item)
    }
}

#[stable(feature = "new_range_to_inclusive_api", since = "1.96.0")]
impl<T> From<legacy::RangeToInclusive<T>> for RangeToInclusive<T> {
    fn from(value: legacy::RangeToInclusive<T>) -> Self {
        Self { last: value.end }
    }
}
#[stable(feature = "new_range_to_inclusive_api", since = "1.96.0")]
impl<T> From<RangeToInclusive<T>> for legacy::RangeToInclusive<T> {
    fn from(value: RangeToInclusive<T>) -> Self {
        Self { end: value.last }
    }
}

// RangeToInclusive<Idx> cannot impl From<RangeTo<Idx>>
// because underflow would be possible with (..0).into()

#[stable(feature = "new_range_to_inclusive_api", since = "1.96.0")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeBounds<T> for RangeToInclusive<T> {
    fn start_bound(&self) -> Bound<&T> {
        Unbounded
    }
    fn end_bound(&self) -> Bound<&T> {
        Included(&self.last)
    }
}

#[stable(feature = "new_range_to_inclusive_api", since = "1.96.0")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeBounds<T> for RangeToInclusive<&T> {
    fn start_bound(&self) -> Bound<&T> {
        Unbounded
    }
    fn end_bound(&self) -> Bound<&T> {
        Included(self.last)
    }
}

#[unstable(feature = "range_into_bounds", issue = "136903")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> IntoBounds<T> for RangeToInclusive<T> {
    fn into_bounds(self) -> (Bound<T>, Bound<T>) {
        (Unbounded, Included(self.last))
    }
}

#[unstable(feature = "one_sided_range", issue = "69780")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> OneSidedRange<T> for RangeToInclusive<T>
where
    Self: RangeBounds<T>,
{
    fn bound(self) -> (OneSidedRangeBound, T) {
        (OneSidedRangeBound::EndInclusive, self.last)
    }
}

/// 计算两个范围的交集，返回尽可能具体的范围类型。
///
/// 这个 trait 并没有为所有组合都实现，只为那些有合适的
/// `Self::Intersection` 类型可用的组合实现。
///
/// 不过，因为 `(Bound<T>, Bound<T>): RangeIntersect`，所以在需要时，你总是可以
/// 对任意两个 [`IntoBounds`] 类型使用 `a.into_bounds().intersect(b.into_bounds())`。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(range_intersect)]
/// use core::range::{Range, RangeFrom, RangeInclusive, RangeIntersect};
///
/// assert_eq!(
///     Range::from(-12..387).intersect(Range::from(0..256)),
///     Range::from(0..256),
/// );
/// assert_eq!(
///     RangeFrom::from(3..).intersect(..5),
///     Range::from(3..5),
/// );
/// assert_eq!(
///     RangeInclusive::from(1..=9).intersect(RangeFrom::from(5..)),
///     RangeInclusive::from(5..=9),
/// );
/// ```
///
/// 结合 `is_empty` 来判断两个范围是否重叠：
///
/// ```
/// #![feature(range_intersect)]
/// use core::range::{Range, RangeFrom, RangeIntersect};
///
/// assert!(!RangeFrom::from(3..).intersect(..5).is_empty());
/// assert!(!Range::from(-12..387).intersect(Range::from(0..256)).is_empty());
/// assert!(Range::from(1..5).intersect(RangeFrom::from(6..)).is_empty());
/// ```
#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
pub const trait RangeIntersect<Rhs = Self>: Sized {
    /// 交集得到的范围类型。
    #[unstable(feature = "range_intersect", issue = "165428")]
    type Intersection;

    /// 计算 `self` 和 `rhs` 的交集。
    #[unstable(feature = "range_intersect", issue = "165428")]
    #[must_use]
    fn intersect(self, rhs: Rhs) -> Self::Intersection;
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect for (Bound<T>, Bound<T>)
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = Self;

    #[inline]
    fn intersect(self, rhs: Self) -> Self::Intersection {
        let (self_start, self_end) = self;
        let (other_start, other_end) = rhs;

        let start = match (self_start, other_start) {
            (Included(a), Included(b)) => Included(Ord::max(a, b)),
            (Excluded(a), Excluded(b)) => Excluded(Ord::max(a, b)),
            (Unbounded, Unbounded) => Unbounded,

            (x, Unbounded) | (Unbounded, x) => x,

            (Included(i), Excluded(e)) | (Excluded(e), Included(i)) => {
                if i > e {
                    Included(i)
                } else {
                    Excluded(e)
                }
            }
        };
        let end = match (self_end, other_end) {
            (Included(a), Included(b)) => Included(Ord::min(a, b)),
            (Excluded(a), Excluded(b)) => Excluded(Ord::min(a, b)),
            (Unbounded, Unbounded) => Unbounded,

            (x, Unbounded) | (Unbounded, x) => x,

            (Included(i), Excluded(e)) | (Excluded(e), Included(i)) => {
                if i < e {
                    Included(i)
                } else {
                    Excluded(e)
                }
            }
        };

        (start, end)
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect for Range<T>
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = Range<T>;

    #[inline]
    fn intersect(self, rhs: Self) -> Self::Intersection {
        Range { start: Ord::max(self.start, rhs.start), end: Ord::min(self.end, rhs.end) }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeFrom<T>> for Range<T>
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = Range<T>;

    #[inline]
    fn intersect(self, rhs: RangeFrom<T>) -> Self::Intersection {
        Range { start: Ord::max(self.start, rhs.start), end: self.end }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeTo<T>> for Range<T>
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = Range<T>;

    #[inline]
    fn intersect(self, rhs: RangeTo<T>) -> Self::Intersection {
        Range { start: self.start, end: Ord::min(self.end, rhs.end) }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeFull> for Range<T> {
    type Intersection = Range<T>;

    #[inline]
    fn intersect(self, _rhs: RangeFull) -> Self::Intersection {
        self
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<Range<T>> for RangeFrom<T>
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = Range<T>;

    #[inline]
    fn intersect(self, rhs: Range<T>) -> Self::Intersection {
        Range { start: Ord::max(self.start, rhs.start), end: rhs.end }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect for RangeFrom<T>
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = RangeFrom<T>;

    #[inline]
    fn intersect(self, rhs: Self) -> Self::Intersection {
        RangeFrom { start: Ord::max(self.start, rhs.start) }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeTo<T>> for RangeFrom<T> {
    type Intersection = Range<T>;

    #[inline]
    fn intersect(self, rhs: RangeTo<T>) -> Self::Intersection {
        Range { start: self.start, end: rhs.end }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeFull> for RangeFrom<T> {
    type Intersection = RangeFrom<T>;

    #[inline]
    fn intersect(self, _rhs: RangeFull) -> Self::Intersection {
        self
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeInclusive<T>> for RangeFrom<T>
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = RangeInclusive<T>;

    #[inline]
    fn intersect(self, rhs: RangeInclusive<T>) -> Self::Intersection {
        RangeInclusive { start: Ord::max(self.start, rhs.start), last: rhs.last }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeToInclusive<T>> for RangeFrom<T> {
    type Intersection = RangeInclusive<T>;

    #[inline]
    fn intersect(self, rhs: RangeToInclusive<T>) -> Self::Intersection {
        RangeInclusive { start: self.start, last: rhs.last }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<Range<T>> for RangeTo<T>
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = Range<T>;

    #[inline]
    fn intersect(self, rhs: Range<T>) -> Self::Intersection {
        Range { start: rhs.start, end: Ord::min(self.end, rhs.end) }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeFrom<T>> for RangeTo<T> {
    type Intersection = Range<T>;

    #[inline]
    fn intersect(self, rhs: RangeFrom<T>) -> Self::Intersection {
        Range { start: rhs.start, end: self.end }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect for RangeTo<T>
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = RangeTo<T>;

    #[inline]
    fn intersect(self, rhs: Self) -> Self::Intersection {
        RangeTo { end: Ord::min(self.end, rhs.end) }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeFull> for RangeTo<T> {
    type Intersection = RangeTo<T>;

    #[inline]
    fn intersect(self, _rhs: RangeFull) -> Self::Intersection {
        self
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<Range<T>> for RangeFull {
    type Intersection = Range<T>;

    #[inline]
    fn intersect(self, rhs: Range<T>) -> Self::Intersection {
        rhs
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeFrom<T>> for RangeFull {
    type Intersection = RangeFrom<T>;

    #[inline]
    fn intersect(self, rhs: RangeFrom<T>) -> Self::Intersection {
        rhs
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeTo<T>> for RangeFull {
    type Intersection = RangeTo<T>;

    #[inline]
    fn intersect(self, rhs: RangeTo<T>) -> Self::Intersection {
        rhs
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl RangeIntersect for RangeFull {
    type Intersection = RangeFull;

    #[inline]
    fn intersect(self, _rhs: RangeFull) -> Self::Intersection {
        RangeFull
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeInclusive<T>> for RangeFull {
    type Intersection = RangeInclusive<T>;

    #[inline]
    fn intersect(self, rhs: RangeInclusive<T>) -> Self::Intersection {
        rhs
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeToInclusive<T>> for RangeFull {
    type Intersection = RangeToInclusive<T>;

    #[inline]
    fn intersect(self, rhs: RangeToInclusive<T>) -> Self::Intersection {
        rhs
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeFrom<T>> for RangeInclusive<T>
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = RangeInclusive<T>;

    #[inline]
    fn intersect(self, rhs: RangeFrom<T>) -> Self::Intersection {
        RangeInclusive { start: Ord::max(self.start, rhs.start), last: self.last }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeFull> for RangeInclusive<T> {
    type Intersection = RangeInclusive<T>;

    #[inline]
    fn intersect(self, _rhs: RangeFull) -> Self::Intersection {
        self
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect for RangeInclusive<T>
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = RangeInclusive<T>;

    #[inline]
    fn intersect(self, rhs: Self) -> Self::Intersection {
        RangeInclusive {
            start: Ord::max(self.start, rhs.start),
            last: Ord::min(self.last, rhs.last),
        }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeToInclusive<T>> for RangeInclusive<T>
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = RangeInclusive<T>;

    #[inline]
    fn intersect(self, rhs: RangeToInclusive<T>) -> Self::Intersection {
        RangeInclusive { start: self.start, last: Ord::min(self.last, rhs.last) }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeFrom<T>> for RangeToInclusive<T> {
    type Intersection = RangeInclusive<T>;

    #[inline]
    fn intersect(self, rhs: RangeFrom<T>) -> Self::Intersection {
        RangeInclusive { start: rhs.start, last: self.last }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeFull> for RangeToInclusive<T> {
    type Intersection = RangeToInclusive<T>;

    #[inline]
    fn intersect(self, _rhs: RangeFull) -> Self::Intersection {
        self
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect<RangeInclusive<T>> for RangeToInclusive<T>
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = RangeInclusive<T>;

    #[inline]
    fn intersect(self, rhs: RangeInclusive<T>) -> Self::Intersection {
        RangeInclusive { start: rhs.start, last: Ord::min(self.last, rhs.last) }
    }
}

#[unstable(feature = "range_intersect", issue = "165428")]
#[rustc_const_unstable(feature = "const_range", issue = "none")]
const impl<T> RangeIntersect for RangeToInclusive<T>
where
    T: [const] Ord + [const] Destruct,
{
    type Intersection = RangeToInclusive<T>;

    #[inline]
    fn intersect(self, rhs: Self) -> Self::Intersection {
        RangeToInclusive { last: Ord::min(self.last, rhs.last) }
    }
}
