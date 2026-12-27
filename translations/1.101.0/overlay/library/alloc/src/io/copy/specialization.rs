//! 为 `io::copy` 提供特化（specialization，针对特定类型用的专门实现）。

use super::CopyState;
use crate::io::{BufReader, Read, Result, Take, Write};

pub(super) trait SpecCopyInner {
    /// `io::copy` 的一种实现，它可以依赖
    /// 由 `libstd` 提供的、针对特定平台的特化。
    fn copy<W: Write + ?Sized>(&mut self, writer: &mut W) -> Result<CopyState>;
}

impl<R: Read + ?Sized> SpecCopyInner for R {
    default fn copy<W: Write + ?Sized>(&mut self, _writer: &mut W) -> Result<CopyState> {
        Ok(CopyState::Fallback(0))
    }
}

impl<R: SpecCopy> SpecCopyInner for R {
    fn copy<W: Write + ?Sized>(&mut self, writer: &mut W) -> Result<CopyState> {
        <R as SpecCopy>::copy(self, writer)
    }
}

#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
#[rustc_specialization_trait]
pub trait SpecCopy: Read {
    /// 尝试用专门的
    /// 流程，从这个读取器把数据复制到给定的写入器。
    ///
    /// 注意，这个函数 _不_ 把 `self` 当作参数，而是
    /// 接收一个泛型（generic，能适用于多种类型）的 `Read` 类型 `R`。
    /// 这样，`Self` 类型就能为
    /// 任意 `Read` 与 `Write` 类型的组合提供特化的实现。
    /// 不过在实践中，`Self` 以及包装了 `Self` 的类型会作为
    /// `reader` 参数传进来。
    ///
    /// 在撰写本文时，`&mut R`、`Take<R>` 和 `BufReader<R>` 会
    /// 转交给 `R`，由它提供特化的复制实现。
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(
        _reader: &mut R,
        _writer: &mut W,
    ) -> Result<CopyState>;
}

impl<T> SpecCopy for &mut T
where
    T: SpecCopy,
{
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(
        reader: &mut R,
        writer: &mut W,
    ) -> Result<CopyState> {
        <T as SpecCopy>::copy(reader, writer)
    }
}

impl<T: SpecCopy> SpecCopy for Take<T> {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(
        reader: &mut R,
        writer: &mut W,
    ) -> Result<CopyState> {
        <T as SpecCopy>::copy(reader, writer)
    }
}

impl<T: ?Sized + SpecCopy> SpecCopy for BufReader<T> {
    fn copy<R: Read + ?Sized, W: Write + ?Sized>(
        reader: &mut R,
        writer: &mut W,
    ) -> Result<CopyState> {
        <T as SpecCopy>::copy(reader, writer)
    }
}
