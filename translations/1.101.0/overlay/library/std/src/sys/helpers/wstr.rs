//! 这个模块里是用来处理 16 位字符（UCS-2 或 UTF-16）的一些结构

use crate::marker::PhantomData;
use crate::num::NonZero;
use crate::ptr::NonNull;

/// 一个用来遍历 LPWSTR 的安全迭代器
/// （也就是一个指针，指向一串以 NULL 结尾的 UTF-16 码元）。
pub struct WStrUnits<'a> {
    // The pointer must never be null...
    lpwstr: NonNull<u16>,
    // ...and the memory it points to must be valid for this lifetime.
    lifetime: PhantomData<&'a [u16]>,
}

impl WStrUnits<'_> {
    /// 创建这个迭代器。如果 `lpwstr` 为空，就返回 `None`。
    ///
    /// 安全性：`lpwstr` 必须指向一个以空字符结尾的宽字符串，这个字符串的
    /// 存活时间至少和这个结构的生存期一样长。
    pub unsafe fn new(lpwstr: *const u16) -> Option<Self> {
        Some(Self { lpwstr: NonNull::new(lpwstr as _)?, lifetime: PhantomData })
    }

    pub fn peek(&self) -> Option<NonZero<u16>> {
        // SAFETY: It's always safe to read the current item because we don't
        // ever move out of the array's bounds.
        unsafe { NonZero::new(*self.lpwstr.as_ptr()) }
    }

    /// 只要 `predicate` 返回 true，就继续推进这个迭代器。
    /// 返回它推进了多少项。
    pub fn advance_while<P: FnMut(NonZero<u16>) -> bool>(&mut self, mut predicate: P) -> usize {
        let mut counter = 0;
        while let Some(w) = self.peek() {
            if !predicate(w) {
                break;
            }
            counter += 1;
            self.next();
        }
        counter
    }
}

impl Iterator for WStrUnits<'_> {
    // This can never return zero as that marks the end of the string.
    type Item = NonZero<u16>;

    fn next(&mut self) -> Option<Self::Item> {
        // SAFETY: If NULL is reached we immediately return.
        // Therefore it's safe to advance the pointer after that.
        unsafe {
            let next = self.peek()?;
            self.lpwstr = NonNull::new_unchecked(self.lpwstr.as_ptr().add(1));
            Some(next)
        }
    }
}
