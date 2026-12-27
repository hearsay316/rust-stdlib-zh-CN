//! 在 bootstrap（Rust 的构建系统）里搜索 `MIRI_REPLACE_LIBRS_IF_NOT_TEST`，就能知道这是怎么回事。
#![no_std]
extern crate alloc as realalloc;
pub use realalloc::*;
