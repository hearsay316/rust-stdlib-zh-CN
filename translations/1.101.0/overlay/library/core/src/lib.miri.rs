//! 在 bootstrap（构建 Rust 编译器用的代码）里搜索 `MIRI_REPLACE_LIBRS_IF_NOT_TEST`，就能知道这是怎么回事。
#![no_std]
extern crate core as realcore;
pub use realcore::*;
