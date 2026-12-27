//! 可组合（可以把多个处理步骤拼接起来）的异步迭代。
//!
//! 如果你手上有了某种异步（不必干等结果，等待时可以先去做别的事）的集合，
//! 并且需要对集合里的元素做某种操作，
//! 你很快就会遇到“异步迭代器”（async iterator，取下一个元素时可能需要等待的迭代器）。异步迭代器在
//! 地道的异步 Rust 代码里用得非常多，所以值得花时间去熟悉它们。
//!
//! 在进一步解释之前，先说说这个模块是怎么组织的：
//!
//! # <a id="organization"></a>模块结构
//!
//! 这个模块大体上是按类型来组织的：
//!
//! * [Traits]（trait，规定类型需要提供哪些能力的约定）是核心部分：这些 trait 定义了有哪些种类的异步迭代器，
//!   以及能用它们做什么。这些 trait 的方法值得
//!   多花一些时间去学习。
//! * 函数提供了一些实用的方法，可以用来创建一些基础的异步迭代器。
//! * 结构体（struct，把若干数据打包在一起的自定义类型）经常是这个
//!   模块里各个 trait 的方法所返回的类型。你通常应该去看创建
//!   `struct` 的那个方法，而不是去看 `struct` 本身。想详细了解原因，
//!   请看“[实现异步迭代器](#implementing-async-iterator)”。
//!
//! [Traits]: #traits
//!
//! 就是这些！下面我们来深入了解异步迭代器。
//!
//! # <a id="async-iterators"></a>异步迭代器
//!
//! 这个模块的核心与灵魂就是 [`AsyncIterator`] trait。
//! [`AsyncIterator`] 的核心部分看起来是这样的：
//!
//! ```
//! # use core::task::{Context, Poll};
//! # use core::pin::Pin;
//! trait AsyncIterator {
//!     type Item;
//!     fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>>;
//! }
//! ```
//!
//! 和 `Iterator` 不同，`AsyncIterator` 区分了下面两个方法：一个是 [`poll_next`]
//! 方法，实现 `AsyncIterator` 时会用到它；另一个是（尚待实现的）
//! `next` 方法，在使用（消费）异步迭代器时会用到它。`AsyncIterator` 的使用者
//! 只需要关心 `next`：调用它时，它会返回一个 future（代表一次异步计算的对象，结果要等它完成才能拿到），这个 future
//! 会产出 `Option<AsyncIterator::Item>`。
//!
//! 只要还有元素，`next` 返回的 future 就会产出 `Some(Item)`；
//! 而一旦元素全部取完，它就会产出 `None`，用来表示
//! 迭代已经结束。如果我们在等某个异步操作
//! 完成，这个 future 就会一直等到异步迭代器能够再次产出元素为止。
//!
//! 每个异步迭代器都可以自己选择要不要恢复迭代，因此之后再次调用 `next`
//! 时，可能会在某个时刻再次产出 `Some(Item)`，也可能不会。
//!
//! [`AsyncIterator`] 的完整定义里还包括一些其他方法，
//! 但它们都是默认方法（不用自己写就自带的方法），是在 [`poll_next`] 的基础上实现的，所以你
//! 不用额外做什么就能直接用上它们。
//!
//! [`Poll`]: super::task::Poll
//! [`poll_next`]: AsyncIterator::poll_next
//!
//! # <a id="implementing-async-iterator"></a>实现异步迭代器
//!
//! 创建你自己的异步迭代器需要两步：先创建一个 `struct`，用它
//! 保存异步迭代器的状态；然后再为这个结构体实现 [`AsyncIterator`]，
//! 也就是为刚才那个 `struct`。
//!
//! 我们来做一个名为 `Counter` 的异步迭代器，让它从 `1` 数到 `5`：
//!
//! ```no_run
//! #![feature(async_iterator)]
//! # use core::async_iter::AsyncIterator;
//! # use core::task::{Context, Poll};
//! # use core::pin::Pin;
//!
//! // First, the struct:
//!
//! /// An async iterator which counts from one to five
//! struct Counter {
//!     count: usize,
//! }
//!
//! // we want our count to start at one, so let's add a new() method to help.
//! // This isn't strictly necessary, but is convenient. Note that we start
//! // `count` at zero, we'll see why in `poll_next()`'s implementation below.
//! impl Counter {
//!     fn new() -> Counter {
//!         Counter { count: 0 }
//!     }
//! }
//!
//! // Then, we implement `AsyncIterator` for our `Counter`:
//!
//! impl AsyncIterator for Counter {
//!     // we will be counting with usize
//!     type Item = usize;
//!
//!     // poll_next() is the only required method
//!     fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
//!         // Increment our count. This is why we started at zero.
//!         self.count += 1;
//!
//!         // Check to see if we've finished counting or not.
//!         if self.count < 6 {
//!             Poll::Ready(Some(self.count))
//!         } else {
//!             Poll::Ready(None)
//!         }
//!     }
//! }
//! ```
//!
//! # <a id="laziness"></a>惰性
//!
//! 异步迭代器是*惰性*（lazy，不催就不动）的。这意味着，仅仅创建一个异步迭代器
//! _并不会真的做什么_。在你调用 `poll_next` 之前，什么事都不会真正发生。如果你创建
//! 异步迭代器只是为了它的副作用（side effect，除了给出元素之外顺带造成的其他影响），
//! 这一点有时会让人困惑。编译器会对这种行为发出警告：
//!
//! ```text
//! warning: unused result that must be used: async iterators do nothing unless polled
//! ```

mod async_iter;
mod from_iter;

pub use async_iter::{AsyncIterator, IntoAsyncIterator};
pub use from_iter::{FromIter, from_iter};
