等价于 C 语言的 `unsigned long long` 类型。

这个类型几乎总是 [`u64`]，但在某些系统上可能不同。严格来说，C 标准只要求这个类型是大小和 [`long long`] 相同的无符号整数；不过在实际中，不会有哪个系统的 `long long` 不是 `u64`，因为大多数系统没有标准的 [`u128`] 类型。

[`long long`]: c_longlong
