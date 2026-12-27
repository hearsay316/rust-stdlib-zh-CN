//! `str` 的 trait 实现。

use super::ParseBoolError;
use crate::cmp::Ordering;
use crate::intrinsics::unchecked_sub;
use crate::slice::SliceIndex;
use crate::ub_checks::assert_unsafe_precondition;
use crate::{ops, range};

/// 实现字符串的排序。
///
/// 字符串按它们的字节值[按字典顺序](Ord#lexicographical-comparison)排序。这会按 Unicode 码点
/// 在码表中的位置来给它们排序。这不一定和
/// “字母顺序”相同，后者因语言和地区而异。按照
/// 公认的文化标准对字符串排序需要特定地区的数据，这超出了
/// `str` 类型的范围。
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl Ord for str {
    #[inline]
    fn cmp(&self, other: &str) -> Ordering {
        self.as_bytes().cmp(other.as_bytes())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl PartialEq for str {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        self.as_bytes() == other.as_bytes()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl Eq for str {}

/// 实现字符串的比较操作。
///
/// 字符串按它们的字节值[按字典顺序](Ord#lexicographical-comparison)比较。这会按 Unicode 码点
/// 在码表中的位置来比较它们。这不一定和
/// “字母顺序”相同，后者因语言和地区而异。按照
/// 公认的文化标准比较字符串需要特定地区的数据，这超出了
/// `str` 类型的范围。
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl PartialOrd for str {
    #[inline]
    fn partial_cmp(&self, other: &str) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const impl<I> ops::Index<I> for str
where
    I: [const] SliceIndex<str>,
{
    type Output = I::Output;

    #[inline]
    fn index(&self, index: I) -> &I::Output {
        index.index(self)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const impl<I> ops::IndexMut<I> for str
where
    I: [const] SliceIndex<str>,
{
    #[inline]
    fn index_mut(&mut self, index: I) -> &mut I::Output {
        index.index_mut(self)
    }
}

/// 实现子串切片，语法是 `&self[..]` 或 `&mut self[..]`。
///
/// 返回整个字符串的一个切片，也就是返回 `&self` 或 `&mut
/// self`。等价于 `&self[0 .. len]` 或 `&mut self[0 .. len]`。和
/// 其他索引操作不同，这个操作永远不会 panic。
///
/// 这个操作是 *O*(1) 的。
///
/// 在 1.20.0 之前，这些索引操作还是通过
/// 直接实现 `Index` 和 `IndexMut` 来支持的。
///
/// 等价于 `&self[0 .. len]` 或 `&mut self[0 .. len]`。
#[stable(feature = "str_checked_slicing", since = "1.20.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const unsafe impl SliceIndex<str> for ops::RangeFull {
    type Output = str;
    #[inline]
    fn get(self, slice: &str) -> Option<&Self::Output> {
        Some(slice)
    }
    #[inline]
    fn get_mut(self, slice: &mut str) -> Option<&mut Self::Output> {
        Some(slice)
    }
    #[inline]
    unsafe fn get_unchecked(self, slice: *const str) -> *const Self::Output {
        slice
    }
    #[inline]
    unsafe fn get_unchecked_mut(self, slice: *mut str) -> *mut Self::Output {
        slice
    }
    #[inline]
    fn index(self, slice: &str) -> &Self::Output {
        slice
    }
    #[inline]
    fn index_mut(self, slice: &mut str) -> &mut Self::Output {
        slice
    }
}

/// 检查一个范围是否在字符串的切片边界内。
/// 如果它返回 true，就可以安全地调用 `slice.get_unchecked(range)` 或
/// `slice.get_unchecked_mut(range)`。
#[inline(always)]
const fn check_range(slice: &str, range: crate::range::Range<usize>) -> bool {
    let crate::range::Range { start, end } = range;
    let bytes = slice.as_bytes();

    if start > end || end > slice.len() {
        return false;
    }

    if start == slice.len() {
        // If `start == slice.len()`, then `end == slice.len()` must also be true.
        return true;
    }

    // SAFETY:
    // `start > end || end > slice.len()` is false, so `start <= end <= slice.len()` is true.
    // `start == slice.len()` is false, so `start < slice.len()` is also true.
    //
    // No need to check for `end == 0`, because if `end == 0` is true then `start == slice.len()`
    // would also be true, which is already handled above.
    unsafe {
        (start == 0 || bytes.as_ptr().add(start).read().is_utf8_char_boundary())
            && (end == slice.len() || bytes.as_ptr().add(end).read().is_utf8_char_boundary())
    }
}

/// 实现子串切片，语法是 `&self[begin .. end]` 或 `&mut
/// self[begin .. end]`。
///
/// 返回给定字符串在字节范围
/// [`begin`, `end`) 内的一个切片。
///
/// 这个操作是 *O*(1) 的。
///
/// 在 1.20.0 之前，这些索引操作还是通过
/// 直接实现 `Index` 和 `IndexMut` 来支持的。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果 `begin` 或 `end` 没有指向某个字符的起始字节偏移
/// （由 `is_char_boundary` 定义），或者 `begin > end`，或者
/// `end > len`，就会触发 panic。
///
/// # <a id="examples"></a>示例
///
/// ```
/// let s = "Löwe 老虎 Léopard";
/// assert_eq!(&s[0 .. 1], "L");
///
/// assert_eq!(&s[1 .. 9], "öwe 老");
///
/// // these will panic:
/// // byte 2 lies within `ö`:
/// // &s[2 ..3];
///
/// // byte 8 lies within `老`
/// // &s[1 .. 8];
///
/// // byte 100 is outside the string
/// // &s[3 .. 100];
/// ```
#[stable(feature = "str_checked_slicing", since = "1.20.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const unsafe impl SliceIndex<str> for ops::Range<usize> {
    type Output = str;
    #[inline]
    fn get(self, slice: &str) -> Option<&Self::Output> {
        range::Range::from(self).get(slice)
    }
    #[inline]
    fn get_mut(self, slice: &mut str) -> Option<&mut Self::Output> {
        range::Range::from(self).get_mut(slice)
    }
    #[inline]
    #[track_caller]
    unsafe fn get_unchecked(self, slice: *const str) -> *const Self::Output {
        let slice = slice as *const [u8];

        assert_unsafe_precondition!(
            // We'd like to check that the bounds are on char boundaries,
            // but there's not really a way to do so without reading
            // behind the pointer, which has aliasing implications.
            // It's also not possible to move this check up to
            // `str::get_unchecked` without adding a special function
            // to `SliceIndex` just for this.
            check_library_ub,
            "str::get_unchecked requires that the range is within the string slice",
            (
                start: usize = self.start,
                end: usize = self.end,
                len: usize = slice.len()
            ) => end >= start && end <= len,
        );

        // SAFETY: the caller guarantees that `self` is in bounds of `slice`
        // which satisfies all the conditions for `add`.
        unsafe {
            let new_len = unchecked_sub(self.end, self.start);
            slice.as_ptr().add(self.start).cast_slice(new_len) as *const str
        }
    }
    #[inline]
    #[track_caller]
    unsafe fn get_unchecked_mut(self, slice: *mut str) -> *mut Self::Output {
        let slice = slice as *mut [u8];

        assert_unsafe_precondition!(
            check_library_ub,
            "str::get_unchecked_mut requires that the range is within the string slice",
            (
                start: usize = self.start,
                end: usize = self.end,
                len: usize = slice.len()
            ) => end >= start && end <= len,
        );

        // SAFETY: see comments for `get_unchecked`.
        unsafe {
            let new_len = unchecked_sub(self.end, self.start);
            slice.as_mut_ptr().add(self.start).cast_slice(new_len) as *mut str
        }
    }
    #[inline]
    fn index(self, slice: &str) -> &Self::Output {
        range::Range::from(self).index(slice)
    }
    #[inline]
    fn index_mut(self, slice: &mut str) -> &mut Self::Output {
        range::Range::from(self).index_mut(slice)
    }
}

#[stable(feature = "new_range_api", since = "1.96.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const unsafe impl SliceIndex<str> for range::Range<usize> {
    type Output = str;
    #[inline]
    fn get(self, slice: &str) -> Option<&Self::Output> {
        if check_range(slice, self) {
            // SAFETY: just checked that `self` is in bounds,
            // and we are passing in a safe reference, so the return value will also be one.
            // We also checked char boundaries, so this is valid UTF-8.
            Some(unsafe { &*self.get_unchecked(slice) })
        } else {
            None
        }
    }
    #[inline]
    fn get_mut(self, slice: &mut str) -> Option<&mut Self::Output> {
        if check_range(slice, self) {
            // SAFETY: just checked that `self` is in bounds.
            // We know the pointer is unique because we got it from `slice`.
            Some(unsafe { &mut *self.get_unchecked_mut(slice) })
        } else {
            None
        }
    }
    #[inline]
    #[track_caller]
    unsafe fn get_unchecked(self, slice: *const str) -> *const Self::Output {
        let slice = slice as *const [u8];

        assert_unsafe_precondition!(
            // We'd like to check that the bounds are on char boundaries,
            // but there's not really a way to do so without reading
            // behind the pointer, which has aliasing implications.
            // It's also not possible to move this check up to
            // `str::get_unchecked` without adding a special function
            // to `SliceIndex` just for this.
            check_library_ub,
            "str::get_unchecked requires that the range is within the string slice",
            (
                start: usize = self.start,
                end: usize = self.end,
                len: usize = slice.len()
            ) => end >= start && end <= len,
        );

        // SAFETY: the caller guarantees that `self` is in bounds of `slice`
        // which satisfies all the conditions for `add`.
        unsafe {
            let new_len = unchecked_sub(self.end, self.start);
            slice.as_ptr().add(self.start).cast_slice(new_len) as *const str
        }
    }
    #[inline]
    #[track_caller]
    unsafe fn get_unchecked_mut(self, slice: *mut str) -> *mut Self::Output {
        let slice = slice as *mut [u8];

        assert_unsafe_precondition!(
            check_library_ub,
            "str::get_unchecked_mut requires that the range is within the string slice",
            (
                start: usize = self.start,
                end: usize = self.end,
                len: usize = slice.len()
            ) => end >= start && end <= len,
        );

        // SAFETY: see comments for `get_unchecked`.
        unsafe {
            let new_len = unchecked_sub(self.end, self.start);
            slice.as_mut_ptr().add(self.start).cast_slice(new_len) as *mut str
        }
    }
    #[inline]
    fn index(self, slice: &str) -> &Self::Output {
        let (start, end) = (self.start, self.end);
        match self.get(slice) {
            Some(s) => s,
            None => super::slice_error_fail(slice, start, end),
        }
    }
    #[inline]
    fn index_mut(self, slice: &mut str) -> &mut Self::Output {
        // cannot reuse `get` as above, because of NLL trouble
        if check_range(slice, self) {
            // SAFETY: just checked that `self` is in bounds,
            // and we are passing in a safe reference, so the return value will also be one.
            unsafe { &mut *self.get_unchecked_mut(slice) }
        } else {
            super::slice_error_fail(slice, self.start, self.end)
        }
    }
}

/// 实现任意边界的子串切片。
///
/// 返回给定字符串的一个切片，它的边界
/// 由各个边界提供的字节下标决定。
///
/// 这个操作是 *O*(1) 的。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果 `begin` 或 `end`（如果存在，并且按包含/排除调整之后）
/// 没有指向某个字符的起始字节偏移
/// （由 `is_char_boundary` 定义），或者 `begin > end`，或者
/// `end > len`，就会触发 panic。
#[stable(feature = "slice_index_str_with_ops_bound_pair", since = "1.73.0")]
unsafe impl SliceIndex<str> for (ops::Bound<usize>, ops::Bound<usize>) {
    type Output = str;

    #[inline]
    fn get(self, slice: &str) -> Option<&str> {
        crate::slice::index::try_into_slice_range(slice.len(), self).ok()?.get(slice)
    }

    #[inline]
    fn get_mut(self, slice: &mut str) -> Option<&mut str> {
        crate::slice::index::try_into_slice_range(slice.len(), self).ok()?.get_mut(slice)
    }

    #[inline]
    unsafe fn get_unchecked(self, slice: *const str) -> *const str {
        let len = (slice as *const [u8]).len();
        // SAFETY: the caller has to uphold the safety contract for `get_unchecked`.
        unsafe { crate::slice::index::into_range_unchecked(len, self).get_unchecked(slice) }
    }

    #[inline]
    unsafe fn get_unchecked_mut(self, slice: *mut str) -> *mut str {
        let len = (slice as *mut [u8]).len();
        // SAFETY: the caller has to uphold the safety contract for `get_unchecked_mut`.
        unsafe { crate::slice::index::into_range_unchecked(len, self).get_unchecked_mut(slice) }
    }

    #[inline]
    fn index(self, slice: &str) -> &str {
        crate::slice::index::into_slice_range(slice.len(), self).index(slice)
    }

    #[inline]
    fn index_mut(self, slice: &mut str) -> &mut str {
        crate::slice::index::into_slice_range(slice.len(), self).index_mut(slice)
    }
}

/// 实现子串切片，语法是 `&self[.. end]` 或 `&mut
/// self[.. end]`。
///
/// 返回给定字符串在字节范围 \[0, `end`) 内的一个切片。
/// 等价于 `&self[0 .. end]` 或 `&mut self[0 .. end]`。
///
/// 这个操作是 *O*(1) 的。
///
/// 在 1.20.0 之前，这些索引操作还是通过
/// 直接实现 `Index` 和 `IndexMut` 来支持的。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果 `end` 没有指向某个字符的
/// 起始字节偏移（由 `is_char_boundary` 定义），或者 `end > len`，就会触发 panic。
#[stable(feature = "str_checked_slicing", since = "1.20.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const unsafe impl SliceIndex<str> for ops::RangeTo<usize> {
    type Output = str;
    #[inline]
    fn get(self, slice: &str) -> Option<&Self::Output> {
        if slice.is_char_boundary(self.end) {
            // SAFETY: just checked that `end` is on a char boundary,
            // and we are passing in a safe reference, so the return value will also be one.
            Some(unsafe { &*self.get_unchecked(slice) })
        } else {
            None
        }
    }
    #[inline]
    fn get_mut(self, slice: &mut str) -> Option<&mut Self::Output> {
        if slice.is_char_boundary(self.end) {
            // SAFETY: just checked that `end` is on a char boundary,
            // and we are passing in a safe reference, so the return value will also be one.
            Some(unsafe { &mut *self.get_unchecked_mut(slice) })
        } else {
            None
        }
    }
    #[inline]
    unsafe fn get_unchecked(self, slice: *const str) -> *const Self::Output {
        // SAFETY: the caller has to uphold the safety contract for `get_unchecked`.
        unsafe { (0..self.end).get_unchecked(slice) }
    }
    #[inline]
    unsafe fn get_unchecked_mut(self, slice: *mut str) -> *mut Self::Output {
        // SAFETY: the caller has to uphold the safety contract for `get_unchecked_mut`.
        unsafe { (0..self.end).get_unchecked_mut(slice) }
    }
    #[inline]
    fn index(self, slice: &str) -> &Self::Output {
        let end = self.end;
        match self.get(slice) {
            Some(s) => s,
            None => super::slice_error_fail(slice, 0, end),
        }
    }
    #[inline]
    fn index_mut(self, slice: &mut str) -> &mut Self::Output {
        if slice.is_char_boundary(self.end) {
            // SAFETY: just checked that `end` is on a char boundary,
            // and we are passing in a safe reference, so the return value will also be one.
            unsafe { &mut *self.get_unchecked_mut(slice) }
        } else {
            super::slice_error_fail(slice, 0, self.end)
        }
    }
}

/// 实现子串切片，语法是 `&self[begin ..]` 或 `&mut
/// self[begin ..]`。
///
/// 返回给定字符串在字节范围 \[`begin`, `len`) 内的一个切片。
/// 等价于 `&self[begin .. len]` 或 `&mut self[begin .. len]`。
///
/// 这个操作是 *O*(1) 的。
///
/// 在 1.20.0 之前，这些索引操作还是通过
/// 直接实现 `Index` 和 `IndexMut` 来支持的。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果 `begin` 没有指向某个字符的
/// 起始字节偏移（由 `is_char_boundary` 定义），或者 `begin > len`，就会触发 panic。
#[stable(feature = "str_checked_slicing", since = "1.20.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const unsafe impl SliceIndex<str> for ops::RangeFrom<usize> {
    type Output = str;
    #[inline]
    fn get(self, slice: &str) -> Option<&Self::Output> {
        if slice.is_char_boundary(self.start) {
            // SAFETY: just checked that `start` is on a char boundary,
            // and we are passing in a safe reference, so the return value will also be one.
            Some(unsafe { &*self.get_unchecked(slice) })
        } else {
            None
        }
    }
    #[inline]
    fn get_mut(self, slice: &mut str) -> Option<&mut Self::Output> {
        if slice.is_char_boundary(self.start) {
            // SAFETY: just checked that `start` is on a char boundary,
            // and we are passing in a safe reference, so the return value will also be one.
            Some(unsafe { &mut *self.get_unchecked_mut(slice) })
        } else {
            None
        }
    }
    #[inline]
    unsafe fn get_unchecked(self, slice: *const str) -> *const Self::Output {
        let len = (slice as *const [u8]).len();
        // SAFETY: the caller has to uphold the safety contract for `get_unchecked`.
        unsafe { (self.start..len).get_unchecked(slice) }
    }
    #[inline]
    unsafe fn get_unchecked_mut(self, slice: *mut str) -> *mut Self::Output {
        let len = (slice as *mut [u8]).len();
        // SAFETY: the caller has to uphold the safety contract for `get_unchecked_mut`.
        unsafe { (self.start..len).get_unchecked_mut(slice) }
    }
    #[inline]
    fn index(self, slice: &str) -> &Self::Output {
        let (start, end) = (self.start, slice.len());
        match self.get(slice) {
            Some(s) => s,
            None => super::slice_error_fail(slice, start, end),
        }
    }
    #[inline]
    fn index_mut(self, slice: &mut str) -> &mut Self::Output {
        if slice.is_char_boundary(self.start) {
            // SAFETY: just checked that `start` is on a char boundary,
            // and we are passing in a safe reference, so the return value will also be one.
            unsafe { &mut *self.get_unchecked_mut(slice) }
        } else {
            super::slice_error_fail(slice, self.start, slice.len())
        }
    }
}

#[stable(feature = "new_range_from_api", since = "1.96.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const unsafe impl SliceIndex<str> for range::RangeFrom<usize> {
    type Output = str;
    #[inline]
    fn get(self, slice: &str) -> Option<&Self::Output> {
        if slice.is_char_boundary(self.start) {
            // SAFETY: just checked that `start` is on a char boundary,
            // and we are passing in a safe reference, so the return value will also be one.
            Some(unsafe { &*self.get_unchecked(slice) })
        } else {
            None
        }
    }
    #[inline]
    fn get_mut(self, slice: &mut str) -> Option<&mut Self::Output> {
        if slice.is_char_boundary(self.start) {
            // SAFETY: just checked that `start` is on a char boundary,
            // and we are passing in a safe reference, so the return value will also be one.
            Some(unsafe { &mut *self.get_unchecked_mut(slice) })
        } else {
            None
        }
    }
    #[inline]
    unsafe fn get_unchecked(self, slice: *const str) -> *const Self::Output {
        let len = (slice as *const [u8]).len();
        // SAFETY: the caller has to uphold the safety contract for `get_unchecked`.
        unsafe { (self.start..len).get_unchecked(slice) }
    }
    #[inline]
    unsafe fn get_unchecked_mut(self, slice: *mut str) -> *mut Self::Output {
        let len = (slice as *mut [u8]).len();
        // SAFETY: the caller has to uphold the safety contract for `get_unchecked_mut`.
        unsafe { (self.start..len).get_unchecked_mut(slice) }
    }
    #[inline]
    fn index(self, slice: &str) -> &Self::Output {
        let (start, end) = (self.start, slice.len());
        match self.get(slice) {
            Some(s) => s,
            None => super::slice_error_fail(slice, start, end),
        }
    }
    #[inline]
    fn index_mut(self, slice: &mut str) -> &mut Self::Output {
        if slice.is_char_boundary(self.start) {
            // SAFETY: just checked that `start` is on a char boundary,
            // and we are passing in a safe reference, so the return value will also be one.
            unsafe { &mut *self.get_unchecked_mut(slice) }
        } else {
            super::slice_error_fail(slice, self.start, slice.len())
        }
    }
}

/// 实现子串切片，语法是 `&self[begin ..= end]` 或 `&mut
/// self[begin ..= end]`。
///
/// 返回给定字符串在字节范围
/// [`begin`, `end`] 内的一个切片。等价于 `&self [begin .. end + 1]` 或 `&mut
/// self[begin .. end + 1]`，除非 `end` 的值是
/// `usize` 的最大值。
///
/// 这个操作是 *O*(1) 的。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果 `begin` 没有指向某个字符的
/// 起始字节偏移（由 `is_char_boundary` 定义），如果 `end` 没有指向
/// 某个字符的结束字节偏移（`end + 1` 要么是一个起始
/// 字节偏移，要么等于 `len`），如果 `begin > end`，或者如果 `end >= len`，就会触发 panic。
#[stable(feature = "inclusive_range", since = "1.26.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const unsafe impl SliceIndex<str> for ops::RangeInclusive<usize> {
    type Output = str;
    #[inline]
    fn get(self, slice: &str) -> Option<&Self::Output> {
        if *self.end() >= slice.len() { None } else { self.into_slice_range().get(slice) }
    }
    #[inline]
    fn get_mut(self, slice: &mut str) -> Option<&mut Self::Output> {
        if *self.end() >= slice.len() { None } else { self.into_slice_range().get_mut(slice) }
    }
    #[inline]
    unsafe fn get_unchecked(self, slice: *const str) -> *const Self::Output {
        // SAFETY: the caller must uphold the safety contract for `get_unchecked`.
        unsafe { self.into_slice_range().get_unchecked(slice) }
    }
    #[inline]
    unsafe fn get_unchecked_mut(self, slice: *mut str) -> *mut Self::Output {
        // SAFETY: the caller must uphold the safety contract for `get_unchecked_mut`.
        unsafe { self.into_slice_range().get_unchecked_mut(slice) }
    }
    #[inline]
    fn index(self, slice: &str) -> &Self::Output {
        let Self { mut start, mut end, exhausted } = self;
        let len = slice.len();
        if end < len {
            end = end + 1;
            start = if exhausted { end } else { start };
            if start <= end && slice.is_char_boundary(start) && slice.is_char_boundary(end) {
                // SAFETY: just checked that `start` and `end` are on a char boundary,
                // and we are passing in a safe reference, so the return value will also be one.
                // We also checked char boundaries, so this is valid UTF-8.
                unsafe { return &*(start..end).get_unchecked(slice) }
            }
        }

        super::slice_error_fail(slice, start, end)
    }
    #[inline]
    fn index_mut(self, slice: &mut str) -> &mut Self::Output {
        let Self { mut start, mut end, exhausted } = self;
        let len = slice.len();
        if end < len {
            end = end + 1;
            start = if exhausted { end } else { start };
            if start <= end && slice.is_char_boundary(start) && slice.is_char_boundary(end) {
                // SAFETY: just checked that `start` and `end` are on a char boundary,
                // and we are passing in a safe reference, so the return value will also be one.
                // We also checked char boundaries, so this is valid UTF-8.
                unsafe { return &mut *(start..end).get_unchecked_mut(slice) }
            }
        }

        super::slice_error_fail(slice, start, end)
    }
}

#[stable(feature = "new_range_inclusive_api", since = "1.95.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const unsafe impl SliceIndex<str> for range::RangeInclusive<usize> {
    type Output = str;
    #[inline]
    fn get(self, slice: &str) -> Option<&Self::Output> {
        ops::RangeInclusive::from(self).get(slice)
    }
    #[inline]
    fn get_mut(self, slice: &mut str) -> Option<&mut Self::Output> {
        ops::RangeInclusive::from(self).get_mut(slice)
    }
    #[inline]
    unsafe fn get_unchecked(self, slice: *const str) -> *const Self::Output {
        // SAFETY: the caller must uphold the safety contract for `get_unchecked`.
        unsafe { ops::RangeInclusive::from(self).get_unchecked(slice) }
    }
    #[inline]
    unsafe fn get_unchecked_mut(self, slice: *mut str) -> *mut Self::Output {
        // SAFETY: the caller must uphold the safety contract for `get_unchecked_mut`.
        unsafe { ops::RangeInclusive::from(self).get_unchecked_mut(slice) }
    }
    #[inline]
    fn index(self, slice: &str) -> &Self::Output {
        ops::RangeInclusive::from(self).index(slice)
    }
    #[inline]
    fn index_mut(self, slice: &mut str) -> &mut Self::Output {
        ops::RangeInclusive::from(self).index_mut(slice)
    }
}

/// 实现子串切片，语法是 `&self[..= end]` 或 `&mut
/// self[..= end]`。
///
/// 返回给定字符串在字节范围 \[0, `end`\] 内的一个切片。
/// 等价于 `&self [0 .. end + 1]`，除非 `end` 是
/// `usize` 的最大值。
///
/// 这个操作是 *O*(1) 的。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果 `end` 没有指向某个字符的结束字节偏移
/// （`end + 1` 要么是一个起始字节偏移，由
/// `is_char_boundary` 定义，要么等于 `len`），或者如果 `end >= len`，就会触发 panic。
#[stable(feature = "inclusive_range", since = "1.26.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const unsafe impl SliceIndex<str> for ops::RangeToInclusive<usize> {
    type Output = str;
    #[inline]
    fn get(self, slice: &str) -> Option<&Self::Output> {
        (0..=self.end).get(slice)
    }
    #[inline]
    fn get_mut(self, slice: &mut str) -> Option<&mut Self::Output> {
        (0..=self.end).get_mut(slice)
    }
    #[inline]
    unsafe fn get_unchecked(self, slice: *const str) -> *const Self::Output {
        // SAFETY: the caller must uphold the safety contract for `get_unchecked`.
        unsafe { (0..=self.end).get_unchecked(slice) }
    }
    #[inline]
    unsafe fn get_unchecked_mut(self, slice: *mut str) -> *mut Self::Output {
        // SAFETY: the caller must uphold the safety contract for `get_unchecked_mut`.
        unsafe { (0..=self.end).get_unchecked_mut(slice) }
    }
    #[inline]
    fn index(self, slice: &str) -> &Self::Output {
        (0..=self.end).index(slice)
    }
    #[inline]
    fn index_mut(self, slice: &mut str) -> &mut Self::Output {
        (0..=self.end).index_mut(slice)
    }
}

/// 实现子串切片，语法是 `&self[..= last]` 或 `&mut
/// self[..= last]`。
///
/// 返回给定字符串在字节范围 \[0, `last`\] 内的一个切片。
/// 等价于 `&self [0 .. last + 1]`，除非 `last` 是
/// `usize` 的最大值。
///
/// 这个操作是 *O*(1) 的。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果 `last` 没有指向某个字符的结束字节偏移
/// （`last + 1` 要么是一个起始字节偏移，由
/// `is_char_boundary` 定义，要么等于 `len`），或者如果 `last >= len`，就会触发 panic。
#[stable(feature = "new_range_to_inclusive_api", since = "1.96.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const unsafe impl SliceIndex<str> for range::RangeToInclusive<usize> {
    type Output = str;
    #[inline]
    fn get(self, slice: &str) -> Option<&Self::Output> {
        (0..=self.last).get(slice)
    }
    #[inline]
    fn get_mut(self, slice: &mut str) -> Option<&mut Self::Output> {
        (0..=self.last).get_mut(slice)
    }
    #[inline]
    unsafe fn get_unchecked(self, slice: *const str) -> *const Self::Output {
        // SAFETY: the caller must uphold the safety contract for `get_unchecked`.
        unsafe { (0..=self.last).get_unchecked(slice) }
    }
    #[inline]
    unsafe fn get_unchecked_mut(self, slice: *mut str) -> *mut Self::Output {
        // SAFETY: the caller must uphold the safety contract for `get_unchecked_mut`.
        unsafe { (0..=self.last).get_unchecked_mut(slice) }
    }
    #[inline]
    fn index(self, slice: &str) -> &Self::Output {
        (0..=self.last).index(slice)
    }
    #[inline]
    fn index_mut(self, slice: &mut str) -> &mut Self::Output {
        (0..=self.last).index_mut(slice)
    }
}

/// 从一个字符串解析出一个值
///
/// `FromStr` 的 [`from_str`] 方法经常被隐式地使用，这是通过
/// [`str`] 的 [`parse`] 方法。示例请参阅 [`parse`] 的文档。
///
/// [`from_str`]: FromStr::from_str
/// [`parse`]: str::parse
///
/// `FromStr` 没有生命周期参数，所以你只能解析那些
/// 自身也不含生命周期参数的类型。换句话说，你可以
/// 用 `FromStr` 解析一个 `i32`，但不能解析 `&i32`。你可以解析一个
/// 含有 `i32` 的结构体，但不能解析含有 `&i32` 的结构体。
///
/// # <a id="input-format-and-round-tripping"></a>输入格式和往返转换
///
/// 一个类型的 `FromStr` 实现所期望的输入格式取决于这个类型。请查看
/// 这个类型的文档，了解它知道如何解析的输入格式。注意，一个
/// 类型的 `FromStr` 实现的输入格式不一定能接受它的
/// `Display` 实现的输出格式；即使能接受，`Display` 实现也可能不是无损的，
/// 所以往返转换可能会丢失信息。
///
/// 不过，如果一个类型有一个无损的 `Display` 实现，它的输出
/// 是为了方便机器解析而不只是为了给人看的，那么这个类型可能
/// 会在 `FromStr` 中接受同样的格式，并在文档中说明这种用法。如果同时有 `Display` 和
/// `FromStr` 实现，而 `Display` 的结果不能用 `FromStr` 解析，
/// 可能会让用户感到意外。
///
/// # <a id="examples"></a>示例
///
/// 在一个示例类型 `Point` 上实现 `FromStr` 的基本写法：
///
/// ```
/// use std::str::FromStr;
///
/// #[derive(Debug, PartialEq)]
/// struct Point {
///     x: i32,
///     y: i32
/// }
///
/// #[derive(Debug, PartialEq, Eq)]
/// struct ParsePointError;
///
/// impl FromStr for Point {
///     type Err = ParsePointError;
///
///     fn from_str(s: &str) -> Result<Self, Self::Err> {
///         let (x, y) = s
///             .strip_prefix('(')
///             .and_then(|s| s.strip_suffix(')'))
///             .and_then(|s| s.split_once(','))
///             .ok_or(ParsePointError)?;
///
///         let x_fromstr = x.parse::<i32>().map_err(|_| ParsePointError)?;
///         let y_fromstr = y.parse::<i32>().map_err(|_| ParsePointError)?;
///
///         Ok(Point { x: x_fromstr, y: y_fromstr })
///     }
/// }
///
/// let expected = Ok(Point { x: 1, y: 2 });
/// // Explicit call
/// assert_eq!(Point::from_str("(1,2)"), expected);
/// // Implicit calls, through parse
/// assert_eq!("(1,2)".parse(), expected);
/// assert_eq!("(1,2)".parse::<Point>(), expected);
/// // Invalid input string
/// assert!(Point::from_str("(1 2)").is_err());
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
pub const trait FromStr: Sized {
    /// 解析时可能返回的关联错误。
    #[stable(feature = "rust1", since = "1.0.0")]
    type Err;

    /// 解析字符串 `s`，返回这个类型的一个值。
    ///
    /// 如果解析成功，把值放在 [`Ok`] 里返回，否则
    /// 当字符串格式不正确时，返回一个错误，放在
    /// [`Err`] 里。这个错误的类型取决于 trait 的具体实现。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 用实现了 `FromStr` 的类型 [`i32`] 做基本用法演示：
    ///
    /// ```
    /// use std::str::FromStr;
    ///
    /// let s = "5";
    /// let x = i32::from_str(s).unwrap();
    ///
    /// assert_eq!(5, x);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "from_str_method"]
    fn from_str(s: &str) -> Result<Self, Self::Err>;
}

#[stable(feature = "rust1", since = "1.0.0")]
impl FromStr for bool {
    type Err = ParseBoolError;

    /// 从一个字符串解析出一个 `bool`。
    ///
    /// 唯一接受的值是 `"true"` 和 `"false"`。任何其他输入
    /// 都会返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::str::FromStr;
    ///
    /// assert_eq!(FromStr::from_str("true"), Ok(true));
    /// assert_eq!(FromStr::from_str("false"), Ok(false));
    /// assert!(<bool as FromStr>::from_str("not even a boolean").is_err());
    /// ```
    ///
    /// 注意，在很多情况下，用 `str` 上的 `.parse()` 方法更合适。
    ///
    /// ```
    /// assert_eq!("true".parse(), Ok(true));
    /// assert_eq!("false".parse(), Ok(false));
    /// assert!("not even a boolean".parse::<bool>().is_err());
    /// ```
    #[inline]
    fn from_str(s: &str) -> Result<bool, ParseBoolError> {
        match s {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(ParseBoolError),
        }
    }
}
