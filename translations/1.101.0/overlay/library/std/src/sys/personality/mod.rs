//! 这个模块包含 `eh_personality` 语言项的实现。
//!
//! 具体的实现很大程度上取决于目标平台，因为 Rust
//! 会尽可能尝试使用平台原生的栈展开机制。
//!
//! 在使用 `-C panic=abort` 时仍然需要这个 personality 函数，因为
//! 要用它来捕捉来自 `extern "C-unwind"` 的外来异常，并
//! 把它们变成程序中止。
//!
//! 此外，ARM EHABI 在生成
//! 回溯（backtrace）时也会用到这个 personality 函数。

mod dwarf;

#[cfg(not(any(test, doctest)))]
cfg_select! {
    any(target_env = "msvc", target_family = "wasm") => {
        // This is required by the compiler to exist (e.g., it's a lang item),
        // but it's never actually called by the compiler because
        // __CxxFrameHandler3 (msvc) / __gxx_wasm_personality_v0 (wasm) is the
        // personality function that is always used.  Hence this is just an
        // aborting stub.
        #[lang = "eh_personality"]
        fn rust_eh_personality() {
            core::intrinsics::abort_immediate()
        }
    }
    any(
        all(target_family = "windows", target_env = "gnu"),
        target_os = "psp",
        target_os = "xous",
        target_os = "solid_asp3",
        all(target_family = "unix", not(target_os = "espidf"), not(target_os = "nuttx")),
        all(target_vendor = "fortanix", target_env = "sgx"),
    ) => {
        mod gcc;
    }
    _ => {
        // Targets that don't support unwinding.
        // - os=none ("bare metal" targets)
        // - os=uefi
        // - os=espidf
        // - os=hermit
        // - os=motor
        // - nvptx64-nvidia-cuda
        // - arch=avr
    }
}
