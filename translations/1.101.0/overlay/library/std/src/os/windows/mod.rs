//! `std` 针对 Windows 的平台特有扩展。
//!
//! 提供对 Windows 平台级信息的访问，并
//! 暴露一些 Windows 特有的惯用法，它们作为
//! 核心 `std` 库的一部分本来是不合适的。这些扩展让开发者能够以
//! 某种方式配合 Windows 使用 `std` 的类型和惯用法，这种方式是通常的
//! 平台无关惯用法一般不支持的。
//!
//! # <a id="examples"></a>示例
//!
#![cfg_attr(windows, doc = "```no_run")]
#![cfg_attr(not(windows), doc = "```ignore (needs windows)")]
//! use std::fs::File;
//! use std::os::windows::prelude::*;
//!
//! fn main() -> std::io::Result<()> {
//!     let f = File::create("foo.txt")?;
//!     let handle = f.as_raw_handle();
//!
//!     // 把 handle（句柄，标识资源的编号）和原生的 windows 绑定（调用系统接口的代码）一起使用
//!
//!     Ok(())
//! }
//! ```

#![stable(feature = "rust1", since = "1.0.0")]
#![doc(cfg(windows))]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod ffi;
pub mod fs;
pub mod io;
#[stable(feature = "windows_unix_domain_sockets", since = "1.102.0")]
pub mod net;
pub mod process;
pub mod raw;
pub mod thread;

#[unstable(feature = "codeview_annotation", issue = "163964")]
#[cfg(windows)]
pub use core::os::windows::{CodeViewAnnotationArgs, codeview_annotation};

/// 一个方便编写平台特有代码的预导入模块（prelude，自动导入的一组常用项）。
///
/// 它包含所有的扩展 trait，以及一些重要的类型定义。
#[stable(feature = "rust1", since = "1.0.0")]
pub mod prelude {
    #[doc(no_inline)]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::ffi::{OsStrExt, OsStringExt};
    #[doc(no_inline)]
    #[stable(feature = "file_offset", since = "1.15.0")]
    pub use super::fs::FileExt;
    #[doc(no_inline)]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::fs::{MetadataExt, OpenOptionsExt};
    #[doc(no_inline)]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::io::{
        AsHandle, AsSocket, BorrowedHandle, BorrowedSocket, FromRawHandle, FromRawSocket,
        HandleOrInvalid, IntoRawHandle, IntoRawSocket, OwnedHandle, OwnedSocket,
    };
    #[doc(no_inline)]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::io::{AsRawHandle, AsRawSocket, RawHandle, RawSocket};
}
