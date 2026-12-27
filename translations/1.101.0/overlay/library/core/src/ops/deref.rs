use crate::marker::PointeeSized;

/// 用于不可变解引用操作，例如 `*v`。
///
/// 除了在不可变语境中用一元
/// `*` 运算符进行显式解引用操作之外，`Deref` 也会
/// 在许多情况下被编译器隐式使用。这个机制叫作
/// [“`Deref` 强制转换”][coercion]。在可变语境中，使用的是 [`DerefMut`]，
/// 可变解引用强制转换同样会发生。
///
/// **警告：**解引用强制转换是一个强大的语言特性，它对
/// 每个实现了 `Deref` 的类型都有深远的影响。
/// 编译器会悄悄地插入对 `Deref::deref` 的调用。出于这个原因，
/// 实现 `Deref` 时应该小心，只在做
/// 解引用强制转换是可取的时候才这样做。请看[下面][implementing]，其中有关于何时
/// 通常可取或不可取的建议。
///
/// 实现 `Deref` 或 `DerefMut` 的类型通常叫作“智能
/// 指针”，解引用强制转换的机制是专门设计来
/// 促进这个名字所暗示的类似指针的行为的。通常，
/// “智能指针”类型的目的是改变一个包含的值的所有权语义
/// （例如 [`Rc`][rc] 或 [`Cow`][cow]），或者改变一个包含的值的
/// 存储语义（例如 [`Box`][box]）。
///
/// # <a id="deref-coercion"></a>Deref 强制转换
///
/// 如果 `T` 实现了 `Deref<Target = U>`，并且 `v` 是一个类型为 `T` 的值，那么：
///
/// * 在不可变语境中，`*v`（其中 `T` 既不是引用也不是裸
///   指针）等价于 `*Deref::deref(&v)`。
/// * 类型为 `&T` 的值会被强制转换为类型为 `&U` 的值
/// * `T` 隐式实现类型 `U` 的所有接受
///   `&self` 接收者的方法。
///
/// 更多细节请看 [*The Rust Programming Language* 中的那一章][book]，
/// 以及 reference 中关于[解引用运算符][ref-deref-op]、
/// [方法解析][method resolution] 和[类型强制转换][type coercions]的部分。
///
/// # <a id="when-to-implement-deref-or-derefmut"></a>何时实现 `Deref` 或 `DerefMut`
///
/// 同样的建议适用于两个解引用 trait。一般来说，如果满足以下条件，解引用 trait
/// **应该**被实现：
///
/// 1. 这个类型的一个值透明地表现得像目标
///    类型的一个值；
/// 1. 解引用函数的实现是廉价的；并且
/// 1. 这个类型的用户不会被任何解引用强制转换行为吓到。
///
/// 一般来说，如果满足以下条件，解引用 trait **不应该**被实现：
///
/// 1. 解引用实现可能意外失败；或者
/// 1. 这个类型有一些很可能和目标类型上的方法
///    冲突的方法；或者
/// 1. 把解引用强制转换作为公开 API 的一部分承诺下来是不可取的。
///
/// 注意，在许多目标类型上泛型地实现解引用 trait，和
/// 只为特定的目标类型这样做，之间有很大的
/// 区别。
///
/// 泛型实现，例如为 [`Box<T>`][box] 实现的（它对所有
/// 类型泛型，并解引用到 `T`），应该注意提供很少的方法或不提供
/// 方法，因为目标类型是未知的，所以每个方法都可能
/// 和目标类型上的某个方法冲突，给用户造成困惑。
/// `impl<T> Box<T>` 没有任何方法（不过有几个关联函数），
/// 部分就是这个原因。
///
/// 特定的实现，例如为 [`String`][string] 实现的（它的 `Deref`
/// 实现有 `Target = str`），可以有很多方法，因为避免
/// 冲突要容易得多。`String` 和 `str` 都有很多方法，而且
/// `String` 还表现得像它拥有 `str` 的每个方法一样，因为
/// 解引用强制转换。实现类型也可以是泛型的，而实现
/// 在这个意义上仍然是特定的；例如 [`Vec<T>`][vec]
/// 解引用到 `[T]`，所以 `T` 的方法并不适用。
///
/// 还要考虑，解引用强制转换意味着解引用 trait 是一个类型的
/// 公开 API 中比任何其他 trait 都大得多的
/// 一部分，因为它被编译器隐式调用。因此，建议考虑这是否是
/// 你愿意作为公开 API 来支持的东西。
///
/// [`AsRef`] 和 [`Borrow`][core::borrow::Borrow] trait 有着非常相似的签名，
/// 和 `Deref` 相比。除了或代替解引用 trait，实现其中之一或两者可能是可取的。
/// 关于这些的细节，请看
/// 它们的文档。
///
/// # <a id="fallibility"></a>可能失败性
///
/// **这个 trait 的方法永远不应该意外失败**。解引用强制转换意味着
/// 编译器经常会隐式插入对 `Deref::deref` 的调用。
/// 当 `Deref` 被隐式
/// 调用时，解引用期间的失败会非常令人困惑。在大多数用途中它应该是不会失败的，不过
/// 如果这个类型由于程序员的错误而被误用，
/// 例如，panic 可能是可以接受的。
///
/// 不过，不会失败这一点并没有被强制，因此也没有保证。
/// 因此，`unsafe` 代码一般不应该为了健全性而依赖
/// 不会失败这一点。
///
/// [book]: ../../book/ch15-02-deref.html
/// [coercion]: #deref-coercion
/// [implementing]: #when-to-implement-deref-or-derefmut
/// [ref-deref-op]: ../../reference/expressions/operator-expr.html#the-dereference-operator
/// [method resolution]: ../../reference/expressions/method-call-expr.html
/// [type coercions]: ../../reference/type-coercions.html
/// [box]: ../../alloc/boxed/struct.Box.html
/// [string]: ../../alloc/string/struct.String.html
/// [vec]: ../../alloc/vec/struct.Vec.html
/// [rc]: ../../alloc/rc/struct.Rc.html
/// [cow]: ../../alloc/borrow/enum.Cow.html
///
/// # <a id="examples"></a>示例
///
/// 一个只有一个字段的结构体，这个字段可以通过解引用
/// 这个结构体来访问。
///
/// ```
/// use std::ops::Deref;
///
/// struct DerefExample<T> {
///     value: T
/// }
///
/// impl<T> Deref for DerefExample<T> {
///     type Target = T;
///
///     fn deref(&self) -> &Self::Target {
///         &self.value
///     }
/// }
///
/// let x = DerefExample { value: 'a' };
/// assert_eq!('a', *x);
/// ```
#[lang = "deref"]
#[doc(alias = "*")]
#[doc(alias = "&*")]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "Deref"]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
pub const trait Deref: PointeeSized {
    /// 解引用之后的类型。
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "deref_target"]
    #[lang = "deref_target"]
    type Target: ?Sized;

    /// 解引用这个值。
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "deref_method"]
    fn deref(&self) -> &Self::Target;
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: ?Sized> Deref for &T {
    type Target = T;

    #[rustc_diagnostic_item = "noop_method_deref"]
    fn deref(&self) -> &T {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> !DerefMut for &T {}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: ?Sized> Deref for &mut T {
    type Target = T;

    fn deref(&self) -> &T {
        self
    }
}

/// 用于可变解引用操作，例如在 `*v = 1;` 中。
///
/// 除了在可变语境中用（一元）
/// `*` 运算符进行显式解引用操作之外，`DerefMut` 也会被
/// 编译器在许多情况下隐式使用。这个机制叫作
/// [“可变解引用强制转换”][coercion]。在不可变语境中，使用的是 [`Deref`]。
///
/// **警告：**解引用强制转换是一个强大的语言特性，它对
/// 每个实现了 `DerefMut` 的类型都有深远的影响。
/// 编译器会悄悄地插入对 `DerefMut::deref_mut` 的调用。出于这个
/// 原因，实现 `DerefMut` 时应该小心，只在
/// 可变解引用强制转换是可取的时候才这样做。请看 [`Deref` 文档][implementing]，
/// 其中有关于这通常何时可取或不可取的建议。
///
/// 实现 `DerefMut` 或 `Deref` 的类型通常叫作“智能
/// 指针”，解引用强制转换的机制是专门设计来
/// 促进这个名字所暗示的类似指针的行为的。通常，
/// “智能指针”类型的目的是改变一个包含的值的所有权语义
/// （例如 [`Rc`][rc] 或 [`Cow`][cow]），或者改变一个包含的值的
/// 存储语义（例如 [`Box`][box]）。
///
/// # <a id="mutable-deref-coercion"></a>可变解引用强制转换
///
/// 如果 `T` 实现了 `DerefMut<Target = U>`，并且 `v` 是一个类型为 `T` 的值，
/// 那么：
///
/// * 在可变语境中，`*v`（其中 `T` 既不是引用也不是裸指针）
///   等价于 `*DerefMut::deref_mut(&mut v)`。
/// * 类型为 `&mut T` 的值会被强制转换为类型为 `&mut U` 的值
/// * `T` 隐式实现类型 `U` 的所有（可变）方法。
///
/// 更多细节请看 [*The Rust Programming Language* 中的那一章][book]，
/// 以及 reference 中关于[解引用运算符][ref-deref-op]、
/// [方法解析][method resolution] 和[类型强制转换][type coercions]的部分。
///
/// # <a id="fallibility"></a>可能失败性
///
/// **这个 trait 的方法永远不应该意外失败**。解引用强制转换意味着
/// 编译器经常会隐式插入对 `DerefMut::deref_mut` 的调用。
/// 当 `DerefMut` 被隐式调用时，解引用期间的失败会非常令人困惑。
/// 在大多数用途中它应该是不会失败的，不过
/// 如果这个类型由于程序员的错误而被误用，panic 可能是可以接受的，
/// 错误，例如。
///
/// 不过，不会失败这一点并没有被强制，因此也没有保证。
/// 因此，`unsafe` 代码一般不应该为了健全性而依赖
/// 不会失败这一点。
///
/// [book]: ../../book/ch15-02-deref.html
/// [coercion]: #mutable-deref-coercion
/// [implementing]: Deref#when-to-implement-deref-or-derefmut
/// [ref-deref-op]: ../../reference/expressions/operator-expr.html#the-dereference-operator
/// [method resolution]: ../../reference/expressions/method-call-expr.html
/// [type coercions]: ../../reference/type-coercions.html
/// [box]: ../../alloc/boxed/struct.Box.html
/// [string]: ../../alloc/string/struct.String.html
/// [rc]: ../../alloc/rc/struct.Rc.html
/// [cow]: ../../alloc/borrow/enum.Cow.html
///
/// # <a id="examples"></a>示例
///
/// 一个只有一个字段的结构体，这个字段可以通过解引用
/// 这个结构体来修改。
///
/// ```
/// use std::ops::{Deref, DerefMut};
///
/// struct DerefMutExample<T> {
///     value: T
/// }
///
/// impl<T> Deref for DerefMutExample<T> {
///     type Target = T;
///
///     fn deref(&self) -> &Self::Target {
///         &self.value
///     }
/// }
///
/// impl<T> DerefMut for DerefMutExample<T> {
///     fn deref_mut(&mut self) -> &mut Self::Target {
///         &mut self.value
///     }
/// }
///
/// let mut x = DerefMutExample { value: 'a' };
/// *x = 'b';
/// assert_eq!('b', x.value);
/// ```
#[lang = "deref_mut"]
#[doc(alias = "*")]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
pub const trait DerefMut: [const] Deref + PointeeSized {
    /// 可变地解引用这个值。
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "deref_mut_method"]
    fn deref_mut(&mut self) -> &mut Self::Target;
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: ?Sized> DerefMut for &mut T {
    fn deref_mut(&mut self) -> &mut T {
        self
    }
}

/// 永久不稳定的标记 trait。表明这个类型有一个行为良好的 [`Deref`]
/// （以及，如果适用的话，[`DerefMut`]）实现。解引用模式的健全性
/// 依赖于这一点。
///
/// FIXME(deref_patterns)：确切的语义还没有决定；大致的想法是，
/// 在没有中间修改的情况下连续调用 `deref`/`deref_mut` 应该是
/// 幂等的，意思是就模式匹配而言，它们返回相同的值。
/// 对 `deref`/`deref_mut` 的调用也必须让指针本身
/// 保持不变。
#[unstable(feature = "deref_pure_trait", issue = "87121")]
#[lang = "deref_pure"]
#[rustc_dyn_incompatible_trait]
pub unsafe trait DerefPure: PointeeSized {}

#[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl<T: ?Sized> DerefPure for &T {}

#[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl<T: ?Sized> DerefPure for &mut T {}

/// 表明一个结构体可以用作方法接收者。
/// 也就是说，一个类型可以把这个类型用作 `self` 的类型，像这样：
/// ```compile_fail
/// # // This is currently compile_fail because the compiler-side parts
/// # // of arbitrary_self_types are not implemented
/// use std::ops::Receiver;
///
/// struct SmartPointer<T>(T);
///
/// impl<T> Receiver for SmartPointer<T> {
///    type Target = T;
/// }
///
/// struct MyContainedType;
///
/// impl MyContainedType {
///   fn method(self: SmartPointer<Self>) {
///     // ...
///   }
/// }
///
/// fn main() {
///   let ptr = SmartPointer(MyContainedType);
///   ptr.method();
/// }
/// ```
/// 这个 trait 为所有实现了
/// [`Deref`] 的类型统一实现（blanket implement），这包括标准库指针类型，例如 `Box<T>`、`Rc<T>`、`&T`、
/// 和 `Pin<P>`。因此，相对很少需要
/// 直接实现它。通常只在你需要
/// 实现一个不能实现 [`Deref`] 的智能指针类型时才会这样做；也许
/// 是因为你正在和另一种编程语言交互，并且不能
/// 保证引用遵守 Rust 的别名规则。
///
/// 在寻找方法候选者时，Rust 会探索一条可能的
/// `Receiver` 链，所以例如下面的每个方法都能工作：
/// ```
/// use std::boxed::Box;
/// use std::rc::Rc;
///
/// // Both `Box` and `Rc` (indirectly) implement Receiver
///
/// struct MyContainedType;
///
/// fn main() {
///   let t = Rc::new(Box::new(MyContainedType));
///   t.method_a();
///   t.method_b();
///   t.method_c();
/// }
///
/// impl MyContainedType {
///   fn method_a(&self) {
///
///   }
///   fn method_b(self: &Box<Self>) {
///
///   }
///   fn method_c(self: &Rc<Box<Self>>) {
///
///   }
/// }
/// ```
#[lang = "receiver"]
#[unstable(feature = "arbitrary_self_types", issue = "44874")]
#[rustc_dyn_incompatible_trait]
pub trait Receiver: PointeeSized {
    /// 可以调用这个方法的目标类型。
    #[rustc_diagnostic_item = "receiver_target"]
    #[lang = "receiver_target"]
    #[unstable(feature = "arbitrary_self_types", issue = "44874")]
    type Target: ?Sized;
}

#[unstable(feature = "arbitrary_self_types", issue = "44874")]
impl<P: ?Sized, T: ?Sized> Receiver for P
where
    P: Deref<Target = T>,
{
    type Target = T;
}

/// 表明一个结构体可以用作方法接收者，不需要
/// `arbitrary_self_types` 特性。它由标准库指针类型实现，例如 `Box<T>`、
/// `Rc<T>`、`&T` 和 `Pin<P>`。
///
/// 这个 trait 很快就会被移除，并被一个更通用的
/// 机制取代，该机制基于当前的“arbitrary self types”不稳定特性。
/// 那个新机制将使用上面叫作 `Receiver` 的替代 trait，
/// 这就是它现在叫作 `LegacyReceiver` 的原因。
#[lang = "legacy_receiver"]
#[unstable(feature = "legacy_receiver_trait", issue = "none")]
#[doc(hidden)]
pub trait LegacyReceiver: PointeeSized {
    // Empty.
}

#[unstable(feature = "legacy_receiver_trait", issue = "none")]
impl<T: PointeeSized> LegacyReceiver for &T {}

#[unstable(feature = "legacy_receiver_trait", issue = "none")]
impl<T: PointeeSized> LegacyReceiver for &mut T {}
