//! 用于切片（slice）这种基础类型的工具。
//!
//! *[也可以看看切片基础类型的文档](slice)。*
//!
//! 这个模块里的大多数结构体都是迭代器（用来一个一个访问元素的对象）类型，
//! 只能通过某个特定的函数来创建。例如，`slice.iter()` 会给出一个 [`Iter`]。
//!
//! 这里还提供了几个函数，可以从指向某个值的引用
//! 或者从一个裸指针（不带普通引用的安全保证的指针）创建切片。
#![stable(feature = "rust1", since = "1.0.0")]

use core::borrow::{Borrow, BorrowMut};
#[cfg(not(no_global_oom_handling))]
use core::clone::TrivialClone;
#[cfg(not(no_global_oom_handling))]
use core::cmp::Ordering::{self, Less};
#[cfg(not(no_global_oom_handling))]
use core::mem::MaybeUninit;
#[cfg(not(no_global_oom_handling))]
use core::ptr;
#[stable(feature = "array_windows", since = "1.94.0")]
pub use core::slice::ArrayWindows;
#[stable(feature = "inherent_ascii_escape", since = "1.60.0")]
pub use core::slice::EscapeAscii;
#[stable(feature = "get_many_mut", since = "1.86.0")]
pub use core::slice::GetDisjointMutError;
#[stable(feature = "slice_get_slice", since = "1.28.0")]
pub use core::slice::SliceIndex;
#[cfg(not(no_global_oom_handling))]
use core::slice::sort;
#[stable(feature = "slice_group_by", since = "1.77.0")]
pub use core::slice::{ChunkBy, ChunkByMut};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::slice::{Chunks, Windows};
#[stable(feature = "chunks_exact", since = "1.31.0")]
pub use core::slice::{ChunksExact, ChunksExactMut};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::slice::{ChunksMut, Split, SplitMut};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::slice::{Iter, IterMut};
#[stable(feature = "rchunks", since = "1.31.0")]
pub use core::slice::{RChunks, RChunksExact, RChunksExactMut, RChunksMut};
#[stable(feature = "slice_rsplit", since = "1.27.0")]
pub use core::slice::{RSplit, RSplitMut};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::slice::{RSplitN, RSplitNMut, SplitN, SplitNMut};
#[stable(feature = "split_inclusive", since = "1.51.0")]
pub use core::slice::{SplitInclusive, SplitInclusiveMut};
#[stable(feature = "from_ref", since = "1.28.0")]
pub use core::slice::{from_mut, from_ref};
#[unstable(feature = "slice_from_ptr_range", issue = "89792")]
pub use core::slice::{from_mut_ptr_range, from_ptr_range};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::slice::{from_raw_parts, from_raw_parts_mut};
#[unstable(feature = "slice_range", issue = "76393")]
pub use core::slice::{range, try_range};

////////////////////////////////////////////////////////////////////////////////
// Basic slice extension methods
////////////////////////////////////////////////////////////////////////////////
use crate::alloc::Allocator;
#[cfg(not(no_global_oom_handling))]
use crate::alloc::Global;
#[cfg(not(no_global_oom_handling))]
use crate::borrow::ToOwned;
use crate::boxed::Box;
use crate::vec::Vec;

impl<T> [T] {
    /// 按升序（从小到大）给切片排序，并保持相等元素原来的先后顺序。
    ///
    /// 这种排序是稳定的（也就是说，不会改变相等元素的先后顺序），并且最坏情况下
    /// 所花的时间是 *O*(*n* \* log(*n*)) 这个量级。
    ///
    /// 如果为 `T` 实现的 [`Ord`] 并不满足[全序][total order]（任意两个值都能比出先后），这个函数
    /// 可能会 panic（程序报错并中断）；即使函数正常结束，切片里的元素最终
    /// 排成什么顺序也没有明确规定。另见下面关于 panic 的说明。
    ///
    /// 如果情况允许，更推荐用不稳定排序，因为它通常比稳定
    /// 排序更快，而且不需要分配辅助内存。参见
    /// [`sort_unstable`](slice::sort_unstable)。例外是已经部分排好序的切片，它们
    /// 用 `slice::sort` 可能更合适。
    ///
    /// 给只实现了 [`PartialOrd`] 的类型（比如 [`f32`] 和 [`f64`]）排序，需要
    /// 额外小心。例如，`f32::NAN != f32::NAN`，这就不满足
    /// [`Ord`] 要求的自反性（每个值都要等于它自己）。如果换用一个比较函数，
    /// 配合 `slice::sort_by` 使用，比如 [`f32::total_cmp`] 或 [`f64::total_cmp`]，它们定义了
    /// 一种[全序][total order]（任意两个值都能比出先后），这样用户就能给含有浮点数的切片排序。
    /// 另一种做法是：如果能保证切片里的所有值都在某个子集（一个大集合里的一部分）里，而 [`PartialOrd::partial_cmp`] 在这个子集上
    /// 构成[全序][total order]，那么就可以用 `sort_by(|a, b|
    /// a.partial_cmp(b).unwrap())` 给切片排序。
    ///
    /// # <a id="current-implementation"></a>当前的实现
    ///
    /// 目前的实现基于 Orson Peters 和 Lukas Bergdoll 的 [driftsort]，它
    /// 结合了快速排序（quicksort）平均情况下速度快的优点，以及归并排序（mergesort）最坏情况下
    /// 速度快、能检测出部分已排好序的连续片段的优点。对于完全排好序或完全倒序的输入，
    /// 它能达到线性时间（所花时间和数据量成正比）。如果输入中有 k 个不同的元素，排序所需时间的期望值是 *O*(*n* \* log(*k*))。
    ///
    /// 排序时额外使用的辅助内存怎么分配，取决于输入的长度。短切片
    /// 不需要分配额外内存；中等长度的切片会分配 `self.len()` 这么多，再长的切片
    /// 最多只分配 `self.len() / 2`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果为 `T` 实现的 [`Ord`] 并不满足[全序][total order]（任意两个值都能比出先后），或者
    /// [`Ord`] 的实现本身会 panic，那么这个函数就可能 panic。
    ///
    /// 所有针对切片的安全函数都遵守一条始终成立的规则：即使函数发生了 panic，所有
    /// 原来的元素仍然会留在切片里，并且通过内部可变性（通过共享引用也能修改内部数据）
    /// 做出的任何可能的修改，都会体现在输入里。这保证了用于恢复的代码（例如在
    /// `Drop` 里面，或者紧跟在 `catch_unwind` 之后）仍然能访问所有原来的
    /// 元素。例如，如果这个切片属于某个 `Vec`，`Vec::drop` 方法就能
    /// 把里面包含的所有元素都清理掉。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [4, -5, 1, -3, 2];
    ///
    /// v.sort();
    /// assert_eq!(v, [-5, -3, 1, 2, 4]);
    /// ```
    ///
    /// [driftsort]: https://github.com/Voultapher/driftsort
    /// [total order]: https://en.wikipedia.org/wiki/Total_order
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn sort(&mut self)
    where
        T: Ord,
    {
        stable_sort(self, T::lt);
    }

    /// 用一个比较函数给切片按升序（从小到大）排序，并保持
    /// 相等元素原来的先后顺序。
    ///
    /// 这种排序是稳定的（也就是说，不会改变相等元素的先后顺序），并且最坏情况下
    /// 所花的时间是 *O*(*n* \* log(*n*)) 这个量级。
    ///
    /// 如果比较函数 `compare` 并不满足[全序][total order]（任意两个值都能比出先后），这个函数
    /// 可能会 panic（程序报错并中断）；即使函数正常结束，切片里的元素最终
    /// 排成什么顺序也没有明确规定。另见下面关于 panic 的说明。
    ///
    /// 例如，`|a, b| (a - b).cmp(a)` 就是一个比较函数，它既没有传递性（若 a 小于 b 且 b 小于 c，则 a 小于 c），
    /// 也没有自反性（每个值都等于它自己）和完全性（任意两个值都能比出先后）：`a < b < c < a`，其中 `a = 1, b = 2, c = 3`。
    /// 更多信息和其他例子请看 [`Ord`] 的文档。
    ///
    /// # <a id="current-implementation"></a>当前的实现
    ///
    /// 目前的实现基于 Orson Peters 和 Lukas Bergdoll 的 [driftsort]，它
    /// 结合了快速排序（quicksort）平均情况下速度快的优点，以及归并排序（mergesort）最坏情况下
    /// 速度快、能检测出部分已排好序的连续片段的优点。对于完全排好序或完全倒序的输入，
    /// 它能达到线性时间（所花时间和数据量成正比）。如果输入中有 k 个不同的元素，排序所需时间的期望值是 *O*(*n* \* log(*k*))。
    ///
    /// 排序时额外使用的辅助内存怎么分配，取决于输入的长度。短切片
    /// 不需要分配额外内存；中等长度的切片会分配 `self.len()` 这么多，再长的切片
    /// 最多只分配 `self.len() / 2`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `compare` 并不满足[全序][total order]（任意两个值都能比出先后），或者 `compare` 本身会 panic，那么这个函数就可能 panic。
    ///
    /// 所有针对切片的安全函数都遵守一条始终成立的规则：即使函数发生了 panic，所有
    /// 原来的元素仍然会留在切片里，并且通过内部可变性（通过共享引用也能修改内部数据）
    /// 做出的任何可能的修改，都会体现在输入里。这保证了用于恢复的代码（例如在
    /// `Drop` 里面，或者紧跟在 `catch_unwind` 之后）仍然能访问所有原来的
    /// 元素。例如，如果这个切片属于某个 `Vec`，`Vec::drop` 方法就能
    /// 把里面包含的所有元素都清理掉。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [4, -5, 1, -3, 2];
    /// v.sort_by(|a, b| a.cmp(b));
    /// assert_eq!(v, [-5, -3, 1, 2, 4]);
    ///
    /// // reverse sorting
    /// v.sort_by(|a, b| b.cmp(a));
    /// assert_eq!(v, [4, 2, 1, -3, -5]);
    /// ```
    ///
    /// [driftsort]: https://github.com/Voultapher/driftsort
    /// [total order]: https://en.wikipedia.org/wiki/Total_order
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn sort_by<F>(&mut self, mut compare: F)
    where
        F: FnMut(&T, &T) -> Ordering,
    {
        stable_sort(self, |a, b| compare(a, b) == Less);
    }

    /// 用一个键提取函数（从每个元素里取出用来比较大小的值）给切片按升序（从小到大）排序，
    /// 并保持相等元素原来的先后顺序。
    ///
    /// 这种排序是稳定的（也就是说，不会改变相等元素的先后顺序），并且最坏情况下
    /// 所花的时间是 *O*(*m* \* *n* \* log(*n*)) 这个量级，其中键函数的耗时是 *O*(*m*)。
    ///
    /// 如果为 `K` 实现的 [`Ord`] 并不满足[全序][total order]（任意两个值都能比出先后），这个函数
    /// 可能会 panic（程序报错并中断）；即使函数正常结束，切片里的元素最终
    /// 排成什么顺序也没有明确规定。另见下面关于 panic 的说明。
    ///
    /// # <a id="current-implementation"></a>当前的实现
    ///
    /// 目前的实现基于 Orson Peters 和 Lukas Bergdoll 的 [driftsort]，它
    /// 结合了快速排序（quicksort）平均情况下速度快的优点，以及归并排序（mergesort）最坏情况下
    /// 速度快、能检测出部分已排好序的连续片段的优点。对于完全排好序或完全倒序的输入，
    /// 它能达到线性时间（所花时间和数据量成正比）。如果输入中有 k 个不同的元素，排序所需时间的期望值是 *O*(*n* \* log(*k*))。
    ///
    /// 排序时额外使用的辅助内存怎么分配，取决于输入的长度。短切片
    /// 不需要分配额外内存；中等长度的切片会分配 `self.len()` 这么多，再长的切片
    /// 再长的切片，分配的量最多就是 `self.len() / 2`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `K` 的 [`Ord`] 实现没有做到[全序][total order]（任何两个值都能比较出大小或者相等），或者
    /// [`Ord`] 的实现或键函数 `f` 引发了 panic（程序出错并中止当前操作），这个函数就可能 panic。
    ///
    /// 切片上的所有安全函数都遵守一条始终成立的规则：即使函数引发了 panic，所有
    /// 原来的元素也仍然留在切片里，而且通过内部可变性（通过共享引用也能修改内部数据）做出的任何修改，
    /// 都会在输入中体现出来。这保证了用来做恢复处理的代码（例如在
    /// `Drop` 的实现里面，或者在 `catch_unwind` 之后）仍然能访问所有原来的
    /// 元素。比如说，如果这个切片属于某个 `Vec`，那么 `Vec::drop` 方法就能
    /// 把其中包含的所有元素都清理掉。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [4i32, -5, 1, -3, 2];
    ///
    /// v.sort_by_key(|k| k.abs());
    /// assert_eq!(v, [1, 2, -3, 4, -5]);
    /// ```
    ///
    /// [driftsort]: https://github.com/Voultapher/driftsort
    /// [total order]: https://en.wikipedia.org/wiki/Total_order
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[stable(feature = "slice_sort_by_key", since = "1.7.0")]
    #[inline]
    pub fn sort_by_key<K, F>(&mut self, mut f: F)
    where
        F: FnMut(&T) -> K,
        K: Ord,
    {
        stable_sort(self, |a, b| f(a).lt(&f(b)));
    }

    /// 用键提取函数（从每个元素里取出用来比较大小的值）给切片排序，使它按从小到大的顺序排列，并保持相等元素
    /// 原本的先后顺序。
    ///
    /// 这种排序是稳定的（也就是说，不会改变相等元素之间的先后顺序），最坏情况下的时间复杂度是 *O*(*m* \* *n* + *n* \*
    /// log(*n*))，其中键函数的时间复杂度是 *O*(*m*)。
    ///
    /// 排序过程中，每个元素最多只会调用一次键函数，因为实现会用临时
    /// 存储空间记住算出来的键。至于调用键函数的
    /// 先后顺序，则没有明确规定，在以后版本的标准库中可能会改变。
    ///
    /// 如果 `K` 的 [`Ord`] 实现没有做到[全序][total order]（任何两个值都能比较出大小或者相等），这个函数
    /// 就可能 panic（程序出错并中止当前操作）；即使函数正常结束，切片中元素最终排成的
    /// 顺序也没有明确规定。另见下文关于 panic 的说明。
    ///
    /// 对于简单的键函数（例如只是读取某个属性，或者只做基本运算的函数），
    /// [`sort_by_key`](slice::sort_by_key) 可能会更快。
    ///
    /// # <a id="current-implementation"></a>当前的实现
    ///
    /// 当前的实现基于 Lukas Bergdoll 的[指令并行网络排序][ipnsort]，
    /// 它结合了随机化快速排序在平均情况下速度快的优点，以及堆排序在最坏
    /// 情况下也很快的优点，同时在完全排好序和完全倒序的输入上都能达到线性时间。
    /// 输入中有 *k* 个不同的元素时，所用时间是 *O*(*k* \* log(*n*))。它利用了
    /// CPU 中常见的超标量乱序执行能力（同时处理多条指令，执行顺序也不必和程序里写的顺序一样），
    /// 以便高效地完成这项操作。
    ///
    /// 最坏情况下，这个算法会分配一个长度等于切片长度的 `Vec<(K, usize)>`，用作临时
    /// 存储空间。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `K` 的 [`Ord`] 实现没有做到[全序][total order]（任何两个值都能比较出大小或者相等），或者
    /// [`Ord`] 的实现引发了 panic（程序出错并中止当前操作），这个函数就可能 panic。
    ///
    /// 切片上的所有安全函数都遵守一条始终成立的规则：即使函数引发了 panic，所有
    /// 原来的元素也仍然留在切片里，而且通过内部可变性（通过共享引用也能修改内部数据）做出的任何修改，
    /// 都会在输入中体现出来。这保证了用来做恢复处理的代码（例如在
    /// `Drop` 的实现里面，或者在 `catch_unwind` 之后）仍然能访问所有原来的
    /// 元素。比如说，如果这个切片属于某个 `Vec`，那么 `Vec::drop` 方法就能
    /// 把其中包含的所有元素都清理掉。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = [4i32, -5, 1, -3, 2, 10];
    ///
    /// // Strings are sorted by lexicographical order.
    /// v.sort_by_cached_key(|k| k.to_string());
    /// assert_eq!(v, [-3, -5, 1, 10, 2, 4]);
    /// ```
    ///
    /// [ipnsort]: https://github.com/Voultapher/sort-research-rs/tree/main/ipnsort
    /// [total order]: https://en.wikipedia.org/wiki/Total_order
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[stable(feature = "slice_sort_by_cached_key", since = "1.34.0")]
    #[inline]
    pub fn sort_by_cached_key<K, F>(&mut self, f: F)
    where
        F: FnMut(&T) -> K,
        K: Ord,
    {
        // Helper macro for indexing our vector by the smallest possible type, to reduce allocation.
        macro_rules! sort_by_key {
            ($t:ty, $slice:ident, $f:ident) => {{
                let mut indices: Vec<_> =
                    $slice.iter().map($f).enumerate().map(|(i, k)| (k, i as $t)).collect();
                // The elements of `indices` are unique, as they are indexed, so any sort will be
                // stable with respect to the original slice. We use `sort_unstable` here because
                // it requires no memory allocation.
                indices.sort_unstable();
                for i in 0..$slice.len() {
                    let mut index = indices[i].1;
                    while (index as usize) < i {
                        index = indices[index as usize].1;
                    }
                    indices[i].1 = index;
                    $slice.swap(i, index as usize);
                }
            }};
        }

        let len = self.len();
        if len < 2 {
            return;
        }

        // Avoids binary-size usage in cases where the alignment doesn't work out to make this
        // beneficial or on 32-bit platforms.
        let is_using_u32_as_idx_type_helpful =
            const { size_of::<(K, u32)>() < size_of::<(K, usize)>() };

        // It's possible to instantiate this for u8 and u16 but, doing so is very wasteful in terms
        // of compile-times and binary-size, the peak saved heap memory for u16 is (u8 + u16) -> 4
        // bytes * u16::MAX vs (u8 + u32) -> 8 bytes * u16::MAX, the saved heap memory is at peak
        // ~262KB.
        if is_using_u32_as_idx_type_helpful && len <= (u32::MAX as usize) {
            return sort_by_key!(u32, self, f);
        }

        sort_by_key!(usize, self, f)
    }

    /// 把 `self` 复制到一个新的 `Vec` 里。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = [10, 40, 30];
    /// let x = s.to_vec();
    /// // Here, `s` and `x` can be modified independently.
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[rustc_conversion_suggestion]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn to_vec(&self) -> Vec<T>
    where
        T: Clone,
    {
        self.to_vec_in(Global)
    }

    /// 使用指定的分配器（负责申请和释放内存的部件），把 `self` 复制到一个新的 `Vec` 里。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::alloc::System;
    ///
    /// let s = [10, 40, 30];
    /// let x = s.to_vec_in(System);
    /// // Here, `s` and `x` can be modified independently.
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn to_vec_in<A: Allocator>(&self, alloc: A) -> Vec<T, A>
    where
        T: Clone,
    {
        return T::to_vec(self, alloc);

        trait ConvertVec {
            fn to_vec<A: Allocator>(s: &[Self], alloc: A) -> Vec<Self, A>
            where
                Self: Sized;
        }

        impl<T: Clone> ConvertVec for T {
            #[inline]
            default fn to_vec<A: Allocator>(s: &[Self], alloc: A) -> Vec<Self, A> {
                struct DropGuard<'a, T, A: Allocator> {
                    vec: &'a mut Vec<T, A>,
                    num_init: usize,
                }
                impl<'a, T, A: Allocator> Drop for DropGuard<'a, T, A> {
                    #[inline]
                    fn drop(&mut self) {
                        // SAFETY:
                        // items were marked initialized in the loop below
                        unsafe {
                            self.vec.set_len(self.num_init);
                        }
                    }
                }
                let mut vec = Vec::with_capacity_in(s.len(), alloc);
                let mut guard = DropGuard { vec: &mut vec, num_init: 0 };
                let slots = guard.vec.spare_capacity_mut();
                // .take(slots.len()) is necessary for LLVM to remove bounds checks
                // and has better codegen than zip.
                for (i, b) in s.iter().enumerate().take(slots.len()) {
                    guard.num_init = i;
                    slots[i].write(b.clone());
                }
                core::mem::forget(guard);
                // SAFETY:
                // the vec was allocated and initialized above to at least this length.
                unsafe {
                    vec.set_len(s.len());
                }
                vec
            }
        }

        impl<T: TrivialClone> ConvertVec for T {
            #[inline]
            fn to_vec<A: Allocator>(s: &[Self], alloc: A) -> Vec<Self, A> {
                let len = s.len();
                let mut v = Vec::with_capacity_in(len, alloc);
                if len > 0 {
                    // SAFETY:
                    // allocated above with the capacity of `s`, and initialize to `s.len()` in
                    // ptr::copy_to_non_overlapping below.
                    unsafe {
                        s.as_ptr().copy_to_nonoverlapping(v.as_mut_ptr(), len);
                        v.set_len(len);
                    }
                }
                v
            }
        }
    }

    /// 把 `self` 转换成一个向量，既不克隆，也不分配新内存。
    ///
    /// 得到的向量还可以通过
    /// `Vec<T>` 的 `into_boxed_slice` 方法再转换回盒装切片（用盒子管理的一段连续同类型数据）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s: Box<[i32]> = Box::new([10, 40, 30]);
    /// let x = s.into_vec();
    /// // `s` cannot be used anymore because it has been converted into `x`.
    ///
    /// assert_eq!(x, vec![10, 40, 30]);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    #[inline]
    pub const fn into_vec<A: Allocator>(self: Box<Self, A>) -> Vec<T, A> {
        let len = self.len();
        let (b, alloc) = Box::into_raw_with_allocator(self);
        // SAFETY: `b` is currently allocated with `alloc` and was allocated with the
        // matching layout for an array of `T * len`, the length is equal to the capacity,
        // and the existence of a `Box<[T]>` is proof that the first `len` elements are
        // valid `T`s.
        unsafe { Vec::from_raw_parts_in(b as *mut T, len, len, alloc) }
    }

    /// 把一个切片复制 `n` 次，创建出一个向量。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果算出来的容量会溢出（超出所能表示的最大值），这个函数就会 panic（程序出错并中止当前操作）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!([1, 2].repeat(3), vec![1, 2, 1, 2, 1, 2]);
    /// ```
    ///
    /// 溢出时引发 panic：
    ///
    /// ```should_panic
    /// // this will panic at runtime
    /// b"0123456789abcdef".repeat(usize::MAX);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "repeat_generic_slice", since = "1.40.0")]
    pub fn repeat(&self, n: usize) -> Vec<T>
    where
        T: Copy,
    {
        if n == 0 {
            return Vec::new();
        }

        // If `n` is larger than zero, it can be split as
        // `n = 2^expn + rem (2^expn > rem, expn >= 0, rem >= 0)`.
        // `2^expn` is the number represented by the leftmost '1' bit of `n`,
        // and `rem` is the remaining part of `n`.

        // Using `Vec` to access `set_len()`.
        let capacity = self.len().checked_mul(n).expect("capacity overflow");
        let mut buf = Vec::with_capacity(capacity);

        // `2^expn` repetition is done by doubling `buf` `expn`-times.
        buf.extend(self);
        {
            let mut m = n >> 1;
            // If `m > 0`, there are remaining bits up to the leftmost '1'.
            while m > 0 {
                // `buf.extend(buf)`:
                // SAFETY: We're copying `len` elements after offsetting by `len`,
                // with the previous call to `extend` ensuring that the first `len`
                // elements are valid `T`s and the call to `with_capacity` ensuring
                // we have `len * n` space to write the new elements.
                // Each iteration of this loop doubles the number of initialised elements,
                // which is tracked via `m` - when `m == 0`, we've written `most_significant_bit(n)`
                // elements to the buffer.
                unsafe {
                    ptr::copy_nonoverlapping::<T>(
                        buf.as_ptr(),
                        (buf.as_mut_ptr()).add(buf.len()),
                        buf.len(),
                    );
                }
                // `buf` has capacity of `self.len() * n`.
                let buf_len = buf.len();
                // SAFETY: We initialised another `buf_len` elements above.
                unsafe { buf.set_len(buf_len * 2) };

                m >>= 1;
            }
        }

        // `rem` (`= n - 2^expn`) repetition is done by copying
        // first `rem` repetitions from `buf` itself.
        let rem_len = capacity - buf.len(); // `self.len() * rem`
        if rem_len > 0 {
            // `buf.extend(buf[0 .. rem_len])`:
            // SAFETY: We're copying `rem_len` elements after offsetting by `len`. The previous
            // looping `copy_nonoverlapping` always doubled the number of instantiated elements,
            // and so if `rem_len` was greater than `len` it would have allowed for another such
            // doubling, until such time that `rem_len < len`. Thus, the space for these remaining
            // `rem_len` elements must be preceded by more than `rem_len` previously-copied
            // elements.
            // Setting the length is correct since we've initialised the whole `capacity`-length
            // space with copies of the previous `len` elements.
            unsafe {
                // This is non-overlapping since `2^expn > rem`.
                ptr::copy_nonoverlapping::<T>(
                    buf.as_ptr(),
                    (buf.as_mut_ptr()).add(buf.len()),
                    rem_len,
                );
                // `buf.len() + rem_len` equals to `buf.capacity()` (`= self.len() * n`).
                buf.set_len(capacity);
            }
        }
        buf
    }

    /// 把一个 `T` 类型的切片压平，也就是把里面的各部分首尾相接，拼成一个单独的值 `Self::Output`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(["hello", "world"].concat(), "helloworld");
    /// assert_eq!([[1, 2], [3, 4]].concat(), [1, 2, 3, 4]);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn concat<Item: ?Sized>(&self) -> <Self as Concat<Item>>::Output
    where
        Self: Concat<Item>,
    {
        Concat::concat(self)
    }

    /// 把一个 `T` 类型的切片压平，也就是把里面的各部分首尾相接，拼成一个单独的值 `Self::Output`，并在相邻两部分之间
    /// 放入给定的分隔符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(["hello", "world"].join(" "), "hello world");
    /// assert_eq!([[1, 2], [3, 4]].join(&0), [1, 2, 0, 3, 4]);
    /// assert_eq!([[1, 2], [3, 4]].join(&[0, 0][..]), [1, 2, 0, 0, 3, 4]);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[stable(feature = "rename_connect_to_join", since = "1.3.0")]
    pub fn join<Separator>(&self, sep: Separator) -> <Self as Join<Separator>>::Output
    where
        Self: Join<Separator>,
    {
        Join::join(self, sep)
    }

    /// 把一个 `T` 类型的切片压平，也就是把里面的各部分首尾相接，拼成一个单独的值 `Self::Output`，并在相邻两部分之间
    /// 放入给定的分隔符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # #![allow(deprecated)]
    /// assert_eq!(["hello", "world"].connect(" "), "hello world");
    /// assert_eq!([[1, 2], [3, 4]].connect(&0), [1, 2, 0, 3, 4]);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[deprecated(since = "1.3.0", note = "renamed to join", suggestion = "join")]
    pub fn connect<Separator>(&self, sep: Separator) -> <Self as Join<Separator>>::Output
    where
        Self: Join<Separator>,
    {
        Join::join(self, sep)
    }
}

impl [u8] {
    /// 返回一个向量，里面放的是这个切片的一份副本，其中每个字节
    /// 都换成了它对应的 ASCII 大写形式。
    ///
    /// ASCII 字母 'a' 到 'z' 会换成 'A' 到 'Z'，
    /// 但非 ASCII 的字母保持不变。
    ///
    /// 要想就地改成大写（直接修改原来的值，而不是复制一份），请使用 [`make_ascii_uppercase`]。
    ///
    /// [`make_ascii_uppercase`]: slice::make_ascii_uppercase
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[must_use = "this returns the uppercase bytes as a new Vec, \
                  without modifying the original"]
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[inline]
    pub fn to_ascii_uppercase(&self) -> Vec<u8> {
        self.iter().map(|b| b.to_ascii_uppercase()).collect()
    }

    /// 返回一个向量，里面放的是这个切片的一份副本，其中每个字节
    /// 都换成了它对应的 ASCII 小写形式。
    ///
    /// ASCII 字母 'A' 到 'Z' 会换成 'a' 到 'z'，
    /// 但非 ASCII 的字母保持不变。
    ///
    /// 要想就地改成小写（直接修改原来的值，而不是复制一份），请使用 [`make_ascii_lowercase`]。
    ///
    /// [`make_ascii_lowercase`]: slice::make_ascii_lowercase
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[must_use = "this returns the lowercase bytes as a new Vec, \
                  without modifying the original"]
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[inline]
    pub fn to_ascii_lowercase(&self) -> Vec<u8> {
        self.iter().map(|b| b.to_ascii_lowercase()).collect()
    }
}

////////////////////////////////////////////////////////////////////////////////
// Extension traits for slices over specific kinds of data
////////////////////////////////////////////////////////////////////////////////

/// 给 [`[T]::concat`](slice::concat) 用的辅助 trait（规定类型需提供哪些能力的约定）。
///
/// 注意：`Item` 这个类型参数在这个 trait 里并没有被用到，
/// 但有了它，各个实现才能写得更加通用（能适用于更多的类型）。
/// 如果没有它，就会得到下面这个错误：
///
/// ```error
/// error[E0207]: the type parameter `T` is not constrained by the impl trait, self type, or predica
///    --> library/alloc/src/slice.rs:608:6
///     |
/// 608 | impl<T: Clone, V: Borrow<[T]>> Concat for [V] {
///     |      ^ unconstrained type parameter
/// ```
///
/// 这是因为可能存在这样的 `V` 类型：它有多个 `Borrow<[_]>` 的实现，
/// 这样就会有多个 `T` 类型都适用：
///
/// ```
/// # #[allow(dead_code)]
/// pub struct Foo(Vec<u32>, Vec<String>);
///
/// impl std::borrow::Borrow<[u32]> for Foo {
///     fn borrow(&self) -> &[u32] { &self.0 }
/// }
///
/// impl std::borrow::Borrow<[String]> for Foo {
///     fn borrow(&self) -> &[String] { &self.1 }
/// }
/// ```
#[unstable(feature = "slice_concat_trait", issue = "none", reason = "implementation detail")]
pub trait Concat<Item: ?Sized> {
    #[unstable(feature = "slice_concat_trait", issue = "none", reason = "implementation detail")]
    /// 拼接之后得到的类型
    type Output;

    /// [`[T]::concat`](slice::concat) 的实现
    #[unstable(feature = "slice_concat_trait", issue = "none", reason = "implementation detail")]
    fn concat(slice: &Self) -> Self::Output;
}

/// 给 [`[T]::join`](slice::join) 用的辅助 trait
#[unstable(feature = "slice_concat_trait", issue = "none", reason = "implementation detail")]
pub trait Join<Separator> {
    #[unstable(feature = "slice_concat_trait", issue = "none", reason = "implementation detail")]
    /// 拼接之后得到的类型
    type Output;

    /// [`[T]::join`](slice::join) 的实现
    #[unstable(feature = "slice_concat_trait", issue = "none", reason = "implementation detail")]
    fn join(slice: &Self, sep: Separator) -> Self::Output;
}

#[cfg(not(no_global_oom_handling))]
#[unstable(feature = "slice_concat_ext", issue = "none", reason = "implementation detail")]
impl<T: Clone, V: Borrow<[T]>> Concat<T> for [V] {
    type Output = Vec<T>;

    fn concat(slice: &Self) -> Vec<T> {
        let size = slice.iter().map(|slice| slice.borrow().len()).sum();
        let mut result = Vec::with_capacity(size);
        for v in slice {
            result.extend_from_slice(v.borrow())
        }
        result
    }
}

#[cfg(not(no_global_oom_handling))]
#[unstable(feature = "slice_concat_ext", issue = "none", reason = "implementation detail")]
impl<T: Clone, V: Borrow<[T]>> Join<&T> for [V] {
    type Output = Vec<T>;

    fn join(slice: &Self, sep: &T) -> Vec<T> {
        let mut iter = slice.iter();
        let first = match iter.next() {
            Some(first) => first,
            None => return vec![],
        };
        let size = slice.iter().map(|v| v.borrow().len()).sum::<usize>() + slice.len() - 1;
        let mut result = Vec::with_capacity(size);
        result.extend_from_slice(first.borrow());

        for v in iter {
            result.push(sep.clone());
            result.extend_from_slice(v.borrow())
        }
        result
    }
}

#[cfg(not(no_global_oom_handling))]
#[unstable(feature = "slice_concat_ext", issue = "none", reason = "implementation detail")]
impl<T: Clone, V: Borrow<[T]>> Join<&[T]> for [V] {
    type Output = Vec<T>;

    fn join(slice: &Self, sep: &[T]) -> Vec<T> {
        let mut iter = slice.iter();
        let first = match iter.next() {
            Some(first) => first,
            None => return vec![],
        };
        let size =
            slice.iter().map(|v| v.borrow().len()).sum::<usize>() + sep.len() * (slice.len() - 1);
        let mut result = Vec::with_capacity(size);
        result.extend_from_slice(first.borrow());

        for v in iter {
            result.extend_from_slice(sep);
            result.extend_from_slice(v.borrow())
        }
        result
    }
}

////////////////////////////////////////////////////////////////////////////////
// Standard trait implementations for slices
////////////////////////////////////////////////////////////////////////////////

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, A: Allocator> Borrow<[T]> for Vec<T, A> {
    fn borrow(&self) -> &[T] {
        &self[..]
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, A: Allocator> BorrowMut<[T]> for Vec<T, A> {
    fn borrow_mut(&mut self) -> &mut [T] {
        &mut self[..]
    }
}

// Specializable trait for implementing ToOwned::clone_into. This is
// public in the crate and has the Allocator parameter so that
// vec::clone_from use it too.
#[cfg(not(no_global_oom_handling))]
pub(crate) trait SpecCloneIntoVec<T, A: Allocator> {
    fn clone_into(&self, target: &mut Vec<T, A>);
}

#[cfg(not(no_global_oom_handling))]
impl<T: Clone, A: Allocator> SpecCloneIntoVec<T, A> for [T] {
    default fn clone_into(&self, target: &mut Vec<T, A>) {
        // drop anything in target that will not be overwritten
        target.truncate(self.len());

        // target.len <= self.len due to the truncate above, so the
        // slices here are always in-bounds.
        let (init, tail) = self.split_at(target.len());

        // reuse the contained values' allocations/resources.
        target.clone_from_slice(init);
        target.extend_from_slice(tail);
    }
}

#[cfg(not(no_global_oom_handling))]
impl<T: TrivialClone, A: Allocator> SpecCloneIntoVec<T, A> for [T] {
    fn clone_into(&self, target: &mut Vec<T, A>) {
        target.clear();
        target.extend_from_slice(self);
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Clone> ToOwned for [T] {
    type Owned = Vec<T>;

    fn to_owned(&self) -> Vec<T> {
        self.to_vec()
    }

    fn clone_into(&self, target: &mut Vec<T>) {
        SpecCloneIntoVec::clone_into(self, target);
    }
}

////////////////////////////////////////////////////////////////////////////////
// Sorting
////////////////////////////////////////////////////////////////////////////////

#[inline]
#[cfg(not(no_global_oom_handling))]
fn stable_sort<T, F>(v: &mut [T], mut is_less: F)
where
    F: FnMut(&T, &T) -> bool,
{
    sort::stable::sort::<T, F, Vec<T>>(v, &mut is_less);
}

#[cfg(not(no_global_oom_handling))]
#[unstable(issue = "none", feature = "std_internals")]
impl<T> sort::stable::BufGuard<T> for Vec<T> {
    fn with_capacity(capacity: usize) -> Self {
        Vec::with_capacity(capacity)
    }

    fn as_uninit_slice_mut(&mut self) -> &mut [MaybeUninit<T>] {
        self.spare_capacity_mut()
    }
}
