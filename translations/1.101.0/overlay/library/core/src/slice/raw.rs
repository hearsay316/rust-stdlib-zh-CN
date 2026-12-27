//! 用来创建 `&[T]` 和 `&mut [T]` 的自由函数。

use crate::ops::Range;
use crate::{array, ptr, ub_checks};

/// 用一个指针和一个长度构成一个切片。
///
/// `len` 参数是**元素**的个数，而不是字节数。
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `data` 必须非空，对 `len * size_of::<T>()` 个字节的读取[有效][valid]，
///   并且必须正确对齐。这特别意味着：
///
///     * 这个切片的整个内存范围必须包含在单次分配之内！
///       切片永远不能跨越多次分配。见[下面](#incorrect-usage)
///       一个没有考虑到这一点的错误示例。
///     * 即使是零长度切片或 ZST 的切片，`data` 也必须非空且对齐。
///       这样要求的一个原因是，枚举布局优化可能依赖引用
///       （包括任意长度的切片）是对齐且非空的来区分
///       它们和其他数据。对于零长度切片，你可以取得一个可以用作 `data`
///       的指针，方法是用 [`NonNull::dangling()`]。
///
/// * `data` 必须指向 `len` 个连续的、类型为 `T` 的正确初始化的值。
///
/// * 返回的切片所引用的内存，在整个生命周期
///   `'a` 期间都不能被修改，除非是在一个 `UnsafeCell` 里面。
///
/// * 这个切片的总大小 `len * size_of::<T>()` 不能大于 `isize::MAX`，
///   并且把这个大小加到 `data` 上不能在地址空间里“绕回”。
///   请参阅 [`pointer::offset`] 的安全文档。
///
/// # <a id="caveat"></a>注意事项
///
/// 返回的切片的生命周期是从它的用法推断出来的。为了
/// 防止意外误用，建议把生命周期绑定到在当前上下文中
/// 安全的任何一个来源生命周期上，比如提供一个
/// 辅助函数，让它接受宿主值的生命周期作为切片的生命周期的来源，或者通过显式
/// 标注。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::slice;
///
/// // manifest a slice for a single element
/// let x = 42;
/// let ptr = &x as *const _;
/// let slice = unsafe { slice::from_raw_parts(ptr, 1) };
/// assert_eq!(slice[0], 42);
/// ```
///
/// ### <a id="incorrect-usage"></a>错误用法
///
/// 下面的 `join_slices` 函数是**不健全的** ⚠️
///
/// ```rust,no_run
/// use std::slice;
///
/// fn join_slices<'a, T>(fst: &'a [T], snd: &'a [T]) -> &'a [T] {
///     let fst_end = fst.as_ptr().wrapping_add(fst.len());
///     let snd_start = snd.as_ptr();
///     assert_eq!(fst_end, snd_start, "Slices must be contiguous!");
///     unsafe {
///         // The assertion above ensures `fst` and `snd` are contiguous, but they might
///         // still be contained within _different allocations_, in which case
///         // creating this slice is undefined behavior.
///         slice::from_raw_parts(fst.as_ptr(), fst.len() + snd.len())
///     }
/// }
///
/// fn main() {
///     // `a` and `b` are different allocations...
///     let a = 42;
///     let b = 27;
///     // ... which may nevertheless be laid out contiguously in memory: | a | b |
///     let _ = join_slices(slice::from_ref(&a), slice::from_ref(&b)); // UB
/// }
/// ```
///
/// ### <a id="ffi-handling-null-pointers"></a>FFI：处理空指针
///
/// 在 C++ 这样的语言中，指向空集合的指针不保证是非空的。
/// 接受这样的指针时，必须检查它们是否为空，以避免未定义
/// 行为。
///
/// ```
/// use std::slice;
///
/// /// Sum the elements of an FFI slice.
/// ///
/// /// # Safety
/// ///
/// /// If ptr is not NULL, it must be correctly aligned and
/// /// point to `len` initialized items of type `f32`.
/// unsafe extern "C" fn sum_slice(ptr: *const f32, len: usize) -> f32 {
///     let data = if ptr.is_null() {
///         // `len` is assumed to be 0.
///         &[]
///     } else {
///         // SAFETY: see function docstring.
///         unsafe { slice::from_raw_parts(ptr, len) }
///     };
///     data.into_iter().sum()
/// }
///
/// // This could be the result of C++'s std::vector::data():
/// let ptr = std::ptr::null();
/// // And this could be std::vector::size():
/// let len = 0;
/// assert_eq!(unsafe { sum_slice(ptr, len) }, 0.0);
/// ```
///
/// [valid]: ptr#safety
/// [`NonNull::dangling()`]: ptr::NonNull::dangling
#[inline]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_slice_from_raw_parts", since = "1.64.0")]
#[must_use]
#[rustc_diagnostic_item = "slice_from_raw_parts"]
#[track_caller]
pub const unsafe fn from_raw_parts<'a, T>(data: *const T, len: usize) -> &'a [T] {
    // SAFETY: the caller must uphold the safety contract for `from_raw_parts`.
    unsafe {
        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "slice::from_raw_parts requires the pointer to be aligned and non-null, and the total size of the slice not to exceed `isize::MAX`",
            (
                data: *mut () = data as *mut (),
                size: usize = size_of::<T>(),
                align: usize = align_of::<T>(),
                len: usize = len,
            ) =>
            ub_checks::maybe_is_aligned_and_not_null(data, align, false)
                && ub_checks::is_valid_allocation_size(size, len)
        );
        &*ptr::slice_from_raw_parts(data, len)
    }
}

/// 和 [`from_raw_parts`] 的功能相同，只不过返回的是
/// 一个可变切片。
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `data` 必须非空，对 `len * size_of::<T>()` 个字节的读取和写入都[有效][valid]，
///   并且必须正确对齐。这特别意味着：
///
///     * 这个切片的整个内存范围必须包含在单次分配之内！
///       切片永远不能跨越多次分配。
///     * 即使是零长度切片或 ZST 的切片，`data` 也必须非空且对齐。
///       这样要求的一个原因是，枚举布局优化可能依赖引用
///       （包括任意长度的切片）是对齐且非空的来区分
///       它们和其他数据。对于零长度切片，你可以取得一个可以用作 `data`
///       的指针，方法是用 [`NonNull::dangling()`]。
///
/// * `data` 必须指向 `len` 个连续的、类型为 `T` 的正确初始化的值。
///
/// * 返回的切片所引用的内存，不能通过任何其他指针
///   （不是从返回值派生出来的）来访问，在整个生命周期 `'a` 期间。
///   禁止读访问和写访问。
///
/// * 这个切片的总大小 `len * size_of::<T>()` 不能大于 `isize::MAX`，
///   并且把这个大小加到 `data` 上不能在地址空间里“绕回”。
///   请参阅 [`pointer::offset`] 的安全文档。
///
/// [valid]: ptr#safety
/// [`NonNull::dangling()`]: ptr::NonNull::dangling
#[inline]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_slice_from_raw_parts_mut", since = "1.83.0")]
#[must_use]
#[rustc_diagnostic_item = "slice_from_raw_parts_mut"]
#[track_caller]
pub const unsafe fn from_raw_parts_mut<'a, T>(data: *mut T, len: usize) -> &'a mut [T] {
    // SAFETY: the caller must uphold the safety contract for `from_raw_parts_mut`.
    unsafe {
        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "slice::from_raw_parts_mut requires the pointer to be aligned and non-null, and the total size of the slice not to exceed `isize::MAX`",
            (
                data: *mut () = data as *mut (),
                size: usize = size_of::<T>(),
                align: usize = align_of::<T>(),
                len: usize = len,
            ) =>
            ub_checks::maybe_is_aligned_and_not_null(data, align, false)
                && ub_checks::is_valid_allocation_size(size, len)
        );
        &mut *ptr::slice_from_raw_parts_mut(data, len)
    }
}

/// 把一个指向 T 的引用转换成一个长度为 1 的切片（不进行复制）。
#[stable(feature = "from_ref", since = "1.28.0")]
#[rustc_const_stable(feature = "const_slice_from_ref_shared", since = "1.63.0")]
#[rustc_diagnostic_item = "slice_from_ref"]
#[must_use]
pub const fn from_ref<T>(s: &T) -> &[T] {
    array::from_ref(s)
}

/// 把一个指向 T 的引用转换成一个长度为 1 的切片（不进行复制）。
#[stable(feature = "from_ref", since = "1.28.0")]
#[rustc_const_stable(feature = "const_slice_from_ref", since = "1.83.0")]
#[must_use]
pub const fn from_mut<T>(s: &mut T) -> &mut [T] {
    array::from_mut(s)
}

/// 用一个指针范围构成一个切片。
///
/// 这个函数对于和外部接口打交道很有用，那些接口
/// 用两个指针来表示内存中的一个元素范围，
/// 这在 C++ 中很常见。
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * 这个范围的 `start` 指针必须是一个非空、[有效][valid]且正确对齐的指针，
///   指向一个切片的第一个元素。
///
/// * `end` 指针必须是一个[有效][valid]且正确对齐的指针，指向最后一个元素的*后面一个位置*，
///   使得从 end 到 start 指针的偏移量
///   就是这个切片的长度。
///
/// * 这个切片的整个内存范围必须包含在单次分配之内！
///   切片永远不能跨越多次分配。
///
/// * 这个范围必须包含 `N` 个连续的、类型为 `T` 的正确初始化的值。
///
/// * 返回的切片所引用的内存，在整个生命周期
///   `'a` 期间都不能被修改，除非是在一个 `UnsafeCell` 里面。
///
/// * 这个范围的总长度不能大于 `isize::MAX`，
///   并且把这个大小加到 `start` 上不能在地址空间里“绕回”。
///   请参阅 [`pointer::offset`] 的安全文档。
///
/// 注意，用 [`slice::as_ptr_range`] 创建的范围满足这些要求。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果 `T` 是零大小类型（“ZST”），这个函数会 panic。
///
/// # <a id="caveat"></a>注意事项
///
/// 返回的切片的生命周期是从它的用法推断出来的。为了
/// 防止意外误用，建议把生命周期绑定到在当前上下文中
/// 安全的任何一个来源生命周期上，比如提供一个
/// 辅助函数，让它接受宿主值的生命周期作为切片的生命周期的来源，或者通过显式
/// 标注。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(slice_from_ptr_range)]
///
/// use core::slice;
///
/// let x = [1, 2, 3];
/// let range = x.as_ptr_range();
///
/// unsafe {
///     assert_eq!(slice::from_ptr_range(range), &x);
/// }
/// ```
///
/// [valid]: ptr#safety
#[unstable(feature = "slice_from_ptr_range", issue = "89792")]
#[rustc_const_unstable(feature = "const_slice_from_ptr_range", issue = "89792")]
#[track_caller]
pub const unsafe fn from_ptr_range<'a, T>(range: Range<*const T>) -> &'a [T] {
    // SAFETY: the caller must uphold the safety contract for `from_ptr_range`.
    unsafe { from_raw_parts(range.start, range.end.offset_from_unsigned(range.start)) }
}

/// 用一个指针范围构成一个可变切片。
///
/// 这和 [`from_ptr_range`] 的功能相同，只不过返回的是
/// 一个可变切片。
///
/// 这个函数对于和外部接口打交道很有用，那些接口
/// 用两个指针来表示内存中的一个元素范围，
/// 这在 C++ 中很常见。
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * 这个范围的 `start` 指针必须是一个非空、[有效][valid]且正确对齐的指针，
///   指向一个切片的第一个元素。
///
/// * `end` 指针必须是一个[有效][valid]且正确对齐的指针，指向最后一个元素的*后面一个位置*
///   的位置，使得从 end 指针到 start 指针的偏移量
///   就是这个切片的长度。
///
/// * 这个切片的整个内存范围必须包含在单次分配之内！
///   切片永远不能跨越多次分配。
///
/// * 这个范围必须包含 `N` 个连续的、类型为 `T` 的正确初始化的值。
///
/// * 返回的切片所引用的内存，不能通过任何其他指针
///   （不是从返回值派生出来的）来访问，在整个生命周期 `'a` 期间。
///   禁止读访问和写访问。
///
/// * 这个范围的总长度不能大于 `isize::MAX`，
///   并且把这个大小加到 `start` 上不能在地址空间里“绕回”。
///   请参阅 [`pointer::offset`] 的安全文档。
///
/// 注意，用 [`slice::as_mut_ptr_range`] 创建的范围满足这些要求。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果 `T` 是零大小类型（“ZST”），这个函数会 panic。
///
/// # <a id="caveat"></a>注意事项
///
/// 返回的切片的生命周期是从它的用法推断出来的。为了
/// 防止意外误用，建议把生命周期绑定到在当前上下文中
/// 安全的任何一个来源生命周期上，比如提供一个
/// 辅助函数，让它接受宿主值的生命周期作为切片的生命周期的来源，或者通过显式
/// 标注。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(slice_from_ptr_range)]
///
/// use core::slice;
///
/// let mut x = [1, 2, 3];
/// let range = x.as_mut_ptr_range();
///
/// unsafe {
///     assert_eq!(slice::from_mut_ptr_range(range), &mut [1, 2, 3]);
/// }
/// ```
///
/// [valid]: ptr#safety
#[unstable(feature = "slice_from_ptr_range", issue = "89792")]
#[rustc_const_unstable(feature = "const_slice_from_mut_ptr_range", issue = "89792")]
pub const unsafe fn from_mut_ptr_range<'a, T>(range: Range<*mut T>) -> &'a mut [T] {
    // SAFETY: the caller must uphold the safety contract for `from_mut_ptr_range`.
    unsafe { from_raw_parts_mut(range.start, range.end.offset_from_unsigned(range.start)) }
}
