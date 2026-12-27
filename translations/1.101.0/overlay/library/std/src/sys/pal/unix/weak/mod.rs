//! 在 Unix 上对符号“弱链接”的支持
//!
//! 标准库里有一些 I/O 操作需要较新版本的操作系统，但我们目前
//! 还需要和旧的发行版保持二进制兼容。为了
//! 在可用的时候使用新功能，我们用这个模块来做检测。
//!
//! 这里的一种选择是弱链接，但遗憾的是，它其实只
//! 对 ELF 真正可行。否则，就要用 dlsym 在运行时
//! 获取符号的值。这样做也是为了兼容旧版本的 glibc，
//! 并避免对 GLIBC_PRIVATE 符号产生依赖。它假设
//! 我们已经动态链接到了符号所来自的那个库，而对于
//! libpthread/libc 这类东西来说，目前情况一直如此。
//!
//! 很久以前，这里对 __pthread_get_minstack
//! 符号使用的是弱链接，但那导致 Debian 检测到了一个不必要的、过于严格的带版本
//! 的 libc6 依赖（#23628），因为它是 GLIBC_PRIVATE 的。我们现在用 `dlsym`
//! 在运行时查找那个符号，以避免 ELF 的带版本依赖。

#![forbid(unsafe_op_in_unsafe_fn)]

cfg_select! {
    // On non-ELF targets, use the dlsym approximation of weak linkage.
    target_vendor = "apple" => {
        mod dlsym;
        pub(crate) use dlsym::weak;
    }

    // Some targets don't need and support weak linkage at all...
    target_os = "espidf" => {}

    // ... but ELF targets support true weak linkage.
    _ => {
        // There are a variety of `#[cfg]`s controlling which targets are involved in
        // each instance of `weak!`. Rather than trying to unify all of
        // that, we'll just allow that some unix targets don't use this macro at all.
        #[cfg_attr(not(target_os = "linux"), allow(unused_macros, dead_code))]
        mod weak_linkage;
        #[cfg_attr(not(target_os = "linux"), allow(unused_imports))]
        pub(crate) use weak_linkage::weak;
    }
}

// GNU/Linux needs the `dlsym` variant to avoid linking to private glibc symbols.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod dlsym;
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(crate) use dlsym::weak as dlsym;

#[cfg(any(target_os = "android", target_os = "linux"))]
mod syscall;
#[cfg(any(target_os = "android", target_os = "linux"))]
pub(crate) use syscall::syscall;
