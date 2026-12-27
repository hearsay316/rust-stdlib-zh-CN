use crate::future::Future;
use crate::pin::Pin;
use crate::task::{Context, Poll};

/// 一个立刻就绪、带着一个值的 future。
///
/// 这个 `struct` 由 [`ready()`] 创建。
/// 更多信息请看它的文档。
#[stable(feature = "future_readiness_fns", since = "1.48.0")]
#[derive(Debug, Clone)]
#[must_use = "futures do nothing unless you `.await` or poll them"]
pub struct Ready<T>(Option<T>);

#[stable(feature = "future_readiness_fns", since = "1.48.0")]
impl<T> Unpin for Ready<T> {}

#[stable(feature = "future_readiness_fns", since = "1.48.0")]
impl<T> Future for Ready<T> {
    type Output = T;

    #[inline]
    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<T> {
        Poll::Ready(self.0.take().expect("`Ready` should not be polled after completion"))
    }
}

impl<T> Ready<T> {
    /// 消费掉这个 `Ready`，返回它包装的值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个 [`Ready`] 已经被轮询到完成，就会 panic（程序报错并中止当前执行）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::future;
    ///
    /// let a = future::ready(1);
    /// assert_eq!(a.into_inner(), 1);
    /// ```
    #[stable(feature = "ready_into_inner", since = "1.82.0")]
    #[must_use]
    #[inline]
    pub fn into_inner(self) -> T {
        self.0.expect("`into_inner()` should not be called on `Ready` after completion")
    }
}

/// 创建一个立刻就绪、带着一个值的 future。
///
/// 通过这个函数创建的 future，在功能上和通过
/// `async {}` 创建的那些差不多。主要的区别是，通过这个函数创建的 future
/// 是有名字的（它的类型是一个公开命名的类型），并且实现了 `Unpin`。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::future;
///
/// # async fn run() {
/// let a = future::ready(1);
/// assert_eq!(a.await, 1);
/// # }
/// ```
#[stable(feature = "future_readiness_fns", since = "1.48.0")]
pub fn ready<T>(t: T) -> Ready<T> {
    Ready(Some(t))
}
