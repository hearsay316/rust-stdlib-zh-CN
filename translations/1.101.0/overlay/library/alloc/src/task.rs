#![stable(feature = "wake_trait", since = "1.51.0")]

//! 用来处理异步任务（可以先暂停、以后再接着执行的任务）的类型和 trait（规定类型需要提供哪些能力的约定）。
//!
//! **注意**：这个模块里有一些类型，只在支持对指针进行原子（整个操作一次完成，不会只做一半）
//! 读取和写入的平台上可用。
//! 这一点可以在编译时用
//! `#[cfg(target_has_atomic = "ptr")]` 来检测。

use core::mem::ManuallyDrop;
#[cfg(target_has_atomic = "ptr")]
use core::task::Waker;
use core::task::{LocalWaker, RawWaker, RawWakerVTable};

use crate::rc::Rc;
#[cfg(target_has_atomic = "ptr")]
use crate::sync::Arc;

/// 在执行器（负责运行任务的部件）上唤醒某个任务的实现。
///
/// 这个 trait 可以用来创建 [`Waker`]（用来唤醒任务的对象）。执行器可以为某个类型实现
/// 这个 trait，再用它构造一个 [`Waker`]，
/// 把它交给在这个执行器上运行的任务。
///
/// 有一种内存安全（不会因为用错内存而出错）、用起来也更顺手的做法，可以用来代替构造
/// [`RawWaker`]，那就是这个 trait。它支持一种常见的执行器设计：把用来
/// 唤醒任务的数据存放在一个 [`Arc`] 里。不过有些执行器没法用这个 API，尤其是
/// 嵌入式系统（运行在小设备上的系统）上的那些。正因为如此，才需要 [`RawWaker`]，
/// 它是给这些系统准备的另一种选择。
///
/// 如果某个类型 `W` 实现了这个 trait，想用它来构造 [`Waker`]，
/// 可以先把它装进 [`Arc<W>`](Arc)，再对它调用 `Waker::from()`。
/// 用同样的方法也可以把它转成 [`RawWaker`]。
///
/// <!-- 理想情况下，我们会链接到 `From` 的那个实现，但 rustdoc 不会在
///      `alloc` 里为它生成任何页面，因为 `alloc` 既没有定义，也没有重新导出（原样转手拿出来）`From` 或 `Waker`；而且我们也不能
///      链接 ../../std/task/struct.Waker.html#impl-From%3CArc%3CW,+Global%3E%3E-for-Waker，
///      否则会在 CI（持续集成，自动检查代码的服务）里触发链接检查错误。 -->
///
/// # <a id="memory-ordering"></a>内存顺序
///
/// 为了避免漏掉唤醒（任务该被叫醒却没被叫醒），所有执行器都必须遵守 [`Waker::wake`] 的文档里说明的要求。
///
/// # <a id="examples"></a>示例
///
/// 一个基本的 `block_on` 函数：它接收一个 future（代表一项异步任务，结果要到以后才拿得到），并让它在
/// 当前线程上一直运行到完成。
///
/// **注意：**这个示例为了简单而牺牲了正确性。要防止
/// 死锁（各方互相等待，谁也动不了），正式产品级的实现还需要处理
/// 中途调用 `thread::unpark` 的情况，以及嵌套调用的情况。
///
/// ```rust
/// use std::future::Future;
/// use std::sync::Arc;
/// use std::task::{Context, Poll, Wake};
/// use std::thread::{self, Thread};
/// use core::pin::pin;
///
/// /// A waker that wakes up the current thread when called.
/// struct ThreadWaker(Thread);
///
/// impl Wake for ThreadWaker {
///     fn wake(self: Arc<Self>) {
///         self.0.unpark();
///     }
/// }
///
/// /// Run a future to completion on the current thread.
/// fn block_on<T>(fut: impl Future<Output = T>) -> T {
///     // Pin the future so it can be polled.
///     let mut fut = pin!(fut);
///
///     // Create a new context to be passed to the future.
///     let t = thread::current();
///     let waker = Arc::new(ThreadWaker(t)).into();
///     let mut cx = Context::from_waker(&waker);
///
///     // Run the future to completion.
///     loop {
///         match fut.as_mut().poll(&mut cx) {
///             Poll::Ready(res) => return res,
///             Poll::Pending => thread::park(),
///         }
///     }
/// }
///
/// block_on(async {
///     println!("Hi from inside a future!");
/// });
/// ```
#[cfg(target_has_atomic = "ptr")]
#[stable(feature = "wake_trait", since = "1.51.0")]
#[rustc_diagnostic_item = "Wake"]
pub trait Wake {
    /// 唤醒这个任务。
    #[stable(feature = "wake_trait", since = "1.51.0")]
    fn wake(self: Arc<Self>);

    /// 唤醒这个任务，但不消耗唤醒器。
    ///
    /// 如果执行器支持一种开销更小的唤醒方式，又不需要消耗
    /// 唤醒器，就应该重写这个方法（换成自己的实现）。默认情况下，它会克隆
    /// [`Arc`]，再对克隆出来的那一份调用 [`wake`]。
    ///
    /// [`wake`]: Wake::wake
    #[stable(feature = "wake_trait", since = "1.51.0")]
    fn wake_by_ref(self: &Arc<Self>) {
        self.clone().wake();
    }
}
#[cfg(target_has_atomic = "ptr")]
#[stable(feature = "wake_trait", since = "1.51.0")]
impl<W: Wake + Send + Sync + 'static> From<Arc<W>> for Waker {
    /// 把一个实现了 [`Wake`] 的类型当作 `Waker` 使用。
    ///
    /// 这个转换不会在堆（按需申请内存的区域）上分配内存，也不会做原子（整个操作一次完成，不会只做一半）操作。
    fn from(waker: Arc<W>) -> Waker {
        // SAFETY: This is safe because raw_waker safely constructs
        // a RawWaker from Arc<W>.
        unsafe { Waker::from_raw(raw_waker(waker)) }
    }
}
#[cfg(target_has_atomic = "ptr")]
#[stable(feature = "wake_trait", since = "1.51.0")]
impl<W: Wake + Send + Sync + 'static> From<Arc<W>> for RawWaker {
    /// 把一个实现了 `Wake` 的类型当作 `RawWaker` 使用。
    ///
    /// 这个转换不会在堆（按需申请内存的区域）上分配内存，也不会做原子（整个操作一次完成，不会只做一半）操作。
    fn from(waker: Arc<W>) -> RawWaker {
        raw_waker(waker)
    }
}

/// 把一个闭包（可以当作值传来传去的函数）转成 [`Waker`]。
///
/// 每次唤醒这个唤醒器时，都会调用这个闭包。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(waker_fn)]
/// use std::task::waker_fn;
///
/// let waker = waker_fn(|| println!("woken"));
///
/// waker.wake_by_ref(); // Prints "woken".
/// waker.wake();        // Prints "woken".
/// ```
#[cfg(target_has_atomic = "ptr")]
#[unstable(feature = "waker_fn", issue = "149580")]
pub fn waker_fn<F: Fn() + Send + Sync + 'static>(f: F) -> Waker {
    struct WakeFn<F> {
        f: F,
    }

    impl<F> Wake for WakeFn<F>
    where
        F: Fn(),
    {
        fn wake(self: Arc<Self>) {
            (self.f)()
        }

        fn wake_by_ref(self: &Arc<Self>) {
            (self.f)()
        }
    }

    Waker::from(Arc::new(WakeFn { f }))
}

// NB: This private function for constructing a RawWaker is used, rather than
// inlining this into the `From<Arc<W>> for RawWaker` impl, to ensure that
// the safety of `From<Arc<W>> for Waker` does not depend on the correct
// trait dispatch - instead both impls call this function directly and
// explicitly.
#[cfg(target_has_atomic = "ptr")]
#[inline(always)]
fn raw_waker<W: Wake + Send + Sync + 'static>(waker: Arc<W>) -> RawWaker {
    // Increment the reference count of the arc to clone it.
    //
    // The #[inline(always)] is to ensure that raw_waker and clone_waker are
    // always generated in the same code generation unit as one another, and
    // therefore that the structurally identical const-promoted RawWakerVTable
    // within both functions is deduplicated at LLVM IR code generation time.
    // This allows optimizing Waker::will_wake to a single pointer comparison of
    // the vtable pointers, rather than comparing all four function pointers
    // within the vtables.
    #[inline(always)]
    unsafe fn clone_waker<W: Wake + Send + Sync + 'static>(waker: *const ()) -> RawWaker {
        // ignore-tidy-undocumented-unsafe
        unsafe { Arc::increment_strong_count(waker as *const W) };
        RawWaker::new(
            waker,
            &RawWakerVTable::new(clone_waker::<W>, wake::<W>, wake_by_ref::<W>, drop_waker::<W>),
        )
    }

    // Wake by value, moving the Arc into the Wake::wake function
    unsafe fn wake<W: Wake + Send + Sync + 'static>(waker: *const ()) {
        // ignore-tidy-undocumented-unsafe
        let waker = unsafe { Arc::from_raw(waker as *const W) };
        <W as Wake>::wake(waker);
    }

    // Wake by reference, wrap the waker in ManuallyDrop to avoid dropping it
    unsafe fn wake_by_ref<W: Wake + Send + Sync + 'static>(waker: *const ()) {
        // ignore-tidy-undocumented-unsafe
        let waker = unsafe { ManuallyDrop::new(Arc::from_raw(waker as *const W)) };
        <W as Wake>::wake_by_ref(&waker);
    }

    // Decrement the reference count of the Arc on drop
    unsafe fn drop_waker<W: Wake + Send + Sync + 'static>(waker: *const ()) {
        // ignore-tidy-undocumented-unsafe
        unsafe { Arc::decrement_strong_count(waker as *const W) };
    }

    RawWaker::new(
        Arc::into_raw(waker) as *const (),
        &RawWakerVTable::new(clone_waker::<W>, wake::<W>, wake_by_ref::<W>, drop_waker::<W>),
    )
}

/// 一个和 `Wake` 类似的 trait，只不过它用来构造 `LocalWaker`。
///
/// 这个 API 的用法和 `Wake` 完全一样，
/// 只不过它用的是 `Rc` 而不是 `Arc`，
/// 得到的结果是 `LocalWaker`，而不是 `Waker`。
///
/// 用 `LocalWaker` 而不用 `Waker` 的好处是：它允许本地的唤醒器
/// 持有没有实现 `Send` 和 `Sync` 的数据。此外，它还省去了
/// 对 `Arc::clone` 的调用，而这种调用需要做原子同步（靠原子操作来协调各个线程）。
///
///
/// # <a id="examples"></a>示例
///
/// 这是一个简化过的示例，里面有 `spawn` 和 `block_on` 两个函数。`spawn` 函数
/// 用来把新任务压入运行队列（等待运行的任务排成的队），而 block on 函数会把它们取出来，
/// 并轮询（调用任务，询问它是否完成）它们。当一个任务被唤醒时，它会把自己放回运行队列，等着让
/// 执行器来轮询。
///
/// **注意：**这个示例为了简单而牺牲了正确性。真实的示例会把轮询调用和下面这种调用交错进行：
/// 调用 io reactor（负责等待输入输出事件的部件）来等待事件，而不是在一个循环里不停地空转。
///
/// ```rust
/// #![feature(local_waker)]
/// use std::task::{LocalWake, ContextBuilder, LocalWaker, Waker};
/// use std::future::Future;
/// use std::pin::Pin;
/// use std::rc::Rc;
/// use std::cell::RefCell;
/// use std::collections::VecDeque;
///
///
/// thread_local! {
///     // A queue containing all tasks ready to do progress
///     static RUN_QUEUE: RefCell<VecDeque<Rc<Task>>> = RefCell::default();
/// }
///
/// type BoxedFuture = Pin<Box<dyn Future<Output = ()>>>;
///
/// struct Task(RefCell<BoxedFuture>);
///
/// impl LocalWake for Task {
///     fn wake(self: Rc<Self>) {
///         RUN_QUEUE.with_borrow_mut(|queue| {
///             queue.push_back(self)
///         })
///     }
/// }
///
/// fn spawn<F>(future: F)
/// where
///     F: Future<Output=()> + 'static + Send + Sync
/// {
///     let task = RefCell::new(Box::pin(future));
///     RUN_QUEUE.with_borrow_mut(|queue| {
///         queue.push_back(Rc::new(Task(task)));
///     });
/// }
///
/// fn block_on<F>(future: F)
/// where
///     F: Future<Output=()> + 'static + Sync + Send
/// {
///     spawn(future);
///     loop {
///         let Some(task) = RUN_QUEUE.with_borrow_mut(|queue| queue.pop_front()) else {
///             // we exit, since there are no more tasks remaining on the queue
///             return;
///         };
///
///         // cast the Rc<Task> into a `LocalWaker`
///         let local_waker: LocalWaker = task.clone().into();
///         // Build the context using `ContextBuilder`
///         let mut cx = ContextBuilder::from_waker(Waker::noop())
///             .local_waker(&local_waker)
///             .build();
///
///         // Poll the task
///         let _ = task.0
///             .borrow_mut()
///             .as_mut()
///             .poll(&mut cx);
///     }
/// }
///
/// block_on(async {
///     println!("hello world");
/// });
/// ```
///
#[unstable(feature = "local_waker", issue = "118959")]
pub trait LocalWake {
    /// 唤醒这个任务。
    #[unstable(feature = "local_waker", issue = "118959")]
    fn wake(self: Rc<Self>);

    /// 唤醒这个任务，但不消耗这个本地唤醒器。
    ///
    /// 如果执行器支持一种开销更小的唤醒方式，又不需要消耗
    /// 唤醒器，就应该重写这个方法（换成自己的实现）。默认情况下，它会克隆
    /// [`Rc`]，再对克隆出来的那一份调用 [`wake`]。
    ///
    /// [`wake`]: LocalWaker::wake
    #[unstable(feature = "local_waker", issue = "118959")]
    fn wake_by_ref(self: &Rc<Self>) {
        self.clone().wake();
    }
}

#[unstable(feature = "local_waker", issue = "118959")]
impl<W: LocalWake + 'static> From<Rc<W>> for LocalWaker {
    /// 把一个实现了 `Wake` 的类型当作 `LocalWaker` 使用。
    ///
    /// 这个转换不会在堆（按需申请内存的区域）上分配内存，也不会做原子（整个操作一次完成，不会只做一半）操作。
    fn from(waker: Rc<W>) -> LocalWaker {
        // SAFETY: This is safe because raw_waker safely constructs
        // a RawWaker from Rc<W>.
        unsafe { LocalWaker::from_raw(local_raw_waker(waker)) }
    }
}
#[allow(ineffective_unstable_trait_impl)]
#[unstable(feature = "local_waker", issue = "118959")]
impl<W: LocalWake + 'static> From<Rc<W>> for RawWaker {
    /// 把一个实现了 `Wake` 的类型当作 `RawWaker` 使用。
    ///
    /// 这个转换不会在堆（按需申请内存的区域）上分配内存，也不会做原子（整个操作一次完成，不会只做一半）操作。
    fn from(waker: Rc<W>) -> RawWaker {
        local_raw_waker(waker)
    }
}

/// 把一个闭包（可以当作值传来传去的函数）转成 [`LocalWaker`]。
///
/// 每次唤醒这个本地唤醒器时，都会调用这个闭包。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(local_waker)]
/// #![feature(waker_fn)]
/// use std::task::local_waker_fn;
///
/// let waker = local_waker_fn(|| println!("woken"));
///
/// waker.wake_by_ref(); // Prints "woken".
/// waker.wake();        // Prints "woken".
/// ```
// #[unstable(feature = "local_waker", issue = "118959")]
#[unstable(feature = "waker_fn", issue = "149580")]
pub fn local_waker_fn<F: Fn() + Send + Sync + 'static>(f: F) -> LocalWaker {
    struct LocalWakeFn<F> {
        f: F,
    }

    impl<F> LocalWake for LocalWakeFn<F>
    where
        F: Fn(),
    {
        fn wake(self: Rc<Self>) {
            (self.f)()
        }

        fn wake_by_ref(self: &Rc<Self>) {
            (self.f)()
        }
    }

    LocalWaker::from(Rc::new(LocalWakeFn { f }))
}

// NB: This private function for constructing a RawWaker is used, rather than
// inlining this into the `From<Rc<W>> for RawWaker` impl, to ensure that
// the safety of `From<Rc<W>> for Waker` does not depend on the correct
// trait dispatch - instead both impls call this function directly and
// explicitly.
#[inline(always)]
fn local_raw_waker<W: LocalWake + 'static>(waker: Rc<W>) -> RawWaker {
    // Increment the reference count of the Rc to clone it.
    //
    // Refer to the comment on raw_waker's clone_waker regarding why this is
    // always inline.
    #[inline(always)]
    unsafe fn clone_waker<W: LocalWake + 'static>(waker: *const ()) -> RawWaker {
        // ignore-tidy-undocumented-unsafe
        unsafe { Rc::increment_strong_count(waker as *const W) };
        RawWaker::new(
            waker,
            &RawWakerVTable::new(clone_waker::<W>, wake::<W>, wake_by_ref::<W>, drop_waker::<W>),
        )
    }

    // Wake by value, moving the Rc into the LocalWake::wake function
    unsafe fn wake<W: LocalWake + 'static>(waker: *const ()) {
        // ignore-tidy-undocumented-unsafe
        let waker = unsafe { Rc::from_raw(waker as *const W) };
        <W as LocalWake>::wake(waker);
    }

    // Wake by reference, wrap the waker in ManuallyDrop to avoid dropping it
    unsafe fn wake_by_ref<W: LocalWake + 'static>(waker: *const ()) {
        // ignore-tidy-undocumented-unsafe
        let waker = unsafe { ManuallyDrop::new(Rc::from_raw(waker as *const W)) };
        <W as LocalWake>::wake_by_ref(&waker);
    }

    // Decrement the reference count of the Rc on drop
    unsafe fn drop_waker<W: LocalWake + 'static>(waker: *const ()) {
        // ignore-tidy-undocumented-unsafe
        unsafe { Rc::decrement_strong_count(waker as *const W) };
    }

    RawWaker::new(
        Rc::into_raw(waker) as *const (),
        &RawWakerVTable::new(clone_waker::<W>, wake::<W>, wake_by_ref::<W>, drop_waker::<W>),
    )
}
