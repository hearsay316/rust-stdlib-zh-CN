//! `std` 针对 Darwin / Apple 平台的特有扩展。
//!
//! 它在以下操作系统上可用：
//! - macOS
//! - iOS
//! - tvOS
//! - watchOS
//! - visionOS
//!
//! 注意：这个模块叫做“Darwin”，因为这是上述操作系统
//! 底层核心操作系统的名字，但不要把它和
//! `x86_64-apple-darwin` 目标名中的 `-darwin` 后缀
//! 以及 `aarch64-apple-darwin` 目标名中的同名后缀混淆，这些名字主要是
//! 由于历史原因才这样起的。

#![stable(feature = "os_darwin", since = "1.84.0")]
#![doc(cfg(target_vendor = "apple"))]

pub mod fs;
pub mod objc;

// deprecated, but used for public reexport under `std::os::unix::raw`, as
// well as `std::os::macos`/`std::os::ios`, because those modules precede the
// decision to remove these.
pub(super) mod raw;
