//! 内存分配 API（让程序申请内存的接口）

#![stable(feature = "alloc_module", since = "1.28.0")]

#[stable(feature = "alloc_module", since = "1.28.0")]
#[doc(inline)]
pub use core::alloc::*;
use core::mem::Alignment;
use core::ptr::{self, NonNull};
use core::{cmp, hint};

unsafe extern "Rust" {
    // These are the magic symbols to call the global allocator. rustc generates
    // them to call the global allocator if there is a `#[global_allocator]` attribute
    // (the code expanding that attribute macro generates those functions), or to call
    // the default implementations in std (`__rdl_alloc` etc. in `library/std/src/alloc.rs`)
    // otherwise.
    #[rustc_allocator]
    #[rustc_nounwind]
    #[rustc_std_internal_symbol]
    #[rustc_allocator_zeroed_variant = "__rust_alloc_zeroed"]
    fn __rust_alloc(size: usize, align: Alignment) -> *mut u8;
    #[rustc_deallocator]
    #[rustc_nounwind]
    #[rustc_std_internal_symbol]
    fn __rust_dealloc(ptr: NonNull<u8>, size: usize, align: Alignment);
    #[rustc_reallocator]
    #[rustc_nounwind]
    #[rustc_std_internal_symbol]
    fn __rust_realloc(
        ptr: NonNull<u8>,
        old_size: usize,
        align: Alignment,
        new_size: usize,
    ) -> *mut u8;
    #[rustc_allocator_zeroed]
    #[rustc_nounwind]
    #[rustc_std_internal_symbol]
    fn __rust_alloc_zeroed(size: usize, align: Alignment) -> *mut u8;

    #[rustc_nounwind]
    #[rustc_std_internal_symbol]
    fn __rust_no_alloc_shim_is_unstable_v2();
}

/// 给全局分配器（为整个程序分配和释放内存的部件）套了一层外壳。
///
/// 这个类型实现了 [`Allocator`] trait（规定类型需提供哪些能力的约定）。它把收到的调用
/// 转发给用 `#[global_allocator]` 属性（贴在代码上的标记）注册的分配器。
/// 如果没注册，就转发给 `std` crate（Rust 代码包）里的默认分配器。
///
/// `Global` 不是全局分配器本身，而是它外面的一层封装。
/// 如果全局分配器用到 `Global`，调用就会转回全局分配器，造成递归（反复调用自己）。
/// 为了防止这种情况，`Global` 不实现 [`GlobalAlloc`]。
///
/// 这和 [`alloc`]、[`dealloc`] 等全局内存分配函数一样：
/// 何时、以什么方式把调用转发给用
/// `#[global_allocator]` 注册的分配器，并没有明确规定。详细情况见这些函数的安全说明。
///
/// 特别要注意：即使知道注册的是哪个分配器，
/// 直接调用这个全局分配器，也不等同于调用
/// `Global`。不能用其中一个来释放另一个分配的内存。
///
/// 必须把 `Global` 当作不透明（内部怎么做不对外公开）的分配器。它只保证遵守
/// [`Allocator`] 文档里的约定，并满足下面这些条件：
/// * 所有 `Global` 实例（这种类型的具体值）都[*等价*][*equivalent*]（用起来可以互相替换）。
/// * 从 `Global` 拿到的内存，只会因调用释放或重新分配内存的函数而失效。
///   如果没有这样的调用，这块内存就会一直有效，直到程序结束。
/// * [`alloc`](self) 模块（一组相关代码）里的全局分配函数等价于
///   `Global` 上的相应方法。不过，这些函数不允许申请大小为零的内存，
///   也会自动忽略返回空间中超出申请大小的那部分。
///   比如，用 [`alloc::alloc`](self::alloc) 分配的内存，可以用
///   [`Global.deallocate`](Global::deallocate) 释放。反过来也可以。
///
/// 注意，目前 `Global` 的实现没有充分利用
/// [`Allocator`] 的一些特性，比如分配大小为零的内存（目前这样做
/// 会返回悬空指针，也就是不指向可用内存的指针）和超额分配（给的空间比申请的多）。
/// 以后的实现可能会变。不能靠这些行为来保证程序正确！
///
/// [*equivalent*]: Allocator#equivalent-allocators
#[stable(feature = "allocator_api", since = "1.100.0")]
#[derive(Copy, Debug)]
#[derive_const(Clone, Default)]
// the compiler needs to know when a Box uses the global allocator vs a custom one
#[lang = "global_alloc_ty"]
pub struct Global;

#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
unsafe impl core::alloc::AllocatorClone for Global {}

#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
unsafe impl core::alloc::StaticAllocator for Global {}

/// 用全局分配器（为整个程序分配和释放内存的部件）申请内存。
///
/// 这个函数会把调用转交给选定分配器的 [`GlobalAlloc::alloc`] 方法。
/// 如果用 `#[global_allocator]` 属性（贴在代码上的标记）注册了分配器，就选它。
/// 否则，选用 `std` crate（Rust 代码包）里的默认分配器。
///
/// 但要注意：调用这个函数，*并不*等同于直接调用
/// 注册的分配器的 [`GlobalAlloc::alloc`] 方法。使用这个函数时，
/// 除了文档写明的要求，不能对分配器的做法作任何假设。
/// 具体来说：
///
/// - 这个函数可能完全跳过底层分配器，不保证每次都调用它。比如，
///   编译器（把源代码转成可运行程序的工具）如果能确认用栈变量（放在函数临时空间里的变量）就够了，就可以省掉这次分配。编译器
///   也可以把多次分配合成一次，只要它能同时调整
///   所有对应的内存释放操作。
/// - 这个函数分配的内存，其大小和最低对齐要求（起始地址必须是某个数的倍数）
///   都恰好由 `layout` 指定，即使底层分配器给出了更强的保证也一样。
/// - 这块内存只能通过调用 [`dealloc`] 或 [`realloc`] 来释放。尤其要注意，
///   指向这块内存的指针（用来找到这块内存的值），不能直接传给底层 [`GlobalAlloc`] 的相应方法。
///   在调用那两个函数中的任何一个之前，访问这块内存时，
///   如果用的指针不是从本函数的返回值派生出来的，就会发生未定义行为（Rust 不规定会发生什么）。
///   比如，不能用底层分配器可能留在内部的指针来访问。
/// - 这个函数会让内存内容恢复到未初始化状态（不能把里面的内容当作有效值读），然后才交给你。所以即使
///   你控制着底层分配器，也知道它确实为这块内存写过初始值，
///   也不能指望拿到的内存仍然是已初始化的。
///
/// 本函数保证绝不会引发栈展开（发生 panic 后逐层退出函数并清理）。不过，如果调用方
/// 用 [`handle_alloc_error`] 处理错误，以后仍有可能发生栈展开。
///
/// 建议优先在 `Global` 上调用 [`Allocator::allocate`]。
///
/// # <a id="safety"></a>安全要求
///
/// 见 [`GlobalAlloc::alloc`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::alloc::{alloc, dealloc, handle_alloc_error, Layout};
///
/// unsafe {
///     let layout = Layout::new::<u16>();
///     let ptr = alloc(layout);
///     if ptr.is_null() {
///         handle_alloc_error(layout);
///     }
///
///     *(ptr as *mut u16) = 42;
///     assert_eq!(*(ptr as *mut u16), 42);
///
///     dealloc(ptr, layout);
/// }
/// ```
#[stable(feature = "global_alloc", since = "1.28.0")]
#[must_use = "losing the pointer will leak memory"]
#[inline]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
pub unsafe fn alloc(layout: Layout) -> *mut u8 {
    // SAFETY: Upheld by caller.
    unsafe {
        // Make sure we don't accidentally allow omitting the allocator shim in
        // stable code until it is actually stabilized.
        __rust_no_alloc_shim_is_unstable_v2();

        __rust_alloc(layout.size(), layout.alignment())
    }
}

/// 用全局分配器（为整个程序分配和释放内存的部件）释放内存。
///
/// 这个函数会把调用转交给选定分配器的 [`GlobalAlloc::dealloc`] 方法。
/// 如果用 `#[global_allocator]` 属性（贴在代码上的标记）注册了分配器，就选它。
/// 否则，选用 `std` crate（Rust 代码包）里的默认分配器。
///
/// 但要注意：调用这个函数，*并不*等同于直接调用
/// 注册的分配器的 [`GlobalAlloc::dealloc`] 方法。使用这个函数时，
/// 除了文档写明的要求，不能对分配器的做法作任何假设。
/// 具体来说：
///
/// - 这个函数可能完全跳过底层分配器，不保证每次都调用它。比如，
///   编译器（把源代码转成可运行程序的工具）如果能确认用栈变量（放在函数临时空间里的变量）就够了，就可以省掉这次分配。编译器
///   也可以把多次分配合成一次，只要它能同时调整
///   所有对应的内存释放操作。
/// - 传给这个函数的指针（用来找到内存位置的值），必须是调用 [`alloc`]、
///   [`alloc_zeroed`] 或 [`realloc`] 得到的。尤其不能传入底层
///   [`GlobalAlloc`] 方法返回的指针。
/// - 这个函数会让内存内容恢复到未初始化状态（不能把里面的内容当作有效值读），然后才交给分配器。
///   所以，即使知道程序先前为这块内存写过初始值，分配器也不能
///   指望拿到的内存仍然是已初始化的。
///
/// 预计这个函数届时会被弃用（不再推荐使用），由 `deallocate` 方法取代。
/// 这个方法属于 [`Global`] 类型。这里的“届时”，是指该类型和 [`Allocator`] trait（规定类型需提供哪些能力的约定）都进入稳定版以后。
///
/// 本函数保证绝不会引发栈展开（发生 panic 后逐层退出函数并清理）。
///
/// # <a id="safety"></a>安全要求
///
/// 见 [`GlobalAlloc::dealloc`]。
#[stable(feature = "global_alloc", since = "1.28.0")]
#[inline]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
pub unsafe fn dealloc(ptr: *mut u8, layout: Layout) {
    // SAFETY: Upheld by caller.
    unsafe { dealloc_nonnull(NonNull::new_unchecked(ptr), layout) }
}

/// 功能与 [`dealloc`] 相同，不过适用于手上已有非空指针（值不是空地址的指针）的情况。
#[inline]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
unsafe fn dealloc_nonnull(ptr: NonNull<u8>, layout: Layout) {
    // SAFETY: Upheld by caller.
    unsafe { __rust_dealloc(ptr, layout.size(), layout.alignment()) }
}

/// 用全局分配器（为整个程序分配和释放内存的部件）重新分配内存。
///
/// 这个函数会把调用转交给选定分配器的 [`GlobalAlloc::realloc`] 方法。
/// 如果用 `#[global_allocator]` 属性（贴在代码上的标记）注册了分配器，就选它。
/// 否则，选用 `std` crate（Rust 代码包）里的默认分配器。
///
/// 但要注意：调用这个函数，*并不*等同于直接调用
/// 注册的分配器的 [`GlobalAlloc::realloc`] 方法。使用这个函数时，
/// 除了文档写明的要求，不能对分配器的做法作任何假设。
/// 具体来说：
///
/// - 这个函数可能完全跳过底层分配器，不保证每次都调用它。比如，
///   编译器（把源代码转成可运行程序的工具）如果能确认用栈变量（放在函数临时空间里的变量）就够了，就可以省掉这次分配。编译器
///   也可以把多次分配合成一次，只要它能同时调整
///   所有对应的内存释放操作。
/// - 传给这个函数的指针（用来找到内存位置的值），必须是调用 [`alloc`]、
///   [`alloc_zeroed`] 或 [`realloc`] 得到的。尤其不能传入底层
///   [`GlobalAlloc`] 方法返回的指针。
/// - 这个函数分配的内存，其大小和最低对齐要求（起始地址必须是某个数的倍数）
///   都恰好由 `layout` 指定，即使底层分配器给出了更强的保证也一样。
/// - 这块内存只能通过调用 [`dealloc`] 或 [`realloc`] 来释放。尤其要注意，
///   指向这块内存的指针，不能直接传给底层 [`GlobalAlloc`] 的相应方法。
///   在调用那两个函数中的任何一个之前，访问这块内存时，
///   如果用的指针不是从本函数的返回值派生出来的，就会发生未定义行为（Rust 不规定会发生什么）。
///   比如，不能用底层分配器可能留在内部的指针来访问。
/// - 如果新分配的内存变大了，新增的部分
///   在函数返回前会被设为未初始化状态（不能把里面的内容当作有效值读）。
/// - 如果分配的内存变小了，旧内存中被裁掉的部分
///   会在函数调用底层分配器之前被设为未初始化状态。
///
/// 预计这个函数届时会被弃用（不再推荐使用），由 `grow` 和 `shrink` 方法取代。
/// 这两个方法属于 [`Global`] 类型。这里的“届时”，是指该类型和 [`Allocator`] trait（规定类型需提供哪些能力的约定）都进入稳定版以后。
///
/// 本函数保证绝不会引发栈展开（发生 panic 后逐层退出函数并清理）。不过，如果调用方
/// 用 [`handle_alloc_error`] 处理错误，以后仍有可能发生栈展开。
///
/// # <a id="safety"></a>安全要求
///
/// 见 [`GlobalAlloc::realloc`]。
#[stable(feature = "global_alloc", since = "1.28.0")]
#[must_use = "losing the pointer will leak memory"]
#[inline]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
pub unsafe fn realloc(ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
    // SAFETY: Upheld by caller.
    unsafe { realloc_nonnull(NonNull::new_unchecked(ptr), layout, new_size) }
}

/// 功能与 [`realloc`] 相同，不过适用于手上已有非空指针（值不是空地址的指针）的情况。
#[inline]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
unsafe fn realloc_nonnull(ptr: NonNull<u8>, layout: Layout, new_size: usize) -> *mut u8 {
    // SAFETY: Upheld by caller.
    unsafe { __rust_realloc(ptr, layout.size(), layout.alignment(), new_size) }
}

/// 用全局分配器（为整个程序分配和释放内存的部件）申请内存，并把每个字节的初始值设为零。
///
/// 这个函数会把调用转交给选定分配器的 [`GlobalAlloc::alloc_zeroed`] 方法。
/// 如果用 `#[global_allocator]` 属性（贴在代码上的标记）注册了分配器，就选它。
/// 否则，选用 `std` crate（Rust 代码包）里的默认分配器。
///
/// 但要注意：调用这个函数，*并不*等同于直接调用
/// 注册的分配器的 [`GlobalAlloc::alloc_zeroed`] 方法。使用这个函数时，
/// 不能对分配器的做法作任何假设，只能依赖文档里
/// 写明的要求。具体来说：
///
/// - 这个函数可能完全跳过底层分配器，不保证每次都调用它。比如，
///   编译器（把源代码转成可运行程序的工具）如果能确认用栈变量（放在函数临时空间里的变量）就够了，就可以省掉这次分配。编译器
///   也可以把多次分配合成一次，只要它能同时调整
///   所有对应的内存释放操作。
/// - 这块内存只能通过调用 [`dealloc`] 或 [`realloc`] 来释放。尤其要注意，
///   指向这块内存的指针（用来找到内存位置的值），不能直接传给底层 [`GlobalAlloc`] 的相应方法。
///   在调用那两个函数中的任何一个之前，访问这块内存时，
///   如果用的指针不是从本函数的返回值派生出来的，就会发生未定义行为（Rust 不规定会发生什么）。
///   比如，不能用底层分配器可能留在内部的指针来访问。
/// - 这个函数分配的内存，其大小和最低对齐要求（起始地址必须是某个数的倍数）
///   都恰好由 `layout` 指定，即使底层分配器给出了更强的保证也一样。
///
/// 预计这个函数届时会被弃用（不再推荐使用），由 `allocate_zeroed` 方法取代。
/// 这个方法属于 [`Global`] 类型。这里的“届时”，是指该类型和 [`Allocator`] trait（规定类型需提供哪些能力的约定）都进入稳定版以后。
///
/// 本函数保证绝不会引发栈展开（发生 panic 后逐层退出函数并清理）。不过，如果调用方
/// 用 [`handle_alloc_error`] 处理错误，以后仍有可能发生栈展开。
///
/// # <a id="safety"></a>安全要求
///
/// 见 [`GlobalAlloc::alloc_zeroed`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::alloc::{alloc_zeroed, dealloc, handle_alloc_error, Layout};
///
/// unsafe {
///     let layout = Layout::new::<u16>();
///     let ptr = alloc_zeroed(layout);
///     if ptr.is_null() {
///         handle_alloc_error(layout);
///     }
///
///     assert_eq!(*(ptr as *mut u16), 0);
///
///     dealloc(ptr, layout);
/// }
/// ```
#[stable(feature = "global_alloc", since = "1.28.0")]
#[must_use = "losing the pointer will leak memory"]
#[inline]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
pub unsafe fn alloc_zeroed(layout: Layout) -> *mut u8 {
    // SAFETY: Upheld by caller.
    unsafe {
        // Make sure we don't accidentally allow omitting the allocator shim in
        // stable code until it is actually stabilized.
        __rust_no_alloc_shim_is_unstable_v2();

        __rust_alloc_zeroed(layout.size(), layout.alignment())
    }
}

impl Global {
    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    fn alloc_impl_runtime(layout: Layout, zeroed: bool) -> Result<NonNull<[u8]>, AllocError> {
        match layout.size() {
            0 => Ok(layout.dangling_ptr().cast_slice(0)),
            // SAFETY: `layout` is non-zero in size,
            size => unsafe {
                let raw_ptr = if zeroed { alloc_zeroed(layout) } else { alloc(layout) };
                let ptr = NonNull::new(raw_ptr).ok_or(AllocError)?;
                Ok(ptr.cast_slice(size))
            },
        }
    }

    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    fn deallocate_impl_runtime(ptr: NonNull<u8>, layout: Layout) {
        if layout.size() != 0 {
            // SAFETY:
            // * We have checked that `layout` is non-zero in size.
            // * The caller is obligated to provide a layout that "fits", and in this case,
            //   "fit" always means a layout that is equal to the original, because our
            //   `allocate()`, `grow()`, and `shrink()` implementations never returns a larger
            //   allocation than requested.
            // * Other conditions must be upheld by the caller, as per `Allocator::deallocate()`'s
            //   safety documentation.
            unsafe { dealloc_nonnull(ptr, layout) }
        }
    }

    // SAFETY: Same as `Allocator::grow`
    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    fn grow_impl_runtime(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
        zeroed: bool,
    ) -> Result<NonNull<[u8]>, AllocError> {
        debug_assert!(
            new_layout.size() >= old_layout.size(),
            "`new_layout.size()` must be greater than or equal to `old_layout.size()`"
        );

        match old_layout.size() {
            0 => self.alloc_impl(new_layout, zeroed),

            // SAFETY: `new_size` is non-zero as `old_size` is greater than or equal to `new_size`
            // as required by safety conditions. Other conditions must be upheld by the caller
            old_size if old_layout.align() == new_layout.align() => unsafe {
                let new_size = new_layout.size();

                // `realloc` probably checks for `new_size >= old_layout.size()` or something similar.
                hint::assert_unchecked(new_size >= old_layout.size());

                let raw_ptr = realloc_nonnull(ptr, old_layout, new_size);
                let ptr = NonNull::new(raw_ptr).ok_or(AllocError)?;
                if zeroed {
                    raw_ptr.add(old_size).write_bytes(0, new_size - old_size);
                }
                Ok(ptr.cast_slice(new_size))
            },

            // SAFETY: because `new_layout.size()` must be greater than or equal to `old_size`,
            // both the old and new memory allocation are valid for reads and writes for `old_size`
            // bytes. Also, because the old allocation wasn't yet deallocated, it cannot overlap
            // `new_ptr`. Thus, the call to `copy_nonoverlapping` is safe. The safety contract
            // for `dealloc` must be upheld by the caller.
            old_size => unsafe {
                let new_ptr = self.alloc_impl(new_layout, zeroed)?;
                ptr::copy_nonoverlapping(ptr.as_ptr(), new_ptr.as_mut_ptr(), old_size);
                self.deallocate(ptr, old_layout);
                Ok(new_ptr)
            },
        }
    }

    // SAFETY: Same as `Allocator::grow`
    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    fn shrink_impl_runtime(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
        _zeroed: bool,
    ) -> Result<NonNull<[u8]>, AllocError> {
        debug_assert!(
            new_layout.size() <= old_layout.size(),
            "`new_layout.size()` must be smaller than or equal to `old_layout.size()`"
        );

        match new_layout.size() {
            // SAFETY: conditions must be upheld by the caller
            0 => unsafe {
                self.deallocate(ptr, old_layout);
                Ok(new_layout.dangling_ptr().cast_slice(0))
            },

            // SAFETY: `new_size` is non-zero. Other conditions must be upheld by the caller
            new_size if old_layout.align() == new_layout.align() => unsafe {
                // `realloc` probably checks for `new_size <= old_layout.size()` or something similar.
                hint::assert_unchecked(new_size <= old_layout.size());

                let raw_ptr = realloc_nonnull(ptr, old_layout, new_size);
                let ptr = NonNull::new(raw_ptr).ok_or(AllocError)?;
                Ok(ptr.cast_slice(new_size))
            },

            // SAFETY: because `new_size` must be smaller than or equal to `old_layout.size()`,
            // both the old and new memory allocation are valid for reads and writes for `new_size`
            // bytes. Also, because the old allocation wasn't yet deallocated, it cannot overlap
            // `new_ptr`. Thus, the call to `copy_nonoverlapping` is safe. The safety contract
            // for `dealloc` must be upheld by the caller.
            new_size => unsafe {
                let new_ptr = self.allocate(new_layout)?;
                ptr::copy_nonoverlapping(ptr.as_ptr(), new_ptr.as_mut_ptr(), new_size);
                self.deallocate(ptr, old_layout);
                Ok(new_ptr)
            },
        }
    }

    // SAFETY: Same as `Allocator::allocate`
    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    const fn alloc_impl(&self, layout: Layout, zeroed: bool) -> Result<NonNull<[u8]>, AllocError> {
        core::intrinsics::const_eval_select(
            (layout, zeroed),
            Global::alloc_impl_const,
            Global::alloc_impl_runtime,
        )
    }

    // SAFETY: Same as `Allocator::deallocate`
    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    const unsafe fn deallocate_impl(&self, ptr: NonNull<u8>, layout: Layout) {
        core::intrinsics::const_eval_select(
            (ptr, layout),
            Global::deallocate_impl_const,
            Global::deallocate_impl_runtime,
        )
    }

    // SAFETY: Same as `Allocator::grow`
    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    const unsafe fn grow_impl(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
        zeroed: bool,
    ) -> Result<NonNull<[u8]>, AllocError> {
        core::intrinsics::const_eval_select(
            (self, ptr, old_layout, new_layout, zeroed),
            Global::grow_shrink_impl_const,
            Global::grow_impl_runtime,
        )
    }

    // SAFETY: Same as `Allocator::shrink`
    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    const unsafe fn shrink_impl(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        core::intrinsics::const_eval_select(
            (self, ptr, old_layout, new_layout, false),
            Global::grow_shrink_impl_const,
            Global::shrink_impl_runtime,
        )
    }

    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    const fn alloc_impl_const(layout: Layout, zeroed: bool) -> Result<NonNull<[u8]>, AllocError> {
        match layout.size() {
            0 => Ok(layout.dangling_ptr().cast_slice(0)),
            // SAFETY: `layout` is non-zero in size,
            size => unsafe {
                let raw_ptr = core::intrinsics::const_allocate(layout.size(), layout.align());
                let ptr = NonNull::new(raw_ptr).ok_or(AllocError)?;
                if zeroed {
                    // SAFETY: the pointer returned by `const_allocate` is valid to write to.
                    ptr.write_bytes(0, size);
                }
                Ok(ptr.cast_slice(size))
            },
        }
    }

    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    const fn deallocate_impl_const(ptr: NonNull<u8>, layout: Layout) {
        if layout.size() != 0 {
            // SAFETY: We checked for nonzero size; other preconditions must be upheld by caller.
            unsafe {
                core::intrinsics::const_deallocate(ptr.as_ptr(), layout.size(), layout.align());
            }
        }
    }

    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    const fn grow_shrink_impl_const(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
        zeroed: bool,
    ) -> Result<NonNull<[u8]>, AllocError> {
        let new_ptr = self.alloc_impl(new_layout, zeroed)?;
        // SAFETY: both pointers are valid and this operations is in bounds.
        unsafe {
            ptr::copy_nonoverlapping(
                ptr.as_ptr(),
                new_ptr.as_mut_ptr(),
                cmp::min(old_layout.size(), new_layout.size()),
            );
        }
        // SAFETY: Caller ensures the ptr & layout are correct.
        unsafe {
            self.deallocate_impl(ptr, old_layout);
        }
        Ok(new_ptr)
    }
}

#[stable(feature = "allocator_api", since = "1.100.0")]
#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
const unsafe impl Allocator for Global {
    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.alloc_impl(layout, false)
    }

    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        self.alloc_impl(layout, true)
    }

    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        // SAFETY: all conditions must be upheld by the caller
        unsafe { self.deallocate_impl(ptr, layout) }
    }

    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    unsafe fn grow(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: all conditions must be upheld by the caller
        unsafe { self.grow_impl(ptr, old_layout, new_layout, false) }
    }

    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: all conditions must be upheld by the caller
        unsafe { self.grow_impl(ptr, old_layout, new_layout, true) }
    }

    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    unsafe fn shrink(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: all conditions must be upheld by the caller
        unsafe { self.shrink_impl(ptr, old_layout, new_layout) }
    }
}

// # Allocation error handler

#[cfg(not(no_global_oom_handling))]
unsafe extern "Rust" {
    // This is the magic symbol to call the global alloc error handler. rustc generates
    // it to call `__rg_oom` if there is a `#[alloc_error_handler]`, or to call the
    // default implementations below (`__rdl_alloc_error_handler`) otherwise.
    #[rustc_std_internal_symbol]
    fn __rust_alloc_error_handler(size: usize, align: usize) -> !;
}

/// 报告内存分配错误。
///
/// 使用内存分配 API（供程序申请内存的接口）的代码，如果想停止运行，
/// 建议在遇到分配错误时调用这个函数，
/// 而不要直接调用 [`panic!`] 或类似功能。
///
/// 这个函数保证发散（不会正常返回一个值）。根据
/// 全局设置，它可能触发 panic（打断程序的正常流程），再根据统一的 panic 设置进行栈展开（逐层退出函数并清理）或直接终止；
/// 也可能不经过 panic，直接终止进程（正在运行的程序），不进行栈展开。
///
/// 默认的做法如下：
///
///  * 如果可执行文件链接了 `std`（也就是接入了这个库，通常如此），就
///   向标准错误（专门输出错误消息的通道）写一条消息，然后直接终止进程。
///   可以用 [`set_alloc_error_hook`] 和 [`take_alloc_error_hook`] 改换这种做法。
///   Rust 的未来版本可能改为默认触发 panic。
///
/// * 如果可执行文件没有链接 `std`，也就是它的所有 crate（Rust 代码包）都带有
///   [`#![no_std]`][no_std] 标记，就带上一条消息调用 [`panic!`]。
///   和其他 panic 一样，这里也由 [panic 处理函数][The panic handler] 接手。
///
/// [`set_alloc_error_hook`]: ../../std/alloc/fn.set_alloc_error_hook.html
/// [`take_alloc_error_hook`]: ../../std/alloc/fn.take_alloc_error_hook.html
/// [The panic handler]: https://doc.rust-lang.org/reference/runtime.html#the-panic_handler-attribute
/// [no_std]: https://doc.rust-lang.org/reference/names/preludes.html#the-no_std-attribute
#[stable(feature = "global_alloc", since = "1.28.0")]
#[rustc_const_unstable(feature = "const_alloc_error", issue = "92523")]
#[cfg(not(no_global_oom_handling))]
#[cold]
#[optimize(size)]
pub const fn handle_alloc_error(layout: Layout) -> ! {
    const fn ct_error(_: Layout) -> ! {
        panic!("allocation failed");
    }

    #[inline]
    fn rt_error(layout: Layout) -> ! {
        // SAFETY: Safe to call; we control this function.
        unsafe {
            __rust_alloc_error_handler(layout.size(), layout.align());
        }
    }

    #[cfg(not(panic = "immediate-abort"))]
    {
        core::intrinsics::const_eval_select((layout,), ct_error, rt_error)
    }

    #[cfg(panic = "immediate-abort")]
    ct_error(layout)
}

#[cfg(not(no_global_oom_handling))]
#[doc(hidden)]
#[unstable(feature = "alloc_internals", issue = "none")]
pub mod __alloc_error_handler {
    // called via generated `__rust_alloc_error_handler` if there is no
    // `#[alloc_error_handler]`.
    #[rustc_std_internal_symbol]
    pub unsafe fn __rdl_alloc_error_handler(size: usize, align: usize) -> ! {
        core::panicking::panic_nounwind_fmt(
            format_args!(
                "memory allocation of {size} byte{size_s} (aligned to {align} byte{align_s}) failed",
                size_s = if size == 1 { "" } else { "s" },
                align_s = if align == 1 { "" } else { "s" },
            ),
            /* force_no_backtrace */ false,
        )
    }
}

#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
impl AllocatorNightly for Global {}
