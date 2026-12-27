//! 用于在类型之间进行转换的 trait。
//!
//! 这个模块里的 trait（规定类型需提供哪些能力的约定）提供了一种把值从一种类型转换成另一种类型的方法。
//! 每个 trait 各有各的用途：
//!
//! - 实现 [`AsRef`] trait，用于开销很小的引用到引用的转换
//! - 实现 [`AsMut`] trait，用于开销很小的可变引用到可变引用的转换
//! - 实现 [`From`] trait，用于会消耗原值（原值被用掉）且不可能失败的值到值的转换。这样做
//!   会自动提供 [`Into`] 的一个实现
//! - 实现 [`TryFrom`] trait，用于会消耗原值且可能失败的值到值的转换。这样做
//!   会自动提供 [`TryInto`] 的一个实现
//!
//! 这个模块里的 trait 经常被用作泛型函数（能适用于多种类型的函数）的 trait 约束（要求传入的类型必须具备某种能力），这样
//! 函数就能接受多种类型的参数。例子可以看各个 trait 的文档。
//!
//! 作为库的作者，你应该始终优先实现 [`From<T>`][`From`] 或
//! [`TryFrom<T>`][`TryFrom`]，而不是 [`Into<U>`][`Into`] 或 [`TryInto<U>`][`TryInto`]，
//! 因为 [`From`] 和 [`TryFrom`] 更灵活，而且会免费提供
//! 等价的 [`Into`] 或 [`TryInto`] 实现，这要归功于
//! 标准库里的一个通用实现（自动适用于一整类类型的实现）。在 Rust 1.41 之前的版本里，
//! 有时就必须直接实现 [`Into`] 或 [`TryInto`]，也就是在把值转换成当前
//! crate 之外的一种类型的时候。
//!
//! # <a id="generic-implementations"></a>泛型实现
//!
//! - 如果内部类型是引用，[`AsRef`] 和 [`AsMut`] 会自动解引用
//!   （但一般不对所有[可解引用的类型][core::ops::Deref]都这样）
//! - [`From`]`<U> for T` 意味着 [`Into`]`<T> for U`
//! - [`TryFrom`]`<U> for T` 意味着 [`TryInto`]`<T> for U`
//! - [`From`] 和 [`Into`] 是自反的，意思是所有类型都可以
//!   通过 `into` 得到自身，也可以通过 `from` 从自身得到自身
//!
//! 用法示例请看各个 trait 的文档。

#![stable(feature = "rust1", since = "1.0.0")]

use crate::marker::PointeeSized;

mod num;

#[unstable(feature = "float_conversions", issue = "159913")]
pub use num::FloatToFloat;
#[unstable(feature = "convert_float_to_int", issue = "67057")]
pub use num::FloatToInt;
#[unstable(feature = "integer_casts", issue = "157388")]
pub use num::{BoundedCastFromInt, CheckedCastFromInt};

/// 恒等函数（传进去什么，就原样返回什么）。
///
/// 关于这个函数，有两点很重要：
///
/// - 它并不总是等价于 `|x| x` 这样的闭包（能像值一样传来传去的小函数），因为这个
///   闭包可能会把 `x` 强制转换成另一种类型。
///
/// - 它会移动（拿走）传给这个函数的输入值 `x`。
///
/// 虽然一个只把输入原样返回的函数看起来很奇怪，
/// 但它有一些有趣的用法。
///
/// # <a id="examples"></a>示例
///
/// 用 `identity` 在一串别的有趣的函数中间
/// 充当“什么都不做”的那一步：
///
/// ```rust
/// use std::convert::identity;
///
/// fn manipulation(x: u32) -> u32 {
///     // Let's pretend that adding one is an interesting function.
///     x + 1
/// }
///
/// let _arr = &[identity, manipulation];
/// ```
///
/// 在条件判断里，把 `identity` 当作“什么都不做”的兜底选择：
///
/// ```rust
/// use std::convert::identity;
///
/// # let condition = true;
/// #
/// # fn manipulation(x: u32) -> u32 { x + 1 }
/// #
/// let do_stuff = if condition { manipulation } else { identity };
///
/// // Do more interesting stuff...
///
/// let _results = do_stuff(42);
/// ```
///
/// 用 `identity` 保留 `Option<T>` 迭代器中的 `Some` 变体：
///
/// ```rust
/// use std::convert::identity;
///
/// let iter = [Some(1), None, Some(3)].into_iter();
/// let filtered = iter.filter_map(identity).collect::<Vec<_>>();
/// assert_eq!(vec![1, 3], filtered);
/// ```
#[stable(feature = "convert_id", since = "1.33.0")]
#[rustc_const_stable(feature = "const_identity", since = "1.33.0")]
#[inline(always)]
#[rustc_diagnostic_item = "convert_identity"]
pub const fn identity<T>(x: T) -> T {
    x
}

/// 用于开销很小的引用到引用的转换。
///
/// 这个 trait 和 [`AsMut`] 类似，后者用于在可变引用之间进行转换。
/// 如果需要做的转换开销很大，更好的做法是实现 [`From`]，把类型写成
/// `&T`，或者干脆自己写一个专门的函数。
///
/// # <a id="relation-to-borrow"></a>与 `Borrow` 的关系
///
/// `AsRef` 和 [`Borrow`] 的签名（参数和返回值的写法）相同，但 [`Borrow`] 在几个方面有所不同：
///
/// - 和 `AsRef` 不同，[`Borrow`] 对任何类型 `T` 都有一个通用实现（自动适用于一整类类型的实现），所以既能接受
///   引用，也能接受值。（另见下文关于 `AsRef` 自反性的说明。）
/// - [`Borrow`] 还要求：对借来的值使用 [`Hash`]、[`Eq`] 和 [`Ord`]，
///   结果必须和对其拥有所有权的原值使用时等价。因此，如果你只想
///   借用结构体的某一个字段，可以实现 `AsRef`，但不能实现 [`Borrow`]。
///
/// **注意：这个 trait 绝不能失败**。如果转换可能失败，就请写一个
/// 专门的方法，让它返回 [`Option<T>`] 或 [`Result<T, E>`]。
///
/// # <a id="generic-implementations"></a>泛型实现
///
/// 如果内部类型是引用或可变引用，`AsRef` 会自动解引用
/// （例如：不管 `foo` 的类型是 `&mut Foo` 还是 `&&mut Foo`，`foo.as_ref()` 的效果都一样）。
///
/// 注意，由于历史原因，上面这一点目前并不是对所有
/// [可解引用的类型][dereferenceable types]都成立，例如 `foo.as_ref()` 的效果就*不会*和
/// `Box::new(foo).as_ref()` 一样。许多智能指针（替你看管一个值的类型）改为提供一种 `as_ref` 实现，它
/// 只是简单地返回一个指向[它所指的那个值][pointed-to value]的引用（并不会对这个值做开销很小的
/// 引用到引用的转换）。不过，不应该只为了解引用就使用 [`AsRef::as_ref`]；这时可以改用
/// [`Deref` 强制转换]['`Deref` coercion']：
///
/// [dereferenceable types]: core::ops::Deref
/// [pointed-to value]: core::ops::Deref::Target
/// ['`Deref` coercion']: core::ops::Deref#deref-coercion
///
/// ```
/// let x = Box::new(5i32);
/// // Avoid this:
/// // let y: &i32 = x.as_ref();
/// // Better just write:
/// let y: &i32 = &x;
/// ```
///
/// 实现了 [`Deref`] 的类型，可以考虑按下面的方式实现 `AsRef<T>`：
///
/// [`Deref`]: core::ops::Deref
///
/// ```
/// # use core::ops::Deref;
/// # struct SomeType;
/// # impl Deref for SomeType {
/// #     type Target = [u8];
/// #     fn deref(&self) -> &[u8] {
/// #         &[]
/// #     }
/// # }
/// impl<T> AsRef<T> for SomeType
/// where
///     T: ?Sized,
///     <SomeType as Deref>::Target: AsRef<T>,
/// {
///     fn as_ref(&self) -> &T {
///         self.deref().as_ref()
///     }
/// }
/// ```
///
/// # <a id="reflexivity"></a>自反性
///
/// 理想情况下，`AsRef` 应该是自反的，也就是说，应该有一个 `impl<T: ?Sized> AsRef<T> for T`
/// 其中的 [`as_ref`] 只是原样返回自己的参数。
/// 由于 Rust 类型系统在技术上的限制，目前*没有*提供这样的通用实现（自动适用于一整类类型的实现）：
/// 它会和另一个已有的通用实现重叠（两种实现会同时适用于同一个类型），那个实现是为
/// `&T where T: AsRef<U>` 准备的，它让 `AsRef` 能够自动解引用，参见上文“泛型实现”
/// 一节。
///
/// [`as_ref`]: AsRef::as_ref
///
/// 在需要或希望这样做的地方，必须为具体的类型 `T` 显式添加一个简单的 `AsRef<T> for T` 实现。
/// 不过要注意，`std` 里并不是所有类型都带有
/// 这样的实现，而由于孤儿规则（orphan rule，不允许外部代码为外部类型添加 trait 实现），这些实现也没法由外部代码添加。
///
/// # <a id="examples"></a>示例
///
/// 借助 trait 约束（要求传入的类型必须具备某种能力），我们可以接受不同类型的参数，只要它们能
/// 转换成指定的类型 `T`。
///
/// 例如：创建一个接受 `AsRef<str>` 的泛型函数（能适用于多种类型的函数），就表明我们
/// 想接受所有能转换成 [`&str`] 的引用作为参数。
/// 由于 [`String`] 和 [`&str`] 都实现了 `AsRef<str>`，所以这两种类型我们都能作为输入参数接受。
///
/// [`&str`]: primitive@str
/// [`Borrow`]: crate::borrow::Borrow
/// [`Eq`]: crate::cmp::Eq
/// [`Ord`]: crate::cmp::Ord
/// [`String`]: ../../std/string/struct.String.html
///
/// ```
/// fn is_hello<T: AsRef<str>>(s: T) {
///    assert_eq!("hello", s.as_ref());
/// }
///
/// let s = "hello";
/// is_hello(s);
///
/// let s = "hello".to_string();
/// is_hello(s);
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "AsRef"]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
pub const trait AsRef<T: PointeeSized>: PointeeSized {
    /// 把这个类型转换为输入类型（通常会自动推断）的共享引用（只能读取数据的引用）。
    #[stable(feature = "rust1", since = "1.0.0")]
    fn as_ref(&self) -> &T;
}

/// 用来做开销很小的“可变引用到可变引用”转换。
///
/// 这个 trait 和 [`AsRef`] 类似，但用来在可变
/// 引用之间进行转换。如果需要的转换开销很大，更好的做法是
/// 实现 [`From`]（让 `&mut T` 能转换成目标类型），或者另写一个专门的函数。
///
/// **注意：这个 trait 的实现绝不能失败**。如果转换可能失败，请
/// 改用一个专门的方法，让它返回 [`Option<T>`] 或 [`Result<T, E>`]。
///
/// # <a id="generic-implementations"></a>泛型实现
///
/// 如果内层类型是可变引用，`AsMut` 会自动解引用（自动穿过引用去找它指向的值）
/// （例如：不管 `foo` 的类型是 `&mut Foo` 还是 `&mut &mut Foo`，`foo.as_mut()` 的效果都一样）。
///
/// 注意：由于历史上的原因，上面这条目前并不是对所有
/// [能以可变方式解引用的类型][mutably dereferenceable types]都成立。例如，`foo.as_mut()` 的效果就*不会*和
/// `Box::new(foo).as_mut()` 相同。实际上，许多智能指针（能访问数据，还能处理额外任务的指针）也提供了 `as_mut` 实现，但它们只是
/// 返回一个指向[被指向的值][pointed-to value]的引用（并没有做开销很小的
/// “引用到引用”转换）。不过，不应该只是为了做可变解引用就使用 [`AsMut::as_mut`]；
/// 这种情况可以改用 [`Deref` 强制转换]['`Deref` coercion']：
///
/// [mutably dereferenceable types]: core::ops::DerefMut
/// [pointed-to value]: core::ops::Deref::Target
/// ['`Deref` coercion']: core::ops::DerefMut#mutable-deref-coercion
///
/// ```
/// let mut x = Box::new(5i32);
/// // Avoid this:
/// // let y: &mut i32 = x.as_mut();
/// // Better just write:
/// let y: &mut i32 = &mut x;
/// ```
///
/// 实现了 [`DerefMut`] 的类型，可以考虑再加上 `AsMut<T>` 的实现，写法
/// 如下：
///
/// [`DerefMut`]: core::ops::DerefMut
///
/// ```
/// # use core::ops::{Deref, DerefMut};
/// # struct SomeType;
/// # impl Deref for SomeType {
/// #     type Target = [u8];
/// #     fn deref(&self) -> &[u8] {
/// #         &[]
/// #     }
/// # }
/// # impl DerefMut for SomeType {
/// #     fn deref_mut(&mut self) -> &mut [u8] {
/// #         &mut []
/// #     }
/// # }
/// impl<T> AsMut<T> for SomeType
/// where
///     <SomeType as Deref>::Target: AsMut<T>,
/// {
///     fn as_mut(&mut self) -> &mut T {
///         self.deref_mut().as_mut()
///     }
/// }
/// ```
///
/// # <a id="reflexivity"></a>自反性
///
/// 理想情况下，`AsMut` 应该是自反的（也就是能转换成它自己），也就是说，应该有一个 `impl<T: ?Sized> AsMut<T> for T`
/// 的实现，其中的 [`as_mut`] 只是原样返回传入的参数。
/// 由于技术上的限制，目前*没有*提供这样的通用实现（自动适用于一整类类型的实现）。限制来自
/// Rust 的类型系统：它会和另一个已有的通用实现重叠（两种实现会同时适用于同一个类型），那个实现是为
/// `&mut T where T: AsMut<U>` 写的，正是它让 `AsMut` 能够自动解引用（见上文“泛型
/// 实现”一节）。
///
/// [`as_mut`]: AsMut::as_mut
///
/// `AsMut<T> for T` 这样一个简单的实现，在需要或想要它的地方，必须针对具体的类型 `T` 明确地写出来。
/// 不过要注意，`std` 里并不是所有类型都带有这样的
/// 实现，而受孤儿规则（impl 涉及的 trait 和类型，至少有一个必须是当前 crate 里定义的）限制，外部代码没法给它们补上。
///
/// # <a id="examples"></a>示例
///
/// 把 `AsMut` 用作泛型函数（能适用于多种类型的函数）的 trait 约束（要求传入的类型必须具备某种能力），我们就能接受所有
/// 能转换成 `&mut T` 类型的可变引用。和[解引用][dereference]（用引用取到它指向的值）不一样：解引用只有单一的[目标类型][target type]，
/// 而一个类型可以有多份 `AsMut` 的实现。特别是，`Vec<T>` 同时实现了
/// `AsMut<Vec<T>>` 和 `AsMut<[T]>`。
///
/// 在下面的例子里，示例函数 `caesar` 和 `null_terminate` 提供了一个泛型
/// 接口：只要一个类型能通过开销很小的“可变引用到可变引用”转换，分别变成
/// 字节切片（`[u8]`）或字节向量（`Vec<u8>`），这个接口就能用。
///
/// [dereference]: core::ops::DerefMut
/// [target type]: core::ops::Deref::Target
///
/// ```
/// struct Document {
///     info: String,
///     content: Vec<u8>,
/// }
///
/// impl<T: ?Sized> AsMut<T> for Document
/// where
///     Vec<u8>: AsMut<T>,
/// {
///     fn as_mut(&mut self) -> &mut T {
///         self.content.as_mut()
///     }
/// }
///
/// fn caesar<T: AsMut<[u8]>>(data: &mut T, key: u8) {
///     for byte in data.as_mut() {
///         *byte = byte.wrapping_add(key);
///     }
/// }
///
/// fn null_terminate<T: AsMut<Vec<u8>>>(data: &mut T) {
///     // Using a non-generic inner function, which contains most of the
///     // functionality, helps to minimize monomorphization overhead.
///     fn doit(data: &mut Vec<u8>) {
///         let len = data.len();
///         if len == 0 || data[len-1] != 0 {
///             data.push(0);
///         }
///     }
///     doit(data.as_mut());
/// }
///
/// fn main() {
///     let mut v: Vec<u8> = vec![1, 2, 3];
///     caesar(&mut v, 5);
///     assert_eq!(v, [6, 7, 8]);
///     null_terminate(&mut v);
///     assert_eq!(v, [6, 7, 8, 0]);
///     let mut doc = Document {
///         info: String::from("Example"),
///         content: vec![17, 19, 8],
///     };
///     caesar(&mut doc, 1);
///     assert_eq!(doc.content, [18, 20, 9]);
///     null_terminate(&mut doc);
///     assert_eq!(doc.content, [18, 20, 9, 0]);
/// }
/// ```
///
/// 不过要注意，API（供别人调用的接口）并不一定非得是泛型的。很多时候，直接接收 `&mut [u8]` 或
/// `&mut Vec<u8>` 这样的类型反而是更好的选择（这时调用者需要传入正确的类型）。
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "AsMut"]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
pub const trait AsMut<T: PointeeSized>: PointeeSized {
    /// 把这个类型转换为输入类型（通常会自动推断）的可变引用（可以通过它修改数据的引用）。
    #[stable(feature = "rust1", since = "1.0.0")]
    fn as_mut(&mut self) -> &mut T;
}

/// 一种“值到值”的转换，会消耗（拿走）输入的值。它是
/// [`From`] 的反向操作。
///
/// 应该避免自己去实现 [`Into`]，转而实现 [`From`]。
/// 实现了 [`From`]，就自动有了一份 [`Into`] 的实现，
/// 这要归功于标准库里的通用实现（自动适用于一整类类型的实现）。
///
/// 给泛型函数（能适用于多种类型的函数）指定 trait 约束（要求传入的类型必须具备某种能力）时，优先用 [`Into`] 而不是 [`From`]，
/// 这样才能保证只实现了 [`Into`] 的类型也可以使用。
///
/// **注意：这个 trait 的实现绝不能失败**。如果转换可能失败，请用 [`TryInto`]。
///
/// # <a id="generic-implementations"></a>泛型实现
///
/// - [`From`]`<T> for U` 成立就意味着 `Into<U> for T` 成立
/// - [`Into`] 是自反的，也就是说 `Into<T> for T` 是有实现的
///
/// # <a id="implementing-into-for-conversions-to-external-types-in-old-versions-of-rust"></a>在旧版本的 Rust 里，为了转换到外部类型而实现 [`Into`]
///
/// 在 Rust 1.41 之前，如果目标类型不属于当前 crate（包），
/// 你就没法直接实现 [`From`]。
/// 例如，看看下面这段代码：
///
/// ```
/// # #![allow(non_local_definitions)]
/// struct Wrapper<T>(Vec<T>);
/// impl<T> From<Wrapper<T>> for Vec<T> {
///     fn from(w: Wrapper<T>) -> Vec<T> {
///         w.0
///     }
/// }
/// ```
/// 在旧版本的语言里，这段代码无法通过编译，因为当时 Rust 的孤儿规则
/// 要稍微严格一些。为了绕开这个限制，你可以直接实现 [`Into`]：
///
/// ```
/// struct Wrapper<T>(Vec<T>);
/// impl<T> Into<Vec<T>> for Wrapper<T> {
///     fn into(self) -> Vec<T> {
///         self.0
///     }
/// }
/// ```
///
/// 有一点很重要：[`Into`] 并不会附带一个 [`From`] 的实现
/// （而 [`From`] 会附带 [`Into`] 的实现）。因此，你应该始终先尝试实现 [`From`]，
/// 只有在没法实现 [`From`] 时，才退而求其次去实现 [`Into`]。
///
/// # <a id="examples"></a>示例
///
/// [`String`] 实现了 [`Into`]`<`[`Vec`]`<`[`u8`]`>>`：
///
/// 要想表达“我们希望一个泛型函数（能适用于多种类型的函数）能接收所有
/// 可以转换成指定类型 `T` 的参数”，可以使用 [`Into`]`<T>` 这样的 trait 约束（要求传入的类型必须具备某种能力）。
/// 例如：函数 `is_hello` 能接收所有可以转换成
/// [`Vec`]`<`[`u8`]`>` 的参数。
///
/// ```
/// fn is_hello<T: Into<Vec<u8>>>(s: T) {
///    let bytes = b"hello".to_vec();
///    assert_eq!(bytes, s.into());
/// }
///
/// let s = "hello".to_string();
/// is_hello(s);
/// ```
///
/// [`String`]: ../../std/string/struct.String.html
/// [`Vec`]: ../../std/vec/struct.Vec.html
#[rustc_diagnostic_item = "Into"]
#[stable(feature = "rust1", since = "1.0.0")]
#[doc(search_unbox)]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
pub const trait Into<T>: Sized {
    /// 把这个类型转换为输入类型（通常会自动推断）。
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    fn into(self) -> T;
}

/// 用来做“值到值”的转换，转换时会消耗（拿走）输入的值。它是
/// [`Into`] 的反向操作。
///
/// 应该始终优先实现 `From`，而不是 [`Into`]，
/// 因为实现了 `From`，就自动有了一份 [`Into`] 的实现，
/// 这要归功于标准库里的通用实现（自动适用于一整类类型的实现）。
///
/// 只有在同时满足两个条件时才去实现 [`Into`]：你的目标版本早于 Rust 1.41，而且要转换成的类型
/// 在当前 crate（包）之外。
/// 在早期版本里，`From` 做不了这类转换，原因是 Rust 的
/// 孤儿规则（impl 涉及的 trait 和类型，至少有一个必须是当前 crate 里定义的）。
/// 更多细节见 [`Into`]。
///
/// 给泛型函数（能适用于多种类型的函数）指定 trait 约束（要求传入的类型必须具备某种能力）时，优先用 [`Into`] 而不是 [`From`]，
/// 这样才能保证只实现了 [`Into`] 的类型也可以使用。
///
/// `From` trait 在做错误处理时也非常有用。当我们写一个
/// 可能失败的函数时，返回类型一般会写成 `Result<T, E>` 这种形式。
/// `From` 能简化错误处理：它允许函数只返回一种错误类型，
/// 用这一个类型把多种不同的错误类型都包起来。更多细节见“示例”一节和[官方教程][book]，
/// 那里讲得更详细。
///
/// **注意：这个 trait 的实现绝不能失败**。`From` trait 是为完美的转换准备的。
/// 如果转换可能失败，或者并不完美，请改用 [`TryFrom`]。
///
/// # <a id="generic-implementations"></a>泛型实现
///
/// - `From<T> for U` 成立就意味着 [`Into`]`<U> for T` 成立
/// - `From` 是自反的，也就是说 `From<T> for T` 是有实现的
///
/// # <a id="when-to-implement-from"></a>什么时候该实现 `From`
///
/// 虽然哪些转换可以用
/// `From` 的实现来做，在技术上并没有限制，但大家普遍期望这些转换
/// 通常只限于下面几种：
///
/// * 转换是*不会失败的*：如果转换可能失败，就改用 [`TryFrom`]；
///   不要提供会 panic（程序报错并中断执行）的 `From` 实现。
///
/// * 转换是*无损的*：从语义（值的实际含义）上说，它不应该丢失或丢掉
///   信息。例如，`i32: From<u16>` 是存在的，因为原来的
///   值可以用 `u16: TryFrom<i32>` 恢复回来。又如 `String: From<&str>`
///   也是存在的，因为通过
///   `Deref` 就能得到和原值等价的东西。但 `From` 不能用来把 `u32` 转换成 `u16`，因为
///   这种转换没法做到无损。（这里有一点灵活余地，针对的是
///   语义上认为不相关的信息。例如，
///   `Box<[T]>: From<Vec<T>>` 是存在的，尽管它可能不会保留容量（不重新分配内存时最多能容纳的元素个数），
///   就像两个向量的容量不同，却仍然可以相等一样。）
///
/// * 转换是*保留值的*：得到的值在概念上是什么、是什么意思，
///   都和原来一样，尽管 Rust 类型和底层技术上的
///   表示方式可能不同。例如 `-1_i8 as u8` 是*无损的*，
///   因为用 `as` 转回去就能恢复原来的值，但这个转换
///   *不能*通过 `From` 来做，因为 `-1` 和 `255` 在概念上是不同的
///   值（尽管它们的二进制位在技术上完全相同）。但
///   `f32: From<i16>` *是*可用的，因为 `1_i16` 和 `1.0_f32` 在概念上是
///   同一个实数（尽管它们的二进制位在技术上很不一样）。
///   `String: From<char>` 是可用的，因为它们两个都是*文本*；但
///   `String: From<u32>` *不*可用，因为 `1`（一个数）和 `"1"`
///   （一段文本）差别太大了。（把值转换成文本这件事，是由
///   [`Display`](crate::fmt::Display) trait 负责的。）
///
/// * 转换是*显而易见的*：它是这两个类型之间唯一合理的转换。
///   否则，更好的做法是把它写成一个有名字的方法或
///   构造函数（用来创建值的函数），比如 [`str::as_bytes`] 是一个方法，整数类型则有
///   [`u32::from_ne_bytes`]、[`u32::from_le_bytes`] 和
///   [`u32::from_be_bytes`] 这样的方法，它们都不是 `From` 的实现。而
///   把一个 [`Ipv6Addr`](crate::net::Ipv6Addr)
///   包装成 [`IpAddr`](crate::net::IpAddr) 只有唯一一种合理的做法，所以 `IpAddr: From<Ipv6Addr>` 是存在的。
///
/// # <a id="examples"></a>示例
///
/// [`String`] 实现了 `From<&str>`：
///
/// 把 `&str` 显式转换成 String 的写法如下：
///
/// ```
/// let string = "hello".to_string();
/// let other_string = String::from("hello");
///
/// assert_eq!(string, other_string);
/// ```
///
/// 在做错误处理时，为你自己的错误类型实现 `From` 往往很有用。
/// 通过把底层的各种错误类型转换成我们自己定义的错误类型（由它把这些
/// 底层错误类型包起来），我们就能只返回一种错误类型，同时又不会丢失关于
/// 底层出错原因的信息。'?' 运算符会自动把底层的错误类型转换成我们
/// 自己定义的错误类型，用的就是 `From::from`。
///
/// ```
/// use std::fs;
/// use std::io;
/// use std::num;
///
/// enum CliError {
///     IoError(io::Error),
///     ParseError(num::ParseIntError),
/// }
///
/// impl From<io::Error> for CliError {
///     fn from(error: io::Error) -> Self {
///         CliError::IoError(error)
///     }
/// }
///
/// impl From<num::ParseIntError> for CliError {
///     fn from(error: num::ParseIntError) -> Self {
///         CliError::ParseError(error)
///     }
/// }
///
/// fn open_and_parse_file(file_name: &str) -> Result<i32, CliError> {
///     let mut contents = fs::read_to_string(&file_name)?;
///     let num: i32 = contents.trim().parse()?;
///     Ok(num)
/// }
/// ```
///
/// [`String`]: ../../std/string/struct.String.html
/// [`from`]: From::from
/// [book]: ../../book/ch09-00-error-handling.html
#[rustc_diagnostic_item = "From"]
#[lang = "From"]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_on_unimplemented(on(
    all(Self = "&str", T = "alloc::string::String"),
    note = "to coerce a `{T}` into a `{Self}`, use `&*` as a prefix",
))]
#[doc(search_unbox)]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
pub const trait From<T>: Sized {
    /// 把输入类型转换为这种类型。
    #[rustc_diagnostic_item = "from_fn"]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lang = "from"]
    fn from(value: T) -> Self;
}

/// 一次尝试进行的转换，它会消耗（拿走）`self`，这种转换的
/// 开销可能大，也可能小。
///
/// 写库的人通常不应该直接实现这个 trait，
/// 而应该优先实现 [`TryFrom`] trait，它更灵活，
/// 而且会免费附带一份等价的 `TryInto`
/// 实现，这要归功于
/// 标准库里的通用实现（自动适用于一整类类型的实现）。关于这一点的更多信息，见
/// [`Into`] 的文档。
///
/// 给泛型函数（能适用于多种类型的函数）指定 trait 约束（要求传入的类型必须具备某种能力）时，优先用 [`TryInto`] 而不是 [`TryFrom`]，
/// 这样才能保证只实现了 [`TryInto`] 的类型也可以使用。
///
/// # <a id="implementing-tryinto"></a>实现 `TryInto`
///
/// 实现它时受到的限制和背后的道理，与实现
/// [`Into`] 相同，细节见那里的说明。
#[rustc_diagnostic_item = "TryInto"]
#[stable(feature = "try_from", since = "1.34.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
pub const trait TryInto<T>: Sized {
    /// 转换出错时返回的类型。
    #[stable(feature = "try_from", since = "1.34.0")]
    type Error;

    /// 执行转换。
    #[stable(feature = "try_from", since = "1.34.0")]
    fn try_into(self) -> Result<T, Self::Error>;
}

/// 简单又安全的类型转换，在某些情况下可能会以受控的方式
/// 失败。它是 [`TryInto`] 的反向操作。
///
/// 当你要做的类型转换可能
/// 轻松成功、但也可能需要特殊处理时，这个 trait 就很有用。
/// 例如，想把一个 [`i64`] 转换成 [`i32`]，
/// 是没法用 [`From`] trait 做到的，因为一个 [`i64`] 可能装着
/// 一个 [`i32`] 表示不了的值，这样转换就会丢失数据。
/// 遇到这种情况，可以把 [`i64`] 截断成 [`i32`]，
/// 也可以干脆返回 [`i32::MAX`]，或者用别的办法。[`From`]
/// trait 是为完美的转换准备的，所以 `TryFrom` trait
/// 会在类型转换可能出问题时告诉程序员，并让
/// 程序员自己决定怎么处理。
///
/// # <a id="generic-implementations"></a>泛型实现
///
/// - `TryFrom<T> for U` 成立就意味着 [`TryInto`]`<U> for T` 成立
/// - [`try_from`] 是自反的，也就是说 `TryFrom<T> for T`
/// 是有实现的，而且不会失败——对下面的调用来说，关联的 `Error` 类型
/// （在 `T` 类型的值上调用 `T::try_from()`）是 [`Infallible`]。
/// 等到 [`!`] 类型稳定（成为正式可用的特性）之后，[`Infallible`] 和 [`!`] 将会
/// 是等价的。
///
/// 给泛型函数（能适用于多种类型的函数）指定 trait 约束（要求传入的类型必须具备某种能力）时，优先用 [`TryInto`] 而不是 [`TryFrom`]，
/// 这样才能保证只实现了 [`TryInto`] 的类型也可以使用。
///
/// `TryFrom<T>` 可以像下面这样实现：
///
/// ```
/// struct GreaterThanZero(i32);
///
/// impl TryFrom<i32> for GreaterThanZero {
///     type Error = &'static str;
///
///     fn try_from(value: i32) -> Result<Self, Self::Error> {
///         if value <= 0 {
///             Err("GreaterThanZero only accepts values greater than zero!")
///         } else {
///             Ok(GreaterThanZero(value))
///         }
///     }
/// }
/// ```
///
/// # <a id="examples"></a>示例
///
/// 如上所述，[`i32`] 实现了 `TryFrom<`[`i64`]`>`：
///
/// ```
/// let big_number = 1_000_000_000_000i64;
/// // Silently truncates `big_number`, requires detecting
/// // and handling the truncation after the fact.
/// let smaller_number = big_number as i32;
/// assert_eq!(smaller_number, -727379968);
///
/// // Returns an error because `big_number` is too big to
/// // fit in an `i32`.
/// let try_smaller_number = i32::try_from(big_number);
/// assert!(try_smaller_number.is_err());
///
/// // Returns `Ok(3)`.
/// let try_successful_smaller_number = i32::try_from(3);
/// assert!(try_successful_smaller_number.is_ok());
/// ```
///
/// [`try_from`]: TryFrom::try_from
#[rustc_diagnostic_item = "TryFrom"]
#[stable(feature = "try_from", since = "1.34.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
pub const trait TryFrom<T>: Sized {
    /// 转换出错时返回的类型。
    #[stable(feature = "try_from", since = "1.34.0")]
    type Error;

    /// 执行转换。
    #[stable(feature = "try_from", since = "1.34.0")]
    #[rustc_diagnostic_item = "try_from_fn"]
    fn try_from(value: T) -> Result<Self, Self::Error>;
}

////////////////////////////////////////////////////////////////////////////////
// GENERIC IMPLS
////////////////////////////////////////////////////////////////////////////////

// As lifts over &
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: PointeeSized, U: PointeeSized> AsRef<U> for &T
where
    T: [const] AsRef<U>,
{
    #[inline]
    fn as_ref(&self) -> &U {
        <T as AsRef<U>>::as_ref(*self)
    }
}

// As lifts over &mut
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: PointeeSized, U: PointeeSized> AsRef<U> for &mut T
where
    T: [const] AsRef<U>,
{
    #[inline]
    fn as_ref(&self) -> &U {
        <T as AsRef<U>>::as_ref(*self)
    }
}

// FIXME (#45742): replace the above impls for &/&mut with the following more general one:
// // As lifts over Deref
// impl<D: ?Sized + Deref<Target: AsRef<U>>, U: ?Sized> AsRef<U> for D {
//     fn as_ref(&self) -> &U {
//         self.deref().as_ref()
//     }
// }

// AsMut lifts over &mut
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: PointeeSized, U: PointeeSized> AsMut<U> for &mut T
where
    T: [const] AsMut<U>,
{
    #[inline]
    fn as_mut(&mut self) -> &mut U {
        (*self).as_mut()
    }
}

// FIXME (#45742): replace the above impl for &mut with the following more general one:
// // AsMut lifts over DerefMut
// impl<D: ?Sized + Deref<Target: AsMut<U>>, U: ?Sized> AsMut<U> for D {
//     fn as_mut(&mut self) -> &mut U {
//         self.deref_mut().as_mut()
//     }
// }

// From implies Into
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T, U> Into<U> for T
where
    U: [const] From<T>,
{
    /// 调用 `U::from(self)`。
    ///
    /// 也就是说，这个转换具体做什么，完全取决于
    /// <code>[From]&lt;T&gt; for U</code> 的实现。
    #[inline]
    #[track_caller]
    fn into(self) -> U {
        U::from(self)
    }
}

// From (and thus Into) is reflexive
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<T> for T {
    /// 原样返回参数。
    #[inline(always)]
    fn from(t: T) -> T {
        t
    }
}

// TryFrom implies TryInto
#[stable(feature = "try_from", since = "1.34.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T, U> TryInto<U> for T
where
    U: [const] TryFrom<T>,
{
    type Error = U::Error;

    #[inline]
    fn try_into(self) -> Result<U, U::Error> {
        U::try_from(self)
    }
}

// Infallible conversions are semantically equivalent to fallible conversions
// with an uninhabited error type.
#[stable(feature = "try_from", since = "1.34.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T, U> TryFrom<U> for T
where
    U: [const] Into<T>,
{
    type Error = !;

    #[inline]
    fn try_from(value: U) -> Result<Self, !> {
        Ok(U::into(value))
    }
}

////////////////////////////////////////////////////////////////////////////////
// CONCRETE IMPLS
////////////////////////////////////////////////////////////////////////////////

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> AsRef<[T]> for [T] {
    #[inline(always)]
    fn as_ref(&self) -> &[T] {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> AsMut<[T]> for [T] {
    #[inline(always)]
    fn as_mut(&mut self) -> &mut [T] {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl AsRef<str> for str {
    #[inline(always)]
    fn as_ref(&self) -> &str {
        self
    }
}

#[stable(feature = "as_mut_str_for_str", since = "1.51.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl AsMut<str> for str {
    #[inline(always)]
    fn as_mut(&mut self) -> &mut str {
        self
    }
}

#[stable(feature = "never_type", since = "1.100.0")]
#[expect(
    clippy::explicit_auto_deref,
    reason = "https://github.com/rust-lang/rust-clippy/issues/17713"
)]
impl<T: ?Sized> AsRef<T> for ! {
    fn as_ref(&self) -> &T {
        *self
    }
}

#[stable(feature = "never_type", since = "1.100.0")]
#[expect(
    clippy::explicit_auto_deref,
    reason = "https://github.com/rust-lang/rust-clippy/issues/17713"
)]
impl<T: ?Sized> AsMut<T> for ! {
    fn as_mut(&mut self) -> &mut T {
        *self
    }
}

////////////////////////////////////////////////////////////////////////////////
// THE NO-ERROR ERROR TYPE
////////////////////////////////////////////////////////////////////////////////

/// 用于表示“永远不会发生”的错误类型。
///
/// 因为它是 never 类型（“永不”类型，不会有任何值属于它）的别名，所以这个类型的值实际上根本不可能存在。
/// 对于那些使用 [`Result`] 并把错误类型作为泛型参数的泛型 API（供别人调用的接口）来说，这很有用，
/// 可以用来表明结果永远是 [`Ok`]。
///
/// 例如，[`TryFrom`] trait（返回 [`Result`] 的转换）
/// 对所有存在反向 [`Into`] 实现的类型，都有一个通用实现（自动适用于一整类类型的实现）。
///
/// ```ignore (illustrates std code, duplicating the impl in a doctest would be an error)
/// impl<T, U> TryFrom<U> for T where U: Into<T> {
///     type Error = Infallible;
///
///     fn try_from(value: U) -> Result<Self, Infallible> {
///         Ok(U::into(value))  // Never returns `Err`
///     }
/// }
/// ```
///
/// 注意：由于 [`!`]（“never”类型，即“永不”类型）已经在 Rust 1.100.0 中稳定下来，
/// 现在推荐直接使用 `!`，除非你的代码要支持更旧的 Rust 版本。`Infallible` 可能会在
/// 将来的某个 Rust 版本中被弃用（不再推荐使用）。
#[stable(feature = "convert_infallible", since = "1.34.0")]
pub type Infallible = !;
