#![unstable(feature = "raw_vec_internals", reason = "unstable const warnings", issue = "none")]
#![cfg_attr(test, allow(dead_code))]

// Note: This module is also included in the alloctests crate using #[path] to
// run the tests. See the comment there for an explanation why this is the case.

use core::marker::{Destruct, PhantomData};
use core::mem::{Alignment, ManuallyDrop, MaybeUninit, SizedTypeProperties};
use core::panic::UnwindSafe;
use core::ptr::{self, NonNull};
use core::{cmp, hint};

#[cfg(not(no_global_oom_handling))]
use crate::alloc::handle_alloc_error;
use crate::alloc::{Allocator, Global, Layout};
use crate::boxed::Box;
use crate::collections::TryReserveError;
use crate::collections::TryReserveErrorKind::*;

#[cfg(test)]
mod tests;

// One central function responsible for reporting capacity overflows. This'll
// ensure that the code generation related to these panics is minimal as there's
// only one location which panics rather than a bunch throughout the module.
#[cfg(not(no_global_oom_handling))]
#[cfg_attr(not(panic = "immediate-abort"), inline(never))]
const fn capacity_overflow() -> ! {
    panic!("capacity overflow");
}

enum AllocInit {
    /// 新内存中的内容是未初始化的。
    Uninitialized,
    #[cfg(not(no_global_oom_handling))]
    /// 保证新内存全部为零。
    Zeroed,
}

type Cap = core::num::niche_types::UsizeNoHighBit;

// SAFETY: 0 *definitely* is less than isize::MAX.
const ZERO_CAP: Cap = unsafe { Cap::new_unchecked(0) };

/// `Cap(cap)`；不过如果 `T` 是零大小类型（ZST，不占内存的类型），那就是 `Cap::ZERO`。
///
/// # <a id="safety-cap-must-be--isizemax"></a>安全要求：cap 必须小于等于 `isize::MAX`。
const unsafe fn new_cap<T>(cap: usize) -> Cap {
    // SAFETY: Upheld by caller.
    if T::IS_ZST { ZERO_CAP } else { unsafe { Cap::new_unchecked(cap) } }
}

/// 一个底层工具，用来更顺手地分配、重新分配和释放
/// 堆上的一块内存缓冲区，不用操心其中的各种边界情况（corner case，少见但容易漏掉的特殊情况）。
/// 这个类型非常适合用来构建你自己的数据结构，比如 Vec 和 VecDeque。
/// 具体来说：
///
/// * 对零大小类型（ZST，不占内存的类型），会给出 `NonNull::dangling()`。
/// * 对长度为零的分配，会给出 `NonNull::dangling()`。
/// * 避免释放 `NonNull::dangling()`。
/// * 能捕获容量计算中的所有溢出（把它们变成“capacity overflow（容量溢出）” panic）。
/// * 防止在 32 位系统上分配超过 `isize::MAX` 个字节。
/// * 为大于 `isize::MAX` 的容量提供了空位（niche，类型里用不到的取值，编译器可以拿它做优化）。
/// * 防止你的长度发生溢出。
/// * 对于可能失败（fallible）的分配，会调用 `handle_alloc_error`。
/// * 当且仅当 `(T, A)` 实现了 `Send`、`Sync` 和 `UnwindSafe` 时，它才实现这些 trait。
/// * 带有 `PhantomData<T>`，以保证自动 trait（满足条件就会自动实现的约定）和 `may_dangle` 方面的正确性。
/// * 利用分配器返回的多余空间，用上可用的最大容量。
///
/// 这个类型完全不会去查看它所管理的内存。被丢弃（drop）时，它*一定*会
/// 释放它占用的内存，但*不会*尝试对内容做 drop（销毁并清理）。至于 `RawVec`
/// 里实际*存放*的东西，就要由 `RawVec` 的使用者自己负责了。
///
/// 注意，零大小类型（不占内存的类型）的多余容量总是无限大，所以 `capacity()` 总是返回
/// `usize::MAX`。因此，把这个类型先转成别的类型再转回来时要小心，也就是和
/// `Box<[T]>` 互转时，因为这时 `capacity()` 给出的不会是长度。
#[allow(missing_debug_implementations)]
pub(crate) struct RawVec<T, A: Allocator = Global> {
    inner: RawVecInner<A>,
    _marker: PhantomData<T>,
}

/// 和 `RawVec` 类似，但它的泛型参数只有分配器（申请和归还内存的部件），没有元素类型。
///
/// 因此，所有方法都需要把内存布局（类型的大小和对齐方式）作为参数传进来。
///
/// 这样分开以后，需要单态化（为每种具体类型单独生成一份代码）的代码量就少了，
/// 因为大多数操作并不需要实际的类型，只需要它的内存布局。
#[allow(missing_debug_implementations)]
struct RawVecInner<A: Allocator = Global> {
    ptr: NonNull<u8>,
    /// 从不用于 ZST（零大小类型）；那种情况下，由 `capacity()` 负责返回 usize::MAX。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `cap` 必须在 `0..=isize::MAX` 范围内。
    cap: Cap,
    alloc: A,
}

// FIXME: Consider moving these impls to `RawVec`, once #162850 is resolved.
unsafe impl<A: Allocator + Send> Send for RawVecInner<A> {}
unsafe impl<A: Allocator + Sync> Sync for RawVecInner<A> {}
impl<A: Allocator + UnwindSafe> UnwindSafe for RawVecInner<A> {}

impl<T> RawVec<T, Global> {
    /// 创建容量尽可能大的 `RawVec`（在系统堆上，即程序动态分配内存的地方），
    /// 而不分配内存。如果 `T` 的大小大于零，这会创建一个容量为
    /// `0` 的 `RawVec`。如果 `T` 是零大小类型，那么这会创建一个容量为
    /// `usize::MAX` 的 `RawVec`。这个方法适合用来实现
    /// 延迟分配（等到真正需要时才分配内存）。
    #[must_use]
    pub(crate) const fn new() -> Self {
        Self::new_in(Global)
    }

    /// 创建一个 `RawVec`（在系统堆上），它恰好具有
    /// `[T; capacity]` 所需的容量和对齐要求。这个方法
    /// 等价于调用 `RawVec::new`，条件是 `capacity` 为 `0`，或者 `T` 是
    /// 零大小类型。注意，如果 `T` 是零大小类型，这意味着你得到的*不会*是
    /// 一个具有所请求容量的 `RawVec`。
    ///
    /// `try_with_capacity` 的不会失败的版本
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果请求的容量超过 `isize::MAX` 字节，就会 panic（异常中断）。
    ///
    /// # <a id="aborts"></a>程序中止的情况
    ///
    /// 内存不足（OOM）时中止程序。
    #[cfg(not(any(no_global_oom_handling, test)))]
    #[must_use]
    #[inline]
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        Self { inner: RawVecInner::with_capacity(capacity, T::LAYOUT), _marker: PhantomData }
    }

    /// 和 `with_capacity` 类似，但保证缓冲区全部清零。
    #[cfg(not(any(no_global_oom_handling, test)))]
    #[must_use]
    #[inline]
    pub(crate) fn with_capacity_zeroed(capacity: usize) -> Self {
        Self {
            inner: RawVecInner::with_capacity_zeroed_in(capacity, Global, T::LAYOUT),
            _marker: PhantomData,
        }
    }
}

impl RawVecInner<Global> {
    #[cfg(not(any(no_global_oom_handling, test)))]
    #[must_use]
    #[inline]
    fn with_capacity(capacity: usize, elem_layout: Layout) -> Self {
        match Self::try_allocate_in(capacity, AllocInit::Uninitialized, Global, elem_layout) {
            Ok(res) => res,
            Err(err) => handle_error(err),
        }
    }
}

// Tiny Vecs are dumb. Skip to:
// - 8 if the element size is 1, because any heap allocator is likely
//   to round up a request of less than 8 bytes to at least 8 bytes.
// - 4 if elements are moderate-sized (<= 1 KiB).
// - 1 otherwise, to avoid wasting too much space for very short Vecs.
const fn min_non_zero_cap(size: usize) -> usize {
    if size == 1 {
        8
    } else if size <= 1024 {
        4
    } else {
        1
    }
}

#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
#[rustfmt::skip] // FIXME(fee1-dead): temporary measure before rustfmt is bumped
const impl<T, A: [const] Allocator + [const] Destruct> RawVec<T, A> {
    /// 和 `with_capacity` 类似，但可以通过参数选择
    /// 返回的 `RawVec` 使用哪个分配器。
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    pub(crate) fn with_capacity_in(capacity: usize, alloc: A) -> Self {
        Self {
            inner: RawVecInner::with_capacity_in(capacity, alloc, T::LAYOUT),
            _marker: PhantomData,
        }
    }

    /// `self.reserve(len, 1)` 的一个专门版本，它要求调用者
    /// 保证 `len == self.capacity()`。
    #[cfg(not(no_global_oom_handling))]
    #[inline(never)]
    pub(crate) fn grow_one(&mut self) {
        // SAFETY: All calls on self.inner pass T::LAYOUT as the elem_layout
        unsafe { self.inner.grow_one(T::LAYOUT) }
    }
}

impl<T, A: Allocator> RawVec<T, A> {
    #[cfg(not(no_global_oom_handling))]
    pub(crate) const MIN_NON_ZERO_CAP: usize = min_non_zero_cap(size_of::<T>());

    /// 和 `new` 类似，但可以通过参数选择
    /// 返回的 `RawVec` 使用哪个分配器。
    #[inline]
    pub(crate) const fn new_in(alloc: A) -> Self {
        // Check assumption made in `current_memory`
        const { assert!(T::LAYOUT.size() % T::LAYOUT.align() == 0) };
        Self { inner: RawVecInner::new_in(alloc, Alignment::of::<T>()), _marker: PhantomData }
    }

    /// 和 `try_with_capacity` 类似，但可以通过参数选择
    /// 返回的 `RawVec` 使用哪个分配器。
    #[inline]
    pub(crate) fn try_with_capacity_in(capacity: usize, alloc: A) -> Result<Self, TryReserveError> {
        match RawVecInner::try_with_capacity_in(capacity, alloc, T::LAYOUT) {
            Ok(inner) => Ok(Self { inner, _marker: PhantomData }),
            Err(e) => Err(e),
        }
    }

    /// 和 `with_capacity_zeroed` 类似，但可以通过参数选择
    /// 返回的 `RawVec` 使用哪个分配器。
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    pub(crate) fn with_capacity_zeroed_in(capacity: usize, alloc: A) -> Self {
        Self {
            inner: RawVecInner::with_capacity_zeroed_in(capacity, alloc, T::LAYOUT),
            _marker: PhantomData,
        }
    }

    /// 把整个缓冲区转换成 `Box<[MaybeUninit<T>]>`，长度为指定的 `len`。
    ///
    /// 注意，之前可能对 `cap` 做过的任何更改，
    /// 这里都会正确地还原。（详情见本类型的说明。）
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * `len` 必须大于或等于最近一次请求的容量，并且
    /// * `len` 必须小于或等于 `self.capacity()`。
    ///
    /// 注意，请求的容量和 `self.capacity()` 可能不同，因为
    /// 分配器可能多分配一些，返回比请求更大的内存块。
    pub(crate) unsafe fn into_box(self, len: usize) -> Box<[MaybeUninit<T>], A> {
        // Sanity-check one half of the safety requirement (we cannot check the other half).
        debug_assert!(
            len <= self.capacity(),
            "`len` must be smaller than or equal to `self.capacity()`"
        );

        let me = ManuallyDrop::new(self);
        let slice = me.ptr().cast::<MaybeUninit<T>>().cast_slice(len);
        // SAFETY: `slice` is a valid pointer for `len` `T`s, and the
        // above `ManuallyDrop` ensures that the destructor of `me` which
        // would free the allocation is never run. The caller upholds that
        // `len` meets or exceeds the last requested capacity, ensuring that
        // the layout generated when dropping the resulting `Box` fits the
        // allocation the `RawVec` created.
        //
        // Moving the allocator out of `me.inner` is also sound since it is
        // never accessed after this point.
        unsafe { Box::from_raw_in(slice, ptr::read(&me.inner.alloc)) }
    }

    /// 用一个指针、容量和分配器重新还原出一个 `RawVec`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `ptr` 必须是已经分配好的内存（通过给定的分配器 `alloc` 分配），并且容量就是给定的
    /// `capacity`。
    /// 对于大小不为零的类型，`capacity` 不能超过 `isize::MAX`。
    /// （这只在 32 位系统上才需要担心。）对于 ZST（零大小类型），容量会被忽略。
    /// 如果 `ptr` 和 `capacity` 来自通过 `alloc` 创建的 `RawVec`，
    /// 那么这一点是有保证的。
    #[inline]
    pub(crate) const unsafe fn from_raw_parts_in(ptr: *mut T, capacity: usize, alloc: A) -> Self {
        // SAFETY: Precondition passed to the caller
        unsafe {
            let ptr = ptr.cast();
            let capacity = new_cap::<T>(capacity);
            Self {
                inner: RawVecInner::from_raw_parts_in(ptr, capacity, alloc),
                _marker: PhantomData,
            }
        }
    }

    /// 一个便捷方法，把 [`RawVec::from_raw_parts_in`] 中“指针不为空”这一前提条件提取了出来。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 见 [`RawVec::from_raw_parts_in`]。
    #[inline]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    pub(crate) const unsafe fn from_nonnull_in(ptr: NonNull<T>, capacity: usize, alloc: A) -> Self {
        // SAFETY: Precondition passed to the caller
        unsafe {
            let ptr = ptr.cast();
            let capacity = new_cap::<T>(capacity);
            Self { inner: RawVecInner::from_nonnull_in(ptr, capacity, alloc), _marker: PhantomData }
        }
    }

    /// 获取指向这块已分配内存开头的裸指针（直接指向内存地址的指针）。注意，如果
    /// `capacity == 0` 或者 `T` 是零大小类型，它就是 `NonNull::dangling()`。在前一种情况下，你必须
    /// 小心。
    #[inline]
    pub(crate) const fn ptr(&self) -> *mut T {
        self.inner.ptr()
    }

    #[inline]
    pub(crate) const fn non_null(&self) -> NonNull<T> {
        self.inner.non_null()
    }

    /// 获取这块已分配内存的容量。
    ///
    /// 如果 `T` 是零大小类型，它总是 `usize::MAX`。
    #[inline]
    pub(crate) const fn capacity(&self) -> usize {
        self.inner.capacity(size_of::<T>())
    }

    /// 返回一个共享引用，指向支撑这个 `RawVec` 的分配器。
    #[inline]
    pub(crate) const fn allocator(&self) -> &A {
        self.inner.allocator()
    }

    /// 确保缓冲区至少有足够的空间放下 `len +
    /// additional` 个元素。如果现有的容量不够，就会
    /// 重新分配足够的内存，再加上一些宽裕的余量，以便得到均摊的
    /// *O*(1) 行为（把偶尔的大开销摊到每次操作上，平均每次用时接近常数）。如果这样做会让它自己
    /// 不必要地 panic（异常中断），它就会限制这种做法。
    ///
    /// 如果 `len` 超过了 `self.capacity()`，这个函数可能实际上分配不到
    /// 所请求的空间。这本身其实不算内存不安全，但
    /// *你*写的、依赖这个函数行为的 unsafe 代码可能会出问题。
    ///
    /// 它非常适合用来实现像 `extend` 这样一次压入一大批元素的操作。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新容量超过 `isize::MAX` _字节_，就会 panic。
    ///
    /// # <a id="aborts"></a>程序中止的情况
    ///
    /// 内存不足（OOM）时中止程序。
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    pub(crate) fn reserve(&mut self, len: usize, additional: usize) {
        // SAFETY: All calls on self.inner pass T::LAYOUT as the elem_layout
        unsafe { self.inner.reserve(len, additional, T::LAYOUT) }
    }

    /// 和 `reserve` 相同，但出错时直接返回，而不是 panic 或中止程序。
    pub(crate) fn try_reserve(
        &mut self,
        len: usize,
        additional: usize,
    ) -> Result<(), TryReserveError> {
        // SAFETY: All calls on self.inner pass T::LAYOUT as the elem_layout
        unsafe { self.inner.try_reserve(len, additional, T::LAYOUT) }
    }

    /// 确保缓冲区至少有足够的空间放下 `len +
    /// additional` 个元素。如果现有空间不够，就会重新分配，
    /// 而且只分配刚好够用的最少内存。通常这会恰好是
    /// 所需的数量，不过原则上分配器
    /// 完全可以给出比我们请求更多的内存。
    ///
    /// 如果 `len` 超过了 `self.capacity()`，这个函数可能实际上分配不到
    /// 所请求的空间。这本身其实不算内存不安全，但依赖这个函数行为的 unsafe 代码，
    /// 如果是*你*写的，就可能会出问题。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新容量超过 `isize::MAX` _字节_，就会 panic。
    ///
    /// # <a id="aborts"></a>程序中止的情况
    ///
    /// 内存不足（OOM）时中止程序。
    #[cfg(not(no_global_oom_handling))]
    pub(crate) fn reserve_exact(&mut self, len: usize, additional: usize) {
        // SAFETY: All calls on self.inner pass T::LAYOUT as the elem_layout
        unsafe { self.inner.reserve_exact(len, additional, T::LAYOUT) }
    }

    /// 和 `reserve_exact` 相同，但出错时直接返回，而不是 panic 或中止程序。
    pub(crate) fn try_reserve_exact(
        &mut self,
        len: usize,
        additional: usize,
    ) -> Result<(), TryReserveError> {
        // SAFETY: All calls on self.inner pass T::LAYOUT as the elem_layout
        unsafe { self.inner.try_reserve_exact(len, additional, T::LAYOUT) }
    }

    /// 把缓冲区缩小到指定的容量。如果给定的数量
    /// 是 0，就实际上完全释放内存。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果给定的数量*大于*当前容量，就会 panic。
    ///
    /// # <a id="aborts"></a>程序中止的情况
    ///
    /// 内存不足（OOM）时中止程序。
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    pub(crate) fn shrink_to_fit(&mut self, cap: usize) {
        // SAFETY: All calls on self.inner pass T::LAYOUT as the elem_layout
        unsafe { self.inner.shrink_to_fit(cap, T::LAYOUT) }
    }

    /// 把缓冲区缩小到指定的容量。如果给定的数量
    /// 是 0，就实际上完全释放内存。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果分配器无法缩小这块已分配的内存，这个函数会返回错误。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果给定的数量*大于*当前容量，就会 panic。
    #[inline]
    pub(crate) fn try_shrink_to_fit(&mut self, cap: usize) -> Result<(), TryReserveError> {
        // SAFETY: Layout is valid for T.
        unsafe { self.inner.try_shrink_to_fit(cap, T::LAYOUT) }
    }
}

#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
const unsafe impl<#[may_dangle] T, A: [const] Allocator + [const] Destruct> Drop for RawVec<T, A> {
    /// 释放 `RawVec` 拥有的内存，但*不会*尝试对它的内容做 drop（销毁并清理）。
    fn drop(&mut self) {
        // SAFETY: We are in a Drop impl, self.inner will not be used again.
        unsafe { self.inner.deallocate(T::LAYOUT) }
    }
}

#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
#[rustfmt::skip] // FIXME(fee1-dead): temporary measure before rustfmt is bumped
const impl<A: [const] Allocator + [const] Destruct> RawVecInner<A> {
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    fn with_capacity_in(capacity: usize, alloc: A, elem_layout: Layout) -> Self {
        match Self::try_allocate_in(capacity, AllocInit::Uninitialized, alloc, elem_layout) {
            Ok(this) => {
                // SAFETY: We already allocated at least `capacity`.
                unsafe {
                    // Make it more obvious that a subsequent Vec::reserve(capacity) will not allocate.
                    hint::assert_unchecked(!this.needs_to_grow(0, capacity, elem_layout));
                }
                this
            }
            Err(err) => handle_error(err),
        }
    }

    fn try_allocate_in(
        capacity: usize,
        init: AllocInit,
        alloc: A,
        elem_layout: Layout,
    ) -> Result<Self, TryReserveError> {
        // We avoid `unwrap_or_else` here because it bloats the amount of
        // LLVM IR generated.
        let layout = match layout_array(capacity, elem_layout) {
            Ok(layout) => layout,
            Err(_) => return Err(CapacityOverflow.into()),
        };

        // Don't allocate here because `Drop` will not deallocate when `capacity` is 0.
        if layout.size() == 0 {
            return Ok(Self::new_in(alloc, elem_layout.alignment()));
        }

        let result = match init {
            AllocInit::Uninitialized => alloc.allocate(layout),
            #[cfg(not(no_global_oom_handling))]
            AllocInit::Zeroed => alloc.allocate_zeroed(layout),
        };
        let ptr = match result {
            Ok(ptr) => ptr,
            Err(_) => return Err(AllocError { layout, non_exhaustive: () }.into()),
        };

        // Allocators currently return a `NonNull<[u8]>` whose length
        // matches the size requested. If that ever changes, the capacity
        // here should change to `ptr.len() / size_of::<T>()`.
        Ok(Self {
            ptr: ptr.cast(),
            // SAFETY: We return early if `T` is a ZST, and if `capacity` would
            // overflow an isize layout creation would have returned early as well.
            cap: unsafe { Cap::new_unchecked(capacity) },
            alloc,
        })
    }

    /// # <a id="safety"></a>安全要求
    /// - `elem_layout` 必须对 `self` 有效，也就是说，`elem_layout` 必须和最初用来
    ///   构造 `self` 的那个相同。
    /// - `elem_layout` 的大小必须是它对齐要求的倍数
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    unsafe fn grow_one(&mut self, elem_layout: Layout) {
        // SAFETY: Precondition passed to caller
        if let Err(err) = unsafe { self.grow_amortized(self.cap.as_inner(), 1, elem_layout) } {
            handle_error(err);
        }
    }

    /// # <a id="safety"></a>安全要求
    /// - `elem_layout` 必须对 `self` 有效，也就是说，`elem_layout` 必须和最初用来
    ///   构造 `self` 的那个相同。
    /// - `elem_layout` 的大小必须是它对齐要求的倍数
    /// - `len` 与 `additional` 之和必须大于当前容量
    unsafe fn grow_amortized(
        &mut self,
        len: usize,
        additional: usize,
        elem_layout: Layout,
    ) -> Result<(), TryReserveError> {
        // This is ensured by the calling contexts.
        debug_assert!(additional > 0);

        if elem_layout.size() == 0 {
            // Since we return a capacity of `usize::MAX` when `elem_size` is
            // 0, getting to here necessarily means the `RawVec` is overfull.
            return Err(CapacityOverflow.into());
        }

        // Nothing we can really do about these checks, sadly.
        let required_cap = len.checked_add(additional).ok_or(CapacityOverflow)?;

        // This guarantees exponential growth. The doubling cannot overflow
        // because `cap <= isize::MAX` and the type of `cap` is `usize`.
        let cap = cmp::max(self.cap.as_inner() * 2, required_cap);
        let cap = cmp::max(min_non_zero_cap(elem_layout.size()), cap);

        // SAFETY:
        // - cap >= len + additional
        // - other preconditions passed to caller
        let ptr = unsafe { self.finish_grow(cap, elem_layout)? };

        // SAFETY: `finish_grow` would have failed if `cap > isize::MAX`
        unsafe { self.set_ptr_and_cap(ptr, cap) };
        Ok(())
    }

    /// # <a id="safety"></a>安全要求
    /// - `elem_layout` 必须对 `self` 有效，也就是说，`elem_layout` 必须和最初用来
    ///   构造 `self` 的那个相同。
    /// - `elem_layout` 的大小必须是它对齐要求的倍数
    /// - `cap` 必须大于当前容量
    // not marked inline(never) since we want optimizers to be able to observe the specifics of this
    // function, see tests/codegen-llvm/vec-reserve-extend.rs.
    #[cold]
    unsafe fn finish_grow(
        &self,
        cap: usize,
        elem_layout: Layout,
    ) -> Result<NonNull<[u8]>, TryReserveError> {
        let new_layout = layout_array(cap, elem_layout)?;

        // SAFETY: Upheld by caller.
        let memory = if let Some((ptr, old_layout)) = unsafe { self.current_memory(elem_layout) } {
            // FIXME(const-hack): switch to `debug_assert_eq`
            debug_assert!(old_layout.align() == new_layout.align());
            // SAFETY: Upheld by caller.
            unsafe {
                // The allocator checks for alignment equality
                hint::assert_unchecked(old_layout.align() == new_layout.align());
                self.alloc.grow(ptr, old_layout, new_layout)
            }
        } else {
            self.alloc.allocate(new_layout)
        };

        memory.map_err(const |_| AllocError { layout: new_layout, non_exhaustive: () }.into())
    }
}

impl<A: Allocator> RawVecInner<A> {
    #[inline]
    const fn new_in(alloc: A, align: Alignment) -> Self {
        let ptr = NonNull::without_provenance(align.as_nonzero_usize());
        // `cap: 0` means "unallocated". zero-sized types are ignored.
        Self { ptr, cap: ZERO_CAP, alloc }
    }

    #[inline]
    fn try_with_capacity_in(
        capacity: usize,
        alloc: A,
        elem_layout: Layout,
    ) -> Result<Self, TryReserveError> {
        Self::try_allocate_in(capacity, AllocInit::Uninitialized, alloc, elem_layout)
    }

    #[cfg(not(no_global_oom_handling))]
    #[inline]
    fn with_capacity_zeroed_in(capacity: usize, alloc: A, elem_layout: Layout) -> Self {
        match Self::try_allocate_in(capacity, AllocInit::Zeroed, alloc, elem_layout) {
            Ok(res) => res,
            Err(err) => handle_error(err),
        }
    }

    #[inline]
    const unsafe fn from_raw_parts_in(ptr: *mut u8, cap: Cap, alloc: A) -> Self {
        // SAFETY: Upheld by caller.
        Self { ptr: unsafe { NonNull::new_unchecked(ptr) }, cap, alloc }
    }

    #[inline]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    const unsafe fn from_nonnull_in(ptr: NonNull<u8>, cap: Cap, alloc: A) -> Self {
        Self { ptr, cap, alloc }
    }

    #[inline]
    const fn ptr<T>(&self) -> *mut T {
        self.non_null::<T>().as_ptr()
    }

    #[inline]
    const fn non_null<T>(&self) -> NonNull<T> {
        self.ptr.cast()
    }

    #[inline]
    const fn capacity(&self, elem_size: usize) -> usize {
        if elem_size == 0 { usize::MAX } else { self.cap.as_inner() }
    }

    #[inline]
    const fn allocator(&self) -> &A {
        &self.alloc
    }

    /// # <a id="safety"></a>安全要求
    /// - `elem_layout` 必须对 `self` 有效，也就是说，`elem_layout` 必须和最初用来
    ///   构造 `self` 的那个相同。
    /// - `elem_layout` 的大小必须是它对齐要求的倍数
    #[inline]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    const unsafe fn current_memory(&self, elem_layout: Layout) -> Option<(NonNull<u8>, Layout)> {
        if elem_layout.size() == 0 || self.cap.as_inner() == 0 {
            None
        } else {
            // We could use Layout::array here which ensures the absence of isize and usize overflows
            // and could hypothetically handle differences between stride and size, but this memory
            // has already been allocated so we know it can't overflow and currently Rust does not
            // support such types. So we can do better by skipping some checks and avoid an unwrap.
            // SAFETY: Upheld by caller, unless the element size is 0 which is checked against.
            unsafe {
                let alloc_size = elem_layout.size().unchecked_mul(self.cap.as_inner());
                let layout = Layout::from_size_align_unchecked(alloc_size, elem_layout.align());
                Some((self.ptr, layout))
            }
        }
    }

    /// # <a id="safety"></a>安全要求
    /// - `elem_layout` 必须对 `self` 有效，也就是说，`elem_layout` 必须和最初用来
    ///   构造 `self` 的那个相同。
    /// - `elem_layout` 的大小必须是它对齐要求的倍数
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    unsafe fn reserve(&mut self, len: usize, additional: usize, elem_layout: Layout) {
        // Callers expect this function to be very cheap when there is already sufficient capacity.
        // Therefore, we move all the resizing and error-handling logic from grow_amortized and
        // handle_reserve behind a call, while making sure that this function is likely to be
        // inlined as just a comparison and a call if the comparison fails.
        #[cold]
        unsafe fn do_reserve_and_handle<A: Allocator>(
            slf: &mut RawVecInner<A>,
            len: usize,
            additional: usize,
            elem_layout: Layout,
        ) {
            // SAFETY: Precondition passed to caller
            if let Err(err) = unsafe { slf.grow_amortized(len, additional, elem_layout) } {
                handle_error(err);
            }
        }

        if self.needs_to_grow(len, additional, elem_layout) {
            // SAFETY: `needs_to_grow` ensures that `len + additional` is greater than
            // the current capacity, with the other preconditions upheld by our caller.
            unsafe {
                do_reserve_and_handle(self, len, additional, elem_layout);
            }
        }
    }

    /// # <a id="safety"></a>安全要求
    /// - `elem_layout` 必须对 `self` 有效，也就是说，`elem_layout` 必须和最初用来
    ///   构造 `self` 的那个相同。
    /// - `elem_layout` 的大小必须是它对齐要求的倍数
    unsafe fn try_reserve(
        &mut self,
        len: usize,
        additional: usize,
        elem_layout: Layout,
    ) -> Result<(), TryReserveError> {
        if self.needs_to_grow(len, additional, elem_layout) {
            // SAFETY: Precondition passed to caller
            unsafe {
                self.grow_amortized(len, additional, elem_layout)?;
            }
        }
        // SAFETY: If we've already grown, we will not need to again immediately after.
        unsafe {
            // Inform the optimizer that the reservation has succeeded or wasn't needed
            hint::assert_unchecked(!self.needs_to_grow(len, additional, elem_layout));
        }
        Ok(())
    }

    /// # <a id="safety"></a>安全要求
    /// - `elem_layout` 必须对 `self` 有效，也就是说，`elem_layout` 必须和最初用来
    ///   构造 `self` 的那个相同。
    /// - `elem_layout` 的大小必须是它对齐要求的倍数
    #[cfg(not(no_global_oom_handling))]
    unsafe fn reserve_exact(&mut self, len: usize, additional: usize, elem_layout: Layout) {
        // SAFETY: Precondition passed to caller
        if let Err(err) = unsafe { self.try_reserve_exact(len, additional, elem_layout) } {
            handle_error(err);
        }
    }

    /// # <a id="safety"></a>安全要求
    /// - `elem_layout` 必须对 `self` 有效，也就是说，`elem_layout` 必须和最初用来
    ///   构造 `self` 的那个相同。
    /// - `elem_layout` 的大小必须是它对齐要求的倍数
    unsafe fn try_reserve_exact(
        &mut self,
        len: usize,
        additional: usize,
        elem_layout: Layout,
    ) -> Result<(), TryReserveError> {
        if self.needs_to_grow(len, additional, elem_layout) {
            // SAFETY: Precondition passed to caller
            unsafe {
                self.grow_exact(len, additional, elem_layout)?;
            }
        }
        // SAFETY: If we've already grown, we will not need to again immediately after.
        unsafe {
            // Inform the optimizer that the reservation has succeeded or wasn't needed
            hint::assert_unchecked(!self.needs_to_grow(len, additional, elem_layout));
        }
        Ok(())
    }

    /// # <a id="safety"></a>安全要求
    /// - `elem_layout` 必须对 `self` 有效，也就是说，`elem_layout` 必须和最初用来
    ///   构造 `self` 的那个相同。
    /// - `elem_layout` 的大小必须是它对齐要求的倍数
    /// - `cap` 必须小于或等于 `self.capacity(elem_layout.size())`
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    unsafe fn shrink_to_fit(&mut self, cap: usize, elem_layout: Layout) {
        // SAFETY: Upheld by caller.
        if let Err(err) = unsafe { self.shrink(cap, elem_layout) } {
            handle_error(err);
        }
    }

    /// # <a id="safety"></a>安全要求
    ///
    /// - `elem_layout` 必须对 `self` 有效，也就是说，`elem_layout` 必须和最初用来
    ///   构造 `self` 的那个相同。
    /// - `elem_layout` 的大小必须是它对齐要求的倍数
    /// - `cap` 必须小于或等于 `self.capacity(elem_layout.size())`
    unsafe fn try_shrink_to_fit(
        &mut self,
        cap: usize,
        elem_layout: Layout,
    ) -> Result<(), TryReserveError> {
        // SAFETY: Upheld by caller.
        unsafe { self.shrink(cap, elem_layout) }
    }

    #[inline]
    const fn needs_to_grow(&self, len: usize, additional: usize, elem_layout: Layout) -> bool {
        additional > self.capacity(elem_layout.size()).wrapping_sub(len)
    }

    #[inline]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    const unsafe fn set_ptr_and_cap(&mut self, ptr: NonNull<[u8]>, cap: usize) {
        // Allocators currently return a `NonNull<[u8]>` whose length matches
        // the size requested. If that ever changes, the capacity here should
        // change to `ptr.len() / size_of::<T>()`.
        self.ptr = ptr.cast();
        // SAFETY: Upheld by caller.
        self.cap = unsafe { Cap::new_unchecked(cap) };
    }

    /// # <a id="safety"></a>安全要求
    /// - `elem_layout` 必须对 `self` 有效，也就是说，`elem_layout` 必须和最初用来
    ///   构造 `self` 的那个相同。
    /// - `elem_layout` 的大小必须是它对齐要求的倍数
    /// - `len` 与 `additional` 之和必须大于当前容量
    unsafe fn grow_exact(
        &mut self,
        len: usize,
        additional: usize,
        elem_layout: Layout,
    ) -> Result<(), TryReserveError> {
        if elem_layout.size() == 0 {
            // Since we return a capacity of `usize::MAX` when the type size is
            // 0, getting to here necessarily means the `RawVec` is overfull.
            return Err(CapacityOverflow.into());
        }

        let cap = len.checked_add(additional).ok_or(CapacityOverflow)?;

        // SAFETY: preconditions passed to caller
        let ptr = unsafe { self.finish_grow(cap, elem_layout)? };

        // SAFETY: `finish_grow` would have failed if `cap > isize::MAX`
        unsafe { self.set_ptr_and_cap(ptr, cap) };
        Ok(())
    }

    /// # <a id="safety"></a>安全要求
    /// - `elem_layout` 必须对 `self` 有效，也就是说，`elem_layout` 必须和最初用来
    ///   构造 `self` 的那个相同。
    /// - `elem_layout` 的大小必须是它对齐要求的倍数
    /// - `cap` 必须小于或等于 `self.capacity(elem_layout.size())`
    #[inline]
    unsafe fn shrink(&mut self, cap: usize, elem_layout: Layout) -> Result<(), TryReserveError> {
        assert!(cap <= self.capacity(elem_layout.size()), "Tried to shrink to a larger capacity");
        // SAFETY: Just checked this isn't trying to grow
        unsafe { self.shrink_unchecked(cap, elem_layout) }
    }

    /// 和 `shrink` 相同，但没有容量检查。
    ///
    /// 把这个函数单独拆出来，是为了让 `shrink` 能把这项检查内联（直接展开到调用处），因为这项检查
    /// 在 `shrink_to_fit` 这类函数里会被优化掉，这样就不用
    /// 再把这里的全部代码也内联进来，因为那样做最后会让
    /// `vec-shrink-panic` 代码生成测试失败，此时 `shrink_to_fit` 已经变得太大，
    /// LLVM 不愿意再把它内联。
    ///
    /// # <a id="safety"></a>安全要求
    /// - `cap <= self.capacity()`
    /// - `elem_layout` 必须对 `self` 有效。
    unsafe fn shrink_unchecked(
        &mut self,
        cap: usize,
        elem_layout: Layout,
    ) -> Result<(), TryReserveError> {
        // SAFETY: Precondition passed to caller
        let Some((ptr, layout)) = (unsafe { self.current_memory(elem_layout) }) else {
            return Ok(());
        };

        // If shrinking to 0, deallocate the buffer. We don't reach this point
        // for the T::IS_ZST case since current_memory() will have returned
        // None.
        if cap == 0 {
            // SAFETY: T isn't a ZST if we're here and `ptr` is our pointer that `current_memory`
            // ensures was allocated with `layout`.
            unsafe { self.alloc.deallocate(ptr, layout) };
            self.ptr = NonNull::without_provenance(elem_layout.alignment().as_nonzero_usize());
            self.cap = ZERO_CAP;
        } else {
            // SAFETY: `cap` is less than the previous capacity, which must have fit in an
            // isize already for the non-ZST case. `shrink` is also sound to call since
            // `current_memory` ensures `ptr` and `layout` are correct for the old allocation,
            // while `new_layout` is computed with a smaller size than the old one per the
            // requirement we instate on our callers.
            let ptr = unsafe {
                let new_size = elem_layout.size().unchecked_mul(cap);
                let new_layout = Layout::from_size_align_unchecked(new_size, layout.align());
                self.alloc
                    .shrink(ptr, layout, new_layout)
                    .map_err(|_| AllocError { layout: new_layout, non_exhaustive: () })?
            };
            // SAFETY: if the allocation is valid, then the capacity is too
            unsafe {
                self.set_ptr_and_cap(ptr, cap);
            }
        }
        Ok(())
    }
}

#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
const impl<A: [const] Allocator> RawVecInner<A> {
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数会释放它拥有的那块内存，但不会更新 `ptr` 或 `cap`，
    /// 所以无法防止重复释放（同一块内存释放两次）或释放后使用（内存已释放还去用）。简单说，在这个函数返回之后，
    /// 不要再对调用者做任何操作。
    /// 理想情况下，这个函数应该按值取得 `self`（把它移动进来），但它做不到，因为它存在的目的就是
    /// 从 `Drop` 的实现中被调用。
    unsafe fn deallocate(&mut self, elem_layout: Layout) {
        // SAFETY: Caller ensures `elem_layout` is correct for `self`.
        if let Some((ptr, layout)) = unsafe { self.current_memory(elem_layout) } {
            // SAFETY: `current_memory` gives us a pointer with provenance for our allocation
            // and a matching layout. Caller ensures we're not accessed again after deallocating.
            unsafe {
                self.alloc.deallocate(ptr, layout);
            }
        }
    }
}

// Central function for reserve error handling.
#[cfg(not(no_global_oom_handling))]
#[cold]
#[optimize(size)]
#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
const fn handle_error(e: TryReserveError) -> ! {
    match e.kind() {
        CapacityOverflow => capacity_overflow(),
        AllocError { layout, .. } => handle_alloc_error(layout),
    }
}

#[inline]
#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
const fn layout_array(cap: usize, elem_layout: Layout) -> Result<Layout, TryReserveError> {
    // This is only used with `elem_layout`s which are those of real rust types,
    // which lets us use the much-simpler `repeat_packed`.
    debug_assert!(elem_layout.size() == elem_layout.pad_to_align().size());

    elem_layout.repeat_packed(cap).map_err(const |_| CapacityOverflow.into())
}
