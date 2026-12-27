//! 依赖操作系统的函数
//!
//! `Error` 需要操作系统提供的功能才能解释原始的操作系统错误，但
//! 在 `alloc` 里我们不能链接任何东西。因此，我们限制
//! 在 `std` 中由原始操作系统错误创建 `Error` 的做法，并要求在创建时
//! 提供一个操作虚表（vtable，一张函数指针表）。

// FIXME: replace this with externally implementable items once they are more stable

use super::{ErrorKind, OsFunctions, RawOsError};
use crate::fmt;
use crate::sync::atomic;

/// 这些默认函数其实执行不到，但写上它们只是为了保险。
static OS_FUNCTIONS: atomic::AtomicPtr<OsFunctions> =
    atomic::AtomicPtr::new(OsFunctions::DEFAULT as *const _ as *mut _);

fn get_os_functions() -> &'static OsFunctions {
    // SAFETY:
    //  * `OS_FUNCTIONS` is initially a pointer to `OsFunctions::DEFAULT`, which is valid for a static lifetime.
    //  * `OS_FUNCTIONS` can only be changed by `set_functions`, which only accepts `&'static OsFunctions`.
    //  * Therefore, `OS_FUNCTIONS` must always contain a valid non-null pointer with a static lifetime.
    //  * `Relaxed` ordering is sufficient as the only way to write to `OS_FUNCTIONS` is through
    //    `set_functions`, which has as a safety precondition that any value passed in must
    //    be constant and not created during runtime.
    unsafe { &*OS_FUNCTIONS.load(atomic::Ordering::Relaxed) }
}

/// # <a id="safety"></a>安全要求
///
/// 传入的引用必须指向完全恒定不变的数据；它
/// 不能是在运行时创建的。
#[inline]
pub(super) unsafe fn set_functions(f: &'static OsFunctions) {
    #[cold]
    fn set_functions_inner(f: &'static OsFunctions) {
        OS_FUNCTIONS.store(f as *const _ as *mut _, atomic::Ordering::Relaxed);
    }

    if OS_FUNCTIONS.load(atomic::Ordering::Relaxed) != f as *const _ as *mut _ {
        set_functions_inner(f);
    }
}

#[inline]
pub(super) fn format_os_error(errno: RawOsError, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
    let f = get_os_functions();
    (f.format_os_error)(errno, fmt)
}

#[inline]
pub(super) fn decode_error_kind(errno: RawOsError) -> ErrorKind {
    let f = get_os_functions();
    (f.decode_error_kind)(errno)
}

#[inline]
pub(super) fn is_interrupted(errno: RawOsError) -> bool {
    let f = get_os_functions();
    (f.is_interrupted)(errno)
}
