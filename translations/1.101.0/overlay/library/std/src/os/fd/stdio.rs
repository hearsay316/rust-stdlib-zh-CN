use super::BorrowedFd;

/// 当前进程的标准输入流的文件描述符。
///
/// 更高层的句柄请参阅 [`io::stdin()`][`crate::io::stdin`]，只要可能就应该优先使用它。
/// 关于为什么可能会需要这个文件描述符以及一些注意事项，请参阅 [`STDERR`]。
#[unstable(feature = "stdio_fd_consts", issue = "150836")]
pub const STDIN: BorrowedFd<'static> = unsafe { BorrowedFd::borrow_raw(0) };

/// 当前进程的标准输出流的文件描述符。
///
/// 更高层的句柄请参阅 [`io::stdout()`][`crate::io::stdout`]，只要可能就应该优先使用它。
/// 关于为什么可能会需要这个文件描述符以及一些注意事项，请参阅 [`STDERR`]。除了
/// 在那里讨论的问题之外，注意 [`Stdout`][`crate::io::Stdout`] 默认是
/// 带缓冲的，而写入这个文件描述符会绕过这个缓冲区。
#[unstable(feature = "stdio_fd_consts", issue = "150836")]
pub const STDOUT: BorrowedFd<'static> = unsafe { BorrowedFd::borrow_raw(1) };

/// 当前进程的标准错误流的文件描述符。
///
/// 更高层的句柄请参阅 [`io::stderr()`][`crate::io::stderr`]，只要可能就应该优先使用它。
/// 不过，在某些情况下，触碰 `std::io` 的句柄（或者标准库的
/// 大部分其他部分）会有死锁或其他隐蔽 bug 的风险。例如：
///
/// - 全局分配器必须小心地[避免重入][global-alloc-reentrancy]，而
///   `std::io` 的句柄在（某些）访问时可能会分配内存。
/// - 信号处理函数必须是*异步信号安全*的，这就排除了 panic、获取锁（可能
///   会死锁，如果信号处理函数打断了一个正持有那把锁的线程）、分配内存，或者
///   任何其他没有被明确声明为异步信号安全的东西。
/// - `CommandExt::pre_exec` 回调可以安全地 panic（有一些限制），但在其他方面必须
///   遵守和信号处理函数类似的限制。特别是，当这些回调
///   运行时，标准 I/O 的文件描述符已经被替换了，但是保护
///   `std::io` 的句柄可能会被永久锁住，如果 `fork()` 时另一个线程正持有那把锁。
///
/// 在这些以及类似的情况下，可能会需要直接访问文件描述符。不过，在
/// 大多数情况下，更好的做法是使用 `std::io` 的句柄，并通过 `AsFd`
/// 实现来访问文件描述符，因为这样就能和标准库的加锁和
/// 缓冲配合。
///
/// # <a id="io-safety"></a>I/O 安全
///
/// 这是一个 `BorrowedFd<'static>`，因为标准输入/输出/错误流是
/// 共享的资源，在进程的整个生命周期内都必须保持可用。这只在
/// 链接 `std` 时才成立，对于[在 `main()` 之前运行的代码][before-after-main]或
/// `no_std` 环境则不一定成立。关闭这些文件描述符是[不健全的][io-safety]。
/// 在 Unix 上，可以通过 `StdioExt` 扩展
/// trait 得到修改这些文件描述符的安全写法。
///
/// [before-after-main]: ../../../std/index.html#use-before-and-after-main
/// [io-safety]: ../../../std/io/index.html#io-safety
/// [global-alloc-reentrancy]: ../../../std/alloc/trait.GlobalAlloc.html#re-entrance
#[unstable(feature = "stdio_fd_consts", issue = "150836")]
pub const STDERR: BorrowedFd<'static> = unsafe { BorrowedFd::borrow_raw(2) };
