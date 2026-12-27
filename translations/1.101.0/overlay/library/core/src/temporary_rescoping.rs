//! 用于修改临时值作用域的运算符

/// `scope!('l => $expr)` 把 `$expr` 的[包围临时作用域][enclosing temporary scope]设置成
/// 带有 `'l` 标签的那个表达式的作用域。
///
/// [enclosing temporary scope]: https://doc.rust-lang.org/reference/destructors.html#r-destructors.scope.temporary.enclosing
// FIXME(temporary_rescoping): add documentation, ideally using Reference terminology
#[allow_internal_unstable(internal_syntax)]
#[unstable(feature = "temporary_rescoping", issue = "167166")]
#[diagnostic::opaque]
pub macro scope($($arg:tt)*) {
    k#rescope_scope($($arg)*)
}

/// `extend!('l => $expr)` 把 `$expr` 的[生命周期延长上下文][lifetime-extension context]设置成
/// 带有 `'l` 标签的那个表达式的作用域。
///
/// [lifetime-extension context]: https://doc.rust-lang.org/reference/destructors.html#temporary-lifetime-extension
// FIXME(temporary_rescoping): add documentation, ideally using Reference terminology
#[allow_internal_unstable(internal_syntax)]
#[unstable(feature = "temporary_rescoping", issue = "167166")]
#[diagnostic::opaque]
pub macro extend($($arg:tt)*) {
    k#rescope_extend($($arg)*)
}
