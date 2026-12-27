use super::super::{
    ArrayChunks, ByRefSized, Chain, Cloned, Copied, Cycle, Enumerate, Filter, FilterMap, FlatMap,
    Flatten, Fuse, Inspect, Intersperse, IntersperseWith, Map, MapWhile, MapWindows, Peekable,
    Product, Rev, Scan, Skip, SkipWhile, StepBy, Sum, Take, TakeWhile, TrustedRandomAccessNoCoerce,
    Zip, try_process,
};
use super::TrustedLen;
use crate::array;
use crate::cmp::{self, KeyAndValue, Ordering};
use crate::marker::Destruct;
use crate::num::NonZero;
use crate::ops::{ChangeOutputType, ControlFlow, FromResidual, Residual, Try};

fn _assert_is_dyn_compatible(_: &dyn Iterator<Item = ()>) {}

/// 一个用来处理迭代器（逐个提供元素的工具）的 trait（规定类型需提供哪些能力的约定）。
///
/// 这是最主要的迭代器 trait。想更多地了解迭代器这个概念，
/// 请看[模块级文档][module-level documentation]。特别是，你
/// 可能想知道怎样[实现 `Iterator`][impl]。
///
/// [module-level documentation]: crate::iter
/// [impl]: crate::iter#implementing-iterator
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_on_unimplemented(
    on(
        Self = "core::ops::range::RangeTo<Idx>",
        note = "you might have meant to use a bounded `Range`"
    ),
    on(
        Self = "core::ops::range::RangeToInclusive<Idx>",
        note = "you might have meant to use a bounded `RangeInclusive`"
    ),
    label = "`{Self}` is not an iterator",
    message = "`{Self}` is not an iterator"
)]
#[doc(notable_trait(color = "transparent"))]
#[lang = "iterator"]
#[rustc_diagnostic_item = "Iterator"]
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[rustc_const_unstable(feature = "const_iter", issue = "92476")]
pub const trait Iterator {
    /// 被遍历的元素的类型。
    #[rustc_diagnostic_item = "IteratorItem"]
    #[stable(feature = "rust1", since = "1.0.0")]
    type Item;

    /// 让迭代器前进一步，并返回下一个值。
    ///
    /// 遍历结束时返回 [`None`]。具体的各个迭代器
    /// 实现可以选择恢复遍历，所以之后再次调用 `next()`
    /// 时，可能最终会在某个时刻重新开始返回 [`Some(Item)`]，也可能
    /// 永远不会。
    ///
    /// [`Some(Item)`]: Some
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let mut iter = a.into_iter();
    ///
    /// // A call to next() returns the next value...
    /// assert_eq!(Some(1), iter.next());
    /// assert_eq!(Some(2), iter.next());
    /// assert_eq!(Some(3), iter.next());
    ///
    /// // ... and then None once it's over.
    /// assert_eq!(None, iter.next());
    ///
    /// // More calls may or may not return `None`. Here, they always will.
    /// assert_eq!(None, iter.next());
    /// assert_eq!(None, iter.next());
    /// ```
    #[lang = "next"]
    #[stable(feature = "rust1", since = "1.0.0")]
    fn next(&mut self) -> Option<Self::Item>;

    /// 让迭代器前进一步，并返回一个数组，其中包含接下来的 `N` 个值。
    ///
    /// 如果剩余的元素不够填满这个数组，就返回 `Err`，
    /// 里面是一个能遍历剩余元素的迭代器。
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
    /// assert_eq!(iter.next_chunk().unwrap(), ['l', 'o']);              // N is inferred as 2
    /// assert_eq!(iter.next_chunk().unwrap(), ['r', 'e', 'm']);         // N is inferred as 3
    /// assert_eq!(iter.next_chunk::<4>().unwrap_err().as_slice(), &[]); // N is explicitly 4
    /// ```
    ///
    /// 拆分一个字符串，并取出前三项。
    ///
    /// ```
    /// #![feature(iter_next_chunk)]
    ///
    /// let quote = "not all those who wander are lost";
    /// let [first, second, third] = quote.split_whitespace().next_chunk().unwrap();
    /// assert_eq!(first, "not");
    /// assert_eq!(second, "all");
    /// assert_eq!(third, "those");
    /// ```
    #[inline]
    #[unstable(feature = "iter_next_chunk", issue = "98326")]
    fn next_chunk<const N: usize>(
        &mut self,
    ) -> Result<[Self::Item; N], array::IntoIter<Self::Item, N>>
    where
        Self: Sized,
    {
        array::iter_next_chunk(self)
    }

    /// 返回迭代器剩余长度的上下界。
    ///
    /// 具体来说，`size_hint()` 返回一个元组（tuple，把几个值按顺序打包在一起的东西），其中第一个元素
    /// 是下界，第二个元素是上界。
    ///
    /// 返回的元组的后半部分是一个 <code>[Option]<[usize]></code>。
    /// 这里的 [`None`] 表示：要么没有已知的上界，要么
    /// 上界超过了 [`usize`] 能表示的范围。
    ///
    /// # <a id="implementation-notes"></a>实现说明
    ///
    /// 并不强制要求迭代器的实现一定产出
    /// 所声明的元素个数。有问题的迭代器产出的元素可能少于下界，
    /// 也可能多于上界。
    ///
    /// `size_hint()` 主要是为了用于优化，比如
    /// 为迭代器的元素预留空间，但不能
    /// 被完全信任，例如不能靠它来省略 unsafe 代码中的边界检查。一个错误的
    /// `size_hint()` 实现不应该导致内存安全
    /// 被破坏（也就是程序错误地读写内存）。
    ///
    /// 话虽如此，实现这个方法时还是应该给出正确的估计，
    /// 因为如果不这样做，就违反了这个 trait（规定类型需提供哪些能力的约定）的规则。
    ///
    /// 默认实现返回 <code>(0, [None])</code>，这个结果对任何
    /// 迭代器（逐个取出元素的工具）来说都是正确的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    /// let mut iter = a.iter();
    ///
    /// assert_eq!((3, Some(3)), iter.size_hint());
    /// let _ = iter.next();
    /// assert_eq!((2, Some(2)), iter.size_hint());
    /// ```
    ///
    /// 一个更复杂的例子：
    ///
    /// ```
    /// // The even numbers in the range of zero to nine.
    /// let iter = (0..10).filter(|x| x % 2 == 0);
    ///
    /// // We might iterate from zero to ten times. Knowing that it's five
    /// // exactly wouldn't be possible without executing filter().
    /// assert_eq!((0, Some(10)), iter.size_hint());
    ///
    /// // Let's add five more numbers with chain()
    /// let iter = (0..10).filter(|x| x % 2 == 0).chain(15..20);
    ///
    /// // now both bounds are increased by five
    /// assert_eq!((5, Some(15)), iter.size_hint());
    /// ```
    ///
    /// 返回 `None` 作为上限：
    ///
    /// ```
    /// // an infinite iterator has no upper bound
    /// // and the maximum possible lower bound
    /// let iter = 0..;
    ///
    /// assert_eq!((usize::MAX, None), iter.size_hint());
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, None)
    }

    /// 消耗（把它用掉，之后就不能再用了）这个迭代器，数出它一共迭代了多少次，并把这个次数返回。
    ///
    /// 这个方法会反复调用 [`next`]，直到遇到 [`None`] 为止，
    /// 并返回它看到 [`Some`] 的次数。注意，即使迭代器里一个元素都没有，[`next`] 也至少要被
    /// 调用一次。
    ///
    /// [`next`]: Iterator::next
    ///
    /// # <a id="overflow-behavior"></a>溢出时的行为
    ///
    /// 这个方法没有做任何防止溢出（数值太大，超出了这种类型能表示的范围）的处理，所以，如果迭代器
    /// 的元素个数超过了 [`usize::MAX`]，那么数出来的结果要么是
    /// 错的，要么程序会 panic（因出错而中止）。如果开启了溢出检查，就一定会
    /// panic。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果迭代器的元素个数超过了 [`usize::MAX`]，这个函数就可能
    /// 引发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3];
    /// assert_eq!(a.iter().count(), 3);
    ///
    /// let a = [1, 2, 3, 4, 5];
    /// assert_eq!(a.iter().count(), 5);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    fn count(self) -> usize
    where
        Self: Sized + [const] Destruct,
        Self::Item: [const] Destruct,
    {
        self.fold(
            0,
            #[rustc_inherit_overflow_checks]
            const |accum, _elem| accum + 1,
        )
    }

    /// 消耗这个迭代器，并返回最后一个元素。
    ///
    /// 这个方法会让迭代器一直往下取，直到它返回 [`None`]。在这个过程中，
    /// 它会一直记着当前的元素。等它返回 [`None`] 之后，
    /// `last()` 就会返回它记下的最后一个元素。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果迭代器是无限的（永远取不完），这个函数就可能 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3];
    /// assert_eq!(a.into_iter().last(), Some(3));
    ///
    /// let a = [1, 2, 3, 4, 5];
    /// assert_eq!(a.into_iter().last(), Some(5));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    fn last(self) -> Option<Self::Item>
    where
        Self: Sized + [const] Destruct,
        Self::Item: [const] Destruct,
    {
        #[inline]
        #[rustc_const_unstable(feature = "const_destruct", issue = "133214")]
        const fn some<T>(_: Option<T>, x: T) -> Option<T>
        where
            T: [const] Destruct,
        {
            Some(x)
        }

        self.fold(None, some)
    }

    /// 让迭代器往前走 `n` 个元素。
    ///
    /// 这个方法会急切地（立刻去做，而不是等到需要时再做）跳过 `n` 个元素：做法是调用 [`next`]，最多 `n` 次，
    /// 直到遇到 [`None`]。
    ///
    /// `advance_by(n)` 会返回 `Ok(())`，前提是迭代器成功地往前走了
    /// `n` 个元素；如果中途遇到了 [`None`]，它就返回 `Err(NonZero<usize>)`，其中的值是 `k`，
    /// 这里的 `k` 是因为迭代器已经取完而没法继续往前走的剩余步数。
    /// 如果 `self` 是空的，而 `n` 不为零，那么这个方法返回 `Err(n)`。
    /// 否则，`k` 总是小于 `n`。
    ///
    /// 调用 `advance_by(0)` 也可能做有用的事，例如 [`Flatten`]
    /// 可以先推进它的外层迭代器，直到找到一个不是空的内层迭代器，这样一来，
    /// 它往往就能比刚开始时返回更准确的 `size_hint()`。
    ///
    /// [`Flatten`]: crate::iter::Flatten
    /// [`next`]: Iterator::next
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(iter_advance_by)]
    ///
    /// use std::num::NonZero;
    ///
    /// let a = [1, 2, 3, 4];
    /// let mut iter = a.into_iter();
    ///
    /// assert_eq!(iter.advance_by(2), Ok(()));
    /// assert_eq!(iter.next(), Some(3));
    /// assert_eq!(iter.advance_by(0), Ok(()));
    /// assert_eq!(iter.advance_by(100), Err(NonZero::new(99).unwrap())); // only `4` was skipped
    /// ```
    #[inline]
    #[unstable(feature = "iter_advance_by", issue = "77404")]
    #[rustc_non_const_trait_method]
    fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
        /// 辅助用的 trait：对 `Sized`（大小在编译时已知的类型）迭代器，可以通过 `try_fold` 为 `advance_by` 提供专门的实现。
        trait SpecAdvanceBy {
            fn spec_advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>>;
        }

        impl<I: Iterator + ?Sized> SpecAdvanceBy for I {
            default fn spec_advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
                for i in 0..n {
                    if self.next().is_none() {
                        // SAFETY: `i` is always less than `n`.
                        return Err(unsafe { NonZero::new_unchecked(n - i) });
                    }
                }
                Ok(())
            }
        }

        impl<I: Iterator> SpecAdvanceBy for I {
            fn spec_advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
                let Some(n) = NonZero::new(n) else {
                    return Ok(());
                };

                let res = self.try_fold(n, |n, _| NonZero::new(n.get() - 1));

                match res {
                    None => Ok(()),
                    Some(n) => Err(n),
                }
            }
        }

        self.spec_advance_by(n)
    }

    /// 返回迭代器的第 `n` 个元素。
    ///
    /// 和大多数按位置取值的操作一样，这里是从零开始数的，所以 `nth(0)`
    /// 返回第一个值，`nth(1)` 返回第二个，依此类推。
    ///
    /// 注意，排在它前面的所有元素，连同返回的那个元素，都会从
    /// 迭代器里被消耗掉。这意味着，前面的那些元素会被
    /// 丢弃；这也意味着，在同一个迭代器上多次调用 `nth(0)`，
    /// 每次得到的元素都不一样。
    ///
    /// `nth()` 会返回 [`None`]，条件是 `n` 大于或等于
    /// 迭代器的长度。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    /// assert_eq!(a.into_iter().nth(1), Some(2));
    /// ```
    ///
    /// 多次调用 `nth()` 并不会把迭代器倒回去：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let mut iter = a.into_iter();
    ///
    /// assert_eq!(iter.nth(1), Some(2));
    /// assert_eq!(iter.nth(1), None);
    /// ```
    ///
    /// 当元素少于 `n + 1` 个时返回 `None`：
    ///
    /// ```
    /// let a = [1, 2, 3];
    /// assert_eq!(a.into_iter().nth(10), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "iter_nth"]
    #[rustc_non_const_trait_method]
    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        self.advance_by(n).ok()?;
        self.next()
    }

    /// 创建一个从同一个位置开始的迭代器，但每次迭代时
    /// 都按给定的大小往前跨一步。
    ///
    /// 注意 1：迭代器的第一个元素总是会被返回，
    /// 不管给定的步长是多少。
    ///
    /// 注意 2：被跳过的元素会在什么时候被取出来，这一点并不固定。
    /// `StepBy` 的表现就像这样一个序列：`self.next()`、`self.nth(step-1)`、
    /// `self.nth(step-1)`，……；不过，它也允许采用另一种序列，
    /// `advance_n_and_return_first(&mut self, step)`、
    /// `advance_n_and_return_first(&mut self, step)`，……
    /// 出于性能（程序跑得快不快）上的原因，某些迭代器用哪种做法是可能会变的。
    /// 第二种做法会更早地推进迭代器，而且可能消耗掉更多的元素。
    ///
    /// `advance_n_and_return_first` 相当于：
    /// ```
    /// fn advance_n_and_return_first<I>(iter: &mut I, n: usize) -> Option<I::Item>
    /// where
    ///     I: Iterator,
    /// {
    ///     let next = iter.next();
    ///     if n > 1 {
    ///         iter.nth(n - 2);
    ///     }
    ///     next
    /// }
    /// ```
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果给定的步长是 `0`，这个方法就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [0, 1, 2, 3, 4, 5];
    /// let mut iter = a.into_iter().step_by(2);
    ///
    /// assert_eq!(iter.next(), Some(0));
    /// assert_eq!(iter.next(), Some(2));
    /// assert_eq!(iter.next(), Some(4));
    /// assert_eq!(iter.next(), None);
    /// ```
    #[inline]
    #[stable(feature = "iterator_step_by", since = "1.28.0")]
    #[rustc_non_const_trait_method]
    #[rustc_diagnostic_item = "iter_step_by"]
    fn step_by(self, step: usize) -> StepBy<Self>
    where
        Self: Sized,
    {
        StepBy::new(self, step)
    }

    /// 接收两个迭代器，创建一个新的迭代器，让它依次遍历这两者。
    ///
    /// `chain()` 会返回一个新的迭代器，它先遍历
    /// 第一个迭代器里的值，然后再遍历第二个
    /// 迭代器里的值。
    ///
    /// 换句话说，它把两个迭代器连成了一条链。🔗
    ///
    /// [`once`] 就常用来把单个值变成迭代器，以便和其他
    /// 种类的迭代串成一条链。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let s1 = "abc".chars();
    /// let s2 = "def".chars();
    ///
    /// let mut iter = s1.chain(s2);
    ///
    /// assert_eq!(iter.next(), Some('a'));
    /// assert_eq!(iter.next(), Some('b'));
    /// assert_eq!(iter.next(), Some('c'));
    /// assert_eq!(iter.next(), Some('d'));
    /// assert_eq!(iter.next(), Some('e'));
    /// assert_eq!(iter.next(), Some('f'));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 因为 `chain()` 的参数类型是 [`IntoIterator`]，所以我们可以传入
    /// 任何能转换成 [`Iterator`] 的东西，而不仅仅是
    /// [`Iterator`] 本身。例如，数组（`[T]`）实现了
    /// [`IntoIterator`]，所以可以直接传给 `chain()`：
    ///
    /// ```
    /// let a1 = [1, 2, 3];
    /// let a2 = [4, 5, 6];
    ///
    /// let mut iter = a1.into_iter().chain(a2);
    ///
    /// assert_eq!(iter.next(), Some(1));
    /// assert_eq!(iter.next(), Some(2));
    /// assert_eq!(iter.next(), Some(3));
    /// assert_eq!(iter.next(), Some(4));
    /// assert_eq!(iter.next(), Some(5));
    /// assert_eq!(iter.next(), Some(6));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 如果你用的是 Windows API（Windows 系统提供的一组编程接口），你可能会想把 [`OsStr`] 转换成 `Vec<u16>`：
    ///
    /// ```
    /// #[cfg(windows)]
    /// fn os_str_to_utf16(s: &std::ffi::OsStr) -> Vec<u16> {
    ///     use std::os::windows::ffi::OsStrExt;
    ///     s.encode_wide().chain(std::iter::once(0)).collect()
    /// }
    /// ```
    ///
    /// [`once`]: crate::iter::once
    /// [`OsStr`]: ../../std/ffi/struct.OsStr.html
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "iter_chain"]
    fn chain<U>(self, other: U) -> Chain<Self, U::IntoIter>
    where
        Self: Sized,
        U: [const] IntoIterator<Item = Self::Item>,
    {
        Chain::new(self, other.into_iter())
    }

    /// 像拉上拉链一样，把两个迭代器合并成一个迭代器，它给出的元素都是成对的。
    ///
    /// `zip()` 返回一个新的迭代器，它会同时遍历另外两个
    /// 迭代器，并返回元组（把几个值打包在一起的一种类型），其中第一个元素来自
    /// 第一个迭代器，第二个元素来自第二个迭代器。
    ///
    /// 换句话说，它像拉拉链一样把两个迭代器合成了一个。
    ///
    /// 如果两个迭代器中有任何一个返回了 [`None`]，那么对合并后的迭代器调用 [`next`]
    /// 就会返回 [`None`]。
    /// 如果合并后的迭代器已经没有可以返回的元素了，那么之后每次尝试推进它时，都会
    /// 先试着推进第一个迭代器，最多推进一次；如果这样它还是给出了一个元素，就再
    /// 试着推进第二个迭代器，同样最多推进一次。
    ///
    /// 如果想“撤销”把两个迭代器拉在一起的结果，请看 [`unzip`]。
    ///
    /// [`unzip`]: Iterator::unzip
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let s1 = "abc".chars();
    /// let s2 = "def".chars();
    ///
    /// let mut iter = s1.zip(s2);
    ///
    /// assert_eq!(iter.next(), Some(('a', 'd')));
    /// assert_eq!(iter.next(), Some(('b', 'e')));
    /// assert_eq!(iter.next(), Some(('c', 'f')));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 因为 `zip()` 的参数类型是 [`IntoIterator`]，所以我们可以传入
    /// 任何能转换成 [`Iterator`] 的东西，而不仅仅是
    /// [`Iterator`] 本身。例如，数组（`[T]`）实现了
    /// [`IntoIterator`]，所以可以直接传给 `zip()`：
    ///
    /// ```
    /// let a1 = [1, 2, 3];
    /// let a2 = [4, 5, 6];
    ///
    /// let mut iter = a1.into_iter().zip(a2);
    ///
    /// assert_eq!(iter.next(), Some((1, 4)));
    /// assert_eq!(iter.next(), Some((2, 5)));
    /// assert_eq!(iter.next(), Some((3, 6)));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// `zip()` 常用来把一个无限的迭代器和一个有限的迭代器拉在一起。
    /// 这样做没问题，是因为那个有限的迭代器最终会返回 [`None`]，
    /// 于是这条“拉链”就到此为止。和 `(0..)` 拉在一起的做法，看上去很像 [`enumerate`]：
    ///
    /// ```
    /// let enumerate: Vec<_> = "foo".chars().enumerate().collect();
    ///
    /// let zipper: Vec<_> = (0..).zip("foo".chars()).collect();
    ///
    /// assert_eq!((0, 'f'), enumerate[0]);
    /// assert_eq!((0, 'f'), zipper[0]);
    ///
    /// assert_eq!((1, 'o'), enumerate[1]);
    /// assert_eq!((1, 'o'), zipper[1]);
    ///
    /// assert_eq!((2, 'o'), enumerate[2]);
    /// assert_eq!((2, 'o'), zipper[2]);
    /// ```
    ///
    /// 如果两个迭代器的写法差不多一样，那么用 [`zip`] 写出来可能更好读：
    ///
    /// ```
    /// use std::iter::zip;
    ///
    /// let a = [1, 2, 3];
    /// let b = [2, 3, 4];
    ///
    /// let mut zipped = zip(
    ///     a.into_iter().map(|x| x * 2).skip(1),
    ///     b.into_iter().map(|x| x * 2).skip(1),
    /// );
    ///
    /// assert_eq!(zipped.next(), Some((4, 6)));
    /// assert_eq!(zipped.next(), Some((6, 8)));
    /// assert_eq!(zipped.next(), None);
    /// ```
    ///
    /// 对比一下另一种写法：
    ///
    /// ```
    /// # let a = [1, 2, 3];
    /// # let b = [2, 3, 4];
    /// #
    /// let mut zipped = a
    ///     .into_iter()
    ///     .map(|x| x * 2)
    ///     .skip(1)
    ///     .zip(b.into_iter().map(|x| x * 2).skip(1));
    /// #
    /// # assert_eq!(zipped.next(), Some((4, 6)));
    /// # assert_eq!(zipped.next(), Some((6, 8)));
    /// # assert_eq!(zipped.next(), None);
    /// ```
    ///
    /// [`enumerate`]: Iterator::enumerate
    /// [`next`]: Iterator::next
    /// [`zip`]: crate::iter::zip
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_non_const_trait_method]
    #[rustc_diagnostic_item = "iter_zip"]
    fn zip<U>(self, other: U) -> Zip<Self, U::IntoIter>
    where
        Self: Sized,
        U: IntoIterator,
    {
        Zip::new(self, other.into_iter())
    }

    /// 创建一个新的迭代器，它会把 `separator` 的拷贝放在各项之间，
    /// 这些项来自原来的迭代器。
    ///
    /// 具体来说，在 fused（熔断式：只要有一次返回“没有了”，之后就一直返回“没有了”）的迭代器上，可以保证新的迭代器
    /// 只会在*相邻*的两个 `Some(_)` 项之间放一份 `separator` 的拷贝。而对于不是 fused 的迭代器，
    /// 则只保证 [`intersperse`] 创建出的新迭代器会放一份拷贝，
    /// 也就是把 `separator` 的拷贝放在各个 `Some(_)` 项之间，尤其是紧挨着放在接下来那个
    /// `Some(_)` 项的前面。
    ///
    /// 例如，来看看下面这个不是 fused 的迭代器：
    ///
    /// ```text
    /// Some(1) -> Some(2) -> None -> Some(3) -> Some(4) -> ...
    /// ```
    ///
    /// 如果在这个不是 fused 的迭代器的各项之间插入 `0`，
    /// 那么插入了分隔符的新迭代器会产生：
    ///
    /// ```text
    /// Some(1) -> Some(0) -> Some(2) -> None -> Some(0) -> Some(3) -> Some(0) ->
    /// Some(4) -> ...
    /// ```
    ///
    /// 如果 `separator` 没有实现 [`Clone`]（克隆，也就是复制一份），或者它需要
    /// 每次都重新计算，那就请用 [`intersperse_with`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(iter_intersperse)]
    ///
    /// let mut a = [0, 1, 2].into_iter().intersperse(100);
    /// assert_eq!(a.next(), Some(0));   // The first element from `a`.
    /// assert_eq!(a.next(), Some(100)); // The separator.
    /// assert_eq!(a.next(), Some(1));   // The next element from `a`.
    /// assert_eq!(a.next(), Some(100)); // The separator.
    /// assert_eq!(a.next(), Some(2));   // The last element from `a`.
    /// assert_eq!(a.next(), None);       // The iterator is finished.
    /// ```
    ///
    /// `intersperse` 很适合用来把迭代器的各项用一个共同的元素连接起来：
    /// ```
    /// #![feature(iter_intersperse)]
    ///
    /// let words = ["Hello", "World", "!"];
    /// let hello: String = words.into_iter().intersperse(" ").collect();
    /// assert_eq!(hello, "Hello World !");
    /// ```
    ///
    /// [`Clone`]: crate::clone::Clone
    /// [`intersperse`]: Iterator::intersperse
    /// [`intersperse_with`]: Iterator::intersperse_with
    #[inline]
    #[unstable(feature = "iter_intersperse", issue = "79524")]
    fn intersperse(self, separator: Self::Item) -> Intersperse<Self>
    where
        Self: Sized,
        Self::Item: Clone,
    {
        Intersperse::new(self, separator)
    }

    /// 创建一个新的迭代器，它会把由 `separator` 生成的一个元素
    /// 放在原来迭代器的各项之间。
    ///
    /// 具体来说，在 fused（熔断式：只要有一次返回“没有了”，之后就一直返回“没有了”）的迭代器上，可以保证新的迭代器
    /// 会把由 `separator` 生成的一个元素放在相邻的两个 `Some(_)` 项之间。
    /// 对于不是 fused 的迭代器，则只保证 [`intersperse_with`] 会
    /// 创建一个新的迭代器，它会把由 `separator` 生成的元素放在 `Some(_)`
    /// 项之间，尤其是紧挨着放在后一个 `Some(_)` 项的前面。
    ///
    /// 例如，来看看下面这个不是 fused 的迭代器：
    ///
    /// ```text
    /// Some(1) -> Some(2) -> None -> Some(3) -> Some(4) -> ...
    /// ```
    ///
    /// 如果给这个不是 fused 的迭代器插入分隔项，用的是 `separator` 闭包（可以用到外部变量的函数），
    /// 它每次都返回 `0`，那么插入了分隔项的新迭代器会产生：
    ///
    /// ```text
    /// Some(1) -> Some(0) -> Some(2) -> None -> Some(0) -> Some(3) -> Some(0) ->
    /// Some(4) -> ...
    /// ```
    ///
    /// 每当有一个元素被放在底层迭代器两个相邻的项之间时，`separator` 闭包
    /// 就会被调用，而且恰好调用一次；
    /// 具体来说，如果底层迭代器给出的项少于两个，或者在最后一项给出之后，
    /// 这个闭包都不会被调用。
    ///
    /// 如果迭代器的项实现了 [`Clone`]，那么用
    /// [`intersperse`] 可能更简单。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(iter_intersperse)]
    ///
    /// #[derive(PartialEq, Debug)]
    /// struct NotClone(usize);
    ///
    /// let v = [NotClone(0), NotClone(1), NotClone(2)];
    /// let mut it = v.into_iter().intersperse_with(|| NotClone(99));
    ///
    /// assert_eq!(it.next(), Some(NotClone(0)));  // The first element from `v`.
    /// assert_eq!(it.next(), Some(NotClone(99))); // The separator.
    /// assert_eq!(it.next(), Some(NotClone(1)));  // The next element from `v`.
    /// assert_eq!(it.next(), Some(NotClone(99))); // The separator.
    /// assert_eq!(it.next(), Some(NotClone(2)));  // The last element from `v`.
    /// assert_eq!(it.next(), None);               // The iterator is finished.
    /// ```
    ///
    /// `intersperse_with` 可以用在分隔符需要
    /// 现算出来的场合：
    /// ```
    /// #![feature(iter_intersperse)]
    ///
    /// let src = ["Hello", "to", "all", "people", "!!"].iter().copied();
    ///
    /// // The closure mutably borrows its context to generate an item.
    /// let mut happy_emojis = [" ❤️ ", " 😀 "].into_iter();
    /// let separator = || happy_emojis.next().unwrap_or(" 🦀 ");
    ///
    /// let result = src.intersperse_with(separator).collect::<String>();
    /// assert_eq!(result, "Hello ❤️ to 😀 all 🦀 people 🦀 !!");
    /// ```
    /// [`Clone`]: crate::clone::Clone
    /// [`intersperse`]: Iterator::intersperse
    /// [`intersperse_with`]: Iterator::intersperse_with
    #[inline]
    #[unstable(feature = "iter_intersperse", issue = "79524")]
    fn intersperse_with<G>(self, separator: G) -> IntersperseWith<Self, G>
    where
        Self: Sized,
        G: FnMut() -> Self::Item,
    {
        IntersperseWith::new(self, separator)
    }

    /// 接收一个闭包（可以用到外部变量的函数），创建一个新的迭代器，它会对每个
    /// 元素调用这个闭包。
    ///
    /// `map()` 借助它的参数把一个迭代器变换成另一个：这个参数是
    /// 一个实现了 [`FnMut`] 的东西。它会产生一个新的迭代器，
    /// 这个新迭代器会对原来迭代器的每个元素调用这个闭包。
    ///
    /// 如果你习惯用类型来思考，可以这样理解 `map()`：
    /// 如果你有一个迭代器，它给你的元素是某个类型 `A`，而你
    /// 想要一个给出另一种类型 `B` 的迭代器，那么你就可以用 `map()`，
    /// 传入一个接收 `A` 并返回 `B` 的闭包。
    ///
    /// 从概念上说，`map()` 和 [`for`] 循环很像。不过，由于 `map()` 是
    /// 惰性（等到真正需要结果时才去计算）的，所以它最适合在你本来就在和其他迭代器打交道的时候使用。
    /// 如果你写循环只是为了产生副作用（例如打印内容、修改外面的变量），那么大家通常认为
    /// 用 [`for`] 比用 `map()` 更地道。
    ///
    /// [`for`]: ../../book/ch03-05-control-flow.html#looping-through-a-collection-with-for
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let mut iter = a.iter().map(|x| 2 * x);
    ///
    /// assert_eq!(iter.next(), Some(2));
    /// assert_eq!(iter.next(), Some(4));
    /// assert_eq!(iter.next(), Some(6));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 如果你只是想产生某种副作用，请优先用 [`for`]，而不是 `map()`：
    ///
    /// ```
    /// # #![allow(unused_must_use)]
    /// // don't do this:
    /// (0..5).map(|x| println!("{x}"));
    ///
    /// // it won't even execute, as it is lazy. Rust will warn you about this.
    ///
    /// // Instead, use a for-loop:
    /// for x in 0..5 {
    ///     println!("{x}");
    /// }
    /// ```
    #[rustc_diagnostic_item = "IteratorMap"]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    fn map<B, F>(self, f: F) -> Map<Self, F>
    where
        Self: Sized,
        F: FnMut(Self::Item) -> B,
    {
        Map::new(self, f)
    }

    /// 对迭代器的每个元素调用一个闭包。
    ///
    /// 这相当于在这个迭代器上使用 [`for`] 循环，不过在闭包里没法
    /// 使用 `break` 和 `continue`。一般来说，大家觉得
    /// 用 `for` 循环更地道；不过，在较长的迭代器链（多个迭代器一个接一个串起来）的末尾处理各项时，用 `for_each` 可能
    /// 读起来更清楚。在某些
    /// 情况下，`for_each` 也可能比循环更快，这是因为它在
    /// `Chain` 这样的适配器（套在别的迭代器外面、用来改变其行为的迭代器）上用的是内部迭代（由迭代器自己从头跑到尾，而不是每次向它要一个元素）。
    ///
    /// [`for`]: ../../book/ch03-05-control-flow.html#looping-through-a-collection-with-for
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// use std::sync::mpsc::channel;
    ///
    /// let (tx, rx) = channel();
    /// (0..5).map(|x| x * 2 + 1)
    ///       .for_each(move |x| tx.send(x).unwrap());
    ///
    /// let v: Vec<_> = rx.iter().collect();
    /// assert_eq!(v, vec![1, 3, 5, 7, 9]);
    /// ```
    ///
    /// 对于这么小的一个例子来说，用 `for` 循环可能更清爽；不过，当迭代器比较长时，用 `for_each`
    /// 来保持函数式风格（用一连串的迭代器方法来表达做法，而不是手写循环）可能更合适：
    ///
    /// ```
    /// (0..5).flat_map(|x| (x * 100)..(x * 110))
    ///       .enumerate()
    ///       .filter(|&(i, x)| (i + x) % 3 == 0)
    ///       .for_each(|(i, x)| println!("{i}:{x}"));
    /// ```
    #[inline]
    #[stable(feature = "iterator_for_each", since = "1.21.0")]
    #[rustc_non_const_trait_method]
    #[rustc_diagnostic_item = "iter_for_each"]
    fn for_each<F>(self, f: F)
    where
        Self: Sized,
        F: FnMut(Self::Item),
    {
        #[inline]
        fn call<T>(mut f: impl FnMut(T)) -> impl FnMut((), T) {
            move |(), item| f(item)
        }

        self.fold((), call(f));
    }

    /// 创建一个迭代器，它用一个闭包来判断某个元素
    /// 应不应该被给出。
    ///
    /// 对于给定的一个元素，闭包必须返回 `true` 或 `false`。返回的
    /// 迭代器只会给出那些让闭包返回
    /// `true` 的元素。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [0i32, 1, 2];
    ///
    /// let mut iter = a.into_iter().filter(|x| x.is_positive());
    ///
    /// assert_eq!(iter.next(), Some(1));
    /// assert_eq!(iter.next(), Some(2));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 因为传给 `filter()` 的闭包接收的是一个引用（指向某个值、但不拥有它），而且许多
    /// 迭代器遍历的也是引用，所以可能会出现一种让人有点糊涂的
    /// 情况：这时闭包的类型成了双重引用（引用的引用）：
    ///
    /// ```
    /// let s = &[0, 1, 2];
    ///
    /// let mut iter = s.iter().filter(|x| **x > 1); // needs two *s!
    ///
    /// assert_eq!(iter.next(), Some(&2));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 更常见的做法是对参数做解构（把一个值拆开来取里面的部分），去掉其中一层：
    ///
    /// ```
    /// let s = &[0, 1, 2];
    ///
    /// let mut iter = s.iter().filter(|&x| *x > 1); // both & and *
    ///
    /// assert_eq!(iter.next(), Some(&2));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 或者两层都去掉：
    ///
    /// ```
    /// let s = &[0, 1, 2];
    ///
    /// let mut iter = s.iter().filter(|&&x| x > 1); // two &s
    ///
    /// assert_eq!(iter.next(), Some(&2));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 这些层。（译注：原文在这里只剩这半句。）
    ///
    /// 注意，`iter.filter(f).next()` 和 `iter.find(f)` 是等价的。
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "iter_filter"]
    fn filter<P>(self, predicate: P) -> Filter<Self, P>
    where
        Self: Sized,
        P: FnMut(&Self::Item) -> bool,
    {
        Filter::new(self, predicate)
    }

    /// 创建一个既能过滤、又能映射的迭代器。
    ///
    /// 返回的迭代器只会给出下面这样的 `value` 值：对于这些值，传入的
    /// 闭包返回的是 `Some(value)`。
    ///
    /// `filter_map` 可以用来让 [`filter`] 和 [`map`] 串成的链写起来更
    /// 简洁。下面的例子展示了怎样把一个 `map().filter().map()`
    /// 缩短成对 `filter_map` 的一次调用。
    ///
    /// [`filter`]: Iterator::filter
    /// [`map`]: Iterator::map
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = ["1", "two", "NaN", "four", "5"];
    ///
    /// let mut iter = a.iter().filter_map(|s| s.parse().ok());
    ///
    /// assert_eq!(iter.next(), Some(1));
    /// assert_eq!(iter.next(), Some(5));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 下面是同一个例子，不过这次用的是 [`filter`] 和 [`map`]：
    ///
    /// ```
    /// let a = ["1", "two", "NaN", "four", "5"];
    /// let mut iter = a.iter().map(|s| s.parse()).filter(|s| s.is_ok()).map(|s| s.unwrap());
    /// assert_eq!(iter.next(), Some(1));
    /// assert_eq!(iter.next(), Some(5));
    /// assert_eq!(iter.next(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "iter_filter_map"]
    fn filter_map<B, F>(self, f: F) -> FilterMap<Self, F>
    where
        Self: Sized,
        F: FnMut(Self::Item) -> Option<B>,
    {
        FilterMap::new(self, f)
    }

    /// 创建一个迭代器，它会给出当前的迭代计数（现在是第几次迭代），同时给出
    /// 下一个值。
    ///
    /// 返回的迭代器给出的是一对对的 `(i, val)`，其中 `i` 是
    /// 当前迭代的下标，`val` 是
    /// 迭代器返回的值。
    ///
    /// `enumerate()` 用 [`usize`] 这种类型来保存计数。如果你想用另一种
    /// 大小的整数来计数，那么 [`zip`] 函数提供了类似的
    /// 功能。
    ///
    /// # <a id="overflow-behavior"></a>溢出时的行为
    ///
    /// 这个方法没有做任何防止溢出（数值太大，超出了这种类型能表示的范围）的处理，所以，如果给超过
    /// [`usize::MAX`] 个元素编号，结果要么是错的，要么程序会 panic（因出错而中止）。如果
    /// 开启了溢出检查，就一定会 panic。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果将要返回的下标会超出
    /// [`usize`] 能表示的范围，返回的迭代器就可能会 panic。
    ///
    /// [`zip`]: Iterator::zip
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = ['a', 'b', 'c'];
    ///
    /// let mut iter = a.into_iter().enumerate();
    ///
    /// assert_eq!(iter.next(), Some((0, 'a')));
    /// assert_eq!(iter.next(), Some((1, 'b')));
    /// assert_eq!(iter.next(), Some((2, 'c')));
    /// assert_eq!(iter.next(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "enumerate_method"]
    fn enumerate(self) -> Enumerate<Self>
    where
        Self: Sized,
    {
        Enumerate::new(self)
    }

    /// 创建一个迭代器，它可以用 [`peek`] 和 [`peek_mut`] 方法
    /// 来查看迭代器的下一个元素，而不用把它消耗掉。要了解
    /// 更多信息，请看它们的文档。
    ///
    /// 注意，第一次调用 [`peek`] 或
    /// [`peek_mut`] 时，底层的迭代器仍然会往前走：为了取出
    /// 下一个元素，它会在底层迭代器上调用 [`next`]；因此，
    /// 任何副作用（也就是除了取出下一个值以外的任何效果），只要是由
    /// [`next`] 方法产生的，都会发生。
    ///
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let xs = [1, 2, 3];
    ///
    /// let mut iter = xs.into_iter().peekable();
    ///
    /// // peek() lets us see into the future
    /// assert_eq!(iter.peek(), Some(&1));
    /// assert_eq!(iter.next(), Some(1));
    ///
    /// assert_eq!(iter.next(), Some(2));
    ///
    /// // we can peek() multiple times, the iterator won't advance
    /// assert_eq!(iter.peek(), Some(&3));
    /// assert_eq!(iter.peek(), Some(&3));
    ///
    /// assert_eq!(iter.next(), Some(3));
    ///
    /// // after the iterator is finished, so is peek()
    /// assert_eq!(iter.peek(), None);
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 用 [`peek_mut`] 修改下一项，同时不让
    /// 迭代器往前走：
    ///
    /// ```
    /// let xs = [1, 2, 3];
    ///
    /// let mut iter = xs.into_iter().peekable();
    ///
    /// // `peek_mut()` lets us see into the future
    /// assert_eq!(iter.peek_mut(), Some(&mut 1));
    /// assert_eq!(iter.peek_mut(), Some(&mut 1));
    /// assert_eq!(iter.next(), Some(1));
    ///
    /// if let Some(p) = iter.peek_mut() {
    ///     assert_eq!(*p, 2);
    ///     // put a value into the iterator
    ///     *p = 1000;
    /// }
    ///
    /// // The value reappears as the iterator continues
    /// assert_eq!(iter.collect::<Vec<_>>(), vec![1000, 3]);
    /// ```
    /// [`peek`]: Peekable::peek
    /// [`peek_mut`]: Peekable::peek_mut
    /// [`next`]: Iterator::next
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    fn peekable(self) -> Peekable<Self>
    where
        Self: Sized,
    {
        Peekable::new(self)
    }

    /// 创建一个迭代器，它会按照某个判断条件来 [`skip`]（跳过）元素。
    ///
    /// [`skip`]: Iterator::skip
    ///
    /// `skip_while()` 接收一个闭包作为参数。它会对
    /// 迭代器的每个元素调用这个闭包，并且会忽略元素，
    /// 直到它返回 `false` 为止。
    ///
    /// 一旦返回了 `false`，`skip_while()` 的任务就结束了，剩下的
    /// 元素都会照常产出。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [-1i32, 0, 1];
    ///
    /// let mut iter = a.into_iter().skip_while(|x| x.is_negative());
    ///
    /// assert_eq!(iter.next(), Some(0));
    /// assert_eq!(iter.next(), Some(1));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 因为传给 `skip_while()` 的闭包接收的是一个引用，而很多
    /// 迭代器遍历的就是引用，所以可能会出现让人困惑的
    /// 情况：闭包参数的类型变成了双重引用：
    ///
    /// ```
    /// let s = &[-1, 0, 1];
    ///
    /// let mut iter = s.iter().skip_while(|x| **x < 0); // need two *s!
    ///
    /// assert_eq!(iter.next(), Some(&0));
    /// assert_eq!(iter.next(), Some(&1));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 遇到第一个 `false` 后就停止：
    ///
    /// ```
    /// let a = [-1, 0, 1, -2];
    ///
    /// let mut iter = a.into_iter().skip_while(|&x| x < 0);
    ///
    /// assert_eq!(iter.next(), Some(0));
    /// assert_eq!(iter.next(), Some(1));
    ///
    /// // while this would have been false, since we already got a false,
    /// // skip_while() isn't used any more
    /// assert_eq!(iter.next(), Some(-2));
    ///
    /// assert_eq!(iter.next(), None);
    /// ```
    #[inline]
    #[doc(alias = "drop_while")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "iter_skip_while"]
    fn skip_while<P>(self, predicate: P) -> SkipWhile<Self, P>
    where
        Self: Sized,
        P: FnMut(&Self::Item) -> bool,
    {
        SkipWhile::new(self, predicate)
    }

    /// 创建一个迭代器，它根据一个谓词（返回 true 或 false 的判断函数）来决定产出哪些元素。
    ///
    /// `take_while()` 接收一个闭包作为参数。它会对迭代器的
    /// 每个元素调用这个闭包，并且只要闭包
    /// 返回 `true`，就继续产出元素。
    ///
    /// 一旦返回了 `false`，`take_while()` 的任务就结束了，剩下的
    /// 元素都会被忽略。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [-1i32, 0, 1];
    ///
    /// let mut iter = a.into_iter().take_while(|x| x.is_negative());
    ///
    /// assert_eq!(iter.next(), Some(-1));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 因为传给 `take_while()` 的闭包接收的是一个引用，而很多
    /// 迭代器遍历的就是引用，所以可能会出现让人困惑的
    /// 情况：闭包的类型变成了双重引用：
    ///
    /// ```
    /// let s = &[-1, 0, 1];
    ///
    /// let mut iter = s.iter().take_while(|x| **x < 0); // need two *s!
    ///
    /// assert_eq!(iter.next(), Some(&-1));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 遇到第一个 `false` 后就停止：
    ///
    /// ```
    /// let a = [-1, 0, 1, -2];
    ///
    /// let mut iter = a.into_iter().take_while(|&x| x < 0);
    ///
    /// assert_eq!(iter.next(), Some(-1));
    ///
    /// // We have more elements that are less than zero, but since we already
    /// // got a false, take_while() ignores the remaining elements.
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 因为 `take_while()` 需要先查看这个值，才能判断它
    /// 该不该保留，所以消费型迭代器（会取走元素的迭代器）会发现它已经
    /// 被移走了：
    ///
    /// ```
    /// let a = [1, 2, 3, 4];
    /// let mut iter = a.into_iter();
    ///
    /// let result: Vec<i32> = iter.by_ref().take_while(|&n| n != 3).collect();
    ///
    /// assert_eq!(result, [1, 2]);
    ///
    /// let result: Vec<i32> = iter.collect();
    ///
    /// assert_eq!(result, [4]);
    /// ```
    ///
    /// `3` 已经不在迭代器里了，因为为了判断是否
    /// 该停止迭代，它已经被消费掉了，而且没有被放回迭代器。
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "take_while"]
    fn take_while<P>(self, predicate: P) -> TakeWhile<Self, P>
    where
        Self: Sized,
        P: FnMut(&Self::Item) -> bool,
    {
        TakeWhile::new(self, predicate)
    }

    /// 创建一个迭代器，它既根据谓词来决定产出哪些元素，又会做映射（把每个元素变成另一个值）。
    ///
    /// `map_while()` 接收一个闭包作为参数。它会对迭代器的
    /// 每个元素调用这个闭包，并且只要闭包
    /// 返回 [`Some(_)`][`Some`]，就继续产出元素。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [-1i32, 4, 0, 1];
    ///
    /// let mut iter = a.into_iter().map_while(|x| 16i32.checked_div(x));
    ///
    /// assert_eq!(iter.next(), Some(-16));
    /// assert_eq!(iter.next(), Some(4));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 下面是同一个例子，不过换成了 [`take_while`] 和 [`map`]：
    ///
    /// [`take_while`]: Iterator::take_while
    /// [`map`]: Iterator::map
    ///
    /// ```
    /// let a = [-1i32, 4, 0, 1];
    ///
    /// let mut iter = a.into_iter()
    ///                 .map(|x| 16i32.checked_div(x))
    ///                 .take_while(|x| x.is_some())
    ///                 .map(|x| x.unwrap());
    ///
    /// assert_eq!(iter.next(), Some(-16));
    /// assert_eq!(iter.next(), Some(4));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 遇到第一个 [`None`] 后就停止：
    ///
    /// ```
    /// let a = [0, 1, 2, -3, 4, 5, -6];
    ///
    /// let iter = a.into_iter().map_while(|x| u32::try_from(x).ok());
    /// let vec: Vec<_> = iter.collect();
    ///
    /// // We have more elements that could fit in u32 (such as 4, 5), but `map_while` returned `None` for `-3`
    /// // (as the `predicate` returned `None`) and `collect` stops at the first `None` encountered.
    /// assert_eq!(vec, [0, 1, 2]);
    /// ```
    ///
    /// 因为 `map_while()` 需要先查看这个值，才能判断它
    /// 该不该保留，所以消费型迭代器（会取走元素的迭代器）会发现它已经
    /// 被移走了：
    ///
    /// ```
    /// let a = [1, 2, -3, 4];
    /// let mut iter = a.into_iter();
    ///
    /// let result: Vec<u32> = iter.by_ref()
    ///                            .map_while(|n| u32::try_from(n).ok())
    ///                            .collect();
    ///
    /// assert_eq!(result, [1, 2]);
    ///
    /// let result: Vec<i32> = iter.collect();
    ///
    /// assert_eq!(result, [4]);
    /// ```
    ///
    /// `-3` 已经不在迭代器里了，因为为了判断是否
    /// 该停止迭代，它已经被消费掉了，而且没有被放回迭代器。
    ///
    /// 注意，和 [`take_while`] 不同，这个迭代器**不是**融合（fused，结束后就一直返回 None）的。
    /// 另外，第一次返回 [`None`] 之后，这个迭代器再返回什么并没有明确规定。
    /// 如果你需要融合（fused）的迭代器，请用 [`fuse`]。
    ///
    /// [`fuse`]: Iterator::fuse
    #[inline]
    #[stable(feature = "iter_map_while", since = "1.57.0")]
    #[rustc_diagnostic_item = "iter_map_while"]
    fn map_while<B, P>(self, predicate: P) -> MapWhile<Self, P>
    where
        Self: Sized,
        P: FnMut(Self::Item) -> Option<B>,
    {
        MapWhile::new(self, predicate)
    }

    /// 创建一个跳过开头 `n` 个元素的迭代器。
    ///
    /// `skip(n)` 会一直跳过元素，直到跳过的元素达到 `n` 个，或者到达了
    /// 迭代器的末尾（以先发生的为准）。在这之后，剩下的所有
    /// 元素都会照常产出。特别地，如果原来的迭代器太短，
    /// 那么返回的迭代器就是空的。
    ///
    /// 与其直接重写这个方法，不如改为重写 `nth` 方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let mut iter = a.into_iter().skip(2);
    ///
    /// assert_eq!(iter.next(), Some(3));
    /// assert_eq!(iter.next(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "iter_skip"]
    fn skip(self, n: usize) -> Skip<Self>
    where
        Self: Sized,
    {
        Skip::new(self, n)
    }

    /// 创建一个迭代器，它产出开头 `n` 个元素；如果
    /// 底层迭代器提前结束，产出的元素就会更少。
    ///
    /// `take(n)` 会一直产出元素，直到产出了 `n` 个元素，或者到达了
    /// 迭代器的末尾（以先发生的为准）。
    /// 如果原来的迭代器至少有 `n` 个元素，那么返回的迭代器
    /// 就是长度为 `n` 的开头一段；否则，它包含的是原来迭代器
    /// 的全部元素（少于 `n` 个）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let mut iter = a.into_iter().take(2);
    ///
    /// assert_eq!(iter.next(), Some(1));
    /// assert_eq!(iter.next(), Some(2));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// `take()` 常常和无限迭代器一起使用，让它变成有限的：
    ///
    /// ```
    /// let mut iter = (0..).take(3);
    ///
    /// assert_eq!(iter.next(), Some(0));
    /// assert_eq!(iter.next(), Some(1));
    /// assert_eq!(iter.next(), Some(2));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 如果可用的元素不足 `n` 个，
    /// `take` 最多只会取到底层迭代器的长度：
    ///
    /// ```
    /// let v = [1, 2];
    /// let mut iter = v.into_iter().take(5);
    /// assert_eq!(iter.next(), Some(1));
    /// assert_eq!(iter.next(), Some(2));
    /// assert_eq!(iter.next(), None);
    /// ```
    ///
    /// 用 [`by_ref`] 可以从迭代器里取元素而不消费它，之后还能
    /// 继续使用原来的迭代器：
    ///
    /// ```
    /// let mut words = ["hello", "world", "of", "Rust"].into_iter();
    ///
    /// // Take the first two words.
    /// let hello_world: Vec<_> = words.by_ref().take(2).collect();
    /// assert_eq!(hello_world, vec!["hello", "world"]);
    ///
    /// // Collect the rest of the words.
    /// // We can only do this because we used `by_ref` earlier.
    /// let of_rust: Vec<_> = words.collect();
    /// assert_eq!(of_rust, vec!["of", "Rust"]);
    /// ```
    ///
    /// [`by_ref`]: Iterator::by_ref
    #[doc(alias = "limit")]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "iter_take"]
    fn take(self, n: usize) -> Take<Self>
    where
        Self: Sized,
    {
        Take::new(self, n)
    }

    /// 一种迭代器适配器（套在迭代器外面、给它加上新功能的包装），它和 [`fold`] 一样保存着内部状态，
    /// 但和 [`fold`] 不同的是，它会产生一个新的迭代器。
    ///
    /// [`fold`]: Iterator::fold
    ///
    /// `scan()` 接收两个参数：一个是初始值，用来初始化内部
    /// 状态；另一个是接收两个参数的闭包，第一个参数是指向内部状态的可变
    /// 引用，第二个参数是迭代器中的一个元素。
    /// 闭包可以给内部状态赋值，这样就能在各次
    /// 迭代之间共享状态。
    ///
    /// 迭代时，这个闭包会被用到迭代器的每个
    /// 元素上，闭包的返回值（一个 [`Option`]）会
    /// 由 `next` 方法返回。所以闭包可以返回
    /// `Some(value)` 来产出 `value`，或者返回 `None` 来结束迭代。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3, 4];
    ///
    /// let mut iter = a.into_iter().scan(1, |state, x| {
    ///     // each iteration, we'll multiply the state by the element ...
    ///     *state = *state * x;
    ///
    ///     // ... and terminate if the state exceeds 6
    ///     if *state > 6 {
    ///         return None;
    ///     }
    ///     // ... else yield the negation of the state
    ///     Some(-*state)
    /// });
    ///
    /// assert_eq!(iter.next(), Some(-1));
    /// assert_eq!(iter.next(), Some(-2));
    /// assert_eq!(iter.next(), Some(-6));
    /// assert_eq!(iter.next(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "iter_scan"]
    fn scan<St, B, F>(self, initial_state: St, f: F) -> Scan<Self, St, F>
    where
        Self: Sized,
        F: FnMut(&mut St, Self::Item) -> Option<B>,
    {
        Scan::new(self, initial_state, f)
    }

    /// 创建一个迭代器，它的工作方式和 map 类似，但会把嵌套（一层套一层）的结构摊平。
    ///
    /// [`map`] 适配器非常有用，但前提是作为参数的闭包
    /// 产生的是值。如果它产生的是一个迭代器，就会多出
    /// 一层间接的包装。`flat_map()` 会自动
    /// 去掉这多余的一层。
    ///
    /// 你可以把 `flat_map(f)` 理解成在效果上等同于先映射、再摊平，
    /// 也就是先用 [`map`] 再用 [`flatten`] 摊平，就像 `map(f).flatten()` 那样。
    ///
    /// 换个角度理解 `flat_map()`：[`map`] 的闭包对每个元素
    /// 只返回一个值，而 `flat_map()` 的闭包对每个元素
    /// 返回的是一个迭代器。
    ///
    /// [`map`]: Iterator::map
    /// [`flatten`]: Iterator::flatten
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let words = ["alpha", "beta", "gamma"];
    ///
    /// // chars() returns an iterator
    /// let merged: String = words.iter()
    ///                           .flat_map(|s| s.chars())
    ///                           .collect();
    /// assert_eq!(merged, "alphabetagamma");
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_non_const_trait_method]
    #[rustc_diagnostic_item = "iter_flat_map"]
    fn flat_map<U, F>(self, f: F) -> FlatMap<Self, U, F>
    where
        Self: Sized,
        U: IntoIterator,
        F: FnMut(Self::Item) -> U,
    {
        FlatMap::new(self, f)
    }

    /// 创建一个迭代器，把嵌套（一层套一层）的结构摊平。
    ///
    /// 当你手里的迭代器的元素本身就是迭代器，或者
    /// 元素是可以变成迭代器的东西，而你想去掉
    /// 一层间接的包装时，这就很有用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let data = vec![vec![1, 2, 3, 4], vec![5, 6]];
    /// let flattened: Vec<_> = data.into_iter().flatten().collect();
    /// assert_eq!(flattened, [1, 2, 3, 4, 5, 6]);
    /// ```
    ///
    /// 先映射，再摊平：
    ///
    /// ```
    /// let words = ["alpha", "beta", "gamma"];
    ///
    /// // chars() returns an iterator
    /// let merged: String = words.iter()
    ///                           .map(|s| s.chars())
    ///                           .flatten()
    ///                           .collect();
    /// assert_eq!(merged, "alphabetagamma");
    /// ```
    ///
    /// 你也可以改写成用 [`flat_map()`] 的写法，在这种
    /// 情况下更推荐这样写，因为它能把你的意图表达得更清楚：
    ///
    /// ```
    /// let words = ["alpha", "beta", "gamma"];
    ///
    /// // chars() returns an iterator
    /// let merged: String = words.iter()
    ///                           .flat_map(|s| s.chars())
    ///                           .collect();
    /// assert_eq!(merged, "alphabetagamma");
    /// ```
    ///
    /// 摊平对任何 `IntoIterator` 类型都适用，包括 `Option` 和 `Result`：
    ///
    /// ```
    /// let options = vec![Some(123), Some(321), None, Some(231)];
    /// let flattened_options: Vec<_> = options.into_iter().flatten().collect();
    /// assert_eq!(flattened_options, [123, 321, 231]);
    ///
    /// let results = vec![Ok(123), Ok(321), Err(456), Ok(231)];
    /// let flattened_results: Vec<_> = results.into_iter().flatten().collect();
    /// assert_eq!(flattened_results, [123, 321, 231]);
    /// ```
    ///
    /// 摊平一次只会去掉一层嵌套：
    ///
    /// ```
    /// let d3 = [[[1, 2], [3, 4]], [[5, 6], [7, 8]]];
    ///
    /// let d2: Vec<_> = d3.into_iter().flatten().collect();
    /// assert_eq!(d2, [[1, 2], [3, 4], [5, 6], [7, 8]]);
    ///
    /// let d1: Vec<_> = d3.into_iter().flatten().flatten().collect();
    /// assert_eq!(d1, [1, 2, 3, 4, 5, 6, 7, 8]);
    /// ```
    ///
    /// 从这里可以看出，`flatten()` 并不会做“深度”摊平。
    /// 它只会去掉一层嵌套。也就是说，如果你对一个
    /// 三维数组调用 `flatten()`，得到的结果是
    /// 二维的，而不是一维的。要得到一维的
    /// 结构，你必须再调用一次 `flatten()`。
    ///
    /// [`flat_map()`]: Iterator::flat_map
    #[inline]
    #[stable(feature = "iterator_flatten", since = "1.29.0")]
    #[rustc_diagnostic_item = "iter_flatten"]
    fn flatten(self) -> Flatten<Self>
    where
        Self: Sized,
        Self::Item: IntoIterator,
    {
        Flatten::new(self)
    }

    /// 对每个长度为 `N` 的连续窗口（窗口就是相邻元素组成的一小段）调用给定的函数 `f`，
    /// 这些窗口都取自 `self`；本方法返回一个迭代器，用来产出 `f` 的各个输出结果。和 [`slice::windows()`] 一样，
    /// 映射时这些窗口也是相互重叠的。
    ///
    /// 在下面的例子中，闭包会被调用三次，传入的
    /// 参数分别是 `&['a', 'b']`、`&['b', 'c']` 和 `&['c', 'd']`。
    ///
    /// ```
    /// #![feature(iter_map_windows)]
    ///
    /// let strings = "abcd".chars()
    ///     .map_windows(|[x, y]| format!("{}+{}", x, y))
    ///     .collect::<Vec<String>>();
    ///
    /// assert_eq!(strings, vec!["a+b", "b+c", "c+d"]);
    /// ```
    ///
    /// 注意，常量参数 `N` 通常是由
    /// 闭包里解构（拆开）后的参数推断出来的。
    ///
    /// 返回的迭代器会产出 𝑘 − `N` + 1 个元素（其中 𝑘 是
    /// `self` 产出的元素个数）。如果 𝑘 小于 `N`，这个方法会返回一个
    /// 空的迭代器。
    ///
    /// [`slice::windows()`]: slice::windows
    /// [`FusedIterator`]: crate::iter::FusedIterator
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `N` 为零，就会引发 panic（程序报错并中止运行）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 计算相邻数字的和。
    ///
    /// ```
    /// #![feature(iter_map_windows)]
    ///
    /// let mut it = [1, 3, 8, 1].iter().map_windows(|&[a, b]| a + b);
    /// assert_eq!(it.next(), Some(4));  // 1 + 3
    /// assert_eq!(it.next(), Some(11)); // 3 + 8
    /// assert_eq!(it.next(), Some(9));  // 8 + 1
    /// assert_eq!(it.next(), None);
    /// ```
    ///
    /// 由于下面例子里的元素实现了 `Copy`，我们可以
    /// 直接复制这个数组，然后得到一个遍历各个窗口的迭代器。
    ///
    /// ```
    /// #![feature(iter_map_windows)]
    ///
    /// let mut it = "ferris".chars().map_windows(|w: &[_; 3]| *w);
    /// assert_eq!(it.next(), Some(['f', 'e', 'r']));
    /// assert_eq!(it.next(), Some(['e', 'r', 'r']));
    /// assert_eq!(it.next(), Some(['r', 'r', 'i']));
    /// assert_eq!(it.next(), Some(['r', 'i', 's']));
    /// assert_eq!(it.next(), None);
    /// ```
    ///
    /// 你也可以用这个函数检查迭代器里的元素是否已经排好序。
    /// 如果只是简单的情况，更推荐使用 [`Iterator::is_sorted`]。
    ///
    /// ```
    /// #![feature(iter_map_windows)]
    ///
    /// let mut it = [0.5, 1.0, 3.5, 3.0, 8.5, 8.5, f32::NAN].iter()
    ///     .map_windows(|[a, b]| a <= b);
    ///
    /// assert_eq!(it.next(), Some(true));  // 0.5 <= 1.0
    /// assert_eq!(it.next(), Some(true));  // 1.0 <= 3.5
    /// assert_eq!(it.next(), Some(false)); // 3.5 <= 3.0
    /// assert_eq!(it.next(), Some(true));  // 3.0 <= 8.5
    /// assert_eq!(it.next(), Some(true));  // 8.5 <= 8.5
    /// assert_eq!(it.next(), Some(false)); // 8.5 <= NAN
    /// assert_eq!(it.next(), None);
    /// ```
    ///
    /// 对于非融合（non-fused，返回 None 之后还可能再返回别的值）的迭代器，窗口会在产出 `None` 之后被重置。
    ///
    /// ```
    /// #![feature(iter_map_windows)]
    ///
    /// #[derive(Default)]
    /// struct NonFusedIterator {
    ///     state: i32,
    /// }
    ///
    /// impl Iterator for NonFusedIterator {
    ///     type Item = i32;
    ///
    ///     fn next(&mut self) -> Option<i32> {
    ///         let val = self.state;
    ///         self.state = self.state + 1;
    ///
    ///         // Skip every 5th number
    ///         if (val + 1) % 5 == 0 {
    ///             None
    ///         } else {
    ///             Some(val)
    ///         }
    ///     }
    /// }
    ///
    ///
    /// let mut iter = NonFusedIterator::default();
    ///
    /// assert_eq!(iter.next(), Some(0));
    /// assert_eq!(iter.next(), Some(1));
    /// assert_eq!(iter.next(), Some(2));
    /// assert_eq!(iter.next(), Some(3));
    /// assert_eq!(iter.next(), None);
    /// assert_eq!(iter.next(), Some(5));
    /// assert_eq!(iter.next(), Some(6));
    /// assert_eq!(iter.next(), Some(7));
    /// assert_eq!(iter.next(), Some(8));
    /// assert_eq!(iter.next(), None);
    /// assert_eq!(iter.next(), Some(10));
    /// assert_eq!(iter.next(), Some(11));
    ///
    /// let mut iter = NonFusedIterator::default()
    ///     .map_windows(|arr: &[_; 2]| *arr);
    ///
    /// assert_eq!(iter.next(), Some([0, 1]));
    /// assert_eq!(iter.next(), Some([1, 2]));
    /// assert_eq!(iter.next(), Some([2, 3]));
    /// assert_eq!(iter.next(), None);
    ///
    /// assert_eq!(iter.next(), Some([5, 6]));
    /// assert_eq!(iter.next(), Some([6, 7]));
    /// assert_eq!(iter.next(), Some([7, 8]));
    /// assert_eq!(iter.next(), None);
    ///
    /// assert_eq!(iter.next(), Some([10, 11]));
    /// assert_eq!(iter.next(), Some([11, 12]));
    /// assert_eq!(iter.next(), Some([12, 13]));
    /// assert_eq!(iter.next(), None);
    /// ```
    #[inline]
    #[unstable(feature = "iter_map_windows", issue = "87155")]
    fn map_windows<F, R, #[lint::panics_when_zero] const N: usize>(
        self,
        f: F,
    ) -> MapWindows<Self, F, N>
    where
        Self: Sized,
        F: FnMut(&[Self::Item; N]) -> R,
    {
        MapWindows::new(self, f)
    }

    /// 创建一个在第一次出现 [`None`] 后就结束的迭代器。
    ///
    /// 迭代器返回 [`None`] 之后，再调用它时可能会、也可能不会再次产出
    /// [`Some(T)`]。`fuse()` 会给迭代器套上一层适配器（套在外面、改变它行为的包装），保证一旦给出了
    /// [`None`]，它就永远只返回 [`None`]。
    ///
    /// 注意，[`Fuse`] 包装器对实现了
    /// [`FusedIterator`] trait（特征，规定了一组要实现的方法）的迭代器不起任何作用。因此，下面这种情况下 `fuse()` 的行为可能不正确：
    /// [`FusedIterator`] trait 的实现是错误的。
    ///
    /// [`Some(T)`]: Some
    /// [`FusedIterator`]: crate::iter::FusedIterator
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // an iterator which alternates between Some and None
    /// struct Alternate {
    ///     state: i32,
    /// }
    ///
    /// impl Iterator for Alternate {
    ///     type Item = i32;
    ///
    ///     fn next(&mut self) -> Option<i32> {
    ///         let val = self.state;
    ///         self.state = self.state + 1;
    ///
    ///         // if it's even, Some(i32), else None
    ///         (val % 2 == 0).then_some(val)
    ///     }
    /// }
    ///
    /// let mut iter = Alternate { state: 0 };
    ///
    /// // we can see our iterator going back and forth
    /// assert_eq!(iter.next(), Some(0));
    /// assert_eq!(iter.next(), None);
    /// assert_eq!(iter.next(), Some(2));
    /// assert_eq!(iter.next(), None);
    ///
    /// // however, once we fuse it...
    /// let mut iter = iter.fuse();
    ///
    /// assert_eq!(iter.next(), Some(4));
    /// assert_eq!(iter.next(), None);
    ///
    /// // it will always return `None` after the first time.
    /// assert_eq!(iter.next(), None);
    /// assert_eq!(iter.next(), None);
    /// assert_eq!(iter.next(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "iter_fuse"]
    fn fuse(self) -> Fuse<Self>
    where
        Self: Sized,
    {
        Fuse::new(self)
    }

    /// 对迭代器的每个元素做一点事情，然后把这个值继续传递下去。
    ///
    /// 使用迭代器时，你经常会把好几个迭代器串接起来。
    /// 写这种代码的时候，你可能想看看流水线（数据依次经过的一串处理步骤）的
    /// 各个环节里到底发生了什么。要做到这一点，只要插入
    /// 一个对 `inspect()` 的调用。
    ///
    /// `inspect()` 更常见的用法是当作调试工具，而不是留在
    /// 最终的代码里；不过在某些情况下它也很有用，比如错误在丢弃
    /// 之前需要先记录到日志里。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 4, 2, 3];
    ///
    /// // this iterator sequence is complex.
    /// let sum = a.iter()
    ///     .cloned()
    ///     .filter(|x| x % 2 == 0)
    ///     .fold(0, |sum, i| sum + i);
    ///
    /// println!("{sum}");
    ///
    /// // let's add some inspect() calls to investigate what's happening
    /// let sum = a.iter()
    ///     .cloned()
    ///     .inspect(|x| println!("about to filter: {x}"))
    ///     .filter(|x| x % 2 == 0)
    ///     .inspect(|x| println!("made it through filter: {x}"))
    ///     .fold(0, |sum, i| sum + i);
    ///
    /// println!("{sum}");
    /// ```
    ///
    /// 这会打印出：
    ///
    /// ```text
    /// 6
    /// about to filter: 1
    /// about to filter: 4
    /// made it through filter: 4
    /// about to filter: 2
    /// made it through filter: 2
    /// about to filter: 3
    /// 6
    /// ```
    ///
    /// 丢弃错误之前先把它们记录到日志里：
    ///
    /// ```
    /// let lines = ["1", "2", "a"];
    ///
    /// let sum: i32 = lines
    ///     .iter()
    ///     .map(|line| line.parse::<i32>())
    ///     .inspect(|num| {
    ///         if let Err(ref e) = *num {
    ///             println!("Parsing error: {e}");
    ///         }
    ///     })
    ///     .filter_map(Result::ok)
    ///     .sum();
    ///
    /// println!("Sum: {sum}");
    /// ```
    ///
    /// 这会打印出：
    ///
    /// ```text
    /// Parsing error: invalid digit found in string
    /// Sum: 3
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "inspect"]
    fn inspect<F>(self, f: F) -> Inspect<Self, F>
    where
        Self: Sized,
        F: FnMut(&Self::Item),
    {
        Inspect::new(self, f)
    }

    /// 为这个 `Iterator` 实例创建一个“按引用”（by reference）适配器。
    ///
    /// 在“按引用”适配器上调用消费型方法（直接或间接调用 `next`）
    /// 会消费原来的迭代器，
    /// 但取得所有权（拥有并支配某个值的资格）的方法（也就是那些带 `self` 参数的方法）
    /// 只会拿走“按引用”迭代器的所有权。
    ///
    /// 这在你想要使用取得所有权的方法
    /// （比如下面例子里的 `take`）、
    /// 同时又不想交出原来迭代器的所有权时很有用，
    /// 这样你之后还能继续使用原来的迭代器。
    ///
    /// 它使用了 [`impl<I: Iterator + ?Sized> Iterator for &mut I { type Item = I::Item; ...}`](Iterator#impl-Iterator-for-%26mut+I)。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut words = ["hello", "world", "of", "Rust"].into_iter();
    ///
    /// // Take the first two words.
    /// let hello_world: Vec<_> = words.by_ref().take(2).collect();
    /// assert_eq!(hello_world, vec!["hello", "world"]);
    ///
    /// // Collect the rest of the words.
    /// // We can only do this because we used `by_ref` earlier.
    /// let of_rust: Vec<_> = words.collect();
    /// assert_eq!(of_rust, vec!["of", "Rust"]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn by_ref(&mut self) -> &mut Self
    where
        Self: Sized,
    {
        self
    }

    /// 把一个迭代器转换成一个集合（collection，用来装一堆东西的容器）。
    ///
    /// `collect()` 会取得一个迭代器的所有权，并生成你要求的
    /// 那种集合。迭代器本身并不知道自己
    /// 最终会被装进哪种容器；目标集合完全由你要求
    /// `collect()` 返回的类型来决定。这让 `collect()` 成为标准库里
    /// 更强大的方法之一，而且它在各种各样的
    /// 场景中都会派上用场。
    ///
    /// `collect()` 最基本的用法是把一种
    /// 集合变成另一种。你先拿出一个集合，对它调用 [`iter`]，
    /// 做一系列转换，最后再 `collect()`。
    ///
    /// `collect()` 也可以创建一些并不算典型
    /// 集合的类型实例。例如，[`String`] 可以由一个个 [`char`] 拼成，
    /// 而一个产出 [`Result<T, E>`][`Result`] 元素的迭代器，可以收集
    /// 成 `Result<Collection<T>, E>`。更多例子见下面的示例。
    ///
    /// 因为 `collect()` 非常通用，所以可能在类型
    /// 推断（编译器自动判断类型的过程）上引起问题。因此，`collect()` 是少数几个你会用到
    /// 那种被亲切地称为“turbofish”（涡轮鱼）的语法的地方：`::<>`。这
    /// 能帮助推断算法明确地知道你想把元素收集
    /// 到哪一种集合里。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let doubled: Vec<i32> = a.iter()
    ///                          .map(|x| x * 2)
    ///                          .collect();
    ///
    /// assert_eq!(vec![2, 4, 6], doubled);
    /// ```
    ///
    /// 注意，我们需要在左边写上 `: Vec<i32>`。这是因为
    /// 我们也可以改成收集到别的类型里，比如 [`VecDeque<T>`]：
    ///
    /// [`VecDeque<T>`]: ../../std/collections/struct.VecDeque.html
    ///
    /// ```
    /// use std::collections::VecDeque;
    ///
    /// let a = [1, 2, 3];
    ///
    /// let doubled: VecDeque<i32> = a.iter().map(|x| x * 2).collect();
    ///
    /// assert_eq!(2, doubled[0]);
    /// assert_eq!(4, doubled[1]);
    /// assert_eq!(6, doubled[2]);
    /// ```
    ///
    /// 改用“turbofish”，而不是给 `doubled` 标注类型：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let doubled = a.iter().map(|x| x * 2).collect::<Vec<i32>>();
    ///
    /// assert_eq!(vec![2, 4, 6], doubled);
    /// ```
    ///
    /// 因为 `collect()` 只关心你要收集到什么类型里，所以
    /// 你仍然可以在 turbofish 里使用部分的类型提示 `_`：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let doubled = a.iter().map(|x| x * 2).collect::<Vec<_>>();
    ///
    /// assert_eq!(vec![2, 4, 6], doubled);
    /// ```
    ///
    /// 用 `collect()` 生成一个 [`String`]：
    ///
    /// ```
    /// let chars = ['g', 'd', 'k', 'k', 'n'];
    ///
    /// let hello: String = chars.into_iter()
    ///     .map(|x| x as u8)
    ///     .map(|x| (x + 1) as char)
    ///     .collect();
    ///
    /// assert_eq!("hello", hello);
    /// ```
    ///
    /// 如果你有一列 [`Result<T, E>`][`Result`]，可以用 `collect()`
    /// 来看看其中有没有失败的情况：
    ///
    /// ```
    /// let results = [Ok(1), Err("nope"), Ok(3), Err("bad")];
    ///
    /// let result: Result<Vec<_>, &str> = results.into_iter().collect();
    ///
    /// // gives us the first error
    /// assert_eq!(Err("nope"), result);
    ///
    /// let results = [Ok(1), Ok(3)];
    ///
    /// let result: Result<Vec<_>, &str> = results.into_iter().collect();
    ///
    /// // gives us the list of answers
    /// assert_eq!(Ok(vec![1, 3]), result);
    /// ```
    ///
    /// [`iter`]: Iterator::next
    /// [`String`]: ../../std/string/struct.String.html
    /// [`char`]: type@char
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "if you really need to exhaust the iterator, consider `.for_each(drop)` instead"]
    #[rustc_diagnostic_item = "iterator_collect_fn"]
    #[rustc_non_const_trait_method]
    fn collect<B: FromIterator<Self::Item>>(self) -> B
    where
        Self: Sized,
    {
        // This is too aggressive to turn on for everything all the time, but PR#137908
        // accidentally noticed that some rustc iterators had malformed `size_hint`s,
        // so this will help catch such things in debug-assertions-std runners,
        // even if users won't actually ever see it.
        if cfg!(debug_assertions) {
            let hint = self.size_hint();
            assert!(hint.1.is_none_or(|high| high >= hint.0), "Malformed size_hint {hint:?}");
        }

        FromIterator::from_iter(self)
    }

    /// 把一个迭代器转换成一个集合，但这是可能失败的操作：一旦遇到
    /// 失败，就会立即停下（短路）。
    ///
    /// `try_collect()` 是 [`collect()`][`collect`] 的一个变种，它允许在收集
    /// 的过程中进行可能失败的转换。它的主要用途是简化这样一类转换：把产出
    /// [`Option<T>`][`Option`] 的迭代器变成 `Option<Collection<T>>`，对其他 [`Try`]
    /// 类型（例如 [`Result`]）也是同理。
    ///
    /// 重要的是，`try_collect()` 并不要求外层的 [`Try`] 类型也实现 [`FromIterator`]；
    /// 只有 `Try::Output` 对应的内层类型必须实现它。具体来说，
    /// 这意味着收集到 `ControlFlow<_, Vec<i32>>` 里是合法的，因为 `Vec<i32>` 实现了
    /// [`FromIterator`]，尽管 [`ControlFlow`] 并没有实现。
    ///
    /// 另外，如果在 `try_collect()` 执行过程中遇到了失败，迭代器仍然是有效的，
    /// 还可以继续使用；这时它会从引发失败的那个
    /// 元素的后面继续迭代。具体如何运作，见下面最后一个例子。
    ///
    /// # <a id="examples"></a>示例
    /// 成功地把一个产出 `Option<i32>` 的迭代器收集成 `Option<Vec<i32>>`：
    /// ```
    /// #![feature(iterator_try_collect)]
    ///
    /// let u = vec![Some(1), Some(2), Some(3)];
    /// let v = u.into_iter().try_collect::<Vec<i32>>();
    /// assert_eq!(v, Some(vec![1, 2, 3]));
    /// ```
    ///
    /// 用同样的方式收集，但失败了：
    /// ```
    /// #![feature(iterator_try_collect)]
    ///
    /// let u = vec![Some(1), Some(2), None, Some(3)];
    /// let v = u.into_iter().try_collect::<Vec<i32>>();
    /// assert_eq!(v, None);
    /// ```
    ///
    /// 类似的例子，不过用的是 `Result`：
    /// ```
    /// #![feature(iterator_try_collect)]
    ///
    /// let u: Vec<Result<i32, ()>> = vec![Ok(1), Ok(2), Ok(3)];
    /// let v = u.into_iter().try_collect::<Vec<i32>>();
    /// assert_eq!(v, Ok(vec![1, 2, 3]));
    ///
    /// let u = vec![Ok(1), Ok(2), Err(()), Ok(3)];
    /// let v = u.into_iter().try_collect::<Vec<i32>>();
    /// assert_eq!(v, Err(()));
    /// ```
    ///
    /// 最后，就连 [`ControlFlow`] 也可以，尽管它
    /// 并没有实现 [`FromIterator`]。还要注意，即使遇到了失败，
    /// 这个迭代器也仍然可以继续使用：
    ///
    /// ```
    /// #![feature(iterator_try_collect)]
    ///
    /// use core::ops::ControlFlow::{Break, Continue};
    ///
    /// let u = [Continue(1), Continue(2), Break(3), Continue(4), Continue(5)];
    /// let mut it = u.into_iter();
    ///
    /// let v = it.try_collect::<Vec<_>>();
    /// assert_eq!(v, Break(3));
    ///
    /// let v = it.try_collect::<Vec<_>>();
    /// assert_eq!(v, Continue(vec![4, 5]));
    /// ```
    ///
    /// [`collect`]: Iterator::collect
    #[inline]
    #[unstable(feature = "iterator_try_collect", issue = "94047")]
    #[rustc_non_const_trait_method]
    fn try_collect<B>(&mut self) -> ChangeOutputType<Self::Item, B>
    where
        Self: Sized,
        Self::Item: Try<Residual: Residual<B>>,
        B: FromIterator<<Self::Item as Try>::Output>,
    {
        try_process(ByRefSized(self), |i| i.collect())
    }

    /// 把迭代器里的所有元素收集到一个集合里。
    ///
    /// 这个方法会消费迭代器，把它的所有元素都添加到
    /// 传进来的集合里，然后把这个集合返回，所以调用链（一串连着写下去的方法调用）
    /// 可以继续下去。
    ///
    /// 当你已经有一个集合，并且想把迭代器里的
    /// 元素添加进去时，这个方法很有用。
    ///
    /// 这个方法是一个便捷方法，用来调用 [Extend::extend](trait.Extend.html)，
    /// 只不过它是在迭代器上调用，而不是在集合上调用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(iter_collect_into)]
    ///
    /// let a = [1, 2, 3];
    /// let mut vec: Vec::<i32> = vec![0, 1];
    ///
    /// a.iter().map(|x| x * 2).collect_into(&mut vec);
    /// a.iter().map(|x| x * 10).collect_into(&mut vec);
    ///
    /// assert_eq!(vec, vec![0, 1, 2, 4, 6, 10, 20, 30]);
    /// ```
    ///
    /// 可以手动给 `Vec` 设置好容量，避免重新分配内存：
    ///
    /// ```
    /// #![feature(iter_collect_into)]
    ///
    /// let a = [1, 2, 3];
    /// let mut vec: Vec::<i32> = Vec::with_capacity(6);
    ///
    /// a.iter().map(|x| x * 2).collect_into(&mut vec);
    /// a.iter().map(|x| x * 10).collect_into(&mut vec);
    ///
    /// assert_eq!(6, vec.capacity());
    /// assert_eq!(vec, vec![2, 4, 6, 10, 20, 30]);
    /// ```
    ///
    /// 返回的可变引用可以用来继续调用链：
    ///
    /// ```
    /// #![feature(iter_collect_into)]
    ///
    /// let a = [1, 2, 3];
    /// let mut vec: Vec::<i32> = Vec::with_capacity(6);
    ///
    /// let count = a.iter().collect_into(&mut vec).iter().count();
    ///
    /// assert_eq!(count, vec.len());
    /// assert_eq!(vec, vec![1, 2, 3]);
    ///
    /// let count = a.iter().collect_into(&mut vec).iter().count();
    ///
    /// assert_eq!(count, vec.len());
    /// assert_eq!(vec, vec![1, 2, 3, 1, 2, 3]);
    /// ```
    #[inline]
    #[unstable(feature = "iter_collect_into", issue = "94780")]
    #[rustc_non_const_trait_method]
    fn collect_into<E: Extend<Self::Item>>(self, collection: &mut E) -> &mut E
    where
        Self: Sized,
    {
        collection.extend(self);
        collection
    }

    /// 消费一个迭代器，并用它创建两个集合。
    ///
    /// 传给 `partition()` 的谓词（做判断的函数）可以返回 `true`，也可以返回 `false`。
    /// `partition()` 会返回一对值：其中一个是所有让谓词返回
    /// `true` 的元素，另一个是所有让谓词返回 `false` 的元素。
    ///
    /// 另请参阅 [`is_partitioned()`] 和 [`partition_in_place()`]。
    ///
    /// [`is_partitioned()`]: Iterator::is_partitioned
    /// [`partition_in_place()`]: Iterator::partition_in_place
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let (even, odd): (Vec<_>, Vec<_>) = a
    ///     .into_iter()
    ///     .partition(|n| n % 2 == 0);
    ///
    /// assert_eq!(even, [2]);
    /// assert_eq!(odd, [1, 3]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_non_const_trait_method]
    #[rustc_diagnostic_item = "iter_partition"]
    fn partition<B, F>(self, f: F) -> (B, B)
    where
        Self: Sized,
        B: Default + Extend<Self::Item>,
        F: FnMut(&Self::Item) -> bool,
    {
        #[inline]
        fn extend<'a, T, B: Extend<T>>(
            mut f: impl FnMut(&T) -> bool + 'a,
            left: &'a mut B,
            right: &'a mut B,
        ) -> impl FnMut((), T) + 'a {
            move |(), x| {
                if f(&x) {
                    left.extend_one(x);
                } else {
                    right.extend_one(x);
                }
            }
        }

        let mut left: B = Default::default();
        let mut right: B = Default::default();

        self.fold((), extend(f, &mut left, &mut right));

        (left, right)
    }

    /// 按照给定的谓词（判断函数）*就地*（in-place，直接在原来的存储上调整，不另建副本）重新排列这个迭代器的元素，
    /// 使得所有让谓词返回 `true` 的元素都排在让谓词返回 `false` 的元素前面。
    /// 返回找到的 `true` 元素的个数。
    ///
    /// 划分后，各元素之间原来的相对顺序不会保留。
    ///
    /// # <a id="current-implementation"></a>当前的实现
    ///
    /// 目前的算法会先找出第一个让谓词（判断函数）得出 false 的元素，
    /// 再找出最后一个让谓词得出 true 的元素，然后反复交换这两个元素。
    ///
    /// 时间复杂度（所需时间随元素个数增长的变化规律）：*O*(*n*)
    ///
    /// 另请参阅 [`is_partitioned()`] 和 [`partition()`]。
    ///
    /// [`is_partitioned()`]: Iterator::is_partitioned
    /// [`partition()`]: Iterator::partition
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(iter_partition_in_place)]
    ///
    /// let mut a = [1, 2, 3, 4, 5, 6, 7];
    ///
    /// // Partition in-place between evens and odds
    /// let i = a.iter_mut().partition_in_place(|n| n % 2 == 0);
    ///
    /// assert_eq!(i, 3);
    /// assert!(a[..i].iter().all(|n| n % 2 == 0)); // evens
    /// assert!(a[i..].iter().all(|n| n % 2 == 1)); // odds
    /// ```
    #[unstable(feature = "iter_partition_in_place", issue = "62543")]
    #[rustc_non_const_trait_method]
    fn partition_in_place<'a, T: 'a, P>(mut self, ref mut predicate: P) -> usize
    where
        Self: Sized + DoubleEndedIterator<Item = &'a mut T>,
        P: FnMut(&T) -> bool,
    {
        // FIXME: should we worry about the count overflowing? The only way to have more than
        // `usize::MAX` mutable references is with ZSTs, which aren't useful to partition...

        // These closure "factory" functions exist to avoid genericity in `Self`.

        #[inline]
        fn is_false<'a, T>(
            predicate: &'a mut impl FnMut(&T) -> bool,
            true_count: &'a mut usize,
        ) -> impl FnMut(&&mut T) -> bool + 'a {
            move |x| {
                let p = predicate(&**x);
                *true_count += p as usize;
                !p
            }
        }

        #[inline]
        fn is_true<T>(predicate: &mut impl FnMut(&T) -> bool) -> impl FnMut(&&mut T) -> bool + '_ {
            move |x| predicate(&**x)
        }

        // Repeatedly find the first `false` and swap it with the last `true`.
        let mut true_count = 0;
        while let Some(head) = self.find(is_false(predicate, &mut true_count)) {
            if let Some(tail) = self.rfind(is_true(predicate)) {
                crate::mem::swap(head, tail);
                true_count += 1;
            } else {
                break;
            }
        }
        true_count
    }

    /// 检查这个迭代器的元素是否已经按照给定的谓词（判断函数）划分好了，
    /// 也就是说，所有让谓词返回 `true` 的元素都排在让谓词返回 `false` 的元素前面。
    ///
    /// 另请参阅 [`partition()`] 和 [`partition_in_place()`]。
    ///
    /// [`partition()`]: Iterator::partition
    /// [`partition_in_place()`]: Iterator::partition_in_place
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(iter_is_partitioned)]
    ///
    /// assert!("Iterator".chars().is_partitioned(char::is_uppercase));
    /// assert!(!"IntoIterator".chars().is_partitioned(char::is_uppercase));
    /// ```
    #[unstable(feature = "iter_is_partitioned", issue = "62544")]
    #[rustc_non_const_trait_method]
    fn is_partitioned<P>(mut self, mut predicate: P) -> bool
    where
        Self: Sized,
        P: FnMut(Self::Item) -> bool,
    {
        // Either all items test `true`, or the first clause stops at `false`
        // and we check that there are no more `true` items after that.
        self.all(&mut predicate) || !self.any(predicate)
    }

    /// 一个迭代器方法：只要函数一直返回成功，就不断应用它，
    /// 最后得到单个最终值。
    ///
    /// `try_fold()` 接收两个参数：一个初始值，和一个闭包，这个闭包有
    /// 两个参数：“累加器”（存放到目前为止累计结果的值）和一个元素。闭包要么
    /// 返回成功，并给出累加器在下一轮迭代时应该有的值；
    /// 要么返回失败，并带出一个错误值，这个错误值
    /// 会立即传回给调用者（这就是短路：一出错就马上停下）。
    ///
    /// 初始值就是累加器在第一次调用时的值。如果对这个迭代器的
    /// 每个元素应用闭包都成功了，
    /// `try_fold()` 就会把最终的累加器作为成功结果返回。
    ///
    /// 折叠（把元素一个个合并进累加器的做法）在下面的情况很有用：你有一组东西，
    /// 并想从中得出单个值。
    ///
    /// # <a id="note-to-implementors"></a>给实现者的说明
    ///
    /// 其他几个（向前遍历的）方法都有默认实现，它们是基于
    /// 这个方法写出来的，所以只要你能做得比默认实现更好，就尽量
    /// 显式地实现它（默认实现只是一个 `for` 循环）。
    ///
    /// 特别是，要尽量让这个方法在组成该迭代器的各个内部部件上调用 `try_fold()`。
    /// 如果需要多次调用，
    /// 那么用 `?` 运算符来一路传递累加器的值会很方便，
    /// 但要小心，在那些提前返回之前，必须先维护好所有不变量
    /// （需要始终保持成立的条件）。这是一个 `&mut self` 方法，所以
    /// 在这里遇到错误之后，迭代必须还能接着进行。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// // the checked sum of all of the elements of the array
    /// let sum = a.into_iter().try_fold(0i8, |acc, x| acc.checked_add(x));
    ///
    /// assert_eq!(sum, Some(6));
    /// ```
    ///
    /// 短路：
    ///
    /// ```
    /// let a = [10, 20, 30, 100, 40, 50];
    /// let mut iter = a.into_iter();
    ///
    /// // This sum overflows when adding the 100 element
    /// let sum = iter.try_fold(0i8, |acc, x| acc.checked_add(x));
    /// assert_eq!(sum, None);
    ///
    /// // Because it short-circuited, the remaining elements are still
    /// // available through the iterator.
    /// assert_eq!(iter.len(), 2);
    /// assert_eq!(iter.next(), Some(40));
    /// ```
    ///
    /// 虽然你不能在闭包里用 `break` 跳出，但 [`ControlFlow`] 类型可以做到
    /// 类似的事情：
    ///
    /// ```
    /// use std::ops::ControlFlow;
    ///
    /// let triangular = (1..30).try_fold(0_i8, |prev, x| {
    ///     if let Some(next) = prev.checked_add(x) {
    ///         ControlFlow::Continue(next)
    ///     } else {
    ///         ControlFlow::Break(prev)
    ///     }
    /// });
    /// assert_eq!(triangular, ControlFlow::Break(120));
    ///
    /// let triangular = (1..30).try_fold(0_u64, |prev, x| {
    ///     if let Some(next) = prev.checked_add(x) {
    ///         ControlFlow::Continue(next)
    ///     } else {
    ///         ControlFlow::Break(prev)
    ///     }
    /// });
    /// assert_eq!(triangular, ControlFlow::Continue(435));
    /// ```
    #[inline]
    #[stable(feature = "iterator_try_fold", since = "1.27.0")]
    #[rustc_diagnostic_item = "iter_try_fold"]
    fn try_fold<B, F, R>(&mut self, init: B, mut f: F) -> R
    where
        Self: Sized,
        F: [const] FnMut(B, Self::Item) -> R + [const] Destruct,
        R: [const] Try<Output = B>,
    {
        let mut accum = init;
        while let Some(x) = self.next() {
            accum = f(accum, x)?;
        }
        try { accum }
    }

    /// 一个迭代器方法，它对迭代器里的每个元素应用一个可能失败的函数，
    /// 遇到第一个错误就停下，并返回那个错误。
    ///
    /// 也可以把它看作 [`for_each()`] 的可能失败版本，
    /// 或者 [`try_fold()`] 的无状态版本（不带着累加器一路传递）。
    ///
    /// [`for_each()`]: Iterator::for_each
    /// [`try_fold()`]: Iterator::try_fold
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::fs::rename;
    /// use std::io::{stdout, Write};
    /// use std::path::Path;
    ///
    /// let data = ["no_tea.txt", "stale_bread.json", "torrential_rain.png"];
    ///
    /// let res = data.iter().try_for_each(|x| writeln!(stdout(), "{x}"));
    /// assert!(res.is_ok());
    ///
    /// let mut it = data.iter().cloned();
    /// let res = it.try_for_each(|x| rename(x, Path::new(x).with_extension("old")));
    /// assert!(res.is_err());
    /// // It short-circuited, so the remaining items are still in the iterator:
    /// assert_eq!(it.next(), Some("stale_bread.json"));
    /// ```
    ///
    /// [`ControlFlow`] 类型可以用在这个方法上，来应对那些
    /// 在普通循环里你会用 `break` 和 `continue` 的场合：
    ///
    /// ```
    /// use std::ops::ControlFlow;
    ///
    /// let r = (2..100).try_for_each(|x| {
    ///     if 323 % x == 0 {
    ///         return ControlFlow::Break(x)
    ///     }
    ///
    ///     ControlFlow::Continue(())
    /// });
    /// assert_eq!(r, ControlFlow::Break(17));
    /// ```
    #[inline]
    #[stable(feature = "iterator_try_fold", since = "1.27.0")]
    #[rustc_non_const_trait_method]
    #[rustc_diagnostic_item = "iter_try_for_each"]
    fn try_for_each<F, R>(&mut self, f: F) -> R
    where
        Self: Sized,
        F: FnMut(Self::Item) -> R,
        R: Try<Output = ()>,
    {
        #[inline]
        fn call<T, R>(mut f: impl FnMut(T) -> R) -> impl FnMut((), T) -> R {
            move |(), x| f(x)
        }

        self.try_fold((), call(f))
    }

    /// 通过反复应用一个运算，把每个元素依次折叠（合并）进一个累加器（存放累计结果的值）里，
    /// 并返回最终结果。
    ///
    /// `fold()` 接收两个参数：一个初始值，和一个闭包，这个闭包有
    /// 两个参数：“累加器”和一个元素。闭包返回的值
    /// 就是累加器在下一轮迭代时应该有的值。
    ///
    /// 初始值就是累加器在第一次调用时
    /// 拥有的值。
    ///
    /// 把这个闭包应用到迭代器的每个元素之后，`fold()` 会
    /// 返回累加器。
    ///
    /// 这种操作有时也叫“reduce”（归约）或“inject”（注入）。
    ///
    /// 折叠（把元素一个个合并进累加器的做法）在下面的情况很有用：你有一组东西，
    /// 并想从中得出单个值。
    ///
    /// 注意：`fold()` 以及其他类似的会遍历整个迭代器的方法，
    /// 用在无限迭代器上时可能永远不会结束，即使对那些本来能在有限时间内
    /// 得出结果的 trait 也是如此。
    ///
    /// 注意：如果累加器的类型和元素的类型相同，可以用 [`reduce()`] 来把
    /// 第一个元素当作初始值。
    ///
    /// 注意：`fold()` 按*左结合*（从左往右依次合并）的方式合并元素。对于
    /// 像 `+` 这样满足结合律的运算符，元素按什么顺序合并并不重要；但对于像
    /// `-` 这样不满足结合律的运算符，顺序就会影响最终结果。
    /// 想要 `fold()` 的*右结合*（从右往左依次合并）版本，请参阅 [`DoubleEndedIterator::rfold()`]。
    ///
    /// # <a id="note-to-implementors"></a>给实现者的说明
    ///
    /// 其他几个（向前遍历的）方法都有默认实现，它们是基于
    /// 这个方法写出来的，所以只要你能做得比默认实现更好，就尽量
    /// 显式地实现它（默认实现只是一个 `for` 循环）。
    ///
    /// 特别是，要尽量让这个方法在各个内部部件上调用 `fold()`，
    /// 这个迭代器正是由这些内部部件组合而成的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// // the sum of all of the elements of the array
    /// let sum = a.iter().fold(0, |acc, x| acc + x);
    ///
    /// assert_eq!(sum, 6);
    /// ```
    ///
    /// 我们来一步步看看这里每一步迭代都做了什么：
    ///
    /// | 元素 | acc | x | 结果 |
    /// |---------|-----|---|--------|
    /// |         | 0   |   |        |
    /// | 1       | 0   | 1 | 1      |
    /// | 2       | 1   | 2 | 3      |
    /// | 3       | 3   | 3 | 6      |
    ///
    /// 所以，最终结果是 `6`。
    ///
    /// 这个例子展示了 `fold()` 的左结合特性：
    /// 它从一个初始值开始，构建出一个字符串，
    /// 然后从前往后，依次把每个元素接上去：
    ///
    /// ```
    /// let numbers = [1, 2, 3, 4, 5];
    ///
    /// let zero = "0".to_string();
    ///
    /// let result = numbers.iter().fold(zero, |acc, &x| {
    ///     format!("({acc} + {x})")
    /// });
    ///
    /// assert_eq!(result, "(((((0 + 1) + 2) + 3) + 4) + 5)");
    /// ```
    /// 对于还不太常用迭代器的人来说，很常见的做法是写一个
    /// `for` 循环来处理一组东西，逐步算出一个结果。这类代码
    /// 都可以改写成 `fold()`：
    ///
    /// [`for`]: ../../book/ch03-05-control-flow.html#looping-through-a-collection-with-for
    ///
    /// ```
    /// let numbers = [1, 2, 3, 4, 5];
    ///
    /// let mut result = 0;
    ///
    /// // for loop:
    /// for i in &numbers {
    ///     result = result + i;
    /// }
    ///
    /// // fold:
    /// let result2 = numbers.iter().fold(0, |acc, &x| acc + x);
    ///
    /// // they're the same
    /// assert_eq!(result, result2);
    /// ```
    ///
    /// [`reduce()`]: Iterator::reduce
    #[doc(alias = "inject", alias = "foldl")]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "iter_fold"]
    fn fold<B, F>(mut self, init: B, mut f: F) -> B
    where
        Self: Sized + [const] Destruct,
        F: [const] FnMut(B, Self::Item) -> B + [const] Destruct,
    {
        let mut accum = init;
        while let Some(x) = self.next() {
            accum = f(accum, x);
        }
        accum
    }

    /// 通过反复应用一个归约（reduce，把元素一步步合并成一个）运算，
    /// 把多个元素归并为单个值。
    ///
    /// 如果迭代器是空的，就返回 [`None`]；否则返回
    /// 归约的结果。
    ///
    /// 归约函数是一个带两个参数的闭包：一个“累加器”（存放到目前为止累计结果的值）和一个元素。
    /// 对于至少有一个元素的迭代器，这和 [`fold()`] 是一样的，
    /// 只是把迭代器的第一个元素当作累加器的初始值，然后把
    /// 后面的每个元素都折叠进去。
    ///
    /// [`fold()`]: Iterator::fold
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// let reduced: i32 = (1..10).reduce(|acc, e| acc + e).unwrap_or(0);
    /// assert_eq!(reduced, 45);
    ///
    /// // Which is equivalent to doing it with `fold`:
    /// let folded: i32 = (1..10).fold(0, |acc, e| acc + e);
    /// assert_eq!(reduced, folded);
    /// ```
    #[inline]
    #[stable(feature = "iterator_fold_self", since = "1.51.0")]
    #[rustc_diagnostic_item = "iter_reduce"]
    fn reduce<F>(mut self, f: F) -> Option<Self::Item>
    where
        Self: Sized + [const] Destruct,
        F: [const] FnMut(Self::Item, Self::Item) -> Self::Item + [const] Destruct,
    {
        let first = self.next()?;
        Some(self.fold(first, f))
    }

    /// 通过反复应用一个归约（reduce，把元素一步步合并成一个）运算，把多个元素归并为单个值。如果
    /// 闭包返回失败，这个失败会立即传回给调用者。
    ///
    /// 这个方法的返回类型取决于闭包的返回类型。如果闭包
    /// 返回 `Result<Self::Item, E>`，那么这个函数会返回 `Result<Option<Self::Item>,
    /// E>`。如果闭包返回 `Option<Self::Item>`，那么这个函数会返回
    /// `Option<Option<Self::Item>>`。
    ///
    /// 在空迭代器上调用时，这个函数会返回 `Some(None)` 或者
    /// `Ok(None)`，具体是哪一个取决于所传入闭包的类型。
    ///
    /// 对于至少有一个元素的迭代器，这基本上等同于用迭代器的第一个元素
    /// 作为累加器的初始值来调用 [`try_fold()`]。
    ///
    /// [`try_fold()`]: Iterator::try_fold
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 安全地计算一串数字的和：
    ///
    /// ```
    /// #![feature(iterator_try_reduce)]
    ///
    /// let numbers: Vec<usize> = vec![10, 20, 5, 23, 0];
    /// let sum = numbers.into_iter().try_reduce(|x, y| x.checked_add(y));
    /// assert_eq!(sum, Some(Some(58)));
    /// ```
    ///
    /// 判断归约是不是短路（提前中止）了：
    ///
    /// ```
    /// #![feature(iterator_try_reduce)]
    ///
    /// let numbers = vec![1, 2, 3, usize::MAX, 4, 5];
    /// let sum = numbers.into_iter().try_reduce(|x, y| x.checked_add(y));
    /// assert_eq!(sum, None);
    /// ```
    ///
    /// 判断是不是因为没有元素而根本没有进行归约：
    ///
    /// ```
    /// #![feature(iterator_try_reduce)]
    ///
    /// let numbers: Vec<usize> = Vec::new();
    /// let sum = numbers.into_iter().try_reduce(|x, y| x.checked_add(y));
    /// assert_eq!(sum, Some(None));
    /// ```
    ///
    /// 改用 [`Result`]，而不是 [`Option`]：
    ///
    /// ```
    /// #![feature(iterator_try_reduce)]
    ///
    /// let numbers = vec!["1", "2", "3", "4", "5"];
    /// let max: Result<Option<_>, <usize as std::str::FromStr>::Err> =
    ///     numbers.into_iter().try_reduce(|x, y| {
    ///         if x.parse::<usize>()? > y.parse::<usize>()? { Ok(x) } else { Ok(y) }
    ///     });
    /// assert_eq!(max, Ok(Some("5")));
    /// ```
    #[inline]
    #[unstable(feature = "iterator_try_reduce", issue = "87053")]
    fn try_reduce<R>(
        &mut self,
        f: impl [const] FnMut(Self::Item, Self::Item) -> R + [const] Destruct,
    ) -> ChangeOutputType<R, Option<R::Output>>
    where
        Self: Sized,
        R: [const] Try<Output = Self::Item, Residual: [const] Residual<Option<Self::Item>>>,
    {
        let first = match self.next() {
            Some(i) => i,
            None => return Try::from_output(None),
        };

        match self.try_fold(first, f).branch() {
            ControlFlow::Break(r) => FromResidual::from_residual(r),
            ControlFlow::Continue(i) => Try::from_output(Some(i)),
        }
    }

    /// 测试迭代器的每个元素是否都满足谓词（判断函数）。
    ///
    /// `all()` 接收一个返回 `true` 或 `false` 的闭包。它会把
    /// 这个闭包应用到迭代器的每个元素上；如果这些元素全都返回
    /// `true`，那么 `all()` 也返回 true。只要有任何一个元素返回 `false`，它
    /// 就返回 `false`。
    ///
    /// `all()` 是短路的（一确定结果就提前停下）；换句话说，它一找到
    /// 一个 `false` 就会停止处理，因为不管再发生什么，
    /// 结果都会是 `false`。
    ///
    /// 空迭代器返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// assert!(a.into_iter().all(|x| x > 0));
    ///
    /// assert!(!a.into_iter().all(|x| x > 2));
    /// ```
    ///
    /// 遇到第一个 `false` 就停止：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let mut iter = a.into_iter();
    ///
    /// assert!(!iter.all(|x| x != 2));
    ///
    /// // we can still use `iter`, as there are more elements.
    /// assert_eq!(iter.next(), Some(3));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "iter_all"]
    fn all<F>(&mut self, f: F) -> bool
    where
        Self: Sized,
        F: [const] FnMut(Self::Item) -> bool + [const] Destruct,
    {
        #[rustc_const_unstable(feature = "const_iter", issue = "92476")]
        #[inline]
        const fn check<T>(
            mut f: impl [const] FnMut(T) -> bool + [const] Destruct,
        ) -> impl [const] FnMut((), T) -> ControlFlow<()> + [const] Destruct {
            const move |(), x| {
                if f(x) { ControlFlow::Continue(()) } else { ControlFlow::Break(()) }
            }
        }
        self.try_fold((), check(f)) == ControlFlow::Continue(())
    }

    /// 测试迭代器中是否有任意一个元素满足谓词（判断函数）。
    ///
    /// `any()` 接收一个返回 `true` 或 `false` 的闭包。它会把
    /// 这个闭包应用到迭代器的每个元素上；只要有任何一个元素返回
    /// `true`，那么 `any()` 也返回 true。如果它们全都返回 `false`，它
    /// 就返回 `false`。
    ///
    /// `any()` 是短路的（一确定结果就提前停下）；换句话说，它一找到
    /// 一个 `true` 就会停止处理，因为不管再发生什么，
    /// 结果都会是 `true`。
    ///
    /// 空迭代器返回 `false`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// assert!(a.into_iter().any(|x| x > 0));
    ///
    /// assert!(!a.into_iter().any(|x| x > 5));
    /// ```
    ///
    /// 遇到第一个 `true` 就停止：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let mut iter = a.into_iter();
    ///
    /// assert!(iter.any(|x| x != 2));
    ///
    /// // we can still use `iter`, as there are more elements.
    /// assert_eq!(iter.next(), Some(2));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_non_const_trait_method]
    #[rustc_diagnostic_item = "iter_any"]
    fn any<F>(&mut self, f: F) -> bool
    where
        Self: Sized,
        F: FnMut(Self::Item) -> bool,
    {
        #[inline]
        fn check<T>(mut f: impl FnMut(T) -> bool) -> impl FnMut((), T) -> ControlFlow<()> {
            move |(), x| {
                if f(x) { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
            }
        }

        self.try_fold((), check(f)) == ControlFlow::Break(())
    }

    /// 在迭代器中查找满足谓词（判断函数）的元素。
    ///
    /// `find()` 接收一个返回 `true` 或 `false` 的闭包。它会把
    /// 这个闭包应用到迭代器的每个元素上；只要有任何一个元素返回
    /// `true`，`find()` 就返回 [`Some(element)`]。如果它们全都返回
    /// `false`，它就返回 [`None`]。
    ///
    /// `find()` 是短路的（一确定结果就提前停下）；换句话说，一旦闭包返回
    /// `true`，它就会停止处理。
    ///
    /// 因为 `find()` 接收的是一个引用，而很多迭代器遍历的就是
    /// 引用，所以可能会出现让人困惑的情况：闭包的
    /// 参数变成了双重引用。在下面的例子中可以看到这个效果，
    /// 那里出现的是 `&&x`。
    ///
    /// 如果你需要的是元素的下标（位置编号），请参阅 [`position()`]。
    ///
    /// [`Some(element)`]: Some
    /// [`position()`]: Iterator::position
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// assert_eq!(a.into_iter().find(|&x| x == 2), Some(2));
    /// assert_eq!(a.into_iter().find(|&x| x == 5), None);
    /// ```
    ///
    /// 遍历引用：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// // `iter()` yields references i.e. `&i32` and `find()` takes a
    /// // reference to each element.
    /// assert_eq!(a.iter().find(|&&x| x == 2), Some(&2));
    /// assert_eq!(a.iter().find(|&&x| x == 5), None);
    /// ```
    ///
    /// 遇到第一个 `true` 就停止：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let mut iter = a.into_iter();
    ///
    /// assert_eq!(iter.find(|&x| x == 2), Some(2));
    ///
    /// // we can still use `iter`, as there are more elements.
    /// assert_eq!(iter.next(), Some(3));
    /// ```
    ///
    /// 注意，`iter.find(f)` 等同于 `iter.filter(f).next()`。
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_non_const_trait_method]
    fn find<P>(&mut self, predicate: P) -> Option<Self::Item>
    where
        Self: Sized,
        P: FnMut(&Self::Item) -> bool,
    {
        #[inline]
        fn check<T>(mut predicate: impl FnMut(&T) -> bool) -> impl FnMut((), T) -> ControlFlow<T> {
            move |(), x| {
                if predicate(&x) { ControlFlow::Break(x) } else { ControlFlow::Continue(()) }
            }
        }

        self.try_fold((), check(predicate)).break_value()
    }

    /// 把函数应用到迭代器的各个元素上，并返回
    /// 第一个不是 None 的结果。
    ///
    /// `iter.find_map(f)` 等同于 `iter.filter_map(f).next()`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = ["lol", "NaN", "2", "5"];
    ///
    /// let first_number = a.iter().find_map(|s| s.parse().ok());
    ///
    /// assert_eq!(first_number, Some(2));
    /// ```
    #[inline]
    #[stable(feature = "iterator_find_map", since = "1.30.0")]
    #[rustc_non_const_trait_method]
    fn find_map<B, F>(&mut self, f: F) -> Option<B>
    where
        Self: Sized,
        F: FnMut(Self::Item) -> Option<B>,
    {
        #[inline]
        fn check<T, B>(mut f: impl FnMut(T) -> Option<B>) -> impl FnMut((), T) -> ControlFlow<B> {
            move |(), x| match f(x) {
                Some(x) => ControlFlow::Break(x),
                None => ControlFlow::Continue(()),
            }
        }

        self.try_fold((), check(f)).break_value()
    }

    /// 把函数应用到迭代器的各个元素上，并返回
    /// 第一个为 true 的结果，或者第一个错误。
    ///
    /// 这个方法的返回类型取决于闭包的返回类型。
    /// 如果你从闭包返回 `Result<bool, E>`，你会得到一个 `Result<Option<Self::Item>, E>`。
    /// 如果你从闭包返回 `Option<bool>`，你会得到一个 `Option<Option<Self::Item>>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(try_find)]
    ///
    /// let a = ["1", "2", "lol", "NaN", "5"];
    ///
    /// let is_my_num = |s: &str, search: i32| -> Result<bool, std::num::ParseIntError> {
    ///     Ok(s.parse::<i32>()? == search)
    /// };
    ///
    /// let result = a.into_iter().try_find(|&s| is_my_num(s, 2));
    /// assert_eq!(result, Ok(Some("2")));
    ///
    /// let result = a.into_iter().try_find(|&s| is_my_num(s, 5));
    /// assert!(result.is_err());
    /// ```
    ///
    /// 它也支持其他实现了 [`Try`] 的类型，而不只是 [`Result`]。
    ///
    /// ```
    /// #![feature(try_find)]
    ///
    /// use std::num::NonZero;
    ///
    /// let a = [3, 5, 7, 4, 9, 0, 11u32];
    /// let result = a.into_iter().try_find(|&x| NonZero::new(x).map(|y| y.is_power_of_two()));
    /// assert_eq!(result, Some(Some(4)));
    /// let result = a.into_iter().take(3).try_find(|&x| NonZero::new(x).map(|y| y.is_power_of_two()));
    /// assert_eq!(result, Some(None));
    /// let result = a.into_iter().rev().try_find(|&x| NonZero::new(x).map(|y| y.is_power_of_two()));
    /// assert_eq!(result, None);
    /// ```
    #[inline]
    #[unstable(feature = "try_find", issue = "63178")]
    #[rustc_non_const_trait_method]
    fn try_find<R>(
        &mut self,
        f: impl FnMut(&Self::Item) -> R,
    ) -> ChangeOutputType<R, Option<Self::Item>>
    where
        Self: Sized,
        R: Try<Output = bool, Residual: Residual<Option<Self::Item>>>,
    {
        #[inline]
        fn check<I, V, R>(
            mut f: impl FnMut(&I) -> V,
        ) -> impl FnMut((), I) -> ControlFlow<R::TryType>
        where
            V: Try<Output = bool, Residual = R>,
            R: Residual<Option<I>>,
        {
            move |(), x| match f(&x).branch() {
                ControlFlow::Continue(false) => ControlFlow::Continue(()),
                ControlFlow::Continue(true) => ControlFlow::Break(Try::from_output(Some(x))),
                ControlFlow::Break(r) => ControlFlow::Break(FromResidual::from_residual(r)),
            }
        }

        match self.try_fold((), check(f)) {
            ControlFlow::Break(x) => x,
            ControlFlow::Continue(()) => Try::from_output(None),
        }
    }

    /// 在迭代器中查找一个元素，并返回它的下标。
    ///
    /// `position()` 接收一个返回 `true` 或 `false` 的闭包。它会把
    /// 这个闭包应用到迭代器的每个元素上；如果其中有元素
    /// 返回 `true`，`position()` 就返回 [`Some(index)`]。如果所有
    /// 元素都返回 `false`，它就返回 [`None`]。
    ///
    /// `position()` 是短路的（一确定结果就提前停下）；换句话说，它会
    /// 在一找到 `true` 时就停止处理。
    ///
    /// # <a id="overflow-behavior"></a>溢出时的行为
    ///
    /// 这个方法没有做防止溢出（数值超出能表示的最大值）的检查，所以如果不满足条件的元素
    /// 多于 [`usize::MAX`] 个，它要么给出错误的结果，要么 panic（程序报错并中止当前操作）。
    /// 如果启用了溢出检查，就一定会
    /// 引发 panic。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果迭代器里有超过 `usize::MAX` 个不满足条件的元素，
    /// 这个函数就可能引发 panic。
    ///
    /// [`Some(index)`]: Some
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// assert_eq!(a.into_iter().position(|x| x == 2), Some(1));
    ///
    /// assert_eq!(a.into_iter().position(|x| x == 5), None);
    /// ```
    ///
    /// 遇到第一个 `true` 就停止：
    ///
    /// ```
    /// let a = [1, 2, 3, 4];
    ///
    /// let mut iter = a.into_iter();
    ///
    /// assert_eq!(iter.position(|x| x >= 2), Some(1));
    ///
    /// // we can still use `iter`, as there are more elements.
    /// assert_eq!(iter.next(), Some(3));
    ///
    /// // The returned index depends on iterator state
    /// assert_eq!(iter.position(|x| x == 4), Some(0));
    ///
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_non_const_trait_method]
    fn position<P>(&mut self, predicate: P) -> Option<usize>
    where
        Self: Sized,
        P: FnMut(Self::Item) -> bool,
    {
        #[inline]
        fn check<'a, T>(
            mut predicate: impl FnMut(T) -> bool + 'a,
            acc: &'a mut usize,
        ) -> impl FnMut((), T) -> ControlFlow<usize, ()> + 'a {
            #[rustc_inherit_overflow_checks]
            move |_, x| {
                if predicate(x) {
                    ControlFlow::Break(*acc)
                } else {
                    *acc += 1;
                    ControlFlow::Continue(())
                }
            }
        }

        let mut acc = 0;
        self.try_fold((), check(predicate, &mut acc)).break_value()
    }

    /// 从右往左在迭代器中查找一个元素，并返回它的
    /// 下标。
    ///
    /// `rposition()` 接收一个返回 `true` 或 `false` 的闭包。它会把
    /// 这个闭包应用到迭代器的每个元素上，从末尾开始往前，
    /// 如果其中有元素返回 `true`，`rposition()` 就返回
    /// [`Some(index)`]。如果所有元素都返回 `false`，它就返回 [`None`]。
    ///
    /// `rposition()` 是短路的（一确定结果就提前停下）；换句话说，它会
    /// 在一找到 `true` 时就停止处理。
    ///
    /// [`Some(index)`]: Some
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// assert_eq!(a.into_iter().rposition(|x| x == 3), Some(2));
    ///
    /// assert_eq!(a.into_iter().rposition(|x| x == 5), None);
    /// ```
    ///
    /// 遇到第一个 `true` 就停止：
    ///
    /// ```
    /// let a = [-1, 2, 3, 4];
    ///
    /// let mut iter = a.into_iter();
    ///
    /// assert_eq!(iter.rposition(|x| x >= 2), Some(3));
    ///
    /// // we can still use `iter`, as there are more elements.
    /// assert_eq!(iter.next(), Some(-1));
    /// assert_eq!(iter.next_back(), Some(3));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_non_const_trait_method]
    fn rposition<P>(&mut self, predicate: P) -> Option<usize>
    where
        P: FnMut(Self::Item) -> bool,
        Self: Sized + ExactSizeIterator + DoubleEndedIterator,
    {
        // No need for an overflow check here, because `ExactSizeIterator`
        // implies that the number of elements fits into a `usize`.
        #[inline]
        fn check<T>(
            mut predicate: impl FnMut(T) -> bool,
        ) -> impl FnMut(usize, T) -> ControlFlow<usize, usize> {
            move |i, x| {
                let i = i - 1;
                if predicate(x) { ControlFlow::Break(i) } else { ControlFlow::Continue(i) }
            }
        }

        let n = self.len();
        self.try_rfold(n, check(predicate)).break_value()
    }

    /// 返回迭代器中的最大元素。
    ///
    /// 如果有多个元素并列最大，返回的是
    /// 最后一个。如果迭代器是空的，就返回 [`None`]。
    ///
    /// 注意，由于 NaN 无法参与比较，[`f32`]/[`f64`] 没有实现 [`Ord`]。
    /// 你可以用 [`Iterator::reduce`] 来绕过这个问题：
    /// ```
    /// assert_eq!(
    ///     [2.4, f32::NAN, 1.3]
    ///         .into_iter()
    ///         .reduce(f32::max)
    ///         .unwrap_or(0.),
    ///     2.4
    /// );
    /// ```
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3];
    /// let b: [u32; 0] = [];
    ///
    /// assert_eq!(a.into_iter().max(), Some(3));
    /// assert_eq!(b.into_iter().max(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    fn max(self) -> Option<Self::Item>
    where
        Self: Sized + [const] Destruct,
        Self::Item: [const] Ord + [const] Destruct,
    {
        self.reduce(Ord::max)
    }

    /// 返回迭代器中的最小元素。
    ///
    /// 如果有多个元素并列最小，返回的是第一个元素。
    /// 如果迭代器是空的，就返回 [`None`]。
    ///
    /// 注意，由于 NaN 无法参与比较，[`f32`]/[`f64`] 没有实现 [`Ord`]。
    /// 你可以用 [`Iterator::reduce`] 来绕过这个问题：
    /// ```
    /// assert_eq!(
    ///     [2.4, f32::NAN, 1.3]
    ///         .into_iter()
    ///         .reduce(f32::min)
    ///         .unwrap_or(0.),
    ///     1.3
    /// );
    /// ```
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3];
    /// let b: [u32; 0] = [];
    ///
    /// assert_eq!(a.into_iter().min(), Some(1));
    /// assert_eq!(b.into_iter().min(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    fn min(self) -> Option<Self::Item>
    where
        Self: Sized + [const] Destruct,
        Self::Item: [const] Ord + [const] Destruct,
    {
        self.reduce(Ord::min)
    }

    /// 返回这样一个元素：把它交给指定的函数时，
    /// 得到的值最大。
    ///
    /// 如果有多个元素并列最大，返回的是
    /// 最后一个。如果迭代器是空的，就返回 [`None`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [-3_i32, 0, 1, 5, -10];
    /// assert_eq!(a.into_iter().max_by_key(|x| x.abs()).unwrap(), -10);
    /// ```
    #[inline]
    #[stable(feature = "iter_cmp_by_key", since = "1.6.0")]
    #[rustc_non_const_trait_method]
    fn max_by_key<B: Ord, F>(self, f: F) -> Option<Self::Item>
    where
        Self: Sized,
        F: FnMut(&Self::Item) -> B,
    {
        // If we implemented this via `max_by` that would force it to use `B::cmp`.
        // By using `max` over `KeyAndValue`, it instead ends up calling `B::lt`
        // (via `KeyAndValue::max`), which is often overridden more efficiently.

        #[inline]
        fn key<T, B>(mut f: impl FnMut(&T) -> B) -> impl FnMut(T) -> KeyAndValue<B, T> {
            move |value| KeyAndValue { key: f(&value), value }
        }

        let KeyAndValue { value, .. } = self.map(key(f)).max()?;
        Some(value)
    }

    /// 按照指定的比较函数来比较，返回
    /// 最大的那个元素。
    ///
    /// 如果有多个元素并列最大，返回的是
    /// 最后一个。如果迭代器是空的，就返回 [`None`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [-3_i32, 0, 1, 5, -10];
    /// assert_eq!(a.into_iter().max_by(|x, y| x.cmp(y)).unwrap(), 5);
    /// ```
    #[inline]
    #[stable(feature = "iter_max_by", since = "1.15.0")]
    fn max_by<F>(self, compare: F) -> Option<Self::Item>
    where
        Self: Sized + [const] Destruct,
        Self::Item: [const] Destruct,
        F: [const] FnMut(&Self::Item, &Self::Item) -> Ordering + [const] Destruct,
    {
        #[inline]
        #[rustc_const_unstable(feature = "const_iter", issue = "92476")]
        const fn fold<T>(
            mut compare: impl [const] FnMut(&T, &T) -> Ordering + [const] Destruct,
        ) -> impl [const] FnMut(T, T) -> T + [const] Destruct
        where
            T: [const] Destruct,
        {
            const move |x, y| cmp::max_by(x, y, &mut compare)
        }

        self.reduce(fold(compare))
    }

    /// 返回这样一个元素：把它交给指定的函数时，
    /// 得到的值最小。
    ///
    /// 如果有多个元素并列最小，返回的是
    /// 第一个。如果迭代器是空的，就返回 [`None`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [-3_i32, 0, 1, 5, -10];
    /// assert_eq!(a.into_iter().min_by_key(|x| x.abs()).unwrap(), 0);
    /// ```
    #[inline]
    #[stable(feature = "iter_cmp_by_key", since = "1.6.0")]
    #[rustc_non_const_trait_method]
    fn min_by_key<B: Ord, F>(self, f: F) -> Option<Self::Item>
    where
        Self: Sized,
        F: FnMut(&Self::Item) -> B,
    {
        // If we implemented this via `min_by` that would force it to use `B::cmp`.
        // By using `min` over `KeyAndValue`, it instead ends up calling `B::lt`
        // (via `KeyAndValue::min`), which is often overridden more efficiently.

        #[inline]
        fn key<T, B>(mut f: impl FnMut(&T) -> B) -> impl FnMut(T) -> KeyAndValue<B, T> {
            move |value| KeyAndValue { key: f(&value), value }
        }

        let KeyAndValue { value, .. } = self.map(key(f)).min()?;
        Some(value)
    }

    /// 按照指定的比较函数来比较，返回
    /// 最小的那个元素。
    ///
    /// 如果有多个元素并列最小，返回的是
    /// 第一个。如果迭代器是空的，就返回 [`None`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [-3_i32, 0, 1, 5, -10];
    /// assert_eq!(a.into_iter().min_by(|x, y| x.cmp(y)).unwrap(), -10);
    /// ```
    #[inline]
    #[stable(feature = "iter_min_by", since = "1.15.0")]
    fn min_by<F>(self, compare: F) -> Option<Self::Item>
    where
        Self: Sized + [const] Destruct,
        F: [const] FnMut(&Self::Item, &Self::Item) -> Ordering + [const] Destruct,
        Self::Item: [const] Destruct,
    {
        #[inline]
        #[rustc_const_unstable(feature = "const_iter", issue = "92476")]
        const fn fold<T>(
            mut compare: impl [const] FnMut(&T, &T) -> Ordering + [const] Destruct,
        ) -> impl [const] FnMut(T, T) -> T + [const] Destruct
        where
            T: [const] Destruct,
        {
            const move |x, y| cmp::min_by(x, y, &mut compare)
        }

        self.reduce(fold(compare))
    }

    /// 把迭代器的方向反过来。
    ///
    /// 通常，迭代器是从左到右遍历的。用了 `rev()` 之后，
    /// 迭代器会改为从右到左遍历。
    ///
    /// 只有当迭代器有末尾时才可能做到这一点，所以 `rev()` 只
    /// 对 [`DoubleEndedIterator`]（两头都能取元素的迭代器）有效。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let mut iter = a.into_iter().rev();
    ///
    /// assert_eq!(iter.next(), Some(3));
    /// assert_eq!(iter.next(), Some(2));
    /// assert_eq!(iter.next(), Some(1));
    ///
    /// assert_eq!(iter.next(), None);
    /// ```
    #[inline]
    #[doc(alias = "reverse")]
    #[stable(feature = "rust1", since = "1.0.0")]
    fn rev(self) -> Rev<Self>
    where
        Self: Sized + DoubleEndedIterator,
    {
        Rev::new(self)
    }

    /// 把一个产出成对值的迭代器，转换成一对容器。
    ///
    /// `unzip()` 会消费（取走并逐个用完）整个产出成对值的迭代器，产生两个
    /// 集合：一个由每对值里左边的元素组成，另一个则由
    /// 右边的元素组成。
    ///
    /// 从某种意义上说，这个函数和 [`zip`] 正好相反。
    ///
    /// [`zip`]: Iterator::zip
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [(1, 2), (3, 4), (5, 6)];
    ///
    /// let (left, right): (Vec<_>, Vec<_>) = a.into_iter().unzip();
    ///
    /// assert_eq!(left, [1, 3, 5]);
    /// assert_eq!(right, [2, 4, 6]);
    ///
    /// // you can also unzip multiple nested tuples at once
    /// let a = [(1, (2, 3)), (4, (5, 6))];
    ///
    /// let (x, (y, z)): (Vec<_>, (Vec<_>, Vec<_>)) = a.into_iter().unzip();
    /// assert_eq!(x, [1, 4]);
    /// assert_eq!(y, [2, 5]);
    /// assert_eq!(z, [3, 6]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_non_const_trait_method]
    fn unzip<A, B, FromA, FromB>(self) -> (FromA, FromB)
    where
        FromA: Default + Extend<A>,
        FromB: Default + Extend<B>,
        Self: Sized + Iterator<Item = (A, B)>,
    {
        let mut unzipped: (FromA, FromB) = Default::default();
        unzipped.extend(self);
        unzipped
    }

    /// 创建一个迭代器（逐个给出元素的工具），它会把自己的所有元素都复制一份。
    ///
    /// 如果你有一个在 `&T` 上迭代的迭代器，但需要的
    /// 是在 `T` 上迭代的迭代器，这个方法就很有用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let v_copied: Vec<_> = a.iter().copied().collect();
    ///
    /// // copied is the same as .map(|&x| x)
    /// let v_map: Vec<_> = a.iter().map(|&x| x).collect();
    ///
    /// assert_eq!(v_copied, [1, 2, 3]);
    /// assert_eq!(v_map, [1, 2, 3]);
    /// ```
    #[stable(feature = "iter_copied", since = "1.36.0")]
    #[rustc_diagnostic_item = "iter_copied"]
    fn copied<'a, T>(self) -> Copied<Self>
    where
        T: Copy + 'a,
        Self: Sized + Iterator<Item = &'a T>,
    {
        Copied::new(self)
    }

    /// 创建一个迭代器，它会对自己的所有元素调用 [`clone`]。
    ///
    /// 如果你有一个在 `&T` 上迭代的迭代器，但需要的
    /// 是在 `T` 上迭代的迭代器，这个方法就很有用。
    ///
    /// 关于 `clone` 方法到底有没有真正被调用，*还是*被优化掉了（编译器认为多余就省去不做），
    /// 完全没有任何保证。所以代码不应该依赖
    /// 这两者中的任何一个。
    ///
    /// [`clone`]: Clone::clone
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let v_cloned: Vec<_> = a.iter().cloned().collect();
    ///
    /// // cloned is the same as .map(|&x| x), for integers
    /// let v_map: Vec<_> = a.iter().map(|&x| x).collect();
    ///
    /// assert_eq!(v_cloned, [1, 2, 3]);
    /// assert_eq!(v_map, [1, 2, 3]);
    /// ```
    ///
    /// 为了获得最好的性能，尽量晚一点再克隆：
    ///
    /// ```
    /// let a = [vec![0_u8, 1, 2], vec![3, 4], vec![23]];
    /// // don't do this:
    /// let slower: Vec<_> = a.iter().cloned().filter(|s| s.len() == 1).collect();
    /// assert_eq!(&[vec![23]], &slower[..]);
    /// // instead call `cloned` late
    /// let faster: Vec<_> = a.iter().filter(|s| s.len() == 1).cloned().collect();
    /// assert_eq!(&[vec![23]], &faster[..]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "iter_cloned"]
    fn cloned<'a, T>(self) -> Cloned<Self>
    where
        T: Clone + 'a,
        Self: Sized + Iterator<Item = &'a T>,
    {
        Cloned::new(self)
    }

    /// 把一个迭代器无限重复下去。
    ///
    /// 这个迭代器不会在遇到 [`None`] 时停下，而是会从头
    /// 开始再来一遍。迭代完一遍后，它又会回到
    /// 开头。再来一遍，再来一遍，永远如此。注意，如果原来的
    /// 迭代器是空的，那么得到的迭代器也是空的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3];
    ///
    /// let mut iter = a.into_iter().cycle();
    ///
    /// loop {
    ///     assert_eq!(iter.next(), Some(1));
    ///     assert_eq!(iter.next(), Some(2));
    ///     assert_eq!(iter.next(), Some(3));
    /// #   break;
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    #[rustc_diagnostic_item = "iter_cycle"]
    fn cycle(self) -> Cycle<Self>
    where
        Self: Sized + [const] Clone,
    {
        Cycle::new(self)
    }

    /// 返回一个迭代器，它每次给出这个迭代器里的 `N` 个元素。
    ///
    /// 这些块互不重叠。如果迭代器的长度不能被 `N` 整除，
    /// 那么最后最多 `N-1` 个元素会被省略，不过可以用迭代器的
    /// [`.into_remainder()`][ArrayChunks::into_remainder] 函数
    /// 把它们取回来。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `N` 是零，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(iter_array_chunks)]
    ///
    /// let mut iter = "lorem".chars().array_chunks();
    /// assert_eq!(iter.next(), Some(['l', 'o']));
    /// assert_eq!(iter.next(), Some(['r', 'e']));
    /// assert_eq!(iter.next(), None);
    /// assert_eq!(iter.into_remainder().as_slice(), &['m']);
    /// ```
    ///
    /// ```
    /// #![feature(iter_array_chunks)]
    ///
    /// let data = [1, 1, 2, -2, 6, 0, 3, 1];
    /// //          ^-----^  ^------^
    /// for [x, y, z] in data.iter().array_chunks() {
    ///     assert_eq!(x + y + z, 4);
    /// }
    /// ```
    #[track_caller]
    #[unstable(feature = "iter_array_chunks", issue = "100450")]
    #[rustc_diagnostic_item = "iter_array_chunks"]
    fn array_chunks<#[lint::panics_when_zero] const N: usize>(self) -> ArrayChunks<Self, N>
    where
        Self: Sized,
    {
        ArrayChunks::new(self)
    }

    /// 把迭代器里的元素全部加起来。
    ///
    /// 它会取出每一个元素，把它们相加，然后返回结果。
    ///
    /// 空的迭代器会返回这种类型的*加法单位元*（也就是“零”），
    /// 对整数来说是 `0`，对浮点数来说是 `-0.0`。
    ///
    /// `sum()` 可以用来对任何实现了 [`Sum`][`core::iter::Sum`] 的类型求和，
    /// 包括 [`Option`][`Option::sum`] 和 [`Result`][`Result::sum`]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 调用 `sum()` 时，如果返回的是某种基本整数类型，那么在计算溢出
    /// （结果超出这种类型能装下的范围）、而且开启了溢出检查的情况下，这个
    /// 方法就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = [1, 2, 3];
    /// let sum: i32 = a.iter().sum();
    ///
    /// assert_eq!(sum, 6);
    ///
    /// let b: Vec<f32> = vec![];
    /// let sum: f32 = b.iter().sum();
    /// assert_eq!(sum, -0.0_f32);
    /// ```
    #[stable(feature = "iter_arith", since = "1.11.0")]
    #[rustc_diagnostic_item = "iter_sum"]
    fn sum<S>(self) -> S
    where
        Self: Sized,
        S: [const] Sum<Self::Item>,
    {
        Sum::sum(self)
    }

    /// 遍历整个迭代器，把所有元素相乘。
    ///
    /// 空的迭代器会返回这种类型里等于 1 的那个值。
    ///
    /// `product()` 可以用来对任何实现了 [`Product`][`core::iter::Product`] 的类型求乘积，
    /// 包括 [`Option`][`Option::product`] 和 [`Result`][`Result::product`]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 调用 `product()` 时，如果返回的是某种基本整数类型，那么在计算溢出
    /// （结果超出这种类型能装下的范围）、而且开启了溢出检查的情况下，这个
    /// 方法就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// fn factorial(n: u32) -> u32 {
    ///     (1..=n).product()
    /// }
    /// assert_eq!(factorial(0), 1);
    /// assert_eq!(factorial(1), 1);
    /// assert_eq!(factorial(5), 120);
    /// ```
    #[stable(feature = "iter_arith", since = "1.11.0")]
    #[rustc_diagnostic_item = "iter_product"]
    fn product<P>(self) -> P
    where
        Self: Sized,
        P: [const] Product<Self::Item>,
    {
        Product::product(self)
    }

    /// [按字典序](Ord#lexicographical-comparison)（像查字典那样逐个比较先后）比较这个 [`Iterator`] 的元素和另一个迭代器
    /// 的元素。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// assert_eq!([1].iter().cmp([1].iter()), Ordering::Equal);
    /// assert_eq!([1].iter().cmp([1, 2].iter()), Ordering::Less);
    /// assert_eq!([1, 2].iter().cmp([1].iter()), Ordering::Greater);
    /// ```
    #[stable(feature = "iter_order", since = "1.5.0")]
    #[rustc_non_const_trait_method]
    fn cmp<I>(self, other: I) -> Ordering
    where
        I: IntoIterator<Item = Self::Item>,
        Self::Item: Ord,
        Self: Sized,
    {
        self.cmp_by(other, |x, y| x.cmp(&y))
    }

    /// [按字典序](Ord#lexicographical-comparison)（像查字典那样逐个比较先后）比较这个 [`Iterator`] 的元素和另一个迭代器
    /// 的元素，比较时使用指定的比较函数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(iter_order_by)]
    ///
    /// use std::cmp::Ordering;
    ///
    /// let xs = [1, 2, 3, 4];
    /// let ys = [1, 4, 9, 16];
    ///
    /// assert_eq!(xs.into_iter().cmp_by(ys, |x, y| x.cmp(&y)), Ordering::Less);
    /// assert_eq!(xs.into_iter().cmp_by(ys, |x, y| (x * x).cmp(&y)), Ordering::Equal);
    /// assert_eq!(xs.into_iter().cmp_by(ys, |x, y| (2 * x).cmp(&y)), Ordering::Greater);
    /// ```
    #[unstable(feature = "iter_order_by", issue = "64295")]
    #[rustc_non_const_trait_method]
    fn cmp_by<I, F>(self, other: I, cmp: F) -> Ordering
    where
        Self: Sized,
        I: IntoIterator,
        F: FnMut(Self::Item, I::Item) -> Ordering,
    {
        #[inline]
        fn compare<X, Y, F>(mut cmp: F) -> impl FnMut(X, Y) -> ControlFlow<Ordering>
        where
            F: FnMut(X, Y) -> Ordering,
        {
            move |x, y| match cmp(x, y) {
                Ordering::Equal => ControlFlow::Continue(()),
                non_eq => ControlFlow::Break(non_eq),
            }
        }

        match iter_compare(self, other.into_iter(), compare(cmp)) {
            ControlFlow::Continue(ord) => ord,
            ControlFlow::Break(ord) => ord,
        }
    }

    /// [按字典序](Ord#lexicographical-comparison)（像查字典那样逐个比较先后）比较实现了 [`PartialOrd`] 的元素，也就是把
    /// 这个 [`Iterator`] 的元素和另一个迭代器的元素作比较。这种比较的工作方式类似短路求值（做到能得出结果就停）：
    /// 不比较剩下的元素，直接返回结果。
    /// 只要能确定大小顺序，求值就会停止，并返回结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// assert_eq!([1.].iter().partial_cmp([1.].iter()), Some(Ordering::Equal));
    /// assert_eq!([1.].iter().partial_cmp([1., 2.].iter()), Some(Ordering::Less));
    /// assert_eq!([1., 2.].iter().partial_cmp([1.].iter()), Some(Ordering::Greater));
    /// ```
    ///
    /// 对于浮点数来说，NaN（表示“不是数”的特殊值）没有全序（任意两个值都能排出先后的顺序），所以比较时
    /// 会得到 `None`：
    ///
    /// ```
    /// assert_eq!([f64::NAN].iter().partial_cmp([1.].iter()), None);
    /// ```
    ///
    /// 结果取决于求值的顺序。
    ///
    /// ```
    /// use std::cmp::Ordering;
    ///
    /// assert_eq!([1.0, f64::NAN].iter().partial_cmp([2.0, f64::NAN].iter()), Some(Ordering::Less));
    /// assert_eq!([2.0, f64::NAN].iter().partial_cmp([1.0, f64::NAN].iter()), Some(Ordering::Greater));
    /// assert_eq!([f64::NAN, 1.0].iter().partial_cmp([f64::NAN, 2.0].iter()), None);
    /// ```
    ///
    #[stable(feature = "iter_order", since = "1.5.0")]
    #[rustc_non_const_trait_method]
    fn partial_cmp<I>(self, other: I) -> Option<Ordering>
    where
        I: IntoIterator,
        Self::Item: PartialOrd<I::Item>,
        Self: Sized,
    {
        self.partial_cmp_by(other, |x, y| x.partial_cmp(&y))
    }

    /// [按字典序](Ord#lexicographical-comparison)（像查字典那样逐个比较先后）比较这个 [`Iterator`] 的元素和另一个迭代器
    /// 的元素，比较时使用指定的比较函数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(iter_order_by)]
    ///
    /// use std::cmp::Ordering;
    ///
    /// let xs = [1.0, 2.0, 3.0, 4.0];
    /// let ys = [1.0, 4.0, 9.0, 16.0];
    ///
    /// assert_eq!(
    ///     xs.iter().partial_cmp_by(ys, |x, y| x.partial_cmp(&y)),
    ///     Some(Ordering::Less)
    /// );
    /// assert_eq!(
    ///     xs.iter().partial_cmp_by(ys, |x, y| (x * x).partial_cmp(&y)),
    ///     Some(Ordering::Equal)
    /// );
    /// assert_eq!(
    ///     xs.iter().partial_cmp_by(ys, |x, y| (2.0 * x).partial_cmp(&y)),
    ///     Some(Ordering::Greater)
    /// );
    /// ```
    #[unstable(feature = "iter_order_by", issue = "64295")]
    #[rustc_non_const_trait_method]
    fn partial_cmp_by<I, F>(self, other: I, partial_cmp: F) -> Option<Ordering>
    where
        Self: Sized,
        I: IntoIterator,
        F: FnMut(Self::Item, I::Item) -> Option<Ordering>,
    {
        #[inline]
        fn compare<X, Y, F>(mut partial_cmp: F) -> impl FnMut(X, Y) -> ControlFlow<Option<Ordering>>
        where
            F: FnMut(X, Y) -> Option<Ordering>,
        {
            move |x, y| match partial_cmp(x, y) {
                Some(Ordering::Equal) => ControlFlow::Continue(()),
                non_eq => ControlFlow::Break(non_eq),
            }
        }

        match iter_compare(self, other.into_iter(), compare(partial_cmp)) {
            ControlFlow::Continue(ord) => Some(ord),
            ControlFlow::Break(ord) => ord,
        }
    }

    /// 判断这个 [`Iterator`] 的元素是否和另一个迭代器的元素
    /// 相等。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!([1].iter().eq([1].iter()), true);
    /// assert_eq!([1].iter().eq([1, 2].iter()), false);
    /// ```
    #[stable(feature = "iter_order", since = "1.5.0")]
    #[rustc_non_const_trait_method]
    fn eq<I>(self, other: I) -> bool
    where
        I: IntoIterator,
        Self::Item: PartialEq<I::Item>,
        Self: Sized,
    {
        self.eq_by(other, |x, y| x == y)
    }

    /// 判断这个 [`Iterator`] 的元素是否和另一个迭代器的元素相等，
    /// 这里用指定的相等判断函数来比较。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(iter_order_by)]
    ///
    /// let xs = [1, 2, 3, 4];
    /// let ys = [1, 4, 9, 16];
    ///
    /// assert!(xs.iter().eq_by(ys, |x, y| x * x == y));
    /// ```
    #[unstable(feature = "iter_order_by", issue = "64295")]
    #[rustc_non_const_trait_method]
    fn eq_by<I, F>(self, other: I, eq: F) -> bool
    where
        Self: Sized,
        I: IntoIterator,
        F: FnMut(Self::Item, I::Item) -> bool,
    {
        #[inline]
        fn compare<X, Y, F>(mut eq: F) -> impl FnMut(X, Y) -> ControlFlow<()>
        where
            F: FnMut(X, Y) -> bool,
        {
            move |x, y| {
                if eq(x, y) { ControlFlow::Continue(()) } else { ControlFlow::Break(()) }
            }
        }

        SpecIterEq::spec_iter_eq(self, other.into_iter(), compare(eq))
    }

    /// 判断这个 [`Iterator`] 的元素是否和另一个迭代器的元素
    /// 不相等。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!([1].iter().ne([1].iter()), false);
    /// assert_eq!([1].iter().ne([1, 2].iter()), true);
    /// ```
    #[stable(feature = "iter_order", since = "1.5.0")]
    #[rustc_non_const_trait_method]
    fn ne<I>(self, other: I) -> bool
    where
        I: IntoIterator,
        Self::Item: PartialEq<I::Item>,
        Self: Sized,
    {
        !self.eq(other)
    }

    /// 判断这个 [`Iterator`] 的元素是否[按字典序](Ord#lexicographical-comparison)（像查字典那样逐个比较先后）
    /// 小于另一个迭代器的元素。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!([1].iter().lt([1].iter()), false);
    /// assert_eq!([1].iter().lt([1, 2].iter()), true);
    /// assert_eq!([1, 2].iter().lt([1].iter()), false);
    /// assert_eq!([1, 2].iter().lt([1, 2].iter()), false);
    /// ```
    #[stable(feature = "iter_order", since = "1.5.0")]
    #[rustc_non_const_trait_method]
    fn lt<I>(self, other: I) -> bool
    where
        I: IntoIterator,
        Self::Item: PartialOrd<I::Item>,
        Self: Sized,
    {
        self.partial_cmp(other) == Some(Ordering::Less)
    }

    /// 判断这个 [`Iterator`] 的元素是否[按字典序](Ord#lexicographical-comparison)
    /// 小于或等于另一个迭代器的元素。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!([1].iter().le([1].iter()), true);
    /// assert_eq!([1].iter().le([1, 2].iter()), true);
    /// assert_eq!([1, 2].iter().le([1].iter()), false);
    /// assert_eq!([1, 2].iter().le([1, 2].iter()), true);
    /// ```
    #[stable(feature = "iter_order", since = "1.5.0")]
    #[rustc_non_const_trait_method]
    fn le<I>(self, other: I) -> bool
    where
        I: IntoIterator,
        Self::Item: PartialOrd<I::Item>,
        Self: Sized,
    {
        matches!(self.partial_cmp(other), Some(Ordering::Less | Ordering::Equal))
    }

    /// 判断这个 [`Iterator`] 的元素是否[按字典序](Ord#lexicographical-comparison)
    /// 大于另一个迭代器的元素。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!([1].iter().gt([1].iter()), false);
    /// assert_eq!([1].iter().gt([1, 2].iter()), false);
    /// assert_eq!([1, 2].iter().gt([1].iter()), true);
    /// assert_eq!([1, 2].iter().gt([1, 2].iter()), false);
    /// ```
    #[stable(feature = "iter_order", since = "1.5.0")]
    #[rustc_non_const_trait_method]
    fn gt<I>(self, other: I) -> bool
    where
        I: IntoIterator,
        Self::Item: PartialOrd<I::Item>,
        Self: Sized,
    {
        self.partial_cmp(other) == Some(Ordering::Greater)
    }

    /// 判断这个 [`Iterator`] 的元素是否[按字典序](Ord#lexicographical-comparison)
    /// 大于或等于另一个迭代器的元素。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!([1].iter().ge([1].iter()), true);
    /// assert_eq!([1].iter().ge([1, 2].iter()), false);
    /// assert_eq!([1, 2].iter().ge([1].iter()), true);
    /// assert_eq!([1, 2].iter().ge([1, 2].iter()), true);
    /// ```
    #[stable(feature = "iter_order", since = "1.5.0")]
    #[rustc_non_const_trait_method]
    fn ge<I>(self, other: I) -> bool
    where
        I: IntoIterator,
        Self::Item: PartialOrd<I::Item>,
        Self: Sized,
    {
        matches!(self.partial_cmp(other), Some(Ordering::Greater | Ordering::Equal))
    }

    /// 检查这个迭代器的元素是不是已经排好了序。
    ///
    /// 也就是说，对每个元素 `a` 和它后面的元素 `b` 来说，都必须满足 `a <= b`。如果这个
    /// 迭代器恰好给出零个或一个元素，就返回 `true`。
    ///
    /// 注意，如果 `Self::Item` 只实现了 `PartialOrd` 而没有实现 `Ord`，那么上面的定义就意味着：
    /// 只要任意两个相邻的元素是没法相互比较的，这个函数就会返回 `false`，也就是说这两个元素
    /// 比较不出大小关系。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert!([1, 2, 2, 9].iter().is_sorted());
    /// assert!(![1, 3, 2, 4].iter().is_sorted());
    /// assert!([0].iter().is_sorted());
    /// assert!(std::iter::empty::<i32>().is_sorted());
    /// assert!(![0.0, 1.0, f32::NAN].iter().is_sorted());
    /// ```
    #[inline]
    #[stable(feature = "is_sorted", since = "1.82.0")]
    fn is_sorted(self) -> bool
    where
        Self: Sized + [const] Destruct,
        Self::Item: [const] PartialOrd + [const] Destruct,
    {
        self.is_sorted_by(const |a, b| a <= b)
    }

    /// 用给定的比较函数（comparator，用来比较大小关系的函数）检查这个迭代器的元素是不是已经排好了序。
    ///
    /// 这个函数不使用 `PartialOrd::partial_cmp`，而是使用给定的 `compare`
    /// 函数来判断两个元素是否应该算作已经排好了序。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert!([1, 2, 2, 9].iter().is_sorted_by(|a, b| a <= b));
    /// assert!(![1, 2, 2, 9].iter().is_sorted_by(|a, b| a < b));
    ///
    /// assert!([0].iter().is_sorted_by(|a, b| true));
    /// assert!([0].iter().is_sorted_by(|a, b| false));
    ///
    /// assert!(std::iter::empty::<i32>().is_sorted_by(|a, b| false));
    /// assert!(std::iter::empty::<i32>().is_sorted_by(|a, b| true));
    /// ```
    #[stable(feature = "is_sorted", since = "1.82.0")]
    fn is_sorted_by<F>(mut self, compare: F) -> bool
    where
        Self: Sized + [const] Destruct,
        Self::Item: [const] Destruct,
        F: [const] FnMut(&Self::Item, &Self::Item) -> bool + [const] Destruct,
    {
        #[inline]
        #[rustc_const_unstable(feature = "const_iter", issue = "92476")]
        const fn check<'a, T>(
            last: &'a mut T,
            mut compare: impl [const] FnMut(&T, &T) -> bool + 'a + [const] Destruct,
        ) -> impl [const] FnMut(T) -> bool + 'a + [const] Destruct
        where
            T: [const] Destruct,
        {
            const move |curr| {
                if !compare(last, &curr) {
                    return false;
                }
                *last = curr;
                true
            }
        }

        let mut last = match self.next() {
            Some(e) => e,
            None => return true,
        };

        self.all(check(&mut last, compare))
    }

    /// 用给定的键提取函数（从每个元素里取出用来比较大小的值）检查这个迭代器的元素是不是已经
    /// 排好了序。
    ///
    /// 这个函数不直接比较迭代器的各个元素，而是比较各个元素的键，
    /// 键由 `f` 决定。除此之外，它和 [`is_sorted`] 等价；要想了解
    /// 更多信息，请看它的文档。
    ///
    /// [`is_sorted`]: Iterator::is_sorted
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert!(["c", "bb", "aaa"].iter().is_sorted_by_key(|s| s.len()));
    /// assert!(![-2i32, -1, 0, 3].iter().is_sorted_by_key(|n| n.abs()));
    /// ```
    #[inline]
    #[stable(feature = "is_sorted", since = "1.82.0")]
    #[rustc_non_const_trait_method]
    fn is_sorted_by_key<F, K>(self, f: F) -> bool
    where
        Self: Sized,
        F: FnMut(Self::Item) -> K,
        K: PartialOrd,
    {
        self.map(f).is_sorted()
    }

    /// 请看 [TrustedRandomAccess][super::super::TrustedRandomAccess]
    // The unusual name is to avoid name collisions in method resolution
    // see #76479.
    #[inline]
    #[doc(hidden)]
    #[unstable(feature = "trusted_random_access", issue = "none")]
    unsafe fn __iterator_get_unchecked(&mut self, _idx: usize) -> Self::Item
    where
        Self: TrustedRandomAccessNoCoerce,
    {
        // Always specialized
        unreachable!();
    }
}

trait SpecIterEq<B: Iterator>: Iterator {
    fn spec_iter_eq<F>(self, b: B, f: F) -> bool
    where
        F: FnMut(Self::Item, <B as Iterator>::Item) -> ControlFlow<()>;
}

impl<A: Iterator, B: Iterator> SpecIterEq<B> for A {
    #[inline]
    default fn spec_iter_eq<F>(self, b: B, f: F) -> bool
    where
        F: FnMut(Self::Item, <B as Iterator>::Item) -> ControlFlow<()>,
    {
        iter_eq(self, b, f)
    }
}

impl<A: Iterator + TrustedLen, B: Iterator + TrustedLen> SpecIterEq<B> for A {
    #[inline]
    fn spec_iter_eq<F>(self, b: B, f: F) -> bool
    where
        F: FnMut(Self::Item, <B as Iterator>::Item) -> ControlFlow<()>,
    {
        // we *can't* short-circuit if:
        match (self.size_hint(), b.size_hint()) {
            // ... both iterators have the same length
            ((_, Some(a)), (_, Some(b))) if a == b => {}
            // ... or both of them are longer than `usize::MAX` (i.e. have an unknown length).
            ((_, None), (_, None)) => {}
            // otherwise, we can ascertain that they are unequal without actually comparing items
            _ => return false,
        }

        iter_eq(self, b, f)
    }
}

/// 用给定的函数逐个元素地比较两个迭代器。
///
/// 如果函数返回 `ControlFlow::Continue(())`（意思是“继续”），比较就会转到两个迭代器的下一对
/// 元素上。如果返回 `ControlFlow::Break(x)`（意思是“中断”），迭代就会立刻停下（短路），并
/// 返回 `ControlFlow::Break(x)`。如果其中一个迭代器的元素先用完了，
/// 就返回 `ControlFlow::Continue(ord)`，其中 `ord` 是比较两个迭代器的长度所得出的
/// 结果。
///
/// 把 ['cmp_by'](Iterator::cmp_by)、
/// ['partial_cmp_by'](Iterator::partial_cmp_by) 和 ['eq_by'](Iterator::eq_by) 共用的逻辑单独提取出来。
#[inline]
fn iter_compare<A, B, F, T>(mut a: A, mut b: B, f: F) -> ControlFlow<T, Ordering>
where
    A: Iterator,
    B: Iterator,
    F: FnMut(A::Item, B::Item) -> ControlFlow<T>,
{
    #[inline]
    fn compare<'a, B, X, T>(
        b: &'a mut B,
        mut f: impl FnMut(X, B::Item) -> ControlFlow<T> + 'a,
    ) -> impl FnMut(X) -> ControlFlow<ControlFlow<T, Ordering>> + 'a
    where
        B: Iterator,
    {
        move |x| match b.next() {
            None => ControlFlow::Break(ControlFlow::Continue(Ordering::Greater)),
            Some(y) => f(x, y).map_break(ControlFlow::Break),
        }
    }

    match a.try_for_each(compare(&mut b, f)) {
        ControlFlow::Continue(()) => ControlFlow::Continue(match b.next() {
            None => Ordering::Equal,
            Some(_) => Ordering::Less,
        }),
        ControlFlow::Break(x) => x,
    }
}

#[inline]
fn iter_eq<A, B, F>(a: A, b: B, f: F) -> bool
where
    A: Iterator,
    B: Iterator,
    F: FnMut(A::Item, B::Item) -> ControlFlow<()>,
{
    iter_compare(a, b, f).continue_value().is_some_and(|ord| ord == Ordering::Equal)
}

/// 为指向迭代器的可变引用（通过它可以修改迭代器的引用）实现 `Iterator`，比如 [`Iterator::by_ref`] 产生的那些可变引用。
///
/// 这个实现会把所有方法调用都原样转交给原来的迭代器。
#[stable(feature = "rust1", since = "1.0.0")]
impl<I: Iterator + ?Sized> Iterator for &mut I {
    type Item = I::Item;
    #[inline]
    fn next(&mut self) -> Option<I::Item> {
        (**self).next()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (**self).size_hint()
    }
    fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
        (**self).advance_by(n)
    }
    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        (**self).nth(n)
    }
    fn fold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        self.spec_fold(init, f)
    }
    fn try_fold<B, F, R>(&mut self, init: B, f: F) -> R
    where
        F: FnMut(B, Self::Item) -> R,
        R: Try<Output = B>,
    {
        self.spec_try_fold(init, f)
    }
}

/// 辅助 trait（规定类型需提供哪些能力的约定），用来为 `&mut I where I: Sized` 给出 `fold` 和 `try_fold` 的特化（专门版本的）实现
trait IteratorRefSpec: Iterator {
    fn spec_fold<B, F>(self, init: B, f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B;

    fn spec_try_fold<B, F, R>(&mut self, init: B, f: F) -> R
    where
        F: FnMut(B, Self::Item) -> R,
        R: Try<Output = B>;
}

impl<I: Iterator + ?Sized> IteratorRefSpec for &mut I {
    default fn spec_fold<B, F>(self, init: B, mut f: F) -> B
    where
        F: FnMut(B, Self::Item) -> B,
    {
        let mut accum = init;
        while let Some(x) = self.next() {
            accum = f(accum, x);
        }
        accum
    }

    default fn spec_try_fold<B, F, R>(&mut self, init: B, mut f: F) -> R
    where
        F: FnMut(B, Self::Item) -> R,
        R: Try<Output = B>,
    {
        let mut accum = init;
        while let Some(x) = self.next() {
            accum = f(accum, x)?;
        }
        try { accum }
    }
}

impl<I: Iterator> IteratorRefSpec for &mut I {
    impl_fold_via_try_fold! { spec_fold -> spec_try_fold }

    fn spec_try_fold<B, F, R>(&mut self, init: B, f: F) -> R
    where
        F: FnMut(B, Self::Item) -> R,
        R: Try<Output = B>,
    {
        (**self).try_fold(init, f)
    }
}
