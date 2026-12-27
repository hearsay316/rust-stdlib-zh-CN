// Seemingly inconsequential code changes to this file can lead to measurable
// performance impact on compilation times, due at least in part to the fact
// that the layout code gets called from many instantiations of the various
// collections, resulting in having to optimize down excess IR multiple times.
// Your performance intuition is useless. Run perf.

use crate::error::Error;
use crate::intrinsics::{self, unchecked_add, unchecked_mul, unchecked_sub};
use crate::mem::{Alignment, SizedTypeProperties};
use crate::ptr::NonNull;
use crate::{assert_unsafe_precondition, fmt, mem};

/// 一块内存的布局。
///
/// 一个 `Layout` 实例描述内存的一种特定布局（也就是数据在内存里怎么摆放）。
/// 你要构造出 `Layout`，把它作为输入交给分配器。
///
/// 所有布局都带有一个大小和一个对齐值，这个对齐值是 2 的幂（2、4、8、16……这样的数）。大小在向上取整到
/// `align` 的最近倍数之后，不会溢出 `isize`（也就是说，取整后的值总是会
/// 小于或等于 `isize::MAX`）。
///
/// （注意，布局*并不*要求大小不为零，
/// 尽管 `GlobalAlloc` 要求所有内存请求的
/// 大小都不为零。调用方要么保证像这样的条件
/// 得到满足，要么使用要求更宽松的
/// 特定分配器，要么使用更宽松的 `Allocator` 接口。）
#[stable(feature = "alloc_layout", since = "1.28.0")]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
#[lang = "alloc_layout"]
pub struct Layout {
    // size of the requested block of memory, measured in bytes.
    size: usize,

    // alignment of the requested block of memory, measured in bytes.
    // we ensure that this is always a power-of-two, because API's
    // like `posix_memalign` require it and it is a reasonable
    // constraint to impose on Layout constructors.
    //
    // (However, we do not analogously require `align >= sizeof(void*)`,
    //  even though that is *also* a requirement of `posix_memalign`.)
    align: Alignment,
}

impl Layout {
    /// 根据给定的 `size`（大小）和 `align`（对齐值）构造一个 `Layout`，
    /// 如果下列任何一条条件没有满足，就返回 `LayoutError`。
    /// 这些条件分别是：
    ///
    /// * `align` 不能为零，
    ///
    /// * `align` 必须是 2 的幂，
    ///
    /// * `size` 在向上取整到 `align` 的最近倍数后，
    ///   不能溢出 `isize`（也就是说，取整后的值必须
    ///   小于或等于 `isize::MAX`）。
    #[stable(feature = "alloc_layout", since = "1.28.0")]
    #[rustc_const_stable(feature = "const_alloc_layout_size_align", since = "1.50.0")]
    #[inline]
    pub const fn from_size_align(size: usize, align: usize) -> Result<Self, LayoutError> {
        if Layout::is_size_align_valid(size, align) {
            // SAFETY: Layout::is_size_align_valid checks the preconditions for this call.
            unsafe { Ok(Layout { size, align: mem::transmute(align) }) }
        } else {
            Err(LayoutError)
        }
    }

    #[inline]
    const fn is_size_align_valid(size: usize, align: usize) -> bool {
        let Some(alignment) = Alignment::new(align) else { return false };
        Self::is_size_alignment_valid(size, alignment)
    }

    const fn is_size_alignment_valid(size: usize, alignment: Alignment) -> bool {
        size <= Self::max_size_for_alignment(alignment)
    }

    #[inline(always)]
    const fn max_size_for_alignment(alignment: Alignment) -> usize {
        // (power-of-two implies align != 0.)

        // Rounded up size is:
        //   size_rounded_up = (size + align - 1) & !(align - 1);
        //
        // We know from above that align != 0. If adding (align - 1)
        // does not overflow, then rounding up will be fine.
        //
        // Conversely, &-masking with !(align - 1) will subtract off
        // only low-order-bits. Thus if overflow occurs with the sum,
        // the &-mask cannot subtract enough to undo that overflow.
        //
        // Above implies that checking for summation overflow is both
        // necessary and sufficient.

        // SAFETY: the maximum possible alignment is `isize::MAX + 1`,
        // so the subtraction cannot overflow.
        unsafe { unchecked_sub(isize::MAX as usize + 1, alignment.as_usize()) }
    }

    /// 根据给定的 `size`（大小）和 `alignment`（对齐值）构造一个 `Layout`，
    /// 如果下列任何一条条件没有满足，就返回 `LayoutError`。
    /// 这些条件分别是：
    ///
    /// * `size` 在向上取整到 `alignment` 的最近倍数后，
    ///   不能溢出 `isize`（也就是说，取整后的值必须
    ///   小于或等于 `isize::MAX`）。
    #[unstable(feature = "ptr_alignment_type", issue = "165719")]
    #[inline]
    pub const fn from_size_alignment(
        size: usize,
        alignment: Alignment,
    ) -> Result<Self, LayoutError> {
        if Layout::is_size_alignment_valid(size, alignment) {
            // SAFETY: Layout::size invariants checked above.
            Ok(Layout { size, align: alignment })
        } else {
            Err(LayoutError)
        }
    }

    /// 创建一个布局，跳过所有检查。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 传入的参数必须满足下列函数的前提条件（调用前必须满足的条件）：
    /// [`Layout::from_size_align`]。
    #[stable(feature = "alloc_layout", since = "1.28.0")]
    #[rustc_const_stable(feature = "const_alloc_layout_unchecked", since = "1.36.0")]
    #[must_use]
    #[inline]
    #[track_caller]
    pub const unsafe fn from_size_align_unchecked(size: usize, align: usize) -> Self {
        assert_unsafe_precondition!(
            check_library_ub,
            "Layout::from_size_align_unchecked requires that align is a power of 2 \
            and the rounded-up allocation size does not exceed isize::MAX",
            (
                size: usize = size,
                align: usize = align,
            ) => Layout::is_size_align_valid(size, align)
        );
        // SAFETY: the caller is required to uphold the preconditions.
        unsafe { Layout { size, align: mem::transmute(align) } }
    }

    /// 创建一个布局，跳过所有检查。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数是 unsafe（不安全）的，因为它不检查
    /// [`Layout::from_size_alignment`] 所要求的前提条件。
    #[unstable(feature = "ptr_alignment_type", issue = "165719")]
    #[must_use]
    #[inline]
    #[track_caller]
    pub const unsafe fn from_size_alignment_unchecked(size: usize, alignment: Alignment) -> Self {
        assert_unsafe_precondition!(
            check_library_ub,
            "Layout::from_size_alignment_unchecked requires \
            that the rounded-up allocation size does not exceed isize::MAX",
            (
                size: usize = size,
                alignment: Alignment = alignment,
            ) => Layout::is_size_alignment_valid(size, alignment)
        );
        // SAFETY: the caller is required to uphold the preconditions.
        Layout { size, align: alignment }
    }

    /// 这种布局的内存块的最小大小，以字节为单位。
    #[stable(feature = "alloc_layout", since = "1.28.0")]
    #[rustc_const_stable(feature = "const_alloc_layout_size_align", since = "1.50.0")]
    #[must_use]
    #[inline]
    pub const fn size(&self) -> usize {
        self.size
    }

    /// 这种布局的内存块的最小字节对齐（起始地址必须是某个数的倍数）。
    ///
    /// 返回的对齐值保证是 2 的幂。
    #[stable(feature = "alloc_layout", since = "1.28.0")]
    #[rustc_const_stable(feature = "const_alloc_layout_size_align", since = "1.50.0")]
    #[must_use = "this returns the minimum alignment, \
                  without modifying the layout"]
    #[inline]
    pub const fn align(&self) -> usize {
        self.align.as_usize()
    }

    /// 这种布局的内存块的最小字节对齐（起始地址必须是某个数的倍数）。
    ///
    /// 返回的对齐值保证是 2 的幂。
    #[unstable(feature = "ptr_alignment_type", issue = "165719")]
    #[must_use = "this returns the minimum alignment, without modifying the layout"]
    #[inline]
    pub const fn alignment(&self) -> Alignment {
        self.align
    }

    /// 构造一个适合存放 `T` 类型值的 `Layout`。
    #[stable(feature = "alloc_layout", since = "1.28.0")]
    #[rustc_const_stable(feature = "alloc_layout_const_new", since = "1.42.0")]
    #[must_use]
    #[inline]
    pub const fn new<T>() -> Self {
        <T as SizedTypeProperties>::LAYOUT
    }

    /// 生成一个布局，它描述的是一块可用来
    /// 为 `T` 存放底层数据的记录（它可以是 trait
    /// 或者切片这类大小不确定的类型）。
    #[stable(feature = "alloc_layout", since = "1.28.0")]
    #[rustc_const_stable(feature = "const_alloc_layout", since = "1.85.0")]
    #[must_use]
    #[inline]
    pub const fn for_value<T: ?Sized>(t: &T) -> Self {
        let (size, alignment) = (size_of_val(t), Alignment::of_val(t));
        // SAFETY: see rationale in `new` for why this is using the unsafe variant
        unsafe { Layout::from_size_alignment_unchecked(size, alignment) }
    }

    /// 生成一个布局，它描述的是一块可用来
    /// 为 `T` 存放底层数据的记录（它可以是 trait
    /// 或者切片这类大小不确定的类型）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果这个指针可以安全地重新借用（再借一次）为 `&T`，那么调用本函数就是安全的，
    /// （这种情况下你也可以调用 [`for_value`][Self::for_value]）。
    /// 否则，必须满足下列条件：
    ///
    /// - 如果 `T` 是 `Sized`（大小在编译时就已知）的，那么调用本函数总是安全的。
    /// - 如果 `T` 大小不确定的尾部（最后那一段大小不定的部分）是：
    ///     - [切片][slice] `[U]`、`str`，或者 [trait 对象][trait object] `dyn Trait`，那么*整个值*的大小
    ///       （动态尾部的长度 + 大小固定的前缀部分）必须能装进 `isize`。
    ///       对于动态尾部长度为 0 的特殊情况，本函数
    ///       可以安全调用。
    //        NOTE: the reason this is safe is that if an overflow were to occur already with size 0,
    //        then we would stop compilation as even the "statically known" part of the type would
    //        already be too big (or the call may be in dead code and optimized away, but then it
    //        doesn't matter).
    ///     - 目前不存在其他种类的大小不确定的尾部，能够满足本
    ///       函数的 trait 约束（对类型提出的要求）。如果将来引入了更多种类的大小不确定的尾部，
    ///       那就必须先扩充本函数的文档，之后才能把它用于这些类型。
    ///
    /// 这里说的*大小不确定的尾部*，是指沿着元组或结构体的最后一个
    /// 字段一层一层往下找（递归地找），最后到达的那个内置的大小不确定的类型。
    ///
    /// 由这些规则可以推出：只要允许把 `val` 转换成
    /// 共享引用（可以同时存在多个的那种引用），也就允许调用本函数。
    ///
    /// [trait object]: ../../book/ch17-02-trait-objects.html
    /// [extern type]: ../../unstable-book/language-features/extern-types.html
    #[stable(feature = "layout_for_ptr", since = "1.99.0")]
    #[rustc_const_stable(feature = "layout_for_ptr", since = "1.99.0")]
    #[must_use]
    #[inline]
    pub const unsafe fn for_value_raw<T: ?Sized>(val: *const T) -> Self {
        // SAFETY: we pass along the prerequisites of these functions to the caller
        let (size, alignment) = unsafe { (mem::size_of_val_raw(val), Alignment::of_val_raw(val)) };
        // SAFETY: see rationale in `new` for why this is using the unsafe variant
        unsafe { Layout::from_size_alignment_unchecked(size, alignment) }
    }

    /// 创建一个悬空指针（不指向可用内存的指针），类型为 `NonNull`，但它满足此 Layout 的对齐要求。
    ///
    /// 注意，返回的指针的地址有可能恰好
    /// 是某个有效指针的地址，所以不能把它当作
    /// 表示“尚未初始化”的哨兵值（专门用来标记某种特殊状态的值）来用。
    /// 延迟分配内存的类型（等到真正需要时才申请内存的类型），必须用别的办法来记录是否已经初始化。
    #[stable(feature = "alloc_layout_extra", since = "1.95.0")]
    #[rustc_const_stable(feature = "alloc_layout_extra", since = "1.95.0")]
    #[must_use]
    #[inline]
    pub const fn dangling_ptr(&self) -> NonNull<u8> {
        NonNull::without_provenance(self.align.as_nonzero_usize())
    }

    /// 创建一个布局，它描述的是一块记录，这块记录能容纳一个
    /// 布局与 `self` 相同的值，并且还按
    /// 对齐值 `align`（以字节为单位）对齐。
    ///
    /// 如果 `self` 已经满足指定的对齐要求，就返回
    /// `self`。
    ///
    /// 注意，这个方法不会给整体大小添加任何
    /// 填充（为了满足对齐而多占的字节），不管返回的布局是否具有不同的
    /// 对齐值。换句话说，如果 `K` 的大小是 16，那么 `K.align_to(32)`
    /// 的大小*仍然*是 16。
    ///
    /// 如果 `self.size()` 与给定的
    /// `align` 组合起来违反了 [`Layout::from_size_align`] 中列出的条件，就返回一个错误。
    #[stable(feature = "alloc_layout_manipulation", since = "1.44.0")]
    #[rustc_const_stable(feature = "const_alloc_layout", since = "1.85.0")]
    #[inline]
    pub const fn align_to(&self, align: usize) -> Result<Self, LayoutError> {
        if let Some(alignment) = Alignment::new(align) {
            self.adjust_alignment_to(alignment)
        } else {
            Err(LayoutError)
        }
    }

    /// 创建一个布局，它描述的是一块记录，这块记录能容纳一个
    /// 布局与 `self` 相同的值，并且还按
    /// 对齐值 `alignment` 对齐。
    ///
    /// 如果 `self` 已经满足指定的对齐要求，就返回
    /// `self`。
    ///
    /// 注意，这个方法不会给整体大小添加任何
    /// 填充（为了满足对齐而多占的字节），不管返回的布局是否具有不同的
    /// 对齐值。换句话说，如果 `K` 的大小是 16，那么 `K.align_to(32)`
    /// 的大小*仍然*是 16。
    ///
    /// 如果 `self.size()` 与给定的
    /// `alignment` 组合起来违反了 [`Layout::from_size_alignment`] 中列出的条件，就返回一个错误。
    #[unstable(feature = "ptr_alignment_type", issue = "165719")]
    #[inline]
    pub const fn adjust_alignment_to(&self, alignment: Alignment) -> Result<Self, LayoutError> {
        Layout::from_size_alignment(self.size, Alignment::max(self.align, alignment))
    }

    /// 返回必须在 `self` 后面插入的填充量（字节数），
    /// 这样才能让接下来的地址满足 `alignment`。
    ///
    /// 例如，如果 `self.size()` 是 9，那么 `self.padding_needed_for(alignment4)`
    /// （其中 `alignment4.as_usize() == 4`）
    /// 会返回 3，因为至少需要这么多字节的填充，才能得到一个 4 对齐（地址是 4 的倍数）的地址
    /// （这里假设对应的
    /// 内存块本身是从一个 4 对齐的地址开始的）。
    ///
    /// 注意，返回的值要派得上用场，就需要 `alignment`
    /// 小于或等于整块已分配内存的起始
    /// 地址所具有的对齐值。满足这个限制的一种办法是，保证
    /// `alignment.as_usize() <= self.align()`。
    #[unstable(feature = "ptr_alignment_type", issue = "165719")]
    #[must_use = "this returns the padding needed, without modifying the `Layout`"]
    #[inline]
    pub const fn padding_needed_for(&self, alignment: Alignment) -> usize {
        let len_rounded_up = self.size_rounded_up_to_custom_alignment(alignment);
        // SAFETY: Cannot overflow because the rounded-up value is never less
        unsafe { unchecked_sub(len_rounded_up, self.size) }
    }

    /// 返回大于或等于 `self.size()` 的 `align` 的最小倍数。
    ///
    /// 它最多只能返回 `Alignment::MAX`（也就是 `isize::MAX + 1`），
    /// 因为原来的大小最多是 `isize::MAX`。
    #[inline]
    const fn size_rounded_up_to_custom_alignment(&self, alignment: Alignment) -> usize {
        // SAFETY:
        // Rounded up value is:
        //   size_rounded_up = (size + align - 1) & !(align - 1);
        //
        // The arithmetic we do here can never overflow:
        //
        // 1. align is guaranteed to be > 0, so align - 1 is always
        //    valid.
        //
        // 2. size is at most `isize::MAX`, so adding `align - 1` (which is at
        //    most `isize::MAX`) can never overflow a `usize`.
        //
        // 3. masking by the alignment can remove at most `align - 1`,
        //    which is what we just added, thus the value we return is never
        //    less than the original `size`.
        //
        // (Size 0 Align MAX is already aligned, so stays the same, but things like
        // Size 1 Align MAX or Size isize::MAX Align 2 round up to `isize::MAX + 1`.)
        unsafe {
            let align_m1 = unchecked_sub(alignment.as_usize(), 1);
            unchecked_add(self.size, align_m1) & !align_m1
        }
    }

    /// 把这个布局的大小向上取整到这个布局的
    /// 对齐值的倍数，由此创建一个新的布局。
    ///
    /// 这等价于把 `padding_needed_for` 的结果
    /// 加到这个布局当前的大小上。
    #[stable(feature = "alloc_layout_manipulation", since = "1.44.0")]
    #[rustc_const_stable(feature = "const_alloc_layout", since = "1.85.0")]
    #[must_use = "this returns a new `Layout`, \
                  without modifying the original"]
    #[inline]
    pub const fn pad_to_align(&self) -> Layout {
        // This cannot overflow. Quoting from the invariant of Layout:
        // > `size`, when rounded up to the nearest multiple of `align`,
        // > must not overflow isize (i.e., the rounded value must be
        // > less than or equal to `isize::MAX`)
        let new_size = self.size_rounded_up_to_custom_alignment(self.align);

        // SAFETY: padded size is guaranteed to not exceed `isize::MAX`.
        unsafe { Layout::from_size_alignment_unchecked(new_size, self.alignment()) }
    }

    /// 创建一个布局，它描述的是 `n` 个
    /// `self` 实例组成的记录，每两个实例之间留有合适大小的填充，
    /// 以保证每个实例都得到它所要求的大小和
    /// 对齐值。成功时返回 `(k, offs)`，其中 `k` 是
    /// 整个数组的布局，`offs` 是数组中
    /// 每个元素的起始位置之间的距离。
    ///
    /// 不包括最后一个元素后面的填充。
    ///
    /// （元素之间的这个距离有时被称为“步长”（stride）。）
    ///
    /// 发生算术溢出时，返回 `LayoutError`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::alloc::Layout;
    ///
    /// // All rust types have a size that's a multiple of their alignment.
    /// let normal = Layout::from_size_align(12, 4).unwrap();
    /// let repeated = normal.repeat(3).unwrap();
    /// assert_eq!(repeated, (Layout::from_size_align(36, 4).unwrap(), 12));
    ///
    /// // But you can manually make layouts which don't meet that rule.
    /// let padding_needed = Layout::from_size_align(6, 4).unwrap();
    /// let repeated = padding_needed.repeat(3).unwrap();
    /// assert_eq!(repeated, (Layout::from_size_align(22, 4).unwrap(), 8));
    ///
    /// // Repeating an element zero times has zero size, but keeps the alignment (like `[T; 0]`)
    /// let repeated = normal.repeat(0).unwrap();
    /// assert_eq!(repeated, (Layout::from_size_align(0, 4).unwrap(), 12));
    /// let repeated = padding_needed.repeat(0).unwrap();
    /// assert_eq!(repeated, (Layout::from_size_align(0, 4).unwrap(), 8));
    /// ```
    #[stable(feature = "alloc_layout_extra", since = "1.95.0")]
    #[rustc_const_stable(feature = "alloc_layout_extra", since = "1.95.0")]
    #[inline]
    pub const fn repeat(&self, n: usize) -> Result<(Self, usize), LayoutError> {
        // FIXME(const-hack): the following could be way shorter with `?`
        let padded = self.pad_to_align();
        let Ok(result) = (if let Some(k) = n.checked_sub(1) {
            let Ok(repeated) = padded.repeat_packed(k) else {
                return Err(LayoutError);
            };
            repeated.extend_packed(*self)
        } else {
            debug_assert!(n == 0);
            self.repeat_packed(0)
        }) else {
            return Err(LayoutError);
        };
        Ok((result, padded.size()))
    }

    /// 创建一个布局，它描述的是 `self` 后面跟着
    /// `next` 的记录，其中包含让 `next` 得到
    /// 正确对齐所需的全部填充，但*不含尾部填充*。
    ///
    /// 为了与 C 语言的表示布局 `repr(C)` 保持一致，你应该
    /// 在用所有字段扩展完这个布局之后，再调用 `pad_to_align`。
    /// （没有办法与 Rust 默认的表示布局
    /// `repr(Rust)` 保持一致，因为它是没有明确规定的。）
    ///
    /// 注意，得到的布局的对齐值会是
    /// `self` 和 `next` 两者对齐值中较大的那个，这是为了保证两部分都能正确对齐。
    ///
    /// 返回 `Ok((k, offset))`，其中 `k` 是拼接后的
    /// 记录的布局，`offset` 是一个以字节计的相对位置，它指的是
    /// 嵌在拼接后记录里的 `next` 的起点
    /// （假设记录本身从偏移量 0 开始）。
    ///
    /// 发生算术溢出时，返回 `LayoutError`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 要根据字段的布局来计算一个 `#[repr(C)]` 结构体的布局，以及
    /// 它各个字段的偏移量（字段起点离结构体开头多远）：
    ///
    /// ```rust
    /// # use std::alloc::{Layout, LayoutError};
    /// pub fn repr_c(fields: &[Layout]) -> Result<(Layout, Vec<usize>), LayoutError> {
    ///     let mut offsets = Vec::new();
    ///     let mut layout = Layout::from_size_align(0, 1)?;
    ///     for &field in fields {
    ///         let (new_layout, offset) = layout.extend(field)?;
    ///         layout = new_layout;
    ///         offsets.push(offset);
    ///     }
    ///     // Remember to finalize with `pad_to_align`!
    ///     Ok((layout.pad_to_align(), offsets))
    /// }
    /// # // test that it works
    /// # #[repr(C)] struct S { a: u64, b: u32, c: u16, d: u32 }
    /// # let s = Layout::new::<S>();
    /// # let u16 = Layout::new::<u16>();
    /// # let u32 = Layout::new::<u32>();
    /// # let u64 = Layout::new::<u64>();
    /// # assert_eq!(repr_c(&[u64, u32, u16, u32]), Ok((s, vec![0, 8, 12, 16])));
    /// ```
    #[stable(feature = "alloc_layout_manipulation", since = "1.44.0")]
    #[rustc_const_stable(feature = "const_alloc_layout", since = "1.85.0")]
    #[inline]
    pub const fn extend(&self, next: Self) -> Result<(Self, usize), LayoutError> {
        let new_alignment = Alignment::max(self.align, next.align);
        let offset = self.size_rounded_up_to_custom_alignment(next.align);

        // SAFETY: `offset` is at most `isize::MAX + 1` (such as from aligning
        // to `Alignment::MAX`) and `next.size` is at most `isize::MAX` (from the
        // `Layout` type invariant).  Thus the largest possible `new_size` is
        // `isize::MAX + 1 + isize::MAX`, which is `usize::MAX`, and cannot overflow.
        let new_size = unsafe { unchecked_add(offset, next.size) };

        if let Ok(layout) = Layout::from_size_alignment(new_size, new_alignment) {
            Ok((layout, offset))
        } else {
            Err(LayoutError)
        }
    }

    /// 创建一个布局，它描述的是 `n` 个
    /// `self` 实例组成的记录，各个实例之间没有填充。
    ///
    /// 注意，与 `repeat` 不同，`repeat_packed` 不保证
    /// 重复出现的 `self` 实例都能正确
    /// 对齐，即使单个 `self` 实例本身是正确
    /// 对齐的。换句话说，如果用
    /// `repeat_packed` 返回的布局来分配一个数组，并不
    /// 保证数组里的所有元素都正确
    /// 对齐。
    ///
    /// 发生算术溢出时，返回 `LayoutError`。
    #[stable(feature = "alloc_layout_extra", since = "1.95.0")]
    #[rustc_const_stable(feature = "alloc_layout_extra", since = "1.95.0")]
    #[inline]
    pub const fn repeat_packed(&self, n: usize) -> Result<Self, LayoutError> {
        if intrinsics::is_val_statically_known(self.size) {
            let Layout { size: element_size, align: alignment } = *self;

            // We need to check two things about the size:
            //
            //  - That the total size won't overflow a `usize`, and
            //  - That the total size still fits in an `isize`.
            //
            // By using division we can check them both with a single threshold. That'd usually be a
            // bad idea, but here we know that the element size is constant, so no actual division
            // is emitted.
            //
            // The alignment is likely also a constant, and then the compiler will fold all of it.
            if element_size != 0 && n > Layout::max_size_for_alignment(alignment) / element_size {
                return Err(LayoutError);
            }

            // SAFETY: We just checked that we won't overflow `usize` when we multiply.
            // This is a useless hint inside this function, but after inlining this helps
            // deduplicate checks for whether the overall capacity is zero (e.g., in RawVec's
            // allocation path) before/after this multiplication.
            let array_size = unsafe { unchecked_mul(element_size, n) };

            // SAFETY: We just checked above that the `array_size` will not
            // exceed `isize::MAX` even when rounded up to the alignment.
            // And `Alignment` guarantees it's a power of two.
            unsafe { Ok(Layout::from_size_alignment_unchecked(array_size, alignment)) }
        } else if let Some(size) = self.size.checked_mul(n) {
            // The safe constructor is called here to enforce the isize size limit.
            Layout::from_size_alignment(size, self.align)
        } else {
            Err(LayoutError)
        }
    }

    /// 创建一个布局（layout，即对一块内存的大小和对齐要求的描述），它描述一条这样的记录：先是 `self`，
    /// 后面紧跟 `next`，两者之间不额外添加填充（为了对齐而补上的字节）。由于没有
    /// 插入填充，所以 `next` 的对齐要求无关紧要，
    /// 而且*完全*不会计入最后得到的布局。
    ///
    /// 如果出现算术溢出（数值超出类型能表示的范围），就返回 `LayoutError`。
    #[stable(feature = "alloc_layout_extra", since = "1.95.0")]
    #[rustc_const_stable(feature = "alloc_layout_extra", since = "1.95.0")]
    #[inline]
    pub const fn extend_packed(&self, next: Self) -> Result<Self, LayoutError> {
        // SAFETY: each `size` is at most `isize::MAX == usize::MAX/2`, so the
        // sum is at most `usize::MAX/2*2 == usize::MAX - 1`, and cannot overflow.
        let new_size = unsafe { unchecked_add(self.size, next.size) };
        // The safe constructor enforces that the new size isn't too big for the alignment
        Layout::from_size_alignment(new_size, self.align)
    }

    /// 创建一个布局，描述 `[T; n]`（含 n 个 T 的数组）这样一条记录。
    ///
    /// 如果出现算术溢出，或者总大小会超过
    /// `isize::MAX`，就返回 `LayoutError`。
    #[stable(feature = "alloc_layout_manipulation", since = "1.44.0")]
    #[rustc_const_stable(feature = "const_alloc_layout", since = "1.85.0")]
    #[inline]
    pub const fn array<T>(n: usize) -> Result<Self, LayoutError> {
        // Reduce the amount of code we need to monomorphize per `T`.
        T::LAYOUT.repeat_packed(n)
    }
}

#[stable(feature = "alloc_layout", since = "1.28.0")]
#[deprecated(
    since = "1.52.0",
    note = "Name does not follow std convention, use LayoutError",
    suggestion = "LayoutError"
)]
/// [`LayoutError`] 的旧名字。
pub type LayoutErr = LayoutError;

/// `LayoutError` 会在下面的情况下返回：传给
/// `Layout::from_size_align`
/// 或其他某个 `Layout` 构造函数（用来创建值的函数）
/// 的参数，不满足文档写明的约束。
#[stable(feature = "alloc_layout_error", since = "1.50.0")]
#[non_exhaustive]
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LayoutError;

#[stable(feature = "alloc_layout", since = "1.28.0")]
impl Error for LayoutError {}

// (we need this for downstream impl of trait Error)
#[stable(feature = "alloc_layout", since = "1.28.0")]
impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("invalid parameters to Layout::from_size_align")
    }
}
