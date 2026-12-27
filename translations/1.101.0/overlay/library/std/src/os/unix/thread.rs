//! 对 [`std::thread`] 模块中基本类型的 Unix 特有扩展。
//!
//! [`std::thread`]: crate::thread

#![stable(feature = "thread_extensions", since = "1.9.0")]

use crate::macros::rustdoc_skip_body;
#[allow(deprecated)]
use crate::os::unix::raw::pthread_t;
use crate::sys::{AsInner, IntoInner};
use crate::thread::JoinHandle;

#[stable(feature = "thread_extensions", since = "1.9.0")]
#[allow(deprecated)]
pub type RawPthread = pthread_t;

/// 对 [`JoinHandle`] 的 Unix 特有扩展。
#[stable(feature = "thread_extensions", since = "1.9.0")]
pub trait JoinHandleExt {
    /// 提取原始的 pthread_t，不接管所有权
    #[stable(feature = "thread_extensions", since = "1.9.0")]
    fn as_pthread_t(&self) -> RawPthread;

    /// 消耗这个线程，返回原始的 pthread_t
    ///
    /// 这个函数把底层 pthread_t 的**所有权转移**
    /// 给调用者。调用者就成了这个 pthread_t 的唯一所有者，
    /// 必须在不再需要这个 pthread_t 时对它执行 detach 或者 join。
    #[stable(feature = "thread_extensions", since = "1.9.0")]
    fn into_pthread_t(self) -> RawPthread;
}

#[stable(feature = "thread_extensions", since = "1.9.0")]
impl<T> JoinHandleExt for JoinHandle<T> {
    // This is an int2ptr cast on some platforms (e.g., *-musl) where RawPthread
    // is an integer but libc::pthread_t is a pointer. Exposed provenance is the
    // safe choice here, but `as` also works when it's int2int or ptr2ptr.
    #[allow(implicit_provenance_casts)]
    #[rustdoc_skip_body]
    fn as_pthread_t(&self) -> RawPthread {
        self.as_inner().id() as RawPthread
    }

    #[allow(implicit_provenance_casts)] // see above for why
    #[rustdoc_skip_body]
    fn into_pthread_t(self) -> RawPthread {
        self.into_inner().into_id() as RawPthread
    }
}
