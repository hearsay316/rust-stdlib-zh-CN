//! 多生产者、多消费者的 FIFO（先进先出）队列通信原语。
//!
//! 这个模块通过通道提供基于消息的通信，具体
//! 由两个类型定义：
//!
//! * [`Sender`]
//! * [`Receiver`]
//!
//! [`Sender`] 用来向一组 [`Receiver`] 发送数据，发送的每个
//! 数据项只会被投递给（最多）一个接收者。发送者和接收者都是
//! 可克隆的（多生产者），这样许多线程可以同时
//! 向接收者发送数据（多消费者）。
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
//!    会返回一个 `(Sender, Receiver)` 元组，其中存放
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
//! #![feature(mpmc_channel)]
//!
//! use std::thread;
//! use std::sync::mpmc::channel;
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
//! #![feature(mpmc_channel)]
//!
//! use std::thread;
//! use std::sync::mpmc::channel;
//!
//! thread::scope(|s| {
//!     // Create a shared channel that can be sent along from many threads
//!     // where tx is the sending half (tx for transmission), and rx is the receiving
//!     // half (rx for receiving).
//!     let (tx, rx) = channel();
//!     for i in 0..10 {
//!         let tx = tx.clone();
//!         s.spawn(move || {
//!             tx.send(i).unwrap();
//!         });
//!     }
//!
//!     for _ in 0..5 {
//!         let rx1 = rx.clone();
//!         let rx2 = rx.clone();
//!         s.spawn(move || {
//!             let j = rx1.recv().unwrap();
//!             assert!(0 <= j && j < 10);
//!         });
//!         s.spawn(move || {
//!             let j = rx2.recv().unwrap();
//!             assert!(0 <= j && j < 10);
//!         });
//!     }
//! })
//! ```
//!
//! 传播 panic：
//!
//! ```
//! #![feature(mpmc_channel)]
//!
//! use std::sync::mpmc::channel;
//!
//! // The call to recv() will return an error because the channel has already
//! // hung up (or been deallocated)
//! let (tx, rx) = channel::<i32>();
//! drop(tx);
//! assert!(rx.recv().is_err());
//! ```

// This module is used as the implementation for the channels in `sync::mpsc`.
// The implementation comes from the crossbeam-channel crate:
//
// Copyright (c) 2019 The Crossbeam Project Developers
//
// Permission is hereby granted, free of charge, to any
// person obtaining a copy of this software and associated
// documentation files (the "Software"), to deal in the
// Software without restriction, including without
// limitation the rights to use, copy, modify, merge,
// publish, distribute, sublicense, and/or sell copies of
// the Software, and to permit persons to whom the Software
// is furnished to do so, subject to the following
// conditions:
//
// The above copyright notice and this permission notice
// shall be included in all copies or substantial portions
// of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
// ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
// TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
// PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
// SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
// CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
// OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
// IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
// DEALINGS IN THE SOFTWARE.

mod array;
mod context;
mod counter;
mod error;
mod list;
mod select;
mod utils;
mod waker;
mod zero;

pub use error::*;

use crate::fmt;
use crate::panic::{RefUnwindSafe, UnwindSafe};
use crate::time::{Duration, Instant};

/// 创建一个新的异步通道，返回发送者/接收者两半。
///
/// 在 [`Sender`] 上发送的所有数据都会在 [`Receiver`] 上
/// 变得可用，顺序和发送时相同，没有任何 [`send`] 会阻塞调用它的
/// 线程（这个通道有一个“无限缓冲区”，这和 [`sync_channel`] 不同，
/// 后者在达到缓冲区上限后会阻塞）。[`recv`] 会阻塞，直到
/// 有消息可用，只要至少还有一个 [`Sender`] 活着（包括克隆）。
///
/// [`Sender`] 可以被克隆，以便多次 [`send`] 到同一个通道。
/// [`Receiver`] 也可以被克隆，从而有多个接收者。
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
/// #![feature(mpmc_channel)]
///
/// use std::sync::mpmc::channel;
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
#[unstable(feature = "mpmc_channel", issue = "126840")]
pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
    let (s, r) = counter::new(list::Channel::new());
    let s = Sender { flavor: SenderFlavor::List(s) };
    let r = Receiver { flavor: ReceiverFlavor::List(r) };
    (s, r)
}

/// 创建一个新的同步的有界通道。
///
/// 在 [`Sender`] 上发送的所有数据都会在 [`Receiver`] 上
/// 变得可用，顺序和发送时相同。和异步的 [`channel`] 一样，
/// [`Receiver`] 会阻塞，直到有消息可用。不过 `sync_channel`
/// 在发送者的语义上有很大不同。
///
/// 这个通道有一个内部缓冲区，消息会在其中排队。
/// `bound` 指定缓冲区的大小。当内部缓冲区满了，
/// 之后的发送会*阻塞*，等待缓冲区腾出空间。注意
/// 缓冲区大小为 0 是有效的，在这种情况下它变成“会合通道”
/// 其中每个 [`send`] 都要等到有配对的 [`recv`] 出现才会返回。
///
/// 可以克隆 [`Sender`]，以便向同一个通道多次 [`send`]
/// 消息。[`Receiver`] 也可以克隆，从而拥有多个接收端。
///
/// 和异步通道一样，如果在尝试发送消息时，[`Receiver`] 已经断开连接，
/// 也就是用 [`Sender`] 调用 [`send`] 时，[`send`] 方法会返回
/// [`SendError`]。类似地，如果在尝试接收消息时，[`Sender`] 已经断开连接，
/// 也就是调用 [`recv`] 时，[`recv`] 方法会返回一个 [`RecvError`]。
///
/// [`send`]: Sender::send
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
#[unstable(feature = "mpmc_channel", issue = "126840")]
pub fn sync_channel<T>(cap: usize) -> (Sender<T>, Receiver<T>) {
    if cap == 0 {
        let (s, r) = counter::new(zero::Channel::new());
        let s = Sender { flavor: SenderFlavor::Zero(s) };
        let r = Receiver { flavor: ReceiverFlavor::Zero(r) };
        (s, r)
    } else {
        let (s, r) = counter::new(array::Channel::with_capacity(cap));
        let s = Sender { flavor: SenderFlavor::Array(s) };
        let r = Receiver { flavor: ReceiverFlavor::Array(r) };
        (s, r)
    }
}

/// Rust 同步 [`channel`] 类型的发送端。
///
/// 可以通过 [`send`] 经由这个通道发送消息。
///
/// 注意：所有发送端（最初的那个和它的克隆）都必须被丢弃（drop），接收端
/// 通过 [`Receiver::recv`] 接收消息时才会停止阻塞。
///
/// [`send`]: Sender::send
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// #![feature(mpmc_channel)]
///
/// use std::sync::mpmc::channel;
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
#[unstable(feature = "mpmc_channel", issue = "126840")]
#[cfg_attr(not(test), rustc_diagnostic_item = "MpmcSender")]
pub struct Sender<T> {
    flavor: SenderFlavor<T>,
}

/// 几种不同风格的发送端。
enum SenderFlavor<T> {
    /// 基于预先分配好的数组实现的有界通道。
    Array(counter::Sender<array::Channel<T>>),

    /// 用链表实现的无界通道。
    List(counter::Sender<list::Channel<T>>),

    /// 零容量通道。
    Zero(counter::Sender<zero::Channel<T>>),
}

#[unstable(feature = "mpmc_channel", issue = "126840")]
unsafe impl<T: Send> Send for Sender<T> {}
#[unstable(feature = "mpmc_channel", issue = "126840")]
unsafe impl<T: Send> Sync for Sender<T> {}

#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<T> UnwindSafe for Sender<T> {}
#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<T> RefUnwindSafe for Sender<T> {}

impl<T> Sender<T> {
    /// 尝试向通道发送一条消息，且不会阻塞（不会停下来等待）。
    ///
    /// 这个方法会立即把消息发送到通道里；如果通道已满或已断开连接，则会
    /// 返回一个错误。返回的错误里包含原来的那条消息。
    ///
    /// 如果在零容量通道上调用，只有恰好同时
    /// 在通道另一端有接收操作在进行时，这个方法才能把消息发送出去。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc::{channel, Receiver, Sender};
    ///
    /// let (sender, _receiver): (Sender<i32>, Receiver<i32>) = channel();
    ///
    /// assert!(sender.try_send(1).is_ok());
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn try_send(&self, msg: T) -> Result<(), TrySendError<T>> {
        match &self.flavor {
            SenderFlavor::Array(chan) => chan.try_send(msg),
            SenderFlavor::List(chan) => chan.try_send(msg),
            SenderFlavor::Zero(chan) => chan.try_send(msg),
        }
    }

    /// 尝试通过这个通道发送一个值，如果无法发送，就把这个值
    /// 原样返回。
    ///
    /// 发送成功的情形是：确认通道的另一端
    /// 还没有挂断。发送失败的情形则是：
    /// 对应的接收端已经被释放（它占用的内存已被回收）。注意，
    /// 返回值为 [`Err`] 意味着数据永远不会
    /// 被接收到；但返回值为 [`Ok`] *并不* 意味着数据
    /// 会被接收。对应的接收者有可能在这个函数返回之后
    /// 立即挂断，即使返回的是 [`Ok`]。不过，如果
    /// 通道是零容量的，它就充当一个会合通道，
    /// 返回 [`Ok`] 就意味着数据已经被接收了。
    ///
    /// 如果通道是满的并且没有断开连接，这次调用会阻塞，直到
    /// 发送操作可以继续。如果通道断开了连接，
    /// 这次调用会醒来并返回一个错误。返回的错误包含
    /// 原来的消息。
    ///
    /// 如果在零容量通道上调用，这个方法会等待一个接收
    /// 操作出现在通道的另一侧。
    ///
    /// 如果在无界通道上调用，这个方法永远不会为了等待
    /// 空间可用而阻塞。（关于阻塞的精确保证，请参阅 [`std::sync`]。）
    ///
    /// [`std::sync`]: ../index.html#blocking-guarantees
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc::channel;
    ///
    /// let (tx, rx) = channel();
    ///
    /// // This send is always successful
    /// tx.send(1).unwrap();
    ///
    /// // This send will fail because the receiver is gone
    /// drop(rx);
    /// assert!(tx.send(1).is_err());
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn send(&self, msg: T) -> Result<(), SendError<T>> {
        match &self.flavor {
            SenderFlavor::Array(chan) => chan.send(msg, None),
            SenderFlavor::List(chan) => chan.send(msg, None),
            SenderFlavor::Zero(chan) => chan.send(msg, None),
        }
        .map_err(|err| match err {
            SendTimeoutError::Disconnected(msg) => SendError(msg),
            SendTimeoutError::Timeout(_) => unreachable!(),
        })
    }
}

impl<T> Sender<T> {
    /// 等待一条消息被发送进通道，但只等待有限的时间。
    ///
    /// 如果通道是满的并且没有断开连接，这次调用会阻塞，直到发送操作
    /// 可以继续或者操作超时。如果通道断开了连接，这次调用会
    /// 醒来并返回一个错误。返回的错误包含原来的消息。
    ///
    /// 如果在零容量通道上调用，这个方法会等待一个接收操作
    /// 出现在通道的另一侧。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc::channel;
    /// use std::time::Duration;
    ///
    /// let (tx, rx) = channel();
    ///
    /// tx.send_timeout(1, Duration::from_millis(400)).unwrap();
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn send_timeout(&self, msg: T, timeout: Duration) -> Result<(), SendTimeoutError<T>> {
        match Instant::now().checked_add(timeout) {
            Some(deadline) => self.send_deadline(msg, deadline),
            // So far in the future that it's practically the same as waiting indefinitely.
            None => self.send(msg).map_err(SendTimeoutError::from),
        }
    }

    /// 等待一条消息被发送进通道，但只等待到给定的截止时间。
    ///
    /// 如果通道是满的并且没有断开连接，这次调用会阻塞，直到发送操作
    /// 可以继续或者操作超时。如果通道断开了连接，这次调用会
    /// 醒来并返回一个错误。返回的错误包含原来的消息。
    ///
    /// 如果在零容量通道上调用，这个方法会等待一个接收操作
    /// 出现在通道的另一侧。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc::channel;
    /// use std::time::{Duration, Instant};
    ///
    /// let (tx, rx) = channel();
    ///
    /// let t = Instant::now() + Duration::from_millis(400);
    /// tx.send_deadline(1, t).unwrap();
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn send_deadline(&self, msg: T, deadline: Instant) -> Result<(), SendTimeoutError<T>> {
        match &self.flavor {
            SenderFlavor::Array(chan) => chan.send(msg, Some(deadline)),
            SenderFlavor::List(chan) => chan.send(msg, Some(deadline)),
            SenderFlavor::Zero(chan) => chan.send(msg, Some(deadline)),
        }
    }

    /// 如果通道是空的，就返回 `true`。
    ///
    /// 注意：零容量通道永远是空的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc;
    /// use std::thread;
    ///
    /// let (send, _recv) = mpmc::channel();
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
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn is_empty(&self) -> bool {
        match &self.flavor {
            SenderFlavor::Array(chan) => chan.is_empty(),
            SenderFlavor::List(chan) => chan.is_empty(),
            SenderFlavor::Zero(chan) => chan.is_empty(),
        }
    }

    /// 如果通道是满的，就返回 `true`。
    ///
    /// 注意：零容量通道永远是满的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc;
    /// use std::thread;
    ///
    /// let (send, _recv) = mpmc::sync_channel(1);
    ///
    /// let (tx1, tx2) = (send.clone(), send.clone());
    /// assert!(!tx1.is_full());
    ///
    /// let handle = thread::spawn(move || {
    ///     tx2.send(1u8).unwrap();
    /// });
    ///
    /// handle.join().unwrap();
    ///
    /// assert!(tx1.is_full());
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn is_full(&self) -> bool {
        match &self.flavor {
            SenderFlavor::Array(chan) => chan.is_full(),
            SenderFlavor::List(chan) => chan.is_full(),
            SenderFlavor::Zero(chan) => chan.is_full(),
        }
    }

    /// 返回通道里的消息数量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc;
    /// use std::thread;
    ///
    /// let (send, _recv) = mpmc::channel();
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
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn len(&self) -> usize {
        match &self.flavor {
            SenderFlavor::Array(chan) => chan.len(),
            SenderFlavor::List(chan) => chan.len(),
            SenderFlavor::Zero(chan) => chan.len(),
        }
    }

    /// 如果通道是有界的，返回它的容量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc;
    /// use std::thread;
    ///
    /// let (send, _recv) = mpmc::sync_channel(3);
    /// let (tx1, tx2) = (send.clone(), send.clone());
    ///
    /// assert_eq!(tx1.capacity(), Some(3));
    ///
    /// let handle = thread::spawn(move || {
    ///     tx2.send(1u8).unwrap();
    /// });
    ///
    /// handle.join().unwrap();
    ///
    /// assert_eq!(tx1.capacity(), Some(3));
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn capacity(&self) -> Option<usize> {
        match &self.flavor {
            SenderFlavor::Array(chan) => chan.capacity(),
            SenderFlavor::List(chan) => chan.capacity(),
            SenderFlavor::Zero(chan) => chan.capacity(),
        }
    }

    /// 如果这些发送者属于同一个通道，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc;
    ///
    /// let (tx1, _) = mpmc::channel::<i32>();
    /// let (tx2, _) = mpmc::channel::<i32>();
    ///
    /// assert!(tx1.same_channel(&tx1));
    /// assert!(!tx1.same_channel(&tx2));
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn same_channel(&self, other: &Sender<T>) -> bool {
        match (&self.flavor, &other.flavor) {
            (SenderFlavor::Array(a), SenderFlavor::Array(b)) => a == b,
            (SenderFlavor::List(a), SenderFlavor::List(b)) => a == b,
            (SenderFlavor::Zero(a), SenderFlavor::Zero(b)) => a == b,
            _ => false,
        }
    }

    /// 如果通道已经断开连接，就返回 `true`。
    ///
    /// 注意，返回值为 `false` 并不保证通道会
    /// 保持连接状态。通道可能在这个方法返回之后立即断开连接，
    /// 所以之后的 [`Sender::send`] 仍然可能以 [`SendError`] 失败。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc::channel;
    ///
    /// let (tx, rx) = channel::<i32>();
    /// assert!(!tx.is_disconnected());
    /// drop(rx);
    /// assert!(tx.is_disconnected());
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn is_disconnected(&self) -> bool {
        match &self.flavor {
            SenderFlavor::Array(chan) => chan.is_disconnected(),
            SenderFlavor::List(chan) => chan.is_disconnected(),
            SenderFlavor::Zero(chan) => chan.is_disconnected(),
        }
    }
}

#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        unsafe {
            match &self.flavor {
                SenderFlavor::Array(chan) => chan.release(|c| c.disconnect_senders()),
                SenderFlavor::List(chan) => chan.release(|c| c.disconnect_senders()),
                SenderFlavor::Zero(chan) => chan.release(|c| c.disconnect()),
            }
        }
    }
}

#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<T> Clone for Sender<T> {
    fn clone(&self) -> Self {
        let flavor = match &self.flavor {
            SenderFlavor::Array(chan) => SenderFlavor::Array(chan.acquire()),
            SenderFlavor::List(chan) => SenderFlavor::List(chan.acquire()),
            SenderFlavor::Zero(chan) => SenderFlavor::Zero(chan.acquire()),
        };

        Sender { flavor }
    }
}

#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<T> fmt::Debug for Sender<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sender").finish_non_exhaustive()
    }
}

/// Rust 的 [`channel`]（或 [`sync_channel`]）类型的接收端那一半。
/// 不同的线程可以通过克隆这个 [`Receiver`] 来共享它。
///
/// 发送到通道的消息可以用 [`recv`] 取回。
///
/// [`recv`]: Receiver::recv
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// #![feature(mpmc_channel)]
///
/// use std::sync::mpmc::channel;
/// use std::thread;
/// use std::time::Duration;
///
/// let (send, recv) = channel();
///
/// let tx_thread = thread::spawn(move || {
///     send.send("Hello world!").unwrap();
///     thread::sleep(Duration::from_secs(2)); // block for two seconds
///     send.send("Delayed for 2 seconds").unwrap();
/// });
///
/// let (rx1, rx2) = (recv.clone(), recv.clone());
/// let rx_thread_1 = thread::spawn(move || {
///     println!("{}", rx1.recv().unwrap()); // Received immediately
/// });
/// let rx_thread_2 = thread::spawn(move || {
///     println!("{}", rx2.recv().unwrap()); // Received after 2 seconds
/// });
///
/// tx_thread.join().unwrap();
/// rx_thread_1.join().unwrap();
/// rx_thread_2.join().unwrap();
/// ```
#[unstable(feature = "mpmc_channel", issue = "126840")]
#[cfg_attr(not(test), rustc_diagnostic_item = "MpmcReceiver")]
pub struct Receiver<T> {
    flavor: ReceiverFlavor<T>,
}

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
/// #![feature(mpmc_channel)]
///
/// use std::sync::mpmc::channel;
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
#[unstable(feature = "mpmc_channel", issue = "126840")]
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
/// #![feature(mpmc_channel)]
///
/// use std::sync::mpmc::channel;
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
#[unstable(feature = "mpmc_channel", issue = "126840")]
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
/// #![feature(mpmc_channel)]
///
/// use std::sync::mpmc::channel;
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
#[unstable(feature = "mpmc_channel", issue = "126840")]
#[derive(Debug)]
pub struct IntoIter<T> {
    rx: Receiver<T>,
}

#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<'a, T> Iterator for Iter<'a, T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.rx.recv().ok()
    }
}

#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<'a, T> Iterator for TryIter<'a, T> {
    type Item = T;

    fn next(&mut self) -> Option<T> {
        self.rx.try_recv().ok()
    }
}

#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<'a, T> IntoIterator for &'a Receiver<T> {
    type Item = T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<T> Iterator for IntoIter<T> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        self.rx.recv().ok()
    }
}

#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<T> IntoIterator for Receiver<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;

    fn into_iter(self) -> IntoIter<T> {
        IntoIter { rx: self }
    }
}

/// 接收者的变体。
enum ReceiverFlavor<T> {
    /// 基于一个预分配数组的有界通道。
    Array(counter::Receiver<array::Channel<T>>),

    /// 用链表实现的无界通道。
    List(counter::Receiver<list::Channel<T>>),

    /// 零容量通道。
    Zero(counter::Receiver<zero::Channel<T>>),
}

#[unstable(feature = "mpmc_channel", issue = "126840")]
unsafe impl<T: Send> Send for Receiver<T> {}
#[unstable(feature = "mpmc_channel", issue = "126840")]
unsafe impl<T: Send> Sync for Receiver<T> {}

#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<T> UnwindSafe for Receiver<T> {}
#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<T> RefUnwindSafe for Receiver<T> {}

impl<T> Receiver<T> {
    /// 尝试在不阻塞的情况下从通道接收一条消息。
    ///
    /// 这个方法永远不会为了等待数据变得
    /// 可用而阻塞调用者。相反，它总是会立即返回，
    /// 可能带着通道上的待处理数据。（[`std::sync`] 里有关于阻塞的精确
    /// 保证。）
    ///
    /// 如果在零容量通道上调用，只有碰巧在通道另一侧同时
    /// 有一个发送操作时，这个方法才会收到一条消息。
    ///
    /// 这对于在决定阻塞在接收者上之前
    /// 做一种“乐观检查”（optimistic check）很有用。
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
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc::{Receiver, channel};
    ///
    /// let (_, receiver): (_, Receiver<i32>) = channel();
    ///
    /// assert!(receiver.try_recv().is_err());
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn try_recv(&self) -> Result<T, TryRecvError> {
        match &self.flavor {
            ReceiverFlavor::Array(chan) => chan.try_recv(),
            ReceiverFlavor::List(chan) => chan.try_recv(),
            ReceiverFlavor::Zero(chan) => chan.try_recv(),
        }
    }

    /// 尝试在这个接收者上等待一个值，如果
    /// 对应的通道已经挂断，就返回一个错误。
    ///
    /// 如果没有数据
    /// 可用，而且还可以发送更多数据（至少还有一个发送者
    /// 存在），这个函数总是会阻塞当前线程。一旦向对应的 [`Sender`]
    /// 发送了一条消息，这个接收者就会醒来并返回那条消息。
    ///
    /// 如果对应的 [`Sender`] 已经断开了连接，或者它在
    /// 这次调用正在阻塞，这次调用会醒来并返回 [`Err`]，
    /// 表明这个通道上再也不会有消息可以被接收了。
    /// 不过，由于通道是带缓冲的，断开连接之前发送的消息
    /// 仍然会被正常接收。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc;
    /// use std::thread;
    ///
    /// let (send, recv) = mpmc::channel();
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
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc;
    /// use std::thread;
    /// use std::sync::mpmc::RecvError;
    ///
    /// let (send, recv) = mpmc::channel();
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
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn recv(&self) -> Result<T, RecvError> {
        match &self.flavor {
            ReceiverFlavor::Array(chan) => chan.recv(None),
            ReceiverFlavor::List(chan) => chan.recv(None),
            ReceiverFlavor::Zero(chan) => chan.recv(None),
        }
        .map_err(|_| RecvError)
    }

    /// 尝试在这个接收者上等待一个值，如果对应的
    /// 通道已经挂断，或者等待超过了 `timeout`，就返回一个错误。
    ///
    /// 如果没有数据
    /// 可用，而且还可以发送更多数据（至少还有一个发送者
    /// 存在），这个函数总是会阻塞当前线程。一旦向对应的 [`Sender`]
    /// 发送了一条消息，这个接收者就会醒来并返回那条消息。
    ///
    /// 如果对应的 [`Sender`] 已经断开了连接，或者它在
    /// 这次调用正在阻塞时断开了连接，这次调用会醒来并返回 [`Err`]，
    /// 表明这个通道上再也不会有消息可以被接收了。
    /// 不过，由于通道是带缓冲的，断开连接之前发送的消息
    /// 仍然会被正常接收。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 在遇到超时之前成功收到值：
    ///
    /// ```no_run
    /// #![feature(mpmc_channel)]
    ///
    /// use std::thread;
    /// use std::time::Duration;
    /// use std::sync::mpmc;
    ///
    /// let (send, recv) = mpmc::channel();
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
    /// #![feature(mpmc_channel)]
    ///
    /// use std::thread;
    /// use std::time::Duration;
    /// use std::sync::mpmc;
    ///
    /// let (send, recv) = mpmc::channel();
    ///
    /// thread::spawn(move || {
    ///     thread::sleep(Duration::from_millis(800));
    ///     send.send('a').unwrap();
    /// });
    ///
    /// assert_eq!(
    ///     recv.recv_timeout(Duration::from_millis(400)),
    ///     Err(mpmc::RecvTimeoutError::Timeout)
    /// );
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn recv_timeout(&self, timeout: Duration) -> Result<T, RecvTimeoutError> {
        match Instant::now().checked_add(timeout) {
            Some(deadline) => self.recv_deadline(deadline),
            // So far in the future that it's practically the same as waiting indefinitely.
            None => self.recv().map_err(RecvTimeoutError::from),
        }
    }

    /// 尝试在这个接收者上等待一个值，如果对应的
    /// 通道已经挂断，或者到达了 `deadline`，就返回一个错误。
    ///
    /// 如果没有数据
    /// 可用，而且还可以发送更多数据，这个函数总是会阻塞当前线程。一旦
    /// 向对应的 [`Sender`] 发送了一条消息，这个接收者就会醒来
    /// 并返回那条消息。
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
    /// #![feature(mpmc_channel)]
    ///
    /// use std::thread;
    /// use std::time::{Duration, Instant};
    /// use std::sync::mpmc;
    ///
    /// let (send, recv) = mpmc::channel();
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
    /// #![feature(mpmc_channel)]
    ///
    /// use std::thread;
    /// use std::time::{Duration, Instant};
    /// use std::sync::mpmc;
    ///
    /// let (send, recv) = mpmc::channel();
    ///
    /// thread::spawn(move || {
    ///     thread::sleep(Duration::from_millis(800));
    ///     send.send('a').unwrap();
    /// });
    ///
    /// assert_eq!(
    ///     recv.recv_deadline(Instant::now() + Duration::from_millis(400)),
    ///     Err(mpmc::RecvTimeoutError::Timeout)
    /// );
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn recv_deadline(&self, deadline: Instant) -> Result<T, RecvTimeoutError> {
        match &self.flavor {
            ReceiverFlavor::Array(chan) => chan.recv(Some(deadline)),
            ReceiverFlavor::List(chan) => chan.recv(Some(deadline)),
            ReceiverFlavor::Zero(chan) => chan.recv(Some(deadline)),
        }
    }

    /// 返回一个迭代器，它会尝试给出所有待处理的值。
    /// 如果不再有待处理的值，或者通道已经挂断，它会返回 `None`。
    /// 这个迭代器永远不会 [`panic!`]，也
    /// 不会通过等待值来阻塞使用者。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc::channel;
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
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn try_iter(&self) -> TryIter<'_, T> {
        TryIter { rx: self }
    }
}

impl<T> Receiver<T> {
    /// 如果通道是空的，就返回 `true`。
    ///
    /// 注意：零容量通道永远是空的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc;
    /// use std::thread;
    ///
    /// let (send, recv) = mpmc::channel();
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
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn is_empty(&self) -> bool {
        match &self.flavor {
            ReceiverFlavor::Array(chan) => chan.is_empty(),
            ReceiverFlavor::List(chan) => chan.is_empty(),
            ReceiverFlavor::Zero(chan) => chan.is_empty(),
        }
    }

    /// 如果通道是满的，就返回 `true`。
    ///
    /// 注意：零容量通道永远是满的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc;
    /// use std::thread;
    ///
    /// let (send, recv) = mpmc::sync_channel(1);
    ///
    /// assert!(!recv.is_full());
    ///
    /// let handle = thread::spawn(move || {
    ///     send.send(1u8).unwrap();
    /// });
    ///
    /// handle.join().unwrap();
    ///
    /// assert!(recv.is_full());
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn is_full(&self) -> bool {
        match &self.flavor {
            ReceiverFlavor::Array(chan) => chan.is_full(),
            ReceiverFlavor::List(chan) => chan.is_full(),
            ReceiverFlavor::Zero(chan) => chan.is_full(),
        }
    }

    /// 返回通道里的消息数量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc;
    /// use std::thread;
    ///
    /// let (send, recv) = mpmc::channel();
    ///
    /// assert_eq!(recv.len(), 0);
    ///
    /// let handle = thread::spawn(move || {
    ///     send.send(1u8).unwrap();
    /// });
    ///
    /// handle.join().unwrap();
    ///
    /// assert_eq!(recv.len(), 1);
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn len(&self) -> usize {
        match &self.flavor {
            ReceiverFlavor::Array(chan) => chan.len(),
            ReceiverFlavor::List(chan) => chan.len(),
            ReceiverFlavor::Zero(chan) => chan.len(),
        }
    }

    /// 如果通道是有界的，返回它的容量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc;
    /// use std::thread;
    ///
    /// let (send, recv) = mpmc::sync_channel(3);
    ///
    /// assert_eq!(recv.capacity(), Some(3));
    ///
    /// let handle = thread::spawn(move || {
    ///     send.send(1u8).unwrap();
    /// });
    ///
    /// handle.join().unwrap();
    ///
    /// assert_eq!(recv.capacity(), Some(3));
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn capacity(&self) -> Option<usize> {
        match &self.flavor {
            ReceiverFlavor::Array(chan) => chan.capacity(),
            ReceiverFlavor::List(chan) => chan.capacity(),
            ReceiverFlavor::Zero(chan) => chan.capacity(),
        }
    }

    /// 如果这些接收者属于同一个通道，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc;
    ///
    /// let (_, rx1) = mpmc::channel::<i32>();
    /// let (_, rx2) = mpmc::channel::<i32>();
    ///
    /// assert!(rx1.same_channel(&rx1));
    /// assert!(!rx1.same_channel(&rx2));
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn same_channel(&self, other: &Receiver<T>) -> bool {
        match (&self.flavor, &other.flavor) {
            (ReceiverFlavor::Array(a), ReceiverFlavor::Array(b)) => a == b,
            (ReceiverFlavor::List(a), ReceiverFlavor::List(b)) => a == b,
            (ReceiverFlavor::Zero(a), ReceiverFlavor::Zero(b)) => a == b,
            _ => false,
        }
    }

    /// 返回一个迭代器，它会阻塞等待消息，但永远不会
    /// [`panic!`]。当通道挂断时，它会返回 [`None`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc::channel;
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
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn iter(&self) -> Iter<'_, T> {
        Iter { rx: self }
    }

    /// 如果通道已经断开连接，就返回 `true`。
    ///
    /// 注意，返回值为 `false` 并不保证通道会
    /// 保持连接状态。通道可能在这个方法返回之后立即断开连接，
    /// 所以之后的 [`Receiver::recv`] 仍然可能以 [`RecvError`] 失败。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(mpmc_channel)]
    ///
    /// use std::sync::mpmc::channel;
    ///
    /// let (tx, rx) = channel::<i32>();
    /// assert!(!rx.is_disconnected());
    /// drop(tx);
    /// assert!(rx.is_disconnected());
    /// ```
    #[unstable(feature = "mpmc_channel", issue = "126840")]
    pub fn is_disconnected(&self) -> bool {
        match &self.flavor {
            ReceiverFlavor::Array(chan) => chan.is_disconnected(),
            ReceiverFlavor::List(chan) => chan.is_disconnected(),
            ReceiverFlavor::Zero(chan) => chan.is_disconnected(),
        }
    }
}

#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<T> Drop for Receiver<T> {
    fn drop(&mut self) {
        unsafe {
            match &self.flavor {
                ReceiverFlavor::Array(chan) => chan.release(|c| c.disconnect_receivers()),
                ReceiverFlavor::List(chan) => chan.release(|c| c.disconnect_receivers()),
                ReceiverFlavor::Zero(chan) => chan.release(|c| c.disconnect()),
            }
        }
    }
}

#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<T> Clone for Receiver<T> {
    fn clone(&self) -> Self {
        let flavor = match &self.flavor {
            ReceiverFlavor::Array(chan) => ReceiverFlavor::Array(chan.acquire()),
            ReceiverFlavor::List(chan) => ReceiverFlavor::List(chan.acquire()),
            ReceiverFlavor::Zero(chan) => ReceiverFlavor::Zero(chan.acquire()),
        };

        Receiver { flavor }
    }
}

#[unstable(feature = "mpmc_channel", issue = "126840")]
impl<T> fmt::Debug for Receiver<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Receiver").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
