//! 多生产者、单消费者的 FIFO（先进先出）队列通信原语。
//!
//! 这个模块通过通道提供基于消息的通信，具体
//! 由三个类型定义：
//!
//! * [`Sender`]
//! * [`SyncSender`]
//! * [`Receiver`]
//!
//! [`Sender`] 或 [`SyncSender`] 用来向 [`Receiver`] 发送数据。两种
//! 发送者都是可克隆的（多生产者），这样许多线程可以同时
//! 同时向一个接收者发送数据（单消费者）。
//!
//! 这些通道有两种变体：
//!
//! 1. 异步的、无限缓冲的通道。[`channel`] 函数
//!    会返回一个 `(Sender, Receiver)` 元组，其中所有的发送都是
//!    **异步的**（它们永远不会为了等待空间可用而阻塞；
//!    关于阻塞的精确保证，请参阅 [`std::sync`]。）这个通道
//!    在概念上有一个无限的缓冲区。
//!
//! 2. 同步的、有界的通道。[`sync_channel`] 函数
//!    会返回一个 `(SyncSender, Receiver)` 元组，其中存放
//!    待处理消息的存储是一个固定大小的预分配缓冲区。所有的发送都是
//!    **同步的**，会阻塞直到有缓冲区空间可用。注意
//!    上界为 0 是允许的，这会让通道变成一个“会合”
//!    （rendezvous）通道，每个发送者把一条消息原子地交给一个接收者。
//!
//! [`send`]: Sender::send
//! [`std::sync`]: ../index.html#blocking-guarantees
//!
//! ## <a id="disconnection"></a>断开连接
//!
//! 通道上的发送和接收操作都会返回一个 [`Result`]，
//! 表明操作是否成功。一次不成功的操作
//! 通常意味着通道的另一半已经“挂断”了，
//! 也就是在它所在的线程里被 drop 了。
//!
//! 一旦通道的一半被释放了，大多数操作就不能
//! 再继续取得进展，所以会返回 [`Err`]。许多
//! 应用程序会继续 [`unwrap`] 这个模块返回的结果，
//! 这样如果一个线程意外死掉，失败就会在线程之间传播。
//!
//! [`unwrap`]: Result::unwrap
//!
//! # <a id="examples"></a>示例
//!
//! 简单用法：
//!
//! ```
//! use std::thread;
//! use std::sync::mpsc::channel;
//!
//! // Create a simple streaming channel
//! let (tx, rx) = channel();
//! thread::spawn(move || {
//!     tx.send(10).unwrap();
//! });
//! assert_eq!(rx.recv().unwrap(), 10);
//! ```
//!
//! 共享用法：
//!
//! ```
//! use std::thread;
//! use std::sync::mpsc::channel;
//!
//! // Create a shared channel that can be sent along from many threads
//! // where tx is the sending half (tx for transmission), and rx is the receiving
//! // half (rx for receiving).
//! let (tx, rx) = channel();
//! for i in 0..10 {
//!     let tx = tx.clone();
//!     thread::spawn(move || {
//!         tx.send(i).unwrap();
//!     });
//! }
//!
//! for _ in 0..10 {
//!     let j = rx.recv().unwrap();
//!     assert!(0 <= j && j < 10);
//! }
//! ```
//!
//! 传播 panic：
//!
//! ```
//! use std::sync::mpsc::channel;
//!
//! // The call to recv() will return an error because the channel has already
//! // hung up (or been deallocated)
//! let (tx, rx) = channel::<i32>();
//! drop(tx);
//! assert!(rx.recv().is_err());
//! ```
//!
//! 同步通道：
//!
//! ```
//! use std::thread;
//! use std::sync::mpsc::sync_channel;
//!
//! let (tx, rx) = sync_channel::<i32>(0);
//! thread::spawn(move || {
//!     // This will wait for the parent thread to start receiving
//!     tx.send(53).unwrap();
//! });
//! rx.recv().unwrap();
//! ```
//!
//! 无界的接收循环：
//!
//! ```
//! use std::sync::mpsc::sync_channel;
//! use std::thread;
//!
//! let (tx, rx) = sync_channel(3);
//!
//! for _ in 0..3 {
//!     // It would be the same without thread and clone here
//!     // since there will still be one `tx` left.
//!     let tx = tx.clone();
//!     // cloned tx dropped within thread
//!     thread::spawn(move || tx.send("ok").unwrap());
//! }
//!
//! // Drop the last sender to stop `rx` waiting for message.
//! // The program will not complete if we comment this out.
//! // **All** `tx` needs to be dropped for `rx` to have `Err`.
//! drop(tx);
//!
//! // Unbounded receiver waiting for all senders to complete.
//! while let Ok(msg) = rx.recv() {
//!     println!("{msg}");
//! }
//!
//! println!("completed");
//! ```

#![stable(feature = "rust1", since = "1.0.0")]

// MPSC channels are built as a wrapper around MPMC channels, which
// were ported from the `crossbeam-channel` crate. MPMC channels are
// not exposed publicly, but if you are curious about the implementation,
// that's where everything is.

use core::clone::Share;

use crate::sync::mpmc;
use crate::time::{Duration, Instant};
use crate::{error, fmt};

/// Rust 的 [`channel`]（或 [`sync_channel`]）类型的接收端那一半。
/// 这一半只能由一个线程拥有。
///
/// 发送到通道的消息可以用 [`recv`] 取回。
///
/// [`recv`]: Receiver::recv
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// use std::sync::mpsc::channel;
/// use std::thread;
/// use std::time::Duration;
///
/// let (send, recv) = channel();
///
/// thread::spawn(move || {
///     send.send("Hello world!").unwrap();
///     thread::sleep(Duration::from_secs(2)); // block for two seconds
///     send.send("Delayed for 2 seconds").unwrap();
/// });
///
/// println!("{}", recv.recv().unwrap()); // Received immediately
/// println!("Waiting...");
/// println!("{}", recv.recv().unwrap()); // Received after 2 seconds
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "MpscReceiver")]
pub struct Receiver<T> {
    inner: mpmc::Receiver<T>,
}

// The receiver port can be sent from place to place, so long as it
// is not used to receive non-sendable things.
#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: Send> Send for Receiver<T> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> !Sync for Receiver<T> {}

/// 一个对 [`Receiver`] 上的消息进行迭代的迭代器，由 [`iter`] 创建。
///
/// 每当调用 [`next`] 时，这个迭代器都会阻塞，
/// 等待一条新消息，并且会返回 [`None`]，
/// 当对应的通道挂断的时候。
///
/// [`iter`]: Receiver::iter
/// [`next`]: Iterator::next
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// use std::sync::mpsc::channel;
/// use std::thread;
///
/// let (send, recv) = channel();
///
/// thread::spawn(move || {
///     send.send(1u8).unwrap();
///     send.send(2u8).unwrap();
///     send.send(3u8).unwrap();
/// });
///
/// for x in recv.iter() {
///     println!("Got: {x}");
/// }
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Debug)]
pub struct Iter<'a, T: 'a> {
    rx: &'a Receiver<T>,
}

/// 一个尝试给出某个 [`Receiver`] 所有待处理值的迭代器，
/// 由 [`try_iter`] 创建。
///
/// 会返回 [`None`]，当不再有待处理的值，或者
/// 对应的通道已经挂断的时候。
///
/// 这个迭代器永远不会为了等待数据
/// 变得可用而阻塞调用者。相反，它会返回 [`None`]。（[`std::sync`] 里有
/// 关于阻塞的精确保证。）
///
/// [`try_iter`]: Receiver::try_iter
/// [`std::sync`]: ../index.html#blocking-guarantees
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// use std::sync::mpsc::channel;
/// use std::thread;
/// use std::time::Duration;
///
/// let (sender, receiver) = channel();
///
/// // Nothing is in the buffer yet
/// assert!(receiver.try_iter().next().is_none());
/// println!("Nothing in the buffer...");
///
/// thread::spawn(move || {
///     sender.send(1).unwrap();
///     sender.send(2).unwrap();
///     sender.send(3).unwrap();
/// });
///
/// println!("Going to sleep...");
/// thread::sleep(Duration::from_secs(2)); // block for two seconds
///
/// for x in receiver.try_iter() {
///     println!("Got: {x}");
/// }
/// ```
#[stable(feature = "receiver_try_iter", since = "1.15.0")]
#[derive(Debug)]
pub struct TryIter<'a, T: 'a> {
    rx: &'a Receiver<T>,
}

/// 一个对 [`Receiver`] 上的消息进行迭代的拥有型迭代器，
/// 由 [`into_iter`] 创建。
///
/// 每当调用 [`next`]
/// 时，这个迭代器都会阻塞，等待一条新消息，并且会返回 [`None`]，
/// 如果对应的通道挂断了。
///
/// [`into_iter`]: Receiver::into_iter
/// [`next`]: Iterator::next
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// use std::sync::mpsc::channel;
/// use std::thread;
///
/// let (send, recv) = channel();
///
/// thread::spawn(move || {
///     send.send(1u8).unwrap();
///     send.send(2u8).unwrap();
///     send.send(3u8).unwrap();
/// });
///
/// for x in recv.into_iter() {
///     println!("Got: {x}");
/// }
/// ```
#[stable(feature = "receiver_into_iter", since = "1.1.0")]
#[derive(Debug)]
pub struct IntoIter<T> {
    rx: Receiver<T>,
}

/// Rust 的异步 [`channel`] 类型的发送端那一半。
///
/// 消息可以通过 [`send`] 在这个通道上发送。
///
/// 注意：所有发送者（原来的那个和它的克隆）都需要被 drop，接收者
/// 才会停止阻塞，不再用 [`Receiver::recv`] 等待接收消息。
///
/// [`send`]: Sender::send
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// use std::sync::mpsc::channel;
/// use std::thread;
///
/// let (sender, receiver) = channel();
/// let sender2 = sender.clone();
///
/// // First thread owns sender
/// thread::spawn(move || {
///     sender.send(1).unwrap();
/// });
///
/// // Second thread owns sender2
/// thread::spawn(move || {
///     sender2.send(2).unwrap();
/// });
///
/// let msg = receiver.recv().unwrap();
/// let msg2 = receiver.recv().unwrap();
///
/// assert_eq!(3, msg + msg2);
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "MpscSender")]
pub struct Sender<T> {
    inner: mpmc::Sender<T>,
}

// The send port can be sent from place to place, so long as it
// is not used to send non-sendable things.
#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: Send> Send for Sender<T> {}

#[stable(feature = "mpsc_sender_sync", since = "1.72.0")]
unsafe impl<T: Send> Sync for Sender<T> {}

/// Rust 的同步 [`sync_channel`] 类型的发送端那一半。
///
/// 消息可以通过 [`send`] 或 [`try_send`] 在这个通道上发送。
///
/// 如果内部缓冲区没有空间了，[`send`] 会阻塞。
///
/// [`send`]: SyncSender::send
/// [`try_send`]: SyncSender::try_send
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// use std::sync::mpsc::sync_channel;
/// use std::thread;
///
/// // Create a sync_channel with buffer size 2
/// let (sync_sender, receiver) = sync_channel(2);
/// let sync_sender2 = sync_sender.clone();
///
/// // First thread owns sync_sender
/// thread::spawn(move || {
///     sync_sender.send(1).unwrap();
///     sync_sender.send(2).unwrap();
/// });
///
/// // Second thread owns sync_sender2
/// thread::spawn(move || {
///     sync_sender2.send(3).unwrap();
///     // thread will now block since the buffer is full
///     println!("Thread unblocked!");
/// });
///
/// let mut msg;
///
/// msg = receiver.recv().unwrap();
/// println!("message {msg} received");
///
/// // "Thread unblocked!" will be printed now
///
/// msg = receiver.recv().unwrap();
/// println!("message {msg} received");
///
/// msg = receiver.recv().unwrap();
///
/// println!("message {msg} received");
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
pub struct SyncSender<T> {
    inner: mpmc::Sender<T>,
}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: Send> Send for SyncSender<T> {}

/// 在**通道**上调用 [`Sender::send`] 或 [`SyncSender::send`]
/// 函数时返回的错误。
///
/// 一次**发送**操作只可能在通道的接收端
/// 断开连接时失败，这意味着这些数据永远不可能被接收。这个错误
/// 把正在发送的数据作为载荷包含在内，所以它可以被恢复。
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(PartialEq, Eq, Clone, Copy)]
pub struct SendError<T>(#[stable(feature = "rust1", since = "1.0.0")] pub T);

/// 在 [`Receiver`] 上调用 [`recv`] 函数时返回的错误。
///
/// [`recv`] 操作只可能在
/// [`channel`]（或 [`sync_channel`]）的发送端那一半断开连接时失败，这意味着
/// 再也不会收到任何消息。
///
/// [`recv`]: Receiver::recv
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct RecvError;

/// 这个枚举列出了 [`try_recv`] 被调用时
/// 无法返回数据的所有可能原因。这可能在 [`channel`] 和
/// [`sync_channel`] 上发生。
///
/// [`try_recv`]: Receiver::try_recv
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
#[stable(feature = "rust1", since = "1.0.0")]
pub enum TryRecvError {
    /// 这个**通道**目前是空的，但**Sender**（发送者）还没有
    /// 断开连接，所以数据之后可能还会变得可用。
    #[stable(feature = "rust1", since = "1.0.0")]
    Empty,

    /// 这个**通道**的发送端那一半已经断开连接，
    /// 再也不会在它上面收到任何数据了。
    #[stable(feature = "rust1", since = "1.0.0")]
    Disconnected,
}

/// 这个枚举列出了 [`recv_timeout`] 被调用时
/// 无法返回数据的所有可能原因。这可能在 [`channel`] 和
/// [`sync_channel`] 上发生。
///
/// [`recv_timeout`]: Receiver::recv_timeout
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
#[stable(feature = "mpsc_recv_timeout", since = "1.12.0")]
pub enum RecvTimeoutError {
    /// 这个**通道**目前是空的，但**Sender**（发送者）还没有
    /// 断开连接，所以数据之后可能还会变得可用。
    #[stable(feature = "mpsc_recv_timeout", since = "1.12.0")]
    Timeout,
    /// 这个**通道**的发送端那一半已经断开连接，
    /// 再也不会在它上面收到任何数据了。
    #[stable(feature = "mpsc_recv_timeout", since = "1.12.0")]
    Disconnected,
}

/// 这个枚举列出了
/// [`try_send`] 方法的所有可能错误结果。
///
/// [`try_send`]: SyncSender::try_send
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(PartialEq, Eq, Clone, Copy)]
pub enum TrySendError<T> {
    /// 数据无法在 [`sync_channel`] 上发送，因为这会要求
    /// 被调用者阻塞才能发送这些数据。
    ///
    /// 如果这是一个带缓冲的通道，那么此刻缓冲区是满的。如果
    /// 这不是一个带缓冲的通道，那么就是没有 [`Receiver`] 可以
    /// 用来获取这些数据。
    #[stable(feature = "rust1", since = "1.0.0")]
    Full(#[stable(feature = "rust1", since = "1.0.0")] T),

    /// 这个 [`sync_channel`] 的接收端那一半已经断开连接，所以这些数据
    /// 无法被发送。在这种情况下，数据会被返还给被调用者。
    #[stable(feature = "rust1", since = "1.0.0")]
    Disconnected(#[stable(feature = "rust1", since = "1.0.0")] T),
}

impl<T> TrySendError<T> {
    /// 消耗这个错误，并返回里面的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(try_send_error_into_inner)]
    ///
    /// use std::sync::mpsc::sync_channel;
    ///
    /// let (tx, rx) = sync_channel(0);
    /// if let Err(err) = tx.try_send("message") {
    ///     let msg: &'static str = err.into_inner();
    ///     assert_eq!(msg, "message");
    /// }
    /// ```
    #[unstable(feature = "try_send_error_into_inner", issue = "165102")]
    pub fn into_inner(self) -> T {
        match self {
            TrySendError::Full(inner) | TrySendError::Disconnected(inner) => inner,
        }
    }
}

/// 创建一个新的异步通道，返回发送者/接收者两半。
///
/// 在 [`Sender`] 上发送的所有数据都会在 [`Receiver`] 上
/// 变得可用，顺序和发送时相同，没有任何 [`send`] 会阻塞调用它的
/// 线程（这个通道有一个“无限缓冲区”，这和 [`sync_channel`] 不同，
/// 后者在达到缓冲区上限后会阻塞）。[`recv`] 会阻塞，直到
/// 有消息可用，只要至少还有一个 [`Sender`] 活着（包括克隆）。
///
/// [`Sender`] 可以被克隆，以便多次 [`send`] 到同一个通道，但
/// 只支持一个 [`Receiver`]。
///
/// 如果 [`Receiver`] 断开了连接，而此时正在试图 [`send`]，用
/// [`Sender`]，那么 [`send`] 方法会返回一个 [`SendError`]。类似地，如果
/// [`Sender`] 断开了连接，而此时正在试图 [`recv`]，那么 [`recv`] 方法会
/// 返回一个 [`RecvError`]。
///
/// [`send`]: Sender::send
/// [`recv`]: Receiver::recv
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::sync::mpsc::channel;
/// use std::thread;
///
/// let (sender, receiver) = channel();
///
/// // Spawn off an expensive computation
/// thread::spawn(move || {
/// #   fn expensive_computation() {}
///     sender.send(expensive_computation()).unwrap();
/// });
///
/// // Do some useful work for a while
///
/// // Let's see what that answer was
/// println!("{:?}", receiver.recv().unwrap());
/// ```
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
    let (tx, rx) = mpmc::channel();
    (Sender { inner: tx }, Receiver { inner: rx })
}

/// 创建一个新的同步的有界通道。
///
/// 在 [`SyncSender`] 上发送的所有数据都会在 [`Receiver`] 上
/// 变得可用，顺序和发送时相同。和异步的 [`channel`] 一样，
/// [`Receiver`] 会阻塞，直到有消息可用。不过 `sync_channel`
/// 在发送者的语义上有很大不同。
///
/// 这个通道有一个内部缓冲区，消息会在其中排队。
/// `bound` 指定缓冲区的大小。当内部缓冲区满了，
/// 之后的发送会*阻塞*，等待缓冲区腾出空间。注意
/// 缓冲区大小为 0 是有效的，在这种情况下它变成“会合通道”，
/// 其中每个 [`send`] 要等到有一个 [`recv`] 和它配对才会返回。
///
/// [`SyncSender`] 可以被克隆，用来向同一个通道多次 [`send`]（发送），
/// 但只支持一个 [`Receiver`]（接收端）。
///
/// 和异步通道一样，如果 [`Receiver`]（接收端）已经断开连接，而此时你
/// 还想用 [`SyncSender`] 来 [`send`]（发送），那么 [`send`] 方法会返回一个
/// [`SendError`]。类似地，如果 [`SyncSender`] 已经断开连接，而此时你
/// 想要 [`recv`]（接收），那么 [`recv`] 方法会返回一个 [`RecvError`]。
///
/// [`send`]: SyncSender::send
/// [`recv`]: Receiver::recv
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::sync::mpsc::sync_channel;
/// use std::thread;
///
/// let (sender, receiver) = sync_channel(1);
///
/// // this returns immediately
/// sender.send(1).unwrap();
///
/// thread::spawn(move || {
///     // this will block until the previous message has been received
///     sender.send(2).unwrap();
/// });
///
/// assert_eq!(receiver.recv().unwrap(), 1);
/// assert_eq!(receiver.recv().unwrap(), 2);
/// ```
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
pub fn sync_channel<T>(bound: usize) -> (SyncSender<T>, Receiver<T>) {
    let (tx, rx) = mpmc::sync_channel(bound);
    (SyncSender { inner: tx }, Receiver { inner: rx })
}

////////////////////////////////////////////////////////////////////////////////
// Sender
////////////////////////////////////////////////////////////////////////////////

impl<T> Sender<T> {
    /// 尝试通过这个通道发送一个值，如果没能发送出去，就把这个值
    /// 原样返回。
    ///
    /// 当确定通道的另一端还没有断开时，发送就算成功。发送不成功的情况是
    /// 对应的接收者已经被释放（从内存中回收）。
    /// 请注意：
    /// 返回值为 [`Err`] 表示数据永远不会被
    /// 接收到，但返回值为 [`Ok`] 并*不*表示数据
    /// 一定会被接收到。对应的接收者有可能
    /// 在这个函数返回 [`Ok`] 之后立刻就断开连接。
    ///
    /// 这个方法绝不会为了等待可用空间而阻塞（卡住）调用者。
    /// （关于阻塞的精确保证，请参见 [`std::sync`]。）
    ///
    /// [`std::sync`]: ../index.html#blocking-guarantees
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::mpsc::channel;
    ///
    /// let (tx, rx) = channel();
    ///
    /// // This send is always successful
    /// tx.send(1).unwrap();
    ///
    /// // This send will fail because the receiver is gone
    /// drop(rx);
    /// assert_eq!(tx.send(1).unwrap_err().0, 1);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn send(&self, t: T) -> Result<(), SendError<T>> {
        self.inner.send(t)
    }

    /// 如果通道已经断开连接，返回 `true`。
    ///
    /// 注意，返回值为 `false` 并不能保证通道会
    /// 一直保持连接。通道可能在这个方法返回之后
    /// 立刻断开连接，所以之后调用 [`Sender::send`] 仍然可能失败并返回 [`SendError`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpsc_is_disconnected)]
    ///
    /// use std::sync::mpsc::channel;
    ///
    /// let (tx, rx) = channel::<i32>();
    /// assert!(!tx.is_disconnected());
    /// drop(rx);
    /// assert!(tx.is_disconnected());
    /// ```
    #[unstable(feature = "mpsc_is_disconnected", issue = "153668")]
    pub fn is_disconnected(&self) -> bool {
        self.inner.is_disconnected()
    }

    /// 如果通道是空的，返回 `true`。
    ///
    /// 注意：容量为零的通道永远是空的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpsc_channel_len)]
    ///
    /// use std::sync::mpsc;
    /// use std::thread;
    ///
    /// let (send, _recv) = mpsc::channel();
    ///
    /// let tx1 = send.clone();
    /// let tx2 = send.clone();
    ///
    /// assert!(tx1.is_empty());
    ///
    /// let handle = thread::spawn(move || {
    ///     tx2.send(1u8).unwrap();
    /// });
    ///
    /// handle.join().unwrap();
    ///
    /// assert!(!tx1.is_empty());
    /// ```
    #[unstable(feature = "mpsc_channel_len", issue = "165247")]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// 返回通道中的消息数量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpsc_channel_len)]
    ///
    /// use std::sync::mpsc;
    /// use std::thread;
    ///
    /// let (send, _recv) = mpsc::channel();
    /// let (tx1, tx2) = (send.clone(), send.clone());
    ///
    /// assert_eq!(tx1.len(), 0);
    ///
    /// let handle = thread::spawn(move || {
    ///     tx2.send(1u8).unwrap();
    /// });
    ///
    /// handle.join().unwrap();
    ///
    /// assert_eq!(tx1.len(), 1);
    /// ```
    #[unstable(feature = "mpsc_channel_len", issue = "165247")]
    pub fn len(&self) -> usize {
        self.inner.len()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> Clone for Sender<T> {
    /// 克隆一个发送端，用来向其他线程发送消息。
    ///
    /// 注意，要留意发送端的生命周期，因为所有发送端
    /// （包括最初那一个）都必须被丢弃（drop），才能让
    /// [`Receiver::recv`] 停止阻塞。
    fn clone(&self) -> Sender<T> {
        Sender { inner: self.inner.clone() }
    }
}

#[unstable(feature = "share_trait", issue = "156756")]
impl<T> Share for Sender<T> {}

#[stable(feature = "mpsc_debug", since = "1.8.0")]
impl<T> fmt::Debug for Sender<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sender").finish_non_exhaustive()
    }
}

////////////////////////////////////////////////////////////////////////////////
// SyncSender
////////////////////////////////////////////////////////////////////////////////

impl<T> SyncSender<T> {
    /// 在这个同步通道上发送一个值。
    ///
    /// 这个函数会*阻塞*，直到内部缓冲区有了
    /// 可用空间，或者有接收者可以接收这条消息为止。
    ///
    /// 注意，如果这个通道有缓冲区，发送成功并*不*保证接收者
    /// 一定能看到这些数据。数据项可能会先放入
    /// 内部缓冲区中排队，等接收者稍后再
    /// 接收。不过，如果缓冲区大小为 0，这个通道就会变成会合（rendezvous，即双方必须碰头）
    /// 通道，此时它能保证：只要这个函数返回成功，接收者就确实已经收到了
    /// 数据。
    ///
    /// 这个函数绝不会引发 panic，但它可能返回 [`Err`]，如果
    /// [`Receiver`] 已经断开连接、不再能接收
    /// 信息。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::sync::mpsc::sync_channel;
    /// use std::thread;
    ///
    /// // Create a rendezvous sync_channel with buffer size 0
    /// let (sync_sender, receiver) = sync_channel(0);
    ///
    /// thread::spawn(move || {
    ///    println!("sending message...");
    ///    sync_sender.send(1).unwrap();
    ///    // Thread is now blocked until the message is received
    ///
    ///    println!("...message received!");
    /// });
    ///
    /// let msg = receiver.recv().unwrap();
    /// assert_eq!(1, msg);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn send(&self, t: T) -> Result<(), SendError<T>> {
        self.inner.send(t)
    }

    /// 尝试通过这个通道发送一个值，但不阻塞。
    ///
    /// 这个方法和 [`send`] 的不同之处在于：如果通道的
    /// 缓冲区已满，或者没有接收者正在等待获取
    /// 数据，它会立即返回。和 [`send`] 相比，这个函数有两种失败情况，
    /// 而不是一种（一种是连接断开，一种是缓冲区已满）。
    ///
    /// 如果这个函数返回成功，接收者到底有没有收到数据？关于这一点的保证，请参见 [`send`]
    /// 中的说明。
    ///
    /// [`send`]: Self::send
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::sync::mpsc::sync_channel;
    /// use std::thread;
    ///
    /// // Create a sync_channel with buffer size 1
    /// let (sync_sender, receiver) = sync_channel(1);
    /// let sync_sender2 = sync_sender.clone();
    ///
    /// // First thread owns sync_sender
    /// let handle1 = thread::spawn(move || {
    ///     sync_sender.send(1).unwrap();
    ///     sync_sender.send(2).unwrap();
    ///     // Thread blocked
    /// });
    ///
    /// // Second thread owns sync_sender2
    /// let handle2 = thread::spawn(move || {
    ///     // This will return an error and send
    ///     // no message if the buffer is full
    ///     let _ = sync_sender2.try_send(3);
    /// });
    ///
    /// let mut msg;
    /// msg = receiver.recv().unwrap();
    /// println!("message {msg} received");
    ///
    /// msg = receiver.recv().unwrap();
    /// println!("message {msg} received");
    ///
    /// // Third message may have never been sent
    /// match receiver.try_recv() {
    ///     Ok(msg) => println!("message {msg} received"),
    ///     Err(_) => println!("the third message was never sent"),
    /// }
    ///
    /// // Wait for threads to complete
    /// handle1.join().unwrap();
    /// handle2.join().unwrap();
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn try_send(&self, t: T) -> Result<(), TrySendError<T>> {
        self.inner.try_send(t)
    }

    // Attempts to send for a value on this receiver, returning an error if the
    // corresponding channel has hung up, or if it waits more than `timeout`.
    //
    // This method is currently only used for tests.
    #[unstable(issue = "none", feature = "std_internals")]
    #[doc(hidden)]
    pub fn send_timeout(&self, t: T, timeout: Duration) -> Result<(), mpmc::SendTimeoutError<T>> {
        self.inner.send_timeout(t, timeout)
    }

    /// 如果通道是空的，返回 `true`。
    ///
    /// 注意：容量为零的通道永远是空的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpsc_channel_len)]
    ///
    /// use std::sync::mpsc;
    /// use std::thread;
    ///
    /// let (send, _recv) = mpsc::sync_channel(1);
    ///
    /// let tx1 = send.clone();
    /// let tx2 = send.clone();
    ///
    /// assert!(tx1.is_empty());
    ///
    /// let handle = thread::spawn(move || {
    ///     tx2.send(1u8).unwrap();
    /// });
    ///
    /// handle.join().unwrap();
    ///
    /// assert!(!tx1.is_empty());
    /// ```
    #[unstable(feature = "mpsc_channel_len", issue = "165247")]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// 返回通道中的消息数量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpsc_channel_len)]
    ///
    /// use std::sync::mpsc;
    ///
    /// let (tx, rx) = mpsc::sync_channel(2);
    ///
    /// assert_eq!(tx.len(), 0);
    ///
    /// tx.send(1u8).unwrap();
    /// tx.send(2u8).unwrap();
    ///
    /// assert_eq!(tx.len(), 2);
    ///
    /// rx.recv().unwrap();
    ///
    /// assert_eq!(tx.len(), 1);
    /// ```
    #[unstable(feature = "mpsc_channel_len", issue = "165247")]
    pub fn len(&self) -> usize {
        self.inner.len()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> Clone for SyncSender<T> {
    fn clone(&self) -> SyncSender<T> {
        SyncSender { inner: self.inner.clone() }
    }
}

#[unstable(feature = "share_trait", issue = "156756")]
impl<T> Share for SyncSender<T> {}

#[stable(feature = "mpsc_debug", since = "1.8.0")]
impl<T> fmt::Debug for SyncSender<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyncSender").finish_non_exhaustive()
    }
}

////////////////////////////////////////////////////////////////////////////////
// Receiver
////////////////////////////////////////////////////////////////////////////////

impl<T> Receiver<T> {
    /// 尝试从这个接收端取出一个待处理的值，但不阻塞。
    ///
    /// 这个方法绝不会为了等待数据变得
    /// 可用而阻塞调用者。相反，它总是会立即返回一个
    /// 可能带着通道上的待处理数据。（[`std::sync`] 里有关于阻塞的
    /// 精确保证。）
    ///
    /// 这对于在决定阻塞在接收者上之前
    /// 做一种“乐观检查”很有用。
    ///
    /// 和 [`recv`] 相比，这个函数有两种失败情况，而不是一种
    /// （一种是断开连接，一种是缓冲区为空）。
    ///
    /// [`recv`]: Self::recv
    /// [`std::sync`]: ../index.html#blocking-guarantees
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::sync::mpsc::{Receiver, channel};
    ///
    /// let (_, receiver): (_, Receiver<i32>) = channel();
    ///
    /// assert!(receiver.try_recv().is_err());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn try_recv(&self) -> Result<T, TryRecvError> {
        self.inner.try_recv()
    }

    /// 尝试在这个接收者上等待一个值，如果对应的
    /// 通道已经挂断，就返回一个错误。
    ///
    /// 如果没有数据
    /// 可用，而且还可以发送更多数据（至少还有一个发送者
    /// 存在），这个函数总是会阻塞当前线程。一旦向对应的 [`Sender`]
    /// （或 [`SyncSender`]）发送了一条消息，这个接收者就会醒来并返回那条
    /// 消息。
    ///
    /// 如果对应的 [`Sender`] 已经断开了连接，或者它在
    /// 这次调用正在阻塞时断开了连接，这次调用会醒来并返回 [`Err`]，
    /// 表明这个通道上再也不会有消息可以被接收了。
    /// 不过，由于通道是带缓冲的，断开连接之前发送的消息
    /// 仍然会被正常接收。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::mpsc;
    /// use std::thread;
    ///
    /// let (send, recv) = mpsc::channel();
    /// let handle = thread::spawn(move || {
    ///     send.send(1u8).unwrap();
    /// });
    ///
    /// handle.join().unwrap();
    ///
    /// assert_eq!(Ok(1), recv.recv());
    /// ```
    ///
    /// 缓冲行为：
    ///
    /// ```
    /// use std::sync::mpsc;
    /// use std::thread;
    /// use std::sync::mpsc::RecvError;
    ///
    /// let (send, recv) = mpsc::channel();
    /// let handle = thread::spawn(move || {
    ///     send.send(1u8).unwrap();
    ///     send.send(2).unwrap();
    ///     send.send(3).unwrap();
    ///     drop(send);
    /// });
    ///
    /// // wait for the thread to join so we ensure the sender is dropped
    /// handle.join().unwrap();
    ///
    /// assert_eq!(Ok(1), recv.recv());
    /// assert_eq!(Ok(2), recv.recv());
    /// assert_eq!(Ok(3), recv.recv());
    /// assert_eq!(Err(RecvError), recv.recv());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn recv(&self) -> Result<T, RecvError> {
        self.inner.recv()
    }

    /// 尝试在这个接收者上等待一个值，如果对应的
    /// 通道已经挂断，或者等待超过了 `timeout`，就返回一个错误。
    ///
    /// 如果没有数据
    /// 可用，而且还可以发送更多数据（至少还有一个发送者
    /// 存在），这个函数总是会阻塞当前线程。一旦向对应的 [`Sender`]
    /// （或 [`SyncSender`]）发送了一条消息，这个接收者就会醒来并返回那条
    /// 消息。
    ///
    /// 如果对应的 [`Sender`] 已经断开了连接，或者它在
    /// 这次调用正在阻塞，这次调用会醒来并返回 [`Err`]，
    /// 表明这个通道上再也不会有消息可以被接收了。
    /// 不过，由于通道是带缓冲的，断开连接之前发送的消息
    /// 仍然会被正常接收。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 在遇到超时之前成功收到值：
    ///
    /// ```no_run
    /// use std::thread;
    /// use std::time::Duration;
    /// use std::sync::mpsc;
    ///
    /// let (send, recv) = mpsc::channel();
    ///
    /// thread::spawn(move || {
    ///     send.send('a').unwrap();
    /// });
    ///
    /// assert_eq!(
    ///     recv.recv_timeout(Duration::from_millis(400)),
    ///     Ok('a')
    /// );
    /// ```
    ///
    /// 到达超时后收到错误：
    ///
    /// ```no_run
    /// use std::thread;
    /// use std::time::Duration;
    /// use std::sync::mpsc;
    ///
    /// let (send, recv) = mpsc::channel();
    ///
    /// thread::spawn(move || {
    ///     thread::sleep(Duration::from_millis(800));
    ///     send.send('a').unwrap();
    /// });
    ///
    /// assert_eq!(
    ///     recv.recv_timeout(Duration::from_millis(400)),
    ///     Err(mpsc::RecvTimeoutError::Timeout)
    /// );
    /// ```
    #[stable(feature = "mpsc_recv_timeout", since = "1.12.0")]
    pub fn recv_timeout(&self, timeout: Duration) -> Result<T, RecvTimeoutError> {
        self.inner.recv_timeout(timeout)
    }

    /// 尝试在这个接收者上等待一个值，如果对应的
    /// 通道已经挂断，或者到达了 `deadline`，就返回一个错误。
    ///
    /// 如果没有数据
    /// 可用，而且还可以发送更多数据，这个函数总是会阻塞当前线程。一旦
    /// 向对应的 [`Sender`]（或 [`SyncSender`]）发送了一条消息，这个
    /// 接收者就会醒来并返回那条消息。
    ///
    /// 如果对应的 [`Sender`] 已经断开了连接，或者它在
    /// 这次调用正在阻塞时断开了连接，这次调用会醒来并返回 [`Err`]，
    /// 表明这个通道上再也不会有消息可以被接收了。
    /// 不过，由于通道是带缓冲的，断开连接之前发送的消息
    /// 仍然会被正常接收。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 在到达截止时间之前成功收到值：
    ///
    /// ```no_run
    /// #![feature(deadline_api)]
    /// use std::thread;
    /// use std::time::{Duration, Instant};
    /// use std::sync::mpsc;
    ///
    /// let (send, recv) = mpsc::channel();
    ///
    /// thread::spawn(move || {
    ///     send.send('a').unwrap();
    /// });
    ///
    /// assert_eq!(
    ///     recv.recv_deadline(Instant::now() + Duration::from_millis(400)),
    ///     Ok('a')
    /// );
    /// ```
    ///
    /// 到达截止时间后收到错误：
    ///
    /// ```no_run
    /// #![feature(deadline_api)]
    /// use std::thread;
    /// use std::time::{Duration, Instant};
    /// use std::sync::mpsc;
    ///
    /// let (send, recv) = mpsc::channel();
    ///
    /// thread::spawn(move || {
    ///     thread::sleep(Duration::from_millis(800));
    ///     send.send('a').unwrap();
    /// });
    ///
    /// assert_eq!(
    ///     recv.recv_deadline(Instant::now() + Duration::from_millis(400)),
    ///     Err(mpsc::RecvTimeoutError::Timeout)
    /// );
    /// ```
    #[unstable(feature = "deadline_api", issue = "46316")]
    pub fn recv_deadline(&self, deadline: Instant) -> Result<T, RecvTimeoutError> {
        self.inner.recv_deadline(deadline)
    }

    /// 返回一个迭代器，它会阻塞等待消息，但永远不会
    /// [`panic!`]。当通道挂断时，它会返回 [`None`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::sync::mpsc::channel;
    /// use std::thread;
    ///
    /// let (send, recv) = channel();
    ///
    /// thread::spawn(move || {
    ///     send.send(1).unwrap();
    ///     send.send(2).unwrap();
    ///     send.send(3).unwrap();
    /// });
    ///
    /// let mut iter = recv.iter();
    /// assert_eq!(iter.next(), Some(1));
    /// assert_eq!(iter.next(), Some(2));
    /// assert_eq!(iter.next(), Some(3));
    /// assert_eq!(iter.next(), None);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn iter(&self) -> Iter<'_, T> {
        Iter { rx: self }
    }

    /// 返回一个迭代器，它会尝试给出所有待处理的值。
    /// 如果不再有待处理的值，或者通道已经挂断，它会返回 `None`。
    /// 这个迭代器永远不会 [`panic!`]，也
    /// 不会通过等待值来阻塞使用者。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::sync::mpsc::channel;
    /// use std::thread;
    /// use std::time::Duration;
    ///
    /// let (sender, receiver) = channel();
    ///
    /// // nothing is in the buffer yet
    /// assert!(receiver.try_iter().next().is_none());
    ///
    /// thread::spawn(move || {
    ///     thread::sleep(Duration::from_secs(1));
    ///     sender.send(1).unwrap();
    ///     sender.send(2).unwrap();
    ///     sender.send(3).unwrap();
    /// });
    ///
    /// // nothing is in the buffer yet
    /// assert!(receiver.try_iter().next().is_none());
    ///
    /// // block for two seconds
    /// thread::sleep(Duration::from_secs(2));
    ///
    /// let mut iter = receiver.try_iter();
    /// assert_eq!(iter.next(), Some(1));
    /// assert_eq!(iter.next(), Some(2));
    /// assert_eq!(iter.next(), Some(3));
    /// assert_eq!(iter.next(), None);
    /// ```
    #[stable(feature = "receiver_try_iter", since = "1.15.0")]
    pub fn try_iter(&self) -> TryIter<'_, T> {
        TryIter { rx: self }
    }

    /// 如果通道已经断开连接，就返回 `true`。
    ///
    /// 注意，返回值为 `false` 并不保证通道会
    /// 保持连接状态。通道可能在这个方法
    /// 返回之后立即断开连接，所以之后的 [`Receiver::recv`] 仍然可能以 [`RecvError`] 失败。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpsc_is_disconnected)]
    ///
    /// use std::sync::mpsc::channel;
    ///
    /// let (tx, rx) = channel::<i32>();
    /// assert!(!rx.is_disconnected());
    /// drop(tx);
    /// assert!(rx.is_disconnected());
    /// ```
    #[unstable(feature = "mpsc_is_disconnected", issue = "153668")]
    pub fn is_disconnected(&self) -> bool {
        self.inner.is_disconnected()
    }

    /// 如果通道是空的，就返回 `true`。
    ///
    /// 注意：零容量通道永远是空的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpsc_channel_len)]
    ///
    /// use std::sync::mpsc;
    /// use std::thread;
    ///
    /// let (send, recv) = mpsc::channel();
    ///
    /// assert!(recv.is_empty());
    ///
    /// let handle = thread::spawn(move || {
    ///     send.send(1u8).unwrap();
    /// });
    ///
    /// handle.join().unwrap();
    ///
    /// assert!(!recv.is_empty());
    /// ```
    #[unstable(feature = "mpsc_channel_len", issue = "165247")]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// 返回通道里的消息数量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpsc_channel_len)]
    ///
    /// use std::sync::mpsc;
    ///
    /// let (tx, rx) = mpsc::channel();
    ///
    /// assert_eq!(rx.len(), 0);
    ///
    /// tx.send(1u8).unwrap();
    /// tx.send(2u8).unwrap();
    /// assert_eq!(rx.len(), 2);
    ///
    /// rx.recv().unwrap();
    /// assert_eq!(rx.len(), 1);
    /// ```
    #[unstable(feature = "mpsc_channel_len", issue = "165247")]
    pub fn len(&self) -> usize {
        self.inner.len()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T> Iterator for Iter<'a, T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.rx.recv().ok()
    }
}

#[stable(feature = "receiver_try_iter", since = "1.15.0")]
impl<'a, T> Iterator for TryIter<'a, T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.rx.try_recv().ok()
    }
}

#[stable(feature = "receiver_into_iter", since = "1.1.0")]
impl<'a, T> IntoIterator for &'a Receiver<T> {
    type Item = T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

#[stable(feature = "receiver_into_iter", since = "1.1.0")]
impl<T> Iterator for IntoIter<T> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        self.rx.recv().ok()
    }
}

#[stable(feature = "receiver_into_iter", since = "1.1.0")]
impl<T> IntoIterator for Receiver<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;

    fn into_iter(self) -> IntoIter<T> {
        IntoIter { rx: self }
    }
}

#[stable(feature = "mpsc_debug", since = "1.8.0")]
impl<T> fmt::Debug for Receiver<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Receiver").finish_non_exhaustive()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> fmt::Debug for SendError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SendError").finish_non_exhaustive()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> fmt::Display for SendError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        "sending on a closed channel".fmt(f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> error::Error for SendError<T> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> fmt::Debug for TrySendError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            TrySendError::Full(..) => f.debug_tuple("TrySendError::Full").finish_non_exhaustive(),
            TrySendError::Disconnected(..) => {
                f.debug_tuple("TrySendError::Disconnected").finish_non_exhaustive()
            }
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> fmt::Display for TrySendError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            TrySendError::Full(..) => "sending on a full channel".fmt(f),
            TrySendError::Disconnected(..) => "sending on a closed channel".fmt(f),
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> error::Error for TrySendError<T> {}

#[stable(feature = "mpsc_error_conversions", since = "1.24.0")]
impl<T> From<SendError<T>> for TrySendError<T> {
    /// 把一个 `SendError<T>` 转换成一个 `TrySendError<T>`。
    ///
    /// 这个转换总是返回一个 `TrySendError::Disconnected`，里面包含 `SendError<T>` 里的数据。
    ///
    /// 不会在堆上分配任何数据。
    fn from(err: SendError<T>) -> TrySendError<T> {
        match err {
            SendError(t) => TrySendError::Disconnected(t),
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for RecvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        "receiving on a closed channel".fmt(f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl error::Error for RecvError {}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for TryRecvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            TryRecvError::Empty => "receiving on an empty channel".fmt(f),
            TryRecvError::Disconnected => "receiving on a closed channel".fmt(f),
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl error::Error for TryRecvError {}

#[stable(feature = "mpsc_error_conversions", since = "1.24.0")]
impl From<RecvError> for TryRecvError {
    /// 把一个 `RecvError` 转换成一个 `TryRecvError`。
    ///
    /// 这个转换总是返回 `TryRecvError::Disconnected`。
    ///
    /// 不会在堆上分配任何数据。
    fn from(err: RecvError) -> TryRecvError {
        match err {
            RecvError => TryRecvError::Disconnected,
        }
    }
}

#[stable(feature = "mpsc_recv_timeout_error", since = "1.15.0")]
impl fmt::Display for RecvTimeoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            RecvTimeoutError::Timeout => "timed out waiting on channel".fmt(f),
            RecvTimeoutError::Disconnected => "channel is empty and sending half is closed".fmt(f),
        }
    }
}

#[stable(feature = "mpsc_recv_timeout_error", since = "1.15.0")]
impl error::Error for RecvTimeoutError {}

#[stable(feature = "mpsc_error_conversions", since = "1.24.0")]
impl From<RecvError> for RecvTimeoutError {
    /// 把一个 `RecvError` 转换成一个 `RecvTimeoutError`。
    ///
    /// 这个转换总是返回 `RecvTimeoutError::Disconnected`。
    ///
    /// 不会在堆上分配任何数据。
    fn from(err: RecvError) -> RecvTimeoutError {
        match err {
            RecvError => RecvTimeoutError::Disconnected,
        }
    }
}
