//! 原生线程。
//!
//! ## <a id="the-threading-model"></a>线程模型
//!
//! 一个正在运行的 Rust 程序由一组操作系统原生线程组成，
//! 每个线程都有自己的栈和本地状态。线程可以有名字，
//! 并且提供了一些内置的底层同步支持。
//!
//! 线程之间的通信可以通过
//! [channels]（Rust 用来传递消息的类型）来进行，也可以配合[其他形式的线程
//! 同步](../../std/sync/index.html)以及共享内存的数据
//! 结构。特别是，那些保证是
//! 线程安全的，就能很容易地在线程之间共享，用的是
//! 原子引用计数（用原子操作来统计“有几个主人”）的容器 [`Arc`]。
//!
//! 在 Rust 里，致命的逻辑错误会导致*线程 panic*（线程报错并中止），在此期间
//! 线程会对栈进行回退展开（unwind，一层层退出函数），运行析构函数并释放
//! 它拥有的资源。虽然 panic 并不是被设计成“try/catch”那样的机制，
//! 但 Rust 里的 panic 仍然可以被捕获（除非编译时设置了 `panic=abort`），方法是
//! 用 [`catch_unwind`](crate::panic::catch_unwind)，捕获之后可以从中恢复，
//! 也可以用
//! [`resume_unwind`](crate::panic::resume_unwind) 把它继续传播出去。如果这个 panic
//! 没有被捕获，线程就会退出，不过也可以选择在另一个线程里
//! 用 [`join`] 察觉到这个 panic。如果主线程发生了 panic
//! 而这个 panic 没有被捕获，整个程序就会以一个
//! 非零的退出码结束。
//!
//! 当 Rust 程序的主线程终止时，整个程序都会
//! 关闭，即使其他线程还在运行；而剩下的这些线程栈上的析构函数
//! 可能不会被执行。不过，这个模块
//! 提供了方便的工具，可以自动等待一个线程
//! 终止（也就是 join）。
//!
//! ## <a id="spawning-a-thread"></a>创建线程
//!
//! 用 [`thread::spawn`][`spawn`] 函数可以创建一个新线程：
//!
//! ```rust
//! use std::thread;
//!
//! thread::spawn(move || {
//!     // some work here
//! });
//! ```
//!
//! 在这个例子中，新创建的线程是“分离的”（detached），意思是程序
//! 没有办法知道这个线程什么时候运行完毕，或者以别的
//! 方式终止。
//!
//! 想知道线程什么时候运行完毕，就必须拿到 [`JoinHandle`]
//! 对象，它是调用 [`spawn`] 时返回的，它提供了
//! 一个 `join` 方法，让调用者可以等待新创建的线程
//! 运行完毕：
//!
//! ```rust
//! use std::thread;
//!
//! let thread_join_handle = thread::spawn(move || {
//!     // some work here
//! });
//! // some work here
//! let res = thread_join_handle.join();
//! ```
//!
//! [`join`] 方法返回一个 [`thread::Result`]：如果线程正常结束，里面是 [`Ok`]，装着新创建的线程
//! 最后产生的值；如果线程 panic 了，里面是 [`Err`]，装着传给
//! [`panic!`] 调用的那个值。
//!
//! 注意，创建新线程的那个线程和被创建出来的线程之间，并没有父/子关系。
//! 特别是，被创建出来的线程可能比创建它的线程活得久，也
//! 可能不比它久，除非创建它的线程是主线程。
//!
//! ## <a id="configuring-threads"></a>配置线程
//!
//! 新线程在被创建出来之前，可以通过 [`Builder`] 类型来配置，
//! 它目前允许你设置线程的名字和栈大小：
//!
//! ```rust
//! # #![allow(unused_must_use)]
//! use std::thread;
//!
//! thread::Builder::new().name("thread1".to_string()).spawn(move || {
//!     println!("Hello, world!");
//! });
//! ```
//!
//! ## <a id="the-thread-type"></a>`Thread` 类型
//!
//! 线程用 [`Thread`] 类型来表示，你可以通过下面两种
//! 办法之一拿到它：
//!
//! * 创建一个新线程，比如用 [`thread::spawn`][`spawn`]
//!   函数来创建线程，然后在得到的 [`JoinHandle`] 上调用 [`thread`][`JoinHandle::thread`] 方法。
//! * 获取当前线程：使用 [`thread::current`] 函数。
//!
//! 即使线程不是由这个模块的接口创建出来的，[`thread::current`]
//! 函数也照样能用。
//!
//! ## <a id="thread-local-storage"></a>线程本地存储
//!
//! 这个模块还为 Rust 程序提供了线程本地存储的实现。
//! 线程本地存储是一种把数据存进“全局变量”的方法，
//! 但程序里的每个线程都有属于自己的一份副本。
//! 各线程不共享这份数据，所以访问它不需要同步。
//!
//! 线程本地键（thread-local key）拥有它所装的那个值，并会在
//! 线程退出时销毁这个值。它用 [`thread_local!`] 宏来创建，可以装任何
//! 是 `'static` 的值（不能装借来的指针）。它提供一个访问函数，
//! [`with`]，它把指向这个值的一个共享引用交给指定的
//! 闭包。线程本地键只允许对值进行共享访问，因为如果允许可变借用，就没
//! 办法保证唯一性。大多数值
//! 都会想借助某种形式的**内部可变性（interior mutability）**，
//! 也就是通过 [`Cell`] 或 [`RefCell`] 类型来实现。
//!
//! ## <a id="naming-threads"></a>给线程起名字
//!
//! 线程可以带上一个名字，方便识别。默认情况下，新创建出来的
//! 线程都是没有名字的。想给线程指定一个名字，可以用 [`Builder`] 来创建线程，并把
//! 想要的名字传给 [`Builder::name`]。想在线程内部
//! 获取线程名，可以用 [`Thread::name`]。线程名会被用到的几个例子：
//!
//! * 如果一个有名字的线程里发生了 panic（程序报错并中止），panic 消息里会打印出线程名。
//! * 在适用的情况下，线程名会提供给操作系统（比如 `pthread_setname_np`，
//!   在类 Unix 平台上就会用到它）。
//!
//! ## <a id="stack-size"></a>栈大小
//!
//! 默认的栈大小取决于平台，而且将来可能会变。
//! 目前，在所有第 1 层（Tier-1）平台上它都是 2 MiB。
//!
//! 有两种办法可以手动指定新创建线程的栈大小：
//!
//! * 用 [`Builder`] 创建线程，并把想要的栈大小传给 [`Builder::stack_size`]。
//! * 把环境变量 `RUST_MIN_STACK` 设为一个整数，表示你想要的栈
//!   大小（单位是字节）。注意，如果设置了 [`Builder::stack_size`]，它的值会覆盖这里设的。另外要知道，
//!   程序启动之后再修改 `RUST_MIN_STACK`，可能会被忽略。
//!
//! 注意，主线程的栈大小*不*是由 Rust 决定的。
//!
//! [channels]: crate::sync::mpsc
//! [`Arc`]: crate::sync::Arc
//! [`join`]: JoinHandle::join
//! [`Result`]: crate::result::Result
//! [`Ok`]: crate::result::Result::Ok
//! [`Err`]: crate::result::Result::Err
//! [`thread::current`]: current::current
//! [`thread::Result`]: Result
//! [`unpark`]: Thread::unpark
//! [`thread::park_timeout`]: park_timeout
//! [`Cell`]: crate::cell::Cell
//! [`RefCell`]: crate::cell::RefCell
//! [`with`]: LocalKey::with
//! [`thread_local!`]: crate::thread_local

#![stable(feature = "rust1", since = "1.0.0")]
#![deny(unsafe_op_in_unsafe_fn)]
// Under `test`, `__FastLocalKeyInner` seems unused.
#![cfg_attr(test, allow(dead_code))]

use crate::any::Any;

#[macro_use]
mod local;
mod builder;
mod current;
mod functions;
mod id;
mod join_handle;
mod lifecycle;
mod scoped;
mod spawnhook;
mod thread;

pub(crate) mod main_thread;

#[cfg(all(test, not(any(target_os = "emscripten", target_os = "wasi"))))]
mod tests;

#[stable(feature = "rust1", since = "1.0.0")]
pub use builder::Builder;
#[stable(feature = "rust1", since = "1.0.0")]
pub use current::current;
#[unstable(feature = "current_thread_id", issue = "147194")]
pub use current::current_id;
pub(crate) use current::{current_or_unnamed, current_os_id, drop_current, with_current_name};
#[stable(feature = "available_parallelism", since = "1.59.0")]
pub use functions::available_parallelism;
#[stable(feature = "park_timeout", since = "1.4.0")]
pub use functions::park_timeout;
#[stable(feature = "thread_sleep", since = "1.4.0")]
pub use functions::sleep;
#[unstable(feature = "thread_sleep_until", issue = "113752")]
pub use functions::sleep_until;
#[expect(deprecated)]
#[stable(feature = "rust1", since = "1.0.0")]
pub use functions::{panicking, park, park_timeout_ms, sleep_ms, spawn, yield_now};
#[stable(feature = "thread_id", since = "1.19.0")]
pub use id::ThreadId;
#[stable(feature = "rust1", since = "1.0.0")]
pub use join_handle::JoinHandle;
pub(crate) use lifecycle::ThreadInit;
#[stable(feature = "rust1", since = "1.0.0")]
pub use local::{AccessError, LocalKey};
#[stable(feature = "scoped_threads", since = "1.63.0")]
pub use scoped::{Scope, ScopedJoinHandle, scope};
#[unstable(feature = "thread_spawn_hook", issue = "132951")]
pub use spawnhook::add_spawn_hook;
#[stable(feature = "rust1", since = "1.0.0")]
pub use thread::Thread;

// Implementation details used by the thread_local!{} macro.
#[doc(hidden)]
#[unstable(feature = "thread_local_internals", issue = "none")]
pub mod local_impl {
    pub use super::local::thread_local_process_attrs;
    pub use crate::sys::thread_local::*;
}

/// 一种专门给线程用的 [`Result`] 类型。
///
/// 表明线程是以哪种方式退出的。
///
/// `Result::Err` 变体里装着的值
/// 就是线程 panic（程序报错并中止）时带着的那个值；
/// 也就是调用 `panic!` 宏时传给它的参数。
/// 和普通的错误不同，这个值没有实现
/// [`Error`](crate::error::Error) trait。
///
/// 因此，处理线程 panic 的合理方式有两种：
///
/// 1. 用 [`std::panic::resume_unwind`] 把 panic 继续传播出去；
/// 2. 或者，如果这个线程本来就被当作一个子系统边界，
/// 用来把系统级的故障隔离在外面，
/// 那就对 `Err` 这个变体做匹配，用合适的方式处理这个 panic。
///
/// 没有发生 panic 就运行完的线程，被视为成功退出。
///
/// # <a id="examples"></a>示例
///
/// 对已经 join（等待结束）的线程的结果做匹配：
///
/// ```no_run
/// use std::{fs, thread, panic};
///
/// fn copy_in_thread() -> thread::Result<()> {
///     thread::spawn(|| {
///         fs::copy("foo.txt", "bar.txt").unwrap();
///     }).join()
/// }
///
/// fn main() {
///     match copy_in_thread() {
///         Ok(_) => println!("copy succeeded"),
///         Err(e) => panic::resume_unwind(e),
///     }
/// }
/// ```
///
/// [`Result`]: crate::result::Result
/// [`std::panic::resume_unwind`]: crate::panic::resume_unwind
#[stable(feature = "rust1", since = "1.0.0")]
#[doc(search_unbox)]
pub type Result<T> = crate::result::Result<T, Box<dyn Any + Send + 'static>>;

fn _assert_sync_and_send() {
    fn _assert_both<T: Send + Sync>() {}
    _assert_both::<JoinHandle<()>>();
    _assert_both::<Thread>();
}
