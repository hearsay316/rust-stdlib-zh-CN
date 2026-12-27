//! 系统互斥锁
//!
//! Windows 上的互斥锁实现有点奇怪，可能不是
//! 一眼就能看出它在做什么。最主要的一处奇怪的地方是，这里用的是 SRWLock
//! 而不是 CriticalSection，这样做是因为：
//!
//! 1. 根据
//!    在 Windows 8 和 Windows 7 上做的基准测试，SRWLock 比 CriticalSection 快好几倍。
//!
//! 2. CriticalSection 允许递归加锁，而 SRWLock 会死锁。
//!    Unix 上的实现也会死锁，所以我们更倾向于保持一致。
//!    更多细节见 #19962。
//!
//! 3. 虽然 CriticalSection 是公平的而 SRWLock 不是，但 Rust 目前的方针
//!    是不保证公平性。

use crate::cell::UnsafeCell;
use crate::sys::c;

pub struct Mutex {
    srwlock: UnsafeCell<c::SRWLOCK>,
}

unsafe impl Send for Mutex {}
unsafe impl Sync for Mutex {}

#[inline]
pub unsafe fn raw(m: &Mutex) -> *mut c::SRWLOCK {
    m.srwlock.get()
}

impl Mutex {
    #[inline]
    pub const fn new() -> Mutex {
        Mutex { srwlock: UnsafeCell::new(c::SRWLOCK_INIT) }
    }

    #[inline]
    pub fn lock(&self) {
        unsafe {
            c::AcquireSRWLockExclusive(raw(self));
        }
    }

    #[inline]
    pub fn try_lock(&self) -> bool {
        unsafe { c::TryAcquireSRWLockExclusive(raw(self)) }
    }

    #[inline]
    pub unsafe fn unlock(&self) {
        c::ReleaseSRWLockExclusive(raw(self));
    }
}
