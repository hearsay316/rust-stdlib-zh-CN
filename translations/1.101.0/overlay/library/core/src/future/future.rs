#![stable(feature = "futures_api", since = "1.36.0")]

use crate::ops;
use crate::pin::Pin;
use crate::task::{Context, Poll};

/// future 代表一次异步计算（等待结果时不必停住整个程序，可以先去做别的事），通常通过
/// [`async`] 来创建。
///
/// future 是一种可能还没算完的值。
/// 这种“异步值”让线程可以一边等待这个值准备好，
/// 一边继续做有用的工作。
///
/// # <a id="the-poll-method"></a>`poll` 方法
///
/// future 的核心方法 `poll`（轮询，也就是主动去问一句“算好了没”）会*尝试*求得这个 future 的最终值。
/// 如果值还没准备好，这个方法不会阻塞（停在那里干等）。相反，
/// 当前任务会先被登记下来，安排好以后再唤醒：
/// 等到有可能通过再次 `poll` 取得进一步进展时就唤醒它。传给 `poll` 方法的 `context`
/// 可以提供一个 [`Waker`]，它是一个句柄（相当于一个“把手”），
/// 用来唤醒当前任务。
///
/// 使用 future 时，你一般不会直接调用 `poll`，
/// 而是对这个值使用 `.await`。
///
/// [`async`]: ../../std/keyword.async.html
/// [`Waker`]: crate::task::Waker
#[doc(notable_trait(color = "transparent"))]
#[doc(search_unbox)]
#[must_use = "futures do nothing unless you `.await` or poll them"]
#[stable(feature = "futures_api", since = "1.36.0")]
#[lang = "future_trait"]
#[diagnostic::on_unimplemented(
    label = "`{Self}` is not a future",
    message = "`{Self}` is not a future"
)]
pub trait Future {
    /// 完成时产出的值的类型。
    #[stable(feature = "futures_api", since = "1.36.0")]
    #[lang = "future_output"]
    type Output;

    /// 尝试把 future 求解成最终值；如果值还没准备好，
    /// 就把当前任务登记上，以便之后唤醒它。
    ///
    /// # <a id="return-value"></a>返回值
    ///
    /// 这个函数返回：
    ///
    /// - 如果 future 还没准备好，返回 [`Poll::Pending`]
    /// - [`Poll::Ready(val)`]，其中带有这个 future 的结果 `val`；这一项的条件是：
    ///   这个 future 已经成功完成。
    ///
    /// future 一旦完成，使用方就不应该再对它调用 `poll`（轮询）了。
    ///
    /// 当 future 还没准备好时，`poll` 会返回 `Poll::Pending`，
    /// 并存下从当前 [`Context`] 里取得的 [`Waker`] 的一个克隆（副本）。
    /// 一旦 future 可以取得进展，就会唤醒这个 [`Waker`]。
    /// 举个例子，如果有一个 future 正在等待某个套接字（socket，网络连接的一端）变得可读，
    /// 它就会对 [`Waker`] 调用 `.clone()`，并把克隆出来的那份存起来。
    /// 当别处传来一个信号，表明这个套接字已经可读时，
    /// 就会调用 [`Waker::wake`]，于是这个套接字 future 所在的任务被唤醒。
    /// 任务被唤醒之后，应该再尝试对 future 调用一次 `poll`；
    /// 这次调用可能得出最终值，也可能还得不到。
    ///
    /// 注意，多次调用 `poll` 时，只有那个 [`Waker`]，
    /// 也就是最近一次调用时传入的 [`Context`] 所提供的那个，才应该被安排
    /// 去接收唤醒。
    ///
    /// # <a id="runtime-characteristics"></a>运行时特性
    ///
    /// future 本身是*惰性*的（自己不会动）；必须*主动*对它进行 `poll`（轮询），
    /// 底层的计算才能往前推进。
    /// 这意味着，每当当前任务被唤醒，它都应该主动地重新 `poll` 自己仍然关心的
    /// 那些尚未完成的 future。
    ///
    /// 话虽如此，有些 future 代表的值，可能是由另一个任务在计算的。
    /// 在这种情况下，future 底层的计算只是一条“管道”，
    /// 用来传递另一个任务正在计算的值；
    /// 而那个任务会独立于这个 future 继续进行。
    /// 这类 future 通常是在把一个新任务派生（spawn，也就是启动）到异步运行时里的时候得到的；
    /// 异步运行时（async runtime）指的是负责调度、执行异步任务的那部分程序。
    ///
    /// 不应该在紧密的循环里一遍又一遍地调用 `poll` 函数——
    /// 相反，只应该在 future 表示自己已经可以继续推进时才调用它
    /// （它是通过调用 `wake()` 来表示这一点的）。如果你熟悉 Unix 上的系统调用（syscall，程序请操作系统办事的接口）
    /// `poll(2)` 或 `select(2)`，那么值得注意：future 通常
    /// *不会*有“每次唤醒都得把所有事件查一遍”这样的麻烦；
    /// 它们更像 `epoll(4)`。
    ///
    /// 实现 `poll` 时应该尽量很快返回，而且不应该阻塞。
    /// 很快返回可以避免不必要地把线程或事件循环（event loop，反复等待并处理事件的那个循环）堵住。
    /// 如果事先就知道，
    /// 某次 `poll` 调用可能要花不少时间，就应该把这项工作交给线程池（thread pool，一组随时可以干活的线程）或类似的东西去做，
    /// 好让 `poll`
    /// 能够很快返回。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// future 一旦完成（也就是 `poll` 返回了 `Ready`），
    /// 再调用它的 `poll` 方法就可能 panic（程序出错并中止当前执行）、永远阻塞下去，
    /// 或者造成别的问题；对于这种调用会产生什么影响，`Future` trait 没有任何要求。
    /// 不过，由于 `poll` 方法没有标成 `unsafe`，
    /// Rust 的常规规则仍然适用：调用绝不能导致未定义行为（Rust 不规定会发生什么），
    /// 比如内存损坏、错误地使用 `unsafe` 函数之类，
    /// 不管 future 处于什么状态。
    ///
    /// [`Poll::Ready(val)`]: Poll::Ready
    /// [`Waker`]: crate::task::Waker
    /// [`Waker::wake`]: crate::task::Waker::wake
    #[lang = "poll"]
    #[stable(feature = "futures_api", since = "1.36.0")]
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output>;
}

#[stable(feature = "futures_api", since = "1.36.0")]
impl<F: ?Sized + Future + Unpin> Future for &mut F {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        F::poll(Pin::new(&mut **self), cx)
    }
}

#[stable(feature = "futures_api", since = "1.36.0")]
impl<P> Future for Pin<P>
where
    P: ops::DerefMut<Target: Future>,
{
    type Output = <<P as ops::Deref>::Target as Future>::Output;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        <P::Target as Future>::poll(self.as_deref_mut(), cx)
    }
}
