//! 用于动态类型（程序运行时才处理值的类型）或类型反射（程序运行时查看值的类型信息）的工具。
//!
//! # <a id="any-and-typeid"></a>`Any` 和 `TypeId`
//!
//! `Any` 本身可以用来获取 `TypeId`；把它当作 trait 对象（像 dyn Trait 这样，只说明值满足哪些约定的类型）来用时，
//! 它还有更多功能。作为 `&dyn Any`（借来的 trait 对象），它有 `is`
//! 和 `downcast_ref` 这两个方法，用来判断里面装的值是不是某个给定的类型，
//! 以及按指定的类型取得指向里面那个值的引用。作为 `&mut dyn Any`，还
//! 有 `downcast_mut` 方法，用来取得指向里面那个值的可变引用。
//! `Box<dyn Any>` 则多了一个 `downcast` 方法，它尝试把盒子
//! 转换成 `Box<T>`。完整的细节请看 [`Box`] 的文档。
//!
//! 注意，`&dyn Any` 只能判断一个值是不是某个指定的
//! 具体类型（确切是哪个类型），不能用来判断某个类型是否实现了某个 trait。
//!
//! [`Box`]: ../../std/boxed/struct.Box.html
//!
//! # <a id="smart-pointers-and-dyn-any"></a>智能指针和 `dyn Any`
//!
//! 把 `Any` 当作 trait 对象来用时，有一点行为要记住，
//! 尤其是用 `Box<dyn Any>` 或 `Arc<dyn Any>` 这样的类型时：如果只是简单地
//! 对值调用 `.type_id()`，得到的是 `TypeId`，但那是
//! *容器*的，不是里面那个 trait 对象的。想避免这一点，可以
//! 改为把智能指针（能访问数据，还能处理额外任务的指针）转换成 `&dyn Any`，这样返回的
//! 就是对象自己的 `TypeId`。例如：
//!
//! ```
//! use std::any::{Any, TypeId};
//!
//! let boxed: Box<dyn Any> = Box::new(3_i32);
//!
//! // You're more likely to want this:
//! let actual_id = (&*boxed).type_id();
//! // ... than this:
//! let boxed_id = boxed.type_id();
//!
//! assert_eq!(actual_id, TypeId::of::<i32>());
//! assert_eq!(boxed_id, TypeId::of::<Box<dyn Any>>());
//! ```
//!
//! ## <a id="examples"></a>示例
//!
//! 设想这样一种情况：我们想把传给某个函数的值记录到日志里。
//! 我们知道手头这个值实现了 `Debug`，但不知道它的
//! 具体类型（确切是哪个类型）。我们想对某些类型做特殊处理：在这个例子中，
//! 就是在打印 `String` 值本身之前，先打印出它的长度。
//! 我们在编译时并不知道这个值的具体类型，所以需要
//! 改用运行时反射（程序运行时查看值的类型信息）。
//!
//! ```rust
//! use std::fmt::Debug;
//! use std::any::Any;
//!
//! // Logger function for any type that implements `Debug`.
//! fn log<T: Any + Debug>(value: &T) {
//!     let value_any = value as &dyn Any;
//!
//!     // Try to convert our value to a `String`. If successful, we want to
//!     // output the `String`'s length as well as its value. If not, it's a
//!     // different type: just print it out unadorned.
//!     match value_any.downcast_ref::<String>() {
//!         Some(as_string) => {
//!             println!("String ({}): {}", as_string.len(), as_string);
//!         }
//!         None => {
//!             println!("{value:?}");
//!         }
//!     }
//! }
//!
//! // This function wants to log its parameter out prior to doing work with it.
//! fn do_work<T: Any + Debug>(value: &T) {
//!     log(value);
//!     // ...do some other work
//! }
//!
//! fn main() {
//!     let my_string = "Hello World".to_string();
//!     do_work(&my_string);
//!
//!     let my_i8: i8 = 100;
//!     do_work(&my_i8);
//! }
//! ```
//!

#![stable(feature = "rust1", since = "1.0.0")]

use crate::intrinsics::reflection::{type_id, type_id_vtable};
use crate::intrinsics::{self};
use crate::mem::transmute;
use crate::mem::type_info::{TraitImpl, TypeKind};
use crate::{fmt, hash, ptr};

///////////////////////////////////////////////////////////////////////////////
// Any trait
///////////////////////////////////////////////////////////////////////////////

/// 用来模拟动态类型（程序运行时才处理值的类型）的 trait（规定类型需要提供哪些能力的约定）。
///
/// 大多数类型都实现了 `Any`。不过，凡是含有非 `'static`（不能在整个程序运行期间一直存在）引用的类型，都不实现它。
/// 更多细节请看[模块文档][mod]。
///
/// [mod]: crate::any
// This trait is not unsafe, though we rely on the specifics of it's sole impl's
// `type_id` function in unsafe code (e.g., `downcast`). Normally, that would be
// a problem, but because the only impl of `Any` is a blanket implementation, no
// other code can implement `Any`.
//
// We could plausibly make this trait unsafe -- it would not cause breakage,
// since we control all the implementations -- but we choose not to as that's
// both not really necessary and may confuse users about the distinction of
// unsafe traits and unsafe methods (i.e., `type_id` would still be safe to call,
// but we would likely want to indicate as such in documentation).
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "Any"]
pub trait Any: 'static {
    /// 获取 `self` 的 `TypeId`。
    ///
    /// 如果在 `dyn Any` trait 对象
    /// （或者 `Any` 的某个子 trait 的 trait 对象）上调用，
    /// 返回的是里面那个具体类型（确切知道的那个类型）的 `TypeId`，
    /// 而不是 `dyn Any` 自己的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::{Any, TypeId};
    ///
    /// fn is_string(s: &dyn Any) -> bool {
    ///     TypeId::of::<String>() == s.type_id()
    /// }
    ///
    /// assert_eq!(is_string(&0), false);
    /// assert_eq!(is_string(&"cookie monster".to_string()), true);
    /// ```
    #[stable(feature = "get_type_id", since = "1.34.0")]
    fn type_id(&self) -> TypeId;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: 'static + ?Sized> Any for T {
    fn type_id(&self) -> TypeId {
        TypeId::of::<T>()
    }
}

///////////////////////////////////////////////////////////////////////////////
// Extension methods for Any trait objects.
///////////////////////////////////////////////////////////////////////////////

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for dyn Any {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Any").finish_non_exhaustive()
    }
}

// Ensure that the result of e.g., joining a thread can be printed and
// hence used with `unwrap`. May eventually no longer be needed if
// dispatch works with upcasting.
#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for dyn Any + Send {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Any").finish_non_exhaustive()
    }
}

#[stable(feature = "any_send_sync_methods", since = "1.28.0")]
impl fmt::Debug for dyn Any + Send + Sync {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Any").finish_non_exhaustive()
    }
}

impl dyn Any {
    /// 如果里面装的值的类型和 `T` 相同，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    ///
    /// fn is_string(s: &dyn Any) {
    ///     if s.is::<String>() {
    ///         println!("It's a string!");
    ///     } else {
    ///         println!("Not a string...");
    ///     }
    /// }
    ///
    /// is_string(&0);
    /// is_string(&"cookie monster".to_string());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn is<T: Any>(&self) -> bool {
        // Get `TypeId` of the type this function is instantiated with.
        let t = TypeId::of::<T>();

        // Get `TypeId` of the type in the trait object (`self`).
        let concrete = self.type_id();

        // Compare both `TypeId`s on equality.
        t == concrete
    }

    /// 如果里面装的值是 `T` 类型，就返回指向它的某个引用，
    /// 否则返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    ///
    /// fn print_if_string(s: &dyn Any) {
    ///     if let Some(string) = s.downcast_ref::<String>() {
    ///         println!("It's a string({}): '{}'", string.len(), string);
    ///     } else {
    ///         println!("Not a string...");
    ///     }
    /// }
    ///
    /// print_if_string(&0);
    /// print_if_string(&"cookie monster".to_string());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        if self.is::<T>() {
            // SAFETY: just checked whether we are pointing to the correct type, and we can rely on
            // that check for memory safety because we have implemented Any for all types; no other
            // impls can exist as they would conflict with our impl.
            unsafe { Some(self.downcast_unchecked_ref()) }
        } else {
            None
        }
    }

    /// 如果里面装的值是 `T` 类型，就返回指向它的某个可变引用，
    /// 否则返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    ///
    /// fn modify_if_u32(s: &mut dyn Any) {
    ///     if let Some(num) = s.downcast_mut::<u32>() {
    ///         *num = 42;
    ///     }
    /// }
    ///
    /// let mut x = 10u32;
    /// let mut s = "starlord".to_string();
    ///
    /// modify_if_u32(&mut x);
    /// modify_if_u32(&mut s);
    ///
    /// assert_eq!(x, 42);
    /// assert_eq!(&s, "starlord");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn downcast_mut<T: Any>(&mut self) -> Option<&mut T> {
        if self.is::<T>() {
            // SAFETY: just checked whether we are pointing to the correct type, and we can rely on
            // that check for memory safety because we have implemented Any for all types; no other
            // impls can exist as they would conflict with our impl.
            unsafe { Some(self.downcast_unchecked_mut()) }
        } else {
            None
        }
    }

    /// 返回指向里面那个值的引用，并把它的类型当作 `dyn T`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(downcast_unchecked)]
    ///
    /// use std::any::Any;
    ///
    /// let x: Box<dyn Any> = Box::new(1_usize);
    ///
    /// unsafe {
    ///     assert_eq!(*x.downcast_unchecked_ref::<usize>(), 1);
    /// }
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 里面装的值必须是 `T` 类型。用错误的类型
    /// 调用这个方法就是*未定义行为*（Rust 不规定会发生什么）。
    #[unstable(feature = "downcast_unchecked", issue = "90850")]
    #[inline]
    pub unsafe fn downcast_unchecked_ref<T: Any>(&self) -> &T {
        debug_assert!(self.is::<T>());
        // SAFETY: caller guarantees that T is the correct type
        unsafe { &*(self as *const dyn Any as *const T) }
    }

    /// 返回指向里面那个值的可变引用，并把它的类型当作 `dyn T`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(downcast_unchecked)]
    ///
    /// use std::any::Any;
    ///
    /// let mut x: Box<dyn Any> = Box::new(1_usize);
    ///
    /// unsafe {
    ///     *x.downcast_unchecked_mut::<usize>() += 1;
    /// }
    ///
    /// assert_eq!(*x.downcast_ref::<usize>().unwrap(), 2);
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 里面装的值必须是 `T` 类型。用错误的类型
    /// 调用这个方法就是*未定义行为*（Rust 不规定会发生什么）。
    #[unstable(feature = "downcast_unchecked", issue = "90850")]
    #[inline]
    pub unsafe fn downcast_unchecked_mut<T: Any>(&mut self) -> &mut T {
        debug_assert!(self.is::<T>());
        // SAFETY: caller guarantees that T is the correct type
        unsafe { &mut *(self as *mut dyn Any as *mut T) }
    }
}

impl dyn Any + Send {
    /// 转发给 `dyn Any` 类型上定义的方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    ///
    /// fn is_string(s: &(dyn Any + Send)) {
    ///     if s.is::<String>() {
    ///         println!("It's a string!");
    ///     } else {
    ///         println!("Not a string...");
    ///     }
    /// }
    ///
    /// is_string(&0);
    /// is_string(&"cookie monster".to_string());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn is<T: Any>(&self) -> bool {
        <dyn Any>::is::<T>(self)
    }

    /// 转发给 `dyn Any` 类型上定义的方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    ///
    /// fn print_if_string(s: &(dyn Any + Send)) {
    ///     if let Some(string) = s.downcast_ref::<String>() {
    ///         println!("It's a string({}): '{}'", string.len(), string);
    ///     } else {
    ///         println!("Not a string...");
    ///     }
    /// }
    ///
    /// print_if_string(&0);
    /// print_if_string(&"cookie monster".to_string());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        <dyn Any>::downcast_ref::<T>(self)
    }

    /// 转发给 `dyn Any` 类型上定义的方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    ///
    /// fn modify_if_u32(s: &mut (dyn Any + Send)) {
    ///     if let Some(num) = s.downcast_mut::<u32>() {
    ///         *num = 42;
    ///     }
    /// }
    ///
    /// let mut x = 10u32;
    /// let mut s = "starlord".to_string();
    ///
    /// modify_if_u32(&mut x);
    /// modify_if_u32(&mut s);
    ///
    /// assert_eq!(x, 42);
    /// assert_eq!(&s, "starlord");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn downcast_mut<T: Any>(&mut self) -> Option<&mut T> {
        <dyn Any>::downcast_mut::<T>(self)
    }

    /// 转发给 `dyn Any` 类型上定义的方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(downcast_unchecked)]
    ///
    /// use std::any::Any;
    ///
    /// let x: Box<dyn Any> = Box::new(1_usize);
    ///
    /// unsafe {
    ///     assert_eq!(*x.downcast_unchecked_ref::<usize>(), 1);
    /// }
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 里面装的值必须是 `T` 类型。用错误的类型
    /// 调用这个方法就是*未定义行为*（Rust 不规定会发生什么）。
    #[unstable(feature = "downcast_unchecked", issue = "90850")]
    #[inline]
    pub unsafe fn downcast_unchecked_ref<T: Any>(&self) -> &T {
        // SAFETY: guaranteed by caller
        unsafe { <dyn Any>::downcast_unchecked_ref::<T>(self) }
    }

    /// 转发给 `dyn Any` 类型上定义的方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(downcast_unchecked)]
    ///
    /// use std::any::Any;
    ///
    /// let mut x: Box<dyn Any> = Box::new(1_usize);
    ///
    /// unsafe {
    ///     *x.downcast_unchecked_mut::<usize>() += 1;
    /// }
    ///
    /// assert_eq!(*x.downcast_ref::<usize>().unwrap(), 2);
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 里面装的值必须是 `T` 这个类型。如果调用这个方法时指定的
    /// 类型不对，就是*未定义行为*（Rust 不规定会发生什么）。
    #[unstable(feature = "downcast_unchecked", issue = "90850")]
    #[inline]
    pub unsafe fn downcast_unchecked_mut<T: Any>(&mut self) -> &mut T {
        // SAFETY: guaranteed by caller
        unsafe { <dyn Any>::downcast_unchecked_mut::<T>(self) }
    }
}

impl dyn Any + Send + Sync {
    /// 转发给 `Any` 类型上定义的方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    ///
    /// fn is_string(s: &(dyn Any + Send + Sync)) {
    ///     if s.is::<String>() {
    ///         println!("It's a string!");
    ///     } else {
    ///         println!("Not a string...");
    ///     }
    /// }
    ///
    /// is_string(&0);
    /// is_string(&"cookie monster".to_string());
    /// ```
    #[stable(feature = "any_send_sync_methods", since = "1.28.0")]
    #[inline]
    pub fn is<T: Any>(&self) -> bool {
        <dyn Any>::is::<T>(self)
    }

    /// 转发给 `Any` 类型上定义的方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    ///
    /// fn print_if_string(s: &(dyn Any + Send + Sync)) {
    ///     if let Some(string) = s.downcast_ref::<String>() {
    ///         println!("It's a string({}): '{}'", string.len(), string);
    ///     } else {
    ///         println!("Not a string...");
    ///     }
    /// }
    ///
    /// print_if_string(&0);
    /// print_if_string(&"cookie monster".to_string());
    /// ```
    #[stable(feature = "any_send_sync_methods", since = "1.28.0")]
    #[inline]
    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        <dyn Any>::downcast_ref::<T>(self)
    }

    /// 转发给 `Any` 类型上定义的方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    ///
    /// fn modify_if_u32(s: &mut (dyn Any + Send + Sync)) {
    ///     if let Some(num) = s.downcast_mut::<u32>() {
    ///         *num = 42;
    ///     }
    /// }
    ///
    /// let mut x = 10u32;
    /// let mut s = "starlord".to_string();
    ///
    /// modify_if_u32(&mut x);
    /// modify_if_u32(&mut s);
    ///
    /// assert_eq!(x, 42);
    /// assert_eq!(&s, "starlord");
    /// ```
    #[stable(feature = "any_send_sync_methods", since = "1.28.0")]
    #[inline]
    pub fn downcast_mut<T: Any>(&mut self) -> Option<&mut T> {
        <dyn Any>::downcast_mut::<T>(self)
    }

    /// 转发给 `Any` 类型上定义的方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(downcast_unchecked)]
    ///
    /// use std::any::Any;
    ///
    /// let x: Box<dyn Any> = Box::new(1_usize);
    ///
    /// unsafe {
    ///     assert_eq!(*x.downcast_unchecked_ref::<usize>(), 1);
    /// }
    /// ```
    /// # <a id="safety"></a>安全要求
    ///
    /// 里面装的值必须是 `T` 这个类型。如果调用这个方法时指定的
    /// 类型不对，就是*未定义行为*（Rust 不规定会发生什么）。
    #[unstable(feature = "downcast_unchecked", issue = "90850")]
    #[inline]
    pub unsafe fn downcast_unchecked_ref<T: Any>(&self) -> &T {
        // SAFETY: guaranteed by caller
        unsafe { <dyn Any>::downcast_unchecked_ref::<T>(self) }
    }

    /// 转发给 `Any` 类型上定义的方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(downcast_unchecked)]
    ///
    /// use std::any::Any;
    ///
    /// let mut x: Box<dyn Any> = Box::new(1_usize);
    ///
    /// unsafe {
    ///     *x.downcast_unchecked_mut::<usize>() += 1;
    /// }
    ///
    /// assert_eq!(*x.downcast_ref::<usize>().unwrap(), 2);
    /// ```
    /// # <a id="safety"></a>安全要求
    ///
    /// 里面装的值必须是 `T` 这个类型。如果调用这个方法时指定的
    /// 类型不对，就是*未定义行为*（Rust 不规定会发生什么）。
    #[unstable(feature = "downcast_unchecked", issue = "90850")]
    #[inline]
    pub unsafe fn downcast_unchecked_mut<T: Any>(&mut self) -> &mut T {
        // SAFETY: guaranteed by caller
        unsafe { <dyn Any>::downcast_unchecked_mut::<T>(self) }
    }
}

///////////////////////////////////////////////////////////////////////////////
// TypeID and its methods
///////////////////////////////////////////////////////////////////////////////

/// `TypeId` 是类型的全局唯一标识符（可以把它理解成每种类型独有的编号）。
///
/// 每个 `TypeId` 都是不透明（看不到内部实现）的对象：不能查看它里面
/// 装的是什么，但可以做克隆（复制一份）、比较、
/// 打印和显示这样的基本操作。
///
/// 目前，只有满足 `'static`（整个程序运行期间都有效）约束的类型才能取得 `TypeId`，
/// 但这个限制将来可能会取消。
///
/// 虽然 `TypeId` 实现了 `Hash`、`PartialOrd` 和 `Ord`，但要注意：
/// 它算出的哈希值（哈希运算得到的数值）和排列顺序会随 Rust 版本不同而变化。
/// 千万别在你的代码里依赖它们！
///
/// # <a id="layout-1"></a>布局
///
/// 和其他采用 [`Rust` 表示法][repr-rust]的类型一样，`TypeId` 的大小和内存布局都不稳定。
/// 具体来说，这意味着你不能指望 `TypeId` 的大小和内存布局
/// 在不同 Rust 版本之间保持不变；各个 Rust 版本之间，它们
/// 可能会不经通知就改变。
///
/// [repr-rust]: https://doc.rust-lang.org/reference/type-layout.html#r-layout.repr.rust.unspecified
///
/// # <a id="danger-of-improper-variance"></a>型变不当的危险
///
/// 你可能以为，两个 'static（整个程序运行期间都有效）类型之间不可能有子类型关系，
/// 但这是错的：确实存在一个 'static 类型，它有同样是 'static 的子类型（子类型的值可以直接当作父类型的值来用）。
/// 比如 `fn(&str)`（它是 `for<'any> fn(&'any str)` 的简写）和
/// `fn(&'static str)`，就是两个不同的 'static 类型；然而，
/// `fn(&str)` 是 `fn(&'static str)` 的子类型，因为任何类型为
/// `fn(&str)` 的值，都可以用在需要 `fn(&'static str)` 类型的值的地方。
///
/// 这意味着，围绕 `TypeId` 构建的抽象（把细节包起来供别人复用的通用代码），
/// 尽管其参数受 `'static` 约束，也仍然要小心不必要或不恰当的型变（子类型关系
/// 如何延伸到泛型类型上）：建议优先做到不变，也就是不让这种延伸发生。
/// 这样做几乎不会影响易用性，却能大大降低
/// 代码不健全（不再保证内存安全）的风险，这是非常可贵的。
///
/// ## <a id="examples"></a>示例
///
/// 假设 `SubType` 是 `SuperType` 的子类型，也就是说，
/// 类型为 `SubType` 的值可以用在任何
/// 需要 `SuperType` 类型的值的地方。
/// 再假设 `CoVar<T>` 是一个泛型类型，它对 `T` 是协变的（子类型关系会原样传递）；
/// 很多其他类型也是这样，包括 `PhantomData<T>` 和 `Vec<T>`。
///
/// 那么，根据协变性，`CoVar<SubType>` 就是 `CoVar<SuperType>` 的子类型，
/// 也就是说，类型为 `CoVar<SubType>` 的值可以用在任何
/// 需要 `CoVar<SuperType>` 类型的值的地方。
///
/// 这时，如果 `CoVar<SuperType>` 依靠 `TypeId::of::<SuperType>()` 来维持某些不变量（必须始终成立的规则），
/// 这些不变量就可能被破坏，因为一个 `CoVar<SuperType>` 类型的值可以
/// 不经过它的任何方法就被创建出来，就像这样：
/// ```
/// type SubType = fn(&());
/// type SuperType = fn(&'static ());
/// type CoVar<T> = Vec<T>; // imagine something more complicated
///
/// let sub: CoVar<SubType> = CoVar::new();
/// // we have a `CoVar<SuperType>` instance without
/// // *ever* having called `CoVar::<SuperType>::new()`!
/// let fake_super: CoVar<SuperType> = sub;
/// ```
///
/// 下面是一个示例程序，它尝试用 `TypeId::of` 来
/// 实现一个泛型类型 `Unique<T>`，保证每种 `Unique<T>` 的实例都是唯一的，
/// 也就是说，对每个类型 `T` 来说，任何时刻最多只能存在一个 `Unique<T>` 类型的值。
///
/// ```
/// mod unique {
///     use std::any::TypeId;
///     use std::collections::BTreeSet;
///     use std::marker::PhantomData;
///     use std::sync::Mutex;
///
///     static ID_SET: Mutex<BTreeSet<TypeId>> = Mutex::new(BTreeSet::new());
///
///     // TypeId has only covariant uses, which makes Unique covariant over TypeAsId 🚨
///     #[derive(Debug, PartialEq)]
///     pub struct Unique<TypeAsId: 'static>(
///         // private field prevents creation without `new` outside this module
///         PhantomData<TypeAsId>,
///     );
///
///     impl<TypeAsId: 'static> Unique<TypeAsId> {
///         pub fn new() -> Option<Self> {
///             let mut set = ID_SET.lock().unwrap();
///             (set.insert(TypeId::of::<TypeAsId>())).then(|| Self(PhantomData))
///         }
///     }
///
///     impl<TypeAsId: 'static> Drop for Unique<TypeAsId> {
///         fn drop(&mut self) {
///             let mut set = ID_SET.lock().unwrap();
///             (!set.remove(&TypeId::of::<TypeAsId>())).then(|| panic!("duplicity detected"));
///         }
///     }
/// }
///
/// use unique::Unique;
///
/// // `OtherRing` is a subtype of `TheOneRing`. Both are 'static, and thus have a TypeId.
/// type TheOneRing = fn(&'static ());
/// type OtherRing = fn(&());
///
/// fn main() {
///     let the_one_ring: Unique<TheOneRing> = Unique::new().unwrap();
///     assert_eq!(Unique::<TheOneRing>::new(), None);
///
///     let other_ring: Unique<OtherRing> = Unique::new().unwrap();
///     // Use that `Unique<OtherRing>` is a subtype of `Unique<TheOneRing>` 🚨
///     let fake_one_ring: Unique<TheOneRing> = other_ring;
///     assert_eq!(fake_one_ring, the_one_ring);
///
///     std::mem::forget(fake_one_ring);
/// }
/// ```
#[derive(Copy, PartialOrd, Ord)]
#[derive_const(Clone, Eq)]
#[stable(feature = "rust1", since = "1.0.0")]
#[lang = "type_id"]
pub struct TypeId {
    /// 这里必须是一个指针数组，因为数组的第一项里带有来源信息（provenance，
    /// 也就是指针“来自哪里”的记录）。这份信息确切地知道这个
    /// TypeId 实际对应的是哪个类型，这样 CTFE（编译期函数求值）和 miri 就能据此工作。
    /// 在程序运行时，数组里的所有指针装的都是哈希值的各个位，
    /// 于是整个 `TypeId` 实际上只是该类型的一个 `u128` 哈希值。
    pub(crate) data: [*const (); 16 / size_of::<*const ()>()],
}

// SAFETY: the raw pointer is always an integer
#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl Send for TypeId {}
// SAFETY: the raw pointer is always an integer
#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl Sync for TypeId {}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl PartialEq for TypeId {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        crate::intrinsics::reflection::type_id_eq(*self, *other)
    }
}

impl TypeId {
    /// 返回泛型类型参数的 `TypeId`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::{Any, TypeId};
    ///
    /// fn is_string<T: ?Sized + Any>(_s: &T) -> bool {
    ///     TypeId::of::<String>() == TypeId::of::<T>()
    /// }
    ///
    /// assert_eq!(is_string(&0), false);
    /// assert_eq!(is_string(&"cookie monster".to_string()), true);
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_type_id", since = "1.91.0")]
    pub const fn of<T: ?Sized + 'static>() -> TypeId {
        const { intrinsics::reflection::type_id::<T>() }
    }

    /// 检查 [TypeId] 是否实现了这个 trait。如果实现了，就返回 [TraitImpl]，可以用它来构造胖指针（除了地址还带着额外信息的指针）。
    /// 它只能在编译时调用。`self` 必须是一个 sized 类型（大小在编译时已知的类型）的 [TypeId]，否则会返回 None。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::{TypeId};
    ///
    /// pub trait Blah {}
    /// impl Blah for u8 {}
    ///
    /// assert!(const { TypeId::of::<u8>().trait_info_of::<dyn Blah>() }.is_some());
    /// assert!(const { TypeId::of::<u16>().trait_info_of::<dyn Blah>() }.is_none());
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn trait_info_of<'a, T: TryAsDynCompatible<'a> + ?Sized>(self) -> Option<TraitImpl<T>> {
        // SAFETY: The vtable was obtained for `T`, so it is guaranteed to be `DynMetadata<T>`.
        // The intrinsic can't infer this because it is designed to work with arbitrary TypeIds.
        unsafe { transmute(self.trait_info_of_trait_type_id(const { type_id::<T>() })) }
    }

    /// 检查 [TypeId] 是否实现了 `trait_represented_by_type_id` 所代表的 trait。如果实现了，就返回 [TraitImpl]，可以用它来构造胖指针。
    /// 它只能在编译时调用。`self` 必须是一个 sized 类型（大小在编译时已知的类型）的 [TypeId]，否则会返回 None。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::{TypeId};
    ///
    /// pub trait Blah {}
    /// impl Blah for u8 {}
    ///
    /// assert!(const { TypeId::of::<u8>().trait_info_of_trait_type_id(TypeId::of::<dyn Blah>()) }.is_some());
    /// assert!(const { TypeId::of::<u16>().trait_info_of_trait_type_id(TypeId::of::<dyn Blah>()) }.is_none());
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn trait_info_of_trait_type_id(
        self,
        trait_represented_by_type_id: TypeId,
    ) -> Option<TraitImpl<*const ()>> {
        if self.size().is_none() {
            return None;
        }

        if matches!(trait_represented_by_type_id.info(), TypeKind::DynTrait)
            && let Some(vtable) = type_id_vtable(self, trait_represented_by_type_id)
        {
            Some(TraitImpl { vtable })
        } else {
            None
        }
    }

    pub(crate) fn as_u128(self) -> u128 {
        let mut bytes = [0; 16];

        // This is a provenance-stripping memcpy.
        for (i, chunk) in self.data.iter().copied().enumerate() {
            let chunk = chunk.addr().to_ne_bytes();
            let start = i * chunk.len();
            bytes[start..(start + chunk.len())].copy_from_slice(&chunk);
        }
        u128::from_ne_bytes(bytes)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl hash::Hash for TypeId {
    #[inline]
    fn hash<H: hash::Hasher>(&self, state: &mut H) {
        // We only hash the lower 64 bits of our (128 bit) internal numeric ID,
        // because:
        // - The hashing algorithm which backs `TypeId` is expected to be
        //   unbiased and high quality, meaning further mixing would be somewhat
        //   redundant compared to choosing (the lower) 64 bits arbitrarily.
        // - `Hasher::finish` returns a u64 anyway, so the extra entropy we'd
        //   get from hashing the full value would probably not be useful
        //   (especially given the previous point about the lower 64 bits being
        //   high quality on their own).
        // - It is correct to do so -- only hashing a subset of `self` is still
        //   compatible with an `Eq` implementation that considers the entire
        //   value, as ours does.
        let data =
        // SAFETY: The `offset` stays in-bounds, it just moves the pointer to the 2nd half of the `TypeId`.
        // Only the first ptr-sized chunk ever has provenance, so that second half is always
        // fine to read at integer type.
            unsafe { crate::ptr::read_unaligned(self.data.as_ptr().cast::<u64>().offset(1)) };
        data.hash(state);
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for TypeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> Result<(), fmt::Error> {
        write!(f, "TypeId({:#034x})", self.as_u128())
    }
}

/// 以字符串切片的形式返回类型的名字。
///
/// # <a id="note"></a>注意
///
/// 这个函数是供诊断（排查问题）用的。返回的字符串具体是什么内容、是什么格式，
/// 都没有明确规定，只保证它会尽力描述这个类型。例如，
/// 对于同一个类型，下面两种结果它都可能返回：
/// `type_name::<Option<String>>()` 可能返回 `"Option<String>"`，
/// 也可能返回 `"std::option::Option<std::string::String>"`。
///
/// 不能把返回的字符串当作类型的唯一标识符，因为可能有好几个
/// 类型对应同一个类型名。同样，也不保证类型的所有部分
/// 都会出现在返回的字符串里。此外，输出结果还可能随编译器版本
/// 的不同而变化。例如，在较早的一些版本里，
/// 生命周期标记（用来标注引用有效期的符号）会被省略。
///
/// 目前的实现和编译器的诊断信息（报错、警告等）、调试信息用的是同一套基础设施，
/// 但这一点并没有保证。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// assert_eq!(
///     std::any::type_name::<Option<String>>(),
///     "core::option::Option<alloc::string::String>",
/// );
/// ```
#[must_use]
#[stable(feature = "type_name", since = "1.38.0")]
#[rustc_const_unstable(feature = "const_type_name", issue = "63084")]
pub const fn type_name<T: ?Sized>() -> &'static str {
    const { intrinsics::reflection::type_name::<T>() }
}

/// 以字符串切片的形式返回所指向的值的类型名。
///
/// 它和 `type_name::<T>()` 的作用相同，但可以用在不容易写出
/// 某个变量的类型的情况下。
///
/// # <a id="note"></a>注意
///
/// 和 [`type_name`] 一样，这个函数也是供诊断用的，而且不保证具体的输出内容。
/// 它只会尽力做出描述，而且输出结果可能随编译器
/// 版本不同而变化。
///
/// 简单来说：可以拿它来调试，但不要让它的输出结果影响程序的行为。更多
/// 信息见 [`type_name`]。
///
/// 另外，这个函数不会解析 trait 对象（像 dyn Trait 这样的类型）。也就是说，
/// `type_name_of_val(&7u32 as &dyn Debug)` 可能返回 `"dyn Debug"`，但不会返回 `"u32"`，
/// 至少目前是这样。
///
/// # <a id="examples"></a>示例
///
/// 打印默认的整数类型和浮点类型。
///
/// ```rust
/// use std::any::type_name_of_val;
///
/// let s = "foo";
/// let x: i32 = 1;
/// let y: f32 = 1.0;
///
/// assert!(type_name_of_val(&s).contains("str"));
/// assert!(type_name_of_val(&x).contains("i32"));
/// assert!(type_name_of_val(&y).contains("f32"));
/// ```
#[must_use]
#[stable(feature = "type_name_of_val", since = "1.76.0")]
#[rustc_const_unstable(feature = "const_type_name", issue = "63084")]
pub const fn type_name_of_val<T: ?Sized>(_val: &T) -> &'static str {
    type_name::<T>()
}

/// 一个 trait，会自动为所有不带关联类型约束的 `dyn Trait<'b, C> + 'a` 实现。
/// 这里的生命周期参数，应当与用来约束那些泛型类型参数的生命周期一致，
/// 这些泛型类型参数之后会被转换成由 `TryAsDynCompatible` 约束的 dyn trait。
///
/// 这是必需的，有了它，`try_as_dyn` 才能健全地（不破坏内存安全）把非 'static 类型
/// 转换成 `dyn Trait`。
///
/// 注意：这些要求足以保证健全性（内存安全），但并不确定
/// 它们是否都必要。我们也许可以去掉其中一些要求，改用
/// 更精确的要求。
///
#[unstable(feature = "try_as_dyn", issue = "144361")]
#[lang = "try_as_dyn"]
#[rustc_deny_explicit_impl]
pub trait TryAsDynCompatible<'a>: ptr::Pointee<Metadata = ptr::DynMetadata<Self>> {}

/// 如果 `T` 可以被强制转换（自动转换类型）为 dyn trait 类型 `U`，就返回 `Some(&U)`；否则返回 `None`。
///
/// <div class="warning">
///
/// 这个函数是按“尽力而为”的方式实现的。我们并不总能判断出
/// 某个泛型类型是否实现了某个 trait，所以这个函数可能给出假阴性（漏判），
/// 也就是说，即使 `T` 实现了所请求的 trait，它也可能返回 `None`。
///
/// 如果 `T` *没有*实现所请求的 trait，`try_as_dyn` 保证返回 `None`；
/// 但它从来不保证一定返回 `Some`。它的用途是做性能
/// 优化和调试。对于某个类型来说，`try_as_dyn` 调用成功这件事，绝不能
/// 被当作正确性的依据（也就是说，即使 `try_as_dyn` 错误地返回了
/// `None`），调用者也必须能正确运行。
///
/// </div>
///
/// # <a id="examples-of-false-negatives"></a>假阴性的例子
///
/// 在实际使用中，有些情况下 `try_as_dyn::<T, dyn Trait>` 会返回 `None`，
/// 尽管 `T` 其实实现了 `Trait`。比如：
/// * `T` 对 `Trait` 的实现依赖生命周期
/// * `T` 对 `Trait` 的实现是内建实现（编译器自带的实现，例如 `dyn Debug` 实现了 `Debug`）
/// * `T` 对 `Trait` 的实现带有 trait 约束，而要判断这个约束，需要一层层地推断
/// 依赖生命周期的实现或内建实现
///
/// 这个列表并不完整。关于这些限制，有一份更详细的文档，地址是
/// <https://doc.rust-lang.org/unstable-book/library-features/try-as-dyn.html>。不过，要点在下面
/// 已经总结出来了：
///
/// ## <a id="lifetime-dependent-impls"></a>依赖生命周期的实现
///
/// `try_as_dyn` 拿不到生命周期信息，所以它分不清
/// `'static` 和其他生命周期，也没法推断实现上的 outlives 约束（要求一个生命周期
/// 比另一个更长的约束）。因此，凡是带有 `'static` 生命周期或任何种类 outlives 约束的实现，它都推断不了。
///
/// 下面这些实现是依赖生命周期的，把它们用于
/// `try_as_dyn` 时会产生假阴性：
///
/// ```rust
/// # trait Trait<'a, T> {}
/// # struct Type<'b, U>(&'b U);
/// # use std::fmt::{Debug, Display};
/// // impl mentions a 'static lifetime
/// impl<'a, T: Debug, U: Display> Trait<'a, T> for Type<'static, U> {}
/// ```
///
/// ```
/// # trait Trait<'a, T> {}
/// # struct Type<'b, U>(&'b U);
/// # use std::fmt::{Debug, Display};
/// // impl contains an outlives bound
/// impl<'a, 'b, T: Debug, U: Display> Trait<'a, T> for Type<'b, U>
///     where 'b: 'a {}
/// ```
///
/// 如果一个实现里同一个泛型参数出现了不止一次，它就是依赖生命周期的，会产生
/// 假阴性，即使它根本没有明确提到任何生命周期：
///
/// ```rust
/// # trait Trait<T> {}
/// // impl mentions T more than once, creating an implied lifetime dependence
/// impl<T> Trait<T> for T {}
/// ```
///
/// 下面这个实现**不**依赖生命周期，因为尽管它*提到*了生命周期，
/// 这个 trait 的实现却并不*以*生命周期*为条件*：
/// ```rust
/// # trait Trait<'a, T> {}
/// # struct Type<'b, U>(&'b U);
/// # use std::fmt::{Debug, Display};
/// impl<'a, 'b, T: Debug, U: Display> Trait<'a, T> for Type<'b, U> {}
/// ```
///
/// 完全没有泛型参数的实现也不依赖生命周期，只要里面没有
/// `'static` 生命周期。
///
/// ## <a id="builtin-impls"></a>内建实现
///
/// 内建实现（比如 `impl Debug for dyn Debug`，或者编译器自动为类型实现的 `Send` 和
/// `Sync`）有各种晦涩难懂的规则，而且往往不是完全泛型的。为了让“什么
/// 允许、什么不允许”更容易推断，所有内建实现都会被拒绝，既不会直接、
/// 也不会间接地让结果变成 `Some`。
///
/// # <a id="compile-time-failures"></a>编译时失败
/// 要判断 `T` 能不能被强制转换（自动转换类型）为 dyn trait 类型 `U`，需要编译器做 trait 求解（找出哪些 trait 实现是成立的）。
/// 在某些情况下，这个求解过程可能超出递归层数上限，
/// 这时编译会失败，而不是这个函数返回 `None`。
///
/// 输入类型 `T` 的存活时间必须比 `dyn Trait + 'a` 里的生命周期 `'a` 更长。
/// 这基本上就是那条禁止 `let x: &dyn Trait + 'static = &&some_local_variable;` 的规则。
/// 所以，如果你在 `try_as_dyn` 附近看到借用检查（borrow check）报错，就想想：如果用的是
/// 具体类型，或者给输入类型加上了约束，那么普通的 unsizing 强制转换（把固定大小的类型转成大小不固定的类型）究竟行不行得通。
///
/// # <a id="examples"></a>示例
///
/// 用 `try_as_dyn` 来对某些类型按字节比较，而不是用 PartialEq，这和
/// 标准库对切片做的优化类似：
///
/// ```rust
/// #![feature(try_as_dyn)]
///
/// use core::any::try_as_dyn;
///
/// /// Compares two objects for equality,
/// fn eq<T: PartialEq + ?Sized>(x: &T, y: &T) -> bool {
///     if try_as_dyn::<T, dyn BytewiseEq>(&x).is_some() {
///         // T implements BytewiseEq, so we cast the slices to u8 and compare their bytes
///         // instead of calling PartialEq on each individual element.
///         unsafe {
///             // SAFETY: x and y are valid for reads of size_of::<T>() bytes
///             // BytewiseEq trait guarantees we can interperet these bytes as u8's
///             // and compare them for equality
///             let x = &*core::ptr::slice_from_raw_parts(
///                 (&raw const *x).cast::<u8>(),
///                 core::mem::size_of_val(x),
///             );
///             let y = &*core::ptr::slice_from_raw_parts(
///                 (&raw const *y).cast::<u8>(),
///                 core::mem::size_of_val(y),
///             );
///
///             x == y
///         }
///     } else {
///         // T does not implement BytewiseEq, or try_as_dyn returned a false negative.
///         // Fallback to PartialEq.
///         //
///         // BytewiseEq guarantees bytewise comparison and PartialEq will produce the same
///         // results, so our code behaves correctly if try_as_dyn produces false negatives.
///         x == y
///     }
/// }
///
/// /// Marker trait for types that can be compared for equality
/// /// using a bytewise comparison (i.e. memcmp).
/// ///
/// /// Implementations must ensure the type contains no uninitialized bytes,
/// /// and that a bytewise comparison will produce the same result as PartialEq.
/// unsafe trait BytewiseEq {}
///
/// unsafe impl BytewiseEq for u8 {}
/// unsafe impl BytewiseEq for u16 {}
/// unsafe impl BytewiseEq for u32 {}
///
/// // u16 implements BytewiseEq, so eq::<u16> will use bytewise comparison
/// // (unless try_as_dyn returns a false negative)
/// assert!(eq(&5u16, &5u16));
///
/// // f32 does not implement BytewiseEq, so eq::<f32> will use element-wise comparison
/// assert!(eq(&5f32, &5f32));
/// ```
///
/// 用 `try_as_dyn` 来调试：
///
/// ```rust
/// #![feature(try_as_dyn)]
///
/// use core::any::{try_as_dyn, type_name};
/// use core::fmt::Debug;
///
/// /// Prints a value of type T, attempting to use its Debug implementation with try_as_dyn.
/// fn debug_println<T: ?Sized>(x: &T) {
///     if let Some(debug) = try_as_dyn::<T, dyn Debug>(x) {
///         println!("{:?}", debug);
///     } else {
///         // T does not implement Debug, or try_as_dyn returned a false negative.
///         // Print the name of the type instead.
///         //
///         // We're not relying on this for correctness; it's just for debugging,
///         // so we can tolerate false negatives.
///         println!("<{}>", type_name::<T>());
///     }
/// }
///
/// /// This type does not implement Debug.
/// struct NoDebug;
///
/// // Prints "Hello, world!" unless try_as_dyn returns a false negative.
/// debug_println(&"Hello, world!");
///
/// // Prints the name of the type, since it does not have a Debug implementation.
/// debug_println(&NoDebug);
///
/// // The current implementation of try_as_dyn gives a false positive in this case!
/// debug_println(&"Hello, world!" as &dyn Debug);
/// ```
#[must_use]
#[unstable(feature = "try_as_dyn", issue = "144361")]
pub const fn try_as_dyn<'a, T: ?Sized + 'a, U: TryAsDynCompatible<'a> + ?Sized>(
    t: &T,
) -> Option<&U> {
    // For unsized `T`, `trait_info_of` always returns `None` (vtable lookup is
    // only supported for sized types). The function therefore unconditionally
    // returns `None` in that case.
    let vtable: Option<ptr::DynMetadata<U>> =
        const { type_id::<T>().trait_info_of::<U>().as_ref().map(TraitImpl::get_vtable) };
    match vtable {
        Some(dyn_metadata) => {
            let pointer = ptr::from_raw_parts(t as *const T as *const (), dyn_metadata);
            // SAFETY: `t` is a reference to a type, so we know it is valid.
            // `dyn_metadata` is a vtable for T, implementing the trait of `U`.
            // `T` is sized here because `trait_info_of` only returns `Some` for sized types,
            // so the thin data pointer fully describes the value.
            Some(unsafe { &*pointer })
        }
        None => None,
    }
}

/// 如果 `T` 可以被强制转换（自动转换类型）为 dyn trait 类型 `U`，就返回 `Some(&mut U)`；否则返回 `None`。
///
/// 关于行为和限制的详细说明，请看 [try_as_dyn] 的文档。
#[must_use]
#[unstable(feature = "try_as_dyn", issue = "144361")]
pub const fn try_as_dyn_mut<'a, T: ?Sized + 'a, U: TryAsDynCompatible<'a> + ?Sized>(
    t: &mut T,
) -> Option<&mut U> {
    // For unsized `T`, `trait_info_of` always returns `None` (vtable lookup is
    // only supported for sized types). The function therefore unconditionally
    // returns `None` in that case.
    let vtable: Option<ptr::DynMetadata<U>> =
        const { type_id::<T>().trait_info_of::<U>().as_ref().map(TraitImpl::get_vtable) };
    match vtable {
        Some(dyn_metadata) => {
            let pointer = ptr::from_raw_parts_mut(t as *mut T as *mut (), dyn_metadata);
            // SAFETY: `t` is a reference to a type, so we know it is valid.
            // `dyn_metadata` is a vtable for T, implementing the trait of `U`.
            // `T` is sized here because `trait_info_of` only returns `Some` for sized types,
            // so the thin data pointer fully describes the value.
            Some(unsafe { &mut *pointer })
        }
        None => None,
    }
}
