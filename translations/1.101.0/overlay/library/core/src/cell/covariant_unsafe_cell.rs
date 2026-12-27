use crate::cell::UnsafeCell;
use crate::fmt;
use crate::ops::CoerceUnsized;
use crate::ptr::{self, NonNull};

/// [`UnsafeCell`] 的**协**变版本（类型参数能按某个方向替换时，包起来后仍能按同一方向替换）。
#[unstable(feature = "covariant_unsafe_cell", issue = "159735")]
#[repr(transparent)]
#[rustc_pub_transparent]
// Implementation note:
//
// We could make `CovariantUnsafeCell` be the canonical lang item and make `UnsafeCell` a wrapper
// over it, with `PhantomData<*mut T>`. That would however be a huge compiler change, without clear
// benefit.
//
// As such, `CovariantUnsafeCell` is wrapping `UnsafeCell` instead. It is a lang-item only to
// hardcode its variance to be **co**variant in `T`, even though it is wrapping `UnsafeCell` which
// is **in**variant in `T`.
#[lang = "covariant_unsafe_cell"]
pub struct CovariantUnsafeCell<#[rustc_assert_variance(covariant)] T: ?Sized>(UnsafeCell<T>);

#[unstable(feature = "covariant_unsafe_cell", issue = "159735")]
impl<T: ?Sized> !Sync for CovariantUnsafeCell<T> {}

impl<T> CovariantUnsafeCell<T> {
    /// 创建一个新的 `CovariantUnsafeCell`，用它包住指定的值。
    ///
    /// 凡是通过 `&CovariantUnsafeCell<T>` 访问内部值，都必须使用 `unsafe` 代码。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(covariant_unsafe_cell)]
    /// use std::cell::CovariantUnsafeCell;
    ///
    /// let uc = CovariantUnsafeCell::new(5);
    /// ```
    #[unstable(feature = "covariant_unsafe_cell", issue = "159735")]
    #[rustc_const_unstable(feature = "covariant_unsafe_cell", issue = "159735")]
    #[inline(always)]
    pub const fn new(value: T) -> CovariantUnsafeCell<T> {
        CovariantUnsafeCell(UnsafeCell::new(value))
    }

    /// 取出里面的值，同时消耗这个单元（取完后不能再使用原单元）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(covariant_unsafe_cell)]
    /// use std::cell::CovariantUnsafeCell;
    ///
    /// let uc = CovariantUnsafeCell::new(5);
    ///
    /// let five = uc.into_inner();
    /// ```
    #[inline(always)]
    #[unstable(feature = "covariant_unsafe_cell", issue = "159735")]
    #[rustc_const_unstable(feature = "covariant_unsafe_cell", issue = "159735")]
    pub const fn into_inner(self) -> T {
        self.0.into_inner()
    }
}

impl<T: ?Sized> CovariantUnsafeCell<T> {
    /// 获取指向内部值的可变非空指针（不能是空地址，可用来读写该值）。
    ///
    /// 这个指针可以转成任何种类的指针。创建共享引用或可变引用时，
    /// 必须遵守别名规则（哪些引用或指针能指向同一份数据）。请看 [`UnsafeCell` 类型文档][the `UnsafeCell` type-level docs]，
    /// 其中有更多说明和注意事项。
    ///
    /// [the `UnsafeCell` type-level docs]: super::UnsafeCell#aliasing-rules
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(covariant_unsafe_cell)]
    /// use std::cell::CovariantUnsafeCell;
    /// use std::ptr::NonNull;
    ///
    /// let uc = CovariantUnsafeCell::new(5);
    ///
    /// let ptr: NonNull<i32> = uc.get();
    /// ```
    #[inline(always)]
    #[lint::as_ptr]
    #[lint::should_not_be_called_on_const_items]
    #[unstable(feature = "covariant_unsafe_cell", issue = "159735")]
    #[rustc_const_unstable(feature = "covariant_unsafe_cell", issue = "159735")]
    pub const fn get(&self) -> NonNull<T> {
        // We can just cast the pointer from `CovariantUnsafeCell<T>` to `T` because of
        // #[repr(transparent)].
        //
        // Note that this is also known to be allowed for user code as per
        // `#[rustc_pub_transparent]`.
        // SAFETY: the pointer is not null, as it comes from a reference
        unsafe { NonNull::new_unchecked(ptr::from_ref(self).cast_mut() as *mut T) }
    }

    /// 返回指向内部数据的可变引用（可读写的引用）。
    ///
    /// 这个调用会对 `CovariantUnsafeCell` 进行可变借用。编译器在编译时检查借用，
    /// 保证我们拿到的是唯一的引用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(covariant_unsafe_cell)]
    /// use std::cell::CovariantUnsafeCell;
    ///
    /// let mut c = CovariantUnsafeCell::new(5);
    /// *c.get_mut() += 1;
    ///
    /// assert_eq!(*c.get_mut(), 6);
    /// ```
    #[inline(always)]
    #[unstable(feature = "covariant_unsafe_cell", issue = "159735")]
    #[rustc_const_unstable(feature = "covariant_unsafe_cell", issue = "159735")]
    pub const fn get_mut(&mut self) -> &mut T {
        self.0.get_mut()
    }

    /// 获取指向内部值的可变指针（可用来读写该值）。
    /// 与 [`get`] 不同，这个函数接收的是裸指针（不受普通引用规则检查的指针）。
    /// 这样就不用创建临时引用。
    ///
    /// 这个指针可以转成任何种类的指针。创建共享引用或可变引用时，
    /// 必须遵守别名规则（哪些引用或指针能指向同一份数据）。请看 [`UnsafeCell` 类型文档][the `UnsafeCell` type-level docs]，
    /// 其中有更多说明和注意事项。
    ///
    /// [`get`]: CovariantUnsafeCell::get()
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 要分步初始化（逐步填入数据）`CovariantUnsafeCell`，必须使用 `raw_get`，
    /// 因为调用 `get` 得先创建一个指向未初始化数据的引用：
    ///
    /// ```
    /// #![feature(covariant_unsafe_cell)]
    /// use std::cell::CovariantUnsafeCell;
    /// use std::mem::MaybeUninit;
    ///
    /// let m = MaybeUninit::<CovariantUnsafeCell<i32>>::uninit();
    /// unsafe { CovariantUnsafeCell::raw_get(m.as_ptr()).write(5); }
    /// // avoid below which references to uninitialized data
    /// // unsafe { CovariantUnsafeCell::get(&*m.as_ptr()).write(5); }
    /// let uc = unsafe { m.assume_init() };
    ///
    /// assert_eq!(uc.into_inner(), 5);
    /// ```
    #[inline(always)]
    #[unstable(feature = "covariant_unsafe_cell", issue = "159735")]
    #[rustc_const_unstable(feature = "covariant_unsafe_cell", issue = "159735")]
    pub const fn raw_get(this: *const Self) -> *mut T {
        // We can just cast the pointer from `UnsafeCell<T>` to `T` because of
        // #[repr(transparent)].
        //
        // Note that this is also known to be allowed for user code as per
        // `#[rustc_pub_transparent]`.
        this as *const T as *mut T
    }
}

#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: CoerceUnsized<U>, U> CoerceUnsized<CovariantUnsafeCell<U>> for CovariantUnsafeCell<T> {}

#[unstable(feature = "covariant_unsafe_cell", issue = "159735")]
impl<T: ?Sized> fmt::Debug for CovariantUnsafeCell<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CovariantUnsafeCell").finish_non_exhaustive()
    }
}
