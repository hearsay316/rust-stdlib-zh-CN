//! 有用的同步原语。
//!
//! ## <a id="the-need-for-synchronization"></a>为什么需要同步
//!
//! 从概念上讲，一个 Rust 程序是一系列将在
//! 计算机上执行的操作。程序中
//! 发生的事件的时间线和代码中操作的顺序是一致的。
//!
//! 考虑下面这段对一些全局 static 变量进行操作的代码：
//!
//! ```rust
//! // FIXME(static_mut_refs): use raw pointers instead of references
//! #![allow(static_mut_refs)]
//!
//! static mut A: u32 = 0;
//! static mut B: u32 = 0;
//! static mut C: u32 = 0;
//!
//! fn main() {
//!     unsafe {
//!         A = 3;
//!         B = 4;
//!         A = A + B;
//!         C = B;
//!         println!("{A} {B} {C}");
//!         C = A;
//!     }
//! }
//! ```
//!
//! 看起来就像内存里存的一些变量被改变了，做了一次
//! 加法，结果被存进了 `A`，而变量 `C` 被
//! 修改了两次。
//!
//! 当只涉及单个线程时，结果和预期的一样：
//! 会打印 `7 4 4` 这一行。
//!
//! 至于幕后发生了什么，当启用优化时，
//! 最终生成的机器代码可能和这段代码看起来非常不同：
//!
//! - 对 `C` 的第一次存储可能被移到对 `A` 或 `B` 的存储之前，
//!   *就好像*我们写的是 `C = 4; A = 3; B = 4`。
//!
//! - 把 `A + B` 赋值给 `A` 可能被去掉，因为这个和可以
//!   存在一个临时位置里，直到它被打印出来，而全局变量
//!   从来不会被更新。
//!
//! - 最终的结果可以只通过在编译时
//!   看代码就确定下来，所以[常量折叠][constant folding]可能把整个
//!   代码块变成一句简单的 `println!("7 4 4")`。
//!
//! 编译器被允许执行这些
//! 优化的任意组合，只要最终优化后的代码执行时
//! 产生的结果和未优化的代码相同。
//!
//! 由于现代计算机中涉及的[并发][concurrency]，
//! 关于程序执行顺序的假设往往是错的。访问
//! 全局变量可能导致不确定的结果，**即使**
//! 禁用了编译器优化，也**仍然有可能**
//! 引入同步 bug。
//!
//! 注意，多亏了 Rust 的安全保证，访问全局（static）
//! 变量需要 `unsafe` 代码，前提是我们不使用
//! 这个模块里的任何同步原语。
//!
//! [constant folding]: https://en.wikipedia.org/wiki/Constant_folding
//! [concurrency]: https://en.wikipedia.org/wiki/Concurrency_(computer_science)
//!
//! ## <a id="out-of-order-execution"></a>乱序执行
//!
//! 指令可能以不同于我们定义的顺序执行，
//! 原因有很多：
//!
//! - **编译器**重排指令：如果编译器能在
//!   更早的点发出一条指令，它就会尽量这样做。例如，它
//!   可能把内存读取提升到代码块的开头，让 CPU 可以
//!   开始从内存[预取][prefetching]这些值。
//!
//!   在单线程场景中，这会在编写
//!   信号处理函数或某些种类的底层代码时引起问题。
//!   使用[编译器栅栏][compiler fences]来阻止这种重排。
//!
//! - **单个处理器**[乱序][out-of-order]执行指令：
//!   现代 CPU 能够进行[超标量][superscalar]执行，
//!   也就是说，多条指令可能同时执行，
//!   尽管机器代码描述的是一个顺序过程。
//!
//!   这种重排由 CPU 透明地处理。
//!
//! - **多处理器**系统同时执行多个硬件线程：
//!   在多线程场景中，你可以使用两种
//!   原语来处理同步：
//!   - [内存栅栏][memory fences]确保内存访问对
//!   其他 CPU 是可见的，并且顺序正确。
//!   - [原子操作][atomic operations]确保对同一个
//!   内存位置的同时访问不会导致未定义行为。
//!
//! [prefetching]: https://en.wikipedia.org/wiki/Cache_prefetching
//! [compiler fences]: crate::sync::atomic::compiler_fence
//! [out-of-order]: https://en.wikipedia.org/wiki/Out-of-order_execution
//! [superscalar]: https://en.wikipedia.org/wiki/Superscalar_processor
//! [memory fences]: crate::sync::atomic::fence
//! [atomic operations]: crate::sync::atomic
//!
//! ## <a id="higher-level-synchronization-objects"></a>更高层的同步对象
//!
//! 大多数底层同步原语都很容易出错，
//! 用起来也不方便，这就是为什么标准库还暴露了一些
//! 更高层的同步对象。
//!
//! 这些抽象可以用更底层的原语构建出来。
//! 为了效率，标准库里的同步对象通常
//! 是在操作系统内核的帮助下实现的，内核
//! 能够在线程阻塞于获取
//! 锁的时候重新调度它们。
//!
//! 下面是可用的同步
//! 对象的一个概览：
//!
//! - [`Arc`]：原子引用计数指针，可以用在
//!   多线程环境中，延长一些
//!   数据的生命期，直到所有线程都用完它。
//!
//! - [`Barrier`]：确保多个线程会互相等待，
//!   直到都到达程序中的某个点，然后所有线程
//!   一起继续执行。
//!
//! - [`Condvar`]：条件变量，提供了在等待某个事件发生时阻塞
//!   一个线程的能力。
//!
//! - [`mpsc`]：多生产者、单消费者队列，用于
//!   基于消息的通信。可以提供一种轻量的
//!   线程间同步机制，代价是一些
//!   额外的内存。
//!
//! - [`mpmc`]：多生产者、多消费者队列，用于
//!   基于消息的通信。可以提供一种轻量的
//!   线程间同步机制，代价是一些
//!   额外的内存。
//!
//! - [`Mutex`]：互斥机制，确保
//!   同一时刻最多只有一个线程能访问某些数据。
//!
//! - [`Once`]：用于线程安全的一次性全局初始化过程。
//!   主要用于实现像 [`OnceLock`] 这样的其他类型。
//!
//! - [`OnceLock`]：用于线程安全的一次性初始化
//!   一个变量，初始化器可能根据调用者而不同。
//!
//! - [`LazyLock`]：用于线程安全的一次性初始化
//!   一个变量，使用创建时提供的一个无参初始化函数。
//!
//! - [`RwLock`]：提供一种互斥机制，
//!   允许多个读者同时访问，但同时只允许
//!   一个写者。在某些情况下，这可能比
//!   互斥锁更高效。
//!
//! [`Arc`]: crate::sync::Arc
//! [`Barrier`]: crate::sync::Barrier
//! [`Condvar`]: crate::sync::Condvar
//! [`mpmc`]: crate::sync::mpmc
//! [`mpsc`]: crate::sync::mpsc
//! [`Mutex`]: crate::sync::Mutex
//! [`Once`]: crate::sync::Once
//! [`OnceLock`]: crate::sync::OnceLock
//! [`RwLock`]: crate::sync::RwLock
//!
//! ## <a id="blocking-guarantees"></a>阻塞保证
//!
//! 文档说明不会阻塞的方法永远不会阻塞无限长的时间。
//! 也就是说，它们内部可能通过平台原语阻塞，但仍然“表现得”像非阻塞一样。这个区别对大多数程序来说是不可见的。
//!
//! 这只对那些不允许阻塞的平台有意义，例如主线程上的多线程 WebAssembly。
//! 在这方面，`std::sync` 里的实现都不保证是（或保持）非阻塞的。

#![stable(feature = "rust1", since = "1.0.0")]

// No formatting: this file is just re-exports, and their order is worth preserving.
#![cfg_attr(rustfmt, rustfmt::skip)]

// These come from `core` & `alloc` and only in one flavor: no poisoning.
#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
pub use core::sync::SyncView;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::sync::atomic;

#[unstable(feature = "unique_rc_arc", issue = "112566")]
pub use alloc_crate::sync::UniqueArc;
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::sync::{Arc, Weak};

#[unstable(feature = "mpmc_channel", issue = "126840")]
pub mod mpmc;
pub mod mpsc;
#[unstable(feature = "oneshot_channel", issue = "143674")]
pub mod oneshot;

pub(crate) mod once; // `pub(crate)` for the `sys::sync::once` implementations and `LazyLock`.

#[stable(feature = "rust1", since = "1.0.0")]
pub use self::once::{Once, OnceState};

#[stable(feature = "rust1", since = "1.0.0")]
#[doc(inline)]
#[expect(deprecated)]
pub use self::once::ONCE_INIT;

mod barrier;
mod lazy_lock;
mod once_lock;
mod reentrant_lock;

// These exist only in one flavor: no poisoning.
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::barrier::{Barrier, BarrierWaitResult};
#[stable(feature = "lazy_cell", since = "1.80.0")]
pub use self::lazy_lock::LazyLock;
#[stable(feature = "once_cell", since = "1.70.0")]
pub use self::once_lock::OnceLock;
#[unstable(feature = "reentrant_lock", issue = "121440")]
pub use self::reentrant_lock::{ReentrantLock, ReentrantLockGuard};

// Note: in the future we will change the default version in `std::sync` to the non-poisoning
// version over an edition.
// See https://github.com/rust-lang/rust/issues/134645#issuecomment-3324577500 for more details.

#[unstable(feature = "sync_nonpoison", issue = "134645")]
pub mod nonpoison;
#[unstable(feature = "sync_poison_mod", issue = "134646")]
pub mod poison;

// FIXME(sync_poison_mod): remove all `#[doc(inline)]` once the modules are stabilized.

// These exist only with poisoning.
#[stable(feature = "rust1", since = "1.0.0")]
#[doc(inline)]
pub use self::poison::{LockResult, PoisonError};

// These exist in both flavors: with and without poisoning.
// The historical default is the version with poisoning.
#[stable(feature = "rust1", since = "1.0.0")]
#[doc(inline)]
pub use self::poison::{
    TryLockError, TryLockResult,
    Mutex, MutexGuard,
    RwLock, RwLockReadGuard, RwLockWriteGuard,
    Condvar,
};

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
#[doc(inline)]
pub use self::poison::{MappedMutexGuard, MappedRwLockReadGuard, MappedRwLockWriteGuard};

/// 一个类型，表明对条件变量的定时等待
/// 是不是因为超时而返回的。
///
/// 它由 [`wait_timeout`] 方法返回。
///
/// [`wait_timeout`]: Condvar::wait_timeout
#[derive(Debug, PartialEq, Eq, Copy, Clone)]
#[stable(feature = "wait_timeout", since = "1.5.0")]
pub struct WaitTimeoutResult(bool);

impl WaitTimeoutResult {
    /// 如果已知这次等待超时了，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 这个例子启动一个线程，它会先睡 20 毫秒，
    /// 然后更新一个布尔值，再通知条件变量。
    ///
    /// 主线程会在条件变量上以 10 毫秒的超时等待，
    /// 超时后就退出循环。
    ///
    /// ```
    /// use std::sync::{Arc, Condvar, Mutex};
    /// use std::thread;
    /// use std::time::Duration;
    ///
    /// let pair = Arc::new((Mutex::new(false), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// # let handle =
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///
    ///     // Let's wait 20 milliseconds before notifying the condvar.
    ///     thread::sleep(Duration::from_millis(20));
    ///
    ///     let mut started = lock.lock().unwrap();
    ///     // We update the boolean value.
    ///     *started = true;
    ///     cvar.notify_one();
    /// });
    ///
    /// // Wait for the thread to start up.
    /// let (lock, cvar) = &*pair;
    /// loop {
    ///     // Let's put a timeout on the condvar's wait.
    ///     let result = cvar.wait_timeout(lock.lock().unwrap(), Duration::from_millis(10)).unwrap();
    ///     // 10 milliseconds have passed.
    ///     if result.1.timed_out() {
    ///         // timed out now and we can leave.
    ///         break
    ///     }
    /// }
    /// # // Prevent leaks for Miri.
    /// # let _ = handle.join();
    /// ```
    #[must_use]
    #[stable(feature = "wait_timeout", since = "1.5.0")]
    pub fn timed_out(&self) -> bool {
        self.0
    }
}
