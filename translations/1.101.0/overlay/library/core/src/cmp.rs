//! 用于比较值和给值排序的工具。
//!
//! 这个模块包含了各种用于比较值和给值排序的工具。简要
//! 总结如下：
//!
//! * [`PartialEq<Rhs>`] 重载了 `==` 和 `!=` 运算符（重载的意思是：让自己定义的类型也能用这些运算符）。如果
//!   `Rhs`（运算符右边的类型）就是 `Self`，这个 trait（特征，一类类型共同遵守的规则）对应的是一种
//!   部分等价关系（不完整的等价关系）。
//! * [`Eq`] 表明重载后的 `==` 运算符对应的是
//!   等价关系（比较起来和数学上的“相等”一样讲得通）。
//! * [`Ord`] 和 [`PartialOrd`] 这两个 trait 让你可以为值定义全序（任意两个值都能比出先后）和
//!   偏序（有些值之间无法比较）。实现它们会重载
//!   `<`、`<=`、`>` 和 `>=` 运算符。
//! * [`Ordering`] 是一个枚举（只有固定几种取值的类型），由 [`Ord`] 和
//!   [`PartialOrd`] 的主要函数返回，用来说明两个值的大小关系（小于、等于或
//!   大于）。
//! * [`Reverse`] 是一个结构体，让你可以轻松地把大小顺序反过来。
//! * [`max`] 和 [`min`] 是两个函数，它们基于 [`Ord`]，让你
//!   可以求出两个值中较大的或较小的那个。
//!
//! 更多细节请查看列表中每一项各自的文档。
//!
//! [`max`]: Ord::max
//! [`min`]: Ord::min

#![stable(feature = "rust1", since = "1.0.0")]

mod bytewise;
mod clamp;
pub(crate) use bytewise::BytewiseEq;
#[unstable(feature = "clamp_bounds", issue = "147781")]
pub use clamp::ClampBounds;

use self::Ordering::*;
use crate::marker::{Destruct, PointeeSized};
use crate::ops::ControlFlow;

/// 用相等运算符进行比较的 trait。
///
/// 为类型实现这个 trait，就能让 `==` 和 `!=` 运算符用在
/// 这些类型上。
///
/// `x.eq(y)` 也可以写成 `x == y`，`x.ne(y)` 也可以写成 `x != y`。
/// 在本文档后面的部分，我们使用这种更容易读的中缀写法（把运算符写在两个值中间）。
///
/// 有些类型不具有完整的等价关系，这个 trait 让它们也能用相等运算符来比较。例如，浮点数
/// （带小数点的数）就属于这种情况：
/// `NaN != NaN`，所以浮点类型实现了 `PartialEq`，却没有实现
/// [`trait@Eq`]。严格来说，当 `Rhs == Self` 时，这个 trait 对应的是一种
/// [部分等价关系][partial equivalence relation]。
///
/// [partial equivalence relation]: https://en.wikipedia.org/wiki/Partial_equivalence_relation
///
/// 实现必须保证 `eq` 和 `ne` 彼此一致：
///
/// - `a != b` 当且仅当 `!(a == b)`。
///
/// `ne` 的默认实现已经提供了这种一致性，而且几乎
/// 总是够用。没有非常充分的理由，不应该覆盖（换成自己写的版本）它。
///
/// 如果也为 `Self` 和 `Rhs` 实现了 [`PartialOrd`] 或 [`Ord`]，那么它们的方法也必须
/// 与 `PartialEq` 保持一致（确切的要求请看这两个 trait 的
/// 文档）。只派生（让编译器自动生成实现）其中一部分 trait、却手动实现另一部分时，
/// 很容易不小心让它们互相矛盾。
///
/// 相等关系 `==` 必须满足下面这些条件
/// （对所有类型为 `A`、`B`、`C` 的 `a`、`b`、`c` 都成立）：
///
/// - **对称性**：如果 `A: PartialEq<B>` 且 `B: PartialEq<A>`，那么 **`a == b`
///   就能推出 `b == a`**；并且
///
/// - **传递性**：如果 `A: PartialEq<B>`、`B: PartialEq<C>`，并且 `A:
///   PartialEq<C>`，那么 **`a == b` 且 `b == c` 就能推出 `a == c`**。
///   这一点对更长的链也必须成立，例如当 `A: PartialEq<B>`、`B: PartialEq<C>`、
///   `C: PartialEq<D>` 以及 `A: PartialEq<D>` 都存在时。
///
/// 注意，`B: PartialEq<A>`（对应对称性）和 `A: PartialEq<C>`
/// （对应传递性）这些实现并不是必须存在的，但只要它们确实存在，
/// 这些要求就对它们适用。
///
/// 违反这些要求属于逻辑错误（程序的做法不符合规则）。逻辑错误会导致什么行为并没有
/// 明确规定，但使用这个 trait 的人必须保证这样的逻辑错误*不会*导致
/// 未定义行为（Rust 不规定会发生什么）。这意味着 `unsafe` 代码**不得**依赖这些
/// 方法的正确性。
///
/// ## <a id="cross-crate-considerations"></a>跨 crate 的注意事项
///
/// 当一个 crate（包）为另一个 crate 的类型实现 `PartialEq` 时（也就是说，想让自己的一种类型能和
/// 另一个 crate 里的类型比较，比如和标准库里的类型比较），要遵守上面这些要求就会变得比较棘手。
/// 我们的建议是：永远不要为外部类型（不是你自己 crate 里定义的类型）实现这个 trait。也就是说，这样的 crate 应该
/// 写 `impl PartialEq<ForeignType> for LocalType`，但
/// *不应该*写 `impl PartialEq<LocalType> for ForeignType`。
///
/// 这样就避免了传递链（一环扣一环的比较关系）来回跨越 crate 边界所带来的问题：对于所有本地
/// 类型 `T`，你都可以假定：不会有别的 crate 添加能用来比较 `T == U` 的 `impl`。
/// 换句话说，如果别的 crate 添加了 `impl`，使得能搭出更长的传递链 `U1 == ...
/// == T == V1 == ...`，那么出现在 `T` 右边的所有类型，都必须是
/// 定义 `T` 的 crate 已经认识的类型。这样就排除了这样的传递链：下游 crate（依赖你这个 crate 的 crate）
/// 能通过添加新的 `impl`，把外部类型之间的比较“拼接”起来，而且拼出来的结果违反了
/// 传递性。
///
/// 不写这种针对外部类型的 `impl`，还能避免向前兼容（别处的改动不会弄坏现有代码）方面的问题：否则某个 crate
/// 多加几个 `PartialEq` 实现，就可能让下游 crate 构建失败。
///
/// ## <a id="derivable"></a>可派生
///
/// 这个 trait 可以配合 `#[derive]` 使用。在结构体上用 `derive` 派生它时，两个
/// 实例相等的条件是所有字段都相等；只要有任何一个
/// 字段不相等，它们就不相等。在枚举上用 `derive` 派生它时，如果两个实例
/// 是同一个变体（枚举的一种取值），并且所有字段都相等，那么它们相等。
///
/// ## <a id="how-can-i-implement-partialeq"></a>如何实现 `PartialEq`？
///
/// 下面是一个示例实现，在这个应用场景中，只要两本书的 ISBN 相同，
/// 就把它们看作同一本书，哪怕它们的格式不同：
///
/// ```
/// enum BookFormat {
///     Paperback,
///     Hardback,
///     Ebook,
/// }
///
/// struct Book {
///     isbn: i32,
///     format: BookFormat,
/// }
///
/// impl PartialEq for Book {
///     fn eq(&self, other: &Self) -> bool {
///         self.isbn == other.isbn
///     }
/// }
///
/// let b1 = Book { isbn: 3, format: BookFormat::Paperback };
/// let b2 = Book { isbn: 3, format: BookFormat::Ebook };
/// let b3 = Book { isbn: 10, format: BookFormat::Paperback };
///
/// assert!(b1 == b2);
/// assert!(b1 != b3);
/// ```
///
/// ## <a id="how-can-i-compare-two-different-types"></a>如何比较两个不同的类型？
///
/// 能拿来比较的类型由 `PartialEq` 的类型参数控制。
/// 例如，我们把前面的代码稍微改一下：
///
/// ```
/// // The derive implements <BookFormat> == <BookFormat> comparisons
/// #[derive(PartialEq)]
/// enum BookFormat {
///     Paperback,
///     Hardback,
///     Ebook,
/// }
///
/// struct Book {
///     isbn: i32,
///     format: BookFormat,
/// }
///
/// // Implement <Book> == <BookFormat> comparisons
/// impl PartialEq<BookFormat> for Book {
///     fn eq(&self, other: &BookFormat) -> bool {
///         self.format == *other
///     }
/// }
///
/// // Implement <BookFormat> == <Book> comparisons
/// impl PartialEq<Book> for BookFormat {
///     fn eq(&self, other: &Book) -> bool {
///         *self == other.format
///     }
/// }
///
/// let b1 = Book { isbn: 3, format: BookFormat::Paperback };
///
/// assert!(b1 == BookFormat::Paperback);
/// assert!(BookFormat::Ebook != b1);
/// ```
///
/// 把 `impl PartialEq for Book` 改成 `impl PartialEq<BookFormat> for Book`，
/// 就允许 `BookFormat` 类型的值和 `Book` 类型的值互相比较。
///
/// 上面这种比较忽略了结构体的某些字段，
/// 可能有危险。它很容易在不经意间违反
/// 部分等价关系的要求。例如，如果我们保留
/// 上面为 `BookFormat` 实现的 `PartialEq<Book>`，并且再添加一个
/// 为 `Book` 实现的 `PartialEq<Book>`（无论是通过 `#[derive]`，
/// 还是使用第一个例子里的手动写法），那么结果就会
/// 违反传递性：
///
/// ```should_panic
/// #[derive(PartialEq)]
/// enum BookFormat {
///     Paperback,
///     Hardback,
///     Ebook,
/// }
///
/// #[derive(PartialEq)]
/// struct Book {
///     isbn: i32,
///     format: BookFormat,
/// }
///
/// impl PartialEq<BookFormat> for Book {
///     fn eq(&self, other: &BookFormat) -> bool {
///         self.format == *other
///     }
/// }
///
/// impl PartialEq<Book> for BookFormat {
///     fn eq(&self, other: &Book) -> bool {
///         *self == other.format
///     }
/// }
///
/// fn main() {
///     let b1 = Book { isbn: 1, format: BookFormat::Paperback };
///     let b2 = Book { isbn: 2, format: BookFormat::Paperback };
///
///     assert!(b1 == BookFormat::Paperback);
///     assert!(BookFormat::Paperback == b2);
///
///     // The following should hold by transitivity but doesn't.
///     assert!(b1 == b2); // <-- PANICS
/// }
/// ```
///
/// # <a id="examples"></a>示例
///
/// ```
/// let x: u32 = 0;
/// let y: u32 = 1;
///
/// assert_eq!(x == y, false);
/// assert_eq!(x.eq(&y), false);
/// ```
///
/// [`eq`]: PartialEq::eq
/// [`ne`]: PartialEq::ne
#[lang = "partial_eq"]
#[stable(feature = "rust1", since = "1.0.0")]
#[doc(alias = "==")]
#[doc(alias = "!=")]
#[diagnostic::on_unimplemented(
    message = "can't compare `{Self}` with `{Rhs}`",
    label = "no implementation for `{Self} == {Rhs}`"
)]
#[rustc_diagnostic_item = "PartialEq"]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
pub const trait PartialEq<Rhs: PointeeSized = Self>: PointeeSized {
    /// 相等运算符 `==`。
    ///
    /// “等于”运算符 `==` 的实现：
    /// 检查它的两个参数是否相等。
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "cmp_partialeq_eq"]
    fn eq(&self, other: &Rhs) -> bool;

    /// 不等运算符 `!=`。
    ///
    /// “不等于”运算符，或者说“不同于”运算符 `!=` 的实现：
    /// 检查它的两个参数是否不同。
    ///
    /// # <a id="default-implementation"></a>默认实现
    /// 不等运算符的默认实现只是
    /// 调用相等运算符的实现，再把结果取反。
    ///
    /// 没有好的理由，就不应该覆盖这个默认实现；
    /// 比如，需要把调用转发给另一个 PartialEq 实现的时候，才值得覆盖。
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "cmp_partialeq_ne"]
    fn ne(&self, other: &Rhs) -> bool {
        !self.eq(other)
    }
}

/// 派生宏（让编译器自动生成实现代码的宏），用于生成 [`PartialEq`] trait 的实现。
/// 这个宏的行为在[这里](PartialEq#derivable)有详细说明。
#[rustc_builtin_macro]
#[stable(feature = "builtin_macro_prelude", since = "1.38.0")]
#[allow_internal_unstable(core_intrinsics, structural_match)]
pub macro PartialEq($item:item) {
    /* compiler built-in */
}

/// 为对应[等价关系](
/// https://en.wikipedia.org/wiki/Equivalence_relation)的比较而设的 trait。
///
/// 它和 [`PartialEq`] 的主要区别在于多了一条自反性要求（每个值都必须等于它自己）。一个
/// 实现了 [`PartialEq`] 的类型保证：对所有的 `a`、`b` 和 `c`：
///
/// - 对称性：`a == b` 能推出 `b == a`
/// - 传递性：`a == b` 且 `b == c` 能推出 `a == c`
/// - 一致性：`a != b` 当且仅当 `!(a == b)`
///
/// `Eq` 建立在 [`PartialEq`] 之上，它还意味着：
///
/// - 自反性：`a == a`
///
/// 这条性质编译器无法检查，所以 `Eq` 是一个没有任何方法的 trait。
///
/// 违反这条性质属于逻辑错误（程序的做法不符合规则）。逻辑错误会导致什么行为并没有
/// 明确规定，但使用这个 trait 的人必须保证这样的逻辑错误*不会*导致
/// 未定义行为（Rust 不规定会发生什么）。这意味着 `unsafe` 代码**不得**依赖这些
/// 方法的正确性。
///
/// 像 [`f32`] 和 [`f64`] 这样的浮点类型只实现了 [`PartialEq`]，*没有*实现 `Eq`
/// 因为 `NaN` != `NaN`。
///
/// ## <a id="derivable"></a>可派生
///
/// 这个 trait 可以配合 `#[derive]` 使用。用 `derive` 派生它时，因为 `Eq` 没有额外的方法，
/// 所以它只是在告诉编译器：这是一个等价关系，而不是
/// 部分等价关系。注意，`derive` 这种做法要求所有字段都是 `Eq`，而这
/// 并不总是我们想要的。
///
/// ## <a id="how-can-i-implement-eq"></a>如何实现 `Eq`？
///
/// 如果你不能用 `derive` 这种做法，就直接声明你的类型实现了 `Eq`（它没有
/// 额外的方法）：
///
/// ```
/// enum BookFormat {
///     Paperback,
///     Hardback,
///     Ebook,
/// }
///
/// struct Book {
///     isbn: i32,
///     format: BookFormat,
/// }
///
/// impl PartialEq for Book {
///     fn eq(&self, other: &Self) -> bool {
///         self.isbn == other.isbn
///     }
/// }
///
/// impl Eq for Book {}
/// ```
#[doc(alias = "==")]
#[doc(alias = "!=")]
#[stable(feature = "rust1", since = "1.0.0")]
#[lang = "eq"]
#[rustc_diagnostic_item = "Eq"]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
pub const trait Eq: [const] PartialEq<Self> + PointeeSized {
    // This method was used solely by `#[derive(Eq)]` to assert that every component of a
    // type implements `Eq` itself.
    //
    // This should never be implemented by hand.
    #[doc(hidden)]
    #[coverage(off)]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "assert_receiver_is_total_eq"]
    #[deprecated(since = "1.95.0", note = "implementation detail of `#[derive(Eq)]`")]
    fn assert_receiver_is_total_eq(&self) {}

    // FIXME (#152504): this method is used solely by `#[derive(Eq)]` to assert that
    // every component of a type implements `Eq` itself. It will be removed again soon.
    #[doc(hidden)]
    #[coverage(off)]
    #[unstable(feature = "derive_eq_internals", issue = "none")]
    fn assert_fields_are_eq(&self) {}
}

/// 派生宏（让编译器自动生成实现代码的宏），用于生成 [`Eq`] trait 的实现。
/// 这个宏的行为在[这里](Eq#derivable)有详细说明。
#[rustc_builtin_macro]
#[stable(feature = "builtin_macro_prelude", since = "1.38.0")]
#[allow_internal_unstable(core_intrinsics, derive_eq_internals, structural_match)]
#[allow_internal_unstable(coverage_attribute)]
pub macro Eq($item:item) {
    /* compiler built-in */
}

// FIXME: this struct is used solely by #[derive] to
// assert that every component of a type implements Eq.
//
// This struct should never appear in user code.
#[doc(hidden)]
#[allow(missing_debug_implementations)]
#[unstable(
    feature = "derive_eq_internals",
    reason = "deriving hack, should not be public",
    issue = "none"
)]
pub struct AssertParamIsEq<T: Eq + PointeeSized> {
    _field: crate::marker::PhantomData<T>,
}

/// `Ordering` 是比较两个值得到的结果。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::cmp::Ordering;
///
/// assert_eq!(1.cmp(&2), Ordering::Less);
///
/// assert_eq!(1.cmp(&1), Ordering::Equal);
///
/// assert_eq!(2.cmp(&1), Ordering::Greater);
/// ```
#[derive(Copy, Debug, Hash)]
#[derive_const(Clone, Eq, PartialOrd, Ord, PartialEq)]
#[stable(feature = "rust1", since = "1.0.0")]
// This is a lang item only so that `BinOp::Cmp` in MIR can return it.
// It has no special behavior, but does require that the three variants
// `Less`/`Equal`/`Greater` remain `-1_i8`/`0_i8`/`+1_i8` respectively.
#[lang = "Ordering"]
#[repr(i8)]
pub enum Ordering {
    /// 被比较的一个值小于另一个值时的比较结果。
    #[stable(feature = "rust1", since = "1.0.0")]
    Less = -1,
    /// 被比较的一个值等于另一个值时的比较结果。
    #[stable(feature = "rust1", since = "1.0.0")]
    Equal = 0,
    /// 被比较的一个值大于另一个值时的比较结果。
    #[stable(feature = "rust1", since = "1.0.0")]
    Greater = 1,
}

impl Ordering {
    #[inline]
    const fn as_raw(self) -> i8 {
        // FIXME(const-hack): just use `PartialOrd` against `Equal` once that's const
        crate::intrinsics::discriminant_value(&self)
    }

    /// 如果比较结果是 `Equal` 变体（枚举的一种取值），返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// assert_eq!(Ordering::Less.is_eq(), false);
    /// assert_eq!(Ordering::Equal.is_eq(), true);
    /// assert_eq!(Ordering::Greater.is_eq(), false);
    /// ```
    #[inline]
    #[must_use]
    #[rustc_const_stable(feature = "ordering_helpers", since = "1.53.0")]
    #[stable(feature = "ordering_helpers", since = "1.53.0")]
    pub const fn is_eq(self) -> bool {
        // All the `is_*` methods are implemented as comparisons against zero
        // to follow how clang's libcxx implements their equivalents in
        // <https://github.com/llvm/llvm-project/blob/60486292b79885b7800b082754153202bef5b1f0/libcxx/include/__compare/is_eq.h#L23-L28>

        self.as_raw() == 0
    }

    /// 如果比较结果不是 `Equal` 变体，返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// assert_eq!(Ordering::Less.is_ne(), true);
    /// assert_eq!(Ordering::Equal.is_ne(), false);
    /// assert_eq!(Ordering::Greater.is_ne(), true);
    /// ```
    #[inline]
    #[must_use]
    #[rustc_const_stable(feature = "ordering_helpers", since = "1.53.0")]
    #[stable(feature = "ordering_helpers", since = "1.53.0")]
    pub const fn is_ne(self) -> bool {
        self.as_raw() != 0
    }

    /// 如果比较结果是 `Less` 变体，返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// assert_eq!(Ordering::Less.is_lt(), true);
    /// assert_eq!(Ordering::Equal.is_lt(), false);
    /// assert_eq!(Ordering::Greater.is_lt(), false);
    /// ```
    #[inline]
    #[must_use]
    #[rustc_const_stable(feature = "ordering_helpers", since = "1.53.0")]
    #[stable(feature = "ordering_helpers", since = "1.53.0")]
    pub const fn is_lt(self) -> bool {
        self.as_raw() < 0
    }

    /// 如果比较结果是 `Greater` 变体，返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// assert_eq!(Ordering::Less.is_gt(), false);
    /// assert_eq!(Ordering::Equal.is_gt(), false);
    /// assert_eq!(Ordering::Greater.is_gt(), true);
    /// ```
    #[inline]
    #[must_use]
    #[rustc_const_stable(feature = "ordering_helpers", since = "1.53.0")]
    #[stable(feature = "ordering_helpers", since = "1.53.0")]
    pub const fn is_gt(self) -> bool {
        self.as_raw() > 0
    }

    /// 如果比较结果是 `Less` 或 `Equal` 变体，返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// assert_eq!(Ordering::Less.is_le(), true);
    /// assert_eq!(Ordering::Equal.is_le(), true);
    /// assert_eq!(Ordering::Greater.is_le(), false);
    /// ```
    #[inline]
    #[must_use]
    #[rustc_const_stable(feature = "ordering_helpers", since = "1.53.0")]
    #[stable(feature = "ordering_helpers", since = "1.53.0")]
    pub const fn is_le(self) -> bool {
        self.as_raw() <= 0
    }

    /// 如果比较结果是 `Greater` 或 `Equal` 变体，返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// assert_eq!(Ordering::Less.is_ge(), false);
    /// assert_eq!(Ordering::Equal.is_ge(), true);
    /// assert_eq!(Ordering::Greater.is_ge(), true);
    /// ```
    #[inline]
    #[must_use]
    #[rustc_const_stable(feature = "ordering_helpers", since = "1.53.0")]
    #[stable(feature = "ordering_helpers", since = "1.53.0")]
    pub const fn is_ge(self) -> bool {
        self.as_raw() >= 0
    }

    /// 把 `Ordering` 反过来。
    ///
    /// * `Less` 变成 `Greater`。
    /// * `Greater` 变成 `Less`。
    /// * `Equal` 变成 `Equal`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本行为：
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// assert_eq!(Ordering::Less.reverse(), Ordering::Greater);
    /// assert_eq!(Ordering::Equal.reverse(), Ordering::Equal);
    /// assert_eq!(Ordering::Greater.reverse(), Ordering::Less);
    /// ```
    ///
    /// 这个方法可以用来把比较顺序反过来：
    ///
    /// ```
    /// let data: &mut [_] = &mut [2, 10, 5, 8];
    ///
    /// // sort the array from largest to smallest.
    /// data.sort_by(|a, b| a.cmp(b).reverse());
    ///
    /// let b: &mut [_] = &mut [10, 8, 5, 2];
    /// assert!(data == b);
    /// ```
    #[inline]
    #[must_use]
    #[rustc_const_stable(feature = "const_ordering", since = "1.48.0")]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const fn reverse(self) -> Ordering {
        match self {
            Less => Greater,
            Equal => Equal,
            Greater => Less,
        }
    }

    /// 把两个比较结果串联起来。
    ///
    /// 如果它不是 `Equal`，就返回 `self`；否则返回 `other`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// let result = Ordering::Equal.then(Ordering::Less);
    /// assert_eq!(result, Ordering::Less);
    ///
    /// let result = Ordering::Less.then(Ordering::Equal);
    /// assert_eq!(result, Ordering::Less);
    ///
    /// let result = Ordering::Less.then(Ordering::Greater);
    /// assert_eq!(result, Ordering::Less);
    ///
    /// let result = Ordering::Equal.then(Ordering::Equal);
    /// assert_eq!(result, Ordering::Equal);
    ///
    /// let x: (i64, i64, i64) = (1, 2, 7);
    /// let y: (i64, i64, i64) = (1, 5, 3);
    /// let result = x.0.cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2));
    ///
    /// assert_eq!(result, Ordering::Less);
    /// ```
    #[inline]
    #[must_use]
    #[rustc_const_stable(feature = "const_ordering", since = "1.48.0")]
    #[stable(feature = "ordering_chaining", since = "1.17.0")]
    pub const fn then(self, other: Ordering) -> Ordering {
        match self {
            Equal => other,
            _ => self,
        }
    }

    /// 把比较结果和给定的函数串联起来。
    ///
    /// 如果它不是 `Equal`，就返回 `self`；否则调用 `f` 并
    /// 返回它的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// let result = Ordering::Equal.then_with(|| Ordering::Less);
    /// assert_eq!(result, Ordering::Less);
    ///
    /// let result = Ordering::Less.then_with(|| Ordering::Equal);
    /// assert_eq!(result, Ordering::Less);
    ///
    /// let result = Ordering::Less.then_with(|| Ordering::Greater);
    /// assert_eq!(result, Ordering::Less);
    ///
    /// let result = Ordering::Equal.then_with(|| Ordering::Equal);
    /// assert_eq!(result, Ordering::Equal);
    ///
    /// let x: (i64, i64, i64) = (1, 2, 7);
    /// let y: (i64, i64, i64) = (1, 5, 3);
    /// let result = x.0.cmp(&y.0).then_with(|| x.1.cmp(&y.1)).then_with(|| x.2.cmp(&y.2));
    ///
    /// assert_eq!(result, Ordering::Less);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "ordering_chaining", since = "1.17.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    pub const fn then_with<F>(self, f: F) -> Ordering
    where
        F: [const] FnOnce() -> Ordering + [const] Destruct,
    {
        match self {
            Equal => f(),
            _ => self,
        }
    }
}

/// 用于反向排序的辅助结构体。
///
/// 这个结构体是一个辅助工具，可以配合 [`Vec::sort_by_key`] 这样的函数使用，
/// 用来把键（排序时依据的那个值）的一部分按相反的顺序排序。
///
/// [`Vec::sort_by_key`]: ../../std/vec/struct.Vec.html#method.sort_by_key
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::cmp::Reverse;
///
/// let mut v = vec![1, 2, 3, 4, 5, 6];
/// v.sort_by_key(|&num| (num > 3, Reverse(num)));
/// assert_eq!(v, vec![3, 2, 1, 6, 5, 4]);
/// ```
#[derive(Copy, Debug, Hash)]
#[derive_const(PartialEq, Eq, Default)]
#[stable(feature = "reverse_cmp_key", since = "1.19.0")]
#[repr(transparent)]
pub struct Reverse<T>(#[stable(feature = "reverse_cmp_key", since = "1.19.0")] pub T);

#[stable(feature = "reverse_cmp_key", since = "1.19.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T: [const] PartialOrd> PartialOrd for Reverse<T> {
    #[inline]
    fn partial_cmp(&self, other: &Reverse<T>) -> Option<Ordering> {
        other.0.partial_cmp(&self.0)
    }

    #[inline]
    fn lt(&self, other: &Self) -> bool {
        other.0 < self.0
    }
    #[inline]
    fn le(&self, other: &Self) -> bool {
        other.0 <= self.0
    }
    #[inline]
    fn gt(&self, other: &Self) -> bool {
        other.0 > self.0
    }
    #[inline]
    fn ge(&self, other: &Self) -> bool {
        other.0 >= self.0
    }
}

#[stable(feature = "reverse_cmp_key", since = "1.19.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T: [const] Ord> Ord for Reverse<T> {
    #[inline]
    fn cmp(&self, other: &Reverse<T>) -> Ordering {
        other.0.cmp(&self.0)
    }
}

#[stable(feature = "reverse_cmp_key", since = "1.19.0")]
impl<T: Clone> Clone for Reverse<T> {
    #[inline]
    fn clone(&self) -> Reverse<T> {
        Reverse(self.0.clone())
    }

    #[inline]
    fn clone_from(&mut self, source: &Self) {
        self.0.clone_from(&source.0)
    }
}

/// 一种成对的类型：比较大小和判断相等时只看 `key`，忽略 `value`。
///
/// 例如，可以用它把 `Iterator::min_by_key` 实现为 `map`+`min`。
#[derive(Debug, Copy, Clone)]
pub(crate) struct KeyAndValue<K, V> {
    pub key: K,
    pub value: V,
}
impl<K: PartialEq, V> PartialEq for KeyAndValue<K, V> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
    #[inline]
    fn ne(&self, other: &Self) -> bool {
        self.key != other.key
    }
}
impl<K: Eq, V> Eq for KeyAndValue<K, V> {}
impl<K: PartialOrd, V> PartialOrd for KeyAndValue<K, V> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        PartialOrd::partial_cmp(&self.key, &other.key)
    }
    #[inline]
    fn lt(&self, other: &Self) -> bool {
        self.key < other.key
    }
    #[inline]
    fn le(&self, other: &Self) -> bool {
        self.key <= other.key
    }
    #[inline]
    fn gt(&self, other: &Self) -> bool {
        self.key > other.key
    }
    #[inline]
    fn ge(&self, other: &Self) -> bool {
        self.key >= other.key
    }
}
impl<K: Ord, V> Ord for KeyAndValue<K, V> {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        Ord::cmp(&self.key, &other.key)
    }
}

/// 这个 trait 用于能构成[全序](https://en.wikipedia.org/wiki/Total_order)（任意两个值都能比出先后）的类型。
///
/// 实现必须与 [`PartialOrd`] 的实现保持一致，并且保证 `max`、
/// `min` 和 `clamp` 都与 `cmp` 一致：
///
/// - `partial_cmp(a, b) == Some(cmp(a, b))`。
/// - `max(a, b) == max_by(a, b, cmp)`（由默认实现保证）。
/// - `min(a, b) == min_by(a, b, cmp)`（由默认实现保证）。
/// - 对于 `a.clamp(min, max)`，请看[方法文档](#method.clamp)（由默认
///   实现保证）。
///
/// 违反这些要求属于逻辑错误（程序的做法不符合规则）。逻辑错误会导致什么行为并没有
/// 明确规定，但使用这个 trait 的人必须保证这样的逻辑错误*不会*导致
/// 未定义行为（Rust 不规定会发生什么）。这意味着 `unsafe` 代码**不得**依赖这些
/// 方法的正确性。
///
/// ## <a id="corollaries"></a>推论
///
/// 根据上述内容以及 `PartialOrd` 的要求，可以推出：对所有的 `a`、`b` 和 `c`：
///
/// - `a < b`、`a == b`、`a > b` 三者中恰好有一个为真；并且
/// - `<` 具有传递性：`a < b` 且 `b < c` 能推出 `a < c`。`==` 和
///   `>` 也必须同样具有传递性。
///
/// 从数学上讲，`<` 运算符定义了一种严格[弱序][weak order]（要求比全序宽松的排序规则）。如果 `==`
/// 符合数学上的相等，那么它还定义了一种严格[全序][total order]。
///
/// [weak order]: https://en.wikipedia.org/wiki/Weak_ordering
/// [total order]: https://en.wikipedia.org/wiki/Total_order
///
/// ## <a id="derivable"></a>可派生
///
/// 这个 trait 可以配合 `#[derive]` 使用。
///
/// 在结构体上用 `derive` 派生（让编译器自动生成实现）它时，它会生成一种
/// [字典序](https://en.wikipedia.org/wiki/Lexicographic_order)（像查词典那样逐项比较）排列，依据是结构体成员
/// 从上到下的声明顺序。
///
/// 在枚举上用 `derive` 派生它时，变体主要按它们的判别值（枚举给每个变体分配的编号）排序，其次
/// 再按它们的字段排序。默认情况下，写在上面的变体判别值最小，
/// 写在下面的变体判别值最大。下面是一个例子：
///
/// ```
/// #[derive(PartialEq, Eq, PartialOrd, Ord)]
/// enum E {
///     Top,
///     Bottom,
/// }
///
/// assert!(E::Top < E::Bottom);
/// ```
///
/// 不过，手动设置判别值可以改变这种默认行为：
///
/// ```
/// #[derive(PartialEq, Eq, PartialOrd, Ord)]
/// enum E {
///     Top = 2,
///     Bottom = 1,
/// }
///
/// assert!(E::Bottom < E::Top);
/// ```
///
/// ## <a id="lexicographical-comparison"></a>字典序比较
///
/// 字典序比较是一种具有下列性质的操作：
///  - 两个序列逐个元素进行比较。
///  - 第一个不相同的元素决定了哪个序列按字典序小于或大于
///    另一个序列。
///  - 如果一个序列是另一个序列的前缀（开头的那一段），那么较短的序列按字典序小于
///    另一个序列。
///  - 如果两个序列的各个元素都相等，并且长度相同，那么这两个序列
///    按字典序相等。
///  - 空序列按字典序小于任何非空序列。
///  - 两个空序列按字典序相等。
///
/// ## <a id="how-can-i-implement-ord"></a>如何实现 `Ord`？
///
/// `Ord` 要求这个类型同时实现 [`PartialOrd`]、[`PartialEq`] 和 [`Eq`]。
///
/// 因为 `Ord` 代表的大小关系比 [`PartialOrd`] 更强，而且 `Ord` 和
/// [`PartialOrd`] 必须保持一致，所以你必须**首先**决定怎么实现 `Ord`。你可以选择
/// 派生它，或者手动实现它。如果选择派生，就应该把四个 trait 全部派生。如果
/// 选择手动实现，就应该手动实现全部四个 trait，并且以
/// `Ord` 的实现为准。
///
/// 下面是一个例子：你想让 `Character` 只按 `health` 和
/// `experience` 来比较，不管字段 `mana`：
///
/// ```
/// use std::cmp::Ordering;
///
/// struct Character {
///     health: u32,
///     experience: u32,
///     mana: f32,
/// }
///
/// impl Ord for Character {
///     fn cmp(&self, other: &Self) -> Ordering {
///         self.experience
///             .cmp(&other.experience)
///             .then(self.health.cmp(&other.health))
///     }
/// }
///
/// impl PartialOrd for Character {
///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
///         Some(self.cmp(other))
///     }
/// }
///
/// impl PartialEq for Character {
///     fn eq(&self, other: &Self) -> bool {
///         self.health == other.health && self.experience == other.experience
///     }
/// }
///
/// impl Eq for Character {}
/// ```
///
/// 如果你只是想按某个字段的值用 `slice::sort` 给某个类型排序，那么用
/// `slice::sort_by_key` 可能更简单。
///
/// ## <a id="examples-of-incorrect-ord-implementations"></a>错误的 `Ord` 实现示例
///
/// ```
/// use std::cmp::Ordering;
///
/// #[derive(Debug)]
/// struct Character {
///     health: f32,
/// }
///
/// impl Ord for Character {
///     fn cmp(&self, other: &Self) -> std::cmp::Ordering {
///         if self.health < other.health {
///             Ordering::Less
///         } else if self.health > other.health {
///             Ordering::Greater
///         } else {
///             Ordering::Equal
///         }
///     }
/// }
///
/// impl PartialOrd for Character {
///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
///         Some(self.cmp(other))
///     }
/// }
///
/// impl PartialEq for Character {
///     fn eq(&self, other: &Self) -> bool {
///         self.health == other.health
///     }
/// }
///
/// impl Eq for Character {}
///
/// let a = Character { health: 4.5 };
/// let b = Character { health: f32::NAN };
///
/// // Mistake: floating-point values do not form a total order and using the built-in comparison
/// // operands to implement `Ord` irregardless of that reality does not change it. Use
/// // `f32::total_cmp` if you need a total order for floating-point values.
///
/// // Reflexivity requirement of `Ord` is not given.
/// assert!(a == a);
/// assert!(b != b);
///
/// // Antisymmetry requirement of `Ord` is not given. Only one of a < c and c < a is allowed to be
/// // true, not both or neither.
/// assert_eq!((a < b) as u8 + (b < a) as u8, 0);
/// ```
///
/// ```
/// use std::cmp::Ordering;
///
/// #[derive(Debug)]
/// struct Character {
///     health: u32,
///     experience: u32,
/// }
///
/// impl PartialOrd for Character {
///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
///         Some(self.cmp(other))
///     }
/// }
///
/// impl Ord for Character {
///     fn cmp(&self, other: &Self) -> std::cmp::Ordering {
///         if self.health < 50 {
///             self.health.cmp(&other.health)
///         } else {
///             self.experience.cmp(&other.experience)
///         }
///     }
/// }
///
/// // For performance reasons implementing `PartialEq` this way is not the idiomatic way, but it
/// // ensures consistent behavior between `PartialEq`, `PartialOrd` and `Ord` in this example.
/// impl PartialEq for Character {
///     fn eq(&self, other: &Self) -> bool {
///         self.cmp(other) == Ordering::Equal
///     }
/// }
///
/// impl Eq for Character {}
///
/// let a = Character {
///     health: 3,
///     experience: 5,
/// };
/// let b = Character {
///     health: 10,
///     experience: 77,
/// };
/// let c = Character {
///     health: 143,
///     experience: 2,
/// };
///
/// // Mistake: The implementation of `Ord` compares different fields depending on the value of
/// // `self.health`, the resulting order is not total.
///
/// // Transitivity requirement of `Ord` is not given. If a is smaller than b and b is smaller than
/// // c, by transitive property a must also be smaller than c.
/// assert!(a < b && b < c && c < a);
///
/// // Antisymmetry requirement of `Ord` is not given. Only one of a < c and c < a is allowed to be
/// // true, not both or neither.
/// assert_eq!((a < c) as u8 + (c < a) as u8, 2);
/// ```
///
/// [`PartialOrd`] 的文档里还有更多例子，例如，
/// [`PartialOrd`] 和 [`PartialEq`] 不一致就是错误的。
///
/// [`cmp`]: Ord::cmp
#[doc(alias = "<")]
#[doc(alias = ">")]
#[doc(alias = "<=")]
#[doc(alias = ">=")]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "Ord"]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
pub const trait Ord: [const] Eq + [const] PartialOrd<Self> + PointeeSized {
    /// 这个方法返回 `self` 和 `other` 之间的一个 [`Ordering`]。
    ///
    /// 按照惯例，`self.cmp(&other)` 返回的比较结果，和表达式
    /// `self <operator> other` 为真时相对应。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// assert_eq!(5.cmp(&10), Ordering::Less);
    /// assert_eq!(10.cmp(&5), Ordering::Greater);
    /// assert_eq!(5.cmp(&5), Ordering::Equal);
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "ord_cmp_method"]
    fn cmp(&self, other: &Self) -> Ordering;

    /// 比较两个值并返回较大的那个。
    ///
    /// 如果比较结果表明两者相等，则返回第二个参数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(1.max(2), 2);
    /// assert_eq!(2.max(2), 2);
    /// ```
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// #[derive(Eq)]
    /// struct Equal(&'static str);
    ///
    /// impl PartialEq for Equal {
    ///     fn eq(&self, other: &Self) -> bool { true }
    /// }
    /// impl PartialOrd for Equal {
    ///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(Ordering::Equal) }
    /// }
    /// impl Ord for Equal {
    ///     fn cmp(&self, other: &Self) -> Ordering { Ordering::Equal }
    /// }
    ///
    /// assert_eq!(Equal("self").max(Equal("other")).0, "other");
    /// ```
    #[stable(feature = "ord_max_min", since = "1.21.0")]
    #[inline]
    #[must_use]
    #[rustc_diagnostic_item = "cmp_ord_max"]
    fn max(self, other: Self) -> Self
    where
        Self: Sized + [const] Destruct,
    {
        if other < self { self } else { other }
    }

    /// 比较两个值并返回较小的那个。
    ///
    /// 如果比较结果表明两者相等，则返回第一个参数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(1.min(2), 1);
    /// assert_eq!(2.min(2), 2);
    /// ```
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// #[derive(Eq)]
    /// struct Equal(&'static str);
    ///
    /// impl PartialEq for Equal {
    ///     fn eq(&self, other: &Self) -> bool { true }
    /// }
    /// impl PartialOrd for Equal {
    ///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(Ordering::Equal) }
    /// }
    /// impl Ord for Equal {
    ///     fn cmp(&self, other: &Self) -> Ordering { Ordering::Equal }
    /// }
    ///
    /// assert_eq!(Equal("self").min(Equal("other")).0, "self");
    /// ```
    #[stable(feature = "ord_max_min", since = "1.21.0")]
    #[inline]
    #[must_use]
    #[rustc_diagnostic_item = "cmp_ord_min"]
    fn min(self, other: Self) -> Self
    where
        Self: Sized + [const] Destruct,
    {
        if other < self { other } else { self }
    }

    /// 把一个值限制在某个区间内。
    ///
    /// 返回 `max`（如果 `self` 大于 `max`）或 `min`（如果 `self`
    /// 小于 `min`）。其他情况返回 `self`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `min > max`，会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!((-3).clamp(-2, 1), -2);
    /// assert_eq!(0.clamp(-2, 1), 0);
    /// assert_eq!(2.clamp(-2, 1), 1);
    /// ```
    #[must_use]
    #[inline]
    #[stable(feature = "clamp", since = "1.50.0")]
    fn clamp(self, min: Self, max: Self) -> Self
    where
        Self: Sized + [const] Destruct,
    {
        assert!(min <= max);
        if self < min {
            min
        } else if self > max {
            max
        } else {
            self
        }
    }

    /// 把一个值限制在某个范围内。
    ///
    /// 它等同于 `max`、`min` 或 `clamp`，具体是哪一个，取决于这个范围是 `min..`、
    /// `..=max` 还是 `min..=max`（按这个顺序一一对应）。不允许使用不含端点的范围。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 对于 `min..=max`，如果 `min > max`，会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clamp_to)]
    /// assert_eq!((-3).clamp_to(-2..=1), -2);
    /// assert_eq!(0.clamp_to(-2..=1), 0);
    /// assert_eq!(2.clamp_to(..=1), 1);
    /// assert_eq!(5.clamp_to(7..), 7);
    /// ```
    #[must_use]
    #[inline]
    #[unstable(feature = "clamp_to", issue = "147781")]
    fn clamp_to<R>(self, range: R) -> Self
    where
        Self: Sized + [const] Destruct,
        R: [const] ClampBounds<Self>,
    {
        range.clamp(self)
    }
}

/// 派生宏（让编译器自动生成实现代码的宏），用于生成 [`Ord`] trait 的实现。
/// 这个宏的行为在[这里](Ord#derivable)有详细说明。
#[rustc_builtin_macro]
#[stable(feature = "builtin_macro_prelude", since = "1.38.0")]
#[allow_internal_unstable(core_intrinsics)]
pub macro Ord($item:item) {
    /* compiler built-in */
}

/// 这个 trait 用于能构成[偏序](https://en.wikipedia.org/wiki/Partial_order)（有些值之间无法比较）的类型。
///
/// 这个 trait 的 `lt`、`le`、`gt`、`ge` 方法可以分别用 `<`、`<=`、`>` 和
/// `>=` 运算符来调用。
///
/// 这个 trait **只**应该在**打算只
/// 实现 `PartialOrd` 而不实现 [`Ord`]** 的情况下，才包含某个类型的比较逻辑。否则，比较逻辑应该放在 [`Ord`]
/// 里，而这个 trait 则用 `Some(self.cmp(other))` 来实现。
///
/// 这个 trait 的各个方法必须彼此一致，并且和 [`PartialEq`] 的方法一致。
/// 必须满足下面这些条件：
///
/// 1. `a == b` 当且仅当 `partial_cmp(a, b) == Some(Equal)`。
/// 2. `a < b` 当且仅当 `partial_cmp(a, b) == Some(Less)`
/// 3. `a > b` 当且仅当 `partial_cmp(a, b) == Some(Greater)`
/// 4. `a <= b` 当且仅当 `a < b || a == b`
/// 5. `a >= b` 当且仅当 `a > b || a == b`
/// 6. `a != b` 当且仅当 `!(a == b)`。
///
/// 上面的条件 2–5 由默认实现保证。条件 6 已经由
/// [`PartialEq`] 保证。
///
/// 如果也为 `Self` 和 `Rhs` 实现了 [`Ord`]，它也必须和
/// `partial_cmp` 保持一致（确切的要求请看那个 trait 的文档）。只派生（让编译器自动生成实现）其中一部分
/// trait、却手动实现另一部分时，很容易不小心让它们互相矛盾。
///
/// 各种比较关系必须满足下面这些条件（对所有的 `a`、`b`、`c` 都成立，它们的类型分别是
/// `A`、`B`、`C`）：
///
/// - **传递性**：如果 `A: PartialOrd<B>`、`B: PartialOrd<C>` 和 `A: PartialOrd<C>` 都成立，那么当 `a
///   < b` 和 `b < c` 都成立时，必然有 `a < c`。对 `==` 和 `>` 也有同样的要求。更长的链也必须
///   满足这条规则，例如 `A: PartialOrd<B>`、`B: PartialOrd<C>`、`C:
///   PartialOrd<D>` 和 `A: PartialOrd<D>` 都存在的情况。
/// - **对偶性**（交换比较双方，结论也反过来）：如果 `A: PartialOrd<B>` 和 `B: PartialOrd<A>` 都成立，那么 `a < b` 成立当且仅当 `b >
///   a` 成立。
///
/// 注意，`B: PartialOrd<A>`（对偶用）和 `A: PartialOrd<C>`（传递用）这两个实现（impl）并不是必须
/// 存在的；但只要它们确实存在，这些要求就对它们适用。
///
/// 违反这些要求就属于逻辑错误（程序的做法不符合规则）。逻辑错误会带来什么行为并没有
/// 明确规定，但使用这个 trait（规定类型需提供哪些能力的约定）的人必须保证这类逻辑错误*不*会导致
/// 未定义行为（Rust 不规定会发生什么）。这意味着，`unsafe` 代码**绝不能**依赖这些
/// 方法的正确性。
///
/// ## <a id="cross-crate-considerations"></a>跨 crate（Rust 代码包）的注意事项
///
/// 一个 crate 为另一个 crate 里的类型实现 `PartialOrd` 时（也就是说，想让自己的一种类型能和标准库里的
/// 某种类型做比较），要守住上面这些要求就可能变得棘手。我们建议：永远不要为外部类型（别的 crate 定义的类型）实现这个 trait。
/// 换句话说，这样的 crate 可以写
/// `impl PartialOrd<ForeignType> for LocalType`，但是应该
/// *避免*写 `impl PartialOrd<LocalType> for ForeignType`。
///
/// 这样就避开了传递链来回跨越 crate 边界的问题：对于所有本地类型（当前 crate 自己定义的类型）
/// `T`，你可以假定别的 crate 都不会添加能比较 `T < U` 的 `impl`。
/// 换句话说，如果别的 crate 添加了 `impl`，使得能搭出更长的传递链 `U1 < ...
/// < T < V1 < ...`，那么出现在 `T` 右边的所有类型，都必须是定义
/// `T` 的那个 crate 本来就认识的类型。这样一来，就排除了下游 crate（依赖本 crate 的那些 crate）可以
/// 添加新的 `impl`、把外部类型之间的比较“拼接”起来、从而
/// 破坏传递性的那种传递链。
///
/// 不写这种针对外部类型的 `impl`，还能避免向前兼容（旧代码在新版本上还能继续用）方面的问题：如果
/// 某个 crate 多加了几个 `PartialOrd` 实现，就可能导致下游 crate 构建失败。
///
/// ## <a id="corollaries"></a>推论
///
/// 下面这些推论都可以由上面的要求推出：
///
/// - `<` 和 `>` 的不自反性（一个值不会小于或大于它自己）：`!(a < a)`、`!(a > a)`
/// - `>` 的传递性：如果 `a > b` 且 `b > c`，那么 `a > c`
/// - `partial_cmp` 的对偶性：`partial_cmp(a, b) == partial_cmp(b, a).map(Ordering::reverse)`
///
/// ## <a id="strict-and-non-strict-partial-orders"></a>严格偏序与非严格偏序
///
/// `<` 和 `>` 运算符的行为符合*严格*偏序。但是，`<=` 和 `>=`
/// 的行为**不**符合*非严格*偏序。这是因为在数学上，非严格
/// 偏序要求具有自反性（每个值都和它自己有这种关系），也就是说 `a <= a` 必须对
/// 每个 `a` 都成立。但对实现了 `PartialOrd` 的类型来说，情况并不总是如此，例如：
///
/// ```
/// let a = f64::NAN;
/// assert_eq!(a <= a, false);
/// ```
///
/// ## <a id="derivable"></a>可派生
///
/// 这个 trait 可以配合 `#[derive]` 使用。
///
/// 在结构体（把几个字段放在一起组成的类型）上用 `derive` 派生时，它会生成一种
/// [字典序](https://en.wikipedia.org/wiki/Lexicographic_order)（像查词典那样逐个比较），依据是结构体各个字段
/// 从上到下的声明顺序。
///
/// 在枚举（只有固定几种取值的类型）上用 `derive` 派生时，各个变体（枚举的一种取值）先按判别值
/// （discriminant，枚举里用来区分变体的数值）来排序，判别值相同时再按字段排序。默认情况下，写在前面的变体判别值
/// 最小，写在最后面的变体判别值最大。下面是一个例子：
///
/// ```
/// #[derive(PartialEq, PartialOrd)]
/// enum E {
///     Top,
///     Bottom,
/// }
///
/// assert!(E::Top < E::Bottom);
/// ```
///
/// 不过，手动设置判别值可以改变这种默认行为：
///
/// ```
/// #[derive(PartialEq, PartialOrd)]
/// enum E {
///     Top = 2,
///     Bottom = 1,
/// }
///
/// assert!(E::Bottom < E::Top);
/// ```
///
/// ## <a id="how-can-i-implement-partialord"></a>如何实现 `PartialOrd`？
///
/// `PartialOrd` 只要求实现 [`partial_cmp`] 方法，其余方法
/// 会由默认实现自动生成。
///
/// 不过，对于不具有全序
/// （任意两个值都能比出先后）的类型，仍然可以单独实现其余的方法。例如，对浮点数（带小数点的数）来说，`NaN < 0 == false` 和 `NaN >= 0 == false`
/// （参见 IEEE 754-2008 第 5.11 节）。
///
/// `PartialOrd` 要求你的类型实现了 [`PartialEq`]。
///
/// 如果你的类型实现了 [`Ord`]，就可以借助 [`cmp`] 来实现 [`partial_cmp`]：
///
/// ```
/// use std::cmp::Ordering;
///
/// struct Person {
///     id: u32,
///     name: String,
///     height: u32,
/// }
///
/// impl PartialOrd for Person {
///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
///         Some(self.cmp(other))
///     }
/// }
///
/// impl Ord for Person {
///     fn cmp(&self, other: &Self) -> Ordering {
///         self.height.cmp(&other.height)
///     }
/// }
///
/// impl PartialEq for Person {
///     fn eq(&self, other: &Self) -> bool {
///         self.height == other.height
///     }
/// }
///
/// impl Eq for Person {}
/// ```
///
/// 你可能也会发现，在你的类型的各个字段上使用 [`partial_cmp`] 很有用。下面是一个例子，例子里的
/// `Person` 类型带有一个浮点数字段 `height`，排序时只用这一个
/// 字段：
///
/// ```
/// use std::cmp::Ordering;
///
/// struct Person {
///     id: u32,
///     name: String,
///     height: f64,
/// }
///
/// impl PartialOrd for Person {
///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
///         self.height.partial_cmp(&other.height)
///     }
/// }
///
/// impl PartialEq for Person {
///     fn eq(&self, other: &Self) -> bool {
///         self.height == other.height
///     }
/// }
/// ```
///
/// ## <a id="examples-of-incorrect-partialord-implementations"></a>错误实现 `PartialOrd` 的例子
///
/// ```
/// use std::cmp::Ordering;
///
/// #[derive(PartialEq, Debug)]
/// struct Character {
///     health: u32,
///     experience: u32,
/// }
///
/// impl PartialOrd for Character {
///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
///         Some(self.health.cmp(&other.health))
///     }
/// }
///
/// let a = Character {
///     health: 10,
///     experience: 5,
/// };
/// let b = Character {
///     health: 10,
///     experience: 77,
/// };
///
/// // Mistake: `PartialEq` and `PartialOrd` disagree with each other.
///
/// assert_eq!(a.partial_cmp(&b).unwrap(), Ordering::Equal); // a == b according to `PartialOrd`.
/// assert_ne!(a, b); // a != b according to `PartialEq`.
/// ```
///
/// # <a id="examples"></a>示例
///
/// ```
/// let x: u32 = 0;
/// let y: u32 = 1;
///
/// assert_eq!(x < y, true);
/// assert_eq!(x.lt(&y), true);
/// ```
///
/// [`partial_cmp`]: PartialOrd::partial_cmp
/// [`cmp`]: Ord::cmp
#[lang = "partial_ord"]
#[stable(feature = "rust1", since = "1.0.0")]
#[doc(alias = ">")]
#[doc(alias = "<")]
#[doc(alias = "<=")]
#[doc(alias = ">=")]
#[diagnostic::on_unimplemented(
    message = "can't compare `{Self}` with `{Rhs}`",
    label = "no implementation for `{Self} < {Rhs}` and `{Self} > {Rhs}`"
)]
#[rustc_diagnostic_item = "PartialOrd"]
#[allow(multiple_supertrait_upcastable)] // FIXME(sized_hierarchy): remove this
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
pub const trait PartialOrd<Rhs: PointeeSized = Self>:
    [const] PartialEq<Rhs> + PointeeSized
{
    /// 如果 `self` 和 `other` 之间存在大小关系，这个方法就返回表示这种关系的排序结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// let result = 1.0.partial_cmp(&2.0);
    /// assert_eq!(result, Some(Ordering::Less));
    ///
    /// let result = 1.0.partial_cmp(&1.0);
    /// assert_eq!(result, Some(Ordering::Equal));
    ///
    /// let result = 2.0.partial_cmp(&1.0);
    /// assert_eq!(result, Some(Ordering::Greater));
    /// ```
    ///
    /// 无法比较时：
    ///
    /// ```
    /// let result = f64::NAN.partial_cmp(&1.0);
    /// assert_eq!(result, None);
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "cmp_partialord_cmp"]
    fn partial_cmp(&self, other: &Rhs) -> Option<Ordering>;

    /// 判断是否小于（即判断 `self` 是否小于 `other`），`<` 运算符用的就是它。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(1.0 < 1.0, false);
    /// assert_eq!(1.0 < 2.0, true);
    /// assert_eq!(2.0 < 1.0, false);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "cmp_partialord_lt"]
    fn lt(&self, other: &Rhs) -> bool {
        self.partial_cmp(other).is_some_and(Ordering::is_lt)
    }

    /// 判断是否小于或等于（即判断 `self` 是否小于或等于 `other`），
    /// `<=` 运算符用的就是它。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(1.0 <= 1.0, true);
    /// assert_eq!(1.0 <= 2.0, true);
    /// assert_eq!(2.0 <= 1.0, false);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "cmp_partialord_le"]
    fn le(&self, other: &Rhs) -> bool {
        self.partial_cmp(other).is_some_and(Ordering::is_le)
    }

    /// 判断是否大于（即判断 `self` 是否大于 `other`），`>`
    /// 运算符用的就是它。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(1.0 > 1.0, false);
    /// assert_eq!(1.0 > 2.0, false);
    /// assert_eq!(2.0 > 1.0, true);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "cmp_partialord_gt"]
    fn gt(&self, other: &Rhs) -> bool {
        self.partial_cmp(other).is_some_and(Ordering::is_gt)
    }

    /// 判断是否大于或等于（即判断 `self` 是否大于或等于 `other`），
    /// `>=` 运算符用的就是它。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(1.0 >= 1.0, true);
    /// assert_eq!(1.0 >= 2.0, false);
    /// assert_eq!(2.0 >= 1.0, true);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "cmp_partialord_ge"]
    fn ge(&self, other: &Rhs) -> bool {
        self.partial_cmp(other).is_some_and(Ordering::is_ge)
    }

    /// 如果 `self == other`，就返回 `Continue(())`。
    /// 否则返回 `Break(self < other)`，等价于 `Break(self <= other)`。
    /// 把 `<` 和 `<=` 串起来连用时，唯一的区别在于链的末尾怎样
    /// 理解“相等”这个结果。
    ///
    /// 在实现按字典序（像查词典那样逐个比较）的
    /// `PartialOrd::lt` 时，这有助于把调用串起来连用：有些类型（比如基本类型）能分别很快判断
    /// `==` 和 `<`，这样它们就可以直接这么做，而不必先算出
    /// 三向（有三种可能结果）的 `Ordering` 结果（再把它优化掉）。
    #[inline]
    // Added to improve the behaviour of tuples; not necessarily stabilization-track.
    #[unstable(feature = "partial_ord_chaining_methods", issue = "none")]
    #[doc(hidden)]
    fn __chaining_less(&self, other: &Rhs) -> ControlFlow<bool> {
        default_chaining_impl(self, other, Ordering::is_lt)
    }

    /// 和 `__chaining_less` 相同，只是它用于 `>`/`>=`，而不是 `<`/`<=`。
    #[inline]
    #[unstable(feature = "partial_ord_chaining_methods", issue = "none")]
    #[doc(hidden)]
    fn __chaining_greater(&self, other: &Rhs) -> ControlFlow<bool> {
        default_chaining_impl(self, other, Ordering::is_gt)
    }
}

#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const fn default_chaining_impl<T, U>(
    lhs: &T,
    rhs: &U,
    p: impl [const] FnOnce(Ordering) -> bool + [const] Destruct,
) -> ControlFlow<bool>
where
    T: [const] PartialOrd<U> + PointeeSized,
    U: PointeeSized,
{
    // It's important that this only call `partial_cmp` once, not call `eq` then
    // one of the relational operators.  We don't want to `bcmp`-then-`memcp` a
    // `String`, for example, or similarly for other data structures (#108157).
    match <T as PartialOrd<U>>::partial_cmp(lhs, rhs) {
        Some(Equal) => ControlFlow::Continue(()),
        Some(c) => ControlFlow::Break(p(c)),
        None => ControlFlow::Break(false),
    }
}

/// 派生宏（自动生成实现的宏），用于生成 [`PartialOrd`] trait 的实现。
/// 这个宏的行为在[这里](PartialOrd#derivable)有详细说明。
#[rustc_builtin_macro]
#[stable(feature = "builtin_macro_prelude", since = "1.38.0")]
#[allow_internal_unstable(core_intrinsics)]
pub macro PartialOrd($item:item) {
    /* compiler built-in */
}

/// 比较两个值，返回其中较小的一个。
///
/// 如果比较的结果是两者相等，就返回第一个参数。
///
/// 内部使用的是指向 [`Ord::min`] 的别名。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::cmp;
///
/// assert_eq!(cmp::min(1, 2), 1);
/// assert_eq!(cmp::min(2, 2), 2);
/// ```
/// ```
/// use std::cmp::{self, Ordering};
///
/// #[derive(Eq)]
/// struct Equal(&'static str);
///
/// impl PartialEq for Equal {
///     fn eq(&self, other: &Self) -> bool { true }
/// }
/// impl PartialOrd for Equal {
///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(Ordering::Equal) }
/// }
/// impl Ord for Equal {
///     fn cmp(&self, other: &Self) -> Ordering { Ordering::Equal }
/// }
///
/// assert_eq!(cmp::min(Equal("v1"), Equal("v2")).0, "v1");
/// ```
#[inline]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "cmp_min"]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
pub const fn min<T: [const] Ord + [const] Destruct>(v1: T, v2: T) -> T {
    v1.min(v2)
}

/// 按指定的比较函数比较两个值，返回其中较小的一个。
///
/// 如果比较的结果是两者相等，就返回第一个参数。
///
/// 调用 `compare` 函数时，参数的顺序保持不变，也就是说，`v1` 总是
/// 作为第一个参数传入，`v2` 作为第二个参数传入。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::cmp;
///
/// let abs_cmp = |x: &i32, y: &i32| x.abs().cmp(&y.abs());
///
/// let result = cmp::min_by(2, -1, abs_cmp);
/// assert_eq!(result, -1);
///
/// let result = cmp::min_by(2, -3, abs_cmp);
/// assert_eq!(result, 2);
///
/// let result = cmp::min_by(1, -1, abs_cmp);
/// assert_eq!(result, 1);
/// ```
#[inline]
#[must_use]
#[stable(feature = "cmp_min_max_by", since = "1.53.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
pub const fn min_by<T: [const] Destruct, F: [const] FnOnce(&T, &T) -> Ordering>(
    v1: T,
    v2: T,
    compare: F,
) -> T {
    if compare(&v1, &v2).is_le() { v1 } else { v2 }
}

/// 返回按指定函数计算后取得最小值的那个元素。
///
/// 如果比较的结果是两者相等，就返回第一个参数。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::cmp;
///
/// let result = cmp::min_by_key(2, -1, |x: &i32| x.abs());
/// assert_eq!(result, -1);
///
/// let result = cmp::min_by_key(2, -3, |x: &i32| x.abs());
/// assert_eq!(result, 2);
///
/// let result = cmp::min_by_key(1, -1, |x: &i32| x.abs());
/// assert_eq!(result, 1);
/// ```
#[inline]
#[must_use]
#[stable(feature = "cmp_min_max_by", since = "1.53.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
pub const fn min_by_key<T, F, K>(v1: T, v2: T, mut f: F) -> T
where
    T: [const] Destruct,
    F: [const] FnMut(&T) -> K + [const] Destruct,
    K: [const] Ord + [const] Destruct,
{
    if f(&v2) < f(&v1) { v2 } else { v1 }
}

/// 比较两个值，返回其中较大的一个。
///
/// 如果比较的结果是两者相等，就返回第二个参数。
///
/// 内部使用的是指向 [`Ord::max`] 的别名。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::cmp;
///
/// assert_eq!(cmp::max(1, 2), 2);
/// assert_eq!(cmp::max(2, 2), 2);
/// ```
/// ```
/// use std::cmp::{self, Ordering};
///
/// #[derive(Eq)]
/// struct Equal(&'static str);
///
/// impl PartialEq for Equal {
///     fn eq(&self, other: &Self) -> bool { true }
/// }
/// impl PartialOrd for Equal {
///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(Ordering::Equal) }
/// }
/// impl Ord for Equal {
///     fn cmp(&self, other: &Self) -> Ordering { Ordering::Equal }
/// }
///
/// assert_eq!(cmp::max(Equal("v1"), Equal("v2")).0, "v2");
/// ```
#[inline]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "cmp_max"]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
pub const fn max<T: [const] Ord + [const] Destruct>(v1: T, v2: T) -> T {
    v1.max(v2)
}

/// 按指定的比较函数比较两个值，返回其中较大的一个。
///
/// 如果比较的结果是两者相等，就返回第二个参数。
///
/// 调用 `compare` 函数时，参数的顺序保持不变，也就是说，`v1` 总是
/// 作为第一个参数传入，`v2` 作为第二个参数传入。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::cmp;
///
/// let abs_cmp = |x: &i32, y: &i32| x.abs().cmp(&y.abs());
///
/// let result = cmp::max_by(3, -2, abs_cmp) ;
/// assert_eq!(result, 3);
///
/// let result = cmp::max_by(1, -2, abs_cmp);
/// assert_eq!(result, -2);
///
/// let result = cmp::max_by(1, -1, abs_cmp);
/// assert_eq!(result, -1);
/// ```
#[inline]
#[must_use]
#[stable(feature = "cmp_min_max_by", since = "1.53.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
pub const fn max_by<T: [const] Destruct, F: [const] FnOnce(&T, &T) -> Ordering>(
    v1: T,
    v2: T,
    compare: F,
) -> T {
    if compare(&v1, &v2).is_gt() { v1 } else { v2 }
}

/// 返回按指定函数计算后取得最大值的那个元素。
///
/// 如果比较的结果是两者相等，就返回第二个参数。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::cmp;
///
/// let result = cmp::max_by_key(3, -2, |x: &i32| x.abs());
/// assert_eq!(result, 3);
///
/// let result = cmp::max_by_key(1, -2, |x: &i32| x.abs());
/// assert_eq!(result, -2);
///
/// let result = cmp::max_by_key(1, -1, |x: &i32| x.abs());
/// assert_eq!(result, -1);
/// ```
#[inline]
#[must_use]
#[stable(feature = "cmp_min_max_by", since = "1.53.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
pub const fn max_by_key<T, F, K>(v1: T, v2: T, mut f: F) -> T
where
    T: [const] Destruct,
    F: [const] FnMut(&T) -> K + [const] Destruct,
    K: [const] Ord + [const] Destruct,
{
    if f(&v2) < f(&v1) { v1 } else { v2 }
}

/// 比较并给两个值排序，返回最小值和最大值。
///
/// 如果比较的结果是两者相等，就返回 `[v1, v2]`。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(cmp_minmax)]
/// use std::cmp;
///
/// assert_eq!(cmp::minmax(1, 2), [1, 2]);
/// assert_eq!(cmp::minmax(2, 1), [1, 2]);
///
/// // You can destructure the result using array patterns
/// let [min, max] = cmp::minmax(42, 17);
/// assert_eq!(min, 17);
/// assert_eq!(max, 42);
/// ```
/// ```
/// #![feature(cmp_minmax)]
/// use std::cmp::{self, Ordering};
///
/// #[derive(Eq)]
/// struct Equal(&'static str);
///
/// impl PartialEq for Equal {
///     fn eq(&self, other: &Self) -> bool { true }
/// }
/// impl PartialOrd for Equal {
///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(Ordering::Equal) }
/// }
/// impl Ord for Equal {
///     fn cmp(&self, other: &Self) -> Ordering { Ordering::Equal }
/// }
///
/// assert_eq!(cmp::minmax(Equal("v1"), Equal("v2")).map(|v| v.0), ["v1", "v2"]);
/// ```
#[inline]
#[must_use]
#[unstable(feature = "cmp_minmax", issue = "115939")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
pub const fn minmax<T>(v1: T, v2: T) -> [T; 2]
where
    T: [const] Ord,
{
    if v2 < v1 { [v2, v1] } else { [v1, v2] }
}

/// 按指定的比较函数比较，返回最小值和最大值。
///
/// 如果比较的结果是两者相等，就返回 `[v1, v2]`。
///
/// 调用 `compare` 函数时，参数的顺序保持不变，也就是说，`v1` 总是
/// 作为第一个参数传入，`v2` 作为第二个参数传入。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(cmp_minmax)]
/// use std::cmp;
///
/// let abs_cmp = |x: &i32, y: &i32| x.abs().cmp(&y.abs());
///
/// assert_eq!(cmp::minmax_by(-2, 1, abs_cmp), [1, -2]);
/// assert_eq!(cmp::minmax_by(-1, 2, abs_cmp), [-1, 2]);
/// assert_eq!(cmp::minmax_by(-2, 2, abs_cmp), [-2, 2]);
///
/// // You can destructure the result using array patterns
/// let [min, max] = cmp::minmax_by(-42, 17, abs_cmp);
/// assert_eq!(min, 17);
/// assert_eq!(max, -42);
/// ```
#[inline]
#[must_use]
#[unstable(feature = "cmp_minmax", issue = "115939")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
pub const fn minmax_by<T, F>(v1: T, v2: T, compare: F) -> [T; 2]
where
    F: [const] FnOnce(&T, &T) -> Ordering,
{
    if compare(&v1, &v2).is_le() { [v1, v2] } else { [v2, v1] }
}

/// 按指定的键函数（用来算出比较所依据的值的函数）比较，返回最小值和最大值。
///
/// 如果比较的结果是两者相等，就返回 `[v1, v2]`。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(cmp_minmax)]
/// use std::cmp;
///
/// assert_eq!(cmp::minmax_by_key(-2, 1, |x: &i32| x.abs()), [1, -2]);
/// assert_eq!(cmp::minmax_by_key(-2, 2, |x: &i32| x.abs()), [-2, 2]);
///
/// // You can destructure the result using array patterns
/// let [min, max] = cmp::minmax_by_key(-42, 17, |x: &i32| x.abs());
/// assert_eq!(min, 17);
/// assert_eq!(max, -42);
/// ```
#[inline]
#[must_use]
#[unstable(feature = "cmp_minmax", issue = "115939")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
pub const fn minmax_by_key<T, F, K>(v1: T, v2: T, mut f: F) -> [T; 2]
where
    F: [const] FnMut(&T) -> K + [const] Destruct,
    K: [const] Ord + [const] Destruct,
{
    if f(&v2) < f(&v1) { [v2, v1] } else { [v1, v2] }
}

/// 对长度从 `0` 到 `1 + count($y)` 的各个参数列表分别调用 `mac`。
macro impl_for_tuples_up_to($mac:ident! { $($x:ident, $($y:ident,)*)? }) {
    $(impl_for_tuples_up_to! {
        $mac! { $($y,)* }
    })?
    $mac! { $($x, $($y,)*)? }
}

/// 对长度从零到十二的各个参数列表，分别调用每一个 `mac`。
macro impl_tuples($($mac:ident,)+) {
    $(impl_for_tuples_up_to! { $mac! { x0, x1, x2, x3, x4, x5, x6, x7, x8, x9, x10, x11, } })+
}

/// 这是 [`smallest`] 和 [`largest`] 的实现细节。
/// 这是一个标记 trait（没有任何方法，只是给类型贴个标签），表示 `Self` 是一个所有成员都是 `T` 类型的元组（把几个值按顺序打包在一起的东西）。
/// 它不能写成关联类型（由实现方指定的类型），因为我们要求空元组对
/// 所有类型 `T` 都实现这个 trait。
#[diagnostic::on_unimplemented(message = "`{Self}` is not a homogeneous tuple")]
#[unstable(feature = "cmp_splat_internals", issue = "160728")]
trait HomogeneousTuple<T>: crate::marker::Tuple {}

/// 为给定的元组实现 [`HomogeneousTuple`]。
macro impl_homogeneous_tuple($($x:ident,)*) {
    #[unstable(feature = "cmp_splat_internals", issue = "160728")]
    impl<T> HomogeneousTuple<T> for ($(${ignore($x)}T,)*) { }
}

impl_tuples! {
    impl_homogeneous_tuple,
}

/// 比较给定的各个值，返回其中最小的一个。
///
/// 如果比较的结果是两者相等，就返回第一个参数。
///
/// 内部使用 [`Ord::min`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(cmp_splat)]
/// use std::cmp;
///
/// assert_eq!(cmp::smallest(1), 1);
/// assert_eq!(cmp::smallest(1, 2), 1);
/// assert_eq!(cmp::smallest(3, 2, 1), 1);
/// assert_eq!(cmp::smallest(1, 2, 3, 4), 1);
/// ```
/// ```
/// #![feature(cmp_splat)]
/// use std::cmp::{self, Ordering};
///
/// #[derive(Eq)]
/// struct Equal(&'static str);
///
/// impl PartialEq for Equal {
///     fn eq(&self, other: &Self) -> bool { true }
/// }
/// impl PartialOrd for Equal {
///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(Ordering::Equal) }
/// }
/// impl Ord for Equal {
///     fn cmp(&self, other: &Self) -> Ordering { Ordering::Equal }
/// }
///
/// assert_eq!(cmp::smallest(Equal("v1"), Equal("v2")).0, "v1");
/// ```
///
/// # <a id="stability"></a>稳定性
///
/// 这个函数以现在这种形式加入，是为了试验可变参数函数（参数个数可以变化的函数）。
/// 以后这个功能再改进时，可能会删掉这个函数，改为
/// 让 [`min`] 本身支持可变参数。
#[inline]
#[must_use]
#[unstable(feature = "cmp_splat", issue = "160728")]
#[rustc_const_unstable(feature = "cmp_splat", issue = "160728")]
#[expect(private_bounds, reason = "`SmallestArgs` is an internal implementation detail")]
#[cfg(not(test))] // FIXME: splat interacts poorly with the double linking of `core` in tests
pub const fn smallest<T: [const] Ord + [const] Destruct>(
    v1: T,
    #[rustc_splat] args: impl [const] SmallestArgs<T>,
) -> T {
    SmallestArgs::smallest(v1, args)
}

/// 这是 [`smallest`] 的实现细节。
#[diagnostic::on_unimplemented(message = "`{Self}` is not a valid set of arguments for `smallest`")]
#[unstable(feature = "cmp_splat_internals", issue = "160728")]
#[rustc_const_unstable(feature = "cmp_splat_internals", issue = "160728")]
const trait SmallestArgs<T>: HomogeneousTuple<T> {
    /// 对同质元组（各个成员类型都相同的元组）里的所有元素做归并（把一组值算成一个值），得到其中最小的值。
    fn smallest(v1: T, args: Self) -> T;
}

/// 在适用的情况下，为给定的元组实现 [`SmallestArgs`]。
macro impl_smallest_args($($x:ident,)*) {
    #[unstable(feature = "cmp_splat_internals", issue = "160728")]
    #[rustc_const_unstable(feature = "cmp_splat_internals", issue = "160728")]
    const impl<T> SmallestArgs<T> for ($(${ignore($x)}T,)*)
    where
        T: [const] Destruct + [const] Ord,
    {
        #[inline(always)] // improves unoptimised codegen
        fn smallest(v1: T, ($($x,)*): Self) -> T {
            v1$(.min($x))*
        }
    }
}

impl_tuples! {
    impl_smallest_args,
}

/// 比较给定的各个值，返回其中最大的一个。
///
/// 如果比较的结果是两者相等，就返回最后一个参数。
///
/// 内部使用 [`Ord::max`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(cmp_splat)]
/// use std::cmp;
///
/// assert_eq!(cmp::largest(1), 1);
/// assert_eq!(cmp::largest(1, 2), 2);
/// assert_eq!(cmp::largest(3, 2, 1), 3);
/// assert_eq!(cmp::largest(1, 2, 3, 4), 4);
/// ```
/// ```
/// #![feature(cmp_splat)]
/// use std::cmp::{self, Ordering};
///
/// #[derive(Eq)]
/// struct Equal(&'static str);
///
/// impl PartialEq for Equal {
///     fn eq(&self, other: &Self) -> bool { true }
/// }
/// impl PartialOrd for Equal {
///     fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(Ordering::Equal) }
/// }
/// impl Ord for Equal {
///     fn cmp(&self, other: &Self) -> Ordering { Ordering::Equal }
/// }
///
/// assert_eq!(cmp::largest(Equal("v1"), Equal("v2")).0, "v2");
/// ```
///
/// # <a id="stability"></a>稳定性
///
/// 这个函数以现在这种形式加入，是为了试验可变参数函数（参数个数可以变化的函数）。
/// 以后这个功能再改进时，可能会删掉这个函数，改为
/// 让 [`max`] 本身支持可变参数。
#[inline]
#[must_use]
#[unstable(feature = "cmp_splat", issue = "160728")]
#[rustc_const_unstable(feature = "cmp_splat", issue = "160728")]
#[expect(private_bounds, reason = "`LargestArgs` is an internal implementation detail")]
#[cfg(not(test))] // FIXME: splat interacts poorly with the double linking of `core` in tests
pub const fn largest<T: [const] Ord + [const] Destruct>(
    v1: T,
    #[rustc_splat] args: impl [const] LargestArgs<T>,
) -> T {
    LargestArgs::largest(v1, args)
}

/// 这是 [`largest`] 的实现细节。
#[diagnostic::on_unimplemented(message = "`{Self}` is not a valid set of arguments for `largest`")]
#[unstable(feature = "cmp_splat_internals", issue = "160728")]
#[rustc_const_unstable(feature = "cmp_splat_internals", issue = "160728")]
const trait LargestArgs<T>: HomogeneousTuple<T> {
    /// 对同质元组（各个成员类型都相同的元组）里的所有元素做归并（把一组值算成一个值），得到其中最大的值。
    fn largest(v1: T, args: Self) -> T;
}

/// 在适用的情况下，为给定的元组实现 [`LargestArgs`]。
macro impl_largest_args($($x:ident,)*) {
    #[unstable(feature = "cmp_splat_internals", issue = "160728")]
    #[rustc_const_unstable(feature = "cmp_splat_internals", issue = "160728")]
    const impl<T> LargestArgs<T> for ($(${ignore($x)}T,)*)
    where
        T: [const] Destruct + [const] Ord,
    {
        #[inline(always)] // improves unoptimised codegen
        fn largest(v1: T, ($($x,)*): Self) -> T {
            v1$(.max($x))*
        }
    }
}

impl_tuples! {
    impl_largest_args,
}

// Implementation of PartialEq, Eq, PartialOrd and Ord for primitive types
mod impls {
    use crate::cmp::Ordering::{self, Equal, Greater, Less};
    use crate::hint::unreachable_unchecked;
    use crate::marker::PointeeSized;
    use crate::ops::ControlFlow::{self, Break, Continue};
    use crate::panic::const_assert;

    /// 为基本类型（语言自带的最基础的类型）实现 `PartialEq`。
    ///
    /// 基本类型的 `==` 和 `!=` 有一种由编译器定义的原始实现。
    /// 这里就是借助那些原始实现来实现 `PartialEq` trait 的。
    ///
    /// 注意：对非基本类型（比如 `()`）调用它，
    /// 会得到一个无限循环、不断调用自身的（递归的）实现。
    macro_rules! impl_partial_eq_for_primitive {
        ($($t:ty)*) => ($(
            #[stable(feature = "rust1", since = "1.0.0")]
            #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
            const impl PartialEq for $t {
                #[inline]
                fn eq(&self, other: &Self) -> bool { *self == *other }
                // Override the default to use the primitive implementation for `!=`.
                #[inline]
                fn ne(&self, other: &Self) -> bool { *self != *other }
            }
        )*)
    }

    impl_partial_eq_for_primitive! {
        bool char usize u8 u16 u32 u64 u128 isize i8 i16 i32 i64 i128 f16 f32 f64 f128
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl PartialEq for () {
        #[inline]
        fn eq(&self, _other: &()) -> bool {
            true
        }
        #[inline]
        fn ne(&self, _other: &()) -> bool {
            false
        }
    }

    macro_rules! eq_impl {
        ($($t:ty)*) => ($(
            #[stable(feature = "rust1", since = "1.0.0")]
            #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
            const impl Eq for $t {}
        )*)
    }

    eq_impl! { () bool char usize u8 u16 u32 u64 u128 isize i8 i16 i32 i64 i128 }

    #[rustfmt::skip]
    macro_rules! partial_ord_methods_primitive_impl {
        () => {
            #[inline(always)]
            fn lt(&self, other: &Self) -> bool { *self <  *other }
            #[inline(always)]
            fn le(&self, other: &Self) -> bool { *self <= *other }
            #[inline(always)]
            fn gt(&self, other: &Self) -> bool { *self >  *other }
            #[inline(always)]
            fn ge(&self, other: &Self) -> bool { *self >= *other }

            // These implementations are the same for `Ord` or `PartialOrd` types
            // because if either is NAN the `==` test will fail so we end up in
            // the `Break` case and the comparison will correctly return `false`.

            #[inline]
            fn __chaining_less(&self, other: &Self) -> ControlFlow<bool> {
                let (lhs, rhs) = (*self, *other);
                // We arbitrarily pick `<` here. Using `<=` gives the same result.
                if lhs == rhs { Continue(()) } else { Break(lhs < rhs) }
            }
            #[inline]
            fn __chaining_greater(&self, other: &Self) -> ControlFlow<bool> {
                let (lhs, rhs) = (*self, *other);
                // We arbitrarily pick `>` here. Using `>=` gives the same result.
                if lhs == rhs { Continue(()) } else { Break(lhs > rhs) }
            }
        };
    }

    macro_rules! partial_ord_impl {
        ($($t:ty)*) => ($(
            #[stable(feature = "rust1", since = "1.0.0")]
            #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
            const impl PartialOrd for $t {
                #[inline]
                fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                    match (*self <= *other, *self >= *other) {
                        (false, false) => None,
                        (false, true) => Some(Greater),
                        (true, false) => Some(Less),
                        (true, true) => Some(Equal),
                    }
                }

                partial_ord_methods_primitive_impl!();
            }
        )*)
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl PartialOrd for () {
        #[inline]
        fn partial_cmp(&self, _: &()) -> Option<Ordering> {
            Some(Equal)
        }
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl PartialOrd for bool {
        #[inline]
        fn partial_cmp(&self, other: &bool) -> Option<Ordering> {
            Some(self.cmp(other))
        }

        partial_ord_methods_primitive_impl!();
    }

    partial_ord_impl! { f16 f32 f64 f128 }

    macro_rules! min_max_impl {
        (char) => {
            #[inline]
            fn min(self, other: Self) -> Self {
                let c = u32::min(self as u32, other as u32);
                // SAFETY: it's one of the inputs
                unsafe { char::from_u32_unchecked(c) }
            }

            #[inline]
            fn max(self, other: Self) -> Self {
                let c = u32::max(self as u32, other as u32);
                // SAFETY: it's one of the inputs
                unsafe { char::from_u32_unchecked(c) }
            }
        };
        ($t:ident) => {
            #[inline]
            fn min(self, other: Self) -> Self {
                crate::intrinsics::integer_min(self, other)
            }

            #[inline]
            fn max(self, other: Self) -> Self {
                crate::intrinsics::integer_max(self, other)
            }
        };
    }

    macro_rules! ord_impl {
        ($($t:ident)*) => ($(
            #[stable(feature = "rust1", since = "1.0.0")]
            #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
            const impl PartialOrd for $t {
                #[inline]
                fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                    Some(crate::intrinsics::three_way_compare(*self, *other))
                }

                partial_ord_methods_primitive_impl!();
            }

            #[stable(feature = "rust1", since = "1.0.0")]
            #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
            const impl Ord for $t {
                #[inline]
                fn cmp(&self, other: &Self) -> Ordering {
                    crate::intrinsics::three_way_compare(*self, *other)
                }

                #[inline]
                #[track_caller]
                fn clamp(self, min: Self, max: Self) -> Self
                {
                    const_assert!(
                        min <= max,
                        "min > max",
                        "min > max. min = {min:?}, max = {max:?}",
                        min: $t,
                        max: $t,
                    );
                    if self < min {
                        min
                    } else if self > max {
                        max
                    } else {
                        self
                    }
                }

                min_max_impl!($t);
            }
        )*)
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl Ord for () {
        #[inline]
        fn cmp(&self, _other: &()) -> Ordering {
            Equal
        }
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl Ord for bool {
        #[inline]
        fn cmp(&self, other: &bool) -> Ordering {
            // Casting to i8's and converting the difference to an Ordering generates
            // more optimal assembly.
            // See <https://github.com/rust-lang/rust/issues/66780> for more info.
            match (*self as i8) - (*other as i8) {
                -1 => Less,
                0 => Equal,
                1 => Greater,
                // SAFETY: bool as i8 returns 0 or 1, so the difference can't be anything else
                _ => unsafe { unreachable_unchecked() },
            }
        }

        #[inline]
        fn min(self, other: bool) -> bool {
            self & other
        }

        #[inline]
        fn max(self, other: bool) -> bool {
            self | other
        }

        #[inline]
        #[track_caller]
        fn clamp(self, min: bool, max: bool) -> bool {
            const_assert!(
                min <= max,
                "min > max",
                "min > max. min = {min:?}, max = {max:?}",
                min: bool,
                max: bool,
            );
            self.max(min).min(max)
        }
    }

    ord_impl! { char usize u8 u16 u32 u64 u128 isize i8 i16 i32 i64 i128 }

    #[stable(feature = "never_type", since = "1.100.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl PartialEq for ! {
        #[inline]
        fn eq(&self, _: &!) -> bool {
            *self
        }
    }

    #[stable(feature = "never_type", since = "1.100.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl Eq for ! {}

    #[stable(feature = "never_type", since = "1.100.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl PartialOrd for ! {
        #[inline]
        fn partial_cmp(&self, _: &!) -> Option<Ordering> {
            *self
        }
    }

    #[stable(feature = "never_type", since = "1.100.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl Ord for ! {
        #[inline]
        fn cmp(&self, _: &!) -> Ordering {
            *self
        }
    }

    // & pointers

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl<A: PointeeSized, B: PointeeSized> PartialEq<&B> for &A
    where
        A: [const] PartialEq<B>,
    {
        #[inline]
        fn eq(&self, other: &&B) -> bool {
            PartialEq::eq(*self, *other)
        }
        #[inline]
        fn ne(&self, other: &&B) -> bool {
            PartialEq::ne(*self, *other)
        }
    }
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl<A: PointeeSized, B: PointeeSized> PartialOrd<&B> for &A
    where
        A: [const] PartialOrd<B>,
    {
        #[inline]
        fn partial_cmp(&self, other: &&B) -> Option<Ordering> {
            PartialOrd::partial_cmp(*self, *other)
        }
        #[inline]
        fn lt(&self, other: &&B) -> bool {
            PartialOrd::lt(*self, *other)
        }
        #[inline]
        fn le(&self, other: &&B) -> bool {
            PartialOrd::le(*self, *other)
        }
        #[inline]
        fn gt(&self, other: &&B) -> bool {
            PartialOrd::gt(*self, *other)
        }
        #[inline]
        fn ge(&self, other: &&B) -> bool {
            PartialOrd::ge(*self, *other)
        }
        #[inline]
        fn __chaining_less(&self, other: &&B) -> ControlFlow<bool> {
            PartialOrd::__chaining_less(*self, *other)
        }
        #[inline]
        fn __chaining_greater(&self, other: &&B) -> ControlFlow<bool> {
            PartialOrd::__chaining_greater(*self, *other)
        }
    }
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl<A: PointeeSized> Ord for &A
    where
        A: [const] Ord,
    {
        #[inline]
        fn cmp(&self, other: &Self) -> Ordering {
            Ord::cmp(*self, *other)
        }
    }
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl<A: PointeeSized> Eq for &A where A: [const] Eq {}

    // &mut pointers

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl<A: PointeeSized, B: PointeeSized> PartialEq<&mut B> for &mut A
    where
        A: [const] PartialEq<B>,
    {
        #[inline]
        fn eq(&self, other: &&mut B) -> bool {
            PartialEq::eq(*self, *other)
        }
        #[inline]
        fn ne(&self, other: &&mut B) -> bool {
            PartialEq::ne(*self, *other)
        }
    }
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl<A: PointeeSized, B: PointeeSized> PartialOrd<&mut B> for &mut A
    where
        A: [const] PartialOrd<B>,
    {
        #[inline]
        fn partial_cmp(&self, other: &&mut B) -> Option<Ordering> {
            PartialOrd::partial_cmp(*self, *other)
        }
        #[inline]
        fn lt(&self, other: &&mut B) -> bool {
            PartialOrd::lt(*self, *other)
        }
        #[inline]
        fn le(&self, other: &&mut B) -> bool {
            PartialOrd::le(*self, *other)
        }
        #[inline]
        fn gt(&self, other: &&mut B) -> bool {
            PartialOrd::gt(*self, *other)
        }
        #[inline]
        fn ge(&self, other: &&mut B) -> bool {
            PartialOrd::ge(*self, *other)
        }
        #[inline]
        fn __chaining_less(&self, other: &&mut B) -> ControlFlow<bool> {
            PartialOrd::__chaining_less(*self, *other)
        }
        #[inline]
        fn __chaining_greater(&self, other: &&mut B) -> ControlFlow<bool> {
            PartialOrd::__chaining_greater(*self, *other)
        }
    }
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl<A: PointeeSized> Ord for &mut A
    where
        A: [const] Ord,
    {
        #[inline]
        fn cmp(&self, other: &Self) -> Ordering {
            Ord::cmp(*self, *other)
        }
    }
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl<A: PointeeSized> Eq for &mut A where A: [const] Eq {}

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl<A: PointeeSized, B: PointeeSized> PartialEq<&mut B> for &A
    where
        A: [const] PartialEq<B>,
    {
        #[inline]
        fn eq(&self, other: &&mut B) -> bool {
            PartialEq::eq(*self, *other)
        }
        #[inline]
        fn ne(&self, other: &&mut B) -> bool {
            PartialEq::ne(*self, *other)
        }
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
    const impl<A: PointeeSized, B: PointeeSized> PartialEq<&B> for &mut A
    where
        A: [const] PartialEq<B>,
    {
        #[inline]
        fn eq(&self, other: &&B) -> bool {
            PartialEq::eq(*self, *other)
        }
        #[inline]
        fn ne(&self, other: &&B) -> bool {
            PartialEq::ne(*self, *other)
        }
    }
}
