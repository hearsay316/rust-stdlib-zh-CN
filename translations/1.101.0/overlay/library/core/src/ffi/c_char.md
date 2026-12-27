等价于 C 语言的 `char` 类型。

[C 语言的 `char` 类型][C's `char` type]和[Rust 的 `char` 类型][Rust's `char` type]完全不同：Rust 的类型表示一个 Unicode 标量值（unicode scalar value，也就是一个字符的编号），而 C 的 `char` 类型只是一个普通的整数。在现代的体系结构（architecture，处理器和内存的组织方式）上，这个类型总是 [`i8`] 或者 [`u8`]，因为它们使用按字节编址的内存，每个字节是 8 位。

C 的 char 最常用来构造 C 字符串。和 Rust 不一样——Rust 把字符串的长度和字符串放在一起保存——C 字符串用字符 `'\0'` 标记字符串的结尾。更多信息请看 `CStr`。

[C's `char` type]: https://en.wikipedia.org/wiki/C_data_types#Basic_types
[Rust's `char` type]: char
