//! 用于核心 I/O 功能的 trait、辅助工具和类型定义。
//!
//! `std::io` 模块包含许多你在
//! 做输入输出时要用到的。这个模块最核心的部分是
//! [`Read`] 和 [`Write`] 这两个 trait，它们提供了
//! 读写输入和输出的最通用的接口。
//!
//! ## <a id="read-and-write"></a>Read 和 Write
//!
//! 因为它们是 trait，[`Read`] 和 [`Write`] 被许多
//! 其他类型实现，你也可以为你自己的类型实现它们。因此，
//! 在这个模块的文档里你会看到几种不同的 I/O 类型：
//! [`File`]、[`TcpStream`]，有时甚至还有 [`Vec<T>`]。例如，
//! [`Read`] 添加了一个 [`read`][`Read::read`] 方法，我们可以在
//! [`File`] 上使用它：
//!
//! ```no_run
//! use std::io;
//! use std::io::prelude::*;
//! use std::fs::File;
//!
//! fn main() -> io::Result<()> {
//!     let mut f = File::open("foo.txt")?;
//!     let mut buffer = [0; 10];
//!
//!     // read up to 10 bytes
//!     let n = f.read(&mut buffer)?;
//!
//!     println!("The bytes: {:?}", &buffer[..n]);
//!     Ok(())
//! }
//! ```
//!
//! [`Read`] 和 [`Write`] 非常重要，实现这两个 trait 的人有一个
//! 昵称：读者（reader）和写者（writer）。所以你有时会看到“一个读者”，
//! 而不是“一个实现了 [`Read`] trait 的类型”。这样简单多了！
//!
//! ## <a id="seek-and-bufread"></a>Seek 和 BufRead
//!
//! 除此之外，还有两个提供的重要 trait：[`Seek`]
//! 和 [`BufRead`]。这两个都是在读者的基础上构建的，用来控制
//! 读取是如何进行的。[`Seek`] 让你可以控制下一个字节
//! 来自哪里：
//!
//! ```no_run
//! use std::io;
//! use std::io::prelude::*;
//! use std::io::SeekFrom;
//! use std::fs::File;
//!
//! fn main() -> io::Result<()> {
//!     let mut f = File::open("foo.txt")?;
//!     let mut buffer = [0; 10];
//!
//!     // skip to the last 10 bytes of the file
//!     f.seek(SeekFrom::End(-10))?;
//!
//!     // read up to 10 bytes
//!     let n = f.read(&mut buffer)?;
//!
//!     println!("The bytes: {:?}", &buffer[..n]);
//!     Ok(())
//! }
//! ```
//!
//! [`BufRead`] 使用一个内部缓冲区来提供许多其他的读取方式，但
//! 要展示它，我们需要先一般性地谈谈缓冲区。继续往下读吧！
//!
//! ## <a id="bufreader-and-bufwriter"></a>BufReader 和 BufWriter
//!
//! 基于字节的接口用起来很笨重，而且可能效率不高，因为我们需要
//! 几乎不停地调用操作系统。为了解决这个问题，
//! `std::io` 自带了两个结构体，[`BufReader`] 和 [`BufWriter`]，它们
//! 封装了读者和写者。这个封装使用了缓冲区，减少了
//! 调用的次数，并提供了更好的方法来访问你想要的内容。
//!
//! 例如，[`BufReader`] 和 [`BufRead`] trait 配合，
//! 为任何读者添加额外的方法：
//!
//! ```no_run
//! use std::io;
//! use std::io::prelude::*;
//! use std::io::BufReader;
//! use std::fs::File;
//!
//! fn main() -> io::Result<()> {
//!     let f = File::open("foo.txt")?;
//!     let mut reader = BufReader::new(f);
//!     let mut buffer = String::new();
//!
//!     // read a line into buffer
//!     reader.read_line(&mut buffer)?;
//!
//!     println!("{buffer}");
//!     Ok(())
//! }
//! ```
//!
//! [`BufWriter`] 没有添加任何新的写入方式；它只是把每一次
//! 对 [`write`][`Write::write`] 的调用都缓冲起来：
//!
//! ```no_run
//! use std::io;
//! use std::io::prelude::*;
//! use std::io::BufWriter;
//! use std::fs::File;
//!
//! fn main() -> io::Result<()> {
//!     let f = File::create("foo.txt")?;
//!     {
//!         let mut writer = BufWriter::new(f);
//!
//!         // write a byte to the buffer
//!         writer.write(&[42])?;
//!
//!     } // the buffer is flushed once writer goes out of scope
//!
//!     Ok(())
//! }
//! ```
//!
//! ## <a id="standard-input-and-output"></a>标准输入和输出
//!
//! 一个非常常见的输入来源是标准输入：
//!
//! ```no_run
//! use std::io;
//!
//! fn main() -> io::Result<()> {
//!     let mut input = String::new();
//!
//!     io::stdin().read_line(&mut input)?;
//!
//!     println!("You typed: {}", input.trim());
//!     Ok(())
//! }
//! ```
//!
//! 注意，你不能使用 [`?` operator]，如果函数并不返回
//! [`Result<T, E>`][`Result`] 的话。作为替代，你可以调用 [`.unwrap()`]
//! 或者对返回值使用 `match`，来捕获任何可能出现的错误：
//!
//! ```no_run
//! use std::io;
//!
//! let mut input = String::new();
//!
//! io::stdin().read_line(&mut input).unwrap();
//! ```
//!
//! 一个非常常见的输出目标是标准输出：
//!
//! ```no_run
//! use std::io;
//! use std::io::prelude::*;
//!
//! fn main() -> io::Result<()> {
//!     io::stdout().write(&[42])?;
//!     Ok(())
//! }
//! ```
//!
//! 当然，直接使用 [`io::stdout`] 比使用像
//! [`println!`] 这样的东西要少见。
//!
//! ## <a id="iterator-types"></a>迭代器类型
//!
//! `std::io` 提供的大量结构体是用于
//! 以各种方式迭代 I/O 的。例如，[`Lines`] 用来按
//! 行分割：
//!
//! ```no_run
//! use std::io;
//! use std::io::prelude::*;
//! use std::io::BufReader;
//! use std::fs::File;
//!
//! fn main() -> io::Result<()> {
//!     let f = File::open("foo.txt")?;
//!     let reader = BufReader::new(f);
//!
//!     for line in reader.lines() {
//!         println!("{}", line?);
//!     }
//!     Ok(())
//! }
//! ```
//!
//! ## <a id="functions-1"></a>函数
//!
//! 有许多[函数][functions-list]可以用来访问各种
//! 功能。例如，我们可以用其中三个函数
//! 把标准输入的所有内容复制到标准输出：
//!
//! ```no_run
//! use std::io;
//!
//! fn main() -> io::Result<()> {
//!     io::copy(&mut io::stdin(), &mut io::stdout())?;
//!     Ok(())
//! }
//! ```
//!
//! [functions-list]: #functions-1
//!
//! ## io::Result
//!
//! 最后同样重要的是 [`io::Result`]。这个类型被
//! 用作许多可能出错的 `std::io` 函数的返回类型，
//! 也可以从你自己的函数里返回。这个模块里的许多
//! 示例都使用了 [`?` operator]：
//!
//! ```
//! use std::io;
//!
//! fn read_input() -> io::Result<()> {
//!     let mut input = String::new();
//!
//!     io::stdin().read_line(&mut input)?;
//!
//!     println!("You typed: {}", input.trim());
//!
//!     Ok(())
//! }
//! ```
//!
//! `read_input()` 的返回类型 [`io::Result<()>`][`io::Result`] 是一个非常
//! 常见的类型，用于那些没有“真正的”返回值、但确实想要
//! 在发生错误时返回错误的函数。在这个例子中，这个函数唯一的目的
//! 是读取这一行并打印它，所以我们使用 `()`。
//!
//! ## <a id="platform-specific-behavior"></a>平台特有的行为
//!
//! 标准库里许多 I/O 函数的文档都写明了
//! 它们委托给了哪些库函数或系统调用。这样做是为了
//! 帮助应用程序了解幕后发生了什么，以及
//! 弄清楚任何可能不明确的语义。不过要注意，这只是提供信息，不是
//! 有约束力的契约。这些函数中的许多实现会随时间
//! 而变化，可能会调用更少或更多的系统调用/库函数。
//!
//! ## <a id="io-safety"></a>I/O 安全
//!
//! Rust 遵循一种 I/O 安全纪律，它可以和 Rust 的内存安全纪律相提并论。这
//! 意味着文件描述符可以被*独占拥有*。（这里的“文件描述符”旨在
//! 涵盖各种操作系统里存在的类似概念，即使它们可能
//! 使用不同的名字，例如“句柄”。）一个被独占拥有的文件描述符是指
//! 不允许任何其他代码以任何方式访问，但拥有者可以随时访问它，甚至
//! 关闭它。拥有自己文件描述符的类型通常应该在它的 `drop`
//! 函数里关闭它。像 [`File`] 这样的类型拥有自己的文件描述符。类似地，文件描述符
//! 可以被*借用*，授予对这个文件描述符执行操作的临时权利。
//! 这表明在借用期间文件描述符不会被关闭，但
//! 它*不*意味着有任何关闭这个文件描述符的权利，因为它很可能被
//! 别人拥有。
//!
//! Rust 标准库中针对特定平台的部分提供了一些反映这些
//! 概念的类型，请参阅 [`os::unix`] 和 [`os::windows`]。
//!
//! 要维护 I/O 安全，关键在于没有任何代码对它不拥有或
//! 未借用的文件描述符进行操作，也没有任何代码关闭它不拥有的文件描述符。换句话说，一个
//! 接受一个普通整数、把它当作文件描述符并对它进行操作的安全函数是*不健全的*（unsound）。
//!
//! 不维护 I/O 安全、在没有所有权证明的情况下对文件描述符进行操作，可能导致
//! 依赖文件描述符所有权的代码行为异常，甚至出现未定义行为（Undefined Behavior）：
//! 一个被关闭的文件描述符可能被重新分配，于是那个文件
//! 描述符原来的拥有者现在操作的就是错误的文件了。有些代码甚至可能依赖
//! 把自己的文件描述符完全封装起来，程序的任何其他部分都不对它进行操作。
//!
//! 注意，独占拥有一个文件描述符*不*意味着独占拥有
//! 这个文件描述符所引用的底层内核对象（在某些操作系统上也叫“打开文件描述”，
//! open file description）。文件描述符的工作方式基本上和 [`Arc`] 一样：当你收到一个拥有的
//! 文件描述符时，你无法知道是否还有其他文件描述符引用了
//! 同一个内核对象。不过，当你创建一个新的内核对象时，你知道你
//! 持有对它的唯一引用。只是要小心别把它借给任何人，因为他们可以获得一个
//! 克隆，然后你就再也无法知道引用计数是多少了！从这个意义上说，[`OwnedFd`]
//! 就像 `Arc`，而 [`BorrowedFd<'a>`] 就像 `&'a Arc`（Windows 的类型也类似）。
//! 特别是，给定一个 `BorrowedFd<'a>`，你不允许关闭这个文件描述符——
//! 就像给定一个 `&'a Arc`，你不允许减少引用计数、
//! 从而可能释放底层对象一样。对于文件描述符，标准库里没有和 `Box` 对应
//! 的类型（那会是一种保证引用计数为 `1` 的类型），
//! 不过，某个 crate 是有可能定义一个具有这种语义的类型的。
//!
//! [`File`]: crate::fs::File
//! [`TcpStream`]: crate::net::TcpStream
//! [`io::stdout`]: stdout
//! [`io::Result`]: self::Result
//! [`?` operator]: ../../book/appendix-02-operators.html
//! [`Result`]: crate::result::Result
//! [`.unwrap()`]: crate::result::Result::unwrap
//! [`os::unix`]: ../os/unix/io/index.html
//! [`os::windows`]: ../os/windows/io/index.html
//! [`OwnedFd`]: ../os/fd/struct.OwnedFd.html
//! [`BorrowedFd<'a>`]: ../os/fd/struct.BorrowedFd.html
//! [`Arc`]: crate::sync::Arc

#![stable(feature = "rust1", since = "1.0.0")]

use alloc_crate::io::OsFunctions;
#[unstable(feature = "raw_os_error_ty", issue = "107792")]
pub use alloc_crate::io::RawOsError;
#[doc(hidden)]
#[unstable(feature = "io_const_error_internals", issue = "none")]
pub use alloc_crate::io::SimpleMessage;
#[stable(feature = "bufwriter_into_parts", since = "1.56.0")]
pub use alloc_crate::io::WriterPanicked;
#[unstable(feature = "io_const_error", issue = "133448")]
pub use alloc_crate::io::const_error;
#[stable(feature = "io_read_to_string", since = "1.65.0")]
pub use alloc_crate::io::read_to_string;
#[unstable(feature = "read_buf", issue = "78485")]
pub use alloc_crate::io::{BorrowedBuf, BorrowedCursor};
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::io::{
    BufRead, BufReader, BufWriter, Bytes, Chain, Cursor, Empty, Error, ErrorKind, IntoInnerError,
    LineWriter, Lines, Read, Repeat, Result, Seek, SeekFrom, Sink, Split, Take, Write, copy, empty,
    repeat, sink,
};
#[allow(unused_imports, reason = "only used by certain platforms")]
pub(crate) use alloc_crate::io::{
    CopyState, DEFAULT_BUF_SIZE, SpecCopy, default_read_buf, default_read_vectored,
    default_write_vectored,
};
pub(crate) use alloc_crate::io::{
    IoHandle, SpecReadByte, default_read_to_end, default_read_to_string, stream_len_default,
};
#[stable(feature = "iovec", since = "1.36.0")]
pub use alloc_crate::io::{IoSlice, IoSliceMut};

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
pub use self::pipe::{PipeReader, PipeWriter, pipe};
#[stable(feature = "is_terminal", since = "1.70.0")]
pub use self::stdio::IsTerminal;
#[unstable(feature = "print_internals", issue = "none")]
#[doc(hidden)]
pub use self::stdio::{_eprint, _print};
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::stdio::{
    Stderr, StderrLock, Stdin, StdinLock, Stdout, StdoutLock, stderr, stdin, stdout,
};
pub(crate) use self::stdio::{attempt_print_to_stderr, cleanup};
#[unstable(feature = "internal_output_capture", issue = "none")]
#[doc(no_inline, hidden)]
pub use self::stdio::{set_output_capture, try_set_output_capture};

mod error;
mod pipe;
pub mod prelude;
mod stdio;
