//! 线程局部的通道上下文。

use super::select::Selected;
use super::waker::current_thread_id;
use crate::cell::Cell;
use crate::ptr;
use crate::sync::Arc;
use crate::sync::atomic::{Atomic, AtomicPtr, AtomicUsize, Ordering};
use crate::thread::{self, Thread};
use crate::time::Instant;

/// 线程局部的上下文。
#[derive(Debug, Clone)]
pub(crate) struct Context {
    inner: Arc<Inner>,
}

/// `Context` 的内部表示。
#[derive(Debug)]
struct Inner {
    /// 被选中的操作。
    select: Atomic<usize>,

    /// 另一个线程可以在其中存放一个指向它的 `Packet` 的指针的槽位。
    packet: Atomic<*mut ()>,

    /// 线程句柄。
    thread: Thread,

    /// 线程 id。
    thread_id: usize,
}

impl Context {
    /// 在闭包执行期间创建一个新的上下文。
    #[inline]
    pub(crate) fn with<F, R>(f: F) -> R
    where
        F: FnOnce(&Context) -> R,
    {
        thread_local! {
            /// 缓存的线程局部上下文。
            static CONTEXT: Cell<Option<Context>> = Cell::new(Some(Context::new()));
        }

        let mut f = Some(f);
        let mut f = |cx: &Context| -> R {
            let f = f.take().unwrap();
            f(cx)
        };

        CONTEXT
            .try_with(|cell| match cell.take() {
                None => f(&Context::new()),
                Some(cx) => {
                    cx.reset();
                    let res = f(&cx);
                    cell.set(Some(cx));
                    res
                }
            })
            .unwrap_or_else(|_| f(&Context::new()))
    }

    /// 创建一个新的 `Context`。
    #[cold]
    fn new() -> Context {
        Context {
            inner: Arc::new(Inner {
                select: AtomicUsize::new(Selected::Waiting.into()),
                packet: AtomicPtr::new(ptr::null_mut()),
                thread: thread::current_or_unnamed(),
                thread_id: current_thread_id(),
            }),
        }
    }

    /// 重置 `select` 和 `packet`。
    #[inline]
    fn reset(&self) {
        self.inner.select.store(Selected::Waiting.into(), Ordering::Release);
        self.inner.packet.store(ptr::null_mut(), Ordering::Release);
    }

    /// 尝试选择一个操作。
    ///
    /// 失败时，会返回之前被选中的操作。
    #[inline]
    pub(crate) fn try_select(&self, select: Selected) -> Result<(), Selected> {
        self.inner
            .select
            .compare_exchange(
                Selected::Waiting.into(),
                select.into(),
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .map(|_| ())
            .map_err(|e| e.into())
    }

    /// 存放一个数据包。
    ///
    /// 这个方法必须在 `try_select` 成功并且有数据包可提供之后调用。
    #[inline]
    pub(crate) fn store_packet(&self, packet: *mut ()) {
        if !packet.is_null() {
            self.inner.packet.store(packet, Ordering::Release);
        }
    }

    /// 等待直到一个操作被选中，并返回它。
    ///
    /// 如果到了截止时间，会选中 `Selected::Aborted`。
    ///
    /// # <a id="safety"></a>安全要求
    /// 只能从这个 `Context` 所属的线程调用。
    #[inline]
    pub(crate) unsafe fn wait_until(&self, deadline: Option<Instant>) -> Selected {
        loop {
            // Check whether an operation has been selected.
            let sel = Selected::from(self.inner.select.load(Ordering::Acquire));
            if sel != Selected::Waiting {
                return sel;
            }

            // If there's a deadline, park the current thread until the deadline is reached.
            if let Some(end) = deadline {
                let now = Instant::now();

                if now < end {
                    // SAFETY: guaranteed by caller.
                    unsafe { self.inner.thread.park_timeout(end - now) };
                } else {
                    // The deadline has been reached. Try aborting select.
                    return match self.try_select(Selected::Aborted) {
                        Ok(()) => Selected::Aborted,
                        Err(s) => s,
                    };
                }
            } else {
                // SAFETY: guaranteed by caller.
                unsafe { self.inner.thread.park() };
            }
        }
    }

    /// 取消停放（unpark）这个上下文所属的线程。
    #[inline]
    pub(crate) fn unpark(&self) {
        self.inner.thread.unpark();
    }

    /// 返回这个上下文所属线程的 id。
    #[inline]
    pub(crate) fn thread_id(&self) -> usize {
        self.inner.thread_id
    }
}
