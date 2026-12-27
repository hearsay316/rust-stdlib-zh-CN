use crate::pin::Pin;

/// 析构函数中的自定义代码。
///
/// 当一个值不再需要时，Rust 会对它运行一个“析构函数”。
/// 一个值不再需要的最常见方式是它离开
/// 作用域。析构函数也可能在其他情况下运行，但我们在
/// 这里的例子中只关注作用域。要了解其中一些其他情况，
/// 请看 [reference][the reference] 中关于析构函数的部分。
///
/// [the reference]: https://doc.rust-lang.org/reference/destructors.html
///
/// 这个析构函数由两个部分组成：
/// - 为那个值调用 `Drop::drop`，如果这个特殊的 `Drop` trait 为它的类型实现了。
/// - 自动生成的“丢弃胶水”，它递归调用
///   这个值所有字段的析构函数。
///
/// 由于 Rust 自动调用所有包含字段的析构函数，
/// 在大多数情况下你不必实现 `Drop`。但在有些情况下
/// 它是有用的，例如对于直接管理某种资源的类型。
/// 那种资源可能是内存，可能是文件描述符，可能是网络套接字。
/// 一旦这个类型的一个值不再被使用，它应该通过释放内存或
/// 关闭文件或套接字来“清理”它的资源。这是
/// 析构函数的工作，因此也是 `Drop::drop` 的工作。
///
/// ## <a id="examples"></a>示例
///
/// 要看看析构函数的实际作用，让我们看看下面的程序：
///
/// ```rust
/// struct HasDrop;
///
/// impl Drop for HasDrop {
///     fn drop(&mut self) {
///         println!("Dropping HasDrop!");
///     }
/// }
///
/// struct HasTwoDrops {
///     one: HasDrop,
///     two: HasDrop,
/// }
///
/// impl Drop for HasTwoDrops {
///     fn drop(&mut self) {
///         println!("Dropping HasTwoDrops!");
///     }
/// }
///
/// fn main() {
///     let _x = HasTwoDrops { one: HasDrop, two: HasDrop };
///     println!("Running!");
/// }
/// ```
///
/// Rust 会先为 `_x` 调用 `Drop::drop`，然后为 `_x.one` 和 `_x.two` 都调用，
/// 这意味着运行它会打印
///
/// ```text
/// Running!
/// Dropping HasTwoDrops!
/// Dropping HasDrop!
/// Dropping HasDrop!
/// ```
///
/// 即使我们移除 `HasTwoDrop` 的 `Drop` 实现，它的字段的析构函数仍然会被调用。
/// 这会得到
///
/// ```test
/// Running!
/// Dropping HasDrop!
/// Dropping HasDrop!
/// ```
///
/// ## <a id="you-cannot-call-dropdrop-yourself"></a>你不能自己调用 `Drop::drop`
///
/// 因为 `Drop::drop` 是用来清理一个值的，在这个方法被调用
/// 之后使用这个值可能是危险的。由于 `Drop::drop` 不取得它的输入的所有权，
/// Rust 通过不允许你直接调用 `Drop::drop` 来防止误用。
///
/// 换句话说，如果你试图在上面的例子中显式调用 `Drop::drop`，你会得到一个编译器错误。
///
/// 如果你想显式调用一个值的析构函数，可以改用 [`mem::drop`]。
///
/// [`mem::drop`]: drop
///
/// ## <a id="drop-order"></a>丢弃顺序
///
/// 不过，我们的两个 `HasDrop` 中哪个先被丢弃？对于结构体，这和
/// 它们声明的顺序相同：先是 `one`，然后是 `two`。如果你想自己
/// 试试，可以把上面的 `HasDrop` 改成包含一些数据，例如一个
/// 整数，然后在 `Drop` 内部的 `println!` 中使用它。这个行为是由
/// 语言保证的。
///
/// 和结构体不同，局部变量按相反的顺序被丢弃：
///
/// ```rust
/// struct Foo;
///
/// impl Drop for Foo {
///     fn drop(&mut self) {
///         println!("Dropping Foo!")
///     }
/// }
///
/// struct Bar;
///
/// impl Drop for Bar {
///     fn drop(&mut self) {
///         println!("Dropping Bar!")
///     }
/// }
///
/// fn main() {
///     let _foo = Foo;
///     let _bar = Bar;
/// }
/// ```
///
/// 这会打印
///
/// ```text
/// Dropping Bar!
/// Dropping Foo!
/// ```
///
/// 完整的规则请看[reference][the reference]。
///
/// [the reference]: https://doc.rust-lang.org/reference/destructors.html
///
/// ## <a id="copy-and-drop-are-exclusive"></a>`Copy` 和 `Drop` 是互斥的
///
/// 你不能在同一个类型上同时实现 [`Copy`] 和 `Drop`。是
/// `Copy` 的类型会被编译器隐式复制，使得很
/// 难预测析构函数何时以及多频繁地被执行。因此，
/// 这些类型不能有析构函数。
///
/// ## Drop check
///
/// 丢弃和借用检查器有一些微妙的交互：当一个类型 `T` 的某个变量离开作用域而被隐式
/// 丢弃时，借用检查器需要确保
/// 此刻调用 `T` 的析构函数是安全的。特别是，递归丢弃
/// `T` 的所有字段也必须是安全的。例如，像下面这样的代码
/// 被拒绝是至关重要的：
///
/// ```compile_fail,E0597
/// use std::cell::Cell;
///
/// struct S<'a>(Cell<Option<&'a S<'a>>>, Box<i32>);
/// impl Drop for S<'_> {
///     fn drop(&mut self) {
///         if let Some(r) = self.0.get() {
///             // Print the contents of the `Box` in `r`.
///             println!("{}", r.1);
///         }
///     }
/// }
///
/// fn main() {
///     // Set up two `S` that point to each other.
///     let s1 = S(Cell::new(None), Box::new(42));
///     let s2 = S(Cell::new(Some(&s1)), Box::new(42));
///     s1.0.set(Some(&s2));
///     // Now they both get dropped. But whichever is the 2nd one
///     // to be dropped will access the `Box` in the first one,
///     // which is a use-after-free!
/// }
/// ```
///
/// Nomicon 更详细地讨论了 [drop check 的必要性][drop check]。
///
/// 为了拒绝这样的代码，“drop check”分析确定哪些类型和生命周期需要
/// 在 `T` 被丢弃时仍然是活的。这个分析的确切细节还没有
/// 被稳定地保证，并且**可能改变**。目前，这个分析的工作方式如下：
/// - 如果 `T` 没有丢弃胶水，那么平凡地，不要求任何东西是活的。如果
///   `T` 和它的任何（递归的）字段都没有析构函数（`impl Drop`），就是这种情况。[`PhantomData`]、
///   长度为 0 的数组和 [`ManuallyDrop`] 被认为永远没有析构函数，无论
///   它们的字段类型是什么。
/// - 如果 `T` 有丢弃胶水，那么对于被 `T` 的任何字段*拥有*的所有类型 `U`，
///   递归地添加 `U` 被丢弃时需要是活的的类型和生命周期。
///   拥有的类型集合是通过递归遍历 `T` 来确定的：
///   - 递归下降穿过 `PhantomData`、`Box`、元组和数组（不包括长度为
///     0 的数组）。
///   - 在引用和裸指针类型以及函数指针和函数项处停下；
///     它们不拥有任何东西。
///   - 在非复合类型处停下（在当前语境中仍是泛型的类型参数，以及
///     像整数和 `bool` 这样的基本类型）；这些类型是被拥有的。
///   - 当遇到一个带有 `impl Drop` 的 ADT 时，在那里停下；这个类型是被拥有的。
///   - 当遇到一个没有 `impl Drop` 的 ADT 时，递归下降到它的字段。（对于 `enum`，
///     考虑所有变体的所有字段。）
/// - 此外，如果 `T` 实现了 `Drop`，那么 `T` 的所有泛型（生命周期和类型）参数都
///   必须是活的。
///
/// 在上面的例子中，最后一条意味着当 `S<'a>` 被丢弃时 `'a` 必须是活的，
/// 因此这个例子被拒绝。如果我们移除 `impl Drop`，这个存活要求
/// 就消失了，这个例子就被接受。
///
/// 有一种不稳定的方式可以让一个类型退出最后一条；这叫作“drop
/// check eyepatch”或者 `may_dangle`。关于这个仅限 nightly 的特性的更多细节，请看
/// [Nomicon 中的讨论][nomicon]。
///
/// [`ManuallyDrop`]: crate::mem::ManuallyDrop
/// [`PhantomData`]: crate::marker::PhantomData
/// [drop check]: ../../nomicon/dropck.html
/// [nomicon]: ../../nomicon/phantom-data.html#an-exception-the-special-case-of-the-standard-library-and-its-unstable-may_dangle
#[lang = "drop"]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_destruct", issue = "133214")]
pub const trait Drop {
    /// 为这个类型执行析构函数。
    ///
    /// 当这个值离开作用域时，这个方法会被隐式调用，
    /// 并且不能被显式调用（这是编译器错误 [E0040]）。
    /// 不过，prelude 中的 [`mem::drop`] 函数可以
    /// 用来调用参数的 `Drop` 实现。
    ///
    /// 当这个方法被调用时，`self` 还没有被释放。
    /// 那只会在这个方法结束之后发生。
    /// 如果不是这样，`self` 就会是一个悬垂引用。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 实现通常应该避免 [`panic!`]，因为 `drop()` 本身可能
    /// 在由于 panic 而展开的过程中被调用，如果 `drop()` 在这种情况下 panic（“双重
    /// panic”），这很可能会中止程序。可以先检查 [`panicking()`]，
    /// 对于一个正在报告“你在它被丢弃之前还没有用完它”这类 bug 的 `Drop` 实现来说，
    /// 这可能是可取的；但大多数类型应该只是清理
    /// 它们拥有的分配或其他资源，并从 `drop()` 正常返回，无论
    /// 它们处于什么状态。
    ///
    /// 注意，即使它 panic 了，这个值也被认为是已丢弃的；
    /// 你不能让 `drop` 再次被调用。这通常由
    /// 编译器自动处理，但在使用不安全代码时，有时会
    /// 无意中发生，特别是在使用 [`ptr::drop_in_place`] 时。
    ///
    /// [E0040]: ../../error_codes/E0040.html
    /// [`panic!`]: crate::panic!
    /// [`panicking()`]: ../../std/thread/fn.panicking.html
    /// [`mem::drop`]: drop
    /// [`ptr::drop_in_place`]: crate::ptr::drop_in_place
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_default_body_unstable(feature = "pin_ergonomics", issue = "130494")]
    fn drop(&mut self) {
        // SAFETY: `self` is pinned till after dropped.
        unsafe { Drop::pin_drop(Pin::new_unchecked(self)) }
    }

    /// 为这个类型执行析构函数，但和 [`Drop::drop`] 不同，它要求 `self`
    /// 是被固定的。
    ///
    /// 通过实现这个方法而不是 [`Drop::drop`]，接收者类型 [`Pin<&mut Self>`]
    /// 确保这个值在被释放之前一直是固定的（更多细节请看 [`std::pin` 模块文档][`std::pin` module docs]），
    /// 这让我们能安全地支持 `Self` 类型的字段投影。
    ///
    /// 对于支持固定投影的类型（也就是标有 `#[pin_v2]` 的类型），必须使用这个方法。
    ///
    /// 对于任何类型，[`Drop::drop`] 和 [`Drop::pin_drop`] 中至少且至多应该实现
    /// 其中一个。
    ///
    /// 更多细节另请参阅 [`Drop::drop`]。
    ///
    /// [`Drop::drop`]: crate::ops::Drop::drop
    /// [`Drop::pin_drop`]: crate::ops::Drop::pin_drop
    /// [`Pin<&mut Self>`]: crate::pin::Pin
    /// [`std::pin` module docs]: crate::pin
    #[unstable(feature = "pin_ergonomics", issue = "130494")]
    fn pin_drop(self: Pin<&mut Self>) {}
}
