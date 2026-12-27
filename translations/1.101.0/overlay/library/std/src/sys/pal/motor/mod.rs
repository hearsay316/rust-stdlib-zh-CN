#![allow(unsafe_op_in_unsafe_fn)]

use crate::io;
use crate::vec::Vec;

pub(crate) fn map_motor_error(err: moto_rt::Error) -> io::Error {
    let error_code: moto_rt::ErrorCode = err.into();
    io::Error::from_raw_os_error(error_code.into())
}

/// `moto_rt::fs::write_vectored` 所接收的缓冲区列表。
///
/// Unix 会把一个 `[IoSlice]` 直接交给 `writev`，但这只是因为它的 `IoSlice`
/// 在文档里写明了和 `iovec` 是 ABI 兼容的。Motor 使用的是通用的
/// 表示形式，它的布局是故意不指定的，所以这个列表是
/// 通过公开的 `Deref` 重新构建出来的，而不是重新解释得来的。这样
/// 相对于一次文件系统或者进程间通信（IPC）的往返，只多了一次很小的分配，而且既不需要
/// `unsafe`，也不需要假设某个类型和所有其他目标共用。
pub(crate) fn io_slices<'a>(bufs: &'a [io::IoSlice<'_>]) -> Vec<&'a [u8]> {
    bufs.iter().map(|buf| &**buf).collect()
}

/// `moto_rt::fs::read_vectored` 所接收的缓冲区列表。参见 [`io_slices`]。
pub(crate) fn io_slices_mut<'a>(bufs: &'a mut [io::IoSliceMut<'_>]) -> Vec<&'a mut [u8]> {
    bufs.iter_mut().map(|buf| &mut **buf).collect()
}

// Weak: when a program is linked with mlibc (e.g. via the Motor clang
// driver, which always links mlibc's crt1.o), crt1.o's strong motor_start
// must win. mlibc's entry initializes the VDSO vtable and the C runtime
// (TCB, stdio, .init_array constructors) and then calls the C `main`
// that rustc generates, so Rust std works identically in both flows.
#[cfg(not(test))]
#[unsafe(no_mangle)]
#[linkage = "weak"]
pub extern "C" fn motor_start() -> ! {
    // Initialize the runtime.
    moto_rt::start();

    // Call main.
    unsafe extern "C" {
        fn main(_: isize, _: *const *const u8, _: u8) -> i32;
    }
    let result = unsafe { main(0, core::ptr::null(), 0) };

    // Terminate the process.
    moto_rt::process::exit(result)
}

// SAFETY: must be called only once during runtime initialization.
// NOTE: Motor OS uses moto_rt::start() to initialize runtime (see above).
pub unsafe fn init(_argc: isize, _argv: *const *const u8, _sigpipe: u8) {}

// SAFETY: must be called only once during runtime cleanup.
// NOTE: this is not guaranteed to run, for example when the program aborts.
pub unsafe fn cleanup() {}

pub fn unsupported<T>() -> io::Result<T> {
    Err(unsupported_err())
}

pub fn unsupported_err() -> io::Error {
    io::Error::UNSUPPORTED_PLATFORM
}

pub fn abort_internal() -> ! {
    moto_rt::process::exit(-1)
}
