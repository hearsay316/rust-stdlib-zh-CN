mod generic;
mod specialization;

use self::generic::generic_copy;
#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub use self::specialization::SpecCopy;
use self::specialization::SpecCopyInner;
use crate::io::{Read, Result, Write};

/// 作为[复制特化](SpecCopy)（specialization，针对特定类型用的专门实现）的一部分，用来说明复制了多少
/// 字节，以及复制是否已经完成。
///
/// * [`Ended(n)`](CopyState::Ended) 表示复制已经完成，总共搬动了
///   `n` 个字节。
/// * [`Fallback(n)`](CopyState::Fallback) 表示复制 _可能_ 尚未
///   完成，并且到目前为止已经用特化的方式复制了 `n` 个字节。
///   剩下的部分必须用后备实现（fallback，兜底用的通用做法）来复制。
///
/// 如果某个特定的 `Read` 与 `Write` 的组合没有实现专门的
/// 复制流程，专门的函数就会返回 `Fallback(0)`。
#[derive(Debug)]
#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub enum CopyState {
    Ended(u64),
    Fallback(u64),
}

/// 把一个读取器（reader，提供数据的一方）的全部内容复制到一个写入器（writer，接收数据的一方）中。
///
/// 这个函数会不断地从 `reader` 读取数据，然后
/// 以流式（边读边写，不用一次全部装进内存）的方式把它写进 `writer`，直到 `reader`
/// 返回 EOF（文件结束标记，表示没有更多数据了）。
///
/// 成功时，返回从
/// `reader` 复制到 `writer` 的总字节数。
///
/// 如果你想把一个文件的内容复制到另一个文件，并且你
/// 手头用的是文件系统路径，请看 [`fs::copy`] 函数。
///
// FIXME(#74481): Hard-links required to link from `alloc` to `std`
/// [`fs::copy`]: ../../std/fs/fn.copy.html
///
/// # <a id="errors"></a>错误
///
/// 只要有任何一次对 [`read`] 或
/// [`write`] 的调用返回错误，这个函数就会立即返回错误。所有 [`ErrorKind::Interrupted`] 都会
/// 由这个函数处理，并重试底层的操作。
///
/// [`read`]: Read::read
/// [`write`]: Write::write
/// [`ErrorKind::Interrupted`]: crate::io::ErrorKind::Interrupted
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::io;
///
/// fn main() -> io::Result<()> {
///     let mut reader: &[u8] = b"hello";
///     let mut writer: Vec<u8> = vec![];
///
///     io::copy(&mut reader, &mut writer)?;
///
///     assert_eq!(&b"hello"[..], &writer[..]);
///     Ok(())
/// }
/// ```
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// 在 Linux（包括 Android）上，这个函数会使用 `copy_file_range(2)`、
/// `sendfile(2)` 或 `splice(2)` 系统调用（syscall，请操作系统代做的请求），在文件
/// 描述符之间直接搬动数据（如果做得到的话）。
///
/// 注意，平台相关的行为将来可能会改变。
#[doc(alias = "copy_file_range", alias = "sendfile", alias = "splice")]
#[stable(feature = "rust1", since = "1.0.0")]
pub fn copy<R: ?Sized, W: ?Sized>(reader: &mut R, writer: &mut W) -> Result<u64>
where
    R: Read,
    W: Write,
{
    match SpecCopyInner::copy(reader, writer)? {
        CopyState::Ended(copied) => Ok(copied),
        CopyState::Fallback(copied) => {
            generic_copy(reader, writer).map(|additional| copied + additional)
        }
    }
}
