//! # <a id="the-rust-core-library"></a>Rust 核心库
//!
//! Rust 核心库是不依赖任何其他库[^free]的基础，整个 [Rust
//! 标准库](../std/index.html)都建立在它上面。它是可移植的胶水层，
//! 把语言本身和它的各个库粘在一起，定义了所有 Rust 代码都离不开的固有（intrinsic）和
//! 原始（primitive）的基础构件。它不链接任何
//! 上游库，不链接任何系统库，也不链接 libc。
//!
//! [^free]: 严格来说（strictly speaking），有一些符号是需要的，
//!          但它们也不总是必需的。
//!
//! 核心库是*最小化*的：它甚至不知道什么是堆分配（在程序运行时动态地申请内存），
//! 也不提供并发（同时做多件事）和输入/输出（I/O）。这些事情都需要
//! 和底层平台打交道，而这个库是不依赖任何具体平台的。
//!
//! # <a id="how-to-use-the-core-library"></a>如何使用核心库
//!
//! 请注意，下面这些细节目前都不算稳定。
//!
// FIXME: Fill me in with more detail when the interface settles
//! 这个库是建立在“已经有下面这几个符号（链接时用来找到函数或数据的名字）”的假设上的：
//!
//! * `memcpy`、`memmove`、`memset`、`memcmp`、`bcmp`、`strlen`——这些是处理内存的核心例程，
//!   它们由 Rust 的代码生成后端（codegen backend）生成。此外，这个库也会显式地
//!   调用 `strlen`。它们的签名（参数和返回值的写法）和 C 语言里的一样，但对它们的行为（语义）
//!   多作了一些额外的假设：对于 `memcpy`、`memmove`、`memset`、`memcmp` 和 `bcmp`，如果
//!   `n` 参数是 0，就假定这个函数不会引发未定义行为（UB），即使指针是 NULL 或者
//!   悬垂的（指向已经失效的内存）。（注意，对这些函数多作一些假设在编译器中很常见：
//!   [clang](https://reviews.llvm.org/D86993) 和 [GCC](https://gcc.gnu.org/onlinedocs/gcc/Standards.html#C-Language) 也是如此。)
//!   这些函数通常由系统 libc 提供，但也可以由另一个库提供，即
//!   [compiler-builtins crate](https://crates.io/crates/compiler_builtins).
//!   请注意，库不保证永远采用这些假设，因此 Rust
//!   用户代码如果直接调用 C 函数，就应遵守 C 规范！建议 Rust 用户
//!   改为调用此库提供的函数（例如
//!   `ptr::copy`）。
//!
//! * Panic handler（panic 处理函数）——此函数接收一个 `&panic::PanicInfo` 参数。由 core 的使用者来
//!   定义这个 panic 函数；它唯一必须满足的要求是永远不能
//!   返回。你应使用 `#[panic_handler]` 标记自己的实现。
//!
//! * `rust_eh_personality`——编译器的失败处理机制会用到它。
//!   它通常会映射到 GCC 的 personality 函数，但那些
//!   不会触发 panic 的 crate 可以确定，这个函数永远不会
//!   被调用。`lang` 属性的名称是 `eh_personality`。

#![stable(feature = "core", since = "1.6.0")]
#![doc(
    html_playground_url = "https://play.rust-lang.org/",
    issue_tracker_base_url = "https://github.com/rust-lang/rust/issues/",
    test(no_crate_inject, attr(deny(warnings))),
    test(attr(allow(dead_code, deprecated, unused_variables, unused_mut, duplicate_features)))
)]
#![doc(rust_logo)]
#![doc(auto_cfg(
    hide(no_fp_fmt_parse),
    hide(target_pointer_width, values("16", "32", "64")),
    hide(
        target_has_atomic,
        target_has_atomic_primitive_alignment,
        target_has_atomic_load_store,
        values("8", "16", "32", "64", "ptr"),
    ),
))]
#![no_core]
#![rustc_coherence_is_core]
#![rustc_preserve_ub_checks]
//
// Lints:
#![deny(rust_2021_incompatible_or_patterns)]
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(implicit_provenance_casts)]
#![warn(deprecated_in_future)]
#![warn(missing_debug_implementations)]
#![warn(missing_docs)]
#![allow(explicit_outlives_requirements)]
#![allow(incomplete_features)]
#![warn(multiple_supertrait_upcastable)]
#![allow(internal_features)]
#![allow(unused_features)]
#![deny(ffi_unwind_calls)]
#![warn(unreachable_pub)]
// Do not check link redundancy on bootstrapping phase
#![allow(rustdoc::redundant_explicit_links)]
#![warn(rustdoc::unescaped_backticks)]
//
// Library features:
// tidy-alphabetical-start
#![feature(byte_str_internals)]
#![feature(io_const_error)]
#![feature(panic_internals)]
#![feature(pattern_types)]
#![feature(ub_checks)]
// tidy-alphabetical-end
//
// Language features:
// tidy-alphabetical-start
#![feature(adt_const_params)]
#![feature(allow_internal_unsafe)]
#![feature(allow_internal_unstable)]
#![feature(arbitrary_self_types_pointers)]
#![feature(asm_experimental_arch)]
#![feature(auto_traits)]
#![feature(cfg_c_types)]
#![feature(cfg_overflow_checks)]
#![feature(cfg_sanitize)]
#![feature(cfg_target_has_atomic)]
#![feature(cfg_target_has_reliable_f16_f128)]
#![feature(cfg_target_has_reliable_f16b)]
#![feature(cfg_ub_checks)]
#![feature(const_closures)]
#![feature(const_destruct)]
#![feature(const_precise_live_drops)]
#![feature(const_trait_impl)]
#![feature(coverage_attribute)]
#![feature(decl_macro)]
#![feature(deprecated_suggestion)]
#![feature(derive_const)]
#![feature(diagnostic_on_const)]
#![feature(diagnostic_on_unmatched_args)]
#![feature(diagnostic_opaque)]
#![feature(doc_cfg)]
#![feature(doc_notable_trait)]
#![feature(extern_types)]
#![feature(f16)]
#![feature(f128)]
#![feature(field_projections)]
#![feature(final_associated_functions)]
#![feature(forced_keywords)]
#![feature(freeze_impls)]
#![feature(fundamental)]
#![feature(impl_restriction)]
#![feature(intra_doc_pointers)]
#![feature(intrinsics)]
#![feature(lang_items)]
#![feature(link_cfg)]
#![feature(link_llvm_intrinsics)]
#![feature(macro_metavar_expr)]
#![feature(macro_metavar_expr_concat)]
#![feature(marker_trait_attr)]
#![feature(min_specialization)]
#![feature(move_trait)]
#![feature(multiple_supertrait_upcastable)]
#![feature(must_not_suspend)]
#![feature(negative_impls)]
#![feature(no_core)]
#![feature(offset_of_enum)]
#![feature(pin_macro_internals)]
#![feature(prelude_import)]
#![feature(register_tool)]
#![feature(repr_simd)]
#![feature(rustc_attrs)]
#![feature(rustdoc_internals)]
#![feature(simd_ffi)]
#![feature(splat)]
#![feature(staged_api)]
#![feature(stmt_expr_attributes)]
#![feature(strict_provenance_lints)]
#![feature(trait_alias)]
#![feature(transparent_unions)]
#![feature(try_blocks)]
#![feature(uint_carryless_mul)]
#![feature(unboxed_closures)]
#![feature(unsized_fn_params)]
#![feature(with_negative_coherence)]
// tidy-alphabetical-end
//
// Target features:
// tidy-alphabetical-start
#![feature(aarch64_unstable_target_feature)]
#![feature(arm_target_feature)]
#![feature(avx10_target_feature)]
#![feature(clflushopt_target_feature)]
#![feature(hexagon_target_feature)]
#![feature(loongarch_target_feature)]
#![feature(mips_target_feature)]
#![feature(movrs_target_feature)]
#![feature(nvptx_target_feature)]
#![feature(powerpc_target_feature)]
#![feature(riscv_target_feature)]
#![feature(rtm_target_feature)]
#![feature(s390x_target_feature)]
#![feature(wasm_target_feature)]
#![feature(x86_amx_intrinsics)]
// tidy-alphabetical-end

// tidy-alphabetical-start
#![register_tool(lint)]
// tidy-alphabetical-end

// tidy-alphabetical-start
#![expect(clippy::partialeq_ne_impl, reason = "we need to implement ne for a lot of core types")]
// tidy-alphabetical-end

// allow using `core::` in intra-doc links
#[allow(unused_extern_crates)]
extern crate self as core;

/* The core prelude, not as all-encompassing as the std prelude */
// The compiler expects the prelude definition to be defined before it's use statement.
pub mod prelude;

#[prelude_import]
#[allow(unused)]
use prelude::rust_2024::*;

#[macro_use]
mod macros;

#[stable(feature = "assert_matches", since = "1.96.0")]
pub use crate::macros::{assert_matches, debug_assert_matches};

#[unstable(feature = "derive_from", issue = "144889")]
/// 包含不稳定 `From` 派生宏的不稳定模块。
pub mod from {
    #[unstable(feature = "derive_from", issue = "144889")]
    pub use crate::macros::builtin::From;
}

// We don't export this through #[macro_export] for now, to avoid breakage.
#[unstable(feature = "autodiff", issue = "124509")]
#[doc = include_str!("../../core/src/autodiff.md")]
pub mod autodiff {
    #[unstable(feature = "autodiff", issue = "124509")]
    pub use crate::macros::builtin::{autodiff_forward, autodiff_reverse};
}

#[unstable(feature = "gpu_offload", issue = "131513")]
#[doc = include_str!("../../core/src/offload.md")]
pub mod offload;

#[unstable(feature = "contracts", issue = "128044")]
pub mod contracts;

#[allow(clippy::useless_attribute)]
#[expect(
    ineffective_unstable_reexports,
    reason = "accepted as stable after accidental stabilization in 1.96, see #154645"
)]
#[unstable(feature = "derive_macro_global_path", issue = "154645")]
pub use crate::macros::builtin::derive;
#[stable(feature = "cfg_select", since = "1.95.0")]
pub use crate::macros::cfg_select;

#[macro_use]
mod internal_macros;

#[unstable(feature = "gca_min_const_items", issue = "132980", implied_by = "gca_adts")]
pub use crate::marker::gca;

#[unstable(feature = "temporary_rescoping", issue = "167166")]
pub mod temporary_rescoping;

#[path = "num/shells/legacy_int_modules.rs"]
mod legacy_int_modules;
#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use legacy_int_modules::{i8, i16, i32, i64, isize, u8, u16, u32, u64, usize};
#[stable(feature = "i128", since = "1.26.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use legacy_int_modules::{i128, u128};

#[macro_use]
pub mod num;

#[path = "num/f128.rs"]
pub mod f128;
#[path = "num/f16.rs"]
pub mod f16;
#[path = "num/f32.rs"]
pub mod f32;
#[path = "num/f64.rs"]
pub mod f64;

/* Core modules for ownership management */

pub mod hint;
pub mod intrinsics;
pub mod mem;
#[unstable(feature = "profiling_marker_api", issue = "148197")]
pub mod profiling;
pub mod ptr;
#[unstable(feature = "ub_checks", issue = "none")]
pub mod ub_checks;

/* Core language traits */

pub mod borrow;
pub mod clone;
pub mod cmp;
pub mod convert;
pub mod default;
pub mod error;
#[unstable(feature = "field_projections", issue = "145383")]
pub mod field;
pub mod index;
pub mod marker;
pub mod ops;

/* Core types and methods on primitives */

pub mod any;
pub mod array;
pub mod ascii;
pub mod asserting;
#[unstable(feature = "async_iterator", issue = "79024")]
pub mod async_iter;
#[unstable(feature = "byte_str", issue = "134915")]
pub mod byte_str;
pub mod cell;
pub mod char;
pub mod ffi;
#[unstable(feature = "core_io", issue = "154046")]
pub mod io;
pub mod iter;
pub mod net;
pub mod option;
pub mod os;
pub mod panic;
pub mod panicking;
#[unstable(feature = "pattern_types", issue = "123646")]
pub mod pat;
pub mod pin;
#[unstable(feature = "abort_immediate", issue = "154601")]
pub mod process;
#[unstable(feature = "random", issue = "130703")]
pub mod random;
#[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
pub mod range;
pub mod result;
pub mod sync;
#[unstable(feature = "unsafe_binders", issue = "130516")]
pub mod unsafe_binder;

pub mod fmt;
pub mod hash;
pub mod slice;
pub mod str;
pub mod time;

pub mod wtf8;

pub mod unicode;

/* Async */
pub mod future;
pub mod task;

/* Heap memory allocator trait */
pub mod alloc;

// note: does not need to be public
mod bool;
mod escape;
mod tuple;
mod unit;
#[unstable(feature = "view_types", issue = "155938")]
pub mod view;

#[stable(feature = "core_primitive", since = "1.43.0")]
pub mod primitive;

// Pull in the `core_arch` crate directly into core. The contents of
// `core_arch` are in a different repository: rust-lang/stdarch.
//
// `core_arch` depends on core, but the contents of this module are
// set up in such a way that directly pulling it here works such that the
// crate uses the this crate as its core.
#[path = "../../stdarch/crates/core_arch/src/mod.rs"]
#[allow(
    missing_docs,
    missing_debug_implementations,
    dead_code,
    unused_imports,
    unsafe_op_in_unsafe_fn,
    ambiguous_glob_reexports,
    unreachable_pub,
    // FIXME: stdach is a submodule so clippy lints should be fixed (and ideally enforced) there
    clippy::all,
)]
#[allow(rustdoc::bare_urls)]
mod core_arch;

#[stable(feature = "simd_arch", since = "1.27.0")]
pub mod arch;

// Pull in the `core_simd` crate directly into core. The contents of
// `core_simd` are in a different repository: rust-lang/portable-simd.
//
// `core_simd` depends on core, but the contents of this module are
// set up in such a way that directly pulling it here works such that the
// crate uses this crate as its core.
#[path = "../../portable-simd/crates/core_simd/src/mod.rs"]
#[allow(missing_debug_implementations, dead_code, unsafe_op_in_unsafe_fn)]
#[allow(rustdoc::bare_urls)]
#[unstable(feature = "portable_simd", issue = "86656")]
mod core_simd;

#[unstable(feature = "portable_simd", issue = "86656")]
pub mod simd {
    #![doc = include_str!("../../portable-simd/crates/core_simd/src/core_simd_docs.md")]

    #[unstable(feature = "portable_simd", issue = "86656")]
    pub use crate::core_simd::simd::*;
}

// Include private modules that exist solely to provide rustdoc
// documentation for built-in attributes. Using `include!` because rustdoc
// only looks for these modules at the crate level.
include!("attribute_docs.rs");

// Include a number of private modules that exist solely to provide
// the rustdoc documentation for the existing keywords. Using `include!`
// because rustdoc only looks for these modules at the crate level.
include!("keyword_docs.rs");

// Include a number of private modules that exist solely to provide
// the rustdoc documentation for primitive types. Using `include!`
// because rustdoc only looks for these modules at the crate level.
include!("primitive_docs.rs");
