等价于 C 语言的 `double` 类型。

这个类型几乎总是 [`f64`]，Rust 保证它是 [IEEE 754 双精度浮点数][IEEE 754 double-precision float]。不过严格来说，C 标准只保证它是一个精度至少和 [`float`] 一样的浮点数；例如有些 16 位系统用的是 [`f32`]。某些罕见的系统甚至可能使用和 IEEE-754 标准完全不同的东西。

[IEEE 754 double-precision float]: https://en.wikipedia.org/wiki/IEEE_754
[`float`]: c_float
