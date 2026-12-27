#![unstable(feature = "maybe_dangling", issue = "118166")]

use crate::marker::StructuralPartialEq;
use crate::{mem, ptr};

/// 允许包起来的[引用][references]（指向某个值）和 [Box][boxes] 悬垂（仍指着已失效的位置）。
///
/// 也就是说，引用（或 `Box`）包在 `MaybeDangling` 里时，
/// 即使它在被 `MaybeDangling` 包住的复合类型的某个字段里（可以嵌套），
/// 也无须遵守指针别名规则（多个指针指向同一处时的限制），也无须能解引用（顺着指针访问值）。
///
/// 有时函数还在运行，它持有的值就可能变成悬垂的。这时这个类型就有用，
/// 尤其是在并发代码（几段任务交错运行的代码）里。下面是个有点荒唐的例子：
///
/// ```rust,no_run
/// # use std::alloc::{dealloc, Layout};
/// # use std::mem;
///
/// let mut boxed = Box::new(0_u32);
/// let ptr = Box::as_mut_ptr(&mut boxed);
///
/// // Safety: the pointer comes from a box and thus was allocated before; `box` is not used afterwards
/// unsafe { dealloc(ptr.cast(), Layout::new::<u32>()) };
///
/// mem::forget(boxed); // <-- this is UB!
/// ```
///
/// 虽然没有运行 `Box` 的析构函数（所以不会误把同一块内存释放两次），但这段
/// 代码仍有未定义行为（UB，也就是程序不再保证按预期运行）。因为把 `boxed` 移入 `forget` 时，程序会假定它满足有效性要求。
/// 可此时 `Box` 已经悬垂，于是触发了 UB。因此，那条讲安全性的注释说错了：
/// 调用 `forget` 时移走 `boxed` 变量，本身*就是*在使用它。
///
/// 可以用 `MaybeDangling` 修正这个问题：
///
// FIXME: remove `no_run` once the semantics are actually implemented
/// ```rust,no_run
/// #![feature(maybe_dangling)]
/// # use std::alloc::{dealloc, Layout};
/// # use std::mem::{self, MaybeDangling};
///
/// let mut boxed = MaybeDangling::new(Box::new(0_u32));
/// let ptr = Box::as_mut_ptr(boxed.as_mut());
///
/// // Safety: the pointer comes from a box and thus was allocated before; `box` is not used afterwards
/// unsafe { dealloc(ptr.cast(), Layout::new::<u32>()) };
///
/// mem::forget(boxed); // <-- this is OK!
/// ```
///
/// 注意，其中的位模式（内存里的那串二进制位）对被包起来的类型仍须有效。也就是说，[引用][references]
/// （和 [Box][boxes]）仍须对齐（地址符合类型要求），也不能是空指针。
///
/// 还要注意：安全代码仍可以假定 `MaybeDangling` 里的值
/// **没有**悬垂。像 [`as_ref`] 和 [`into_inner`] 这样的函数都是安全函数。因此不能把
/// 装在 `MaybeDangling` 里的悬垂引用返回给安全代码。不过，
/// 可以把这种值安全地留在自己的代码内部。没有这个类型，
/// 就做不到这一点。别的类型也可以借它达到同样的效果；例如，
/// [`ManuallyDrop`] 将使用 `MaybeDangling`。
///
/// 注意，`MaybeDangling` 不会阻止析构函数运行。如果
/// 析构时碰到悬垂的值，就可能触发 UB。想阻止析构的话，请用 [`ManuallyDrop`]
/// 来代替它。
///
/// [references]: prim@reference
/// [boxes]: ../../std/boxed/struct.Box.html
/// [`into_inner`]: MaybeDangling::into_inner
/// [`as_ref`]: MaybeDangling::as_ref
/// [`ManuallyDrop`]: crate::mem::ManuallyDrop
#[repr(transparent)]
#[rustc_pub_transparent]
#[derive(Debug, Copy, Clone, Default)]
#[lang = "maybe_dangling"]
pub struct MaybeDangling<P: ?Sized>(P);

impl<P: ?Sized> MaybeDangling<P> {
    /// 把值包进 `MaybeDangling`，允许它悬垂。
    #[rustc_no_writable]
    pub const fn new(x: P) -> Self
    where
        P: Sized,
    {
        MaybeDangling(x)
    }

    /// 返回指向内部值的引用。
    ///
    /// 注意：如果内部值此时已经悬垂，这会触发未定义行为（UB）。
    pub const fn as_ref(&self) -> &P {
        &self.0
    }

    /// 返回指向内部值的可变引用（可以通过它修改值）。
    ///
    /// 注意：如果内部值此时已经悬垂，这会触发未定义行为（UB）。
    pub const fn as_mut(&mut self) -> &mut P {
        &mut self.0
    }

    /// 从 `MaybeDangling` 容器中取出值。
    ///
    /// 注意：如果内部值此时已经悬垂，这会触发未定义行为（UB）。
    pub const fn into_inner(self) -> P
    where
        P: Sized,
    {
        // FIXME: replace this with `self.0` when const checker can figure out that `self` isn't actually dropped
        // SAFETY: this is equivalent to `self.0`
        let x = unsafe { ptr::read(&self.0) };
        mem::forget(self);
        x
    }
}

impl<T: ?Sized> StructuralPartialEq for MaybeDangling<T> {}
