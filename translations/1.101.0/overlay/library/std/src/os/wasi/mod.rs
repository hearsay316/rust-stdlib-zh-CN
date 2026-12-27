//! `std` 针对 WebAssembly 系统接口（WASI）的平台特有扩展。
//!
//! 提供对 WASI 上平台级信息的访问，并
//! 暴露一些 WASI 特有的函数，这些函数作为
//! 核心 `std` 库的一部分本来是不合适的。
//!
//! 它暴露了更多处理平台特有字符串的方法（`OsStr`、
//! `OsString`），允许更细致地设置权限，从文件和套接字中提取底层
//! 文件描述符，并且有平台特有的
//! 用来启动进程的辅助工具。
//!
//! # <a id="examples"></a>示例
//!
#![cfg_attr(target_os = "wasi", doc = "```no_run")]
#![cfg_attr(not(target_os = "wasi"), doc = "```ignore (needs wasi)")]
//! use std::fs::File;
//! use std::os::wasi::prelude::*;
//!
//! fn main() -> std::io::Result<()> {
//!     let f = File::create("foo.txt")?;
//!     let fd = f.as_raw_fd();
//!
//!     // 把 fd 和原生的 WASI 绑定（调用系统接口的代码）一起使用
//!
//!     Ok(())
//! }
//! ```
//!
//! [`OsStr`]: crate::ffi::OsStr
//! [`OsString`]: crate::ffi::OsString

#![cfg_attr(not(target_env = "p2"), stable(feature = "rust1", since = "1.0.0"))]
#![cfg_attr(target_env = "p2", unstable(feature = "wasip2", issue = "none"))]
#![forbid(unsafe_op_in_unsafe_fn)]
#![doc(cfg(target_os = "wasi"))]

pub mod ffi;
pub mod fs;
pub mod io;

#[cfg(all(target_os = "wasi", target_env = "p1"))]
pub mod net;

/// 一个方便编写平台特有代码的预导入模块（prelude，自动导入的一组常用项）。
///
/// 它包含所有的扩展 trait，以及一些重要的类型定义。
#[stable(feature = "rust1", since = "1.0.0")]
pub mod prelude {
    #[doc(no_inline)]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::ffi::{OsStrExt, OsStringExt};
    #[doc(no_inline)]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::fs::FileTypeExt;
    #[doc(no_inline)]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::fs::{DirEntryExt, FileExt, MetadataExt, OpenOptionsExt};
    #[doc(no_inline)]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::io::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd, RawFd};
}
