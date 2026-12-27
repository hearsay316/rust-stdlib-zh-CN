use crate::ops::DerefMut;
use crate::pin::Pin;
use crate::task::{Context, Poll};

/// 用来处理异步迭代器（asynchronous iterator，取下一个值时可以先等待的迭代器）的 trait（规定类型需要提供哪些能力的约定）。
///
/// 这是异步迭代器最主要的 trait。想进一步了解异步迭代器这个概念，
/// 请看[模块级文档][module-level documentation]。特别地，你
/// 可能想了解[如何实现 `AsyncIterator`][impl]。
///
/// [module-level documentation]: index.html
/// [impl]: index.html#implementing-async-iterator
#[unstable(feature = "async_iterator", issue = "79024")]
#[must_use = "async iterators do nothing unless polled"]
#[doc(alias = "Stream")]
#[lang = "async_iterator"]
pub trait AsyncIterator {
    /// 异步迭代器产出的元素的类型。
    type Item;

    /// 尝试从这个异步迭代器中取出下一个值；如果这个值还没准备好，就登记
    /// 当前任务，以便之后唤醒它；如果异步迭代器已经用完，就返回
    /// `None`。
    ///
    /// # <a id="return-value"></a>返回值
    ///
    /// 返回值有好几种可能，每一种都表示异步迭代器所处的
    /// 一种不同的状态：
    ///
    /// - `Poll::Pending` 表示这个异步迭代器的下一个值还没有
    ///   准备好。各个实现会保证：当下一个值可能已经准备好时，会通知
    ///   当前任务。
    ///
    /// - `Poll::Ready(Some(val))` 表示这个异步迭代器已经成功地
    ///   产出了一个值 `val`，并且在随后几次
    ///   调用 `poll_next` 时还可能产出更多的值。
    ///
    /// - `Poll::Ready(None)` 表示这个异步迭代器已经结束，
    ///   不应该再调用 `poll_next`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 异步迭代器一旦结束（也就是 `poll_next` 返回了 `Ready(None)`），再调用它的
    /// `poll_next` 方法可能引发 panic（程序报错并中断）、永远阻塞下去，或者造成其他种类的
    /// 问题；`AsyncIterator` trait（规定类型需要提供哪些能力的约定）对这样的调用
    /// 会产生什么影响没有任何要求。不过，由于 `poll_next` 方法没有标成 `unsafe`，
    /// Rust 的一般规则仍然适用：调用绝不能导致未定义行为（Rust 不规定会发生什么）
    /// （比如内存损坏、不正确地使用 `unsafe` 函数之类），
    /// 不管异步迭代器处于什么状态都是如此。
    #[lang = "async_iterator_poll_next"]
    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>>;

    /// 返回这个异步迭代器剩余长度的上下界。
    ///
    /// 具体来说，`size_hint()` 返回一个元组（tuple，把几个值按顺序打包在一起的东西），其中第一个元素
    /// 是下界，第二个元素是上界。
    ///
    /// 返回的元组的后半部分是一个 <code>[Option]<[usize]></code>。
    /// 这里的 [`None`] 表示：要么没有已知的上界，要么
    /// 上界超过了 [`usize`] 能表示的范围。
    ///
    /// # <a id="implementation-notes"></a>实现说明
    ///
    /// 并不强制要求异步迭代器的实现一定产出
    /// 所声明的元素个数。有问题的异步迭代器产出的元素可能少于下界，
    /// 也可能多于上界。
    ///
    /// `size_hint()` 主要是为了用于优化，比如
    /// 为异步迭代器的元素预留空间，但不能
    /// 被完全信任，例如不能靠它来省略 unsafe 代码中的边界检查。
    /// `size_hint()` 的实现即使有误，也不应该导致内存安全
    /// 被破坏（也就是程序错误地读写内存）。
    ///
    /// 尽管如此，实现时还是应该给出正确的估计，
    /// 否则就违反了这个 trait（规定类型需提供哪些能力的约定）要求的规则。
    ///
    /// 默认实现返回 <code>(0, [None])</code>，这个结果对任何
    /// 异步迭代器（async iterator，取下一个元素时可能需要等待的迭代器）来说都是正确的。
    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, None)
    }
}

#[unstable(feature = "async_iterator", issue = "79024")]
impl<S: ?Sized + AsyncIterator + Unpin> AsyncIterator for &mut S {
    type Item = S::Item;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        S::poll_next(Pin::new(&mut **self), cx)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (**self).size_hint()
    }
}

#[unstable(feature = "async_iterator", issue = "79024")]
impl<P> AsyncIterator for Pin<P>
where
    P: DerefMut,
    P::Target: AsyncIterator,
{
    type Item = <P::Target as AsyncIterator>::Item;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        <P::Target as AsyncIterator>::poll_next(self.as_deref_mut(), cx)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (**self).size_hint()
    }
}

#[unstable(feature = "async_gen_internals", issue = "none")]
impl<T> Poll<Option<T>> {
    /// 供内部脱糖（把简写展开成基本写法）使用的辅助函数——它会产出 `Ready(Some(t))`，
    /// 这对应于异步迭代器产出一个值。
    #[doc(hidden)]
    #[unstable(feature = "async_gen_internals", issue = "none")]
    #[lang = "AsyncGenReady"]
    pub fn async_gen_ready(t: T) -> Self {
        Poll::Ready(Some(t))
    }

    /// 供内部脱糖使用的辅助常量——它会产出 `Pending`，
    /// 这对应于异步迭代器停在某个 `.await` 上等待。
    #[doc(hidden)]
    #[unstable(feature = "async_gen_internals", issue = "none")]
    #[lang = "AsyncGenPending"]
    // FIXME(gen_blocks): This probably could be deduplicated.
    pub const PENDING: Self = Poll::Pending;

    /// 供内部脱糖使用的辅助常量——它会产出 `Ready(None)`，
    /// 这对应于异步迭代器迭代结束。
    #[doc(hidden)]
    #[unstable(feature = "async_gen_internals", issue = "none")]
    #[lang = "AsyncGenFinished"]
    pub const FINISHED: Self = Poll::Ready(None);
}

/// 把某种东西转换成异步迭代器（async iterator，取下一个元素时可能需要等待的迭代器）
#[unstable(feature = "async_iterator", issue = "79024")]
#[rustc_diagnostic_item = "IntoAsyncIterator"]
pub trait IntoAsyncIterator {
    /// 这个迭代器产出的元素的类型
    type Item;
    /// 转换后得到的迭代器的类型
    type IntoAsyncIter: AsyncIterator<Item = Self::Item>;

    /// 把 `self` 转换成异步迭代器
    #[lang = "into_async_iter_into_iter"]
    fn into_async_iter(self) -> Self::IntoAsyncIter;
}

#[unstable(feature = "async_iterator", issue = "79024")]
impl<I: AsyncIterator> IntoAsyncIterator for I {
    type Item = I::Item;
    type IntoAsyncIter = I;

    fn into_async_iter(self) -> Self::IntoAsyncIter {
        self
    }
}
