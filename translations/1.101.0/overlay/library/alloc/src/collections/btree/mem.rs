use core::{intrinsics, mem, ptr};

/// 这里会替换独占引用 `v`（只允许这一处访问的引用）指向的值。
/// 替换时会调用相应的函数。
///
/// 如果闭包 `change`（这里传入的可调用代码）发生 panic（程序遇到错误而停止当前操作），整个进程都会立即终止。
#[allow(dead_code)] // keep as illustration and for future use
#[inline]
pub(super) fn take_mut<T>(v: &mut T, change: impl FnOnce(T) -> T) {
    replace(v, |value| (change(value), ()))
}

/// 这里会替换独占引用 `v`（只允许这一处访问的引用）指向的值。
/// 替换时会调用相应的函数，并返回在这个过程中得到的结果。
///
/// 如果闭包 `change`（这里传入的可调用代码）发生 panic（程序遇到错误而停止当前操作），整个进程都会立即终止。
#[inline]
pub(super) fn replace<T, R>(v: &mut T, change: impl FnOnce(T) -> (T, R)) -> R {
    struct PanicGuard;
    impl Drop for PanicGuard {
        fn drop(&mut self) {
            intrinsics::abort_immediate()
        }
    }
    let guard = PanicGuard;
    // SAFETY: v is valid for reads and we write a new value before returning.
    let value = unsafe { ptr::read(v) };
    let (new_value, ret) = change(value);
    // SAFETY: new_value is T and v is valid for writes.
    unsafe {
        ptr::write(v, new_value);
    }
    mem::forget(guard);
    ret
}
