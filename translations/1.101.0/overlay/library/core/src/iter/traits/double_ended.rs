use crate::array;
use crate::marker::Destruct;
use crate::num::NonZero;
use crate::ops::{ControlFlow, Try};

/// 一种能从两头给出元素的迭代器（逐个提供元素的工具）。
///
/// 实现了 `DoubleEndedIterator` 的类型有一种额外能力，
/// 这是实现了 [`Iterator`] 的类型所没有的能力：它还能
/// 从后面取出 `Item`，而不只是从前面。
///
/// 要注意的是，往前和往后作用的是同一个范围，
/// 而且不会交叉：当它们在中间相遇时，遍历就结束了。
///
/// 和 [`Iterator`] 的约定类似：一旦某个
/// `DoubleEndedIterator` 的 [`next_back()`] 返回了 [`None`]，之后再调用它，
/// 可能再也不会返回 [`Some`]，也可能还会返回。就这一点而言，[`next()`] 和
/// [`next_back()`] 可以互换。
///
/// [`next_back()`]: DoubleEndedIterator::next_back
/// [`next()`]: Iterator::next
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// let numbers = vec![1, 2, 3, 4, 5, 6];
///
/// let mut iter = numbers.iter();
///
/// assert_eq!(Some(&1), iter.next());
/// assert_eq!(Some(&6), iter.next_back());
/// assert_eq!(Some(&5), iter.next_back());
/// assert_eq!(Some(&2), iter.next());
/// assert_eq!(Some(&3), iter.next());
/// assert_eq!(Some(&4), iter.next());
/// assert_eq!(None, iter.next());
/// assert_eq!(None, iter.next_back());
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "DoubleEndedIterator"]
#[rustc_const_unstable(feature = "const_iter", issue = "92476")]
pub const trait DoubleEndedIterator: [const] Iterator {
    /// 从迭代器的末尾移除并返回一个元素。
    ///
    /// 没有更多元素时返回 `None`。
    ///
    /// [trait 本身的文档][trait-level]里有更多细节。
    ///
    /// [trait-level]: DoubleEndedIterator
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let numbers = vec![1, 2, 3, 4, 5, 6];
    ///
    /// let mut iter = numbers.iter();
    ///
    /// assert_eq!(Some(&1), iter.next());
    /// assert_eq!(Some(&6), iter.next_back());
    /// assert_eq!(Some(&5), iter.next_back());
    /// assert_eq!(Some(&2), iter.next());
    /// assert_eq!(Some(&3), iter.next());
    /// assert_eq!(Some(&4), iter.next());
    /// assert_eq!(None, iter.next());
    /// assert_eq!(None, iter.next_back());
    /// ```
    ///
    /// # <a id="remarks"></a>备注
    ///
    /// `DoubleEndedIterator` 的方法给出的元素，可能和
    /// [`Iterator`] 的方法给出的元素不同：
    ///
    /// ```
    /// let vec = vec![(1, 'a'), (1, 'b'), (1, 'c'), (2, 'a'), (2, 'b')];
    /// let uniq_by_fst_comp = || {
    ///     let mut seen = std::collections::HashSet::new();
    ///     vec.iter().copied().filter(move |x| seen.insert(x.0))
    /// };
    ///
    /// assert_eq!(uniq_by_fst_comp().last(), Some((2, 'a')));
    /// assert_eq!(uniq_by_fst_comp().next_back(), Some((2, 'b')));
    ///
    /// assert_eq!(
    ///     uniq_by_fst_comp().fold(vec![], |mut v, x| {v.push(x); v}),
    ///     vec![(1, 'a'), (2, 'a')]
    /// );
    /// assert_eq!(
    ///     uniq_by_fst_comp().rfold(vec![], |mut v, x| {v.push(x); v}),
    ///     vec![(2, 'b'), (1, 'c')]
    /// );
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn next_back(&mut self) -> Option<Self::Item>;

    /// 从迭代器的末尾往前推进，并返回一个数组，里面装着接下来的
    /// `N` 个值（保持它们原本的先后顺序）。
    ///
    /// 如果剩余的元素不够填满这个数组，就返回 `Err`，
    /// 里面是一个能遍历剩余元素的迭代器。
    ///
    /// 注意：这并不等价于 `iter.rev().next_chunk()`，因为这个方法
    /// 从迭代器的末尾取元素，并且保持这些元素在原来的迭代器中
    /// 出现时的先后顺序。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(iter_next_chunk)]
    ///
    /// let mut iter = "lorem".chars();
    ///
    /// assert_eq!(iter.next_chunk_back().unwrap(), ['e', 'm']);              // N is inferred as 2
    /// assert_eq!(iter.next_chunk_back().unwrap(), ['l', 'o', 'r']);         // N is inferred as 3
    /// assert_eq!(iter.next_chunk_back::<4>().unwrap_err().as_slice(), &[]); // N is explicitly 4
    /// ```
    ///
    /// 拆分一个字符串，并按顺序取出最后三项。
    ///
    /// ```
    /// #![feature(iter_next_chunk)]
    ///
    /// let quote = "not all those who wander are lost";
    /// let [first, second, third] = quote.split_whitespace().next_chunk_back().unwrap();
    /// assert_eq!(first, "wander");
    /// assert_eq!(second, "are");
    /// assert_eq!(third, "lost");
    /// ```
    #[inline]
    #[unstable(feature = "iter_next_chunk", issue = "98326")]
    #[rustc_non_const_trait_method]
    fn next_chunk_back<const N: usize>(
        &mut self,
    ) -> Result<[Self::Item; N], array::IntoIter<Self::Item, N>>
    where
        Self: Sized,
    {
        crate::array::iter_next_chunk_back(self)
    }

    /// 从末尾那头让迭代器前进 `n` 个元素。
    ///
    /// `advance_back_by` 是 [`advance_by`] 的反向版本。这个方法会
    /// 立即跳过从末尾开始的 `n` 个元素，做法是调用 [`next_back`]，最多
    /// 调用 `n` 次，直到遇到 [`None`] 为止。
    ///
    /// `advance_back_by(n)` 会返回 `Ok(())`，前提是迭代器成功地
    /// 推进了 `n` 个元素；如果遇到了 [`None`]，则返回一个 `Err(NonZero<usize>)`，值为 `k`；这里的 `k`
    /// 表示因为迭代器已经用完而无法再推进的剩余步数。
    /// 如果 `self` 是空的，并且 `n` 不为零，那么它会返回 `Err(n)`。
    /// 否则，`k` 总是小于 `n`。
    ///
    /// 调用 `advance_back_by(0)` 也可能做一些有实际意义的工作。例如，[`Flatten`] 可以推进它的
    /// 外层迭代器，直到找到一个不为空的内层迭代器，这样一来，它往往
    /// 就能返回比初始状态时更准确的 `size_hint()`。
    ///
    /// [`advance_by`]: Iterator::advance_by
    /// [`Flatten`]: crate::iter::Flatten
    /// [`next_back`]: DoubleEndedIterator::next_back
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(iter_advance_by)]
    ///
    /// use std::num::NonZero;
    ///
    /// let a = [3, 4, 5, 6];
    /// let mut iter = a.iter();
    ///
    /// assert_eq!(iter.advance_back_by(2), Ok(()));
    /// assert_eq!(iter.next_back(), Some(&4));
    /// assert_eq!(iter.advance_back_by(0), Ok(()));
    /// assert_eq!(iter.advance_back_by(100), Err(NonZero::new(99).unwrap())); // only `&3` was skipped
    /// ```
    ///
    /// [`Ok(())`]: Ok
    /// [`Err(k)`]: Err
    #[inline]
    #[unstable(feature = "iter_advance_by", issue = "77404")]
    #[rustc_non_const_trait_method]
    fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
        /// 一个辅助 trait（规定类型需提供哪些能力的约定），用来为 `Sized` 的迭代器通过 `try_rfold` 对 `advance_back_by` 做特化（针对特定类型提供专门的实现）。
        trait SpecAdvanceBackBy {
            fn spec_advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>>;
        }

        impl<I: DoubleEndedIterator + ?Sized> SpecAdvanceBackBy for I {
            default fn spec_advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
                for i in 0..n {
                    if self.next_back().is_none() {
                        // SAFETY: `i` is always less than `n`.
                        return Err(unsafe { NonZero::new_unchecked(n - i) });
                    }
                }
                Ok(())
            }
        }

        impl<I: DoubleEndedIterator> SpecAdvanceBackBy for I {
            fn spec_advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
                let Some(n) = NonZero::new(n) else {
                    return Ok(());
                };

                let res = self.try_rfold(n, |n, _| NonZero::new(n.get() - 1));

                match res {
                    None => Ok(()),
                    Some(n) => Err(n),
                }
            }
        }

        self.spec_advance_back_by(n)
    }

    /// 返回迭代器中从末尾数第 `n` 个元素。
    ///
    /// 它基本上就是 [`Iterator::nth()`] 的反向版本。
    /// 不过，和大多数按下标取值的操作一样，计数是从零开始的，所以
    /// `nth_back(0)` 返回从末尾数的第一个值，`nth_back(1)` 返回
    /// 第二个，依此类推。
    ///
    /// 注意，从末尾到被返回的那个元素之间的所有元素都会被
    /// 消耗掉，包括被返回的那个元素。这也意味着，在同一个迭代器上多次调用
    /// `nth_back(0)` 每次都会得到不同的
    /// 元素。
    ///
    /// `nth_back()` 会返回 [`None`]，条件是 `n` 大于或等于
    /// 迭代器的长度。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    /// assert_eq!(a.iter().nth_back(2), Some(&1));
    /// ```
    ///
    /// 多次调用 `nth_back()` 并不会让迭代器倒回去：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let mut iter = a.iter();
    ///
    /// assert_eq!(iter.nth_back(1), Some(&2));
    /// assert_eq!(iter.nth_back(1), None);
    /// ```
    ///
    /// 如果元素少于 `n + 1` 个，就返回 `None`：
    ///
    /// ```
    /// let a = [1, 2, 3];
    /// assert_eq!(a.iter().nth_back(10), None);
    /// ```
    #[inline]
    #[stable(feature = "iter_nth_back", since = "1.37.0")]
    #[rustc_non_const_trait_method]
    fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
        self.advance_back_by(n).ok()?;
        self.next_back()
    }

    /// 这是 [`Iterator::try_fold()`] 的反向版本：它
    /// 从迭代器的末尾开始取元素。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = ["1", "2", "3"];
    /// let sum = a.iter()
    ///     .map(|&s| s.parse::<i32>())
    ///     .try_rfold(0, |acc, x| x.and_then(|y| Ok(acc + y)));
    /// assert_eq!(sum, Ok(6));
    /// ```
    ///
    /// 短路（一有结果就立刻停下）：
    ///
    /// ```
    /// let a = ["1", "rust", "3"];
    /// let mut it = a.iter();
    /// let sum = it
    ///     .by_ref()
    ///     .map(|&s| s.parse::<i32>())
    ///     .try_rfold(0, |acc, x| x.and_then(|y| Ok(acc + y)));
    /// assert!(sum.is_err());
    ///
    /// // Because it short-circuited, the remaining elements are still
    /// // available through the iterator.
    /// assert_eq!(it.next_back(), Some(&"1"));
    /// ```
    #[inline]
    #[stable(feature = "iterator_try_fold", since = "1.27.0")]
    fn try_rfold<B, F, R>(&mut self, init: B, mut f: F) -> R
    where
        Self: Sized,
        F: [const] FnMut(B, Self::Item) -> R + [const] Destruct,
        R: [const] Try<Output = B>,
    {
        let mut accum = init;
        while let Some(x) = self.next_back() {
            accum = f(accum, x)?;
        }
        try { accum }
    }

    /// 一个迭代器方法，它把迭代器中的元素归并（把一组值一步步算成一个值）成一个
    /// 最终的值，从末尾开始。
    ///
    /// 这是 [`Iterator::fold()`] 的反向版本：它
    /// 从迭代器的末尾开始取元素。
    ///
    /// `rfold()` 接受两个参数：一个初始值，和一个有两个
    /// 参数的闭包（作为参数传进来的函数）：一个“累加器”（用来累计结果的值），和一个元素。这个闭包返回
    /// 累加器在下一轮迭代时应该具有的值。
    ///
    /// 初始值就是累加器在第一次
    /// 调用时具有的值。
    ///
    /// 对迭代器的每个元素都应用过这个闭包之后，`rfold()`
    /// 返回累加器。
    ///
    /// 这种操作有时也被称为 'reduce'（归约）或 'inject'。
    ///
    /// 每当你有一个装着某些东西的集合，并想
    /// 从中得出单个值时，折叠（fold，把许多值一步步合并成一个值）就很有用。
    ///
    /// 注意：`rfold()` 按*右结合*的方式合并元素。对于满足结合律的
    /// 运算符（比如 `+`），元素合并的先后顺序并不重要；但对于不满足结合律的
    /// 运算符（比如 `-`），顺序就会影响最终结果。
    /// 想了解 `rfold()` 的*左结合*版本，请看 [`Iterator::fold()`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// // the sum of all of the elements of a
    /// let sum = a.iter()
    ///            .rfold(0, |acc, &x| acc + x);
    ///
    /// assert_eq!(sum, 6);
    /// ```
    ///
    /// 这个例子展示了 `rfold()` 右结合的特点：
    /// 它从一个初始值开始构建一个字符串，
    /// 然后依次处理每个元素，从末尾一直到最前面：
    ///
    /// ```
    /// let numbers = [1, 2, 3, 4, 5];
    ///
    /// let zero = "0".to_string();
    ///
    /// let result = numbers.iter().rfold(zero, |acc, &x| {
    ///     format!("({x} + {acc})")
    /// });
    ///
    /// assert_eq!(result, "(1 + (2 + (3 + (4 + (5 + 0)))))");
    /// ```
    #[doc(alias = "foldr")]
    #[inline]
    #[stable(feature = "iter_rfold", since = "1.27.0")]
    fn rfold<B, F>(mut self, init: B, mut f: F) -> B
    where
        Self: Sized + [const] Destruct,
        F: [const] FnMut(B, Self::Item) -> B + [const] Destruct,
    {
        let mut accum = init;
        while let Some(x) = self.next_back() {
            accum = f(accum, x);
        }
        accum
    }

    /// 从迭代器的末尾开始，查找一个满足谓词（返回 true 或 false 的判断函数）的元素。
    ///
    /// `rfind()` 接受一个返回 `true` 或 `false` 的闭包（作为参数传进来的函数）。它
    /// 从末尾开始，把这个闭包应用到迭代器的每个元素上；如果其中任何一个
    /// 元素让闭包返回 `true`，那么 `rfind()` 就返回 [`Some(element)`]。如果它们全都返回
    /// `false`，它就返回 [`None`]。
    ///
    /// `rfind()` 是短路的（一有结果就立刻停下）；换句话说，它一旦
    /// 发现闭包返回 `true`，就会马上停止处理。
    ///
    /// 因为 `rfind()` 接受的是一个引用，而许多迭代器遍历的是
    /// 引用，这就会带来一种可能让人困惑的情况：
    /// 传进去的参数是一个双重引用。在下面的
    /// 例子中可以看到这种效果，即 `&&x`。
    ///
    /// [`Some(element)`]: Some
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// assert_eq!(a.into_iter().rfind(|&x| x == 2), Some(2));
    /// assert_eq!(a.into_iter().rfind(|&x| x == 5), None);
    /// ```
    ///
    /// 遍历引用：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// // `iter()` yields references i.e. `&i32` and `rfind()` takes a
    /// // reference to each element.
    /// assert_eq!(a.iter().rfind(|&&x| x == 2), Some(&2));
    /// assert_eq!(a.iter().rfind(|&&x| x == 5), None);
    /// ```
    ///
    /// 遇到第一个 `true` 就停下：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let mut iter = a.iter();
    ///
    /// assert_eq!(iter.rfind(|&&x| x == 2), Some(&2));
    ///
    /// // we can still use `iter`, as there are more elements.
    /// assert_eq!(iter.next_back(), Some(&1));
    /// ```
    #[inline]
    #[stable(feature = "iter_rfind", since = "1.27.0")]
    fn rfind<P>(&mut self, predicate: P) -> Option<Self::Item>
    where
        Self: Sized,
        P: [const] FnMut(&Self::Item) -> bool + [const] Destruct,
        Self::Item: [const] Destruct,
    {
        #[inline]
        #[rustc_const_unstable(feature = "const_iter", issue = "92476")]
        const fn check<T>(
            mut predicate: impl [const] FnMut(&T) -> bool + [const] Destruct,
        ) -> impl [const] FnMut((), T) -> ControlFlow<T> + [const] Destruct
        where
            T: [const] Destruct,
        {
            const move |(), x| {
                if predicate(&x) { ControlFlow::Break(x) } else { ControlFlow::Continue(()) }
            }
        }

        self.try_rfold((), check(predicate)).break_value()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, I: DoubleEndedIterator + ?Sized> DoubleEndedIterator for &'a mut I {
    fn next_back(&mut self) -> Option<I::Item> {
        (**self).next_back()
    }
    fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
        (**self).advance_back_by(n)
    }
    fn nth_back(&mut self, n: usize) -> Option<I::Item> {
        (**self).nth_back(n)
    }
    fn rfold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.spec_rfold(init, f)
    }
    fn try_rfold<B, F, R>(&mut self, init: B, f: F) -> R
    where
        F: FnMut(B, Self::Item) -> R,
        R: Try<Output = B>,
    {
        self.spec_try_rfold(init, f)
    }
}

/// 辅助 trait（规定类型需提供哪些能力的约定），用来为 `&mut I where I: Sized` 特化（针对特定类型提供专门的实现）`rfold` 和 `rtry_fold`
trait DoubleEndedIteratorRefSpec: DoubleEndedIterator {
    fn spec_rfold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B;

    fn spec_try_rfold<B, F, R>(&mut self, init: B, f: F) -> R
    where
        F: FnMut(B, Self::Item) -> R,
        R: Try<Output = B>;
}

impl<I: DoubleEndedIterator + ?Sized> DoubleEndedIteratorRefSpec for &mut I {
    default fn spec_rfold<B, F>(self, init: B, mut f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        let mut accum = init;
        while let Some(x) = self.next_back() {
            accum = f(accum, x);
        }
        accum
    }

    default fn spec_try_rfold<B, F, R>(&mut self, init: B, mut f: F) -> R
    where
        F: FnMut(B, Self::Item) -> R,
        R: Try<Output = B>,
    {
        let mut accum = init;
        while let Some(x) = self.next_back() {
            accum = f(accum, x)?;
        }
        try { accum }
    }
}

impl<I: DoubleEndedIterator> DoubleEndedIteratorRefSpec for &mut I {
    impl_fold_via_try_fold! { spec_rfold -> spec_try_rfold }

    fn spec_try_rfold<B, F, R>(&mut self, init: B, f: F) -> R
    where
        F: FnMut(B, Self::Item) -> R,
        R: Try<Output = B>,
    {
        (**self).try_rfold(init, f)
    }
}
