//! # <a id="the-rust-core-allocation-and-collections-library"></a>Rust 核心的内存分配与集合库
//!
//! 这个库提供了智能指针（能访问数据，还能处理额外任务的指针）和集合（collections，用来装多个值的数据结构），用于管理
//! 分配在堆（按需申请内存的区域）上的值。
//!
//! 这个库和 core 一样，通常不需要直接使用，
//! 因为它的内容已经重新导出（原样转手拿出来）到 [`std` crate](../std/index.html)（Rust 代码包）里了。
//! 不过，使用了 `#![no_std]` 属性（attribute，给代码附加的标记）的 crate 通常
//! 不会依赖 `std`，所以它们会改用这个 crate。
//!
//! ## <a id="boxed-values"></a>装箱的值（Boxed values）
//!
//! [`Box`] 类型是一种智能指针类型。同一个
//! [`Box`] 只能有一个所有者（owner，拥有它、并在不用时负责释放它的一方），而这个所有者可以修改里面的内容（这些内容存放在
//! 堆上）。
//!
//! 这种类型可以高效地在线程之间传递，因为一个 `Box` 值的大小
//! 和一个指针相同。树形的数据结构经常用
//! box 来构建，因为每个节点通常只有一个所有者，也就是它的父节点。
//!
//! ## <a id="reference-counted-pointers"></a>引用计数指针
//!
//! [`Rc`] 类型是一种线程不安全的引用计数（reference counted，记录有多少个指针指向同一个值）指针类型，用于
//! 在同一个线程内共享内存。[`Rc`] 指针包装着某个类型 `T`，并且
//! 只允许通过 `&T`（共享引用，只读、不能独占修改的引用）来访问它。
//!
//! 当继承式可变性（inherited mutability，比如使用 [`Box`] 时，能不能改里面的值取决于外面的变量本身可不可变）对应用来说
//! 限制太多时，这个类型就很有用。它经常和 [`Cell`] 或
//! [`RefCell`] 类型搭配使用，以便修改数据。
//!
//! ## <a id="atomically-reference-counted-pointers"></a>原子引用计数指针
//!
//! [`Arc`] 类型相当于线程安全版的 [`Rc`] 类型。它
//! 提供了和 [`Rc`] 一样的全部功能，只是它要求
//! 里面的类型 `T` 是可以共享的。此外，[`Arc<T>`][`Arc`] 本身
//! 可以安全地跨线程传递（sendable），而 [`Rc<T>`][`Rc`] 不可以。
//!
//! 这个类型允许共享访问其中的数据，它经常
//! 和同步原语（synchronization primitive，比如互斥锁 mutex 这类协调多个线程的工具）搭配使用，以便修改
//! 共享的资源。
//!
//! ## <a id="collections"></a>集合
//!
//! 最常见的通用数据结构的实现都
//! 定义在这个库里。它们通过
//! [标准集合库](../std/collections/index.html) 重新导出。
//!
//! ## <a id="heap-interfaces"></a>堆接口
//!
//! [`alloc`](alloc/index.html) 模块定义了
//! 默认全局分配器（allocator，负责申请和释放内存的部分）的底层接口。它和 libc 的分配器 API 不兼容。
//!
//! [`Arc`]: sync
//! [`Box`]: boxed
//! [`Cell`]: core::cell
//! [`Rc`]: rc
//! [`RefCell`]: core::cell

#![allow(unused_features)]
#![allow(incomplete_features)]
#![expect(clippy::partialeq_ne_impl, reason = "we need to implement ne for a lot of alloc types")]
#![stable(feature = "alloc", since = "1.36.0")]
#![doc(
    html_playground_url = "https://play.rust-lang.org/",
    issue_tracker_base_url = "https://github.com/rust-lang/rust/issues/",
    test(no_crate_inject, attr(allow(unused_variables, duplicate_features), deny(warnings)))
)]
#![doc(auto_cfg(
    hide(no_global_oom_handling, no_rc, no_sync),
    hide(target_has_atomic, values("ptr")),
))]
#![doc(rust_logo)]
#![feature(rustdoc_internals)]
#![no_std]
#![needs_allocator]
// Lints:
#![deny(unsafe_op_in_unsafe_fn)]
#![deny(implicit_provenance_casts)]
#![warn(deprecated_in_future)]
#![warn(missing_debug_implementations)]
#![warn(missing_docs)]
#![allow(explicit_outlives_requirements)]
#![warn(multiple_supertrait_upcastable)]
#![allow(internal_features)]
#![allow(rustdoc::redundant_explicit_links)]
#![warn(rustdoc::unescaped_backticks)]
#![deny(ffi_unwind_calls)]
#![warn(unreachable_pub)]
//
// Library features:
// tidy-alphabetical-start
#![feature(allocator_ext)]
#![feature(array_into_iter_constructors)]
#![feature(ascii_char)]
#![feature(ascii_char_variants)]
#![feature(async_fn_traits)]
#![feature(async_iterator)]
#![feature(borrowed_buf_init)]
#![feature(byte_str)]
#![feature(byte_str_internals)]
#![feature(can_vector)]
#![feature(cast_maybe_uninit)]
#![feature(cell_get_cloned)]
#![feature(char_internals)]
#![feature(clone_to_uninit)]
#![feature(coerce_unsized)]
#![feature(const_clone)]
#![feature(const_cmp)]
#![feature(const_convert)]
#![feature(const_default)]
#![feature(const_destruct)]
#![feature(const_drop_in_place)]
#![feature(const_eval_select)]
#![feature(const_heap)]
#![feature(const_index)]
#![feature(const_option_ops)]
#![feature(const_result_trait_fn)]
#![feature(const_try)]
#![feature(copied_into_inner)]
#![feature(core_intrinsics)]
#![feature(core_io)]
#![feature(core_io_borrowed_buf)]
#![feature(core_io_internals)]
#![feature(cursor_split)]
#![feature(deprecated_suggestion)]
#![feature(deref_pure_trait)]
#![feature(derive_const)]
#![feature(diagnostic_on_move)]
#![feature(dispatch_from_dyn)]
#![feature(ergonomic_clones)]
#![feature(error_generic_member_access)]
#![feature(error_type_id_internal)]
#![feature(exact_size_is_empty)]
#![feature(extend_one)]
#![feature(extend_one_unchecked)]
#![feature(fmt_arguments_from_str)]
#![feature(fmt_internals)]
#![feature(fn_traits)]
#![feature(formatting_options)]
#![feature(freeze)]
#![feature(generic_atomic)]
#![feature(hasher_prefixfree_extras)]
#![feature(inplace_iteration)]
#![feature(io_const_error)]
#![feature(io_const_error_internals)]
#![feature(io_slice_as_bytes)]
#![feature(iter_advance_by)]
#![feature(iter_next_chunk)]
#![feature(legacy_receiver_trait)]
#![feature(likely_unlikely)]
#![feature(local_waker)]
#![feature(marker_trait_attr)]
#![feature(maybe_uninit_array_assume_init)]
#![feature(maybe_uninit_fill)]
#![feature(maybe_uninit_uninit_array_transpose)]
#![feature(panic_internals)]
#![feature(pattern)]
#![feature(pin_coerce_unsized_trait)]
#![feature(ptr_alignment_type)]
#![feature(ptr_cast_array)]
#![feature(ptr_metadata)]
#![feature(random)]
#![feature(raw_os_error_ty)]
#![feature(register_tool)]
#![feature(rev_into_inner)]
#![feature(seek_stream_len)]
#![feature(set_ptr_value)]
#![feature(share_trait)]
#![feature(sized_type_properties)]
#![feature(slice_from_ptr_range)]
#![feature(slice_index_methods)]
#![feature(slice_iter_mut_as_mut_slice)]
#![feature(slice_ptr_get)]
#![feature(slice_range)]
#![feature(std_internals)]
#![feature(temporary_niche_types)]
#![feature(transmutability)]
#![feature(trivial_clone)]
#![feature(trusted_fused)]
#![feature(trusted_len)]
#![feature(trusted_random_access)]
#![feature(try_blocks)]
#![feature(try_trait_v2)]
#![feature(try_trait_v2_residual)]
#![feature(tuple_trait)]
#![feature(ub_checks)]
#![feature(unicode_internals)]
#![feature(unsize)]
#![feature(write_all_vectored)]
#![feature(wtf8_internals)]
// tidy-alphabetical-end
//
// Language features:
// tidy-alphabetical-start
#![feature(allocator_internals)]
#![feature(allow_internal_unstable)]
#![feature(cfg_sanitize)]
#![feature(const_closures)]
#![feature(const_precise_live_drops)]
#![feature(const_trait_impl)]
#![feature(coroutine_trait)]
#![feature(decl_macro)]
#![feature(dropck_eyepatch)]
#![feature(f16)]
#![feature(f128)]
#![feature(fundamental)]
#![feature(impl_restriction)]
#![feature(intrinsics)]
#![feature(lang_items)]
#![feature(min_specialization)]
#![feature(multiple_supertrait_upcastable)]
#![feature(negative_impls)]
#![feature(rustc_attrs)]
#![feature(slice_internals)]
#![feature(staged_api)]
#![feature(stmt_expr_attributes)]
#![feature(strict_provenance_lints)]
#![feature(unboxed_closures)]
#![feature(unsized_fn_params)]
#![feature(with_negative_coherence)]
#![rustc_preserve_ub_checks]
// tidy-alphabetical-end

// tidy-alphabetical-start
#![register_tool(lint)]
// tidy-alphabetical-end

// Rustdoc features:
#![feature(doc_cfg)]
#![feature(doc_notable_trait)]
// Technically, this is a bug in rustdoc: rustdoc sees the documentation on `#[lang = slice_alloc]`
// blocks is for `&[T]`, which also has documentation using this feature in `core`, and gets mad
// that the feature-gate isn't enabled. Ideally, it wouldn't check for the feature gate for docs
// from other crates, but since this can only appear for lang items, it doesn't seem worth fixing.
#![feature(intra_doc_pointers)]

#[cfg(not(no_rc))]
#[stable(feature = "rust1", since = "1.0.0")]
pub use rcs::rc;

// Module with internal macros used by other modules (needs to be included before other modules).
#[macro_use]
mod macros;

mod raw_vec;

/// 引用计数指针的实现。
#[cfg(not(no_rc))]
mod rcs {
    pub mod rc;

    #[cfg(all(not(no_sync), target_has_atomic = "ptr"))]
    pub(crate) mod arc;
}

// Heaps provided for low-level allocation strategies
pub mod alloc;

// Primitive types using the heaps above

// Need to conditionally define the mod from `boxed.rs` to avoid
// duplicating the lang-items when building in test cfg; but also need
// to allow code to have `use boxed::Box;` declarations.
pub mod borrow;
pub mod boxed;
#[unstable(feature = "byte_str", issue = "134915")]
pub mod byte_str;
pub mod collections;
#[cfg(all(not(no_rc), not(no_sync), not(no_global_oom_handling)))]
pub mod ffi;
pub mod fmt;
pub mod intrinsics;
#[unstable(feature = "alloc_io", issue = "154046")]
pub mod io;
pub mod panicking;
pub mod slice;
pub mod str;
pub mod string;
#[cfg(all(not(no_rc), not(no_sync), target_has_atomic = "ptr"))]
pub mod sync;
#[cfg(all(not(no_global_oom_handling), not(no_rc), not(no_sync)))]
pub mod task;
pub mod vec;
#[cfg(all(not(no_rc), not(no_sync), not(no_global_oom_handling)))]
pub mod wtf8;

#[doc(hidden)]
#[unstable(feature = "liballoc_internals", issue = "none", reason = "implementation detail")]
pub mod __export {
    pub use core::format_args;
    pub use core::hint::must_use;
}
