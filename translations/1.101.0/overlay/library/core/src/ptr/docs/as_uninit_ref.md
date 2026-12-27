如果这个指针是空的，返回 `None`；否则返回一个指向
这个值的共享引用（只读借用），包在 `Some` 里。和 [`as_ref`] 不同，这里不要求
这个值已经初始化。

# <a id="safety"></a>安全要求

调用这个方法时，你必须确保*要么*这个指针是空的（null），*或者*
这个指针[可以转换为引用](crate::ptr#pointer-to-reference-conversion)。
注意，因为创建的引用指向的是 `MaybeUninit<T>`，所以
源指针可以指向尚未初始化的内存。

# <a id="panics-during-const-evaluation"></a>在 const 求值期间 panic

如果在 const 求值期间无法确定这个指针是否为空，
此方法就会 panic。更多信息请看 [`is_null`]。
