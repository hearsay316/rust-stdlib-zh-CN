use core::mem::MaybeUninit;

#[cfg(not(no_global_oom_handling))]
use crate::collections::VecDeque;
use crate::io::{BorrowedBuf, BufReader, BufWriter, DEFAULT_BUF_SIZE, Read, Result, Write};
use crate::vec::Vec;
#[cfg_attr(
    no_global_oom_handling,
    expect(unused_imports, reason = "only required for VecDeque specialization")
)]
use crate::{alloc::Allocator, io::IoSlice};

/// `io::copy` 的“读写循环”实现（反复读一块、再写一块），运行在用户态（userspace，也就是在普通程序里，而不是在操作系统内核里）。当
/// 针对特定操作系统的复制卸载（copy offloading，把复制工作交给系统去做）特化版本不可用或不适用时，就使用它。
///
/// 这个函数能够根据
/// `reader` 和 `writer` 缓冲区的大小（如果它们有的话）做一点轻微的特化。
///
/// * 如果 `reader` 的缓冲区足够大（[`>=DEFAULT_BUF_SIZE`](DEFAULT_BUF_SIZE)），
///   _并且_ 它比 `writer` 的缓冲区更大，那么复制就由 `R` 来控制。
/// * 否则，复制就由 `writer` 来控制。
///
/// 目前，针对 `[u8]`、`Vec<u8>`、`VecDeque<u8>`、`BufReader<T>` 和 `BufWriter<T>`
/// 做了特化。
pub(super) fn generic_copy<R: ?Sized, W: ?Sized>(reader: &mut R, writer: &mut W) -> Result<u64>
where
    R: Read,
    W: Write,
{
    let read_priority = BufferedReaderSpec::buffer_priority(reader);
    let write_priority = BufferedWriterSpec::buffer_priority(writer);

    if read_priority >= DEFAULT_BUF_SIZE && read_priority >= write_priority {
        return BufferedReaderSpec::copy_to(reader, writer);
    }

    BufferedWriterSpec::copy_from(writer, reader)
}

/// [`generic_copy`] 用它来决定是使用 [`BufferedReaderSpec::copy_to`]
/// 还是 [`BufferedWriterSpec::copy_from`]。
type BufferPriority = usize;

/// 不带缓冲的读取器和写入器优先级最低。
const UNBUFFERED: BufferPriority = BufferPriority::MIN;

/// 整个内容都在自己手里的读取器和写入器优先级最高。
const IN_MEMORY: BufferPriority = BufferPriority::MAX;

/// 对 [`generic_copy`] 中读写循环的一种特化，它复用
/// [`BufReader`] 的内部缓冲区。如果没有缓冲区，那就应该改用写入器
/// 这一侧。
trait BufferedReaderSpec {
    fn buffer_priority(&self) -> BufferPriority;

    fn copy_to(&mut self, to: &mut (impl Write + ?Sized)) -> Result<u64>;
}

impl<T> BufferedReaderSpec for T
where
    Self: Read,
    T: ?Sized,
{
    #[inline]
    default fn buffer_priority(&self) -> BufferPriority {
        UNBUFFERED
    }

    default fn copy_to(&mut self, _to: &mut (impl Write + ?Sized)) -> Result<u64> {
        unreachable!("only called from specializations")
    }
}

impl BufferedReaderSpec for &[u8] {
    fn buffer_priority(&self) -> BufferPriority {
        IN_MEMORY
    }

    fn copy_to(&mut self, to: &mut (impl Write + ?Sized)) -> Result<u64> {
        let len = self.len();
        to.write_all(self)?;
        *self = &self[len..];
        Ok(len as u64)
    }
}

#[cfg(not(no_global_oom_handling))]
impl<A: Allocator> BufferedReaderSpec for VecDeque<u8, A> {
    fn buffer_priority(&self) -> BufferPriority {
        IN_MEMORY
    }

    fn copy_to(&mut self, to: &mut (impl Write + ?Sized)) -> Result<u64> {
        let len = self.len();
        let (front, back) = self.as_slices();
        let bufs = &mut [IoSlice::new(front), IoSlice::new(back)];
        to.write_all_vectored(bufs)?;
        self.clear();
        Ok(len as u64)
    }
}

impl<I> BufferedReaderSpec for BufReader<I>
where
    Self: Read,
    I: ?Sized,
{
    fn buffer_priority(&self) -> BufferPriority {
        self.capacity()
    }

    fn copy_to(&mut self, to: &mut (impl Write + ?Sized)) -> Result<u64> {
        let mut len = 0;

        loop {
            // Hack: this relies on `impl Read for BufReader` always calling fill_buf
            // if the buffer is empty, even for empty slices.
            // It can't be called directly here since specialization prevents us
            // from adding I: Read
            match self.read(&mut []) {
                Ok(_) => {}
                Err(e) if e.is_interrupted() => continue,
                Err(e) => return Err(e),
            }
            let buf = self.buffer();
            if self.buffer().is_empty() {
                return Ok(len);
            }

            // In case the writer side is a BufWriter then its write_all
            // implements an optimization that passes through large
            // buffers to the underlying writer. That code path is #[cold]
            // but we're still avoiding redundant memcopies when doing
            // a copy between buffered inputs and outputs.
            to.write_all(buf)?;
            len += buf.len() as u64;
            self.discard_buffer();
        }
    }
}

/// 对 `generic_copy` 中读写循环的一种特化，它要么使用
/// 栈上的缓冲区（放在函数调用栈上的临时内存），要么复用 [`BufWriter`] 的内部缓冲区。
trait BufferedWriterSpec: Write {
    fn buffer_priority(&self) -> BufferPriority;

    fn copy_from<R: Read + ?Sized>(&mut self, reader: &mut R) -> Result<u64>;
}

impl<W: Write + ?Sized> BufferedWriterSpec for W {
    #[inline]
    default fn buffer_priority(&self) -> BufferPriority {
        UNBUFFERED
    }

    default fn copy_from<R: Read + ?Sized>(&mut self, reader: &mut R) -> Result<u64> {
        // Unlike `BufferedReaderSpec::copy_to`, this _will_ be called as the fallback
        // when both the reader and writer provide no specialization.
        stack_buffer_copy(reader, self)
    }
}

impl<I: Write + ?Sized> BufferedWriterSpec for BufWriter<I> {
    fn buffer_priority(&self) -> BufferPriority {
        self.capacity()
    }

    fn copy_from<R: Read + ?Sized>(&mut self, reader: &mut R) -> Result<u64> {
        if self.capacity() < DEFAULT_BUF_SIZE {
            // Since neither this buffer nor the reader's buffer are large enough,
            // fall back to the unspecialized implementation.
            return stack_buffer_copy(reader, self);
        }

        let mut len = 0;
        let mut init = false;

        loop {
            let buf = self.buffer_mut();
            let mut read_buf: BorrowedBuf<'_, u8> = buf.spare_capacity_mut().into();

            if init {
                // SAFETY: `init` is only true after `reader` initializes
                // `read_buf`. See the comment about `flush_buf` below.
                unsafe { read_buf.set_init() };
            }

            if read_buf.capacity() >= DEFAULT_BUF_SIZE {
                let mut cursor = read_buf.unfilled();
                match reader.read_buf(cursor.reborrow()) {
                    Ok(()) => {
                        let bytes_read = cursor.written();

                        if bytes_read == 0 {
                            return Ok(len);
                        }

                        init = read_buf.is_init();
                        len += bytes_read as u64;

                        // SAFETY: BorrowedBuf guarantees all of its filled bytes are init
                        unsafe { buf.set_len(buf.len() + bytes_read) };

                        // Read again if the buffer still has enough capacity, as BufWriter itself would do
                        // This will occur if the reader returns short reads
                    }
                    Err(ref e) if e.is_interrupted() => {}
                    Err(e) => return Err(e),
                }
            } else {
                // SAFETY: `flush_buf` will not de-initialize any elements of
                // the spare capacity so we can remember `init` across this.
                self.flush_buf()?;
            }
        }
    }
}

impl BufferedWriterSpec for Vec<u8> {
    fn buffer_priority(&self) -> BufferPriority {
        self.capacity() - self.len()
    }

    fn copy_from<R: Read + ?Sized>(&mut self, reader: &mut R) -> Result<u64> {
        reader.read_to_end(self).map(|bytes| u64::try_from(bytes).expect("usize overflowed u64"))
    }
}

/// 用一个分配在栈上的缓冲区（一个固定大小的数组），把数据从 `reader` 复制到 `writer`。
fn stack_buffer_copy<R: Read + ?Sized, W: Write + ?Sized>(
    reader: &mut R,
    writer: &mut W,
) -> Result<u64> {
    let buf: &mut [_] = &mut [MaybeUninit::uninit(); DEFAULT_BUF_SIZE];
    let mut buf: BorrowedBuf<'_, u8> = buf.into();

    let mut len = 0;

    loop {
        match reader.read_buf(buf.unfilled()) {
            Ok(()) => {}
            Err(e) if e.is_interrupted() => continue,
            Err(e) => return Err(e),
        };

        if buf.filled().is_empty() {
            break;
        }

        len += buf.filled().len() as u64;
        writer.write_all(buf.filled())?;
        buf.clear();
    }

    Ok(len)
}
