//! 可重载的运算符。
//!
//! 实现这些 trait 让你能重载某些运算符。
//!
//! 其中一些 trait 由 prelude 导入，所以它们在每个
//! Rust 程序中都可用。只有由 trait 支撑的运算符才能被重载。例如，
//! 加法运算符（`+`）可以通过 [`Add`]
//! trait 重载，但由于赋值运算符（`=`）没有支撑它的 trait，
//! 没有办法重载它的语义。此外，这个模块没有
//! 提供任何创建新运算符的机制。如果需要无 trait 的重载或
//! 自定义运算符，你应该考虑用宏来扩展
//! Rust 的语法。
//!
//! 运算符 trait 的实现在它们各自的
//! 语境中应该不出人意料，要记住它们通常的含义和
//! [运算符优先级][operator precedence]。例如，在实现 [`Mul`] 时，这个运算
//! 应该和乘法有些相似（并且具有预期的
//! 性质，比如结合律）。
//!
//! 注意，`&&` 和 `||` 运算符目前不支持
//! 重载。由于它们短路的特点，它们需要和
//! 其他运算符（例如 [`BitAnd`]）的 trait 不同的设计。它们的设计还在
//! 讨论中。
//!
//! 很多运算符按值接受它们的操作数。在涉及内建类型的非泛型
//! 语境中，这通常不是问题。
//! 不过，在泛型代码中使用这些运算符时，如果
//! 值必须被重用而不是让运算符
//! 消费它们，就需要注意一些。一种选择是偶尔使用 [`clone`]。
//! 另一种选择是依赖涉及的类型为引用提供额外的
//! 运算符实现。例如，对于一个应该支持加法的用户定义
//! 类型 `T`，有一个好办法是让
//! `T` 和 `&T` 都实现 trait [`Add<T>`][`Add`] 和
//! [`Add<&T>`][`Add`]，这样泛型代码就可以在编写时避免不必要的
//! 克隆。
//!
//! # <a id="examples"></a>示例
//!
//! 这个例子创建一个实现了 [`Add`] 和 [`Sub`] 的 `Point` 结构体，
//! 然后演示两个 `Point` 相加和相减。
//!
//! ```rust
//! use std::ops::{Add, Sub};
//!
//! #[derive(Debug, Copy, Clone, PartialEq)]
//! struct Point {
//!     x: i32,
//!     y: i32,
//! }
//!
//! impl Add for Point {
//!     type Output = Self;
//!
//!     fn add(self, other: Self) -> Self {
//!         Self {x: self.x + other.x, y: self.y + other.y}
//!     }
//! }
//!
//! impl Sub for Point {
//!     type Output = Self;
//!
//!     fn sub(self, other: Self) -> Self {
//!         Self {x: self.x - other.x, y: self.y - other.y}
//!     }
//! }
//!
//! assert_eq!(Point {x: 3, y: 3}, Point {x: 1, y: 0} + Point {x: 2, y: 3});
//! assert_eq!(Point {x: -1, y: -3}, Point {x: 1, y: 0} - Point {x: 2, y: 3});
//! ```
//!
//! 关于实现的例子，请看每个 trait 的文档。
//!
//! [`Fn`]、[`FnMut`] 和 [`FnOnce`] trait 由那些可以像函数一样被
//! 调用的类型实现。注意 [`Fn`] 接受 `&self`，[`FnMut`] 接受 `&mut
//! self`，[`FnOnce`] 接受 `self`。它们对应于
//! 可以在一个实例上调用的三种方法：按引用调用、
//! 按可变引用调用，以及按值调用。这些
//! trait 最常见的用途是作为接受函数或
//! 闭包作为参数的更高层函数的约束。
//!
//! 把 [`Fn`] 作为参数：
//!
//! ```rust
//! fn call_with_one<F>(func: F) -> usize
//!     where F: Fn(usize) -> usize
//! {
//!     func(1)
//! }
//!
//! let double = |x| x * 2;
//! assert_eq!(call_with_one(double), 2);
//! ```
//!
//! 把 [`FnMut`] 作为参数：
//!
//! ```rust
//! fn do_twice<F>(mut func: F)
//!     where F: FnMut()
//! {
//!     func();
//!     func();
//! }
//!
//! let mut x: usize = 1;
//! {
//!     let add_two_to_x = || x += 2;
//!     do_twice(add_two_to_x);
//! }
//!
//! assert_eq!(x, 5);
//! ```
//!
//! 把 [`FnOnce`] 作为参数：
//!
//! ```rust
//! fn consume_with_relish<F>(func: F)
//!     where F: FnOnce() -> String
//! {
//!     // `func` consumes its captured variables, so it cannot be run more
//!     // than once
//!     println!("Consumed: {}", func());
//!
//!     println!("Delicious!");
//!
//!     // Attempting to invoke `func()` again will throw a `use of moved
//!     // value` error for `func`
//! }
//!
//! let x = String::from("x");
//! let consume_and_return_x = move || x;
//! consume_with_relish(consume_and_return_x);
//!
//! // `consume_and_return_x` can no longer be invoked at this point
//! ```
//!
//! [`clone`]: Clone::clone
//! [operator precedence]: ../../reference/expressions.html#expression-precedence

#![stable(feature = "rust1", since = "1.0.0")]

mod arith;
mod async_function;
mod bit;
mod control_flow;
mod coroutine;
mod deref;
mod drop;
mod function;
mod index;
mod index_range;
mod range;
mod try_trait;
mod unsize;

#[unstable(feature = "field_projections", issue = "145383")]
pub mod place;

#[stable(feature = "rust1", since = "1.0.0")]
pub use self::arith::{Add, Div, Mul, Neg, Rem, Sub};
#[stable(feature = "op_assign_traits", since = "1.8.0")]
pub use self::arith::{AddAssign, DivAssign, MulAssign, RemAssign, SubAssign};
#[stable(feature = "async_closure", since = "1.85.0")]
pub use self::async_function::{AsyncFn, AsyncFnMut, AsyncFnOnce};
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::bit::{BitAnd, BitOr, BitXor, Not, Shl, Shr};
#[stable(feature = "op_assign_traits", since = "1.8.0")]
pub use self::bit::{BitAndAssign, BitOrAssign, BitXorAssign, ShlAssign, ShrAssign};
#[stable(feature = "control_flow_enum_type", since = "1.55.0")]
pub use self::control_flow::ControlFlow;
#[unstable(feature = "coroutine_trait", issue = "43122")]
pub use self::coroutine::{Coroutine, CoroutineState};
#[unstable(feature = "deref_pure_trait", issue = "87121")]
pub use self::deref::DerefPure;
#[unstable(feature = "legacy_receiver_trait", issue = "none")]
pub use self::deref::LegacyReceiver;
#[unstable(feature = "arbitrary_self_types", issue = "44874")]
pub use self::deref::Receiver;
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::deref::{Deref, DerefMut};
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::drop::Drop;
#[unstable(feature = "fn_static", issue = "148768")]
pub use self::function::{Code, FnAddr, FnPtr, FnStatic};
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::function::{Fn, FnMut, FnOnce};
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::index::{Index, IndexMut};
pub(crate) use self::index_range::IndexRange;
#[unstable(feature = "range_into_bounds", issue = "136903")]
pub use self::range::IntoBounds;
#[stable(feature = "inclusive_range", since = "1.26.0")]
pub use self::range::{Bound, RangeBounds, RangeInclusive, RangeToInclusive};
#[unstable(feature = "one_sided_range", issue = "69780")]
pub use self::range::{OneSidedRange, OneSidedRangeBound};
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::range::{Range, RangeFrom, RangeFull, RangeTo};
#[unstable(feature = "try_trait_v2_residual", issue = "91285")]
pub use self::try_trait::Residual;
#[unstable(feature = "try_trait_v2_yeet", issue = "96374")]
pub use self::try_trait::Yeet;
pub(crate) use self::try_trait::{ChangeOutputType, NeverShortCircuit};
#[unstable(feature = "try_trait_v2", issue = "84277", old_name = "try_trait")]
pub use self::try_trait::{FromResidual, Try};
#[unstable(feature = "coerce_unsized", issue = "18598")]
pub use self::unsize::CoerceUnsized;
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
pub use self::unsize::DispatchFromDyn;
