//! 不稳定的模块，里面是尚未稳定的合约（contract）语言项（lang item，编译器内部认识的特殊项）和属性宏。

pub use crate::macros::builtin::{contracts_ensures as ensures, contracts_requires as requires};

/// 这是一个恒等函数（传进去什么，就原样返回什么），在把 `#[ensures]` 属性脱糖（把简写展开成基本写法）时用到。
///
/// 这是一个现成的变通办法，让用户在 ensures
/// 属性里省略返回值的类型。
///
/// 理想情况下，应该由 rustc（Rust 编译器）自己生成这个类型标注。
/// 但现有的降级（lowering，把代码翻译成更底层的形式）逻辑让人很难加上显式的类型标注，
/// 而加一个函数调用则相当简单。
#[unstable(feature = "contracts_internals", issue = "128044" /* compiler-team#759 */)]
// Similar to `contract_check_requires`, we need to use the user-facing
// `contracts` feature rather than the perma-unstable `contracts_internals`.
// Const-checking doesn't honor allow_internal_unstable logic used by contract expansion.
#[rustc_const_unstable(feature = "contracts", issue = "128044")]
#[lang = "contract_build_check_ensures"]
pub const fn build_check_ensures<Ret, C>(cond: C) -> C
where
    C: Fn(&Ret) -> bool + Copy + 'static,
{
    cond
}
