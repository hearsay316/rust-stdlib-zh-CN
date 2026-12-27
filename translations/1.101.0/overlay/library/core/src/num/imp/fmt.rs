//! 浮点数格式化和整数格式化都会用到的共用工具。
#![doc(hidden)]
#![unstable(
    feature = "numfmt",
    reason = "internal routines only exposed for testing",
    issue = "none"
)]

/// 格式化后得到的各个部分。
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Part<'a> {
    /// 指定个数的数字 0。
    Zero(usize),
    /// 一个最多 5 位的普通数字。
    Num(u16),
    /// 对给定字节的原样复制。
    Copy(&'a [u8]),
}

impl<'a> Part<'a> {
    /// 返回给定部分的确切字节长度。
    pub fn len(&self) -> usize {
        match *self {
            Part::Zero(nzeroes) => nzeroes,
            Part::Num(v) => v.checked_ilog10().unwrap_or_default() as usize + 1,
            Part::Copy(buf) => buf.len(),
        }
    }

    /// 把一个部分写入调用者提供的缓冲区。
    /// 返回写入的字节数；如果缓冲区不够大，则返回 `None`。
    /// （这时缓冲区里可能已经留下一部分写了一半的内容；不要依赖这一点。）
    pub fn write(&self, out: &mut [u8]) -> Option<usize> {
        let len = self.len();
        if out.len() >= len {
            match *self {
                Part::Zero(nzeroes) => {
                    for c in &mut out[..nzeroes] {
                        *c = b'0';
                    }
                }
                Part::Num(mut v) => {
                    for c in out[..len].iter_mut().rev() {
                        *c = b'0' + (v % 10) as u8;
                        v /= 10;
                    }
                }
                Part::Copy(buf) => {
                    out[..buf.len()].copy_from_slice(buf);
                }
            }
            Some(len)
        } else {
            None
        }
    }
}

/// 格式化结果，包含一个或多个部分。
/// 可以把它写入字节缓冲区，或者转换成堆上分配的字符串。
#[allow(missing_debug_implementations)]
#[derive(Clone)]
pub struct Formatted<'a> {
    /// 表示符号的字节切片，可能是 `""`、`"-"` 或 `"+"`。
    pub sign: &'static str,
    /// 格式化后的各个部分，输出时排在符号和可选的补零之后。
    pub parts: &'a [Part<'a>],
}

impl<'a> Formatted<'a> {
    /// 返回合并后的格式化结果的字节长度。
    ///
    /// 如果实际长度更大，结果就停在 `usize::MAX`（饱和：到了最大值就不再增加）。
    ///
    /// 这一点在 16 位目标平台上是有实际意义的：在那里，指数形式的格式化可能超出
    /// `usize::MAX`，因为它要输出 `u16::MAX` 个结尾的零，再加上 `"1."` / `"e0"`。
    pub fn len(&self) -> usize {
        self.parts.iter().fold(self.sign.len(), |len, part| len.saturating_add(part.len()))
    }

    /// 把所有格式化后的部分写入调用者提供的缓冲区。
    /// 返回写入的字节数；如果缓冲区不够大，则返回 `None`。
    /// （这时缓冲区里可能已经留下一部分写了一半的内容；不要依赖这一点。）
    pub fn write(&self, out: &mut [u8]) -> Option<usize> {
        out.get_mut(..self.sign.len())?.copy_from_slice(self.sign.as_bytes());

        let mut written = self.sign.len();
        for part in self.parts {
            let len = part.write(&mut out[written..])?;
            written += len;
        }
        Some(written)
    }
}
