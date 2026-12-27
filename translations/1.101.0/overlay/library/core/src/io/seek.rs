use crate::io::Result;

/// `Seek` trait（特征，规定类型需提供哪些能力的约定）提供一个游标，它可以在字节流中
/// 移动。
///
/// 这种流通常大小固定，所以定位时可以以开头或结尾为基准，
/// 也可以以当前的位置（偏移量）为基准。
///
/// # <a id="examples"></a>示例
///
/// `File` 实现了 `Seek`：
///
/// ```no_run
/// use std::io;
/// use std::io::prelude::*;
/// use std::fs::File;
/// use std::io::SeekFrom;
///
/// fn main() -> io::Result<()> {
///     let mut f = File::open("foo.txt")?;
///
///     // move the cursor 42 bytes from the start of the file
///     f.seek(SeekFrom::Start(42))?;
///     Ok(())
/// }
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "IoSeek")]
pub trait Seek {
    /// 在流中定位（把读写位置移到某处），偏移量以字节计。
    ///
    /// 允许定位到流末尾之后的位置，但这时会发生什么，
    /// 由具体的实现决定。
    ///
    /// 如果定位操作成功完成，
    /// 这个方法会返回从流的开头算起的新位置。
    /// 以后可以把这个位置用在 [`SeekFrom::Start`] 里。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 定位有可能失败，比如说，它可能需要先把缓冲区清空（把里面的数据刷出去）。
    ///
    /// 定位到负的偏移位置会被视为错误。
    #[stable(feature = "rust1", since = "1.0.0")]
    fn seek(&mut self, pos: SeekFrom) -> Result<u64>;

    /// 回到流的开头。
    ///
    /// 这是一个便捷方法，等同于 `seek(SeekFrom::Start(0))`。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 回到开头这个操作也可能失败，比如说，它可能需要先把缓冲区清空（把里面的数据刷出去）。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```no_run
    /// use std::io::{Read, Seek, Write};
    /// use std::fs::OpenOptions;
    ///
    /// let mut f = OpenOptions::new()
    ///     .write(true)
    ///     .read(true)
    ///     .create(true)
    ///     .open("foo.txt")?;
    ///
    /// let hello = "Hello!\n";
    /// write!(f, "{hello}")?;
    /// f.rewind()?;
    ///
    /// let mut buf = String::new();
    /// f.read_to_string(&mut buf)?;
    /// assert_eq!(&buf, hello);
    /// # std::io::Result::Ok(())
    /// ```
    #[stable(feature = "seek_rewind", since = "1.55.0")]
    fn rewind(&mut self) -> Result<()> {
        self.seek(SeekFrom::Start(0))?;
        Ok(())
    }

    /// 返回这个流的长度（以字节计）。
    ///
    /// 默认实现最多会做三次定位操作。如果这个
    /// 方法成功返回，读写位置不会改变（也就是说，
    /// 调用这个方法之前的位置和调用之后的位置相同）。
    /// 不过，如果这个方法返回了错误，那么读写位置
    /// 就不确定了。
    ///
    /// 如果你需要获取*很多*个流的长度，而且不关心
    /// 之后读写位置在哪里，就可以减少定位操作的
    /// 次数：只需调用 `seek(SeekFrom::End(0))`，然后使用它的
    /// 返回值（这个值同时也是流的长度）。
    ///
    /// 请注意，流的长度可能随时间变化（例如，在
    /// 有数据追加到文件末尾时）。所以多次调用这个方法，
    /// 每次得到的长度不一定相同。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```no_run
    /// #![feature(seek_stream_len)]
    /// use std::{
    ///     io::{self, Seek},
    ///     fs::File,
    /// };
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut f = File::open("foo.txt")?;
    ///
    ///     let len = f.stream_len()?;
    ///     println!("The file is currently {len} bytes long");
    ///     Ok(())
    /// }
    /// ```
    #[unstable(feature = "seek_stream_len", issue = "59359")]
    fn stream_len(&mut self) -> Result<u64> {
        stream_len_default(self)
    }

    /// 返回当前的读写位置（从流的开头算起）。
    ///
    /// 这等同于 `self.seek(SeekFrom::Current(0))`。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```no_run
    /// use std::{
    ///     io::{self, BufRead, BufReader, Seek},
    ///     fs::File,
    /// };
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut f = BufReader::new(File::open("foo.txt")?);
    ///
    ///     let before = f.stream_position()?;
    ///     f.read_line(&mut String::new())?;
    ///     let after = f.stream_position()?;
    ///
    ///     println!("The first line was {} bytes long", after - before);
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "seek_convenience", since = "1.51.0")]
    #[expect(clippy::seek_from_current, reason = "implements stream_position")]
    fn stream_position(&mut self) -> Result<u64> {
        self.seek(SeekFrom::Current(0))
    }

    /// 相对于当前位置进行定位（移动读写位置）。
    ///
    /// 这等同于 `self.seek(SeekFrom::Current(offset))`，
    /// 但它不返回新的位置，这让某些实现
    /// （例如 `BufReader`）可以进行更高效的定位。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```no_run
    /// use std::{
    ///     io::{self, Seek},
    ///     fs::File,
    /// };
    ///
    /// fn main() -> io::Result<()> {
    ///     let mut f = File::open("foo.txt")?;
    ///     f.seek_relative(10)?;
    ///     assert_eq!(f.stream_position()?, 10);
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "seek_seek_relative", since = "1.80.0")]
    fn seek_relative(&mut self, offset: i64) -> Result<()> {
        self.seek(SeekFrom::Current(offset))?;
        Ok(())
    }
}

/// [`Seek::stream_len`] 的默认实现。
/// 在 `libstd` 里可能会需要它：那里既想用默认实现，
/// 又想在它之前或之后额外做一些工作。
#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub fn stream_len_default<T: Seek + ?Sized>(self_: &mut T) -> Result<u64> {
    let old_pos = self_.stream_position()?;
    let len = self_.seek(SeekFrom::End(0))?;

    // Avoid seeking a third time when we were already at the end of the
    // stream. The branch is usually way cheaper than a seek operation.
    if old_pos != len {
        self_.seek(SeekFrom::Start(old_pos))?;
    }

    Ok(len)
}

/// 一个枚举，列出在 I/O 对象中进行定位的所有可能方式。
///
/// [`Seek`] trait 会用到它。
#[derive(Copy, PartialEq, Eq, Clone, Debug)]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "SeekFrom")]
pub enum SeekFrom {
    /// 把偏移位置设为给定的字节数。
    #[stable(feature = "rust1", since = "1.0.0")]
    Start(#[stable(feature = "rust1", since = "1.0.0")] u64),

    /// 把偏移位置设为这个对象的大小加上指定的
    /// 字节数。
    ///
    /// 可以定位到对象末尾之后的位置，但定位到
    /// 第 0 个字节之前是错误的。
    #[stable(feature = "rust1", since = "1.0.0")]
    End(#[stable(feature = "rust1", since = "1.0.0")] i64),

    /// 把偏移位置设为当前位置加上指定的
    /// 字节数。
    ///
    /// 可以定位到对象末尾之后的位置，但定位到
    /// 第 0 个字节之前是错误的。
    #[stable(feature = "rust1", since = "1.0.0")]
    Current(#[stable(feature = "rust1", since = "1.0.0")] i64),
}
