//! 一种单生产者、单消费者的（oneshot，一次性）通道。
//!
//! 这是一个实验性的模块，所以 API 很可能会变化。

use crate::sync::mpmc;
use crate::sync::mpsc::{RecvError, SendError};
use crate::time::{Duration, Instant};
use crate::{error, fmt};

/// 创建一个新的 oneshot 通道，返回发送端和接收端这两半。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(oneshot_channel)]
/// use std::sync::oneshot;
/// use std::thread;
///
/// let (sender, receiver) = oneshot::channel();
///
/// // Spawn off an expensive computation.
/// thread::spawn(move || {
/// #   fn expensive_computation() -> i32 { 42 }
///     sender.send(expensive_computation()).unwrap();
///     // `sender` is consumed by `send`, so we cannot use it anymore.
/// });
///
/// # fn do_other_work() -> i32 { 42 }
/// do_other_work();
///
/// // Let's see what that answer was...
/// println!("{:?}", receiver.recv().unwrap());
/// // `receiver` is consumed by `recv`, so we cannot use it anymore.
/// ```
#[must_use]
#[unstable(feature = "oneshot_channel", issue = "143674")]
pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
    // Using a `sync_channel` with capacity 1 means that the internal implementation will use the
    // `Array`-flavored channel implementation.
    let (sender, receiver) = mpmc::sync_channel(1);
    (Sender { inner: sender }, Receiver { inner: receiver })
}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Sender
////////////////////////////////////////////////////////////////////////////////////////////////////

/// oneshot 通道的发送端那一半。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(oneshot_channel)]
/// use std::sync::oneshot;
/// use std::thread;
///
/// let (sender, receiver) = oneshot::channel();
///
/// thread::spawn(move || {
///     sender.send("Hello from thread!").unwrap();
/// });
///
/// assert_eq!(receiver.recv().unwrap(), "Hello from thread!");
/// ```
///
/// 如果 `Sender` 要发送的类型不是 `Send`，它就不能在线程之间发送。
///
/// ```compile_fail
/// #![feature(oneshot_channel)]
/// use std::sync::oneshot;
/// use std::thread;
/// use std::ptr;
///
/// let (sender, receiver) = oneshot::channel();
///
/// struct NotSend(*mut ());
/// thread::spawn(move || {
///     sender.send(NotSend(ptr::null_mut()));
/// });
///
/// let reply = receiver.try_recv().unwrap();
/// ```
#[unstable(feature = "oneshot_channel", issue = "143674")]
pub struct Sender<T> {
    /// `oneshot` 通道只是对 `mpmc` 通道的一层封装。
    inner: mpmc::Sender<T>,
}

// SAFETY: Sending a value requires ownership of the sender. Shared references only inspect
// channel state, so they cannot send a value of a non-`Send` type from another thread.
#[unstable(feature = "oneshot_channel", issue = "143674")]
unsafe impl<T> Sync for Sender<T> {}

impl<T> Sender<T> {
    /// 尝试通过这个通道发送一个值。只有在对应的
    /// [`Receiver<T>`] 已经被丢弃时才可能失败。
    ///
    /// 这个方法是非阻塞的（无等待，wait-free）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(oneshot_channel)]
    /// use std::sync::oneshot;
    /// use std::thread;
    ///
    /// let (tx, rx) = oneshot::channel();
    ///
    /// thread::spawn(move || {
    ///     // Perform some computation.
    ///     let result = 2 + 2;
    ///     tx.send(result).unwrap();
    /// });
    ///
    /// assert_eq!(rx.recv().unwrap(), 4);
    /// ```
    #[unstable(feature = "oneshot_channel", issue = "143674")]
    pub fn send(self, t: T) -> Result<(), SendError<T>> {
        self.inner.send(t)
    }

    /// 如果对应的 [`Receiver`] 已经被丢弃，就返回 `true`。
    ///
    /// 如果这个方法返回 `true`，那么 [`send`](Self::send) 保证会返回一个错误。
    ///
    /// 在接收那一侧，[`Receiver::is_ready`] 检查是否有一个可用的值，
    /// 而不消耗接收端。
    ///
    /// 返回值是 `false` 并不保证之后调用 [`send`](Self::send) 会
    /// 成功。接收端可能在这个方法返回之后立刻被丢弃。
    #[unstable(feature = "oneshot_channel", issue = "143674")]
    pub fn is_closed(&self) -> bool {
        self.inner.is_disconnected()
    }
}

#[unstable(feature = "oneshot_channel", issue = "143674")]
impl<T> fmt::Debug for Sender<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sender").finish_non_exhaustive()
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Receiver
////////////////////////////////////////////////////////////////////////////////////////////////////

/// oneshot 通道的接收端那一半。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(oneshot_channel)]
/// use std::sync::oneshot;
/// use std::thread;
/// use std::time::Duration;
///
/// let (sender, receiver) = oneshot::channel();
///
/// thread::spawn(move || {
///     thread::sleep(Duration::from_millis(100));
///     sender.send("Hello after delay!").unwrap();
/// });
///
/// println!("Waiting for message...");
/// println!("{}", receiver.recv().unwrap());
/// ```
///
/// 如果 `Receiver` 要接收的类型不是 `Send`，它就不能在线程之间发送。
///
/// ```compile_fail
/// # #![feature(oneshot_channel)]
/// # use std::sync::oneshot;
/// # use std::thread;
/// # use std::ptr;
/// #
/// let (sender, receiver) = oneshot::channel();
///
/// struct NotSend(*mut ());
/// sender.send(NotSend(ptr::null_mut()));
///
/// thread::spawn(move || {
///     let reply = receiver.try_recv().unwrap();
/// });
/// ```
#[unstable(feature = "oneshot_channel", issue = "143674")]
pub struct Receiver<T> {
    /// `oneshot` 通道只是对 `mpmc` 通道的一层封装。
    inner: mpmc::Receiver<T>,
}

// SAFETY: Receiving a value requires ownership of the receiver. Shared references only inspect
// channel state, so they cannot access a value of a non-`Send` type from another thread.
#[unstable(feature = "oneshot_channel", issue = "143674")]
unsafe impl<T> Sync for Receiver<T> {}

impl<T> Receiver<T> {
    /// 从发送端接收那个值，在此过程中阻塞（停下来等待）调用它的线程，直到拿到为止。
    ///
    /// 只有在对应的 [`Sender<T>`] 已经被丢弃时才可能失败。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(oneshot_channel)]
    /// use std::sync::oneshot;
    /// use std::thread;
    /// use std::time::Duration;
    ///
    /// let (tx, rx) = oneshot::channel();
    ///
    /// thread::spawn(move || {
    ///     thread::sleep(Duration::from_millis(500));
    ///     tx.send("Done!").unwrap();
    /// });
    ///
    /// // This will block until the message arrives.
    /// println!("{}", rx.recv().unwrap());
    /// ```
    #[unstable(feature = "oneshot_channel", issue = "143674")]
    pub fn recv(self) -> Result<T, RecvError> {
        self.inner.recv()
    }

    // Fallible methods.

    /// 如果发送端已经通过通道发送了一个值，就返回 `Ok(true)`。
    ///
    /// 如果还没有发送任何值，就返回 `Ok(false)`，前提是对应的 [`Sender<T>`] 仍然
    /// 存在（还没有被丢弃）。
    ///
    /// 如果对应的 [`Sender<T>`] 在任何值发送之前就被丢弃了，那么返回的是一个 [`RecvError`]，
    /// 也就是说，此时什么都没有发送过。
    ///
    /// 如果这个方法返回 `Ok(true)`，那么任何 `recv` 方法都保证会
    /// 成功地返回那个值，而且不会阻塞（停下来等待）。
    ///
    /// # <a id="warnings"></a>警告
    ///
    /// 返回值是 `Ok(false)` 并不保证之后的接收操作会阻塞（停下来等待）。
    /// 发送端可能在这个方法返回之后立刻发送一个值，或者被丢弃。
    ///
    /// 只是为了等待一个值而在循环里反复轮询这个方法，会浪费 CPU 时间。请改用
    /// [`recv`](Self::recv) 或 [`recv_timeout`](Self::recv_timeout)。
    #[unstable(feature = "oneshot_channel", issue = "143674")]
    pub fn is_ready(&self) -> Result<bool, RecvError> {
        // Sending consumes and drops the sender after writing the value, so the channel is ready
        // only when it is both disconnected and nonempty.
        if !self.inner.is_disconnected() {
            return Ok(false);
        }

        if self.inner.is_empty() { Err(RecvError) } else { Ok(true) }
    }

    /// 尝试返回这个接收端上待处理的一个值，不阻塞（停下来等待）。
    ///
    /// 要在不消耗接收端的情况下检查是否有一个可用的值，请使用
    /// [`is_ready`](Self::is_ready)。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(oneshot_channel)]
    /// use std::sync::oneshot;
    /// use std::thread;
    /// use std::time::Duration;
    ///
    /// let (sender, mut receiver) = oneshot::channel();
    ///
    /// thread::spawn(move || {
    ///     thread::sleep(Duration::from_millis(100));
    ///     sender.send(42).unwrap();
    /// });
    ///
    /// // Keep trying until we get the message, doing other work in the process.
    /// loop {
    ///     match receiver.try_recv() {
    ///         Ok(value) => {
    ///             assert_eq!(value, 42);
    ///             break;
    ///         }
    ///         Err(oneshot::TryRecvError::Empty(rx)) => {
    ///             // Retake ownership of the receiver.
    ///             receiver = rx;
    /// #           fn do_other_work() { thread::sleep(Duration::from_millis(25)); }
    ///             do_other_work();
    ///         }
    ///         Err(oneshot::TryRecvError::Disconnected) => panic!("Sender disconnected"),
    ///     }
    /// }
    /// ```
    #[unstable(feature = "oneshot_channel", issue = "143674")]
    pub fn try_recv(self) -> Result<T, TryRecvError<T>> {
        self.inner.try_recv().map_err(|err| match err {
            mpmc::TryRecvError::Empty => TryRecvError::Empty(self),
            mpmc::TryRecvError::Disconnected => TryRecvError::Disconnected,
        })
    }

    /// 尝试在这个接收端上等待一个值，如果对应的
    /// [`Sender`] 那一半已经被丢弃，或者等待的时间超过了 `timeout`，就返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(oneshot_channel)]
    /// use std::sync::oneshot;
    /// use std::thread;
    /// use std::time::Duration;
    ///
    /// let (sender, receiver) = oneshot::channel();
    ///
    /// thread::spawn(move || {
    ///     thread::sleep(Duration::from_millis(500));
    ///     sender.send("Success!").unwrap();
    /// });
    ///
    /// // Wait up to 1 second for the message
    /// match receiver.recv_timeout(Duration::from_secs(1)) {
    ///     Ok(msg) => println!("Received: {}", msg),
    ///     Err(oneshot::RecvTimeoutError::Timeout(_)) => println!("Timed out!"),
    ///     Err(oneshot::RecvTimeoutError::Disconnected) => println!("Sender dropped!"),
    /// }
    /// ```
    #[unstable(feature = "oneshot_channel", issue = "143674")]
    pub fn recv_timeout(self, timeout: Duration) -> Result<T, RecvTimeoutError<T>> {
        self.inner.recv_timeout(timeout).map_err(|err| match err {
            mpmc::RecvTimeoutError::Timeout => RecvTimeoutError::Timeout(self),
            mpmc::RecvTimeoutError::Disconnected => RecvTimeoutError::Disconnected,
        })
    }

    /// 尝试在这个接收端上等待一个值，如果对应的
    /// [`Sender`] 那一半已经被丢弃，或者到达了 `deadline`，就返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(oneshot_channel)]
    /// use std::sync::oneshot;
    /// use std::thread;
    /// use std::time::{Duration, Instant};
    ///
    /// let (sender, receiver) = oneshot::channel();
    ///
    /// thread::spawn(move || {
    ///     thread::sleep(Duration::from_millis(100));
    ///     sender.send("Just in time!").unwrap();
    /// });
    ///
    /// let deadline = Instant::now() + Duration::from_millis(500);
    /// match receiver.recv_deadline(deadline) {
    ///     Ok(msg) => println!("Received: {}", msg),
    ///     Err(oneshot::RecvTimeoutError::Timeout(_)) => println!("Missed deadline!"),
    ///     Err(oneshot::RecvTimeoutError::Disconnected) => println!("Sender dropped!"),
    /// }
    /// ```
    #[unstable(feature = "oneshot_channel", issue = "143674")]
    pub fn recv_deadline(self, deadline: Instant) -> Result<T, RecvTimeoutError<T>> {
        self.inner.recv_deadline(deadline).map_err(|err| match err {
            mpmc::RecvTimeoutError::Timeout => RecvTimeoutError::Timeout(self),
            mpmc::RecvTimeoutError::Disconnected => RecvTimeoutError::Disconnected,
        })
    }
}

#[unstable(feature = "oneshot_channel", issue = "143674")]
impl<T> fmt::Debug for Receiver<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Receiver").finish_non_exhaustive()
    }
}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Receiver Errors
////////////////////////////////////////////////////////////////////////////////////////////////////

/// 由 [`try_recv`](Receiver::try_recv) 方法返回的一种错误。
///
/// 关于怎样使用这个错误，更多信息请参阅 [`try_recv`] 的文档。
///
/// [`try_recv`]: Receiver::try_recv
#[unstable(feature = "oneshot_channel", issue = "143674")]
pub enum TryRecvError<T> {
    /// [`Sender`] 还没有发送消息，但以后可能会发送（因为它还没有
    /// 断开）。这个变体包含 [`Receiver`]，它是 [`try_recv`](Receiver::try_recv)
    /// 取得了所有权的那个接收端。
    Empty(Receiver<T>),
    /// 这个通道对应的 [`Sender`] 那一半已经断开了，
    /// 以后不会再有任何数据通过这个通道发送过来。
    Disconnected,
}

/// 由 [`recv_timeout`](Receiver::recv_timeout) 或
/// [`recv_deadline`](Receiver::recv_deadline) 方法。
///
/// # <a id="examples"></a>示例
///
/// 这个错误的用法和 [`TryRecvError`] 类似。
///
/// ```
/// #![feature(oneshot_channel)]
/// use std::sync::oneshot::{self, RecvTimeoutError};
/// use std::thread;
/// use std::time::Duration;
///
/// let (sender, receiver) = oneshot::channel();
///
/// let send_failure = thread::spawn(move || {
///     // Simulate a long computation that takes longer than our timeout.
///     thread::sleep(Duration::from_millis(250));
///
///     // This will likely fail to send because we drop the receiver in the main thread.
///     sender.send("Goodbye!".to_string()).unwrap();
/// });
///
/// // Try to receive the message with a short timeout.
/// match receiver.recv_timeout(Duration::from_millis(10)) {
///     Ok(msg) => println!("Received: {}", msg),
///     Err(RecvTimeoutError::Timeout(rx)) => {
///         println!("Timed out waiting for message!");
///
///         // Note that you can reuse the receiver without dropping it.
///         drop(rx);
///     },
///     Err(RecvTimeoutError::Disconnected) => println!("Sender dropped!"),
/// }
///
/// send_failure.join().unwrap_err();
/// ```
#[unstable(feature = "oneshot_channel", issue = "143674")]
pub enum RecvTimeoutError<T> {
    /// [`Sender`] 还没有发送消息，但以后可能会发送（因为它还没有
    /// 断开）。这个变体包含 [`Receiver`]，它是
    /// 由 [`recv_timeout`](Receiver::recv_timeout) 或 [`recv_deadline`](Receiver::recv_deadline) 取得
    /// 了所有权的那个接收端。
    Timeout(Receiver<T>),
    /// 这个通道对应的 [`Sender`] 那一半已经断开了，
    /// 以后不会再有任何数据通过这个通道发送过来。
    Disconnected,
}

#[unstable(feature = "oneshot_channel", issue = "143674")]
impl<T> fmt::Debug for TryRecvError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TryRecvError").finish_non_exhaustive()
    }
}

#[unstable(feature = "oneshot_channel", issue = "143674")]
impl<T> fmt::Display for TryRecvError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            TryRecvError::Empty(..) => "receiving on an empty oneshot channel".fmt(f),
            TryRecvError::Disconnected => "receiving on a closed oneshot channel".fmt(f),
        }
    }
}

#[unstable(feature = "oneshot_channel", issue = "143674")]
impl<T> error::Error for TryRecvError<T> {}

#[unstable(feature = "oneshot_channel", issue = "143674")]
impl<T> From<RecvError> for TryRecvError<T> {
    /// 把一个 `RecvError` 转换成 `TryRecvError`。
    ///
    /// 这个转换总是返回 `TryRecvError::Disconnected`。
    ///
    /// 不会在堆上分配任何数据。
    fn from(err: RecvError) -> TryRecvError<T> {
        match err {
            RecvError => TryRecvError::Disconnected,
        }
    }
}

#[unstable(feature = "oneshot_channel", issue = "143674")]
impl<T> fmt::Debug for RecvTimeoutError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("RecvTimeoutError").finish_non_exhaustive()
    }
}

#[unstable(feature = "oneshot_channel", issue = "143674")]
impl<T> fmt::Display for RecvTimeoutError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            RecvTimeoutError::Timeout(..) => "timed out waiting on oneshot channel".fmt(f),
            RecvTimeoutError::Disconnected => "receiving on a closed oneshot channel".fmt(f),
        }
    }
}

#[unstable(feature = "oneshot_channel", issue = "143674")]
impl<T> error::Error for RecvTimeoutError<T> {}

#[unstable(feature = "oneshot_channel", issue = "143674")]
impl<T> From<RecvError> for RecvTimeoutError<T> {
    /// 把一个 `RecvError` 转换成 `RecvTimeoutError`。
    ///
    /// 这个转换总是返回 `RecvTimeoutError::Disconnected`。
    ///
    /// 不会在堆上分配任何数据。
    fn from(err: RecvError) -> RecvTimeoutError<T> {
        match err {
            RecvError => RecvTimeoutError::Disconnected,
        }
    }
}
