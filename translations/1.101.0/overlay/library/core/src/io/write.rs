use crate::fmt;
use crate::io::{Error, IoSlice, Result};

/// 一种 trait（规定类型需要提供哪些能力的约定），代表按字节接收数据的“目标端”（sink，数据最终写到的地方）。
///
/// 实现了 `Write` trait 的类型有时被称为“写入器”（writer）。
///
/// 写入器由两个必须实现的方法来定义，即 [`write`] 和 [`flush`]：
///
/// * [`write`] 方法会尝试把一些数据写进这个对象，
///   并返回成功写入了多少字节。
///
/// * [`flush`] 方法对适配器（adapter，套在别的类型外面、改变其行为的类型）和显式缓冲区（自己专门设置来暂存数据的内存）本身很有用，
///   可以用来确保所有缓冲起来的数据都已经送到了那个
///   “真正的目标端”。
///
/// 写入器的设计目标是能彼此组合（一个套在另一个外面用）。
/// [`std::io`] 中许多实现都接收并返回实现了 `Write`
/// trait 的类型。
///
/// [`write`]: Write::write
/// [`flush`]: Write::flush
/// [`std::io`]: crate::io
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::io::prelude::*;
/// use std::fs::File;
///
/// fn main() -> std::io::Result<()> {
///     let data = b"some bytes";
///
///     let mut pos = 0;
///     let mut buffer = File::create("foo.txt")?;
///
///     while pos < data.len() {
///         let bytes_written = buffer.write(&data[pos..])?;
///         pos += bytes_written;
///     }
///     Ok(())
/// }
/// ```
///
/// 这个 trait 还提供了一些方便用的方法，比如 [`write_all`]，它会
/// 循环调用 `write`，直到它的全部输入都写完为止。
///
/// [`write_all`]: Write::write_all
#[stable(feature = "rust1", since = "1.0.0")]
#[doc(notable_trait(color = "transparent"))]
#[cfg_attr(not(test), rustc_diagnostic_item = "IoWrite")]
pub trait Write {
    /// 把一个缓冲区写进这个写入器，并返回写入了多少字节。
    ///
    /// 这个函数会尝试写入 `buf` 的全部内容，但
    /// 整个写入过程可能不会成功，也可能产生一个
    /// 错误。通常，一次 `write` 调用代表的是向
    /// 被包装的对象写入数据的一次尝试。
    ///
    /// 调用 `write` 时，并不保证会一直阻塞（停在这里等待）到数据
    /// 写完；如果某次写入本来需要阻塞，也可以通过
    /// 一个 [`Err`] 变体（表示出错的返回值）来表明这一点。
    ///
    /// 如果这个方法用掉了 `buf` 中 `n > 0` 个字节，它就必须返回 [`Ok(n)`]。
    /// 如果返回值是 `Ok(n)`，那么 `n` 必须满足 `n <= buf.len()`。
    /// 返回值为 `Ok(0)` 通常意味着底层的对象已经
    /// 无法再接收字节，而且以后很可能也一样，
    /// 或者意味着传进来的缓冲区是空的。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 每次调用 `write` 都可能产生一个 I/O 错误，表明这个
    /// 操作没能完成。如果返回了错误，就说明缓冲区里的
    /// 字节一个都没有写到这个写入器。
    ///
    /// 如果整个缓冲区没能全部
    /// 写到这个写入器，这**不**算错误。
    ///
    /// 属于 [`ErrorKind::Interrupted`] 这一种的错误不是致命的，
    /// 如果没有别的事可做，就应该重试这次写操作。
    ///
    /// [`ErrorKind::Interrupted`]: crate::io::ErrorKind::Interrupted
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::io::prelude::*;
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut buffer = File::create("foo.txt")?;
    ///
    ///     // Writes some prefix of the byte string, not necessarily all of it.
    ///     buffer.write(b"some bytes")?;
    ///     Ok(())
    /// }
    /// ```
    ///
    /// [`Ok(n)`]: Ok
    #[stable(feature = "rust1", since = "1.0.0")]
    fn write(&mut self, buf: &[u8]) -> Result<usize>;

    /// 和 [`write`] 类似，区别在于它是从一个缓冲区切片（多个缓冲区排成的一列）里取数据来写。
    ///
    /// 数据会按顺序从每个缓冲区复制过来，最后读到的那个
    /// 缓冲区可能只被用掉一部分。这个方法的行为必须
    /// 和把缓冲区拼接起来后调用 [`write`] 时一样。
    ///
    /// 默认实现调用 [`write`] 时，传入的是所给的第一个非空
    /// 缓冲区；如果不存在这样的缓冲区，就传入一个空的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::io::IoSlice;
    /// use std::io::prelude::*;
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let data1 = [1; 8];
    ///     let data2 = [15; 8];
    ///     let io_slice1 = IoSlice::new(&data1);
    ///     let io_slice2 = IoSlice::new(&data2);
    ///
    ///     let mut buffer = File::create("foo.txt")?;
    ///
    ///     // Writes some prefix of the byte string, not necessarily all of it.
    ///     buffer.write_vectored(&[io_slice1, io_slice2])?;
    ///     Ok(())
    /// }
    /// ```
    ///
    /// [`write`]: Write::write
    #[stable(feature = "iovec", since = "1.36.0")]
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> Result<usize> {
        default_write_vectored(|b| self.write(b), bufs)
    }

    /// 判断这个 `Write`r（写入器）有没有高效的 [`write_vectored`]
    /// 实现。
    ///
    /// 如果某个 `Write`r 没有覆盖默认的 [`write_vectored`]
    /// 实现，那么使用它的代码可能想完全避开这个方法，
    /// 为了获得更高的性能，把多次写入合并到一个缓冲区里。
    ///
    /// 默认实现返回 `false`。
    ///
    /// [`write_vectored`]: Write::write_vectored
    #[unstable(feature = "can_vector", issue = "69941")]
    fn is_write_vectored(&self) -> bool {
        false
    }

    /// 刷新（把攒着的数据真正写出去）这个输出流，确保所有中途缓冲起来的
    /// 内容都到达它们的目的地。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果因为 I/O 错误或者到达了
    /// EOF 而没能写出所有字节，就算作错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::io::prelude::*;
    /// use std::io::BufWriter;
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut buffer = BufWriter::new(File::create("foo.txt")?);
    ///
    ///     buffer.write_all(b"some bytes")?;
    ///     buffer.flush()?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn flush(&mut self) -> Result<()>;

    /// 尝试把一整个缓冲区写进这个写入器。
    ///
    /// 这个方法会不断地调用 [`write`]，直到没有数据
    /// 可写，或者返回了一个不属于 [`ErrorKind::Interrupted`] 这一种的错误。
    /// 在整块缓冲区成功写完或者发生这种错误之前，这个方法
    /// 不会返回。由这个方法产生的错误里，第一个
    /// 不属于 [`ErrorKind::Interrupted`] 这一种的错误
    /// 会被返回。
    ///
    /// [`ErrorKind::Interrupted`]: crate::io::ErrorKind::Interrupted
    ///
    /// 如果缓冲区里没有数据，这个方法绝不会调用 [`write`]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数会返回第一个由
    /// [`write`] 返回的、不属于 [`ErrorKind::Interrupted`] 这一种的错误。
    ///
    /// [`write`]: Write::write
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::io::prelude::*;
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut buffer = File::create("foo.txt")?;
    ///
    ///     buffer.write_all(b"some bytes")?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn write_all(&mut self, mut buf: &[u8]) -> Result<()> {
        while !buf.is_empty() {
            match self.write(buf) {
                Ok(0) => {
                    return Err(Error::WRITE_ALL_EOF);
                }
                Ok(n) => buf = &buf[n..],
                Err(ref e) if e.is_interrupted() => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// 尝试把多个缓冲区写进这个写入器。
    ///
    /// 这个方法会不断地调用 [`write_vectored`]，直到没有
    /// 更多数据可写，或者返回了一个不属于 [`ErrorKind::Interrupted`]
    /// 这一种的错误。在所有缓冲区都成功写完或者发生这种错误之前，
    /// 这个方法不会返回。由这个方法产生的错误里，第一个
    /// 不属于 [`ErrorKind::Interrupted`] 这一种的错误
    /// 会被返回。
    ///
    /// [`ErrorKind::Interrupted`]: crate::io::ErrorKind::Interrupted
    ///
    /// 如果缓冲区里没有数据，这个方法绝不会调用 [`write_vectored`]。
    ///
    /// # <a id="notes"></a>注意
    ///
    /// 和 [`write_vectored`] 不同，这个方法接收的是一个*可变*引用，它指向
    /// 一个由 [`IoSlice`] 组成的切片，而不是不可变引用。这是因为我们需要
    /// 修改这个切片，来记下已经写出去了哪些字节。
    ///
    /// 这个函数一旦返回，`bufs` 里的内容就是不确定的，因为
    /// 这取决于需要调用多少次 [`write_vectored`]。最好把这个函数
    /// 理解为拿走了 `bufs` 的所有权（之后由它负责），
    /// 之后不要再用 `bufs`。那些底层缓冲区（各个
    /// [`IoSlice`] 指向它们，但说的不是 [`IoSlice`] 本身）没有变化，
    /// 可以重复使用。
    ///
    /// [`write_vectored`]: Write::write_vectored
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(write_all_vectored)]
    /// # fn main() -> std::io::Result<()> {
    ///
    /// use std::io::{Write, IoSlice};
    ///
    /// let mut writer = Vec::new();
    /// let bufs = &mut [
    ///     IoSlice::new(&[1]),
    ///     IoSlice::new(&[2, 3]),
    ///     IoSlice::new(&[4, 5, 6]),
    /// ];
    ///
    /// writer.write_all_vectored(bufs)?;
    /// // Note: the contents of `bufs` is now undefined, see the Notes section.
    ///
    /// assert_eq!(writer, &[1, 2, 3, 4, 5, 6]);
    /// # Ok(()) }
    /// ```
    #[unstable(feature = "write_all_vectored", issue = "70436")]
    fn write_all_vectored(&mut self, mut bufs: &mut [IoSlice<'_>]) -> Result<()> {
        // Guarantee that bufs is empty if it contains no data,
        // to avoid calling write_vectored if there is no data to be written.
        IoSlice::advance_slices(&mut bufs, 0);
        while !bufs.is_empty() {
            match self.write_vectored(bufs) {
                Ok(0) => {
                    return Err(Error::WRITE_ALL_EOF);
                }
                Ok(n) => IoSlice::advance_slices(&mut bufs, n),
                Err(ref e) if e.is_interrupted() => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// 把一个格式化好的字符串写进这个写入器，并返回过程中
    /// 遇到的任何错误。
    ///
    /// 这个方法主要是用来配合
    /// [`format_args!()`] 宏使用的，很少需要显式地
    /// 调用它。要调用这个方法，更应该选用 [`write!()`] 宏，
    /// 而不是自己直接调用。
    ///
    /// 这个函数内部用的是这个 trait 上的 [`write_all`] 方法，
    /// 所以只要没有收到错误，它就会一直写数据。
    /// 这也意味着，只写了一部分的情况不会在这个
    /// 签名里体现出来。
    ///
    /// [`write_all`]: Write::write_all
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 格式化过程中报告的任何 I/O 错误，都会由这个函数返回。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::io::prelude::*;
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut buffer = File::create("foo.txt")?;
    ///
    ///     // this call
    ///     write!(buffer, "{:.*}", 2, 1.234567)?;
    ///     // turns into this:
    ///     buffer.write_fmt(format_args!("{:.*}", 2, 1.234567))?;
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> Result<()> {
        if let Some(s) = args.as_statically_known_str() {
            self.write_all(s.as_bytes())
        } else {
            default_write_fmt(self, args)
        }
    }

    /// 为这个 `Write` 实例创建一个“按引用”（by reference）使用的适配器（adapter，套在别的类型外面、改变其行为的类型）。
    ///
    /// 返回的适配器同样实现了 `Write`，它只是简单地借用
    /// 当前这个写入器。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::io::Write;
    /// use std::fs::File;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let mut buffer = File::create("foo.txt")?;
    ///
    ///     let reference = buffer.by_ref();
    ///
    ///     // we can use reference just like our original buffer
    ///     reference.write_all(b"some bytes")?;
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
}

/// [`Write::write_vectored`] 的默认实现；目前它也被用在
/// `libstd` 中，供文件系统里类似的方法使用。
#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub fn default_write_vectored<F>(write: F, bufs: &[IoSlice<'_>]) -> Result<usize>
where
    F: FnOnce(&[u8]) -> Result<usize>,
{
    let buf = bufs.iter().find(|b| !b.is_empty()).map_or(&[][..], |b| &**b);
    write(buf)
}

fn default_write_fmt<W: Write + ?Sized>(this: &mut W, args: fmt::Arguments<'_>) -> Result<()> {
    // Create a shim which translates a `Write` to a `fmt::Write` and saves off
    // I/O errors, instead of discarding them.
    struct Adapter<'a, T: ?Sized + 'a> {
        inner: &'a mut T,
        error: Result<()>,
    }

    impl<T: Write + ?Sized> fmt::Write for Adapter<'_, T> {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            match self.inner.write_all(s.as_bytes()) {
                Ok(()) => Ok(()),
                Err(e) => {
                    self.error = Err(e);
                    Err(fmt::Error)
                }
            }
        }
    }

    let mut output = Adapter { inner: this, error: Ok(()) };
    match fmt::write(&mut output, args) {
        Ok(()) => Ok(()),
        Err(..) => {
            // Check whether the error came from the underlying `Write`.
            if output.error.is_err() {
                output.error
            } else {
                // This shouldn't happen: the underlying stream did not error,
                // but somehow the formatter still errored?
                panic!(
                    "a formatting trait implementation returned an error when the underlying stream did not"
                );
            }
        }
    }
}
