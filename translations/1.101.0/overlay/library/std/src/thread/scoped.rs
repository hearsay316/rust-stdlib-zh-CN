use super::Result;
use super::builder::Builder;
use super::current::current_or_unnamed;
use super::lifecycle::{JoinInner, spawn_unchecked};
use super::thread::Thread;
use crate::marker::PhantomData;
use crate::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use crate::sync::Arc;
use crate::sync::atomic::{Atomic, AtomicBool, AtomicUsize, Ordering};
use crate::{fmt, io};

/// 一个用来在其中创建作用域线程的作用域。
///
/// 详情请看 [`scope`]。
#[stable(feature = "scoped_threads", since = "1.63.0")]
pub struct Scope<'scope, 'env: 'scope> {
    data: Arc<ScopeData>,
    /// 对 'scope 保持不变性（invariant），以确保 'scope 不能被缩小，
    /// 这对保证内存安全（soundness）是必要的。
    ///
    /// 如果没有不变性，这段代码虽然能正常编译，但会不安全（unsound）：
    ///
    /// ```compile_fail,E0373
    /// std::thread::scope(|s| {
    ///     s.spawn(|| {
    ///         let a = String::from("abcd");
    ///         s.spawn(|| println!("{a:?}")); // might run after `a` is dropped
    ///     });
    /// });
    /// ```
    scope: PhantomData<&'scope mut &'scope ()>,
    env: PhantomData<&'env mut &'env ()>,
}

/// 一份拥有所有权的许可，用来 join（等待结束）一个作用域线程，也就是阻塞到它终止为止。
///
/// 详情请看 [`Scope::spawn`]。
#[stable(feature = "scoped_threads", since = "1.63.0")]
pub struct ScopedJoinHandle<'scope, T>(JoinInner<'scope, T>);

pub(super) struct ScopeData {
    num_running_threads: Atomic<usize>,
    a_thread_panicked: Atomic<bool>,
    main_thread: Thread,
}

impl ScopeData {
    pub(super) fn increment_num_running_threads(&self) {
        // We check for 'overflow' with usize::MAX / 2, to make sure there's no
        // chance it overflows to 0, which would result in unsoundness.
        if self.num_running_threads.fetch_add(1, Ordering::Relaxed) > usize::MAX / 2 {
            // This can only reasonably happen by mem::forget()'ing a lot of ScopedJoinHandles.
            self.overflow();
        }
    }

    #[cold]
    fn overflow(&self) {
        self.decrement_num_running_threads(false);
        panic!("too many running threads in thread scope");
    }

    pub(super) fn decrement_num_running_threads(&self, panic: bool) {
        if panic {
            self.a_thread_panicked.store(true, Ordering::Relaxed);
        }
        if self.num_running_threads.fetch_sub(1, Ordering::Release) == 1 {
            self.main_thread.unpark();
        }
    }
}

/// 创建一个用来创建作用域线程的作用域。
///
/// 传给 `scope` 的函数会拿到一个 [`Scope`] 对象，
/// 通过它可以[创建][`Scope::spawn`]作用域线程。
///
/// 和非作用域线程不同，作用域线程可以借用非 `'static` 的数据，
/// 因为作用域保证所有线程都会在作用域结束时被 join（等待结束）。
///
/// 在作用域内创建出来的所有线程，只要没有被手动 join，
/// 都会在这个函数返回之前被自动 join。
/// 不过要注意，join 只会等到这些线程的主函数运行结束；即使
/// 这个函数已经返回，这些线程里线程本地变量的析构函数可能
/// 还在运行。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果被自动 join 的线程里有任何一个发生过 panic（程序报错并中止），这个函数就会 panic。
///
/// 如果你想处理被创建出来的线程里发生的 panic，
/// 请先在作用域结束之前对它们调用 [`join`][ScopedJoinHandle::join]。
///
/// # <a id="example"></a>示例
///
/// ```
/// use std::thread;
///
/// let mut a = vec![1, 2, 3];
/// let mut x = 0;
///
/// thread::scope(|s| {
///     s.spawn(|| {
///         println!("hello from the first scoped thread");
///         // We can borrow `a` here.
///         dbg!(&a);
///     });
///     s.spawn(|| {
///         println!("hello from the second scoped thread");
///         // We can even mutably borrow `x` here,
///         // because no other threads are using it.
///         x += a[0] + a[2];
///     });
///     println!("hello from the main thread");
/// });
///
/// // After the scope, we can modify and access our variables again:
/// a.push(4);
/// assert_eq!(x, a.len());
/// ```
///
/// # <a id="lifetimes"></a>生命周期
///
/// 作用域线程涉及两个生命周期：`'scope` 和 `'env`。
///
/// `'scope` 这个生命周期代表作用域本身存活的时间。
/// 也就是说：在这段时间里可以创建新的作用域线程，
/// 而且这些线程在这段时间里可能还在运行。
/// 这个生命周期一结束，所有作用域线程都已经被 join（等待结束）过了。
/// 这个生命周期从 `scope` 函数内部开始，在 `f`（传给 `scope` 的参数）开始执行之前。
/// 它在 `f` 返回、并且所有作用域线程都被 join 之后结束，但在 `scope` 返回之前。
///
/// `'env` 这个生命周期代表“被作用域线程借用的东西”能活多久。
/// 这个生命周期必须比对 `scope` 的这次调用活得更久，所以不能比 `'scope` 短。
/// 它可以刚好只覆盖对 `scope` 的这次调用，也就是说，任何比这次调用活得久的东西，
/// 比如紧挨着作用域之前定义的局部变量，都可以被作用域线程借用。
///
/// `'env: 'scope` 这个约束是 `Scope` 类型定义的一部分。
#[track_caller]
#[stable(feature = "scoped_threads", since = "1.63.0")]
pub fn scope<'env, F, T>(f: F) -> T
where
    F: for<'scope> FnOnce(&'scope Scope<'scope, 'env>) -> T,
{
    // We put the `ScopeData` into an `Arc` so that other threads can finish their
    // `decrement_num_running_threads` even after this function returns.
    let scope = Scope {
        data: Arc::new(ScopeData {
            num_running_threads: AtomicUsize::new(0),
            main_thread: current_or_unnamed(),
            a_thread_panicked: AtomicBool::new(false),
        }),
        env: PhantomData,
        scope: PhantomData,
    };

    // Run `f`, but catch panics so we can make sure to wait for all the threads to join.
    let result = catch_unwind(AssertUnwindSafe(|| f(&scope)));

    // Wait until all the threads are finished.
    while scope.data.num_running_threads.load(Ordering::Acquire) != 0 {
        // SAFETY: this is the main thread, the handle belongs to us.
        unsafe { scope.data.main_thread.park() };
    }

    // Throw any panic from `f`, or the return value of `f` if no thread panicked.
    match result {
        Err(e) => resume_unwind(e),
        Ok(_) if scope.data.a_thread_panicked.load(Ordering::Relaxed) => {
            panic!("a scoped thread panicked")
        }
        Ok(result) => result,
    }
}

impl<'scope, 'env> Scope<'scope, 'env> {
    /// 在一个作用域内创建一个新线程，并返回它的 [`ScopedJoinHandle`]。
    ///
    /// 和普通（非作用域）线程不同，用这个函数创建的线程可以
    /// 借用作用域之外的非 `'static` 数据。更多信息请看 [`scope`] 的
    /// 文档。
    ///
    /// join 句柄提供了一个 [`join`] 方法，可以用来等待被创建出来的
    /// 线程结束。如果被创建出来的线程 panic（程序报错并中止）了，[`join`] 会返回一个 [`Err`]，
    /// 里面装着 panic 的载荷（payload）。
    ///
    /// 如果 join 句柄被丢弃（drop），那么在作用域结束时，被创建出来的线程会被隐式地 join（等待结束）。
    /// 在这种情况下，如果被创建出来的线程 panic（程序报错并中止）了，[`scope`]
    /// 会在所有线程都被 join 之后跟着 panic。
    ///
    /// 这个函数用 [`Builder`] 的默认参数创建线程。
    /// 想指定新线程的栈大小或者名字，请用 [`Builder::spawn_scoped`]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果操作系统创建线程失败，就会 panic（程序报错并中止）；请改用 [`Builder::spawn_scoped`]，
    /// 它能让你从这类错误中恢复。
    ///
    /// [`join`]: ScopedJoinHandle::join
    #[stable(feature = "scoped_threads", since = "1.63.0")]
    pub fn spawn<F, T>(&'scope self, f: F) -> ScopedJoinHandle<'scope, T>
    where
        F: FnOnce() -> T + Send + 'scope,
        T: Send + 'scope,
    {
        Builder::new().spawn_scoped(self, f).expect("failed to spawn thread")
    }
}

impl Builder {
    /// 用通过这个 `Builder` 设置好的各项设置，创建一个新的作用域线程。
    ///
    /// 和 [`Scope::spawn`] 不同，这个方法返回一个 [`io::Result`]，
    /// 以便捕捉在操作系统层面创建线程时的任何失败。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果设置了线程名，而名字里含有空字符（null 字节），就会 panic（程序报错并中止）。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// use std::thread;
    ///
    /// let mut a = vec![1, 2, 3];
    /// let mut x = 0;
    ///
    /// thread::scope(|s| {
    ///     thread::Builder::new()
    ///         .name("first".to_string())
    ///         .spawn_scoped(s, ||
    ///     {
    ///         println!("hello from the {:?} scoped thread", thread::current().name());
    ///         // We can borrow `a` here.
    ///         dbg!(&a);
    ///     })
    ///     .unwrap();
    ///     thread::Builder::new()
    ///         .name("second".to_string())
    ///         .spawn_scoped(s, ||
    ///     {
    ///         println!("hello from the {:?} scoped thread", thread::current().name());
    ///         // We can even mutably borrow `x` here,
    ///         // because no other threads are using it.
    ///         x += a[0] + a[2];
    ///     })
    ///     .unwrap();
    ///     println!("hello from the main thread");
    /// });
    ///
    /// // After the scope, we can modify and access our variables again:
    /// a.push(4);
    /// assert_eq!(x, a.len());
    /// ```
    #[stable(feature = "scoped_threads", since = "1.63.0")]
    pub fn spawn_scoped<'scope, 'env, F, T>(
        self,
        scope: &'scope Scope<'scope, 'env>,
        f: F,
    ) -> io::Result<ScopedJoinHandle<'scope, T>>
    where
        F: FnOnce() -> T + Send + 'scope,
        T: Send + 'scope,
    {
        let Builder { name, stack_size, no_hooks } = self;
        Ok(ScopedJoinHandle(unsafe {
            spawn_unchecked(name, stack_size, no_hooks, Some(scope.data.clone()), f)
        }?))
    }
}

impl<'scope, T> ScopedJoinHandle<'scope, T> {
    /// 取出指向底层线程的句柄。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::thread;
    ///
    /// thread::scope(|s| {
    ///     let t = s.spawn(|| {
    ///         println!("hello");
    ///     });
    ///     println!("thread id: {:?}", t.thread().id());
    /// });
    /// ```
    #[must_use]
    #[stable(feature = "scoped_threads", since = "1.63.0")]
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
    /// 与这个函数的返回同步（synchronizes with）。
    /// 换句话说，那个线程执行的所有操作，都
    /// [happen before（发生在……之前）](https://doc.rust-lang.org/nomicon/atomics.html#data-accesses)
    /// 在 `join` 返回之后发生的所有操作。
    ///
    /// 如果关联的线程 panic（程序报错并中止）了，就返回 [`Err`]，里面带着 panic 的载荷（payload）。
    ///
    /// [atomic memory orderings]: crate::sync::atomic
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::thread;
    ///
    /// thread::scope(|s| {
    ///     let t = s.spawn(|| {
    ///         panic!("oh no");
    ///     });
    ///     assert!(t.join().is_err());
    /// });
    /// ```
    #[stable(feature = "scoped_threads", since = "1.63.0")]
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
    #[stable(feature = "scoped_threads", since = "1.63.0")]
    pub fn is_finished(&self) -> bool {
        self.0.is_finished()
    }
}

#[stable(feature = "scoped_threads", since = "1.63.0")]
impl fmt::Debug for Scope<'_, '_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scope")
            .field("num_running_threads", &self.data.num_running_threads.load(Ordering::Relaxed))
            .field("a_thread_panicked", &self.data.a_thread_panicked.load(Ordering::Relaxed))
            .field("main_thread", &self.data.main_thread)
            .finish_non_exhaustive()
    }
}

#[stable(feature = "scoped_threads", since = "1.63.0")]
impl<'scope, T> fmt::Debug for ScopedJoinHandle<'scope, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScopedJoinHandle").finish_non_exhaustive()
    }
}
