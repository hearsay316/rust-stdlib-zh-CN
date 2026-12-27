use crate::fmt;
use crate::iter::FusedIterator;

/// 创建一个迭代器（逐个提供元素的工具），它从一个初始元素出发，
/// 由前一个元素算出后一个元素。
///
/// 这个迭代器保存着一个可选的元素（`Option<T>`，也就是一个可能装着值、也可能为空的值），以及一个后继闭包（`impl FnMut(&T) -> Option<T>`，负责根据当前元素算出下一个元素）。
/// 它的 `next` 方法会返回保存的那个可选元素，并且
/// 如果它是 `Some(val)`，就用 `&val` 调用保存的闭包，算出它的后继并存起来。
/// 这个迭代器会依次把闭包作用到保存的可选值中的值上，直到这个可选值变成 `None`。
/// 这也意味着，一旦保存的可选值变成了 `None`，它就会一直是 `None`，
/// 因为闭包不会再被调用，所以创建出来的迭代器是一个 [`FusedIterator`]（用完之后会一直返回空值的迭代器）。
/// 这个迭代器给出的元素，就是初始元素，以及由后继闭包依次算出的它的所有后继。
///
/// ```
/// use std::iter::successors;
///
/// let powers_of_10 = successors(Some(1_u16), |n| n.checked_mul(10));
/// assert_eq!(powers_of_10.collect::<Vec<_>>(), &[1, 10, 100, 1_000, 10_000]);
/// ```
#[stable(feature = "iter_successors", since = "1.34.0")]
#[rustc_diagnostic_item = "iter_successors"]
pub fn successors<T, F>(first: Option<T>, succ: F) -> Successors<T, F>
where
    F: FnMut(&T) -> Option<T>,
{
    // If this function returned `impl Iterator<Item=T>`
    // it could be based on `from_fn` and not need a dedicated type.
    // However having a named `Successors<T, F>` type allows it to be `Clone` when `T` and `F` are.
    Successors { next: first, succ }
}

/// 一个迭代器（逐个提供元素的工具），它从一个初始元素出发，
/// 由前一个元素算出后一个元素。
///
/// 这个 `struct` 是由 [`iter::successors()`] 函数创建的。
/// 更多内容请看它的文档。
///
/// [`iter::successors()`]: successors
#[derive(Clone)]
#[stable(feature = "iter_successors", since = "1.34.0")]
pub struct Successors<T, F> {
    next: Option<T>,
    succ: F,
}

#[stable(feature = "iter_successors", since = "1.34.0")]
impl<T, F> Iterator for Successors<T, F>
where
    F: FnMut(&T) -> Option<T>,
{
    type Item = T;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let item = self.next.take()?;
        self.next = (self.succ)(&item);
        Some(item)
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.next.is_some() { (1, None) } else { (0, Some(0)) }
    }
}

#[stable(feature = "iter_successors", since = "1.34.0")]
impl<T, F> FusedIterator for Successors<T, F> where F: FnMut(&T) -> Option<T> {}

#[stable(feature = "iter_successors", since = "1.34.0")]
impl<T: fmt::Debug, F> fmt::Debug for Successors<T, F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Successors").field("next", &self.next).finish()
    }
}
