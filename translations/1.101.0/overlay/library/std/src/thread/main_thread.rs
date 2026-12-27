//! 存放主线程的 ID。
//!
//! 主线程的线程句柄是按需延迟创建的，这甚至可能
//! 发生在 main 函数运行之前。由于在这种情况下，并不是每个平台都有办法识别出主
//! 线程——macOS 的 `pthread_main_np` 函数是一个著名的
//! 例外——所以那时我们没法给它分配正确的名字。于是，在我们的
//! 运行时启动代码里，我们记下主线程的线程 ID（通过
//! 这个模块的 `set` 函数），并从那时起用它来识别主线程。
//! 这样做很可靠，还有一个额外的好处：即使线程句柄已经被销毁，
//! 我们仍然能在主线程上报告出正确的线程名。
//! 不过要注意，这也意味着在 main 函数之前运行的函数里，
//! 报告出来的线程名会是不正确的，但这一点我们只能接受。

cfg_select! {
    target_has_atomic = "64" => {
        use super::id::ThreadId;
        use crate::sync::atomic::Ordering::Relaxed;
        use crate::sync::atomic::{Atomic, AtomicU64};

        static MAIN: Atomic<u64> = AtomicU64::new(0);

        pub(super) fn get() -> Option<ThreadId> {
            ThreadId::from_u64(MAIN.load(Relaxed))
        }

        /// # <a id="safety"></a>安全要求
        /// 只能调用一次。
        pub(crate) unsafe fn set(id: ThreadId) {
            MAIN.store(id.as_u64().get(), Relaxed)
        }
    }
    _ => {
        use super::id::ThreadId;
        use crate::mem::MaybeUninit;
        use crate::sync::atomic::Ordering::{Acquire, Release};
        use crate::sync::atomic::{Atomic, AtomicBool};

        static INIT: Atomic<bool> = AtomicBool::new(false);
        static mut MAIN: MaybeUninit<ThreadId> = MaybeUninit::uninit();

        pub(super) fn get() -> Option<ThreadId> {
            if INIT.load(Acquire) { Some(unsafe { MAIN.assume_init() }) } else { None }
        }

        /// # <a id="safety"></a>安全要求
        /// 只能调用一次。
        pub(crate) unsafe fn set(id: ThreadId) {
            unsafe { MAIN = MaybeUninit::new(id) };
            INIT.store(true, Release);
        }
    }
}
