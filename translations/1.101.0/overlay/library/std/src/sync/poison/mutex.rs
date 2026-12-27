use crate::cell::UnsafeCell;
use crate::fmt;
use crate::marker::PhantomData;
use crate::mem::{self, ManuallyDrop};
use crate::ops::{Deref, DerefMut};
use crate::ptr::NonNull;
use crate::sync::{LockResult, PoisonError, TryLockError, TryLockResult, poison};
use crate::sys::sync as sys;

/// 一种互斥锁（同一时刻只允许一个线程访问），适合用来保护共享数据。
///
/// 这个互斥锁会阻塞正在等待锁可用的线程。
/// 互斥锁可以通过 [`new`] 构造函数创建。每个互斥锁都有一个类型参数，
/// 这个参数表示它所保护的数据。这些数据只能
/// 通过 [`lock`] 和 [`try_lock`] 返回的 RAII 守卫（离开作用域时自动执行清理的对象）来访问，这样就
/// 能保证只有在互斥锁已锁定时才会访问数据。
///
/// # <a id="poisoning"></a>毒化（poisoning）
///
/// 此模块中的互斥锁采用一种叫作“毒化”的机制：如果它发现持有锁的线程
/// 发生了 panic，
/// 就会把互斥锁标记为中毒。
///
/// 互斥锁一旦毒化，其他线程默认就不能访问其中的数据，因为
/// 数据可能已被破坏（某项必须一直成立的规则可能不再成立）。对于
/// 互斥锁来说，这表示 [`lock`] 和 [`try_lock`] 方法会返回一个
/// [`Result`]，用来说明互斥锁是否已毒化。大多数
/// 互斥锁的用法都会直接对这些结果调用 [`unwrap()`]，让 panic
/// 传到其他线程，避免它们看到可能已经失效的规则。
///
/// 毒化标记只供参考：[`PoisonError`] 类型提供了 [`into_inner`]
/// 方法，会返回本来在成功获取锁时会得到的守卫。
/// 这样，即使锁已经
/// 毒化，也仍然可以访问数据。
///
/// 此外，panic 检测并不完美，所以即使互斥锁没有毒化，也
/// 要小心使用，因为有些 panic 可能没有被检测到。
/// 以下列出一些可能发生这种情况的情形（并非完整列表）：
///
/// - panic 已经发生时仍获取互斥锁，例如在 [`Drop`]
///   实现或 [panic 钩子][panic hook] 中；若持锁时再次 panic，
///   互斥锁就不会毒化。注意，虽然连续发生两次 panic
///   通常会终止程序，但 [`catch_unwind`] 可以阻止这种情况。
///
/// - 在不同的 panic 状态之间获取和释放互斥锁，例如
///   在 [`Drop::drop`] 中把守卫存入 [`Cell`]，再在外部访问它，
///   或者反过来；这可能以意想不到的方式影响毒化状态。
///
/// - 外部异常目前不会触发毒化，即使没有发生
///   其他 panic 也是如此。
///
/// 虽然现实代码中很少遇到这种情况，但 `unsafe` 代码不能依赖
/// 毒化来保证安全，因为毒化行为可能取决于
/// 外部环境。下面是一个**错误**使用毒化机制的例子：
///
/// ```rust
/// use std::sync::Mutex;
///
/// struct MutexBox<T> {
///     data: Mutex<*mut T>,
/// }
///
/// impl<T> MutexBox<T> {
///     pub fn new(value: T) -> Self {
///         Self {
///             data: Mutex::new(Box::into_raw(Box::new(value))),
///         }
///     }
///
///     pub fn replace_with(&self, f: impl FnOnce(T) -> T) {
///         let ptr = self.data.lock().expect("`Mutex` should not be poisoned");
///         // While `f` is running, the data is moved out of `*ptr`. If `f`
///         // panics, `*ptr` keeps pointing at a dropped value. The intention
///         // is that this will poison the mutex, so the following calls to
///         // `replace_with` will panic without reading `*ptr`. But since
///         // poisoning is not guaranteed to occur if this is run from a panic
///         // hook, this can lead to use-after-free.
///         unsafe {
///             (*ptr).write(f((*ptr).read()));
///         }
///     }
/// }
/// ```
///
/// [`new`]: Self::new
/// [`lock`]: Self::lock
/// [`try_lock`]: Self::try_lock
/// [`unwrap()`]: Result::unwrap
/// [`PoisonError`]: super::PoisonError
/// [`into_inner`]: super::PoisonError::into_inner
/// [panic hook]: crate::panic::set_hook
/// [`catch_unwind`]: crate::panic::catch_unwind
/// [`Cell`]: crate::cell::Cell
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::sync::{Arc, Mutex};
/// use std::thread;
/// use std::sync::mpsc::channel;
///
/// const N: usize = 10;
///
/// // Spawn a few threads to increment a shared variable (non-atomically), and
/// // let the main thread know once all increments are done.
/// //
/// // Here we're using an Arc to share memory among threads, and the data inside
/// // the Arc is protected with a mutex.
/// let data = Arc::new(Mutex::new(0));
///
/// let (tx, rx) = channel();
/// for _ in 0..N {
///     let (data, tx) = (Arc::clone(&data), tx.clone());
///     thread::spawn(move || {
///         // The shared state can only be accessed once the lock is held.
///         // Our non-atomic increment is safe because we're the only thread
///         // which can access the shared state when the lock is held.
///         //
///         // We unwrap() the return value to assert that we are not expecting
///         // threads to ever fail while holding the lock.
///         let mut data = data.lock().unwrap();
///         *data += 1;
///         if *data == N {
///             tx.send(()).unwrap();
///         }
///         // the lock is unlocked here when `data` goes out of scope.
///     });
/// }
///
/// rx.recv().unwrap();
/// ```
///
/// 从已毒化的互斥锁中恢复：
///
/// ```
/// use std::sync::{Arc, Mutex};
/// use std::thread;
///
/// let lock = Arc::new(Mutex::new(0_u32));
/// let lock2 = Arc::clone(&lock);
///
/// let _ = thread::spawn(move || -> () {
///     // This thread will acquire the mutex first, unwrapping the result of
///     // `lock` because the lock has not been poisoned.
///     let _guard = lock2.lock().unwrap();
///
///     // This panic while holding the lock (`_guard` is in scope) will poison
///     // the mutex.
///     panic!();
/// }).join();
///
/// // The lock is poisoned by this point, but the returned result can be
/// // pattern matched on to return the underlying guard on both branches.
/// let mut guard = match lock.lock() {
///     Ok(guard) => guard,
///     Err(poisoned) => poisoned.into_inner(),
/// };
///
/// *guard += 1;
/// ```
///
/// 若想在当前作用域结束前提前解锁互斥锁守卫，
/// 可以创建一个内部作用域，或手动丢弃守卫。
///
/// ```
/// use std::sync::{Arc, Mutex};
/// use std::thread;
///
/// const N: usize = 3;
///
/// let data_mutex = Arc::new(Mutex::new(vec![1, 2, 3, 4]));
/// let res_mutex = Arc::new(Mutex::new(0));
///
/// let mut threads = Vec::with_capacity(N);
/// (0..N).for_each(|_| {
///     let data_mutex_clone = Arc::clone(&data_mutex);
///     let res_mutex_clone = Arc::clone(&res_mutex);
///
///     threads.push(thread::spawn(move || {
///         // Here we use a block to limit the lifetime of the lock guard.
///         let result = {
///             let mut data = data_mutex_clone.lock().unwrap();
///             // This is the result of some important and long-ish work.
///             let result = data.iter().fold(0, |acc, x| acc + x * 2);
///             data.push(result);
///             result
///             // The mutex guard gets dropped here, together with any other values
///             // created in the critical section.
///         };
///         // The guard created here is a temporary dropped at the end of the statement, i.e.
///         // the lock would not remain being held even if the thread did some additional work.
///         *res_mutex_clone.lock().unwrap() += result;
///     }));
/// });
///
/// let mut data = data_mutex.lock().unwrap();
/// // This is the result of some important and long-ish work.
/// let result = data.iter().fold(0, |acc, x| acc + x * 2);
/// data.push(result);
/// // We drop the `data` explicitly because it's not necessary anymore and the
/// // thread still has work to do. This allows other threads to start working on
/// // the data immediately, without waiting for the rest of the unrelated work
/// // to be done here.
/// //
/// // It's even more important here than in the threads because we `.join` the
/// // threads after that. If we had not dropped the mutex guard, a thread could
/// // be waiting forever for it, causing a deadlock.
/// // As in the threads, a block could have been used instead of calling the
/// // `drop` function.
/// drop(data);
/// // Here the mutex guard is not assigned to a variable and so, even if the
/// // scope does not end after this line, the mutex is still released: there is
/// // no deadlock.
/// *res_mutex.lock().unwrap() += result;
///
/// threads.into_iter().for_each(|thread| {
///     thread
///         .join()
///         .expect("Thread creation or execution should not fail")
/// });
///
/// assert_eq!(*res_mutex.lock().unwrap(), 800);
/// ```
///
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "Mutex")]
pub struct Mutex<#[rustc_assert_variance(invariant)] T: ?Sized> {
    inner: sys::Mutex,
    poison: poison::Flag,
    data: UnsafeCell<T>,
}

/// `T` 必须实现 `Send`，[`Mutex`] 才能实现 `Send`，因为可以通过
/// [`into_inner`] 从 `Mutex` 中取出归调用者所有的 `T`。
///
/// [`into_inner`]: Mutex::into_inner
#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: ?Sized + Send> Send for Mutex<T> {}

/// `T` 必须实现 `Send`，[`Mutex`] 才能实现 `Sync`。
/// 这样就能确保多个线程安全地访问受保护的数据，
/// 不会产生数据竞争或其他不安全行为。
///
/// [`Mutex<T>`] 每次只允许一个线程可变地访问 `T`。不过，有一点必不可少：
/// `T` 必须实现 `Send`，因为让未实现 `Send` 的结构体以这种方式被访问并不安全。
/// 例如， [`Rc`] 是一种非原子引用计数智能指针，
/// 它没有实现 `Send`。使用 `Rc` 时，多个副本可以指向同一块堆
/// 内存，并共享一个非原子引用计数。如果使用 `Mutex<Rc<_>>`，它
/// 只能阻止其他线程访问其中一个 `Rc` 实例，其他副本仍可能引发
/// 数据竞争。
///
/// 还要注意，`T` 不必实现 `Sync`，因为 `&T` 只会提供给
/// 一个线程使用（如果 `T` 没有实现 `Sync`）。
///
/// [`Rc`]: crate::rc::Rc
#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: ?Sized + Send> Sync for Mutex<T> {}

/// 一个互斥锁的 RAII 守卫（离开作用域时自动解锁的对象）。当此对象
/// 被丢弃（离开作用域）时，锁就会解开。
///
/// 互斥锁保护的数据可以通过此守卫来访问，用的是它的
/// [`Deref`] 和 [`DerefMut`] 实现。
///
/// 此对象由 [`lock`] 和 [`try_lock`] 方法创建，这两个方法属于
/// [`Mutex`]。
///
/// [`lock`]: Mutex::lock
/// [`try_lock`]: Mutex::try_lock
#[must_use = "if unused the Mutex will immediately unlock"]
#[must_not_suspend = "holding a MutexGuard across suspend \
                      points can cause deadlocks, delays, \
                      and cause Futures to not implement `Send`"]
#[stable(feature = "rust1", since = "1.0.0")]
#[clippy::has_significant_drop]
#[cfg_attr(not(test), rustc_diagnostic_item = "MutexGuard")]
pub struct MutexGuard<
    #[rustc_assert_variance(covariant)] 'a,
    #[rustc_assert_variance(invariant)] T: ?Sized + 'a,
> {
    lock: &'a Mutex<T>,
    poison: poison::Guard,
}

/// 为了尽可能兼容不同平台，[`MutexGuard`] 没有实现 `Send`。
///
/// 使用 POSIX 线程（通常简称 pthreads）的平台要求：
/// 互斥锁必须由获取它的同一个线程解锁。
/// 因此，[`MutexGuard`] 不能实现 `Send`，以免它被另一个
/// 线程丢弃。
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> !Send for MutexGuard<'_, T> {}

/// `T` 必须实现 `Sync`，[`MutexGuard<T>`] 才能实现 `Sync`，
/// 因为可以通过 `Deref` 从 `&MutexGuard` 得到 `&T`。
#[stable(feature = "mutexguard", since = "1.19.0")]
unsafe impl<T: ?Sized + Sync> Sync for MutexGuard<'_, T> {}

/// 这是 [`MutexGuard`] 的 RAII 守卫，由其 [`map`] 和 [`filter_map`] 方法返回；它可以指向受保护数据中的
/// 某个子字段。当此对象被丢弃（离开作用域）时，
/// 锁就会解开。
///
/// `MappedMutexGuard` 和 [`MutexGuard`] 的主要区别是，
/// 前者不能与 [`Condvar`] 一起使用，因为这样
/// 可能造成安全问题：互斥锁解开期间，另一个线程可能会修改
/// 被锁定的对象（这时 `Mutex` 是解锁状态）。
///
/// 互斥锁保护的数据可以通过此守卫来访问，用的是它的
/// [`Deref`] 和 [`DerefMut`] 实现。
///
/// [`map`]: MutexGuard::map
/// [`filter_map`]: MutexGuard::filter_map
/// [`Condvar`]: crate::sync::Condvar
#[must_use = "if unused the Mutex will immediately unlock"]
#[must_not_suspend = "holding a MappedMutexGuard across suspend \
                      points can cause deadlocks, delays, \
                      and cause Futures to not implement `Send`"]
#[unstable(feature = "mapped_lock_guards", issue = "117108")]
#[clippy::has_significant_drop]
pub struct MappedMutexGuard<
    #[rustc_assert_variance(covariant)] 'a,
    #[rustc_assert_variance(invariant)] T: ?Sized + 'a,
> {
    // NB: we use a pointer instead of `&'a mut T` to avoid `noalias` violations, because a
    // `MappedMutexGuard` argument doesn't hold uniqueness for its whole scope, only until it drops.
    // `NonNull` is covariant over `T`, so we add a `PhantomData<&'a mut T>` field
    // below for the correct variance over `T` (invariance).
    data: NonNull<T>,
    inner: &'a sys::Mutex,
    poison_flag: &'a poison::Flag,
    poison: poison::Guard,
    _variance: PhantomData<&'a mut T>,
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized> !Send for MappedMutexGuard<'_, T> {}
#[unstable(feature = "mapped_lock_guards", issue = "117108")]
unsafe impl<T: ?Sized + Sync> Sync for MappedMutexGuard<'_, T> {}

impl<T> Mutex<T> {
    /// 创建一个新的互斥锁；它处于未锁定状态，可以立即使用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Mutex;
    ///
    /// let mutex = Mutex::new(0);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_locks", since = "1.63.0")]
    #[inline]
    pub const fn new(t: T) -> Mutex<T> {
        Mutex { inner: sys::Mutex::new(), poison: poison::Flag::new(), data: UnsafeCell::new(t) }
    }

    /// 消耗此互斥锁，并返回其中的数据。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果另一个使用此互斥锁的线程持锁时发生了 panic，
    /// 此调用会返回一个错误，其中包含原来的数据，
    /// 而不是直接返回数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Mutex;
    ///
    /// let mutex = Mutex::new(0);
    /// assert_eq!(mutex.into_inner().unwrap(), 0);
    /// ```
    #[stable(feature = "mutex_into_inner", since = "1.6.0")]
    pub fn into_inner(self) -> LockResult<T> {
        let data = self.data.into_inner();
        poison::map_result(self.poison.borrow(), |()| data)
    }

    /// 通过克隆数据来返回其中的值。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果另一个使用此互斥锁的线程持锁时发生了 panic，
    /// 此调用会直接返回错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(lock_value_accessors)]
    ///
    /// use std::sync::Mutex;
    ///
    /// let mut mutex = Mutex::new(7);
    ///
    /// assert_eq!(mutex.get_cloned().unwrap(), 7);
    /// ```
    #[unstable(feature = "lock_value_accessors", issue = "133407")]
    pub fn get_cloned(&self) -> Result<T, PoisonError<()>>
    where
        T: Clone,
    {
        match self.lock() {
            Ok(guard) => Ok((*guard).clone()),
            Err(_) => Err(PoisonError::new(())),
        }
    }

    /// 设置其中保存的值。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果另一个使用此互斥锁的线程持锁时发生了 panic，
    /// 此调用会返回一个错误，其中包含传入的 `value`，而不是替换后的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(lock_value_accessors)]
    ///
    /// use std::sync::Mutex;
    ///
    /// let mut mutex = Mutex::new(7);
    ///
    /// assert_eq!(mutex.get_cloned().unwrap(), 7);
    /// mutex.set(11).unwrap();
    /// assert_eq!(mutex.get_cloned().unwrap(), 11);
    /// ```
    #[unstable(feature = "lock_value_accessors", issue = "133407")]
    #[lint::should_not_be_called_on_const_items]
    pub fn set(&self, value: T) -> Result<(), PoisonError<T>> {
        if mem::needs_drop::<T>() {
            // If the contained value has non-trivial destructor, we
            // call that destructor after the lock being released.
            self.replace(value).map(drop)
        } else {
            match self.lock() {
                Ok(mut guard) => {
                    *guard = value;

                    Ok(())
                }
                Err(_) => Err(PoisonError::new(value)),
            }
        }
    }

    /// 用 `value` 替换其中保存的值，并返回原来的值。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果另一个使用此互斥锁的线程持锁时发生了 panic，
    /// 此调用会返回一个错误，其中包含传入的 `value`，而不是替换后的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(lock_value_accessors)]
    ///
    /// use std::sync::Mutex;
    ///
    /// let mut mutex = Mutex::new(7);
    ///
    /// assert_eq!(mutex.replace(11).unwrap(), 7);
    /// assert_eq!(mutex.get_cloned().unwrap(), 11);
    /// ```
    #[unstable(feature = "lock_value_accessors", issue = "133407")]
    #[lint::should_not_be_called_on_const_items]
    pub fn replace(&self, value: T) -> LockResult<T> {
        match self.lock() {
            Ok(mut guard) => Ok(mem::replace(&mut *guard, value)),
            Err(_) => Err(PoisonError::new(value)),
        }
    }
}

impl<T: ?Sized> Mutex<T> {
    /// 获取互斥锁；当前线程会一直阻塞，直到可以获取它。
    ///
    /// 此函数会阻塞当前线程，直到互斥锁可供获取。
    /// 返回时，此线程是唯一持有该锁的线程。
    /// 函数会返回一个 RAII 守卫（离开作用域时自动解锁的对象），用于在作用域结束时解锁。
    /// 守卫离开作用域时，互斥锁就会解开。
    ///
    /// 如果当前线程再次获取自己已经持有的锁，具体行为没有规定。
    /// 不过，第二次调用此函数不会返回
    /// （例如，它可能 panic 或陷入死锁）。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果另一个使用此互斥锁的线程持锁时发生了 panic，
    /// 一旦获取互斥锁，此调用就会返回错误。获取到的
    /// 互斥锁守卫会放在返回的错误中。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 调用此函数时，如果锁已经被
    /// 当前线程持有，就可能会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Mutex};
    /// use std::thread;
    ///
    /// let mutex = Arc::new(Mutex::new(0));
    /// let c_mutex = Arc::clone(&mutex);
    ///
    /// thread::spawn(move || {
    ///     *c_mutex.lock().unwrap() = 10;
    /// }).join().expect("`thread::spawn` should not fail");
    /// assert_eq!(*mutex.lock().unwrap(), 10);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn lock(&self) -> LockResult<MutexGuard<'_, T>> {
        unsafe {
            self.inner.lock();
            MutexGuard::new(self)
        }
    }

    /// 尝试获取此锁。
    ///
    /// 如果此时无法获取锁，就返回 [`Err`]。
    /// 否则会返回 RAII 守卫。守卫
    /// 被丢弃时会解开这把锁。
    ///
    /// 这个函数不会阻塞（停下来等待）。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果这把互斥锁的其他使用者在持有它的时候发生了 panic，
    /// 那么在本来能够获取到这把互斥锁的情况下，这个调用会返回 [`Poisoned`] 错误。
    /// 获取到的锁守卫会
    /// 包含在返回的错误里。
    ///
    /// 如果因为已经锁定而无法获取这把互斥锁，
    /// 那么这个调用会返回 [`WouldBlock`] 错误。
    ///
    /// [`Poisoned`]: TryLockError::Poisoned
    /// [`WouldBlock`]: TryLockError::WouldBlock
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Mutex};
    /// use std::thread;
    ///
    /// let mutex = Arc::new(Mutex::new(0));
    /// let c_mutex = Arc::clone(&mutex);
    ///
    /// thread::spawn(move || {
    ///     let mut lock = c_mutex.try_lock();
    ///     if let Ok(ref mut mutex) = lock {
    ///         **mutex = 10;
    ///     } else {
    ///         println!("try_lock failed");
    ///     }
    /// }).join().expect("`thread::spawn` should not fail");
    /// assert_eq!(*mutex.lock().unwrap(), 10);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn try_lock(&self) -> TryLockResult<MutexGuard<'_, T>> {
        unsafe {
            if self.inner.try_lock() {
                Ok(MutexGuard::new(self)?)
            } else {
                Err(TryLockError::WouldBlock)
            }
        }
    }

    /// 判断这把互斥锁是否被毒化了。
    ///
    /// 如果还有其他线程在活动，这把互斥锁随时都可能
    /// 变成毒化状态。如果没有额外的同步，你不应该把 `false` 值当作
    /// 程序正确性的保证。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Mutex};
    /// use std::thread;
    ///
    /// let mutex = Arc::new(Mutex::new(0));
    /// let c_mutex = Arc::clone(&mutex);
    ///
    /// let _ = thread::spawn(move || {
    ///     let _lock = c_mutex.lock().unwrap();
    ///     panic!(); // the mutex gets poisoned
    /// }).join();
    /// assert_eq!(mutex.is_poisoned(), true);
    /// ```
    #[inline]
    #[stable(feature = "sync_poison", since = "1.2.0")]
    pub fn is_poisoned(&self) -> bool {
        self.poison.get()
    }

    /// 清除一把互斥锁的毒化状态。
    ///
    /// 如果互斥锁被毒化了，它会一直保持毒化状态，直到调用这个函数。这样
    /// 就可以从毒化状态中恢复，并把它标记为已经恢复。例如，如果
    /// 这个值被一个已知正确的值覆盖了，那么这把互斥锁就可以被标记为
    /// 未毒化。或者，也可以检查这个值，判断它是否处于
    /// 一致的状态，如果是，就清除毒化状态。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Mutex};
    /// use std::thread;
    ///
    /// let mutex = Arc::new(Mutex::new(0));
    /// let c_mutex = Arc::clone(&mutex);
    ///
    /// let _ = thread::spawn(move || {
    ///     let _lock = c_mutex.lock().unwrap();
    ///     panic!(); // the mutex gets poisoned
    /// }).join();
    ///
    /// assert_eq!(mutex.is_poisoned(), true);
    /// let x = mutex.lock().unwrap_or_else(|mut e| {
    ///     **e.get_mut() = 1;
    ///     mutex.clear_poison();
    ///     e.into_inner()
    /// });
    /// assert_eq!(mutex.is_poisoned(), false);
    /// assert_eq!(*x, 1);
    /// ```
    #[inline]
    #[stable(feature = "mutex_unpoison", since = "1.77.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn clear_poison(&self) {
        self.poison.clear();
    }

    /// 返回一个指向底层数据的可变引用。
    ///
    /// 由于这个调用是可变地借用 `Mutex`，所以实际上不需要
    /// 加锁——这个可变借用从静态上保证了不会有新的锁被获取，
    /// 只要这个引用还存在。注意，这个方法不会清除之前被丢弃的任何锁
    /// （例如通过对 [`MutexGuard`] 调用 [`forget()`]）。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果这把互斥锁的其他使用者在持有它的时候发生了 panic，
    /// 那么这个调用会返回一个错误，里面包含的是指向底层
    /// 数据的可变引用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Mutex;
    ///
    /// let mut mutex = Mutex::new(0);
    /// *mutex.get_mut().unwrap() = 10;
    /// assert_eq!(*mutex.lock().unwrap(), 10);
    /// ```
    ///
    /// [`forget()`]: mem::forget
    #[stable(feature = "mutex_get_mut", since = "1.6.0")]
    pub fn get_mut(&mut self) -> LockResult<&mut T> {
        let data = self.data.get_mut();
        poison::map_result(self.poison.borrow(), |()| data)
    }

    /// 返回一个指向底层数据的裸指针。
    ///
    /// 返回的指针总是非空且正确对齐的，但是
    /// 用户有责任确保通过它进行的任何读取和写入
    /// 得到了正确的同步以避免数据竞争，并且在这把互斥锁
    /// 被丢弃之后不再通过它读取或写入。
    #[unstable(feature = "mutex_data_ptr", issue = "140368")]
    pub const fn data_ptr(&self) -> *mut T {
        self.data.get()
    }
}

#[stable(feature = "mutex_from", since = "1.24.0")]
impl<T> From<T> for Mutex<T> {
    /// 创建一把新的互斥锁，它处于未锁定状态，可以直接使用。
    /// 这等价于 [`Mutex::new`]。
    fn from(t: T) -> Self {
        Mutex::new(t)
    }
}

#[stable(feature = "mutex_default", since = "1.10.0")]
impl<T: Default> Default for Mutex<T> {
    /// 创建一个新的 `Mutex<T>`，其中的值是 T 的 `Default` 值。
    fn default() -> Mutex<T> {
        Mutex::new(Default::default())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + fmt::Debug> fmt::Debug for Mutex<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_struct("Mutex");
        match self.try_lock() {
            Ok(guard) => {
                d.field("data", &&*guard);
            }
            Err(TryLockError::Poisoned(err)) => {
                d.field("data", &&**err.get_ref());
            }
            Err(TryLockError::WouldBlock) => {
                d.field("data", &"<locked>");
            }
        }
        d.field("poisoned", &self.poison.get());
        d.finish_non_exhaustive()
    }
}

impl<'mutex, T: ?Sized> MutexGuard<'mutex, T> {
    unsafe fn new(lock: &'mutex Mutex<T>) -> LockResult<MutexGuard<'mutex, T>> {
        poison::map_result(lock.poison.guard(), |guard| MutexGuard { lock, poison: guard })
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> Deref for MutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        unsafe { &*self.lock.data.get() }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.lock.data.get() }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized> Drop for MutexGuard<'_, T> {
    #[inline]
    fn drop(&mut self) {
        unsafe {
            self.lock.poison.done(&self.poison);
            self.lock.inner.unlock();
        }
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl<T: ?Sized + fmt::Debug> fmt::Debug for MutexGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

#[stable(feature = "std_guard_impls", since = "1.20.0")]
impl<T: ?Sized + fmt::Display> fmt::Display for MutexGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

/// 供 [`nonpoison::condvar`](super::condvar) 使用。
pub(super) fn guard_lock<'a, T: ?Sized>(guard: &MutexGuard<'a, T>) -> &'a sys::Mutex {
    &guard.lock.inner
}

/// 供 [`nonpoison::condvar`](super::condvar) 使用。
pub(super) fn guard_poison<'a, T: ?Sized>(guard: &MutexGuard<'a, T>) -> &'a poison::Flag {
    &guard.lock.poison
}

impl<'a, T: ?Sized> MutexGuard<'a, T> {
    /// 为借来的数据中的某个部分创建一个 [`MappedMutexGuard`]，例如
    /// 某个枚举变体。
    ///
    /// 这把 `Mutex` 已经锁定了，所以这不可能失败。
    ///
    /// 这是一个关联函数，需要像下面这样使用：
    /// `MutexGuard::map(...)`。如果把它做成方法，就会和
    /// `MutexGuard` 里的内容上通过 `Deref` 使用的同名方法产生干扰。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    pub fn map<U, F>(orig: Self, f: F) -> MappedMutexGuard<'a, U>
    where
        F: FnOnce(&mut T) -> &mut U,
        U: ?Sized,
    {
        // SAFETY: the conditions of `MutexGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        // The signature of the closure guarantees that it will not "leak" the lifetime of the reference
        // passed to it. If the closure panics, the guard will be dropped.
        let data = NonNull::from(f(unsafe { &mut *orig.lock.data.get() }));
        let orig = ManuallyDrop::new(orig);
        MappedMutexGuard {
            data,
            inner: &orig.lock.inner,
            poison_flag: &orig.lock.poison,
            poison: orig.poison.clone(),
            _variance: PhantomData,
        }
    }

    /// 为借来的数据中的某个部分创建一个 [`MappedMutexGuard`]。
    /// 原来的守卫会作为 `Err(...)` 返回，前提是闭包返回了
    /// `None`。
    ///
    /// 这把 `Mutex` 已经锁定了，所以这不可能失败。
    ///
    /// 这是一个关联函数，需要像下面这样使用：
    /// `MutexGuard::filter_map(...)`。如果把它做成方法，就会和
    /// `MutexGuard` 里的内容上通过 `Deref` 使用的同名方法产生干扰。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    pub fn filter_map<U, F>(orig: Self, f: F) -> Result<MappedMutexGuard<'a, U>, Self>
    where
        F: FnOnce(&mut T) -> Option<&mut U>,
        U: ?Sized,
    {
        // SAFETY: the conditions of `MutexGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        // The signature of the closure guarantees that it will not "leak" the lifetime of the reference
        // passed to it. If the closure panics, the guard will be dropped.
        match f(unsafe { &mut *orig.lock.data.get() }) {
            Some(data) => {
                let data = NonNull::from(data);
                let orig = ManuallyDrop::new(orig);
                Ok(MappedMutexGuard {
                    data,
                    inner: &orig.lock.inner,
                    poison_flag: &orig.lock.poison,
                    poison: orig.poison.clone(),
                    _variance: PhantomData,
                })
            }
            None => Err(orig),
        }
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized> Deref for MappedMutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        unsafe { self.data.as_ref() }
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized> DerefMut for MappedMutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { self.data.as_mut() }
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized> Drop for MappedMutexGuard<'_, T> {
    #[inline]
    fn drop(&mut self) {
        unsafe {
            self.poison_flag.done(&self.poison);
            self.inner.unlock();
        }
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized + fmt::Debug> fmt::Debug for MappedMutexGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
impl<T: ?Sized + fmt::Display> fmt::Display for MappedMutexGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

impl<'a, T: ?Sized> MappedMutexGuard<'a, T> {
    /// 为借来的数据中的某个部分创建一个 [`MappedMutexGuard`]，例如
    /// 某个枚举变体。
    ///
    /// 这把 `Mutex` 已经锁定了，所以这不可能失败。
    ///
    /// 这是一个关联函数，需要像下面这样使用：
    /// `MappedMutexGuard::map(...)`。如果把它做成方法，就会和
    /// `MutexGuard` 里的内容上通过 `Deref` 使用的同名方法产生干扰。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    pub fn map<U, F>(mut orig: Self, f: F) -> MappedMutexGuard<'a, U>
    where
        F: FnOnce(&mut T) -> &mut U,
        U: ?Sized,
    {
        // SAFETY: the conditions of `MutexGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        // The signature of the closure guarantees that it will not "leak" the lifetime of the reference
        // passed to it. If the closure panics, the guard will be dropped.
        let data = NonNull::from(f(unsafe { orig.data.as_mut() }));
        let orig = ManuallyDrop::new(orig);
        MappedMutexGuard {
            data,
            inner: orig.inner,
            poison_flag: orig.poison_flag,
            poison: orig.poison.clone(),
            _variance: PhantomData,
        }
    }

    /// 为借来的数据中的某个部分创建一个 [`MappedMutexGuard`]。
    /// 原来的守卫会作为 `Err(...)` 返回，前提是闭包返回了
    /// `None`。
    ///
    /// 这把 `Mutex` 已经锁定了，所以这不可能失败。
    ///
    /// 这是一个关联函数，需要像下面这样使用：
    /// `MappedMutexGuard::filter_map(...)`。如果把它做成方法，就会和
    /// `MutexGuard` 里的内容上通过 `Deref` 使用的同名方法产生干扰。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    pub fn filter_map<U, F>(mut orig: Self, f: F) -> Result<MappedMutexGuard<'a, U>, Self>
    where
        F: FnOnce(&mut T) -> Option<&mut U>,
        U: ?Sized,
    {
        // SAFETY: the conditions of `MutexGuard::new` were satisfied when the original guard
        // was created, and have been upheld throughout `map` and/or `filter_map`.
        // The signature of the closure guarantees that it will not "leak" the lifetime of the reference
        // passed to it. If the closure panics, the guard will be dropped.
        match f(unsafe { orig.data.as_mut() }) {
            Some(data) => {
                let data = NonNull::from(data);
                let orig = ManuallyDrop::new(orig);
                Ok(MappedMutexGuard {
                    data,
                    inner: orig.inner,
                    poison_flag: orig.poison_flag,
                    poison: orig.poison.clone(),
                    _variance: PhantomData,
                })
            }
            None => Err(orig),
        }
    }
}
