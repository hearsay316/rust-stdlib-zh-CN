//! 提供 [`assert_unsafe_precondition`] 宏，以及一些
//! 覆盖常见前置条件的工具函数。

use crate::intrinsics::{self, const_eval_select};

/// 检查是否遵守了某个不安全函数的前置条件。
///
/// 如果在调用者被单态化（monomorphize，把泛型变成具体类型）时启用了调试断言，
/// 这个检查就会在运行时启用。在常量求值/Miri 中，用这个
/// 宏实现的语言 UB 检查总是会被忽略。
///
/// 这个宏应该
/// 按这样的形式调用：`assert_unsafe_precondition!(check_{library,language}_ub, "message", (ident: type = expr, ident: type = expr) => check_expr)`
/// 其中每个 `expr` 都会被求值，并作为函数参数 `ident: type` 传入。然后所有
/// 这些参数都会被传给一个函数，函数体是 `check_expr`。
/// 当这里防范的是违反语言 UB（也就是直接的 UB）时，选择 `check_language_ub`，
/// 这里的“直接”是按照 Rust 抽象机来说的。当这里防范的是违反一个有文档说明的库前置条件时，选择 `check_library_ub`，
/// 前提是它*不会立刻*导致语言 UB。
///
/// 如果用了 `check_library_ub`，但这个检查实际上防范的是语言 UB，这个检查会
/// 让常量求值/Miri 变慢，我们会得到 panic 消息，而不是解释器给出的友好的
/// 诊断信息，但我们检测 UB 的能力不变。
/// 但如果用了 `check_language_ub`，而这个检查实际上是为了库 UB，这个检查
/// 在常量求值/Miri 中会被省略，于是 UB 可能发生了却没被发现。即使我们最终执行了
/// 依赖于这个库 UB 的语言 UB，Miri 报告的回溯也可能离
/// 最初的原因很远。
///
/// 这些检查位于一个条件的后面，这个条件是在代码生成时求值的，而不是像
/// [`debug_assert`] 那样在宏展开时求值。这意味着，一个在开启优化、关闭调试
/// 断言的条件下构建的标准库，会在它的单态化版本里把这些检查优化掉，但如果
/// 标准库的某个调用者启用了调试断言，并且单态化了
/// 这个宏的一次展开，那个单态化版本就会包含这个检查。
///
/// 由于这些检查在 MIR 里无法被优化掉，所以在调用和
/// 实现两边都必须小心，以减轻它们带来的编译期开销。对这个宏的调用总是展开成
/// 这样的结构：
/// ```ignore (pseudocode)
/// if ::core::intrinsics::check_language_ub() {
///     precondition_check(args)
/// }
/// ```
/// 其中 `precondition_check` 是单态的，带有 `#[rustc_nounwind]`、`#[inline]` 和
/// `#[rustc_no_mir_inline]` 这些属性。这组属性确保实际的检查逻辑
/// 只会被编译一次，并且生成的 IR 最少，因为这个检查不能在
/// MIR 中被内联，但*可以*被代码生成后端内联并完全优化。
///
/// 调用者应该避免引入任何其他的 `let` 绑定，或者在宏之外写任何代码
/// 来调用它。由于预编译的标准库是带完整调试信息构建的，而这些
/// 变量在 MIR 里无法被优化掉，一个看起来无害的 `let` 产生的
/// 调试信息就可能多到让调试构建的编译时间受到可测量的影响。
#[macro_export]
#[unstable(feature = "ub_checks", issue = "none")]
macro_rules! assert_unsafe_precondition {
    ($kind:ident, $message:expr, ($($name:ident:$ty:ty = $arg:expr),*$(,)?) => $e:expr $(,)?) => {
        {
            // This check is inlineable, but not by the MIR inliner.
            // The reason for this is that the MIR inliner is in an exceptionally bad position
            // to think about whether or not to inline this. In MIR, this call is gated behind `debug_assertions`,
            // which will codegen to `false` in release builds. Inlining the check would be wasted work in that case and
            // would be bad for compile times.
            //
            // LLVM on the other hand sees the constant branch, so if it's `false`, it can immediately delete it without
            // inlining the check. If it's `true`, it can inline it and get significantly better performance.
            #[rustc_no_mir_inline]
            #[inline]
            #[rustc_nounwind]
            #[track_caller]
            const fn precondition_check($($name:$ty),*) {
                if !$e {
                    let msg = concat!("unsafe precondition(s) violated: ", $message,
                        "\n\nThis indicates a bug in the program. \
                        This Undefined Behavior check is optional, and cannot be relied on for safety.");
                    ::core::panicking::panic_nounwind_fmt(::core::fmt::Arguments::from_str(msg), false);
                }
            }

            if ::core::ub_checks::$kind() {
                precondition_check($($arg,)*);
            }
        }
    };
}
#[unstable(feature = "ub_checks", issue = "none")]
pub use assert_unsafe_precondition;
/// 在进行 UB 检查时，库 UB 的检查总是启用的
/// （而且我们用一个重新导出，这样就不会有多余的包装函数）。
#[unstable(feature = "ub_checks", issue = "none")]
pub use intrinsics::ub_checks as check_library_ub;

/// 判断我们是否应该检查语言 UB。
///
/// 意图是在解释器里运行时不做这个检查，因为解释器有它自己的
/// 语言 UB 检查，通常能给出更好的错误信息。
#[inline]
#[rustc_allow_const_fn_unstable(const_eval_select)]
pub(crate) const fn check_language_ub() -> bool {
    // Only used for UB checks so we may const_eval_select.
    const_eval_select!(
        @capture { } -> bool:
        if const {
            // Always disable UB checks.
            false
        } else {
            // Disable UB checks in Miri.
            !cfg!(miri) && intrinsics::ub_checks()
        }
    )
}

/// 检查 `ptr` 相对于给定的对齐是否正确对齐，并且
/// 如果 `is_zst == false`，检查 `ptr` 不为空。
///
/// 在 `const` 中，这个检查是近似的，可能虚假地失败。它主要是为
/// 带有 `check_language_ub` 的 `assert_unsafe_precondition!` 准备的，在这种情况下
/// 这个检查在 `const` 里本来就不会执行。
#[inline]
#[rustc_allow_const_fn_unstable(const_eval_select)]
pub(crate) const fn maybe_is_aligned_and_not_null(
    ptr: *const (),
    align: usize,
    is_zst: bool,
) -> bool {
    // This is just for safety checks so we can const_eval_select.
    maybe_is_aligned(ptr, align) && (is_zst || !ptr.is_null())
}

/// 检查 `ptr` 相对于给定的对齐是否正确对齐。
///
/// 在 `const` 中，这个检查是近似的，可能虚假地失败。它主要是为
/// 带有 `check_language_ub` 的 `assert_unsafe_precondition!` 准备的，在这种情况下
/// 这个检查在 `const` 里本来就不会执行。
#[inline]
#[rustc_allow_const_fn_unstable(const_eval_select)]
pub(crate) const fn maybe_is_aligned(ptr: *const (), align: usize) -> bool {
    // This is just for safety checks so we can const_eval_select.
    const_eval_select!(
        @capture { ptr: *const (), align: usize } -> bool:
        if const {
            true
        } else {
            ptr.is_aligned_to(align)
        }
    )
}

#[inline]
pub(crate) const fn is_valid_allocation_size(size: usize, len: usize) -> bool {
    let max_len = if size == 0 { usize::MAX } else { isize::MAX as usize / size };
    len <= max_len
}

/// 检查从 `src` 和 `dst` 开始、大小为
/// `count * size` 的内存区域*没有*重叠。
///
/// 注意，在常量求值中这个函数只是返回 `true`，所以必须
/// 只和 `assert_unsafe_precondition!` 一起使用，和 `is_aligned_and_not_null` 类似。
#[inline]
#[rustc_allow_const_fn_unstable(const_eval_select)]
pub(crate) const fn maybe_is_nonoverlapping(
    src: *const (),
    dst: *const (),
    size: usize,
    count: usize,
) -> bool {
    // This is just for safety checks so we can const_eval_select.
    const_eval_select!(
        @capture { src: *const (), dst: *const (), size: usize, count: usize } -> bool:
        if const {
            true
        } else {
            let src_usize = src.addr();
            let dst_usize = dst.addr();
            let Some(size) = size.checked_mul(count) else {
                crate::panicking::panic_nounwind(
                    "is_nonoverlapping: `size_of::<T>() * count` overflows a usize",
                )
            };
            let diff = src_usize.abs_diff(dst_usize);
            // If the absolute distance between the ptrs is at least as big as the size of the buffer,
            // they do not overlap.
            diff >= size
        }
    )
}
