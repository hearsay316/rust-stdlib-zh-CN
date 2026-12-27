//! 一个用于处理进程的模块。
//!
//! 大多数和进程有关的功能需要 std，但 [`crash`] 在
//! 所有目标平台上都可用。

/// 以粗暴的方式终止进程。
///
/// 这个函数永远不会返回，它会立即以一种特定于平台的“异常”方式终止当前
/// 进程。因此，
/// 当前栈上或任何其他线程的栈上的析构函数都不会
/// 被运行，Rust 的 IO 缓冲区（例如来自 `BufWriter` 的）不会被刷新，
/// C 的 stdio 缓冲区也不会被刷新。
///
/// 和 [`abort`](../../std/process/fn.abort.html) 不同，`crash` 不试图
/// 匹配 C 的 `abort()`，也不以其他方式执行“干净的”中止。相反，它会生成
/// 一些代码，以尽可能小的开销让进程崩溃，例如
/// 一条“停下来并着火”（halt and catch fire）风格的指令。通常你应该
/// 优先使用 `abort`，除非有
/// 要求绝对最小开销的需要。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 在*大多数*架构上，`crash` 会降级为一条陷阱指令；在一些
/// 架构上它只是降级为调用未改名（unmangled）的 `abort` 函数。确切的
/// 行为取决于架构和系统。
///
/// 在裸机（没有操作系统）系统上，陷阱指令通常会引发一个*硬件*
/// 异常，并且是以*同步*的方式；硬件
/// 异常和 C++ 异常没有任何关系，在语义上更接近
/// POSIX 信号。
///
/// 在有宿主的应用程序（在操作系统下运行的应用程序）上，陷阱
/// 指令*通常*会终止整个进程，退出码
/// 对应于 `SIGILL` 或等价的信号，*除非*这个信号被处理了。
/// 也可能产生其他信号，例如 `SIGABRT`、`SIGTRAP`、`SIGSEGV` 和 `SIGBUS`，
/// 这取决于具体情况。这不是一个详尽的列表。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// #![feature(abort_immediate)]
///
/// use core::process;
///
/// fn main() {
///     println!("aborting");
///
///     process::crash();
///
///     // execution never gets here
/// }
/// ```
///
/// `crash` 函数会终止进程，所以在下面的例子中析构函数不会
/// 被运行：
///
/// ```no_run
/// #![feature(abort_immediate)]
///
/// use core::process;
///
/// struct HasDrop;
///
/// impl Drop for HasDrop {
///     fn drop(&mut self) {
///         println!("This will never be printed!");
///     }
/// }
///
/// fn main() {
///     let _x = HasDrop;
///     process::crash();
///     // the destructor implemented for HasDrop will never get run
/// }
/// ```
///
#[unstable(feature = "abort_immediate", issue = "154601")]
#[rustc_const_unstable(feature = "abort_immediate", issue = "154601")]
#[cold]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[doc(alias = "halt")]
#[doc(alias = "trap")]
pub const fn crash() -> ! {
    crate::intrinsics::abort_immediate()
}

/// 触发一个调试器断点，如果可能的话暂停执行。
///
/// 这会通知环境：如果附加了调试器，就暂停执行，并把控制权交给
/// 调试器。之后，控制调试器的用户可以中止或继续执行。
///
/// 如果可能，这会产生一个指令序列，让调试器能够在断点*之后*恢复
/// 执行，而不是在断点*处*恢复；不过，确切的行为是
/// 特定于目标平台和特定于调试器的，并且没有保证。
///
/// 如果没有附加调试器，这通常会中止进程，但也可能继续
/// 执行。
// NOTE: this is meant to discuss alternatives to `arch::breakpoint`. We may or may not
// actually want to stabilize both of them.
#[unstable(feature = "breakpoint", issue = "133724")]
#[inline(always)]
pub const fn resumable_breakpoint() {
    crate::intrinsics::resumable_breakpoint();
}
