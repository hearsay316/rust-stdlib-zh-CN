//! 类 Linux 系统上的析构函数注册。
//!
//! 从看起来是 2.18 的版本开始，glibc 就附带了
//! `__cxa_thread_atexit_impl` 符号，GCC 和 clang 都用它来调用
//! C++ thread_local 全局变量的析构函数。这个函数做到的正是
//! 我们想要的功能：它会安排一个回调，这个回调会在线程退出时带着
//! 提供的参数被运行。
//!
//! 遗憾的是，我们支持的最低 glibc 版本（在撰写本文时）
//! 是 2.17，所以我们只能弱链接这个符号，并且需要使用
//! [`list`](super::list) 析构函数实现作为后备方案。

use crate::mem::transmute;

pub unsafe fn register(t: *mut u8, dtor: unsafe extern "C" fn(*mut u8)) {
    /// 这样做是必要的，因为 std 默认链接到的 __cxa_thread_atexit_impl 实现
    /// 可能是一个 C 或 C++ 实现，而它并没有
    /// 使用 Clang 的整数规范化选项来编译。
    #[cfg(sanitizer_cfi_normalize_integers)]
    use core::ffi::c_int;
    #[cfg(not(sanitizer_cfi_normalize_integers))]
    #[cfi_encoding = "i"]
    #[repr(transparent)]
    #[allow(non_camel_case_types)]
    pub struct c_int(#[allow(dead_code)] pub core::ffi::c_int);

    unsafe extern "C" {
        #[linkage = "extern_weak"]
        static __dso_handle: *mut u8;
        #[linkage = "extern_weak"]
        static __cxa_thread_atexit_impl: Option<
            extern "C" fn(
                unsafe extern "C" fn(*mut libc::c_void),
                *mut libc::c_void,
                *mut libc::c_void,
            ) -> c_int,
        >;
    }

    if let Some(f) = unsafe { __cxa_thread_atexit_impl }
        && let dso = unsafe { __dso_handle }
        && !dso.is_null()
    {
        unsafe {
            f(
                transmute::<unsafe extern "C" fn(*mut u8), unsafe extern "C" fn(*mut libc::c_void)>(
                    dtor,
                ),
                t.cast(),
                dso as *mut _,
            );
        }
    } else {
        unsafe {
            super::list::register(t, dtor);
        }
    }
}
