当用作[指针][pointer]时，等价于 C 语言的 `void` 类型。

本质上，`*const c_void` 等价于 C 的 `const void*`，
而 `*mut c_void` 等价于 C 的 `void*`。不过，这
和 C 的 `void` 返回类型*并不*相同，后者对应的是 Rust 的 `()` 类型。

在 FFI（和外部代码交互）里要表示指向不透明类型（opaque type，内部结构对外界不可见的类型）的指针，在 `extern type`
稳定之前，推荐用一个包着空
字节数组的新类型（newtype）包装。详情请看 [Nomicon]。

如果想支持旧到 1.1.0 版本的 Rust 编译器，可以使用 `std::os::raw::c_void`。
在 Rust 1.30.0 之后，它改为由
这个定义重新导出（re-export）。更多信息请阅读 [RFC 2521]。

[Nomicon]: https://doc.rust-lang.org/nomicon/ffi.html#representing-opaque-structs
[RFC 2521]: https://rust-lang.github.io/rfcs/2521-c_void-reunification.html
