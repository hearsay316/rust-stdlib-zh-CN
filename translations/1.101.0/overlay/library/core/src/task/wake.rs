#![stable(feature = "futures_api", since = "1.36.0")]

use crate::any::Any;
use crate::marker::PhantomData;
use crate::mem::{ManuallyDrop, transmute};
use crate::panic::AssertUnwindSafe;
use crate::{fmt, ptr};

/// `RawWaker` 让任务执行器（executor）的实现者可以创建一个 [`Waker`]
/// 或一个 [`LocalWaker`]，它们提供定制过的唤醒行为。
///
/// 它由一个数据指针和一个[虚函数表（vtable）][vtable]组成，
/// 虚函数表决定了 `RawWaker` 的行为。
///
/// 使用 `RawWaker` 是不安全的。
/// 实现 [`Wake`] trait 是一种安全的替代方案，但它需要分配内存。
///
/// [vtable]: https://en.wikipedia.org/wiki/Virtual_method_table
/// [`Wake`]: ../../alloc/task/trait.Wake.html
#[derive(PartialEq, Debug)]
#[stable(feature = "futures_api", since = "1.36.0")]
pub struct RawWaker {
    /// 一个数据指针，可以用来按照执行器的需要存储任意的数据。
    /// 它可以是比如一个类型被擦除的指针，指向一个 `Arc`，
    /// 而被指向的那个对象和这个任务相关联。
    /// 这个字段的值会作为第一个参数传给
    /// vtable 里的所有函数。
    data: *const (),
    /// 虚函数表，它决定了这个 waker 的行为。
    vtable: &'static RawWakerVTable,
}

impl RawWaker {
    /// 用给定的 `data` 指针和 `vtable` 创建一个新的 `RawWaker`。
    ///
    /// `data` 指针可以用来按照执行器的需要存储任意的数据。
    /// 它可以是比如一个类型被擦除的指针，指向一个 `Arc`，
    /// 而被指向的那个对象和这个任务相关联。
    /// 这个指针的值会作为第一个参数传给
    /// `vtable` 里的所有函数。
    ///
    /// 重要的是要考虑到，`data` 指针必须指向一个
    /// 线程安全的类型，比如 `Arc<T: Send + Sync>`
    /// 用它来构造 [`Waker`] 的时候。这个限制在下面这种情况下会被取消：
    /// 构造的是一个 [`LocalWaker`]，它允许使用没有实现
    /// <code>[Send] + [Sync]</code> 的类型，比如 `Rc<T>`。
    ///
    /// `vtable` 决定了一个 `Waker` 的行为，这个 waker 是由一个
    /// `RawWaker` 创建的。对 `Waker` 的每个操作，都会调用
    /// 底层 `RawWaker` 的 `vtable` 里对应的函数。
    #[inline]
    #[rustc_promotable]
    #[stable(feature = "futures_api", since = "1.36.0")]
    #[rustc_const_stable(feature = "futures_api", since = "1.36.0")]
    #[must_use]
    pub const fn new(data: *const (), vtable: &'static RawWakerVTable) -> RawWaker {
        RawWaker { data, vtable }
    }

    #[stable(feature = "noop_waker", since = "1.85.0")]
    const NOOP: RawWaker = {
        const VTABLE: RawWakerVTable = RawWakerVTable::new(
            // Cloning just returns a new no-op raw waker
            |_| RawWaker::NOOP,
            // `wake` does nothing
            |_| {},
            // `wake_by_ref` does nothing
            |_| {},
            // Dropping does nothing as we don't allocate anything
            |_| {},
        );
        RawWaker::new(ptr::null(), &VTABLE)
    };
}

/// 一个虚函数表（vtable），它指定了
/// 一个 [`RawWaker`] 的行为。
///
/// 传给 vtable 里所有函数的指针，是 `data` 指针，
/// 它来自外层的 [`RawWaker`] 对象。
///
/// 这个结构里的函数，只打算用在一个 `data`
/// 指针上：它属于一个正确构造出来的 [`RawWaker`] 对象，并且是在
/// [`RawWaker`] 的实现内部被调用。用任何其他的
/// `data` 指针调用其中任何一个函数都会导致未定义行为。
///
/// 注意，虽然这个类型实现了 `PartialEq`，但比较函数指针（因此比较
/// 像这样含有函数指针的结构体）是不可靠的：指向同一个函数的指针可能比较出不相等
/// （因为函数会在多个代码生成单元里被复制），而
/// 指向*不同*函数的指针却可能比较出相等（因为完全相同的函数在
/// 同一个代码生成单元内部可能会被去重）。
///
/// 这个结构保证至少按 8 字节对齐。
///
/// # <a id="thread-safety"></a>线程安全
/// 如果这个 [`RawWaker`] 会被用来构造一个 [`Waker`]，那么
/// 这些函数必须全部是线程安全的（尽管 [`RawWaker`] 是
/// <code>\![Send] + \![Sync]</code>）。这是因为 [`Waker`] 是 <code>[Send] + [Sync]</code>，
/// 它可能被移动到任意的线程上，或者通过 `&` 引用来调用。例如，
/// 这意味着如果 `clone` 和 `drop` 函数管理着一个引用计数，
/// 它们就必须用原子的方式来做。
///
/// 不过，如果这个 [`RawWaker`] 会被用来构造一个 [`LocalWaker`]，那么
/// 这些函数就不需要是线程安全的。这意味着 <code>\![Send] + \![Sync]</code> 的
///  数据可以存储在数据指针里，引用计数也不需要任何原子的
/// 同步。这是因为 [`LocalWaker`] 本身就不是线程安全的，所以它不能
/// 被发送到其他线程。
#[stable(feature = "futures_api", since = "1.36.0")]
#[allow(unpredictable_function_pointer_comparisons)]
#[derive(PartialEq, Copy, Clone, Debug)]
// For bit-stuffing pointers we guarantee align >= 8.
#[repr(align(8))]
pub struct RawWakerVTable {
    /// 当 [`RawWaker`] 被克隆时，这个函数会被调用，例如当
    /// 存放这个 [`RawWaker`] 的 [`Waker`] 被克隆的时候。
    ///
    /// 这个函数的实现必须保留所有的资源，这些资源是
    /// 这个额外的 [`RawWaker`] 实例以及它关联的任务
    /// 所需要的。在得到的 [`RawWaker`] 上调用 `wake`，应该
    /// 唤醒原来那个 [`RawWaker`] 本来会唤醒的同一个任务。
    clone: unsafe fn(*const ()) -> RawWaker,

    /// 当在 [`Waker`] 上调用 `wake` 时，这个函数会被调用。
    /// 它必须唤醒和这个 [`RawWaker`] 相关联的任务。
    ///
    /// 这个函数的实现必须确保释放所有的
    /// 资源，这些资源是和这个 [`RawWaker`] 实例
    /// 以及它关联的任务相关联的。
    wake: unsafe fn(*const ()),

    /// 当在 [`Waker`] 上调用 `wake_by_ref` 时，这个函数会被调用。
    /// 它必须唤醒和这个 [`RawWaker`] 相关联的任务。
    ///
    /// 这个函数和 `wake` 类似，但不能消费（拿走）提供给它的数据
    /// 指针。
    wake_by_ref: unsafe fn(*const ()),

    /// 当一个 [`Waker`] 被 drop 时，这个函数会被调用。
    ///
    /// 这个函数的实现必须确保释放所有的
    /// 资源，这些资源是和这个 [`RawWaker`] 实例
    /// 以及它关联的任务相关联的。
    drop: unsafe fn(*const ()),
}

impl RawWakerVTable {
    /// 创建一个新的 `RawWakerVTable`，使用给定的 `clone`、`wake`、
    /// `wake_by_ref` 和 `drop` 函数。
    ///
    /// 如果这个 [`RawWaker`] 会被用来构造一个 [`Waker`]，那么
    /// 这些函数必须全部是线程安全的（尽管 [`RawWaker`] 是
    /// <code>\![Send] + \![Sync]</code>）。这是因为 [`Waker`] 是 <code>[Send] + [Sync]</code>，
    /// 它可能被移动到任意的线程上，或者通过 `&` 引用来调用。例如，
    /// 这意味着如果 `clone` 和 `drop` 函数管理着一个引用计数，
    /// 它们就必须用原子的方式来做。
    ///
    /// 不过，如果这个 [`RawWaker`] 会被用来构造一个 [`LocalWaker`]，那么
    /// 这些函数就不需要是线程安全的。这意味着 <code>\![Send] + \![Sync]</code> 的
    /// 数据可以存储在数据指针里，引用计数也不需要任何原子的
    /// 同步。这是因为 [`LocalWaker`] 本身就不是线程安全的，所以它不能
    /// 被发送到其他线程。
    /// # `clone`
    ///
    /// 当 [`RawWaker`] 被克隆时，这个函数会被调用，例如当
    /// 存放这个 [`RawWaker`] 的 [`Waker`]/[`LocalWaker`] 被克隆的时候。
    ///
    /// 这个函数的实现必须保留所有的资源，这些资源是
    /// 这个额外的 [`RawWaker`] 实例以及它关联的任务
    /// 所需要的。在得到的 [`RawWaker`] 上调用 `wake`，应该
    /// 唤醒原来那个 [`RawWaker`] 本来会唤醒的同一个任务。
    ///
    /// # `wake`
    ///
    /// 当在 [`Waker`] 上调用 `wake` 时，这个函数会被调用。
    /// 它必须唤醒和这个 [`RawWaker`] 相关联的任务。
    ///
    /// 这个函数的实现必须确保释放所有的
    /// 资源，这些资源是和这个 [`RawWaker`] 实例
    /// 以及它关联的任务相关联的。
    ///
    /// # `wake_by_ref`
    ///
    /// 当在 [`Waker`] 上调用 `wake_by_ref` 时，这个函数会被调用。
    /// 它必须唤醒和这个 [`RawWaker`] 相关联的任务。
    ///
    /// 这个函数和 `wake` 类似，但不能消费（拿走）提供给它的数据
    /// 指针。
    ///
    /// # `drop`
    ///
    /// 当一个 [`Waker`]/[`LocalWaker`] 被
    /// drop 时，这个函数会被调用。
    ///
    /// 这个函数的实现必须确保释放所有的
    /// 资源，这些资源是和这个 [`RawWaker`] 实例
    /// 以及它关联的任务。
    #[rustc_promotable]
    #[stable(feature = "futures_api", since = "1.36.0")]
    #[rustc_const_stable(feature = "futures_api", since = "1.36.0")]
    pub const fn new(
        clone: unsafe fn(*const ()) -> RawWaker,
        wake: unsafe fn(*const ()),
        wake_by_ref: unsafe fn(*const ()),
        drop: unsafe fn(*const ()),
    ) -> Self {
        Self { clone, wake, wake_by_ref, drop }
    }
}

#[derive(Debug)]
enum ExtData<'a> {
    Some(&'a mut dyn Any),
    None(()),
}

/// 一个异步任务的上下文。
///
/// 目前，`Context` 只是用来提供对一个 [`&Waker`](Waker) 的访问，
/// 可以用它来唤醒当前任务。
#[stable(feature = "futures_api", since = "1.36.0")]
#[lang = "Context"]
pub struct Context<'a> {
    waker: &'a Waker,
    local_waker: &'a LocalWaker,
    ext: AssertUnwindSafe<ExtData<'a>>,
    // Ensure we future-proof against variance changes by forcing
    // the lifetime to be invariant (argument-position lifetimes
    // are contravariant while return-position lifetimes are
    // covariant).
    _marker: PhantomData<fn(&'a ()) -> &'a ()>,
    // Ensure `Context` is `!Send` and `!Sync` in order to allow
    // for future `!Send` and / or `!Sync` fields.
    _marker2: PhantomData<*mut ()>,
}

impl<'a> Context<'a> {
    /// 用一个 [`&Waker`](Waker) 创建一个新的 `Context`。
    #[stable(feature = "futures_api", since = "1.36.0")]
    #[rustc_const_stable(feature = "const_waker", since = "1.82.0")]
    #[must_use]
    #[inline]
    pub const fn from_waker(waker: &'a Waker) -> Self {
        ContextBuilder::from_waker(waker).build()
    }

    /// 返回一个指向当前任务的 [`Waker`] 的引用。
    #[inline]
    #[must_use]
    #[stable(feature = "futures_api", since = "1.36.0")]
    #[rustc_const_stable(feature = "const_waker", since = "1.82.0")]
    pub const fn waker(&self) -> &'a Waker {
        self.waker
    }

    /// 返回一个指向当前任务的 [`LocalWaker`] 的引用。
    #[inline]
    #[unstable(feature = "local_waker", issue = "118959")]
    pub const fn local_waker(&self) -> &'a LocalWaker {
        self.local_waker
    }

    /// 返回一个指向当前任务的扩展数据的引用。
    #[inline]
    #[unstable(feature = "context_ext", issue = "123392")]
    pub const fn ext(&mut self) -> &mut dyn Any {
        // FIXME: this field makes Context extra-weird about unwind safety
        // can we justify AssertUnwindSafe if we stabilize this? do we care?
        match &mut self.ext.0 {
            ExtData::Some(data) => *data,
            ExtData::None(unit) => unit,
        }
    }
}

#[stable(feature = "futures_api", since = "1.36.0")]
impl fmt::Debug for Context<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Context").field("waker", &self.waker).finish()
    }
}

/// 一个构建器，用来构造一个 `Context` 实例，
/// 并支持 `LocalWaker`。
///
/// # <a id="examples"></a>示例
/// ```
/// #![feature(local_waker)]
/// use std::task::{ContextBuilder, LocalWaker, Waker, Poll};
/// use std::future::Future;
///
/// let local_waker = LocalWaker::noop();
/// let waker = Waker::noop();
///
/// let mut cx = ContextBuilder::from_waker(&waker)
///     .local_waker(&local_waker)
///     .build();
///
/// let mut future = std::pin::pin!(async { 20 });
/// let poll = future.as_mut().poll(&mut cx);
/// assert_eq!(poll, Poll::Ready(20));
///
/// ```
#[unstable(feature = "local_waker", issue = "118959")]
#[derive(Debug)]
pub struct ContextBuilder<'a> {
    waker: &'a Waker,
    local_waker: &'a LocalWaker,
    ext: ExtData<'a>,
    // Ensure we future-proof against variance changes by forcing
    // the lifetime to be invariant (argument-position lifetimes
    // are contravariant while return-position lifetimes are
    // covariant).
    _marker: PhantomData<fn(&'a ()) -> &'a ()>,
    // Ensure `Context` is `!Send` and `!Sync` in order to allow
    // for future `!Send` and / or `!Sync` fields.
    _marker2: PhantomData<*mut ()>,
}

impl<'a> ContextBuilder<'a> {
    /// 用一个 Waker 创建一个 ContextBuilder。
    #[inline]
    #[unstable(feature = "local_waker", issue = "118959")]
    pub const fn from_waker(waker: &'a Waker) -> Self {
        // SAFETY: LocalWaker is just Waker without thread safety
        let local_waker = unsafe { transmute(waker) };
        Self {
            waker,
            local_waker,
            ext: ExtData::None(()),
            _marker: PhantomData,
            _marker2: PhantomData,
        }
    }

    /// 用一个已有的 Context 创建一个 ContextBuilder。
    #[inline]
    #[unstable(feature = "context_ext", issue = "123392")]
    pub const fn from(cx: &'a mut Context<'_>) -> Self {
        let ext = match &mut cx.ext.0 {
            ExtData::Some(ext) => ExtData::Some(*ext),
            ExtData::None(()) => ExtData::None(()),
        };
        Self {
            waker: cx.waker,
            local_waker: cx.local_waker,
            ext,
            _marker: PhantomData,
            _marker2: PhantomData,
        }
    }

    /// 设置 `Context` 上的 waker。
    #[inline]
    #[unstable(feature = "context_ext", issue = "123392")]
    pub const fn waker(self, waker: &'a Waker) -> Self {
        Self { waker, ..self }
    }

    /// 设置 `Context` 上的本地 waker。
    #[inline]
    #[unstable(feature = "local_waker", issue = "118959")]
    pub const fn local_waker(self, local_waker: &'a LocalWaker) -> Self {
        Self { local_waker, ..self }
    }

    /// 设置 `Context` 上的扩展数据。
    #[inline]
    #[unstable(feature = "context_ext", issue = "123392")]
    pub const fn ext(self, data: &'a mut dyn Any) -> Self {
        Self { ext: ExtData::Some(data), ..self }
    }

    /// 构建这个 `Context`。
    #[inline]
    #[unstable(feature = "local_waker", issue = "118959")]
    pub const fn build(self) -> Context<'a> {
        let ContextBuilder { waker, local_waker, ext, _marker, _marker2 } = self;
        Context { waker, local_waker, ext: AssertUnwindSafe(ext), _marker, _marker2 }
    }
}

/// `Waker` 是一个用来唤醒任务的句柄，方式是通知任务的执行器：
/// 它已经准备好可以运行了。
///
/// 这个句柄封装了一个 [`RawWaker`] 实例，它定义了
/// 执行器特有的唤醒行为。
///
/// 一个 `Waker` 的典型生命周期是这样的：它由执行器构造，被包进一个
/// [`Context`] 里，然后被传给 [`Future::poll()`]。之后，如果这个 future（异步计算）选择返回
/// [`Poll::Pending`]，它就必须想办法把这个 waker 存起来，并在适当的时候调用 [`Waker::wake()`]，
/// 也就是在这个 future 应该再次被轮询的时候。
///
/// 它实现了 [`Clone`]、[`Send`] 和 [`Sync`]；因此，一个 waker 可以
/// 从任何线程被调用，包括那些完全不受执行器管理的线程。例如，
/// 当一个阻塞的函数调用在另一个线程上完成时，
/// 可能会这样做来唤醒一个 future。
///
/// 注意，最好使用 `waker.clone_from(&new_waker)`，而不是
/// `*waker = new_waker.clone()`，因为如果两个 waker
/// [唤醒的是同一个任务](Self::will_wake)，前者会避免不必要的 waker 克隆。
///
/// 从一个 [`RawWaker`] 构造一个 `Waker` 是不安全的。
/// 实现 [`Wake`] trait 是一种安全的替代方案，但它需要分配内存。
///
/// [`Future::poll()`]: core::future::Future::poll
/// [`Poll::Pending`]: core::task::Poll::Pending
/// [`Wake`]: ../../alloc/task/trait.Wake.html
#[repr(transparent)]
#[stable(feature = "futures_api", since = "1.36.0")]
#[rustc_diagnostic_item = "Waker"]
pub struct Waker {
    waker: RawWaker,
}

#[stable(feature = "futures_api", since = "1.36.0")]
impl Unpin for Waker {}
#[stable(feature = "futures_api", since = "1.36.0")]
unsafe impl Send for Waker {}
#[stable(feature = "futures_api", since = "1.36.0")]
unsafe impl Sync for Waker {}

impl Waker {
    /// 唤醒和这个 `Waker` 相关联的任务。
    ///
    /// 只要执行器一直在运行，并且这个任务还没有结束，
    /// 就能保证每次调用 [`wake()`](Self::wake)（或
    /// [`wake_by_ref()`](Self::wake_by_ref)）之后，至少会有一次
    /// 对这个 `Waker` 所属任务的 [`poll()`]，并且对
    /// [`wake()`](Self::wake)（或 [`wake_by_ref()`](Self::wake_by_ref)）的调用*先发生于*
    /// 这次 [`poll()`] 调用的开始。这使得在运行可能没有上限的处理循环时，
    /// 可以临时把执行权让给其他任务。
    ///
    /// 注意，上面这意味着多次唤醒可能会被
    /// 执行器合并成一次 [`poll()`] 调用。
    ///
    /// 还要注意，让给其他竞争任务是没有保证的：
    /// 运行哪个任务由执行器决定，执行器也可以选择再次运行
    /// 当前任务。
    ///
    /// [`poll()`]: crate::future::Future::poll
    #[inline]
    #[stable(feature = "futures_api", since = "1.36.0")]
    pub fn wake(self) {
        // The actual wakeup call is delegated through a virtual function call
        // to the implementation which is defined by the executor.

        // Don't call `drop` -- the waker will be consumed by `wake`.
        let this = ManuallyDrop::new(self);

        // SAFETY: This is safe because `Waker::from_raw` is the only way
        // to initialize `wake` and `data` requiring the user to acknowledge
        // that the contract of `RawWaker` is upheld.
        unsafe { (this.waker.vtable.wake)(this.waker.data) };
    }

    /// 唤醒和这个 `Waker` 相关联的任务，但不消费这个 `Waker`。
    ///
    /// 这个方法和 [`wake()`](Self::wake) 类似，但在
    /// 已经拥有一个 `Waker` 的情况下，它可能稍微低效一点。相比
    /// 调用 `waker.clone().wake()`，应该优先使用这个方法。
    #[inline]
    #[stable(feature = "futures_api", since = "1.36.0")]
    pub fn wake_by_ref(&self) {
        // The actual wakeup call is delegated through a virtual function call
        // to the implementation which is defined by the executor.

        // SAFETY: see `wake`
        unsafe { (self.waker.vtable.wake_by_ref)(self.waker.data) }
    }

    /// 如果这个 `Waker` 和另一个 `Waker` 会唤醒同一个任务，就返回 `true`。
    ///
    /// 这个函数是尽力而为的，即使
    /// 两个 `Waker` 会唤醒同一个任务，它也可能返回 false。不过，如果这个函数
    /// 返回 `true`，就能保证这两个 `Waker` 会唤醒同一个任务。
    ///
    /// 这个函数主要用于优化——例如，
    /// 这个类型的 [`clone_from`](Self::clone_from) 实现用它来
    /// 在两个 waker 本来就会唤醒同一个任务时避免克隆 waker。
    #[inline]
    #[must_use]
    #[stable(feature = "futures_api", since = "1.36.0")]
    pub fn will_wake(&self, other: &Waker) -> bool {
        // We optimize this by comparing vtable addresses instead of vtable contents.
        // This is permitted since the function is documented as best-effort.
        let RawWaker { data: a_data, vtable: a_vtable } = self.waker;
        let RawWaker { data: b_data, vtable: b_vtable } = other.waker;
        a_data == b_data && ptr::eq(a_vtable, b_vtable)
    }

    /// 用给定的 `data` 指针和 `vtable` 创建一个新的 `Waker`。
    ///
    /// `data` 指针可以用来按照执行器的需要存储任意的数据。
    /// 它可以是比如一个类型被擦除的指针，指向一个 `Arc`，
    /// 而被指向的那个对象和这个任务相关联。
    /// 这个指针的值会作为第一个参数传给
    /// `vtable` 里的所有函数。
    ///
    /// 重要的是要考虑到，`data` 指针必须指向一个
    /// 线程安全的类型，比如 `Arc`。
    ///
    /// `vtable` 决定了一个 `Waker` 的行为。对
    /// 这个 `Waker` 的每个操作，都会调用 `vtable` 里对应的函数。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 返回的 `Waker` 的行为是未定义的，如果没有遵守
    /// [`RawWakerVTable`] 的文档中定义的约定。
    ///
    /// （想避免不安全代码的作者可以改为实现 [`Wake`] trait，
    /// 代价是必须在堆上分配一次内存。）
    ///
    /// [`Wake`]: ../../alloc/task/trait.Wake.html
    #[inline]
    #[must_use]
    #[stable(feature = "waker_getters", since = "1.83.0")]
    #[rustc_const_stable(feature = "waker_getters", since = "1.83.0")]
    pub const unsafe fn new(data: *const (), vtable: &'static RawWakerVTable) -> Self {
        Waker { waker: RawWaker { data, vtable } }
    }

    /// 用一个 [`RawWaker`] 创建一个新的 `Waker`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 返回的 `Waker` 的行为是未定义的，如果没有遵守
    /// [`RawWaker`] 和 [`RawWakerVTable`] 的文档中定义的约定。
    ///
    /// （想避免不安全代码的作者可以改为实现 [`Wake`] trait，
    /// 代价是必须在堆上分配一次内存。）
    ///
    /// [`Wake`]: ../../alloc/task/trait.Wake.html
    #[inline]
    #[must_use]
    #[stable(feature = "futures_api", since = "1.36.0")]
    #[rustc_const_stable(feature = "const_waker", since = "1.82.0")]
    pub const unsafe fn from_raw(waker: RawWaker) -> Waker {
        Waker { waker }
    }

    /// 返回一个指向 `Waker` 的引用，这个 waker 被使用时什么也不做。
    ///
    // Note!  Much of the documentation for this method is duplicated
    // in the docs for `LocalWaker::noop`.
    // If you edit it, consider editing the other copy too.
    //
    /// 这主要用于编写这样的测试：它需要一个 [`Context`] 来轮询
    /// 一些 future，但并不期望这些 future 去唤醒 waker，或者
    /// 即使发生了也不需要做任何特定的事情。
    ///
    /// 更一般地说，用 `Waker::noop()` 来轮询一个 future，
    /// 意味着丢弃“这个 future 什么时候应该再次被轮询”的通知。
    /// 所以只应该在不需要这种通知也能取得进展时才使用它。
    ///
    /// 如果需要一个拥有所有权的 `Waker`，就对这个调用 `clone()`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::future::Future;
    /// use std::task;
    ///
    /// let mut cx = task::Context::from_waker(task::Waker::noop());
    ///
    /// let mut future = Box::pin(async { 10 });
    /// assert_eq!(future.as_mut().poll(&mut cx), task::Poll::Ready(10));
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "noop_waker", since = "1.85.0")]
    #[rustc_const_stable(feature = "noop_waker", since = "1.85.0")]
    pub const fn noop() -> &'static Waker {
        const WAKER: &Waker = &Waker { waker: RawWaker::NOOP };
        WAKER
    }

    /// 获取用来创建这个 `Waker` 的 `data` 指针。
    #[inline]
    #[must_use]
    #[stable(feature = "waker_getters", since = "1.83.0")]
    pub fn data(&self) -> *const () {
        self.waker.data
    }

    /// 获取用来创建这个 `Waker` 的 `vtable` 指针。
    #[inline]
    #[must_use]
    #[stable(feature = "waker_getters", since = "1.83.0")]
    pub fn vtable(&self) -> &'static RawWakerVTable {
        self.waker.vtable
    }

    /// 用一个函数指针构造一个 `Waker`。
    #[inline]
    #[must_use]
    #[unstable(feature = "waker_from_fn_ptr", issue = "148457")]
    pub const fn from_fn_ptr(f: fn()) -> Self {
        // SAFETY: Unsafe is used for transmutes, pointer came from `fn()` so it
        //         is sound to transmute it back to `fn()`.
        static VTABLE: RawWakerVTable = unsafe {
            RawWakerVTable::new(
                |this| RawWaker::new(this, &VTABLE),
                |this| transmute::<*const (), fn()>(this)(),
                |this| transmute::<*const (), fn()>(this)(),
                |_| {},
            )
        };
        let raw = RawWaker::new(f as *const (), &VTABLE);

        // SAFETY: `clone` is just a copy, `drop` is a no-op while `wake` and
        //         `wake_by_ref` just call the function pointer.
        unsafe { Self::from_raw(raw) }
    }
}

#[stable(feature = "futures_api", since = "1.36.0")]
impl Clone for Waker {
    #[inline]
    fn clone(&self) -> Self {
        Waker {
            // SAFETY: This is safe because `Waker::from_raw` is the only way
            // to initialize `clone` and `data` requiring the user to acknowledge
            // that the contract of [`RawWaker`] is upheld.
            waker: unsafe { (self.waker.vtable.clone)(self.waker.data) },
        }
    }

    /// 把 `source` 的一个克隆赋值给 `self`，除非 [`self.will_wake(source)`][Waker::will_wake] 本来就返回 true。
    ///
    /// 这个方法比直接把 `source.clone()` 赋值给 `self` 更好，
    /// 因为如果 `self` 已经是同一个 waker，它可以避免克隆 waker。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::future::Future;
    /// use std::pin::Pin;
    /// use std::sync::{Arc, Mutex};
    /// use std::task::{Context, Poll, Waker};
    ///
    /// struct Waiter {
    ///     shared: Arc<Mutex<Shared>>,
    /// }
    ///
    /// struct Shared {
    ///     waker: Waker,
    ///     // ...
    /// }
    ///
    /// impl Future for Waiter {
    ///     type Output = ();
    ///     fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
    ///         let mut shared = self.shared.lock().unwrap();
    ///
    ///         // update the waker
    ///         shared.waker.clone_from(cx.waker());
    ///
    ///         // readiness logic ...
    /// #       Poll::Ready(())
    ///     }
    /// }
    ///
    /// ```
    #[inline]
    fn clone_from(&mut self, source: &Self) {
        if !self.will_wake(source) {
            *self = source.clone();
        }
    }
}

#[stable(feature = "futures_api", since = "1.36.0")]
impl Drop for Waker {
    #[inline]
    fn drop(&mut self) {
        // SAFETY: This is safe because `Waker::from_raw` is the only way
        // to initialize `drop` and `data` requiring the user to acknowledge
        // that the contract of `RawWaker` is upheld.
        unsafe { (self.waker.vtable.drop)(self.waker.data) }
    }
}

#[stable(feature = "futures_api", since = "1.36.0")]
impl fmt::Debug for Waker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let vtable_ptr = self.waker.vtable as *const RawWakerVTable;
        f.debug_struct("Waker")
            .field("data", &self.waker.data)
            .field("vtable", &vtable_ptr)
            .finish()
    }
}

/// `LocalWaker` 和 [`Waker`] 类似，但它没有实现 [`Send`] 或 [`Sync`]。
///
/// 这个句柄封装了一个 [`RawWaker`] 实例，它定义了
/// 执行器特有的唤醒行为。
///
/// 可以用 [`local_waker`] 方法从 `Context` 里请求得到本地 waker。
///
/// 一个 `LocalWaker` 的典型生命周期是这样的：它由执行器构造，用
/// [`ContextBuilder`] 包进一个 [`Context`] 里，然后被传给 [`Future::poll()`]。之后，如果这个 future 选择返回
/// [`Poll::Pending`]，它就必须想办法把这个 waker 存起来，并在适当的时候调用 [`LocalWaker::wake()`]，
/// 也就是在这个 future 应该再次被轮询的时候。
///
/// 它实现了 [`Clone`]，但没有实现 [`Send`] 和 [`Sync`]；因此，本地 waker 不能
/// 被移动到其他线程。一般来说，在决定用 waker 还是本地 waker 时，
/// 除非 waker 需要被发送到其他线程，否则本地 waker 更可取。这是因为
/// waker 可能带来和内存同步有关的额外开销。
///
/// 注意，最好使用 `local_waker.clone_from(&new_waker)`，而不是
/// `*local_waker = new_waker.clone()`，因为如果两个 waker
/// [唤醒的是同一个任务](Self::will_wake)，前者会避免不必要的 waker 克隆。
///
/// # <a id="examples"></a>示例
/// 用本地 waker 实现一个和 `std::thread::yield_now()` 类似的 future。
/// ```
/// #![feature(local_waker)]
/// use std::future::{Future, poll_fn};
/// use std::task::Poll;
///
/// // a future that returns pending once.
/// fn yield_now() -> impl Future<Output=()> + Unpin {
///     let mut yielded = false;
///     poll_fn(move |cx| {
///         if !yielded {
///             yielded = true;
///             cx.local_waker().wake_by_ref();
///             return Poll::Pending;
///         }
///         return Poll::Ready(())
///     })
/// }
///
/// # async fn __() {
/// yield_now().await;
/// # }
/// ```
///
/// [`Future::poll()`]: core::future::Future::poll
/// [`Poll::Pending`]: core::task::Poll::Pending
/// [`local_waker`]: core::task::Context::local_waker
#[unstable(feature = "local_waker", issue = "118959")]
#[repr(transparent)]
pub struct LocalWaker {
    waker: RawWaker,
}

#[unstable(feature = "local_waker", issue = "118959")]
impl Unpin for LocalWaker {}

impl LocalWaker {
    /// 唤醒和这个 `LocalWaker` 相关联的任务。
    ///
    /// 只要执行器一直在运行，并且这个任务还没有结束，
    /// 就能保证每次调用 [`wake()`](Self::wake)（或
    /// [`wake_by_ref()`](Self::wake_by_ref)）之后，至少会有一次
    /// 对这个 `LocalWaker` 所属任务的 [`poll()`]。这使得
    /// 可以在运行可能
    /// 没有上限的处理循环时，临时把执行权让给其他任务。
    ///
    /// 注意，上面这意味着多次唤醒可能会被
    /// 运行时合并成一次 [`poll()`] 调用。
    ///
    /// 还要注意，让给其他竞争任务是没有保证的：
    /// 运行哪个任务由执行器决定，执行器也可以选择再次运行
    /// 当前任务。
    ///
    /// [`poll()`]: crate::future::Future::poll
    #[inline]
    #[unstable(feature = "local_waker", issue = "118959")]
    pub fn wake(self) {
        // The actual wakeup call is delegated through a virtual function call
        // to the implementation which is defined by the executor.

        // Don't call `drop` -- the waker will be consumed by `wake`.
        let this = ManuallyDrop::new(self);

        // SAFETY: This is safe because `Waker::from_raw` is the only way
        // to initialize `wake` and `data` requiring the user to acknowledge
        // that the contract of `RawWaker` is upheld.
        unsafe { (this.waker.vtable.wake)(this.waker.data) };
    }

    /// 唤醒和这个 `LocalWaker` 相关联的任务，但不消费这个 `LocalWaker`。
    ///
    /// 这个方法和 [`wake()`](Self::wake) 类似，但在
    /// 已经拥有一个 `Waker` 的情况下，它可能稍微低效一点。相比
    /// 调用 `waker.clone().wake()`，应该优先使用这个方法。
    #[inline]
    #[unstable(feature = "local_waker", issue = "118959")]
    pub fn wake_by_ref(&self) {
        // The actual wakeup call is delegated through a virtual function call
        // to the implementation which is defined by the executor.

        // SAFETY: see `wake`
        unsafe { (self.waker.vtable.wake_by_ref)(self.waker.data) }
    }

    /// 如果这个 `LocalWaker` 和另一个 `LocalWaker` 会唤醒同一个任务，就返回 `true`。
    ///
    /// 这个函数是尽力而为的，即使
    /// 两个 `Waker` 会唤醒同一个任务，它也可能返回 false。不过，如果这个函数
    /// 返回 `true`，就能保证这两个 `Waker` 会唤醒同一个任务。
    ///
    /// 这个函数主要用于优化——例如，
    /// 这个类型的 [`clone_from`](Self::clone_from) 实现用它来
    /// 在两个 waker 本来就会唤醒同一个任务时避免克隆 waker。
    #[inline]
    #[must_use]
    #[unstable(feature = "local_waker", issue = "118959")]
    pub fn will_wake(&self, other: &LocalWaker) -> bool {
        // We optimize this by comparing vtable addresses instead of vtable contents.
        // This is permitted since the function is documented as best-effort.
        let RawWaker { data: a_data, vtable: a_vtable } = self.waker;
        let RawWaker { data: b_data, vtable: b_vtable } = other.waker;
        a_data == b_data && ptr::eq(a_vtable, b_vtable)
    }

    /// 用给定的 `data` 指针和 `vtable` 创建一个新的 `LocalWaker`。
    ///
    /// `data` 指针可以用来按照执行器的需要存储任意的数据。
    /// 它可以是比如一个类型被擦除的指针，指向一个 `Arc`，
    /// 而被指向的那个对象和这个任务相关联。
    /// 这个指针的值会作为第一个参数传给
    /// `vtable` 里的所有函数。
    ///
    /// `vtable` 决定了一个 `LocalWaker` 的行为。对
    /// 这个 `LocalWaker` 的每个操作，都会调用 `vtable` 里
    /// 对应的函数。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 返回的 `Waker` 的行为是未定义的，如果没有遵守
    /// [`RawWakerVTable`] 的文档中定义的约定。
    ///
    #[inline]
    #[must_use]
    #[unstable(feature = "local_waker", issue = "118959")]
    pub const unsafe fn new(data: *const (), vtable: &'static RawWakerVTable) -> Self {
        LocalWaker { waker: RawWaker { data, vtable } }
    }

    /// 用一个 [`RawWaker`] 创建一个新的 `LocalWaker`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 返回的 `LocalWaker` 的行为是未定义的，如果没有遵守
    /// [`RawWaker`] 和 [`RawWakerVTable`] 的文档中定义的约定。
    #[inline]
    #[must_use]
    #[unstable(feature = "local_waker", issue = "118959")]
    pub const unsafe fn from_raw(waker: RawWaker) -> LocalWaker {
        Self { waker }
    }

    /// 返回一个指向 `LocalWaker` 的引用，这个 waker 被使用时什么也不做。
    ///
    // Note!  Much of the documentation for this method is duplicated
    // in the docs for `Waker::noop`.
    // If you edit it, consider editing the other copy too.
    //
    /// 这主要用于编写这样的测试：它需要一个 [`Context`] 来轮询
    /// 一些 future，但并不期望这些 future 去唤醒 waker，或者
    /// 即使发生了也不需要做任何特定的事情。
    ///
    /// 更一般地说，用 `LocalWaker::noop()` 来轮询一个 future，
    /// 意味着丢弃“这个 future 什么时候应该再次被轮询”的通知，
    /// 所以只应该在不需要这种通知也能取得进展时才使用它。
    ///
    /// 如果需要一个拥有所有权的 `LocalWaker`，就对这个调用 `clone()`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(local_waker)]
    /// use std::future::Future;
    /// use std::task::{ContextBuilder, LocalWaker, Waker, Poll};
    ///
    /// let mut cx = ContextBuilder::from_waker(Waker::noop())
    ///     .local_waker(LocalWaker::noop())
    ///     .build();
    ///
    /// let mut future = Box::pin(async { 10 });
    /// assert_eq!(future.as_mut().poll(&mut cx), Poll::Ready(10));
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "local_waker", issue = "118959")]
    pub const fn noop() -> &'static LocalWaker {
        const WAKER: &LocalWaker = &LocalWaker { waker: RawWaker::NOOP };
        WAKER
    }

    /// 获取用来创建这个 `LocalWaker` 的 `data` 指针。
    #[inline]
    #[must_use]
    #[unstable(feature = "local_waker", issue = "118959")]
    pub fn data(&self) -> *const () {
        self.waker.data
    }

    /// 获取用来创建这个 `LocalWaker` 的 `vtable` 指针。
    #[inline]
    #[must_use]
    #[unstable(feature = "local_waker", issue = "118959")]
    pub fn vtable(&self) -> &'static RawWakerVTable {
        self.waker.vtable
    }

    /// 用一个函数指针构造一个 `LocalWaker`。
    #[inline]
    #[must_use]
    #[unstable(feature = "waker_from_fn_ptr", issue = "148457")]
    pub const fn from_fn_ptr(f: fn()) -> Self {
        // SAFETY: Unsafe is used for transmutes, pointer came from `fn()` so it
        //         is sound to transmute it back to `fn()`.
        static VTABLE: RawWakerVTable = unsafe {
            RawWakerVTable::new(
                |this| RawWaker::new(this, &VTABLE),
                |this| transmute::<*const (), fn()>(this)(),
                |this| transmute::<*const (), fn()>(this)(),
                |_| {},
            )
        };
        let raw = RawWaker::new(f as *const (), &VTABLE);

        // SAFETY: `clone` is just a copy, `drop` is a no-op while `wake` and
        //         `wake_by_ref` just call the function pointer.
        unsafe { Self::from_raw(raw) }
    }
}
#[unstable(feature = "local_waker", issue = "118959")]
impl Clone for LocalWaker {
    #[inline]
    fn clone(&self) -> Self {
        LocalWaker {
            // SAFETY: This is safe because `Waker::from_raw` is the only way
            // to initialize `clone` and `data` requiring the user to acknowledge
            // that the contract of [`RawWaker`] is upheld.
            waker: unsafe { (self.waker.vtable.clone)(self.waker.data) },
        }
    }

    #[inline]
    fn clone_from(&mut self, source: &Self) {
        if !self.will_wake(source) {
            *self = source.clone();
        }
    }
}

#[unstable(feature = "local_waker", issue = "118959")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl AsRef<LocalWaker> for Waker {
    fn as_ref(&self) -> &LocalWaker {
        // SAFETY: LocalWaker is just Waker without thread safety
        unsafe { transmute(self) }
    }
}

#[unstable(feature = "local_waker", issue = "118959")]
impl Drop for LocalWaker {
    #[inline]
    fn drop(&mut self) {
        // SAFETY: This is safe because `LocalWaker::from_raw` is the only way
        // to initialize `drop` and `data` requiring the user to acknowledge
        // that the contract of `RawWaker` is upheld.
        unsafe { (self.waker.vtable.drop)(self.waker.data) }
    }
}

#[unstable(feature = "local_waker", issue = "118959")]
impl fmt::Debug for LocalWaker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let vtable_ptr = self.waker.vtable as *const RawWakerVTable;
        f.debug_struct("LocalWaker")
            .field("data", &self.waker.data)
            .field("vtable", &vtable_ptr)
            .finish()
    }
}

#[unstable(feature = "local_waker", issue = "118959")]
impl !Send for LocalWaker {}
#[unstable(feature = "local_waker", issue = "118959")]
impl !Sync for LocalWaker {}
