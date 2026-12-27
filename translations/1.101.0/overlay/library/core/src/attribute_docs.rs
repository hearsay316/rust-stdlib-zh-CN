#[doc(attribute = "must_use")]
//
/// 当某个值被忽略时发出警告。
///
/// `must_use` 属性（贴在代码上的标记）用在这样的值上：只是创建或返回它们
/// 往往还不够。如果一个标了 `#[must_use]` 的值被创建出来，之后又被忽略，
/// 编译器就会通过 [`unused_must_use`] 这条 lint（编译器用来检查代码、发现问题就发出警告的规则）发出警告。
///
/// 这种属性最常出现在表示重要状态或结果的类型上。例如，
/// [`Result`] 就标了 `#[must_use]`，因为忽略一个错误值可能会让一次失败的操作被悄悄掩盖。
/// 在下面的例子里，返回的 [`Result`] 是唯一能看出“写出消息”这个操作
/// 可能失败的迹象：
///
/// ```
/// # #![allow(unused_must_use)]
/// fn write_message() -> std::io::Result<()> {
///     // Write the message...
///     Ok(())
/// }
///
/// write_message();
/// ```
///
/// 忽略这个 [`Result`] 就会触发下面的警告：
///
/// ```text
/// warning: unused `Result` that must be used
///   = note: this `Result` may be an `Err` variant, which should be handled
///   = note: `#[warn(unused_must_use)]` (part of `#[warn(unused)]`) on by default
/// help: use `let _ = ...` to ignore the resulting value
/// ```
///
/// future（代表一次异步计算的对象，结果要等它完成后才能拿到）类型的值也标了 `#[must_use]`：创建一个 future 并不会让它开始运行，所以忽略它往往
/// 意味着原本想做的异步工作根本没有发生。
///
/// 你也可以把 `#[must_use]` 放在函数、方法或 trait（规定类型需提供哪些能力的约定）的声明上。放在函数或
/// 方法上时，如果忽略了那次调用的返回值，就会发出警告：
///
/// ```
/// # #![allow(unused_must_use)]
/// #[must_use]
/// fn make_token() -> String {
///     String::from("token")
/// }
///
/// // Ignoring this call's return value triggers `unused_must_use`.
/// make_token();
/// ```
///
/// 放在 trait 上时，如果函数返回的是不透明类型（opaque type，只告诉你它实现了哪些 trait、不告诉你具体是什么类型，写作 `impl Trait`）或者 trait
/// 对象（trait object，写作 `dyn Trait`），并且它的约束（要求它必须实现哪些 trait）里包含这个 trait，就会发出警告。你创建了一个 future
/// 却从不去轮询（poll，主动问它好了没有）或 await 它时会收到警告，原因就在这里：`async fn` 返回的是一个实现了 [`Future`] 的不透明类型。
///
/// 这个属性还可以带一条消息，用来说明调用者应该怎么处理这个值：
///
/// ```
/// # #![allow(dead_code)]
/// #[must_use = "call `.finish()` to complete the operation"]
/// fn start_operation() -> Operation {
///     Operation
/// }
///
/// struct Operation;
/// ```
///
/// 如果有意忽略这个值才是正确的做法，可以把它绑定到 `_`，或者调用 [`drop`]：
///
/// ```
/// # #[must_use]
/// # fn make_token() -> String {
/// #     String::from("token")
/// # }
/// let _ = make_token();
/// drop(make_token());
/// ```
///
/// 这个属性只是一个发出警告的工具，并不是类型系统（编译器用来检查值和操作是否匹配的一套规则）里的规定。代码仍然可以明确地丢弃一个
/// 标有 `#[must_use]` 的值，编译器也并不要求调用者一定去检查这个值
/// 或者对它做别的处理。
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`must_use` 属性][the `must_use` attribute] 的说明。
///
/// [`unused_must_use`]: ../rustc/lints/listing/warn-by-default.html#unused-must-use
/// [the `must_use` attribute]: ../reference/attributes/diagnostics.html#the-must_use-attribute
const _: () = ();

#[doc(attribute = "allow")]
//
/// `allow` 属性（贴在代码上的标记）可以压掉某些 lint（编译器用来检查代码、发现可疑之处就报告的规则）的诊断信息，不让它们变成
/// 警告或错误。它可以用在任何一条 lint 或一个 lint 组上（除了
/// 被设为 [`forbid`] 的那些）。
///
/// ```
/// #[allow(dead_code)]
/// fn unused_function() {
///     // ...
/// }
///
/// fn main() {
///   // `unused_function` does not generate a compiler warning.
/// }
/// ```
///
/// 如果没有 `#[allow(dead_code)]`，上面这个例子就会输出：
///
/// ```text
/// warning: function `unused_function` is never used
///  --> main.rs:1:4
///   |
/// 1 | fn unused_function() {
///   |    ^^^^^^^^^^^^^^^
///   |
///   = note: `#[warn(dead_code)]` (part of `#[warn(unused)]`) on by default
///
///   warning: 1 warning emitted
/// ```
///
/// 用逗号分隔，可以一次把多条 lint 设为 `allow`：
///
/// ```
/// #[allow(unused_variables, unused_mut)]
/// fn main() {
///     let mut x: u32 = 42;
/// }
/// ```
///
/// 这主要用在代码还处在开发阶段的时候，用来避免出现 lint 警告或错误。
///
/// 它不能覆盖已经设为 [`forbid`] 的 lint。
///
/// 另外还要注意，滥用 `allow` 可能让代码更难维护，
/// 甚至可能把问题藏起来。为了减轻这个问题，更推荐使用 `expect` 属性。
///
/// `allow` 可以被 [`warn`]、[`deny`] 和 [`forbid`] 覆盖。
///
/// rustc（Rust 编译器）支持哪些 lint 检查，以及它们的默认设置，都可以用 `rustc -W help` 查到，
/// 这些检查也都写进了 [`rustc` 手册][the `rustc` book]。
///
/// [the `rustc` book]: ../rustc/lints/listing/index.html
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`allow` 属性][the `allow` attribute] 的说明。
///
/// [the `allow` attribute]: ../reference/attributes/diagnostics.html#lint-check-attributes
/// [`forbid`]: ./attribute.forbid.html
/// [`warn`]: ./attribute.warn.html
/// [`deny`]: ./attribute.deny.html
const _: () = ();

#[doc(attribute = "cfg")]
//
/// 用于条件编译（根据条件决定某段代码要不要被编译）。
///
/// `cfg` 属性（贴在代码上的标记）让一个项（item，函数、结构体这类代码单元）只在特定条件下才被编译，否则
/// 它会被忽略。
///
/// ```
/// // Only compiles this function for Linux.
/// #[cfg(target_os = "linux")]
/// fn platform_specific() {
///     println!("Running on Linux");
/// }
///
/// // Only compiles this function if not for Linux.
/// #[cfg(not(target_os = "linux"))]
/// fn platform_specific() {
///     println!("Running on something else");
/// }
/// ```
///
/// 取决于你面向的目标平台（程序要运行在哪种系统上），这两个函数中只会有一个
/// 在编译时被考虑到。
///
/// 条件还可以用 `all(...)`、`any(...)` 和 `not(...)` 组合起来：
///
/// * `all`：当给出的所有判断条件（谓词）都为真时，结果为真。
/// * `any`：当给出的判断条件中至少有一个为真时，结果为真。
/// * `not`：判断条件为假时结果为真，判断条件为真时结果为假。
///
/// ```
/// #[cfg(all(unix, target_pointer_width = "64"))]
/// fn unix_64bit() {
///     // ...
/// }
/// ```
///
/// 如果你想在代码里的 [`if`] 条件中使用这套机制，
/// 可以使用 [`cfg!`] 宏。想有条件地添加某个属性，
/// 请看 [`cfg_attr`]。
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`cfg` 属性][the `cfg` attribute] 的说明。
///
/// [`cfg_attr`]: ./attribute.cfg_attr.html
/// [the `cfg` attribute]: ../reference/conditional-compilation.html#the-cfg-attribute
/// [`if`]: ./keyword.if.html
const _: () = ();

#[doc(attribute = "crate_name")]
//
/// 指定 crate（Rust 的代码包）的名字。
///
/// `crate_name` 要写成内部属性（inner attribute，写在文件或模块开头、也就是写成 #! 再加上一对方括号），放在 crate 根（crate 最外层的模块）的顶部，用来
/// 指定一个 crate 的名字。
///
/// ```
/// #![crate_name = "my_crate"]
/// ```
///
/// crate 的名字不能为空，而且只能包含 [Unicode 字母和数字][Unicode alphanumeric]或者
/// `_`（U+005F）字符。
///
/// 注意，这里指定的名字必须和 `--crate-name` 标志（flag，命令行选项）给出的名字一致。
///
/// ```text
/// error: `--crate-name` and `#[crate_name]` are required to match, but `cli_name` != `attr_name`
///  --> main.rs:1:17
///   |
/// 1 | #![crate_name = "attr_name"]
///   |                 ^^^^^^^^^^^
/// ```
///
/// 在 Cargo（Rust 的构建工具和包管理器）项目中，crate 的名字总是通过 `--crate-name` 传给编译器，这个名字取自 target（Cargo 要构建的东西，比如一个库或一个可执行程序）的
/// 名字：如果设置了 `[lib] name` 或 `[[bin]] name`，就用它；否则，库和主要的二进制目标（编译出来的可执行程序）用 `[package] name`，
/// 其他二进制目标则用源文件名。因此 `crate_name` 属性
/// 在这里是多余的：它起不到任何作用，而且如果写了它，它就必须和 Cargo 给出的名字一致，
/// 否则 `rustc` 会报错。
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`crate_name` 属性][the `crate_name` attribute] 的说明。
///
/// [Unicode alphanumeric]: ../std/primitive.char.html#method.is_alphanumeric
/// [the `crate_name` attribute]: ../reference/crates-and-source-files.html#the-crate_name-attribute
const _: () = ();

#[doc(attribute = "crate_type")]
//
/// 指定 crate 的类型。
///
/// `crate_type` 要写成内部属性，放在 crate 根的顶部，用来
/// 指定一个 crate 的类型。
///
/// ```
/// #![crate_type = "lib"]
/// ```
///
/// 指定的 crate 类型必须是已知的 crate 类型（有效 crate 类型的列表请看 [Linkage]），
/// 否则 `rustc` 会报错：
///
/// ```text
/// error: invalid `crate_type` value
///  --> typo.rs:1:17
///   |
/// 1 | #![crate_type = "dyllib"]
///   |                 ^^^^^^^^ help: did you mean: `"dylib"`
///   |
///   = note: `#[deny(unknown_crate_types)]` on by default
/// ```
///
/// 在一次编译过程中，编译器可以生成多个产物（编译出来的东西，比如库文件、可执行程序），办法是
/// 使用命令行标志，或者使用 `crate_type` 属性。注意，输出产物是可以叠加的，意思是：
/// 如果指定了多个，编译器就会把每一种形式的输出都生成出来，而且
/// 不需要重新编译。
///
/// 例如，如果一个 crate 有下面这些 `crate_type` 属性：
///
/// ```
/// #![crate_type = "staticlib"]
/// #![crate_type = "dylib"]
/// ```
///
/// 那么编译器会同时构建一个静态库和一个动态库。
///
/// 如果传入了 `--test` 标志，`crate_type` 属性就会被忽略，这个 crate 会被构建成
/// 测试框架（test harness，专门用来运行测试的程序）。
///
/// 对于 `[lib]`/`[[bin]]` 目标，Cargo 会根据目标（`[lib] crate-type`、`[[bin]]`）传入 `--crate-type`；
/// 测试（test）和基准测试（bench）目标则用 `--test` 来编译。在所有这些情况下，这个属性都会被忽略。
///
/// 注意，`bin` 类型和 `proc-macro` 类型不能和任何其他 crate 类型混用，
/// 否则 `rustc` 会报错：
///
/// ```text
/// error: cannot mix `bin` crate type with others
/// ```
///
/// ```text
/// error: cannot mix `proc-macro` crate type with others
/// ```
///
/// 一般来说，crate 类型 `bin` 和 crate 类型 `lib` 就足以满足所有的编译需要，
/// 其他选项只是备用：如果你想更细致地控制一个 crate 的输出格式，
/// 就可以用它们。
///
/// 更多信息请看 Rust 参考手册（Reference）里的 [Linkage]。
///
/// [Linkage]: ../reference/linkage.html
const _: () = ();

#[doc(attribute = "deny")]
//
/// 当某条 lint（编译器用来检查代码、发现可疑之处就报告的规则）检查没通过时，报出错误，让编译无法完成。
/// 这适合用来强制执行某些规则，或者防止某些写法：
///
/// ```compile_fail
/// #[deny(unused)]
/// fn foo() {
///     let x = 42; // Emits an error because x is unused.
/// }
/// ```
///
/// `deny` 可以被 [`allow`]、[`warn`] 和 [`forbid`] 覆盖：
///
/// ```
/// #![deny(unused)]
///
/// #[allow(unused)] // We override the `deny` for this function.
/// fn foo() {
///     let x = 42; // No lint emitted even though `x` is unused.
/// }
/// ```
///
/// 也可以一次把多条 lint 设为 `deny`：
///
/// ```compile_fail
/// #![deny(unused_imports, unused_variables)]
/// use std::collections::*;
///
/// fn main() {
///     let mut x = 10;
/// }
/// ```
///
/// rustc（Rust 编译器）支持哪些 lint 检查，以及它们的默认设置，都可以用 `rustc -W help` 查到，
/// 这些检查也都写进了 [`rustc` 手册][the `rustc` book]。
///
/// [the `rustc` book]: ../rustc/lints/listing/index.html
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`deny` 属性][the `deny` attribute] 的说明。
///
/// [the `deny` attribute]: ../reference/attributes/diagnostics.html#lint-check-attributes
/// [`forbid`]: ./attribute.forbid.html
/// [`allow`]: ./attribute.allow.html
/// [`warn`]: ./attribute.warn.html
/// [`deny`]: ./attribute.deny.html
const _: () = ();

#[doc(attribute = "forbid")]
//
/// 当某条 lint（编译器用来检查代码、发现可疑之处就报告的规则）检查没通过时，报出错误，让编译无法完成。
///
/// 被设为 `forbid` 的 lint 不能被 [`allow`] 或 [`warn`] 覆盖。
/// 试着这样做会导致编译错误。对同一条 lint 写 `#[deny(...)]`，
/// 如果是写在一个 `forbid` 作用域内部，是允许的，但没有任何效果；这条 lint 仍然处在 `forbid` 级别。
///
/// 这适合用来强制执行一些严格的规定，让它们在整个代码库的任何地方
/// 都不会被放宽。例如：
///
/// ```
/// #![forbid(unsafe_code)]
///
/// // This would cause a compilation error if uncommented:
/// // #[allow(unsafe_code)] // error: cannot override `forbid`
/// ```
///
/// 可以一次把多条 lint 设为 `forbid`：
///
/// ```
/// #![forbid(unsafe_code, unused)]
/// ```
///
/// rustc（Rust 编译器）支持哪些 lint 检查，以及它们的默认设置，都可以用 `rustc -W help` 查到，
/// 这些检查也都写进了 [`rustc` 手册][the `rustc` book]。
///
/// [the `rustc` book]: ../rustc/lints/listing/index.html
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`forbid` 属性][the `forbid` attribute] 的说明。
///
/// [the `forbid` attribute]: ../reference/attributes/diagnostics.html#lint-check-attributes
/// [`allow`]: ./attribute.allow.html
/// [`warn`]: ./attribute.warn.html
const _: () = ();

#[doc(attribute = "deprecated")]
//
/// 编译时，如果有代码用到了带这个属性的项（item，函数、结构体这类代码单元），就发出警告。
/// `since` 和 `note` 是两个可选字段，用来说明这个项为什么被弃用（deprecated，不推荐再使用）的更多细节。
///
/// * `since`：从哪个版本开始，这个项被弃用。
/// * `note`：这个项被弃用的原因。
///
/// 示例：
///
/// ```
/// #[deprecated(since = "1.0.0", note = "Use bar instead")]
/// struct Foo;
/// struct Bar;
/// ```
///
/// `deprecated` 属性（贴在代码上的标记）会在有人使用已弃用的项时发出警告，以此帮助开发者
/// 逐步不再使用旧代码。注意，在用 `Cargo`（Rust 的构建工具和包管理器）构建时，针对依赖项（你的项目所依赖的外部 crate）的警告
/// 默认会被屏蔽，所以你有可能看不到弃用警告，除非你直接构建
/// 那个依赖项本身。
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`deprecated` 属性][the `deprecated` attribute] 的说明。
///
/// [the `deprecated` attribute]: ../reference/attributes/diagnostics.html#the-deprecated-attribute
const _: () = ();

#[doc(attribute = "warn")]
//
/// 当某条 lint（编译器用来检查代码、发现可疑之处就报告的规则）检查没通过时，发出一条警告。
///
/// 和 [`deny`] 或 [`forbid`] 不同，`warn` 不会产生硬性错误（会直接让编译失败的错误）：编译
/// 会继续进行，只是编译器会发出一条警告信息。`warn` 可以被 [`allow`]、
/// [`deny`] 和 [`forbid`] 覆盖。
///
/// 示例：
///
/// ```compile_fail
/// #![allow(unused)]
///
/// #[warn(unused)] // We override the allowed `unused` lint.
/// fn foo() {
///     // This lint warns by default even without #[warn(unused)] being explicitly set
///     let x = 42; // warning: unused variable `x`
/// }
/// ```
///
///
/// 很多 lint（包括 `unused`）默认就已经设成了 `warn`，所以这个属性
/// 主要对那些默认是 [`allow`] 的 lint 有用。
///
/// 可以一次把多条 lint 设为 `warn`：
///
/// ```compile_fail
/// #[warn(unused_mut, unused_variables)]
/// fn main() {
///     let mut x = 42;
/// }
/// ```
///
/// rustc（Rust 编译器）支持哪些 lint 检查，以及它们的默认设置，都可以用 `rustc -W help` 查到，
/// 这些检查也都写进了 [`rustc` 手册][the `rustc` book]。
///
/// [the `rustc` book]: ../rustc/lints/listing/index.html
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`warn` 属性][the `warn` attribute] 的说明。
///
/// [the `warn` attribute]: ../reference/attributes/diagnostics.html#lint-check-attributes
/// [`allow`]: ./attribute.allow.html
/// [`deny`]: ./attribute.deny.html
/// [`forbid`]: ./attribute.forbid.html
const _: () = ();

#[doc(attribute = "no_std")]
//
/// 阻止自动链接（linking，把编译结果和用到的库拼到一起）标准库。
///
/// `no_std` 属性（贴在代码上的标记）要写成内部属性（inner attribute，写在文件或模块开头、也就是写成 #! 再加上一对方括号），放在 crate 根（crate 最外层的模块）的顶部，它的作用是阻止
/// 编译器把 [`std`] 链接进这个 crate，只链接 [`core`]。
///
/// 这个属性还会替换自动插入的 prelude（预备部分，不用写导入语句就能直接使用的一批东西）：由 [`core`] 的 prelude
/// 取代 [`std`] 的 prelude。像 [`Option`]、[`Result`] 这样的项，以及各个基本类型（primitive types，比如整数、浮点数），
/// 仍然可以从 [`core`] 里直接使用，不需要任何导入：
///
/// ```rust,ignore (no_std)
/// #![no_std]
///
/// fn halve(x: u32) -> Option<u32> {
///     if x % 2 == 0 { Some(x / 2) } else { None }
/// }
/// ```
///
/// 任何需要堆内存分配（heap allocation，程序运行时临时申请内存）的东西都不属于 [`core`]。显式链接 [`alloc`]
/// 这个 crate，就可以把这些类型包含进来：
///
/// ```rust,ignore (no_std + needs a global allocator to link)
/// #![no_std]
///
/// extern crate alloc;
///
/// use alloc::vec::Vec;
/// ```
///
/// `no_std` 二进制程序（binary，编译出来的可执行文件）还会去掉启动例程（startup routine，程序开头负责初始化的那段代码），以及 `std`
/// 通常提供的默认 panic（程序出错并中止运行）处理函数。它必须自己定义 `#[panic_handler]`，通常还要
/// 额外使用 `#![no_main]` 来定义自己的入口点：
///
/// ```rust,ignore (no_std + needs more than no_main alone to link)
/// #![no_std]
/// #![no_main]
///
/// use core::panic::PanicInfo;
///
/// #[panic_handler]
/// fn on_panic(_info: &PanicInfo) -> ! {
///     loop {}
/// }
/// ```
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`no_std` 属性][the `no_std` attribute] 的说明。
///
/// [`std`]: ../std/index.html
/// [`core`]: ../core/index.html
/// [`alloc`]: ../alloc/index.html
/// [`Option`]: option::Option
/// [`Result`]: result::Result
/// [the `no_std` attribute]: ../reference/names/preludes.html#the-no_std-attribute
const _: () = ();

#[doc(attribute = "no_main")]
/// 阻止生成 `main` 入口点符号（symbol，链接时用来查找代码的名字）。
///
/// `no_main` 属性（贴在代码上的标记）要写成内部属性（inner attribute，写在文件或模块开头、也就是写成 #! 再加上一对方括号），放在 crate 根（crate 最外层的模块）的顶部，它会阻止
/// 编译器生成程序标准的 Rust 入口点，把这件事留给你自己来做。
/// 当链接进程序的其他目标文件（object，编译器产出的中间文件）里已经定义了入口点时，
/// 或者当你想自己定义平台的 `main` 符号时，这个属性很有用。
///
/// 如果你定义了一个适合你的目标平台的入口点符号，那么还必须让它在导出时
/// 使用未经改编的名字（unmangled，名字保持原样，不被编译器改写），这要借助 [`no_mangle` attribute]：
///
/// ```no_run
/// #![no_main]
///
/// use std::ffi::{c_char, c_int};
///
/// #[unsafe(no_mangle)]
/// pub extern "C" fn main(_argc: c_int, _argv: *const *const c_char) -> c_int {
///     println!("Hello world!");
///     0
/// }
/// ```
///
/// 和 `no_std` 不同，`no_main` 属性不会阻止编译器生成
/// 启动例程，也不会阻止它链接操作系统的可执行程序 [ABI]（应用二进制接口，程序和系统互相调用时要遵守的约定）所提供的标准库。
///
/// [ABI]: https://en.wikipedia.org/wiki/Application_binary_interface
/// [`no_mangle` attribute]: ../reference/abi.html#the-no_mangle-attribute
const _: () = ();

#[doc(attribute = "repr")]
/// 指定一个类型的[表示形式][representation]。
///
/// `repr` 要写成外部属性（outer attribute，写在某个项前面、也就是写在 # 后面的方括号里），标在 `struct`、`enum` 或 `union` 上，用来控制
/// 类型在内存中怎样排布（这就是它的布局）。把类型传过 [FFI（外部函数接口，让 Rust 和其他语言写的代码互相调用）][FFI] 边界时需要它，
/// 或者每当你依赖某个特定的布局时，也需要它。
///
/// 可以选用的表示形式有：
///
/// * [`Rust`]（默认）：布局没有明确规定，不同次编译之间可能会变。
/// * [`C`]：布局遵循 C 语言在目标平台上的规则。
/// * [原始表示形式][primitive representations]（`u8`、`i32`、`usize` 等）：设定枚举判别值
///   （枚举里用来区分各个取值选项的那个整数）的类型。
/// * [`transparent`]：这个类型的布局和 ABI（编译好的代码之间互相调用、传递数据时要遵守的约定）跟它唯一那个大小不为零的字段相同。
///
/// `align(N)` 和 `packed(N)` 这两个修饰符分别用来调高和调低类型的对齐（align，即数据在内存中的起始地址必须是多少的倍数）。
/// `N` 必须是 2 的幂，并且不能大于 2<sup>29</sup>。这两个修饰符不能
/// 同时用在同一个类型上；另外，也不能创建指向 `packed` 类型中字段的引用，
/// 因为这些字段可能没有按要求对齐。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #[repr(C, align(16))]
/// struct Foo {
///     first: u32,
///     second: u32,
///     third: u32,
/// }
///
/// assert_eq!(align_of::<Foo>(), 16);
/// // 12 bytes of fields, rounded up to a multiple of the alignment.
/// assert_eq!(size_of::<Foo>(), 16);
/// ```
///
/// ```
/// #[repr(C, packed(2))]
/// struct Foo {
///     first: u32,
///     second: u32,
///     third: u32,
/// }
///
/// assert_eq!(align_of::<Foo>(), 2);
/// assert_eq!(size_of::<Foo>(), 12);
/// ```
///
/// ```
/// #[repr(C)]
/// struct Foo<T> {
///     item: T,
/// }
/// ```
///
/// `Foo` 按 C 语言的规则布局，并且保证按 16 字节对齐。
///
/// 表示形式是类型定义本身的属性，所以它不取决于泛型（译注：原文这里缺了半句，这半句是按上下文补出的）
/// 参数：下面的 `Foo<u8>` 和 `Foo<u64>` 都使用 `C` 表示形式。它们实际的
/// 布局仍然不同，因为布局取决于 `T`。
///
/// [representation]: ../reference/type-layout.html#representations
/// [`Rust`]: ../reference/type-layout.html#the-rust-representation
/// [`C`]: ../reference/type-layout.html#the-c-representation
/// [primitive representations]: ../reference/type-layout.html#primitive-representations
/// [`transparent`]: ../reference/type-layout.html#the-transparent-representation
/// [FFI]: https://en.wikipedia.org/wiki/Foreign_function_interface
const _: () = ();

#[doc(attribute = "inline")]
//
/// 建议编译器在调用这个函数的各个地方把它内联（用函数体的副本代替这次调用）。
///
/// 内联会用被调用函数的函数体副本来替换一次调用，这样就能省掉
/// 这次调用的开销。`inline` 属性只是一个提示：编译器可能不理会它，而且
/// 只要它觉得值得，本来就会自己内联函数。哪些函数该内联选得不好，
/// 可能让程序变得更大或者更慢。
///
/// 它真正起作用的地方，是跨 crate（Rust 的代码包）边界做内联。非泛型（不带类型参数）的函数一般不会
/// 被内联到另一个 crate 里，因为调用它的那个 crate 编译时只拿得到它的
/// 签名（参数和返回值的类型）。给它标上 `#[inline]` 之后，它的函数体就对其他 crate 可用了，这些 crate 也就能
/// 把它内联：
///
/// ```rust
/// # #![allow(dead_code)]
/// #[inline]
/// pub fn square(x: i32) -> i32 {
///     x * x
/// }
/// ```
///
/// 泛型函数不需要这样做。每个用到它们的 crate 都会各自实例化（按实际用到的类型参数生成一份具体代码），所以
/// 它们的函数体本来就已经可以拿来内联。
///
/// 这个属性用在函数上，有三种写法：
///
/// - `#[inline]` 建议内联这个函数。
/// - `#[inline(always)]` 建议在每一处调用它的地方都内联。
/// - `#[inline(never)]` 建议永远不内联它。
///
/// 你几乎从来都不需要 `#[inline(always)]`：最好让编译器自己决定，除非
/// 性能分析（profiling，测出程序哪里最耗时）表明，有一个小而频繁调用的“热点”函数，加上它有好处。`#[inline(never)]` 则很有用，可以把
/// 很少走到的路径挡在调用者的代码之外，比如一个只用来报告错误的函数。
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`inline` 属性][the `inline` attribute] 的说明。
///
/// [the `inline` attribute]: ../reference/attributes/codegen.html#the-inline-attribute
const _: () = ();

#[doc(attribute = "cold")]
//
/// 提示编译器：某个函数很少会被调用。
///
/// 给函数标上 `#[cold]`，就是告诉编译器：对这个函数的调用很少见，所以编译器可以
/// 针对“这个函数没被调用”这种常见情况来优化。它只是一个提示：
/// 编译器可能不理会它，而且它不会改变函数的行为。
///
/// 它通常用在处理少见情况的函数上，比如出错的路径，或者 panic（程序出错并中止运行）的路径：
///
/// ```rust
/// # #![allow(dead_code)]
/// fn check(value: i32) {
///     if value < 0 {
///         report_error("value must be non-negative");
///     }
///     // ... the common case continues here ...
/// }
///
/// #[cold]
/// fn report_error(message: &str) {
///     eprintln!("error: {message}");
/// }
/// ```
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`cold` 属性][the `cold` attribute] 的说明。
///
/// [the `cold` attribute]: ../reference/attributes/codegen.html#the-cold-attribute
const _: () = ();

#[doc(attribute = "track_caller")]
//
/// 让函数报告调用它的位置，而不是它自己内部的位置。
///
/// 函数发生 panic（程序出错并中止运行）时，panic 信息通常指向这个函数内部
/// 发生 panic 的那一行。`#[track_caller]` 改变了这一点：它让函数能知道自己是
/// 从哪个 [`Location`]（源码位置）被调用的，这样 panic（以及任何直接使用 [`Location::caller`] 的地方）
/// 都会改为指向调用处。标准库在一些方法上用了它，例如
/// [`Option::unwrap`]：所以 `unwrap` 失败时，报错指向的是调用它的那一行，而不是标准库里
/// 的某一行。
///
/// ```rust,should_panic
/// #[track_caller]
/// fn assert_even(n: i32) {
///     assert!(n % 2 == 0, "{n} is not even");
/// }
///
/// // The panic blames this line, not the `assert!` inside `assert_even`.
/// assert_even(3);
/// ```
///
/// 这个属性适用于使用默认 `"Rust"` ABI（函数之间相互调用时要遵守的约定）的函数，但不包括 `fn main`。
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`track_caller` 属性][the `track_caller` attribute] 的说明。
///
/// [`Location`]: panic::Location
/// [`Location::caller`]: panic::Location::caller
/// [`Option::unwrap`]: Option::unwrap
/// [the `track_caller` attribute]: ../reference/attributes/codegen.html#the-track_caller-attribute
const _: () = ();

#[doc(attribute = "proc_macro")]
//
/// 定义一个函数式过程宏（用函数代码写出来的宏，用起来像函数调用）。
///
/// 把它标在过程宏 crate（proc-macro crate，专门用来放过程宏的代码包）顶层的一个 `pub` 函数上，`proc_macro` 就让这个函数能当作宏来用，调用它的写法是
/// `foo!(...)`，供其他 crate 使用。这个函数会收到调用时写在括号里的那些词法单元（token，代码切分出来的小单位），它们装在一个 [`TokenStream`]（词法单元流）里；函数再返回
/// 用来替换这次调用的那个 [`TokenStream`]：
///
/// ```rust, ignore (requires depending on the proc-macro crate)
/// # extern crate proc_macro;
/// use proc_macro::TokenStream;
///
/// #[proc_macro]
/// pub fn foo(input: TokenStream) -> TokenStream {
///    "fn answer() -> u32 { 67 }".parse().unwrap()
/// }
/// ```
///
/// 这个宏只能从其他 crate 里调用，不能在定义它的那个 crate 里调用：
///
/// ```rust,ignore (requires depending on the proc-macro crate)
/// use my_macro_crate::foo;
///
/// // Expands to `fn answer() -> u32 { 67 }`.
/// foo!();
///
/// fn main() {
///    println!("{}", answer()); // Prints 67
/// }
/// ```
///
/// 这个属性只能用在 crate 类型为 `proc-macro` 的 crate 上。这个类型是在 crate 的 `Cargo.toml`
/// 里的 `[lib]` 部分用 `proc-macro = true` 设置的。在别的地方使用它会导致编译错误：
///
/// ```text
///error: the `#[proc_macro]` attribute is only usable with crates of the `proc-macro` crate type
/// --> src/lib.rs:4:1
///  |
/// 4| #[proc_macro]
///  | ^^^^^^^^^^^^
/// ```
///
/// 更多信息请看 Rust 参考手册（Reference）里的[函数式过程宏][function-like procedural macros]，以及 [`proc_macro`] crate 的文档。
///
/// [`TokenStream`]: ../proc_macro/struct.TokenStream.html
/// [function-like procedural macros]: ../reference/procedural-macros.html#the-proc_macro-attribute
/// [`proc_macro`]: ../proc_macro/index.html
const _: () = ();

#[doc(attribute = "link_section")]
//
/// 把函数或静态变量（static）放到目标文件的指定节（section）里。
///
/// `link_section` 属性指定：生成的目标文件（编译器产出的中间文件）里的哪个节
/// 用来存放函数或静态变量。节的名称和含义都取决于目标平台。
///
/// ```rust,no_run
/// # #[cfg(target_os = "linux")] {
/// #[unsafe(link_section = ".example_section")]
/// pub static VALUE: u32 = 42;
/// # }
/// ```
///
/// 把代码或数据放错了节，可能违反目标平台、
/// 链接器（linker，把编译结果拼成最终程序的工具）或运行时（runtime）提出的要求。例如，把可修改的数据放进只读节，可能导致
/// 未定义行为（Rust 不规定会发生什么）。因此，`link_section` 是一个 unsafe（不安全）属性。
///
/// 从 2024 版次开始，这个属性必须写成 `unsafe(...)` 这种写法。
/// 更早的版次也允许写成 `#[link_section = "..."]`。
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`link_section` 属性][the `link_section` attribute] 的说明。
///
/// [the `link_section` attribute]: ../reference/abi.html#the-link_section-attribute
const _: () = ();

#[doc(attribute = "non_exhaustive")]
//
/// 表明一个类型将来可能会再添加字段，或者添加新的变体（enum 的各个取值选项）。
///
/// 在结构体或枚举上标 `#[non_exhaustive]`，是告诉其他 crate 里的代码：不要以为
/// 这个定义已经完整。这样，库就能在不弄坏
/// 已有代码的前提下添加新字段或新变体。
///
/// 对于枚举，在定义它的 crate 之外，代码做匹配时必须带一个通配分支（匹配其余所有情况的那种分支）：
///
/// ```rust,ignore (cross-crate effect only)
/// // in crate `errors`:
/// #[non_exhaustive]
/// pub enum ConnectionError {
///     Refused,
///     Timeout,
/// }
///
/// // in another crate:
/// use errors::ConnectionError;
///
/// match error {
///     ConnectionError::Refused => println!("connection refused"),
///     ConnectionError::Timeout => println!("timed out"),
///     _ => println!("other error"), // required because of #[non_exhaustive]
/// }
/// ```
///
/// 对于结构体，在定义它的 crate 之外，代码不能用结构体字面量
/// 语法（直接写出各个字段来创建一个值的写法）创建实例：
///
/// ```rust,ignore (cross-crate effect only)
/// // in crate `config`:
/// #[non_exhaustive]
/// pub struct Config {
///     pub width: u32,
///     pub height: u32,
/// }
///
/// // in another crate:
/// use config::Config;
///
/// let c = Config { width: 800, height: 600 }; // ERROR: cannot construct
/// ```
///
/// 在定义它的 crate 内部，仍然允许穷尽匹配（列出所有变体，不带通配分支）和直接构造。
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`non_exhaustive` 属性][the `non_exhaustive` attribute] 的说明。
///
/// [the `non_exhaustive` attribute]: ../reference/attributes/type_system.html#the-non_exhaustive-attribute
const _: () = ();

#[doc(attribute = "automatically_derived")]
//
/// `automatically_derived` 属性用来表明某个 `impl` 块是
/// 由[派生宏][derive macro]（derive macro）自动生成的。它没有直接作用，不过工具和
/// 诊断 lint（编译器和工具做的代码检查，例如 [Clippy]）可以用它来识别这些自动生成的实现。
///
/// 示例：
///
/// ```rust
/// // Given #[derive(Clone)] on struct Example, the derive macro may produce:
/// #[automatically_derived]
/// impl ::core::clone::Clone for Example {
///     fn clone(&self) -> Self { Example }
/// }
/// # struct Example;
/// ```
///
/// 这个属性只能标在 `impl` 块上。
///
/// 因为宏生成的代码会成为调用这个宏的 crate 的源代码的一部分，
/// 所以针对展开后的宏代码的诊断 lint，会在调用方的
/// 工作区（workspace）里报出来（而编译不在本地工作区里的依赖时产生的警告，
/// 会被 Cargo 压掉不显示）。这可能不是想要的结果，所以宏的作者可以用
/// `automatically_derived` 属性来提示工具：这些生成的代码不是
/// 调用方写的（工具也就不该为它显示警告）。
///
/// 例如，下面这个 `impl` 块没有加 `#[automatically_derived]`：
///
/// ```rust
/// // Suppose this impl block is the output of a derive macro
/// impl ::core::cmp::PartialEq for Example {
///     fn eq(&self, other: &Self) -> bool { true }
///     fn ne(&self, other: &Self) -> bool { !(self == other) }
/// }
/// # struct Example;
/// ```
///
/// 在上面的例子中，Clippy 会给出下面这样的警告：
///
/// ```text
/// warning: re-implementing `PartialEq::ne` is unnecessary
///  --> src/lib.rs:7:9
///   |
/// 4 |         fn ne(&self, other: &Self) -> bool { !(self == other) }
///   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
///   |
///   = help: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.98.0/index.html#partialeq_ne_impl
///   = note: `#[warn(clippy::partialeq_ne_impl)]` on by default
/// ```
///
/// 不过，如果把派生宏写成下面这样，让它把 `#[automatically_derived]` 输出到
/// `impl` 块上，那么 Clippy 就不会给出上面那个 `partialeq_ne_impl` lint：
///
/// ```rust
/// // Suppose this impl block is the output of a derive macro
/// #[automatically_derived]
/// impl ::core::cmp::PartialEq for Example {
///     fn eq(&self, other: &Self) -> bool { true }
///     fn ne(&self, other: &Self) -> bool { !(self == other) }
/// }
/// # struct Example;
/// ```
///
/// 相比 [`allow`] 属性，更应该优先使用 `automatically_derived` 属性，
/// 来压掉自动生成的代码里那些不该让用户看到的诊断信息。
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`automatically_derived` 属性][the `automatically_derived` attribute] 的说明。
///
/// [`allow`]: ./attribute.allow.html
/// [derive macro]: ./attr.derive.html
/// [Clippy]: https://github.com/rust-lang/rust-clippy
/// [the `automatically_derived` attribute]: ../reference/attributes/derive.html#the-automatically_derived-attribute
const _: () = ();

#[doc(attribute = "cfg_attr")]
//
/// `cfg_attr` 属性用来有条件地（条件成立时才）给一个项（item，比如函数、结构体这类定义）加上一个或多个属性。
///
/// 示例：
///
/// ```rust
/// // The struct derives `Debug` when the `debug_impls` feature is enabled.
/// #[cfg_attr(feature = "debug_impls", derive(Debug))]
/// struct X;
/// ```
///
/// 想一次加上多个属性，用逗号把它们隔开就行：
///
/// ```rust
/// #[cfg_attr(feature = "nightly", allow(dead_code), deny(unused_variables))]
/// // This function only gets the `allow(dead_code)` and `deny(unused_variables)` attributes when
/// // `feature = "nightly"` is active.
/// fn nightly_only_function() {
///     let x = 42;
/// }
/// ```
///
/// 条件比较复杂时，可以把 `all(...)`、`any(...)` 和 `not(...)` 组合起来用。
///
/// * `all`：给定的条件全部为真（true）时，结果才为真。
/// * `any`：给定的条件中至少有一个为真时，结果为真。
/// * `not`：给定的条件为假时，结果为真。
///
/// ```rust
/// #[cfg_attr(
///     all(feature = "system", feature = "disk"),
///     doc = "These docs only show up if both `system`, and `disk` are enabled.",
/// )]
/// mod my_module {
///     // ...
/// }
/// ```
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`cfg_attr` 属性][the `cfg_attr` attribute] 的说明。
///
/// [`cfg`]: ./attribute.cfg.html
/// [the `cfg_attr` attribute]: ../reference/conditional-compilation.html#the-cfg_attr-attribute
const _: () = ();

#[doc(attribute = "windows_subsystem")]
//
/// `windows_subsystem` 属性用来指定一个 Windows 应用程序使用哪个子系统。
///
/// 示例：
///
/// ```rust
/// #![windows_subsystem = "windows"]
///
/// fn main() {}
/// ```
///
/// 可以接受的值是 "console"（默认）和 "windows"。
///
/// `windows_subsystem` 属性只能用在 crate 根上（也就是 crate 的最顶层）。
///
/// 只有第一次写 `windows_subsystem` 才有效。
///
/// 在非 Windows 的目标平台上，以及非 bin（可执行程序）类型的 crate 上，`windows_subsystem` 属性会被忽略。
/// 如果一个 "console" 进程是从某个已经打开的控制台里启动的，它就会接到那个控制台上；
/// 否则，系统会为它新开一个控制台。
/// 而 "windows" 子系统运行时不会连到任何已有的 "console" 上。
///
/// [Rust 参考手册（Reference）](../reference/runtime.html#the-windows_subsystem-attribute)
const _: () = ();

#[doc(attribute = "recursion_limit")]
//
/// 给编译时的递归（自己调用自己，一层套一层）操作设置最大深度。
///
/// 编译器在执行一些操作时会限制自己递归的深度，因为这些操作如果不限制
/// 就会无限展开下去，比如宏展开和自动解引用（自动穿过引用去找它指向的值）。
/// `recursion_limit` 属性可以调高这个上限。它作用于整个 crate，要写在
/// crate 根（crate 的最顶层）：
///
/// ```
/// #![recursion_limit = "256"]
///
/// // Macros may now expand up to 256 levels deep.
/// ```
///
/// 它的值是一个字符串，里面写着新的上限。默认值是 128。
///
/// 这个上限只影响编译时的递归。它不会改变
/// 递归代码在运行时能递归到多深。
///
/// 当某个编译时操作递归得比上限还深时，编译就会失败。例如，
/// 下面这个宏会不停地展开自己，所以它总会碰到上限：
///
/// ```compile_fail
/// macro_rules! a {
///     () => { a!(); };
/// }
///
/// a!();
/// ```
///
/// 这会产生一个错误，它的帮助信息会提示怎样调高上限：
///
/// ```text
/// error: recursion limit reached while expanding `a!`
///  --> src/main.rs:2:13
///   |
/// 2 |     () => { a!(); };
///   |             ^^^^
/// ...
/// 5 | a!();
///   | ---- in this macro invocation
///   |
///   = help: consider increasing the recursion limit by adding a `#![recursion_limit = "256"]`
///           attribute to your crate
/// ```
///
/// 自动解引用也受到同样的限制：
///
/// ```compile_fail
/// #![recursion_limit = "1"]
///
/// // Error: two recursive steps are needed to auto-dereference `&&&1` to `&u8`.
/// let f = |_: &u8| {};
/// f(&&&1);
/// ```
///
/// 最容易碰到上限的，是嵌套了很多层宏的代码，比如
/// 由 `derive` 宏展开出来的代码，或者嵌套得很深的 `async` 代码。调高上限是安全的，但
/// 数值太大会让编译器花更多时间和内存，而且嵌套很深的代码仍然可能
/// 让编译器自己的栈溢出。调高上限时要一小步一小步地加，而不是
/// 一下子跳到一个很大的数。如果碰到了上限，却找不到明显的原因，
/// 那可能是代码递归得比你原本打算的更深。
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`recursion_limit` 属性][the `recursion_limit` attribute] 的说明。
///
/// [the `recursion_limit` attribute]: ../reference/attributes/limits.html#the-recursion_limit-attribute
const _: () = ();

#[doc(attribute = "collapse_debuginfo")]
//
/// 控制在调试信息（debug info，编译器额外生成的、供调试器使用的位置等信息）里，来自宏定义的代码位置是否
/// 合并成调用处的位置。
///
/// ```
/// #[collapse_debuginfo(yes)]
/// macro_rules! say_hello {
///     () => {
///         println!("hello!");
///     }
/// }
///
/// fn main() {
///     say_hello!();
/// }
/// ```
///
/// 使用调试器时，当你单步走到 `say_hello!()` 宏这里，
/// 调试信息里只会看到这次宏调用，而看不到展开后的代码。
///
/// `#[collapse_debuginfo]` 接受三个选项：
/// - `#[collapse_debuginfo(yes)]` — 在调试信息里合并代码位置。
/// - `#[collapse_debuginfo(no)]` — 不在调试信息里合并代码位置。
/// - `#[collapse_debuginfo(external)]` — 如果宏来自
///   另一个 crate，就在调试信息里合并代码位置。
///
/// `#[collapse_debuginfo]` 只能用在 `macro_rules!` 上，而且只能用一次。
///
/// 默认行为：
/// - 对于用户自己定义的宏，默认是 `external`。
/// - 对内置宏，默认是 `yes`。
///
/// 注意：可以用 [`-C collapse-macro-debuginfo`] 这个命令行选项，同时覆盖
/// 默认行为，以及任何 `#[collapse_debuginfo]` 属性所设置的值。
///
/// 更多信息请看 Rust 参考手册（Reference）里关于 [`collapse_debuginfo` 属性][the `collapse_debuginfo` attribute] 的说明。
///
/// [`-C collapse-macro-debuginfo`]: ../rustc/codegen-options/index.html#collapse-macro-debuginfo
/// [the `collapse_debuginfo` attribute]: ../reference/attributes/debugger.html#the-collapse_debuginfo-attribute
const _: () = ();
