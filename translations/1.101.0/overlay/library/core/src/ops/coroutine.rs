use crate::pin::Pin;

/// 协程恢复的结果。
///
/// 这个枚举由 `Coroutine::resume` 方法返回，表明
/// 协程可能的返回值。目前它对应于
/// 一个挂起点（`Yielded`）或一个终止点（`Complete`）。
#[derive(Clone, Copy, PartialEq, PartialOrd, Eq, Ord, Debug, Hash)]
#[lang = "coroutine_state"]
#[unstable(feature = "coroutine_trait", issue = "43122")]
pub enum CoroutineState<Y, R> {
    /// 协程带着一个值挂起了。
    ///
    /// 这个状态表明一个协程已经被挂起，通常
    /// 对应于一个 `yield` 语句。这个变体中提供的值
    /// 对应于传给 `yield` 的表达式，让协程
    /// 能在每次产出时提供一个值。
    Yielded(Y),

    /// 协程带着一个返回值结束了。
    ///
    /// 这个状态表明一个协程已经带着
    /// 提供的值结束了执行。一旦协程返回了 `Complete`，
    /// 再调用 `resume` 就被认为是程序员错误。
    Complete(R),
}

/// 由内建协程类型实现的 trait。
///
/// 协程目前是 Rust 中的一个
/// 实验性语言特性。协程在 [RFC 2033] 中加入，
/// 目前的意图主要是为 async/await
/// 语法提供一个构建块，但很可能也会扩展到为
/// 迭代器和其他原语提供一种符合人体工学的定义。
///
/// 协程的语法和语义是不稳定的，需要一个
/// 进一步的 RFC 才能稳定。不过目前，语法是
/// 类似闭包的：
///
/// ```rust
/// #![feature(coroutines)]
/// #![feature(coroutine_trait)]
/// #![feature(stmt_expr_attributes)]
///
/// use std::ops::{Coroutine, CoroutineState};
/// use std::pin::Pin;
///
/// fn main() {
///     let mut coroutine = #[coroutine] || {
///         yield 1;
///         "foo"
///     };
///
///     match Pin::new(&mut coroutine).resume(()) {
///         CoroutineState::Yielded(1) => {}
///         _ => panic!("unexpected return from resume"),
///     }
///     match Pin::new(&mut coroutine).resume(()) {
///         CoroutineState::Complete("foo") => {}
///         _ => panic!("unexpected return from resume"),
///     }
/// }
/// ```
///
/// 关于协程的更多文档可以在 [unstable book] 中找到。
///
/// [RFC 2033]: https://github.com/rust-lang/rfcs/pull/2033
/// [unstable book]: ../../unstable-book/language-features/coroutines.html
#[lang = "coroutine"]
#[unstable(feature = "coroutine_trait", issue = "43122")]
#[fundamental]
#[must_use = "coroutines are lazy and do nothing unless resumed"]
pub trait Coroutine<R = ()> {
    /// 这个协程产出的值的类型。
    ///
    /// 这个关联类型对应于 `yield` 表达式，以及
    /// 每次协程产出时允许返回的值。
    /// 例如，一个作为协程的迭代器很可能把这个类型用作
    /// `T`，也就是被迭代的类型。
    #[lang = "coroutine_yield"]
    type Yield;

    /// 这个协程返回的值的类型。
    ///
    /// 它对应于协程返回的类型，可以是通过
    /// `return` 语句，也可以是隐式地作为协程
    /// 字面量的最后一个表达式。例如，future 会把它用作 `Result<T, E>`，因为它
    /// 代表一个已完成的 future。
    #[lang = "coroutine_return"]
    type Return;

    /// 恢复这个协程的执行。
    ///
    /// 这个函数会恢复协程的执行，如果它还没开始执行，就开始
    /// 执行。这个调用会返回到协程的
    /// 上一个挂起点，从最近的 `yield` 处恢复执行。
    /// 协程会继续执行，直到它产出一个值或者返回，
    /// 那时这个函数就会返回。
    ///
    /// # <a id="return-value"></a>返回值
    ///
    /// 这个函数返回的 `CoroutineState` 枚举表明
    /// 协程在返回时处于什么状态。如果返回的是 `Yielded` 变体，
    /// 那么协程已经到达一个挂起点，并且已经产出了
    /// 一个值。处于这种状态的协程可以在
    /// 之后恢复。
    ///
    /// 如果返回的是 `Complete`，那么协程已经完全结束，
    /// 结果就是提供的那个值。再恢复这个协程是
    /// 无效的。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果在之前已经返回过 `Complete` 变体之后再调用这个函数，它可能会
    /// panic。虽然语言保证协程字面量在
    /// `Complete` 之后恢复时会 panic，但这并没有保证对于
    /// `Coroutine` trait 的所有实现都成立。
    #[lang = "coroutine_resume"]
    fn resume(self: Pin<&mut Self>, arg: R) -> CoroutineState<Self::Yield, Self::Return>;
}

#[unstable(feature = "coroutine_trait", issue = "43122")]
impl<G: ?Sized + Coroutine<R>, R> Coroutine<R> for Pin<&mut G> {
    type Yield = G::Yield;
    type Return = G::Return;

    fn resume(mut self: Pin<&mut Self>, arg: R) -> CoroutineState<Self::Yield, Self::Return> {
        G::resume((*self).as_mut(), arg)
    }
}

#[unstable(feature = "coroutine_trait", issue = "43122")]
impl<G: ?Sized + Coroutine<R> + Unpin, R> Coroutine<R> for &mut G {
    type Yield = G::Yield;
    type Return = G::Return;

    fn resume(mut self: Pin<&mut Self>, arg: R) -> CoroutineState<Self::Yield, Self::Return> {
        G::resume(Pin::new(&mut *self), arg)
    }
}
