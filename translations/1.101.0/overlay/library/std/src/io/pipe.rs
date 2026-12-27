use crate::io;
use crate::sys::{FromInner, IntoInner, pipe as imp};

/// 创建一个匿名管道。
///
/// # <a id="behavior"></a>行为
///
/// 管道是由操作系统提供的单向数据通道，它可以跨进程工作。管道
/// 通常用于在两个或更多独立的进程之间通信，因为
/// 在单个进程内部有更好、更快的通信方式。
///
/// 具体来说：
///
/// * 对 [`PipeReader`] 的读取会阻塞（停下来等待），直到管道非空。
/// * 当管道满了的时候，对 [`PipeWriter`] 的写入会阻塞（停下来等待）。
/// * 当 [`PipeWriter`] 的所有副本都关闭之后，对相应的 [`PipeReader`]
///   的读取会返回 EOF（文件结束）。
/// * [`PipeWriter`] 可以共享，多个进程或线程可以同时向它写入，但
///   （超过一个取决于具体目标的阈值时）写入的数据可能会交错。
/// * [`PipeReader`] 可以共享，多个进程或线程可以同时读它。任何
///   给定的字节都只会被一个读者消费。对于数据
///   交错没有任何保证。
/// * 可移植的应用程序不能假设大于单个字节的消息有任何原子性。
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 这个函数目前对应于 Unix 上的 `pipe` 函数和
/// Windows 上的 `CreatePipe` 函数。
///
/// 注意，这一点[将来可能会变][changes]。
///
/// # <a id="capacity"></a>容量
///
/// 管道的容量取决于平台。引用 Linux 的[手册页][man page]：
///
/// > 不同的实现对管道容量有不同的限制。应用程序不应该
/// > 依赖某个特定的容量：应用程序的设计应该让读进程
/// > 一有数据就尽快消费，这样写进程就不会一直被阻塞。
///
/// # <a id="example"></a>示例
///
/// ```no_run
/// # fn main() -> std::io::Result<()> {
/// use std::io::{Read, Write, pipe};
/// use std::process::Command;
/// let (ping_reader, mut ping_writer) = pipe()?;
/// let (mut pong_reader, pong_writer) = pipe()?;
///
/// // 启动一个子进程（由本程序启动的程序），它会把自己的输入原样输出。
/// let mut echo_command = Command::new("cat");
/// echo_command.stdin(ping_reader);
/// echo_command.stdout(pong_writer);
/// let mut echo_child = echo_command.spawn()?;
///
/// // 把输入发送给子进程。注意，由于我们是先写完全部输入，然后才开始
/// // 读取输出，所以如果子进程的输入和输出管道（进程间传数据的通道）缓冲区都
/// // 被填满了，就可能发生死锁（双方互相等待，卡住不动）。这些缓冲区通常至少有几 KB，所以 "hello" 没问题，但对于更长的
/// // 输入，我们就需要同时读和写，例如使用线程（独立运行的执行流）。
/// ping_writer.write_all(b"hello")?;
///
/// // `cat` 从 stdin（标准输入）读到 EOF（表示输入已结束的标记）时就会退出，但只要还有任何 ping 写入端
/// // 处于打开状态，这件事就不会发生。我们需要丢掉自己的 ping 写入端，否则下面的 read_to_string 会死锁。
/// drop(ping_writer);
///
/// // 只要还有任何 pong 写入端没关闭，pong 读取端就无法报告 EOF。我们的 Command 对象
/// // 正持有一个 pong 写入端，同样，如果不丢掉它，read_to_string 就会死锁。
/// drop(echo_command);
///
/// let mut buf = String::new();
/// // 一直阻塞（停下来等待），直到 `cat` 关闭它的 stdout（标准输出，也就是一个 pong 写入端）。
/// pong_reader.read_to_string(&mut buf)?;
/// assert_eq!(&buf, "hello");
///
/// // 此时我们知道 `cat` 已经退出了，但我们仍然需要等它一下，把这个"僵尸"进程清理掉。
/// echo_child.wait()?;
/// # Ok(())
/// # }
/// ```
/// [changes]: io#platform-specific-behavior
/// [man page]: https://man7.org/linux/man-pages/man7/pipe.7.html
#[stable(feature = "anonymous_pipe", since = "1.87.0")]
#[inline]
pub fn pipe() -> io::Result<(PipeReader, PipeWriter)> {
    imp::pipe().map(|(reader, writer)| (PipeReader(reader), PipeWriter(writer)))
}

/// 匿名管道的读端。
#[stable(feature = "anonymous_pipe", since = "1.87.0")]
#[derive(Debug)]
pub struct PipeReader(pub(crate) imp::Pipe);

/// 匿名管道的写端。
#[stable(feature = "anonymous_pipe", since = "1.87.0")]
#[derive(Debug)]
pub struct PipeWriter(pub(crate) imp::Pipe);

impl FromInner<imp::Pipe> for PipeReader {
    fn from_inner(inner: imp::Pipe) -> Self {
        Self(inner)
    }
}

impl IntoInner<imp::Pipe> for PipeReader {
    fn into_inner(self) -> imp::Pipe {
        self.0
    }
}

impl FromInner<imp::Pipe> for PipeWriter {
    fn from_inner(inner: imp::Pipe) -> Self {
        Self(inner)
    }
}

impl IntoInner<imp::Pipe> for PipeWriter {
    fn into_inner(self) -> imp::Pipe {
        self.0
    }
}

impl PipeReader {
    /// 创建一个新的 [`PipeReader`] 实例，它共享同一个底层文件描述。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// # fn main() -> std::io::Result<()> {
    /// use std::fs;
    /// use std::io::{pipe, Write};
    /// use std::process::Command;
    /// const NUM_SLOT: u8 = 2;
    /// const NUM_PROC: u8 = 5;
    /// const OUTPUT: &str = "work.txt";
    ///
    /// let mut jobs = vec![];
    /// let (reader, mut writer) = pipe()?;
    ///
    /// // 往管道里写入 NUM_SLOT 个字符。
    /// writer.write_all(&[b'|'; NUM_SLOT as usize])?;
    ///
    /// // 启动几个进程，它们从管道里读取一个字符，做一些工作，然后
    /// // 再写回管道。当管道为空时，这些进程会阻塞，所以只有
    /// // NUM_SLOT 个进程能在同一时刻工作。
    /// for _ in 0..NUM_PROC {
    ///     jobs.push(
    ///         Command::new("bash")
    ///             .args(["-c",
    ///                 &format!(
    ///                      "read -n 1\n\
    ///                       echo -n 'x' >> '{OUTPUT}'\n\
    ///                       echo -n '|'",
    ///                 ),
    ///             ])
    ///             .stdin(reader.try_clone()?)
    ///             .stdout(writer.try_clone()?)
    ///             .spawn()?,
    ///     );
    /// }
    ///
    /// // 等待所有任务完成。
    /// for mut job in jobs {
    ///     job.wait()?;
    /// }
    ///
    /// // 检查我们的工作成果并做清理。
    /// let xs = fs::read_to_string(OUTPUT)?;
    /// fs::remove_file(OUTPUT)?;
    /// assert_eq!(xs, "x".repeat(NUM_PROC.into()));
    /// # Ok(())
    /// # }
    /// ```
    #[stable(feature = "anonymous_pipe", since = "1.87.0")]
    pub fn try_clone(&self) -> io::Result<Self> {
        self.0.try_clone().map(Self)
    }
}

impl PipeWriter {
    /// 创建一个新的 [`PipeWriter`] 实例，它共享同一个底层文件描述。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// # fn main() -> std::io::Result<()> {
    /// use std::process::Command;
    /// use std::io::{pipe, Read};
    /// let (mut reader, writer) = pipe()?;
    ///
    /// // 启动一个往 stdout（标准输出）和 stderr（标准错误）写入的进程。
    /// let mut peer = Command::new("bash")
    ///     .args([
    ///         "-c",
    ///         "echo -n foo\n\
    ///          echo -n bar >&2"
    ///     ])
    ///     .stdout(writer.try_clone()?)
    ///     .stderr(writer)
    ///     .spawn()?;
    ///
    /// // 读取并检查结果。
    /// let mut msg = String::new();
    /// reader.read_to_string(&mut msg)?;
    /// assert_eq!(&msg, "foobar");
    ///
    /// peer.wait()?;
    /// # Ok(())
    /// # }
    /// ```
    #[stable(feature = "anonymous_pipe", since = "1.87.0")]
    pub fn try_clone(&self) -> io::Result<Self> {
        self.0.try_clone().map(Self)
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl io::Read for &PipeReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
    fn read_vectored(&mut self, bufs: &mut [io::IoSliceMut<'_>]) -> io::Result<usize> {
        self.0.read_vectored(bufs)
    }
    #[inline]
    fn is_read_vectored(&self) -> bool {
        self.0.is_read_vectored()
    }
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        self.0.read_to_end(buf)
    }
    fn read_buf(&mut self, buf: io::BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.0.read_buf(buf)
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl io::Read for PipeReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
    fn read_vectored(&mut self, bufs: &mut [io::IoSliceMut<'_>]) -> io::Result<usize> {
        self.0.read_vectored(bufs)
    }
    #[inline]
    fn is_read_vectored(&self) -> bool {
        self.0.is_read_vectored()
    }
    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        self.0.read_to_end(buf)
    }
    fn read_buf(&mut self, buf: io::BorrowedCursor<'_, u8>) -> io::Result<()> {
        self.0.read_buf(buf)
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl io::Write for &PipeWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }
    #[inline]
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn write_vectored(&mut self, bufs: &[io::IoSlice<'_>]) -> io::Result<usize> {
        self.0.write_vectored(bufs)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        self.0.is_write_vectored()
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl io::Write for PipeWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }
    #[inline]
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
    fn write_vectored(&mut self, bufs: &[io::IoSlice<'_>]) -> io::Result<usize> {
        self.0.write_vectored(bufs)
    }
    #[inline]
    fn is_write_vectored(&self) -> bool {
        self.0.is_write_vectored()
    }
}
