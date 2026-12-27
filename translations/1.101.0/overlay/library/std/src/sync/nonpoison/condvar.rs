use crate::fmt;
use crate::ops::DerefMut;
use crate::sync::WaitTimeoutResult;
use crate::sync::nonpoison::{MutexGuard, mutex};
use crate::sys::sync as sys;
use crate::time::{Duration, Instant};

/// 一个条件变量
///
/// 关于条件变量的更多信息，请参阅这个类型的毒化
/// 变体 [`poison::Condvar`] 的文档。
///
/// # <a id="examples"></a>示例
///
/// 注意，这个 `Condvar` **不会**传播关于
/// 持有锁时 panic 的线程的信息。如果你需要这个功能，请参阅 [`poison::Mutex`] 和 [`poison::Condvar`]。
///
/// ```
/// #![feature(nonpoison_mutex)]
/// #![feature(nonpoison_condvar)]
///
/// use std::sync::nonpoison::{Mutex, Condvar};
/// use std::sync::Arc;
/// use std::thread;
///
/// let pair = Arc::new((Mutex::new(false), Condvar::new()));
/// let pair2 = Arc::clone(&pair);
///
/// // Inside of our lock, spawn a new thread, and then wait for it to start.
/// thread::spawn(move || {
///     let (lock, cvar) = &*pair2;
///     let mut started = lock.lock();
///     *started = true;
///     // We notify the condvar that the value has changed.
///     cvar.notify_one();
/// });
///
/// // Wait for the thread to start up.
/// let (lock, cvar) = &*pair;
/// let mut started = lock.lock();
/// while !*started {
///     cvar.wait(&mut started);
/// }
/// ```
///
/// [`poison::Mutex`]: crate::sync::poison::Mutex
/// [`poison::Condvar`]: crate::sync::poison::Condvar
#[unstable(feature = "nonpoison_condvar", issue = "134645")]
pub struct Condvar {
    inner: sys::Condvar,
}

impl Condvar {
    /// 创建一个新的条件变量，它已经可以被等待和
    /// 通知。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Condvar;
    ///
    /// let condvar = Condvar::new();
    /// ```
    #[unstable(feature = "nonpoison_condvar", issue = "134645")]
    #[must_use]
    #[inline]
    pub const fn new() -> Condvar {
        Condvar { inner: sys::Condvar::new() }
    }

    /// 阻塞当前线程，直到这个条件变量收到一个
    /// 通知。
    ///
    /// 这个函数会原子地解锁指定的互斥锁（由
    /// `guard` 表示）并阻塞当前线程。这意味着任何对
    /// [`notify_one`] 或 [`notify_all`] 的调用，只要它们在逻辑上发生于互斥锁被解锁之后，
    /// 都是唤醒这个线程的候选。当这个
    /// 函数调用返回时，指定的锁已经被重新获取了。
    ///
    /// 注意，这个函数可能出现虚假唤醒（spurious wakeup）。条件
    /// 变量通常都有一个和它相关联的布尔谓词，
    /// 而且每次这个函数返回时都必须检查
    /// 这个谓词，以防止虚假唤醒。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个函数被用于多个互斥锁，它可能 [`panic!`]，
    /// 随着时间推移。
    ///
    /// [`notify_one`]: Self::notify_one
    /// [`notify_all`]: Self::notify_all
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(nonpoison_mutex)]
    /// #![feature(nonpoison_condvar)]
    ///
    /// use std::sync::nonpoison::{Mutex, Condvar};
    /// use std::sync::Arc;
    /// use std::thread;
    ///
    /// let pair = Arc::new((Mutex::new(false), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///     let mut started = lock.lock();
    ///     *started = true;
    ///     // We notify the condvar that the value has changed.
    ///     cvar.notify_one();
    /// });
    ///
    /// // Wait for the thread to start up.
    /// let (lock, cvar) = &*pair;
    /// let mut started = lock.lock();
    /// // As long as the value inside the `Mutex<bool>` is `false`, we wait.
    /// while !*started {
    ///     cvar.wait(&mut started);
    /// }
    /// ```
    #[unstable(feature = "nonpoison_condvar", issue = "134645")]
    pub fn wait<T>(&self, guard: &mut MutexGuard<'_, T>) {
        unsafe {
            let lock = mutex::guard_lock(guard);
            self.inner.wait(lock);
        }
    }

    /// 阻塞当前线程，直到给定的条件变为 false。
    ///
    /// `condition` 会被立即检查；如果没有满足（返回 `true`），这
    /// 会 [`wait`] 等待下一次通知，然后再检查一次。如此重复，
    /// 直到 `condition` 返回 `false`，那时这个函数就返回。
    ///
    /// 这个函数会原子地解锁指定的互斥锁（由
    /// `guard` 表示）并阻塞当前线程。这意味着任何对
    /// [`notify_one`] 或 [`notify_all`] 的调用，只要它们在逻辑上发生于互斥锁被解锁之后，
    /// 都是唤醒这个线程的候选。当这个
    /// 函数调用返回时，指定的锁已经被重新获取了。
    ///
    /// [`wait`]: Self::wait
    /// [`notify_one`]: Self::notify_one
    /// [`notify_all`]: Self::notify_all
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(nonpoison_mutex)]
    /// #![feature(nonpoison_condvar)]
    ///
    /// use std::sync::nonpoison::{Mutex, Condvar};
    /// use std::sync::Arc;
    /// use std::thread;
    ///
    /// let pair = Arc::new((Mutex::new(true), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///     let mut pending = lock.lock();
    ///     *pending = false;
    ///     // We notify the condvar that the value has changed.
    ///     cvar.notify_one();
    /// });
    ///
    /// // Wait for the thread to start up.
    /// let (lock, cvar) = &*pair;
    /// // As long as the value inside the `Mutex<bool>` is `true`, we wait.
    /// let mut guard = lock.lock();
    /// cvar.wait_while(&mut guard, |pending| { *pending });
    /// ```
    #[unstable(feature = "nonpoison_condvar", issue = "134645")]
    pub fn wait_while<T, F>(&self, guard: &mut MutexGuard<'_, T>, mut condition: F)
    where
        F: FnMut(&mut T) -> bool,
    {
        while condition(guard.deref_mut()) {
            self.wait(guard);
        }
    }

    /// 在这个条件变量上等待通知，超时时间为一个
    /// 给定的时长。
    ///
    /// 这个函数的语义和 [`wait`] 等价，只是
    /// 线程被阻塞的时间大致不会超过 `dur`。这个
    /// 方法不应用于精确计时，因为像
    /// 抢占或平台差异这样的异常情况，可能导致
    /// 等待的最长时间不精确等于 `dur`。
    ///
    /// 注意，已经尽了最大努力来确保等待的时间
    /// 是用单调时钟计量的，不受
    /// 对系统时间所做的改变的影响。这个函数可能出现虚假唤醒。
    /// 条件变量通常都有一个和它相关联的布尔谓词，
    /// 而且每次这个函数
    /// 返回时都必须检查这个谓词，以防止虚假唤醒。此外，由于超时
    /// 是相对于这个函数被调用的那一刻给出的，所以
    /// 在循环中调用这个函数时需要调整它。[`wait_timeout_while`] 方法
    /// 让你可以在一个谓词为 true 时带超时地等待，并处理好所有这些问题。
    ///
    /// 返回的 [`WaitTimeoutResult`] 值表明
    /// 是否已知超时已经过去了。
    ///
    /// 和 [`wait`] 一样，当这个函数
    /// 返回时，指定的锁已经被重新获取了，
    ///
    /// [`wait`]: Self::wait
    /// [`wait_timeout_while`]: Self::wait_timeout_while
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(nonpoison_mutex)]
    /// #![feature(nonpoison_condvar)]
    ///
    /// use std::sync::nonpoison::{Mutex, Condvar};
    /// use std::sync::Arc;
    /// use std::thread;
    /// use std::time::Duration;
    ///
    /// let pair = Arc::new((Mutex::new(false), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///     let mut started = lock.lock();
    ///     *started = true;
    ///     // We notify the condvar that the value has changed.
    ///     cvar.notify_one();
    /// });
    ///
    /// // wait for the thread to start up
    /// let (lock, cvar) = &*pair;
    /// let mut started = lock.lock();
    /// // as long as the value inside the `Mutex<bool>` is `false`, we wait
    /// loop {
    ///     let result = cvar.wait_timeout(&mut started, Duration::from_millis(10));
    ///     // 10 milliseconds have passed, or maybe the value changed!
    ///     if *started == true {
    ///         // We received the notification and the value has been updated, we can leave.
    ///         break
    ///     }
    /// }
    /// ```
    #[unstable(feature = "nonpoison_condvar", issue = "134645")]
    pub fn wait_timeout<T>(
        &self,
        guard: &mut MutexGuard<'_, T>,
        dur: Duration,
    ) -> WaitTimeoutResult {
        let success = unsafe {
            let lock = mutex::guard_lock(guard);
            self.inner.wait_timeout(lock, dur)
        };
        WaitTimeoutResult(!success)
    }

    /// 在这个条件变量上等待通知，超时时间为一个
    /// 给定的时长。
    ///
    /// 这个函数的语义和 [`wait_while`] 等价，只是
    /// 线程被阻塞的时间大致不会超过 `dur`。这个
    /// 方法不应用于精确计时，因为像
    /// 抢占或平台差异这样的异常情况，可能导致
    /// 等待的最长时间不精确等于 `dur`。
    ///
    /// 注意，已经尽了最大努力来确保等待的时间
    /// 是用单调时钟计量的，不受
    /// 对系统时间所做的改变的影响。
    ///
    /// 返回的 [`WaitTimeoutResult`] 值表明
    /// 是否已知超时已经过去了，而条件没有被满足。
    ///
    /// 和 [`wait_while`] 一样，当这个函数
    /// 返回时，指定的锁已经被重新获取了，
    ///
    /// [`wait_while`]: Self::wait_while
    /// [`wait_timeout`]: Self::wait_timeout
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(nonpoison_mutex)]
    /// #![feature(nonpoison_condvar)]
    ///
    /// use std::sync::nonpoison::{Mutex, Condvar};
    /// use std::sync::Arc;
    /// use std::thread;
    /// use std::time::Duration;
    ///
    /// let pair = Arc::new((Mutex::new(true), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///     let mut pending = lock.lock();
    ///     *pending = false;
    ///     // We notify the condvar that the value has changed.
    ///     cvar.notify_one();
    /// });
    ///
    /// // wait for the thread to start up
    /// let (lock, cvar) = &*pair;
    /// let mut guard = lock.lock();
    /// let result = cvar.wait_timeout_while(
    ///     &mut guard,
    ///     Duration::from_millis(100),
    ///     |&mut pending| pending,
    /// );
    /// if result.timed_out() {
    ///     // timed-out without the condition ever evaluating to false.
    /// }
    /// // access the locked mutex via guard
    /// ```
    #[unstable(feature = "nonpoison_condvar", issue = "134645")]
    pub fn wait_timeout_while<T, F>(
        &self,
        guard: &mut MutexGuard<'_, T>,
        dur: Duration,
        mut condition: F,
    ) -> WaitTimeoutResult
    where
        F: FnMut(&mut T) -> bool,
    {
        let start = Instant::now();

        while condition(guard.deref_mut()) {
            let timeout = match dur.checked_sub(start.elapsed()) {
                Some(timeout) => timeout,
                None => return WaitTimeoutResult(true),
            };

            self.wait_timeout(guard, timeout);
        }

        WaitTimeoutResult(false)
    }

    /// 唤醒阻塞在这个条件变量上的一个线程。
    ///
    /// 如果有阻塞在这个条件变量上的线程，
    /// 它就会从它对 [`wait`] 或 [`wait_timeout`] 的调用中被唤醒。对
    /// `notify_one` 的调用不会以任何方式被缓冲。
    ///
    /// 要唤醒所有线程，请参阅 [`notify_all`]。
    ///
    /// [`wait`]: Self::wait
    /// [`wait_timeout`]: Self::wait_timeout
    /// [`notify_all`]: Self::notify_all
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(nonpoison_mutex)]
    /// #![feature(nonpoison_condvar)]
    ///
    /// use std::sync::nonpoison::{Mutex, Condvar};
    /// use std::sync::Arc;
    /// use std::thread;
    ///
    /// let pair = Arc::new((Mutex::new(false), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///     let mut started = lock.lock();
    ///     *started = true;
    ///     // We notify the condvar that the value has changed.
    ///     cvar.notify_one();
    /// });
    ///
    /// // Wait for the thread to start up.
    /// let (lock, cvar) = &*pair;
    /// let mut started = lock.lock();
    /// // As long as the value inside the `Mutex<bool>` is `false`, we wait.
    /// while !*started {
    ///     cvar.wait(&mut started);
    /// }
    /// ```
    #[unstable(feature = "nonpoison_condvar", issue = "134645")]
    pub fn notify_one(&self) {
        self.inner.notify_one()
    }

    /// 唤醒阻塞在这个条件变量上的所有线程。
    ///
    /// 这个方法会确保当前所有在这个条件
    /// 变量上等待的线程都被唤醒。对 `notify_all()` 的调用不会以任何
    /// 方式被缓冲。
    ///
    /// 要只唤醒一个线程，请参阅 [`notify_one`]。
    ///
    /// [`notify_one`]: Self::notify_one
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(nonpoison_mutex)]
    /// #![feature(nonpoison_condvar)]
    ///
    /// use std::sync::nonpoison::{Mutex, Condvar};
    /// use std::sync::Arc;
    /// use std::thread;
    ///
    /// let pair = Arc::new((Mutex::new(false), Condvar::new()));
    /// let pair2 = Arc::clone(&pair);
    ///
    /// thread::spawn(move || {
    ///     let (lock, cvar) = &*pair2;
    ///     let mut started = lock.lock();
    ///     *started = true;
    ///     // We notify the condvar that the value has changed.
    ///     cvar.notify_all();
    /// });
    ///
    /// // Wait for the thread to start up.
    /// let (lock, cvar) = &*pair;
    /// let mut started = lock.lock();
    /// // As long as the value inside the `Mutex<bool>` is `false`, we wait.
    /// while !*started {
    ///     cvar.wait(&mut started);
    /// }
    /// ```
    #[unstable(feature = "nonpoison_condvar", issue = "134645")]
    pub fn notify_all(&self) {
        self.inner.notify_all()
    }
}

#[unstable(feature = "nonpoison_condvar", issue = "134645")]
impl fmt::Debug for Condvar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Condvar").finish_non_exhaustive()
    }
}

#[unstable(feature = "nonpoison_condvar", issue = "134645")]
impl Default for Condvar {
    /// 创建一个已经可以被等待和通知的 `Condvar`。
    fn default() -> Condvar {
        Condvar::new()
    }
}
