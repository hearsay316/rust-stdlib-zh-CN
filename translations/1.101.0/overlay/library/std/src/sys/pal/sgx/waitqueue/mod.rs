//! 一个供同步原语使用的简单队列实现。
//!
//! 这个队列用来实现条件变量和互斥锁。
//!
//! 这个 API 的使用者应该使用 `WaitVariable<T>` 类型。由于
//! 这个类型不是 `Sync`，所以需要用比如 `SpinMutex` 这样的东西来
//! 保护它，才能允许共享访问。
//!
//! 由于用户空间可能会发送虚假的唤醒，所以唤醒事件的状态会
//! 被记录在飞地（enclave）里。唤醒事件的状态由一把自旋锁保护。
//! 队列以及相关的等待状态都存放在一个 `WaitVariable` 里。

#[cfg(test)]
mod tests;

mod spin_mutex;

use fortanix_sgx_abi::{EV_UNPARK, Tcs, WAIT_INDEFINITE};

pub use self::spin_mutex::{SpinMutex, SpinMutexGuard};
use super::abi::{thread, usercalls};
use crate::num::NonZero;
use crate::ops::{Deref, DerefMut};
use crate::panic::{self, AssertUnwindSafe};
use crate::pin::Pin;
use crate::sys::sync::unsafe_list::{UnsafeList, UnsafeListEntry};
use crate::time::Duration;

/// `WaitQueue` 里的一个队列条目。
struct WaitEntry {
    /// 正在等待的那个线程的 TCS 地址
    tcs: Tcs,
    /// 这个线程是否已经收到被唤醒的通知
    wake: bool,
}

/// 和 `WaitQueue` 存放在一起的数据。这能确保对
/// 队列和这些数据的访问是同步的，因为这个类型本身并不是 `Sync`。
///
/// 这个 API 的使用者应该用某种同步原语来保护共享
/// 访问。`WaitVariable::new` 是唯一的构造函数，它用的是
/// `SpinMutex`。
pub struct WaitVariable<T> {
    queue: WaitQueue,
    lock: T,
}

impl<T> WaitVariable<T> {
    pub fn lock_var(&self) -> &T {
        &self.lock
    }

    pub fn lock_var_mut(self: Pin<&mut Self>) -> &mut T {
        // SAFETY: `lock` is not structurally pinned: a pinned `WaitVariable`
        // makes no promise that `T` is pinned.
        unsafe { &mut self.get_unchecked_mut().lock }
    }

    fn queue(self: Pin<&mut Self>) -> Pin<&mut WaitQueue> {
        // SAFETY: `queue` is structurally pinned: a pinned `WaitVariable`
        // pins it, and it is never moved out of it.
        unsafe { self.map_unchecked_mut(|this| &mut this.queue) }
    }

    /// 在堆上创建一个由互斥锁保护的 `WaitVariable`，并把它的队列的
    /// 链表初始化好。初始化会让这个链表引用它自己，而且
    /// 发生在固定（pin）之前：只有那个 `Box` 指针会被移动到
    /// `Pin` 里，堆上的那块分配本身从不移动。
    pub fn new(value: T) -> Pin<Box<SpinMutex<WaitVariable<T>>>> {
        // SAFETY: `init` is called below, before the queue is otherwise used
        // or dropped.
        let queue = unsafe { WaitQueue::new() };
        let result = Box::new(SpinMutex::new(WaitVariable { queue, lock: value }));
        result.lock().queue.inner.init();
        Box::into_pin(result)
    }
}

#[derive(Copy, Clone)]
pub enum NotifiedTcs {
    Single(Tcs),
    All { _count: NonZero<usize> },
}

/// 一个 RAII 守卫，它在被丢弃时会通知一组目标线程，并且
/// 解锁一个互斥锁。
pub struct WaitGuard<'a, T: 'a> {
    mutex_guard: Option<Pin<SpinMutexGuard<'a, WaitVariable<T>>>>,
    notified_tcs: NotifiedTcs,
}

/// 一个队列，里面是正在等待某个同步原语的线程。
///
/// `UnsafeList` 的条目分配在等待线程自己的栈上。这样
/// 就避免了堆分配器里可能出现的任何全局加锁。这是
/// 安全的，因为在收到通知之前，等待线程不会从那个栈帧返回；
/// 发通知的线程则会确保在发送唤醒事件之前，
/// 先清理掉所有指向这些链表条目的引用。
// The safety requirements of `UnsafeList` are upheld as follows:
//
// * All list operations are performed while holding the lock of the
//   `SpinMutex` around the `WaitVariable` containing the list.
// * A waiting thread pushes a stack-allocated entry and does not invalidate
//   it while it is in the list: it only accesses the entry through the
//   reference `push` returned, reading `wake` under the `WaitEntry`'s own
//   `SpinMutex`.
// * `push` -> `pop`: a notifying thread pops the entry and sets `wake` under
//   the `WaitEntry`'s `SpinMutex`; when that mutex is released, the thread
//   will no longer access the entry (guaranteed by the mutex guard). The
//   waiting thread only returns from the stack frame containing the entry
//   once it observes `wake == true` under that same mutex, so the entry is
//   only deallocated after the notifying thread's last access to it.
// * `push` -> `remove`: on a timeout, `wait_timeout` re-acquires the queue
//   lock and checks `wake`: the entry is still in the list if and only if
//   `wake` is not set, because notifying threads always `pop` an entry
//   before setting its `wake`. Only if the entry is still in the list is it
//   removed.
// * Besides as described, no other exclusive references to the entry are
//   taken.
pub struct WaitQueue {
    // We use an inner Mutex here to protect the data in the face of spurious
    // wakeups.
    inner: UnsafeList<SpinMutex<WaitEntry>>,
}
unsafe impl Send for WaitQueue {}

impl<'a, T> Deref for WaitGuard<'a, T> {
    type Target = Pin<SpinMutexGuard<'a, WaitVariable<T>>>;

    fn deref(&self) -> &Self::Target {
        self.mutex_guard.as_ref().unwrap()
    }
}

impl<'a, T> DerefMut for WaitGuard<'a, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.mutex_guard.as_mut().unwrap()
    }
}

impl<'a, T> Drop for WaitGuard<'a, T> {
    fn drop(&mut self) {
        drop(self.mutex_guard.take());
        let target_tcs = match self.notified_tcs {
            NotifiedTcs::Single(tcs) => Some(tcs),
            NotifiedTcs::All { .. } => None,
        };
        rtunwrap!(Ok, usercalls::send(EV_UNPARK, target_tcs));
    }
}

impl WaitQueue {
    /// 创建一个新队列。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须先初始化队列的链表（`UnsafeList::init`），
    /// 然后才能对这个队列做任何其他使用，包括丢弃它。
    /// `WaitVariable::new` 是包含它的那个结构的
    /// 唯一构造函数，它会做这件事。
    pub const unsafe fn new() -> Self {
        // SAFETY: the caller upholds `UnsafeList::new`'s contract (see this
        // function's safety requirements).
        WaitQueue { inner: unsafe { UnsafeList::new() } }
    }

    fn inner(self: Pin<&mut Self>) -> Pin<&mut UnsafeList<SpinMutex<WaitEntry>>> {
        // SAFETY: `inner` is structurally pinned: a pinned `WaitQueue` pins
        // it, and it is never moved out of it.
        unsafe { self.map_unchecked_mut(|this| &mut this.inner) }
    }

    /// 把调用它的线程加入 `WaitVariable` 的等待队列，然后等待，
    /// 直到出现唤醒事件为止。
    ///
    /// 在这个线程被唤醒之前，这个函数不会返回。如果 `before_wait` 发生了 panic，
    /// 这个函数就会中止程序。
    pub fn wait<T, F: FnOnce()>(
        mut guard: Pin<SpinMutexGuard<'_, WaitVariable<T>>>,
        before_wait: F,
    ) {
        // very unsafe: check requirements of UnsafeList::push
        unsafe {
            let mut entry = UnsafeListEntry::new(SpinMutex::new(WaitEntry {
                tcs: thread::current(),
                wake: false,
            }));
            let entry = guard.as_mut().queue().inner().push(&mut entry);
            drop(guard);
            if let Err(_e) = panic::catch_unwind(AssertUnwindSafe(|| before_wait())) {
                rtabort!("Panic before wait on wakeup event")
            }
            while !entry.lock().wake {
                // `entry.wake` is only set in `notify_one` and `notify_all` functions. Both ensure
                // the entry is removed from the queue _before_ setting this bool. There are no
                // other references to `entry`.
                // don't panic, this would invalidate `entry` during unwinding
                let eventset = rtunwrap!(Ok, usercalls::wait(EV_UNPARK, WAIT_INDEFINITE));
                rtassert!(eventset & EV_UNPARK == EV_UNPARK);
            }
        }
    }

    /// 把调用它的线程加入 `WaitVariable` 的等待队列，然后等待，
    /// 直到出现唤醒事件或者超时。如果观察到了事件，就返回 true。
    /// 否则，它会把这个调用线程从等待队列里移除。
    /// 如果 `before_wait` 发生了 panic，这个函数就会中止程序。
    pub fn wait_timeout<T, F: FnOnce()>(
        lock: Pin<&SpinMutex<WaitVariable<T>>>,
        timeout: Duration,
        before_wait: F,
    ) -> bool {
        // very unsafe: check requirements of UnsafeList::push
        unsafe {
            let mut entry = UnsafeListEntry::new(SpinMutex::new(WaitEntry {
                tcs: thread::current(),
                wake: false,
            }));
            let entry_lock = lock.lock_pinned().as_mut().queue().inner().push(&mut entry);
            if let Err(_e) = panic::catch_unwind(AssertUnwindSafe(|| before_wait())) {
                rtabort!("Panic before wait on wakeup event or timeout")
            }
            usercalls::wait_timeout(EV_UNPARK, timeout, || entry_lock.lock().wake);
            // acquire the wait queue's lock first to avoid deadlock
            // and ensure no other function can simultaneously access the list
            // (e.g., `notify_one` or `notify_all`)
            let mut guard = lock.lock_pinned();
            let success = entry_lock.lock().wake;
            if !success {
                // nobody is waking us up, so remove our entry from the wait queue.
                guard.as_mut().queue().inner().remove(&mut entry);
            }
            success
        }
    }

    /// 要么在等待队列里找到下一个等待者，要么原样返回那个互斥锁
    /// 守卫。
    ///
    /// 如果找到了等待者，就会返回一个 `WaitGuard`，它被丢弃时
    /// 会通知那个等待者。
    pub fn notify_one<T>(
        mut guard: Pin<SpinMutexGuard<'_, WaitVariable<T>>>,
    ) -> Result<WaitGuard<'_, T>, Pin<SpinMutexGuard<'_, WaitVariable<T>>>> {
        // SAFETY: lifetime of the pop() return value is limited to the map
        // closure (The closure return value is 'static). The underlying
        // stack frame won't be freed until after the lock on the queue is released
        // (i.e., `guard` is dropped).
        unsafe {
            let tcs = guard.as_mut().queue().inner().pop().map(|entry| -> Tcs {
                let mut entry_guard = entry.lock();
                entry_guard.wake = true;
                entry_guard.tcs
            });

            if let Some(tcs) = tcs {
                Ok(WaitGuard { mutex_guard: Some(guard), notified_tcs: NotifiedTcs::Single(tcs) })
            } else {
                Err(guard)
            }
        }
    }

    /// 要么在等待队列里找到所有等待者，要么原样返回那个互斥锁
    /// 守卫。
    ///
    /// 如果至少找到了一个等待者，就会返回一个 `WaitGuard`，它
    /// 被丢弃时会通知所有等待者。
    pub fn notify_all<T>(
        mut guard: Pin<SpinMutexGuard<'_, WaitVariable<T>>>,
    ) -> Result<WaitGuard<'_, T>, Pin<SpinMutexGuard<'_, WaitVariable<T>>>> {
        // SAFETY: lifetime of the pop() return values are limited to the
        // while loop body. The underlying stack frames won't be freed until
        // after the lock on the queue is released (i.e., `guard` is dropped).
        unsafe {
            let mut count = 0;
            while let Some(entry) = guard.as_mut().queue().inner().pop() {
                count += 1;
                let mut entry_guard = entry.lock();
                entry_guard.wake = true;
            }

            if let Some(count) = NonZero::new(count) {
                Ok(WaitGuard {
                    mutex_guard: Some(guard),
                    notified_tcs: NotifiedTcs::All { _count: count },
                })
            } else {
                Err(guard)
            }
        }
    }
}
