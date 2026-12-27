//! 基于 `wasi-libc` 提供的原语实现的 futex。
//!
//! 目前它只用在 wasip3 目标上，但将来等到
//! `wasi-libc` 对这些符号的实现进一步普及之后，
//! 就可以在所有 WASI 目标上使用它了。`wasi-libc` 对
//! 这些符号的实现因目标和配置不同而不同：
//!
//! * `wasm32-wasip{1,2}`——如果真的发生了阻塞，就会让程序中止
//! * `wasm32-wasip1-threads`——这使用 wasm 的 `memory.atomic.*` 指令
//! * `wasm32-wasip3`——取决于 libc 的配置（`ENABLE_COOP_THREADS`）：
//!   遇到阻塞时，要么让程序中止（协作式线程被禁用时），要么做
//!   协作式线程的那套处理来管理线程。
//!
//! 无论如何，这个模块实际上就是在委托 `wasi-libc` 来决定
//! 该怎样进行线程管理。

use libc::c_int;

use crate::ptr;
use crate::sync::atomic::Atomic;
use crate::time::Duration;

const __WASILIBC_FUTEX_WAKE_ALL: c_int = -1;

unsafe extern "C" {
    fn __wasilibc_futex_wait(
        addr: *mut c_int,
        val: c_int,
        clock: libc::clockid_t,
        at: *const libc::timespec,
        flags: libc::c_uint,
    ) -> c_int;
    fn __wasilibc_futex_wake(addr: *const c_int, count: c_int, flags: libc::c_uint) -> c_int;
}

pub type Futex = Atomic<Primitive>;
pub type Primitive = u32;

pub type SmallFutex = Atomic<SmallPrimitive>;
pub type SmallPrimitive = u32;

pub fn futex_wait(futex: &Atomic<u32>, expected: u32, timeout: Option<Duration>) -> bool {
    let timespec = timeout.and_then(|t| {
        Some(libc::timespec {
            tv_sec: t.as_secs().try_into().ok()?,
            tv_nsec: t.subsec_nanos().try_into().ok()?,
        })
    });
    unsafe {
        __wasilibc_futex_wait(
            futex.as_ptr().cast(),
            expected.cast_signed(),
            libc::CLOCK_REALTIME,
            timespec.as_ref().map(ptr::from_ref).unwrap_or(ptr::null()),
            0,
        ) == 0
    }
}

pub fn futex_wake(futex: &Atomic<u32>) -> bool {
    unsafe { __wasilibc_futex_wake(futex.as_ptr().cast(), 1, 0) == 1 }
}

pub fn futex_wake_all(futex: &Atomic<u32>) {
    unsafe {
        __wasilibc_futex_wake(futex.as_ptr().cast(), __WASILIBC_FUTEX_WAKE_ALL, 0);
    }
}
