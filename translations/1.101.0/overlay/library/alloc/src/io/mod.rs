//! 用于核心 I/O（输入/输出）功能的 trait（规定类型需提供哪些能力的约定）、辅助工具和类型定义。
//!
//! `io` 模块里有许多常见的东西，你做输入输出时
//! 会用到它们。这个模块最核心的部分是
//! [`Read`] 和 [`Write`] 这两个 trait，它们提供了
//! 读写输入输出时最通用的接口。
//!
//! ## <a id="read-and-write"></a>Read 和 Write
//!
//! 因为它们是 trait，很多其他类型都实现了 [`Read`] 和 [`Write`]，
//! 你也可以为自己的类型实现它们。因此，
//! 在这个模块的文档各处，你会看到几种不同的 I/O 类型：
//! [`File`]、[`TcpStream`]，有时甚至还有 [`Vec<T>`]。
//! 举个例子，[`Read`] 添加了一个 [`read`][`Read::read`] 方法，我们可以在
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
//! [`Read`] 和 [`Write`] 实在太重要了，所以实现这两个 trait 的类型都有个
//! 昵称：读取器（reader）和写入器（writer）。所以有时你会看到文档写“某个读取器”，
//! 而不是“某个实现了 [`Read`] trait 的类型”。这样省事多了！
//!
//! ## <a id="seek-and-bufread"></a>Seek 和 BufRead
//!
//! 除此之外，还提供了两个重要的 trait：[`Seek`]
//! 和 [`BufRead`]。这两个 trait 都建立在读取器之上，用来控制
//! 读取怎样进行。[`Seek`] 让你控制下一个字节
//! 从哪里来：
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
//! [`BufRead`] 用一个内部缓冲区（临时存放数据的内存）提供了好几种别的读取方式。不过
//! 要展示它的本领，我们需要先笼统地谈谈缓冲区。请继续往下读！
//!
//! ## <a id="bufreader-and-bufwriter"></a>BufReader 和 BufWriter
//!
//! 基于字节的接口用起来很笨拙，效率也可能不高，因为我们得几乎不停地
//! 调用操作系统。为了解决这个问题，
//! `std::io` 自带了两个结构体，[`BufReader`] 和 [`BufWriter`]，它们包装
//! 读取器和写入器。这层包装用了一个缓冲区，既减少了
//! 调用的次数，又提供了更好用的方法，让你正好拿到自己想要的数据。
//!
//! 举个例子，[`BufReader`] 配合 [`BufRead`] trait，能给任何读取器
//! 添加一些额外的方法：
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
//! [`BufWriter`] 没有添加任何新的写入方式；它只是把每一次对
//! [`write`][`Write::write`] 的调用都缓冲起来：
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
//! ## <a id="iterator-types"></a>迭代器类型
//!
//! `std::io` 提供的结构体里，有很大一部分是为各种
//! 逐个遍历 I/O 数据的方式准备的。例如，[`Lines`] 用来把数据按
//! 行拆分开：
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
//! ## io::Result
//!
//! 最后（但绝不是说它不重要）要介绍的是 [`io::Result`]。这个类型用作
//! 许多 `std::io` 函数的返回类型，这些函数可能出错；你自己的函数
//! 也可以返回它。这个模块里的许多示例
//! 都用了 [`?` operator]（问号运算符）：
//!
//! ```no_run
//! use std::io;
//!
//! # #[allow(dead_code)]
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
//! `read_input()` 的返回类型 [`io::Result<()>`][`io::Result`] 是一种很
//! 常见的类型，适合那些没有“真正”返回值、但确实想在
//! 出错时返回错误的函数。在这个例子里，这个函数唯一的目的就是
//! 读入这一行并打印出来，所以我们用 `()`。
//!
//! [`File`]: ../../std/fs/struct.File.html
//! [`TcpStream`]: ../../std/net/struct.TcpStream.html
//! [`Vec<T>`]: crate::vec::Vec
//! [`io::Result`]: self::Result
//! [`?` operator]: ../../book/appendix-02-operators.html

mod buf_read;
mod buffered;
mod copy;
mod cursor;
mod error;
mod impls;
#[unstable(feature = "alloc_io", issue = "154046")]
pub mod prelude;
mod read;
mod util;

#[unstable(feature = "raw_os_error_ty", issue = "107792")]
pub use core::io::RawOsError;
#[unstable(feature = "io_const_error_internals", issue = "none")]
pub use core::io::SimpleMessage;
#[unstable(feature = "io_const_error", issue = "133448")]
pub use core::io::const_error;
#[unstable(feature = "core_io_borrowed_buf", issue = "117693")]
pub use core::io::{BorrowedBuf, BorrowedCursor};
#[unstable(feature = "alloc_io", issue = "154046")]
pub use core::io::{
    Chain, Cursor, Empty, Error, ErrorKind, IoSlice, IoSliceMut, Repeat, Result, Seek, SeekFrom,
    Sink, Take, Write, empty, repeat, sink,
};
#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub use core::io::{IoHandle, OsFunctions, default_write_vectored, stream_len_default};
use core::io::{
    SizeHint, WriteThroughCursor, chain, slice_write, slice_write_all, slice_write_all_vectored,
    slice_write_vectored, take,
};

use self::read::{append_to_string, default_read_buf_exact, default_read_exact};
use self::util::{bytes, lines, split, uninlined_slow_read_byte};
#[unstable(feature = "alloc_io", issue = "154046")]
pub use self::{
    buf_read::BufRead,
    buffered::{BufReader, BufWriter, IntoInnerError, LineWriter, WriterPanicked},
    copy::copy,
    read::{Read, read_to_string},
    util::{Bytes, Lines, Split},
};
#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub use self::{
    copy::{CopyState, SpecCopy},
    read::{
        DEFAULT_BUF_SIZE, default_read_buf, default_read_to_end, default_read_to_string,
        default_read_vectored,
    },
    util::SpecReadByte,
};
