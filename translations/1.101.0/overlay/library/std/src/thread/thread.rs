use super::id::ThreadId;
use super::main_thread;
use crate::alloc::System;
use crate::ffi::CStr;
use crate::fmt;
use crate::pin::Pin;
use crate::sync::{Arc, OnceLock};
use crate::sys::sync::Parker;
use crate::sys::thread as imp;
use crate::time::Duration;

// This module ensures private fields are kept private, which is necessary to enforce the safety requirements.
mod thread_name_string {
    use crate::ffi::{CStr, CString};
    use crate::str;

    /// 和 `String` 一样，它保证是 UTF-8 编码；和 `CString` 一样，它以空字符结尾。
    pub(crate) struct ThreadNameString {
        inner: CString,
    }

    impl From<String> for ThreadNameString {
        fn from(s: String) -> Self {
            Self {
                inner: CString::new(s).expect("thread name may not contain interior null bytes"),
            }
        }
    }

    impl ThreadNameString {
        pub(crate) fn as_cstr(&self) -> &CStr {
            &self.inner
        }

        pub(crate) fn as_str(&self) -> &str {
            // SAFETY: `ThreadNameString` is guaranteed to be UTF-8.
            unsafe { str::from_utf8_unchecked(self.inner.to_bytes()) }
        }
    }
}

use thread_name_string::ThreadNameString;

/// `Thread` 句柄的内部表示
///
/// 我们显式设定了对齐，以兑现 Thread::into_raw 里做出的保证。这
/// 让应用程序可以把额外的元数据位塞进对齐空出来的低位里，在
/// 使用原子操作时这相当有用。
#[repr(align(8))]
struct Inner {
    name: Option<ThreadNameString>,
    id: ThreadId,
    os_id: OnceLock<u64>,
    parker: Parker,
}

impl Inner {
    fn parker(self: Pin<&Self>) -> Pin<&Parker> {
        unsafe { Pin::map_unchecked(self, |inner| &inner.parker) }
    }
}

#[derive(Clone)]
#[stable(feature = "rust1", since = "1.0.0")]
/// 指向一个线程的句柄。
///
/// 线程用 `Thread` 类型来表示，你可以通过下面两种
/// 办法之一拿到它：
///
/// * 新建一个线程（spawn），比如用 [`thread::spawn`]
///   函数来创建线程，然后在返回的 [`JoinHandle`] 上调用 [`thread`] 方法。
/// * 获取当前线程：使用 [`thread::current`] 函数。
///
/// 即使线程不是由这个模块的接口创建出来的，[`thread::current`]
/// 函数也照样能用。
///
/// 通常没必要自己创建 `Thread` 结构体，
/// 而应该用 `spawn` 这样的函数来创建新线程；更多细节
/// 请看 [`Builder`] 和 [`spawn`] 的文档。
///
/// [`thread::spawn`]: super::spawn
/// [`thread`]: super::JoinHandle::thread
/// [`JoinHandle`]: super::JoinHandle
/// [`thread::current`]: super::current::current
/// [`Builder`]: super::Builder
/// [`spawn`]: super::spawn
pub struct Thread {
    // We use the System allocator such that creating or dropping this handle
    // does not interfere with a potential Global allocator using thread-local
    // storage.
    inner: Pin<Arc<Inner, System>>,
}

impl Thread {
    pub(crate) fn new(id: ThreadId, name: Option<String>) -> Thread {
        let name = name.map(ThreadNameString::from);

        // We have to use `unsafe` here to construct the `Parker` in-place,
        // which is required for the UNIX implementation.
        //
        // SAFETY: We pin the Arc immediately after creation, so its address never
        // changes.
        let inner = unsafe {
            let mut arc = Arc::<Inner, _>::new_uninit_in(System);
            let ptr = Arc::get_mut_unchecked(&mut arc).as_mut_ptr();
            (&raw mut (*ptr).name).write(name);
            (&raw mut (*ptr).id).write(id);
            (&raw mut (*ptr).os_id).write(OnceLock::new());
            Parker::new_in_place(&raw mut (*ptr).parker);
            Pin::new_unchecked(arc.assume_init())
        };

        Thread { inner }
    }

    /// 为调用这个函数的线程创建一个句柄，并记录它的操作系统 id。
    ///
    /// `id` 必须是调用线程自己的 `ThreadId`。
    ///
    /// 这里不接收名字参数，因为把名字传给 `Thread::new` 会通过
    /// 全局分配器分配内存，而文档已经写明 `thread::current` 从不使用全局分配器。
    pub(crate) fn new_current(id: ThreadId) -> Thread {
        let thread = Thread::new(id, None);
        thread.set_os_id_to_current();
        thread
    }

    /// 把调用线程的操作系统 id（由
    /// `imp::current_os_id` 报告的那个值）记录到这个句柄里。
    ///
    /// 只能从这个句柄所属的那个线程里调用。新创建（spawn）
    /// 出来的线程会在自己开始运行时亲自调用它，因为到那时它的句柄
    /// 已经存在了。
    ///
    /// `imp::current_os_id` 不能通过全局分配器分配内存，也不能调用
    /// `thread::current`。
    pub(crate) fn set_os_id_to_current(&self) {
        if let Some(os_id) = imp::current_os_id() {
            if self.inner.os_id.set(os_id).is_err() {
                rtabort!("thread OS id already set");
            }
        }
    }

    /// 和公开的 [`park`] 类似，但可以在任意一个句柄上调用。用它来
    /// 让 TLS（线程本地存储）的析构函数里也能进行 park（让线程停下来等待）。
    ///
    /// # <a id="safety"></a>安全要求
    /// 只能从这个句柄所属的那个线程里调用。
    ///
    /// [`park`]: super::park
    pub(crate) unsafe fn park(&self) {
        unsafe { self.inner.as_ref().parker().park() }
    }

    /// 和公开的 [`park_timeout`] 类似，但可以在任意一个句柄上调用。用它来
    /// 让 TLS（线程本地存储）的析构函数里也能进行 park。
    ///
    /// # <a id="safety"></a>安全要求
    /// 只能从这个句柄所属的那个线程里调用。
    ///
    /// [`park_timeout`]: super::park_timeout
    pub(crate) unsafe fn park_timeout(&self, dur: Duration) {
        unsafe { self.inner.as_ref().parker().park_timeout(dur) }
    }

    /// 如果这个句柄的令牌（token）还不可用，就以原子操作（不可分割的一步）让它变为可用。
    ///
    /// 每个线程都自带一些基础的底层阻塞支持（让线程停下来等待），通过
    /// [`park`] 函数和 `unpark()` 方法来使用。它们可以用来
    /// 实现一种更省 CPU 的自旋锁。
    ///
    /// 更多细节请看[park 的文档][park documentation]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::thread;
    /// use std::time::Duration;
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// static QUEUED: AtomicBool = AtomicBool::new(false);
    ///
    /// let parked_thread = thread::Builder::new()
    ///     .spawn(|| {
    ///         println!("Parking thread");
    ///         QUEUED.store(true, Ordering::Release);
    ///         thread::park();
    ///         println!("Thread unparked");
    ///     })
    ///     .unwrap();
    ///
    /// // Let some time pass for the thread to be spawned.
    /// thread::sleep(Duration::from_millis(10));
    ///
    /// // Wait until the other thread is queued.
    /// // This is crucial! It guarantees that the `unpark` below is not consumed
    /// // by some other code in the parked thread (e.g. inside `println!`).
    /// while !QUEUED.load(Ordering::Acquire) {
    ///     // Spinning is of course inefficient; in practice, this would more likely be
    ///     // a dequeue where we have no work to do if there's nobody queued.
    ///     std::hint::spin_loop();
    /// }
    ///
    /// println!("Unpark the thread");
    /// parked_thread.thread().unpark();
    ///
    /// parked_thread.join().unwrap();
    /// ```
    ///
    /// [`park`]: super::park
    /// [park documentation]: super::park
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn unpark(&self) {
        self.inner.as_ref().parker().unpark();
    }

    /// 获取这个线程的唯一标识符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::thread;
    ///
    /// let other_thread = thread::spawn(|| {
    ///     thread::current().id()
    /// });
    ///
    /// let other_thread_id = other_thread.join().unwrap();
    /// assert!(thread::current().id() != other_thread_id);
    /// ```
    #[stable(feature = "thread_id", since = "1.19.0")]
    #[must_use]
    pub fn id(&self) -> ThreadId {
        self.inner.id
    }

    /// 获取操作系统分配给这个线程的 id，前提是这个 id 存在
    /// 而且能被读取。
    ///
    /// 这是在 `ps` 和 `top` 这类工具、调试器以及
    /// 崩溃日志里显示的那个 id；[`ThreadId`] 则不同，并不保证它和这个 id
    /// 有什么关系。在没有操作系统可见线程 id 的平台上（比如 SGX），这个值
    /// 可能是另外某个每个线程各不相同的值（在 SGX 上就是这个线程的地址），
    /// 这类工具认不出它。`None` 表示没能记录下 id：
    /// 可能是线程还没开始运行，也可能是这个平台没办法读取
    /// 这样的 id。
    ///
    /// 操作系统可能会把已经退出的线程的 id 重新分配给别人，而
    /// `Thread` 句柄可以比它所指的那个线程活得更久。在 `fork`（创建子进程）之后，
    /// 子进程里记录的 id 指的仍然是父进程里的那个线程；它
    /// 不会被重新读取。只有在 id 被重复使用或者已经过期也不会造成问题的地方才使用它，
    /// 比如写日志。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(thread_os_id)]
    /// use std::thread;
    ///
    /// let spawned = thread::spawn(|| thread::current().os_id()).join().unwrap();
    /// if spawned.is_some() {
    ///     assert_ne!(spawned, thread::current().os_id());
    /// }
    /// ```
    #[unstable(feature = "thread_os_id", issue = "160215")]
    #[must_use]
    pub fn os_id(&self) -> Option<u64> {
        self.inner.os_id.get().copied()
    }

    /// 获取这个线程的名字。
    ///
    /// 想进一步了解有名字的线程，请看
    /// [模块层面的这份文档][naming-threads]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 默认情况下，线程是没有指定名字的：
    ///
    /// ```
    /// use std::thread;
    ///
    /// let builder = thread::Builder::new();
    ///
    /// let handler = builder.spawn(|| {
    ///     assert!(thread::current().name().is_none());
    /// }).unwrap();
    ///
    /// handler.join().unwrap();
    /// ```
    ///
    /// 指定了名字的线程：
    ///
    /// ```
    /// use std::thread;
    ///
    /// let builder = thread::Builder::new()
    ///     .name("foo".into());
    ///
    /// let handler = builder.spawn(|| {
    ///     assert_eq!(thread::current().name(), Some("foo"))
    /// }).unwrap();
    ///
    /// handler.join().unwrap();
    /// ```
    ///
    /// [naming-threads]: ./index.html#naming-threads
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        if let Some(name) = &self.inner.name {
            Some(name.as_str())
        } else if main_thread::get() == Some(self.inner.id) {
            Some("main")
        } else {
            None
        }
    }

    /// 消耗掉这个 `Thread`，返回一个裸指针。
    ///
    /// 为了避免内存泄漏（用完的内存一直没被释放），必须把这个指针
    /// 用 [`Thread::from_raw`] 转回成一个 `Thread`。这个指针
    /// 保证至少按 8 字节对齐（它的地址一定能被 8 整除）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(thread_raw)]
    ///
    /// use std::thread::{self, Thread};
    ///
    /// let thread = thread::current();
    /// let id = thread.id();
    /// let ptr = Thread::into_raw(thread);
    /// unsafe {
    ///     assert_eq!(Thread::from_raw(ptr).id(), id);
    /// }
    /// ```
    #[unstable(feature = "thread_raw", issue = "97523")]
    pub fn into_raw(self) -> *const () {
        // Safety: We only expose an opaque pointer, which maintains the `Pin` invariant.
        let inner = unsafe { Pin::into_inner_unchecked(self.inner) };
        Arc::into_raw_with_allocator(inner).0 as *const ()
    }

    /// 从一个裸指针（不带任何安全保证的原始指针）创建一个 `Thread`。
    ///
    /// 这个裸指针必须是之前
    /// 调用 [`Thread::into_raw`] 得到的。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数是不安全的（unsafe），因为使用不当可能导致
    /// 内存不安全，即使返回的 `Thread` 从来没有
    /// 被访问过。
    ///
    /// 如果用来创建 `Thread` 的指针不是
    /// [`Thread::into_raw`] 返回的，就属于**未定义行为**。
    ///
    /// 对同一个裸指针调用这个函数两次，
    /// 如果两个 `Thread` 实例都被丢弃（drop），就可能导致重复释放内存。
    #[unstable(feature = "thread_raw", issue = "97523")]
    pub unsafe fn from_raw(ptr: *const ()) -> Thread {
        // Safety: Upheld by caller.
        unsafe {
            Thread { inner: Pin::new_unchecked(Arc::from_raw_in(ptr as *const Inner, System)) }
        }
    }

    pub(crate) fn cname(&self) -> Option<&CStr> {
        if let Some(name) = &self.inner.name {
            Some(name.as_cstr())
        } else if main_thread::get() == Some(self.inner.id) {
            Some(c"main")
        } else {
            None
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for Thread {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Thread")
            .field("id", &self.id())
            .field("name", &self.name())
            .finish_non_exhaustive()
    }
}
