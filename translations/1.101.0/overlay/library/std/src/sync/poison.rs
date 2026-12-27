//! 使用毒化机制的同步对象。
//!
//! # <a id="poisoning"></a>毒化（poisoning）
//!
//! 这个模块里的所有同步对象都实现了一种叫做
//! “毒化”的策略：如果某个同步原语发现
//! 有线程在持有它所授予的独占访问权限时发生了 panic，
//! 这个原语就会变成毒化状态。然后这个信息会被传播给所有其他线程，
//! 用来表明这个原语所保护的数据很可能已经被污染
//! （某个不变量没有被维持住）。
//!
//! 这种“毒化”状态具体怎样影响其他线程，以及
//! panic 是会被可靠地识别到还是只是尽力识别，取决于
//! 具体的原语。请参阅下面的[概览](#overview)。
//!
//! 这个模块里的同步对象有一些不使用毒化机制的替代实现，
//! 它们在 [`std::sync::nonpoison`] 模块里。
//!
//! [`std::sync::nonpoison`]: crate::sync::nonpoison
//!
//! # <a id="overview"></a>概述
//!
//! 下面列出了这个模块提供的同步对象，
//! 并对每个对象做了概要介绍，
//! 还描述了它是怎样使用“毒化”的。
//!
//! - [`Condvar`]：条件变量，提供在
//!   等待某个事件发生时阻塞（停下来等待）一个线程的能力。
//!
//!   条件变量通常和
//!   一个布尔谓词（也就是一个条件）以及一把互斥锁关联在一起。
//!   这个实现与 [`poison::Mutex`](Mutex) 配套使用，
//!   而后者使用了毒化机制。
//!   因此，[`Condvar::wait()`] 会返回一个 [`LockResult`]，
//!   就像 [`poison::Mutex::lock()`](Mutex::lock) 那样。
//!
//! - [`Mutex`]：互斥机制，它保证
//!   同一时刻最多只有一个线程能访问某些数据。
//!
//!   在持有锁的时候发生 panic 通常会让互斥锁被毒化，但
//!   并不保证在所有情况下都能检测到这种情况。
//!   [`Mutex::lock()`] 会返回一个 [`LockResult`]，提供了一种
//!   处理毒化状态的办法。更多信息请参阅 [`Mutex` 的文档](Mutex#poisoning)。
//!
//! - [`RwLock`]：提供一种互斥机制，它允许
//!   同时有多个读者，而同一时刻只允许一个
//!   写者。在某些情况下，这比
//!   互斥锁更高效。
//!
//!   和 [`Mutex`] 一样，这个实现在发生 panic 时通常会被毒化。
//!   不过请注意，只有在 panic 是在 `RwLock`
//!   被独占锁定（写入模式）的时候发生，它才可能被毒化。如果任何读者发生了 panic，
//!   那么这把锁不会被毒化。
//!
//! 注意，[`Once`] 类型也使用了毒化机制，但由于它有不会毒化的 `force`
//! 方法可用，所以没有单独的 `nonpoison` 版本和 `poison` 版本。
//!
//! [`Once`]: crate::sync::Once

#[stable(feature = "rust1", since = "1.0.0")]
pub use self::condvar::Condvar;
#[unstable(feature = "mapped_lock_guards", issue = "117108")]
pub use self::mutex::MappedMutexGuard;
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::mutex::{Mutex, MutexGuard};
#[unstable(feature = "mapped_lock_guards", issue = "117108")]
pub use self::rwlock::{MappedRwLockReadGuard, MappedRwLockWriteGuard};
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::rwlock::{RwLock, RwLockReadGuard, RwLockWriteGuard};
use crate::error::Error;
use crate::fmt;
#[cfg(panic = "unwind")]
use crate::sync::atomic::{Atomic, AtomicBool, Ordering};
#[cfg(panic = "unwind")]
use crate::thread;

mod condvar;
#[stable(feature = "rust1", since = "1.0.0")]
mod mutex;
mod rwlock;

pub(crate) struct Flag {
    #[cfg(panic = "unwind")]
    failed: Atomic<bool>,
}

// Note that the Ordering uses to access the `failed` field of `Flag` below is
// always `Relaxed`, and that's because this isn't actually protecting any data,
// it's just a flag whether we've panicked or not.
//
// The actual location that this matters is when a mutex is **locked** which is
// where we have external synchronization ensuring that we see memory
// reads/writes to this flag.
//
// As a result, if it matters, we should see the correct value for `failed` in
// all cases.

impl Flag {
    #[inline]
    pub(crate) const fn new() -> Flag {
        Flag {
            #[cfg(panic = "unwind")]
            failed: AtomicBool::new(false),
        }
    }

    /// 为不带守卫的借用检查这个标志，这时我们只关心已经存在的毒化。
    #[inline]
    pub(crate) fn borrow(&self) -> LockResult<()> {
        if self.get() { Err(PoisonError::new(())) } else { Ok(()) }
    }

    /// 为带守卫的借用检查这个标志，这时当 `done` 为真时我们也可能设置毒化。
    #[inline]
    pub(crate) fn guard(&self) -> LockResult<Guard> {
        let ret = Guard {
            #[cfg(panic = "unwind")]
            panicking: thread::panicking(),
        };
        if self.get() { Err(PoisonError::new(ret)) } else { Ok(ret) }
    }

    #[inline]
    #[cfg(panic = "unwind")]
    pub(crate) fn done(&self, guard: &Guard) {
        if !guard.panicking && thread::panicking() {
            self.failed.store(true, Ordering::Relaxed);
        }
    }

    #[inline]
    #[cfg(not(panic = "unwind"))]
    pub(crate) fn done(&self, _guard: &Guard) {}

    #[inline]
    #[cfg(panic = "unwind")]
    pub(crate) fn get(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }

    #[inline(always)]
    #[cfg(not(panic = "unwind"))]
    pub(crate) fn get(&self) -> bool {
        false
    }

    #[inline]
    pub(crate) fn clear(&self) {
        #[cfg(panic = "unwind")]
        self.failed.store(false, Ordering::Relaxed)
    }
}

#[derive(Clone)]
pub(crate) struct Guard {
    #[cfg(panic = "unwind")]
    panicking: bool,
}

/// 一种在获取锁时可能被返回的错误类型。
///
/// 只要有线程在锁被持有的时候失败了，[`Mutex`] 和 [`RwLock`] 都会被毒化。
/// 至于什么时候锁会被毒化，其确切含义记录在
/// 每把锁自己的文档里。对于处于毒化状态的锁，除非手动清除这个状态，
/// 否则以后每次获取都会返回这个错误。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::sync::{Arc, Mutex};
/// use std::thread;
///
/// let mutex = Arc::new(Mutex::new(1));
///
/// // 把这个互斥锁（mutex，一次只让一个线程进入的锁）毒化（poison，标记成“出过错”）
/// let c_mutex = Arc::clone(&mutex);
/// let _ = thread::spawn(move || {
///     let mut data = c_mutex.lock().unwrap();
///     *data = 2;
///     panic!();
/// }).join();
///
/// match mutex.lock() {
///     Ok(_) => unreachable!(),
///     Err(p_err) => {
///         let data = p_err.get_ref();
///         println!("recovered: {data}");
///     }
/// };
/// ```
/// [`Mutex`]: crate::sync::Mutex
/// [`RwLock`]: crate::sync::RwLock
#[stable(feature = "rust1", since = "1.0.0")]
pub struct PoisonError<T> {
    data: T,
    #[cfg(not(panic = "unwind"))]
    _never: !,
}

/// 一种枚举，列出尝试获取锁时可能出现的、与 [`TryLockResult`] 相关的
/// 错误，这些错误可能来自 [`try_lock`] 方法（在
/// [`Mutex`] 上），或者 [`try_read`] 和 [`try_write`] 方法（在 [`RwLock`] 上）。
///
/// [`try_lock`]: crate::sync::Mutex::try_lock
/// [`try_read`]: crate::sync::RwLock::try_read
/// [`try_write`]: crate::sync::RwLock::try_write
/// [`Mutex`]: crate::sync::Mutex
/// [`RwLock`]: crate::sync::RwLock
#[stable(feature = "rust1", since = "1.0.0")]
pub enum TryLockError<T> {
    /// 因为另一个线程在持有
    /// 这把锁的时候失败了，所以无法获取它。
    #[stable(feature = "rust1", since = "1.0.0")]
    Poisoned(#[stable(feature = "rust1", since = "1.0.0")] PoisonError<T>),
    /// 因为这个操作
    /// 否则就会阻塞（停下来等待），所以此时无法获取这把锁。
    #[stable(feature = "rust1", since = "1.0.0")]
    WouldBlock,
}

/// 一个类型别名，表示可能被毒化的加锁方法的结果。
///
/// 这个结果的 [`Ok`] 变体表示这个原语没有
/// 被毒化，操作的结果就包含在里面。[`Err`] 变体表示
/// 这个原语被毒化了。注意，[`Err`] 变体*还*携带了
/// 一个由加锁方法赋予的关联值，可以通过
/// [`into_inner`] 方法获取它。这个关联值的含义取决于对应的
/// 加锁方法。
///
/// [`into_inner`]: PoisonError::into_inner
#[stable(feature = "rust1", since = "1.0.0")]
pub type LockResult<T> = Result<T, PoisonError<T>>;

/// 一个类型别名，表示非阻塞加锁方法的结果。
///
/// 更多信息请参阅 [`LockResult`]。`TryLockResult` 不一定
/// 在 [`Err`] 类型里持有相关的守卫，因为这把锁可能
/// 是因为其他原因而没有被获取。
#[stable(feature = "rust1", since = "1.0.0")]
pub type TryLockResult<Guard> = Result<Guard, TryLockError<Guard>>;

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> fmt::Debug for PoisonError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PoisonError").finish_non_exhaustive()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> fmt::Display for PoisonError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        "poisoned lock: another task failed inside".fmt(f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> Error for PoisonError<T> {}

impl<T> PoisonError<T> {
    /// 创建一个 `PoisonError`。
    ///
    /// 它通常是由 [`Mutex::lock`](crate::sync::Mutex::lock)
    /// 或 [`RwLock::read`](crate::sync::RwLock::read) 这样的方法创建的。
    ///
    /// 如果 std 是用 `panic="abort"` 构建的，这个方法可能会发生 panic。
    #[doc(auto_cfg = false)]
    #[cfg(panic = "unwind")]
    #[stable(feature = "sync_poison", since = "1.2.0")]
    pub fn new(data: T) -> PoisonError<T> {
        PoisonError { data }
    }

    /// 创建一个 `PoisonError`。
    ///
    /// 它通常是由 [`Mutex::lock`](crate::sync::Mutex::lock)
    /// 或 [`RwLock::read`](crate::sync::RwLock::read) 这样的方法创建的。
    ///
    /// 如果 std 是用 `panic="abort"` 构建的，这个方法可能会发生 panic。
    #[doc(auto_cfg = false)]
    #[cfg(not(panic = "unwind"))]
    #[stable(feature = "sync_poison", since = "1.2.0")]
    #[track_caller]
    pub fn new(_data: T) -> PoisonError<T> {
        panic!("PoisonError created in a libstd built with panic=\"abort\"")
    }

    /// 消耗掉这个表示锁被毒化的错误，返回
    /// 里面关联的数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::HashSet;
    /// use std::sync::{Arc, Mutex};
    /// use std::thread;
    ///
    /// let mutex = Arc::new(Mutex::new(HashSet::new()));
    ///
    /// // 把这个互斥锁毒化
    /// let c_mutex = Arc::clone(&mutex);
    /// let _ = thread::spawn(move || {
    ///     let mut data = c_mutex.lock().unwrap();
    ///     data.insert(10);
    ///     panic!();
    /// }).join();
    ///
    /// let p_err = mutex.lock().unwrap_err();
    /// let data = p_err.into_inner();
    /// println!("recovered {} items", data.len());
    /// ```
    #[stable(feature = "sync_poison", since = "1.2.0")]
    pub fn into_inner(self) -> T {
        self.data
    }

    /// 深入这个表示锁被毒化的错误，返回
    /// 一个指向关联数据的引用。
    #[stable(feature = "sync_poison", since = "1.2.0")]
    pub fn get_ref(&self) -> &T {
        &self.data
    }

    /// 深入这个表示锁被毒化的错误，返回
    /// 一个指向关联数据的可变引用。
    #[stable(feature = "sync_poison", since = "1.2.0")]
    pub fn get_mut(&mut self) -> &mut T {
        &mut self.data
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> From<PoisonError<T>> for TryLockError<T> {
    fn from(err: PoisonError<T>) -> TryLockError<T> {
        TryLockError::Poisoned(err)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> fmt::Debug for TryLockError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            #[cfg(panic = "unwind")]
            TryLockError::Poisoned(..) => "Poisoned(..)".fmt(f),
            #[cfg(not(panic = "unwind"))]
            TryLockError::Poisoned(ref p) => match p._never {},
            TryLockError::WouldBlock => "WouldBlock".fmt(f),
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> fmt::Display for TryLockError<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            #[cfg(panic = "unwind")]
            TryLockError::Poisoned(..) => "poisoned lock: another task failed inside",
            #[cfg(not(panic = "unwind"))]
            TryLockError::Poisoned(ref p) => match p._never {},
            TryLockError::WouldBlock => "try_lock failed because the operation would block",
        }
        .fmt(f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> Error for TryLockError<T> {
    #[allow(deprecated)]
    fn cause(&self) -> Option<&dyn Error> {
        match *self {
            #[cfg(panic = "unwind")]
            TryLockError::Poisoned(ref p) => Some(p),
            #[cfg(not(panic = "unwind"))]
            TryLockError::Poisoned(ref p) => match p._never {},
            _ => None,
        }
    }
}

pub(crate) fn map_result<T, U, F>(result: LockResult<T>, f: F) -> LockResult<U>
where
    F: FnOnce(T) -> U,
{
    match result {
        Ok(t) => Ok(f(t)),
        #[cfg(panic = "unwind")]
        Err(PoisonError { data }) => Err(PoisonError::new(f(data))),
    }
}
