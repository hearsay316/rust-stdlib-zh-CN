use crate::fmt;
use crate::iter::{FusedIterator, TrustedLen};
use crate::ops::Try;

/// 创建一个新的迭代器（逐个提供元素的工具），它通过调用给定的闭包，无穷无尽地重复类型为 `A` 的
/// 元素；这个闭包叫做“重复器”（repeater），类型是 `F: FnMut() -> A`。
///
/// `repeat_with()` 函数会一遍又一遍地调用这个重复器。
///
/// 像 `repeat_with()` 这样的无限迭代器，常常和适配器（adapter，套在迭代器外面、改变它行为的工具）一起使用，比如
/// [`Iterator::take()`]，目的是让它们变成有限的。
///
/// 如果你需要的迭代器，其元素类型实现了 [`Clone`]，
/// 并且把源元素留在内存里也没关系，那么你应该改用
/// [`repeat()`] 函数。
///
/// 由 `repeat_with()` 产生的迭代器并不是 [`DoubleEndedIterator`]（从两端都能取元素的迭代器）。
/// 如果你需要让 `repeat_with()` 返回 [`DoubleEndedIterator`]，
/// 请在 GitHub 上开一个 issue（议题），说明你的使用场景。
///
/// [`repeat()`]: crate::iter::repeat
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// use std::iter;
///
/// // let's assume we have some value of a type that is not `Clone`
/// // or which we don't want to have in memory just yet because it is expensive:
/// #[derive(PartialEq, Debug)]
/// struct Expensive;
///
/// // a particular value forever:
/// let mut things = iter::repeat_with(|| Expensive);
///
/// assert_eq!(Some(Expensive), things.next());
/// assert_eq!(Some(Expensive), things.next());
/// assert_eq!(Some(Expensive), things.next());
/// assert_eq!(Some(Expensive), things.next());
/// assert_eq!(Some(Expensive), things.next());
/// ```
///
/// 使用会变化的变量，并让迭代器变成有限的：
///
/// ```rust
/// use std::iter;
///
/// // From the zeroth to the third power of two:
/// let mut curr = 1;
/// let mut pow2 = iter::repeat_with(|| { let tmp = curr; curr *= 2; tmp })
///                     .take(4);
///
/// assert_eq!(Some(1), pow2.next());
/// assert_eq!(Some(2), pow2.next());
/// assert_eq!(Some(4), pow2.next());
/// assert_eq!(Some(8), pow2.next());
///
/// // ... and now we're done
/// assert_eq!(None, pow2.next());
/// ```
#[inline]
#[stable(feature = "iterator_repeat_with", since = "1.28.0")]
#[rustc_diagnostic_item = "iter_repeat_with"]
pub fn repeat_with<A, F: FnMut() -> A>(repeater: F) -> RepeatWith<F> {
    RepeatWith { repeater }
}

/// 一个迭代器（逐个提供元素的工具），它通过调用给定的闭包，无穷无尽地重复类型为 `A` 的
/// 元素；这个闭包的类型是 `F: FnMut() -> A`。
///
/// 这个 `struct` 是由 [`repeat_with()`] 函数创建的。
/// 更多内容请看它的文档。
#[derive(Copy, Clone)]
#[stable(feature = "iterator_repeat_with", since = "1.28.0")]
pub struct RepeatWith<F> {
    repeater: F,
}

#[stable(feature = "iterator_repeat_with_debug", since = "1.68.0")]
impl<F> fmt::Debug for RepeatWith<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RepeatWith").finish_non_exhaustive()
    }
}

#[stable(feature = "iterator_repeat_with", since = "1.28.0")]
impl<A, F: FnMut() -> A> Iterator for RepeatWith<F> {
    type Item = A;

    #[inline]
    fn next(&mut self) -> Option<A> {
        Some((self.repeater)())
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (usize::MAX, None)
    }

    #[inline]
    fn try_fold<Acc, Fold, R>(&mut self, mut init: Acc, mut fold: Fold) -> R
    where
        Fold: FnMut(Acc, Self::Item) -> R,
        R: Try<Output = Acc>,
    {
        // This override isn't strictly needed, but avoids the need to optimize
        // away the `next`-always-returns-`Some` and emphasizes that the `?`
        // is the only way to exit the loop.

        loop {
            let item = (self.repeater)();
            init = fold(init, item)?;
        }
    }
}

#[stable(feature = "iterator_repeat_with", since = "1.28.0")]
impl<A, F: FnMut() -> A> FusedIterator for RepeatWith<F> {}

#[unstable(feature = "trusted_len", issue = "37572")]
unsafe impl<A, F: FnMut() -> A> TrustedLen for RepeatWith<F> {}
