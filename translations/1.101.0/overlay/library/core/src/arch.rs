#![doc = include_str!("../../stdarch/crates/core_arch/src/core_arch_docs.md")]

#[allow(
    // some targets don't have anything to reexport, which
    // makes the `pub use` unused and unreachable, allow
    // both lints as to not have `#[cfg]`s
    //
    // cf. https://github.com/rust-lang/rust/pull/116033#issuecomment-1760085575
    unused_imports,
    unreachable_pub
)]
#[stable(feature = "simd_arch", since = "1.27.0")]
pub use crate::core_arch::arch::*;

/// 内联汇编（直接写在 Rust 代码里的汇编代码）。
///
/// 使用指南请看 [Rust By Example]（通过例子学 Rust 的教程），关于语法和可用选项的
/// 详细信息请看 [参考手册][reference]。
///
/// [Rust By Example]: https://doc.rust-lang.org/nightly/rust-by-example/unsafe/asm.html
/// [reference]: https://doc.rust-lang.org/nightly/reference/inline-assembly.html
#[stable(feature = "asm", since = "1.59.0")]
#[rustc_builtin_macro]
pub macro asm("assembly template", $(operands,)* $(options($(option),*))?) {
    /* compiler built-in */
}

/// 与 `#[naked]` 函数（裸函数：编译器不会自动生成函数开头和收尾的代码）配合使用的内联汇编。
///
/// 使用指南请看 [Rust By Example]（通过例子学 Rust 的教程），关于语法和可用选项的
/// 详细信息请看 [参考手册][reference]。
///
/// [Rust By Example]: https://doc.rust-lang.org/nightly/rust-by-example/unsafe/asm.html
/// [reference]: https://doc.rust-lang.org/nightly/reference/inline-assembly.html
#[stable(feature = "naked_functions", since = "1.88.0")]
#[rustc_builtin_macro]
pub macro naked_asm("assembly template", $(operands,)* $(options($(option),*))?) {
    /* compiler built-in */
}

/// 模块级别的内联汇编（写在模块顶层，而不是写在函数体里面的汇编）。
///
/// 使用指南请看 [Rust By Example]（通过例子学 Rust 的教程），关于语法和可用选项的
/// 详细信息请看 [参考手册][reference]。
///
/// [Rust By Example]: https://doc.rust-lang.org/nightly/rust-by-example/unsafe/asm.html
/// [reference]: https://doc.rust-lang.org/nightly/reference/inline-assembly.html
#[stable(feature = "global_asm", since = "1.59.0")]
#[rustc_builtin_macro]
pub macro global_asm("assembly template", $(operands,)* $(options($(option),*))?) {
    /* compiler built-in */
}

/// 如果可能，它会编译成目标平台专用的软件断点指令（让程序暂停、好让调试器接手的指令），
/// 做不到的话，就退而求其次，改用别的陷入（trap，让 CPU 停下来交给操作系统处理）指令，或者直接中止程序。
///
/// 这通常会让程序中止。它可能产生核心转储（core dump，把程序当时的内存内容保存到文件里），
/// 并且/或者让系统记录调试信息。根据所用的调试器或其他工具的不同，
/// 还可能有其他跟目标平台有关的额外能力；特别是，调试器也许能够从这里恢复执行。
///
/// 如果可能，它会生成一段指令序列，让调试器可以从断点*之后*恢复执行，
/// 而不是从断点*处*恢复；不过，具体的行为取决于
/// 目标平台和调试器，并且没有保证。
///
/// 如果目标平台没有任何一种调试断点指令，它可能改成编译成一条陷入指令
/// （例如未定义的指令），或者编译成某种其他形式的、
/// 目标平台专用的中止方式，这种方式不一定能方便地恢复执行。
///
/// 精确的行为没有保证，它取决于 CPU 架构（处理器的种类）和操作系统。
/// 并不是所有的 CPU 架构都保证：在没有调试器的情况下，断点指令也会中断
/// 程序的执行；也不是所有的操作系统和运行环境都保证这样的
/// 中断会中止当前进程。在那些允许应用程序改写这种中断的行为的操作系统上
/// （例如通过 SIGTRAP 信号处理函数，也就是系统发来 SIGTRAP 信号时会调用的函数），应用程序*应该*确保仍然中止进程。
/// 然而，不能完全掌控这种应用程序状态的代码（例如信号处理函数），
/// 并不总能为了健全性（内存安全）而依赖这一点。
/// 如果你确实依赖这一点，也就是说，你的代码的健全性要求应用程序不能从你的
/// 断点处继续执行，请为你的用户把这一点写进文档。
///
/// 只有在下面这些目标平台上，具体会生成哪条指令才是有保证的：
/// - 在 x86 目标平台上，这会生成 `int3` 指令。
/// - 在 aarch64 目标平台上，这会生成 `brk #0xf000` 指令。
// When adding more items above, also add cases to the test in `tests/assembly-llvm/intrinsics.rs`.
// When stabilizing this, update the comment on `core::intrinsics::breakpoint`.
// NOTE: there is an alternative in `process::resumable_breakpoint`. We may or may not
// actually want to stabilize both of them.
#[unstable(feature = "breakpoint", issue = "133724")]
#[inline(always)]
pub fn breakpoint() {
    core::intrinsics::breakpoint();
}

/// `core::arch::return_address!()` 宏会返回一个指针，它的地址对应当前函数的调用者，也就是调用了“使用了 `return_address!()` 宏的那个函数”的一方。
/// 这个指针没有来源信息（provenance，指针自带的“它来自哪块内存”的信息），就像它是用 `core::ptr::without_provenance` 创建的一样。它不能用来读取内存，除非读的是 ZST（大小为零的类型）。
///
/// 这个宏返回的值在很大程度上取决于 CPU 架构和编译器（包括所设置的任何选项）。
/// 特别是，它允许是错的（尤其是涉及内联的时候；内联指把函数体直接展开到调用处），甚至可能装着一个毫无意义的值。
/// 绝不能把这个宏的结果用于保证健全性或正确性，它只能用于调试。
///
/// 作为一种尽力而为的做法，如果无法确定一个有用的值（例如，由于当前代码生成存在限制），
/// 这个宏会试着返回空指针（地址为零的指针），而不是返回一个毫无意义的值（不过，这一点在正确性上也不能依赖）。
///
/// 正式地说，这个函数返回的是一个地址不确定（每次可能不同）、并且没有来源信息的指针。
///
/// 它等同于 gcc 的内在函数（intrinsic，由编译器直接实现的函数）`__builtin_return_address(0)`（这个intrinsic的其他形式不受支持）。
/// 因为编译器总是能完成这个操作，不会崩溃，也不会导致未定义行为（Rust 不规定会发生什么），所以调用这个宏是一种安全操作。
///
/// ## <a id="example"></a>示例
/// ```
/// #![feature(return_address)]
///
/// # fn run_test() {
/// let addr = core::arch::return_address!();
/// println!("Caller is {addr:p}");
/// # }
/// # #[cfg(not(miri))] // FIXME: Figure out how to make miri work before stabilizing this macro
/// # run_test()
/// ```
#[unstable(feature = "return_address", issue = "154966")]
#[allow_internal_unstable(core_intrinsics)]
pub macro return_address() {{ core::intrinsics::return_address() }}
