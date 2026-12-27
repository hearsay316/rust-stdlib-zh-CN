用于处理错误（Error）的接口。

# <a id="error-handling-in-rust"></a>Rust 中的错误处理

Rust 语言提供了两套互补的系统，用来构造、
表示、报告、传播、响应和丢弃错误。
这些职责统称为“错误处理”（error handling）。
第一套系统的组成部分是 panic 运行时（runtime）和相关接口，它们最常
用来表示程序里已经检测到的缺陷（bug）。
第二套系统的组成部分是 `Result`、各种错误 trait（接口）以及用户
自定义的类型，用来表示你的程序在运行时可以预料的
各种失败情形。

## <a id="the-panic-interfaces"></a>panic 相关的接口

下面是 panic 系统的主要接口，以及
它们各自负责的职责：

* [`panic!`] 和 [`panic_any`]（构造；会自动传播）
* [`set_hook`]、[`take_hook`] 和 [`PanicHookInfo`]（报告）
* [`#[panic_handler]`][panic-handler] 和 [`PanicInfo`]（在 no_std 环境里报告）
* [`catch_unwind`] 和 [`resume_unwind`]（丢弃；传播）

下面是错误系统的主要接口，以及
它们各自负责的职责：

* [`Result`]（传播；响应）
* [`Error`] trait（接口）（报告）
* 用户自定义的类型（构造 / 表示）
* [`match`] 和 [`downcast`]（响应）
* 问号运算符（[`?`]）（传播）
* 只有一部分稳定的 [`Try`] trait（接口）（传播；构造）
* [`Termination`]（报告）

## <a id="converting-errors-into-panics"></a>把错误转换成 panic

panic 系统和错误系统并不是完全分开的。很多时候，
在某个 API（供别的代码调用的接口）里本来属于预料之中的运行时失败的错误，
对调用者来说却可能代表缺陷。针对这些情况，标准库提供了一些 API，
用来构造以 `Error` 作为来源（source）的 panic。

* [`Result::unwrap`]
* [`Result::expect`]

这两个函数作用相同：如果
`Result` 是 `Ok`，就返回里面的值；如果 `Result` 是 `Err`，就 panic，并把里面的错误
打印出来作为来源。它们唯一的区别在于：用 `expect` 时你
可以提供一条 panic 错误消息，它会和来源一起打印出来；而
`unwrap` 只有一条默认消息，仅仅说明你 unwrap（拆开取值）的是一个 `Err`。

这两者当中，一般更推荐 `expect`，因为它的 `msg` 参数让你
能说明自己的意图和前提假设，这样追溯 panic 的来源
就更容易。而 `unwrap` 在有些情况下仍然很合适，
比如你能轻而易举地证明某段代码永远不会
panic，例如 `"127.0.0.1".parse::<std::net::IpAddr>().unwrap()`，或者是在早期
做原型（先把大致功能快速搭出来试试）的时候。

# <a id="common-message-styles"></a>常见的消息风格

人们在给 `expect` 写消息时，常见的有两种风格。一种是用
这条消息向遇到 panic 的用户说明情况
（“expect 当作错误消息”）；另一种是用这条消息向
正在调试这个 panic 的开发者说明情况（“expect 当作前提条件”）。

前一种情况下，expect 的消息用来描述已经发生的
错误——它被看作一个缺陷。看下面这个例子：

```should_panic
// Read environment variable, panic if it is not present
let path = std::env::var("IMPORTANT_PATH").unwrap();
```

按照“expect 当作错误消息”的风格，我们会用 expect 来说明
本该设置好的环境变量却没有设置：

```should_panic
let path = std::env::var("IMPORTANT_PATH")
    .expect("env variable `IMPORTANT_PATH` is not set");
```

而在“expect 当作前提条件”的风格里，我们会转而描述
我们*预期*（expect）`Result` 应该是 `Ok`。按照这种风格，我们会更愿意
这样写：

```should_panic
let path = std::env::var("IMPORTANT_PATH")
    .expect("env variable `IMPORTANT_PATH` should be set by `wrapper_script.sh`");
```

“expect 当作错误消息”的风格和标准库 panic 钩子（hook，panic 发生时被调用的回调函数）的
默认输出配合得不太好，而且往往最后只是在重复
被拆开的那个来源错误已经说明过的
信息：

```text
thread 'main' panicked at src/main.rs:4:6:
env variable `IMPORTANT_PATH` is not set: NotPresent
```

在这个例子中，我们提到有一个环境变量没有设置，
后面是我们的来源消息，说这个环境变量不存在。这样一来，我们
唯一多传达出来的信息，只是被检查的那个
环境变量的名字。

“expect 当作前提条件”的风格则把重点放在源代码的
可读性上，让人更容易看明白到底是哪里出了问题，
尤其是在 panic 只被用来表示缺陷的那些场景里。
另外，把我们 expect 的内容表述成“本来应该”发生什么才能
避免这个来源错误，我们其实是在引入新的信息，这些信息
和来源错误本身无关。

```text
thread 'main' panicked at src/main.rs:4:6:
env variable `IMPORTANT_PATH` should be set by `wrapper_script.sh`: NotPresent
```

在这个例子中，我们传达的不只是
那个本该被设置的环境变量的名字，还有对
它为什么应该被设置的解释，并且我们让来源错误显示成一个
和我们的预期明显矛盾的信息。

**提示**：如果你记不太清楚
“expect 当作前提条件”风格的消息该怎么措辞，那就记住要抓住
“should”（应该）这个词，例如“env variable should be set by blah”（环境变量应该由某某来设置），或者“the given binary
should be available and executable by the current user”（给定的可执行文件应该存在，并且当前用户能运行它）。

[`panic_any`]: ../../std/panic/fn.panic_any.html
[`PanicHookInfo`]: ../../std/panic/struct.PanicHookInfo.html
[`PanicInfo`]: crate::panic::PanicInfo
[`catch_unwind`]: ../../std/panic/fn.catch_unwind.html
[`resume_unwind`]: ../../std/panic/fn.resume_unwind.html
[`downcast`]: crate::error::Error
[`Termination`]: ../../std/process/trait.Termination.html
[`Try`]: crate::ops::Try
[panic hook]: ../../std/panic/fn.set_hook.html
[`set_hook`]: ../../std/panic/fn.set_hook.html
[`take_hook`]: ../../std/panic/fn.take_hook.html
[panic-handler]: <https://doc.rust-lang.org/nomicon/panic-handler.html>
[`match`]: ../../std/keyword.match.html
[`?`]: ../../std/result/index.html#the-question-mark-operator-
