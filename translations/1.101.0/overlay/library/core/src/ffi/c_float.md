等价于 C 语言的 `float` 类型。

这个类型几乎总是 [`f32`]，Rust 保证它是 [IEEE 754 单精度浮点数][IEEE 754 single-precision float]。不过严格来说，C 标准只保证它是一个浮点数，它的精度可能比 `f32` 低，甚至可能完全不遵循 IEEE-754 标准。

[IEEE 754 single-precision float]: https://en.wikipedia.org/wiki/IEEE_754
