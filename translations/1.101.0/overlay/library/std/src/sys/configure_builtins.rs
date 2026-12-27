//! compiler-builtins 为下面这些 compiler-builtin 功能提供运行时支持，它们
//! 需要动态初始化才能按预期工作，例如 aarch64 的
//! outline-atomics（外联原子操作）。

/// 如果支持的话，在启动时启用 LSE 原子操作。
///
/// 使用的链接器段参照了 [`ctor`] 的做法，并设置了优先级，让它在用户的
/// 代码之前稍微早一点运行：
///
/// - Apple 使用 `__mod_init_func` 段，需要 `mod_init_funcs` 才能设置
///   `S_MOD_INIT_FUNC_POINTERS`。似乎没有办法表明优先级。
/// - Windows 使用 `.CRT$XCT`，它在用户的构造函数之前运行（用户构造函数应该使用 `.CRT$XCU`）。
/// - ELF 使用优先级为 90 的 `.init_array`，它比我们的 `ARGV_INIT_ARRAY`
///   初始化器（优先级 99）先运行。按照文档，两者都在 0-100 这个保留给实现使用的范围内，这些文档是关于
///   [`prio-ctor-dtor`] 警告的，而且这和 compiler-rt 的 `CONSTRUCTOR_PRIORITY` 一致。
///
/// 这和 compiler-rt 处理 `__aarch64_have_lse_atomics` 的方式类似。为了节省启动
/// 时间，只有在可能会用到 compiler-builtins 里的外联原子操作例程时，才会运行这个初始化器。
/// 如果已经知道 LSE 可用，那么这些调用根本不会被生成出来。
///
/// 初始化是在一个全局构造函数里完成的，这样不管
/// 是否使用了 Rust 的 `init`，也不管我们是否处在 `dylib` 或 `no_main` 的情况下，我们都能得到相同的行为（而不是
/// 把它作为 pre-main 启动的一部分来做）。这也和 C 的实现一致。
///
/// 理想情况下，`core` 里也有类似的东西就好了，但检测 CPU 特性需要
/// 操作系统提供的辅助向量（auxiliary vector）。我们把初始化放在 `std` 里做，而不是作为
/// `compiler-builtins` 的一部分，因为 builtins 依赖 std 是不可能的，而且把
/// `std-detect` 的一部分内联进来要乱糟糟得多。
///
/// [`ctor`]: https://github.com/mmastrac/rust-ctor/blob/63382b833ddcbfb8b064f4e86bfa1ed4026ff356/shared/src/macros/mod.rs#L522-L534
/// [`prio-ctor-dtor`]: https://gcc.gnu.org/onlinedocs/gcc/Warning-Options.html
#[cfg(all(
    target_arch = "aarch64",
    target_feature = "outline-atomics",
    not(target_feature = "lse"),
    // FIXME(#167777): `#[used]` causes an issue with symbol renaming
    not(all(target_os = "windows", target_env = "msvc")),
))]
#[used]
#[cfg_attr(target_vendor = "apple", unsafe(link_section = "__DATA,__mod_init_func,mod_init_funcs"))]
#[cfg_attr(target_os = "windows", unsafe(link_section = ".CRT$XCT"))]
#[cfg_attr(
    not(any(target_vendor = "apple", target_os = "windows")),
    unsafe(link_section = ".init_array.90")
)]
static RUST_LSE_INIT: extern "C" fn() = {
    extern "C" fn init_lse() {
        use crate::arch;

        // This is provided by compiler-builtins::aarch64_outline_atomics.
        unsafe extern "C" {
            fn __rust_enable_lse();
        }

        if arch::is_aarch64_feature_detected!("lse") {
            unsafe {
                __rust_enable_lse();
            }
        }
    }
    init_lse
};
