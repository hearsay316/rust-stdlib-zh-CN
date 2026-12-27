//! 在 bootstrap 里搜索 `MIRI_REPLACE_LIBRS_IF_NOT_TEST`，可以了解这是怎么回事。
#![no_std]
extern crate std as realstd;
pub use realstd::*;
