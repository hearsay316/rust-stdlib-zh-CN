//! `LazyKey` 在 Windows 上的实现。
//!
//! Windows 没有运行析构函数的原生支持，所以我们自己管理一份
//! 析构函数列表，用来记录怎样销毁各个键。然后我们会在之后安装一个
//! 回调，让它在线程退出时被调用，运行所有
//! 该运行的析构函数（见 [`guard`](guard) 模块的文档）。
//!
//! 这个做法很可能需要随着时间改进，不过这个模块尝试实现了一套
//! “穷人版”的析构回调系统。一旦我们拿到了要运行什么的列表，
//! 就遍历所有的键，检查它们的值，如果值
//! 不为空，就运行析构函数（在这之前先把它们设为空）。
//! 我们在循环里这样做几次，以便基本符合 Unix 的语义。如果
//! 过了一小会儿还没到达一个不动点（状态不再变化），那我们就不可避免地
//! 会漏掉（泄漏）一些东西。
//!
//! 这个列表实现为一个由 `LazyKey` 组成的原子单链表，
//! 不支持取消注册。遗憾的是，这意味着我们不能
//! 对 `LazyKey` 里键的创建使用有竞争的初始化，因为那可能
//! 导致析构函数被漏掉。因此，我们通过
//! [`INIT_ONCE`](c::INIT_ONCE) 来同步“键的创建”和“析构函数”（`std` 自己的
//! [`Once`](crate::sync::Once) 不能用，因为它自己可能要用到 TLS）。
//! 对于没有析构函数的键，用有竞争的初始化就足够了。

// FIXME: investigate using a fixed-size array instead, as the maximum number
//        of keys is [limited to 1088](https://learn.microsoft.com/en-us/windows/win32/ProcThread/thread-local-storage).

use crate::cell::UnsafeCell;
use crate::ptr;
use crate::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
use crate::sync::atomic::{Atomic, AtomicPtr, AtomicU32};
use crate::sys::c;
use crate::sys::thread_local::guard;

pub type Key = u32;
type Dtor = unsafe extern "C" fn(*mut u8);

pub struct LazyKey {
    /// 键的值加上一之后的结果。由于 TLS_OUT_OF_INDEXES == u32::MAX
    /// 不是一个合法的键值，这让我们可以把零用作哨兵值（用来表示“特殊状态”的值），
    /// 而不会有溢出的风险。
    key: Atomic<Key>,
    dtor: Option<Dtor>,
    next: Atomic<*mut LazyKey>,
    /// 目前，析构函数不能被取消注册，所以我们不能对键使用
    /// 有竞争的初始化。相反，我们需要同步地进行初始化。
    /// 请使用 Windows 提供的 `Once`，因为它不需要 TLS。
    once: UnsafeCell<c::INIT_ONCE>,
}

#[cold]
fn fail() -> ! {
    rtabort!("Unexpected TLS failure")
}

impl LazyKey {
    #[inline]
    pub const fn new(dtor: Option<Dtor>) -> LazyKey {
        LazyKey {
            key: AtomicU32::new(0),
            dtor,
            next: AtomicPtr::new(ptr::null_mut()),
            once: UnsafeCell::new(c::INIT_ONCE_STATIC_INIT),
        }
    }

    #[inline]
    pub fn force(&'static self) -> Key {
        if self.dtor.is_some() {
            // Needs to be called on all threads where the key might have a non-null value!
            // Otherwise, `run_dtors` might not be called on this thread.
            guard::enable();
        }

        match self.key.load(Acquire).checked_sub(1) {
            None => unsafe { self.init() },
            Some(dec) => dec,
        }
    }

    #[cold]
    unsafe fn init(&'static self) -> Key {
        if self.dtor.is_some() {
            let mut pending = c::FALSE;
            let r = unsafe {
                c::InitOnceBeginInitialize(self.once.get(), 0, &mut pending, ptr::null_mut())
            };
            if r != c::TRUE {
                fail()
            }

            if pending == c::FALSE {
                // Some other thread initialized the key, load it.
                self.key.load(Relaxed).wrapping_sub(1)
            } else {
                let key = unsafe { c::TlsAlloc() };
                if key == c::TLS_OUT_OF_INDEXES {
                    // Since we abort the process, there is no need to wake up
                    // the waiting threads. If this were a panic, the wakeup
                    // would need to occur first in order to avoid deadlock.
                    rtabort!("out of TLS indexes");
                }

                unsafe {
                    // Add ourselves to the `DTORS` list, so that when `run_dtors` gets called,
                    // our dtor is invoked.
                    register_dtor(self);
                }

                // Release-storing the key needs to be the last thing we do.
                // This is because in `fn key()`, other threads will do an acquire load of the key,
                // and if that sees this write then it will entirely bypass the `InitOnce`. We thus
                // need to establish synchronization through `key`. In particular that acquire load
                // must happen-after the register_dtor above, to ensure the dtor actually runs!
                self.key.store(key.wrapping_add(1), Release);

                let r = unsafe { c::InitOnceComplete(self.once.get(), 0, ptr::null_mut()) };
                if r != c::TRUE {
                    fail()
                }

                key
            }
        } else {
            // If there is no destructor to clean up, we can use racy initialization.

            let key = unsafe { c::TlsAlloc() };
            if key == c::TLS_OUT_OF_INDEXES {
                rtabort!("out of TLS indexes");
            }

            match self.key.compare_exchange(0, key.wrapping_add(1), AcqRel, Acquire) {
                Ok(_) => key,
                Err(new) => unsafe {
                    // Some other thread completed initialization first, so destroy
                    // our key and use theirs.
                    let r = c::TlsFree(key);
                    if r != c::TRUE {
                        fail()
                    }
                    new.wrapping_sub(1)
                },
            }
        }
    }
}

unsafe impl Send for LazyKey {}
unsafe impl Sync for LazyKey {}

#[inline]
pub unsafe fn set(key: Key, val: *mut u8) {
    let r = unsafe { c::TlsSetValue(key, val.cast()) };
    // According to MS documentation, `TlsSetValue` returns zero "if it fails"
    if r != c::TRUE {
        fail()
    }
}

#[inline]
pub unsafe fn get(key: Key) -> *mut u8 {
    unsafe { c::TlsGetValue(key).cast() }
}

static DTORS: Atomic<*mut LazyKey> = AtomicPtr::new(ptr::null_mut());

/// 每个键只应调用一次，否则链表里可能
/// 出现环或者断开。
unsafe fn register_dtor(key: &'static LazyKey) {
    let this = <*const LazyKey>::cast_mut(key);
    // Use acquire ordering to pass along the changes done by the previously
    // registered keys when we store the new head with release ordering.
    let mut head = DTORS.load(Acquire);
    loop {
        key.next.store(head, Relaxed);
        match DTORS.compare_exchange_weak(head, this, Release, Acquire) {
            Ok(_) => break,
            Err(new) => head = new,
        }
    }
}

/// 这将会、也必须只由 [`guard`] 里的析构回调来运行。
pub unsafe fn run_dtors() {
    for _ in 0..5 {
        let mut any_run = false;

        // Use acquire ordering to observe key initialization.
        let mut cur = DTORS.load(Acquire);
        while !cur.is_null() {
            let pre_key = unsafe { (*cur).key.load(Acquire) };
            let dtor = unsafe { rtunwrap!(Some, (*cur).dtor) };
            cur = unsafe { (*cur).next.load(Relaxed) };

            // In LazyKey::init, we register the dtor before setting `key`.
            // So if one thread's `run_dtors` races with another thread executing `init` on the same
            // `LazyKey`, we can encounter a key of 0 here. That means this key was never
            // initialized in this thread so we can safely skip it.
            let Some(key) = pre_key.checked_sub(1) else {
                continue;
            };

            // If this is non-zero, then via the `Acquire` load above we synchronized with
            // everything relevant for this key. (It's not clear that this is needed, since the
            // release-acquire pair on DTORS also establishes synchronization, but better safe than
            // sorry.)
            let ptr = unsafe { c::TlsGetValue(key) };
            if !ptr.is_null() {
                unsafe {
                    c::TlsSetValue(key, ptr::null_mut());
                    dtor(ptr as *mut _);
                    any_run = true;
                }
            }
        }

        if !any_run {
            break;
        }
    }
}
