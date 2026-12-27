use core::{cmp, hint, mem, ptr};

/// 返回一个指针，它指向给定逻辑下标处的槽位（用来存放一个元素的位置）。
///
/// # <a id="safety"></a>安全要求
///
/// `front` 中有 `front_len` 个槽位；并且如果 `index >= front_len`，
/// 那么 `back` 中至少有 `index - front_len + 1` 个槽位。
#[inline]
unsafe fn slot<T>(front: *mut T, front_len: usize, back: *mut T, index: usize) -> *mut T {
    // SAFETY: Upheld by caller.
    unsafe { if index < front_len { front.add(index) } else { back.add(index - front_len) } }
}

/// 按照 `f` 的判断结果，在两个连续的内存区域中保留元素。
///
/// 已经初始化的 `*total_len` 个元素会被当作一个逻辑序列来处理：
/// 前 `front_len` 个元素从 `front` 开始，其余的元素
/// 从 `back` 开始。
///
/// 每个元素都会按逻辑顺序传给 `f`。对于 `f`
/// 返回 `true` 的元素，会被压紧（往前挪、填掉空位）到逻辑序列的开头，
/// 并保持它们之间的相对顺序。被拒绝的元素会被丢弃。
///
/// 返回时，`*total_len` 会被更新为保留下来的元素个数。
///
/// 如果发生 panic（程序遇到错误而中止当前操作），已经保留的元素和还没检查过的元素都会被压紧（往前挪、填掉空位），其中包括判断函数（predicate，用来决定元素留不留的函数）
/// 在它身上发生 panic 的那个元素；`*total_len` 也会相应地更新。
///
/// 它利用 `PanicGuard` 中特化的 `SINGLE_REGION`（专门为“只有一段连续区域”的情况写的版本），
/// 来省掉不必要的栈（函数运行时存放临时数据的空间）占用，并且对于还没检查的元素，
/// 在 `Vec` 的情况下只需一次批量复制就能把它们移过去。
///
/// # <a id="safety"></a>安全要求
/// - 如果 `SINGLE_REGION` 为 `true`，`front_len` 必须等于 `*total_len`。
/// - `front` 必须指向 `front_len` 个已经初始化、有效的 `T` 值。
/// - `back` 必须指向 `*total_len - front_len` 个已经初始化、有效的
///   `T` 值。
/// - `front_len <= *total_len`。
/// - 这两个区域不能重叠。
/// - 两个区域中的所有元素，在整个
///   调用期间都必须是独占可访问的（没有其他代码同时访问它们）。
/// - `total_len` 不能指向这两个区域中的任何一个。
#[inline]
pub(crate) unsafe fn retain_raw<const SINGLE_REGION: bool, T, F>(
    front: *mut T,
    front_len: usize,
    back: *mut T,
    total_len: &mut usize,
    mut f: F,
) where
    F: FnMut(&mut T) -> bool,
{
    let original_len = *total_len;
    if original_len == 0 {
        return;
    }

    // Make the length equality explicit so LLVM can eliminate the back region
    // paths in the single region specialization.
    let front_len = if SINGLE_REGION { original_len } else { front_len };

    // Physical layout:
    //
    // front: [ ......... front_len elements ......... ]
    // back:  [ .... original_len - front_len elements .... ]
    //
    // Logical layout:
    //
    // [Kept, Kept, Hole, Hole, Hole, Unchecked, Unchecked]
    //              ^write            ^read
    // |<--------------- original_len ------------------->|
    //
    // `front` contains logical indices `[0, front_len)`, and `back` contains
    // `[front_len, original_len)`. `read` and `write` are logical offsets and may
    // therefore refer to either physical region.
    //
    // Kept: Elements for which the predicate returned true.
    // Hole: Slots whose elements have been moved from or dropped.
    // Unchecked: Initialized elements that have not been visited yet.
    //
    // This drop guard will be invoked when predicate or `drop` of element panicked.
    // It shifts unchecked elements to cover holes and assigns the correct length to `*total_len`.
    // In cases when predicate and `drop` never panic, it will be optimized out.
    struct PanicGuard<'a, const SINGLE_REGION: bool, T> {
        front: *mut T,
        front_len: usize,
        back: *mut T,
        total_len: &'a mut usize,
        read: usize,
        write: usize,
        original_len: usize,
    }

    impl<const SINGLE_REGION: bool, T> Drop for PanicGuard<'_, SINGLE_REGION, T> {
        #[inline]
        #[cold]
        fn drop(&mut self) {
            let remaining = self.original_len - self.read;
            if SINGLE_REGION {
                // SAFETY: `front_len == original_len` means that there is only a region
                // at `front`. `read` and `write` are offsets within `front` and remaining
                // elements haven't been touched. Ranges of `src` and `dst` can overlap when
                // `remaining > read - write`, so `ptr::copy_nonoverlapping` is avoided.
                unsafe {
                    ptr::copy(self.front.add(self.read), self.front.add(self.write), remaining)
                };
            } else {
                for i in 0..remaining {
                    // SAFETY: `write < read`, so the slots don't overlap.
                    // Trailing unchecked items must be valid since we never touch them.
                    unsafe {
                        ptr::copy_nonoverlapping(
                            slot(self.front, self.front_len, self.back, self.read + i),
                            slot(self.front, self.front_len, self.back, self.write + i),
                            1,
                        )
                    };
                }
            }

            *self.total_len = self.write + remaining;
        }
    }

    /// 返回第一个被 `f` 拒绝的元素的下标；如果每个元素都保留了，返回的就是 `None`，而不是
    /// 一个下标。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `base` 必须至少有 `n` 个已经初始化的元素，并且
    /// 在这次调用的整个期间，这个区域必须是独占可访问的（没有其他代码同时访问它）。
    #[inline]
    unsafe fn first_rejected<T, F>(base: *mut T, n: usize, f: &mut F) -> Option<usize>
    where
        F: FnMut(&mut T) -> bool,
    {
        for i in 0..n {
            // SAFETY: `i < n`
            if hint::unlikely(!f(unsafe { &mut *base.add(i) })) {
                return Some(i);
            }
        }
        None
    }

    /// 处理从 `g.read` 到 `end` 的元素，并推进守卫（guard，这里指 PanicGuard，它的作用是在发生 panic 时负责收尾）的
    /// 读下标和写下标。
    ///
    /// 每个元素都会按顺序传给 `f`。被拒绝的元素会被丢弃；
    /// 保留下来的元素会被移进下一个空洞（元素被移走或丢弃后留下的空位）。正常返回时，
    /// `g.read == end`。
    ///
    /// # <a id="safety"></a>安全要求
    /// - `src` 和 `dst` 必须分别是 `g.read` 和 `g.write` 对应的物理地址（内存中的实际位置）。
    /// - `src` 至少包含 `end - g.read` 个元素，并且
    ///   `dst` 至少包含 `end - g.read` 个槽位。
    /// - `end <= g.original_len`
    /// - `g.write < g.read`
    #[inline]
    unsafe fn compact<const SINGLE_REGION: bool, T, F>(
        g: &mut PanicGuard<'_, SINGLE_REGION, T>,
        end: usize,
        src: *mut T,
        dst: *mut T,
        f: &mut F,
    ) where
        F: FnMut(&mut T) -> bool,
    {
        let src_start = g.read;
        let dst_start = g.write;
        while g.read < end {
            // SAFETY: `g.read < end` and `src` has `end - src_start` elements at least.
            let cur = unsafe { &mut *src.add(g.read - src_start) };
            if !f(cur) {
                // Advance `read` early to avoid double drop if `drop_in_place` panicked.
                g.read += 1;
                // SAFETY: We never touch this element again after dropped.
                unsafe { ptr::drop_in_place(cur) };
            } else {
                // SAFETY: `g.write < g.read < end`, so the slots don't overlap.
                // We use copy for move, and never touch the source element again.
                unsafe { ptr::copy_nonoverlapping(cur, dst.add(g.write - dst_start), 1) };

                g.write += 1;
                g.read += 1;
            }
        }
    }

    let back_len = original_len - front_len;

    // SAFETY: guaranteed by caller
    let (read, rejected) = unsafe {
        if let Some(n) = first_rejected(front, front_len, &mut f) {
            (n, front.add(n))
        } else if let Some(n) = first_rejected(back, back_len, &mut f) {
            (front_len + n, back.add(n))
        } else {
            // All elements are kept, return early.
            return;
        }
    };

    // Critical section starts here and at least one element is going to be removed.
    // Advance `g.read` early to avoid double drop if `drop_in_place` panicked.
    let mut g: PanicGuard<'_, SINGLE_REGION, T> =
        PanicGuard { front, back, front_len, total_len, read: read + 1, write: read, original_len };
    // SAFETY: `rejected` belongs to either `front` or `back` and is initialized.
    unsafe { ptr::drop_in_place(rejected) };

    // Retains the front.
    if g.read < front_len {
        let (read, write) = (g.read, g.write);
        // SAFETY: `front` has `front_len` elements; `write < read` and both is in the range of `front`.
        unsafe { compact(&mut g, front_len, front.add(read), front.add(write), &mut f) };
    }

    // Moves elements of back to front if there still are holes in front.
    while g.write < front_len && g.read < original_len {
        let end = g.read + cmp::min(original_len - g.read, front_len - g.write);
        let (read, write) = (g.read, g.write);
        // SAFETY: It accesses elements up to `end - g.read`,
        // which is the minimum of both accessible `front` and `back`.
        // The physical `read` has been at `back` now, so `read - front_len` isn't negative.
        unsafe { compact(&mut g, end, back.add(read - front_len), front.add(write), &mut f) };
    }

    // Retains the back.
    if g.read < original_len {
        let (read, write) = (g.read, g.write);
        // SAFETY: `back` remains `original_len - g.read` unread elements.
        unsafe {
            compact(
                &mut g,
                original_len,
                back.add(read - front_len),
                back.add(write - front_len),
                &mut f,
            )
        };
    }

    // We are leaving the critical section and no panic happened.
    // Commit the length change and forget the guard.
    *g.total_len = g.write;
    mem::forget(g);
}
