得到指针的“地址”部分。

这和 `self as usize` 类似，不同之处在于指针的[来源信息][crate::ptr#provenance]
会被丢弃，并且不会被[暴露][crate::ptr#exposed-provenance]。这意味着，
把返回的地址转换回指针，得到的是一个[没有
来源信息的指针][without_provenance]，对它解引用是未定义行为。要正确
恢复丢失的信息并得到一个可以解引用的指针，请使用
[`with_addr`][pointer::with_addr] 或 [`map_addr`][pointer::map_addr]。

如果因为没办法保留一个带有
所需来源信息的指针，而无法使用这些 API，那么严格的来源信息（Strict Provenance）可能不适合你。请用指针和整数之间的转换，
或者 [`expose_provenance`][pointer::expose_provenance] 和 [`with_exposed_provenance`][with_exposed_provenance]
来代替。不过要注意，这会让你的代码可移植性更差，也更难被
那些检查代码是否符合 Rust 内存模型的工具处理。

在大多数平台上，这会产生一个和原来的
指针字节相同的值，因为所有字节都专门用来描述地址。
需要在指针中存储额外信息的平台可能会
改变表示方式，以产生一个只包含
指针的地址部分的值。这具体是什么意思，由平台自己定义。

这是一个[严格的来源信息（Strict Provenance）][crate::ptr#strict-provenance] API。
