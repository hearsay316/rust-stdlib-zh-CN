//! risc0 zkvm 平台的系统绑定
//!
//! 这个模块里是 zkvm 的操作系统层面功能的门面（也就是平台相关的）
//! 实现。
//!
//! 这些东西都还处于非常早期的实验阶段，实际上并不是
//! 为了广泛使用或生产环境而设计的，它们仍然都属于实验性内容。
//! 以后很可能会不断变化。
#![forbid(unsafe_op_in_unsafe_fn)]

pub const WORD_SIZE: usize = size_of::<u32>();

pub mod abi;

use crate::io as std_io;

// SAFETY: must be called only once during runtime initialization.
// NOTE: this is not guaranteed to run, for example when Rust code is called externally.
pub unsafe fn init(_argc: isize, _argv: *const *const u8, _sigpipe: u8) {}

// SAFETY: must be called only once during runtime cleanup.
// NOTE: this is not guaranteed to run, for example when the program aborts.
pub unsafe fn cleanup() {}

pub fn unsupported<T>() -> std_io::Result<T> {
    Err(unsupported_err())
}

pub fn unsupported_err() -> std_io::Error {
    std_io::Error::UNSUPPORTED_PLATFORM
}

pub fn abort_internal() -> ! {
    core::intrinsics::abort_immediate();
}
