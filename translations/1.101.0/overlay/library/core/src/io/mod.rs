//! 核心 I/O（输入/输出）功能用到的 trait（特征，规定类型需提供哪些能力的约定）、辅助工具和类型定义。

mod borrowed_buf;
mod cursor;
mod error;
mod impls;
mod io_slice;
#[unstable(feature = "core_io", issue = "154046")]
pub mod prelude;
mod seek;
mod size_hint;
mod util;
mod write;

#[unstable(feature = "core_io_borrowed_buf", issue = "117693")]
pub use self::borrowed_buf::{BorrowedBuf, BorrowedCursor};
#[unstable(feature = "raw_os_error_ty", issue = "107792")]
pub use self::error::RawOsError;
#[unstable(feature = "io_const_error_internals", issue = "none")]
pub use self::error::SimpleMessage;
#[unstable(feature = "io_const_error", issue = "133448")]
pub use self::error::const_error;
#[unstable(feature = "core_io", issue = "154046")]
pub use self::{
    cursor::Cursor,
    error::{Error, ErrorKind, Result},
    io_slice::{IoSlice, IoSliceMut},
    seek::{Seek, SeekFrom},
    util::{Chain, Empty, Repeat, Sink, Take, empty, repeat, sink},
    write::Write,
};
#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub use self::{
    cursor::{
        WriteThroughCursor, slice_write, slice_write_all, slice_write_all_vectored,
        slice_write_vectored,
    },
    error::{Custom, CustomOwner, OsFunctions},
    seek::stream_len_default,
    size_hint::SizeHint,
    util::{chain, take},
    write::default_write_vectored,
};

/// 标记某个类型 `T`：像 [`Seek`]、[`Write`] 这样的 IO trait，也可以
/// 自动为 [`Arc`][arc] 这类句柄类型实现。
///
/// 只有满足下面这个条件的类型才应该实现这个 trait：`<&T as Trait>::method(&mut &value, ..)`
/// 的效果必须和 `<T as Trait>::method(&mut value, ..)` 完全相同。
///
/// [`File`][file] 能通过这项检查，因为对 `&File` 和 `File` 做的操作，影响的是
/// 同一个底层文件。
/// `[u8]` 通不过，因为对 `&mut &[u8]` 做的任何修改都只会作用在一个临时值上，
/// 方法调用结束后就丢失了。
///
// FIXME(#74481): Hard-links required to link from `core` to `std`
/// [file]: ../../std/fs/struct.File.html
/// [arc]: ../../alloc/sync/struct.Arc.html
/// [`Write`]: crate::io::Write
/// [`Seek`]: crate::io::Seek
#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub trait IoHandle {}
