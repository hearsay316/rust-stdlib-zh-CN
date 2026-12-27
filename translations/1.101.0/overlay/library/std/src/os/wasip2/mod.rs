//! `std` 针对 WebAssembly 系统接口（WASI）预览版 2 的平台特有扩展。
//!
//! 这个模块目前是空的，不过随着 wasi-libc 对 WASI 预览版 2 的支持逐渐稳定，它会慢慢地被填充。

#![forbid(unsafe_op_in_unsafe_fn)]
#![unstable(feature = "wasip2", issue = "none")]
#![doc(cfg(all(target_os = "wasi", target_env = "p2")))]
