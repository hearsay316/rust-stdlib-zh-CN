//! 切片的管理和操作。
//!
//! 更多细节请参阅 [`std::slice`]。
//!
//! [`std::slice`]: ../../std/slice/index.html

#![stable(feature = "rust1", since = "1.0.0")]

use crate::clone::TrivialClone;
use crate::cmp::Ordering::{self, Equal, Greater, Less};
use crate::intrinsics::{exact_div, unchecked_sub};
use crate::marker::Destruct;
use crate::mem::{self, MaybeUninit, SizedTypeProperties};
use crate::num::NonZero;
use crate::ops::{OneSidedRange, OneSidedRangeBound, Range, RangeBounds, RangeInclusive};
use crate::panic::const_panic;
use crate::simd::{self, Simd};
use crate::ub_checks::assert_unsafe_precondition;
use crate::{fmt, hint, ptr, range, slice};

#[unstable(
    feature = "slice_internals",
    issue = "none",
    reason = "exposed from core to be reused in std; use the memchr crate"
)]
#[doc(hidden)]
/// 纯 Rust 的 memchr 实现，取自 rust-memchr
pub mod memchr;

#[unstable(
    feature = "slice_internals",
    issue = "none",
    reason = "exposed from core to be reused in std;"
)]
#[doc(hidden)]
pub mod sort;

mod ascii;
mod cmp;
pub(crate) mod index;
mod iter;
mod raw;
mod rotate;
mod specialize;

#[stable(feature = "inherent_ascii_escape", since = "1.60.0")]
pub use ascii::EscapeAscii;
#[unstable(feature = "u8_split_ascii_whitespace", issue = "147878")]
pub use ascii::SplitAsciiWhitespace;
#[unstable(feature = "str_internals", issue = "none")]
#[doc(hidden)]
pub use ascii::is_ascii_simple;
#[stable(feature = "slice_get_slice", since = "1.28.0")]
pub use index::SliceIndex;
#[unstable(feature = "slice_range", issue = "76393")]
pub use index::{range, try_range};
#[stable(feature = "array_windows", since = "1.94.0")]
pub use iter::ArrayWindows;
#[stable(feature = "slice_group_by", since = "1.77.0")]
pub use iter::{ChunkBy, ChunkByMut};
#[stable(feature = "rust1", since = "1.0.0")]
pub use iter::{Chunks, ChunksMut, Windows};
#[stable(feature = "chunks_exact", since = "1.31.0")]
pub use iter::{ChunksExact, ChunksExactMut};
#[stable(feature = "rust1", since = "1.0.0")]
pub use iter::{Iter, IterMut};
#[stable(feature = "rchunks", since = "1.31.0")]
pub use iter::{RChunks, RChunksExact, RChunksExactMut, RChunksMut};
#[stable(feature = "slice_rsplit", since = "1.27.0")]
pub use iter::{RSplit, RSplitMut};
#[stable(feature = "rust1", since = "1.0.0")]
pub use iter::{RSplitN, RSplitNMut, Split, SplitMut, SplitN, SplitNMut};
#[stable(feature = "split_inclusive", since = "1.51.0")]
pub use iter::{SplitInclusive, SplitInclusiveMut};
#[stable(feature = "from_ref", since = "1.28.0")]
pub use raw::{from_mut, from_ref};
#[unstable(feature = "slice_from_ptr_range", issue = "89792")]
pub use raw::{from_mut_ptr_range, from_ptr_range};
#[stable(feature = "rust1", since = "1.0.0")]
pub use raw::{from_raw_parts, from_raw_parts_mut};

/// 计算一个单侧范围的方向和切分点。
///
/// 这是 `split_off` 和 `split_off_mut` 的一个辅助函数，它返回
/// 切分的方向（前或后）以及切分的
/// 下标。如果切分下标会溢出，就返回 `None`。
#[inline]
fn split_point_of(range: impl OneSidedRange<usize>) -> Option<(Direction, usize)> {
    use OneSidedRangeBound::{End, EndInclusive, StartInclusive};

    Some(match range.bound() {
        (StartInclusive, i) => (Direction::Back, i),
        (End, i) => (Direction::Front, i),
        (EndInclusive, i) => (Direction::Front, i.checked_add(1)?),
    })
}

enum Direction {
    Front,
    Back,
}

impl<T> [T] {
    /// 返回切片中的元素数量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3];
    /// assert_eq!(a.len(), 3);
    /// ```
    #[lang = "slice_len_fn"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_slice_len", since = "1.39.0")]
    #[lint::no_implicit_autorefs]
    #[inline]
    #[must_use]
    pub const fn len(&self) -> usize {
        ptr::metadata(self)
    }

    /// 如果切片的长度为 0，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3];
    /// assert!(!a.is_empty());
    ///
    /// let b: &[i32] = &[];
    /// assert!(b.is_empty());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_slice_is_empty", since = "1.39.0")]
    #[lint::no_implicit_autorefs]
    #[inline]
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 返回切片的第一个元素，如果切片是空的，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = [10, 40, 30];
    /// assert_eq!(Some(&10), v.first());
    ///
    /// let w: &[i32] = &[];
    /// assert_eq!(None, w.first());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_slice_first_last_not_mut", since = "1.56.0")]
    #[inline]
    #[must_use]
    pub const fn first(&self) -> Option<&T> {
        if let [first, ..] = self { Some(first) } else { None }
    }

    /// 返回一个指向切片第一个元素的可变引用，如果切片是空的，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &mut [0, 1, 2];
    ///
    /// if let Some(first) = x.first_mut() {
    ///     *first = 5;
    /// }
    /// assert_eq!(x, &[5, 1, 2]);
    ///
    /// let y: &mut [i32] = &mut [];
    /// assert_eq!(None, y.first_mut());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_slice_first_last", since = "1.83.0")]
    #[inline]
    #[must_use]
    pub const fn first_mut(&mut self) -> Option<&mut T> {
        if let [first, ..] = self { Some(first) } else { None }
    }

    /// 返回切片的第一个元素和其余所有元素，如果切片是空的，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let many = &[0, 1, 2];
    /// assert_eq!(many.split_first(), Some((&0, &[1, 2][..])));
    ///
    /// let one = &[42];
    /// assert_eq!(one.split_first(), Some((&42, &[][..])));
    ///
    /// let none: &[i32] = &[];
    /// assert_eq!(none.split_first(), None);
    /// ```
    #[stable(feature = "slice_splits", since = "1.5.0")]
    #[rustc_const_stable(feature = "const_slice_first_last_not_mut", since = "1.56.0")]
    #[inline]
    #[must_use]
    pub const fn split_first(&self) -> Option<(&T, &[T])> {
        if let [first, tail @ ..] = self { Some((first, tail)) } else { None }
    }

    /// 返回切片的第一个元素和其余所有元素，如果切片是空的，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let many = &mut [0, 1, 2];
    ///
    /// if let Some((first, rest)) = many.split_first_mut() {
    ///     *first = 3;
    ///     rest[0] = 4;
    ///     rest[1] = 5;
    /// }
    /// assert_eq!(many, &[3, 4, 5]);
    ///
    /// let mut one = [42];
    /// let (first, rest) = one.split_first_mut().unwrap();
    /// assert_eq!(*first, 42);
    /// assert!(rest.is_empty());
    ///
    /// let none: &mut [i32] = &mut [];
    /// assert!(none.split_first_mut().is_none());
    /// ```
    #[stable(feature = "slice_splits", since = "1.5.0")]
    #[rustc_const_stable(feature = "const_slice_first_last", since = "1.83.0")]
    #[inline]
    #[must_use]
    pub const fn split_first_mut(&mut self) -> Option<(&mut T, &mut [T])> {
        if let [first, tail @ ..] = self { Some((first, tail)) } else { None }
    }

    /// 返回切片的最后一个元素和其余所有元素，如果切片是空的，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let many = &[0, 1, 2];
    /// assert_eq!(many.split_last(), Some((&2, &[0, 1][..])));
    ///
    /// let one = &[42];
    /// assert_eq!(one.split_last(), Some((&42, &[][..])));
    ///
    /// let none: &[i32] = &[];
    /// assert_eq!(none.split_last(), None);
    /// ```
    #[stable(feature = "slice_splits", since = "1.5.0")]
    #[rustc_const_stable(feature = "const_slice_first_last_not_mut", since = "1.56.0")]
    #[inline]
    #[must_use]
    pub const fn split_last(&self) -> Option<(&T, &[T])> {
        if let [init @ .., last] = self { Some((last, init)) } else { None }
    }

    /// 返回切片的最后一个元素和其余所有元素，如果切片是空的，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let many = &mut [0, 1, 2];
    ///
    /// if let Some((last, rest)) = many.split_last_mut() {
    ///     *last = 3;
    ///     rest[0] = 4;
    ///     rest[1] = 5;
    /// }
    /// assert_eq!(many, &[4, 5, 3]);
    ///
    /// let mut one = [42];
    /// let (last, rest) = one.split_last_mut().unwrap();
    /// assert_eq!(*last, 42);
    /// assert!(rest.is_empty());
    ///
    /// let none: &mut [i32] = &mut [];
    /// assert!(none.split_last_mut().is_none());
    /// ```
    #[stable(feature = "slice_splits", since = "1.5.0")]
    #[rustc_const_stable(feature = "const_slice_first_last", since = "1.83.0")]
    #[inline]
    #[must_use]
    pub const fn split_last_mut(&mut self) -> Option<(&mut T, &mut [T])> {
        if let [init @ .., last] = self { Some((last, init)) } else { None }
    }

    /// 返回切片的最后一个元素，如果切片是空的，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = [10, 40, 30];
    /// assert_eq!(Some(&30), v.last());
    ///
    /// let w: &[i32] = &[];
    /// assert_eq!(None, w.last());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_slice_first_last_not_mut", since = "1.56.0")]
    #[inline]
    #[must_use]
    pub const fn last(&self) -> Option<&T> {
        if let [.., last] = self { Some(last) } else { None }
    }

    /// 返回一个指向切片中最后一项的可变引用，如果切片是空的，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &mut [0, 1, 2];
    ///
    /// if let Some(last) = x.last_mut() {
    ///     *last = 10;
    /// }
    /// assert_eq!(x, &[0, 1, 10]);
    ///
    /// let y: &mut [i32] = &mut [];
    /// assert_eq!(None, y.last_mut());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_slice_first_last", since = "1.83.0")]
    #[inline]
    #[must_use]
    pub const fn last_mut(&mut self) -> Option<&mut T> {
        if let [.., last] = self { Some(last) } else { None }
    }

    /// 返回一个指向切片中前 `N` 项的数组引用。
    ///
    /// 如果切片的长度不到 `N`，这会返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let u = [10, 40, 30];
    /// assert_eq!(Some(&[10, 40]), u.first_chunk::<2>());
    ///
    /// let v: &[i32] = &[10];
    /// assert_eq!(None, v.first_chunk::<2>());
    ///
    /// let w: &[i32] = &[];
    /// assert_eq!(Some(&[]), w.first_chunk::<0>());
    /// ```
    #[inline]
    #[stable(feature = "slice_first_last_chunk", since = "1.77.0")]
    #[rustc_const_stable(feature = "slice_first_last_chunk", since = "1.77.0")]
    pub const fn first_chunk<const N: usize>(&self) -> Option<&[T; N]> {
        if self.len() < N {
            None
        } else {
            // SAFETY: We explicitly check for the correct number of elements,
            //   and do not let the reference outlive the slice.
            Some(unsafe { &*(self.as_ptr().cast_array()) })
        }
    }

    /// 返回一个指向切片中前 `N` 项的可变数组引用。
    ///
    /// 如果切片的长度不到 `N`，这会返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &mut [0, 1, 2];
    ///
    /// if let Some(first) = x.first_chunk_mut::<2>() {
    ///     first[0] = 5;
    ///     first[1] = 4;
    /// }
    /// assert_eq!(x, &[5, 4, 2]);
    ///
    /// assert_eq!(None, x.first_chunk_mut::<4>());
    /// ```
    #[inline]
    #[stable(feature = "slice_first_last_chunk", since = "1.77.0")]
    #[rustc_const_stable(feature = "const_slice_first_last_chunk", since = "1.83.0")]
    pub const fn first_chunk_mut<const N: usize>(&mut self) -> Option<&mut [T; N]> {
        if self.len() < N {
            None
        } else {
            // SAFETY: We explicitly check for the correct number of elements,
            //   do not let the reference outlive the slice,
            //   and require exclusive access to the entire slice to mutate the chunk.
            Some(unsafe { &mut *(self.as_mut_ptr().cast_array()) })
        }
    }

    /// 返回一个指向切片中前 `N` 项的数组引用，以及剩余的切片。
    ///
    /// 如果切片的长度不到 `N`，这会返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &[0, 1, 2];
    ///
    /// if let Some((first, elements)) = x.split_first_chunk::<2>() {
    ///     assert_eq!(first, &[0, 1]);
    ///     assert_eq!(elements, &[2]);
    /// }
    ///
    /// assert_eq!(None, x.split_first_chunk::<4>());
    /// ```
    #[inline]
    #[stable(feature = "slice_first_last_chunk", since = "1.77.0")]
    #[rustc_const_stable(feature = "slice_first_last_chunk", since = "1.77.0")]
    pub const fn split_first_chunk<const N: usize>(&self) -> Option<(&[T; N], &[T])> {
        let Some((first, tail)) = self.split_at_checked(N) else { return None };

        // SAFETY: We explicitly check for the correct number of elements,
        //   and do not let the references outlive the slice.
        Some((unsafe { &*(first.as_ptr().cast_array()) }, tail))
    }

    /// 返回一个指向切片中前 `N` 项的可变数组引用，以及剩余的
    /// 切片。
    ///
    /// 如果切片的长度不到 `N`，这会返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &mut [0, 1, 2];
    ///
    /// if let Some((first, elements)) = x.split_first_chunk_mut::<2>() {
    ///     first[0] = 3;
    ///     first[1] = 4;
    ///     elements[0] = 5;
    /// }
    /// assert_eq!(x, &[3, 4, 5]);
    ///
    /// assert_eq!(None, x.split_first_chunk_mut::<4>());
    /// ```
    #[inline]
    #[stable(feature = "slice_first_last_chunk", since = "1.77.0")]
    #[rustc_const_stable(feature = "const_slice_first_last_chunk", since = "1.83.0")]
    pub const fn split_first_chunk_mut<const N: usize>(
        &mut self,
    ) -> Option<(&mut [T; N], &mut [T])> {
        let Some((first, tail)) = self.split_at_mut_checked(N) else { return None };

        // SAFETY: We explicitly check for the correct number of elements,
        //   do not let the reference outlive the slice,
        //   and enforce exclusive mutability of the chunk by the split.
        Some((unsafe { &mut *(first.as_mut_ptr().cast_array()) }, tail))
    }

    /// 返回一个指向切片中后 `N` 项的数组引用，以及剩余的切片。
    ///
    /// 如果切片的长度不到 `N`，这会返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &[0, 1, 2];
    ///
    /// if let Some((elements, last)) = x.split_last_chunk::<2>() {
    ///     assert_eq!(elements, &[0]);
    ///     assert_eq!(last, &[1, 2]);
    /// }
    ///
    /// assert_eq!(None, x.split_last_chunk::<4>());
    /// ```
    #[inline]
    #[stable(feature = "slice_first_last_chunk", since = "1.77.0")]
    #[rustc_const_stable(feature = "slice_first_last_chunk", since = "1.77.0")]
    pub const fn split_last_chunk<const N: usize>(&self) -> Option<(&[T], &[T; N])> {
        let Some(index) = self.len().checked_sub(N) else { return None };
        let (init, last) = self.split_at(index);

        // SAFETY: We explicitly check for the correct number of elements,
        //   and do not let the references outlive the slice.
        Some((init, unsafe { &*(last.as_ptr().cast_array()) }))
    }

    /// 返回一个指向切片中后 `N` 项的可变数组引用，以及剩余的
    /// 切片。
    ///
    /// 如果切片的长度不到 `N`，这会返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &mut [0, 1, 2];
    ///
    /// if let Some((elements, last)) = x.split_last_chunk_mut::<2>() {
    ///     last[0] = 3;
    ///     last[1] = 4;
    ///     elements[0] = 5;
    /// }
    /// assert_eq!(x, &[5, 3, 4]);
    ///
    /// assert_eq!(None, x.split_last_chunk_mut::<4>());
    /// ```
    #[inline]
    #[stable(feature = "slice_first_last_chunk", since = "1.77.0")]
    #[rustc_const_stable(feature = "const_slice_first_last_chunk", since = "1.83.0")]
    pub const fn split_last_chunk_mut<const N: usize>(
        &mut self,
    ) -> Option<(&mut [T], &mut [T; N])> {
        let Some(index) = self.len().checked_sub(N) else { return None };
        let (init, last) = self.split_at_mut(index);

        // SAFETY: We explicitly check for the correct number of elements,
        //   do not let the reference outlive the slice,
        //   and enforce exclusive mutability of the chunk by the split.
        Some((init, unsafe { &mut *(last.as_mut_ptr().cast_array()) }))
    }

    /// 返回一个指向切片中后 `N` 项的数组引用。
    ///
    /// 如果切片的长度不到 `N`，这会返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let u = [10, 40, 30];
    /// assert_eq!(Some(&[40, 30]), u.last_chunk::<2>());
    ///
    /// let v: &[i32] = &[10];
    /// assert_eq!(None, v.last_chunk::<2>());
    ///
    /// let w: &[i32] = &[];
    /// assert_eq!(Some(&[]), w.last_chunk::<0>());
    /// ```
    #[inline]
    #[stable(feature = "slice_first_last_chunk", since = "1.77.0")]
    #[rustc_const_stable(feature = "const_slice_last_chunk", since = "1.80.0")]
    pub const fn last_chunk<const N: usize>(&self) -> Option<&[T; N]> {
        // FIXME(const-hack): Without const traits, we need this instead of `get`.
        let Some(index) = self.len().checked_sub(N) else { return None };
        let (_, last) = self.split_at(index);

        // SAFETY: We explicitly check for the correct number of elements,
        //   and do not let the references outlive the slice.
        Some(unsafe { &*(last.as_ptr().cast_array()) })
    }

    /// 返回一个指向切片中后 `N` 项的可变数组引用。
    ///
    /// 如果切片的长度不到 `N`，这会返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &mut [0, 1, 2];
    ///
    /// if let Some(last) = x.last_chunk_mut::<2>() {
    ///     last[0] = 10;
    ///     last[1] = 20;
    /// }
    /// assert_eq!(x, &[0, 10, 20]);
    ///
    /// assert_eq!(None, x.last_chunk_mut::<4>());
    /// ```
    #[inline]
    #[stable(feature = "slice_first_last_chunk", since = "1.77.0")]
    #[rustc_const_stable(feature = "const_slice_first_last_chunk", since = "1.83.0")]
    pub const fn last_chunk_mut<const N: usize>(&mut self) -> Option<&mut [T; N]> {
        // FIXME(const-hack): Without const traits, we need this instead of `get`.
        let Some(index) = self.len().checked_sub(N) else { return None };
        let (_, last) = self.split_at_mut(index);

        // SAFETY: We explicitly check for the correct number of elements,
        //   do not let the reference outlive the slice,
        //   and require exclusive access to the entire slice to mutate the chunk.
        Some(unsafe { &mut *(last.as_mut_ptr().cast_array()) })
    }

    /// 根据下标的类型，返回一个指向某个元素或子切片的
    /// 引用。
    ///
    /// - 如果给定的是一个位置，就返回一个指向那个
    ///   位置的元素的引用，如果越界就返回 `None`。
    /// - 如果给定的是一个范围，就返回和那个范围对应的子切片，
    ///   如果越界就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = [10, 40, 30];
    /// assert_eq!(Some(&40), v.get(1));
    /// assert_eq!(Some(&[10, 40][..]), v.get(0..2));
    /// assert_eq!(None, v.get(3));
    /// assert_eq!(None, v.get(0..4));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::no_implicit_autorefs]
    #[inline]
    #[must_use]
    #[rustc_const_unstable(feature = "const_index", issue = "143775")]
    pub const fn get<I>(&self, index: I) -> Option<&I::Output>
    where
        I: [const] SliceIndex<Self>,
    {
        index.get(self)
    }

    /// 根据下标的类型，返回一个指向某个元素或子切片的
    /// 可变引用（见 [`get`]），如果下标越界就返回 `None`。
    ///
    /// [`get`]: slice::get
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &mut [0, 1, 2];
    ///
    /// if let Some(elem) = x.get_mut(1) {
    ///     *elem = 42;
    /// }
    /// assert_eq!(x, &[0, 42, 2]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::no_implicit_autorefs]
    #[inline]
    #[must_use]
    #[rustc_const_unstable(feature = "const_index", issue = "143775")]
    #[rustc_no_writable]
    pub const fn get_mut<I>(&mut self, index: I) -> Option<&mut I::Output>
    where
        I: [const] SliceIndex<Self>,
    {
        index.get_mut(self)
    }

    /// 返回一个指向某个元素或子切片的引用，不做边界
    /// 检查。
    ///
    /// 安全的替代方案请参阅 [`get`]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 用一个越界的下标调用这个方法是*[未定义行为][undefined behavior]*，
    /// 即使得到的引用没有被使用。
    ///
    /// 你可以把它想成 `.get(index).unwrap_unchecked()`。调用
    /// `.get_unchecked(len)` 是 UB，即使你立即把它转换成
    /// 指针。调用 `.get_unchecked(..len + 1)`、
    /// `.get_unchecked(..=len)` 或类似的也是 UB。
    ///
    /// [`get`]: slice::get
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &[1, 2, 4];
    ///
    /// unsafe {
    ///     assert_eq!(x.get_unchecked(1), &2);
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::no_implicit_autorefs]
    #[inline]
    #[must_use]
    #[track_caller]
    #[rustc_const_unstable(feature = "const_index", issue = "143775")]
    pub const unsafe fn get_unchecked<I>(&self, index: I) -> &I::Output
    where
        I: [const] SliceIndex<Self>,
    {
        // SAFETY: the caller must uphold most of the safety requirements for `get_unchecked`;
        // the slice is dereferenceable because `self` is a safe reference.
        // The returned pointer is safe because impls of `SliceIndex` have to guarantee that it is.
        unsafe { &*index.get_unchecked(self) }
    }

    /// 返回一个指向某个元素或子切片的可变引用，不做
    /// 边界检查。
    ///
    /// 安全的替代方案请参阅 [`get_mut`]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 用一个越界的下标调用这个方法是*[未定义行为][undefined behavior]*，
    /// 即使得到的引用没有被使用。
    ///
    /// 你可以把它想成 `.get_mut(index).unwrap_unchecked()`。调用
    /// `.get_unchecked_mut(len)` 是 UB，即使你立即把它转换成
    /// 指针。调用 `.get_unchecked_mut(..len + 1)`、
    /// `.get_unchecked_mut(..=len)` 或类似的也是 UB。
    ///
    /// [`get_mut`]: slice::get_mut
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &mut [1, 2, 4];
    ///
    /// unsafe {
    ///     let elem = x.get_unchecked_mut(1);
    ///     *elem = 13;
    /// }
    /// assert_eq!(x, &[1, 13, 4]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::no_implicit_autorefs]
    #[inline]
    #[must_use]
    #[track_caller]
    #[rustc_const_unstable(feature = "const_index", issue = "143775")]
    #[rustc_no_writable]
    pub const unsafe fn get_unchecked_mut<I>(&mut self, index: I) -> &mut I::Output
    where
        I: [const] SliceIndex<Self>,
    {
        // SAFETY: the caller must uphold the safety requirements for `get_unchecked_mut`;
        // the slice is dereferenceable because `self` is a safe reference.
        // The returned pointer is safe because impls of `SliceIndex` have to guarantee that it is.
        unsafe { &mut *index.get_unchecked_mut(self) }
    }

    /// 返回一个指向这个切片的缓冲区的裸指针。
    ///
    /// 调用者必须确保这个切片比这个函数返回的
    /// 指针活得更久，否则这个指针最终会悬空。
    ///
    /// 调用者还必须确保：使用这个指针或从它派生出的任何指针，
    /// 指针（非间接地）指向的内存永远不会被写入（除了在一个 `UnsafeCell` 里面）。
    /// 如果你需要修改切片的内容，请使用 [`as_mut_ptr`]。
    ///
    /// 修改这个切片所引用的容器可能导致它的缓冲区
    /// 被重新分配，这也会让所有指向它的指针失效。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &[1, 2, 4];
    /// let x_ptr = x.as_ptr();
    ///
    /// unsafe {
    ///     for i in 0..x.len() {
    ///         assert_eq!(x.get_unchecked(i), &*x_ptr.add(i));
    ///     }
    /// }
    /// ```
    ///
    /// [`as_mut_ptr`]: slice::as_mut_ptr
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_slice_as_ptr", since = "1.32.0")]
    #[inline(always)]
    #[must_use]
    #[lint::as_ptr]
    #[lint::never_returns_null_ptr]
    pub const fn as_ptr(&self) -> *const T {
        self as *const [T] as *const T
    }

    /// 返回一个指向这个切片的缓冲区的不安全可变指针。
    ///
    /// 调用者必须确保这个切片比这个函数返回的
    /// 指针活得更久，否则这个指针最终会悬空。
    ///
    /// 修改这个切片所引用的容器可能导致它的缓冲区
    /// 被重新分配，这也会让所有指向它的指针失效。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &mut [1, 2, 4];
    /// let x_ptr = x.as_mut_ptr();
    ///
    /// unsafe {
    ///     for i in 0..x.len() {
    ///         *x_ptr.add(i) += 2;
    ///     }
    /// }
    /// assert_eq!(x, &[3, 4, 6]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_ptr_offset", since = "1.61.0")]
    #[lint::as_ptr]
    #[lint::never_returns_null_ptr]
    #[inline(always)]
    #[must_use]
    #[rustc_no_writable]
    pub const fn as_mut_ptr(&mut self) -> *mut T {
        self as *mut [T] as *mut T
    }

    /// 返回横跨这个切片的两个裸指针。
    ///
    /// 返回的范围是半开的，也就是说，结束指针
    /// 指向切片最后一个元素的*后面一个位置*。这样，一个空
    /// 切片用两个相等的指针表示，这两个指针之间的
    /// 差值就代表切片的大小。
    ///
    /// 关于使用这些指针的警告，请参阅 [`as_ptr`]。结束指针
    /// 需要格外小心，因为它并不指向切片中的某个有效
    /// 元素。
    ///
    /// 这个函数对于和外部接口打交道很有用，那些接口
    /// 用两个指针来表示内存中的一个元素范围，
    /// 这在 C++ 中很常见。
    ///
    /// 它也可以用来检查一个指向某个元素的指针是否引用的是
    /// 这个切片中的某个元素：
    ///
    /// ```
    /// let a = [1, 2, 3];
    /// let x = &a[1] as *const _;
    /// let y = &5 as *const _;
    ///
    /// assert!(a.as_ptr_range().contains(&x));
    /// assert!(!a.as_ptr_range().contains(&y));
    /// ```
    ///
    /// [`as_ptr`]: slice::as_ptr
    #[stable(feature = "slice_ptr_range", since = "1.48.0")]
    #[rustc_const_stable(feature = "const_ptr_offset", since = "1.61.0")]
    #[inline]
    #[must_use]
    pub const fn as_ptr_range(&self) -> Range<*const T> {
        let start = self.as_ptr();
        // SAFETY: The `add` here is safe, because:
        //
        //   - Both pointers are part of the same object, as pointing directly
        //     past the object also counts.
        //
        //   - The size of the slice is never larger than `isize::MAX` bytes, as
        //     noted here:
        //       - https://github.com/rust-lang/unsafe-code-guidelines/issues/102#issuecomment-473340447
        //       - https://doc.rust-lang.org/reference/behavior-considered-undefined.html
        //       - https://doc.rust-lang.org/core/slice/fn.from_raw_parts.html#safety
        //     (This doesn't seem normative yet, but the very same assumption is
        //     made in many places, including the Index implementation of slices.)
        //
        //   - There is no wrapping around involved, as slices do not wrap past
        //     the end of the address space.
        //
        // See the documentation of [`pointer::add`].
        let end = unsafe { start.add(self.len()) };
        start..end
    }

    /// 返回横跨这个切片的两个不安全可变指针。
    ///
    /// 返回的范围是半开的，也就是说，结束指针
    /// 指向切片最后一个元素的*后面一个位置*。这样，一个空
    /// 切片用两个相等的指针表示，这两个指针之间的
    /// 差值就代表切片的大小。
    ///
    /// 关于使用这些指针的警告，请参阅 [`as_mut_ptr`]。结束
    /// 指针需要格外小心，因为它并不指向切片中的某个有效
    /// 元素。
    ///
    /// 这个函数对于和外部接口打交道很有用，那些接口
    /// 用两个指针来表示内存中的一个元素范围，
    /// 这在 C++ 中很常见。
    ///
    /// [`as_mut_ptr`]: slice::as_mut_ptr
    #[stable(feature = "slice_ptr_range", since = "1.48.0")]
    #[rustc_const_stable(feature = "const_ptr_offset", since = "1.61.0")]
    #[inline]
    #[must_use]
    pub const fn as_mut_ptr_range(&mut self) -> Range<*mut T> {
        let start = self.as_mut_ptr();
        // SAFETY: See as_ptr_range() above for why `add` here is safe.
        let end = unsafe { start.add(self.len()) };
        start..end
    }

    /// 得到一个指向底层数组的引用。
    ///
    /// 如果 `N` 不正好等于 `self` 的长度，这个方法就返回 `None`。
    #[stable(feature = "core_slice_as_array", since = "1.93.0")]
    #[rustc_const_stable(feature = "core_slice_as_array", since = "1.93.0")]
    #[inline]
    #[must_use]
    pub const fn as_array<const N: usize>(&self) -> Option<&[T; N]> {
        if self.len() == N {
            let ptr = self.as_ptr().cast_array();

            // SAFETY: The underlying array of a slice can be reinterpreted as an actual array `[T; N]` if `N` is not greater than the slice's length.
            let me = unsafe { &*ptr };
            Some(me)
        } else {
            None
        }
    }

    /// 得到一个指向这个切片的底层数组的可变引用。
    ///
    /// 如果 `N` 不正好等于 `self` 的长度，这个方法就返回 `None`。
    #[stable(feature = "core_slice_as_array", since = "1.93.0")]
    #[rustc_const_stable(feature = "core_slice_as_array", since = "1.93.0")]
    #[inline]
    #[must_use]
    pub const fn as_mut_array<const N: usize>(&mut self) -> Option<&mut [T; N]> {
        if self.len() == N {
            let ptr = self.as_mut_ptr().cast_array();

            // SAFETY: The underlying array of a slice can be reinterpreted as an actual array `[T; N]` if `N` is not greater than the slice's length.
            let me = unsafe { &mut *ptr };
            Some(me)
        } else {
            None
        }
    }

    /// 交换切片中的两个元素。
    ///
    /// 如果 `a` 等于 `b`，保证元素的值不会改变。
    ///
    /// # <a id="arguments"></a>参数
    ///
    /// * a - 第一个元素的下标
    /// * b - 第二个元素的下标
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `a` 或 `b` 越界，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = ["a", "b", "c", "d", "e"];
    /// v.swap(2, 4);
    /// assert!(v == ["a", "b", "e", "d", "c"]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_swap", since = "1.85.0")]
    #[inline]
    #[track_caller]
    pub const fn swap(&mut self, a: usize, b: usize) {
        // Bounds checks that panic exactly like indexing would.
        let _ = &self[a];
        let _ = &self[b];
        // SAFETY: `a` and `b` were checked to be in bounds above.
        unsafe {
            self.swap_unchecked(a, b);
        }
    }

    /// 交换切片中的两个元素，不做边界检查。
    ///
    /// 安全的替代方案请参阅 [`swap`]。
    ///
    /// # <a id="arguments"></a>参数
    ///
    /// * a - 第一个元素的下标
    /// * b - 第二个元素的下标
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 用一个越界的下标调用这个方法是*[未定义行为][undefined behavior]*。
    /// 调用者必须确保 `a < self.len()` 并且 `b < self.len()`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(slice_swap_unchecked)]
    ///
    /// let mut v = ["a", "b", "c", "d"];
    /// // SAFETY: we know that 1 and 3 are both indices of the slice
    /// unsafe { v.swap_unchecked(1, 3) };
    /// assert!(v == ["a", "d", "c", "b"]);
    /// ```
    ///
    /// [`swap`]: slice::swap
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    #[unstable(feature = "slice_swap_unchecked", issue = "88539")]
    #[track_caller]
    pub const unsafe fn swap_unchecked(&mut self, a: usize, b: usize) {
        assert_unsafe_precondition!(
            check_library_ub,
            "slice::swap_unchecked requires that the indices are within the slice",
            (
                len: usize = self.len(),
                a: usize = a,
                b: usize = b,
            ) => a < len && b < len,
        );

        let ptr = self.as_mut_ptr();

        // `ptr::swap` stores a `MaybeUninit<T>` on the stack, so avoid it if `T` is large to avoid
        // stack overflow (at the cost of a branch).
        if const { size_of::<T>() > 256 } {
            if a != b {
                // SAFETY:
                // * The caller has to guarantee that `a` and `b` are less than `self.len()`, so
                //   both `pointer::add` operations return pointers that are in-bounds of the
                //   slice. Since we have a reference to the slice, the resulting pointers are
                //   therefore valid for reading/writing of at least one `T` (and hence for `1 *
                //   size_of::<T>()` bytes).
                // * We have a reference to the slice, so pointers to its elements are properly aligned.
                // * We checked that `a` and `b` are different, so they differ by at least 1.
                //   Therefore, `ptr.add(a)` and `ptr.add(b)` differ by at least `size_of::<T>()`
                //   bytes, so the memory regions do not overlap.
                unsafe { ptr::swap_nonoverlapping(ptr.add(a), ptr.add(b), 1) };
            }
        } else {
            // SAFETY:
            // * The caller has to guarantee that `a` and `b` are less than `self.len()`, so both
            //   `pointer::add` operations return pointers that are in-bounds of the slice. Since
            //   we have a reference to the slice, the resulting pointers are therefore valid for
            //   reading/writing.
            // * Both pointers are derived from the same raw pointer, so they share the same
            //   provenance. Hence, reading or writing to one does not invalidate the other
            //   pointer, even if the pointers are equal.
            // * We have a reference to the slice, so pointers to its elements are properly aligned.
            unsafe { ptr::swap(ptr.add(a), ptr.add(b)) };
        }
    }

    /// 原地反转切片中元素的顺序。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [1, 2, 3];
    /// v.reverse();
    /// assert!(v == [3, 2, 1]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_slice_reverse", since = "1.90.0")]
    #[inline]
    pub const fn reverse(&mut self) {
        let half_len = self.len() / 2;
        let Range { start, end } = self.as_mut_ptr_range();

        // These slices will skip the middle item for an odd length,
        // since that one doesn't need to move.
        let (front_half, back_half) =
            // SAFETY: Both are subparts of the original slice, so the memory
            // range is valid, and they don't overlap because they're each only
            // half (or less) of the original slice.
            unsafe {
                (
                    slice::from_raw_parts_mut(start, half_len),
                    slice::from_raw_parts_mut(end.sub(half_len), half_len),
                )
            };

        // Introducing a function boundary here means that the two halves
        // get `noalias` markers, allowing better optimization as LLVM
        // knows that they're disjoint, unlike in the original slice.
        revswap(front_half, back_half, half_len);

        #[inline]
        const fn revswap<T>(a: &mut [T], b: &mut [T], n: usize) {
            debug_assert!(a.len() == n);
            debug_assert!(b.len() == n);

            // Because this function is first compiled in isolation,
            // this check tells LLVM that the indexing below is
            // in-bounds. Then after inlining -- once the actual
            // lengths of the slices are known -- it's removed.
            // FIXME(const_trait_impl) replace with let (a, b) = (&mut a[..n], &mut b[..n]);
            let (a, _) = a.split_at_mut(n);
            let (b, _) = b.split_at_mut(n);

            let mut i = 0;
            while i < n {
                mem::swap(&mut a[i], &mut b[n - 1 - i]);
                i += 1;
            }
        }
    }

    /// 返回一个遍历这个切片的迭代器。
    ///
    /// 这个迭代器从头到尾产出所有的项。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &[1, 2, 4];
    /// let mut iterator = x.iter();
    ///
    /// assert_eq!(iterator.next(), Some(&1));
    /// assert_eq!(iterator.next(), Some(&2));
    /// assert_eq!(iterator.next(), Some(&4));
    /// assert_eq!(iterator.next(), None);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[inline]
    #[rustc_diagnostic_item = "slice_iter"]
    pub const fn iter(&self) -> Iter<'_, T> {
        Iter::new(self)
    }

    /// 返回一个允许修改每个值的迭代器。
    ///
    /// 这个迭代器从头到尾产出所有的项。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &mut [1, 2, 4];
    /// for elem in x.iter_mut() {
    ///     *elem += 2;
    /// }
    /// assert_eq!(x, &[3, 4, 6]);
    /// ```
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub const fn iter_mut(&mut self) -> IterMut<'_, T> {
        IterMut::new(self)
    }

    /// 返回一个遍历所有长度为
    /// `size` 的连续窗口的迭代器。这些窗口相互重叠。如果切片比
    /// `size` 短，这个迭代器不返回任何值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `size` 是零，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice = ['l', 'o', 'r', 'e', 'm'];
    /// let mut iter = slice.windows(3);
    /// assert_eq!(iter.next().unwrap(), &['l', 'o', 'r']);
    /// assert_eq!(iter.next().unwrap(), &['o', 'r', 'e']);
    /// assert_eq!(iter.next().unwrap(), &['r', 'e', 'm']);
    /// assert!(iter.next().is_none());
    /// ```
    ///
    /// 如果切片比 `size` 短：
    ///
    /// ```
    /// let slice = ['f', 'o', 'o'];
    /// let mut iter = slice.windows(4);
    /// assert!(iter.next().is_none());
    /// ```
    ///
    /// 因为 [Iterator] trait 无法表示所需的生命周期，
    /// 所以没有和 `windows` 对应的 `windows_mut`；
    /// `[0,1,2].windows_mut(2).collect()` 会违反[引用的规则][the rules of references]
    /// （不过和 [LendingIterator] 对应的版本是可能的）。你有时可以
    /// 改用 [`Cell::as_slice_of_cells`](crate::cell::Cell::as_slice_of_cells)，
    /// 配合 `windows` 一起使用：
    ///
    /// [the rules of references]: https://doc.rust-lang.org/book/ch04-02-references-and-borrowing.html#the-rules-of-references
    /// [LendingIterator]: https://blog.rust-lang.org/2022/10/28/gats-stabilization.html
    /// ```
    /// use std::cell::Cell;
    ///
    /// let mut array = ['R', 'u', 's', 't', ' ', '2', '0', '1', '5'];
    /// let slice = &mut array[..];
    /// let slice_of_cells: &[Cell<char>] = Cell::from_mut(slice).as_slice_of_cells();
    /// for w in slice_of_cells.windows(3) {
    ///     Cell::swap(&w[0], &w[2]);
    /// }
    /// assert_eq!(array, ['s', 't', ' ', '2', '0', '1', '5', 'u', 'R']);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[inline]
    #[track_caller]
    pub const fn windows(&self, size: usize) -> Windows<'_, T> {
        let size = NonZero::new(size).expect("window size must be non-zero");
        Windows::new(self, size)
    }

    /// 返回一个迭代器，它每次产出这个切片的 `chunk_size` 个元素，从切片的
    /// 开头开始。
    ///
    /// 这些块是切片，并且互不重叠。如果 `chunk_size` 不能整除切片的
    /// 长度，那么最后一块的长度不会是 `chunk_size`。
    ///
    /// [`chunks_exact`] 是这个迭代器的一个变体，它返回的块总是正好
    /// 有 `chunk_size` 个元素；[`rchunks`] 是同一个迭代器，但从切片的末尾
    /// 开始。
    ///
    /// 如果你的 `chunk_size` 是一个常量，请考虑改用 [`as_chunks`]，它会
    /// 给出对正好那么长的数组的引用，而不是切片。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `chunk_size` 是零，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice = ['l', 'o', 'r', 'e', 'm'];
    /// let mut iter = slice.chunks(2);
    /// assert_eq!(iter.next().unwrap(), &['l', 'o']);
    /// assert_eq!(iter.next().unwrap(), &['r', 'e']);
    /// assert_eq!(iter.next().unwrap(), &['m']);
    /// assert!(iter.next().is_none());
    /// ```
    ///
    /// [`chunks_exact`]: slice::chunks_exact
    /// [`rchunks`]: slice::rchunks
    /// [`as_chunks`]: slice::as_chunks
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[inline]
    #[track_caller]
    pub const fn chunks(&self, chunk_size: usize) -> Chunks<'_, T> {
        assert!(chunk_size != 0, "chunk size must be non-zero");
        Chunks::new(self, chunk_size)
    }

    /// 返回一个迭代器，它每次产出这个切片的 `chunk_size` 个元素，从切片的
    /// 开头开始。
    ///
    /// 这些块是可变切片，并且互不重叠。如果 `chunk_size` 不能整除
    /// 切片的长度，那么最后一块的长度不会是 `chunk_size`。
    ///
    /// [`chunks_exact_mut`] 是这个迭代器的一个变体，它返回的块总是正好
    /// 正好有 `chunk_size` 个元素；[`rchunks_mut`] 是同一个迭代器，但从切片的
    /// 末尾开始。
    ///
    /// 如果你的 `chunk_size` 是一个常量，请考虑改用 [`as_chunks_mut`]，它会
    /// 给出对正好那么长的数组的引用，而不是切片。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `chunk_size` 是零，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = &mut [0, 0, 0, 0, 0];
    /// let mut count = 1;
    ///
    /// for chunk in v.chunks_mut(2) {
    ///     for elem in chunk.iter_mut() {
    ///         *elem += count;
    ///     }
    ///     count += 1;
    /// }
    /// assert_eq!(v, &[1, 1, 2, 2, 3]);
    /// ```
    ///
    /// [`chunks_exact_mut`]: slice::chunks_exact_mut
    /// [`rchunks_mut`]: slice::rchunks_mut
    /// [`as_chunks_mut`]: slice::as_chunks_mut
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[inline]
    #[track_caller]
    pub const fn chunks_mut(&mut self, chunk_size: usize) -> ChunksMut<'_, T> {
        assert!(chunk_size != 0, "chunk size must be non-zero");
        ChunksMut::new(self, chunk_size)
    }

    /// 返回一个迭代器，它每次产出这个切片的 `chunk_size` 个元素，从切片的
    /// 开头开始。
    ///
    /// 这些块是切片，并且互不重叠。如果 `chunk_size` 不能整除切片的
    /// 长度，那么最后最多 `chunk_size-1` 个元素会被省略，它们可以从
    /// 迭代器的 `remainder` 函数获取。
    ///
    /// 由于每个块都正好有 `chunk_size` 个元素，编译器常常能把得到的
    /// 代码优化得比 [`chunks`] 的情况更好。
    ///
    /// [`chunks`] 是这个迭代器的一个变体，它也会把剩余部分作为一个更小的
    /// 块返回；[`rchunks_exact`] 是同一个迭代器，但从切片的末尾开始。
    ///
    /// 如果你的 `chunk_size` 是一个常量，请考虑改用 [`as_chunks`]，它会
    /// 给出对正好那么长的数组的引用，而不是切片。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `chunk_size` 是零，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice = ['l', 'o', 'r', 'e', 'm'];
    /// let mut iter = slice.chunks_exact(2);
    /// assert_eq!(iter.next().unwrap(), &['l', 'o']);
    /// assert_eq!(iter.next().unwrap(), &['r', 'e']);
    /// assert!(iter.next().is_none());
    /// assert_eq!(iter.remainder(), &['m']);
    /// ```
    ///
    /// [`chunks`]: slice::chunks
    /// [`rchunks_exact`]: slice::rchunks_exact
    /// [`as_chunks`]: slice::as_chunks
    #[stable(feature = "chunks_exact", since = "1.31.0")]
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[inline]
    #[track_caller]
    pub const fn chunks_exact(&self, chunk_size: usize) -> ChunksExact<'_, T> {
        assert!(chunk_size != 0, "chunk size must be non-zero");
        ChunksExact::new(self, chunk_size)
    }

    /// 返回一个迭代器，它每次产出这个切片的 `chunk_size` 个元素，从切片的
    /// 开头开始。
    ///
    /// 这些块是可变切片，并且互不重叠。如果 `chunk_size` 不能整除
    /// 切片的长度，那么最后最多 `chunk_size-1` 个元素会被省略，它们可以从
    /// 迭代器的 `into_remainder` 函数获取。
    ///
    /// 由于每个块都正好有 `chunk_size` 个元素，编译器常常能把得到的
    /// 代码优化得比 [`chunks_mut`] 的情况更好。
    ///
    /// [`chunks_mut`] 是这个迭代器的一个变体，它也会把剩余部分作为一个
    /// 更小的块返回；[`rchunks_exact_mut`] 是同一个迭代器，但从切片的末尾
    /// 开始。
    ///
    /// 如果你的 `chunk_size` 是一个常量，请考虑改用 [`as_chunks_mut`]，它会
    /// 给出对正好那么长的数组的引用，而不是切片。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `chunk_size` 是零，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = &mut [0, 0, 0, 0, 0];
    /// let mut count = 1;
    ///
    /// for chunk in v.chunks_exact_mut(2) {
    ///     for elem in chunk.iter_mut() {
    ///         *elem += count;
    ///     }
    ///     count += 1;
    /// }
    /// assert_eq!(v, &[1, 1, 2, 2, 0]);
    /// ```
    ///
    /// [`chunks_mut`]: slice::chunks_mut
    /// [`rchunks_exact_mut`]: slice::rchunks_exact_mut
    /// [`as_chunks_mut`]: slice::as_chunks_mut
    #[stable(feature = "chunks_exact", since = "1.31.0")]
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[inline]
    #[track_caller]
    pub const fn chunks_exact_mut(&mut self, chunk_size: usize) -> ChunksExactMut<'_, T> {
        assert!(chunk_size != 0, "chunk size must be non-zero");
        ChunksExactMut::new(self, chunk_size)
    }

    /// 把这个切片分成一个由 `N` 个元素的数组组成的切片，
    /// 假定没有剩余部分。
    ///
    /// 这是 [`as_flattened`] 的逆操作。
    ///
    /// [`as_flattened`]: slice::as_flattened
    ///
    /// 由于这是 `unsafe` 的，请考虑你是否可以改用 [`as_chunks`] 或
    /// [`as_rchunks`]，也许可以用类似下面的写法：
    /// `if let (chunks, []) = slice.as_chunks()` 或
    /// `let (chunks, []) = slice.as_chunks() else { unreachable!() };`。
    ///
    /// [`as_chunks`]: slice::as_chunks
    /// [`as_rchunks`]: slice::as_rchunks
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 只有在下面这些条件下才能调用它：
    /// - 这个切片正好能分成 `N` 个元素的块（也就是 `self.len() % N == 0`）。
    /// - `N != 0`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice: &[char] = &['l', 'o', 'r', 'e', 'm', '!'];
    /// let chunks: &[[char; 1]] =
    ///     // SAFETY: 1-element chunks never have remainder
    ///     unsafe { slice.as_chunks_unchecked() };
    /// assert_eq!(chunks, &[['l'], ['o'], ['r'], ['e'], ['m'], ['!']]);
    /// let chunks: &[[char; 3]] =
    ///     // SAFETY: The slice length (6) is a multiple of 3
    ///     unsafe { slice.as_chunks_unchecked() };
    /// assert_eq!(chunks, &[['l', 'o', 'r'], ['e', 'm', '!']]);
    ///
    /// // These would be unsound:
    /// // let chunks: &[[_; 5]] = slice.as_chunks_unchecked() // The slice length is not a multiple of 5
    /// // let chunks: &[[_; 0]] = slice.as_chunks_unchecked() // Zero-length chunks are never allowed
    /// ```
    #[stable(feature = "slice_as_chunks", since = "1.88.0")]
    #[rustc_const_stable(feature = "slice_as_chunks", since = "1.88.0")]
    #[inline]
    #[must_use]
    #[track_caller]
    pub const unsafe fn as_chunks_unchecked<#[lint::panics_when_zero] const N: usize>(
        &self,
    ) -> &[[T; N]] {
        assert_unsafe_precondition!(
            check_language_ub,
            "slice::as_chunks_unchecked requires `N != 0` and the slice to split exactly into `N`-element chunks",
            (n: usize = N, len: usize = self.len()) => n != 0 && len.is_multiple_of(n),
        );
        // SAFETY: Caller must guarantee that `N` is nonzero and exactly divides the slice length
        let new_len = unsafe { exact_div(self.len(), N) };
        // SAFETY: We cast a slice of `new_len * N` elements into
        // a slice of `new_len` many `N` elements chunks.
        unsafe { from_raw_parts(self.as_ptr().cast(), new_len) }
    }

    /// 把这个切片分成一个由 `N` 个元素的数组组成的切片，
    /// 从切片的开头开始，
    /// 以及一个长度严格小于 `N` 的剩余切片。
    ///
    /// 剩余部分在除法的意义上是有意义的。给定
    /// `let (chunks, remainder) = slice.as_chunks()`，那么：
    /// - `chunks.len()` 等于 `slice.len() / N`，
    /// - `remainder.len()` 等于 `slice.len() % N`，以及
    /// - `slice.len()` 等于 `chunks.len() * N + remainder.len()`。
    ///
    /// 你可以用 [`as_flattened`] 把这些块重新展平成一个 `T` 的切片。
    ///
    /// [`as_flattened`]: slice::as_flattened
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `N` 是零，就会触发 panic。
    ///
    /// 注意，这个检查针对的是一个 const 泛型参数，而不是运行时的
    /// 值，因此某个特定的单态化版本要么总是会 panic，
    /// 要么永远不会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice = ['l', 'o', 'r', 'e', 'm'];
    /// let (chunks, remainder) = slice.as_chunks();
    /// assert_eq!(chunks, &[['l', 'o'], ['r', 'e']]);
    /// assert_eq!(remainder, &['m']);
    /// ```
    ///
    /// 如果你期望这个切片正好是某个长度的整数倍，可以把
    /// `let`-`else` 和一个空切片模式结合起来：
    /// ```
    /// let slice = ['R', 'u', 's', 't'];
    /// let (chunks, []) = slice.as_chunks::<2>() else {
    ///     panic!("slice didn't have even length")
    /// };
    /// assert_eq!(chunks, &[['R', 'u'], ['s', 't']]);
    /// ```
    #[stable(feature = "slice_as_chunks", since = "1.88.0")]
    #[rustc_const_stable(feature = "slice_as_chunks", since = "1.88.0")]
    #[inline]
    #[track_caller]
    #[must_use]
    pub const fn as_chunks<#[lint::panics_when_zero] const N: usize>(&self) -> (&[[T; N]], &[T]) {
        assert!(N != 0, "chunk size must be non-zero");
        let len_rounded_down = self.len() / N * N;
        // SAFETY: The rounded-down value is always the same or smaller than the
        // original length, and thus must be in-bounds of the slice.
        let (multiple_of_n, remainder) = unsafe { self.split_at_unchecked(len_rounded_down) };
        // SAFETY: We already panicked for zero, and ensured by construction
        // that the length of the subslice is a multiple of N.
        let array_slice = unsafe { multiple_of_n.as_chunks_unchecked() };
        (array_slice, remainder)
    }

    /// 把这个切片分成一个由 `N` 个元素的数组组成的切片，
    /// 从切片的末尾开始，
    /// 以及一个长度严格小于 `N` 的剩余切片。
    ///
    /// 剩余部分在除法的意义上是有意义的。给定
    /// `let (remainder, chunks) = slice.as_rchunks()`，那么：
    /// - `remainder.len()` 等于 `slice.len() % N`，
    /// - `chunks.len()` 等于 `slice.len() / N`，以及
    /// - `slice.len()` 等于 `chunks.len() * N + remainder.len()`。
    ///
    /// 你可以用 [`as_flattened`] 把这些块重新展平成一个 `T` 的切片。
    ///
    /// [`as_flattened`]: slice::as_flattened
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `N` 是零，就会触发 panic。
    ///
    /// 注意，这个检查针对的是一个 const 泛型参数，而不是运行时的
    /// 值，因此某个特定的单态化版本要么总是会 panic，
    /// 要么永远不会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice = ['l', 'o', 'r', 'e', 'm'];
    /// let (remainder, chunks) = slice.as_rchunks();
    /// assert_eq!(remainder, &['l']);
    /// assert_eq!(chunks, &[['o', 'r'], ['e', 'm']]);
    /// ```
    #[stable(feature = "slice_as_chunks", since = "1.88.0")]
    #[rustc_const_stable(feature = "slice_as_chunks", since = "1.88.0")]
    #[inline]
    #[track_caller]
    #[must_use]
    pub const fn as_rchunks<#[lint::panics_when_zero] const N: usize>(&self) -> (&[T], &[[T; N]]) {
        assert!(N != 0, "chunk size must be non-zero");
        let len = self.len() / N;
        let (remainder, multiple_of_n) = self.split_at(self.len() - len * N);
        // SAFETY: We already panicked for zero, and ensured by construction
        // that the length of the subslice is a multiple of N.
        let array_slice = unsafe { multiple_of_n.as_chunks_unchecked() };
        (remainder, array_slice)
    }

    /// 把这个切片分成一个由 `N` 个元素的数组组成的切片，
    /// 假定没有剩余部分。
    ///
    /// 这是 [`as_flattened_mut`] 的逆操作。
    ///
    /// [`as_flattened_mut`]: slice::as_flattened_mut
    ///
    /// 由于这是 `unsafe` 的，请考虑你是否可以改用 [`as_chunks_mut`] 或
    /// [`as_rchunks_mut`]，也许可以用类似下面的写法：
    /// `if let (chunks, []) = slice.as_chunks_mut()` 或
    /// `let (chunks, []) = slice.as_chunks_mut() else { unreachable!() };`。
    ///
    /// [`as_chunks_mut`]: slice::as_chunks_mut
    /// [`as_rchunks_mut`]: slice::as_rchunks_mut
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 只有在下面这些条件下才能调用它：
    /// - 这个切片正好能分成 `N` 个元素的块（也就是 `self.len() % N == 0`）。
    /// - `N != 0`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice: &mut [char] = &mut ['l', 'o', 'r', 'e', 'm', '!'];
    /// let chunks: &mut [[char; 1]] =
    ///     // SAFETY: 1-element chunks never have remainder
    ///     unsafe { slice.as_chunks_unchecked_mut() };
    /// chunks[0] = ['L'];
    /// assert_eq!(chunks, &[['L'], ['o'], ['r'], ['e'], ['m'], ['!']]);
    /// let chunks: &mut [[char; 3]] =
    ///     // SAFETY: The slice length (6) is a multiple of 3
    ///     unsafe { slice.as_chunks_unchecked_mut() };
    /// chunks[1] = ['a', 'x', '?'];
    /// assert_eq!(slice, &['L', 'o', 'r', 'a', 'x', '?']);
    ///
    /// // These would be unsound:
    /// // let chunks: &[[_; 5]] = slice.as_chunks_unchecked_mut() // The slice length is not a multiple of 5
    /// // let chunks: &[[_; 0]] = slice.as_chunks_unchecked_mut() // Zero-length chunks are never allowed
    /// ```
    #[stable(feature = "slice_as_chunks", since = "1.88.0")]
    #[rustc_const_stable(feature = "slice_as_chunks", since = "1.88.0")]
    #[inline]
    #[must_use]
    #[track_caller]
    pub const unsafe fn as_chunks_unchecked_mut<#[lint::panics_when_zero] const N: usize>(
        &mut self,
    ) -> &mut [[T; N]] {
        assert_unsafe_precondition!(
            check_language_ub,
            "slice::as_chunks_unchecked requires `N != 0` and the slice to split exactly into `N`-element chunks",
            (n: usize = N, len: usize = self.len()) => n != 0 && len.is_multiple_of(n)
        );
        // SAFETY: Caller must guarantee that `N` is nonzero and exactly divides the slice length
        let new_len = unsafe { exact_div(self.len(), N) };
        // SAFETY: We cast a slice of `new_len * N` elements into
        // a slice of `new_len` many `N` elements chunks.
        unsafe { from_raw_parts_mut(self.as_mut_ptr().cast(), new_len) }
    }

    /// 把这个切片分成一个由 `N` 个元素的数组组成的切片，
    /// 从切片的开头开始，
    /// 以及一个长度严格小于 `N` 的剩余切片。
    ///
    /// 剩余部分在除法的意义上是有意义的。给定
    /// `let (chunks, remainder) = slice.as_chunks_mut()`，那么：
    /// - `chunks.len()` 等于 `slice.len() / N`，
    /// - `remainder.len()` 等于 `slice.len() % N`，以及
    /// - `slice.len()` 等于 `chunks.len() * N + remainder.len()`。
    ///
    /// 你可以用 [`as_flattened_mut`] 把这些块重新展平成一个 `T` 的切片。
    ///
    /// [`as_flattened_mut`]: slice::as_flattened_mut
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `N` 是零，就会触发 panic。
    ///
    /// 注意，这个检查针对的是一个 const 泛型参数，而不是运行时的
    /// 值，因此某个特定的单态化版本要么总是会 panic，
    /// 要么永远不会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = &mut [0, 0, 0, 0, 0];
    /// let mut count = 1;
    ///
    /// let (chunks, remainder) = v.as_chunks_mut();
    /// remainder[0] = 9;
    /// for chunk in chunks {
    ///     *chunk = [count; 2];
    ///     count += 1;
    /// }
    /// assert_eq!(v, &[1, 1, 2, 2, 9]);
    /// ```
    #[stable(feature = "slice_as_chunks", since = "1.88.0")]
    #[rustc_const_stable(feature = "slice_as_chunks", since = "1.88.0")]
    #[inline]
    #[track_caller]
    #[must_use]
    pub const fn as_chunks_mut<#[lint::panics_when_zero] const N: usize>(
        &mut self,
    ) -> (&mut [[T; N]], &mut [T]) {
        assert!(N != 0, "chunk size must be non-zero");
        let len_rounded_down = self.len() / N * N;
        // SAFETY: The rounded-down value is always the same or smaller than the
        // original length, and thus must be in-bounds of the slice.
        let (multiple_of_n, remainder) = unsafe { self.split_at_mut_unchecked(len_rounded_down) };
        // SAFETY: We already panicked for zero, and ensured by construction
        // that the length of the subslice is a multiple of N.
        let array_slice = unsafe { multiple_of_n.as_chunks_unchecked_mut() };
        (array_slice, remainder)
    }

    /// 把这个切片分成一个由 `N` 个元素的数组组成的切片，
    /// 从切片的末尾开始，
    /// 以及一个长度严格小于 `N` 的剩余切片。
    ///
    /// 剩余部分在除法的意义上是有意义的。给定
    /// `let (remainder, chunks) = slice.as_rchunks_mut()`，那么：
    /// - `remainder.len()` 等于 `slice.len() % N`，
    /// - `chunks.len()` 等于 `slice.len() / N`，以及
    /// - `slice.len()` 等于 `chunks.len() * N + remainder.len()`。
    ///
    /// 你可以用 [`as_flattened_mut`] 把这些块重新展平成一个 `T` 的切片。
    ///
    /// [`as_flattened_mut`]: slice::as_flattened_mut
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `N` 是零，就会触发 panic。
    ///
    /// 注意，这个检查针对的是一个 const 泛型参数，而不是运行时的
    /// 值，因此某个特定的单态化版本要么总是会 panic，
    /// 要么永远不会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = &mut [0, 0, 0, 0, 0];
    /// let mut count = 1;
    ///
    /// let (remainder, chunks) = v.as_rchunks_mut();
    /// remainder[0] = 9;
    /// for chunk in chunks {
    ///     *chunk = [count; 2];
    ///     count += 1;
    /// }
    /// assert_eq!(v, &[9, 1, 1, 2, 2]);
    /// ```
    #[stable(feature = "slice_as_chunks", since = "1.88.0")]
    #[rustc_const_stable(feature = "slice_as_chunks", since = "1.88.0")]
    #[inline]
    #[track_caller]
    #[must_use]
    pub const fn as_rchunks_mut<#[lint::panics_when_zero] const N: usize>(
        &mut self,
    ) -> (&mut [T], &mut [[T; N]]) {
        assert!(N != 0, "chunk size must be non-zero");
        let len = self.len() / N;
        let (remainder, multiple_of_n) = self.split_at_mut(self.len() - len * N);
        // SAFETY: We already panicked for zero, and ensured by construction
        // that the length of the subslice is a multiple of N.
        let array_slice = unsafe { multiple_of_n.as_chunks_unchecked_mut() };
        (remainder, array_slice)
    }

    /// 返回一个迭代器，它遍历一个切片中由 `N` 个元素组成的相互重叠的窗口，
    /// 从切片的开头开始。
    ///
    /// 这是 [`windows`] 的 const 泛型等价物。
    ///
    /// 如果 `N` 大于切片的大小，它不会返回任何窗口。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `N` 是零，就会触发 panic。
    ///
    /// 注意，这个检查针对的是一个 const 泛型参数，而不是运行时的
    /// 值，因此某个特定的单态化版本要么总是会 panic，
    /// 要么永远不会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice = [0, 1, 2, 3];
    /// let mut iter = slice.array_windows();
    /// assert_eq!(iter.next().unwrap(), &[0, 1]);
    /// assert_eq!(iter.next().unwrap(), &[1, 2]);
    /// assert_eq!(iter.next().unwrap(), &[2, 3]);
    /// assert!(iter.next().is_none());
    /// ```
    ///
    /// [`windows`]: slice::windows
    #[stable(feature = "array_windows", since = "1.94.0")]
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[inline]
    #[track_caller]
    pub const fn array_windows<#[lint::panics_when_zero] const N: usize>(
        &self,
    ) -> ArrayWindows<'_, T, N> {
        assert!(N != 0, "window size must be non-zero");
        ArrayWindows::new(self)
    }

    /// 返回一个迭代器，它每次产出这个切片的 `chunk_size` 个元素，从切片的末尾
    /// 开始。
    ///
    /// 这些块是切片，并且互不重叠。如果 `chunk_size` 不能整除切片的
    /// 长度，那么最后一块的长度不会是 `chunk_size`。
    ///
    /// [`rchunks_exact`] 是这个迭代器的一个变体，它返回的块总是正好
    /// 有 `chunk_size` 个元素；[`chunks`] 是同一个迭代器，但从切片的开头
    /// 开始。
    ///
    /// 如果你的 `chunk_size` 是一个常量，请考虑改用 [`as_rchunks`]，它会
    /// 给出对正好那么长的数组的引用，而不是切片。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `chunk_size` 是零，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice = ['l', 'o', 'r', 'e', 'm'];
    /// let mut iter = slice.rchunks(2);
    /// assert_eq!(iter.next().unwrap(), &['e', 'm']);
    /// assert_eq!(iter.next().unwrap(), &['o', 'r']);
    /// assert_eq!(iter.next().unwrap(), &['l']);
    /// assert!(iter.next().is_none());
    /// ```
    ///
    /// [`rchunks_exact`]: slice::rchunks_exact
    /// [`chunks`]: slice::chunks
    /// [`as_rchunks`]: slice::as_rchunks
    #[stable(feature = "rchunks", since = "1.31.0")]
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[inline]
    #[track_caller]
    pub const fn rchunks(&self, chunk_size: usize) -> RChunks<'_, T> {
        assert!(chunk_size != 0, "chunk size must be non-zero");
        RChunks::new(self, chunk_size)
    }

    /// 返回一个迭代器，它每次产出这个切片的 `chunk_size` 个元素，从切片的末尾
    /// 开始。
    ///
    /// 这些块是可变切片，并且互不重叠。如果 `chunk_size` 不能整除
    /// 切片的长度，那么最后一块的长度不会是 `chunk_size`。
    ///
    /// [`rchunks_exact_mut`] 是这个迭代器的一个变体，它返回的块总是
    /// 正好有 `chunk_size` 个元素；[`chunks_mut`] 是同一个迭代器，但从切片的开头
    /// 开始。
    ///
    /// 如果你的 `chunk_size` 是一个常量，请考虑改用 [`as_rchunks_mut`]，它会
    /// 给出对正好那么长的数组的引用，而不是切片。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `chunk_size` 是零，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = &mut [0, 0, 0, 0, 0];
    /// let mut count = 1;
    ///
    /// for chunk in v.rchunks_mut(2) {
    ///     for elem in chunk.iter_mut() {
    ///         *elem += count;
    ///     }
    ///     count += 1;
    /// }
    /// assert_eq!(v, &[3, 2, 2, 1, 1]);
    /// ```
    ///
    /// [`rchunks_exact_mut`]: slice::rchunks_exact_mut
    /// [`chunks_mut`]: slice::chunks_mut
    /// [`as_rchunks_mut`]: slice::as_rchunks_mut
    #[stable(feature = "rchunks", since = "1.31.0")]
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[inline]
    #[track_caller]
    pub const fn rchunks_mut(&mut self, chunk_size: usize) -> RChunksMut<'_, T> {
        assert!(chunk_size != 0, "chunk size must be non-zero");
        RChunksMut::new(self, chunk_size)
    }

    /// 返回一个迭代器，它每次产出这个切片的 `chunk_size` 个元素，从切片的
    /// 末尾开始。
    ///
    /// 这些块是切片，并且互不重叠。如果 `chunk_size` 不能整除切片的
    /// 长度，那么最后最多 `chunk_size-1` 个元素会被省略，它们可以从
    /// 迭代器的 `remainder` 函数获取。
    ///
    /// 由于每个块都正好有 `chunk_size` 个元素，编译器常常能把得到的
    /// 代码优化得比 [`rchunks`] 的情况更好。
    ///
    /// [`rchunks`] 是这个迭代器的一个变体，它也会把剩余部分作为一个更小的
    /// 块返回；[`chunks_exact`] 是同一个迭代器，但从切片的开头
    /// 开始。
    ///
    /// 如果你的 `chunk_size` 是一个常量，请考虑改用 [`as_rchunks`]，它会
    /// 给出对正好那么长的数组的引用，而不是切片。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `chunk_size` 是零，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice = ['l', 'o', 'r', 'e', 'm'];
    /// let mut iter = slice.rchunks_exact(2);
    /// assert_eq!(iter.next().unwrap(), &['e', 'm']);
    /// assert_eq!(iter.next().unwrap(), &['o', 'r']);
    /// assert!(iter.next().is_none());
    /// assert_eq!(iter.remainder(), &['l']);
    /// ```
    ///
    /// [`chunks`]: slice::chunks
    /// [`rchunks`]: slice::rchunks
    /// [`chunks_exact`]: slice::chunks_exact
    /// [`as_rchunks`]: slice::as_rchunks
    #[stable(feature = "rchunks", since = "1.31.0")]
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[inline]
    #[track_caller]
    pub const fn rchunks_exact(&self, chunk_size: usize) -> RChunksExact<'_, T> {
        assert!(chunk_size != 0, "chunk size must be non-zero");
        RChunksExact::new(self, chunk_size)
    }

    /// 返回一个迭代器，它每次产出这个切片的 `chunk_size` 个元素，从切片的末尾
    /// 开始。
    ///
    /// 这些块是可变切片，并且互不重叠。如果 `chunk_size` 不能整除
    /// 切片的长度，那么最后最多 `chunk_size-1` 个元素会被省略，它们可以从
    /// 迭代器的 `into_remainder` 函数获取。
    ///
    /// 由于每个块都正好有 `chunk_size` 个元素，编译器常常能把得到的
    /// 代码优化得比 [`chunks_mut`] 的情况更好。
    ///
    /// [`rchunks_mut`] 是这个迭代器的一个变体，它也会把剩余部分作为一个
    /// 更小的块返回；[`chunks_exact_mut`] 是同一个迭代器，但从切片的开头
    /// 开始。
    ///
    /// 如果你的 `chunk_size` 是一个常量，请考虑改用 [`as_rchunks_mut`]，它会
    /// 给出对正好那么长的数组的引用，而不是切片。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `chunk_size` 是零，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = &mut [0, 0, 0, 0, 0];
    /// let mut count = 1;
    ///
    /// for chunk in v.rchunks_exact_mut(2) {
    ///     for elem in chunk.iter_mut() {
    ///         *elem += count;
    ///     }
    ///     count += 1;
    /// }
    /// assert_eq!(v, &[0, 2, 2, 1, 1]);
    /// ```
    ///
    /// [`chunks_mut`]: slice::chunks_mut
    /// [`rchunks_mut`]: slice::rchunks_mut
    /// [`chunks_exact_mut`]: slice::chunks_exact_mut
    /// [`as_rchunks_mut`]: slice::as_rchunks_mut
    #[stable(feature = "rchunks", since = "1.31.0")]
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[inline]
    #[track_caller]
    pub const fn rchunks_exact_mut(&mut self, chunk_size: usize) -> RChunksExactMut<'_, T> {
        assert!(chunk_size != 0, "chunk size must be non-zero");
        RChunksExactMut::new(self, chunk_size)
    }

    /// 返回一个遍历这个切片的迭代器，它产出互不重叠的元素游程，
    /// 用谓词来分隔它们。
    ///
    /// 谓词会对每一对连续的元素被调用，
    /// 也就是说，它会在 `slice[0]` 和 `slice[1]` 上被调用，
    /// 然后在 `slice[1]` 和 `slice[2]` 上被调用，依此类推。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice = &[1, 1, 1, 3, 3, 2, 2, 2];
    ///
    /// let mut iter = slice.chunk_by(|a, b| a == b);
    ///
    /// assert_eq!(iter.next(), Some(&[1, 1, 1][..]));
    /// assert_eq!(iter.next(), Some(&[3, 3][..]));
    /// assert_eq!(iter.next(), Some(&[2, 2, 2][..]));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 这个方法可以用来提取有序的子切片：
    ///
    /// ```
    /// let slice = &[1, 1, 2, 3, 2, 3, 2, 3, 4];
    ///
    /// let mut iter = slice.chunk_by(|a, b| a <= b);
    ///
    /// assert_eq!(iter.next(), Some(&[1, 1, 2, 3][..]));
    /// assert_eq!(iter.next(), Some(&[2, 3][..]));
    /// assert_eq!(iter.next(), Some(&[2, 3, 4][..]));
    /// assert_eq!(iter.next(), None);
    /// ```
    #[stable(feature = "slice_group_by", since = "1.77.0")]
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[inline]
    pub const fn chunk_by<F>(&self, pred: F) -> ChunkBy<'_, T, F>
    where
        F: FnMut(&T, &T) -> bool,
    {
        ChunkBy::new(self, pred)
    }

    /// 返回一个遍历这个切片的迭代器，它产出互不重叠的可变
    /// 元素游程，用谓词来分隔它们。
    ///
    /// 谓词会对每一对连续的元素被调用，
    /// 也就是说，它会在 `slice[0]` 和 `slice[1]` 上被调用，
    /// 然后是 `slice[1]` 和 `slice[2]`，依此类推。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice = &mut [1, 1, 1, 3, 3, 2, 2, 2];
    ///
    /// let mut iter = slice.chunk_by_mut(|a, b| a == b);
    ///
    /// assert_eq!(iter.next(), Some(&mut [1, 1, 1][..]));
    /// assert_eq!(iter.next(), Some(&mut [3, 3][..]));
    /// assert_eq!(iter.next(), Some(&mut [2, 2, 2][..]));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 这个方法可以用来提取有序的子切片：
    ///
    /// ```
    /// let slice = &mut [1, 1, 2, 3, 2, 3, 2, 3, 4];
    ///
    /// let mut iter = slice.chunk_by_mut(|a, b| a <= b);
    ///
    /// assert_eq!(iter.next(), Some(&mut [1, 1, 2, 3][..]));
    /// assert_eq!(iter.next(), Some(&mut [2, 3][..]));
    /// assert_eq!(iter.next(), Some(&mut [2, 3, 4][..]));
    /// assert_eq!(iter.next(), None);
    /// ```
    #[stable(feature = "slice_group_by", since = "1.77.0")]
    #[rustc_const_unstable(feature = "const_slice_make_iter", issue = "137737")]
    #[inline]
    pub const fn chunk_by_mut<F>(&mut self, pred: F) -> ChunkByMut<'_, T, F>
    where
        F: FnMut(&T, &T) -> bool,
    {
        ChunkByMut::new(self, pred)
    }

    /// 在某个下标处把一个切片分成两半。
    ///
    /// 第一个将包含来自 `[0, mid)` 的所有下标（不包括
    /// 下标 `mid` 本身），第二个将包含所有
    /// 来自 `[mid, len)` 的下标（不包括下标 `len` 本身）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `mid > len`，就会触发 panic。不会 panic 的替代方案请参阅
    /// [`split_at_checked`](slice::split_at_checked)。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = ['a', 'b', 'c'];
    ///
    /// {
    ///    let (left, right) = v.split_at(0);
    ///    assert_eq!(left, []);
    ///    assert_eq!(right, ['a', 'b', 'c']);
    /// }
    ///
    /// {
    ///     let (left, right) = v.split_at(2);
    ///     assert_eq!(left, ['a', 'b']);
    ///     assert_eq!(right, ['c']);
    /// }
    ///
    /// {
    ///     let (left, right) = v.split_at(3);
    ///     assert_eq!(left, ['a', 'b', 'c']);
    ///     assert_eq!(right, []);
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_slice_split_at_not_mut", since = "1.71.0")]
    #[inline]
    #[track_caller]
    #[must_use]
    pub const fn split_at(&self, mid: usize) -> (&[T], &[T]) {
        match self.split_at_checked(mid) {
            Some(pair) => pair,
            None => panic!("mid > len"),
        }
    }

    /// 在某个下标处把一个可变切片分成两半。
    ///
    /// 第一个将包含来自 `[0, mid)` 的所有下标（不包括
    /// 下标 `mid` 本身），第二个将包含所有
    /// 来自 `[mid, len)` 的下标（不包括下标 `len` 本身）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `mid > len`，就会触发 panic。不会 panic 的替代方案请参阅
    /// [`split_at_mut_checked`](slice::split_at_mut_checked)。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [1, 0, 3, 0, 5, 6];
    /// let (left, right) = v.split_at_mut(2);
    /// assert_eq!(left, [1, 0]);
    /// assert_eq!(right, [3, 0, 5, 6]);
    /// left[1] = 2;
    /// right[1] = 4;
    /// assert_eq!(v, [1, 2, 3, 4, 5, 6]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    #[track_caller]
    #[must_use]
    #[rustc_const_stable(feature = "const_slice_split_at_mut", since = "1.83.0")]
    pub const fn split_at_mut(&mut self, mid: usize) -> (&mut [T], &mut [T]) {
        match self.split_at_mut_checked(mid) {
            Some(pair) => pair,
            None => panic!("mid > len"),
        }
    }

    /// 在某个下标处把一个切片分成两半，不做边界检查。
    ///
    /// 第一个将包含来自 `[0, mid)` 的所有下标（不包括
    /// 下标 `mid` 本身），第二个将包含所有
    /// 来自 `[mid, len)` 的下标（不包括下标 `len` 本身）。
    ///
    /// 安全的替代方案请参阅 [`split_at`]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 用一个越界的下标调用这个方法是*[未定义行为][undefined behavior]*，
    /// 即使得到的引用没有被使用。调用者必须确保
    /// `0 <= mid <= self.len()`。
    ///
    /// [`split_at`]: slice::split_at
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = ['a', 'b', 'c'];
    ///
    /// unsafe {
    ///    let (left, right) = v.split_at_unchecked(0);
    ///    assert_eq!(left, []);
    ///    assert_eq!(right, ['a', 'b', 'c']);
    /// }
    ///
    /// unsafe {
    ///     let (left, right) = v.split_at_unchecked(2);
    ///     assert_eq!(left, ['a', 'b']);
    ///     assert_eq!(right, ['c']);
    /// }
    ///
    /// unsafe {
    ///     let (left, right) = v.split_at_unchecked(3);
    ///     assert_eq!(left, ['a', 'b', 'c']);
    ///     assert_eq!(right, []);
    /// }
    /// ```
    #[stable(feature = "slice_split_at_unchecked", since = "1.79.0")]
    #[rustc_const_stable(feature = "const_slice_split_at_unchecked", since = "1.77.0")]
    #[inline]
    #[must_use]
    #[track_caller]
    pub const unsafe fn split_at_unchecked(&self, mid: usize) -> (&[T], &[T]) {
        // FIXME(const-hack): the const function `from_raw_parts` is used to make this
        // function const; previously the implementation used
        // `(self.get_unchecked(..mid), self.get_unchecked(mid..))`

        let len = self.len();
        let ptr = self.as_ptr();

        assert_unsafe_precondition!(
            check_library_ub,
            "slice::split_at_unchecked requires the index to be within the slice",
            (mid: usize = mid, len: usize = len) => mid <= len,
        );

        // SAFETY: Caller has to check that `0 <= mid <= self.len()`
        unsafe { (from_raw_parts(ptr, mid), from_raw_parts(ptr.add(mid), unchecked_sub(len, mid))) }
    }

    /// 在某个下标处把一个可变切片分成两半，不做边界检查。
    ///
    /// 第一个将包含来自 `[0, mid)` 的所有下标（不包括
    /// 下标 `mid` 本身），第二个将包含所有
    /// 下标来自 `[mid, len)`（不包括下标 `len` 本身）。
    ///
    /// 安全的替代方案请参阅 [`split_at_mut`]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 用一个越界的下标调用这个方法是*[未定义行为][undefined behavior]*，
    /// 即使得到的引用没有被使用。调用者必须确保
    /// `0 <= mid <= self.len()`。
    ///
    /// [`split_at_mut`]: slice::split_at_mut
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [1, 0, 3, 0, 5, 6];
    /// // scoped to restrict the lifetime of the borrows
    /// unsafe {
    ///     let (left, right) = v.split_at_mut_unchecked(2);
    ///     assert_eq!(left, [1, 0]);
    ///     assert_eq!(right, [3, 0, 5, 6]);
    ///     left[1] = 2;
    ///     right[1] = 4;
    /// }
    /// assert_eq!(v, [1, 2, 3, 4, 5, 6]);
    /// ```
    #[stable(feature = "slice_split_at_unchecked", since = "1.79.0")]
    #[rustc_const_stable(feature = "const_slice_split_at_mut", since = "1.83.0")]
    #[inline]
    #[must_use]
    #[track_caller]
    pub const unsafe fn split_at_mut_unchecked(&mut self, mid: usize) -> (&mut [T], &mut [T]) {
        let len = self.len();
        let ptr = self.as_mut_ptr();

        assert_unsafe_precondition!(
            check_library_ub,
            "slice::split_at_mut_unchecked requires the index to be within the slice",
            (mid: usize = mid, len: usize = len) => mid <= len,
        );

        // SAFETY: Caller has to check that `0 <= mid <= self.len()`.
        //
        // `[ptr; mid]` and `[mid; len]` are not overlapping, so returning a mutable reference
        // is fine.
        unsafe {
            (
                from_raw_parts_mut(ptr, mid),
                from_raw_parts_mut(ptr.add(mid), unchecked_sub(len, mid)),
            )
        }
    }

    /// 在某个下标处把一个切片分成两半，如果切片太短，就返回 `None`。
    /// 这里的“太短”是指下标超过了切片的长度。
    ///
    /// 如果 `mid ≤ len`，就返回一对切片，其中第一个包含所有
    /// 下标来自 `[0, mid)`（不包括下标 `mid` 本身），
    /// 第二个包含所有下标来自 `[mid, len)`（不包括下标
    /// `len` 本身）。
    ///
    /// 否则，如果 `mid > len`，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = [1, -2, 3, -4, 5, -6];
    ///
    /// {
    ///    let (left, right) = v.split_at_checked(0).unwrap();
    ///    assert_eq!(left, []);
    ///    assert_eq!(right, [1, -2, 3, -4, 5, -6]);
    /// }
    ///
    /// {
    ///     let (left, right) = v.split_at_checked(2).unwrap();
    ///     assert_eq!(left, [1, -2]);
    ///     assert_eq!(right, [3, -4, 5, -6]);
    /// }
    ///
    /// {
    ///     let (left, right) = v.split_at_checked(6).unwrap();
    ///     assert_eq!(left, [1, -2, 3, -4, 5, -6]);
    ///     assert_eq!(right, []);
    /// }
    ///
    /// assert_eq!(None, v.split_at_checked(7));
    /// ```
    #[stable(feature = "split_at_checked", since = "1.80.0")]
    #[rustc_const_stable(feature = "split_at_checked", since = "1.80.0")]
    #[inline]
    #[must_use]
    pub const fn split_at_checked(&self, mid: usize) -> Option<(&[T], &[T])> {
        if mid <= self.len() {
            // SAFETY: `[ptr; mid]` and `[mid; len]` are inside `self`, which
            // fulfills the requirements of `split_at_unchecked`.
            Some(unsafe { self.split_at_unchecked(mid) })
        } else {
            None
        }
    }

    /// 在某个下标处把一个可变切片分成两半，如果切片太短，就返回 `None`。
    /// 这里的“太短”是指下标超过了切片的长度。
    ///
    /// 如果 `mid ≤ len`，就返回一对切片，其中第一个包含所有
    /// 下标来自 `[0, mid)`（不包括下标 `mid` 本身），
    /// 第二个包含所有下标来自 `[mid, len)`（不包括下标
    /// `len` 本身）。
    ///
    /// 否则，如果 `mid > len`，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [1, 0, 3, 0, 5, 6];
    ///
    /// if let Some((left, right)) = v.split_at_mut_checked(2) {
    ///     assert_eq!(left, [1, 0]);
    ///     assert_eq!(right, [3, 0, 5, 6]);
    ///     left[1] = 2;
    ///     right[1] = 4;
    /// }
    /// assert_eq!(v, [1, 2, 3, 4, 5, 6]);
    ///
    /// assert_eq!(None, v.split_at_mut_checked(7));
    /// ```
    #[stable(feature = "split_at_checked", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_slice_split_at_mut", since = "1.83.0")]
    #[inline]
    #[must_use]
    pub const fn split_at_mut_checked(&mut self, mid: usize) -> Option<(&mut [T], &mut [T])> {
        if mid <= self.len() {
            // SAFETY: `[ptr; mid]` and `[mid; len]` are inside `self`, which
            // fulfills the requirements of `split_at_unchecked`.
            Some(unsafe { self.split_at_mut_unchecked(mid) })
        } else {
            None
        }
    }

    /// 返回一个迭代器，它遍历由某些元素分隔开的子切片，这些元素匹配
    /// `pred`。被匹配的元素不包含在子切片中。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice = [10, 40, 33, 20];
    /// let mut iter = slice.split(|num| num % 3 == 0);
    ///
    /// assert_eq!(iter.next().unwrap(), &[10, 40]);
    /// assert_eq!(iter.next().unwrap(), &[20]);
    /// assert!(iter.next().is_none());
    /// ```
    ///
    /// 如果第一个元素被匹配到了，一个空切片会是迭代器返回的
    /// 第一项。类似地，如果切片中的最后一个元素
    /// 被匹配到了，一个空切片会是迭代器返回的
    /// 最后一项：
    ///
    /// ```
    /// let slice = [10, 40, 33];
    /// let mut iter = slice.split(|num| num % 3 == 0);
    ///
    /// assert_eq!(iter.next().unwrap(), &[10, 40]);
    /// assert_eq!(iter.next().unwrap(), &[]);
    /// assert!(iter.next().is_none());
    /// ```
    ///
    /// 如果两个被匹配的元素直接相邻，一个空切片会
    /// 在它们之间：
    ///
    /// ```
    /// let slice = [10, 6, 33, 20];
    /// let mut iter = slice.split(|num| num % 3 == 0);
    ///
    /// assert_eq!(iter.next().unwrap(), &[10]);
    /// assert_eq!(iter.next().unwrap(), &[]);
    /// assert_eq!(iter.next().unwrap(), &[20]);
    /// assert!(iter.next().is_none());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn split<F>(&self, pred: F) -> Split<'_, T, F>
    where
        F: FnMut(&T) -> bool,
    {
        Split::new(self, pred)
    }

    /// 返回一个迭代器，它遍历由某些元素分隔开的可变子切片，这些元素
    /// 匹配 `pred`。被匹配的元素不包含在子切片中。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [10, 40, 30, 20, 60, 50];
    ///
    /// for group in v.split_mut(|num| *num % 3 == 0) {
    ///     group[0] = 1;
    /// }
    /// assert_eq!(v, [1, 40, 30, 1, 60, 1]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn split_mut<F>(&mut self, pred: F) -> SplitMut<'_, T, F>
    where
        F: FnMut(&T) -> bool,
    {
        SplitMut::new(self, pred)
    }

    /// 返回一个迭代器，它遍历由某些元素分隔开的子切片，这些元素匹配
    /// `pred`。被匹配的元素作为一个终止符，包含在前一个
    /// 子切片的末尾。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice = [10, 40, 33, 20];
    /// let mut iter = slice.split_inclusive(|num| num % 3 == 0);
    ///
    /// assert_eq!(iter.next().unwrap(), &[10, 40, 33]);
    /// assert_eq!(iter.next().unwrap(), &[20]);
    /// assert!(iter.next().is_none());
    /// ```
    ///
    /// 如果这个切片的最后一个元素被匹配到了，
    /// 那个元素会被视为它前面那个切片的终止符。
    /// 那个切片会是迭代器返回的最后一项。
    ///
    /// ```
    /// let slice = [3, 10, 40, 33];
    /// let mut iter = slice.split_inclusive(|num| num % 3 == 0);
    ///
    /// assert_eq!(iter.next().unwrap(), &[3]);
    /// assert_eq!(iter.next().unwrap(), &[10, 40, 33]);
    /// assert!(iter.next().is_none());
    /// ```
    #[stable(feature = "split_inclusive", since = "1.51.0")]
    #[inline]
    pub fn split_inclusive<F>(&self, pred: F) -> SplitInclusive<'_, T, F>
    where
        F: FnMut(&T) -> bool,
    {
        SplitInclusive::new(self, pred)
    }

    /// 返回一个迭代器，它遍历由某些元素分隔开的可变子切片，这些元素
    /// 匹配 `pred`。被匹配的元素作为一个终止符，
    /// 包含在前一个子切片中。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [10, 40, 30, 20, 60, 50];
    ///
    /// for group in v.split_inclusive_mut(|num| *num % 3 == 0) {
    ///     let terminator_idx = group.len()-1;
    ///     group[terminator_idx] = 1;
    /// }
    /// assert_eq!(v, [10, 40, 1, 20, 1, 1]);
    /// ```
    #[stable(feature = "split_inclusive", since = "1.51.0")]
    #[inline]
    pub fn split_inclusive_mut<F>(&mut self, pred: F) -> SplitInclusiveMut<'_, T, F>
    where
        F: FnMut(&T) -> bool,
    {
        SplitInclusiveMut::new(self, pred)
    }

    /// 返回一个迭代器，它遍历由某些元素分隔开的子切片，这些元素匹配
    /// `pred`。它从切片的末尾开始，向前工作。
    /// 被匹配的元素不包含在子切片中。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let slice = [11, 22, 33, 0, 44, 55];
    /// let mut iter = slice.rsplit(|num| *num == 0);
    ///
    /// assert_eq!(iter.next().unwrap(), &[44, 55]);
    /// assert_eq!(iter.next().unwrap(), &[11, 22, 33]);
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 和 `split()` 一样，如果第一个或最后一个元素被匹配到了，
    /// 一个空切片会是迭代器返回的第一项（或最后一项）。
    ///
    /// ```
    /// let v = &[0, 1, 1, 2, 3, 5, 8];
    /// let mut it = v.rsplit(|n| *n % 2 == 0);
    /// assert_eq!(it.next().unwrap(), &[]);
    /// assert_eq!(it.next().unwrap(), &[3, 5]);
    /// assert_eq!(it.next().unwrap(), &[1, 1]);
    /// assert_eq!(it.next().unwrap(), &[]);
    /// assert_eq!(it.next(), None);
    /// ```
    #[stable(feature = "slice_rsplit", since = "1.27.0")]
    #[inline]
    pub fn rsplit<F>(&self, pred: F) -> RSplit<'_, T, F>
    where
        F: FnMut(&T) -> bool,
    {
        RSplit::new(self, pred)
    }

    /// 返回一个迭代器，它遍历由某些元素分隔开的可变子切片，这些元素
    /// 匹配 `pred`。它从切片的末尾开始，向前
    /// 工作。被匹配的元素不包含在子切片中。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [100, 400, 300, 200, 600, 500];
    ///
    /// let mut count = 0;
    /// for group in v.rsplit_mut(|num| *num % 3 == 0) {
    ///     count += 1;
    ///     group[0] = count;
    /// }
    /// assert_eq!(v, [3, 400, 300, 2, 600, 1]);
    /// ```
    ///
    #[stable(feature = "slice_rsplit", since = "1.27.0")]
    #[inline]
    pub fn rsplit_mut<F>(&mut self, pred: F) -> RSplitMut<'_, T, F>
    where
        F: FnMut(&T) -> bool,
    {
        RSplitMut::new(self, pred)
    }

    /// 返回一个迭代器，它遍历由某些元素分隔开的子切片，这些元素匹配
    /// `pred`，最多返回 `n` 项。被匹配的元素
    /// 不包含在子切片中。
    ///
    /// 返回的最后一个元素（如果有的话）会包含这个切片的
    /// 剩余部分。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 打印按能被 3 整除的数字切分一次的切片（即 `[10, 40]`、
    /// `[20, 60, 50]`）：
    ///
    /// ```
    /// let v = [10, 40, 30, 20, 60, 50];
    ///
    /// for group in v.splitn(2, |num| *num % 3 == 0) {
    ///     println!("{group:?}");
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn splitn<F>(&self, n: usize, pred: F) -> SplitN<'_, T, F>
    where
        F: FnMut(&T) -> bool,
    {
        SplitN::new(self.split(pred), n)
    }

    /// 返回一个迭代器，它遍历由匹配
    /// `pred` 的元素分隔开的可变子切片，最多返回 `n` 项。被匹配的元素
    /// 不包含在子切片中。
    ///
    /// 返回的最后一个元素（如果有的话）会包含这个切片的
    /// 剩余部分。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [10, 40, 30, 20, 60, 50];
    ///
    /// for group in v.splitn_mut(2, |num| *num % 3 == 0) {
    ///     group[0] = 1;
    /// }
    /// assert_eq!(v, [1, 40, 30, 1, 60, 50]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn splitn_mut<F>(&mut self, n: usize, pred: F) -> SplitNMut<'_, T, F>
    where
        F: FnMut(&T) -> bool,
    {
        SplitNMut::new(self.split_mut(pred), n)
    }

    /// 返回一个迭代器，它遍历由匹配
    /// `pred` 的元素分隔开的子切片，最多返回 `n` 项。它从切片的末尾开始，
    /// 向前工作。被匹配的元素不包含在
    /// 子切片中。
    ///
    /// 返回的最后一个元素（如果有的话）会包含这个切片的
    /// 剩余部分。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 打印按能被 3 整除的数字切分一次的切片，从末尾开始
    /// （即 `[50]`、`[10, 40, 30, 20]`）：
    ///
    /// ```
    /// let v = [10, 40, 30, 20, 60, 50];
    ///
    /// for group in v.rsplitn(2, |num| *num % 3 == 0) {
    ///     println!("{group:?}");
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn rsplitn<F>(&self, n: usize, pred: F) -> RSplitN<'_, T, F>
    where
        F: FnMut(&T) -> bool,
    {
        RSplitN::new(self.rsplit(pred), n)
    }

    /// 返回一个迭代器，它遍历由匹配
    /// `pred` 的元素分隔开的子切片，最多返回 `n` 项。它从切片的末尾开始，
    /// 向前工作。被匹配的元素不包含在
    /// 子切片中。
    ///
    /// 返回的最后一个元素（如果有的话）会包含这个切片的
    /// 剩余部分。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = [10, 40, 30, 20, 60, 50];
    ///
    /// for group in s.rsplitn_mut(2, |num| *num % 3 == 0) {
    ///     group[0] = 1;
    /// }
    /// assert_eq!(s, [1, 40, 30, 20, 60, 1]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn rsplitn_mut<F>(&mut self, n: usize, pred: F) -> RSplitNMut<'_, T, F>
    where
        F: FnMut(&T) -> bool,
    {
        RSplitNMut::new(self.rsplit_mut(pred), n)
    }

    /// 在第一个匹配指定
    /// 谓词的元素处切分切片。
    ///
    /// 如果切片中有任何匹配的元素，就返回匹配处之前的
    /// 前缀和之后的后缀。匹配的元素本身不被
    /// 包含。如果没有元素匹配，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = [1, 2, 3, 2, 4];
    /// assert_eq!(s.split_once(|&x| x == 2), Some((
    ///     &[1][..],
    ///     &[3, 2, 4][..]
    /// )));
    /// assert_eq!(s.split_once(|&x| x == 0), None);
    /// ```
    #[stable(feature = "slice_split_once", since = "1.101.0")]
    #[inline]
    pub fn split_once<F>(&self, pred: F) -> Option<(&[T], &[T])>
    where
        F: FnMut(&T) -> bool,
    {
        let index = self.iter().position(pred)?;
        // Slice bounds checks optimized are away (as of June 2026)
        Some((&self[..index], &self[index + 1..]))
    }

    /// 在最后一个匹配指定
    /// 谓词的元素处切分切片。
    ///
    /// 如果切片中有任何匹配的元素，就返回匹配处之前的
    /// 前缀和之后的后缀。匹配的元素本身不被
    /// 包含。如果没有元素匹配，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = [1, 2, 3, 2, 4];
    /// assert_eq!(s.rsplit_once(|&x| x == 2), Some((
    ///     &[1, 2, 3][..],
    ///     &[4][..]
    /// )));
    /// assert_eq!(s.rsplit_once(|&x| x == 0), None);
    /// ```
    #[stable(feature = "slice_split_once", since = "1.101.0")]
    #[inline]
    pub fn rsplit_once<F>(&self, pred: F) -> Option<(&[T], &[T])>
    where
        F: FnMut(&T) -> bool,
    {
        let index = self.iter().rposition(pred)?;
        // Slice bounds checks optimized are away (as of June 2026)
        Some((&self[..index], &self[index + 1..]))
    }

    /// 如果切片包含一个具有给定值的元素，就返回 `true`。
    ///
    /// 这个操作是 *O*(*n*) 的。
    ///
    /// 注意，如果你的切片是有序的，[`binary_search`] 可能更快。
    ///
    /// [`binary_search`]: slice::binary_search
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = [10, 40, 30];
    /// assert!(v.contains(&30));
    /// assert!(!v.contains(&50));
    /// ```
    ///
    /// 如果你没有一个 `&T`，而是有某个可以和它比较的
    /// 其他值（例如，`String` 实现了 `PartialEq<str>`），你可以
    /// 使用 `iter().any`：
    ///
    /// ```
    /// let v = [String::from("hello"), String::from("world")]; // slice of `String`
    /// assert!(v.iter().any(|e| e == "hello")); // search with `&str`
    /// assert!(!v.iter().any(|e| e == "hi"));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    #[must_use]
    pub fn contains(&self, x: &T) -> bool
    where
        T: PartialEq,
    {
        cmp::SliceContains::slice_contains(x, self)
    }

    /// 如果 `needle` 是这个切片的前缀，或者等于这个切片，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = [10, 40, 30];
    /// assert!(v.starts_with(&[10]));
    /// assert!(v.starts_with(&[10, 40]));
    /// assert!(v.starts_with(&v));
    /// assert!(!v.starts_with(&[50]));
    /// assert!(!v.starts_with(&[10, 50]));
    /// ```
    ///
    /// 如果 `needle` 是一个空切片，总是返回 `true`：
    ///
    /// ```
    /// let v = &[10, 40, 30];
    /// assert!(v.starts_with(&[]));
    /// let v: &[u8] = &[];
    /// assert!(v.starts_with(&[]));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub fn starts_with(&self, needle: &[T]) -> bool
    where
        T: PartialEq,
    {
        let n = needle.len();
        self.len() >= n && needle == &self[..n]
    }

    /// 如果 `needle` 是这个切片的后缀，或者等于这个切片，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = [10, 40, 30];
    /// assert!(v.ends_with(&[30]));
    /// assert!(v.ends_with(&[40, 30]));
    /// assert!(v.ends_with(&v));
    /// assert!(!v.ends_with(&[50]));
    /// assert!(!v.ends_with(&[50, 30]));
    /// ```
    ///
    /// 如果 `needle` 是一个空切片，总是返回 `true`：
    ///
    /// ```
    /// let v = &[10, 40, 30];
    /// assert!(v.ends_with(&[]));
    /// let v: &[u8] = &[];
    /// assert!(v.ends_with(&[]));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub fn ends_with(&self, needle: &[T]) -> bool
    where
        T: PartialEq,
    {
        let (m, n) = (self.len(), needle.len());
        m >= n && needle == &self[m - n..]
    }

    /// 返回一个去掉了前缀的子切片。
    ///
    /// 如果切片以 `prefix` 开头，就返回前缀之后的子切片，包在 `Some` 里。
    /// 如果 `prefix` 是空的，就直接返回原来的切片。如果 `prefix` 等于
    /// 原来的切片，就返回一个空切片。
    ///
    /// 如果切片不以 `prefix` 开头，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = &[10, 40, 30];
    /// assert_eq!(v.strip_prefix(&[10]), Some(&[40, 30][..]));
    /// assert_eq!(v.strip_prefix(&[10, 40]), Some(&[30][..]));
    /// assert_eq!(v.strip_prefix(&[10, 40, 30]), Some(&[][..]));
    /// assert_eq!(v.strip_prefix(&[50]), None);
    /// assert_eq!(v.strip_prefix(&[10, 50]), None);
    ///
    /// let prefix : &str = "he";
    /// assert_eq!(b"hello".strip_prefix(prefix.as_bytes()),
    ///            Some(b"llo".as_ref()));
    /// ```
    #[must_use = "returns the subslice without modifying the original"]
    #[stable(feature = "slice_strip", since = "1.51.0")]
    pub fn strip_prefix<P: SlicePattern<Item = T> + ?Sized>(&self, prefix: &P) -> Option<&[T]>
    where
        T: PartialEq,
    {
        // This function will need rewriting if and when SlicePattern becomes more sophisticated.
        let prefix = prefix.as_slice();
        let n = prefix.len();
        if n <= self.len() {
            let (head, tail) = self.split_at(n);
            if head == prefix {
                return Some(tail);
            }
        }
        None
    }

    /// 返回一个去掉了后缀的子切片。
    ///
    /// 如果切片以 `suffix` 结尾，就返回后缀之前的子切片，包在 `Some` 里。
    /// 如果 `suffix` 是空的，就直接返回原来的切片。如果 `suffix` 等于
    /// 原来的切片，就返回一个空切片。
    ///
    /// 如果切片不以 `suffix` 结尾，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = &[10, 40, 30];
    /// assert_eq!(v.strip_suffix(&[30]), Some(&[10, 40][..]));
    /// assert_eq!(v.strip_suffix(&[40, 30]), Some(&[10][..]));
    /// assert_eq!(v.strip_suffix(&[10, 40, 30]), Some(&[][..]));
    /// assert_eq!(v.strip_suffix(&[50]), None);
    /// assert_eq!(v.strip_suffix(&[50, 30]), None);
    /// ```
    #[must_use = "returns the subslice without modifying the original"]
    #[stable(feature = "slice_strip", since = "1.51.0")]
    pub fn strip_suffix<P: SlicePattern<Item = T> + ?Sized>(&self, suffix: &P) -> Option<&[T]>
    where
        T: PartialEq,
    {
        // This function will need rewriting if and when SlicePattern becomes more sophisticated.
        let suffix = suffix.as_slice();
        let (len, n) = (self.len(), suffix.len());
        if n <= len {
            let (head, tail) = self.split_at(len - n);
            if tail == suffix {
                return Some(head);
            }
        }
        None
    }

    /// 返回一个去掉了前缀和后缀的子切片。
    ///
    /// 如果切片以 `prefix` 开头，以 `suffix` 结尾，并且
    /// 前缀和后缀不重叠，就返回
    /// 前缀之后、后缀之前的子切片，包在 `Some` 里。
    ///
    /// 如果切片不以 `prefix` 开头，不以 `suffix` 结尾，
    /// 或者前缀和后缀在切片中重叠，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = &[10, 50, 40, 30];
    /// assert_eq!(v.strip_circumfix(&[10], &[30]), Some(&[50, 40][..]));
    /// assert_eq!(v.strip_circumfix(&[10], &[40, 30]), Some(&[50][..]));
    /// assert_eq!(v.strip_circumfix(&[10, 50], &[40, 30]), Some(&[][..]));
    /// assert_eq!(v.strip_circumfix(&[50], &[30]), None);
    /// assert_eq!(v.strip_circumfix(&[10], &[40]), None);
    /// assert_eq!(v.strip_circumfix(&[], &[40, 30]), Some(&[10, 50][..]));
    /// assert_eq!(v.strip_circumfix(&[10, 50], &[]), Some(&[40, 30][..]));
    /// assert_eq!(v.strip_circumfix(&[10, 50, 40], &[50, 40, 30]), None);
    /// ```
    #[must_use = "returns the subslice without modifying the original"]
    #[stable(feature = "strip_circumfix", since = "1.98.0")]
    pub fn strip_circumfix<S, P>(&self, prefix: &P, suffix: &S) -> Option<&[T]>
    where
        T: PartialEq,
        S: SlicePattern<Item = T> + ?Sized,
        P: SlicePattern<Item = T> + ?Sized,
    {
        self.strip_prefix(prefix)?.strip_suffix(suffix)
    }

    /// 返回一个去掉了可选前缀的子切片。
    ///
    /// 如果切片以 `prefix` 开头，就返回前缀之后的子切片。如果 `prefix`
    /// 是空的，或者切片不以 `prefix` 开头，就直接返回原来的切片。
    /// 如果 `prefix` 等于原来的切片，就返回一个空切片。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = &[10, 40, 30];
    ///
    /// // Prefix present - removes it
    /// assert_eq!(v.trim_prefix(&[10]), &[40, 30][..]);
    /// assert_eq!(v.trim_prefix(&[10, 40]), &[30][..]);
    /// assert_eq!(v.trim_prefix(&[10, 40, 30]), &[][..]);
    ///
    /// // Prefix absent - returns original slice
    /// assert_eq!(v.trim_prefix(&[50]), &[10, 40, 30][..]);
    /// assert_eq!(v.trim_prefix(&[10, 50]), &[10, 40, 30][..]);
    ///
    /// let prefix : &str = "he";
    /// assert_eq!(b"hello".trim_prefix(prefix.as_bytes()), b"llo".as_ref());
    /// ```
    #[must_use = "returns the subslice without modifying the original"]
    #[stable(feature = "trim_prefix_suffix", since = "1.100.0")]
    pub fn trim_prefix<P: SlicePattern<Item = T> + ?Sized>(&self, prefix: &P) -> &[T]
    where
        T: PartialEq,
    {
        // This function will need rewriting if and when SlicePattern becomes more sophisticated.
        let prefix = prefix.as_slice();
        let n = prefix.len();
        if n <= self.len() {
            let (head, tail) = self.split_at(n);
            if head == prefix {
                return tail;
            }
        }
        self
    }

    /// 返回一个去掉了可选后缀的子切片。
    ///
    /// 如果切片以 `suffix` 结尾，就返回后缀之前的子切片。如果 `suffix`
    /// 是空的，或者切片不以 `suffix` 结尾，就直接返回原来的切片。
    /// 如果 `suffix` 等于原来的切片，就返回一个空切片。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = &[10, 40, 30];
    ///
    /// // Suffix present - removes it
    /// assert_eq!(v.trim_suffix(&[30]), &[10, 40][..]);
    /// assert_eq!(v.trim_suffix(&[40, 30]), &[10][..]);
    /// assert_eq!(v.trim_suffix(&[10, 40, 30]), &[][..]);
    ///
    /// // Suffix absent - returns original slice
    /// assert_eq!(v.trim_suffix(&[50]), &[10, 40, 30][..]);
    /// assert_eq!(v.trim_suffix(&[50, 30]), &[10, 40, 30][..]);
    /// ```
    #[must_use = "returns the subslice without modifying the original"]
    #[stable(feature = "trim_prefix_suffix", since = "1.100.0")]
    pub fn trim_suffix<P: SlicePattern<Item = T> + ?Sized>(&self, suffix: &P) -> &[T]
    where
        T: PartialEq,
    {
        // This function will need rewriting if and when SlicePattern becomes more sophisticated.
        let suffix = suffix.as_slice();
        let (len, n) = (self.len(), suffix.len());
        if n <= len {
            let (head, tail) = self.split_at(len - n);
            if tail == suffix {
                return head;
            }
        }
        self
    }

    /// 在这个切片中二分搜索一个给定的元素。
    /// 如果切片没有排序，返回的结果就是未指定且
    /// 没有意义的。
    ///
    /// 如果找到了这个值，就返回 [`Result::Ok`]，其中包含
    /// 匹配元素的下标。如果有多个匹配，那么可能返回其中
    /// 任何一个。这个下标是
    /// 确定性地选出的，但在将来的 Rust 版本中可能会改变。
    /// 如果没有找到这个值，就返回 [`Result::Err`]，其中包含
    /// 一个下标，在这个位置插入一个匹配的元素仍然能保持
    /// 有序。
    ///
    /// 另请参阅 [`binary_search_by`]、[`binary_search_by_key`] 和 [`partition_point`]。
    ///
    /// [`binary_search_by`]: slice::binary_search_by
    /// [`binary_search_by_key`]: slice::binary_search_by_key
    /// [`partition_point`]: slice::partition_point
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 查找一系列四个元素。第一个被找到了，位置是
    /// 唯一确定的；第二个和第三个没有
    /// 找到；第四个可能匹配 `[1, 4]` 中的任意位置。
    ///
    /// ```
    /// let s = [0, 1, 1, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55];
    ///
    /// assert_eq!(s.binary_search(&13),  Ok(9));
    /// assert_eq!(s.binary_search(&4),   Err(7));
    /// assert_eq!(s.binary_search(&100), Err(13));
    /// let r = s.binary_search(&1);
    /// assert!(match r { Ok(1..=4) => true, _ => false, });
    /// ```
    ///
    /// 如果你想找到所有匹配项的整个*范围*，而不是
    /// 任意一个匹配项，可以用 [`partition_point`] 来做到：
    /// ```
    /// let s = [0, 1, 1, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55];
    ///
    /// let low = s.partition_point(|x| x < &1);
    /// assert_eq!(low, 1);
    /// let high = s.partition_point(|x| x <= &1);
    /// assert_eq!(high, 5);
    /// let r = s.binary_search(&1);
    /// assert!((low..high).contains(&r.unwrap()));
    ///
    /// assert!(s[..low].iter().all(|&x| x < 1));
    /// assert!(s[low..high].iter().all(|&x| x == 1));
    /// assert!(s[high..].iter().all(|&x| x > 1));
    ///
    /// // For something not found, the "range" of equal items is empty
    /// assert_eq!(s.partition_point(|x| x < &11), 9);
    /// assert_eq!(s.partition_point(|x| x <= &11), 9);
    /// assert_eq!(s.binary_search(&11), Err(9));
    /// ```
    ///
    /// 如果你想向一个有序的 vector 中插入一个元素，同时保持
    /// 有序，请考虑使用 [`partition_point`]：
    ///
    /// ```
    /// let mut s = vec![0, 1, 1, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55];
    /// let num = 42;
    /// let idx = s.partition_point(|&x| x <= num);
    /// // If `num` is unique, `s.partition_point(|&x| x < num)` (with `<`) is equivalent to
    /// // `s.binary_search(&num).unwrap_or_else(|x| x)`, but using `<=` will allow `insert`
    /// // to shift less elements.
    /// s.insert(idx, num);
    /// assert_eq!(s, [0, 1, 1, 1, 1, 2, 3, 5, 8, 13, 21, 34, 42, 55]);
    /// ```
    #[rustc_const_unstable(feature = "const_binary_search", issue = "159532")]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const fn binary_search(&self, x: &T) -> Result<usize, usize>
    where
        T: [const] Ord,
    {
        self.binary_search_by(const |p| p.cmp(x))
    }

    /// 用一个比较函数对这个切片进行二分搜索。
    ///
    /// 比较函数应该返回一个顺序码，表明
    /// 它的参数是 `Less`、`Equal` 还是 `Greater`，相对于想要的
    /// 目标。
    /// 如果切片没有排序，或者比较函数实现的顺序
    /// 和底层切片的排序顺序不一致，
    /// 返回的结果就是未指定且没有意义的。
    ///
    /// 如果找到了这个值，就返回 [`Result::Ok`]，其中包含
    /// 匹配元素的下标。如果有多个匹配，那么可能返回其中
    /// 任何一个。这个下标是
    /// 确定性地选出的，但在将来的 Rust 版本中可能会改变。
    /// 如果没有找到这个值，就返回 [`Result::Err`]，其中包含
    /// 一个下标，在这个位置插入一个匹配的元素仍然能保持
    /// 有序。
    ///
    /// 另请参阅 [`binary_search`]、[`binary_search_by_key`] 和 [`partition_point`]。
    ///
    /// [`binary_search`]: slice::binary_search
    /// [`binary_search_by_key`]: slice::binary_search_by_key
    /// [`partition_point`]: slice::partition_point
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 查找一系列四个元素。第一个被找到了，位置是
    /// 唯一确定的；第二个和第三个没有
    /// 找到；第四个可能匹配 `[1, 4]` 中的任意位置。
    ///
    /// ```
    /// let s = [0, 1, 1, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55];
    ///
    /// let seek = 13;
    /// assert_eq!(s.binary_search_by(|probe| probe.cmp(&seek)), Ok(9));
    /// let seek = 4;
    /// assert_eq!(s.binary_search_by(|probe| probe.cmp(&seek)), Err(7));
    /// let seek = 100;
    /// assert_eq!(s.binary_search_by(|probe| probe.cmp(&seek)), Err(13));
    /// let seek = 1;
    /// let r = s.binary_search_by(|probe| probe.cmp(&seek));
    /// assert!(match r { Ok(1..=4) => true, _ => false, });
    /// ```
    #[rustc_const_unstable(feature = "const_binary_search", issue = "159532")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub const fn binary_search_by<'a, F>(&'a self, mut f: F) -> Result<usize, usize>
    where
        F: [const] FnMut(&'a T) -> Ordering + [const] Destruct,
    {
        let mut size = self.len();
        if size == 0 {
            return Err(0);
        }
        let mut base = 0usize;

        // This loop intentionally doesn't have an early exit if the comparison
        // returns Equal. We want the number of loop iterations to depend *only*
        // on the size of the input slice so that the CPU can reliably predict
        // the loop count.
        while size > 1 {
            let half = size / 2;
            let mid = base + half;

            // SAFETY: the call is made safe by the following invariants:
            // - `mid >= 0`: by definition
            // - `mid < size`: `mid = size / 2 + size / 4 + size / 8 ...`
            let cmp = f(unsafe { self.get_unchecked(mid) });

            // Binary search interacts poorly with branch prediction, so force
            // the compiler to use conditional moves if supported by the target
            // architecture.
            base = hint::select_unpredictable(cmp == Greater, base, mid);

            // This is imprecise in the case where `size` is odd and the
            // comparison returns Greater: the mid element still gets included
            // by `size` even though it's known to be larger than the element
            // being searched for.
            //
            // This is fine though: we gain more performance by keeping the
            // loop iteration count invariant (and thus predictable) than we
            // lose from considering one additional element.
            size -= half;
        }

        // SAFETY: base is always in [0, size) because base <= mid.
        let cmp = f(unsafe { self.get_unchecked(base) });
        if cmp == Equal {
            // SAFETY: same as the `get_unchecked` above.
            unsafe { hint::assert_unchecked(base < self.len()) };
            Ok(base)
        } else {
            let result = base + (cmp == Less) as usize;
            // SAFETY: same as the `get_unchecked` above.
            // Note that this is `<=`, unlike the assume in the `Ok` path.
            unsafe { hint::assert_unchecked(result <= self.len()) };
            Err(result)
        }
    }

    /// 用一个键提取函数对这个切片进行二分搜索。
    ///
    /// 假定切片已经按这个键排序，例如用
    /// [`sort_by_key`] 并使用相同的键提取函数。
    /// 如果切片没有按这个键排序，返回的结果就是
    /// 未指定且没有意义的。
    ///
    /// 如果找到了这个值，就返回 [`Result::Ok`]，其中包含
    /// 匹配元素的下标。如果有多个匹配，那么可能返回其中
    /// 任何一个。这个下标是
    /// 确定性地选出的，但在将来的 Rust 版本中可能会改变。
    /// 如果没有找到这个值，就返回 [`Result::Err`]，其中包含
    /// 一个下标，在这个位置插入一个匹配的元素仍然能保持
    /// 有序。
    ///
    /// 另请参阅 [`binary_search`]、[`binary_search_by`] 和 [`partition_point`]。
    ///
    /// [`sort_by_key`]: slice::sort_by_key
    /// [`binary_search`]: slice::binary_search
    /// [`binary_search_by`]: slice::binary_search_by
    /// [`partition_point`]: slice::partition_point
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 在一个按第二个元素排序的由对组成的切片中查找一系列四个元素。
    /// 第一个被找到了，位置是唯一
    /// 确定的；第二个和第三个没有找到；
    /// 第四个可能匹配 `[1, 4]` 中的任意位置。
    ///
    /// ```
    /// let s = [(0, 0), (2, 1), (4, 1), (5, 1), (3, 1),
    ///          (1, 2), (2, 3), (4, 5), (5, 8), (3, 13),
    ///          (1, 21), (2, 34), (4, 55)];
    ///
    /// assert_eq!(s.binary_search_by_key(&13, |&(a, b)| b),  Ok(9));
    /// assert_eq!(s.binary_search_by_key(&4, |&(a, b)| b),   Err(7));
    /// assert_eq!(s.binary_search_by_key(&100, |&(a, b)| b), Err(13));
    /// let r = s.binary_search_by_key(&1, |&(a, b)| b);
    /// assert!(match r { Ok(1..=4) => true, _ => false, });
    /// ```
    // Lint rustdoc::broken_intra_doc_links is allowed as `slice::sort_by_key` is
    // in crate `alloc`, and as such doesn't exists yet when building `core`: #74481.
    // This breaks links when slice is displayed in core, but changing it to use relative links
    // would break when the item is re-exported. So allow the core links to be broken for now.
    #[allow(rustdoc::broken_intra_doc_links)]
    #[rustc_const_unstable(feature = "const_binary_search", issue = "159532")]
    #[stable(feature = "slice_binary_search_by_key", since = "1.10.0")]
    #[inline]
    pub const fn binary_search_by_key<'a, B, F>(&'a self, b: &B, mut f: F) -> Result<usize, usize>
    where
        F: [const] FnMut(&'a T) -> B + [const] Destruct,
        B: [const] Ord + [const] Destruct,
    {
        self.binary_search_by(const |k| f(k).cmp(b))
    }

    /// 对切片进行升序排序，**不**保持相等元素的初始顺序。
    ///
    /// 这个排序是不稳定的（也就是说，可能重排相等的元素），是原地的（也就是说，不
    /// 分配内存），最坏情况为 *O*(*n* \* log(*n*))。
    ///
    /// 如果 `T` 的 [`Ord`] 实现没有实现[全序][total order]，这个函数
    /// 可能会 panic；即使函数正常退出，切片中元素的结果顺序
    /// 也是未指定的。另请参阅下面关于 panic 的说明。
    ///
    /// 例如，`|a, b| (a - b).cmp(a)` 是一个比较函数，它既不满足传递性，
    /// 也不满足自反性，也不满足全序：`a < b < c < a`，其中 `a = 1, b = 2, c = 3`。更多信息
    /// 和示例请参阅 [`Ord`] 的文档。
    ///
    ///
    /// 所有原来的元素都会留在切片中，通过内部可变性做的任何可能的修改
    /// 都会在输入中被观察到。如果 `T` 的 [`Ord`] 实现 panic 了，也是一样。
    ///
    /// 对只实现了 [`PartialOrd`] 的类型（比如 [`f32`] 和 [`f64`]）排序需要
    /// 额外的预防措施。例如，`f32::NAN != f32::NAN`，这不满足
    /// [`Ord`] 的自反性要求。通过换用另一种比较函数，
    /// 配合 `slice::sort_unstable_by` 使用，比如 [`f32::total_cmp`] 或 [`f64::total_cmp`]，它们定义了
    /// [全序][total order]，用户就可以对包含浮点值的切片排序。另外，如果
    /// 切片中的所有值都保证属于某个子集，在这个子集上 [`PartialOrd::partial_cmp`]
    /// 构成[全序][total order]，那么就可以用 `sort_unstable_by(|a, b|
    /// a.partial_cmp(b).unwrap())` 对切片排序。
    ///
    /// # <a id="current-implementation"></a>当前的实现
    ///
    /// 目前的实现基于 Lukas Bergdoll 和 Orson Peters 的 [ipnsort]，它
    /// 把快速排序的平均快速情况和堆排序的最坏快速情况结合起来，
    /// 在完全有序和完全逆序的输入上达到线性时间。对于有 k 个不同元素的输入，
    /// 期望的排序时间是 *O*(*n* \* log(*k*))。
    ///
    /// 它通常比稳定排序更快，除了少数特殊情况，例如当
    /// 切片已经部分有序时。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `T` 的 [`Ord`] 实现没有实现[全序][total order]，或者
    /// [`Ord`] 实现会 panic，可能会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [4, -5, 1, -3, 2];
    ///
    /// v.sort_unstable();
    /// assert_eq!(v, [-5, -3, 1, 2, 4]);
    /// ```
    ///
    /// [ipnsort]: https://github.com/Voultapher/sort-research-rs/tree/main/ipnsort
    /// [total order]: https://en.wikipedia.org/wiki/Total_order
    #[stable(feature = "sort_unstable", since = "1.20.0")]
    #[inline]
    pub fn sort_unstable(&mut self)
    where
        T: Ord,
    {
        sort::unstable::sort(self, &mut T::lt);
    }

    /// 用一个比较函数对切片进行升序排序，**不**保持
    /// 相等元素的初始顺序。
    ///
    /// 这个排序是不稳定的（也就是说，可能重排相等的元素），是原地的（也就是说，不
    /// 分配内存），最坏情况为 *O*(*n* \* log(*n*))。
    ///
    /// 如果比较函数 `compare` 没有实现[全序][total order]，这个函数
    /// 可能会 panic；即使函数正常退出，切片中元素的结果顺序
    /// 也是未指定的。另请参阅下面关于 panic 的说明。
    ///
    /// 例如，`|a, b| (a - b).cmp(a)` 是一个比较函数，它既不满足传递性，
    /// 也不满足自反性，也不满足全序：`a < b < c < a`，其中 `a = 1, b = 2, c = 3`。更多信息
    /// 示例请参阅 [`Ord`] 的文档。
    ///
    /// 所有原来的元素都会留在切片中，通过内部可变性做的任何可能的修改
    /// 都会在输入中被观察到。如果 `compare` panic 了，也是一样。
    ///
    /// # <a id="current-implementation"></a>当前的实现
    ///
    /// 目前的实现基于 Lukas Bergdoll 和 Orson Peters 的 [ipnsort]，它
    /// 把快速排序的平均快速情况和堆排序的最坏快速情况结合起来，
    /// 在完全有序和完全逆序的输入上达到线性时间。对于有 k 个不同元素的输入，
    /// 期望的排序时间是 *O*(*n* \* log(*k*))。
    ///
    /// 它通常比稳定排序更快，除了少数特殊情况，例如当
    /// 切片已经部分有序时。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `compare` 没有实现[全序][total order]，或者
    /// `compare` 本身会 panic，可能会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [4, -5, 1, -3, 2];
    /// v.sort_unstable_by(|a, b| a.cmp(b));
    /// assert_eq!(v, [-5, -3, 1, 2, 4]);
    ///
    /// // reverse sorting
    /// v.sort_unstable_by(|a, b| b.cmp(a));
    /// assert_eq!(v, [4, 2, 1, -3, -5]);
    /// ```
    ///
    /// [ipnsort]: https://github.com/Voultapher/sort-research-rs/tree/main/ipnsort
    /// [total order]: https://en.wikipedia.org/wiki/Total_order
    #[stable(feature = "sort_unstable", since = "1.20.0")]
    #[inline]
    pub fn sort_unstable_by<F>(&mut self, mut compare: F)
    where
        F: FnMut(&T, &T) -> Ordering,
    {
        sort::unstable::sort(self, &mut |a, b| compare(a, b) == Ordering::Less);
    }

    /// 用一个键提取函数对切片进行升序排序，**不**保持
    /// 相等元素的初始顺序。
    ///
    /// 这个排序是不稳定的（也就是说，可能重排相等的元素），是原地的（也就是说，不
    /// 分配内存），最坏情况为 *O*(*n* \* log(*n*))。
    ///
    /// 如果 `K` 的 [`Ord`] 实现没有实现[全序][total order]，这个函数
    /// 可能会 panic；即使函数正常退出，切片中元素的结果顺序
    /// 也是未指定的。另请参阅下面关于 panic 的说明。
    ///
    /// 例如，`|a, b| (a - b).cmp(a)` 是一个比较函数，它既不满足传递性，
    /// 也不满足自反性，也不满足全序：`a < b < c < a`，其中 `a = 1, b = 2, c = 3`。更多信息
    /// 和示例请参阅 [`Ord`] 的文档。
    ///
    /// 所有原来的元素都会留在切片中，通过内部可变性做的任何可能的修改
    /// 都会在输入中被观察到。如果 `K` 的 [`Ord`] 实现 panic 了，也是一样。
    ///
    /// # <a id="current-implementation"></a>当前的实现
    ///
    /// 目前的实现基于 Lukas Bergdoll 和 Orson Peters 的 [ipnsort]，它
    /// 把快速排序的平均快速情况和堆排序的最坏快速情况结合起来，
    /// 在完全有序和完全逆序的输入上达到线性时间。对于有 k 个不同元素的输入，
    /// 期望的排序时间是 *O*(*n* \* log(*k*))。
    ///
    /// 它通常比稳定排序更快，除了少数特殊情况，例如当
    /// 切片已经部分有序时。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `K` 的 [`Ord`] 实现没有实现[全序][total order]，或者
    /// [`Ord`] 实现会 panic，可能会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [4i32, -5, 1, -3, 2];
    ///
    /// v.sort_unstable_by_key(|k| k.abs());
    /// assert_eq!(v, [1, 2, -3, 4, -5]);
    /// ```
    ///
    /// [ipnsort]: https://github.com/Voultapher/sort-research-rs/tree/main/ipnsort
    /// [total order]: https://en.wikipedia.org/wiki/Total_order
    #[stable(feature = "sort_unstable", since = "1.20.0")]
    #[inline]
    pub fn sort_unstable_by_key<K, F>(&mut self, mut f: F)
    where
        F: FnMut(&T) -> K,
        K: Ord,
    {
        sort::unstable::sort(self, &mut |a, b| f(a).lt(&f(b)));
    }

    /// 对切片进行升序的部分排序，**不**保持相等元素的初始顺序。
    ///
    /// 完成之后，对于指定的范围 `start..end`，可以保证：
    ///
    /// 1. `self[..start]` 中的每个元素都小于或等于
    /// 2. `self[start..end]` 中的每个元素（这个范围是有序的），并且小于或等于
    /// 3. `self[end..]` 中的每个元素。
    ///
    /// 这个部分排序是不稳定的，也就是说它可能重排指定范围内相等的元素。
    /// 它也可能重排指定范围之外的元素，但上面的保证仍然成立。
    ///
    /// 这个部分排序是原地的（也就是不分配内存），最坏情况为 *O*(*n* + *k* \* log(*k*))，
    /// 其中 *n* 是切片的长度，*k* 是指定范围的长度。
    ///
    /// 实现说明请参阅 [`sort_unstable`] 的文档。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `T` 的 [`Ord`] 实现没有实现全序，或者
    /// [`Ord`] 实现会 panic，或者指定的范围越界了，可能会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(slice_partial_sort_unstable)]
    ///
    /// let mut v = [4, -5, 1, -3, 2];
    ///
    /// // empty range at the beginning, nothing changed
    /// v.partial_sort_unstable(0..0);
    /// assert_eq!(v, [4, -5, 1, -3, 2]);
    ///
    /// // empty range in the middle, partitioning the slice
    /// v.partial_sort_unstable(2..2);
    /// for i in 0..2 {
    ///    assert!(v[i] <= v[2]);
    /// }
    /// for i in 3..v.len() {
    ///   assert!(v[2] <= v[i]);
    /// }
    ///
    /// // single element range, same as select_nth_unstable
    /// v.partial_sort_unstable(2..3);
    /// for i in 0..2 {
    ///    assert!(v[i] <= v[2]);
    /// }
    /// for i in 3..v.len() {
    ///   assert!(v[2] <= v[i]);
    /// }
    ///
    /// // partial sort a subrange
    /// v.partial_sort_unstable(1..4);
    /// assert_eq!(&v[1..4], [-3, 1, 2]);
    ///
    /// // partial sort the whole range, same as sort_unstable
    /// v.partial_sort_unstable(..);
    /// assert_eq!(v, [-5, -3, 1, 2, 4]);
    /// ```
    ///
    /// [`sort_unstable`]: slice::sort_unstable
    #[unstable(feature = "slice_partial_sort_unstable", issue = "149046")]
    #[inline]
    pub fn partial_sort_unstable<R>(&mut self, range: R)
    where
        T: Ord,
        R: RangeBounds<usize>,
    {
        sort::unstable::partial_sort(self, range, T::lt);
    }

    /// 用一个比较函数对切片进行升序的部分排序，**不**
    /// 保持相等元素的初始顺序。
    ///
    /// 完成之后，对于指定的范围 `start..end`，可以保证：
    ///
    /// 1. `self[..start]` 中的每个元素都小于或等于
    /// 2. `self[start..end]` 中的每个元素（这个范围是有序的），并且小于或等于
    /// 3. `self[end..]` 中的每个元素。
    ///
    /// 这个部分排序是不稳定的，也就是说它可能重排指定范围内相等的元素。
    /// 它也可能重排指定范围之外的元素，但上面的保证仍然成立。
    ///
    /// 这个部分排序是原地的（也就是不分配内存），最坏情况为 *O*(*n* + *k* \* log(*k*))，
    /// 其中 *n* 是切片的长度，*k* 是指定范围的长度。
    ///
    /// 实现说明请参阅 [`sort_unstable_by`] 的文档。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `compare` 没有实现全序，或者
    /// `compare` 本身会 panic，或者指定的范围越界了，可能会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(slice_partial_sort_unstable)]
    ///
    /// let mut v = [4, -5, 1, -3, 2];
    ///
    /// // empty range at the beginning, nothing changed
    /// v.partial_sort_unstable_by(0..0, |a, b| b.cmp(a));
    /// assert_eq!(v, [4, -5, 1, -3, 2]);
    ///
    /// // empty range in the middle, partitioning the slice
    /// v.partial_sort_unstable_by(2..2, |a, b| b.cmp(a));
    /// for i in 0..2 {
    ///    assert!(v[i] >= v[2]);
    /// }
    /// for i in 3..v.len() {
    ///   assert!(v[2] >= v[i]);
    /// }
    ///
    /// // single element range, same as select_nth_unstable
    /// v.partial_sort_unstable_by(2..3, |a, b| b.cmp(a));
    /// for i in 0..2 {
    ///    assert!(v[i] >= v[2]);
    /// }
    /// for i in 3..v.len() {
    ///   assert!(v[2] >= v[i]);
    /// }
    ///
    /// // partial sort a subrange
    /// v.partial_sort_unstable_by(1..4, |a, b| b.cmp(a));
    /// assert_eq!(&v[1..4], [2, 1, -3]);
    ///
    /// // partial sort the whole range, same as sort_unstable
    /// v.partial_sort_unstable_by(.., |a, b| b.cmp(a));
    /// assert_eq!(v, [4, 2, 1, -3, -5]);
    /// ```
    ///
    /// [`sort_unstable_by`]: slice::sort_unstable_by
    #[unstable(feature = "slice_partial_sort_unstable", issue = "149046")]
    #[inline]
    pub fn partial_sort_unstable_by<F, R>(&mut self, range: R, mut compare: F)
    where
        F: FnMut(&T, &T) -> Ordering,
        R: RangeBounds<usize>,
    {
        sort::unstable::partial_sort(self, range, |a, b| compare(a, b) == Less);
    }

    /// 用一个键提取函数对切片进行升序的部分排序，**不**
    /// 保持相等元素的初始顺序。
    ///
    /// 完成之后，对于指定的范围 `start..end`，可以保证：
    ///
    /// 1. `self[..start]` 中的每个元素都小于或等于
    /// 2. `self[start..end]` 中的每个元素（这个范围是有序的），并且小于或等于
    /// 3. `self[end..]` 中的每个元素。
    ///
    /// 这个部分排序是不稳定的，也就是说它可能重排指定范围内相等的元素。
    /// 它也可能重排指定范围之外的元素，但上面的保证仍然成立。
    ///
    /// 这个部分排序是原地的（也就是不分配内存），最坏情况为 *O*(*n* + *k* \* log(*k*))，
    /// 其中 *n* 是切片的长度，*k* 是指定范围的长度。
    ///
    /// 实现说明请参阅 [`sort_unstable_by_key`] 的文档。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `K` 的 [`Ord`] 实现没有实现全序，或者
    /// [`Ord`] 实现会 panic，或者指定的范围越界了，可能会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(slice_partial_sort_unstable)]
    ///
    /// let mut v = [4i32, -5, 1, -3, 2];
    ///
    /// // empty range at the beginning, nothing changed
    /// v.partial_sort_unstable_by_key(0..0, |k| k.abs());
    /// assert_eq!(v, [4, -5, 1, -3, 2]);
    ///
    /// // empty range in the middle, partitioning the slice
    /// v.partial_sort_unstable_by_key(2..2, |k| k.abs());
    /// for i in 0..2 {
    ///    assert!(v[i].abs() <= v[2].abs());
    /// }
    /// for i in 3..v.len() {
    ///   assert!(v[2].abs() <= v[i].abs());
    /// }
    ///
    /// // single element range, same as select_nth_unstable
    /// v.partial_sort_unstable_by_key(2..3, |k| k.abs());
    /// for i in 0..2 {
    ///    assert!(v[i].abs() <= v[2].abs());
    /// }
    /// for i in 3..v.len() {
    ///   assert!(v[2].abs() <= v[i].abs());
    /// }
    ///
    /// // partial sort a subrange
    /// v.partial_sort_unstable_by_key(1..4, |k| k.abs());
    /// assert_eq!(&v[1..4], [2, -3, 4]);
    ///
    /// // partial sort the whole range, same as sort_unstable
    /// v.partial_sort_unstable_by_key(.., |k| k.abs());
    /// assert_eq!(v, [1, 2, -3, 4, -5]);
    /// ```
    ///
    /// [`sort_unstable_by_key`]: slice::sort_unstable_by_key
    #[unstable(feature = "slice_partial_sort_unstable", issue = "149046")]
    #[inline]
    pub fn partial_sort_unstable_by_key<K, F, R>(&mut self, range: R, mut f: F)
    where
        F: FnMut(&T) -> K,
        K: Ord,
        R: RangeBounds<usize>,
    {
        sort::unstable::partial_sort(self, range, |a, b| f(a).lt(&f(b)));
    }

    /// 重新排列切片，使得 `index` 处的元素位于一个符合排序顺序的位置。
    /// `index` 之前的所有元素都 `<=` 这个值，之后的所有元素都 `>=`
    /// 它。
    ///
    /// 这个重排是不稳定的（也就是说，任何和第 n 个元素相等的元素都可能
    /// 落到那个位置），是原地的（也就是说，不分配内存），并且运行时间为 *O*(*n*)。这个
    /// 函数在其他库中也叫作“第 k 个元素”（kth element）。
    ///
    /// 返回一个三元组，把重排后的切片分成三部分：
    ///
    /// * `index` 之前的未排序子切片，它的元素都满足 `x <= self[index]`。
    ///
    /// * `index` 处的元素。
    ///
    /// * `index` 之后的未排序子切片，它的元素都满足 `x >= self[index]`。
    ///
    /// # <a id="current-implementation"></a>当前的实现
    ///
    /// 目前的算法是一个 introselect 实现，它基于 Lukas Bergdoll 和 Orson Peters 提出的 [ipnsort]，
    /// 它也是 [`sort_unstable`] 的基础。后备算法是
    /// “中位数的中位数”，用 Tukey 的 Ninther 来选择枢轴，它保证对所有输入
    /// 都是线性运行时间。
    ///
    /// [`sort_unstable`]: slice::sort_unstable
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 当 `index >= len()` 时会 panic，所以在空切片上总是会 panic。
    ///
    /// 如果 `T` 的 [`Ord`] 实现没有实现[全序][total order]，可能会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [-5i32, 4, 2, -3, 1];
    ///
    /// // Find the items `<=` to the median, the median itself, and the items `>=` to it.
    /// let (lesser, median, greater) = v.select_nth_unstable(2);
    ///
    /// assert!(lesser == [-3, -5] || lesser == [-5, -3]);
    /// assert_eq!(median, &mut 1);
    /// assert!(greater == [4, 2] || greater == [2, 4]);
    ///
    /// // We are only guaranteed the slice will be one of the following, based on the way we sort
    /// // about the specified index.
    /// assert!(v == [-3, -5, 1, 2, 4] ||
    ///         v == [-5, -3, 1, 2, 4] ||
    ///         v == [-3, -5, 1, 4, 2] ||
    ///         v == [-5, -3, 1, 4, 2]);
    /// ```
    ///
    /// [ipnsort]: https://github.com/Voultapher/sort-research-rs/tree/main/ipnsort
    /// [total order]: https://en.wikipedia.org/wiki/Total_order
    #[stable(feature = "slice_select_nth_unstable", since = "1.49.0")]
    #[inline]
    pub fn select_nth_unstable(&mut self, index: usize) -> (&mut [T], &mut T, &mut [T])
    where
        T: Ord,
    {
        sort::select::partition_at_index(self, index, T::lt)
    }

    /// 用一个比较函数重新排列切片，使得 `index` 处的元素位于一个
    /// 符合排序顺序的位置。按照这个比较函数，`index` 之前的所有元素都 `<=` 这个值，
    /// 之后的所有元素都 `>=` 它。
    ///
    /// 这个重排是不稳定的（也就是说，任何和第 n 个元素相等的元素都可能
    /// 落到那个位置），是原地的（也就是说，不分配内存），并且运行时间为 *O*(*n*)。这个
    /// 函数在其他库中也叫作“第 k 个元素”（kth element）。
    ///
    /// 返回一个三元组，把重排后的切片分成三部分：
    ///
    /// * `index` 之前的未排序子切片，它的元素都满足
    ///   `compare(x, self[index]).is_le()`。
    ///
    /// * `index` 处的元素。
    ///
    /// * `index` 之后的未排序子切片，它的元素都满足
    ///   `compare(x, self[index]).is_ge()`。
    ///
    /// # <a id="current-implementation"></a>当前的实现
    ///
    /// 目前的算法是一个 introselect 实现，它基于 Lukas Bergdoll 和 Orson Peters 提出的 [ipnsort]，
    /// 它也是 [`sort_unstable`] 的基础。后备算法是
    /// “中位数的中位数”，用 Tukey 的 Ninther 来选择枢轴，它保证对所有输入
    /// 都是线性运行时间。
    ///
    /// [`sort_unstable`]: slice::sort_unstable
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 当 `index >= len()` 时会 panic，所以在空切片上总是会 panic。
    ///
    /// 如果 `compare` 没有实现[全序][total order]，可能会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [-5i32, 4, 2, -3, 1];
    ///
    /// // Find the items `>=` to the median, the median itself, and the items `<=` to it, by using
    /// // a reversed comparator.
    /// let (before, median, after) = v.select_nth_unstable_by(2, |a, b| b.cmp(a));
    ///
    /// assert!(before == [4, 2] || before == [2, 4]);
    /// assert_eq!(median, &mut 1);
    /// assert!(after == [-3, -5] || after == [-5, -3]);
    ///
    /// // We are only guaranteed the slice will be one of the following, based on the way we sort
    /// // about the specified index.
    /// assert!(v == [2, 4, 1, -5, -3] ||
    ///         v == [2, 4, 1, -3, -5] ||
    ///         v == [4, 2, 1, -5, -3] ||
    ///         v == [4, 2, 1, -3, -5]);
    /// ```
    ///
    /// [ipnsort]: https://github.com/Voultapher/sort-research-rs/tree/main/ipnsort
    /// [total order]: https://en.wikipedia.org/wiki/Total_order
    #[stable(feature = "slice_select_nth_unstable", since = "1.49.0")]
    #[inline]
    pub fn select_nth_unstable_by<F>(
        &mut self,
        index: usize,
        mut compare: F,
    ) -> (&mut [T], &mut T, &mut [T])
    where
        F: FnMut(&T, &T) -> Ordering,
    {
        sort::select::partition_at_index(self, index, |a: &T, b: &T| compare(a, b) == Less)
    }

    /// 用一个键提取函数重新排列切片，使得 `index` 处的元素位于一个
    /// 符合排序顺序的位置。`index` 之前的所有元素的键都 `<=` `index` 处的键，
    /// 之后的所有元素的键都 `>=` 它。
    ///
    /// 这个重排是不稳定的（也就是说，任何和第 n 个元素相等的元素都可能
    /// 落到那个位置），是原地的（也就是说，不分配内存），并且运行时间为 *O*(*n*)。这个
    /// 函数在其他库中也叫作“第 k 个元素”（kth element）。
    ///
    /// 返回一个三元组，把重排后的切片分成三部分：
    ///
    /// * `index` 之前的未排序子切片，它的元素都满足 `f(x) <= f(self[index])`。
    ///
    /// * `index` 处的元素。
    ///
    /// * `index` 之后的未排序子切片，它的元素都满足 `f(x) >= f(self[index])`。
    ///
    /// # <a id="current-implementation"></a>当前的实现
    ///
    /// 目前的算法是一个 introselect 实现，它基于 Lukas Bergdoll 和 Orson Peters 提出的 [ipnsort]，
    /// 它也是 [`sort_unstable`] 的基础。后备算法是
    /// “中位数的中位数”，用 Tukey 的 Ninther 来选择枢轴，它保证对所有输入
    /// 都是线性运行时间。
    ///
    /// [`sort_unstable`]: slice::sort_unstable
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 当 `index >= len()` 时会 panic，这意味着它在空切片上总是会 panic。
    ///
    /// 如果 `K: Ord` 没有实现全序，可能会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [-5i32, 4, 1, -3, 2];
    ///
    /// // Find the items `<=` to the absolute median, the absolute median itself, and the items
    /// // `>=` to it.
    /// let (lesser, median, greater) = v.select_nth_unstable_by_key(2, |a| a.abs());
    ///
    /// assert!(lesser == [1, 2] || lesser == [2, 1]);
    /// assert_eq!(median, &mut -3);
    /// assert!(greater == [4, -5] || greater == [-5, 4]);
    ///
    /// // We are only guaranteed the slice will be one of the following, based on the way we sort
    /// // about the specified index.
    /// assert!(v == [1, 2, -3, 4, -5] ||
    ///         v == [1, 2, -3, -5, 4] ||
    ///         v == [2, 1, -3, 4, -5] ||
    ///         v == [2, 1, -3, -5, 4]);
    /// ```
    ///
    /// [ipnsort]: https://github.com/Voultapher/sort-research-rs/tree/main/ipnsort
    /// [total order]: https://en.wikipedia.org/wiki/Total_order
    #[stable(feature = "slice_select_nth_unstable", since = "1.49.0")]
    #[inline]
    pub fn select_nth_unstable_by_key<K, F>(
        &mut self,
        index: usize,
        mut f: F,
    ) -> (&mut [T], &mut T, &mut [T])
    where
        F: FnMut(&T) -> K,
        K: Ord,
    {
        sort::select::partition_at_index(self, index, |a: &T, b: &T| f(a).lt(&f(b)))
    }

    /// 把所有连续重复的元素移到切片的末尾，依据的是
    /// [`PartialEq`] trait 的实现。
    ///
    /// 返回两个切片。第一个不包含连续重复的元素。
    /// 第二个包含所有重复项，顺序未指定。
    ///
    /// 如果切片是有序的，返回的第一个切片不包含重复项。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(slice_partition_dedup)]
    ///
    /// let mut slice = [1, 2, 2, 3, 3, 2, 1, 1];
    ///
    /// let (dedup, duplicates) = slice.partition_dedup();
    ///
    /// assert_eq!(dedup, [1, 2, 3, 2, 1]);
    /// assert_eq!(duplicates, [2, 3, 1]);
    /// ```
    #[unstable(feature = "slice_partition_dedup", issue = "54279")]
    #[inline]
    pub fn partition_dedup(&mut self) -> (&mut [T], &mut [T])
    where
        T: PartialEq,
    {
        self.partition_dedup_by(|a, b| a == b)
    }

    /// 把连续元素中除第一个以外的元素都移到切片的末尾，这些元素
    /// 按照给定的谓词函数是“相等”的。
    ///
    /// 返回两个切片。第一个不包含连续重复的元素。
    /// 第二个包含所有重复项，顺序未指定。
    ///
    /// 谓词 `same_bucket(x, p)` 接收指向切片中两个元素的引用，
    /// 并且必须判断这两个元素是否相等。元素 `p` 在切片中出现在
    /// `x` *之前*（`[.., p, .., x, ..]`），所以 `same_bucket(x, p)`
    /// 接收它们的顺序是反的。
    ///
    /// 如果切片是有序的，返回的第一个切片不包含重复项。不过，对于更
    /// 复杂的谓词，顺序（升序还是降序）可能有影响。
    ///
    /// 传给 `same_bucket` 的两个引用都是可变的。
    /// 这让你可以通过修改 `p` 并返回 `true` 来合并第一个切片中的元素。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(slice_partition_dedup)]
    ///
    /// let mut slice = ["foo", "Foo", "BAZ", "Bar", "bar", "baz", "BAZ"];
    ///
    /// let (dedup, duplicates) = slice.partition_dedup_by(|x, p| x.eq_ignore_ascii_case(p));
    ///
    /// assert_eq!(dedup, ["foo", "BAZ", "Bar", "baz"]);
    /// assert_eq!(duplicates, ["bar", "Foo", "BAZ"]);
    /// ```
    #[unstable(feature = "slice_partition_dedup", issue = "54279")]
    #[inline]
    pub fn partition_dedup_by<F>(&mut self, mut same_bucket: F) -> (&mut [T], &mut [T])
    where
        F: FnMut(&mut T, &mut T) -> bool,
    {
        // Although we have a mutable reference to `self`, we cannot make
        // *arbitrary* changes. The `same_bucket` calls could panic, so we
        // must ensure that the slice is in a valid state at all times.
        //
        // The way that we handle this is by using swaps; we iterate
        // over all the elements, swapping as we go so that at the end
        // the elements we wish to keep are in the front, and those we
        // wish to reject are at the back. We can then split the slice.
        // This operation is still `O(n)`.
        //
        // Example: We start in this state, where `r` represents "next
        // read" and `w` represents "next_write".
        //
        //           r
        //     +---+---+---+---+---+---+
        //     | 0 | 1 | 1 | 2 | 3 | 3 |
        //     +---+---+---+---+---+---+
        //           w
        //
        // Comparing self[r] against self[w-1], this is not a duplicate, so
        // we swap self[r] and self[w] (no effect as r==w) and then increment both
        // r and w, leaving us with:
        //
        //               r
        //     +---+---+---+---+---+---+
        //     | 0 | 1 | 1 | 2 | 3 | 3 |
        //     +---+---+---+---+---+---+
        //               w
        //
        // Comparing self[r] against self[w-1], this value is a duplicate,
        // so we increment `r` but leave everything else unchanged:
        //
        //                   r
        //     +---+---+---+---+---+---+
        //     | 0 | 1 | 1 | 2 | 3 | 3 |
        //     +---+---+---+---+---+---+
        //               w
        //
        // Comparing self[r] against self[w-1], this is not a duplicate,
        // so swap self[r] and self[w] and advance r and w:
        //
        //                       r
        //     +---+---+---+---+---+---+
        //     | 0 | 1 | 2 | 1 | 3 | 3 |
        //     +---+---+---+---+---+---+
        //                   w
        //
        // Not a duplicate, repeat:
        //
        //                           r
        //     +---+---+---+---+---+---+
        //     | 0 | 1 | 2 | 3 | 1 | 3 |
        //     +---+---+---+---+---+---+
        //                       w
        //
        // Duplicate, advance r. End of slice. Split at w.

        let len = self.len();
        if len <= 1 {
            return (self, &mut []);
        }

        let ptr = self.as_mut_ptr();
        let mut next_read: usize = 1;
        let mut next_write: usize = 1;

        // SAFETY: the `while` condition guarantees `next_read` and `next_write`
        // are less than `len`, thus are inside `self`. `prev_ptr_write` points to
        // one element before `ptr_write`, but `next_write` starts at 1, so
        // `prev_ptr_write` is never less than 0 and is inside the slice.
        // This fulfills the requirements for dereferencing `ptr_read`, `prev_ptr_write`
        // and `ptr_write`, and for using `ptr.add(next_read)`, `ptr.add(next_write - 1)`
        // and `prev_ptr_write.offset(1)`.
        //
        // `next_write` is also incremented at most once per loop at most meaning
        // no element is skipped when it may need to be swapped.
        //
        // `ptr_read` and `prev_ptr_write` never point to the same element. This
        // is required for `&mut *ptr_read`, `&mut *prev_ptr_write` to be safe.
        // The explanation is simply that `next_read >= next_write` is always true,
        // thus `next_read > next_write - 1` is too.
        unsafe {
            // Avoid bounds checks by using raw pointers.
            while next_read < len {
                let ptr_read = ptr.add(next_read);
                let prev_ptr_write = ptr.add(next_write - 1);
                if !same_bucket(&mut *ptr_read, &mut *prev_ptr_write) {
                    if next_read != next_write {
                        let ptr_write = prev_ptr_write.add(1);
                        mem::swap(&mut *ptr_read, &mut *ptr_write);
                    }
                    next_write += 1;
                }
                next_read += 1;
            }
        }

        self.split_at_mut(next_write)
    }

    /// 把连续元素中除第一个以外的元素都移到切片的末尾，这些元素
    /// 解析出相同的键。
    ///
    /// 返回两个切片。第一个不包含连续重复的元素。
    /// 第二个包含所有重复项，顺序未指定。
    ///
    /// 如果切片是有序的，返回的第一个切片不包含重复项。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(slice_partition_dedup)]
    ///
    /// let mut slice = [10, 20, 21, 30, 30, 20, 11, 13];
    ///
    /// let (dedup, duplicates) = slice.partition_dedup_by_key(|i| *i / 10);
    ///
    /// assert_eq!(dedup, [10, 20, 30, 20, 11]);
    /// assert_eq!(duplicates, [21, 30, 13]);
    /// ```
    #[unstable(feature = "slice_partition_dedup", issue = "54279")]
    #[inline]
    pub fn partition_dedup_by_key<K, F>(&mut self, mut key: F) -> (&mut [T], &mut [T])
    where
        F: FnMut(&mut T) -> K,
        K: PartialEq,
    {
        self.partition_dedup_by(|a, b| key(a) == key(b))
    }

    /// 原地旋转这个切片，使得切片的前 `mid` 个
    /// 元素移到末尾，而最后 `self.len() - mid` 个元素移到
    /// 开头。
    ///
    /// 调用 `rotate_left` 之后，原来在下标 `mid` 处的元素
    /// 会成为切片的第一个元素。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `mid` 大于切片的长度，这个函数就会 panic。
    /// 注意，`mid == self.len()` _不会_ panic，而是一次
    /// 什么都不做的旋转。
    ///
    /// # <a id="complexity"></a>复杂度
    ///
    /// 花费线性时间（相对于 `self.len()`）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut a = ['a', 'b', 'c', 'd', 'e', 'f'];
    /// a.rotate_left(2);
    /// assert_eq!(a, ['c', 'd', 'e', 'f', 'a', 'b']);
    /// ```
    ///
    /// 旋转一个子切片：
    ///
    /// ```
    /// let mut a = ['a', 'b', 'c', 'd', 'e', 'f'];
    /// a[1..5].rotate_left(1);
    /// assert_eq!(a, ['a', 'c', 'd', 'e', 'b', 'f']);
    /// ```
    #[stable(feature = "slice_rotate", since = "1.26.0")]
    #[rustc_const_stable(feature = "const_slice_rotate", since = "1.92.0")]
    pub const fn rotate_left(&mut self, mid: usize) {
        assert!(mid <= self.len());
        let k = self.len() - mid;
        let p = self.as_mut_ptr();

        // SAFETY: The range `[p.add(mid) - mid, p.add(mid) + k)` is trivially
        // valid for reading and writing, as required by `ptr_rotate`.
        unsafe {
            rotate::ptr_rotate(mid, p.add(mid), k);
        }
    }

    /// 原地旋转这个切片，使得切片的前 `self.len() - k` 个
    /// 元素移到末尾，而最后 `k` 个元素移
    /// 到开头。
    ///
    /// 调用 `rotate_right` 之后，原来在下标
    /// `self.len() - k` 处的元素会成为切片的第一个元素。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `k` 大于切片的长度，
    /// 这个函数就会 panic。注意，`k == self.len()` _不会_ panic，而是一次
    /// 什么都不做的旋转。
    ///
    /// # <a id="complexity"></a>复杂度
    ///
    /// 花费线性时间（相对于 `self.len()`）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut a = ['a', 'b', 'c', 'd', 'e', 'f'];
    /// a.rotate_right(2);
    /// assert_eq!(a, ['e', 'f', 'a', 'b', 'c', 'd']);
    /// ```
    ///
    /// 旋转一个子切片：
    ///
    /// ```
    /// let mut a = ['a', 'b', 'c', 'd', 'e', 'f'];
    /// a[1..5].rotate_right(1);
    /// assert_eq!(a, ['a', 'e', 'b', 'c', 'd', 'f']);
    /// ```
    #[stable(feature = "slice_rotate", since = "1.26.0")]
    #[rustc_const_stable(feature = "const_slice_rotate", since = "1.92.0")]
    pub const fn rotate_right(&mut self, k: usize) {
        assert!(k <= self.len());
        let mid = self.len() - k;
        let p = self.as_mut_ptr();

        // SAFETY: The range `[p.add(mid) - mid, p.add(mid) + k)` is trivially
        // valid for reading and writing, as required by `ptr_rotate`.
        unsafe {
            rotate::ptr_rotate(mid, p.add(mid), k);
        }
    }

    /// 把这个切片的元素向左移动 `N` 位，返回从前面
    /// “掉下来”的那些元素，并把 `inserted` 放到末尾。
    ///
    /// 等价地，你可以想象成把 `self` 和 `inserted` 拼接成一个
    /// 长序列，然后返回最左边的 `N` 项，其余的放回 `self`：
    ///
    /// ```text
    ///           self (before)    inserted
    ///           vvvvvvvvvvvvvvv  vvv
    ///           [1, 2, 3, 4, 5]  [9]
    ///        ↙   ↙  ↙  ↙  ↙   ↙
    ///      [1]  [2, 3, 4, 5, 9]
    ///      ^^^  ^^^^^^^^^^^^^^^
    /// returned  self (after)
    /// ```
    ///
    /// 另请参阅 [`Self::shift_right`]，并比较 [`Self::rotate_left`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(slice_shift)]
    ///
    /// // Same as the diagram above
    /// let mut a = [1, 2, 3, 4, 5];
    /// let inserted = [9];
    /// let returned = a.shift_left(inserted);
    /// assert_eq!(returned, [1]);
    /// assert_eq!(a, [2, 3, 4, 5, 9]);
    ///
    /// // You can shift multiple items at a time
    /// let mut a = *b"Hello world";
    /// assert_eq!(a.shift_left(*b" peace"), *b"Hello ");
    /// assert_eq!(a, *b"world peace");
    ///
    /// // The name comes from this operation's similarity to bitshifts
    /// let mut a: u8 = 0b10010110;
    /// a <<= 3;
    /// assert_eq!(a, 0b10110000_u8);
    /// let mut a: [_; 8] = [1, 0, 0, 1, 0, 1, 1, 0];
    /// a.shift_left([0; 3]);
    /// assert_eq!(a, [1, 0, 1, 1, 0, 0, 0, 0]);
    ///
    /// // Remember you can sub-slice to affect less that the whole slice.
    /// // For example, this is similar to `.remove(1)` + `.insert(4, 'Z')`
    /// let mut a = ['a', 'b', 'c', 'd', 'e', 'f'];
    /// assert_eq!(a[1..=4].shift_left(['Z']), ['b']);
    /// assert_eq!(a, ['a', 'c', 'd', 'e', 'Z', 'f']);
    ///
    /// // If the size matches it's equivalent to `mem::replace`
    /// let mut a = [1, 2, 3];
    /// assert_eq!(a.shift_left([7, 8, 9]), [1, 2, 3]);
    /// assert_eq!(a, [7, 8, 9]);
    ///
    /// // Some of the "inserted" elements end up returned if the slice is too short
    /// let mut a = [];
    /// assert_eq!(a.shift_left([1, 2, 3]), [1, 2, 3]);
    /// let mut a = [9];
    /// assert_eq!(a.shift_left([1, 2, 3]), [9, 1, 2]);
    /// assert_eq!(a, [3]);
    /// ```
    #[unstable(feature = "slice_shift", issue = "151772")]
    pub const fn shift_left<const N: usize>(&mut self, inserted: [T; N]) -> [T; N] {
        if let Some(shift) = self.len().checked_sub(N) {
            // SAFETY: Having just checked that the inserted/returned arrays are
            // shorter than (or the same length as) the slice:
            // 1. The read for the items to return is in-bounds
            // 2. We can `memmove` the slice over to cover the items we're returning
            //    to ensure those aren't double-dropped
            // 3. Then we write (in-bounds for the same reason as the read) the
            //    inserted items atop the items of the slice that we just duplicated
            //
            // And none of this can panic, so there's no risk of intermediate unwinds.
            unsafe {
                let ptr = self.as_mut_ptr();
                let returned = ptr.cast_array::<N>().read();
                ptr.copy_from(ptr.add(N), shift);
                ptr.add(shift).cast_array::<N>().write(inserted);
                returned
            }
        } else {
            // SAFETY: Having checked that the slice is strictly shorter than the
            // inserted/returned arrays, it means we'll be copying the whole slice
            // into the returned array, but that's not enough on its own.  We also
            // need to copy some of the inserted array into the returned array,
            // with the rest going into the slice.  Because `&mut` is exclusive
            // and we own both `inserted` and `returned`, they're all disjoint
            // allocations from each other as we can use `nonoverlapping` copies.
            //
            // We avoid double-frees by `ManuallyDrop`ing the inserted items,
            // since we always copy them to other locations that will drop them
            // instead.  Plus nothing in here can panic -- it's just memcpy three
            // times -- so there's no intermediate unwinds to worry about.
            unsafe {
                let len = self.len();
                let slice = self.as_mut_ptr();
                let inserted = mem::ManuallyDrop::new(inserted);
                let inserted = (&raw const inserted).cast::<T>();

                let mut returned = MaybeUninit::<[T; N]>::uninit();
                let ptr = returned.as_mut_ptr().cast::<T>();
                ptr.copy_from_nonoverlapping(slice, len);
                ptr.add(len).copy_from_nonoverlapping(inserted, N - len);
                slice.copy_from_nonoverlapping(inserted.add(N - len), len);
                returned.assume_init()
            }
        }
    }

    /// 把这个切片的元素向右移动 `N` 位，返回从后面
    /// “掉下来”的那些元素，并把 `inserted` 放到开头。
    ///
    /// 等价地，你可以想象成把 `inserted` 和 `self` 拼接成一个
    /// 长序列，然后返回最右边的 `N` 项，其余的放回 `self`：
    ///
    /// ```text
    /// inserted  self (before)
    ///      vvv  vvvvvvvvvvvvvvv
    ///      [0]  [5, 6, 7, 8, 9]
    ///        ↘   ↘  ↘  ↘  ↘   ↘
    ///           [0, 5, 6, 7, 8]  [9]
    ///           ^^^^^^^^^^^^^^^  ^^^
    ///           self (after)     returned
    /// ```
    ///
    /// 另请参阅 [`Self::shift_left`]，并比较 [`Self::rotate_right`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(slice_shift)]
    ///
    /// // Same as the diagram above
    /// let mut a = [5, 6, 7, 8, 9];
    /// let inserted = [0];
    /// let returned = a.shift_right(inserted);
    /// assert_eq!(returned, [9]);
    /// assert_eq!(a, [0, 5, 6, 7, 8]);
    ///
    /// // The name comes from this operation's similarity to bitshifts
    /// let mut a: u8 = 0b10010110;
    /// a >>= 3;
    /// assert_eq!(a, 0b00010010_u8);
    /// let mut a: [_; 8] = [1, 0, 0, 1, 0, 1, 1, 0];
    /// a.shift_right([0; 3]);
    /// assert_eq!(a, [0, 0, 0, 1, 0, 0, 1, 0]);
    ///
    /// // Remember you can sub-slice to affect less that the whole slice.
    /// // For example, this is similar to `.remove(4)` + `.insert(1, 'Z')`
    /// let mut a = ['a', 'b', 'c', 'd', 'e', 'f'];
    /// assert_eq!(a[1..=4].shift_right(['Z']), ['e']);
    /// assert_eq!(a, ['a', 'Z', 'b', 'c', 'd', 'f']);
    ///
    /// // If the size matches it's equivalent to `mem::replace`
    /// let mut a = [1, 2, 3];
    /// assert_eq!(a.shift_right([7, 8, 9]), [1, 2, 3]);
    /// assert_eq!(a, [7, 8, 9]);
    ///
    /// // Some of the "inserted" elements end up returned if the slice is too short
    /// let mut a = [];
    /// assert_eq!(a.shift_right([1, 2, 3]), [1, 2, 3]);
    /// let mut a = [9];
    /// assert_eq!(a.shift_right([1, 2, 3]), [2, 3, 9]);
    /// assert_eq!(a, [1]);
    /// ```
    #[unstable(feature = "slice_shift", issue = "151772")]
    pub const fn shift_right<const N: usize>(&mut self, inserted: [T; N]) -> [T; N] {
        if let Some(shift) = self.len().checked_sub(N) {
            // SAFETY: Having just checked that the inserted/returned arrays are
            // shorter than (or the same length as) the slice:
            // 1. The read for the items to return is in-bounds
            // 2. We can `memmove` the slice over to cover the items we're returning
            //    to ensure those aren't double-dropped
            // 3. Then we write (in-bounds for the same reason as the read) the
            //    inserted items atop the items of the slice that we just duplicated
            //
            // And none of this can panic, so there's no risk of intermediate unwinds.
            unsafe {
                let ptr = self.as_mut_ptr();
                let returned = ptr.add(shift).cast_array::<N>().read();
                ptr.add(N).copy_from(ptr, shift);
                ptr.cast_array::<N>().write(inserted);
                returned
            }
        } else {
            // SAFETY: Having checked that the slice is strictly shorter than the
            // inserted/returned arrays, it means we'll be copying the whole slice
            // into the returned array, but that's not enough on its own.  We also
            // need to copy some of the inserted array into the returned array,
            // with the rest going into the slice.  Because `&mut` is exclusive
            // and we own both `inserted` and `returned`, they're all disjoint
            // allocations from each other as we can use `nonoverlapping` copies.
            //
            // We avoid double-frees by `ManuallyDrop`ing the inserted items,
            // since we always copy them to other locations that will drop them
            // instead.  Plus nothing in here can panic -- it's just memcpy three
            // times -- so there's no intermediate unwinds to worry about.
            unsafe {
                let len = self.len();
                let slice = self.as_mut_ptr();
                let inserted = mem::ManuallyDrop::new(inserted);
                let inserted = (&raw const inserted).cast::<T>();

                let mut returned = MaybeUninit::<[T; N]>::uninit();
                let ptr = returned.as_mut_ptr().cast::<T>();
                ptr.add(N - len).copy_from_nonoverlapping(slice, len);
                ptr.copy_from_nonoverlapping(inserted.add(len), N - len);
                slice.copy_from_nonoverlapping(inserted, len);
                returned.assume_init()
            }
        }
    }

    /// 通过克隆 `value` 来用元素填满 `self`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut buf = vec![0; 10];
    /// buf.fill(1);
    /// assert_eq!(buf, vec![1; 10]);
    /// ```
    #[doc(alias = "memset")]
    #[stable(feature = "slice_fill", since = "1.50.0")]
    pub fn fill(&mut self, value: T)
    where
        T: Clone,
    {
        specialize::SpecFill::spec_fill(self, value);
    }

    /// 用反复调用一个闭包返回的元素填满 `self`。
    ///
    /// 这个方法使用一个闭包来创建新值。如果你更想
    /// [`Clone`] 一个给定的值，请使用 [`fill`]。如果你想使用 [`Default`]
    /// trait 来生成值，可以把 [`Default::default`] 作为
    /// 参数传入。
    ///
    /// [`fill`]: slice::fill
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut buf = vec![1; 10];
    /// buf.fill_with(Default::default);
    /// assert_eq!(buf, vec![0; 10]);
    /// ```
    #[stable(feature = "slice_fill_with", since = "1.51.0")]
    pub fn fill_with<F>(&mut self, mut f: F)
    where
        F: FnMut() -> T,
    {
        for el in self {
            *el = f();
        }
    }

    /// 把 `src` 中的元素复制到 `self` 里。
    ///
    /// `src` 的长度必须和 `self` 相同。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个切片的长度不同，这个函数就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 从一个切片克隆两个元素到另一个切片：
    ///
    /// ```
    /// let src = [1, 2, 3, 4];
    /// let mut dst = [0, 0];
    ///
    /// // Because the slices have to be the same length,
    /// // we slice the source slice from four elements
    /// // to two. It will panic if we don't do this.
    /// dst.clone_from_slice(&src[2..]);
    ///
    /// assert_eq!(src, [1, 2, 3, 4]);
    /// assert_eq!(dst, [3, 4]);
    /// ```
    ///
    /// Rust 强制规定，在某个特定作用域内，对某一份数据
    /// 只能存在一个可变引用，且不能同时存在不可变引用。因此，试着
    /// 对同一个切片使用 `clone_from_slice` 会导致
    /// 编译失败：
    ///
    /// ```compile_fail
    /// let mut slice = [1, 2, 3, 4, 5];
    ///
    /// slice[..2].clone_from_slice(&slice[3..]); // compile fail!
    /// ```
    ///
    /// 要解决这个问题，我们可以用 [`split_at_mut`] 从一个切片里创建两个不同的
    /// 子切片：
    ///
    /// ```
    /// let mut slice = [1, 2, 3, 4, 5];
    ///
    /// {
    ///     let (left, right) = slice.split_at_mut(2);
    ///     left.clone_from_slice(&right[1..]);
    /// }
    ///
    /// assert_eq!(slice, [4, 5, 3, 4, 5]);
    /// ```
    ///
    /// [`copy_from_slice`]: slice::copy_from_slice
    /// [`split_at_mut`]: slice::split_at_mut
    #[stable(feature = "clone_from_slice", since = "1.7.0")]
    #[track_caller]
    #[rustc_const_unstable(feature = "const_clone", issue = "142757")]
    pub const fn clone_from_slice(&mut self, src: &[T])
    where
        T: [const] Clone + [const] Destruct,
    {
        self.spec_clone_from(src);
    }

    /// 用 memcpy 把 `src` 中的所有元素复制到 `self` 里。
    ///
    /// `src` 的长度必须和 `self` 相同。
    ///
    /// 如果 `T` 没有实现 `Copy`，请使用 [`clone_from_slice`]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个切片的长度不同，这个函数就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 从一个切片复制两个元素到另一个切片：
    ///
    /// ```
    /// let src = [1, 2, 3, 4];
    /// let mut dst = [0, 0];
    ///
    /// // Because the slices have to be the same length,
    /// // we slice the source slice from four elements
    /// // to two. It will panic if we don't do this.
    /// dst.copy_from_slice(&src[2..]);
    ///
    /// assert_eq!(src, [1, 2, 3, 4]);
    /// assert_eq!(dst, [3, 4]);
    /// ```
    ///
    /// Rust 强制规定，在某个特定作用域内，对某一份数据
    /// 只能存在一个可变引用，且不能同时存在不可变引用。因此，试着
    /// 对同一个切片使用 `copy_from_slice` 会导致
    /// 编译失败：
    ///
    /// ```compile_fail
    /// let mut slice = [1, 2, 3, 4, 5];
    ///
    /// slice[..2].copy_from_slice(&slice[3..]); // compile fail!
    /// ```
    ///
    /// 要解决这个问题，我们可以用 [`split_at_mut`] 从一个切片里创建两个不同的
    /// 子切片：
    ///
    /// ```
    /// let mut slice = [1, 2, 3, 4, 5];
    ///
    /// {
    ///     let (left, right) = slice.split_at_mut(2);
    ///     left.copy_from_slice(&right[1..]);
    /// }
    ///
    /// assert_eq!(slice, [4, 5, 3, 4, 5]);
    /// ```
    ///
    /// [`clone_from_slice`]: slice::clone_from_slice
    /// [`split_at_mut`]: slice::split_at_mut
    #[doc(alias = "memcpy")]
    #[inline]
    #[stable(feature = "copy_from_slice", since = "1.9.0")]
    #[rustc_const_stable(feature = "const_copy_from_slice", since = "1.87.0")]
    #[track_caller]
    pub const fn copy_from_slice(&mut self, src: &[T])
    where
        T: Copy,
    {
        // SAFETY: `T` implements `Copy`.
        unsafe { copy_from_slice_impl(self, src) }
    }

    /// 把这个切片的一部分中的元素复制到它自身的另一部分，
    /// 使用 memmove。
    ///
    /// `src` 是 `self` 中要复制的来源范围。`dest` 是要复制到的
    /// 目标范围的起始下标，这个范围在 `self` 中，长度
    /// 和 `src` 相同。两个范围可以重叠。两个范围的末端
    /// 都必须小于或等于 `self.len()`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果任何一个范围超出了切片的末尾，
    /// 或者 `src` 的末端在它的起点之前，这个函数就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 在一个切片内部复制四个字节：
    ///
    /// ```
    /// let mut bytes = *b"Hello, World!";
    ///
    /// bytes.copy_within(1..5, 8);
    ///
    /// assert_eq!(&bytes, b"Hello, Wello!");
    /// ```
    #[inline]
    #[stable(feature = "copy_within", since = "1.37.0")]
    #[track_caller]
    pub fn copy_within<R: RangeBounds<usize>>(&mut self, src: R, dest: usize)
    where
        T: Copy,
    {
        let Range { start: src_start, end: src_end } = slice::range(src, ..self.len());
        let count = src_end - src_start;
        assert!(dest <= self.len() - count, "dest is out of bounds");
        // SAFETY: the conditions for `ptr::copy` have all been checked above,
        // as have those for `ptr::add`.
        unsafe {
            // Derive both `src_ptr` and `dest_ptr` from the same loan
            let ptr = self.as_mut_ptr();
            let src_ptr = ptr.add(src_start);
            let dest_ptr = ptr.add(dest);
            ptr::copy(src_ptr, dest_ptr, count);
        }
    }

    /// 把 `self` 中的所有元素和 `other` 中的交换。
    ///
    /// `other` 的长度必须和 `self` 相同。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个切片的长度不同，这个函数就会 panic。
    ///
    /// # <a id="example"></a>示例
    ///
    /// 跨切片交换两个元素：
    ///
    /// ```
    /// let mut slice1 = [0, 0];
    /// let mut slice2 = [1, 2, 3, 4];
    ///
    /// slice1.swap_with_slice(&mut slice2[2..]);
    ///
    /// assert_eq!(slice1, [3, 4]);
    /// assert_eq!(slice2, [1, 2, 0, 0]);
    /// ```
    ///
    /// Rust 强制规定，在某个特定作用域内，对某一份数据
    /// 只能存在一个可变引用。因此，
    /// 试着对单个切片使用 `swap_with_slice` 会导致
    /// 编译失败：
    ///
    /// ```compile_fail
    /// let mut slice = [1, 2, 3, 4, 5];
    /// slice[..2].swap_with_slice(&mut slice[3..]); // compile fail!
    /// ```
    ///
    /// 要解决这个问题，我们可以用 [`split_at_mut`] 从一个切片里创建两个不同的
    /// 可变子切片：
    ///
    /// ```
    /// let mut slice = [1, 2, 3, 4, 5];
    ///
    /// {
    ///     let (left, right) = slice.split_at_mut(2);
    ///     left.swap_with_slice(&mut right[1..]);
    /// }
    ///
    /// assert_eq!(slice, [4, 5, 3, 1, 2]);
    /// ```
    ///
    /// [`split_at_mut`]: slice::split_at_mut
    #[stable(feature = "swap_with_slice", since = "1.27.0")]
    #[rustc_const_unstable(feature = "const_swap_with_slice", issue = "142204")]
    #[track_caller]
    pub const fn swap_with_slice(&mut self, other: &mut [T]) {
        assert!(self.len() == other.len(), "destination and source slices have different lengths");
        // SAFETY: `self` is valid for `self.len()` elements by definition, and `src` was
        // checked to have the same length. The slices cannot overlap because
        // mutable references are exclusive.
        unsafe {
            ptr::swap_nonoverlapping(self.as_mut_ptr(), other.as_mut_ptr(), self.len());
        }
    }

    /// 用来为 `align_to{,_mut}` 计算中间切片和尾部切片长度的函数。
    fn align_to_offsets<U>(&self) -> (usize, usize) {
        // What we gonna do about `rest` is figure out what multiple of `U`s we can put in a
        // lowest number of `T`s. And how many `T`s we need for each such "multiple".
        //
        // Consider for example T=u8 U=u16. Then we can put 1 U in 2 Ts. Simple. Now, consider
        // for example a case where size_of::<T> = 16, size_of::<U> = 24. We can put 2 Us in
        // place of every 3 Ts in the `rest` slice. A bit more complicated.
        //
        // Formula to calculate this is:
        //
        // Us = lcm(size_of::<T>, size_of::<U>) / size_of::<U>
        // Ts = lcm(size_of::<T>, size_of::<U>) / size_of::<T>
        //
        // Expanded and simplified:
        //
        // Us = size_of::<T> / gcd(size_of::<T>, size_of::<U>)
        // Ts = size_of::<U> / gcd(size_of::<T>, size_of::<U>)
        //
        // Luckily since all this is constant-evaluated... performance here matters not!
        const fn gcd(a: usize, b: usize) -> usize {
            if b == 0 { a } else { gcd(b, a % b) }
        }

        // Explicitly wrap the function call in a const block so it gets
        // constant-evaluated even in debug mode.
        let gcd: usize = const { gcd(size_of::<T>(), size_of::<U>()) };
        let ts: usize = size_of::<U>() / gcd;
        let us: usize = size_of::<T>() / gcd;

        // Armed with this knowledge, we can find how many `U`s we can fit!
        let us_len = self.len() / ts * us;
        // And how many `T`s will be in the trailing slice!
        let ts_len = self.len() % ts;
        (us_len, ts_len)
    }

    /// 把这个切片 transmute 成另一个类型的切片，并确保类型的
    /// 对齐得到保持。
    ///
    /// 这个方法把这个切片切成三个不同的切片：前缀、正确对齐的
    /// 新类型的中间切片，以及后缀切片。在给定的对齐约束和
    /// 元素大小下，中间部分会尽可能大。
    ///
    /// 当输入元素 `T` 或输出元素 `U` 是
    /// 零大小时，这个方法没有任何意义，它会原样返回原来的切片，不切分任何东西。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 对于返回的中间切片里的元素，这个方法本质上就是一次 `transmute`，
    /// 所以所有和 `transmute::<T, U>` 有关的常见注意事项在这里也同样适用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// unsafe {
    ///     let bytes: [u8; 7] = [1, 2, 3, 4, 5, 6, 7];
    ///     let (prefix, shorts, suffix) = bytes.align_to::<u16>();
    ///     // less_efficient_algorithm_for_bytes(prefix);
    ///     // more_efficient_algorithm_for_aligned_shorts(shorts);
    ///     // less_efficient_algorithm_for_bytes(suffix);
    /// }
    /// ```
    #[stable(feature = "slice_align_to", since = "1.30.0")]
    #[must_use]
    pub unsafe fn align_to<U>(&self) -> (&[T], &[U], &[T]) {
        // Note that most of this function will be constant-evaluated,
        if U::IS_ZST || T::IS_ZST {
            // handle ZSTs specially, which is – don't handle them at all.
            return (self, &[], &[]);
        }

        // First, find at what point do we split between the first and 2nd slice. Easy with
        // ptr.align_offset.
        let ptr = self.as_ptr();
        // SAFETY: See the `align_to_mut` method for the detailed safety comment.
        let offset = unsafe { crate::ptr::align_offset(ptr, align_of::<U>()) };
        if offset > self.len() {
            (self, &[], &[])
        } else {
            let (left, rest) = self.split_at(offset);
            let (us_len, ts_len) = rest.align_to_offsets::<U>();
            // Inform Miri that we want to consider the "middle" pointer to be suitably aligned.
            #[cfg(miri)]
            crate::intrinsics::miri_promise_symbolic_alignment(
                rest.as_ptr().cast(),
                align_of::<U>(),
            );
            // SAFETY: now `rest` is definitely aligned, so `from_raw_parts` below is okay,
            // since the caller guarantees that we can transmute `T` to `U` safely.
            unsafe {
                (
                    left,
                    from_raw_parts(rest.as_ptr() as *const U, us_len),
                    from_raw_parts(rest.as_ptr().add(rest.len() - ts_len), ts_len),
                )
            }
        }
    }

    /// 把这个可变切片 transmute 成另一个类型的可变切片，并确保类型的
    /// 对齐得到保持。
    ///
    /// 这个方法把这个切片切成三个不同的切片：前缀、正确对齐的
    /// 新类型的中间切片，以及后缀切片。在给定的对齐约束和
    /// 元素大小下，中间部分会尽可能大。
    ///
    /// 当输入元素 `T` 或输出元素 `U` 是
    /// 零大小时，这个方法没有任何意义，它会原样返回原来的切片，不切分任何东西。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 对于返回的中间切片里的元素，这个方法本质上就是一次 `transmute`，
    /// 所以所有和 `transmute::<T, U>` 有关的常见注意事项在这里也同样适用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// unsafe {
    ///     let mut bytes: [u8; 7] = [1, 2, 3, 4, 5, 6, 7];
    ///     let (prefix, shorts, suffix) = bytes.align_to_mut::<u16>();
    ///     // less_efficient_algorithm_for_bytes(prefix);
    ///     // more_efficient_algorithm_for_aligned_shorts(shorts);
    ///     // less_efficient_algorithm_for_bytes(suffix);
    /// }
    /// ```
    #[stable(feature = "slice_align_to", since = "1.30.0")]
    #[must_use]
    pub unsafe fn align_to_mut<U>(&mut self) -> (&mut [T], &mut [U], &mut [T]) {
        // Note that most of this function will be constant-evaluated,
        if U::IS_ZST || T::IS_ZST {
            // handle ZSTs specially, which is – don't handle them at all.
            return (self, &mut [], &mut []);
        }

        // First, find at what point do we split between the first and 2nd slice. Easy with
        // ptr.align_offset.
        let ptr = self.as_ptr();
        // SAFETY: Here we are ensuring we will use aligned pointers for U for the
        // rest of the method. This is done by passing a pointer to &[T] with an
        // alignment targeted for U.
        // `crate::ptr::align_offset` is called with a correctly aligned and
        // valid pointer `ptr` (it comes from a reference to `self`) and with
        // a size that is a power of two (since it comes from the alignment for U),
        // satisfying its safety constraints.
        let offset = unsafe { crate::ptr::align_offset(ptr, align_of::<U>()) };
        if offset > self.len() {
            (self, &mut [], &mut [])
        } else {
            let (left, rest) = self.split_at_mut(offset);
            let (us_len, ts_len) = rest.align_to_offsets::<U>();
            let rest_len = rest.len();
            let mut_ptr = rest.as_mut_ptr();
            // Inform Miri that we want to consider the "middle" pointer to be suitably aligned.
            #[cfg(miri)]
            crate::intrinsics::miri_promise_symbolic_alignment(
                mut_ptr.cast() as *const (),
                align_of::<U>(),
            );
            // We can't use `rest` again after this, that would invalidate its alias `mut_ptr`!
            // SAFETY: see comments for `align_to`.
            unsafe {
                (
                    left,
                    from_raw_parts_mut(mut_ptr as *mut U, us_len),
                    from_raw_parts_mut(mut_ptr.add(rest_len - ts_len), ts_len),
                )
            }
        }
    }

    /// 把一个切片分成一个前缀、一个由对齐的 SIMD 类型组成的中间部分，和一个后缀。
    ///
    /// 这是对 [`slice::align_to`] 的安全包装，所以继承了那个方法的
    /// 同样的保证。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 SIMD 类型的大小不等于
    /// 标量大小的 `LANES` 倍，这就会 panic。
    ///
    /// 在写这段话的时候，`Simd<T, LANES>` 上的 trait 限制
    /// 让这种情况永远不会发生，因为只支持 2 的幂次个通道（lane）。
    /// 有可能在未来，这些限制会
    /// 以某种方式被放宽，使得有可能看到这个
    /// 方法因为像 `LANES == 3` 这样的情况而 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(portable_simd)]
    /// use core::simd::prelude::*;
    ///
    /// let short = &[1, 2, 3];
    /// let (prefix, middle, suffix) = short.as_simd::<4>();
    /// assert_eq!(middle, []); // Not enough elements for anything in the middle
    ///
    /// // They might be split in any possible way between prefix and suffix
    /// let it = prefix.iter().chain(suffix).copied();
    /// assert_eq!(it.collect::<Vec<_>>(), vec![1, 2, 3]);
    ///
    /// fn basic_simd_sum(x: &[f32]) -> f32 {
    ///     use std::ops::Add;
    ///     let (prefix, middle, suffix) = x.as_simd();
    ///     let sums = f32x4::from_array([
    ///         prefix.iter().copied().sum(),
    ///         0.0,
    ///         0.0,
    ///         suffix.iter().copied().sum(),
    ///     ]);
    ///     let sums = middle.iter().copied().fold(sums, f32x4::add);
    ///     sums.reduce_sum()
    /// }
    ///
    /// let numbers: Vec<f32> = (1..101).map(|x| x as _).collect();
    /// assert_eq!(basic_simd_sum(&numbers[1..99]), 4949.0);
    /// ```
    #[unstable(feature = "portable_simd", issue = "86656")]
    #[must_use]
    pub fn as_simd<const LANES: usize>(&self) -> (&[T], &[Simd<T, LANES>], &[T])
    where
        Simd<T, LANES>: AsRef<[T; LANES]>,
        T: simd::SimdElement,
    {
        // These are expected to always match, as vector types are laid out like
        // arrays per <https://llvm.org/docs/LangRef.html#vector-type>, but we
        // might as well double-check since it'll optimize away anyhow.
        assert_eq!(size_of::<Simd<T, LANES>>(), size_of::<[T; LANES]>());

        // SAFETY: The simd types have the same layout as arrays, just with
        // potentially-higher alignment, so the de-facto transmutes are sound.
        unsafe { self.align_to() }
    }

    /// 把一个可变切片分成一个可变前缀、一个由对齐的 SIMD 类型组成的中间部分，
    /// 和一个可变后缀。
    ///
    /// 这是对 [`slice::align_to_mut`] 的安全包装，所以继承了那个方法的
    /// 同样的保证。
    ///
    /// 这是 [`slice::as_simd`] 的可变版本；示例请参阅它。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 SIMD 类型的大小不等于
    /// 标量大小的 `LANES` 倍，这就会 panic。
    ///
    /// 在写这段话的时候，`Simd<T, LANES>` 上的 trait 限制
    /// 让这种情况永远不会发生，因为只支持 2 的幂次个通道（lane）。
    /// 有可能在未来，这些限制会
    /// 以某种方式被放宽，使得有可能看到这个
    /// 方法因为像 `LANES == 3` 这样的情况而 panic。
    #[unstable(feature = "portable_simd", issue = "86656")]
    #[must_use]
    pub fn as_simd_mut<const LANES: usize>(&mut self) -> (&mut [T], &mut [Simd<T, LANES>], &mut [T])
    where
        Simd<T, LANES>: AsMut<[T; LANES]>,
        T: simd::SimdElement,
    {
        // These are expected to always match, as vector types are laid out like
        // arrays per <https://llvm.org/docs/LangRef.html#vector-type>, but we
        // might as well double-check since it'll optimize away anyhow.
        assert_eq!(size_of::<Simd<T, LANES>>(), size_of::<[T; LANES]>());

        // SAFETY: The simd types have the same layout as arrays, just with
        // potentially-higher alignment, so the de-facto transmutes are sound.
        unsafe { self.align_to_mut() }
    }

    /// 检查这个切片的元素是否已经有序。
    ///
    /// 也就是说，对于每个元素 `a` 和它后面的元素 `b`，必须满足 `a <= b`。如果
    /// 这个切片恰好产出零个或一个元素，就返回 `true`。
    ///
    /// 注意，如果 `Self::Item` 只实现了 `PartialOrd` 而没有实现 `Ord`，上面的定义
    /// 意味着如果有任何两个连续的项不能比较，这个函数就返回 `false`；
    /// 这里的“不能比较”是指它们既不小于也不大于对方。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let empty: [i32; 0] = [];
    ///
    /// assert!([1, 2, 2, 9].is_sorted());
    /// assert!(![1, 3, 2, 4].is_sorted());
    /// assert!([0].is_sorted());
    /// assert!(empty.is_sorted());
    /// assert!(![0.0, 1.0, f32::NAN].is_sorted());
    /// ```
    #[inline]
    #[stable(feature = "is_sorted", since = "1.82.0")]
    #[must_use]
    pub fn is_sorted(&self) -> bool
    where
        T: PartialOrd,
    {
        // This odd number works the best. 32 + 1 extra due to overlapping chunk boundaries.
        const CHUNK_SIZE: usize = 33;
        if self.len() < CHUNK_SIZE {
            return self.windows(2).all(|w| w[0] <= w[1]);
        }
        let mut i = 0;
        // Check in chunks for autovectorization.
        while i < self.len() - CHUNK_SIZE {
            let chunk = &self[i..i + CHUNK_SIZE];
            if !chunk.windows(2).fold(true, |acc, w| acc & (w[0] <= w[1])) {
                return false;
            }
            // We need to ensure that chunk boundaries are also sorted.
            // Overlap the next chunk with the last element of our last chunk.
            i += CHUNK_SIZE - 1;
        }
        self[i..].windows(2).all(|w| w[0] <= w[1])
    }

    /// 用给定的比较函数检查这个切片的元素是否已经有序。
    ///
    /// 这个函数不使用 `PartialOrd::partial_cmp`，而是使用给定的 `compare`
    /// 函数来判断两个元素是否应被视为处于有序状态。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert!([1, 2, 2, 9].is_sorted_by(|a, b| a <= b));
    /// assert!(![1, 2, 2, 9].is_sorted_by(|a, b| a < b));
    ///
    /// assert!([0].is_sorted_by(|a, b| true));
    /// assert!([0].is_sorted_by(|a, b| false));
    ///
    /// let empty: [i32; 0] = [];
    /// assert!(empty.is_sorted_by(|a, b| false));
    /// assert!(empty.is_sorted_by(|a, b| true));
    /// ```
    #[stable(feature = "is_sorted", since = "1.82.0")]
    #[must_use]
    pub fn is_sorted_by<'a, F>(&'a self, mut compare: F) -> bool
    where
        F: FnMut(&'a T, &'a T) -> bool,
    {
        self.array_windows().all(|[a, b]| compare(a, b))
    }

    /// 用给定的键提取函数检查这个切片的元素是否已经有序。
    ///
    /// 这个函数不直接比较切片的元素，而是比较元素的键，
    /// 键由 `f` 决定。除此之外，它和 [`is_sorted`] 等价；更多信息
    /// 请参阅它的文档。
    ///
    /// [`is_sorted`]: slice::is_sorted
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert!(["c", "bb", "aaa"].is_sorted_by_key(|s| s.len()));
    /// assert!(![-2i32, -1, 0, 3].is_sorted_by_key(|n| n.abs()));
    /// ```
    #[inline]
    #[stable(feature = "is_sorted", since = "1.82.0")]
    #[must_use]
    pub fn is_sorted_by_key<'a, F, K>(&'a self, f: F) -> bool
    where
        F: FnMut(&'a T) -> K,
        K: PartialOrd,
    {
        self.iter().is_sorted_by_key(f)
    }

    /// 返回按照给定的谓词得到的分区点的下标
    /// （也就是第二个分区的第一个元素的下标）。
    ///
    /// 假定这个切片已经按照给定的谓词分过区。
    /// 这意味着所有让谓词返回 true 的元素都在切片的开头，
    /// 所有让谓词返回 false 的元素都在切片的末尾。
    /// 例如，`[7, 15, 3, 5, 4, 12, 6]` 在谓词 `x % 2 != 0` 下是分过区的
    /// （所有奇数都在开头，所有偶数都在末尾）。
    ///
    /// 如果这个切片没有分过区，返回的结果是未指定且没有意义的，
    /// 因为这个方法执行的是一种二分搜索。
    ///
    /// 另请参阅 [`binary_search`]、[`binary_search_by`] 和 [`binary_search_by_key`]。
    ///
    /// [`binary_search`]: slice::binary_search
    /// [`binary_search_by`]: slice::binary_search_by
    /// [`binary_search_by_key`]: slice::binary_search_by_key
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = [1, 2, 3, 3, 5, 6, 7];
    /// let i = v.partition_point(|&x| x < 5);
    ///
    /// assert_eq!(i, 4);
    /// assert!(v[..i].iter().all(|&x| x < 5));
    /// assert!(v[i..].iter().all(|&x| !(x < 5)));
    /// ```
    ///
    /// 如果切片的所有元素都满足谓词（包括切片
    /// 为空的情况），就会返回切片的长度：
    ///
    /// ```
    /// let a = [2, 4, 8];
    /// assert_eq!(a.partition_point(|x| x < &100), a.len());
    /// let a: [i32; 0] = [];
    /// assert_eq!(a.partition_point(|x| x < &100), 0);
    /// ```
    ///
    /// 如果你想向一个有序的 vector 中插入一个元素，同时保持
    /// 排序顺序：
    ///
    /// ```
    /// let mut s = vec![0, 1, 1, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55];
    /// let num = 42;
    /// let idx = s.partition_point(|&x| x <= num);
    /// s.insert(idx, num);
    /// assert_eq!(s, [0, 1, 1, 1, 1, 2, 3, 5, 8, 13, 21, 34, 42, 55]);
    /// ```
    #[rustc_const_unstable(feature = "const_binary_search", issue = "159532")]
    #[stable(feature = "partition_point", since = "1.52.0")]
    #[must_use]
    pub const fn partition_point<P>(&self, mut pred: P) -> usize
    where
        P: [const] FnMut(&T) -> bool + [const] Destruct,
    {
        self.binary_search_by(const |x| if pred(x) { Less } else { Greater })
            .unwrap_or_else(const |i| i)
    }

    /// 移除和给定范围对应的子切片，
    /// 并返回一个指向它的引用。
    ///
    /// 如果给定的范围越界了，就返回 `None`，并且不修改这个
    /// 切片。
    ///
    /// 注意，这个方法只接受单侧范围，比如
    /// `2..` 或 `..6`，但不接受 `2..6`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 从一个切片上切下前三个元素：
    ///
    /// ```
    /// let mut slice: &[_] = &['a', 'b', 'c', 'd'];
    /// let mut first_three = slice.split_off(..3).unwrap();
    ///
    /// assert_eq!(slice, &['d']);
    /// assert_eq!(first_three, &['a', 'b', 'c']);
    /// ```
    ///
    /// 从第三个元素开始切下一个切片：
    ///
    /// ```
    /// let mut slice: &[_] = &['a', 'b', 'c', 'd'];
    /// let mut tail = slice.split_off(2..).unwrap();
    ///
    /// assert_eq!(slice, &['a', 'b']);
    /// assert_eq!(tail, &['c', 'd']);
    /// ```
    ///
    /// 当 `range` 越界时得到 `None`：
    ///
    /// ```
    /// let mut slice: &[_] = &['a', 'b', 'c', 'd'];
    ///
    /// assert_eq!(None, slice.split_off(5..));
    /// assert_eq!(None, slice.split_off(..5));
    /// assert_eq!(None, slice.split_off(..=4));
    /// let expected: &[char] = &['a', 'b', 'c', 'd'];
    /// assert_eq!(Some(expected), slice.split_off(..4));
    /// ```
    #[inline]
    #[must_use = "method does not modify the slice if the range is out of bounds"]
    #[stable(feature = "slice_take", since = "1.87.0")]
    pub fn split_off<'a, R: OneSidedRange<usize>>(
        self: &mut &'a Self,
        range: R,
    ) -> Option<&'a Self> {
        let (direction, split_index) = split_point_of(range)?;
        if split_index > self.len() {
            return None;
        }
        let (front, back) = self.split_at(split_index);
        match direction {
            Direction::Front => {
                *self = back;
                Some(front)
            }
            Direction::Back => {
                *self = front;
                Some(back)
            }
        }
    }

    /// 移除和给定范围对应的子切片，
    /// 并返回一个指向它的可变引用。
    ///
    /// 如果给定的范围越界了，就返回 `None`，并且不修改这个
    /// 切片。
    ///
    /// 注意，这个方法只接受单侧范围，比如
    /// `2..` 或 `..6`，但不接受 `2..6`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 从一个切片上切下前三个元素：
    ///
    /// ```
    /// let mut slice: &mut [_] = &mut ['a', 'b', 'c', 'd'];
    /// let mut first_three = slice.split_off_mut(..3).unwrap();
    ///
    /// assert_eq!(slice, &mut ['d']);
    /// assert_eq!(first_three, &mut ['a', 'b', 'c']);
    /// ```
    ///
    /// 从第三个元素开始切下一个切片：
    ///
    /// ```
    /// let mut slice: &mut [_] = &mut ['a', 'b', 'c', 'd'];
    /// let mut tail = slice.split_off_mut(2..).unwrap();
    ///
    /// assert_eq!(slice, &mut ['a', 'b']);
    /// assert_eq!(tail, &mut ['c', 'd']);
    /// ```
    ///
    /// 当 `range` 越界时得到 `None`：
    ///
    /// ```
    /// let mut slice: &mut [_] = &mut ['a', 'b', 'c', 'd'];
    ///
    /// assert_eq!(None, slice.split_off_mut(5..));
    /// assert_eq!(None, slice.split_off_mut(..5));
    /// assert_eq!(None, slice.split_off_mut(..=4));
    /// let expected: &mut [_] = &mut ['a', 'b', 'c', 'd'];
    /// assert_eq!(Some(expected), slice.split_off_mut(..4));
    /// ```
    #[inline]
    #[must_use = "method does not modify the slice if the range is out of bounds"]
    #[stable(feature = "slice_take", since = "1.87.0")]
    pub fn split_off_mut<'a, R: OneSidedRange<usize>>(
        self: &mut &'a mut Self,
        range: R,
    ) -> Option<&'a mut Self> {
        let (direction, split_index) = split_point_of(range)?;
        if split_index > self.len() {
            return None;
        }
        let (front, back) = mem::take(self).split_at_mut(split_index);
        match direction {
            Direction::Front => {
                *self = back;
                Some(front)
            }
            Direction::Back => {
                *self = front;
                Some(back)
            }
        }
    }

    /// 移除这个切片的第一个元素，并返回一个指向它的
    /// 引用。
    ///
    /// 如果切片是空的，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut slice: &[_] = &['a', 'b', 'c'];
    /// let first = slice.split_off_first().unwrap();
    ///
    /// assert_eq!(slice, &['b', 'c']);
    /// assert_eq!(first, &'a');
    /// ```
    #[inline]
    #[stable(feature = "slice_take", since = "1.87.0")]
    #[rustc_const_unstable(feature = "const_split_off_first_last", issue = "138539")]
    pub const fn split_off_first<'a>(self: &mut &'a Self) -> Option<&'a T> {
        // FIXME(const-hack): Use `?` when available in const instead of `let-else`.
        let Some((first, rem)) = self.split_first() else { return None };
        *self = rem;
        Some(first)
    }

    /// 移除这个切片的第一个元素，并返回一个指向它的可变
    /// 引用。
    ///
    /// 如果切片是空的，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut slice: &mut [_] = &mut ['a', 'b', 'c'];
    /// let first = slice.split_off_first_mut().unwrap();
    /// *first = 'd';
    ///
    /// assert_eq!(slice, &['b', 'c']);
    /// assert_eq!(first, &'d');
    /// ```
    #[inline]
    #[stable(feature = "slice_take", since = "1.87.0")]
    #[rustc_const_unstable(feature = "const_split_off_first_last", issue = "138539")]
    pub const fn split_off_first_mut<'a>(self: &mut &'a mut Self) -> Option<&'a mut T> {
        // FIXME(const-hack): Use `mem::take` and `?` when available in const.
        // Original: `mem::take(self).split_first_mut()?`
        let Some((first, rem)) = mem::replace(self, &mut []).split_first_mut() else { return None };
        *self = rem;
        Some(first)
    }

    /// 移除这个切片的最后一个元素，并返回一个指向它的
    /// 引用。
    ///
    /// 如果切片是空的，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut slice: &[_] = &['a', 'b', 'c'];
    /// let last = slice.split_off_last().unwrap();
    ///
    /// assert_eq!(slice, &['a', 'b']);
    /// assert_eq!(last, &'c');
    /// ```
    #[inline]
    #[stable(feature = "slice_take", since = "1.87.0")]
    #[rustc_const_unstable(feature = "const_split_off_first_last", issue = "138539")]
    pub const fn split_off_last<'a>(self: &mut &'a Self) -> Option<&'a T> {
        // FIXME(const-hack): Use `?` when available in const instead of `let-else`.
        let Some((last, rem)) = self.split_last() else { return None };
        *self = rem;
        Some(last)
    }

    /// 移除这个切片的最后一个元素，并返回一个指向它的可变
    /// 引用。
    ///
    /// 如果切片是空的，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut slice: &mut [_] = &mut ['a', 'b', 'c'];
    /// let last = slice.split_off_last_mut().unwrap();
    /// *last = 'd';
    ///
    /// assert_eq!(slice, &['a', 'b']);
    /// assert_eq!(last, &'d');
    /// ```
    #[inline]
    #[stable(feature = "slice_take", since = "1.87.0")]
    #[rustc_const_unstable(feature = "const_split_off_first_last", issue = "138539")]
    pub const fn split_off_last_mut<'a>(self: &mut &'a mut Self) -> Option<&'a mut T> {
        // FIXME(const-hack): Use `mem::take` and `?` when available in const.
        // Original: `mem::take(self).split_last_mut()?`
        let Some((last, rem)) = mem::replace(self, &mut []).split_last_mut() else { return None };
        *self = rem;
        Some(last)
    }

    /// 一次返回多个下标的可变引用，不做任何检查。
    ///
    /// 一个下标可以是一个 `usize`、一个 [`Range`] 或一个 [`RangeInclusive`]。注意
    /// 这个方法接受一个数组，所以所有下标必须是同一类型。
    /// 如果传入一个 `usize` 数组，这个方法会返回一个由指向
    /// 单个元素的可变引用组成的数组；如果传入一个范围数组，它会返回一个
    /// 由指向切片的可变引用组成的数组。
    ///
    /// 安全的替代方案请参阅 [`get_disjoint_mut`]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 用重叠的或越界的下标调用这个方法是*[未定义行为][undefined behavior]*，
    /// 即使得到的引用没有被使用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = &mut [1, 2, 4];
    ///
    /// unsafe {
    ///     let [a, b] = x.get_disjoint_unchecked_mut([0, 2]);
    ///     *a *= 10;
    ///     *b *= 100;
    /// }
    /// assert_eq!(x, &[10, 2, 400]);
    ///
    /// unsafe {
    ///     let [a, b] = x.get_disjoint_unchecked_mut([0..1, 1..3]);
    ///     a[0] = 8;
    ///     b[0] = 88;
    ///     b[1] = 888;
    /// }
    /// assert_eq!(x, &[8, 88, 888]);
    ///
    /// unsafe {
    ///     let [a, b] = x.get_disjoint_unchecked_mut([1..=2, 0..=0]);
    ///     a[0] = 11;
    ///     a[1] = 111;
    ///     b[0] = 1;
    /// }
    /// assert_eq!(x, &[1, 11, 111]);
    /// ```
    ///
    /// [`get_disjoint_mut`]: slice::get_disjoint_mut
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    #[stable(feature = "get_many_mut", since = "1.86.0")]
    #[inline]
    #[track_caller]
    pub unsafe fn get_disjoint_unchecked_mut<I, const N: usize>(
        &mut self,
        indices: [I; N],
    ) -> [&mut I::Output; N]
    where
        I: GetDisjointMutIndex + SliceIndex<Self>,
    {
        // NB: This implementation is written as it is because any variation of
        // `indices.map(|i| self.get_unchecked_mut(i))` would make miri unhappy,
        // or generate worse code otherwise. This is also why we need to go
        // through a raw pointer here.
        let slice: *mut [T] = self;
        let mut arr: MaybeUninit<[&mut I::Output; N]> = MaybeUninit::uninit();
        let arr_ptr = arr.as_mut_ptr();

        // SAFETY: We expect `indices` to contain disjunct values that are
        // in bounds of `self`.
        unsafe {
            for i in 0..N {
                let idx = indices.get_unchecked(i).clone();
                arr_ptr.cast::<&mut I::Output>().add(i).write(&mut *slice.get_unchecked_mut(idx));
            }
            arr.assume_init()
        }
    }

    /// 一次返回多个下标的可变引用。
    ///
    /// 一个下标可以是一个 `usize`、一个 [`Range`] 或一个 [`RangeInclusive`]。注意
    /// 这个方法接受一个数组，所以所有下标必须是同一类型。
    /// 如果传入一个 `usize` 数组，这个方法会返回一个由指向
    /// 单个元素的可变引用组成的数组；如果传入一个范围数组，它会返回一个
    /// 由指向切片的可变引用组成的数组。
    ///
    /// 如果有任何下标越界，或者有重叠的下标，就返回一个错误。
    /// 一个空的范围，如果它位于另一个范围的开头或
    /// 末尾，就不被认为重叠；但如果它位于中间，就被认为重叠。
    ///
    /// 这个方法会做一次 O(n^2) 的检查，以确保没有重叠的下标，所以传入
    /// 很多下标时要小心。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = &mut [1, 2, 3];
    /// if let Ok([a, b]) = v.get_disjoint_mut([0, 2]) {
    ///     *a = 413;
    ///     *b = 612;
    /// }
    /// assert_eq!(v, &[413, 2, 612]);
    ///
    /// if let Ok([a, b]) = v.get_disjoint_mut([0..1, 1..3]) {
    ///     a[0] = 8;
    ///     b[0] = 88;
    ///     b[1] = 888;
    /// }
    /// assert_eq!(v, &[8, 88, 888]);
    ///
    /// if let Ok([a, b]) = v.get_disjoint_mut([1..=2, 0..=0]) {
    ///     a[0] = 11;
    ///     a[1] = 111;
    ///     b[0] = 1;
    /// }
    /// assert_eq!(v, &[1, 11, 111]);
    /// ```
    #[stable(feature = "get_many_mut", since = "1.86.0")]
    #[inline]
    pub fn get_disjoint_mut<I, const N: usize>(
        &mut self,
        indices: [I; N],
    ) -> Result<[&mut I::Output; N], GetDisjointMutError>
    where
        I: GetDisjointMutIndex + SliceIndex<Self>,
    {
        get_disjoint_check_valid(&indices, self.len())?;
        // SAFETY: The `get_disjoint_check_valid()` call checked that all indices
        // are disjunct and in bounds.
        unsafe { Ok(self.get_disjoint_unchecked_mut(indices)) }
    }

    /// 返回一个元素引用所指向的下标。
    ///
    /// 如果 `element` 没有指向切片中某个元素的起点，就返回 `None`。
    ///
    /// 这个方法对于扩展像 [`slice::split`] 这样的切片迭代器很有用。
    ///
    /// 注意，它使用指针运算，**不会比较元素**。
    /// 要通过比较来查找某个元素的下标，请改用
    /// [`.iter().position()`](crate::iter::Iterator::position)。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    /// 如果 `T` 是零大小的，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    /// 基本用法：
    /// ```
    /// let nums: &[u32] = &[1, 7, 1, 1];
    /// let num = &nums[2];
    ///
    /// assert_eq!(num, &1);
    /// assert_eq!(nums.element_offset(num), Some(2));
    /// ```
    /// 对于没有对齐的元素，返回 `None`：
    /// ```
    /// let arr: &[[u32; 2]] = &[[0, 1], [2, 3]];
    /// let flat_arr: &[u32] = arr.as_flattened();
    ///
    /// let ok_elm: &[u32; 2] = flat_arr[0..2].try_into().unwrap();
    /// let weird_elm: &[u32; 2] = flat_arr[1..3].try_into().unwrap();
    ///
    /// assert_eq!(ok_elm, &[0, 1]);
    /// assert_eq!(weird_elm, &[1, 2]);
    ///
    /// assert_eq!(arr.element_offset(ok_elm), Some(0)); // Points to element 0
    /// assert_eq!(arr.element_offset(weird_elm), None); // Points between element 0 and 1
    /// ```
    #[must_use]
    #[stable(feature = "element_offset", since = "1.94.0")]
    pub fn element_offset(&self, element: &T) -> Option<usize> {
        if T::IS_ZST {
            panic!("elements are zero-sized");
        }

        let self_start = self.as_ptr().addr();
        let elem_start = ptr::from_ref(element).addr();

        let byte_offset = elem_start.wrapping_sub(self_start);

        if !byte_offset.is_multiple_of(size_of::<T>()) {
            return None;
        }

        let offset = byte_offset / size_of::<T>();

        if offset < self.len() { Some(offset) } else { None }
    }

    /// 返回一个子切片所指向的下标范围。
    ///
    /// 如果 `subslice` 没有指向切片内部，就返回 `None`；如果它没有和切片中的
    /// 元素对齐，也会得到同样的结果。
    ///
    /// 这个方法**不会比较元素**。相反，这个方法会在切片中找出
    /// `subslice` 是从哪个位置得到的。要通过比较来查找某个子切片的下标，请改用
    /// [`.windows()`](slice::windows)[`.position()`](crate::iter::Iterator::position)。
    ///
    /// 这个方法对于扩展像 [`slice::split`] 这样的切片迭代器很有用。
    ///
    /// 注意，这可能返回误判（`Some(0..0)` 或 `Some(self.len()..self.len())`），
    /// 如果 `subslice` 的长度为零，并且它指向另一个独立切片的开头或末尾。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    /// 如果 `T` 是零大小的，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    /// 基本用法：
    /// ```
    /// use core::range::Range;
    ///
    /// let nums = &[0, 5, 10, 0, 0, 5];
    ///
    /// let mut iter = nums
    ///     .split(|t| *t == 0)
    ///     .map(|n| nums.subslice_range(n).unwrap());
    ///
    /// assert_eq!(iter.next(), Some(Range { start: 0, end: 0 }));
    /// assert_eq!(iter.next(), Some(Range { start: 1, end: 3 }));
    /// assert_eq!(iter.next(), Some(Range { start: 4, end: 4 }));
    /// assert_eq!(iter.next(), Some(Range { start: 5, end: 6 }));
    /// ```
    /// 对于没有和底层数组的元素对齐的切片，返回 `None`：
    /// ```
    /// use core::range::Range;
    /// use core::slice::from_ref;
    ///
    /// let arr: &[[u8; 4]] = &[[0, 1, 2, 3], [4, 5, 6, 7]];
    /// let flattened: &[u8] = arr.as_flattened();
    ///
    /// // This sub-slice is aligned with the first element of `arr`:
    /// // &[[0, 1, 2, 3], [4, 5, 6, 7]]
    /// // &[[0, 1, 2, 3]]
    /// let aligned_elem: &[u8; 4] = flattened[0..4].try_into().unwrap();
    /// let aligned_slice: &[[u8; 4]] = from_ref(aligned_elem);
    ///
    /// // `aligned_slice` is `&arr[0..1]`
    /// assert_eq!(arr.subslice_range(aligned_slice), Some(Range { start: 0, end: 1 }));
    ///
    /// // This sub-slice is **not** aligned to the elements of `arr`, despite pointing inside it:
    /// // &[[0, 1, 2, 3], [4, 5, 6, 7]]
    /// //    &[[1, 2, 3,   4]]
    /// let misaligned_elem: &[u8; 4] = flattened[1..5].try_into().unwrap();
    /// let misaligned_slice: &[[u8; 4]] = from_ref(misaligned_elem);
    ///
    /// // `misaligned_slice` has no corresponding slice of `arr`
    /// assert_eq!(arr.subslice_range(misaligned_slice), None);
    /// ```
    #[must_use]
    #[stable(feature = "substr_range", since = "1.98.0")]
    pub fn subslice_range(&self, subslice: &[T]) -> Option<core::range::Range<usize>> {
        if T::IS_ZST {
            panic!("elements are zero-sized");
        }

        let self_start = self.as_ptr().addr();
        let subslice_start = subslice.as_ptr().addr();

        let byte_start = subslice_start.wrapping_sub(self_start);

        if !byte_start.is_multiple_of(size_of::<T>()) {
            return None;
        }

        let start = byte_start / size_of::<T>();
        let end = start.wrapping_add(subslice.len());

        if start <= self.len() && end <= self.len() {
            Some(core::range::Range { start, end })
        } else {
            None
        }
    }

    /// 返回同样的切片 `&[T]`。
    ///
    /// 直接在 `&[T]` 上使用时，这个方法是多余的，但
    /// 它有助于把其他“容器”类型解引用成切片，
    /// 比如 `Box<[T]>` 或 `Arc<[T]>`。
    #[inline]
    #[unstable(feature = "str_as_str", issue = "130366")]
    pub const fn as_slice(&self) -> &[T] {
        self
    }

    /// 返回同样的切片 `&mut [T]`。
    ///
    /// 直接在 `&mut [T]` 上使用时，这个方法是多余的，但
    /// 它有助于把其他“容器”类型解引用成切片，
    /// 比如 `Box<[T]>` 或 `MutexGuard<[T]>`。
    #[inline]
    #[unstable(feature = "str_as_str", issue = "130366")]
    pub const fn as_mut_slice(&mut self) -> &mut [T] {
        self
    }
}

impl<T> [MaybeUninit<T>] {
    /// 把这个可变的未初始化切片 transmute 成另一个类型的可变未初始化切片，
    /// 并确保类型的对齐得到保持。
    ///
    /// 这是对 [`slice::align_to_mut`] 的安全包装，所以继承了那个方法的
    /// 同样的保证。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(align_to_uninit_mut)]
    /// use std::mem::MaybeUninit;
    ///
    /// pub struct BumpAllocator<'scope> {
    ///     memory: &'scope mut [MaybeUninit<u8>],
    /// }
    ///
    /// impl<'scope> BumpAllocator<'scope> {
    ///     pub fn new(memory: &'scope mut [MaybeUninit<u8>]) -> Self {
    ///         Self { memory }
    ///     }
    ///     pub fn try_alloc_uninit<T>(&mut self) -> Option<&'scope mut MaybeUninit<T>> {
    ///         let first_end = self.memory.as_ptr().align_offset(align_of::<T>()) + size_of::<T>();
    ///         let prefix = self.memory.split_off_mut(..first_end)?;
    ///         Some(&mut prefix.align_to_uninit_mut::<T>().1[0])
    ///     }
    ///     pub fn try_alloc_u32(&mut self, value: u32) -> Option<&'scope mut u32> {
    ///         let uninit = self.try_alloc_uninit()?;
    ///         Some(uninit.write(value))
    ///     }
    /// }
    ///
    /// let mut memory = [MaybeUninit::<u8>::uninit(); 10];
    /// let mut allocator = BumpAllocator::new(&mut memory);
    /// let v = allocator.try_alloc_u32(42);
    /// assert_eq!(v, Some(&mut 42));
    /// ```
    #[unstable(feature = "align_to_uninit_mut", issue = "139062")]
    #[inline]
    #[must_use]
    pub fn align_to_uninit_mut<U>(&mut self) -> (&mut Self, &mut [MaybeUninit<U>], &mut Self) {
        // SAFETY: `MaybeUninit` is transparent. Correct size and alignment are guaranteed by
        // `align_to_mut` itself. Therefore the only thing that we have to ensure for a safe
        // `transmute` is that the values are valid for the types involved. But for `MaybeUninit`
        // any values are valid, so this operation is safe.
        unsafe { self.align_to_mut() }
    }
}

impl<T, const N: usize> [[T; N]] {
    /// 接受一个 `&[[T; N]]`，把它展平成一个 `&[T]`。
    ///
    /// 相反的操作请参阅 [`as_chunks`] 和 [`as_rchunks`]。
    ///
    /// [`as_chunks`]: slice::as_chunks
    /// [`as_rchunks`]: slice::as_rchunks
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果得到的切片的长度会溢出 `usize`，这就会 panic。
    ///
    /// 这只在展平一个由零大小类型的数组组成的切片时才可能发生，
    /// 所以在实践中往往无关紧要。如果
    /// `size_of::<T>() > 0`，这就永远不会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!([[1, 2, 3], [4, 5, 6]].as_flattened(), &[1, 2, 3, 4, 5, 6]);
    ///
    /// assert_eq!(
    ///     [[1, 2, 3], [4, 5, 6]].as_flattened(),
    ///     [[1, 2], [3, 4], [5, 6]].as_flattened(),
    /// );
    ///
    /// let slice_of_empty_arrays: &[[i32; 0]] = &[[], [], [], [], []];
    /// assert!(slice_of_empty_arrays.as_flattened().is_empty());
    ///
    /// let empty_slice_of_arrays: &[[u32; 10]] = &[];
    /// assert!(empty_slice_of_arrays.as_flattened().is_empty());
    /// ```
    #[stable(feature = "slice_flatten", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_slice_flatten", since = "1.87.0")]
    pub const fn as_flattened(&self) -> &[T] {
        let len = if T::IS_ZST {
            self.len().checked_mul(N).expect("slice len overflow")
        } else {
            // SAFETY: `self.len() * N` cannot overflow because `self` is
            // already in the address space.
            unsafe { self.len().unchecked_mul(N) }
        };
        // SAFETY: `[T]` is layout-identical to `[T; N]`
        unsafe { from_raw_parts(self.as_ptr().cast(), len) }
    }

    /// 接受一个 `&mut [[T; N]]`，把它展平成一个 `&mut [T]`。
    ///
    /// 相反的操作请参阅 [`as_chunks_mut`] 和 [`as_rchunks_mut`]。
    ///
    /// [`as_chunks_mut`]: slice::as_chunks_mut
    /// [`as_rchunks_mut`]: slice::as_rchunks_mut
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果得到的切片的长度会溢出 `usize`，这就会 panic。
    ///
    /// 这只在展平一个由零大小类型的数组组成的切片时才可能发生，
    /// 所以在实践中往往无关紧要。如果
    /// `size_of::<T>() > 0`，这就永远不会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// fn add_5_to_all(slice: &mut [i32]) {
    ///     for i in slice {
    ///         *i += 5;
    ///     }
    /// }
    ///
    /// let mut array = [[1, 2, 3], [4, 5, 6], [7, 8, 9]];
    /// add_5_to_all(array.as_flattened_mut());
    /// assert_eq!(array, [[6, 7, 8], [9, 10, 11], [12, 13, 14]]);
    /// ```
    #[stable(feature = "slice_flatten", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_slice_flatten", since = "1.87.0")]
    pub const fn as_flattened_mut(&mut self) -> &mut [T] {
        let len = if T::IS_ZST {
            self.len().checked_mul(N).expect("slice len overflow")
        } else {
            // SAFETY: `self.len() * N` cannot overflow because `self` is
            // already in the address space.
            unsafe { self.len().unchecked_mul(N) }
        };
        // SAFETY: `[T]` is layout-identical to `[T; N]`
        unsafe { from_raw_parts_mut(self.as_mut_ptr().cast(), len) }
    }
}

impl [f32] {
    /// 对浮点数切片排序。
    ///
    /// 这个排序是原地进行的（也就是不分配内存），最坏情况为 *O*(*n* \* log(*n*))，并且使用
    /// [`f32::total_cmp`] 定义的顺序。
    ///
    /// # <a id="current-implementation"></a>当前的实现
    ///
    /// 它使用的排序算法和 [`sort_unstable_by`](slice::sort_unstable_by) 相同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(sort_floats)]
    /// let mut v = [2.6, -5e-8, f32::NAN, 8.29, f32::INFINITY, -1.0, 0.0, -f32::INFINITY, -0.0];
    ///
    /// v.sort_floats();
    /// let sorted = [-f32::INFINITY, -1.0, -5e-8, -0.0, 0.0, 2.6, 8.29, f32::INFINITY, f32::NAN];
    /// assert_eq!(&v[..8], &sorted[..8]);
    /// assert!(v[8].is_nan());
    /// ```
    #[unstable(feature = "sort_floats", issue = "93396")]
    #[inline]
    pub fn sort_floats(&mut self) {
        self.sort_unstable_by(f32::total_cmp);
    }
}

impl [f64] {
    /// 对浮点数切片排序。
    ///
    /// 这个排序是原地进行的（也就是不分配内存），最坏情况为 *O*(*n* \* log(*n*))，并且使用
    /// [`f64::total_cmp`] 定义的顺序。
    ///
    /// # <a id="current-implementation"></a>当前的实现
    ///
    /// 它使用的排序算法和 [`sort_unstable_by`](slice::sort_unstable_by) 相同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(sort_floats)]
    /// let mut v = [2.6, -5e-8, f64::NAN, 8.29, f64::INFINITY, -1.0, 0.0, -f64::INFINITY, -0.0];
    ///
    /// v.sort_floats();
    /// let sorted = [-f64::INFINITY, -1.0, -5e-8, -0.0, 0.0, 2.6, 8.29, f64::INFINITY, f64::NAN];
    /// assert_eq!(&v[..8], &sorted[..8]);
    /// assert!(v[8].is_nan());
    /// ```
    #[unstable(feature = "sort_floats", issue = "93396")]
    #[inline]
    pub fn sort_floats(&mut self) {
        self.sort_unstable_by(f64::total_cmp);
    }
}

/// 把 `src` 复制到 `dest`。
///
/// # <a id="safety"></a>安全要求
/// `T` 必须实现 `Copy` 或 `TrivialClone` 之一。
#[track_caller]
const unsafe fn copy_from_slice_impl<T: Clone>(dest: &mut [T], src: &[T]) {
    // The panic code path was put into a cold function to not bloat the
    // call site.
    #[cfg_attr(not(panic = "immediate-abort"), inline(never), cold)]
    #[cfg_attr(panic = "immediate-abort", inline)]
    #[track_caller]
    const fn len_mismatch_fail(dst_len: usize, src_len: usize) -> ! {
        const_panic!(
            "copy_from_slice: source slice length does not match destination slice length",
            "copy_from_slice: source slice length ({src_len}) does not match destination slice length ({dst_len})",
            src_len: usize,
            dst_len: usize,
        )
    }

    if dest.len() != src.len() {
        len_mismatch_fail(dest.len(), src.len());
    }

    // SAFETY: `self` is valid for `self.len()` elements by definition, and `src` was
    // checked to have the same length. The slices cannot overlap because
    // mutable references are exclusive.
    unsafe {
        ptr::copy_nonoverlapping(src.as_ptr(), dest.as_mut_ptr(), dest.len());
    }
}

#[rustc_const_unstable(feature = "const_clone", issue = "142757")]
const trait CloneFromSpec<T> {
    fn spec_clone_from(&mut self, src: &[T])
    where
        T: [const] Destruct;
}

#[rustc_const_unstable(feature = "const_clone", issue = "142757")]
const impl<T> CloneFromSpec<T> for [T]
where
    T: [const] Clone + [const] Destruct,
{
    #[track_caller]
    default fn spec_clone_from(&mut self, src: &[T]) {
        assert!(self.len() == src.len(), "destination and source slices have different lengths");
        // NOTE: We need to explicitly slice them to the same length
        // to make it easier for the optimizer to elide bounds checking.
        // But since it can't be relied on we also have an explicit specialization for T: Copy.
        let len = self.len();
        let src = &src[..len];
        // FIXME(const_hack): make this a `for idx in 0..self.len()` loop.
        let mut idx = 0;
        while idx < self.len() {
            self[idx].clone_from(&src[idx]);
            idx += 1;
        }
    }
}

#[rustc_const_unstable(feature = "const_clone", issue = "142757")]
const impl<T> CloneFromSpec<T> for [T]
where
    T: [const] TrivialClone + [const] Destruct,
{
    #[track_caller]
    fn spec_clone_from(&mut self, src: &[T]) {
        // SAFETY: `T` implements `TrivialClone`.
        unsafe {
            copy_from_slice_impl(self, src);
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<T> Default for &[T] {
    /// 创建一个空切片。
    fn default() -> Self {
        &[]
    }
}

#[stable(feature = "mut_slice_default", since = "1.5.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<T> Default for &mut [T] {
    /// 创建一个可变的空切片。
    fn default() -> Self {
        &mut []
    }
}

#[unstable(feature = "slice_pattern", issue = "none", reason = "stopgap trait for slice patterns")]
/// 切片中的模式——目前只被 `strip_prefix` 和 `strip_suffix` 使用。将来
/// 我们希望把 `core::str::Pattern`（在写这段话的时候它只能用于
/// `str`）推广到切片上，到那时这个 trait 会被替换或废除。
pub trait SlicePattern {
    /// 被匹配的切片的元素类型。
    type Item;

    /// 目前，`SlicePattern` 的使用者需要一个切片。
    fn as_slice(&self) -> &[Self::Item];
}

#[stable(feature = "slice_strip", since = "1.51.0")]
impl<T> SlicePattern for [T] {
    type Item = T;

    #[inline]
    fn as_slice(&self) -> &[Self::Item] {
        self
    }
}

#[stable(feature = "slice_strip", since = "1.51.0")]
impl<T, const N: usize> SlicePattern for [T; N] {
    type Item = T;

    #[inline]
    fn as_slice(&self) -> &[Self::Item] {
        self
    }
}

/// 这会把每个下标和其他每个下标比较，并且和 `len` 比较。
///
/// 这会做 `binomial(N + 1, 2) = N * (N + 1) / 2 = 0, 1, 3, 6, 10, ..`
/// 次比较操作。
#[inline]
fn get_disjoint_check_valid<I: GetDisjointMutIndex, const N: usize>(
    indices: &[I; N],
    len: usize,
) -> Result<(), GetDisjointMutError> {
    // NB: The optimizer should inline the loops into a sequence
    // of instructions without additional branching.
    for (i, idx) in indices.iter().enumerate() {
        if !idx.is_in_bounds(len) {
            return Err(GetDisjointMutError::IndexOutOfBounds);
        }
        for idx2 in &indices[..i] {
            if idx.is_overlapping(idx2) {
                return Err(GetDisjointMutError::OverlappingIndices);
            }
        }
    }
    Ok(())
}

/// [`get_disjoint_mut`][`slice::get_disjoint_mut`] 返回的错误类型。
///
/// 它表明两种可能的错误之一：
/// - 某个下标越界了。
/// - 同一个下标在数组中出现了多次
///   （如果提供的是范围，则是不同但重叠的下标）。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::slice::GetDisjointMutError;
///
/// let v = &mut [1, 2, 3];
/// assert_eq!(v.get_disjoint_mut([0, 999]), Err(GetDisjointMutError::IndexOutOfBounds));
/// assert_eq!(v.get_disjoint_mut([1, 1]), Err(GetDisjointMutError::OverlappingIndices));
/// ```
#[stable(feature = "get_many_mut", since = "1.86.0")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GetDisjointMutError {
    /// 提供的某个下标超出了切片的范围。
    IndexOutOfBounds,
    /// 提供的两个下标重叠了。
    OverlappingIndices,
}

#[stable(feature = "get_many_mut", since = "1.86.0")]
impl fmt::Display for GetDisjointMutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            GetDisjointMutError::IndexOutOfBounds => "an index is out of bounds",
            GetDisjointMutError::OverlappingIndices => "there were overlapping indices",
        };
        fmt::Display::fmt(msg, f)
    }
}

/// 为 `<[T]>::get_disjoint_mut()` 提供的一个辅助 trait。
///
/// # <a id="safety"></a>安全要求
///
/// 如果 `is_in_bounds()` 返回 `true` 并且 `is_overlapping()` 返回 `false`，
/// 那么用这些下标索引切片就必须是安全的。
#[unstable(feature = "get_disjoint_mut_helpers", issue = "none")]
pub impl(self) unsafe trait GetDisjointMutIndex: Clone {
    /// 如果 `self` 在 `len` 个切片元素的范围之内，就返回 `true`。
    #[unstable(feature = "get_disjoint_mut_helpers", issue = "none")]
    fn is_in_bounds(&self, len: usize) -> bool;

    /// 如果 `self` 和 `other` 重叠，就返回 `true`。
    ///
    /// 注意，我们不认为零长度的范围在开头或末尾重叠，
    /// 但确实认为它们在中间重叠。
    #[unstable(feature = "get_disjoint_mut_helpers", issue = "none")]
    fn is_overlapping(&self, other: &Self) -> bool;
}

#[unstable(feature = "get_disjoint_mut_helpers", issue = "none")]
// SAFETY: We implement `is_in_bounds()` and `is_overlapping()` correctly.
unsafe impl GetDisjointMutIndex for usize {
    #[inline]
    fn is_in_bounds(&self, len: usize) -> bool {
        *self < len
    }

    #[inline]
    fn is_overlapping(&self, other: &Self) -> bool {
        *self == *other
    }
}

#[unstable(feature = "get_disjoint_mut_helpers", issue = "none")]
// SAFETY: We implement `is_in_bounds()` and `is_overlapping()` correctly.
unsafe impl GetDisjointMutIndex for Range<usize> {
    #[inline]
    fn is_in_bounds(&self, len: usize) -> bool {
        (self.start <= self.end) & (self.end <= len)
    }

    #[inline]
    fn is_overlapping(&self, other: &Self) -> bool {
        (self.start < other.end) & (other.start < self.end)
    }
}

#[unstable(feature = "get_disjoint_mut_helpers", issue = "none")]
// SAFETY: We implement `is_in_bounds()` and `is_overlapping()` correctly.
unsafe impl GetDisjointMutIndex for RangeInclusive<usize> {
    #[inline]
    fn is_in_bounds(&self, len: usize) -> bool {
        (self.start <= self.end) & (self.end < len)
    }

    #[inline]
    fn is_overlapping(&self, other: &Self) -> bool {
        (self.start <= other.end) & (other.start <= self.end)
    }
}

#[unstable(feature = "get_disjoint_mut_helpers", issue = "none")]
// SAFETY: We implement `is_in_bounds()` and `is_overlapping()` correctly.
unsafe impl GetDisjointMutIndex for range::Range<usize> {
    #[inline]
    fn is_in_bounds(&self, len: usize) -> bool {
        Range::from(*self).is_in_bounds(len)
    }

    #[inline]
    fn is_overlapping(&self, other: &Self) -> bool {
        Range::from(*self).is_overlapping(&Range::from(*other))
    }
}

#[unstable(feature = "get_disjoint_mut_helpers", issue = "none")]
// SAFETY: We implement `is_in_bounds()` and `is_overlapping()` correctly.
unsafe impl GetDisjointMutIndex for range::RangeInclusive<usize> {
    #[inline]
    fn is_in_bounds(&self, len: usize) -> bool {
        RangeInclusive::from(*self).is_in_bounds(len)
    }

    #[inline]
    fn is_overlapping(&self, other: &Self) -> bool {
        RangeInclusive::from(*self).is_overlapping(&RangeInclusive::from(*other))
    }
}
