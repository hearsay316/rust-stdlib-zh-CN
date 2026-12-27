//! 一种“一次性初始化”原语
//!
//! 这个原语是用来执行一次性初始化的。一个
//! 例子是初始化一个 FFI 库。

use crate::fmt;
use crate::panic::{RefUnwindSafe, UnwindSafe};
use crate::sys::sync as sys;

/// 一种低层的同步原语，用于全局只执行一次。
///
/// 以前，这是 `std` 里唯一的“只执行一次”同步原语。
/// 其他库用 `Once` 实现了各种新的同步类型，比如
/// [`OnceLock<T>`] 或 [`LazyLock<T, F>`]，后来这些类型才被加进 `std`。
/// 特别是 `OnceLock<T>`，它在功能上取代了 `Once`，
/// 在 `Once` 和数据相关联的常见情况下应该优先使用它。
///
/// 这个类型只能用 [`Once::new()`] 来构造。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::sync::Once;
///
/// static START: Once = Once::new();
///
/// START.call_once(|| {
///     // run initialization here
/// });
/// ```
///
/// [`OnceLock<T>`]: crate::sync::OnceLock
/// [`LazyLock<T, F>`]: crate::sync::LazyLock
#[stable(feature = "rust1", since = "1.0.0")]
pub struct Once {
    inner: sys::Once,
}

#[stable(feature = "sync_once_unwind_safe", since = "1.59.0")]
impl UnwindSafe for Once {}

#[stable(feature = "sync_once_unwind_safe", since = "1.59.0")]
impl RefUnwindSafe for Once {}

/// 传给 [`Once::call_once_force()`] 的闭包参数的状态。这个状态
/// 可以用来查询这个 [`Once`] 的毒化状态。
#[stable(feature = "once_poison", since = "1.51.0")]
pub struct OnceState {
    pub(crate) inner: sys::OnceState,
}

/// 用于 `sys::sync::once` 在不同平台上的内部实现，以及
/// [`LazyLock`](crate::sync::LazyLock) 的实现。
pub(crate) enum OnceExclusiveState {
    Incomplete,
    Poisoned,
    Complete,
}

/// 用于静态 [`Once`] 值的初始值。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::sync::{Once, ONCE_INIT};
///
/// static START: Once = ONCE_INIT;
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(
    since = "1.38.0",
    note = "the `Once::new()` function is now preferred",
    suggestion = "Once::new()"
)]
#[expect(clippy::declare_interior_mutable_const, reason = "legacy Once initializer")]
pub const ONCE_INIT: Once = Once::new();

impl Once {
    /// 创建一个新的 `Once` 值。
    #[inline]
    #[stable(feature = "once_new", since = "1.2.0")]
    #[rustc_const_stable(feature = "const_once_new", since = "1.32.0")]
    #[must_use]
    pub const fn new() -> Once {
        Once { inner: sys::Once::new() }
    }

    /// 创建一个新的 `Once` 值，它一开始就是已完成状态。
    #[inline]
    #[must_use]
    pub(crate) const fn new_complete() -> Once {
        Once { inner: sys::Once::new_complete() }
    }

    /// 执行某个初始化例程，且只执行一次。给定的闭包
    /// 会在第一次调用 `call_once` 时被执行，
    /// 否则这个例程*不会*被调用。
    ///
    /// 如果另一个初始化例程
    /// 此刻正在运行，这个方法会阻塞（停下来等待）调用它的线程。
    ///
    /// 当这个函数返回时，保证已经有某个初始化
    /// 运行并完成了（它可能不是你指定的那个闭包）。还
    /// 保证被执行的那个闭包所做的任何内存写入，
    /// 此时都能被其他线程可靠地观察到（在这个闭包和
    /// 返回之后执行的代码之间存在
    /// happens-before（先行发生）关系）。
    ///
    /// 如果给定的闭包在同一个 [`Once`] 实例上递归调用 `call_once`，
    /// 具体行为并没有规定：
    /// 允许的结果是 panic 或死锁。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Once;
    ///
    /// static mut VAL: usize = 0;
    /// static INIT: Once = Once::new();
    ///
    /// // Accessing a `static mut` is unsafe much of the time, but if we do so
    /// // in a synchronized fashion (e.g., write once or read all) then we're
    /// // good to go!
    /// //
    /// // This function will only call `expensive_computation` once, and will
    /// // otherwise always return the value returned from the first invocation.
    /// fn get_cached_val() -> usize {
    ///     unsafe {
    ///         INIT.call_once(|| {
    ///             VAL = expensive_computation();
    ///         });
    ///         VAL
    ///     }
    /// }
    ///
    /// fn expensive_computation() -> usize {
    ///     // ...
    /// # 2
    /// }
    /// ```
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 即使很多线程并发地调用这个方法，闭包 `f` 也只会被执行一次。
    /// 不过，如果那个闭包发生了 panic，
    /// 它就会*毒化*这个 [`Once`] 实例，导致以后所有对
    /// `call_once` 的调用也都发生 panic。
    ///
    /// 这和[互斥锁的毒化][poison]类似，但这个机制
    /// 保证绝不会漏掉 `f` 里面发生的 panic。
    ///
    /// [poison]: struct.Mutex.html#poisoning
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[track_caller]
    #[lint::should_not_be_called_on_const_items]
    pub fn call_once<F>(&self, f: F)
    where
        F: FnOnce(),
    {
        // Fast path check
        if self.inner.is_completed() {
            return;
        }

        let mut f = Some(f);
        self.inner.call(false, &mut |_| f.take().unwrap()());
    }

    /// 功能和 [`call_once()`] 相同，只是会忽略毒化。
    ///
    /// 和 [`call_once()`] 不同，如果这个 [`Once`] 已经被毒化了（也就是说，之前
    /// 对 [`call_once()`] 或 [`call_once_force()`] 的调用引发了 panic），那么调用
    /// [`call_once_force()`] 仍然会调用闭包 `f`，而且*不会*
    /// 立刻导致 panic。如果 `f` 发生了 panic，这个 [`Once`] 会
    /// 保持毒化状态。如果 `f` *没有*发生 panic，这个 [`Once`] 就不会
    /// 再处于毒化状态，以后所有对 [`call_once()`] 或
    /// [`call_once_force()`] 的调用都会是什么也不做。
    ///
    /// 传给闭包 `f` 的是一个 [`OnceState`] 结构，可以用它
    /// 来查询这个 [`Once`] 的毒化状态。
    ///
    /// [`call_once()`]: Once::call_once
    /// [`call_once_force()`]: Once::call_once_force
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Once;
    /// use std::thread;
    ///
    /// static INIT: Once = Once::new();
    ///
    /// // poison the once
    /// let handle = thread::spawn(|| {
    ///     INIT.call_once(|| panic!());
    /// });
    /// assert!(handle.join().is_err());
    ///
    /// // poisoning propagates
    /// let handle = thread::spawn(|| {
    ///     INIT.call_once(|| {});
    /// });
    /// assert!(handle.join().is_err());
    ///
    /// // call_once_force will still run and reset the poisoned state
    /// INIT.call_once_force(|state| {
    ///     assert!(state.is_poisoned());
    /// });
    ///
    /// // once any success happens, we stop propagating the poison
    /// INIT.call_once(|| {});
    /// ```
    #[inline]
    #[stable(feature = "once_poison", since = "1.51.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn call_once_force<F>(&self, f: F)
    where
        F: FnOnce(&OnceState),
    {
        // Fast path check
        if self.inner.is_completed() {
            return;
        }

        let mut f = Some(f);
        self.inner.call(true, &mut |p| f.take().unwrap()(p));
    }

    /// 如果有某个 [`call_once()`] 调用已经成功完成，就返回 `true`。
    /// 具体来说，`is_completed` 在
    /// 下面的情况下会返回 false：
    ///   * 根本没有调用过 [`call_once()`]，
    ///   * 调用了 [`call_once()`]，但它还没有完成，
    ///   * 这个 [`Once`] 实例被毒化了
    ///
    /// 这个函数返回 `false` 并不意味着 [`Once`] 没有被
    /// 执行。例如，它可能恰好在
    /// `is_completed` 开始执行到它返回之间的这段时间里被执行了，这种情况下
    /// 这个 `false` 返回值就已经过时了（但这仍然是允许的）。
    ///
    /// [`call_once()`]: Once::call_once
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::Once;
    ///
    /// static INIT: Once = Once::new();
    ///
    /// assert_eq!(INIT.is_completed(), false);
    /// INIT.call_once(|| {
    ///     assert_eq!(INIT.is_completed(), false);
    /// });
    /// assert_eq!(INIT.is_completed(), true);
    /// ```
    ///
    /// ```
    /// use std::sync::Once;
    /// use std::thread;
    ///
    /// static INIT: Once = Once::new();
    ///
    /// assert_eq!(INIT.is_completed(), false);
    /// let handle = thread::spawn(|| {
    ///     INIT.call_once(|| panic!());
    /// });
    /// assert!(handle.join().is_err());
    /// assert_eq!(INIT.is_completed(), false);
    /// ```
    #[stable(feature = "once_is_completed", since = "1.43.0")]
    #[inline]
    pub fn is_completed(&self) -> bool {
        self.inner.is_completed()
    }

    /// 阻塞（停下来等待）当前线程，直到初始化完成。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```rust
    /// use std::sync::Once;
    /// use std::thread;
    ///
    /// static READY: Once = Once::new();
    ///
    /// let thread = thread::spawn(|| {
    ///     READY.wait();
    ///     println!("everything is ready");
    /// });
    ///
    /// READY.call_once(|| println!("performing setup"));
    /// ```
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个 [`Once`] 因为某个初始化闭包发生了 panic 而被毒化，
    /// 这个方法也会发生 panic。请改用 [`wait_force`](Self::wait_force)，
    /// 如果你不想要这种行为的话。
    #[inline]
    #[stable(feature = "once_wait", since = "1.86.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn wait(&self) {
        if !self.inner.is_completed() {
            self.inner.wait(false);
        }
    }

    /// 阻塞（停下来等待）当前线程，直到初始化完成，
    /// 并忽略毒化。
    ///
    /// 如果这个 [`Once`] 被毒化了，这个函数会一直阻塞（停下来等待），直到它
    /// 完成，而不像 [`Once::wait()`] 那样在这种情况下发生 panic。
    #[inline]
    #[stable(feature = "once_wait", since = "1.86.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn wait_force(&self) {
        if !self.inner.is_completed() {
            self.inner.wait(true);
        }
    }

    /// 返回这个 `Once` 实例的当前状态。
    ///
    /// 由于这需要拿到一个可变引用，此刻不可能有初始化
    /// 正在进行，所以状态一定是“未完成”、“已毒化”或
    /// “已完成”之一。
    #[inline]
    pub(crate) fn state(&mut self) -> OnceExclusiveState {
        self.inner.state()
    }

    /// 设置这个 `Once` 实例的当前状态。
    ///
    /// 由于这需要拿到一个可变引用，此刻不可能有初始化
    /// 正在进行，所以状态一定是“未完成”、“已毒化”或
    /// “已完成”之一。
    #[inline]
    pub(crate) fn set_state(&mut self, new_state: OnceExclusiveState) {
        self.inner.set_state(new_state);
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for Once {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Once").finish_non_exhaustive()
    }
}

#[stable(feature = "once_default", since = "1.100.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl Default for Once {
    /// 创建一个新的 `Once` 值，和 [`Once::new`] 相同。
    #[inline]
    fn default() -> Once {
        Once::new()
    }
}

impl OnceState {
    /// 如果关联的 [`Once`] 在此之前就已经被毒化了，就返回 `true`，
    /// 这里的“之前”指的是调用传给 [`Once::call_once_force()`] 的闭包之前。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 一个被毒化的 [`Once`]：
    ///
    /// ```
    /// use std::sync::Once;
    /// use std::thread;
    ///
    /// static INIT: Once = Once::new();
    ///
    /// // poison the once
    /// let handle = thread::spawn(|| {
    ///     INIT.call_once(|| panic!());
    /// });
    /// assert!(handle.join().is_err());
    ///
    /// INIT.call_once_force(|state| {
    ///     assert!(state.is_poisoned());
    /// });
    /// ```
    ///
    /// 一个没有被毒化的 [`Once`]：
    ///
    /// ```
    /// use std::sync::Once;
    ///
    /// static INIT: Once = Once::new();
    ///
    /// INIT.call_once_force(|state| {
    ///     assert!(!state.is_poisoned());
    /// });
    #[stable(feature = "once_poison", since = "1.51.0")]
    #[inline]
    pub fn is_poisoned(&self) -> bool {
        self.inner.is_poisoned()
    }

    /// 不通过显式地发生 panic 来让关联的 [`Once`] 被毒化。
    // NOTE: This is currently only exposed for `OnceLock`.
    #[inline]
    pub(crate) fn poison(&self) {
        self.inner.poison();
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl fmt::Debug for OnceState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OnceState").field("poisoned", &self.is_poisoned()).finish()
    }
}
