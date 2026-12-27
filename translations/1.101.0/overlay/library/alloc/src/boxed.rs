//! 用于在堆（程序可按需申请空间的内存区域）上分配空间的 `Box<T>` 类型。
//!
//! 在 Rust 里，[`Box<T>`]（常简称为“盒子”）提供了最简单的
//! 堆分配方式。盒子拥有这块内存，也就是由它负责管理。
//! 盒子离开作用域（它在代码中可用的范围）时，里面的值会被销毁。盒子还保证，
//! 分配的空间绝不会超过 `isize::MAX` 字节。
//!
//! # <a id="examples"></a>示例
//!
//! 创建一个 [`Box`]，把一个值从栈（函数运行时用来存放临时数据的空间）移到堆上：
//!
//! ```
//! let val: u8 = 5;
//! let boxed: Box<u8> = Box::new(val);
//! ```
//!
//! 通过[解引用][dereferencing]（用指针取到它所指的值），把一个值从 [`Box`] 移回栈上：
//!
//! ```
//! let boxed: Box<u8> = Box::new(5);
//! let val: u8 = *boxed;
//! ```
//!
//! 创建一个递归数据结构（能一层一层套用自身类型的结构）：
//!
//! ```
//! # #[allow(dead_code)]
//! #[derive(Debug)]
//! enum List<T> {
//!     Cons(T, Box<List<T>>),
//!     Nil,
//! }
//!
//! let list: List<i32> = List::Cons(1, Box::new(List::Cons(2, Box::new(List::Nil))));
//! println!("{list:?}");
//! ```
//!
//! 这会打印 `Cons(1, Cons(2, Nil))`。
//!
//! 递归结构必须借助盒子存放内部的递归部分。比如，如果 `Cons`
//! 按下面的样子定义：
//!
//! ```compile_fail,E0072
//! # enum List<T> {
//! Cons(T, List<T>),
//! # }
//! ```
//!
//! 这样写行不通。因为 `List` 的大小取决于
//! 列表里的元素个数，所以没法预先知道要给
//! `Cons` 分配多少内存。换用大小固定的 [`Box<T>`]，就能确定
//! 一个 `Cons` 需要多大的空间。
//!
//! # <a id="memory-layout"></a>内存布局
//!
//! 下面介绍内存布局（数据在内存里的摆放方式）。对于大小不为零的值，[`Box<T, A>`] 会用自己的 `A` 类型分配器（申请和归还内存的部件）来分配内存。
//! 在 `Box` 和用 `A` 分配出的裸指针（没有引用那样的安全保证的指针）之间，可以双向转换，但要满足以下条件：
//! - 按 [`size_of_val`] 的结果，指针所指的值大小不为零；
//! - 所指值的 [`Layout::for_value`] [*适合*](Allocator#memory-fitting) 这块内存；
//! - 按指针的元数据（地址之外的补充信息），所指的内容是一个有效的 `T` 值。
//!
//! 对于大小为零的值，[`Box<T, A>`] 可以使用任何满足对齐要求（地址必须是指定数的倍数）的非空指针（不是空地址的指针）。
//! 把 `A` 分配的零大小内存转成 `Box`，只要
//! 它对应的是一个有效的 `T` 值，这种转换就在内存安全上没有问题。不过，这样做可能造成内存泄漏（该归还的内存没归还），因为
//! [`Box`] 的析构函数（销毁值时负责清理的函数）不会调用 [`deallocate`](Allocator::deallocate)
//! 来释放为大小为零的值分配的内存。建议改用 [`ptr::dangling`]。
//!
//! 同样，从 `Box` 拿到裸指针后，若要手动释放它指向的内存，
//! 所指的值必须大小不为零。因为大小为零的值用的指针，
//! 可能根本不是这个分配器给的。建议
//! 把 [`Box::into_raw_with_allocator`] 和 [`Box::from_raw_in`] 配对使用，而不是
//! 自己手动释放。
//!
//! 注意，即使是 [`Global`] 分配器，也不一定会用悬空指针（不指向可用内存的指针）来表示
//! 大小为零的分配，虽然*大多数*实现确实会这么做。
//!
//! 只要 `T: Sized`（T 的大小在编译时就已知），`Box<T>` 就保证
//! 只用一个指针表示，而且和 C 指针的 ABI（编译后的代码如何表示和传递数据的约定）兼容
//! （也就是和 C 的 `T*` 类型兼容）。因此，如果有用 extern "C" 声明的
//! Rust 函数要供 C 代码调用，就可以
//! 在这些 Rust 函数里使用 `Box<T>` 类型，而在 C 那边用 `T*` 作为
//! 对应的类型。比如，下面这个 C 头文件（供其他代码查看声明的文件）
//! 声明了两个函数，分别用来创建和销毁一个 `Foo` 类型的
//! 值：
//!
//! ```c
//! /* C header */
//!
//! /* Returns ownership to the caller */
//! struct Foo* foo_new(void);
//!
//! /* Takes ownership from the caller; no-op when invoked with null */
//! void foo_delete(struct Foo*);
//! ```
//!
//! 这两个函数可以用下面的 Rust 代码来实现。在这里，
//! C 中的 `struct Foo*` 类型在 Rust 里写成 `Box<Foo>`，
//! 这样就能表达由谁负责管理这个值。还要注意，有一个参数允许传入空指针：
//! 它是 `foo_delete` 的参数，在 Rust 里写成 `Option<Box<Foo>>`（可以有值，也可以没有值），因为 `Box<Foo>`
//! 不能是空指针。
//!
//! ```
//! #[repr(C)]
//! pub struct Foo;
//!
//! #[unsafe(no_mangle)]
//! pub extern "C" fn foo_new() -> Box<Foo> {
//!     Box::new(Foo)
//! }
//!
//! #[unsafe(no_mangle)]
//! pub extern "C" fn foo_delete(_: Option<Box<Foo>>) {}
//! ```
//!
//! 虽然 `Box<T>` 和 C 指针的表示方式及 C ABI 都相同，
//! 但这不代表可以随便把一个 `T*` 转成 `Box<T>`，
//! 并指望它正常工作。`Box<T>` 值一定是完全满足对齐要求的
//! 非空指针。此外，`Box<T>` 的析构函数会尝试
//! 用全局分配器（为整个程序分配和释放内存的部件）释放这个值。通常最好的做法是，
//! 只在指针符合下面这个条件时才用 `Box<T>`：
//! 它来自全局分配器。
//!
//! **重要。** 至少现在，应该避免在下面这种情况下使用
//! `Box<T>`：函数是在 C 里定义的，却是
//! 从 Rust 调用的。这种情况下，Rust 的类型要照着 C 的类型写。
//! 两边的类型应尽量一致。如果用 `Box<T>` 这样的类型去配 C 中定义的
//! 普通 `T*`，可能导致未定义行为（Rust 不规定会发生什么）。
//! 详见 [rust-lang/unsafe-code-guidelines#198][ucg#198]。
//!
//! # <a id="considerations-for-unsafe-code"></a>不安全代码的注意事项
//!
//! **提醒：下面是不安全代码（有些安全条件要由程序员自己保证的代码）的注意事项，不是正式规范。内容还可能改变。
//! 今后也可能放宽这些限制！这里只是简单概括了
//! 编译器（把源代码转成可运行程序的工具）目前采用的规则。**
//!
//! `Box<T>` 和 `&mut T` 的别名规则（能否通过不同的指针或引用访问同一份数据）相同。`Box<T>`
//! 要求能独占访问盒子里的数据。从盒子派生出的裸指针，
//! 一旦盒子被用来修改里面的值、被移走，或被借用为 `&mut T`，
//! 就不能再用。想了解在不安全代码里怎样使用盒子，可以看
//! [rust-lang/unsafe-code-guidelines#326][ucg#326]。
//!
//! # <a id="editions"></a>版次（可选用的 Rust 语言规则）
//!
//! Rust 2021 版次里，数组（长度固定的一组同类型值）的 `IntoIterator`（让数据能被逐项取出的约定）实现有一项特殊处理。
//! 具体做法见[这里][array]。后来才发现，类似的
//! 临时办法也得用在盒装切片（装在盒子里的一段连续数据）上。Rust 2024 版次加上了这项处理。
//!
//! 具体来说，所有版次都给 `Box<[T]>` 实现了 `IntoIterator`。
//! 但在早期版次里，某些对盒装切片的 `into_iter()` 调用会改用切片本身的实现。这里的“早期”指的是
//! Rust 2024 之前的版次：
//!
//! ```rust,edition2021
//! // Rust 2015, 2018, and 2021:
//!
//! # #![allow(boxed_slice_into_iter)] // override our `deny(warnings)`
//! let boxed_slice: Box<[i32]> = vec![0; 3].into_boxed_slice();
//!
//! // This creates a slice iterator, producing references to each value.
//! for item in boxed_slice.into_iter().enumerate() {
//!     let (i, x): (usize, &i32) = item;
//!     println!("boxed_slice[{i}] = {x}");
//! }
//!
//! // The `boxed_slice_into_iter` lint suggests this change for future compatibility:
//! for item in boxed_slice.iter().enumerate() {
//!     let (i, x): (usize, &i32) = item;
//!     println!("boxed_slice[{i}] = {x}");
//! }
//!
//! // You can explicitly iterate a boxed slice by value using `IntoIterator::into_iter`
//! for item in IntoIterator::into_iter(boxed_slice).enumerate() {
//!     let (i, x): (usize, i32) = item;
//!     println!("boxed_slice[{i}] = {x}");
//! }
//! ```
//!
//! 和数组的实现一样，这里以后也可能取消这项特殊处理。
//! 为了让代码保持兼容，最好别依赖这项随版次变化的行为，
//! 以免换用将来的编译器版本时受这个差异影响。
//!
//! [ucg#198]: https://github.com/rust-lang/unsafe-code-guidelines/issues/198
//! [ucg#326]: https://github.com/rust-lang/unsafe-code-guidelines/issues/326
//! [dereferencing]: core::ops::Deref
//! [`Box::<T>::from_raw(value)`]: Box::from_raw
//! [`Global`]: crate::alloc::Global
//! [`Layout`]: crate::alloc::Layout
//! [`Layout::for_value(&*value)`]: crate::alloc::Layout::for_value
//! [valid]: ptr#safety

#![stable(feature = "rust1", since = "1.0.0")]

use core::borrow::{Borrow, BorrowMut};
use core::clone::CloneToUninit;
use core::cmp::Ordering;
use core::error::{self, Error};
use core::fmt;
use core::future::Future;
use core::hash::{Hash, Hasher};
use core::marker::{PhantomData, Tuple, Unsize};
#[cfg(not(no_global_oom_handling))]
use core::mem::MaybeUninit;
use core::mem::{self, SizedTypeProperties};
use core::ops::{
    AsyncFn, AsyncFnMut, AsyncFnOnce, CoerceUnsized, Coroutine, CoroutineState, Deref, DerefMut,
    DerefPure, DispatchFromDyn, LegacyReceiver,
};
#[cfg(not(no_global_oom_handling))]
use core::ops::{Residual, Try};
use core::pin::{Pin, PinSafePointer};
use core::ptr::{self, NonNull};
use core::task::{Context, Poll};

#[cfg(not(no_global_oom_handling))]
use crate::alloc::handle_alloc_error;
use crate::alloc::{AllocError, Allocator, AllocatorNightly, Global, Layout, StaticAllocator};
use crate::raw_vec::RawVec;
#[cfg(not(no_global_oom_handling))]
use crate::str::from_boxed_utf8_unchecked_in;

/// 与类型转换有关的 `Box<_>` 实现，如 `From`、`downcast` 等。
mod convert;
/// `Box<_>` 中与迭代器（可以逐项取出数据的工具）有关的实现。
mod iter;
/// [`ThinBox`] 的实现。
mod thin;

#[stable(feature = "boxed_array_value_iter", since = "1.99.0")]
pub use iter::BoxedArrayIntoIter;
#[unstable(feature = "thin_box", issue = "92791")]
pub use thin::ThinBox;

/// 这是个内部封装（用一个类型把两样东西包在一起），用来装 `Box` 里的指针和 `PhantomData`（不占空间的类型标记）。
/// 这个类型本身没有特殊含义。之所以需要它，只是因为
/// `Box` 的内存布局（各部分在内存里怎么摆放）直接写死在编译器里，而且如果把
/// 自动 trait（满足条件就会自动实现的约定）的实现移到 `Box` 上，就会造成回归（让原本可用的代码出问题，见 #162850）。
#[repr(transparent)]
struct BoxRaw<T: ?Sized> {
    pointer: NonNull<T>,
    _marker: PhantomData<T>,
}

unsafe impl<T: ?Sized + Send> Send for BoxRaw<T> {}
unsafe impl<T: ?Sized + Sync> Sync for BoxRaw<T> {}
impl<T: ?Sized + core::panic::UnwindSafe> core::panic::UnwindSafe for BoxRaw<T> {}
impl<T: ?Sized, U: ?Sized> CoerceUnsized<BoxRaw<U>> for BoxRaw<T> where T: Unsize<U> {}
impl<T: ?Sized, U: ?Sized> DispatchFromDyn<BoxRaw<U>> for BoxRaw<T> where T: Unsize<U> {}

impl<T: ?Sized> BoxRaw<T> {
    /// # <a id="safety"></a>安全要求
    /// `ptr` 必须是非空指针（不是空地址的指针）。
    #[inline]
    const unsafe fn new_unchecked(ptr: *mut T) -> Self {
        // SAFETY: Upheld by the caller
        unsafe { BoxRaw { pointer: NonNull::new_unchecked(ptr), _marker: PhantomData } }
    }

    #[inline]
    const fn cast<U>(self) -> BoxRaw<U> {
        BoxRaw { pointer: self.pointer.cast(), _marker: PhantomData }
    }

    #[inline]
    const fn as_non_null_ptr(self) -> NonNull<T> {
        self.pointer
    }

    #[inline]
    const fn as_ptr(self) -> *mut T {
        self.pointer.as_ptr()
    }

    #[inline]
    #[cfg(not(no_global_oom_handling))]
    const fn dangling() -> Self
    where
        T: Sized,
    {
        BoxRaw { pointer: NonNull::dangling(), _marker: PhantomData }
    }
}

impl<T: ?Sized> Clone for BoxRaw<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: ?Sized> Copy for BoxRaw<T> {}

#[expect(ineffective_unstable_trait_impl, reason = "See #164109")]
#[unstable(feature = "box_internals", issue = "none")]
impl<T: ?Sized> From<BoxRaw<T>> for NonNull<T> {
    fn from(value: BoxRaw<T>) -> Self {
        value.as_non_null_ptr()
    }
}

/// 一种指针类型。它独自拥有堆（按需申请内存的区域）上那块存放 `T` 值的内存。
///
/// 更多细节请看[模块文档](self)。
#[lang = "owned_box"]
#[fundamental]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_insignificant_dtor]
#[doc(search_unbox)]
// The declaration of the `Box` struct must be kept in sync with the
// compiler or ICEs will happen.
pub struct Box<
    #[rustc_assert_variance(covariant)] T: ?Sized,
    #[stable(feature = "allocator_api", since = "1.100.0")] A: Allocator = Global,
>(BoxRaw<T>, A);

/// 单态函数（不按不同类型生成多个版本），用于分配一个尚未写入初始值的 `Box`。
#[inline]
// The is a separate function to avoid doing it in every generic version, but it
// looks small to the mir inliner (particularly in panic=abort) so leave it to
// the backend to decide whether pulling it in everywhere is worth doing.
#[rustc_no_mir_inline]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[cfg(not(no_global_oom_handling))]
#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
const fn box_new_uninit(layout: Layout) -> *mut u8 {
    if layout.size() == 0 {
        return layout.dangling_ptr().as_ptr();
    }
    match Global.allocate(layout) {
        Ok(ptr) => ptr.as_mut_ptr(),
        Err(_) => handle_alloc_error(layout),
    }
}

/// 给 `vec!` 用的辅助函数。
///
/// 这个函数做的是不安全操作（有些安全条件要自己保证），却必须标成安全的，否则 `vec!` 就不能使用它。
#[doc(hidden)]
#[unstable(feature = "liballoc_internals", issue = "none")]
#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
#[inline(always)]
#[cfg(not(no_global_oom_handling))]
#[rustc_diagnostic_item = "box_assume_init_into_vec_unsafe"]
pub const fn box_assume_init_into_vec_unsafe<T, const N: usize>(
    b: Box<MaybeUninit<[T; N]>>,
) -> crate::vec::Vec<T> {
    // SAFETY: Technically not, but this can't be
    // called stably except in ways we control.
    unsafe { (b.assume_init() as Box<[T]>).into_vec() }
}

impl<T> Box<T> {
    /// 在堆（按需申请内存的区域）上分配空间，再把 `x` 放进去。
    ///
    /// 如果 `T` 的大小为零，就不会真的分配内存。
    /// 详细说明见[内存布局][memory layout]一节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let five = Box::new(5);
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    #[cfg(not(no_global_oom_handling))]
    #[inline(always)]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[rustc_diagnostic_item = "box_new"]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    pub fn new(x: T) -> Self {
        // This is `Box::new_uninit` but inlined to avoid build time regressions.
        let ptr = box_new_uninit(<T as SizedTypeProperties>::LAYOUT) as *mut T;
        // Nothing below can panic so we do not have to worry about deallocating `ptr`.
        // SAFETY: we just allocated the box to store `x`.
        unsafe { core::intrinsics::write_via_move(ptr, x) };
        // SAFETY: we just initialized the memory `ptr` points to.
        unsafe { mem::transmute(ptr) }
    }

    /// 创建一个新盒子，里面的内容未初始化（还不能当作有效值来读）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut five = Box::<u32>::new_uninit();
    /// // Deferred initialization:
    /// five.write(5);
    /// let five = unsafe { five.assume_init() };
    ///
    /// assert_eq!(*five, 5)
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "new_uninit", since = "1.82.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    #[must_use]
    #[inline(always)]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    pub const fn new_uninit() -> Box<mem::MaybeUninit<T>> {
        // This is the same as `Self::new_uninit_in(Global)`, but manually inlined (just like
        // `Box::new`).

        // SAFETY:
        // - If `allocate` succeeds, the returned pointer exactly matches what `Box` needs.
        unsafe { mem::transmute(box_new_uninit(<T as SizedTypeProperties>::LAYOUT)) }
    }

    /// 创建一个新的 `Box`。内容仍算未初始化（还不能当作有效值来读），不过内存
    /// 里的每个字节都填成了 `0`。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let zero = Box::<u32>::new_zeroed();
    /// let zero = unsafe { zero.assume_init() };
    ///
    /// assert_eq!(*zero, 0)
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "new_zeroed_alloc", since = "1.92.0")]
    #[must_use]
    pub fn new_zeroed() -> Box<mem::MaybeUninit<T>> {
        Self::new_zeroed_in(Global)
    }

    /// 创建一个新的 `Pin<Box<T>>`。如果 `T` 没有实现 [`Unpin`]（即使固定后也允许移动的标记），
    /// `x` 就会被固定（留在内存中的同一个位置），不能再移走。
    ///
    /// 也可以分两步创建并固定 `Box`。`Box::pin(x)`
    /// 和 <code>[Box::into_pin]\([Box::new]\(x))</code> 的效果相同。以下情况可以考虑使用
    /// [`into_pin`](Box::into_pin)：你已经有一个 `Box<T>`，或者你想
    /// 不用 [`Box::new`]，换一种方式创建固定的 `Box`。
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "pin", since = "1.33.0")]
    #[must_use]
    #[inline(always)]
    pub fn pin(x: T) -> Pin<Box<T>> {
        Box::new(x).into()
    }

    /// 在堆（按需申请内存的区域）上分配空间，再把 `x` 放进去。
    /// 如果分配失败，就返回错误。
    ///
    /// 如果 `T` 的大小为零，就不会真的分配内存。
    /// 详细说明见[内存布局][memory layout]一节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// let five = Box::try_new(5)?;
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new(x: T) -> Result<Self, AllocError> {
        Self::try_new_in(x, Global)
    }

    /// 在堆（按需申请内存的区域）上创建一个新盒子，内容未初始化（还不能当作有效值来读）。
    /// 如果分配失败，就返回错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// let mut five = Box::<u32>::try_new_uninit()?;
    /// // Deferred initialization:
    /// five.write(5);
    /// let five = unsafe { five.assume_init() };
    ///
    /// assert_eq!(*five, 5);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new_uninit() -> Result<Box<mem::MaybeUninit<T>>, AllocError> {
        Box::try_new_uninit_in(Global)
    }

    /// 创建一个新的 `Box`。内容仍算未初始化（还不能当作有效值来读），不过内存
    /// 在堆（按需申请内存的区域）上，而且每个字节都填成了 `0`。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// let zero = Box::<u32>::try_new_zeroed()?;
    /// let zero = unsafe { zero.assume_init() };
    ///
    /// assert_eq!(*zero, 0);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new_zeroed() -> Result<Box<mem::MaybeUninit<T>>, AllocError> {
        Box::try_new_zeroed_in(Global)
    }
}

impl<T, A: Allocator> Box<T, A> {
    /// 用指定的分配器（申请和归还内存的部件）申请内存，再把 `x` 放进去。
    ///
    /// 如果 `T` 的大小为零，就不会真的分配内存。
    /// 详细说明见[内存布局][memory layout]一节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::alloc::System;
    ///
    /// let five = Box::new_in(5, System);
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "allocator_api", since = "1.100.0")]
    #[must_use]
    #[inline]
    pub fn new_in(x: T, alloc: A) -> Self {
        let mut boxed = Self::new_uninit_in(alloc);
        boxed.write(x);
        // SAFETY: Initialised by the above.
        unsafe { boxed.assume_init() }
    }

    /// 用指定的分配器（申请和归还内存的部件）申请内存，再把 `x` 放进去。
    /// 如果分配失败，就返回错误。
    ///
    /// 如果 `T` 的大小为零，就不会真的分配内存。
    /// 详细说明见[内存布局][memory layout]一节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::alloc::System;
    ///
    /// let five = Box::try_new_in(5, System)?;
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new_in(x: T, alloc: A) -> Result<Self, AllocError> {
        let mut boxed = Self::try_new_uninit_in(alloc)?;
        boxed.write(x);
        // SAFETY: Initialised by the above.
        unsafe { Ok(boxed.assume_init()) }
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新盒子。内容未初始化（还不能当作有效值来读）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::alloc::System;
    ///
    /// let mut five = Box::<u32, _>::new_uninit_in(System);
    /// // Deferred initialization:
    /// five.write(5);
    /// let five = unsafe { five.assume_init() };
    ///
    /// assert_eq!(*five, 5)
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[cfg(not(no_global_oom_handling))]
    #[must_use]
    pub fn new_uninit_in(alloc: A) -> Box<mem::MaybeUninit<T>, A> {
        let layout = Layout::new::<mem::MaybeUninit<T>>();
        // NOTE: Prefer match over unwrap_or_else since closure sometimes not inlineable.
        // That would make code size bigger.
        match Box::try_new_uninit_in(alloc) {
            Ok(m) => m,
            Err(_) => handle_alloc_error(layout),
        }
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新盒子。内容未初始化（还不能当作有效值来读）。
    /// 如果分配失败，就返回错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::alloc::System;
    ///
    /// let mut five = Box::<u32, _>::try_new_uninit_in(System)?;
    /// // Deferred initialization:
    /// five.write(5);
    /// let five = unsafe { five.assume_init() };
    ///
    /// assert_eq!(*five, 5);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn try_new_uninit_in(alloc: A) -> Result<Box<mem::MaybeUninit<T>, A>, AllocError> {
        let ptr = if T::IS_ZST {
            NonNull::dangling()
        } else {
            let layout = Layout::new::<mem::MaybeUninit<T>>();
            alloc.allocate(layout)?.cast()
        };
        // SAFETY: Pointer is nonnull and matches the allocator.
        unsafe { Ok(Box::from_raw_in(ptr.as_ptr(), alloc)) }
    }

    /// 创建一个新的 `Box`。内容仍算未初始化（还不能当作有效值来读），不过内存
    /// 由指定的分配器（申请和归还内存的部件）提供，每个字节都填成了 `0`。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::alloc::System;
    ///
    /// let zero = Box::<u32, _>::new_zeroed_in(System);
    /// let zero = unsafe { zero.assume_init() };
    ///
    /// assert_eq!(*zero, 0)
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[cfg(not(no_global_oom_handling))]
    #[must_use]
    pub fn new_zeroed_in(alloc: A) -> Box<mem::MaybeUninit<T>, A> {
        let layout = Layout::new::<mem::MaybeUninit<T>>();
        // NOTE: Prefer match over unwrap_or_else since closure sometimes not inlineable.
        // That would make code size bigger.
        match Box::try_new_zeroed_in(alloc) {
            Ok(m) => m,
            Err(_) => handle_alloc_error(layout),
        }
    }

    /// 创建一个新的 `Box`。内容仍算未初始化（还不能当作有效值来读），不过内存
    /// 由指定的分配器（申请和归还内存的部件）提供，每个字节都填成了 `0`。
    /// 如果分配失败，就返回错误。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::alloc::System;
    ///
    /// let zero = Box::<u32, _>::try_new_zeroed_in(System)?;
    /// let zero = unsafe { zero.assume_init() };
    ///
    /// assert_eq!(*zero, 0);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn try_new_zeroed_in(alloc: A) -> Result<Box<mem::MaybeUninit<T>, A>, AllocError> {
        let ptr = if T::IS_ZST {
            NonNull::dangling()
        } else {
            let layout = Layout::new::<mem::MaybeUninit<T>>();
            alloc.allocate_zeroed(layout)?.cast()
        };
        // SAFETY: Pointer is nonnull and matches the allocator.
        unsafe { Ok(Box::from_raw_in(ptr.as_ptr(), alloc)) }
    }

    /// 创建一个新的 `Pin<Box<T, A>>`。如果 `T` 没有实现 [`Unpin`]（即使固定后也允许移动的标记），
    /// `x` 就会被固定（留在内存中的同一个位置），不能再移走。
    ///
    /// 也可以分两步创建并固定 `Box`。`Box::pin_in(x, alloc)`
    /// 和 <code>[Box::into_pin]\([Box::new_in]\(x, alloc))</code> 的效果相同。以下情况可以考虑使用
    /// [`into_pin`](Box::into_pin)：你已经有一个 `Box<T, A>`，或者你想
    /// 不用 [`Box::new_in`]，换一种方式创建固定的 `Box`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    /// use std::alloc::System;
    ///
    /// let x = Box::pin_in(1, System);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[must_use]
    #[inline(always)]
    pub fn pin_in(x: T, alloc: A) -> Pin<Self>
    where
        A: StaticAllocator,
    {
        Self::into_pin(Self::new_in(x, alloc))
    }

    /// 消耗 `Box`（调用后不能再用原来的盒子），并返回里面的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(box_into_inner)]
    ///
    /// let c = Box::new(5);
    ///
    /// assert_eq!(Box::into_inner(c), 5);
    /// ```
    #[unstable(feature = "box_into_inner", issue = "80437")]
    #[inline]
    pub fn into_inner(boxed: Self) -> T {
        *boxed
    }

    /// 消耗 `Box`（调用后不能再用原来的盒子），并返回里面的值和分配器（申请和归还内存的部件）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(box_into_inner_with_allocator)]
    ///
    /// let c = Box::new(5);
    /// let (inner, a) = Box::into_inner_with_allocator(c);
    ///
    /// assert_eq!(inner, 5);
    /// ```
    #[unstable(feature = "box_into_inner_with_allocator", issue = "166276")]
    #[inline]
    pub fn into_inner_with_allocator(boxed: Self) -> (T, A) {
        // SAFETY: Nonnull points to an unique allocation of an initialised `T`.
        // We are however still responsible for the memory owned by the pointer,
        // so we should drop it.
        unsafe {
            let (raw, alloc) = Box::into_non_null_with_allocator(boxed);
            let inner = raw.read();
            drop(Box::from_non_null_in(raw.cast_uninit(), &alloc));
            (inner, alloc)
        }
    }

    /// 消耗 `Box`（调用后不能再用原来的盒子），但不释放它分到的内存。返回里面的值和一个新的 `Box`。
    /// 新盒子指向原来放那个值的内存。那块内存现在是未初始化的（不能当作有效值来读）。
    ///
    /// 可以配合 [`write`](Box::write) 复用这块内存，
    /// 先后把多个值装进盒子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let c = Box::new(5);
    ///
    /// // take the value out of the box
    /// let (value, uninit) = Box::take(c);
    /// assert_eq!(value, 5);
    ///
    /// // reuse the box for a second value
    /// let c = Box::write(uninit, 6);
    /// assert_eq!(*c, 6);
    /// ```
    #[stable(feature = "box_take", since = "1.100.0")]
    pub fn take(boxed: Self) -> (T, Box<mem::MaybeUninit<T>, A>) {
        // SAFETY: Reading out an initialised value & leaving behind a
        // box with uninit contents.
        unsafe {
            let (raw, alloc) = Box::into_non_null_with_allocator(boxed);
            let value = raw.read();
            let uninit = Box::from_non_null_in(raw.cast_uninit(), alloc);
            (value, uninit)
        }
    }

    /// 对盒子里的值做映射（用函数把原值换成结果）。能复用原先的内存就复用。
    ///
    /// 把盒子里的值传给 `f`，再把得到的结果装进盒子返回。
    ///
    /// 注意：这里用的是关联函数（通过类型名来调用的函数），所以要写成
    /// `Box::map(b, f)`，而不能写成 `b.map(f)`。这样做是为了
    /// 避免和里面的数据类型的方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let b = Box::new(7);
    /// let new = Box::map(b, |i| i + 7);
    /// assert_eq!(*new, 14);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "smart_pointer_map", since = "1.100.0")]
    pub fn map<U>(this: Self, f: impl FnOnce(T) -> U) -> Box<U, A> {
        let (value, allocation) = Box::take(this);
        let (raw, alloc) = Box::into_non_null_with_allocator(allocation);
        if size_of::<T>() == size_of::<U>() && align_of::<T>() == align_of::<U>() {
            // SAFETY: We checked that the memory requirements are the same for both types
            // and `raw` is already a valid pointer for the requisite memory.
            let allocation = unsafe { Box::from_non_null_in(raw.cast::<MaybeUninit<U>>(), alloc) };
            Box::write(allocation, f(value))
        } else {
            if size_of::<T>() != 0 {
                // SAFETY: `raw` isn't dangling since it points to a non-zero-sized
                // allocation and is never used again after this point.
                unsafe { alloc.deallocate(raw.cast(), Layout::for_value(&value)) }
            }
            Box::new_in(f(value), alloc)
        }
    }

    /// 尝试对盒子里的值做映射（用函数把原值换成结果）。能复用原先的内存就复用。
    ///
    /// 把盒子里的值传给 `f`。如果操作成功，
    /// 就把结果也装进盒子返回。
    ///
    /// 注意：这里用的是关联函数（通过类型名来调用的函数），所以要写成
    /// `Box::try_map(b, f)`，而不能写成 `b.try_map(f)`。这样做是为了
    /// 避免和里面的数据类型的方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(smart_pointer_try_map)]
    ///
    /// let b = Box::new(7);
    /// let new = Box::try_map(b, u32::try_from).unwrap();
    /// assert_eq!(*new, 7);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "smart_pointer_try_map", issue = "144419")]
    pub fn try_map<R>(
        this: Self,
        f: impl FnOnce(T) -> R,
    ) -> <R::Residual as Residual<Box<R::Output, A>>>::TryType
    where
        R: Try,
        R::Residual: Residual<Box<R::Output, A>>,
    {
        let (value, allocation) = Box::take(this);
        let (raw, alloc) = Box::into_non_null_with_allocator(allocation);
        if size_of::<T>() == size_of::<R::Output>() && align_of::<T>() == align_of::<R::Output>() {
            let allocation =
                // SAFETY: We checked that the memory requirements are the same for both types
                // and `raw` is already a valid pointer for the requisite memory.
                unsafe { Box::from_non_null_in(raw.cast::<MaybeUninit<R::Output>>(), alloc) };
            try { Box::write(allocation, f(value)?) }
        } else {
            if size_of::<T>() != 0 {
                // SAFETY: `raw` isn't dangling since it points to a non-zero-sized
                // allocation and is never used again after this point.
                unsafe { alloc.deallocate(raw.cast(), Layout::for_value(&value)) }
            }
            try { Box::new_in(f(value)?, alloc) }
        }
    }
}

impl<T: ?Sized + CloneToUninit> Box<T> {
    /// 在堆（按需申请内存的区域）上分配空间，再把 `src` 克隆（复制）到那里。
    ///
    /// 如果 `src` 的大小为零，就不会真的分配内存。
    /// 详细说明见[内存布局][memory layout]一节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clone_from_ref)]
    ///
    /// let hello: Box<str> = Box::clone_from_ref("hello");
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "clone_from_ref", issue = "149075")]
    #[must_use]
    #[inline]
    pub fn clone_from_ref(src: &T) -> Box<T> {
        Box::clone_from_ref_in(src, Global)
    }

    /// 在堆（按需申请内存的区域）上分配空间，再把 `src` 克隆（复制）到那里。如果分配失败，就返回错误。
    ///
    /// 如果 `src` 的大小为零，就不会真的分配内存。
    /// 详细说明见[内存布局][memory layout]一节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clone_from_ref)]
    ///
    /// let hello: Box<str> = Box::try_clone_from_ref("hello")?;
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    #[unstable(feature = "clone_from_ref", issue = "149075")]
    //#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_clone_from_ref(src: &T) -> Result<Box<T>, AllocError> {
        Box::try_clone_from_ref_in(src, Global)
    }
}

impl<T: ?Sized + CloneToUninit, A: Allocator> Box<T, A> {
    /// 用指定的分配器（申请和归还内存的部件）申请内存，再把 `src` 克隆（复制）到那里。
    ///
    /// 如果 `src` 的大小为零，就不会真的分配内存。
    /// 详细说明见[内存布局][memory layout]一节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clone_from_ref)]
    ///
    /// use std::alloc::System;
    ///
    /// let hello: Box<str, System> = Box::clone_from_ref_in("hello", System);
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "clone_from_ref", issue = "149075")]
    //#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[must_use]
    #[inline]
    pub fn clone_from_ref_in(src: &T, alloc: A) -> Box<T, A> {
        let layout = Layout::for_value::<T>(src);
        match Box::try_clone_from_ref_in(src, alloc) {
            Ok(bx) => bx,
            Err(_) => handle_alloc_error(layout),
        }
    }

    /// 用指定的分配器（申请和归还内存的部件）申请内存，再把 `src` 克隆（复制）到那里。如果分配失败，就返回错误。
    ///
    /// 如果 `src` 的大小为零，就不会真的分配内存。
    /// 详细说明见[内存布局][memory layout]一节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clone_from_ref)]
    ///
    /// use std::alloc::System;
    ///
    /// let hello: Box<str, System> = Box::try_clone_from_ref_in("hello", System)?;
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    #[unstable(feature = "clone_from_ref", issue = "149075")]
    //#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_clone_from_ref_in(src: &T, alloc: A) -> Result<Box<T, A>, AllocError> {
        struct DeallocDropGuard<'a, A: Allocator>(Layout, &'a A, NonNull<u8>);
        impl<'a, A: Allocator> Drop for DeallocDropGuard<'a, A> {
            fn drop(&mut self) {
                let &mut DeallocDropGuard(layout, alloc, ptr) = self;
                // SAFETY: `ptr` was allocated by `*alloc` with layout `layout`
                unsafe {
                    alloc.deallocate(ptr, layout);
                }
            }
        }
        let layout = Layout::for_value::<T>(src);
        let (ptr, guard) = if layout.size() == 0 {
            (layout.dangling_ptr(), None)
        } else {
            // Safety: layout is non-zero-sized
            let ptr = alloc.allocate(layout)?.cast();
            (ptr, Some(DeallocDropGuard(layout, &alloc, ptr)))
        };
        let ptr = ptr.as_ptr();
        // SAFETY: `*ptr` is newly allocated (or a ZST), correctly aligned to
        // `align_of_val(src)`, and is valid for writes for `size_of_val(src)`.
        // If this panics, then `guard` will deallocate for us (if allocation occuured)
        unsafe {
            <T as CloneToUninit>::clone_to_uninit(src, ptr);
        }
        // Defuse the deallocate guard
        core::mem::forget(guard);
        // SAFETY: We just initialized `*ptr` as a clone of `src`
        Ok(unsafe { Box::from_raw_in(ptr.with_metadata_of(src), alloc) })
    }
}

impl<T> Box<[T]> {
    /// 创建一个新的盒装切片（用盒子管理的一段连续同类型数据）。内容未初始化（还不能当作有效值来读）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut values = Box::<[u32]>::new_uninit_slice(3);
    /// // Deferred initialization:
    /// values[0].write(1);
    /// values[1].write(2);
    /// values[2].write(3);
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [1, 2, 3])
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "new_uninit", since = "1.82.0")]
    #[must_use]
    pub fn new_uninit_slice(len: usize) -> Box<[mem::MaybeUninit<T>]> {
        // SAFETY: `len` is exactly the capacity of this `RawVec`.
        unsafe { RawVec::with_capacity(len).into_box(len) }
    }

    /// 创建一个新的盒装切片（用盒子管理的一段连续同类型数据）。内容仍算未初始化（还不能当作有效值来读），不过内存
    /// 里的每个字节都填成了 `0`。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let values = Box::<[u32]>::new_zeroed_slice(3);
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [0, 0, 0])
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "new_zeroed_alloc", since = "1.92.0")]
    #[must_use]
    pub fn new_zeroed_slice(len: usize) -> Box<[mem::MaybeUninit<T>]> {
        // SAFETY: `len` is exactly the capacity of this `RawVec`.
        unsafe { RawVec::with_capacity_zeroed(len).into_box(len) }
    }

    /// 创建一个新的盒装切片（用盒子管理的一段连续同类型数据）。内容未初始化（还不能当作有效值来读）。如果内存
    /// 分配失败，就返回错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// let mut values = Box::<[u32]>::try_new_uninit_slice(3)?;
    /// // Deferred initialization:
    /// values[0].write(1);
    /// values[1].write(2);
    /// values[2].write(3);
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [1, 2, 3]);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new_uninit_slice(len: usize) -> Result<Box<[mem::MaybeUninit<T>]>, AllocError> {
        let ptr = if T::IS_ZST || len == 0 {
            NonNull::dangling()
        } else {
            let layout = match Layout::array::<mem::MaybeUninit<T>>(len) {
                Ok(l) => l,
                Err(_) => return Err(AllocError),
            };
            Global.allocate(layout)?.cast()
        };
        // SAFETY: `ptr` was just allocated with `Global` with the layout for an array of length
        // `len`, and the layout creation would have failed if `len` overflowed an isize.
        // `into_box` is sound to call since `len` corresponds to the length of the just-created
        // `RawVec`.
        unsafe { Ok(RawVec::from_raw_parts_in(ptr.as_ptr(), len, Global).into_box(len)) }
    }

    /// 创建一个新的盒装切片（用盒子管理的一段连续同类型数据）。内容仍算未初始化（还不能当作有效值来读），不过内存
    /// 里的每个字节都填成了 `0`。如果分配失败，就返回错误。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// let values = Box::<[u32]>::try_new_zeroed_slice(3)?;
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [0, 0, 0]);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new_zeroed_slice(len: usize) -> Result<Box<[mem::MaybeUninit<T>]>, AllocError> {
        let ptr = if T::IS_ZST || len == 0 {
            NonNull::dangling()
        } else {
            let layout = match Layout::array::<mem::MaybeUninit<T>>(len) {
                Ok(l) => l,
                Err(_) => return Err(AllocError),
            };
            Global.allocate_zeroed(layout)?.cast()
        };
        // SAFETY: `ptr` was just allocated with `Global` with the layout for an array of length
        // `len`, and the layout creation would have failed if `len` overflowed an isize.
        // `into_box` is sound to call since `len` corresponds to the length of the just-created
        // `RawVec`.
        unsafe { Ok(RawVec::from_raw_parts_in(ptr.as_ptr(), len, Global).into_box(len)) }
    }
}

impl<T, A: Allocator> Box<[T], A> {
    /// 用指定的分配器（申请和归还内存的部件）创建一个新的盒装切片（用盒子管理的一段连续同类型数据）。内容未初始化（还不能当作有效值来读）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::alloc::System;
    ///
    /// let mut values = Box::<[u32], _>::new_uninit_slice_in(3, System);
    /// // Deferred initialization:
    /// values[0].write(1);
    /// values[1].write(2);
    /// values[2].write(3);
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [1, 2, 3])
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[must_use]
    pub fn new_uninit_slice_in(len: usize, alloc: A) -> Box<[mem::MaybeUninit<T>], A> {
        // SAFETY: `len` is exactly the capacity of this `RawVec`.
        unsafe { RawVec::with_capacity_in(len, alloc).into_box(len) }
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新的盒装切片（用盒子管理的一段连续同类型数据）。内容未初始化（还不能当作有效值来读），
    /// 但内存里的每个字节都填成了 `0`。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::alloc::System;
    ///
    /// let values = Box::<[u32], _>::new_zeroed_slice_in(3, System);
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [0, 0, 0])
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[must_use]
    pub fn new_zeroed_slice_in(len: usize, alloc: A) -> Box<[mem::MaybeUninit<T>], A> {
        // SAFETY: `len` is exactly the capacity of this `RawVec`.
        unsafe { RawVec::with_capacity_zeroed_in(len, alloc).into_box(len) }
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新的盒装切片（用盒子管理的一段连续同类型数据）。内容未初始化（还不能当作有效值来读）。如果内存
    /// 分配失败，就返回错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::alloc::System;
    ///
    /// let mut values = Box::<[u32], _>::try_new_uninit_slice_in(3, System)?;
    /// // Deferred initialization:
    /// values[0].write(1);
    /// values[1].write(2);
    /// values[2].write(3);
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [1, 2, 3]);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new_uninit_slice_in(
        len: usize,
        alloc: A,
    ) -> Result<Box<[mem::MaybeUninit<T>], A>, AllocError> {
        let ptr = if T::IS_ZST || len == 0 {
            NonNull::dangling()
        } else {
            let layout = match Layout::array::<mem::MaybeUninit<T>>(len) {
                Ok(l) => l,
                Err(_) => return Err(AllocError),
            };
            alloc.allocate(layout)?.cast()
        };
        // SAFETY: `ptr` was just allocated with `alloc` with the layout for an array of length
        // `len`, and the layout creation would have failed if `len` overflowed an isize.
        // `into_box` is sound to call since `len` corresponds to the length of the just-created
        // `RawVec`.
        unsafe { Ok(RawVec::from_raw_parts_in(ptr.as_ptr(), len, alloc).into_box(len)) }
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新的盒装切片（用盒子管理的一段连续同类型数据）。内容未初始化（还不能当作有效值来读），不过内存
    /// 里的每个字节都填成了 `0`。如果分配失败，就返回错误。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::alloc::System;
    ///
    /// let values = Box::<[u32], _>::try_new_zeroed_slice_in(3, System)?;
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [0, 0, 0]);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new_zeroed_slice_in(
        len: usize,
        alloc: A,
    ) -> Result<Box<[mem::MaybeUninit<T>], A>, AllocError> {
        let ptr = if T::IS_ZST || len == 0 {
            NonNull::dangling()
        } else {
            let layout = match Layout::array::<mem::MaybeUninit<T>>(len) {
                Ok(l) => l,
                Err(_) => return Err(AllocError),
            };
            alloc.allocate_zeroed(layout)?.cast()
        };
        // SAFETY: `ptr` was just allocated with `alloc` with the layout for an array of length
        // `len`, and the layout creation would have failed if `len` overflowed an isize.
        // `into_box` is sound to call since `len` corresponds to the length of the just-created
        // `RawVec`.
        unsafe { Ok(RawVec::from_raw_parts_in(ptr.as_ptr(), len, alloc).into_box(len)) }
    }

    /// 把盒装切片（用盒子管理的一段连续数据）转成盒装数组（用盒子管理的一组长度固定的同类型值）。
    ///
    /// 这个操作不重新分配内存，只是把切片里的同一段数据改按数组类型使用。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `self.len()` 不等于 `N`，就把原来的 `Box<[T]>` 装进 `Err` 变体（在这里代表失败的那种结果）返回。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(alloc_slice_into_array)]
    /// let box_slice: Box<[i32]> = Box::new([1, 2, 3]);
    ///
    /// let box_array: Box<[i32; 3]> = box_slice.into_array().unwrap();
    /// ```
    #[unstable(feature = "alloc_slice_into_array", issue = "148082")]
    #[inline]
    pub fn into_array<const N: usize>(self) -> Result<Box<[T; N], A>, Self> {
        if self.len() == N {
            let (ptr, alloc) = Self::into_raw_with_allocator(self);
            let ptr = ptr as *mut [T; N];

            // SAFETY: The underlying array of a slice has the exact same layout as an actual array `[T; N]` if `N` is equal to the slice's length.
            let me = unsafe { Box::from_raw_in(ptr, alloc) };
            Ok(me)
        } else {
            Err(self)
        }
    }
}

impl<T, A: Allocator> Box<mem::MaybeUninit<T>, A> {
    /// 转换成 `Box<T, A>`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 和 [`MaybeUninit::assume_init`] 一样，
    /// 调用者必须保证盒子里的值
    /// 确实已经初始化（已经放入可以正常读取的值）。
    /// 如果内容还没完全初始化就调用这个方法，
    /// 就会立刻发生未定义行为（Rust 不规定会发生什么）。
    ///
    /// [`MaybeUninit::assume_init`]: mem::MaybeUninit::assume_init
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut five = Box::<u32>::new_uninit();
    /// // Deferred initialization:
    /// five.write(5);
    /// let five: Box<u32> = unsafe { five.assume_init() };
    ///
    /// assert_eq!(*five, 5)
    /// ```
    #[stable(feature = "new_uninit", since = "1.82.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    #[inline(always)]
    pub const unsafe fn assume_init(self) -> Box<T, A> {
        // This is used in the `vec!` macro, so we optimize for minimal IR generation
        // even in debug builds.
        // SAFETY: `Box<T>` and `Box<MaybeUninit<T>>` have the same layout.
        unsafe { core::intrinsics::transmute_unchecked(self) }
    }

    /// 写入值，然后转换成 `Box<T, A>`。
    ///
    /// 这个方法转换盒子的方式和 [`Box::assume_init`] 类似，不过
    /// 会先把 `value` 写进去，再做转换。这样就不会把没初始化的内容当作有效值，所以是安全的。
    /// 在某些情况下，这个方法可能让程序跑得更快，因为
    /// 编译器（把源代码转成可运行程序的工具）或许能优化从栈（函数存放临时数据的空间）复制值的过程。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let big_box = Box::<[usize; 1024]>::new_uninit();
    ///
    /// let mut array = [0; 1024];
    /// for (i, place) in array.iter_mut().enumerate() {
    ///     *place = i;
    /// }
    ///
    /// // The optimizer may be able to elide this copy, so previous code writes
    /// // to heap directly.
    /// let big_box = Box::write(big_box, array);
    ///
    /// for (i, x) in big_box.iter().enumerate() {
    ///     assert_eq!(*x, i);
    /// }
    /// ```
    #[stable(feature = "box_uninit_write", since = "1.87.0")]
    #[inline]
    pub fn write(mut boxed: Self, value: T) -> Box<T, A> {
        // SAFETY: Writing initialises the boxed value.
        unsafe {
            (*boxed).write(value);
            boxed.assume_init()
        }
    }
}

impl<T, A: Allocator> Box<[mem::MaybeUninit<T>], A> {
    /// 转换成 `Box<[T], A>`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 和 [`MaybeUninit::assume_init`] 一样，
    /// 调用者必须保证里面的所有值
    /// 确实已经初始化（已经放入可以正常读取的值）。
    /// 如果内容还没完全初始化就调用这个方法，
    /// 就会立刻发生未定义行为（Rust 不规定会发生什么）。
    ///
    /// [`MaybeUninit::assume_init`]: mem::MaybeUninit::assume_init
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut values = Box::<[u32]>::new_uninit_slice(3);
    /// // Deferred initialization:
    /// values[0].write(1);
    /// values[1].write(2);
    /// values[2].write(3);
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [1, 2, 3])
    /// ```
    #[stable(feature = "new_uninit", since = "1.82.0")]
    #[inline]
    pub unsafe fn assume_init(self) -> Box<[T], A> {
        let (raw, alloc) = Box::into_raw_with_allocator(self);
        // SAFETY: Upheld by caller.
        unsafe { Box::from_raw_in(raw as *mut [T], alloc) }
    }
}

impl<T: ?Sized> Box<T> {
    /// 用裸指针（不带普通引用的安全保证的指针）创建一个盒子。
    ///
    /// 调用这个函数后，裸指针的所有权（负责管理它的资格）会交给
    /// 返回的 `Box`。具体来说，`Box` 的析构函数（销毁值时负责清理的函数）会调用
    /// `T` 的析构函数，然后释放分配的内存。要保证这两步安全，
    /// 当初分配这块内存时，就必须遵守
    /// `Box` 采用的[内存布局][memory layout]（数据在内存里的摆放方式）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数是不安全的（调用者要自己保证安全条件），因为用错了可能引发
    /// 内存问题。其中一种是重复释放（同一块内存被释放两次）。
    /// 拿同一个裸指针调用这个函数两次，就可能出现这种情况。
    ///
    /// 详细的安全要求见[内存布局][memory layout]一节。那一节还
    /// 给出了碰到内存分配大小为零这种特殊情况时
    /// 该怎么正确处理的建议。
    ///
    /// 特别要注意：如果 [`size_of_val`] 给出的所指值大小
    /// 不为零，裸指针就必须指向下面这个分配器分配的内存块：
    /// [`Global`] 全局分配器（为整个程序分配和释放内存的部件）。
    /// 如果所指的值大小为零，那么裸指针可以是任意一个
    /// 满足对齐要求（地址必须是指定数的倍数）的非空指针（不是空地址的指针），比如 [`ptr::dangling`] 给出的指针。
    ///
    /// 注意，[不安全代码的注意事项][considerations for unsafe code]适用于所有 `Box<T>` 值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 把先前转成裸指针的 `Box` 重新建起来。
    /// 这里先用 [`Box::into_raw`] 把盒子转成裸指针：
    /// ```
    /// let x = Box::new(5);
    /// let ptr = Box::into_raw(x);
    /// let x = unsafe { Box::from_raw(ptr) };
    /// ```
    /// 用全局分配器从头手动创建一个 `Box`：
    /// ```
    /// use std::alloc::{alloc, Layout};
    ///
    /// unsafe {
    ///     let ptr = alloc(Layout::new::<i32>()) as *mut i32;
    ///     // In general .write is required to avoid attempting to destruct
    ///     // the (uninitialized) previous contents of `ptr`, though for this
    ///     // simple example `*ptr = 5` would have worked as well.
    ///     ptr.write(5);
    ///     let x = Box::from_raw(ptr);
    /// }
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    /// [considerations for unsafe code]: self#considerations-for-unsafe-code
    #[stable(feature = "box_raw", since = "1.4.0")]
    #[inline]
    #[must_use = "call `drop(Box::from_raw(ptr))` if you intend to drop the `Box`"]
    pub unsafe fn from_raw(raw: *mut T) -> Self {
        // SAFETY: Upheld by caller.
        unsafe { Self::from_raw_in(raw, Global) }
    }

    /// 用 `NonNull` 指针（保证不是空地址的指针）创建一个盒子。
    ///
    /// 调用这个函数后，`NonNull` 指针的所有权（负责管理它的资格）会交给
    /// 返回的 `Box`。具体来说，`Box` 的析构函数（销毁值时负责清理的函数）会调用
    /// `T` 的析构函数，然后释放分配的内存。要保证这两步安全，
    /// 当初分配这块内存时，就必须遵守
    /// `Box` 采用的[内存布局][memory layout]（数据在内存里的摆放方式）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数是不安全的（调用者要自己保证安全条件），因为用错了可能引发
    /// 内存问题。其中一种是重复释放（同一块内存被释放两次）。
    /// 拿同一个 `NonNull` 指针调用这个函数两次，就可能出现这种情况。
    ///
    /// 详细的安全要求见[内存布局][memory layout]一节。那一节还
    /// 给出了碰到内存分配大小为零这种特殊情况时
    /// 该怎么正确处理的建议。
    ///
    /// 特别要注意：如果 [`size_of_val`] 给出的所指值大小
    /// 不为零，裸指针（不带普通引用的安全保证的指针）就必须指向下面这个分配器分配的内存块：
    /// [`Global`] 全局分配器（为整个程序分配和释放内存的部件）。
    /// 如果所指的值大小为零，那么裸指针可以是任意一个
    /// 满足对齐要求（地址必须是指定数的倍数）的指针，比如 [`NonNull::dangling`] 给出的指针。
    ///
    /// 注意，[不安全代码的注意事项][considerations for unsafe code]适用于所有 `Box<T>` 值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 把先前转成 `NonNull` 指针的 `Box` 重新建起来。
    /// 这里先用 [`Box::into_non_null`] 把盒子转成这种指针：
    /// ```
    /// let x = Box::new(5);
    /// let non_null = Box::into_non_null(x);
    /// let x = unsafe { Box::from_non_null(non_null) };
    /// ```
    /// 用全局分配器从头手动创建一个 `Box`：
    /// ```
    /// use std::alloc::{alloc, Layout};
    /// use std::ptr::NonNull;
    ///
    /// unsafe {
    ///     let non_null = NonNull::new(alloc(Layout::new::<i32>()).cast::<i32>())
    ///         .expect("alloc should have successfully allocated memory");
    ///     // In general .write is required to avoid attempting to destruct
    ///     // the (uninitialized) previous contents of `non_null`.
    ///     non_null.write(5);
    ///     let x = Box::from_non_null(non_null);
    /// }
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    /// [considerations for unsafe code]: self#considerations-for-unsafe-code
    #[stable(feature = "box_vec_non_null", since = "1.99.0")]
    #[inline]
    #[must_use = "call `drop(Box::from_non_null(ptr))` if you intend to drop the `Box`"]
    pub unsafe fn from_non_null(ptr: NonNull<T>) -> Self {
        // SAFETY: Upheld by caller.
        unsafe { Self::from_raw(ptr.as_ptr()) }
    }

    /// 消耗 `Box`（调用后不能再用原来的盒子），并返回盒子原先包着的裸指针（不带普通引用的安全保证的指针）。
    ///
    /// 返回的指针满足对齐要求（地址必须是指定数的倍数），也不是空指针。
    ///
    /// 调用这个函数后，要由调用者负责管理
    /// 先前由 `Box` 管理的内存。具体来说，
    /// 调用者应该正确销毁 `T` 并释放内存。这时要按
    /// `Box` 使用的[内存布局][memory layout]（数据在内存里的摆放方式）来处理。最省事的做法
    /// 是把裸指针转回一个 `Box`。可以用
    /// [`Box::from_raw`] 函数来转换，再由 `Box` 的析构函数（销毁值时负责清理的函数）
    /// 完成清理工作。
    ///
    /// 也可以通过 [`deallocate`] 手动释放指针所指的内存，
    /// 但只有指针所指的值大小不为零时才能这样做。这个大小要用
    /// [`size_of_val`] 来确认。如果大小为零，`Box` 可能是悬空指针（不指向可用内存的指针）。
    /// 详细说明见[内存布局][memory layout]一节。
    ///
    /// 注意：这里用的是关联函数（通过类型名来调用的函数），所以要写成
    /// `Box::into_raw(b)`，而不能写成 `b.into_raw()`。这样做是为了
    /// 避免和里面的数据类型的方法冲突。
    ///
    /// # <a id="examples"></a>示例
    /// 用 [`Box::from_raw`] 把裸指针转回 `Box`，
    /// 让盒子负责自动清理：
    /// ```
    /// let x = Box::new(String::from("Hello"));
    /// let ptr = Box::into_raw(x);
    /// let x = unsafe { Box::from_raw(ptr) };
    /// ```
    /// 手动清理时，自己调用析构函数，并释放
    /// 那块内存：
    /// ```
    /// use std::alloc::{dealloc, Layout};
    /// use std::ptr;
    ///
    /// let x = Box::new(String::from("Hello"));
    /// let ptr = Box::into_raw(x);
    /// unsafe {
    ///     ptr::drop_in_place(ptr);
    ///     dealloc(ptr as *mut u8, Layout::new::<String>());
    /// }
    /// ```
    /// 注意：这样做和下面的写法等效：
    /// ```
    /// let x = Box::new(String::from("Hello"));
    /// let ptr = Box::into_raw(x);
    /// unsafe {
    ///     drop(Box::from_raw(ptr));
    /// }
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    /// [`deallocate`]: Allocator::deallocate
    #[must_use = "losing the pointer will leak memory"]
    #[stable(feature = "box_raw", since = "1.4.0")]
    #[inline]
    pub fn into_raw(b: Self) -> *mut T {
        // Avoid `into_raw_with_allocator` as that interacts poorly with Miri's Stacked Borrows.
        let mut b = mem::ManuallyDrop::new(b);
        // We need to give Miri (specifically, Stacked Borrows) a chance to recognize this as a
        // safe-to-raw-pointer cast. To achieve this, we first create a mutable reference, and then
        // cast that to a raw pointer -- this cast is recognized by the aliasing model and leads to
        // a suitable retag.
        // It would be wrong for `into_raw_with_allocator` to do the same as that would induce
        // uniqueness assumptions (from the `&mut`) that we only want with the default allocator.
        (&mut **b) as *mut T
    }

    /// 消耗 `Box`（调用后不能再用原来的盒子），并返回盒子原先包着的 `NonNull` 指针（保证不是空地址的指针）。
    ///
    /// 返回的指针满足对齐要求（地址必须是指定数的倍数）。
    ///
    /// 调用这个函数后，要由调用者负责管理
    /// 先前由 `Box` 管理的内存。具体来说，
    /// 调用者应该正确销毁 `T` 并释放内存。这时要按
    /// `Box` 使用的[内存布局][memory layout]（数据在内存里的摆放方式）来处理。最省事的做法
    /// 是把 `NonNull` 指针转回一个 `Box`。可以用
    /// [`Box::from_non_null`] 函数来转换，再由 `Box` 的析构函数（销毁值时负责清理的函数）
    /// 完成清理工作。
    ///
    /// 也可以通过 [`deallocate`] 手动释放指针所指的内存，
    /// 但只有指针所指的值大小不为零时才能这样做。这个大小要用
    /// [`size_of_val`] 来确认。如果大小为零，`Box` 可能是悬空指针（不指向可用内存的指针）。
    /// 详细说明见[内存布局][memory layout]一节。
    ///
    /// 注意：这里用的是关联函数（通过类型名来调用的函数），所以要写成
    /// `Box::into_non_null(b)`，而不能写成 `b.into_non_null()`。
    /// 这样做是为了避免和里面的数据类型的方法冲突。
    ///
    /// # <a id="examples"></a>示例
    /// 用 [`Box::from_non_null`] 把 `NonNull` 指针转回 `Box`，
    /// 让盒子负责自动清理：
    /// ```
    /// let x = Box::new(String::from("Hello"));
    /// let non_null = Box::into_non_null(x);
    /// let x = unsafe { Box::from_non_null(non_null) };
    /// ```
    /// 手动清理时，自己调用析构函数，并释放
    /// 那块内存：
    /// ```
    /// use std::alloc::{dealloc, Layout};
    ///
    /// let x = Box::new(String::from("Hello"));
    /// let non_null = Box::into_non_null(x);
    /// unsafe {
    ///     non_null.drop_in_place();
    ///     dealloc(non_null.as_ptr().cast::<u8>(), Layout::new::<String>());
    /// }
    /// ```
    /// 注意：这样做和下面的写法等效：
    /// ```
    /// let x = Box::new(String::from("Hello"));
    /// let non_null = Box::into_non_null(x);
    /// unsafe {
    ///     drop(Box::from_non_null(non_null));
    /// }
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    /// [`deallocate`]: Allocator::deallocate
    #[must_use = "losing the pointer will leak memory"]
    #[stable(feature = "box_vec_non_null", since = "1.99.0")]
    #[inline]
    pub fn into_non_null(b: Self) -> NonNull<T> {
        // As of August 2026, we cannot utilize `Box::leak`
        // because whether or not you can reconstruct the `Box`
        // later using `Box::from_raw` or `Box::from_non_null` is
        // an open question.
        // SAFETY: `Box` is guaranteed to be non-null.
        unsafe { NonNull::new_unchecked(Self::into_raw(b)) }
    }
}

impl<T: ?Sized, A: Allocator> Box<T, A> {
    /// 用指定的分配器（申请和归还内存的部件）和一个裸指针（不带普通引用的安全保证的指针）创建盒子。
    ///
    /// 调用这个函数后，裸指针的所有权（负责管理它的资格）会交给
    /// 返回的 `Box`。具体来说，`Box` 的析构函数（销毁值时负责清理的函数）会调用
    /// `T` 的析构函数，并释放分配的内存。不过，
    /// [内存布局][memory layout]（数据在内存里的摆放方式）一节描述的情况除外。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数是不安全的（调用者要自己保证安全条件），因为用错了可能引发
    /// 内存问题。其中一种是重复释放（同一块内存被释放两次）。
    /// 拿同一个裸指针调用这个函数两次，就可能出现这种情况。
    ///
    /// 详细的安全要求见[内存布局][memory layout]一节。那一节还
    /// 给出了碰到内存分配大小为零这种特殊情况时
    /// 该怎么正确处理的建议。
    ///
    /// 特别要注意：如果 [`size_of_val`] 给出的所指值大小
    /// 不为零，裸指针就必须指向某块分配好的内存。负责分配这块内存的必须是
    /// 传入的分配器 `alloc`。
    /// 如果所指的值大小为零，那么裸指针可以是任意一个
    /// 满足对齐要求（地址必须是指定数的倍数）的非空指针（不是空地址的指针），比如 [`ptr::dangling`] 给出的指针。
    ///
    /// 注意，[不安全代码的注意事项][considerations for unsafe code]适用于所有 `Box<T, A>` 值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 把先前转成裸指针的 `Box` 重新建起来。
    /// 这里先用 [`Box::into_raw_with_allocator`] 把盒子转成裸指针：
    /// ```
    /// use std::alloc::System;
    ///
    /// let x = Box::new_in(5, System);
    /// let (ptr, alloc) = Box::into_raw_with_allocator(x);
    /// let x = unsafe { Box::from_raw_in(ptr, alloc) };
    /// ```
    /// 用系统分配器（使用操作系统提供的分配方式）从头手动创建一个 `Box`：
    /// ```
    /// #![feature(slice_ptr_get)]
    ///
    /// use std::alloc::{Allocator, Layout, System};
    ///
    /// unsafe {
    ///     let ptr = System.allocate(Layout::new::<i32>())?.as_mut_ptr() as *mut i32;
    ///     // In general .write is required to avoid attempting to destruct
    ///     // the (uninitialized) previous contents of `ptr`, though for this
    ///     // simple example `*ptr = 5` would have worked as well.
    ///     ptr.write(5);
    ///     let x = Box::from_raw_in(ptr, System);
    /// }
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    /// [considerations for unsafe code]: self#considerations-for-unsafe-code
    #[stable(feature = "allocator_api", since = "1.100.0")]
    #[inline]
    pub unsafe fn from_raw_in(raw: *mut T, alloc: A) -> Self {
        // SAFETY: Upheld by caller.
        Box(unsafe { BoxRaw::new_unchecked(raw) }, alloc)
    }

    /// 用指定的分配器（申请和归还内存的部件）和一个 `NonNull` 指针（保证不是空地址的指针）创建盒子。
    ///
    /// 调用这个函数后，`NonNull` 指针的所有权（负责管理它的资格）会交给
    /// 返回的 `Box`。具体来说，`Box` 的析构函数（销毁值时负责清理的函数）会调用
    /// `T` 的析构函数，并释放分配的内存。不过，
    /// [内存布局][memory layout]（数据在内存里的摆放方式）一节描述的情况除外。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数是不安全的（调用者要自己保证安全条件），因为用错了可能引发
    /// 内存问题。其中一种是重复释放（同一块内存被释放两次）。
    /// 拿同一个裸指针（不带普通引用的安全保证的指针）调用这个函数两次，就可能出现这种情况。
    ///
    /// 详细的安全要求见[内存布局][memory layout]一节。那一节还
    /// 给出了碰到内存分配大小为零这种特殊情况时
    /// 该怎么正确处理的建议。
    ///
    /// 特别要注意：如果 [`size_of_val`] 给出的所指值大小
    /// 不为零，裸指针就必须指向某块分配好的内存。负责分配这块内存的必须是
    /// 传入的分配器 `alloc`。
    /// 如果所指的值大小为零，那么裸指针可以是任意一个
    /// 满足对齐要求（地址必须是指定数的倍数）的指针，比如 [`NonNull::dangling`] 给出的指针。
    ///
    /// 注意，[不安全代码的注意事项][considerations for unsafe code]适用于所有 `Box<T, A>` 值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 把先前转成 `NonNull` 指针的 `Box` 重新建起来。
    /// 这里先用 [`Box::into_non_null_with_allocator`] 把盒子转成这种指针：
    /// ```
    /// use std::alloc::System;
    ///
    /// let x = Box::new_in(5, System);
    /// let (non_null, alloc) = Box::into_non_null_with_allocator(x);
    /// let x = unsafe { Box::from_non_null_in(non_null, alloc) };
    /// ```
    /// 用系统分配器（使用操作系统提供的分配方式）从头手动创建一个 `Box`：
    /// ```
    /// use std::alloc::{Allocator, Layout, System};
    ///
    /// unsafe {
    ///     let non_null = System.allocate(Layout::new::<i32>())?.cast::<i32>();
    ///     // In general .write is required to avoid attempting to destruct
    ///     // the (uninitialized) previous contents of `non_null`.
    ///     non_null.write(5);
    ///     let x = Box::from_non_null_in(non_null, System);
    /// }
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    /// [considerations for unsafe code]: self#considerations-for-unsafe-code
    #[stable(feature = "allocator_api", since = "1.100.0")]
    #[inline]
    pub unsafe fn from_non_null_in(raw: NonNull<T>, alloc: A) -> Self {
        // SAFETY: guaranteed by the caller.
        unsafe { Box::from_raw_in(raw.as_ptr(), alloc) }
    }

    /// 消耗 `Box`（调用后不能再用原来的盒子），并返回盒子原先包着的裸指针（不带普通引用的安全保证的指针）和分配器（申请和归还内存的部件）。
    ///
    /// 返回的指针满足对齐要求（地址必须是指定数的倍数），也不是空指针。
    ///
    /// 调用这个函数后，要由调用者负责管理
    /// 先前由 `Box` 管理的内存。具体来说，
    /// 调用者应该正确销毁 `T` 并释放内存。这时要按
    /// `Box` 使用的[内存布局][memory layout]（数据在内存里的摆放方式）来处理。最省事的做法
    /// 是把裸指针转回一个 `Box`。可以用
    /// [`Box::from_raw_in`] 函数来转换，再由 `Box` 的析构函数（销毁值时负责清理的函数）
    /// 完成清理工作。
    ///
    /// 也可以通过 [`deallocate`] 手动释放指针所指的内存，
    /// 但只有指针所指的值大小不为零时才能这样做。这个大小要用
    /// [`size_of_val`] 来确认。如果大小为零，`Box` 可能是悬空指针（不指向可用内存的指针）。
    /// 详细说明见[内存布局][memory layout]一节。
    ///
    /// 注意：这里用的是关联函数（通过类型名来调用的函数），所以要写成
    /// `Box::into_raw_with_allocator(b)`，而不能写成 `b.into_raw_with_allocator()`。
    /// 这样做是为了避免和里面的数据类型的方法冲突。
    ///
    /// # <a id="examples"></a>示例
    /// 用 [`Box::from_raw_in`] 把裸指针转回 `Box`，
    /// 让盒子负责自动清理：
    /// ```
    /// use std::alloc::System;
    ///
    /// let x = Box::new_in(String::from("Hello"), System);
    /// let (ptr, alloc) = Box::into_raw_with_allocator(x);
    /// let x = unsafe { Box::from_raw_in(ptr, alloc) };
    /// ```
    /// 手动清理时，自己调用析构函数（销毁值时负责清理的函数），并释放
    /// 那块内存：
    /// ```
    /// use std::alloc::{Allocator, Layout, System};
    /// use std::ptr::{self, NonNull};
    ///
    /// let x = Box::new_in(String::from("Hello"), System);
    /// let (ptr, alloc) = Box::into_raw_with_allocator(x);
    /// unsafe {
    ///     ptr::drop_in_place(ptr);
    ///     let non_null = NonNull::new_unchecked(ptr);
    ///     alloc.deallocate(non_null.cast(), Layout::new::<String>());
    /// }
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    /// [`deallocate`]: Allocator::deallocate
    #[must_use = "losing the pointer will leak memory"]
    #[stable(feature = "allocator_api", since = "1.100.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    #[inline]
    pub const fn into_raw_with_allocator(b: Self) -> (*mut T, A) {
        let mut b = mem::ManuallyDrop::new(b);
        // We carefully get the raw pointer out in a way that Miri's aliasing model understands what
        // is happening: using the primitive "deref" of `Box`. In case `A` is *not* `Global`, we
        // want *no* aliasing requirements here!
        // In case `A` *is* `Global`, this does not quite have the right behavior; `into_raw`
        // works around that.
        let ptr = &raw mut **b;
        // SAFETY: See above.
        let alloc = unsafe { ptr::read(&b.1) };
        (ptr, alloc)
    }

    /// 消耗 `Box`（调用后不能再用原来的盒子），并返回盒子原先包着的 `NonNull` 指针（保证不是空地址的指针）和分配器（申请和归还内存的部件）。
    ///
    /// 返回的指针满足对齐要求（地址必须是指定数的倍数）。
    ///
    /// 调用这个函数后，要由调用者负责管理
    /// 先前由 `Box` 管理的内存。具体来说，
    /// 调用者应该正确销毁 `T` 并释放内存。这时要按
    /// `Box` 使用的[内存布局][memory layout]（数据在内存里的摆放方式）来处理。最省事的做法
    /// 是把 `NonNull` 指针转回一个 `Box`。可以用
    /// [`Box::from_non_null_in`] 函数来转换，再由 `Box` 的析构函数完成
    /// 清理工作。
    ///
    /// 也可以通过 [`deallocate`] 手动释放指针所指的内存，
    /// 但只有指针所指的值大小不为零时才能这样做。这个大小要用
    /// [`size_of_val`] 来确认。如果大小为零，`Box` 可能是悬空指针（不指向可用内存的指针）。
    /// 详细说明见[内存布局][memory layout]一节。
    ///
    /// 注意：这里用的是关联函数（通过类型名来调用的函数），所以要写成
    /// `Box::into_non_null_with_allocator(b)`，而不是
    /// `b.into_non_null_with_allocator()`。这样做是为了
    /// 避免和里面的数据类型的方法冲突。
    ///
    /// # <a id="examples"></a>示例
    /// 用 `NonNull` 指针把 `Box` 转回来，
    /// 再用 [`Box::from_non_null_in`] 自动清理：
    /// ```
    /// use std::alloc::System;
    ///
    /// let x = Box::new_in(String::from("Hello"), System);
    /// let (non_null, alloc) = Box::into_non_null_with_allocator(x);
    /// let x = unsafe { Box::from_non_null_in(non_null, alloc) };
    /// ```
    /// 手动清理时，自己调用析构函数（销毁值时负责清理的函数），并释放
    /// 那块内存：
    /// ```
    /// use std::alloc::{Allocator, Layout, System};
    ///
    /// let x = Box::new_in(String::from("Hello"), System);
    /// let (non_null, alloc) = Box::into_non_null_with_allocator(x);
    /// unsafe {
    ///     non_null.drop_in_place();
    ///     alloc.deallocate(non_null.cast::<u8>(), Layout::new::<String>());
    /// }
    /// ```
    ///
    /// [memory layout]: self#memory-layout
    /// [`deallocate`]: Allocator::deallocate
    #[must_use = "losing the pointer will leak memory"]
    #[stable(feature = "allocator_api", since = "1.100.0")]
    #[inline]
    pub fn into_non_null_with_allocator(b: Self) -> (NonNull<T>, A) {
        let (ptr, alloc) = Box::into_raw_with_allocator(b);
        // SAFETY: `Box` is guaranteed to be non-null.
        unsafe { (NonNull::new_unchecked(ptr), alloc) }
    }

    /// 返回一个指向 `Box` 内容的原始可变指针（可以通过它修改数据）。
    ///
    /// 调用者必须保证 `Box` 的存活时间比这个函数返回的指针更长，
    /// 否则指针会变成悬空指针（不再指向可用内存的指针）。
    ///
    /// 按别名模型（多个引用或指针访问同一份数据时的规则），本方法保证
    /// 不会为底层内存创建引用，所以返回的指针
    /// 和 [`as_ptr`]、[`as_mut_ptr`]、[`as_non_null`] 的其他调用交替使用时，仍然有效。
    /// 注意，调用其他会为这块内存创建引用的方法
    /// 仍可能让这个指针失效。
    /// 下面的示例说明怎样利用这个保证。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 因为有上述别名保证，下面的代码是合法的：
    ///
    /// ```rust
    /// unsafe {
    ///     let mut b = Box::new(0);
    ///     let ptr1 = Box::as_mut_ptr(&mut b);
    ///     ptr1.write(1);
    ///     let ptr2 = Box::as_mut_ptr(&mut b);
    ///     ptr2.write(2);
    ///     // Notably, the write to `ptr2` did *not* invalidate `ptr1`:
    ///     ptr1.write(3);
    /// }
    /// ```
    ///
    /// [`as_mut_ptr`]: Self::as_mut_ptr
    /// [`as_ptr`]: Self::as_ptr
    /// [`as_non_null`]: Self::as_non_null
    #[must_use]
    #[stable(feature = "box_as_ptr", since = "1.98.0")]
    #[inline]
    #[lint::as_ptr]
    #[lint::never_returns_null_ptr]
    pub fn as_mut_ptr(b: &mut Self) -> *mut T {
        // This is a primitive deref, not going through `DerefMut`, and therefore not materializing
        // any references.
        &raw mut **b
    }

    /// 返回一个指向 `Box` 内容的原始指针（不带普通引用的安全保证的指针）。
    ///
    /// 调用者必须保证 `Box` 的存活时间比这个函数返回的指针更长，
    /// 否则指针会变成悬空指针（不再指向可用内存的指针）。
    ///
    /// 调用者还必须保证：不能通过这个指针，或从它派生出的其他指针，
    /// 往它（直接或间接）指向的内存里写数据。但在 `UnsafeCell` 内部的写入除外。
    /// 如果要修改 `Box` 的内容，请用 [`as_mut_ptr`]。
    ///
    /// 按别名模型（多个引用或指针访问同一份数据时的规则），本方法保证
    /// 不会为底层内存创建引用，所以返回的指针
    /// 和 [`as_ptr`]、[`as_mut_ptr`]、[`as_non_null`] 的其他调用交替使用时，仍然有效。
    /// 但要注意，调用其他会为内存创建可变引用的方法，
    /// 或向这块内存写入数据，仍可能让这个指针失效。
    /// 下面的示例说明怎样利用这个保证。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 因为有上述别名保证，下面的代码是合法的：
    ///
    /// ```rust
    /// unsafe {
    ///     let mut v = Box::new(0);
    ///     let ptr1 = Box::as_ptr(&v);
    ///     let ptr2 = Box::as_mut_ptr(&mut v);
    ///     let _val = ptr2.read();
    ///     // No write to this memory has happened yet, so `ptr1` is still valid.
    ///     let _val = ptr1.read();
    ///     // However, once we do a write...
    ///     ptr2.write(1);
    ///     // ... `ptr1` is no longer valid.
    ///     // This would be UB: let _val = ptr1.read();
    /// }
    /// ```
    ///
    /// [`as_mut_ptr`]: Self::as_mut_ptr
    /// [`as_ptr`]: Self::as_ptr
    /// [`as_non_null`]: Self::as_non_null
    #[must_use]
    #[stable(feature = "box_as_ptr", since = "1.98.0")]
    #[inline]
    #[lint::as_ptr]
    #[lint::never_returns_null_ptr]
    pub fn as_ptr(b: &Self) -> *const T {
        // This is a primitive deref, not going through `DerefMut`, and therefore not materializing
        // any references.
        &raw const **b
    }

    /// 返回一个指向 `Box` 内容的 `NonNull` 指针（保证不是空地址的指针）。
    ///
    /// 调用者必须保证 `Box` 的存活时间比这个函数返回的指针更长，
    /// 否则指针会变成悬空指针（不再指向可用内存的指针）。
    ///
    /// 按别名模型（多个引用或指针访问同一份数据时的规则），本方法保证
    /// 不会为底层内存创建引用，所以返回的指针
    /// 和 [`as_ptr`]、[`as_mut_ptr`]、[`as_non_null`] 的其他调用交替使用时，仍然有效。
    /// 注意，调用其他会为这块内存创建引用的方法
    /// 仍可能让这个指针失效。
    /// 下面的示例说明怎样利用这个保证。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 因为有上述别名保证，下面的代码是合法的：
    ///
    /// ```rust
    /// #![feature(box_as_non_null)]
    ///
    /// unsafe {
    ///     let mut b = Box::new(0);
    ///     let ptr1 = Box::as_non_null(&mut b);
    ///     ptr1.write(1);
    ///     let ptr2 = Box::as_non_null(&mut b);
    ///     ptr2.write(2);
    ///     // Notably, the write to `ptr2` did *not* invalidate `ptr1`:
    ///     ptr1.write(3);
    /// }
    /// ```
    ///
    /// [`as_mut_ptr`]: Self::as_mut_ptr
    /// [`as_ptr`]: Self::as_ptr
    /// [`as_non_null`]: Self::as_non_null
    #[must_use]
    #[unstable(feature = "box_as_non_null", issue = "157345")]
    #[lint::as_ptr]
    #[inline]
    pub fn as_non_null(b: &mut Self) -> NonNull<T> {
        // SAFETY: `Box` is guaranteed to be non-null.
        unsafe { NonNull::new_unchecked(Self::as_mut_ptr(b)) }
    }

    /// 返回一个指向底层分配器（负责申请和归还内存的部件）的引用。
    ///
    /// 注意：这里用的是关联函数（通过类型名来调用的函数），所以要写成
    /// `Box::allocator(&b)`，而不能写成 `b.allocator()`。这样做是为了
    /// 避免和里面的数据类型的方法冲突。
    #[stable(feature = "allocator_api", since = "1.100.0")]
    #[inline]
    pub fn allocator(b: &Self) -> &A {
        &b.1
    }

    /// 消耗并泄漏 `Box`（不再自动释放它的内存），然后返回一个可变引用（可以通过它修改数据），
    /// 类型为 `&'a mut T`。
    ///
    /// 注意：`T` 的存活时间必须长于选定的生命周期（引用允许使用的时间范围）`'a`。如果这个类型
    /// 只含有静态引用（整个程序运行期间都有效的引用），或者完全不含引用，就可以把生命周期选为
    /// `'static`（整个程序运行期间都有效）。
    ///
    /// 这个函数主要用于那些会一直保留到程序结束的数据，
    /// 也就是有意让其内存泄漏的情况。如果以后要释放内存，建议改用
    /// [`Box::into_raw`] 或 [`Box::into_non_null`]。要把这里返回的可变引用重新变回 `Box`（也就是“取消泄漏”），
    /// 把可变引用重新还原（例如调用 [`Box::from_raw`]），只有在分配器满足下述条件时才可行：
    /// 分配器必须是 `Global`。即使如此，这仍有些含糊（只有在特定情况下可行，
    /// 但许多看似无害的做法其实会导致未定义行为），所以
    /// 应该避免这种做法。
    ///
    /// 注意：这里用的是关联函数（通过类型名来调用的函数），所以要写成
    /// `Box::leak(b)`，而不能写成 `b.leak()`。这样做是为了
    /// 避免和里面的数据类型的方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 简单用法：
    ///
    /// ```
    /// let x = Box::new(41);
    /// let static_ref: &'static mut usize = Box::leak(x);
    /// *static_ref += 1;
    /// assert_eq!(*static_ref, 42);
    /// # // FIXME(https://github.com/rust-lang/miri/issues/3670):
    /// # // use -Zmiri-disable-leak-check instead of unleaking in tests meant to leak.
    /// # drop(unsafe { Box::from_raw(static_ref) });
    /// ```
    ///
    /// 未确定大小的数据：
    ///
    /// ```
    /// let x = vec![1, 2, 3].into_boxed_slice();
    /// let static_ref = Box::leak(x);
    /// static_ref[0] = 4;
    /// assert_eq!(*static_ref, [4, 2, 3]);
    /// # // FIXME(https://github.com/rust-lang/miri/issues/3670):
    /// # // use -Zmiri-disable-leak-check instead of unleaking in tests meant to leak.
    /// # drop(unsafe { Box::from_raw(static_ref) });
    /// ```
    #[stable(feature = "box_leak", since = "1.26.0")]
    #[inline]
    pub fn leak<'a>(b: Self) -> &'a mut T
    where
        A: 'a,
    {
        let (ptr, alloc) = Box::into_raw_with_allocator(b);
        mem::forget(alloc);
        // SAFETY: Pointer is valid and unique.
        unsafe { &mut *ptr }
    }

    /// 把 `Box<T>` 转成 `Pin<Box<T>>`。如果 `T` 没有实现 [`Unpin`]（即使固定后也允许移动的标记），
    /// `*boxed` 就会被固定在内存中的同一个位置，不能再移动。
    ///
    /// 这个转换不会在堆上分配内存，而且会在原处完成。
    ///
    /// 也可以通过 [`From`] 来完成这种转换。
    ///
    /// 创建并固定一个 `Box`，也可以写成 <code>Box::into_pin([Box::new]\(x))</code>
    /// 还可以用更简短的写法 <code>[Box::pin]\(x)</code>。
    /// `into_pin` 方法适用于已经有一个 `Box<T>`，或者想
    /// 用不同于 [`Box::new`] 的方式创建并固定一个 `Box`。
    ///
    /// # <a id="notes"></a>注意
    ///
    /// 不建议 crate（Rust 代码包）添加类似 `From<Box<T>> for Pin<T>` 的实现，
    /// 因为调用 `Pin::from` 时会出现歧义（不清楚该选哪个实现）。
    /// 下面展示了这种不合适的实现。
    ///
    /// ```compile_fail
    /// # use std::pin::Pin;
    /// struct Foo; // A type defined in this crate.
    /// impl From<Box<()>> for Pin<Foo> {
    ///     fn from(_: Box<()>) -> Pin<Foo> {
    ///         Pin::new(Foo)
    ///     }
    /// }
    ///
    /// let foo = Box::new(());
    /// let bar = Pin::from(foo);
    /// ```
    #[stable(feature = "box_into_pin", since = "1.63.0")]
    pub fn into_pin(boxed: Self) -> Pin<Self>
    where
        A: StaticAllocator,
    {
        // SAFETY: It's not possible to move or replace the insides of a
        // `Pin<Box<T>>` when `T: !Unpin`, so it's safe to pin it directly
        // so long as the allocator promises to not break the pinning invariants.
        unsafe { Pin::new_unchecked(boxed) }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<#[may_dangle] T: ?Sized, A: Allocator> Drop for Box<T, A> {
    #[inline]
    fn drop(&mut self) {
        // the T in the Box is dropped by the compiler before the destructor is run

        let ptr = self.0;

        // SAFETY: The construction site of the unsized box had ensured for us that the
        // allocation was made with a valid layout (the size does not overflow an isize,
        // possibly because the size of the type is 0).
        let layout = unsafe { Layout::for_value_raw(ptr.as_ptr()) };
        if layout.size() != 0 {
            // SAFETY: Any nonzero allocation would have been created with the allocator
            // of this box and `layout` would fit that allocation. We also are the only ones
            // responsible for doing this deallocation and know that the pointer must be valid.
            unsafe {
                self.1.deallocate(From::from(ptr.cast()), layout);
            }
        }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Default> Default for Box<T> {
    /// 创建一个 `Box<T>`，里面放 `T` 的 `Default` 值（默认值）。
    #[inline]
    fn default() -> Self {
        let mut x: Box<mem::MaybeUninit<T>> = Box::new_uninit();

        // SAFETY: `x` is valid for writing and has the same layout as `T`.
        // If `T::default()` panics, dropping `x` will just deallocate the Box as `MaybeUninit<T>`
        // does not have a destructor.
        //
        // We use `ptr::write` as `MaybeUninit::write` creates
        // extra stack copies of `T` in debug mode.
        //
        // See https://github.com/rust-lang/rust/issues/136043 for more context.
        unsafe { ptr::write(&raw mut *x as *mut T, T::default()) };
        // SAFETY: `x` was just initialized above.
        unsafe { x.assume_init() }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<T> Default for Box<[T]> {
    /// 在 `Box` 里创建一个空的 `[T]`。
    #[inline]
    fn default() -> Self {
        let ptr: BoxRaw<[T]> = BoxRaw::<[T; 0]>::dangling();
        // SAFETY: `[T; 0]` is a ZST, for which `dangling` is valid to turn into a `Box`,
        // even after unsize coercion.
        Box(ptr, Global)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "default_box_extra", since = "1.17.0")]
impl Default for Box<str> {
    #[inline]
    fn default() -> Self {
        // SAFETY:
        // - `[u8; 0]` is a ZST, for which `dangling` is valid to turn into a `Box`
        // - Casting `[u8]` to `str` is correct
        // - The empty byte slice is valid UTF-8
        let ptr: BoxRaw<str> = unsafe {
            let bytes: BoxRaw<[u8]> = BoxRaw::<[u8; 0]>::dangling();
            BoxRaw::new_unchecked(bytes.as_ptr() as *mut str)
        };
        Box(ptr, Global)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "pin_default_impls", since = "1.91.0")]
impl<T> Default for Pin<Box<T>>
where
    T: ?Sized,
    Box<T>: Default,
{
    #[inline]
    fn default() -> Self {
        Box::into_pin(Box::<T>::default())
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
// NB: This is not `AllocatorClone` since we don't care about allocator
// equivalence when cloning boxes.
impl<T: Clone, A: Allocator + Clone> Clone for Box<T, A> {
    /// 创建一个新的盒子，把当前盒子里的内容用 `clone()` 克隆（复制）一份放进去。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Box::new(5);
    /// let y = x.clone();
    ///
    /// // The value is the same
    /// assert_eq!(x, y);
    ///
    /// // But they are unique objects
    /// assert_ne!(&*x as *const i32, &*y as *const i32);
    /// ```
    #[inline]
    fn clone(&self) -> Self {
        // Pre-allocate memory to allow writing the cloned value directly.
        let mut boxed = Self::new_uninit_in(self.1.clone());
        // SAFETY: Destination pointer is valid and will then become initialised.
        unsafe {
            (**self).clone_to_uninit(boxed.as_mut_ptr().cast());
            boxed.assume_init()
        }
    }

    /// 把 `source` 的内容复制到 `self` 中，不会分配新的内存。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Box::new(5);
    /// let mut y = Box::new(10);
    /// let yp: *const i32 = &*y;
    ///
    /// y.clone_from(&x);
    ///
    /// // The value is the same
    /// assert_eq!(x, y);
    ///
    /// // And no allocation occurred
    /// assert_eq!(yp, &*y);
    /// ```
    #[inline]
    fn clone_from(&mut self, source: &Self) {
        (**self).clone_from(&(**source));
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "box_slice_clone", since = "1.3.0")]
impl<T: Clone, A: Allocator + Clone> Clone for Box<[T], A> {
    fn clone(&self) -> Self {
        let alloc = Box::allocator(self).clone();
        self.to_vec_in(alloc).into_boxed_slice()
    }

    /// 把 `source` 的内容复制到 `self` 中，不会分配新的内存，
    /// 前提是两者的长度相同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Box::new([5, 6, 7]);
    /// let mut y = Box::new([8, 9, 10]);
    /// let yp: *const [i32] = &*y;
    ///
    /// y.clone_from(&x);
    ///
    /// // The value is the same
    /// assert_eq!(x, y);
    ///
    /// // And no allocation occurred
    /// assert_eq!(yp, &*y);
    /// ```
    fn clone_from(&mut self, source: &Self) {
        if self.len() == source.len() {
            self.clone_from_slice(source);
        } else {
            *self = source.clone();
        }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "box_slice_clone", since = "1.3.0")]
impl<A: Allocator + Clone> Clone for Box<str, A> {
    fn clone(&self) -> Self {
        let buf = Box::clone_from_ref_in(self.as_bytes(), self.1.clone());
        // SAFETY: We know the [u8] is a valid str.
        unsafe { from_boxed_utf8_unchecked_in(buf) }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + PartialEq, A: Allocator> PartialEq for Box<T, A> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        PartialEq::eq(&**self, &**other)
    }
    #[inline]
    fn ne(&self, other: &Self) -> bool {
        PartialEq::ne(&**self, &**other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + PartialOrd, A: Allocator> PartialOrd for Box<T, A> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        PartialOrd::partial_cmp(&**self, &**other)
    }
    #[inline]
    fn lt(&self, other: &Self) -> bool {
        PartialOrd::lt(&**self, &**other)
    }
    #[inline]
    fn le(&self, other: &Self) -> bool {
        PartialOrd::le(&**self, &**other)
    }
    #[inline]
    fn ge(&self, other: &Self) -> bool {
        PartialOrd::ge(&**self, &**other)
    }
    #[inline]
    fn gt(&self, other: &Self) -> bool {
        PartialOrd::gt(&**self, &**other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + Ord, A: Allocator> Ord for Box<T, A> {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        Ord::cmp(&**self, &**other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + Eq, A: Allocator> Eq for Box<T, A> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + Hash, A: Allocator> Hash for Box<T, A> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state);
    }
}

#[stable(feature = "indirect_hasher_impl", since = "1.22.0")]
impl<T: ?Sized + Hasher, A: Allocator> Hasher for Box<T, A> {
    fn finish(&self) -> u64 {
        (**self).finish()
    }
    fn write(&mut self, bytes: &[u8]) {
        (**self).write(bytes)
    }
    fn write_u8(&mut self, i: u8) {
        (**self).write_u8(i)
    }
    fn write_u16(&mut self, i: u16) {
        (**self).write_u16(i)
    }
    fn write_u32(&mut self, i: u32) {
        (**self).write_u32(i)
    }
    fn write_u64(&mut self, i: u64) {
        (**self).write_u64(i)
    }
    fn write_u128(&mut self, i: u128) {
        (**self).write_u128(i)
    }
    fn write_usize(&mut self, i: usize) {
        (**self).write_usize(i)
    }
    fn write_i8(&mut self, i: i8) {
        (**self).write_i8(i)
    }
    fn write_i16(&mut self, i: i16) {
        (**self).write_i16(i)
    }
    fn write_i32(&mut self, i: i32) {
        (**self).write_i32(i)
    }
    fn write_i64(&mut self, i: i64) {
        (**self).write_i64(i)
    }
    fn write_i128(&mut self, i: i128) {
        (**self).write_i128(i)
    }
    fn write_isize(&mut self, i: isize) {
        (**self).write_isize(i)
    }
    fn write_length_prefix(&mut self, len: usize) {
        (**self).write_length_prefix(len)
    }
    fn write_str(&mut self, s: &str) {
        (**self).write_str(s)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: fmt::Display + ?Sized, A: Allocator> fmt::Display for Box<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: fmt::Debug + ?Sized, A: Allocator> fmt::Debug for Box<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized, A: Allocator> fmt::Pointer for Box<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ptr: *const T = &**self;
        fmt::Pointer::fmt(&ptr, f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized, A: Allocator> Deref for Box<T, A> {
    type Target = T;

    fn deref(&self) -> &T {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized, A: Allocator> DerefMut for Box<T, A> {
    fn deref_mut(&mut self) -> &mut T {
        self
    }
}

#[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl<T: ?Sized, A: Allocator> DerefPure for Box<T, A> {}

#[unstable(feature = "legacy_receiver_trait", issue = "none")]
impl<T: ?Sized, A: Allocator> LegacyReceiver for Box<T, A> {}

#[stable(feature = "boxed_closure_impls", since = "1.35.0")]
impl<Args: Tuple, F: FnOnce<Args> + ?Sized, A: Allocator> FnOnce<Args> for Box<F, A> {
    type Output = <F as FnOnce<Args>>::Output;

    extern "rust-call" fn call_once(self, args: Args) -> Self::Output {
        <F as FnOnce<Args>>::call_once(*self, args)
    }
}

#[stable(feature = "boxed_closure_impls", since = "1.35.0")]
impl<Args: Tuple, F: FnMut<Args> + ?Sized, A: Allocator> FnMut<Args> for Box<F, A> {
    extern "rust-call" fn call_mut(&mut self, args: Args) -> Self::Output {
        <F as FnMut<Args>>::call_mut(self, args)
    }
}

#[stable(feature = "boxed_closure_impls", since = "1.35.0")]
impl<Args: Tuple, F: Fn<Args> + ?Sized, A: Allocator> Fn<Args> for Box<F, A> {
    extern "rust-call" fn call(&self, args: Args) -> Self::Output {
        <F as Fn<Args>>::call(self, args)
    }
}

#[stable(feature = "async_closure", since = "1.85.0")]
impl<Args: Tuple, F: AsyncFnOnce<Args> + ?Sized, A: Allocator> AsyncFnOnce<Args> for Box<F, A> {
    type Output = F::Output;
    type CallOnceFuture = F::CallOnceFuture;

    extern "rust-call" fn async_call_once(self, args: Args) -> Self::CallOnceFuture {
        F::async_call_once(*self, args)
    }
}

#[stable(feature = "async_closure", since = "1.85.0")]
impl<Args: Tuple, F: AsyncFnMut<Args> + ?Sized, A: Allocator> AsyncFnMut<Args> for Box<F, A> {
    type CallRefFuture<'a>
        = F::CallRefFuture<'a>
    where
        Self: 'a;

    extern "rust-call" fn async_call_mut(&mut self, args: Args) -> Self::CallRefFuture<'_> {
        F::async_call_mut(self, args)
    }
}

#[stable(feature = "async_closure", since = "1.85.0")]
impl<Args: Tuple, F: AsyncFn<Args> + ?Sized, A: Allocator> AsyncFn<Args> for Box<F, A> {
    extern "rust-call" fn async_call(&self, args: Args) -> Self::CallRefFuture<'_> {
        F::async_call(self, args)
    }
}

#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<Box<U, A>> for Box<T, A> {}

// A pointer can only be pin safe if it does not implement certain safe traits
// maliciously. Since `Box` is fundamental, downstream crates may be able to
// implement those traits for `Box<LocalType>`, so we must carefully check that
// this is not a problem for each trait.
//
// The `Box` type always implements `Deref` and `DerefMut`, so despite being
// fundamental, downstream crates cannot implement these traits for
// `Box<LocalType>`.
//
// Conversely, downstream crates are able to implement `Clone`, `Debug`, and
// `Display` for `Box<LocalType>` as long as `LocalType` does not implement
// said trait. However, the `Box<T>` type does not treat the existence of an
// `&Box<T>` as evidence that the `T` is not pinned, so this is not
// problematic.
//
// Finally, even if downstream crates provide their own implementation of
// `Clone` for `Box<LocalType>`, it is not problematic for the cloned box to be
// wrapped in `Pin`, since the same conversion could have been carried out
// safely as `Box::pin((*p).clone())`.
#[unstable(feature = "pin_coerce_unsized_trait", issue = "150112")]
unsafe impl<T: ?Sized, A: StaticAllocator> PinSafePointer for Box<T, A> {}

// It is quite crucial that we only allow the `Global` allocator here.
// Handling arbitrary custom allocators (which can affect the `Box` layout heavily!)
// would need a lot of codegen and interpreter adjustments.
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<Box<U>> for Box<T, Global> {}

#[stable(feature = "box_borrow", since = "1.1.0")]
impl<T: ?Sized, A: Allocator> Borrow<T> for Box<T, A> {
    fn borrow(&self) -> &T {
        self
    }
}

#[stable(feature = "box_borrow", since = "1.1.0")]
impl<T: ?Sized, A: Allocator> BorrowMut<T> for Box<T, A> {
    fn borrow_mut(&mut self) -> &mut T {
        self
    }
}

#[stable(since = "1.5.0", feature = "smart_ptr_as_ref")]
impl<T: ?Sized, A: Allocator> AsRef<T> for Box<T, A> {
    fn as_ref(&self) -> &T {
        self
    }
}

#[stable(since = "1.5.0", feature = "smart_ptr_as_ref")]
impl<T: ?Sized, A: Allocator> AsMut<T> for Box<T, A> {
    fn as_mut(&mut self) -> &mut T {
        self
    }
}

/* Nota bene
 *
 *  We could have chosen not to add this impl, and instead have written a
 *  function of Pin<Box<T>> to Pin<T>. Such a function would not be sound,
 *  because Box<T> implements Unpin even when T does not, as a result of
 *  this impl.
 *
 *  We chose this API instead of the alternative for a few reasons:
 *      - Logically, it is helpful to understand pinning in regard to the
 *        memory region being pointed to. For this reason none of the
 *        standard library pointer types support projecting through a pin
 *        (Box<T> is the only pointer type in std for which this would be
 *        safe.)
 *      - It is in practice very useful to have Box<T> be unconditionally
 *        Unpin because of trait objects, for which the structural auto
 *        trait functionality does not apply (e.g., Box<dyn Foo> would
 *        otherwise not be Unpin).
 *
 *  Another type with the same semantics as Box but only a conditional
 *  implementation of `Unpin` (where `T: Unpin`) would be valid/safe, and
 *  could have a method to project a Pin<T> from it.
 */
#[stable(feature = "pin", since = "1.33.0")]
impl<T: ?Sized, A: Allocator> Unpin for Box<T, A> {}

#[unstable(feature = "coroutine_trait", issue = "43122")]
impl<G: ?Sized + Coroutine<R> + Unpin, R, A: Allocator> Coroutine<R> for Box<G, A> {
    type Yield = G::Yield;
    type Return = G::Return;

    fn resume(mut self: Pin<&mut Self>, arg: R) -> CoroutineState<Self::Yield, Self::Return> {
        G::resume(Pin::new(&mut *self), arg)
    }
}

#[unstable(feature = "coroutine_trait", issue = "43122")]
impl<G: ?Sized + Coroutine<R>, R, A: Allocator> Coroutine<R> for Pin<Box<G, A>>
where
    A: StaticAllocator,
{
    type Yield = G::Yield;
    type Return = G::Return;

    fn resume(mut self: Pin<&mut Self>, arg: R) -> CoroutineState<Self::Yield, Self::Return> {
        G::resume((*self).as_mut(), arg)
    }
}

#[stable(feature = "futures_api", since = "1.36.0")]
impl<F: ?Sized + Future + Unpin, A: Allocator> Future for Box<F, A> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        F::poll(Pin::new(&mut *self), cx)
    }
}

#[stable(feature = "box_error", since = "1.8.0")]
impl<E: Error, A: Allocator> Error for Box<E, A> {
    #[allow(deprecated)]
    fn cause(&self) -> Option<&dyn Error> {
        Error::cause(&**self)
    }

    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Error::source(&**self)
    }

    fn provide<'b>(&'b self, request: &mut error::Request<'b>) {
        Error::provide(&**self, request);
    }
}

#[stable(feature = "allocator_api", since = "1.100.0")]
unsafe impl<T: ?Sized + Allocator, A: Allocator> Allocator for Box<T, A> {
    #[inline]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        (**self).allocate(layout)
    }

    #[inline]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        (**self).allocate_zeroed(layout)
    }

    #[inline]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).deallocate(ptr, layout) }
    }

    #[inline]
    unsafe fn grow(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).grow(ptr, old_layout, new_layout) }
    }

    #[inline]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).grow_zeroed(ptr, old_layout, new_layout) }
    }

    #[inline]
    unsafe fn shrink(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).shrink(ptr, old_layout, new_layout) }
    }
}

#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
#[unstable_feature_bound(allocator_ext)]
unsafe impl<T: ?Sized + StaticAllocator, A: Allocator> StaticAllocator for Box<T, A> {}

/// 这个 trait（规定类型需提供哪些能力的约定）的实现尚不稳定，只能在 nightly 版（Rust 的测试版）中配合 `feature(allocator_ext)` 使用。
#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
#[unstable_feature_bound(allocator_ext)]
impl<T: ?Sized + Allocator, A: Allocator> AllocatorNightly for Box<T, A> {}

#[unstable(feature = "random", issue = "130703")]
impl<R: core::random::Rng + ?Sized, A: Allocator> core::random::Rng for Box<R, A> {
    #[inline]
    fn fill_bytes(&mut self, bytes: &mut [u8]) {
        (**self).fill_bytes(bytes)
    }
}
