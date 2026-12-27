//! 为二进制大小优化的归并排序，灵感来自 <https://github.com/voultapher/tiny-sort-rs>。

use crate::mem::MaybeUninit;
use crate::ptr;
use crate::slice::sort::stable::merge;

/// 为二进制大小优化的微型递归自顶向下归并排序。它完全没有自适应性，
/// 没有游程检测等等。
#[inline(always)]
pub fn mergesort<T, F: FnMut(&T, &T) -> bool>(
    v: &mut [T],
    scratch: &mut [MaybeUninit<T>],
    is_less: &mut F,
) {
    let len = v.len();

    if len > 2 {
        let mid = len / 2;

        // SAFETY: mid is in-bounds.
        unsafe {
            // Sort the left half recursively.
            mergesort(v.get_unchecked_mut(..mid), scratch, is_less);
            // Sort the right half recursively.
            mergesort(v.get_unchecked_mut(mid..), scratch, is_less);
        }

        merge::merge(v, scratch, mid, is_less);
    } else if len == 2 {
        // SAFETY: We checked the len, the pointers we create are valid and don't overlap.
        unsafe {
            let v_base = v.as_mut_ptr();
            let v_a = v_base;
            let v_b = v_base.add(1);

            if is_less(&*v_b, &*v_a) {
                ptr::swap_nonoverlapping(v_a, v_b, 1);
            }
        }
    }
}
