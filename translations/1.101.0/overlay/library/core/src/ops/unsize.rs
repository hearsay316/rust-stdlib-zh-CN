use crate::marker::{PointeeSized, Unsize};

/// 一个 trait，表明这是一个指针或指针的包装，
/// 可以对它指向的东西进行无大小化。
///
/// 更多细节请看 [DST 强制转换 RFC][dst-coerce] 和 [nomicon 中关于强制转换的条目][nomicon-coerce]，
/// 它们讲得更详细。
///
/// 对于内建的指针类型，如果 `T: Unsize<U>`，指向 `T` 的指针会强制转换为指向 `U` 的指针，
/// 做法是从瘦指针转换成胖指针。
///
/// 对于自定义类型，这里的强制转换是通过把 `Foo<T>` 强制转换为 `Foo<U>` 来工作的，
/// 前提是存在一个 `CoerceUnsized<Foo<U>> for Foo<T>` 的实现。
/// 只有当 `Foo<T>` 只有一个涉及
/// `T` 的非 phantomdata 字段时，才能写这样一个实现。如果那个字段的类型是 `Bar<T>`，就必须存在一个
/// `CoerceUnsized<Bar<U>> for Bar<T>` 的实现。这个强制转换的工作方式是
/// 把 `Bar<T>` 字段强制转换为 `Bar<U>`，并填充其余的字段，
/// 它们来自 `Foo<T>`，用来创建一个 `Foo<U>`。这实际上会一路深入到一个指针
/// 字段并强制转换它。
///
/// 一般来说，对于智能指针，你会实现
/// `CoerceUnsized<Ptr<U>> for Ptr<T> where T: Unsize<U>, U: ?Sized`，并在
/// `T` 本身上加一个可选的 `?Sized` 约束。对于直接嵌入 `T` 的包装类型，
/// 例如 `Cell<T>` 和 `RefCell<T>`，你
/// 可以直接实现 `CoerceUnsized<Wrap<U>> for Wrap<T> where T: CoerceUnsized<U>`。
/// 这会让像 `Cell<Box<T>>` 这样的类型的强制转换能工作。
///
/// [`Unsize`][unsize] 用来标记那些在指针后面时可以被强制转换为 DST 的类型。
/// 它由编译器自动实现。
///
/// [dst-coerce]: https://rust-lang.github.io/rfcs/0982-dst-coercion.html
/// [unsize]: crate::marker::Unsize
/// [nomicon-coerce]: ../../nomicon/coercions.html
#[unstable(feature = "coerce_unsized", issue = "18598")]
#[lang = "coerce_unsized"]
pub trait CoerceUnsized<T: PointeeSized>: Sized {
    // Empty.
}

// &mut T -> &mut U
#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<'a, 'b: 'a, T: PointeeSized + Unsize<U>, U: PointeeSized> CoerceUnsized<&'a mut U>
    for &'b mut T
{
}
// &mut T -> &U
#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<'a, 'b: 'a, T: PointeeSized + Unsize<U>, U: PointeeSized> CoerceUnsized<&'a U> for &'b mut T {}
// &mut T -> *mut U
#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<'a, T: PointeeSized + Unsize<U>, U: PointeeSized> CoerceUnsized<*mut U> for &'a mut T {}
// &mut T -> *const U
#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<'a, T: PointeeSized + Unsize<U>, U: PointeeSized> CoerceUnsized<*const U> for &'a mut T {}

// &T -> &U
#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<'a, 'b: 'a, T: PointeeSized + Unsize<U>, U: PointeeSized> CoerceUnsized<&'a U> for &'b T {}
// &T -> *const U
#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<'a, T: PointeeSized + Unsize<U>, U: PointeeSized> CoerceUnsized<*const U> for &'a T {}

// *mut T -> *mut U
#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: PointeeSized + Unsize<U>, U: PointeeSized> CoerceUnsized<*mut U> for *mut T {}
// *mut T -> *const U
#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: PointeeSized + Unsize<U>, U: PointeeSized> CoerceUnsized<*const U> for *mut T {}

// *const T -> *const U
#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: PointeeSized + Unsize<U>, U: PointeeSized> CoerceUnsized<*const U> for *const T {}

/// `DispatchFromDyn` 用于 dyn 兼容性[^1]检查的实现中（具体来说
/// 是允许任意的 self 类型），以保证一个方法的接收者类型可以被分派。
///
/// 注意：`DispatchFromDyn` 曾一度叫作 `CoerceSized`（并且有着略有
/// 不同的解释）。
///
/// 想象我们有一个 trait 对象 `t`，它的类型是 `&dyn Tr`，其中 `Tr` 是某个 trait，它有一个方法
/// `m`，定义为 `fn m(&self);`。当调用 `t.m()` 时，接收者 `t` 是一个宽指针，但
/// `m` 的实现会期望一个窄指针作为 `&self`（一个指向具体
/// 类型的引用）。编译器必须生成一个从 trait 对象/宽指针到
/// 具体引用/窄指针的隐式转换。实现 `DispatchFromDyn` 表明这个
/// 转换是被允许的，因此实现 `DispatchFromDyn` 的类型可以安全地用作
/// 一个 dyn 兼容方法中的 self 类型。（在上面的例子中，编译器会要求
/// `DispatchFromDyn` 为 `&'a U` 实现）。
///
/// `DispatchFromDyn` 并没有指定从宽指针到窄指针的转换；这个
/// 转换是硬编码在编译器里的。要让这个转换能工作，下面的
/// 性质必须成立（也就是说，只为具有这些性质的类型实现 `DispatchFromDyn`
/// 才是安全的，这些性质也会被编译器检查）：
///
/// * 要么 `Self` 和 `T` 要么都是引用，要么都是裸指针；无论哪种情况，都有
///   相同的可变性。
/// * 要么，下面所有条件都成立
///   - `Self` 和 `T` 必须有相同的类型构造器，并且只在一个类型参数
///     形式上不同（即*被强制转换的类型*，例如，`impl DispatchFromDyn<Rc<T>> for Rc<U>` 是可以的，这个
///     单一类型参数（用 `T` 或 `U` 实例化）就是被强制转换的类型，
///     `impl DispatchFromDyn<Arc<T>> for Rc<U>` 是不可以的）。
///   - `Self` 的定义必须是一个结构体。
///   - `Self` 的定义不能是 `#[repr(packed)]` 或 `#[repr(C)]`。
///   - 除了对齐为 1 的零大小字段外，`Self` 的定义必须恰好有一个
///     字段，并且那个字段的类型必须是被强制转换的类型。此外，`Self` 的字段类型必须
///     实现 `DispatchFromDyn<F>`，其中 `F` 是 `T` 的字段类型所在的类型。
///
/// 这个 trait 的一个实现例子：
///
/// ```
/// # #![feature(dispatch_from_dyn, unsize)]
/// # use std::{ops::DispatchFromDyn, marker::Unsize};
/// # struct Rc<T: ?Sized>(std::rc::Rc<T>);
/// impl<T: ?Sized, U: ?Sized> DispatchFromDyn<Rc<U>> for Rc<T>
/// where
///     T: Unsize<U>,
/// {}
/// ```
///
/// [^1]: 以前叫作*对象安全*（object safety）。
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
#[lang = "dispatch_from_dyn"]
pub trait DispatchFromDyn<T>: Sized {
    // Empty.
}

// &T -> &U
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<'a, T: PointeeSized + Unsize<U>, U: PointeeSized> DispatchFromDyn<&'a U> for &'a T {}
// &mut T -> &mut U
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<'a, T: PointeeSized + Unsize<U>, U: PointeeSized> DispatchFromDyn<&'a mut U> for &'a mut T {}
// *const T -> *const U
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<T: PointeeSized + Unsize<U>, U: PointeeSized> DispatchFromDyn<*const U> for *const T {}
// *mut T -> *mut U
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<T: PointeeSized + Unsize<U>, U: PointeeSized> DispatchFromDyn<*mut U> for *mut T {}
