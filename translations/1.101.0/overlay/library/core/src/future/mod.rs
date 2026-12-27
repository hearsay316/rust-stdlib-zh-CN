#![stable(feature = "futures_api", since = "1.36.0")]

//! 用于异步编程的基础功能。
//!
//! 请看最基本的 [`async`] 和 [`await`] 关键字，以及[异步书（async book）][async book]，
//! 来了解 Rust 中异步编程的更多信息。
//!
//! [`async`]: ../../std/keyword.async.html
//! [`await`]: ../../std/keyword.await.html
//! [async book]: https://rust-lang.github.io/async-book/

use crate::ptr::NonNull;
use crate::task::Context;

mod async_drop;
mod future;
mod into_future;
mod join;
mod pending;
mod poll_fn;
mod ready;

#[unstable(feature = "async_drop", issue = "126482")]
pub use async_drop::{AsyncDrop, async_drop_in_place};
#[stable(feature = "into_future", since = "1.64.0")]
pub use into_future::IntoFuture;
#[stable(feature = "future_readiness_fns", since = "1.48.0")]
pub use pending::{Pending, pending};
#[stable(feature = "future_poll_fn", since = "1.64.0")]
pub use poll_fn::{PollFn, poll_fn};
#[stable(feature = "future_readiness_fns", since = "1.48.0")]
pub use ready::{Ready, ready};

#[stable(feature = "futures_api", since = "1.36.0")]
pub use self::future::Future;
#[unstable(feature = "future_join", issue = "91642")]
pub use self::join::join;

/// 之所以需要这个类型，是因为：
///
/// a) 协程（coroutine，可以暂停、之后再继续执行的函数）无法实现 `for<'a, 'b> Coroutine<&'a mut Context<'b>>`，所以我们需要传递
///    一个裸指针（raw pointer，见 <https://github.com/rust-lang/rust/issues/68923>）。
/// b) 裸指针和 `NonNull` 都不是 `Send` 或 `Sync`，那样的话每一个 future
///    也会跟着变成非 Send/Sync 的，而我们不希望这样。
///
/// 它还简化了 `.await` 的 HIR 降级（HIR lowering，把代码翻译成编译器内部的一种中间表示）。
#[lang = "ResumeTy"]
#[doc(hidden)]
#[unstable(feature = "gen_future", issue = "none")]
#[derive(Debug, Copy, Clone)]
pub struct ResumeTy(NonNull<Context<'static>>);

#[unstable(feature = "gen_future", issue = "none")]
unsafe impl Send for ResumeTy {}

#[unstable(feature = "gen_future", issue = "none")]
unsafe impl Sync for ResumeTy {}

#[lang = "get_context"]
#[doc(hidden)]
#[unstable(feature = "gen_future", issue = "none")]
#[must_use]
#[inline]
pub unsafe fn get_context<'a, 'b>(cx: ResumeTy) -> &'a mut Context<'b> {
    // SAFETY: the caller must guarantee that `cx.0` is a valid pointer
    // that fulfills all the requirements for a mutable reference.
    unsafe { &mut *cx.0.as_ptr().cast() }
}
