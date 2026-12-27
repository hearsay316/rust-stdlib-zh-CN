//! `core` 针对 Darwin / Apple 平台的特有扩展。
//!
//! 它在下列操作系统上可用：
//! - macOS
//! - iOS
//! - tvOS
//! - watchOS
//! - visionOS
//!
//! 注意：这个模块叫作“Darwin”，因为这是上述操作系统的底层
//! 核心 OS 的名字，但不应把它和
//! `-darwin` 后缀混淆，它出现在 `x86_64-apple-darwin` 和
//! `aarch64-apple-darwin` 这些目标平台名中，那些名字这样取主要是出于
//! 历史原因。

#![unstable(feature = "darwin_objc", issue = "145496")]
#![doc(cfg(target_vendor = "apple"))]

pub mod objc;
