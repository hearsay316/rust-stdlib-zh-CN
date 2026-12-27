//! 编译器的内在函数（intrinsic，由编译器直接实现的函数）。
//!
//! 这个模块里的函数是 `core` 的实现细节，
//! 不应该在标准库之外使用。一般来说，我们是通过
//! 稳定的包装函数来提供对这些intrinsic的访问的。请改用这些包装函数。
//!
//! 下面这些 import（导入语句）让 Rust 代码能用到intrinsic。它们真正的实现放在编译器里。
//! 其中一些intrinsic会在 <https://github.com/rust-lang/rust/blob/HEAD/compiler/rustc_mir_transform/src/lower_intrinsics.rs> 里被下降（lower，改写成更底层的代码）成 MIR。
//! 其余的intrinsic，针对 LLVM 后端（也就是代码生成后端，即编译器里负责生成机器码的部分）的实现位于 <https://github.com/rust-lang/rust/blob/HEAD/compiler/rustc_codegen_ssa/src/mir/intrinsic.rs>
//! 和 <https://github.com/rust-lang/rust/blob/HEAD/compiler/rustc_codegen_llvm/src/intrinsic.rs>，
//! 针对常量求值（在编译期间算出常量的值）的实现则位于 <https://github.com/rust-lang/rust/blob/HEAD/compiler/rustc_const_eval/src/interpret/intrinsics.rs>。
//!
//! intrinsic不需要函数体。不过，它也可以选择带一个函数体，我们把它叫做
//! “后备函数体”（fallback body）。没有为某个intrinsic提供专门实现的代码生成后端
//! 会使用它，这样就更容易为特定操作添加新的intrinsic，
//! 因为不必在每个代码生成后端里都实现一遍。显然，后备函数体必须
//! 是对该intrinsic的文档规范的一种正确实现。在某些情况下，
//! 后备函数体会与规范*等价*。注意，这是一个很强的要求：
//! 如果规范说“输入 `x` 为偶数时是 UB（未定义行为）”，那么一个正确的实现可以完全不管这一点，
//! 在这种情况下想怎么做都行；而一个*等价*的实现则必须真的去检查这个
//! 条件，并在那种情况下触发 UB（例如使用 `hint::assert_unchecked()`）。类似地，如果
//! 规范说“返回 `x` 或 `y`，返回哪个是不确定的”，那么一个*等价*的实现
//! 就必须真的做一次不确定的选择，并返回其中任意一个值（例如调用另一个
//! 具有同样不确定性的语言操作）。带有这种后备函数体、而且后备函数体
//! 与规范等价的intrinsic，可以标上 `#[miri::intrinsic_fallback_is_spec]`；这样，它的后备
//! 函数体也会被 Miri 用来检查未定义行为（UB）。拿不准的时候，不要用这个属性，或者
//! 去问问 Miri 的维护者该怎么办。
//!
//! 一般来说，intrinsic算是对语言的扩展。因此，每当有新的intrinsic要暴露给
//! 稳定代码，都应该让 t-lang（Rust 语言团队）参与进来。不过，如果一个intrinsic被标上了
//! `#[miri::intrinsic_fallback_is_spec]`，并且带有一个只使用稳定特性的后备函数体（或者，虽然本可以写出
//! 这样的后备函数体，只是因为某些原因，实际的后备函数体
//! 并不一样），而且它也没有做出超出程序可观察
//! 行为（比如引导优化器往某个特定方向优化）的其他承诺，那么这个intrinsic可以
//! 在没有 t-lang 参与的情况下使用。
//!
//! # <a id="const-intrinsics"></a>常量intrinsic
//!
//! 要让一个不稳定的intrinsic可以在编译期使用，请把它的实现从
//! <https://github.com/rust-lang/miri/blob/master/src/intrinsics> 复制到
//! <https://github.com/rust-lang/rust/blob/HEAD/compiler/rustc_const_eval/src/interpret/intrinsics.rs>，
//! 并把下面这个intrinsic的声明改成 `const fn`。做这件事时应当与
//! wg-const-eval（常量求值工作组）协调进行。
//!
//! 如果一个intrinsic要在带 `rustc_const_stable` 属性的 `const fn` 里使用，
//! 就需要给它加上 `#[rustc_intrinsic_const_stable_indirect]`。这样的改动
//! 需要 T-lang 批准，因为它可能把某个特性固定写进语言里，而这个特性是
//! 没有编译器支持就无法在用户代码里照样实现的。上面说的例外同样适用于
//! 标有 `#[miri::intrinsic_fallback_is_spec]` 的intrinsic。
//!
//! # <a id="volatiles"></a>volatile intrinsic
//!
//! volatile intrinsic提供的是打算用来操作 I/O
//! 内存的操作，编译器保证不会把它们
//! 和其他 volatile intrinsic的操作相互调换顺序。参见 [`read_volatile`][ptr::read_volatile]
//! 和 [`write_volatile`][ptr::write_volatile]。
//!
//! # <a id="atomics"></a>原子操作
//!
//! 原子intrinsic提供针对机器字（计算机一次能处理的整数）的
//! 常见原子操作，并支持多种内存顺序（memory ordering）。详情请看
//! [原子类型][atomic] 的文档。
//!
//! # <a id="unwinding"></a>栈展开
//!
//! 一般来说，Rust 的intrinsic可能会发生栈展开。如果某个intrinsic永远不会栈展开，就给它加上
//! `#[rustc_nounwind]` 属性，这样编译器就能利用这一点。
//!
//! 不过，就算是可能栈展开的intrinsic，rustc 也假定 Rust 的intrinsic永远不会
//! 发起外来的（非 Rust 的）栈展开，因此在 panic=abort 的情况下，我们总可以假定这些
//! intrinsic不会栈展开。

#![unstable(
    feature = "core_intrinsics",
    reason = "intrinsics are unlikely to ever be stabilized, instead \
                      they should be used through stabilized interfaces \
                      in the rest of the standard library",
    issue = "none"
)]

use crate::ffi::{VaArgSafe, VaList};
use crate::marker::{ConstParamTy, DiscriminantKind, PointeeSized, Tuple};
use crate::num::imp::libm;
use crate::{mem, ptr};

mod bounds;
pub mod fallback;
pub mod gpu;
mod macros;
pub mod mir;
pub mod reflection;
pub mod simd;

use macros::intrinsic_dispatch_on_type;

// These imports are used for simplifying intra-doc links
#[allow(unused_imports)]
#[cfg(all(target_has_atomic = "8", target_has_atomic = "32", target_has_atomic = "ptr"))]
use crate::sync::atomic::{
    self, AtomicBool, AtomicI32, AtomicIsize, AtomicPtr, AtomicU32, Ordering,
};

/// 一种用做intrinsic原子顺序参数的类型。它被单独做成一种类型，和
/// `atomic::Ordering` 分开，这样我们就能让它成为 `ConstParamTy`，并且可以固定这里使用的值，而不会有
/// 把这些泄露到稳定代码里的风险。
#[derive(Debug, ConstParamTy, PartialEq, Eq)]
pub enum AtomicOrdering {
    // These values must match the compiler's `AtomicOrdering` defined in
    // `rustc_middle/src/ty/consts/int.rs`!
    /// [`Ordering::Relaxed`][`crate::sync::atomic::Ordering::Relaxed`]
    Relaxed = 0,
    /// [`Ordering::Release`][`crate::sync::atomic::Ordering::Release`]
    Release = 1,
    /// [`Ordering::Acquire`][`crate::sync::atomic::Ordering::Acquire`]
    Acquire = 2,
    /// [`Ordering::AcqRel`][`crate::sync::atomic::Ordering::AcqRel`]
    AcqRel = 3,
    /// [`Ordering::SeqCst`][`crate::sync::atomic::Ordering::SeqCst`]
    SeqCst = 4,
}

// N.B., these intrinsics take raw pointers because they mutate aliased
// memory, which is not valid for either `&` or `&mut`.

/// 如果当前值与 `old` 值相同，就存入一个新值，
/// 返回的 `T` 是之前的值，返回的 `bool` 则表示
/// 这次交换是否成功。
/// `T` 必须是整数类型或指针类型。
///
/// # <a id="safety"></a>安全要求
///
/// * 如果 `T` 是整数类型，这就等同于先调用 [`Atomic<T>::from_ptr`]，再调用 [`Atomic<T>::compare_exchange`]。
///   安全方面的要求请看 [`Atomic<T>::from_ptr`] 的文档。
///
/// * 如果 `T` 是指针类型，这就等同于先调用 [`AtomicPtr<P>::from_ptr`]，再调用 [`AtomicPtr<P>::compare_exchange`]，
///   其中 `P` 是这个指针所指向的类型。
///   安全方面的要求请看 [`AtomicPtr<P>::from_ptr`] 的文档。
///
/// 这个intrinsic的稳定版本，可以通过
/// [`atomic`] 类型的 `compare_exchange` 方法来使用。
/// 例如 [`AtomicBool::compare_exchange`]。
///
/// [`Atomic<T>::from_ptr`]: AtomicI32::from_ptr
/// [`Atomic<T>::compare_exchange`]: AtomicI32::compare_exchange
/// [`AtomicPtr<P>::from_ptr`]: AtomicPtr::from_ptr
/// [`AtomicPtr<P>::compare_exchange`]: AtomicPtr::compare_exchange
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_cxchg<
    T: Copy,
    const ORD_SUCC: AtomicOrdering,
    const ORD_FAIL: AtomicOrdering,
>(
    dst: *mut T,
    old: T,
    src: T,
) -> (T, bool);

/// 如果当前值与 `old` 值相同，就存入新值；
/// 返回的 `T` 是之前的值，而返回的 `bool` 表示
/// 交换是否成功。
/// `T` 必须是整数类型或指针类型。比较有可能假性失败（spurious failure，也就是值其实相等，却报告不相等）。
///
/// # <a id="safety"></a>安全要求
///
/// * 如果 `T` 是整数类型，这就等价于先调用 [`Atomic<T>::from_ptr`]，再调用 [`Atomic<T>::compare_exchange_weak`]。
///   安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// * 如果 `T` 是指针类型，这就等价于先调用 [`AtomicPtr<P>::from_ptr`]，再调用 [`AtomicPtr<P>::compare_exchange_weak`]，
///   其中 `P` 是这个指针所指向的对象的类型。
///   安全要求请参阅 [`AtomicPtr<P>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 类型上的 `compare_exchange_weak` 方法使用。
/// 例如 [`AtomicBool::compare_exchange_weak`]。
///
/// [`Atomic<T>::from_ptr`]: AtomicI32::from_ptr
/// [`Atomic<T>::compare_exchange_weak`]: AtomicI32::compare_exchange_weak
/// [`AtomicPtr<P>::from_ptr`]: AtomicPtr::from_ptr
/// [`AtomicPtr<P>::compare_exchange_weak`]: AtomicPtr::compare_exchange_weak
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_cxchgweak<
    T: Copy,
    const ORD_SUCC: AtomicOrdering,
    const ORD_FAIL: AtomicOrdering,
>(
    _dst: *mut T,
    _old: T,
    _src: T,
) -> (T, bool);

/// 读取指针所指位置的当前值。
/// `T` 必须是整数类型或指针类型。
///
/// # <a id="safety"></a>安全要求
///
/// * 如果 `VOLATILE` 为 `true`，这就等价于 [`Atomic<T>::load_volatile`]。
///   安全要求请参阅那个方法的文档。
///
/// * 如果 `VOLATILE` 为 `false`，这就等价于先调用 [`Atomic<T>::from_ptr`]，
///   再调用 [`Atomic<T>::load`]。安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 类型上的 `load` 方法使用。例如 [`AtomicBool::load`]。
///
/// [`Atomic<T>::load_volatile`]: AtomicI32::load_volatile
/// [`Atomic<T>::from_ptr`]: AtomicI32::from_ptr
/// [`Atomic<T>::load`]: AtomicI32::load
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_load<T: Copy, const ORD: AtomicOrdering, const VOLATILE: bool>(
    src: *const T,
) -> T;

/// 把值存到指定的内存位置。
/// `T` 必须是整数类型或指针类型。
///
/// # <a id="safety"></a>安全要求
///
/// * 如果 `VOLATILE` 为 `true`，这就等价于 [`Atomic<T>::store_volatile`]。
///   安全要求请参阅那个方法的文档。
///
/// * 如果 `VOLATILE` 为 `false`，这就等价于先调用 [`Atomic<T>::from_ptr`]，
///   再调用 [`Atomic<T>::store`]。安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 类型上的 `store` 方法使用。例如 [`AtomicBool::store`]。
///
/// [`Atomic<T>::store_volatile`]: AtomicI32::store_volatile
/// [`Atomic<T>::from_ptr`]: AtomicI32::from_ptr
/// [`Atomic<T>::store`]: AtomicI32::store
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_store<T: Copy, const ORD: AtomicOrdering, const VOLATILE: bool>(
    dst: *mut T,
    val: T,
);

/// 把值存到指定的内存位置，并返回原来的值。
/// `T` 必须是整数类型或指针类型。
///
/// # <a id="safety"></a>安全要求
///
/// * 如果 `T` 是整数类型，这就等价于先调用 [`Atomic<T>::from_ptr`]，再调用 [`Atomic<T>::swap`]。
///   安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// * 如果 `T` 是指针类型，这就等价于先调用 [`AtomicPtr<P>::from_ptr`]，再调用 [`AtomicPtr<P>::swap`]，
///   其中 `P` 是这个指针所指向的对象的类型。
///   安全要求请参阅 [`AtomicPtr<P>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 类型上的 `swap` 方法使用。例如 [`AtomicBool::swap`]。
///
/// [`Atomic<T>::from_ptr`]: AtomicI32::from_ptr
/// [`Atomic<T>::swap`]: AtomicI32::swap
/// [`AtomicPtr<P>::from_ptr`]: AtomicPtr::from_ptr
/// [`AtomicPtr<P>::swap`]: AtomicPtr::swap
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_xchg<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T;

/// 给当前值加上一个值，并返回加之前的值。
/// `T` 必须是整数类型或指针类型。
/// `U` 必须和 `T` 相同（如果它是整数类型）；如果 `T` 是指针类型，就必须是 `usize`。
///
/// # <a id="safety"></a>安全要求
///
/// * 如果 `T` 是整数类型，这就等价于先调用 [`Atomic<T>::from_ptr`]，再调用 [`Atomic<T>::fetch_add`]。
///   安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// * 如果 `T` 是指针类型，这就等价于先调用 [`AtomicPtr<P>::from_ptr`]，再调用 [`AtomicPtr<P>::fetch_byte_add`]，
///   其中 `P` 是这个指针所指向的对象的类型。
///   安全要求请参阅 [`AtomicPtr<P>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 类型上的 `fetch_add` 方法使用。例如 [`AtomicIsize::fetch_add`]。
///
/// [`Atomic<T>::from_ptr`]: AtomicI32::from_ptr
/// [`Atomic<T>::fetch_add`]: AtomicI32::fetch_add
/// [`AtomicPtr<P>::from_ptr`]: AtomicPtr::from_ptr
/// [`AtomicPtr<P>::fetch_byte_add`]: AtomicPtr::fetch_byte_add
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_xadd<T: Copy, U: Copy, const ORD: AtomicOrdering>(
    dst: *mut T,
    src: U,
) -> T;

/// 从当前值里减去一个值，并返回减之前的值。
/// `T` 必须是整数类型或指针类型。
/// `U` 必须和 `T` 相同（如果它是整数类型）；如果 `T` 是指针类型，就必须是 `usize`。
///
/// # <a id="safety"></a>安全要求
///
/// * 如果 `T` 是整数类型，这就等价于先调用 [`Atomic<T>::from_ptr`]，再调用 [`Atomic<T>::fetch_sub`]。
///   安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// * 如果 `T` 是指针类型，这就等价于先调用 [`AtomicPtr<P>::from_ptr`]，再调用 [`AtomicPtr<P>::fetch_byte_sub`]，
///   其中 `P` 是这个指针所指向的对象的类型。
///   安全要求请参阅 [`AtomicPtr<P>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 类型上的 `fetch_sub` 方法使用。例如 [`AtomicIsize::fetch_sub`]。
///
/// [`Atomic<T>::from_ptr`]: AtomicI32::from_ptr
/// [`Atomic<T>::fetch_sub`]: AtomicI32::fetch_sub
/// [`AtomicPtr<P>::from_ptr`]: AtomicPtr::from_ptr
/// [`AtomicPtr<P>::fetch_byte_sub`]: AtomicPtr::fetch_byte_sub
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_xsub<T: Copy, U: Copy, const ORD: AtomicOrdering>(
    dst: *mut T,
    src: U,
) -> T;

/// 把当前值和给定的值做按位与（AND，每个二进制位分别做“与”运算），并返回之前的值。
/// `T` 必须是整数类型或指针类型。
/// `U` 必须和 `T` 相同（如果它是整数类型）；如果 `T` 是指针类型，就必须是 `usize`。
///
/// # <a id="safety"></a>安全要求
///
/// * 如果 `T` 是整数类型，这就等价于先调用 [`Atomic<T>::from_ptr`]，再调用 [`Atomic<T>::fetch_and`]。
///   安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// * 如果 `T` 是指针类型，这就等价于先调用 [`AtomicPtr<P>::from_ptr`]，再调用 [`AtomicPtr<P>::fetch_and`]，
///   其中 `P` 是这个指针所指向的对象的类型。
///   安全要求请参阅 [`AtomicPtr<P>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 类型上的 `fetch_and` 方法使用。例如 [`AtomicBool::fetch_and`]。
///
/// [`Atomic<T>::from_ptr`]: AtomicI32::from_ptr
/// [`Atomic<T>::fetch_and`]: AtomicI32::fetch_and
/// [`AtomicPtr<P>::from_ptr`]: AtomicPtr::from_ptr
/// [`AtomicPtr<P>::fetch_and`]: AtomicPtr::fetch_and
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_and<T: Copy, U: Copy, const ORD: AtomicOrdering>(
    dst: *mut T,
    src: U,
) -> T;

/// 把当前值和给定的值做按位与非（NAND，先做按位与，再把每一位取反），并返回之前的值。
/// `T` 必须是整数类型或指针类型。
/// `U` 必须和 `T` 相同（如果它是整数类型）；如果 `T` 是指针类型，就必须是 `usize`。
///
/// # <a id="safety"></a>安全要求
///
/// 这就等价于先调用 [`Atomic<T>::from_ptr`]，再调用 [`Atomic<T>::fetch_nand`]。
/// 安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 类型上的 `fetch_nand` 方法使用。例如 [`AtomicBool::fetch_nand`]。
///
/// [`Atomic<T>::from_ptr`]: AtomicI32::from_ptr
/// [`Atomic<T>::fetch_nand`]: AtomicI32::fetch_nand
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_nand<T: Copy, U: Copy, const ORD: AtomicOrdering>(
    dst: *mut T,
    src: U,
) -> T;

/// 把当前值和给定的值做按位或（OR，每个二进制位分别做“或”运算），并返回之前的值。
/// `T` 必须是整数类型或指针类型。
/// `U` 必须和 `T` 相同（如果它是整数类型）；如果 `T` 是指针类型，就必须是 `usize`。
///
/// # <a id="safety"></a>安全要求
///
/// * 如果 `T` 是整数类型，这就等价于先调用 [`Atomic<T>::from_ptr`]，再调用 [`Atomic<T>::fetch_or`]。
///   安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// * 如果 `T` 是指针类型，这就等价于先调用 [`AtomicPtr<P>::from_ptr`]，再调用 [`AtomicPtr<P>::fetch_or`]，
///   其中 `P` 是这个指针所指向的对象的类型。
///   安全要求请参阅 [`AtomicPtr<P>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 类型上的 `fetch_or` 方法使用。例如 [`AtomicBool::fetch_or`]。
///
/// [`Atomic<T>::from_ptr`]: AtomicI32::from_ptr
/// [`Atomic<T>::fetch_or`]: AtomicI32::fetch_or
/// [`AtomicPtr<P>::from_ptr`]: AtomicPtr::from_ptr
/// [`AtomicPtr<P>::fetch_or`]: AtomicPtr::fetch_or
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_or<T: Copy, U: Copy, const ORD: AtomicOrdering>(
    dst: *mut T,
    src: U,
) -> T;

/// 把当前值和给定的值做按位异或（XOR，每个二进制位分别比较，两位不同才得 1），并返回之前的值。
/// `T` 必须是整数类型或指针类型。
/// `U` 必须和 `T` 相同（如果它是整数类型）；如果 `T` 是指针类型，就必须是 `usize`。
///
/// # <a id="safety"></a>安全要求
///
/// * 如果 `T` 是整数类型，这就等价于先调用 [`Atomic<T>::from_ptr`]，再调用 [`Atomic<T>::fetch_xor`]。
///   安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// * 如果 `T` 是指针类型，这就等价于先调用 [`AtomicPtr<P>::from_ptr`]，再调用 [`AtomicPtr<P>::fetch_xor`]，
///   其中 `P` 是这个指针所指向的对象的类型。
///   安全要求请参阅 [`AtomicPtr<P>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 类型上的 `fetch_xor` 方法使用。例如 [`AtomicBool::fetch_xor`]。
///
/// [`Atomic<T>::from_ptr`]: AtomicI32::from_ptr
/// [`Atomic<T>::fetch_xor`]: AtomicI32::fetch_xor
/// [`AtomicPtr<P>::from_ptr`]: AtomicPtr::from_ptr
/// [`AtomicPtr<P>::fetch_xor`]: AtomicPtr::fetch_xor
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_xor<T: Copy, U: Copy, const ORD: AtomicOrdering>(
    dst: *mut T,
    src: U,
) -> T;

/// 用有符号数（可以表示负数的整数）的比较方式，取当前值与给定值中较大的那个。
/// `T` 必须是有符号整数类型。
///
/// # <a id="safety"></a>安全要求
///
/// 这就等价于先调用 [`Atomic<T>::from_ptr`]，再调用 [`Atomic<T>::fetch_max`]。
/// 安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 有符号整数类型上的 `fetch_max` 方法使用。例如 [`AtomicI32::fetch_max`]。
///
/// [`Atomic<T>::from_ptr`]: AtomicI32::from_ptr
/// [`Atomic<T>::fetch_max`]: AtomicI32::fetch_max
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_max<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T;

/// 用有符号数（可以表示负数的整数）的比较方式，取当前值与给定值中较小的那个。
/// `T` 必须是有符号整数类型。
///
/// # <a id="safety"></a>安全要求
///
/// 这就等价于先调用 [`Atomic<T>::from_ptr`]，再调用 [`Atomic<T>::fetch_min`]。
/// 安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 有符号整数类型上的 `fetch_min` 方法使用。例如 [`AtomicI32::fetch_min`]。
///
/// [`Atomic<T>::from_ptr`]: AtomicI32::from_ptr
/// [`Atomic<T>::fetch_min`]: AtomicI32::fetch_min
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_min<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T;

/// 用无符号数（不表示负数的整数）的比较方式，取当前值与给定值中较小的那个。
/// `T` 必须是无符号整数类型。
///
/// # <a id="safety"></a>安全要求
///
/// 这就等价于先调用 [`Atomic<T>::from_ptr`]，再调用 [`Atomic<T>::fetch_min`]。
/// 安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 无符号整数类型上的 `fetch_min` 方法使用。例如 [`AtomicU32::fetch_min`]。
///
/// [`Atomic<T>::from_ptr`]: AtomicU32::from_ptr
/// [`Atomic<T>::fetch_min`]: AtomicU32::fetch_min
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_umin<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T;

/// 用无符号数（不表示负数的整数）的比较方式，取当前值与给定值中较大的那个。
/// `T` 必须是无符号整数类型。
///
/// # <a id="safety"></a>安全要求
///
/// 这就等价于先调用 [`Atomic<T>::from_ptr`]，再调用 [`Atomic<T>::fetch_max`]。
/// 安全要求请参阅 [`Atomic<T>::from_ptr`] 的文档。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本，可以通过
/// [`atomic`] 无符号整数类型上的 `fetch_max` 方法使用。例如 [`AtomicU32::fetch_max`]。
///
/// [`Atomic<T>::from_ptr`]: AtomicU32::from_ptr
/// [`Atomic<T>::fetch_max`]: AtomicU32::fetch_max
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_umax<T: Copy, const ORD: AtomicOrdering>(dst: *mut T, src: T) -> T;

/// 一个原子栅栏（fence，用来约束内存读写的先后顺序）。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本是
/// [`atomic::fence`]。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_fence<const ORD: AtomicOrdering>();

/// 一个用于单个线程内部同步的原子栅栏（fence，用来约束内存读写的先后顺序）。
///
/// 这个 intrinsic（编译器内置的函数）的稳定版本是
/// [`atomic::compiler_fence`]。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn atomic_singlethreadfence<const ORD: AtomicOrdering>();

/// `prefetch` 这个 intrinsic（编译器内置的函数）是给代码生成器的一个提示，让它插入一条预取指令（提前把数据搬进缓存），
/// 如果支持，就对给定的地址做预取；否则它就是一个空操作（no-op，什么都不做）。
/// 预取不会影响程序的行为，但可能改变程序的性能
/// 特征。
///
/// `LOCALITY` 参数是一个时间局部性（temporal locality，指这个数据在不久之后还会不会再用到）的说明符，范围从 (0)——没有局部性，
/// 到 (3)——局部性极强，要留在缓存里。
///
/// 这个 intrinsic 的公开版本是 [`core::hint::prefetch_read`]。
#[rustc_intrinsic]
#[rustc_nounwind]
#[miri::intrinsic_fallback_is_spec]
pub const fn prefetch_read_data<T, const LOCALITY: i32>(data: *const T) {
    // This operation is a no-op, unless it is overridden by the backend.
    let _ = data;
}

/// `prefetch` 这个 intrinsic（编译器内置的函数）是给代码生成器的一个提示，让它插入一条预取指令（提前把数据搬进缓存），
/// 如果支持，就对给定的地址做预取；否则它就是一个空操作（no-op，什么都不做）。
/// 预取不会影响程序的行为，但可能改变程序的性能
/// 特征。
///
/// `LOCALITY` 参数是一个时间局部性（temporal locality，指这个数据在不久之后还会不会再用到）的说明符，范围从 (0)——没有局部性，
/// 到 (3)——局部性极强，要留在缓存里。
///
/// 这个 intrinsic 的公开版本是 [`core::hint::prefetch_write`]。
#[rustc_intrinsic]
#[rustc_nounwind]
#[miri::intrinsic_fallback_is_spec]
pub const fn prefetch_write_data<T, const LOCALITY: i32>(data: *const T) {
    // This operation is a no-op, unless it is overridden by the backend.
    let _ = data;
}

/// `prefetch` 这个 intrinsic（编译器内置的函数）是给代码生成器的一个提示，让它插入一条预取指令（提前把数据搬进缓存），
/// 如果支持，就对给定的地址做预取；否则它就是一个空操作（no-op，什么都不做）。
/// 预取不会影响程序的行为，但可能改变程序的性能
/// 特征。
///
/// `LOCALITY` 参数是一个时间局部性（temporal locality，指这个数据在不久之后还会不会再用到）的说明符，范围从 (0)——没有局部性，
/// 到 (3)——局部性极强，要留在缓存里。
///
/// 这个 intrinsic 的公开版本是 [`core::hint::prefetch_read_instruction`]。
#[rustc_intrinsic]
#[rustc_nounwind]
#[miri::intrinsic_fallback_is_spec]
pub const fn prefetch_read_instruction<T, const LOCALITY: i32>(data: *const T) {
    // This operation is a no-op, unless it is overridden by the backend.
    let _ = data;
}

/// `prefetch` 这个 intrinsic（编译器内置的函数）是给代码生成器的一个提示，让它插入一条预取指令（提前把数据搬进缓存），
/// 如果支持，就对给定的地址做预取；否则它就是一个空操作（no-op，什么都不做）。
/// 预取不会影响程序的行为，但可能改变程序的性能
/// 特征。
///
/// `LOCALITY` 参数是一个时间局部性（temporal locality，指这个数据在不久之后还会不会再用到）的说明符，范围从 (0)——没有局部性，
/// 到 (3)——局部性极强，要留在缓存里。
///
/// 这个 intrinsic（编译器内置的函数）没有对应的公开版本。
#[rustc_intrinsic]
#[rustc_nounwind]
#[miri::intrinsic_fallback_is_spec]
pub const fn prefetch_write_instruction<T, const LOCALITY: i32>(data: *const T) {
    // This operation is a no-op, unless it is overridden by the backend.
    let _ = data;
}

/// 执行一个断点陷阱（breakpoint trap，让程序在这里停下来），以便调试器检查程序。
///
/// 这个 intrinsic 的公开版本是 [`core::arch::breakpoint`]。
#[rustc_intrinsic]
#[rustc_nounwind]
pub fn breakpoint();

/// 执行一个断点陷阱（breakpoint trap，让程序在这里停下来），以便调试器检查程序。停下来之后允许继续运行。
///
/// 这个 intrinsic 的公开版本是 [`core::process::resumable_breakpoint`]。
#[rustc_intrinsic]
#[rustc_nounwind]
#[miri::intrinsic_fallback_is_spec]
pub const fn resumable_breakpoint() {}

/// 一个容器，用来存放传给 [`codeview_annotation`] 的字符串参数。
#[unstable(feature = "codeview_annotation", issue = "163964")]
pub trait CodeViewAnnotationArgs {
    /// 传给 `codeview_annotation` 的字符串参数。
    const ARGS: &[&str];
}

/// 生成一条对 [`llvm.codeview.annotation`](https://llvm.org/docs/LangRef.html#llvm-codeview-annotation-intrinsic) 的调用，
/// 这会让 [`CodeViewAnnotationArgs::ARGS`] 被写进
/// PDB 文件，成为一条 `S_ANNOTATION` 记录。
///
/// 只对使用 PDB 调试信息的目标平台和 LLVM 后端有效。
/// 在其他目标平台和后端上则是空操作（no-op，什么都不做）。
#[rustc_intrinsic]
#[rustc_nounwind]
#[miri::intrinsic_fallback_is_spec]
pub fn codeview_annotation<T: CodeViewAnnotationArgs>() {
    // const block to catch any errors in `T::ARGS`
    const {
        let _ignore = T::ARGS;
    }
}

/// 一个“魔法”intrinsic（编译器内置的函数），它的含义来自
/// 附加在函数上的属性。
///
/// 例如，数据流分析（dataflow，编译器用来推断程序运行到各处时变量处于什么状态的分析）会用它来插入一些静态断言，这样
/// `rustc_peek(potentially_uninitialized)` 就真的会去
/// 复查一遍：数据流分析确实算出了，在控制流的那个位置上，它是
/// 未初始化的。
///
/// 这个 intrinsic（编译器内置的函数）不应该在编译器之外使用。
#[rustc_nounwind]
#[rustc_intrinsic]
pub fn rustc_peek<T>(_: T) -> T;

/// 粗暴地中止进程的执行。
///
/// 这个 intrinsic（编译器内置的函数）就是用来直接实现 [`core::process::crash`] 的，在大多数
/// 平台上，它会执行一条非法指令。在 Unix 上，进程很可能会带着
/// `SIGABRT`、`SIGILL`、`SIGTRAP`、`SIGSEGV` 或 `SIGBUS` 这样的信号（signal，操作系统用来通知进程的机制）终止。具体的行为既没有
/// 保证，也不稳定。
///
/// 如果可以，请优先使用 [`std::process::abort`](../../std/process/fn.abort.html)，
/// 因为它的行为对用户更友好，也更稳定。
///
/// 注意，和大多数 intrinsic 不同，调用它是安全的，不需要 `unsafe` 块。
/// 因此，它的实现不能要求用户遵守任何安全不变量（safety invariant，必须始终保持成立的规则）。
///
/// 这个 intrinsic 的稳定版本是 [`core::process::crash`]。
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn abort_immediate() -> !;

/// 告诉优化器（optimizer，编译器里负责让代码跑得更快的部分），代码中的这个位置不可能被执行到，
/// 这样就能做更多的优化。
///
/// 注意，这和 `unreachable!()` 宏有很大的不同：与这个
/// 宏不同的是：那个宏被执行到时会引发 panic（程序报错并中断）；而要是执行到标有本函数的代码，
/// 那就是 *未定义行为（Rust 不规定会发生什么）*。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）的稳定版本是 [`core::hint::unreachable_unchecked`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn unreachable() -> !;

/// 告诉优化器（编译器里负责让代码跑得更快的部分）：某个条件永远为真。
/// 如果这个条件其实为假，就是未定义行为（Rust 不规定会发生什么）。
///
/// 这个intrinsic不会生成任何代码，但优化器会设法在各轮优化之间
/// 保留它（以及它的条件），而这可能会干扰
/// 周围代码的优化、降低性能。所以，如果优化器自己就能
/// 发现这个不变量（始终成立的条件），或者它并不能带来什么明显的优化，
/// 就不应该使用它。
///
/// 这个intrinsic的稳定版本是 [`core::hint::assert_unchecked`]。
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn assume(b: bool) {
    if !b {
        // SAFETY: the caller must guarantee the argument is never `false`
        unsafe { unreachable() }
    }
}

/// 提示编译器：当前这条代码路径是冷路径（很少会被执行到）。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 这个intrinsic的稳定版本是 [`core::hint::cold_path`]。
#[rustc_intrinsic]
#[rustc_nounwind]
#[miri::intrinsic_fallback_is_spec]
#[cold]
pub const fn cold_path() {}

/// 提示编译器：分支条件（决定走哪条路径的条件）很可能为真。
/// 返回传给它的那个值。
///
/// 除了用在 `if` 语句里，其他用法多半不会有效果。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 与这个intrinsic对应的公开接口是 [`core::hint::likely`]。
#[rustc_nounwind]
#[inline(always)]
pub const fn likely(b: bool) -> bool {
    if b {
        true
    } else {
        cold_path();
        false
    }
}

/// 提示编译器：分支条件（决定走哪条路径的条件）很可能为假。
/// 返回传给它的那个值。
///
/// 除了用在 `if` 语句里，其他用法多半不会有效果。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 与这个intrinsic对应的公开接口是 [`core::hint::unlikely`]。
#[rustc_nounwind]
#[inline(always)]
pub const fn unlikely(b: bool) -> bool {
    if b {
        cold_path();
        true
    } else {
        false
    }
}

/// 根据条件 `b` 返回 `true_val` 或 `false_val`，并附带给编译器一个
/// 提示：CPU 的分支预测器（CPU 里提前猜测分支走向的部分）不太可能准确
/// 预测这个条件（例如二分查找的情形）。
///
/// 除此之外，它在功能上等同于 `if b { true_val } else { false_val }`。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 这个intrinsic的公开形式是 [`core::hint::select_unpredictable`]。
/// 不过，和公开形式不同的是，这个intrinsic不会丢弃（drop，运行它的清理代码）那个没被
/// 选中的值。
#[rustc_const_unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_intrinsic]
#[rustc_nounwind]
#[miri::intrinsic_fallback_is_spec]
#[inline]
pub const fn select_unpredictable<T>(b: bool, true_val: T, false_val: T) -> T {
    if b {
        forget(false_val);
        true_val
    } else {
        forget(true_val);
        false_val
    }
}

/// 一道守卫（guard，用来挡住危险情况），保护的是那些一旦 `T` 是无值类型（uninhabited，不可能存在任何值）就绝不能执行的 unsafe 函数：
/// 它会在编译期就定下来是引发 panic（程序报错并中断）还是什么都不做。它并不 *保证* 一定会引发 panic，
/// 所以只有当断言失败就意味着后面的代码会出现语言层面的未定义行为（UB）时，才应该调用它。
///
/// 这个intrinsic没有对应的稳定版本。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn assert_inhabited<T>();

/// 一道守卫（guard，用来挡住危险情况），保护的是那些一旦 `T` 不允许零初始化（把所有字节都设为 0）就绝不能
/// 执行的 unsafe 函数：它会在编译期就定下来是引发 panic（程序报错并中断）还是什么都不做。它并不 *保证*
/// 一定会引发 panic，所以只有当断言失败就意味着后面的代码会出现语言层面的未定义行为（UB）时，
/// 才应该调用它。
///
/// 这个intrinsic没有对应的稳定版本。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn assert_zero_valid<T>();

/// 一道守卫（guard，用来挡住危险情况），保护的是 `std::mem::uninitialized`。它会在编译期就定下来是引发 panic（程序报错并中断）还是什么都不做。它
/// 并不 *保证* 一定会引发 panic，所以只有当断言失败就意味着
/// 后面的代码会出现语言层面的未定义行为（UB）时，才应该调用它。
///
/// 这个intrinsic没有对应的稳定版本。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn assert_mem_uninitialized_valid<T>();

/// 得到一个指向静态 `Location` 的引用，它表示这个函数是在哪里被调用的。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 请考虑改用 [`core::panic::Location::caller`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn caller_location() -> &'static crate::panic::Location<'static>;

/// 把一个值移出作用域，但不运行 drop 胶水（drop glue，销毁值时自动生成的清理代码）。
///
/// 它只是为了 [`core::mem::forget_unsized`] 而存在；普通的 `forget` 用的是
/// `ManuallyDrop`。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn forget<T: ?Sized>(_: T);

/// 把一种类型的值所占的比特位，重新解释成另一种类型。
///
/// 两种类型的大小必须相同。如果不能保证这一点，编译就会失败。
///
/// 从语义上讲，`transmute` 相当于把一种类型按比特位移动成
/// 另一种类型。它把比特位从源值复制到
/// 目标值里，然后把原来的值忘掉（forget，不运行清理代码）。注意，源和目标
/// 都是按值传递的，这意味着如果 `Src` 或 `Dst` 含有填充（padding，仅为对齐而留的字节），这些填充
/// 并 *不* 保证能被 `transmute` 原样保留下来。
///
/// 参数和结果都必须在各自的类型下是[有效](../../nomicon/what-unsafe-does.html)的。
/// 违反这个条件会导致[未定义行为][ub]。编译器生成代码时的
/// *前提是假设你——程序员——保证永远
/// 不会出现未定义行为*。因此，你有责任保证传给
/// `transmute` 的每个值在 `Src` 和 `Dst` 两种类型下都是有效的。没能维持这个条件
/// 可能导致出乎意料、不稳定的编译结果。这让 `transmute` 变得 **极其
/// 不安全**。`transmute` 应该是万不得已时的最后手段。
///
/// 因为 `transmute` 是按值传递的操作，所以 *被转换的值本身*
/// 的对齐不用操心。和其他任何函数一样，编译器已经确保
/// `Src` 和 `Dst` 都正确对齐了。不过，如果要转换的值 *指向别处*
/// （比如指针、引用、Box……），调用者就必须确保被指向的值
/// 有正确的对齐。
///
/// [nomicon](../../nomicon/transmutes.html) 里有更多的文档。
///
/// [ub]: ../../reference/behavior-considered-undefined.html
///
/// # <a id="transmutation-between-pointers-and-integers"></a>在指针和整数之间转换
///
/// 在指针和整数之间做转换（也就是 transmute）时要特别小心，例如
/// 在 `*const ()` 和 `usize` 之间转换。
///
/// 在 `const` 上下文（编译期求值的场合）里把 *指针转换成整数* 是[未定义行为][ub]，除非
/// 这个指针最初就是 *从* 整数创建出来的。（这包括本函数本身，
/// 也包括整数到指针的强制转换（cast），以及像 [`dangling`][crate::ptr::dangling] 这样的辅助函数，
/// 还包括语义上等价的转换，比如借助 `repr(C)` 联合体的字段来做类型双关（punning，把同一块内存按另一种类型来读）。）
/// 任何想把这个结果值用于整数运算的做法，都会让
/// 常量求值中止。（而且就算是在 `const` 之外，这种转换也触及了 Rust 内存模型中许多
/// 未指定的方面，应当避免。其他做法请看
/// 下文。）
///
/// 把 *整数转换成指针* 在很大程度上是一种未指定的操作。它很可能 *不*
/// 等同于 `as` 强制转换。用这样构造出来的指针去做大小不为零的内存访问，
/// 目前被认为是未定义行为。
///
/// 当整数嵌在数组、元组、结构体或枚举里面时，以上这些同样适用。
/// 不过，就本节的目的来说，`MaybeUninit<usize>` 并不被看作是
/// 整数类型。把 `*const ()` 转换成 `MaybeUninit<usize>` 是没问题的——但如果接着对
/// 这个结果调用 `assume_init()`，就会被看作是完成了指针到整数的转换，
/// 于是就会碰到上面讨论过的那些问题。
///
/// 特别是，用 `transmute` 做指针转整数再转回指针的往返 *并不* 是
/// 没有损失的过程。如果你想借助于一个整数把指针来回转换一趟，并且还能
/// 得回原来的指针，就得用 `as` 强制转换，或者把那个整数类型换成
/// `MaybeUninit<$int>`（并且永远不要调用 `assume_init()`）。如果你想找一种办法来
/// 存放任意类型的数据，也请用 `MaybeUninit<T>`（它还能处理好因填充而
/// 未被初始化的内存）。如果你确实需要存放“要么是一个整数、
/// 要么是一个指针”的东西，请用 `*mut ()`：整数可以转成指针再转回来，而且不会
/// 有任何损失（通过 `as` 强制转换，或者通过 `transmute`）。
///
/// # <a id="examples"></a>示例
///
/// 有几件事，`transmute` 确实很有用。
///
/// 把指针变成函数指针。这种做法 *不* 能移植到
/// 函数指针和数据指针大小不同的机器上。
///
/// ```
/// fn foo() -> i32 {
///     0
/// }
/// // Crucially, we `as`-cast to a raw pointer before `transmute`ing to a function pointer.
/// // This avoids an integer-to-pointer `transmute`, which can be problematic.
/// // Transmuting between raw pointers and function pointers (i.e., two pointer types) is fine.
/// let pointer = foo as fn() -> i32 as *const ();
/// let function = unsafe {
///     std::mem::transmute::<*const (), fn() -> i32>(pointer)
/// };
/// assert_eq!(function(), 0);
/// ```
///
/// 延长生命周期，或者缩短不变（invariant）的生命周期。这是
/// 高级的、非常不安全的 Rust 用法！
///
/// ```
/// struct R<'a>(&'a i32);
/// unsafe fn extend_lifetime<'b>(r: R<'b>) -> R<'static> {
///     unsafe { std::mem::transmute::<R<'b>, R<'static>>(r) }
/// }
///
/// unsafe fn shorten_invariant_lifetime<'b, 'c>(r: &'b mut R<'static>)
///                                              -> &'b mut R<'c> {
///     unsafe { std::mem::transmute::<&'b mut R<'static>, &'b mut R<'c>>(r) }
/// }
/// ```
///
/// # <a id="alternatives"></a>替代方案
///
/// 别灰心：`transmute` 的很多用途都可以用别的办法实现。
/// 下面列出 `transmute` 的一些常见用法，它们都可以换成更安全的
/// 写法。
///
/// 把原始字节（`[u8; SZ]`）变成 `u32`、`f64` 等：
///
/// ```
/// # #![allow(unnecessary_transmutes)]
/// let raw_bytes = [0x78, 0x56, 0x34, 0x12];
///
/// let num = unsafe {
///     std::mem::transmute::<[u8; 4], u32>(raw_bytes)
/// };
///
/// // use `u32::from_ne_bytes` instead
/// let num = u32::from_ne_bytes(raw_bytes);
/// // or use `u32::from_le_bytes` or `u32::from_be_bytes` to specify the endianness
/// let num = u32::from_le_bytes(raw_bytes);
/// assert_eq!(num, 0x12345678);
/// let num = u32::from_be_bytes(raw_bytes);
/// assert_eq!(num, 0x78563412);
/// ```
///
/// 把指针变成 `usize`：
///
/// ```no_run
/// let ptr = &0;
/// let ptr_num_transmute = unsafe {
///     std::mem::transmute::<&i32, usize>(ptr)
/// };
///
/// // Use an `as` cast instead
/// let ptr_num_cast = ptr as *const i32 as usize;
/// ```
///
/// 注意，用 `transmute` 把指针变成 `usize`（如上所述）是[未定义
/// 行为][ub]（在 `const` 上下文中）。而且就算在 const 之外，这个操作也可能表现得
/// 不像预期那样——它触及了 Rust 内存模型中许多未指定的方面。
/// 根据代码具体想做什么，下面这些替代方案都比
/// 指针到整数的转换更好：
/// - 如果代码只是想把任意类型的数据存进某个缓冲区，需要为这个缓冲区
///   选一个类型，那就可以用 [`MaybeUninit`][crate::mem::MaybeUninit]。
/// - 如果代码其实是想对指针指向的地址做运算，那就可以用 `as`
///   强制转换，或者用 [`ptr.addr()`][pointer::addr]。
///
/// 把 `*mut T` 变成 `&mut T`：
///
/// ```
/// let ptr: *mut i32 = &mut 0;
/// let ref_transmuted = unsafe {
///     std::mem::transmute::<*mut i32, &mut i32>(ptr)
/// };
///
/// // Use a reborrow instead
/// let ref_casted = unsafe { &mut *ptr };
/// ```
///
/// 把 `&mut T` 变成 `&mut U`：
///
/// ```
/// let ptr = &mut 0;
/// let val_transmuted = unsafe {
///     std::mem::transmute::<&mut i32, &mut u32>(ptr)
/// };
///
/// // Now, put together `as` and reborrowing - note the chaining of `as`
/// // `as` is not transitive
/// let val_casts = unsafe { &mut *(ptr as *mut i32 as *mut u32) };
/// ```
///
/// 把 `&str` 变成 `&[u8]`：
///
/// ```
/// // this is not a good way to do this.
/// let slice = unsafe { std::mem::transmute::<&str, &[u8]>("Rust") };
/// assert_eq!(slice, &[82, 117, 115, 116]);
///
/// // You could use `str::as_bytes`
/// let slice = "Rust".as_bytes();
/// assert_eq!(slice, &[82, 117, 115, 116]);
///
/// // Or, just use a byte string, if you have control over the string
/// // literal
/// assert_eq!(b"Rust", &[82, 117, 115, 116]);
/// ```
///
/// 把 `Vec<&T>` 变成 `Vec<Option<&T>>`。
///
/// 要对容器里内容的内部类型做转换，你必须确保没有
/// 破坏这个容器的任何不变量。对于 `Vec`，这意味着内部类型的
/// *大小和对齐方式* 都必须一致。其他容器可能依赖于
/// 类型的大小、对齐方式，甚至 `TypeId`，在这种情况下，根本没办法在不
/// 破坏容器不变量的前提下做转换。
///
/// ```
/// let store = [0, 1, 2, 3];
/// let v_orig = store.iter().collect::<Vec<&i32>>();
///
/// // clone the vector as we will reuse them later
/// let v_clone = v_orig.clone();
///
/// // Using transmute: this relies on the unspecified data layout of `Vec`, which is a
/// // bad idea and could cause Undefined Behavior.
/// // However, it is no-copy.
/// let v_transmuted = unsafe {
///     std::mem::transmute::<Vec<&i32>, Vec<Option<&i32>>>(v_clone)
/// };
///
/// let v_clone = v_orig.clone();
///
/// // This is the suggested, safe way.
/// // It may copy the entire vector into a new one though, but also may not.
/// let v_collected = v_clone.into_iter()
///                          .map(Some)
///                          .collect::<Vec<Option<&i32>>>();
///
/// let v_clone = v_orig.clone();
///
/// // This is the proper no-copy, unsafe way of "transmuting" a `Vec`, without relying on the
/// // data layout. Instead of literally calling `transmute`, we perform a pointer cast, but
/// // in terms of converting the original inner type (`&i32`) to the new one (`Option<&i32>`),
/// // this has all the same caveats. Besides the information provided above, also consult the
/// // [`from_raw_parts`] documentation.
/// let (ptr, len, capacity) = v_clone.into_raw_parts();
/// let v_from_raw = unsafe {
///     Vec::from_raw_parts(ptr.cast::<*mut Option<&i32>>(), len, capacity)
/// };
/// ```
///
/// [`from_raw_parts`]: ../../std/vec/struct.Vec.html#method.from_raw_parts
///
/// 实现 `split_at_mut`：
///
/// ```
/// use std::{slice, mem};
///
/// // There are multiple ways to do this, and there are multiple problems
/// // with the following (transmute) way.
/// fn split_at_mut_transmute<T>(slice: &mut [T], mid: usize)
///                              -> (&mut [T], &mut [T]) {
///     let len = slice.len();
///     assert!(mid <= len);
///     unsafe {
///         let slice2 = mem::transmute::<&mut [T], &mut [T]>(slice);
///         // first: transmute is not type safe; all it checks is that T and
///         // U are of the same size. Second, right here, you have two
///         // mutable references pointing to the same memory.
///         (&mut slice[0..mid], &mut slice2[mid..len])
///     }
/// }
///
/// // This gets rid of the type safety problems; `&mut *` will *only* give
/// // you a `&mut T` from a `&mut T` or `*mut T`.
/// fn split_at_mut_casts<T>(slice: &mut [T], mid: usize)
///                          -> (&mut [T], &mut [T]) {
///     let len = slice.len();
///     assert!(mid <= len);
///     unsafe {
///         let slice2 = &mut *(slice as *mut [T]);
///         // however, you still have two mutable references pointing to
///         // the same memory.
///         (&mut slice[0..mid], &mut slice2[mid..len])
///     }
/// }
///
/// // This is how the standard library does it. This is the best method, if
/// // you need to do something like this
/// fn split_at_stdlib<T>(to_split: &mut [T], mid: usize)
///                       -> (&mut [T], &mut [T]) {
///     let len = to_split.len();
///     assert!(mid <= len);
///     unsafe {
///         let ptr = to_split.as_mut_ptr();
///         let fst = slice::from_raw_parts_mut(ptr, mid);
///         let snd = slice::from_raw_parts_mut(ptr.add(mid), len - mid);
///         // The function now has three mutable references to overlapping memory:
///         // `to_split`, `fst`, and `snd`.
///         // `to_split` is never used after `let ptr = ...` so it can be treated as "dead".
///         // This leaves two "live" mutable slice references, `fst` and `snd`, with no overlap.
///         (fst, snd)
///     }
/// }
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_allowed_through_unstable_modules(
    message = "import this function via the `mem` module instead",
    module = "mem"
)]
#[rustc_const_stable(feature = "const_transmute", since = "1.56.0")]
#[rustc_diagnostic_item = "transmute"]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn transmute<Src, Dst>(src: Src) -> Dst;

/// 和 [`transmute`] 类似，但在编译期做的检查更少：遇到
/// `size_of::<Src>() != size_of::<Dst>()` 时，它不会报错，而是
/// 在运行时出现 **未定义行为**。
///
/// 只要可以，就优先用普通的 `transmute`，因为它有额外的检查；既然两者都
/// 能编译通过，那它们在运行时做的事就完全一样。
///
/// 预期它不会直接暴露给用户，而是
/// 将来也许会通过某个限制更严的 API 暴露出来。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn transmute_unchecked<Src, Dst>(src: Src) -> Dst;

/// 如果作为 `T` 给出的实际类型需要 drop 胶水（drop glue，销毁值时自动生成的清理代码），就返回 `true`；
/// 如果为 `T` 提供的实际类型属于下面这种情况，就返回 `false`：
/// 它实现了 `Copy`。
///
/// 如果实际类型既不需要 drop 胶水，也没有实现
/// `Copy`，那么这个函数的返回值是未指定的。
///
/// 注意，和大多数intrinsic不同，它只能在编译期调用，
/// 因为后端（编译器里生成机器码的部分）没有为它提供实现。唯一的调用者（也就是它
/// 的稳定版本）把这个intrinsic调用包在一个 `const` 块里，这样
/// 后端只会看到一个已经求好值的常量。
///
/// 这个intrinsic的稳定版本是 [`core::mem::needs_drop`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_comptime]
pub fn needs_drop<T: ?Sized>() -> bool;

/// 以一个指针为基准计算偏移。
///
/// 把它实现成intrinsic，是为了避免来回转换成
/// 整数，因为这种转换会丢掉别名信息（即哪些指针可能指向同一块内存的信息）。
///
/// 这个函数只能在这样的情况下使用：`Ptr` 是裸指针类型（`*mut` 或 `*const`），
/// 指向的是 `Sized`（大小已知）的类型，并且 `Delta` 是 `usize` 或 `isize`。任何其他
/// 实例化（把泛型参数换成具体类型）都可能随意出错，而这 *不* 算编译器的 bug。
///
/// # <a id="safety"></a>安全要求
///
/// 如果算出的偏移量不为零，那么起始指针和结果指针都必须
/// 处于某块已分配内存的范围之内，或者正好在它的末尾。如果其中任何一个指针超出了
/// 范围，或者发生了算术溢出，那么这个操作就是未定义行为。
///
/// 这个intrinsic的稳定版本是 [`pointer::offset`]。
#[must_use = "returns a new pointer rather than modifying its argument"]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn offset<Ptr: bounds::BuiltinDeref, Delta>(dst: Ptr, offset: Delta) -> Ptr;

/// 以一个指针为基准计算偏移，结果可能会回绕（wrap，超出范围后从另一头继续）。
///
/// 把它实现成intrinsic，是为了避免来回转换成
/// 整数，因为这种转换会妨碍某些优化。
///
/// # <a id="safety"></a>安全要求
///
/// 和 `offset` intrinsic不同，这个intrinsic并不限制
/// 结果指针一定要指向某个已分配对象的内部，
/// 或者正好指向它的末尾；而且它会按补码（two's complement）算术回绕。得到的
/// 结果值不一定能真的用来访问内存。
///
/// 这个intrinsic的稳定版本是 [`pointer::wrapping_offset`]。
#[must_use = "returns a new pointer rather than modifying its argument"]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn arith_offset<T>(dst: *const T, offset: isize) -> *const T;

/// 取出 `slice_ptr` 的第 `index` 个元素，并且指针种类和传入切片时
/// 相同——所以是 `&mut [T] → &mut T`、`&[T] → &T`、
/// `*mut [T] → *mut T` 或 `*const [T] → *const T`——并且不做边界检查。
///
/// 它是通过 `<usize as SliceIndex>::get(_unchecked)(_mut)` 暴露出来的，
/// 并不打算用在别的地方。
///
/// 在 MIR（编译器的中间表示）里，它会展开成 `{&, &mut, &raw const, &raw mut} (*slice_ptr)[index]`，
/// 具体是哪一种取决于涉及的类型，所以不需要后端支持。
///
/// # <a id="safety"></a>安全要求
///
/// - `index < PtrMetadata(slice_ptr)`，也就是说，这个下标没有超出切片的范围；
/// - 由此得到的偏移仍然落在那块已分配内存的范围之内，这一点
///   对引用来说总是成立，但对裸指针需要手动保证
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn slice_get_unchecked<
    ItemPtr: bounds::ChangePointee<[T], Pointee = T, Output = SlicePtr>,
    SlicePtr,
    T,
>(
    slice_ptr: SlicePtr,
    index: usize,
) -> ItemPtr;

/// 按照一个掩码（mask）把指针里的一些比特位清零。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 请考虑改用 [`pointer::mask`]。
#[rustc_nounwind]
#[rustc_intrinsic]
pub fn ptr_mask<T>(ptr: *const T, mask: usize) -> *const T;

/// 等同于相应的 `llvm.memcpy.p0i8.0i8.*` intrinsic，大小为
/// `count` * `size_of::<T>()`，对齐为 `align_of::<T>()`。
///
/// 这个intrinsic没有对应的公开版本。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn volatile_copy_nonoverlapping_memory<T>(dst: *mut T, src: *const T, count: usize);
/// 等同于相应的 `llvm.memmove.p0i8.0i8.*` intrinsic，大小为
/// `count * size_of::<T>()`，对齐为 `align_of::<T>()`。
///
/// 易变（volatile，表示这次内存操作必须真的发生）参数被设为 `true`，所以它不会被优化掉，
/// 除非大小等于零。
///
/// 这个intrinsic没有对应的公开版本。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn volatile_copy_memory<T>(dst: *mut T, src: *const T, count: usize);
/// 等同于相应的 `llvm.memset.p0i8.*` intrinsic，大小为
/// `count * size_of::<T>()`，对齐为 `align_of::<T>()`。
///
/// 这个intrinsic的公开版本是 [`core::ptr::write_bytes_volatile`]。
///
/// # <a id="safety"></a>安全要求
///
/// 安全方面的条件请看 [`crate::ptr::write_bytes_volatile`]。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn volatile_set_memory<T>(dst: *mut T, val: u8, count: usize);
/// 从 `src` 指针进行一次易变（volatile，不会被编译器省略的）读取。
///
/// 这个intrinsic的公开版本是 [`core::ptr::read_volatile`]。
///
/// # <a id="safety"></a>安全要求
///
/// 安全方面的条件请看 [`crate::ptr::read_volatile`]。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn volatile_load<T>(src: *const T) -> T;
/// 向 `dst` 指针进行一次易变（volatile，不会被编译器省略的）写入。
///
/// 这个intrinsic的公开版本是 [`core::ptr::write_volatile`]。
///
/// # <a id="safety"></a>安全要求
///
/// 安全方面的条件请看 [`crate::ptr::write_volatile`]。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn volatile_store<T>(dst: *mut T, val: T);

intrinsic_dispatch_on_type! {
    /// 返回一个浮点数的平方根。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `sqrt` 方法使用。例如 [`f32::sqrt`](../../std/primitive.f32.html#method.sqrt)。
    #[rustc_nounwind]
    #[rustc_intrinsic]
    pub fn sqrt<T: bounds::FloatPrimitive>(x: T) -> T;

    f16 => { libm::sqrtf16(x) }
    f32 => { libm::sqrtf(x) }
    f64 => { libm::sqrt(x) }
    f128 => { libm::sqrtf128(x) }
}

intrinsic_dispatch_on_type! {
    /// 求一个浮点数的整数次幂。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `powi` 方法使用。例如 [`f32::powi`](../../std/primitive.f32.html#method.powi)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic]
    pub fn powi<T: bounds::FloatPrimitive>(a: T, x: i32) -> T;

    f16 => { powi(a as f32, x) as f16 }
    f32 => { libm::__powisf2(a, x) }
    f64 => { libm::__powidf2(a, x) }
    f128 => { libm::__powitf2(a, x) }
}

intrinsic_dispatch_on_type! {
    /// 返回一个浮点数的正弦值。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `sin` 方法使用。例如 [`f32::sin`](../../std/primitive.f32.html#method.sin)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic]
    pub fn sin<T: bounds::FloatPrimitive>(x: T) -> T;

    f16 => { sin(x as f32) as f16 }
    f32 => {
        cfg_select! {
            all(target_env = "msvc", target_arch = "x86") => sin(x as f64) as f32,
            _ => libm::likely_available::sinf(x),
        }
    }
    f64 => { libm::likely_available::sin(x) }
    f128 => { libm::maybe_available::sinf128(x) }
}

intrinsic_dispatch_on_type! {
    /// 返回一个浮点数的余弦值。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `cos` 方法使用。例如 [`f32::cos`](../../std/primitive.f32.html#method.cos)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic]
    pub fn cos<T: bounds::FloatPrimitive>(x: T) -> T;

    f16 => { cos(x as f32) as f16 }
    f32 => {
        cfg_select! {
            all(target_env = "msvc", target_arch = "x86") => cos(x as f64) as f32,
            _ => libm::likely_available::cosf(x),
        }
    }
    f64 => { libm::likely_available::cos(x) }
    f128 => { libm::maybe_available::cosf128(x) }
}

intrinsic_dispatch_on_type! {
    /// 求一个浮点数的次幂，指数也是同样类型的浮点数。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `powf` 方法使用。例如 [`f32::powf`](../../std/primitive.f32.html#method.powf)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic]
    pub fn powf<T: bounds::FloatPrimitive>(a: T, x: T) -> T;

    f16 => { powf(a as f32, x as f32) as f16 }
    f32 => {
        cfg_select! {
            all(target_env = "msvc", target_arch = "x86") => powf(a as f64, x as f64) as f32,
            _ => libm::likely_available::powf(a, x),
        }
    }
    f64 => { libm::likely_available::pow(a, x) }
    f128 => { libm::maybe_available::powf128(a, x) }
}

intrinsic_dispatch_on_type! {
    /// 返回一个浮点数的指数函数值（e 的该次方）。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `exp` 方法使用。例如 [`f32::exp`](../../std/primitive.f32.html#method.exp)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic]
    pub fn exp<T: bounds::FloatPrimitive>(x: T) -> T;

    f16 => { exp(x as f32) as f16 }
    f32 => {
        cfg_select! {
            all(target_env = "msvc", target_arch = "x86") => exp(x as f64) as f32,
            _ => libm::likely_available::expf(x),
        }
    }
    f64 => { libm::likely_available::exp(x) }
    f128 => { libm::maybe_available::expf128(x) }
}

intrinsic_dispatch_on_type! {
    /// 返回 2 的浮点数次幂。
    ///
    /// 这个内在函数（intrinsic，由编译器直接实现的函数）的稳定版本（已正式发布、可放心使用的版本）可以在浮点原始类型（Rust 自带的基本浮点数类型）上通过
    /// `exp2` 方法使用。例如 [`f32::exp2`](../../std/primitive.f32.html#method.exp2)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic]
    pub fn exp2<T: bounds::FloatPrimitive>(x: T) -> T;

    f16 => { exp2(x as f32) as f16 }
    f32 => {
        cfg_select! {
            all(target_env = "msvc", target_arch = "x86") => exp2(x as f64) as f32,
            _ => libm::likely_available::exp2f(x),
        }
    }
    f64 => { libm::likely_available::exp2(x) }
    f128 => { libm::maybe_available::exp2f128(x) }
}

intrinsic_dispatch_on_type! {
    /// 返回一个浮点数的自然对数（以 e 为底的对数）。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `ln` 方法使用。例如 [`f32::ln`](../../std/primitive.f32.html#method.ln)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic]
    pub fn log<T: bounds::FloatPrimitive>(x: T) -> T;

    f16 => { log(x as f32) as f16 }
    f32 => {
        cfg_select! {
            all(target_env = "msvc", target_arch = "x86") => log(x as f64) as f32,
            _ => libm::likely_available::logf(x),
        }
    }
    f64 => { libm::likely_available::log(x) }
    f128 => { libm::maybe_available::logf128(x) }
}

intrinsic_dispatch_on_type! {
    /// 返回一个浮点数以 10 为底的对数。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `log10` 方法使用。例如 [`f32::log10`](../../std/primitive.f32.html#method.log10)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic]
    pub fn log10<T: bounds::FloatPrimitive>(x: T) -> T;

    f16 => { log10(x as f32) as f16 }
    f32 => {
        cfg_select! {
            all(target_env = "msvc", target_arch = "x86") => log10(x as f64) as f32,
            _ => libm::likely_available::log10f(x),
        }
    }
    f64 => { libm::likely_available::log10(x) }
    f128 => { libm::maybe_available::log10f128(x) }
}

intrinsic_dispatch_on_type! {
    /// 返回一个浮点数以 2 为底的对数。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `log2` 方法使用。例如 [`f32::log2`](../../std/primitive.f32.html#method.log2)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic]
    pub fn log2<T: bounds::FloatPrimitive>(x: T) -> T;

    f16 => { log2(x as f32) as f16 }
    f32 => {
        cfg_select! {
            all(target_env = "msvc", target_arch = "x86") => log2(x as f64) as f32,
            _ => libm::likely_available::log2f(x),
        }
    }
    f64 => { libm::likely_available::log2(x) }
    f128 => { libm::maybe_available::log2f128(x) }
}

intrinsic_dispatch_on_type! {
    /// 返回 `a * b + c`，中间结果不做舍入（不会先把乘得的结果取近似值再相加）。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `mul_add` 方法使用。
    /// 例如 [`f32::mul_add`](../../std/primitive.f32.html#method.mul_add)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic_const_stable_indirect]
    #[rustc_intrinsic]
    // The fallback bodies call into `libm`, which is not available at compile time. This is fine
    // because const-eval implements this intrinsic itself and never runs the fallback body.
    #[rustc_do_not_const_check]
    pub const fn fma<T: bounds::FloatPrimitive>(a: T, b: T, c: T) -> T;

    f16 => { libm::fmaf16(a, b, c) }
    f32 => { libm::fmaf(a, b, c) }
    f64 => { libm::fma(a, b, c) }
    f128 => { libm::fmaf128(a, b, c) }
}

intrinsic_dispatch_on_type! {
    /// 高效地计算 `x * 2.0^exp`。
    ///
    /// 这个intrinsic的公开版本可以在浮点原始类型上通过
    /// `scalbn` 方法使用。例如 [`f32::scalbn`](../../std/primitive.f32.html#method.scalbn)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic]
    // The fallback bodies call into `libm`, which is not available at compile time. This is fine
    // because const-eval implements this intrinsic itself and never runs the fallback body.
    #[rustc_do_not_const_check]
    pub const fn scalbn<T: bounds::FloatPrimitive>(x: T, exp: i32) -> T;

    f16 => { libm::scalbnf16(x, exp) }
    f32 => { libm::scalbnf(x, exp) }
    f64 => { libm::scalbn(x, exp) }
    f128 => { libm::scalbnf128(x, exp) }
}

intrinsic_dispatch_on_type! {
    /// 取出输入值的无偏指数（指数的真实值，而不是存储时加了偏移量的那个数），并忽略符号。
    ///
    /// 当输入是无穷大时，结果是 [`i32::MAX`]。
    /// 不允许对零或 NaN（非数字）调用这个intrinsic。
    ///
    /// 这个intrinsic的公开版本可以在浮点原始类型上通过
    /// `ilogb` 方法使用。例如 [`f32::ilogb`](../../std/primitive.f32.html#method.ilogb)。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 当输入是零或 NaN 时，行为未定义（Rust 不规定会发生什么）。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic]
    // The fallback bodies call into `libm`, which is not available at compile time. This is fine
    // because const-eval implements this intrinsic itself and never runs the fallback body.
    // libm requirements ensure the correct result for infinities.
    // libm implementations differ on zero and NaN, but the intrinsic may not be called for such
    // inputs anyway.
    #[rustc_do_not_const_check]
    pub const unsafe fn ilogb<T: bounds::FloatPrimitive>(x: T) -> i32;

    f16 => { libm::ilogbf16(x) }
    f32 => { libm::ilogbf(x) }
    f64 => { libm::ilogb(x) }
    f128 => { libm::ilogbf128(x) }
}

/// 返回 `a * b + c`，但具体怎么计算并不固定：可能执行一次融合乘加（把乘法和加法合成一步完成的运算），也可能分两步
/// 运算，并对中间结果做舍入（取近似值）。
///
/// 如果代码生成器（编译器中负责生成机器指令的部分）判断出目标
/// 指令集（处理器认识的一整套指令）支持融合运算（把乘法和加法合成一步完成的运算），并且这种融合
/// 运算比等价的、分开来的一对乘法
/// 和加法指令更高效，那么这个运算就会融合执行。至于到底会不会选用融合运算，
/// 并没有明确规定；这可能取决于好几个因素，
/// 例如优化级别和上下文（前后的代码）。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）的稳定版本（已正式发布、可放心使用的版本）可以在浮点原始类型（Rust 自带的基本浮点数类型）上通过
/// `mul_add_relaxed` 方法使用。
/// 例如 [`f32::mul_add_relaxed`](../../std/primitive.f32.html#method.mul_add_relaxed)。
#[inline]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_intrinsic]
#[rustc_nounwind]
#[rustc_do_not_const_check]
pub const fn fmuladd<T: bounds::FloatPrimitive>(a: T, b: T, c: T) -> T {
    a * b + c
}

intrinsic_dispatch_on_type! {
    /// 返回小于或等于一个浮点数的最大整数。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `floor` 方法使用。例如 [`f32::floor`](../../std/primitive.f32.html#method.floor)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic_const_stable_indirect]
    #[rustc_intrinsic]
    // The fallback bodies call into `libm`, which is not available at compile time. This is fine
    // because const-eval implements this intrinsic itself and never runs the fallback body.
    #[rustc_do_not_const_check]
    pub const fn floor<T: bounds::FloatPrimitive>(x: T) -> T;

    f16 => { libm::floorf16(x) }
    f32 => { libm::floorf(x) }
    f64 => { libm::floor(x) }
    f128 => { libm::floorf128(x) }
}

intrinsic_dispatch_on_type! {
    /// 返回大于或等于一个浮点数的最小整数。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `ceil` 方法使用。例如 [`f32::ceil`](../../std/primitive.f32.html#method.ceil)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic_const_stable_indirect]
    #[rustc_intrinsic]
    // The fallback bodies call into `libm`, which is not available at compile time. This is fine
    // because const-eval implements this intrinsic itself and never runs the fallback body.
    #[rustc_do_not_const_check]
    pub const fn ceil<T: bounds::FloatPrimitive>(x: T) -> T;

    f16 => { libm::ceilf16(x) }
    f32 => { libm::ceilf(x) }
    f64 => { libm::ceil(x) }
    f128 => { libm::ceilf128(x) }
}

intrinsic_dispatch_on_type! {
    /// 返回一个浮点数的整数部分。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `trunc` 方法使用。例如 [`f32::trunc`](../../std/primitive.f32.html#method.trunc)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic_const_stable_indirect]
    #[rustc_intrinsic]
    // The fallback bodies call into `libm`, which is not available at compile time. This is fine
    // because const-eval implements this intrinsic itself and never runs the fallback body.
    #[rustc_do_not_const_check]
    pub const fn trunc<T: bounds::FloatPrimitive>(x: T) -> T;

    f16 => { libm::truncf16(x) }
    f32 => { libm::truncf(x) }
    f64 => { libm::trunc(x) }
    f128 => { libm::truncf128(x) }
}

intrinsic_dispatch_on_type! {
    /// 返回离一个浮点数最近的整数。当恰好落在两个整数正中间时，取
    /// 末位数字是偶数的那个整数。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `round_ties_even` 方法使用。
    /// 例如 [`f32::round_ties_even`](../../std/primitive.f32.html#method.round_ties_even)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic_const_stable_indirect]
    #[rustc_intrinsic]
    // The fallback bodies call into `libm`, which is not available at compile time. This is fine
    // because const-eval implements this intrinsic itself and never runs the fallback body.
    #[rustc_do_not_const_check]
    pub const fn round_ties_even<T: bounds::FloatPrimitive>(x: T) -> T;

    f16 => { libm::roundevenf16(x) }
    f32 => { libm::roundevenf(x) }
    f64 => { libm::roundeven(x) }
    f128 => { libm::roundevenf128(x) }
}

intrinsic_dispatch_on_type! {
    /// 返回离一个浮点数最近的整数。当恰好落在两个整数正中间时，向远离
    /// 零的方向取整。
    ///
    /// 这个intrinsic的稳定版本可以在浮点原始类型上通过
    /// `round` 方法使用。例如 [`f32::round`](../../std/primitive.f32.html#method.round)。
    #[rustc_nounwind]
    #[inline]
    #[rustc_intrinsic_const_stable_indirect]
    #[rustc_intrinsic]
    // The fallback bodies call into `libm`, which is not available at compile time. This is fine
    // because const-eval implements this intrinsic itself and never runs the fallback body.
    #[rustc_do_not_const_check]
    pub const fn round<T: bounds::FloatPrimitive>(x: T) -> T;

    f16 => { libm::roundf16(x) }
    f32 => { libm::roundf(x) }
    f64 => { libm::round(x) }
    f128 => { libm::roundf128(x) }
}

/// 允许按代数规则做优化的浮点加法。
/// 它要求这个运算的输入和输出都是有限值，也就是不能是无穷大或 NaN（非数字），否则会导致未定义行为（Rust 不规定会发生什么）。
///
/// 这个intrinsic没有对应的稳定版本。
#[rustc_intrinsic]
#[rustc_nounwind]
#[deprecated(since = "1.102.0", note = "will be removed; use stable `algebraic_add` instead")]
pub unsafe fn fadd_fast<T: bounds::FloatPrimitive>(a: T, b: T) -> T;

/// 允许按代数规则做优化的浮点减法。
/// 它要求这个运算的输入和输出都是有限值，也就是不能是无穷大或 NaN（非数字），否则会导致未定义行为（Rust 不规定会发生什么）。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）没有对应的稳定版本。
#[rustc_intrinsic]
#[rustc_nounwind]
#[deprecated(since = "1.102.0", note = "will be removed; use stable `algebraic_sub` instead")]
pub unsafe fn fsub_fast<T: bounds::FloatPrimitive>(a: T, b: T) -> T;

/// 允许按代数规则做优化的浮点乘法。
/// 它要求这个运算的输入和输出都是有限值，也就是不能是无穷大或 NaN，否则会导致未定义行为（Rust 不规定会发生什么）。
///
/// 这个intrinsic没有对应的稳定版本。
#[rustc_intrinsic]
#[rustc_nounwind]
#[deprecated(since = "1.102.0", note = "will be removed; use stable `algebraic_mul` instead")]
pub unsafe fn fmul_fast<T: bounds::FloatPrimitive>(a: T, b: T) -> T;

/// 允许按代数规则做优化的浮点除法。
/// 它要求这个运算的输入和输出都是有限值，也就是不能是无穷大或 NaN，否则会导致未定义行为（Rust 不规定会发生什么）。
///
/// 这个intrinsic没有对应的稳定版本。
#[rustc_intrinsic]
#[rustc_nounwind]
#[deprecated(since = "1.102.0", note = "will be removed; use stable `algebraic_div` instead")]
pub unsafe fn fdiv_fast<T: bounds::FloatPrimitive>(a: T, b: T) -> T;

/// 允许按代数规则做优化的浮点取余（求余数）运算。
/// 它要求这个运算的输入和输出都是有限值，也就是不能是无穷大或 NaN，否则会导致未定义行为（Rust 不规定会发生什么）。
///
/// 这个intrinsic没有对应的稳定版本。
#[rustc_intrinsic]
#[rustc_nounwind]
#[deprecated(since = "1.102.0", note = "will be removed; use stable `algebraic_rem` instead")]
pub unsafe fn frem_fast<T: bounds::FloatPrimitive>(a: T, b: T) -> T;

/// 用 LLVM（Rust 编译器背后负责生成机器码的工具）的 fptoui/fptosi 指令做转换，值超出范围时可能返回 undef（未定义的值）
/// （见 <https://github.com/rust-lang/rust/issues/10184>）
///
/// 已经稳定为 [`f32::to_int_unchecked`] 和 [`f64::to_int_unchecked`]。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn float_to_int_unchecked<Float: bounds::FloatPrimitive, Int: Copy>(value: Float)
-> Int;

/// 允许按代数规则做优化的浮点加法。
///
/// 已经稳定为 [`f16::algebraic_add`]、[`f32::algebraic_add`]、[`f64::algebraic_add`] 和 [`f128::algebraic_add`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn fadd_algebraic<T: bounds::FloatPrimitive>(a: T, b: T) -> T;

/// 允许按代数规则做优化的浮点减法。
///
/// 已经稳定为 [`f16::algebraic_sub`]、[`f32::algebraic_sub`]、[`f64::algebraic_sub`] 和 [`f128::algebraic_sub`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn fsub_algebraic<T: bounds::FloatPrimitive>(a: T, b: T) -> T;

/// 允许按代数规则做优化的浮点乘法。
///
/// 已经稳定为 [`f16::algebraic_mul`]、[`f32::algebraic_mul`]、[`f64::algebraic_mul`] 和 [`f128::algebraic_mul`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn fmul_algebraic<T: bounds::FloatPrimitive>(a: T, b: T) -> T;

/// 允许按代数规则做优化的浮点除法。
///
/// 已经稳定为 [`f16::algebraic_div`]、[`f32::algebraic_div`]、[`f64::algebraic_div`] 和 [`f128::algebraic_div`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn fdiv_algebraic<T: bounds::FloatPrimitive>(a: T, b: T) -> T;

/// 允许按代数规则做优化的浮点取余（求余数）运算。
///
/// 已经稳定为 [`f16::algebraic_rem`]、[`f32::algebraic_rem`]、[`f64::algebraic_rem`] 和 [`f128::algebraic_rem`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn frem_algebraic<T: bounds::FloatPrimitive>(a: T, b: T) -> T;

/// 整数的 `min`（取最小值）运算，处理的是有符号整数（能表示负数）还是无符号整数（不能表示负数），取决于 `T`。
///
/// 只允许用于 `uN`、`iN`、`usize` 和 `isize`。
/// （不能用于 `bool`，也不能用于 `char`。）
///
/// 已经稳定为 [`u16::min`]、[`i64::min`] 等类似的方法。
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
#[rustc_nounwind]
#[rustc_intrinsic]
#[miri::intrinsic_fallback_is_spec]
pub const fn integer_min<T: [const] bounds::IntegerPrimitive>(a: T, b: T) -> T {
    if a < b { a } else { b }
}

/// 整数的 `max`（取最大值）运算，处理的是有符号整数还是无符号整数，取决于 `T`。
///
/// 只允许用于 `uN`、`iN`、`usize` 和 `isize`。
/// （不能用于 `bool`，也不能用于 `char`。）
///
/// 已经稳定为 [`u16::max`]、[`i64::max`] 等类似的方法。
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
#[rustc_nounwind]
#[rustc_intrinsic]
#[miri::intrinsic_fallback_is_spec]
pub const fn integer_max<T: [const] bounds::IntegerPrimitive>(a: T, b: T) -> T {
    if a < b { b } else { a }
}

/// 返回整数类型 `T` 的值里为 1 的位的个数。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 不需要 `unsafe` 块。
/// 因此，这个intrinsic的各种实现都不能要求使用者遵守
/// 任何安全不变量（调用时必须始终保持成立的条件）。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）的稳定版本（已正式发布、可放心使用的版本）可以在整数
/// 原始类型（Rust 自带的基本整数类型）上通过 `count_ones` 方法使用。
/// 例如 [`u32::count_ones`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn ctpop<T: Copy>(x: T) -> u32;

/// 返回整数类型 `T` 的值从最高位开始连续为 0 的位（未置位的位）的个数。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 不需要 `unsafe` 块。
/// 因此，这个intrinsic的各种实现都不能要求使用者遵守
/// 任何安全不变量（调用时必须始终保持成立的条件）。
///
/// 这个intrinsic的稳定版本可以在整数
/// 原始类型上通过 `leading_zeros` 方法使用。
/// 例如 [`u32::leading_zeros`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(core_intrinsics)]
/// # #![allow(internal_features)]
///
/// use std::intrinsics::ctlz;
///
/// let x = 0b0001_1100_u8;
/// let num_leading = ctlz(x);
/// assert_eq!(num_leading, 3);
/// ```
///
/// 当 `x` 的值为 `0` 时，返回的是 `T` 的位宽（它总共有多少个二进制位）。
///
/// ```
/// #![feature(core_intrinsics)]
/// # #![allow(internal_features)]
///
/// use std::intrinsics::ctlz;
///
/// let x = 0u16;
/// let num_leading = ctlz(x);
/// assert_eq!(num_leading, 16);
/// ```
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn ctlz<T: Copy>(x: T) -> u32;

/// 和 `ctlz` 类似，但更不安全：它会返回 `undef`（未定义的值），
/// 条件是传入的 `x` 值为 `0`。
///
/// 这个intrinsic的公开版本可以通过 [`core::num::NonZero::leading_zeros`] 使用。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(core_intrinsics)]
/// # #![allow(internal_features)]
///
/// use std::intrinsics::ctlz_nonzero;
///
/// let x = 0b0001_1100_u8;
/// let num_leading = unsafe { ctlz_nonzero(x) };
/// assert_eq!(num_leading, 3);
/// ```
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn ctlz_nonzero<T: Copy>(x: T) -> u32;

/// 返回整数类型 `T` 的值从最低位开始连续为 0 的位（未置位的位）的个数。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 不需要 `unsafe` 块。
/// 因此，这个intrinsic的各种实现都不能要求使用者遵守
/// 任何安全不变量（调用时必须始终保持成立的条件）。
///
/// 这个intrinsic的稳定版本可以在整数
/// 原始类型上通过 `trailing_zeros` 方法使用。
/// 例如 [`u32::trailing_zeros`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(core_intrinsics)]
/// # #![allow(internal_features)]
///
/// use std::intrinsics::cttz;
///
/// let x = 0b0011_1000_u8;
/// let num_trailing = cttz(x);
/// assert_eq!(num_trailing, 3);
/// ```
///
/// 当 `x` 的值为 `0` 时，返回的是 `T` 的位宽（它总共有多少个二进制位）：
///
/// ```
/// #![feature(core_intrinsics)]
/// # #![allow(internal_features)]
///
/// use std::intrinsics::cttz;
///
/// let x = 0u16;
/// let num_trailing = cttz(x);
/// assert_eq!(num_trailing, 16);
/// ```
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn cttz<T: Copy>(x: T) -> u32;

/// 和 `cttz` 类似，但更不安全：它会返回 `undef`（未定义的值），
/// 条件是传入的 `x` 值为 `0`。
///
/// 这个intrinsic的公开版本可以通过 [`core::num::NonZero::trailing_zeros`] 使用。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(core_intrinsics)]
/// # #![allow(internal_features)]
///
/// use std::intrinsics::cttz_nonzero;
///
/// let x = 0b0011_1000_u8;
/// let num_trailing = unsafe { cttz_nonzero(x) };
/// assert_eq!(num_trailing, 3);
/// ```
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn cttz_nonzero<T: Copy>(x: T) -> u32;

/// 把整数类型 `T` 中的字节顺序反转。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，调用它是安全的；
/// 不需要 `unsafe` 块。
/// 因此，这个intrinsic的各种实现都不能要求使用者遵守
/// 任何安全不变量（调用时必须始终保持成立的条件）。
///
/// 这个intrinsic的稳定版本（已正式发布、可放心使用的版本）可以在整数
/// 原始类型（Rust 自带的基本整数类型）上通过 `swap_bytes` 方法使用。
/// 例如 [`u32::swap_bytes`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn bswap<T: Copy>(x: T) -> T;

/// 把整数类型 `T` 中的各个二进制位顺序反转。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 不需要 `unsafe` 块。
/// 因此，这个intrinsic的各种实现都不能要求使用者遵守
/// 任何安全不变量（调用时必须始终保持成立的条件）。
///
/// 这个intrinsic的稳定版本可以在整数
/// 原始类型上通过 `reverse_bits` 方法使用。
/// 例如 [`u32::reverse_bits`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn bitreverse<T: Copy>(x: T) -> T;

/// 对两个参数进行三路比较（比较结果是“小于”“等于”“大于”三种情况之一），
/// 这两个参数必须是字符类型或者整数类型（有符号或无符号）。
///
/// 之所以最初添加这个intrinsic，是因为它大大简化了 `cmp` 的各种实现里的 MIR（编译器在编译过程中使用的一种中间代码），
/// 后来 LLVM 20 也为它添加了一个后端intrinsic。
///
/// 这个intrinsic的稳定版本是 [`Ord::cmp`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn three_way_compare<T: Copy>(lhs: T, rhss: T) -> crate::cmp::Ordering;

/// 合并两个没有公共位的值（也就是没有任何一位在两个值里都是 1）。
///
/// 这使得后端（编译器中真正生成机器指令的部分）可以把它实现为 `a + b`，*或者* `a | b`，
/// 具体选哪一个，取决于在特定目标平台上哪一个更容易实现。
///
/// # <a id="safety"></a>安全要求
///
/// 要求 `(a & b) == 0`，等价的说法是 `(a | b) == (a + b)`。
///
/// 否则会立刻导致未定义行为（Rust 不规定会发生什么）。
#[rustc_const_unstable(feature = "disjoint_bitor", issue = "135758")]
#[rustc_nounwind]
#[rustc_intrinsic]
#[track_caller]
#[miri::intrinsic_fallback_is_spec] // the fallbacks all `assume` to tell Miri
pub const unsafe fn disjoint_bitor<T: [const] fallback::DisjointBitOr>(a: T, b: T) -> T {
    // SAFETY: same preconditions as this function.
    unsafe { fallback::DisjointBitOr::disjoint_bitor(a, b) }
}

/// 执行带检查的整数加法（会检查结果是否溢出）。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 不需要 `unsafe` 块。
/// 因此，这个intrinsic的各种实现都不能要求使用者遵守
/// 任何安全不变量（调用时必须始终保持成立的条件）。
///
/// 这个intrinsic的稳定版本可以在整数
/// 原始类型上通过 `overflowing_add` 方法使用。
/// 例如 [`u32::overflowing_add`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn add_with_overflow<T: Copy>(x: T, y: T) -> (T, bool);

/// 执行带检查的整数减法（会检查结果是否溢出）。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，调用它是安全的；
/// 不需要 `unsafe` 块。
/// 因此，这个intrinsic的各种实现都不能要求使用者遵守
/// 任何安全不变量（调用时必须始终保持成立的条件）。
///
/// 这个intrinsic的稳定版本（已正式发布、可放心使用的版本）可以在整数
/// 原始类型（Rust 自带的基本整数类型）上通过 `overflowing_sub` 方法使用。
/// 例如 [`u32::overflowing_sub`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn sub_with_overflow<T: Copy>(x: T, y: T) -> (T, bool);

/// 执行带检查的整数乘法（会检查结果是否溢出）。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 不需要 `unsafe` 块。
/// 因此，这个intrinsic的各种实现都不能要求使用者遵守
/// 任何安全不变量（调用时必须始终保持成立的条件）。
///
/// 这个intrinsic的稳定版本可以在整数
/// 原始类型上通过 `overflowing_mul` 方法使用。
/// 例如 [`u32::overflowing_mul`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn mul_with_overflow<T: Copy>(x: T, y: T) -> (T, bool);

/// 执行带进位的全宽度（保留完整乘积、不丢高位）乘法和加法，
/// 也就是 `multiplier * multiplicand + addend + carry`。
///
/// 这样做不会发生任何溢出。对于 `uN`：
///    最大值 * 最大值 + 最大值 + 最大值
/// => (2ⁿ-1) × (2ⁿ-1) + (2ⁿ-1) + (2ⁿ-1)
/// => (2²ⁿ - 2ⁿ⁺¹ + 1) + (2ⁿ⁺¹ - 2)
/// => 2²ⁿ - 1
///
/// 对于 `iN`，上界是最小值 * 最小值 + 最大值 + 最大值 => 2²ⁿ⁻² + 2ⁿ - 2，
/// 下界是最大值 * 最小值 + 最小值 + 最小值 => -2²ⁿ⁻² - 2ⁿ + 2ⁿ⁺¹。
///
/// 它目前*只*支持无符号整数，不支持有符号整数。
/// 这个intrinsic的稳定版本已经可以在整数类型上使用。
#[rustc_const_unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_nounwind]
#[rustc_intrinsic]
#[miri::intrinsic_fallback_is_spec]
pub const fn carrying_mul_add<T: [const] fallback::CarryingMulAdd<Unsigned = U>, U>(
    multiplier: T,
    multiplicand: T,
    addend: T,
    carry: T,
) -> (U, T) {
    multiplier.carrying_mul_add(multiplicand, addend, carry)
}

/// 执行精确除法（要求能够整除）；在下面的情况下，会导致未定义行为（Rust 不规定会发生什么）：
/// `x % y != 0`、`y == 0`，或者 `x == T::MIN && y == -1`。
///
/// 这个intrinsic的公开版本是 `unchecked_div_exact`。
/// 例如 [`u32::unchecked_div_exact`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn exact_div<T: Copy>(x: T, y: T) -> T;

/// 执行不做检查的除法，在下面的情况下会导致未定义行为（Rust 不规定会发生什么）：
/// 即 `y == 0`，或者 `x == T::MIN && y == -1`。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）的安全封装（包在外层、可以放心安全调用的函数）可以在整数
/// 原始类型（Rust 自带的基本整数类型）上通过 `checked_div` 方法使用。
/// 例如 [`u32::checked_div`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn unchecked_div<T: Copy>(x: T, y: T) -> T;
/// 返回不做检查的除法的余数；在下面的情况下会导致
/// 未定义行为（Rust 不规定会发生什么）：`y == 0`，或者 `x == T::MIN && y == -1`。
///
/// 这个intrinsic的安全封装可以在整数
/// 原始类型上通过 `checked_rem` 方法使用。
/// 例如 [`u32::checked_rem`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn unchecked_rem<T: Copy>(x: T, y: T) -> T;

/// 执行不做检查的左移；在下面的情况下会导致未定义行为（Rust 不规定会发生什么）：
/// `y < 0` 或 `y >= N`，其中 N 是 T 的位宽（T 一共有多少个二进制位）。
///
/// 这个intrinsic的安全封装可以在整数
/// 原始类型上通过 `checked_shl` 方法使用。
/// 例如 [`u32::checked_shl`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn unchecked_shl<T: Copy, U: Copy>(x: T, y: U) -> T;
/// 执行不做检查的右移；在下面的情况下会导致未定义行为（Rust 不规定会发生什么）：
/// `y < 0` 或 `y >= N`，其中 N 是 T 的位宽（T 一共有多少个二进制位）。
///
/// 这个intrinsic的安全封装可以在整数
/// 原始类型上通过 `checked_shr` 方法使用。
/// 例如 [`u32::checked_shr`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn unchecked_shr<T: Copy, U: Copy>(x: T, y: U) -> T;

/// 返回不做检查的加法的结果；在下面的情况下会导致
/// 未定义行为（Rust 不规定会发生什么）：`x + y > T::MAX`，或者 `x + y < T::MIN`。
///
/// 这个intrinsic的稳定版本是各种整数类型上的 `unchecked_add`，
/// 例如 [`u16::unchecked_add`] 和 [`i64::unchecked_add`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn unchecked_add<T: Copy>(x: T, y: T) -> T;

/// 返回不做检查的减法的结果；在下面的情况下会导致
/// 未定义行为（Rust 不规定会发生什么）：`x - y > T::MAX`，或者 `x - y < T::MIN`。
///
/// 这个intrinsic的稳定版本是各种整数类型上的 `unchecked_sub`，
/// 例如 [`u16::unchecked_sub`] 和 [`i64::unchecked_sub`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn unchecked_sub<T: Copy>(x: T, y: T) -> T;

/// 返回不做检查的乘法的结果；在下面的情况下会导致
/// 未定义行为（Rust 不规定会发生什么）：`x * y > T::MAX`，或者 `x * y < T::MIN`。
///
/// 这个intrinsic的稳定版本是各种整数类型上的 `unchecked_mul`，
/// 例如 [`u16::unchecked_mul`] 和 [`i64::unchecked_mul`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn unchecked_mul<T: Copy>(x: T, y: T) -> T;

/// 执行循环左移（各位一起向左移动，从一端移出去的位会绕回到另一端）。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，调用它是安全的；
/// 不需要 `unsafe` 块。
/// 因此，这个intrinsic的各种实现都不能要求使用者遵守
/// 任何安全不变量（调用时必须始终保持成立的条件）。
///
/// 这个intrinsic的稳定版本（已正式发布、可放心使用的版本）可以在整数
/// 原始类型（Rust 自带的基本整数类型）上通过 `rotate_left` 方法使用。
/// 例如 [`u32::rotate_left`]。
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_allow_const_fn_unstable(const_trait_impl)]
#[cfg_attr(miri, track_caller)]
#[miri::intrinsic_fallback_is_spec]
pub const fn rotate_left<T: fallback::FunnelShift>(x: T, shift: u32) -> T {
    // Make sure to call the intrinsic for `funnel_shl`, not the fallback impl.
    // SAFETY: we modulo `shift` so that the result is definitely less than the size of
    // `T` in bits.
    unsafe { unchecked_funnel_shl(x, x, shift % (mem::size_of::<T>() as u32 * 8)) }
}

/// 执行循环右移（各位一起向右移动，从一端移出去的位会绕回到另一端）。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 不需要 `unsafe` 块。
/// 因此，这个intrinsic的各种实现都不能要求使用者遵守
/// 任何安全不变量（调用时必须始终保持成立的条件）。
///
/// 这个intrinsic的稳定版本可以在整数
/// 原始类型上通过 `rotate_right` 方法使用。
/// 例如 [`u32::rotate_right`]。
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_allow_const_fn_unstable(const_trait_impl)]
#[cfg_attr(miri, track_caller)]
#[miri::intrinsic_fallback_is_spec]
pub const fn rotate_right<T: fallback::FunnelShift>(x: T, shift: u32) -> T {
    // Make sure to call the intrinsic for `funnel_shr`, not the fallback impl.
    // SAFETY: we modulo `shift` so that the result is definitely less than the size of
    // `T` in bits.
    unsafe { unchecked_funnel_shr(x, x, shift % (mem::size_of::<T>() as u32 * 8)) }
}

/// 回绕加法（也就是模运算：结果超出类型能表示的范围时，会从另一头接着算）。计算 `a + b`，
/// 在类型的边界处绕回去。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 不需要 `unsafe` 块。
/// 因此，这个intrinsic的各种实现都不能要求使用者遵守
/// 任何安全不变量（调用时必须始终保持成立的条件）。
///
/// 这个intrinsic的稳定版本可以在整数
/// 原始类型上通过 `wrapping_add` 方法使用。
/// 例如 [`u32::wrapping_add`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn wrapping_add<T: Copy>(a: T, b: T) -> T;
/// 回绕减法。计算 `a - b`，
/// 在类型的边界处绕回去。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 不需要 `unsafe` 块。
/// 因此，这个intrinsic的各种实现都不能要求使用者遵守
/// 任何安全不变量（调用时必须始终保持成立的条件）。
///
/// 这个intrinsic的稳定版本可以在整数
/// 原始类型上通过 `wrapping_sub` 方法使用。
/// 例如 [`u32::wrapping_sub`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn wrapping_sub<T: Copy>(a: T, b: T) -> T;

/// 回绕（按模运算）乘法。计算 `a * b`，
/// 结果超出这种类型的取值范围时会回绕（绕回范围的另一头）。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）的稳定版本，可以通过
/// 整数基本类型上的 `wrapping_mul` 方法使用。例如，
/// [`u32::wrapping_mul`]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn wrapping_mul<T: Copy>(a: T, b: T) -> T;

/// 计算 `a + b`，结果到达数值边界（最大值或最小值）时就停在那个值上，这叫饱和（saturating）。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）的稳定版本，可以通过
/// 整数基本类型上的 `saturating_add` 方法使用。例如，
/// [`u32::saturating_add`]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn saturating_add<T: Copy>(a: T, b: T) -> T;
/// 计算 `a - b`，结果到达数值边界（最大值或最小值）时就停在那个值上，这叫饱和（saturating）。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）的稳定版本，可以通过
/// 整数基本类型上的 `saturating_sub` 方法使用。例如，
/// [`u32::saturating_sub`]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn saturating_sub<T: Copy>(a: T, b: T) -> T;

/// 漏斗式左移（funnel shift，把两个数拼接成一个更宽的数再移位，最后只取其中一半）。
///
/// 把 `a` 和 `b` 拼接起来（`a` 放在高的一半，也就是最高有效的那一半），
/// 得到一个宽度加倍的整数。然后把这个整数向左移位，
/// 移的位数是 `shift`，再取出结果中高的一半。如果 `a` 和 `b`
/// 相同，这个操作就等价于循环左移（rotate left）。
///
/// 如果 `shift` 大于或等于
/// `T` 的位宽，就是未定义行为（Rust 不规定会发生什么）。
///
/// 这个intrinsic的安全版本，可以通过整数基本类型上的
/// `funnel_shl` 方法使用。例如 [`u32::funnel_shl`]。
#[rustc_intrinsic]
#[rustc_nounwind]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_do_not_const_check] // Use built-in impl to avoid const-checks in the fallback body.
pub const unsafe fn unchecked_funnel_shl<T: fallback::FunnelShift>(a: T, b: T, shift: u32) -> T {
    // SAFETY: caller ensures that `shift` is in-range
    unsafe { a.unchecked_funnel_shl(b, shift) }
}

/// 漏斗式右移（funnel shift，把两个数拼接成一个更宽的数再移位，最后只取其中一半）。
///
/// 把 `a` 和 `b` 拼接起来（`a` 放在高的一半，也就是最高有效的那一半），
/// 得到一个宽度加倍的整数。然后把这个整数向右移位，
/// 移的位数是 `shift`（先对 `T` 的位宽取模，也就是先求余数），再取出结果中
/// 低的一半。如果 `a` 和 `b` 相同，这个操作就等价于
/// 循环右移（rotate right）操作。
///
/// 如果 `shift` 大于或等于
/// `T` 的位宽，就是未定义行为（Rust 不规定会发生什么）。
///
/// 这个intrinsic更安全的版本，可以通过整数基本类型上的
/// `funnel_shr` 方法使用。例如 [`u32::funnel_shr`]。
#[rustc_intrinsic]
#[rustc_nounwind]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_do_not_const_check] // Use built-in impl to avoid const-checks in the fallback body.
pub const unsafe fn unchecked_funnel_shr<T: fallback::FunnelShift>(a: T, b: T, shift: u32) -> T {
    // SAFETY: caller ensures that `shift` is in-range
    unsafe { a.unchecked_funnel_shr(b, shift) }
}

/// 无进位乘法（carryless multiply，像普通乘法一样逐位相乘，但加起来时不进位）。
///
/// 这个intrinsic的安全版本，可以通过整数基本类型上的
/// `carryless_mul` 方法使用。例如 [`u32::carryless_mul`]。
#[rustc_intrinsic]
#[rustc_nounwind]
#[rustc_const_unstable(feature = "core_intrinsics", issue = "none")]
#[miri::intrinsic_fallback_is_spec]
pub const fn carryless_mul<T: [const] fallback::CarrylessMul>(a: T, b: T) -> T {
    a.carryless_mul(b)
}

/// 这是 [`core::ptr::read`] 的实现细节（内部处理方式），不应该
/// 在其他任何地方使用。它为什么存在，请看它的注释。
///
/// 这个intrinsic *只能* 在指针是一个局部变量、并且不带投影（projection，比如在它上面再取字段）时调用，
/// 也就是写成 `read_via_copy(ptr)`，而不是 `read_via_copy(*ptr)`；这样它
/// 就自然满足运行时 MIR（编译器内部的一种中间表示）中关于操作数里解引用（deref，通过指针取值）的规则。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn read_via_copy<T>(ptr: *const T) -> T;

/// 这是 [`core::ptr::write`] 的实现细节（内部处理方式），不应该
/// 在其他任何地方使用。它为什么存在，请看它的注释。
///
/// 这个intrinsic *只能* 在指针是一个局部变量、并且不带投影（projection，比如在它上面再取字段）时调用，
/// 也就是写成 `write_via_move(ptr, x)`，而不是 `write_via_move(*ptr, x)`；这样
/// 它就自然满足运行时 MIR（编译器内部的一种中间表示）中关于操作数里解引用（deref，通过指针取值）的规则。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn write_via_move<T>(ptr: *mut T, value: T);

/// 返回 'v' 里那个变体（variant，枚举的一种可能取值）对应的判别值（discriminant，用来区分不同变体的编号）；
/// 如果 `T` 没有判别值，就返回 `0`。
///
/// 注意，和大多数intrinsic不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 这个intrinsic的稳定版本是 [`core::mem::discriminant`]。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn discriminant_value<T>(v: &T) -> <T as DiscriminantKind>::Discriminant;

/// Rust 的“try catch”（尝试并捕获）机制，用于栈展开（unwinding，发生 panic 也就是程序报错并中断时，一层层退出函数的过程）。它会调用函数指针 `try_fn`，并把
/// 数据指针 `data` 传给它；如果 `try_fn` 运行期间发生了栈展开，就会调用 `catch_fn`。
/// 如果发生了栈展开并且调用了 `catch_fn`，返回 `true`；否则返回 `false`。
///
/// `catch_fn` 自己不能引发栈展开。
///
/// 第三个参数是一个函数，发生栈展开时（无论是 Rust 的 `panic` 还是来自外部代码的栈展开）会调用它。这个函数接收数据指针，以及一个指针，
/// 这个指针指向被捕获到的异常对象，而异常对象的格式取决于具体的编译目标（target）和
/// 运行时。
///
/// 注意，如果是来自外部代码的栈展开，异常对象里的数据在 Rust 里可能无法
/// 被安全地使用，所以不应该通过标准库直接暴露出来。为了
/// 防止不安全的访问，标准库的实现可以选择中止整个进程，或者给用户
/// 一个不透明（看不到内部内容）的错误类型。
///
/// 想了解更多，请查看编译器的源代码，以及这个intrinsic的稳定版本的文档，稳定版本是
/// `std::panic::catch_unwind`。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn catch_unwind<Data: ptr::Thin>(
    _try_fn: unsafe fn(*mut Data),
    _data: *mut Data,
    _catch_fn: unsafe fn(*mut Data, *mut u8),
) -> bool;

/// 生成一条 `nontemporal`（非临时）存储指令，它提示 CPU（处理器）不要把这些数据留在
/// 缓存里。除了性能上有差别，它和 `ptr.write(val)` 完全等价。
///
/// 并不是所有处理器架构（architecture）都提供这样的操作。例如 x86 就没有：虽然它有 `MOVNT` 指令，
/// 但那个操作 *并不* 等价于 `ptr.write(val)`（`MOVNT` 的写入可以被重新排序，
/// 而普通写入是不允许这样重排的）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn nontemporal_store<T>(ptr: *mut T, val: T);

/// 详情请看 `<*const T>::offset_from` 的文档。
#[rustc_intrinsic_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn ptr_offset_from<T>(ptr: *const T, base: *const T) -> isize;

/// 详情请看 `<*const T>::offset_from_unsigned` 的文档。
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_intrinsic_const_stable_indirect]
pub const unsafe fn ptr_offset_from_unsigned<T>(ptr: *const T, base: *const T) -> usize;

/// 详情请看 `<*const T>::guaranteed_eq` 的文档。
/// 如果无法确定结果，返回 `2`。
/// 如果能保证两个指针相等，返回 `1`。
/// 如果能保证两个指针不相等，返回 `0`。
#[rustc_intrinsic]
#[rustc_nounwind]
#[rustc_do_not_const_check]
#[inline]
#[miri::intrinsic_fallback_is_spec]
pub const fn ptr_guaranteed_cmp<T>(ptr: *const T, other: *const T) -> u8 {
    (ptr == other) as u8
}

/// 判断两个值的原始字节是否相同。
///
/// 这对数组特别有用，因为它允许这样做：直接
/// 比较 `i96`，而不必为 `[6 x i16]` 强行使用 `alloca`（在栈上分配临时空间的指令）。
///
/// 数据长度超过某个由后端（backend，编译器里负责生成机器码的部分）决定的阈值时，它会生成对 `memcmp` 的调用，
/// 就像比较切片是否相等时那样，而不是让生成的代码体积变得非常大。
///
/// 由于它是通过比较底层的字节来工作的，所以实际的 `T`
/// 并不是特别重要。只会用到它的大小和对齐要求（alignment，即内存地址必须是几的倍数），
/// 而任何有效性限制（比如某些取值不合法）都会被忽略，不会被强制检查。
///
/// # <a id="safety"></a>安全要求
///
/// 只要 `*a` 或 `*b` 中有任何一个 *字节* 还没有初始化，调用它就是未定义行为（UB，Rust 不规定会发生什么）。
/// 注意，这个判断标准比只要求 *值* 本身
/// 完全初始化了要更严格：如果 `T` 带有填充（padding，为了对齐而额外占用的字节），调用这个intrinsic就是未定义行为。
///
/// 此外，在编译期（compile-time，也就是编译的时候）求值时，只要有任何一个字节
/// 在 `*a` 或 `*b` 里带有来源信息（provenance，表示它是从哪个指针那里来的），调用它就是未定义行为。
///
/// （实现代码可以根据比较的结果来决定走哪条分支，
/// 而如果比较的任何一个输入是 `undef`，这样做就是未定义行为。）
#[rustc_nounwind]
#[rustc_intrinsic]
#[lang = "raw_eq"]
pub const unsafe fn raw_eq<T>(a: &T, b: &T) -> bool;

/// 按字典序（像查字典时比较单词先后那样，从前往后逐个比较）比较 `[left, left + bytes)` 和 `[right, right + bytes)`，
/// 比较时把字节当作无符号数：`left` 较小时返回负数，所有
/// 字节都相同时返回零，`left` 较大时返回正数。
///
/// `<[u8]>::cmp` 这类功能就是靠它实现的，它通常会被转换成对 `memcmp` 的调用。
///
/// # <a id="safety"></a>安全要求
///
/// `left` 和 `right` 都必须分别[有效][valid]，能够从中读取 `bytes` 个字节。
///
/// 注意，这个要求针对的是整个范围，而不只是到第一个
/// 不相同的字节为止。这样就能采用一次读取一大块数据的优化方式。
///
/// [valid]: crate::ptr#safety
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
#[lang = "compare_bytes"]
pub const unsafe fn compare_bytes(left: *const u8, right: *const u8, bytes: usize) -> i32;

/// 详情请看 [`std::hint::black_box`] 的文档。
///
/// [`std::hint::black_box`]: crate::hint::black_box
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_intrinsic_const_stable_indirect]
pub const fn black_box<T>(dummy: T) -> T;

/// 根据具体情境选择调用哪个函数。
///
/// 如果这个函数是在编译期（compile-time，也就是编译的时候）求值的，那么对
/// 这个intrinsic的调用会被替换成对 `called_in_const` 的调用；否则
/// 它会被替换成对 `called_at_rt` 的调用。
///
/// 调用这个函数是安全的，不过请注意下面关于稳定性的说明。
///
/// # <a id="type-requirements"></a>类型要求
///
/// 这两个函数必须都是函数项（function item，直接写出函数名得到的那种值）。它们不能是函数
/// 指针，也不能是闭包（closure）。第一个函数必须是 `const fn`。
///
/// `arg` 是打包成元组（tuple，把几个值组合在一起）的参数，它会被传给这两个函数中的
/// 那一个函数，因此这两个函数都必须接受同一类型的
/// 参数。两个函数都必须返回 RET。
///
/// # <a id="stability-concerns"></a>稳定性方面的注意事项
///
/// Rust 还没有决定是否允许 `const fn` 自己判断它
/// 是在编译期（compile-time，编译的时候）还是在运行期（runtime，程序运行的时候）执行。因此，只要是在稳定版（stable，正式发布的版本）代码能访问到的地方使用这个
/// intrinsic，最关键的就是：
/// 那个稳定的 `const fn` 在两种
/// 执行方式下的整体行为必须相同。（这里，未定义行为被算作与任何其他行为“相同”，
/// 所以如果这个函数在运行期表现出未定义行为，
/// 那么它在编译期就可以想怎么做就怎么做。）
///
/// 下面这个例子说明了它可能怎样引发问题：
/// ```no_run
/// #![feature(const_eval_select)]
/// #![feature(core_intrinsics)]
/// # #![allow(internal_features)]
/// use std::intrinsics::const_eval_select;
///
/// // Standard library
/// pub const fn inconsistent() -> i32 {
///     fn runtime() -> i32 { 1 }
///     const fn compiletime() -> i32 { 2 }
///
///     // ⚠ This code violates the required equivalence of `compiletime`
///     // and `runtime`.
///     const_eval_select((), compiletime, runtime)
/// }
///
/// // User Crate
/// const X: i32 = inconsistent();
/// let x = inconsistent();
/// assert_eq!(x, X);
/// ```
///
/// 目前，这样的断言总是会成功；在 Rust 做出
/// 别的决定之前，都不应该违反这条原则。
#[rustc_const_unstable(feature = "const_eval_select", issue = "124625")]
#[rustc_intrinsic]
pub const fn const_eval_select<ARG: Tuple, F, G, RET>(
    _arg: ARG,
    _called_in_const: F,
    _called_at_rt: G,
) -> RET
where
    G: FnOnce<ARG, Output = RET>,
    F: const FnOnce<ARG, Output = RET>;

/// 一个宏，用来让调用 const_eval_select 更方便。用法如下：
/// ```rust,ignore (just a macro example)
/// const_eval_select!(
///     @capture { arg1: i32 = some_expr, arg2: T = other_expr } -> U:
///     if const #[attributes_for_const_arm] {
///         // Compile-time code goes here.
///     } else #[attributes_for_runtime_arm] {
///         // Run-time code goes here.
///     }
/// )
/// ```
/// `@capture` 块声明了外围的哪些变量或表达式可以在
/// `if const` 里面使用。
/// 注意，这个 `if` 的两个分支实际上各自会变成一个独立的函数，这正是为什么
/// 这个宏支持为这些函数设置属性。这两个函数都会被标上 `#[inline]`。
///
/// 关于这个intrinsic的规则和要求，请看 [`const_eval_select()`]。
pub(crate) macro const_eval_select {
    (
        @capture$([$($binders:tt)*])? { $($arg:ident : $ty:ty = $val:expr),* $(,)? } $( -> $ret:ty )? :
        if const
            $(#[$compiletime_attr:meta])* $compiletime:block
        else
            $(#[$runtime_attr:meta])* $runtime:block
    ) => {{
        #[inline]
        $(#[$runtime_attr])*
        fn runtime$(<$($binders)*>)?($($arg: $ty),*) $( -> $ret )? {
            $runtime
        }

        #[inline]
        $(#[$compiletime_attr])*
        const fn compiletime$(<$($binders)*>)?($($arg: $ty),*) $( -> $ret )? {
            // Don't warn if one of the arguments is unused.
            $(let _ = $arg;)*

            $compiletime
        }

        const_eval_select(($($val,)*), compiletime, runtime)
    }},
    // We support leaving away the `val` expressions for *all* arguments
    // (but not for *some* arguments, that's too tricky).
    (
        @capture$([$($binders:tt)*])? { $($arg:ident : $ty:ty),* $(,)? } $( -> $ret:ty )? :
        if const
            $(#[$compiletime_attr:meta])* $compiletime:block
        else
            $(#[$runtime_attr:meta])* $runtime:block
    ) => {
        $crate::intrinsics::const_eval_select!(
            @capture$([$($binders)*])? { $($arg : $ty = $arg),* } $(-> $ret)? :
            if const
                $(#[$compiletime_attr])* $compiletime
            else
                $(#[$runtime_attr])* $runtime
        )
    },
}

/// 返回参数的值能否在
/// 编译期被静态地确定（statically known，也就是不用运行程序，编译时就已经知道它的值）。
///
/// 当有一种代码写法能让程序在
/// 某些变量的值已知时跑得 *更快*，但在
/// 一般情况下跑得 *更慢* 时，这个函数就很有用：可以用 `if is_val_statically_known(var)`
/// 来在这两种写法之间做选择。这个 `if` 会被优化掉，
/// 最后只留下想要的那条分支。
///
/// 正式地说（按语言的规则来说），这个函数会不确定地（non-deterministically，结果不固定）返回 `true`
/// 或 `false`，调用者必须保证在这两种情况下程序的行为都是健全的（sound，不会出问题）。
/// 换句话说，下面的代码有 *未定义行为*（Undefined Behavior，Rust 不规定会发生什么）：
///
/// ```no_run
/// #![feature(core_intrinsics)]
/// # #![allow(internal_features)]
/// use std::hint::unreachable_unchecked;
/// use std::intrinsics::is_val_statically_known;
///
/// if !is_val_statically_known(0) { unsafe { unreachable_unchecked(); } }
/// ```
///
/// 这也意味着下面这段代码的行为是未指定的（unspecified，Rust 不保证它具体会怎样）；它
/// 可能会引发 panic（程序报错并中断），也可能不会：
///
/// ```no_run
/// #![feature(core_intrinsics)]
/// # #![allow(internal_features)]
/// use std::intrinsics::is_val_statically_known;
///
/// assert_eq!(is_val_statically_known(0), is_val_statically_known(0));
/// ```
///
/// 不安全代码（unsafe code）永远不能依赖 `is_val_statically_known` 返回某个
/// 特定的值。不过，编译器通常会做到：只有当参数的值确实已知时，才让
/// 它返回 `true`。
///
/// # <a id="type-requirements"></a>类型要求
///
/// `T` 必须是 `bool`、`char`、基本数值类型（例如 `f32`，
/// 但不包括 `NonZeroISize`），或者是任意细指针（thin pointer，不带额外元数据的指针，例如 `*mut String`）。
/// 其他任何参数类型 *可能* 会导致编译错误。
///
/// ## <a id="pointers"></a>指针
///
/// 当输入是指针时，只会考虑指针本身，
/// 它指向的东西（pointee）没有任何影响。目前，下面这几个函数的
/// 行为完全相同：
///
/// ```
/// #![feature(core_intrinsics)]
/// # #![allow(internal_features)]
/// use std::intrinsics::is_val_statically_known;
///
/// fn foo(x: &i32) -> bool {
///     is_val_statically_known(x)
/// }
///
/// fn bar(x: &i32) -> bool {
///     is_val_statically_known(
///         (x as *const i32).addr()
///     )
/// }
/// # _ = foo(&5_i32);
/// # _ = bar(&5_i32);
/// ```
#[rustc_const_stable_indirect]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn is_val_statically_known<T: Copy>(_arg: T) -> bool {
    false
}

/// 交换单个值：两块内存互不重叠，并且是 *有类型* 的交换。
///
/// 代码生成后端（codegen backend，编译器里负责生成机器码的部分）在下面这种情况下会把它换成更好的实现：
/// `T` 是简单的类型，可以作为立即数（immediate，直接写在指令里的常数）来加载和存储。
///
/// 这个intrinsic的稳定形式是 [`core::mem::swap`]。
///
/// # <a id="safety"></a>安全要求
/// 如果违反了下面任何一条，行为就是未定义的：
///
/// * `x` 和 `y` 都必须[有效][valid]，既可读又可写。
///
/// * `x` 和 `y` 都必须正确对齐。
///
/// * 从 `x` 开始的那块内存区域 *不能* 与从
///   `y` 开始的那块内存区域重叠。
///
/// * `x` 和 `y` 所指向的内存中都必须存有类型为 `T` 的值。
///
/// [valid]: crate::ptr#safety
#[rustc_nounwind]
#[inline]
#[rustc_intrinsic]
pub const unsafe fn typed_swap_nonoverlapping<T>(x: *mut T, y: *mut T) {
    // SAFETY: The caller provided single non-overlapping items behind
    // pointers, so swapping them with `count: 1` is fine.
    unsafe { ptr::swap_nonoverlapping(x, y, 1) };
}

/// 返回我们是否应该在运行期做一些未定义行为（UB）检查。它最终会求值成
/// `cfg!(ub_checks)`，但当混用了用不同标志构建的 crate（代码包）时，它的行为和 `cfg!` 不同：
/// 如果这个 crate 启用了 UB 检查，或者带有 `#[rustc_preserve_ub_checks]`
/// 属性，求值会推迟到单态化（monomorphization，把泛型代码变成针对具体类型的代码的步骤）时进行（或者推迟到这次调用被内联到
/// 一个不再继续推迟求值的 crate 时）；否则求值可以在任何时候进行。
///
/// 这里最常见的情况是：一个开启了 ub_checks 构建的用户程序，链接到了随编译器分发的
/// sysroot（随编译器分发的标准库等组件所在的目录）上；这个 sysroot 构建时没有开启 ub_checks，但带有 `#[rustc_preserve_ub_checks]` 属性。
/// 对于在用户 crate（代码包）里进行单态化（monomorphization，把泛型代码变成针对具体类型的代码的步骤）的代码（也就是泛型函数，以及带有
/// `#[inline]` 的函数），用 `ub_checks()` 而不是 `cfg!(ub_checks)` 来决定是否启用断言（assertion，检查某个条件、不满足就报错的语句），意味着：
/// 只要 *用户 crate* 开启了 UB 检查，断言就会被启用。不过，如果
/// 用户关闭了 UB 检查，这些检查仍然会被优化掉。这个intrinsic
/// 主要被 [`core::ub_checks::assert_unsafe_precondition`] 使用。
///
/// # <a id="consteval"></a>编译期求值
///
/// 在编译期求值（consteval）时，这个函数目前返回 `true`。这是因为 `ub_checks`
/// 这个配置项的值在不同的 crate 里可能不一样，但我们需要这个函数在编译期求值时总是返回同一个
/// 值，以免出现不健全（unsound，可能让程序出错或产生安全问题）的情况。
#[inline(always)]
#[rustc_intrinsic]
pub const fn ub_checks() -> bool {
    cfg!(ub_checks)
}

/// 返回我们是否应该在运行期做一些溢出检查（overflow checking，检查计算结果是否超出了类型能表示的范围）。它最终会求值成
/// `cfg!(overflow_checks)`，但当混用了用不同标志构建的 crate（代码包）时，它的行为和 `cfg!` 不同：
/// 如果这个 crate 启用了溢出检查，或者带有 `#[rustc_inherit_overflow_checks]`
/// 属性，求值会推迟到单态化（monomorphization，把泛型代码变成针对具体类型的代码的步骤）时进行（或者推迟到这次调用被内联到
/// 一个不再继续推迟求值的 crate 时）；否则求值可以在任何时候进行。
///
/// 这里最常见的情况是：一个开启了 overflow_checks 构建的用户程序，链接到了随编译器分发的
/// sysroot（随编译器分发的标准库等组件所在的目录）上；这个 sysroot 构建时没有开启 overflow_checks，但带有 `#[rustc_inherit_overflow_checks]` 属性。
/// 对于在用户 crate 里进行单态化的代码（也就是泛型函数，以及带有
/// `#[inline]` 的函数），用 `overflow_checks()` 而不是 `cfg!(overflow_checks)` 来决定是否启用断言（assertion，检查某个条件、不满足就报错的语句），意味着：
/// 只要 *用户 crate* 开启了溢出检查，断言就会被启用。不过，如果
/// 用户关闭了溢出检查，这些检查仍然会被优化掉。
///
/// # <a id="consteval"></a>编译期求值
///
/// 在编译期求值（consteval）时，这个函数目前返回 `true`。这是因为 `overflow_checks`
/// 这个配置项的值在不同的 crate 里可能不一样，但我们需要这个函数在编译期求值时总是返回同一个
/// 值，以免出现不健全（unsound，可能让程序出错或产生安全问题）的情况。
#[inline(always)]
#[rustc_intrinsic]
pub const fn overflow_checks() -> bool {
    cfg!(overflow_checks)
}

/// 创建一个新的抽象分配（abstract allocation，在逻辑上单独划分出来的一块内存），作为 `ptr` 所指向的那块分配的子分配。
/// 返回的指针和 `ptr` 的地址相同，但它的来源信息（provenance，记录这个指针是从哪块内存来的）
/// 属于这个新的分配。新的分配是未初始化的，
/// 除非设置了 `zeroed`，那样它会被全部填成零。
/// 父分配（parent allocation，也就是上面那块分配）中对应的那块内存区域，
/// 只要这个抽象分配还存在，就不可以访问。
///
/// # <a id="safety"></a>安全要求
/// 调用者必须保证：
///
/// - `ptr` 参数必须是一个指针，指向某个仍然存活（live，还没有被释放）的内存分配。
/// - 它必须可以解引用（dereferenceable，也就是可以从中读取）`size` 个字节，并且按照 `align` 对齐。
/// - `size` 参数必须不为零。
/// - `align` 参数必须是 2 的幂。
/// - 如果 `zeroed` 为 true，`ptr` 所指向的内存必须已经全部是零。
#[rustc_intrinsic]
pub const unsafe fn abstract_allocator_child_alloc(
    ptr: *mut u8,
    size: usize,
    align: usize,
    zeroed: bool,
) -> *mut u8 {
    // Miri overrides this function. Runtime code just returns the `ptr` argument for now.
    ptr
}
/// 销毁一个抽象子分配。返回的指针具有相同的
/// 地址（与 `ptr` 一样），但它的来源信息（provenance，记录这个指针是从哪块内存来的）属于父分配，也就是这个
/// 抽象分配所指向的那块分配。这样一来，
/// 父分配中对应的那部分内存就又可以访问了。之前
/// 被这个自定义分配覆盖的那些字节，现在全都处于未初始化状态。
/// 以后再用这个子分配的来源信息去访问它们，就是未定义行为（UB）。
///
/// # <a id="safety"></a>安全要求
/// 调用者必须保证：
///
/// - `ptr` 参数是一个指针，指向某个仍然存活（live，还没有被释放）的内存分配，并且这块分配是由 `abstract_allocator_child_alloc` 创建的。
/// - `size` 和 `align` 要与当初传给 `abstract_allocator_child_alloc` 的值一致。
#[rustc_intrinsic]
pub const unsafe fn abstract_allocator_child_dealloc(
    ptr: *mut u8,
    size: usize,
    align: usize,
) -> *mut u8 {
    // Miri overrides this function. Runtime code just returns the `ptr` argument for now.
    ptr
}

/// 在编译期分配一块内存。
/// 在运行期，它只是返回一个空指针（null pointer，这是分配失败时通常返回的值）。
///
/// # <a id="safety"></a>安全要求
///
/// - `align` 参数必须是 2 的幂。
///    - 在编译期，如果违反这条约束，就会出现编译错误。
///    - 在运行时，不会检查这一点。
#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
#[rustc_nounwind]
#[rustc_intrinsic]
#[miri::intrinsic_fallback_is_spec]
pub const unsafe fn const_allocate(_size: usize, _align: usize) -> *mut u8 {
    // const eval overrides this function, but runtime code for now just returns null pointers.
    // See <https://github.com/rust-lang/rust/issues/93935>.
    crate::ptr::null_mut()
}

/// 释放在编译时由 `intrinsics::const_allocate` 分配的内存。
/// 在运行时，它什么也不做。
///
/// # <a id="safety"></a>安全要求
///
/// - `align` 参数必须是 2 的幂。
///    - 在编译时，如果违反了这条要求，就会出现编译错误。
///    - 在运行时，不会检查这一点。
/// - 如果 `ptr` 是在另一个 const（常量）里创建的，这个内在函数（intrinsic，由编译器直接实现的函数）不会释放它。
/// - 如果 `ptr` 指向一个局部变量，这个intrinsic也不会释放它。
#[rustc_const_unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_nounwind]
#[rustc_intrinsic]
#[miri::intrinsic_fallback_is_spec]
pub const unsafe fn const_deallocate(_ptr: *mut u8, _size: usize, _align: usize) {
    // Runtime NOP
}

/// 把这个指针所指向的那块已分配的内存，转换成不可变的全局内存。
///
/// 这个指针必须指向一块在堆（按需申请内存的区域）上分配的内存的起始位置。
/// 这个操作只在编译时有意义。在运行时，它什么也不做。
#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
#[rustc_nounwind]
#[rustc_intrinsic]
#[miri::intrinsic_fallback_is_spec]
pub const unsafe fn const_make_global(ptr: *mut u8) -> *const u8 {
    // const eval overrides this function; at runtime, it is a NOP.
    ptr
}

/// 检查前置条件 `cond`（执行之前必须成立的条件）是否已经满足。
///
/// 默认情况下，如果启用了 `contract_checks`，那么当条件
/// 返回 false 时，它就会引发 panic（程序报错并中止当前操作），而且不进行栈展开（发生 panic 后逐层退出函数并清理）。
///
/// 注意，在常量求值（在编译时直接算出值的阶段）期间，这个函数是空操作（什么都不做）。
#[unstable(feature = "contracts_internals", issue = "128044")]
// Calls to this function get inserted by an AST expansion pass, which uses the equivalent of
// `#[allow_internal_unstable]` to allow using `contracts_internals` functions. Const-checking
// doesn't honor `#[allow_internal_unstable]`, so for the const feature gate we use the user-facing
// `contracts` feature rather than the perma-unstable `contracts_internals`
#[rustc_const_unstable(feature = "contracts", issue = "128044")]
#[lang = "contract_check_requires"]
#[rustc_intrinsic]
pub const fn contract_check_requires<C: Fn() -> bool + Copy>(cond: C) {
    const_eval_select!(
        @capture[C: Fn() -> bool + Copy] { cond: C } :
        if const {
                // Do nothing
        } else {
            if !cond() {
                // Emit no unwind panic in case this was a safety requirement.
                crate::panicking::panic_nounwind("failed requires check");
            }
        }
    )
}

/// 检查后置条件 `cond`（执行之后必须成立的条件）是否已经满足。
///
/// 默认情况下，如果启用了 `contract_checks`，那么当条件
/// 返回 false 时，它就会引发 panic（程序报错并中止当前操作），而且不进行栈展开（发生 panic 后逐层退出函数并清理）。
///
/// 如果 `cond` 是 `None`，就不做任何后置条件检查。
///
/// 注意，在常量求值（在编译时直接算出值的阶段）期间，这个函数是空操作（什么都不做）。
#[unstable(feature = "contracts_internals", issue = "128044")]
// Similar to `contract_check_requires`, we need to use the user-facing
// `contracts` feature rather than the perma-unstable `contracts_internals`.
// Const-checking doesn't honor allow_internal_unstable logic used by contract expansion.
#[rustc_const_unstable(feature = "contracts", issue = "128044")]
#[lang = "contract_check_ensures"]
#[rustc_intrinsic]
pub const fn contract_check_ensures<C: Fn(&Ret) -> bool + Copy, Ret>(
    cond: Option<C>,
    ret: Ret,
) -> Ret {
    const_eval_select!(
        @capture[C: Fn(&Ret) -> bool + Copy, Ret] { cond: Option<C>, ret: Ret } -> Ret :
        if const {
            // Do nothing
            ret
        } else {
            if let crate::option::Option::Some(cond) = cond && !cond(&ret) {
                // Emit no unwind panic in case this was a safety requirement.
                crate::panicking::panic_nounwind("failed ensures check");
            }
            ret
        }
    )
}

/// 返回 `ptr` 所指向的虚表（vtable，一种记录类型大小、对齐方式等信息的表）中存放的大小。
///
/// # <a id="safety"></a>安全要求
///
/// `ptr` 必须指向一个虚表。
#[rustc_nounwind]
#[rustc_intrinsic]
pub unsafe fn vtable_size(ptr: *const ()) -> usize;

/// 返回 `ptr` 所指向的虚表（vtable，一种记录类型大小、对齐方式等信息的表）中存放的对齐值。
///
/// # <a id="safety"></a>安全要求
///
/// `ptr` 必须指向一个虚表。
#[rustc_nounwind]
#[rustc_intrinsic]
pub unsafe fn vtable_align(ptr: *const ()) -> usize;

/// 一个类型的大小，以字节为单位。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 更具体地说，它是同类型的相邻两个元素之间相距的字节数，
/// 其中算上了为了对齐而填充的字节。
///
/// 注意，和大多数intrinsic不同，它只能在编译时调用，
/// 因为后端（编译器里负责生成机器码的部分）没有为它提供实现。唯一的调用者（也就是它
/// 稳定后的对应函数）把这个intrinsic的调用包在一个 `const` 块里，这样
/// 后端只会看到一个已经算出结果的常量。
///
/// 这个intrinsic的稳定版本是 [`core::mem::size_of`]。
#[rustc_nounwind]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_intrinsic]
#[rustc_comptime]
pub fn size_of<T>() -> usize;

/// 一个类型的最低对齐要求（起始地址必须是某个数的倍数）。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 注意，和大多数intrinsic不同，它只能在编译时调用，
/// 因为后端（编译器里负责生成机器码的部分）没有为它提供实现。唯一的调用者（也就是它
/// 稳定后的对应函数）把这个intrinsic的调用包在一个 `const` 块里，这样
/// 后端只会看到一个已经算出结果的常量。
///
/// 这个intrinsic的稳定版本是 [`core::mem::align_of`]。
#[rustc_nounwind]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_intrinsic]
#[rustc_comptime]
pub fn align_of<T>() -> usize;

/// 一个字段在所属类型内部的偏移量（从类型的开头算起，隔了多少字节）。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 这个intrinsic只能在编译时求值，并且应该只出现在
/// 常量或内联 const 块（可以直接写在表达式中间的 const 块）里。
///
/// 这个intrinsic的稳定版本是 [`core::mem::offset_of`]。
/// 这个intrinsic同时还是一个语言项（lang item，编译器内部专门识别的特殊项），这样 `offset_of!` 才能展开成对它的调用。
#[rustc_nounwind]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_intrinsic]
#[lang = "offset_of"]
#[rustc_comptime]
pub fn offset_of<T: PointeeSized>(variant: u32, field: u32) -> usize;

/// 通过代表某个字段的类型，查询这个字段的偏移量。
///
/// 返回由 `F` 所代表的字段的偏移量。这个函数的作用基本上和
/// [`offset_of`] 内在函数（intrinsic，由编译器直接实现的函数）相同，只不过它要求用一个泛型类型（当作参数传进来的类型）来表示字段，而不是
/// 用变体（enum 的某一种取值）序号和字段序号。它也是一个安全的intrinsic，并且只能在
/// 编译时求值，所以它应该只出现在常量或内联 const 块（可以直接写在表达式中间的 const 块）里。
///
/// 应该不需要手动调用这个intrinsic，因为它的值被用来定义
/// [`Field::OFFSET`](crate::field::Field::OFFSET)，而后者是可以公开访问的。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn field_offset<F: crate::field::Field>() -> usize;

/// 返回类型 `T` 的变体（enum 的某一种取值）个数，结果会转换成 `usize`；
/// 如果 `T` 没有任何变体，就返回 `0`。无值变体（uninhabited，不可能存在任何值的变体）也会被计入。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，它只能在编译时调用，
/// 因为后端（编译器里负责生成机器码的部分）没有为它提供实现。唯一的调用者（也就是它
/// 稳定后的对应函数）把这个intrinsic的调用包在一个 `const` 块里，这样
/// 后端只会看到一个已经算出结果的常量。
///
/// 这个intrinsic的公开版本是 [`core::mem::variant_count`]。
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_comptime]
pub fn variant_count<T>() -> usize;

/// 被引用的值的大小，以字节为单位。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）的稳定版本是 [`core::mem::size_of_val`]。
///
/// # <a id="safety"></a>安全要求
///
/// 安全条件请见 [`core::mem::size_of_val_raw`]。
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_intrinsic_const_stable_indirect]
pub const unsafe fn size_of_val<T: ?Sized>(ptr: *const T) -> usize;

/// 被引用的值所要求的对齐值。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）的稳定版本是 [`core::mem::align_of_val`]。
///
/// # <a id="safety"></a>安全要求
///
/// 安全条件请见 [`core::mem::align_of_val_raw`]。
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_intrinsic_const_stable_indirect]
pub const unsafe fn align_of_val<T: ?Sized>(ptr: *const T) -> usize;

/// 得到一个静态字符串切片（程序运行期间一直有效的一段文字），里面是某个类型的名字。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，它只能在编译时调用，
/// 因为后端（编译器里负责生成机器码的部分）没有为它提供实现。唯一的调用者（也就是它
/// 稳定后的对应函数）把这个intrinsic的调用包在一个 `const` 块里，这样
/// 后端只会看到一个已经算出结果的常量。
///
/// 这个intrinsic的稳定版本是 [`core::any::type_name`]。
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_name<T: ?Sized>() -> &'static str;

/// 在 MIR（编译器内部使用的一种中间代码）里，它会被下降（lower，改写成更底层的代码）成 `Rvalue::Aggregate`，并带上 `AggregateKind::RawPtr`。
///
/// 用它来实现 `slice::from_raw_parts_mut` 和
/// `ptr::from_raw_parts` 这样的函数，所用的方式不会妨碍编译器
/// 改变指针可能采用的布局（数据在内存里的排列方式）。
#[rustc_nounwind]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_intrinsic]
pub const fn aggregate_raw_ptr<P: bounds::BuiltinDeref, D, M>(data: D, meta: M) -> P
where
    <P as bounds::BuiltinDeref>::Pointee: ptr::Pointee<Metadata = M>;

/// 在 MIR（编译器内部使用的一种中间代码）里，它会被下降（lower，改写成更底层的代码）成 `Rvalue::UnaryOp`，并带上 `UnOp::PtrMetadata`。
///
/// 它用来实现 `ptr::metadata` 这样的函数。
#[rustc_nounwind]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_intrinsic]
pub const fn ptr_metadata<P: ptr::Pointee<Metadata = M> + PointeeSized, M>(ptr: *const P) -> M;

/// 这是指向 [`ptr::copy_nonoverlapping`] 的一个别名，它是在无意之间变成稳定接口的；请改用后者。
// Note (intentionally not in the doc comment): `ptr::copy_nonoverlapping` adds some extra
// debug assertions; if you are writing compiler tests or code inside the standard library
// that wants to avoid those debug assertions, directly call this intrinsic instead.
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_allowed_through_unstable_modules(
    message = "import this function via the `ptr` module instead",
    module = "ptr"
)]
#[rustc_const_stable(feature = "const_intrinsic_copy", since = "1.83.0")]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn copy_nonoverlapping<T>(src: *const T, dst: *mut T, count: usize);

/// 这是指向 [`ptr::copy`] 的一个别名，它是在无意之间变成稳定接口的；请改用后者。
// Note (intentionally not in the doc comment): `ptr::copy` adds some extra
// debug assertions; if you are writing compiler tests or code inside the standard library
// that wants to avoid those debug assertions, directly call this intrinsic instead.
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_allowed_through_unstable_modules(
    message = "import this function via the `ptr` module instead",
    module = "ptr"
)]
#[rustc_const_stable(feature = "const_intrinsic_copy", since = "1.83.0")]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn copy<T>(src: *const T, dst: *mut T, count: usize);

/// 这是指向 [`ptr::write_bytes`] 的一个别名，它是在无意之间变成稳定接口的；请改用后者。
// Note (intentionally not in the doc comment): `ptr::write_bytes` adds some extra
// debug assertions; if you are writing compiler tests or code inside the standard library
// that wants to avoid those debug assertions, directly call this intrinsic instead.
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_allowed_through_unstable_modules(
    message = "import this function via the `ptr` module instead",
    module = "ptr"
)]
#[rustc_const_stable(feature = "const_intrinsic_copy", since = "1.83.0")]
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn write_bytes<T>(dst: *mut T, val: u8, count: usize);

/// 返回两个浮点数中较小的那个，并忽略 NaN（Not a Number，表示“不是有效数字”的特殊值）。
///
/// 它的行为和 IEEE 754-2019（一种浮点数标准）里的 minimumNumber（取最小数的操作）一样，*除了*一点：它不会确定地排列带符号的
/// 零（+0 和 -0）的先后顺序。具体来说：
/// 如果两个参数中有一个是 NaN（quiet 或 signaling，即静默 NaN 或会发出信号的 NaN），就返回另一个参数。如果
/// 两个参数都是 NaN，就返回 NaN。如果两个输入比较下来相等（比如 `+0.0`
/// 和 `-0.0` 的情况），那么返回哪一个是不确定的。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 这个intrinsic的稳定版本可以在浮点原始类型（Rust 自带的基本浮点数类型）上通过
/// `min` 方法使用。例如 [`f32::min`]。
#[rustc_nounwind]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_intrinsic]
#[rustc_do_not_const_check]
pub const fn minimum_number_nsz<T: bounds::FloatPrimitive>(x: T, y: T) -> T {
    if x.is_nan() || y <= x {
        y
    } else {
        // Either y > x or y is a NaN.
        x
    }
}

/// 返回两个浮点数中较大的那个，并忽略 NaN（Not a Number，表示“不是有效数字”的特殊值）。
///
/// 它的行为和 IEEE 754-2019（一种浮点数标准）里的 maximumNumber（取最大数的操作）一样，*除了*一点：它不会确定地排列带符号的
/// 零（+0 和 -0）的先后顺序。具体来说：
/// 如果两个参数中有一个是 NaN（quiet 或 signaling，即静默 NaN 或会发出信号的 NaN），就返回另一个参数。如果
/// 两个参数都是 NaN，就返回 NaN。如果两个输入比较下来相等（比如 `+0.0`
/// 和 `-0.0` 的情况），那么返回哪一个是不确定的。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
///
/// 这个intrinsic的稳定版本可以在浮点原始类型（Rust 自带的基本浮点数类型）上通过
/// `max` 方法使用。例如 [`f32::max`]。
#[rustc_nounwind]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_intrinsic]
#[rustc_do_not_const_check]
pub const fn maximum_number_nsz<T: bounds::FloatPrimitive>(x: T, y: T) -> T {
    if x.is_nan() || y >= x {
        y
    } else {
        // Either y < x or y is a NaN.
        x
    }
}

/// 返回两个浮点数中较小的那个，并传播 NaN（Not a Number，表示“不是有效数字”的特殊值）。
///
/// 它的行为和 IEEE 754-2019（一种浮点数标准）里的 minimum（取最小数的操作）一样。具体来说：
/// 如果两个参数中有一个是 NaN，就会按通常的 NaN 传播（propagation，让 NaN 作为结果传出去）规则返回一个 NaN。
/// 在这个操作中，-0.0 被认为严格小于 +0.0。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
#[rustc_nounwind]
#[rustc_const_unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_intrinsic]
#[rustc_do_not_const_check]
pub const fn minimum<T: bounds::FloatPrimitive>(x: T, y: T) -> T {
    if x < y {
        x
    } else if y < x {
        y
    } else if x == y {
        if x.is_sign_negative() && y.is_sign_positive() { x } else { y }
    } else {
        // At least one input is NaN. Use `+` to perform NaN propagation and quieting.
        x + y
    }
}

/// 返回两个浮点数中较大的那个，并传播 NaN（Not a Number，表示“不是有效数字”的特殊值）。
///
/// 它的行为和 IEEE 754-2019（一种浮点数标准）里的 maximum（取最大数的操作）一样。具体来说：
/// 如果两个参数中有一个是 NaN，就会按通常的 NaN 传播（propagation，让 NaN 作为结果传出去）规则返回一个 NaN。
/// 在这个操作中，-0.0 被认为严格小于 +0.0。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，调用它是安全的；
/// 它不需要放在 `unsafe` 块里。
/// 因此，具体实现不能要求用户去维持
/// 任何安全不变量（为了安全必须始终满足的条件）。
#[rustc_nounwind]
#[rustc_const_unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_intrinsic]
#[rustc_do_not_const_check]
pub const fn maximum<T: bounds::FloatPrimitive>(x: T, y: T) -> T {
    if x > y {
        x
    } else if y > x {
        y
    } else if x == y {
        if x.is_sign_positive() && y.is_sign_negative() { x } else { y }
    } else {
        // At least one input is NaN. Use `+` to perform NaN propagation and quieting.
        x + y
    }
}

/// 返回一个浮点数的绝对值。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）的稳定版本可以在浮点
/// 原始类型（Rust 自带的基本浮点数类型）上通过 `abs` 方法使用。例如 [`f32::abs`]。
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_do_not_const_check] // Use built-in impl to avoid const-checks in the fallback body.
#[miri::intrinsic_fallback_is_spec]
pub const fn fabs<T: bounds::FloatPrimitive>(x: T) -> T {
    T::from_bits(x.to_bits() & !T::SIGN_MASK)
}

/// 对浮点数做这样的操作：把 `y` 的符号复制给 `x`。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）的稳定版本可以在浮点
/// 原始类型（Rust 自带的基本浮点数类型）上通过 `copysign` 方法使用。例如 [`f32::copysign`]。
#[inline]
#[rustc_nounwind]
#[rustc_intrinsic_const_stable_indirect]
#[rustc_intrinsic]
#[rustc_do_not_const_check]
#[miri::intrinsic_fallback_is_spec]
pub const fn copysign<T: bounds::FloatPrimitive>(x: T, y: T) -> T {
    T::from_bits((x.to_bits() & !T::SIGN_MASK) | (y.to_bits() & T::SIGN_MASK))
}

/// 使用 Enzyme 生成 LLVM 函数体，用来对 `f` 做自动微分（automatic differentiation，让程序自动算出导数），
/// 其中 `df` 是导函数（求导之后得到的函数），`args` 是传给它的参数。
///
/// 内部会用它作为 `df` 的函数体，这是在展开 `#[autodiff_forward]`
/// 和 `#[autodiff_reverse]` 属性宏（attribute macro，写在 # 后面的方括号里、由编译器先展开的宏）时做的。
///
/// 类型参数：
/// - `F`：要求导的原始函数。必须是一个函数项（function item，也就是直接写出函数名所得到的值）。
/// - `G`：导函数。必须是一个函数项。
/// - `T`：传给 `df` 的参数组成的元组（tuple，把多个值打包成一个值）。
/// - `R`：导函数的返回类型。
///
/// 下面的例子展示了在宏展开的过程中，`autodiff` intrinsic是用在哪里：
///
/// ```rust,ignore (macro example)
/// #[autodiff_forward(df1, Dual, Const, Dual)]
/// pub fn f1(x: &[f64], y: f64) -> f64 {
///     unimplemented!()
/// }
/// ```
///
/// 会展开成：
///
/// ```rust,ignore (macro example)
/// #[inline(never)]
/// pub fn f1(x: &[f64], y: f64) -> f64 {
///     ::core::panicking::panic("not implemented")
/// }
/// #[rustc_autodiff(Forward, 1, Dual, Const, Dual)]
/// pub fn df1(x: &[f64], bx_0: &[f64], y: f64) -> (f64, f64) {
///     ::core::intrinsics::autodiff(f1::<>, df1::<>, (x, bx_0, y))
/// }
/// ```
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn autodiff<F, G, T: crate::marker::Tuple, R>(f: F, df: G, args: T) -> R;

/// 生成一个包装函数（wrapper，内部只负责转去调用别的函数）的 LLVM 函数体，用来把 `f` 这个核函数（kernel，交给别的设备去执行的函数）卸载（offload，把计算任务交给别的设备去运行）。
///
/// 类型参数：
/// - `F`：要卸载的核函数。必须是一个函数项（function item，也就是直接写出函数名所得到的值）。
/// - `T`：传给 `f` 的参数组成的元组（tuple，把多个值打包成一个值）。
/// - `R`：核函数的返回类型。
///
/// 参数：
/// - `f`：要卸载的核函数。
/// - `workgroup_dim`：一个三维尺寸，指定要启动多少个工作组（workgroup，一起执行的一组线程）。
/// - `thread_dim`：一个三维尺寸，指定每个工作组里有多少个线程（程序里独立运行的一条执行流程）。
/// - `dyn_cache`：要为核函数申请多少动态共享内存（dynamic shared memory）。
/// - `device_id`：要把计算卸载到哪个设备。用 `-1` 表示选择默认设备。
/// - `args`：转发给 `f` 的参数组成的元组。
///
/// 用法示例（伪代码，也就是示意用的、不一定能直接运行的代码）：
///
/// ```rust,ignore (pseudocode)
/// fn kernel(x: *mut [f64; 128]) {
///     core::intrinsics::offload(kernel_1, [256, 1, 1], [32, 1, 1], 0, -1, (x,))
/// }
///
/// #[cfg(target_os = "linux")]
/// extern "C" {
///     pub fn kernel_1(array_b: *mut [f64; 128]);
/// }
///
/// #[cfg(not(target_os = "linux"))]
/// #[rustc_offload_kernel]
/// extern "gpu-kernel" fn kernel_1(x: *mut [f64; 128]) {
///     unsafe { (*x)[0] = 21.0 };
/// }
/// ```
///
/// 供参考，可以看 Clang 文档里关于卸载（offloading）的说明：
/// <https://clang.llvm.org/docs/OffloadingDesign.html>。
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn offload<F, T: crate::marker::Tuple, R>(
    f: F,
    workgroup_dim: [u32; 3],
    thread_dim: [u32; 3],
    dyn_cache: u32,
    device_id: i32,
    args: T,
) -> R;

/// 返回系统上可用的卸载设备（offload device）数量。
///
/// 可以用它来查明哪些 `device_id` 值是可以传给
/// [`offload`] 的有效值。设备的编号从 `0` 开始，到返回值减一为止。
///
/// 如果没有可用于卸载的设备，就返回 `0`。
#[rustc_nounwind]
#[rustc_intrinsic]
pub const fn offload_get_num_devices() -> i32;

/// 告诉 Miri（Rust 的解释器，用来检查未定义行为）：某个指针肯定具有某个对齐值。
#[cfg(miri)]
#[rustc_allow_const_fn_unstable(const_eval_select)]
pub(crate) const fn miri_promise_symbolic_alignment(ptr: *const (), align: usize) {
    unsafe extern "Rust" {
        /// 由 Miri 提供的外部函数（extern function），用来承诺某个指针已经正确对齐，以便进行
        /// “符号化”（symbolic）的对齐检查。如果这个指针实际上并没有对齐，或者 `align`
        /// 不是 2 的幂，它就会失败。当对齐检查采用具体（concrete）方式时（这是默认情况），它没有任何效果。
        fn miri_promise_symbolic_alignment(ptr: *const (), align: usize);
    }

    const_eval_select!(
        @capture { ptr: *const (), align: usize}:
        if const {
            // Do nothing.
        } else {
            // SAFETY: this call is always safe.
            unsafe {
                miri_promise_symbolic_alignment(ptr, align);
            }
        }
    )
}

/// 从 `va_list`（可变参数列表）`ap` 里读取一个类型为 `T` 的参数，并把
/// `ap` 所指向的参数往后推进一个。
///
/// # <a id="safety"></a>安全要求
///
/// 只有在满足下列条件时，调用这个函数才是健全（sound，不会导致未定义行为）的：
///
/// - 还有下一个可变参数可用。
/// - 下一个参数的类型必须和类型 `T` ABI 兼容（ABI 是程序在机器层面的调用规则，兼容表示能按同样的方式传递）。
/// - 下一个参数必须持有一个类型为 `T`、已经正确初始化的值。
///
/// 如果用了不兼容的类型或无效的值来调用这个函数，或者在
/// 已经没有更多可变参数的时候调用它，都是不健全的（可能导致未定义行为）。
///
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn va_arg<T: VaArgSafe>(ap: &mut VaList<'_>) -> T;

/// 复制一份可变参数列表。返回的列表一开始和
/// `src` 里的那个列表处在同一个位置，但之后可以各自独立地往后推进。
///
/// 代码生成后端（codegen backend，编译器里负责生成机器码的部分）不应该为这个内在函数（intrinsic，由编译器直接实现的函数）定制特殊行为，而应该始终使用
/// 这个后备实现（fallback，兜底用的通用做法）。这个intrinsic*不*对应 LLVM 的 `va_copy` intrinsic。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）的存在，只是为了给 Miri 和常量求值（在编译时直接算出值的阶段）提供一个钩子（hook，让它们接手处理的地方），用来检测
/// 可变参数列表被错误使用时出现的未定义行为（UB，即 Rust 不规定会发生什么）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const fn va_copy<'f>(src: &VaList<'f>) -> VaList<'f> {
    // This fallback body exploits the fact that our codegen backends all just use
    // a plain memcpy to duplicate VaList. This assumption is wrong for Miri.
    assert!(!cfg!(miri), "fallback body is incorrect under Miri");

    src.duplicate()
}

/// 销毁可变参数列表 `ap`，这个列表之前已经用 `va_start`（它来自对
/// `...` 的脱糖（把简写展开成基本写法））或 `va_copy` 完成了初始化。
///
/// 代码生成后端（编译器里负责生成机器码的部分）不应该为这个内在函数（intrinsic，由编译器直接实现的函数）提供自定义的实现。这个
/// intrinsic*不*对应 LLVM 的 `va_end` intrinsic。
///
/// 在目前所有的目标平台上，这个函数都是空操作（什么都不做），但它是提供给常量求值的一个钩子（hook，让常量求值接手处理的地方），用来
/// 检测可变参数列表被错误使用时的未定义行为（UB，即 Rust 不规定会发生什么）。
///
/// # <a id="safety"></a>安全要求
///
/// 这次调用之后，不能再通过 `ap` 访问可变参数。
///
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn va_end(ap: &mut VaList<'_>) {
    /* deliberately does nothing */
}

/// 以尽力而为的方式返回调用者函数的返回地址（按内联（inlining，编译器把函数调用直接替换成函数体的优化）之后的情况算）；如果当前的后端不支持，就返回一个空指针。
/// 返回的值是否准确，只取决于实现质量的高低，但对返回值并没有
/// 任何硬性保证：从形式上讲，这个内在函数（intrinsic，由编译器直接实现的函数）是不确定地（non-deterministically，每次结果可能不同）返回
/// 一个任意的、不带来源信息（provenance，指针自带的“它来自哪块内存”的信息）的指针。
///
/// 注意，和大多数intrinsic不同，调用它是安全的。这是因为它只是查找直接调用者的返回地址，而这保证是可以做到的。
/// gcc 或 llvm 中对应的intrinsic还有其他形式（它们的结果可能极难预料，甚至在运行时崩溃），这些形式并没有对外提供。
#[rustc_intrinsic]
#[rustc_nounwind]
pub fn return_address() -> *const () {
    core::ptr::null()
}
