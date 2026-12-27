use crate::iter::{FusedIterator, TrustedLen};
use crate::num::NonZero;

/// 创建一个新的迭代器（逐个提供元素的工具），它无穷无尽地重复同一个元素。
///
/// `repeat()` 函数会把单个值一遍又一遍地重复下去。
///
/// 像 `repeat()` 这样的无限迭代器，常常和适配器（adapter，套在迭代器外面、改变它行为的工具）一起使用，比如
/// [`Iterator::take()`]，目的是让它们变成有限的。
///
/// 如果你事先知道要重复多少次，可以考虑改用 [`repeat_n()`]，
/// 因为它效率更高，也能更清楚地表达你的意图。
///
/// 如果你只是想把一个字符或字符串重复指定的次数，请改用 [`str::repeat()`]，而不是这个函数；这个次数就是
/// `n`。
///
/// 如果你需要的迭代器，其元素类型没有实现 `Clone`，
/// 或者你不想把要重复的那个元素一直留在内存里，那么可以
/// 改用 [`repeat_with()`] 函数。
///
/// [`repeat_n()`]: crate::iter::repeat_n
/// [`repeat_with()`]: crate::iter::repeat_with
/// [`str::repeat()`]: ../../std/primitive.str.html#method.repeat
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// use std::iter;
///
/// // the number four 4ever:
/// let mut fours = iter::repeat(4);
///
/// assert_eq!(Some(4), fours.next());
/// assert_eq!(Some(4), fours.next());
/// assert_eq!(Some(4), fours.next());
/// assert_eq!(Some(4), fours.next());
/// assert_eq!(Some(4), fours.next());
///
/// // yup, still four
/// assert_eq!(Some(4), fours.next());
/// ```
///
/// 用 [`Iterator::take()`] 让它变成有限的：
///
/// ```
/// use std::iter;
///
/// // that last example was too many fours. Let's only have four fours.
/// let mut four_fours = iter::repeat(4).take(4);
///
/// assert_eq!(Some(4), four_fours.next());
/// assert_eq!(Some(4), four_fours.next());
/// assert_eq!(Some(4), four_fours.next());
/// assert_eq!(Some(4), four_fours.next());
///
/// // ... and now we're done
/// assert_eq!(None, four_fours.next());
/// ```
#[inline]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "iter_repeat"]
pub fn repeat<T: Clone>(elt: T) -> Repeat<T> {
    Repeat { element: elt }
}

/// 一个迭代器（逐个提供元素的工具），它无穷无尽地重复同一个元素。
///
/// 这个 `struct` 是由 [`repeat()`] 函数创建的。更多内容请看它的文档。
#[derive(Clone, Debug)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct Repeat<A> {
    element: A,
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<A: Clone> Iterator for Repeat<A> {
    type Item = A;

    #[inline]
    fn next(&mut self) -> Option<A> {
        Some(self.element.clone())
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (usize::MAX, None)
    }

    #[inline]
    fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
        // Advancing an infinite iterator of a single element is a no-op.
        let _ = n;
        Ok(())
    }

    #[inline]
    fn nth(&mut self, n: usize) -> Option<A> {
        let _ = n;
        Some(self.element.clone())
    }

    /// 消耗掉这个迭代器，然后引发 panic（程序报错并中止）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 这个方法总是会引发 panic，因为 `Repeat` 是无限的。
    #[track_caller]
    fn last(self) -> Option<A> {
        panic!("iterator is infinite");
    }

    /// 消耗掉这个迭代器，然后引发 panic（程序报错并中止）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 这个方法总是会引发 panic，因为 `Repeat` 是无限的。
    #[track_caller]
    fn count(self) -> usize {
        panic!("iterator is infinite");
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<A: Clone> DoubleEndedIterator for Repeat<A> {
    #[inline]
    fn next_back(&mut self) -> Option<A> {
        Some(self.element.clone())
    }

    #[inline]
    fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
        // Advancing an infinite iterator of a single element is a no-op.
        let _ = n;
        Ok(())
    }

    #[inline]
    fn nth_back(&mut self, n: usize) -> Option<A> {
        let _ = n;
        Some(self.element.clone())
    }
}

#[stable(feature = "fused", since = "1.26.0")]
impl<A: Clone> FusedIterator for Repeat<A> {}

#[unstable(feature = "trusted_len", issue = "37572")]
unsafe impl<A: Clone> TrustedLen for Repeat<A> {}
