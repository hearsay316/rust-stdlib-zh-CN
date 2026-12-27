如果指针是空的（null），返回 `None`；否则返回一个指向
这个值的共享引用（只读借用），包在 `Some` 里。如果这个值可能尚未初始化，就必须改用 [`as_uninit_ref`]。
如果已知这个值不为空，也可以改用 [`as_ref_unchecked`]
来代替。

# <a id="safety"></a>安全要求

调用这个方法时，你必须确保*要么*这个指针是空的（null），*或者*
这个指针[可以转换为引用](crate::ptr#pointer-to-reference-conversion)。

# <a id="panics-during-const-evaluation"></a>在 const 求值期间 panic

如果在 const 求值期间无法确定这个指针是否为空，
此方法就会 panic。更多信息请看 [`is_null`]。

# <a id="null-unchecked-version"></a>不检查空指针的版本

如果你确定这个指针永远不可能是空的，可以用 `as_ref_unchecked`，它返回
`&T` 而不是 `Option<&T>`。
