//! 自由函数（不属于任何类型的函数）。

use super::builder::Builder;
use super::current::current;
use super::join_handle::JoinHandle;
use crate::mem::forget;
use crate::num::NonZero;
use crate::sys::thread as imp;
use crate::time::{Duration, Instant};
use crate::{io, panicking};

/// 创建一个新线程，并返回它的 [`JoinHandle`]。
///
/// join 句柄提供了一个 [`join`] 方法，可以用来等待被创建出来的
/// 线程结束。如果被创建出来的线程 panic（程序报错并中止）了，[`join`] 会返回一个 [`Err`]，
/// 里面装着传给 [`panic!`] 的参数。
///
/// 如果 join 句柄被丢弃（drop），被创建出来的线程就会被隐式地*分离*。
/// 在这种情况下，就不能再 join（等待结束）这个被创建出来的线程了。
/// （程序有责任对自己创建的线程要么最终 join 它们，要么把它们分离；
/// 否则就会造成资源泄漏。）
///
/// 这个函数用 [`Builder`] 的默认参数创建线程。
/// 想指定新线程的栈大小或者名字，请用 [`Builder::spawn`]。
///
/// 从 `spawn` 的签名可以看出，
/// 传给 `spawn` 的闭包和它的返回值都受到两个约束，下面来解释一下：
///
/// - `'static` 约束的意思是，这个闭包和它的返回值
///   的生命周期必须是整个程序运行期间。这样做的原因是
///   线程可以比创建它时所在的作用域活得更久。
///
///   确实，如果这个线程（以及随之而来的它的返回值）可能比
///   调用者活得更久，我们就需要确保它们在那之后仍然有效；而由于我们
///   *无法*知道它什么时候返回，就需要让它们尽可能长时间地保持有效，
///   也就是直到程序结束，所以才有 `'static`
///   这个生命周期约束。
/// - [`Send`] 约束是因为需要把这个闭包
///   *按值*（连同所有权一起，而不是借用）从创建它的线程传给新线程。它的
///   返回值也需要从新线程传给
///   对它执行 `join` 的那个线程。
///   提醒一下，[`Send`] 标记 trait 表达的是：把它从一个线程
///   传给另一个线程是安全的。[`Sync`] 表达的是：把指向它的
///   引用从一个线程传给另一个线程是安全的。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果操作系统创建线程失败，就会 panic（程序报错并中止）；请改用 [`Builder::spawn`]，
/// 它能让你从这类错误中恢复。
///
/// # <a id="examples"></a>示例
///
/// 创建一个线程。
///
/// ```
/// use std::thread;
///
/// let handler = thread::spawn(|| {
///     // thread code
/// });
///
/// handler.join().unwrap();
/// ```
///
/// 正如模块文档里提到的，线程之间通常被设计成
/// 用 [`channels`]（通道）来通信，下面是它通常的样子。
///
/// 这个例子还展示了怎样用 `move` 来把值的所有权
/// 交给一个线程。
///
/// ```
/// use std::thread;
/// use std::sync::mpsc::channel;
///
/// let (tx, rx) = channel();
///
/// let sender = thread::spawn(move || {
///     tx.send("Hello, thread".to_owned())
///         .expect("Unable to send on channel");
/// });
///
/// let receiver = thread::spawn(move || {
///     let value = rx.recv().expect("Unable to receive from channel");
///     println!("{value}");
/// });
///
/// sender.join().expect("The sender thread has panicked");
/// receiver.join().expect("The receiver thread has panicked");
/// ```
///
/// 线程还可以通过它的 [`JoinHandle`] 返回一个值，你可以
/// 利用这一点来做异步计算（不过用 future 可能更
/// 合适）。
///
/// ```
/// use std::thread;
///
/// let computation = thread::spawn(|| {
///     // Some expensive computation.
///     42
/// });
///
/// let result = computation.join().unwrap();
/// println!("{result}");
/// ```
///
/// # <a id="notes"></a>注意
///
/// 对于“外来的”栈回退展开操作（比如 C++ 代码抛出的异常，
/// 或者用不同的运行时编译或链接的 Rust 代码里的 `panic!`），
/// 这个函数和 [`catch_unwind`] 一样只提供最低限度的保证；也就是说，如果用 `thread::spawn` 创建的线程
/// 因为这样的异常一路展开到根部，可能出现两种行为之一，
/// 而具体出现哪一种是没有规定的：
///
/// * 进程中止。
/// * 进程不中止，并且 [`join`] 会返回一个 `Result::Err`，
///   里面装着一个不透明（看不到内部实现）的类型。
///
/// [`catch_unwind`]: ../../std/panic/fn.catch_unwind.html
/// [`channels`]: crate::sync::mpsc
/// [`join`]: JoinHandle::join
/// [`Err`]: crate::result::Result::Err
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
pub fn spawn<F, T>(f: F) -> JoinHandle<T>
where
    F: FnOnce() -> T,
    F: Send + 'static,
    T: Send + 'static,
{
    Builder::new().spawn(f).expect("failed to spawn thread")
}

/// 协作式地把时间片让给操作系统的调度器。
///
/// 它会调用底层操作系统调度器的“让出”（yield）原语，表示
/// 调用线程愿意放弃它剩余的时间片，
/// 好让操作系统可以在 CPU 上调度其他线程。
///
/// 在循环里反复让出 CPU 有一个缺点：如果操作系统没有别的
/// 已就绪的线程可以在当前 CPU 上运行，那么这个线程实际上是在
/// 忙等（不停地空转等待），这会浪费 CPU 时间和电能。
///
/// 因此，在等待关心的事件时，程序员首先
/// 应该选择使用同步工具，比如 [`channel`]（通道）、
/// [`Condvar`]（条件变量）、[`Mutex`]（互斥锁）或者 [`join`]，因为这些原语是
/// 以阻塞方式实现的，会一直让出 CPU，直到
/// 关心的事件发生，这就避免了反复让出 CPU。
///
/// 所以 `yield_now` 应该很少使用，主要用在这样的情况下：
/// 因为没有别的合适办法知道
/// 关心的事件什么时候发生，所以需要反复轮询（不停地查看）。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::thread;
///
/// thread::yield_now();
/// ```
///
/// [`channel`]: crate::sync::mpsc
/// [`join`]: JoinHandle::join
/// [`Condvar`]: crate::sync::Condvar
/// [`Mutex`]: crate::sync::Mutex
#[stable(feature = "rust1", since = "1.0.0")]
pub fn yield_now() {
    imp::yield_now()
}

/// 判断当前线程是否正在 panic（程序报错并中止）。
///
/// 不管线程是因为 panic 而在进行栈回退展开（unwind），它都返回 `true`；
/// 在执行 panic 钩子时也是如此。注意，后一种情况在
/// 设置了 `panic=abort` 时仍然会发生。
///
/// 这个功能的一个常见用途是：在编写 unsafe 代码时，
/// 在调用 `drop` 时检查 `panicking`，据此把共享资源标记为“已中毒”（poison，表示它可能处于不一致的状态，不能再用）。
///
/// 在编写安全代码时通常不需要这样做，因为 [`Mutex`][Mutex]
/// 在持有锁的线程 panic 时就已经会把自己标记为毒化。
///
/// 它也可以用在多线程程序里，用来给其他线程
/// 发消息，警告说有一个线程 panic 了（比如用于
/// 监控）。
///
/// # <a id="examples"></a>示例
///
/// ```should_panic
/// use std::thread;
///
/// struct SomeStruct;
///
/// impl Drop for SomeStruct {
///     fn drop(&mut self) {
///         if thread::panicking() {
///             println!("dropped while unwinding");
///         } else {
///             println!("dropped while not unwinding");
///         }
///     }
/// }
///
/// {
///     print!("a: ");
///     let a = SomeStruct;
/// }
///
/// {
///     print!("b: ");
///     let b = SomeStruct;
///     panic!()
/// }
/// ```
///
/// [Mutex]: crate::sync::Mutex
#[inline]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
pub fn panicking() -> bool {
    panicking::panicking()
}

/// 用的是 [`sleep`]。
///
/// 让当前线程至少睡眠指定的时间。
///
/// 线程可能睡得比指定的时长更久，这是由于调度
/// 方面的细节或者平台相关的功能。它绝不会睡得更少。
///
/// 这个函数是阻塞的（会停下来等待），不应该在 `async` 函数里使用。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 在 Unix 平台上，底层的系统调用可能被
/// 虚假唤醒或者信号处理函数打断。为了确保睡眠的时间
/// 至少达到指定的时长，这个函数可能会多次
/// 调用那个系统调用。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::thread;
///
/// // Let's sleep for 2 seconds:
/// thread::sleep_ms(2000);
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.6.0", note = "replaced by `std::thread::sleep`")]
pub fn sleep_ms(ms: u32) {
    sleep(Duration::from_millis(ms as u64))
}

/// 让当前线程至少睡眠指定的时间。
///
/// 由于调度
/// 方面的细节或者平台相关的功能，线程可能睡得比指定的时长更久。它绝不会睡得更少。
///
/// 这个函数是阻塞的（会停下来等待），不应该在 `async` 函数里使用。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 在 Unix 平台上，底层的系统调用可能被
/// 虚假唤醒或者信号处理函数打断。为了确保睡眠的时间
/// 至少达到指定的时长，这个函数可能会多次
/// 调用那个系统调用。
/// 不支持纳秒精度睡眠的平台，会
/// 把 `dur` 向上取整到它们能够睡眠的最接近的时间粒度。
///
/// 目前，在 Unix 平台上指定零时长会立即返回，
/// 不会调用底层的 [`nanosleep`] 系统调用；而在 Windows
/// 平台上，底层的 [`Sleep`] 系统调用总是会被调用。
/// 如果你的意图是让出当前的时间片（把 CPU 让给别人先用一会儿），可以改用
/// [`yield_now`]。
///
/// [`nanosleep`]: https://linux.die.net/man/2/nanosleep
/// [`Sleep`]: https://docs.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-sleep
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::{thread, time};
///
/// let ten_millis = time::Duration::from_millis(10);
/// let now = time::Instant::now();
///
/// thread::sleep(ten_millis);
///
/// assert!(now.elapsed() >= ten_millis);
/// ```
#[stable(feature = "thread_sleep", since = "1.4.0")]
pub fn sleep(dur: Duration) {
    imp::sleep(dur)
}

/// 让当前线程一直睡到指定的截止时刻过去为止。
///
/// 如果调用这个函数时截止时刻已经过去了，它会
/// 立即返回。注意，过了指定的截止时刻之后，线程可能还在睡，这是由于调度
/// 方面的细节或者平台相关的
/// 功能。它永远不会在那之前唤醒。
///
/// 这个函数是阻塞的（会停下来等待），不应该在 `async` 函数里使用。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 在大多数情况下，这个函数会调用一个操作系统特有的函数。在
/// 不支持这种函数的地方，会改用 [`sleep`]。这些平台在
/// 下面的表格里被称为“其他”。
///
/// # <a id="underlying-system-calls"></a>底层使用的系统调用
///
/// [目前][currently]使用的是下面这些系统调用：
///
/// |  平台 |               系统调用                                            |
/// |-----------|----------------------------------------------------------------------|
/// | Linux     | [`clock_nanosleep`]（单调时钟）                                |
/// | 除 OpenBSD 以外的 BSD | [`clock_nanosleep`]（单调时钟）                       |
/// | Android   | [`clock_nanosleep`]（单调时钟）                                |
/// | Solaris   | [`clock_nanosleep`]（单调时钟）                                |
/// | Illumos   | [`clock_nanosleep`]（单调时钟）                                |
/// | Dragonfly | [`clock_nanosleep`]（单调时钟）                                |
/// | Hurd      | [`clock_nanosleep`]（单调时钟）                                |
/// | Vxworks   | [`clock_nanosleep`]（单调时钟）                                |
/// | Apple     | `mach_wait_until`                                                    |
/// | Fuchsia   | [`zx_nanosleep`]                                                     |
/// | 其他     | `sleep_until` 使用 [`sleep`]，自己不发起系统调用     |
///
/// [currently]: crate::io#platform-specific-behavior
/// [`clock_nanosleep`]: https://linux.die.net/man/3/clock_nanosleep
/// [`zx_nanosleep`]: https://fuchsia.dev/reference/syscalls/nanosleep
///
/// **免责声明：**这些系统调用（程序请操作系统做事的请求）将来可能会发生变化。
///
/// # <a id="examples"></a>示例
///
/// 一个简单的游戏循环，把游戏限制为每秒 60 帧。
///
/// ```no_run
/// #![feature(thread_sleep_until)]
/// # use std::time::{Duration, Instant};
/// # use std::thread;
/// #
/// # fn update() {}
/// # fn render() {}
/// #
/// let max_fps = 60.0;
/// let frame_time = Duration::from_secs_f32(1.0/max_fps);
/// let mut next_frame = Instant::now();
/// loop {
///     thread::sleep_until(next_frame);
///     next_frame += frame_time;
///     update();
///     render();
/// }
/// ```
///
/// 一个调用不能太频繁的慢速接口，而且它要好几
/// 次尝试才会成功。使用 `sleep_until` 的话，这个
/// 接口调用所花的时间就不会影响我们什么时候重试、什么时候放弃。
///
/// ```no_run
/// #![feature(thread_sleep_until)]
/// # use std::time::{Duration, Instant};
/// # use std::thread;
/// #
/// # enum Status {
/// #     Ready(usize),
/// #     Waiting,
/// # }
/// # fn slow_web_api_call() -> Status { Status::Ready(42) }
/// #
/// # const MAX_DURATION: Duration = Duration::from_secs(10);
/// #
/// # fn try_api_call() -> Result<usize, ()> {
/// let deadline = Instant::now() + MAX_DURATION;
/// let delay = Duration::from_millis(250);
/// let mut next_attempt = Instant::now();
/// loop {
///     if Instant::now() > deadline {
///         break Err(());
///     }
///     if let Status::Ready(data) = slow_web_api_call() {
///         break Ok(data);
///     }
///
///     next_attempt = deadline.min(next_attempt + delay);
///     thread::sleep_until(next_attempt);
/// }
/// # }
/// # let _data = try_api_call();
/// ```
#[unstable(feature = "thread_sleep_until", issue = "113752")]
pub fn sleep_until(deadline: Instant) {
    imp::sleep_until(deadline)
}

/// 用来确保 `park` 和 `park_timeout` 不会进行栈展开（unwind），因为如果处理不当，这可能
/// 导致未定义行为（背景见 #102398）。
struct PanicGuard;

impl Drop for PanicGuard {
    fn drop(&mut self) {
        rtabort!("an irrecoverable error occurred while synchronizing threads")
    }
}

/// 阻塞（停下来等待），除非或者直到当前线程的令牌变为可用。
///
/// 调用 `park` 并不保证线程会一直停在那里，
/// 调用者应该对这种可能性有所准备。不过，
/// 可以保证这个函数不会 panic（程序报错并中止）（如果实现遇到了某些罕见的错误，它可能会
/// 让进程中止）。
///
/// # <a id="park-and-unpark"></a>`park` 和 `unpark`
///
/// 每个线程都自带一些基础的底层阻塞支持（让线程停下来等待），通过
/// [`thread::park`][`park`] 函数和 [`thread::Thread::unpark`][`unpark`]
/// 方法来使用。[`park`] 会阻塞当前线程，之后可以在
/// 另一个线程里对被阻塞线程的句柄调用 [`unpark`] 方法，
/// 让它恢复运行。
///
/// 从概念上讲，每个 [`Thread`] 句柄都关联着一个令牌，一开始
/// 这个令牌是不存在的：
///
/// * [`thread::park`][`park`] 函数会阻塞当前线程，除非或者
///   直到它的线程句柄的令牌变为可用，到那时它会
///   以原子操作消耗掉这个令牌。它也可能*虚假地*返回，
///   而不消耗令牌。[`thread::park_timeout`] 做的是同样的事，但允许
///   指定线程被阻塞的最长时间。
///
/// * [`Thread`] 上的 [`unpark`] 方法会以原子操作让令牌变为可用，
///   如果它本来还不可用。因为线程即使当前没有停在那里，也可以持有令牌，
///   所以先调用 [`unpark`] 再调用 [`park`]，第二次调用会立即返回。
///   不过要注意，想依赖这个保证，你需要确保你的 `unpark` 发生在
///   其他数据结构可能执行的所有 `park` 之后！
///
/// 这个接口的典型用法是：先拿到一个指向当前线程的句柄，把它放进某个
/// 共享的数据结构里，让其他线程能找到它，然后在循环里反复 `park`。当某个
/// 期望的条件成立时，另一个线程对这个句柄调用 [`unpark`]。上面最后一条要点
/// 保证：即使 `unpark` 发生在这个线程还没完成 `park` 之前，它
/// 也会被正确地唤醒。
///
/// 注意，通过共享数据结构进行的协调非常关键：如果你 `unpark` 一个线程，
/// 却没有先确认它马上就要在你的代码里执行 `park`，那么这次 `unpark` 可能
/// 被同一个线程里*另一个* `park` 消耗掉，从而导致死锁。这也意味着，
/// 在为 park 做好准备和调用 `park` 之间，你不能调用未知的代码；例如，
/// 如果你调用 `println!`，它自己可能就会调用 `park`，从而消耗掉你的 `unpark`，造成
/// 死锁。
///
/// 这样设计有两个原因：
///
/// * 构建新的同步原语时，不需要再分配互斥锁和条件变量；
///   线程本身已经提供了基本的
///   阻塞和发信号的能力。
///
/// * 在许多平台上它都能实现得非常高效。
///
/// # <a id="memory-ordering"></a>内存顺序
///
/// 对 `unpark` 的调用*与*对 `park` 的调用*同步*（synchronize-with），意思是说，
/// 在调用 `unpark` 之前执行的内存操作，对于
/// 消费掉令牌并从 `park` 返回的那个线程来说是可见的。注意，针对某个线程的所有 `park` 和 `unpark`
/// 操作构成一个全序，并且*所有*之前的 `unpark` 操作
/// 都与 `park` 同步（synchronize-with）。
///
/// 用原子操作的顺序术语来说，`unpark` 执行的是一次 `Release` 操作，而 `park`
/// 执行的是与之对应的 `Acquire` 操作。对同一个线程的 `unpark` 调用
/// 构成一个[释放序列][release sequence]。
///
/// 注意，线程被解除阻塞并不说明有人调用过 `unpark`，因为
/// 唤醒也可能是虚假的。举个例子，一个有效但效率低下的
/// 实现可以让 `park` 和 `unpark` 立刻返回、什么都不做，
/// 这样*所有*唤醒都会是虚假唤醒（spurious，也就是没有真正的原因就被叫醒）。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::thread;
/// use std::sync::atomic::{Ordering, AtomicBool};
/// use std::time::Duration;
///
/// static QUEUED: AtomicBool = AtomicBool::new(false);
/// static FLAG: AtomicBool = AtomicBool::new(false);
///
/// let parked_thread = thread::spawn(move || {
///     println!("Thread spawned");
///     // Signal that we are going to `park`. Between this store and our `park`, there may
///     // be no other `park`, or else that `park` could consume our `unpark` token!
///     QUEUED.store(true, Ordering::Release);
///     // We want to wait until the flag is set. We *could* just spin, but using
///     // park/unpark is more efficient.
///     while !FLAG.load(Ordering::Acquire) {
///         // We can *not* use `println!` here since that could use thread parking internally.
///         thread::park();
///         // We *could* get here spuriously, i.e., way before the 10ms below are over!
///         // But that is no problem, we are in a loop until the flag is set anyway.
///     }
///     println!("Flag received");
/// });
///
/// // Let some time pass for the thread to be spawned.
/// thread::sleep(Duration::from_millis(10));
///
/// // Ensure the thread is about to park.
/// // This is crucial! It guarantees that the `unpark` below is not consumed
/// // by some other code in the parked thread (e.g. inside `println!`).
/// while !QUEUED.load(Ordering::Acquire) {
///     // Spinning is of course inefficient; in practice, this would more likely be
///     // a dequeue where we have no work to do if there's nobody queued.
///     std::hint::spin_loop();
/// }
///
/// // Set the flag, and let the thread wake up.
/// // There is no race condition here: if `unpark`
/// // happens first, `park` will return immediately.
/// // There is also no other `park` that could consume this token,
/// // since we waited until the other thread got queued.
/// // Hence there is no risk of a deadlock.
/// FLAG.store(true, Ordering::Release);
/// println!("Unpark the thread");
/// parked_thread.thread().unpark();
///
/// parked_thread.join().unwrap();
/// ```
///
/// [`Thread`]: super::Thread
/// [`unpark`]: super::Thread::unpark
/// [`thread::park_timeout`]: park_timeout
/// [release sequence]: https://en.cppreference.com/w/cpp/atomic/memory_order#Release_sequence
#[stable(feature = "rust1", since = "1.0.0")]
pub fn park() {
    let guard = PanicGuard;
    // SAFETY: park_timeout is called on the parker owned by this thread.
    unsafe {
        current().park();
    }
    // No panic occurred, do not abort.
    forget(guard);
}

/// 用的是 [`park_timeout`]。
///
/// 阻塞（停下来等待），除非或者直到当前线程的令牌变为可用，或者
/// 指定的时长已经过去（可能会被虚假唤醒，也就是没有真正的原因就被叫醒）。
///
/// 这个函数的语义和 [`park`] 等价，区别只在于
/// 线程被阻塞的时长大致不会超过 `dur`。这个
/// 方法不应该用于精确计时，因为一些异常情况（比如
/// 被抢占，也就是被操作系统暂停、让别的程序先运行，或者平台之间的差异）可能让
/// 等待的最长时间不精确等于 `ms`。
///
/// 更多细节请看 [park 的文档][`park`]。
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.6.0", note = "replaced by `std::thread::park_timeout`")]
pub fn park_timeout_ms(ms: u32) {
    park_timeout(Duration::from_millis(ms as u64))
}

/// 阻塞（停下来等待），除非或者直到当前线程的令牌变为可用，或者
/// 指定的时长已经过去（可能会被虚假唤醒，也就是没有真正的原因就被叫醒）。
///
/// 这个函数的语义和 [`park`][park] 等价，区别只在于
/// 线程被阻塞的时长大致不会超过 `dur`。这个
/// 方法不应该用于精确计时，因为一些异常情况（比如
/// 被抢占，也就是被操作系统暂停、让别的程序先运行，或者平台之间的差异）可能让
/// 等待的最长时间不精确等于 `dur`。
///
/// 更多细节请看 [park 的文档][park]。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 在不支持纳秒精度睡眠的平台上，睡眠时长会被
/// 向上取整：`dur` 会变成它们能够睡眠的最接近的时间粒度。
///
/// # <a id="examples"></a>示例
///
/// 等待超时时间完全过去：
///
/// ```rust,no_run
/// use std::thread::park_timeout;
/// use std::time::{Instant, Duration};
///
/// let timeout = Duration::from_secs(2);
/// let beginning_park = Instant::now();
///
/// let mut timeout_remaining = timeout;
/// loop {
///     park_timeout(timeout_remaining);
///     let elapsed = beginning_park.elapsed();
///     if elapsed >= timeout {
///         break;
///     }
///     println!("restarting park_timeout after {elapsed:?}");
///     timeout_remaining = timeout - elapsed;
/// }
/// ```
#[stable(feature = "park_timeout", since = "1.4.0")]
pub fn park_timeout(dur: Duration) {
    let guard = PanicGuard;
    // SAFETY: park_timeout is called on a handle owned by this thread.
    unsafe {
        current().park_timeout(dur);
    }
    // No panic occurred, do not abort.
    forget(guard);
}

/// 返回一个估计值，表示程序应该使用的默认并行度。
///
/// 并行度是一种资源。一台给定的机器提供了一定数量的
/// 并行度，也就是它同时能执行的计算数量的一个上限。
/// 这个数字通常对应于电脑拥有的 CPU 数量，
/// 但在各种情况下也可能和它不一样。
///
/// 像虚拟机或者容器编排器这样的宿主环境，可能想要
/// 限制提供给其中程序的并行度。这样做通常是为了
/// 控制（无意间）大量消耗资源的程序
/// 对同一台机器上其他程序可能造成的影响。
///
/// # <a id="limitations"></a>限制
///
/// 这个接口的目的是提供一种简单、可移植的方式来查询
/// 程序应该使用的默认并行度。除其他事项外，它
/// 不提供关于 NUMA 区域的信息，不考虑
/// （协）处理器能力的差异或者当前的系统负载，
/// 也不会为了更准确地
/// 查询可用并行度而修改程序的全局状态。
///
/// 如果同时有固定的稳态限制和突发限制，就会使用稳态
/// 容量，以保证延迟更可预测。
///
/// 资源限制可以在程序运行期间被改变，因此这个值
/// 不会被缓存，而是每次调用这个函数时都重新计算。不应该在
/// 热点代码（被频繁执行的代码）里调用它。
///
/// 这个函数返回的值应该被看作是对任意时刻实际可用并行度的一个
/// 简化的近似值。想更详细或更精确地了解程序可用的
/// 并行度，你可能还想使用
/// 各平台特有的接口。下面这些和平台有关的局限，目前
/// 都适用于
/// `available_parallelism`：
///
/// 在 Windows 上：
/// - 在逻辑 CPU 多于 64 个的系统上，它可能把可用的并行度算少，
///   因为它只报告某一个
///   处理器组里的逻辑 CPU。在 Windows 11 和 Windows Server 2022 之前，进程默认
///   被限制在单个处理器组内，所以这个数量反映的是进程
///   不显式选择加入其他处理器组时能用的 CPU。从 Windows
///   11 和 Windows Server 2022 开始，进程及其线程的亲和性（允许在哪些 CPU 上运行的设置）默认
///   覆盖所有处理器组，所以在逻辑 CPU 多于 64 个的系统上，
///   它报告的 CPU 数量可能比程序实际能用的要少。
/// - 在受进程级亲和性掩码（规定进程只能用哪些 CPU）或者作业对象（job object）限制的系统上，
///   它可能把可用的并行度算多。
///
/// 在 Linux 上：
/// - 当并行度受到进程级亲和性掩码或者 cgroup 配额的限制，
///   而又无法查询 `sched_getaffinity()` 或者 cgroup 文件系统时（比如因为沙箱限制），
///   它可能把可用的并行度算多。
/// - 如果当前线程的亲和性掩码没有反映出进程的 cpuset（进程可用的 CPU 集合），
///   比如因为线程被钉在（固定在）某些 CPU 上，它可能把并行度算少。
/// - 如果进程处于某个 cgroup v1 的 cpu 控制器之下，这个函数可能需要
///   扫描挂载点来找到对应的 cgroup v1 控制器，
///   在挂载点数量很多的系统上，这可能要花一些时间。
///   （这对 cgroup v2 不适用，对不在任何
///   cgroup 里的进程也不适用。）
/// - 它不会尝试把 `ulimit` 考虑进去。如果对线程数量设置了上限，
///   `available_parallelism` 无法知道一个 Rust 程序应该占用这个上限中的多少，
///   也无法以一种可靠且没有竞争的方式知道这个上限已经被占用了多少。
///
/// 在所有目标平台上：
/// - 在设有 CPU 用量限制的虚拟机里运行时，
/// 它可能把可用的并行度算多（比如宿主机超卖，分配出去的资源超过了实际拥有的）。
///
/// # <a id="errors"></a>错误
///
/// 在下面这些情况下，这个函数会返回错误（但不限于这些
/// 情况）：
///
/// - 如果目标平台的并行度（能同时跑多少个任务）是未知的。
/// - 如果程序没有权限查询分配给它的并行度
///   是多少。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::thread;
///
/// if let Ok(count) = thread::available_parallelism() {
///   assert!(count.get() >= 1_usize);
/// }
/// ```
#[doc(alias = "available_concurrency")] // Alias for a previous name we gave this API on unstable.
#[doc(alias = "hardware_concurrency")] // Alias for C++ `std::thread::hardware_concurrency`.
#[doc(alias = "num_cpus")] // Alias for a popular ecosystem crate which provides similar functionality.
#[stable(feature = "available_parallelism", since = "1.59.0")]
pub fn available_parallelism() -> io::Result<NonZero<usize>> {
    imp::available_parallelism()
}
