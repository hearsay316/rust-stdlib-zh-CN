//! 这个模块里是一些特化（specialization），它们能把 `io::copy()` 操作卸载给更高效的系统调用，这些操作的对象是下面这些文件描述符
//! 类型（`File`、`TcpStream` 等），比起 `read(2)` 和 `write(2)` 更高效。
//!
//! 特化只应用于完全由标准库拥有的类型，这样用户代码就观察不到
//! `Read` 和 `Write` 这两个 trait 其实没有被使用。
//!
//! 由于一次复制操作涉及读和写两侧，每一侧都可能由不同的类型组成，
//! 而且还可能带有泛型包装器（例如 `Take`、`BufReader`），所以针对
//! 所有可能的组合去特化同一个方法并不现实。
//!
//! 作为替代，读方和写方分别由 `CopyRead` 和 `CopyWrite` 这两个特化
//! trait 来处理，然后再由 `Copier::copy` 方法针对它们进行特化。
//!
//! `Copier` 使用这些特化 trait 来取出底层的文件描述符，
//! 以及包装类型所带来的额外前提条件和限制。
//!
//! 一旦它拿到了所有必要的部分，并把各个包装类型带到了一个
//! 可以被安全绕过的状态，它就会尝试使用 `copy_file_range(2)`、
//! `sendfile(2)` 或 `splice(2)` 系统调用在文件描述符之间直接搬运数据。
//! 由于这些系统调用有一些无法事先完全检查的要求，它会
//! （在提示的指引下）一个接一个地尝试使用它们，弄清楚哪一个可行；
//! 如果没有一个可行，就退回到通用的读写复制循环。
//! 一旦为某一对文件描述符找到了可行的系统调用，就会在循环里反复调用它，
//! 直到复制操作完成。
//!
//! 使用这些系统调用的优点：
//!
//! * 上下文切换更少，因为读和写被合并成了一次系统调用，
//!   每次系统调用传输的字节更多。这带来了更高的吞吐量
//!   和更少的 CPU 周期，至少对于大到足以摊销最初探测开销的传输来说是如此。
//! * `copy_file_range` 在写时复制（CoW）文件系统上会创建 reflink 副本，因此移动的数据更少，
//!   占用的磁盘空间也更少
//! * `sendfile` 和 `splice` 在某些情况下可以执行零拷贝 I/O，而
//!   朴素的复制循环则会让每一个字节都经过 CPU。
//!
//! 缺点：
//!
//! * 小于默认缓冲区大小的复制操作，在某些情况下（尤其是在
//!   旧内核上）会比朴素做法引发更多的系统调用。正如上面提到的，
//!   系统调用的选择会参考提示信息来尽量减少这种可能性，但这些提示并不完美。
//! * 优化只对标准库的类型生效。如果用户添加了自定义的包装类型，比如为了报告
//!   进度，就可能会遇到性能骤降。
//! * 复杂度

#[cfg(not(any(all(target_os = "linux", target_env = "gnu"), target_os = "hurd")))]
use libc::sendfile as sendfile64;
#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_os = "hurd"))]
use libc::sendfile64;
use libc::{EBADF, EINVAL, ENOSYS, EOPNOTSUPP, EOVERFLOW, EPERM, EXDEV};

use crate::cmp::min;
use crate::fs::{File, Metadata};
use crate::io::{
    self, BufRead, BufReader, BufWriter, CopyState, Error, PipeReader, PipeWriter, Read, Result,
    StderrLock, StdinLock, StdoutLock, Take, Write,
};
use crate::mem::ManuallyDrop;
use crate::net::TcpStream;
use crate::os::unix::fs::FileTypeExt;
use crate::os::unix::io::{AsRawFd, FromRawFd, RawFd};
use crate::os::unix::net::UnixStream;
use crate::process::{ChildStderr, ChildStdin, ChildStdout};
use crate::ptr;
use crate::sync::atomic::{Atomic, AtomicBool, AtomicU8, Ordering};
use crate::sys::cvt;
use crate::sys::fs::CachedFileMetadata;
use crate::sys::weak::syscall;

#[cfg(test)]
mod tests;

#[doc(hidden)]
#[unstable(feature = "io_copy_internals", reason = "implementation detail", issue = "none")]
impl io::SpecCopy for File {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(read: &mut R, write: &mut W) -> Result<CopyState> {
        SpecCopy::copy(Copier { read, write })
    }
}

#[doc(hidden)]
#[unstable(feature = "io_copy_internals", reason = "implementation detail", issue = "none")]
impl io::SpecCopy for &File {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(read: &mut R, write: &mut W) -> Result<CopyState> {
        SpecCopy::copy(Copier { read, write })
    }
}

#[doc(hidden)]
#[unstable(feature = "io_copy_internals", reason = "implementation detail", issue = "none")]
impl io::SpecCopy for TcpStream {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(read: &mut R, write: &mut W) -> Result<CopyState> {
        SpecCopy::copy(Copier { read, write })
    }
}

#[doc(hidden)]
#[unstable(feature = "io_copy_internals", reason = "implementation detail", issue = "none")]
impl io::SpecCopy for &TcpStream {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(read: &mut R, write: &mut W) -> Result<CopyState> {
        SpecCopy::copy(Copier { read, write })
    }
}

#[doc(hidden)]
#[unstable(feature = "io_copy_internals", reason = "implementation detail", issue = "none")]
impl io::SpecCopy for UnixStream {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(read: &mut R, write: &mut W) -> Result<CopyState> {
        SpecCopy::copy(Copier { read, write })
    }
}

#[doc(hidden)]
#[unstable(feature = "io_copy_internals", reason = "implementation detail", issue = "none")]
impl io::SpecCopy for &UnixStream {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(read: &mut R, write: &mut W) -> Result<CopyState> {
        SpecCopy::copy(Copier { read, write })
    }
}

#[doc(hidden)]
#[unstable(feature = "io_copy_internals", reason = "implementation detail", issue = "none")]
impl io::SpecCopy for PipeReader {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(read: &mut R, write: &mut W) -> Result<CopyState> {
        SpecCopy::copy(Copier { read, write })
    }
}

#[doc(hidden)]
#[unstable(feature = "io_copy_internals", reason = "implementation detail", issue = "none")]
impl io::SpecCopy for &PipeReader {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(read: &mut R, write: &mut W) -> Result<CopyState> {
        SpecCopy::copy(Copier { read, write })
    }
}

#[doc(hidden)]
#[unstable(feature = "io_copy_internals", reason = "implementation detail", issue = "none")]
impl io::SpecCopy for ChildStdout {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(read: &mut R, write: &mut W) -> Result<CopyState> {
        SpecCopy::copy(Copier { read, write })
    }
}

#[doc(hidden)]
#[unstable(feature = "io_copy_internals", reason = "implementation detail", issue = "none")]
impl io::SpecCopy for ChildStderr {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(read: &mut R, write: &mut W) -> Result<CopyState> {
        SpecCopy::copy(Copier { read, write })
    }
}

#[doc(hidden)]
#[unstable(feature = "io_copy_internals", reason = "implementation detail", issue = "none")]
impl io::SpecCopy for StdinLock<'_> {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(read: &mut R, write: &mut W) -> Result<CopyState> {
        SpecCopy::copy(Copier { read, write })
    }
}

impl io::SpecCopy for CachedFileMetadata {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(read: &mut R, write: &mut W) -> Result<CopyState> {
        SpecCopy::copy(Copier { read, write })
    }
}

/// 这个类型表示两种东西之一：根据来源类型推断出来的 `RawFd` 的 `FileType`，
/// 或者实际的元数据
///
/// 这个类型上的方法只提供提示，由于有 `AsRawFd` 和 `FromRawFd`，推断出来的
/// 类型可能是错的。
enum FdMeta {
    Metadata(Metadata),
    Socket,
    Pipe,
    /// 我们没有任何元数据，因为 stat 系统调用失败了
    NoneObtained,
}

#[derive(PartialEq)]
enum FdHandle {
    Input,
    Output,
}

impl FdMeta {
    fn maybe_fifo(&self) -> bool {
        match self {
            FdMeta::Metadata(meta) => meta.file_type().is_fifo(),
            FdMeta::Socket => false,
            FdMeta::Pipe => true,
            FdMeta::NoneObtained => true,
        }
    }

    fn potential_sendfile_source(&self) -> bool {
        match self {
            // procfs erroneously shows 0 length on non-empty readable files.
            // and if a file is truly empty then a `read` syscall will determine that and skip the write syscall
            // thus there would be benefit from attempting sendfile
            FdMeta::Metadata(meta)
                if meta.file_type().is_file() && meta.len() > 0
                    || meta.file_type().is_block_device() =>
            {
                true
            }
            _ => false,
        }
    }

    fn copy_file_range_candidate(&self, f: FdHandle) -> bool {
        match self {
            // copy_file_range will fail on empty procfs files. `read` can determine whether EOF has been reached
            // without extra cost and skip the write, thus there is no benefit in attempting copy_file_range
            FdMeta::Metadata(meta) if f == FdHandle::Input && meta.is_file() && meta.len() > 0 => {
                true
            }
            FdMeta::Metadata(meta) if f == FdHandle::Output && meta.is_file() => true,
            _ => false,
        }
    }
}

/// 在下面两种情况下返回 true：在 sendfile/splice 调用之后对来源所做的修改不会
/// 在接收方变得可见；或者来源已经明确选择了这种行为（例如把一个文件
/// 拼接到一个管道里，这时管道就是来源）。
///
/// 这会阻止“文件 -> 管道”和“文件 -> 套接字”的 splice/sendfile 优化，以维护
/// io::copy 的 Read/Write API 语义。
///
/// 注意：这并不是百分之百严密的，调用者可以用 RawFd 转换方法把一个
/// 普通文件变成一个 TcpSocket，而这里会不加检查地把它当作套接字。
fn safe_kernel_copy(source: &FdMeta, sink: &FdMeta) -> bool {
    match (source, sink) {
        // Data arriving from a socket is safe because the sender can't modify the socket buffer.
        // Data arriving from a pipe is safe(-ish) because either the sender *copied*
        // the bytes into the pipe OR explicitly performed an operation that enables zero-copy,
        // thus promising not to modify the data later.
        (FdMeta::Socket, _) => true,
        (FdMeta::Pipe, _) => true,
        (FdMeta::Metadata(meta), _)
            if meta.file_type().is_fifo() || meta.file_type().is_socket() =>
        {
            true
        }
        // Data going into non-pipes/non-sockets is safe because the "later changes may become visible" issue
        // only happens for pages sitting in send buffers or pipes.
        (_, FdMeta::Metadata(meta))
            if !meta.file_type().is_fifo() && !meta.file_type().is_socket() =>
        {
            true
        }
        _ => false,
    }
}

struct CopyParams(FdMeta, Option<RawFd>);

struct Copier<'a, 'b, R: Read + ?Sized, W: Write + ?Sized> {
    read: &'a mut R,
    write: &'b mut W,
}

trait SpecCopy {
    fn copy(self) -> Result<CopyState>;
}

impl<R: Read + ?Sized, W: Write + ?Sized> SpecCopy for Copier<'_, '_, R, W> {
    default fn copy(self) -> Result<CopyState> {
        Ok(CopyState::Fallback(0))
    }
}

impl<R: CopyRead, W: CopyWrite> SpecCopy for Copier<'_, '_, R, W> {
    fn copy(self) -> Result<CopyState> {
        let (reader, writer) = (self.read, self.write);
        let r_cfg = reader.properties();
        let w_cfg = writer.properties();

        // before direct operations on file descriptors ensure that all source and sink buffers are empty
        let mut flush = || -> Result<u64> {
            let bytes = reader.drain_to(writer, u64::MAX)?;
            // BufWriter buffered bytes have already been accounted for in earlier write() calls
            writer.flush()?;
            Ok(bytes)
        };

        let mut written = 0u64;

        if let (CopyParams(input_meta, Some(readfd)), CopyParams(output_meta, Some(writefd))) =
            (r_cfg, w_cfg)
        {
            written += flush()?;
            let max_write = reader.min_limit();

            if input_meta.copy_file_range_candidate(FdHandle::Input)
                && output_meta.copy_file_range_candidate(FdHandle::Output)
            {
                let result = copy_regular_files(readfd, writefd, max_write);
                result.update_take(reader);

                match result {
                    CopyResult::Ended(bytes_copied) => {
                        return Ok(CopyState::Ended(bytes_copied + written));
                    }
                    CopyResult::Error(e, _) => return Err(e),
                    CopyResult::Fallback(bytes) => written += bytes,
                }
            }

            // on modern kernels sendfile can copy from any mmapable type (some but not all regular files and block devices)
            // to any writable file descriptor. On older kernels the writer side can only be a socket.
            // So we just try and fallback if needed.
            // If current file offsets + write sizes overflow it may also fail, we do not try to fix that and instead
            // fall back to the generic copy loop.
            if input_meta.potential_sendfile_source() && safe_kernel_copy(&input_meta, &output_meta)
            {
                let result = sendfile_splice(SpliceMode::Sendfile, readfd, writefd, max_write);
                result.update_take(reader);

                match result {
                    CopyResult::Ended(bytes_copied) => {
                        return Ok(CopyState::Ended(bytes_copied + written));
                    }
                    CopyResult::Error(e, _) => return Err(e),
                    CopyResult::Fallback(bytes) => written += bytes,
                }
            }

            if (input_meta.maybe_fifo() || output_meta.maybe_fifo())
                && safe_kernel_copy(&input_meta, &output_meta)
            {
                let result = sendfile_splice(SpliceMode::Splice, readfd, writefd, max_write);
                result.update_take(reader);

                match result {
                    CopyResult::Ended(bytes_copied) => {
                        return Ok(CopyState::Ended(bytes_copied + written));
                    }
                    CopyResult::Error(e, _) => return Err(e),
                    CopyResult::Fallback(0) => { /* use the fallback below */ }
                    CopyResult::Fallback(_) => {
                        unreachable!("splice should not return > 0 bytes on the fallback path")
                    }
                }
            }
        }

        // fallback if none of the more specialized syscalls wants to work with these file descriptors
        Ok(CopyState::Fallback(written))
    }
}

#[rustc_specialization_trait]
trait CopyRead: Read {
    /// 含有缓冲区的实现（也就是 `BufReader`）必须把它们内部
    /// 缓冲区里的数据转移到 `writer` 里，直到缓冲区被清空，或者已经传输了 `limit` 个字节，
    /// 以先发生的为准。
    /// 如果存在嵌套的缓冲区，必须先把外层的缓冲区排空。
    ///
    /// 这是必要的，这样才能在绕过包装类型、直接操作底层文件描述符的同时
    /// 保持数据的顺序。
    fn drain_to<W: Write>(&mut self, _writer: &mut W, _limit: u64) -> Result<u64> {
        Ok(0)
    }

    /// 更新各个 `Take` 包装器，减去已经复制的字节数。
    fn taken(&mut self, _bytes: u64) {}

    /// 所有 `Take<_>` 包装器的限制中的最小值，否则为 `u64::MAX`。
    /// 这个方法没有考虑 `BufReader` 缓冲的数据，所以对于
    /// `Take<BufReader<Take<_>>>` 这种类型，它报告的限制会偏小。因此它的结果只有在
    /// 通过 `drain_to` 把缓冲区的数据排空之后才有效。
    fn min_limit(&self) -> u64 {
        u64::MAX
    }

    /// 取出文件描述符以及提示信息/元数据，必要时会穿过包装器层层转交。
    fn properties(&self) -> CopyParams;
}

#[rustc_specialization_trait]
trait CopyWrite: Write {
    /// 取出文件描述符以及提示信息/元数据，必要时会穿过包装器层层转交。
    fn properties(&self) -> CopyParams;
}

impl<T> CopyRead for &mut T
where
    T: CopyRead,
{
    fn drain_to<W: Write>(&mut self, writer: &mut W, limit: u64) -> Result<u64> {
        (**self).drain_to(writer, limit)
    }

    fn taken(&mut self, bytes: u64) {
        (**self).taken(bytes);
    }

    fn min_limit(&self) -> u64 {
        (**self).min_limit()
    }

    fn properties(&self) -> CopyParams {
        (**self).properties()
    }
}

impl<T> CopyWrite for &mut T
where
    T: CopyWrite,
{
    fn properties(&self) -> CopyParams {
        (**self).properties()
    }
}

impl CopyRead for File {
    fn properties(&self) -> CopyParams {
        CopyParams(fd_to_meta(self), Some(self.as_raw_fd()))
    }
}

impl CopyRead for &File {
    fn properties(&self) -> CopyParams {
        CopyParams(fd_to_meta(*self), Some(self.as_raw_fd()))
    }
}

impl CopyWrite for File {
    fn properties(&self) -> CopyParams {
        CopyParams(fd_to_meta(self), Some(self.as_raw_fd()))
    }
}

impl CopyWrite for &File {
    fn properties(&self) -> CopyParams {
        CopyParams(fd_to_meta(*self), Some(self.as_raw_fd()))
    }
}

impl CopyRead for TcpStream {
    fn properties(&self) -> CopyParams {
        // avoid the stat syscall since we can be fairly sure it's a socket
        CopyParams(FdMeta::Socket, Some(self.as_raw_fd()))
    }
}

impl CopyRead for &TcpStream {
    fn properties(&self) -> CopyParams {
        // avoid the stat syscall since we can be fairly sure it's a socket
        CopyParams(FdMeta::Socket, Some(self.as_raw_fd()))
    }
}

impl CopyWrite for TcpStream {
    fn properties(&self) -> CopyParams {
        // avoid the stat syscall since we can be fairly sure it's a socket
        CopyParams(FdMeta::Socket, Some(self.as_raw_fd()))
    }
}

impl CopyWrite for &TcpStream {
    fn properties(&self) -> CopyParams {
        // avoid the stat syscall since we can be fairly sure it's a socket
        CopyParams(FdMeta::Socket, Some(self.as_raw_fd()))
    }
}

impl CopyRead for UnixStream {
    fn properties(&self) -> CopyParams {
        // avoid the stat syscall since we can be fairly sure it's a socket
        CopyParams(FdMeta::Socket, Some(self.as_raw_fd()))
    }
}

impl CopyRead for &UnixStream {
    fn properties(&self) -> CopyParams {
        // avoid the stat syscall since we can be fairly sure it's a socket
        CopyParams(FdMeta::Socket, Some(self.as_raw_fd()))
    }
}

impl CopyWrite for UnixStream {
    fn properties(&self) -> CopyParams {
        // avoid the stat syscall since we can be fairly sure it's a socket
        CopyParams(FdMeta::Socket, Some(self.as_raw_fd()))
    }
}

impl CopyWrite for &UnixStream {
    fn properties(&self) -> CopyParams {
        // avoid the stat syscall since we can be fairly sure it's a socket
        CopyParams(FdMeta::Socket, Some(self.as_raw_fd()))
    }
}

impl CopyRead for PipeReader {
    fn properties(&self) -> CopyParams {
        CopyParams(FdMeta::Pipe, Some(self.as_raw_fd()))
    }
}

impl CopyRead for &PipeReader {
    fn properties(&self) -> CopyParams {
        CopyParams(FdMeta::Pipe, Some(self.as_raw_fd()))
    }
}

impl CopyWrite for PipeWriter {
    fn properties(&self) -> CopyParams {
        CopyParams(FdMeta::Pipe, Some(self.as_raw_fd()))
    }
}

impl CopyWrite for &PipeWriter {
    fn properties(&self) -> CopyParams {
        CopyParams(FdMeta::Pipe, Some(self.as_raw_fd()))
    }
}

impl CopyWrite for ChildStdin {
    fn properties(&self) -> CopyParams {
        CopyParams(FdMeta::Pipe, Some(self.as_raw_fd()))
    }
}

impl CopyRead for ChildStdout {
    fn properties(&self) -> CopyParams {
        CopyParams(FdMeta::Pipe, Some(self.as_raw_fd()))
    }
}

impl CopyRead for ChildStderr {
    fn properties(&self) -> CopyParams {
        CopyParams(FdMeta::Pipe, Some(self.as_raw_fd()))
    }
}

impl CopyRead for StdinLock<'_> {
    fn drain_to<W: Write>(&mut self, writer: &mut W, outer_limit: u64) -> Result<u64> {
        let buf_reader = self.as_mut_buf();
        let buf = buf_reader.buffer();
        let buf = &buf[0..min(buf.len(), outer_limit.try_into().unwrap_or(usize::MAX))];
        let bytes_drained = buf.len();
        writer.write_all(buf)?;
        buf_reader.consume(bytes_drained);

        Ok(bytes_drained as u64)
    }

    fn properties(&self) -> CopyParams {
        CopyParams(fd_to_meta(self), Some(self.as_raw_fd()))
    }
}

impl CopyWrite for StdoutLock<'_> {
    fn properties(&self) -> CopyParams {
        CopyParams(fd_to_meta(self), Some(self.as_raw_fd()))
    }
}

impl CopyWrite for StderrLock<'_> {
    fn properties(&self) -> CopyParams {
        CopyParams(fd_to_meta(self), Some(self.as_raw_fd()))
    }
}

impl<T: CopyRead> CopyRead for Take<T> {
    fn drain_to<W: Write>(&mut self, writer: &mut W, outer_limit: u64) -> Result<u64> {
        let local_limit = self.limit;
        let combined_limit = min(outer_limit, local_limit);
        let bytes_drained = self.get_mut().drain_to(writer, combined_limit)?;
        // This is *not* equivalent to `set_limit` which also resets the number
        // of bytes read so far.
        self.limit -= bytes_drained;

        Ok(bytes_drained)
    }

    fn taken(&mut self, bytes: u64) {
        // This is *not* equivalent to `set_limit` which also resets the number
        // of bytes read so far.
        self.limit -= bytes;
        self.get_mut().taken(bytes);
    }

    fn min_limit(&self) -> u64 {
        min(self.limit, self.get_ref().min_limit())
    }

    fn properties(&self) -> CopyParams {
        self.get_ref().properties()
    }
}

impl<T: ?Sized + CopyRead> CopyRead for BufReader<T> {
    fn drain_to<W: Write>(&mut self, writer: &mut W, outer_limit: u64) -> Result<u64> {
        let buf = self.buffer();
        let buf = &buf[0..min(buf.len(), outer_limit.try_into().unwrap_or(usize::MAX))];
        let bytes = buf.len();
        writer.write_all(buf)?;
        self.consume(bytes);

        let remaining = outer_limit - bytes as u64;

        // in case of nested bufreaders we also need to drain the ones closer to the source
        let inner_bytes = self.get_mut().drain_to(writer, remaining)?;

        Ok(bytes as u64 + inner_bytes)
    }

    fn taken(&mut self, bytes: u64) {
        self.get_mut().taken(bytes);
    }

    fn min_limit(&self) -> u64 {
        self.get_ref().min_limit()
    }

    fn properties(&self) -> CopyParams {
        self.get_ref().properties()
    }
}

impl<T: ?Sized + CopyWrite> CopyWrite for BufWriter<T> {
    fn properties(&self) -> CopyParams {
        self.get_ref().properties()
    }
}

impl CopyRead for CachedFileMetadata {
    fn properties(&self) -> CopyParams {
        CopyParams(FdMeta::Metadata(self.1.clone()), Some(self.0.as_raw_fd()))
    }
}

impl CopyWrite for CachedFileMetadata {
    fn properties(&self) -> CopyParams {
        CopyParams(FdMeta::Metadata(self.1.clone()), Some(self.0.as_raw_fd()))
    }
}

fn fd_to_meta<T: AsRawFd>(fd: &T) -> FdMeta {
    let fd = fd.as_raw_fd();
    let file: ManuallyDrop<File> = ManuallyDrop::new(unsafe { File::from_raw_fd(fd) });
    match file.metadata() {
        Ok(meta) => FdMeta::Metadata(meta),
        Err(_) => FdMeta::NoneObtained,
    }
}

enum CopyResult {
    Ended(u64),
    Error(Error, u64),
    Fallback(u64),
}

impl CopyResult {
    fn update_take(&self, reader: &mut impl CopyRead) {
        match *self {
            CopyResult::Fallback(bytes)
            | CopyResult::Ended(bytes)
            | CopyResult::Error(_, bytes) => reader.taken(bytes),
        }
    }
}

/// 无效的文件描述符。
///
/// 合法的文件描述符保证是正数（参见 `open()` 的手册页），
/// 而负值被用来表示错误。
/// 因此 -1 永远不会和某个合法的已打开文件重合。
const INVALID_FD: RawFd = -1;

/// Linux 特有的实现，它会尝试用 copy_file_range 来卸载（offload）复制工作。
/// 正如名字所说的，它只对普通文件有效。
///
/// 调用者必须处理好退回到通用复制循环的情况。
/// `Fallback` 可能表示已经写入了非零数量的字节
/// （如果某个文件的光标位置 +`max_len` 会超过 u64::MAX，也就是 `EOVERFLOW`）。
fn copy_regular_files(reader: RawFd, writer: RawFd, max_len: u64) -> CopyResult {
    use crate::cmp;

    const NOT_PROBED: u8 = 0;
    const UNAVAILABLE: u8 = 1;
    const AVAILABLE: u8 = 2;

    // Kernel prior to 4.5 don't have copy_file_range
    // We store the availability in a global to avoid unnecessary syscalls
    static HAS_COPY_FILE_RANGE: Atomic<u8> = AtomicU8::new(NOT_PROBED);

    let mut have_probed = match HAS_COPY_FILE_RANGE.load(Ordering::Relaxed) {
        NOT_PROBED => false,
        UNAVAILABLE => return CopyResult::Fallback(0),
        _ => true,
    };

    syscall!(
        fn copy_file_range(
            fd_in: libc::c_int,
            off_in: *mut libc::loff_t,
            fd_out: libc::c_int,
            off_out: *mut libc::loff_t,
            len: libc::size_t,
            flags: libc::c_uint,
        ) -> libc::ssize_t;
    );

    fn probe_copy_file_range_support() -> u8 {
        // In some cases, we cannot determine availability from the first
        // `copy_file_range` call. In this case, we probe with an invalid file
        // descriptor so that the results are easily interpretable.
        match unsafe {
            cvt(copy_file_range(INVALID_FD, ptr::null_mut(), INVALID_FD, ptr::null_mut(), 1, 0))
                .map_err(|e| e.raw_os_error())
        } {
            Err(Some(EPERM | ENOSYS)) => UNAVAILABLE,
            Err(Some(EBADF)) => AVAILABLE,
            Ok(_) => panic!("unexpected copy_file_range probe success"),
            // Treat other errors as the syscall
            // being unavailable.
            Err(_) => UNAVAILABLE,
        }
    }

    let mut written = 0u64;
    while written < max_len {
        let bytes_to_copy = cmp::min(max_len - written, usize::MAX as u64);
        // cap to 1GB chunks in case u64::MAX is passed as max_len and the file has a non-zero seek position
        // this allows us to copy large chunks without hitting EOVERFLOW,
        // unless someone sets a file offset close to u64::MAX - 1GB, in which case a fallback would be required
        let bytes_to_copy = cmp::min(bytes_to_copy as usize, 0x4000_0000usize);
        let copy_result = unsafe {
            // We actually don't have to adjust the offsets,
            // because copy_file_range adjusts the file offset automatically
            cvt(copy_file_range(reader, ptr::null_mut(), writer, ptr::null_mut(), bytes_to_copy, 0))
        };

        if !have_probed && copy_result.is_ok() {
            have_probed = true;
            HAS_COPY_FILE_RANGE.store(AVAILABLE, Ordering::Relaxed);
        }

        match copy_result {
            Ok(0) if written == 0 => {
                // fallback to work around several kernel bugs where copy_file_range will fail to
                // copy any bytes and return 0 instead of an error if
                // - reading virtual files from the proc filesystem which appear to have 0 size
                //   but are not empty. noted in coreutils to affect kernels at least up to 5.6.19.
                // - copying from an overlay filesystem in docker. reported to occur on fedora 32.
                return CopyResult::Fallback(0);
            }
            Ok(0) => return CopyResult::Ended(written), // reached EOF
            Ok(ret) => written += ret as u64,
            Err(err) => {
                return match err.raw_os_error() {
                    // when file offset + max_length > u64::MAX
                    Some(EOVERFLOW) => CopyResult::Fallback(written),
                    Some(raw_os_error @ (ENOSYS | EXDEV | EINVAL | EPERM | EOPNOTSUPP | EBADF))
                        if written == 0 =>
                    {
                        if !have_probed {
                            let available = if matches!(raw_os_error, ENOSYS | EOPNOTSUPP | EPERM) {
                                // EPERM can indicate seccomp filters or an
                                // immutable file. To distinguish these
                                // cases we probe with invalid file
                                // descriptors which should result in EBADF
                                // if the syscall is supported and EPERM or
                                // ENOSYS if it's not available.
                                //
                                // For EOPNOTSUPP, see below. In the case of
                                // ENOSYS, we try to cover for faulty FUSE
                                // drivers.
                                probe_copy_file_range_support()
                            } else {
                                AVAILABLE
                            };
                            HAS_COPY_FILE_RANGE.store(available, Ordering::Relaxed);
                        }

                        // Try fallback io::copy if either:
                        // - Kernel version is < 4.5 (ENOSYS¹)
                        // - Files are mounted on different fs (EXDEV)
                        // - copy_file_range is broken in various ways on RHEL/CentOS 7 (EOPNOTSUPP)
                        // - copy_file_range file is immutable or syscall is blocked by seccomp¹ (EPERM)
                        // - copy_file_range cannot be used with pipes or device nodes (EINVAL)
                        // - the writer fd was opened with O_APPEND (EBADF²)
                        // and no bytes were written successfully yet. (All these errnos should
                        // not be returned if something was already written, but they happen in
                        // the wild, see #91152.)
                        //
                        // ¹ these cases should be detected by the initial probe but we handle them here
                        //   anyway in case syscall interception changes during runtime
                        // ² actually invalid file descriptors would cause this too, but in that case
                        //   the fallback code path is expected to encounter the same error again
                        CopyResult::Fallback(0)
                    }
                    _ => CopyResult::Error(err, written),
                };
            }
        }
    }
    CopyResult::Ended(written)
}

#[derive(PartialEq)]
enum SpliceMode {
    Sendfile,
    Splice,
}

/// 在文件描述符之间执行 splice 或者 sendfile
/// 它*不会*退回到通用的复制循环。
fn sendfile_splice(mode: SpliceMode, reader: RawFd, writer: RawFd, len: u64) -> CopyResult {
    static HAS_SENDFILE: Atomic<bool> = AtomicBool::new(true);
    static HAS_SPLICE: Atomic<bool> = AtomicBool::new(true);

    // Android builds use feature level 14, but the libc wrapper for splice is
    // gated on feature level 21+, so we have to invoke the syscall directly.
    #[cfg(target_os = "android")]
    syscall!(
        fn splice(
            srcfd: libc::c_int,
            src_offset: *const i64,
            dstfd: libc::c_int,
            dst_offset: *const i64,
            len: libc::size_t,
            flags: libc::c_int,
        ) -> libc::ssize_t;
    );

    #[cfg(target_os = "linux")]
    use libc::splice;

    match mode {
        SpliceMode::Sendfile if !HAS_SENDFILE.load(Ordering::Relaxed) => {
            return CopyResult::Fallback(0);
        }
        SpliceMode::Splice if !HAS_SPLICE.load(Ordering::Relaxed) => {
            return CopyResult::Fallback(0);
        }
        _ => (),
    }

    let mut written = 0u64;
    while written < len {
        // according to its manpage that's the maximum size sendfile() will copy per invocation
        let chunk_size = crate::cmp::min(len - written, 0x7ffff000_u64) as usize;

        let result = match mode {
            SpliceMode::Sendfile => {
                cvt(unsafe { sendfile64(writer, reader, ptr::null_mut(), chunk_size) })
            }
            SpliceMode::Splice => cvt(unsafe {
                splice(reader, ptr::null_mut(), writer, ptr::null_mut(), chunk_size, 0)
            }),
        };

        match result {
            Ok(0) => break, // EOF
            Ok(ret) => written += ret as u64,
            Err(err) => {
                return match err.raw_os_error() {
                    Some(ENOSYS | EPERM) => {
                        // syscall not supported (ENOSYS)
                        // syscall is disallowed, e.g. by seccomp (EPERM)
                        match mode {
                            SpliceMode::Sendfile => HAS_SENDFILE.store(false, Ordering::Relaxed),
                            SpliceMode::Splice => HAS_SPLICE.store(false, Ordering::Relaxed),
                        }
                        assert_eq!(written, 0);
                        CopyResult::Fallback(0)
                    }
                    Some(EINVAL) => {
                        // splice/sendfile do not support this particular file descriptor (EINVAL)
                        assert_eq!(written, 0);
                        CopyResult::Fallback(0)
                    }
                    Some(os_err) if mode == SpliceMode::Sendfile && os_err == EOVERFLOW => {
                        CopyResult::Fallback(written)
                    }
                    _ => CopyResult::Error(err, written),
                };
            }
        }
    }
    CopyResult::Ended(written)
}
