use super::Result;
use super::lifecycle::JoinInner;
use super::thread::Thread;
use crate::fmt;
use crate::sys::{AsInner, IntoInner, thread as imp};

/// 一份拥有所有权的许可，用来 join（等待结束）一个线程，也就是阻塞到它终止为止。
///
/// `JoinHandle` 被丢弃（drop）时，会把关联的线程*分离*出去，这
/// 意味着再也拿不到指向那个线程的句柄，也就没有办法对它 `join`，
/// 也就是没有办法等它结束了。
///
/// 由于平台的限制，这个句柄不能被 [`Clone`]：
/// “join 一个线程”的能力是一份只能由一个人拥有的许可。
///
/// 这个 `struct` 是由 [`thread::spawn`] 函数和
/// [`thread::Builder::spawn`] 方法创建的。
///
/// # <a id="examples"></a>示例
///
/// 用 [`thread::spawn`] 创建线程：
///
/// ```
/// use std::thread;
///
/// let join_handle: thread::JoinHandle<_> = thread::spawn(|| {
///     // some work here
/// });
/// ```
///
/// 用 [`thread::Builder::spawn`] 创建线程：
///
/// ```
/// use std::thread;
///
/// let builder = thread::Builder::new();
///
/// let join_handle: thread::JoinHandle<_> = builder.spawn(|| {
///     // some work here
/// }).unwrap();
/// ```
///
/// 一个线程被分离出去，并且比创建它的线程活得更久：
///
/// ```no_run
/// use std::thread;
/// use std::time::Duration;
///
/// let original_thread = thread::spawn(|| {
///     let _detached_thread = thread::spawn(|| {
///         // Here we sleep to make sure that the first thread returns before.
///         thread::sleep(Duration::from_millis(10));
///         // This will be called, even though the JoinHandle is dropped.
///         println!("♫ Still alive ♫");
///     });
/// });
///
/// original_thread.join().expect("The thread being joined has panicked");
/// println!("Original thread is joined.");
///
/// // We make sure that the new thread has time to run, before the main
/// // thread returns.
///
/// thread::sleep(Duration::from_millis(1000));
/// ```
///
/// [`thread::Builder::spawn`]: super::Builder::spawn
/// [`thread::spawn`]: super::spawn
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(target_os = "teeos", must_use)]
pub struct JoinHandle<T>(pub(super) JoinInner<'static, T>);

#[stable(feature = "joinhandle_impl_send_sync", since = "1.29.0")]
unsafe impl<T> Send for JoinHandle<T> {}
#[stable(feature = "joinhandle_impl_send_sync", since = "1.29.0")]
unsafe impl<T> Sync for JoinHandle<T> {}

impl<T> JoinHandle<T> {
    /// 取出指向底层线程的句柄。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::thread;
    ///
    /// let builder = thread::Builder::new();
    ///
    /// let join_handle: thread::JoinHandle<_> = builder.spawn(|| {
    ///     // some work here
    /// }).unwrap();
    ///
    /// let thread = join_handle.thread();
    /// println!("thread id: {:?}", thread.id());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub fn thread(&self) -> &Thread {
        self.0.thread()
    }

    /// 等待与之关联的线程结束。
    ///
    /// 如果关联的线程已经结束，这个函数会立即返回。
    /// 否则，它会完整地等到线程结束为止，包括等完
    /// 线程的主函数返回之后可能还在运行的所有线程本地变量的析构函数。
    ///
    /// 按照[原子内存顺序][atomic memory orderings]的说法，关联线程的结束
    /// 与这个函数的返回同步（synchronizes with）。换句话说，那个线程
    /// 执行的所有操作，都
    /// [发生在……之前](https://doc.rust-lang.org/nomicon/atomics.html#data-accesses)，也就是早于所有在
    /// `join` 返回之后发生的操作。
    ///
    /// 如果关联的线程 panic（程序报错并中止）了，就会返回 [`Err`]，里面装着传给
    /// [`panic!`] 的参数（不过请看下面的“说明”）。
    ///
    /// [`Err`]: crate::result::Result::Err
    /// [atomic memory orderings]: crate::sync::atomic
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 在某些平台上，如果一个线程试图 join 它自己，
    /// 或者以别的方式可能和正在 join 的线程形成死锁（彼此永远等着对方），这个函数就可能会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::thread;
    ///
    /// let builder = thread::Builder::new();
    ///
    /// let join_handle: thread::JoinHandle<_> = builder.spawn(|| {
    ///     // some work here
    /// }).unwrap();
    /// join_handle.join().expect("Couldn't join on the associated thread");
    /// ```
    ///
    /// # <a id="notes"></a>注意
    ///
    /// 如果一次“外来的”栈回退展开操作（比如 C++ 代码抛出的异常，
    /// 或者用不同的运行时编译或链接的 Rust 代码里的 `panic!`）
    /// 一路展开到线程的根部，进程可能会
    /// 被中止；请看 [`thread::spawn`] 的“说明”。如果进程没有
    /// 被中止，这个函数会返回一个 `Result::Err`，里面装着一个不透明（看不到内部实现）的
    /// 类型。
    ///
    /// [`catch_unwind`]: ../../std/panic/fn.catch_unwind.html
    /// [`thread::spawn`]: super::spawn
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn join(self) -> Result<T> {
        self.0.join()
    }

    /// 检查关联的线程是否已经运行完它的主函数。
    ///
    /// `is_finished` 可以用来实现不阻塞的 join 操作：先检查
    /// `is_finished` 的返回值，如果它返回 `true`，再调用 `join`。这个函数不会阻塞。
    /// 想在等待线程结束时阻塞，请用 [`join`][Self::join]。
    ///
    /// 这个函数可能在线程的主函数返回之后的一小段时间里返回 `true`，
    /// 但此时线程本身其实还没有停止运行。
    /// 具体来说，当线程里线程本地存储的析构函数还在运行时，它就可能返回 `true`。
    /// 不过，由于析构函数一般不会执行阻塞操作，
    /// 所以 [`join`][Self::join] 一般会很快返回：一旦这个函数返回
    /// `true`，它就不会阻塞（停下来等待）明显长的一段时间。
    #[stable(feature = "thread_is_running", since = "1.61.0")]
    pub fn is_finished(&self) -> bool {
        self.0.is_finished()
    }
}

impl<T> AsInner<imp::Thread> for JoinHandle<T> {
    fn as_inner(&self) -> &imp::Thread {
        self.0.as_inner()
    }
}

impl<T> IntoInner<imp::Thread> for JoinHandle<T> {
    fn into_inner(self) -> imp::Thread {
        self.0.into_inner()
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl<T> fmt::Debug for JoinHandle<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JoinHandle").finish_non_exhaustive()
    }
}
