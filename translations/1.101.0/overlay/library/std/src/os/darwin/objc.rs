//! 定义用于和 Objective-C 互操作的类型和宏。
//!
//! 这个模块重新导出了 [`core::os::darwin::objc`] 中的所有项。
//!
//! [`core::os::darwin::objc`]: ../../../../core/os/darwin/objc/index.html "mod core::os::darwin::objc"

#![unstable(feature = "darwin_objc", issue = "145496")]

// We can't generate an intra-doc link for this automatically since `core::os::darwin` isn't
// compiled into `core` on every platform even though it's documented on every platform.
// We just link to it directly in the module documentation above instead.
#[cfg(not(doc))]
pub use core::os::darwin::objc::*;
