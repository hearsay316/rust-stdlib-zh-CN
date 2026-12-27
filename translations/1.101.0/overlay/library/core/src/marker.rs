//! 一些基础 trait（primitive trait，规定类型需提供哪些能力的约定）和类型，它们用来表示类型的基本性质。
//!
//! Rust 的类型可以按照
//! 自身的固有性质，用多种有用的方式来分类。这些分类
//! 用 trait 来表示。

#![stable(feature = "rust1", since = "1.0.0")]

mod variance;

#[unstable(feature = "phantom_variance_markers", issue = "135806")]
pub use self::variance::{
    PhantomContravariant, PhantomContravariantLifetime, PhantomCovariant, PhantomCovariantLifetime,
    PhantomInvariant, PhantomInvariantLifetime, Variance, variance,
};
use crate::cell::UnsafeCell;
use crate::clone::TrivialClone;
use crate::cmp;
use crate::fmt::Debug;
use crate::hash::{Hash, Hasher};
use crate::pin::UnsafePinned;

// NOTE: for consistent error messages between `core` and `minicore`, all `diagnostic` attributes
// should be replicated exactly in `minicore` (if `minicore` defines the item).

/// 同时为多个类型实现某个给定的标记 trait（没有任何方法，只是给类型贴个标签）。
///
/// 基本语法如下：
/// ```ignore private macro
/// marker_impls! { MarkerTrait for u8, i8 }
/// ```
/// 也可以实现 `unsafe` trait
/// ```ignore private macro
/// marker_impls! { unsafe MarkerTrait for u8, i8 }
/// ```
/// 给所有的实现（impl）都加上属性：
/// ```ignore private macro
/// marker_impls! {
///     #[allow(lint)]
///     #[unstable(feature = "marker_trait", issue = "none")]
///     MarkerTrait for u8, i8
/// }
/// ```
/// 还可以使用泛型（让代码适用于多种类型）：
/// ```ignore private macro
/// marker_impls! {
///     MarkerTrait for
///         u8, i8,
///         {T: PointeeSized} *const T,
///         {T: PointeeSized} *mut T,
///         {T: MarkerTrait} PhantomData<T>,
///         u32,
/// }
/// ```
macro marker_impls {
    ( $(#[$($meta:tt)*])* $Trait:ident for $({$($bounds:tt)*})? $T:ty $(, $($rest:tt)*)? ) => {
        $(#[$($meta)*])* impl< $($($bounds)*)? > $Trait for $T {}
        marker_impls! { $(#[$($meta)*])* $Trait for $($($rest)*)? }
    },
    ( $(#[$($meta:tt)*])* $Trait:ident for ) => {},

    ( $(#[$($meta:tt)*])* unsafe $Trait:ident for $({$($bounds:tt)*})? $T:ty $(, $($rest:tt)*)? ) => {
        $(#[$($meta)*])* unsafe impl< $($($bounds)*)? > $Trait for $T {}
        marker_impls! { $(#[$($meta)*])* unsafe $Trait for $($($rest)*)? }
    },
    ( $(#[$($meta:tt)*])* unsafe $Trait:ident for ) => {},
}

/// 可以跨越线程边界传递的类型，也就是能从一个线程交给另一个线程的类型。
///
/// 编译器认定某个类型合适时，就会
/// 自动为它实现这个 trait。
///
/// 非 `Send` 类型的一个例子是引用计数（reference counting，记录有多少个指针指向同一个值）指针
/// [`rc::Rc`][`Rc`]。如果两个线程试图克隆 [`Rc`]，而它们指向的是同一个
/// 引用计数值，那么两个线程可能会同时去更新引用计数，
/// 这是[未定义行为][ub]（Rust 不规定会发生什么），因为 [`Rc`] 没有使用原子操作
/// （原子操作指不会被其他线程打断的操作）。它的近亲 [`sync::Arc`][arc] 确实使用了原子操作（这会带来
/// 一些开销），所以它是 `Send`。
///
/// 更多细节请参见 [Nomicon](../../nomicon/send-and-sync.html) 和 [`Sync`] trait。
///
/// [`Rc`]: ../../std/rc/struct.Rc.html
/// [arc]: ../../std/sync/struct.Arc.html
/// [ub]: ../../reference/behavior-considered-undefined.html
#[stable(feature = "rust1", since = "1.0.0")]
#[lang = "send"]
#[rustc_diagnostic_item = "Send"]
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot be sent between threads safely",
    label = "`{Self}` cannot be sent between threads safely"
)]
pub unsafe auto trait Send {
    // empty.
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PointeeSized> !Send for *const T {}
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PointeeSized> !Send for *mut T {}

// Most instances arise automatically, but this instance is needed to link up `T: Sync` with
// `&T: Send` (and it also removes the unsound default instance `T Send` -> `&T: Send` that would
// otherwise exist).
#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: Sync + PointeeSized> Send for &T {}

/// 大小固定不变、并且在编译时就已知的类型。
///
/// 所有类型参数都隐式地带有一个 `Sized` 约束（对类型参数提出的条件）。如果不合适，可以用特殊语法
/// `?Sized` 去掉这个约束。
///
/// ```
/// # #![allow(dead_code)]
/// struct Foo<T>(T);
/// struct Bar<T: ?Sized>(T);
///
/// // struct FooUse(Foo<[i32]>); // error: Sized is not implemented for [i32]
/// struct BarUse(Bar<[i32]>); // OK
/// ```
///
/// 唯一的例外是 trait 隐式拥有的 `Self` 类型。trait 本身
/// 并没有隐式的 `Sized` 约束，因为这和 [trait 对象（像 dyn Trait 这样，只说明值满足哪些约定的类型）][trait object] 不兼容：
/// 按定义，trait 必须能和所有可能的实现者配合工作，
/// 所以这些实现者可以是任意大小。
///
/// 虽然 Rust 允许你把 `Sized` 绑定到一个 trait 上，但你以后
/// 就不能用这个 trait 来构成 trait 对象了：
///
/// ```
/// # #![allow(unused_variables)]
/// trait Foo { }
/// trait Bar: Sized { }
///
/// struct Impl;
/// impl Foo for Impl { }
/// impl Bar for Impl { }
///
/// let x: &dyn Foo = &Impl;    // OK
/// // let y: &dyn Bar = &Impl; // error: the trait `Bar` cannot be made into an object
/// ```
///
/// [trait object]: ../../book/ch17-02-trait-objects.html
#[doc(alias = "?", alias = "?Sized")]
#[stable(feature = "rust1", since = "1.0.0")]
#[lang = "sized"]
#[diagnostic::on_unimplemented(
    message = "the size for values of type `{Self}` cannot be known at compilation time",
    label = "doesn't have a size known at compile-time"
)]
#[fundamental] // for Default, for example, which requires that `[T]: !Default` be evaluatable
#[rustc_specialization_trait]
#[rustc_deny_explicit_impl]
#[rustc_dyn_incompatible_trait]
// `Sized` being coinductive, despite having supertraits, is okay as there are no user-written impls,
// and we know that the supertraits are always implemented if the subtrait is just by looking at
// the builtin impls.
#[rustc_coinductive]
pub trait Sized: MetaSized {
    // Empty.
}

/// 大小可以根据指针的元数据（地址之外的补充信息）确定的类型。
#[unstable(feature = "sized_hierarchy", issue = "144404")]
#[lang = "meta_sized"]
#[diagnostic::on_unimplemented(
    message = "the size for values of type `{Self}` cannot be known",
    label = "doesn't have a known size"
)]
#[fundamental]
#[rustc_specialization_trait]
#[rustc_deny_explicit_impl]
// `MetaSized` being coinductive, despite having supertraits, is okay for the same reasons as
// `Sized` above.
#[rustc_coinductive]
pub trait MetaSized: PointeeSized {
    // Empty
}

/// 可能有固定大小、也可能没有的类型。
#[unstable(feature = "sized_hierarchy", issue = "144404")]
#[lang = "pointee_sized"]
#[diagnostic::on_unimplemented(
    message = "values of type `{Self}` may or may not have a size",
    label = "may or may not have a known size"
)]
#[fundamental]
#[rustc_specialization_trait]
#[rustc_deny_explicit_impl]
#[rustc_coinductive]
pub trait PointeeSized {
    // Empty
}

/// 可以被“去掉固定大小”（unsize）、转成动态大小类型（dynamically sized type，大小要到运行时才知道的类型）的类型。
///
/// 例如，定长的数组类型 `[i8; 2]` 实现了 `Unsize<[i8]>` 和
/// `Unsize<dyn fmt::Debug>`。
///
/// `Unsize` 的所有实现都由编译器自动提供。
/// 这些实现包括：
///
/// - 数组 `[T; N]` 实现 `Unsize<[T]>`。
/// - 一个类型实现 `Unsize<dyn Trait + 'a>`，需要同时满足以下所有条件：
///   - 这个类型实现了 `Trait`。
///   - `Trait` 是 dyn 兼容的（dyn-compatible，意思是它可以当作 dyn Trait 这样的类型来使用）[^1]。
///   - 这个类型有固定大小。
///   - 这个类型比 `'a` 活得更久。
/// - trait 对象 `dyn TraitA + AutoA... + 'a` 实现 `Unsize<dyn TraitB + AutoB... + 'b>`，
///    需要同时满足以下所有条件：
///   - `TraitB` 是 `TraitA` 的父 trait（supertrait，要实现某个 trait 就必须先实现的那种 trait）。
///   - `AutoB...` 是 `AutoA...` 的子集（一个大集合里的一部分）。
///   - `'a` 比 `'b` 活得更久。
/// - 结构体 `Foo<..., T1, ..., Tn, ...>` 实现 `Unsize<Foo<..., U1, ..., Un, ...>>`，
///   其中可以改换任意多个（类型和常量）参数，前提是以下所有条件
///   都得到满足：
///   - 只有 `Foo` 的最后一个字段的类型用到了参数 `T1`、...、`Tn`。
///   - 结构体的所有其他参数都保持相同。
///   - `Field<T1, ..., Tn>: Unsize<Field<U1, ..., Un>>`，其中 `Field<...>` 表示结构体
///     最后一个字段的实际类型。
///
/// `Unsize` 要和 [`ops::CoerceUnsized`] 配合使用，才能让
/// [`Rc`] 这类“用户自定义”的容器装得下动态大小
/// 类型（DST，大小要到运行时才知道的类型）。更多细节请看 [DST 强制转换 RFC（改进提案文档）][RFC982] 和 [Nomicon 中讲强制转换（coercion，即自动换成相容的类型）的条目][nomicon-coerce]，
/// 那里有更详细的说明。
///
/// [`ops::CoerceUnsized`]: crate::ops::CoerceUnsized
/// [`Rc`]: ../../std/rc/struct.Rc.html
/// [RFC982]: https://rust-lang.github.io/rfcs/0982-dst-coercion.html
/// [nomicon-coerce]: ../../nomicon/coercions.html
/// [^1]: 以前叫做*对象安全*（object safe）。
#[unstable(feature = "unsize", issue = "18598")]
#[lang = "unsize"]
#[rustc_deny_explicit_impl]
#[rustc_dyn_incompatible_trait]
pub trait Unsize<T: PointeeSized>: PointeeSized {
    // Empty.
}

/// 在模式匹配中使用常量时，其类型必须实现的 trait（规定一个类型要具备哪些能力的约定）。
///
/// 常量只有在同时满足下面两个条件时才能用作模式：(a) 常量的类型实现了
/// `PartialEq`；(b) 把常量的值当成模式来解释时，效果
/// 等价于调用 `PartialEq`。这样才能保证，用作模式的常量不会
/// 以出人意料的方式暴露内部实现细节，也
/// 不会带来 semver（语义化版本兼容性）方面的隐患。
///
/// 这个 trait 保证了条件 (b)。
/// 任何用 derive（派生，让编译器自动生成实现代码）得到 `PartialEq` 实现的类型，都会自动实现这个 trait。
///
/// 这个 trait 目前还不稳定。实现它，是类型的作者用来明确允许
/// 比较该类型的常量值的一种办法；这种比较会递归地（一层层往下）比较所有字段，
/// 包括私有字段，哪怕这样做的行为和 `PartialEq` 不一样。这就会让
/// 以后再给类型添加新的私有字段，变成破坏 semver 兼容性的改动。
#[unstable(feature = "structural_match", issue = "31434")]
#[diagnostic::on_unimplemented(message = "the type `{Self}` does not `#[derive(PartialEq)]`")]
#[lang = "structural_peq"]
pub trait StructuralPartialEq {
    // Empty.
}

marker_impls! {
    #[unstable(feature = "structural_match", issue = "31434")]
    StructuralPartialEq for
        usize, u8, u16, u32, u64, u128,
        isize, i8, i16, i32, i64, i128,
        bool,
        char,
        str /* Technically requires `[u8]: StructuralPartialEq` */,
        (),
        {T, const N: usize} [T; N],
        {T} [T],
        {T: PointeeSized} &T,
}

/// 这样一类类型：它的值只要照抄一遍二进制位（bit），就能复制出一份来。
///
/// 默认情况下，变量绑定具有“移动语义”（move semantics）。
/// 换句话说：
///
/// ```
/// #[derive(Debug)]
/// struct Foo;
///
/// let x = Foo;
///
/// let y = x;
///
/// // `x` has moved into `y`, and so cannot be used
///
/// // println!("{x:?}"); // error: use of moved value
/// ```
///
/// 不过，如果一个类型实现了 `Copy`，它就改为具有“复制语义”（copy semantics）：
///
/// ```
/// // We can derive a `Copy` implementation. `Clone` is also required, as it's
/// // a supertrait of `Copy`.
/// #[derive(Debug, Copy, Clone)]
/// struct Foo;
///
/// let x = Foo;
///
/// let y = x;
///
/// // `y` is a copy of `x`
///
/// println!("{x:?}"); // A-OK!
/// ```
///
/// 有一点很重要：在这两个例子里，唯一的区别就是赋值之后
/// 还允不允许你访问 `x`。在底层，复制和移动
/// 都可能导致内存里的位被复制一遍，不过这一步有时会被优化掉（编译器直接省去）。
///
/// ## <a id="how-can-i-implement-copy"></a>我该如何实现 `Copy`？
///
/// 给你的类型实现 `Copy` 有两种办法。最简单的一种是用 `derive`：
///
/// ```
/// #[derive(Copy, Clone)]
/// struct MyStruct;
/// ```
///
/// 你也可以手动实现 `Copy` 和 `Clone`：
///
/// ```
/// struct MyStruct;
///
/// impl Copy for MyStruct { }
///
/// impl Clone for MyStruct {
///     fn clone(&self) -> MyStruct {
///         *self
///     }
/// }
/// ```
///
/// 这两种做法之间有一个小小的区别。用 `derive` 的方式还会给类型参数加上 `Copy`
/// 约束（bound，也就是要求类型参数必须满足的条件）：
///
/// ```
/// #[derive(Clone)]
/// struct MyStruct<T>(T);
///
/// impl<T: Copy> Copy for MyStruct<T> { }
/// ```
///
/// 但这并不总是你想要的。比如，共享引用（`&T`，可以同时存在多个的只读引用）不管
/// `T` 是不是 `Copy` 都可以复制。同样，含有 [`PhantomData`] 这类标记的泛型结构体
/// 也有可能通过按位复制来得到一份副本。
///
/// ## <a id="whats-the-difference-between-copy-and-clone"></a>`Copy` 和 `Clone` 有什么区别？
///
/// 复制是隐式发生的，比如作为赋值 `y = x` 的一部分。而
/// `Copy` 的行为不能重载（不能由你自己改写它的做法）；它永远只是简单的按位复制。
///
/// 克隆则是一个明确的动作：`x.clone()`。[`Clone`] 的实现
/// 可以提供安全地复制值所需要的、针对具体类型的任何行为。例如，
/// 为 [`String`] 实现的 [`Clone`] 需要复制指针所指向的那个字符串
/// 缓冲区，它位于堆（程序运行时按需申请内存的区域）上。如果只是对 [`String`] 的值做简单的按位复制，那只会复制
/// 指针，日后就会导致重复释放（同一块内存被释放两次）。因为这个原因，[`String`] 实现了 [`Clone`]，
/// 但没有实现 `Copy`。
///
/// [`Clone`] 是 `Copy` 的父 trait（supertrait，要实现后者就必须先实现它），所以凡是 `Copy` 的类型都必须同时实现
/// [`Clone`]。如果一个类型是 `Copy`，那么它的 [`Clone`] 实现只需要返回 `*self`
/// （见上面的例子）。
///
/// ## <a id="when-can-my-type-be-copy"></a>我的类型什么时候可以是 `Copy`？
///
/// 如果一个类型的所有组成部分都实现了 `Copy`，这个类型就可以实现 `Copy`。比如，下面这个
/// 结构体就可以是 `Copy`：
///
/// ```
/// # #[allow(dead_code)]
/// #[derive(Copy, Clone)]
/// struct Point {
///    x: i32,
///    y: i32,
/// }
/// ```
///
/// 结构体可以是 `Copy`，而 [`i32`] 是 `Copy`，所以 `Point` 有资格成为 `Copy`。
/// 作为对比，再看看
///
/// ```
/// # #![allow(dead_code)]
/// # struct Point;
/// struct PointList {
///     points: Vec<Point>,
/// }
/// ```
///
/// 结构体 `PointList` 不能实现 `Copy`，因为 [`Vec<T>`] 不是 `Copy`。如果我们
/// 试着用 derive（派生，让编译器自动生成实现代码）得到 `Copy` 的实现，就会得到一个错误：
///
/// ```text
/// the trait `Copy` cannot be implemented for this type; field `points` does not implement `Copy`
/// ```
///
/// 共享引用（`&T`）也是 `Copy`，所以一个类型可以是 `Copy`，即使它存放的是
/// `T` 这种 *不是* `Copy` 的类型的共享引用。来看看下面这个结构体，
/// 它可以实现 `Copy`，因为它只持有一个 *共享引用*，指向我们上面那个不是 `Copy` 的
/// 类型 `PointList`：
///
/// ```
/// # #![allow(dead_code)]
/// # struct PointList;
/// #[derive(Copy, Clone)]
/// struct PointListWrapper<'a> {
///     point_list_ref: &'a PointList,
/// }
/// ```
///
/// ## <a id="when-cant-my-type-be-copy"></a>我的类型什么时候 *不能* 是 `Copy`？
///
/// 有些类型没法安全地复制。比如，复制 `&mut T` 会造出一个带别名（aliasing，即有别的引用也指向同一处数据）的
/// 可变引用。复制 [`String`] 则会让两份值都负有管理
/// [`String`] 缓冲区的责任，最终导致重复释放。
///
/// 把后一种情况推广开来：任何实现了 [`Drop`] 的类型都不能是 `Copy`，因为它
/// 还管理着自己那 [`size_of::<T>`] 个字节以外的某些资源。
///
/// 如果你试着给一个含有非 `Copy` 数据的结构体或枚举实现 `Copy`，就会
/// 得到错误 [E0204]。
///
/// [E0204]: ../../error_codes/E0204.html
///
/// ## <a id="when-should-my-type-be-copy"></a>我的类型什么时候 *应该* 是 `Copy`？
///
/// 一般来说，如果你的类型 _能够_ 实现 `Copy`，那就应该实现。不过要记住，
/// 实现 `Copy` 这件事是你的类型对外公开的 API（应用程序接口，也就是别人使用你的类型时可以依赖的东西）的一部分。如果这个类型将来可能
/// 变成非 `Copy` 的，那么现在先不写 `Copy` 的实现，可能是明智的做法，为的是
/// 避免以后做出破坏兼容性的 API 改动。
///
/// ## <a id="additional-implementors"></a>额外的实现者
///
/// 除了[下面列出的实现者][impls]以外，
/// 下面这些类型也实现了 `Copy`：
///
/// * 函数项类型（也就是为每个函数各自定义的、互不相同的类型）
/// * 函数指针类型（例如 `fn() -> i32`）
/// * 闭包类型，前提是它们没有从环境中捕获（把外面的变量记下来供自己使用）任何值，
///   或者捕获到的所有值本身都实现了 `Copy`。
///   注意，通过共享引用捕获的变量总是实现 `Copy`
///   （即使被引用的那个值没有实现），
///   而通过可变引用捕获的变量则从不实现 `Copy`。
///
/// [`Vec<T>`]: ../../std/vec/struct.Vec.html
/// [`String`]: ../../std/string/struct.String.html
/// [`size_of::<T>`]: size_of
/// [impls]: #implementors
#[stable(feature = "rust1", since = "1.0.0")]
#[lang = "copy"]
#[rustc_diagnostic_item = "Copy"]
pub trait Copy: Clone {
    // Empty.
}

/// 派生宏（自动生成实现的宏），用于生成 `Copy` trait 的实现。
#[rustc_builtin_macro]
#[stable(feature = "builtin_macro_prelude", since = "1.38.0")]
#[allow_internal_unstable(core_intrinsics, derive_clone_copy_internals)]
pub macro Copy($item:item) {
    /* compiler built-in */
}

// Implementations of `Copy` for primitive types.
//
// Implementations that cannot be described in Rust
// are implemented in `traits::SelectionContext::copy_clone_conditions()`
// in `rustc_trait_selection`.
marker_impls! {
    #[stable(feature = "rust1", since = "1.0.0")]
    Copy for
        usize, u8, u16, u32, u64, u128,
        isize, i8, i16, i32, i64, i128,
        f16, f32, f64, f128,
        bool, char,
        {T: PointeeSized} *const T,
        {T: PointeeSized} *mut T,

}

#[stable(feature = "never_type", since = "1.100.0")]
impl Copy for ! {}

/// 共享引用可以复制，但可变引用 *不能*！
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PointeeSized> Copy for &T {}

/// 标记 trait（没有任何方法，只是给类型贴个标签），标出那些可以用在联合体（union，多个字段共用同一块内存的类型）的字段中，
/// 以及 unsafe 绑定器（binder）类型中的类型。
///
/// 为以下类型实现了它：
/// * 对所有的 `T`：`&T`、`&mut T`，
/// * 对所有的 `T`：`ManuallyDrop<T>`，
/// * 元素实现了 `BikeshedGuaranteedNoDrop` 的元组（tuple，把几个值按顺序打包成一组）和数组，
/// * 除此之外，所有实现了 `Copy` 的类型。
///
/// 值得注意的是，出于 semver（语义化版本兼容性）方面的原因，这里并没有包括所有
/// 可以“平凡析构”（trivially destructible，销毁时不需要做任何事）的类型。
///
/// 这个名字目前只是暂定的。这个 trait 唯一的作用，就是反映出
/// 出于字段有效性方面的考虑，允许用在联合体里的那一组类型。
#[unstable(feature = "bikeshed_guaranteed_no_drop", issue = "none")]
#[lang = "bikeshed_guaranteed_no_drop"]
#[rustc_deny_explicit_impl]
#[rustc_dyn_incompatible_trait]
#[doc(hidden)]
pub trait BikeshedGuaranteedNoDrop {}

/// 这样一类类型：在多个线程之间共享它的引用是安全的。
///
/// 只要编译器认定这样做合适，就会
/// 自动实现这个 trait（规定一个类型要具备哪些能力的约定）。
///
/// 精确的定义是：某个类型 `T` 是 [`Sync`]，当且仅当 `&T` 是
/// [`Send`]。换句话说，就是不存在任何出现
/// [未定义行为（Rust 不规定会发生什么）][ub]（包括数据竞争，即多个线程同时访问同一处内存且至少有一方在写）的可能——只要是在线程之间传递
/// `&T` 引用。
///
/// 正如大家所料，像 [`u8`] 和 [`f64`] 这样的基本类型（primitive types）
/// 都是 [`Sync`]，由它们组成的简单聚合类型（把多个值放在一起组成的类型）也是，
/// 比如元组、结构体和枚举。基本的 [`Sync`] 类型
/// 还包括 `&T` 这类“不可变”类型，以及那些具有简单的
/// 继承可变性（inherited mutability，它能不能修改取决于它里面的各个字段能不能修改）的类型，比如 [`Box<T>`][box]、[`Vec<T>`][vec]，还有
/// 大多数其他的集合类型。（泛型参数本身必须是 [`Sync`]，
/// 它所在的容器才会是 [`Sync`]。）
///
/// 由这个定义可以推出一个有点出乎意料的结果：`&mut T`
/// 是 `Sync`（前提是 `T` 是 `Sync`），尽管看起来这样好像会
/// 允许未同步的（没有用锁等工具协调各线程的）修改。诀窍在于，放在共享引用后面的可变
/// 引用（也就是 `& &mut T`）
/// 会变成只读的，就好像它是 `& &T` 一样。所以不存在
/// 发生数据竞争的风险。
///
/// 下面简短总结一下 [`Sync`] 和 [`Send`] 跟引用之间的关系：
/// * `&T` 是 [`Send`]，当且仅当 `T` 是 [`Sync`]
/// * `&mut T` 是 [`Send`]，当且仅当 `T` 是 [`Send`]
/// * `&T` 和 `&mut T` 是 [`Sync`]，当且仅当 `T` 是 [`Sync`]
///
/// 不是 `Sync` 的类型，是那些以线程不安全（多个线程同时用可能出问题）的方式带有“内部
/// 可变性”（interior mutability，通过共享引用也能修改内部数据）的类型，比如 [`Cell`][cell]
/// 和 [`RefCell`][refcell]。这些类型允许
/// 即使通过不可变的共享引用，也能修改
/// 自己的内容。例如，[`Cell<T>`][cell] 的 `set` 方法接收的是 `&self`，所以它只需要
/// 一个共享引用 [`&Cell<T>`][cell]。这个方法不做任何
/// 同步，因此 [`Cell`][cell] 不能是 `Sync`。
///
/// 非 `Sync` 类型的另一个例子是引用计数
/// （reference counting，记录着当前有几个指针指向同一份数据）指针 [`Rc`][rc]。只要拿到任意一个引用 [`&Rc<T>`][rc]，你就能克隆出
/// 一个新的 [`Rc<T>`][rc]，而这一步是以非原子（non-atomic，没有做成不可分割的一步）的方式修改引用计数。
///
/// 如果确实需要线程安全的内部可变性，
/// Rust 提供了[原子数据类型][atomic data types]，还提供了显式加锁的手段，也就是通过
/// [`sync::Mutex`][mutex] 和 [`sync::RwLock`][rwlock]。这些类型
/// 能保证任何修改都不会引起数据竞争，因此这些类型
/// 都是 `Sync`。同样，[`sync::Arc`][arc] 提供了一个线程安全的
/// 对应物，它对应的就是 [`Rc`][rc]。
///
/// 任何带有内部可变性的类型，都必须用
/// [`cell::UnsafeCell`][unsafecell] 把那些
/// 可以通过共享引用来修改的值包起来。不这样做就是
/// [未定义行为][ub]。例如，用 [`transmute`][transmute] 把类型从
/// `&T` 转换成 `&mut T` 是不合法的。
///
/// 关于 `Sync` 的更多细节，请看 [Nomicon][nomicon-send-and-sync]。
///
/// [box]: ../../std/boxed/struct.Box.html
/// [vec]: ../../std/vec/struct.Vec.html
/// [cell]: crate::cell::Cell
/// [refcell]: crate::cell::RefCell
/// [rc]: ../../std/rc/struct.Rc.html
/// [arc]: ../../std/sync/struct.Arc.html
/// [atomic data types]: crate::sync::atomic
/// [mutex]: ../../std/sync/struct.Mutex.html
/// [rwlock]: ../../std/sync/struct.RwLock.html
/// [unsafecell]: crate::cell::UnsafeCell
/// [ub]: ../../reference/behavior-considered-undefined.html
/// [transmute]: crate::mem::transmute
/// [nomicon-send-and-sync]: ../../nomicon/send-and-sync.html
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "Sync"]
#[lang = "sync"]
#[rustc_on_unimplemented(
    on(
        Self = "core::cell::once::OnceCell<T>",
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::OnceLock` instead"
    ),
    on(
        Self = "core::cell::Cell<u8>",
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` or `std::sync::atomic::AtomicU8` instead",
    ),
    on(
        Self = "core::cell::Cell<u16>",
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` or `std::sync::atomic::AtomicU16` instead",
    ),
    on(
        Self = "core::cell::Cell<u32>",
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` or `std::sync::atomic::AtomicU32` instead",
    ),
    on(
        Self = "core::cell::Cell<u64>",
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` or `std::sync::atomic::AtomicU64` instead",
    ),
    on(
        Self = "core::cell::Cell<usize>",
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` or `std::sync::atomic::AtomicUsize` instead",
    ),
    on(
        Self = "core::cell::Cell<i8>",
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` or `std::sync::atomic::AtomicI8` instead",
    ),
    on(
        Self = "core::cell::Cell<i16>",
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` or `std::sync::atomic::AtomicI16` instead",
    ),
    on(
        Self = "core::cell::Cell<i32>",
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` or `std::sync::atomic::AtomicI32` instead",
    ),
    on(
        Self = "core::cell::Cell<i64>",
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` or `std::sync::atomic::AtomicI64` instead",
    ),
    on(
        Self = "core::cell::Cell<isize>",
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` or `std::sync::atomic::AtomicIsize` instead",
    ),
    on(
        Self = "core::cell::Cell<bool>",
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` or `std::sync::atomic::AtomicBool` instead",
    ),
    on(
        all(
            Self = "core::cell::Cell<T>",
            not(Self = "core::cell::Cell<u8>"),
            not(Self = "core::cell::Cell<u16>"),
            not(Self = "core::cell::Cell<u32>"),
            not(Self = "core::cell::Cell<u64>"),
            not(Self = "core::cell::Cell<usize>"),
            not(Self = "core::cell::Cell<i8>"),
            not(Self = "core::cell::Cell<i16>"),
            not(Self = "core::cell::Cell<i32>"),
            not(Self = "core::cell::Cell<i64>"),
            not(Self = "core::cell::Cell<isize>"),
            not(Self = "core::cell::Cell<bool>")
        ),
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock`",
    ),
    on(
        Self = "core::cell::RefCell<T>",
        note = "if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` instead",
    ),
    message = "`{Self}` cannot be shared between threads safely",
    label = "`{Self}` cannot be shared between threads safely"
)]
pub unsafe auto trait Sync {
    // FIXME(estebank): once support to add notes in `rustc_on_unimplemented`
    // lands in beta, and it has been extended to check whether a closure is
    // anywhere in the requirement chain, extend it as such (#48534):
    // ```
    // on(
    //     closure,
    //     note="`{Self}` cannot be shared safely, consider marking the closure `move`"
    // ),
    // ```

    // Empty
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PointeeSized> !Sync for *const T {}
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PointeeSized> !Sync for *mut T {}

/// 一种零大小类型（自身不占内存的类型），用来标记那些“表现得好像”自己拥有一个 `T` 的东西。
///
/// 给你的类型加上一个 `PhantomData<T>` 字段，就是在告诉编译器：你的
/// 类型表现得好像存着一个类型为 `T` 的值，尽管它其实
/// 并没有存。在推算某些安全性属性时，会用到这条信息。
///
/// 关于怎样使用 `PhantomData<T>` 的更深入的讲解，请看
/// [Nomicon](../../nomicon/phantom-data.html)。
///
/// # <a id="a-ghastly-note-"></a>一条吓人的注记 👻👻👻
///
/// 尽管 `PhantomData` 和“幽灵类型”（phantom types）的名字都很吓人，但它们只是
/// 有关系，但并不完全相同。幽灵类型参数指的就是一个
/// 从未被使用的类型参数。在 Rust 里，这常常会让编译器
/// 抱怨（报错），而解决办法就是借助 `PhantomData` 添加一个“假”的用处。
///
/// # <a id="examples"></a>示例
///
/// ## <a id="unused-lifetime-parameters"></a>没用到的生命周期参数
///
/// `PhantomData` 最常见的用途，也许就是用在一个带有
/// 没用到的生命周期参数（lifetime parameter，标明数据能存活多久的参数）的结构体上，这通常出现在某些 unsafe 代码里。比如，
/// 下面这个结构体 `Slice` 有两个 `*const T` 类型的指针，
/// 大概指向某个地方的一个数组：
///
/// ```compile_fail,E0392
/// struct Slice<'a, T> {
///     start: *const T,
///     end: *const T,
/// }
/// ```
///
/// 这里的意图是：底层的数据只在一个生命周期内有效，即
/// 生命周期 `'a`，所以 `Slice` 不应该比 `'a` 活得更久。然而，这个
/// 意图并没有在代码里表达出来，因为代码里没有用到
/// 生命周期 `'a` 的任何地方，于是也就不清楚它约束的是哪些数据。
/// 我们可以纠正这一点，办法是告诉编译器，让它表现得 *就像*
/// `Slice` 结构体里含有一个引用 `&'a T` 一样：
///
/// ```
/// use std::marker::PhantomData;
///
/// # #[allow(dead_code)]
/// struct Slice<'a, T> {
///     start: *const T,
///     end: *const T,
///     phantom: PhantomData<&'a T>,
/// }
/// ```
///
/// 这样又会顺带推导出生命周期约束 `T: 'a`，它表示
/// `T` 里的任何引用在整个生命周期 `'a` 内都有效。
///
/// 初始化 `Slice` 的时候，你只需要提供值
/// `PhantomData`，作为字段 `phantom` 的值：
///
/// ```
/// # #![allow(dead_code)]
/// # use std::marker::PhantomData;
/// # struct Slice<'a, T> {
/// #     start: *const T,
/// #     end: *const T,
/// #     phantom: PhantomData<&'a T>,
/// # }
/// fn borrow_vec<T>(vec: &Vec<T>) -> Slice<'_, T> {
///     let ptr = vec.as_ptr();
///     Slice {
///         start: ptr,
///         end: unsafe { ptr.add(vec.len()) },
///         phantom: PhantomData,
///     }
/// }
/// ```
///
/// ## <a id="unused-type-parameters"></a>没用到的类型参数
///
/// 有时你会遇到这样的情况：你有一些没用到的类型参数，它们
/// 指明结构体和哪种类型的数据“绑定”在一起，尽管那种
/// 数据实际上并不在结构体里。下面是一个
/// 在 [FFI]（外部函数接口，让 Rust 和其他语言写的代码互相调用）中出现的例子。外部接口使用
/// `*mut ()` 类型的句柄（handle，用来指代某个值的小标记）来指代不同
/// 类型的 Rust 值。我们用一个幽灵类型参数来记录对应的 Rust 类型，把它放在
/// 结构体 `ExternalResource` 上，这个结构体包装了一个句柄。
///
/// [FFI]: ../../book/ch19-01-unsafe-rust.html#using-extern-functions-to-call-external-code
///
/// ```
/// # #![allow(dead_code)]
/// # trait ResType { }
/// # struct ParamType;
/// # mod foreign_lib {
/// #     pub fn new(_: usize) -> *mut () { 42 as *mut () }
/// #     pub fn do_stuff(_: *mut (), _: usize) {}
/// # }
/// # fn convert_params(_: ParamType) -> usize { 42 }
/// use std::marker::PhantomData;
///
/// struct ExternalResource<R> {
///    resource_handle: *mut (),
///    resource_type: PhantomData<R>,
/// }
///
/// impl<R: ResType> ExternalResource<R> {
///     fn new() -> Self {
///         let size_of_res = size_of::<R>();
///         Self {
///             resource_handle: foreign_lib::new(size_of_res),
///             resource_type: PhantomData,
///         }
///     }
///
///     fn do_stuff(&self, param: ParamType) {
///         let foreign_params = convert_params(param);
///         foreign_lib::do_stuff(self.resource_handle, foreign_params);
///     }
/// }
/// ```
///
/// ## <a id="ownership-and-the-drop-check"></a>所有权与丢弃检查（drop check）
///
/// `PhantomData` 和丢弃检查之间的确切相互作用，**将来可能会改变**。
///
/// 目前，加上一个 `PhantomData<T>` 类型的字段，意味着你的类型在极其罕见的情形下 *拥有* 类型为
/// `T` 的数据。这反过来会影响 Rust 编译器的[丢弃检查][drop check]
/// 分析。确切的规则请看[丢弃检查][drop check]的文档。
///
/// ## <a id="layout-1"></a>内存布局
///
/// 对所有的 `T`，以下几点是有保证的：
/// * `size_of::<PhantomData<T>>() == 0`
/// * `align_of::<PhantomData<T>>() == 1`
///
/// [drop check]: Drop#drop-check
#[lang = "phantom_data"]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct PhantomData<T: PointeeSized>;

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PointeeSized> Hash for PhantomData<T> {
    #[inline]
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PointeeSized> cmp::PartialEq for PhantomData<T> {
    fn eq(&self, _other: &PhantomData<T>) -> bool {
        true
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PointeeSized> cmp::Eq for PhantomData<T> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PointeeSized> cmp::PartialOrd for PhantomData<T> {
    fn partial_cmp(&self, _other: &PhantomData<T>) -> Option<cmp::Ordering> {
        Option::Some(cmp::Ordering::Equal)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PointeeSized> cmp::Ord for PhantomData<T> {
    fn cmp(&self, _other: &PhantomData<T>) -> cmp::Ordering {
        cmp::Ordering::Equal
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PointeeSized> Copy for PhantomData<T> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PointeeSized> Clone for PhantomData<T> {
    fn clone(&self) -> Self {
        *self
    }
}

#[doc(hidden)]
#[unstable(feature = "trivial_clone", issue = "none")]
unsafe impl<T: PointeeSized> TrivialClone for PhantomData<T> {}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<T: PointeeSized> Default for PhantomData<T> {
    fn default() -> Self {
        Self
    }
}

#[unstable(feature = "structural_match", issue = "31434")]
impl<T: PointeeSized> StructuralPartialEq for PhantomData<T> {}

/// 编译器内部使用的 trait，用来说明枚举判别值（discriminant，枚举里用来区分各个变体的编号）的类型。
///
/// 这个 trait 会为每一种类型自动实现，并且不会给
/// [`mem::Discriminant`] 增加任何保证。用 transmute（强行把值按另一种类型重新解释）
/// 在 `DiscriminantKind::Discriminant` 和 `mem::Discriminant` 之间转换，属于**未定义行为**（Rust 不规定会发生什么）。
///
/// [`mem::Discriminant`]: crate::mem::Discriminant
#[unstable(
    feature = "discriminant_kind",
    issue = "none",
    reason = "this trait is unlikely to ever be stabilized, use `mem::discriminant` instead"
)]
#[lang = "discriminant_kind"]
#[rustc_deny_explicit_impl]
#[rustc_dyn_incompatible_trait]
pub trait DiscriminantKind {
    /// 判别值的类型，它必须满足
    /// `mem::Discriminant` 所要求的 trait 约束。
    #[lang = "discriminant_type"]
    type Discriminant: Copy + Debug + Eq + Hash + Ord + Send + Sync + Unpin;
}

/// 用来判断一个类型的内部是否
/// 含有 `UnsafeCell`，但不包括隔着一次间接引用（indirection，要经过指针或引用才能到达）的情况。
/// 例如，这会影响该类型的一个 `static`（静态变量）
/// 会被放进只读的静态内存，还是可写的静态内存。
/// 它还可以用来声明：某个具有泛型类型的常量
/// 不会含有内部可变性，从而允许
/// 把这个常量放到引用后面。
///
/// # <a id="safety"></a>安全要求
///
/// 这个 trait 是语言的核心组成部分，只是为了方便，才在 libcore 里把它写成了一个 trait。
/// *不要*为其他类型实现它。
// FIXME: Eventually this trait should become `#[rustc_deny_explicit_impl]`.
// That requires porting the impls below to native internal impls.
#[lang = "freeze"]
#[unstable(feature = "freeze", issue = "121675")]
pub unsafe auto trait Freeze {}

#[unstable(feature = "freeze", issue = "121675")]
impl<T: PointeeSized> !Freeze for UnsafeCell<T> {}
marker_impls! {
    #[unstable(feature = "freeze", issue = "121675")]
    unsafe Freeze for
        {T: PointeeSized} PhantomData<T>,
        {T: PointeeSized} *const T,
        {T: PointeeSized} *mut T,
        {T: PointeeSized} &T,
        {T: PointeeSized} &mut T,
}

/// 用来判断一个类型的内部是否含有 `UnsafePinned`（或 `PhantomPinned`），
/// 但不包括隔着一次间接引用（indirection，要经过指针或引用才能到达）的情况。例如，这会影响我们是否生成带 `noalias` 标记的元数据（metadata，附在类型上的额外信息），
/// 用在 `&mut T` 上。
///
/// 它是 [RFC 3467](https://rust-lang.github.io/rfcs/3467-unsafe-pinned.html)（RFC，即改进提案文档）的一部分，相关的进展
/// 记录在 [#125735](https://github.com/rust-lang/rust/issues/125735)。
#[lang = "unsafe_unpin"]
#[unstable(feature = "unsafe_unpin", issue = "125735")]
pub unsafe auto trait UnsafeUnpin {}

#[unstable(feature = "unsafe_unpin", issue = "125735")]
impl<T: PointeeSized> !UnsafeUnpin for UnsafePinned<T> {}
marker_impls! {
#[unstable(feature = "unsafe_unpin", issue = "125735")]
    unsafe UnsafeUnpin for
        {T: PointeeSized} PhantomData<T>,
        {T: PointeeSized} *const T,
        {T: PointeeSized} *mut T,
        {T: PointeeSized} &T,
        {T: PointeeSized} &mut T,
        {T: PointeeSized} pattern_type!(*const T is !null),
        {T: PointeeSized} pattern_type!(*mut T is !null),
}

/// 不需要任何“固定”（pinning）保证的类型。
///
/// 关于“固定”到底是什么，请看 [`pin` 模块][`pin` module] 的文档。
///
/// 为 `T` 实现 `Unpin` trait，表明了这样一个事实：`T` 是与固定无关的（pinning-agnostic，固定不固定对它都一样）：
/// 它既不应当对外提供任何固定保证，也不应当依赖任何固定保证。这又意味着，
/// 指向这种类型的、被 `Pin` 包裹的指针可以提供 *完全不受限制的* API。
/// 换句话说，如果 `T: Unpin`，一个类型为 `T` 的值 *不会* 受到那些不变量（invariants，必须始终成立的规则）的约束，
/// 而这些不变量本来是固定所提供的，即使有 [`Pin<Ptr>`] 指向它、把它“固定”住了。
/// 当一个类型为 `T` 的值被 [`Pin<Ptr>`] 指向时，[`Pin`] 不会像平时那样限制
/// 对被指向的那个值的访问，因此用户可以做任何
/// 平时用没有被 [`Pin`] 包裹的 `Ptr` 指向该值时能做的事情。
///
/// 设计这个 trait，是为了减轻某一类 API 用起来不够顺手的毛病：这类 API 为了对某些类型保持健全（sound，不破坏内存安全），
/// 要求使用 [`Pin`]，但同时又希望别的类型也能使用它，而那些类型
/// 并不在乎固定。这类 API 最典型的例子是 [`Future::poll`]。有许多
/// [`Future`] 类型并不在乎固定。这些 future 可以实现 `Unpin`，
/// 因此能绕开 API 里和固定有关的限制，同时仍然允许
/// 那些 *确实* 需要固定的 [`Future`] 被健全地实现。
///
/// 关于 [`Unpin`] 在更大的范围内，也就是整个固定
/// 系统之中会带来什么后果，还有更多的讨论，请看 [`pin` 模块][`pin` module] 中的[关于 `Unpin` 的小节][section about `Unpin`]。
///
/// `Unpin` 对没有被固定的数据完全没有影响。特别地，[`mem::replace`] 照样可以
/// 移动 `!Unpin` 的数据，而这些数据一旦被固定就不能移动了（[`mem::replace`] 对任何
/// `&mut T` 都能用，而不只是 `T: Unpin` 时才行）。
///
/// *不过*，[`mem::replace`] 不能用在 `!Unpin` 的数据上，如果这份数据因为被包在
/// 指向它的 [`Pin<Ptr>`] 里而处于*固定*状态。这是因为你无法（安全地）通过
/// [`Pin<Ptr>`] 拿到指向它所指值的 `&mut T`，而要调用
/// [`mem::replace`] 又需要这样一个引用，而*正是这一点*让整套机制能够成立。
///
/// 所以，像下面这样的操作只能对实现了 `Unpin` 的类型做：
///
/// ```rust
/// # #![allow(unused_must_use)]
/// use std::mem;
/// use std::pin::Pin;
///
/// let mut string = "this".to_string();
/// let mut pinned_string = Pin::new(&mut string);
///
/// // We need a mutable reference to call `mem::replace`.
/// // We can obtain such a reference by (implicitly) invoking `Pin::deref_mut`,
/// // but that is only possible because `String` implements `Unpin`.
/// mem::replace(&mut *pinned_string, "other".to_string());
/// ```
///
/// 几乎每个类型都会自动实现这个 trait。编译器完全可以采取
/// 保守的做法：把类型标记为 [`Unpin`]，只要组成它的各个字段的类型
/// 也都是 [`Unpin`]。这是因为，如果一个类型实现了 [`Unpin`]，那么
/// 这个类型的实现如果靠与固定有关的保证来保持健全（不出现未定义行为），就是不健全的（可能破坏内存安全），
/// *即使*是通过“固定”指针来看它也一样！如果某个类型为了做到健全而依赖固定，它的实现者就有责任
/// 确保这个类型*没有*被标记为 [`Unpin`]，
/// 做法是添加一个 [`PhantomPinned`] 字段。更多细节请看 [`pin` module] 的文档。
///
/// [`mem::replace`]: crate::mem::replace "mem replace"
/// [`Future`]: crate::future::Future "Future"
/// [`Future::poll`]: crate::future::Future::poll "Future poll"
/// [`Pin`]: crate::pin::Pin "Pin"
/// [`Pin<Ptr>`]: crate::pin::Pin "Pin"
/// [`pin` module]: crate::pin "pin module"
/// [section about `Unpin`]: crate::pin#unpin "pin module docs about unpin"
/// [`unsafe`]: ../../std/keyword.unsafe.html "keyword unsafe"
#[stable(feature = "pin", since = "1.33.0")]
#[diagnostic::on_unimplemented(
    note = "consider using the `pin!` macro\nconsider using `Box::pin` if you need to access the pinned value outside of the current scope",
    message = "`{Self}` cannot be unpinned"
)]
#[lang = "unpin"]
pub auto trait Unpin {}

/// 一个标记类型（只用来说明某种属性的类型），它不实现 `Unpin`。
///
/// 如果某个类型里含有一个 `PhantomPinned`，它默认就不会实现 `Unpin`。
//
// FIXME(unsafe_pinned): This is *not* a stable guarantee we want to make, at least not yet.
// Note that for backwards compatibility with the new [`UnsafePinned`] wrapper type, placing this
// marker in your struct acts as if you wrapped the entire struct in an `UnsafePinned`. This type
// will likely eventually be deprecated, and all new code should be using `UnsafePinned` instead.
#[stable(feature = "pin", since = "1.33.0")]
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[rustc_diagnostic_item = "PhantomPinned"]
pub struct PhantomPinned;

#[stable(feature = "pin", since = "1.33.0")]
impl !Unpin for PhantomPinned {}

// This is a small hack to allow existing code which uses PhantomPinned to opt-out of noalias to
// continue working. Ideally PhantomPinned could just wrap an `UnsafePinned<()>` to get the same
// effect, but we can't add a new field to an already stable unit struct -- that would be a breaking
// change.
#[unstable(feature = "unsafe_unpin", issue = "125735")]
impl !UnsafeUnpin for PhantomPinned {}

marker_impls! {
    #[stable(feature = "pin", since = "1.33.0")]
    Unpin for
        {T: PointeeSized} &T,
        {T: PointeeSized} &mut T,
}

marker_impls! {
    #[stable(feature = "pin_raw", since = "1.38.0")]
    Unpin for
        {T: PointeeSized} *const T,
        {T: PointeeSized} *mut T,
}

/// 一个标记，用于可以被丢弃（drop，不再使用时被清理）的类型。
///
/// 它应当用在 `[const]` 约束（对类型提出的要求）里，
/// 因为不带 const 的约束对每个类型都总是成立。
#[unstable(feature = "const_destruct", issue = "133214")]
#[rustc_const_unstable(feature = "const_destruct", issue = "133214")]
#[lang = "destruct"]
#[diagnostic::on_unimplemented(message = "can't drop `{Self}`")]
#[rustc_deny_explicit_impl]
#[rustc_dyn_incompatible_trait]
pub const trait Destruct: PointeeSized {}

/// 一个标记，用于元组（tuple，把几个值按顺序打包在一起）类型。
///
/// 这个 trait 的实现是编译器内置的，
/// 不能为任何用户自己定义的类型实现它。
#[unstable(feature = "tuple_trait", issue = "157987")]
#[lang = "tuple_trait"]
#[diagnostic::on_unimplemented(message = "`{Self}` is not a tuple")]
#[fundamental]
#[rustc_deny_explicit_impl]
#[rustc_dyn_incompatible_trait]
pub trait Tuple {}

// HACK(khyperia): if this is missing, the gca macro's `implied_by = "gca_adts"` emits an error
#[unstable(feature = "gca_adts", issue = "163420")]
#[expect(dead_code)]
struct HackGcaAdtsFeature;

/// 创建一个新式的、直接表示的常量参数。
/// ```ignore (cannot test this from within core yet)
/// const BAR<const N: usize>: usize = gca!(N);
/// const FOO<const N: usize>: usize = gca!(BAR::<N>);
/// ```
#[allow_internal_unstable(internal_syntax)]
// HACK: abuse implied_by, this should be enabled if gca_min_const_items or gca_adts is enabled,
// neither one is more particularly special than the other
#[unstable(feature = "gca_min_const_items", issue = "132980", implied_by = "gca_adts")]
#[diagnostic::opaque]
pub macro gca($($arg:tt)*) {
    k#gca($($arg)*)
}

/// 一个标记，表示这类类型可以用作 `const` 泛型参数的类型。
///
/// 这些类型必须有一个正规的等价关系（`Eq`），而且它必须是自动
/// 派生（由编译器自动生成实现）的（`StructuralPartialEq`）。编译器里有一条写死的检查，确保
/// 它的所有字段也都是 `ConstParamTy`，这就意味着，一层一层递归地看，所有字段
/// 都是 `StructuralPartialEq`。
#[lang = "const_param_ty"]
#[unstable(feature = "const_param_ty_trait", issue = "95174", implied_by = "unsized_const_params")]
#[diagnostic::on_unimplemented(message = "`{Self}` can't be used as a const parameter type")]
#[allow(multiple_supertrait_upcastable)]
// We name this differently than the derive macro so that the `adt_const_params` can
// be used independently of `unsized_const_params` without requiring a full path
// to the derive macro every time it is used. This should be renamed on stabilization.
pub trait ConstParamTy_: StructuralPartialEq + Eq {}

/// 派生宏（自动生成实现的宏），用来生成 `ConstParamTy` trait 的实现。
#[rustc_builtin_macro]
#[allow_internal_unstable(const_param_ty_trait)]
#[unstable(feature = "min_adt_const_params", issue = "154042", implied_by = "adt_const_params")]
pub macro ConstParamTy($item:item) {
    /* compiler built-in */
}

// For `adt_const_params` to be recognized as a feature
#[unstable(feature = "adt_const_params", issue = "95174")]
const _: () = ();

// FIXME(adt_const_params): handle `ty::FnDef`/`ty::Closure`
marker_impls! {
    #[unstable(feature = "min_adt_const_params", issue = "154042")]
    ConstParamTy_ for
        usize, u8, u16, u32, u64, u128,
        isize, i8, i16, i32, i64, i128,
        bool,
        char,
        (),
        {T: ConstParamTy_, const N: usize} [T; N],
}

marker_impls! {
    #[unstable(feature = "unsized_const_params", issue = "128028")]
    #[unstable_feature_bound(unsized_const_params)]
    ConstParamTy_ for
        str,
        {T: ConstParamTy_} [T],
        {T: ConstParamTy_ + ?Sized} &T,
}

/// 派生宏（自动生成实现的宏），让智能指针（能访问数据，还能处理额外任务的指针）可以和 trait 对象（像 dyn Trait 这样，只说明值满足哪些约定的类型）一起使用。
///
/// # <a id="what-this-macro-does"></a>这个宏的作用
///
/// 这个宏打算用在用户自己定义的指针类型上，它使得
/// 对用户自己定义的指针所指向的目标做强制转换（让编译器自动把一种类型转成另一种）成为可能。这体现在两个方面：
///
/// ## <a id="unsizing-coercions-of-the-pointee"></a>对指针指向的目标做 unsizing 强制转换
///
/// 用了这个宏之后，下面这个例子就能通过编译：
/// ```
/// #![feature(derive_coerce_pointee)]
/// use std::marker::CoercePointee;
/// use std::ops::Deref;
///
/// #[derive(CoercePointee)]
/// #[repr(transparent)]
/// struct MySmartPointer<T: ?Sized>(Box<T>);
///
/// impl<T: ?Sized> Deref for MySmartPointer<T> {
///     type Target = T;
///     fn deref(&self) -> &T {
///         &self.0
///     }
/// }
///
/// trait MyTrait {}
///
/// impl MyTrait for i32 {}
///
/// fn main() {
///     let ptr: MySmartPointer<i32> = MySmartPointer(Box::new(4));
///
///     // This coercion would be an error without the derive.
///     let ptr: MySmartPointer<dyn MyTrait> = ptr;
/// }
/// ```
/// 如果没有 `#[derive(CoercePointee)]` 宏，这个例子就会失败，并给出下面的错误：
/// ```text
/// error[E0308]: mismatched types
///   --> src/main.rs:11:44
///    |
/// 11 |     let ptr: MySmartPointer<dyn MyTrait> = ptr;
///    |              ---------------------------   ^^^ expected `MySmartPointer<dyn MyTrait>`, found `MySmartPointer<i32>`
///    |              |
///    |              expected due to this
///    |
///    = note: expected struct `MySmartPointer<dyn MyTrait>`
///               found struct `MySmartPointer<i32>`
///    = help: `i32` implements `MyTrait` so you could box the found value and coerce it to the trait object `Box<dyn MyTrait>`, you will have to change the expected type as well
/// ```
///
/// ## <a id="dyn-compatibility-1"></a>dyn 兼容性
///
/// 这个宏让你能够按用户自己定义的指针类型来做动态分发（程序运行时才决定实际调用哪段代码）。也就是说，以这个用户定义的指针类型为
/// 接收者（调用方法时，方法作用到的那个对象）的 trait 都是 dyn 兼容的。例如，下面这段代码能通过编译：
///
/// ```
/// #![feature(arbitrary_self_types, derive_coerce_pointee)]
/// use std::marker::CoercePointee;
/// use std::ops::Deref;
///
/// #[derive(CoercePointee)]
/// #[repr(transparent)]
/// struct MySmartPointer<T: ?Sized>(Box<T>);
///
/// impl<T: ?Sized> Deref for MySmartPointer<T> {
///     type Target = T;
///     fn deref(&self) -> &T {
///         &self.0
///     }
/// }
///
/// // You can always define this trait. (as long as you have #![feature(arbitrary_self_types)])
/// trait MyTrait {
///     fn func(self: MySmartPointer<Self>);
/// }
///
/// // But using `dyn MyTrait` requires #[derive(CoercePointee)].
/// fn call_func(value: MySmartPointer<dyn MyTrait>) {
///     value.func();
/// }
/// ```
/// 如果把结构体上的 `#[derive(CoercePointee)]` 标注删掉，上面的例子
/// 就会失败，并给出这条错误信息：
/// ```text
/// error[E0038]: the trait `MyTrait` is not dyn compatible
///   --> src/lib.rs:21:36
///    |
/// 17 |     fn func(self: MySmartPointer<Self>);
///    |                   -------------------- help: consider changing method `func`'s `self` parameter to be `&self`: `&Self`
/// ...
/// 21 | fn call_func(value: MySmartPointer<dyn MyTrait>) {
///    |                                    ^^^^^^^^^^^ `MyTrait` is not dyn compatible
///    |
/// note: for a trait to be dyn compatible it needs to allow building a vtable
///       for more information, visit <https://doc.rust-lang.org/reference/items/traits.html#object-safety>
///   --> src/lib.rs:17:19
///    |
/// 16 | trait MyTrait {
///    |       ------- this trait is not dyn compatible...
/// 17 |     fn func(self: MySmartPointer<Self>);
///    |                   ^^^^^^^^^^^^^^^^^^^^ ...because method `func`'s `self` parameter cannot be dispatched on
/// ```
///
/// # <a id="requirements-for-using-the-macro"></a>使用这个宏的要求
///
/// 只有满足以下条件时才能使用这个宏：
/// * 这个类型是一个 `#[repr(transparent)]` 结构体（把相关数据放在一起的类型）。
/// * 它那个大小不为零的字段，类型必须是标准库里的指针类型
///   （引用、裸指针、`NonNull`、`Box`、`Rc`、`Arc` 等），或者是另一个
///   同样用了 `#[derive(CoercePointee)]` 宏的用户自己定义的类型。
/// * 零大小（不占内存）的字段不能提到任何泛型参数，除非这个零大小字段的
///   类型是 [`PhantomData`]。
///
/// ## <a id="multiple-type-parameters"></a>多个类型参数
///
/// 如果这个类型有多个类型参数，那你必须明确指定其中哪一个
/// 用于动态分发（程序运行时才决定实际调用哪段代码）。例如：
/// ```
/// # #![feature(derive_coerce_pointee)]
/// # use std::marker::{CoercePointee, PhantomData};
/// #[derive(CoercePointee)]
/// #[repr(transparent)]
/// struct MySmartPointer<#[pointee] T: ?Sized, U> {
///     ptr: Box<T>,
///     _phantom: PhantomData<U>,
/// }
/// ```
/// 当结构体只有一个类型参数时，写不写 `#[pointee]` 都可以：写了是允许的，但不是必须的。
///
/// # <a id="examples"></a>示例
///
/// `Rc` 类型的一个自定义实现：
/// ```
/// #![feature(derive_coerce_pointee)]
/// use std::marker::CoercePointee;
/// use std::ops::Deref;
/// use std::ptr::NonNull;
///
/// #[derive(CoercePointee)]
/// #[repr(transparent)]
/// pub struct Rc<T: ?Sized> {
///     inner: NonNull<RcInner<T>>,
/// }
///
/// struct RcInner<T: ?Sized> {
///     refcount: usize,
///     value: T,
/// }
///
/// impl<T: ?Sized> Deref for Rc<T> {
///     type Target = T;
///     fn deref(&self) -> &T {
///         let ptr = self.inner.as_ptr();
///         unsafe { &(*ptr).value }
///     }
/// }
///
/// impl<T> Rc<T> {
///     pub fn new(value: T) -> Self {
///         let inner = Box::new(RcInner {
///             refcount: 1,
///             value,
///         });
///         Self {
///             inner: Box::into_non_null(inner),
///         }
///     }
/// }
///
/// impl<T: ?Sized> Clone for Rc<T> {
///     fn clone(&self) -> Self {
///         // A real implementation would handle overflow here.
///         unsafe { (*self.inner.as_ptr()).refcount += 1 };
///         Self { inner: self.inner }
///     }
/// }
///
/// impl<T: ?Sized> Drop for Rc<T> {
///     fn drop(&mut self) {
///         let ptr = self.inner.as_ptr();
///         unsafe { (*ptr).refcount -= 1 };
///         if unsafe { (*ptr).refcount } == 0 {
///             drop(unsafe { Box::from_raw(ptr) });
///         }
///     }
/// }
/// ```
#[rustc_builtin_macro(CoercePointee, attributes(pointee))]
#[allow_internal_unstable(dispatch_from_dyn, coerce_unsized, unsize, coerce_pointee_validated)]
#[rustc_diagnostic_item = "CoercePointee"]
#[unstable(feature = "derive_coerce_pointee", issue = "123430")]
pub macro CoercePointee($item:item) {
    /* compiler built-in */
}

/// 一个 trait，为使用了 `derive(CoercePointee)` 的 ADT（代数数据类型，指结构体、枚举、联合体这类类型）实现，好让
/// 编译器能够在宏展开之后检查这些派生出来的实现是否合法，因为
/// 派生的要求比手写这些实现时更严格。
///
/// 这个 trait 不是给用户实现的，除了做校验之外也不打算作别的用途，
/// 所以它永远不应该进入稳定版。
#[lang = "coerce_pointee_validated"]
#[unstable(feature = "coerce_pointee_validated", issue = "none")]
#[doc(hidden)]
pub trait CoercePointeeValidated {
    /* compiler built-in */
}

/// 允许把值再借用（reborrow，从已有的借用中临时再借一次）为独占的借用，这会创建该值的一份副本，
/// 在这份副本的存活期间，不能再通过原来的来源进行读取和写入。
#[lang = "reborrow"]
#[unstable(feature = "reborrow", issue = "145612")]
pub trait Reborrow {
    /* compiler built-in */
}

/// 派生宏（自动生成实现的宏），用来生成 `Reborrow` trait 的实现。
#[rustc_builtin_macro(Reborrow)]
#[allow_internal_unstable(reborrow)]
#[unstable(feature = "reborrow", issue = "145612")]
pub macro Reborrow($item:item) {
    /* compiler built-in */
}

/// 允许把可以再借用的值再借用为共享的借用，这会创建一份副本，
/// 在这份副本的存活期间，不能再通过原来的来源进行写入。
#[lang = "coerce_shared"]
#[unstable(feature = "reborrow", issue = "145612")]
pub trait CoerceShared<Target: Copy>: Reborrow {
    /* compiler built-in */
}

/// 派生宏（自动生成实现的宏），用来生成 `CoerceShared` trait 的实现。
///
/// 共享的目标类型必须用 `#[coerce_shared(Target)]` 来指定。
#[rustc_builtin_macro(CoerceShared, attributes(coerce_shared))]
#[allow_internal_unstable(reborrow)]
#[unstable(feature = "reborrow", issue = "145612")]
pub macro CoerceShared($item:item) {
    /* compiler built-in */
}

/// 把一个类型标记为“可遗忘的”（forgettable），使它可以被传给
/// [`mem::forget`](core::mem::forget)，以及其他可能把值遗忘掉的 API。
/// 遗忘值的一个典型例子（不过它比
/// `mem::forget` 稍微不那么明显）是使用 `Rc` 里的值。`Rc` 或 `Arc` 里的值
/// 可能会因为引用循环（reference cycle，几个值互相引用，谁也释放不了谁）而被遗忘掉。
///
/// 默认情况下，所有类型都被当作是 `Forget` 的。和 [`Sized`] 类似，可以用
/// `T: ?Forget` 这种写法来放宽某个类型 `T` 的这个约束。然而，
/// 除非明确选择退出，否则在*所有*场合都会隐式地加上 `Forget` 约束——
/// 尤其是在 trait 定义和关联类型中。如果启用了 `forget_trait`
/// 这个 feature（实验特性），这些约束同样可以选择退出：
/// ```ignore (illustrative, unsupported)
/// #![feature(forget_trait)]
/// use std::marker::Forget;
///
/// trait Foo: ?Forget {
///     type Bar: ?Forget;
/// }
/// ```
/// [`mem::forget`](core::mem::forget) 明确要达到的目的，就是不运行值的析构函数（destructor，值被销毁时用来做清理的代码）
/// （也就是它的 [`Drop`](core::ops::Drop) 实现）。
/// 与此相对，由于 `?Forget` 类型不能被遗忘，所以
/// `?Forget` 类型的析构函数**保证会被运行**。
#[rustc_specialization_trait]
#[rustc_coinductive]
#[diagnostic::on_unimplemented(
    message = "values of type `{Self}` may not be forgotten",
    label = "value may be forgotten"
)]
#[lang = "forget"]
#[unstable(feature = "forget_trait", issue = "165370")]
pub unsafe auto trait Forget {
    // Empty.
}
/// 标记一个类型，表示它可以自由地移动到内存中的另一个地址。
///
/// 默认情况下，所有类型都被当作是 `Move` 的。和 [`Sized`] 类似，可以用
/// `T: ?Move` 这种写法来放宽某个类型 `T` 的这个约束。然而，
/// 除非明确选择退出，否则在*所有*场合都会隐式地加上 `Move` 约束——
/// 尤其是在 trait 定义和关联类型中。如果启用了 `move_trait`
/// 这个 feature（实验特性），这些约束同样可以选择退出：
/// ```
/// #![allow(incomplete_features)]
/// #![feature(move_trait)]
/// use std::marker::Move;
///
/// trait Foo: ?Move {
///     type Bar: ?Move;
/// }
/// ```
#[lang = "move_trait"]
#[rustc_specialization_trait]
#[rustc_coinductive]
#[diagnostic::on_unimplemented(
    message = "values of type `{Self}` may not be movable",
    label = "may not be movable"
)]
#[unstable(feature = "move_trait", issue = "149607")]
pub unsafe auto trait Move {
    // Empty.
}

marker_impls! {
    #[unstable(feature = "move_trait", issue = "149607")]
    unsafe Move for
        {T: PointeeSized + ?Move} *const T,
        {T: PointeeSized + ?Move} *mut T,
        {T: PointeeSized + ?Move} &T,
        {T: PointeeSized + ?Move} &mut T,
        {T: PointeeSized + ?Move} PhantomData<T>,
        {T: PointeeSized + ?Move} pattern_type!(*const T is !null),
        {T: PointeeSized + ?Move} pattern_type!(*mut T is !null),
}
