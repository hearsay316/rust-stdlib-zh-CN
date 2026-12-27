use crate::marker::Tuple;
use crate::ptr::NonNull;
/// 接受不可变接收者的调用运算符版本。
///
/// `Fn` 的实例可以被多次调用而不修改状态。
///
/// *这个 trait（`Fn`）不要和[函数指针][function pointers]
/// （`fn`）混淆。*
///
/// `Fn` 由只对被捕获变量取不可变引用或者根本
/// 不捕获任何东西的闭包自动实现，以及
/// （安全的）[函数指针][function pointers]（有一些注意事项，见它们的文档，
/// 了解更多细节）。此外，对于任何实现了 `Fn` 的类型 `F`，`&F`
/// 也实现 `Fn`。
///
/// 由于 [`FnMut`] 和 [`FnOnce`] 都是 `Fn` 的超 trait，任何
/// `Fn` 的实例都可以用在期望 [`FnMut`] 或 [`FnOnce`]
/// 的地方。
///
/// 当你想接受一个类似函数类型的参数，需要多次调用它而不修改状态时，用 `Fn` 作为约束
/// （例如，在并发调用它时）。如果你不需要这么严格的要求，
/// 请用
/// [`FnMut`] 或 [`FnOnce`] 作为约束。
///
/// 关于这个主题的更多信息，请看 [*The Rust Programming Language* 中关于闭包的一章][book]，
/// 那里有关于这个主题的更多内容。
///
/// 另外值得注意的是 `Fn` trait 的特殊语法（例如
/// `Fn(usize, bool) -> usize`）。对这方面的技术细节
/// 感兴趣的人可以参考 [*Rustonomicon* 中的相关部分][nomicon]。
///
/// [book]: ../../book/ch13-01-closures.html
/// [function pointers]: fn
/// [nomicon]: ../../nomicon/hrtb.html
///
/// # <a id="examples"></a>示例
///
/// ## <a id="calling-a-closure"></a>调用闭包
///
/// ```
/// let square = |x| x * x;
/// assert_eq!(square(5), 25);
/// ```
///
/// ## <a id="using-a-fn-parameter"></a>使用 `Fn` 参数
///
/// ```
/// fn call_with_one<F>(func: F) -> usize
///     where F: Fn(usize) -> usize {
///     func(1)
/// }
///
/// let double = |x| x * 2;
/// assert_eq!(call_with_one(double), 2);
/// ```
#[lang = "fn"]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_paren_sugar]
#[rustc_on_unimplemented(
    on(
        Args = "()",
        note = "wrap the `{Self}` in a closure with no arguments: `|| {{ /* code */ }}`"
    ),
    on(
        Self = "unsafe fn",
        note = "unsafe function cannot be called generically without an unsafe block",
        // SAFETY: tidy is not smart enough to tell that the below unsafe block is a string
        label = "call the function in a closure: `|| unsafe {{ /* code */ }}`"
    ),
    message = "expected `{this:resolved}` signature, found `{Self}`",
    label = "expected `{this:resolved}` signature, found `{Self}`"
)]
#[fundamental] // so that regex can rely that `&str: !FnMut`
#[must_use = "closures are lazy and do nothing unless called"]
#[rustc_const_unstable(feature = "const_trait_impl", issue = "143874")]
pub const trait Fn<Args: Tuple>: [const] FnMut<Args> {
    /// 执行调用操作。
    #[unstable(feature = "fn_traits", issue = "29625")]
    extern "rust-call" fn call(&self, args: Args) -> Self::Output;
}

/// 接受可变接收者的调用运算符版本。
///
/// `FnMut` 的实例可以被多次调用，并且可能修改状态。
///
/// `FnMut` 由对被捕获变量取可变引用的闭包自动
/// 实现，以及所有实现了
/// [`Fn`] 的类型，例如（安全的）[函数指针][function pointers]（因为 `FnMut` 是一个超 trait，
/// [`Fn`] 的）。此外，对于任何实现了 `FnMut` 的类型 `F`，`&mut F`
/// 也实现 `FnMut`。
///
/// 由于 [`FnOnce`] 是 `FnMut` 的超 trait，任何 `FnMut` 的实例都可以
/// 用在期望 [`FnOnce`] 的地方，并且由于 [`Fn`] 是
/// `FnMut` 的子 trait，任何 [`Fn`] 的实例都可以用在期望 `FnMut` 的地方。
///
/// 当你想接受一个类似函数类型的参数，需要多次调用它时，用 `FnMut` 作为约束，
/// 同时允许它修改状态。
/// 如果你不想让这个参数修改状态，用 [`Fn`] 作为
/// 约束；如果你不需要多次调用它，用 [`FnOnce`]。
///
/// 关于这个主题的更多信息，请看 [*The Rust Programming Language* 中关于闭包的一章][book]，
/// 那里有关于这个主题的更多内容。
///
/// 另外值得注意的是 `Fn` trait 的特殊语法（例如
/// `Fn(usize, bool) -> usize`）。对这方面的技术细节
/// 感兴趣的人可以参考 [*Rustonomicon* 中的相关部分][nomicon]。
///
/// [book]: ../../book/ch13-01-closures.html
/// [function pointers]: fn
/// [nomicon]: ../../nomicon/hrtb.html
///
/// # <a id="examples"></a>示例
///
/// ## <a id="calling-a-mutably-capturing-closure"></a>调用一个可变捕获的闭包
///
/// ```
/// let mut x = 5;
/// {
///     let mut square_x = || x *= x;
///     square_x();
/// }
/// assert_eq!(x, 25);
/// ```
///
/// ## <a id="using-a-fnmut-parameter"></a>使用 `FnMut` 参数
///
/// ```
/// fn do_twice<F>(mut func: F)
///     where F: FnMut()
/// {
///     func();
///     func();
/// }
///
/// let mut x: usize = 1;
/// {
///     let add_two_to_x = || x += 2;
///     do_twice(add_two_to_x);
/// }
///
/// assert_eq!(x, 5);
/// ```
#[lang = "fn_mut"]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_paren_sugar]
#[rustc_on_unimplemented(
    on(
        Args = "()",
        note = "wrap the `{Self}` in a closure with no arguments: `|| {{ /* code */ }}`"
    ),
    on(
        Self = "unsafe fn",
        note = "unsafe function cannot be called generically without an unsafe block",
        // SAFETY: tidy is not smart enough to tell that the below unsafe block is a string
        label = "call the function in a closure: `|| unsafe {{ /* code */ }}`"
    ),
    message = "expected `{this:resolved}` signature, found `{Self}`",
    label = "expected `{this:resolved}` signature, found `{Self}`"
)]
#[fundamental] // so that regex can rely that `&str: !FnMut`
#[must_use = "closures are lazy and do nothing unless called"]
#[rustc_const_unstable(feature = "const_trait_impl", issue = "143874")]
pub const trait FnMut<Args: Tuple>: FnOnce<Args> {
    /// 执行调用操作。
    #[unstable(feature = "fn_traits", issue = "29625")]
    extern "rust-call" fn call_mut(&mut self, args: Args) -> Self::Output;
}

/// 接受按值接收者的调用运算符版本。
///
/// `FnOnce` 的实例可以被调用，但可能不能多次
/// 调用。因此，如果关于一个类型唯一知道的是它
/// 实现了 `FnOnce`，它就只能被调用一次。
///
/// `FnOnce` 由可能消费被捕获变量的闭包自动
/// 实现，以及所有实现了 [`FnMut`] 的类型，例如（安全的）
/// [函数指针][function pointers]（因为 `FnOnce` 是 [`FnMut`] 的超 trait）。
///
/// 由于 [`Fn`] 和 [`FnMut`] 都是 `FnOnce` 的子 trait，任何
/// [`Fn`] 或 [`FnMut`] 的实例都可以用在期望 `FnOnce` 的地方。
///
/// 当你想接受一个类似函数类型的参数，并且只需要调用它一次时，用 `FnOnce` 作为约束。
/// 如果你需要多次调用这个参数，
/// 用 [`FnMut`] 作为约束；如果你还需要它不修改状态，
/// 用 [`Fn`]。
///
/// 关于这个主题的更多信息，请看 [*The Rust Programming Language* 中关于闭包的一章][book]，
/// 那里有关于这个主题的更多内容。
///
/// 另外值得注意的是 `Fn` trait 的特殊语法（例如
/// `Fn(usize, bool) -> usize`）。对这方面的技术细节
/// 感兴趣的人可以参考 [*Rustonomicon* 中的相关部分][nomicon]。
///
/// [book]: ../../book/ch13-01-closures.html
/// [function pointers]: fn
/// [nomicon]: ../../nomicon/hrtb.html
///
/// # <a id="examples"></a>示例
///
/// ## <a id="using-a-fnonce-parameter"></a>使用 `FnOnce` 参数
///
/// ```
/// fn consume_with_relish<F>(func: F)
///     where F: FnOnce() -> String
/// {
///     // `func` consumes its captured variables, so it cannot be run more
///     // than once.
///     println!("Consumed: {}", func());
///
///     println!("Delicious!");
///
///     // Attempting to invoke `func()` again will throw a `use of moved
///     // value` error for `func`.
/// }
///
/// let x = String::from("x");
/// let consume_and_return_x = move || x;
/// consume_with_relish(consume_and_return_x);
///
/// // `consume_and_return_x` can no longer be invoked at this point
/// ```
#[lang = "fn_once"]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_paren_sugar]
#[rustc_on_unimplemented(
    on(
        Args = "()",
        note = "wrap the `{Self}` in a closure with no arguments: `|| {{ /* code */ }}`"
    ),
    on(
        Self = "unsafe fn",
        note = "unsafe function cannot be called generically without an unsafe block",
        // SAFETY: tidy is not smart enough to tell that the below unsafe block is a string
        label = "call the function in a closure: `|| unsafe {{ /* code */ }}`"
    ),
    message = "expected `{this:resolved}` signature, found `{Self}`",
    label = "expected `{this:resolved}` signature, found `{Self}`"
)]
#[fundamental] // so that regex can rely that `&str: !FnMut`
#[must_use = "closures are lazy and do nothing unless called"]
#[rustc_const_unstable(feature = "const_trait_impl", issue = "143874")]
pub const trait FnOnce<Args: Tuple> {
    /// 使用调用运算符之后的返回类型。
    #[lang = "fn_once_output"]
    #[stable(feature = "fn_once_output", since = "1.12.0")]
    type Output;

    /// 执行调用操作。
    #[unstable(feature = "fn_traits", issue = "29625")]
    extern "rust-call" fn call_once(self, args: Args) -> Self::Output;
}

mod impls {
    use crate::marker::Tuple;

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_trait_impl", issue = "143874")]
    const impl<A: Tuple, F: ?Sized> Fn<A> for &F
    where
        F: [const] Fn<A>,
    {
        extern "rust-call" fn call(&self, args: A) -> F::Output {
            (**self).call(args)
        }
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_trait_impl", issue = "143874")]
    const impl<A: Tuple, F: ?Sized> FnMut<A> for &F
    where
        F: [const] Fn<A>,
    {
        extern "rust-call" fn call_mut(&mut self, args: A) -> F::Output {
            (**self).call(args)
        }
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_trait_impl", issue = "143874")]
    const impl<A: Tuple, F: ?Sized> FnOnce<A> for &F
    where
        F: [const] Fn<A>,
    {
        type Output = F::Output;

        extern "rust-call" fn call_once(self, args: A) -> F::Output {
            (*self).call(args)
        }
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_trait_impl", issue = "143874")]
    const impl<A: Tuple, F: ?Sized> FnMut<A> for &mut F
    where
        F: [const] FnMut<A>,
    {
        extern "rust-call" fn call_mut(&mut self, args: A) -> F::Output {
            (*self).call_mut(args)
        }
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_trait_impl", issue = "143874")]
    const impl<A: Tuple, F: ?Sized> FnOnce<A> for &mut F
    where
        F: [const] FnMut<A>,
    {
        type Output = F::Output;
        extern "rust-call" fn call_once(self, args: A) -> F::Output {
            (*self).call_mut(args)
        }
    }
}

unsafe extern "C" {
    /// 一个表示函数机器码的类型。
    ///
    /// 指向这个类型的指针类似于[函数指针][fn]，
    /// 但没有指定函数的签名或 ABI，并且不能
    /// 在安全代码中用来调用这个函数。
    ///
    /// 指向这个类型的指针可以用 [`FnPtr`] trait 得到。
    #[unstable(feature = "fn_static", issue = "148768")]
    #[lang = "code"]
    pub type Code;
}

/// 一个由所有函数指针和函数定义类型实现的通用 trait
#[unstable(feature = "fn_static", issue = "148768")]
#[lang = "fn_addr_trait"]
#[rustc_deny_explicit_impl]
#[rustc_dyn_incompatible_trait]
pub unsafe trait FnAddr: Copy {
    /// 返回函数指针的地址。
    #[unstable(feature = "fn_static", issue = "148768")]
    #[lang = "fn_addr_addr_fn"]
    fn addr(self) -> usize {
        self.as_ptr().addr().get()
    }

    /// 把函数指针作为一个 [`NonNull<Code>`] 返回。
    #[unstable(feature = "fn_static", issue = "148768")]
    #[lang = "fn_addr_as_ptr"]
    fn as_ptr(self) -> NonNull<Code>;
}

/// 一个由所有函数指针实现的通用 trait。
#[unstable(feature = "fn_static", issue = "148768")]
#[lang = "fn_ptr_trait"]
#[fundamental]
#[rustc_deny_explicit_impl]
#[rustc_dyn_incompatible_trait]
pub unsafe trait FnPtr: FnAddr {
    /// 从一个 `NonNull` 指针构造一个函数指针。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数指针必须是从一个
    /// ABI 兼容的函数指针类型上通过 [`FnAddr::as_ptr`] 或 [`crate::any::TypeId::fn_def_to_code`]
    /// 调用得到的。
    #[unstable(feature = "fn_static", issue = "148768")]
    #[lang = "fn_ptr_from_ptr"]
    unsafe fn from_ptr(ptr: NonNull<Code>) -> Self;
}

/// 为所有函数定义和不捕获的闭包实现。
#[unstable(feature = "fn_static", issue = "148768")]
#[lang = "fn_static"]
#[rustc_deny_explicit_impl]
#[rustc_dyn_incompatible_trait]
pub unsafe trait FnStatic: FnAddr {
    /// 这个函数实例。
    #[lang = "fn_static_instance"]
    #[unstable(feature = "fn_static", issue = "148768")]
    const INSTANCE: Self;

    /// 函数指针类型。
    #[unstable(feature = "fn_static", issue = "148768")]
    #[lang = "fn_static_fn_ptr"]
    type FnPtr: FnPtr;

    /// 返回这个函数实例的函数指针。
    #[unstable(feature = "fn_static", issue = "148768")]
    #[lang = "fn_static_as_fn"]
    fn as_fn(self) -> Self::FnPtr;
}
