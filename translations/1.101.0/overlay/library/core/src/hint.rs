#![stable(feature = "core_hint", since = "1.27.0")]

//! 给编译器的提示，会影响代码应该怎样生成（产出机器指令）或优化（为了让程序跑得更快而做的改写）。
//!
//! 这些提示有的在编译期（编译程序的时候）起作用，有的在运行期（程序运行的时候）起作用。

use crate::marker::Destruct;
use crate::mem::MaybeUninit;
use crate::{intrinsics, ub_checks};

/// 告诉编译器：调用这个函数的那个位置是
/// 不可能执行到的，这样也许能启用更多的优化。
///
/// # <a id="safety"></a>安全要求
///
/// 执行到这个函数属于 *未定义行为*（Undefined Behavior，Rust 不规定会发生什么）。
///
/// 由于编译器假定任何形式的未定义行为都永远
/// 不会发生，所以它会删掉周围代码中所有它能
/// 判定必然会导致调用 `unreachable_unchecked()` 的分支。
///
/// 如果使用这个函数时所暗含的假设其实是错的——
/// 也就是说，如果调用 `unreachable_unchecked()` 的那个位置其实
/// 在运行时是执行得到的——那么编译器可能已经为这种情况生成了莫名其妙的机器
/// 指令，甚至出现在看似无关的代码中，
/// 从而造成很难调试的问题。
///
/// 请尽量少用这个函数。可以考虑改用 [`unreachable!`] 宏，
/// 它可能会妨碍一些优化，但如果真的
/// 执行到了那里，则会安全地 panic（程序报错并中止）。请做基准测试（测量代码运行快慢的测试），看看使用
/// `unreachable_unchecked()` 能不能带来性能上的好处。
///
/// # <a id="examples"></a>示例
///
/// `unreachable_unchecked()` 可以用在这样的情况下：编译器
/// 无法证明先前已经确立的不变量（任何时候都必须成立的规则）。如果这些不变量
/// 是由编译器无法分析的外部代码维持的，那么这种情况
/// 就更有可能出现。
/// ```
/// fn prepare_inputs(divisors: &mut Vec<u32>) {
///     // Note to future-self when making changes: The invariant established
///     // here is NOT checked in `do_computation()`; if this changes, you HAVE
///     // to change `do_computation()`.
///     divisors.retain(|divisor| *divisor != 0)
/// }
///
/// /// # Safety
/// /// All elements of `divisor` must be non-zero.
/// unsafe fn do_computation(i: u32, divisors: &[u32]) -> u32 {
///     divisors.iter().fold(i, |acc, divisor| {
///         // Convince the compiler that a division by zero can't happen here
///         // and a check is not needed below.
///         if *divisor == 0 {
///             // Safety: `divisor` can't be zero because of `prepare_inputs`,
///             // but the compiler does not know about this. We *promise*
///             // that we always call `prepare_inputs`.
///             unsafe { std::hint::unreachable_unchecked() }
///         }
///         // The compiler would normally introduce a check here that prevents
///         // a division by zero. However, if `divisor` was zero, the branch
///         // above would reach what we explicitly marked as unreachable.
///         // The compiler concludes that `divisor` can't be zero at this point
///         // and removes the - now proven useless - check.
///         acc / divisor
///     })
/// }
///
/// let mut divisors = vec![2, 0, 4];
/// prepare_inputs(&mut divisors);
/// let result = unsafe {
///     // Safety: prepare_inputs() guarantees that divisors is non-zero
///     do_computation(100, &divisors)
/// };
/// assert_eq!(result, 12);
///
/// ```
///
/// 虽然在下面这个例子里使用 `unreachable_unchecked()` 是完全健全的（不会导致未定义行为），
/// 因为编译器能够证明这里不可能发生除以零，但是基准测试（测量代码运行快慢的测试）表明，
/// `unreachable_unchecked()` 相比
/// 使用 [`unreachable!`] 没有任何好处，而后者不会引入
/// 出现未定义行为的可能性。
///
/// ```
/// fn div_1(a: u32, b: u32) -> u32 {
///     use std::hint::unreachable_unchecked;
///
///     // `b.saturating_add(1)` is always positive (not zero),
///     // hence `checked_div` will never return `None`.
///     // Therefore, the else branch is unreachable.
///     a.checked_div(b.saturating_add(1))
///         .unwrap_or_else(|| unsafe { unreachable_unchecked() })
/// }
///
/// assert_eq!(div_1(7, 0), 7);
/// assert_eq!(div_1(9, 1), 4);
/// assert_eq!(div_1(11, u32::MAX), 0);
/// ```
#[inline]
#[stable(feature = "unreachable", since = "1.27.0")]
#[rustc_const_stable(feature = "const_unreachable_unchecked", since = "1.57.0")]
#[track_caller]
pub const unsafe fn unreachable_unchecked() -> ! {
    ub_checks::assert_unsafe_precondition!(
        check_language_ub,
        "hint::unreachable_unchecked must never be reached",
        () => false
    );
    // SAFETY: the safety contract for `intrinsics::unreachable` must
    // be upheld by the caller.
    unsafe { intrinsics::unreachable() }
}

/// 向编译器做出一个 *健全性*（内存安全）方面的承诺：`cond` 成立。
///
/// 这也许能让优化器（编译器里负责让代码跑得更快的部分）把事情简化，但也可能让生成的代码
/// 变慢。无论哪种情况，调用它都很可能让编译花更长的时间。
///
/// 你可能在别的地方见过它，叫作
/// [`llvm.assume`](https://llvm.org/docs/LangRef.html#llvm-assume-intrinsic)，在 C 语言里则叫
/// [`__builtin_assume`](https://clang.llvm.org/docs/LanguageExtensions.html#builtin-assume)。
///
/// 这样做会把一个正确性要求（违反了只是结果不对）升级成健全性要求（违反了会导致未定义行为）。没有
/// 非常好的理由，就不要这么做。
///
/// # <a id="usage"></a>用法
///
/// 这是一个视情况使用的微优化（只带来很小性能提升的优化）工具，而且它被允许什么都不做。每次使用
/// 都应该配一个可重复的基准测试来证明它的价值，并且要准备好将来把它删掉，
/// 以防优化器变得更聪明之后不再需要它。
///
/// 条件越复杂，它就越不可能派上用场。例如，
/// `assert_unchecked(foo.is_sorted())` 这个值已经足够复杂，编译器不太可能
/// 利用得上它。
///
/// 也没有必要对一些东西的基本性质做 `assert_unchecked`。例如，
/// 编译器早就知道 `count_ones` 的取值范围，所以下面这样写没有任何好处：
/// `let n = u32::count_ones(x); assert_unchecked(n <= u32::BITS);`。
///
/// `assert_unchecked` 在逻辑上等价于 `if !cond { unreachable_unchecked(); }`。如果
/// 你忍不住想写 `assert_unchecked(false)`，那么就应该
/// 直接使用 [`unreachable_unchecked()`]。
///
/// # <a id="safety"></a>安全要求
///
/// `cond` 必须为 `true`。用 `false` 来调用它，会立刻造成未定义行为（UB，Rust 不规定会发生什么）。
///
/// # <a id="example"></a>示例
///
/// ```
/// use core::hint;
///
/// /// # Safety
/// ///
/// /// `p` must be nonnull and valid
/// pub unsafe fn next_value(p: *const i32) -> i32 {
///     // SAFETY: caller invariants guarantee that `p` is not null
///     unsafe { hint::assert_unchecked(!p.is_null()) }
///
///     if p.is_null() {
///         return -1;
///     } else {
///         // SAFETY: caller invariants guarantee that `p` is valid
///         unsafe { *p + 1 }
///     }
/// }
/// ```
///
/// 如果没有 `assert_unchecked`，上面的函数在开启
/// 优化时会生成下面的代码：
///
/// ```asm
/// next_value:
///         test    rdi, rdi
///         je      .LBB0_1
///         mov     eax, dword ptr [rdi]
///         inc     eax
///         ret
/// .LBB0_1:
///         mov     eax, -1
///         ret
/// ```
///
/// 加上断言（声明某个条件成立）之后，优化器（编译器里负责让代码跑得更快的部分）就能删掉多余的检查：
///
/// ```asm
/// next_value:
///         mov     eax, dword ptr [rdi]
///         inc     eax
///         ret
/// ```
///
/// 这个例子和真实世界中会用的代码很不一样：把断言
/// 紧挨着放在检查同一件事的代码旁边是多余的；而且解引用（用指针取到它所指的值）一个
/// 指针时，本身就自带了它不为空的假设。不过，这个例子展示了
/// 即便行为之间的关联不那么明显，优化器也能做出哪些种类的改动。
#[track_caller]
#[inline(always)]
#[doc(alias = "assume")]
#[stable(feature = "hint_assert_unchecked", since = "1.81.0")]
#[rustc_const_stable(feature = "hint_assert_unchecked", since = "1.81.0")]
pub const unsafe fn assert_unchecked(cond: bool) {
    // SAFETY: The caller promised `cond` is true.
    unsafe {
        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "hint::assert_unchecked must never be called when the condition is false",
            (cond: bool = cond) => cond,
        );
        crate::intrinsics::assume(cond);
    }
}

/// 发出一条机器指令，告诉处理器（CPU）：它正运行在一个
/// 忙等待（空转着反复等待）的自旋循环（“自旋锁”，spin lock）里。
///
/// 收到自旋循环的信号后，处理器可以调整自己的行为，例如
/// 省电，或者切换超线程（hyper-thread，把一个 CPU 核心当成两个来用的技术）。
///
/// 这个函数和 [`thread::yield_now`] 不同：后者会直接
/// 把执行机会让给系统的调度器（scheduler，决定接下来运行哪个线程的部分），而 `spin_loop` 并不会和
/// 操作系统打交道。
///
/// `spin_loop` 的一个常见用途，是在同步原语（帮多个线程协调工作的基础工具）的 CAS（比较并交换）循环里，实现有次数上限的乐观
/// 自旋等待（乐观的意思是预期只需要等很短的时间）。为了避免
/// 优先级反转（priority inversion，低优先级线程反而挡住了高优先级线程）这类问题，强烈建议让自旋循环
/// 在有限的迭代次数之后结束，并调用合适的阻塞式（blocking，会停下来等待的）
/// 系统调用（syscall，请操作系统帮忙做事的请求）。
///
/// **注意**：在不支持接收自旋循环提示的平台上，这个
/// 函数什么也不会做。
///
/// # <a id="examples"></a>示例
///
/// ```ignore-wasm
/// use std::sync::atomic::{AtomicBool, Ordering};
/// use std::sync::Arc;
/// use std::{hint, thread};
///
/// // A shared atomic value that threads will use to coordinate
/// let live = Arc::new(AtomicBool::new(false));
///
/// // In a background thread we'll eventually set the value
/// let bg_work = {
///     let live = live.clone();
///     thread::spawn(move || {
///         // Do some work, then make the value live
///         do_some_work();
///         live.store(true, Ordering::Release);
///     })
/// };
///
/// // Back on our current thread, we wait for the value to be set
/// while !live.load(Ordering::Acquire) {
///     // The spin loop is a hint to the CPU that we're waiting, but probably
///     // not for very long
///     hint::spin_loop();
/// }
///
/// // The value is now set
/// # fn do_some_work() {}
/// do_some_work();
/// bg_work.join()?;
/// # Ok::<(), Box<dyn core::any::Any + Send + 'static>>(())
/// ```
///
/// [`thread::yield_now`]: ../../std/thread/fn.yield_now.html
#[inline(always)]
#[stable(feature = "renamed_spin_loop", since = "1.49.0")]
pub fn spin_loop() {
    crate::cfg_select! {
        miri => {
            unsafe extern "Rust" {
                safe fn miri_spin_loop();
            }

            // Miri does support some of the intrinsics that are called below, but to guarantee
            // consistent behavior across targets, this custom function is used.
            miri_spin_loop();
        }
        target_arch = "x86" => {
            // SAFETY: the `cfg` attr ensures that we only execute this on x86 targets.
            crate::arch::x86::_mm_pause()
        }
        target_arch = "x86_64" => {
            // SAFETY: the `cfg` attr ensures that we only execute this on x86_64 targets.
            crate::arch::x86_64::_mm_pause()
        }
        target_arch = "riscv32" => crate::arch::riscv32::pause(),
        target_arch = "riscv64" => crate::arch::riscv64::pause(),
        any(target_arch = "aarch64", target_arch = "arm64ec") => {
            // SAFETY: the `cfg` attr ensures that we only execute this on aarch64 targets.
            unsafe { crate::arch::aarch64::__isb(crate::arch::aarch64::SY) }
        }
        all(
            target_arch = "arm",
            any(
                all(target_feature = "v6k", not(target_feature = "thumb-mode")),
                target_feature = "v6t2",
                all(target_feature = "v6", target_feature = "mclass"),
            )
        ) => {
            // The `cfg` attr ensures that we only execute this on arm
            // targets with support for the this feature. On ARMv6 in Thumb
            // mode, T2 is required (see Arm DDI0406C Section A8.8.427),
            // otherwise ARMv6-M or ARMv6K is enough
            crate::arch::arm::__yield()
        }
        target_arch = "loongarch32" => crate::arch::loongarch32::ibar::<0>(),
        target_arch = "loongarch64" => crate::arch::loongarch64::ibar::<0>(),
        _ => { /* do nothing */ }
    }
}

/// 这是一个恒等函数（传进去什么，就原样返回什么），它 *__提示__* 编译器（把源代码转成可运行程序的工具）：
/// 对 `black_box` 可能做的事，要按最坏的情况来估计。
///
/// 和 [`std::convert::identity`] 不同，Rust 鼓励编译器这样假定：`black_box` 可以
/// 用 `dummy` 做 Rust 代码允许做的任何合法的事情，只要不会
/// 在调用它的代码里造成未定义行为（Rust 不规定会发生什么）。正因为有这个特点，`black_box` 很适合用在某些代码里，
/// 这些代码不希望发生某些优化（编译器为了让程序跑得更快而自动做的改写），比如基准测试（测量代码运行快慢的测试）。
///
/// <div class="warning">
///
/// 不过要注意，`black_box` 只能（而且只可能）以“尽力而为”的方式提供。至于它
/// 到底能挡住多少优化，则可能因平台和所用的代码生成后端（编译器里真正生成机器码的那部分）
/// 而不同。除了“它会像恒等函数那样原样返回值”这一点以外，程序不能为了*正确性*而依赖 `black_box`。
/// 因此，**绝对不能靠它来控制程序的关键行为。**
/// 这也意味着，在密码学（研究加密的学问）或安全方面，这个函数
/// 不提供任何保证。
///
/// 这个限制并不是 `black_box` 独有的；在整个 Rust 语言里，
/// 都没有哪种机制能提供恒定时间密码学（让代码运行的时间不随输入而变的加密方法）所需要的保证。
/// （LLVM 里也没有这样的机制，所以其他所有基于 LLVM 的编译器也都是这样。）
///
/// </div>
///
/// [`std::convert::identity`]: crate::convert::identity
///
/// # <a id="when-is-this-useful"></a>什么时候有用？
///
/// 虽然不适合用在那些不容出错的关键场合，但在做基准测试时，`black_box` 的功能
/// 一般是可以信赖的，也应该在这种场合使用它。它会尽力确保
/// 编译器不会根据上下文（周围的代码）把你想测试的那部分代码优化掉。
/// 例如：
///
/// ```
/// fn contains(haystack: &[&str], needle: &str) -> bool {
///     haystack.iter().any(|x| x == &needle)
/// }
///
/// pub fn benchmark() {
///     let haystack = vec!["abc", "def", "ghi", "jkl", "mno"];
///     let needle = "ghi";
///     for _ in 0..10 {
///         contains(&haystack, needle);
///     }
/// }
/// ```
///
/// 理论上，编译器可以做下面这样的优化：
///
/// - `needle` 和 `haystack` 的值始终不变，于是把对 `contains` 的调用移到循环外面，
///   再删掉循环
/// - 把 `contains` 内联（把函数的代码直接展开到调用它的地方）
/// - `needle` 和 `haystack` 的值在编译时就已知，`contains` 的结果永远是 true。于是
///   删掉这个调用，换成 `true`
/// - `contains` 的结果没有被用到：把这个函数调用整个删掉
/// - `benchmark` 现在没有任何用处了：把这个函数删掉
///
/// 上面这些优化不太可能全部发生，但编译器肯定能做出其中一些，
/// 让基准测试的结果非常不准确。这时候就该让 `black_box` 出场了。
/// 请看：
///
/// ```
/// use std::hint::black_box;
///
/// // Same `contains` function.
/// fn contains(haystack: &[&str], needle: &str) -> bool {
///     haystack.iter().any(|x| x == &needle)
/// }
///
/// pub fn benchmark() {
///     let haystack = vec!["abc", "def", "ghi", "jkl", "mno"];
///     let needle = "ghi";
///     for _ in 0..10 {
///         // Force the compiler to run `contains`, even though it is a pure function whose
///         // results are unused.
///         black_box(contains(
///             // Prevent the compiler from making assumptions about the input.
///             black_box(&haystack),
///             black_box(needle),
///         ));
///     }
/// }
/// ```
///
/// 这实际上是在告诉编译器：优化不许“跨过”任何一次对 `black_box` 的调用。所以，
/// 它现在会：
///
/// - 把传给 `contains` 的两个参数都看成无法预测的：于是 `contains` 的函数体就不能再
///   根据参数的值来优化
/// - 把对 `contains` 的调用及其结果看成是易变的（每次都必须真的执行）：`benchmark` 的函数体
///   不能把它优化掉
///
/// 这样，我们的基准测试就更接近这个函数实际被使用时的情况。在实际使用中，
/// 参数通常在编译时并不知道，而且结果也会以某种方式被用到。
///
/// # <a id="how-to-use-this"></a>怎么使用
///
/// 在实际使用中，`black_box` 有两个用途：
///
/// 1. 它阻止编译器针对 `black_box` 返回的值做优化
/// 2. 它强制把传给 `black_box` 的值计算出来，即使 `black_box` 的返回值没有被用到
///
/// ```
/// use std::hint::black_box;
///
/// let zero = 0;
/// let five = 5;
///
/// // The compiler will see this and remove the `* five` call, because it knows that multiplying
/// // any integer by 0 will result in 0.
/// let c = zero * five;
///
/// // Adding `black_box` here disables the compiler's ability to reason about the first operand in the multiplication.
/// // It is forced to assume that it can be any possible number, so it cannot remove the `* five`
/// // operation.
/// let c = black_box(zero) * five;
/// ```
///
/// 虽然大多数情况不会像上面的例子这样一目了然，但它仍然说明了
/// `black_box` 可以怎么用。给一个函数做基准测试时，你通常想把它的输入包在
/// `black_box` 里，这样编译器就无法做出那些在真实
/// 使用中不可能出现的优化。
///
/// ```
/// use std::hint::black_box;
///
/// // This is a simple function that increments its input by 1. Note that it is pure, meaning it
/// // has no side-effects. This function has no effect if its result is unused. (An example of a
/// // function *with* side-effects is `println!()`.)
/// fn increment(x: u8) -> u8 {
///     x + 1
/// }
///
/// // Here, we call `increment` but discard its result. The compiler, seeing this and knowing that
/// // `increment` is pure, will eliminate this function call entirely. This may not be desired,
/// // though, especially if we're trying to track how much time `increment` takes to execute.
/// let _ = increment(black_box(5));
///
/// // Here, we force `increment` to be executed. This is because the compiler treats `black_box`
/// // as if it has side-effects, and thus must compute its input.
/// let _ = black_box(increment(black_box(5)));
/// ```
///
/// 可能还有别的情况，你想把一个函数的结果包在
/// `black_box` 里，强迫它执行。不过这要看具体情况，而且可能没有任何效果
/// （比如当这个函数返回的是零大小类型（大小为 0、不占内存的类型），例如 [`()` 单元类型][unit]）。
///
/// 注意，`black_box` 不会影响它的输入被怎样处理，只会影响它的输出。因此，
/// 传给 `black_box` 的表达式仍然可能被优化：
///
/// ```
/// use std::hint::black_box;
///
/// // The compiler sees this...
/// let y = black_box(5 * 10);
///
/// // ...as this. As such, it will likely simplify `5 * 10` to just `50`.
/// let _0 = 5 * 10;
/// let y = black_box(_0);
/// ```
///
/// 在上面的例子中，`5 * 10` 这个表达式被看成和 `black_box` 调用无关，
/// 所以编译器仍然会优化它。要避免这一点，你可以把乘法运算
/// 移到 `black_box` 外面：
///
/// ```
/// use std::hint::black_box;
///
/// // No assumptions can be made about either operand, so the multiplication is not optimized out.
/// let y = black_box(5) * black_box(10);
/// ```
///
/// 在常量求值（在编译时直接算出值的阶段）期间，`black_box` 被当成空操作（什么都不做）。
#[inline]
#[stable(feature = "bench_black_box", since = "1.66.0")]
#[rustc_const_stable(feature = "const_black_box", since = "1.86.0")]
pub const fn black_box<T>(dummy: T) -> T {
    crate::intrinsics::black_box(dummy)
}

/// 这是一个恒等函数（传进去什么，就原样返回什么）。如果调用者没有使用给出的值，它就会触发 `unused_must_use` 警告。
/// 这里说的“使用”，例如把值返回、存进变量、
/// 等等。
///
/// 它主要是给宏（一种能自动生成代码的写法）生成的代码用的。在那样的代码里，
/// 不管是把 [`#[must_use]` 属性][must_use] 加在类型上还是加在函数上，都
/// 不方便。
///
/// [must_use]: https://doc.rust-lang.org/reference/attributes/diagnostics.html#the-must_use-attribute
///
/// # <a id="example"></a>示例
///
/// ```
/// #![feature(hint_must_use)]
///
/// use core::fmt;
///
/// pub struct Error(/* ... */);
///
/// #[macro_export]
/// macro_rules! make_error {
///     ($($args:expr),*) => {
///         core::hint::must_use({
///             let error = make_error(core::format_args!($($args),*));
///             error
///         })
///     };
/// }
///
/// // Implementation detail of make_error! macro.
/// #[doc(hidden)]
/// pub fn make_error(args: fmt::Arguments<'_>) -> Error {
///     Error(/* ... */)
/// }
///
/// fn demo() -> Option<Error> {
///     if true {
///         // Oops, meant to write `return Some(make_error!("..."));`
///         Some(make_error!("..."));
///     }
///     None
/// }
/// #
/// # // Make rustdoc not wrap the whole snippet in fn main, so that $crate::make_error works
/// # fn main() {}
/// ```
///
/// 在上面的例子中，我们希望 `unused_must_use` 这条 lint（编译器用来检查代码、发现问题就发出警告的规则）能作用于
/// 由 `make_error!` 创建的值。然而，在这里把 `#[must_use]` 加在结构体上，
/// 或者把 `#[must_use]` 加在函数上，都不合适，所以这个宏展开出来的代码
/// 改用了 `core::hint::must_use`。
///
/// - 我们不想在 `struct Error` 上加 `#[must_use]`，因为那样会让下面这段本来没有问题的代码
///   触发警告：
///
///   ```
///   # struct Error;
///   #
///   fn f(arg: &str) -> Result<(), Error>
///   # { Ok(()) }
///
///   #[test]
///   fn t() {
///       // Assert that `f` returns error if passed an empty string.
///       // A value of type `Error` is unused here but that's not a problem.
///       f("").unwrap_err();
///   }
///   ```
///
/// - 在 `fn make_error` 上加 `#[must_use]` 也行不通，因为它的返回值
///   其实*是*被用到了：它就是 `let` 语句等号右边的那部分。这条 `let`
///   语句看起来没什么用，但实际上是必需的，目的是确保
///   `format_args` 展开后产生的临时值（用完就丢的中间结果）不会一直存活到
///   `Error` 创建之后，因为让它们活过那个时刻，可能会在异步代码中
///   引发自动 trait（满足条件就会自动实现的约定）方面的问题：
///
///   ```
///   # #![feature(hint_must_use)]
///   #
///   # struct Error;
///   #
///   # macro_rules! make_error {
///   #     ($($args:expr),*) => {
///   #         core::hint::must_use({
///   #             // If `let` isn't used, then `f()` produces a non-Send future.
///   #             let error = make_error(core::format_args!($($args),*));
///   #             error
///   #         })
///   #     };
///   # }
///   #
///   # fn make_error(args: core::fmt::Arguments<'_>) -> Error {
///   #     Error
///   # }
///   #
///   async fn f() {
///       // Using `let` inside the make_error expansion causes temporaries like
///       // `unsync()` to drop at the semicolon of that `let` statement, which
///       // is prior to the await point. They would otherwise stay around until
///       // the semicolon on *this* statement, which is after the await point,
///       // and the enclosing Future would not implement Send.
///       log(make_error!("look: {:p}", unsync())).await;
///   }
///
///   async fn log(error: Error) {/* ... */}
///
///   // Returns something without a Sync impl.
///   fn unsync() -> *const () {
///       0 as *const ()
///   }
///   #
///   # fn test() {
///   #     fn assert_send(_: impl Send) {}
///   #     assert_send(f());
///   # }
///   ```
#[unstable(feature = "hint_must_use", issue = "94745")]
#[must_use] // <-- :)
#[inline(always)]
pub const fn must_use<T>(value: T) -> T {
    value
}

/// 向编译器（把源代码转成可运行程序的工具）提示：某个分支条件很可能为真。
/// 返回传给它的值。
///
/// 它可以和 `if` 或者布尔值（只有真、假两种取值的类型）的 `match` 表达式一起使用。
///
/// 如果用在分支条件之外，它仍然可能影响附近的一个分支，但
/// 很可能不会起任何作用。
///
/// 它也可以用在表达式的一部分上，例如 `likely(a) && unlikely(b)`，或者用在
/// 复合表达式（由几个较小的表达式组合成的表达式）上，例如 `likely(a && b)`。用在复合表达式上时，它的
/// 效果如下：
/// ```text
///     likely(!a) => !unlikely(a)
///     likely(a && b) => likely(a) && likely(b)
///     likely(a || b) => a || likely(b)
/// ```
///
/// 另请参阅函数 [`cold_path()`]，对于地道的 Rust 代码来说，它可能更合适。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(likely_unlikely)]
/// use core::hint::likely;
///
/// fn foo(x: i32) {
///     if likely(x > 0) {
///         println!("this branch is likely to be taken");
///     } else {
///         println!("this branch is unlikely to be taken");
///     }
///
///     match likely(x > 0) {
///         true => println!("this branch is likely to be taken"),
///         false => println!("this branch is unlikely to be taken"),
///     }
///
///     // Use outside of a branch condition may still influence a nearby branch
///     let cond = likely(x != 0);
///     if cond {
///         println!("this branch is likely to be taken");
///     }
/// }
/// ```
#[unstable(feature = "likely_unlikely", issue = "151619")]
#[inline(always)]
pub const fn likely(b: bool) -> bool {
    crate::intrinsics::likely(b)
}

/// 向编译器（把源代码转成可运行程序的工具）提示：某个分支条件不太可能为真。
/// 返回传给它的值。
///
/// 它可以和 `if` 或者布尔值（只有真、假两种取值的类型）的 `match` 表达式一起使用。
///
/// 如果用在分支条件之外，它仍然可能影响附近的一个分支，但
/// 很可能不会起任何作用。
///
/// 它也可以用在表达式的一部分上，例如 `likely(a) && unlikely(b)`，或者用在
/// 复合表达式（由几个较小的表达式组合成的表达式）上，例如 `unlikely(a && b)`。用在复合表达式上时，它的
/// 效果如下：
/// ```text
///     unlikely(!a) => !likely(a)
///     unlikely(a && b) => a && unlikely(b)
///     unlikely(a || b) => unlikely(a) || unlikely(b)
/// ```
///
/// 另请参阅函数 [`cold_path()`]，对于地道的 Rust 代码来说，它可能更合适。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(likely_unlikely)]
/// use core::hint::unlikely;
///
/// fn foo(x: i32) {
///     if unlikely(x > 0) {
///         println!("this branch is unlikely to be taken");
///     } else {
///         println!("this branch is likely to be taken");
///     }
///
///     match unlikely(x > 0) {
///         true => println!("this branch is unlikely to be taken"),
///         false => println!("this branch is likely to be taken"),
///     }
///
///     // Use outside of a branch condition may still influence a nearby branch
///     let cond = unlikely(x != 0);
///     if cond {
///         println!("this branch is unlikely to be taken");
///     }
/// }
/// ```
#[unstable(feature = "likely_unlikely", issue = "151619")]
#[inline(always)]
pub const fn unlikely(b: bool) -> bool {
    crate::intrinsics::unlikely(b)
}

/// 向编译器（把源代码转成可运行程序的工具）提示：给定的路径是冷的（cold），也就是说，程序走到这条路径的可能性很小。编译器可能会
/// 选择优先优化那些不冷的路径，而牺牲冷路径。
///
/// 注意，和所有的提示一样，它对代码生成（编译器生成机器码的步骤）的确切效果并没有保证。如果这个分支被走到的次数比预想的多，使用 `cold_path` 反而
/// 可能*降低*性能。建议
/// 做基准测试来判断这个函数到底有没有用。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use core::hint::cold_path;
///
/// fn foo(x: &[i32]) {
///     if let Some(first) = x.get(0) {
///         // this is the fast path
///     } else {
///         // this path is unlikely
///         cold_path();
///     }
/// }
///
/// fn bar(x: i32) -> i32 {
///     match x {
///         1 => 10,
///         2 => 100,
///         3 => { cold_path(); 1000 }, // this branch is unlikely
///         _ => { cold_path(); 10000 }, // this is also unlikely
///     }
/// }
/// ```
///
/// 它还可以用来实现 `likely` 和 `unlikely` 这两个辅助函数，这样提示的就是条件，
/// 而不是分支：
///
/// ```
/// use core::hint::cold_path;
///
/// #[inline(always)]
/// pub const fn likely(b: bool) -> bool {
///     if !b {
///         cold_path();
///     }
///     b
/// }
///
/// #[inline(always)]
/// pub const fn unlikely(b: bool) -> bool {
///     if b {
///         cold_path();
///     }
///     b
/// }
///
/// fn foo(x: i32) {
///     if likely(x > 0) {
///         println!("this branch is likely to be taken");
///     } else {
///         println!("this branch is unlikely to be taken");
///     }
/// }
/// ```
#[stable(feature = "cold_path", since = "1.95.0")]
#[rustc_const_stable(feature = "cold_path", since = "1.95.0")]
#[inline(always)]
// Even if for some reason the cold_path intrinsic is not visible to codegen, the coldness will
// ensure that branches this is in are still known to be cold.
#[cold]
pub const fn cold_path() {
    crate::intrinsics::cold_path()
}

/// 返回 `true_val` 或 `false_val` 中的某一个，具体取决于
/// `condition` 的值；同时向编译器（把源代码转成可运行程序的工具）提示：这个 `condition` 很难被
/// CPU 的分支预测器（处理器里猜测程序接下来会走哪条分支的部件）猜对。
///
/// 这个方法在功能上等价于
/// ```ignore (this is just for illustrative purposes)
/// fn select_unpredictable<T>(b: bool, true_val: T, false_val: T) -> T {
///     if b { true_val } else { false_val }
/// }
/// ```
/// 但生成的汇编代码（接近机器码、人能读懂的指令写法）可能不同。具体来说，在带有
/// 条件移动或选择指令（比如 x86 上的 `cmov`，或者 ARM 上的 `csel`）
/// 的平台上，优化器（编译器里负责改进代码性能的部分）可能会用这些指令来避免分支。
/// 如果分支预测器很难猜对
/// `condition`（比如在二分查找的实现里就会这样），这样做就能
/// 提升性能。
///
/// 不过要注意，这种下降（lowering，把代码改写成更底层指令的做法）并不保证会发生（在任何平台上都是如此），
/// 在试图编写密码学上的恒定时间（运行时间不随输入而改变）代码时，不应该依赖它。
/// 另外要注意，如果
/// `condition` 很容易被预测，这种下降反而可能*降低*性能。建议
/// 做基准测试来判断这个函数到底有没有用。
///
/// # <a id="examples"></a>示例
///
/// 把值均匀地分到两个桶里：
/// ```
/// use std::hash::BuildHasher;
/// use std::hint;
///
/// fn append<H: BuildHasher>(hasher: &H, v: i32, bucket_one: &mut Vec<i32>, bucket_two: &mut Vec<i32>) {
///     let hash = hasher.hash_one(&v);
///     let bucket = hint::select_unpredictable(hash % 2 == 0, bucket_one, bucket_two);
///     bucket.push(v);
/// }
/// # let hasher = std::collections::hash_map::RandomState::new();
/// # let mut bucket_one = Vec::new();
/// # let mut bucket_two = Vec::new();
/// # append(&hasher, 42, &mut bucket_one, &mut bucket_two);
/// # assert_eq!(bucket_one.len() + bucket_two.len(), 1);
/// ```
#[inline(always)]
#[stable(feature = "select_unpredictable", since = "1.88.0")]
#[rustc_const_unstable(feature = "const_select_unpredictable", issue = "145938")]
pub const fn select_unpredictable<T>(condition: bool, true_val: T, false_val: T) -> T
where
    T: [const] Destruct,
{
    // FIXME(https://github.com/rust-lang/unsafe-code-guidelines/issues/245):
    // Change this to use ManuallyDrop instead.
    let mut true_val = MaybeUninit::new(true_val);
    let mut false_val = MaybeUninit::new(false_val);

    struct DropOnPanic<T> {
        // Invariant: valid pointer and points to an initialized value that is not further used,
        // i.e. it can be dropped by this guard.
        inner: *mut T,
    }

    impl<T> Drop for DropOnPanic<T> {
        fn drop(&mut self) {
            // SAFETY: Must be guaranteed on construction of local type `DropOnPanic`.
            unsafe { self.inner.drop_in_place() }
        }
    }

    let true_ptr = true_val.as_mut_ptr();
    let false_ptr = false_val.as_mut_ptr();

    // SAFETY: The value that is not selected is dropped, and the selected one
    // is returned. This is necessary because the intrinsic doesn't drop the
    // value that is  not selected.
    unsafe {
        // Extract the selected value first, ensure it is dropped as well if dropping the unselected
        // value panics. We construct a temporary by-pointer guard around the selected value while
        // dropping the unselected value. Arguments overlap here, so we can not use mutable
        // reference for these arguments.
        let guard = crate::intrinsics::select_unpredictable(condition, true_ptr, false_ptr);
        let drop = crate::intrinsics::select_unpredictable(condition, false_ptr, true_ptr);

        // SAFETY: both pointers are well-aligned and point to initialized values inside a
        // `MaybeUninit` each. In both possible values for `condition` the pointer `guard` and
        // `drop` do not alias (even though the two argument pairs we have selected from did alias
        // each other).
        let guard = DropOnPanic { inner: guard };
        drop.drop_in_place();
        crate::mem::forget(guard);

        // Note that it is important to use the values here. Reading from the pointer we got makes
        // LLVM forget the !unpredictable annotation sometimes (in tests, integer sized values in
        // particular seemed to confuse it, also observed in llvm/llvm-project #82340).
        crate::intrinsics::select_unpredictable(condition, true_val, false_val).assume_init()
    }
}

/// 内存预取操作（提前把要用的数据准备好的一种做法）预期的时间局部性（数据在多快之内会再次被用到的可能性）。
///
/// 局部性表示预取来的数据在不久之后再次被用到的可能性有多大，
/// 因此也决定了应该把它搬进哪一级缓存（CPU 旁边存放常用数据的高速小内存）。
///
/// 局部性只是一个提示，某些目标平台（程序要运行的那类机器）或者硬件可能会忽略它。
///
/// 和 [`prefetch_read`]、[`prefetch_write`] 这类函数一起使用。
///
/// [`prefetch_read`]: crate::hint::prefetch_read
/// [`prefetch_write`]: crate::hint::prefetch_write
#[unstable(feature = "hint_prefetch", issue = "146941")]
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Locality {
    /// 数据预计会在之后某个时候再次被用到。
    ///
    /// 通常会预取到 L3 缓存（如果 CPU 支持的话）。
    L3,
    /// 数据预计会在不久的将来再次被用到。
    ///
    /// 通常会预取到 L2 缓存。
    L2,
    /// 数据预计很快就会再次被用到。
    ///
    /// 通常会预取到 L1 缓存。
    L1,
}

impl Locality {
    /// 转换成 LLVM 为这种局部性所对应的常量。
    const fn to_llvm(self) -> i32 {
        match self {
            Self::L3 => 1,
            Self::L2 => 2,
            Self::L1 => 3,
        }
    }
}

/// 预取包含 `ptr` 的缓存行（缓存是 CPU 旁边存放常用数据的高速小内存，缓存行是它一次存取的一小块数据），供之后的读取使用。
///
/// 如果把预取放在合适的位置，并且数据在之后不久就被访问，就能减少缓存未命中（要用的数据不在缓存里）带来的等待，
/// 但这也可能增加带宽占用，或者把别的缓存行挤出去。
///
/// 预取只是一个*提示*，某些目标平台（程序要运行的那类机器）或者硬件可能会忽略它。
///
/// 传入悬空指针（不指向可用内存的指针）或无效指针是允许的：这块内存并不会
/// 真的被解引用（顺着指针去访问数据），也不会触发任何 fault（CPU 因为非法访问内存等原因报出的错误）。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(hint_prefetch)]
/// use std::hint::{Locality, prefetch_read};
/// use std::mem::size_of_val;
///
/// // Prefetch all of `slice` into the L1 cache.
/// fn prefetch_slice<T>(slice: &[T]) {
///     // On most systems the cache line size is 64 bytes.
///     for offset in (0..size_of_val(slice)).step_by(64) {
///         prefetch_read(slice.as_ptr().wrapping_add(offset), Locality::L1);
///     }
/// }
/// ```
#[inline(always)]
#[unstable(feature = "hint_prefetch", issue = "146941")]
pub const fn prefetch_read<T>(ptr: *const T, locality: Locality) {
    match locality {
        Locality::L3 => intrinsics::prefetch_read_data::<T, { Locality::L3.to_llvm() }>(ptr),
        Locality::L2 => intrinsics::prefetch_read_data::<T, { Locality::L2.to_llvm() }>(ptr),
        Locality::L1 => intrinsics::prefetch_read_data::<T, { Locality::L1.to_llvm() }>(ptr),
    }
}

/// 预取包含 `ptr` 的缓存行（缓存是 CPU 旁边存放常用数据的高速小内存，缓存行是它一次存取的一小块数据），供之后的一次读取使用，但会尽量避免
/// 污染缓存（让之后用不到的数据占掉缓存空间）。
///
/// 如果把预取放在合适的位置，并且数据在之后不久就被访问，就能减少缓存未命中（要用的数据不在缓存里）带来的等待，
/// 但这也可能增加带宽占用，或者把别的缓存行挤出去。
///
/// 预取只是一个*提示*，某些目标平台（程序要运行的那类机器）或者硬件可能会忽略它。
///
/// 传入悬空指针（不指向可用内存的指针）或无效指针是允许的：这块内存并不会
/// 真的被解引用（顺着指针去访问数据），也不会触发任何 fault（CPU 因为非法访问内存等原因报出的错误）。
#[inline(always)]
#[unstable(feature = "hint_prefetch", issue = "146941")]
pub const fn prefetch_read_non_temporal<T>(ptr: *const T, locality: Locality) {
    // The LLVM intrinsic does not currently support specifying the locality.
    let _ = locality;
    intrinsics::prefetch_read_data::<T, 0>(ptr)
}

/// 预取包含 `ptr` 的缓存行（缓存是 CPU 旁边存放常用数据的高速小内存，缓存行是它一次存取的一小块数据），供之后的写入使用。
///
/// 如果把预取放在合适的位置，并且数据在之后不久就被访问，就能减少缓存未命中（要用的数据不在缓存里）带来的等待，
/// 但这也可能增加带宽占用，或者把别的缓存行挤出去。
///
/// 预取只是一个*提示*，某些目标平台（程序要运行的那类机器）或者硬件可能会忽略它。
///
/// 传入悬空指针（不指向可用内存的指针）或无效指针是允许的：这块内存并不会
/// 真的被解引用（顺着指针去访问数据），也不会触发任何 fault（CPU 因为非法访问内存等原因报出的错误）。
#[inline(always)]
#[unstable(feature = "hint_prefetch", issue = "146941")]
pub const fn prefetch_write<T>(ptr: *mut T, locality: Locality) {
    match locality {
        Locality::L3 => intrinsics::prefetch_write_data::<T, { Locality::L3.to_llvm() }>(ptr),
        Locality::L2 => intrinsics::prefetch_write_data::<T, { Locality::L2.to_llvm() }>(ptr),
        Locality::L1 => intrinsics::prefetch_write_data::<T, { Locality::L1.to_llvm() }>(ptr),
    }
}

/// 预取包含 `ptr` 的缓存行（缓存是 CPU 旁边存放常用数据的高速小内存，缓存行是它一次存取的一小块数据），供之后的一次写入使用，但会尽量避免
/// 污染缓存（让之后用不到的数据占掉缓存空间）。
///
/// 如果把预取放在合适的位置，并且数据在之后不久就被访问，就能减少缓存未命中（要用的数据不在缓存里）带来的等待，
/// 但这也可能增加带宽占用，或者把别的缓存行挤出去。
///
/// 预取只是一个*提示*，某些目标平台（程序要运行的那类机器）或者硬件可能会忽略它。
///
/// 传入悬空指针（不指向可用内存的指针）或无效指针是允许的：这块内存并不会
/// 真的被解引用（顺着指针去访问数据），也不会触发任何 fault（CPU 因为非法访问内存等原因报出的错误）。
#[inline(always)]
#[unstable(feature = "hint_prefetch", issue = "146941")]
pub const fn prefetch_write_non_temporal<T>(ptr: *const T, locality: Locality) {
    // The LLVM intrinsic does not currently support specifying the locality.
    let _ = locality;
    intrinsics::prefetch_write_data::<T, 0>(ptr)
}

/// 预取包含 `ptr` 的缓存行（缓存是 CPU 旁边存放常用数据的高速小内存，缓存行是它一次存取的一小块数据），把它放进指令缓存（专门存放指令的那种缓存），供之后的读取使用。
///
/// 如果把预取放在合适的位置，并且这些指令在之后不久就被访问，就能减少缓存未命中（要用的指令不在缓存里）带来的等待，
/// 但这也可能增加带宽占用，或者把别的缓存行挤出去。
///
/// 预取只是一个*提示*，某些目标平台（程序要运行的那类机器）或者硬件可能会忽略它。
///
/// 传入悬空指针（不指向可用内存的指针）或无效指针是允许的：这块内存并不会
/// 真的被解引用（顺着指针去访问数据），也不会触发任何 fault（CPU 因为非法访问内存等原因报出的错误）。
#[inline(always)]
#[unstable(feature = "hint_prefetch", issue = "146941")]
pub const fn prefetch_read_instruction<T>(ptr: *const T, locality: Locality) {
    match locality {
        Locality::L3 => intrinsics::prefetch_read_instruction::<T, { Locality::L3.to_llvm() }>(ptr),
        Locality::L2 => intrinsics::prefetch_read_instruction::<T, { Locality::L2.to_llvm() }>(ptr),
        Locality::L1 => intrinsics::prefetch_read_instruction::<T, { Locality::L1.to_llvm() }>(ptr),
    }
}
