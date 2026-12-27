//! 原子类型
//!
//! 原子类型在线程之间提供基本的共享内存通信，
//! 并且是其他并发
//! 类型的构建块。
//!
//! 这个模块定义了少数几种原始类型的原子版本，
//! 包括 [`AtomicBool`]、[`AtomicIsize`]、[`AtomicUsize`]、
//! [`AtomicI8`]、[`AtomicU16`] 等。
//! 原子类型提供了一些操作，只要使用得当，就能同步
//! 线程之间的更新。
//!
//! 原子变量可以安全地在线程之间共享（它们实现了 [`Sync`]），
//! 但它们本身并不提供共享的机制，并且遵循
//! [线程模型](../../../std/thread/index.html#the-threading-model)。
//! 共享一个原子变量最常见的方式是把它放进一个 [`Arc`][arc]（一个
//! 原子引用计数的共享指针）里。
//!
//! [arc]: ../../../std/sync/struct.Arc.html
//!
//! 原子类型可以存放在静态变量里，用
//! 像 [`AtomicBool::new`] 这样的常量初始化函数来初始化。原子静态变量
//! 常常用于惰性的全局初始化。
//!
//! ## <a id="memory-model-for-atomic-accesses"></a>原子访问的内存模型
//!
//! Rust 原子操作目前遵循和 [C++20 原子操作][cpp] 相同的规则，具体来说是
//! [`intro.races`][cpp-intro.races] 一节中的规则，但不包括“consume”内存顺序。由于
//! C++ 使用基于对象的内存模型，而 Rust 是基于访问的，所以要
//! 把 C++ 规则应用到 Rust 上，需要做一些转换工作：每当 C++ 谈到“某个对象的
//! 值”时，我们把它理解为执行一次读取所得到的字节。当 C++
//! 标准谈到“某个原子对象的值”时，这指的是执行一次
//! 原子加载的结果（通过这个模块里提供的操作）。“对原子对象的修改”
//! 指的是一次原子存储。
//!
//! 最终的结果*几乎*等价于这样说：创建一个指向 Rust 原子类型之一的*共享引用*，
//! 对应于在 C++ 中创建一个 `atomic_ref`，并且当这个共享引用的生命周期结束时，这个 `atomic_ref` 就
//! 被销毁。主要的区别是，Rust
//! 允许对同一块内存并发地进行原子读取和非原子读取，因为这在
//! C++ 内存模型里不会造成任何问题；它们在 C++ 中被禁止，只是因为 C++ 把内存划分成了“原子
//! 对象”和“非原子对象”（`atomic_ref` 会暂时把一个非原子对象
//! 转换成原子对象）。
//!
//! 这个模型最重要的方面是*数据竞争*是未定义行为。数据竞争
//! 被定义为相互冲突的、未同步的访问，且其中至少有一个访问是
//! 非原子的。这里，如果两个访问影响的内存区域重叠，并且
//! 其中至少有一个是写入，它们就是*冲突的*。（一个没有成功的 `compare_exchange` 或 `compare_exchange_weak`
//! 不算写入。）如果按照内存模型的“先发生于”顺序，它们
//! 谁都不*先发生于*另一个，它们就是*未同步的*。
//!
//! 在这个内存模型中，另一个可能导致未定义行为的原因是混合大小的访问：Rust
//! 继承了 C++ 的限制：未同步的原子访问不能部分重叠，
//! 但有一个例外：只要所有访问都是读取，就允许混合大小的访问。换句
//! 话说，每一对未同步的原子访问都必须要么互不相交，要么访问完全
//! 相同的内存（包括使用相同的访问大小），要么两者都是读取。这个访问
//! 自身会带来的任何同步，在判断这两个
//! 访问是否同步时*不*被考虑：不同大小的访问之间的“从中读取”边永远不能增加
//! 新的同步，它只能由已经发生的同步来证明其合理性。
//!
//! 每次原子访问都带有一个 [`Ordering`]，它定义了这次操作如何和
//! “先发生于”顺序交互。这些顺序的行为和对应的 [C++20 原子
//! 顺序][cpp_memory_order]相同。更多信息请参阅 [nomicon]。
//!
//! [cpp]: https://en.cppreference.com/w/cpp/atomic
//! [cpp-intro.races]: https://timsong-cpp.github.io/cppwp/n4868/intro.multithread#intro.races
//! [cpp_memory_order]: https://en.cppreference.com/w/cpp/atomic/memory_order
//! [nomicon]: ../../../nomicon/atomics.html
//!
//! ```rust,no_run undefined_behavior
//! use std::sync::atomic::{AtomicU16, AtomicU8, Ordering};
//! use std::mem::transmute;
//! use std::thread;
//!
//! let atomic = AtomicU16::new(0);
//!
//! thread::scope(|s| {
//!     // This is UB: conflicting non-synchronized accesses, at least one of which is non-atomic.
//!     s.spawn(|| atomic.store(1, Ordering::Relaxed)); // atomic store
//!     s.spawn(|| unsafe { atomic.as_ptr().write(2) }); // non-atomic write
//! });
//!
//! thread::scope(|s| {
//!     // This is fine: the accesses do not conflict (as none of them performs any modification).
//!     // In C++ this would be disallowed since creating an `atomic_ref` precludes
//!     // further non-atomic accesses, but Rust does not have that limitation.
//!     s.spawn(|| atomic.load(Ordering::Relaxed)); // atomic load
//!     s.spawn(|| unsafe { atomic.as_ptr().read() }); // non-atomic read
//! });
//!
//! thread::scope(|s| {
//!     // This is fine: `join` synchronizes the code in a way such that the atomic
//!     // store happens-before the non-atomic write.
//!     let handle = s.spawn(|| atomic.store(1, Ordering::Relaxed)); // atomic store
//!     handle.join().expect("thread won't panic"); // synchronize
//!     s.spawn(|| unsafe { atomic.as_ptr().write(2) }); // non-atomic write
//! });
//!
//! thread::scope(|s| {
//!     // This is UB: non-synchronized conflicting differently-sized atomic accesses.
//!     s.spawn(|| atomic.store(1, Ordering::Relaxed));
//!     s.spawn(|| unsafe {
//!         let differently_sized = transmute::<&AtomicU16, &AtomicU8>(&atomic);
//!         differently_sized.store(2, Ordering::Relaxed);
//!     });
//! });
//!
//! thread::scope(|s| {
//!     // This is fine: `join` synchronizes the code in a way such that
//!     // the 1-byte store happens-before the 2-byte store.
//!     let handle = s.spawn(|| atomic.store(1, Ordering::Relaxed));
//!     handle.join().expect("thread won't panic");
//!     s.spawn(|| unsafe {
//!         let differently_sized = transmute::<&AtomicU16, &AtomicU8>(&atomic);
//!         differently_sized.store(2, Ordering::Relaxed);
//!     });
//! });
//! ```
//!
//! # <a id="portability"></a>可移植性
//!
//! 这个模块里的所有原子类型，只要它们是可用的，就保证是[无锁的][lock-free]。这
//! 意味着它们不会在内部获取一个全局互斥锁。原子
//! 类型和操作不保证是无等待的（wait-free）。这意味着
//! 像 `fetch_or` 这样的操作可能是用一个“比较并交换”循环实现的。
//!
//! 原子操作可能在指令层用
//! 更大尺寸的原子类型来实现的。例如，有些平台用 4 字节的原子
//! 指令来实现 `AtomicI8`。注意，这种模拟不应该
//! 影响代码的正确性，只是需要知道有这么回事。
//!
//! 这个模块里的原子类型可能并不是在所有平台上都可用。不过，
//! 这里的原子类型都是广泛可用的，一般
//! 可以认为它们存在。一些值得注意的例外是：
//!
//! * 使用 32 位指针的 PowerPC 和 MIPS 平台没有 `AtomicU64` 或
//!   `AtomicI64` 类型。
//! * 像 ARMv4T 和 ARMv5TE 这样的老式 ARM 平台对原子的硬件
//!   支持非常有限。裸机目标完全禁用了这个模块，
//!   但 Linux 目标会[借助内核][use the kernel]来协助（这会
//!   带来性能损失）。直到 ARMv6K 及之后，ARM CPU 才
//!   在硬件上支持加载/存储和“比较并交换”（CAS）原子操作。
//! * ARMv6-M 目标（`thumbv6m-*`）只提供 `load` 和 `store` 操作，不
//!   支持“比较并交换”（CAS）操作，比如 `swap`、
//!   `fetch_add` 等。完整的 CAS 支持在 ARMv7-M 和 ARMv8-M
//!   （`thumbv7m-*`、`thumbv7em*`、`thumbv8m.base-*` 和 `thumbv8m.main-*`）上是可用的。
//!
//! [use the kernel]: https://www.kernel.org/doc/Documentation/arm/kernel_user_helpers.txt
//!
//! 注意，将来可能会加入一些同样不支持
//! 某些原子操作的平台。要写出可移植性最高的代码，就需要小心
//! 选择所用的原子类型。`AtomicUsize` 和 `AtomicIsize` 通常
//! 是可移植性最好的，但即使如此，它们也不是在所有地方都可用。
//! 作为参考，`std` 库要求有 `AtomicBool` 和指针大小的原子类型，而
//! `core` 不要求。
//!
//! `#[cfg(target_has_atomic)]` 属性可以用来根据
//! 目标支持的位宽有条件地编译。它是一个键值
//! 选项，对每个支持的大小都设置一个，值是 "8"、"16"、"32"、"64"、
//! 以及针对指针大小原子类型的 "ptr"。
//!
//! [lock-free]: https://en.wikipedia.org/wiki/Non-blocking_algorithm
//!
//! # <a id="atomic-accesses-to-read-only-memory"></a>对只读内存的原子访问
//!
//! 一般来说，对只读内存的*所有*原子访问都是未定义行为。例如，尝试
//! 做一个注定会失败的 `compare_exchange`（从概念上讲这是一个只读
//! 操作），如果底层内存页被映射为只读，仍然可能导致段错误。由于
//! 原子 `load` 可能是用“比较并交换”操作实现的，所以即使是 `load` 也能
//! 在只读内存上出错。
//!
//! 在本节中，“只读内存”被定义为在
//! 底层目标上是只读的内存，也就是说，这些页是用只读标志映射的，任何写入的尝试
//! 都会导致页错误。特别是，一个指向按可读写方式映射的内存的 `&u128` 引用，
//! *不*被认为是指向“只读内存”的。在 Rust 中，几乎所有内存
//! 都是可读写的；唯一的例外是由 `const` 项或没有内部可变性的 `static` 项创建的内存，
//! 以及操作系统通过平台特有的 API
//! 专门标记为只读的内存。
//!
//! 作为上述一般规则的一个例外，“足够小”的原子加载（使用
//! `Ordering::Relaxed`）的实现方式是能在只读内存上工作的，因此不是
//! 未定义行为。什么样的加载算“足够小”，其确切的大小限制
//! 取决于目标：
//!
//! | `target_arch` | 大小限制 |
//! |---------------|---------|
//! | `x86`, `arm`, `loongarch32`, `mips`, `mips32r6`, `powerpc`, `riscv32`, `sparc`, `hexagon` | 4 字节 |
//! | `x86_64`, `aarch64`, `loongarch64`, `mips64`, `mips64r6`, `powerpc64`, `riscv64`, `sparc64`, `s390x` | 8 字节 |
//!
//! 大于这个限制的原子加载，以及使用其他顺序的原子加载，
//! 即顺序不是 `Relaxed` 的，以及表中未列出的目标上的*所有*原子加载，在某些条件下可能仍然能在
//! 只读内存上工作，但这不是一个稳定的保证，不应该依赖
//! 它。
//!
//! 如果你需要在只读内存上做一次 acquire 加载，可以先做一次 relaxed 加载，然后再加一个
//! acquire 栅栏。
//!
//! # <a id="examples"></a>示例
//!
//! 一个简单的自旋锁：
//!
//! ```ignore-wasm
//! use std::sync::Arc;
//! use std::sync::atomic::{AtomicUsize, Ordering};
//! use std::{hint, thread};
//!
//! fn main() {
//!     let spinlock = Arc::new(AtomicUsize::new(1));
//!
//!     let spinlock_clone = Arc::clone(&spinlock);
//!
//!     let thread = thread::spawn(move || {
//!         spinlock_clone.store(0, Ordering::Release);
//!     });
//!
//!     // Wait for the other thread to release the lock
//!     while spinlock.load(Ordering::Acquire) != 0 {
//!         hint::spin_loop();
//!     }
//!
//!     if let Err(panic) = thread.join() {
//!         println!("Thread had an error: {panic:?}");
//!     }
//! }
//! ```
//!
//! 维护一个全局的存活线程计数：
//!
//! ```
//! use std::sync::atomic::{AtomicUsize, Ordering};
//!
//! static GLOBAL_THREAD_COUNT: AtomicUsize = AtomicUsize::new(0);
//!
//! // Note that Relaxed ordering doesn't synchronize anything
//! // except the global thread counter itself.
//! let old_thread_count = GLOBAL_THREAD_COUNT.fetch_add(1, Ordering::Relaxed);
//! // Note that this number may not be true at the moment of printing
//! // because some other thread may have changed static value already.
//! println!("live threads: {}", old_thread_count + 1);
//! ```

#![stable(feature = "rust1", since = "1.0.0")]
#![cfg_attr(not(target_has_atomic_load_store = "8"), allow(dead_code))]
#![cfg_attr(not(target_has_atomic_load_store = "8"), allow(unused_imports))]
// Clippy complains about the pattern of "safe function calling unsafe function taking pointers".
// This happens with AtomicPtr intrinsics but is fine, as the pointers clippy is concerned about
// are just normal values that get loaded/stored, but not dereferenced.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use self::Ordering::*;
use crate::cell::UnsafeCell;
use crate::hint::spin_loop;
use crate::intrinsics::AtomicOrdering as AO;
use crate::mem::transmute;
use crate::{fmt, intrinsics};

#[unstable(
    feature = "atomic_internals",
    reason = "implementation detail which may disappear or be replaced at any time",
    issue = "none"
)]
mod private {
    #[cfg(target_has_atomic_load_store = "8")]
    #[repr(C, align(1))]
    #[expect(missing_debug_implementations)]
    pub struct Align1<T>(T);
    #[cfg(target_has_atomic_load_store = "16")]
    #[repr(C, align(2))]
    #[expect(missing_debug_implementations)]
    pub struct Align2<T>(T);
    #[cfg(target_has_atomic_load_store = "32")]
    #[repr(C, align(4))]
    #[expect(missing_debug_implementations)]
    pub struct Align4<T>(T);
    #[cfg(target_has_atomic_load_store = "64")]
    #[repr(C, align(8))]
    #[expect(missing_debug_implementations)]
    pub struct Align8<T>(T);
    #[cfg(any(target_has_atomic_load_store = "128", doc))]
    #[repr(C, align(16))]
    #[expect(missing_debug_implementations)]
    pub struct Align16<T>(T);
}

/// 一个标记 trait，用于可以原子地修改的原始类型。
///
/// 这是 <code>[Atomic]\<T></code> 的一个实现细节，它可能随时消失或被替换。
//
// # Safety
//
// Types implementing this trait must be primitives that can be modified atomically.
//
// The associated `Self::Storage` type must have the same size, but may have fewer validity
// invariants or a higher alignment requirement than `Self`.
#[unstable(
    feature = "atomic_internals",
    reason = "implementation detail which may disappear or be replaced at any time",
    issue = "none"
)]
pub impl(self) unsafe trait AtomicPrimitive: Sized + Copy {
    /// 临时的实现细节。
    type Storage: Sized;
}

macro impl_atomic_primitive {
    (
        @impl [$($T:ident)?] $Primitive:ty as $Storage:ident<$Operand:ty>,
        $cfg:meta
    ) => {
        #[unstable(
            feature = "atomic_internals",
            reason = "implementation detail which may disappear or be replaced at any time",
            issue = "none"
        )]
        #[cfg($cfg)]
        unsafe impl $(<$T>)? AtomicPrimitive for $Primitive {
            type Storage = private::$Storage<$Operand>;
        }
    },

    (
        [$($T:ident)?] $Primitive:ty as $Storage:ident<$Operand:ty>,
        size($size:literal)
    ) => {
        impl_atomic_primitive!(
            @impl [$($T)?] $Primitive as $Storage<$Operand>,
            target_has_atomic_load_store = $size
        );
    },

    (
        [$($T:ident)?] $Primitive:ty as $Storage:ident<$Operand:ty>,
        size($size:literal),
        doc
    ) => {
        impl_atomic_primitive!(
            @impl [$($T)?] $Primitive as $Storage<$Operand>,
            any(target_has_atomic_load_store = $size, doc)
        );
    },
}

impl_atomic_primitive!([] bool as Align1<u8>, size("8"));
impl_atomic_primitive!([] i8 as Align1<i8>, size("8"));
impl_atomic_primitive!([] u8 as Align1<u8>, size("8"));
impl_atomic_primitive!([] i16 as Align2<i16>, size("16"));
impl_atomic_primitive!([] u16 as Align2<u16>, size("16"));
impl_atomic_primitive!([] i32 as Align4<i32>, size("32"));
impl_atomic_primitive!([] u32 as Align4<u32>, size("32"));
impl_atomic_primitive!([] i64 as Align8<i64>, size("64"));
impl_atomic_primitive!([] u64 as Align8<u64>, size("64"));
impl_atomic_primitive!([] i128 as Align16<i128>, size("128"), doc);
impl_atomic_primitive!([] u128 as Align16<u128>, size("128"), doc);

#[cfg(target_pointer_width = "16")]
impl_atomic_primitive!([] isize as Align2<isize>, size("ptr"));
#[cfg(target_pointer_width = "32")]
impl_atomic_primitive!([] isize as Align4<isize>, size("ptr"));
#[cfg(target_pointer_width = "64")]
impl_atomic_primitive!([] isize as Align8<isize>, size("ptr"));

#[cfg(target_pointer_width = "16")]
impl_atomic_primitive!([] usize as Align2<usize>, size("ptr"));
#[cfg(target_pointer_width = "32")]
impl_atomic_primitive!([] usize as Align4<usize>, size("ptr"));
#[cfg(target_pointer_width = "64")]
impl_atomic_primitive!([] usize as Align8<usize>, size("ptr"));

#[cfg(target_pointer_width = "16")]
impl_atomic_primitive!([T] *mut T as Align2<*mut T>, size("ptr"));
#[cfg(target_pointer_width = "32")]
impl_atomic_primitive!([T] *mut T as Align4<*mut T>, size("ptr"));
#[cfg(target_pointer_width = "64")]
impl_atomic_primitive!([T] *mut T as Align8<*mut T>, size("ptr"));

/// 一个可以安全地从多个线程修改的内存位置。
///
/// 它的大小和位有效性和底层类型 `T` 相同。不过，
/// 这个类型的对齐总是等于它的大小，即使在一些目标上
/// `T` 的对齐小于它的大小。
///
/// 关于原子类型和非原子类型之间的区别的更多内容，
/// 以及关于这个类型的可移植性的信息，请参阅
/// [模块级文档][module-level documentation]。
///
/// **注意：**这个类型只在支持进行原子加载
/// 和存储 `T` 的平台上可用。
///
/// [module-level documentation]: crate::sync::atomic
#[unstable(feature = "generic_atomic", issue = "130539")]
#[repr(C)]
#[rustc_diagnostic_item = "Atomic"]
#[allow(
    missing_debug_implementations,
    reason = "for targets without atomics, this triggers due to no concrete debug impls"
)]
pub struct Atomic<T: AtomicPrimitive> {
    v: UnsafeCell<T::Storage>,
}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: AtomicPrimitive> Send for Atomic<T> {}
#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: AtomicPrimitive> Sync for Atomic<T> {}

// Some architectures don't have byte-sized atomics, which results in LLVM
// emulating them using a LL/SC loop. However for AtomicBool we can take
// advantage of the fact that it only ever contains 0 or 1 and use atomic OR/AND
// instead, which LLVM can emulate using a larger atomic OR/AND operation.
//
// This list should only contain architectures which have word-sized atomic-or/
// atomic-and instructions but don't natively support byte-sized atomics.
#[cfg(target_has_atomic = "8")]
const EMULATE_ATOMIC_BOOL: bool = cfg!(any(
    target_arch = "riscv32",
    target_arch = "riscv64",
    target_arch = "loongarch32",
    target_arch = "loongarch64"
));

/// 一个可以安全地在线程之间共享的布尔类型。
///
/// 这个类型的大小、对齐和位有效性和 [`bool`] 相同。
///
/// **注意**：这个类型只在支持对下列类型进行原子
/// 加载和存储的平台上可用：`u8`。
#[cfg(target_has_atomic_load_store = "8")]
#[stable(feature = "rust1", since = "1.0.0")]
pub type AtomicBool = Atomic<bool>;

#[cfg(target_has_atomic_load_store = "8")]
#[stable(feature = "rust1", since = "1.0.0")]
impl Default for AtomicBool {
    /// 创建一个初始化为 `false` 的 `AtomicBool`。
    #[inline]
    fn default() -> Self {
        Self::new(false)
    }
}

/// 一个可以安全地在线程之间共享的裸指针类型。
///
/// 这个类型的大小和位有效性和 `*mut T` 相同。
///
/// **注意**：这个类型只在支持对指针进行原子
/// 加载和存储的平台上可用。它的大小取决于目标平台上指针的大小。
#[cfg(target_has_atomic_load_store = "ptr")]
#[stable(feature = "rust1", since = "1.0.0")]
pub type AtomicPtr<T> = Atomic<*mut T>;

#[cfg(target_has_atomic_load_store = "ptr")]
#[stable(feature = "rust1", since = "1.0.0")]
impl<T> Default for AtomicPtr<T> {
    /// 创建一个空的 `AtomicPtr<T>`。
    fn default() -> AtomicPtr<T> {
        AtomicPtr::new(crate::ptr::null_mut())
    }
}

/// 原子内存顺序
///
/// 内存顺序规定了原子操作同步内存的方式。
/// 在最弱的 [`Ordering::Relaxed`] 下，只有这个
/// 操作直接触及的内存会被同步。另一方面，一对 [`Ordering::SeqCst`] 的存储-加载
/// 操作在同步其他内存的同时，还额外保持这类
/// 所有线程中的操作。
///
/// Rust 的内存顺序[与 C++20 的
/// 相同](https://en.cppreference.com/w/cpp/atomic/memory_order)。
///
/// 更多信息请参阅 [nomicon]。
///
/// [nomicon]: ../../../nomicon/atomics.html
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
#[non_exhaustive]
#[rustc_diagnostic_item = "Ordering"]
pub enum Ordering {
    /// 没有顺序约束，只有原子操作。
    ///
    /// 对应于 C++20 中的 [`memory_order_relaxed`]。
    ///
    /// [`memory_order_relaxed`]: https://en.cppreference.com/w/cpp/atomic/memory_order#Relaxed_ordering
    #[stable(feature = "rust1", since = "1.0.0")]
    Relaxed,
    /// 和存储一起使用时，所有之前的操作都会被排在对这个值进行
    /// 任何具有 [`Acquire`]（或更强）顺序的加载之前。
    /// 特别是，所有之前的写入对于所有
    /// 对这个值进行 [`Acquire`]（或更强）加载的线程都变得可见。
    ///
    /// 注意，对于一个同时包含加载和存储的操作使用这个顺序，
    /// 会导致其加载部分变成一个 [`Relaxed`] 加载操作！
    ///
    /// 这个顺序只适用于能够执行存储的操作。
    ///
    /// 对应于 C++20 中的 [`memory_order_release`]。
    ///
    /// [`memory_order_release`]: https://en.cppreference.com/w/cpp/atomic/memory_order#Release-Acquire_ordering
    #[stable(feature = "rust1", since = "1.0.0")]
    Release,
    /// 和加载一起使用时，如果加载到的值是由一个具有
    /// [`Release`]（或更强）顺序的存储操作写入的，那么之后的所有操作
    /// 都会排在那个存储之后。特别是，之后的所有加载都会看到
    /// 那个存储之前写入的数据。
    ///
    /// 注意，对于一个同时包含加载和存储的操作使用这个顺序，
    /// 会导致其存储部分变成一个 [`Relaxed`] 存储操作！
    ///
    /// 这个顺序只适用于能够执行加载的操作。
    ///
    /// 对应于 C++20 中的 [`memory_order_acquire`]。
    ///
    /// [`memory_order_acquire`]: https://en.cppreference.com/w/cpp/atomic/memory_order#Release-Acquire_ordering
    #[stable(feature = "rust1", since = "1.0.0")]
    Acquire,
    /// 同时具有 [`Acquire`] 和 [`Release`] 的效果：
    /// 对于加载，它使用 [`Acquire`] 顺序。对于存储，它使用 [`Release`] 顺序。
    ///
    /// 注意，在 `compare_and_swap` 的情况下，这个操作有可能最后
    /// 没有执行任何存储，于是它只具有 [`Acquire`] 顺序。不过，
    /// `AcqRel` 永远不会执行 [`Relaxed`] 访问。
    ///
    /// 这个顺序只适用于同时包含加载和存储的操作。
    ///
    /// 对应于 C++20 中的 [`memory_order_acq_rel`]。
    ///
    /// [`memory_order_acq_rel`]: https://en.cppreference.com/w/cpp/atomic/memory_order#Release-Acquire_ordering
    #[stable(feature = "rust1", since = "1.0.0")]
    AcqRel,
    /// 和 [`Acquire`]/[`Release`]/[`AcqRel`]（分别用于加载、存储以及带存储的加载
    /// 操作）类似，但额外保证所有线程看到的
    /// 所有顺序一致的操作的顺序都相同。
    ///
    /// 对应于 C++20 中的 [`memory_order_seq_cst`]。
    ///
    /// [`memory_order_seq_cst`]: https://en.cppreference.com/w/cpp/atomic/memory_order#Sequentially-consistent_ordering
    #[stable(feature = "rust1", since = "1.0.0")]
    SeqCst,
}

/// 一个初始化为 `false` 的 [`AtomicBool`]。
#[cfg(target_has_atomic_load_store = "8")]
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(
    since = "1.34.0",
    note = "the `new` function is now preferred",
    suggestion = "AtomicBool::new(false)"
)]
#[expect(clippy::declare_interior_mutable_const, reason = "legacy atomic initializer")]
pub const ATOMIC_BOOL_INIT: AtomicBool = AtomicBool::new(false);

#[cfg(target_has_atomic_load_store = "8")]
impl AtomicBool {
    /// 创建一个新的 `AtomicBool`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::AtomicBool;
    ///
    /// let atomic_true = AtomicBool::new(true);
    /// let atomic_false = AtomicBool::new(false);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_atomic_new", since = "1.24.0")]
    #[must_use]
    pub const fn new(v: bool) -> AtomicBool {
        // SAFETY:
        // `Atomic<T>` is essentially a transparent wrapper around `T`.
        unsafe { transmute(v) }
    }

    /// 用一个指针创建一个新的 `AtomicBool`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{self, AtomicBool};
    ///
    /// // Get a pointer to an allocated value
    /// let ptr: *mut bool = Box::into_raw(Box::new(false));
    ///
    /// assert!(ptr.cast::<AtomicBool>().is_aligned());
    ///
    /// {
    ///     // Create an atomic view of the allocated value
    ///     let atomic = unsafe { AtomicBool::from_ptr(ptr) };
    ///
    ///     // Use `atomic` for atomic operations, possibly share it with other threads
    ///     atomic.store(true, atomic::Ordering::Relaxed);
    /// }
    ///
    /// // It's ok to non-atomically access the value behind `ptr`,
    /// // since the reference to the atomic ended its lifetime in the block above
    /// assert_eq!(unsafe { *ptr }, true);
    ///
    /// // Deallocate the value
    /// unsafe { drop(Box::from_raw(ptr)) }
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * `ptr` 必须对齐到 `align_of::<AtomicBool>()`（注意这一点总是成立，因为
    ///   `align_of::<AtomicBool>() == 1`）。
    /// * `ptr` 必须在整个生命周期 `'a` 内对读取和写入都[有效][valid]。
    /// * 你必须遵守[原子访问的内存模型][Memory model for atomic accesses]。特别是，
    ///   不允许在没有同步的情况下混合相互冲突的原子访问和非原子访问，或者不同
    ///   大小的原子访问。
    ///
    /// [valid]: crate::ptr#safety
    /// [Memory model for atomic accesses]: self#memory-model-for-atomic-accesses
    #[inline]
    #[stable(feature = "atomic_from_ptr", since = "1.75.0")]
    #[rustc_const_stable(feature = "const_atomic_from_ptr", since = "1.84.0")]
    pub const unsafe fn from_ptr<'a>(ptr: *mut bool) -> &'a AtomicBool {
        // SAFETY: guaranteed by the caller
        unsafe { &*ptr.cast() }
    }

    /// 用一个指针创建一个指向 `AtomicBool` 的新指针。
    ///
    /// 如果你想进行 volatile 原子访问，从而避免创建
    /// 一个指向目标位置的引用，这很有用。
    #[inline]
    #[unstable(feature = "atomic_volatile", issue = "158947")]
    pub const fn from_ptr_raw(ptr: *mut bool) -> *const AtomicBool {
        ptr.cast_const().cast()
    }

    /// 返回一个指向底层 [`bool`] 的可变引用。
    ///
    /// 这是安全的，因为可变引用保证了没有其他线程
    /// 在同时访问这个原子数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let mut some_bool = AtomicBool::new(true);
    /// assert_eq!(*some_bool.get_mut(), true);
    /// *some_bool.get_mut() = false;
    /// assert_eq!(some_bool.load(Ordering::SeqCst), false);
    /// ```
    #[inline]
    #[stable(feature = "atomic_access", since = "1.15.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    pub const fn get_mut(&mut self) -> &mut bool {
        // SAFETY: the mutable reference guarantees unique ownership.
        unsafe { &mut *self.as_ptr() }
    }

    /// 获得对一个 `&mut bool` 的原子访问。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let mut some_bool = true;
    /// let a = AtomicBool::from_mut(&mut some_bool);
    /// a.store(false, Ordering::Relaxed);
    /// assert_eq!(some_bool, false);
    /// ```
    #[inline]
    #[cfg(target_has_atomic_primitive_alignment = "8")]
    #[stable(feature = "atomic_from_mut", since = "1.98.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    pub const fn from_mut(v: &mut bool) -> &mut Self {
        // SAFETY: the mutable reference guarantees unique ownership, and
        // alignment of both `bool` and `Self` is 1.
        unsafe { &mut *(v as *mut bool as *mut Self) }
    }

    /// 获得对一个 `&mut [AtomicBool]` 切片的非原子访问。
    ///
    /// 这是安全的，因为可变引用保证了没有其他线程
    /// 在同时访问这个原子数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```ignore-wasm
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let mut some_bools = [const { AtomicBool::new(false) }; 10];
    ///
    /// let view: &mut [bool] = AtomicBool::get_mut_slice(&mut some_bools);
    /// assert_eq!(view, [false; 10]);
    /// view[..5].copy_from_slice(&[true; 5]);
    ///
    /// std::thread::scope(|s| {
    ///     for t in &some_bools[..5] {
    ///         s.spawn(move || assert_eq!(t.load(Ordering::Relaxed), true));
    ///     }
    ///
    ///     for f in &some_bools[5..] {
    ///         s.spawn(move || assert_eq!(f.load(Ordering::Relaxed), false));
    ///     }
    /// });
    /// ```
    #[inline]
    #[stable(feature = "atomic_from_mut", since = "1.98.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    pub const fn get_mut_slice(this: &mut [Self]) -> &mut [bool] {
        // SAFETY: the mutable reference guarantees unique ownership.
        unsafe { &mut *(this as *mut [Self] as *mut [bool]) }
    }

    /// 获得对一个 `&mut [bool]` 切片的原子访问。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust,ignore-wasm
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let mut some_bools = [false; 10];
    /// let a = &*AtomicBool::from_mut_slice(&mut some_bools);
    /// std::thread::scope(|s| {
    ///     for i in 0..a.len() {
    ///         s.spawn(move || a[i].store(true, Ordering::Relaxed));
    ///     }
    /// });
    /// assert_eq!(some_bools, [true; 10]);
    /// ```
    #[inline]
    #[cfg(target_has_atomic_primitive_alignment = "8")]
    #[stable(feature = "atomic_from_mut", since = "1.98.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    pub const fn from_mut_slice(v: &mut [bool]) -> &mut [Self] {
        // SAFETY: the mutable reference guarantees unique ownership, and
        // alignment of both `bool` and `Self` is 1.
        unsafe { &mut *(v as *mut [bool] as *mut [Self]) }
    }

    /// 消费这个原子类型，并返回它包含的值。
    ///
    /// 这是安全的，因为按值传递 `self` 保证了没有其他线程
    /// 在同时访问这个原子数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::AtomicBool;
    ///
    /// let some_bool = AtomicBool::new(true);
    /// assert_eq!(some_bool.into_inner(), true);
    /// ```
    #[inline]
    #[stable(feature = "atomic_access", since = "1.15.0")]
    #[rustc_const_stable(feature = "const_atomic_into_inner", since = "1.79.0")]
    pub const fn into_inner(self) -> bool {
        // SAFETY:
        // * `Atomic<T>` is essentially a transparent wrapper around `T`.
        // * all operations on `Atomic<bool>` ensure that `T::Storage` remains
        //   a valid `bool`.
        unsafe { transmute(self) }
    }

    /// 从这个布尔值加载一个值。
    ///
    /// `load` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。可能的值有 [`SeqCst`]、[`Acquire`] 和 [`Relaxed`]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `order` 是 [`Release`] 或 [`AcqRel`]，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let some_bool = AtomicBool::new(true);
    ///
    /// assert_eq!(some_bool.load(Ordering::Relaxed), true);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    pub const fn load(&self, order: Ordering) -> bool {
        // SAFETY: any data races are prevented by atomic intrinsics and the raw
        // pointer passed in is valid because we got it from a reference.
        unsafe {
            atomic_load::<_, /* VOLATILE */ false>(self.v.get().cast::<u8>(), order) != 0
        }
    }

    /// 从这个布尔值执行一次 volatile 原子加载。
    ///
    /// `load_volatile` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。可能的值有 [`SeqCst`]、[`Acquire`] 和 [`Relaxed`]。
    ///
    #[doc = include_str!("./atomic_load_volatile.md")]
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果违反了下面任何一个条件，行为就是未定义的：
    ///
    /// * `self` 必须对读取[有效][valid]，或者 `self` 必须指向
    ///   所有 Rust 分配之外的内存，并且从这块内存读取必须：
    ///   - 不会触发陷阱（trap），并且
    ///   - 不会导致任何 Rust 分配内部的内存被修改。
    ///
    /// * 从 `self` 读取必须得到一个类型为 `bool` 的正确初始化的值。
    ///
    /// [valid]: core::ptr#safety
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `order` 是 [`Release`] 或 [`AcqRel`]，就会触发 panic。
    #[inline]
    #[unstable(feature = "atomic_volatile", issue = "158947")]
    #[rustc_const_unstable(feature = "atomic_volatile", issue = "158947")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    pub const unsafe fn load_volatile(self: *const Self, order: Ordering) -> bool {
        // SAFETY: follows from our own safety requirements.
        unsafe {
            atomic_load::<_, /* VOLATILE */ true>(self.cast::<u8>(), order) != 0
        }
    }

    /// 把一个值存入这个布尔值。
    ///
    /// `store` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。可能的值有 [`SeqCst`]、[`Release`] 和 [`Relaxed`]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `order` 是 [`Acquire`] 或 [`AcqRel`]，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let some_bool = AtomicBool::new(true);
    ///
    /// some_bool.store(false, Ordering::Relaxed);
    /// assert_eq!(some_bool.load(Ordering::Relaxed), false);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const fn store(&self, val: bool, order: Ordering) {
        // SAFETY: any data races are prevented by atomic intrinsics and the raw
        // pointer passed in is valid because we got it from a reference.
        unsafe {
            atomic_store::<_, /* VOLATILE */ false>(self.v.get().cast::<u8>(), val as u8, order);
        }
    }

    /// 向这个布尔值执行一次 volatile 原子写入。
    ///
    /// `store_volatile` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。可能的值有 [`SeqCst`]、[`Release`] 和 [`Relaxed`]。
    ///
    #[doc = include_str!("./atomic_store_volatile.md")]
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果违反了下面任何一个条件，行为就是未定义的：
    ///
    /// * `self` 必须对写入[有效][valid]，或者 `self` 必须指向
    ///   所有 Rust 分配之外的内存，并且向这块内存写入必须：
    ///   - 不会触发陷阱（trap），并且
    ///   - 不会导致任何 Rust 分配内部的内存被修改。
    ///
    /// [valid]: core::ptr#safety
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `order` 是 [`Acquire`] 或 [`AcqRel`]，就会触发 panic。
    #[inline]
    #[unstable(feature = "atomic_volatile", issue = "158947")]
    #[rustc_const_unstable(feature = "atomic_volatile", issue = "158947")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const unsafe fn store_volatile(self: *const Self, val: bool, order: Ordering) {
        // SAFETY: follows from our own safety requirements.
        unsafe {
            atomic_store::<_, /* VOLATILE */ true>(self.cast::<u8>().cast_mut(), val as u8, order);
        }
    }

    /// 把一个值存入这个布尔值，并返回之前的值。
    ///
    /// `swap` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。所有顺序模式都可以用。注意，使用
    /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
    /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对
    /// `u8` 进行原子操作的平台上可用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let some_bool = AtomicBool::new(true);
    ///
    /// assert_eq!(some_bool.swap(false, Ordering::Relaxed), true);
    /// assert_eq!(some_bool.load(Ordering::Relaxed), false);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[cfg(target_has_atomic = "8")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const fn swap(&self, val: bool, order: Ordering) -> bool {
        if EMULATE_ATOMIC_BOOL {
            if val { self.fetch_or(true, order) } else { self.fetch_and(false, order) }
        } else {
            // SAFETY: data races are prevented by atomic intrinsics.
            unsafe { atomic_swap(self.v.get().cast::<u8>(), val as u8, order) != 0 }
        }
    }

    /// 如果当前值和 `current` 值相同，就把一个值存入这个 [`bool`]。
    ///
    /// 返回值总是之前的值。如果它等于 `current`，那么
    /// 值就已经被更新了。
    ///
    /// `compare_and_swap` 也接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。注意，即使使用的是 [`AcqRel`]，这次操作
    /// 也可能失败，于是只执行一次 `Acquire` 读取，而不具有 `Release` 语义。
    /// 如果发生了更新，使用 [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
    /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对
    /// `u8` 进行原子操作的平台上可用。
    ///
    /// # <a id="migrating-to-compare_exchange-and-compare_exchange_weak"></a>迁移到 `compare_exchange` 和 `compare_exchange_weak`
    ///
    /// `compare_and_swap` 等价于 `compare_exchange`，只是内存顺序
    /// 要按下面的方式映射：
    ///
    /// 原来的顺序 | 成功时 | 失败时
    /// -------- | ------- | -------
    /// Relaxed  | Relaxed | Relaxed
    /// Acquire  | Acquire | Acquire
    /// Release  | Release | Relaxed
    /// AcqRel   | AcqRel  | Acquire
    /// SeqCst   | SeqCst  | SeqCst
    ///
    /// `compare_and_swap` 和 `compare_exchange` 的返回类型也不同。你可以用
    /// `compare_exchange(...).unwrap_or_else(|x| x)` 来还原 `compare_and_swap` 的行为，
    /// 但在大多数情况下，更地道的做法是检查返回值是 `Ok` 还是 `Err`，
    /// 而不是根据读到的值来推断成功还是失败。
    ///
    /// 迁移时，请考虑改用 `compare_exchange_weak` 是否更合适。
    /// 即使比较成功，`compare_exchange_weak` 也允许虚假地失败，
    /// 这让编译器在“比较并交换”被用于循环中时
    /// 能生成更好的汇编代码。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let some_bool = AtomicBool::new(true);
    ///
    /// assert_eq!(some_bool.compare_and_swap(true, false, Ordering::Relaxed), true);
    /// assert_eq!(some_bool.load(Ordering::Relaxed), false);
    ///
    /// assert_eq!(some_bool.compare_and_swap(true, true, Ordering::Relaxed), false);
    /// assert_eq!(some_bool.load(Ordering::Relaxed), false);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[deprecated(
        since = "1.50.0",
        note = "Use `compare_exchange` or `compare_exchange_weak` instead"
    )]
    #[cfg(target_has_atomic = "8")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const fn compare_and_swap(&self, current: bool, new: bool, order: Ordering) -> bool {
        match self.compare_exchange(current, new, order, strongest_failure_ordering(order)) {
            Ok(x) => x,
            Err(x) => x,
        }
    }

    /// 如果当前值和 `current` 值相同，就把一个值存入这个 [`bool`]。
    ///
    /// 返回值是一个结果，它表明新值是否已经写入，并
    /// 包含之前的值。成功时，这个值保证等于 `current`。
    ///
    /// `compare_exchange` 接收两个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。`success` 描述的是在比较成功时
    /// 所执行的“读取-修改-写入”操作要求的顺序，这里说的比较是和 `current` 进行比较。
    /// `failure` 描述的是比较失败时
    /// 所执行的读取操作要求的顺序。使用 [`Acquire`] 作为成功时的顺序，会让这次操作的写入部分
    /// 采用 [`Relaxed`]，而使用 [`Release`] 会让成功时的读取
    /// 采用 [`Relaxed`]。失败时的顺序只能是 [`SeqCst`]、[`Acquire`] 或 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对
    /// `u8` 进行原子操作的平台上可用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let some_bool = AtomicBool::new(true);
    ///
    /// assert_eq!(some_bool.compare_exchange(true,
    ///                                       false,
    ///                                       Ordering::Acquire,
    ///                                       Ordering::Relaxed),
    ///            Ok(true));
    /// assert_eq!(some_bool.load(Ordering::Relaxed), false);
    ///
    /// assert_eq!(some_bool.compare_exchange(true, true,
    ///                                       Ordering::SeqCst,
    ///                                       Ordering::Acquire),
    ///            Err(false));
    /// assert_eq!(some_bool.load(Ordering::Relaxed), false);
    /// ```
    ///
    /// # <a id="considerations"></a>注意事项
    ///
    /// `compare_exchange` 是一种[比较并交换操作][compare-and-swap operation]，因此有 CAS 操作
    /// 常见的缺点。尤其是，先读取这个值，再配合之前的那次读取进行一次成功的
    /// `compare_exchange`，*并不能确保*其他线程没有
    /// 在这期间改变过这个值。通常重要的是，当*相等*检查
    /// 被用在 `compare_exchange` 里来检查某个值的*同一性*时，但相等
    /// 并不一定意味着同一。在这种情况下，`compare_exchange` 可能导致
    /// [ABA 问题][ABA problem]。
    ///
    /// [ABA Problem]: https://en.wikipedia.org/wiki/ABA_problem
    /// [compare-and-swap operation]: https://en.wikipedia.org/wiki/Compare-and-swap
    #[inline]
    #[stable(feature = "extended_compare_and_swap", since = "1.10.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[doc(alias = "compare_and_swap")]
    #[cfg(target_has_atomic = "8")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const fn compare_exchange(
        &self,
        current: bool,
        new: bool,
        success: Ordering,
        failure: Ordering,
    ) -> Result<bool, bool> {
        if EMULATE_ATOMIC_BOOL {
            // Pick the strongest ordering from success and failure.
            let order = match (success, failure) {
                (SeqCst, _) => SeqCst,
                (_, SeqCst) => SeqCst,
                (AcqRel, _) => AcqRel,
                (_, AcqRel) => {
                    panic!("there is no such thing as an acquire-release failure ordering")
                }
                (Release, Acquire) => AcqRel,
                (Acquire, _) => Acquire,
                (_, Acquire) => Acquire,
                (Release, Relaxed) => Release,
                (_, Release) => panic!("there is no such thing as a release failure ordering"),
                (Relaxed, Relaxed) => Relaxed,
            };
            let old = if current == new {
                // This is a no-op, but we still need to perform the operation
                // for memory ordering reasons.
                self.fetch_or(false, order)
            } else {
                // This sets the value to the new one and returns the old one.
                self.swap(new, order)
            };
            if old == current { Ok(old) } else { Err(old) }
        } else {
            // SAFETY: data races are prevented by atomic intrinsics.
            match unsafe {
                atomic_compare_exchange(
                    self.v.get().cast::<u8>(),
                    current as u8,
                    new as u8,
                    success,
                    failure,
                )
            } {
                Ok(x) => Ok(x != 0),
                Err(x) => Err(x != 0),
            }
        }
    }

    /// 如果当前值和 `current` 值相同，就把一个值存入这个 [`bool`]。
    ///
    /// 和 [`AtomicBool::compare_exchange`] 不同，即使比较
    /// 成功，这个函数也允许虚假地失败，这能让某些平台上生成更高效的代码。
    /// 返回值是一个结果，它表明新值是否已经写入，并
    /// 包含之前的值。
    ///
    /// `compare_exchange_weak` 接收两个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。`success` 描述的是在比较成功时
    /// 所执行的“读取-修改-写入”操作要求的顺序，这里说的比较是和 `current` 进行比较。
    /// `failure` 描述的是比较失败时
    /// 所执行的读取操作要求的顺序。使用 [`Acquire`] 作为成功时的顺序，会让这次操作的写入部分
    /// 采用 [`Relaxed`]，而使用 [`Release`] 会让成功时的读取
    /// 采用 [`Relaxed`]。失败时的顺序只能是 [`SeqCst`]、[`Acquire`] 或 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对
    /// `u8` 进行原子操作的平台上可用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let val = AtomicBool::new(false);
    ///
    /// let new = true;
    /// let mut old = val.load(Ordering::Relaxed);
    /// loop {
    ///     match val.compare_exchange_weak(old, new, Ordering::SeqCst, Ordering::Relaxed) {
    ///         Ok(_) => break,
    ///         Err(x) => old = x,
    ///     }
    /// }
    /// ```
    ///
    /// # <a id="considerations"></a>注意事项
    ///
    /// `compare_exchange` 是一种[比较并交换操作][compare-and-swap operation]，因此有 CAS 操作
    /// 常见的缺点。尤其是，先读取这个值，再配合之前的那次读取进行一次成功的
    /// `compare_exchange`，*并不能确保*其他线程没有
    /// 在这期间改变过这个值。通常重要的是，当*相等*检查
    /// 被用在 `compare_exchange` 里来检查某个值的*同一性*时，但相等
    /// 并不一定意味着同一。在这种情况下，`compare_exchange` 可能导致
    /// [ABA 问题][ABA problem]。
    ///
    /// [ABA Problem]: https://en.wikipedia.org/wiki/ABA_problem
    /// [compare-and-swap operation]: https://en.wikipedia.org/wiki/Compare-and-swap
    #[inline]
    #[stable(feature = "extended_compare_and_swap", since = "1.10.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[doc(alias = "compare_and_swap")]
    #[cfg(target_has_atomic = "8")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const fn compare_exchange_weak(
        &self,
        current: bool,
        new: bool,
        success: Ordering,
        failure: Ordering,
    ) -> Result<bool, bool> {
        if EMULATE_ATOMIC_BOOL {
            return self.compare_exchange(current, new, success, failure);
        }

        // SAFETY: data races are prevented by atomic intrinsics.
        match unsafe {
            atomic_compare_exchange_weak(
                self.v.get().cast::<u8>(),
                current as u8,
                new as u8,
                success,
                failure,
            )
        } {
            Ok(x) => Ok(x != 0),
            Err(x) => Err(x != 0),
        }
    }

    /// 和一个布尔值进行逻辑“与”运算。
    ///
    /// 对当前值和参数 `val` 进行逻辑“与”运算，并
    /// 把新值设置成运算的结果。
    ///
    /// 返回之前的值。
    ///
    /// `fetch_and` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。所有顺序模式都可以用。注意，使用
    /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
    /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对
    /// `u8` 进行原子操作的平台上可用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let foo = AtomicBool::new(true);
    /// assert_eq!(foo.fetch_and(false, Ordering::SeqCst), true);
    /// assert_eq!(foo.load(Ordering::SeqCst), false);
    ///
    /// let foo = AtomicBool::new(true);
    /// assert_eq!(foo.fetch_and(true, Ordering::SeqCst), true);
    /// assert_eq!(foo.load(Ordering::SeqCst), true);
    ///
    /// let foo = AtomicBool::new(false);
    /// assert_eq!(foo.fetch_and(false, Ordering::SeqCst), false);
    /// assert_eq!(foo.load(Ordering::SeqCst), false);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[cfg(target_has_atomic = "8")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const fn fetch_and(&self, val: bool, order: Ordering) -> bool {
        // SAFETY: data races are prevented by atomic intrinsics.
        unsafe { atomic_and(self.v.get().cast::<u8>(), val as u8, order) != 0 }
    }

    /// 和一个布尔值进行逻辑“与非”运算。
    ///
    /// 对当前值和参数 `val` 进行逻辑“与非”运算，并
    /// 把新值设置成运算的结果。
    ///
    /// 返回之前的值。
    ///
    /// `fetch_nand` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。所有顺序模式都可以用。注意，使用
    /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
    /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对
    /// `u8` 进行原子操作的平台上可用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let foo = AtomicBool::new(true);
    /// assert_eq!(foo.fetch_nand(false, Ordering::SeqCst), true);
    /// assert_eq!(foo.load(Ordering::SeqCst), true);
    ///
    /// let foo = AtomicBool::new(true);
    /// assert_eq!(foo.fetch_nand(true, Ordering::SeqCst), true);
    /// assert_eq!(foo.load(Ordering::SeqCst) as usize, 0);
    /// assert_eq!(foo.load(Ordering::SeqCst), false);
    ///
    /// let foo = AtomicBool::new(false);
    /// assert_eq!(foo.fetch_nand(false, Ordering::SeqCst), false);
    /// assert_eq!(foo.load(Ordering::SeqCst), true);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[cfg(target_has_atomic = "8")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const fn fetch_nand(&self, val: bool, order: Ordering) -> bool {
        // We can't use atomic_nand here because it can result in a bool with
        // an invalid value. This happens because the atomic operation is done
        // with an 8-bit integer internally, which would set the upper 7 bits.
        // So we just use fetch_xor or swap instead.
        if val {
            // !(x & true) == !x
            // We must invert the bool.
            self.fetch_xor(true, order)
        } else {
            // !(x & false) == true
            // We must set the bool to true.
            self.swap(true, order)
        }
    }

    /// 和一个布尔值进行逻辑“或”运算。
    ///
    /// 对当前值和参数 `val` 进行逻辑“或”运算，并把
    /// 新值设置成运算的结果。
    ///
    /// 返回之前的值。
    ///
    /// `fetch_or` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。所有顺序模式都可以用。注意，使用
    /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
    /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对
    /// `u8` 进行原子操作的平台上可用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let foo = AtomicBool::new(true);
    /// assert_eq!(foo.fetch_or(false, Ordering::SeqCst), true);
    /// assert_eq!(foo.load(Ordering::SeqCst), true);
    ///
    /// let foo = AtomicBool::new(false);
    /// assert_eq!(foo.fetch_or(true, Ordering::SeqCst), false);
    /// assert_eq!(foo.load(Ordering::SeqCst), true);
    ///
    /// let foo = AtomicBool::new(false);
    /// assert_eq!(foo.fetch_or(false, Ordering::SeqCst), false);
    /// assert_eq!(foo.load(Ordering::SeqCst), false);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[cfg(target_has_atomic = "8")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const fn fetch_or(&self, val: bool, order: Ordering) -> bool {
        // SAFETY: data races are prevented by atomic intrinsics.
        unsafe { atomic_or(self.v.get().cast::<u8>(), val as u8, order) != 0 }
    }

    /// 和一个布尔值进行逻辑“异或”运算。
    ///
    /// 对当前值和参数 `val` 进行逻辑“异或”运算，并
    /// 把新值设置成运算的结果。
    ///
    /// 返回之前的值。
    ///
    /// `fetch_xor` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。所有顺序模式都可以用。注意，使用
    /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
    /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对
    /// `u8` 进行原子操作的平台上可用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let foo = AtomicBool::new(true);
    /// assert_eq!(foo.fetch_xor(false, Ordering::SeqCst), true);
    /// assert_eq!(foo.load(Ordering::SeqCst), true);
    ///
    /// let foo = AtomicBool::new(true);
    /// assert_eq!(foo.fetch_xor(true, Ordering::SeqCst), true);
    /// assert_eq!(foo.load(Ordering::SeqCst), false);
    ///
    /// let foo = AtomicBool::new(false);
    /// assert_eq!(foo.fetch_xor(false, Ordering::SeqCst), false);
    /// assert_eq!(foo.load(Ordering::SeqCst), false);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[cfg(target_has_atomic = "8")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const fn fetch_xor(&self, val: bool, order: Ordering) -> bool {
        // SAFETY: data races are prevented by atomic intrinsics.
        unsafe { atomic_xor(self.v.get().cast::<u8>(), val as u8, order) != 0 }
    }

    /// 对一个布尔值进行逻辑“非”运算。
    ///
    /// 对当前值进行逻辑“非”运算，并
    /// 把新值设置成运算的结果。
    ///
    /// 返回之前的值。
    ///
    /// `fetch_not` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。所有顺序模式都可以用。注意，使用
    /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
    /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对
    /// `u8` 进行原子操作的平台上可用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let foo = AtomicBool::new(true);
    /// assert_eq!(foo.fetch_not(Ordering::SeqCst), true);
    /// assert_eq!(foo.load(Ordering::SeqCst), false);
    ///
    /// let foo = AtomicBool::new(false);
    /// assert_eq!(foo.fetch_not(Ordering::SeqCst), false);
    /// assert_eq!(foo.load(Ordering::SeqCst), true);
    /// ```
    #[inline]
    #[stable(feature = "atomic_bool_fetch_not", since = "1.81.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[cfg(target_has_atomic = "8")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const fn fetch_not(&self, order: Ordering) -> bool {
        self.fetch_xor(true, order)
    }

    /// 返回一个指向底层 [`bool`] 的可变指针。
    ///
    /// 对得到的布尔值进行非原子的读写可能导致数据竞争。
    /// 这个方法主要用于 FFI（和外部代码交互），那里的函数签名可能会用到
    /// `*mut bool`，而不是 `&AtomicBool`。
    ///
    /// 从这个原子类型的共享引用返回一个 `*mut` 指针是安全的，因为
    /// 原子类型是靠内部可变性（interior mutability，也就是通过共享引用也能修改）工作的。对原子类型的所有修改都是
    /// 通过共享引用来改变它的值，只要使用的是原子操作，就可以安全地这样做。
    /// 任何对返回的裸指针的使用都需要一个 `unsafe` 块，并且仍然必须遵守
    /// [内存模型][memory model]的要求。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```ignore (extern-declaration)
    /// # fn main() {
    /// use std::sync::atomic::AtomicBool;
    ///
    /// extern "C" {
    ///     fn my_atomic_op(arg: *mut bool);
    /// }
    ///
    /// let mut atomic = AtomicBool::new(true);
    /// unsafe {
    ///     my_atomic_op(atomic.as_ptr());
    /// }
    /// # }
    /// ```
    ///
    /// [memory model]: self#memory-model-for-atomic-accesses
    #[inline]
    #[stable(feature = "atomic_as_ptr", since = "1.70.0")]
    #[rustc_const_stable(feature = "atomic_as_ptr", since = "1.70.0")]
    #[lint::never_returns_null_ptr]
    #[lint::should_not_be_called_on_const_items]
    pub const fn as_ptr(&self) -> *mut bool {
        self.v.get().cast()
    }

    /// 它是 [`AtomicBool::try_update`] 的别名。
    #[inline]
    #[stable(feature = "atomic_fetch_update", since = "1.53.0")]
    #[cfg(target_has_atomic = "8")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    #[deprecated(
        since = "1.99.0",
        note = "renamed to `try_update` for consistency",
        suggestion = "try_update"
    )]
    pub fn fetch_update<F>(
        &self,
        set_order: Ordering,
        fetch_order: Ordering,
        f: F,
    ) -> Result<bool, bool>
    where
        F: FnMut(bool) -> Option<bool>,
    {
        self.try_update(set_order, fetch_order, f)
    }

    /// 取出当前的值，并对它应用一个会返回可选
    /// 新值的函数。返回一个 `Result`，内容是 `Ok(previous_value)`（如果函数
    /// 返回了 `Some(_)`），否则是 `Err(previous_value)`。
    ///
    /// 另请参阅：[`update`](`AtomicBool::update`)。
    ///
    /// 注意：如果在此期间这个值被
    /// 其他线程改过了，这个函数可能会被调用多次，
    /// 只要函数仍然返回 `Some(_)`；但
    /// 对存储的值来说，这个函数只会被应用一次。
    ///
    /// `try_update` 接收两个 [`Ordering`] 参数，用来描述这次操作的
    /// 内存顺序。第一个描述的是这次操作最终成功时所要求的
    /// 顺序，而第二个描述的是
    /// 读取操作所要求的顺序。它们分别对应的是成功顺序和失败顺序，来自
    /// [`AtomicBool::compare_exchange`]。
    ///
    /// 使用 [`Acquire`] 作为成功时的顺序，会让这次
    /// 操作的写入部分采用 [`Relaxed`]，而使用 [`Release`] 会让最终成功时的
    /// 读取采用 [`Relaxed`]。（失败的）读取顺序只能是 [`SeqCst`]、
    /// [`Acquire`] 或 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对
    /// `u8` 进行原子操作的平台上可用。
    ///
    /// # <a id="considerations"></a>注意事项
    ///
    /// 这个方法不是魔法；它不是由硬件提供的，它的行为也不像
    /// 临界区或互斥锁。
    ///
    /// 它是在原子的[比较并交换操作][compare-and-swap operation]之上实现的，因此
    /// 有 CAS 操作常见的缺点。尤其是，要小心 [ABA 问题][ABA problem]。
    ///
    /// [ABA Problem]: https://en.wikipedia.org/wiki/ABA_problem
    /// [compare-and-swap operation]: https://en.wikipedia.org/wiki/Compare-and-swap
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let x = AtomicBool::new(false);
    /// assert_eq!(x.try_update(Ordering::SeqCst, Ordering::SeqCst, |_| None), Err(false));
    /// assert_eq!(x.try_update(Ordering::SeqCst, Ordering::SeqCst, |x| Some(!x)), Ok(false));
    /// assert_eq!(x.try_update(Ordering::SeqCst, Ordering::SeqCst, |x| Some(!x)), Ok(true));
    /// assert_eq!(x.load(Ordering::SeqCst), false);
    /// ```
    #[inline]
    #[stable(feature = "atomic_try_update", since = "1.95.0")]
    #[cfg(target_has_atomic = "8")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn try_update(
        &self,
        set_order: Ordering,
        fetch_order: Ordering,
        mut f: impl FnMut(bool) -> Option<bool>,
    ) -> Result<bool, bool> {
        let mut prev = self.load(fetch_order);
        while let Some(next) = f(prev) {
            match self.compare_exchange_weak(prev, next, set_order, fetch_order) {
                x @ Ok(_) => return x,
                Err(next_prev) => prev = next_prev,
            }
        }
        Err(prev)
    }

    /// 取出当前的值，并对它应用一个会返回新值的函数。
    /// 新值会被存储起来，旧值会被返回。
    ///
    /// 另请参阅：[`try_update`](`AtomicBool::try_update`)。
    ///
    /// 注意：如果在此期间这个值被其他线程改过了，这个函数可能会被调用多次，
    /// 但对存储的值来说，这个函数只会被应用一次。
    ///
    /// `update` 接收两个 [`Ordering`] 参数，用来描述这次操作的
    /// 内存顺序。第一个描述的是这次操作最终成功时所要求的
    /// 顺序，而第二个描述的是
    /// 读取操作所要求的顺序。它们分别对应的是成功顺序和失败顺序，来自
    /// [`AtomicBool::compare_exchange`]。
    ///
    /// 使用 [`Acquire`] 作为成功时的顺序，会让这次操作的写入部分
    /// 采用 [`Relaxed`]，而使用 [`Release`] 会让最终成功时的读取
    /// 采用 [`Relaxed`]。（失败的）读取顺序只能是 [`SeqCst`]、[`Acquire`] 或 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对 `u8` 进行原子操作的平台上可用。
    ///
    /// # <a id="considerations"></a>注意事项
    ///
    /// 这个方法不是魔法；它不是由硬件提供的，它的行为也不像
    /// 临界区或互斥锁。
    ///
    /// 它是在原子的[比较并交换操作][compare-and-swap operation]之上实现的，因此
    /// 有 CAS 操作常见的缺点。尤其是，要小心 [ABA 问题][ABA problem]。
    ///
    /// [ABA Problem]: https://en.wikipedia.org/wiki/ABA_problem
    /// [compare-and-swap operation]: https://en.wikipedia.org/wiki/Compare-and-swap
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    ///
    /// use std::sync::atomic::{AtomicBool, Ordering};
    ///
    /// let x = AtomicBool::new(false);
    /// assert_eq!(x.update(Ordering::SeqCst, Ordering::SeqCst, |x| !x), false);
    /// assert_eq!(x.update(Ordering::SeqCst, Ordering::SeqCst, |x| !x), true);
    /// assert_eq!(x.load(Ordering::SeqCst), false);
    /// ```
    #[inline]
    #[stable(feature = "atomic_try_update", since = "1.95.0")]
    #[cfg(target_has_atomic = "8")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn update(
        &self,
        set_order: Ordering,
        fetch_order: Ordering,
        mut f: impl FnMut(bool) -> bool,
    ) -> bool {
        let mut prev = self.load(fetch_order);
        loop {
            match self.compare_exchange_weak(prev, f(prev), set_order, fetch_order) {
                Ok(x) => break x,
                Err(next_prev) => prev = next_prev,
            }
        }
    }
}

#[cfg(target_has_atomic_load_store = "ptr")]
impl<T> AtomicPtr<T> {
    /// 创建一个新的 `AtomicPtr`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::AtomicPtr;
    ///
    /// let ptr = &mut 5;
    /// let atomic_ptr = AtomicPtr::new(ptr);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_atomic_new", since = "1.24.0")]
    pub const fn new(p: *mut T) -> AtomicPtr<T> {
        // SAFETY:
        // `Atomic<T>` is essentially a transparent wrapper around `T`.
        unsafe { transmute(p) }
    }

    /// 用一个指针创建一个新的 `AtomicPtr`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{self, AtomicPtr};
    ///
    /// // Get a pointer to an allocated value
    /// let ptr: *mut *mut u8 = Box::into_raw(Box::new(std::ptr::null_mut()));
    ///
    /// assert!(ptr.cast::<AtomicPtr<u8>>().is_aligned());
    ///
    /// {
    ///     // Create an atomic view of the allocated value
    ///     let atomic = unsafe { AtomicPtr::from_ptr(ptr) };
    ///
    ///     // Use `atomic` for atomic operations, possibly share it with other threads
    ///     atomic.store(std::ptr::NonNull::dangling().as_ptr(), atomic::Ordering::Relaxed);
    /// }
    ///
    /// // It's ok to non-atomically access the value behind `ptr`,
    /// // since the reference to the atomic ended its lifetime in the block above
    /// assert!(!unsafe { *ptr }.is_null());
    ///
    /// // Deallocate the value
    /// unsafe { drop(Box::from_raw(ptr)) }
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * `ptr` 必须对齐到 `align_of::<AtomicPtr<T>>()`（注意，在某些平台上这
    ///   可能比 `align_of::<*mut T>()` 更大）。
    /// * `ptr` 必须在整个生命周期 `'a` 内对读取和写入都[有效][valid]。
    /// * 你必须遵守[原子访问的内存模型][Memory model for atomic accesses]。特别是，
    ///   不允许在没有同步的情况下混合相互冲突的原子访问和非原子访问，或者不同
    ///   大小的原子访问。
    ///
    /// [valid]: crate::ptr#safety
    /// [Memory model for atomic accesses]: self#memory-model-for-atomic-accesses
    #[inline]
    #[stable(feature = "atomic_from_ptr", since = "1.75.0")]
    #[rustc_const_stable(feature = "const_atomic_from_ptr", since = "1.84.0")]
    pub const unsafe fn from_ptr<'a>(ptr: *mut *mut T) -> &'a AtomicPtr<T> {
        // SAFETY: guaranteed by the caller
        unsafe { &*ptr.cast() }
    }

    /// 用一个指针创建一个指向 `AtomicPtr` 的新指针。
    ///
    /// 如果你想进行 volatile 原子访问，从而避免创建
    /// 一个指向目标位置的引用，这很有用。
    #[inline]
    #[unstable(feature = "atomic_volatile", issue = "158947")]
    pub const fn from_ptr_raw(ptr: *mut *mut T) -> *const AtomicPtr<T> {
        ptr.cast_const().cast()
    }

    /// 创建一个新的 `AtomicPtr`，用一个空指针初始化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(atomic_ptr_null)]
    /// use std::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let atomic_ptr = AtomicPtr::<()>::null();
    /// assert!(atomic_ptr.load(Ordering::Relaxed).is_null());
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "atomic_ptr_null", issue = "150733")]
    pub const fn null() -> AtomicPtr<T> {
        AtomicPtr::new(crate::ptr::null_mut())
    }

    /// 返回一个指向底层指针的可变引用。
    ///
    /// 这是安全的，因为可变引用保证了没有其他线程
    /// 在同时访问这个原子数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let mut data = 10;
    /// let mut atomic_ptr = AtomicPtr::new(&mut data);
    /// let mut other_data = 5;
    /// *atomic_ptr.get_mut() = &mut other_data;
    /// assert_eq!(unsafe { *atomic_ptr.load(Ordering::SeqCst) }, 5);
    /// ```
    #[inline]
    #[stable(feature = "atomic_access", since = "1.15.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    pub const fn get_mut(&mut self) -> &mut *mut T {
        // SAFETY:
        // `Atomic<T>` is essentially a transparent wrapper around `T`.
        unsafe { &mut *self.as_ptr() }
    }

    /// 获得对一个指针的原子访问。
    ///
    /// **注意：**这个函数只在 `AtomicPtr<T>` 和 `*const T` 具有相同对齐的目标平台上可用
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let mut data = 123;
    /// let mut some_ptr = &mut data as *mut i32;
    /// let a = AtomicPtr::from_mut(&mut some_ptr);
    /// let mut other_data = 456;
    /// a.store(&mut other_data, Ordering::Relaxed);
    /// assert_eq!(unsafe { *some_ptr }, 456);
    /// ```
    #[inline]
    #[cfg(target_has_atomic_primitive_alignment = "ptr")]
    #[stable(feature = "atomic_from_mut", since = "1.98.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    pub const fn from_mut(v: &mut *mut T) -> &mut Self {
        let [] = [(); align_of::<AtomicPtr<()>>() - align_of::<*mut ()>()];
        // SAFETY:
        //  - the mutable reference guarantees unique ownership.
        //  - the alignment of `*mut T` and `Self` is the same on all platforms
        //    supported by rust, as verified above.
        unsafe { &mut *(v as *mut *mut T as *mut Self) }
    }

    /// 获得对一个 `&mut [AtomicPtr]` 切片的非原子访问。
    ///
    /// 这是安全的，因为可变引用保证了没有其他线程
    /// 在同时访问这个原子数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```ignore-wasm
    /// use std::ptr::null_mut;
    /// use std::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let mut some_ptrs = [const { AtomicPtr::new(null_mut::<String>()) }; 10];
    ///
    /// let view: &mut [*mut String] = AtomicPtr::get_mut_slice(&mut some_ptrs);
    /// assert_eq!(view, [null_mut::<String>(); 10]);
    /// view
    ///     .iter_mut()
    ///     .enumerate()
    ///     .for_each(|(i, ptr)| *ptr = Box::into_raw(Box::new(format!("iteration#{i}"))));
    ///
    /// std::thread::scope(|s| {
    ///     for ptr in &some_ptrs {
    ///         s.spawn(move || {
    ///             let ptr = ptr.load(Ordering::Relaxed);
    ///             assert!(!ptr.is_null());
    ///
    ///             let name = unsafe { Box::from_raw(ptr) };
    ///             println!("Hello, {name}!");
    ///         });
    ///     }
    /// });
    /// ```
    #[inline]
    #[stable(feature = "atomic_from_mut", since = "1.98.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    pub const fn get_mut_slice(this: &mut [Self]) -> &mut [*mut T] {
        // SAFETY: the mutable reference guarantees unique ownership.
        unsafe { &mut *(this as *mut [Self] as *mut [*mut T]) }
    }

    /// 获得对一个指针切片的原子访问。
    ///
    /// **注意：**这个函数只在 `AtomicPtr<T>` 和 `*const T` 具有相同对齐的目标平台上可用
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```ignore-wasm
    /// use std::ptr::null_mut;
    /// use std::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let mut some_ptrs = [null_mut::<String>(); 10];
    /// let a = &*AtomicPtr::from_mut_slice(&mut some_ptrs);
    /// std::thread::scope(|s| {
    ///     for i in 0..a.len() {
    ///         s.spawn(move || {
    ///             let name = Box::new(format!("thread{i}"));
    ///             a[i].store(Box::into_raw(name), Ordering::Relaxed);
    ///         });
    ///     }
    /// });
    /// for p in some_ptrs {
    ///     assert!(!p.is_null());
    ///     let name = unsafe { Box::from_raw(p) };
    ///     println!("Hello, {name}!");
    /// }
    /// ```
    #[inline]
    #[cfg(target_has_atomic_primitive_alignment = "ptr")]
    #[stable(feature = "atomic_from_mut", since = "1.98.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    pub const fn from_mut_slice(v: &mut [*mut T]) -> &mut [Self] {
        // SAFETY:
        //  - the mutable reference guarantees unique ownership.
        //  - the alignment of `*mut T` and `Self` is the same on all platforms
        //    supported by rust, as verified above.
        unsafe { &mut *(v as *mut [*mut T] as *mut [Self]) }
    }

    /// 消费这个原子类型，并返回它包含的值。
    ///
    /// 这是安全的，因为按值传递 `self` 保证了没有其他线程
    /// 在同时访问这个原子数据。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::AtomicPtr;
    ///
    /// let mut data = 5;
    /// let atomic_ptr = AtomicPtr::new(&mut data);
    /// assert_eq!(unsafe { *atomic_ptr.into_inner() }, 5);
    /// ```
    #[inline]
    #[stable(feature = "atomic_access", since = "1.15.0")]
    #[rustc_const_stable(feature = "const_atomic_into_inner", since = "1.79.0")]
    pub const fn into_inner(self) -> *mut T {
        // SAFETY:
        // `Atomic<T>` is essentially a transparent wrapper around `T`.
        unsafe { transmute(self) }
    }

    /// 从这个指针加载一个值。
    ///
    /// `load` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。可能的值有 [`SeqCst`]、[`Acquire`] 和 [`Relaxed`]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `order` 是 [`Release`] 或 [`AcqRel`]，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let ptr = &mut 5;
    /// let some_ptr = AtomicPtr::new(ptr);
    ///
    /// let value = some_ptr.load(Ordering::Relaxed);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    pub const fn load(&self, order: Ordering) -> *mut T {
        // SAFETY: data races are prevented by atomic intrinsics.
        unsafe {
            atomic_load::<_, /* VOLATILE */ false>(self.as_ptr(), order)
        }
    }

    /// 从这个指针执行一次 volatile 原子加载。
    ///
    /// `load_volatile` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。可能的值有 [`SeqCst`]、[`Acquire`] 和 [`Relaxed`]。
    ///
    #[doc = include_str!("./atomic_load_volatile.md")]
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果违反了下面任何一个条件，行为就是未定义的：
    ///
    /// * `self` 必须对读取[有效][valid]，或者 `self` 必须指向
    ///   所有 Rust 分配之外的内存，并且从这块内存读取必须：
    ///   - 不会触发陷阱（trap），并且
    ///   - 不会导致任何 Rust 分配内部的内存被修改。
    ///
    /// * `self` 必须对齐到 `align_of::<AtomicPtr<T>>()`（注意，在某些平台上这
    ///   可能比 `align_of::<*mut T>()` 更大）。
    ///
    /// * 从 `self` 读取必须得到一个类型为 `*mut T` 的正确初始化的值。
    ///
    /// [valid]: core::ptr#safety
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `order` 是 [`Release`] 或 [`AcqRel`]，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 假设在 `MMIO_ADDR` 处有一个 MMIO 区域，它属于一个支持直接内存
    /// 访问的设备，我们可以像下面这样从该设备接收共享内存里的一个缓冲区：
    ///
    /// ```rust,no_run
    /// #![feature(atomic_volatile)]
    /// use std::sync::atomic::{fence, AtomicPtr, Ordering};
    /// use std::ptr;
    ///
    /// const MMIO_ADDR: *mut *mut u8 = ptr::without_provenance_mut(0xCAF0);
    /// let atomic_ptr = AtomicPtr::<u8>::from_ptr_raw(MMIO_ADDR);
    ///
    /// // Spin until we see a non-zero value.
    /// let buf = 'buf: loop {
    ///     let buf = unsafe { atomic_ptr.load_volatile(Ordering::Relaxed) };
    ///     if !buf.is_null() {
    ///         break 'buf buf;
    ///     }
    /// };
    /// // Synchronize with the store whose value we just read.
    /// // Note: a standard acquire fence may not be sufficient to synchronize with DMA devices.
    /// // Depending on your target, you may have to use inline assembly to emit a special fence.
    /// fence(Ordering::Acquire);
    ///
    /// // Now process the data in `buf`.
    /// ```
    #[inline]
    #[unstable(feature = "atomic_volatile", issue = "158947")]
    #[rustc_const_unstable(feature = "atomic_volatile", issue = "158947")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    pub const unsafe fn load_volatile(self: *const Self, order: Ordering) -> *mut T {
        // SAFETY: follows from our own safety requirements.
        unsafe {
            atomic_load::<_, /* VOLATILE */ true>(self.cast::<*mut T>(), order)
        }
    }

    /// 把一个值存入这个指针。
    ///
    /// `store` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。可能的值有 [`SeqCst`]、[`Release`] 和 [`Relaxed`]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `order` 是 [`Acquire`] 或 [`AcqRel`]，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let ptr = &mut 5;
    /// let some_ptr = AtomicPtr::new(ptr);
    ///
    /// let other_ptr = &mut 10;
    ///
    /// some_ptr.store(other_ptr, Ordering::Relaxed);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const fn store(&self, ptr: *mut T, order: Ordering) {
        // SAFETY: data races are prevented by atomic intrinsics.
        unsafe {
            atomic_store::<_, /* VOLATILE */ false>(self.as_ptr(), ptr, order);
        }
    }

    /// 向这个指针执行一次 volatile 原子写入。
    ///
    /// `store_volatile` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。可能的值有 [`SeqCst`]、[`Release`] 和 [`Relaxed`]。
    ///
    #[doc = include_str!("./atomic_store_volatile.md")]
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果违反了下面任何一个条件，行为就是未定义的：
    ///
    /// * `self` 必须对写入[有效][valid]，或者 `self` 必须指向
    ///   所有 Rust 分配之外的内存，并且向这块内存写入必须：
    ///   - 不会触发陷阱（trap），并且
    ///   - 不会导致任何 Rust 分配内部的内存被修改。
    ///
    /// * `self` 必须对齐到 `align_of::<AtomicPtr<T>>()`（注意，在某些平台上这
    ///   可能比 `align_of::<*mut T>()` 更大）。
    ///
    /// [valid]: core::ptr#safety
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `order` 是 [`Acquire`] 或 [`AcqRel`]，就会触发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 假设在 `MMIO_ADDR` 处有一个 MMIO 区域，它属于一个支持直接内存
    /// 访问的设备，我们可以像下面这样把共享内存里的一个缓冲区提交给该设备：
    ///
    /// ```rust,no_run
    /// #![feature(atomic_volatile)]
    /// use std::sync::atomic::{fence, AtomicPtr, Ordering};
    /// use std::ptr;
    ///
    /// const MMIO_ADDR: *mut *mut u8 = ptr::without_provenance_mut(0xCAF0);
    /// let atomic_ptr = AtomicPtr::<u8>::from_ptr_raw(MMIO_ADDR);
    ///
    /// // Prepare some data for the DMA device.
    /// # fn get_dma_buffer() -> *mut u8 { panic!() }
    /// let buf = get_dma_buffer();
    ///
    /// // Ensure the other side can synchronize with the store we do below.
    /// // Note: a standard release fence may not be sufficient to synchronize with DMA devices.
    /// // Depending on your target, you may have to use inline assembly to emit a special fence.
    /// fence(Ordering::Release);
    ///
    /// unsafe { atomic_ptr.store_volatile(buf, Ordering::Relaxed) };
    /// ```
    #[inline]
    #[unstable(feature = "atomic_volatile", issue = "158947")]
    #[rustc_const_unstable(feature = "atomic_volatile", issue = "158947")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const unsafe fn store_volatile(self: *const Self, ptr: *mut T, order: Ordering) {
        // SAFETY: follows from our own safety requirements.
        unsafe {
            atomic_store::<_, /* VOLATILE */ true>(self.cast::<*mut T>().cast_mut(), ptr, order);
        }
    }

    /// 把一个值存入这个指针，并返回之前的值。
    ///
    /// `swap` 接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。所有顺序模式都可以用。注意，使用
    /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
    /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对指针进行原子操作的平台
    /// 上可用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let ptr = &mut 5;
    /// let some_ptr = AtomicPtr::new(ptr);
    ///
    /// let other_ptr = &mut 10;
    ///
    /// let value = some_ptr.swap(other_ptr, Ordering::Relaxed);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
    #[cfg(target_has_atomic = "ptr")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub const fn swap(&self, ptr: *mut T, order: Ordering) -> *mut T {
        // SAFETY: data races are prevented by atomic intrinsics.
        unsafe { atomic_swap(self.as_ptr(), ptr, order) }
    }

    /// 如果当前值和 `current` 值相同，就把一个值存入这个指针。
    ///
    /// 返回值总是之前的值。如果它等于 `current`，那么
    /// 值就已经被更新了。
    ///
    /// `compare_and_swap` 也接收一个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。注意，即使使用的是 [`AcqRel`]，这次操作
    /// 也可能失败，于是只执行一次 `Acquire` 读取，而不具有 `Release` 语义。
    /// 如果发生了更新，使用 [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
    /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对指针进行原子操作的平台
    /// 上可用。
    ///
    /// # <a id="migrating-to-compare_exchange-and-compare_exchange_weak"></a>迁移到 `compare_exchange` 和 `compare_exchange_weak`
    ///
    /// `compare_and_swap` 等价于 `compare_exchange`，只是内存顺序
    /// 要按下面的方式映射：
    ///
    /// 原来的顺序 | 成功时 | 失败时
    /// -------- | ------- | -------
    /// Relaxed  | Relaxed | Relaxed
    /// Acquire  | Acquire | Acquire
    /// Release  | Release | Relaxed
    /// AcqRel   | AcqRel  | Acquire
    /// SeqCst   | SeqCst  | SeqCst
    ///
    /// `compare_and_swap` 和 `compare_exchange` 的返回类型也不同。你可以用
    /// `compare_exchange(...).unwrap_or_else(|x| x)` 来还原 `compare_and_swap` 的行为，
    /// 但在大多数情况下，更地道的做法是检查返回值是 `Ok` 还是 `Err`，
    /// 而不是根据读到的值来推断成功还是失败。
    ///
    /// 迁移时，请考虑改用 `compare_exchange_weak` 是否更合适。
    /// 即使比较成功，`compare_exchange_weak` 也允许虚假地失败，
    /// 这让编译器在“比较并交换”被用于循环中时
    /// 能生成更好的汇编代码。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let ptr = &mut 5;
    /// let some_ptr = AtomicPtr::new(ptr);
    ///
    /// let other_ptr = &mut 10;
    ///
    /// let value = some_ptr.compare_and_swap(ptr, other_ptr, Ordering::Relaxed);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[deprecated(
        since = "1.50.0",
        note = "Use `compare_exchange` or `compare_exchange_weak` instead"
    )]
    #[cfg(target_has_atomic = "ptr")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn compare_and_swap(&self, current: *mut T, new: *mut T, order: Ordering) -> *mut T {
        match self.compare_exchange(current, new, order, strongest_failure_ordering(order)) {
            Ok(x) => x,
            Err(x) => x,
        }
    }

    /// 如果当前值和 `current` 值相同，就把一个值存入这个指针。
    ///
    /// 返回值是一个结果，它表明新值是否已经写入，并
    /// 包含之前的值。成功时，这个值保证等于 `current`。
    ///
    /// `compare_exchange` 接收两个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。`success` 描述的是在比较成功时
    /// 所执行的“读取-修改-写入”操作要求的顺序，这里说的比较是和 `current` 进行比较。
    /// `failure` 描述的是比较失败时
    /// 所执行的读取操作要求的顺序。使用 [`Acquire`] 作为成功时的顺序，会让这次操作的写入部分
    /// 采用 [`Relaxed`]，而使用 [`Release`] 会让成功时的读取
    /// [`Relaxed`]。失败时的顺序只能是 [`SeqCst`]、[`Acquire`] 或 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对指针进行原子操作的平台
    /// 上可用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let ptr = &mut 5;
    /// let some_ptr = AtomicPtr::new(ptr);
    ///
    /// let other_ptr = &mut 10;
    ///
    /// let value = some_ptr.compare_exchange(ptr, other_ptr,
    ///                                       Ordering::SeqCst, Ordering::Relaxed);
    /// ```
    ///
    /// # <a id="considerations"></a>注意事项
    ///
    /// `compare_exchange` 是一种[比较并交换操作][compare-and-swap operation]，因此有 CAS 操作
    /// 常见的缺点。尤其是，先读取这个值，再配合之前的那次读取进行一次成功的
    /// `compare_exchange`，*并不能确保*其他线程没有
    /// 在这期间改变过这个值！通常重要的是，当*相等*检查
    /// 被用在 `compare_exchange` 里来检查某个值的*同一性*时，但相等
    /// 并不一定意味着同一。对指针来说这是特别常见的情况，因为
    /// 一个指针持有相同的地址，并不意味着那个地址上存在同一个对象！
    /// 在这种情况下，`compare_exchange` 可能导致 [ABA 问题][ABA problem]。
    ///
    /// [ABA Problem]: https://en.wikipedia.org/wiki/ABA_problem
    /// [compare-and-swap operation]: https://en.wikipedia.org/wiki/Compare-and-swap
    #[inline]
    #[stable(feature = "extended_compare_and_swap", since = "1.10.0")]
    #[cfg(target_has_atomic = "ptr")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn compare_exchange(
        &self,
        current: *mut T,
        new: *mut T,
        success: Ordering,
        failure: Ordering,
    ) -> Result<*mut T, *mut T> {
        // SAFETY: data races are prevented by atomic intrinsics.
        unsafe { atomic_compare_exchange(self.as_ptr(), current, new, success, failure) }
    }

    /// 如果当前值和 `current` 值相同，就把一个值存入这个指针。
    ///
    /// 和 [`AtomicPtr::compare_exchange`] 不同，即使比较
    /// 成功，这个函数也允许虚假地失败，这能让某些平台上生成更高效的代码。
    /// 返回值是一个结果，它表明新值是否已经写入，并
    /// 包含之前的值。
    ///
    /// `compare_exchange_weak` 接收两个 [`Ordering`] 参数，用来描述此次操作的
    /// 内存顺序。`success` 描述的是在比较成功时
    /// 所执行的“读取-修改-写入”操作要求的顺序，这里说的比较是和 `current` 进行比较。
    /// `failure` 描述的是比较失败时
    /// 所执行的读取操作要求的顺序。使用 [`Acquire`] 作为成功时的顺序，会让这次操作的写入部分
    /// 采用 [`Relaxed`]，而使用 [`Release`] 会让成功时的读取
    /// [`Relaxed`]。失败时的顺序只能是 [`SeqCst`]、[`Acquire`] 或 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对指针进行原子操作的平台
    /// 上可用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let some_ptr = AtomicPtr::new(&mut 5);
    ///
    /// let new = &mut 10;
    /// let mut old = some_ptr.load(Ordering::Relaxed);
    /// loop {
    ///     match some_ptr.compare_exchange_weak(old, new, Ordering::SeqCst, Ordering::Relaxed) {
    ///         Ok(_) => break,
    ///         Err(x) => old = x,
    ///     }
    /// }
    /// ```
    ///
    /// # <a id="considerations"></a>注意事项
    ///
    /// `compare_exchange` 是一种[比较并交换操作][compare-and-swap operation]，因此有 CAS 操作
    /// 常见的缺点。尤其是，先读取这个值，再配合之前的那次读取进行一次成功的
    /// `compare_exchange`，*并不能确保*其他线程没有
    /// 在这期间改变过这个值！通常重要的是，当*相等*检查
    /// 被用在 `compare_exchange` 里来检查某个值的*同一性*时，但相等
    /// 并不一定意味着同一。对指针来说这是特别常见的情况，因为
    /// 一个指针持有相同的地址，并不意味着那个地址上存在同一个对象！
    /// 在这种情况下，`compare_exchange` 可能导致 [ABA 问题][ABA problem]。
    ///
    /// [ABA Problem]: https://en.wikipedia.org/wiki/ABA_problem
    /// [compare-and-swap operation]: https://en.wikipedia.org/wiki/Compare-and-swap
    #[inline]
    #[stable(feature = "extended_compare_and_swap", since = "1.10.0")]
    #[cfg(target_has_atomic = "ptr")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn compare_exchange_weak(
        &self,
        current: *mut T,
        new: *mut T,
        success: Ordering,
        failure: Ordering,
    ) -> Result<*mut T, *mut T> {
        // SAFETY: This intrinsic is unsafe because it operates on a raw pointer
        // but we know for sure that the pointer is valid (we just got it from
        // an `UnsafeCell` that we have by reference) and the atomic operation
        // itself allows us to safely mutate the `UnsafeCell` contents.
        unsafe { atomic_compare_exchange_weak(self.as_ptr(), current, new, success, failure) }
    }

    /// 它是 [`AtomicPtr::try_update`] 的别名。
    #[inline]
    #[stable(feature = "atomic_fetch_update", since = "1.53.0")]
    #[cfg(target_has_atomic = "ptr")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    #[deprecated(
        since = "1.99.0",
        note = "renamed to `try_update` for consistency",
        suggestion = "try_update"
    )]
    pub fn fetch_update<F>(
        &self,
        set_order: Ordering,
        fetch_order: Ordering,
        f: F,
    ) -> Result<*mut T, *mut T>
    where
        F: FnMut(*mut T) -> Option<*mut T>,
    {
        self.try_update(set_order, fetch_order, f)
    }
    /// 取出当前的值，并对它应用一个会返回可选
    /// 新值的函数。返回一个 `Result`，内容是 `Ok(previous_value)`（如果函数
    /// 返回了 `Some(_)`），否则是 `Err(previous_value)`。
    ///
    /// 另请参阅：[`update`](`AtomicPtr::update`)。
    ///
    /// 注意：如果在此期间这个值被
    /// 其他线程改过了，这个函数可能会被调用多次，
    /// 只要函数仍然返回 `Some(_)`；但
    /// 对存储的值来说，这个函数只会被应用一次。
    ///
    /// `try_update` 接收两个 [`Ordering`] 参数，用来描述这次操作的
    /// 内存顺序。第一个描述的是这次操作最终成功时所要求的
    /// 顺序，而第二个描述的是
    /// 读取操作所要求的顺序。它们分别对应的是成功顺序和失败顺序，来自
    /// [`AtomicPtr::compare_exchange`]。
    ///
    /// 使用 [`Acquire`] 作为成功时的顺序，会让这次操作的写入部分
    /// 采用 [`Relaxed`]，而使用 [`Release`] 会让最终成功时的读取
    /// 采用 [`Relaxed`]。（失败的）读取顺序只能是 [`SeqCst`]、
    /// [`Acquire`] 或 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对指针进行原子操作的平台
    /// 上可用。
    ///
    /// # <a id="considerations"></a>注意事项
    ///
    /// 这个方法不是魔法；它不是由硬件提供的，它的行为也不像
    /// 临界区或互斥锁。
    ///
    /// 它是在原子的[比较并交换操作][compare-and-swap operation]之上实现的，因此
    /// 有 CAS 操作常见的缺点。尤其是，要小心 [ABA 问题][ABA problem]，
    /// 它对指针来说是一个特别常见的陷阱！
    ///
    /// [ABA Problem]: https://en.wikipedia.org/wiki/ABA_problem
    /// [compare-and-swap operation]: https://en.wikipedia.org/wiki/Compare-and-swap
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let ptr: *mut _ = &mut 5;
    /// let some_ptr = AtomicPtr::new(ptr);
    ///
    /// let new: *mut _ = &mut 10;
    /// assert_eq!(some_ptr.try_update(Ordering::SeqCst, Ordering::SeqCst, |_| None), Err(ptr));
    /// let result = some_ptr.try_update(Ordering::SeqCst, Ordering::SeqCst, |x| {
    ///     if x == ptr {
    ///         Some(new)
    ///     } else {
    ///         None
    ///     }
    /// });
    /// assert_eq!(result, Ok(ptr));
    /// assert_eq!(some_ptr.load(Ordering::SeqCst), new);
    /// ```
    #[inline]
    #[stable(feature = "atomic_try_update", since = "1.95.0")]
    #[cfg(target_has_atomic = "ptr")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn try_update(
        &self,
        set_order: Ordering,
        fetch_order: Ordering,
        mut f: impl FnMut(*mut T) -> Option<*mut T>,
    ) -> Result<*mut T, *mut T> {
        let mut prev = self.load(fetch_order);
        while let Some(next) = f(prev) {
            match self.compare_exchange_weak(prev, next, set_order, fetch_order) {
                x @ Ok(_) => return x,
                Err(next_prev) => prev = next_prev,
            }
        }
        Err(prev)
    }

    /// 取出当前的值，并对它应用一个会返回新值的函数。
    /// 新值会被存储起来，旧值会被返回。
    ///
    /// 另请参阅：[`try_update`](`AtomicPtr::try_update`)。
    ///
    /// 注意：如果在此期间这个值被其他线程改过了，这个函数可能会被调用多次，
    /// 但对存储的值来说，这个函数只会被应用一次。
    ///
    /// `update` 接收两个 [`Ordering`] 参数，用来描述这次操作的
    /// 内存顺序。第一个描述的是这次操作最终成功时所要求的
    /// 顺序，而第二个描述的是
    /// 读取操作所要求的顺序。它们分别对应的是成功顺序和失败顺序，来自
    /// [`AtomicPtr::compare_exchange`]。
    ///
    /// 使用 [`Acquire`] 作为成功时的顺序，会让这次操作的写入部分
    /// 采用 [`Relaxed`]，而使用 [`Release`] 会让最终成功时的读取
    /// 采用 [`Relaxed`]。（失败的）读取顺序只能是 [`SeqCst`]、[`Acquire`] 或 [`Relaxed`]。
    ///
    /// **注意：**这个方法只在支持对指针进行原子操作的平台
    /// 上可用。
    ///
    /// # <a id="considerations"></a>注意事项
    ///
    /// 这个方法不是魔法；它不是由硬件提供的，它的行为也不像
    /// 临界区或互斥锁。
    ///
    /// 它是在原子的[比较并交换操作][compare-and-swap operation]之上实现的，因此
    /// 有 CAS 操作常见的缺点。尤其是，要小心 [ABA 问题][ABA problem]，
    /// 它对指针来说是一个特别常见的陷阱！
    ///
    /// [ABA Problem]: https://en.wikipedia.org/wiki/ABA_problem
    /// [compare-and-swap operation]: https://en.wikipedia.org/wiki/Compare-and-swap
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    ///
    /// use std::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let ptr: *mut _ = &mut 5;
    /// let some_ptr = AtomicPtr::new(ptr);
    ///
    /// let new: *mut _ = &mut 10;
    /// let result = some_ptr.update(Ordering::SeqCst, Ordering::SeqCst, |_| new);
    /// assert_eq!(result, ptr);
    /// assert_eq!(some_ptr.load(Ordering::SeqCst), new);
    /// ```
    #[inline]
    #[stable(feature = "atomic_try_update", since = "1.95.0")]
    #[cfg(target_has_atomic = "ptr")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn update(
        &self,
        set_order: Ordering,
        fetch_order: Ordering,
        mut f: impl FnMut(*mut T) -> *mut T,
    ) -> *mut T {
        let mut prev = self.load(fetch_order);
        loop {
            match self.compare_exchange_weak(prev, f(prev), set_order, fetch_order) {
                Ok(x) => break x,
                Err(next_prev) => prev = next_prev,
            }
        }
    }

    /// 通过加上 `val`（以 `T` 为单位）来偏移指针的地址，
    /// 并返回之前的指针。
    ///
    /// 这等价于用 [`wrapping_add`] 原子地执行
    /// `ptr = ptr.wrapping_add(val);` 的等价操作。
    ///
    /// 这个方法以 `T` 为单位操作，这意味着它不能用来
    /// 把指针偏移一个不是
    /// `size_of::<T>()` 整数倍的数量。这有时很不方便，因为你可能想
    /// 使用一个故意没对齐的指针。在这种情况下，你可以
    /// 改用 [`fetch_byte_add`](Self::fetch_byte_add) 方法。
    ///
    /// `fetch_ptr_add` 接收一个 [`Ordering`] 参数，用来描述这次操作的
    /// 内存顺序。所有顺序模式都可以用。注意，
    /// 使用 [`Acquire`] 会让这次操作的写入部分采用
    /// [`Relaxed`]，而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意**：这个方法只在支持对
    /// [`AtomicPtr`] 进行原子操作的平台上可用。
    ///
    /// [`wrapping_add`]: pointer::wrapping_add
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let atom = AtomicPtr::<i64>::new(core::ptr::null_mut());
    /// assert_eq!(atom.fetch_ptr_add(1, Ordering::Relaxed).addr(), 0);
    /// // Note: units of `size_of::<i64>()`.
    /// assert_eq!(atom.load(Ordering::Relaxed).addr(), 8);
    /// ```
    #[inline]
    #[cfg(target_has_atomic = "ptr")]
    #[stable(feature = "strict_provenance_atomic_ptr", since = "1.91.0")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn fetch_ptr_add(&self, val: usize, order: Ordering) -> *mut T {
        self.fetch_byte_add(val.wrapping_mul(size_of::<T>()), order)
    }

    /// 通过减去 `val`（以 `T` 为单位）来偏移指针的地址，
    /// 并返回之前的指针。
    ///
    /// 这等价于用 [`wrapping_sub`] 原子地执行
    /// 等价于 `ptr = ptr.wrapping_sub(val);`。
    ///
    /// 这个方法以 `T` 为单位操作，这意味着它不能用来
    /// 把指针偏移一个不是
    /// `size_of::<T>()` 整数倍的数量。这有时很不方便，因为你可能想
    /// 使用一个故意没对齐的指针。在这种情况下，你可以
    /// 改用 [`fetch_byte_sub`](Self::fetch_byte_sub) 方法。
    ///
    /// `fetch_ptr_sub` 接收一个 [`Ordering`] 参数，用来描述这次操作的
    /// 内存顺序。所有顺序模式都可以用。注意，
    /// 使用 [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
    /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意**：这个方法只在支持对
    /// [`AtomicPtr`] 进行原子操作的平台上可用。
    ///
    /// [`wrapping_sub`]: pointer::wrapping_sub
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let array = [1i32, 2i32];
    /// let atom = AtomicPtr::new(array.as_ptr().wrapping_add(1) as *mut _);
    ///
    /// assert!(core::ptr::eq(
    ///     atom.fetch_ptr_sub(1, Ordering::Relaxed),
    ///     &array[1],
    /// ));
    /// assert!(core::ptr::eq(atom.load(Ordering::Relaxed), &array[0]));
    /// ```
    #[inline]
    #[cfg(target_has_atomic = "ptr")]
    #[stable(feature = "strict_provenance_atomic_ptr", since = "1.91.0")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn fetch_ptr_sub(&self, val: usize, order: Ordering) -> *mut T {
        self.fetch_byte_sub(val.wrapping_mul(size_of::<T>()), order)
    }

    /// 通过加上 `val` *字节*来偏移指针的地址，并返回
    /// 之前的指针。
    ///
    /// 这等价于用 [`wrapping_byte_add`] 原子地
    /// 执行 `ptr = ptr.wrapping_byte_add(val)`。
    ///
    /// `fetch_byte_add` 接收一个 [`Ordering`] 参数，用来描述这次操作的
    /// 内存顺序。所有顺序模式都可以用。注意，
    /// 使用 [`Acquire`] 会让这次操作的写入部分采用
    /// [`Relaxed`]，而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意**：这个方法只在支持对
    /// [`AtomicPtr`] 进行原子操作的平台上可用。
    ///
    /// [`wrapping_byte_add`]: pointer::wrapping_byte_add
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let atom = AtomicPtr::<i64>::new(core::ptr::null_mut());
    /// assert_eq!(atom.fetch_byte_add(1, Ordering::Relaxed).addr(), 0);
    /// // Note: in units of bytes, not `size_of::<i64>()`.
    /// assert_eq!(atom.load(Ordering::Relaxed).addr(), 1);
    /// ```
    #[inline]
    #[cfg(target_has_atomic = "ptr")]
    #[stable(feature = "strict_provenance_atomic_ptr", since = "1.91.0")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn fetch_byte_add(&self, val: usize, order: Ordering) -> *mut T {
        // SAFETY: data races are prevented by atomic intrinsics.
        unsafe { atomic_add(self.as_ptr(), val, order).cast() }
    }

    /// 通过减去 `val` *字节*来偏移指针的地址，并返回
    /// 之前的指针。
    ///
    /// 这等价于用 [`wrapping_byte_sub`] 原子地
    /// 执行 `ptr = ptr.wrapping_byte_sub(val)`。
    ///
    /// `fetch_byte_sub` 接收一个 [`Ordering`] 参数，用来描述这次操作的
    /// 内存顺序。所有顺序模式都可以用。注意，
    /// 使用 [`Acquire`] 会让这次操作的写入部分采用
    /// [`Relaxed`]，而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意**：这个方法只在支持对
    /// [`AtomicPtr`] 进行原子操作的平台上可用。
    ///
    /// [`wrapping_byte_sub`]: pointer::wrapping_byte_sub
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let mut arr = [0i64, 1];
    /// let atom = AtomicPtr::<i64>::new(&raw mut arr[1]);
    /// assert_eq!(atom.fetch_byte_sub(8, Ordering::Relaxed).addr(), (&raw const arr[1]).addr());
    /// assert_eq!(atom.load(Ordering::Relaxed).addr(), (&raw const arr[0]).addr());
    /// ```
    #[inline]
    #[cfg(target_has_atomic = "ptr")]
    #[stable(feature = "strict_provenance_atomic_ptr", since = "1.91.0")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn fetch_byte_sub(&self, val: usize, order: Ordering) -> *mut T {
        // SAFETY: data races are prevented by atomic intrinsics.
        unsafe { atomic_sub(self.as_ptr(), val, order).cast() }
    }

    /// 对当前指针的地址进行按位“或”运算，
    /// 另一个操作数是参数 `val`，然后存储一个指针，它带有当前指针的来源信息（provenance）
    /// 和运算得到的地址。
    ///
    /// 这等价于用 [`map_addr`] 原子地执行
    /// `ptr = ptr.map_addr(|a| a | val)`。这可以用在带标记的
    /// 指针方案里，用来原子地设置标记位。
    ///
    /// **注意**：这个操作返回的是之前的值。要在不丢失来源信息的情况下计算出
    /// 存储的值，你可以使用 [`map_addr`]。例如：
    /// `a.fetch_or(val).map_addr(|a| a | val)`。
    ///
    /// `fetch_or` 接收一个 [`Ordering`] 参数，用来描述这次操作的
    /// 内存顺序。所有顺序模式都可以用。注意，
    /// 使用 [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
    /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意**：这个方法只在支持对
    /// [`AtomicPtr`] 进行原子操作的平台上可用。
    ///
    /// 这个 API 以及它声称的语义是严格的来源信息（Strict Provenance）
    /// 实验的一部分，请参阅 [`ptr` 的模块文档][crate::ptr]，
    /// 那里有细节。
    ///
    /// [`map_addr`]: pointer::map_addr
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let pointer = &mut 3i64 as *mut i64;
    ///
    /// let atom = AtomicPtr::<i64>::new(pointer);
    /// // Tag the bottom bit of the pointer.
    /// assert_eq!(atom.fetch_or(1, Ordering::Relaxed).addr() & 1, 0);
    /// // Extract and untag.
    /// let tagged = atom.load(Ordering::Relaxed);
    /// assert_eq!(tagged.addr() & 1, 1);
    /// assert_eq!(tagged.map_addr(|p| p & !1), pointer);
    /// ```
    #[inline]
    #[cfg(target_has_atomic = "ptr")]
    #[stable(feature = "strict_provenance_atomic_ptr", since = "1.91.0")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn fetch_or(&self, val: usize, order: Ordering) -> *mut T {
        // SAFETY: data races are prevented by atomic intrinsics.
        unsafe { atomic_or(self.as_ptr(), val, order).cast() }
    }

    /// 对当前指针的地址
    /// 和参数 `val` 进行按位“与”运算，然后存储一个指针，它带有
    /// 当前指针的来源信息（provenance）和运算得到的地址。
    ///
    /// 这相当于用 [`map_addr`] 以原子方式（中间过程不会被其他线程看到）执行
    /// `ptr = ptr.map_addr(|a| a & val)`。用带标记的指针（用地址中的几位存放标记）时，
    /// 可以这样以原子方式清除标记位。
    ///
    /// **注意**：此操作返回的是原来的值。如果想算出写入后的值，
    /// 又不丢失来源信息（指针来自哪块内存），可以用 [`map_addr`]。例如：
    /// `a.fetch_and(val).map_addr(|a| a & val)`。
    ///
    /// `fetch_and` 接收一个 [`Ordering`] 参数，用来指定此次操作的内存顺序
    /// （规定不同线程如何看到读写的先后）。所有顺序都可用。注意，
    /// 使用 [`Acquire`] 会让操作的写入部分采用 [`Relaxed`]，
    /// 使用 [`Release`] 则会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
    /// [`AtomicPtr`]。
    ///
    /// 这个 API（供程序调用的接口）及其声明的行为属于严格来源（Strict Provenance）实验的一部分。
    /// 请看 [`ptr` 的模块文档][crate::ptr]，
    /// 了解详情。
    ///
    /// [`map_addr`]: pointer::map_addr
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let pointer = &mut 3i64 as *mut i64;
    /// // A tagged pointer
    /// let atom = AtomicPtr::<i64>::new(pointer.map_addr(|a| a | 1));
    /// assert_eq!(atom.fetch_or(1, Ordering::Relaxed).addr() & 1, 1);
    /// // Untag, and extract the previously tagged pointer.
    /// let untagged = atom.fetch_and(!1, Ordering::Relaxed)
    ///     .map_addr(|a| a & !1);
    /// assert_eq!(untagged, pointer);
    /// ```
    #[inline]
    #[cfg(target_has_atomic = "ptr")]
    #[stable(feature = "strict_provenance_atomic_ptr", since = "1.91.0")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn fetch_and(&self, val: usize, order: Ordering) -> *mut T {
        // SAFETY: data races are prevented by atomic intrinsics.
        unsafe { atomic_and(self.as_ptr(), val, order).cast() }
    }

    /// 对当前指针的地址做按位异或（逐位比较，两位不同时结果为 1），
    /// 另一个运算数是参数 `val`。操作会写入一个新指针，
    /// 它保留当前指针的来源信息，地址则换成运算结果。
    ///
    /// 这相当于用 [`map_addr`] 以原子方式执行
    /// `ptr = ptr.map_addr(|a| a ^ val)`。用带标记的指针时，
    /// 可以这样以原子方式翻转标记位。
    ///
    /// **注意**：此操作返回的是原来的值。如果想算出写入后的值，
    /// 又不丢失来源信息，可以用 [`map_addr`]。例如：
    /// `a.fetch_xor(val).map_addr(|a| a ^ val)`。
    ///
    /// `fetch_xor` 接收一个 [`Ordering`] 参数，用来指定此次操作的
    /// 内存顺序。所有顺序都可用。注意，
    /// 使用 [`Acquire`] 会让操作的写入部分采用 [`Relaxed`]，
    /// 使用 [`Release`] 则会让读取部分采用 [`Relaxed`]。
    ///
    /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
    /// [`AtomicPtr`]。
    ///
    /// 这个 API 及其声明的行为属于严格来源（Strict Provenance，即跟踪指针来自哪块内存）实验的一部分。
    /// 请看 [`ptr` 的模块文档][crate::ptr]，
    /// 了解详情。
    ///
    /// [`map_addr`]: pointer::map_addr
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::sync::atomic::{AtomicPtr, Ordering};
    ///
    /// let pointer = &mut 3i64 as *mut i64;
    /// let atom = AtomicPtr::<i64>::new(pointer);
    ///
    /// // Toggle a tag bit on the pointer.
    /// atom.fetch_xor(1, Ordering::Relaxed);
    /// assert_eq!(atom.load(Ordering::Relaxed).addr() & 1, 1);
    /// ```
    #[inline]
    #[cfg(target_has_atomic = "ptr")]
    #[stable(feature = "strict_provenance_atomic_ptr", since = "1.91.0")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    #[lint::should_not_be_called_on_const_items]
    pub fn fetch_xor(&self, val: usize, order: Ordering) -> *mut T {
        // SAFETY: data races are prevented by atomic intrinsics.
        unsafe { atomic_xor(self.as_ptr(), val, order).cast() }
    }

    /// 返回一个指向底层指针的可变指针（可用来修改所指的值）。
    ///
    /// 通过返回的指针做非原子读写，可能造成数据竞争（同时访问同处内存，至少一次是写入，且没有同步）。
    /// 此方法主要用于 FFI（让 Rust 和其他语言互相调用的接口）。这时函数签名（函数的参数和返回类型）里可能用
    /// `*mut *mut T`，而不用 `&AtomicPtr<T>`。
    ///
    /// 从这个原子值的共享引用（可供多处使用的引用）返回 `*mut` 指针是安全的，因为
    /// 原子类型支持内部可变性（能通过共享引用修改里面的值）。每次修改都通过共享引用进行，
    /// 只要用原子操作，就能安全地改值。要使用
    /// 返回的裸指针（没有引用那样的安全检查的指针），必须写在 `unsafe` 块里，并且仍要遵守
    /// [内存模型][memory model]（内存访问的规则）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```ignore (extern-declaration)
    /// use std::sync::atomic::AtomicPtr;
    ///
    /// extern "C" {
    ///     fn my_atomic_op(arg: *mut *mut u32);
    /// }
    ///
    /// let mut value = 17;
    /// let atomic = AtomicPtr::new(&mut value);
    ///
    /// // SAFETY: Safe as long as `my_atomic_op` is atomic.
    /// unsafe {
    ///     my_atomic_op(atomic.as_ptr());
    /// }
    /// ```
    ///
    /// [memory model]: self#memory-model-for-atomic-accesses
    #[inline]
    #[stable(feature = "atomic_as_ptr", since = "1.70.0")]
    #[rustc_const_stable(feature = "atomic_as_ptr", since = "1.70.0")]
    #[lint::never_returns_null_ptr]
    pub const fn as_ptr(&self) -> *mut *mut T {
        self.v.get().cast()
    }
}

#[cfg(target_has_atomic_load_store = "8")]
#[stable(feature = "atomic_bool_from", since = "1.24.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<bool> for AtomicBool {
    /// 把 `bool` 转成 `AtomicBool`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::sync::atomic::AtomicBool;
    /// let atomic_bool = AtomicBool::from(true);
    /// assert_eq!(format!("{atomic_bool:?}"), "true")
    /// ```
    #[inline]
    fn from(b: bool) -> Self {
        Self::new(b)
    }
}

#[cfg(target_has_atomic_load_store = "ptr")]
#[stable(feature = "atomic_from", since = "1.23.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<*mut T> for AtomicPtr<T> {
    /// 把 `*mut T` 转成 `AtomicPtr<T>`。
    #[inline]
    fn from(p: *mut T) -> Self {
        Self::new(p)
    }
}

#[allow(unused_macros)] // This macro ends up being unused on some architectures.
macro_rules! if_8_bit {
    (u8, $( yes = [$($yes:tt)*], )? $( no = [$($no:tt)*], )? ) => { concat!("", $($($yes)*)?) };
    (i8, $( yes = [$($yes:tt)*], )? $( no = [$($no:tt)*], )? ) => { concat!("", $($($yes)*)?) };
    ($_:ident, $( yes = [$($yes:tt)*], )? $( no = [$($no:tt)*], )? ) => { concat!("", $($($no)*)?) };
}

#[cfg(any(target_has_atomic_load_store, doc))]
macro_rules! atomic_int {
    ($cfg_base:meta,
     $cfg_cas:meta,
     $cfg_align:meta,
     $stable:meta,
     $stable_cxchg:meta,
     $stable_debug:meta,
     $stable_access:meta,
     $stable_from:meta,
     $stable_nand:meta,
     $const_stable_new:meta,
     $const_stable_into_inner:meta,
     $s_int_type:literal,
     $extra_feature:expr,
     $min_fn:ident, $max_fn:ident,
     $align:expr,
     $int_type:ident $atomic_type:ident) => {
        /// 一种能在线程之间安全共享的原子整数类型。
        ///
        /// 这个类型的
        #[doc = if_8_bit!(
            $int_type,
            yes = ["大小、对齐和位有效性"],
            no = ["大小和位有效性"],
        )]
        /// 与底层整数类型 [`
        #[doc = $s_int_type]
        /// `] 相同。
        #[doc = if_8_bit! {
            $int_type,
            no = [
                "不过，这个类型的对齐值总是等于它的",
                "大小，即使在 [`", $s_int_type, "`] 的对齐值更小的",
                "目标平台上也是如此。"
            ],
        }]
        ///
        /// 想了解原子类型与
        /// 非原子类型的区别，以及这个类型的可移植性（能在哪些平台上使用），
        /// 请查看[模块文档][module-level documentation]。
        ///
        /// **注意：** 此类型只在支持以下操作的平台上可用：
        /// 对这个底层整数类型做原子读取和写入：[`
        #[doc = $s_int_type]
        /// `]。
        ///
        /// [module-level documentation]: crate::sync::atomic
        #[$stable]
        pub type $atomic_type = Atomic<$int_type>;

        #[$stable]
        impl Default for $atomic_type {
            #[inline]
            fn default() -> Self {
                Self::new(Default::default())
            }
        }

        #[$stable_from]
        #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
        const impl From<$int_type> for $atomic_type {
            #[doc = concat!("把一个 `", stringify!($int_type), "` 转换成 `", stringify!($atomic_type), "`。")]
            #[inline]
            fn from(v: $int_type) -> Self { Self::new(v) }
        }

        #[$stable_debug]
        impl fmt::Debug for $atomic_type {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Debug::fmt(&self.load(Ordering::Relaxed), f)
            }
        }

        impl $atomic_type {
            /// 创建一个新的原子整数。
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_base, doc = "```")]
            #[cfg_attr(not($cfg_base), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::", stringify!($atomic_type), ";")]
            ///
            #[doc = concat!("let atomic_forty_two = ", stringify!($atomic_type), "::new(42);")]
            /// ```
            #[inline]
            #[$stable]
            #[$const_stable_new]
            #[must_use]
            pub const fn new(v: $int_type) -> Self {
                // SAFETY:
                // `Atomic<T>` is essentially a transparent wrapper around `T`.
                unsafe { transmute(v) }
            }

            /// 从指针创建一个指向原子整数的新引用。
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_base, doc = "```rust")]
            #[cfg_attr(not($cfg_base), doc = "```rust,compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{self, ", stringify!($atomic_type), "};")]
            ///
            /// // Get a pointer to an allocated value
            #[doc = concat!("let ptr: *mut ", stringify!($int_type), " = Box::into_raw(Box::new(0));")]
            ///
            #[doc = concat!("assert!(ptr.cast::<", stringify!($atomic_type), ">().is_aligned());")]
            ///
            /// {
            ///     // Create an atomic view of the allocated value
            // SAFETY: this is a doc comment, tidy, it can't hurt you (also guaranteed by the construction of `ptr` and the assert above)
            #[doc = concat!("    let atomic = unsafe {", stringify!($atomic_type), "::from_ptr(ptr) };")]
            ///
            ///     // Use `atomic` for atomic operations, possibly share it with other threads
            ///     atomic.store(1, atomic::Ordering::Relaxed);
            /// }
            ///
            /// // It's ok to non-atomically access the value behind `ptr`,
            /// // since the reference to the atomic ended its lifetime in the block above
            /// assert_eq!(unsafe { *ptr }, 1);
            ///
            /// // Deallocate the value
            /// unsafe { drop(Box::from_raw(ptr)) }
            /// ```
            ///
            /// # <a id="safety"></a>安全要求
            ///
            /// * `ptr` 必须满足以下对齐要求（地址得是指定数值的整数倍）：
            #[doc = concat!("  `align_of::<", stringify!($atomic_type), ">()`")]
            #[doc = if_8_bit!{
                $int_type,
                yes = [
                    "  (注意这一条总是成立的，因为 `align_of::<",
                    stringify!($atomic_type), ">() == 1`)."
                ],
                no = [
                    "  (注意在某些平台上这个值可能比 `align_of::<",
                    stringify!($int_type), ">()`)."
                ],
            }]
            /// * 在整个生命周期 `'a`（引用可用的时段）内，`ptr` 必须对读取和写入都[有效][valid]。
            /// * 必须遵守[原子访问的内存模型][Memory model for atomic accesses]（规定内存访问如何相互作用的规则）。特别是，没有同步时，
            ///   不得混用有冲突的原子与非原子访问，也不得混用
            ///   大小不同的原子访问。
            ///
            /// [valid]: crate::ptr#safety
            /// [Memory model for atomic accesses]: self#memory-model-for-atomic-accesses
            #[inline]
            #[stable(feature = "atomic_from_ptr", since = "1.75.0")]
            #[rustc_const_stable(feature = "const_atomic_from_ptr", since = "1.84.0")]
            pub const unsafe fn from_ptr<'a>(ptr: *mut $int_type) -> &'a $atomic_type {
                // SAFETY: guaranteed by the caller
                unsafe { &*ptr.cast() }
            }

            /// 从一个指针创建一个指向原子整数的新指针。
            ///
            /// 如果需要做易失原子访问（不能被编译器省略的原子访问），用这个方法
            /// 就可以不用为目标位置创建引用。
            #[inline]
            #[unstable(feature = "atomic_volatile", issue = "158947")]
            pub const fn from_ptr_raw(ptr: *mut $int_type) -> *const $atomic_type {
                ptr.cast_const().cast()
            }

            /// 返回底层整数的可变引用。
            ///
            /// 这是安全的，因为可变引用能保证没有其他线程
            /// 同时访问这份原子数据。
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_base, doc = "```")]
            #[cfg_attr(not($cfg_base), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let mut some_var = ", stringify!($atomic_type), "::new(10);")]
            /// assert_eq!(*some_var.get_mut(), 10);
            /// *some_var.get_mut() = 5;
            /// assert_eq!(some_var.load(Ordering::SeqCst), 5);
            /// ```
            #[inline]
            #[$stable_access]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            pub const fn get_mut(&mut self) -> &mut $int_type {
                // SAFETY:
                // `Atomic<T>` is essentially a transparent wrapper around `T`.
                unsafe { &mut *self.as_ptr() }
            }

            #[doc = concat!("以原子方式访问一个 `&mut ", stringify!($int_type), "`。")]
            ///
            #[doc = if_8_bit! {
                $int_type,
                no = [
                    "**注意：**这个函数只在 `",
                    stringify!($atomic_type), "` 和 `", stringify!($int_type), "` 具有相同对齐的目标平台上可用。"
                ],
            }]
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_align, doc = "```rust")]
            #[cfg_attr(not($cfg_align), doc = "```rust,compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            /// let mut some_int = 123;
            #[doc = concat!("let a = ", stringify!($atomic_type), "::from_mut(&mut some_int);")]
            /// a.store(100, Ordering::Relaxed);
            /// assert_eq!(some_int, 100);
            /// ```
            ///
            #[inline]
            #[cfg(any($cfg_align, doc))]
            #[stable(feature = "atomic_from_mut", since = "1.98.0")]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            pub const fn from_mut(v: &mut $int_type) -> &mut Self {
                let [] = [(); align_of::<Self>() - align_of::<$int_type>()];
                // SAFETY:
                //  - the mutable reference guarantees unique ownership.
                //  - the alignment of `$int_type` and `Self` is the
                //    same, as promised by $cfg_align and verified above.
                unsafe { &mut *(v as *mut $int_type as *mut Self) }
            }

            #[doc = concat!("以非原子的方式访问一个 `&mut [", stringify!($atomic_type), "]` 切片")]
            ///
            /// 这是安全的，因为可变引用能保证没有其他线程
            /// 同时访问这份原子数据。
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_base, doc = "```ignore-wasm")]
            #[cfg_attr(not($cfg_base), doc = "```ignore-wasm,compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let mut some_ints = [const { ", stringify!($atomic_type), "::new(0) }; 10];")]
            ///
            #[doc = concat!("let view: &mut [", stringify!($int_type), "] = ", stringify!($atomic_type), "::get_mut_slice(&mut some_ints);")]
            /// assert_eq!(view, [0; 10]);
            /// view
            ///     .iter_mut()
            ///     .enumerate()
            ///     .for_each(|(idx, int)| *int = idx as _);
            ///
            /// std::thread::scope(|s| {
            ///     some_ints
            ///         .iter()
            ///         .enumerate()
            ///         .for_each(|(idx, int)| {
            ///             s.spawn(move || assert_eq!(int.load(Ordering::Relaxed), idx as _));
            ///         })
            /// });
            /// ```
            #[inline]
            #[stable(feature = "atomic_from_mut", since = "1.98.0")]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            pub const fn get_mut_slice(this: &mut [Self]) -> &mut [$int_type] {
                // SAFETY: the mutable reference guarantees unique ownership.
                unsafe { &mut *(this as *mut [Self] as *mut [$int_type]) }
            }

            #[doc = concat!("以原子方式访问一个 `&mut [", stringify!($int_type), "]` 切片。")]
            ///
            #[doc = if_8_bit! {
                $int_type,
                no = [
                    "**注意：**这个函数只在 `",
                    stringify!($atomic_type), "` 和 `", stringify!($int_type), "` 具有相同对齐的目标平台上可用。"
                ],
            }]
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_align, doc = "```ignore-wasm")]
            #[cfg_attr(not($cfg_align), doc = "```ignore-wasm,compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            /// let mut some_ints = [0; 10];
            #[doc = concat!("let a = &*", stringify!($atomic_type), "::from_mut_slice(&mut some_ints);")]
            /// std::thread::scope(|s| {
            ///     for i in 0..a.len() {
            ///         s.spawn(move || a[i].store(i as _, Ordering::Relaxed));
            ///     }
            /// });
            /// for (i, n) in some_ints.into_iter().enumerate() {
            ///     assert_eq!(i, n as usize);
            /// }
            /// ```
            #[inline]
            #[cfg(any($cfg_align, doc))]
            #[stable(feature = "atomic_from_mut", since = "1.98.0")]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            pub const fn from_mut_slice(v: &mut [$int_type]) -> &mut [Self] {
                let [] = [(); align_of::<Self>() - align_of::<$int_type>()];
                // SAFETY:
                //  - the mutable reference guarantees unique ownership.
                //  - the alignment of `$int_type` and `Self` is the
                //    same, as promised by $cfg_align and verified above.
                unsafe { &mut *(v as *mut [$int_type] as *mut [Self]) }
            }

            /// 消耗这个原子值，并返回它存着的值。
            ///
            /// 这是安全的，因为按值传入 `self`（把值本身交给方法）能保证没有其他线程
            /// 同时访问这份原子数据。
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_base, doc = "```")]
            #[cfg_attr(not($cfg_base), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::", stringify!($atomic_type), ";")]
            ///
            #[doc = concat!("let some_var = ", stringify!($atomic_type), "::new(5);")]
            /// assert_eq!(some_var.into_inner(), 5);
            /// ```
            #[inline]
            #[$stable_access]
            #[$const_stable_into_inner]
            pub const fn into_inner(self) -> $int_type {
                // SAFETY:
                // `Atomic<T>` is essentially a transparent wrapper around `T`.
                unsafe { transmute(self) }
            }

            /// 从原子整数读取一个值。
            ///
            /// `load` 接收一个 [`Ordering`] 参数，用来指定此次操作的内存顺序。
            /// 可用值为 [`SeqCst`]、[`Acquire`] 和 [`Relaxed`]。
            ///
            /// # <a id="panics"></a>可能引发 panic 的情况
            ///
            /// 如果 `order` 是 [`Release`] 或 [`AcqRel`]，就会触发 panic（Rust 因错误中止当前操作）。
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_base, doc = "```")]
            #[cfg_attr(not($cfg_base), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let some_var = ", stringify!($atomic_type), "::new(5);")]
            ///
            /// assert_eq!(some_var.load(Ordering::Relaxed), 5);
            /// ```
            #[inline]
            #[$stable]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            pub const fn load(&self, order: Ordering) -> $int_type {
                // SAFETY: data races are prevented by atomic intrinsics.
                unsafe { atomic_load::<_, /* VOLATILE */ false>(self.as_ptr(), order) }
            }

            /// 从这个原子整数执行一次 volatile 读取（volatile 的意思是“易失的”：不允许编译器把它优化掉，每次都真的去读内存）。
            ///
            /// `load_volatile` 接收一个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。可能的值有 [`SeqCst`]、[`Acquire`] 和 [`Relaxed`]。
            ///
            #[doc = include_str!("./atomic_load_volatile.md")]
            ///
            /// # <a id="safety"></a>安全要求
            ///
            /// 如果违反了下面任何一个条件，行为就是未定义的：
            ///
            /// * `self` 必须对读取[有效][valid]，或者 `self` 必须指向
            ///   所有 Rust 分配之外的内存，并且从这块内存读取必须：
            ///   - 不会触发陷阱（trap），并且
            ///   - 不会导致任何 Rust 分配内部的内存被修改。
            ///
            /// * `self` 必须对齐到
            #[doc = concat!("  `align_of::<", stringify!($atomic_type), ">()`")]
            #[doc = if_8_bit!{
                $int_type,
                yes = [
                    "  (注意这一条总是成立的，因为 `align_of::<",
                    stringify!($atomic_type), ">() == 1`)."
                ],
                no = [
                    "  (注意在某些平台上这个值可能比 `align_of::<",
                    stringify!($int_type), ">()`)."
                ],
            }]
            ///
            /// * 从 `self` 读取必须得到底层
            ///   整数类型的一个正确初始化的值。
            ///
            /// [valid]: core::ptr#safety
            ///
            /// # <a id="panics"></a>可能引发 panic 的情况
            ///
            /// 如果 `order` 是 [`Release`] 或 [`AcqRel`]，就会触发 panic。
            #[inline]
            #[unstable(feature = "atomic_volatile", issue = "158947")]
            #[rustc_const_unstable(feature = "atomic_volatile", issue = "158947")]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            pub const unsafe fn load_volatile(self: *const Self, order: Ordering) -> $int_type {
                // SAFETY: follows from our own safety requirements.
                unsafe {
                    atomic_load::<_, /* VOLATILE */ true>(self.cast::<$int_type>(), order)
                }
            }

            /// 把一个值存入这个原子整数。
            ///
            /// `store` 接收一个 [`Ordering`] 参数，用来指定此次操作的内存顺序。
            ///  可能的值有 [`SeqCst`]、[`Release`] 和 [`Relaxed`]。
            ///
            /// # <a id="panics"></a>可能引发 panic 的情况
            ///
            /// 如果 `order` 是 [`Acquire`] 或 [`AcqRel`]，就会触发 panic。
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_base, doc = "```")]
            #[cfg_attr(not($cfg_base), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let some_var = ", stringify!($atomic_type), "::new(5);")]
            ///
            /// some_var.store(10, Ordering::Relaxed);
            /// assert_eq!(some_var.load(Ordering::Relaxed), 10);
            /// ```
            #[inline]
            #[$stable]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const fn store(&self, val: $int_type, order: Ordering) {
                // SAFETY: data races are prevented by atomic intrinsics.
                unsafe { atomic_store::<_, /* VOLATILE */ false>(self.as_ptr(), val, order); }
            }

            /// 向这个原子整数执行一次 volatile 写入（同样不允许编译器优化掉，每次都真的去写内存）。
            ///
            /// `store_volatile` 接收一个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。可能的值有 [`SeqCst`]、[`Release`] 和 [`Relaxed`]。
            ///
            #[doc = include_str!("./atomic_store_volatile.md")]
            ///
            /// # <a id="safety"></a>安全要求
            ///
            /// 如果违反了下面任何一个条件，行为就是未定义的：
            ///
            /// * `self` 必须对写入[有效][valid]，或者 `self` 必须指向
            ///   所有 Rust 分配之外的内存，并且向这块内存写入必须：
            ///   - 不会触发陷阱（trap），并且
            ///   - 不会导致任何 Rust 分配内部的内存被修改。
            ///
            /// * `self` 必须对齐到
            #[doc = concat!("  `align_of::<", stringify!($atomic_type), ">()`")]
            #[doc = if_8_bit!{
                $int_type,
                yes = [
                    "  (注意这一条总是成立的，因为 `align_of::<",
                    stringify!($atomic_type), ">() == 1`)."
                ],
                no = [
                    "  (注意在某些平台上这个值可能比 `align_of::<",
                    stringify!($int_type), ">()`)."
                ],
            }]
            ///
            /// [valid]: core::ptr#safety
            ///
            /// # <a id="panics"></a>可能引发 panic 的情况
            ///
            /// 如果 `order` 是 [`Acquire`] 或 [`AcqRel`]，就会触发 panic。
            #[inline]
            #[unstable(feature = "atomic_volatile", issue = "158947")]
            #[rustc_const_unstable(feature = "atomic_volatile", issue = "158947")]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const unsafe fn store_volatile(self: *const Self, val: $int_type, order: Ordering) {
                // SAFETY: follows from our own safety requirements.
                unsafe {
                    atomic_store::<_, /* VOLATILE */ true>(self.cast::<$int_type>().cast_mut(), val, order);
                }
            }

            /// 把一个值存入这个原子整数，并返回之前的值。
            ///
            /// `swap` 接收一个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。所有顺序模式都可以用。注意，使用
            /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
            /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let some_var = ", stringify!($atomic_type), "::new(5);")]
            ///
            /// assert_eq!(some_var.swap(10, Ordering::Relaxed), 5);
            /// ```
            #[inline]
            #[$stable]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const fn swap(&self, val: $int_type, order: Ordering) -> $int_type {
                // SAFETY: data races are prevented by atomic intrinsics.
                unsafe { atomic_swap(self.as_ptr(), val, order) }
            }

            /// 如果当前值和
            /// `current` 值相同，就把一个值存入这个原子整数。
            ///
            /// 返回值总是之前的值。如果它等于 `current`，那么
            /// 值就已经被更新了。
            ///
            /// `compare_and_swap` 也接收一个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。注意，即使使用的是 [`AcqRel`]，这次操作
            /// 也可能失败，于是只执行一次 `Acquire` 读取，而不具有 `Release` 语义。
            /// 如果发生了更新，使用 [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
            /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="migrating-to-compare_exchange-and-compare_exchange_weak"></a>迁移到 `compare_exchange` 和 `compare_exchange_weak`
            ///
            /// `compare_and_swap` 等价于 `compare_exchange`，只是内存顺序
            /// 要按下面的方式映射：
            ///
            /// 原来的顺序 | 成功时 | 失败时
            /// -------- | ------- | -------
            /// Relaxed  | Relaxed | Relaxed
            /// Acquire  | Acquire | Acquire
            /// Release  | Release | Relaxed
            /// AcqRel   | AcqRel  | Acquire
            /// SeqCst   | SeqCst  | SeqCst
            ///
            /// `compare_and_swap` 和 `compare_exchange` 的返回类型也不同。你可以用
            /// `compare_exchange(...).unwrap_or_else(|x| x)` 来还原 `compare_and_swap` 的行为，
            /// 但在大多数情况下，更地道的做法是检查返回值是 `Ok` 还是 `Err`，
            /// 而不是根据读到的值来推断成功还是失败。
            ///
            /// 迁移时，请考虑改用 `compare_exchange_weak` 是否更合适。
            /// 即使比较成功，`compare_exchange_weak` 也允许虚假地失败，
            /// 这让编译器在“比较并交换”被用于循环中时
            /// 能生成更好的汇编代码。
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let some_var = ", stringify!($atomic_type), "::new(5);")]
            ///
            /// assert_eq!(some_var.compare_and_swap(5, 10, Ordering::Relaxed), 5);
            /// assert_eq!(some_var.load(Ordering::Relaxed), 10);
            ///
            /// assert_eq!(some_var.compare_and_swap(6, 12, Ordering::Relaxed), 10);
            /// assert_eq!(some_var.load(Ordering::Relaxed), 10);
            /// ```
            #[inline]
            #[$stable]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[deprecated(
                since = "1.50.0",
                note = "Use `compare_exchange` or `compare_exchange_weak` instead")
            ]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const fn compare_and_swap(&self,
                                    current: $int_type,
                                    new: $int_type,
                                    order: Ordering) -> $int_type {
                match self.compare_exchange(current,
                                            new,
                                            order,
                                            strongest_failure_ordering(order)) {
                    Ok(x) => x,
                    Err(x) => x,
                }
            }

            /// 如果当前值和
            /// `current` 值相同，就把一个值存入这个原子整数。
            ///
            /// 返回值是一个结果，它表明新值是否已经写入，并
            /// 包含之前的值。成功时，这个值保证等于
            /// `current`。
            ///
            /// `compare_exchange` 接收两个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。`success` 描述的是在比较成功时
            /// 所执行的“读取-修改-写入”操作要求的顺序，这里说的比较是和 `current` 进行比较。
            /// `failure` 描述的是比较失败时
            /// 所执行的读取操作要求的顺序。使用 [`Acquire`] 作为成功时的顺序，会让这次操作的写入部分
            /// 采用 [`Relaxed`]，而使用 [`Release`] 会让成功时的读取
            /// 采用 [`Relaxed`]。失败时的顺序只能是 [`SeqCst`]、[`Acquire`] 或 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let some_var = ", stringify!($atomic_type), "::new(5);")]
            ///
            /// assert_eq!(some_var.compare_exchange(5, 10,
            ///                                      Ordering::Acquire,
            ///                                      Ordering::Relaxed),
            ///            Ok(5));
            /// assert_eq!(some_var.load(Ordering::Relaxed), 10);
            ///
            /// assert_eq!(some_var.compare_exchange(6, 12,
            ///                                      Ordering::SeqCst,
            ///                                      Ordering::Acquire),
            ///            Err(10));
            /// assert_eq!(some_var.load(Ordering::Relaxed), 10);
            /// ```
            ///
            /// # <a id="considerations"></a>注意事项
            ///
            /// `compare_exchange` 是一种[比较并交换操作][compare-and-swap operation]，因此有 CAS 操作
            /// 常见的缺点。尤其是，先读取这个值，再进行一次成功的
            /// 用 `compare_exchange` 配合之前的那次读取，*并不能确保*其他线程没有
            /// 在这期间改变过这个值！通常重要的是，当*相等*检查
            /// 被用在 `compare_exchange` 里来检查某个值的*同一性*时，但相等
            /// 并不一定意味着同一。对指针来说这是特别常见的情况，因为
            /// 一个指针持有相同的地址，并不意味着那个地址上存在同一个对象！
            /// 在这种情况下，`compare_exchange` 可能导致 [ABA 问题][ABA problem]。
            ///
            /// [ABA Problem]: https://en.wikipedia.org/wiki/ABA_problem
            /// [compare-and-swap operation]: https://en.wikipedia.org/wiki/Compare-and-swap
            #[inline]
            #[$stable_cxchg]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const fn compare_exchange(&self,
                                    current: $int_type,
                                    new: $int_type,
                                    success: Ordering,
                                    failure: Ordering) -> Result<$int_type, $int_type> {
                // SAFETY: data races are prevented by atomic intrinsics.
                unsafe { atomic_compare_exchange(self.as_ptr(), current, new, success, failure) }
            }

            /// 如果当前值和
            /// `current` 值相同，就把一个值存入这个原子整数。
            ///
            #[doc = concat!("和 [`", stringify!($atomic_type), "::compare_exchange`] 不同，")]
            /// 这个函数允许虚假地失败，即使
            /// 比较成功了也是如此，这能让某些
            /// 平台上生成更高效的代码。返回值是一个结果，它表明新值是否
            /// 已经写入，并包含之前的值。
            ///
            /// `compare_exchange_weak` 接收两个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。`success` 描述的是在比较成功时
            /// 所执行的“读取-修改-写入”操作要求的顺序，这里说的比较是和 `current` 进行比较。
            /// `failure` 描述的是比较失败时
            /// 所执行的读取操作要求的顺序。使用 [`Acquire`] 作为成功时的顺序，会让这次操作的写入部分
            /// 采用 [`Relaxed`]，而使用 [`Release`] 会让成功时的读取
            /// 采用 [`Relaxed`]。失败时的顺序只能是 [`SeqCst`]、[`Acquire`] 或 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let val = ", stringify!($atomic_type), "::new(4);")]
            ///
            /// let mut old = val.load(Ordering::Relaxed);
            /// loop {
            ///     let new = old * 2;
            ///     match val.compare_exchange_weak(old, new, Ordering::SeqCst, Ordering::Relaxed) {
            ///         Ok(_) => break,
            ///         Err(x) => old = x,
            ///     }
            /// }
            /// ```
            ///
            /// # <a id="considerations"></a>注意事项
            ///
            /// `compare_exchange` 是一种[比较并交换操作][compare-and-swap operation]，因此有 CAS 操作
            /// 常见的缺点。尤其是，先读取这个值，再进行一次成功的
            /// `compare_exchange` 配合之前的那次读取，*并不能确保*其他线程没有
            /// 在这期间改变过这个值！通常重要的是，当*相等*检查
            /// 被用在 `compare_exchange` 里来检查某个值的*同一性*时，但相等
            /// 并不一定意味着同一。对指针来说这是特别常见的情况，因为
            /// 一个指针持有相同的地址，并不意味着那个地址上存在同一个对象！
            /// 在这种情况下，`compare_exchange` 可能导致 [ABA 问题][ABA problem]。
            ///
            /// [ABA Problem]: https://en.wikipedia.org/wiki/ABA_problem
            /// [compare-and-swap operation]: https://en.wikipedia.org/wiki/Compare-and-swap
            #[inline]
            #[$stable_cxchg]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const fn compare_exchange_weak(&self,
                                         current: $int_type,
                                         new: $int_type,
                                         success: Ordering,
                                         failure: Ordering) -> Result<$int_type, $int_type> {
                // SAFETY: data races are prevented by atomic intrinsics.
                unsafe {
                    atomic_compare_exchange_weak(self.as_ptr(), current, new, success, failure)
                }
            }

            /// 给当前值加上一个值，并返回之前的值。
            ///
            /// 这个操作在溢出时会回绕（wrap around，也就是从头再来）。
            ///
            /// `fetch_add` 接收一个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。所有顺序模式都可以用。注意，使用
            /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
            /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let foo = ", stringify!($atomic_type), "::new(0);")]
            /// assert_eq!(foo.fetch_add(10, Ordering::SeqCst), 0);
            /// assert_eq!(foo.load(Ordering::SeqCst), 10);
            /// ```
            #[inline]
            #[$stable]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const fn fetch_add(&self, val: $int_type, order: Ordering) -> $int_type {
                // SAFETY: data races are prevented by atomic intrinsics.
                unsafe { atomic_add(self.as_ptr(), val, order) }
            }

            /// 从当前值减去一个值，并返回之前的值。
            ///
            /// 这个操作在溢出时会回绕（wrap around，也就是从头再来）。
            ///
            /// `fetch_sub` 接收一个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。所有顺序模式都可以用。注意，使用
            /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
            /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let foo = ", stringify!($atomic_type), "::new(20);")]
            /// assert_eq!(foo.fetch_sub(10, Ordering::SeqCst), 20);
            /// assert_eq!(foo.load(Ordering::SeqCst), 10);
            /// ```
            #[inline]
            #[$stable]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const fn fetch_sub(&self, val: $int_type, order: Ordering) -> $int_type {
                // SAFETY: data races are prevented by atomic intrinsics.
                unsafe { atomic_sub(self.as_ptr(), val, order) }
            }

            /// 和当前值进行按位“与”（and）运算。
            ///
            /// 对当前值和参数 `val` 进行按位“与”运算，并
            /// 把新值设置成运算的结果。
            ///
            /// 返回之前的值。
            ///
            /// `fetch_and` 接收一个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。所有顺序模式都可以用。注意，使用
            /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
            /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let foo = ", stringify!($atomic_type), "::new(0b101101);")]
            /// assert_eq!(foo.fetch_and(0b110011, Ordering::SeqCst), 0b101101);
            /// assert_eq!(foo.load(Ordering::SeqCst), 0b100001);
            /// ```
            #[inline]
            #[$stable]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const fn fetch_and(&self, val: $int_type, order: Ordering) -> $int_type {
                // SAFETY: data races are prevented by atomic intrinsics.
                unsafe { atomic_and(self.as_ptr(), val, order) }
            }

            /// 和当前值进行按位“与非”（nand）运算。
            ///
            /// 对当前值和参数 `val` 进行按位“与非”运算，并
            /// 把新值设置成运算的结果。
            ///
            /// 返回之前的值。
            ///
            /// `fetch_nand` 接收一个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。所有顺序模式都可以用。注意，使用
            /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
            /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let foo = ", stringify!($atomic_type), "::new(0x13);")]
            /// assert_eq!(foo.fetch_nand(0x31, Ordering::SeqCst), 0x13);
            /// assert_eq!(foo.load(Ordering::SeqCst), !(0x13 & 0x31));
            /// ```
            #[inline]
            #[$stable_nand]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const fn fetch_nand(&self, val: $int_type, order: Ordering) -> $int_type {
                // SAFETY: data races are prevented by atomic intrinsics.
                unsafe { atomic_nand(self.as_ptr(), val, order) }
            }

            /// 和当前值进行按位“或”（or）运算。
            ///
            /// 对当前值和参数 `val` 进行按位“或”运算，并
            /// 把新值设置成运算的结果。
            ///
            /// 返回之前的值。
            ///
            /// `fetch_or` 接收一个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。所有顺序模式都可以用。注意，使用
            /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
            /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let foo = ", stringify!($atomic_type), "::new(0b101101);")]
            /// assert_eq!(foo.fetch_or(0b110011, Ordering::SeqCst), 0b101101);
            /// assert_eq!(foo.load(Ordering::SeqCst), 0b111111);
            /// ```
            #[inline]
            #[$stable]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const fn fetch_or(&self, val: $int_type, order: Ordering) -> $int_type {
                // SAFETY: data races are prevented by atomic intrinsics.
                unsafe { atomic_or(self.as_ptr(), val, order) }
            }

            /// 和当前值进行按位“异或”（xor）运算。
            ///
            /// 对当前值和参数 `val` 进行按位“异或”运算，并
            /// 把新值设置成运算的结果。
            ///
            /// 返回之前的值。
            ///
            /// `fetch_xor` 接收一个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。所有顺序模式都可以用。注意，使用
            /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
            /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let foo = ", stringify!($atomic_type), "::new(0b101101);")]
            /// assert_eq!(foo.fetch_xor(0b110011, Ordering::SeqCst), 0b101101);
            /// assert_eq!(foo.load(Ordering::SeqCst), 0b011110);
            /// ```
            #[inline]
            #[$stable]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const fn fetch_xor(&self, val: $int_type, order: Ordering) -> $int_type {
                // SAFETY: data races are prevented by atomic intrinsics.
                unsafe { atomic_xor(self.as_ptr(), val, order) }
            }

            /// 它是下面这个方法的别名：
            #[doc = concat!("[`", stringify!($atomic_type), "::try_update`]")]
            /// 两个名字指的是同一个方法。
            #[inline]
            #[stable(feature = "no_more_cas", since = "1.45.0")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            #[deprecated(
                since = "1.99.0",
                note = "renamed to `try_update` for consistency",
                suggestion = "try_update"
            )]
            pub fn fetch_update<F>(&self,
                                   set_order: Ordering,
                                   fetch_order: Ordering,
                                   f: F) -> Result<$int_type, $int_type>
            where F: FnMut($int_type) -> Option<$int_type> {
                self.try_update(set_order, fetch_order, f)
            }

            /// 取出当前的值，并对它应用一个会返回可选新值的
            /// 函数。如果函数返回了 `Some(_)`，就返回一个 `Ok(previous_value)` 的 `Result`，否则
            /// 返回 `Err(previous_value)`。
            ///
            #[doc = concat!("另请参见：[`update`](`", stringify!($atomic_type), "::update`)。")]
            ///
            /// 注意：如果在此期间这个值被其他线程改过了，这个函数可能会被调用多次，
            /// 只要函数仍然返回 `Some(_)`；但对存储的值来说，这个函数只会被应用
            /// 一次。
            ///
            /// `try_update` 接收两个 [`Ordering`] 参数，用来描述此次操作的内存顺序。
            /// 第一个描述的是这次操作最终成功时所要求的顺序，而第二个
            /// 描述的是读取操作所要求的顺序。它们分别对应
            #[doc = concat!("[`", stringify!($atomic_type), "::compare_exchange`]")]
            /// 的成功顺序和失败顺序。
            ///
            /// 使用 [`Acquire`] 作为成功时的顺序，会让这次操作的写入部分
            /// 采用 [`Relaxed`]，而使用 [`Release`] 会让最终成功时的读取
            /// 采用 [`Relaxed`]。（失败的）读取顺序只能是 [`SeqCst`]、[`Acquire`] 或 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="considerations"></a>注意事项
            ///
            /// 这个方法不是魔法；它不是由硬件提供的，它的行为也不像
            /// 临界区或互斥锁。
            ///
            /// 它是在原子的[比较并交换操作][compare-and-swap operation]之上实现的，因此
            /// CAS 操作常见的缺点。尤其是，要小心 [ABA 问题][ABA problem]，
            /// 如果这个原子整数是一个索引，或者更一般地说，如果仅仅知道它的*位值*（bitwise value）
            /// 本身并不足以确保任何所需的前置条件。
            ///
            /// [ABA Problem]: https://en.wikipedia.org/wiki/ABA_problem
            /// [compare-and-swap operation]: https://en.wikipedia.org/wiki/Compare-and-swap
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```rust")]
            #[cfg_attr(not($cfg_cas), doc = "```rust,compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let x = ", stringify!($atomic_type), "::new(7);")]
            /// assert_eq!(x.try_update(Ordering::SeqCst, Ordering::SeqCst, |_| None), Err(7));
            /// assert_eq!(x.try_update(Ordering::SeqCst, Ordering::SeqCst, |x| Some(x + 1)), Ok(7));
            /// assert_eq!(x.try_update(Ordering::SeqCst, Ordering::SeqCst, |x| Some(x + 1)), Ok(8));
            /// assert_eq!(x.load(Ordering::SeqCst), 9);
            /// ```
            #[inline]
            #[stable(feature = "atomic_try_update", since = "1.95.0")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub fn try_update(
                &self,
                set_order: Ordering,
                fetch_order: Ordering,
                mut f: impl FnMut($int_type) -> Option<$int_type>,
            ) -> Result<$int_type, $int_type> {
                let mut prev = self.load(fetch_order);
                while let Some(next) = f(prev) {
                    match self.compare_exchange_weak(prev, next, set_order, fetch_order) {
                        x @ Ok(_) => return x,
                        Err(next_prev) => prev = next_prev
                    }
                }
                Err(prev)
            }

            /// 取出当前的值，并对它应用一个会返回新值的函数。
            /// 新值会被存储起来，旧值会被返回。
            ///
            #[doc = concat!("See also: [`try_update`](`", stringify!($atomic_type), "::try_update`).")]
            ///
            /// 注意：如果在此期间这个值被其他线程改过了，这个函数可能会被调用多次，
            /// 但对存储的值来说，这个函数只会被应用一次。
            ///
            /// `update` 接收两个 [`Ordering`] 参数，用来描述此次操作的内存顺序。
            /// 第一个描述的是这次操作最终成功时所要求的顺序，而第二个
            /// 描述的是读取操作所要求的顺序。它们分别对应
            #[doc = concat!("[`", stringify!($atomic_type), "::compare_exchange`]")]
            /// 的成功顺序和失败顺序。
            ///
            /// 使用 [`Acquire`] 作为成功时的顺序，会让这次操作的写入部分
            /// 采用 [`Relaxed`]，而使用 [`Release`] 会让最终成功时的读取
            /// 采用 [`Relaxed`]。（失败的）读取顺序只能是 [`SeqCst`]、[`Acquire`] 或 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="considerations"></a>注意事项
            ///
            /// [CAS operation]: https://en.wikipedia.org/wiki/Compare-and-swap
            /// 这个方法不是魔法；它不是由硬件提供的，它的行为也不像
            /// 临界区或互斥锁。
            ///
            /// 它是在原子的[比较并交换操作][compare-and-swap operation]之上实现的，因此
            /// 有 CAS 操作常见的缺点。尤其是，要小心 [ABA 问题][ABA problem]，
            /// 如果这个原子整数是一个索引，或者更一般地说，如果仅仅知道它的*位值*（bitwise value）
            /// 本身并不足以确保任何所需的前置条件。
            ///
            /// [ABA Problem]: https://en.wikipedia.org/wiki/ABA_problem
            /// [compare-and-swap operation]: https://en.wikipedia.org/wiki/Compare-and-swap
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```rust")]
            #[cfg_attr(not($cfg_cas), doc = "```rust,compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let x = ", stringify!($atomic_type), "::new(7);")]
            /// assert_eq!(x.update(Ordering::SeqCst, Ordering::SeqCst, |x| x + 1), 7);
            /// assert_eq!(x.update(Ordering::SeqCst, Ordering::SeqCst, |x| x + 1), 8);
            /// assert_eq!(x.load(Ordering::SeqCst), 9);
            /// ```
            #[inline]
            #[stable(feature = "atomic_try_update", since = "1.95.0")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub fn update(
                &self,
                set_order: Ordering,
                fetch_order: Ordering,
                mut f: impl FnMut($int_type) -> $int_type,
            ) -> $int_type {
                let mut prev = self.load(fetch_order);
                loop {
                    match self.compare_exchange_weak(prev, f(prev), set_order, fetch_order) {
                        Ok(x) => break x,
                        Err(next_prev) => prev = next_prev,
                    }
                }
            }

            /// 和当前值取最大值。
            ///
            /// 求出当前值和参数 `val` 中的最大值，并
            /// 把新值设置成这个结果。
            ///
            /// 返回之前的值。
            ///
            /// `fetch_max` 接收一个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。所有顺序模式都可以用。注意，使用
            /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
            /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let foo = ", stringify!($atomic_type), "::new(23);")]
            /// assert_eq!(foo.fetch_max(42, Ordering::SeqCst), 23);
            /// assert_eq!(foo.load(Ordering::SeqCst), 42);
            /// ```
            ///
            /// 如果你想一步就得到最大值，可以这样写：
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let foo = ", stringify!($atomic_type), "::new(23);")]
            /// let bar = 42;
            /// let max_foo = foo.fetch_max(bar, Ordering::SeqCst).max(bar);
            /// assert!(max_foo == 42);
            /// ```
            #[inline]
            #[stable(feature = "atomic_min_max", since = "1.45.0")]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const fn fetch_max(&self, val: $int_type, order: Ordering) -> $int_type {
                // SAFETY: data races are prevented by atomic intrinsics.
                unsafe { $max_fn(self.as_ptr(), val, order) }
            }

            /// 和当前值取最小值。
            ///
            /// 求出当前值和参数 `val` 中的最小值，并
            /// 把新值设置成这个结果。
            ///
            /// 返回之前的值。
            ///
            /// `fetch_min` 接收一个 [`Ordering`] 参数，用来描述此次操作的
            /// 内存顺序。所有顺序模式都可以用。注意，使用
            /// [`Acquire`] 会让这次操作的写入部分采用 [`Relaxed`]，
            /// 而使用 [`Release`] 会让读取部分采用 [`Relaxed`]。
            ///
            /// **注意**：只有支持对下列类型进行原子操作的平台才提供此方法：
            #[doc = concat!("[`", $s_int_type, "`].")]
            ///
            /// # <a id="examples"></a>示例
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let foo = ", stringify!($atomic_type), "::new(23);")]
            /// assert_eq!(foo.fetch_min(42, Ordering::Relaxed), 23);
            /// assert_eq!(foo.load(Ordering::Relaxed), 23);
            /// assert_eq!(foo.fetch_min(22, Ordering::Relaxed), 23);
            /// assert_eq!(foo.load(Ordering::Relaxed), 22);
            /// ```
            ///
            /// 如果你想一步就得到最小值，可以这样写：
            ///
            #[cfg_attr($cfg_cas, doc = "```")]
            #[cfg_attr(not($cfg_cas), doc = "```compile_fail")]
            #[doc = concat!($extra_feature, "use std::sync::atomic::{", stringify!($atomic_type), ", Ordering};")]
            ///
            #[doc = concat!("let foo = ", stringify!($atomic_type), "::new(23);")]
            /// let bar = 12;
            /// let min_foo = foo.fetch_min(bar, Ordering::SeqCst).min(bar);
            /// assert_eq!(min_foo, 12);
            /// ```
            #[inline]
            #[stable(feature = "atomic_min_max", since = "1.45.0")]
            #[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
            #[cfg(any($cfg_cas, doc))]
            #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
            #[lint::should_not_be_called_on_const_items]
            pub const fn fetch_min(&self, val: $int_type, order: Ordering) -> $int_type {
                // SAFETY: data races are prevented by atomic intrinsics.
                unsafe { $min_fn(self.as_ptr(), val, order) }
            }

            /// 返回一个指向底层整数的可变指针。
            ///
            /// 对得到的整数进行非原子的读写可能导致数据竞争。
            /// 这个方法主要用于 FFI（和外部代码交互），那里的函数签名可能会用到
            #[doc = concat!("`*mut ", stringify!($int_type), "` 而不是 `&", stringify!($atomic_type), "`。")]
            ///
            /// 从这个原子类型的共享引用返回一个 `*mut` 指针是安全的，因为
            /// 原子类型是靠内部可变性（interior mutability，也就是通过共享引用也能修改）工作的。对原子类型的所有修改都是
            /// 通过共享引用来改变它的值，只要使用的是原子操作，就可以安全地这样做。
            /// 任何对返回的裸指针的使用都需要一个 `unsafe` 块，并且仍然必须遵守
            /// [内存模型][memory model]的要求。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// ```ignore (extern-declaration)
            /// # fn main() {
            #[doc = concat!($extra_feature, "use std::sync::atomic::", stringify!($atomic_type), ";")]
            ///
            /// extern "C" {
            #[doc = concat!("    fn my_atomic_op(arg: *mut ", stringify!($int_type), ");")]
            /// }
            ///
            #[doc = concat!("let atomic = ", stringify!($atomic_type), "::new(1);")]
            ///
            /// // SAFETY: Safe as long as `my_atomic_op` is atomic.
            /// unsafe {
            ///     my_atomic_op(atomic.as_ptr());
            /// }
            /// # }
            /// ```
            ///
            /// [memory model]: self#memory-model-for-atomic-accesses
            #[inline]
            #[stable(feature = "atomic_as_ptr", since = "1.70.0")]
            #[rustc_const_stable(feature = "atomic_as_ptr", since = "1.70.0")]
            #[lint::never_returns_null_ptr]
            pub const fn as_ptr(&self) -> *mut $int_type {
                self.v.get().cast()
            }
        }
    }
}

#[cfg(target_has_atomic_load_store = "8")]
atomic_int! {
    target_has_atomic_load_store = "8",
    target_has_atomic = "8",
    target_has_atomic_primitive_alignment = "8",
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    rustc_const_stable(feature = "const_integer_atomics", since = "1.34.0"),
    rustc_const_stable(feature = "const_atomic_into_inner", since = "1.79.0"),
    "i8",
    "",
    atomic_min, atomic_max,
    1,
    i8 AtomicI8
}
#[cfg(target_has_atomic_load_store = "8")]
atomic_int! {
    target_has_atomic_load_store = "8",
    target_has_atomic = "8",
    target_has_atomic_primitive_alignment = "8",
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    rustc_const_stable(feature = "const_integer_atomics", since = "1.34.0"),
    rustc_const_stable(feature = "const_atomic_into_inner", since = "1.79.0"),
    "u8",
    "",
    atomic_umin, atomic_umax,
    1,
    u8 AtomicU8
}
#[cfg(target_has_atomic_load_store = "16")]
atomic_int! {
    target_has_atomic_load_store = "16",
    target_has_atomic = "16",
    target_has_atomic_primitive_alignment = "16",
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    rustc_const_stable(feature = "const_integer_atomics", since = "1.34.0"),
    rustc_const_stable(feature = "const_atomic_into_inner", since = "1.79.0"),
    "i16",
    "",
    atomic_min, atomic_max,
    2,
    i16 AtomicI16
}
#[cfg(target_has_atomic_load_store = "16")]
atomic_int! {
    target_has_atomic_load_store = "16",
    target_has_atomic = "16",
    target_has_atomic_primitive_alignment = "16",
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    rustc_const_stable(feature = "const_integer_atomics", since = "1.34.0"),
    rustc_const_stable(feature = "const_atomic_into_inner", since = "1.79.0"),
    "u16",
    "",
    atomic_umin, atomic_umax,
    2,
    u16 AtomicU16
}
#[cfg(target_has_atomic_load_store = "32")]
atomic_int! {
    target_has_atomic_load_store = "32",
    target_has_atomic = "32",
    target_has_atomic_primitive_alignment = "32",
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    rustc_const_stable(feature = "const_integer_atomics", since = "1.34.0"),
    rustc_const_stable(feature = "const_atomic_into_inner", since = "1.79.0"),
    "i32",
    "",
    atomic_min, atomic_max,
    4,
    i32 AtomicI32
}
#[cfg(target_has_atomic_load_store = "32")]
atomic_int! {
    target_has_atomic_load_store = "32",
    target_has_atomic = "32",
    target_has_atomic_primitive_alignment = "32",
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    rustc_const_stable(feature = "const_integer_atomics", since = "1.34.0"),
    rustc_const_stable(feature = "const_atomic_into_inner", since = "1.79.0"),
    "u32",
    "",
    atomic_umin, atomic_umax,
    4,
    u32 AtomicU32
}
#[cfg(target_has_atomic_load_store = "64")]
atomic_int! {
    target_has_atomic_load_store = "64",
    target_has_atomic = "64",
    target_has_atomic_primitive_alignment = "64",
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    rustc_const_stable(feature = "const_integer_atomics", since = "1.34.0"),
    rustc_const_stable(feature = "const_atomic_into_inner", since = "1.79.0"),
    "i64",
    "",
    atomic_min, atomic_max,
    8,
    i64 AtomicI64
}
#[cfg(target_has_atomic_load_store = "64")]
atomic_int! {
    target_has_atomic_load_store = "64",
    target_has_atomic = "64",
    target_has_atomic_primitive_alignment = "64",
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    stable(feature = "integer_atomics_stable", since = "1.34.0"),
    rustc_const_stable(feature = "const_integer_atomics", since = "1.34.0"),
    rustc_const_stable(feature = "const_atomic_into_inner", since = "1.79.0"),
    "u64",
    "",
    atomic_umin, atomic_umax,
    8,
    u64 AtomicU64
}
#[cfg(any(target_has_atomic_load_store = "128", doc))]
atomic_int! {
    target_has_atomic_load_store = "128",
    target_has_atomic = "128",
    target_has_atomic_primitive_alignment = "128",
    unstable(feature = "integer_atomics", issue = "99069"),
    unstable(feature = "integer_atomics", issue = "99069"),
    unstable(feature = "integer_atomics", issue = "99069"),
    unstable(feature = "integer_atomics", issue = "99069"),
    unstable(feature = "integer_atomics", issue = "99069"),
    unstable(feature = "integer_atomics", issue = "99069"),
    rustc_const_unstable(feature = "integer_atomics", issue = "99069"),
    rustc_const_unstable(feature = "integer_atomics", issue = "99069"),
    "i128",
    "#![feature(integer_atomics)]\n\n",
    atomic_min, atomic_max,
    16,
    i128 AtomicI128
}
#[cfg(any(target_has_atomic_load_store = "128", doc))]
atomic_int! {
    target_has_atomic_load_store = "128",
    target_has_atomic = "128",
    target_has_atomic_primitive_alignment = "128",
    unstable(feature = "integer_atomics", issue = "99069"),
    unstable(feature = "integer_atomics", issue = "99069"),
    unstable(feature = "integer_atomics", issue = "99069"),
    unstable(feature = "integer_atomics", issue = "99069"),
    unstable(feature = "integer_atomics", issue = "99069"),
    unstable(feature = "integer_atomics", issue = "99069"),
    rustc_const_unstable(feature = "integer_atomics", issue = "99069"),
    rustc_const_unstable(feature = "integer_atomics", issue = "99069"),
    "u128",
    "#![feature(integer_atomics)]\n\n",
    atomic_umin, atomic_umax,
    16,
    u128 AtomicU128
}

#[cfg(target_has_atomic_load_store = "ptr")]
macro_rules! atomic_int_ptr_sized {
    ( $($target_pointer_width:literal $align:literal)* ) => { $(
        #[cfg(target_pointer_width = $target_pointer_width)]
        atomic_int! {
            target_has_atomic_load_store = "ptr",
            target_has_atomic = "ptr",
            target_has_atomic_primitive_alignment = "ptr",
            stable(feature = "rust1", since = "1.0.0"),
            stable(feature = "extended_compare_and_swap", since = "1.10.0"),
            stable(feature = "atomic_debug", since = "1.3.0"),
            stable(feature = "atomic_access", since = "1.15.0"),
            stable(feature = "atomic_from", since = "1.23.0"),
            stable(feature = "atomic_nand", since = "1.27.0"),
            rustc_const_stable(feature = "const_ptr_sized_atomics", since = "1.24.0"),
            rustc_const_stable(feature = "const_atomic_into_inner", since = "1.79.0"),
            "isize",
            "",
            atomic_min, atomic_max,
            $align,
            isize AtomicIsize
        }
        #[cfg(target_pointer_width = $target_pointer_width)]
        atomic_int! {
            target_has_atomic_load_store = "ptr",
            target_has_atomic = "ptr",
            target_has_atomic_primitive_alignment = "ptr",
            stable(feature = "rust1", since = "1.0.0"),
            stable(feature = "extended_compare_and_swap", since = "1.10.0"),
            stable(feature = "atomic_debug", since = "1.3.0"),
            stable(feature = "atomic_access", since = "1.15.0"),
            stable(feature = "atomic_from", since = "1.23.0"),
            stable(feature = "atomic_nand", since = "1.27.0"),
            rustc_const_stable(feature = "const_ptr_sized_atomics", since = "1.24.0"),
            rustc_const_stable(feature = "const_atomic_into_inner", since = "1.79.0"),
            "usize",
            "",
            atomic_umin, atomic_umax,
            $align,
            usize AtomicUsize
        }

        /// 一个初始化为 `0` 的 [`AtomicIsize`]。
        #[cfg(target_pointer_width = $target_pointer_width)]
        #[stable(feature = "rust1", since = "1.0.0")]
        #[deprecated(
            since = "1.34.0",
            note = "the `new` function is now preferred",
            suggestion = "AtomicIsize::new(0)",
        )]
        #[expect(clippy::declare_interior_mutable_const, reason = "legacy atomic initializer")]
        pub const ATOMIC_ISIZE_INIT: AtomicIsize = AtomicIsize::new(0);

        /// 一个初始化为 `0` 的 [`AtomicUsize`]。
        #[cfg(target_pointer_width = $target_pointer_width)]
        #[stable(feature = "rust1", since = "1.0.0")]
        #[deprecated(
            since = "1.34.0",
            note = "the `new` function is now preferred",
            suggestion = "AtomicUsize::new(0)",
        )]
        #[expect(clippy::declare_interior_mutable_const, reason = "legacy atomic initializer")]
        pub const ATOMIC_USIZE_INIT: AtomicUsize = AtomicUsize::new(0);
    )* };
}

#[cfg(target_has_atomic_load_store = "ptr")]
atomic_int_ptr_sized! {
    "16" 2
    "32" 4
    "64" 8
}

#[inline]
#[cfg(target_has_atomic)]
const fn strongest_failure_ordering(order: Ordering) -> Ordering {
    match order {
        Release => Relaxed,
        Relaxed => Relaxed,
        SeqCst => SeqCst,
        Acquire => Acquire,
        AcqRel => Acquire,
    }
}

#[inline]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_store<T: Copy, const VOLATILE: bool>(dst: *mut T, val: T, order: Ordering) {
    // SAFETY: the caller must uphold the safety contract for `atomic_store`.
    unsafe {
        match order {
            Relaxed => intrinsics::atomic_store::<T, { AO::Relaxed }, VOLATILE>(dst, val),
            Release => intrinsics::atomic_store::<T, { AO::Release }, VOLATILE>(dst, val),
            SeqCst => intrinsics::atomic_store::<T, { AO::SeqCst }, VOLATILE>(dst, val),
            Acquire => panic!("there is no such thing as an acquire store"),
            AcqRel => panic!("there is no such thing as an acquire-release store"),
        }
    }
}

#[inline]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_load<T: Copy, const VOLATILE: bool>(dst: *const T, order: Ordering) -> T {
    // SAFETY: the caller must uphold the safety contract for `atomic_load`.
    unsafe {
        match order {
            Relaxed => intrinsics::atomic_load::<T, { AO::Relaxed }, VOLATILE>(dst),
            Acquire => intrinsics::atomic_load::<T, { AO::Acquire }, VOLATILE>(dst),
            SeqCst => intrinsics::atomic_load::<T, { AO::SeqCst }, VOLATILE>(dst),
            Release => panic!("there is no such thing as a release load"),
            AcqRel => panic!("there is no such thing as an acquire-release load"),
        }
    }
}

#[inline]
#[cfg(target_has_atomic)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_swap<T: Copy>(dst: *mut T, val: T, order: Ordering) -> T {
    // SAFETY: the caller must uphold the safety contract for `atomic_swap`.
    unsafe {
        match order {
            Relaxed => intrinsics::atomic_xchg::<T, { AO::Relaxed }>(dst, val),
            Acquire => intrinsics::atomic_xchg::<T, { AO::Acquire }>(dst, val),
            Release => intrinsics::atomic_xchg::<T, { AO::Release }>(dst, val),
            AcqRel => intrinsics::atomic_xchg::<T, { AO::AcqRel }>(dst, val),
            SeqCst => intrinsics::atomic_xchg::<T, { AO::SeqCst }>(dst, val),
        }
    }
}

/// 返回之前的值（类似 __sync_fetch_and_add）。
#[inline]
#[cfg(target_has_atomic)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_add<T: Copy, U: Copy>(dst: *mut T, val: U, order: Ordering) -> T {
    // SAFETY: the caller must uphold the safety contract for `atomic_add`.
    unsafe {
        match order {
            Relaxed => intrinsics::atomic_xadd::<T, U, { AO::Relaxed }>(dst, val),
            Acquire => intrinsics::atomic_xadd::<T, U, { AO::Acquire }>(dst, val),
            Release => intrinsics::atomic_xadd::<T, U, { AO::Release }>(dst, val),
            AcqRel => intrinsics::atomic_xadd::<T, U, { AO::AcqRel }>(dst, val),
            SeqCst => intrinsics::atomic_xadd::<T, U, { AO::SeqCst }>(dst, val),
        }
    }
}

/// 返回之前的值（类似 __sync_fetch_and_sub）。
#[inline]
#[cfg(target_has_atomic)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_sub<T: Copy, U: Copy>(dst: *mut T, val: U, order: Ordering) -> T {
    // SAFETY: the caller must uphold the safety contract for `atomic_sub`.
    unsafe {
        match order {
            Relaxed => intrinsics::atomic_xsub::<T, U, { AO::Relaxed }>(dst, val),
            Acquire => intrinsics::atomic_xsub::<T, U, { AO::Acquire }>(dst, val),
            Release => intrinsics::atomic_xsub::<T, U, { AO::Release }>(dst, val),
            AcqRel => intrinsics::atomic_xsub::<T, U, { AO::AcqRel }>(dst, val),
            SeqCst => intrinsics::atomic_xsub::<T, U, { AO::SeqCst }>(dst, val),
        }
    }
}

/// 专为 stdarch 公开暴露的；其他任何人都不应该使用它。
#[inline]
#[cfg(any(target_has_atomic, doc))]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[unstable(feature = "core_intrinsics", issue = "none")]
#[doc(hidden)]
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
pub const unsafe fn atomic_compare_exchange<T: Copy>(
    dst: *mut T,
    old: T,
    new: T,
    success: Ordering,
    failure: Ordering,
) -> Result<T, T> {
    // SAFETY: the caller must uphold the safety contract for `atomic_compare_exchange`.
    let (val, ok) = unsafe {
        match (success, failure) {
            (Relaxed, Relaxed) => {
                intrinsics::atomic_cxchg::<T, { AO::Relaxed }, { AO::Relaxed }>(dst, old, new)
            }
            (Relaxed, Acquire) => {
                intrinsics::atomic_cxchg::<T, { AO::Relaxed }, { AO::Acquire }>(dst, old, new)
            }
            (Relaxed, SeqCst) => {
                intrinsics::atomic_cxchg::<T, { AO::Relaxed }, { AO::SeqCst }>(dst, old, new)
            }
            (Acquire, Relaxed) => {
                intrinsics::atomic_cxchg::<T, { AO::Acquire }, { AO::Relaxed }>(dst, old, new)
            }
            (Acquire, Acquire) => {
                intrinsics::atomic_cxchg::<T, { AO::Acquire }, { AO::Acquire }>(dst, old, new)
            }
            (Acquire, SeqCst) => {
                intrinsics::atomic_cxchg::<T, { AO::Acquire }, { AO::SeqCst }>(dst, old, new)
            }
            (Release, Relaxed) => {
                intrinsics::atomic_cxchg::<T, { AO::Release }, { AO::Relaxed }>(dst, old, new)
            }
            (Release, Acquire) => {
                intrinsics::atomic_cxchg::<T, { AO::Release }, { AO::Acquire }>(dst, old, new)
            }
            (Release, SeqCst) => {
                intrinsics::atomic_cxchg::<T, { AO::Release }, { AO::SeqCst }>(dst, old, new)
            }
            (AcqRel, Relaxed) => {
                intrinsics::atomic_cxchg::<T, { AO::AcqRel }, { AO::Relaxed }>(dst, old, new)
            }
            (AcqRel, Acquire) => {
                intrinsics::atomic_cxchg::<T, { AO::AcqRel }, { AO::Acquire }>(dst, old, new)
            }
            (AcqRel, SeqCst) => {
                intrinsics::atomic_cxchg::<T, { AO::AcqRel }, { AO::SeqCst }>(dst, old, new)
            }
            (SeqCst, Relaxed) => {
                intrinsics::atomic_cxchg::<T, { AO::SeqCst }, { AO::Relaxed }>(dst, old, new)
            }
            (SeqCst, Acquire) => {
                intrinsics::atomic_cxchg::<T, { AO::SeqCst }, { AO::Acquire }>(dst, old, new)
            }
            (SeqCst, SeqCst) => {
                intrinsics::atomic_cxchg::<T, { AO::SeqCst }, { AO::SeqCst }>(dst, old, new)
            }
            (_, AcqRel) => panic!("there is no such thing as an acquire-release failure ordering"),
            (_, Release) => panic!("there is no such thing as a release failure ordering"),
        }
    };
    if ok { Ok(val) } else { Err(val) }
}

#[inline]
#[cfg(target_has_atomic)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_compare_exchange_weak<T: Copy>(
    dst: *mut T,
    old: T,
    new: T,
    success: Ordering,
    failure: Ordering,
) -> Result<T, T> {
    // SAFETY: the caller must uphold the safety contract for `atomic_compare_exchange_weak`.
    let (val, ok) = unsafe {
        match (success, failure) {
            (Relaxed, Relaxed) => {
                intrinsics::atomic_cxchgweak::<T, { AO::Relaxed }, { AO::Relaxed }>(dst, old, new)
            }
            (Relaxed, Acquire) => {
                intrinsics::atomic_cxchgweak::<T, { AO::Relaxed }, { AO::Acquire }>(dst, old, new)
            }
            (Relaxed, SeqCst) => {
                intrinsics::atomic_cxchgweak::<T, { AO::Relaxed }, { AO::SeqCst }>(dst, old, new)
            }
            (Acquire, Relaxed) => {
                intrinsics::atomic_cxchgweak::<T, { AO::Acquire }, { AO::Relaxed }>(dst, old, new)
            }
            (Acquire, Acquire) => {
                intrinsics::atomic_cxchgweak::<T, { AO::Acquire }, { AO::Acquire }>(dst, old, new)
            }
            (Acquire, SeqCst) => {
                intrinsics::atomic_cxchgweak::<T, { AO::Acquire }, { AO::SeqCst }>(dst, old, new)
            }
            (Release, Relaxed) => {
                intrinsics::atomic_cxchgweak::<T, { AO::Release }, { AO::Relaxed }>(dst, old, new)
            }
            (Release, Acquire) => {
                intrinsics::atomic_cxchgweak::<T, { AO::Release }, { AO::Acquire }>(dst, old, new)
            }
            (Release, SeqCst) => {
                intrinsics::atomic_cxchgweak::<T, { AO::Release }, { AO::SeqCst }>(dst, old, new)
            }
            (AcqRel, Relaxed) => {
                intrinsics::atomic_cxchgweak::<T, { AO::AcqRel }, { AO::Relaxed }>(dst, old, new)
            }
            (AcqRel, Acquire) => {
                intrinsics::atomic_cxchgweak::<T, { AO::AcqRel }, { AO::Acquire }>(dst, old, new)
            }
            (AcqRel, SeqCst) => {
                intrinsics::atomic_cxchgweak::<T, { AO::AcqRel }, { AO::SeqCst }>(dst, old, new)
            }
            (SeqCst, Relaxed) => {
                intrinsics::atomic_cxchgweak::<T, { AO::SeqCst }, { AO::Relaxed }>(dst, old, new)
            }
            (SeqCst, Acquire) => {
                intrinsics::atomic_cxchgweak::<T, { AO::SeqCst }, { AO::Acquire }>(dst, old, new)
            }
            (SeqCst, SeqCst) => {
                intrinsics::atomic_cxchgweak::<T, { AO::SeqCst }, { AO::SeqCst }>(dst, old, new)
            }
            (_, AcqRel) => panic!("there is no such thing as an acquire-release failure ordering"),
            (_, Release) => panic!("there is no such thing as a release failure ordering"),
        }
    };
    if ok { Ok(val) } else { Err(val) }
}

#[inline]
#[cfg(target_has_atomic)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_and<T: Copy, U: Copy>(dst: *mut T, val: U, order: Ordering) -> T {
    // SAFETY: the caller must uphold the safety contract for `atomic_and`
    unsafe {
        match order {
            Relaxed => intrinsics::atomic_and::<T, U, { AO::Relaxed }>(dst, val),
            Acquire => intrinsics::atomic_and::<T, U, { AO::Acquire }>(dst, val),
            Release => intrinsics::atomic_and::<T, U, { AO::Release }>(dst, val),
            AcqRel => intrinsics::atomic_and::<T, U, { AO::AcqRel }>(dst, val),
            SeqCst => intrinsics::atomic_and::<T, U, { AO::SeqCst }>(dst, val),
        }
    }
}

#[inline]
#[cfg(target_has_atomic)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_nand<T: Copy, U: Copy>(dst: *mut T, val: U, order: Ordering) -> T {
    // SAFETY: the caller must uphold the safety contract for `atomic_nand`
    unsafe {
        match order {
            Relaxed => intrinsics::atomic_nand::<T, U, { AO::Relaxed }>(dst, val),
            Acquire => intrinsics::atomic_nand::<T, U, { AO::Acquire }>(dst, val),
            Release => intrinsics::atomic_nand::<T, U, { AO::Release }>(dst, val),
            AcqRel => intrinsics::atomic_nand::<T, U, { AO::AcqRel }>(dst, val),
            SeqCst => intrinsics::atomic_nand::<T, U, { AO::SeqCst }>(dst, val),
        }
    }
}

#[inline]
#[cfg(target_has_atomic)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_or<T: Copy, U: Copy>(dst: *mut T, val: U, order: Ordering) -> T {
    // SAFETY: the caller must uphold the safety contract for `atomic_or`
    unsafe {
        match order {
            SeqCst => intrinsics::atomic_or::<T, U, { AO::SeqCst }>(dst, val),
            Acquire => intrinsics::atomic_or::<T, U, { AO::Acquire }>(dst, val),
            Release => intrinsics::atomic_or::<T, U, { AO::Release }>(dst, val),
            AcqRel => intrinsics::atomic_or::<T, U, { AO::AcqRel }>(dst, val),
            Relaxed => intrinsics::atomic_or::<T, U, { AO::Relaxed }>(dst, val),
        }
    }
}

#[inline]
#[cfg(target_has_atomic)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_xor<T: Copy, U: Copy>(dst: *mut T, val: U, order: Ordering) -> T {
    // SAFETY: the caller must uphold the safety contract for `atomic_xor`
    unsafe {
        match order {
            SeqCst => intrinsics::atomic_xor::<T, U, { AO::SeqCst }>(dst, val),
            Acquire => intrinsics::atomic_xor::<T, U, { AO::Acquire }>(dst, val),
            Release => intrinsics::atomic_xor::<T, U, { AO::Release }>(dst, val),
            AcqRel => intrinsics::atomic_xor::<T, U, { AO::AcqRel }>(dst, val),
            Relaxed => intrinsics::atomic_xor::<T, U, { AO::Relaxed }>(dst, val),
        }
    }
}

/// 把 `*dst` 更新成 `val` 和旧值中的最大值（按有符号数比较）
#[inline]
#[cfg(target_has_atomic)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_max<T: Copy>(dst: *mut T, val: T, order: Ordering) -> T {
    // SAFETY: the caller must uphold the safety contract for `atomic_max`
    unsafe {
        match order {
            Relaxed => intrinsics::atomic_max::<T, { AO::Relaxed }>(dst, val),
            Acquire => intrinsics::atomic_max::<T, { AO::Acquire }>(dst, val),
            Release => intrinsics::atomic_max::<T, { AO::Release }>(dst, val),
            AcqRel => intrinsics::atomic_max::<T, { AO::AcqRel }>(dst, val),
            SeqCst => intrinsics::atomic_max::<T, { AO::SeqCst }>(dst, val),
        }
    }
}

/// 把 `*dst` 更新成 `val` 和旧值中的最小值（按有符号数比较）
#[inline]
#[cfg(target_has_atomic)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_min<T: Copy>(dst: *mut T, val: T, order: Ordering) -> T {
    // SAFETY: the caller must uphold the safety contract for `atomic_min`
    unsafe {
        match order {
            Relaxed => intrinsics::atomic_min::<T, { AO::Relaxed }>(dst, val),
            Acquire => intrinsics::atomic_min::<T, { AO::Acquire }>(dst, val),
            Release => intrinsics::atomic_min::<T, { AO::Release }>(dst, val),
            AcqRel => intrinsics::atomic_min::<T, { AO::AcqRel }>(dst, val),
            SeqCst => intrinsics::atomic_min::<T, { AO::SeqCst }>(dst, val),
        }
    }
}

/// 把 `*dst` 更新成 `val` 和旧值中的最大值（按无符号数比较）
#[inline]
#[cfg(target_has_atomic)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_umax<T: Copy>(dst: *mut T, val: T, order: Ordering) -> T {
    // SAFETY: the caller must uphold the safety contract for `atomic_umax`
    unsafe {
        match order {
            Relaxed => intrinsics::atomic_umax::<T, { AO::Relaxed }>(dst, val),
            Acquire => intrinsics::atomic_umax::<T, { AO::Acquire }>(dst, val),
            Release => intrinsics::atomic_umax::<T, { AO::Release }>(dst, val),
            AcqRel => intrinsics::atomic_umax::<T, { AO::AcqRel }>(dst, val),
            SeqCst => intrinsics::atomic_umax::<T, { AO::SeqCst }>(dst, val),
        }
    }
}

/// 把 `*dst` 更新成 `val` 和旧值中的最小值（按无符号数比较）
#[inline]
#[cfg(target_has_atomic)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
const unsafe fn atomic_umin<T: Copy>(dst: *mut T, val: T, order: Ordering) -> T {
    // SAFETY: the caller must uphold the safety contract for `atomic_umin`
    unsafe {
        match order {
            Relaxed => intrinsics::atomic_umin::<T, { AO::Relaxed }>(dst, val),
            Acquire => intrinsics::atomic_umin::<T, { AO::Acquire }>(dst, val),
            Release => intrinsics::atomic_umin::<T, { AO::Release }>(dst, val),
            AcqRel => intrinsics::atomic_umin::<T, { AO::AcqRel }>(dst, val),
            SeqCst => intrinsics::atomic_umin::<T, { AO::SeqCst }>(dst, val),
        }
    }
}

/// 一个原子栅栏（fence）。
///
/// 栅栏会在它自己和别的线程中的原子操作或栅栏之间建立同步关系。
/// 把栅栏想成是阻止编译器和 CPU 围绕它重新排列某些类型的内存操作，会有助于理解，
/// 但这只是一个简化的模型，
/// 它没能体现出一些细微之处。
///
/// 使用原子栅栏有 3 种不同的方式：
///
/// - 原子操作 - 栅栏同步：一个具有（至少）[`Release`] 顺序语义的原子操作
///   和一个具有（至少）[`Acquire`] 顺序语义的栅栏同步。
/// - 栅栏 - 原子操作同步：一个具有（至少）[`Release`] 顺序语义的栅栏
///   和一个具有（至少）[`Acquire`] 顺序语义的原子操作同步。
/// - 栅栏 - 栅栏同步：一个具有（至少）[`Release`] 顺序语义的栅栏
///   和一个具有（至少）[`Acquire`] 顺序语义的栅栏同步。
///
/// 这 3 种方式是对常规的、不用栅栏的“原子操作 - 原子操作”同步的补充。
///
/// ## <a id="atomic---fence"></a>原子操作 - 栅栏
///
/// 在下面的情况下，一个线程上的原子操作会和另一个线程上的栅栏同步：
///
/// -   在线程 1 上：
///     -   一个具有（至少）[`Release`] 顺序语义的原子操作 'X'，它在某个原子
///         对象 'm' 上进行，
///
/// -   在线程 2 上和下面这些配对：
///     -   在 'm' 上进行的一个任意顺序的原子读取 'Y'，
///     -   后面跟着一个具有（至少）[`Acquire`] 顺序语义的栅栏 'B'。
///
/// 这样就在 X 和 B 之间建立了“先发生于”（happens-before）关系。
///
/// ```text
///     Thread 1                                          Thread 2
///
/// m.store(3, Release); X ---------
///                                |
///                                |
///                                -------------> Y  if m.load(Relaxed) == 3 {
///                                               B      fence(Acquire);
///                                                      ...
///                                                  }
/// ```
///
/// ## <a id="fence---atomic"></a>栅栏 - 原子操作
///
/// 在下面的情况下，一个线程上的栅栏会和另一个线程上的原子操作同步：
///
/// -   在某个线程上：
///     -   一个具有（至少）[`Release`] 顺序语义的栅栏 'A'，
///     -   后面跟着一个在某个原子对象 'm' 上进行的任意顺序的原子写入 'X'，
///
/// -   在线程 2 上和下面这些配对：
///     -   一个具有（至少）[`Acquire`] 顺序语义的原子操作 'Y'。
///
/// 这样就在 A 和 Y 之间建立了“先发生于”（happens-before）关系。
///
/// ```text
///     Thread 1                                          Thread 2
///
/// fence(Release);      A
/// m.store(3, Relaxed); X ---------
///                                |
///                                |
///                                -------------> Y  if m.load(Acquire) == 3 {
///                                                      ...
///                                                  }
/// ```
///
/// ## <a id="fence---fence"></a>栅栏 - 栅栏
///
/// 在下面的情况下，一个线程上的栅栏会和另一个线程上的栅栏同步：
///
/// -   在线程 1 上：
///     -   一个具有（至少）[`Release`] 顺序语义的栅栏 'A'，
///     -   后面跟着一个在某个原子对象 'm' 上进行的任意顺序的原子写入 'X'，
///
/// -   在线程 2 上和下面这些配对：
///     -   在 'm' 上进行的一个任意顺序的原子读取 'Y'，
///     -   后面跟着一个具有（至少）[`Acquire`] 顺序语义的栅栏 'B'。
///
/// 这样就在 A 和 B 之间建立了“先发生于”（happens-before）关系。
///
/// ```text
///     Thread 1                                          Thread 2
///
/// fence(Release);      A --------------
/// m.store(3, Relaxed); X ---------    |
///                                |    |
///                                |    |
///                                -------------> Y  if m.load(Relaxed) == 3 {
///                                     |-------> B      fence(Acquire);
///                                                      ...
///                                                  }
/// ```
///
/// ## <a id="mandatory-atomic"></a>必须使用原子操作
///
/// 注意，在上面的例子中，关键是对 `m` 的访问必须是原子的。栅栏不能
/// 用来在不同线程的非原子访问之间建立同步。不过，
/// 多亏了“先发生于”关系，任何先发生于下面这种原子操作或栅栏的非原子访问，
/// 即具有（至少）[`Release`] 顺序语义的原子操作或栅栏，现在也都正确地
/// 和任何后发生于下面这种原子操作或栅栏的非原子访问
/// （即具有（至少）[`Acquire`] 顺序语义的）同步了。
///
/// ## <a id="memory-ordering"></a>内存顺序
///
/// 一个具有 [`SeqCst`] 顺序的栅栏，除了同时具有 [`Acquire`] 和 [`Release`]
/// 语义之外，还参与其他 [`SeqCst`] 操作和/或
/// 栅栏的全局程序顺序。
///
/// 接受 [`Acquire`]、[`Release`]、[`AcqRel`] 和 [`SeqCst`] 这几种顺序。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果 `order` 是 [`Relaxed`]，就会触发 panic。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::sync::atomic::AtomicBool;
/// use std::sync::atomic::fence;
/// use std::sync::atomic::Ordering;
///
/// // A mutual exclusion primitive based on spinlock.
/// pub struct Mutex {
///     flag: AtomicBool,
/// }
///
/// impl Mutex {
///     pub fn new() -> Mutex {
///         Mutex {
///             flag: AtomicBool::new(false),
///         }
///     }
///
///     pub fn lock(&self) {
///         // Wait until the old value is `false`.
///         while self
///             .flag
///             .compare_exchange_weak(false, true, Ordering::Relaxed, Ordering::Relaxed)
///             .is_err()
///         {}
///         // This fence synchronizes-with store in `unlock`.
///         fence(Ordering::Acquire);
///     }
///
///     pub fn unlock(&self) {
///         self.flag.store(false, Ordering::Release);
///     }
/// }
/// ```
#[inline]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
#[rustc_diagnostic_item = "fence"]
#[doc(alias = "atomic_thread_fence")]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
pub const fn fence(order: Ordering) {
    // SAFETY: using an atomic fence is safe.
    unsafe {
        match order {
            Acquire => intrinsics::atomic_fence::<{ AO::Acquire }>(),
            Release => intrinsics::atomic_fence::<{ AO::Release }>(),
            AcqRel => intrinsics::atomic_fence::<{ AO::AcqRel }>(),
            SeqCst => intrinsics::atomic_fence::<{ AO::SeqCst }>(),
            Relaxed => panic!("there is no such thing as a relaxed fence"),
        }
    }
}

/// 一个用于在单个线程内部进行同步的原子栅栏。
///
/// 和 [`fence`] 一样，这个函数会和其他原子操作以及
/// 栅栏建立同步。不过，和 [`fence`] 不同的是，`compiler_fence` 只和
/// *同一个线程内*的操作建立同步。这乍一听可能没什么用，因为一个线程内的
/// 代码通常已经是有全序的了，不需要任何进一步的同步。
/// 不过，确实有同一线程上的代码在没有同步的情况下运行的情况：
/// - 最常见的情况是*信号处理函数*（signal handler）：信号处理函数运行在
///   被它中断的代码所在的同一个线程里，但它并没有和那段代码同步。可以用 `compiler_fence`
///   在一个线程和它的信号处理函数之间建立同步，
///   就像可以用 `fence` 跨线程建立同步那样。
/// - 类似的情况也可能出现在嵌入式编程的中断处理函数中，或者在自定义的
///   抢占式绿色线程（green thread）实现中。一般来说，`compiler_fence` 可以和
///   保证运行在同一个硬件 CPU 上的代码建立同步。
///
/// 关于如何用栅栏来实现同步，请参阅 [`fence`]。注意，就像
/// [`fence`] 一样，同步仍然要求两个线程都使用原子操作——
/// 不可能只靠栅栏和非原子操作来完成同步。
///
/// `compiler_fence` 不会生成任何机器码。不过，注意 `compiler_fence` 也
/// *不是*一个“编译器屏障”。把 `compiler_fence` 想成是阻止编译器围绕它
/// 重新排列某些类型的内存操作，会有助于理解，但这只是一个简化的
/// 模型，它没能体现出一些细微之处。它真正给出的唯一保证是，
/// `compiler_fence` 能和信号处理函数以及类似的代码建立同步，
/// 前提是遵守 [`fence`] 文档中描述的规则。
///
/// `compiler_fence` 对应于 C 和 C++ 中的 [`atomic_signal_fence`]。
///
/// [`atomic_signal_fence`]: https://en.cppreference.com/w/cpp/atomic/atomic_signal_fence
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果 `order` 是 [`Relaxed`]，就会触发 panic。
///
/// # <a id="examples"></a>示例
///
/// 如果没有这两个 `compiler_fence` 调用，`signal_handler` 里对 `IMPORTANT_VARIABLE` 的读取
/// 就是*未定义行为*，因为它构成了数据竞争，尽管一切都是发生在单个线程里的。
/// 这是因为信号处理函数被认为是和与它关联的线程并发运行的，
/// 要在线程和它的信号处理函数之间传递数据，需要显式的同步。
/// 下面的代码使用两个 `compiler_fence` 调用来建立常见的
/// release-acquire（释放-获取）同步模式（图示请参阅 [`fence`]）。
///
/// ```
/// use std::sync::atomic::AtomicBool;
/// use std::sync::atomic::Ordering;
/// use std::sync::atomic::compiler_fence;
///
/// static mut IMPORTANT_VARIABLE: usize = 0;
/// static IS_READY: AtomicBool = AtomicBool::new(false);
///
/// fn main() {
///     unsafe { IMPORTANT_VARIABLE = 42 };
///     // Marks earlier writes as being released with future relaxed stores.
///     compiler_fence(Ordering::Release);
///     IS_READY.store(true, Ordering::Relaxed);
/// }
///
/// fn signal_handler() {
///     if IS_READY.load(Ordering::Relaxed) {
///         // Acquires writes that were released with relaxed stores that we read from.
///         compiler_fence(Ordering::Acquire);
///         assert_eq!(unsafe { IMPORTANT_VARIABLE }, 42);
///     }
/// }
/// ```
#[inline]
#[stable(feature = "compiler_fences", since = "1.21.0")]
#[rustc_const_unstable(feature = "const_atomic", issue = "160078")]
#[rustc_diagnostic_item = "compiler_fence"]
#[doc(alias = "atomic_signal_fence")]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
pub const fn compiler_fence(order: Ordering) {
    // SAFETY: using an atomic fence is safe.
    unsafe {
        match order {
            Acquire => intrinsics::atomic_singlethreadfence::<{ AO::Acquire }>(),
            Release => intrinsics::atomic_singlethreadfence::<{ AO::Release }>(),
            AcqRel => intrinsics::atomic_singlethreadfence::<{ AO::AcqRel }>(),
            SeqCst => intrinsics::atomic_singlethreadfence::<{ AO::SeqCst }>(),
            Relaxed => panic!("there is no such thing as a relaxed fence"),
        }
    }
}

#[cfg(target_has_atomic_load_store = "8")]
#[stable(feature = "atomic_debug", since = "1.3.0")]
impl fmt::Debug for AtomicBool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.load(Ordering::Relaxed), f)
    }
}

#[cfg(target_has_atomic_load_store = "ptr")]
#[stable(feature = "atomic_debug", since = "1.3.0")]
impl<T> fmt::Debug for AtomicPtr<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.load(Ordering::Relaxed), f)
    }
}

#[cfg(target_has_atomic_load_store = "ptr")]
#[stable(feature = "atomic_pointer", since = "1.24.0")]
impl<T> fmt::Pointer for AtomicPtr<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Pointer::fmt(&self.load(Ordering::Relaxed), f)
    }
}

/// 提示处理器：现在正处于一个忙等的自旋循环（“自旋锁”）里。
///
/// 这个函数已经被弃用，请改用 [`hint::spin_loop`]。
///
/// [`hint::spin_loop`]: crate::hint::spin_loop
#[inline]
#[stable(feature = "spin_loop_hint", since = "1.24.0")]
#[deprecated(since = "1.51.0", note = "use hint::spin_loop instead")]
pub fn spin_loop_hint() {
    spin_loop()
}
