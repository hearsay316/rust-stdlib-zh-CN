use crate::fmt;

/// 创建一个迭代器（逐个提供元素的工具），它把给定的闭包（可以当作值传来传去的函数）
/// `F: FnMut() -> Option<T>` 当作自己的 [`next`](Iterator::next) 方法。
///
/// 这个迭代器会给出闭包返回的各个 `T` 值。
///
/// 这样一来，你就可以创建行为任意的自定义迭代器，
/// 而不必用更啰嗦的写法：专门定义一个类型，
/// 再为它实现 [`Iterator`] trait（规定类型需提供哪些能力的约定）。
///
/// 注意，`FromFn` 迭代器不会对闭包的行为做任何假定，
/// 因此保守起见，它既不实现 [`FusedIterator`]（表示迭代器结束以后会一直返回空值、不会再给出元素的 trait），
/// 也不覆盖 [`Iterator::size_hint()`]，仍沿用默认的 `(0, None)`。
///
/// 闭包可以利用它捕获的变量和所在的环境，在多次迭代之间记录状态。具体
/// 要看迭代器怎么用，这可能需要你在闭包上写明 [`move`] 关键字。
///
/// [`move`]: ../../std/keyword.move.html
/// [`FusedIterator`]: crate::iter::FusedIterator
///
/// # <a id="examples"></a>示例
///
/// 我们来重新实现一下[模块级文档][module-level documentation]里的计数器迭代器：
///
/// [module-level documentation]: crate::iter
///
/// ```
/// let mut count = 0;
/// let counter = std::iter::from_fn(move || {
///     // Increment our count. This is why we started at zero.
///     count += 1;
///
///     // Check to see if we've finished counting or not.
///     if count < 6 {
///         Some(count)
///     } else {
///         None
///     }
/// });
/// assert_eq!(counter.collect::<Vec<_>>(), &[1, 2, 3, 4, 5]);
/// ```
#[inline]
#[stable(feature = "iter_from_fn", since = "1.34.0")]
#[rustc_diagnostic_item = "iter_from_fn"]
pub fn from_fn<T, F>(f: F) -> FromFn<F>
where
    F: FnMut() -> Option<T>,
{
    FromFn(f)
}

/// 一个迭代器（逐个提供元素的工具），每次迭代都会调用给定的闭包 `F: FnMut() -> Option<T>`。
///
/// 这个 `struct` 是由 [`iter::from_fn()`] 函数创建的。
/// 更多内容请看它的文档。
///
/// [`iter::from_fn()`]: from_fn
#[derive(Clone)]
#[stable(feature = "iter_from_fn", since = "1.34.0")]
pub struct FromFn<F>(F);

#[stable(feature = "iter_from_fn", since = "1.34.0")]
impl<T, F> Iterator for FromFn<F>
where
    F: FnMut() -> Option<T>,
{
    type Item = T;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        (self.0)()
    }
}

#[stable(feature = "iter_from_fn", since = "1.34.0")]
impl<F> fmt::Debug for FromFn<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FromFn").finish()
    }
}
