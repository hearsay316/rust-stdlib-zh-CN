//! I/O（输入/输出）的 prelude（序言，也就是事先列好的一批常用内容，方便一次性全部导入）。
//!
//! 这个模块的目的，是省去逐个导入许多常用 I/O trait 的麻烦，
//! 做法是在大量用到 I/O 的模块顶部加一条通配导入（用星号一次性导入全部内容）：
//!
//! ```
//! # #![feature(alloc_io)]
//! # #![allow(unused_imports)]
//! use alloc::io::prelude::*;
//! ```

#[stable(feature = "rust1", since = "1.0.0")]
pub use crate::io::{BufRead, Read, Seek, Write};
