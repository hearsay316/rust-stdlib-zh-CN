//! Fuchsia 上的一种优先级继承互斥锁。
//!
//! 这是从 [Fuchsia 的 libsync 中的互斥锁][mutex in Fuchsia's libsync] 移植过来的。和原版不同的是，
//! 它在检测到可重入加锁时不会让进程中止，而是会死锁。
//!
//! 优先级继承是这样实现的：把持有者的线程句柄存放在一个
//! 原子变量。Fuchsia 的 futex 操作支持为一个 futex 设置所属线程，
//! 在有线程等待这个 futex 期间，这可以提升该线程的
//! 优先级。
//!
//! libsync 采用下面这份 BSD 风格的许可证（译注：以下许可证正文的中文翻译仅供参考，以英文原文为准）：
//!
//! 版权所有 2016 The Fuchsia Authors。
//!
//! 允许以源代码形式和二进制形式再分发和使用本软件，无论是否
//! 经过修改，前提是满足以下
//! 条件：
//!
//!    * 以源代码形式再分发时，必须保留上面的版权
//!      声明、本条件列表以及下面的免责声明。
//!    * 以二进制形式再分发时，必须在
//!      随分发提供的文档和/或其他材料中，复制上面的
//!      版权声明、本条件列表以及下面的
//!      免责声明。
//!
//! 本软件由版权所有者和贡献者
//! 按“原样”提供，不附带任何明示或默示的保证，包括但不限于
//! 关于适销性和特定用途适用性的默示保证。在任何情况下，版权
//! 所有者或贡献者都不对任何
//! 直接的、间接的、偶然的、
//! 特殊的、惩戒性的或后果性的损害（包括但不限于
//! 采购替代商品或服务、使用利益的丧失、
//! 数据或利润的损失、或业务中断）承担责任，无论这些损害是如何
//! 引起的，也无论基于何种责任理论，无论是合同、严格责任还是侵权
//! （包括过失或其他原因），只要这些损害以任何方式源于对本软件的
//! 使用，即使已被告知可能发生此类损害，也是如此。
//!
//! [mutex in Fuchsia's libsync]: https://cs.opensource.google/fuchsia/fuchsia/+/main:zircon/system/ulib/sync/mutex.c

use crate::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use crate::sync::atomic::{Atomic, AtomicU32};
use crate::sys::fuchsia::{
    ZX_ERR_BAD_HANDLE, ZX_ERR_BAD_STATE, ZX_ERR_INVALID_ARGS, ZX_ERR_TIMED_OUT, ZX_ERR_WRONG_TYPE,
    ZX_OK, ZX_TIME_INFINITE, zx_futex_wait, zx_futex_wake_single_owner, zx_handle_t,
    zx_thread_self,
};

// The lowest two bits of a `zx_handle_t` are always set, so the lowest bit is used to mark the
// mutex as contested by clearing it.
const CONTESTED_BIT: u32 = 1;
// This can never be a valid `zx_handle_t`.
const UNLOCKED: u32 = 0;

pub struct Mutex {
    futex: Atomic<u32>,
}

#[inline]
fn to_state(owner: zx_handle_t) -> u32 {
    owner
}

#[inline]
fn to_owner(state: u32) -> zx_handle_t {
    state | CONTESTED_BIT
}

#[inline]
fn is_contested(state: u32) -> bool {
    state & CONTESTED_BIT == 0
}

#[inline]
fn mark_contested(state: u32) -> u32 {
    state & !CONTESTED_BIT
}

impl Mutex {
    #[inline]
    pub const fn new() -> Mutex {
        Mutex { futex: AtomicU32::new(UNLOCKED) }
    }

    #[inline]
    pub fn try_lock(&self) -> bool {
        let thread_self = zx_thread_self();
        self.futex.compare_exchange(UNLOCKED, to_state(thread_self), Acquire, Relaxed).is_ok()
    }

    #[inline]
    pub fn lock(&self) {
        let thread_self = zx_thread_self();
        if let Err(state) =
            self.futex.compare_exchange(UNLOCKED, to_state(thread_self), Acquire, Relaxed)
        {
            unsafe {
                self.lock_contested(state, thread_self);
            }
        }
    }

    /// # <a id="safety"></a>安全要求
    /// `thread_self` 必须是当前线程的句柄。
    #[cold]
    unsafe fn lock_contested(&self, mut state: u32, thread_self: zx_handle_t) {
        let owned_state = mark_contested(to_state(thread_self));
        loop {
            // Mark the mutex as contested if it is not already.
            let contested = mark_contested(state);
            if is_contested(state)
                || self.futex.compare_exchange(state, contested, Relaxed, Relaxed).is_ok()
            {
                // The mutex has been marked as contested, wait for the state to change.
                unsafe {
                    match zx_futex_wait(
                        &self.futex,
                        AtomicU32::new(contested),
                        to_owner(state),
                        ZX_TIME_INFINITE,
                    ) {
                        ZX_OK | ZX_ERR_BAD_STATE | ZX_ERR_TIMED_OUT => (),
                        // Note that if a thread handle is reused after its associated thread
                        // exits without unlocking the mutex, an arbitrary thread's priority
                        // could be boosted by the wait, but there is currently no way to
                        // prevent that.
                        ZX_ERR_INVALID_ARGS | ZX_ERR_BAD_HANDLE | ZX_ERR_WRONG_TYPE => {
                            panic!(
                                "either the current thread is trying to lock a mutex it has
                                already locked, or the previous owner did not unlock the mutex
                                before exiting"
                            )
                        }
                        error => panic!("unexpected error in zx_futex_wait: {error}"),
                    }
                }
            }

            // The state has changed or a wakeup occurred, try to lock the mutex.
            match self.futex.compare_exchange(UNLOCKED, owned_state, Acquire, Relaxed) {
                Ok(_) => return,
                Err(updated) => state = updated,
            }
        }
    }

    #[inline]
    pub unsafe fn unlock(&self) {
        if is_contested(self.futex.swap(UNLOCKED, Release)) {
            // The woken thread will mark the mutex as contested again,
            // and return here, waking until there are no waiters left,
            // in which case this is a noop.
            self.wake();
        }
    }

    #[cold]
    fn wake(&self) {
        unsafe {
            zx_futex_wake_single_owner(&self.futex);
        }
    }
}
