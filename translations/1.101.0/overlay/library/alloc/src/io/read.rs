use core::mem::{DropGuard, MaybeUninit};

use crate::io::{
    BorrowedBuf, BorrowedCursor, Bytes, Chain, Error, IoSliceMut, Result, Take, bytes, chain, take,
};
use crate::string::String;
use crate::vec::Vec;

/// `Read` trait（规定类型需提供哪些能力的约定）让你能从某个数据源读取字节。
///
/// 实现了 `Read` trait 的类型被称为“读取器”（reader）。
///
/// 读取器由一个必须实现的方法 [`read()`] 定义。每次调用 [`read()`]
/// 都会尝试从这个数据源取一些字节，放进提供的缓冲区（临时存放数据的内存）。
/// 许多其他方法都是基于 [`read()`] 实现的，这让实现者
/// 拥有多种读取字节的方式，而他们只需要实现
/// 一个方法。
///
/// 读取器的设计初衷是彼此可以组合使用。许多实现者
/// 分布在 [`std::io`] 各处，它们接收和提供的都是实现了 `Read`
/// trait 的类型。
///
/// 请注意，每次调用 [`read()`] 都可能涉及一次系统调用（请操作系统帮忙做事），
/// 所以，使用实现了 [`BufRead`] 的类型（比如
/// `BufReader`）效率会更高。
///
/// [`BufRead`]: crate::io::BufRead
///
/// 对读取器的多次调用使用的是同一个游标（记录当前读到哪里的位置标记），所以举例来说，
/// 对一个 `File` 调用两次 `read_to_end`，文件内容只会
/// 被返回一次。这种情况下，建议先调用 `rewind()`。
///
/// # <a id="examples"></a>示例
///
/// `File` 实现了 `Read`：
///
/// ```no_run
/// use std::io;
/// use std::io::prelude::*;
/// use std::fs::File;
///
/// fn main() -> io::Result<()> {
///     let mut f = File::open("foo.txt")?;
///     let mut buffer = [0; 10];
///
///     // read up to 10 bytes
///     f.read(&mut buffer)?;
///
///     let mut buffer = Vec::new();
///     // read the whole file
///     f.read_to_end(&mut buffer)?;
///
///     // read into a String, so that you don't need to do the conversion.
///     let mut buffer = String::new();
///     f.read_to_string(&mut buffer)?;
///
///     // and more! See the other methods for more details.
///     Ok(())
/// }
/// ```
///
/// 从 [`&str`] 读取，因为 [`&[u8]`][prim@slice] 实现了 `Read`：
///
/// ```no_run
/// # use std::io;
/// use std::io::prelude::*;
///
/// fn main() -> io::Result<()> {
///     let mut b = "This string will be read".as_bytes();
///     let mut buffer = [0; 10];
///
///     // read up to 10 bytes
///     b.read(&mut buffer)?;
///
///     // etc... it works exactly as a File does!
///     Ok(())
/// }
/// ```
///
/// [`read()`]: Read::read
/// [`&str`]: prim@str
/// [`std::io`]: crate::io
#[stable(feature = "rust1", since = "1.0.0")]
#[doc(notable_trait(color = "transparent"))]
#[cfg_attr(not(test), rustc_diagnostic_item = "IoRead")]
#[rustc_must_implement_one_of(read_buf, read)] // Keep this order, it's important for rust-analyzer (the preferred-to-implement method should come first).
pub trait Read {
    /// 从这个数据源取一些字节，放进指定的缓冲区（临时存放数据的内存），并返回
    /// 读取了多少字节。
    ///
    /// 这个函数并不保证它是否会阻塞（停下来一直等到有结果）来
    /// 等待数据；但如果某个对象需要为了读取而阻塞却做不到，
    /// 它通常会通过返回 [`Err`] 来表明这一点。
    ///
    /// 如果这个方法的返回值是 [`Ok(n)`]，那么各实现必须
    /// 保证 `0 <= n <= buf.len()`。`n` 不为零表示，
    /// 缓冲区 `buf` 里已经填入了 `n` 个字节的数据，这些数据来自这个
    /// 数据源。如果 `n` 是 `0`，那么它可能表示以下两种情况之一：
    ///
    /// 1. 这个读取器已经到了“文件末尾”，很可能无法再
    ///    产生字节了。注意，这并不表示该
    ///    读取器 *永远* 不能再产生字节。举个例子，
    ///    在 Linux 上，对 `TcpStream` 来说，这个方法会调用 `recv` 系统调用，
    ///    返回零表示连接已被正常关闭。然而，对
    ///    `File` 来说，有可能已经到了文件末尾，于是得到的结果是零，
    ///    但如果之后又往文件里追加了数据，之后再调用 `read` 仍会返回
    ///    更多数据。
    /// 2. 指定的缓冲区长度是 0 个字节。
    ///
    /// 如果返回值 `n` 小于缓冲区的大小，这并不算错误，
    /// 即使读取器还没有到达流的末尾。
    /// 出现这种情况，可能是因为此刻实际能读到的字节更少
    /// （比如已经快到文件末尾），也可能是因为 read() 被信号（操作系统发给程序的通知）打断了。
    ///
    /// 由于实现这个 trait 是安全操作，不安全代码里的调用者不能为了
    /// 保证安全而依赖 `n <= buf.len()`。
    /// 用 `unsafe` 函数访问读到的字节时，要格外小心。
    /// 调用者必须确保：即便出现
    /// `n > buf.len()` 的情况，也不可能发生未经检查的越界访问。
    ///
    /// 这个方法的 *实现* 不能对 `buf` 里原有的内容做任何假设，即使是在
    /// 调用这个函数时也是如此。建议各实现只往 `buf` 里写入数据，
    /// 而不要读取它原有的内容。
    ///
    /// 不过，反过来，不安全代码中这个方法的 *调用者* 不能以为
    /// 实现会怎样使用 `buf` 这件事有任何保证。这个 trait 可以安全地实现，
    /// 所以那段本应往缓冲区里写数据的代码，也有可能从缓冲区里读数据。
    /// 你有责任确保 `buf` 在调用
    /// `read` 之前已经初始化。用未初始化（还不能当作有效值来读）的 `buf` 来调用 `read`（比如
    /// 用的是通过 [`MaybeUninit<T>`] 得到的那种）并不安全，可能导致未定义行为（Rust 不规定会发生什么）。
    ///
    /// [`MaybeUninit<T>`]: core::mem::MaybeUninit
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果这个函数遇到任何形式的 I/O 错误或其他错误，就会返回
    /// 一个代表错误的值。如果返回了错误，则必须
    /// 保证没有读取任何字节。
    ///
    /// [`ErrorKind::Interrupted`]（操作被打断的错误）并不是致命错误；如果没有
    /// 其他事可做，就应该重试这次读取操作。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `File` 实现了 `Read`：
    ///
    /// [`Ok(n)`]: Ok
    /// [`ErrorKind::Interrupted`]: crate::io::ErrorKind::Interrupted
    ///
    /// ```no_run
    /// use std::io;
    /// use std::io::prelude::*;
    /// use std::fs::File;
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut f = File::open("foo.txt")?;
    ///     let mut buffer = [0; 10];
    ///
    ///     // read up to 10 bytes
    ///     let n = f.read(&mut buffer[..])?;
    ///
    ///     println!("The bytes: {:?}", &buffer[..n]);
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        let mut buf = BorrowedBuf::from(buf);
        self.read_buf(buf.unfilled()).map(|()| buf.len())
    }

    /// 和 `read` 类似，只不过它是把数据读进一个由多个缓冲区组成的切片里。
    ///
    /// 数据会按顺序复制过去，依次填满每个缓冲区，最后写入的那个
    /// 缓冲区可能只被填满一部分。这个方法必须
    /// 表现得和调用一次 `read` 完全一样，只不过用的是拼接起来的
    /// 一组缓冲区。
    ///
    /// 默认实现调用 `read` 时，传入的是所提供的第一个
    /// 非空缓冲区；如果不存在这样的缓冲区，就传入一个空的。
    #[stable(feature = "iovec", since = "1.36.0")]
    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> Result<usize> {
        default_read_vectored(|b| self.read(b), bufs)
    }

    /// 判断这个 `Read`er（读取器）是否有高效的 `read_vectored`
    /// 实现。
    ///
    /// 如果某个 `Read`er（读取器）没有覆盖默认的 `read_vectored`
    /// 实现，使用它的代码可能希望完全避开这个方法，
    /// 而为了获得更高的性能，把写入合并到单个缓冲区里。
    ///
    /// 默认实现返回 `false`。
    #[unstable(feature = "can_vector", issue = "69941")]
    fn is_read_vectored(&self) -> bool {
        false
    }

    /// 读取这个数据源中直到 EOF（数据末尾）为止的所有字节，把它们放进 `buf`。
    ///
    /// 从这个数据源读到的所有字节都会追加到指定的缓冲区
    /// `buf` 里。这个函数会不断调用 [`read()`]，把更多数据追加到
    /// `buf`，直到 [`read()`] 返回 [`Ok(0)`]，或者返回一个
    /// [`ErrorKind::Interrupted`] 以外类型的错误为止。
    ///
    /// 如果成功，这个函数会返回读取的总字节数。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果这个函数遇到属于
    /// [`ErrorKind::Interrupted`] 类型的错误，就会忽略这个错误，继续
    /// 执行这次操作。
    ///
    /// 如果遇到任何其他读取错误，这个函数会立即
    /// 返回。已经读到的所有字节都会被追加到
    /// `buf`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `File` 实现了 `Read`：
    ///
    /// [`Ok(0)`]: Ok
    /// [`ErrorKind::Interrupted`]: crate::io::ErrorKind::Interrupted
    /// [`read()`]: Read::read
    ///
    /// ```no_run
    /// use std::io;
    /// use std::io::prelude::*;
    /// use std::fs::File;
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut f = File::open("foo.txt")?;
    ///     let mut buffer = Vec::new();
    ///
    ///     // read the whole file
    ///     f.read_to_end(&mut buffer)?;
    ///     Ok(())
    /// }
    /// ```
    ///
    /// （另见便捷函数 `std::fs::read`，它用来读取
    /// 文件。）
    ///
    /// ## <a id="implementing-read_to_end"></a>实现 `read_to_end`
    ///
    /// 实现 `io::Read` trait 时，建议
    /// 用 [`Vec::try_reserve`] 来分配内存。不过，并不保证
    /// 所有实现都会这样做，而且 `read_to_end` 未必能妥善处理内存不足
    /// （out-of-memory）的情况。
    ///
    /// ```no_run
    /// # #![expect(dead_code)]
    /// # use std::io::{self, BufRead};
    /// # struct Example { example_datasource: io::Empty } impl Example {
    /// # fn get_some_data_for_the_example(&self) -> &'static [u8] { &[] }
    /// fn read_to_end(&mut self, dest_vec: &mut Vec<u8>) -> io::Result<usize> {
    ///     let initial_vec_len = dest_vec.len();
    ///     loop {
    ///         let src_buf = self.example_datasource.fill_buf()?;
    ///         if src_buf.is_empty() {
    ///             break;
    ///         }
    ///         dest_vec.try_reserve(src_buf.len())?;
    ///         dest_vec.extend_from_slice(src_buf);
    ///
    ///         // Any irreversible side effects should happen after `try_reserve` succeeds,
    ///         // to avoid losing data on allocation error.
    ///         let read = src_buf.len();
    ///         self.example_datasource.consume(read);
    ///     }
    ///     Ok(dest_vec.len() - initial_vec_len)
    /// }
    /// # }
    /// ```
    ///
    /// # <a id="usage-notes"></a>用法说明
    ///
    /// `read_to_end` 会尝试一直读取数据源，直到 EOF（数据末尾），但许多数据源是连续的流，
    /// 它们不会发出 EOF。在这些情况下，`read_to_end` 会无限期地阻塞（一直等下去）。标准输入
    /// 就是这样一个流：如果通过管道接入，它可能是有限的，但通常是不间断的。例如，
    /// `cat file | my-rust-program` 会正确地结束，因为 cat 关闭时会送来 `EOF`。
    /// 读取用户输入，或者运行一直不关闭的程序，则永远不会有
    /// `EOF` 来结束这个流（例如 `yes | my-rust-program`）。
    ///
    /// 在 `BufReader` 上使用 `.lines()`，或者使用 [`read`]，都可以提供更好的解决方案
    ///
    /// [`read`]: Read::read
    /// [`Vec::try_reserve`]: crate::vec::Vec::try_reserve
    #[stable(feature = "rust1", since = "1.0.0")]
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> Result<usize> {
        default_read_to_end(self, buf, None)
    }

    /// 读取这个数据源中直到 EOF（数据末尾）为止的所有字节，并追加到 `buf`。
    ///
    /// 如果成功，这个函数会返回读取的字节数，
    /// 这些字节已被追加到 `buf`。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果这个流里的数据 *不是* 有效的 UTF-8，就会返回
    /// 一个错误，而 `buf` 保持不变。
    ///
    /// 其他关于错误的规则，请看 [`read_to_end`]。
    ///
    /// [`read_to_end`]: Read::read_to_end
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `File` 实现了 `Read`：
    ///
    /// ```no_run
    /// use std::io;
    /// use std::io::prelude::*;
    /// use std::fs::File;
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut f = File::open("foo.txt")?;
    ///     let mut buffer = String::new();
    ///
    ///     f.read_to_string(&mut buffer)?;
    ///     Ok(())
    /// }
    /// ```
    ///
    /// （另见便捷函数 `std::fs::read_to_string`，它用来
    /// 读取文件。）
    ///
    /// # <a id="usage-notes"></a>用法说明
    ///
    /// `read_to_string` 会尝试一直读取数据源，直到 EOF（数据末尾），但许多数据源是连续的流，
    /// 它们不会发出 EOF。在这些情况下，`read_to_string` 会无限期地阻塞（一直等下去）。标准输入
    /// 就是这样一个流：如果通过管道接入，它可能是有限的，但通常是不间断的。例如，
    /// `cat file | my-rust-program` 会正确地结束，因为 cat 关闭时会送来 `EOF`。
    /// 读取用户输入，或者运行一直不关闭的程序，则永远不会有
    /// `EOF` 来结束这个流（例如 `yes | my-rust-program`）。
    ///
    /// 在 `BufReader` 上使用 `.lines()`，或者使用 [`read`]，都可以提供更好的解决方案
    ///
    /// [`read`]: Read::read
    #[stable(feature = "rust1", since = "1.0.0")]
    fn read_to_string(&mut self, buf: &mut String) -> Result<usize> {
        default_read_to_string(self, buf, None)
    }

    /// 读取恰好能填满 `buf` 的字节数。
    ///
    /// 这个函数会读取足够多的字节，把
    /// 指定的缓冲区 `buf` 完全填满。
    ///
    /// 这个方法的 *实现* 不能对 `buf` 里原有的内容做任何假设，即使是在
    /// 调用这个函数时也是如此。建议各实现只往 `buf` 里写入数据，
    /// 而不要读取它原有的内容。关于这个话题，[`read`] 的文档里有更
    /// 详细的解释。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果这个函数遇到属于
    /// [`ErrorKind::Interrupted`] 类型的错误，就会忽略这个错误，继续
    /// 执行这次操作。
    ///
    /// 如果这个函数在完全填满缓冲区之前就遇到了“文件末尾”，
    /// 它就会返回一个 [`ErrorKind::UnexpectedEof`] 类型的错误。
    /// 在这种情况下，`buf` 里会是什么内容是不确定的。
    ///
    /// 如果遇到任何其他读取错误，这个函数会立即
    /// 返回。在这种情况下，`buf` 里会是什么内容是不确定的。
    ///
    /// 如果这个函数返回了错误，那么它已经读了多少字节是不确定的，
    /// 但它读取的字节数绝不会超过
    /// 完全填满缓冲区所需的数量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `File` 实现了 `Read`：
    ///
    /// [`ErrorKind::Interrupted`]: crate::io::ErrorKind::Interrupted
    /// [`ErrorKind::UnexpectedEof`]: crate::io::ErrorKind::UnexpectedEof
    /// [`read`]: Read::read
    ///
    /// ```no_run
    /// use std::io;
    /// use std::io::prelude::*;
    /// use std::fs::File;
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut f = File::open("foo.txt")?;
    ///     let mut buffer = [0; 10];
    ///
    ///     // read exactly 10 bytes
    ///     f.read_exact(&mut buffer)?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "read_exact", since = "1.6.0")]
    fn read_exact(&mut self, buf: &mut [u8]) -> Result<()> {
        default_read_exact(self, buf)
    }

    /// 从这个数据源取一些字节，放进指定的缓冲区。
    ///
    /// 这个方法等同于 [`read`](Read::read)，区别在于它收到的是一个 [`BorrowedCursor`] 而不是 `[u8]`，这样就能
    /// 配合未初始化的缓冲区使用。新数据会被追加到 `buf` 原有内容的后面。
    ///
    /// 默认实现会转交给 `read` 来做。
    ///
    /// 这个方法可以同时返回数据和错误，但不建议这样做。
    #[unstable(feature = "read_buf", issue = "78485")]
    fn read_buf(&mut self, buf: BorrowedCursor<'_, u8>) -> Result<()> {
        default_read_buf(|b| self.read(b), buf)
    }

    /// 读取恰好能填满 `cursor` 的字节数。
    ///
    /// 这个方法类似于 [`read_exact`](Read::read_exact)，区别
    /// 在于它收到的是一个 [`BorrowedCursor`] 而不是 `[u8]`，这样就能
    /// 配合未初始化的缓冲区使用。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果这个函数遇到 [`ErrorKind::Interrupted`] 类型的错误，
    /// 就会忽略这个错误，并继续执行这次操作。
    ///
    /// 如果这个函数在完全填满缓冲区之前就遇到了“文件末尾”，
    /// 它就会返回一个 [`ErrorKind::UnexpectedEof`] 类型的错误。
    ///
    /// 如果遇到任何其他读取错误，这个函数会立即
    /// 返回。
    ///
    /// 如果这个函数返回了错误，读到的所有字节都会被追加到 `cursor`。
    ///
    /// [`ErrorKind::Interrupted`]: crate::io::ErrorKind::Interrupted
    /// [`ErrorKind::UnexpectedEof`]: crate::io::ErrorKind::UnexpectedEof
    #[unstable(feature = "read_buf", issue = "78485")]
    #[doc(alias("read_exact_buf"))]
    fn read_buf_exact(&mut self, cursor: BorrowedCursor<'_, u8>) -> Result<()> {
        default_read_buf_exact(self, cursor)
    }

    /// 为这个 `Read` 实例创建一个“按引用”（by reference）使用的适配器（adapter，套在别的类型外面、改变其行为的类型）。
    ///
    /// 返回的适配器同样实现了 `Read`，它只是借用（暂时使用，不拿走所有权）当前的
    /// 读取器（reader，提供数据的一方）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `File` 实现了 `Read`：
    ///
    /// ```no_run
    /// use std::io;
    /// use std::io::Read;
    /// use std::fs::File;
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut f = File::open("foo.txt")?;
    ///     let mut buffer = Vec::new();
    ///     let mut other_buffer = Vec::new();
    ///
    ///     {
    ///         let reference = f.by_ref();
    ///
    ///         // read at most 5 bytes
    ///         reference.take(5).read_to_end(&mut buffer)?;
    ///
    ///     } // drop our &mut reference so we can use f again
    ///
    ///     // original file still usable, read the rest
    ///     f.read_to_end(&mut other_buffer)?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn by_ref(&mut self) -> &mut Self
    where
        Self: Sized,
    {
        self
    }

    /// 把这个 `Read` 实例转换成一个 [`Iterator`]（迭代器，逐个提供元素的工具），用来逐个访问它里面的字节。
    ///
    /// 返回的类型实现了 [`Iterator`]，它的 [`Item`] 是
    /// <code>[Result]<[u8], [io::Error]></code>。
    /// 成功读到一个字节时，给出的项是 [`Ok`]，否则是 [`Err`]。
    /// 遇到 EOF（数据末尾，表示没有更多数据了）时，这个迭代器会返回 [`None`]。
    ///
    /// 默认实现每读一个字节都要调用一次 `read`，
    /// 对于不在内存里的数据来说，这可能非常低效，
    /// 比如 `File`。这种情况下，可以考虑改用 `BufReader`（带缓冲的读取器）。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 当调用返回的迭代器的 [`Iterator::next`] 时，
    /// 如果遇到的错误属于 [`ErrorKind::Interrupted`] 这一类，
    /// 那么这个错误会被忽略，它会再试着读一次这个字节。
    ///
    /// [`ErrorKind::Interrupted`]: crate::io::ErrorKind::Interrupted
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `File` 实现了 `Read`：
    ///
    /// [`Item`]: Iterator::Item
    /// [Result]: core::result::Result "Result"
    /// [io::Error]: crate::io::Error "io::Error"
    ///
    /// ```no_run
    /// use std::io;
    /// use std::io::prelude::*;
    /// use std::io::BufReader;
    /// use std::fs::File;
    ///
    /// fn main() -> io::Result<()> {
    ///     let f = BufReader::new(File::open("foo.txt")?);
    ///
    ///     for byte in f.bytes() {
    ///         println!("{}", byte?);
    ///     }
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn bytes(self) -> Bytes<Self>
    where
        Self: Sized,
    {
        bytes(self)
    }

    /// 创建一个适配器（adapter，套在别的类型外面、改变其行为的类型），把当前这个流和另一个流串接起来。
    ///
    /// 返回的 `Read` 实例会先读出这个对象里的全部字节，
    /// 直到遇到 EOF（数据末尾，表示没有更多数据了）。此后，它的输出就等同于
    /// `next` 的输出。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `File` 实现了 `Read`：
    ///
    /// ```no_run
    /// use std::io;
    /// use std::io::prelude::*;
    /// use std::fs::File;
    ///
    /// fn main() -> io::Result<()> {
    ///     let f1 = File::open("foo.txt")?;
    ///     let f2 = File::open("bar.txt")?;
    ///
    ///     let mut handle = f1.chain(f2);
    ///     let mut buffer = String::new();
    ///
    ///     // read the value into a String. We could use any Read method here,
    ///     // this is just one example.
    ///     handle.read_to_string(&mut buffer)?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn chain<R: Read>(self, next: R) -> Chain<Self, R>
    where
        Self: Sized,
    {
        chain(self, next)
    }

    /// 创建一个适配器（adapter，套在别的类型外面、改变其行为的类型），它最多从中读取 `limit` 个字节。
    ///
    /// 这个函数返回一个新的 `Read` 实例，它最多读取
    /// `limit` 个字节，读够之后，它就一直返回 EOF（数据末尾），也就是 [`Ok(0)`]。任何
    /// 读取错误都不会计入已读取的字节数，之后的
    /// 再调用 [`read()`] 也可能成功。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// `File` 实现了 `Read`：
    ///
    /// [`Ok(0)`]: Ok
    /// [`read()`]: Read::read
    ///
    /// ```no_run
    /// use std::io;
    /// use std::io::prelude::*;
    /// use std::fs::File;
    ///
    /// fn main() -> io::Result<()> {
    ///     let f = File::open("foo.txt")?;
    ///     let mut buffer = [0; 5];
    ///
    ///     // read at most five bytes
    ///     let mut handle = f.take(5);
    ///
    ///     handle.read(&mut buffer)?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn take(self, limit: u64) -> Take<Self>
    where
        Self: Sized,
    {
        take(self, limit)
    }

    /// 从这个数据源读取数据，并返回一个固定长度的字节数组。
    ///
    /// 这个函数用到的数组，大小由一个编译时就知道的常量泛型（const generic，把常量当作参数用）大小决定。你
    /// 可以用 turbofish 写法（像 `reader.read_array::<8>()` 这样直接写出类型参数）来指定大小，也可以让类型推断
    /// （type inference，由编译器自动判断类型）根据返回值的用法来决定需要多少个字节。举个例子，
    /// 这个函数配合 [`u64::from_le_bytes`] 这类函数很好用，可以把一个字节数组
    /// 变成同样大小的整数。
    ///
    /// 和 `read_exact` 一样，如果这个函数在读满想要的字节数之前就遇到了“文件末尾”（end of file），
    /// 它就会返回一个 [`ErrorKind::UnexpectedEof`] 类型的错误。
    ///
    /// [`ErrorKind::UnexpectedEof`]: crate::io::ErrorKind::UnexpectedEof
    ///
    /// ```
    /// #![feature(read_array)]
    /// use std::io::Cursor;
    /// use std::io::prelude::*;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut buf = Cursor::new([1, 2, 3, 4, 5, 6, 7, 8, 9, 8, 7, 6, 5, 4, 3, 2]);
    ///     let x = u64::from_le_bytes(buf.read_array()?);
    ///     let y = u32::from_be_bytes(buf.read_array()?);
    ///     let z = u16::from_be_bytes(buf.read_array()?);
    ///     assert_eq!(x, 0x807060504030201);
    ///     assert_eq!(y, 0x9080706);
    ///     assert_eq!(z, 0x504);
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "read_array", issue = "148848")]
    fn read_array<const N: usize>(&mut self) -> Result<[u8; N]>
    where
        Self: Sized,
    {
        let mut buf = [MaybeUninit::uninit(); N];
        let mut borrowed_buf = BorrowedBuf::from(buf.as_mut_slice());
        self.read_buf_exact(borrowed_buf.unfilled())?;
        // Guard against incorrect `read_buf_exact` implementations.
        assert_eq!(borrowed_buf.len(), N);
        // SAFETY: Buffer was initialised above.
        Ok(unsafe { MaybeUninit::array_assume_init(buf) })
    }

    /// 按小端字节序（little-endian，低位字节在前）读取并返回一个类型（例如整数）。
    ///
    /// 你可以用 turbofish 写法（像 `reader.read_le::<u64>()` 这样直接写出类型参数）来指定类型，也可以让类型推断
    /// （type inference，由编译器自动判断类型）根据返回值的用法来决定类型。
    ///
    /// 和 `read_exact` 一样，如果这个函数在读满想要的字节数之前就遇到了“文件末尾”（end of file），
    /// 它就会返回一个 [`ErrorKind::UnexpectedEof`] 类型的错误。
    ///
    /// [`ErrorKind::UnexpectedEof`]: crate::io::ErrorKind::UnexpectedEof
    ///
    /// ```
    /// #![feature(read_le)]
    /// use std::io::Cursor;
    /// use std::io::prelude::*;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut buf = Cursor::new([1, 2, 3, 4, 5, 6, 7, 8, 9, 8, 7, 6, 5, 4, 3, 2]);
    ///     let x: u64 = buf.read_le()?;
    ///     let y: u32 = buf.read_le()?;
    ///     let z = buf.read_le::<u16>()?;
    ///     assert_eq!(x, 0x807060504030201);
    ///     assert_eq!(y, 0x6070809);
    ///     assert_eq!(z, 0x405);
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "read_le", issue = "156984")]
    #[inline]
    fn read_le<T: FromEndianBytes>(&mut self) -> Result<T>
    where
        Self: Sized,
    {
        T::read_le_from(self)
    }

    /// 按大端字节序（big-endian，高位字节在前）读取并返回一个类型（例如整数）。
    ///
    /// 你可以用 turbofish 写法（像 `reader.read_be::<u64>()` 这样直接写出类型参数）来指定类型，也可以让类型推断
    /// （type inference，由编译器自动判断类型）根据返回值的用法来决定类型。
    ///
    /// 和 `read_exact` 一样，如果这个函数在读满想要的字节数之前就遇到了“文件末尾”（end of file），
    /// 它就会返回一个 [`ErrorKind::UnexpectedEof`] 类型的错误。
    ///
    /// [`ErrorKind::UnexpectedEof`]: crate::io::ErrorKind::UnexpectedEof
    ///
    /// ```
    /// #![feature(read_le)]
    /// use std::io::Cursor;
    /// use std::io::prelude::*;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut buf = Cursor::new([1, 2, 3, 4, 5, 6, 7, 8, 9, 8, 7, 6, 5, 4, 3, 2]);
    ///     let x: u64 = buf.read_be()?;
    ///     let y: u32 = buf.read_be()?;
    ///     let z = buf.read_be::<u16>()?;
    ///     assert_eq!(x, 0x102030405060708);
    ///     assert_eq!(y, 0x9080706);
    ///     assert_eq!(z, 0x504);
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "read_le", issue = "156984")]
    #[inline]
    fn read_be<T: FromEndianBytes>(&mut self) -> Result<T>
    where
        Self: Sized,
    {
        T::read_be_from(self)
    }
}

/// 从[读取器][Read]（reader，提供数据的一方）读出全部字节，放进一个新的 [`String`] 里。
///
/// 这是 [`Read::read_to_string`] 的便捷函数。使用这个
/// 函数可以省去先创建一个变量的步骤，而且类型上更
/// 安全（type safety，由编译器保证类型不会被用错），因为只有没出错时你才能取出缓冲区。（如果你
/// 使用 [`Read::read_to_string`]，就必须记得检查读取
/// 是否成功，否则你的缓冲区可能是空的，或者只填了一部分。）
///
/// # <a id="performance"></a>性能
///
/// 这个函数更容易用、类型也更安全，但代价是
/// 你对性能的控制会更少。比如说，你不能
/// 像 [`String::with_capacity`] 加
/// [`Read::read_to_string`] 那样预先分配内存。另外，如果读取时出了错，
/// 你也不能重复使用这个缓冲区。
///
/// 在很多情况下，这个函数的性能已经够用，用一点性能换取易用性
/// 和类型安全是值得的。不过，有些情况下你
/// 需要更好地控制性能，那种情况下你一定要直接
/// 使用 [`Read::read_to_string`]。
///
/// 注意，在某些特殊情况下（比如读取文件时），这个函数会
/// 根据要读取的输入的大小来预先分配内存。在这些
/// 情况下，性能应该和你使用
/// [`Read::read_to_string`] 并手动预先分配缓冲区一样好。
///
/// # <a id="errors"></a>错误
///
/// 这个函数会强制你处理错误，因为输出（也就是 `String`）
/// 被包在 [`Result`] 里。可能出现的错误请看 [`Read::read_to_string`]。
/// 只要出了错，你得到的就是 [`Err`]，所以
/// 不用担心缓冲区是空的或者只填了一部分。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// # use std::io;
/// fn main() -> io::Result<()> {
///     let stdin = io::read_to_string(io::stdin())?;
///     println!("Stdin was:");
///     println!("{stdin}");
///     Ok(())
/// }
/// ```
///
/// # <a id="usage-notes"></a>用法说明
///
/// `read_to_string` 会试着一直读取数据源，直到 EOF（数据末尾，表示没有更多数据了），但很多数据源是持续不断的数据流，
/// 它们不会发出 EOF。在这些情况下，`read_to_string` 会无限期地阻塞（一直卡在那里等数据，不再往下执行）。标准输入
/// 就是这样一种流：如果是通过管道（pipe，把一个程序的输出直接送给另一个程序）接进来的，它可能是有限的，但通常它是连续不断的。例如，
/// `cat file | my-rust-program` 会在 cat 关闭时正确地以 `EOF` 结束。
/// 而读取用户输入，或者运行那些一直开着、不会退出的程序，数据流就永远不会以
/// `EOF` 结束（例如 `yes | my-rust-program`）。
///
/// 配合 `BufReader` 使用 `.lines()`，或者使用 [`read`]，可能是更好的解决办法
///
/// [`read`]: Read::read
///
#[stable(feature = "io_read_to_string", since = "1.65.0")]
pub fn read_to_string<R: Read>(mut reader: R) -> Result<String> {
    let mut buf = String::new();
    reader.read_to_string(&mut buf)?;
    Ok(buf)
}

/// 裸机平台（bare metal，没有操作系统的硬件环境）通常只有非常少的 RAM（内存），
/// 大约在几百 KB 的量级。
#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub const DEFAULT_BUF_SIZE: usize = cfg_select! {
    target_os = "espidf" => 512,
    _ => 8 * 1024,
};

/// 标准库里有好几个 `read_to_string` 和 `read_line` 方法会
/// 往一个 `String` 缓冲区里追加数据，但做这件事时我们必须相当小心。
/// 实现会直接调用 `.as_mut_vec()`，然后
/// 把活儿交给一个按字节读取的方法，不过我们必须保证，
/// 返回时绝不会让 `buf` 处于这样的状态：在它的有效范围内
/// 包含了无效的 UTF-8。
///
/// 为了做到这一点，我们用一个 RAII 守卫（guard，一个在离开作用域被丢弃时会自动执行清理的对象；用它来防止 panic，也就是程序崩溃退出时漏掉清理），它会在
/// 被丢弃（drop）时更新字符串的长度。这个守卫一开始会
/// 把字符串截短到原来的长度，只有在我们验证过
/// 新内容是有效的 UTF-8 之后，才允许它把长度设得更长。
///
/// 这个函数里的不安全之处有两个：
///
/// 1. 我们直接查看 `buf` 的原始字节，所以要自己承担 UTF-8
///    检查这项责任。
/// 2. 我们把一个原始缓冲区传给函数 `f`，并且预期
///    这个函数只会往缓冲区里*追加*字节。如果已有的字节被覆盖，变成了非 UTF-8
///    数据，就会出现未定义行为（undefined behavior，编译器对结果不做任何保证）。
pub(super) unsafe fn append_to_string<F>(buf: &mut String, f: F) -> Result<usize>
where
    F: FnOnce(&mut Vec<u8>) -> Result<usize>,
{
    let len_original = buf.len();
    // SAFETY: invalid UTF-8 discarded before return or unwind
    let buf_vec = unsafe { buf.as_mut_vec() };
    // ignore-tidy-undocumented-unsafe
    let mut g = DropGuard::new((len_original, buf_vec), |(len, buf)| unsafe {
        buf.set_len(len);
    });
    let ret = f(g.1);

    // SAFETY: the caller promises to only append data to `buf`
    let appended = unsafe { g.1.get_unchecked(g.0..) };
    if str::from_utf8(appended).is_err() {
        ret.and_then(|_| Err(Error::INVALID_UTF8))
    } else {
        g.0 = g.1.len();
        ret
    }
}

/// 在这里，我们要同时满足好几个互相冲突的目标：
///
/// - 除非必要，否则不要分配内存
/// - 如果已经知道确切的大小，就不要多分配内存 (#89165)
/// - 如果读取器只读到少量数据（short read，实际读到的比缓冲区容量少）时，总会把剩余容量（已经分配但还没用上的空间）都初始化一遍，就不要把大缓冲区传给它们 (#23815, #23820)
/// - 如果在上一轮循环中，我们初始化的未填充字节数已经 >PROBE_SIZE，就不要再把未填充的字节重新初始化到备用缓冲区里 (#158008)
/// - 把大缓冲区传给不会初始化剩余容量的读取器。这样可以摊薄每次调用的开销
/// - 把不太小、也不太大的缓冲区传给 Windows 的读取 API，因为这两种问题它偏偏都会同时碰到，
///   也就是说，读取的数据量小时有系统调用（syscall，请操作系统代做的请求）的开销，而每次读取都要付出和缓冲区大小成正比的代价 (#110650)
/// - 还要避免 <4 字节的读取，因为这可能把一个 UTF-8 码点（code point，一个字符的编码）拆开，这对 Windows 控制台读取来说可能是个问题 (#142847)
#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub fn default_read_to_end<R: Read + ?Sized>(
    r: &mut R,
    buf: &mut Vec<u8>,
    size_hint: Option<usize>,
) -> Result<usize> {
    let start_len = buf.len();
    let start_cap = buf.capacity();
    // Optionally limit the maximum bytes read on each iteration.
    // This adds an arbitrary fiddle factor to allow for more data than we expect.
    let mut max_read_size = size_hint
        .and_then(|s| s.checked_add(1024)?.checked_next_multiple_of(DEFAULT_BUF_SIZE))
        .unwrap_or(DEFAULT_BUF_SIZE);

    // Tracks how many bytes are initialized in the buffer
    let mut init_until = buf.len();

    const PROBE_SIZE: usize = 32;

    fn small_probe_read<R: Read + ?Sized>(r: &mut R, buf: &mut Vec<u8>) -> Result<usize> {
        let mut probe = [0u8; PROBE_SIZE];

        loop {
            cfg_select! {
                no_global_oom_handling => {
                    // Without global OOM handling we must proactively allocate the buffer
                    // to avoid failing after already reading data.
                    buf.try_reserve(PROBE_SIZE)?;
                }
                _ => {}
            }

            match r.read(&mut probe) {
                Ok(n) => {
                    cfg_select! {
                        no_global_oom_handling => {
                            // there is no way to recover from allocation failure here
                            // because the data has already been read.
                            buf.try_extend_from_slice_of_bytes(&probe[..n])?;
                        }
                        _ => {
                            // there is no way to recover from allocation failure here
                            // because the data has already been read.
                            buf.extend_from_slice(&probe[..n]);
                        }
                    }
                    return Ok(n);
                }
                Err(ref e) if e.is_interrupted() => continue,
                Err(e) => return Err(e),
            }
        }
    }

    // avoid inflating empty/small vecs before we have determined that there's anything to read
    if (size_hint.is_none() || size_hint == Some(0)) && buf.capacity() - buf.len() < PROBE_SIZE {
        let read = small_probe_read(r, buf)?;

        if read == 0 {
            return Ok(0);
        }
    }

    loop {
        if buf.spare_capacity_mut().len() < PROBE_SIZE && buf.capacity() == start_cap {
            // The buffer might be an exact fit. Let's read into a probe buffer
            // and see if it returns `Ok(0)`. If so, we've avoided an
            // unnecessary doubling of the capacity. But if not, append the
            // probe buffer to the primary buffer and let its capacity grow.
            let read = small_probe_read(r, buf)?;

            if read == 0 {
                return Ok(buf.len() - start_len);
            }

            init_until = buf.len();
            // In the case of very short reads, continue to use the stack buffer
            // until either we reach the end or we need to reallocate.
            continue;
        }

        // Avoid unnecessarily short reads by ensuring there's at least PROBE_SIZE space available.
        // And assert that PROBE_SIZE is always at least large enough to fit any UTF-8 encoded code point.
        const { assert!(PROBE_SIZE >= char::MAX_LEN_UTF8) }
        if buf.spare_capacity_mut().len() < PROBE_SIZE {
            buf.try_reserve(PROBE_SIZE)?;
            // When reallocation occurs, we have to update init_until accordingly
            // to re-calibrate how many bytes are actually initialized in the buffer
            init_until = buf.len();
        }

        // We set a threshold of >PROBE_SIZE initialized yet unfilled bytes left in the
        // spare buffer before determining that we need to initialize more bytes into
        // the spare buffer
        let buf_len = if init_until > buf.len() + PROBE_SIZE {
            init_until - buf.len()
        } else {
            usize::min(max_read_size, buf.capacity() - buf.len())
        };
        let was_init = init_until >= buf.len() + buf_len;

        let mut spare = buf.spare_capacity_mut();
        spare = &mut spare[..buf_len];
        let mut read_buf: BorrowedBuf<'_, u8> = spare.into();

        if was_init {
            // SAFETY: These bytes were initialized but not filled in the previous loop
            unsafe { read_buf.set_init() };
        }

        let mut cursor = read_buf.unfilled();
        let result = loop {
            match r.read_buf(cursor.reborrow()) {
                Err(e) if e.is_interrupted() => continue,
                // Do not stop now in case of error: we might have received both data
                // and an error
                res => break res,
            }
        };

        let bytes_read = cursor.written();
        let is_init = read_buf.is_init();

        if is_init {
            init_until = buf.len() + buf_len;
        }

        // SAFETY: BorrowedBuf's invariants mean this much memory is initialized.
        unsafe {
            let new_len = bytes_read + buf.len();
            buf.set_len(new_len);
        }

        // Now that all data is pushed to the vector, we can fail without data loss
        result?;

        if bytes_read == 0 {
            return Ok(buf.len() - start_len);
        }

        // Use heuristics to determine the max read size if no initial size hint was provided
        if size_hint.is_none() {
            // The reader is returning short reads but it doesn't call ensure_init().
            // In that case we no longer need to restrict read sizes to avoid
            // initialization costs.
            // When reading from disk we usually don't get any short reads except at EOF.
            // So we wait for at least 2 short reads before uncapping the read buffer;
            // this helps with the Windows issue.
            if !is_init {
                max_read_size = usize::MAX;
            }
            // the spare buffer has initialized and read in `max_read_size` bytes.
            // it's possible that we have more than `max_read_size` bytes to read
            // left, so a larger buffer may be necessary to minimize the number of
            // iterations of reading in bytes to the buffer
            else if bytes_read == max_read_size {
                max_read_size = max_read_size.saturating_mul(2);
            }
        }
    }
}

#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub fn default_read_to_string<R: Read + ?Sized>(
    r: &mut R,
    buf: &mut String,
    size_hint: Option<usize>,
) -> Result<usize> {
    // Note that we do *not* call `r.read_to_end()` here. We are passing
    // `&mut Vec<u8>` (the raw contents of `buf`) into the `read_to_end`
    // method to fill it up. An arbitrary implementation could overwrite the
    // entire contents of the vector, not just append to it (which is what
    // we are expecting).
    //
    // To prevent extraneously checking the UTF-8-ness of the entire buffer
    // we pass it to our hardcoded `default_read_to_end` implementation which
    // we know is guaranteed to only read data into the end of the buffer.
    // ignore-tidy-undocumented-unsafe
    unsafe { append_to_string(buf, |b| default_read_to_end(r, b, size_hint)) }
}

#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub fn default_read_vectored<F>(read: F, bufs: &mut [IoSliceMut<'_>]) -> Result<usize>
where
    F: FnOnce(&mut [u8]) -> Result<usize>,
{
    let buf = bufs.iter_mut().find(|b| !b.is_empty()).map_or(&mut [][..], |b| &mut **b);
    read(buf)
}

pub(super) fn default_read_exact<R: Read + ?Sized>(this: &mut R, mut buf: &mut [u8]) -> Result<()> {
    while !buf.is_empty() {
        match this.read(buf) {
            Ok(0) => break,
            Ok(n) => {
                buf = &mut buf[n..];
            }
            Err(ref e) if e.is_interrupted() => {}
            Err(e) => return Err(e),
        }
    }
    if !buf.is_empty() { Err(Error::READ_EXACT_EOF) } else { Ok(()) }
}

#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub fn default_read_buf<F>(read: F, mut cursor: BorrowedCursor<'_, u8>) -> Result<()>
where
    F: FnOnce(&mut [u8]) -> Result<usize>,
{
    let n = read(cursor.ensure_init())?;
    cursor.advance_checked(n);
    Ok(())
}

pub(super) fn default_read_buf_exact<R: Read + ?Sized>(
    this: &mut R,
    mut cursor: BorrowedCursor<'_, u8>,
) -> Result<()> {
    while cursor.capacity() > 0 {
        let prev_written = cursor.written();
        match this.read_buf(cursor.reborrow()) {
            Ok(()) => {}
            Err(e) if e.is_interrupted() => continue,
            Err(e) => return Err(e),
        }

        if cursor.written() == prev_written {
            return Err(Error::READ_EXACT_EOF);
        }
    }

    Ok(())
}

/// 这个 trait（规定类型需提供哪些能力的约定）适用于这样的类型：能按指定的字节序（endianness，多字节数据中各个字节的排列顺序），从一个固定长度的字节数组转换而来。
#[unstable(feature = "read_le_be_internals", reason = "internals", issue = "none")]
// Once we can use associated consts in the types of method parameters, rewrite this to have
// `from_le_bytes` and `from_be_bytes` methods, move it to `core`, and make it public.
pub impl(self) trait FromEndianBytes: Sized {
    #[doc(hidden)]
    fn read_le_from(r: &mut impl Read) -> Result<Self>;

    #[doc(hidden)]
    fn read_be_from(r: &mut impl Read) -> Result<Self>;
}

macro_rules! impl_from_endian_bytes {
    ($($t:ty),*$(,)?) => {$(
        #[unstable(feature = "read_le_be_internals", reason = "internals", issue = "none")]
        impl FromEndianBytes for $t {
            #[inline]
            fn read_le_from(r: &mut impl Read) -> Result<Self> {
                Ok(<$t>::from_le_bytes(r.read_array()?))
            }

            #[inline]
            fn read_be_from(r: &mut impl Read) -> Result<Self> {
                Ok(<$t>::from_be_bytes(r.read_array()?))
            }
        }
    )*};
}

impl_from_endian_bytes!(
    u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize, f16, f32, f64, f128
);
