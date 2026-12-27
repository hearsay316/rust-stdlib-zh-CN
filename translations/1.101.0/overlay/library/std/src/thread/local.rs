//! 线程本地存储

#![unstable(feature = "thread_local_internals", issue = "none")]

use crate::cell::{Cell, RefCell};
use crate::error::Error;
use crate::fmt;

/// 一个拥有其内容的线程本地存储（TLS）键。
///
/// 这个键使用目标平台上可用的最快实现。
/// 它用 [`thread_local!`] 宏来创建，最常用的
/// 方法是 [`with`]，另外还有一些辅助方法，让
/// 使用 [`Cell`] 类型更容易。
///
/// [`with`] 方法会给出一个指向所装值的引用，这个引用不能
/// 比当前线程活得更久，也不能逃出给定的闭包。
///
/// [`thread_local!`]: crate::thread_local
///
/// # <a id="initialization-and-destruction"></a>初始化与销毁
///
/// 初始化是在线程里第一次调用某个访问函数（例如
/// [`with`]）时动态进行的；而实现了 [`Drop`] 的值会在
/// 线程退出时被销毁。这里有一些和平台有关的注意事项，
/// 下面会逐一说明。
/// 注意，如果析构函数发生了 panic（程序报错并中止），整个进程都会被[中止][aborted]。
/// 在初始化需要分配内存的平台上，分配是
/// 直接通过 [`System`] 进行的，这样[全局分配器][global allocator]
/// 就可以使用线程本地存储了。
///
/// 一个 `LocalKey` 的初始化器不能递归（反复调用自己）依赖它自己。
/// 如果这样使用 `LocalKey`，在
/// 第一次调用 `with` 时可能会导致 panic（程序报错并中止）、程序中止或者无限递归。
///
/// [`System`]: crate::alloc::System
/// [global allocator]: crate::alloc
/// [aborted]: crate::process::abort
///
/// # <a id="single-thread-synchronization"></a>单线程内的同步
///
/// 虽然不会和其他线程发生数据竞争（多个线程同时改同一份数据），但在调用栈的不同
/// 位置上，仍然有可能同时拿到多个指向这份线程本地数据的
/// 引用。因为这个原因，只能拿到共享引用（`&T`）。
///
/// 为了允许拿到独占的可变引用（`&mut T`），通常会使用
/// [`Cell`] 或 [`RefCell`]（它具体是怎么起作用的，请看 [`std::cell`]，那里有
/// 更多信息）。为了让这件事更容易，还有专门
/// 为 [`LocalKey<Cell<T>>`] 和 [`LocalKey<RefCell<T>>`] 提供的实现。
///
/// [`std::cell`]: `crate::cell`
/// [`LocalKey<Cell<T>>`]: struct.LocalKey.html#impl-LocalKey<Cell<T>>
/// [`LocalKey<RefCell<T>>`]: struct.LocalKey.html#impl-LocalKey<RefCell<T>>
///
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::cell::Cell;
/// use std::thread;
///
/// // explicit `const {}` block enables more efficient initialization
/// thread_local!(static FOO: Cell<u32> = const { Cell::new(1) });
///
/// assert_eq!(FOO.get(), 1);
/// FOO.set(2);
///
/// // each thread starts out with the initial value of 1
/// let t = thread::spawn(move || {
///     assert_eq!(FOO.get(), 1);
///     FOO.set(3);
/// });
///
/// // wait for the thread to complete and bail out on panic
/// t.join().unwrap();
///
/// // we retain our original value of 2 despite the child thread
/// assert_eq!(FOO.get(), 2);
/// ```
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 注意，Rust 会“尽最大努力”确保存放在线程本地存储里的各个类型的析构函数都被运行，
/// 但并不是所有平台都能保证
/// 线程本地存储里所有类型的析构函数都一定会被运行。举个
/// 例子，下面是一些已知的例外情况，这些情况下析构函数不会被运行：
///
/// 1. 在 Unix 系统上，如果使用的是基于 pthread 的 TLS，那么
///    主线程退出时，它的 TLS 值的析构函数不会被运行。注意，
///    主线程退出之后，整个应用程序也会立即退出。
/// 2. 在所有平台上，TLS 都有可能在销毁阶段重新初始化其他的 TLS 槽位。
///    有些平台保证这种情况不会
///    无限发生下去：它们禁止重新初始化任何已经被
///    销毁的槽位；但并不是所有平台都有这道防护。没有这道
///    防护的平台通常会有一个人为设定的上限，超过这个上限之后就不再
///    运行任何析构函数。
/// 3. 在 Windows 系统上，进程退出时，TLS 析构函数可能只会在
///    导致进程退出的那个线程上运行。这是因为
///    其他线程可能是被强行终止的。
///
///    如果一个线程在[被转换成纤程（fiber）][converted into a fiber]的状态下退出，TLS 析构函数可能会被漏掉（leak，不会被运行）；
///    或者，如果 Rust 的 TLS 析构支持是在纤程里运行时才第一次被用到，也可能被漏掉。
///
///    如果一个进程加载了 Rust 的 `cdylib`，它不能让 Rust 的 TLS 析构支持
///    在进程关闭期间才第一次被初始化。
///
///    动态卸载一个 Rust 的 `cdylib` 时，还没运行的 TLS 析构函数可能会在
///    卸载过程中运行，也可能会被漏掉。
///
/// [converted into a fiber]: https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-convertthreadtofiber
/// [loader lock]: https://docs.microsoft.com/en-us/windows/win32/dlls/dynamic-link-library-best-practices
/// [`with`]: LocalKey::with
#[cfg_attr(not(test), rustc_diagnostic_item = "LocalKey")]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct LocalKey<T: 'static> {
    // This outer `LocalKey<T>` type is what's going to be stored in statics,
    // but actual data inside will sometimes be tagged with #[thread_local].
    // It's not valid for a true static to reference a #[thread_local] static,
    // so we get around that by exposing an accessor through a layer of function
    // indirection (this thunk).
    //
    // Note that the thunk is itself unsafe because the returned lifetime of the
    // slot where data lives, `'static`, is not actually valid. The lifetime
    // here is actually slightly shorter than the currently running thread!
    //
    // Although this is an extra layer of indirection, it should in theory be
    // trivially devirtualizable by LLVM because the value of `inner` never
    // changes and the constant should be readonly within a crate. This mainly
    // only runs into problems when TLS statics are exported across crates.
    //
    // The argument of the function, `init`, can be used to initialize the key for the current
    // thread: if it is not yet initialized, and if the argument is `Some(&mut Some(val))`, the
    // inner `val` should be `take`en out and used as the initial value instead of the default.
    // Also, in that case `inner` *must not* panic. However, it is okay (but potentially
    // inefficient) for `inner` to ignore `init` and use a default value as long as that is
    // guaranteed not to panic.
    inner: fn(/* init */ Option<&mut Option<T>>) -> *const T,
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl<T: 'static> fmt::Debug for LocalKey<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocalKey").finish_non_exhaustive()
    }
}

#[doc(hidden)]
#[allow_internal_unstable(thread_local_internals)]
#[unstable(feature = "thread_local_internals", issue = "none")]
#[rustc_macro_transparency = "semiopaque"]
pub macro thread_local_process_attrs {

    // Parse `cfg_attr` to figure out whether it's a `rustc_align_static`.
    // Each `cfg_attr` can have zero or more attributes on the RHS, and can be nested.

    // finished parsing the `cfg_attr`, it had no `rustc_align_static`
    (
        [] [$(#[$($prev_other_attrs:tt)*])*];
        @processing_cfg_attr { pred: ($($predicate:tt)*), rhs: [] };
        [$($prev_align_attrs_ret:tt)*] [$($prev_other_attrs_ret:tt)*];
        $($rest:tt)*
    ) => (
        $crate::thread::local_impl::thread_local_process_attrs!(
            [$($prev_align_attrs_ret)*] [$($prev_other_attrs_ret)* #[cfg_attr($($predicate)*, $($($prev_other_attrs)*),*)]];
            $($rest)*
        );
    ),

    // finished parsing the `cfg_attr`, it had nothing but `rustc_align_static`
    (
        [$(#[$($prev_align_attrs:tt)*])+] [];
        @processing_cfg_attr { pred: ($($predicate:tt)*), rhs: [] };
        [$($prev_align_attrs_ret:tt)*] [$($prev_other_attrs_ret:tt)*];
        $($rest:tt)*
    ) => (
        $crate::thread::local_impl::thread_local_process_attrs!(
            [$($prev_align_attrs_ret)*  #[cfg_attr($($predicate)*, $($($prev_align_attrs)*),+)]] [$($prev_other_attrs_ret)*];
            $($rest)*
        );
    ),

    // finished parsing the `cfg_attr`, it had a mix of `rustc_align_static` and other attrs
    (
        [$(#[$($prev_align_attrs:tt)*])+] [$(#[$($prev_other_attrs:tt)*])+];
        @processing_cfg_attr { pred: ($($predicate:tt)*), rhs: [] };
        [$($prev_align_attrs_ret:tt)*] [$($prev_other_attrs_ret:tt)*];
        $($rest:tt)*
    ) => (
        $crate::thread::local_impl::thread_local_process_attrs!(
            [$($prev_align_attrs_ret)*  #[cfg_attr($($predicate)*, $($($prev_align_attrs)*),+)]] [$($prev_other_attrs_ret)* #[cfg_attr($($predicate)*, $($($prev_other_attrs)*),+)]];
            $($rest)*
        );
    ),

    // it's a `rustc_align_static`
    (
        [$($prev_align_attrs:tt)*] [$($prev_other_attrs:tt)*];
        @processing_cfg_attr { pred: ($($predicate:tt)*), rhs: [rustc_align_static($($align_static_args:tt)*) $(, $($attr_rhs:tt)*)?] };
        $($rest:tt)*
    ) => (
        $crate::thread::local_impl::thread_local_process_attrs!(
            [$($prev_align_attrs)* #[rustc_align_static($($align_static_args)*)]] [$($prev_other_attrs)*];
            @processing_cfg_attr { pred: ($($predicate)*), rhs: [$($($attr_rhs)*)?] };
            $($rest)*
        );
    ),

    // it's a nested `cfg_attr(..., ...)`; recurse into RHS
    (
        [$($prev_align_attrs:tt)*] [$($prev_other_attrs:tt)*];
        @processing_cfg_attr { pred: ($($predicate:tt)*), rhs: [cfg_attr($cfg_lhs:expr, $($cfg_rhs:tt)*) $(, $($attr_rhs:tt)*)?] };
        $($rest:tt)*
    ) => (
        $crate::thread::local_impl::thread_local_process_attrs!(
            [] [];
            @processing_cfg_attr { pred: ($cfg_lhs), rhs: [$($cfg_rhs)*] };
            [$($prev_align_attrs)*] [$($prev_other_attrs)*];
            @processing_cfg_attr { pred: ($($predicate)*), rhs: [$($($attr_rhs)*)?] };
            $($rest)*
        );
    ),

    // it's some other attribute
    (
        [$($prev_align_attrs:tt)*] [$($prev_other_attrs:tt)*];
        @processing_cfg_attr { pred: ($($predicate:tt)*), rhs: [$meta:meta $(, $($attr_rhs:tt)*)?] };
        $($rest:tt)*
    ) => (
        $crate::thread::local_impl::thread_local_process_attrs!(
            [$($prev_align_attrs)*] [$($prev_other_attrs)* #[$meta]];
            @processing_cfg_attr { pred: ($($predicate)*), rhs: [$($($attr_rhs)*)?] };
            $($rest)*
        );
    ),


    // Separate attributes into `rustc_align_static` and everything else:

    // `rustc_align_static` attribute
    ([$($prev_align_attrs:tt)*] [$($prev_other_attrs:tt)*]; #[rustc_align_static $($attr_rest:tt)*] $($rest:tt)*) => (
        $crate::thread::local_impl::thread_local_process_attrs!(
            [$($prev_align_attrs)* #[rustc_align_static $($attr_rest)*]] [$($prev_other_attrs)*];
            $($rest)*
        );
    ),

    // `cfg_attr(..., ...)` attribute; parse it
    ([$($prev_align_attrs:tt)*] [$($prev_other_attrs:tt)*]; #[cfg_attr($cfg_pred:expr, $($cfg_rhs:tt)*)] $($rest:tt)*) => (
        $crate::thread::local_impl::thread_local_process_attrs!(
            [] [];
            @processing_cfg_attr { pred: ($cfg_pred), rhs: [$($cfg_rhs)*] };
            [$($prev_align_attrs)*] [$($prev_other_attrs)*];
            $($rest)*
        );
    ),

    // doc comment not followed by any other attributes; process it all at once to avoid blowing recursion limit
    ([$($prev_align_attrs:tt)*] [$($prev_other_attrs:tt)*]; $(#[doc $($doc_rhs:tt)*])+ $vis:vis static $($rest:tt)*) => (
        $crate::thread::local_impl::thread_local_process_attrs!(
            [$($prev_align_attrs)*] [$($prev_other_attrs)* $(#[doc $($doc_rhs)*])+];
            $vis static $($rest)*
        );
    ),

    // 8 lines of doc comment; process them all at once to avoid blowing recursion limit
    ([$($prev_align_attrs:tt)*] [$($prev_other_attrs:tt)*];
     #[doc $($doc_rhs_1:tt)*] #[doc $($doc_rhs_2:tt)*] #[doc $($doc_rhs_3:tt)*] #[doc $($doc_rhs_4:tt)*]
     #[doc $($doc_rhs_5:tt)*] #[doc $($doc_rhs_6:tt)*] #[doc $($doc_rhs_7:tt)*] #[doc $($doc_rhs_8:tt)*]
     $($rest:tt)*) => (
        $crate::thread::local_impl::thread_local_process_attrs!(
            [$($prev_align_attrs)*] [$($prev_other_attrs)*
            #[doc $($doc_rhs_1)*] #[doc $($doc_rhs_2)*] #[doc $($doc_rhs_3)*] #[doc $($doc_rhs_4)*]
            #[doc $($doc_rhs_5)*] #[doc $($doc_rhs_6)*] #[doc $($doc_rhs_7)*] #[doc $($doc_rhs_8)*]];
            $($rest)*
        );
    ),

    // other attribute
    ([$($prev_align_attrs:tt)*] [$($prev_other_attrs:tt)*]; #[$($attr:tt)*] $($rest:tt)*) => (
        $crate::thread::local_impl::thread_local_process_attrs!(
            [$($prev_align_attrs)*] [$($prev_other_attrs)* #[$($attr)*]];
            $($rest)*
        );
    ),


    // Delegate to `thread_local_inner` once attributes are fully categorized:

    // process `const` declaration and recurse
    ([$($align_attrs:tt)*] [$($other_attrs:tt)*]; $vis:vis static $name:ident: $t:ty = const $init:block $(; $($($rest:tt)+)?)?) => (
        $($other_attrs)* $vis const $name: $crate::thread::LocalKey<$t> =
            $crate::thread::local_impl::thread_local_inner!(@key $t, $($align_attrs)*, const $init);

        $($($crate::thread::local_impl::thread_local_process_attrs!([] []; $($rest)+);)?)?
    ),

    // process non-`const` declaration and recurse
    ([$($align_attrs:tt)*] [$($other_attrs:tt)*]; $vis:vis static $name:ident: $t:ty = $init:expr $(; $($($rest:tt)+)?)?) => (
        $($other_attrs)* $vis const $name: $crate::thread::LocalKey<$t> =
            $crate::thread::local_impl::thread_local_inner!(@key $t, $($align_attrs)*, $init);

        $($($crate::thread::local_impl::thread_local_process_attrs!([] []; $($rest)+);)?)?
    ),
}

/// 声明一个新的线程本地存储键，它的类型是 [`std::thread::LocalKey`]。
///
/// # <a id="syntax"></a>语法
///
/// 这个宏可以包住任意多个 static 声明，让它们变成线程本地的。
/// 每个 static 都可以带可见性和属性。例如：
///
/// ```
/// use std::cell::{Cell, RefCell};
///
/// thread_local! {
///     pub static FOO: Cell<u32> = const { Cell::new(1) };
///
///     static BAR: RefCell<Vec<f32>> = RefCell::new(vec![1.0, 2.0]);
/// }
///
/// assert_eq!(FOO.get(), 1);
/// BAR.with_borrow(|v| assert_eq!(v[1], 2.0));
/// ```
///
/// 注意，只能拿到指向内部数据的共享引用（`&T`），所以一个这样的
/// 类型，比如 [`Cell`] 或 [`RefCell`]，通常就是用来允许修改访问的。
///
/// 这个宏支持一种特殊的 `const {}` 语法，当
/// 初始化表达式可以作为常量来求值时，就可以使用它。
/// 这能让线程本地变量采用一种更高效的实现，
/// 可以避免延迟初始化。对于那些不需要
/// [被丢弃（drop）][crate::mem::needs_drop]的类型，这还能启用一种
/// 更高效的实现，它不需要
/// 跟踪任何额外的状态。
///
/// ```
/// use std::cell::RefCell;
///
/// thread_local! {
///     pub static FOO: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
/// }
///
/// FOO.with_borrow(|v| assert_eq!(v.len(), 0));
/// ```
///
/// 更多信息请看 [`LocalKey` 文档][`std::thread::LocalKey`]，那里有更详细的
/// 说明。
///
/// [`std::thread::LocalKey`]: crate::thread::LocalKey
#[macro_export]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "thread_local_macro")]
#[allow_internal_unstable(thread_local_internals)]
#[rustc_diagnostic_opaque]
macro_rules! thread_local {
    () => {};

    ($($tt:tt)+) => {
        $crate::thread::local_impl::thread_local_process_attrs!([] []; $($tt)+);
    };
}

/// 由 [`LocalKey::try_with`](struct.LocalKey.html#method.try_with) 返回的一种错误。
#[stable(feature = "thread_local_try_with", since = "1.26.0")]
#[non_exhaustive]
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct AccessError;

#[stable(feature = "thread_local_try_with", since = "1.26.0")]
impl fmt::Debug for AccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessError").finish()
    }
}

#[stable(feature = "thread_local_try_with", since = "1.26.0")]
impl fmt::Display for AccessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt("already destroyed", f)
    }
}

#[stable(feature = "thread_local_try_with", since = "1.26.0")]
impl Error for AccessError {}

// This ensures the panicking code is outlined from `with` for `LocalKey`.
#[cfg_attr(not(panic = "immediate-abort"), inline(never))]
#[track_caller]
#[cold]
fn panic_access_error(err: AccessError) -> ! {
    panic!("cannot access a Thread Local Storage value during or after destruction: {err:?}")
}

impl<T: 'static> LocalKey<T> {
    #[doc(hidden)]
    #[unstable(
        feature = "thread_local_internals",
        reason = "recently added to create a key",
        issue = "none"
    )]
    pub const unsafe fn new(inner: fn(Option<&mut Option<T>>) -> *const T) -> LocalKey<T> {
        LocalKey { inner }
    }

    /// 获取一个指向这个 TLS 键里所装的值的引用。
    ///
    /// 如果这个线程还没有引用过
    /// 这个键，这会先延迟初始化这个值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个键的析构函数当前正在运行，这个函数就会 `panic!()`（报错并中止）；
    /// 如果这个析构函数之前已经
    /// 在这个线程里运行过，也**可能**会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// thread_local! {
    ///     pub static STATIC: String = String::from("I am");
    /// }
    ///
    /// assert_eq!(
    ///     STATIC.with(|original_value| format!("{original_value} initialized")),
    ///     "I am initialized",
    /// );
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn with<F, R>(&'static self, f: F) -> R
    where
        F: FnOnce(&T) -> R,
    {
        match self.try_with(f) {
            Ok(r) => r,
            Err(err) => panic_access_error(err),
        }
    }

    /// 获取一个指向这个 TLS 键里所装的值的引用。
    ///
    /// 如果这个线程还没有引用过
    /// 这个键，这会先延迟初始化这个值。如果这个键已经被销毁（如果这个方法是在析构函数
    /// 里被调用的，就可能发生这种情况），这个函数可能返回一个 [`AccessError`]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个键还没有被初始化，而这个键的初始化器又 panic 了，这个函数仍然会 `panic!()`
    /// （报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// thread_local! {
    ///     pub static STATIC: String = String::from("I am");
    /// }
    ///
    /// assert_eq!(
    ///     STATIC.try_with(|original_value| format!("{original_value} initialized")),
    ///     Ok(String::from("I am initialized")),
    /// );
    /// ```
    #[stable(feature = "thread_local_try_with", since = "1.26.0")]
    #[inline]
    pub fn try_with<F, R>(&'static self, f: F) -> Result<R, AccessError>
    where
        F: FnOnce(&T) -> R,
    {
        let thread_local = unsafe { (self.inner)(None).as_ref().ok_or(AccessError)? };
        Ok(f(thread_local))
    }

    /// 获取一个指向这个 TLS 键里所装的值的引用；如果这个键在这个线程上
    /// 还没有被初始化，就用 `init` 来初始化它。
    ///
    /// 如果用的是 `init` 来初始化这个线程本地变量，传入的参数就是 `None`；
    /// 如果它已经被初始化过了，那么传给 `f` 的
    /// 第一个参数就是 `Some(init)`（init 没被用上，所以原样交给 `f`）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个键的析构函数当前正在运行，这个函数就会 panic（程序报错并中止）；
    /// 如果这个析构函数之前已经
    /// 在这个线程里运行过，也**可能**会 panic。
    fn initialize_with<F, R>(&'static self, init: T, f: F) -> R
    where
        F: FnOnce(Option<T>, &T) -> R,
    {
        let mut init = Some(init);

        let reference = unsafe {
            match (self.inner)(Some(&mut init)).as_ref() {
                Some(r) => r,
                None => panic_access_error(AccessError),
            }
        };

        f(init, reference)
    }
}

impl<T: 'static> LocalKey<Cell<T>> {
    /// 设置或者初始化里面装着的值。
    ///
    /// 和其他方法不同，这个方法*不会*运行这个线程本地变量的
    /// 延迟初始化器。相反，如果它还没有被初始化，
    /// 就直接用给定的值来初始化它。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个键的析构函数当前正在运行，就会 panic（程序报错并中止）；
    /// 如果这个析构函数之前已经在这个线程里运行过，也**可能**会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// thread_local! {
    ///     static X: Cell<i32> = panic!("!");
    /// }
    ///
    /// // Calling X.get() here would result in a panic.
    ///
    /// X.set(123); // But X.set() is fine, as it skips the initializer above.
    ///
    /// assert_eq!(X.get(), 123);
    /// ```
    #[stable(feature = "local_key_cell_methods", since = "1.73.0")]
    pub fn set(&'static self, value: T) {
        self.initialize_with(Cell::new(value), |value, cell| {
            if let Some(value) = value {
                // The cell was already initialized, so `value` wasn't used to
                // initialize it. So we overwrite the current value with the
                // new one instead.
                cell.set(value.into_inner());
            }
        });
    }

    /// 返回里面装着的值的一份副本。
    ///
    /// 如果这个线程还没有引用过
    /// 这个键，这会先延迟初始化这个值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个键的析构函数当前正在运行，就会 panic（程序报错并中止）；
    /// 如果这个析构函数之前已经在这个线程里运行过，也**可能**会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// thread_local! {
    ///     static X: Cell<i32> = const { Cell::new(1) };
    /// }
    ///
    /// assert_eq!(X.get(), 1);
    /// ```
    #[stable(feature = "local_key_cell_methods", since = "1.73.0")]
    pub fn get(&'static self) -> T
    where
        T: Copy,
    {
        self.with(Cell::get)
    }

    /// 取走里面装着的值，并在原来的位置留下 `Default::default()`。
    ///
    /// 如果这个线程还没有引用过
    /// 这个键，这会先延迟初始化这个值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个键的析构函数当前正在运行，就会 panic（程序报错并中止）；
    /// 如果这个析构函数之前已经在这个线程里运行过，也**可能**会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// thread_local! {
    ///     static X: Cell<Option<i32>> = const { Cell::new(Some(1)) };
    /// }
    ///
    /// assert_eq!(X.take(), Some(1));
    /// assert_eq!(X.take(), None);
    /// ```
    #[stable(feature = "local_key_cell_methods", since = "1.73.0")]
    pub fn take(&'static self) -> T
    where
        T: Default,
    {
        self.with(Cell::take)
    }

    /// 替换里面装着的值，并把旧的值返回。
    ///
    /// 如果这个线程还没有引用过
    /// 这个键，这会先延迟初始化这个值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个键的析构函数当前正在运行，就会 panic（程序报错并中止）；
    /// 如果这个析构函数之前已经在这个线程里运行过，也**可能**会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// thread_local! {
    ///     static X: Cell<i32> = const { Cell::new(1) };
    /// }
    ///
    /// assert_eq!(X.replace(2), 1);
    /// assert_eq!(X.replace(3), 2);
    /// ```
    #[stable(feature = "local_key_cell_methods", since = "1.73.0")]
    #[rustc_confusables("swap")]
    pub fn replace(&'static self, value: T) -> T {
        self.with(|cell| cell.replace(value))
    }

    /// 用一个函数来更新里面装着的值。
    ///
    /// 如果这个线程还没有引用过
    /// 这个键，这会先延迟初始化这个值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个键的析构函数当前正在运行，就会 panic（程序报错并中止）；
    /// 如果这个析构函数之前已经在这个线程里运行过，也**可能**会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::Cell;
    ///
    /// thread_local! {
    ///     static X: Cell<i32> = const { Cell::new(5) };
    /// }
    ///
    /// X.update(|x| x + 1);
    /// assert_eq!(X.get(), 6);
    /// ```
    #[stable(feature = "local_key_cell_update", since = "1.99.0")]
    pub fn update(&'static self, f: impl FnOnce(T) -> T)
    where
        T: Copy,
    {
        self.with(|cell| cell.update(f))
    }
}

impl<T: 'static> LocalKey<RefCell<T>> {
    /// 获取一个指向里面装着的值的引用。
    ///
    /// 如果这个线程还没有引用过
    /// 这个键，这会先延迟初始化（第一次用到时才初始化）这个值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值当前正被可变地借用，就会 panic（程序报错并中止）。
    ///
    /// 如果这个键的析构函数当前正在运行，就会 panic（程序报错并中止）；
    /// 如果这个析构函数之前已经在这个线程里运行过，也**可能**会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// thread_local! {
    ///     static X: RefCell<Vec<i32>> = RefCell::new(Vec::new());
    /// }
    ///
    /// X.with_borrow(|v| assert!(v.is_empty()));
    /// ```
    #[stable(feature = "local_key_cell_methods", since = "1.73.0")]
    pub fn with_borrow<F, R>(&'static self, f: F) -> R
    where
        F: FnOnce(&T) -> R,
    {
        self.with(|cell| f(&cell.borrow()))
    }

    /// 获取一个指向里面装着的值的可变引用。
    ///
    /// 如果这个线程还没有引用过
    /// 这个键，这会先延迟初始化这个值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值当前正被借用，就会 panic（程序报错并中止）。
    ///
    /// 如果这个键的析构函数当前正在运行，就会 panic（程序报错并中止）；
    /// 如果这个析构函数之前已经在这个线程里运行过，也**可能**会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// thread_local! {
    ///     static X: RefCell<Vec<i32>> = RefCell::new(Vec::new());
    /// }
    ///
    /// X.with_borrow_mut(|v| v.push(1));
    ///
    /// X.with_borrow(|v| assert_eq!(*v, vec![1]));
    /// ```
    #[stable(feature = "local_key_cell_methods", since = "1.73.0")]
    pub fn with_borrow_mut<F, R>(&'static self, f: F) -> R
    where
        F: FnOnce(&mut T) -> R,
    {
        self.with(|cell| f(&mut cell.borrow_mut()))
    }

    /// 设置或者初始化里面装着的值。
    ///
    /// 和其他方法不同，这个方法*不会*运行这个线程本地变量的
    /// 延迟初始化器。相反，如果它还没有被初始化，
    /// 就直接用给定的值来初始化它。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值当前正被借用，就会 panic（程序报错并中止）。
    ///
    /// 如果这个键的析构函数当前正在运行，就会 panic（程序报错并中止）；
    /// 如果这个析构函数之前已经在这个线程里运行过，也**可能**会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// thread_local! {
    ///     static X: RefCell<Vec<i32>> = panic!("!");
    /// }
    ///
    /// // Calling X.with() here would result in a panic.
    ///
    /// X.set(vec![1, 2, 3]); // But X.set() is fine, as it skips the initializer above.
    ///
    /// X.with_borrow(|v| assert_eq!(*v, vec![1, 2, 3]));
    /// ```
    #[stable(feature = "local_key_cell_methods", since = "1.73.0")]
    pub fn set(&'static self, value: T) {
        self.initialize_with(RefCell::new(value), |value, cell| {
            if let Some(value) = value {
                // The cell was already initialized, so `value` wasn't used to
                // initialize it. So we overwrite the current value with the
                // new one instead.
                *cell.borrow_mut() = value.into_inner();
            }
        });
    }

    /// 取走里面装着的值，并在原来的位置留下 `Default::default()`。
    ///
    /// 如果这个线程还没有引用过
    /// 这个键，这会先延迟初始化这个值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值当前正被借用，就会 panic（程序报错并中止）。
    ///
    /// 如果这个键的析构函数当前正在运行，就会 panic（程序报错并中止）；
    /// 如果这个析构函数之前已经在这个线程里运行过，也**可能**会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// thread_local! {
    ///     static X: RefCell<Vec<i32>> = RefCell::new(Vec::new());
    /// }
    ///
    /// X.with_borrow_mut(|v| v.push(1));
    ///
    /// let a = X.take();
    ///
    /// assert_eq!(a, vec![1]);
    ///
    /// X.with_borrow(|v| assert!(v.is_empty()));
    /// ```
    #[stable(feature = "local_key_cell_methods", since = "1.73.0")]
    pub fn take(&'static self) -> T
    where
        T: Default,
    {
        self.with(RefCell::take)
    }

    /// 替换里面装着的值，并把旧的值返回。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值当前正被借用，就会 panic（程序报错并中止）。
    ///
    /// 如果这个键的析构函数当前正在运行，就会 panic（程序报错并中止）；
    /// 如果这个析构函数之前已经在这个线程里运行过，也**可能**会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cell::RefCell;
    ///
    /// thread_local! {
    ///     static X: RefCell<Vec<i32>> = RefCell::new(Vec::new());
    /// }
    ///
    /// let prev = X.replace(vec![1, 2, 3]);
    /// assert!(prev.is_empty());
    ///
    /// X.with_borrow(|v| assert_eq!(*v, vec![1, 2, 3]));
    /// ```
    #[stable(feature = "local_key_cell_methods", since = "1.73.0")]
    #[rustc_confusables("swap")]
    pub fn replace(&'static self, value: T) -> T {
        self.with(|cell| cell.replace(value))
    }
}
