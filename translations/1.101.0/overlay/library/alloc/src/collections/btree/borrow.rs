use core::marker::PhantomData;
use core::ptr::NonNull;

/// 表示从一个独占引用（同一时间只有它能访问这份数据）重新借用（再借出一段时间）的情况。前提是你知道，这次借用
/// 以及从它派生出来的所有指针和引用，都不会再被使用；
/// 这样之后就可以重新使用
/// 原来的独占引用。
///
/// 通常，借用检查器（检查引用使用是否合法的编译器部分）会替你处理这种一层层的借用。但有些控制流程太复杂，
/// 编译器跟不上，
/// `DormantMutRef`（暂时休眠的可变引用）让你能自己检查借用，同时还能表示借用一层套一层的关系，并把
/// 实现这一做法所需的裸指针代码包起来。
/// 这样就不会发生未定义行为（Rust 不规定会发生什么）。
pub(super) struct DormantMutRef<'a, T> {
    ptr: NonNull<T>,
    _marker: PhantomData<&'a mut T>,
}

unsafe impl<'a, T> Sync for DormantMutRef<'a, T> where &'a mut T: Sync {}
unsafe impl<'a, T> Send for DormantMutRef<'a, T> where &'a mut T: Send {}

impl<'a, T> DormantMutRef<'a, T> {
    /// 先记录一个独占借用，并马上从它重新借出引用。对编译器来说，
    /// 新引用的生命周期（它可以使用的时间范围）和原引用一样长，
    /// 但你保证只会在更短的时间里使用新引用。
    pub(super) fn new(t: &'a mut T) -> (&'a mut T, Self) {
        let ptr = NonNull::from(t);
        // SAFETY: we hold the borrow throughout 'a via `_marker`, and we expose
        // only this reference, so it is unique.
        let new_ref = unsafe { &mut *ptr.as_ptr() };
        (new_ref, Self { ptr, _marker: PhantomData })
    }

    /// 恢复最初记录的独占借用。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这次重新借用必须已经结束。也就是说，`new` 返回的引用，以及
    /// 从它派生的所有指针和引用，都不能再使用。
    pub(super) unsafe fn awaken(self) -> &'a mut T {
        // SAFETY: our own safety conditions imply this reference is again unique.
        unsafe { &mut *self.ptr.as_ptr() }
    }

    /// 从最初记录的独占借用中，再借出一个新的可变引用。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这次重新借用必须已经结束。也就是说，`new` 返回的引用，以及
    /// 从这次重新借用得到的所有指针和引用，都不能再使用。
    pub(super) unsafe fn reborrow(&mut self) -> &'a mut T {
        // SAFETY: our own safety conditions imply this reference is again unique.
        unsafe { &mut *self.ptr.as_ptr() }
    }

    /// 从最初记录的独占借用中，再借出一个新的共享引用（只能读取数据的引用）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这次重新借用必须已经结束。也就是说，`new` 返回的引用，以及
    /// 从它派生的所有指针和引用，都不能再使用。
    pub(super) unsafe fn reborrow_shared(&self) -> &'a T {
        // SAFETY: our own safety conditions imply this reference is again unique.
        unsafe { &*self.ptr.as_ptr() }
    }
}

#[cfg(test)]
mod tests;
