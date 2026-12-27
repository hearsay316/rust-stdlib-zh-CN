//! 针对 `Vec` 的“原地迭代并收集”特化（specialization，针对特定类型专门写的实现）
//!
//! 注意：这里讲的是 Vec 的内部细节。下面有一些小节解释的是实现
//! 细节，最好对照这个模块的源代码一起读。
//!
//! 这个模块里的特化适用于如下形式的迭代器：
//! `source.adapter().adapter().adapter().collect::<Vec<U>>()`，
//! 其中 `source` 是一个拥有数据的迭代器，它来自 [`Vec<T>`]、[`Box<[T]>`][box]（先转换成 `Vec`）
//! 或 [`BinaryHeap<T>`]；这些适配器（adapter，套在迭代器外面、改变它行为的工具）保证每一步都消耗足够多的元素，腾出空间
//! 来存放结果（这一点由 [`InPlaceIterable`] 表示），并且能穿过它们一路访问到 `source`
//! （通过 [`SourceIter`]），从而也能访问到底层分配的那块内存。
//! 最后，还要考虑对齐要求（数据在内存里的起始位置必须是某个数的倍数）和大小方面的限制；目前这是靠
//! const eval（编译期求值，在编译时就算出结果）来保证的，而不是在特化的 [`SpecFromIter`] 实现里用 trait（规定类型需要提供哪些能力的约定）约束来保证。
//!
//! [`BinaryHeap<T>`]: crate::collections::BinaryHeap
//! [box]: crate::boxed::Box
//!
//! 由此，还有一些别的集合（用来装多个值的数据结构）也能从中受益，它们在内部使用了 `collect::<Vec<_>>()`，
//! 具体是在它们的 `FromIterator` 实现里。
//!
//! 要访问底层的源迭代器，还得再经过一层间接的转手，也就是通过一个私有的
//! trait [`AsVecIntoIter`]，目的是隐藏一个实现细节：别的集合在内部可能会用
//! `vec::IntoIter`。
//!
//! 原地迭代依赖于好几个 unsafe（不安全）trait 之间的相互配合，还依赖于
//! 迭代器流水线（pipeline，数据依次经过的一连串处理步骤）中多个部分的实现细节，而且常常要把
//! 多个结构体放在一起整体推理。这是因为迭代器是各个部分相互配合着执行的，
//! 而不是由一个中央的求值器/访问者结构体来执行所有的迭代器部件。
//!
//! # <a id="reading-from-and-writing-to-the-same-allocation"></a>在同一块已分配的内存上读写
//!
//! 原地收集天生就意味着，迭代器的读取一方和写入一方
//! 用的是同一块已分配的内存。由于 `try_fold()`（[`SpecInPlaceCollect`] 里用到了它）在整个迭代期间都持有迭代器的一个引用，
//! 这就意味着，我们不能把下面这两步交错进行：
//! 读出一个值，以及取得一个用来写入的引用。所以，读取一方和写入一方都必须
//! 使用裸指针（raw pointer，不受安全检查约束的指针）。
//!
//! “写入永远不会覆盖还没读到的元素”这一点，是由 [`InPlaceIterable`] 的各项要求保证的。
//!
//! # <a id="layout-constraints"></a>布局约束
//!
//! 在不同的类型之间复用一块已分配的内存时，我们必须遵守 [`Allocator`] 的约定，
//! 也就是说，输入和输出的布局（Layout，数据在内存里的大小和排列方式）必须“对得上”。
//!
//! 让事情更复杂的是，`InPlaceIterable` 还支持把元素拆成更小的，或者合并成
//! 更大的，以便能够把数组拆散或合并。
//!
//! 归根结底，迭代器的每一步都必须在源数据里释放出足够多的*字节*，来腾出空间
//! 存放下一个要输出的元素。
//! 如果 `T` 和 `U` 大小相同，就不需要做任何修正。
//! 如果 `T` 的大小是 `U` 的整数倍，我们可以相应地把容量乘上一个数来补足。
//! 否则，以字节计算的输入容量（也就是布局）可能没法用输出的
//! `Vec<U>` 来表示。在这种情况下，会用 `alloc.shrink()` 来更新这块内存的布局。
//!
//! `T` 的对齐要求必须不小于 `U` 的对齐要求。由于对齐要求总是 2 的幂，
//! 所以 _更大_ 就意味着 _是它的整数倍_。
//!
//! 当前的具体条件请看 `in_place_collectible()`。
//!
//! 此外，这个特化对 ZST（零大小类型，也就是不占任何字节的类型）来说没有意义：没有什么重新分配内存的操作需要
//! 避免，而且它还会让指针运算变得更麻烦。
//!
//! [`Allocator`]: core::alloc::Allocator
//!
//! # <a id="drop--and-panic-safety"></a>丢弃（Drop）安全和 panic 安全
//!
//! 迭代过程可能发生 panic（程序报错并中止正常的执行流程），这就需要丢弃（drop，销毁并清理）已经写入的那部分，同时也要丢弃
//! 源数据里剩下的部分。迭代还可能留下一些没被消耗的源元素，这些元素也必须被丢弃。
//! 而所有这些丢弃操作本身又可能发生 panic，碰到这种情况，只能让这块内存泄漏掉，或者让程序中止，以免
//! 发生重复丢弃（double-drop，同一个值被清理两次）。
//!
//! 对于目标端（sink）的元素（`U`），这件事由 [`InPlaceDrop`] 守卫来处理；
//! 对于源数据里剩下的元素（`T`），则由 [`vec::IntoIter::forget_allocation_drop_remaining()`] 来处理。
//!
//! 如果丢弃任何一个剩下的源元素（`T`）时发生了 panic，那么 [`InPlaceDstDataSrcBufDrop`] 会负责丢弃
//! 已经收集好的目标端元素（`U`），并释放那块内存。
//!
//! [`vec::IntoIter::forget_allocation_drop_remaining()`]: super::IntoIter::forget_allocation_drop_remaining()
//!
//! # <a id="o1-collect"></a>O(1) 收集
//!
//! 主迭代本身还会得到进一步的特化，条件是迭代器实现了
//! [`TrustedRandomAccessNoCoerce`]，这样优化器（编译器里负责让代码跑得更快的部分）就能看出这是一个计数循环，而且只带有单个
//! [induction variable]（归纳变量）。这能把某些迭代器变成空操作（noop，什么都不用做），也就是把它们从 O(n) 降低到
//! O(1)。这项优化不太稳定，并不总能奏效，见 [#79308]
//!
//! [#79308]: https://github.com/rust-lang/rust/issues/79308
//! [induction variable]: https://en.wikipedia.org/wiki/Induction_variable
//!
//! 由于通过这个 trait 进行的无检查访问（unchecked，跳过安全检查）不会推进 `IntoIter` 的读指针，
//! 这会和上面讲的“丢弃尾部”的要求发生不健全（unsound，可能破坏内存安全规则）的相互作用。
//! 不过，由于 `IntoIter` 通常的 `Drop` 实现也会有同样的问题，
//! 所以只有当元素没有析构函数时，实现 `TrustedRandomAccessNoCoerce` 才是正确的。
//! 因此，这个隐含的要求也让这个特化可以安全地用于
//! 原地收集。
//! 注意，这里说的安全性问题，关系到 `impl Drop for IntoIter` 写得对不对，
//! 而不是关系到 `InPlaceIterable` 所给出的保证。
//!
//! # <a id="adapter-implementations"></a>适配器的实现
//!
//! 适配器必须满足的不变量（正常情况下始终要成立的规则）在 [`SourceIter`] 和 [`InPlaceIterable`] 里有文档说明，
//! 但要把它们弄对可能相当微妙，原因有好几个，而且其中有些并不是局部的原因（出在别处的代码上）。
//! 举例来说，为 [`Peekable`] 实现 `InPlaceIterable` 本来是行得通的，
//! 只不过它是有状态的，而且可以克隆；`IntoIter` 的克隆实现会缩短底层的那块已分配内存，
//! 这意味着，如果先窥探（peek）过这个迭代器，然后又克隆了它，可用的空间就
//! 不够了，这样就破坏了一条不变量（[#85322]）。
//!
//! [#85322]: https://github.com/rust-lang/rust/issues/85322
//! [`Peekable`]: core::iter::Peekable
//!
//!
//! # <a id="examples"></a>示例
//!
//! 下面是一些会被这个特化优化的情况，更多例子可以在 `Vec` 的
//! 基准测试（benchmark，用来测量速度的测试）里找到：
//!
//! ```rust
//! # #[allow(dead_code)]
//! /// Converts a usize vec into an isize one.
//! pub fn cast(vec: Vec<usize>) -> Vec<isize> {
//!   // Does not allocate, free or panic. On optlevel>=2 it does not loop.
//!   // Of course this particular case could and should be written with `into_raw_parts` and
//!   // `from_raw_parts` instead.
//!   vec.into_iter().map(|u| u as isize).collect()
//! }
//! ```
//!
//! ```rust
//! # #[allow(dead_code)]
//! /// Drops remaining items in `src` and if the layouts of `T` and `U` match it
//! /// returns an empty Vec backed by the original allocation. Otherwise it returns a new
//! /// empty vec.
//! pub fn recycle_allocation<T, U>(src: Vec<T>) -> Vec<U> {
//!   src.into_iter().filter_map(|_| None).collect()
//! }
//! ```
//!
//! ```rust
//! let vec = vec![13usize; 1024];
//! let _ = vec.into_iter()
//!   .enumerate()
//!   .filter_map(|(idx, val)| if idx % 2 == 0 { Some(val+idx) } else {None})
//!   .collect::<Vec<_>>();
//!
//! // is equivalent to the following, but doesn't require bounds checks
//!
//! let mut vec = vec![13usize; 1024];
//! let mut write_idx = 0;
//! for idx in 0..vec.len() {
//!    if idx % 2 == 0 {
//!       vec[write_idx] = vec[idx] + idx;
//!       write_idx += 1;
//!    }
//! }
//! vec.truncate(write_idx);
//! ```

use core::alloc::{Allocator, Layout};
use core::iter::{InPlaceIterable, SourceIter, TrustedRandomAccessNoCoerce};
use core::marker::PhantomData;
use core::mem::{self, ManuallyDrop, SizedTypeProperties};
use core::num::NonZero;
use core::ptr;

use super::{InPlaceDrop, InPlaceDstDataSrcBufDrop, SpecFromIter, SpecFromIterNested, Vec};
use crate::alloc::{Global, handle_alloc_error};

const fn in_place_collectible<DEST, SRC>(
    step_merge: Option<NonZero<usize>>,
    step_expand: Option<NonZero<usize>>,
) -> bool {
    // Require matching alignments because an alignment-changing realloc is inefficient on many
    // system allocators and better implementations would require the unstable Allocator trait.
    if const { SRC::IS_ZST || DEST::IS_ZST || align_of::<SRC>() != align_of::<DEST>() } {
        return false;
    }

    match (step_merge, step_expand) {
        (Some(step_merge), Some(step_expand)) => {
            // At least N merged source items -> at most M expanded destination items
            // e.g.
            // - 1 x [u8; 4] -> 4x u8, via flatten
            // - 4 x u8 -> 1x [u8; 4], via array_chunks
            size_of::<SRC>() * step_merge.get() >= size_of::<DEST>() * step_expand.get()
        }
        // Fall back to other from_iter impls if an overflow occurred in the step merge/expansion
        // tracking.
        _ => false,
    }
}

const fn needs_realloc<SRC, DEST>(src_cap: usize, dst_cap: usize) -> bool {
    if const { align_of::<SRC>() != align_of::<DEST>() } {
        // FIXME(const-hack): use unreachable! once that works in const
        panic!("in_place_collectible() prevents this");
    }

    // If src type size is an integer multiple of the destination type size then
    // the caller will have calculated a `dst_cap` that is an integer multiple of
    // `src_cap` without remainder.
    if const {
        let src_sz = size_of::<SRC>();
        let dest_sz = size_of::<DEST>();
        dest_sz != 0 && src_sz % dest_sz == 0
    } {
        return false;
    }

    // type layouts don't guarantee a fit, so do a runtime check to see if
    // the allocations happen to match
    src_cap > 0 && src_cap * size_of::<SRC>() != dst_cap * size_of::<DEST>()
}

/// 它给源类型提供了一个简写，因为 Rust 里没有局部类型别名（type alias，给类型起的另一个名字）这种东西。
#[rustc_specialization_trait]
trait InPlaceCollect: SourceIter<Source: AsVecIntoIter> + InPlaceIterable {
    type Src;
}

impl<T> InPlaceCollect for T
where
    T: SourceIter<Source: AsVecIntoIter> + InPlaceIterable,
{
    type Src = <<T as SourceIter>::Source as AsVecIntoIter>::Item;
}

impl<T, I> SpecFromIter<T, I> for Vec<T>
where
    I: Iterator<Item = T> + InPlaceCollect,
    <I as SourceIter>::Source: AsVecIntoIter,
{
    default fn from_iter(iterator: I) -> Self {
        // Select the implementation in const eval to avoid codegen of the dead branch to improve compile times.
        let fun: fn(I) -> Vec<T> = const {
            // See "Layout constraints" section in the module documentation. We use const conditions here
            // since these conditions currently cannot be expressed as trait bounds
            if in_place_collectible::<T, I::Src>(I::MERGE_BY, I::EXPAND_BY) {
                from_iter_in_place
            } else {
                // fallback
                SpecFromIterNested::<T, I>::from_iter
            }
        };

        fun(iterator)
    }
}

fn from_iter_in_place<I, T>(mut iterator: I) -> Vec<T>
where
    I: Iterator<Item = T> + InPlaceCollect,
    <I as SourceIter>::Source: AsVecIntoIter,
{
    // ignore-tidy-undocumented-unsafe
    let (src_buf, src_ptr, src_cap, mut dst_buf, dst_end, dst_cap) = unsafe {
        let inner = iterator.as_inner().as_into_iter();
        (
            inner.buf,
            inner.ptr,
            inner.cap,
            inner.buf.cast::<T>(),
            inner.end as *const T,
            // SAFETY: the multiplication can not overflow, since `inner.cap * size_of::<I::SRC>()` is the size of the allocation.
            inner.cap.unchecked_mul(size_of::<I::Src>()) / size_of::<T>(),
        )
    };

    // SAFETY: `dst_buf` and `dst_end` are the start and end of the buffer.
    let len = unsafe {
        SpecInPlaceCollect::collect_in_place(&mut iterator, dst_buf.as_ptr() as *mut T, dst_end)
    };

    // ignore-tidy-undocumented-unsafe
    let src = unsafe { iterator.as_inner().as_into_iter() };
    // check if SourceIter contract was upheld
    // caveat: if they weren't we might not even make it to this point
    debug_assert_eq!(src_buf, src.buf);
    // check InPlaceIterable contract. This is only possible if the iterator advanced the
    // source pointer at all. If it uses unchecked access via TrustedRandomAccess
    // then the source pointer will stay in its initial position and we can't use it as reference
    if src.ptr != src_ptr {
        debug_assert!(
            // ignore-tidy-undocumented-unsafe
            unsafe { dst_buf.add(len).cast() } <= src.ptr,
            "InPlaceIterable contract violation, write pointer advanced beyond read pointer"
        );
    }

    // The ownership of the source allocation and the new `T` values is temporarily moved into `dst_guard`.
    // This is safe because
    // * `forget_allocation_drop_remaining` immediately forgets the allocation
    // before any panic can occur in order to avoid any double free, and then proceeds to drop
    // any remaining values at the tail of the source.
    // * the shrink either panics without invalidating the allocation, aborts or
    //   succeeds. In the last case we disarm the guard.
    //
    // Note: This access to the source wouldn't be allowed by the TrustedRandomIteratorNoCoerce
    // contract (used by SpecInPlaceCollect below). But see the "O(1) collect" section in the
    // module documentation why this is ok anyway.
    let dst_guard =
        InPlaceDstDataSrcBufDrop { ptr: dst_buf, len, src_cap, src: PhantomData::<I::Src> };
    src.forget_allocation_drop_remaining();

    // Adjust the allocation if the source had a capacity in bytes that wasn't a multiple
    // of the destination type size.
    // Since the discrepancy should generally be small this should only result in some
    // bookkeeping updates and no memmove.
    if needs_realloc::<I::Src, T>(src_cap, dst_cap) {
        let alloc = Global;
        debug_assert_ne!(src_cap, 0);
        debug_assert_ne!(dst_cap, 0);
        // ignore-tidy-undocumented-unsafe
        unsafe {
            // The old allocation exists, therefore it must have a valid layout.
            let src_align = align_of::<I::Src>();
            let src_size = size_of::<I::Src>().unchecked_mul(src_cap);
            let old_layout = Layout::from_size_align_unchecked(src_size, src_align);

            // The allocation must be equal or smaller for in-place iteration to be possible
            // therefore the new layout must be ≤ the old one and therefore valid.
            let dst_align = align_of::<T>();
            let dst_size = size_of::<T>().unchecked_mul(dst_cap);
            let new_layout = Layout::from_size_align_unchecked(dst_size, dst_align);

            let result = alloc.shrink(dst_buf.cast(), old_layout, new_layout);
            let Ok(reallocated) = result else { handle_alloc_error(new_layout) };
            dst_buf = reallocated.cast::<T>();
        }
    } else {
        debug_assert_eq!(src_cap * size_of::<I::Src>(), dst_cap * size_of::<T>());
    }

    mem::forget(dst_guard);

    // ignore-tidy-undocumented-unsafe
    unsafe { Vec::from_parts(dst_buf, len, dst_cap) }
}

fn write_in_place_with_drop<T>(
    src_end: *const T,
) -> impl FnMut(InPlaceDrop<T>, T) -> Result<InPlaceDrop<T>, !> {
    move |mut sink, item| {
        // the InPlaceIterable contract cannot be verified precisely here since
        // try_fold has an exclusive reference to the source pointer
        // all we can do is check if it's still in range
        debug_assert!(sink.dst as *const _ <= src_end, "InPlaceIterable contract violation");
        // ignore-tidy-undocumented-unsafe
        unsafe {
            ptr::write(sink.dst, item);
            // Since this executes user code which can panic we have to bump the pointer
            // after each step.
            sink.dst = sink.dst.add(1);
        }
        Ok(sink)
    }
}

/// 一个辅助 trait，用来存放“原地迭代并收集”循环的各个特化实现
trait SpecInPlaceCollect<T, I>: Iterator<Item = T> {
    /// 把迭代器（`self`）收集到目标缓冲区（`dst`）里，并返回收集到的元素
    /// 个数。`end` 是这块已分配内存里最后一个可写入的元素，用来做边界检查。
    ///
    /// 这个方法是经过特化的，它的其中一个实现会调用
    /// `Iterator::__iterator_get_unchecked`，并且给它加上了 `TrustedRandomAccessNoCoerce` 这个约束，
    /// 约束的对象是 `I`。这意味着，调用这个方法的人必须把
    /// 那个 trait 的安全条件考虑进去。
    unsafe fn collect_in_place(&mut self, dst: *mut T, end: *const T) -> usize;
}

impl<T, I> SpecInPlaceCollect<T, I> for I
where
    I: Iterator<Item = T>,
{
    #[inline]
    default unsafe fn collect_in_place(&mut self, dst_buf: *mut T, end: *const T) -> usize {
        // use try-fold since
        // - it vectorizes better for some iterator adapters
        // - unlike most internal iteration methods, it only takes a &mut self
        // - it lets us thread the write pointer through its innards and get it back in the end
        let sink = InPlaceDrop { inner: dst_buf, dst: dst_buf };
        let sink =
            self.try_fold::<_, _, Result<_, !>>(sink, write_in_place_with_drop(end)).into_ok();
        // iteration succeeded, don't drop head
        // ignore-tidy-undocumented-unsafe
        unsafe { ManuallyDrop::new(sink).dst.offset_from_unsigned(dst_buf) }
    }
}

impl<T, I> SpecInPlaceCollect<T, I> for I
where
    I: Iterator<Item = T> + TrustedRandomAccessNoCoerce,
{
    #[inline]
    unsafe fn collect_in_place(&mut self, dst_buf: *mut T, end: *const T) -> usize {
        let len = self.size();
        let mut drop_guard = InPlaceDrop { inner: dst_buf, dst: dst_buf };
        for i in 0..len {
            // SAFETY: InplaceIterable contract guarantees that for every element we read
            // one slot in the underlying storage will have been freed up and we can immediately
            // write back the result.
            unsafe {
                let dst = dst_buf.add(i);
                debug_assert!(dst as *const _ <= end, "InPlaceIterable contract violation");
                ptr::write(dst, self.__iterator_get_unchecked(i));
                // Since this executes user code which can panic we have to bump the pointer
                // after each step.
                drop_guard.dst = dst.add(1);
            }
        }
        mem::forget(drop_guard);
        len
    }
}

/// 为原地迭代特化服务的内部辅助 trait。
///
/// 目前只有 [`vec::IntoIter`]（它返回一个指向自己的引用）和
/// [`binary_heap::IntoIter`]（它返回一个指向自己内部表示的引用）实现了这个 trait。
///
/// 由于这是一个内部 trait，它能隐藏一个实现细节：`binary_heap::IntoIter`
/// 在内部使用的是 `vec::IntoIter`。
///
/// [`vec::IntoIter`]: super::IntoIter
/// [`binary_heap::IntoIter`]: crate::collections::binary_heap::IntoIter
///
/// # <a id="safety"></a>安全要求
///
/// 原地迭代（直接在原来的那块内存上一边读一边写）依赖 `vec::IntoIter` 的一些实现细节，其中最要紧的是：
/// 它在迭代过程中不会创建指向整块已分配内存的引用，只会用到裸指针（不带普通引用的安全保证的指针）
#[rustc_specialization_trait]
pub(crate) unsafe trait AsVecIntoIter {
    type Item;
    fn as_into_iter(&mut self) -> &mut super::IntoIter<Self::Item>;
}
