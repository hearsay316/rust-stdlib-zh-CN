use super::once::OnceExclusiveState;
use crate::cell::UnsafeCell;
use crate::mem::ManuallyDrop;
use crate::ops::{Deref, DerefMut};
use crate::panic::{RefUnwindSafe, UnwindSafe};
use crate::sync::Once;
use crate::{fmt, ptr};

// We use the state of a Once as discriminant value. Upon creation, the state is
// "incomplete" and `f` contains the initialization closure. In the first call to
// `call_once`, `f` is taken and run. If it succeeds, `value` is set and the state
// is changed to "complete". If it panics, the Once is poisoned, so none of the
// two fields is initialized.
union Data<T, F> {
    value: ManuallyDrop<T>,
    f: ManuallyDrop<F>,
}

/// 一个在第一次访问时才初始化的值。
///
/// 这个类型是线程安全的 [`LazyCell`]，可以用在 static 里。
/// 由于初始化可能被多个线程调用，如果另一个
/// 初始化过程正在运行，任何
/// 解引用调用都会阻塞调用它的线程。
///
/// [`LazyCell`]: crate::cell::LazyCell
///
/// # <a id="poisoning"></a>毒化（poisoning）
///
/// 如果传给 [`LazyLock::new`] 的初始化闭包 panic 了，这把锁就会被“毒化”（poisoned）。
/// 一旦锁被毒化，任何试图访问这把锁的线程（通过解引用
/// 或者显式调用 [`force()`]）都会 panic。
///
/// 这个概念类似于 [`std::sync::poison`] 模块中的毒化。不过
/// 一个关键的区别是，`LazyLock` 中的毒化是*不可恢复的*。之后所有从其他线程对
/// 这把锁的访问都会 panic，而 [`std::sync::poison`] 里的类型，例如
/// [`std::sync::poison::Mutex`]，允许通过 [`PoisonError::into_inner()`] 来恢复。
///
/// [`force()`]: LazyLock::force
/// [`std::sync::poison`]: crate::sync::poison
/// [`std::sync::poison::Mutex`]: crate::sync::poison::Mutex
/// [`PoisonError::into_inner()`]: crate::sync::poison::PoisonError::into_inner
///
/// # <a id="examples"></a>示例
///
/// 用 `LazyLock` 初始化 static 变量。
/// ```
/// use std::sync::LazyLock;
///
/// // Note: static items do not call [`Drop`] on program termination, so this won't be deallocated.
/// // this is fine, as the OS can deallocate the terminated program faster than we can free memory
/// // but tools like valgrind might report "memory leaks" as it isn't obvious this is intentional.
/// static DEEP_THOUGHT: LazyLock<String> = LazyLock::new(|| {
/// # mod another_crate {
/// #     pub fn great_question() -> String { "42".to_string() }
/// # }
///     // M3 Ultra takes about 16 million years in --release config
///     another_crate::great_question()
/// });
///
/// // The `String` is built, stored in the `LazyLock`, and returned as `&String`.
/// let _ = &*DEEP_THOUGHT;
/// ```
///
/// 用 `LazyLock` 初始化字段。
/// ```
/// use std::sync::LazyLock;
///
/// #[derive(Debug)]
/// struct UseCellLock {
///     number: LazyLock<u32>,
/// }
/// fn main() {
///     let lock: LazyLock<u32> = LazyLock::new(|| 0u32);
///
///     let data = UseCellLock { number: lock };
///     println!("{}", *data.number);
/// }
/// ```
#[stable(feature = "lazy_cell", since = "1.80.0")]
pub struct LazyLock<#[rustc_assert_variance(invariant)] T, F = fn() -> T> {
    // FIXME(nonpoison_once): if possible, switch to nonpoison version once it is available
    once: Once,
    data: UnsafeCell<Data<T, F>>,
}

impl<T, F: FnOnce() -> T> LazyLock<T, F> {
    /// 用给定的初始化函数创建一个新的惰性值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::LazyLock;
    ///
    /// let hello = "Hello, World!".to_string();
    ///
    /// let lazy = LazyLock::new(|| hello.to_uppercase());
    ///
    /// assert_eq!(&*lazy, "HELLO, WORLD!");
    /// ```
    #[inline]
    #[stable(feature = "lazy_cell", since = "1.80.0")]
    #[rustc_const_stable(feature = "lazy_cell", since = "1.80.0")]
    pub const fn new(f: F) -> LazyLock<T, F> {
        LazyLock { once: Once::new(), data: UnsafeCell::new(Data { f: ManuallyDrop::new(f) }) }
    }

    /// 消耗这个 `LazyLock`，交出存储的值。
    ///
    /// 如果 `Lazy` 已经初始化了，就返回 `Ok(value)`，否则返回 `Err(f)`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果锁被毒化了，会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(lazy_cell_into_inner)]
    ///
    /// use std::sync::LazyLock;
    ///
    /// let hello = "Hello, World!".to_string();
    ///
    /// let lazy = LazyLock::new(|| hello.to_uppercase());
    ///
    /// assert_eq!(&*lazy, "HELLO, WORLD!");
    /// assert_eq!(LazyLock::into_inner(lazy).ok(), Some("HELLO, WORLD!".to_string()));
    /// ```
    #[unstable(feature = "lazy_cell_into_inner", issue = "125623")]
    pub fn into_inner(mut this: Self) -> Result<T, F> {
        let state = this.once.state();
        match state {
            OnceExclusiveState::Poisoned => panic_poisoned(),
            state => {
                let this = ManuallyDrop::new(this);
                let data = unsafe { ptr::read(&this.data) }.into_inner();
                match state {
                    OnceExclusiveState::Incomplete => {
                        Err(ManuallyDrop::into_inner(unsafe { data.f }))
                    }
                    OnceExclusiveState::Complete => {
                        Ok(ManuallyDrop::into_inner(unsafe { data.value }))
                    }
                    OnceExclusiveState::Poisoned => unreachable!(),
                }
            }
        }
    }

    /// 强制求值这个惰性值，并返回指向
    /// 结果的一个可变引用。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果初始化闭包（传给 [`new()`] 方法的那个）panic 了，
    /// 这个 panic 会被传播给调用者，锁会被毒化。这会让之后所有
    /// 对这把锁的访问（通过 [`force()`] 或解引用）都 panic。
    ///
    /// [`new()`]: LazyLock::new
    /// [`force()`]: LazyLock::force
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::LazyLock;
    ///
    /// let mut lazy = LazyLock::new(|| 92);
    ///
    /// let p = LazyLock::force_mut(&mut lazy);
    /// assert_eq!(*p, 92);
    /// *p = 44;
    /// assert_eq!(*lazy, 44);
    /// ```
    #[inline]
    #[stable(feature = "lazy_get", since = "1.94.0")]
    pub fn force_mut(this: &mut LazyLock<T, F>) -> &mut T {
        #[cold]
        /// # <a id="safety"></a>安全要求
        /// 只能在状态是 `Incomplete` 时调用。
        unsafe fn really_init_mut<T, F: FnOnce() -> T>(this: &mut LazyLock<T, F>) -> &mut T {
            struct PoisonOnPanic<'a, T, F>(&'a mut LazyLock<T, F>);
            impl<T, F> Drop for PoisonOnPanic<'_, T, F> {
                #[inline]
                fn drop(&mut self) {
                    self.0.once.set_state(OnceExclusiveState::Poisoned);
                }
            }

            // SAFETY: We always poison if the initializer panics (then we never check the data),
            // or set the data on success.
            let f = unsafe { ManuallyDrop::take(&mut this.data.get_mut().f) };
            // INVARIANT: Initiated from mutable reference, don't drop because we read it.
            let guard = PoisonOnPanic(this);
            let data = f();
            guard.0.data.get_mut().value = ManuallyDrop::new(data);
            guard.0.once.set_state(OnceExclusiveState::Complete);
            core::mem::forget(guard);
            // SAFETY: We put the value there above.
            unsafe { LazyLock::get_unchecked_mut(this) }
        }

        let state = this.once.state();
        match state {
            OnceExclusiveState::Poisoned => panic_poisoned(),
            // SAFETY: The `Once` states we completed the initialization.
            OnceExclusiveState::Complete => unsafe { LazyLock::get_unchecked_mut(this) },
            // SAFETY: The state is `Incomplete`.
            OnceExclusiveState::Incomplete => unsafe { really_init_mut(this) },
        }
    }

    /// 强制求值这个惰性值，并返回指向
    /// 结果的一个引用。这和 `Deref` 实现是等价的，只是更显式。
    ///
    /// 如果另一个初始化
    /// 过程正在运行，这个方法会阻塞调用它的线程。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果初始化闭包（传给 [`new()`] 方法的那个）panic 了，
    /// 这个 panic 会被传播给调用者，锁会被毒化。这会让之后所有
    /// 对这把锁的访问（通过 [`force()`] 或解引用）都 panic。
    ///
    /// [`new()`]: LazyLock::new
    /// [`force()`]: LazyLock::force
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::LazyLock;
    ///
    /// let lazy = LazyLock::new(|| 92);
    ///
    /// assert_eq!(LazyLock::force(&lazy), &92);
    /// assert_eq!(&*lazy, &92);
    /// ```
    #[inline]
    #[stable(feature = "lazy_cell", since = "1.80.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn force(this: &LazyLock<T, F>) -> &T {
        this.once.call_once_force(|state| {
            if state.is_poisoned() {
                panic_poisoned();
            }

            // SAFETY: `call_once` only runs this closure once, ever.
            let data = unsafe { &mut *this.data.get() };
            let f = unsafe { ManuallyDrop::take(&mut data.f) };
            let value = f();
            data.value = ManuallyDrop::new(value);
        });

        // SAFETY:
        // There are four possible scenarios:
        // * the closure was called and initialized `value`.
        // * the closure was called and panicked, so this point is never reached.
        // * the closure was not called, but a previous call initialized `value`.
        // * the closure was not called because the Once is poisoned, which we handled above.
        // So `value` has definitely been initialized and will not be modified again.
        unsafe { LazyLock::get_unchecked(this) }
    }
}

impl<T, F> LazyLock<T, F> {
    /// 如果已经初始化了，就返回指向值的可变引用。否则（如果没有
    /// 初始化或者被毒化了），返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::LazyLock;
    ///
    /// let mut lazy = LazyLock::new(|| 92);
    ///
    /// assert_eq!(LazyLock::get_mut(&mut lazy), None);
    /// let _ = LazyLock::force(&lazy);
    /// *LazyLock::get_mut(&mut lazy).unwrap() = 44;
    /// assert_eq!(*lazy, 44);
    /// ```
    #[inline]
    #[stable(feature = "lazy_get", since = "1.94.0")]
    pub fn get_mut(this: &mut LazyLock<T, F>) -> Option<&mut T> {
        // `state()` does not perform an atomic load, so prefer it over `is_complete()`.
        let state = this.once.state();
        match state {
            // SAFETY:
            // The closure has been run successfully, so `value` has been initialized.
            OnceExclusiveState::Complete => Some(unsafe { LazyLock::get_unchecked_mut(this) }),
            _ => None,
        }
    }

    /// 如果已经初始化了，就返回指向值的引用。否则（如果没有初始化或者被毒化了），
    /// 返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::LazyLock;
    ///
    /// let lazy = LazyLock::new(|| 92);
    ///
    /// assert_eq!(LazyLock::get(&lazy), None);
    /// let _ = LazyLock::force(&lazy);
    /// assert_eq!(LazyLock::get(&lazy), Some(&92));
    /// ```
    #[inline]
    #[stable(feature = "lazy_get", since = "1.94.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn get(this: &LazyLock<T, F>) -> Option<&T> {
        if this.once.is_completed() {
            // SAFETY:
            // The closure has been run successfully, so `value` has been initialized
            // and will not be modified again.
            Some(unsafe { LazyLock::get_unchecked(this) })
        } else {
            None
        }
    }

    /// 返回一个指向存储在 `LazyLock` 里的值的共享引用，
    /// 不检查它是否已经被初始化。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 在调用这个函数之前，这个惰性值必须已经被初始化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(once_lazy_lock_get_unchecked)]
    ///
    /// use std::sync::LazyLock;
    ///
    /// let lazy = LazyLock::new(|| 42);
    ///
    /// // Initialize the lazy.
    /// let _ = &*lazy;
    ///
    /// let value = unsafe { LazyLock::get_unchecked(&lazy) };
    /// assert_eq!(*value, 42);
    /// ```
    #[inline]
    #[unstable(feature = "once_lazy_lock_get_unchecked", issue = "162716")]
    pub unsafe fn get_unchecked(this: &LazyLock<T, F>) -> &T {
        debug_assert!(this.once.is_completed());
        unsafe { &(*this.data.get()).value }
    }

    /// 返回一个指向存储在 `LazyLock` 里的值的可变引用，
    /// 不检查它是否已经被初始化。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 在调用这个函数之前，这个惰性值必须已经被初始化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(once_lazy_lock_get_unchecked)]
    ///
    /// use std::sync::LazyLock;
    ///
    /// let mut lazy = LazyLock::new(|| 42);
    ///
    /// // Initialize the lazy.
    /// let _ = &*lazy;
    ///
    /// let value = unsafe { LazyLock::get_unchecked_mut(&mut lazy) };
    /// *value = 100;
    ///
    /// assert_eq!(*lazy, 100);
    /// ```
    #[inline]
    #[unstable(feature = "once_lazy_lock_get_unchecked", issue = "162716")]
    pub unsafe fn get_unchecked_mut(this: &mut LazyLock<T, F>) -> &mut T {
        debug_assert!(this.once.is_completed());
        unsafe { &mut this.data.get_mut().value }
    }
}

#[stable(feature = "lazy_cell", since = "1.80.0")]
impl<T, F> Drop for LazyLock<T, F> {
    fn drop(&mut self) {
        match self.once.state() {
            OnceExclusiveState::Incomplete => unsafe {
                ManuallyDrop::drop(&mut self.data.get_mut().f)
            },
            OnceExclusiveState::Complete => unsafe {
                ManuallyDrop::drop(&mut self.data.get_mut().value)
            },
            OnceExclusiveState::Poisoned => {}
        }
    }
}

#[stable(feature = "lazy_cell", since = "1.80.0")]
impl<T, F: FnOnce() -> T> Deref for LazyLock<T, F> {
    type Target = T;

    /// 解引用这个值。
    ///
    /// 如果另一个初始化
    /// 过程正在运行，这个方法会阻塞调用它的线程。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果初始化闭包（传给 [`new()`] 方法的那个）panic 了，
    /// 这个 panic 会被传播给调用者，锁会被毒化。这会让之后所有
    /// 对这把锁的访问（通过 [`force()`] 或解引用）都 panic。
    ///
    /// [`new()`]: LazyLock::new
    /// [`force()`]: LazyLock::force
    #[inline]
    fn deref(&self) -> &T {
        LazyLock::force(self)
    }
}

#[stable(feature = "lazy_deref_mut", since = "1.89.0")]
impl<T, F: FnOnce() -> T> DerefMut for LazyLock<T, F> {
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果初始化闭包（传给 [`new()`] 方法的那个）panic 了，
    /// 这个 panic 会被传播给调用者，锁会被毒化。这会让之后所有
    /// 对这把锁的访问（通过 [`force()`] 或解引用）都 panic。
    ///
    /// [`new()`]: LazyLock::new
    /// [`force()`]: LazyLock::force
    #[inline]
    fn deref_mut(&mut self) -> &mut T {
        LazyLock::force_mut(self)
    }
}

#[stable(feature = "lazy_cell", since = "1.80.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<T: Default> Default for LazyLock<T> {
    /// 用 `Default` 作为初始化函数，创建一个新的惰性值。
    #[inline]
    fn default() -> LazyLock<T> {
        LazyLock::new(T::default)
    }
}

#[stable(feature = "lazy_cell", since = "1.80.0")]
impl<T: fmt::Debug, F> fmt::Debug for LazyLock<T, F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_tuple("LazyLock");
        match LazyLock::get(self) {
            Some(v) => d.field(v),
            None => d.field(&format_args!("<uninit>")),
        };
        d.finish()
    }
}

#[stable(feature = "from_wrapper_impls", since = "1.96.0")]
impl<T, F> From<T> for LazyLock<T, F> {
    /// 构造一个 `LazyLock`，它一开始就已经
    /// 用提供的值初始化好了。
    #[inline]
    fn from(value: T) -> Self {
        LazyLock {
            once: Once::new_complete(),
            data: UnsafeCell::new(Data { value: ManuallyDrop::new(value) }),
        }
    }
}

#[cold]
#[inline(never)]
fn panic_poisoned() -> ! {
    panic!("LazyLock instance has previously been poisoned")
}

// We never create a `&F` from a `&LazyLock<T, F>` so it is fine
// to not impl `Sync` for `F`.
#[stable(feature = "lazy_cell", since = "1.80.0")]
unsafe impl<T: Sync + Send, F: Send> Sync for LazyLock<T, F> {}
// auto-derived `Send` impl is OK.

#[stable(feature = "lazy_cell", since = "1.80.0")]
impl<T: RefUnwindSafe + UnwindSafe, F: UnwindSafe> RefUnwindSafe for LazyLock<T, F> {}
#[stable(feature = "lazy_cell", since = "1.80.0")]
impl<T: UnwindSafe, F: UnwindSafe> UnwindSafe for LazyLock<T, F> {}
