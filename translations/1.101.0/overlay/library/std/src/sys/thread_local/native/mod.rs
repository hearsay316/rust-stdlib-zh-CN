//! 为拥有原生 TLS 的平台提供的线程本地支持。
//!
//! 为了获得最佳性能，我们会从四种不同的类型中为
//! TLS 变量选一种，具体取决于所用的初始化方式（`const`
//! 还是延迟初始化）以及所存类型对 drop 的要求：
//!
//! |         | `Drop`               | `!Drop`             |
//! |--------:|:--------------------:|:-------------------:|
//! | `const` | `EagerStorage<T>`    | `T`                 |
//! | 延迟    | `LazyStorage<T, ()>` | `LazyStorage<T, !>` |
//!
//! 对于 `const` 初始化和 `!Drop` 类型，我们直接使用 `T`，
//! 但在其他情况下，我们会实现一个状态机来处理变量的
//! 初始化，以及它的析构函数和销毁过程。
//! 访问这个 TLS 变量时，会比较当前的状态：
//!
//! 1. 如果状态是 `Initial`，就初始化存储空间，把状态
//!    转换为 `Alive`，并且（如果适用）注册析构函数，然后
//!    返回一个指向该值的引用。
//! 2. 如果状态是 `Alive`，说明之前已经完成了初始化，所以
//!    返回一个指向该值的引用。
//! 3. 如果状态是 `Destroyed`，说明析构函数已经运行过了，所以
//!    返回 [`None`]。
//!
//! TLS 析构函数会把状态设为 `Destroyed`，并丢弃（drop）当前的值。
//!
//! 为了简化代码，我们让 `LazyStorage` 对“已销毁状态”是泛型的，
//! 并对实现了 `!Drop` 的类型用 `!` 类型（never 类型）作为类型参数。这
//! 就为这些值去掉了 `Destroyed` 状态，从而可以有更多的 niche
//! 优化（利用某些取值不可能出现，来节省空间或去掉标志位的优化）发生在 `State` 枚举上。对于 `Drop` 类型，则使用 `()`。

use crate::cell::Cell;
use crate::ptr;

mod eager;
mod lazy;

pub use eager::Storage as EagerStorage;
pub use lazy::Storage as LazyStorage;

#[doc(hidden)]
#[allow_internal_unstable(
    thread_local_internals,
    cfg_target_thread_local,
    thread_local,
    never_type
)]
#[allow_internal_unsafe]
#[unstable(feature = "thread_local_internals", issue = "none")]
#[rustc_macro_transparency = "semiopaque"]
pub macro thread_local_inner {
    // NOTE: we cannot import `LocalKey`, `LazyStorage` or `EagerStorage` with a `use` because that
    // can shadow user provided type or type alias with a matching name. Please update the shadowing
    // test in `tests/thread.rs` if these types are renamed.

    // Used to generate the `LocalKey` value for const-initialized thread locals.
    (@key $t:ty, $(#[$align_attr:meta])*, const $init:expr) => {{
        const __RUST_STD_INTERNAL_INIT: $t = $init;

        unsafe {
            $crate::thread::LocalKey::new(const {
                // We're okay to ignore `__rust_std_internal_init` as we never panic.
                if $crate::mem::needs_drop::<$t>() {
                    |__rust_std_internal_init| {
                        #[thread_local]
                        $(#[$align_attr])*
                        static __RUST_STD_INTERNAL_VAL: $crate::thread::local_impl::EagerStorage<$t>
                            = $crate::thread::local_impl::EagerStorage::new(__RUST_STD_INTERNAL_INIT);
                        __RUST_STD_INTERNAL_VAL.get()
                    }
                } else {
                    |__rust_std_internal_init| {
                        #[thread_local]
                        $(#[$align_attr])*
                        static __RUST_STD_INTERNAL_VAL: $t = __RUST_STD_INTERNAL_INIT;
                        &__RUST_STD_INTERNAL_VAL
                    }
                }
            })
        }
    }},

    // used to generate the `LocalKey` value for `thread_local!`
    (@key $t:ty, $(#[$align_attr:meta])*, $init:expr) => {{
        // We intentionally have an argument-position `'static` lifetime so that elided lifetimes in `$t`
        // become `'static` like they do for `const`s and `static`s, including in the other two
        // `thread_local!` implementations.
        #[allow(mismatched_lifetime_syntaxes)]
        #[inline]
        fn __rust_std_internal_init_fn(_lifetime_elision: $crate::marker::PhantomData<&'static ()>) -> $t {
            $init
        }

        unsafe {
            $crate::thread::LocalKey::new(const {
                // `__rust_std_internal_init_fn` may panic so we must only call it if there is no
                // `__rust_std_internal_init`.
                if $crate::mem::needs_drop::<$t>() {
                    |__rust_std_internal_init| {
                        #[thread_local]
                        $(#[$align_attr])*
                        static __RUST_STD_INTERNAL_VAL: $crate::thread::local_impl::LazyStorage<$t, ()>
                            = $crate::thread::local_impl::LazyStorage::new();
                        __RUST_STD_INTERNAL_VAL.get_or_init(__rust_std_internal_init, || __rust_std_internal_init_fn($crate::marker::PhantomData))
                    }
                } else {
                    |__rust_std_internal_init| {
                        #[thread_local]
                        $(#[$align_attr])*
                        static __RUST_STD_INTERNAL_VAL: $crate::thread::local_impl::LazyStorage<$t, !>
                            = $crate::thread::local_impl::LazyStorage::new();
                        __RUST_STD_INTERNAL_VAL.get_or_init(__rust_std_internal_init, || __rust_std_internal_init_fn($crate::marker::PhantomData))
                    }
                }
            })
        }
    }},
}

#[rustc_macro_transparency = "semiopaque"]
pub(crate) macro local_pointer {
    () => {},
    ($vis:vis static $name:ident; $($rest:tt)*) => {
        #[thread_local]
        $vis static $name: $crate::sys::thread_local::LocalPointer = $crate::sys::thread_local::LocalPointer::__new();
        $crate::sys::thread_local::local_pointer! { $($rest)* }
    },
}

pub(crate) struct LocalPointer {
    p: Cell<*mut ()>,
}

impl LocalPointer {
    pub const fn __new() -> LocalPointer {
        LocalPointer { p: Cell::new(ptr::null_mut()) }
    }

    pub fn get(&self) -> *mut () {
        self.p.get()
    }

    pub fn set(&self, p: *mut ()) {
        self.p.set(p)
    }
}
