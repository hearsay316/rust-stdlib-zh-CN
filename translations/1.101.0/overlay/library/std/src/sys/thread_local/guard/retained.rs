//! 自己运行所有 TLS 析构函数、然后才运行
//! [`crate::rt::thread_cleanup`] 的 guard，绝不会在清理之前释放没有
//! 析构函数的键的值。因此，本地指针不需要析构函数。

pub const LOCAL_POINTER_NEEDS_DTOR: bool = false;

/// 只被 `local_pointer!` 的 `keep` 析构函数引用，而它
/// 在这里从来不会被注册（`LOCAL_POINTER_NEEDS_DTOR` 是 `false`）。
pub fn cleanup_pending() -> bool {
    rtabort!("`cleanup_pending` called although `LOCAL_POINTER_NEEDS_DTOR` is false")
}
