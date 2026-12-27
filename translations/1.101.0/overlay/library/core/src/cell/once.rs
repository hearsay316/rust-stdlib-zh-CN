use crate::cell::UnsafeCell;
use crate::{fmt, mem};

/// 这是一个通常只能写入一次的单元。
///
/// 从中取得指向内部值的共享引用 `&T` 时，不必复制或替换这个值
/// （和 [`Cell`] 不同），也不必在程序运行时检查借用（和 [`RefCell`] 不同）。不过，
/// 除非持有单元本身的可变引用（可读写的引用），否则只能得到不可变引用。
/// 同样，只有通过这样的可变引用，才能重新初始化这个单元。
///
/// 你可以把 `OnceCell` 看成是对未初始化数据的一层安全封装：
/// 一写入值，数据就完成了初始化。
///
/// 如果需要线程安全（多个线程同时使用也符合安全规则）的版本，请看 [`std::sync::OnceLock`]。
///
/// [`RefCell`]: crate::cell::RefCell
/// [`Cell`]: crate::cell::Cell
/// [`std::sync::OnceLock`]: ../../std/sync/struct.OnceLock.html
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::cell::OnceCell;
///
/// let cell = OnceCell::new();
/// assert!(cell.get().is_none());
///
/// let value: &String = cell.get_or_init(|| {
///     "Hello, World!".to_string()
/// });
/// assert_eq!(value, "Hello, World!");
/// assert!(cell.get().is_some());
/// ```
#[stable(feature = "once_cell", since = "1.70.0")]
pub struct OnceCell<#[rustc_assert_variance(invariant)] T> {
    // Invariant: written to at most once.
    inner: UnsafeCell<Option<T>>,
}

impl<T> OnceCell<T> {
    /// 创建一个新的未初始化单元。
    #[inline]
    #[must_use]
    #[stable(feature = "once_cell", since = "1.70.0")]
    #[rustc_const_stable(feature = "once_cell", since = "1.70.0")]
    pub const fn new() -> OnceCell<T> {
        OnceCell { inner: UnsafeCell::new(None) }
    }

    /// 创建一个新的已初始化单元。
    ///
    /// 效果和 `OnceCell::from(value)` 相同。不同之处在于：
    /// 它能在常量上下文（要求在编译时求值的位置）中使用，而 `From` 的实现不能。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(once_cell_new_init)]
    /// use std::cell::OnceCell;
    ///
    /// const CELL: OnceCell<i32> = OnceCell::new_init(1);
    /// assert_eq!(CELL.get(), Some(&1));
    ///
    /// let cell = OnceCell::new_init(String::from("kitty"));
    /// assert_eq!(cell.set(String::from("puppy")), Err(String::from("puppy")));
    /// assert_eq!(cell.get(), Some(&"kitty".to_string()));
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "once_cell_new_init", issue = "159859")]
    pub const fn new_init(init_value: T) -> OnceCell<T> {
        OnceCell { inner: UnsafeCell::new(Some(init_value)) }
    }

    /// 获取指向内部值的引用。
    ///
    /// 如果单元还未初始化（未设好初值），返回 `None`。
    #[inline]
    #[stable(feature = "once_cell", since = "1.70.0")]
    pub fn get(&self) -> Option<&T> {
        // SAFETY: Safe due to `inner`'s invariant
        unsafe { &*self.inner.get() }.as_ref()
    }

    /// 获取指向内部值的可变引用（可读写的引用）。
    ///
    /// 如果单元还未初始化（未设好初值），返回 `None`。
    #[inline]
    #[stable(feature = "once_cell", since = "1.70.0")]
    pub fn get_mut(&mut self) -> Option<&mut T> {
        self.inner.get_mut().as_mut()
    }

    /// 用 `value` 初始化这个单元的内容。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果单元还未初始化，此方法返回 `Ok(())`；
    /// 如果已经初始化，就返回 `Err(value)`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::OnceCell;
    ///
    /// let cell = OnceCell::new();
    /// assert!(cell.get().is_none());
    ///
    /// assert_eq!(cell.set(92), Ok(()));
    /// assert_eq!(cell.set(62), Err(62));
    ///
    /// assert!(cell.get().is_some());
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

    /// 如果单元还未初始化（未设好初值），就用 `value` 初始化它，
    /// 然后返回对其中值的引用。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果单元还未初始化，此方法返回 `Ok(&value)`；
    /// 如果已经初始化，就返回 `Err((&current_value, value))`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(once_cell_try_insert)]
    ///
    /// use std::cell::OnceCell;
    ///
    /// let cell = OnceCell::new();
    /// assert!(cell.get().is_none());
    ///
    /// assert_eq!(cell.try_insert(92), Ok(&92));
    /// assert_eq!(cell.try_insert(62), Err((&92, 62)));
    ///
    /// assert!(cell.get().is_some());
    /// ```
    #[inline]
    #[unstable(feature = "once_cell_try_insert", issue = "116693")]
    #[lint::should_not_be_called_on_const_items]
    pub fn try_insert(&self, value: T) -> Result<&T, (&T, T)> {
        if let Some(old) = self.get() {
            return Err((old, value));
        }

        // SAFETY: This is the only place where we set the slot, no races
        // due to reentrancy/concurrency are possible, and we've
        // checked that slot is currently `None`, so this write
        // maintains the `inner`'s invariant.
        let slot = unsafe { &mut *self.inner.get() };
        Ok(slot.insert(value))
    }

    /// 获取单元里的值。必要时，用 `f()` 初始化它，
    /// 也就是在单元还没有初值时先设好初值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `f()` 触发panic（中断正常执行），panic会传给调用者，
    /// 单元仍是未初始化状态。
    ///
    /// 不能从 `f` 内部重入初始化（在这次初始化还没结束时，再次初始化同一个单元）。
    /// 这样做会触发panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::OnceCell;
    ///
    /// let cell = OnceCell::new();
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

    /// 获取指向单元内部值的可变引用（可读写的引用）。
    /// 如果单元还未初始化（未设好初值），就用 `f()` 初始化它。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `f()` 触发panic（中断正常执行），panic会传给调用者，
    /// 单元仍是未初始化状态。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::OnceCell;
    ///
    /// let mut cell = OnceCell::new();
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

    /// 获取单元里的值。如果还未初始化（未设好初值），就用 `f()` 初始化它。
    /// 如果单元还未初始化，
    /// 而 `f()` 执行失败，则返回错误。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `f()` 触发panic（中断正常执行），panic会传给调用者，
    /// 单元仍是未初始化状态。
    ///
    /// 不能从 `f` 内部重入初始化（在这次初始化还没结束时，再次初始化同一个单元）。
    /// 这样做会触发panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(once_cell_try)]
    ///
    /// use std::cell::OnceCell;
    ///
    /// let cell = OnceCell::new();
    /// assert_eq!(cell.get_or_try_init(|| Err(())), Err(()));
    /// assert!(cell.get().is_none());
    /// let value = cell.get_or_try_init(|| -> Result<i32, ()> {
    ///     Ok(92)
    /// });
    /// assert_eq!(value, Ok(&92));
    /// assert_eq!(cell.get(), Some(&92))
    /// ```
    #[unstable(feature = "once_cell_try", issue = "109737")]
    #[lint::should_not_be_called_on_const_items]
    pub fn get_or_try_init<F, E>(&self, f: F) -> Result<&T, E>
    where
        F: FnOnce() -> Result<T, E>,
    {
        if let Some(val) = self.get() {
            return Ok(val);
        }
        self.try_init(f)
    }

    /// 获取指向单元内部值的可变引用（可读写的引用）。
    /// 如果单元还未初始化（未设好初值），就用 `f()` 初始化它。如果单元还未初始化，
    /// 而 `f()` 执行失败，则返回错误。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `f()` 触发panic（中断正常执行），panic会传给调用者，
    /// 单元仍是未初始化状态。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(once_cell_try)]
    ///
    /// use std::cell::OnceCell;
    ///
    /// let mut cell: OnceCell<u32> = OnceCell::new();
    ///
    /// // Failed attempts to initialize the cell do not change its contents
    /// assert!(cell.get_mut_or_try_init(|| "not a number!".parse()).is_err());
    /// assert!(cell.get().is_none());
    ///
    /// let value = cell.get_mut_or_try_init(|| "1234".parse());
    /// assert_eq!(value, Ok(&mut 1234));
    ///
    /// let Ok(value) = value else { return; };
    /// *value += 2;
    /// assert_eq!(cell.get(), Some(&1236))
    /// ```
    #[unstable(feature = "once_cell_try", issue = "109737")]
    pub fn get_mut_or_try_init<F, E>(&mut self, f: F) -> Result<&mut T, E>
    where
        F: FnOnce() -> Result<T, E>,
    {
        if self.get().is_none() {
            self.try_init(f)?;
        }
        Ok(self.get_mut().unwrap())
    }

    // Avoid inlining the initialization closure into the common path that fetches
    // the already initialized value
    #[cold]
    fn try_init<F, E>(&self, f: F) -> Result<&T, E>
    where
        F: FnOnce() -> Result<T, E>,
    {
        let val = f()?;
        // Note that *some* forms of reentrant initialization might lead to
        // UB (see `reentrant_init` test). I believe that just removing this
        // `panic`, while keeping `try_insert` would be sound, but it seems
        // better to panic, rather than to silently use an old value.
        if let Ok(val) = self.try_insert(val) { Ok(val) } else { panic!("reentrant init") }
    }

    /// 消耗这个单元（取出后不能再用原单元），并返回里面的值。
    ///
    /// 如果单元还未初始化（未设好初值），返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::OnceCell;
    ///
    /// let cell: OnceCell<String> = OnceCell::new();
    /// assert_eq!(cell.into_inner(), None);
    ///
    /// let cell = OnceCell::new();
    /// let _ = cell.set("hello".to_owned());
    /// assert_eq!(cell.into_inner(), Some("hello".to_owned()));
    /// ```
    #[inline]
    #[stable(feature = "once_cell", since = "1.70.0")]
    #[rustc_const_stable(feature = "const_cell_into_inner", since = "1.83.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    pub const fn into_inner(self) -> Option<T> {
        // Because `into_inner` takes `self` by value, the compiler statically verifies
        // that it is not currently borrowed. So it is safe to move out `Option<T>`.
        self.inner.into_inner()
    }

    /// 从这个 `OnceCell` 取出值，让它回到未初始化状态。
    ///
    /// 如果 `OnceCell` 还未初始化，不做任何改动，直接返回 `None`。
    ///
    /// 这个操作要求持有可变引用（可以独占读写的引用），以此保证安全。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::OnceCell;
    ///
    /// let mut cell: OnceCell<String> = OnceCell::new();
    /// assert_eq!(cell.take(), None);
    ///
    /// let mut cell = OnceCell::new();
    /// let _ = cell.set("hello".to_owned());
    /// assert_eq!(cell.take(), Some("hello".to_owned()));
    /// assert_eq!(cell.get(), None);
    /// ```
    #[inline]
    #[stable(feature = "once_cell", since = "1.70.0")]
    pub fn take(&mut self) -> Option<T> {
        mem::take(self).into_inner()
    }
}

#[stable(feature = "once_cell", since = "1.70.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<T> Default for OnceCell<T> {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

#[stable(feature = "once_cell", since = "1.70.0")]
impl<T: fmt::Debug> fmt::Debug for OnceCell<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut d = f.debug_tuple("OnceCell");
        match self.get() {
            Some(v) => d.field(v),
            None => d.field(&format_args!("<uninit>")),
        };
        d.finish()
    }
}

#[stable(feature = "once_cell", since = "1.70.0")]
impl<T: Clone> Clone for OnceCell<T> {
    #[inline]
    fn clone(&self) -> OnceCell<T> {
        match self.get() {
            Some(value) => OnceCell::from(value.clone()),
            None => OnceCell::new(),
        }
    }
}

#[stable(feature = "once_cell", since = "1.70.0")]
impl<T: PartialEq> PartialEq for OnceCell<T> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.get() == other.get()
    }
}

#[stable(feature = "once_cell", since = "1.70.0")]
impl<T: Eq> Eq for OnceCell<T> {}

#[stable(feature = "once_cell", since = "1.70.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<T> for OnceCell<T> {
    /// 创建一个新的 `OnceCell<T>`，一开始就包含给定的 `value`。
    #[inline]
    fn from(value: T) -> Self {
        OnceCell { inner: UnsafeCell::new(Some(value)) }
    }
}

// Just like for `Cell<T>` this isn't needed, but results in nicer error messages.
#[stable(feature = "once_cell", since = "1.70.0")]
impl<T> !Sync for OnceCell<T> {}
