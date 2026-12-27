use crate::fmt;
use crate::sync::WaitTimeoutResult;
use crate::sync::poison::{self, LockResult, MutexGuard, PoisonError, mutex};
use crate::sys::sync as sys;
use crate::time::{Duration, Instant};

/// 条件变量
///
/// 条件变量代表这样一种能力：阻塞（停下来等待）一个线程，让它在
/// 等待某个事件发生时不消耗 CPU 时间。条件
/// 变量通常和一个布尔谓词（也就是一个条件）
/// 以及一把互斥锁关联在一起。在
/// 断定一个线程必须阻塞之前，总是在互斥锁内部验证这个谓词。
///
/// 这个模块里的函数会阻塞（停下来等待）当前执行的**线程**。
/// 注意，试图在同一个条件变量上使用多把互斥锁，
/// 可能会导致运行时 panic。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::sync::{Arc, Mutex, Condvar};
/// use std::thread;
///
/// let pair = Arc::new((Mutex::new(false), Condvar::new()));
/// let pair2 = Arc::clone(&pair);
///
/// // Inside of our lock, spawn a new thread, and then wait for it to start.
/// thread::spawn(move || {
///     let (lock, cvar) = &*pair2;
///     let mut started = lock.lock().unwrap();
///     *started = true;
///     // We notify the condvar that the value has changed.
///     cvar.notify_one();
/// });
///
/// // Wait for the thread to start up.
/// let (lock, cvar) = &*pair;
/// let mut started = lock.lock().unwrap();
/// while !*started {
///     started = cvar.wait(started).unwrap();
/// }
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
pub struct Condvar {
    inner: sys::Condvar,
}

impl Condvar {
    /// 创建一个新的条件变量，可以让线程在它上面等待，
    /// 也可以用它来通知等待的线程。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Condvar;
    ///
    /// let condvar = Condvar::new();
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_locks", since = "1.63.0")]
    #[must_use]
    #[inline]
    pub const fn new() -> Condvar {
        Condvar { inner: sys::Condvar::new() }
    }

    /// 阻塞（停下来等待）当前线程，直到这个条件变量
    /// 收到一个通知。
    ///
    /// 这个函数会原子地解开指定的互斥锁（由
    /// `guard` 代表），然后阻塞（停下来等待）当前线程。这意味着，
    /// 在逻辑上发生于互斥锁解开之后的任何 [`notify_one`] 或 [`notify_all`] 调用，
    /// 都有可能唤醒这个线程。当这个
    /// 函数调用返回时，指定的锁已经被重新获取了。
    ///
    /// 注意，此函数可能发生虚假唤醒（没有通知也醒来）。条件
    /// 变量通常都对应一个布尔判断条件，而且
    /// 每次此函数返回时，都必须重新检查这个条件，以
    /// 防止虚假唤醒。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果等待时使用的互斥锁（一次只允许一个线程进入的锁）在
    /// 被此线程重新获取时已经毒化（持锁线程发生过 panic），此函数会返回错误。更多信息，
    /// 请参阅 [`Mutex`] 类型中的[毒化说明][poisoning]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果此函数被用于不止一个互斥锁，它可能会 [`panic!`]。这里说的是
    /// 随着时间推移先后使用的情况。
    ///
    /// [`notify_one`]: Self::notify_one
    /// [`notify_all`]: Self::notify_all
    /// [poisoning]: super::Mutex#poisoning
    /// [`Mutex`]: super::Mutex
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Mutex, Condvar};
    /// use std::thread;
    ///
    /// let pair = Arc::new((Mutex::new(false), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///     let mut started = lock.lock().unwrap();
    ///     *started = true;
    ///     // We notify the condvar that the value has changed.
    ///     cvar.notify_one();
    /// });
    ///
    /// // Wait for the thread to start up.
    /// let (lock, cvar) = &*pair;
    /// let mut started = lock.lock().unwrap();
    /// // As long as the value inside the `Mutex<bool>` is `false`, we wait.
    /// while !*started {
    ///     started = cvar.wait(started).unwrap();
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn wait<'a, T>(&self, guard: MutexGuard<'a, T>) -> LockResult<MutexGuard<'a, T>> {
        let poisoned = unsafe {
            let lock = mutex::guard_lock(&guard);
            self.inner.wait(lock);
            mutex::guard_poison(&guard).get()
        };
        if poisoned { Err(PoisonError::new(guard)) } else { Ok(guard) }
    }

    /// 阻塞当前线程，直到给定条件变为 false。
    ///
    /// 会立即检查 `condition`；如果条件不满足（返回 `true`），此函数
    /// 就会等待 [`wait`] 的下一次通知，然后再次检查。如此重复，
    /// 直到 `condition` 返回 `false`，此函数才会返回。
    ///
    /// 此函数会原子地解锁指定的互斥锁（该锁由
    /// `guard` 表示），并阻塞当前线程。这意味着，在
    /// 互斥锁解锁后才发生的 [`notify_one`] 或 [`notify_all`] 调用，
    /// 都可能唤醒此线程。此
    /// 函数返回时，指定的锁会重新获取。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果等待时使用的互斥锁在
    /// 被此线程重新获取时已经毒化，此函数会返回错误。更多信息，
    /// 请参阅 [`Mutex`] 类型中的[毒化说明][poisoning]。
    ///
    /// [`wait`]: Self::wait
    /// [`notify_one`]: Self::notify_one
    /// [`notify_all`]: Self::notify_all
    /// [poisoning]: super::Mutex#poisoning
    /// [`Mutex`]: super::Mutex
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Mutex, Condvar};
    /// use std::thread;
    ///
    /// let pair = Arc::new((Mutex::new(true), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///     let mut pending = lock.lock().unwrap();
    ///     *pending = false;
    ///     // We notify the condvar that the value has changed.
    ///     cvar.notify_one();
    /// });
    ///
    /// // Wait for the thread to start up.
    /// let (lock, cvar) = &*pair;
    /// // As long as the value inside the `Mutex<bool>` is `true`, we wait.
    /// let _guard = cvar.wait_while(lock.lock().unwrap(), |pending| { *pending }).unwrap();
    /// ```
    #[stable(feature = "wait_until", since = "1.42.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn wait_while<'a, T, F>(
        &self,
        mut guard: MutexGuard<'a, T>,
        mut condition: F,
    ) -> LockResult<MutexGuard<'a, T>>
    where
        F: FnMut(&mut T) -> bool,
    {
        while condition(&mut *guard) {
            guard = self.wait(guard)?;
        }
        Ok(guard)
    }

    /// 等待此条件变量发出通知，超过
    /// 指定时长后就停止等待。
    ///
    /// 此函数的行为与 [`wait`] 相同，
    /// 但线程阻塞时间大约不会超过
    /// `ms` 毫秒。由于抢占或平台
    /// 差异等异常情况，这个方法不适合
    /// 用来精确计时；这些情况可能导致
    /// 实际等待时间无法刚好等于 `ms`。
    ///
    /// 此函数会尽力使用单调时钟（只向前走、不倒退的时钟）
    /// 来测量等待时间，不受
    /// 系统时间变化的影响。
    ///
    /// 返回的布尔值只有在一种情况下才是 `false`：可以确定超时时间已经
    /// 过去了。
    ///
    /// 和 [`wait`] 一样，无论是否超时，函数
    /// 返回时都会重新获取指定的锁。
    ///
    /// [`wait`]: Self::wait
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Mutex, Condvar};
    /// use std::thread;
    ///
    /// let pair = Arc::new((Mutex::new(false), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///     let mut started = lock.lock().unwrap();
    ///     *started = true;
    ///     // We notify the condvar that the value has changed.
    ///     cvar.notify_one();
    /// });
    ///
    /// // Wait for the thread to start up.
    /// let (lock, cvar) = &*pair;
    /// let mut started = lock.lock().unwrap();
    /// // As long as the value inside the `Mutex<bool>` is `false`, we wait.
    /// loop {
    ///     let result = cvar.wait_timeout_ms(started, 10).unwrap();
    ///     // 10 milliseconds have passed, or maybe the value changed!
    ///     started = result.0;
    ///     if *started == true {
    ///         // We received the notification and the value has been updated, we can leave.
    ///         break
    ///     }
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::should_not_be_called_on_const_items]
    #[deprecated(since = "1.6.0", note = "replaced by `std::sync::Condvar::wait_timeout`")]
    pub fn wait_timeout_ms<'a, T>(
        &self,
        guard: MutexGuard<'a, T>,
        ms: u32,
    ) -> LockResult<(MutexGuard<'a, T>, bool)> {
        let res = self.wait_timeout(guard, Duration::from_millis(ms as u64));
        poison::map_result(res, |(a, b)| (a, !b.timed_out()))
    }

    /// 等待此条件变量发出通知，超过
    /// 指定时长后就停止等待。
    ///
    /// 此函数的行为与 [`wait`] 相同，但
    /// 线程阻塞时间大约不会超过 `dur`。由于
    /// 抢占或平台差异等异常情况，这个方法
    /// 不适合用来精确计时，因为这些情况可能导致
    /// 实际等待时间无法刚好等于 `dur`。
    ///
    /// 此函数会尽力使用单调时钟
    /// 来测量等待时间，不受系统时间
    /// 变化的影响。此函数也可能发生虚假唤醒。
    /// 条件变量通常都对应一个布尔判断条件，
    /// 每次此函数返回时，都必须重新检查这个条件，
    /// 以防虚假唤醒。此外，超时时长
    /// 是相对于调用此函数的时刻计算的，因此在循环中
    /// 调用时需要调整时长。[`wait_timeout_while`] 方法
    /// 会负责处理这些问题：在条件仍为 true 时等待，
    ///
    /// 返回的 [`WaitTimeoutResult`] 值会指出超时是否
    /// 已确定发生。
    ///
    /// 和 [`wait`] 一样，无论是否超时，函数
    /// 返回时都会重新获取指定的锁。
    ///
    /// [`wait`]: Self::wait
    /// [`wait_timeout_while`]: Self::wait_timeout_while
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Mutex, Condvar};
    /// use std::thread;
    /// use std::time::Duration;
    ///
    /// let pair = Arc::new((Mutex::new(false), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///     let mut started = lock.lock().unwrap();
    ///     *started = true;
    ///     // We notify the condvar that the value has changed.
    ///     cvar.notify_one();
    /// });
    ///
    /// // wait for the thread to start up
    /// let (lock, cvar) = &*pair;
    /// let mut started = lock.lock().unwrap();
    /// // as long as the value inside the `Mutex<bool>` is `false`, we wait
    /// loop {
    ///     let result = cvar.wait_timeout(started, Duration::from_millis(10)).unwrap();
    ///     // 10 milliseconds have passed, or maybe the value changed!
    ///     started = result.0;
    ///     if *started == true {
    ///         // We received the notification and the value has been updated, we can leave.
    ///         break
    ///     }
    /// }
    /// ```
    #[stable(feature = "wait_timeout", since = "1.5.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn wait_timeout<'a, T>(
        &self,
        guard: MutexGuard<'a, T>,
        dur: Duration,
    ) -> LockResult<(MutexGuard<'a, T>, WaitTimeoutResult)> {
        let (poisoned, result) = unsafe {
            let lock = mutex::guard_lock(&guard);
            let success = self.inner.wait_timeout(lock, dur);
            (mutex::guard_poison(&guard).get(), WaitTimeoutResult(!success))
        };
        if poisoned { Err(PoisonError::new((guard, result))) } else { Ok((guard, result)) }
    }

    /// 等待此条件变量发出通知，超过
    /// 指定时长后就停止等待。
    ///
    /// 此函数的行为与 [`wait_while`] 相同，但
    /// 线程阻塞时间大约不会超过 `dur`。
    /// 由于抢占或平台差异等异常情况，这个方法
    /// 不适合用来精确计时，因为这些情况可能导致
    /// 实际等待时间无法刚好等于 `dur`。
    ///
    /// 此函数会尽力使用单调时钟
    /// 来测量等待时间，不受
    /// 系统时间变化的影响。
    ///
    /// 返回的 [`WaitTimeoutResult`] 值会指出超时是否
    /// 已确定发生且条件仍未满足。
    ///
    /// 和 [`wait_while`] 一样，函数
    /// 返回时会重新获取指定的锁，无论是否超时。
    ///
    /// [`wait_while`]: Self::wait_while
    /// [`wait_timeout`]: Self::wait_timeout
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Mutex, Condvar};
    /// use std::thread;
    /// use std::time::Duration;
    ///
    /// let pair = Arc::new((Mutex::new(true), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///     let mut pending = lock.lock().unwrap();
    ///     *pending = false;
    ///     // We notify the condvar that the value has changed.
    ///     cvar.notify_one();
    /// });
    ///
    /// // wait for the thread to start up
    /// let (lock, cvar) = &*pair;
    /// let result = cvar.wait_timeout_while(
    ///     lock.lock().unwrap(),
    ///     Duration::from_millis(100),
    ///     |&mut pending| pending,
    /// ).unwrap();
    /// if result.1.timed_out() {
    ///     // timed-out without the condition ever evaluating to false.
    /// }
    /// // access the locked mutex via result.0
    /// ```
    #[stable(feature = "wait_timeout_until", since = "1.42.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn wait_timeout_while<'a, T, F>(
        &self,
        mut guard: MutexGuard<'a, T>,
        dur: Duration,
        mut condition: F,
    ) -> LockResult<(MutexGuard<'a, T>, WaitTimeoutResult)>
    where
        F: FnMut(&mut T) -> bool,
    {
        let start = Instant::now();
        loop {
            if !condition(&mut *guard) {
                return Ok((guard, WaitTimeoutResult(false)));
            }
            let timeout = match dur.checked_sub(start.elapsed()) {
                Some(timeout) => timeout,
                None => return Ok((guard, WaitTimeoutResult(true))),
            };
            guard = self.wait_timeout(guard, timeout)?.0;
        }
    }

    /// 唤醒此条件变量上一个被阻塞的线程。
    ///
    /// 如果此条件变量上有被阻塞的线程，它就会
    /// 从调用 [`wait`] 或 [`wait_timeout`] 的状态中醒来。对
    /// `notify_one` 的调用不会被保存起来。
    ///
    /// 如需唤醒所有线程，请参阅 [`notify_all`]。
    ///
    /// [`wait`]: Self::wait
    /// [`wait_timeout`]: Self::wait_timeout
    /// [`notify_all`]: Self::notify_all
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Mutex, Condvar};
    /// use std::thread;
    ///
    /// let pair = Arc::new((Mutex::new(false), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///     let mut started = lock.lock().unwrap();
    ///     *started = true;
    ///     // We notify the condvar that the value has changed.
    ///     cvar.notify_one();
    /// });
    ///
    /// // Wait for the thread to start up.
    /// let (lock, cvar) = &*pair;
    /// let mut started = lock.lock().unwrap();
    /// // As long as the value inside the `Mutex<bool>` is `false`, we wait.
    /// while !*started {
    ///     started = cvar.wait(started).unwrap();
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn notify_one(&self) {
        self.inner.notify_one()
    }

    /// 唤醒此条件变量上所有被阻塞的线程。
    ///
    /// 此方法会确保唤醒当前所有正在等待此条件
    /// 变量的线程。对 `notify_all()` 的调用不会以任何方式
    /// 被保存起来。
    ///
    /// 如需只唤醒一个线程，请参阅 [`notify_one`]。
    ///
    /// [`notify_one`]: Self::notify_one
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::{Arc, Mutex, Condvar};
    /// use std::thread;
    ///
    /// let pair = Arc::new((Mutex::new(false), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///     let mut started = lock.lock().unwrap();
    ///     *started = true;
    ///     // We notify the condvar that the value has changed.
    ///     cvar.notify_all();
    /// });
    ///
    /// // Wait for the thread to start up.
    /// let (lock, cvar) = &*pair;
    /// let mut started = lock.lock().unwrap();
    /// // As long as the value inside the `Mutex<bool>` is `false`, we wait.
    /// while !*started {
    ///     started = cvar.wait(started).unwrap();
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn notify_all(&self) {
        self.inner.notify_all()
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for Condvar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Condvar").finish_non_exhaustive()
    }
}

#[stable(feature = "condvar_default", since = "1.10.0")]
impl Default for Condvar {
    /// 创建一个可用于等待和通知的 `Condvar`。
    fn default() -> Condvar {
        Condvar::new()
    }
}
