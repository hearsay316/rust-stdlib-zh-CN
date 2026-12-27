use core::slice::memchr;

use crate::io::{ErrorKind, Lines, Read, Result, Split, append_to_string, lines, split};
use crate::string::String;
use crate::vec::Vec;

/// `BufRead` 是一种带有内部缓冲区（暂时存放数据的内存）的 [`Read`] 读取器，这让它
/// 能多出一些读取方式。
///
/// 例如，如果不用缓冲区，一行一行地读取效率很低，所以
/// 如果你想按行读取，就需要 `BufRead`，它提供了
/// [`read_line`] 方法，还有一个 [`lines`] 迭代器（逐个给出元素的工具）。
///
/// # <a id="examples"></a>示例
///
/// 加锁后的标准输入实现了 `BufRead`：
///
/// ```no_run
/// use std::io;
/// use std::io::prelude::*;
///
/// let stdin = io::stdin();
/// for line in stdin.lock().lines() {
///     println!("{}", line?);
/// }
/// # std::io::Result::Ok(())
/// ```
///
/// 如果你有一个实现了 [`Read`] 的东西，可以用 `BufReader`
/// 类型把它变成一个 `BufRead`。
///
/// 例如，`File` 实现了 [`Read`]，但没有实现 `BufRead`。
/// 这时就轮到 `BufReader` 出场了！
///
/// [`read_line`]: BufRead::read_line
/// [`lines`]: BufRead::lines
///
/// ```no_run
/// use std::io::{self, BufReader};
/// use std::io::prelude::*;
/// use std::fs::File;
///
/// fn main() -> io::Result<()> {
///     let f = File::open("foo.txt")?;
///     let f = BufReader::new(f);
///
///     for line in f.lines() {
///         let line = line?;
///         println!("{line}");
///     }
///
///     Ok(())
/// }
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "IoBufRead")]
#[doc(notable_trait(color = "transparent"))]
pub trait BufRead: Read {
    /// 返回内部缓冲区的内容。如果缓冲区是空的，会先调用 [`Read`] 的方法，用更多数据把它填满。
    ///
    /// 这是一个偏底层的方法，需要和 [`consume`] 配合使用，
    /// 可以用它标记一些字节，让之后调用 `read` 时不再返回它们。
    ///
    /// [`consume`]: BufRead::consume
    ///
    /// 当流到达 EOF（文件结尾，没有更多数据了）时，返回空的缓冲区。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果调用了某个 [`Read`] 方法、而它返回了错误，这个函数就会返回一个 I/O（输入/输出）错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 加锁后的标准输入实现了 `BufRead`：
    ///
    /// ```no_run
    /// use std::io;
    /// use std::io::prelude::*;
    ///
    /// let stdin = io::stdin();
    /// let mut stdin = stdin.lock();
    ///
    /// let buffer = stdin.fill_buf()?;
    ///
    /// // work with buffer
    /// println!("{buffer:?}");
    ///
    /// // mark the bytes we worked with as read
    /// let length = buffer.len();
    /// stdin.consume(length);
    /// # std::io::Result::Ok(())
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn fill_buf(&mut self) -> Result<&[u8]>;

    /// 把内部缓冲区中另外指定 `amount` 个字节标记为已读。
    /// 之后调用 `read` 时，只会返回还没有被标记为已读的字节。
    ///
    /// 这是一个偏底层的方法，需要和 [`fill_buf`] 配合使用，
    /// 后者可以通过 [`Read`] 的方法来填充内部缓冲区。
    ///
    /// 如果 `amount` 超过了内部缓冲区里未读字节的个数（这个个数由 [`fill_buf`] 返回），这就是一个逻辑错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 由于 `consume()` 本来就是要和 [`fill_buf`] 配合使用的，
    /// 所以那个方法的示例里也包含了 `consume()` 的示例。
    ///
    /// [`fill_buf`]: BufRead::fill_buf
    #[stable(feature = "rust1", since = "1.0.0")]
    fn consume(&mut self, amount: usize);

    /// 检查是否还有数据可以 `read`（读取）。
    ///
    /// 这个函数为了检查有没有数据，可能会填充缓冲区，
    /// 所以它返回的是 `Result<bool>`，而不是 `bool`。
    ///
    /// 默认实现会调用 `fill_buf`，并检查
    /// 返回的切片（一段连续的数据）是否为空（为空就表示没有剩余数据了，
    /// 因为已经到达 EOF，也就是文件结尾）。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果调用了某个 [`Read`] 方法、而它返回了错误，这个函数就会返回一个 I/O 错误。
    ///
    /// 示例
    ///
    /// ```
    /// #![feature(buf_read_has_data_left)]
    /// use std::io;
    /// use std::io::prelude::*;
    ///
    /// let stdin = io::stdin();
    /// let mut stdin = stdin.lock();
    ///
    /// while stdin.has_data_left()? {
    ///     let mut line = String::new();
    ///     stdin.read_line(&mut line)?;
    ///     // work with line
    ///     println!("{line:?}");
    /// }
    /// # std::io::Result::Ok(())
    /// ```
    #[unstable(feature = "buf_read_has_data_left", issue = "86423")]
    fn has_data_left(&mut self) -> Result<bool> {
        self.fill_buf().map(|b| !b.is_empty())
    }

    /// 读取所有字节并存入 `buf`，直到遇到分隔符 `byte` 或到达 EOF（文件结尾，没有更多数据了）为止。
    ///
    /// 这个函数会从底层的流中读取字节，直到
    /// 找到分隔符或 EOF 为止。找到之后，从开头到分隔符为止的所有字节（包括
    /// 分隔符本身，如果找到了的话）都会被追加到 `buf` 末尾。
    ///
    /// 如果成功，这个函数会返回读取的字节总数。
    ///
    /// 这个函数是阻塞的（会一直等到有结果才返回），使用时要小心：
    /// 攻击者可以不停地发送字节，却一直不发送分隔符
    /// 或 EOF。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数会忽略所有 [`ErrorKind::Interrupted`] 错误，
    /// 除此之外，[`fill_buf`] 返回的其他任何错误都会被原样返回。
    ///
    /// 如果遇到了 I/O 错误，那么到目前为止读到的所有字节都会
    /// 留在 `buf` 里，它的长度也会相应地调整好。
    ///
    /// [`fill_buf`]: BufRead::fill_buf
    ///
    /// # <a id="examples"></a>示例
    ///
    /// [`std::io::Cursor`][`Cursor`] 是一个实现了 `BufRead` 的类型。在
    /// 这个示例中，我们用 [`Cursor`] 读取字节切片里的所有字节，
    /// 按连字符（-）分成一段一段的：
    ///
    /// [`Cursor`]: crate::io::Cursor
    ///
    /// ```
    /// use std::io::{self, BufRead};
    ///
    /// let mut cursor = io::Cursor::new(b"lorem-ipsum");
    /// let mut buf = vec![];
    ///
    /// // cursor is at 'l'
    /// let num_bytes = cursor.read_until(b'-', &mut buf)
    ///     .expect("reading from cursor won't fail");
    /// assert_eq!(num_bytes, 6);
    /// assert_eq!(buf, b"lorem-");
    /// buf.clear();
    ///
    /// // cursor is at 'i'
    /// let num_bytes = cursor.read_until(b'-', &mut buf)
    ///     .expect("reading from cursor won't fail");
    /// assert_eq!(num_bytes, 5);
    /// assert_eq!(buf, b"ipsum");
    /// buf.clear();
    ///
    /// // cursor is at EOF
    /// let num_bytes = cursor.read_until(b'-', &mut buf)
    ///     .expect("reading from cursor won't fail");
    /// assert_eq!(num_bytes, 0);
    /// assert_eq!(buf, b"");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn read_until(&mut self, byte: u8, buf: &mut Vec<u8>) -> Result<usize> {
        default_read_until(self, byte, buf)
    }

    /// 跳过所有字节，直到遇到分隔符 `byte` 或到达 EOF（文件结尾，没有更多数据了）为止。
    ///
    /// 这个函数会从底层的流中读取（并丢弃）字节，直到
    /// 遇到分隔符或 EOF（数据末尾）为止。
    ///
    /// 如果成功，这个函数会返回一共读取了多少字节，
    /// 其中包括分隔符字节（如果找到了的话）。
    ///
    /// 这个函数很适合用来高效地跳过某些数据，例如二进制文件格式里
    /// 以 NUL 字节（值为 0 的字节）结尾的字符串，而且跳过时不需要缓冲。
    ///
    /// 这个函数会阻塞（停下来一直等到有结果），使用时要小心：攻击者有可能
    /// 不停地发送字节，却一直不发送分隔符
    /// 或 EOF。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数会忽略所有 [`ErrorKind::Interrupted`]（操作被打断的错误），
    /// 除此之外，[`fill_buf`] 返回的错误都会原样返回。
    ///
    /// 如果遇到了 I/O 错误（读写数据时出的错），那么到目前为止读到的所有字节
    /// 都会保存在 `buf` 里，它的长度也已经相应地调整好了。
    ///
    /// [`fill_buf`]: BufRead::fill_buf
    ///
    /// # <a id="examples"></a>示例
    ///
    /// [`std::io::Cursor`][`Cursor`] 是一种实现了 `BufRead` 的类型。在这个
    /// 例子里，我们用 [`Cursor`] 从一段二进制字符串里读取一些关于 Ferris 的、以 NUL 字节结尾的信息，
    /// 并跳过其中的趣味小知识：
    ///
    /// [`Cursor`]: crate::io::Cursor
    ///
    /// ```
    /// use std::io::{self, BufRead};
    ///
    /// let mut cursor = io::Cursor::new(b"Ferris\0Likes long walks on the beach\0Crustacean\0!");
    ///
    /// // read name
    /// let mut name = Vec::new();
    /// let num_bytes = cursor.read_until(b'\0', &mut name)
    ///     .expect("reading from cursor won't fail");
    /// assert_eq!(num_bytes, 7);
    /// assert_eq!(name, b"Ferris\0");
    ///
    /// // skip fun fact
    /// let num_bytes = cursor.skip_until(b'\0')
    ///     .expect("reading from cursor won't fail");
    /// assert_eq!(num_bytes, 30);
    ///
    /// // read animal type
    /// let mut animal = Vec::new();
    /// let num_bytes = cursor.read_until(b'\0', &mut animal)
    ///     .expect("reading from cursor won't fail");
    /// assert_eq!(num_bytes, 11);
    /// assert_eq!(animal, b"Crustacean\0");
    ///
    /// // reach EOF
    /// let num_bytes = cursor.skip_until(b'\0')
    ///     .expect("reading from cursor won't fail");
    /// assert_eq!(num_bytes, 1);
    /// ```
    #[stable(feature = "bufread_skip_until", since = "1.83.0")]
    fn skip_until(&mut self, byte: u8) -> Result<usize> {
        default_skip_until(self, byte)
    }

    /// 读取所有的字节，直到遇到换行符（字节 `0xA`）为止，
    /// 并把它们追加到给定的 [`String`] 缓冲区里。
    ///
    /// 缓冲区里原有的内容会保留下来。如果不想把读到的内容追加到
    /// 缓冲区的末尾，需要先调用 [`clear`] 把它清空。
    ///
    /// 这个函数会从底层流中读取字节，直到
    /// 遇到换行分隔符（字节 `0xA`）或 EOF（数据末尾）。找到之后，
    /// 直到分隔符为止的全部字节（如果找到了分隔符，也包括它）都会被追加到
    /// `buf` 里。
    ///
    /// 如果成功，这个函数会返回一共读取了多少字节。
    ///
    /// 如果这个函数返回 [`Ok(0)`]，说明流已经到了 EOF。
    ///
    /// 这个函数会阻塞（停下来一直等到有结果），使用时要小心：攻击者有可能
    /// 不停地发送字节，却一直不发送换行符
    /// 或 EOF。你可以用 [`take`] 来限制最多读取的字节数。
    ///
    /// [`Ok(0)`]: Ok
    /// [`clear`]: String::clear
    /// [`take`]: crate::io::Read::take
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个函数处理错误的规则和 [`read_until`] 相同，而且如果读到的字节
    /// 不是有效的 UTF-8（一种把文字编码成字节的常用规则），它也会返回错误。
    /// 如果遇到了 I/O 错误，那么只要目前读到的数据都是有效的 UTF-8，`buf` 里可能已经包含了
    /// 一些读到的字节。
    ///
    /// [`read_until`]: BufRead::read_until
    ///
    /// # <a id="examples"></a>示例
    ///
    /// [`std::io::Cursor`][`Cursor`] 是一种实现了 `BufRead` 的类型。在这个
    /// 例子里，我们用 [`Cursor`] 读取一个字节切片（一段连续字节的视图）里的所有行：
    ///
    /// [`Cursor`]: crate::io::Cursor
    ///
    /// ```
    /// use std::io::{self, BufRead};
    ///
    /// let mut cursor = io::Cursor::new(b"foo\nbar");
    /// let mut buf = String::new();
    ///
    /// // cursor is at 'f'
    /// let num_bytes = cursor.read_line(&mut buf)
    ///     .expect("reading from cursor won't fail");
    /// assert_eq!(num_bytes, 4);
    /// assert_eq!(buf, "foo\n");
    /// buf.clear();
    ///
    /// // cursor is at 'b'
    /// let num_bytes = cursor.read_line(&mut buf)
    ///     .expect("reading from cursor won't fail");
    /// assert_eq!(num_bytes, 3);
    /// assert_eq!(buf, "bar");
    /// buf.clear();
    ///
    /// // cursor is at EOF
    /// let num_bytes = cursor.read_line(&mut buf)
    ///     .expect("reading from cursor won't fail");
    /// assert_eq!(num_bytes, 0);
    /// assert_eq!(buf, "");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn read_line(&mut self, buf: &mut String) -> Result<usize> {
        // Note that we are not calling the `.read_until` method here, but
        // rather our hardcoded implementation. For more details as to why, see
        // the comments in `default_read_to_string`.
        // ignore-tidy-undocumented-unsafe
        unsafe { append_to_string(buf, |b| default_read_until(self, b'\n', b)) }
    }

    /// 返回一个迭代器（逐个提供元素的工具），它把这个读取器（reader，提供数据的一方）的内容按
    /// `byte` 字节切分成若干段，逐段给出。
    ///
    /// 这个函数返回的迭代器给出的元素类型是
    /// <code>[io::Result]<[Vec]\<u8>></code>。返回的每个向量（能自动变长的数组）末尾都*不会*带有
    /// 分隔符字节。
    ///
    /// 只要是 [`read_until`] 会给出错误的情况，这个函数
    /// 也会给出错误。
    ///
    /// [io::Result]: self::Result "io::Result"
    /// [`read_until`]: BufRead::read_until
    ///
    /// # <a id="examples"></a>示例
    ///
    /// [`std::io::Cursor`][`Cursor`] 是一种实现了 `BufRead` 的类型。在这个
    /// 例子里，我们用 [`Cursor`] 遍历一个字节切片里所有用连字符分隔的
    /// 片段
    ///
    /// [`Cursor`]: crate::io::Cursor
    ///
    /// ```
    /// use std::io::{self, BufRead};
    ///
    /// let cursor = io::Cursor::new(b"lorem-ipsum-dolor");
    ///
    /// let mut split_iter = cursor.split(b'-').map(|l| l.unwrap());
    /// assert_eq!(split_iter.next(), Some(b"lorem".to_vec()));
    /// assert_eq!(split_iter.next(), Some(b"ipsum".to_vec()));
    /// assert_eq!(split_iter.next(), Some(b"dolor".to_vec()));
    /// assert_eq!(split_iter.next(), None);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn split(self, byte: u8) -> Split<Self>
    where
        Self: Sized,
    {
        split(self, byte)
    }

    /// 返回一个迭代器，用来逐个取出这个读取器中的每一行。
    ///
    /// 这个函数返回的迭代器给出的元素类型是
    /// <code>[io::Result]<[String]></code>。返回的每个字符串末尾都*不会*带有换行
    /// 字节（`0xA` 字节）或 `CRLF`（回车加换行，也就是 `0xD`、`0xA` 两个字节）。
    ///
    /// [io::Result]: crate::io::Result "io::Result"
    ///
    /// # <a id="examples"></a>示例
    ///
    /// [`std::io::Cursor`][`Cursor`] 是一种实现了 `BufRead` 的类型。在这个
    /// 例子里，我们用 [`Cursor`] 遍历一个字节
    /// 切片里的所有行。
    ///
    /// [`Cursor`]: crate::io::Cursor
    ///
    /// ```
    /// use std::io::{self, BufRead};
    ///
    /// let cursor = io::Cursor::new(b"lorem\nipsum\r\ndolor");
    ///
    /// let mut lines_iter = cursor.lines().map(|l| l.unwrap());
    /// assert_eq!(lines_iter.next(), Some(String::from("lorem")));
    /// assert_eq!(lines_iter.next(), Some(String::from("ipsum")));
    /// assert_eq!(lines_iter.next(), Some(String::from("dolor")));
    /// assert_eq!(lines_iter.next(), None);
    /// ```
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 这个迭代器给出的每一行，处理错误的规则都和 [`BufRead::read_line`] 相同。
    #[stable(feature = "rust1", since = "1.0.0")]
    fn lines(self) -> Lines<Self>
    where
        Self: Sized,
    {
        lines(self)
    }
}

fn default_read_until<R: BufRead + ?Sized>(
    r: &mut R,
    delim: u8,
    buf: &mut Vec<u8>,
) -> Result<usize> {
    let mut read = 0;
    loop {
        let (done, used) = {
            let available = match r.fill_buf() {
                Ok(n) => n,
                Err(ref e) if e.is_interrupted() => continue,
                Err(e) => return Err(e),
            };
            let (done, available) = match memchr::memchr(delim, available) {
                Some(i) => (true, &available[..=i]),
                None => (false, available),
            };

            cfg_select! {
                no_global_oom_handling => {
                    let count = available.len();
                    buf.try_reserve(count)?;

                    // SAFETY:
                    // * self and buf are non-overlapping
                    // * buf[..len] is already initialized
                    // * buf[len..len + count] is initialized by copy_nonoverlapping
                    // * len + count is within the capacity of buf based on the reservation completed above
                    unsafe {
                        let len = buf.len();
                        let src = available.as_ptr();
                        let dst = buf.as_mut_ptr().add(len);
                        core::ptr::copy_nonoverlapping(src, dst, count);
                        buf.set_len(len + count);
                    }
                }
                _ => {
                    buf.extend_from_slice(available);
                }
            }

            (done, available.len())
        };
        r.consume(used);
        read += used;
        if done || used == 0 {
            return Ok(read);
        }
    }
}

fn default_skip_until<R: BufRead + ?Sized>(r: &mut R, delim: u8) -> Result<usize> {
    let mut read = 0;
    loop {
        let (done, used) = {
            let available = match r.fill_buf() {
                Ok(n) => n,
                Err(ref e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            match memchr::memchr(delim, available) {
                Some(i) => (true, i + 1),
                None => (false, available.len()),
            }
        };
        r.consume(used);
        read += used;
        if done || used == 0 {
            return Ok(read);
        }
    }
}
