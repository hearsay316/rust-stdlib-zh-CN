use crate::clone::TrivialClone;
use crate::cmp::Ordering;
use crate::marker::{Destruct, PointeeSized, Unsize};
use crate::mem::{MaybeUninit, SizedTypeProperties, transmute};
use crate::num::NonZero;
use crate::ops::{CoerceUnsized, DispatchFromDyn};
use crate::slice::{self, SliceIndex};
use crate::ub_checks::assert_unsafe_precondition;
use crate::{fmt, hash, intrinsics, mem, ptr};

/// 和 `*mut T` 一样，但非零，并且是[协变][covariant]的。
///
/// 在用裸指针构建数据结构时，通常就应该用它，
/// 但由于它多出的一些
/// 性质，用起来最终更危险。如果你不确定是否应该用 `NonNull<T>`，那就直接用 `*mut T`！
///
/// 和 `*mut T` 不同，这个指针必须始终非空，即使这个指针
/// 从来没有被解引用。这样枚举就可以把这个被禁止的值
/// 用作判别值——`Option<NonNull<T>>` 和 `*mut T` 的大小相同。
/// 不过，只要不被解引用，这个指针仍然可以是悬垂的。
///
/// 和 `*mut T` 不同，`NonNull<T>` 对 `T` 是协变的。对于大多数数据结构和安全抽象，
/// 这通常是正确的选择，例如 `Box`、`Rc`、`Arc`、`Vec`
/// 和 `LinkedList`。
///
/// 在少数情况下，如果你的类型提供了一种通过 `NonNull<T>` 修改 `T` 的值的方式，
/// 并且你需要防止型变带来不健全（例如，如果 `T` 可能是一个生命周期
/// 更短的引用），你就应该添加一个字段让你的类型是不变的，例如
/// `PhantomData<Cell<T>>` 或 `PhantomData<&'a mut T>`。
///
/// 必须是不变的类型的一个例子：
/// ```rust
/// use std::cell::Cell;
/// use std::marker::PhantomData;
/// struct Invariant<T> {
///     ptr: std::ptr::NonNull<T>,
///     _invariant: PhantomData<Cell<T>>,
/// }
/// ```
///
/// 注意，`NonNull<T>` 有一个针对 `&T` 的 `From` 实现。不过，这并不
/// 改变下面这个事实：通过（派生自）共享
/// 引用的指针进行修改是未定义行为，除非修改发生在
/// [`UnsafeCell<T>`] 内部。从共享引用创建可变引用也是一样的。
/// 在没有 `UnsafeCell<T>` 的情况下使用这个 `From` 实现时，
/// 你有责任确保 `as_mut` 永远不会被调用，并且 `as_ptr`
/// 永远不会被用来进行修改。
///
/// # <a id="layout-1"></a>布局
///
/// 保证 `NonNull<T>` 和 `*mut T` 有相同的布局和位有效性，
/// 唯一的例外是空指针是无效的。
/// 保证 `Option<NonNull<T>>` 和 `*mut T` 是 ABI 兼容的，包括在
/// FFI 中。
///
/// 多亏了[空指针优化][null pointer optimization]，
/// `NonNull<T>` 和 `Option<NonNull<T>>`
/// 保证有相同的大小和对齐：
///
/// ```
/// use std::ptr::NonNull;
///
/// assert_eq!(size_of::<NonNull<i16>>(), size_of::<Option<NonNull<i16>>>());
/// assert_eq!(align_of::<NonNull<i16>>(), align_of::<Option<NonNull<i16>>>());
///
/// assert_eq!(size_of::<NonNull<str>>(), size_of::<Option<NonNull<str>>>());
/// assert_eq!(align_of::<NonNull<str>>(), align_of::<Option<NonNull<str>>>());
/// ```
///
/// [covariant]: https://doc.rust-lang.org/reference/subtyping.html
/// [`PhantomData`]: crate::marker::PhantomData
/// [`UnsafeCell<T>`]: crate::cell::UnsafeCell
/// [null pointer optimization]: crate::option#representation
#[stable(feature = "nonnull", since = "1.25.0")]
#[repr(transparent)]
#[rustc_nonnull_optimization_guaranteed]
#[lang = "non_null"]
pub struct NonNull<#[rustc_assert_variance(covariant)] T: PointeeSized> {
    pointer: crate::pat::pattern_type!(*const T is !null),
}

/// `NonNull` 指针不是 `Send`，因为它们引用的数据可能被别名引用。
// N.B., this impl is unnecessary, but should provide better error messages.
#[stable(feature = "nonnull", since = "1.25.0")]
impl<T: PointeeSized> !Send for NonNull<T> {}

/// `NonNull` 指针不是 `Sync`，因为它们引用的数据可能被别名引用。
// N.B., this impl is unnecessary, but should provide better error messages.
#[stable(feature = "nonnull", since = "1.25.0")]
impl<T: PointeeSized> !Sync for NonNull<T> {}

impl<T: Sized> NonNull<T> {
    /// 创建一个指针，它有给定的地址，但没有[来源信息][crate::ptr#provenance]。
    ///
    /// 更多细节请看裸指针上的等价方法 [`ptr::without_provenance_mut`]。
    ///
    /// 这是一个[严格的来源信息（Strict Provenance）][crate::ptr#strict-provenance] API。
    #[stable(feature = "nonnull_provenance", since = "1.89.0")]
    #[rustc_const_stable(feature = "nonnull_provenance", since = "1.89.0")]
    #[must_use]
    #[inline]
    pub const fn without_provenance(addr: NonZero<usize>) -> Self {
        // SAFETY: we know `addr` is non-zero and all nonzero integers are valid raw pointers.
        unsafe { transmute(addr) }
    }

    /// 创建一个新的 `NonNull`，它是悬垂的，但满足对齐要求。
    ///
    /// 这对于初始化那些延迟分配内存的类型很有用，就像
    /// `Vec::new` 所做的那样。
    ///
    /// 注意，返回的指针的地址有可能
    /// 是一个有效指针的地址，这意味着不能把它用作
    /// 表示“尚未初始化”的哨兵值。
    /// 延迟分配内存的类型必须用其他方式来跟踪初始化状态。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ptr::NonNull;
    ///
    /// let ptr = NonNull::<u32>::dangling();
    /// // Important: don't try to access the value of `ptr` without
    /// // initializing it first! The pointer is not null but isn't valid either!
    /// ```
    #[stable(feature = "nonnull", since = "1.25.0")]
    #[rustc_const_stable(feature = "const_nonnull_dangling", since = "1.36.0")]
    #[must_use]
    #[inline]
    pub const fn dangling() -> Self {
        let align = crate::mem::Alignment::of::<T>();
        NonNull::without_provenance(align.as_nonzero_usize())
    }

    /// 把一个地址转换回可变指针，并带上一些之前“暴露”的
    /// [来源信息][crate::ptr#provenance]。
    ///
    /// 更多细节请看裸指针上的等价方法 [`ptr::with_exposed_provenance_mut`]。
    ///
    /// 这是一个[暴露的来源信息（Exposed Provenance）][crate::ptr#exposed-provenance] API。
    #[stable(feature = "nonnull_provenance", since = "1.89.0")]
    #[rustc_const_unstable(feature = "const_nonnull_with_exposed_provenance", issue = "154215")]
    #[inline]
    pub const fn with_exposed_provenance(addr: NonZero<usize>) -> Self {
        // SAFETY: we know `addr` is non-zero.
        unsafe {
            let ptr = crate::ptr::with_exposed_provenance_mut(addr.get());
            NonNull::new_unchecked(ptr)
        }
    }

    /// 返回一个指向这个值的共享引用。和 [`as_ref`] 不同，它不要求
    /// 这个值必须是已初始化的。
    ///
    /// 可变版本请参阅 [`as_uninit_mut`]。
    ///
    /// [`as_ref`]: NonNull::as_ref
    /// [`as_uninit_mut`]: NonNull::as_uninit_mut
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用这个方法时，你必须确保
    /// 这个指针[可以转换为引用](crate::ptr#pointer-to-reference-conversion)。
    /// 注意，因为创建的引用指向的是 `MaybeUninit<T>`，所以
    /// 源指针可以指向未初始化的内存。
    #[inline]
    #[must_use]
    #[unstable(feature = "ptr_as_uninit", issue = "75402")]
    pub const unsafe fn as_uninit_ref<'a>(self) -> &'a MaybeUninit<T> {
        // SAFETY: the caller must guarantee that `self` meets all the
        // requirements for a reference.
        unsafe { &*self.cast().as_ptr() }
    }

    /// 返回一个指向这个值的唯一引用。和 [`as_mut`] 不同，它不要求
    /// 这个值必须是已初始化的。
    ///
    /// 共享版本请参阅 [`as_uninit_ref`]。
    ///
    /// [`as_mut`]: NonNull::as_mut
    /// [`as_uninit_ref`]: NonNull::as_uninit_ref
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用这个方法时，你必须确保
    /// 这个指针[可以转换为引用](crate::ptr#pointer-to-reference-conversion)。
    /// 注意，因为创建的引用指向的是 `MaybeUninit<T>`，所以
    /// 源指针可以指向未初始化的内存。
    #[inline]
    #[must_use]
    #[unstable(feature = "ptr_as_uninit", issue = "75402")]
    pub const unsafe fn as_uninit_mut<'a>(self) -> &'a mut MaybeUninit<T> {
        // SAFETY: the caller must guarantee that `self` meets all the
        // requirements for a reference.
        unsafe { &mut *self.cast().as_ptr() }
    }

    /// 从指向 `T` 的指针转换为指向 `[T; N]` 的指针。
    #[inline]
    #[unstable(feature = "ptr_cast_array", issue = "144514")]
    pub const fn cast_array<const N: usize>(self) -> NonNull<[T; N]> {
        self.cast()
    }
}

impl<T: PointeeSized> NonNull<T> {
    /// 创建一个新的 `NonNull`。
    ///
    /// 注意，如果你有一个 `&mut`，可以改用安全的 [`from_mut`]。
    ///
    /// [`from_mut`]: NonNull::from_mut
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `ptr` 必须非空。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ptr::NonNull;
    ///
    /// let mut x = 0u32;
    /// let ptr = unsafe { NonNull::new_unchecked(&mut x as *mut _) };
    /// ```
    ///
    /// 这个函数的*不正确*用法：
    ///
    /// ```rust,no_run
    /// use std::ptr::NonNull;
    ///
    /// // NEVER DO THAT!!! This is undefined behavior. ⚠️
    /// let ptr = unsafe { NonNull::<u32>::new_unchecked(std::ptr::null_mut()) };
    /// ```
    #[stable(feature = "nonnull", since = "1.25.0")]
    #[rustc_const_stable(feature = "const_nonnull_new_unchecked", since = "1.25.0")]
    #[inline]
    #[track_caller]
    pub const unsafe fn new_unchecked(ptr: *mut T) -> Self {
        // SAFETY: the caller must guarantee that `ptr` is non-null.
        unsafe {
            assert_unsafe_precondition!(
                check_language_ub,
                "NonNull::new_unchecked requires that the pointer is non-null",
                (ptr: *mut () = ptr as *mut ()) => !ptr.is_null()
            );
            transmute(ptr)
        }
    }

    /// 如果 `ptr` 非空，就创建一个新的 `NonNull`。
    ///
    /// 注意，如果你有一个 `&mut`，可以改用 [`from_mut`]，这样就能避免 `Option`。
    ///
    /// [`from_mut`]: NonNull::from_mut
    ///
    /// # <a id="panics-during-const-evaluation"></a>在 const 求值期间 panic
    ///
    /// 如果在 const 求值期间无法确定这个指针是否为空，
    /// 此方法就会 panic。更多信息请看 [`is_null`]。
    ///
    /// [`is_null`]: ../primitive.pointer.html#method.is_null-1
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ptr::NonNull;
    ///
    /// let mut x = 0u32;
    /// let ptr = NonNull::<u32>::new(&mut x as *mut _).expect("pointer should not be null");
    ///
    /// if let Some(ptr) = NonNull::<u32>::new(std::ptr::null_mut()) {
    ///     unreachable!();
    /// }
    /// ```
    #[stable(feature = "nonnull", since = "1.25.0")]
    #[rustc_const_stable(feature = "const_nonnull_new", since = "1.85.0")]
    #[inline]
    pub const fn new(ptr: *mut T) -> Option<Self> {
        if !ptr.is_null() {
            // SAFETY: The pointer is already checked and is not null
            Some(unsafe { Self::new_unchecked(ptr) })
        } else {
            None
        }
    }

    /// 把一个引用转换为 `NonNull` 指针。
    #[stable(feature = "non_null_from_ref", since = "1.89.0")]
    #[rustc_const_stable(feature = "non_null_from_ref", since = "1.89.0")]
    #[inline]
    pub const fn from_ref(r: &T) -> Self {
        // SAFETY: A reference cannot be null.
        unsafe { transmute(r as *const T) }
    }

    /// 把一个可变引用转换为 `NonNull` 指针。
    #[stable(feature = "non_null_from_ref", since = "1.89.0")]
    #[rustc_const_stable(feature = "non_null_from_ref", since = "1.89.0")]
    #[inline]
    pub const fn from_mut(r: &mut T) -> Self {
        // SAFETY: A mutable reference cannot be null.
        unsafe { transmute(r as *mut T) }
    }

    /// 和 [`std::ptr::from_raw_parts`] 的功能相同，只是
    /// 返回的是 `NonNull` 指针，而不是裸 `*const` 指针。
    ///
    /// 更多细节请看 [`std::ptr::from_raw_parts`] 的文档。
    ///
    /// [`std::ptr::from_raw_parts`]: crate::ptr::from_raw_parts
    #[unstable(feature = "ptr_metadata", issue = "81513")]
    #[inline]
    pub const fn from_raw_parts(
        data_pointer: NonNull<impl super::Thin>,
        metadata: <T as super::Pointee>::Metadata,
    ) -> NonNull<T> {
        // SAFETY: The result of `ptr::from::raw_parts_mut` is non-null because `data_pointer` is.
        unsafe {
            NonNull::new_unchecked(super::from_raw_parts_mut(data_pointer.as_ptr(), metadata))
        }
    }

    /// 把一个（可能是宽的）指针分解为它的数据指针部分和元数据部分。
    ///
    /// 以后可以用 [`NonNull::from_raw_parts`] 重新构造这个指针。
    #[unstable(feature = "ptr_metadata", issue = "81513")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub const fn to_raw_parts(self) -> (NonNull<()>, <T as super::Pointee>::Metadata) {
        (self.cast(), super::metadata(self.as_ptr()))
    }

    /// 得到指针的“地址”部分。
    ///
    /// 更多细节请看裸指针上的等价方法 [`pointer::addr`]。
    ///
    /// 这是一个[严格的来源信息（Strict Provenance）][crate::ptr#strict-provenance] API。
    #[must_use]
    #[inline]
    #[stable(feature = "strict_provenance", since = "1.84.0")]
    pub fn addr(self) -> NonZero<usize> {
        // SAFETY: The pointer is guaranteed by the type to be non-null,
        // meaning that the address will be non-zero.
        unsafe { NonZero::new_unchecked(self.as_ptr().addr()) }
    }

    /// 暴露指针的[“来源信息”（provenance）][crate::ptr#provenance]部分，以便将来在
    /// [`with_exposed_provenance`][NonNull::with_exposed_provenance] 中使用，并返回“地址”部分。
    ///
    /// 更多细节请看裸指针上的等价方法 [`pointer::expose_provenance`]。
    ///
    /// 这是一个[暴露的来源信息（Exposed Provenance）][crate::ptr#exposed-provenance] API。
    #[stable(feature = "nonnull_provenance", since = "1.89.0")]
    pub fn expose_provenance(self) -> NonZero<usize> {
        // SAFETY: The pointer is guaranteed by the type to be non-null,
        // meaning that the address will be non-zero.
        unsafe { NonZero::new_unchecked(self.as_ptr().expose_provenance()) }
    }

    /// 创建一个新指针，它的地址是给定的，它的[来源信息][crate::ptr#provenance]取自
    /// `self`。
    ///
    /// 更多细节请看裸指针上的等价方法 [`pointer::with_addr`]。
    ///
    /// 这是一个[严格的来源信息（Strict Provenance）][crate::ptr#strict-provenance] API。
    #[must_use]
    #[inline]
    #[stable(feature = "strict_provenance", since = "1.84.0")]
    pub fn with_addr(self, addr: NonZero<usize>) -> Self {
        // SAFETY: The result of `ptr::from::with_addr` is non-null because `addr` is guaranteed to be non-zero.
        unsafe { NonNull::new_unchecked(self.as_ptr().with_addr(addr.get()) as *mut _) }
    }

    /// 通过把 `self` 的地址映射到一个新地址来创建一个新指针，同时保留
    /// `self` 的[来源信息][crate::ptr#provenance]。
    ///
    /// 更多细节请看裸指针上的等价方法 [`pointer::map_addr`]。
    ///
    /// 这是一个[严格的来源信息（Strict Provenance）][crate::ptr#strict-provenance] API。
    #[must_use]
    #[inline]
    #[stable(feature = "strict_provenance", since = "1.84.0")]
    pub fn map_addr(self, f: impl FnOnce(NonZero<usize>) -> NonZero<usize>) -> Self {
        self.with_addr(f(self.addr()))
    }

    /// 取得底层的 `*mut` 指针。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ptr::NonNull;
    ///
    /// let mut x = 0u32;
    /// let ptr = NonNull::from_mut(&mut x);
    ///
    /// let x_value = unsafe { *ptr.as_ptr() };
    /// assert_eq!(x_value, 0);
    ///
    /// unsafe { *ptr.as_ptr() += 2; }
    /// let x_value = unsafe { *ptr.as_ptr() };
    /// assert_eq!(x_value, 2);
    /// ```
    #[stable(feature = "nonnull", since = "1.25.0")]
    #[rustc_const_stable(feature = "const_nonnull_as_ptr", since = "1.32.0")]
    #[must_use]
    #[inline(always)]
    #[lint::never_returns_null_ptr]
    pub const fn as_ptr(self) -> *mut T {
        // This is a transmute for the same reasons as `NonZero::get`.

        // SAFETY: `NonNull` is `transparent` over a `*const T`, and `*const T`
        // and `*mut T` have the same layout, so transitively we can transmute
        // our `NonNull` to a `*mut T` directly.
        unsafe { mem::transmute::<Self, *mut T>(self) }
    }

    /// 返回一个指向这个值的共享引用。如果这个值可能是未初始化的，就必须改用 [`as_uninit_ref`]
    /// 而不是这个方法。
    ///
    /// 可变版本请参阅 [`as_mut`]。
    ///
    /// [`as_uninit_ref`]: NonNull::as_uninit_ref
    /// [`as_mut`]: NonNull::as_mut
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用这个方法时，你必须确保
    /// 这个指针[可以转换为引用](crate::ptr#pointer-to-reference-conversion)。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ptr::NonNull;
    ///
    /// let mut x = 0u32;
    /// let ptr = NonNull::from_mut(&mut x);
    ///
    /// let ref_x = unsafe { ptr.as_ref() };
    /// println!("{ref_x}");
    /// ```
    ///
    /// [the module documentation]: crate::ptr#safety
    #[stable(feature = "nonnull", since = "1.25.0")]
    #[rustc_const_stable(feature = "const_nonnull_as_ref", since = "1.73.0")]
    #[must_use]
    #[inline(always)]
    pub const unsafe fn as_ref<'a>(&self) -> &'a T {
        // SAFETY: the caller must guarantee that `self` meets all the
        // requirements for a reference.
        // `cast_const` avoids a mutable raw pointer deref.
        unsafe { &*self.as_ptr().cast_const() }
    }

    /// 返回一个指向这个值的唯一引用。如果这个值可能是未初始化的，就必须改用 [`as_uninit_mut`]
    /// 而不是这个方法。
    ///
    /// 共享版本请参阅 [`as_ref`]。
    ///
    /// [`as_uninit_mut`]: NonNull::as_uninit_mut
    /// [`as_ref`]: NonNull::as_ref
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用这个方法时，你必须确保
    /// 这个指针[可以转换为引用](crate::ptr#pointer-to-reference-conversion)。
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ptr::NonNull;
    ///
    /// let mut x = 0u32;
    /// let mut ptr = NonNull::from_mut(&mut x);
    ///
    /// let x_ref = unsafe { ptr.as_mut() };
    /// assert_eq!(*x_ref, 0);
    /// *x_ref += 2;
    /// assert_eq!(*x_ref, 2);
    /// ```
    ///
    /// [the module documentation]: crate::ptr#safety
    #[stable(feature = "nonnull", since = "1.25.0")]
    #[rustc_const_stable(feature = "const_ptr_as_ref", since = "1.83.0")]
    #[must_use]
    #[inline(always)]
    pub const unsafe fn as_mut<'a>(&mut self) -> &'a mut T {
        // SAFETY: the caller must guarantee that `self` meets all the
        // requirements for a mutable reference.
        unsafe { &mut *self.as_ptr() }
    }

    /// 转换为另一种类型的指针。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ptr::NonNull;
    ///
    /// let mut x = 0u32;
    /// let ptr = NonNull::from_mut(&mut x);
    ///
    /// let casted_ptr = ptr.cast::<i8>();
    /// let raw_ptr: *mut i8 = casted_ptr.as_ptr();
    /// ```
    #[stable(feature = "nonnull_cast", since = "1.27.0")]
    #[rustc_const_stable(feature = "const_nonnull_cast", since = "1.36.0")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub const fn cast<U>(self) -> NonNull<U> {
        // SAFETY: `self` is a `NonNull` pointer which is necessarily non-null
        unsafe { transmute(self.as_ptr() as *mut U) }
    }

    /// 通过检查对齐来尝试把指针转换为另一种类型的指针。
    ///
    /// 如果指针正确对齐到了目标类型，它就会被
    /// 转换为目标类型。否则，返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::ptr::NonNull;
    ///
    /// let mut x = 0u64;
    ///
    /// let aligned = NonNull::from_mut(&mut x);
    /// let unaligned = unsafe { aligned.byte_add(1) };
    ///
    /// assert!(aligned.try_cast_aligned::<u32>().is_some());
    /// assert!(unaligned.try_cast_aligned::<u32>().is_none());
    /// ```
    #[stable(feature = "pointer_try_cast_aligned", since = "1.101.0")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub fn try_cast_aligned<U>(self) -> Option<NonNull<U>> {
        if self.is_aligned_to(align_of::<U>()) { Some(self.cast()) } else { None }
    }

    #[doc = include_str!("./docs/offset.md")]
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ptr::NonNull;
    ///
    /// let mut s = [1, 2, 3];
    /// let ptr: NonNull<u32> = NonNull::new(s.as_mut_ptr()).unwrap();
    ///
    /// unsafe {
    ///     println!("{}", ptr.offset(1).read());
    ///     println!("{}", ptr.offset(2).read());
    /// }
    /// ```
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[must_use = "returns a new pointer rather than modifying its argument"]
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "non_null_convenience", since = "1.80.0")]
    pub const unsafe fn offset(self, count: isize) -> Self
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `offset`.
        // Additionally safety contract of `offset` guarantees that the resulting pointer is
        // pointing to an allocation, there can't be an allocation at null, thus it's safe to
        // construct `NonNull`.
        unsafe { transmute(intrinsics::offset(self.as_ptr(), count)) }
    }

    /// 计算指针按字节偏移之后的位置。
    ///
    /// `count` 以**字节**为单位。
    ///
    /// 这只是为了方便：先把指针转换成 `u8` 指针，再
    /// 对它调用 [offset][pointer::offset]。
    ///
    /// 对于指向非 `Sized` 类型的指针，此操作只会改变数据指针，
    /// 不会改变元数据。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 文档和安全要求请看 [offset][pointer::offset]。
    #[must_use]
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "non_null_convenience", since = "1.80.0")]
    pub const unsafe fn byte_offset(self, count: isize) -> Self {
        // SAFETY: the caller must uphold the safety contract for `offset` and `byte_offset` has
        // the same safety contract.
        // Additionally safety contract of `offset` guarantees that the resulting pointer is
        // pointing to an allocation, there can't be an allocation at null, thus it's safe to
        // construct `NonNull`.
        unsafe { transmute(self.as_ptr().byte_offset(count)) }
    }

    #[doc = include_str!("./docs/add.md")]
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ptr::NonNull;
    ///
    /// let s: &str = "123";
    /// let ptr: NonNull<u8> = NonNull::new(s.as_ptr().cast_mut()).unwrap();
    ///
    /// unsafe {
    ///     println!("{}", ptr.add(1).read() as char);
    ///     println!("{}", ptr.add(2).read() as char);
    /// }
    /// ```
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[must_use = "returns a new pointer rather than modifying its argument"]
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "non_null_convenience", since = "1.80.0")]
    pub const unsafe fn add(self, count: usize) -> Self
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `offset`.
        // Additionally safety contract of `offset` guarantees that the resulting pointer is
        // pointing to an allocation, there can't be an allocation at null, thus it's safe to
        // construct `NonNull`.
        unsafe { transmute(intrinsics::offset(self.as_ptr(), count)) }
    }

    /// 计算指针按字节偏移之后的位置（这是 `.byte_offset(count as isize)` 的简便写法）。
    ///
    /// `count` 以字节为单位。
    ///
    /// 这只是为了方便：先把指针转换成 `u8` 指针，再
    /// 对它调用 [`add`][NonNull::add]。
    ///
    /// 对于指向非 `Sized` 类型的指针，此操作只会改变数据指针，
    /// 不会改变元数据。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 文档和安全要求请看 [`add`][NonNull::add]。
    #[must_use]
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "non_null_convenience", since = "1.80.0")]
    pub const unsafe fn byte_add(self, count: usize) -> Self {
        // SAFETY: the caller must uphold the safety contract for `add` and `byte_add` has the same
        // safety contract.
        // Additionally safety contract of `add` guarantees that the resulting pointer is pointing
        // to an allocation, there can't be an allocation at null, thus it's safe to construct
        // `NonNull`.
        unsafe { transmute(self.as_ptr().byte_add(count)) }
    }

    #[doc = include_str!("./docs/sub.md")]
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ptr::NonNull;
    ///
    /// let s: &str = "123";
    ///
    /// unsafe {
    ///     let end: NonNull<u8> = NonNull::new(s.as_ptr().cast_mut()).unwrap().add(3);
    ///     println!("{}", end.sub(1).read() as char);
    ///     println!("{}", end.sub(2).read() as char);
    /// }
    /// ```
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[must_use = "returns a new pointer rather than modifying its argument"]
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "non_null_convenience", since = "1.80.0")]
    pub const unsafe fn sub(self, count: usize) -> Self
    where
        T: Sized,
    {
        if T::IS_ZST {
            // Pointer arithmetic does nothing when the pointee is a ZST.
            self
        } else {
            // SAFETY: the caller must uphold the safety contract for `offset`.
            // Because the pointee is *not* a ZST, that means that `count` is
            // at most `isize::MAX`, and thus the negation cannot overflow.
            unsafe { self.offset((count as isize).unchecked_neg()) }
        }
    }

    /// 计算指针按字节偏移之后的位置（这是
    /// `.byte_offset((count as isize).wrapping_neg())` 的简便写法）。
    ///
    /// `count` 以字节为单位。
    ///
    /// 这只是为了方便：先把指针转换成 `u8` 指针，再
    /// 对它调用 [`sub`][NonNull::sub]。
    ///
    /// 对于指向非 `Sized` 类型的指针，此操作只会改变数据指针，
    /// 不会改变元数据。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 文档和安全要求请看 [`sub`][NonNull::sub]。
    #[must_use]
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "non_null_convenience", since = "1.80.0")]
    pub const unsafe fn byte_sub(self, count: usize) -> Self {
        // SAFETY: the caller must uphold the safety contract for `sub` and `byte_sub` has the same
        // safety contract.
        // Additionally safety contract of `sub` guarantees that the resulting pointer is pointing
        // to an allocation, there can't be an allocation at null, thus it's safe to construct
        // `NonNull`.
        unsafe { transmute(self.as_ptr().byte_sub(count)) }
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
    /// [`offset`]: #method.offset
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果违反了下面任何一个条件，行为就是未定义的：
    ///
    /// * `self` 和 `origin` 必须满足以下之一：
    ///
    ///   * 指向同一个地址，或者
    ///   * 都*派生自*指向同一个[分配][allocation]的指针，并且两个指针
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
    /// use std::ptr::NonNull;
    ///
    /// let a = [0; 5];
    /// let ptr1: NonNull<u32> = NonNull::from(&a[1]);
    /// let ptr2: NonNull<u32> = NonNull::from(&a[3]);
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
    /// use std::ptr::NonNull;
    ///
    /// let ptr1 = NonNull::new(Box::into_raw(Box::new(0u8))).unwrap();
    /// let ptr2 = NonNull::new(Box::into_raw(Box::new(1u8))).unwrap();
    /// let diff = (ptr2.addr().get() as isize).wrapping_sub(ptr1.addr().get() as isize);
    /// // Make ptr2_other an "alias" of ptr2.add(1), but derived from ptr1.
    /// let diff_plus_1 = diff.wrapping_add(1);
    /// let ptr2_other = NonNull::new(ptr1.as_ptr().wrapping_byte_offset(diff_plus_1)).unwrap();
    /// assert_eq!(ptr2.addr(), ptr2_other.addr());
    /// // Since ptr2_other and ptr2 are derived from pointers to different objects,
    /// // computing their offset is undefined behavior, even though
    /// // they point to addresses that are in-bounds of the same object!
    ///
    /// let one = unsafe { ptr2_other.offset_from(ptr2) }; // Undefined Behavior! ⚠️
    /// ```
    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "non_null_convenience", since = "1.80.0")]
    pub const unsafe fn offset_from(self, origin: NonNull<T>) -> isize
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `offset_from`.
        unsafe { self.as_ptr().offset_from(origin.as_ptr()) }
    }

    /// 计算同一次分配内两个指针之间的距离。返回的值以
    /// **字节**为单位。
    ///
    /// 这只是为了方便：先把指针转换成 `u8` 指针，再
    /// 对它调用 [`offset_from`][NonNull::offset_from]。
    ///
    /// 对于指向非 `Sized` 类型的指针，此操作只考虑数据指针，
    /// 忽略元数据。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 文档和安全要求请看 [`offset_from`][NonNull::offset_from]。
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "non_null_convenience", since = "1.80.0")]
    pub const unsafe fn byte_offset_from<U: ?Sized>(self, origin: NonNull<U>) -> isize {
        // SAFETY: the caller must uphold the safety contract for `byte_offset_from`.
        unsafe { self.as_ptr().byte_offset_from(origin.as_ptr()) }
    }

    // N.B. `wrapping_offset``, `wrapping_add`, etc are not implemented because they can wrap to null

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
    /// # unsafe fn blah(ptr: std::ptr::NonNull<u32>, origin: std::ptr::NonNull<u32>, count: usize) -> bool { unsafe {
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
    /// use std::ptr::NonNull;
    ///
    /// let a = [0; 5];
    /// let ptr1: NonNull<u32> = NonNull::from(&a[1]);
    /// let ptr2: NonNull<u32> = NonNull::from(&a[3]);
    /// unsafe {
    ///     assert_eq!(ptr2.offset_from_unsigned(ptr1), 2);
    ///     assert_eq!(ptr1.add(2), ptr2);
    ///     assert_eq!(ptr2.sub(2), ptr1);
    ///     assert_eq!(ptr2.offset_from_unsigned(ptr2), 0);
    /// }
    ///
    /// // This would be incorrect, as the pointers are not correctly ordered:
    /// // ptr1.offset_from_unsigned(ptr2)
    /// ```
    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "ptr_sub_ptr", since = "1.87.0")]
    #[rustc_const_stable(feature = "const_ptr_sub_ptr", since = "1.87.0")]
    pub const unsafe fn offset_from_unsigned(self, subtracted: NonNull<T>) -> usize
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `offset_from_unsigned`.
        unsafe { self.as_ptr().offset_from_unsigned(subtracted.as_ptr()) }
    }

    /// 计算同一次分配内两个指针之间的距离，*并且已知
    /// `self` 大于或等于 `origin`*。返回的值以
    /// **字节**为单位。
    ///
    /// 这只是为了方便：先把指针转换成 `u8` 指针，再
    /// 对它调用 [`offset_from_unsigned`][NonNull::offset_from_unsigned]。
    ///
    /// 对于指向非 `Sized` 类型的指针，此操作只考虑数据指针，
    /// 忽略元数据。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 文档和安全要求请看 [`offset_from_unsigned`][NonNull::offset_from_unsigned]。
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "ptr_sub_ptr", since = "1.87.0")]
    #[rustc_const_stable(feature = "const_ptr_sub_ptr", since = "1.87.0")]
    pub const unsafe fn byte_offset_from_unsigned<U: ?Sized>(self, origin: NonNull<U>) -> usize {
        // SAFETY: the caller must uphold the safety contract for `byte_offset_from_unsigned`.
        unsafe { self.as_ptr().byte_offset_from_unsigned(origin.as_ptr()) }
    }

    /// 读取 `self` 中的值，但不移动它。这样
    /// `self` 中的内存保持不变。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::read`]。
    ///
    /// [`ptr::read`]: crate::ptr::read()
    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "non_null_convenience", since = "1.80.0")]
    pub const unsafe fn read(self) -> T
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `read`.
        unsafe { ptr::read(self.as_ptr()) }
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
    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_unstable(feature = "const_volatile", issue = "159094")]
    pub const unsafe fn read_volatile(self) -> T
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `read_volatile`.
        unsafe { ptr::read_volatile(self.as_ptr()) }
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
    #[inline]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "non_null_convenience", since = "1.80.0")]
    pub const unsafe fn read_unaligned(self) -> T
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `read_unaligned`.
        unsafe { ptr::read_unaligned(self.as_ptr()) }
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
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_intrinsic_copy", since = "1.83.0")]
    pub const unsafe fn copy_to(self, dest: NonNull<T>, count: usize)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `copy`.
        unsafe { ptr::copy(self.as_ptr(), dest.as_ptr(), count) }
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
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_intrinsic_copy", since = "1.83.0")]
    pub const unsafe fn copy_to_nonoverlapping(self, dest: NonNull<T>, count: usize)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `copy_nonoverlapping`.
        unsafe { ptr::copy_nonoverlapping(self.as_ptr(), dest.as_ptr(), count) }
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
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_intrinsic_copy", since = "1.83.0")]
    pub const unsafe fn copy_from(self, src: NonNull<T>, count: usize)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `copy`.
        unsafe { ptr::copy(src.as_ptr(), self.as_ptr(), count) }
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
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_intrinsic_copy", since = "1.83.0")]
    pub const unsafe fn copy_from_nonoverlapping(self, src: NonNull<T>, count: usize)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `copy_nonoverlapping`.
        unsafe { ptr::copy_nonoverlapping(src.as_ptr(), self.as_ptr(), count) }
    }

    /// 运行被指向的值的析构函数（如果有的话）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::drop_in_place`]。
    ///
    /// [`ptr::drop_in_place`]: crate::ptr::drop_in_place()
    #[inline(always)]
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_unstable(feature = "const_drop_in_place", issue = "109342")]
    pub const unsafe fn drop_in_place(mut self)
    where
        T: [const] Destruct,
    {
        // SAFETY: the caller must uphold the safety contract for `drop_in_place`.
        unsafe { ptr::drop_glue(self.as_mut()) }
    }

    /// 用给定的值覆盖一个内存位置，不读取也不
    /// 丢弃旧的值。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::write`]。
    ///
    /// [`ptr::write`]: crate::ptr::write()
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_ptr_write", since = "1.83.0")]
    pub const unsafe fn write(self, val: T)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `write`.
        unsafe { ptr::write(self.as_ptr(), val) }
    }

    /// 对指定的指针调用 memset，把 `count * size_of::<T>()`
    /// 个字节的内存设置为 `val`，从 `self` 开始。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::write_bytes`]。
    ///
    /// [`ptr::write_bytes`]: crate::ptr::write_bytes()
    #[inline(always)]
    #[doc(alias = "memset")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_ptr_write", since = "1.83.0")]
    pub const unsafe fn write_bytes(self, val: u8, count: usize)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `write_bytes`.
        unsafe { ptr::write_bytes(self.as_ptr(), val, count) }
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
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_unstable(feature = "const_volatile", issue = "159094")]
    pub const unsafe fn write_volatile(self, val: T)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `write_volatile`.
        unsafe { ptr::write_volatile(self.as_ptr(), val) }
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
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_ptr_write", since = "1.83.0")]
    pub const unsafe fn write_unaligned(self, val: T)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `write_unaligned`.
        unsafe { ptr::write_unaligned(self.as_ptr(), val) }
    }

    /// 用 `src` 替换 `self` 处的值，返回旧的
    /// 值，两个值都不丢弃。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 关于安全方面的注意事项和示例，请看 [`ptr::replace`]。
    ///
    /// [`ptr::replace`]: crate::ptr::replace()
    #[inline(always)]
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_inherent_ptr_replace", since = "1.88.0")]
    pub const unsafe fn replace(self, src: T) -> T
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `replace`.
        unsafe { ptr::replace(self.as_ptr(), src) }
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
    #[inline(always)]
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    #[rustc_const_stable(feature = "const_swap", since = "1.85.0")]
    pub const unsafe fn swap(self, with: NonNull<T>)
    where
        T: Sized,
    {
        // SAFETY: the caller must uphold the safety contract for `swap`.
        unsafe { ptr::swap(self.as_ptr(), with.as_ptr()) }
    }

    /// 计算指针需要移动多少，才能对齐到
    /// `align`。
    ///
    /// 如果无法让指针对齐，函数会返回
    /// `usize::MAX`。
    ///
    /// 偏移量以 `T` 元素的个数表示，而不是字节数。
    ///
    /// 这里完全不保证移动指针时不会溢出，也不保证指针不会移到
    /// 它所指向的那次分配之外。调用者需要自己确保
    /// 返回的偏移量除了对齐之外在其他所有方面都是正确的。
    ///
    /// 在编译期求值期间（这是不稳定的）调用此方法时，实现
    /// 可能在运行时绝不会发生的情况下返回 `usize::MAX`。这是因为
    /// 指针的实际对齐方式在编译期还不知道，所以有时无法计算出一个
    /// 保证对齐的偏移量。例如，一个声明为 `[u8;
    /// N]` 的缓冲区可能被分配在一个奇数地址或者偶数地址上，但在编译期这还
    /// 不知道，所以这段代码对两种情况都必须是正确的。因此不可能
    /// 找到一个保证是 2 字节对齐的偏移量。（和通常对不稳定 API 的态度一样，这个行为
    /// 可能会改变。）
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
    /// use std::ptr::NonNull;
    ///
    /// # unsafe {
    /// let x = [5_u8, 6, 7, 8, 9];
    /// let ptr = NonNull::new(x.as_ptr() as *mut u8).unwrap();
    /// let offset = ptr.align_offset(align_of::<u16>());
    ///
    /// if offset < x.len() - 1 {
    ///     let u16_ptr = ptr.add(offset).cast::<u16>();
    ///     assert!(u16_ptr.read() == u16::from_ne_bytes([5, 6]) || u16_ptr.read() == u16::from_ne_bytes([6, 7]));
    /// } else {
    ///     // while the pointer can be aligned via `offset`, it would point
    ///     // outside the allocation
    /// }
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "non_null_convenience", since = "1.80.0")]
    pub fn align_offset(self, align: usize) -> usize
    where
        T: Sized,
    {
        if !align.is_power_of_two() {
            panic!("align_offset: align is not a power-of-two");
        }

        {
            // SAFETY: `align` has been checked to be a power of 2 above.
            unsafe { ptr::align_offset(self.as_ptr(), align) }
        }
    }

    /// 返回这个指针是否正确对齐到了 `T` 的对齐要求。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ptr::NonNull;
    ///
    /// // On some platforms, the alignment of i32 is less than 4.
    /// #[repr(align(4))]
    /// struct AlignedI32(i32);
    ///
    /// let data = AlignedI32(42);
    /// let ptr = NonNull::<AlignedI32>::from(&data);
    ///
    /// assert!(ptr.is_aligned());
    /// assert!(!NonNull::new(ptr.as_ptr().wrapping_byte_add(1)).unwrap().is_aligned());
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "pointer_is_aligned", since = "1.79.0")]
    pub fn is_aligned(self) -> bool
    where
        T: Sized,
    {
        self.as_ptr().is_aligned()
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
    /// let data = AlignedI32(42);
    /// let ptr = &data as *const AlignedI32;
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
    #[inline]
    #[must_use]
    #[unstable(feature = "pointer_is_aligned_to", issue = "96284")]
    pub fn is_aligned_to(self, align: usize) -> bool {
        self.as_ptr().is_aligned_to(align)
    }
}

impl<T> NonNull<T> {
    /// 从一个类型转换为它可能未初始化的版本。
    #[must_use]
    #[inline(always)]
    #[unstable(feature = "cast_maybe_uninit", issue = "145036")]
    pub const fn cast_uninit(self) -> NonNull<MaybeUninit<T>> {
        self.cast()
    }

    /// 用一个瘦指针和一个长度创建一个非空裸切片。
    ///
    /// `len` 参数是**元素**的个数，而不是字节数。
    ///
    /// 更多信息请参阅 [`ptr::slice_from_raw_parts`]。
    ///
    /// [`ptr::slice_from_raw_parts`]: crate::ptr::slice_from_raw_parts
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::ptr::NonNull;
    ///
    /// // create a slice pointer when starting out with a pointer to the first element
    /// let mut x = [5, 6, 7];
    /// let nonnull_pointer = NonNull::new(x.as_mut_ptr()).unwrap();
    /// let slice = nonnull_pointer.cast_slice(3);
    /// assert_eq!(unsafe { slice.as_ref()[2] }, 7);
    /// ```
    ///
    /// （注意，这个例子是为了演示这个方法的一种用法而人为构造的，
    /// 但 `let slice = NonNull::from(&x[..]);` 是写这种代码的更好的方式。）
    #[inline]
    #[must_use]
    #[stable(feature = "ptr_cast_slice", since = "1.101.0")]
    #[rustc_const_stable(feature = "ptr_cast_slice", since = "1.101.0")]
    pub const fn cast_slice(self, len: usize) -> NonNull<[T]> {
        NonNull::slice_from_raw_parts(self, len)
    }
}
impl<T> NonNull<MaybeUninit<T>> {
    /// 从一个可能未初始化的类型转换为它已初始化的版本。
    ///
    /// 这总是安全的，因为只有当指针在初始化之前
    /// 被读取时才可能发生未定义行为（UB）。
    #[must_use]
    #[inline(always)]
    #[unstable(feature = "cast_maybe_uninit", issue = "145036")]
    pub const fn cast_init(self) -> NonNull<T> {
        self.cast()
    }
}

impl<T> NonNull<[T]> {
    /// 用一个瘦指针和一个长度创建一个非空裸切片。
    ///
    /// `len` 参数是**元素**的个数，而不是字节数。
    ///
    /// 这个函数是安全的，但解引用它的返回值是不安全的。
    /// 关于切片的安全要求，请参阅 [`slice::from_raw_parts`] 的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::ptr::NonNull;
    ///
    /// // create a slice pointer when starting out with a pointer to the first element
    /// let mut x = [5, 6, 7];
    /// let nonnull_pointer = NonNull::new(x.as_mut_ptr()).unwrap();
    /// let slice = NonNull::slice_from_raw_parts(nonnull_pointer, 3);
    /// assert_eq!(unsafe { slice.as_ref()[2] }, 7);
    /// ```
    ///
    /// （注意，这个例子是为了演示这个方法的一种用法而人为构造的，
    /// 但 `let slice = NonNull::from(&x[..]);` 是写这种代码的更好的方式。）
    #[stable(feature = "nonnull_slice_from_raw_parts", since = "1.70.0")]
    #[rustc_const_stable(feature = "const_slice_from_raw_parts_mut", since = "1.83.0")]
    #[must_use]
    #[inline]
    pub const fn slice_from_raw_parts(data: NonNull<T>, len: usize) -> Self {
        // SAFETY: `data` is a `NonNull` pointer which is necessarily non-null
        unsafe { Self::new_unchecked(data.as_ptr().cast_slice(len)) }
    }

    /// 返回一个非空裸切片的长度。
    ///
    /// 返回的值是**元素**的个数，而不是字节数。
    ///
    /// 这个函数是安全的，即使这个非空裸切片不能被解引用为切片
    /// （因为这个指针没有有效的地址）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::ptr::NonNull;
    ///
    /// let slice: NonNull<[i8]> = NonNull::slice_from_raw_parts(NonNull::dangling(), 3);
    /// assert_eq!(slice.len(), 3);
    /// ```
    #[stable(feature = "slice_ptr_len_nonnull", since = "1.63.0")]
    #[rustc_const_stable(feature = "const_slice_ptr_len_nonnull", since = "1.63.0")]
    #[must_use]
    #[inline]
    pub const fn len(self) -> usize {
        self.as_ptr().len()
    }

    /// 如果这个非空裸切片的长度为 0，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::ptr::NonNull;
    ///
    /// let slice: NonNull<[i8]> = NonNull::slice_from_raw_parts(NonNull::dangling(), 3);
    /// assert!(!slice.is_empty());
    /// ```
    #[stable(feature = "slice_ptr_is_empty_nonnull", since = "1.79.0")]
    #[rustc_const_stable(feature = "const_slice_ptr_is_empty_nonnull", since = "1.79.0")]
    #[must_use]
    #[inline]
    pub const fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// 返回一个指向切片缓冲区的非空指针。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// #![feature(slice_ptr_get)]
    /// use std::ptr::NonNull;
    ///
    /// let slice: NonNull<[i8]> = NonNull::slice_from_raw_parts(NonNull::dangling(), 3);
    /// assert_eq!(slice.as_non_null_ptr(), NonNull::<i8>::dangling());
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "slice_ptr_get", issue = "74265")]
    pub const fn as_non_null_ptr(self) -> NonNull<T> {
        self.cast()
    }

    /// 返回一个指向切片缓冲区的裸指针。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// #![feature(slice_ptr_get)]
    /// use std::ptr::NonNull;
    ///
    /// let slice: NonNull<[i8]> = NonNull::slice_from_raw_parts(NonNull::dangling(), 3);
    /// assert_eq!(slice.as_mut_ptr(), NonNull::<i8>::dangling().as_ptr());
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "slice_ptr_get", issue = "74265")]
    #[lint::never_returns_null_ptr]
    pub const fn as_mut_ptr(self) -> *mut T {
        self.as_non_null_ptr().as_ptr()
    }

    /// 返回一个指向可能未初始化的值的切片的共享引用。和
    /// [`as_ref`] 不同，它不要求值必须是已初始化的。
    ///
    /// 可变版本请参阅 [`as_uninit_slice_mut`]。
    ///
    /// [`as_ref`]: NonNull::as_ref
    /// [`as_uninit_slice_mut`]: NonNull::as_uninit_slice_mut
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用这个方法时，你必须确保下面所有条件都成立：
    ///
    /// * 这个指针必须对 `ptr.len() * size_of::<T>()` 个字节[有效][valid]（可读），
    ///   并且必须正确对齐。这特别意味着：
    ///
    ///     * 这个切片的整个内存范围必须包含在单次分配之内！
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
    ///   特别是，只要这个引用还存在，这个指针所指向的内存就
    ///   不能被修改（在 `UnsafeCell` 内部除外）。
    ///
    /// 即使这个方法的结果没有被使用，这一点也适用！
    ///
    /// 另请参阅 [`slice::from_raw_parts`]。
    ///
    /// [valid]: crate::ptr#safety
    #[inline]
    #[must_use]
    #[unstable(feature = "ptr_as_uninit", issue = "75402")]
    pub const unsafe fn as_uninit_slice<'a>(self) -> &'a [MaybeUninit<T>] {
        // SAFETY: the caller must uphold the safety contract for `as_uninit_slice`.
        unsafe { slice::from_raw_parts(self.cast().as_ptr(), self.len()) }
    }

    /// 返回一个指向可能未初始化的值的切片的唯一引用。和
    /// [`as_mut`] 不同，它不要求值必须是已初始化的。
    ///
    /// 共享版本请参阅 [`as_uninit_slice`]。
    ///
    /// [`as_mut`]: NonNull::as_mut
    /// [`as_uninit_slice`]: NonNull::as_uninit_slice
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用这个方法时，你必须确保下面所有条件都成立：
    ///
    /// * 这个指针必须对 `ptr.len() * size_of::<T>()` 个字节[有效][valid]（既可读也可写），
    ///   并且必须正确对齐。这特别意味着：
    ///
    ///     * 这个切片的整个内存范围必须包含在单次分配之内！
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
    /// 另请参阅 [`slice::from_raw_parts_mut`]。
    ///
    /// [valid]: crate::ptr#safety
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// #![feature(ptr_as_uninit)]
    ///
    /// use std::alloc::{Allocator, Layout, Global};
    /// use std::mem::MaybeUninit;
    /// use std::ptr::NonNull;
    ///
    /// let memory: NonNull<[u8]> = Global.allocate(Layout::new::<[u8; 32]>())?;
    /// // This is safe as `memory` is valid for reads and writes for `memory.len()` many bytes.
    /// // Note that calling `memory.as_mut()` is not allowed here as the content may be uninitialized.
    /// # #[allow(unused_variables)]
    /// let slice: &mut [MaybeUninit<u8>] = unsafe { memory.as_uninit_slice_mut() };
    /// # // Prevent leaks for Miri.
    /// # unsafe { Global.deallocate(memory.cast(), Layout::new::<[u8; 32]>()); }
    /// # Ok::<_, std::alloc::AllocError>(())
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "ptr_as_uninit", issue = "75402")]
    pub const unsafe fn as_uninit_slice_mut<'a>(self) -> &'a mut [MaybeUninit<T>] {
        // SAFETY: the caller must uphold the safety contract for `as_uninit_slice_mut`.
        unsafe { slice::from_raw_parts_mut(self.cast().as_ptr(), self.len()) }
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
    /// use std::ptr::NonNull;
    ///
    /// let x = &mut [1, 2, 4];
    /// let x = NonNull::slice_from_raw_parts(NonNull::new(x.as_mut_ptr()).unwrap(), x.len());
    ///
    /// unsafe {
    ///     assert_eq!(x.get_unchecked_mut(1).as_ptr(), x.as_non_null_ptr().as_ptr().add(1));
    /// }
    /// ```
    #[unstable(feature = "slice_ptr_get", issue = "74265")]
    #[rustc_const_unstable(feature = "const_index", issue = "143775")]
    #[inline]
    pub const unsafe fn get_unchecked_mut<I>(self, index: I) -> NonNull<I::Output>
    where
        I: [const] SliceIndex<[T]>,
    {
        // SAFETY: the caller ensures that `self` is dereferenceable and `index` in-bounds.
        // As a consequence, the resulting pointer cannot be null.
        unsafe { NonNull::new_unchecked(self.as_ptr().get_unchecked_mut(index)) }
    }
}

#[stable(feature = "nonnull", since = "1.25.0")]
impl<T: PointeeSized> Clone for NonNull<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

#[stable(feature = "nonnull", since = "1.25.0")]
impl<T: PointeeSized> Copy for NonNull<T> {}

#[doc(hidden)]
#[unstable(feature = "trivial_clone", issue = "none")]
unsafe impl<T: PointeeSized> TrivialClone for NonNull<T> {}

#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: PointeeSized, U: PointeeSized> CoerceUnsized<NonNull<U>> for NonNull<T> where T: Unsize<U> {}

#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<T: PointeeSized, U: PointeeSized> DispatchFromDyn<NonNull<U>> for NonNull<T> where T: Unsize<U> {}

#[stable(feature = "nonnull", since = "1.25.0")]
impl<T: PointeeSized> fmt::Debug for NonNull<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Pointer::fmt(&self.as_ptr(), f)
    }
}

#[stable(feature = "nonnull", since = "1.25.0")]
impl<T: PointeeSized> fmt::Pointer for NonNull<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Pointer::fmt(&self.as_ptr(), f)
    }
}

#[stable(feature = "nonnull", since = "1.25.0")]
impl<T: PointeeSized> Eq for NonNull<T> {}

#[stable(feature = "nonnull", since = "1.25.0")]
impl<T: PointeeSized> PartialEq for NonNull<T> {
    #[inline]
    #[allow(ambiguous_wide_pointer_comparisons)]
    fn eq(&self, other: &Self) -> bool {
        self.as_ptr() == other.as_ptr()
    }
}

#[stable(feature = "nonnull", since = "1.25.0")]
impl<T: PointeeSized> Ord for NonNull<T> {
    #[inline]
    #[allow(ambiguous_wide_pointer_comparisons)]
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_ptr().cmp(&other.as_ptr())
    }
}

#[stable(feature = "nonnull", since = "1.25.0")]
impl<T: PointeeSized> PartialOrd for NonNull<T> {
    #[inline]
    #[allow(ambiguous_wide_pointer_comparisons)]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.as_ptr().partial_cmp(&other.as_ptr())
    }
}

#[stable(feature = "nonnull", since = "1.25.0")]
impl<T: PointeeSized> hash::Hash for NonNull<T> {
    #[inline]
    fn hash<H: hash::Hasher>(&self, state: &mut H) {
        self.as_ptr().hash(state)
    }
}

#[stable(feature = "nonnull", since = "1.25.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: PointeeSized> From<&mut T> for NonNull<T> {
    /// 把 `&mut T` 转换为 `NonNull<T>`。
    ///
    /// 这个转换是安全且不会失败的，因为引用不可能是空的。
    #[inline]
    fn from(r: &mut T) -> Self {
        NonNull::from_mut(r)
    }
}

#[stable(feature = "nonnull", since = "1.25.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: PointeeSized> From<&T> for NonNull<T> {
    /// 把 `&T` 转换为 `NonNull<T>`。
    ///
    /// 这个转换是安全且不会失败的，因为引用不可能是空的。
    #[inline]
    fn from(r: &T) -> Self {
        NonNull::from_ref(r)
    }
}
