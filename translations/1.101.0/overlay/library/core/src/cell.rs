//! 可以共享的可变容器。
//!
//! Rust 的内存安全建立在这条规则之上：对于一个对象 `T`，只可能
//! 出现下面两种情况之一：
//!
//! - 指向这个对象的若干个不可变引用（`&T`）（也叫**别名**）。
//! - 指向这个对象的一个可变引用（`&mut T`）（也叫**可变性**）。
//!
//! 这条规则由 Rust 编译器强制执行。然而，有些情况下这条规则不够
//! 灵活。有时我们需要对一个对象同时拥有多个引用，
//! 还能修改它。
//!
//! 之所以需要可以共享的可变容器，是为了即使在存在别名的
//! 情况下，也能以受控的方式修改值。这个模块里的各种 cell（单元）类型只允许在单个
//! 线程中这样做（这是靠不实现 [`Sync`] 来保证的）。
//! 如果你需要在多个线程之间共享并修改值，每种单元类型都有一个
//! 对应的 [`std::sync`] 类型可以使用。另请参阅 [`atomic`] 类型，
//! 它们为基本类型提供了跨线程的共享可变性。
//!
//! 单元类型的值可以通过共享引用（也就是常见的 `&T`
//! 类型）来修改，而大多数 Rust 类型只能通过独占的（`&mut T`）引用来修改。
//! 我们说这些单元类型提供了“内部可变性”（通过 `&T` 就能修改），与此相对，
//! 典型的 Rust 类型表现出的是“继承可变性”（只能通过 `&mut T` 修改）。
//!
//! 单元类型有四种：`Cell<T>`、`RefCell<T>`、`OnceCell<T>` 和
//! `LazyCell<T>`。它们各自提供了不同的方式来实现安全的内部可变性。
//!
//! [`std::sync`]: ../sync/index.html
//!
//! ## `Cell<T>`
//!
//! [`Cell<T>`] 通过把值移进、移出单元来实现内部可变性。也就是说，
//! 永远拿不到指向内部值的 `&T`，而且不先把它换成别的值，就无法直接
//! 取出这个值本身。这个类型提供了下面的
//! 方法：
//!
//!  - 对于实现了 [`Copy`] 的类型，[`get`](Cell::get) 方法通过复制一份来取出当前的
//!    内部值。
//!  - 对于实现了 [`Default`] 的类型，[`take`](Cell::take) 方法会把当前的
//!    内部值替换成 [`Default::default()`]，并返回被替换掉的那个值。
//!  - 所有类型都有：
//!    - [`replace`](Cell::replace)：替换当前的内部值，并返回被替换掉的
//!      值。
//!    - [`into_inner`](Cell::into_inner)：这个方法会消耗 `Cell<T>`，并返回
//!      内部值。
//!    - [`set`](Cell::set)：这个方法会替换内部值，并丢弃被替换掉的值。
//!
//! `Cell<T>` 通常用于比较简单的类型，对这些类型来说，复制或移动值不会太
//! 耗费资源（比如数字）；只要有可能，通常应该优先选它而不是其他单元类型。
//! 对于比较大的、不能复制的类型，`RefCell` 更有优势。
//!
//! ## `RefCell<T>`
//!
//! [`RefCell<T>`] 利用 Rust 的生命周期（引用有效的期限）来实现“动态借用”，这个过程让人可以
//! 临时取得对内部值的独占、可变的访问权。对 `RefCell<T>` 的借用是在
//! _运行时_ 追踪的，而 Rust 自带的引用类型则完全是在编译时
//! 静态追踪的。
//!
//! 想要取得指向 `RefCell` 内部值的不可变引用（`&T`），可以用
//! [`borrow`](`RefCell::borrow`)；想要取得可变借用（`&mut T`），可以用
//! [`borrow_mut`](`RefCell::borrow_mut`)。调用这些函数时，它们会先确认
//! Rust 的借用规则能够得到满足：允许有任意多个不可变借用，或者
//! 只有一个可变借用，但两者绝不能同时存在。如果尝试进行的借用会违反
//! 这些规则，线程就会 panic（程序报错并中断执行）。
//!
//! 与 `RefCell<T>` 对应的 [`Sync`] 版本是 [`RwLock<T>`]。
//!
//! ## `OnceCell<T>`
//!
//! [`OnceCell<T>`] 有点像是 `Cell` 和 `RefCell` 的混合体，它适用于那些
//! 通常只需要设置一次的值。这意味着可以取得引用 `&T`，既不用移动或复制内部值
//! （这一点不同于 `Cell`），也不用做运行时检查（这一点不同于
//! `RefCell`）。不过，一旦设置好，它的值就不能再更新，除非你持有
//! 指向这个 `OnceCell` 的可变引用。
//!
//! `OnceCell` 提供了以下方法：
//!
//! - [`get`](OnceCell::get)：取得指向内部值的引用
//! - [`set`](OnceCell::set)：如果内部值还没有设置，就设置它（返回一个 `Result`）
//! - [`get_or_init`](OnceCell::get_or_init)：返回内部值，必要时先初始化
//! - [`get_mut`](OnceCell::get_mut)：提供指向内部值的可变引用，只有当你持有
//!   指向这个单元本身的可变引用时才可用。
//!
//! 与 `OnceCell<T>` 对应的 [`Sync`] 版本是 [`OnceLock<T>`]。
//!
//! ## `LazyCell<T, F>`
//!
//! 使用 OnceCell 时有一种常见的写法：对于某个给定的 OnceCell，每次调用
//! [`OnceCell::get_or_init`] 时都用同一个函数。[`LazyCell`] 提供的正是这种功能：
//! 它把存放 `T` 的单元和 `F` 这样的函数配成一对，并且在给出 `&T` 之前总会先调用 `F`。
//! 这一切都是隐式发生的：只要尝试对 LazyCell 解引用来取得它的内容，
//! 因此，在一个由常量初始化好的位置上使用它，要透明得多。
//!
//! 不符合这种情况的更复杂的用法，可以改用 `OnceCell<T>` 来实现。
//!
//! `LazyCell` 的工作方式是提供一个会调用该函数的 `impl Deref` 实现，
//! 所以你只要通过解引用就能使用它（例如 `*lazy_cell` 或 `lazy_cell.deref()`）。
//!
//! 与 `LazyCell<T, F>` 对应的 [`Sync`] 版本是 [`LazyLock<T, F>`]。
//!
//! # <a id="when-to-choose-interior-mutability"></a>什么时候该选内部可变性
//!
//! 更常见的继承可变性（修改值时必须独占访问）是
//! 让 Rust 能够对指针别名做出严密推理的关键语言特性之一，
//! 从而在编译阶段就静态地防止导致崩溃的错误。因此，人们更倾向于用继承可变性，
//! 而内部可变性多少算是不得已的办法。不过，既然单元类型让本来
//! 不允许的修改成为可能，那么有时使用内部可变性可能是合适的，
//! 甚至是*必须*的，例如：
//!
//! * 在不可变的东西“内部”引入可变性
//! * 逻辑上不可变的方法的实现细节。
//! * 会修改值的 [`Clone`] 实现。
//!
//! ## <a id="introducing-mutability-inside-of-something-immutable"></a>在不可变的东西“内部”引入可变性
//!
//! 许多共享智能指针类型（包括 [`Rc<T>`] 和 [`Arc<T>`]）提供的容器可以
//! 被克隆，并在多方之间共享。由于其中装的值可能被多个别名指向，它们
//! 只能用 `&` 借用，不能用 `&mut` 借用。要是没有单元，就根本
//! 无法修改这些智能指针里面的数据。
//!
//! 因此，一种很常见的做法是把 `RefCell<T>` 放进共享指针类型里，以此重新引入
//! 可变性：
//!
//! ```
//! use std::cell::{RefCell, RefMut};
//! use std::collections::HashMap;
//! use std::rc::Rc;
//!
//! fn main() {
//!     let shared_map: Rc<RefCell<_>> = Rc::new(RefCell::new(HashMap::new()));
//!     // Create a new block to limit the scope of the dynamic borrow
//!     {
//!         let mut map: RefMut<'_, _> = shared_map.borrow_mut();
//!         map.insert("africa", 92388);
//!         map.insert("kyoto", 11837);
//!         map.insert("piccadilly", 11826);
//!         map.insert("marbles", 38);
//!     }
//!
//!     // Note that if we had not let the previous borrow of the cache fall out
//!     // of scope then the subsequent borrow would cause a dynamic thread panic.
//!     // This is the major hazard of using `RefCell`.
//!     let total: i32 = shared_map.borrow().values().sum();
//!     println!("{total}");
//! }
//! ```
//!
//! 注意，这个例子用的是 `Rc<T>` 而不是 `Arc<T>`。`RefCell<T>` 是给单线程
//! 场景用的。多线程场景下如果需要共享可变性，请考虑用 [`RwLock<T>`] 或 [`Mutex<T>`]
//! 这样的类型。
//!
//! ## <a id="implementation-details-of-logically-immutable-methods"></a>逻辑上不可变的方法的实现细节
//!
//! 有时，我们可能不希望在 API（供程序调用的接口）中暴露出
//! “幕后”其实发生了修改。这可能是因为从逻辑上讲这个操作是不可变的，但比如缓存
//! 迫使实现去做修改；或者因为你必须借助修改来实现
//! 一个原本定义为接收 `&self` 的 trait（特征，用来规定一组方法的接口）方法。
//!
//! ```
//! # #![allow(dead_code)]
//! use std::cell::OnceCell;
//!
//! struct Graph {
//!     edges: Vec<(i32, i32)>,
//!     span_tree_cache: OnceCell<Vec<(i32, i32)>>
//! }
//!
//! impl Graph {
//!     fn minimum_spanning_tree(&self) -> Vec<(i32, i32)> {
//!         self.span_tree_cache
//!             .get_or_init(|| self.calc_span_tree())
//!             .clone()
//!     }
//!
//!     fn calc_span_tree(&self) -> Vec<(i32, i32)> {
//!         // Expensive computation goes here
//!         vec![]
//!     }
//! }
//! ```
//!
//! ## <a id="mutating-implementations-of-clone"></a>会修改值的 `Clone` 实现
//!
//! 这只是前一种情况的一个特例（不过很常见）：对那些
//! 看起来不可变的操作隐藏其可变性。人们期望 [`clone`](Clone::clone) 方法
//! 不改变源值，所以它被声明为接收 `&self`，而不是 `&mut self`。因此，
//! `clone` 方法中发生的任何修改都必须使用单元类型。例如，[`Rc<T>`] 把它的
//! 引用计数放在一个 `Cell<T>` 里来维护。
//!
//! ```
//! use std::cell::Cell;
//! use std::ptr::NonNull;
//! use std::process::abort;
//! use std::marker::PhantomData;
//!
//! struct Rc<T: ?Sized> {
//!     ptr: NonNull<RcInner<T>>,
//!     phantom: PhantomData<RcInner<T>>,
//! }
//!
//! struct RcInner<T: ?Sized> {
//!     strong: Cell<usize>,
//!     refcount: Cell<usize>,
//!     value: T,
//! }
//!
//! impl<T: ?Sized> Clone for Rc<T> {
//!     fn clone(&self) -> Rc<T> {
//!         self.inc_strong();
//!         Rc {
//!             ptr: self.ptr,
//!             phantom: PhantomData,
//!         }
//!     }
//! }
//!
//! trait RcInnerPtr<T: ?Sized> {
//!
//!     fn inner(&self) -> &RcInner<T>;
//!
//!     fn strong(&self) -> usize {
//!         self.inner().strong.get()
//!     }
//!
//!     fn inc_strong(&self) {
//!         self.inner()
//!             .strong
//!             .set(self.strong()
//!                      .checked_add(1)
//!                      .unwrap_or_else(|| abort() ));
//!     }
//! }
//!
//! impl<T: ?Sized> RcInnerPtr<T> for Rc<T> {
//!    fn inner(&self) -> &RcInner<T> {
//!        unsafe {
//!            self.ptr.as_ref()
//!        }
//!    }
//! }
//! ```
//!
//! [`Arc<T>`]: ../../std/sync/struct.Arc.html
//! [`Rc<T>`]: ../../std/rc/struct.Rc.html
//! [`RwLock<T>`]: ../../std/sync/struct.RwLock.html
//! [`Mutex<T>`]: ../../std/sync/struct.Mutex.html
//! [`OnceLock<T>`]: ../../std/sync/struct.OnceLock.html
//! [`LazyLock<T, F>`]: ../../std/sync/struct.LazyLock.html
//! [`Sync`]: ../../std/marker/trait.Sync.html
//! [`atomic`]: crate::sync::atomic

#![stable(feature = "rust1", since = "1.0.0")]

use crate::cmp::Ordering;
use crate::fmt::{self, Debug, Display};
use crate::marker::{Destruct, PhantomData, Unsize};
use crate::mem::{self, ManuallyDrop};
use crate::ops::{self, CoerceUnsized, Deref, DerefMut, DerefPure, DispatchFromDyn};
use crate::panic::const_panic;
use crate::pin::PinSafePointer;
use crate::ptr::{self, NonNull};
use crate::range;

mod covariant_unsafe_cell;
mod lazy;
mod once;

#[unstable(feature = "covariant_unsafe_cell", issue = "159735")]
pub use covariant_unsafe_cell::CovariantUnsafeCell;
#[stable(feature = "lazy_cell", since = "1.80.0")]
pub use lazy::LazyCell;
#[stable(feature = "once_cell", since = "1.70.0")]
pub use once::OnceCell;

/// 一个可变的内存位置。
///
/// # <a id="memory-layout"></a>内存布局
///
/// `Cell<T>` 的[内存布局和注意事项与
/// `UnsafeCell<T>`](UnsafeCell#memory-layout) 相同。特别地，这意味着
/// `Cell<T>` 在内存中的表示形式和它内部的类型 `T` 相同。
///
/// # <a id="examples"></a>示例
///
/// 在这个例子中，你可以看到 `Cell<T>` 让一个不可变的
/// 结构体内部也能进行修改。换句话说，它实现了“内部可变性”。
///
/// ```
/// use std::cell::Cell;
///
/// struct SomeStruct {
///     regular_field: u8,
///     special_field: Cell<u8>,
/// }
///
/// let my_struct = SomeStruct {
///     regular_field: 0,
///     special_field: Cell::new(1),
/// };
///
/// let new_value = 100;
///
/// // ERROR: `my_struct` is immutable
/// // my_struct.regular_field = new_value;
///
/// // WORKS: although `my_struct` is immutable, `special_field` is a `Cell`,
/// // which can always be mutated
/// my_struct.special_field.set(new_value);
/// assert_eq!(my_struct.special_field.get(), new_value);
/// ```
///
/// 更多信息请看[模块级文档](self)。
#[rustc_diagnostic_item = "Cell"]
#[stable(feature = "rust1", since = "1.0.0")]
#[repr(transparent)]
#[rustc_pub_transparent]
pub struct Cell<#[rustc_assert_variance(invariant)] T: ?Sized> {
    value: UnsafeCell<T>,
}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: ?Sized> Send for Cell<T> where T: Send {}

// Note that this negative impl isn't strictly necessary for correctness,
// as `Cell` wraps `UnsafeCell`, which is itself `!Sync`.
// However, given how important `Cell`'s `!Sync`-ness is,
// having an explicit negative impl is nice for documentation purposes
// and results in nicer error messages.
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> !Sync for Cell<T> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Copy> Clone for Cell<T> {
    #[inline]
    fn clone(&self) -> Cell<T> {
        Cell::new(self.get())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<T: [const] Default> Default for Cell<T> {
    /// 创建一个 `Cell<T>`，其中的值是 T 的 `Default` 值。
    #[inline]
    fn default() -> Cell<T> {
        Cell::new(Default::default())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PartialEq + Copy> PartialEq for Cell<T> {
    #[inline]
    fn eq(&self, other: &Cell<T>) -> bool {
        self.get() == other.get()
    }
}

#[stable(feature = "cell_eq", since = "1.2.0")]
impl<T: Eq + Copy> Eq for Cell<T> {}

#[stable(feature = "cell_ord", since = "1.10.0")]
impl<T: PartialOrd + Copy> PartialOrd for Cell<T> {
    #[inline]
    fn partial_cmp(&self, other: &Cell<T>) -> Option<Ordering> {
        self.get().partial_cmp(&other.get())
    }

    #[inline]
    fn lt(&self, other: &Cell<T>) -> bool {
        self.get() < other.get()
    }

    #[inline]
    fn le(&self, other: &Cell<T>) -> bool {
        self.get() <= other.get()
    }

    #[inline]
    fn gt(&self, other: &Cell<T>) -> bool {
        self.get() > other.get()
    }

    #[inline]
    fn ge(&self, other: &Cell<T>) -> bool {
        self.get() >= other.get()
    }
}

#[stable(feature = "cell_ord", since = "1.10.0")]
impl<T: Ord + Copy> Ord for Cell<T> {
    #[inline]
    fn cmp(&self, other: &Cell<T>) -> Ordering {
        self.get().cmp(&other.get())
    }
}

#[stable(feature = "cell_from", since = "1.12.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<T> for Cell<T> {
    /// 创建一个包含给定值的新 `Cell<T>`。
    fn from(t: T) -> Cell<T> {
        Cell::new(t)
    }
}

impl<T> Cell<T> {
    /// 创建一个包含给定值的新 `Cell`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// let c = Cell::new(5);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_cell_new", since = "1.24.0")]
    #[inline]
    pub const fn new(value: T) -> Cell<T> {
        Cell { value: UnsafeCell::new(value) }
    }

    /// 设置里面的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// let c = Cell::new(5);
    ///
    /// c.set(10);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cell_traits", issue = "147787")]
    #[lint::should_not_be_called_on_const_items]
    pub const fn set(&self, val: T)
    where
        T: [const] Destruct,
    {
        self.replace(val);
    }

    /// 交换两个 `Cell` 中保存的值。
    ///
    /// 它和 `std::mem::swap` 的区别在于，这个函数不
    /// 需要 `&mut` 引用。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `self` 和 `other` 是两个不同的、部分重叠的 `Cell`，这个函数就会 panic（程序报错并中断执行）。
    /// （只用标准库的方法，是不可能创建出这种部分重叠的 `Cell` 的。
    /// 不过，不安全的代码可以做到，比如创建两个部分重叠的 `&Cell<[i32; 2]>`。）
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// let c1 = Cell::new(5i32);
    /// let c2 = Cell::new(10i32);
    /// c1.swap(&c2);
    /// assert_eq!(10, c1.get());
    /// assert_eq!(5, c2.get());
    /// ```
    #[inline]
    #[stable(feature = "move_cell", since = "1.17.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn swap(&self, other: &Self) {
        // This function documents that it *will* panic, and intrinsics::is_nonoverlapping doesn't
        // do the check in const, so trying to use it here would be inviting unnecessary fragility.
        fn is_nonoverlapping<T>(src: *const T, dst: *const T) -> bool {
            let src_usize = src.addr();
            let dst_usize = dst.addr();
            let diff = src_usize.abs_diff(dst_usize);
            diff >= size_of::<T>()
        }

        if ptr::eq(self, other) {
            // Swapping wouldn't change anything.
            return;
        }
        if !is_nonoverlapping(self, other) {
            // See <https://github.com/rust-lang/rust/issues/80778> for why we need to stop here.
            panic!("`Cell::swap` on overlapping non-identical `Cell`s");
        }
        // SAFETY: This can be risky if called from separate threads, but `Cell`
        // is `!Sync` so this won't happen. This also won't invalidate any
        // pointers since `Cell` makes sure nothing else will be pointing into
        // either of these `Cell`s. We also excluded shenanigans like partially overlapping `Cell`s,
        // so `swap` will just properly copy two full values of type `T` back and forth.
        unsafe {
            mem::swap(&mut *self.value.get(), &mut *other.value.get());
        }
    }

    /// 把包含的值替换成 `val`，并返回原来包含的那个值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// let cell = Cell::new(5);
    /// assert_eq!(cell.get(), 5);
    /// assert_eq!(cell.replace(10), 5);
    /// assert_eq!(cell.get(), 10);
    /// ```
    #[inline]
    #[stable(feature = "move_cell", since = "1.17.0")]
    #[rustc_const_stable(feature = "const_cell", since = "1.88.0")]
    #[rustc_confusables("swap")]
    #[lint::should_not_be_called_on_const_items]
    pub const fn replace(&self, val: T) -> T {
        // SAFETY: This can cause data races if called from a separate thread,
        // but `Cell` is `!Sync` so this won't happen.
        mem::replace(unsafe { &mut *self.value.get() }, val)
    }

    /// 取出里面的值，并消耗这个单元。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// let c = Cell::new(5);
    /// let five = c.into_inner();
    ///
    /// assert_eq!(five, 5);
    /// ```
    #[stable(feature = "move_cell", since = "1.17.0")]
    #[rustc_const_stable(feature = "const_cell_into_inner", since = "1.83.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    pub const fn into_inner(self) -> T {
        self.value.into_inner()
    }
}

impl<T: Copy> Cell<T> {
    /// 返回包含的值的一份副本。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// let c = Cell::new(5);
    ///
    /// let five = c.get();
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_cell", since = "1.88.0")]
    #[lint::should_not_be_called_on_const_items]
    pub const fn get(&self) -> T {
        // SAFETY: This can cause data races if called from a separate thread,
        // but `Cell` is `!Sync` so this won't happen.
        unsafe { *self.value.get() }
    }

    /// 用一个函数更新包含的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// let c = Cell::new(5);
    /// c.update(|x| x + 1);
    /// assert_eq!(c.get(), 6);
    /// ```
    #[inline]
    #[stable(feature = "cell_update", since = "1.88.0")]
    #[rustc_const_unstable(feature = "const_cell_traits", issue = "147787")]
    #[lint::should_not_be_called_on_const_items]
    pub const fn update(&self, f: impl [const] FnOnce(T) -> T)
    where
        // FIXME(const-hack): `Copy` should imply `const Destruct`
        T: [const] Destruct,
    {
        let old = self.get();
        self.set(f(old));
    }
}

impl<T: ?Sized> Cell<T> {
    /// 返回一个指向这个单元中底层数据的裸指针。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// let c = Cell::new(5);
    ///
    /// let ptr = c.as_ptr();
    /// ```
    #[inline]
    #[stable(feature = "cell_as_ptr", since = "1.12.0")]
    #[rustc_const_stable(feature = "const_cell_as_ptr", since = "1.32.0")]
    #[lint::as_ptr]
    #[lint::never_returns_null_ptr]
    pub const fn as_ptr(&self) -> *mut T {
        self.value.get()
    }

    /// 返回一个指向底层数据的可变引用。
    ///
    /// 这个调用会（在编译时）可变地借用 `Cell`，这就保证了
    /// 我们持有的是唯一的引用。
    ///
    /// 不过要小心：这个方法要求 `self` 可变，而
    /// 在使用 `Cell` 时通常情况并非如此。如果你需要
    /// 通过引用来实现内部可变性，可以考虑用 `RefCell`，它通过
    /// [`borrow_mut`] 方法提供经过运行时检查的可变借用。
    ///
    /// [`borrow_mut`]: RefCell::borrow_mut()
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// let mut c = Cell::new(5);
    /// *c.get_mut() += 1;
    ///
    /// assert_eq!(c.get(), 6);
    /// ```
    #[inline]
    #[stable(feature = "cell_get_mut", since = "1.11.0")]
    #[rustc_const_stable(feature = "const_cell", since = "1.88.0")]
    pub const fn get_mut(&mut self) -> &mut T {
        self.value.get_mut()
    }

    /// 从一个 `&mut T` 返回一个 `&Cell<T>`
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// let slice: &mut [i32] = &mut [1, 2, 3];
    /// let cell_slice: &Cell<[i32]> = Cell::from_mut(slice);
    /// let slice_cell: &[Cell<i32>] = cell_slice.as_slice_of_cells();
    ///
    /// assert_eq!(slice_cell.len(), 3);
    /// ```
    #[inline]
    #[stable(feature = "as_cell", since = "1.37.0")]
    #[rustc_const_stable(feature = "const_cell", since = "1.88.0")]
    pub const fn from_mut(t: &mut T) -> &Cell<T> {
        // SAFETY: `&mut` ensures unique access.
        unsafe { &*(t as *mut T as *const Cell<T>) }
    }
}

impl<T: Default> Cell<T> {
    /// 取走单元里的值，并在原来的位置留下 `Default::default()`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// let c = Cell::new(5);
    /// let five = c.take();
    ///
    /// assert_eq!(five, 5);
    /// assert_eq!(c.into_inner(), 0);
    /// ```
    #[stable(feature = "move_cell", since = "1.17.0")]
    #[rustc_const_unstable(feature = "const_cell_traits", issue = "147787")]
    pub const fn take(&self) -> T
    where
        T: [const] Default,
    {
        self.replace(Default::default())
    }
}

#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: CoerceUnsized<U>, U> CoerceUnsized<Cell<U>> for Cell<T> {}

// Allow types that wrap `Cell` to also implement `DispatchFromDyn`
// and become dyn-compatible method receivers.
// Note that currently `Cell` itself cannot be a method receiver
// because it does not implement Deref.
// In other words:
// `self: Cell<&Self>` won't work
// `self: CellWrapper<Self>` becomes possible
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<T: DispatchFromDyn<U>, U> DispatchFromDyn<Cell<U>> for Cell<T> {}

#[stable(feature = "more_conversion_trait_impls", since = "1.95.0")]
impl<T, const N: usize> AsRef<[Cell<T>; N]> for Cell<[T; N]> {
    #[inline]
    fn as_ref(&self) -> &[Cell<T>; N] {
        self.as_array_of_cells()
    }
}

#[stable(feature = "more_conversion_trait_impls", since = "1.95.0")]
impl<T, const N: usize> AsRef<[Cell<T>]> for Cell<[T; N]> {
    #[inline]
    fn as_ref(&self) -> &[Cell<T>] {
        self.as_array_of_cells()
    }
}

#[stable(feature = "more_conversion_trait_impls", since = "1.95.0")]
impl<T> AsRef<[Cell<T>]> for Cell<[T]> {
    #[inline]
    fn as_ref(&self) -> &[Cell<T>] {
        self.as_slice_of_cells()
    }
}

impl<T> Cell<[T]> {
    /// 从一个 `&Cell<[T]>` 返回一个 `&[Cell<T>]`
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// let slice: &mut [i32] = &mut [1, 2, 3];
    /// let cell_slice: &Cell<[i32]> = Cell::from_mut(slice);
    /// let slice_cell: &[Cell<i32>] = cell_slice.as_slice_of_cells();
    ///
    /// assert_eq!(slice_cell.len(), 3);
    /// ```
    #[stable(feature = "as_cell", since = "1.37.0")]
    #[rustc_const_stable(feature = "const_cell", since = "1.88.0")]
    pub const fn as_slice_of_cells(&self) -> &[Cell<T>] {
        // SAFETY: `Cell<T>` has the same memory layout as `T`.
        unsafe { &*(self as *const Cell<[T]> as *const [Cell<T>]) }
    }
}

impl<T, const N: usize> Cell<[T; N]> {
    /// 从一个 `&Cell<[T; N]>` 返回一个 `&[Cell<T>; N]`
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// let mut array: [i32; 3] = [1, 2, 3];
    /// let cell_array: &Cell<[i32; 3]> = Cell::from_mut(&mut array);
    /// let array_cell: &[Cell<i32>; 3] = cell_array.as_array_of_cells();
    /// ```
    #[stable(feature = "as_array_of_cells", since = "1.91.0")]
    #[rustc_const_stable(feature = "as_array_of_cells", since = "1.91.0")]
    pub const fn as_array_of_cells(&self) -> &[Cell<T>; N] {
        // SAFETY: `Cell<T>` has the same memory layout as `T`.
        unsafe { &*(self as *const Cell<[T; N]> as *const [Cell<T>; N]) }
    }
}

/// 对哪些类型来说，克隆 `Cell<Self>` 是健全的（健全指不会破坏 Rust 的安全保证）。
///
/// # <a id="safety"></a>安全要求
///
/// 为某个类型实现这个 trait 是健全的，当且仅当下面这段代码对 T =
/// 该类型的情形也是健全的。
///
/// ```
/// #![feature(cell_get_cloned)]
/// # use std::cell::{CloneFromCell, Cell};
/// fn clone_from_cell<T: CloneFromCell>(cell: &Cell<T>) -> T {
///     unsafe { T::clone(&*cell.as_ptr()) }
/// }
/// ```
///
/// 重要的是，你不能随便给任意的 `Copy` 类型实现 `CloneFromCell`，例如
/// 下面的写法是不健全的（不再保证内存安全）：
///
/// ```rust
/// # use std::cell::Cell;
///
/// #[derive(Copy, Debug)]
/// pub struct Bad<'a>(Option<&'a Cell<Bad<'a>>>, u8);
///
/// impl Clone for Bad<'_> {
///     fn clone(&self) -> Self {
///         let a: &u8 = &self.1;
///         // when self.0 points to self, we write to self.1 while we have a live `&u8` pointing to
///         // it -- this is UB
///         self.0.unwrap().set(Self(None, 1));
///         dbg!((a, self));
///         Self(None, 0)
///     }
/// }
///
/// // this is not sound
/// // unsafe impl CloneFromCell for Bad<'_> {}
/// ```
#[unstable(feature = "cell_get_cloned", issue = "145329")]
// Allow potential overlapping implementations in user code
#[marker]
pub unsafe trait CloneFromCell: Clone {}

// `CloneFromCell` can be implemented for types that don't have indirection and which don't access
// `Cell`s in their `Clone` implementation. A commonly-used subset is covered here.
#[unstable(feature = "cell_get_cloned", issue = "145329")]
unsafe impl<T: CloneFromCell, const N: usize> CloneFromCell for [T; N] {}
#[unstable(feature = "cell_get_cloned", issue = "145329")]
unsafe impl<T: CloneFromCell> CloneFromCell for Option<T> {}
#[unstable(feature = "cell_get_cloned", issue = "145329")]
unsafe impl<T: CloneFromCell, E: CloneFromCell> CloneFromCell for Result<T, E> {}
#[unstable(feature = "cell_get_cloned", issue = "145329")]
unsafe impl<T: ?Sized> CloneFromCell for PhantomData<T> {}
#[unstable(feature = "cell_get_cloned", issue = "145329")]
unsafe impl<T: CloneFromCell> CloneFromCell for ManuallyDrop<T> {}
#[unstable(feature = "cell_get_cloned", issue = "145329")]
unsafe impl<T: CloneFromCell> CloneFromCell for ops::Range<T> {}
#[unstable(feature = "cell_get_cloned", issue = "145329")]
unsafe impl<T: CloneFromCell> CloneFromCell for range::Range<T> {}

#[unstable(feature = "cell_get_cloned", issue = "145329")]
impl<T: CloneFromCell> Cell<T> {
    /// 获取这个 `Cell` 的一个克隆（复制出来的新值），里面放的是原值的一份副本。
    ///
    /// 这样，像 `Rc` 这种克隆（复制）开销很小的 `Clone` 类型，就可以放进 `Cell` 里，对外提供
    /// 开销更小的 `clone()` 方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(cell_get_cloned)]
    ///
    /// use core::cell::Cell;
    /// use std::rc::Rc;
    ///
    /// let rc = Rc::new(1usize);
    /// let c1 = Cell::new(rc);
    /// let c2 = c1.get_cloned();
    /// assert_eq!(*c2.into_inner(), 1);
    /// ```
    pub fn get_cloned(&self) -> Self {
        // SAFETY: T is CloneFromCell, which guarantees that this is sound.
        Cell::new(T::clone(unsafe { &*self.as_ptr() }))
    }
}

/// 一个可变的内存位置，它的借用规则（使用引用时必须遵守的安全规定）会在程序运行时检查
///
/// 更多信息见[模块级文档](self)。
#[rustc_diagnostic_item = "RefCell"]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct RefCell<#[rustc_assert_variance(invariant)] T: ?Sized> {
    borrow: Cell<BorrowCounter>,
    // Stores the location of the earliest currently active borrow.
    // This gets updated whenever we go from having zero borrows
    // to having a single borrow. When a borrow occurs, this gets included
    // in the generated `BorrowError`/`BorrowMutError`
    #[cfg(feature = "debug_refcell")]
    borrowed_at: Cell<Option<&'static crate::panic::Location<'static>>>,
    value: UnsafeCell<T>,
}

/// [`RefCell::try_borrow`] 返回的一种错误。
#[stable(feature = "try_borrow", since = "1.13.0")]
#[non_exhaustive]
#[derive(Debug)]
pub struct BorrowError {
    #[cfg(feature = "debug_refcell")]
    location: &'static crate::panic::Location<'static>,
}

#[stable(feature = "try_borrow", since = "1.13.0")]
impl Display for BorrowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        #[cfg(feature = "debug_refcell")]
        let res = write!(
            f,
            "RefCell already mutably borrowed; a previous borrow was at {}",
            self.location
        );

        #[cfg(not(feature = "debug_refcell"))]
        let res = Display::fmt("RefCell already mutably borrowed", f);

        res
    }
}

/// [`RefCell::try_borrow_mut`] 返回的一种错误。
#[stable(feature = "try_borrow", since = "1.13.0")]
#[non_exhaustive]
#[derive(Debug)]
pub struct BorrowMutError {
    #[cfg(feature = "debug_refcell")]
    location: &'static crate::panic::Location<'static>,
}

#[stable(feature = "try_borrow", since = "1.13.0")]
impl Display for BorrowMutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        #[cfg(feature = "debug_refcell")]
        let res = write!(f, "RefCell already borrowed; a previous borrow was at {}", self.location);

        #[cfg(not(feature = "debug_refcell"))]
        let res = Display::fmt("RefCell already borrowed", f);

        res
    }
}

// This ensures the panicking code is outlined from `borrow_mut` for `RefCell`.
#[cfg_attr(not(panic = "immediate-abort"), inline(never))]
#[track_caller]
#[cold]
const fn panic_already_borrowed(err: BorrowMutError) -> ! {
    const_panic!(
        "RefCell already borrowed",
        "{err}",
        err: BorrowMutError = err,
    )
}

// This ensures the panicking code is outlined from `borrow` for `RefCell`.
#[cfg_attr(not(panic = "immediate-abort"), inline(never))]
#[track_caller]
#[cold]
const fn panic_already_mutably_borrowed(err: BorrowError) -> ! {
    const_panic!(
        "RefCell already mutably borrowed",
        "{err}",
        err: BorrowError = err,
    )
}

// Positive values represent the number of `Ref` active. Negative values
// represent the number of `RefMut` active. Multiple `RefMut`s can only be
// active at a time if they refer to distinct, nonoverlapping components of a
// `RefCell` (e.g., different ranges of a slice).
//
// `Ref` and `RefMut` are both two words in size, and so there will likely never
// be enough `Ref`s or `RefMut`s in existence to overflow half of the `usize`
// range. Thus, a `BorrowCounter` will probably never overflow or underflow.
// However, this is not a guarantee, as a pathological program could repeatedly
// create and then mem::forget `Ref`s or `RefMut`s. Thus, all code must
// explicitly check for overflow and underflow in order to avoid unsafety, or at
// least behave correctly in the event that overflow or underflow happens (e.g.,
// see BorrowRef::new).
type BorrowCounter = isize;
const UNUSED: BorrowCounter = 0;

#[inline(always)]
const fn is_writing(x: BorrowCounter) -> bool {
    x < UNUSED
}

#[inline(always)]
const fn is_reading(x: BorrowCounter) -> bool {
    x > UNUSED
}

impl<T> RefCell<T> {
    /// 创建一个新的 `RefCell`，里面放入 `value`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// let c = RefCell::new(5);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_refcell_new", since = "1.24.0")]
    #[inline]
    pub const fn new(value: T) -> RefCell<T> {
        RefCell {
            value: UnsafeCell::new(value),
            borrow: Cell::new(UNUSED),
            #[cfg(feature = "debug_refcell")]
            borrowed_at: Cell::new(None),
        }
    }

    /// 消耗这个 `RefCell`（用完后就不能再使用它），并返回它里面的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// let c = RefCell::new(5);
    ///
    /// let five = c.into_inner();
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_cell_into_inner", since = "1.83.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    #[inline]
    pub const fn into_inner(self) -> T {
        // Since this function takes `self` (the `RefCell`) by value, the
        // compiler statically verifies that it is not currently borrowed.
        self.value.into_inner()
    }

    /// 用一个新值替换里面原来的值，并返回旧值，
    /// 并且不会把其中任何一个值取消初始化（作废）。
    ///
    /// 这个函数对应于 [`std::mem::replace`](crate::mem::replace)。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值当前正被借用，就会 panic（程序因出错而中断）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    /// let cell = RefCell::new(5);
    /// let old_value = cell.replace(6);
    /// assert_eq!(old_value, 5);
    /// assert_eq!(cell, RefCell::new(6));
    /// ```
    #[inline]
    #[stable(feature = "refcell_replace", since = "1.24.0")]
    #[track_caller]
    #[rustc_confusables("swap")]
    #[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
    #[lint::should_not_be_called_on_const_items]
    pub const fn replace(&self, t: T) -> T {
        mem::replace(&mut self.borrow_mut(), t)
    }

    /// 用 `f` 算出的新值替换里面原来的值，并返回
    /// 旧值，而且不会把其中任何一个值取消初始化。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值当前正被借用，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    /// let cell = RefCell::new(5);
    /// let old_value = cell.replace_with(|&mut old| old + 1);
    /// assert_eq!(old_value, 5);
    /// assert_eq!(cell, RefCell::new(6));
    /// ```
    #[inline]
    #[stable(feature = "refcell_replace_swap", since = "1.35.0")]
    #[track_caller]
    #[lint::should_not_be_called_on_const_items]
    pub fn replace_with<F: FnOnce(&mut T) -> T>(&self, f: F) -> T {
        let mut_borrow = &mut *self.borrow_mut();
        let replacement = f(mut_borrow);
        mem::replace(mut_borrow, replacement)
    }

    /// 把 `self` 里面的值和 `other` 里面的值互换，
    /// 而且不会把其中任何一个值取消初始化。
    ///
    /// 这个函数对应于 [`std::mem::swap`](crate::mem::swap)。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个 `RefCell` 中任意一个的值当前正被借用，就会 panic；
    /// 如果 `self` 和 `other` 指向同一个 `RefCell`，也会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    /// let c = RefCell::new(5);
    /// let d = RefCell::new(6);
    /// c.swap(&d);
    /// assert_eq!(c, RefCell::new(6));
    /// assert_eq!(d, RefCell::new(5));
    /// ```
    #[inline]
    #[stable(feature = "refcell_swap", since = "1.24.0")]
    #[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
    #[lint::should_not_be_called_on_const_items]
    pub const fn swap(&self, other: &Self) {
        mem::swap(&mut *self.borrow_mut(), &mut *other.borrow_mut())
    }
}

impl<T: ?Sized> RefCell<T> {
    /// 不可变借用（只读访问）里面的值。
    ///
    /// 这次借用会一直持续到返回的 `Ref` 离开作用域（它有效的代码范围）。可以同时
    /// 进行多次不可变借用。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值当前正被可变借用（可读写访问），就会 panic。想要不会 panic 的版本，请用
    /// [`try_borrow`](#method.try_borrow)。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// let c = RefCell::new(5);
    ///
    /// let borrowed_five = c.borrow();
    /// let borrowed_five2 = c.borrow();
    /// ```
    ///
    /// 会引发 panic 的例子：
    ///
    /// ```should_panic
    /// use std::cell::RefCell;
    ///
    /// let c = RefCell::new(5);
    ///
    /// let m = c.borrow_mut();
    /// let b = c.borrow(); // this causes a panic
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    #[track_caller]
    #[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
    #[lint::should_not_be_called_on_const_items]
    pub const fn borrow(&self) -> Ref<'_, T> {
        match self.try_borrow() {
            Ok(b) => b,
            Err(err) => panic_already_mutably_borrowed(err),
        }
    }

    /// 不可变借用里面的值；如果这个值当前正被可变
    /// 借用，就返回一个错误。
    ///
    /// 这次借用会一直持续到返回的 `Ref` 离开作用域。可以同时
    /// 进行多次不可变借用。
    ///
    /// 这是 [`borrow`](#method.borrow) 的不会 panic 的版本。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// let c = RefCell::new(5);
    ///
    /// {
    ///     let m = c.borrow_mut();
    ///     assert!(c.try_borrow().is_err());
    /// }
    ///
    /// {
    ///     let m = c.borrow();
    ///     assert!(c.try_borrow().is_ok());
    /// }
    /// ```
    #[stable(feature = "try_borrow", since = "1.13.0")]
    #[inline]
    #[cfg_attr(feature = "debug_refcell", track_caller)]
    #[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
    #[lint::should_not_be_called_on_const_items]
    pub const fn try_borrow(&self) -> Result<Ref<'_, T>, BorrowError> {
        match BorrowRef::new(&self.borrow) {
            Some(b) => {
                #[cfg(feature = "debug_refcell")]
                {
                    // `borrowed_at` is always the *first* active borrow
                    if b.borrow.get() == 1 {
                        self.borrowed_at.replace(Some(crate::panic::Location::caller()));
                    }
                }

                // SAFETY: `BorrowRef` ensures that there is only immutable access
                // to the value while borrowed.
                let value = unsafe { NonNull::new_unchecked(self.value.get()) };
                Ok(Ref { value, borrow: b })
            }
            None => Err(BorrowError {
                // If a borrow occurred, then we must already have an outstanding borrow,
                // so `borrowed_at` will be `Some`
                #[cfg(feature = "debug_refcell")]
                location: self.borrowed_at.get().unwrap(),
            }),
        }
    }

    /// 可变借用里面的值。
    ///
    /// 这次借用会一直持续到返回的 `RefMut` 或者由它派生出来的所有 `RefMut`
    /// 都离开作用域。在这次借用还有效期间，
    /// 不能再借用这个值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值当前正被借用，就会 panic。想要不会 panic 的版本，请用
    /// [`try_borrow_mut`](#method.try_borrow_mut)。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// let c = RefCell::new("hello".to_owned());
    ///
    /// *c.borrow_mut() = "bonjour".to_owned();
    ///
    /// assert_eq!(&*c.borrow(), "bonjour");
    /// ```
    ///
    /// 会引发 panic 的例子：
    ///
    /// ```should_panic
    /// use std::cell::RefCell;
    ///
    /// let c = RefCell::new(5);
    /// let m = c.borrow();
    ///
    /// let b = c.borrow_mut(); // this causes a panic
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    #[track_caller]
    #[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
    #[lint::should_not_be_called_on_const_items]
    pub const fn borrow_mut(&self) -> RefMut<'_, T> {
        match self.try_borrow_mut() {
            Ok(b) => b,
            Err(err) => panic_already_borrowed(err),
        }
    }

    /// 可变借用里面的值；如果这个值当前正被借用，就返回一个错误。
    ///
    /// 这次借用会一直持续到返回的 `RefMut` 或者由它派生出来的所有 `RefMut`
    /// 都离开作用域。在这次借用还有效期间，
    /// 不能再借用这个值。
    ///
    /// 这是 [`borrow_mut`](#method.borrow_mut) 的不会 panic 的版本。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// let c = RefCell::new(5);
    ///
    /// {
    ///     let m = c.borrow();
    ///     assert!(c.try_borrow_mut().is_err());
    /// }
    ///
    /// assert!(c.try_borrow_mut().is_ok());
    /// ```
    #[stable(feature = "try_borrow", since = "1.13.0")]
    #[inline]
    #[cfg_attr(feature = "debug_refcell", track_caller)]
    #[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
    #[lint::should_not_be_called_on_const_items]
    pub const fn try_borrow_mut(&self) -> Result<RefMut<'_, T>, BorrowMutError> {
        match BorrowRefMut::new(&self.borrow) {
            Some(b) => {
                #[cfg(feature = "debug_refcell")]
                {
                    self.borrowed_at.replace(Some(crate::panic::Location::caller()));
                }

                // SAFETY: `BorrowRefMut` guarantees unique access.
                let value = unsafe { NonNull::new_unchecked(self.value.get()) };
                Ok(RefMut { value, borrow: b, marker: PhantomData })
            }
            None => Err(BorrowMutError {
                // If a borrow occurred, then we must already have an outstanding borrow,
                // so `borrowed_at` will be `Some`
                #[cfg(feature = "debug_refcell")]
                location: self.borrowed_at.get().unwrap(),
            }),
        }
    }

    /// 返回一个指向这个单元中内部数据的裸指针（不受普通引用规则检查的指针）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// let c = RefCell::new(5);
    ///
    /// let ptr = c.as_ptr();
    /// ```
    #[inline]
    #[stable(feature = "cell_as_ptr", since = "1.12.0")]
    #[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
    #[lint::as_ptr]
    #[lint::never_returns_null_ptr]
    pub const fn as_ptr(&self) -> *mut T {
        self.value.get()
    }

    /// 返回指向内部数据的可变引用（可读写的引用）。
    ///
    /// 由于这个方法会以可变方式借用 `RefCell`，编译器在编译时就能保证
    /// 此时不存在任何对内部数据的借用。所以，那些运行时的动态检查在这里就用不着了；
    /// 这些检查本来是 [`borrow_mut`] 和 `RefCell` 的大多数其他方法都要做的。
    /// 注意，如果之前有借用被泄漏（借了以后一直不归还），这个方法不会重置借用状态，
    /// 例如用 [`Ref`] 或 [`RefMut`] 的 [`forget()`] 造成的泄漏。如果需要重置，
    /// 可以考虑使用不稳定的 [`undo_leak`] 方法。
    ///
    /// 只有在 `RefCell` 能被可变借用时，才能调用这个方法，
    /// 而一般来说，只有刚创建 `RefCell` 之后的那段时间才满足这个条件。
    /// 在这种情况下，跳过前面说的动态借用检查，
    /// 可能会让代码写起来更顺手，运行时的性能也更好。
    ///
    /// 在大多数使用 `RefCell` 的场合，它都无法被可变借用。
    /// 这时要可变地访问内部数据，请用 [`borrow_mut`]。
    ///
    /// [`borrow_mut`]: RefCell::borrow_mut()
    /// [`forget()`]: mem::forget
    /// [`undo_leak`]: RefCell::undo_leak()
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// let mut c = RefCell::new(5);
    /// *c.get_mut() += 1;
    ///
    /// assert_eq!(c, RefCell::new(6));
    /// ```
    #[inline]
    #[stable(feature = "cell_get_mut", since = "1.11.0")]
    #[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
    pub const fn get_mut(&mut self) -> &mut T {
        self.value.get_mut()
    }

    /// 撤销泄漏的守卫（管理借用的值）对 `RefCell` 借用状态的影响。
    ///
    /// 这个调用和 [`get_mut`] 类似，但用途更专门。它会可变借用 `RefCell`，以确保
    /// 当前不存在任何借用，然后重置用于记录共享借用的状态。如果有些
    /// `Ref` 或 `RefMut` 借用被泄漏了，这个操作就派得上用场。
    ///
    /// [`get_mut`]: RefCell::get_mut()
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(cell_leak)]
    /// use std::cell::RefCell;
    ///
    /// let mut c = RefCell::new(0);
    /// std::mem::forget(c.borrow_mut());
    ///
    /// assert!(c.try_borrow().is_err());
    /// c.undo_leak();
    /// assert!(c.try_borrow().is_ok());
    /// ```
    #[unstable(feature = "cell_leak", issue = "69099")]
    #[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
    pub const fn undo_leak(&mut self) -> &mut T {
        *self.borrow.get_mut() = UNUSED;
        self.get_mut()
    }

    /// 不可变借用里面的值；如果这个值当前
    /// 正被可变借用，就返回一个错误。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 和 `RefCell::borrow` 不同，这个方法是不安全的，因为它不会
    /// 返回 `Ref`，因此不会改动借用标志（记录当前借用情况的标记）。如果在这个方法返回的引用
    /// 仍然有效时去可变借用这个 `RefCell`，
    /// 就是未定义行为（Rust 不保证会发生什么）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// let c = RefCell::new(5);
    ///
    /// {
    ///     let m = c.borrow_mut();
    ///     assert!(unsafe { c.try_borrow_unguarded() }.is_err());
    /// }
    ///
    /// {
    ///     let m = c.borrow();
    ///     assert!(unsafe { c.try_borrow_unguarded() }.is_ok());
    /// }
    /// ```
    #[stable(feature = "borrow_state", since = "1.37.0")]
    #[inline]
    #[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
    pub const unsafe fn try_borrow_unguarded(&self) -> Result<&T, BorrowError> {
        if !is_writing(self.borrow.get()) {
            // SAFETY: We check that nobody is actively writing now, but it is
            // the caller's responsibility to ensure that nobody writes until
            // the returned reference is no longer in use.
            // Also, `self.value.get()` refers to the value owned by `self`
            // and is thus guaranteed to be valid for the lifetime of `self`.
            Ok(unsafe { &*self.value.get() })
        } else {
            Err(BorrowError {
                // If a borrow occurred, then we must already have an outstanding borrow,
                // so `borrowed_at` will be `Some`
                #[cfg(feature = "debug_refcell")]
                location: self.borrowed_at.get().unwrap(),
            })
        }
    }
}

impl<T: Default> RefCell<T> {
    /// 取走里面的值，并在原来的位置留下 `Default::default()`（该类型的默认值）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值当前正被借用，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// let c = RefCell::new(5);
    /// let five = c.take();
    ///
    /// assert_eq!(five, 5);
    /// assert_eq!(c.into_inner(), 0);
    /// ```
    #[stable(feature = "refcell_take", since = "1.50.0")]
    pub fn take(&self) -> T {
        self.replace(Default::default())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: ?Sized> Send for RefCell<T> where T: Send {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> !Sync for RefCell<T> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Clone> Clone for RefCell<T> {
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值当前正被可变借用，就会 panic。
    #[inline]
    #[track_caller]
    fn clone(&self) -> RefCell<T> {
        RefCell::new(self.borrow().clone())
    }

    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `source` 当前正被可变借用，就会 panic。
    #[inline]
    #[track_caller]
    fn clone_from(&mut self, source: &Self) {
        self.get_mut().clone_from(&source.borrow())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<T: [const] Default> Default for RefCell<T> {
    /// 创建一个 `RefCell<T>`，里面放入 T 由 `Default` 提供的默认值。
    #[inline]
    fn default() -> RefCell<T> {
        RefCell::new(Default::default())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + PartialEq> PartialEq for RefCell<T> {
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个 `RefCell` 中任意一个的值当前正被可变借用，就会 panic。
    #[inline]
    fn eq(&self, other: &RefCell<T>) -> bool {
        *self.borrow() == *other.borrow()
    }
}

#[stable(feature = "cell_eq", since = "1.2.0")]
impl<T: ?Sized + Eq> Eq for RefCell<T> {}

#[stable(feature = "cell_ord", since = "1.10.0")]
impl<T: ?Sized + PartialOrd> PartialOrd for RefCell<T> {
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个 `RefCell` 中任意一个的值当前正被可变借用，就会 panic。
    #[inline]
    fn partial_cmp(&self, other: &RefCell<T>) -> Option<Ordering> {
        self.borrow().partial_cmp(&*other.borrow())
    }

    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个 `RefCell` 中任意一个的值当前正被可变借用，就会 panic。
    #[inline]
    fn lt(&self, other: &RefCell<T>) -> bool {
        *self.borrow() < *other.borrow()
    }

    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个 `RefCell` 中任意一个的值当前正被可变借用，就会 panic。
    #[inline]
    fn le(&self, other: &RefCell<T>) -> bool {
        *self.borrow() <= *other.borrow()
    }

    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个 `RefCell` 中任意一个的值当前正被可变借用，就会 panic。
    #[inline]
    fn gt(&self, other: &RefCell<T>) -> bool {
        *self.borrow() > *other.borrow()
    }

    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个 `RefCell` 中任意一个的值当前正被可变借用，就会 panic。
    #[inline]
    fn ge(&self, other: &RefCell<T>) -> bool {
        *self.borrow() >= *other.borrow()
    }
}

#[stable(feature = "cell_ord", since = "1.10.0")]
impl<T: ?Sized + Ord> Ord for RefCell<T> {
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个 `RefCell` 中任意一个的值当前正被可变借用，就会 panic。
    #[inline]
    fn cmp(&self, other: &RefCell<T>) -> Ordering {
        self.borrow().cmp(&*other.borrow())
    }
}

#[stable(feature = "cell_from", since = "1.12.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<T> for RefCell<T> {
    /// 创建一个新的 `RefCell<T>`，里面放入给定的值。
    fn from(t: T) -> RefCell<T> {
        RefCell::new(t)
    }
}

#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: CoerceUnsized<U>, U> CoerceUnsized<RefCell<U>> for RefCell<T> {}

struct BorrowRef<'b> {
    borrow: &'b Cell<BorrowCounter>,
}

impl<'b> BorrowRef<'b> {
    #[inline]
    const fn new(borrow: &'b Cell<BorrowCounter>) -> Option<BorrowRef<'b>> {
        let b = borrow.get().wrapping_add(1);
        if !is_reading(b) {
            // Incrementing borrow can result in a non-reading value (<= 0) in these cases:
            // 1. It was < 0, i.e. there are writing borrows, so we can't allow a read borrow
            //    due to Rust's reference aliasing rules
            // 2. It was isize::MAX (the max amount of reading borrows) and it overflowed
            //    into isize::MIN (the max amount of writing borrows) so we can't allow
            //    an additional read borrow because isize can't represent so many read borrows
            //    (this can only happen if you mem::forget more than a small constant amount of
            //    `Ref`s, which is not good practice)
            None
        } else {
            // Incrementing borrow can result in a reading value (> 0) in these cases:
            // 1. It was = 0, i.e. it wasn't borrowed, and we are taking the first read borrow
            // 2. It was > 0 and < isize::MAX, i.e. there were read borrows, and isize
            //    is large enough to represent having one more read borrow
            borrow.replace(b);
            Some(BorrowRef { borrow })
        }
    }
}

#[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
const impl Drop for BorrowRef<'_> {
    #[inline]
    fn drop(&mut self) {
        let borrow = self.borrow.get();
        debug_assert!(is_reading(borrow));
        self.borrow.replace(borrow - 1);
    }
}

#[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
const impl Clone for BorrowRef<'_> {
    #[inline]
    fn clone(&self) -> Self {
        // Since this Ref exists, we know the borrow flag
        // is a reading borrow.
        let borrow = self.borrow.get();
        debug_assert!(is_reading(borrow));
        // Prevent the borrow counter from overflowing into
        // a writing borrow.
        assert!(borrow != BorrowCounter::MAX);
        self.borrow.replace(borrow + 1);
        BorrowRef { borrow: self.borrow }
    }
}

/// 用来包住一个借来的引用，这个引用指向 `RefCell` 单元里的值。
/// 这是一个包装类型，用来包住从 `RefCell<T>` 不可变借用（借来只读）的值。
///
/// 更多信息见[模块级文档](self)。
#[stable(feature = "rust1", since = "1.0.0")]
#[must_not_suspend = "holding a Ref across suspend points can cause BorrowErrors"]
#[rustc_diagnostic_item = "RefCellRef"]
pub struct Ref<'b, T: ?Sized + 'b> {
    // NB: we use a pointer instead of `&'b T` to avoid `noalias` violations, because a
    // `Ref` argument doesn't hold immutability for its whole scope, only until it drops.
    // `NonNull` is also covariant over `T`, just like we would have with `&T`.
    value: NonNull<T>,
    borrow: BorrowRef<'b>,
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: ?Sized> Deref for Ref<'_, T> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &T {
        // SAFETY: the value is accessible as long as we hold our borrow.
        unsafe { self.value.as_ref() }
    }
}

#[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl<T: ?Sized> DerefPure for Ref<'_, T> {}

impl<'b, T: ?Sized> Ref<'b, T> {
    /// 复制一个 `Ref`。
    ///
    /// 此时 `RefCell` 已处于不可变借用（只读访问）状态，所以这个操作不会失败。
    ///
    /// 这是关联函数（通过类型名调用的函数），
    /// 要写成 `Ref::clone(...)`。如果为它实现 `Clone`，或者把它做成方法，
    /// 就会干扰一种很常见的写法：用 `r.borrow().clone()` 来克隆（复制出一份）
    /// `RefCell` 里面的内容。
    #[stable(feature = "cell_extras", since = "1.15.0")]
    #[must_use]
    #[inline]
    #[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
    pub const fn clone(orig: &Ref<'b, T>) -> Ref<'b, T> {
        Ref { value: orig.value, borrow: orig.borrow.clone() }
    }

    /// 为所借数据的一部分创建新的 `Ref`。
    ///
    /// 此时 `RefCell` 已处于不可变借用状态，所以这个操作不会失败。
    ///
    /// 这是关联函数（通过类型名调用的函数），要写成 `Ref::map(...)`。
    /// 如果把它做成方法，就会和那些通过
    /// `Deref`（解引用）使用 `RefCell` 内部数据时可以调用的同名方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::{RefCell, Ref};
    ///
    /// let c = RefCell::new((5, 'b'));
    /// let b1: Ref<'_, (u32, char)> = c.borrow();
    /// let b2: Ref<'_, u32> = Ref::map(b1, |t| &t.0);
    /// assert_eq!(*b2, 5)
    /// ```
    #[stable(feature = "cell_map", since = "1.8.0")]
    #[inline]
    pub fn map<U: ?Sized, F>(orig: Ref<'b, T>, f: F) -> Ref<'b, U>
    where
        F: FnOnce(&T) -> &U,
    {
        Ref { value: NonNull::from(f(&*orig)), borrow: orig.borrow }
    }

    /// 为所借数据中可能存在的一部分创建新的 `Ref`。
    /// 如果闭包（可以用到外部变量的函数）返回空值，就用 `Err(..)` 交还原来的守卫（管理这次借用的值）。这里的空值是
    /// `None`。
    ///
    /// 此时 `RefCell` 已处于不可变借用状态，所以这个操作不会失败。
    ///
    /// 这是关联函数（通过类型名调用的函数），
    /// 要写成 `Ref::filter_map(...)`。如果把它做成方法，就会和那些通过
    /// `Deref`（解引用）使用 `RefCell` 内部数据时可以调用的同名方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::{RefCell, Ref};
    ///
    /// let c = RefCell::new(vec![1, 2, 3]);
    /// let b1: Ref<'_, Vec<u32>> = c.borrow();
    /// let b2: Result<Ref<'_, u32>, _> = Ref::filter_map(b1, |v| v.get(1));
    /// assert_eq!(*b2.unwrap(), 2);
    /// ```
    #[stable(feature = "cell_filter_map", since = "1.63.0")]
    #[inline]
    pub fn filter_map<U: ?Sized, F>(orig: Ref<'b, T>, f: F) -> Result<Ref<'b, U>, Self>
    where
        F: FnOnce(&T) -> Option<&U>,
    {
        match f(&*orig) {
            Some(value) => Ok(Ref { value: NonNull::from(value), borrow: orig.borrow }),
            None => Err(orig),
        }
    }

    /// 尝试为所借数据的一部分创建新的 `Ref`。
    /// 如果失败，会交还原来的守卫（管理这次借用的值），并附上
    /// 闭包（可以用到外部变量的函数）返回的错误。
    ///
    /// 此时 `RefCell` 已处于不可变借用状态，所以这个操作不会失败。
    ///
    /// 这是关联函数（通过类型名调用的函数），
    /// 要写成 `Ref::try_map(...)`。如果把它做成方法，就会和那些通过
    /// `Deref`（解引用）使用 `RefCell` 内部数据时可以调用的同名方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(refcell_try_map)]
    /// use std::cell::{RefCell, Ref};
    /// use std::str::{from_utf8, Utf8Error};
    ///
    /// let c = RefCell::new(vec![0xF0, 0x9F, 0xA6 ,0x80]);
    /// let b1: Ref<'_, Vec<u8>> = c.borrow();
    /// let b2: Result<Ref<'_, str>, _> = Ref::try_map(b1, |v| from_utf8(v));
    /// assert_eq!(&*b2.unwrap(), "🦀");
    ///
    /// let c = RefCell::new(vec![0xF0, 0x9F, 0xA6]);
    /// let b1: Ref<'_, Vec<u8>> = c.borrow();
    /// let b2: Result<_, (Ref<'_, Vec<u8>>, Utf8Error)> = Ref::try_map(b1, |v| from_utf8(v));
    /// let (b3, e) = b2.unwrap_err();
    /// assert_eq!(*b3, vec![0xF0, 0x9F, 0xA6]);
    /// assert_eq!(e.valid_up_to(), 0);
    /// ```
    #[unstable(feature = "refcell_try_map", issue = "143801")]
    #[inline]
    pub fn try_map<U: ?Sized, E>(
        orig: Ref<'b, T>,
        f: impl FnOnce(&T) -> Result<&U, E>,
    ) -> Result<Ref<'b, U>, (Self, E)> {
        match f(&*orig) {
            Ok(value) => Ok(Ref { value: NonNull::from(value), borrow: orig.borrow }),
            Err(e) => Err((orig, e)),
        }
    }

    /// 把 `Ref` 拆成多个 `Ref`，让它们分别指向
    /// 所借数据的不同部分。
    ///
    /// 此时 `RefCell` 已处于不可变借用（只读访问）状态，所以这个操作不会失败。
    ///
    /// 这是关联函数（通过类型名调用的函数），
    /// 要写成 `Ref::map_split(...)`。如果把它做成方法，
    /// 就会和通过 `Deref`（解引用）调用 `RefCell` 内部数据的同名方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::{Ref, RefCell};
    ///
    /// let cell = RefCell::new([1, 2, 3, 4]);
    /// let borrow = cell.borrow();
    /// let (begin, end) = Ref::map_split(borrow, |slice| slice.split_at(2));
    /// assert_eq!(*begin, [1, 2]);
    /// assert_eq!(*end, [3, 4]);
    /// ```
    #[stable(feature = "refcell_map_split", since = "1.35.0")]
    #[inline]
    pub fn map_split<U: ?Sized, V: ?Sized, F>(orig: Ref<'b, T>, f: F) -> (Ref<'b, U>, Ref<'b, V>)
    where
        F: FnOnce(&T) -> (&U, &V),
    {
        let (a, b) = f(&*orig);
        let borrow = orig.borrow.clone();
        (
            Ref { value: NonNull::from(a), borrow },
            Ref { value: NonNull::from(b), borrow: orig.borrow },
        )
    }

    /// 将自身转换成指向原数据的引用。
    ///
    /// 此后再也不能对原来的 `RefCell` 进行可变借用，并且它会
    /// 始终显示为已被不可变借用。最好把泄漏的引用数限制在一个固定上限内。
    /// 仍可再次不可变借用 `RefCell`，
    /// 前提是累计泄漏的次数不多。
    ///
    /// 这是关联函数（通过类型名调用的函数），
    /// 要写成 `Ref::leak(...)`。如果把它做成方法，
    /// 就会和通过 `Deref`（解引用）调用 `RefCell` 内部数据的同名方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(cell_leak)]
    /// use std::cell::{RefCell, Ref};
    /// let cell = RefCell::new(0);
    ///
    /// let value = Ref::leak(cell.borrow());
    /// assert_eq!(*value, 0);
    ///
    /// assert!(cell.try_borrow().is_ok());
    /// assert!(cell.try_borrow_mut().is_err());
    /// ```
    #[unstable(feature = "cell_leak", issue = "69099")]
    #[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
    pub const fn leak(orig: Ref<'b, T>) -> &'b T {
        // By forgetting this Ref we ensure that the borrow counter in the RefCell can't go back to
        // UNUSED within the lifetime `'b`. Resetting the reference tracking state would require a
        // unique reference to the borrowed RefCell. No further mutable references can be created
        // from the original cell.
        mem::forget(orig.borrow);
        // SAFETY: after forgetting, we can form a reference for the rest of lifetime `'b`.
        unsafe { orig.value.as_ref() }
    }
}

#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<'b, T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<Ref<'b, U>> for Ref<'b, T> {}

#[stable(feature = "std_guard_impls", since = "1.20.0")]
impl<T: ?Sized + fmt::Display> fmt::Display for Ref<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

impl<'b, T: ?Sized> RefMut<'b, T> {
    /// 为所借数据的一部分创建新的 `RefMut`，例如为枚举
    /// （只能取几种预先定义的形式）的一个变体。
    ///
    /// 此时 `RefCell` 已处于可变借用（可读写访问）状态，所以这个操作不会失败。
    ///
    /// 这是关联函数（通过类型名调用的函数），
    /// 要写成 `RefMut::map(...)`。如果把它做成方法，
    /// 就会和通过 `Deref`（解引用）调用 `RefCell` 内部数据的同名方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::{RefCell, RefMut};
    ///
    /// let c = RefCell::new((5, 'b'));
    /// {
    ///     let b1: RefMut<'_, (u32, char)> = c.borrow_mut();
    ///     let mut b2: RefMut<'_, u32> = RefMut::map(b1, |t| &mut t.0);
    ///     assert_eq!(*b2, 5);
    ///     *b2 = 42;
    /// }
    /// assert_eq!(*c.borrow(), (42, 'b'));
    /// ```
    #[stable(feature = "cell_map", since = "1.8.0")]
    #[inline]
    pub fn map<U: ?Sized, F>(mut orig: RefMut<'b, T>, f: F) -> RefMut<'b, U>
    where
        F: FnOnce(&mut T) -> &mut U,
    {
        let value = NonNull::from(f(&mut *orig));
        RefMut { value, borrow: orig.borrow, marker: PhantomData }
    }

    /// 为所借数据中可能存在的一部分创建新的 `RefMut`。
    /// 如果闭包（可以用到外部变量的函数）返回空值，就用 `Err(..)` 交还原来的守卫（管理这次借用的值）。这里的空值是
    /// `None`。
    ///
    /// 此时 `RefCell` 已处于可变借用（可读写访问）状态，所以这个操作不会失败。
    ///
    /// 这是关联函数（通过类型名调用的函数），
    /// 要写成 `RefMut::filter_map(...)`。如果把它做成方法，
    /// 就会和通过 `Deref`（解引用）调用 `RefCell` 内部数据的同名方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::{RefCell, RefMut};
    ///
    /// let c = RefCell::new(vec![1, 2, 3]);
    ///
    /// {
    ///     let b1: RefMut<'_, Vec<u32>> = c.borrow_mut();
    ///     let mut b2: Result<RefMut<'_, u32>, _> = RefMut::filter_map(b1, |v| v.get_mut(1));
    ///
    ///     if let Ok(mut b2) = b2 {
    ///         *b2 += 2;
    ///     }
    /// }
    ///
    /// assert_eq!(*c.borrow(), vec![1, 4, 3]);
    /// ```
    #[stable(feature = "cell_filter_map", since = "1.63.0")]
    #[inline]
    pub fn filter_map<U: ?Sized, F>(mut orig: RefMut<'b, T>, f: F) -> Result<RefMut<'b, U>, Self>
    where
        F: FnOnce(&mut T) -> Option<&mut U>,
    {
        // SAFETY: function holds onto an exclusive reference for the duration
        // of its call through `orig`, and the pointer is only de-referenced
        // inside of the function call never allowing the exclusive reference to
        // escape.
        match f(&mut *orig) {
            Some(value) => {
                Ok(RefMut { value: NonNull::from(value), borrow: orig.borrow, marker: PhantomData })
            }
            None => Err(orig),
        }
    }

    /// 尝试为所借数据的一部分创建新的 `RefMut`。
    /// 如果失败，会交还原来的守卫（管理这次借用的值），并附上
    /// 闭包（可以用到外部变量的函数）返回的错误。
    ///
    /// 此时 `RefCell` 已处于可变借用（可读写访问）状态，所以这个操作不会失败。
    ///
    /// 这是关联函数（通过类型名调用的函数），
    /// 要写成 `RefMut::try_map(...)`。如果把它做成方法，
    /// 就会和通过 `Deref`（解引用）调用 `RefCell` 内部数据的同名方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(refcell_try_map)]
    /// use std::cell::{RefCell, RefMut};
    /// use std::str::{from_utf8_mut, Utf8Error};
    ///
    /// let c = RefCell::new(vec![0x68, 0x65, 0x6C, 0x6C, 0x6F]);
    /// {
    ///     let b1: RefMut<'_, Vec<u8>> = c.borrow_mut();
    ///     let b2: Result<RefMut<'_, str>, _> = RefMut::try_map(b1, |v| from_utf8_mut(v));
    ///     let mut b2 = b2.unwrap();
    ///     assert_eq!(&*b2, "hello");
    ///     b2.make_ascii_uppercase();
    /// }
    /// assert_eq!(*c.borrow(), "HELLO".as_bytes());
    ///
    /// let c = RefCell::new(vec![0xFF]);
    /// let b1: RefMut<'_, Vec<u8>> = c.borrow_mut();
    /// let b2: Result<_, (RefMut<'_, Vec<u8>>, Utf8Error)> = RefMut::try_map(b1, |v| from_utf8_mut(v));
    /// let (b3, e) = b2.unwrap_err();
    /// assert_eq!(*b3, vec![0xFF]);
    /// assert_eq!(e.valid_up_to(), 0);
    /// ```
    #[unstable(feature = "refcell_try_map", issue = "143801")]
    #[inline]
    pub fn try_map<U: ?Sized, E>(
        mut orig: RefMut<'b, T>,
        f: impl FnOnce(&mut T) -> Result<&mut U, E>,
    ) -> Result<RefMut<'b, U>, (Self, E)> {
        // SAFETY: function holds onto an exclusive reference for the duration
        // of its call through `orig`, and the pointer is only de-referenced
        // inside of the function call never allowing the exclusive reference to
        // escape.
        match f(&mut *orig) {
            Ok(value) => {
                Ok(RefMut { value: NonNull::from(value), borrow: orig.borrow, marker: PhantomData })
            }
            Err(e) => Err((orig, e)),
        }
    }

    /// 把 `RefMut` 拆成多个 `RefMut`，让它们分别指向
    /// 所借数据的不同部分。
    ///
    /// 原来的 `RefCell` 会一直处于可变借用（可读写访问）状态，
    /// 直到返回的两个 `RefMut` 都离开作用域（它们有效的代码范围）。
    ///
    /// 此时 `RefCell` 已处于可变借用状态，所以这个操作不会失败。
    ///
    /// 这是关联函数（通过类型名调用的函数），
    /// 要写成 `RefMut::map_split(...)`。如果把它做成方法，
    /// 就会和通过 `Deref`（解引用）调用 `RefCell` 内部数据的同名方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::{RefCell, RefMut};
    ///
    /// let cell = RefCell::new([1, 2, 3, 4]);
    /// let borrow = cell.borrow_mut();
    /// let (mut begin, mut end) = RefMut::map_split(borrow, |slice| slice.split_at_mut(2));
    /// assert_eq!(*begin, [1, 2]);
    /// assert_eq!(*end, [3, 4]);
    /// begin.copy_from_slice(&[4, 3]);
    /// end.copy_from_slice(&[2, 1]);
    /// ```
    #[stable(feature = "refcell_map_split", since = "1.35.0")]
    #[inline]
    pub fn map_split<U: ?Sized, V: ?Sized, F>(
        mut orig: RefMut<'b, T>,
        f: F,
    ) -> (RefMut<'b, U>, RefMut<'b, V>)
    where
        F: FnOnce(&mut T) -> (&mut U, &mut V),
    {
        let borrow = orig.borrow.clone();
        let (a, b) = f(&mut *orig);
        (
            RefMut { value: NonNull::from(a), borrow, marker: PhantomData },
            RefMut { value: NonNull::from(b), borrow: orig.borrow, marker: PhantomData },
        )
    }

    /// 将自身转换成指向原数据的可变引用（可读写的引用）。
    ///
    /// 原来的 `RefCell` 再也不能被借用，并会一直显示为已被
    /// 可变借用。因此，返回的引用是指向其内部数据的唯一引用。
    ///
    /// 这是关联函数（通过类型名调用的函数），
    /// 要写成 `RefMut::leak(...)`。如果把它做成方法，
    /// 就会和通过 `Deref`（解引用）调用 `RefCell` 内部数据的同名方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(cell_leak)]
    /// use std::cell::{RefCell, RefMut};
    /// let cell = RefCell::new(0);
    ///
    /// let value = RefMut::leak(cell.borrow_mut());
    /// assert_eq!(*value, 0);
    /// *value = 1;
    ///
    /// assert!(cell.try_borrow_mut().is_err());
    /// ```
    #[unstable(feature = "cell_leak", issue = "69099")]
    #[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
    pub const fn leak(mut orig: RefMut<'b, T>) -> &'b mut T {
        // By forgetting this BorrowRefMut we ensure that the borrow counter in the RefCell can't
        // go back to UNUSED within the lifetime `'b`. Resetting the reference tracking state would
        // require a unique reference to the borrowed RefCell. No further references can be created
        // from the original cell within that lifetime, making the current borrow the only
        // reference for the remaining lifetime.
        mem::forget(orig.borrow);
        // SAFETY: after forgetting, we can form a reference for the rest of lifetime `'b`.
        unsafe { orig.value.as_mut() }
    }
}

struct BorrowRefMut<'b> {
    borrow: &'b Cell<BorrowCounter>,
}

#[rustc_const_unstable(feature = "const_ref_cell", issue = "137844")]
const impl Drop for BorrowRefMut<'_> {
    #[inline]
    fn drop(&mut self) {
        let borrow = self.borrow.get();
        debug_assert!(is_writing(borrow));
        self.borrow.replace(borrow + 1);
    }
}

impl<'b> BorrowRefMut<'b> {
    #[inline]
    const fn new(borrow: &'b Cell<BorrowCounter>) -> Option<BorrowRefMut<'b>> {
        // NOTE: Unlike BorrowRefMut::clone, new is called to create the initial
        // mutable reference, and so there must currently be no existing
        // references. Thus, while clone increments the mutable refcount, here
        // we explicitly only allow going from UNUSED to UNUSED - 1.
        match borrow.get() {
            UNUSED => {
                borrow.replace(UNUSED - 1);
                Some(BorrowRefMut { borrow })
            }
            _ => None,
        }
    }

    // Clones a `BorrowRefMut`.
    //
    // This is only valid if each `BorrowRefMut` is used to track a mutable
    // reference to a distinct, nonoverlapping range of the original object.
    // This isn't in a Clone impl so that code doesn't call this implicitly.
    #[inline]
    fn clone(&self) -> BorrowRefMut<'b> {
        let borrow = self.borrow.get();
        debug_assert!(is_writing(borrow));
        // Prevent the borrow counter from underflowing.
        assert!(borrow != BorrowCounter::MIN);
        self.borrow.set(borrow - 1);
        BorrowRefMut { borrow: self.borrow }
    }
}

/// 这是一个包装类型，用来包住从 `RefCell<T>` 可变借用（借来读写）的值。
///
/// 更多信息见[模块文档](self)。
#[stable(feature = "rust1", since = "1.0.0")]
#[must_not_suspend = "holding a RefMut across suspend points can cause BorrowErrors"]
#[rustc_diagnostic_item = "RefCellRefMut"]
pub struct RefMut<'b, T: ?Sized + 'b> {
    // NB: we use a pointer instead of `&'b mut T` to avoid `noalias` violations, because a
    // `RefMut` argument doesn't hold exclusivity for its whole scope, only until it drops.
    value: NonNull<T>,
    borrow: BorrowRefMut<'b>,
    // `NonNull` is covariant over `T`, so we need to reintroduce invariance.
    marker: PhantomData<&'b mut T>,
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: ?Sized> Deref for RefMut<'_, T> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &T {
        // SAFETY: the value is accessible as long as we hold our borrow.
        unsafe { self.value.as_ref() }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: ?Sized> DerefMut for RefMut<'_, T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: the value is accessible as long as we hold our borrow.
        unsafe { self.value.as_mut() }
    }
}

#[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl<T: ?Sized> DerefPure for RefMut<'_, T> {}

#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<'b, T: ?Sized + Unsize<U>, U: ?Sized> CoerceUnsized<RefMut<'b, U>> for RefMut<'b, T> {}

#[stable(feature = "std_guard_impls", since = "1.20.0")]
impl<T: ?Sized + fmt::Display> fmt::Display for RefMut<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

/// 这是 Rust 实现内部可变性（通过共享引用也能改内部数据）的基础类型。
///
/// 在 Rust 中，如果你有一个 `&T` 引用，编译器通常会利用下面这个事实来优化代码：
/// `&T` 指向的数据不会改变。去修改这些数据是未定义行为（Rust 不保证会发生什么）。例如，
/// 不能通过别名（指向同一数据的另一个引用或指针）修改，也不能把 `&T` 重新解释为 `&mut T` 再修改。
/// `UnsafeCell<T>` 不受 `&T` 的不可变保证限制。共享引用
/// `&UnsafeCell<T>` 可以指向正在被修改的数据。这就叫“内部可变性”。
///
/// 其他支持内部可变性的类型，例如 [`Cell<T>`] 和 [`RefCell<T>`]，
/// 内部都用 `UnsafeCell` 包住数据。
///
/// 注意，`UnsafeCell` 只影响共享引用的不可变保证。
/// 可变引用的唯一性保证不变。正如下文所说，
/// 只要 `&mut` 还有效，就不能有指向同一数据的其他引用，也不能用其他指针访问
/// 那片内存。即使使用 `UnsafeCell<T>`，这条规则也一样。
///
/// `UnsafeCell` 不会防止数据竞争（同时访问同一内存，至少一方在写且没有同步）。这仍是未定义行为。如果有多个
/// 线程（各自执行代码的路线）能访问同一个 `UnsafeCell`，它们必须遵守
/// [并发内存模型][concurrent memory model]（多线程访问内存的规则）：如果访问会冲突且没有同步，就必须使用
/// [`core::sync::atomic`] 中的 API。
///
/// `UnsafeCell` 的 API 本身很简单：[`.get()`] 会给你一个指向内部数据的裸指针
/// `*mut T`。裸指针就是不受普通引用规则检查的指针。设计这层封装时，必须由*你*来确保
/// 正确使用它。
///
/// [`.get()`]: `UnsafeCell::get`
/// [concurrent memory model]: ../sync/atomic/index.html#memory-model-for-atomic-accesses
///
/// # <a id="aliasing-rules"></a>别名规则
///
/// Rust 的别名规则还在调整，但下面这些要点没有争议：
///
/// - 如果你创建了生命周期（引用有效的时间）为 `'a` 的安全引用（`&T` 或 `&mut T`），
///   就不能用与该引用冲突的方式访问数据。这条限制在整个
///   `'a` 内都有效。你也不能创建与它冲突的引用。例如，
///   若取出 `UnsafeCell<T>` 的 `*mut T` 并把它转成 `&T`，那么 `T` 中的数据必须
///   保持不变（当然，`T` 内部由 `UnsafeCell` 包住的数据除外）。在该
///   引用的生命周期结束之前，也不能创建指向这些数据的 `&mut` 引用。同理，
///   如果创建了一个 `&mut T` 引用，就不能用其他指针或引用访问 `UnsafeCell` 中的数据，
///   也不能创建指向这份数据的任何新引用，
///   直到这个可变引用失效。
///
/// - 如果 `&T` 不含 `UnsafeCell<_>`，或者引用是 `&mut T`，也不能释放它指向的数据，
///   直到引用失效。不过对 `&T` 有一个例外：如果它指向的某部分数据
///   位于 `UnsafeCell<_>` 内，那么即使引用还有效，也可以在
///   最后一次使用引用（解引用或重新借用）之后释放那部分数据。但不能只释放
///   引用所指数据的一部分。所以，要释放 `&T` 指向的内存，必须保证
///   *每一部分*（包括用于对齐的填充字节）都位于 `UnsafeCell` 内。
///
/// 不过，每次创建或解引用 `&UnsafeCell<T>` 时，它都必须指向
/// 尚未释放的内存。如果编译器能证明这片内存还有效，它可以插入额外的读取，
/// 即使代码中没写这些读取。
///
/// 为了便于正确设计代码，下面明确列出几种允许的情况。
/// 这些情况适用于单线程代码：
///
/// 1. 可以把 `&T` 引用交给安全代码。它可以和其他 `&T`
///    引用同时存在，但不能和 `&mut T` 同时指向同一份数据。
///
/// 2. 可以把 `&mut T` 引用交给安全代码，前提是没有其他 `&mut T` 或 `&T`
///    同时指向同一份数据。`&mut T` 必须始终是唯一的。
///
/// 注意，可以修改 `&UnsafeCell<T>` 的内容，即使还有其他
/// `&UnsafeCell<T>` 引用指向同一个单元；
/// 前提是你用别的办法让上述规则一直成立。但以下情况仍是未定义行为：
/// 让 `&mut UnsafeCell<T>` 有别名（不论*哪种*类型，`&mut` 有别名都不行）。也就是说，`UnsafeCell` 这个包装类型
/// 只对*共享*访问做了特殊处理，也就是通过
/// `&UnsafeCell<_>` 引用进行的访问。对于*独占*访问，
/// 例如通过 `&mut UnsafeCell<_>` 访问，则不做特殊处理。无论是单元本身还是里面的值，
/// 在这次 `&mut` 借用期间都不能有别名。
/// [`.get_mut()`] 就体现了这一点：它是一个*安全*的获取方法，返回
/// 一个 `&mut T`。
///
/// [`.get_mut()`]: `UnsafeCell::get_mut`
///
/// # <a id="memory-layout"></a>内存布局
///
/// `UnsafeCell<T>` 在内存中的表示和它包住的类型 `T` 完全一样。因此，
/// 可以在 `T` 和 `UnsafeCell<T>` 之间转换。
/// 把 `Outer<T>` 里嵌套的 `T` 换成包装后的类型时，要格外小心。
/// 如果 `Outer<T>` 使用了[空位][niche]优化，转成 `Outer<UnsafeCell<T>>` 就不符合安全要求。
/// 空位优化会利用本来无效的比特组合来表示其他状态。例如，`Option<NonNull<u8>>` 在
/// 64 位平台上通常占 8 字节，但 `Option<UnsafeCell<NonNull<u8>>>` 却占 16 字节。
/// 所以即使 `NonNull<u8>` 和 `UnsafeCell<NonNull<u8>>>`
/// 在内存中的布局相同，这种转换也不成立。这是因为 `UnsafeCell` 会禁用空位优化，
/// 防止内部可变性（通过共享引用也能改内部数据）从 `T` 扩散到 `Outer` 类型。
/// 因此，在这种情况下，类型的大小可能会改变。
///
/// 下面的例子用到了上述保证：
///
/// ```rust
/// # use std::cell::UnsafeCell;
/// /// # Safety
/// /// The caller must not call `get_mut_unchecked` again (on any alias of `ptr`) for the duration
/// /// of the lifetime of the returned reference.
/// unsafe fn get_mut_unchecked<T>(ptr: &UnsafeCell<T>) -> &mut T {
///   let t = ptr as *const UnsafeCell<T> as *mut T;
///   unsafe { &mut *t }
/// }
/// ```
///
/// ```rust
/// # use std::cell::UnsafeCell;
/// fn get_shared<T>(ptr: &mut T) -> &UnsafeCell<T> {
///   let t = ptr as *mut T as *const UnsafeCell<T>;
///   // SAFETY: `T` and `UnsafeCell<T>` have the same memory layout
///   unsafe { &*t }
/// }
/// ```
///
/// [niche]: https://rust-lang.github.io/unsafe-code-guidelines/glossary.html#niche
///
/// # <a id="examples"></a>示例
///
/// 下面演示怎样在不破坏安全规则的前提下修改 `UnsafeCell<_>` 的内容，
/// 即使有多个引用指向同一个单元：
///
/// ```
/// use std::cell::UnsafeCell;
///
/// let x: UnsafeCell<i32> = 42.into();
/// // Get multiple / concurrent / shared references to the same `x`.
/// let (p1, p2): (&UnsafeCell<i32>, &UnsafeCell<i32>) = (&x, &x);
///
/// unsafe {
///     // SAFETY: within this scope there are no other references to `x`'s contents,
///     // so ours is effectively unique.
///     let p1_exclusive: &mut i32 = &mut *p1.get(); // -- borrow --+
///     *p1_exclusive += 27; //                                     |
/// } // <---------- cannot go beyond this point -------------------+
///
/// unsafe {
///     // SAFETY: within this scope nobody expects to have exclusive access to `x`'s contents,
///     // so we can have multiple shared accesses concurrently.
///     let p2_shared: &i32 = &*p2.get();
///     assert_eq!(*p2_shared, 42 + 27);
///     let p1_shared: &i32 = &*p1.get();
///     assert_eq!(*p1_shared, *p2_shared);
/// }
/// ```
///
/// 下面的例子说明，如果能独占访问 `UnsafeCell<T>`，
/// 也就能独占访问它里面的 `T`：
///
/// ```rust
/// #![forbid(unsafe_code)]
/// // with exclusive accesses, `UnsafeCell` is a transparent no-op wrapper, so no need for
/// // `unsafe` here.
/// use std::cell::UnsafeCell;
///
/// let mut x: UnsafeCell<i32> = 42.into();
///
/// // Get a compile-time-checked unique reference to `x`.
/// let p_unique: &mut UnsafeCell<i32> = &mut x;
/// // With an exclusive reference, we can mutate the contents for free.
/// *p_unique.get_mut() = 0;
/// // Or, equivalently:
/// x = UnsafeCell::new(0);
///
/// // When we own the value, we can extract the contents for free.
/// let contents: i32 = x.into_inner();
/// assert_eq!(contents, 0);
/// ```
#[lang = "unsafe_cell"]
#[stable(feature = "rust1", since = "1.0.0")]
#[repr(transparent)]
#[rustc_pub_transparent]
pub struct UnsafeCell<#[rustc_assert_variance(invariant)] T: ?Sized> {
    value: T,
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> !Sync for UnsafeCell<T> {}

impl<T> UnsafeCell<T> {
    /// 创建一个新的 `UnsafeCell`，用它包住指定的
    /// 值。
    ///
    /// 凡是通过 `&UnsafeCell<T>` 访问内部值，都必须使用 `unsafe` 代码。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::UnsafeCell;
    ///
    /// let uc = UnsafeCell::new(5);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_unsafe_cell_new", since = "1.32.0")]
    #[inline(always)]
    pub const fn new(value: T) -> UnsafeCell<T> {
        UnsafeCell { value }
    }

    /// 取出里面的值，同时消耗这个单元（取完后不能再使用原单元）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::UnsafeCell;
    ///
    /// let uc = UnsafeCell::new(5);
    ///
    /// let five = uc.into_inner();
    /// ```
    #[inline(always)]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_cell_into_inner", since = "1.83.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    pub const fn into_inner(self) -> T {
        self.value
    }

    /// 替换这个 `UnsafeCell` 里的值，并返回旧值。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者要避免别名（多个引用指向同一数据）和数据竞争（同时访问同一内存，至少一方在写且没有同步）。
    ///
    /// - 如果调用与对内部值的任何其他访问发生竞争，
    ///   就会产生未定义行为（Rust 不保证会发生什么）。
    /// - 如果调用时还有任何其他指向内部值的引用
    ///   仍然有效，也会产生未定义行为。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::UnsafeCell;
    ///
    /// let uc = UnsafeCell::new(5);
    ///
    /// let old = unsafe { uc.replace(10) };
    /// assert_eq!(old, 5);
    /// ```
    #[inline]
    #[stable(feature = "unsafe_cell_access", since = "1.100.0")]
    #[rustc_const_stable(feature = "unsafe_cell_access", since = "1.100.0")]
    #[lint::should_not_be_called_on_const_items]
    pub const unsafe fn replace(&self, value: T) -> T {
        // SAFETY: pointer comes from `&self` so naturally satisfies invariants.
        unsafe { ptr::replace(self.get(), value) }
    }
}

impl<T: ?Sized> UnsafeCell<T> {
    /// 将 `&mut T` 转换为 `&mut UnsafeCell<T>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::UnsafeCell;
    ///
    /// let mut val = 42;
    /// let uc = UnsafeCell::from_mut(&mut val);
    ///
    /// *uc.get_mut() -= 1;
    /// assert_eq!(*uc.get_mut(), 41);
    /// ```
    #[inline(always)]
    #[stable(feature = "unsafe_cell_from_mut", since = "1.84.0")]
    #[rustc_const_stable(feature = "unsafe_cell_from_mut", since = "1.84.0")]
    pub const fn from_mut(value: &mut T) -> &mut UnsafeCell<T> {
        // SAFETY: `UnsafeCell<T>` has the same memory layout as `T` due to #[repr(transparent)].
        unsafe { &mut *(value as *mut T as *mut UnsafeCell<T>) }
    }

    /// 获取指向内部值的可变指针（可用来读写该值）。
    ///
    /// 这个指针可以转成任何种类的指针。创建共享引用或可变引用时，
    /// 必须遵守别名规则（哪些引用或指针能指向同一份数据）。请见[类型文档][UnsafeCell#aliasing-rules]，
    /// 其中有更多说明和注意事项。
    ///
    /// 这相当于先把 `self` 转成裸指针（不受普通引用规则检查的指针），
    /// 再把那个指针转成 `*mut T`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::UnsafeCell;
    ///
    /// let uc = UnsafeCell::new(5);
    ///
    /// let five = uc.get();
    /// ```
    #[inline(always)]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_unsafecell_get", since = "1.32.0")]
    #[lint::as_ptr]
    #[lint::never_returns_null_ptr]
    #[lint::should_not_be_called_on_const_items]
    pub const fn get(&self) -> *mut T {
        // We can just cast the pointer from `UnsafeCell<T>` to `T` because of
        // #[repr(transparent)].
        self as *const UnsafeCell<T> as *const T as *mut T
    }

    /// 返回指向内部数据的可变引用（可读写的引用）。
    ///
    /// 这个调用会对 `UnsafeCell` 进行可变借用。编译器在编译时检查借用，
    /// 保证我们拿到的是唯一的引用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::UnsafeCell;
    ///
    /// let mut c = UnsafeCell::new(5);
    /// *c.get_mut() += 1;
    ///
    /// assert_eq!(*c.get_mut(), 6);
    /// ```
    #[inline(always)]
    #[stable(feature = "unsafe_cell_get_mut", since = "1.50.0")]
    #[rustc_const_stable(feature = "const_unsafecell_get_mut", since = "1.83.0")]
    pub const fn get_mut(&mut self) -> &mut T {
        &mut self.value
    }

    /// 获取指向内部值的可变指针（可用来读写该值）。
    /// 与 [`get`] 不同，这个函数接收的是裸指针（不受普通引用规则检查的指针）。
    /// 这样就不用创建临时引用。
    ///
    /// 这个指针可以转成任何种类的指针。创建共享引用或可变引用时，
    /// 必须遵守别名规则（哪些引用或指针能指向同一份数据）。请见[类型文档][UnsafeCell#aliasing-rules]，
    /// 其中有更多说明和注意事项。
    ///
    /// 这相当于把 `this` 转成 `*mut T`。
    ///
    /// [`get`]: UnsafeCell::get()
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 要分步初始化（逐步填入数据）`UnsafeCell`，必须使用 `raw_get`，
    /// 因为调用 `get` 得先创建一个指向未初始化数据的引用：
    ///
    /// ```
    /// use std::cell::UnsafeCell;
    /// use std::mem::MaybeUninit;
    ///
    /// let m = MaybeUninit::<UnsafeCell<i32>>::uninit();
    /// unsafe { UnsafeCell::raw_get(m.as_ptr()).write(5); }
    /// // avoid below which references to uninitialized data
    /// // unsafe { UnsafeCell::get(&*m.as_ptr()).write(5); }
    /// let uc = unsafe { m.assume_init() };
    ///
    /// assert_eq!(uc.into_inner(), 5);
    /// ```
    #[inline(always)]
    #[stable(feature = "unsafe_cell_raw_get", since = "1.56.0")]
    #[rustc_const_stable(feature = "unsafe_cell_raw_get", since = "1.56.0")]
    #[rustc_diagnostic_item = "unsafe_cell_raw_get"]
    pub const fn raw_get(this: *const Self) -> *mut T {
        // We can just cast the pointer from `UnsafeCell<T>` to `T` because of
        // #[repr(transparent)].
        this as *const T as *mut T
    }

    /// 获取指向 `UnsafeCell` 内部值的共享引用（允许和其他共享引用同时访问）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// - 如果调用时还有指向内部值的可变引用
    ///   有效，就会产生未定义行为（Rust 不保证会发生什么）。
    /// - 如果在返回的引用还有效时修改内部值，
    ///   也会产生未定义行为。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::UnsafeCell;
    ///
    /// let uc = UnsafeCell::new(5);
    ///
    /// let val = unsafe { uc.as_ref_unchecked() };
    /// assert_eq!(val, &5);
    /// ```
    #[inline]
    #[stable(feature = "unsafe_cell_access", since = "1.100.0")]
    #[rustc_const_stable(feature = "unsafe_cell_access", since = "1.100.0")]
    #[lint::should_not_be_called_on_const_items]
    pub const unsafe fn as_ref_unchecked(&self) -> &T {
        // SAFETY: pointer comes from `&self` so naturally satisfies ptr-to-ref invariants.
        unsafe { self.get().as_ref_unchecked() }
    }

    /// 获取指向 `UnsafeCell` 内部值的独占引用（只有它能访问这个值）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// - 如果调用时还有其他指向内部值的引用
    ///   有效，就会产生未定义行为（Rust 不保证会发生什么）。
    /// - 如果在返回的引用还有效时用其他方式修改内部值，
    ///   也会产生未定义行为。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::UnsafeCell;
    ///
    /// let uc = UnsafeCell::new(5);
    ///
    /// unsafe { *uc.as_mut_unchecked() += 1; }
    /// assert_eq!(uc.into_inner(), 6);
    /// ```
    #[inline]
    #[stable(feature = "unsafe_cell_access", since = "1.100.0")]
    #[rustc_const_stable(feature = "unsafe_cell_access", since = "1.100.0")]
    #[allow(clippy::mut_from_ref)]
    #[lint::should_not_be_called_on_const_items]
    pub const unsafe fn as_mut_unchecked(&self) -> &mut T {
        // SAFETY: pointer comes from `&self` so naturally satisfies ptr-to-ref invariants.
        unsafe { self.get().as_mut_unchecked() }
    }
}

#[stable(feature = "unsafe_cell_default", since = "1.10.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<T: [const] Default> Default for UnsafeCell<T> {
    /// 创建一个 `UnsafeCell`，里面放入 T 由 `Default` 提供的默认值。
    fn default() -> UnsafeCell<T> {
        UnsafeCell::new(Default::default())
    }
}

#[stable(feature = "cell_from", since = "1.12.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<T> for UnsafeCell<T> {
    /// 创建一个新的 `UnsafeCell<T>`，里面放入给定的值。
    fn from(t: T) -> UnsafeCell<T> {
        UnsafeCell::new(t)
    }
}

#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: CoerceUnsized<U>, U> CoerceUnsized<UnsafeCell<U>> for UnsafeCell<T> {}

// Allow types that wrap `UnsafeCell` to also implement `DispatchFromDyn`
// and become dyn-compatible method receivers.
// Note that currently `UnsafeCell` itself cannot be a method receiver
// because it does not implement Deref.
// In other words:
// `self: UnsafeCell<&Self>` won't work
// `self: UnsafeCellWrapper<Self>` becomes possible
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<T: DispatchFromDyn<U>, U> DispatchFromDyn<UnsafeCell<U>> for UnsafeCell<T> {}

/// 这是支持 [`Sync`]（表示共享引用可以安全跨线程使用）的一版 [`UnsafeCell`]。
///
/// 它和 `UnsafeCell` 一样，唯一区别是它会实现 `Sync`，
/// 但前提是 `T` 本身实现了 `Sync`。
///
/// `UnsafeCell` 不实现 `Sync`，是为了防止不小心用错。
/// 如果你确定需要跨线程共享，可以用 `SyncUnsafeCell` 代替 `UnsafeCell`。
/// 这样，不同线程（各自执行代码的路线）就能共享同一个单元。
/// 用户仍然要自己做好同步（协调各线程的访问），
/// 所以使用这个类型并不会比用原类型更安全。
///
/// 详细说明见 [`UnsafeCell`]。
#[unstable(feature = "sync_unsafe_cell", issue = "95439")]
#[repr(transparent)]
#[rustc_diagnostic_item = "SyncUnsafeCell"]
#[rustc_pub_transparent]
pub struct SyncUnsafeCell<#[rustc_assert_variance(invariant)] T: ?Sized> {
    value: UnsafeCell<T>,
}

#[unstable(feature = "sync_unsafe_cell", issue = "95439")]
unsafe impl<T: ?Sized + Sync> Sync for SyncUnsafeCell<T> {}

#[unstable(feature = "sync_unsafe_cell", issue = "95439")]
impl<T> SyncUnsafeCell<T> {
    /// 创建一个新的 `SyncUnsafeCell`，用它包住指定的值。
    #[inline]
    pub const fn new(value: T) -> Self {
        Self { value: UnsafeCell { value } }
    }

    /// 取出里面的值，同时消耗这个单元（取完后不能再使用原单元）。
    #[inline]
    #[rustc_const_unstable(feature = "sync_unsafe_cell", issue = "95439")]
    pub const fn into_inner(self) -> T {
        self.value.into_inner()
    }
}

#[unstable(feature = "sync_unsafe_cell", issue = "95439")]
impl<T: ?Sized> SyncUnsafeCell<T> {
    /// 获取指向内部值的可变指针（可用来读写该值）。
    ///
    /// 这个指针可以转成任何种类的指针。
    /// 先保证访问是独占的（不能有还有效的引用，无论可变还是不可变），
    /// 再转成 `&mut T`。只有在没有人修改数据，且
    /// 没有可变别名（指向同一数据的另一个可变引用或指针）时，才可以转成 `&T`。
    #[inline]
    #[lint::as_ptr]
    #[lint::never_returns_null_ptr]
    #[lint::should_not_be_called_on_const_items]
    pub const fn get(&self) -> *mut T {
        self.value.get()
    }

    /// 返回指向内部数据的可变引用（可读写的引用）。
    ///
    /// 这个调用会对 `SyncUnsafeCell` 进行可变借用。编译器在编译时检查借用，
    /// 保证我们拿到的是唯一的引用。
    #[inline]
    pub const fn get_mut(&mut self) -> &mut T {
        self.value.get_mut()
    }

    /// 获取指向内部值的可变指针（可用来读写该值）。
    ///
    /// 详细说明见 [`UnsafeCell::get`]。
    #[inline]
    pub const fn raw_get(this: *const Self) -> *mut T {
        // We can just cast the pointer from `SyncUnsafeCell<T>` to `T` because
        // of #[repr(transparent)] on both SyncUnsafeCell and UnsafeCell.
        // See UnsafeCell::raw_get.
        this as *const T as *mut T
    }
}

#[unstable(feature = "sync_unsafe_cell", issue = "95439")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<T: [const] Default> Default for SyncUnsafeCell<T> {
    /// 创建一个 `SyncUnsafeCell`，里面放入 T 由 `Default` 提供的默认值。
    fn default() -> SyncUnsafeCell<T> {
        SyncUnsafeCell::new(Default::default())
    }
}

#[unstable(feature = "sync_unsafe_cell", issue = "95439")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<T> for SyncUnsafeCell<T> {
    /// 创建一个新的 `SyncUnsafeCell<T>`，里面放入给定的值。
    fn from(t: T) -> SyncUnsafeCell<T> {
        SyncUnsafeCell::new(t)
    }
}

#[unstable(feature = "coerce_unsized", issue = "18598")]
//#[unstable(feature = "sync_unsafe_cell", issue = "95439")]
impl<T: CoerceUnsized<U>, U> CoerceUnsized<SyncUnsafeCell<U>> for SyncUnsafeCell<T> {}

// Allow types that wrap `SyncUnsafeCell` to also implement `DispatchFromDyn`
// and become dyn-compatible method receivers.
// Note that currently `SyncUnsafeCell` itself cannot be a method receiver
// because it does not implement Deref.
// In other words:
// `self: SyncUnsafeCell<&Self>` won't work
// `self: SyncUnsafeCellWrapper<Self>` becomes possible
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
//#[unstable(feature = "sync_unsafe_cell", issue = "95439")]
impl<T: DispatchFromDyn<U>, U> DispatchFromDyn<SyncUnsafeCell<U>> for SyncUnsafeCell<T> {}

#[allow(unused)]
fn assert_coerce_unsized(
    a: UnsafeCell<&i32>,
    b: SyncUnsafeCell<&i32>,
    c: Cell<&i32>,
    d: RefCell<&i32>,
) {
    let _: UnsafeCell<&dyn Send> = a;
    let _: SyncUnsafeCell<&dyn Send> = b;
    let _: Cell<&dyn Send> = c;
    let _: RefCell<&dyn Send> = d;
}

// The implementations of Deref/DerefMut are not malicious, so we can allow the
// user to perform unsizing coercions with `Pin<Ref<'b, T>>` pointers if they
// can manage to create one.
#[unstable(feature = "pin_coerce_unsized_trait", issue = "150112")]
unsafe impl<'b, T: ?Sized> PinSafePointer for Ref<'b, T> {}

// The implementations of Deref/DerefMut are not malicious, so we can allow the
// user to perform unsizing coercions with `Pin<RefMut<'b, T>>` pointers if they
// can manage to create one.
#[unstable(feature = "pin_coerce_unsized_trait", issue = "150112")]
unsafe impl<'b, T: ?Sized> PinSafePointer for RefMut<'b, T> {}
