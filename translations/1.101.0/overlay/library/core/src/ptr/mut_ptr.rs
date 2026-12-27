use super::*;
use crate::cmp::Ordering::{Equal, Greater, Less};
use crate::intrinsics::const_eval_select;
use crate::marker::{Destruct, PointeeSized};
use crate::slice::{self, SliceIndex};
use crate::{hint, mem};

impl<T: PointeeSized> *mut T {
    #[doc = include_str!("docs/is_null.md")]
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = [1, 2, 3];
    /// let ptr: *mut u32 = s.as_mut_ptr();
    /// assert!(!ptr.is_null());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_ptr_is_null", since = "1.84.0")]
    #[rustc_diagnostic_item = "ptr_is_null"]
    #[inline]
    pub const fn is_null(self) -> bool {
        self.cast_const().is_null()
    }

    /// 转换为另一种类型的指针。
    #[stable(feature = "ptr_cast", since = "1.38.0")]
    #[rustc_const_stable(feature = "const_ptr_cast", since = "1.38.0")]
    #[rustc_diagnostic_item = "ptr_cast"]
    #[inline(always)]
    pub const fn cast<U>(self) -> *mut U {
        self as _
    }

    /// 通过检查对齐来尝试把指针转换为另一种类型的指针。
    ///
    /// 如果指针正确对齐到了目标类型，它就会被
    /// 转换为目标类型。否则，返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// let mut x = 0u64;
    ///
    /// let aligned: *mut u64 = &mut x;
    /// let unaligned = unsafe { aligned.byte_add(1) };
    ///
    /// assert!(aligned.try_cast_aligned::<u32>().is_some());
    /// assert!(unaligned.try_cast_aligned::<u32>().is_none());
    /// ```
    #[stable(feature = "pointer_try_cast_aligned", since = "1.101.0")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub fn try_cast_aligned<U>(self) -> Option<*mut U> {
        if self.is_aligned_to(align_of::<U>()) { Some(self.cast()) } else { None }
    }

    /// 在另一种类型的新指针中使用这个地址值。
    ///
    /// 这个操作会忽略它的 `meta` 操作数的地址部分，并丢弃已有的
    /// `self` 的元数据。对于指向有大小的类型的指针（瘦指针），这和
    /// 简单转换的效果相同。对于指向无大小类型的指针（胖指针），这会把地址
    /// 和新的元数据（例如切片长度或 `dyn` 虚表）重新组合起来。
    ///
    /// 得到的指针会带有 `self` 的来源信息。这个操作在语义上
    /// 和用 `self` 的数据指针值、但配上另一个操作数的元数据来创建一个新指针是一样的，
    /// 那个操作数就是 `meta`，是胖指针还是瘦指针取决于 `meta` 操作数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 这个函数主要用于让指针算术能用在可能是胖
    /// 指针的指针上。它把指针转换成指向有大小的类型的指针，以便使用偏移操作，然后
    /// 再把它和原来的元数据重新组合起来。
    ///
    /// ```
    /// #![feature(set_ptr_value)]
    /// # use core::fmt::Debug;
    /// let mut arr: [i32; 3] = [1, 2, 3];
    /// let mut ptr = arr.as_mut_ptr() as *mut dyn Debug;
    /// let thin = ptr as *mut u8;
    /// unsafe {
    ///     ptr = thin.add(8).with_metadata_of(ptr);
    ///     # assert_eq!(*(ptr as *mut i32), 3);
    ///     println!("{:?}", &*ptr); // will print "3"
    /// }
    /// ```
    ///
    /// # <a id="incorrect-usage"></a>*不正确*的用法
    ///
    /// 指针的来源信息*不会*被组合。结果只能用来引用
    /// `self` 所允许的地址。
    ///
    /// ```rust,no_run
    /// #![feature(set_ptr_value)]
    /// let mut x = 0u32;
    /// let mut y = 1u32;
    ///
    /// let x = (&mut x) as *mut u32;
    /// let y = (&mut y) as *mut u32;
    ///
    /// let offset = (x as usize - y as usize) / 4;
    /// let bad = x.wrapping_add(offset).with_metadata_of(y);
    ///
    /// // This dereference is UB. The pointer only has provenance for `x` but points to `y`.
    /// println!("{:?}", unsafe { &*bad });
    /// ```
    #[unstable(feature = "set_ptr_value", issue = "75091")]
    #[must_use = "returns a new pointer rather than modifying its argument"]
    #[inline]
    pub const fn with_metadata_of<U>(self, meta: *const U) -> *mut U
    where
        U: PointeeSized,
    {
        from_raw_parts_mut::<U>(self as *mut (), metadata(meta))
    }

    /// 只改变常量性（const 还是 mut），不改变类型。
    ///
    /// 这比 `as` 稍微安全一点，因为如果代码被
    /// 重构了，它不会悄悄地改变类型。
    ///
    /// 虽然并不是严格需要的（`*mut T` 会强制转换为 `*const T`），提供它是为了和
    /// `*const T` 上的 [`cast_mut`] 对称，并且如果用它代替隐式
    /// 强制转换，可能有文档上的价值。
    ///
    /// [`cast_mut`]: pointer::cast_mut
    #[stable(feature = "ptr_const_cast", since = "1.65.0")]
    #[rustc_const_stable(feature = "ptr_const_cast", since = "1.65.0")]
    #[rustc_diagnostic_item = "ptr_cast_const"]
    #[inline(always)]
    pub const fn cast_const(self) -> *const T {
        self as _
    }

    #[doc = include_str!("./docs/addr.md")]
    ///
    /// [without_provenance]: without_provenance_mut
    #[must_use]
    #[inline(always)]
    #[expect(clippy::transmutes_expressible_as_ptr_casts, reason = "implements pointer cast")]
    #[stable(feature = "strict_provenance", since = "1.84.0")]
    pub fn addr(self) -> usize {
        // A pointer-to-integer transmute currently has exactly the right semantics: it returns the
        // address without exposing the provenance. Note that this is *not* a stable guarantee about
        // transmute semantics, it relies on sysroot crates having special status.
        // SAFETY: Pointer-to-integer transmutes are valid (if you are okay with losing the
        // provenance).
        unsafe { mem::transmute(self.cast::<()>()) }
    }

    /// 暴露指针的[“来源信息”（provenance）][crate::ptr#provenance]部分，以便将来在
    /// [`with_exposed_provenance_mut`] 中使用，并返回“地址”部分。
    ///
    /// 这等价于 `self as usize`，它在语义上丢弃来源信息。
    /// 此外，这个操作（和 `as` 转换一样）有一个隐含的副作用：把
    /// 来源信息标记为“已暴露”，所以在支持的平台（硬件和系统）上，以后可以调用
    /// [`with_exposed_provenance_mut`] 来重新构造原来的指针，包括它的来源信息。
    ///
    /// 由于固有的歧义，帮助你遵守 Rust 内存模型的工具可能不支持 [`with_exposed_provenance_mut`]。
    /// 推荐尽可能使用
    /// [严格的来源信息（Strict Provenance）][crate::ptr#strict-provenance] API，例如 [`with_addr`][pointer::with_addr]，
    /// 在这种情况下应该用 [`addr`][pointer::addr] 代替 `expose_provenance`。
    ///
    /// 在大多数平台上，这会产生一个和原来的指针字节相同的值，
    /// 因为所有字节都专门用来描述地址。需要在这个指针中存储
    /// 额外信息的平台可能不支持这个操作，因为“暴露”这个
    /// 副作用是让 [`with_exposed_provenance_mut`] 能工作所必需的，而它通常是
    /// 不可用的。
    ///
    /// 这是一个[暴露的来源信息（Exposed Provenance）][crate::ptr#exposed-provenance] API。
    ///
    /// [`with_exposed_provenance_mut`]: with_exposed_provenance_mut
    #[inline(always)]
    #[stable(feature = "exposed_provenance", since = "1.84.0")]
    #[expect(implicit_provenance_casts, reason = "this *is* the replacement")]
    pub fn expose_provenance(self) -> usize {
        self.cast::<()>() as usize
    }

    /// 创建一个新指针，它的地址是给定的，它的[来源信息][crate::ptr#provenance]取自
    /// `self`。
    ///
    /// 这和 `addr as *mut T` 转换类似，但它会把
    /// `self` 的*来源信息*复制到新指针上。
    /// 这避免了单目转换固有的歧义。
    ///
    /// 这等价于用 [`wrapping_offset`][pointer::wrapping_offset] 把
    /// `self` 偏移到给定的地址，因此有完全相同的能力和限制。
    ///
    /// 这是一个[严格的来源信息（Strict Provenance）][crate::ptr#strict-provenance] API。
    #[must_use]
    #[inline]
    #[stable(feature = "strict_provenance", since = "1.84.0")]
    pub fn with_addr(self, addr: usize) -> Self {
        // This should probably be an intrinsic to avoid doing any sort of arithmetic, but
        // meanwhile, we can implement it with `wrapping_offset`, which preserves the pointer's
        // provenance.
        let self_addr = self.addr() as isize;
        let dest_addr = addr as isize;
        let offset = dest_addr.wrapping_sub(self_addr);
        self.wrapping_byte_offset(offset)
    }

    /// 通过把 `self` 的地址映射到一个新地址来创建一个新指针，同时保留原来的
    /// 指针的[来源信息][crate::ptr#provenance]。
    ///
    /// 这是 [`with_addr`][pointer::with_addr] 的简便写法，细节请看那个方法。
    ///
    /// 这是一个[严格的来源信息（Strict Provenance）][crate::ptr#strict-provenance] API。
    #[must_use]
    #[inline]
    #[stable(feature = "strict_provenance", since = "1.84.0")]
    pub fn map_addr(self, f: impl FnOnce(usize) -> usize) -> Self {
        self.with_addr(f(self.addr()))
    }

    /// 把一个（可能是宽的）指针分解为它的数据指针部分和元数据部分。
    ///
    /// 以后可以用 [`from_raw_parts_mut`] 重新构造这个指针。
    #[unstable(feature = "ptr_metadata", issue = "81513")]
    #[inline]
    pub const fn to_raw_parts(self) -> (*mut (), <T as super::Pointee>::Metadata) {
        (self.cast(), super::metadata(self))
    }

    #[doc = include_str!("./docs/as_ref.md")]
    ///
    /// ```
    /// let ptr: *mut u8 = &mut 10u8 as *mut u8;
    ///
    /// unsafe {
    ///     let val_back = ptr.as_ref_unchecked();
    ///     println!("We got back the value: {val_back}!");
    /// }
    /// ```
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let ptr: *mut u8 = &mut 10u8 as *mut u8;
    ///
    /// unsafe {
    ///     if let Some(val_back) = ptr.as_ref() {
    ///         println!("We got back the value: {val_back}!");
    ///     }
    /// }
    /// ```
    ///
    /// # <a id="see-also"></a>另请参阅
    ///
    /// 可变版本请参阅 [`as_mut`]。
    ///
    /// [`is_null`]: #method.is_null-1
    /// [`as_uninit_ref`]: #method.as_uninit_ref-1
    /// [`as_ref_unchecked`]: #method.as_ref_unchecked-1
    /// [`as_mut`]: #method.as_mut
    #[stable(feature = "ptr_as_ref", since = "1.9.0")]
    #[rustc_const_stable(feature = "const_ptr_is_null", since = "1.84.0")]
    #[inline]
    pub const unsafe fn as_ref<'a>(self) -> Option<&'a T> {
        // SAFETY: the caller must guarantee that `self` is valid for a
        // reference if it isn't null.
        if self.is_null() { None } else { unsafe { Some(&*self) } }
    }

    /// 返回一个指向这个指针后面的值的共享引用。
    /// 如果这个指针可能是空的，或者这个值可能是未初始化的，就必须改用 [`as_uninit_ref`]。
    /// 如果这个指针可能是空的，但已知这个值已经初始化了，就必须改用 [`as_ref`]。
    ///
    /// 可变版本请参阅 [`as_mut_unchecked`]。
    ///
    /// [`as_ref`]: #method.as_ref
    /// [`as_uninit_ref`]: #method.as_uninit_ref
    /// [`as_mut_unchecked`]: #method.as_mut_unchecked
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用这个方法时，你必须确保这个指针[可以转换为引用](crate::ptr#pointer-to-reference-conversion)。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let ptr: *mut u8 = &mut 10u8 as *mut u8;
    ///
    /// unsafe {
    ///     println!("We got back the value: {}!", ptr.as_ref_unchecked());
    /// }
    /// ```
    #[stable(feature = "ptr_as_ref_unchecked", since = "1.95.0")]
    #[rustc_const_stable(feature = "ptr_as_ref_unchecked", since = "1.95.0")]
    #[inline]
    #[must_use]
    pub const unsafe fn as_ref_unchecked<'a>(self) -> &'a T {
        // SAFETY: the caller must guarantee that `self` is valid for a reference
        unsafe { &*self }
    }

    #[doc = include_str!("./docs/as_uninit_ref.md")]
    ///
    /// [`is_null`]: #method.is_null-1
    /// [`as_ref`]: pointer#method.as_ref-1
    ///
    /// # <a id="see-also"></a>另请参阅
    /// 可变版本请参阅 [`as_uninit_mut`]。
    ///
    /// [`as_uninit_mut`]: #method.as_uninit_mut
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ptr_as_uninit)]
    ///
    /// let ptr: *mut u8 = &mut 10u8 as *mut u8;
    ///
    /// unsafe {
    ///     if let Some(val_back) = ptr.as_uninit_ref() {
    ///         println!("We got back the value: {}!", val_back.assume_init());
    ///     }
    /// }
    /// ```
    #[inline]
    #[unstable(feature = "ptr_as_uninit", issue = "75402")]
    pub const unsafe fn as_uninit_ref<'a>(self) -> Option<&'a MaybeUninit<T>>
    where
        T: Sized,
    {
        // SAFETY: the caller must guarantee that `self` meets all the
        // requirements for a reference.
        if self.is_null() { None } else { Some(unsafe { &*(self as *const MaybeUninit<T>) }) }
    }

    #[doc = include_str!("./docs/offset.md")]
    ///
    /// 如果这些限制很难满足，可以考虑改用 [`wrapping_offset`](#method.wrapping_offset)。
    /// 此方法唯一的好处是，它
    /// 能让编译器进行更积极的优化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = [1, 2, 3];
    /// let ptr: *mut u32 = s.as_mut_ptr();
    ///
    /// unsafe {
    ///     assert_eq!(2, *ptr.offset(1));
    ///     assert_eq!(3, *ptr.offset(2));
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "returns a new pointer rather than modifying its argument"]
    #[rustc_const_stable(feature = "const_ptr_offset", since = "1.61.0")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn offset(self, count: isize) -> *mut T
    where
        T: Sized,
    {
        #[inline]
        #[rustc_allow_const_fn_unstable(const_eval_select)]
        const fn runtime_offset_nowrap(this: *const (), count: isize, size: usize) -> bool {
            // We can use const_eval_select here because this is only for UB checks.
            const_eval_select!(
                @capture { this: *const (), count: isize, size: usize } -> bool:
                if const {
                    true
                } else {
                    // `size` is the size of a Rust type, so we know that
                    // `size <= isize::MAX` and thus `as` cast here is not lossy.
                    let Some(byte_offset) = count.checked_mul(size as isize) else {
                        return false;
                    };
                    let (_, overflow) = this.addr().overflowing_add_signed(byte_offset);
                    !overflow
                }
            )
        }

        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "ptr::offset requires the address calculation to not overflow",
            (
                this: *const () = self as *const (),
                count: isize = count,
                size: usize = size_of::<T>(),
            ) => runtime_offset_nowrap(this, count, size)
        );

        // SAFETY: the caller must uphold the safety contract for `offset`.
        // The obtained pointer is valid for writes since the caller must
        // guarantee that it points to the same allocation as `self`.
        unsafe { intrinsics::offset(self, count) }
    }

    /// 给指针增加一个以字节计的有符号偏移量。
    ///
    /// `count` 以**字节**为单位。
    ///
    /// 这只是为了方便：先把指针转换成 `u8` 指针，再
    /// 对它调用 [offset][pointer::offset]。
    ///
    /// 对于指向非 `Sized` 类型（大小不固定）的指针，此操作只会改变数据指针，
    /// 不会改变元数据。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 文档和安全要求请看 [offset][pointer::offset]。
    #[must_use]
    #[inline(always)]
    #[stable(feature = "pointer_byte_offsets", since = "1.75.0")]
    #[rustc_const_stable(feature = "const_pointer_byte_offsets", since = "1.75.0")]
    #[track_caller]
    pub const unsafe fn byte_offset(self, count: isize) -> Self {
        // SAFETY: the caller must uphold the safety contract for `offset`.
        unsafe { self.cast::<u8>().offset(count).with_metadata_of(self) }
    }

    /// 使用回绕运算（超出数值范围后从另一端继续）给指针增加一个有符号偏移量。
    ///
    /// `count` 以 T 为单位；例如，`count` 为 3 表示指针的偏移量为
    /// `3 * size_of::<T>()` 个字节。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 此操作本身总是安全的，但使用得到的指针并不安全。
    ///
    /// 得到的指针会“记住”`self` 所指向的[内存分配区][allocation]
    /// （这叫作“[来源信息（Provenance）](ptr/index.html#provenance)”）。
    /// 不能用这个指针读写其他内存分配区。
    ///
    /// 换句话说，`let z = x.wrapping_offset((y as isize) - (x as isize))` *不会*让 `z`
    /// 等同于 `y`，即使我们假设 `T` 的大小为 `1` 且没有溢出：`z` 仍然
    /// 属于 `x` 所属的对象；对它解引用是未定义行为，除非
    /// `x` 和 `y` 指向同一内存分配区。
    ///
    /// 与 [`offset`] 相比，此方法主要是推迟了必须始终留在同一内存分配区内的要求：
    /// 越过对象边界时，[`offset`] 会立即造成未定义行为；
    /// `wrapping_offset` 会生成一个指针，但如果解引用的指针超出了它所属对象的范围，
    /// 仍会造成未定义行为。而 [`offset`]
    /// 可以进行更好的优化，所以在重视性能的代码中更适合使用它。
    ///
    /// 延后进行的检查只看最终被解引用的指针值，不看
    /// 计算最终结果时用到的中间值。例如，
    /// `x.wrapping_offset(o).wrapping_offset(o.wrapping_neg())` 总是等于 `x`。换句
    /// 话说，离开内存分配区后再进入其中，也是允许的。
    ///
    /// [`offset`]: #method.offset
    /// [allocation]: crate::ptr#allocation
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // Iterate using a raw pointer in increments of two elements
    /// let mut data = [1u8, 2, 3, 4, 5];
    /// let mut ptr: *mut u8 = data.as_mut_ptr();
    /// let step = 2;
    /// let end_rounded_up = ptr.wrapping_offset(6);
    ///
    /// while ptr != end_rounded_up {
    ///     unsafe {
    ///         *ptr = 0;
    ///     }
    ///     ptr = ptr.wrapping_offset(step);
    /// }
    /// assert_eq!(&data, &[0, 2, 0, 4, 0]);
    /// ```
    #[stable(feature = "ptr_wrapping_offset", since = "1.16.0")]
    #[must_use = "returns a new pointer rather than modifying its argument"]
    #[rustc_const_stable(feature = "const_ptr_offset", since = "1.61.0")]
    #[inline(always)]
    pub const fn wrapping_offset(self, count: isize) -> *mut T
    where
        T: Sized,
    {
        // SAFETY: the `arith_offset` intrinsic has no prerequisites to be called.
        unsafe { intrinsics::arith_offset(self, count) as *mut T }
    }

    /// 使用回绕运算（超出数值范围后从另一端继续）给指针增加一个以字节计的有符号偏移量。
    ///
    /// `count` 以**字节**为单位。
    ///
    /// 这只是为了方便：先把指针转换成 `u8` 指针，再
    /// 对它调用 [wrapping_offset][pointer::wrapping_offset]。文档请看那个
    /// 方法。
    ///
    /// 对于指向非 `Sized` 类型（大小不固定）的指针，此操作只会改变数据指针，
    /// 不会改变元数据。
    #[must_use]
    #[inline(always)]
    #[stable(feature = "pointer_byte_offsets", since = "1.75.0")]
    #[rustc_const_stable(feature = "const_pointer_byte_offsets", since = "1.75.0")]
    pub const fn wrapping_byte_offset(self, count: isize) -> Self {
        self.cast::<u8>().wrapping_offset(count).with_metadata_of(self)
    }

    /// 按照一个掩码（mask）把指针里的一些比特位清零。
    ///
    /// 这是 `ptr.map_addr(|a| a & mask)` 的简便写法。
    ///
    /// 对于指向非 `Sized` 类型（大小不固定）的指针，此操作只会改变数据指针，
    /// 不会改变元数据。
    ///
    /// ## <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(ptr_mask)]
    /// let mut v = 17_u32;
    /// let ptr: *mut u32 = &mut v;
    ///
    /// // `u32` is 4 bytes aligned,
    /// // which means that lower 2 bits are always 0.
    /// let tag_mask = 0b11;
    /// let ptr_mask = !tag_mask;
    ///
    /// // We can store something in these lower bits
    /// let tagged_ptr = ptr.map_addr(|a| a | 0b10);
    ///
    /// // Get the "tag" back
    /// let tag = tagged_ptr.addr() & tag_mask;
    /// assert_eq!(tag, 0b10);
    ///
    /// // Note that `tagged_ptr` is unaligned, it's UB to read from/write to it.
    /// // To get original pointer `mask` can be used:
    /// let masked_ptr = tagged_ptr.mask(ptr_mask);
    /// assert_eq!(unsafe { *masked_ptr }, 17);
    ///
    /// unsafe { *masked_ptr = 0 };
    /// assert_eq!(v, 0);
    /// ```
    #[unstable(feature = "ptr_mask", issue = "98290")]
    #[must_use = "returns a new pointer rather than modifying its argument"]
    #[inline(always)]
    pub fn mask(self, mask: usize) -> *mut T {
        intrinsics::ptr_mask(self.cast::<()>(), mask).cast_mut().with_metadata_of(self)
    }

    /// 如果这个指针是空的，就返回 `None`，否则返回一个唯一引用，
    /// 它指向这个值，并包在 `Some` 里。如果这个值可能是未初始化的，[`as_uninit_mut`]
    /// 必须被改用。如果已知这个值非空，[`as_mut_unchecked`]
    /// 可以被改用。
    ///
    /// 共享版本请参阅 [`as_ref`]。
    ///
    /// [`as_uninit_mut`]: #method.as_uninit_mut
    /// [`as_mut_unchecked`]: #method.as_mut_unchecked
    /// [`as_ref`]: pointer#method.as_ref-1
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用这个方法时，你必须确保：*要么*
    /// 这个指针是空的，*或者*
    /// 这个指针[可以转换为引用](crate::ptr#pointer-to-reference-conversion)。
    ///
    /// # <a id="panics-during-const-evaluation"></a>在 const 求值期间 panic
    ///
    /// 如果在 const 求值期间无法确定这个指针是否为空，
    /// 此方法就会 panic。更多信息请看 [`is_null`]。
    ///
    /// [`is_null`]: #method.is_null-1
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = [1, 2, 3];
    /// let ptr: *mut u32 = s.as_mut_ptr();
    /// let first_value = unsafe { ptr.as_mut().unwrap() };
    /// *first_value = 4;
    /// # assert_eq!(s, [4, 2, 3]);
    /// println!("{s:?}"); // It'll print: "[4, 2, 3]".
    /// ```
    ///
    /// # <a id="null-unchecked-version"></a>不检查空指针的版本
    ///
    /// 如果你确定这个指针永远不可能是空的，可以用 `as_mut_unchecked`，它返回
    /// `&mut T` 而不是 `Option<&mut T>`。
    ///
    /// ```
    /// let mut s = [1, 2, 3];
    /// let ptr: *mut u32 = s.as_mut_ptr();
    /// let first_value = unsafe { ptr.as_mut_unchecked() };
    /// *first_value = 4;
    /// # assert_eq!(s, [4, 2, 3]);
    /// println!("{s:?}"); // It'll print: "[4, 2, 3]".
    /// ```
    #[stable(feature = "ptr_as_ref", since = "1.9.0")]
    #[rustc_const_stable(feature = "const_ptr_is_null", since = "1.84.0")]
    #[inline]
    pub const unsafe fn as_mut<'a>(self) -> Option<&'a mut T> {
        // SAFETY: the caller must guarantee that `self` is valid for
        // a mutable reference if it isn't null.
        if self.is_null() { None } else { unsafe { Some(&mut *self) } }
    }

    /// 返回一个指向这个指针后面的值的唯一引用。
    /// 如果这个指针可能是空的，或者这个值可能是未初始化的，就必须改用 [`as_uninit_mut`]。
    /// 如果这个指针可能是空的，但已知这个值已经初始化了，就必须改用 [`as_mut`]。
    ///
    /// 共享版本请参阅 [`as_ref_unchecked`]。
    ///
    /// [`as_mut`]: #method.as_mut
    /// [`as_uninit_mut`]: #method.as_uninit_mut
    /// [`as_ref_unchecked`]: #method.as_ref_unchecked
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用这个方法时，你必须确保
    /// 这个指针[可以转换为引用](crate::ptr#pointer-to-reference-conversion)。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = [1, 2, 3];
    /// let ptr: *mut u32 = s.as_mut_ptr();
    /// let first_value = unsafe { ptr.as_mut_unchecked() };
    /// *first_value = 4;
    /// # assert_eq!(s, [4, 2, 3]);
    /// println!("{s:?}"); // It'll print: "[4, 2, 3]".
    /// ```
    #[stable(feature = "ptr_as_ref_unchecked", since = "1.95.0")]
    #[rustc_const_stable(feature = "ptr_as_ref_unchecked", since = "1.95.0")]
    #[inline]
    #[must_use]
    pub const unsafe fn as_mut_unchecked<'a>(self) -> &'a mut T {
        // SAFETY: the caller must guarantee that `self` is valid for a reference
        unsafe { &mut *self }
    }

    /// 如果这个指针是空的，就返回 `None`，否则返回一个唯一引用，
    /// 它指向这个值，并包在 `Some` 里。和 [`as_mut`] 不同，它不要求
    /// 这个值必须是已初始化的。
    ///
    /// 共享版本请参阅 [`as_uninit_ref`]。
    ///
    /// [`as_mut`]: #method.as_mut
    /// [`as_uninit_ref`]: pointer#method.as_uninit_ref-1
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用这个方法时，你必须确保：*要么*这个指针是空的，*要么*
    /// 这个指针[可以转换为引用](crate::ptr#pointer-to-reference-conversion)。
    /// 注意，因为创建的引用指向的是 `MaybeUninit<T>`，所以
    /// 源指针可以指向未初始化的内存。
    ///
    /// # <a id="panics-during-const-evaluation"></a>在 const 求值期间 panic
    ///
    /// 如果在 const 求值期间无法确定这个指针是否为空，
    /// 此方法就会 panic。更多信息请看 [`is_null`]。
    ///
    /// [`is_null`]: #method.is_null-1
    #[inline]
    #[unstable(feature = "ptr_as_uninit", issue = "75402")]
    pub const unsafe fn as_uninit_mut<'a>(self) -> Option<&'a mut MaybeUninit<T>>
    where
        T: Sized,
    {
        // SAFETY: the caller must guarantee that `self` meets all the
        // requirements for a reference.
        if self.is_null() { None } else { Some(unsafe { &mut *(self as *mut MaybeUninit<T>) }) }
    }

    /// 返回是否可以保证两个指针相等。
    ///
    /// 在运行时，这个函数的行为就像 `Some(self == other)`。
    /// 不过，在某些上下文中（例如编译期求值），
    /// 并不总能确定两个指针是否相等，所以这个函数可能
    /// 对一些指针错误地返回 `None`，而这些指针的相等性后来其实是可以确定的。
    /// 但当它返回 `Some` 时，这两个指针的相等性就保证是已知的。
    ///
    /// 返回值可能随编译器版本而从 `Some` 变成 `None`（或者反过来），
    /// 所以不安全代码绝不能
    /// 靠这个函数的结果来保证健全性。建议只在这样的性能优化中使用这个函数：
    /// 这个函数偶尔错误地返回 `None` 并不影响结果，
    /// 只影响性能。
    /// 用这个方法让运行时（程序运行时）和编译时（编译程序时）的代码表现
    /// 不同会带来什么后果，目前还没有研究清楚。不要用这个方法引入这种
    /// 差异，在我们对这个问题有更好的理解之前，
    /// 也不应该把它稳定下来。
    #[unstable(feature = "const_raw_ptr_comparison", issue = "53020")]
    #[rustc_const_unstable(feature = "const_raw_ptr_comparison", issue = "53020")]
    #[inline]
    pub const fn guaranteed_eq(self, other: *mut T) -> Option<bool>
    where
        T: Sized,
    {
        (self as *const T).guaranteed_eq(other as _)
    }

    /// 返回是否可以保证两个指针不相等。
    ///
    /// 在运行时，这个函数的行为就像 `Some(self != other)`。
    /// 不过，在某些上下文中（例如编译期求值），
    /// 并不总能确定两个指针是否不相等，所以这个函数可能
    /// 对一些指针错误地返回 `None`，而这些指针的不相等性后来其实是可以确定的。
    /// 但当它返回 `Some` 时，这两个指针的不相等性就保证是已知的。
    ///
    /// 返回值可能随编译器版本而从 `Some` 变成 `None`（或者反过来），
    /// 所以不安全代码绝不能
    /// 靠这个函数的结果来保证健全性。建议只在这样的性能优化中使用这个函数：
    /// 这个函数偶尔错误地返回 `None` 并不影响结果，
    /// 只影响性能。
    /// 用这个方法让运行时（程序运行时）和编译时（编译程序时）的代码表现
    /// 不同会带来什么后果，目前还没有研究清楚。不要用这个方法引入这种
    /// 差异，在我们对这个问题有更好的理解之前，
    /// 也不应该把它稳定下来。
    #[unstable(feature = "const_raw_ptr_comparison", issue = "53020")]
    #[rustc_const_unstable(feature = "const_raw_ptr_comparison", issue = "53020")]
    #[inline]
    pub const fn guaranteed_ne(self, other: *mut T) -> Option<bool>
    where
        T: Sized,
    {
        (self as *const T).guaranteed_ne(other as _)
    }

    /// 计算同一次分配内两个指针之间的距离。返回的值以
    /// T 为单位：字节距离除以了 `size_of::<T>()`。
    ///
    /// 这等价于 `(self as isize - origin as isize) / (size_of::<T>() as isize)`，
    /// 不同，只是它有很多更多的机会导致未定义行为（UB），换来的是编译器
    /// 能更好地理解你在做什么。
    ///
    /// 此方法的主要动机是计算一个数组/切片的 `len`，这个数组/切片
    /// 是 `T` 的，目前用一个“start”指针和一个“end”指针
    /// 表示（“end”是数组的“末尾再往后一个位置”）。
    /// 在这种情况下，`end.offset_from(start)` 就能给你数组的长度。
    ///
    /// 对于这个用法，下面所有的安全要求都自然满足。
    ///
    /// [`offset`]: pointer#method.offset-1
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果违反了下面任何一个条件，结果就是未定义行为：
    ///
    /// * `self` 和 `origin` 必须满足以下之一：
    ///
    ///   * 指向同一个地址，或者
    ///   * 都[派生自][crate::ptr#provenance]指向同一个[分配][allocation]的指针，并且两个指针
    ///     之间的内存范围必须在那个对象的边界之内。（示例见下文。）
    ///
    /// * 两个指针之间的距离（以字节计）必须是
    ///   `T` 的大小的整数倍。
    ///
    /// 因此，两个指针之间的绝对距离（以字节计），用
    /// 数学整数（不“回绕”）计算时，不可能溢出 `isize`。这
    /// 是由边界内的要求以及任何分配都不能大于
    /// `isize::MAX` 字节这一事实推出的。
    ///
    /// 要求指针派生自同一次分配，主要是
    /// 为了 `const` 兼容性：指向*不同*已分配
    /// 对象的指针之间的距离在编译期是不知道的。不过，这个要求在
    /// 运行时也同样存在，并且可能被优化利用。如果你想计算两个
    /// 不保证来自同一次分配的指针之间的差，请使用
    /// `(self.addr() as isize - origin.addr() as isize) / size_of::<T>()`。
    ///
    /// [`add`]: #method.add
    /// [allocation]: crate::ptr#allocation
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `T` 是零大小类型（“ZST”），此函数会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let mut a = [0; 5];
    /// let ptr1: *mut i32 = &mut a[1];
    /// let ptr2: *mut i32 = &mut a[3];
    /// unsafe {
    ///     assert_eq!(ptr2.offset_from(ptr1), 2);
    ///     assert_eq!(ptr1.offset_from(ptr2), -2);
    ///     assert_eq!(ptr1.offset(2), ptr2);
    ///     assert_eq!(ptr2.offset(-2), ptr1);
    /// }
    /// ```
    ///
    /// *不正确*的用法：
    ///
    /// ```rust,no_run
    /// let ptr1 = Box::into_raw(Box::new(0u8));
    /// let ptr2 = Box::into_raw(Box::new(1u8));
    /// let diff = (ptr2 as isize).wrapping_sub(ptr1 as isize);
    /// // Make ptr2_other an "alias" of ptr2.add(1), but derived from ptr1.
    /// let ptr2_other = (ptr1 as *mut u8).wrapping_offset(diff).wrapping_offset(1);
    /// assert_eq!(ptr2 as usize, ptr2_other as usize);
    /// // Since ptr2_other and ptr2 are derived from pointers to different objects,
    /// // computing their offset is undefined behavior, even though
    /// // they point to addresses that are in-bounds of the same object!
    /// unsafe {
    ///     let one = ptr2_other.offset_from(ptr2); // Undefined Behavior! ⚠️
    /// }
    /// ```
    #[stable(feature = "ptr_offset_from", since = "1.47.0")]
    #[rustc_const_stable(feature = "const_ptr_offset_from", since = "1.65.0")]
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    pub const unsafe fn offset_from(self, origin: *const T) -> isize
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `offset_from`.
        unsafe { (self as *const T).offset_from(origin) }
    }

    /// 计算同一次分配内两个指针之间的距离。返回的值以
    /// **字节**为单位。
    ///
    /// 这只是为了方便：先把指针转换成 `u8` 指针，再
    /// 对它调用 [`offset_from`][pointer::offset_from]。
    ///
    /// 对于指向非 `Sized` 类型（大小不固定）的指针，此操作只考虑数据指针，
    /// 忽略元数据。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 文档和安全要求请看 [`offset_from`][pointer::offset_from]。
    #[inline(always)]
    #[stable(feature = "pointer_byte_offsets", since = "1.75.0")]
    #[rustc_const_stable(feature = "const_pointer_byte_offsets", since = "1.75.0")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    pub const unsafe fn byte_offset_from<U: ?Sized>(self, origin: *const U) -> isize {
        // SAFETY: the caller must uphold the safety contract for `offset_from`.
        unsafe { self.cast::<u8>().offset_from(origin.cast::<u8>()) }
    }

    /// 计算同一次分配内两个指针之间的距离，*并且已知
    /// `self` 大于或等于 `origin`*。返回的值以
    /// T 为单位：字节距离除以了 `size_of::<T>()`。
    ///
    /// 这和 [`offset_from`](#method.offset_from)
    /// 计算的是同一个值，但多了一个前提条件：偏移量
    /// 保证是非负的。此方法等价于
    /// `usize::try_from(self.offset_from(origin)).unwrap_unchecked()`，
    /// 但它向优化器提供了稍多一点的信息，这
    /// 有时能让优化器在某些后端上优化得稍好一些。
    ///
    /// 可以把这个方法想成是找回传给某个方法的 `count`，这个方法就是
    /// [`add`](#method.add)（或者把参数顺序反过来，就是
    /// [`sub`](#method.sub)）。假设
    /// 它们的安全前提条件都满足，下面这些写法都是等价的：
    /// ```rust
    /// # unsafe fn blah(ptr: *mut i32, origin: *mut i32, count: usize) -> bool { unsafe {
    /// ptr.offset_from_unsigned(origin) == count
    /// # &&
    /// origin.add(count) == ptr
    /// # &&
    /// ptr.sub(count) == origin
    /// # } }
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// - 两个指针之间的距离必须是非负的（`self >= origin`）
    ///
    /// - [`offset_from`](#method.offset_from) 的*所有*安全条件
    ///   也都适用于此方法；完整的细节请看它。
    ///
    /// 重要的是，尽管此方法的返回类型能表示
    /// 更大的偏移量，但仍然*不允许*传入相差超过
    /// `isize::MAX` *字节*的指针。因此，此方法的结果将
    /// 总是小于或等于 `isize::MAX as usize`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `T` 是零大小类型（“ZST”），此函数会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut a = [0; 5];
    /// let p: *mut i32 = a.as_mut_ptr();
    /// unsafe {
    ///     let ptr1: *mut i32 = p.add(1);
    ///     let ptr2: *mut i32 = p.add(3);
    ///
    ///     assert_eq!(ptr2.offset_from_unsigned(ptr1), 2);
    ///     assert_eq!(ptr1.add(2), ptr2);
    ///     assert_eq!(ptr2.sub(2), ptr1);
    ///     assert_eq!(ptr2.offset_from_unsigned(ptr2), 0);
    /// }
    ///
    /// // This would be incorrect, as the pointers are not correctly ordered:
    /// // ptr1.offset_from(ptr2)
    /// ```
    #[stable(feature = "ptr_sub_ptr", since = "1.87.0")]
    #[rustc_const_stable(feature = "const_ptr_sub_ptr", since = "1.87.0")]
    #[inline]
    #[track_caller]
    pub const unsafe fn offset_from_unsigned(self, origin: *const T) -> usize
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `offset_from_unsigned`.
        unsafe { (self as *const T).offset_from_unsigned(origin) }
    }

    /// 计算同一次分配内两个指针之间的距离，*并且已知
    /// `self` 大于或等于 `origin`*。返回的值以
    /// **字节**为单位。
    ///
    /// 这只是为了方便：先把指针转换成 `u8` 指针，再
    /// 对它调用 [`offset_from_unsigned`][pointer::offset_from_unsigned]。
    ///
    /// 对于指向非 `Sized` 类型（大小不固定）的指针，此操作只考虑数据指针，
    /// 忽略元数据。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 文档和安全要求请看 [`offset_from_unsigned`][pointer::offset_from_unsigned]。
    #[stable(feature = "ptr_sub_ptr", since = "1.87.0")]
    #[rustc_const_stable(feature = "const_ptr_sub_ptr", since = "1.87.0")]
    #[inline]
    #[track_caller]
    pub const unsafe fn byte_offset_from_unsigned<U: ?Sized>(self, origin: *mut U) -> usize {
        // SAFETY: the caller must uphold the safety contract for `byte_offset_from_unsigned`.
        unsafe { (self as *const T).byte_offset_from_unsigned(origin) }
    }

    #[doc = include_str!("./docs/add.md")]
    ///
    /// 如果这些限制很难满足，可以考虑改用 [`wrapping_add`](#method.wrapping_add)。
    /// 此方法唯一的好处是，它
    /// 能让编译器进行更积极的优化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s: String = "123".to_string();
    /// let ptr: *mut u8 = s.as_mut_ptr();
    ///
    /// unsafe {
    ///     assert_eq!('2', *ptr.add(1) as char);
    ///     assert_eq!('3', *ptr.add(2) as char);
    /// }
    /// ```
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[must_use = "returns a new pointer rather than modifying its argument"]
    #[rustc_const_stable(feature = "const_ptr_offset", since = "1.61.0")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn add(self, count: usize) -> Self
    where
        T: Sized,
    {
        #[cfg(debug_assertions)]
        #[inline]
        #[rustc_allow_const_fn_unstable(const_eval_select)]
        const fn runtime_add_nowrap(this: *mut (), count: usize, size: usize) -> bool {
            const_eval_select!(
                @capture { this: *mut (), count: usize, size: usize } -> bool:
                if const {
                    true
                } else {
                    let Some(byte_offset) = count.checked_mul(size) else {
                        return false;
                    };
                    let (_, overflow) = this.addr().overflowing_add(byte_offset);
                    byte_offset <= (isize::MAX as usize) && !overflow
                }
            )
        }

        #[cfg(debug_assertions)] // Expensive, and doesn't catch much in the wild.
        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "ptr::add requires that the address calculation does not overflow",
            (
                this: *mut () = self as *mut (),
                count: usize = count,
                size: usize = size_of::<T>(),
            ) => runtime_add_nowrap(this, count, size)
        );

        // SAFETY: the caller must uphold the safety contract for `offset`.
        unsafe { intrinsics::offset(self, count) }
    }

    /// 给指针增加一个以字节计的无符号偏移量。
    ///
    /// `count` 以字节为单位。
    ///
    /// 这只是为了方便：先把指针转换成 `u8` 指针，再
    /// 对它调用 [add][pointer::add]。
    ///
    /// 对于指向非 `Sized` 类型（大小不固定）的指针，此操作只会改变数据指针，
    /// 不会改变元数据。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 文档和安全要求请看 [`add`][pointer::add]。
    #[must_use]
    #[inline(always)]
    #[stable(feature = "pointer_byte_offsets", since = "1.75.0")]
    #[rustc_const_stable(feature = "const_pointer_byte_offsets", since = "1.75.0")]
    #[track_caller]
    pub const unsafe fn byte_add(self, count: usize) -> Self {
        // SAFETY: the caller must uphold the safety contract for `add`.
        unsafe { self.cast::<u8>().add(count).with_metadata_of(self) }
    }

    #[doc = include_str!("./docs/sub.md")]
    ///
    /// 如果这些限制很难满足，可以考虑改用 [`wrapping_sub`](#method.wrapping_sub)。
    /// 此方法唯一的好处是，它
    /// 能让编译器进行更积极的优化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s: &str = "123";
    ///
    /// unsafe {
    ///     let end: *const u8 = s.as_ptr().add(3);
    ///     assert_eq!('3', *end.sub(1) as char);
    ///     assert_eq!('2', *end.sub(2) as char);
    /// }
    /// ```
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[must_use = "returns a new pointer rather than modifying its argument"]
    #[rustc_const_stable(feature = "const_ptr_offset", since = "1.61.0")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn sub(self, count: usize) -> Self
    where
        T: Sized,
    {
        #[cfg(debug_assertions)]
        #[inline]
        #[rustc_allow_const_fn_unstable(const_eval_select)]
        const fn runtime_sub_nowrap(this: *mut (), count: usize, size: usize) -> bool {
            const_eval_select!(
                @capture { this: *mut (), count: usize, size: usize } -> bool:
                if const {
                    true
                } else {
                    let Some(byte_offset) = count.checked_mul(size) else {
                        return false;
                    };
                    byte_offset <= (isize::MAX as usize) && this.addr() >= byte_offset
                }
            )
        }

        #[cfg(debug_assertions)] // Expensive, and doesn't catch much in the wild.
        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "ptr::sub requires that the address calculation does not overflow",
            (
                this: *mut () = self as *mut (),
                count: usize = count,
                size: usize = size_of::<T>(),
            ) => runtime_sub_nowrap(this, count, size)
        );

        if T::IS_ZST {
            // Pointer arithmetic does nothing when the pointee is a ZST.
            self
        } else {
            // SAFETY: Because the pointee is *not* a ZST, that means that `count` is at most
            // `isize::MAX`, and thus the cast cannot overflow.
            // FIXME(const-hack): use `isize::try_from(count).unwrap_unchecked()`.
            unsafe { hint::assert_unchecked(count <= isize::MAX as usize) };
            let count = count as isize;
            // SAFETY: Similar to above, the negation cannot overflow.
            // The caller must uphold the safety contract for `offset`.
            unsafe { intrinsics::offset(self, intrinsics::unchecked_sub(0, count)) }
        }
    }

    /// 给指针减去一个以字节计的无符号偏移量。
    ///
    /// `count` 以字节为单位。
    ///
    /// 这只是为了方便：先把指针转换成 `u8` 指针，再
    /// 对它调用 [sub][pointer::sub]。
    ///
    /// 对于指向非 `Sized` 类型（大小不固定）的指针，此操作只会改变数据指针，
    /// 不会改变元数据。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 文档和安全要求请看 [`sub`][pointer::sub]。
    #[must_use]
    #[inline(always)]
    #[stable(feature = "pointer_byte_offsets", since = "1.75.0")]
    #[rustc_const_stable(feature = "const_pointer_byte_offsets", since = "1.75.0")]
    #[track_caller]
    pub const unsafe fn byte_sub(self, count: usize) -> Self {
        // SAFETY: the caller must uphold the safety contract for `sub`.
        unsafe { self.cast::<u8>().sub(count).with_metadata_of(self) }
    }

    /// 使用回绕运算（超出数值范围后从另一端继续）给指针增加一个无符号偏移量。
    ///
    /// `count` 以 T 为单位；例如，`count` 为 3 表示指针的偏移量为
    /// `3 * size_of::<T>()` 个字节。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 此操作本身总是安全的，但使用得到的指针并不安全。
    ///
    /// 得到的指针会“记住”`self` 所指向的[内存分配区][allocation]；不能
    /// 用它读写其他内存分配区。
    ///
    /// 换句话说，`let z = x.wrapping_add((y as usize) - (x as usize))` *不会*让 `z`
    /// 等同于 `y`，即使我们假设 `T` 的大小为 `1` 且没有溢出：`z` 仍然
    /// 属于 `x` 所属的对象；对它解引用是未定义行为，除非
    /// `x` 和 `y` 指向同一内存分配区。
    ///
    /// 与 [`add`] 相比，此方法主要是推迟了必须始终留在同一内存分配区内的要求：
    /// 越过对象边界时，[`add`] 会立即造成未定义行为；
    /// `wrapping_add` 会生成一个指针，但如果解引用的指针超出了它所属对象的范围，
    /// 仍会造成未定义行为。而 [`add`]
    /// 可以进行更好的优化，所以在重视性能的代码中更适合使用它。
    ///
    /// 延后进行的检查只看最终被解引用的指针值，不看
    /// 计算最终结果时用到的中间值。例如，
    /// `x.wrapping_add(o).wrapping_sub(o)` 总是等于 `x`。换句话说，离开
    /// 内存分配区后再进入其中，也是允许的。
    ///
    /// [`add`]: #method.add
    /// [allocation]: crate::ptr#allocation
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // Iterate using a raw pointer in increments of two elements
    /// let data = [1u8, 2, 3, 4, 5];
    /// let mut ptr: *const u8 = data.as_ptr();
    /// let step = 2;
    /// let end_rounded_up = ptr.wrapping_add(6);
    ///
    /// // This loop prints "1, 3, 5, "
    /// while ptr != end_rounded_up {
    ///     unsafe {
    ///         print!("{}, ", *ptr);
    ///     }
    ///     ptr = ptr.wrapping_add(step);
    /// }
    /// ```
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[must_use = "returns a new pointer rather than modifying its argument"]
    #[rustc_const_stable(feature = "const_ptr_offset", since = "1.61.0")]
    #[allow(clippy::ptr_offset_with_cast)]
    #[inline(always)]
    pub const fn wrapping_add(self, count: usize) -> Self
    where
        T: Sized,
    {
        self.wrapping_offset(count as isize)
    }

    /// 使用回绕运算（超出数值范围后从另一端继续）给指针增加一个以字节计的无符号偏移量。
    ///
    /// `count` 以字节为单位。
    ///
    /// 这只是为了方便：先把指针转换成 `u8` 指针，再
    /// 对它调用 [wrapping_add][pointer::wrapping_add]。文档请看那个方法。
    ///
    /// 对于指向非 `Sized` 类型（大小不固定）的指针，此操作只会改变数据指针，
    /// 不会改变元数据。
    #[must_use]
    #[inline(always)]
    #[stable(feature = "pointer_byte_offsets", since = "1.75.0")]
    #[rustc_const_stable(feature = "const_pointer_byte_offsets", since = "1.75.0")]
    pub const fn wrapping_byte_add(self, count: usize) -> Self {
        self.cast::<u8>().wrapping_add(count).with_metadata_of(self)
    }

    /// 使用回绕运算（超出数值范围后从另一端继续）给指针减去一个无符号偏移量。
    ///
    /// `count` 以 T 为单位；例如，`count` 为 3 表示指针的偏移量为
    /// `3 * size_of::<T>()` 个字节。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 此操作本身总是安全的，但使用得到的指针并不安全。
    ///
    /// 得到的指针会“记住”`self` 所指向的[内存分配区][allocation]；不能
    /// 用它读写其他内存分配区。
    ///
    /// 换句话说，`let z = x.wrapping_sub((x as usize) - (y as usize))` *不会*让 `z`
    /// 等同于 `y`，即使我们假设 `T` 的大小为 `1` 且没有溢出：`z` 仍然
    /// 属于 `x` 所属的对象；对它解引用是未定义行为，除非
    /// `x` 和 `y` 指向同一内存分配区。
    ///
    /// 与 [`sub`] 相比，此方法主要是推迟了必须始终留在同一内存分配区内的要求：
    /// 越过对象边界时，[`sub`] 会立即造成未定义行为；
    /// `wrapping_sub` 会生成一个指针，但如果解引用的指针超出了它所属对象的范围，
    /// 仍会造成未定义行为。而 [`sub`]
    /// 可以进行更好的优化，所以在重视性能的代码中更适合使用它。
    ///
    /// 延后进行的检查只看最终被解引用的指针值，不看
    /// 计算最终结果时用到的中间值。例如，
    /// `x.wrapping_add(o).wrapping_sub(o)` 总是等于 `x`。换句话说，离开
    /// 内存分配区后再进入其中，也是允许的。
    ///
    /// [`sub`]: #method.sub
    /// [allocation]: crate::ptr#allocation
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // Iterate using a raw pointer in increments of two elements (backwards)
    /// let data = [1u8, 2, 3, 4, 5];
    /// let mut ptr: *const u8 = data.as_ptr();
    /// let start_rounded_down = ptr.wrapping_sub(2);
    /// ptr = ptr.wrapping_add(4);
    /// let step = 2;
    /// // This loop prints "5, 3, 1, "
    /// while ptr != start_rounded_down {
    ///     unsafe {
    ///         print!("{}, ", *ptr);
    ///     }
    ///     ptr = ptr.wrapping_sub(step);
    /// }
    /// ```
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[must_use = "returns a new pointer rather than modifying its argument"]
    #[rustc_const_stable(feature = "const_ptr_offset", since = "1.61.0")]
    #[inline(always)]
    pub const fn wrapping_sub(self, count: usize) -> Self
    where
        T: Sized,
    {
        self.wrapping_offset((count as isize).wrapping_neg())
    }

    /// 使用回绕运算（超出数值范围后从另一端继续）给指针减去一个以字节计的无符号偏移量。
    ///
    /// `count` 以字节为单位。
    ///
    /// 这只是为了方便：先把指针转换成 `u8` 指针，再
    /// 对它调用 [wrapping_sub][pointer::wrapping_sub]。文档请看那个方法。
    ///
    /// 对于指向非 `Sized` 类型（大小不固定）的指针，此操作只会改变数据指针，
    /// 不会改变元数据。
    #[must_use]
    #[inline(always)]
    #[stable(feature = "pointer_byte_offsets", since = "1.75.0")]
    #[rustc_const_stable(feature = "const_pointer_byte_offsets", since = "1.75.0")]
    pub const fn wrapping_byte_sub(self, count: usize) -> Self {
        self.cast::<u8>().wrapping_sub(count).with_metadata_of(self)
    }

    /// 读取 `self` 中的值，但不移动它。这样
    /// `self` 中的内存保持不变。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::read`]。
    ///
    /// [`ptr::read`]: crate::ptr::read()
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[rustc_const_stable(feature = "const_ptr_read", since = "1.71.0")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn read(self) -> T
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for ``.
        unsafe { read(self) }
    }

    /// 对 `self` 中的值执行易变读取（volatile 读取），但不移动它。这样
    /// `self` 中的内存保持不变。
    ///
    /// 易变操作（volatile 操作）用于访问 I/O（输入/输出）设备内存，并保证
    /// 不会被编译器省略，也不会被编译器调换到其他易变操作
    /// 之外。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::read_volatile`]。
    ///
    /// [`ptr::read_volatile`]: crate::ptr::read_volatile()
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[rustc_const_unstable(feature = "const_volatile", issue = "159094")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn read_volatile(self) -> T
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `read_volatile`.
        unsafe { read_volatile(self) }
    }

    /// 读取 `self` 中的值，但不移动它。这样
    /// `self` 中的内存保持不变。
    ///
    /// 和 `read` 不同，这里指针可以是不对齐的。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::read_unaligned`]。
    ///
    /// [`ptr::read_unaligned`]: crate::ptr::read_unaligned()
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[rustc_const_stable(feature = "const_ptr_read", since = "1.71.0")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn read_unaligned(self) -> T
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `read_unaligned`.
        unsafe { read_unaligned(self) }
    }

    /// 从 `self` 向 `dest` 复制 `count * size_of::<T>()` 个字节。源位置
    /// 和目标位置可以重叠。
    ///
    /// 注意：此方法的参数顺序与 [`ptr::copy`] 相同。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::copy`]。
    ///
    /// [`ptr::copy`]: crate::ptr::copy()
    #[rustc_const_stable(feature = "const_intrinsic_copy", since = "1.83.0")]
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn copy_to(self, dest: *mut T, count: usize)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `copy`.
        unsafe { copy(self, dest, count) }
    }

    /// 从 `self` 向 `dest` 复制 `count * size_of::<T>()` 个字节。源位置
    /// 和目标位置*不*可以重叠。
    ///
    /// 注意：此方法的参数顺序与 [`ptr::copy_nonoverlapping`] 相同。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::copy_nonoverlapping`]。
    ///
    /// [`ptr::copy_nonoverlapping`]: crate::ptr::copy_nonoverlapping()
    #[rustc_const_stable(feature = "const_intrinsic_copy", since = "1.83.0")]
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn copy_to_nonoverlapping(self, dest: *mut T, count: usize)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `copy_nonoverlapping`.
        unsafe { copy_nonoverlapping(self, dest, count) }
    }

    /// 从 `src` 向 `self` 复制 `count * size_of::<T>()` 个字节。源位置
    /// 和目标位置可以重叠。
    ///
    /// 注意：此方法的参数顺序与 [`ptr::copy`] 相反。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::copy`]。
    ///
    /// [`ptr::copy`]: crate::ptr::copy()
    #[rustc_const_stable(feature = "const_intrinsic_copy", since = "1.83.0")]
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn copy_from(self, src: *const T, count: usize)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `copy`.
        unsafe { copy(src, self, count) }
    }

    /// 从 `src` 向 `self` 复制 `count * size_of::<T>()` 个字节。源位置
    /// 和目标位置*不*可以重叠。
    ///
    /// 注意：此方法的参数顺序与 [`ptr::copy_nonoverlapping`] 相反。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::copy_nonoverlapping`]。
    ///
    /// [`ptr::copy_nonoverlapping`]: crate::ptr::copy_nonoverlapping()
    #[rustc_const_stable(feature = "const_intrinsic_copy", since = "1.83.0")]
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn copy_from_nonoverlapping(self, src: *const T, count: usize)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `copy_nonoverlapping`.
        unsafe { copy_nonoverlapping(src, self, count) }
    }

    /// 运行被指向的值的析构函数（如果有的话）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::drop_in_place`]。
    ///
    /// [`ptr::drop_in_place`]: crate::ptr::drop_in_place()
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[rustc_const_unstable(feature = "const_drop_in_place", issue = "109342")]
    #[rustc_diagnostic_item = "ptr_drop_in_place_self"]
    #[inline(always)]
    pub const unsafe fn drop_in_place(self)
    where
        T: [const] Destruct,
    {
        // SAFETY: the caller must uphold the safety contract for `drop_in_place`.
        unsafe { drop_in_place(self) }
    }

    /// 用给定的值覆盖一个内存位置，不读取也不
    /// 丢弃旧的值。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::write`]。
    ///
    /// [`ptr::write`]: crate::ptr::write()
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[rustc_const_stable(feature = "const_ptr_write", since = "1.83.0")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn write(self, val: T)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `write`.
        unsafe { write(self, val) }
    }

    /// 对指定的指针调用 memset，把 `count * size_of::<T>()`
    /// 个字节的内存设置为 `val`，从 `self` 开始。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::write_bytes`]。
    ///
    /// [`ptr::write_bytes`]: crate::ptr::write_bytes()
    #[doc(alias = "memset")]
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[rustc_const_stable(feature = "const_ptr_write", since = "1.83.0")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn write_bytes(self, val: u8, count: usize)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `write_bytes`.
        unsafe { write_bytes(self, val, count) }
    }

    /// 用给定的值对一个内存位置执行易变写入（volatile 写入），不
    /// 读取也不丢弃旧的值。
    ///
    /// 易变操作（volatile 操作）用于访问 I/O（输入/输出）设备内存，并保证
    /// 不会被编译器省略，也不会被编译器调换到其他易变操作
    /// 之外。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::write_volatile`]。
    ///
    /// [`ptr::write_volatile`]: crate::ptr::write_volatile()
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[rustc_const_unstable(feature = "const_volatile", issue = "159094")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn write_volatile(self, val: T)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `write_volatile`.
        unsafe { write_volatile(self, val) }
    }

    /// 执行一系列易变写入，把 `count * size_of::<T>()` 个字节的内存
    /// （从 `self` 开始）设置为 `val`。
    ///
    /// 易变操作（volatile 操作）保证不会被编译器省略，也不会被编译器调换到
    /// 其他易变操作之外。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::write_bytes_volatile`]。
    ///
    /// [`ptr::write_bytes_volatile`]: crate::ptr::write_bytes_volatile()
    #[unstable(feature = "write_bytes_volatile", issue = "167610")]
    #[rustc_const_unstable(feature = "write_bytes_volatile", issue = "167610")]
    // #[rustc_const_unstable(feature = "const_volatile", issue = "159094")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn write_bytes_volatile(self, val: u8, count: usize)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `write_bytes_volatile`.
        unsafe { write_bytes_volatile(self, val, count) }
    }

    /// 用给定的值覆盖一个内存位置，不读取也不
    /// 丢弃旧的值。
    ///
    /// 和 `write` 不同，这里指针可以是不对齐的。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::write_unaligned`]。
    ///
    /// [`ptr::write_unaligned`]: crate::ptr::write_unaligned()
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[rustc_const_stable(feature = "const_ptr_write", since = "1.83.0")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn write_unaligned(self, val: T)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `write_unaligned`.
        unsafe { write_unaligned(self, val) }
    }

    /// 用 `src` 替换 `self` 处的值，返回旧的
    /// 值，两个值都不丢弃。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::replace`]。
    ///
    /// [`ptr::replace`]: crate::ptr::replace()
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[rustc_const_stable(feature = "const_inherent_ptr_replace", since = "1.88.0")]
    #[inline(always)]
    pub const unsafe fn replace(self, src: T) -> T
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `replace`.
        unsafe { replace(self, src) }
    }

    /// 交换两个相同类型的可变位置上的值，不
    /// 把任何一个置为未初始化。这两个位置可以重叠，这和 `mem::swap` 不同，
    /// 除此之外两者是等价的。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::swap`]。
    ///
    /// [`ptr::swap`]: crate::ptr::swap()
    #[stable(feature = "pointer_methods", since = "1.26.0")]
    #[rustc_const_stable(feature = "const_swap", since = "1.85.0")]
    #[inline(always)]
    pub const unsafe fn swap(self, with: *mut T)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `swap`.
        unsafe { swap(self, with) }
    }

    /// 计算指针需要移动多少，才能对齐到
    /// `align`。
    ///
    /// 如果无法让指针对齐，函数会返回
    /// `usize::MAX`。
    ///
    /// 偏移量以 `T` 元素的个数表示，而不是字节数。返回的值可以
    /// 和 `wrapping_add` 方法一起使用。
    ///
    /// 这里完全不保证移动指针时不会溢出，也不保证指针不会移到
    /// 它所指向的那次分配之外。调用者需要自己确保
    /// 返回的偏移量除了对齐之外在其他所有方面都是正确的。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `align` 不是 2 的幂，这个函数就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 把相邻的 `u8` 当作 `u16` 访问
    ///
    /// ```
    /// # unsafe {
    /// let mut x = [5_u8, 6, 7, 8, 9];
    /// let ptr = x.as_mut_ptr();
    /// let offset = ptr.align_offset(align_of::<u16>());
    ///
    /// if offset < x.len() - 1 {
    ///     let u16_ptr = ptr.add(offset).cast::<u16>();
    ///     *u16_ptr = 0;
    ///
    ///     assert!(x == [0, 0, 7, 8, 9] || x == [5, 0, 0, 8, 9]);
    /// } else {
    ///     // while the pointer can be aligned via `offset`, it would point
    ///     // outside the allocation
    /// }
    /// # }
    /// ```
    #[must_use]
    #[inline]
    #[stable(feature = "align_offset", since = "1.36.0")]
    pub fn align_offset(self, align: usize) -> usize
    where
        T: Sized,
    {
        if !align.is_power_of_two() {
            panic!("align_offset: align is not a power-of-two");
        }

        // SAFETY: `align` has been checked to be a power of 2 above
        let ret = unsafe { align_offset(self, align) };

        // Inform Miri that we want to consider the resulting pointer to be suitably aligned.
        #[cfg(miri)]
        if ret != usize::MAX {
            intrinsics::miri_promise_symbolic_alignment(
                self.wrapping_add(ret).cast_const().cast(),
                align,
            );
        }

        ret
    }

    /// 返回这个指针是否正确对齐到了 `T` 的对齐要求。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // On some platforms, the alignment of i32 is less than 4.
    /// #[repr(align(4))]
    /// struct AlignedI32(i32);
    ///
    /// let mut data = AlignedI32(42);
    /// let ptr = &mut data as *mut AlignedI32;
    ///
    /// assert!(ptr.is_aligned());
    /// assert!(!ptr.wrapping_byte_add(1).is_aligned());
    /// ```
    #[must_use]
    #[inline]
    #[stable(feature = "pointer_is_aligned", since = "1.79.0")]
    pub fn is_aligned(self) -> bool
    where
        T: Sized,
    {
        self.is_aligned_to(align_of::<T>())
    }

    /// 返回这个指针是否对齐到了 `align`。
    ///
    /// 对于非 `Sized` 的被指向类型，这个操作只考虑数据指针，
    /// 忽略元数据。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `align` 不是 2 的幂（包括 0），这个函数就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(pointer_is_aligned_to)]
    ///
    /// // On some platforms, the alignment of i32 is less than 4.
    /// #[repr(align(4))]
    /// struct AlignedI32(i32);
    ///
    /// let mut data = AlignedI32(42);
    /// let ptr = &mut data as *mut AlignedI32;
    ///
    /// assert!(ptr.is_aligned_to(1));
    /// assert!(ptr.is_aligned_to(2));
    /// assert!(ptr.is_aligned_to(4));
    ///
    /// assert!(ptr.wrapping_byte_add(2).is_aligned_to(2));
    /// assert!(!ptr.wrapping_byte_add(2).is_aligned_to(4));
    ///
    /// assert_ne!(ptr.is_aligned_to(8), ptr.wrapping_add(1).is_aligned_to(8));
    /// ```
    #[must_use]
    #[inline]
    #[unstable(feature = "pointer_is_aligned_to", issue = "96284")]
    pub fn is_aligned_to(self, align: usize) -> bool {
        if !align.is_power_of_two() {
            panic!("is_aligned_to: align is not a power-of-two");
        }

        self.addr() & (align - 1) == 0
    }
}

impl<T> *mut T {
    /// 从指向 `T` 的指针转换为指向 `[T; N]` 的指针。
    #[inline]
    #[unstable(feature = "ptr_cast_array", issue = "144514")]
    pub const fn cast_array<const N: usize>(self) -> *mut [T; N] {
        self.cast()
    }

    /// 从一个类型转换为它可能未初始化的版本。
    ///
    /// 这总是安全的，因为只有当指针在初始化之前
    /// 被读取时才可能发生未定义行为（UB）。
    #[must_use]
    #[inline(always)]
    #[unstable(feature = "cast_maybe_uninit", issue = "145036")]
    pub const fn cast_uninit(self) -> *mut MaybeUninit<T> {
        self as _
    }

    /// 用一个指针和一个长度构成一个裸可变切片。
    ///
    /// `len` 参数是**元素**的个数，而不是字节数。
    ///
    /// 和对 `*const T` 调用 [`cast_slice`] 的功能相同，只是
    /// 返回的是裸可变切片，而不是裸不可变切片。
    ///
    /// 更多信息请参阅 [`ptr::slice_from_raw_parts`]。
    ///
    /// [`ptr::slice_from_raw_parts`]: crate::ptr::slice_from_raw_parts
    /// [`cast_slice`]: pointer::cast_slice
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// let x = &mut [5, 6, 7];
    /// let raw_mut_slice = x.as_mut_ptr().cast_slice(3);
    ///
    /// unsafe {
    ///     (*raw_mut_slice)[2] = 99; // assign a value at an index in the slice
    /// };
    ///
    /// assert_eq!(unsafe { &*raw_mut_slice }[2], 99);
    /// ```
    ///
    /// 在解引用这个裸切片之前，你必须确保指针有效且不为空。
    /// 切片引用绝不能有空指针，即使它是空的。
    ///
    /// ```rust,should_panic
    /// use std::ptr;
    /// let danger: *mut [u8] = ptr::null_mut::<u8>().cast_slice(0);
    /// unsafe {
    ///     danger.as_mut().expect("references must not be null");
    /// }
    /// ```
    #[inline]
    #[stable(feature = "ptr_cast_slice", since = "1.101.0")]
    #[rustc_const_stable(feature = "ptr_cast_slice", since = "1.101.0")]
    pub const fn cast_slice(self, len: usize) -> *mut [T] {
        slice_from_raw_parts_mut(self, len)
    }
}

impl<T> *mut MaybeUninit<T> {
    /// 从一个可能未初始化的类型转换为它已初始化的版本。
    ///
    /// 这总是安全的，因为只有当指针在初始化之前
    /// 被读取时才可能发生未定义行为（UB）。
    #[must_use]
    #[inline(always)]
    #[unstable(feature = "cast_maybe_uninit", issue = "145036")]
    pub const fn cast_init(self) -> *mut T {
        self as _
    }
}

impl<T> *mut [T] {
    /// 返回一个裸切片的长度。
    ///
    /// 返回的值是**元素**的个数，而不是字节数。
    ///
    /// 这个函数是安全的，即使这个裸切片由于指针为空或者没有对齐
    /// 而不能被转换为切片引用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::ptr;
    ///
    /// let slice: *mut [i8] = ptr::slice_from_raw_parts_mut(ptr::null_mut(), 3);
    /// assert_eq!(slice.len(), 3);
    /// ```
    #[inline(always)]
    #[stable(feature = "slice_ptr_len", since = "1.79.0")]
    #[rustc_const_stable(feature = "const_slice_ptr_len", since = "1.79.0")]
    pub const fn len(self) -> usize {
        metadata(self)
    }

    /// 如果这个裸切片的长度为 0，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ptr;
    ///
    /// let slice: *mut [i8] = ptr::slice_from_raw_parts_mut(ptr::null_mut(), 3);
    /// assert!(!slice.is_empty());
    /// ```
    #[inline(always)]
    #[stable(feature = "slice_ptr_len", since = "1.79.0")]
    #[rustc_const_stable(feature = "const_slice_ptr_len", since = "1.79.0")]
    pub const fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// 得到一个指向底层数组的裸可变指针。
    ///
    /// 如果 `N` 不正好等于 `self` 的长度，这个方法就返回 `None`。
    #[stable(feature = "core_slice_as_array", since = "1.93.0")]
    #[rustc_const_stable(feature = "core_slice_as_array", since = "1.93.0")]
    #[inline]
    #[must_use]
    pub const fn as_mut_array<const N: usize>(self) -> Option<*mut [T; N]> {
        if self.len() == N {
            let me = self.as_mut_ptr() as *mut [T; N];
            Some(me)
        } else {
            None
        }
    }

    /// 在某个下标处把一个可变裸切片分成两个。
    ///
    /// 第一个会包含 `[0, mid)` 中的所有下标（不包括
    /// 下标 `mid` 本身），第二个会包含
    /// `[mid, len)` 中的所有下标（不包括下标 `len` 本身）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `mid > len`，就会 panic。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `mid` 必须在底层[分配][allocation]的[边界内][in-bounds]。
    /// 这意味着 `self` 必须可解引用，并且覆盖单次分配，
    /// 这段分配至少有 `mid * size_of::<T>()` 个字节长。不满足这些
    /// 要求是*[未定义行为][undefined behavior]*，即使得到的指针没有被使用。
    ///
    /// 由于 `len` 在边界内并不是 `*mut [T]` 的安全不变量，所以
    /// 此方法的安全要求和 [`split_at_mut_unchecked`] 的是一样的。
    /// 显式的边界检查只有在 `len` 正确时才有用。
    ///
    /// [`split_at_mut_unchecked`]: #method.split_at_mut_unchecked
    /// [in-bounds]: #method.add
    /// [allocation]: crate::ptr#allocation
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(raw_slice_split)]
    ///
    /// let mut v = [1, 0, 3, 0, 5, 6];
    /// let ptr = &mut v as *mut [_];
    /// unsafe {
    ///     let (left, right) = ptr.split_at_mut(2);
    ///     assert_eq!(&*left, [1, 0]);
    ///     assert_eq!(&*right, [3, 0, 5, 6]);
    /// }
    /// ```
    #[inline(always)]
    #[track_caller]
    #[unstable(feature = "raw_slice_split", issue = "95595")]
    pub unsafe fn split_at_mut(self, mid: usize) -> (*mut [T], *mut [T]) {
        assert!(mid <= self.len());
        // SAFETY: The assert above is only a safety-net as long as `self.len()` is correct
        // The actual safety requirements of this function are the same as for `split_at_mut_unchecked`
        unsafe { self.split_at_mut_unchecked(mid) }
    }

    /// 在某个下标处把一个可变裸切片分成两个，不做边界检查。
    ///
    /// 第一个会包含 `[0, mid)` 中的所有下标（不包括
    /// 下标 `mid` 本身），第二个会包含
    /// `[mid, len)` 中的所有下标（不包括下标 `len` 本身）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `mid` 必须在底层[分配][allocation]的[边界内][in-bounds]。
    /// 这意味着 `self` 必须可解引用，并且覆盖单次分配，
    /// 这段分配至少有 `mid * size_of::<T>()` 个字节长。不满足这些
    /// 要求是*[未定义行为][undefined behavior]*，即使得到的指针没有被使用。
    ///
    /// [in-bounds]: #method.add
    /// [out-of-bounds index]: #method.add
    /// [allocation]: crate::ptr#allocation
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(raw_slice_split)]
    ///
    /// let mut v = [1, 0, 3, 0, 5, 6];
    /// // scoped to restrict the lifetime of the borrows
    /// unsafe {
    ///     let ptr = &mut v as *mut [_];
    ///     let (left, right) = ptr.split_at_mut_unchecked(2);
    ///     assert_eq!(&*left, [1, 0]);
    ///     assert_eq!(&*right, [3, 0, 5, 6]);
    ///     (&mut *left)[1] = 2;
    ///     (&mut *right)[1] = 4;
    /// }
    /// assert_eq!(v, [1, 2, 3, 4, 5, 6]);
    /// ```
    #[inline(always)]
    #[unstable(feature = "raw_slice_split", issue = "95595")]
    pub unsafe fn split_at_mut_unchecked(self, mid: usize) -> (*mut [T], *mut [T]) {
        let len = self.len();
        let ptr = self.as_mut_ptr();

        // SAFETY: Caller must pass a valid pointer and an index that is in-bounds.
        let tail = unsafe { ptr.add(mid) };
        (
            crate::ptr::slice_from_raw_parts_mut(ptr, mid),
            crate::ptr::slice_from_raw_parts_mut(tail, len - mid),
        )
    }

    /// 返回一个指向切片缓冲区的裸指针。
    ///
    /// 这等价于把 `self` 转换为 `*mut T`，但更加类型安全。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// #![feature(slice_ptr_get)]
    /// use std::ptr;
    ///
    /// let slice: *mut [i8] = ptr::slice_from_raw_parts_mut(ptr::null_mut(), 3);
    /// assert_eq!(slice.as_mut_ptr(), ptr::null_mut());
    /// ```
    #[inline(always)]
    #[unstable(feature = "slice_ptr_get", issue = "74265")]
    pub const fn as_mut_ptr(self) -> *mut T {
        self as *mut T
    }

    /// 返回一个指向某个元素或子切片的裸指针，不做边界
    /// 检查。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 用[越界的下标][out-of-bounds index]调用这个方法，或者在 `self` 不可解引用的时候调用它，
    /// 是*[未定义行为][undefined behavior]*，即使得到的指针没有被使用。
    ///
    /// [out-of-bounds index]: #method.add
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(slice_ptr_get)]
    ///
    /// let x = &mut [1, 2, 4] as *mut [i32];
    ///
    /// unsafe {
    ///     assert_eq!(x.get_unchecked_mut(1), x.as_mut_ptr().add(1));
    /// }
    /// ```
    #[unstable(feature = "slice_ptr_get", issue = "74265")]
    #[rustc_const_unstable(feature = "const_index", issue = "143775")]
    #[inline(always)]
    pub const unsafe fn get_unchecked_mut<I>(self, index: I) -> *mut I::Output
    where
        I: [const] SliceIndex<[T]>,
    {
        // SAFETY: the caller ensures that `self` is dereferenceable and `index` in-bounds.
        unsafe { index.get_unchecked_mut(self) }
    }

    #[doc = include_str!("docs/as_uninit_slice.md")]
    ///
    /// # <a id="see-also"></a>另请参阅
    /// 可变版本请参阅 [`as_uninit_slice_mut`](pointer::as_uninit_slice_mut)。
    #[inline]
    #[unstable(feature = "ptr_as_uninit", issue = "75402")]
    pub const unsafe fn as_uninit_slice<'a>(self) -> Option<&'a [MaybeUninit<T>]> {
        if self.is_null() {
            None
        } else {
            // SAFETY: the caller must uphold the safety contract for `as_uninit_slice`.
            Some(unsafe { slice::from_raw_parts(self as *const MaybeUninit<T>, self.len()) })
        }
    }

    /// 如果指针是空的，就返回 `None`，否则返回一个唯一的切片，
    /// 它指向这个值，并包在 `Some` 里。和 [`as_mut`] 不同，它不要求
    /// 这个值必须是已初始化的。
    ///
    /// 共享版本请参阅 [`as_uninit_slice`]。
    ///
    /// [`as_mut`]: #method.as_mut
    /// [`as_uninit_slice`]: #method.as_uninit_slice-1
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用这个方法时，你必须确保：*要么*指针是空的，*要么*
    /// 下面所有条件都成立：
    ///
    /// * 这个指针必须对 `ptr.len() * size_of::<T>()` 个字节[有效][valid]（既可读也可写），
    ///   并且必须正确对齐。这特别意味着：
    ///
    ///     * 这个切片的整个内存范围必须包含在单次[分配][allocation]之内！
    ///       切片永远不能跨越多次分配。
    ///
    ///     * 即使是零长度的切片，这个指针也必须是对齐的。这样要求的
    ///       一个原因是，枚举布局优化可能依赖引用
    ///       （包括任意长度的切片）是对齐且非空的这一点来区分
    ///       它们和其他数据。你可以得到一个可用作 `data`
    ///       的指针（用于零长度的切片），方法是用 [`NonNull::dangling()`]。
    ///
    /// * 这个切片的总大小 `ptr.len() * size_of::<T>()` 不能大于 `isize::MAX`。
    ///   请看 [`pointer::offset`] 的安全说明。
    ///
    /// * 你必须遵守 Rust 的别名规则，因为返回的生命周期 `'a` 是
    ///   任意选定的，不一定反映数据的实际生命周期。
    ///   特别是，只要这个引用还存在，就不能通过任何其他指针
    ///   访问（读取或写入）这个指针所指向的内存。
    ///
    /// 即使这个方法的结果没有被使用，这一点也适用！
    ///
    /// 另请参阅 [`slice::from_raw_parts_mut`][]。
    ///
    /// [valid]: crate::ptr#safety
    /// [allocation]: crate::ptr#allocation
    ///
    /// # <a id="panics-during-const-evaluation"></a>在 const 求值期间 panic
    ///
    /// 如果在 const 求值期间无法确定这个指针是否为空，
    /// 此方法就会 panic。更多信息请看 [`is_null`]。
    ///
    /// [`is_null`]: #method.is_null-1
    #[inline]
    #[unstable(feature = "ptr_as_uninit", issue = "75402")]
    pub const unsafe fn as_uninit_slice_mut<'a>(self) -> Option<&'a mut [MaybeUninit<T>]> {
        if self.is_null() {
            None
        } else {
            // SAFETY: the caller must uphold the safety contract for `as_uninit_slice_mut`.
            Some(unsafe { slice::from_raw_parts_mut(self as *mut MaybeUninit<T>, self.len()) })
        }
    }
}

impl<T, const N: usize> *mut [T; N] {
    /// 返回一个指向数组缓冲区的裸指针。
    ///
    /// 这等价于把 `self` 转换为 `*mut T`，但更加类型安全。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// #![feature(array_ptr_get)]
    /// use std::ptr;
    ///
    /// let arr: *mut [i8; 3] = ptr::null_mut();
    /// assert_eq!(arr.as_mut_ptr(), ptr::null_mut());
    /// ```
    #[inline]
    #[unstable(feature = "array_ptr_get", issue = "119834")]
    pub const fn as_mut_ptr(self) -> *mut T {
        self as *mut T
    }

    /// 返回一个指向包含整个数组的可变切片的裸指针。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(array_ptr_get)]
    ///
    /// let mut arr = [1, 2, 5];
    /// let ptr: *mut [i32; 3] = &mut arr;
    /// unsafe {
    ///     (&mut *ptr.as_mut_slice())[..2].copy_from_slice(&[3, 4]);
    /// }
    /// assert_eq!(arr, [3, 4, 5]);
    /// ```
    #[inline]
    #[unstable(feature = "array_ptr_get", issue = "119834")]
    pub const fn as_mut_slice(self) -> *mut [T] {
        self
    }
}

/// 对于瘦指针，相等性是按地址比较的，地址由 [`<*mut T>::addr`](pointer::addr) 方法给出。
#[stable(feature = "rust1", since = "1.0.0")]
#[diagnostic::on_const(
    message = "pointers cannot be reliably compared during const eval",
    note = "see issue #53020 <https://github.com/rust-lang/rust/issues/53020> for more information"
)]
impl<T: PointeeSized> PartialEq for *mut T {
    #[inline(always)]
    #[allow(ambiguous_wide_pointer_comparisons)]
    fn eq(&self, other: &*mut T) -> bool {
        *self == *other
    }
}

/// 指针相等是一个等价关系。
#[stable(feature = "rust1", since = "1.0.0")]
#[diagnostic::on_const(
    message = "pointers cannot be reliably compared during const eval",
    note = "see issue #53020 <https://github.com/rust-lang/rust/issues/53020> for more information"
)]
impl<T: PointeeSized> Eq for *mut T {}

/// 对于瘦指针，比较是按地址进行的，地址由 [`<*mut T>::addr`](pointer::addr) 方法给出。
#[stable(feature = "rust1", since = "1.0.0")]
#[diagnostic::on_const(
    message = "pointers cannot be reliably compared during const eval",
    note = "see issue #53020 <https://github.com/rust-lang/rust/issues/53020> for more information"
)]
impl<T: PointeeSized> Ord for *mut T {
    #[inline]
    #[allow(ambiguous_wide_pointer_comparisons)]
    fn cmp(&self, other: &*mut T) -> Ordering {
        if self < other {
            Less
        } else if self == other {
            Equal
        } else {
            Greater
        }
    }
}

/// 对于瘦指针，比较是按地址进行的，地址由 [`<*mut T>::addr`](pointer::addr) 方法给出。
#[stable(feature = "rust1", since = "1.0.0")]
#[diagnostic::on_const(
    message = "pointers cannot be reliably compared during const eval",
    note = "see issue #53020 <https://github.com/rust-lang/rust/issues/53020> for more information"
)]
impl<T: PointeeSized> PartialOrd for *mut T {
    #[inline(always)]
    #[allow(ambiguous_wide_pointer_comparisons)]
    fn partial_cmp(&self, other: &*mut T) -> Option<Ordering> {
        Some(self.cmp(other))
    }

    #[inline(always)]
    #[allow(ambiguous_wide_pointer_comparisons)]
    fn lt(&self, other: &*mut T) -> bool {
        *self < *other
    }

    #[inline(always)]
    #[allow(ambiguous_wide_pointer_comparisons)]
    fn le(&self, other: &*mut T) -> bool {
        *self <= *other
    }

    #[inline(always)]
    #[allow(ambiguous_wide_pointer_comparisons)]
    fn gt(&self, other: &*mut T) -> bool {
        *self > *other
    }

    #[inline(always)]
    #[allow(ambiguous_wide_pointer_comparisons)]
    fn ge(&self, other: &*mut T) -> bool {
        *self >= *other
    }
}

#[stable(feature = "raw_ptr_default", since = "1.88.0")]
impl<T: ?Sized + Thin> Default for *mut T {
    /// 返回 [`null_mut()`][crate::ptr::null_mut] 的默认值。
    fn default() -> Self {
        crate::ptr::null_mut()
    }
}
