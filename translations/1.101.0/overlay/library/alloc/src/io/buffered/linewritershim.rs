use core::slice::memchr;

use crate::io::{self, BufWriter, IoSlice, Write};

/// 用来实现按行缓冲（攒够一行就写出去）这一写入逻辑的私有辅助结构体。
///
/// 这个垫片（shim，夹在中间起转接作用的一层）会临时包装一个 BufWriter，并利用它的内部实现
/// 来实现一个按行缓冲的写入器（具体做法是使用它内部的一些
/// 方法，比如 write_to_buf 和 flush_buf）。用这种方法，可以造出一个更高效的抽象，
/// 它胜过那种只能访问
/// `write` 和 `flush` 的做法，而且不必多余地重复 BufWriter 的许多实现细节。
/// 这也让已有的
/// `BufWriters` 可以临时带上按行缓冲的逻辑；正是靠这一点，
/// Stdout 才能在按行缓冲和按块缓冲（攒满一大块才写出去）两种模式之间来回切换。
#[derive(Debug)]
pub(super) struct LineWriterShim<'a, W: ?Sized + Write> {
    buffer: &'a mut BufWriter<W>,
}

impl<'a, W: ?Sized + Write> LineWriterShim<'a, W> {
    pub(super) fn new(buffer: &'a mut BufWriter<W>) -> Self {
        Self { buffer }
    }

    /// 获取内部写入器的引用（也就是被
    /// BufWriter 包装的那个写入器）。
    fn inner(&self) -> &W {
        self.buffer.get_ref()
    }

    /// 获取内部写入器的可变引用（也就是被
    /// BufWriter 包装的那个写入器）。使用这个写入器要小心，因为对它的写入
    /// 会绕过缓冲区。
    fn inner_mut(&mut self) -> &mut W {
        self.buffer.get_mut()
    }

    /// 获取当前缓冲在 self.buffer 里的内容
    fn buffered(&self) -> &[u8] {
        self.buffer.buffer()
    }

    /// 当且仅当最后一个字节是换行符时，才刷出缓冲区
    /// （这表示之前有一次写入只成功了一部分，而我们
    /// 想先重试把缓冲着的这一行刷出去，再继续后面的
    /// 写入）。
    fn flush_if_completed_line(&mut self) -> io::Result<()> {
        match self.buffered().last().copied() {
            Some(b'\n') => self.buffer.flush_buf(),
            _ => Ok(()),
        }
    }

    /// 按行缓冲的分散写入（vectored，一次性把多个缓冲区的数据一起写出），作用于一个已经限制好上限的缓冲区列表。
    ///
    /// 调用者负责把 `bufs` 裁剪成它愿意扫描的那段开头部分
    /// （见 `MAX_BUFS_TO_SCAN`）。这个方法只会写出或者缓冲一部分字节，这些字节
    /// 全都来自 `bufs`，所以它可能埋藏在
    /// `BufWriter` 里的换行符，都是它自己扫描过的 —— 调用者
    /// 因为超过上限而丢掉的缓冲区，永远不可能卡在缓冲区里。返回值里没有
    /// 算进去的字节，会留给下一次调用处理。
    fn write_vectored_scanned(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        // Find the buffer containing the last newline.
        let last_newline_buf_idx = bufs
            .iter()
            .enumerate()
            .rev()
            .find_map(|(i, buf)| memchr::memchr(b'\n', buf).map(|_| i));

        // If there are no new newlines (that is, if this write is less than
        // one line), just do a regular buffered write.
        let last_newline_buf_idx = match last_newline_buf_idx {
            None => {
                self.flush_if_completed_line()?;
                return self.buffer.write_vectored(bufs);
            }
            Some(i) => i,
        };

        // Flush existing content to prepare for our write.
        self.buffer.flush_buf()?;

        // This is what we're going to try to write directly to the inner
        // writer. The rest will be buffered, if nothing goes wrong.
        let (lines, tail) = bufs.split_at(last_newline_buf_idx + 1);

        // Write `lines` directly to the inner writer. In keeping with the
        // `write` convention, make at most one attempt to add new (unbuffered)
        // data. Because this write doesn't touch the BufWriter state directly,
        // and the buffer is known to be empty, we don't need to worry about
        // self.panicked here.
        let flushed = self.inner_mut().write_vectored(lines)?;

        // If inner returns Ok(0), propagate that to the caller without
        // doing additional buffering; otherwise we're just guaranteeing
        // an "ErrorKind::WriteZero" later.
        if flushed == 0 {
            return Ok(0);
        }

        // Don't try to reconstruct the exact amount written; just bail
        // in the event of a partial write.
        let mut lines_len: usize = 0;
        for buf in lines {
            // With overlapping/duplicate slices the total length may in theory
            // exceed usize::MAX
            lines_len = lines_len.saturating_add(buf.len());
            if flushed < lines_len {
                return Ok(flushed);
            }
        }

        // Now that the write has succeeded, buffer the rest (or as much of the
        // rest as possible). `tail` is the part of the scanned prefix after the
        // last newline, so it cannot contain a newline of its own.
        let buffered: usize = tail
            .iter()
            .filter(|buf| !buf.is_empty())
            .map(|buf| self.buffer.write_to_buf(buf))
            .take_while(|&n| n > 0)
            .sum();

        Ok(flushed + buffered)
    }
}

impl<'a, W: ?Sized + Write> Write for LineWriterShim<'a, W> {
    /// 按行缓冲的方式，把一些数据写进这个 BufWriter。
    ///
    /// 这意味着，如果数据里有换行符，那么直到最后一个换行符为止
    /// 的数据会直接送给底层写入器，而它
    /// 之后的数据会被缓冲起来。返回写入的字节数。
    ///
    /// 这个函数按“尽力而为”（不保证一次全部写完）的方式工作；为了遵守
    /// `Write::write` 的惯例，它最多只尝试一次，把
    /// 新数据写到底层写入器。如果这次写入只报告了部分
    /// 成功，剩下的数据会被缓冲起来。
    ///
    /// 因为这个函数会尝试把已经完整的行送到底层
    /// 写入器，所以如果现有缓冲区以换行符结尾，它也会把缓冲区刷出去，
    /// 即使新来的数据里不含任何换行符。
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let newline_idx = match memchr::memrchr(b'\n', buf) {
            // If there are no new newlines (that is, if this write is less than
            // one line), just do a regular buffered write (which may flush if
            // we exceed the inner buffer's size)
            None => {
                self.flush_if_completed_line()?;
                return self.buffer.write(buf);
            }
            // Otherwise, arrange for the lines to be written directly to the
            // inner writer.
            Some(newline_idx) => newline_idx + 1,
        };

        // Flush existing content to prepare for our write. We have to do this
        // before attempting to write `buf` in order to maintain consistency;
        // if we add `buf` to the buffer then try to flush it all at once,
        // we're obligated to return Ok(), which would mean suppressing any
        // errors that occur during flush.
        self.buffer.flush_buf()?;

        // This is what we're going to try to write directly to the inner
        // writer. The rest will be buffered, if nothing goes wrong.
        let lines = &buf[..newline_idx];

        // Write `lines` directly to the inner writer. In keeping with the
        // `write` convention, make at most one attempt to add new (unbuffered)
        // data. Because this write doesn't touch the BufWriter state directly,
        // and the buffer is known to be empty, we don't need to worry about
        // self.buffer.panicked here.
        let flushed = self.inner_mut().write(lines)?;

        // If buffer returns Ok(0), propagate that to the caller without
        // doing additional buffering; otherwise we're just guaranteeing
        // an "ErrorKind::WriteZero" later.
        if flushed == 0 {
            return Ok(0);
        }

        // Now that the write has succeeded, buffer the rest (or as much of
        // the rest as possible). If there were any unwritten newlines, we
        // only buffer out to the last unwritten newline that fits in the
        // buffer; this helps prevent flushing partial lines on subsequent
        // calls to LineWriterShim::write.

        // Handle the cases in order of most-common to least-common, under
        // the presumption that most writes succeed in totality, and that most
        // writes are smaller than the buffer.
        // - Is this a partial line (ie, no newlines left in the unwritten tail)
        // - If not, does the data out to the last unwritten newline fit in
        //   the buffer?
        // - If not, scan for the last newline that *does* fit in the buffer
        let tail = if flushed >= newline_idx {
            let tail = &buf[flushed..];
            // Avoid unnecessary short writes by not splitting the remaining
            // bytes if they're larger than the buffer.
            // They can be written in full by the next call to write.
            if tail.len() >= self.buffer.capacity() {
                return Ok(flushed);
            }
            tail
        } else if newline_idx - flushed <= self.buffer.capacity() {
            &buf[flushed..newline_idx]
        } else {
            let scan_area = &buf[flushed..];
            let scan_area = &scan_area[..self.buffer.capacity()];
            match memchr::memrchr(b'\n', scan_area) {
                Some(newline_idx) => &scan_area[..newline_idx + 1],
                None => scan_area,
            }
        };

        let buffered = self.buffer.write_to_buf(tail);
        Ok(flushed + buffered)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.buffer.flush()
    }

    /// 按行缓冲的方式，把一些分散的数据（vectored，一次涉及多个缓冲区）写进这个 BufWriter。
    ///
    /// 这意味着，如果数据里有换行符，那么直到
    /// 包含最后一个换行符的那个缓冲区为止（含该缓冲区）的数据，会直接送给
    /// 内部写入器，而在这之后的数据会被缓冲起来。返回写入
    /// 的字节数。
    ///
    /// 这个函数按“尽力而为”（不保证一次全部写完）的方式工作；为了遵守
    /// `Write::write` 的惯例，它最多只尝试一次，把
    /// 新数据写到底层写入器。
    ///
    /// 因为这个函数会尝试把已经完整的行送到底层
    /// 写入器，所以如果现有缓冲区里含有
    /// 换行符，它也会把缓冲区刷出去。
    ///
    /// 因为在一个 `IoSlice`（一段缓冲数据的引用）数组里逐段梳理可能有点绕，
    /// 这个方法与 write 的不同之处如下：
    ///
    /// - 它会尝试把所有缓冲区（直到并
    ///   包括含有最后一个换行符的那个）的全部内容写出去。这意味着它
    ///   可能会尝试写出一个不完整的行，因为那个缓冲区在换行符之后
    ///   还有数据。
    /// - 如果写入只报告了部分成功，它不会试图
    ///   找出已写字节的确切位置并把剩下的缓冲起来。
    ///
    /// 如果底层写入器不支持分散写入（vectored writing，一次写入多个缓冲区），我们就改为
    /// 只用 `write` 写出第一个非空的缓冲区。这样，我们
    /// 既能得到更细致地处理不完整行的好处，又不会在效率上
    /// 有任何损失。
    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        // If there's no specialized behavior for write_vectored, just use
        // write. This has the benefit of more granular partial-line handling.
        if !self.is_write_vectored() {
            return match bufs.iter().find(|buf| !buf.is_empty()) {
                Some(buf) => self.write(buf),
                None => Ok(0),
            };
        }

        // Only scan (and operate on) the first MAX_BUFS_TO_SCAN slices. The cap
        // is what keeps write_all_vectored() from going quadratic when callers
        // pass many newline-free slices -- without it, every iteration of the
        // outer loop rescans every remaining buffer. 1024 is a portable,
        // generous upper bound: it is the value of UIO_MAXIOV / IOV_MAX on
        // Linux and the BSDs (and the hardcoded cap in
        // sys::net::connection::socket::solid), so on those platforms it also
        // lines up with the most a single writev() can retire. On platforms
        // whose syscall cap is smaller (POSIX requires only 16) or that have no
        // cap at all (Windows), the constant still serves its primary purpose
        // of bounding scan work.
        //
        // Everything past the cap is left untouched for the next call; the
        // outer loop in write_all_vectored() makes forward progress via the
        // short return value, and correctness is preserved everywhere. We hand
        // the capped prefix to a helper so the rest of the logic can only ever
        // see -- and therefore only ever write or buffer -- buffers we have
        // actually scanned for newlines.
        const MAX_BUFS_TO_SCAN: usize = 1024;
        let skip = bufs.iter().take_while(|b| b.is_empty()).count();
        let bufs = &bufs[skip..];
        self.write_vectored_scanned(&bufs[..bufs.len().min(MAX_BUFS_TO_SCAN)])
    }

    fn is_write_vectored(&self) -> bool {
        self.inner().is_write_vectored()
    }

    /// 按行缓冲的方式，把一些数据写进这个 BufWriter。
    ///
    /// 这意味着，如果数据里有换行符，那么直到最后一个换行符为止
    /// 的数据会直接送给底层写入器，而它之后的数据
    /// 会被缓冲起来。
    ///
    /// 因为这个函数会尝试把已经完整的行送到底层
    /// 写入器，所以如果现有缓冲区里含有
    /// 换行符，它也会把缓冲区刷出去，即使新来的数据里不含任何换行符。
    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        match memchr::memrchr(b'\n', buf) {
            // If there are no new newlines (that is, if this write is less than
            // one line), just do a regular buffered write (which may flush if
            // we exceed the inner buffer's size)
            None => {
                self.flush_if_completed_line()?;
                self.buffer.write_all(buf)
            }
            Some(newline_idx) => {
                let (lines, tail) = buf.split_at(newline_idx + 1);

                if self.buffered().is_empty() {
                    self.inner_mut().write_all(lines)?;
                } else {
                    // If there is any buffered data, we add the incoming lines
                    // to that buffer before flushing, which saves us at least
                    // one write call. We can't really do this with `write`,
                    // since we can't do this *and* not suppress errors *and*
                    // report a consistent state to the caller in a return
                    // value, but here in write_all it's fine.
                    self.buffer.write_all(lines)?;
                    self.buffer.flush_buf()?;
                }

                self.buffer.write_all(tail)
            }
        }
    }
}
