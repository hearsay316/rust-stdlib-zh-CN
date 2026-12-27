让当前线程 panic。

它让程序能够立即终止，并把反馈信息
提供给程序的调用者。

这个宏是在示例代码和
测试里断言（assert，声明某个条件必须成立，不成立就报错）条件的最佳方式。`panic!` 和两者的 `unwrap` 方法关系密切，这两者指
[`Option`][ounwrap] 和 [`Result`][runwrap] 这两个枚举。这两个实现都会调用
`panic!`，当它们的值是 [`None`] 或者 [`Err`] 变体（variant，枚举的一种取值）的时候。

使用 `panic!()` 时，你可以指定一个字符串载荷（payload，随 panic 一起传递的信息），它是用
[格式化语法][formatting syntax]构造出来的。把 panic 注入
调用它的 Rust 线程时用的就是这个载荷，这会让整个线程都 panic。

默认的 `std` 钩子（hook，也就是 panic 触发后立刻运行的那段代码）的行为是
把消息载荷打印到
`stderr`，同时带上 `panic!()`
调用的文件、行、列信息。你可以用 [`std::panic::set_hook()`] 来覆盖这个 panic 钩子。
在钩子内部，可以通过 `&dyn Any + Send` 来访问 panic，
对于普通的 `panic!()` 调用，它里面装的是一个 `&str` 或者 `String`。
（某一次调用里的载荷到底是 `&str` 还是 `String` 类型并没有规定，而且可能改变。）
如果想用其他类型的值来 panic，可以使用 [`panic_any`]。

另请参阅宏 [`compile_error!`]，它用来在编译期间报错。

# <a id="when-to-use-panic-vs-result"></a>什么时候用 `panic!`，什么时候用 `Result`

Rust 语言提供了两套互补的系统，用来构造、
表示、报告、传播、响应和丢弃错误。这些
职责统称为“错误处理”（error handling）。`panic!` 和
`Result` 的相似之处在于，它们各自是自己所属的
错误处理系统的主要接口；不过，这两个接口赋予
各自错误的含义，以及它们在各自的
错误处理系统里承担的职责，并不相同。

`panic!` 宏用来构造表示缺陷的错误，这些缺陷
已经在你的程序里被检测到。使用 `panic!` 时，你提供一条
描述这个缺陷的消息，然后语言会构造一个带着这条消息的错误，
替你报告它并传播它。

另一方面，`Result` 用来包装另一些类型，这些类型表示
某项计算成功的结果，也就是 `Ok(T)`；或者是一些错误类型，
它们表示这项计算可以预料的运行时失败方式，也就是 `Err(E)`。
`Result` 要和用户自定义的类型配合使用，这些类型表示
相关计算可能遇到的
各种可以预料的运行时失败方式。`Result` 必须手动传播，通常要借助
`?` 运算符和 `Try` trait（接口）；而且它们必须手动报告，通常要借助
`Error` trait（接口）。

关于错误处理的更详细的信息，请查看 [book] 或者
[`std::result`] 模块的文档。

[ounwrap]: Option::unwrap
[runwrap]: Result::unwrap
[`std::panic::set_hook()`]: ../std/panic/fn.set_hook.html
[`panic_any`]: ../std/panic/fn.panic_any.html
[`Box`]: ../std/boxed/struct.Box.html
[`Any`]: crate::any::Any
[formatting syntax]: ../std/fmt/index.html
[book]: ../book/ch09-00-error-handling.html
[`std::result`]: ../std/result/index.html

# <a id="current-implementation"></a>当前的实现

如果主线程 panic，它会终止你的所有线程，并以
退出码 `101` 结束程序。

# <a id="editions"></a>版本（edition）

panic 宏的行为在各个版本（edition）之间有所变化。

## <a id="2021-and-later"></a>2021 及之后的版本

在 Rust 2021 及之后的版本里，`panic!` 总是要求一个格式字符串和
相应的格式化参数，而且在 `core` 和 `std` 里是相同的。
请用 [`std::panic::panic_any(x)`](../std/panic/fn.panic_any.html) 来
以任意的载荷来 panic。

## <a id="2018-and-2015"></a>2018 和 2015

在 2021 之前的 Rust 版本里，`std::panic!(x)` 如果只带
一个参数，就会直接把那个参数当作载荷。
即使这个参数是字符串字面量（直接写在代码里的字符串）也是如此。
例如，`panic!("problem: {reason}")` panic 时带的
载荷就是字面上的 `"problem: {reason}"`（一个 `&'static str`）。

带单个参数的 `core::panic!(x)` 要求 `x` 是 `&str`，
但在其他方面和 `std::panic!` 的行为一样。特别地，这个字符串
不必是字面量，也不会被当作格式字符串来解释。

# <a id="examples"></a>示例

```should_panic
# #![allow(unreachable_code)]
panic!();
panic!("this is a terrible mistake!");
panic!("this is a {} {message}", "fancy", message = "message");
std::panic::panic_any(4); // panic with the value of 4 to be collected elsewhere
```
