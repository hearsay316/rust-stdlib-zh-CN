//! 很多 UNIX 平台都没有专门的办法为原生 TLS
//! （也就是 `#[thread_local] static`）注册析构函数。作为替代，我们使用一个带析构函数的 TLS 键，它会运行
//! 析构函数列表里所有的原生 TLS 析构函数。它也会运行 `rt::thread_cleanup`。

#[cfg(target_thread_local)]
pub fn enable() {
    use crate::ptr;
    use crate::sys::thread_local::destructors;
    use crate::sys::thread_local::key::{LazyKey, set};

    static DTORS: LazyKey = LazyKey::new(Some(run));

    // Setting the key value to something other than NULL will result in the
    // destructor being run at thread exit.
    unsafe {
        set(DTORS.force(), ptr::without_provenance_mut(1));
    }

    unsafe extern "C" fn run(_: *mut u8) {
        unsafe {
            // Rust thread-local destructors should run *before* `rt::thread_cleanup`.
            destructors::run();
            // On platforms with `__cxa_thread_atexit_impl`, `destructors::run` does nothing as the
            // TLS destructors are registered with the system. But because all of those platforms
            // call the destructors of TLS keys *after* the registered "atexit" ones, this function
            // will still be run last (at the time of writing). The `thread_current_in_dtor` test
            // confirms this.
            crate::rt::thread_cleanup();
        }
    }
}

#[cfg(not(target_thread_local))]
pub use key_based::{LOCAL_POINTER_NEEDS_DTOR, cleanup_pending, enable};

#[cfg(not(target_thread_local))]
mod key_based {
    use crate::ptr;
    use crate::sys::thread_local::key::{LazyKey, get, set};

    const DEFER: *mut u8 = ptr::without_provenance_mut(1);
    const RUN: *mut u8 = ptr::without_provenance_mut(2);

    static CLEANUP: LazyKey = LazyKey::new(Some(run));

    /// 在使用基于键的 TLS 的平台上，系统会替我们运行析构函数，所以我们不必
    /// 调用 `destructors::run`。不过，我们仍然必须确保 [`crate::rt::thread_cleanup`]
    /// 被调用。而且我们应该确保它是在丢弃所有普通的 Rust 线程本地变量之后，才*最后*被调用。
    /// 这是通过把一个 TLS 析构函数的执行推迟到
    /// 下一轮销毁（在 TLS 析构函数内部进行）。
    pub fn enable() {
        unsafe { set(CLEANUP.force(), DEFER) }
    }

    unsafe extern "C" fn run(state: *mut u8) {
        if state == DEFER {
            // Make sure that this function is run again in the next round of
            // TLS destruction. If there is no further round, there will be leaks,
            // but that's okay, `thread_cleanup` is not guaranteed to be called.
            unsafe { set(CLEANUP.force(), RUN) }
        } else {
            debug_assert_eq!(state, RUN);
            // If the state is still RUN in the next round of TLS destruction,
            // it means that no other TLS destructors defined by this runtime
            // have been run, as they would have set the state to DEFER.
            crate::rt::thread_cleanup();
        }
    }

    /// [`crate::rt::thread_cleanup`] 在这个线程上是否还没有运行。
    pub fn cleanup_pending() -> bool {
        !unsafe { get(CLEANUP.force()) }.is_null()
    }

    /// 操作系统可能会在没有析构函数的情况下提前释放各个键的值，**早于**
    /// [`crate::rt::thread_cleanup`] 运行（比如 ESP-IDF、glibc 和 musl 会在
    /// TLS 销毁的第一轮就释放它们）。因此，本地指针需要
    /// 一个析构函数，在
    /// [`cleanup_pending`] 返回 `true` 期间，由它把值重新存回去。
    pub const LOCAL_POINTER_NEEDS_DTOR: bool = true;
}
