//! I/O 预导入模块。
//!
//! 这个模块的目的是减轻 I/O 密集的模块导入许多常用 I/O trait 的负担，
//! 做法是在模块顶部加一个通配导入：
//!
//! ```
//! # #![allow(unused_imports)]
//! use std::io::prelude::*;
//! ```

#![stable(feature = "rust1", since = "1.0.0")]

#[stable(feature = "rust1", since = "1.0.0")]
pub use super::{BufRead, Read, Seek, Write};
