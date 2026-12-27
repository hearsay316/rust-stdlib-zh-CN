//! # <a id="runtime-version-checking-abi-for-other-compilers"></a>供其他编译器使用的运行时版本检查 ABI（二进制代码之间的调用约定）
//!
//! Rust 对外提供本文件中的符号（供链接器查找的名称），这样链接（把编译好的代码接在一起）时，
//! 就能接入使用了下列版本检查功能的代码：
//! - Clang 的 `__builtin_available` 宏（在编译时展开成代码的写法）。
//! - Objective-C 的 `@available`。
//! - Swift 的 `#available`。
//!
//! 如果 Rust 不提供这些符号，在链接使用了这些功能的
//! C/Objective-C/Swift 库时就会报错。
//!
//! 是否提供这些符号，主要取决于如何优化实现，
//! 不应依赖这些符号始终可用。我们的目标是让用
//! Clang 的 `__builtin_available`（或类似功能）编译出来的代码始终能正常链接。例如，
//! 如果不再支持 Clang 11（Xcode 11），我们可能会移除 `__isOSVersionAtLeast`。
//!
//! ## <a id="background"></a>背景
//!
//! 关于这项功能最早的讨论见：
//! - <https://lists.llvm.org/pipermail/cfe-dev/2016-July/049851.html>
//! - <https://reviews.llvm.org/D27827>
//! - <https://reviews.llvm.org/D30136>
//!
//! 原项目在 `compiler-rt` 中的实现见：
//! <https://github.com/llvm/llvm-project/blob/llvmorg-20.1.0/compiler-rt/lib/builtins/os_version_check.c>
//!
//! 理想情况下，这些符号或许应该放在 Apple 的 `libSystem.dylib` 中。
//! 因为它们的实现相当复杂，涉及分配内存、读环境变量（系统传给程序的设置）、访问文件
//! 和在运行时加载动态库（可在运行时载入的库），还得把这套代码放进每个二进制文件。
//!
//! Apple 当初为什么没这么做，如今已无从考证。一个说得通的理由是：
//! 把它做进 `compiler-rt`，就能立即让这项功能
//! 在较旧的操作系统上使用。
//!
//! Rust 将来也许会提供类似 `@available` 的功能，
//! 但可能会由 `std` 提供一个宏，而不是做成编译器内置功能。因此，现在把这部分逻辑放在
//! `std` 里是合理的：既可以用 `std` 现成的工具，又不用让
//! `compiler-builtins` 依赖 `libSystem.dylib`。
//!
//! 这也意味着，如果用户既要链接 C/Objective-C/Swift 代码，*又* 在所有 crate（编译单元）中使用 `#![no_std]`，
//! 就可能因为缺少这些符号而遇到链接错误。不过，在 Apple 系统上使用 `no_std`
//! 并不常见，因此不支持这种用法应该也没问题。
//!
//! 若遇到这个问题，可以链接 `libclang_rt.osx.a`，或用其他方式接入 Clang 的 `compiler-rt`。
//!
//! 另见 <https://github.com/rust-lang/compiler-builtins/pull/794> 中的讨论。
//!
//! ## <a id="implementation-details"></a>实现细节
//!
//! 注意：从 macOS 10.15 起，`libSystem.dylib` _确实_ 提供了一个未公开记录的接口：
//! 由 `libxpc` 提供的 `_availability_version_check` 可查询版本（它同时面向两个平台，因此
//! 需要用平台参数区分 macOS 和 Mac Catalyst）。不过，
//! 使用它可能不太安全，见：
//! - <https://reviews.llvm.org/D150397>
//! - <https://github.com/llvm/llvm-project/issues/64227>
//!
//! 此外，为了支持旧版系统，无论如何都得实现通过 PList 查询版本的办法。
//! 所以不如所有版本都用这套办法（函数内联，也就是把函数体展开到调用处之后，还能进一步优化）。

#![allow(non_snake_case)]

use super::{current_version, pack_i32_os_version};

/// 判断当前平台的操作系统版本是否不低于给定版本。
///
/// 第一个参数是调用方二进制文件的 _基础_ Mach-O（可执行文件格式）平台（例如 `PLATFORM_MACOS`、`PLATFORM_IOS` 等，
/// 但不包括 `PLATFORM_IOSSIMULATOR` 或 `PLATFORM_MACCATALYST`）。
///
/// Clang 在编译时就确定了这些参数。借助 LTO（链接时优化）做内联，应该能把版本号的各部分
/// 合并到一个 `u32` 中，让比较更快，也应该能让
/// 对 `BASE_TARGET_PLATFORM` 的检查无需实际执行。
//
// SAFETY: The signature is the same as what Clang expects, and we export weakly to allow linking
// both this and `libclang_rt.*.a`, similar to how `compiler-builtins` does it:
// https://github.com/rust-lang/compiler-builtins/blob/0.1.113/src/macros.rs#L494
//
// NOTE: This symbol has a workaround in the compiler's symbol mangling to avoid mangling it, while
// still not exposing it from non-cdylib (like `#[no_mangle]` would).
#[rustc_std_internal_symbol]
// NOTE: Making this a weak symbol might not be entirely the right solution for this, `compiler_rt`
// doesn't do that, it instead makes the symbol have "hidden" visibility. But since this is placed
// in `libstd`, which might be used as a dylib, we cannot do the same here.
#[linkage = "weak"]
// extern "C" is correct, Clang assumes the function cannot unwind:
// https://github.com/llvm/llvm-project/blob/llvmorg-20.1.0/clang/lib/CodeGen/CGObjC.cpp#L3980
//
// If an error happens in this, we instead abort the process.
pub(super) extern "C" fn __isPlatformVersionAtLeast(
    platform: i32,
    major: i32,
    minor: i32,
    subminor: i32,
) -> i32 {
    let version = pack_i32_os_version(major, minor, subminor);

    // Mac Catalyst is a technology that allows macOS to run in a different "mode" that closely
    // resembles iOS (and has iOS libraries like UIKit available).
    //
    // (Apple has added a "Designed for iPad" mode later on that allows running iOS apps
    // natively, but we don't need to think too much about those, since they link to
    // iOS-specific system binaries as well).
    //
    // To support Mac Catalyst, Apple added the concept of a "zippered" binary, which is a single
    // binary that can be run on both macOS and Mac Catalyst (has two `LC_BUILD_VERSION` Mach-O
    // commands, one set to `PLATFORM_MACOS` and one to `PLATFORM_MACCATALYST`).
    //
    // Most system libraries are zippered, which allows re-use across macOS and Mac Catalyst.
    // This includes the `libclang_rt.osx.a` shipped with Xcode! This means that `compiler-rt`
    // can't statically know whether it's compiled for macOS or Mac Catalyst, and thus this new
    // API (which replaces `__isOSVersionAtLeast`) is needed.
    //
    // In short:
    //      normal  binary calls  normal  compiler-rt --> `__isOSVersionAtLeast` was enough
    //      normal  binary calls zippered compiler-rt --> `__isPlatformVersionAtLeast` required
    //     zippered binary calls zippered compiler-rt --> `__isPlatformOrVariantPlatformVersionAtLeast` called

    // FIXME(madsmtm): `rustc` doesn't support zippered binaries yet, see rust-lang/rust#131216.
    // But once it does, we need the pre-compiled `std` shipped with rustup to be zippered, and thus
    // we also need to handle the `platform` difference here:
    //
    // if cfg!(target_os = "macos") && platform == 2 /* PLATFORM_IOS */ && cfg!(zippered) {
    //     return (version.to_u32() <= current_ios_version()) as i32;
    // }
    //
    // `__isPlatformOrVariantPlatformVersionAtLeast` would also need to be implemented.

    // The base Mach-O platform for the current target.
    const BASE_TARGET_PLATFORM: i32 = if cfg!(target_os = "macos") {
        1 // PLATFORM_MACOS
    } else if cfg!(target_os = "ios") {
        2 // PLATFORM_IOS
    } else if cfg!(target_os = "tvos") {
        3 // PLATFORM_TVOS
    } else if cfg!(target_os = "watchos") {
        4 // PLATFORM_WATCHOS
    } else if cfg!(target_os = "visionos") {
        11 // PLATFORM_VISIONOS
    } else {
        0 // PLATFORM_UNKNOWN
    };
    debug_assert_eq!(
        platform, BASE_TARGET_PLATFORM,
        "invalid platform provided to __isPlatformVersionAtLeast",
    );

    (version <= current_version()) as i32
}

/// 旧版的可用性检查入口。使用较旧版本的 Clang 编译时会用到。
// SAFETY: Same as for `__isPlatformVersionAtLeast`.
#[rustc_std_internal_symbol]
#[linkage = "weak"]
pub(super) extern "C" fn __isOSVersionAtLeast(major: i32, minor: i32, subminor: i32) -> i32 {
    let version = pack_i32_os_version(major, minor, subminor);
    (version <= current_version()) as i32
}
