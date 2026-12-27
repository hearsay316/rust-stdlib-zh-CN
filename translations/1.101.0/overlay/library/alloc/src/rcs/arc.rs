use core::any::Any;
use core::cell::CloneFromCell;
#[cfg(not(no_global_oom_handling))]
use core::clone::TrivialClone;
use core::clone::{CloneToUninit, Share, UseCloned};
use core::cmp::Ordering;
use core::hash::{Hash, Hasher};
#[cfg(not(no_global_oom_handling))]
use core::iter;
use core::marker::{PhantomData, Unsize};
use core::mem::{self, Alignment, ManuallyDrop};
use core::num::NonZeroUsize;
use core::ops::{CoerceUnsized, Deref, DerefMut, DerefPure, DispatchFromDyn, LegacyReceiver};
#[cfg(not(no_global_oom_handling))]
use core::ops::{Residual, Try};
use core::panic::{RefUnwindSafe, UnwindSafe};
use core::pin::{Pin, PinSafePointer};
use core::ptr::{self, NonNull};
#[cfg(not(no_global_oom_handling))]
use core::slice::from_raw_parts_mut;
use core::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use core::sync::atomic::{self, Atomic};
use core::{borrow, fmt, hint, intrinsics};

#[cfg(not(no_global_oom_handling))]
use crate::alloc::handle_alloc_error;
use crate::alloc::{
    AllocError, Allocator, AllocatorClone, AllocatorNightly, Global, Layout, StaticAllocator,
};
use crate::borrow::{Cow, ToOwned};
use crate::boxed::Box;
use crate::rc::is_dangling;
#[cfg(not(no_global_oom_handling))]
use crate::string::String;
#[cfg(not(no_global_oom_handling))]
use crate::vec::Vec;

/// 对一个 `Arc` 能创建多少个引用的软限制（不是硬性上限）。
///
/// 超过这个限制会让程序中止（不过不一定会
/// 恰好在 `MAX_REFCOUNT + 1` 个引用时发生）。
/// 试图超过它时，可能会触发 `panic`（如果实际上并没有超过的话）。
///
/// 这是一个全局的不变条件（整个程序都必须一直满足的规则），在使用比较并交换（compare-exchange）循环时也同样适用。
///
/// 见 `Arc::clone` 中的注释。
const MAX_REFCOUNT: usize = (isize::MAX) as usize;

#[cold]
#[cfg_attr(not(panic = "immediate-abort"), inline(never))]
#[cfg_attr(panic = "immediate-abort", inline)]
#[track_caller]
fn panic_arc_overflow() -> ! {
    panic!("Arc counter overflow");
}

#[cfg(not(sanitize = "thread"))]
macro_rules! acquire {
    ($x:expr) => {
        atomic::fence(Acquire)
    };
}

// ThreadSanitizer does not support memory fences. To avoid false positive
// reports in Arc / Weak implementation use atomic loads for synchronization
// instead.
#[cfg(sanitize = "thread")]
macro_rules! acquire {
    ($x:expr) => {
        $x.load(Acquire)
    };
}

/// 一种线程安全（多个线程同时使用也符合安全规则）的引用计数指针。“Arc”代表“Atomically
/// Reference Counted”（原子引用计数：用不可被其他线程打断的原子操作，统计有多少个指针指向同一个值）。
///
/// `Arc<T>` 类型提供对一个 `T` 类型值的共享所有权（多个指针共同拥有它），这个值
/// 分配在堆（按需申请内存的区域）上。对 `Arc` 调用 [`clone`][clone] 会产生
/// 一个新的 `Arc` 实例，它指向堆上的同一块已分配内存，也就是
/// 源 `Arc` 所指向的那块，同时引用计数会加一。当指向某块已分配内存的最后一个 `Arc`
/// 指针被销毁时，那块内存里存放的值（通常
/// 称为“内部值”）也会被 drop（销毁并清理）。
///
/// 在 Rust 中，共享引用默认不允许修改，`Arc` 也不例外：
/// 你通常无法获得一个可变引用，指向
/// `Arc` 内部的东西。如果你确实需要通过 `Arc` 修改数据，有几种办法：
///
/// 1. 使用内部可变性（通过共享引用也能改内部数据），并配合同步原语（用来协调多个线程的工具），比如 [`Mutex`][mutex]、
///    [`RwLock`][rwlock] 或某一种 [`Atomic`][atomic] 类型。
///
/// 2. 配合 [`Arc::make_mut`] 使用写时复制（clone-on-write，要修改时才复制）的做法，它能高效地修改数据，
///    而且不需要内部可变性。这种方式只在
///    真正需要时（也就是有多个引用时）才复制数据；修改越少，
///    这样做可能就越高效。
///
/// 3. 如果你确定你的 `Arc` 没有被共享（引用计数为 1），可以使用 [`Arc::get_mut`]，
///    它能直接可变地访问内部的值，不需要任何复制。
///
/// ```
/// use std::sync::Arc;
///
/// let mut data = Arc::new(vec![1, 2, 3]);
///
/// // This will clone the vector only if there are other references to it
/// Arc::make_mut(&mut data).push(4);
///
/// assert_eq!(*data, vec![1, 2, 3, 4]);
/// ```
///
/// **注意**：这个类型只在这样的平台上可用：支持对指针进行
/// 原子读取和写入；这包括所有支持
/// `std` crate（代码包）的平台，但不包括所有只支持 [`alloc`](crate) 的平台。
/// 这一点可以在编译时用 `#[cfg(target_has_atomic = "ptr")]` 来检测。
///
/// ## <a id="thread-safety"></a>线程安全
///
/// 和 [`Rc<T>`] 不同，`Arc<T>` 用原子操作来管理
/// 引用计数。这意味着它是线程安全的。缺点是
/// 原子操作比普通的内存访问开销更大。如果你
/// 没有在线程之间共享用引用计数管理的内存，可以考虑使用
/// [`Rc<T>`] 来降低开销。[`Rc<T>`] 是一个安全的默认选择，因为
/// 编译器会拦住任何试图把 [`Rc<T>`] 送到别的线程的做法。
/// 不过，一个库可能会选择 `Arc<T>`，为的是给使用这个库的人
/// 更大的灵活性。
///
/// 只要 `T` 实现了 [`Send`] 和 [`Sync`]，`Arc<T>` 就会实现
/// [`Send`] 和 [`Sync`]。为什么不能把一个线程不安全的类型 `T` 放进
/// `Arc<T>` 来让它变得线程安全？这乍看之下可能有点出乎意料：
/// 毕竟，`Arc<T>` 的意义不就是线程安全吗？关键在于
/// 这一点：`Arc<T>` 让同一份数据被多个所有者共同拥有这件事变得线程安全，
/// 但它不会让这份数据本身变得线程安全。考虑
/// <code>Arc<[RefCell\<T>]></code>。[`RefCell<T>`] 不是 [`Sync`]，而如果 `Arc<T>` 总是
/// [`Send`]，那么 <code>Arc<[RefCell\<T>]></code> 也会是。但这样就会有问题：
/// [`RefCell<T>`] 不是线程安全的；它用
/// 非原子操作来记录借用计数（记录当前有多少个借用）。
///
/// 归根结底，这意味着你可能需要把 `Arc<T>` 和某种
/// [`std::sync`] 类型搭配使用，通常是 [`Mutex<T>`][mutex]。
///
/// ## <a id="breaking-cycles-with-weak"></a>用 `Weak` 打破循环引用
///
/// [`downgrade`][downgrade] 方法可以用来创建一个不拥有
/// 数据所有权的 [`Weak`] 指针。[`Weak`] 指针可以通过 [`upgrade`][upgrade]
/// 升级成一个 `Arc`，但如果那块内存里存放的值已经被 drop（销毁并清理），升级就会返回 [`None`]。
/// 换句话说，`Weak` 指针不会让它里面存放的值
/// 一直存活；不过，它们*确实*会让那块已分配的内存（
/// 也就是真正存放这个值的内存）一直存活。
///
/// `Arc` 指针之间形成的循环引用永远不会被释放。因此，
/// [`Weak`] 就是用来打破循环的。例如，一棵树可以有
/// 从父节点指向子节点的强 `Arc` 指针，以及 [`Weak`]
/// 指针从子节点指回父节点。
///
/// # <a id="cloning-references"></a>克隆引用
///
/// 要从一个已有的引用计数指针创建新的引用，用的是
/// 为 [`Arc<T>`][Arc] 和 [`Weak<T>`][Weak] 实现的 `Clone` trait（规定类型需提供哪些能力的约定）。
///
/// ```
/// use std::sync::Arc;
/// let foo = Arc::new(vec![1.0, 2.0, 3.0]);
/// // The two syntaxes below are equivalent.
/// let a = foo.clone();
/// let b = Arc::clone(&foo);
/// // a, b, and foo are all Arcs that point to the same memory location
/// ```
///
/// ## <a id="deref-behavior"></a>`Deref` 的行为
///
/// `Arc<T>` 会自动解引用（用指针取到它所指的值）为 `T`（通过 [`Deref`] trait），
/// 所以你可以在 `Arc<T>` 类型的值上调用 `T` 的方法。为了避免名字
/// 与 `T` 的方法冲突，`Arc<T>` 自己的方法都以关联函数（通过类型名来调用的函数）的形式提供，
/// 调用时要用[完全限定语法][fully qualified syntax]：
///
/// ```
/// use std::sync::Arc;
///
/// let my_arc = Arc::new(());
/// let my_weak = Arc::downgrade(&my_arc);
/// ```
///
/// `Arc<T>` 对 `Clone` 这类 trait 的实现也可以用
/// 完全限定语法来调用。有些人喜欢用完全限定语法，
/// 另一些人则喜欢用方法调用语法。
///
/// ```
/// use std::sync::Arc;
///
/// let arc = Arc::new(());
/// // Method-call syntax
/// let arc2 = arc.clone();
/// // Fully qualified syntax
/// let arc3 = Arc::clone(&arc);
/// ```
///
/// [`Weak<T>`][Weak] 不会自动解引用为 `T`，因为里面的值可能
/// 已经被 drop（销毁并清理）。
///
/// [`Rc<T>`]: crate::rc::Rc
/// [clone]: Clone::clone
/// [mutex]: ../../std/sync/struct.Mutex.html
/// [rwlock]: ../../std/sync/struct.RwLock.html
/// [atomic]: core::sync::atomic
/// [downgrade]: Arc::downgrade
/// [upgrade]: Weak::upgrade
/// [RefCell\<T>]: core::cell::RefCell
/// [`RefCell<T>`]: core::cell::RefCell
/// [`std::sync`]: ../../std/sync/index.html
/// [`Arc::clone(&from)`]: Arc::clone
/// [fully qualified syntax]: https://doc.rust-lang.org/book/ch19-03-advanced-traits.html#fully-qualified-syntax-for-disambiguation-calling-methods-with-the-same-name
///
/// # <a id="examples"></a>示例
///
/// 在多个线程之间共享一些不可变数据：
///
/// ```ignore-wasm
/// use std::sync::Arc;
/// use std::thread;
///
/// let five = Arc::new(5);
///
/// for _ in 0..10 {
///     let five = Arc::clone(&five);
///
///     thread::spawn(move || {
///         println!("{five:?}");
///     });
/// }
/// ```
///
/// 共享一个可变的 [`AtomicUsize`]：
///
/// [`AtomicUsize`]: core::sync::atomic::AtomicUsize "sync::atomic::AtomicUsize"
///
/// ```ignore-wasm
/// use std::sync::Arc;
/// use std::sync::atomic::{AtomicUsize, Ordering};
/// use std::thread;
///
/// let val = Arc::new(AtomicUsize::new(5));
///
/// for _ in 0..10 {
///     let val = Arc::clone(&val);
///
///     thread::spawn(move || {
///         let v = val.fetch_add(1, Ordering::Relaxed);
///         println!("{v:?}");
///     });
/// }
/// ```
///
/// 关于引用计数的一般性示例，还可以看 [`rc` 文档][rc_examples]，
/// 那里有更多例子。
///
/// [rc_examples]: crate::rc#examples
#[doc(search_unbox)]
#[rustc_diagnostic_item = "Arc"]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_insignificant_dtor]
#[diagnostic::on_move(
    message = "the type `{Self}` does not implement `Copy`",
    label = "this move could be avoided by cloning the original `{Self}`, which is inexpensive",
    note = "consider using `Arc::clone`"
)]
pub struct Arc<
    #[rustc_assert_variance(covariant)] T: ?Sized,
    // FIXME: When stabilizing this parameter, the `AllocatorNightly`
    // bound on the `From<Box>` impl *must* be weaked to `Allocator`,
    // as `Box` is fundamental!
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")] A: Allocator = Global,
> {
    ptr: NonNull<ArcInner<T>>,
    phantom: PhantomData<ArcInner<T>>,
    alloc: A,
}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: ?Sized + Sync + Send, A: Allocator + Send + Sync> Send for Arc<T, A> {}
#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: ?Sized + Sync + Send, A: Allocator + Send + Sync> Sync for Arc<T, A> {}

#[stable(feature = "catch_unwind", since = "1.9.0")]
impl<T: RefUnwindSafe + ?Sized, A: Allocator + UnwindSafe + RefUnwindSafe> UnwindSafe
    for Arc<T, A>
{
}

#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<Arc<U, A>> for Arc<T, A> {}

#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<Arc<U>> for Arc<T> {}

// SAFETY: `Arc::clone` doesn't access any `Cell`s which could contain the `Arc` being cloned.
#[unstable(feature = "cell_get_cloned", issue = "145329")]
unsafe impl<T: ?Sized> CloneFromCell for Arc<T> {}

impl<T: ?Sized> Arc<T> {
    unsafe fn from_inner(ptr: NonNull<ArcInner<T>>) -> Self {
        // SAFETY: Upheld by caller.
        unsafe { Self::from_inner_in(ptr, Global) }
    }

    unsafe fn from_ptr(ptr: *mut ArcInner<T>) -> Self {
        // SAFETY: Upheld by caller.
        unsafe { Self::from_ptr_in(ptr, Global) }
    }
}

impl<T: ?Sized, A: Allocator> Arc<T, A> {
    #[inline]
    fn into_inner_with_allocator(this: Self) -> (NonNull<ArcInner<T>>, A) {
        let this = mem::ManuallyDrop::new(this);
        // SAFETY: Pointer is valid for reads.
        (this.ptr, unsafe { ptr::read(&this.alloc) })
    }

    #[inline]
    unsafe fn from_inner_in(ptr: NonNull<ArcInner<T>>, alloc: A) -> Self {
        Self { ptr, phantom: PhantomData, alloc }
    }

    #[inline]
    unsafe fn from_ptr_in(ptr: *mut ArcInner<T>, alloc: A) -> Self {
        // SAFETY: Upheld by caller.
        unsafe { Self::from_inner_in(NonNull::new_unchecked(ptr), alloc) }
    }
}

/// `Weak` 是 [`Arc`] 的一种版本，它对所管理的那块内存
/// 只持有非拥有引用（只引用它，不算它的所有者）。
///
/// 要访问这块内存，需要在这个 `Weak` 指针上调用 [`upgrade`]，
/// 它会返回一个 <code>[Option]<[Arc]\<T>></code>。
///
/// 由于 `Weak` 引用不计入所有权（它不算所有者），所以它不会
/// 阻止内存里存的值被丢弃（drop：销毁并清理），而 `Weak` 本身也不保证
/// 这个值还存在。因此它可能返回 [`None`]，
/// 也就是在你调用 [`upgrade`] 的时候。不过要注意，`Weak` 引用*确实*会阻止内存块本身
/// （也就是后备存储，实际存放值的那块内存）被释放。
///
/// `Weak` 指针很有用：它可以对一块内存保持临时引用，这块内存
/// 由 [`Arc`] 管理，而里面的值仍然可以被丢弃。它还可以用来
/// 防止 [`Arc`] 指针之间出现循环引用，因为互相拥有的引用
/// 会让其中任何一个 [`Arc`] 都永远无法被丢弃。例如，一棵树可以
/// 用强 [`Arc`] 指针从父节点指向子节点，再用 `Weak`
/// 指针从子节点指回父节点。
///
/// 获取 `Weak` 指针的常用方法是调用 [`Arc::downgrade`]。
///
/// [`upgrade`]: Weak::upgrade
#[stable(feature = "arc_weak", since = "1.4.0")]
#[rustc_diagnostic_item = "ArcWeak"]
pub struct Weak<
    T: ?Sized,
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")] A: Allocator = Global,
> {
    // This is a `NonNull` to allow optimizing the size of this type in enums,
    // but it is not necessarily a valid pointer.
    // `Weak::new` sets this to `usize::MAX` so that it doesn’t need
    // to allocate space on the heap. That's not a value a real pointer
    // will ever have because ArcInner has alignment at least 2.
    ptr: NonNull<ArcInner<T>>,
    alloc: A,
}

#[stable(feature = "arc_weak", since = "1.4.0")]
unsafe impl<T: ?Sized + Sync + Send, A: Allocator + Send + Sync> Send for Weak<T, A> {}
#[stable(feature = "arc_weak", since = "1.4.0")]
unsafe impl<T: ?Sized + Sync + Send, A: Allocator + Send + Sync> Sync for Weak<T, A> {}

#[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<Weak<U, A>> for Weak<T, A> {}
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<Weak<U>> for Weak<T> {}

// SAFETY: `Weak::clone` doesn't access any `Cell`s which could contain the `Weak` being cloned.
#[unstable(feature = "cell_get_cloned", issue = "145329")]
unsafe impl<T: ?Sized> CloneFromCell for Weak<T> {}

#[stable(feature = "arc_weak", since = "1.4.0")]
impl<T: ?Sized, A: Allocator> fmt::Debug for Weak<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "(Weak)")
    }
}

// This is repr(C) to future-proof against possible field-reordering, which
// would interfere with otherwise safe [into|from]_raw() of transmutable
// inner types.
// Unlike RcInner, repr(align(2)) is not strictly required because atomic types
// have the alignment same as its size, but we use it for consistency and clarity.
#[repr(C, align(2))]
struct ArcInner<T: ?Sized> {
    strong: Atomic<usize>,

    // the value usize::MAX acts as a sentinel for temporarily "locking" the
    // weak count, preventing `Arc::downgrade` from racing to create new
    // `Weak` references. `Arc::is_unique` (which backs `Arc::get_mut`)
    // needs to observe both the strong and weak counts as indicating
    // uniqueness in one logical atomic step; since they live in separate
    // atomic words, it locks the weak count while reading the strong
    // count to keep the two reads consistent.
    weak: Atomic<usize>,

    data: T,
}

/// 根据内部值的布局（数据在内存里的大小和摆放方式）计算 `ArcInner<T>` 的布局
fn arcinner_layout_for_value_layout(layout: Layout) -> Layout {
    // Calculate layout using the given value layout.
    // Previously, layout was calculated on the expression
    // `&*(ptr as *const ArcInner<T>)`, but this created a misaligned
    // reference (see #54908).
    Layout::new::<ArcInner<()>>()
        .extend(layout)
        .unwrap_or_else(|_| panic!("capacity overflow"))
        .0
        .pad_to_align()
}

unsafe impl<T: ?Sized + Sync + Send> Send for ArcInner<T> {}
unsafe impl<T: ?Sized + Sync + Send> Sync for ArcInner<T> {}

impl<T> Arc<T> {
    /// 创建一个新的 `Arc<T>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn new(data: T) -> Arc<T> {
        // Start the weak pointer count as 1 which is the weak pointer that's
        // held by all the strong pointers (kinda), see std/rc.rs for more info
        let x: Box<_> = Box::new(ArcInner {
            strong: atomic::AtomicUsize::new(1),
            weak: atomic::AtomicUsize::new(1),
            data,
        });
        // SAFETY: Pointer is valid.
        unsafe { Self::from_inner(Box::into_non_null(x)) }
    }

    /// 创建一个新的 `Arc<T>`，同时交给你一个指向这块内存的 `Weak<T>`，
    /// 这样你就能构造出一个 `T`，它里面存着一个指向自己的弱指针。
    ///
    /// 一般来说，一个直接或间接引用自身的结构体，不应该
    /// 持有指向自己的强引用，以免造成内存泄漏（该归还的内存没归还）。
    /// 用这个函数，你可以在初始化
    /// `T` 期间、在 `Arc<T>` 创建之前就拿到那个弱指针，这样你就能
    /// 克隆它，并把它存进 `T` 里。
    ///
    /// `new_cyclic` 会先为 `Arc<T>` 分配它要管理的那块内存，
    /// 然后调用你的闭包（可以当作值传递的函数），把指向这块内存的 `Weak<T>` 交给它，
    /// 只有在这之后，它才完成 `Arc<T>` 的构造，办法是把你的闭包返回的
    /// `T` 放进这块内存。
    ///
    /// 因为新的 `Arc<T>` 要等到 `Arc<T>::new_cyclic`
    /// 返回之后才算完全构造好，所以在你的闭包里对这个弱引用调用 [`upgrade`]
    /// 会失败，得到一个 `None` 值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `data_fn` 触发 panic（程序遇到错误而停止当前操作），这个 panic 会传给调用者，
    /// 而临时的 [`Weak<T>`] 会照常被丢弃。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # #![allow(dead_code)]
    /// use std::sync::{Arc, Weak};
    ///
    /// struct Gadget {
    ///     me: Weak<Gadget>,
    /// }
    ///
    /// impl Gadget {
    ///     /// Constructs a reference counted Gadget.
    ///     fn new() -> Arc<Self> {
    ///         // `me` is a `Weak<Gadget>` pointing at the new allocation of the
    ///         // `Arc` we're constructing.
    ///         Arc::new_cyclic(|me| {
    ///             // Create the actual struct here.
    ///             Gadget { me: me.clone() }
    ///         })
    ///     }
    ///
    ///     /// Returns a reference counted pointer to Self.
    ///     fn me(&self) -> Arc<Self> {
    ///         self.me.upgrade().unwrap()
    ///     }
    /// }
    /// ```
    /// [`upgrade`]: Weak::upgrade
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "arc_new_cyclic", since = "1.60.0")]
    pub fn new_cyclic<F>(data_fn: F) -> Arc<T>
    where
        F: FnOnce(&Weak<T>) -> T,
    {
        Self::new_cyclic_in(data_fn, Global)
    }

    /// 创建一个新的 `Arc`，里面的内容还没有初始化（还不能当作有效值来读）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let mut five = Arc::<u32>::new_uninit();
    ///
    /// // Deferred initialization:
    /// Arc::get_mut(&mut five).unwrap().write(5);
    ///
    /// let five = unsafe { five.assume_init() };
    ///
    /// assert_eq!(*five, 5)
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "new_uninit", since = "1.82.0")]
    #[must_use]
    pub fn new_uninit() -> Arc<mem::MaybeUninit<T>> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Arc::from_ptr(Arc::allocate_for_layout(
                Layout::new::<T>(),
                |layout| Global.allocate(layout),
                <*mut u8>::cast,
            ))
        }
    }

    /// 创建一个新的 `Arc`，里面的内容还没有初始化（还不能当作有效值来读），不过内存
    /// 的每个字节都填成了 `0`。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let zero = Arc::<u32>::new_zeroed();
    /// let zero = unsafe { zero.assume_init() };
    ///
    /// assert_eq!(*zero, 0)
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "new_zeroed_alloc", since = "1.92.0")]
    #[must_use]
    pub fn new_zeroed() -> Arc<mem::MaybeUninit<T>> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Arc::from_ptr(Arc::allocate_for_layout(
                Layout::new::<T>(),
                |layout| Global.allocate_zeroed(layout),
                <*mut u8>::cast,
            ))
        }
    }

    /// 创建一个新的 `Pin<Arc<T>>`。如果 `T` 没有实现 `Unpin`（即使固定后也允许移动的标记），
    /// 那么 `data` 就会被固定（留在内存中的同一个位置），不能再移走。
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "pin", since = "1.33.0")]
    #[must_use]
    pub fn pin(data: T) -> Pin<Arc<T>> {
        // SAFETY: We own and create the pinned pointer.
        unsafe { Pin::new_unchecked(Arc::new(data)) }
    }

    /// 创建一个新的 `Pin<Arc<T>>`，如果分配内存失败就返回错误。
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_pin(data: T) -> Result<Pin<Arc<T>>, AllocError> {
        // SAFETY: We own and create the pinned pointer.
        unsafe { Ok(Pin::new_unchecked(Arc::try_new(data)?)) }
    }

    /// 创建一个新的 `Arc<T>`，如果分配内存失败就返回错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    /// use std::sync::Arc;
    ///
    /// let five = Arc::try_new(5)?;
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new(data: T) -> Result<Arc<T>, AllocError> {
        // Start the weak pointer count as 1 which is the weak pointer that's
        // held by all the strong pointers (kinda), see std/rc.rs for more info
        let x: Box<_> = Box::try_new(ArcInner {
            strong: atomic::AtomicUsize::new(1),
            weak: atomic::AtomicUsize::new(1),
            data,
        })?;
        // SAFETY: Pointer is valid.
        unsafe { Ok(Self::from_inner(Box::into_non_null(x))) }
    }

    /// 创建一个新的 `Arc`，里面的内容还没有初始化（还不能当作有效值来读），如果分配内存
    /// 失败，就返回错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::sync::Arc;
    ///
    /// let mut five = Arc::<u32>::try_new_uninit()?;
    ///
    /// // Deferred initialization:
    /// Arc::get_mut(&mut five).unwrap().write(5);
    ///
    /// let five = unsafe { five.assume_init() };
    ///
    /// assert_eq!(*five, 5);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn try_new_uninit() -> Result<Arc<mem::MaybeUninit<T>>, AllocError> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Ok(Arc::from_ptr(Arc::try_allocate_for_layout(
                Layout::new::<T>(),
                |layout| Global.allocate(layout),
                <*mut u8>::cast,
            )?))
        }
    }

    /// 创建一个新的 `Arc`，里面的内容还没有初始化（还不能当作有效值来读），不过内存
    /// 的每个字节都填成了 `0`。如果分配内存失败，就返回错误。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature( allocator_ext)]
    ///
    /// use std::sync::Arc;
    ///
    /// let zero = Arc::<u32>::try_new_zeroed()?;
    /// let zero = unsafe { zero.assume_init() };
    ///
    /// assert_eq!(*zero, 0);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn try_new_zeroed() -> Result<Arc<mem::MaybeUninit<T>>, AllocError> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Ok(Arc::from_ptr(Arc::try_allocate_for_layout(
                Layout::new::<T>(),
                |layout| Global.allocate_zeroed(layout),
                <*mut u8>::cast,
            )?))
        }
    }
}

impl<T, A: Allocator> Arc<T, A> {
    /// 用指定的分配器（申请和归还内存的部件）创建一个新的 `Arc<T>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let five = Arc::new_in(5, System);
    /// ```
    #[inline]
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn new_in(data: T, alloc: A) -> Arc<T, A> {
        // Start the weak pointer count as 1 which is the weak pointer that's
        // held by all the strong pointers (kinda), see std/rc.rs for more info
        let x = Box::new_in(
            ArcInner {
                strong: atomic::AtomicUsize::new(1),
                weak: atomic::AtomicUsize::new(1),
                data,
            },
            alloc,
        );
        let (ptr, alloc) = Box::into_non_null_with_allocator(x);
        // SAFETY: Pointer is valid.
        unsafe { Self::from_inner_in(ptr, alloc) }
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新的 `Arc`，里面的内容还没有初始化（还不能当作有效值来读）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(get_mut_unchecked)]
    /// #![feature(allocator_ext)]
    ///
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let mut five = Arc::<u32, _>::new_uninit_in(System);
    ///
    /// let five = unsafe {
    ///     // Deferred initialization:
    ///     Arc::get_mut_unchecked(&mut five).as_mut_ptr().write(5);
    ///
    ///     five.assume_init()
    /// };
    ///
    /// assert_eq!(*five, 5)
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn new_uninit_in(alloc: A) -> Arc<mem::MaybeUninit<T>, A> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Arc::from_ptr_in(
                Arc::allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| alloc.allocate(layout),
                    <*mut u8>::cast,
                ),
                alloc,
            )
        }
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新的 `Arc`，里面的内容还没有初始化（还不能当作有效值来读），
    /// 并且内存的每个字节都填成了 `0`。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let zero = Arc::<u32, _>::new_zeroed_in(System);
    /// let zero = unsafe { zero.assume_init() };
    ///
    /// assert_eq!(*zero, 0)
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn new_zeroed_in(alloc: A) -> Arc<mem::MaybeUninit<T>, A> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Arc::from_ptr_in(
                Arc::allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| alloc.allocate_zeroed(layout),
                    <*mut u8>::cast,
                ),
                alloc,
            )
        }
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新的 `Arc<T, A>`，同时交给你一个指向这块内存的 `Weak<T, A>`，
    /// 这样你就能构造出一个 `T`，它里面存着一个指向自己的弱指针。
    ///
    /// 一般来说，一个直接或间接引用自身的结构体，不应该
    /// 持有指向自己的强引用，以免造成内存泄漏（该归还的内存没归还）。
    /// 用这个函数，你可以在初始化
    /// `T` 期间、在 `Arc<T, A>` 创建之前就拿到那个弱指针，这样你就能
    /// 克隆它，并把它存进 `T` 里。
    ///
    /// `new_cyclic_in` 会先为 `Arc<T, A>` 分配它要管理的那块内存，
    /// 然后调用你的闭包（可以当作值传递的函数），把指向这块内存的 `Weak<T, A>` 交给它，
    /// 只有在这之后，它才完成 `Arc<T, A>` 的构造，办法是把你的闭包返回的
    /// `T` 放进这块内存。
    ///
    /// 因为新的 `Arc<T, A>` 要等到 `Arc<T, A>::new_cyclic_in`
    /// 返回之后才算完全构造好，所以在你的闭包里对这个弱引用调用 [`upgrade`]
    /// 会失败，得到一个 `None` 值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `data_fn` 触发 panic（程序遇到错误而停止当前操作），这个 panic 会传给调用者，
    /// 而临时的 [`Weak<T>`] 会照常被丢弃。
    ///
    /// # <a id="example"></a>示例
    ///
    /// 见 [`new_cyclic`]
    ///
    /// [`new_cyclic`]: Arc::new_cyclic
    /// [`upgrade`]: Weak::upgrade
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn new_cyclic_in<F>(data_fn: F, alloc: A) -> Arc<T, A>
    where
        F: FnOnce(&Weak<T, A>) -> T,
    {
        // Construct the inner in the "uninitialized" state with a single
        // weak reference.
        let (uninit_ptr, alloc) = Box::into_non_null_with_allocator(Box::new_in(
            ArcInner {
                strong: atomic::AtomicUsize::new(0),
                weak: atomic::AtomicUsize::new(1),
                data: mem::MaybeUninit::<T>::uninit(),
            },
            alloc,
        ));
        let init_ptr: NonNull<ArcInner<T>> = uninit_ptr.cast();

        let weak = Weak { ptr: init_ptr, alloc };

        // It's important we don't give up ownership of the weak pointer, or
        // else the memory might be freed by the time `data_fn` returns. If
        // we really wanted to pass ownership, we could create an additional
        // weak pointer for ourselves, but this would result in additional
        // updates to the weak reference count which might not be necessary
        // otherwise.
        let data = data_fn(&weak);

        // Now we can properly initialize the inner value and turn our weak
        // reference into a strong reference.
        let inner = init_ptr.as_ptr();
        // ignore-tidy-undocumented-unsafe
        unsafe {
            ptr::write(&raw mut (*inner).data, data);

            // The above write to the data field must be visible to any threads which
            // observe a non-zero strong count. Therefore we need at least "Release" ordering
            // in order to synchronize with the `compare_exchange_weak` in `Weak::upgrade`.
            //
            // "Acquire" ordering is not required. When considering the possible behaviors
            // of `data_fn` we only need to look at what it could do with a reference to a
            // non-upgradeable `Weak`:
            // - It can *clone* the `Weak`, increasing the weak reference count.
            // - It can drop those clones, decreasing the weak reference count (but never to zero).
            //
            // These side effects do not impact us in any way, and no other side effects are
            // possible with safe code alone.
            let prev_value = (*inner).strong.fetch_add(1, Release);
            debug_assert_eq!(prev_value, 0, "No prior strong references should exist");

            // Strong references should collectively own a shared weak reference,
            // so don't run the destructor for our old weak reference.
            // Calling into_raw_with_allocator has the double effect of giving us back the allocator,
            // and forgetting the weak reference.
            let alloc = weak.into_raw_with_allocator().1;

            Arc::from_inner_in(init_ptr, alloc)
        }
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新的 `Pin<Arc<T, A>>`。如果 `T` 没有实现 `Unpin`（即使固定后也允许移动的标记），
    /// 那么 `data` 就会被固定（留在内存中的同一个位置），不能再移走。
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn pin_in(data: T, alloc: A) -> Pin<Arc<T, A>>
    where
        A: StaticAllocator,
    {
        // SAFETY: We own and create the pinned pointer.
        unsafe { Pin::new_unchecked(Arc::new_in(data, alloc)) }
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新的 `Pin<Arc<T, A>>`，如果分配内存
    /// 失败，就返回错误。
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn try_pin_in(data: T, alloc: A) -> Result<Pin<Arc<T, A>>, AllocError>
    where
        A: StaticAllocator,
    {
        // SAFETY: We own and create the pinned pointer.
        unsafe { Ok(Pin::new_unchecked(Arc::try_new_in(data, alloc)?)) }
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新的 `Arc<T, A>`，如果分配内存失败就返回错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let five = Arc::try_new_in(5, System)?;
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new_in(data: T, alloc: A) -> Result<Arc<T, A>, AllocError> {
        // Start the weak pointer count as 1 which is the weak pointer that's
        // held by all the strong pointers (kinda), see std/rc.rs for more info
        let x = Box::try_new_in(
            ArcInner {
                strong: atomic::AtomicUsize::new(1),
                weak: atomic::AtomicUsize::new(1),
                data,
            },
            alloc,
        )?;
        let (ptr, alloc) = Box::into_non_null_with_allocator(x);
        // SAFETY: Pointer is valid since we created it.
        Ok(unsafe { Self::from_inner_in(ptr, alloc) })
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新的 `Arc`，里面的内容还没有初始化（还不能当作有效值来读），如果分配内存
    /// 失败，就返回错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    /// #![feature(get_mut_unchecked)]
    ///
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let mut five = Arc::<u32, _>::try_new_uninit_in(System)?;
    ///
    /// let five = unsafe {
    ///     // Deferred initialization:
    ///     Arc::get_mut_unchecked(&mut five).as_mut_ptr().write(5);
    ///
    ///     five.assume_init()
    /// };
    ///
    /// assert_eq!(*five, 5);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new_uninit_in(alloc: A) -> Result<Arc<mem::MaybeUninit<T>, A>, AllocError> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Ok(Arc::from_ptr_in(
                Arc::try_allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| alloc.allocate(layout),
                    <*mut u8>::cast,
                )?,
                alloc,
            ))
        }
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新的 `Arc`，里面的内容还没有初始化（还不能当作有效值来读），
    /// 并且内存的每个字节都填成了 `0`。如果分配内存
    /// 失败，就返回错误。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let zero = Arc::<u32, _>::try_new_zeroed_in(System)?;
    /// let zero = unsafe { zero.assume_init() };
    ///
    /// assert_eq!(*zero, 0);
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn try_new_zeroed_in(alloc: A) -> Result<Arc<mem::MaybeUninit<T>, A>, AllocError> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Ok(Arc::from_ptr_in(
                Arc::try_allocate_for_layout(
                    Layout::new::<T>(),
                    |layout| alloc.allocate_zeroed(layout),
                    <*mut u8>::cast,
                )?,
                alloc,
            ))
        }
    }
    /// 如果这个 `Arc` 恰好只有一个强引用，就返回里面的值。
    ///
    /// 否则，它会返回一个 [`Err`]，里面装的 `Arc`
    /// 就是你传进来的那一个。
    ///
    /// 即使还有弱引用存在，这个操作也会成功。
    ///
    /// 强烈建议你改用 [`Arc::into_inner`]，如果你在
    /// [`Err`] 的情况下并不保留那个 `Arc`。
    /// 立刻丢弃 [`Err`] 值（表达式
    /// `Arc::try_unwrap(this).ok()` 就是这么做的），可能会让强引用计数
    /// 降到零，导致 `Arc` 里面的值也被丢弃。
    /// 例如，如果两个线程同时执行这样一个表达式，
    /// 就会出现竞态条件（结果取决于两个线程谁先谁后），不过这不会带来内存不安全：
    /// 两个线程可能都先检查自己持有的是不是最后一个实例，检查发生在
    /// `Arc::try_unwrap` 里；结果两个线程都发现自己不是，于是两个线程
    /// 都在调用 [`ok`][`Result::ok`] 时把自己的实例扔掉，从而销毁它。
    /// 在这种情况下，`Arc` 里的值会被安全地销毁，
    /// 而且恰好只由其中一个线程来销毁，但两个线程谁都没法
    /// 再使用这个值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let x = Arc::new(3);
    /// assert_eq!(Arc::try_unwrap(x), Ok(3));
    ///
    /// let x = Arc::new(4);
    /// let _y = Arc::clone(&x);
    /// assert_eq!(*Arc::try_unwrap(x).unwrap_err(), 4);
    /// ```
    #[inline]
    #[stable(feature = "arc_unique", since = "1.4.0")]
    pub fn try_unwrap(this: Self) -> Result<T, Self> {
        if this.inner().strong.compare_exchange(1, 0, Relaxed, Relaxed).is_err() {
            return Err(this);
        }

        acquire!(this.inner().strong);

        let this = ManuallyDrop::new(this);
        // SAFETY: Pointer is valid for reads, contains initialised memory,
        // and not dropped multiple times (we return it).
        let elem: T = unsafe { ptr::read(&this.ptr.as_ref().data) };
        // SAFETY: As above, but we explicitly drop the allocator only once
        // upon creating and dropping a weak pointer.
        let alloc: A = unsafe { ptr::read(&this.alloc) }; // copy the allocator

        // Make a weak pointer to clean up the implicit strong-weak reference
        let _weak = Weak { ptr: this.ptr, alloc };

        Ok(elem)
    }

    /// 如果这个 `Arc` 恰好只有一个强引用，就返回里面的值。
    ///
    /// 否则，它会返回 [`None`]，并丢弃这个 `Arc`。
    ///
    /// 即使还有弱引用存在，这个操作也会成功。
    ///
    /// 如果对这个 `Arc` 的每一个克隆都调用 `Arc::into_inner`，
    /// 那么可以保证恰好有一次调用会返回里面的值。
    /// 这尤其意味着里面的值不会被丢弃。
    ///
    /// [`Arc::try_unwrap`] 在概念上和 `Arc::into_inner` 相似，但它
    /// 是为不同的使用场景准备的。如果你还是把它直接当作
    /// `Arc::into_inner` 的替代品来用，比如写成表达式
    /// <code>[Arc::try_unwrap]\(this).[ok][Result::ok]()</code>，那么它并
    /// **不能**给出上一段所描述的那个保证。
    /// 想了解更多，请看下面的示例，并读一读
    /// [`Arc::try_unwrap`] 的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 一个最简单的示例，用来说明 `Arc::into_inner` 给出的保证。
    /// ```ignore-wasm
    /// use std::sync::Arc;
    ///
    /// let x = Arc::new(3);
    /// let y = Arc::clone(&x);
    ///
    /// // Two threads calling `Arc::into_inner` on both clones of an `Arc`:
    /// let x_thread = std::thread::spawn(|| Arc::into_inner(x));
    /// let y_thread = std::thread::spawn(|| Arc::into_inner(y));
    ///
    /// let x_inner_value = x_thread.join().unwrap();
    /// let y_inner_value = y_thread.join().unwrap();
    ///
    /// // One of the threads is guaranteed to receive the inner value:
    /// assert!(matches!(
    ///     (x_inner_value, y_inner_value),
    ///     (None, Some(3)) | (Some(3), None)
    /// ));
    /// // The result could also be `(None, None)` if the threads called
    /// // `Arc::try_unwrap(x).ok()` and `Arc::try_unwrap(y).ok()` instead.
    /// ```
    ///
    /// 一个更贴近实际的示例，用来说明为什么需要 `Arc::into_inner`：
    /// ```ignore-wasm
    /// use std::sync::Arc;
    ///
    /// // Definition of a simple singly linked list using `Arc`:
    /// #[derive(Clone)]
    /// struct LinkedList<T>(Option<Arc<Node<T>>>);
    /// struct Node<T>(T, Option<Arc<Node<T>>>);
    ///
    /// // Dropping a long `LinkedList<T>` relying on the destructor of `Arc`
    /// // can cause a stack overflow. To prevent this, we can provide a
    /// // manual `Drop` implementation that does the destruction in a loop:
    /// impl<T> Drop for LinkedList<T> {
    ///     fn drop(&mut self) {
    ///         let mut link = self.0.take();
    ///         while let Some(arc_node) = link.take() {
    ///             if let Some(Node(_value, next)) = Arc::into_inner(arc_node) {
    ///                 link = next;
    ///             }
    ///         }
    ///     }
    /// }
    ///
    /// // Implementation of `new` and `push` omitted
    /// impl<T> LinkedList<T> {
    ///     /* ... */
    /// #   fn new() -> Self {
    /// #       LinkedList(None)
    /// #   }
    /// #   fn push(&mut self, x: T) {
    /// #       self.0 = Some(Arc::new(Node(x, self.0.take())));
    /// #   }
    /// }
    ///
    /// // The following code could have still caused a stack overflow
    /// // despite the manual `Drop` impl if that `Drop` impl had used
    /// // `Arc::try_unwrap(arc).ok()` instead of `Arc::into_inner(arc)`.
    ///
    /// // Create a long list and clone it
    /// let mut x = LinkedList::new();
    /// let size = 100000;
    /// # let size = if cfg!(miri) { 100 } else { size };
    /// for i in 0..size {
    ///     x.push(i); // Adds i to the front of x
    /// }
    /// let y = x.clone();
    ///
    /// // Drop the clones in parallel
    /// let x_thread = std::thread::spawn(|| drop(x));
    /// let y_thread = std::thread::spawn(|| drop(y));
    /// x_thread.join().unwrap();
    /// y_thread.join().unwrap();
    /// ```
    #[inline]
    #[stable(feature = "arc_into_inner", since = "1.70.0")]
    pub fn into_inner(this: Self) -> Option<T> {
        // Make sure that the ordinary `Drop` implementation isn’t called as well
        let mut this = mem::ManuallyDrop::new(this);

        // Following the implementation of `drop` and `drop_slow`
        if this.inner().strong.fetch_sub(1, Release) != 1 {
            // SAFETY: `this` is not used after this, so the allocator is dropped only once.
            unsafe { ptr::drop_in_place(&mut this.alloc) };
            return None;
        }

        acquire!(this.inner().strong);

        // SAFETY: This mirrors the line
        //
        //     unsafe { ptr::drop_in_place(Self::get_mut_unchecked(self)) };
        //
        // in `drop_slow`. Instead of dropping the value behind the pointer,
        // it is read and eventually returned; `ptr::read` has the same
        // safety conditions as `ptr::drop_in_place`.
        let inner = unsafe { ptr::read(Self::get_mut_unchecked(&mut this)) };
        // SAFETY: Pointer is valid for reads.
        let alloc = unsafe { ptr::read(&this.alloc) };

        drop(Weak { ptr: this.ptr, alloc });

        Some(inner)
    }

    /// 对 `Arc` 里的值做映射（用函数把原值换成结果）。能复用原先的内存就复用。
    ///
    /// 这个函数会把 `Arc` 里那个值的引用传给 `f`，然后把得到的结果返回，结果同样
    /// 装在一个 `Arc` 里。
    ///
    /// 注意：这里用的是关联函数（通过类型名来调用的函数），所以要写成
    /// `Arc::map(a, f)`，而不能写成 `r.map(a)`。这样做是为了
    /// 避免和里面的数据类型的方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let r = Arc::new(7);
    /// let new = Arc::map(r, |i| i + 7);
    /// assert_eq!(*new, 14);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "smart_pointer_map", since = "1.100.0")]
    pub fn map<U>(this: Self, f: impl FnOnce(&T) -> U) -> Arc<U, A> {
        if size_of::<T>() == size_of::<U>()
            && align_of::<T>() == align_of::<U>()
            && Arc::is_unique(&this)
        {
            // ignore-tidy-undocumented-unsafe
            unsafe {
                let (ptr, alloc) = Arc::into_raw_with_allocator(this);
                let value = ptr.read();
                let mut allocation = Arc::from_raw_in(ptr.cast::<mem::MaybeUninit<U>>(), alloc);

                Arc::get_mut_unchecked(&mut allocation).write(f(&value));
                allocation.assume_init()
            }
        } else {
            let output = f(&*this);
            let (ptr, alloc) = Arc::into_raw_with_allocator(this);
            // ignore-tidy-undocumented-unsafe
            unsafe { Arc::decrement_strong_count_in(ptr, &alloc) }

            Arc::new_in(output, alloc)
        }
    }

    /// 尝试对 `Arc` 里的值做映射（用函数把原值换成结果）。能复用原先的内存就复用。
    ///
    /// 这个函数会把 `Arc` 里那个值的引用传给 `f`，如果操作成功，就把得到的结果返回，结果同样
    /// 装在一个 `Arc` 里。
    ///
    /// 注意：这里用的是关联函数（通过类型名来调用的函数），所以要写成
    /// `Arc::try_map(a, f)`，而不能写成 `a.try_map(f)`。这样做是为了
    /// 避免和里面的数据类型的方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(smart_pointer_try_map)]
    ///
    /// use std::sync::Arc;
    ///
    /// let b = Arc::new(7);
    /// let new = Arc::try_map(b, |&i| u32::try_from(i)).unwrap();
    /// assert_eq!(*new, 7);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "smart_pointer_try_map", issue = "144419")]
    pub fn try_map<R>(
        this: Self,
        f: impl FnOnce(&T) -> R,
    ) -> <R::Residual as Residual<Arc<R::Output, A>>>::TryType
    where
        R: Try,
        R::Residual: Residual<Arc<R::Output, A>>,
    {
        if size_of::<T>() == size_of::<R::Output>()
            && align_of::<T>() == align_of::<R::Output>()
            && Arc::is_unique(&this)
        {
            // ignore-tidy-undocumented-unsafe
            unsafe {
                let (ptr, alloc) = Arc::into_raw_with_allocator(this);
                let value = ptr.read();
                let mut allocation =
                    Arc::from_raw_in(ptr.cast::<mem::MaybeUninit<R::Output>>(), alloc);

                Arc::get_mut_unchecked(&mut allocation).write(f(&value)?);
                try { allocation.assume_init() }
            }
        } else {
            let output = f(&*this)?;
            let (ptr, alloc) = Arc::into_raw_with_allocator(this);
            // ignore-tidy-undocumented-unsafe
            unsafe { Arc::decrement_strong_count_in(ptr, &alloc) }

            try { Arc::new_in(output, alloc) }
        }
    }
}

impl<T> Arc<[T]> {
    /// 创建一个新的原子引用计数（引用次数用不可分割的原子操作统计，多个线程同时使用也安全）切片（连续的一段数据），里面的内容还没有初始化（还不能当作有效值来读）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let mut values = Arc::<[u32]>::new_uninit_slice(3);
    ///
    /// // Deferred initialization:
    /// let data = Arc::get_mut(&mut values).unwrap();
    /// data[0].write(1);
    /// data[1].write(2);
    /// data[2].write(3);
    ///
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [1, 2, 3])
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "new_uninit", since = "1.82.0")]
    #[must_use]
    pub fn new_uninit_slice(len: usize) -> Arc<[mem::MaybeUninit<T>]> {
        // ignore-tidy-undocumented-unsafe
        unsafe { Arc::from_ptr(Arc::allocate_for_slice(len)) }
    }

    /// 创建一个新的原子引用计数（引用次数用不可分割的原子操作统计，多个线程同时使用也安全）切片（连续的一段数据），里面的内容还没有初始化（还不能当作有效值来读），而且内存
    /// 的每个字节都填成了 `0`。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let values = Arc::<[u32]>::new_zeroed_slice(3);
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [0, 0, 0])
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "new_zeroed_alloc", since = "1.92.0")]
    #[must_use]
    pub fn new_zeroed_slice(len: usize) -> Arc<[mem::MaybeUninit<T>]> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Arc::from_ptr(Arc::allocate_for_layout(
                Layout::array::<T>(len).unwrap(),
                |layout| Global.allocate_zeroed(layout),
                |mem| mem.cast::<T>().cast_slice(len) as *mut ArcInner<[mem::MaybeUninit<T>]>,
            ))
        }
    }
}

impl<T, A: Allocator> Arc<[T], A> {
    /// 创建一个新的原子引用计数（引用次数用不可分割的原子操作统计，多个线程同时使用也安全）切片（连续的一段数据），里面的内容还没有初始化（还不能当作有效值来读），内存由
    /// 指定的分配器（申请和归还内存的部件）提供。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(get_mut_unchecked)]
    /// #![feature(allocator_ext)]
    ///
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let mut values = Arc::<[u32], _>::new_uninit_slice_in(3, System);
    ///
    /// let values = unsafe {
    ///     // Deferred initialization:
    ///     Arc::get_mut_unchecked(&mut values)[0].as_mut_ptr().write(1);
    ///     Arc::get_mut_unchecked(&mut values)[1].as_mut_ptr().write(2);
    ///     Arc::get_mut_unchecked(&mut values)[2].as_mut_ptr().write(3);
    ///
    ///     values.assume_init()
    /// };
    ///
    /// assert_eq!(*values, [1, 2, 3])
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn new_uninit_slice_in(len: usize, alloc: A) -> Arc<[mem::MaybeUninit<T>], A> {
        // ignore-tidy-undocumented-unsafe
        unsafe { Arc::from_ptr_in(Arc::allocate_for_slice_in(len, &alloc), alloc) }
    }

    /// 创建一个新的原子引用计数（引用次数用不可分割的原子操作统计，多个线程同时使用也安全）切片（连续的一段数据），里面的内容还没有初始化（还不能当作有效值来读），而且内存
    /// 的每个字节都填成了 `0`。内存由指定的分配器（申请和归还内存的部件）提供。
    ///
    /// 想知道这个方法怎么用才对、哪些用法不对，可以看 [`MaybeUninit::zeroed`][zeroed]
    /// 文档里的例子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let values = Arc::<[u32], _>::new_zeroed_slice_in(3, System);
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [0, 0, 0])
    /// ```
    ///
    /// [zeroed]: mem::MaybeUninit::zeroed
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn new_zeroed_slice_in(len: usize, alloc: A) -> Arc<[mem::MaybeUninit<T>], A> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Arc::from_ptr_in(
                Arc::allocate_for_layout(
                    Layout::array::<T>(len).unwrap(),
                    |layout| alloc.allocate_zeroed(layout),
                    |mem| mem.cast::<T>().cast_slice(len) as *mut ArcInner<[mem::MaybeUninit<T>]>,
                ),
                alloc,
            )
        }
    }

    /// 把引用计数切片（连续的一段数据）转换成引用计数数组（长度固定的同类型数据序列）。
    ///
    /// 这个操作不重新分配内存，只是把切片里的同一段数据改按数组类型使用。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `self.len()` 不等于 `N`，就把原来的 `Arc<[T]>` 装进 `Err` 变体（在这里代表失败的那种结果）返回。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(alloc_slice_into_array)]
    /// use std::sync::Arc;
    ///
    /// let arc_slice: Arc<[i32]> = Arc::new([1, 2, 3]);
    ///
    /// let arc_array: Arc<[i32; 3]> = arc_slice.into_array().unwrap();
    /// ```
    #[unstable(feature = "alloc_slice_into_array", issue = "148082")]
    #[inline]
    pub fn into_array<const N: usize>(self) -> Result<Arc<[T; N], A>, Self> {
        if self.len() == N {
            let (ptr, alloc) = Self::into_raw_with_allocator(self);
            let ptr = ptr as *const [T; N];

            // SAFETY: The underlying array of a slice has the exact same layout as an actual array `[T; N]` if `N` is equal to the slice's length.
            let me = unsafe { Arc::from_raw_in(ptr, alloc) };
            Ok(me)
        } else {
            Err(self)
        }
    }
}

impl<T, A: Allocator> Arc<mem::MaybeUninit<T>, A> {
    /// 转换成 `Arc<T>`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 和 [`MaybeUninit::assume_init`] 一样，
    /// 调用者必须保证里面的值
    /// 确实已经初始化（已经放入可以正常读取的值）。
    /// 如果内容还没完全初始化就调用这个方法，
    /// 就会立刻发生未定义行为（Rust 不规定会发生什么）。
    ///
    /// [`MaybeUninit::assume_init`]: mem::MaybeUninit::assume_init
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let mut five = Arc::<u32>::new_uninit();
    ///
    /// // Deferred initialization:
    /// Arc::get_mut(&mut five).unwrap().write(5);
    ///
    /// let five = unsafe { five.assume_init() };
    ///
    /// assert_eq!(*five, 5)
    /// ```
    #[stable(feature = "new_uninit", since = "1.82.0")]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[inline]
    pub unsafe fn assume_init(self) -> Arc<T, A> {
        let (ptr, alloc) = Arc::into_inner_with_allocator(self);
        // ignore-tidy-undocumented-unsafe
        unsafe { Arc::from_inner_in(ptr.cast(), alloc) }
    }
}

impl<T: ?Sized + CloneToUninit> Arc<T> {
    /// 创建一个新的 `Arc<T>`，里面放的是 `value` 的一份克隆（复制出来的副本）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clone_from_ref)]
    /// use std::sync::Arc;
    ///
    /// let hello: Arc<str> = Arc::clone_from_ref("hello");
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "clone_from_ref", issue = "149075")]
    pub fn clone_from_ref(value: &T) -> Arc<T> {
        Arc::clone_from_ref_in(value, Global)
    }

    /// 创建一个新的 `Arc<T>`，里面放的是 `value` 的一份克隆（复制出来的副本），如果分配内存失败就返回错误
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clone_from_ref)]
    /// use std::sync::Arc;
    ///
    /// let hello: Arc<str> = Arc::try_clone_from_ref("hello")?;
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "clone_from_ref", issue = "149075")]
    //#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn try_clone_from_ref(value: &T) -> Result<Arc<T>, AllocError> {
        Arc::try_clone_from_ref_in(value, Global)
    }
}

impl<T: ?Sized + CloneToUninit, A: Allocator> Arc<T, A> {
    /// 用指定的分配器（申请和归还内存的部件）创建一个新的 `Arc<T>`，里面放的是 `value` 的一份克隆（复制出来的副本）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clone_from_ref)]
    /// #![feature(allocator_ext)]
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let hello: Arc<str, System> = Arc::clone_from_ref_in("hello", System);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "clone_from_ref", issue = "149075")]
    //#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn clone_from_ref_in(value: &T, alloc: A) -> Arc<T, A> {
        // `in_progress` drops the allocation if we panic before finishing initializing it.
        let mut in_progress: UniqueArcUninit<T, A> = UniqueArcUninit::new(value, alloc);

        // Initialize with clone of value.
        // ignore-tidy-undocumented-unsafe
        unsafe {
            // Clone. If the clone panics, `in_progress` will be dropped and clean up.
            value.clone_to_uninit(in_progress.data_ptr().cast());
            // Cast type of pointer, now that it is initialized.
            in_progress.into_arc()
        }
    }

    /// 用指定的分配器（申请和归还内存的部件）创建一个新的 `Arc<T>`，里面放的是 `value` 的一份克隆（复制出来的副本），如果分配内存失败就返回错误
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(clone_from_ref)]
    /// #![feature(allocator_ext)]
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let hello: Arc<str, System> = Arc::try_clone_from_ref_in("hello", System)?;
    /// # Ok::<(), std::alloc::AllocError>(())
    /// ```
    #[unstable(feature = "clone_from_ref", issue = "149075")]
    //#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn try_clone_from_ref_in(value: &T, alloc: A) -> Result<Arc<T, A>, AllocError> {
        // `in_progress` drops the allocation if we panic before finishing initializing it.
        let mut in_progress: UniqueArcUninit<T, A> = UniqueArcUninit::try_new(value, alloc)?;

        // Initialize with clone of value.
        // ignore-tidy-undocumented-unsafe
        let initialized_clone = unsafe {
            // Clone. If the clone panics, `in_progress` will be dropped and clean up.
            value.clone_to_uninit(in_progress.data_ptr().cast());
            // Cast type of pointer, now that it is initialized.
            in_progress.into_arc()
        };

        Ok(initialized_clone)
    }
}

impl<T, A: Allocator> Arc<[mem::MaybeUninit<T>], A> {
    /// 转换成 `Arc<[T]>`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 和 [`MaybeUninit::assume_init`] 一样，
    /// 调用者必须保证里面的值
    /// 确实已经初始化（已经放入可以正常读取的值）。
    /// 如果内容还没完全初始化就调用这个方法，
    /// 就会立刻发生未定义行为（Rust 不规定会发生什么）。
    ///
    /// [`MaybeUninit::assume_init`]: mem::MaybeUninit::assume_init
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let mut values = Arc::<[u32]>::new_uninit_slice(3);
    ///
    /// // Deferred initialization:
    /// let data = Arc::get_mut(&mut values).unwrap();
    /// data[0].write(1);
    /// data[1].write(2);
    /// data[2].write(3);
    ///
    /// let values = unsafe { values.assume_init() };
    ///
    /// assert_eq!(*values, [1, 2, 3])
    /// ```
    #[stable(feature = "new_uninit", since = "1.82.0")]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[inline]
    pub unsafe fn assume_init(self) -> Arc<[T], A> {
        let (ptr, alloc) = Arc::into_inner_with_allocator(self);
        // SAFETY: Upheld by caller.
        unsafe { Arc::from_ptr_in(ptr.as_ptr() as _, alloc) }
    }
}

impl<T: ?Sized> Arc<T> {
    /// 用裸指针（不带普通引用的安全保证的指针）创建一个 `Arc<T>`。
    ///
    /// 这个裸指针必须是之前调用下列函数之一时得到的：
    /// [`Arc<U>::into_raw`][into_raw] 或 [`Arc<U>::into_raw_with_allocator`][into_raw_with_allocator]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * 如果用来创建 `Arc<T>` 的指针，并不是
    ///   由 [`Arc<U>::into_raw`][into_raw] 或 [`Arc<U>::into_raw_with_allocator`][into_raw_with_allocator] 返回的，
    ///   这就是未定义行为。
    /// * 如果 `U` 是定长的（大小在编译时就确定），它的大小和对齐要求（数据在内存中的起始地址必须满足的倍数条件）必须和 `T` 相同。如果
    ///   `U` 就是 `T`，这一点自然成立。
    /// * 如果 `U` 是不定长的（大小在编译时不确定），它的数据指针（实际指向数据的那个指针）所指的内容，大小和
    ///   对齐要求必须和 `T` 相同。如果 `Arc<U>` 原本是通过
    ///   `Arc<T>` 创建的，后来又经过[unsized coercion]（转成不定长类型的强制转换）变成了 `Arc<U>`，
    ///   这一点自然成立。
    /// * 注意，如果 `U`（或者 `U` 的数据指针所指的内容）并不是 `T`，只是大小和
    ///   对齐要求相同，那这基本上就相当于对不同类型的引用做 transmute（把同一块内存按另一种类型重新解释）。更多信息见
    ///   [`mem::transmute`][transmute]，那里说明了这种情况下
    ///   有哪些限制。
    /// * 这个裸指针必须指向由全局分配器（为整个程序申请和归还内存的部件）分配的一块内存。
    /// * 调用 `from_raw` 的人必须保证：同一个 `T` 值
    ///   只会被丢弃一次。
    ///
    /// 这个函数是不安全的（调用者要自己保证安全条件），因为用错了可能导致内存不安全，
    /// 即使返回的 `Arc<T>` 从来没有被访问过也一样。
    ///
    /// [into_raw]: Arc::into_raw
    /// [into_raw_with_allocator]: Arc::into_raw_with_allocator
    /// [transmute]: core::mem::transmute
    /// [unsized coercion]: https://doc.rust-lang.org/reference/type-coercions.html#unsized-coercions
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let x = Arc::new("hello".to_owned());
    /// let x_ptr = Arc::into_raw(x);
    ///
    /// unsafe {
    ///     // Convert back to an `Arc` to prevent leak.
    ///     let x = Arc::from_raw(x_ptr);
    ///     assert_eq!(&*x, "hello");
    ///
    ///     // Further calls to `Arc::from_raw(x_ptr)` would be memory-unsafe.
    /// }
    ///
    /// // The memory was freed when `x` went out of scope above, so `x_ptr` is now dangling!
    /// ```
    ///
    /// 把切片转换回它原来的数组：
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let x: Arc<[u32]> = Arc::new([1, 2, 3]);
    /// let x_ptr: *const [u32] = Arc::into_raw(x);
    ///
    /// unsafe {
    ///     let x: Arc<[u32; 3]> = Arc::from_raw(x_ptr.cast::<[u32; 3]>());
    ///     assert_eq!(&*x, &[1, 2, 3]);
    /// }
    /// ```
    #[inline]
    #[stable(feature = "rc_raw", since = "1.17.0")]
    pub unsafe fn from_raw(ptr: *const T) -> Self {
        // SAFETY: Upheld by caller.
        unsafe { Arc::from_raw_in(ptr, Global) }
    }

    /// 消耗 `Arc`（调用后不能再用原来的那个），并返回它包着的指针。
    ///
    /// 为了避免内存泄漏（该归还的内存没归还），必须把这个指针转换回 `Arc`，
    /// 做法是使用 [`Arc::from_raw`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let x = Arc::new("hello".to_owned());
    /// let x_ptr = Arc::into_raw(x);
    /// assert_eq!(unsafe { &*x_ptr }, "hello");
    /// # // Prevent leaks for Miri.
    /// # drop(unsafe { Arc::from_raw(x_ptr) });
    /// ```
    #[must_use = "losing the pointer will leak memory"]
    #[stable(feature = "rc_raw", since = "1.17.0")]
    #[lint::never_returns_null_ptr]
    pub fn into_raw(this: Self) -> *const T {
        let this = ManuallyDrop::new(this);
        Self::as_ptr(&*this)
    }

    /// 把与传入指针关联的 `Arc<T>` 的强引用计数
    /// 加一。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须是通过 `Arc::into_raw` 得到的，并且必须满足
    /// [`Arc::from_raw_in`][from_raw_in] 里规定的那些布局要求（关于数据在内存里的大小和摆放方式的要求）。
    /// 在这个方法执行的整个期间，关联的 `Arc` 实例必须有效（也就是强引用计数至少为
    /// 1），而且 `ptr` 必须指向由全局分配器（为整个程序申请和归还内存的部件）
    /// 分配的一块内存。
    ///
    /// [from_raw_in]: Arc::from_raw_in
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    ///
    /// unsafe {
    ///     let ptr = Arc::into_raw(five);
    ///     Arc::increment_strong_count(ptr);
    ///
    ///     // This assertion is deterministic because we haven't shared
    ///     // the `Arc` between threads.
    ///     let five = Arc::from_raw(ptr);
    ///     assert_eq!(2, Arc::strong_count(&five));
    /// #   // Prevent leaks for Miri.
    /// #   Arc::decrement_strong_count(ptr);
    /// }
    /// ```
    #[inline]
    #[stable(feature = "arc_mutate_strong_count", since = "1.51.0")]
    pub unsafe fn increment_strong_count(ptr: *const T) {
        // SAFETY: Upheld by caller.
        unsafe { Arc::increment_strong_count_in(ptr, Global) }
    }

    /// 把与传入指针关联的 `Arc<T>` 的强引用计数
    /// 减一。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须是通过 `Arc::into_raw` 得到的，并且必须满足
    /// [`Arc::from_raw_in`][from_raw_in] 里规定的那些布局要求（关于数据在内存里的大小和摆放方式的要求）。
    /// 调用这个方法时，与这个指针关联的 `Arc` 实例必须有效（也就是说，强引用计数至少为
    /// 1；强引用计数记录的是有多少个引用共同拥有这份数据），并且 `ptr` 必须指向一块
    /// 由全局分配器（为整个程序申请和释放内存的部件）分配的内存。可以用这个方法来释放最后一个
    /// `Arc` 以及底层存储（真正存放数据的那块内存），但在最后一个 `Arc` 已经被
    /// 释放之后，**不应该**再调用它。
    ///
    /// [from_raw_in]: Arc::from_raw_in
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    ///
    /// unsafe {
    ///     let ptr = Arc::into_raw(five);
    ///     Arc::increment_strong_count(ptr);
    ///
    ///     // Those assertions are deterministic because we haven't shared
    ///     // the `Arc` between threads.
    ///     let five = Arc::from_raw(ptr);
    ///     assert_eq!(2, Arc::strong_count(&five));
    ///     Arc::decrement_strong_count(ptr);
    ///     assert_eq!(1, Arc::strong_count(&five));
    /// }
    /// ```
    #[inline]
    #[stable(feature = "arc_mutate_strong_count", since = "1.51.0")]
    pub unsafe fn decrement_strong_count(ptr: *const T) {
        // SAFETY: Upheld by caller.
        unsafe { Arc::decrement_strong_count_in(ptr, Global) }
    }

    /// 获取指向给定裸指针（不带普通引用的安全保证的指针）背后那块内存的强引用（`Arc`）指针
    /// 的数量。
    ///
    /// 这个方法既不会消耗（调用后就不能再使用）也不会丢弃（清理并释放）这个指针背后的 `Arc`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须指向某个仍然存活（还没被释放）的 `Arc` 所在的那块
    /// 内存中的值（并且指针携带的元数据也必须有效，元数据指地址之外的补充信息），比如 [`Arc::into_raw`]、
    /// [`Arc::into_raw_with_allocator`] 或 [`Arc::as_ptr`] 返回的指针。
    /// `T` 必须和那个值有相同的对齐（起始地址必须是某个数的倍数）。
    /// 在这个方法执行的整个过程中，与之关联的 `Arc` 实例必须有效（也就是说，强引用计数至少为
    /// 1）。
    ///
    /// 要正确使用这个方法，还得格外小心：其他线程（程序里同时运行的其他执行流程）随时都可能改变
    /// 强引用计数，包括在你调用这个方法之后、根据
    /// 得到的结果采取行动之前的这段时间里。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(arc_raw_get_strong)]
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    /// let _also_five = Arc::clone(&five);
    /// let ptr = Arc::into_raw(five);
    ///
    /// unsafe {
    ///     // This assertion is deterministic because we haven't shared
    ///     // the `Arc` between threads.
    ///     assert_eq!(2, Arc::strong_count_from_raw(ptr));
    ///
    ///     // Convert back to an `Arc` to avoid leaking memory.
    ///     let five = Arc::from_raw(ptr);
    ///     assert_eq!(2, Arc::strong_count(&five));
    /// }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "arc_raw_get_strong", issue = "157021")]
    pub unsafe fn strong_count_from_raw(ptr: *const T) -> usize {
        // SAFETY: Upheld by caller.
        let offset = unsafe { data_offset(ptr) };
        // Reverse the offset to find the original ArcInner.
        // SAFETY: Caller ensures this pointer was to an `Arc` allocation,
        // so offsetting must be inbounds.
        let arc_ptr = unsafe { ptr.byte_sub(offset) as *mut ArcInner<T> };
        // SAFETY: Per the above, an `ArcInner` is stored here.
        unsafe { (*arc_ptr).strong.load(Relaxed) }
    }
}

impl<T: ?Sized, A: Allocator> Arc<T, A> {
    /// 返回指向底层分配器（申请和归还内存的部件）的引用。
    ///
    /// 注意：这里用的是关联函数（通过类型名来调用的函数），所以必须写成
    /// `Arc::allocator(&a)`，而不能写成 `a.allocator()`。这样
    /// 做是为了不和内部类型上的方法发生冲突。
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn allocator(this: &Self) -> &A {
        &this.alloc
    }

    /// 消耗 `Arc`（调用后不能再用原来的值），并返回它包着的指针和分配器。
    ///
    /// 为了避免内存泄漏（该归还的内存没归还），必须把这个指针重新转换成 `Arc`，
    /// 使用的方法是 [`Arc::from_raw_in`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let x = Arc::new_in("hello".to_owned(), System);
    /// let (ptr, alloc) = Arc::into_raw_with_allocator(x);
    /// assert_eq!(unsafe { &*ptr }, "hello");
    /// let x = unsafe { Arc::from_raw_in(ptr, alloc) };
    /// assert_eq!(&*x, "hello");
    /// ```
    #[must_use = "losing the pointer will leak memory"]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn into_raw_with_allocator(this: Self) -> (*const T, A) {
        let this = mem::ManuallyDrop::new(this);
        let ptr = Self::as_ptr(&this);
        // SAFETY: `this` is ManuallyDrop so the allocator will not be double-dropped
        let alloc = unsafe { ptr::read(&this.alloc) };
        (ptr, alloc)
    }

    /// 提供一个指向数据的裸指针（不带普通引用的安全保证的指针）。
    ///
    /// 各种引用计数都不会受到任何影响，`Arc` 也不会被消耗。只要
    /// `Arc` 的强引用计数还不为零，这个指针就一直有效。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let x = Arc::new("hello".to_owned());
    /// let y = Arc::clone(&x);
    /// let x_ptr = Arc::as_ptr(&x);
    /// assert_eq!(x_ptr, Arc::as_ptr(&y));
    /// assert_eq!(unsafe { &*x_ptr }, "hello");
    /// ```
    #[must_use]
    #[stable(feature = "rc_as_ptr", since = "1.45.0")]
    #[lint::never_returns_null_ptr]
    pub fn as_ptr(this: &Self) -> *const T {
        let ptr: *mut ArcInner<T> = NonNull::as_ptr(this.ptr);

        // SAFETY: This cannot go through Deref::deref or ArcInnerPtr::inner because
        // this is required to retain raw/mut provenance such that e.g. `get_mut` can
        // write through the pointer after the Arc is recovered through `from_raw`.
        unsafe { &raw mut (*ptr).data }
    }

    /// 用一个裸指针（不带普通引用的安全保证的指针）构建 `Arc<T, A>`。
    ///
    /// 这个裸指针必须是之前调用下面两个方法之一得到的：[`Arc<U,
    /// A>::into_raw`][into_raw] 或 [`Arc<U, A>::into_raw_with_allocator`][into_raw_with_allocator]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * 如果指针不是由下列方法返回的，却用它来创建 `Arc<T, A>`：
    ///   [`Arc<U, A>::into_raw`][into_raw] 或 [`Arc<U, A>::into_raw_with_allocator`][into_raw_with_allocator]，
    ///   这就是未定义行为（编译器不对程序的行为做任何保证，什么都可能发生）。
    /// * 如果 `U` 是固定大小的类型（编译时就知道占多少字节），它必须和 `T` 有相同的大小和对齐。如果
    ///   `U` 就是 `T`，这一条自然成立。
    /// * 如果 `U` 是不固定大小的类型（占多少字节要到运行时才知道），它的数据指针所指的内容必须和
    ///   `T` 有相同的大小和对齐。如果 `Arc<U, A>` 最初是作为
    ///   `Arc<T, A>` 创建的，之后通过 [unsized coercion]（非固定大小强转，一种自动进行的类型转换）变成了 `Arc<U, A>`，
    ///   那么这一点自然成立。
    /// * 注意，如果 `U`（或者 `U` 的数据指针所指的内容）并不是 `T`，只是大小
    ///   和对齐相同，那这基本上就相当于把引用做了 transmute（按另一种类型重新解读同一块内存），变成了
    ///   另一种类型的引用。想了解这种情况下有哪些限制，请看 [`mem::transmute`][transmute]，
    ///   那里有更多说明。
    /// * 这个裸指针必须指向一块由 `alloc` 分配的内存
    /// * 调用 `from_raw` 的人必须保证，某个具体的 `T` 值只会被
    ///   丢弃（清理并释放）一次。
    ///
    /// 这个函数之所以是 unsafe（不安全的，正确性要由调用者自己保证），是因为使用不当可能导致内存不安全，
    /// 即使返回的 `Arc<T>` 从未被访问过。
    ///
    /// [into_raw]: Arc::into_raw
    /// [into_raw_with_allocator]: Arc::into_raw_with_allocator
    /// [transmute]: core::mem::transmute
    /// [unsized coercion]: https://doc.rust-lang.org/reference/type-coercions.html#unsized-coercions
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let x = Arc::new_in("hello".to_owned(), System);
    /// let (x_ptr, alloc) = Arc::into_raw_with_allocator(x);
    ///
    /// unsafe {
    ///     // Convert back to an `Arc` to prevent leak.
    ///     let x = Arc::from_raw_in(x_ptr, System);
    ///     assert_eq!(&*x, "hello");
    ///
    ///     // Further calls to `Arc::from_raw(x_ptr)` would be memory-unsafe.
    /// }
    ///
    /// // The memory was freed when `x` went out of scope above, so `x_ptr` is now dangling!
    /// ```
    ///
    /// 把切片（一段连续数据的视图）转换回它原来的数组：
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let x: Arc<[u32], _> = Arc::new_in([1, 2, 3], System);
    /// let x_ptr: *const [u32] = Arc::into_raw_with_allocator(x).0;
    ///
    /// unsafe {
    ///     let x: Arc<[u32; 3], _> = Arc::from_raw_in(x_ptr.cast::<[u32; 3]>(), System);
    ///     assert_eq!(&*x, &[1, 2, 3]);
    /// }
    /// ```
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub unsafe fn from_raw_in(ptr: *const T, alloc: A) -> Self {
        // SAFETY: Upheld by caller.
        unsafe {
            let offset = data_offset(ptr);

            // Reverse the offset to find the original ArcInner.
            let arc_ptr = ptr.byte_sub(offset) as *mut ArcInner<T>;

            Self::from_ptr_in(arc_ptr, alloc)
        }
    }

    /// 为这块分配的内存创建一个新的 [`Weak`]（弱引用，不会阻止数据被释放）指针。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    ///
    /// let weak_five = Arc::downgrade(&five);
    /// ```
    #[must_use = "this returns a new `Weak` pointer, \
                  without modifying the original `Arc`"]
    #[stable(feature = "arc_weak", since = "1.4.0")]
    pub fn downgrade(this: &Self) -> Weak<T, A>
    where
        A: AllocatorClone,
    {
        // This Relaxed is OK because we're checking the value in the CAS
        // below.
        let mut cur = this.inner().weak.load(Relaxed);

        loop {
            // check if the weak counter is currently "locked"; if so, spin.
            if cur == usize::MAX {
                hint::spin_loop();
                cur = this.inner().weak.load(Relaxed);
                continue;
            }

            // We can't allow the refcount to increase much past `MAX_REFCOUNT`.
            if cur > MAX_REFCOUNT {
                panic_arc_overflow();
            }
            // NOTE: this code currently ignores the possibility of overflow
            // into usize::MAX; in general both Rc and Arc need to be adjusted
            // to deal with overflow.

            // Unlike with Clone(), we need this to be an Acquire read to
            // synchronize with the write coming from `is_unique`, so that the
            // events prior to that write happen before this read.
            match this.inner().weak.compare_exchange_weak(cur, cur + 1, Acquire, Relaxed) {
                Ok(_) => {
                    // Make sure we do not create a dangling Weak
                    debug_assert!(!is_dangling(this.ptr.as_ptr()));
                    return Weak { ptr: this.ptr, alloc: this.alloc.clone() };
                }
                Err(old) => cur = old,
            }
        }
    }

    /// 获取指向这块已分配内存的 [`Weak`] 指针的数量。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个方法本身是安全的，但要正确使用它，还得格外小心。
    /// 其他线程随时都可能改变弱引用计数，
    /// 包括在你调用这个方法之后、根据结果采取行动之前的那段时间里。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    /// let _weak_five = Arc::downgrade(&five);
    ///
    /// // This assertion is deterministic because we haven't shared
    /// // the `Arc` or `Weak` between threads.
    /// assert_eq!(1, Arc::weak_count(&five));
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "arc_counts", since = "1.15.0")]
    pub fn weak_count(this: &Self) -> usize {
        let cnt = this.inner().weak.load(Relaxed);
        // If the weak count is currently locked, the value of the
        // count was 0 just before taking the lock.
        if cnt == usize::MAX { 0 } else { cnt - 1 }
    }

    /// 获取指向这块已分配内存的强引用（`Arc`）指针的数量。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个方法本身是安全的，但要正确使用它，还得格外小心。
    /// 其他线程随时都可能改变强引用计数，
    /// 包括在你调用这个方法之后、根据结果采取行动之前的那段时间里。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    /// let _also_five = Arc::clone(&five);
    ///
    /// // This assertion is deterministic because we haven't shared
    /// // the `Arc` between threads.
    /// assert_eq!(2, Arc::strong_count(&five));
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "arc_counts", since = "1.15.0")]
    pub fn strong_count(this: &Self) -> usize {
        this.inner().strong.load(Relaxed)
    }

    /// 把与给定指针相关联的 `Arc<T>` 的
    /// 强引用计数加一。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须是通过 `Arc::into_raw` 得到的，并且必须满足
    /// [`Arc::from_raw_in`][from_raw_in] 中规定的相同内存布局（数据在内存里的排列方式）要求。
    /// 在这个方法执行的整个过程中，与之关联的 `Arc` 实例必须有效（也就是说，强引用计数至少为
    /// 1），并且 `ptr` 必须指向一块由
    /// `alloc` 分配的内存。
    ///
    /// [from_raw_in]: Arc::from_raw_in
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let five = Arc::new_in(5, System);
    ///
    /// unsafe {
    ///     let (ptr, _alloc) = Arc::into_raw_with_allocator(five);
    ///     Arc::increment_strong_count_in(ptr, System);
    ///
    ///     // This assertion is deterministic because we haven't shared
    ///     // the `Arc` between threads.
    ///     let five = Arc::from_raw_in(ptr, System);
    ///     assert_eq!(2, Arc::strong_count(&five));
    /// #   // Prevent leaks for Miri.
    /// #   Arc::decrement_strong_count_in(ptr, System);
    /// }
    /// ```
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub unsafe fn increment_strong_count_in(ptr: *const T, alloc: A)
    where
        A: AllocatorClone,
    {
        // Retain Arc, but don't touch refcount by wrapping in ManuallyDrop
        // SAFETY: Upheld by caller.
        let arc = unsafe { mem::ManuallyDrop::new(Arc::from_raw_in(ptr, alloc)) };
        // Now increase refcount, but don't drop new refcount either
        let _arc_clone: mem::ManuallyDrop<_> = arc.clone();
    }

    /// 把与给定指针相关联的 `Arc<T>` 的
    /// 强引用计数减一。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须是通过 `Arc::into_raw` 得到的，并且必须满足
    /// [`Arc::from_raw_in`][from_raw_in] 中规定的相同内存布局（数据在内存里的排列方式）要求。
    /// 调用这个方法时，与这个指针关联的 `Arc` 实例必须有效（也就是说，强引用计数至少为
    /// 1），并且 `ptr` 必须指向一块
    /// 由 `alloc` 分配的内存。可以用这个方法来释放最后一个
    /// `Arc` 以及底层存储（真正存放数据的那块内存），但在最后一个 `Arc` 已经被
    /// 释放之后，**不应该**再调用它。
    ///
    /// [from_raw_in]: Arc::from_raw_in
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::sync::Arc;
    /// use std::alloc::System;
    ///
    /// let five = Arc::new_in(5, System);
    ///
    /// unsafe {
    ///     let (ptr, _alloc) = Arc::into_raw_with_allocator(five);
    ///     Arc::increment_strong_count_in(ptr, System);
    ///
    ///     // Those assertions are deterministic because we haven't shared
    ///     // the `Arc` between threads.
    ///     let five = Arc::from_raw_in(ptr, System);
    ///     assert_eq!(2, Arc::strong_count(&five));
    ///     Arc::decrement_strong_count_in(ptr, System);
    ///     assert_eq!(1, Arc::strong_count(&five));
    /// }
    /// ```
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub unsafe fn decrement_strong_count_in(ptr: *const T, alloc: A) {
        // SAFETY: Upheld by caller.
        unsafe { drop(Arc::from_raw_in(ptr, alloc)) };
    }

    #[inline]
    fn inner(&self) -> &ArcInner<T> {
        // SAFETY: While this arc is alive we're guaranteed
        // that the inner pointer is valid. Furthermore, we know that the
        // `ArcInner` structure itself is `Sync` if the inner data is
        // `Sync` as well, so we're ok loaning out an immutable pointer to these
        // contents.
        unsafe { self.ptr.as_ref() }
    }

    // Non-inlined part of `drop`.
    #[inline(never)]
    unsafe fn drop_slow(&mut self) {
        // Drop the weak ref collectively held by all strong references when this
        // variable goes out of scope. This ensures that the memory is deallocated
        // even if the destructor of `T` panics.
        // Take a reference to `self.alloc` instead of cloning because 1. it'll last long
        // enough, and 2. you should be able to drop `Arc`s with unclonable allocators
        let _weak = Weak { ptr: self.ptr, alloc: &self.alloc };

        // Destroy the data at this time, even though we must not free the box
        // allocation itself (there might still be weak pointers lying around).
        // We cannot use `get_mut_unchecked` here, because `self.alloc` is borrowed.
        // ignore-tidy-undocumented-unsafe
        unsafe { ptr::drop_in_place(&mut (*self.ptr.as_ptr()).data) };
    }

    /// 如果两个 `Arc` 指向同一块已分配的内存，就返回 `true`，其思路类似于
    /// [`ptr::addr_eq`]。这个函数会忽略宽指针（自身还附带元数据的指针）的元数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    /// let same_five = Arc::clone(&five);
    /// let other_five = Arc::new(5);
    ///
    /// assert!(Arc::ptr_eq(&five, &same_five));
    /// assert!(!Arc::ptr_eq(&five, &other_five));
    /// ```
    ///
    /// [`ptr::eq`]: core::ptr::eq "ptr::eq"
    #[inline]
    #[must_use]
    #[stable(feature = "ptr_eq", since = "1.17.0")]
    pub fn ptr_eq(this: &Self, other: &Self) -> bool {
        ptr::addr_eq(this.ptr.as_ptr(), other.ptr.as_ptr())
    }
}

impl<T: ?Sized> Arc<T> {
    /// 分配一个 `ArcInner<T>`，为内部值留出足够的空间；这个内部值
    /// 可能是不固定大小的类型，它采用给定的内存布局（数据在内存里的排列方式）。
    ///
    /// 函数 `mem_to_arcinner` 会被调用，调用时传入的是数据指针，它
    /// 必须返回指向 `ArcInner<T>` 的指针（这个指针可能是宽指针）。
    #[cfg(not(no_global_oom_handling))]
    unsafe fn allocate_for_layout(
        value_layout: Layout,
        allocate: impl FnOnce(Layout) -> Result<NonNull<[u8]>, AllocError>,
        mem_to_arcinner: impl FnOnce(*mut u8) -> *mut ArcInner<T>,
    ) -> *mut ArcInner<T> {
        let layout = arcinner_layout_for_value_layout(value_layout);

        let ptr = allocate(layout).unwrap_or_else(|_| handle_alloc_error(layout));

        // ignore-tidy-undocumented-unsafe
        unsafe { Self::initialize_arcinner(ptr, layout, mem_to_arcinner) }
    }

    /// 分配一个 `ArcInner<T>`，为内部值留出足够的空间；这个内部值
    /// 可能是不固定大小的类型，它采用给定的内存布局（数据在内存里的排列方式），
    /// 如果分配失败，就返回一个错误。
    ///
    /// 函数 `mem_to_arcinner` 会被调用，调用时传入的是数据指针，它
    /// 必须返回指向 `ArcInner<T>` 的指针（这个指针可能是宽指针）。
    unsafe fn try_allocate_for_layout(
        value_layout: Layout,
        allocate: impl FnOnce(Layout) -> Result<NonNull<[u8]>, AllocError>,
        mem_to_arcinner: impl FnOnce(*mut u8) -> *mut ArcInner<T>,
    ) -> Result<*mut ArcInner<T>, AllocError> {
        let layout = arcinner_layout_for_value_layout(value_layout);

        let ptr = allocate(layout)?;

        // ignore-tidy-undocumented-unsafe
        let inner = unsafe { Self::initialize_arcinner(ptr, layout, mem_to_arcinner) };

        Ok(inner)
    }

    unsafe fn initialize_arcinner(
        ptr: NonNull<[u8]>,
        layout: Layout,
        mem_to_arcinner: impl FnOnce(*mut u8) -> *mut ArcInner<T>,
    ) -> *mut ArcInner<T> {
        let inner = mem_to_arcinner(ptr.as_non_null_ptr().as_ptr());
        // SAFETY: Upheld by caller.
        debug_assert_eq!(unsafe { Layout::for_value_raw(inner) }, layout);

        // ignore-tidy-undocumented-unsafe
        unsafe {
            (&raw mut (*inner).strong).write(atomic::AtomicUsize::new(1));
            (&raw mut (*inner).weak).write(atomic::AtomicUsize::new(1));
        }

        inner
    }
}

impl<T: ?Sized, A: Allocator> Arc<T, A> {
    /// 分配一个 `ArcInner<T>`，为一个不固定大小的内部值留出足够的空间。
    #[inline]
    #[cfg(not(no_global_oom_handling))]
    unsafe fn allocate_for_ptr_in(ptr: *const T, alloc: &A) -> *mut ArcInner<T> {
        // Allocate for the `ArcInner<T>` using the given value.
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Arc::allocate_for_layout(
                Layout::for_value_raw(ptr),
                |layout| alloc.allocate(layout),
                |mem| mem.with_metadata_of(ptr as *const ArcInner<T>),
            )
        }
    }

    #[cfg(not(no_global_oom_handling))]
    fn from_box_in(src: Box<T, A>) -> Arc<T, A> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let value_size = size_of_val(&*src);
            let ptr = Self::allocate_for_ptr_in(&*src, Box::allocator(&src));

            // Copy value as bytes
            ptr::copy_nonoverlapping(
                (&raw const *src) as *const u8,
                (&raw mut (*ptr).data) as *mut u8,
                value_size,
            );

            // Free the allocation without dropping its contents
            let (bptr, alloc) = Box::into_raw_with_allocator(src);
            let src = Box::from_raw_in(bptr as *mut mem::ManuallyDrop<T>, &alloc);
            drop(src);

            Self::from_ptr_in(ptr, alloc)
        }
    }
}

impl<T> Arc<[T]> {
    /// 分配一个具有给定长度的 `ArcInner<[T]>`。
    #[cfg(not(no_global_oom_handling))]
    unsafe fn allocate_for_slice(len: usize) -> *mut ArcInner<[T]> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Self::allocate_for_layout(
                Layout::array::<T>(len).unwrap(),
                |layout| Global.allocate(layout),
                |mem| mem.cast::<T>().cast_slice(len) as *mut ArcInner<[T]>,
            )
        }
    }

    /// 把切片（一段连续数据的视图）中的元素复制到新分配的 `Arc<[T]>` 中。
    ///
    /// 这个函数是 unsafe（不安全的，正确性要由调用者自己保证）的，因为调用者必须接管这些元素的所有权，或者要求 `T: Copy`，
    /// 或者要求 `T: TrivialClone`。
    #[cfg(not(no_global_oom_handling))]
    unsafe fn copy_from_slice(v: &[T]) -> Arc<[T]> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let ptr = Self::allocate_for_slice(v.len());

            ptr::copy_nonoverlapping(v.as_ptr(), (&raw mut (*ptr).data) as *mut T, v.len());

            Self::from_ptr(ptr)
        }
    }

    /// 用一个已知元素个数的迭代器（用来逐个产出元素的对象）构建 `Arc<[T]>`。
    ///
    /// 如果元素个数是错的，行为就是未定义的（编译器不做任何保证，什么都可能发生）。
    #[cfg(not(no_global_oom_handling))]
    unsafe fn from_iter_exact(iter: impl Iterator<Item = T>, len: usize) -> Arc<[T]> {
        // Panic guard while cloning T elements.
        // In the event of a panic, elements that have been written
        // into the new ArcInner will be dropped, then the memory freed.
        struct Guard<T> {
            mem: NonNull<u8>,
            elems: *mut T,
            layout: Layout,
            n_elems: usize,
        }

        impl<T> Drop for Guard<T> {
            fn drop(&mut self) {
                // ignore-tidy-undocumented-unsafe
                unsafe {
                    let slice = from_raw_parts_mut(self.elems, self.n_elems);
                    ptr::drop_in_place(slice);

                    Global.deallocate(self.mem, self.layout);
                }
            }
        }

        // ignore-tidy-undocumented-unsafe
        unsafe {
            let ptr = Self::allocate_for_slice(len);

            let mem = ptr as *mut _ as *mut u8;
            let layout = Layout::for_value_raw(ptr);

            // Pointer to first element
            let elems = (&raw mut (*ptr).data) as *mut T;

            let mut guard = Guard { mem: NonNull::new_unchecked(mem), elems, layout, n_elems: 0 };

            for (i, item) in iter.enumerate() {
                ptr::write(elems.add(i), item);
                guard.n_elems += 1;
            }

            // All clear. Forget the guard so it doesn't free the new ArcInner.
            mem::forget(guard);

            Self::from_ptr(ptr)
        }
    }
}

impl<T, A: Allocator> Arc<[T], A> {
    /// 分配一个具有给定长度的 `ArcInner<[T]>`。
    #[inline]
    #[cfg(not(no_global_oom_handling))]
    unsafe fn allocate_for_slice_in(len: usize, alloc: &A) -> *mut ArcInner<[T]> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Arc::allocate_for_layout(
                Layout::array::<T>(len).unwrap(),
                |layout| alloc.allocate(layout),
                |mem| mem.cast::<T>().cast_slice(len) as *mut ArcInner<[T]>,
            )
        }
    }
}

/// 用于 `From<&[T]>` 的特化（为特定类型提供专门实现的机制）trait。
#[cfg(not(no_global_oom_handling))]
trait ArcFromSlice<T> {
    fn from_slice(slice: &[T]) -> Self;
}

#[cfg(not(no_global_oom_handling))]
impl<T: Clone> ArcFromSlice<T> for Arc<[T]> {
    #[inline]
    default fn from_slice(v: &[T]) -> Self {
        // ignore-tidy-undocumented-unsafe
        unsafe { Self::from_iter_exact(v.iter().cloned(), v.len()) }
    }
}

#[cfg(not(no_global_oom_handling))]
impl<T: TrivialClone> ArcFromSlice<T> for Arc<[T]> {
    #[inline]
    fn from_slice(v: &[T]) -> Self {
        // SAFETY: `T` implements `TrivialClone`, so this is sound and equivalent
        // to the above.
        unsafe { Arc::copy_from_slice(v) }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized, A: AllocatorClone> Clone for Arc<T, A> {
    /// 克隆这个 `Arc` 指针。
    ///
    /// 这会创建另一个指向同一块已分配内存的指针，并让
    /// 强引用计数增加。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    ///
    /// let _ = Arc::clone(&five);
    /// ```
    #[inline]
    fn clone(&self) -> Arc<T, A> {
        // Using a relaxed ordering is alright here, as knowledge of the
        // original reference prevents other threads from erroneously deleting
        // the object.
        //
        // As explained in the [Boost documentation][1], Increasing the
        // reference counter can always be done with memory_order_relaxed: New
        // references to an object can only be formed from an existing
        // reference, and passing an existing reference from one thread to
        // another must already provide any required synchronization.
        //
        // [1]: (www.boost.org/doc/libs/1_55_0/doc/html/atomic/usage_examples.html)
        let old_size = self.inner().strong.fetch_add(1, Relaxed);

        // However we need to guard against massive refcounts in case someone is `mem::forget`ing
        // Arcs. If we don't do this the count can overflow and users will use-after free. This
        // branch will never be taken in any realistic program. We abort because such a program is
        // incredibly degenerate, and we don't care to support it.
        //
        // This check is not 100% water-proof: we error when the refcount grows beyond `isize::MAX`.
        // But we do that check *after* having done the increment, so there is a chance here that
        // the worst already happened and we actually do overflow the `usize` counter. However, that
        // requires the counter to grow from `isize::MAX` to `usize::MAX` between the increment
        // above and the `abort` below, which seems exceedingly unlikely.
        //
        // This is a global invariant, and also applies when using a compare-exchange loop to increment
        // counters in other methods.
        // Otherwise, the counter could be brought to an almost-overflow using a compare-exchange loop,
        // and then overflow using a few `fetch_add`s.
        if old_size > MAX_REFCOUNT {
            intrinsics::abort_immediate();
        }

        // SAFETY: Pointer is valid & allocator corresponds to the one used to allocate it.
        unsafe { Self::from_inner_in(self.ptr, self.alloc.clone()) }
    }
}

#[unstable(feature = "ergonomic_clones", issue = "132290")]
impl<T: ?Sized, A: AllocatorClone> UseCloned for Arc<T, A> {}

#[unstable(feature = "share_trait", issue = "156756")]
impl<T: ?Sized, A: AllocatorClone> Share for Arc<T, A> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized, A: Allocator> Deref for Arc<T, A> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &T {
        &self.inner().data
    }
}

// The API of this pointer type enforces that if the `T` is pinned, then *all*
// clones of this `Arc<T>` are wrapped as `Pin<Arc<T>>`. Since an `&Arc<T>`
// could be used to obtain an `Arc<T>` that is not wrapped in `Pin` (and later
// used with `Arc::get_mut`), this means that this type treats `&Arc<T>` as
// evidence that the `T` is not pinned. The implementations of various traits
// are written accordingly. Since this type is not fundamental, downstream
// crates cannot provide malicious implementations of any of the traits relevant
// for `Pin`.
#[unstable(feature = "pin_coerce_unsized_trait", issue = "150112")]
unsafe impl<T: ?Sized, A: StaticAllocator> PinSafePointer for Arc<T, A> {}

#[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl<T: ?Sized, A: Allocator> DerefPure for Arc<T, A> {}

#[unstable(feature = "legacy_receiver_trait", issue = "none")]
impl<T: ?Sized> LegacyReceiver for Arc<T> {}

#[cfg(not(no_global_oom_handling))]
impl<T: ?Sized + CloneToUninit, A: AllocatorClone> Arc<T, A> {
    /// 为给定的 `Arc` 生成一个可变引用。
    ///
    /// 如果还有其他 `Arc` 指针指向同一块已分配的内存，那么 `make_mut` 会
    /// 把内部的值 [`clone`] 到一块新分配的内存里，以保证你是它唯一的主人。这种做法也
    /// 叫做写时复制（clone-on-write）。
    ///
    /// 不过，如果没有其他 `Arc` 指针指向这块内存，只存在一些 [`Weak`]
    /// 指针，那么这些 [`Weak`] 指针会被断开关联，内部的值不会
    /// 被克隆。
    ///
    /// 另请参阅 [`get_mut`]，它会直接失败，而不会克隆内部的值，
    /// 也不会断开 [`Weak`] 指针的关联。
    ///
    /// [`clone`]: Clone::clone
    /// [`get_mut`]: Arc::get_mut
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let mut data = Arc::new(5);
    ///
    /// *Arc::make_mut(&mut data) += 1;         // Won't clone anything
    /// let mut other_data = Arc::clone(&data); // Won't clone inner data
    /// *Arc::make_mut(&mut data) += 1;         // Clones inner data
    /// *Arc::make_mut(&mut data) += 1;         // Won't clone anything
    /// *Arc::make_mut(&mut other_data) *= 2;   // Won't clone anything
    ///
    /// // Now `data` and `other_data` point to different allocations.
    /// assert_eq!(*data, 8);
    /// assert_eq!(*other_data, 12);
    /// ```
    ///
    /// [`Weak`] 指针会被断开关联的情况：
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let mut data = Arc::new(75);
    /// let weak = Arc::downgrade(&data);
    ///
    /// assert!(75 == *data);
    /// assert!(75 == *weak.upgrade().unwrap());
    ///
    /// *Arc::make_mut(&mut data) += 1;
    ///
    /// assert!(76 == *data);
    /// assert!(weak.upgrade().is_none());
    /// ```
    #[inline]
    #[stable(feature = "arc_unique", since = "1.4.0")]
    pub fn make_mut(this: &mut Self) -> &mut T {
        let size_of_val = size_of_val::<T>(&**this);

        // Note that we hold both a strong reference and a weak reference.
        // Thus, releasing our strong reference only will not, by itself, cause
        // the memory to be deallocated.
        //
        // Use Acquire to ensure that we see any writes to `weak` that happen
        // before release writes (i.e., decrements) to `strong`. Since we hold a
        // weak count, there's no chance the ArcInner itself could be
        // deallocated.
        if this.inner().strong.compare_exchange(1, 0, Acquire, Relaxed).is_err() {
            // Another strong pointer exists, so we must clone.
            *this = Arc::clone_from_ref_in(&**this, this.alloc.clone());
        } else if this.inner().weak.load(Relaxed) != 1 {
            // Relaxed suffices in the above because this is fundamentally an
            // optimization: we are always racing with weak pointers being
            // dropped. Worst case, we end up allocated a new Arc unnecessarily.

            // We removed the last strong ref, but there are additional weak
            // refs remaining. We'll move the contents to a new Arc, and
            // invalidate the other weak refs.

            // Note that it is not possible for the read of `weak` to yield
            // usize::MAX (i.e., locked), since the weak count can only be
            // locked by a thread with a strong reference.

            // Guard against panics while using the allocator.
            // If we unwind before the Arc is overwritten, we expose a strong
            // count of 0, resulting in a UAF (#155746, #157203).
            // Until the new Arc is written, the old Arc must remain valid
            struct Guard<'a, T: ?Sized> {
                inner: &'a ArcInner<T>,
            }
            impl<'a, T: ?Sized> Drop for Guard<'a, T> {
                fn drop(&mut self) {
                    self.inner.strong.store(1, Release);
                }
            }
            let guard = Guard { inner: this.inner() };

            // Can just steal the data, all that's left is Weaks
            // Note that this can panic in two ways:
            // - The allocation can fail
            // - The allocator clone can fail
            let mut in_progress: UniqueArcUninit<T, A> =
                UniqueArcUninit::new(&**this, this.alloc.clone());

            // ignore-tidy-undocumented-unsafe
            unsafe {
                // Initialize `in_progress` with move of **this.
                // We have to express this in terms of bytes because `T: ?Sized`; there is no
                // operation that just copies a value based on its `size_of_val()`.
                ptr::copy_nonoverlapping(
                    ptr::from_ref(&**this).cast::<u8>(),
                    in_progress.data_ptr().cast::<u8>(),
                    size_of_val,
                );

                // We are now safe from panics.
                mem::forget(guard);

                // Materialize our own implicit weak pointer, so that it can clean
                // up the ArcInner as needed.
                // Make sure the allocator is not leaked when the Arc is overwritten.
                // Only drop at the end of the scope to avoid panics.
                let _weak = Weak { ptr: this.ptr, alloc: ptr::read(&this.alloc) };

                ptr::write(this, in_progress.into_arc());
            }
        } else {
            // We were the sole reference of either kind; bump back up the
            // strong ref count.
            this.inner().strong.store(1, Release);
        }

        // SAFETY: As with `get_mut()`, our reference was
        // either unique to begin with, or became one upon cloning the contents.
        unsafe { Self::get_mut_unchecked(this) }
    }
}

impl<T: Clone, A: Allocator> Arc<T, A> {
    /// 如果我们是 `T` 唯一的引用，就把它解包拿出来；否则，克隆 `T`，并返回
    /// 克隆出来的那个。
    ///
    /// 假设 `arc_t` 的类型是 `Arc<T>`，那么这个函数在效果上等同于
    /// `(*arc_t).clone()`，但会尽可能避免克隆内部的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # use std::{ptr, sync::Arc};
    /// let inner = String::from("test");
    /// let ptr = inner.as_ptr();
    ///
    /// let arc = Arc::new(inner);
    /// let inner = Arc::unwrap_or_clone(arc);
    /// // The inner value was not cloned
    /// assert!(ptr::eq(ptr, inner.as_ptr()));
    ///
    /// let arc = Arc::new(inner);
    /// let arc2 = arc.clone();
    /// let inner = Arc::unwrap_or_clone(arc);
    /// // Because there were 2 references, we had to clone the inner value.
    /// assert!(!ptr::eq(ptr, inner.as_ptr()));
    /// // `arc2` is the last reference, so when we unwrap it we get back
    /// // the original `String`.
    /// let inner = Arc::unwrap_or_clone(arc2);
    /// assert!(ptr::eq(ptr, inner.as_ptr()));
    /// ```
    #[inline]
    #[stable(feature = "arc_unwrap_or_clone", since = "1.76.0")]
    pub fn unwrap_or_clone(this: Self) -> T {
        Arc::try_unwrap(this).unwrap_or_else(|arc| (*arc).clone())
    }
}

impl<T: ?Sized, A: Allocator> Arc<T, A> {
    /// 返回一个指向给定 `Arc` 内部数据的可变引用，前提是
    /// 没有其他 `Arc` 或 [`Weak`] 指针指向同一块已分配的内存。
    ///
    /// 否则返回 [`None`]，因为修改一个被共享的值
    /// 是不安全的。
    ///
    /// 另请参阅 [`make_mut`][make_mut]：如果还存在其他指针，它会 [`clone`][clone]
    /// 内部的值。这里说的其他指针，指的是同一块内存上的其他 `Arc` 指针。
    ///
    /// [make_mut]: Arc::make_mut
    /// [clone]: Clone::clone
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let mut x = Arc::new(3);
    /// *Arc::get_mut(&mut x).unwrap() = 4;
    /// assert_eq!(*x, 4);
    ///
    /// let _y = Arc::clone(&x);
    /// assert!(Arc::get_mut(&mut x).is_none());
    /// ```
    #[inline]
    #[stable(feature = "arc_unique", since = "1.4.0")]
    pub fn get_mut(this: &mut Self) -> Option<&mut T> {
        if Self::is_unique(this) {
            // SAFETY: We're guaranteed that the pointer
            // returned is the *only* pointer that will ever be returned to T. Our
            // reference count is guaranteed to be 1 at this point, and we required
            // the Arc itself to be `mut`, so we're returning the only possible
            // reference to the inner data.
            unsafe { Some(Arc::get_mut_unchecked(this)) }
        } else {
            None
        }
    }

    /// 返回一个指向给定 `Arc` 内部数据的可变引用，
    /// 不做任何检查。
    ///
    /// 另请参阅 [`get_mut`]，它是安全的，并且会做适当的检查。
    ///
    /// [`get_mut`]: Arc::get_mut
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果存在其他指向同一块已分配内存的 `Arc` 或 [`Weak`] 指针，那么
    /// 在返回的借用（暂时把数据交给别人使用）仍然有效期间，它们都不能被解引用（顺着指针去访问数据），也不能有尚未结束的借用；
    /// 并且它们内部的类型必须和这个 Arc 内部的类型
    /// 完全相同（包括生命周期，即引用保持有效的期限）。如果不存在这样的指针，这一点自然成立，
    /// 比如刚调用完 `Arc::new` 之后。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(get_mut_unchecked)]
    ///
    /// use std::sync::Arc;
    ///
    /// let mut x = Arc::new(String::new());
    /// unsafe {
    ///     Arc::get_mut_unchecked(&mut x).push_str("foo")
    /// }
    /// assert_eq!(*x, "foo");
    /// ```
    /// 指向同一块已分配内存的其他 `Arc` 指针，必须是同一个类型的。
    /// ```no_run
    /// #![feature(get_mut_unchecked)]
    ///
    /// use std::sync::Arc;
    ///
    /// let x: Arc<str> = Arc::from("Hello, world!");
    /// let mut y: Arc<[u8]> = x.clone().into();
    /// unsafe {
    ///     // this is Undefined Behavior, because x's inner type is str, not [u8]
    ///     Arc::get_mut_unchecked(&mut y).fill(0xff); // 0xff is invalid in UTF-8
    /// }
    /// println!("{}", &*x); // Invalid UTF-8 in a str
    /// ```
    /// 指向同一块已分配内存的其他 `Arc` 指针，必须是完全相同的类型，包括生命周期也要相同。
    /// ```no_run
    /// #![feature(get_mut_unchecked)]
    ///
    /// use std::sync::Arc;
    ///
    /// let x: Arc<&str> = Arc::new("Hello, world!");
    /// {
    ///     let s = String::from("Oh, no!");
    ///     let mut y: Arc<&str> = x.clone();
    ///     unsafe {
    ///         // this is Undefined Behavior, because x's inner type
    ///         // is &'long str, not &'short str
    ///         *Arc::get_mut_unchecked(&mut y) = &s;
    ///     }
    /// }
    /// println!("{}", &*x); // Use-after-free
    /// ```
    #[inline]
    #[unstable(feature = "get_mut_unchecked", issue = "63292")]
    pub unsafe fn get_mut_unchecked(this: &mut Self) -> &mut T {
        // We are careful to *not* create a reference covering the "count" fields, as
        // this would alias with concurrent access to the reference counts (e.g. by `Weak`).
        // ignore-tidy-undocumented-unsafe
        unsafe { &mut (*this.ptr.as_ptr()).data }
    }

    /// 判断它是否是指向底层数据的唯一引用。
    ///
    /// 如果没有其他 `Arc` 或 [`Weak`] 指针指向同一块已分配的内存，就返回 `true`；
    /// 否则返回 `false`。
    ///
    /// 如果这个函数返回 `true`，那么可以保证，调用 [`get_mut_unchecked`] 是安全的，
    /// 也就是说，只要在这期间没有发生克隆，就可以在这个 `Arc` 上调用它。
    ///
    /// 如果其他线程能通过共享引用（允许多处同时使用的引用）调用 `clone` 或
    /// `downgrade`，这个结果就可能过时。请确保你独占地
    /// 访问这个 `Arc`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(arc_is_unique)]
    ///
    /// use std::sync::Arc;
    ///
    /// let x = Arc::new(3);
    /// assert!(Arc::is_unique(&x));
    ///
    /// let y = Arc::clone(&x);
    /// assert!(!Arc::is_unique(&x));
    /// drop(y);
    ///
    /// // Weak references also count, because they could be upgraded at any time.
    /// let z = Arc::downgrade(&x);
    /// assert!(!Arc::is_unique(&x));
    /// ```
    ///
    /// # <a id="pointer-invalidation"></a>指针失效
    ///
    /// 这个函数的返回值总是和 `Arc::get_mut(arc).is_some()` 相同。不过，
    /// 和那个操作不同的是，它不会产生任何指向底层数据的可变引用，
    /// 这意味着这次调用不会让任何指向 `Arc` 内部数据的指针失效。因此，下面
    /// 这段代码是有效的：
    ///
    /// ```
    /// #![feature(arc_is_unique)]
    ///
    /// use std::sync::Arc;
    ///
    /// let arc = Arc::new(5);
    /// let pointer: *const i32 = &*arc;
    /// assert!(Arc::is_unique(&arc));
    /// assert_eq!(unsafe { *pointer }, 5);
    /// ```
    ///
    /// 如果做下面这些改动，这个示例就会变得不健全（不再保证内存安全）：
    ///
    /// - 用 `Arc::get_mut` 创建可变引用，同时还通过
    ///   `pointer` 访问那个值。
    /// - 在解引用 `pointer` 之前就丢弃 `arc`，使它变成悬垂指针（指向已经释放的内存）。
    ///
    /// # <a id="atomic-orderings"></a>原子操作的顺序
    ///
    /// 其他指向同一块已分配内存的 `Arc` 指针如果被并发地丢弃，就会和这次
    /// 调用同步——也就是说，这次调用会在底层的强、弱引用计数上执行一次 `Acquire` 操作
    /// （“获取”，一种用来和其他线程同步的内存顺序）。这样就保证了调用 `get_mut_unchecked` 是安全的。
    ///
    /// 注意，这个操作需要给弱引用计数加锁，所以并发调用
    /// `downgrade` 时可能会短暂地自旋等待（反复循环检查，直到可以继续为止）。
    ///
    /// [`get_mut_unchecked`]: Self::get_mut_unchecked
    #[inline]
    #[unstable(feature = "arc_is_unique", issue = "138938")]
    pub fn is_unique(this: &Self) -> bool {
        // lock the weak pointer count if we appear to be the sole weak pointer
        // holder.
        //
        // The acquire label here ensures a happens-before relationship with any
        // writes to `strong` (in particular in `Weak::upgrade`) prior to decrements
        // of the `weak` count (via `Weak::drop`, which uses release). If the upgraded
        // weak ref was never dropped, the CAS here will fail so we do not care to synchronize.
        if this.inner().weak.compare_exchange(1, usize::MAX, Acquire, Relaxed).is_ok() {
            // This needs to be an `Acquire` to synchronize with the decrement of the `strong`
            // counter in `drop` -- the only access that happens when any but the last reference
            // is being dropped.
            let unique = this.inner().strong.load(Acquire) == 1;

            // The release write here synchronizes with a read in `downgrade`,
            // effectively preventing the above read of `strong` from happening
            // after the write.
            this.inner().weak.store(1, Release); // release the lock
            unique
        } else {
            false
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<#[may_dangle] T: ?Sized, A: Allocator> Drop for Arc<T, A> {
    /// 丢弃这个 `Arc`。
    ///
    /// 这会让强引用计数减一。如果强引用
    /// 计数变成零，那么剩下的其他引用（如果有的话）只可能是
    /// [`Weak`]，所以我们用 `drop` 丢弃内部的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// struct Foo;
    ///
    /// impl Drop for Foo {
    ///     fn drop(&mut self) {
    ///         println!("dropped!");
    ///     }
    /// }
    ///
    /// let foo  = Arc::new(Foo);
    /// let foo2 = Arc::clone(&foo);
    ///
    /// drop(foo);    // Doesn't print anything
    /// drop(foo2);   // Prints "dropped!"
    /// ```
    #[inline]
    fn drop(&mut self) {
        // Because `fetch_sub` is already atomic, we do not need to synchronize
        // with other threads unless we are going to delete the object. This
        // same logic applies to the below `fetch_sub` to the `weak` count.
        if self.inner().strong.fetch_sub(1, Release) != 1 {
            return;
        }

        // This fence is needed to prevent reordering of use of the data and
        // deletion of the data. Because it is marked `Release`, the decreasing
        // of the reference count synchronizes with this `Acquire` fence. This
        // means that use of the data happens before decreasing the reference
        // count, which happens before this fence, which happens before the
        // deletion of the data.
        //
        // As explained in the [Boost documentation][1],
        //
        // > It is important to enforce any possible access to the object in one
        // > thread (through an existing reference) to *happen before* deleting
        // > the object in a different thread. This is achieved by a "release"
        // > operation after dropping a reference (any access to the object
        // > through this reference must obviously happened before), and an
        // > "acquire" operation before deleting the object.
        //
        // In particular, while the contents of an Arc are usually immutable, it's
        // possible to have interior writes to something like a Mutex<T>. Since a
        // Mutex is not acquired when it is deleted, we can't rely on its
        // synchronization logic to make writes in thread A visible to a destructor
        // running in thread B.
        //
        // Also note that the Acquire fence here could probably be replaced with an
        // Acquire load, which could improve performance in highly-contended
        // situations. See [2].
        //
        // [1]: (www.boost.org/doc/libs/1_55_0/doc/html/atomic/usage_examples.html)
        // [2]: (https://github.com/rust-lang/rust/pull/41714)
        acquire!(self.inner().strong);

        // Make sure we aren't trying to "drop" the shared static for empty slices
        // used by Default::default.
        debug_assert!(
            !ptr::addr_eq(self.ptr.as_ptr(), &STATIC_INNER_SLICE.inner),
            "Arcs backed by a static should never reach a strong count of 0. \
            Likely decrement_strong_count or from_raw were called too many times.",
        );

        // ignore-tidy-undocumented-unsafe
        unsafe {
            self.drop_slow();
        }
    }
}

impl<A: Allocator> Arc<dyn Any + Send + Sync, A> {
    /// 尝试把 `Arc<dyn Any + Send + Sync>` 向下转型（downcast，转回它实际所属的具体类型）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    /// use std::sync::Arc;
    ///
    /// fn print_if_string(value: Arc<dyn Any + Send + Sync>) {
    ///     if let Ok(string) = value.downcast::<String>() {
    ///         println!("String ({}): {}", string.len(), string);
    ///     }
    /// }
    ///
    /// let my_string = "Hello World".to_string();
    /// print_if_string(Arc::new(my_string));
    /// print_if_string(Arc::new(0i8));
    /// ```
    #[inline]
    #[stable(feature = "rc_downcast", since = "1.29.0")]
    pub fn downcast<T>(self) -> Result<Arc<T, A>, Self>
    where
        T: Any,
    {
        if (*self).is::<T>() {
            // SAFETY: Check ensures the typecast is okay.
            unsafe {
                let (ptr, alloc) = Arc::into_inner_with_allocator(self);
                Ok(Arc::from_inner_in(ptr.cast(), alloc))
            }
        } else {
            Err(self)
        }
    }

    /// 把 `Arc<dyn Any + Send + Sync>` 向下转型为具体类型。
    ///
    /// 想要安全的替代做法，请看 [`downcast`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(downcast_unchecked)]
    ///
    /// use std::any::Any;
    /// use std::sync::Arc;
    ///
    /// let x: Arc<dyn Any + Send + Sync> = Arc::new(1_usize);
    ///
    /// unsafe {
    ///     assert_eq!(*x.downcast_unchecked::<usize>(), 1);
    /// }
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 里面装的值必须是 `T` 类型。如果用
    /// 错误的类型来调用这个方法，就是*未定义行为*（编译器不做任何保证，什么都可能发生）。
    ///
    ///
    /// [`downcast`]: Self::downcast
    #[inline]
    #[unstable(feature = "downcast_unchecked", issue = "90850")]
    pub unsafe fn downcast_unchecked<T>(self) -> Arc<T, A>
    where
        T: Any,
    {
        // SAFETY: Upheld by caller.
        unsafe {
            let (ptr, alloc) = Arc::into_inner_with_allocator(self);
            Arc::from_inner_in(ptr.cast(), alloc)
        }
    }
}

impl<T> Weak<T> {
    /// 构建一个新的 `Weak<T>`，不会分配任何内存。
    /// 对返回值调用 [`upgrade`]，得到的总是 [`None`]。
    ///
    /// [`upgrade`]: Weak::upgrade
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Weak;
    ///
    /// let empty: Weak<i64> = Weak::new();
    /// assert!(empty.upgrade().is_none());
    /// ```
    #[inline]
    #[stable(feature = "downgraded_weak", since = "1.10.0")]
    #[rustc_const_stable(feature = "const_weak_new", since = "1.73.0")]
    #[must_use]
    pub const fn new() -> Weak<T> {
        Weak { ptr: NonNull::without_provenance(NonZeroUsize::MAX), alloc: Global }
    }
}

impl<T, A: Allocator> Weak<T, A> {
    /// 构建一个新的 `Weak<T, A>`，不会分配任何内存；从技术上讲，它是在给定的
    /// 分配器（申请和归还内存的部件）中创建的。
    /// 对返回值调用 [`upgrade`]，得到的总是 [`None`]。
    ///
    /// [`upgrade`]: Weak::upgrade
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::sync::Weak;
    /// use std::alloc::System;
    ///
    /// let empty: Weak<i64, _> = Weak::new_in(System);
    /// assert!(empty.upgrade().is_none());
    /// ```
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn new_in(alloc: A) -> Weak<T, A> {
        Weak { ptr: NonNull::without_provenance(NonZeroUsize::MAX), alloc }
    }
}

/// 一种辅助类型，用来访问引用计数，同时
/// 不对数据字段（结构体里存放数据的那一项）做任何断言。
struct WeakInner<'a> {
    weak: &'a Atomic<usize>,
    strong: &'a Atomic<usize>,
}

impl<T: ?Sized> Weak<T> {
    /// 把之前由 [`into_raw`] 创建的裸指针（不带普通引用的安全保证的指针）转换回 `Weak<T>`。
    ///
    /// 可以用它安全地取得一个强引用（在之后调用 [`upgrade`]），
    /// 或者通过丢弃 `Weak<T>` 来释放弱引用计数。
    ///
    /// 它会接管一个弱引用的所有权（由 [`new`] 创建的指针除外，
    /// 因为它们什么都不拥有；这个方法对它们同样管用）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须来自 [`into_raw`]，并且必须仍然拥有它可能带有的那个
    /// 弱引用，而且必须指向一块由全局分配器（为整个程序申请和释放内存的部件）分配的内存。
    ///
    /// 调用它的时候，强引用计数为 0 也是允许的。尽管如此，这个调用
    /// 会接管一个弱引用的所有权，这个弱引用当前是以裸指针的形式表示的（这次操作
    /// 不会修改弱引用计数），因此它必须和之前的一次
    /// 对 [`into_raw`] 的调用配对使用。
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Weak};
    ///
    /// let strong = Arc::new("hello".to_owned());
    ///
    /// let raw_1 = Arc::downgrade(&strong).into_raw();
    /// let raw_2 = Arc::downgrade(&strong).into_raw();
    ///
    /// assert_eq!(2, Arc::weak_count(&strong));
    ///
    /// assert_eq!("hello", &*unsafe { Weak::from_raw(raw_1) }.upgrade().unwrap());
    /// assert_eq!(1, Arc::weak_count(&strong));
    ///
    /// drop(strong);
    ///
    /// // Decrement the last weak count.
    /// assert!(unsafe { Weak::from_raw(raw_2) }.upgrade().is_none());
    /// ```
    ///
    /// [`new`]: Weak::new
    /// [`into_raw`]: Weak::into_raw
    /// [`upgrade`]: Weak::upgrade
    #[inline]
    #[stable(feature = "weak_into_raw", since = "1.45.0")]
    pub unsafe fn from_raw(ptr: *const T) -> Self {
        // SAFETY: Upheld by caller.
        unsafe { Weak::from_raw_in(ptr, Global) }
    }

    /// 消耗 `Weak<T>`（调用后不能再用原来的值），并把它变成一个裸指针。
    ///
    /// 这会把弱指针转换成裸指针，同时仍然保留对一个
    /// 弱引用的所有权（这次操作不会修改弱引用计数）。之后可以把它
    /// 用 [`from_raw`] 转换回 `Weak<T>`。
    ///
    /// 访问这个指针所指的对象时，要遵守的限制和
    /// [`as_ptr`] 的一样。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Weak};
    ///
    /// let strong = Arc::new("hello".to_owned());
    /// let weak = Arc::downgrade(&strong);
    /// let raw = weak.into_raw();
    ///
    /// assert_eq!(1, Arc::weak_count(&strong));
    /// assert_eq!("hello", unsafe { &*raw });
    ///
    /// drop(unsafe { Weak::from_raw(raw) });
    /// assert_eq!(0, Arc::weak_count(&strong));
    /// ```
    ///
    /// [`from_raw`]: Weak::from_raw
    /// [`as_ptr`]: Weak::as_ptr
    #[must_use = "losing the pointer will leak memory"]
    #[stable(feature = "weak_into_raw", since = "1.45.0")]
    pub fn into_raw(self) -> *const T {
        ManuallyDrop::new(self).as_ptr()
    }
}

impl<T: ?Sized, A: Allocator> Weak<T, A> {
    /// 返回指向底层分配器（申请和归还内存的部件）的引用。
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn allocator(&self) -> &A {
        &self.alloc
    }

    /// 返回一个裸指针，指向这个 `Weak<T>` 所指的对象 `T`。
    ///
    /// 只有还存在强引用时，这个指针才有效。否则，这个指针可能是悬垂的（不指向任何有效的内存）、
    /// 未对齐的，甚至是 [`null`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    /// use std::ptr;
    ///
    /// let strong = Arc::new("hello".to_owned());
    /// let weak = Arc::downgrade(&strong);
    /// // Both point to the same object
    /// assert!(ptr::eq(&*strong, weak.as_ptr()));
    /// // The strong here keeps it alive, so we can still access the object.
    /// assert_eq!("hello", unsafe { &*weak.as_ptr() });
    ///
    /// drop(strong);
    /// // But not any more. We can do weak.as_ptr(), but accessing the pointer would lead to
    /// // undefined behavior.
    /// // assert_eq!("hello", unsafe { &*weak.as_ptr() });
    /// ```
    ///
    /// [`null`]: core::ptr::null "ptr::null"
    #[must_use]
    #[stable(feature = "weak_into_raw", since = "1.45.0")]
    pub fn as_ptr(&self) -> *const T {
        let ptr: *mut ArcInner<T> = NonNull::as_ptr(self.ptr);

        if is_dangling(ptr) {
            // If the pointer is dangling, we return the sentinel directly. This cannot be
            // a valid payload address, as the payload is at least as aligned as ArcInner (usize).
            ptr as *const T
        } else {
            // SAFETY: if is_dangling returns false, then the pointer is dereferenceable.
            // The payload may be dropped at this point, and we have to maintain provenance,
            // so use raw pointer manipulation.
            unsafe { &raw mut (*ptr).data }
        }
    }

    /// 消耗 `Weak<T>`（调用后不能再用原来的值），并返回它包着的指针和分配器。
    ///
    /// 这会把弱指针转换成裸指针，同时仍然保留对一个
    /// 弱引用的所有权（这次操作不会修改弱引用计数）。之后可以把它
    /// 用 [`from_raw_in`] 转换回 `Weak<T>`。
    ///
    /// 访问这个指针所指的对象时，要遵守的限制和
    /// [`as_ptr`] 的一样。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    /// use std::sync::{Arc, Weak};
    /// use std::alloc::System;
    ///
    /// let strong = Arc::new_in("hello".to_owned(), System);
    /// let weak = Arc::downgrade(&strong);
    /// let (raw, alloc) = weak.into_raw_with_allocator();
    ///
    /// assert_eq!(1, Arc::weak_count(&strong));
    /// assert_eq!("hello", unsafe { &*raw });
    ///
    /// drop(unsafe { Weak::from_raw_in(raw, alloc) });
    /// assert_eq!(0, Arc::weak_count(&strong));
    /// ```
    ///
    /// [`from_raw_in`]: Weak::from_raw_in
    /// [`as_ptr`]: Weak::as_ptr
    #[must_use = "losing the pointer will leak memory"]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub fn into_raw_with_allocator(self) -> (*const T, A) {
        let this = mem::ManuallyDrop::new(self);
        let result = this.as_ptr();
        // SAFETY: `this` is ManuallyDrop so the allocator will not be double-dropped
        let alloc = unsafe { ptr::read(&this.alloc) };
        (result, alloc)
    }

    /// 把之前由 [`into_raw`] 创建的裸指针转换回 `Weak<T>`，使用的是给定的
    /// 分配器（申请和归还内存的部件）。
    ///
    /// 可以用它安全地取得一个强引用（在之后调用 [`upgrade`]），
    /// 或者通过丢弃 `Weak<T>` 来释放弱引用计数。
    ///
    /// 它会接管一个弱引用的所有权（由 [`new`] 创建的指针除外，
    /// 因为它们什么都不拥有；这个方法对它们同样管用）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个指针必须来自 [`into_raw`]，并且必须仍然拥有它可能带有的那个
    /// 弱引用，而且必须指向一块由 `alloc` 分配的内存。
    ///
    /// 调用它的时候，强引用计数为 0 也是允许的。尽管如此，这个调用
    /// 会接管一个弱引用的所有权，这个弱引用当前是以裸指针的形式表示的（弱引用
    /// 计数不会被这次操作改动），因此它必须和之前的一次
    /// [`into_raw`] 调用配对使用。
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Weak};
    ///
    /// let strong = Arc::new("hello".to_owned());
    ///
    /// let raw_1 = Arc::downgrade(&strong).into_raw();
    /// let raw_2 = Arc::downgrade(&strong).into_raw();
    ///
    /// assert_eq!(2, Arc::weak_count(&strong));
    ///
    /// assert_eq!("hello", &*unsafe { Weak::from_raw(raw_1) }.upgrade().unwrap());
    /// assert_eq!(1, Arc::weak_count(&strong));
    ///
    /// drop(strong);
    ///
    /// // Decrement the last weak count.
    /// assert!(unsafe { Weak::from_raw(raw_2) }.upgrade().is_none());
    /// ```
    ///
    /// [`new`]: Weak::new
    /// [`into_raw`]: Weak::into_raw
    /// [`upgrade`]: Weak::upgrade
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub unsafe fn from_raw_in(ptr: *const T, alloc: A) -> Self {
        // See Weak::as_ptr for context on how the input pointer is derived.

        let ptr = if is_dangling(ptr) {
            // This is a dangling Weak.
            ptr as *mut ArcInner<T>
        } else {
            // Otherwise, we're guaranteed the pointer came from a nondangling Weak.
            // SAFETY: data_offset is safe to call, as ptr references a real (potentially dropped) T.
            let offset = unsafe { data_offset(ptr) };
            // Thus, we reverse the offset to get the whole ArcInner.
            // SAFETY: the pointer originated from a Weak, so this offset is safe.
            unsafe { ptr.byte_sub(offset) as *mut ArcInner<T> }
        };

        // SAFETY: we now have recovered the original Weak pointer, so can create the Weak.
        Weak { ptr: unsafe { NonNull::new_unchecked(ptr) }, alloc }
    }
}

impl<T: ?Sized, A: Allocator> Weak<T, A> {
    /// 尝试把这个 `Weak` 指针升级为 [`Arc`]；如果成功，
    /// 内部值的丢弃会推迟进行。
    ///
    /// 在下列情况下返回 [`None`]：
    ///
    /// 1. 内部值在此之后已经被丢弃，或者已经被移了出去。
    ///
    /// 2. 这个 `Weak` 没有指向任何已分配的内存。
    ///
    /// 3. 这个 `Weak` 所关联的持有所有权的引用，要么还没有完全构造好，要么不允许升级。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    ///
    /// let weak_five = Arc::downgrade(&five);
    ///
    /// let strong_five: Option<Arc<_>> = weak_five.upgrade();
    /// assert!(strong_five.is_some());
    ///
    /// // Destroy all strong pointers.
    /// drop(strong_five);
    /// drop(five);
    ///
    /// assert!(weak_five.upgrade().is_none());
    /// ```
    #[must_use = "this returns a new `Arc`, \
                  without modifying the original weak pointer"]
    #[stable(feature = "arc_weak", since = "1.4.0")]
    pub fn upgrade(&self) -> Option<Arc<T, A>>
    where
        A: AllocatorClone,
    {
        #[inline]
        fn checked_increment(n: usize) -> Option<usize> {
            // Any write of 0 we can observe leaves the field in permanently zero state.
            if n == 0 {
                return None;
            }
            // See comments in `Arc::clone` for why we do this (for `mem::forget`).
            if n > MAX_REFCOUNT {
                panic_arc_overflow();
            }
            Some(n + 1)
        }

        // We use a CAS loop to increment the strong count instead of a
        // fetch_add as this function should never take the reference count
        // from zero to one.
        //
        // Relaxed is fine for the failure case because we don't have any expectations about the new state.
        // Acquire is necessary for the success case to synchronise with `Arc::new_cyclic`, when the inner
        // value can be initialized after `Weak` references have already been created. In that case, we
        // expect to observe the fully initialized value.
        if self.inner()?.strong.try_update(Acquire, Relaxed, checked_increment).is_ok() {
            // SAFETY: pointer is not null, verified in checked_increment
            unsafe { Some(Arc::from_inner_in(self.ptr, self.alloc.clone())) }
        } else {
            None
        }
    }

    /// 获取指向这块已分配内存的强（`Arc`）指针的数量。
    ///
    /// 如果 `self` 是用 [`Weak::new`] 创建的，这里会返回 0。
    #[must_use]
    #[stable(feature = "weak_counts", since = "1.41.0")]
    pub fn strong_count(&self) -> usize {
        if let Some(inner) = self.inner() { inner.strong.load(Relaxed) } else { 0 }
    }

    /// 获取指向这块已分配内存的 `Weak` 指针数量的
    /// 近似值。
    ///
    /// 如果 `self` 是用 [`Weak::new`] 创建的，或者已经没有
    /// 剩余的强指针，这里会返回 0。
    ///
    /// # <a id="accuracy"></a>准确性
    ///
    /// 由于实现上的细节，当其他线程正在操作任何指向同一块已分配内存的
    /// `Arc` 或
    /// `Weak` 时，返回值可能偏大或偏小 1。
    #[must_use]
    #[stable(feature = "weak_counts", since = "1.41.0")]
    pub fn weak_count(&self) -> usize {
        if let Some(inner) = self.inner() {
            let weak = inner.weak.load(Acquire);
            let strong = inner.strong.load(Relaxed);
            if strong == 0 {
                0
            } else {
                // Since we observed that there was at least one strong pointer
                // after reading the weak count, we know that the implicit weak
                // reference (present whenever any strong references are alive)
                // was still around when we observed the weak count, and can
                // therefore safely subtract it.
                weak - 1
            }
        } else {
            0
        }
    }

    /// 如果指针处于悬垂（不指向任何有效的内存）状态、没有已分配的 `ArcInner`，就返回 `None`；
    /// 换句话说，这个 `Weak` 由 `Weak::new` 创建时就是这种情况。
    #[inline]
    fn inner(&self) -> Option<WeakInner<'_>> {
        let ptr = self.ptr.as_ptr();
        if is_dangling(ptr) {
            None
        } else {
            // We are careful to *not* create a reference covering the "data" field, as
            // the field may be mutated concurrently (for example, if the last `Arc`
            // is dropped, the data field will be dropped in-place).
            // ignore-tidy-undocumented-unsafe
            Some(unsafe { WeakInner { strong: &(*ptr).strong, weak: &(*ptr).weak } })
        }
    }

    /// 在下列情况下返回 `true`：两个 `Weak` 指向同一块已分配内存（比较方式和 [`ptr::addr_eq`] 类似），或者
    /// 两者都没有指向任何已分配内存（因为它们是用 `Weak::new()` 创建的）。不过，
    /// 这个函数会忽略宽指针的元数据（宽指针是除了地址还附带额外信息的指针，元数据就是那份额外信息）。
    ///
    /// # <a id="notes"></a>注意
    ///
    /// 因为这里比较的是指针，所以用 `Weak::new()` 创建出来的各个值彼此
    /// 相等，尽管它们并没有指向任何已分配的内存。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let first_rc = Arc::new(5);
    /// let first = Arc::downgrade(&first_rc);
    /// let second = Arc::downgrade(&first_rc);
    ///
    /// assert!(first.ptr_eq(&second));
    ///
    /// let third_rc = Arc::new(5);
    /// let third = Arc::downgrade(&third_rc);
    ///
    /// assert!(!first.ptr_eq(&third));
    /// ```
    ///
    /// 比较 `Weak::new` 创建出来的值。
    ///
    /// ```
    /// use std::sync::{Arc, Weak};
    ///
    /// let first = Weak::new();
    /// let second = Weak::new();
    /// assert!(first.ptr_eq(&second));
    ///
    /// let third_rc = Arc::new(());
    /// let third = Arc::downgrade(&third_rc);
    /// assert!(!first.ptr_eq(&third));
    /// ```
    ///
    /// [`ptr::eq`]: core::ptr::eq "ptr::eq"
    #[inline]
    #[must_use]
    #[stable(feature = "weak_ptr_eq", since = "1.39.0")]
    pub fn ptr_eq(&self, other: &Self) -> bool {
        ptr::addr_eq(self.ptr.as_ptr(), other.ptr.as_ptr())
    }
}

#[stable(feature = "arc_weak", since = "1.4.0")]
impl<T: ?Sized, A: AllocatorClone> Clone for Weak<T, A> {
    /// 为这个 `Weak` 指针制作一个副本，它指向同一块已分配内存。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Weak};
    ///
    /// let weak_five = Arc::downgrade(&Arc::new(5));
    ///
    /// let _ = Weak::clone(&weak_five);
    /// ```
    #[inline]
    fn clone(&self) -> Weak<T, A> {
        if let Some(inner) = self.inner() {
            // See comments in Arc::clone() for why this is relaxed. This can use a
            // fetch_add (ignoring the lock) because the weak count is only locked
            // where are *no other* weak pointers in existence. (So we can't be
            // running this code in that case).
            let old_size = inner.weak.fetch_add(1, Relaxed);

            // See comments in Arc::clone() for why we do this (for mem::forget).
            if old_size > MAX_REFCOUNT {
                intrinsics::abort_immediate();
            }
        }

        Weak { ptr: self.ptr, alloc: self.alloc.clone() }
    }
}

#[unstable(feature = "ergonomic_clones", issue = "132290")]
impl<T: ?Sized, A: AllocatorClone> UseCloned for Weak<T, A> {}

#[stable(feature = "downgraded_weak", since = "1.10.0")]
impl<T> Default for Weak<T> {
    /// 构造一个新的 `Weak<T>`，不会分配内存。
    /// 对返回值调用 [`upgrade`] 总是
    /// 得到 [`None`]。
    ///
    /// [`upgrade`]: Weak::upgrade
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Weak;
    ///
    /// let empty: Weak<i64> = Default::default();
    /// assert!(empty.upgrade().is_none());
    /// ```
    fn default() -> Weak<T> {
        Weak::new()
    }
}

#[stable(feature = "arc_weak", since = "1.4.0")]
unsafe impl<#[may_dangle] T: ?Sized, A: Allocator> Drop for Weak<T, A> {
    /// 丢弃这个 `Weak` 指针。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Weak};
    ///
    /// struct Foo;
    ///
    /// impl Drop for Foo {
    ///     fn drop(&mut self) {
    ///         println!("dropped!");
    ///     }
    /// }
    ///
    /// let foo = Arc::new(Foo);
    /// let weak_foo = Arc::downgrade(&foo);
    /// let other_weak_foo = Weak::clone(&weak_foo);
    ///
    /// drop(weak_foo);   // Doesn't print anything
    /// drop(foo);        // Prints "dropped!"
    ///
    /// assert!(other_weak_foo.upgrade().is_none());
    /// ```
    fn drop(&mut self) {
        // If we find out that we were the last weak pointer, then its time to
        // deallocate the data entirely. See the discussion in Arc::drop() about
        // the memory orderings
        //
        // It's not necessary to check for the locked state here, because the
        // weak count can only be locked if there was precisely one weak ref,
        // meaning that drop could only subsequently run ON that remaining weak
        // ref, which can only happen after the lock is released.
        let inner = if let Some(inner) = self.inner() { inner } else { return };

        if inner.weak.fetch_sub(1, Release) == 1 {
            acquire!(inner.weak);

            // Make sure we aren't trying to "deallocate" the shared static for empty slices
            // used by Default::default.
            debug_assert!(
                !ptr::addr_eq(self.ptr.as_ptr(), &STATIC_INNER_SLICE.inner),
                "Arc/Weaks backed by a static should never be deallocated. \
                Likely decrement_strong_count or from_raw were called too many times.",
            );

            // ignore-tidy-undocumented-unsafe
            unsafe {
                self.alloc.deallocate(self.ptr.cast(), Layout::for_value_raw(self.ptr.as_ptr()))
            }
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
trait ArcEqIdent<T: ?Sized + PartialEq, A: Allocator> {
    fn eq(&self, other: &Arc<T, A>) -> bool;
    fn ne(&self, other: &Arc<T, A>) -> bool;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + PartialEq, A: Allocator> ArcEqIdent<T, A> for Arc<T, A> {
    #[inline]
    default fn eq(&self, other: &Arc<T, A>) -> bool {
        **self == **other
    }
    #[inline]
    default fn ne(&self, other: &Arc<T, A>) -> bool {
        **self != **other
    }
}

/// 我们在这里做这种特化（针对特定类型单独写的实现），而没有把它做成对 `&T` 更通用的优化，因为这
/// 否则会给所有针对引用的相等检查增加开销。我们假设 `Arc` 是用来
/// 存放很大的值，这些值克隆起来很慢，判断是否相等也很费事，所以这笔
/// 开销更容易回本。另外，出现两个指向同一个值的 `Arc` 克隆的可能性，也比出现两个
/// `&T` 更大。
///
/// 只有当 `T: Eq` 时才能这么做，因为 `PartialEq` 可能是故意不自反的（也就是让一个值和它自己比，结果是不相等）。
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + crate::rc::MarkerEq, A: Allocator> ArcEqIdent<T, A> for Arc<T, A> {
    #[inline]
    fn eq(&self, other: &Arc<T, A>) -> bool {
        ptr::eq(self.ptr.as_ptr(), other.ptr.as_ptr()) || **self == **other
    }

    #[inline]
    fn ne(&self, other: &Arc<T, A>) -> bool {
        !ptr::eq(self.ptr.as_ptr(), other.ptr.as_ptr()) && **self != **other
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + PartialEq, A: Allocator> PartialEq for Arc<T, A> {
    /// 判断两个 `Arc` 是否相等。
    ///
    /// 如果两个 `Arc` 的内部值相等，它们就相等，即使它们
    /// 存放在不同的已分配内存里。
    ///
    /// 如果 `T` 还实现了 `Eq`（这意味着相等关系是自反的，也就是每个值都和它自己相等），
    /// 那么指向同一块已分配内存的两个 `Arc` 就总是相等的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    ///
    /// assert!(five == Arc::new(5));
    /// ```
    #[inline]
    fn eq(&self, other: &Arc<T, A>) -> bool {
        ArcEqIdent::eq(self, other)
    }

    /// 判断两个 `Arc` 是否不相等。
    ///
    /// 如果两个 `Arc` 的内部值不相等，它们就不相等。
    ///
    /// 如果 `T` 还实现了 `Eq`（这意味着相等关系是自反的，也就是每个值都和它自己相等），
    /// 那么指向同一个值的两个 `Arc` 就总是相等的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    ///
    /// assert!(five != Arc::new(6));
    /// ```
    #[inline]
    fn ne(&self, other: &Arc<T, A>) -> bool {
        ArcEqIdent::ne(self, other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + PartialOrd, A: Allocator> PartialOrd for Arc<T, A> {
    /// 对两个 `Arc` 做部分比较（有些值之间可能比不出大小）。
    ///
    /// 比较这两个值时，会对它们的内部值调用 `partial_cmp()`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    /// use std::cmp::Ordering;
    ///
    /// let five = Arc::new(5);
    ///
    /// assert_eq!(Some(Ordering::Less), five.partial_cmp(&Arc::new(6)));
    /// ```
    fn partial_cmp(&self, other: &Arc<T, A>) -> Option<Ordering> {
        (**self).partial_cmp(&**other)
    }

    /// 对两个 `Arc` 做小于比较。
    ///
    /// 比较这两个值时，会对它们的内部值调用 `<`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    ///
    /// assert!(five < Arc::new(6));
    /// ```
    fn lt(&self, other: &Arc<T, A>) -> bool {
        *(*self) < *(*other)
    }

    /// 对两个 `Arc` 做小于等于比较。
    ///
    /// 比较这两个值时，会对它们的内部值调用 `<=`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    ///
    /// assert!(five <= Arc::new(5));
    /// ```
    fn le(&self, other: &Arc<T, A>) -> bool {
        *(*self) <= *(*other)
    }

    /// 对两个 `Arc` 做大于比较。
    ///
    /// 比较这两个值时，会对它们的内部值调用 `>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    ///
    /// assert!(five > Arc::new(4));
    /// ```
    fn gt(&self, other: &Arc<T, A>) -> bool {
        *(*self) > *(*other)
    }

    /// 对两个 `Arc` 做大于等于比较。
    ///
    /// 比较这两个值时，会对它们的内部值调用 `>=`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let five = Arc::new(5);
    ///
    /// assert!(five >= Arc::new(5));
    /// ```
    fn ge(&self, other: &Arc<T, A>) -> bool {
        *(*self) >= *(*other)
    }
}
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + Ord, A: Allocator> Ord for Arc<T, A> {
    /// 对两个 `Arc` 做比较。
    ///
    /// 比较这两个值时，会对它们的内部值调用 `cmp()`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    /// use std::cmp::Ordering;
    ///
    /// let five = Arc::new(5);
    ///
    /// assert_eq!(Ordering::Less, five.cmp(&Arc::new(6)));
    /// ```
    fn cmp(&self, other: &Arc<T, A>) -> Ordering {
        (**self).cmp(&**other)
    }
}
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + Eq, A: Allocator> Eq for Arc<T, A> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + fmt::Display, A: Allocator> fmt::Display for Arc<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + fmt::Debug, A: Allocator> fmt::Debug for Arc<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized, A: Allocator> fmt::Pointer for Arc<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Pointer::fmt(&(&raw const **self), f)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Default> Default for Arc<T> {
    /// 创建一个新的 `Arc<T>`，里面的值是 `T` 的 `Default`（默认）值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Arc;
    ///
    /// let x: Arc<i32> = Default::default();
    /// assert_eq!(*x, 0);
    /// ```
    fn default() -> Arc<T> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            Self::from_inner(Box::into_non_null(Box::write(
                Box::new_uninit(),
                ArcInner {
                    strong: atomic::AtomicUsize::new(1),
                    weak: atomic::AtomicUsize::new(1),
                    data: T::default(),
                },
            )))
        }
    }
}

/// 这个结构体用来存放静态的 `ArcInner`，空的 `Arc<str/CStr/[T]>` 会用到它，
/// 也就是 `Default::default` 返回的那些值。
///
/// 布局说明：
/// * `repr(align(16))`：这样它就能用于满足 `align_of::<T>() <= 16` 的 `[T]`。
/// * `repr(C)`：这样 `inner` 的偏移量是 0（因此保证它确实按 16 对齐，也就是地址是 16 的倍数）。
/// * `[u8; 1]`（要初始化为 0）：这样它就能用于 `Arc<CStr>`。
#[repr(C, align(16))]
struct SliceArcInnerForStatic {
    inner: ArcInner<[u8; 1]>,
}
#[cfg(not(no_global_oom_handling))]
const MAX_STATIC_INNER_SLICE_ALIGNMENT: usize = 16;

static STATIC_INNER_SLICE: SliceArcInnerForStatic = SliceArcInnerForStatic {
    inner: ArcInner {
        strong: atomic::AtomicUsize::new(1),
        weak: atomic::AtomicUsize::new(1),
        data: [0],
    },
};

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "more_rc_default_impls", since = "1.80.0")]
impl Default for Arc<str> {
    /// 创建一个里面装着空 str 的 Arc
    ///
    /// 它可能和其他 Arc 共用同一块已分配的内存，也可能不共用。
    #[inline]
    fn default() -> Self {
        let arc: Arc<[u8]> = Default::default();
        debug_assert!(core::str::from_utf8(&arc).is_ok());
        let (ptr, alloc) = Arc::into_inner_with_allocator(arc);
        // ignore-tidy-undocumented-unsafe
        unsafe { Arc::from_ptr_in(ptr.as_ptr() as *mut ArcInner<str>, alloc) }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "more_rc_default_impls", since = "1.80.0")]
impl Default for Arc<core::ffi::CStr> {
    /// 创建一个里面装着空 CStr 的 Arc
    ///
    /// 它可能和其他 Arc 共用同一块已分配的内存，也可能不共用。
    #[inline]
    fn default() -> Self {
        use core::ffi::CStr;
        let inner: NonNull<ArcInner<[u8]>> = NonNull::from(&STATIC_INNER_SLICE.inner);
        let inner: NonNull<ArcInner<CStr>> =
            NonNull::new(inner.as_ptr() as *mut ArcInner<CStr>).unwrap();
        // `this` semantically is the Arc "owned" by the static, so make sure not to drop it.
        let this: mem::ManuallyDrop<Arc<CStr>> =
            // ignore-tidy-undocumented-unsafe
            unsafe { mem::ManuallyDrop::new(Arc::from_inner(inner)) };
        (*this).clone()
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "more_rc_default_impls", since = "1.80.0")]
impl<T> Default for Arc<[T]> {
    /// 创建一个里面装着空 `[T]` 的 Arc
    ///
    /// 它可能和其他 Arc 共用同一块已分配的内存，也可能不共用。
    #[inline]
    fn default() -> Self {
        if align_of::<T>() <= MAX_STATIC_INNER_SLICE_ALIGNMENT {
            // We take a reference to the whole struct instead of the ArcInner<[u8; 1]> inside it so
            // we don't shrink the range of bytes the ptr is allowed to access under Stacked Borrows.
            // (Miri complains on 32-bit targets with Arc<[Align16]> otherwise.)
            // (Note that NonNull::from(&STATIC_INNER_SLICE.inner) is fine under Tree Borrows.)
            let inner: NonNull<SliceArcInnerForStatic> = NonNull::from(&STATIC_INNER_SLICE);
            let inner: NonNull<ArcInner<[T; 0]>> = inner.cast();
            // `this` semantically is the Arc "owned" by the static, so make sure not to drop it.
            let this: mem::ManuallyDrop<Arc<[T; 0]>> =
                // ignore-tidy-undocumented-unsafe
                unsafe { mem::ManuallyDrop::new(Arc::from_inner(inner)) };
            return (*this).clone();
        }

        // If T's alignment is too large for the static, make a new unique allocation.
        let arr: [T; 0] = [];
        Arc::from(arr)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "pin_default_impls", since = "1.91.0")]
impl<T> Default for Pin<Arc<T>>
where
    T: ?Sized,
    Arc<T>: Default,
{
    #[inline]
    fn default() -> Self {
        // SAFETY: We own and create the pinned pointer.
        unsafe { Pin::new_unchecked(Arc::<T>::default()) }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + Hash, A: Allocator> Hash for Arc<T, A> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "from_for_ptrs", since = "1.6.0")]
impl<T> From<T> for Arc<T> {
    /// 把一个 `T` 转换成 `Arc<T>`
    ///
    /// 这个转换会把值移动到一个
    /// 新分配的 `Arc` 里。它等同于
    /// 调用 `Arc::new(t)`。
    ///
    /// # <a id="example"></a>示例
    /// ```rust
    /// # use std::sync::Arc;
    /// let x = 5;
    /// let arc = Arc::new(5);
    ///
    /// assert_eq!(Arc::from(x), arc);
    /// ```
    fn from(t: T) -> Self {
        Arc::new(t)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_array", since = "1.74.0")]
impl<T, const N: usize> From<[T; N]> for Arc<[T]> {
    /// 把 [`[T; N]`](prim@array) 转换成 `Arc<[T]>`。
    ///
    /// 这个转换会把数组移动到一个新分配的 `Arc` 里。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let original: [i32; 3] = [1, 2, 3];
    /// let shared: Arc<[i32]> = Arc::from(original);
    /// assert_eq!(&[1, 2, 3], &shared[..]);
    /// ```
    #[inline]
    fn from(v: [T; N]) -> Arc<[T]> {
        Arc::<[T; N]>::from(v)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_slice", since = "1.21.0")]
impl<T: Clone> From<&[T]> for Arc<[T]> {
    /// 分配一个引用计数（记录有多少个指针指向同一块内存）的切片，并通过克隆 `v` 中的各个元素把它填满。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let original: &[i32] = &[1, 2, 3];
    /// let shared: Arc<[i32]> = Arc::from(original);
    /// assert_eq!(&[1, 2, 3], &shared[..]);
    /// ```
    #[inline]
    fn from(v: &[T]) -> Arc<[T]> {
        <Self as ArcFromSlice<T>>::from_slice(v)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_mut_slice", since = "1.84.0")]
impl<T: Clone> From<&mut [T]> for Arc<[T]> {
    /// 分配一个引用计数的切片，并通过克隆 `v` 中的各个元素把它填满。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let mut original = [1, 2, 3];
    /// let original: &mut [i32] = &mut original;
    /// let shared: Arc<[i32]> = Arc::from(original);
    /// assert_eq!(&[1, 2, 3], &shared[..]);
    /// ```
    #[inline]
    fn from(v: &mut [T]) -> Arc<[T]> {
        Arc::from(&*v)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_slice", since = "1.21.0")]
impl From<&str> for Arc<str> {
    /// 分配一个带引用计数的 `str`，并把 `v` 复制进去。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let shared: Arc<str> = Arc::from("eggplant");
    /// assert_eq!("eggplant", &shared[..]);
    /// ```
    #[inline]
    fn from(v: &str) -> Arc<str> {
        let arc = Arc::<[u8]>::from(v.as_bytes());
        // ignore-tidy-undocumented-unsafe
        unsafe { Arc::from_raw(Arc::into_raw(arc) as *const str) }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_mut_slice", since = "1.84.0")]
impl From<&mut str> for Arc<str> {
    /// 分配一个带引用计数的 `str`，并把 `v` 复制进去。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let mut original = String::from("eggplant");
    /// let original: &mut str = &mut original;
    /// let shared: Arc<str> = Arc::from(original);
    /// assert_eq!("eggplant", &shared[..]);
    /// ```
    #[inline]
    fn from(v: &mut str) -> Arc<str> {
        Arc::from(&*v)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_slice", since = "1.21.0")]
impl From<String> for Arc<str> {
    /// 分配一个带引用计数的 `str`，并把 `v` 复制进去。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let unique: String = "eggplant".to_owned();
    /// let shared: Arc<str> = Arc::from(unique);
    /// assert_eq!("eggplant", &shared[..]);
    /// ```
    #[inline]
    fn from(v: String) -> Arc<str> {
        Arc::from(&v[..])
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_slice", since = "1.21.0")]
impl<T: ?Sized, A: AllocatorNightly> From<Box<T, A>> for Arc<T, A> {
    /// 把一个装箱的对象（也就是放在 Box 里的对象）移动到一块新分配的、带引用计数的内存里。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let unique: Box<str> = Box::from("eggplant");
    /// let shared: Arc<str> = Arc::from(unique);
    /// assert_eq!("eggplant", &shared[..]);
    /// ```
    #[inline]
    fn from(v: Box<T, A>) -> Arc<T, A> {
        Arc::from_box_in(v)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_slice", since = "1.21.0")]
impl<T, A: AllocatorNightly> From<Vec<T, A>> for Arc<[T], A> {
    /// 分配一个带引用计数的切片，并把 `v` 里的各个元素移动进去。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let unique: Vec<i32> = vec![1, 2, 3];
    /// let shared: Arc<[i32]> = Arc::from(unique);
    /// assert_eq!(&[1, 2, 3], &shared[..]);
    /// ```
    #[inline]
    fn from(v: Vec<T, A>) -> Arc<[T], A> {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let (vec_ptr, len, cap, alloc) = v.into_raw_parts_with_allocator();

            let rc_ptr = Self::allocate_for_slice_in(len, &alloc);
            ptr::copy_nonoverlapping(vec_ptr, (&raw mut (*rc_ptr).data) as *mut T, len);

            // Create a `Vec<T, &A>` with length 0, to deallocate the buffer
            // without dropping its contents or the allocator
            let _ = Vec::from_raw_parts_in(vec_ptr, 0, cap, &alloc);

            Self::from_ptr_in(rc_ptr, alloc)
        }
    }
}

#[stable(feature = "shared_from_cow", since = "1.45.0")]
impl<'a, B> From<Cow<'a, B>> for Arc<B>
where
    B: ToOwned + ?Sized,
    Arc<B>: From<&'a B> + From<B::Owned>,
{
    /// 从一个写时复制（clone-on-write，要修改时才复制一份）指针创建一个原子引用计数（计数以线程安全的方式增减）的指针，
    /// 做法是把它的内容复制过去。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```rust
    /// # use std::sync::Arc;
    /// # use std::borrow::Cow;
    /// let cow: Cow<'_, str> = Cow::Borrowed("eggplant");
    /// let shared: Arc<str> = Arc::from(cow);
    /// assert_eq!("eggplant", &shared[..]);
    /// ```
    #[inline]
    fn from(cow: Cow<'a, B>) -> Arc<B> {
        match cow {
            Cow::Borrowed(s) => Arc::from(s),
            Cow::Owned(s) => Arc::from(s),
        }
    }
}

#[stable(feature = "shared_from_str", since = "1.62.0")]
impl From<Arc<str>> for Arc<[u8]> {
    /// 把一个带原子引用计数的字符串切片转换成字节切片。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::sync::Arc;
    /// let string: Arc<str> = Arc::from("eggplant");
    /// let bytes: Arc<[u8]> = Arc::from(string);
    /// assert_eq!("eggplant".as_bytes(), bytes.as_ref());
    /// ```
    #[inline]
    fn from(rc: Arc<str>) -> Self {
        // SAFETY: `str` has the same layout as `[u8]`.
        unsafe { Arc::from_raw(Arc::into_raw(rc) as *const [u8]) }
    }
}

#[stable(feature = "boxed_slice_try_from", since = "1.43.0")]
impl<T, A: Allocator, const N: usize> TryFrom<Arc<[T], A>> for Arc<[T; N], A> {
    type Error = Arc<[T], A>;

    fn try_from(boxed_slice: Arc<[T], A>) -> Result<Self, Self::Error> {
        if boxed_slice.len() == N {
            let (ptr, alloc) = Arc::into_inner_with_allocator(boxed_slice);
            // ignore-tidy-undocumented-unsafe
            Ok(unsafe { Arc::from_inner_in(ptr.cast(), alloc) })
        } else {
            Err(boxed_slice)
        }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "shared_from_iter", since = "1.37.0")]
impl<T> FromIterator<T> for Arc<[T]> {
    /// 取出 `Iterator` 里的每一个元素，把它们收集到一个 `Arc<[T]>` 里。
    ///
    /// # <a id="performance-characteristics"></a>性能特点
    ///
    /// ## <a id="the-general-case"></a>一般情况
    ///
    /// 在一般情况下，要收集到 `Arc<[T]>` 里，会先
    /// 收集到一个 `Vec<T>` 里。也就是说，当你写下面这样的代码时：
    ///
    /// ```rust
    /// # use std::sync::Arc;
    /// let evens: Arc<[u8]> = (0..10).filter(|&x| x % 2 == 0).collect();
    /// # assert_eq!(&*evens, &[0, 2, 4, 6, 8]);
    /// ```
    ///
    /// 它的行为就和我们写了下面这段代码一样：
    ///
    /// ```rust
    /// # use std::sync::Arc;
    /// let evens: Arc<[u8]> = (0..10).filter(|&x| x % 2 == 0)
    ///     .collect::<Vec<_>>() // The first set of allocations happens here.
    ///     .into(); // A second allocation for `Arc<[T]>` happens here.
    /// # assert_eq!(&*evens, &[0, 2, 4, 6, 8]);
    /// ```
    ///
    /// 构造 `Vec<T>` 需要多少次内存分配，这里就会分配多少次，
    /// 然后，为了把 `Vec<T>` 变成 `Arc<[T]>`，还会分配一次。
    ///
    /// ## <a id="iterators-of-known-length"></a>长度已知的迭代器
    ///
    /// 当你的 `Iterator` 实现了 `TrustedLen`（可信长度）并且长度确切已知时，
    /// 就只会为 `Arc<[T]>` 分配一次内存。例如：
    ///
    /// ```rust
    /// # use std::sync::Arc;
    /// let evens: Arc<[u8]> = (0..10).collect(); // Just a single allocation happens here.
    /// # assert_eq!(&*evens, &*(0..10).collect::<Vec<_>>());
    /// ```
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        ToArcSlice::to_arc_slice(iter.into_iter())
    }
}

#[cfg(not(no_global_oom_handling))]
/// 用来把元素收集到 `Arc<[T]>` 里的特化（针对特定类型单独写的实现）trait。
trait ToArcSlice<T>: Iterator<Item = T> + Sized {
    fn to_arc_slice(self) -> Arc<[T]>;
}

#[cfg(not(no_global_oom_handling))]
impl<T, I: Iterator<Item = T>> ToArcSlice<T> for I {
    default fn to_arc_slice(self) -> Arc<[T]> {
        self.collect::<Vec<T>>().into()
    }
}

#[cfg(not(no_global_oom_handling))]
impl<T, I: iter::TrustedLen<Item = T>> ToArcSlice<T> for I {
    fn to_arc_slice(self) -> Arc<[T]> {
        // This is the case for a `TrustedLen` iterator.
        let (low, high) = self.size_hint();
        if let Some(high) = high {
            debug_assert_eq!(
                low,
                high,
                "TrustedLen iterator's size hint is not exact: {:?}",
                (low, high)
            );

            // SAFETY: We need to ensure that the iterator has an exact length and we have.
            unsafe { Arc::from_iter_exact(self, low) }
        } else {
            // TrustedLen contract guarantees that `upper_bound == None` implies an iterator
            // length exceeding `usize::MAX`.
            // The default implementation would collect into a vec which would panic.
            // Thus we panic here immediately without invoking `Vec` code.
            panic!("capacity overflow");
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized, A: Allocator> borrow::Borrow<T> for Arc<T, A> {
    fn borrow(&self) -> &T {
        self
    }
}

#[stable(since = "1.5.0", feature = "smart_ptr_as_ref")]
impl<T: ?Sized, A: Allocator> AsRef<T> for Arc<T, A> {
    fn as_ref(&self) -> &T {
        self
    }
}

#[stable(feature = "pin", since = "1.33.0")]
impl<T: ?Sized, A: Allocator> Unpin for Arc<T, A> {}

/// 获取指针所指向的数据在 `ArcInner` 里的偏移量（离开头有多少字节）。
///
/// # <a id="safety"></a>安全要求
///
/// 这个指针必须指向一个以前有效过的 T 类型的值（并且带有有效的元数据），
/// 不过这个 T 现在已经被丢弃也没关系。
unsafe fn data_offset<T: ?Sized>(ptr: *const T) -> usize {
    // Align the unsized value to the end of the ArcInner.
    // Because ArcInner is repr(C), it will always be the last field in memory.
    // SAFETY: since the only unsized types possible are slices, trait objects,
    // and extern types, the input safety requirement is currently enough to
    // satisfy the requirements of Alignment::of_val_raw; this is an implementation
    // detail of the language that must not be relied upon outside of std.
    unsafe { data_offset_alignment(Alignment::of_val_raw(ptr)) }
}

#[inline]
fn data_offset_alignment(alignment: Alignment) -> usize {
    let layout = Layout::new::<ArcInner<()>>();
    layout.size() + layout.padding_needed_for(alignment)
}

/// 一个独占拥有某个 [`ArcInner`] 的指针，**它并不表示里面的内容已经初始化，**
/// 但它被丢弃时会释放这块内存（不会丢弃里面的值）。
///
/// 它是 [`Arc::make_mut()`] 的辅助类型，用来保证发生 panic 时也能正确清理。
struct UniqueArcUninit<T: ?Sized, A: Allocator> {
    ptr: NonNull<ArcInner<T>>,
    layout_for_value: Layout,
    alloc: Option<A>,
}

impl<T: ?Sized, A: Allocator> UniqueArcUninit<T, A> {
    /// 分配一个 ArcInner，它的内存布局适合存放 `for_value` 或它的克隆。
    #[cfg(not(no_global_oom_handling))]
    fn new(for_value: &T, alloc: A) -> UniqueArcUninit<T, A> {
        let layout = Layout::for_value(for_value);
        // ignore-tidy-undocumented-unsafe
        let ptr = unsafe {
            Arc::allocate_for_layout(
                layout,
                |layout_for_arcinner| alloc.allocate(layout_for_arcinner),
                |mem| mem.with_metadata_of(ptr::from_ref(for_value) as *const ArcInner<T>),
            )
        };
        Self { ptr: NonNull::new(ptr).unwrap(), layout_for_value: layout, alloc: Some(alloc) }
    }

    /// 分配一个 ArcInner，它的内存布局适合存放 `for_value` 或它的克隆，
    /// 如果分配失败就返回错误。
    fn try_new(for_value: &T, alloc: A) -> Result<UniqueArcUninit<T, A>, AllocError> {
        let layout = Layout::for_value(for_value);
        // ignore-tidy-undocumented-unsafe
        let ptr = unsafe {
            Arc::try_allocate_for_layout(
                layout,
                |layout_for_arcinner| alloc.allocate(layout_for_arcinner),
                |mem| mem.with_metadata_of(ptr::from_ref(for_value) as *const ArcInner<T>),
            )?
        };
        Ok(Self { ptr: NonNull::new(ptr).unwrap(), layout_for_value: layout, alloc: Some(alloc) })
    }

    /// 返回一个指针，往它指向的位置写入数据，就能完成 [`Arc`] 的初始化。
    fn data_ptr(&mut self) -> *mut T {
        let offset = data_offset_alignment(self.layout_for_value.alignment());
        // ignore-tidy-undocumented-unsafe
        unsafe { self.ptr.as_ptr().byte_add(offset) as *mut T }
    }

    /// 把它升级成一个普通的 [`Arc`]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 数据必须已经初始化过（也就是已经往 [`Self::data_ptr()`] 指向的位置写入过）。
    unsafe fn into_arc(self) -> Arc<T, A> {
        let mut this = ManuallyDrop::new(self);
        let ptr = this.ptr.as_ptr();
        let alloc = this.alloc.take().unwrap();

        // SAFETY: The pointer is valid as per `UniqueArcUninit::new`, and the caller is responsible
        // for having initialized the data.
        unsafe { Arc::from_ptr_in(ptr, alloc) }
    }
}

impl<T: ?Sized, A: Allocator> Drop for UniqueArcUninit<T, A> {
    fn drop(&mut self) {
        // SAFETY:
        // * new() produced a pointer safe to deallocate.
        // * We own the pointer unless into_arc() was called, which forgets us.
        unsafe {
            self.alloc.take().unwrap().deallocate(
                self.ptr.cast(),
                arcinner_layout_for_value_layout(self.layout_for_value),
            );
        }
    }
}

#[stable(feature = "arc_error", since = "1.52.0")]
impl<T: core::error::Error + ?Sized> core::error::Error for Arc<T> {
    #[allow(deprecated)]
    fn cause(&self) -> Option<&dyn core::error::Error> {
        core::error::Error::cause(&**self)
    }

    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        core::error::Error::source(&**self)
    }

    fn provide<'a>(&'a self, req: &mut core::error::Request<'a>) {
        core::error::Error::provide(&**self, req);
    }
}

/// 一个被独占持有的 [`Arc`]。
///
/// 它表示一个已知被独占持有的 `Arc`，也就是说，恰好只有一个强
/// 引用指向它。可以创建多个弱指针，但试图把它们升级成强
/// 引用的操作都会失败，除非它们所指向的 `UniqueArc` 已经被转换成普通的 `Arc`。
///
/// 因为它是被独占持有的，所以 `UniqueArc` 里的内容可以随意修改。一种常见的
/// 用法是：让一个对象在初始化阶段可以修改，之后让它变成
/// 不可变的，并转换成普通的 `Arc`。
///
/// 可以用它作为一种灵活的方式来创建有环的数据结构（引用之间绕成一个圈），就像下面的例子那样。
///
/// ```
/// #![feature(unique_rc_arc)]
/// use std::sync::{Arc, Weak, UniqueArc};
///
/// struct Gadget {
///     me: Weak<Gadget>,
/// }
///
/// fn create_gadget() -> Option<Arc<Gadget>> {
///     let mut rc = UniqueArc::new(Gadget {
///         me: Weak::new(),
///     });
///     rc.me = UniqueArc::downgrade(&rc);
///     Some(UniqueArc::into_arc(rc))
/// }
///
/// create_gadget().unwrap();
/// ```
///
/// 用 `UniqueArc` 而不是 [`Arc::new_cyclic`] 来构建有环的数据结构，有一个好处：
/// [`Arc::new_cyclic`] 的 `data_fn` 参数不能是异步的，也不能返回 [`Result`]。正如下面的
/// 例子所示，`UniqueArc` 让你在构建有环数据时更灵活，
/// 包括可以使用可能失败的或异步的构造函数（创建对象时执行的那段代码）。
#[unstable(feature = "unique_rc_arc", issue = "112566")]
pub struct UniqueArc<
    T: ?Sized,
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")] A: Allocator = Global,
> {
    ptr: NonNull<ArcInner<T>>,
    // Define the ownership of `ArcInner<T>` for drop-check
    _marker: PhantomData<ArcInner<T>>,
    // Invariance is necessary for soundness: once other `Weak`
    // references exist, we already have a form of shared mutability!
    _marker2: PhantomData<*mut T>,
    alloc: A,
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
unsafe impl<T: ?Sized + Sync + Send, A: Allocator + Send + Sync> Send for UniqueArc<T, A> {}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
unsafe impl<T: ?Sized + Sync + Send, A: Allocator + Send + Sync> Sync for UniqueArc<T, A> {}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
// #[unstable(feature = "coerce_unsized", issue = "18598")]
impl<T: ?Sized + Unsize<U>, U: ?Sized, A: Allocator> CoerceUnsized<UniqueArc<U, A>>
    for UniqueArc<T, A>
{
}

//#[unstable(feature = "unique_rc_arc", issue = "112566")]
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
impl<T: ?Sized + Unsize<U>, U: ?Sized> DispatchFromDyn<UniqueArc<U>> for UniqueArc<T> {}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + fmt::Display, A: Allocator> fmt::Display for UniqueArc<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, f)
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + fmt::Debug, A: Allocator> fmt::Debug for UniqueArc<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> fmt::Pointer for UniqueArc<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Pointer::fmt(&(&raw const **self), f)
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> borrow::Borrow<T> for UniqueArc<T, A> {
    fn borrow(&self) -> &T {
        self
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> borrow::BorrowMut<T> for UniqueArc<T, A> {
    fn borrow_mut(&mut self) -> &mut T {
        self
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> AsRef<T> for UniqueArc<T, A> {
    fn as_ref(&self) -> &T {
        self
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> AsMut<T> for UniqueArc<T, A> {
    fn as_mut(&mut self) -> &mut T {
        self
    }
}

#[cfg(not(no_global_oom_handling))]
#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T> From<T> for UniqueArc<T> {
    #[inline(always)]
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> Unpin for UniqueArc<T, A> {}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + PartialEq, A: Allocator> PartialEq for UniqueArc<T, A> {
    /// 判断两个 `UniqueArc` 是否相等。
    ///
    /// 如果两个 `UniqueArc` 的内部值相等，它们就相等。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::sync::UniqueArc;
    ///
    /// let five = UniqueArc::new(5);
    ///
    /// assert!(five == UniqueArc::new(5));
    /// ```
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        PartialEq::eq(&**self, &**other)
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + PartialOrd, A: Allocator> PartialOrd for UniqueArc<T, A> {
    /// 对两个 `UniqueArc` 做部分比较（有些值之间可能比不出大小）。
    ///
    /// 比较这两个值时，会对它们的内部值调用 `partial_cmp()`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::sync::UniqueArc;
    /// use std::cmp::Ordering;
    ///
    /// let five = UniqueArc::new(5);
    ///
    /// assert_eq!(Some(Ordering::Less), five.partial_cmp(&UniqueArc::new(6)));
    /// ```
    #[inline(always)]
    fn partial_cmp(&self, other: &UniqueArc<T, A>) -> Option<Ordering> {
        (**self).partial_cmp(&**other)
    }

    /// 对两个 `UniqueArc` 做小于比较。
    ///
    /// 比较这两个值时，会对它们的内部值调用 `<`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::sync::UniqueArc;
    ///
    /// let five = UniqueArc::new(5);
    ///
    /// assert!(five < UniqueArc::new(6));
    /// ```
    #[inline(always)]
    fn lt(&self, other: &UniqueArc<T, A>) -> bool {
        **self < **other
    }

    /// 对两个 `UniqueArc` 做小于等于比较。
    ///
    /// 比较这两个值时，会对它们的内部值调用 `<=`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::sync::UniqueArc;
    ///
    /// let five = UniqueArc::new(5);
    ///
    /// assert!(five <= UniqueArc::new(5));
    /// ```
    #[inline(always)]
    fn le(&self, other: &UniqueArc<T, A>) -> bool {
        **self <= **other
    }

    /// 对两个 `UniqueArc` 做大于比较。
    ///
    /// 比较这两个值时，会对它们的内部值调用 `>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::sync::UniqueArc;
    ///
    /// let five = UniqueArc::new(5);
    ///
    /// assert!(five > UniqueArc::new(4));
    /// ```
    #[inline(always)]
    fn gt(&self, other: &UniqueArc<T, A>) -> bool {
        **self > **other
    }

    /// 对两个 `UniqueArc` 做大于等于比较。
    ///
    /// 比较这两个值时，会对它们的内部值调用 `>=`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::sync::UniqueArc;
    ///
    /// let five = UniqueArc::new(5);
    ///
    /// assert!(five >= UniqueArc::new(5));
    /// ```
    #[inline(always)]
    fn ge(&self, other: &UniqueArc<T, A>) -> bool {
        **self >= **other
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + Ord, A: Allocator> Ord for UniqueArc<T, A> {
    /// 对两个 `UniqueArc` 做比较。
    ///
    /// 比较这两个值时，会对它们的内部值调用 `cmp()`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    /// use std::sync::UniqueArc;
    /// use std::cmp::Ordering;
    ///
    /// let five = UniqueArc::new(5);
    ///
    /// assert_eq!(Ordering::Less, five.cmp(&UniqueArc::new(6)));
    /// ```
    #[inline]
    fn cmp(&self, other: &UniqueArc<T, A>) -> Ordering {
        (**self).cmp(&**other)
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + Eq, A: Allocator> Eq for UniqueArc<T, A> {}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized + Hash, A: Allocator> Hash for UniqueArc<T, A> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state);
    }
}

impl<T> UniqueArc<T, Global> {
    /// 创建一个新的 `UniqueArc`。
    ///
    /// 可以用 [`UniqueArc::downgrade`] 创建指向这个 `UniqueArc` 的弱引用。把这些弱引用升级的操作，
    /// 在 `UniqueArc` 被转换成 [`Arc`] 之前都会失败。
    /// 把 `UniqueArc` 转换成 [`Arc`] 之后，事先创建的弱引用都会
    /// 指向新的 [`Arc`]。
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    #[must_use]
    pub fn new(value: T) -> Self {
        Self::new_in(value, Global)
    }

    /// 和 [`new`](Self::new) 类似，但如果内存分配
    /// 失败，它会返回一个错误，而不是调用 [`handle_alloc_error`]。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    pub fn try_new(value: T) -> Result<Self, AllocError> {
        Self::try_new_in(value, Global)
    }
}

impl<T, A: Allocator> UniqueArc<T, A> {
    /// 使用指定的分配器（allocator，负责申请和释放内存）创建一个新的 `UniqueArc`。
    ///
    /// 可以用 [`UniqueArc::downgrade`] 创建指向这个 `UniqueArc` 的弱引用。把这些弱引用升级的操作，
    /// 在 `UniqueArc` 被转换成 [`Arc`] 之前都会失败。
    /// 把 `UniqueArc` 转换成 [`Arc`] 之后，事先创建的弱引用都会
    /// 指向新的 [`Arc`]。
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    // #[unstable(feature = "allocator_api", issue = "163177")]
    #[must_use]
    pub fn new_in(data: T, alloc: A) -> Self {
        let (ptr, alloc) = Box::into_non_null_with_allocator(Box::new_in(
            ArcInner {
                strong: atomic::AtomicUsize::new(0),
                // keep one weak reference so if all the weak pointers that are created are dropped
                // the UniqueArc still stays valid.
                weak: atomic::AtomicUsize::new(1),
                data,
            },
            alloc,
        ));
        Self { ptr, _marker: PhantomData, _marker2: PhantomData, alloc }
    }

    /// 和 [`new_in`](Self::new_in) 类似，但如果内存分配
    /// 失败，它会返回一个错误，而不是调用 [`handle_alloc_error`]。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    // #[unstable(feature = "allocator_api", issue = "163177")]
    pub fn try_new_in(data: T, alloc: A) -> Result<Self, AllocError> {
        let (ptr, alloc) = Box::into_non_null_with_allocator(Box::try_new_in(
            ArcInner {
                strong: atomic::AtomicUsize::new(0),
                // keep one weak reference so if all the weak pointers that are created are dropped
                // the UniqueArc still stays valid.
                weak: atomic::AtomicUsize::new(1),
                data,
            },
            alloc,
        )?);
        Ok(Self { ptr, _marker: PhantomData, _marker2: PhantomData, alloc })
    }

    /// 消耗（用掉）这个 `UniqueArc`，返回它里面包着的值和分配器。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    // #[unstable(feature = "allocator_api", issue = "163177")]
    #[must_use]
    pub fn unwrap_with_allocator(this: Self) -> (T, A) {
        let inner_ptr = this.ptr;
        let (data_ptr, alloc) = Self::into_raw_with_allocator(this);

        // SAFETY: Conceptually moves out of the `UniqueRc`.
        // We do not use the data inside ever again.
        let val = unsafe { data_ptr.read() };

        // Drop the strong-weak ref
        drop(Weak { ptr: inner_ptr, alloc: &alloc });

        (val, alloc)
    }

    /// 消耗这个 `UniqueArc`，返回它里面包着的值。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    #[must_use]
    pub fn unwrap(this: Self) -> T {
        Self::unwrap_with_allocator(this).0
    }

    /// 对 `UniqueArc` 里的值做映射（用函数把它变成另一个值），并尽可能重复使用原来分配的内存。
    ///
    /// `f` 会接收到 `UniqueArc` 里那个值的一个引用，调用它得到的返回结果
    /// 同样会放在一个 `UniqueArc` 里返回。
    ///
    /// 注意：这是一个关联函数（通过类型名调用的函数），也就是说你必须
    /// 把它写成 `UniqueArc::map(u, f)`，而不是 `u.map(f)`。这样
    /// 做是为了避免和内部类型上的方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(unique_rc_arc)]
    ///
    /// use std::sync::UniqueArc;
    ///
    /// let r = UniqueArc::new(7);
    /// let new = UniqueArc::map(r, |i| i + 7);
    /// assert_eq!(*new, 14);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    pub fn map<U>(this: Self, f: impl FnOnce(T) -> U) -> UniqueArc<U, A> {
        if size_of::<T>() == size_of::<U>()
            && align_of::<T>() == align_of::<U>()
            && UniqueArc::weak_count(&this) == 0
        {
            // ignore-tidy-undocumented-unsafe
            unsafe {
                let (ptr, alloc) = UniqueArc::into_raw_with_allocator(this);
                let value = ptr.read();
                let allocation =
                    UniqueArc::from_raw_with_allocator(ptr.cast::<mem::MaybeUninit<U>>(), alloc);

                UniqueArc::write(allocation, f(value))
            }
        } else {
            let (val, alloc) = UniqueArc::unwrap_with_allocator(this);
            UniqueArc::new_in(f(val), alloc)
        }
    }

    /// 尝试对 `UniqueArc` 里的值做映射，并尽可能重复使用原来分配的内存。
    ///
    /// `f` 会接收到 `UniqueArc` 里那个值的一个引用并被调用；如果这个操作成功，
    /// 返回结果同样会放在一个 `UniqueArc` 里。
    ///
    /// 注意：这是一个关联函数（通过类型名调用的函数），也就是说你必须
    /// 把它写成 `UniqueArc::try_map(u, f)`，而不是 `u.try_map(f)`。这样
    /// 做是为了避免和内部类型上的方法冲突。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(smart_pointer_try_map)]
    /// #![feature(unique_rc_arc)]
    ///
    /// use std::sync::UniqueArc;
    ///
    /// let b = UniqueArc::new(7);
    /// let new = UniqueArc::try_map(b, u32::try_from).unwrap();
    /// assert_eq!(*new, 7);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "smart_pointer_try_map", issue = "144419")]
    pub fn try_map<R>(
        this: Self,
        f: impl FnOnce(T) -> R,
    ) -> <R::Residual as Residual<UniqueArc<R::Output, A>>>::TryType
    where
        R: Try,
        R::Residual: Residual<UniqueArc<R::Output, A>>,
    {
        if size_of::<T>() == size_of::<R::Output>()
            && align_of::<T>() == align_of::<R::Output>()
            && UniqueArc::weak_count(&this) == 0
        {
            // ignore-tidy-undocumented-unsafe
            unsafe {
                let (ptr, alloc) = UniqueArc::into_raw_with_allocator(this);
                let value = ptr.read();
                let allocation = UniqueArc::from_raw_with_allocator(
                    ptr.cast::<mem::MaybeUninit<R::Output>>(),
                    alloc,
                );

                try { UniqueArc::write(allocation, f(value)?) }
            }
        } else {
            let (val, alloc) = UniqueArc::unwrap_with_allocator(this);
            try { UniqueArc::new_in(f(val)?, alloc) }
        }
    }
}

impl<T: ?Sized, A: Allocator> UniqueArc<T, A> {
    #[cfg(not(no_global_oom_handling))]
    unsafe fn from_raw_with_allocator(ptr: *const T, alloc: A) -> Self {
        // SAFETY: Upheld by caller.
        let offset = unsafe { data_offset(ptr) };

        // Reverse the offset to find the original ArcInner.
        // SAFETY: Upheld by caller.
        let rc_ptr = unsafe { ptr.byte_sub(offset) as *mut ArcInner<T> };

        Self {
            // SAFETY: Upheld by caller.
            ptr: unsafe { NonNull::new_unchecked(rc_ptr) },
            _marker: PhantomData,
            _marker2: PhantomData,
            alloc,
        }
    }

    fn into_raw_with_allocator(this: Self) -> (*const T, A) {
        let this = ManuallyDrop::new(this);
        // SAFETY: The copy of the allocator stored in `this` is forgotten
        (Self::as_ptr(&*this), unsafe { ptr::read(&this.alloc) })
    }

    /// 把这个 `UniqueArc` 转换成普通的 [`Arc`]。
    ///
    /// 这会消耗这个 `UniqueArc`，并返回一个普通的 [`Arc`]，里面装着 `value`，也就是
    /// 传给 `into_arc` 的那个值。
    ///
    /// 在调用这个方法之前创建的所有弱引用，现在都可以升级成强
    /// 引用了。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    #[must_use]
    pub fn into_arc(this: Self) -> Arc<T, A> {
        let this = ManuallyDrop::new(this);

        // Move the allocator out.
        // SAFETY: `this.alloc` will not be accessed again, nor dropped because it is in
        // a `ManuallyDrop`.
        let alloc: A = unsafe { ptr::read(&this.alloc) };

        // SAFETY: This pointer was allocated at creation time so we know it is valid.
        unsafe {
            // Convert our weak reference into a strong reference
            (*this.ptr.as_ptr()).strong.store(1, Release);
            Arc::from_inner_in(this.ptr, alloc)
        }
    }

    #[cfg(not(no_global_oom_handling))]
    fn weak_count(this: &Self) -> usize {
        this.inner().weak.load(Acquire) - 1
    }

    #[cfg(not(no_global_oom_handling))]
    fn inner(&self) -> &ArcInner<T> {
        // SAFETY: while this UniqueArc is alive we're guaranteed that the inner pointer is valid.
        unsafe { self.ptr.as_ref() }
    }

    fn as_ptr(this: &Self) -> *const T {
        let ptr: *mut ArcInner<T> = NonNull::as_ptr(this.ptr);

        // SAFETY: This cannot go through Deref::deref or UniqueArc::inner because
        // this is required to retain raw/mut provenance such that e.g. `get_mut` can
        // write through the pointer after the Rc is recovered through `from_raw`.
        unsafe { &raw mut (*ptr).data }
    }

    #[inline]
    fn into_inner_with_allocator(this: Self) -> (NonNull<ArcInner<T>>, A) {
        let this = mem::ManuallyDrop::new(this);
        // SAFETY: Pointer is valid for reads and only read once.
        (this.ptr, unsafe { ptr::read(&this.alloc) })
    }

    #[inline]
    unsafe fn from_inner_in(ptr: NonNull<ArcInner<T>>, alloc: A) -> Self {
        Self { ptr, _marker: PhantomData, _marker2: PhantomData, alloc }
    }
}

impl<T: ?Sized, A: AllocatorClone> UniqueArc<T, A> {
    /// 创建一个指向这个 `UniqueArc` 的新弱引用。
    ///
    /// 在这个 `UniqueArc` 被转换
    /// 成 [`Arc`]（使用 [`UniqueArc::into_arc`]）之前，试图升级这个弱引用都会失败。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    #[must_use]
    pub fn downgrade(this: &Self) -> Weak<T, A> {
        // Using a relaxed ordering is alright here, as knowledge of the
        // original reference prevents other threads from erroneously deleting
        // the object or converting the object to a normal `Arc<T, A>`.
        //
        // Note that we don't need to test if the weak counter is locked because there
        // are no such operations like `Arc::get_mut` or `Arc::make_mut` that will lock
        // the weak counter.
        //
        // SAFETY: This pointer was allocated at creation time so we know it is valid.
        let old_size = unsafe { (*this.ptr.as_ptr()).weak.fetch_add(1, Relaxed) };

        // See comments in Arc::clone() for why we do this (for mem::forget).
        if old_size > MAX_REFCOUNT {
            intrinsics::abort_immediate();
        }

        Weak { ptr: this.ptr, alloc: this.alloc.clone() }
    }
}

impl<T, A: Allocator> UniqueArc<mem::MaybeUninit<T>, A> {
    /// 写入值，然后转换成 `UniqueArc<T, A>`。
    ///
    /// 这个方法的转换方式和 [`assume_init`](Self::assume_init) 类似，但
    /// 它会在转换之前先把 `value` 写进去，因此保证了安全。
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    #[must_use]
    pub fn write(mut this: Self, value: T) -> UniqueArc<T, A> {
        // SAFETY: Writing initialises the wrapped value.
        unsafe {
            this.write(value);
            this.assume_init()
        }
    }

    /// 转换成 `UniqueArc<T, A>`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 和 [`MaybeUninit::assume_init`] 一样，
    /// 必须由调用者来保证这个值
    /// 确实处于已经初始化的状态。
    /// 如果内容还没有完全初始化就调用它，
    /// 会立即导致未定义行为（程序可能做出任何无法预料的事情）。
    ///
    /// [`MaybeUninit::assume_init`]: mem::MaybeUninit::assume_init
    #[unstable(feature = "unique_rc_arc", issue = "112566")]
    #[must_use]
    pub unsafe fn assume_init(self) -> UniqueArc<T, A> {
        let (ptr, alloc) = UniqueArc::into_inner_with_allocator(self);
        // SAFETY: Upheld by caller.
        unsafe { UniqueArc::from_inner_in(ptr.cast(), alloc) }
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> Deref for UniqueArc<T, A> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: This pointer was allocated at creation time so we know it is valid.
        unsafe { &self.ptr.as_ref().data }
    }
}

// #[unstable(feature = "unique_rc_arc", issue = "112566")]
#[unstable(feature = "pin_coerce_unsized_trait", issue = "150112")]
unsafe impl<T: ?Sized, A: StaticAllocator> PinSafePointer for UniqueArc<T, A> {}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: ?Sized, A: Allocator> DerefMut for UniqueArc<T, A> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: This pointer was allocated at creation time so we know it is valid. We know we
        // have unique ownership and therefore it's safe to make a mutable reference because
        // `UniqueArc` owns the only strong reference to itself.
        // We also need to be careful to only create a mutable reference to the `data` field,
        // as a mutable reference to the entire `ArcInner` would assert uniqueness over the
        // ref count fields too, invalidating any attempt by `Weak`s to access the ref count.
        unsafe { &mut (*self.ptr.as_ptr()).data }
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
// #[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl<T: ?Sized, A: Allocator> DerefPure for UniqueArc<T, A> {}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
unsafe impl<#[may_dangle] T: ?Sized, A: Allocator> Drop for UniqueArc<T, A> {
    fn drop(&mut self) {
        // See `Arc::drop_slow` which drops an `Arc` with a strong count of 0.
        // SAFETY: This pointer was allocated at creation time so we know it is valid.
        let _weak = Weak { ptr: self.ptr, alloc: &self.alloc };

        // ignore-tidy-undocumented-unsafe
        unsafe { ptr::drop_in_place(&mut (*self.ptr.as_ptr()).data) };
    }
}

#[stable(feature = "allocator_api", since = "1.100.0")]
unsafe impl<T: ?Sized + Allocator, A: Allocator> Allocator for Arc<T, A> {
    #[inline]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        (**self).allocate(layout)
    }

    #[inline]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        (**self).allocate_zeroed(layout)
    }

    #[inline]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).deallocate(ptr, layout) }
    }

    #[inline]
    unsafe fn grow(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).grow(ptr, old_layout, new_layout) }
    }

    #[inline]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).grow_zeroed(ptr, old_layout, new_layout) }
    }

    #[inline]
    unsafe fn shrink(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).shrink(ptr, old_layout, new_layout) }
    }
}

/// 这个 trait 实现是不稳定的，只能在 nightly（每日构建的开发版）上配合 `feature(allocator_ext)` 使用。
#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
#[unstable_feature_bound(allocator_ext)]
impl<T: ?Sized + Allocator, A: Allocator> AllocatorNightly for Arc<T, A> {}

#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
unsafe impl<T: Allocator + ?Sized, A: AllocatorClone> AllocatorClone for Arc<T, A> {}
