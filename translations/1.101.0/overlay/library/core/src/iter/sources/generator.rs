/// 创建一个新的闭包（可以当作值传来传去的函数），它返回一个迭代器（逐个提供元素的工具）；每次迭代都会让给定的
/// 生成器（generator，一种可以在中途暂停、之后再从暂停处继续执行的函数）前进到下一条 `yield` 语句。
///
/// 和 [`iter::from_fn`] 类似，但允许任意的控制流（代码按什么顺序执行）。
///
/// [`iter::from_fn`]: crate::iter::from_fn
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(iter_macro, coroutines)]
///
/// let it = std::iter::iter!{|| {
///     yield 1;
///     yield 2;
///     yield 3;
/// } }();
/// let v: Vec<_> = it.collect();
/// assert_eq!(v, [1, 2, 3]);
/// ```
#[unstable(feature = "iter_macro", issue = "142269", reason = "generators are unstable")]
#[allow_internal_unstable(coroutines, iter_from_coroutine)]
#[rustc_builtin_macro]
pub macro iter($($t:tt)*) {
    /* compiler-builtin */
}
