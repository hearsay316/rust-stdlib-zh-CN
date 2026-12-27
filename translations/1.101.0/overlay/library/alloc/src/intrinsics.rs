//! 这些内在函数（intrinsic，由编译器直接实现的函数）不能移到 `core` 里，因为它们依赖 `alloc` 的类型。
#![unstable(feature = "liballoc_internals", issue = "none")]

use core::mem::MaybeUninit;

use crate::boxed::Box;

/// 把 `x` 写入 `b`。
///
/// 之所以需要它，是为了 `vec!`：这个宏不能多复制参数（否则调试版构建
/// 的性能会退化），必须完全写成一串链式调用、不使用 `let`（否则会破坏类型推断，也就是编译器自动判断类型的过程，比如
/// unsizing 强制转换（把固定大小的类型转成大小不固定的类型）时的推断），也不能用 `unsafe` 块，因为那样会把
/// 用户提供的 `$x` 也包进去。
#[rustc_intrinsic]
pub fn write_box_via_move<T>(b: Box<MaybeUninit<T>>, x: T) -> Box<MaybeUninit<T>>;
