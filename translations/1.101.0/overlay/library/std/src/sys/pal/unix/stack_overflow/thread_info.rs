//! 类线程局部存储，但它是异步信号安全的。
//!
//! 不幸的是，由于线程局部存储不是异步信号安全的，
//! 我们不能放心地在栈溢出处理函数里使用它。虽然这样做在
//! 大多数平台上都没问题，但在其他平台（比如 GNU/Linux）上
//! 它可能导致未定义行为。幸运的是，POSIX 规范记录了
//! 两个线程特有的值，它们可以在异步信号
//! 处理函数中访问：`pthread_self()` 的值和 `errno` 的地址。由于
//! `pthread_t` 是一个不透明的平台相关类型，所以我们在这里用
//! `errno` 的地址。由于它是线程特有的，并且在
//! 一个线程的整个生存期内都不会改变，我们可以用 `&errno` 作为 `BTreeMap` 的键，
//! 这个 map 里存放的是线程特有的数据。
//!
//! 对这个 map 的并发访问由两把锁来同步——一把外层的
//! [`Mutex`] 和一把内层的自旋锁，这把自旋锁还会记住
//! 锁的持有者是谁：
//! * 自旋锁是主要的同步手段：由于它只
//!   使用原生的原子操作，所以可以放心地在信号处理函数里
//!   使用它；[`Mutex`] 就不同了，它可能不是异步信号安全的。
//! * [`Mutex`] 可以防止初始化逻辑里出现忙等待，因为那里
//!   的所有访问都是在持有 [`Mutex`] 的情况下进行的，这让自旋锁在
//!   常见情况下显得多余。
//! * 最后，通过把 `errno` 的地址用作这把自旋
//!   锁处于锁定状态时的值，我们就能检测出在修改线程
//!   信息的过程中发生 SIGSEGV 的情况。

use crate::collections::BTreeMap;
use crate::hint::spin_loop;
use crate::ops::Range;
use crate::sync::Mutex;
use crate::sync::atomic::{AtomicUsize, Ordering};
use crate::sys::io::errno_location;

pub struct ThreadInfo {
    pub tid: u64,
    pub name: Option<Box<str>>,
    pub guard_page_range: Range<usize>,
}

static LOCK: Mutex<()> = Mutex::new(());
static SPIN_LOCK: AtomicUsize = AtomicUsize::new(0);
// This uses a `BTreeMap` instead of a hashmap since it supports constant
// initialization and automatically reduces the amount of memory used when
// items are removed.
static mut THREAD_INFO: BTreeMap<usize, ThreadInfo> = BTreeMap::new();

struct UnlockOnDrop;

impl Drop for UnlockOnDrop {
    fn drop(&mut self) {
        SPIN_LOCK.store(0, Ordering::Release);
    }
}

/// 如果有，就获取当前线程的信息。
///
/// 调用这个函数可能会让其他线程卡住（如果它们正试图修改
/// 自己的线程信息的话）。因此，调用者应该确保进程
/// 在这个函数被调用后很快就中止。
///
/// 如果 `f` 是异步信号安全的，那么这个函数也保证是异步信号安全的。
pub fn with_current_info<R>(f: impl FnOnce(Option<&ThreadInfo>) -> R) -> R {
    let this = errno_location().addr();
    let mut attempt = 0;
    let _guard = loop {
        // If we are just spinning endlessly, it's very likely that the thread
        // modifying the thread info map has a lower priority than us and will
        // not continue until we stop running. Just give up in that case.
        if attempt == 10_000_000 {
            rtprintpanic!("deadlock in SIGSEGV handler");
            return f(None);
        }

        match SPIN_LOCK.compare_exchange(0, this, Ordering::Acquire, Ordering::Relaxed) {
            Ok(_) => break UnlockOnDrop,
            Err(owner) if owner == this => {
                rtabort!("a thread received SIGSEGV while modifying its stack overflow information")
            }
            // Spin until the lock can be acquired – there is nothing better to
            // do. This is unfortunately a priority hole, but a stack overflow
            // is a fatal error anyway.
            Err(_) => {
                spin_loop();
                attempt += 1;
            }
        }
    };

    // SAFETY: we own the spin lock, so `THREAD_INFO` cannot not be aliased.
    let thread_info = unsafe { &*(&raw const THREAD_INFO) };
    f(thread_info.get(&this))
}

fn spin_lock_in_setup(this: usize) -> UnlockOnDrop {
    loop {
        match SPIN_LOCK.compare_exchange(0, this, Ordering::Acquire, Ordering::Relaxed) {
            Ok(_) => return UnlockOnDrop,
            Err(owner) if owner == this => {
                unreachable!("the thread info setup logic isn't recursive")
            }
            // This function is always called with the outer lock held,
            // meaning the only time locking can fail is if another thread has
            // encountered a stack overflow. Since that will abort the process,
            // we just stop the current thread until that time. We use `pause`
            // instead of spinning to avoid priority inversion.
            // SAFETY: this doesn't have any safety preconditions.
            Err(_) => drop(unsafe { libc::pause() }),
        }
    }
}

pub fn set_current_info(guard_page_range: Range<usize>) {
    let tid = crate::thread::current_os_id();
    let name = crate::thread::with_current_name(|name| name.map(Box::from));

    let this = errno_location().addr();
    let _lock_guard = LOCK.lock();
    let _spin_guard = spin_lock_in_setup(this);

    // SAFETY: we own the spin lock, so `THREAD_INFO` cannot be aliased.
    let thread_info = unsafe { &mut *(&raw mut THREAD_INFO) };
    thread_info.insert(this, ThreadInfo { tid, name, guard_page_range });
}

pub fn delete_current_info() {
    let this = errno_location().addr();
    let _lock_guard = LOCK.lock();
    let _spin_guard = spin_lock_in_setup(this);

    // SAFETY: we own the spin lock, so `THREAD_INFO` cannot not be aliased.
    let thread_info = unsafe { &mut *(&raw mut THREAD_INFO) };
    thread_info.remove(&this);
}
