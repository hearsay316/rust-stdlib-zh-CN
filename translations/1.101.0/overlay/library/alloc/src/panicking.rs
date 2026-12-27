#![doc(hidden)]
#![unstable(feature = "std_internals", issue = "none")]

use core::any::Any;
use core::fmt::Display;

use crate::boxed::Box;

/// 一个内部 trait，std 用它把数据从 std 传给 `panic_unwind` 和
/// 其他 panic 运行时（负责处理 panic 的那部分底层代码）。它不打算在近期稳定下来，请不要
/// 使用。
pub trait PanicPayload: Display {
    /// 完全取得里面内容的所有权。
    ///
    /// 调用这个方法之后，`self` 里只会留下一个占位用的默认值。
    /// 把这个方法调用两次，或者在调用它之后再调用 `get`，都是错误的。
    ///
    /// 这里以借用的方式传入参数，是因为 panic 运行时（`__rust_start_panic`）只会
    /// 拿到一个借来的 `dyn PanicPayload`。
    fn take_box(&mut self) -> Box<dyn Any + Send>;

    /// 只是借用一下里面的内容。
    fn get(&mut self) -> &(dyn Any + Send);

    /// 尝试把这些内容当作 `&str` 借出来，可以的话不做任何内存分配。
    fn as_str(&mut self) -> Option<&str> {
        None
    }
}
