use super::once::OnceExclusiveState;
use crate::cell::UnsafeCell;
use crate::fmt;
use crate::marker::PhantomData;
use crate::mem::MaybeUninit;
use crate::panic::{RefUnwindSafe, UnwindSafe};
use crate::sync::Once;

/// 一种同步原语，名义上只能被写入一次。
///
/// 这个类型是线程安全的 [`OnceCell`]，可以用在静态变量里。
/// 在很多简单的情况下，你可以改用 [`LazyLock<T, F>`]，用更少的努力获得这个类型的好处：
/// `LazyLock<T, F>` “看起来就像” `&T`，因为它在解引用时用 `F` 进行初始化！
/// OnceLock 的用武之地在于 LazyLock 太简单、应付不了的场合，因为 LazyLock
/// 在你调用 [`LazyLock::new(|| ...)`] 之后，不允许再给它的函数传入额外的输入。
///
/// `OnceLock` 可以看作是对未初始化数据的一种安全抽象，这些数据一旦被写入，
/// 就变成已初始化的了。
///
/// 和 [`Mutex`](crate::sync::Mutex) 不同，`OnceLock` 在发生 panic 时永远不会被毒化。
///
/// [`OnceCell`]: crate::cell::OnceCell
/// [`LazyLock<T, F>`]: crate::sync::LazyLock
/// [`LazyLock::new(|| ...)`]: crate::sync::LazyLock::new
///
/// # <a id="examples"></a>示例
///
/// 在另一个线程里往一个 `OnceLock` 写入：
///
/// ```
/// use std::sync::OnceLock;
///
/// static CELL: OnceLock<usize> = OnceLock::new();
///
/// // `OnceLock` has not been written to yet.
/// assert!(CELL.get().is_none());
///
/// // Spawn a thread and write to `OnceLock`.
/// std::thread::spawn(|| {
///     let value = CELL.get_or_init(|| 12345);
///     assert_eq!(value, &12345);
/// })
/// .join()
/// .unwrap();
///
/// // `OnceLock` now contains the value.
/// assert_eq!(
///     CELL.get(),
///     Some(&12345),
/// );
/// ```
///
/// 你可以用 `OnceLock` 来实现一个需要“只追加”逻辑的类型：
///
/// ```
/// use std::sync::{OnceLock, atomic::{AtomicU32, Ordering}};
/// use std::thread;
///
/// struct OnceList<T> {
///     data: OnceLock<T>,
///     next: OnceLock<Box<OnceList<T>>>,
/// }
/// impl<T> OnceList<T> {
///     const fn new() -> OnceList<T> {
///         OnceList { data: OnceLock::new(), next: OnceLock::new() }
///     }
///     fn push(&self, value: T) {
///         // FIXME: this impl is concise, but is also slow for long lists or many threads.
///         // as an exercise, consider how you might improve on it while preserving the behavior
///         if let Err(value) = self.data.set(value) {
///             let next = self.next.get_or_init(|| Box::new(OnceList::new()));
///             next.push(value)
///         };
///     }
///     fn contains(&self, example: &T) -> bool
///     where
///         T: PartialEq,
///     {
///         self.data.get().map(|item| item == example).filter(|v| *v).unwrap_or_else(|| {
///             self.next.get().map(|next| next.contains(example)).unwrap_or(false)
///         })
///     }
/// }
///
/// // Let's exercise this new Sync append-only list by doing a little counting
/// static LIST: OnceList<u32> = OnceList::new();
/// static COUNTER: AtomicU32 = AtomicU32::new(0);
///
/// # const LEN: u32 = if cfg!(miri) { 50 } else { 1000 };
/// # /*
/// const LEN: u32 = 1000;
/// # */
/// thread::scope(|s| {
///     for _ in 0..thread::available_parallelism().unwrap().get() {
///         s.spawn(|| {
///             while let i @ 0..LEN = COUNTER.fetch_add(1, Ordering::Relaxed) {
///                 LIST.push(i);
///             }
///         });
///     }
/// });
///
/// for i in 0..LEN {
///     assert!(LIST.contains(&i));
/// }
///
/// ```
#[stable(feature = "once_cell", since = "1.70.0")]
pub struct OnceLock<#[rustc_assert_variance(invariant)] T> {
    // FIXME(nonpoison_once): switch to nonpoison version once it is available
    once: Once,
    // Whether or not the value is initialized is tracked by `once.is_completed()`.
    value: UnsafeCell<MaybeUninit<T>>,
    /// `PhantomData`，用来确保 dropck（丢弃检查）知道我们在自己的 Drop 实现里丢弃了 T。
    ///
    /// ```compile_fail,E0597
    /// use std::sync::OnceLock;
    ///
    /// struct A<'a>(&'a str);
    ///
    /// impl<'a> Drop for A<'a> {
    ///     fn drop(&mut self) {}
    /// }
    ///
    /// let cell = OnceLock::new();
    /// {
    ///     let s = String::new();
    ///     let _ = cell.set(A(&s));
    /// }
    /// ```
    _marker: PhantomData<T>,
}

impl<T> OnceLock<T> {
    /// 创建一个新的未初始化的单元。
    #[inline]
    #[must_use]
    #[stable(feature = "once_cell", since = "1.70.0")]
    #[rustc_const_stable(feature = "once_cell", since = "1.70.0")]
    pub const fn new() -> OnceLock<T> {
        OnceLock {
            once: Once::new(),
            value: UnsafeCell::new(MaybeUninit::uninit()),
            _marker: PhantomData,
        }
    }

    /// 创建一个新的已初始化的单元。
    ///
    /// 这等价于 `OnceLock::from(value)`，但它可以用在
    /// const 上下文里，而 `From` 实现不行。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(once_lock_new_init)]
    /// use std::sync::OnceLock;
    ///
    /// static CELL: OnceLock<i32> = OnceLock::new_init(1);
    ///
    /// assert_eq!(CELL.get(), Some(&1));
    ///
    /// // Already initialized, so this closure never runs.
    /// assert_eq!(CELL.get_or_init(|| panic!("Kaboom!")), &1);
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "once_lock_new_init", issue = "159860")]
    pub const fn new_init(init_value: T) -> OnceLock<T> {
        OnceLock {
            once: Once::new_complete(),
            value: UnsafeCell::new(MaybeUninit::new(init_value)),
            _marker: PhantomData,
        }
    }

    /// 获取指向底层值的引用。
    ///
    /// 如果这个单元没有初始化，或者正在初始化，就返回 `None`。
    /// 这个方法永远不会阻塞（停下来等待）。
    #[inline]
    #[stable(feature = "once_cell", since = "1.70.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn get(&self) -> Option<&T> {
        if self.initialized() {
            // Safe b/c checked initialized
            Some(unsafe { self.get_unchecked() })
        } else {
            None
        }
    }

    /// 获取指向底层值的可变引用。
    ///
    /// 如果这个单元没有初始化，就返回 `None`。
    ///
    /// 这个方法永远不会阻塞（停下来等待）。由于它是可变地借用 `OnceLock`，
    /// 所以从静态上保证了不存在任何对 `OnceLock` 的
    /// 活跃借用，包括来自其他线程的。
    #[inline]
    #[stable(feature = "once_cell", since = "1.70.0")]
    pub fn get_mut(&mut self) -> Option<&mut T> {
        if self.initialized_mut() {
            // Safe b/c checked initialized and we have a unique access
            Some(unsafe { self.get_unchecked_mut() })
        } else {
            None
        }
    }

    /// 阻塞（停下来等待）当前线程，直到这个单元被初始化。
    ///
    /// # <a id="example"></a>示例
    ///
    /// 等待另一个线程上的计算结束：
    /// ```rust
    /// use std::thread;
    /// use std::sync::OnceLock;
    ///
    /// let value = OnceLock::new();
    ///
    /// thread::scope(|s| {
    ///     s.spawn(|| value.set(1 + 1));
    ///
    ///     let result = value.wait();
    ///     assert_eq!(result, &2);
    /// })
    /// ```
    #[inline]
    #[stable(feature = "once_wait", since = "1.86.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn wait(&self) -> &T {
        self.once.wait_force();

        unsafe { self.get_unchecked() }
    }

    /// 把这个单元的内容初始化为 `value`。
    ///
    /// 如果另一个线程此刻正在尝试初始化这个单元，这个方法可能会阻塞（停下来等待）。保证
    /// 这个单元在 `set` 返回时含有一个值，但不一定是你传入的那个。
    ///
    /// 如果这个单元本来没有初始化，就返回 `Ok(())`；
    /// 如果它已经初始化了，就返回 `Err(value)`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::OnceLock;
    ///
    /// static CELL: OnceLock<i32> = OnceLock::new();
    ///
    /// fn main() {
    ///     assert!(CELL.get().is_none());
    ///
    ///     std::thread::spawn(|| {
    ///         assert_eq!(CELL.set(92), Ok(()));
    ///     }).join().unwrap();
    ///
    ///     assert_eq!(CELL.set(62), Err(62));
    ///     assert_eq!(CELL.get(), Some(&92));
    /// }
    /// ```
    #[inline]
    #[stable(feature = "once_cell", since = "1.70.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn set(&self, value: T) -> Result<(), T> {
        match self.try_insert(value) {
            Ok(_) => Ok(()),
            Err((_, value)) => Err(value),
        }
    }

    /// 如果这个单元还没有初始化，就把它的内容初始化为 `value`，
    /// 然后返回一个指向它的引用。
    ///
    /// 如果另一个线程此刻正在尝试初始化这个单元，这个方法可能会阻塞（停下来等待）。保证
    /// 这个单元在 `try_insert` 返回时含有一个值，但不一定是你传入的
    /// 那个。
    ///
    /// 如果这个单元本来没有初始化，就返回 `Ok(&value)`；
    /// 如果它已经初始化了，就返回 `Err((&current_value, value))`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(once_cell_try_insert)]
    ///
    /// use std::sync::OnceLock;
    ///
    /// static CELL: OnceLock<i32> = OnceLock::new();
    ///
    /// fn main() {
    ///     assert!(CELL.get().is_none());
    ///
    ///     std::thread::spawn(|| {
    ///         assert_eq!(CELL.try_insert(92), Ok(&92));
    ///     }).join().unwrap();
    ///
    ///     assert_eq!(CELL.try_insert(62), Err((&92, 62)));
    ///     assert_eq!(CELL.get(), Some(&92));
    /// }
    /// ```
    #[inline]
    #[unstable(feature = "once_cell_try_insert", issue = "116693")]
    #[lint::should_not_be_called_on_const_items]
    pub fn try_insert(&self, value: T) -> Result<&T, (&T, T)> {
        let mut value = Some(value);
        let res = self.get_or_init(|| value.take().unwrap());
        match value {
            None => Ok(res),
            Some(value) => Err((res, value)),
        }
    }

    /// 获取这个单元的内容，如果这个单元还没有初始化，就把它初始化为 `f()` 的结果，也就是说，只有在这个单元
    /// 原本没有初始化的时候才会执行初始化。
    ///
    /// 很多线程可以并发地调用 `get_or_init`，各自传入不同的
    /// 初始化函数，但保证只有一个函数
    /// 会被执行，前提是这个函数没有发生 panic。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `f()` 发生了 panic，这个 panic 会被传播给调用者，而这个单元
    /// 仍然保持未初始化。
    ///
    /// 在 `f` 里重入（再次进入同一个函数）来初始化这个单元是一种错误。
    /// 具体会发生什么并没有规定。目前的实现会死锁，但
    /// 将来这可能改成 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::OnceLock;
    ///
    /// let cell = OnceLock::new();
    /// let value = cell.get_or_init(|| 92);
    /// assert_eq!(value, &92);
    /// let value = cell.get_or_init(|| unreachable!());
    /// assert_eq!(value, &92);
    /// ```
    #[inline]
    #[stable(feature = "once_cell", since = "1.70.0")]
    #[lint::should_not_be_called_on_const_items]
    pub fn get_or_init<F>(&self, f: F) -> &T
    where
        F: FnOnce() -> T,
    {
        match self.get_or_try_init(|| Ok::<T, !>(f())) {
            Ok(val) => val,
        }
    }

    /// 获取这个单元内容的可变引用，如果这个单元还没有初始化，
    /// 就把它初始化为 `f()` 的结果。
    ///
    /// 这个方法永远不会阻塞（停下来等待）。由于它是可变地借用 `OnceLock`，
    /// 所以从静态上保证了不存在任何对 `OnceLock` 的
    /// 活跃借用，包括来自其他线程的。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `f()` 发生了 panic，这个 panic 会被传播给调用者，而这个单元
    /// 仍然保持未初始化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::OnceLock;
    ///
    /// let mut cell = OnceLock::new();
    /// let value = cell.get_mut_or_init(|| 92);
    /// assert_eq!(*value, 92);
    ///
    /// *value += 2;
    /// assert_eq!(*value, 94);
    ///
    /// let value = cell.get_mut_or_init(|| unreachable!());
    /// assert_eq!(*value, 94);
    /// ```
    #[inline]
    #[stable(feature = "once_cell_get_mut", since = "CURRENT_RUSTC_VERSION")]
    pub fn get_mut_or_init<F>(&mut self, f: F) -> &mut T
    where
        F: FnOnce() -> T,
    {
        match self.get_mut_or_try_init(|| Ok::<T, !>(f())) {
            Ok(val) => val,
        }
    }

    /// 获取这个单元的内容，如果这个单元还没有初始化，就把它初始化为 `f()` 的结果。
    /// 如果这个单元本来没有初始化，
    /// 而 `f()` 失败了，就会返回一个错误。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `f()` 发生了 panic，这个 panic 会被传播给调用者，
    /// 而这个单元仍然保持未初始化。
    ///
    /// 在 `f` 里重入（再次进入同一个函数）来初始化这个单元是一种错误。
    /// 具体会发生什么并没有规定。目前的实现
    /// 会死锁，但将来这可能改成 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(once_cell_try)]
    ///
    /// use std::sync::OnceLock;
    ///
    /// let cell = OnceLock::new();
    /// assert_eq!(cell.get_or_try_init(|| Err(())), Err(()));
    /// assert!(cell.get().is_none());
    /// let value = cell.get_or_try_init(|| -> Result<i32, ()> {
    ///     Ok(92)
    /// });
    /// assert_eq!(value, Ok(&92));
    /// assert_eq!(cell.get(), Some(&92))
    /// ```
    #[inline]
    #[unstable(feature = "once_cell_try", issue = "109737")]
    #[lint::should_not_be_called_on_const_items]
    pub fn get_or_try_init<F, E>(&self, f: F) -> Result<&T, E>
    where
        F: FnOnce() -> Result<T, E>,
    {
        // Fast path check
        // NOTE: We need to perform an acquire on the state in this method
        // in order to correctly synchronize `LazyLock::force`. This is
        // currently done by calling `self.get()`, which in turn calls
        // `self.initialized()`, which in turn performs the acquire.
        if let Some(value) = self.get() {
            return Ok(value);
        }
        self.initialize(f)?;

        // SAFETY: The inner value has been initialized
        Ok(unsafe { self.get_unchecked() })
    }

    /// 获取这个单元内容的可变引用，如果这个单元还没有初始化，
    /// 就把它初始化为 `f()` 的结果。如果这个单元本来没有初始化，
    /// 而 `f()` 失败了，就会返回一个错误。
    ///
    /// 这个方法永远不会阻塞（停下来等待）。由于它是可变地借用 `OnceLock`，
    /// 所以从静态上保证了不存在任何对 `OnceLock` 的
    /// 活跃借用，包括来自其他线程的。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `f()` 发生了 panic，这个 panic 会被传播给调用者，
    /// 而这个单元仍然保持未初始化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(once_cell_try)]
    ///
    /// use std::sync::OnceLock;
    ///
    /// let mut cell: OnceLock<u32> = OnceLock::new();
    ///
    /// // Failed attempts to initialize the cell do not change its contents
    /// assert!(cell.get_mut_or_try_init(|| "not a number!".parse()).is_err());
    /// assert!(cell.get().is_none());
    ///
    /// let value = cell.get_mut_or_try_init(|| "1234".parse());
    /// assert_eq!(value, Ok(&mut 1234));
    /// *value.unwrap() += 2;
    /// assert_eq!(cell.get(), Some(&1236))
    /// ```
    #[inline]
    #[unstable(feature = "once_cell_try", issue = "109737")]
    pub fn get_mut_or_try_init<F, E>(&mut self, f: F) -> Result<&mut T, E>
    where
        F: FnOnce() -> Result<T, E>,
    {
        if self.get_mut().is_none() {
            self.initialize(f)?;
        }

        // SAFETY: The inner value has been initialized
        Ok(unsafe { self.get_unchecked_mut() })
    }

    /// 消耗掉这个 `OnceLock`，返回它包着的值。如果这个单元
    /// 没有初始化，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::OnceLock;
    ///
    /// let cell: OnceLock<String> = OnceLock::new();
    /// assert_eq!(cell.into_inner(), None);
    ///
    /// let cell = OnceLock::new();
    /// cell.set("hello".to_string()).unwrap();
    /// assert_eq!(cell.into_inner(), Some("hello".to_string()));
    /// ```
    #[inline]
    #[stable(feature = "once_cell", since = "1.70.0")]
    pub fn into_inner(mut self) -> Option<T> {
        self.take()
    }

    /// 把值从这个 `OnceLock` 里取走，让它回到未初始化的状态。
    ///
    /// 如果这个 `OnceLock` 没有初始化，这个方法没有任何效果，并返回 `None`。
    ///
    /// 由于这个方法是可变地借用 `OnceLock`，所以从静态上保证了
    /// 不存在任何对 `OnceLock` 的活跃借用，包括来自其他线程的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::OnceLock;
    ///
    /// let mut cell: OnceLock<String> = OnceLock::new();
    /// assert_eq!(cell.take(), None);
    ///
    /// let mut cell = OnceLock::new();
    /// cell.set("hello".to_string()).unwrap();
    /// assert_eq!(cell.take(), Some("hello".to_string()));
    /// assert_eq!(cell.get(), None);
    /// ```
    #[inline]
    #[stable(feature = "once_cell", since = "1.70.0")]
    pub fn take(&mut self) -> Option<T> {
        if self.initialized_mut() {
            self.once = Once::new();
            // SAFETY: `self.value` is initialized and contains a valid `T`.
            // `self.once` is reset, so `initialized()` will be false again
            // which prevents the value from being read twice.
            unsafe { Some(self.value.get_mut().assume_init_read()) }
        } else {
            None
        }
    }

    #[inline]
    fn initialized(&self) -> bool {
        self.once.is_completed()
    }

    #[inline]
    fn initialized_mut(&mut self) -> bool {
        // `state()` does not perform an atomic load, so prefer it over `is_complete()`.
        let state = self.once.state();
        match state {
            OnceExclusiveState::Complete => true,
            _ => false,
        }
    }

    #[cold]
    #[optimize(size)]
    fn initialize<F, E>(&self, f: F) -> Result<(), E>
    where
        F: FnOnce() -> Result<T, E>,
    {
        let mut res: Result<(), E> = Ok(());
        let slot = &self.value;

        // Ignore poisoning from other threads
        // If another thread panics, then we'll be able to run our closure
        self.once.call_once_force(|p| {
            match f() {
                Ok(value) => {
                    unsafe { (&mut *slot.get()).write(value) };
                }
                Err(e) => {
                    res = Err(e);

                    // Treat the underlying `Once` as poisoned since we
                    // failed to initialize our value.
                    p.poison();
                }
            }
        });
        res
    }

    /// 返回一个指向 `OnceLock` 中的值的引用，
    /// 不检查它是否已经被初始化。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用这个函数之前，`OnceLock` 必须已经被初始化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(once_lazy_lock_get_unchecked)]
    ///
    /// use std::sync::OnceLock;
    ///
    /// let cell = OnceLock::new();
    /// cell.set(42).unwrap();
    ///
    /// let value = unsafe { cell.get_unchecked() };
    /// assert_eq!(*value, 42);
    /// ```
    #[inline]
    #[unstable(feature = "once_lazy_lock_get_unchecked", issue = "162716")]
    pub unsafe fn get_unchecked(&self) -> &T {
        debug_assert!(self.initialized());
        unsafe { (&*self.value.get()).assume_init_ref() }
    }

    /// 返回一个指向 `OnceLock` 中的值的可变引用，
    /// 不检查它是否已经被初始化。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用这个函数之前，`OnceLock` 必须已经被初始化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(once_lazy_lock_get_unchecked)]
    ///
    /// use std::sync::OnceLock;
    ///
    /// let mut cell = OnceLock::new();
    /// cell.set(42).unwrap();
    ///
    /// let value = unsafe { cell.get_unchecked_mut() };
    /// *value = 100;
    ///
    /// assert_eq!(*cell.get().unwrap(), 100);
    /// ```
    #[inline]
    #[unstable(feature = "once_lazy_lock_get_unchecked", issue = "162716")]
    pub unsafe fn get_unchecked_mut(&mut self) -> &mut T {
        debug_assert!(self.initialized_mut());
        unsafe { self.value.get_mut().assume_init_mut() }
    }
}

// Why do we need `T: Send`?
// Thread A creates a `OnceLock` and shares it with
// scoped thread B, which fills the cell, which is
// then destroyed by A. That is, destructor observes
// a sent value.
#[stable(feature = "once_cell", since = "1.70.0")]
unsafe impl<T: Sync + Send> Sync for OnceLock<T> {}
#[stable(feature = "once_cell", since = "1.70.0")]
unsafe impl<T: Send> Send for OnceLock<T> {}

#[stable(feature = "once_cell", since = "1.70.0")]
impl<T: RefUnwindSafe + UnwindSafe> RefUnwindSafe for OnceLock<T> {}
#[stable(feature = "once_cell", since = "1.70.0")]
impl<T: UnwindSafe> UnwindSafe for OnceLock<T> {}

#[stable(feature = "once_cell", since = "1.70.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<T> Default for OnceLock<T> {
    /// 创建一个新的未初始化的单元。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// use std::sync::OnceLock;
    ///
    /// fn main() {
    ///     assert_eq!(OnceLock::<()>::new(), OnceLock::default());
    /// }
    /// ```
    #[inline]
    fn default() -> OnceLock<T> {
        OnceLock::new()
    }
}

#[stable(feature = "once_cell", since = "1.70.0")]
impl<T: fmt::Debug> fmt::Debug for OnceLock<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_tuple("OnceLock");
        match self.get() {
            Some(v) => d.field(v),
            None => d.field(&format_args!("<uninit>")),
        };
        d.finish()
    }
}

#[stable(feature = "once_cell", since = "1.70.0")]
impl<T: Clone> Clone for OnceLock<T> {
    #[inline]
    fn clone(&self) -> OnceLock<T> {
        self.get().cloned().map_or_default(Self::from)
    }
}

#[stable(feature = "once_cell", since = "1.70.0")]
impl<T> From<T> for OnceLock<T> {
    /// 创建一个新的单元，它的内容被设置为 `value`。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// use std::sync::OnceLock;
    ///
    /// # fn main() -> Result<(), i32> {
    /// let a = OnceLock::from(3);
    /// let b = OnceLock::new();
    /// b.set(3)?;
    /// assert_eq!(a, b);
    /// Ok(())
    /// # }
    /// ```
    #[inline]
    fn from(value: T) -> Self {
        OnceLock {
            once: Once::new_complete(),
            value: UnsafeCell::new(MaybeUninit::new(value)),
            _marker: PhantomData,
        }
    }
}

#[stable(feature = "once_cell", since = "1.70.0")]
impl<T: PartialEq> PartialEq for OnceLock<T> {
    /// 两个 `OnceLock` 的相等性。
    ///
    /// 如果两个 `OnceLock` 要么都含有值而且它们的
    /// 值相等，要么都不含值，那么它们就相等。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::OnceLock;
    ///
    /// let five = OnceLock::new();
    /// five.set(5).unwrap();
    ///
    /// let also_five = OnceLock::new();
    /// also_five.set(5).unwrap();
    ///
    /// assert!(five == also_five);
    ///
    /// assert!(OnceLock::<u32>::new() == OnceLock::<u32>::new());
    /// ```
    #[inline]
    fn eq(&self, other: &OnceLock<T>) -> bool {
        self.get() == other.get()
    }
}

#[stable(feature = "once_cell", since = "1.70.0")]
impl<T: Eq> Eq for OnceLock<T> {}

#[stable(feature = "once_cell", since = "1.70.0")]
unsafe impl<#[may_dangle] T> Drop for OnceLock<T> {
    #[inline]
    fn drop(&mut self) {
        if self.initialized_mut() {
            // SAFETY: The cell is initialized and being dropped, so it can't
            // be accessed again. We also don't touch the `T` other than
            // dropping it, which validates our usage of #[may_dangle].
            unsafe { self.value.get_mut().assume_init_drop() };
        }
    }
}
