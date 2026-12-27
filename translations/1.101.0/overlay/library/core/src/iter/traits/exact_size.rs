/// 一种知道自己确切长度的迭代器（逐个提供元素的工具）。
///
/// 许多 [`Iterator`] 并不知道自己会迭代多少次，但有些是知道的。
/// 如果一个迭代器知道自己能迭代多少次，那么让人能拿到
/// 这个信息会很有用。例如，如果你想
/// 从后往前迭代，那么先知道末尾在哪里会是一个好的开始。
///
/// 在实现 `ExactSizeIterator` 时，你还必须实现
/// [`Iterator`]。在实现它的时候，[`Iterator::size_hint`] 的实现
/// *必须*返回迭代器的确切长度。
///
/// [`len`] 方法有一个默认实现，所以通常你不应该
/// 自己去实现它。不过，你也许能提供比默认实现
/// 性能更好的实现，所以在这种情况下重写（换成自己的版本）它是合理的。
///
/// 注意，这个 trait 是一个安全的 trait（不用 unsafe 就能实现的 trait），因此它*不*、也*不能*
/// 保证返回的长度是正确的。这意味着 `unsafe`
/// 代码**绝不能**依赖 [`Iterator::size_hint`] 的正确性。那个
/// 尚未稳定且不安全的 [`TrustedLen`](super::marker::TrustedLen) trait 给出了
/// 这一额外的保证。
///
/// [`len`]: ExactSizeIterator::len
///
/// # <a id="when-shouldnt-an-adapter-be-exactsizeiterator"></a>适配器（套在别的迭代器外面、改变其行为的迭代器）什么时候*不应该*是 `ExactSizeIterator`？
///
/// 如果一个适配器会让迭代器变得更*长*，那么让这个
/// 适配器去实现 `ExactSizeIterator` 通常是不正确的。里面那个长度确切的
/// 迭代器可能已经有 `usize::MAX` 那么长了，这样一来，
/// 变得更长的适配后迭代器的长度就不再能用 `usize` 精确表示了。
///
/// 这就是为什么 [`Chain<A, B>`](crate::iter::Chain) 不是 `ExactSizeIterator`，
/// 即使 `A` 和 `B` 都是 `ExactSizeIterator`。
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// // a finite range knows exactly how many times it will iterate
/// let five = 0..5;
///
/// assert_eq!(5, five.len());
/// ```
///
/// 在[模块级文档][module-level docs]中，我们实现了一个 [`Iterator`]，叫 `Counter`。
/// 让我们也为它实现 `ExactSizeIterator`：
///
/// [module-level docs]: crate::iter
///
/// ```
/// # struct Counter {
/// #     count: usize,
/// # }
/// # impl Counter {
/// #     fn new() -> Counter {
/// #         Counter { count: 0 }
/// #     }
/// # }
/// # impl Iterator for Counter {
/// #     type Item = usize;
/// #     fn next(&mut self) -> Option<Self::Item> {
/// #         self.count += 1;
/// #         if self.count < 6 {
/// #             Some(self.count)
/// #         } else {
/// #             None
/// #         }
/// #     }
/// # }
/// impl ExactSizeIterator for Counter {
///     // We can easily calculate the remaining number of iterations.
///     fn len(&self) -> usize {
///         5 - self.count
///     }
/// }
///
/// // And now we can use it!
///
/// let mut counter = Counter::new();
///
/// assert_eq!(5, counter.len());
/// let _ = counter.next();
/// assert_eq!(4, counter.len());
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
pub trait ExactSizeIterator: Iterator {
    /// 返回迭代器剩余的精确长度。
    ///
    /// 这个实现保证：迭代器接下来恰好会再返回 `len()`
    /// 次 [`Some(T)`] 值，然后才返回 [`None`]。
    /// 这个方法有一个默认实现，所以通常你不应该
    /// 直接去实现它。不过，如果你能提供更高效的
    /// 实现，那你就可以这么做。有关例子，请看[trait 本身的文档][trait-level]，
    /// 那里有一个例子。
    ///
    /// 这个函数的安全保证和
    /// [`Iterator::size_hint`] 函数相同。
    ///
    /// [trait-level]: ExactSizeIterator
    /// [`Some(T)`]: Some
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// // a finite range knows exactly how many times it will iterate
    /// let mut range = 0..5;
    ///
    /// assert_eq!(5, range.len());
    /// let _ = range.next();
    /// assert_eq!(4, range.len());
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    fn len(&self) -> usize {
        let (lower, upper) = self.size_hint();
        // Note: This assertion is overly defensive, but it checks the invariant
        // guaranteed by the trait. If this trait were rust-internal,
        // we could use debug_assert!; assert_eq! will check all Rust user
        // implementations too.
        assert_eq!(upper, Some(lower));
        lower
    }

    /// 如果迭代器是空的，就返回 `true`。
    ///
    /// 这个方法有一个默认实现，它用到了
    /// [`ExactSizeIterator::len()`]，所以你不需要自己实现它。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(exact_size_is_empty)]
    ///
    /// let mut one_element = std::iter::once(0);
    /// assert!(!one_element.is_empty());
    ///
    /// assert_eq!(one_element.next(), Some(0));
    /// assert!(one_element.is_empty());
    ///
    /// assert_eq!(one_element.next(), None);
    /// ```
    #[inline]
    #[unstable(feature = "exact_size_is_empty", issue = "35428")]
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<I: ExactSizeIterator + ?Sized> ExactSizeIterator for &mut I {
    fn len(&self) -> usize {
        (**self).len()
    }
    fn is_empty(&self) -> bool {
        (**self).is_empty()
    }
}
