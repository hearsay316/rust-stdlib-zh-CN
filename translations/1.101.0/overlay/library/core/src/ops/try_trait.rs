use crate::marker::Destruct;
use crate::ops::ControlFlow;

/// `?` 运算符和 `try {}` 块。
///
/// `try_*` 方法通常涉及一个实现了这个 trait 的类型。例如，
/// 传给 [`Iterator::try_fold`] 和
/// [`Iterator::try_for_each`] 的闭包必须返回这样一个类型。
///
/// `Try` 类型通常是那些包含两类或更多类值的类型，
/// 其中某个子集如此经常通过提前返回来处理，以至于
/// 值得提供一种简洁（但仍然可见）的语法来让这件事变得容易。
///
/// 这最常见于用 [`Result`] 和 [`Option`] 进行错误处理。
/// 这个 trait 最典型的实现是在 [`ControlFlow`] 上。
///
/// # <a id="using-try-in-generic-code"></a>在泛型代码中使用 `Try`
///
/// `Iterator::try_fold` 在 Rust 1.27 中被稳定下来供调用，但
/// 这个 trait 要新得多。为了说明各种关联类型和
/// 方法，让我们实现我们自己的版本。
///
/// 提醒一下，一个不会失败的 fold 版本看起来大致像这样：
/// ```
/// fn simple_fold<A, T>(
///     iter: impl Iterator<Item = T>,
///     mut accum: A,
///     mut f: impl FnMut(A, T) -> A,
/// ) -> A {
///     for x in iter {
///         accum = f(accum, x);
///     }
///     accum
/// }
/// ```
///
/// 所以 `f` 不能只返回一个 `A`，我们需要它返回某个其他
/// 类型，这个类型在“不短路”的路径上产生一个 `A`。方便的是，
/// 这也是我们需要从这个函数返回的类型。
///
/// 让我们为那个类型添加一个新的泛型参数 `R`，并把它约束到
/// 我们想要的输出类型：
/// ```
/// # #![feature(try_trait_v2)]
/// # use std::ops::Try;
/// fn simple_try_fold_1<A, T, R: Try<Output = A>>(
///     iter: impl Iterator<Item = T>,
///     mut accum: A,
///     mut f: impl FnMut(A, T) -> R,
/// ) -> R {
///     todo!()
/// }
/// ```
///
/// 如果我们遍历完了整个迭代器，就需要把累加器
/// 用 [`Try::from_output`] 包装成返回类型：
/// ```
/// # #![feature(try_trait_v2)]
/// # use std::ops::{ControlFlow, Try};
/// fn simple_try_fold_2<A, T, R: Try<Output = A>>(
///     iter: impl Iterator<Item = T>,
///     mut accum: A,
///     mut f: impl FnMut(A, T) -> R,
/// ) -> R {
///     for x in iter {
///         let cf = f(accum, x).branch();
///         match cf {
///             ControlFlow::Continue(a) => accum = a,
///             ControlFlow::Break(_) => todo!(),
///         }
///     }
///     R::from_output(accum)
/// }
/// ```
///
/// 我们还需要 [`FromResidual::from_residual`] 来把残留值转换回
/// 原来的类型。但因为它是 `Try` 的超 trait，我们不
/// 需要在约束中提到它。所有实现了 `Try` 的类型都可以
/// 从它们对应的残留值重建，所以我们直接调用它：
/// ```
/// # #![feature(try_trait_v2)]
/// # use std::ops::{ControlFlow, Try};
/// pub fn simple_try_fold_3<A, T, R: Try<Output = A>>(
///     iter: impl Iterator<Item = T>,
///     mut accum: A,
///     mut f: impl FnMut(A, T) -> R,
/// ) -> R {
///     for x in iter {
///         let cf = f(accum, x).branch();
///         match cf {
///             ControlFlow::Continue(a) => accum = a,
///             ControlFlow::Break(r) => return R::from_residual(r),
///         }
///     }
///     R::from_output(accum)
/// }
/// ```
///
/// 但这个“调用 `branch`，然后对它 `match`，并且 `return`，如果它是
/// 一个 `Break`”正是 `?` 运算符内部发生的事情。所以与其
/// 手动做这一切，我们可以直接用 `?` 代替：
/// ```
/// # #![feature(try_trait_v2)]
/// # use std::ops::Try;
/// fn simple_try_fold<A, T, R: Try<Output = A>>(
///     iter: impl Iterator<Item = T>,
///     mut accum: A,
///     mut f: impl FnMut(A, T) -> R,
/// ) -> R {
///     for x in iter {
///         accum = f(accum, x)?;
///     }
///     R::from_output(accum)
/// }
/// ```
#[unstable(feature = "try_trait_v2", issue = "84277", old_name = "try_trait")]
#[rustc_on_unimplemented(
    on(
        all(from_desugaring = "TryBlock"),
        message = "a `try` block must return `Result` or `Option` \
                    (or another type that implements `{this}`)",
        label = "could not wrap the final value of the block as `{Self}` doesn't implement `Try`",
    ),
    on(
        all(from_desugaring = "QuestionMark"),
        message = "the `?` operator can only be applied to values that implement `{this}`",
        label = "the `?` operator cannot be applied to type `{Self}`"
    )
)]
#[doc(alias = "?")]
#[lang = "Try"]
#[rustc_const_unstable(feature = "const_try", issue = "74935")]
pub const trait Try: [const] FromResidual {
    /// *不*短路时 `?` 产生的值的类型。
    #[unstable(feature = "try_trait_v2", issue = "84277", old_name = "try_trait")]
    type Output;

    /// 短路时传给 [`FromResidual::from_residual`] 的值的类型，
    /// 这是 `?` 的一部分。
    ///
    /// 它表示 `Self` 类型中*没有*被
    /// `Output` 类型表示的那些可能的值。
    ///
    /// # <a id="note-to-implementors"></a>给实现者的说明
    ///
    /// 这个类型的选择对相互转换至关重要。
    /// 和 `Output` 类型不同（它通常是一个裸的泛型类型），
    /// 这个类型通常是某种新类型，用来给这个类型“着色”，
    /// 使它和其他类型的残留值可以区分开。
    ///
    /// 这就是为什么 `Result<T, E>::Residual` 不是 `E`，而是 `Result<!, E>`。
    /// 这样，例如它就和 `ControlFlow<E>::Residual` 不同，
    /// 因此 `ControlFlow` 上的 `?` 不能用在返回 `Result` 的方法中。
    ///
    /// 如果你正在创建一个实现 `Try<Output = T>` 的泛型类型 `Foo<T>`，
    /// 那么通常你可以用 `Foo<!>` 作为它的 `Residual`
    /// 类型：这个类型会在正确的位置有一个“洞”，并且会保持
    /// 残留值的“foo 性”，所以其他类型需要选择加入相互转换。
    #[unstable(feature = "try_trait_v2", issue = "84277", old_name = "try_trait")]
    type Residual: Residual<Self::Output>;

    /// 从它的 `Output` 类型构造这个类型。
    ///
    /// 这个方法的实现应该和 `branch` 方法保持一致，
    /// 使得应用 `?` 运算符会得到原来的值：
    /// `Try::from_output(x).branch() --> ControlFlow::Continue(x)`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(try_trait_v2)]
    /// use std::ops::Try;
    ///
    /// assert_eq!(<Result<_, String> as Try>::from_output(3), Ok(3));
    /// assert_eq!(<Option<_> as Try>::from_output(4), Some(4));
    /// assert_eq!(
    ///     <std::ops::ControlFlow<String, _> as Try>::from_output(5),
    ///     std::ops::ControlFlow::Continue(5),
    /// );
    ///
    /// # fn make_question_mark_work() -> Option<()> {
    /// assert_eq!(Option::from_output(4)?, 4);
    /// # None }
    /// # make_question_mark_work();
    ///
    /// // This is used, for example, on the accumulator in `try_fold`:
    /// let r = std::iter::empty().try_fold(4, |_, ()| -> Option<_> { unreachable!() });
    /// assert_eq!(r, Some(4));
    /// ```
    #[lang = "from_output"]
    #[unstable(feature = "try_trait_v2", issue = "84277", old_name = "try_trait")]
    fn from_output(output: Self::Output) -> Self;

    /// 在 `?` 中用来决定这个运算符应该产生一个值
    /// （因为这返回了 [`ControlFlow::Continue`]）
    /// 还是把一个值传播回调用者
    /// （因为这返回了 [`ControlFlow::Break`]）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(try_trait_v2)]
    /// use std::ops::{ControlFlow, Try};
    ///
    /// assert_eq!(Ok::<_, String>(3).branch(), ControlFlow::Continue(3));
    /// assert_eq!(Err::<String, _>(3).branch(), ControlFlow::Break(Err(3)));
    ///
    /// assert_eq!(Some(3).branch(), ControlFlow::Continue(3));
    /// assert_eq!(None::<String>.branch(), ControlFlow::Break(None));
    ///
    /// assert_eq!(ControlFlow::<String, _>::Continue(3).branch(), ControlFlow::Continue(3));
    /// assert_eq!(
    ///     ControlFlow::<_, String>::Break(3).branch(),
    ///     ControlFlow::Break(ControlFlow::Break(3)),
    /// );
    /// ```
    #[lang = "branch"]
    #[unstable(feature = "try_trait_v2", issue = "84277", old_name = "try_trait")]
    fn branch(self) -> ControlFlow<Self::Residual, Self::Output>;
}

/// 用来指定哪些残留值可以转换成哪些 [`crate::ops::Try`] 类型。
///
/// 每个 `Try` 类型都需要能从它自己的关联
/// `Residual` 类型重建，但也可以有额外的 `FromResidual` 实现，
/// 以支持和其他 `Try` 类型的相互转换。
#[rustc_on_unimplemented(
    on(
        all(
            from_desugaring = "QuestionMark",
            Self = "core::result::Result<T, E>",
            R = "core::option::Option<!>",
        ),
        message = "the `?` operator can only be used on `Result`s, not `Option`s, \
            in {item_context} that returns `Result`",
        label = "use `.ok_or(...)?` to provide an error compatible with `{Self}`",
        parent_label = "this function returns a `Result`"
    ),
    on(
        all(
            from_desugaring = "QuestionMark",
            Self = "core::result::Result<T, E>",
        ),
        // There's a special error message in the trait selection code for
        // `From` in `?`, so this is not shown for result-in-result errors,
        // and thus it can be phrased more strongly than `ControlFlow`'s.
        message = "the `?` operator can only be used on `Result`s \
            in {item_context} that returns `Result`",
        label = "this `?` produces `{R}`, which is incompatible with `{Self}`",
        parent_label = "this function returns a `Result`"
    ),
    on(
        all(
            from_desugaring = "QuestionMark",
            Self = "core::option::Option<T>",
            R = "core::result::Result<T, E>",
        ),
        message = "the `?` operator can only be used on `Option`s, not `Result`s, \
            in {item_context} that returns `Option`",
        label = "use `.ok()?` if you want to discard the `{R}` error information",
        parent_label = "this function returns an `Option`"
    ),
    on(
        all(
            from_desugaring = "QuestionMark",
            Self = "core::option::Option<T>",
        ),
        // `Option`-in-`Option` always works, as there's only one possible
        // residual, so this can also be phrased strongly.
        message = "the `?` operator can only be used on `Option`s \
            in {item_context} that returns `Option`",
        label = "this `?` produces `{R}`, which is incompatible with `{Self}`",
        parent_label = "this function returns an `Option`"
    ),
    on(
        all(
            from_desugaring = "QuestionMark",
            Self = "core::ops::control_flow::ControlFlow<B, C>",
            R = "core::ops::control_flow::ControlFlow<B, C>",
        ),
        message = "the `?` operator in {item_context} that returns `ControlFlow<B, _>` \
            can only be used on other `ControlFlow<B, _>`s (with the same Break type)",
        label = "this `?` produces `{R}`, which is incompatible with `{Self}`",
        parent_label = "this function returns a `ControlFlow`",
        note = "unlike `Result`, there's no `From`-conversion performed for `ControlFlow`"
    ),
    on(
        all(
            from_desugaring = "QuestionMark",
            Self = "core::ops::control_flow::ControlFlow<B, C>",
            // `R` is not a `ControlFlow`, as that case was matched previously
        ),
        message = "the `?` operator can only be used on `ControlFlow`s \
            in {item_context} that returns `ControlFlow`",
        label = "this `?` produces `{R}`, which is incompatible with `{Self}`",
        parent_label = "this function returns a `ControlFlow`",
    ),
    on(
        all(from_desugaring = "QuestionMark"),
        message = "the `?` operator can only be used in {item_context} \
                    that returns `Result` or `Option` \
                    (or another type that implements `{this}`)",
        label = "cannot use the `?` operator in {item_context} that returns `{Self}`",
        parent_label = "this function should return `Result` or `Option` to accept `?`"
    ),
)]
#[rustc_diagnostic_item = "FromResidual"]
#[unstable(feature = "try_trait_v2", issue = "84277", old_name = "try_trait")]
#[rustc_const_unstable(feature = "const_try", issue = "74935")]
pub const trait FromResidual<R = <Self as Try>::Residual> {
    /// 从一个兼容的 `Residual` 类型构造这个类型。
    ///
    /// 这个方法的实现应该和 `branch` 方法保持一致，
    /// 使得应用 `?` 运算符会得到一个等价的残留值：
    /// `FromResidual::from_residual(r).branch() --> ControlFlow::Break(r)`。
    /// （当涉及相互转换时，并不要求残留值*完全相同*。）
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(try_trait_v2)]
    /// use std::ops::{ControlFlow, FromResidual};
    ///
    /// assert_eq!(Result::<String, i64>::from_residual(Err(3_u8)), Err(3));
    /// assert_eq!(Option::<String>::from_residual(None), None);
    /// assert_eq!(
    ///     ControlFlow::<_, String>::from_residual(ControlFlow::Break(5)),
    ///     ControlFlow::Break(5),
    /// );
    /// ```
    #[lang = "from_residual"]
    #[unstable(feature = "try_trait_v2", issue = "84277", old_name = "try_trait")]
    fn from_residual(residual: R) -> Self;
}

#[unstable(
    feature = "yeet_desugar_details",
    issue = "none",
    reason = "just here to simplify the desugaring; will never be stabilized"
)]
#[inline]
#[track_caller] // because `Result::from_residual` has it
#[lang = "from_yeet"]
#[allow(unreachable_pub)] // not-exposed but still used via lang-item
pub fn from_yeet<T, Y>(yeeted: Y) -> T
where
    T: FromResidual<Yeet<Y>>,
{
    FromResidual::from_residual(Yeet(yeeted))
}

/// 允许取出以这个类型作为残留值的、实现了 [`Try`] 的规范类型，
/// 并且允许它持有一个 `O` 作为它的输出。
///
/// 如果你把 `Try` trait 想成把一个类型拆分成它的 [`Try::Output`]
/// 和 [`Try::Residual`] 两个部分，这就允许把它们重新组合起来。
///
/// 例如，
/// `Result<T, E>: Try<Output = T, Residual = Result<!, E>>`,
/// 而在另一个方向，
/// `<Result<!, E> as Residual<T>>::TryType = Result<T, E>`.
#[unstable(feature = "try_trait_v2_residual", issue = "91285")]
#[rustc_const_unstable(feature = "const_try_residual", issue = "91285")]
pub const trait Residual<O>: Sized {
    /// 这个元函数的“返回”类型。
    #[unstable(feature = "try_trait_v2_residual", issue = "91285")]
    // FIXME: ought to be implied
    type TryType: [const] Try<Output = O, Residual = Self>;
}

/// 在 `try {}` 块中使用，使得 `?` 脱糖时产生的类型
/// 取决于残留类型 `R` 和块的输出类型 `O`，
/// 但重要的是不取决于上下文类型，而如果我们
/// 直接调用 `<_ as FromResidual>::from_residual(r)` 就会取决于它。
#[unstable(feature = "try_trait_v2_residual", issue = "91285")]
#[rustc_const_unstable(feature = "const_try_residual", issue = "91285")]
// needs to be `pub` to avoid `private type` errors
#[expect(unreachable_pub)]
#[inline] // FIXME: force would be nice, but fails -- see #148915
#[lang = "into_try_type"]
pub const fn residual_into_try_type<R: [const] Residual<O>, O>(
    r: R,
) -> <R as Residual<O>>::TryType {
    FromResidual::from_residual(r)
}

#[unstable(feature = "pub_crate_should_not_need_unstable_attr", issue = "none")]
#[allow(type_alias_bounds)]
pub(crate) type ChangeOutputType<T: Try<Residual: Residual<V>>, V> =
    <T::Residual as Residual<V>>::TryType;

/// 一个适配器，用来通过 `Try` 实现来实现非 try 的方法。
///
/// 概念上和 `Result<T, !>` 相同，但在 trait
/// 求解和 inhabited 检查等方面需要的工作更少，因为它是一个明显的新类型
/// （newtype），并且没有 `From` 约束散落在各处。
///
/// 目前没有计划公开暴露，所以只是 `pub(crate)`。
#[repr(transparent)]
pub(crate) struct NeverShortCircuit<T>(pub T);

impl<T> NeverShortCircuit<T> {
    /// 包装一个一元函数，产生一个把输出包进 `NeverShortCircuit` 的函数。
    ///
    /// 这对于用 `try_` 方法实现不会失败的函数很有用，
    /// 而不会在闭包中意外捕获额外的泛型参数。
    #[inline]
    #[rustc_const_unstable(feature = "const_array", issue = "147606")]
    pub(crate) const fn wrap_mut_1<A, F>(
        mut f: F,
    ) -> impl [const] FnMut(A) -> Self + [const] Destruct
    where
        F: [const] FnMut(A) -> T + [const] Destruct,
    {
        const move |a| NeverShortCircuit(f(a))
    }

    #[inline]
    #[rustc_const_unstable(feature = "const_array", issue = "147606")]
    pub(crate) const fn wrap_mut_2<A, B, F>(
        mut f: F,
    ) -> impl [const] FnMut(A, B) -> Self + [const] Destruct
    where
        F: [const] FnMut(A, B) -> T + [const] Destruct,
    {
        const move |a, b| NeverShortCircuit(f(a, b))
    }
}

pub(crate) enum NeverShortCircuitResidual {}

#[rustc_const_unstable(feature = "const_never_short_circuit", issue = "none")]
const impl<T> Try for NeverShortCircuit<T> {
    type Output = T;
    type Residual = NeverShortCircuitResidual;

    #[inline]
    fn branch(self) -> ControlFlow<NeverShortCircuitResidual, T> {
        ControlFlow::Continue(self.0)
    }

    #[inline]
    fn from_output(x: T) -> Self {
        NeverShortCircuit(x)
    }
}
#[rustc_const_unstable(feature = "const_never_short_circuit", issue = "none")]
const impl<T> FromResidual for NeverShortCircuit<T> {
    #[inline]
    fn from_residual(never: NeverShortCircuitResidual) -> Self {
        match never {}
    }
}
#[rustc_const_unstable(feature = "const_never_short_circuit", issue = "none")]
const impl<T: [const] Destruct> Residual<T> for NeverShortCircuitResidual {
    type TryType = NeverShortCircuit<T>;
}

/// 在你的类型上实现 `FromResidual<Yeet<T>>`，以在
/// 返回你的类型的函数中启用 `do yeet expr` 语法。
#[unstable(feature = "try_trait_v2_yeet", issue = "96374")]
#[derive(Debug)]
pub struct Yeet<T>(pub T);
