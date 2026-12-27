如果这个指针是空的，返回 `None`；否则返回一个指向
这个值的共享切片（一段连续数据的只读借用），包在 `Some` 里。和 [`as_ref`] 不同，这里不要求
这个值已经初始化。

[`as_ref`]: #method.as_ref

# <a id="safety"></a>安全要求

调用这个方法时，你必须确保*要么*这个指针是空的（null），*或者*
下面所有条件都成立：

* 这个指针必须对 `ptr.len() * size_of::<T>()` 个字节的读取[有效][valid]，
  并且必须正确对齐。这特别意味着：

* 这个切片的整个内存范围必须包含在单次[分配][allocation]之内！
  切片永远不能跨越多次分配。

* 即使是零长度的切片，这个指针也必须是对齐的。这样要求的
  一个原因是，枚举布局优化可能依赖引用
  （包括任意长度的切片）是对齐且非空的这一点，来把它们
  和其他数据区分开。你可以得到一个可用作 `data`
  的指针（用于零长度的切片），方法是用 [`NonNull::dangling()`]。

* 这个切片的总大小 `ptr.len() * size_of::<T>()` 不能大于 `isize::MAX`。
  请看 [`pointer::offset`] 的安全说明。

* 你必须遵守 Rust 的别名规则（哪些引用或指针可以指向同一份数据），因为返回的生命周期 `'a` 是
  任意选定的，不一定反映数据的实际生命周期。
  特别是，只要这个引用还存在，这个指针所指向的内存就
  不能被修改（在 `UnsafeCell` 内部除外）。

即使这个方法的结果没有被使用，这一点也适用！

另请参阅 [`slice::from_raw_parts`][]。

[valid]: crate::ptr#safety
[allocation]: crate::ptr#allocation

# <a id="panics-during-const-evaluation"></a>在 const 求值期间 panic

如果在 const 求值期间无法确定这个指针是否为空，
此方法就会 panic。更多信息请看 [`is_null`]。

[`is_null`]: #method.is_null
