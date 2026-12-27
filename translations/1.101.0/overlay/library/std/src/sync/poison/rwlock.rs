use crate::cell::UnsafeCell;
use crate::fmt;
use crate::marker::PhantomData;
use crate::mem::{self, ManuallyDrop, forget};
use crate::ops::{Deref, DerefMut};
use crate::ptr::NonNull;
use crate::sync::{LockResult, PoisonError, TryLockError, TryLockResult, poison};
use crate::sys::sync as sys;

/// 读写锁
///
/// 这种锁允许在任意时刻有多个读者，或者最多一个写者。
/// 这种锁的写入部分通常允许修改
/// 底层的数据（独占访问），而读取部分通常
/// 允许只读访问（共享访问）。
///
/// 相比之下，[`Mutex`] 不区分获取锁的是读者
/// 还是写者，所以会阻塞（停下来等待）所有等待这把锁
/// 变得可用的线程。而 `RwLock` 会允许多个读者
/// 获取这把锁，只要没有写者持有它。
///
/// 这把锁的优先级策略取决于底层操作系统
/// 的实现，这个类型不保证
/// 会使用某种特定的策略。特别地，一个正在等待通过
/// `write` 获取这把锁的写者，可能会也可能不会阻塞并发的
/// `read` 调用，例如：
///
/// <details><summary>可能导致死锁的例子</summary>
///
/// ```text
/// // Thread 1              |  // Thread 2
/// let _rg1 = lock.read();  |
///                          |  // will block
///                          |  let _wg = lock.write();
/// // may deadlock          |
/// let _rg2 = lock.read();  |
/// ```
///
/// </details>
///
/// 类型参数 `T` 代表这把锁所保护的数据。要求
/// `T` 满足 [`Send`]，这样才能跨线程共享，并且满足
/// [`Sync`]，这样才能允许读者并发访问。由加锁方法
/// 返回的 RAII 守卫实现了 [`Deref`]（以及 [`DerefMut`]，
/// 用于 `write` 方法），用来允许访问锁里的内容。
///
/// # <a id="poisoning"></a>毒化（poisoning）
///
/// 和 [`Mutex`] 一样，`RwLock` 在发生 panic 时[通常][usually]会被毒化。不过
/// 请注意，只有当 panic 是在 `RwLock`
/// 被独占锁定（写入模式）的时候发生，它才可能被毒化。如果任何读者发生了 panic，
/// 那么这把锁不会被毒化。
///
/// [usually]: super::Mutex#poisoning
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::sync::{Arc, RwLock};
/// use std::thread;
/// use std::time::Duration;
///
/// let data = Arc::new(RwLock::new(5));
///
/// // Multiple readers can access in parallel.
/// for i in 0..3 {
///     let lock_clone = Arc::clone(&data);
///
///     thread::spawn(move || {
///         let value = lock_clone.read().unwrap();
///
///         println!("Reader {}: Read value {}, now holding lock...", i, *value);
///
///         // Simulating a long read operation
///         thread::sleep(Duration::from_secs(1));
///
///         println!("Reader {}: Dropping lock.", i);
///         // Read lock unlocked when going out of scope.
///     });
/// }
///
/// thread::sleep(Duration::from_millis(100));  // Wait for readers to start
///
/// // While all readers can proceed, a call to .write() has to wait for
//  // current active reader locks.
/// let mut writable_data = data.write().unwrap();
/// println!("Writer proceeds...");
/// *writable_data += 1;
/// ```
///
/// [`Mutex`]: super::Mutex
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "RwLock")]
pub struct RwLock<#[rustc_assert_variance(invariant)] T: ?Sized> {
    /// 用来同步各线程对受保护数据的访问的内部 [`sys::RwLock`]。
    inner: sys::RwLock,
    /// 一个标志，表示这把 `RwLock` 是否已经被毒化。
    poison: poison::Flag,
    /// 受锁保护的数据。
    data: UnsafeCell<T>,
}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: ?Sized + Send> Send for RwLock<T> {}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: ?Sized + Send + Sync> Sync for RwLock<T> {}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Guards
////////////////////////////////////////////////////////////////////////////////////////////////////

/// 一种 RAII 结构，被丢弃时
/// 用来放开一把锁的共享读取权限。
///
/// 这个结构是由 [`read`] 和 [`try_read`] 方法创建的，这些方法在
/// [`RwLock`] 上。
///
/// [`read`]: RwLock::read
/// [`try_read`]: RwLock::try_read
#[must_use = "if unused the RwLock will immediately unlock"]
#[must_not_suspend = "holding a RwLockReadGuard across suspend \
                      points can cause deadlocks, delays, \
                      and cause Futures to not implement `Send`"]
#[stable(feature = "rust1", since = "1.0.0")]
#[clippy::has_significant_drop]
#[cfg_attr(not(test), rustc_diagnostic_item = "RwLockReadGuard")]
pub struct RwLockReadGuard<
    #[rustc_assert_variance(covariant)] 'rwlock,
    #[rustc_assert_variance(covariant)] T: ?Sized + 'rwlock,
> {
    /// 指向 `RwLock` 所保护的数据的指针。注意，这里我们用的是指针，而不是
    /// `&'rwlock T`，为的是避免违反 `noalias`，因为 `RwLockReadGuard` 实例的不可变性
    /// 只保持到它被丢弃为止，而不是贯穿它的整个作用域。
    /// 用 `NonNull` 而不用 `*const T`，是为了能做小生境优化（niche optimization，利用永远不会出现的值来省空间）。`NonNull` 还
    /// 对 `T` 是协变的，就像 `&T` 那样。
    data: NonNull<T>,
    /// 指向内部的 [`sys::RwLock`] 的引用，我们已经为读取锁定了它。
    inner_lock: &'rwlock sys::RwLock,
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> !Send for RwLockReadGuard<'_, T> {}

#[stable(feature = "rwlock_guard_sync", since = "1.23.0")]
unsafe impl<T: ?Sized + Sync> Sync for RwLockReadGuard<'_, T> {}

/// 一种 RAII 结构，被丢弃时
/// 用来放开一把锁的独占写入权限。
///
/// 这个结构是由 [`write`] 和 [`try_write`] 方法创建的，这些方法
/// 在 [`RwLock`] 上。
///
/// [`write`]: RwLock::write
/// [`try_write`]: RwLock::try_write
#[must_use = "if unused the RwLock will immediately unlock"]
#[must_not_suspend = "holding a RwLockWriteGuard across suspend \
                      points can cause deadlocks, delays, \
                      and cause Future's to not implement `Send`"]
#[stable(feature = "rust1", since = "1.0.0")]
#[clippy::has_significant_drop]
#[cfg_attr(not(test), rustc_diagnostic_item = "RwLockWriteGuard")]
pub struct RwLockWriteGuard<
    #[rustc_assert_variance(covariant)] 'rwlock,
    #[rustc_assert_variance(invariant)] T: ?Sized + 'rwlock,
> {
    /// 指向我们已经为写入锁定的那把 [`RwLock`] 的引用。
    lock: &'rwlock RwLock<T>,
    /// 毒化守卫。更多信息请参阅 [`poison`] 模块。
    poison: poison::Guard,
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> !Send for RwLockWriteGuard<'_, T> {}

#[stable(feature = "rwlock_guard_sync", since = "1.23.0")]
unsafe impl<T: ?Sized + Sync> Sync for RwLockWriteGuard<'_, T> {}

/// 一种 RAII 结构，被丢弃时用来放开一把锁的共享读取权限，
/// 它可以指向受保护数据的某个子字段。
///
/// 这个结构是由 [`map`] 和 [`filter_map`] 方法创建的，这些方法
/// 在 [`RwLockReadGuard`] 上。
///
/// [`map`]: RwLockReadGuard::map
/// [`filter_map`]: RwLockReadGuard::filter_map
#[must_use = "if unused the RwLock will immediately unlock"]
#[must_not_suspend = "holding a MappedRwLockReadGuard across suspend \
                      points can cause deadlocks, delays, \
                      and cause Futures to not implement `Send`"]
#[unstable(feature = "mapped_lock_guards", issue = "117108")]
#[clippy::has_significant_drop]
pub struct MappedRwLockReadGuard<
    #[rustc_assert_variance(covariant)] 'rwlock,
    #[rustc_assert_variance(covariant)] T: ?Sized + 'rwlock,
> {
    /// 指向 `RwLock` 所保护的数据的指针。注意，这里我们用的是指针，而不是
    /// `&'rwlock T`，为的是避免违反 `noalias`，因为 `MappedRwLockReadGuard` 实例的不可变性
    /// 只保持到它被丢弃为止，而不是贯穿它的整个作用域。
    /// 用 `NonNull` 而不用 `*const T`，是为了能做小生境优化（niche optimization，利用永远不会出现的值来省空间）。`NonNull` 还
    /// 对 `T` 是协变的，就像 `&T` 那样。
    data: NonNull<T>,
    /// 指向内部的 [`sys::RwLock`] 的引用，我们已经为读取锁定了它。
    inner_lock: &'rwlock sys::RwLock,
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized> !Send for MappedRwLockReadGuard<'_, T> {}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
unsafe impl<T: ?Sized + Sync> Sync for MappedRwLockReadGuard<'_, T> {}

/// 一种 RAII 结构，被丢弃时用来放开一把锁的独占写入权限，
/// 它可以指向受保护数据的某个子字段。
///
/// 这个结构是由 [`map`] 和 [`filter_map`] 方法创建的，这些方法
/// 在 [`RwLockWriteGuard`] 上。
///
/// [`map`]: RwLockWriteGuard::map
/// [`filter_map`]: RwLockWriteGuard::filter_map
#[must_use = "if unused the RwLock will immediately unlock"]
#[must_not_suspend = "holding a MappedRwLockWriteGuard across suspend \
                      points can cause deadlocks, delays, \
                      and cause Future's to not implement `Send`"]
#[unstable(feature = "mapped_lock_guards", issue = "117108")]
#[clippy::has_significant_drop]
pub struct MappedRwLockWriteGuard<
    #[rustc_assert_variance(covariant)] 'rwlock,
    #[rustc_assert_variance(invariant)] T: ?Sized + 'rwlock,
> {
    /// 指向 `RwLock` 所保护的数据的指针。注意，这里我们用的是指针，而不是
    /// `&'rwlock T`，为的是避免违反 `noalias`，因为 `MappedRwLockWriteGuard` 实例的唯一性
    /// 只保持到它被丢弃为止，而不是贯穿它的整个作用域。
    /// 用 `NonNull` 而不用 `*const T`，是为了能做小生境优化。
    data: NonNull<T>,
    /// `NonNull` 对 `T` 是协变的，所以我们在这里加了一个 `PhantomData<&'rwlock mut T>` 字段，用来
    /// 强制对 `T` 保持正确的不变性（invariance，既不协变也不逆变）。
    _variance: PhantomData<&'rwlock mut T>,
    /// 指向内部的 [`sys::RwLock`] 的引用，我们已经为写入锁定了它。
    inner_lock: &'rwlock sys::RwLock,
    /// 指向原来的 `RwLock` 的毒化状态的引用。
    poison_flag: &'rwlock poison::Flag,
    /// 毒化守卫。更多信息请参阅 [`poison`] 模块。
    poison_guard: poison::Guard,
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized> !Send for MappedRwLockWriteGuard<'_, T> {}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
unsafe impl<T: ?Sized + Sync> Sync for MappedRwLockWriteGuard<'_, T> {}

////////////////////////////////////////////////////////////////////////////////////////////////////
// Implementations
////////////////////////////////////////////////////////////////////////////////////////////////////

impl<T> RwLock<T> {
    /// 创建一个新的 `RwLock<T>` 实例，它处于未锁定状态。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::RwLock;
    ///
    /// let lock = RwLock::new(5);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_locks", since = "1.63.0")]
    #[inline]
    pub const fn new(t: T) -> RwLock<T> {
        RwLock { inner: sys::RwLock::new(), poison: poison::Flag::new(), data: UnsafeCell::new(t) }
    }

    /// 通过克隆来返回里面保存的值。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `RwLock` 被毒化了，这个函数会返回一个错误。一把
    /// `RwLock` 在写者持有独占
    /// 锁的时候发生 panic，就会被毒化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(lock_value_accessors)]
    ///
    /// use std::sync::RwLock;
    ///
    /// let mut lock = RwLock::new(7);
    ///
    /// assert_eq!(lock.get_cloned().unwrap(), 7);
    /// ```
    #[unstable(feature = "lock_value_accessors", issue = "133407")]
    pub fn get_cloned(&self) -> Result<T, PoisonError<()>>
    where
        T: Clone,
    {
        match self.read() {
            Ok(guard) => Ok((*guard).clone()),
            Err(_) => Err(PoisonError::new(())),
        }
    }

    /// 设置里面保存的值。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数会返回一个错误，其中包含传入的 `value`，前提是
    /// `RwLock` 被毒化了。一把 `RwLock` 在写者
    /// 持有独占锁的时候发生 panic，就会被毒化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(lock_value_accessors)]
    ///
    /// use std::sync::RwLock;
    ///
    /// let mut lock = RwLock::new(7);
    ///
    /// assert_eq!(lock.get_cloned().unwrap(), 7);
    /// lock.set(11).unwrap();
    /// assert_eq!(lock.get_cloned().unwrap(), 11);
    /// ```
    #[unstable(feature = "lock_value_accessors", issue = "133407")]
    #[lint::should_not_be_called_on_const_items]
    pub fn set(&self, value: T) -> Result<(), PoisonError<T>> {
        if mem::needs_drop::<T>() {
            // If the contained value has non-trivial destructor, we
            // call that destructor after the lock being released.
            self.replace(value).map(drop)
        } else {
            match self.write() {
                Ok(mut guard) => {
                    *guard = value;

                    Ok(())
                }
                Err(_) => Err(PoisonError::new(value)),
            }
        }
    }

    /// 把里面保存的值替换成 `value`，并返回原来保存的旧值。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数会返回一个错误，其中包含传入的 `value`，前提是
    /// `RwLock` 被毒化了。一把 `RwLock` 在写者
    /// 持有独占锁的时候发生 panic，就会被毒化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(lock_value_accessors)]
    ///
    /// use std::sync::RwLock;
    ///
    /// let mut lock = RwLock::new(7);
    ///
    /// assert_eq!(lock.replace(11).unwrap(), 7);
    /// assert_eq!(lock.get_cloned().unwrap(), 11);
    /// ```
    #[unstable(feature = "lock_value_accessors", issue = "133407")]
    #[lint::should_not_be_called_on_const_items]
    pub fn replace(&self, value: T) -> LockResult<T> {
        match self.write() {
            Ok(mut guard) => Ok(mem::replace(&mut *guard, value)),
            Err(_) => Err(PoisonError::new(value)),
        }
    }
}

impl<T: ?Sized> RwLock<T> {
    /// 以共享的读取权限锁定这把 `RwLock`，在此过程中阻塞（停下来等待）当前线程，
    /// 直到能够获取到这把锁。
    ///
    /// 调用这个方法的线程会被阻塞（停下来等待），直到
    /// 不再有写者持有这把锁。当这个方法返回时，锁里可能
    /// 还有其他的读者。这个方法不提供任何
    /// 关于有竞争的读者或写者谁会先
    /// 获取到锁的顺序保证。
    ///
    /// 返回一个 RAII 守卫，它被丢弃后
    /// 会放开这个线程的共享访问权限。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `RwLock` 被毒化了，这个函数会返回一个错误。一把
    /// `RwLock` 在写者持有独占
    /// 锁的时候发生 panic，就会被毒化。这个失败会在
    /// 获取到锁之后立刻发生。获取到的锁守卫会包含在返回的
    /// 错误里。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果当前线程已经以读取或写入的模式持有了这把锁，
    /// 那么调用这个函数时可能会发生 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, RwLock};
    /// use std::thread;
    ///
    /// let lock = Arc::new(RwLock::new(1));
    /// let c_lock = Arc::clone(&lock);
    ///
    /// let n = lock.read().unwrap();
    /// assert_eq!(*n, 1);
    ///
    /// thread::spawn(move || {
    ///     let r = c_lock.read();
    ///     assert!(r.is_ok());
    /// }).join().unwrap();
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn read(&self) -> LockResult<RwLockReadGuard<'_, T>> {
        unsafe {
            self.inner.read();
            RwLockReadGuard::new(self)
        }
    }

    /// 尝试以共享的读取权限获取这把 `RwLock`。
    ///
    /// 如果此时无法授予这个权限，就返回 `Err`。
    /// 否则，返回一个 RAII 守卫，它会在被丢弃时
    /// 释放这个共享访问权限。
    ///
    /// 这个函数不会阻塞（停下来等待）。
    ///
    /// 对于有竞争的读者和写者谁会先获取到锁，
    /// 这个函数不提供任何顺序上的保证。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `RwLock` 被毒化了，这个函数会返回 [`Poisoned`] 错误。
    /// 一把 `RwLock` 在写者持有
    /// 独占锁的时候发生 panic，就会被毒化。只有在本来能够获取到锁的情况下，才会返回 `Poisoned`；
    /// 获取到的锁守卫会
    /// 包含在返回的错误里。
    ///
    /// 如果这把 `RwLock` 无法被获取，这个函数会返回 [`WouldBlock`] 错误，
    /// 原因是它已经被独占锁定了。
    ///
    /// [`Poisoned`]: TryLockError::Poisoned
    /// [`WouldBlock`]: TryLockError::WouldBlock
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::RwLock;
    ///
    /// let lock = RwLock::new(1);
    ///
    /// match lock.try_read() {
    ///     Ok(n) => assert_eq!(*n, 1),
    ///     Err(_) => unreachable!(),
    /// };
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn try_read(&self) -> TryLockResult<RwLockReadGuard<'_, T>> {
        unsafe {
            if self.inner.try_read() {
                Ok(RwLockReadGuard::new(self)?)
            } else {
                Err(TryLockError::WouldBlock)
            }
        }
    }

    /// 以独占的写入权限锁定这把 `RwLock`，在此过程中阻塞（停下来等待）当前
    /// 线程，直到能够获取到这把锁。
    ///
    /// 只要其他的写者或读者
    /// 目前还在访问这把锁，这个函数就不会返回。
    ///
    /// 返回一个 RAII 守卫，它被丢弃时会放开这把 `RwLock` 的
    /// 写入权限。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `RwLock` 被毒化了，这个函数会返回一个错误。一把
    /// `RwLock` 在写者持有独占
    /// 锁的时候发生 panic，就会被毒化。获取到锁时会返回错误。获取到的
    /// 锁守卫会包含在返回的错误里。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果当前线程已经以读取或写入的模式持有了这把锁，
    /// 那么调用这个函数时可能会发生 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::RwLock;
    ///
    /// let lock = RwLock::new(1);
    ///
    /// let mut n = lock.write().unwrap();
    /// *n = 2;
    ///
    /// assert!(lock.try_read().is_err());
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn write(&self) -> LockResult<RwLockWriteGuard<'_, T>> {
        unsafe {
            self.inner.write();
            RwLockWriteGuard::new(self)
        }
    }

    /// 尝试以独占的写入权限锁定这把 `RwLock`。
    ///
    /// 如果此时无法获取这把锁，就返回 `Err`。
    /// 否则，返回一个 RAII 守卫，它会在
    /// 被丢弃时解开这把锁。
    ///
    /// 这个函数不会阻塞（停下来等待）。
    ///
    /// 对于有竞争的读者和写者谁会先获取到锁，
    /// 这个函数不提供任何顺序上的保证。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 `RwLock` 被毒化了，这个函数会返回 [`Poisoned`] 错误。
    /// 一把 `RwLock` 在写者持有
    /// 独占锁的时候发生 panic，就会被毒化。只有在本来能够获取到锁的情况下，才会返回 `Poisoned`；
    /// 获取到的锁守卫会
    /// 包含在返回的错误里。
    ///
    /// 如果这把 `RwLock` 无法被获取，这个函数会返回 [`WouldBlock`] 错误，
    /// 原因是它已经被锁定了。
    ///
    /// [`Poisoned`]: TryLockError::Poisoned
    /// [`WouldBlock`]: TryLockError::WouldBlock
    ///
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::RwLock;
    ///
    /// let lock = RwLock::new(1);
    ///
    /// let n = lock.read().unwrap();
    /// assert_eq!(*n, 1);
    ///
    /// assert!(lock.try_write().is_err());
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn try_write(&self) -> TryLockResult<RwLockWriteGuard<'_, T>> {
        unsafe {
            if self.inner.try_write() {
                Ok(RwLockWriteGuard::new(self)?)
            } else {
                Err(TryLockError::WouldBlock)
            }
        }
    }

    /// 判断这把锁是否被毒化了。
    ///
    /// 如果还有其他线程在活动，这把锁随时都可能
    /// 变成毒化状态。如果没有额外的同步，你不应该把 `false` 值当作
    /// 程序正确性的保证。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, RwLock};
    /// use std::thread;
    ///
    /// let lock = Arc::new(RwLock::new(0));
    /// let c_lock = Arc::clone(&lock);
    ///
    /// let _ = thread::spawn(move || {
    ///     let _lock = c_lock.write().unwrap();
    ///     panic!(); // the lock gets poisoned
    /// }).join();
    /// assert_eq!(lock.is_poisoned(), true);
    /// ```
    #[inline]
    #[stable(feature = "sync_poison", since = "1.2.0")]
    pub fn is_poisoned(&self) -> bool {
        self.poison.get()
    }

    /// 清除一把锁的毒化状态。
    ///
    /// 如果锁被毒化了，它会一直保持毒化状态，直到调用这个函数。这样一来，就可以
    /// 从毒化状态中恢复，并把它标记为已经恢复。例如，如果
    /// 这个值被一个已知正确的值覆盖了，那么这把锁就可以被标记为未毒化。或者，
    /// 也可以检查这个值，判断它是否处于一致的状态，如果是，
    /// 就清除毒化状态。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, RwLock};
    /// use std::thread;
    ///
    /// let lock = Arc::new(RwLock::new(0));
    /// let c_lock = Arc::clone(&lock);
    ///
    /// let _ = thread::spawn(move || {
    ///     let _lock = c_lock.write().unwrap();
    ///     panic!(); // the lock gets poisoned
    /// }).join();
    ///
    /// assert_eq!(lock.is_poisoned(), true);
    /// let guard = lock.write().unwrap_or_else(|mut e| {
    ///     **e.get_mut() = 1;
    ///     lock.clear_poison();
    ///     e.into_inner()
    /// });
    /// assert_eq!(lock.is_poisoned(), false);
    /// assert_eq!(*guard, 1);
    /// ```
    #[inline]
    #[stable(feature = "mutex_unpoison", since = "1.77.0")]
    pub fn clear_poison(&self) {
        self.poison.clear();
    }

    /// 消耗掉这把 `RwLock`，返回底层的数据。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数会返回一个包含底层数据的错误，前提是
    /// `RwLock` 被毒化。只要写者在持有独占锁的时候发生了 panic，`RwLock` 就会被毒化。
    /// 只有在本来能够获取到锁的情况下，
    /// 才会返回错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::RwLock;
    ///
    /// let lock = RwLock::new(String::new());
    /// {
    ///     let mut s = lock.write().unwrap();
    ///     *s = "modified".to_owned();
    /// }
    /// assert_eq!(lock.into_inner().unwrap(), "modified");
    /// ```
    #[stable(feature = "rwlock_into_inner", since = "1.6.0")]
    pub fn into_inner(self) -> LockResult<T>
    where
        T: Sized,
    {
        let data = self.data.into_inner();
        poison::map_result(self.poison.borrow(), |()| data)
    }

    /// 返回一个指向底层数据的可变引用。
    ///
    /// 由于这个调用是可变地借用 `RwLock`，所以实际上不需要
    /// 加锁——这个可变借用从静态上保证了不会有新的锁被获取，
    /// 只要这个引用还存在。注意，这个方法不会清除之前被丢弃的
    /// 锁（例如通过对 [`RwLockReadGuard`] 或 [`RwLockWriteGuard`] 调用 [`forget()`]）。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数会返回一个错误，其中包含一个指向底层数据的可变引用，前提是
    /// `RwLock` 被毒化了。一把 `RwLock`
    /// 只要写者在持有独占锁的时候发生了 panic，就会被毒化。
    /// 只有在本来能够获取到锁的情况下，
    /// 才会返回错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::RwLock;
    ///
    /// let mut lock = RwLock::new(0);
    /// *lock.get_mut().unwrap() = 10;
    /// assert_eq!(*lock.read().unwrap(), 10);
    /// ```
    #[stable(feature = "rwlock_get_mut", since = "1.6.0")]
    pub fn get_mut(&mut self) -> LockResult<&mut T> {
        let data = self.data.get_mut();
        poison::map_result(self.poison.borrow(), |()| data)
    }

    /// 返回一个指向底层数据的裸指针。
    ///
    /// 返回的指针总是非空且正确对齐的，但是
    /// 用户有责任确保通过它进行的任何读取和写入
    /// 得到了正确的同步以避免数据竞争，并且在这把锁
    /// 被丢弃之后不再通过它读取或写入。
    #[unstable(feature = "rwlock_data_ptr", issue = "140368")]
    pub const fn data_ptr(&self) -> *mut T {
        self.data.get()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + fmt::Debug> fmt::Debug for RwLock<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_struct("RwLock");
        match self.try_read() {
            Ok(guard) => {
                d.field("data", &&*guard);
            }
            Err(TryLockError::Poisoned(err)) => {
                d.field("data", &&**err.get_ref());
            }
            Err(TryLockError::WouldBlock) => {
                d.field("data", &format_args!("<locked>"));
            }
        }
        d.field("poisoned", &self.poison.get());
        d.finish_non_exhaustive()
    }
}

#[stable(feature = "rw_lock_default", since = "1.10.0")]
impl<T: Default> Default for RwLock<T> {
    /// 创建一个新的 `RwLock<T>`，其中的值是 T 的 `Default` 值。
    fn default() -> RwLock<T> {
        RwLock::new(Default::default())
    }
}

#[stable(feature = "rw_lock_from", since = "1.24.0")]
impl<T> From<T> for RwLock<T> {
    /// 创建一个新的 `RwLock<T>` 实例，它处于未锁定状态。
    /// 这等价于 [`RwLock::new`]。
    fn from(t: T) -> Self {
        RwLock::new(t)
    }
}

impl<'rwlock, T: ?Sized> RwLockReadGuard<'rwlock, T> {
    /// 从一个 `RwLock<T>` 创建一个 `RwLockReadGuard<T>` 的新实例。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 当且仅当同一个线程已经成功且安全地调用过
    /// `lock.inner.read()`、`lock.inner.try_read()` 或 `lock.inner.downgrade()`，
    /// 这个函数才是安全的——这些调用必须发生在实例化这个对象之前。
    unsafe fn new(lock: &'rwlock RwLock<T>) -> LockResult<RwLockReadGuard<'rwlock, T>> {
        poison::map_result(lock.poison.borrow(), |()| RwLockReadGuard {
            data: unsafe { NonNull::new_unchecked(lock.data.get()) },
            inner_lock: &lock.inner,
        })
    }

    /// 为借来的数据中的某个部分创建一个 [`MappedRwLockReadGuard`]，例如
    /// 某个枚举变体。
    ///
    /// 这把 `RwLock` 已经是为了读取而锁定的，所以这不可能失败。
    ///
    /// 这是一个关联函数，需要像下面这样使用：
    /// `RwLockReadGuard::map(...)`。如果把它做成方法，就会和
    /// `RwLockReadGuard` 里的内容上通过
    /// `Deref` 使用的同名方法产生干扰。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果闭包发生了 panic，这个守卫会被丢弃（锁被解开），而这把 RwLock 不会
    /// 被毒化。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    pub fn map<U, F>(orig: Self, f: F) -> MappedRwLockReadGuard<'rwlock, U>
    where
        F: FnOnce(&T) -> &U,
        U: ?Sized,
    {
        // SAFETY: the conditions of `RwLockReadGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        // The signature of the closure guarantees that it will not "leak" the lifetime of the
        // reference passed to it. If the closure panics, the guard will be dropped.
        let data = NonNull::from(f(unsafe { orig.data.as_ref() }));
        let orig = ManuallyDrop::new(orig);
        MappedRwLockReadGuard { data, inner_lock: orig.inner_lock }
    }

    /// 为借来的数据中的某个部分创建一个 [`MappedRwLockReadGuard`]。
    /// 原来的守卫会作为 `Err(...)` 返回，前提是闭包返回了
    /// `None`。
    ///
    /// 这把 `RwLock` 已经是为了读取而锁定的，所以这不可能失败。
    ///
    /// 这是一个关联函数，需要像下面这样使用：
    /// `RwLockReadGuard::filter_map(...)`。如果把它做成方法，就会和
    /// `RwLockReadGuard` 里的内容上通过
    /// `Deref` 使用的同名方法产生干扰。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果闭包发生了 panic，这个守卫会被丢弃（锁被解开），而这把 RwLock 不会
    /// 被毒化。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    pub fn filter_map<U, F>(orig: Self, f: F) -> Result<MappedRwLockReadGuard<'rwlock, U>, Self>
    where
        F: FnOnce(&T) -> Option<&U>,
        U: ?Sized,
    {
        // SAFETY: the conditions of `RwLockReadGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        // The signature of the closure guarantees that it will not "leak" the lifetime of the
        // reference passed to it. If the closure panics, the guard will be dropped.
        match f(unsafe { orig.data.as_ref() }) {
            Some(data) => {
                let data = NonNull::from(data);
                let orig = ManuallyDrop::new(orig);
                Ok(MappedRwLockReadGuard { data, inner_lock: orig.inner_lock })
            }
            None => Err(orig),
        }
    }
}

impl<'rwlock, T: ?Sized> RwLockWriteGuard<'rwlock, T> {
    /// 从一个 `RwLock<T>` 创建一个 `RwLockWriteGuard<T>` 的新实例。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 当且仅当同一个线程已经成功且安全地调用过
    /// `lock.inner.write()`、`lock.inner.try_write()` 或 `lock.inner.try_upgrade`，
    /// 这个函数才是安全的——这些调用必须发生在实例化这个对象之前。
    unsafe fn new(lock: &'rwlock RwLock<T>) -> LockResult<RwLockWriteGuard<'rwlock, T>> {
        poison::map_result(lock.poison.guard(), |guard| RwLockWriteGuard { lock, poison: guard })
    }

    /// 把一个为写入而锁定的 `RwLockWriteGuard` 降级成一个为读取而锁定的 [`RwLockReadGuard`]。
    ///
    /// 由于我们持有 `RwLockWriteGuard`，[`RwLock`] 必然已经是为了写入而锁定的，所以
    /// 这个方法不可能失败。
    ///
    /// 降级之后，其他的读者就可以读取受保护的数据了。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `downgrade` 会取得 `RwLockWriteGuard` 的所有权，并返回一个 [`RwLockReadGuard`]。
    ///
    /// ```
    /// use std::sync::{RwLock, RwLockWriteGuard};
    ///
    /// let rw = RwLock::new(0);
    ///
    /// let mut write_guard = rw.write().unwrap();
    /// *write_guard = 42;
    ///
    /// let read_guard = RwLockWriteGuard::downgrade(write_guard);
    /// assert_eq!(42, *read_guard);
    /// ```
    ///
    /// `downgrade` 会*原子地*把 [`RwLock`] 的状态从独占模式改成
    /// 共享模式。这意味着，另一个要写入的线程不可能插到
    /// 调用 `downgrade` 的线程和它降级之后进行的任何读取之间。
    ///
    /// ```
    /// use std::sync::{Arc, RwLock, RwLockWriteGuard};
    ///
    /// let rw = Arc::new(RwLock::new(1));
    ///
    /// // Put the lock in write mode.
    /// let mut main_write_guard = rw.write().unwrap();
    ///
    /// let rw_clone = rw.clone();
    /// let evil_handle = std::thread::spawn(move || {
    ///     // This will not return until the main thread drops the `main_read_guard`.
    ///     let mut evil_guard = rw_clone.write().unwrap();
    ///
    ///     assert_eq!(*evil_guard, 2);
    ///     *evil_guard = 3;
    /// });
    ///
    /// *main_write_guard = 2;
    ///
    /// // Atomically downgrade the write guard into a read guard.
    /// let main_read_guard = RwLockWriteGuard::downgrade(main_write_guard);
    ///
    /// // Since `downgrade` is atomic, the writer thread cannot have changed the protected data.
    /// assert_eq!(*main_read_guard, 2, "`downgrade` was not atomic");
    /// #
    /// # drop(main_read_guard);
    /// # evil_handle.join().unwrap();
    /// #
    /// # let final_check = rw.read().unwrap();
    /// # assert_eq!(*final_check, 3);
    /// ```
    #[stable(feature = "rwlock_downgrade", since = "1.92.0")]
    pub fn downgrade(s: Self) -> RwLockReadGuard<'rwlock, T> {
        let lock = s.lock;

        // We don't want to call the destructor since that calls `write_unlock`.
        forget(s);

        // SAFETY: We take ownership of a write guard, so we must already have the `RwLock` in write
        // mode, satisfying the `downgrade` contract.
        unsafe { lock.inner.downgrade() };

        // SAFETY: We have just successfully called `downgrade`, so we fulfill the safety contract.
        unsafe { RwLockReadGuard::new(lock).unwrap_or_else(PoisonError::into_inner) }
    }

    /// 为借来的数据中的某个部分创建一个 [`MappedRwLockWriteGuard`]，例如
    /// 某个枚举变体。
    ///
    /// 这把 `RwLock` 已经是为了写入而锁定的，所以这不可能失败。
    ///
    /// 这是一个关联函数，需要像下面这样使用：
    /// `RwLockWriteGuard::map(...)`。如果把它做成方法，就会和
    /// `RwLockWriteGuard` 里的内容上通过
    /// `Deref` 使用的同名方法产生干扰。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果闭包发生了 panic，这个守卫会被丢弃（锁被解开），而这把 RwLock 会被毒化。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    pub fn map<U, F>(orig: Self, f: F) -> MappedRwLockWriteGuard<'rwlock, U>
    where
        F: FnOnce(&mut T) -> &mut U,
        U: ?Sized,
    {
        // SAFETY: the conditions of `RwLockWriteGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        // The signature of the closure guarantees that it will not "leak" the lifetime of the
        // reference passed to it. If the closure panics, the guard will be dropped.
        let data = NonNull::from(f(unsafe { &mut *orig.lock.data.get() }));
        let orig = ManuallyDrop::new(orig);
        MappedRwLockWriteGuard {
            data,
            inner_lock: &orig.lock.inner,
            poison_flag: &orig.lock.poison,
            poison_guard: orig.poison.clone(),
            _variance: PhantomData,
        }
    }

    /// 为借来的数据中的某个部分创建一个 [`MappedRwLockWriteGuard`]。
    /// 原来的守卫会作为 `Err(...)` 返回，前提是闭包返回了
    /// `None`。
    ///
    /// 这把 `RwLock` 已经是为了写入而锁定的，所以这不可能失败。
    ///
    /// 这是一个关联函数，需要像下面这样使用：
    /// `RwLockWriteGuard::filter_map(...)`。如果把它做成方法，就会和
    /// `RwLockWriteGuard` 里的内容上通过
    /// `Deref` 使用的同名方法产生干扰。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果闭包发生了 panic，这个守卫会被丢弃（锁被解开），而这把 RwLock 会被毒化。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    pub fn filter_map<U, F>(orig: Self, f: F) -> Result<MappedRwLockWriteGuard<'rwlock, U>, Self>
    where
        F: FnOnce(&mut T) -> Option<&mut U>,
        U: ?Sized,
    {
        // SAFETY: the conditions of `RwLockWriteGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        // The signature of the closure guarantees that it will not "leak" the lifetime of the
        // reference passed to it. If the closure panics, the guard will be dropped.
        match f(unsafe { &mut *orig.lock.data.get() }) {
            Some(data) => {
                let data = NonNull::from(data);
                let orig = ManuallyDrop::new(orig);
                Ok(MappedRwLockWriteGuard {
                    data,
                    inner_lock: &orig.lock.inner,
                    poison_flag: &orig.lock.poison,
                    poison_guard: orig.poison.clone(),
                    _variance: PhantomData,
                })
            }
            None => Err(orig),
        }
    }
}

impl<'rwlock, T: ?Sized> MappedRwLockReadGuard<'rwlock, T> {
    /// 为借来的数据中的某个部分创建一个 [`MappedRwLockReadGuard`]，
    /// 例如某个枚举变体。
    ///
    /// 这把 `RwLock` 已经是为了读取而锁定的，所以这不可能失败。
    ///
    /// 这是一个关联函数，需要像下面这样使用：
    /// `MappedRwLockReadGuard::map(...)`。如果把它做成方法，就会和
    /// `MappedRwLockReadGuard` 里的内容上同名的
    /// 方法产生干扰，那些方法是通过 `Deref` 使用的。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果闭包发生了 panic，这个守卫会被丢弃（锁被解开），而这把 RwLock 不会
    /// 被毒化。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    pub fn map<U, F>(orig: Self, f: F) -> MappedRwLockReadGuard<'rwlock, U>
    where
        F: FnOnce(&T) -> &U,
        U: ?Sized,
    {
        // SAFETY: the conditions of `RwLockReadGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        // The signature of the closure guarantees that it will not "leak" the lifetime of the
        // reference passed to it. If the closure panics, the guard will be dropped.
        let data = NonNull::from(f(unsafe { orig.data.as_ref() }));
        let orig = ManuallyDrop::new(orig);
        MappedRwLockReadGuard { data, inner_lock: orig.inner_lock }
    }

    /// 为借来的数据中的某个部分创建一个 [`MappedRwLockReadGuard`]。
    /// 原来的守卫会作为 `Err(...)` 返回，前提是闭包返回了
    /// `None`。
    ///
    /// 这把 `RwLock` 已经是为了读取而锁定的，所以这不可能失败。
    ///
    /// 这是一个关联函数，需要像下面这样使用：
    /// `MappedRwLockReadGuard::filter_map(...)`。如果把它做成方法，就会和
    /// `MappedRwLockReadGuard` 里的内容上同名的
    /// 方法产生干扰，那些方法是通过 `Deref` 使用的。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果闭包发生了 panic，这个守卫会被丢弃（锁被解开），而这把 RwLock 不会
    /// 被毒化。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    pub fn filter_map<U, F>(orig: Self, f: F) -> Result<MappedRwLockReadGuard<'rwlock, U>, Self>
    where
        F: FnOnce(&T) -> Option<&U>,
        U: ?Sized,
    {
        // SAFETY: the conditions of `RwLockReadGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        // The signature of the closure guarantees that it will not "leak" the lifetime of the
        // reference passed to it. If the closure panics, the guard will be dropped.
        match f(unsafe { orig.data.as_ref() }) {
            Some(data) => {
                let data = NonNull::from(data);
                let orig = ManuallyDrop::new(orig);
                Ok(MappedRwLockReadGuard { data, inner_lock: orig.inner_lock })
            }
            None => Err(orig),
        }
    }
}

impl<'rwlock, T: ?Sized> MappedRwLockWriteGuard<'rwlock, T> {
    /// 为借来的数据中的某个部分创建一个 [`MappedRwLockWriteGuard`]，
    /// 例如某个枚举变体。
    ///
    /// 这把 `RwLock` 已经是为了写入而锁定的，所以这不可能失败。
    ///
    /// 这是一个关联函数，需要像下面这样使用：
    /// `MappedRwLockWriteGuard::map(...)`。如果把它做成方法，就会和
    /// `MappedRwLockWriteGuard` 里的内容上同名的
    /// 方法产生干扰，那些方法是通过 `Deref` 使用的。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果闭包发生了 panic，这个守卫会被丢弃（锁被解开），而这把 RwLock 会被毒化。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    pub fn map<U, F>(mut orig: Self, f: F) -> MappedRwLockWriteGuard<'rwlock, U>
    where
        F: FnOnce(&mut T) -> &mut U,
        U: ?Sized,
    {
        // SAFETY: the conditions of `RwLockWriteGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        // The signature of the closure guarantees that it will not "leak" the lifetime of the
        // reference passed to it. If the closure panics, the guard will be dropped.
        let data = NonNull::from(f(unsafe { orig.data.as_mut() }));
        let orig = ManuallyDrop::new(orig);
        MappedRwLockWriteGuard {
            data,
            inner_lock: orig.inner_lock,
            poison_flag: orig.poison_flag,
            poison_guard: orig.poison_guard.clone(),
            _variance: PhantomData,
        }
    }

    /// 为借来的数据中的某个部分创建一个 [`MappedRwLockWriteGuard`]。
    /// 原来的守卫会作为 `Err(...)` 返回，前提是闭包返回了
    /// `None`。
    ///
    /// 这把 `RwLock` 已经是为了写入而锁定的，所以这不可能失败。
    ///
    /// 这是一个关联函数，需要像下面这样使用：
    /// `MappedRwLockWriteGuard::filter_map(...)`。如果把它做成方法，就会和
    /// `MappedRwLockWriteGuard` 里的内容上同名的
    /// 方法产生干扰，那些方法是通过 `Deref` 使用的。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果闭包发生了 panic，这个守卫会被丢弃（锁被解开），而这把 RwLock 会被毒化。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    pub fn filter_map<U, F>(
        mut orig: Self,
        f: F,
    ) -> Result<MappedRwLockWriteGuard<'rwlock, U>, Self>
    where
        F: FnOnce(&mut T) -> Option<&mut U>,
        U: ?Sized,
    {
        // SAFETY: the conditions of `RwLockWriteGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        // The signature of the closure guarantees that it will not "leak" the lifetime of the
        // reference passed to it. If the closure panics, the guard will be dropped.
        match f(unsafe { orig.data.as_mut() }) {
            Some(data) => {
                let data = NonNull::from(data);
                let orig = ManuallyDrop::new(orig);
                Ok(MappedRwLockWriteGuard {
                    data,
                    inner_lock: orig.inner_lock,
                    poison_flag: orig.poison_flag,
                    poison_guard: orig.poison_guard.clone(),
                    _variance: PhantomData,
                })
            }
            None => Err(orig),
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> Drop for RwLockReadGuard<'_, T> {
    fn drop(&mut self) {
        // SAFETY: the conditions of `RwLockReadGuard::new` were satisfied when created.
        unsafe {
            self.inner_lock.read_unlock();
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> Drop for RwLockWriteGuard<'_, T> {
    fn drop(&mut self) {
        self.lock.poison.done(&self.poison);
        // SAFETY: the conditions of `RwLockWriteGuard::new` were satisfied when created.
        unsafe {
            self.lock.inner.write_unlock();
        }
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized> Drop for MappedRwLockReadGuard<'_, T> {
    fn drop(&mut self) {
        // SAFETY: the conditions of `RwLockReadGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        unsafe {
            self.inner_lock.read_unlock();
        }
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized> Drop for MappedRwLockWriteGuard<'_, T> {
    fn drop(&mut self) {
        self.poison_flag.done(&self.poison_guard);
        // SAFETY: the conditions of `RwLockWriteGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        unsafe {
            self.inner_lock.write_unlock();
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> Deref for RwLockReadGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: the conditions of `RwLockReadGuard::new` were satisfied when created.
        unsafe { self.data.as_ref() }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> Deref for RwLockWriteGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: the conditions of `RwLockWriteGuard::new` were satisfied when created.
        unsafe { &*self.lock.data.get() }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> DerefMut for RwLockWriteGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: the conditions of `RwLockWriteGuard::new` were satisfied when created.
        unsafe { &mut *self.lock.data.get() }
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized> Deref for MappedRwLockReadGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: the conditions of `RwLockReadGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        unsafe { self.data.as_ref() }
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized> Deref for MappedRwLockWriteGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: the conditions of `RwLockWriteGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        unsafe { self.data.as_ref() }
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized> DerefMut for MappedRwLockWriteGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: the conditions of `RwLockWriteGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        unsafe { self.data.as_mut() }
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl<T: ?Sized + fmt::Debug> fmt::Debug for RwLockReadGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

#[stable(feature = "std_guard_impls", since = "1.20.0")]
impl<T: ?Sized + fmt::Display> fmt::Display for RwLockReadGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl<T: ?Sized + fmt::Debug> fmt::Debug for RwLockWriteGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

#[stable(feature = "std_guard_impls", since = "1.20.0")]
impl<T: ?Sized + fmt::Display> fmt::Display for RwLockWriteGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized + fmt::Debug> fmt::Debug for MappedRwLockReadGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized + fmt::Display> fmt::Display for MappedRwLockReadGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized + fmt::Debug> fmt::Debug for MappedRwLockWriteGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized + fmt::Display> fmt::Display for MappedRwLockWriteGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}
