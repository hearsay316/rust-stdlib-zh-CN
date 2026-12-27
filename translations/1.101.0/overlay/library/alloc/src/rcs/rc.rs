//! 单线程的引用计数指针。“Rc”代表“Reference Counted”（引用计数）。
//!
//! [`Rc<T>`][`Rc`] 类型提供对 `T` 类型值的共享所有权（多个指针共同拥有同一个值），
//! 这个值分配在堆（按需申请内存的区域）上。对 [`Rc`] 调用 [`clone`][clone] 会产生一个新的
//! 指针，它指向堆上的同一块已分配内存。当指向某块已分配内存的最后一个 [`Rc`] 指针
//! 被销毁时，存放在那块内存里的值（通常
//! 叫做“内部值”）也会被丢弃。
//!
//! 在 Rust 中，共享引用默认不允许修改，[`Rc`]
//! 也不例外：一般来说，你无法获得指向
//! [`Rc`] 里面某个东西的可变引用。如果你需要可变性（能修改内容），可以把一个 [`Cell`]
//! 或 [`RefCell`] 放进这个 [`Rc`] 里面；可以看看[这个例子，它在
//! 一个 `Rc` 里面实现了可变性][mutability]。
//!
//! [`Rc`] 使用非原子的引用计数（计数的增减不是线程安全的）。这意味着开销非常
//! 低，但是 [`Rc`] 不能在线程之间传递，因此 [`Rc`]
//! 没有实现 [`Send`]。所以，Rust 编译器
//! 会在*编译时*检查，确保你没有在线程之间传递 [`Rc`]，
//! 如果你需要多线程可用的原子引用计数，请使用
//! [`sync::Arc`][arc]。
//!
//! [`downgrade`][downgrade] 方法可以用来创建一个不拥有所有权的
//! [`Weak`] 指针。[`Weak`] 指针可以被[`upgrade`][upgrade]（升级）
//! 成一个 [`Rc`]，但如果那块已分配内存里存放的值已经被丢弃，这次调用会返回 [`None`]。
//! 换句话说，`Weak` 指针不会让那块内存里的值
//! 一直存活；不过，它们*确实*会让那块已分配的内存
//! （也就是存放内部值的那块后备存储空间）一直存活。
//!
//! 由 [`Rc`] 指针构成的环（循环引用）永远不会被释放。因此，
//! 人们用 [`Weak`] 来打破环。举个例子，一棵树可以用强
//! [`Rc`] 指针从父节点指向子节点，同时用 [`Weak`] 指针从
//! 子节点指回它们的父节点。
//!
//! `Rc<T>` 会自动解引用（自动转到它所指向的值）为 `T`（这是通过 [`Deref`] trait 实现的），
//! 所以你可以在 [`Rc<T>`][`Rc`] 类型的值上调用 `T` 的方法。为了避免
//! 和 `T` 的方法重名，[`Rc<T>`][`Rc`] 自己的方法都是关联
//! 函数（通过类型名调用的函数），调用时要用[完全限定语法][fully qualified syntax]：
//!
//! ```
//! use std::rc::Rc;
//!
//! let my_rc = Rc::new(());
//! let my_weak = Rc::downgrade(&my_rc);
//! ```
//!
//! `Rc<T>` 对 `Clone` 这类 trait 的实现也可以用
//! 完全限定语法来调用。有些人更喜欢用完全限定语法，
//! 另一些人则更喜欢用方法调用的写法。
//!
//! ```
//! use std::rc::Rc;
//!
//! let rc = Rc::new(());
//! // Method-call syntax
//! let rc2 = rc.clone();
//! // Fully qualified syntax
//! let rc3 = Rc::clone(&rc);
//! ```
//!
//! [`Weak<T>`][`Weak`] 不会自动解引用为 `T`，因为里面的值可能
//! 已经被丢弃了。
//!
//! # <a id="cloning-references"></a>克隆引用
//!
//! 要新建一个引用，让它和已有的引用计数指针指向同一块已分配内存，
//! 需要使用为 [`Rc<T>`][`Rc`] 和 [`Weak<T>`][`Weak`] 实现的 `Clone` trait。
//!
//! ```
//! use std::rc::Rc;
//!
//! let foo = Rc::new(vec![1.0, 2.0, 3.0]);
//! // The two syntaxes below are equivalent.
//! let a = foo.clone();
//! let b = Rc::clone(&foo);
//! // a and b both point to the same memory location as foo.
//! ```
//!
//! `Rc::clone(&from)` 这种写法是最地道的（最符合 Rust 习惯），因为它更明确地表达了
//! 代码的含义。在上面的例子中，这种写法让人更容易看出：
//! 这段代码是在创建一个新的引用，而不是把 foo 的整个内容复制一遍。
//!
//! # <a id="examples"></a>示例
//!
//! 设想这样一个场景：有一组 `Gadget`（小工具），它们都归某个 `Owner`（所有者）拥有。
//! 我们希望这些 `Gadget` 能指向它们的 `Owner`。用
//! 独占所有权是做不到的，因为同一个
//! `Owner` 可能拥有不止一个小工具。[`Rc`] 让我们能在多个 `Gadget` 之间共享同一个 `Owner`，
//! 并且只要还有任何 `Gadget` 指向 `Owner`，它占用的内存就一直不会被释放。
//!
//! ```
//! use std::rc::Rc;
//!
//! struct Owner {
//!     name: String,
//!     // ...other fields
//! }
//!
//! struct Gadget {
//!     id: i32,
//!     owner: Rc<Owner>,
//!     // ...other fields
//! }
//!
//! fn main() {
//!     // Create a reference-counted `Owner`.
//!     let gadget_owner: Rc<Owner> = Rc::new(
//!         Owner {
//!             name: "Gadget Man".to_string(),
//!         }
//!     );
//!
//!     // Create `Gadget`s belonging to `gadget_owner`. Cloning the `Rc<Owner>`
//!     // gives us a new pointer to the same `Owner` allocation, incrementing
//!     // the reference count in the process.
//!     let gadget1 = Gadget {
//!         id: 1,
//!         owner: Rc::clone(&gadget_owner),
//!     };
//!     let gadget2 = Gadget {
//!         id: 2,
//!         owner: Rc::clone(&gadget_owner),
//!     };
//!
//!     // Dispose of our local variable `gadget_owner`.
//!     drop(gadget_owner);
//!
//!     // Despite dropping `gadget_owner`, we're still able to print out the name
//!     // of the `Owner` of the `Gadget`s. This is because we've only dropped a
//!     // single `Rc<Owner>`, not the `Owner` it points to. As long as there are
//!     // other `Rc<Owner>` pointing at the same `Owner` allocation, it will remain
//!     // live. The field projection `gadget1.owner.name` works because
//!     // `Rc<Owner>` automatically dereferences to `Owner`.
//!     println!("Gadget {} owned by {}", gadget1.id, gadget1.owner.name);
//!     println!("Gadget {} owned by {}", gadget2.id, gadget2.owner.name);
//!
//!     // At the end of the function, `gadget1` and `gadget2` are destroyed, and
//!     // with them the last counted references to our `Owner`. Gadget Man now
//!     // gets destroyed as well.
//! }
//! ```
//!
//! 如果我们的需求变了，还需要能从
//! `Owner` 走到 `Gadget`，就会出问题。用 [`Rc`] 指针从 `Owner`
//! 指向 `Gadget`，就形成了循环引用（指针绕成一圈，互相指向）。这意味着它们的
//! 引用计数永远到不了 0，分配出来的那块内存也就永远不会被销毁：
//! 这就是内存泄漏（该归还的内存一直没归还）。为了绕开这个问题，我们可以用 [`Weak`]
//! 指针。
//!
//! 实际上，Rust 本身就让这种循环很难在一开始
//! 就被造出来。要想让两个值互相指向，它们当中必须有一个
//! 是可以修改的。这很难做到，因为 [`Rc`] 要保证
//! 内存安全，所以只会交出指向它所包裹的值的共享引用（只读、可以同时有多个的引用），
//! 而这种引用不允许直接修改。我们需要把值里面
//! 想修改的那部分包在 [`RefCell`] 里，它提供了*内部
//! 可变性*：也就是一种通过共享引用来修改数据的方法。
//! [`RefCell`] 会在程序运行时强制执行 Rust 的借用规则（使用引用时必须遵守的安全规定）。
//!
//! ```
//! use std::rc::Rc;
//! use std::rc::Weak;
//! use std::cell::RefCell;
//!
//! struct Owner {
//!     name: String,
//!     gadgets: RefCell<Vec<Weak<Gadget>>>,
//!     // ...other fields
//! }
//!
//! struct Gadget {
//!     id: i32,
//!     owner: Rc<Owner>,
//!     // ...other fields
//! }
//!
//! fn main() {
//!     // Create a reference-counted `Owner`. Note that we've put the `Owner`'s
//!     // vector of `Gadget`s inside a `RefCell` so that we can mutate it through
//!     // a shared reference.
//!     let gadget_owner: Rc<Owner> = Rc::new(
//!         Owner {
//!             name: "Gadget Man".to_string(),
//!             gadgets: RefCell::new(vec![]),
//!         }
//!     );
//!
//!     // Create `Gadget`s belonging to `gadget_owner`, as before.
//!     let gadget1 = Rc::new(
//!         Gadget {
//!             id: 1,
//!             owner: Rc::clone(&gadget_owner),
//!         }
//!     );
//!     let gadget2 = Rc::new(
//!         Gadget {
//!             id: 2,
//!             owner: Rc::clone(&gadget_owner),
//!         }
//!     );
//!
//!     // Add the `Gadget`s to their `Owner`.
//!     {
//!         let mut gadgets = gadget_owner.gadgets.borrow_mut();
//!         gadgets.push(Rc::downgrade(&gadget1));
//!         gadgets.push(Rc::downgrade(&gadget2));
//!
//!         // `RefCell` dynamic borrow ends here.
//!     }
//!
//!     // Iterate over our `Gadget`s, printing their details out.
//!     for gadget_weak in gadget_owner.gadgets.borrow().iter() {
//!
//!         // `gadget_weak` is a `Weak<Gadget>`. Since `Weak` pointers can't
//!         // guarantee the allocation still exists, we need to call
//!         // `upgrade`, which returns an `Option<Rc<Gadget>>`.
//!         //
//!         // In this case we know the allocation still exists, so we simply
//!         // `unwrap` the `Option`. In a more complicated program, you might
//!         // need graceful error handling for a `None` result.
//!
//!         let gadget = gadget_weak.upgrade().unwrap();
//!         println!("Gadget {} owned by {}", gadget.id, gadget.owner.name);
//!     }
//!
//!     // At the end of the function, `gadget_owner`, `gadget1`, and `gadget2`
//!     // are destroyed. There are now no strong (`Rc`) pointers to the
//!     // gadgets, so they are destroyed. This zeroes the reference count on
//!     // Gadget Man, so he gets destroyed as well.
//! }
//! ```
//!
//! [clone]: Clone::clone
//! [`Cell`]: core::cell::Cell
//! [`RefCell`]: core::cell::RefCell
//! [arc]: crate::sync::Arc
//! [`Deref`]: core::ops::Deref
//! [downgrade]: Rc::downgrade
//! [upgrade]: Weak::upgrade
//! [mutability]: core::cell#introducing-mutability-inside-of-something-immutable
//! [fully qualified syntax]: https://doc.rust-lang.org/book/ch19-03-advanced-traits.html#fully-qualified-syntax-for-disambiguation-calling-methods-with-the-same-name

#![stable(feature = "rust1", since = "1.0.0")]

use core::any::Any;
use core::cell::{Cell, CloneFromCell};
#[cfg(not(no_global_oom_handling))]
use core::clone::TrivialClone;
use core::clone::{CloneToUninit, Share, UseCloned};
use core::cmp::Ordering;
use core::hash::{Hash, Hasher};
#[cfg(not(no_global_oom_handling))]
use core::iter;
use core::marker::{PhantomData, Unsize};
use core::mem::{self, Alignment, ManuallyDrop};
use core::num::NonZeroUsize;
use core::ops::{CoerceUnsized, Deref, DerefMut, DerefPure, DispatchFromDyn, LegacyReceiver};
#[cfg(not(no_global_oom_handling))]
use core::ops::{Residual, Try};
use core::panic::{RefUnwindSafe, UnwindSafe};
#[cfg(not(no_global_oom_handling))]
use core::pin::Pin;
use core::pin::PinSafePointer;
use core::ptr::{self, NonNull, drop_in_place};
#[cfg(not(no_global_oom_handling))]
use core::slice::from_raw_parts_mut;
use core::{borrow, fmt, hint, intrinsics};

#[cfg(not(no_global_oom_handling))]
use crate::alloc::handle_alloc_error;
use crate::alloc::{
    AllocError, Allocator, AllocatorClone, AllocatorNightly, Global, Layout, StaticAllocator,
};
use crate::borrow::{Cow, ToOwned};
use crate::boxed::Box;
#[cfg(not(no_global_oom_handling))]
use crate::string::String;
#[cfg(not(no_global_oom_handling))]
use crate::vec::Vec;

// This is repr(C) to future-proof against possible field-reordering, which
// would interfere with otherwise safe [into|from]_raw() of transmutable
// inner types.
// repr(align(2)) (forcing alignment to at least 2) is required because usize
// has 1-byte alignment on AVR.
#[repr(C, align(2))]
struct RcInner<#[rustc_assert_variance(covariant)] T: ?Sized> {
    strong: Cell<usize>,
    weak: Cell<usize>,
    value: T,
}

/// 根据里面值的布局（数据在内存中的大小和排列方式）来计算 `RcInner<T>` 的布局
fn rc_inner_layout_for_value_layout(layout: Layout) -> Layout {
    // Calculate layout using the given value layout.
    // Previously, layout was calculated on the expression
    // `&*(ptr as *const RcInner<T>)`, but this created a misaligned
    // reference (see #54908).
    Layout::new::<RcInner<()>>()
        .extend(layout)
        .unwrap_or_else(|_| panic!("capacity overflow"))
        .0
        .pad_to_align()
}

/// 一种单线程的引用计数（记录有多少个指针指向同一个值）指针。“Rc”是“Reference Counted”（引用计数）的缩写。
///
/// 更多细节请看[模块级文档](./index.html)。
///
/// `Rc` 的固有方法（类型自己定义的方法）全都是关联函数（要通过类型名来调用的函数）。也就是说，
/// 调用时必须写成例如 [`Rc::get_mut(&mut value)`][get_mut]，而不是
/// `value.get_mut()`。这样做可以避免和内部类型 `T` 的方法冲突。
///
/// [get_mut]: Rc::get_mut
#[doc(search_unbox)]
#[rustc_diagnostic_item = "Rc"]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_insignificant_dtor]
#[diagnostic::on_move(
    message = "the type `{Self}` does not implement `Copy`",
    label = "this move could be avoided by cloning the original `{Self}`, which is inexpensive",
    note = "consider using `Rc::clone`"
)]
pub struct Rc<
    #[rustc_assert_variance(covariant)] T: ?Sized,
    // FIXME: When stabilizing this parameter, the `AllocatorNightly`
    // bound on the `From<Box>` impl *must* be weaked to `Allocator`,
    // as `Box` is fundamental!
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")] A: Allocator = Global,
> {
    ptr: NonNull<RcInner<T>>,
    phantom: PhantomData<RcInner<T>>,
    alloc: A,
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized, A: Allocator> !Send for Rc<T, A> {}

// Note that this negative impl isn't strictly necessary for correctness,
// as `Rc` transitively contains a `Cell`, which is itself `!Sync`.
// However, given how important `Rc`'s `!Sync`-ness is,
// having an explicit negative impl is nice for documentation purposes
// and results in nicer error messages.
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized, A: Allocator> !Sync for Rc<T, A> {}

#[stable(feature = "catch_unwind", since = "1.9.0")]
impl<T: RefUnwindSafe + ?Sized, A: Allocator + UnwindSafe + RefUnwindSafe> UnwindSafe for Rc<T, A> {}
#[stable(feature = "rc_ref_unwind_safe", since = "1.58.0")]
impl<T: RefUnwindSafe + ?Sized, A: Allocator + RefUnwindSafe> RefUnwindSafe for Rc<T, A> {}

#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<Rc<U, A>> for Rc<T, A> {}

#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<Rc<U>> for Rc<T> {}

// SAFETY: `Rc::clone` doesn't access any `Cell`s which could contain the `Rc` being cloned.
#[unstable(feature = "cell_get_cloned", issue = "145329")]
unsafe impl<T: ?Sized> CloneFromCell for Rc<T> {}

impl<T: ?Sized> Rc<T> {
    #[inline]
    unsafe fn from_inner(ptr: NonNull<RcInner<T>>) -> Self {
        // SAFETY: Upheld by caller.
        unsafe { Self::from_inner_in(ptr, Global) }
    }

    #[inline]
    unsafe fn from_ptr(ptr: *mut RcInner<T>) -> Self {
        // SAFETY: Upheld by caller.
        unsafe { Self::from_inner(NonNull::new_unchecked(ptr)) }
    }
}

impl<T: ?Sized, A: Allocator> Rc<T, A> {
    #[inline(always)]
    fn inner(&self) -> &RcInner<T> {
        // SAFETY: While this Rc is alive we're guaranteed
        // that the inner pointer is valid.
        unsafe { self.ptr.as_ref() }
    }

    #[inline]
    fn into_inner_with_allocator(this: Self) -> (NonNull<RcInner<T>>, A) {
        let this = mem::ManuallyDrop::new(this);
        // SAFETY: Pulling out the allocator we already own.
        (this.ptr, unsafe { ptr::read(&this.alloc) })
    }

    #[inline]
    unsafe fn from_inner_in(ptr: NonNull<RcInner<T>>, alloc: A) -> Self {
        Self { ptr, phantom: PhantomData, alloc }
    }

    #[inline]
    unsafe fn from_ptr_in(ptr: *mut RcInner<T>, alloc: A) -> Self {
        // SAFETY: Upheld by caller.
        unsafe { Self::from_inner_in(NonNull::new_unchecked(ptr), alloc) }
    }

    // Non-inlined part of `drop`.
    #[inline(never)]
    unsafe fn drop_slow(&mut self) {
        // Reconstruct the "strong weak" pointer and drop it when this
        // variable goes out of scope. This ensures that the memory is
        // deallocated even if the destructor of `T` panics.
        let _weak = Weak { ptr: self.ptr, alloc: &self.alloc };

        // Destroy the contained object.
        // We cannot use `get_mut_unchecked` here, because `self.alloc` is borrowed.
        // SAFETY: `self.ptr` is *not* borrowed.
        unsafe {
            ptr::drop_in_place(&mut (*self.ptr.as_ptr()).value);
        }
    }
}

impl<T> Rc<T> {
    /// 构造一个新的 `Rc<T>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn new(value: T) -> Rc<T> {
        // SAFETY: There is an implicit weak pointer owned by all the strong
        // pointers, which ensures that the weak destructor never frees
        // the allocation while the strong destructor is running, even
        // if the weak pointer is stored inside the strong one.
        unsafe {
            Self::from_inner(Box::into_non_null(Box::new(RcInner {
                strong: Cell::new(1),
                weak: Cell::new(1),
                value,
            })))
        }
    }

    /// 构造一个新的 `Rc<T>`，同时交给你一个指向这块已分配内存的 `Weak<T>`，
    /// 这样你就能构造出一个 `T`，它里面保存着一个指向它自己的弱指针（不会让所指的值一直留在内存里的指针）。
    ///
    /// 一般来说，一个直接或
    /// 间接引用自身的结构体，不应该持有指向自身的强引用（会让所指的值一直留在内存里的引用），以免造成内存泄漏（该归还的内存一直没归还）。
    /// 用这个函数，你就能在初始化
    /// `T` 的时候拿到这个弱指针，这时 `Rc<T>` 还没有创建出来，于是你就可以
    /// 克隆这个弱指针，并把它存进 `T` 里面。
    ///
    /// `new_cyclic` 会先为 `Rc<T>` 分配由它管理的那块内存，
    /// 然后调用你传入的闭包（可以当作值传来传去的函数），并把指向这块内存的 `Weak<T>` 交给它，
    /// 这之后才完成 `Rc<T>` 的构造：它会把
    /// 你的闭包返回的 `T` 放进这块内存。
    ///
    /// 因为在 `Rc<T>::new_cyclic` 返回之前，新的 `Rc<T>` 还没有完全构造好，
    /// 所以在你的闭包里对这个弱引用调用 [`upgrade`] 会
    /// 失败，得到一个 `None` 值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `data_fn` 发生了 panic（程序报错并中断当前操作），这个 panic 会接着传给调用者，而那个
    /// 临时的 [`Weak<T>`] 会被正常丢弃。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # #![allow(dead_code)]
    /// use std::rc::{Rc, Weak};
    ///
    /// struct Gadget {
    ///     me: Weak<Gadget>,
    /// }
    ///
    /// impl Gadget {
    ///     /// Constructs a reference counted Gadget.
    ///     fn new() -> Rc<Self> {
    ///         // `me` is a `Weak<Gadget>` pointing at the new allocation of the
    ///         // `Rc` we're constructing.
    ///         Rc::new_cyclic(|me| {
    ///             // Create the actual struct here.
    ///             Gadget { me: me.clone() }
    ///         })
    ///     }
    ///
    ///     /// Returns a reference counted pointer to Self.
    ///     fn me(&self) -> Rc<Self> {
    ///         self.me.upgrade().unwrap()
    ///     }
    /// }
    /// ```
    /// [`upgrade`]: Weak::upgrade
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "arc_new_cyclic", since = "1.60.0")]
    pub fn new_cyclic<F>(data_fn: F) -> Rc<T>
    where
        F: FnOnce(&Weak<T>) -> T,
    {
        Self::new_cyclic_in(data_fn, Global)
    }

    /// 构造一个新的 `Rc`，里面的内容尚未初始化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let mut five = Rc::<u32>::new_uninit();
    ///
    /// // Deferred initialization:
    /// Rc::get_mut(&mut five).unwrap().write(5);
    ///
    /// let five = unsafe { five.assume_init() };
    ///
    /// assert_eq!(*five, 5)
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "new_uninit", since = "1.82.0")]
    #[must_use]
    pub fn new_uninit() -> Rc<mem::MaybeUninit<T>> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Rc::from_ptr(Rc::allocate_for_layout(
                Layout::new::<T>(),
                |layout| Global.allocate(layout),
                <*mut u8>::cast,
            ))
        }
    }

    /// 构造一个新的 `Rc`，里面的内容尚未初始化，
    /// 并且这块内存都用 `0` 字节填满了。
    ///
    /// 请看 [`MaybeUninit::zeroed`][zeroed]，那里有这个方法的
    /// 正确用法和错误用法的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let zero = Rc::<u32>::new_zeroed();
    /// let zero = unsafe { zero.assume_init() };
    ///
    /// assert_eq!(*zero, 0)
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "new_zeroed_alloc", since = "1.92.0")]
    #[must_use]
    pub fn new_zeroed() -> Rc<mem::MaybeUninit<T>> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Rc::from_ptr(Rc::allocate_for_layout(
                Layout::new::<T>(),
                |layout| Global.allocate_zeroed(layout),
                <*mut u8>::cast,
            ))
        }
    }

    /// 构造一个新的 `Rc<T>`，如果分配内存失败就返回一个错误
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    /// use std::rc::Rc;
    ///
    /// let five = Rc::try_new(5);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn try_new(value: T) -> Result<Rc<T>, AllocError> {
        // SAFETY: There is an implicit weak pointer owned by all the strong
        // pointers, which ensures that the weak destructor never frees
        // the allocation while the strong destructor is running, even
        // if the weak pointer is stored inside the strong one.
        unsafe {
            Ok(Self::from_inner(Box::into_non_null(Box::try_new(RcInner {
                strong: Cell::new(1),
                weak: Cell::new(1),
                value,
            })?)))
        }
    }

    /// 构造一个新的 `Rc`，里面的内容尚未初始化；如果分配内存失败就返回一个错误
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::rc::Rc;
    ///
    /// let mut five = Rc::<u32>::try_new_uninit()?;
    ///
    /// // Deferred initialization:
    /// Rc::get_mut(&mut five).unwrap().write(5);
    ///
    /// let five = unsafe { five.assume_init() };
    ///
    /// assert_eq!(*five, 5);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn try_new_uninit() -> Result<Rc<mem::MaybeUninit<T>>, AllocError> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Ok(Rc::from_ptr(Rc::try_allocate_for_layout(
                Layout::new::<T>(),
                |layout| Global.allocate(layout),
                <*mut u8>::cast,
            )?))
        }
    }

    /// 构造一个新的 `Rc`，里面的内容尚未初始化，
    /// 并且这块内存都用 `0` 字节填满了；如果分配内存失败，就返回一个错误
    ///
    /// 请看 [`MaybeUninit::zeroed`][zeroed]，那里有这个方法的
    /// 正确用法和错误用法的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::rc::Rc;
    ///
    /// let zero = Rc::<u32>::try_new_zeroed()?;
    /// let zero = unsafe { zero.assume_init() };
    ///
    /// assert_eq!(*zero, 0);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn try_new_zeroed() -> Result<Rc<mem::MaybeUninit<T>>, AllocError> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Ok(Rc::from_ptr(Rc::try_allocate_for_layout(
                Layout::new::<T>(),
                |layout| Global.allocate_zeroed(layout),
                <*mut u8>::cast,
            )?))
        }
    }

    /// 构造一个新的 `Pin<Rc<T>>`。如果 `T` 没有实现 [`Unpin`]，那么
    /// `value` 就会被固定（钉住，pin）在内存里，不能再被移动。
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "pin", since = "1.33.0")]
    #[must_use]
    pub fn pin(value: T) -> Pin<Rc<T>> {
        // SAFETY: We own and create the pinned pointer.
        unsafe { Pin::new_unchecked(Rc::new(value)) }
    }
}

impl<T, A: Allocator> Rc<T, A> {
    /// 用给定的分配器（申请和归还内存的部件）构造一个新的 `Rc`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let five = Rc::new_in(5, System);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn new_in(value: T, alloc: A) -> Rc<T, A> {
        // NOTE: Prefer match over unwrap_or_else since closure sometimes not inlineable.
        // That would make code size bigger.
        match Self::try_new_in(value, alloc) {
            Ok(m) => m,
            Err(_) => handle_alloc_error(Layout::new::<RcInner<T>>()),
        }
    }

    /// 用给定的分配器构造一个新的 `Rc`，里面的内容尚未初始化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(get_mut_unchecked)]
    /// #![feature(allocator_ext)]
    ///
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let mut five = Rc::<u32, _>::new_uninit_in(System);
    ///
    /// let five = unsafe {
    ///     // Deferred initialization:
    ///     Rc::get_mut_unchecked(&mut five).as_mut_ptr().write(5);
    ///
    ///     five.assume_init()
    /// };
    ///
    /// assert_eq!(*five, 5)
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn new_uninit_in(alloc: A) -> Rc<mem::MaybeUninit<T>, A> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Rc::from_ptr_in(
                Rc::allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| alloc.allocate(layout),
                    <*mut u8>::cast,
                ),
                alloc,
            )
        }
    }

    /// 构造一个新的 `Rc`，里面的内容尚未初始化，
    /// 并且这块内存都用 `0` 字节填满了；使用的是给定的分配器。
    ///
    /// 请看 [`MaybeUninit::zeroed`][zeroed]，那里有这个方法的
    /// 正确用法和错误用法的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let zero = Rc::<u32, _>::new_zeroed_in(System);
    /// let zero = unsafe { zero.assume_init() };
    ///
    /// assert_eq!(*zero, 0)
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn new_zeroed_in(alloc: A) -> Rc<mem::MaybeUninit<T>, A> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Rc::from_ptr_in(
                Rc::allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| alloc.allocate_zeroed(layout),
                    <*mut u8>::cast,
                ),
                alloc,
            )
        }
    }

    /// 用给定的分配器构造一个新的 `Rc<T, A>`，同时交给你一个指向这块已分配内存的 `Weak<T, A>`，
    /// 这样你就能构造出一个 `T`，它里面保存着一个指向它自己的弱指针（不会让所指的值一直留在内存里的指针）。
    ///
    /// 一般来说，一个直接或
    /// 间接引用自身的结构体，不应该持有指向自身的强引用（会让所指的值一直留在内存里的引用），以免造成内存泄漏（该归还的内存一直没归还）。
    /// 用这个函数，你就能在初始化
    /// `T` 的时候拿到这个弱指针，这时 `Rc<T, A>` 还没有创建出来，于是你就可以
    /// 克隆这个弱指针，并把它存进 `T` 里面。
    ///
    /// `new_cyclic_in` 会先为 `Rc<T, A>` 分配由它管理的那块内存，
    /// 然后调用你传入的闭包（可以当作值传来传去的函数），并把指向这块内存的 `Weak<T, A>` 交给它，
    /// 这之后才完成 `Rc<T, A>` 的构造：它会把
    /// 你的闭包返回的 `T` 放进这块内存。
    ///
    /// 因为在 `Rc<T, A>::new_cyclic_in` 返回之前，新的 `Rc<T, A>` 还没有完全构造好，
    /// 所以在你的闭包里对这个弱引用调用 [`upgrade`] 会
    /// 失败，得到一个 `None` 值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `data_fn` 发生了 panic（程序报错并中断当前操作），这个 panic 会接着传给调用者，而那个
    /// 临时的 [`Weak<T, A>`] 会被正常丢弃。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 请看 [`new_cyclic`]。
    ///
    /// [`new_cyclic`]: Rc::new_cyclic
    /// [`upgrade`]: Weak::upgrade
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn new_cyclic_in<F>(data_fn: F, alloc: A) -> Rc<T, A>
    where
        F: FnOnce(&Weak<T, A>) -> T,
    {
        // Construct the inner in the "uninitialized" state with a single
        // weak reference.
        let (uninit_ptr, alloc) = Box::into_non_null_with_allocator(Box::new_in(
            RcInner {
                strong: Cell::new(0),
                weak: Cell::new(1),
                value: mem::MaybeUninit::<T>::uninit(),
            },
            alloc,
        ));
        let init_ptr: NonNull<RcInner<T>> = uninit_ptr.cast();

        let weak = Weak { ptr: init_ptr, alloc };

        // It's important we don't give up ownership of the weak pointer, or
        // else the memory might be freed by the time `data_fn` returns. If
        // we really wanted to pass ownership, we could create an additional
        // weak pointer for ourselves, but this would result in additional
        // updates to the weak reference count which might not be necessary
        // otherwise.
        let data = data_fn(&weak);

        // ignore-tidy-undocumented-unsafe
        unsafe {
            let inner = init_ptr.as_ptr();
            ptr::write(&raw mut (*inner).value, data);

            let prev_value = (*inner).strong.get();
            debug_assert_eq!(prev_value, 0, "No prior strong references should exist");
            (*inner).strong.set(1);

            // Strong references should collectively own a shared weak reference,
            // so don't run the destructor for our old weak reference.
            // Calling into_raw_with_allocator has the double effect of giving us back the allocator,
            // and forgetting the weak reference.
            let alloc = weak.into_raw_with_allocator().1;

            Rc::from_inner_in(init_ptr, alloc)
        }
    }

    /// 用给定的分配器构造一个新的 `Rc<T>`，如果分配内存
    /// 失败，就返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let five = Rc::try_new_in(5, System);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new_in(value: T, alloc: A) -> Result<Self, AllocError> {
        // There is an implicit weak pointer owned by all the strong
        // pointers, which ensures that the weak destructor never frees
        // the allocation while the strong destructor is running, even
        // if the weak pointer is stored inside the strong one.
        let (ptr, alloc) = Box::into_non_null_with_allocator(Box::try_new_in(
            RcInner { strong: Cell::new(1), weak: Cell::new(1), value },
            alloc,
        )?);
        // SAFETY: Pointer is valid.
        Ok(unsafe { Self::from_inner_in(ptr, alloc) })
    }

    /// 用给定的分配器构造一个新的 `Rc`，里面的内容尚未初始化；如果分配内存
    /// 失败，就返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    /// #![feature(get_mut_unchecked)]
    ///
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let mut five = Rc::<u32, _>::try_new_uninit_in(System)?;
    ///
    /// let five = unsafe {
    ///     // Deferred initialization:
    ///     Rc::get_mut_unchecked(&mut five).as_mut_ptr().write(5);
    ///
    ///     five.assume_init()
    /// };
    ///
    /// assert_eq!(*five, 5);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new_uninit_in(alloc: A) -> Result<Rc<mem::MaybeUninit<T>, A>, AllocError> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Ok(Rc::from_ptr_in(
                Rc::try_allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| alloc.allocate(layout),
                    <*mut u8>::cast,
                )?,
                alloc,
            ))
        }
    }

    /// 构造一个新的 `Rc`，里面的内容尚未初始化，
    /// 并且这块内存都用 `0` 字节填满了；使用的是给定的分配器；如果分配内存
    /// 失败，就返回一个错误。
    ///
    /// 请看 [`MaybeUninit::zeroed`][zeroed]，那里有这个方法的
    /// 正确用法和错误用法的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let zero = Rc::<u32, _>::try_new_zeroed_in(System)?;
    /// let zero = unsafe { zero.assume_init() };
    ///
    /// assert_eq!(*zero, 0);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new_zeroed_in(alloc: A) -> Result<Rc<mem::MaybeUninit<T>, A>, AllocError> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Ok(Rc::from_ptr_in(
                Rc::try_allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| alloc.allocate_zeroed(layout),
                    <*mut u8>::cast,
                )?,
                alloc,
            ))
        }
    }

    /// 用给定的分配器构造一个新的 `Pin<Rc<T>>`。如果 `T` 没有实现 [`Unpin`]，那么
    /// `value` 就会被固定（钉住，pin）在内存里，不能再被移动。
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn pin_in(value: T, alloc: A) -> Pin<Self>
    where
        A: StaticAllocator,
    {
        // SAFETY: We own and create the pinned pointer.
        unsafe { Pin::new_unchecked(Rc::new_in(value, alloc)) }
    }

    /// 如果这个 `Rc` 恰好只有一个强引用（会让所指的值一直留在内存里的引用），就返回里面的值。
    ///
    /// 否则，会返回一个 [`Err`]，里面装着的还是那个 `Rc`，也就是
    /// 之前传进来的那一个。
    ///
    /// 即使还有弱引用（不会让所指的值一直留在内存里的引用）存在，这也会成功。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let x = Rc::new(3);
    /// assert_eq!(Rc::try_unwrap(x), Ok(3));
    ///
    /// let x = Rc::new(4);
    /// let _y = Rc::clone(&x);
    /// assert_eq!(*Rc::try_unwrap(x).unwrap_err(), 4);
    /// ```
    #[inline]
    #[stable(feature = "rc_unique", since = "1.4.0")]
    pub fn try_unwrap(this: Self) -> Result<T, Self> {
        if Rc::strong_count(&this) == 1 {
            let this = ManuallyDrop::new(this);

            // SAFETY: `this` is ManuallyDrop so the value will not be double-dropped.
            let val: T = unsafe { ptr::read(&**this) }; // copy the contained object

            // SAFETY: `this` is ManuallyDrop so the allocator will not be double-dropped.
            let alloc: A = unsafe { ptr::read(&this.alloc) }; // copy the allocator

            // Indicate to Weaks that they can't be promoted by decrementing
            // the strong count, and then remove the implicit "strong weak"
            // pointer while also handling drop logic by just crafting a
            // fake Weak.
            this.inner().dec_strong();
            let _weak = Weak { ptr: this.ptr, alloc };
            Ok(val)
        } else {
            Err(this)
        }
    }

    /// 如果这个 `Rc` 恰好只有一个强引用（会让所指的值一直留在内存里的引用），就返回里面的值。
    ///
    /// 否则，返回 [`None`]，并丢弃这个 `Rc`。
    ///
    /// 即使还有弱引用（不会让所指的值一直留在内存里的引用）存在，这也会成功。
    ///
    /// 如果对这个 `Rc` 的每一个克隆都调用 `Rc::into_inner`，
    /// 那么可以保证恰好有一次调用会返回里面的值。
    /// 这特别意味着里面的值不会被丢弃。
    ///
    /// [`Rc::try_unwrap`] 在概念上和 `Rc::into_inner` 相似。
    /// 虽然它们是为不同的使用场景设计的，但 `Rc::into_inner(this)`
    /// 实际上等价于 <code>[Rc::try_unwrap]\(this).[ok][Result::ok]()</code>。
    /// （注意，同样的等价关系**并不**适用于
    /// [`Arc`](crate::sync::Arc)，因为存在竞态条件（多个线程同时操作同一数据，结果取决于谁先谁后）的问题，而 `Rc` 没有！）
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let x = Rc::new(3);
    /// assert_eq!(Rc::into_inner(x), Some(3));
    ///
    /// let x = Rc::new(4);
    /// let y = Rc::clone(&x);
    ///
    /// assert_eq!(Rc::into_inner(y), None);
    /// assert_eq!(Rc::into_inner(x), Some(4));
    /// ```
    #[inline]
    #[stable(feature = "rc_into_inner", since = "1.70.0")]
    pub fn into_inner(this: Self) -> Option<T> {
        Rc::try_unwrap(this).ok()
    }

    /// 对 `Rc` 里的值做映射（用函数把它变成另一个值），如果可能，就重用原来分配的内存。
    ///
    /// `f` 会收到一个指向 `Rc` 里那个值的引用，调用结果同样会
    /// 放在一个 `Rc` 里返回。
    ///
    /// 注意：这里用的是关联函数（要通过类型名来调用的函数），所以必须
    /// 写成 `Rc::map(r, f)`，而不是 `r.map(f)`。这样
    /// 做是为了避免和内部类型的方法发生冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let r = Rc::new(7);
    /// let new = Rc::map(r, |i| i + 7);
    /// assert_eq!(*new, 14);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "smart_pointer_map", since = "1.100.0")]
    pub fn map<U>(this: Self, f: impl FnOnce(&T) -> U) -> Rc<U, A> {
        if size_of::<T>() == size_of::<U>()
            && align_of::<T>() == align_of::<U>()
            && Rc::is_unique(&this)
        {
            // ignore-tidy-undocumented-unsafe
            unsafe {
                let (ptr, alloc) = Rc::into_raw_with_allocator(this);
                let value = ptr.read();
                let mut allocation = Rc::from_raw_in(ptr.cast::<mem::MaybeUninit<U>>(), alloc);

                Rc::get_mut_unchecked(&mut allocation).write(f(&value));
                allocation.assume_init()
            }
        } else {
            let output = f(&*this);
            let (ptr, alloc) = Rc::into_raw_with_allocator(this);
            // ignore-tidy-undocumented-unsafe
            unsafe { Rc::decrement_strong_count_in(ptr, &alloc) }

            Rc::new_in(output, alloc)
        }
    }

    /// 尝试对 `Rc` 里的值做映射（用函数把它变成另一个值），如果可能，就重用原来分配的内存。
    ///
    /// `f` 会收到一个指向 `Rc` 里那个值的引用；如果操作成功，
    /// 结果同样会放在一个 `Rc` 里返回。
    ///
    /// 注意：这里用的是关联函数（要通过类型名来调用的函数），所以必须
    /// 写成 `Rc::try_map(r, f)`，而不是 `r.try_map(f)`。这样
    /// 做是为了避免和内部类型的方法发生冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(smart_pointer_try_map)]
    ///
    /// use std::rc::Rc;
    ///
    /// let b = Rc::new(7);
    /// let new = Rc::try_map(b, |&i| u32::try_from(i)).unwrap();
    /// assert_eq!(*new, 7);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "smart_pointer_try_map", issue = "144419")]
    pub fn try_map<R>(
        this: Self,
        f: impl FnOnce(&T) -> R,
    ) -> <R::Residual as Residual<Rc<R::Output, A>>>::TryType
    where
        R: Try,
        R::Residual: Residual<Rc<R::Output, A>>,
    {
        if size_of::<T>() == size_of::<R::Output>()
            && align_of::<T>() == align_of::<R::Output>()
            && Rc::is_unique(&this)
        {
            // ignore-tidy-undocumented-unsafe
            unsafe {
                let (ptr, alloc) = Rc::into_raw_with_allocator(this);
                let value = ptr.read();
                let mut allocation =
                    Rc::from_raw_in(ptr.cast::<mem::MaybeUninit<R::Output>>(), alloc);

                Rc::get_mut_unchecked(&mut allocation).write(f(&value)?);
                try { allocation.assume_init() }
            }
        } else {
            let output = f(&*this)?;
            let (ptr, alloc) = Rc::into_raw_with_allocator(this);
            // ignore-tidy-undocumented-unsafe
            unsafe { Rc::decrement_strong_count_in(ptr, &alloc) }

            try { Rc::new_in(output, alloc) }
        }
    }
}

impl<T> Rc<[T]> {
    /// 构造一个新的引用计数切片（一段连续排列的数据），里面的内容尚未初始化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let mut values = Rc::<[u32]>::new_uninit_slice(3);
    ///
    /// // Deferred initialization:
    /// let data = Rc::get_mut(&mut values).unwrap();
    /// data[0].write(1);
    /// data[1].write(2);
    /// data[2].write(3);
    ///
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [1, 2, 3])
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "new_uninit", since = "1.82.0")]
    #[must_use]
    pub fn new_uninit_slice(len: usize) -> Rc<[mem::MaybeUninit<T>]> {
        // ignore-tidy-undocumented-unsafe
        unsafe { Rc::from_ptr(Rc::allocate_for_slice(len)) }
    }

    /// 构造一个新的引用计数切片，里面的内容尚未初始化，并且
    /// 这块内存都用 `0` 字节填满了。
    ///
    /// 请看 [`MaybeUninit::zeroed`][zeroed]，那里有这个方法的
    /// 正确用法和错误用法的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let values = Rc::<[u32]>::new_zeroed_slice(3);
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [0, 0, 0])
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "new_zeroed_alloc", since = "1.92.0")]
    #[must_use]
    pub fn new_zeroed_slice(len: usize) -> Rc<[mem::MaybeUninit<T>]> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Rc::from_ptr(Rc::allocate_for_layout(
                Layout::array::<T>(len).unwrap(),
                |layout| Global.allocate_zeroed(layout),
                |mem| mem.cast::<T>().cast_slice(len) as *mut RcInner<[mem::MaybeUninit<T>]>,
            ))
        }
    }
}

impl<T, A: Allocator> Rc<[T], A> {
    /// 构造一个新的引用计数切片，里面的内容尚未初始化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(get_mut_unchecked)]
    /// #![feature(allocator_ext)]
    ///
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let mut values = Rc::<[u32], _>::new_uninit_slice_in(3, System);
    ///
    /// let values = unsafe {
    ///     // Deferred initialization:
    ///     Rc::get_mut_unchecked(&mut values)[0].as_mut_ptr().write(1);
    ///     Rc::get_mut_unchecked(&mut values)[1].as_mut_ptr().write(2);
    ///     Rc::get_mut_unchecked(&mut values)[2].as_mut_ptr().write(3);
    ///
    ///     values.assume_init()
    /// };
    ///
    /// assert_eq!(*values, [1, 2, 3])
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn new_uninit_slice_in(len: usize, alloc: A) -> Rc<[mem::MaybeUninit<T>], A> {
        // ignore-tidy-undocumented-unsafe
        unsafe { Rc::from_ptr_in(Rc::allocate_for_slice_in(len, &alloc), alloc) }
    }

    /// 构造一个新的引用计数切片，里面的内容尚未初始化，并且
    /// 这块内存都用 `0` 字节填满了。
    ///
    /// 请看 [`MaybeUninit::zeroed`][zeroed]，那里有这个方法的
    /// 正确用法和错误用法的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let values = Rc::<[u32], _>::new_zeroed_slice_in(3, System);
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [0, 0, 0])
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn new_zeroed_slice_in(len: usize, alloc: A) -> Rc<[mem::MaybeUninit<T>], A> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Rc::from_ptr_in(
                Rc::allocate_for_layout(
                    Layout::array::<T>(len).unwrap(),
                    |layout| alloc.allocate_zeroed(layout),
                    |mem| mem.cast::<T>().cast_slice(len) as *mut RcInner<[mem::MaybeUninit<T>]>,
                ),
                alloc,
            )
        }
    }

    /// 把引用计数切片转换成引用计数数组（长度固定的数据序列）。
    ///
    /// 这个操作不会重新分配内存；切片底层的那片数据只是被重新解释成数组类型而已。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `self.len()` 不等于 `N`，就会返回 `Err` 变体（表示出错的那个分支），里面是原来的 `Rc<[T]>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(alloc_slice_into_array)]
    /// use std::rc::Rc;
    ///
    /// let rc_slice: Rc<[i32]> = Rc::new([1, 2, 3]);
    ///
    /// let rc_array: Rc<[i32; 3]> = rc_slice.into_array().unwrap();
    /// ```
    #[unstable(feature = "alloc_slice_into_array", issue = "148082")]
    #[inline]
    pub fn into_array<const N: usize>(self) -> Result<Rc<[T; N], A>, Self> {
        if self.len() == N {
            let (ptr, alloc) = Self::into_raw_with_allocator(self);
            let ptr = ptr as *const [T; N];

            // SAFETY: The underlying array of a slice has the exact same layout as an actual array `[T; N]` if `N` is equal to the slice's length.
            let me = unsafe { Rc::from_raw_in(ptr, alloc) };
            Ok(me)
        } else {
            Err(self)
        }
    }
}

impl<T, A: Allocator> Rc<mem::MaybeUninit<T>, A> {
    /// 转换成 `Rc<T>`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 和 [`MaybeUninit::assume_init`] 一样，
    /// 调用者必须保证里面的值
    /// 确实已经处于初始化完成的状态。
    /// 如果内容还没有完全初始化就调用它，
    /// 会立即导致未定义行为（程序可能做出任何无法预料的事）。
    ///
    /// [`MaybeUninit::assume_init`]: mem::MaybeUninit::assume_init
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let mut five = Rc::<u32>::new_uninit();
    ///
    /// // Deferred initialization:
    /// Rc::get_mut(&mut five).unwrap().write(5);
    ///
    /// let five = unsafe { five.assume_init() };
    ///
    /// assert_eq!(*five, 5)
    /// ```
    #[stable(feature = "new_uninit", since = "1.82.0")]
    #[inline]
    pub unsafe fn assume_init(self) -> Rc<T, A> {
        let (ptr, alloc) = Rc::into_inner_with_allocator(self);
        // ignore-tidy-undocumented-unsafe
        unsafe { Rc::from_inner_in(ptr.cast(), alloc) }
    }
}

impl<T: ?Sized + CloneToUninit> Rc<T> {
    /// 构造一个新的 `Rc<T>`，里面放的是 `value` 的克隆。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clone_from_ref)]
    /// use std::rc::Rc;
    ///
    /// let hello: Rc<str> = Rc::clone_from_ref("hello");
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "clone_from_ref", issue = "149075")]
    pub fn clone_from_ref(value: &T) -> Rc<T> {
        Rc::clone_from_ref_in(value, Global)
    }

    /// 构造一个新的 `Rc<T>`，里面放的是 `value` 的克隆；如果分配内存失败，就返回一个错误
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clone_from_ref)]
    /// use std::rc::Rc;
    ///
    /// let hello: Rc<str> = Rc::try_clone_from_ref("hello")?;
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "clone_from_ref", issue = "149075")]
    //#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn try_clone_from_ref(value: &T) -> Result<Rc<T>, AllocError> {
        Rc::try_clone_from_ref_in(value, Global)
    }
}

impl<T: ?Sized + CloneToUninit, A: Allocator> Rc<T, A> {
    /// 用给定的分配器构造一个新的 `Rc<T>`，里面放的是 `value` 的克隆。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clone_from_ref)]
    /// #![feature(allocator_ext)]
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let hello: Rc<str, System> = Rc::clone_from_ref_in("hello", System);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "clone_from_ref", issue = "149075")]
    //#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn clone_from_ref_in(value: &T, alloc: A) -> Rc<T, A> {
        // `in_progress` drops the allocation if we panic before finishing initializing it.
        let mut in_progress: UniqueRcUninit<T, A> = UniqueRcUninit::new(value, alloc);

        // Initialize with clone of value.
        // ignore-tidy-undocumented-unsafe
        unsafe {
            // Clone. If the clone panics, `in_progress` will be dropped and clean up.
            value.clone_to_uninit(in_progress.data_ptr().cast());
            // Cast type of pointer, now that it is initialized.
            in_progress.into_rc()
        }
    }

    /// 用给定的分配器构造一个新的 `Rc<T>`，里面放的是 `value` 的克隆；如果分配内存失败，就返回一个错误
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clone_from_ref)]
    /// #![feature(allocator_ext)]
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let hello: Rc<str, System> = Rc::try_clone_from_ref_in("hello", System)?;
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "clone_from_ref", issue = "149075")]
    //#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn try_clone_from_ref_in(value: &T, alloc: A) -> Result<Rc<T, A>, AllocError> {
        // `in_progress` drops the allocation if we panic before finishing initializing it.
        let mut in_progress: UniqueRcUninit<T, A> = UniqueRcUninit::try_new(value, alloc)?;

        // Initialize with clone of value.
        // ignore-tidy-undocumented-unsafe
        let initialized_clone = unsafe {
            // Clone. If the clone panics, `in_progress` will be dropped and clean up.
            value.clone_to_uninit(in_progress.data_ptr().cast());
            // Cast type of pointer, now that it is initialized.
            in_progress.into_rc()
        };

        Ok(initialized_clone)
    }
}

impl<T, A: Allocator> Rc<[mem::MaybeUninit<T>], A> {
    /// 转换成 `Rc<[T]>`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 和 [`MaybeUninit::assume_init`] 一样，
    /// 调用者必须保证里面的值
    /// 确实已经处于初始化完成的状态。
    /// 如果内容还没有完全初始化就调用它，
    /// 会立即导致未定义行为（程序可能做出任何无法预料的事）。
    ///
    /// [`MaybeUninit::assume_init`]: mem::MaybeUninit::assume_init
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let mut values = Rc::<[u32]>::new_uninit_slice(3);
    ///
    /// // Deferred initialization:
    /// let data = Rc::get_mut(&mut values).unwrap();
    /// data[0].write(1);
    /// data[1].write(2);
    /// data[2].write(3);
    ///
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [1, 2, 3])
    /// ```
    #[stable(feature = "new_uninit", since = "1.82.0")]
    #[inline]
    pub unsafe fn assume_init(self) -> Rc<[T], A> {
        let (ptr, alloc) = Rc::into_inner_with_allocator(self);
        // ignore-tidy-undocumented-unsafe
        unsafe { Rc::from_ptr_in(ptr.as_ptr() as _, alloc) }
    }
}

impl<T: ?Sized> Rc<T> {
    /// 用一个裸指针（没有引用那样的安全保证的指针）构造一个 `Rc<T>`。
    ///
    /// 这个裸指针必须是之前调用
    /// [`Rc<U>::into_raw`][into_raw] 或 [`Rc<U>::into_raw_with_allocator`][into_raw_with_allocator] 得到的。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * 创建 `Rc<T>` 时用的指针，如果不是由
    ///   [`Rc<U>::into_raw`][into_raw] 或 [`Rc<U>::into_raw_with_allocator`][into_raw_with_allocator]
    ///   返回的，就属于未定义行为。
    /// * 如果 `U` 的大小是编译时已知的（sized），它的大小和对齐要求（地址必须是指定数的倍数）就必须和 `T` 相同。这
    ///   在 `U` 就是 `T` 时自然成立。
    /// * 如果 `U` 是大小不确定的（unsized），它的数据指针必须在大小和
    ///   对齐要求上都和 `T` 相同。如果 `Rc<U>` 是先通过
    ///   `Rc<T>` 构造出来的，之后又通过[转成大小不确定类型的强制转换（unsized coercion）][unsized coercion]转成了 `Rc<U>`，
    ///   这自然成立。
    /// * 注意，如果 `U` 或 `U` 的数据指针并不是 `T`，只是大小
    ///   和对齐要求相同，这基本上就相当于把引用 transmute（按原始比特重新解释）成了别的类型。
    ///   关于这种情况下有哪些限制，请看 [`mem::transmute`][transmute]，
    ///   那里有更多信息。
    /// * 这个裸指针必须指向一块由全局分配器（为整个程序分配和释放内存的部件）分配的内存
    /// * 使用 `from_raw` 的人必须保证，同一个 `T` 值只被
    ///   丢弃一次。
    ///
    /// 这个函数是 unsafe（不安全）的，因为使用不当可能导致内存不安全，
    /// 即使返回的 `Rc<T>` 从未被访问过也是如此。
    ///
    /// [into_raw]: Rc::into_raw
    /// [into_raw_with_allocator]: Rc::into_raw_with_allocator
    /// [transmute]: core::mem::transmute
    /// [unsized coercion]: https://doc.rust-lang.org/reference/type-coercions.html#unsized-coercions
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let x = Rc::new("hello".to_owned());
    /// let x_ptr = Rc::into_raw(x);
    ///
    /// unsafe {
    ///     // Convert back to an `Rc` to prevent leak.
    ///     let x = Rc::from_raw(x_ptr);
    ///     assert_eq!(&*x, "hello");
    ///
    ///     // Further calls to `Rc::from_raw(x_ptr)` would be memory-unsafe.
    /// }
    ///
    /// // The memory was freed when `x` went out of scope above, so `x_ptr` is now dangling!
    /// ```
    ///
    /// 把切片转换回它原来的数组：
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let x: Rc<[u32]> = Rc::new([1, 2, 3]);
    /// let x_ptr: *const [u32] = Rc::into_raw(x);
    ///
    /// unsafe {
    ///     let x: Rc<[u32; 3]> = Rc::from_raw(x_ptr.cast::<[u32; 3]>());
    ///     assert_eq!(&*x, &[1, 2, 3]);
    /// }
    /// ```
    #[inline]
    #[stable(feature = "rc_raw", since = "1.17.0")]
    pub unsafe fn from_raw(ptr: *const T) -> Self {
        // ignore-tidy-undocumented-unsafe
        unsafe { Self::from_raw_in(ptr, Global) }
    }

    /// 消耗这个 `Rc`，并返回它所包裹的指针。
    ///
    /// 为了避免内存泄漏（该归还的内存一直没归还），必须把这个指针转换回 `Rc`，方法是
    /// 使用 [`Rc::from_raw`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let x = Rc::new("hello".to_owned());
    /// let x_ptr = Rc::into_raw(x);
    /// assert_eq!(unsafe { &*x_ptr }, "hello");
    /// # // Prevent leaks for Miri.
    /// # drop(unsafe { Rc::from_raw(x_ptr) });
    /// ```
    #[must_use = "losing the pointer will leak memory"]
    #[stable(feature = "rc_raw", since = "1.17.0")]
    #[lint::never_returns_null_ptr]
    pub fn into_raw(this: Self) -> *const T {
        let this = ManuallyDrop::new(this);
        Self::as_ptr(&*this)
    }

    /// 把与传入指针关联的那个 `Rc<T>` 的强引用计数
    /// 增加一。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须是通过 [`Rc::into_raw`] 得到的，并且必须满足
    /// [`Rc::from_raw_in`] 里规定的那些布局要求。
    /// 与它关联的 `Rc` 实例必须有效（也就是说，强引用计数至少为
    /// 1），并且在整个方法执行期间都如此；`ptr` 还必须指向一块
    /// 由全局分配器分配的内存。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    ///
    /// unsafe {
    ///     let ptr = Rc::into_raw(five);
    ///     Rc::increment_strong_count(ptr);
    ///
    ///     let five = Rc::from_raw(ptr);
    ///     assert_eq!(2, Rc::strong_count(&five));
    /// #   // Prevent leaks for Miri.
    /// #   Rc::decrement_strong_count(ptr);
    /// }
    /// ```
    #[inline]
    #[stable(feature = "rc_mutate_strong_count", since = "1.53.0")]
    pub unsafe fn increment_strong_count(ptr: *const T) {
        // ignore-tidy-undocumented-unsafe
        unsafe { Self::increment_strong_count_in(ptr, Global) }
    }

    /// 把与传入指针关联的那个 `Rc<T>` 的强引用计数
    /// 减少一。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须是通过 `Rc::into_raw` 得到的，并且必须满足
    /// [`Rc::from_raw_in`][from_raw_in] 里规定的那些布局要求。
    /// 调用这个方法时，与它关联的 `Rc` 实例必须有效（也就是说，强引用计数至少为
    /// 1）；`ptr` 还必须指向一块
    /// 由全局分配器分配的内存。这个方法可以用来释放最后一个 `Rc` 以及
    /// 它背后的存储空间；但在最后一个 `Rc` 被释放之后，就**不应该**再调用它。
    ///
    /// [from_raw_in]: Rc::from_raw_in
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    ///
    /// unsafe {
    ///     let ptr = Rc::into_raw(five);
    ///     Rc::increment_strong_count(ptr);
    ///
    ///     let five = Rc::from_raw(ptr);
    ///     assert_eq!(2, Rc::strong_count(&five));
    ///     Rc::decrement_strong_count(ptr);
    ///     assert_eq!(1, Rc::strong_count(&five));
    /// }
    /// ```
    #[inline]
    #[stable(feature = "rc_mutate_strong_count", since = "1.53.0")]
    pub unsafe fn decrement_strong_count(ptr: *const T) {
        // ignore-tidy-undocumented-unsafe
        unsafe { Self::decrement_strong_count_in(ptr, Global) }
    }

    /// 获取指向给定裸指针背后那块已分配内存的强（`Rc`）指针的个数。
    ///
    /// 这个方法不会消耗也不会丢弃这个指针背后的 `Rc`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须指向一个仍然存活的 `Rc` 所分配的内存中的值，并且带有有效的元数据（地址之外的补充信息），例如
    /// 由 [`Rc::into_raw`]、
    /// [`Rc::into_raw_with_allocator`] 或 [`Rc::as_ptr`] 返回的指针。
    /// `T` 必须和那个值有相同的对齐要求（地址必须是指定数的倍数）。
    /// 在整个方法执行期间，与它关联的 `Rc` 实例必须有效（也就是说，强引用计数至少为
    /// 1）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(arc_raw_get_strong)]
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    /// let _also_five = Rc::clone(&five);
    /// let ptr = Rc::into_raw(five);
    ///
    /// unsafe {
    ///     assert_eq!(2, Rc::strong_count_from_raw(ptr));
    ///
    ///     // Convert back to an `Rc` to avoid leaking memory.
    ///     let five = Rc::from_raw(ptr);
    ///     assert_eq!(2, Rc::strong_count(&five));
    /// }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "arc_raw_get_strong", issue = "157021")]
    pub unsafe fn strong_count_from_raw(ptr: *const T) -> usize {
        // SAFETY: Upheld by caller.
        let offset = unsafe { data_offset(ptr) };
        // Reverse the offset to find the original RcInner.
        // SAFETY: Caller ensures this pointer was to an `Rc` allocation,
        // so offsetting must be inbounds.
        let rc_ptr = unsafe { ptr.byte_sub(offset) as *mut RcInner<T> };
        // SAFETY: Per the above, an `RcInner` is stored here.
        unsafe { (*rc_ptr).strong.get() }
    }
}

impl<T: ?Sized, A: Allocator> Rc<T, A> {
    /// 返回一个指向底层分配器的引用。
    ///
    /// 注意：这里用的是关联函数（要通过类型名来调用的函数），所以必须
    /// 写成 `Rc::allocator(&r)`，而不是 `r.allocator()`。这样
    /// 做是为了避免和内部类型的方法发生冲突。
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn allocator(this: &Self) -> &A {
        &this.alloc
    }

    /// 消耗这个 `Rc`，并返回它包裹的指针和分配器。
    ///
    /// 为了避免内存泄漏（该归还的内存一直没归还），必须把这个指针转换回 `Rc`，方法是
    /// 使用 [`Rc::from_raw_in`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let x = Rc::new_in("hello".to_owned(), System);
    /// let (ptr, alloc) = Rc::into_raw_with_allocator(x);
    /// assert_eq!(unsafe { &*ptr }, "hello");
    /// let x = unsafe { Rc::from_raw_in(ptr, alloc) };
    /// assert_eq!(&*x, "hello");
    /// ```
    #[must_use = "losing the pointer will leak memory"]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn into_raw_with_allocator(this: Self) -> (*const T, A) {
        let this = mem::ManuallyDrop::new(this);
        let ptr = Self::as_ptr(&this);
        // SAFETY: `this` is ManuallyDrop so the allocator will not be double-dropped
        let alloc = unsafe { ptr::read(&this.alloc) };
        (ptr, alloc)
    }

    /// 提供一个指向数据的裸指针。
    ///
    /// 各种引用计数都不会受到任何影响，这个 `Rc` 也不会被消耗。只要
    /// 这个 `Rc` 的强引用计数还大于 0，这个指针就有效。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let x = Rc::new(0);
    /// let y = Rc::clone(&x);
    /// let x_ptr = Rc::as_ptr(&x);
    /// assert_eq!(x_ptr, Rc::as_ptr(&y));
    /// assert_eq!(unsafe { *x_ptr }, 0);
    /// ```
    #[stable(feature = "weak_into_raw", since = "1.45.0")]
    #[lint::never_returns_null_ptr]
    pub fn as_ptr(this: &Self) -> *const T {
        let ptr: *mut RcInner<T> = NonNull::as_ptr(this.ptr);

        // SAFETY: This cannot go through Deref::deref or Rc::inner because
        // this is required to retain raw/mut provenance such that e.g. `get_mut` can
        // write through the pointer after the Rc is recovered through `from_raw`.
        unsafe { &raw mut (*ptr).value }
    }

    /// 用裸指针（不带普通引用的安全保证的指针）创建 `Rc<T, A>`，这块内存来自给定的分配器。
    ///
    /// 这个裸指针必须是之前由下面两个函数中的一个返回的：[`Rc<U,
    /// A>::into_raw`][into_raw] 或 [`Rc<U, A>::into_raw_with_allocator`][into_raw_with_allocator]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * 用一个指针创建 `Rc<T, A>`，但这个指针并不是调用
    ///   [`Rc<U, A>::into_raw`][into_raw] 或 [`Rc<U, A>::into_raw_with_allocator`][into_raw_with_allocator]
    ///   返回的，这就属于未定义行为（Rust 不规定会发生什么）。
    /// * 如果 `U` 有固定大小（大小在编译时就确定），它的大小就必须和 `T` 一样，
    ///   对齐方式（数据在内存中的起始地址要满足的倍数要求）也一样。如果 `U` 就是 `T`，这自然成立。
    /// * 如果 `U` 的大小在编译时并不固定，那么指向其数据的指针必须
    ///   和 `T` 具有相同的大小和对齐方式。如果这个 `Rc<U, A>` 最初
    ///   是用 `Rc<T, A>` 创建的，之后才经过[无尺寸强制转换][unsized coercion]（unsized coercion）变成 `Rc<U, A>`，
    ///   这一点自然成立。
    /// * 注意，如果 `U` 或者 `U` 的数据指针所指的并不是 `T`，只是大小
    ///   和对齐方式相同，那么这基本上等同于把一种类型的引用强行当成另一种类型的引用来用
    ///   （即 transmute）。关于这种情况有哪些限制，请参阅 [`mem::transmute`][transmute]，
    ///   那里有更多信息。
    /// * 这个裸指针必须指向由 `alloc` 分配的一块内存。
    /// * 调用 `from_raw` 的人必须保证，同一个 `T` 值只会被销毁（drop，
    ///   即执行它的清理代码）一次。
    ///
    /// 这个函数是不安全的（unsafe），因为使用不当可能导致内存不安全（程序可能访问不该访问的内存），
    /// 即使返回的 `Rc<T, A>` 从来没有被访问过。
    ///
    /// [into_raw]: Rc::into_raw
    /// [into_raw_with_allocator]: Rc::into_raw_with_allocator
    /// [transmute]: core::mem::transmute
    /// [unsized coercion]: https://doc.rust-lang.org/reference/type-coercions.html#unsized-coercions
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let x = Rc::new_in("hello".to_owned(), System);
    /// let (x_ptr, _alloc) = Rc::into_raw_with_allocator(x);
    ///
    /// unsafe {
    ///     // Convert back to an `Rc` to prevent leak.
    ///     let x = Rc::from_raw_in(x_ptr, System);
    ///     assert_eq!(&*x, "hello");
    ///
    ///     // Further calls to `Rc::from_raw(x_ptr)` would be memory-unsafe.
    /// }
    ///
    /// // The memory was freed when `x` went out of scope above, so `x_ptr` is now dangling!
    /// ```
    ///
    /// 把切片（一段连续的元素）转回原来的数组：
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let x: Rc<[u32], _> = Rc::new_in([1, 2, 3], System);
    /// let x_ptr: *const [u32] = Rc::into_raw_with_allocator(x).0;
    ///
    /// unsafe {
    ///     let x: Rc<[u32; 3], _> = Rc::from_raw_in(x_ptr.cast::<[u32; 3]>(), System);
    ///     assert_eq!(&*x, &[1, 2, 3]);
    /// }
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub unsafe fn from_raw_in(ptr: *const T, alloc: A) -> Self {
        // ignore-tidy-undocumented-unsafe
        let offset = unsafe { data_offset(ptr) };

        // Reverse the offset to find the original RcInner.
        // ignore-tidy-undocumented-unsafe
        let rc_ptr = unsafe { ptr.byte_sub(offset) as *mut RcInner<T> };

        // ignore-tidy-undocumented-unsafe
        unsafe { Self::from_ptr_in(rc_ptr, alloc) }
    }

    /// 为这块分配的内存新建一个 [`Weak`] 指针（弱指针：不拥有数据，也不阻止数据被销毁）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    ///
    /// let weak_five = Rc::downgrade(&five);
    /// ```
    #[must_use = "this returns a new `Weak` pointer, \
                  without modifying the original `Rc`"]
    #[stable(feature = "rc_weak", since = "1.4.0")]
    pub fn downgrade(this: &Self) -> Weak<T, A>
    where
        A: AllocatorClone,
    {
        this.inner().inc_weak();
        // Make sure we do not create a dangling Weak
        debug_assert!(!is_dangling(this.ptr.as_ptr()));
        Weak { ptr: this.ptr, alloc: this.alloc.clone() }
    }

    /// 获取指向这块分配的内存的 [`Weak`] 指针的数量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    /// let _weak_five = Rc::downgrade(&five);
    ///
    /// assert_eq!(1, Rc::weak_count(&five));
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rc_counts", since = "1.15.0")]
    pub fn weak_count(this: &Self) -> usize {
        this.inner().weak() - 1
    }

    /// 获取指向这块分配的内存的强指针（即 `Rc`）的数量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    /// let _also_five = Rc::clone(&five);
    ///
    /// assert_eq!(2, Rc::strong_count(&five));
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rc_counts", since = "1.15.0")]
    pub fn strong_count(this: &Self) -> usize {
        this.inner().strong()
    }

    /// 把给定指针所对应的 `Rc<T>` 的强引用计数（记录有多少个指针
    /// 共同拥有这份数据）加一。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须是通过 `Rc::into_raw` 得到的，并且必须满足
    /// [`Rc::from_raw_in`][from_raw_in] 中规定的同样的内存布局（数据在内存中的排列方式）要求。
    /// 在这个方法执行的整个期间，关联的 `Rc` 实例必须有效（也就是说，强引用计数
    /// 至少为 1）；并且 `ptr` 必须指向一块内存，
    /// 这块内存是由 `alloc` 分配的。
    ///
    /// [from_raw_in]: Rc::from_raw_in
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let five = Rc::new_in(5, System);
    ///
    /// unsafe {
    ///     let (ptr, _alloc) = Rc::into_raw_with_allocator(five);
    ///     Rc::increment_strong_count_in(ptr, System);
    ///
    ///     let five = Rc::from_raw_in(ptr, System);
    ///     assert_eq!(2, Rc::strong_count(&five));
    /// #   // Prevent leaks for Miri.
    /// #   Rc::decrement_strong_count_in(ptr, System);
    /// }
    /// ```
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub unsafe fn increment_strong_count_in(ptr: *const T, alloc: A)
    where
        A: AllocatorClone,
    {
        // Retain Rc, but don't touch refcount by wrapping in ManuallyDrop
        // ignore-tidy-undocumented-unsafe
        let rc = unsafe { mem::ManuallyDrop::new(Rc::<T, A>::from_raw_in(ptr, alloc)) };
        // Now increase refcount, but don't drop new refcount either
        let _rc_clone: mem::ManuallyDrop<_> = rc.clone();
    }

    /// 把给定指针所对应的 `Rc<T>` 的强引用计数（记录有多少个指针
    /// 共同拥有这份数据）减一。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须是通过 `Rc::into_raw` 得到的，并且必须满足
    /// [`Rc::from_raw_in`][from_raw_in] 中规定的同样的内存布局（数据在内存中的排列方式）要求。
    /// 调用这个方法时，关联的 `Rc` 实例必须有效（也就是说，强引用计数
    /// 至少为 1）；并且 `ptr` 必须指向一块内存，
    /// 这块内存是由 `alloc` 分配的。这个方法可以用来释放最后一个 `Rc` 和
    /// 它背后的存储空间，但在最后一个 `Rc` 被释放之后，**不应**再调用它。
    ///
    /// [from_raw_in]: Rc::from_raw_in
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::rc::Rc;
    /// use std::alloc::System;
    ///
    /// let five = Rc::new_in(5, System);
    ///
    /// unsafe {
    ///     let (ptr, _alloc) = Rc::into_raw_with_allocator(five);
    ///     Rc::increment_strong_count_in(ptr, System);
    ///
    ///     let five = Rc::from_raw_in(ptr, System);
    ///     assert_eq!(2, Rc::strong_count(&five));
    ///     Rc::decrement_strong_count_in(ptr, System);
    ///     assert_eq!(1, Rc::strong_count(&five));
    /// }
    /// ```
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub unsafe fn decrement_strong_count_in(ptr: *const T, alloc: A) {
        // SAFETY: Upheld by caller.
        unsafe { drop(Rc::from_raw_in(ptr, alloc)) };
    }

    /// 判断它是否是指向底层数据的唯一引用。
    ///
    /// 如果没有其他 `Rc` 或 [`Weak`]（弱指针）指向同一块分配的内存，就返回 `true`；
    /// 否则返回 `false`。
    ///
    /// 如果这个函数返回 `true`，那么只要在这期间没有克隆出新的指针，
    /// 就可以保证在这个 `Rc` 上调用 [`get_mut_unchecked`] 是安全的。
    ///
    /// 如果在检查和使用检查结果之间，这个 `Rc` 被克隆（复制出新的指针）或降级（转成弱指针），
    /// 检查结果就会过时。所以请确保在检查和使用之间，没有创建新的 `Rc` 或 `Weak`
    /// 指针。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(arc_is_unique)]
    ///
    /// use std::rc::Rc;
    ///
    /// let x = Rc::new(3);
    /// assert!(Rc::is_unique(&x));
    ///
    /// let y = Rc::clone(&x);
    /// assert!(!Rc::is_unique(&x));
    /// drop(y);
    ///
    /// // Weak references also count, because they could be upgraded at any time.
    /// let z = Rc::downgrade(&x);
    /// assert!(!Rc::is_unique(&x));
    /// ```
    ///
    /// # <a id="pointer-invalidation"></a>指针失效
    ///
    /// 这个函数的返回值总是和 `Rc::get_mut(rc).is_some()` 相同。不过，
    /// 和那个操作不同，它不会产生任何指向底层数据的可变引用，
    /// 也就是说，这次调用不会让任何指向 `Rc` 里数据的指针失效。所以，
    /// 下面这段代码是合法的：
    ///
    /// ```
    /// #![feature(arc_is_unique)]
    ///
    /// use std::rc::Rc;
    ///
    /// let rc = Rc::new(5);
    /// let pointer: *const i32 = &*rc;
    /// assert!(Rc::is_unique(&rc));
    /// assert_eq!(unsafe { *pointer }, 5);
    /// ```
    ///
    /// 如果做下面这些改动，这个例子就会变得不健全（unsound，即可能破坏内存安全）：
    ///
    /// - 用 `Rc::get_mut` 创建一个可变引用，同时又通过
    ///   `pointer` 访问这个值。
    /// - 在通过 `pointer` 取值之前先销毁（drop）`rc`，使它悬空（指向已经释放的内存）。
    ///
    /// [`get_mut_unchecked`]: Self::get_mut_unchecked
    #[inline]
    #[unstable(feature = "arc_is_unique", issue = "138938")]
    pub fn is_unique(this: &Self) -> bool {
        Rc::weak_count(this) == 0 && Rc::strong_count(this) == 1
    }

    /// 返回一个指向给定 `Rc` 内部数据的可变引用，前提是没有
    /// 其他 `Rc` 或 [`Weak`]（弱指针）指向同一块分配的内存。
    ///
    /// 否则返回 [`None`]，因为修改一个被共享的值
    /// 并不安全。
    ///
    /// 另请参见 [`make_mut`][make_mut]，它会 [`clone`][clone]
    /// 内部的值（在还有其他 `Rc` 指针的情况下）。
    ///
    /// [make_mut]: Rc::make_mut
    /// [clone]: Clone::clone
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let mut x = Rc::new(3);
    /// *Rc::get_mut(&mut x).unwrap() = 4;
    /// assert_eq!(*x, 4);
    ///
    /// let _y = Rc::clone(&x);
    /// assert!(Rc::get_mut(&mut x).is_none());
    /// ```
    #[inline]
    #[stable(feature = "rc_unique", since = "1.4.0")]
    pub fn get_mut(this: &mut Self) -> Option<&mut T> {
        // SAFETY: Ensured by uniqueness check.
        if Rc::is_unique(this) { unsafe { Some(Rc::get_mut_unchecked(this)) } } else { None }
    }

    /// 返回一个指向给定 `Rc` 内部数据的可变引用，
    /// 不做任何检查。
    ///
    /// 另请参见 [`get_mut`]，它是安全的，并且会做必要的检查。
    ///
    /// [`get_mut`]: Rc::get_mut
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果存在其他指向同一块分配的内存的 `Rc` 或 [`Weak`] 指针，那么在返回的借用
    /// （borrow，临时使用数据的这段时间）有效期间，它们都不能被解引用（顺着指针取值），
    /// 也不能有正在进行的借用；而且它们内部的类型必须和这个 Rc 的内部类型
    /// 完全相同（包括生命周期，即引用能使用的期限）。如果不存在这样的指针，
    /// 这个条件自然成立，比如在刚调用完 `Rc::new` 之后。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(get_mut_unchecked)]
    ///
    /// use std::rc::Rc;
    ///
    /// let mut x = Rc::new(String::new());
    /// unsafe {
    ///     Rc::get_mut_unchecked(&mut x).push_str("foo")
    /// }
    /// assert_eq!(*x, "foo");
    /// ```
    /// 其他指向同一块分配的内存的 `Rc` 指针，必须是同一种类型的。
    /// ```no_run
    /// #![feature(get_mut_unchecked)]
    ///
    /// use std::rc::Rc;
    ///
    /// let x: Rc<str> = Rc::from("Hello, world!");
    /// let mut y: Rc<[u8]> = x.clone().into();
    /// unsafe {
    ///     // this is Undefined Behavior, because x's inner type is str, not [u8]
    ///     Rc::get_mut_unchecked(&mut y).fill(0xff); // 0xff is invalid in UTF-8
    /// }
    /// println!("{}", &*x); // Invalid UTF-8 in a str
    /// ```
    /// 其他指向同一块分配的内存的 `Rc` 指针，必须是完全相同的类型，包括生命周期。
    /// ```no_run
    /// #![feature(get_mut_unchecked)]
    ///
    /// use std::rc::Rc;
    ///
    /// let x: Rc<&str> = Rc::new("Hello, world!");
    /// {
    ///     let s = String::from("Oh, no!");
    ///     let mut y: Rc<&str> = x.clone();
    ///     unsafe {
    ///         // this is Undefined Behavior, because x's inner type
    ///         // is &'long str, not &'short str
    ///         *Rc::get_mut_unchecked(&mut y) = &s;
    ///     }
    /// }
    /// println!("{}", &*x); // Use-after-free
    /// ```
    #[inline]
    #[unstable(feature = "get_mut_unchecked", issue = "63292")]
    pub unsafe fn get_mut_unchecked(this: &mut Self) -> &mut T {
        // SAFETY: We are careful to *not* create a reference covering the "count" fields,
        // as this would conflict with accesses to the reference counts (e.g. by `Weak`).
        // Otherwise, exclusivity is upheld by the caller.
        unsafe { &mut (*this.ptr.as_ptr()).value }
    }

    /// 如果两个 `Rc` 指向同一块分配的内存，就返回 `true`，判断方式类似于
    /// [`ptr::addr_eq`]。这个函数会忽略宽指针（除了地址还带着额外信息的指针）中的元数据（那部分额外信息）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    /// let same_five = Rc::clone(&five);
    /// let other_five = Rc::new(5);
    ///
    /// assert!(Rc::ptr_eq(&five, &same_five));
    /// assert!(!Rc::ptr_eq(&five, &other_five));
    /// ```
    #[inline]
    #[stable(feature = "ptr_eq", since = "1.17.0")]
    pub fn ptr_eq(this: &Self, other: &Self) -> bool {
        ptr::addr_eq(this.ptr.as_ptr(), other.ptr.as_ptr())
    }
}

#[cfg(not(no_global_oom_handling))]
impl<T: ?Sized + CloneToUninit, A: AllocatorClone> Rc<T, A> {
    /// 创建一个指向给定 `Rc` 内部数据的可变引用。
    ///
    /// 如果还有其他 `Rc` 指针指向同一块分配的内存，那么 `make_mut` 会
    /// 把内部的值 [`clone`] 到一块新分配的内存里，以保证对它的所有权是独有的。这种做法也
    /// 叫做写时复制（clone-on-write）。
    ///
    /// 不过，如果没有其他 `Rc` 指针指向这块分配的内存，却有一些 [`Weak`]（弱指针）
    /// 指针，那么这些 [`Weak`] 指针就会和这块内存断开联系，内部的值也不会
    /// 被克隆。
    ///
    /// 另请参见 [`get_mut`]，它会直接失败，而不是克隆内部的值
    /// 或者让 [`Weak`] 指针断开联系。
    ///
    /// [`clone`]: Clone::clone
    /// [`get_mut`]: Rc::get_mut
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let mut data = Rc::new(5);
    ///
    /// *Rc::make_mut(&mut data) += 1;         // Won't clone anything
    /// let mut other_data = Rc::clone(&data); // Won't clone inner data
    /// *Rc::make_mut(&mut data) += 1;         // Clones inner data
    /// *Rc::make_mut(&mut data) += 1;         // Won't clone anything
    /// *Rc::make_mut(&mut other_data) *= 2;   // Won't clone anything
    ///
    /// // Now `data` and `other_data` point to different allocations.
    /// assert_eq!(*data, 8);
    /// assert_eq!(*other_data, 12);
    /// ```
    ///
    /// [`Weak`] 指针将会断开联系：
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let mut data = Rc::new(75);
    /// let weak = Rc::downgrade(&data);
    ///
    /// assert!(75 == *data);
    /// assert!(75 == *weak.upgrade().unwrap());
    ///
    /// *Rc::make_mut(&mut data) += 1;
    ///
    /// assert!(76 == *data);
    /// assert!(weak.upgrade().is_none());
    /// ```
    #[inline]
    #[stable(feature = "rc_unique", since = "1.4.0")]
    pub fn make_mut(this: &mut Self) -> &mut T {
        let size_of_val = size_of_val::<T>(&**this);

        if Rc::strong_count(this) != 1 {
            // Gotta clone the data, there are other Rcs.
            *this = Rc::clone_from_ref_in(&**this, this.alloc.clone());
        } else if Rc::weak_count(this) != 0 {
            // Can just steal the data, all that's left is Weaks

            let mut in_progress: UniqueRcUninit<T, A> =
                UniqueRcUninit::new(&**this, this.alloc.clone());
            // ignore-tidy-undocumented-unsafe
            unsafe {
                // Initialize `in_progress` with move of **this.
                // We have to express this in terms of bytes because `T: ?Sized`; there is no
                // operation that just copies a value based on its `size_of_val()`.
                ptr::copy_nonoverlapping(
                    ptr::from_ref(&**this).cast::<u8>(),
                    in_progress.data_ptr().cast::<u8>(),
                    size_of_val,
                );

                // This leaves us with 0 strong refs, so the data has
                // effectively been moved to the new rc.
                this.inner().dec_strong();

                // Remove implicit strong-weak ref (no need to craft a fake
                // Weak here -- we know other Weaks can clean up for us)
                this.inner().dec_weak();

                // Last chance to not accidentally forget the allocator.
                // Only drop at the end of the scope to avoid panics.
                let _alloc = ptr::read(&this.alloc);

                // Replace `this` with newly constructed Rc that has the moved data.
                ptr::write(this, in_progress.into_rc());
            }
        }
        // SAFETY: We're guaranteed that the pointer
        // returned is the *only* pointer that will ever be returned to T. Our
        // reference count is guaranteed to be 1 at this point, and we required
        // the `Rc<T>` itself to be `mut`, so we're returning the only possible
        // reference to the allocation.
        unsafe { &mut this.ptr.as_mut().value }
    }
}

impl<T: Clone, A: Allocator> Rc<T, A> {
    /// 如果这是指向 `T` 的唯一引用，就把它取出来并返回。
    /// 否则，就克隆 `T`，并返回克隆出来的那份。
    ///
    /// 假设 `rc_t` 的类型是 `Rc<T>`，这个函数在效果上等同于
    /// `(*rc_t).clone()`，但会尽可能避免克隆内部的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # use std::{ptr, rc::Rc};
    /// let inner = String::from("test");
    /// let ptr = inner.as_ptr();
    ///
    /// let rc = Rc::new(inner);
    /// let inner = Rc::unwrap_or_clone(rc);
    /// // The inner value was not cloned
    /// assert!(ptr::eq(ptr, inner.as_ptr()));
    ///
    /// let rc = Rc::new(inner);
    /// let rc2 = rc.clone();
    /// let inner = Rc::unwrap_or_clone(rc);
    /// // Because there were 2 references, we had to clone the inner value.
    /// assert!(!ptr::eq(ptr, inner.as_ptr()));
    /// // `rc2` is the last reference, so when we unwrap it we get back
    /// // the original `String`.
    /// let inner = Rc::unwrap_or_clone(rc2);
    /// assert!(ptr::eq(ptr, inner.as_ptr()));
    /// ```
    #[inline]
    #[stable(feature = "arc_unwrap_or_clone", since = "1.76.0")]
    pub fn unwrap_or_clone(this: Self) -> T {
        Rc::try_unwrap(this).unwrap_or_else(|rc| (*rc).clone())
    }
}

impl<A: Allocator> Rc<dyn Any, A> {
    /// 尝试把 `Rc<dyn Any>` 向下转型（downcast，转回它本来的具体类型）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    /// use std::rc::Rc;
    ///
    /// fn print_if_string(value: Rc<dyn Any>) {
    ///     if let Ok(string) = value.downcast::<String>() {
    ///         println!("String ({}): {}", string.len(), string);
    ///     }
    /// }
    ///
    /// let my_string = "Hello World".to_string();
    /// print_if_string(Rc::new(my_string));
    /// print_if_string(Rc::new(0i8));
    /// ```
    #[inline]
    #[stable(feature = "rc_downcast", since = "1.29.0")]
    pub fn downcast<T: Any>(self) -> Result<Rc<T, A>, Self> {
        if (*self).is::<T>() {
            // SAFETY: Check ensures typecast is corrext.
            unsafe {
                let (ptr, alloc) = Rc::into_inner_with_allocator(self);
                Ok(Rc::from_inner_in(ptr.cast(), alloc))
            }
        } else {
            Err(self)
        }
    }

    /// 把 `Rc<dyn Any>` 向下转型（转回它本来的具体类型）。
    ///
    /// 想用安全的版本，请看 [`downcast`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(downcast_unchecked)]
    ///
    /// use std::any::Any;
    /// use std::rc::Rc;
    ///
    /// let x: Rc<dyn Any> = Rc::new(1_usize);
    ///
    /// unsafe {
    ///     assert_eq!(*x.downcast_unchecked::<usize>(), 1);
    /// }
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 里面装的值必须是 `T` 类型。用错误的类型
    /// 调用这个方法属于*未定义行为*（Rust 不规定会发生什么）。
    ///
    /// [`downcast`]: Self::downcast
    #[inline]
    #[unstable(feature = "downcast_unchecked", issue = "90850")]
    pub unsafe fn downcast_unchecked<T: Any>(self) -> Rc<T, A> {
        // SAFETY: Caller ensures typecast is correct.
        unsafe {
            let (ptr, alloc) = Rc::into_inner_with_allocator(self);
            Rc::from_inner_in(ptr.cast(), alloc)
        }
    }
}

impl<T: ?Sized> Rc<T> {
    /// 分配一个 `RcInner<T>`，为内部值留出足够的空间；
    /// 这个内部值可能大小不定，它的内存布局（数据在内存中的排列方式）由参数提供。
    ///
    /// 会用数据指针作为参数调用函数 `mem_to_rc_inner`，
    /// 它必须返回一个指向 `RcInner<T>` 的指针（可能是宽指针，即带额外信息的指针）。
    #[cfg(not(no_global_oom_handling))]
    unsafe fn allocate_for_layout(
        value_layout: Layout,
        allocate: impl FnOnce(Layout) -> Result<NonNull<[u8]>, AllocError>,
        mem_to_rc_inner: impl FnOnce(*mut u8) -> *mut RcInner<T>,
    ) -> *mut RcInner<T> {
        let layout = rc_inner_layout_for_value_layout(value_layout);
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Rc::try_allocate_for_layout(value_layout, allocate, mem_to_rc_inner)
                .unwrap_or_else(|_| handle_alloc_error(layout))
        }
    }

    /// 分配一个 `RcInner<T>`，为内部值留出足够的空间；
    /// 这个内部值可能大小不定，它的内存布局（数据在内存中的排列方式）由参数提供，
    /// 如果分配失败，就返回一个错误。
    ///
    /// 会用数据指针作为参数调用函数 `mem_to_rc_inner`，
    /// 它必须返回一个指向 `RcInner<T>` 的指针（可能是宽指针，即带额外信息的指针）。
    #[inline]
    unsafe fn try_allocate_for_layout(
        value_layout: Layout,
        allocate: impl FnOnce(Layout) -> Result<NonNull<[u8]>, AllocError>,
        mem_to_rc_inner: impl FnOnce(*mut u8) -> *mut RcInner<T>,
    ) -> Result<*mut RcInner<T>, AllocError> {
        let layout = rc_inner_layout_for_value_layout(value_layout);

        // Allocate for the layout.
        let ptr = allocate(layout)?;

        // Initialize the RcInner
        let inner = mem_to_rc_inner(ptr.as_non_null_ptr().as_ptr());
        // ignore-tidy-undocumented-unsafe
        unsafe {
            debug_assert_eq!(Layout::for_value_raw(inner), layout);

            (&raw mut (*inner).strong).write(Cell::new(1));
            (&raw mut (*inner).weak).write(Cell::new(1));
        }

        Ok(inner)
    }
}

impl<T: ?Sized, A: Allocator> Rc<T, A> {
    /// 分配一个 `RcInner<T>`，为一个大小不定的内部值留出足够的空间。
    #[cfg(not(no_global_oom_handling))]
    unsafe fn allocate_for_ptr_in(ptr: *const T, alloc: &A) -> *mut RcInner<T> {
        // Allocate for the `RcInner<T>` using the given value.
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Rc::<T>::allocate_for_layout(
                Layout::for_value_raw(ptr),
                |layout| alloc.allocate(layout),
                |mem| mem.with_metadata_of(ptr as *const RcInner<T>),
            )
        }
    }

    #[cfg(not(no_global_oom_handling))]
    fn from_box_in(src: Box<T, A>) -> Rc<T, A> {
        let value_size = size_of_val(&*src);
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let ptr = Self::allocate_for_ptr_in(&*src, Box::allocator(&src));

            // Copy value as bytes
            ptr::copy_nonoverlapping(
                (&raw const *src) as *const u8,
                (&raw mut (*ptr).value) as *mut u8,
                value_size,
            );

            // Free the allocation without dropping its contents
            let (bptr, alloc) = Box::into_raw_with_allocator(src);
            let src = Box::from_raw_in(bptr as *mut mem::ManuallyDrop<T>, &alloc);
            drop(src);

            Self::from_ptr_in(ptr, alloc)
        }
    }
}

impl<T> Rc<[T]> {
    /// 按给定的长度分配一个 `RcInner<[T]>`。
    #[cfg(not(no_global_oom_handling))]
    unsafe fn allocate_for_slice(len: usize) -> *mut RcInner<[T]> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Self::allocate_for_layout(
                Layout::array::<T>(len).unwrap(),
                |layout| Global.allocate(layout),
                |mem| mem.cast::<T>().cast_slice(len) as *mut RcInner<[T]>,
            )
        }
    }

    /// 把切片（一段连续的元素）里的元素复制到一个新分配的 `Rc<[T]>` 中。
    ///
    /// # <a id="safety"></a>安全要求
    /// 调用者必须接管所有权，或者给类型加上 `T: Copy` 约束，或者加上 `T: TrivialClone` 约束。
    #[cfg(not(no_global_oom_handling))]
    unsafe fn copy_from_slice(v: &[T]) -> Rc<[T]> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let ptr = Self::allocate_for_slice(v.len());
            ptr::copy_nonoverlapping(v.as_ptr(), (&raw mut (*ptr).value) as *mut T, v.len());
            Self::from_ptr(ptr)
        }
    }

    /// 用一个已知元素个数的迭代器（iterator，能一个一个取出元素的对象）构造 `Rc<[T]>`。
    ///
    /// # <a id="safety"></a>安全要求
    /// 如果指定的大小不对，就是未定义行为（Rust 不规定会发生什么）。
    #[cfg(not(no_global_oom_handling))]
    unsafe fn from_iter_exact(iter: impl Iterator<Item = T>, len: usize) -> Rc<[T]> {
        // Panic guard while cloning T elements.
        // In the event of a panic, elements that have been written
        // into the new RcInner will be dropped, then the memory freed.
        struct Guard<T> {
            mem: NonNull<u8>,
            elems: *mut T,
            layout: Layout,
            n_elems: usize,
        }

        impl<T> Drop for Guard<T> {
            fn drop(&mut self) {
                // ignore-tidy-undocumented-unsafe
                unsafe {
                    let slice = from_raw_parts_mut(self.elems, self.n_elems);
                    ptr::drop_in_place(slice);

                    Global.deallocate(self.mem, self.layout);
                }
            }
        }

        // ignore-tidy-undocumented-unsafe
        unsafe {
            let ptr = Self::allocate_for_slice(len);

            let mem = ptr as *mut _ as *mut u8;
            let layout = Layout::for_value_raw(ptr);

            // Pointer to first element
            let elems = (&raw mut (*ptr).value) as *mut T;

            let mut guard = Guard { mem: NonNull::new_unchecked(mem), elems, layout, n_elems: 0 };

            for (i, item) in iter.enumerate() {
                ptr::write(elems.add(i), item);
                guard.n_elems += 1;
            }

            // All clear. Forget the guard so it doesn't free the new RcInner.
            mem::forget(guard);

            Self::from_ptr(ptr)
        }
    }
}

impl<T, A: Allocator> Rc<[T], A> {
    /// 按给定的长度分配一个 `RcInner<[T]>`。
    #[inline]
    #[cfg(not(no_global_oom_handling))]
    unsafe fn allocate_for_slice_in(len: usize, alloc: &A) -> *mut RcInner<[T]> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Rc::<[T]>::allocate_for_layout(
                Layout::array::<T>(len).unwrap(),
                |layout| alloc.allocate(layout),
                |mem| mem.cast::<T>().cast_slice(len) as *mut RcInner<[T]>,
            )
        }
    }
}

/// 供 `From<&[T]>` 使用的特化（specialization，为特定类型准备的专门实现）trait。
#[cfg(not(no_global_oom_handling))]
trait RcFromSlice<T> {
    fn from_slice(slice: &[T]) -> Self;
}

#[cfg(not(no_global_oom_handling))]
impl<T: Clone> RcFromSlice<T> for Rc<[T]> {
    #[inline]
    default fn from_slice(v: &[T]) -> Self {
        // ignore-tidy-undocumented-unsafe
        unsafe { Self::from_iter_exact(v.iter().cloned(), v.len()) }
    }
}

#[cfg(not(no_global_oom_handling))]
impl<T: TrivialClone> RcFromSlice<T> for Rc<[T]> {
    #[inline]
    fn from_slice(v: &[T]) -> Self {
        // SAFETY: `T` implements `TrivialClone`, so this is sound and equivalent
        // to the above.
        unsafe { Rc::copy_from_slice(v) }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized, A: Allocator> Deref for Rc<T, A> {
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &T {
        &self.inner().value
    }
}

// The API of this pointer type enforces that if the `T` is pinned, then *all*
// clones of this `Rc<T>` are wrapped as `Pin<Rc<T>>`. Since an `&Rc<T>` could
// be used to obtain an `Rc<T>` that is not wrapped in `Pin` (and later used
// with `Rc::get_mut`), this means that this type treats `&Rc<T>` as evidence
// that the `T` is not pinned. The implementations of various traits are written
// accordingly. Since this type is not fundamental, downstream crates cannot
// provide malicious implementations of any of the traits relevant for `Pin`.
#[unstable(feature = "pin_coerce_unsized_trait", issue = "150112")]
unsafe impl<T: ?Sized, A: StaticAllocator> PinSafePointer for Rc<T, A> {}

//#[unstable(feature = "unique_rc_arc", issue = "112566")]
#[unstable(feature = "pin_coerce_unsized_trait", issue = "150112")]
unsafe impl<T: ?Sized, A: StaticAllocator> PinSafePointer for UniqueRc<T, A> {}

#[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl<T: ?Sized, A: Allocator> DerefPure for Rc<T, A> {}

//#[unstable(feature = "unique_rc_arc", issue = "112566")]
#[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl<T: ?Sized, A: Allocator> DerefPure for UniqueRc<T, A> {}

#[unstable(feature = "legacy_receiver_trait", issue = "none")]
impl<T: ?Sized> LegacyReceiver for Rc<T> {}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<#[may_dangle] T: ?Sized, A: Allocator> Drop for Rc<T, A> {
    /// 销毁（drop）这个 `Rc`。
    ///
    /// 这会让强引用计数（记录有多少个指针共同拥有这份数据）减一。如果强引用
    /// 计数降到零，说明剩下的其他引用（如果有的话）只可能是
    /// [`Weak`]（弱指针），所以我们就会 `drop` 内部的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// struct Foo;
    ///
    /// impl Drop for Foo {
    ///     fn drop(&mut self) {
    ///         println!("dropped!");
    ///     }
    /// }
    ///
    /// let foo  = Rc::new(Foo);
    /// let foo2 = Rc::clone(&foo);
    ///
    /// drop(foo);    // Doesn't print anything
    /// drop(foo2);   // Prints "dropped!"
    /// ```
    #[inline]
    fn drop(&mut self) {
        self.inner().dec_strong();
        if self.inner().strong() == 0 {
            // SAFETY: `self` is not accessed after this call.
            unsafe {
                self.drop_slow();
            }
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized, A: AllocatorClone> Clone for Rc<T, A> {
    /// 克隆这个 `Rc` 指针。
    ///
    /// 这会创建另一个指向同一块分配的内存的指针，让强引用计数
    /// 加一。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    ///
    /// let _ = Rc::clone(&five);
    /// ```
    #[inline]
    fn clone(&self) -> Self {
        self.inner().inc_strong();
        // SAFETY: `ptr` comes from `self.ptr`.
        unsafe { Self::from_inner_in(self.ptr, self.alloc.clone()) }
    }
}

#[unstable(feature = "ergonomic_clones", issue = "132290")]
impl<T: ?Sized, A: AllocatorClone> UseCloned for Rc<T, A> {}

#[unstable(feature = "share_trait", issue = "156756")]
impl<T: ?Sized, A: AllocatorClone> Share for Rc<T, A> {}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Default> Default for Rc<T> {
    /// 用 `T` 的 `Default`（默认）值创建一个新的 `Rc<T>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let x: Rc<i32> = Default::default();
    /// assert_eq!(*x, 0);
    /// ```
    #[inline]
    fn default() -> Self {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Self::from_inner(Box::into_non_null(Box::write(
                Box::new_uninit(),
                RcInner { strong: Cell::new(1), weak: Cell::new(1), value: T::default() },
            )))
        }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "more_rc_default_impls", since = "1.80.0")]
impl Default for Rc<str> {
    /// 在一个 `Rc` 里创建一个空的 `str`。
    ///
    /// 它可能会、也可能不会和同一线程上的其他 Rc 共用同一块分配的内存。
    #[inline]
    fn default() -> Self {
        let rc = Rc::<[u8]>::default();
        // SAFETY: `[u8]` has the same layout as `str`.
        unsafe { Rc::from_raw(Rc::into_raw(rc) as *const str) }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "more_rc_default_impls", since = "1.80.0")]
impl<T> Default for Rc<[T]> {
    /// 在一个 `Rc` 里创建一个空的 `[T]`。
    ///
    /// 它可能会、也可能不会和同一线程上的其他 `Rc` 共用同一块分配的内存。
    #[inline]
    fn default() -> Self {
        let arr: [T; 0] = [];
        Rc::from(arr)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "pin_default_impls", since = "1.91.0")]
impl<T> Default for Pin<Rc<T>>
where
    T: ?Sized,
    Rc<T>: Default,
{
    #[inline]
    fn default() -> Self {
        // SAFETY: We own and create the pinned pointer.
        unsafe { Pin::new_unchecked(Rc::<T>::default()) }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
trait RcEqIdent<T: ?Sized + PartialEq, A: Allocator> {
    fn eq(&self, other: &Rc<T, A>) -> bool;
    fn ne(&self, other: &Rc<T, A>) -> bool;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + PartialEq, A: Allocator> RcEqIdent<T, A> for Rc<T, A> {
    #[inline]
    default fn eq(&self, other: &Rc<T, A>) -> bool {
        **self == **other
    }

    #[inline]
    default fn ne(&self, other: &Rc<T, A>) -> bool {
        **self != **other
    }
}

// Hack to allow specializing on `Eq` even though `Eq` has a method.
#[unsafe(rustc_allow_lifetime_dependent_specialization)]
pub(crate) trait MarkerEq: PartialEq<Self> {}

impl<T: ?Sized + Eq> MarkerEq for T {}

/// 我们在这里做这种特化，而不是把它做成针对 `&T` 的更通用的优化，是因为那样
/// 会给所有针对引用的相等检查都增加开销。我们假设 `Rc` 一般用来
/// 存放很大的值，这种值克隆起来慢，检查是否相等也很费事，这会让这笔开销
/// 更容易赚回来。而且，更可能出现的情况是：有两个 `Rc` 克隆
/// 指向同一个值，而不是两个 `&T`。
///
/// 只有当 `T: Eq` 时我们才能这样做，因为 `PartialEq` 可能是故意不自反的（也就是允许一个值不等于它自己）。
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + MarkerEq, A: Allocator> RcEqIdent<T, A> for Rc<T, A> {
    #[inline]
    fn eq(&self, other: &Rc<T, A>) -> bool {
        ptr::eq(self.ptr.as_ptr(), other.ptr.as_ptr()) || **self == **other
    }

    #[inline]
    fn ne(&self, other: &Rc<T, A>) -> bool {
        !ptr::eq(self.ptr.as_ptr(), other.ptr.as_ptr()) && **self != **other
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + PartialEq, A: Allocator> PartialEq for Rc<T, A> {
    /// 比较两个 `Rc` 是否相等。
    ///
    /// 两个 `Rc` 只要内部的值相等，它们就相等，即使它们
    /// 存放在不同的内存分配区中。
    ///
    /// 如果 `T` 还实现了 `Eq`（这意味着相等是自反的，也就是每个值都等于它自己），
    /// 那么指向同一块分配的内存的两个 `Rc`
    /// 一定相等。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    ///
    /// assert!(five == Rc::new(5));
    /// ```
    #[inline]
    fn eq(&self, other: &Rc<T, A>) -> bool {
        RcEqIdent::eq(self, other)
    }

    /// 比较两个 `Rc` 是否不相等。
    ///
    /// 如果两个 `Rc` 内部的值不相等，它们就不相等。
    ///
    /// 如果 `T` 还实现了 `Eq`（这意味着相等是自反的，也就是每个值都等于它自己），
    /// 那么指向同一块分配的内存的两个 `Rc`
    /// 一定相等。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    ///
    /// assert!(five != Rc::new(6));
    /// ```
    #[inline]
    fn ne(&self, other: &Rc<T, A>) -> bool {
        RcEqIdent::ne(self, other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + Eq, A: Allocator> Eq for Rc<T, A> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + PartialOrd, A: Allocator> PartialOrd for Rc<T, A> {
    /// 对两个 `Rc` 做部分比较（可能比较不出结果）。
    ///
    /// 比较方法是：对它们内部的值调用 `partial_cmp()`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    /// use std::cmp::Ordering;
    ///
    /// let five = Rc::new(5);
    ///
    /// assert_eq!(Some(Ordering::Less), five.partial_cmp(&Rc::new(6)));
    /// ```
    #[inline(always)]
    fn partial_cmp(&self, other: &Rc<T, A>) -> Option<Ordering> {
        (**self).partial_cmp(&**other)
    }

    /// 判断两个 `Rc` 是否满足小于关系。
    ///
    /// 比较方法是：对它们内部的值调用 `<`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    ///
    /// assert!(five < Rc::new(6));
    /// ```
    #[inline(always)]
    fn lt(&self, other: &Rc<T, A>) -> bool {
        **self < **other
    }

    /// 判断两个 `Rc` 是否满足小于或等于关系。
    ///
    /// 比较方法是：对它们内部的值调用 `<=`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    ///
    /// assert!(five <= Rc::new(5));
    /// ```
    #[inline(always)]
    fn le(&self, other: &Rc<T, A>) -> bool {
        **self <= **other
    }

    /// 判断两个 `Rc` 是否满足大于关系。
    ///
    /// 比较方法是：对它们内部的值调用 `>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    ///
    /// assert!(five > Rc::new(4));
    /// ```
    #[inline(always)]
    fn gt(&self, other: &Rc<T, A>) -> bool {
        **self > **other
    }

    /// 判断两个 `Rc` 是否满足大于或等于关系。
    ///
    /// 比较方法是：对它们内部的值调用 `>=`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    ///
    /// assert!(five >= Rc::new(5));
    /// ```
    #[inline(always)]
    fn ge(&self, other: &Rc<T, A>) -> bool {
        **self >= **other
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + Ord, A: Allocator> Ord for Rc<T, A> {
    /// 比较两个 `Rc` 的大小。
    ///
    /// 比较方法是：对它们内部的值调用 `cmp()`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    /// use std::cmp::Ordering;
    ///
    /// let five = Rc::new(5);
    ///
    /// assert_eq!(Ordering::Less, five.cmp(&Rc::new(6)));
    /// ```
    #[inline]
    fn cmp(&self, other: &Rc<T, A>) -> Ordering {
        (**self).cmp(&**other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + Hash, A: Allocator> Hash for Rc<T, A> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state);
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + fmt::Display, A: Allocator> fmt::Display for Rc<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + fmt::Debug, A: Allocator> fmt::Debug for Rc<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized, A: Allocator> fmt::Pointer for Rc<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Pointer::fmt(&(&raw const **self), f)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "from_for_ptrs", since = "1.6.0")]
impl<T> From<T> for Rc<T> {
    /// 把一个泛型类型 `T` 转换成 `Rc<T>`。
    ///
    /// 这个转换会在堆（heap，程序运行期间申请使用的内存）上分配空间，并把 `t`
    /// 从栈（stack，函数调用时用来存放局部变量的内存）搬进去。
    ///
    /// # <a id="example"></a>示例
    /// ```
    /// # use std::rc::Rc;
    /// let x = 5;
    /// let rc = Rc::new(5);
    ///
    /// assert_eq!(Rc::from(x), rc);
    /// ```
    fn from(t: T) -> Self {
        Rc::new(t)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_array", since = "1.74.0")]
impl<T, const N: usize> From<[T; N]> for Rc<[T]> {
    /// 把一个 [`[T; N]`](prim@array)（数组）转换成 `Rc<[T]>`。
    ///
    /// 这个转换会把数组搬进一个新分配的 `Rc`。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::rc::Rc;
    /// let original: [i32; 3] = [1, 2, 3];
    /// let shared: Rc<[i32]> = Rc::from(original);
    /// assert_eq!(&[1, 2, 3], &shared[..]);
    /// ```
    #[inline]
    fn from(v: [T; N]) -> Rc<[T]> {
        Rc::<[T; N]>::from(v)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_slice", since = "1.21.0")]
impl<T: Clone> From<&[T]> for Rc<[T]> {
    /// 分配一个引用计数的切片，并通过克隆 `v` 里的元素把它填满。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::rc::Rc;
    /// let original: &[i32] = &[1, 2, 3];
    /// let shared: Rc<[i32]> = Rc::from(original);
    /// assert_eq!(&[1, 2, 3], &shared[..]);
    /// ```
    #[inline]
    fn from(v: &[T]) -> Rc<[T]> {
        <Self as RcFromSlice<T>>::from_slice(v)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_mut_slice", since = "1.84.0")]
impl<T: Clone> From<&mut [T]> for Rc<[T]> {
    /// 分配一个引用计数的切片，并通过克隆 `v` 里的元素把它填满。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::rc::Rc;
    /// let mut original = [1, 2, 3];
    /// let original: &mut [i32] = &mut original;
    /// let shared: Rc<[i32]> = Rc::from(original);
    /// assert_eq!(&[1, 2, 3], &shared[..]);
    /// ```
    #[inline]
    fn from(v: &mut [T]) -> Rc<[T]> {
        Rc::from(&*v)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_slice", since = "1.21.0")]
impl From<&str> for Rc<str> {
    /// 分配一个引用计数的字符串切片，并把 `v` 复制进去。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::rc::Rc;
    /// let shared: Rc<str> = Rc::from("statue");
    /// assert_eq!("statue", &shared[..]);
    /// ```
    #[inline]
    fn from(v: &str) -> Rc<str> {
        let rc = Rc::<[u8]>::from(v.as_bytes());
        // ignore-tidy-undocumented-unsafe
        unsafe { Rc::from_raw(Rc::into_raw(rc) as *const str) }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_mut_slice", since = "1.84.0")]
impl From<&mut str> for Rc<str> {
    /// 分配一个引用计数的字符串切片，并把 `v` 复制进去。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::rc::Rc;
    /// let mut original = String::from("statue");
    /// let original: &mut str = &mut original;
    /// let shared: Rc<str> = Rc::from(original);
    /// assert_eq!("statue", &shared[..]);
    /// ```
    #[inline]
    fn from(v: &mut str) -> Rc<str> {
        Rc::from(&*v)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_slice", since = "1.21.0")]
impl From<String> for Rc<str> {
    /// 分配一个引用计数的字符串切片，并把 `v` 复制进去。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::rc::Rc;
    /// let original: String = "statue".to_owned();
    /// let shared: Rc<str> = Rc::from(original);
    /// assert_eq!("statue", &shared[..]);
    /// ```
    #[inline]
    fn from(v: String) -> Rc<str> {
        Rc::from(&v[..])
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_slice", since = "1.21.0")]
impl<T: ?Sized, A: AllocatorNightly> From<Box<T, A>> for Rc<T, A> {
    /// 把一个装在箱子（Box）里的对象，搬到一块新分配的引用计数内存中。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::rc::Rc;
    /// let original: Box<i32> = Box::new(1);
    /// let shared: Rc<i32> = Rc::from(original);
    /// assert_eq!(1, *shared);
    /// ```
    #[inline]
    fn from(v: Box<T, A>) -> Rc<T, A> {
        Rc::from_box_in(v)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_slice", since = "1.21.0")]
impl<T, A: AllocatorNightly> From<Vec<T, A>> for Rc<[T], A> {
    /// 分配一个引用计数的切片，并把 `v` 里的元素搬进去。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::rc::Rc;
    /// let unique: Vec<i32> = vec![1, 2, 3];
    /// let shared: Rc<[i32]> = Rc::from(unique);
    /// assert_eq!(&[1, 2, 3], &shared[..]);
    /// ```
    #[inline]
    fn from(v: Vec<T, A>) -> Rc<[T], A> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let (vec_ptr, len, cap, alloc) = v.into_raw_parts_with_allocator();

            let rc_ptr = Self::allocate_for_slice_in(len, &alloc);
            ptr::copy_nonoverlapping(vec_ptr, (&raw mut (*rc_ptr).value) as *mut T, len);

            // Create a `Vec<T, &A>` with length 0, to deallocate the buffer
            // without dropping its contents or the allocator
            let _ = Vec::from_raw_parts_in(vec_ptr, 0, cap, &alloc);

            Self::from_ptr_in(rc_ptr, alloc)
        }
    }
}

#[stable(feature = "shared_from_cow", since = "1.45.0")]
impl<'a, B> From<Cow<'a, B>> for Rc<B>
where
    B: ToOwned + ?Sized,
    Rc<B>: From<&'a B> + From<B::Owned>,
{
    /// 通过复制一个写时复制（clone-on-write）指针的内容，
    /// 创建一个引用计数指针。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```rust
    /// # use std::rc::Rc;
    /// # use std::borrow::Cow;
    /// let cow: Cow<'_, str> = Cow::Borrowed("eggplant");
    /// let shared: Rc<str> = Rc::from(cow);
    /// assert_eq!("eggplant", &shared[..]);
    /// ```
    #[inline]
    fn from(cow: Cow<'a, B>) -> Rc<B> {
        match cow {
            Cow::Borrowed(s) => Rc::from(s),
            Cow::Owned(s) => Rc::from(s),
        }
    }
}

#[stable(feature = "shared_from_str", since = "1.62.0")]
impl From<Rc<str>> for Rc<[u8]> {
    /// 把一个引用计数的字符串切片转换成字节切片。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::rc::Rc;
    /// let string: Rc<str> = Rc::from("eggplant");
    /// let bytes: Rc<[u8]> = Rc::from(string);
    /// assert_eq!("eggplant".as_bytes(), bytes.as_ref());
    /// ```
    #[inline]
    fn from(rc: Rc<str>) -> Self {
        // SAFETY: `str` has the same layout as `[u8]`.
        unsafe { Rc::from_raw(Rc::into_raw(rc) as *const [u8]) }
    }
}

#[stable(feature = "boxed_slice_try_from", since = "1.43.0")]
impl<T, A: Allocator, const N: usize> TryFrom<Rc<[T], A>> for Rc<[T; N], A> {
    type Error = Rc<[T], A>;

    fn try_from(boxed_slice: Rc<[T], A>) -> Result<Self, Self::Error> {
        if boxed_slice.len() == N {
            let (ptr, alloc) = Rc::into_inner_with_allocator(boxed_slice);
            // ignore-tidy-undocumented-unsafe
            Ok(unsafe { Rc::from_inner_in(ptr.cast(), alloc) })
        } else {
            Err(boxed_slice)
        }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_iter", since = "1.37.0")]
impl<T> FromIterator<T> for Rc<[T]> {
    /// 取出 `Iterator` 里的每一个元素，把它们收集到一个 `Rc<[T]>` 里。
    ///
    /// # <a id="performance-characteristics"></a>性能特点
    ///
    /// ## <a id="the-general-case"></a>一般情况
    ///
    /// 在一般情况下，要收集到 `Rc<[T]>` 里，会先
    /// 收集到一个 `Vec<T>` 里。也就是说，当你写下面这段代码时：
    ///
    /// ```rust
    /// # use std::rc::Rc;
    /// let evens: Rc<[u8]> = (0..10).filter(|&x| x % 2 == 0).collect();
    /// # assert_eq!(&*evens, &[0, 2, 4, 6, 8]);
    /// ```
    ///
    /// 它的行为就如同我们写的是：
    ///
    /// ```rust
    /// # use std::rc::Rc;
    /// let evens: Rc<[u8]> = (0..10).filter(|&x| x % 2 == 0)
    ///     .collect::<Vec<_>>() // The first set of allocations happens here.
    ///     .into(); // A second allocation for `Rc<[T]>` happens here.
    /// # assert_eq!(&*evens, &[0, 2, 4, 6, 8]);
    /// ```
    ///
    /// 为了构造 `Vec<T>`，需要分配多少次内存，它就会分配多少次；
    /// 然后为了把 `Vec<T>` 变成 `Rc<[T]>`，它还会再分配一次。
    ///
    /// ## <a id="iterators-of-known-length"></a>长度已知的迭代器
    ///
    /// 当你的 `Iterator` 实现了 `TrustedLen`（可信长度）并且长度精确已知时，
    /// 就只会为 `Rc<[T]>` 分配一次内存。例如：
    ///
    /// ```rust
    /// # use std::rc::Rc;
    /// let evens: Rc<[u8]> = (0..10).collect(); // Just a single allocation happens here.
    /// # assert_eq!(&*evens, &*(0..10).collect::<Vec<_>>());
    /// ```
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        ToRcSlice::to_rc_slice(iter.into_iter())
    }
}

/// 供收集到 `Rc<[T]>` 时使用的特化（specialization，为特定类型准备的专门实现）trait。
#[cfg(not(no_global_oom_handling))]
trait ToRcSlice<T>: Iterator<Item = T> + Sized {
    fn to_rc_slice(self) -> Rc<[T]>;
}

#[cfg(not(no_global_oom_handling))]
impl<T, I: Iterator<Item = T>> ToRcSlice<T> for I {
    default fn to_rc_slice(self) -> Rc<[T]> {
        self.collect::<Vec<T>>().into()
    }
}

#[cfg(not(no_global_oom_handling))]
impl<T, I: iter::TrustedLen<Item = T>> ToRcSlice<T> for I {
    fn to_rc_slice(self) -> Rc<[T]> {
        // This is the case for a `TrustedLen` iterator.
        let (low, high) = self.size_hint();
        if let Some(high) = high {
            debug_assert_eq!(
                low,
                high,
                "TrustedLen iterator's size hint is not exact: {:?}",
                (low, high)
            );

            // SAFETY: We need to ensure that the iterator has an exact length and we have.
            unsafe { Rc::from_iter_exact(self, low) }
        } else {
            // TrustedLen contract guarantees that `upper_bound == None` implies an iterator
            // length exceeding `usize::MAX`.
            // The default implementation would collect into a vec which would panic.
            // Thus we panic here immediately without invoking `Vec` code.
            panic!("capacity overflow");
        }
    }
}

/// `Weak` 是 [`Rc`] 的一个版本，它持有的是一个不拥有数据的引用，指向
/// 被管理的那块分配的内存。
///
/// 要访问这块内存，需要在 `Weak` 指针上调用 [`upgrade`]，
/// 它会返回一个 <code>[Option]<[Rc]\<T>></code>。
///
/// 由于 `Weak` 引用不计入所有权，它不会阻止
/// 存放在这块内存里的值被销毁，而且 `Weak` 本身也不
/// 保证这个值还在。因此，弱指针升级时可能得到 [`None`]，
/// 升级指的就是调用 [`upgrade`]。不过要注意，`Weak` 引用 *确实* 能防止这块分配的内存
/// 本身（背后存放数据的空间）被释放。
///
/// `Weak` 指针很有用：它可以临时引用一块分配的内存，而这块内存
/// 由 [`Rc`] 管理，并且它不会阻止内部的值被销毁。它还被用来
/// 防止 [`Rc`] 指针之间出现循环引用，因为互相拥有的引用
/// 会让两个 [`Rc`] 中的任何一个都无法被销毁。例如，一棵树可以让
/// 父节点用强指针 [`Rc`] 指向子节点，而子节点用 `Weak`
/// 指针指回各自的父节点。
///
/// 获取 `Weak` 指针的常见方法是调用 [`Rc::downgrade`]。
///
/// [`upgrade`]: Weak::upgrade
#[stable(feature = "rc_weak", since = "1.4.0")]
#[rustc_diagnostic_item = "RcWeak"]
pub struct Weak<
    T: ?Sized,
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")] A: Allocator = Global,
> {
    // This is a `NonNull` to allow optimizing the size of this type in enums,
    // but it is not necessarily a valid pointer.
    // `Weak::new` sets this to `usize::MAX` so that it doesn’t need
    // to allocate space on the heap. That's not a value a real pointer
    // will ever have because RcInner has alignment at least 2.
    ptr: NonNull<RcInner<T>>,
    alloc: A,
}

#[stable(feature = "rc_weak", since = "1.4.0")]
impl<T: ?Sized, A: Allocator> !Send for Weak<T, A> {}
#[stable(feature = "rc_weak", since = "1.4.0")]
impl<T: ?Sized, A: Allocator> !Sync for Weak<T, A> {}

#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<Weak<U, A>> for Weak<T, A> {}

#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<Weak<U>> for Weak<T> {}

// SAFETY: `Weak::clone` doesn't access any `Cell`s which could contain the `Weak` being cloned.
#[unstable(feature = "cell_get_cloned", issue = "145329")]
unsafe impl<T: ?Sized> CloneFromCell for Weak<T> {}

impl<T> Weak<T> {
    /// 创建一个新的 `Weak<T>`，不分配任何内存。
    /// 对返回值调用 [`upgrade`] 总是得到 [`None`]。
    ///
    /// [`upgrade`]: Weak::upgrade
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Weak;
    ///
    /// let empty: Weak<i64> = Weak::new();
    /// assert!(empty.upgrade().is_none());
    /// ```
    #[inline]
    #[stable(feature = "downgraded_weak", since = "1.10.0")]
    #[rustc_const_stable(feature = "const_weak_new", since = "1.73.0")]
    #[must_use]
    pub const fn new() -> Weak<T> {
        Weak { ptr: NonNull::without_provenance(NonZeroUsize::MAX), alloc: Global }
    }
}

impl<T, A: Allocator> Weak<T, A> {
    /// 创建一个新的 `Weak<T>`，不分配任何内存；严格来说，它是在给定的
    /// 分配器里创建的。
    ///
    /// 对返回值调用 [`upgrade`] 总是得到 [`None`]。
    ///
    /// [`upgrade`]: Weak::upgrade
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Weak;
    ///
    /// let empty: Weak<i64> = Weak::new();
    /// assert!(empty.upgrade().is_none());
    /// ```
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn new_in(alloc: A) -> Weak<T, A> {
        Weak { ptr: NonNull::without_provenance(NonZeroUsize::MAX), alloc }
    }
}

pub(crate) fn is_dangling<T: ?Sized>(ptr: *const T) -> bool {
    (ptr.cast::<()>()).addr() == usize::MAX
}

/// 辅助类型：用来访问引用计数，同时
/// 不对 data 字段做任何断言。
struct WeakInner<'a> {
    weak: &'a Cell<usize>,
    strong: &'a Cell<usize>,
}

impl<T: ?Sized> Weak<T> {
    /// 把之前由 [`into_raw`] 创建的裸指针（不带普通引用的安全保证的指针）转换回 `Weak<T>`。
    ///
    /// 可以用它安全地取得一个强引用（之后再调用 [`upgrade`]），
    /// 或者通过销毁这个 `Weak<T>` 来释放弱引用计数。
    ///
    /// 它会接管一个弱引用的所有权（由 [`new`] 创建的指针除外，
    /// 因为这些指针什么也不拥有；这个方法对它们同样有效）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须来自 [`into_raw`]，并且必须仍然拥有它可能带有的那个弱引用；
    /// 同时 `ptr` 必须指向由全局分配器分配的一块内存。
    ///
    /// 调用这个函数时，强引用计数可以是 0。尽管如此，这个操作
    /// 会接管一个弱引用的所有权，这个弱引用目前以裸指针的形式存在（这次
    /// 操作不会改动弱引用计数），因此它必须和之前的一次
    /// [`into_raw`] 调用配对使用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::{Rc, Weak};
    ///
    /// let strong = Rc::new("hello".to_owned());
    ///
    /// let raw_1 = Rc::downgrade(&strong).into_raw();
    /// let raw_2 = Rc::downgrade(&strong).into_raw();
    ///
    /// assert_eq!(2, Rc::weak_count(&strong));
    ///
    /// assert_eq!("hello", &*unsafe { Weak::from_raw(raw_1) }.upgrade().unwrap());
    /// assert_eq!(1, Rc::weak_count(&strong));
    ///
    /// drop(strong);
    ///
    /// // Decrement the last weak count.
    /// assert!(unsafe { Weak::from_raw(raw_2) }.upgrade().is_none());
    /// ```
    ///
    /// [`into_raw`]: Weak::into_raw
    /// [`upgrade`]: Weak::upgrade
    /// [`new`]: Weak::new
    #[inline]
    #[stable(feature = "weak_into_raw", since = "1.45.0")]
    pub unsafe fn from_raw(ptr: *const T) -> Self {
        // SAFETY: Upheld by caller.
        unsafe { Self::from_raw_in(ptr, Global) }
    }

    /// 消耗 `Weak<T>`（调用后不能再用原来的弱指针），把它变成裸指针（不带普通引用的安全保证的指针）。
    ///
    /// 这会把弱指针转换成裸指针，同时仍然保有着
    /// 一个弱引用的所有权（也就是说，这个弱引用仍归它负责管理；这次操作不会改动弱引用计数）。之后可以用
    /// [`from_raw`] 把它变回 `Weak<T>`。
    ///
    /// 访问这个指针指向的目标时，受到的限制与
    /// [`as_ptr`] 相同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::{Rc, Weak};
    ///
    /// let strong = Rc::new("hello".to_owned());
    /// let weak = Rc::downgrade(&strong);
    /// let raw = weak.into_raw();
    ///
    /// assert_eq!(1, Rc::weak_count(&strong));
    /// assert_eq!("hello", unsafe { &*raw });
    ///
    /// drop(unsafe { Weak::from_raw(raw) });
    /// assert_eq!(0, Rc::weak_count(&strong));
    /// ```
    ///
    /// [`from_raw`]: Weak::from_raw
    /// [`as_ptr`]: Weak::as_ptr
    #[must_use = "losing the pointer will leak memory"]
    #[stable(feature = "weak_into_raw", since = "1.45.0")]
    pub fn into_raw(self) -> *const T {
        mem::ManuallyDrop::new(self).as_ptr()
    }
}

impl<T: ?Sized, A: Allocator> Weak<T, A> {
    /// 返回对底层分配器（申请和归还内存的部件）的引用。
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn allocator(&self) -> &A {
        &self.alloc
    }

    /// 返回一个裸指针，指向这个 `Weak<T>` 所指向的 `T` 对象。
    ///
    /// 只有还存在强引用时，这个指针才有效。否则，它可能是悬空指针（不指向可用内存的指针）、
    /// 未对齐（地址不是类型要求的倍数）的指针，甚至是 [`null`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    /// use std::ptr;
    ///
    /// let strong = Rc::new("hello".to_owned());
    /// let weak = Rc::downgrade(&strong);
    /// // Both point to the same object
    /// assert!(ptr::eq(&*strong, weak.as_ptr()));
    /// // The strong here keeps it alive, so we can still access the object.
    /// assert_eq!("hello", unsafe { &*weak.as_ptr() });
    ///
    /// drop(strong);
    /// // But not any more. We can do weak.as_ptr(), but accessing the pointer would lead to
    /// // undefined behavior.
    /// // assert_eq!("hello", unsafe { &*weak.as_ptr() });
    /// ```
    ///
    /// [`null`]: ptr::null
    #[must_use]
    #[stable(feature = "rc_as_ptr", since = "1.45.0")]
    pub fn as_ptr(&self) -> *const T {
        let ptr: *mut RcInner<T> = NonNull::as_ptr(self.ptr);

        if is_dangling(ptr) {
            // If the pointer is dangling, we return the sentinel directly. This cannot be
            // a valid payload address, as the payload is at least as aligned as RcInner (usize).
            ptr as *const T
        } else {
            // SAFETY: if is_dangling returns false, then the pointer is dereferenceable.
            // The payload may be dropped at this point, and we have to maintain provenance,
            // so use raw pointer manipulation.
            unsafe { &raw mut (*ptr).value }
        }
    }

    /// 消耗 `Weak<T>`（调用后不能再用原来的弱指针），返回它包着的指针和分配器。
    ///
    /// 这会把弱指针转换成裸指针，同时仍然保有着
    /// 一个弱引用的所有权（也就是说，这个弱引用仍归它负责管理；这次操作不会改动弱引用计数）。之后可以用
    /// [`from_raw_in`] 把它变回 `Weak<T>`。
    ///
    /// 访问这个指针指向的目标时，受到的限制与
    /// [`as_ptr`] 相同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    /// use std::rc::{Rc, Weak};
    /// use std::alloc::System;
    ///
    /// let strong = Rc::new_in("hello".to_owned(), System);
    /// let weak = Rc::downgrade(&strong);
    /// let (raw, alloc) = weak.into_raw_with_allocator();
    ///
    /// assert_eq!(1, Rc::weak_count(&strong));
    /// assert_eq!("hello", unsafe { &*raw });
    ///
    /// drop(unsafe { Weak::from_raw_in(raw, alloc) });
    /// assert_eq!(0, Rc::weak_count(&strong));
    /// ```
    ///
    /// [`from_raw_in`]: Weak::from_raw_in
    /// [`as_ptr`]: Weak::as_ptr
    #[must_use = "losing the pointer will leak memory"]
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn into_raw_with_allocator(self) -> (*const T, A) {
        let this = mem::ManuallyDrop::new(self);
        let result = this.as_ptr();
        // SAFETY: `this` is ManuallyDrop so the allocator will not be double-dropped
        let alloc = unsafe { ptr::read(&this.alloc) };
        (result, alloc)
    }

    /// 把之前用 [`into_raw`] 得到的裸指针变回 `Weak<T>`。
    ///
    /// 可以用它安全地拿到强引用（做法是之后调用 [`upgrade`]），
    /// 也可以丢弃 `Weak<T>`，把这个弱引用计数释放掉。
    ///
    /// 它会接管一个弱引用的所有权（由 [`new`] 创建的指针除外，
    /// 因为它们什么都不拥有；这个方法对它们同样可用）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须来自 [`into_raw`]，并且必须仍然拥有它可能带着的
    /// 那个弱引用；同时，`ptr` 必须指向由 `alloc` 分配的一块内存。
    ///
    /// 调用这个函数时，强引用计数可以是 0。不过，这个函数会接管一个弱引用的所有权，
    /// 这个弱引用目前以裸指针的形式存在（这次操作不会改动
    /// 弱引用计数），因此它必须和之前的一次
    /// [`into_raw`] 调用配对使用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::{Rc, Weak};
    ///
    /// let strong = Rc::new("hello".to_owned());
    ///
    /// let raw_1 = Rc::downgrade(&strong).into_raw();
    /// let raw_2 = Rc::downgrade(&strong).into_raw();
    ///
    /// assert_eq!(2, Rc::weak_count(&strong));
    ///
    /// assert_eq!("hello", &*unsafe { Weak::from_raw(raw_1) }.upgrade().unwrap());
    /// assert_eq!(1, Rc::weak_count(&strong));
    ///
    /// drop(strong);
    ///
    /// // Decrement the last weak count.
    /// assert!(unsafe { Weak::from_raw(raw_2) }.upgrade().is_none());
    /// ```
    ///
    /// [`into_raw`]: Weak::into_raw
    /// [`upgrade`]: Weak::upgrade
    /// [`new`]: Weak::new
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub unsafe fn from_raw_in(ptr: *const T, alloc: A) -> Self {
        // See Weak::as_ptr for context on how the input pointer is derived.

        let ptr = if is_dangling(ptr) {
            // This is a dangling Weak.
            ptr as *mut RcInner<T>
        } else {
            // Otherwise, we're guaranteed the pointer came from a nondangling Weak.
            // SAFETY: data_offset is safe to call, as ptr references a real (potentially dropped) T.
            let offset = unsafe { data_offset(ptr) };
            // Thus, we reverse the offset to get the whole RcInner.
            // SAFETY: the pointer originated from a Weak, so this offset is safe.
            unsafe { ptr.byte_sub(offset) as *mut RcInner<T> }
        };

        // SAFETY: we now have recovered the original Weak pointer, so can create the Weak.
        Weak { ptr: unsafe { NonNull::new_unchecked(ptr) }, alloc }
    }

    /// 尝试把这个 `Weak` 指针升级为 [`Rc`]；如果成功，就能让里面的值
    /// 晚一点再被丢弃（drop，销毁值并做清理）。
    ///
    /// 在下面这些情况下返回 [`None`]：
    ///
    /// 1. 里面的值已经被丢弃，或者已经被移走了。
    ///
    /// 2. 这个 `Weak` 没有指向任何分配出来的内存。
    ///
    /// 3. 与这个 `Weak` 关联的、拥有那个值的引用，要么还没有完全构造好，要么不允许升级。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let five = Rc::new(5);
    ///
    /// let weak_five = Rc::downgrade(&five);
    ///
    /// let strong_five: Option<Rc<_>> = weak_five.upgrade();
    /// assert!(strong_five.is_some());
    ///
    /// // Destroy all strong pointers.
    /// drop(strong_five);
    /// drop(five);
    ///
    /// assert!(weak_five.upgrade().is_none());
    /// ```
    #[must_use = "this returns a new `Rc`, \
                  without modifying the original weak pointer"]
    #[stable(feature = "rc_weak", since = "1.4.0")]
    pub fn upgrade(&self) -> Option<Rc<T, A>>
    where
        A: AllocatorClone,
    {
        let inner = self.inner()?;

        if inner.strong() == 0 {
            None
        } else {
            // ignore-tidy-undocumented-unsafe
            unsafe {
                inner.inc_strong();
                Some(Rc::from_inner_in(self.ptr, self.alloc.clone()))
            }
        }
    }

    /// 获取指向这块已分配内存的强指针（也就是 `Rc`）的个数。
    ///
    /// 如果 `self` 是用 [`Weak::new`] 创建的，这里会返回 0。
    #[must_use]
    #[stable(feature = "weak_counts", since = "1.41.0")]
    pub fn strong_count(&self) -> usize {
        if let Some(inner) = self.inner() { inner.strong() } else { 0 }
    }

    /// 获取指向这块已分配内存的 `Weak` 指针的个数。
    ///
    /// 如果已经没有任何强指针了，这里会返回 0。
    #[must_use]
    #[stable(feature = "weak_counts", since = "1.41.0")]
    pub fn weak_count(&self) -> usize {
        if let Some(inner) = self.inner() {
            if inner.strong() > 0 {
                inner.weak() - 1 // subtract the implicit weak ptr
            } else {
                0
            }
        } else {
            0
        }
    }

    /// 当指针悬空（不指向可用的内存）、也没有分配出来的 `RcInner` 时，返回 `None`
    /// （也就是说，这个 `Weak` 是用 `Weak::new` 创建的）。
    #[inline]
    fn inner(&self) -> Option<WeakInner<'_>> {
        if is_dangling(self.ptr.as_ptr()) {
            None
        } else {
            // We are careful to *not* create a reference covering the "data" field, as
            // the field may be mutated concurrently (for example, if the last `Rc`
            // is dropped, the data field will be dropped in-place).
            // ignore-tidy-undocumented-unsafe
            Some(unsafe {
                let ptr = self.ptr.as_ptr();
                WeakInner { strong: &(*ptr).strong, weak: &(*ptr).weak }
            })
        }
    }

    /// 在下面两种情况下返回 `true`：两个 `Weak` 指向同一块已分配的内存（比较方式和 [`ptr::addr_eq`] 相似）；或者
    /// 两者都不指向任何已分配的内存（因为它们是用 `Weak::new()` 创建的）。
    ///
    /// 不过，这个函数会忽略宽指针的元数据（宽指针是除了地址还附带额外信息的指针，元数据就是那份额外信息）。
    ///
    /// # <a id="notes"></a>注意
    ///
    /// 因为这里比较的是指针，所以用 `Weak::new()` 创建的各个值彼此相等，
    /// 尽管它们并不指向任何已分配的内存。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Rc;
    ///
    /// let first_rc = Rc::new(5);
    /// let first = Rc::downgrade(&first_rc);
    /// let second = Rc::downgrade(&first_rc);
    ///
    /// assert!(first.ptr_eq(&second));
    ///
    /// let third_rc = Rc::new(5);
    /// let third = Rc::downgrade(&third_rc);
    ///
    /// assert!(!first.ptr_eq(&third));
    /// ```
    ///
    /// 比较用 `Weak::new` 创建的值。
    ///
    /// ```
    /// use std::rc::{Rc, Weak};
    ///
    /// let first = Weak::new();
    /// let second = Weak::new();
    /// assert!(first.ptr_eq(&second));
    ///
    /// let third_rc = Rc::new(());
    /// let third = Rc::downgrade(&third_rc);
    /// assert!(!first.ptr_eq(&third));
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "weak_ptr_eq", since = "1.39.0")]
    pub fn ptr_eq(&self, other: &Self) -> bool {
        ptr::addr_eq(self.ptr.as_ptr(), other.ptr.as_ptr())
    }
}

#[stable(feature = "rc_weak", since = "1.4.0")]
unsafe impl<#[may_dangle] T: ?Sized, A: Allocator> Drop for Weak<T, A> {
    /// 丢弃这个 `Weak` 指针。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::{Rc, Weak};
    ///
    /// struct Foo;
    ///
    /// impl Drop for Foo {
    ///     fn drop(&mut self) {
    ///         println!("dropped!");
    ///     }
    /// }
    ///
    /// let foo = Rc::new(Foo);
    /// let weak_foo = Rc::downgrade(&foo);
    /// let other_weak_foo = Weak::clone(&weak_foo);
    ///
    /// drop(weak_foo);   // Doesn't print anything
    /// drop(foo);        // Prints "dropped!"
    ///
    /// assert!(other_weak_foo.upgrade().is_none());
    /// ```
    fn drop(&mut self) {
        let inner = if let Some(inner) = self.inner() { inner } else { return };

        inner.dec_weak();
        // the weak count starts at 1, and will only go to zero if all
        // the strong pointers have disappeared.
        if inner.weak() == 0 {
            // ignore-tidy-undocumented-unsafe
            unsafe {
                self.alloc.deallocate(self.ptr.cast(), Layout::for_value_raw(self.ptr.as_ptr()));
            }
        }
    }
}

#[stable(feature = "rc_weak", since = "1.4.0")]
impl<T: ?Sized, A: AllocatorClone> Clone for Weak<T, A> {
    /// 克隆这个 `Weak` 指针，得到一个指向同一块已分配内存的新弱指针。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::{Rc, Weak};
    ///
    /// let weak_five = Rc::downgrade(&Rc::new(5));
    ///
    /// let _ = Weak::clone(&weak_five);
    /// ```
    #[inline]
    fn clone(&self) -> Weak<T, A> {
        if let Some(inner) = self.inner() {
            inner.inc_weak()
        }
        Weak { ptr: self.ptr, alloc: self.alloc.clone() }
    }
}

#[unstable(feature = "ergonomic_clones", issue = "132290")]
impl<T: ?Sized, A: AllocatorClone> UseCloned for Weak<T, A> {}

#[stable(feature = "rc_weak", since = "1.4.0")]
impl<T: ?Sized, A: Allocator> fmt::Debug for Weak<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "(Weak)")
    }
}

#[stable(feature = "downgraded_weak", since = "1.10.0")]
impl<T> Default for Weak<T> {
    /// 构造一个新的 `Weak<T>`，不分配任何内存。
    /// 对返回值调用 [`upgrade`]，得到的总是 [`None`]。
    ///
    /// [`upgrade`]: Weak::upgrade
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::rc::Weak;
    ///
    /// let empty: Weak<i64> = Default::default();
    /// assert!(empty.upgrade().is_none());
    /// ```
    fn default() -> Weak<T> {
        Weak::new()
    }
}

// NOTE: If you mem::forget Rcs (or Weaks), drop is skipped and the ref-count
// is not decremented, meaning the ref-count can overflow, and then you can
// free the allocation while outstanding Rcs (or Weaks) exist, which would be
// unsound. We abort because this is such a degenerate scenario that we don't
// care about what happens -- no real program should ever experience this.
//
// This should have negligible overhead since you don't actually need to
// clone these much in Rust thanks to ownership and move-semantics.

#[doc(hidden)]
trait RcInnerPtr {
    fn weak_ref(&self) -> &Cell<usize>;
    fn strong_ref(&self) -> &Cell<usize>;

    #[inline]
    fn strong(&self) -> usize {
        self.strong_ref().get()
    }

    #[inline]
    fn inc_strong(&self) {
        let strong = self.strong();

        // We insert an `assume` here to hint LLVM at an otherwise
        // missed optimization.
        // SAFETY: The reference count will never be zero when this is
        // called.
        unsafe {
            hint::assert_unchecked(strong != 0);
        }

        let strong = strong.wrapping_add(1);
        self.strong_ref().set(strong);

        // We want to abort on overflow instead of dropping the value.
        // Checking for overflow after the store instead of before
        // allows for slightly better code generation.
        if intrinsics::unlikely(strong == 0) {
            intrinsics::abort_immediate();
        }
    }

    #[inline]
    fn dec_strong(&self) {
        self.strong_ref().set(self.strong() - 1);
    }

    #[inline]
    fn weak(&self) -> usize {
        self.weak_ref().get()
    }

    #[inline]
    fn inc_weak(&self) {
        let weak = self.weak();

        // We insert an `assume` here to hint LLVM at an otherwise
        // missed optimization.
        // SAFETY: The reference count will never be zero when this is
        // called.
        unsafe {
            hint::assert_unchecked(weak != 0);
        }

        let weak = weak.wrapping_add(1);
        self.weak_ref().set(weak);

        // We want to abort on overflow instead of dropping the value.
        // Checking for overflow after the store instead of before
        // allows for slightly better code generation.
        if intrinsics::unlikely(weak == 0) {
            intrinsics::abort_immediate();
        }
    }

    #[inline]
    fn dec_weak(&self) {
        self.weak_ref().set(self.weak() - 1);
    }
}

impl<T: ?Sized> RcInnerPtr for RcInner<T> {
    #[inline(always)]
    fn weak_ref(&self) -> &Cell<usize> {
        &self.weak
    }

    #[inline(always)]
    fn strong_ref(&self) -> &Cell<usize> {
        &self.strong
    }
}

impl<'a> RcInnerPtr for WeakInner<'a> {
    #[inline(always)]
    fn weak_ref(&self) -> &Cell<usize> {
        self.weak
    }

    #[inline(always)]
    fn strong_ref(&self) -> &Cell<usize> {
        self.strong
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized, A: Allocator> borrow::Borrow<T> for Rc<T, A> {
    fn borrow(&self) -> &T {
        self
    }
}

#[stable(since = "1.5.0", feature = "smart_ptr_as_ref")]
impl<T: ?Sized, A: Allocator> AsRef<T> for Rc<T, A> {
    fn as_ref(&self) -> &T {
        self
    }
}

#[stable(feature = "pin", since = "1.33.0")]
impl<T: ?Sized, A: Allocator> Unpin for Rc<T, A> {}

/// 求出指针所指的数据在 `RcInner` 里的偏移量（距离开头有多少个字节）。
///
/// # <a id="safety"></a>安全要求
///
/// 这个指针必须指向一个之前有效的 T 实例（并且带有有效的元数据，
/// 也就是地址之外的那部分补充信息），不过这个 T 现在已经被丢弃了也没关系。
unsafe fn data_offset<T: ?Sized>(ptr: *const T) -> usize {
    // Align the unsized value to the end of the RcInner.
    // Because RcInner is repr(C), it will always be the last field in memory.
    // SAFETY: since the only unsized types possible are slices, trait objects,
    // and extern types, the input safety requirement is currently enough to
    // satisfy the requirements of Alignment::of_val_raw; this is an implementation
    // detail of the language that must not be relied upon outside of std.
    unsafe { data_offset_alignment(Alignment::of_val_raw(ptr)) }
}

#[inline]
fn data_offset_alignment(alignment: Alignment) -> usize {
    let layout = Layout::new::<RcInner<()>>();
    layout.size() + layout.padding_needed_for(alignment)
}

/// 一个被独自拥有的 [`Rc`]。
///
/// 它表示一个已知被独自拥有的 `Rc`，也就是说，恰好只有一个强
/// 引用。可以创建多个弱指针，但试图把它们升级成强引用会失败，除非它们指向的
/// `UniqueRc` 已经被转换成了普通的 `Rc`。
///
/// 因为它是被独自拥有的，所以 `UniqueRc` 里的内容可以随意修改。一种常见的
/// 用法是：让一个对象在初始化阶段可以修改，之后让它变成
/// 不可变的，并转换成普通的 `Rc`。
///
/// 可以用它作为一种灵活的方式来创建循环的数据结构（里面的引用绕成一圈、互相指向），就像下面的例子一样。
///
/// ```
/// #![feature(unique_rc_arc)]
/// use std::rc::{Rc, Weak, UniqueRc};
///
/// struct Gadget {
///     #[allow(dead_code)]
///     me: Weak<Gadget>,
/// }
///
/// fn create_gadget() -> Option<Rc<Gadget>> {
///     let mut rc = UniqueRc::new(Gadget {
///         me: Weak::new(),
///     });
///     rc.me = UniqueRc::downgrade(&rc);
///     Some(UniqueRc::into_rc(rc))
/// }
///
/// create_gadget().unwrap();
/// ```
///
/// 用 `UniqueRc` 而不是 [`Rc::new_cyclic`] 来构建循环的数据结构，有一个好处：
/// [`Rc::new_cyclic`] 的 `data_fn` 参数不能是异步的，也不能返回 [`Result`]。就像上面的
/// 例子展示的那样，在构建循环数据时，`UniqueRc` 更加灵活，
/// 包括可以使用可能失败的或异步的构造函数（用来创建出值的函数）。
#[unstable(feature = "unique_rc_arc", issue = "112566")]
pub struct UniqueRc<
    T: ?Sized,
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")] A: Allocator = Global,
> {
    ptr: NonNull<RcInner<T>>,
    // Define the ownership of `RcInner<T>` for drop-check
    _marker: PhantomData<RcInner<T>>,
    // Invariance is necessary for soundness: once other `Weak`
    // references exist, we already have a form of shared mutability!
    _marker2: PhantomData<*mut T>,
    alloc: A,
}

// Not necessary for correctness since `UniqueRc` contains `NonNull`,
// but having an explicit negative impl is nice for documentation purposes
// and results in nicer error messages.
#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> !Send for UniqueRc<T, A> {}

// Not necessary for correctness since `UniqueRc` contains `NonNull`,
// but having an explicit negative impl is nice for documentation purposes
// and results in nicer error messages.
#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> !Sync for UniqueRc<T, A> {}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<UniqueRc<U, A>>
    for UniqueRc<T, A>
{
}

//#[unstable(feature = "unique_rc_arc", issue = "112566")]
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<UniqueRc<U>> for UniqueRc<T> {}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + fmt::Display, A: Allocator> fmt::Display for UniqueRc<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, f)
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + fmt::Debug, A: Allocator> fmt::Debug for UniqueRc<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> fmt::Pointer for UniqueRc<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Pointer::fmt(&(&raw const **self), f)
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> borrow::Borrow<T> for UniqueRc<T, A> {
    fn borrow(&self) -> &T {
        self
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> borrow::BorrowMut<T> for UniqueRc<T, A> {
    fn borrow_mut(&mut self) -> &mut T {
        self
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> AsRef<T> for UniqueRc<T, A> {
    fn as_ref(&self) -> &T {
        self
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> AsMut<T> for UniqueRc<T, A> {
    fn as_mut(&mut self) -> &mut T {
        self
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> Unpin for UniqueRc<T, A> {}

#[cfg(not(no_global_oom_handling))]
#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T> From<T> for UniqueRc<T> {
    #[inline(always)]
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + PartialEq, A: Allocator> PartialEq for UniqueRc<T, A> {
    /// 判断两个 `UniqueRc` 是否相等。
    ///
    /// 如果两个 `UniqueRc` 里面的值相等，它们就相等。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::rc::UniqueRc;
    ///
    /// let five = UniqueRc::new(5);
    ///
    /// assert!(five == UniqueRc::new(5));
    /// ```
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        PartialEq::eq(&**self, &**other)
    }

    /// 判断两个 `UniqueRc` 是否不相等。
    ///
    /// 如果两个 `UniqueRc` 里面的值不相等，它们就不相等。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::rc::UniqueRc;
    ///
    /// let five = UniqueRc::new(5);
    ///
    /// assert!(five != UniqueRc::new(6));
    /// ```
    #[inline]
    fn ne(&self, other: &Self) -> bool {
        PartialEq::ne(&**self, &**other)
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + PartialOrd, A: Allocator> PartialOrd for UniqueRc<T, A> {
    /// 对两个 `UniqueRc` 做部分比较（有可能比不出结果）。
    ///
    /// 比较时，会对它们里面的值调用 `partial_cmp()`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::rc::UniqueRc;
    /// use std::cmp::Ordering;
    ///
    /// let five = UniqueRc::new(5);
    ///
    /// assert_eq!(Some(Ordering::Less), five.partial_cmp(&UniqueRc::new(6)));
    /// ```
    #[inline(always)]
    fn partial_cmp(&self, other: &UniqueRc<T, A>) -> Option<Ordering> {
        (**self).partial_cmp(&**other)
    }

    /// 判断两个 `UniqueRc` 是否满足“小于”。
    ///
    /// 比较时，会对它们里面的值调用 `<`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::rc::UniqueRc;
    ///
    /// let five = UniqueRc::new(5);
    ///
    /// assert!(five < UniqueRc::new(6));
    /// ```
    #[inline(always)]
    fn lt(&self, other: &UniqueRc<T, A>) -> bool {
        **self < **other
    }

    /// 判断两个 `UniqueRc` 是否满足“小于或等于”。
    ///
    /// 比较时，会对它们里面的值调用 `<=`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::rc::UniqueRc;
    ///
    /// let five = UniqueRc::new(5);
    ///
    /// assert!(five <= UniqueRc::new(5));
    /// ```
    #[inline(always)]
    fn le(&self, other: &UniqueRc<T, A>) -> bool {
        **self <= **other
    }

    /// 判断两个 `UniqueRc` 是否满足“大于”。
    ///
    /// 比较时，会对它们里面的值调用 `>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::rc::UniqueRc;
    ///
    /// let five = UniqueRc::new(5);
    ///
    /// assert!(five > UniqueRc::new(4));
    /// ```
    #[inline(always)]
    fn gt(&self, other: &UniqueRc<T, A>) -> bool {
        **self > **other
    }

    /// 判断两个 `UniqueRc` 是否满足“大于或等于”。
    ///
    /// 比较时，会对它们里面的值调用 `>=`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::rc::UniqueRc;
    ///
    /// let five = UniqueRc::new(5);
    ///
    /// assert!(five >= UniqueRc::new(5));
    /// ```
    #[inline(always)]
    fn ge(&self, other: &UniqueRc<T, A>) -> bool {
        **self >= **other
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + Ord, A: Allocator> Ord for UniqueRc<T, A> {
    /// 比较两个 `UniqueRc` 的大小。
    ///
    /// 比较时，会对它们里面的值调用 `cmp()`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::rc::UniqueRc;
    /// use std::cmp::Ordering;
    ///
    /// let five = UniqueRc::new(5);
    ///
    /// assert_eq!(Ordering::Less, five.cmp(&UniqueRc::new(6)));
    /// ```
    #[inline]
    fn cmp(&self, other: &UniqueRc<T, A>) -> Ordering {
        (**self).cmp(&**other)
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + Eq, A: Allocator> Eq for UniqueRc<T, A> {}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + Hash, A: Allocator> Hash for UniqueRc<T, A> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state);
    }
}

// Depends on A = Global
impl<T> UniqueRc<T> {
    /// 创建一个新的 `UniqueRc`。
    ///
    /// 可以用 [`UniqueRc::downgrade`] 创建指向这个 `UniqueRc` 的弱引用。在把
    /// 这个 `UniqueRc` 转换成 [`Rc`] 之前，升级这些弱引用都会失败。
    /// 把这个 `UniqueRc` 转换成 [`Rc`] 之后，之前创建的任何弱引用都会
    /// 指向这个新的 [`Rc`]。
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    pub fn new(value: T) -> Self {
        Self::new_in(value, Global)
    }

    /// 和 [`new`](Self::new) 类似，但如果内存分配
    /// 失败，会返回一个错误，而不是调用 [`handle_alloc_error`]。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    pub fn try_new(value: T) -> Result<Self, AllocError> {
        Self::try_new_in(value, Global)
    }
}

impl<T, A: Allocator> UniqueRc<T, A> {
    /// 在指定的分配器（申请和归还内存的部件）中创建一个新的 `UniqueRc`。
    ///
    /// 可以用 [`UniqueRc::downgrade`] 创建指向这个 `UniqueRc` 的弱引用。在把
    /// 这个 `UniqueRc` 转换成 [`Rc`] 之前，升级这些弱引用都会失败。
    /// 把这个 `UniqueRc` 转换成 [`Rc`] 之后，之前创建的任何弱引用都会
    /// 指向这个新的 [`Rc`]。
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    // #[unstable(feature = "allocator_api", issue = "163177")]
    #[must_use]
    pub fn new_in(value: T, alloc: A) -> Self {
        let (ptr, alloc) = Box::into_non_null_with_allocator(Box::new_in(
            RcInner {
                strong: Cell::new(0),
                // keep one weak reference so if all the weak pointers that are created are dropped
                // the UniqueRc still stays valid.
                weak: Cell::new(1),
                value,
            },
            alloc,
        ));
        Self { ptr, _marker: PhantomData, _marker2: PhantomData, alloc }
    }

    /// 和 [`new_in`](Self::new_in) 类似，但如果内存分配
    /// 失败，会返回一个错误，而不是调用 [`handle_alloc_error`]。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    // #[unstable(feature = "allocator_api", issue = "163177")]
    pub fn try_new_in(value: T, alloc: A) -> Result<Self, AllocError> {
        let (ptr, alloc) = Box::into_non_null_with_allocator(Box::try_new_in(
            RcInner {
                strong: Cell::new(0),
                // keep one weak reference so if all the weak pointers that are created are dropped
                // the UniqueRc still stays valid.
                weak: Cell::new(1),
                value,
            },
            alloc,
        )?);
        Ok(Self { ptr, _marker: PhantomData, _marker2: PhantomData, alloc })
    }

    /// 消耗 `UniqueRc`（调用后不能再用原来的值），返回它包着的值和分配器。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    // #[unstable(feature = "allocator_api", issue = "163177")]
    #[must_use]
    pub fn unwrap_with_allocator(this: Self) -> (T, A) {
        let inner_ptr = this.ptr;
        let (data_ptr, alloc) = Self::into_raw_with_allocator(this);

        // SAFETY: Conceptually moves out of the `UniqueRc`.
        // We do not use the data inside ever again.
        let val = unsafe { data_ptr.read() };

        // Drop the strong-weak ref
        drop(Weak { ptr: inner_ptr, alloc: &alloc });

        (val, alloc)
    }

    /// 消耗 `UniqueRc`（调用后不能再用原来的值），返回它包着的值。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    #[must_use]
    pub fn unwrap(this: Self) -> T {
        Self::unwrap_with_allocator(this).0
    }

    /// 对 `UniqueRc` 里的值做映射（用函数把它变成另一个值），并尽可能重复使用原来的内存。
    ///
    /// 调用 `f` 时传入的是指向 `UniqueRc` 里那个值的引用，而返回的结果
    /// 也装在一个 `UniqueRc` 里。
    ///
    /// 注意：这是一个关联函数（要通过类型名来调用的函数），也就是说，你必须
    /// 写成 `UniqueRc::map(u, f)` 来调用它，而不是 `u.map(f)`。这样做
    /// 是为了不和内部类型上的方法发生冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    ///
    /// use std::rc::UniqueRc;
    ///
    /// let r = UniqueRc::new(7);
    /// let new = UniqueRc::map(r, |i| i + 7);
    /// assert_eq!(*new, 14);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    pub fn map<U>(this: Self, f: impl FnOnce(T) -> U) -> UniqueRc<U, A> {
        if size_of::<T>() == size_of::<U>()
            && align_of::<T>() == align_of::<U>()
            && UniqueRc::weak_count(&this) == 0
        {
            // ignore-tidy-undocumented-unsafe
            unsafe {
                let (ptr, alloc) = UniqueRc::into_raw_with_allocator(this);
                let value = ptr.read();
                let allocation =
                    UniqueRc::from_raw_with_allocator(ptr.cast::<mem::MaybeUninit<U>>(), alloc);

                UniqueRc::write(allocation, f(value))
            }
        } else {
            let (val, alloc) = UniqueRc::unwrap_with_allocator(this);
            UniqueRc::new_in(f(val), alloc)
        }
    }

    /// 尝试对 `UniqueRc` 里的值做映射，并尽可能重复使用原来的内存。
    ///
    /// 调用 `f` 时传入的是指向 `UniqueRc` 里那个值的引用；如果操作成功，
    /// 返回的结果也装在一个 `UniqueRc` 里。
    ///
    /// 注意：这是一个关联函数（要通过类型名来调用的函数），也就是说，你必须
    /// 写成 `UniqueRc::try_map(u, f)` 来调用它，而不是 `u.try_map(f)`。这样做
    /// 是为了不和内部类型上的方法发生冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(smart_pointer_try_map)]
    /// #![feature(unique_rc_arc)]
    ///
    /// use std::rc::UniqueRc;
    ///
    /// let b = UniqueRc::new(7);
    /// let new = UniqueRc::try_map(b, u32::try_from).unwrap();
    /// assert_eq!(*new, 7);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "smart_pointer_try_map", issue = "144419")]
    pub fn try_map<R>(
        this: Self,
        f: impl FnOnce(T) -> R,
    ) -> <R::Residual as Residual<UniqueRc<R::Output, A>>>::TryType
    where
        R: Try,
        R::Residual: Residual<UniqueRc<R::Output, A>>,
    {
        if size_of::<T>() == size_of::<R::Output>()
            && align_of::<T>() == align_of::<R::Output>()
            && UniqueRc::weak_count(&this) == 0
        {
            // ignore-tidy-undocumented-unsafe
            unsafe {
                let (ptr, alloc) = UniqueRc::into_raw_with_allocator(this);
                let value = ptr.read();
                let allocation = UniqueRc::from_raw_with_allocator(
                    ptr.cast::<mem::MaybeUninit<R::Output>>(),
                    alloc,
                );

                try { UniqueRc::write(allocation, f(value)?) }
            }
        } else {
            let (val, alloc) = UniqueRc::unwrap_with_allocator(this);
            try { UniqueRc::new_in(f(val)?, alloc) }
        }
    }
}

impl<T: ?Sized, A: Allocator> UniqueRc<T, A> {
    #[cfg(not(no_global_oom_handling))]
    unsafe fn from_raw_with_allocator(ptr: *const T, alloc: A) -> Self {
        // SAFETY: Upheld by caller.
        let offset = unsafe { data_offset(ptr) };

        // Reverse the offset to find the original RcInner.
        // SAFETY: Upheld by caller.
        let rc_ptr = unsafe { ptr.byte_sub(offset) as *mut RcInner<T> };

        Self {
            // SAFETY: Upheld by caller.
            ptr: unsafe { NonNull::new_unchecked(rc_ptr) },
            _marker: PhantomData,
            _marker2: PhantomData,
            alloc,
        }
    }

    fn into_raw_with_allocator(this: Self) -> (*const T, A) {
        let this = ManuallyDrop::new(this);
        // SAFETY: The copy of the allocator stored in `this` is forgotten
        (Self::as_ptr(&this), unsafe { ptr::read(&this.alloc) })
    }

    /// 把 `UniqueRc` 转换成普通的 [`Rc`]。
    ///
    /// 这会消耗 `UniqueRc`（调用后不能再用原来的值），并返回一个普通的 [`Rc`]，里面装的就是 `value`，
    /// 也就是传给 `into_rc` 的那个值。
    ///
    /// 在调用这个方法之前创建的任何弱引用，现在都可以升级
    /// 成强引用了。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    pub fn into_rc(this: Self) -> Rc<T, A> {
        let mut this = ManuallyDrop::new(this);

        // Move the allocator out.
        // SAFETY: `this.alloc` will not be accessed again, nor dropped because it is in
        // a `ManuallyDrop`.
        let alloc: A = unsafe { ptr::read(&this.alloc) };

        // SAFETY: This pointer was allocated at creation time so we know it is valid.
        unsafe {
            // Convert our weak reference into a strong reference
            this.ptr.as_mut().strong.set(1);
            Rc::from_inner_in(this.ptr, alloc)
        }
    }

    #[cfg(not(no_global_oom_handling))]
    fn weak_count(this: &Self) -> usize {
        this.inner().weak() - 1
    }

    #[cfg(not(no_global_oom_handling))]
    fn inner(&self) -> &RcInner<T> {
        // SAFETY: while this UniqueRc is alive we're guaranteed that the inner pointer is valid.
        unsafe { self.ptr.as_ref() }
    }

    fn as_ptr(this: &Self) -> *const T {
        let ptr: *mut RcInner<T> = NonNull::as_ptr(this.ptr);

        // SAFETY: This cannot go through Deref::deref or UniqueRc::inner because
        // this is required to retain raw/mut provenance such that e.g. `get_mut` can
        // write through the pointer after the Rc is recovered through `from_raw`.
        unsafe { &raw mut (*ptr).value }
    }

    #[inline]
    fn into_inner_with_allocator(this: Self) -> (NonNull<RcInner<T>>, A) {
        let this = mem::ManuallyDrop::new(this);
        // SAFETY: Pointer is valid for reads.
        (this.ptr, unsafe { ptr::read(&this.alloc) })
    }

    #[inline]
    unsafe fn from_inner_in(ptr: NonNull<RcInner<T>>, alloc: A) -> Self {
        Self { ptr, _marker: PhantomData, _marker2: PhantomData, alloc }
    }
}

impl<T: ?Sized, A: AllocatorClone> UniqueRc<T, A> {
    /// 创建一个指向这个 `UniqueRc` 的新弱引用。
    ///
    /// 在这个 `UniqueRc` 还没有被转换
    /// 成 [`Rc`]（用的是 [`UniqueRc::into_rc`]）之前，试图升级这个弱引用会失败。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    pub fn downgrade(this: &Self) -> Weak<T, A> {
        // SAFETY: This pointer was allocated at creation time and we guarantee that we only have
        // one strong reference before converting to a regular Rc.
        unsafe {
            this.ptr.as_ref().inc_weak();
        }
        Weak { ptr: this.ptr, alloc: this.alloc.clone() }
    }
}

impl<T, A: Allocator> UniqueRc<mem::MaybeUninit<T>, A> {
    /// 写入值，然后转换成 `UniqueRc<T, A>`。
    ///
    /// 这个方法的转换方式和 [`assume_init`](Self::assume_init) 类似，但
    /// 会在转换之前先把 `value` 写进去，这样就保证了安全。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    #[must_use]
    pub fn write(mut this: Self, value: T) -> UniqueRc<T, A> {
        // SAFETY: Writing initialises the wrapped value.
        unsafe {
            this.write(value);
            this.assume_init()
        }
    }

    /// 转换成 `UniqueRc<T, A>`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 和 [`MaybeUninit::assume_init`] 一样，
    /// 要由调用者来保证这个值
    /// 确实已经处于初始化完成的状态。
    /// 如果内容还没有完全初始化就调用它，
    /// 会立刻导致未定义行为（Rust 不规定会发生什么）。
    ///
    /// [`MaybeUninit::assume_init`]: mem::MaybeUninit::assume_init
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    #[must_use]
    pub unsafe fn assume_init(self) -> UniqueRc<T, A> {
        let (ptr, alloc) = UniqueRc::into_inner_with_allocator(self);
        // SAFETY: Upheld by caller.
        unsafe { UniqueRc::from_inner_in(ptr.cast(), alloc) }
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> Deref for UniqueRc<T, A> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: This pointer was allocated at creation time so we know it is valid.
        unsafe { &self.ptr.as_ref().value }
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> DerefMut for UniqueRc<T, A> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: This pointer was allocated at creation time so we know it is valid. We know we
        // have unique ownership and therefore it's safe to make a mutable reference because
        // `UniqueRc` owns the only strong reference to itself.
        unsafe { &mut (*self.ptr.as_ptr()).value }
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
unsafe impl<#[may_dangle] T: ?Sized, A: Allocator> Drop for UniqueRc<T, A> {
    fn drop(&mut self) {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            // destroy the contained object
            drop_in_place(DerefMut::deref_mut(self));

            // remove the implicit "strong weak" pointer now that we've destroyed the contents.
            self.ptr.as_ref().dec_weak();

            if self.ptr.as_ref().weak() == 0 {
                self.alloc.deallocate(self.ptr.cast(), Layout::for_value_raw(self.ptr.as_ptr()));
            }
        }
    }
}

/// 一个独自拥有某个 [`RcInner`] 的指针。**它并不表示里面的内容已经初始化完成，**
/// 但它被丢弃（drop）时，会释放这块内存（不会丢弃里面的值）。
///
/// 它是 [`Rc::make_mut()`] 的辅助类型，用来保证发生 panic（程序报错并中断）时也能正确清理。
/// 它几乎和 `UniqueRc<MaybeUninit<T>, A>` 一模一样，唯一的区别是它允许 `T: !Sized`
/// （也就是 T 可以是大小不确定的类型），而 `MaybeUninit` 不允许。
struct UniqueRcUninit<T: ?Sized, A: Allocator> {
    ptr: NonNull<RcInner<T>>,
    layout_for_value: Layout,
    alloc: Option<A>,
}

impl<T: ?Sized, A: Allocator> UniqueRcUninit<T, A> {
    /// 分配一个 RcInner，它的内存布局（数据怎么排列、占多少空间）适合存放 `for_value` 或它的克隆。
    #[cfg(not(no_global_oom_handling))]
    fn new(for_value: &T, alloc: A) -> UniqueRcUninit<T, A> {
        let layout = Layout::for_value(for_value);
        // ignore-tidy-undocumented-unsafe
        let ptr = unsafe {
            Rc::allocate_for_layout(
                layout,
                |layout_for_rc_inner| alloc.allocate(layout_for_rc_inner),
                |mem| mem.with_metadata_of(ptr::from_ref(for_value) as *const RcInner<T>),
            )
        };
        Self { ptr: NonNull::new(ptr).unwrap(), layout_for_value: layout, alloc: Some(alloc) }
    }

    /// 分配一个 RcInner，它的内存布局（数据怎么排列、占多少空间）适合存放 `for_value` 或它的克隆，
    /// 如果分配失败就返回一个错误。
    fn try_new(for_value: &T, alloc: A) -> Result<UniqueRcUninit<T, A>, AllocError> {
        let layout = Layout::for_value(for_value);
        // ignore-tidy-undocumented-unsafe
        let ptr = unsafe {
            Rc::try_allocate_for_layout(
                layout,
                |layout_for_rc_inner| alloc.allocate(layout_for_rc_inner),
                |mem| mem.with_metadata_of(ptr::from_ref(for_value) as *const RcInner<T>),
            )?
        };
        Ok(Self { ptr: NonNull::new(ptr).unwrap(), layout_for_value: layout, alloc: Some(alloc) })
    }

    /// 返回需要往里面写入数据、用来初始化 [`Rc`] 的那个指针。
    fn data_ptr(&mut self) -> *mut T {
        let offset = data_offset_alignment(self.layout_for_value.alignment());
        // ignore-tidy-undocumented-unsafe
        unsafe { self.ptr.as_ptr().byte_add(offset) as *mut T }
    }

    /// 把它升级成普通的 [`Rc`]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 数据必须已经初始化完成（也就是已经往 [`Self::data_ptr()`] 写入了数据）。
    unsafe fn into_rc(self) -> Rc<T, A> {
        let mut this = ManuallyDrop::new(self);
        let ptr = this.ptr;
        let alloc = this.alloc.take().unwrap();

        // SAFETY: The pointer is valid as per `UniqueRcUninit::new`, and the caller is responsible
        // for having initialized the data.
        unsafe { Rc::from_ptr_in(ptr.as_ptr(), alloc) }
    }
}

impl<T: ?Sized, A: Allocator> Drop for UniqueRcUninit<T, A> {
    fn drop(&mut self) {
        // SAFETY:
        // * new() produced a pointer safe to deallocate.
        // * We own the pointer unless into_rc() was called, which forgets us.
        unsafe {
            self.alloc.take().unwrap().deallocate(
                self.ptr.cast(),
                rc_inner_layout_for_value_layout(self.layout_for_value),
            );
        }
    }
}

#[stable(feature = "allocator_api", since = "1.100.0")]
unsafe impl<T: ?Sized + Allocator, A: Allocator> Allocator for Rc<T, A> {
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

/// 这个 trait（规定类型需提供哪些能力的约定）的实现尚不稳定，只能在 nightly 版（Rust 的测试版）中配合 `feature(allocator_ext)` 使用。
#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
#[unstable_feature_bound(allocator_ext)]
impl<T: ?Sized + Allocator, A: Allocator> AllocatorNightly for Rc<T, A> {}

#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
unsafe impl<T: Allocator + ?Sized, A: AllocatorClone> AllocatorClone for Rc<T, A> {}
