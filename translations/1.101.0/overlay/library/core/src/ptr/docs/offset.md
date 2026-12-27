给指针增加一个有符号偏移量。

`count` 以 T 为单位；例如，`count` 为 3 表示指针的
偏移量是 `3 * size_of::<T>()` 字节。

# <a id="safety"></a>安全要求

如果违反了下面任何一个条件，结果就是未定义行为：

* 以字节计的偏移量 `count * size_of::<T>()`，用数学整数（不
“回绕”）计算时，必须能放进 `isize`。

* 设 `result` 为 `self.addr() + count * size_of::<T>()`，用数学整数计算。
它必须能放进 `usize`。

* 如果算出来的偏移量不是零，那么 `self` 必须[派生自][crate::ptr#provenance]指向某个
[分配][allocation]的指针，并且 `self` 和 `result` 之间的整段内存
（也就是 `min(self.addr(), result)..max(self.addr(), result)`）
必须在那次分配的边界之内。

分配永远不会大于 `isize::MAX` 字节，而且它们只能包含
能用 `usize` 表示的地址，所以从技术上讲，最后一个条件已经包含了前两个。这意味着，
举例来说，`vec.as_ptr().offset(vec.len() as isize)`（对 `vec: Vec<T>` 而言）总是安全的。

[allocation]: crate::ptr#allocation
