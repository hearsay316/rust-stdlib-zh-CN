//! `std` 针对 Web 平台的平台特有扩展。

#![unstable(feature = "webp2", issue = "none")]

#[path = "../unix/ffi/os_str.rs"]
mod os_str;

pub mod ffi {
    pub use super::os_str::{OsStrExt, OsStringExt};
}

pub mod io {
    pub use crate::os::fd::*;
}

/// 一个方便编写平台特有代码的预导入模块（prelude，自动导入的一组常用项）。
pub mod prelude {
    #[doc(no_inline)]
    pub use super::ffi::{OsStrExt, OsStringExt};
    #[doc(no_inline)]
    pub use super::io::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
}
