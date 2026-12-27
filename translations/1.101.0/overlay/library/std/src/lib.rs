//! # <a id="the-rust-standard-library"></a>Rust 标准库
//!
//! Rust 标准库是可移植的 Rust 软件的基础，是
//! 一组最小化的、经过实战检验的共享抽象，服务于[更广大的 Rust
//! 生态系统][crates.io]。它提供了核心类型，例如 [`Vec<T>`] 和
//! [`Option<T>`]，库所定义的[对语言
//! 原始类型的操作](#primitives)、[标准宏](#macros)、[I/O] 和
//! [多线程][multithreading]，以及[许多其他东西][other]。
//!
//! `std` 默认对所有 Rust crate 可用。因此，
//! 可以在 [`use`] 语句里通过路径
//! `std` 来访问标准库，就像 [`use std::env`] 那样。
//!
//! # <a id="how-to-read-this-documentation"></a>如何阅读这份文档
//!
//! 如果你已经知道要找的东西的名字，最快的
//! 找到它的办法是使用页面上方的 <a href="#" onclick="window.searchState.focus();">搜索
//! 按钮</a>。
//!
//! 否则，你可能想跳到下面这些有用的章节之一：
//!
//! * [`std::*` 模块](#modules)
//! * [原始类型](#primitives)
//! * [标准宏](#macros)
//! * [Rust 预导入模块][The Rust Prelude]
//!
//! 如果你是第一次来这里，标准库的文档是
//! 为了随便翻翻而写的。点击有趣的东西
//! 通常会把你带到有趣的地方。不过，有一些重要的内容
//! 你不会想错过，所以请继续读下去，看看标准库和
//! 它的文档的导览！
//!
//! 一旦你熟悉了标准库的内容，你可能会
//! 开始觉得这些文字太啰嗦、让人分心。在你
//! 学习的这个阶段，你可能会想按下
//! "<svg style="width:0.75rem;height:0.75rem" viewBox="0 0 12 12" stroke="currentColor" fill="none"><path d="M2,2l4,4l4,-4M2,6l4,4l4,-4"/></svg>&nbsp;Summary"
//! 页面顶部附近的按钮，把文档折叠起来，变成更容易浏览的视图。
//!
//! 当你在看页面顶部的时候，也请注意
//! “Source”（源码）链接。Rust 的 API 文档是附带源
//! 代码的，我们鼓励你去读它。标准库的源
//! 代码质量通常很高，偷偷看一眼幕布后面
//! 往往让人很有启发。
//!
//! # <a id="what-is-in-the-standard-library-documentation"></a>标准库文档里有什么？
//!
//! 首先，Rust 标准库被分成许多个各有侧重的
//! 模块，[这个页面往下有完整的列表](#modules)。这些模块是
//! 铸就整个 Rust 的基石，它们有着响亮的名字，
//! 例如 [`std::slice`] 和 [`std::cmp`]。模块的文档通常
//! 包含这个模块的概览和一些示例，是
//! 开始熟悉这个库的好地方。
//!
//! 其次，[原始类型][primitive types]上的隐式方法在这里有文档。这可能
//! 让人感到困惑，原因有两个：
//!
//! 1. 原始类型是由编译器实现的，而标准库
//!    直接在原始类型上实现方法（而且它是唯一一个
//!    这么做的标准库），它们[在关于
//!    原始类型的章节里有记载](#primitives)。
//! 2. 标准库导出了许多*和
//!    原始类型同名*的模块。这些模块定义了和这个原始
//!    类型相关的额外项，但不包含那些至关重要的方法。
//!
//! 举例来说，有一个[关于原始类型
//! `char` 的页面](primitive::char)，它列出了可以在
//! 字符上调用的所有方法（非常有用），还有一个[关于模块
//! `std::char` 的页面](crate::char)，它记录了这些方法创建的迭代器类型和错误类型
//! （很少用到）。
//!
//! 请注意原始类型 [`str`] 和 [`[T]`][prim@slice]（也
//! 叫做“slice”，切片）的文档。对 [`String`] 和 [`Vec<T>`] 的许多方法调用实际上
//! 分别调用的是 [`str`] 和 [`[T]`][prim@slice] 上的方法，这是通过[解引用强制
//! 转换][deref-coercions]完成的。
//!
//! 第三，标准库定义了 [Rust 预导入模块][The Rust Prelude]，这是一个
//! 小型的项集合（主要是 trait），它会被导入到每个
//! crate 的每个模块中。预导入模块里的 trait 无处不在，这让预导入模块的
//! 文档成为学习这个库的一个很好的入口。
//!
//! 最后，标准库导出了一些标准宏，并
//! [在这个页面上列出了它们](#macros)（严格来说，并不是所有的标准
//! 宏都由标准库定义——有些是由
//! 编译器定义的——但它们同样在这里被记录）。和预导入模块一样，
//! 标准宏默认会被导入到所有的 crate 里。
//!
//! # <a id="contributing-changes-to-the-documentation"></a>为文档贡献修改
//!
//! 你可以在[这里](
//! https://rustc-dev-guide.rust-lang.org/contributing.html#writing-documentation)查看 Rust 的贡献指南。
//! 这份文档的源码可以在
//! [GitHub](https://github.com/rust-lang/rust) 上的 'library/std/' 目录里找到。
//! 要贡献修改，请务必先阅读指南，然后
//! 为你建议的修改提交 pull request。
//!
//! 欢迎贡献！如果你看到文档中有一处可以
//! 改进的地方，请提交 PR，或者先在 [Zulip][t-libs-zulip] 上
//! 的 #t-libs 频道和我们聊聊。
//!
//! # <a id="a-tour-of-the-rust-standard-library"></a>Rust 标准库导览
//!
//! 这份 crate 文档的其余部分专门用来指出
//! Rust 标准库的一些值得注意的特性。
//!
//! ## <a id="containers-and-collections"></a>容器和集合
//!
//! [`option`] 和 [`result`] 模块定义了可选值和错误处理
//! 类型：[`Option<T>`] 和 [`Result<T, E>`]。[`iter`] 模块定义了
//! Rust 的迭代器 trait [`Iterator`]，它和 [`for`] 循环配合，
//! 用来访问集合。
//!
//! 标准库提供了三种处理内存中
//! 连续区域的常见方式：
//!
//! * [`Vec<T>`] —— 在堆上分配的*向量*（vector），可以在运行时调整大小。
//! * [`[T; N]`][prim@array] —— 内联的*数组*（array），大小在编译时固定。
//! * [`[T]`][prim@slice] —— 动态大小的*切片*（slice），可以是任何其他类型的连续
//!   存储的切片，不管它是不是在堆上分配的。
//!
//! 切片只能通过某种*指针*来处理，因此它有
//! 很多种形式，例如：
//!
//! * `&[T]` —— *共享切片*
//! * `&mut [T]` —— *可变切片*
//! * [`Box<[T]>`][owned slice] —— *拥有所有权的切片*
//!
//! [`str`] 是一种 UTF-8 字符串切片，它是一个原始类型，标准库
//! 为它定义了许多方法。Rust 的 [`str`] 通常通过
//! 不可变引用 `&str` 来访问。而拥有所有权的 [`String`] 则
//! 用来构建和修改字符串。
//!
//! 转换成字符串时使用 [`format!`] 宏，从
//! 字符串转换出来时使用 [`FromStr`] trait。
//!
//! 把数据放进一个引用计数的盒子，也就是 [`Rc`]
//! 类型里，就可以共享它；如果再把它放在 [`Cell`] 或 [`RefCell`] 里，
//! 还可以在共享的同时修改它。同样，在并发场景下，通常会把一个
//! 原子引用计数的盒子 [`Arc`] 和 [`Mutex`] 搭配使用，来得到同样的
//! 效果。
//!
//! [`collections`] 模块定义了映射、集合、链表和其他
//! 常见的集合类型，包括常用的 [`HashMap<K, V>`]。
//!
//! ## <a id="platform-abstractions-and-io"></a>平台抽象和 I/O
//!
//! 除了基本数据类型之外，标准库主要关心的是
//! 对常见平台之间的差异进行抽象，最显著的是 Windows 和
//! 各种 Unix 衍生系统。
//!
//! 常见的 I/O 类型，包括[文件][files]、[TCP] 和 [UDP]，定义在
//! [`io`]、[`fs`] 和 [`net`] 模块里。
//!
//! [`thread`] 模块包含 Rust 的线程抽象。[`sync`]
//! 包含更多基本的共享内存类型，包括 [`atomic`]、[`mpmc`] 和
//! [`mpsc`]，后者包含用于消息传递的通道类型。
//!
//! # <a id="use-before-and-after-main"></a>在 `main()` 之前和之后使用
//!
//! 标准库的许多部分预期能在 `main()` 之前和之后工作；
//! 但这既没有保证，也没有通过测试来确保。建议你编写自己的测试，
//! 并在你希望支持的每个平台上运行它们。
//! 这意味着在 main 之前/之后使用 `std`，尤其是使用和
//! 操作系统或全局状态交互的功能，不受稳定性和可移植性保证的约束，而只是
//! 尽力提供。不过，我们仍然欢迎错误报告。
//!
//! 另一方面，`core` 和 `alloc` 很有可能能在这样的环境中工作，
//! 但要注意，任何可挂钩的行为（例如 panic、oom（内存不足）处理或分配器）也会
//! 取决于这些钩子是否兼容。
//!
//! 有些功能在 main 之外的行为也可能不同，例如标准输入输出可能变成不缓冲的，
//! 有些 panic 可能变成中止（abort），回溯可能无法得到符号化，等等。
//!
//! 已知限制的不完整列表：
//!
//! - 在 main 之后使用线程局部变量，这也会影响一些其他功能：
//!   - [`thread::current()`]
//! - 在 UNIX 上，在 main 之前，文件描述符 0、1 和 2 可能没有
//!   （在 main 期间它们保证是打开的，
//!    如果程序启动时它们没有打开，就会被打开并指向 /dev/null，模式为 O_RDWR）
//!
//!
//! [I/O]: io
//! [TCP]: net::TcpStream
//! [The Rust Prelude]: prelude
//! [UDP]: net::UdpSocket
//! [`Arc`]: sync::Arc
//! [owned slice]: boxed
//! [`Cell`]: cell::Cell
//! [`FromStr`]: str::FromStr
//! [`HashMap<K, V>`]: collections::HashMap
//! [`Mutex`]: sync::Mutex
//! [`Option<T>`]: option::Option
//! [`Rc`]: rc::Rc
//! [`RefCell`]: cell::RefCell
//! [`Result<T, E>`]: result::Result
//! [`Vec<T>`]: vec::Vec
//! [`atomic`]: sync::atomic
//! [`for`]: ../book/ch03-05-control-flow.html#looping-through-a-collection-with-for
//! [`str`]: prim@str
//! [`mpmc`]: sync::mpmc
//! [`mpsc`]: sync::mpsc
//! [`std::cmp`]: cmp
//! [`std::slice`]: mod@slice
//! [`use std::env`]: env/index.html
//! [`use`]: ../book/ch07-02-defining-modules-to-control-scope-and-privacy.html
//! [crates.io]: https://crates.io
//! [deref-coercions]: ../book/ch15-02-deref.html#implicit-deref-coercions-with-functions-and-methods
//! [files]: fs::File
//! [multithreading]: thread
//! [other]: #what-is-in-the-standard-library-documentation
//! [primitive types]: ../book/ch03-02-data-types.html
//! [t-libs-zulip]: https://rust-lang.zulipchat.com/#narrow/channel/219381-t-libs/
//! [array]: prim@array
//! [slice]: prim@slice

#![cfg_attr(not(restricted_std), stable(feature = "rust1", since = "1.0.0"))]
#![cfg_attr(
    restricted_std,
    unstable(
        feature = "restricted_std",
        issue = "none",
        reason = "You have attempted to use a standard library built for a platform that it doesn't \
            know how to support. Consider building it for a known environment, disabling it with \
            `#![no_std]` or overriding this warning by enabling this feature."
    )
)]
#![rustc_preserve_ub_checks]
#![doc(
    html_playground_url = "https://play.rust-lang.org/",
    issue_tracker_base_url = "https://github.com/rust-lang/rust/issues/",
    test(no_crate_inject, attr(deny(warnings))),
    test(attr(allow(dead_code, deprecated, unused_variables, unused_mut)))
)]
#![doc(rust_logo)]
#![doc(auto_cfg(hide(no_global_oom_handling)))]
// Don't link to std. We are std.
#![no_std]
// Tell the compiler to link to either panic_abort or panic_unwind
#![needs_panic_runtime]
//
// Lints:
#![warn(deprecated_in_future)]
#![warn(missing_docs)]
#![warn(unreachable_pub)]
#![warn(missing_debug_implementations)]
#![allow(explicit_outlives_requirements)]
#![allow(internal_features)]
#![deny(implicit_provenance_casts)]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(rustdoc::redundant_explicit_links)]
#![warn(rustdoc::unescaped_backticks)]
// Ensure that std can be linked against panic_abort despite compiled with `-C panic=unwind`
#![deny(ffi_unwind_calls)]
// std may use features in a platform-specific way
#![allow(unused_features)]
//
// Features:
#![cfg_attr(
    test,
    feature(internal_output_capture, print_internals, super_let, update_panic_count, rt)
)]
#![cfg_attr(
    all(target_vendor = "fortanix", target_env = "sgx"),
    feature(slice_index_methods, coerce_unsized, sgx_platform)
)]
#![cfg_attr(all(test, target_os = "uefi"), feature(uefi_std))]
#![cfg_attr(target_family = "wasm", feature(stdarch_wasm_atomic_wait))]
#![cfg_attr(target_arch = "wasm64", feature(simd_wasm64))]
//
// Language features:
// tidy-alphabetical-start
#![feature(abort_immediate)]
#![feature(alloc_error_handler)]
#![feature(allocator_internals)]
#![feature(allow_internal_unsafe)]
#![feature(allow_internal_unstable)]
#![feature(asm_experimental_arch)]
#![feature(autodiff)]
#![feature(cfg_sanitizer_cfi)]
#![feature(cfg_target_has_threads)]
#![feature(cfg_target_thread_local)]
#![feature(cfi_encoding)]
#![feature(const_eval_select)]
#![feature(const_trait_impl)]
#![feature(decl_macro)]
#![feature(deprecated_suggestion)]
#![feature(diagnostic_on_move)]
#![feature(doc_cfg)]
#![feature(doc_masked)]
#![feature(doc_notable_trait)]
#![feature(dropck_eyepatch)]
#![feature(f16)]
#![feature(f128)]
#![feature(ffi_const)]
#![feature(gpu_offload)]
#![feature(impl_restriction)]
#![feature(intra_doc_pointers)]
#![feature(lang_items)]
#![feature(link_cfg)]
#![feature(linkage)]
#![feature(macro_metavar_expr_concat)]
#![feature(min_specialization)]
#![feature(must_not_suspend)]
#![feature(needs_panic_runtime)]
#![feature(negative_impls)]
#![feature(prelude_import)]
#![feature(rustc_attrs)]
#![feature(rustdoc_internals)]
#![feature(staged_api)]
#![feature(stmt_expr_attributes)]
#![feature(strict_provenance_lints)]
#![feature(thread_local)]
#![feature(try_blocks)]
#![feature(try_trait_v2)]
#![feature(type_alias_impl_trait)]
// tidy-alphabetical-end
//
// Library features (core):
// tidy-alphabetical-start
#![feature(borrowed_buf_init)]
#![feature(byte_str)]
#![feature(byte_str_internals)]
#![feature(c_size_t)]
#![feature(can_vector)]
#![feature(cast_maybe_uninit)]
#![feature(char_internals)]
#![feature(clone_to_uninit)]
#![feature(const_clone)]
#![feature(const_convert)]
#![feature(const_default)]
#![feature(core_float_math)]
#![feature(core_intrinsics)]
#![feature(core_io)]
#![feature(core_io_borrowed_buf)]
#![feature(core_io_internals)]
#![feature(cursor_split)]
#![feature(derive_const)]
#![feature(duration_constants)]
#![feature(error_generic_member_access)]
#![feature(error_iter)]
#![feature(exact_size_is_empty)]
#![feature(extend_one)]
#![feature(float_gamma)]
#![feature(float_minimum_maximum)]
#![feature(fmt_internals)]
#![feature(fn_static)]
#![feature(formatting_options)]
#![feature(generic_atomic)]
#![feature(hash_map_internals)]
#![feature(hash_map_macro)]
#![feature(hasher_prefixfree_extras)]
#![feature(hashmap_internals)]
#![feature(hint_must_use)]
#![feature(io_error_inprogress)]
#![feature(io_error_input_output_error)]
#![feature(io_error_more)]
#![feature(io_error_too_many_open_files)]
#![feature(io_error_uncategorized)]
#![feature(io_slice_as_bytes)]
#![feature(ip)]
#![feature(ipv6_hop_limit)]
#![feature(iter_advance_by)]
#![feature(iter_next_chunk)]
#![feature(maybe_dangling)]
#![feature(maybe_uninit_array_assume_init)]
#![feature(maybe_uninit_fill)]
#![feature(once_lazy_lock_get_unchecked)]
#![feature(panic_can_unwind)]
#![feature(panic_internals)]
#![feature(pin_coerce_unsized_trait)]
#![feature(pointer_is_aligned_to)]
#![feature(portable_simd)]
#![feature(ptr_as_uninit)]
#![feature(ptr_mask)]
#![feature(random)]
#![feature(raw_os_error_ty)]
#![feature(register_tool)]
#![feature(seek_io_take_position)]
#![feature(seek_stream_len)]
#![feature(share_trait)]
#![feature(slice_internals)]
#![feature(slice_ptr_get)]
#![feature(slice_range)]
#![feature(std_internals)]
#![feature(str_internals)]
#![feature(sync_unsafe_cell)]
#![feature(temporary_niche_types)]
#![feature(ub_checks)]
#![feature(uint_carryless_mul)]
#![feature(unsafe_pinned)]
#![feature(used_with_arg)]
#![feature(widening_mul)]
#![feature(write_all_vectored)]
// tidy-alphabetical-end
//
// Library features (alloc):
// tidy-alphabetical-start
#![feature(alloc_io)]
#![feature(allocator_ext)]
#![feature(buf_read_has_data_left)]
#![feature(clone_from_ref)]
#![feature(get_mut_unchecked)]
#![feature(map_try_insert)]
#![feature(read_buf)]
#![feature(slice_concat_trait)]
#![feature(thin_box)]
#![feature(try_reserve_kind)]
#![feature(try_with_capacity)]
#![feature(unique_rc_arc)]
#![feature(wtf8_internals)]
// tidy-alphabetical-end
//
// Library features (unwind):
// tidy-alphabetical-start
#![feature(panic_unwind)]
// tidy-alphabetical-end
//
// Library features (std_detect):
// tidy-alphabetical-start
#![feature(stdarch_internal)]
// tidy-alphabetical-end
//
// Only for re-exporting:
// tidy-alphabetical-start
#![feature(async_iterator)]
#![feature(cfg_accessible)]
#![feature(cfg_eval)]
#![feature(concat_bytes)]
#![feature(const_format_args)]
#![feature(custom_test_frameworks)]
#![feature(edition_panic)]
#![feature(format_args_nl)]
#![feature(log_syntax)]
#![feature(test)]
#![feature(trace_macros)]
// tidy-alphabetical-end
//
// Only used in tests/benchmarks:
//
// Only for const-ness:
// tidy-alphabetical-start
#![feature(io_const_error)]
// tidy-alphabetical-end
//
#![default_lib_allocator]
// Removed features
#![unstable_removed(
    feature = "concat_idents",
    reason = "Replaced by the macro_metavar_expr_concat feature",
    link = "https://github.com/rust-lang/rust/issues/29599#issuecomment-2986866250",
    since = "1.90.0"
)]
// tidy-alphabetical-start
#![register_tool(lint)]
// tidy-alphabetical-end
//

// The Rust prelude
// The compiler expects the prelude definition to be defined before its use statement.
pub mod prelude;

// Explicitly import the prelude. The compiler uses this same unstable attribute
// to import the prelude implicitly when building crates that depend on std.
#[prelude_import]
#[allow(unused)]
use prelude::rust_2024::*;

// Access to Bencher, etc.
#[cfg(test)]
extern crate test;

#[allow(unused_imports)] // macros from `alloc` are not used on all platforms
#[macro_use]
extern crate alloc as alloc_crate;

// Many compiler tests depend on libc being pulled in by std
// so include it here even if it's unused.
#[doc(masked)]
#[allow(unused_extern_crates)]
#[cfg(not(all(windows, target_env = "msvc")))]
extern crate libc;

// We always need an unwinder currently for backtraces
#[doc(masked)]
#[allow(unused_extern_crates)]
extern crate unwind;

// FIXME: #94122 this extern crate definition only exist here to stop
// miniz_oxide docs leaking into std docs. Find better way to do it.
// Remove exclusion from tidy platform check when this removed.
#[doc(masked)]
#[allow(unused_extern_crates)]
#[cfg(all(
    not(all(windows, target_env = "msvc", not(target_vendor = "uwp"))),
    feature = "miniz_oxide"
))]
extern crate miniz_oxide;

// During testing, this crate is not actually the "real" std library, but rather
// it links to the real std library, which was compiled from this same source
// code. So any lang items std defines are conditionally excluded (or else they
// would generate duplicate lang item errors), and any globals it defines are
// _not_ the globals used by "real" std. So this import, defined only during
// testing gives test-std access to real-std lang items and globals. See #2912
#[cfg(test)]
extern crate std as realstd;

// The standard macros that are not built-in to the compiler.
#[macro_use]
mod macros;

// The runtime entry point and a few unstable public functions used by the
// compiler
#[macro_use]
pub mod rt;

#[stable(feature = "rust1", since = "1.0.0")]
pub use core::any;
#[stable(feature = "core_array", since = "1.35.0")]
pub use core::array;
#[unstable(feature = "async_iterator", issue = "79024")]
pub use core::async_iter;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::cell;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::char;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::clone;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::cmp;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::convert;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::default;
#[unstable(feature = "field_projections", issue = "145383")]
pub use core::field;
#[stable(feature = "futures_api", since = "1.36.0")]
pub use core::future;
#[stable(feature = "core_hint", since = "1.27.0")]
pub use core::hint;
#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use core::i8;
#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use core::i16;
#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use core::i32;
#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use core::i64;
#[stable(feature = "i128", since = "1.26.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use core::i128;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::intrinsics;
#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use core::isize;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::iter;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::marker;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::mem;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::ops;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::option;
#[stable(feature = "pin", since = "1.33.0")]
pub use core::pin;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::ptr;
#[stable(feature = "new_range_api", since = "1.96.0")]
pub use core::range;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::result;
#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use core::u8;
#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use core::u16;
#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use core::u32;
#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use core::u64;
#[stable(feature = "i128", since = "1.26.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use core::u128;
#[unstable(feature = "unsafe_binders", issue = "130516")]
pub use core::unsafe_binder;
#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated, clippy::legacy_numeric_constants)]
pub use core::usize;

#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::borrow;
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::boxed;
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::fmt;
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::format;
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::rc;
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::slice;
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::str;
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::string;
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::vec;

#[path = "num/f128.rs"]
pub mod f128;
#[path = "num/f16.rs"]
pub mod f16;
#[path = "num/f32.rs"]
pub mod f32;
#[path = "num/f64.rs"]
pub mod f64;

#[macro_use]
pub mod thread;
pub mod ascii;
pub mod backtrace;
#[unstable(feature = "byte_str", issue = "134915")]
pub mod byte_str;
pub mod collections;
pub mod env;
pub mod error;
pub mod ffi;
pub mod fs;
pub mod hash;
pub mod io;
pub mod net;
pub mod num;
#[allow(unreachable_pub)]
pub mod os;
pub mod panic;
#[unstable(feature = "pattern_types", issue = "123646")]
pub mod pat;
pub mod path;
pub mod process;
#[unstable(feature = "random", issue = "130703")]
pub mod random;
pub mod sync;
pub mod time;
#[unstable(feature = "view_types", issue = "155938")]
pub mod view;

// Pull in `std_float` crate  into std. The contents of
// `std_float` are in a different repository: rust-lang/portable-simd.
#[path = "../../portable-simd/crates/std_float/src/lib.rs"]
#[allow(missing_debug_implementations, dead_code, unsafe_op_in_unsafe_fn)]
#[allow(rustdoc::bare_urls)]
#[unstable(feature = "portable_simd", issue = "86656")]
mod std_float;

#[unstable(feature = "portable_simd", issue = "86656")]
pub mod simd {
    #![doc = include_str!("../../portable-simd/crates/core_simd/src/core_simd_docs.md")]

    #[doc(inline)]
    pub use core::simd::*;

    #[doc(inline)]
    pub use crate::std_float::StdFloat;
}

#[unstable(feature = "autodiff", issue = "124509")]
#[doc = include_str!("../../core/src/autodiff.md")]
pub mod autodiff {
    /// 这个宏处理自动微分。
    pub use core::autodiff::{autodiff_forward, autodiff_reverse};
}

#[unstable(feature = "gpu_offload", issue = "131513")]
#[doc = include_str!("../../core/src/offload.md")]
pub mod offload {
    pub use core::offload::{offload, offload_kernel};
}

#[stable(feature = "futures_api", since = "1.36.0")]
pub mod task {
    //! 用于处理异步任务的类型和 trait。

    #[doc(inline)]
    #[stable(feature = "wake_trait", since = "1.51.0")]
    pub use alloc::task::*;
    #[doc(inline)]
    #[stable(feature = "futures_api", since = "1.36.0")]
    pub use core::task::*;
}

#[doc = include_str!("../../stdarch/crates/core_arch/src/core_arch_docs.md")]
#[stable(feature = "simd_arch", since = "1.27.0")]
pub mod arch {
    #[stable(feature = "simd_arch", since = "1.27.0")]
    // The `no_inline`-attribute is required to make the documentation of all
    // targets available.
    // See https://github.com/rust-lang/rust/pull/57808#issuecomment-457390549 for
    // more information.
    #[doc(no_inline)] // Note (#82861): required for correct documentation
    pub use core::arch::*;

    #[stable(feature = "simd_aarch64", since = "1.60.0")]
    pub use std_detect::is_aarch64_feature_detected;
    #[unstable(feature = "stdarch_arm_feature_detection", issue = "111190")]
    pub use std_detect::is_arm_feature_detected;
    #[stable(feature = "stdarch_loongarch_feature", since = "1.89.0")]
    pub use std_detect::is_loongarch_feature_detected;
    #[unstable(feature = "stdarch_mips_feature_detection", issue = "111188")]
    pub use std_detect::is_mips_feature_detected;
    #[unstable(feature = "stdarch_powerpc_feature_detection", issue = "111191")]
    pub use std_detect::is_powerpc_feature_detected;
    #[stable(feature = "riscv_ratified", since = "1.78.0")]
    pub use std_detect::is_riscv_feature_detected;
    #[stable(feature = "stdarch_s390x_feature_detection", since = "1.93.0")]
    pub use std_detect::is_s390x_feature_detected;
    #[stable(feature = "simd_x86", since = "1.27.0")]
    pub use std_detect::is_x86_feature_detected;
}

// This was stabilized in the crate root so we have to keep it there.
#[stable(feature = "simd_x86", since = "1.27.0")]
pub use std_detect::is_x86_feature_detected;

#[allow(unreachable_pub)]
mod sys;

pub mod alloc;

// Private support modules
mod panicking;

#[path = "../../backtrace/src/lib.rs"]
#[allow(implicit_provenance_casts, unsafe_op_in_unsafe_fn)]
#[allow(clippy::len_zero, clippy::needless_borrow, clippy::filter_map_next)] // FIXME
mod backtrace_rs;

#[stable(feature = "cfg_select", since = "1.95.0")]
pub use core::cfg_select;
#[unstable(
    feature = "concat_bytes",
    issue = "87555",
    reason = "`concat_bytes` is not stable enough for use and is subject to change"
)]
pub use core::concat_bytes;
#[allow(clippy::useless_attribute)]
#[expect(
    ineffective_unstable_reexports,
    reason = "accepted as stable after accidental stabilization in 1.96, see #154645"
)]
#[unstable(feature = "derive_macro_global_path", issue = "154645")]
pub use core::derive;
#[unstable(feature = "gca_min_const_items", issue = "132980", implied_by = "gca_adts")]
pub use core::gca;
#[stable(feature = "matches_macro", since = "1.42.0")]
pub use core::matches;
#[stable(feature = "core_primitive", since = "1.43.0")]
pub use core::primitive;
#[unstable(feature = "temporary_rescoping", issue = "167166")]
pub use core::temporary_rescoping;
#[stable(feature = "todo_macro", since = "1.40.0")]
pub use core::todo;
// Re-export built-in macros defined through core.
#[stable(feature = "builtin_macro_prelude", since = "1.38.0")]
pub use core::{
    assert, cfg, column, compile_error, concat, const_format_args, env, file, format_args,
    format_args_nl, include, include_bytes, include_str, line, log_syntax, module_path, option_env,
    stringify, trace_macros,
};
// Re-export macros defined in core.
#[stable(feature = "rust1", since = "1.0.0")]
#[expect(deprecated, reason = "`try! macro")]
pub use core::{
    assert_eq, assert_ne, debug_assert, debug_assert_eq, debug_assert_ne, r#try, unimplemented,
    unreachable, write, writeln,
};
#[stable(feature = "assert_matches", since = "1.96.0")]
pub use core::{assert_matches, debug_assert_matches};

// Re-export unstable derive macro defined through core.
#[unstable(feature = "derive_from", issue = "144889")]
/// 包含不稳定的 `From` derive 宏的不稳定模块。
pub mod from {
    #[unstable(feature = "derive_from", issue = "144889")]
    pub use core::from::From;
}

// We include the following files here *again* (they are already included in libcore)
// so that they show up in search results for the std crate, and to avoid breaking
// existing links:

// documentation for built-in attributes. Using `include!` because rustdoc
// only looks for these modules at the crate level.
include!("../../core/src/attribute_docs.rs");

// Include a number of private modules that exist solely to provide
// the rustdoc documentation for the existing keywords. Using `include!`
// because rustdoc only looks for these modules at the crate level.
include!("../../core/src/keyword_docs.rs");

// Include a number of private modules that exist solely to provide
// the rustdoc documentation for primitive types. Using `include!`
// because rustdoc only looks for these modules at the crate level.
include!("../../core/src/primitive_docs.rs");

// This is required to avoid an unstable error when `restricted-std` is not
// enabled. The use of #![feature(restricted_std)] in rustc-std-workspace-std
// is unconditional, so the unstable feature needs to be defined somewhere.
#[unstable(feature = "restricted_std", issue = "none")]
mod __restricted_std_workaround {}

#[cfg(test)]
#[allow(dead_code)] // Not used in all configurations.
pub(crate) mod test_helpers;
