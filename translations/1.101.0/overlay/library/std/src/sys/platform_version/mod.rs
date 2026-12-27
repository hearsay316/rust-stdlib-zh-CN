//! 在运行时查询操作系统或平台的版本。
//!
//! 参见 [RFC 3750](https://github.com/rust-lang/rfcs/pull/3750), 它讨论的是
//! 在编译时检测版本。
//!
//! 另见 `os_info` crate。

#[cfg(target_vendor = "apple")]
mod darwin;

// In the future, we could expand this module with:
// - `RtlGetVersion` on Windows.
// - `__system_property_get` on Android.
