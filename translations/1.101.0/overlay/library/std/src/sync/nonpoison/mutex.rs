use crate::cell::UnsafeCell;
use crate::fmt;
use crate::marker::PhantomData;
use crate::mem::{self, ManuallyDrop};
use crate::ops::{Deref, DerefMut};
use crate::ptr::NonNull;
use crate::sync::nonpoison::{TryLockResult, WouldBlock};
use crate::sys::sync as sys;

/// 一种互斥原语，用来保护共享数据，它不记录
/// 锁毒化。
///
/// 关于互斥锁的更多信息，请参阅这个类型的毒化变体的文档，
/// 这个锁，请参阅 [`poison::Mutex`]。
///
/// [`poison::Mutex`]: crate::sync::poison::Mutex
///
/// # <a id="examples"></a>示例
///
/// 注意，这个 `Mutex` **不会**通过中毒来传播
/// 持有锁时 panic 的线程的信息。如果你需要这个功能，请参阅 [`poison::Mutex`]。
///
/// ```
/// #![feature(nonpoison_mutex)]
///
/// use std::thread;
/// use std::sync::{Arc, nonpoison::Mutex};
///
/// let mutex = Arc::new(Mutex::new(0u32));
/// let mut handles = Vec::new();
///
/// for n in 0..10 {
///     let m = Arc::clone(&mutex);
///     let handle = thread::spawn(move || {
///         let mut guard = m.lock();
///         *guard += 1;
///         panic!("panic from thread {n} {guard}")
///     });
///     handles.push(handle);
/// }
///
/// for h in handles {
///     let _ = h.join();
/// }
///
/// println!("Finished, locked {} times", mutex.lock());
/// ```
#[unstable(feature = "nonpoison_mutex", issue = "134645")]
#[cfg_attr(not(test), rustc_diagnostic_item = "NonPoisonMutex")]
pub struct Mutex<#[rustc_assert_variance(invariant)] T: ?Sized> {
    inner: sys::Mutex,
    data: UnsafeCell<T>,
}

/// `T` 必须是 `Send`，[`Mutex`] 才能是 `Send`，因为
/// 可以通过 [`into_inner`] 从 `Mutex` 中取出拥有的 `T`。
///
/// [`into_inner`]: Mutex::into_inner
#[unstable(feature = "nonpoison_mutex", issue = "134645")]
unsafe impl<T: ?Sized + Send> Send for Mutex<T> {}

/// `T` 必须是 `Send`，[`Mutex`] 才能是 `Sync`。
/// 这确保了受保护的数据可以安全地从多个线程
/// 访问，而不会导致数据竞争或其他不安全的行为。
///
/// [`Mutex<T>`] 一次只向一个线程提供对 `T` 的可变访问。不过，
/// `T` 必须是 `Send`，因为以这种方式访问非 `Send` 的结构
/// 是不安全的。例如，考虑 [`Rc`]，它是一个非原子的引用计数智能指针，
/// 它不是 `Send`。用 `Rc`，我们可以有多个副本
/// 指向同一个堆分配，引用计数是非原子的。如果我们用 `Mutex<Rc<_>>`，
/// 它只能保护 `Rc` 的一个实例不被共享访问，让其他副本容易受到
/// 潜在的数据竞争的影响。
///
/// 还要注意，`T` 不必是 `Sync`，因为 `&T` 一次只会提供给
/// 一个线程，如果 `T` 不是 `Sync` 的话。
///
/// [`Rc`]: crate::rc::Rc
#[unstable(feature = "nonpoison_mutex", issue = "134645")]
unsafe impl<T: ?Sized + Send> Sync for Mutex<T> {}

/// 一个对互斥锁的“作用域锁”的 RAII 实现。当这个结构被
/// drop（离开作用域）时，锁就会被解锁。
///
/// 受互斥锁保护的数据可以通过这个守卫的
/// [`Deref`] 和 [`DerefMut`] 实现来访问。
///
/// 这个结构是由 [`lock`] 和 [`try_lock`] 方法创建的，这些方法在
/// [`Mutex`] 上。
///
/// [`lock`]: Mutex::lock
/// [`try_lock`]: Mutex::try_lock
#[must_use = "if unused the Mutex will immediately unlock"]
#[must_not_suspend = "holding a MutexGuard across suspend \
                      points can cause deadlocks, delays, \
                      and cause Futures to not implement `Send`"]
#[unstable(feature = "nonpoison_mutex", issue = "134645")]
#[clippy::has_significant_drop]
#[cfg_attr(not(test), rustc_diagnostic_item = "NonPoisonMutexGuard")]
pub struct MutexGuard<
    #[rustc_assert_variance(covariant)] 'a,
    #[rustc_assert_variance(invariant)] T: ?Sized + 'a,
> {
    lock: &'a Mutex<T>,
}

/// 为了最大化平台可移植性，[`MutexGuard`] 不是 `Send`。
///
/// 在使用 POSIX 线程（通常称为 pthreads）的平台上，有一条要求：
/// 互斥锁必须在获取它的同一个线程上释放。
/// 因此，[`MutexGuard`] 不能实现 `Send`，以防止它在
/// 另一个线程上被 drop。
#[unstable(feature = "nonpoison_mutex", issue = "134645")]
impl<T: ?Sized> !Send for MutexGuard<'_, T> {}

/// `T` 必须是 `Sync`，[`MutexGuard<T>`] 才能是 `Sync`，
/// 因为可以从 `&MutexGuard` 得到一个 `&T`（通过 `Deref`）。
#[unstable(feature = "nonpoison_mutex", issue = "134645")]
unsafe impl<T: ?Sized + Sync> Sync for MutexGuard<'_, T> {}

/// 一个由 `MutexGuard::map` 返回的 RAII 互斥锁守卫，它可以
/// 指向受保护数据的一个子字段。当这个结构被 drop（离开
/// 作用域）时，锁就会被解锁。
///
/// `MappedMutexGuard` 和 [`MutexGuard`] 的主要区别在于，
/// 前者不能和 [`Condvar`] 一起使用，因为如果
/// 在 `Mutex` 被解锁时，被锁住的对象被另一个线程修改了，这可能引入健全性问题。
///
/// 受互斥锁保护的数据可以通过这个守卫的
/// [`Deref`] 和 [`DerefMut`] 实现来访问。
///
/// 这个结构是由 [`map`] 和 [`filter_map`] 方法创建的，这些方法在
/// [`MutexGuard`] 上。
///
/// [`map`]: MutexGuard::map
/// [`filter_map`]: MutexGuard::filter_map
/// [`Condvar`]: crate::sync::nonpoison::Condvar
#[must_use = "if unused the Mutex will immediately unlock"]
#[must_not_suspend = "holding a MappedMutexGuard across suspend \
                      points can cause deadlocks, delays, \
                      and cause Futures to not implement `Send`"]
#[unstable(feature = "mapped_lock_guards", issue = "117108")]
// #[unstable(feature = "nonpoison_mutex", issue = "134645")]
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
    _variance: PhantomData<&'a mut T>,
}

#[unstable(feature = "mapped_lock_guards", issue = "117108")]
// #[unstable(feature = "nonpoison_mutex", issue = "134645")]
impl<T: ?Sized> !Send for MappedMutexGuard<'_, T> {}
#[unstable(feature = "mapped_lock_guards", issue = "117108")]
// #[unstable(feature = "nonpoison_mutex", issue = "134645")]
unsafe impl<T: ?Sized + Sync> Sync for MappedMutexGuard<'_, T> {}

impl<T> Mutex<T> {
    /// 创建一个新的处于未锁定状态的互斥锁，可以直接使用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(nonpoison_mutex)]
    ///
    /// use std::sync::nonpoison::Mutex;
    ///
    /// let mutex = Mutex::new(0);
    /// ```
    #[unstable(feature = "nonpoison_mutex", issue = "134645")]
    #[inline]
    pub const fn new(t: T) -> Mutex<T> {
        Mutex { inner: sys::Mutex::new(), data: UnsafeCell::new(t) }
    }

    /// 消耗这个互斥锁，返回底层的数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(nonpoison_mutex)]
    ///
    /// use std::sync::nonpoison::Mutex;
    ///
    /// let mutex = Mutex::new(0);
    /// assert_eq!(mutex.into_inner(), 0);
    /// ```
    #[unstable(feature = "nonpoison_mutex", issue = "134645")]
    pub fn into_inner(self) -> T {
        self.data.into_inner()
    }

    /// 通过克隆返回包含的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(nonpoison_mutex)]
    /// #![feature(lock_value_accessors)]
    ///
    /// use std::sync::nonpoison::Mutex;
    ///
    /// let mut mutex = Mutex::new(7);
    ///
    /// assert_eq!(mutex.get_cloned(), 7);
    /// ```
    #[unstable(feature = "lock_value_accessors", issue = "133407")]
    // #[unstable(feature = "nonpoison_mutex", issue = "134645")]
    pub fn get_cloned(&self) -> T
    where
        T: Clone,
    {
        self.lock().clone()
    }

    /// 设置包含的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(nonpoison_mutex)]
    /// #![feature(lock_value_accessors)]
    ///
    /// use std::sync::nonpoison::Mutex;
    ///
    /// let mut mutex = Mutex::new(7);
    ///
    /// assert_eq!(mutex.get_cloned(), 7);
    /// mutex.set(11);
    /// assert_eq!(mutex.get_cloned(), 11);
    /// ```
    #[unstable(feature = "lock_value_accessors", issue = "133407")]
    // #[unstable(feature = "nonpoison_mutex", issue = "134645")]
    pub fn set(&self, value: T) {
        if mem::needs_drop::<T>() {
            // If the contained value has a non-trivial destructor, we
            // call that destructor after the lock has been released.
            drop(self.replace(value))
        } else {
            *self.lock() = value;
        }
    }

    /// 用 `value` 替换包含的值，并返回原来包含的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(nonpoison_mutex)]
    /// #![feature(lock_value_accessors)]
    ///
    /// use std::sync::nonpoison::Mutex;
    ///
    /// let mut mutex = Mutex::new(7);
    ///
    /// assert_eq!(mutex.replace(11), 7);
    /// assert_eq!(mutex.get_cloned(), 11);
    /// ```
    #[unstable(feature = "lock_value_accessors", issue = "133407")]
    // #[unstable(feature = "nonpoison_mutex", issue = "134645")]
    pub fn replace(&self, value: T) -> T {
        let mut guard = self.lock();
        mem::replace(&mut *guard, value)
    }
}

impl<T: ?Sized> Mutex<T> {
    /// 获取一个互斥锁，阻塞当前线程，直到它能够获取为止。
    ///
    /// 这个函数会阻塞本地线程，直到它可以获取
    /// 这个互斥锁。返回时，这个线程是唯一持有这把锁的线程
    /// 持有这把锁。会返回一个 RAII 守卫，允许在作用域内解锁。当
    /// 守卫离开作用域时，互斥锁就会被解锁。
    ///
    /// 在已经持有
    /// 这把锁的线程里给互斥锁加锁的确切行为是未指定的。不过，这个函数在
    /// 第二次调用时不会返回（例如，它可能 panic 或者死锁）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果调用时这把锁已经被
    /// 当前线程持有，这个函数可能会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(nonpoison_mutex)]
    ///
    /// use std::sync::{Arc, nonpoison::Mutex};
    /// use std::thread;
    ///
    /// let mutex = Arc::new(Mutex::new(0));
    /// let c_mutex = Arc::clone(&mutex);
    ///
    /// thread::spawn(move || {
    ///     *c_mutex.lock() = 10;
    /// }).join().expect("`thread::spawn` should not fail");
    /// assert_eq!(*mutex.lock(), 10);
    /// ```
    #[unstable(feature = "nonpoison_mutex", issue = "134645")]
    pub fn lock(&self) -> MutexGuard<'_, T> {
        unsafe {
            self.inner.lock();
            MutexGuard::new(self)
        }
    }

    /// 尝试获取这把锁。
    ///
    /// 这个函数不会阻塞。如果此刻无法获取这把锁，就
    /// 返回 [`WouldBlock`]。否则，返回一个 RAII 守卫。
    ///
    /// 守卫被 drop 时，锁就会被解锁。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果因为互斥锁已经被锁住而无法获取它，这次调用会返回
    /// [`WouldBlock`] 错误。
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
    #[unstable(feature = "nonpoison_mutex", issue = "134645")]
    pub fn try_lock(&self) -> TryLockResult<MutexGuard<'_, T>> {
        unsafe { if self.inner.try_lock() { Ok(MutexGuard::new(self)) } else { Err(WouldBlock) } }
    }

    /// 返回一个指向底层数据的可变引用。
    ///
    /// 由于这个调用是可变地借用 `Mutex`，不需要
    /// 真正加锁——可变借用静态地保证了不存在任何锁。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(nonpoison_mutex)]
    ///
    /// use std::sync::nonpoison::Mutex;
    ///
    /// let mut mutex = Mutex::new(0);
    /// *mutex.get_mut() = 10;
    /// assert_eq!(*mutex.lock(), 10);
    /// ```
    #[unstable(feature = "nonpoison_mutex", issue = "134645")]
    pub fn get_mut(&mut self) -> &mut T {
        self.data.get_mut()
    }

    /// 返回一个指向底层数据的裸指针。
    ///
    /// 返回的指针总是非空且正确对齐的，但
    /// 用户有责任确保通过它进行的任何读写
    /// 都得到了正确的同步，以避免数据竞争，并且在互斥锁被 drop 之后
    /// 不再通过它读写。
    #[unstable(feature = "mutex_data_ptr", issue = "140368")]
    // #[unstable(feature = "nonpoison_mutex", issue = "134645")]
    pub const fn data_ptr(&self) -> *mut T {
        self.data.get()
    }

    /// 获取互斥锁，并通过把一个可变引用传给
    /// 给定的闭包来提供对底层数据的可变访问。
    ///
    /// 这个方法获取锁，用一个指向
    /// 数据的可变引用调用给定的闭包，并返回闭包的结果。
    /// 闭包完成之后锁就会被释放，即使它 panic 了。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(lock_value_accessors, nonpoison_mutex)]
    ///
    /// use std::sync::nonpoison::Mutex;
    ///
    /// let mutex = Mutex::new(2);
    ///
    /// let result = mutex.with_mut(|data| {
    ///     *data += 3;
    ///
    ///     *data + 5
    /// });
    ///
    /// assert_eq!(*mutex.lock(), 5);
    /// assert_eq!(result, 10);
    /// ```
    #[unstable(feature = "lock_value_accessors", issue = "133407")]
    // #[unstable(feature = "nonpoison_mutex", issue = "134645")]
    pub fn with_mut<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&mut T) -> R,
    {
        f(&mut self.lock())
    }
}

#[unstable(feature = "nonpoison_mutex", issue = "134645")]
impl<T> From<T> for Mutex<T> {
    /// 创建一个新的处于未锁定状态的互斥锁，可以直接使用。
    /// 这和 [`Mutex::new`] 等价。
    fn from(t: T) -> Self {
        Mutex::new(t)
    }
}

#[unstable(feature = "nonpoison_mutex", issue = "134645")]
impl<T: Default> Default for Mutex<T> {
    /// 用 T 的 `Default` 值创建一个 `Mutex<T>`。
    fn default() -> Mutex<T> {
        Mutex::new(Default::default())
    }
}

#[unstable(feature = "nonpoison_mutex", issue = "134645")]
impl<T: ?Sized + fmt::Debug> fmt::Debug for Mutex<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_struct("Mutex");
        match self.try_lock() {
            Ok(guard) => {
                d.field("data", &&*guard);
            }
            Err(WouldBlock) => {
                d.field("data", &"<locked>");
            }
        }
        d.finish_non_exhaustive()
    }
}

impl<'mutex, T: ?Sized> MutexGuard<'mutex, T> {
    unsafe fn new(lock: &'mutex Mutex<T>) -> MutexGuard<'mutex, T> {
        MutexGuard { lock }
    }
}

#[unstable(feature = "nonpoison_mutex", issue = "134645")]
impl<T: ?Sized> Deref for MutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        unsafe { &*self.lock.data.get() }
    }
}

#[unstable(feature = "nonpoison_mutex", issue = "134645")]
impl<T: ?Sized> DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.lock.data.get() }
    }
}

#[unstable(feature = "nonpoison_mutex", issue = "134645")]
impl<T: ?Sized> Drop for MutexGuard<'_, T> {
    #[inline]
    fn drop(&mut self) {
        unsafe {
            self.lock.inner.unlock();
        }
    }
}

#[unstable(feature = "nonpoison_mutex", issue = "134645")]
impl<T: ?Sized + fmt::Debug> fmt::Debug for MutexGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

#[unstable(feature = "nonpoison_mutex", issue = "134645")]
impl<T: ?Sized + fmt::Display> fmt::Display for MutexGuard<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

/// 供 [`nonpoison::condvar`](super::condvar) 使用。
pub(super) fn guard_lock<'a, T: ?Sized>(guard: &MutexGuard<'a, T>) -> &'a sys::Mutex {
    &guard.lock.inner
}

impl<'a, T: ?Sized> MutexGuard<'a, T> {
    /// 为借用的数据的一个组成部分创建一个 [`MappedMutexGuard`]，例如
    /// 一个枚举变体。
    ///
    /// `Mutex` 已经被锁住了，所以这不会失败。
    ///
    /// 这是一个关联函数，需要以
    /// `MutexGuard::map(...)` 的形式使用。如果它是一个方法，就会和
    /// 通过 `Deref` 使用的 `MutexGuard` 里内容上的同名方法冲突。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    // #[unstable(feature = "nonpoison_mutex", issue = "134645")]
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
        MappedMutexGuard { data, inner: &orig.lock.inner, _variance: PhantomData }
    }

    /// 为借用的数据的一个组成部分创建一个 [`MappedMutexGuard`]。原来的
    /// 守卫会作为一个 `Err(...)` 被返回，如果闭包返回
    /// `None`。
    ///
    /// `Mutex` 已经被锁住了，所以这不会失败。
    ///
    /// 这是一个关联函数，需要以
    /// `MutexGuard::filter_map(...)` 的形式使用。如果它是一个方法，就会和
    /// 通过 `Deref` 使用的 `MutexGuard` 里内容上的同名方法冲突。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    // #[unstable(feature = "nonpoison_mutex", issue = "134645")]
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
                Ok(MappedMutexGuard { data, inner: &orig.lock.inner, _variance: PhantomData })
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
    /// 为借用的数据的一个组成部分创建一个 [`MappedMutexGuard`]，例如
    /// 一个枚举变体。
    ///
    /// `Mutex` 已经被锁住了，所以这不会失败。
    ///
    /// 这是一个关联函数，需要以
    /// `MappedMutexGuard::map(...)` 的形式使用。如果它是一个方法，就会和
    /// 通过 `Deref` 使用的 `MutexGuard` 里内容上的同名方法冲突。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    // #[unstable(feature = "nonpoison_mutex", issue = "134645")]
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
        MappedMutexGuard { data, inner: orig.inner, _variance: PhantomData }
    }

    /// 为借用的数据的一个组成部分创建一个 [`MappedMutexGuard`]。原来的
    /// 守卫会作为一个 `Err(...)` 被返回，如果闭包返回
    /// `None`。
    ///
    /// `Mutex` 已经被锁住了，所以这不会失败。
    ///
    /// 这是一个关联函数，需要以
    /// `MappedMutexGuard::filter_map(...)` 的形式使用。如果它是一个方法，就会和
    /// 通过 `Deref` 使用的 `MutexGuard` 里内容上的同名方法冲突。
    #[unstable(feature = "mapped_lock_guards", issue = "117108")]
    // #[unstable(feature = "nonpoison_mutex", issue = "134645")]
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
                Ok(MappedMutexGuard { data, inner: orig.inner, _variance: PhantomData })
            }
            None => Err(orig),
        }
    }
}
