//! `thread_local` 宏的实现。
//!
//! 线程本地存储有三种不同的实现：
//! * 有些目标平台不支持多线程，因此只有一个线程，所以
//!   TLS 数据存放在一个普通的 `static` 里。
//! * 有些目标平台通过动态链接器和 C 运行时原生支持 TLS。
//! * 在有些目标平台上，操作系统提供基于库的 TLS 实现。
//!   TLS 数据在堆上分配，并通过一个 TLS 键来引用。
//!
//! 每种实现都提供一个宏，它生成用来引用这个 TLS 变量的 `LocalKey` `const`
//! 以及一些必要的辅助结构体，
//! 用来跟踪这个变量的初始化和销毁状态。
//!
//! 此外，这个模块还包含对这些实现所用到的操作系统接口的
//! 抽象。

#![cfg_attr(test, allow(unused))]
#![doc(hidden)]
#![forbid(unsafe_op_in_unsafe_fn)]
#![unstable(
    feature = "thread_local_internals",
    reason = "internal details of the thread_local macro",
    issue = "none"
)]
#![deny(
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unreachable,
    clippy::unimplemented,
    reason = "TLS accesses must not call the global allocator, including via panic (#160930)"
)]

cfg_select! {
    any(
        all(target_family = "wasm", not(target_feature = "atomics"), not(target_os = "wasi")),
        target_os = "uefi",
        target_os = "zkvm",
        target_os = "trusty",
        target_os = "vexos",
    ) => {
        mod no_threads;
        pub use no_threads::{EagerStorage, LazyStorage, thread_local_inner};
        pub(crate) use no_threads::{LocalPointer, local_pointer};
    }
    target_thread_local => {
        mod native;
        pub use native::{EagerStorage, LazyStorage, thread_local_inner};
        pub(crate) use native::{LocalPointer, local_pointer};
    }
    _ => {
        mod os;
        pub(crate) use os::{LocalPointer, local_pointer};
        pub use os::{Storage, thread_local_inner, value_align};
    }
}

/// 原生 TLS 实现需要一种办法来为它的数据注册析构函数。
/// 这个模块包含这种注册功能的各平台具体实现。
///
/// 然而事实证明，大多数平台都没有办法为每个变量分别注册
/// 析构函数。在这些平台上，我们自己
/// 跟踪各个析构函数，并且（通过 [`guard`] 模块）只注册
/// 一个回调，由它运行列表里的所有析构函数。
#[cfg(all(
    target_thread_local,
    not(all(target_family = "wasm", not(target_feature = "atomics"), not(target_os = "wasi")))
))]
pub(crate) mod destructors {
    cfg_select! {
        any(
            target_os = "linux",
            target_os = "android",
            target_os = "fuchsia",
            target_os = "redox",
            target_os = "hurd",
            target_os = "netbsd",
            target_os = "dragonfly"
        ) => {
            mod linux_like;
            mod list;
            pub(super) use linux_like::register;
            pub(super) use list::run;
        }
        _ => {
            mod list;
            pub(super) use list::register;
            pub(crate) use list::run;
        }
    }
}

/// 这个模块提供了一种办法，用来安排析构函数列表
/// 和[运行时清理](crate::rt::thread_cleanup)函数的执行。调用 `enable`
/// 会对当前线程做好设置，确保这些函数在合适的时机被调用。
pub(crate) mod guard {
    cfg_select! {
        all(target_thread_local, target_vendor = "apple") => {
            mod apple;
            pub(crate) use apple::enable;
        }
        all(target_thread_local, target_os = "aix") => {
            mod aix;
            pub(crate) use aix::enable;
        }
        target_os = "windows" => {
            mod windows;
            pub(crate) use windows::enable;
            #[cfg(not(target_thread_local))]
            mod retained;
            #[cfg(not(target_thread_local))]
            pub(crate) use retained::{LOCAL_POINTER_NEEDS_DTOR, cleanup_pending};
        }
        any(
            all(target_family = "wasm", not(target_os = "wasi")),
            target_os = "uefi",
            target_os = "zkvm",
            target_os = "trusty",
            target_os = "vexos",
        ) => {
            pub(crate) fn enable() {
                // FIXME: Right now there is no concept of "thread exit" on
                // wasm, but this is likely going to show up at some point in
                // the form of an exported symbol that the wasm runtime is going
                // to be expected to call. For now we just leak everything, but
                // if such a function starts to exist it will probably need to
                // iterate the destructor list with these functions:
                #[cfg(all(target_family = "wasm", target_feature = "atomics"))]
                #[allow(unused)]
                use super::destructors::run;
                #[allow(unused)]
                use crate::rt::thread_cleanup;
            }
        }
        any(target_os = "hermit", target_os = "xous") => {
            // `std` is the only runtime, so it just calls the destructor functions
            // itself when the time comes.
            pub(crate) fn enable() {}
            #[cfg(not(target_thread_local))]
            mod retained;
            #[cfg(not(target_thread_local))]
            pub(crate) use retained::{LOCAL_POINTER_NEEDS_DTOR, cleanup_pending};
        }
        target_os = "solid_asp3" => {
            mod solid;
            pub(crate) use solid::enable;
        }
        _ => {
            mod key;
            pub(crate) use key::enable;
            #[cfg(not(target_thread_local))]
            pub(crate) use key::{LOCAL_POINTER_NEEDS_DTOR, cleanup_pending};
        }
    }
}

/// 可以在 `const` 里创建的 TLS 键。
///
/// 大多数没有原生 TLS 的操作系统都会提供一种基于库的办法来创建 TLS
/// 存储。对每个 TLS 变量，我们都创建一个键，之后可以用它来
/// 引用线程本地表里的一个条目。这样，每个键就
/// 关联一个指针，我们可以获取和设置这个指针来存放数据。
pub(crate) mod key {
    cfg_select! {
        any(
            all(not(target_vendor = "apple"), not(target_family = "wasm"), target_family = "unix"),
            all(not(target_thread_local), target_vendor = "apple"),
            target_os = "teeos",
            target_os = "wasi",
        ) => {
            mod racy;
            mod unix;
            #[cfg(test)]
            mod tests;
            pub(super) use racy::LazyKey;
            #[cfg(any(not(target_thread_local), test))]
            pub(super) use unix::get;
            pub(super) use unix::{Key, set};
            use unix::{create, destroy};
        }
        all(not(target_thread_local), target_os = "windows") => {
            #[cfg(test)]
            mod tests;
            mod windows;
            pub(super) use windows::{Key, LazyKey, get, run_dtors, set};
        }
        all(target_vendor = "fortanix", target_env = "sgx") => {
            mod racy;
            mod sgx;
            #[cfg(test)]
            mod tests;
            pub(super) use racy::LazyKey;
            pub(super) use sgx::{Key, get, set};
            use sgx::{create, destroy};
        }
        target_os = "xous" => {
            mod racy;
            #[cfg(test)]
            mod tests;
            mod xous;
            pub(super) use racy::LazyKey;
            pub(crate) use xous::destroy_tls;
            pub(super) use xous::{Key, get, set};
            use xous::{create, destroy};
        }
        target_os = "motor" => {
            mod racy;
            #[cfg(test)]
            mod tests;
            pub(super) use moto_rt::tls::{Key, get, set};
            use moto_rt::tls::{create, destroy};
            pub(super) use racy::LazyKey;
        }
        _ => {}
    }
}

/// 在一个不允许栈展开（unwind）的场景中运行一个回调（比如在用户 crate 里声明的 `extern "C"
/// fn`）。如果这个回调还是展开了，就
/// 调用 `rtabort`，并带上一条消息说明线程本地变量在 drop 时 panic 了。
#[inline]
#[allow(dead_code)]
fn abort_on_dtor_unwind(f: impl FnOnce()) {
    // Using a guard like this is lower cost.
    let guard = DtorUnwindGuard;
    f();
    core::mem::forget(guard);

    struct DtorUnwindGuard;
    impl Drop for DtorUnwindGuard {
        #[inline]
        fn drop(&mut self) {
            // This is not terribly descriptive, but it doesn't need to be as we'll
            // already have printed a panic message at this point.
            rtabort!("thread local panicked on drop");
        }
    }
}
