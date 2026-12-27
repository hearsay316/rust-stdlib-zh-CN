#[doc(keyword = "as")]
//
/// 在类型之间转换、给导入的项改名，或者给指向关联项的路径加上限定。
///
/// # <a id="type-casting"></a>类型转换
///
/// `as` 最常见的用途是把基本类型（primitive types，像整数、布尔值这样的内置类型）转换成别的基本类型，但它还有
/// 其他用途，包括把指针（pointer，记着某个内存位置的东西）转换成地址（address，内存位置的编号）、把地址转换成指针，以及把指针转换成
/// 别的指针。
///
/// ```rust
/// let thing1: u8 = 89.0 as u8;
/// assert_eq!('B' as u32, 66);
/// assert_eq!(thing1 as char, 'Y');
/// let thing2: f32 = thing1 as f32 + 10.5;
/// assert_eq!(true as u8 + thing2 as u8, 100);
/// ```
///
/// 一般来说，凡是可以通过标注类型来完成的转换，也都可以用 `as` 来完成，
/// 所以你可以不写 `let x: u32 = 123`，而写 `let x = 123 as u32`（不过注意：那种情况下，写 `let x: u32
/// = 123` 会更好）。但是反过来就不成立了；
/// 显式地使用 `as` 可以多做几种隐式情况下不允许的强制转换（coercion，编译器自动帮你做的类型转换），比如
/// 改变裸指针（raw pointer，不受编译器安全检查保护的指针）的类型，或者把闭包（可以当作值传来传去的函数）转换成裸指针。
///
/// 可以把 `as` 看作 `From` 和 `Into` 的基础：`as` 只能用于基本类型
/// （`u8`、`bool`、`str`、指针等），而 `From` 和 `Into` 还能用于像
/// `String` 或 `Vec` 这样的类型。
///
/// 当目标类型可以被推断出来时，`as` 还可以和占位符 `_` 一起使用。注意，
/// 这样做可能导致类型推断出问题，所以这种代码通常应该写明具体的类型，这样既清楚又稳定。
/// 这种写法在转换指针时最有用，也就是写成 `as *const _` 或
/// `as *mut _`。不过，更推荐用 [`cast`][const-cast] 方法来代替 `as *const _`；
/// 对于 `as *mut _` 也是[如此][mut-cast]：这些方法能让意图更清楚。
///
/// # <a id="renaming-imports"></a>给导入的项改名
///
/// `as` 也用来在 [`use`] 语句和 [`extern crate`][`crate`] 语句里给导入的项改名：
///
/// ```
/// # #[allow(unused_imports)]
/// use std::{mem as memory, net as network};
/// // Now you can use the names `memory` and `network` to refer to `std::mem` and `std::net`.
/// ```
///
/// # <a id="qualifying-paths"></a>给路径加限定
///
/// 你还会发现，对于 `From` 和 `Into`，其实对于所有的 trait（特征）来说，都可以用 `as` 来写出
/// *完全限定路径*（fully qualified path），这是一种用来区分关联项（也就是函数、
/// 常量和类型）的手段。例如，如果你有一个类型，它实现了两个 trait，而这两个 trait 带有名字相同的
/// 方法（例如 `Into::<u32>::into` 和 `Into::<u64>::into`），你就可以写清楚自己要用的是哪一个方法，
/// 写法是 `<MyThing as Into<u32>>::into(my_thing)`[^as-use-from]。这样写相当啰嗦，
/// 不过好在 Rust 的类型推断通常能让你不必这样写，尽管偶尔还是
/// 需要它，尤其是对于返回泛型类型（如 `Into::into`）的方法，或者
/// 不接收 `self` 的方法。它更常出现在宏（macro）里，在那里它能提供必要的
/// 卫生性（hygiene，指宏里用到的名字不会和宏外面同名的东西混在一起）。
///
/// [^as-use-from]: 你大概永远都不该对 `Into` 使用这种写法，而应该写
/// `T::from(my_thing)`。只不过碰巧没有什么能很好展示这种写法的例子，在
/// 标准库里也没有。另外，在写这段文档的时候，编译器往往会建议用完全限定的
/// 路径来修复有歧义的 `Into::into` 调用，所以希望这个例子你看着会觉得眼熟。
///
/// # <a id="further-reading"></a>延伸阅读
///
/// 想进一步了解 `as` 能做什么，请看 Reference（Rust 语言参考手册）里关于[类型转换表达式][type cast expressions]、
/// [给导入的项改名][renaming imported entities]和[给 `extern` crate 改名][renaming `extern` crates]
/// 以及[限定路径][qualified paths]的内容。
///
/// [type cast expressions]: ../reference/expressions/operator-expr.html#type-cast-expressions
/// [renaming imported entities]: https://doc.rust-lang.org/reference/items/use-declarations.html#as-renames
/// [renaming `extern` crates]: https://doc.rust-lang.org/reference/items/extern-crates.html#r-items.extern-crate.as
/// [qualified paths]: ../reference/paths.html#qualified-paths
/// [`crate`]: keyword.crate.html
/// [`use`]: keyword.use.html
/// [const-cast]: pointer::cast
/// [mut-cast]: primitive.pointer.html#method.cast-1
const _: () = ();

#[doc(keyword = "break")]
//
/// 提前退出循环或带标签的代码块。
///
/// 遇到 `break` 时，对应循环的循环体的执行会
/// 立即终止。
///
/// ```rust
/// let mut last = 0;
///
/// for x in 1..100 {
///     if x > 12 {
///         break;
///     }
///     last = x;
/// }
///
/// assert_eq!(last, 12);
/// println!("{last}");
/// ```
///
/// break 表达式通常和包围它的最内层循环对应，也就是离
/// `break` 最近的那个循环；不过也可以用标签（label，给循环起的名字）来指定受影响的是外面哪一层循环。
///
/// ```rust
/// 'outer: for i in 1..=5 {
///     println!("outer iteration (i): {i}");
///
///     '_inner: for j in 1..=200 {
///         println!("    inner iteration (j): {j}");
///         if j >= 3 {
///             // breaks from inner loop, lets outer loop continue.
///             break;
///         }
///         if i >= 2 {
///             // breaks from outer loop, and directly to "Bye".
///             break 'outer;
///         }
///     }
/// }
/// println!("Bye.");
/// ```
///
/// 当和 `loop` 搭配时，break 表达式可以用来从那个循环返回一个值。
/// 这只对 `loop` 有效，对其他任何类型的循环都无效。
/// 如果 `break;` 后面没有写值，它就返回 `()`。
/// 同一个循环里的每个 `break` 都必须返回同一种类型。
///
/// ```rust
/// let (mut a, mut b) = (1, 1);
/// let result = loop {
///     if b > 10 {
///         break b;
///     }
///     let c = a + b;
///     a = b;
///     b = c;
/// };
/// // first number in Fibonacci sequence over 10:
/// assert_eq!(result, 13);
/// println!("{result}");
/// ```
///
/// 也可以从任何*带标签*（labelled，也就是起了名字）的代码块里提前退出，并把值提前返回。
/// 如果 `break;` 没有指定值，它就返回 `()`。
///
/// ```rust
/// let inputs = vec!["Cow", "Cat", "Dog", "Snake", "Cod"];
///
/// let mut results = vec![];
/// for input in inputs {
///     let result = 'filter: {
///         if input.len() > 3 {
///             break 'filter Err("Too long");
///         };
///
///         if !input.contains("C") {
///             break 'filter Err("No Cs");
///         };
///
///         Ok(input.to_uppercase())
///     };
///
///     results.push(result);
/// }
///
/// // [Ok("COW"), Ok("CAT"), Err("No Cs"), Err("Too long"), Ok("COD")]
/// println!("{:?}", results)
/// ```
///
/// 更多细节请查阅 [Rust 参考手册（Reference）里关于 “break 表达式”的部分][Reference on "break expression"]，以及 [参考手册里关于 “break 和 loop values”的部分][Reference on "break and
/// loop values"]。
///
/// [Reference on "break expression"]: ../reference/expressions/loop-expr.html#break-expressions
/// [Reference on "break and loop values"]:
/// ../reference/expressions/loop-expr.html#break-and-loop-values
const _: () = ();

#[doc(keyword = "const")]
//
/// 编译期（程序还在被编译、尚未运行的阶段）常量、编译期代码块、能在编译期算出结果的函数，以及裸指针（raw pointer，编译器不做安全检查的指针）。
///
/// ## <a id="compile-time-constants"></a>编译期常量
///
/// 有时候，程序里很多地方都要用到同一个值，
/// 每次都把它抄一遍会很麻烦。再说，把它做成一个变量、在需要它的函数之间传来传去，
/// 既不总是做得到，也不一定是好办法。在这些情况下，
/// `const` 关键字提供了一个方便的办法，让你不用重复写同样的代码：
///
/// ```rust
/// const THING: u32 = 0xABAD1DEA;
///
/// let foo = 123 + THING;
/// ```
///
/// 常量必须明确写出类型；和 `let` 不同，你不能省略它的类型、
/// 让编译器自己推断出来。任何常量值都可以定义成 `const`，而实际上，
/// 适合放进常量里的东西差不多都在其中（`const fn` 除外）。
/// 举个例子，你不能把 [`File`] 定义成 `const`。
///
/// [`File`]: ../std/fs/struct.File.html
///
/// 常量里唯一允许的生命周期（引用可以使用的时间范围）是 `'static`，它涵盖了 Rust 程序里
/// 其他的所有生命周期。举个例子，如果你想定义一个常量字符串，写出来
/// 会是这个样子：
///
/// ```rust
/// const WORDS: &'static str = "hello rust!";
/// ```
///
/// 多亏了静态生命周期的省略规则（不写出来编译器也会自动补上），你通常不必明确写出 `'static`：
///
/// ```rust
/// const WORDS: &str = "hello convenience!";
/// ```
///
/// `const` 项（item，代码里的一个单元）和 `static` 项看起来非常像，这让人有些搞不清
/// 什么时候该用哪一个。简单地说，常量在用到它的地方都会被内联（直接展开到使用处），
/// 所以用常量就等于把 `const` 的名字直接换成它的
/// 值。而静态变量则指向内存中的同一个位置，所有
/// 访问共用的都是这个位置。这意味着，和常量不同，它们不能有析构函数（销毁值时负责清理的函数），而且在
/// 整个代码库里都是同一个值。
///
/// 常量和静态变量一样，名字应该始终采用 `SCREAMING_SNAKE_CASE`（全大写的蛇形命名：字母全大写，单词之间用下划线隔开）。
///
/// 关于 `const` 的更多细节，请看 [Rust 官方教程（Rust Book）][Rust Book] 或 [Rust 参考手册][Reference]。
///
/// ## <a id="compile-time-blocks"></a>编译期代码块
///
/// `const` 关键字还可以用来定义一段在编译期（程序还没运行时）就求值的代码块。
/// 这很有用：它能保证某些计算在优化（编译器改进代码的过程）开始之前就算完了，同样也保证它们
/// 在程序运行之前算完。更多细节请看 [Rust 参考手册][const-blocks]。
///
/// ## <a id="compile-time-evaluable-functions"></a>可在编译期求值的函数
///
/// `const` 关键字的另一个主要用途是在 `const fn` 里。它把一个函数标记为：
/// 可以在 `const` 或 `static` 项的主体里调用，也可以在数组初始化式里调用（这些场合通常叫做
/// “const 上下文”）。`const fn` 能做的操作是有限制的，
/// 这是为了保证它们能在编译期求值。更多细节请看 [Rust 参考手册][const-eval]，
/// 里面有更详细的说明。
///
/// 把一个 `fn` 改成 `const fn`，对运行时（程序实际运行的时候）使用这个函数没有任何影响。
///
/// ## <a id="raw-pointers"></a>裸指针
///
/// `const` 关键字还会和 `mut` 搭配，用在裸指针里，例如 `*const
/// T` 和 `*mut T`。关于 `const` 在裸指针中的用法，可以在 Rust 文档的[指针原生类型][pointer primitive]部分读到更多内容。
///
/// [pointer primitive]: pointer
/// [Rust Book]: ../book/ch03-01-variables-and-mutability.html#constants
/// [Reference]: ../reference/items/constant-items.html
/// [const-blocks]: ../reference/expressions/block-expr.html#const-blocks
/// [const-eval]: ../reference/const_eval.html
const _: () = ();

#[doc(keyword = "continue")]
//
/// 跳到循环的下一次迭代（下一轮）。
///
/// 遇到 `continue` 时，当前这一轮迭代会立刻结束，控制权交回到
/// 循环的开头，通常是接着进行下一轮迭代。
///
/// ```rust
/// // Printing odd numbers by skipping even ones
/// for number in 1..=10 {
///     if number % 2 == 0 {
///         continue;
///     }
///     println!("{number}");
/// }
/// ```
///
/// 和 `break` 一样，`continue` 通常作用于包着它的最内层循环，不过可以用标签（label，给循环起的名字）
/// 来指定受影响的是哪个循环。
///
/// ```rust
/// // Print Odd numbers under 30 with unit <= 5
/// 'tens: for ten in 0..3 {
///     '_units: for unit in 0..=9 {
///         if unit % 2 == 0 {
///             continue;
///         }
///         if unit > 5 {
///             continue 'tens;
///         }
///         println!("{}", ten * 10 + unit);
///     }
/// }
/// ```
///
/// 更多细节请看 Rust 参考手册里的 [continue 表达式][continue expressions]。
///
/// [continue expressions]: ../reference/expressions/loop-expr.html#continue-expressions
const _: () = ();

#[doc(keyword = "crate")]
//
/// 一个 Rust 二进制程序（可以直接运行的程序）或库。
///
/// `crate` 关键字最主要的用途是作为 `extern crate` 声明的一部分，这种声明用来
/// 指明当前 crate 依赖于另一个不属于当前 crate 的外部 crate。Crate 是
/// Rust 代码的基本编译单元，可以把它看成库或者项目。更多内容
/// 可以在 [Rust 参考手册][Reference] 里读到。
///
/// ```rust ignore
/// extern crate rand;
/// extern crate my_crate as thing;
/// extern crate std; // implicitly added to the root of every Rust project
/// ```
///
/// 可以用 `as` 关键字改变这个 crate 在你的项目里的叫法。如果
/// crate 的名字里带有连字符（-），那么它会被隐式导入（不用你自己写导入语句），名字里的连字符会换成下划线。
///
/// `crate` 还可以和 `pub` 搭配使用，表示它所标注的项（item，函数、结构体这类代码单元）
/// 只对同一个 crate 里的其他成员公开。
///
/// ```rust
/// # #[allow(unused_imports)]
/// pub(crate) use std::io::Error as IoError;
/// pub(crate) enum CoolMarkerType { }
/// pub struct PublicThing {
///     pub(crate) semi_secret_thing: bool,
/// }
/// ```
///
/// `crate` 还用来表示一个模块（一组相关代码）的绝对路径（从 crate 根开始写起的完整路径），这里的 `crate` 指的是
/// 当前 crate 的根。例如，`crate::foo::bar` 指的是名字 `bar`，它位于
/// 模块 `foo` 里；在同一个 crate 的其他任何地方都可以这样写。
///
/// [Reference]: ../reference/items/extern-crates.html
const _: () = ();

#[doc(keyword = "else")]
//
/// 当 [`if`] 的条件算出 [`false`] 时，要计算哪个表达式。
///
/// `else` 表达式是可以省略的。如果没有提供 else 表达式，就认为它的结果是
/// 单元类型 `()`。
///
/// `else` 代码块算出来的类型，必须和 `if` 代码块算出来的类型
/// 相容。
///
/// 从下面的例子可以看出，`else` 后面必须跟着这几样之一：`if`、`if let` 或者一个代码块 `{}`，并且它会
/// 返回那个表达式的值。
///
/// ```rust
/// let result = if true == false {
///     "oh no"
/// } else if "something" == "other thing" {
///     "oh dear"
/// } else if let Some(200) = "blarg".parse::<i32>().ok() {
///     "uh oh"
/// } else {
///     println!("Sneaky side effect.");
///     "phew, nothing's broken"
/// };
/// ```
///
/// 下面是另一个例子，不过这里我们并不打算返回一个表达式：
///
/// ```rust
/// if true == false {
///     println!("oh no");
/// } else if "something" == "other thing" {
///     println!("oh dear");
/// } else if let Some(200) = "blarg".parse::<i32>().ok() {
///     println!("uh oh");
/// } else {
///     println!("phew, nothing's broken");
/// }
/// ```
///
/// 上面这段代码 _仍然_ 是一个表达式，只是它算出来的永远是 `()`。
///
/// 一个 `if` 表达式后面可以跟的 `else` 代码块数量，可能没有上限，
/// 不过如果已经有好几个了，那么改用 [`match`] 表达式也许更好。
///
/// 关于控制流（程序按什么顺序执行代码）的更多内容，请看 [Rust 官方教程（Rust Book）][Rust Book]。
///
/// [Rust Book]: ../book/ch03-05-control-flow.html#handling-multiple-conditions-with-else-if
/// [`match`]: keyword.match.html
/// [`false`]: keyword.false.html
/// [`if`]: keyword.if.html
const _: () = ();

#[doc(keyword = "enum")]
//
/// 一种类型，它的值可以是几种变体（variant，即几种可选的形态）中的任意一种。
///
/// Rust 的枚举（enum）和 C 这类编译型语言里的枚举很相似，但有一些重要的
/// 差别，让枚举的功能强大得多。Rust 所说的枚举，更常见的叫法是
/// [代数数据类型][ADT]，如果你有函数式编程的背景，可能更熟悉这个名字。
/// 重要的一点是，枚举的每个变体都可以带上一些数据。
///
/// ```rust
/// # struct Coord;
/// enum SimpleEnum {
///     FirstVariant,
///     SecondVariant,
///     ThirdVariant,
/// }
///
/// enum Location {
///     Unknown,
///     Anonymous,
///     Known(Coord),
/// }
///
/// enum ComplexEnum {
///     Nothing,
///     Something(u32),
///     LotsOfThings {
///         usual_struct_stuff: bool,
///         blah: String,
///     }
/// }
///
/// enum EmptyEnum { }
/// ```
///
/// 第一个枚举是你在 C 风格语言里常见的那种枚举。第二个
/// 是一个假想的例子，展示用来存放位置信息的东西，其中 `Coord` 可以是
/// 任何你需要的类型，比如一个结构体（struct）。第三个例子展示了
/// 变体可以存放的各种数据：可以什么都不存，可以是一个元组（tuple，把几个值按顺序打包在一起），也可以是类似结构体的变体。
///
/// 要实例化（创建出具体的值）枚举的变体，需要明确写出枚举的名字，把它当作命名空间（名字的分组前缀），
/// 后面再跟上它的一个变体。上面的 `SimpleEnum::SecondVariant` 就是一个例子。
/// 当变体带有数据时，比如 Rust 内置的 [`Option`] 类型，这些数据
/// 会按照类型的描述附加上去，例如 `Option::Some(123)`。类结构体的变体也是这样，
/// 写起来像这样：`ComplexEnum::LotsOfThings { usual_struct_stuff:
/// true, blah: "hello!".to_string(), }`。空枚举和 [`!`] 类似，根本不能被
/// 实例化，主要用来以各种有趣的方式摆弄类型系统。
///
/// 更多信息可以看 [Rust 官方教程（Rust Book）][Rust Book] 或 [Rust 参考手册][Reference]
///
/// [ADT]: https://en.wikipedia.org/wiki/Algebraic_data_type
/// [Rust Book]: ../book/ch06-01-defining-an-enum.html
/// [Reference]: ../reference/items/enumerations.html
const _: () = ();

#[doc(keyword = "extern")]
//
/// 链接或导入外部代码。
///
/// `extern` 关键字在 Rust 中用在两个地方。一是和 [`crate`]
/// 关键字搭配使用，让你的 Rust 代码知道项目里还有哪些其他的 Rust crate，也就是 `extern crate
/// lazy_static;`。另一种用途是在外部函数接口（FFI，让 Rust 调用其他语言写的函数）中。
///
/// 在 FFI 中，`extern` 用在两种不同的场合。第一种是外部（extern）块的形式，
/// 用来声明函数接口，让 Rust 代码可以借此调用外部代码。这种
/// 用法的 `extern` 是不安全的（unsafe），因为我们是在向编译器保证：这些函数声明
/// 都是正确的。如果它们不正确，使用这些项（item，代码里的一个单元）可能导致未定义行为（Rust 不规定会发生什么）。
///
/// ```rust ignore
/// // SAFETY: The function declarations given below are in
/// // line with the header files of `my_c_library`.
/// #[link(name = "my_c_library")]
/// unsafe extern "C" {
///     fn my_c_function(x: i32) -> bool;
/// }
/// ```
///
/// 这段代码在运行时会尝试链接（link，把要用到的外部库接进程序里）`libmy_c_library.so`（在类 Unix 系统上）和
/// `my_c_library.dll`（在 Windows 上），如果找不到可以链接的东西，就会 panic（程序报错并中止）。Rust
/// 代码随后就能像使用其他任何 unsafe 的 Rust 函数一样使用 `my_c_function`。和非 Rust 语言打交道、使用 FFI，
/// 本质上是不安全的，所以人们通常会围绕 C 语言的 API 做一层封装。
///
/// 反过来使用 FFI 的场景，也是通过 `extern` 关键字来实现的：
///
/// ```rust
/// #[unsafe(no_mangle)]
/// pub extern "C" fn callable_from_c(x: i32) -> bool {
///     x % 3 == 0
/// }
/// ```
///
/// 如果把它编译成 dylib（动态库），得到的 .so 文件就可以被 C 语言写的库链接，并且这个
/// 函数可以像来自其他任何库的函数一样使用。
///
/// 关于 FFI 的更多信息，请看 [Rust 官方教程（Rust Book）][Rust book] 或 [Rust 参考手册][Reference]。
///
/// [Rust book]:
/// ../book/ch19-01-unsafe-rust.html#using-extern-functions-to-call-external-code
/// [Reference]: ../reference/items/external-blocks.html
/// [`crate`]: keyword.crate.html
const _: () = ();

#[doc(keyword = "false")]
//
/// 一个 [`prim@bool`] 类型的值，表示逻辑上的 **假**（false）。
///
/// `false` 是 [`true`] 在逻辑上的反面。
///
/// 更多信息请看 [`true`] 的文档。
///
/// [`true`]: keyword.true.html
const _: () = ();

#[doc(keyword = "fn")]
//
/// 一个函数或函数指针。
///
/// 在 Rust 中，函数是执行代码的主要方式。函数块通常就直接叫做函数，它们可以定义在很多不同的地方，
/// 并且可以被加上许多不同的
/// 属性（贴在代码上的标记）和修饰符。
///
/// 只放在模块里、不依附于其他任何东西的独立函数很常见，
/// 但大多数函数最终都会放在 [`impl`] 块里面：要么属于另一个类型本身，
/// 要么是针对那个类型实现某个 trait（规定类型需提供哪些能力的约定）。
///
/// ```rust
/// fn standalone_function() {
///     // code
/// }
///
/// pub fn public_thing(argument: bool) -> String {
///     // code
///     # "".to_string()
/// }
///
/// struct Thing {
///     foo: i32,
/// }
///
/// impl Thing {
///     pub fn new() -> Self {
///         Self {
///             foo: 42,
///         }
///     }
/// }
/// ```
///
/// 除了用 `fn name(arg: type, ..) -> return_type` 这种形式写出固定的类型，
/// 函数还可以声明一列类型参数（可以代入不同类型的占位符），以及这些参数必须满足的
/// trait 约束（要求传入的类型必须具备某种能力）。
///
/// ```rust
/// fn generic_function<T: Clone>(x: T) -> (T, T, T) {
///     (x.clone(), x.clone(), x.clone())
/// }
///
/// fn generic_where<T>(x: T) -> T
///     where T: std::ops::Add<Output = T> + Copy
/// {
///     x + x + x
/// }
/// ```
///
/// 在尖括号里声明 trait 约束，和使用 `where` 子句
/// 在功能上完全一样。每种情况下哪种更好，由程序员自己决定，不过 `where`
/// 在内容长到超过一行时通常更合适。
///
/// 除了可以用 `pub` 设为公开之外，`fn` 还可以加上 [`extern`]，以便用在
/// FFI 中。
///
/// 关于各种类型的函数以及它们的用法，更多信息请看 [Rust 官方教程（Rust Book）][Rust
/// book] 或 [Rust 参考手册][Reference]。
///
/// [`impl`]: keyword.impl.html
/// [`extern`]: keyword.extern.html
/// [Rust book]: ../book/ch03-03-how-functions-work.html
/// [Reference]: ../reference/items/functions.html
const _: () = ();

#[doc(keyword = "for")]
//
/// 用 [`in`] 进行迭代（逐个取出元素），用 [`impl`] 实现 trait（规定类型需提供哪些能力的约定），或者使用[高阶 trait 约束][higher-ranked trait bounds]
/// （`for<'a>`）。
///
/// `for` 关键字会出现在许多语法位置上：
///
/// * `for` 用在 for-in 循环中（见下文）。
/// * `for` 在实现 trait 时使用，例如 `impl Trait for Type`（更多说明见 [`impl`]，
///   那里有相关介绍）。
/// * `for` 也用于[高阶 trait 约束][higher-ranked trait bounds]，例如 `for<'a> &'a T: PartialEq<i32>`。
///
/// for-in 循环，说得更准确些是迭代器（iterator，用来逐个取出元素的东西）循环，只是一层简单的语法糖（意思相同、写起来更简短的写法），它包装了 Rust 中一种常见的
/// 做法：遍历任何实现了 [`IntoIterator`] 的东西，直到
/// `.into_iter()` 返回的迭代器返回 `None` 为止（或者循环体里执行了 `break`）。
///
/// ```rust
/// for i in 0..5 {
///     println!("{}", i * 2);
/// }
///
/// for i in std::iter::repeat(5) {
///     println!("turns out {i} never stops being 5");
///     break; // would loop forever otherwise
/// }
///
/// 'outer: for x in 5..50 {
///     for y in 0..10 {
///         if x == y {
///             break 'outer;
///         }
///     }
/// }
/// ```
///
/// 就像上面的例子所示，`for` 循环（以及其他所有循环）都可以被打上标签，用的是
/// 和生命周期（引用能使用的时间范围）相似的写法（只是看起来像，实际上完全是两回事）。如果给
/// `break` 加上相同的标签，就能跳出带这个标签的循环，这在处理内层循环时很有用。它绝对
/// 不是 goto。
///
/// `for` 循环会展开成下面这样：
///
/// ```rust
/// # fn code() { }
/// # let iterator = 0..2;
/// for loop_variable in iterator {
///     code()
/// }
/// ```
///
/// ```rust
/// # fn code() { }
/// # let iterator = 0..2;
/// {
///     let result = match IntoIterator::into_iter(iterator) {
///         mut iter => loop {
///             match iter.next() {
///                 None => break,
///                 Some(loop_variable) => { code(); },
///             };
///         },
///     };
///     result
/// }
/// ```
///
/// 这里展示的功能的更多细节，可以看 [`IntoIterator`] 的文档。
///
/// 关于 for 循环的更多信息，请看 [Rust 官方教程（Rust Book）][Rust book] 或 [Rust 参考手册][Reference]。
///
/// 另请参阅 [`loop`]、[`while`]。
///
/// [`in`]: keyword.in.html
/// [`impl`]: keyword.impl.html
/// [`loop`]: keyword.loop.html
/// [`while`]: keyword.while.html
/// [higher-ranked trait bounds]: ../reference/trait-bounds.html#higher-ranked-trait-bounds
/// [Rust book]:
/// ../book/ch03-05-control-flow.html#looping-through-a-collection-with-for
/// [Reference]: ../reference/expressions/loop-expr.html#iterator-loops
const _: () = ();

#[doc(keyword = "if")]
//
/// 条件成立时，执行一个代码块。
///
/// `if` 是大多数程序员都熟悉的写法，也是你在代码里
/// 表达逻辑时最常用的方式。不过，和大多数语言不同，`if` 代码块还可以当作表达式来用。
///
/// ```rust
/// # let rude = true;
/// if 1 == 2 {
///     println!("whoops, mathematics broke");
/// } else {
///     println!("everything's fine!");
/// }
///
/// let greeting = if rude {
///     "sup nerd."
/// } else {
///     "hello, friend!"
/// };
///
/// if let Ok(x) = "123".parse::<i32>() {
///     println!("{} double that and you get {}!", greeting, x * 2);
/// }
/// ```
///
/// 上面展示了 `if` 代码块的三种常见形式。第一种是你在许多语言里都能见到的普通形式，
/// 带有一个可选的 `else` 代码块。第二种把 `if` 当作
/// 表达式来用，这只有在所有分支返回同一种类型时才可行。`if` 表达式可以
/// 用在你期望的任何地方。第三种 `if` 代码块是 `if let` 代码块，
/// 它的行为和使用 `match` 表达式很相似：
///
/// ```rust
/// if let Some(x) = Some(123) {
///     // code
///     # let _ = x;
/// } else {
///     // something else
/// }
///
/// match Some(123) {
///     Some(x) => {
///         // code
///         # let _ = x;
///     },
///     _ => {
///         // something else
///     },
/// }
/// ```
///
/// 各种 `if` 表达式都可以按需要混合搭配使用。
///
/// ```rust
/// if true == false {
///     println!("oh no");
/// } else if "something" == "other thing" {
///     println!("oh dear");
/// } else if let Some(200) = "blarg".parse::<i32>().ok() {
///     println!("uh oh");
/// } else {
///     println!("phew, nothing's broken");
/// }
/// ```
///
/// `if` 关键字在 Rust 中还有一处用途，就是作为模式匹配（pattern matching，检查数据长什么样）
/// 本身的一部分，这样就能使用像 `Some(x) if x > 200` 这样的模式。
///
/// 关于 `if` 表达式的更多信息，请看 [Rust 官方教程（Rust Book）][Rust book] 或 [Rust 参考手册][Reference]。
///
/// [Rust book]: ../book/ch03-05-control-flow.html#if-expressions
/// [Reference]: ../reference/expressions/if-expr.html
const _: () = ();

#[doc(keyword = "impl")]
//
/// 为某个类型实现的功能，或者实现了某种功能的类型。
///
/// `impl` 关键字有两种用途：
///  * `impl` 块是一种项（item，函数、结构体这类代码单元），用来为某个类型实现一些功能。
///  * 出现在类型位置上的 `impl Trait` 可以用来指代任何一个实现了名为 `Trait` 的 trait（规定类型需提供哪些能力的约定）的类型。
///
/// # <a id="implementing-functionality-for-a-type"></a>为类型实现功能
///
/// `impl` 关键字主要用于为类型定义实现。固有实现（inherent implementation）是独立的，
/// 而 trait 实现则是用来为类型或者其他
/// trait 实现 trait。
///
/// 一个实现由若干函数和常量的定义组成。定义在
/// `impl` 块里的函数可以是独立的，也就是说调用它时写成 `Vec::new()` 这样的形式。如果这个函数
/// 的第一个参数是 `self`、`&self` 或 `&mut self`，那么它还可以用
/// 方法调用的写法来调用，这是任何面向对象的程序员都熟悉的特性，例如 `vec.len()`。
///
/// ## <a id="inherent-implementations"></a>固有实现
///
/// ```rust
/// struct Example {
///     number: i32,
/// }
///
/// impl Example {
///     fn boo() {
///         println!("boo! Example::boo() was called!");
///     }
///
///     fn answer(&mut self) {
///         self.number += 42;
///     }
///
///     fn get_number(&self) -> i32 {
///         self.number
///     }
/// }
/// ```
///
/// 固有实现定义在哪里关系不大；
/// 只要它所实现的类型在作用域（代码里能直接使用某个名字的范围）内，它的功能也就在作用域内。
///
/// ## <a id="trait-implementations-1"></a>trait 实现
///
/// ```rust
/// struct Example {
///     number: i32,
/// }
///
/// trait Thingy {
///     fn do_thingy(&self);
/// }
///
/// impl Thingy for Example {
///     fn do_thingy(&self) {
///         println!("doing a thing! also, number is {}!", self.number);
///     }
/// }
/// ```
///
/// trait 实现定义在哪里也关系不大；
/// 只要导入（import）它所实现的那个 trait，它的功能就能进入作用域。
///
/// 关于实现的更多信息，请看 [Rust 官方教程（Rust Book）][book1] 或 [Rust 参考手册][Reference]。
///
/// # <a id="designating-a-type-that-implements-some-functionality"></a>指代实现了某种功能的类型
///
/// `impl` 关键字的另一种用途是 `impl Trait` 语法，它可以理解为
/// “实现了 Trait 的任意（或某个）具体类型”。
/// 它可以用作变量声明中的类型，
/// 可以用在[参数位置](https://rust-lang.github.io/rfcs/1951-expand-impl-trait.html)，
/// 也可以用在[返回位置](https://rust-lang.github.io/rfcs/3425-return-position-impl-trait-in-traits.html)。
/// 一个贴切的用例是处理闭包（closure，可以存进变量里、以后再调用的函数），因为闭包的类型是写不出名字的。
///
/// ```rust
/// fn thing_returning_closure() -> impl Fn(i32) -> bool {
///     println!("here's a closure for you!");
///     |x: i32| x % 3 == 0
/// }
/// ```
///
/// 关于 `impl Trait` 语法的更多信息，请看 [Rust 官方教程（Rust Book）][book2]。
///
/// [book1]: ../book/ch05-03-method-syntax.html
/// [Reference]: ../reference/items/implementations.html
/// [book2]: ../book/ch10-02-traits.html#returning-types-that-implement-traits
const _: () = ();

#[doc(keyword = "in")]
//
/// 配合 [`for`] 遍历一系列的值。
///
/// 紧跟在 `in` 后面的表达式必须实现 [`IntoIterator`] trait（规定类型需提供哪些能力的约定）。
///
/// ## <a id="literal-examples"></a>字面示例：
///
///    * `for _ in 1..3 {}` - 遍历一个左闭右开的区间，最大到 3 但不包含 3。
///    * `for _ in 1..=3 {}` - 遍历一个闭区间，一直到 3 并包含 3。
///
/// （更多内容请读[区间模式][range patterns]）
///
/// [`IntoIterator`]: ../book/ch13-04-performance.html
/// [range patterns]: ../reference/patterns.html?highlight=range#range-patterns
/// [`for`]: keyword.for.html
///
/// `in` 的另一种用途是和 `pub` 关键字搭配使用。它让用户可以把一个项（item，代码里的一个单元）声明为
/// 只在给定的作用域（代码里能直接使用某个名字的范围）内可见。
///
/// ## <a id="literal-example"></a>字面示例：
///
///    * `pub(in crate::outer_mod) fn outer_mod_visible_fn() {}` - 这个 fn 在 `outer_mod` 中可见，
///
/// 从 2018 版（edition）开始，`pub(in path)` 里的路径必须以 `crate`、`self` 或
/// `super` 开头。2015 版还可以使用以 `::` 开头的路径，或者从 crate 根开始的模块路径。
///
/// 更多信息请看 [Rust 参考手册][Reference]。
///
/// [Reference]: ../reference/visibility-and-privacy.html#pubin-path-pubcrate-pubsuper-and-pubself
const _: () = ();

#[doc(keyword = "let")]
//
/// 把一个值绑定到变量上。
///
/// `let` 关键字最主要的用途是写在 `let` 语句里，这种语句按照某个模式（pattern，描述数据长什么样的写法）把一组新的
/// 变量引入当前作用域（变量能被使用的代码范围）。
///
/// ```rust
/// # #![allow(unused_assignments)]
/// let thing1: i32 = 100;
/// let thing2 = 200 + thing1;
///
/// let mut changing_thing = true;
/// changing_thing = false;
///
/// let (part1, part2) = ("first", "second");
///
/// struct Example {
///     a: bool,
///     b: u64,
/// }
///
/// let Example { a, b: _ } = Example {
///     a: true,
///     b: 10004,
/// };
/// assert!(a);
/// ```
///
/// 模式最常见的就是单个变量，这表示不会做任何模式匹配，
/// 只是把给出的表达式绑定到这个变量上。除此之外，`let` 绑定里用的模式
/// 可以要多复杂有多复杂，只要这个模式是穷尽的（把所有可能的情况都列全了）就行。想进一步了解模式匹配，请看 [Rust
/// 官方教程（Rust Book）][book1]。模式的类型可以选择在后面
/// 写出来；但如果留空，编译器会在可能的情况下自动推断出来。
///
/// Rust 里的变量默认是不可变的，要让它可变，必须加上 `mut` 关键字。
///
/// 可以用同一个名字定义多个变量，这叫做遮蔽（shadowing，新定义的变量把同名的旧变量挡住了）。除了在遮蔽发生之后
/// 无法再直接访问原来的变量之外，遮蔽不会对它产生任何影响。
/// 它仍然留在作用域里，只有离开作用域时才会被销毁（drop）。
/// 被遮蔽的变量不需要和遮蔽它的变量类型相同。
///
/// ```rust
/// let shadowing_example = true;
/// let shadowing_example = 123.4;
/// let shadowing_example = shadowing_example as u32;
/// let mut shadowing_example = format!("cool! {shadowing_example}");
/// shadowing_example += " something else!"; // not shadowing
/// ```
///
/// `let` 关键字还会用在别的地方，比如和 [`if`] 一起用，写成 `if let`
/// 表达式。如果要匹配的模式并不穷尽，这种写法就很有用，比如用在
/// 枚举上。还有 `while let`，它会用模式匹配到的值来运行循环，直到
/// 这个模式匹配不上为止。
///
/// 关于 `let` 关键字的更多信息，请看 [Rust 官方教程][book2] 或 [Rust 参考手册][Reference]。
///
/// [book1]: ../book/ch06-02-match.html
/// [`if`]: keyword.if.html
/// [book2]: ../book/ch18-01-all-the-places-for-patterns.html#let-statements
/// [Reference]: ../reference/statements.html#let-statements
const _: () = ();

#[doc(keyword = "loop")]
//
/// 无限循环。
///
/// `loop` 用来定义 Rust 中最简单的一种循环。它会一直运行里面的代码，
/// 直到代码执行到 `break` 或者程序退出为止。
///
/// ```rust
/// loop {
///     println!("hello world forever!");
///     # break;
/// }
///
/// let mut i = 1;
/// loop {
///     println!("i is {i}");
///     if i > 100 {
///         break;
///     }
///     i *= 2;
/// }
/// assert_eq!(i, 128);
/// ```
///
/// 和 Rust 里其他几种循环（`while`、`while let`、`for`）不同，用 loop 写的循环可以当作
/// 通过 `break` 返回值的表达式来使用。
///
/// ```rust
/// let mut i = 1;
/// let something = loop {
///     i *= 2;
///     if i > 100 {
///         break i;
///     }
/// };
/// assert_eq!(something, 128);
/// ```
///
/// 同一个循环里的每个 `break` 都必须是同一种类型。如果没有明确给出值，
/// `break;` 就返回 `()`。
///
/// 关于 `loop` 以及一般意义上的循环的更多信息，请看 [Rust 参考手册][Reference]。
///
/// 另请参阅 [`for`]、[`while`]。
///
/// [`for`]: keyword.for.html
/// [`while`]: keyword.while.html
/// [Reference]: ../reference/expressions/loop-expr.html
const _: () = ();

#[doc(keyword = "match")]
//
/// 基于模式匹配的流程控制。
///
/// `match` 可以用来按条件运行代码。每一种可能的情况都必须
/// 处理到（这叫“穷尽”）：要么明确地一条条写出来，要么使用通配符（能匹配任何剩余情况的写法），比如
/// `match` 里的 `_`。由于 `match` 是一个表达式，所以它还能
/// 返回值。
///
/// ```rust
/// let opt: Option<usize> = None;
/// let x = match opt {
///     Some(int) => int,
///     None => 10,
/// };
/// assert_eq!(x, 10);
///
/// let a_number = Some(10);
/// match a_number {
///     Some(x) if x <= 5 => println!("0 to 5 num = {x}"),
///     Some(x @ 6..=10) => println!("6 to 10 num = {x}"),
///     None => panic!(),
///     // all other numbers
///     _ => panic!(),
/// }
/// ```
///
/// `match` 可以用来访问枚举（enum）内部的成员，
/// 并直接使用它们。
///
/// ```rust
/// enum Outer {
///     Double(Option<u8>, Option<String>),
///     Single(Option<u8>),
///     Empty
/// }
///
/// let get_inner = Outer::Double(None, Some(String::new()));
/// match get_inner {
///     Outer::Double(None, Some(st)) => println!("{st}"),
///     Outer::Single(opt) => println!("{opt:?}"),
///     _ => panic!(),
/// }
/// ```
///
/// 关于 `match` 以及匹配的一般信息，请看 [Rust 参考手册][Reference]。
///
/// [Reference]: ../reference/expressions/match-expr.html
const _: () = ();

#[doc(keyword = "mod")]
//
/// 把代码组织成[模块][modules]。
///
/// 用 `mod` 可以创建新的[模块][modules]（把一组代码包在一起的独立单元），把代码封装起来，其他
/// 模块也可以封装进去：
///
/// ```
/// mod foo {
///     mod bar {
///         type MyType = (u8, u8);
///         fn baz() {}
///     }
/// }
/// ```
///
/// 和 [`struct`]、[`enum`] 一样，模块和它里面的内容默认都是私有的，
/// 模块外面的代码访问不到。
///
/// 想进一步了解怎样允许外界访问，请看 [`pub`] 关键字的
/// 文档。
///
/// [`enum`]: keyword.enum.html
/// [`pub`]: keyword.pub.html
/// [`struct`]: keyword.struct.html
/// [modules]: ../reference/items/modules.html
const _: () = ();

#[doc(keyword = "move")]
//
/// 按值捕获[闭包][closure]的环境（闭包里用到的那些外部变量）。
///
/// `move` 会把那些通过引用或可变引用（也就是借用）捕获来的变量，
/// 都变成按值捕获（把值本身拿进来，而不是只是借来用）的变量。
///
/// ```rust
/// let data = vec![1, 2, 3];
/// let closure = move || println!("captured {data:?} by value");
///
/// // data is no longer available, it is owned by the closure
/// ```
///
/// 注意：`move` 闭包仍然可能实现 [`Fn`] 或 [`FnMut`]，
/// 尽管它们是用 `move` 捕获变量的。这是因为一个闭包类型会实现哪些 trait，
/// 取决于这个闭包对捕获到的值*做什么*，
/// 而不是取决于它*怎样*捕获这些值：
///
/// ```rust
/// fn create_fn() -> impl Fn() {
///     let text = "Fn".to_owned();
///     move || println!("This is a: {text}")
/// }
///
/// let fn_plain = create_fn();
/// fn_plain();
/// ```
///
/// 涉及[线程][threads]时，经常会用到 `move`。
///
#[cfg_attr(target_os = "wasi", doc = "```rust,ignore (thread::spawn not supported)")]
#[cfg_attr(not(target_os = "wasi"), doc = "```rust")]
/// let data = vec![1, 2, 3];
///
/// std::thread::spawn(move || {
///     println!("captured {data:?} by value")
/// }).join().unwrap();
///
/// // data was moved to the spawned thread, so we cannot use it here
/// ```
///
/// `move` 也可以写在 async 块的前面。
///
/// ```rust
/// let capture = "hello".to_owned();
/// let block = async move {
///     println!("rust says {capture} from async block");
/// };
/// ```
///
/// 关于 `move` 关键字的更多信息，请看 Rust 官方教程（Rust Book）里讲[闭包][closure]的那一节，
/// 或者讲[线程][threads]的那一节。
///
/// [closure]: ../book/ch13-01-closures.html
/// [threads]: ../book/ch16-01-threads.html#using-move-closures-with-threads
const _: () = ();

#[doc(keyword = "mut")]
//
/// 可变的变量、引用或指针。
///
/// `mut` 可以用在好几种地方。第一种是可变变量，
/// 凡是能把一个值绑定到变量名上的地方，都可以使用它。举几个
/// 例子：
///
/// ```rust
/// // A mutable variable in the parameter list of a function.
/// fn foo(mut x: u8, y: u8) -> u8 {
///     x += y;
///     x
/// }
///
/// // Modifying a mutable variable.
/// # #[allow(unused_assignments)]
/// let mut a = 5;
/// a = 6;
///
/// assert_eq!(foo(3, 4), 7);
/// assert_eq!(a, 6);
/// ```
///
/// 第二种是可变引用。它们可以从 `mut` 变量创建出来，
/// 而且必须是唯一的：其他变量不能同时拥有可变引用，
/// 也不能同时拥有共享引用。
///
/// ```rust
/// // Taking a mutable reference.
/// fn push_two(v: &mut Vec<u8>) {
///     v.push(2);
/// }
///
/// // A mutable reference cannot be taken to a non-mutable variable.
/// let mut v = vec![0, 1];
/// // Passing a mutable reference.
/// push_two(&mut v);
///
/// assert_eq!(v, vec![0, 1, 2]);
/// ```
///
/// ```rust,compile_fail,E0502
/// let mut v = vec![0, 1];
/// let mut_ref_v = &mut v;
/// # #[allow(unused)]
/// let ref_v = &v;
/// mut_ref_v.push(2);
/// ```
///
/// 可变裸指针（直接存地址的指针）的用法和可变引用很像，
/// 不过它多了一种可能：它可能并不指向一个有效的对象。写法是 `*mut Type`。
///
/// 关于可变引用和指针的更多信息，可以在 [Rust 参考手册][Reference] 里找到。
///
/// [Reference]: ../reference/types/pointer.html#mutable-references-mut
const _: () = ();

#[doc(keyword = "pub")]
//
/// 让一个项（item）对其他地方可见。
///
/// `pub` 关键字让任何模块、函数或数据结构都可以从外部模块的内部
/// 访问到。`pub` 关键字也可以用在 `use` 声明里，
/// 从某个命名空间（namespace）里重新导出（原样转手拿出来）一个标识符。
///
/// 关于 `pub` 关键字的更多信息，请看[参考手册][reference]里关于可见性的那一节；
/// 想看一些例子，请看 [Rust by Example]（通过例子学 Rust）。
///
/// [reference]:../reference/visibility-and-privacy.html?highlight=pub#visibility-and-privacy
/// [Rust by Example]:../rust-by-example/mod/visibility.html
const _: () = ();

#[doc(keyword = "ref")]
//
/// 在模式匹配时按引用绑定。
///
/// `ref` 用来说明模式里的绑定：让它们借用值，而不是把值移动过来。
/// 就匹配这件事而言，它**不是**模式的一部分：它不会
/// 影响一个值*是否*能匹配上，只会影响*怎样*匹配。
///
/// 默认情况下，[`match`] 语句会尽可能地把值消费掉（把值移动过来、归自己所有），这有时
/// 会带来问题，比如当你其实并不需要移动并拥有这个值的时候：
///
/// ```compile_fail,E0382
/// let maybe_name = Some(String::from("Alice"));
/// // The variable 'maybe_name' is consumed here ...
/// match maybe_name {
///     Some(n) => println!("Hello, {n}"),
///     _ => println!("Hello, world"),
/// }
/// // ... and is now unavailable.
/// println!("Hello again, {}", maybe_name.unwrap_or("world".into()));
/// ```
///
/// 使用 `ref` 关键字时，值只会被借用，而不会被移动，
/// 所以在 [`match`] 语句之后仍然可以使用它：
///
/// ```
/// let maybe_name = Some(String::from("Alice"));
/// // Using `ref`, the value is borrowed, not moved ...
/// match maybe_name {
///     Some(ref n) => println!("Hello, {n}"),
///     _ => println!("Hello, world"),
/// }
/// // ... so it's available here!
/// println!("Hello again, {}", maybe_name.unwrap_or("world".into()));
/// ```
///
/// # <a id="-vs-ref"></a>`&` 和 `ref` 的区别
///
/// - `&` 表示你的模式想要匹配的是一个指向对象的引用。因此 `&`
/// 是这个模式的一部分：`&Foo` 能匹配到的对象和 `Foo` 不一样。
///
/// - `ref` 表示你想要的是指向解包出来的值的一个引用。它不
/// 参与匹配：`Foo(ref foo)` 能匹配到的对象和 `Foo(foo)` 是一样的。
///
/// 更多信息另请参阅 [Rust 参考手册][Reference]。
///
/// [`match`]: keyword.match.html
/// [Reference]: ../reference/patterns.html#identifier-patterns
const _: () = ();

#[doc(keyword = "return")]
//
/// 从函数返回一个值。
///
/// `return` 标记着函数里一条执行路径（程序可能走的一条路线）的终点：
///
/// ```
/// fn foo() -> i32 {
///     return 3;
/// }
/// assert_eq!(foo(), 3);
/// ```
///
/// 当要返回的值就是函数里的最后一个表达式时，不需要 `return`。
/// 在这种情况下，`;` 要省略：
///
/// ```
/// fn foo() -> i32 {
///     3
/// }
/// assert_eq!(foo(), 3);
/// ```
///
/// `return` 会立即从函数返回（这叫“提前返回”）：
///
/// ```no_run
/// fn main() -> Result<(), &'static str> {
///    let contents = "Hello, world!";
///
///    if contents.contains("impossible!") {
///        return Err("oh no!");
///    }
///
///    if contents.len() > 9000 {
///        return Err("over 9000!");
///    }
///
///    Ok(())
/// }
/// ```
///
/// 在[闭包][closures]和 [`async`] 块里，`return` 是从闭包或者
/// `async` 块的内部返回一个值，而不是从外面的函数返回：
///
/// ```rust
/// fn foo() -> i32 {
///     let closure = || {
///         return 5;
///     };
///
///     let future = async {
///         return 10;
///     };
///
///     return 15;
/// }
///
/// assert_eq!(foo(), 15);
/// ```
///
/// [closures]: ../book/ch13-01-closures.html
/// [`async`]: ../std/keyword.async.html
const _: () = ();

#[doc(keyword = "become")]
//
/// 对函数进行尾调用（tail call）。
///
/// <div class="warning">
///
/// `feature(explicit_tail_calls)` 目前还不完整，可能无法正常工作。
/// </div>
///
/// 尾调用一个函数时，它的栈帧（函数运行时存放自己那份数据的内存块）不会被添加到
/// 栈（按先后顺序叠放这些内存块的地方）上，而是直接把调用者的栈帧替换成被调用者的栈帧。
/// 这意味着，只要调用图（记录谁调用了谁的图）里绕成圈的那些调用路径只用到尾调用，
/// 栈的增长就是有上限的。
///
/// 这在两种情况下有用。一是写函数式风格的代码，因为尾调用能防止递归（函数反复调用自己）
/// 耗尽资源；二是做代码优化，因为尾调用和普通调用相比
/// *可能*开销更小，所以可以像 computed goto（按算出来的地址跳转）那样，
/// 以类似的方式使用尾调用。
///
/// 用 `become` 实现函数式风格的 `fold` 的例子：
///
/// ```ignore-wasm,ignore-powerpc,ignore-powerpc64 (tail-call target feature not enabled by default on wasm, PowerPC tail calls are not implemented in LLVM)
/// #![feature(explicit_tail_calls)]
/// #![expect(incomplete_features)]
///
/// fn fold<T: Copy, S>(slice: &[T], init: S, f: impl Fn(S, T) -> S) -> S {
///     match slice {
///         // without `become`, on big inputs this could easily overflow the
///         // stack. using a tail call guarantees that the stack will not grow unboundedly
///         [first, rest @ ..] => become fold(rest, f(init, *first), f),
///         [] => init,
///     }
/// }
/// ```
///
/// 编译器已经能够做“尾调用优化”（tail call optimization）了，也就是把普通
/// 调用替换成尾调用，不过并不保证一定会这么做。
/// 然而，要进行尾调用优化（TCO），这个调用就必须是函数里最后发生的事情，
/// 并且它的结果要直接从函数返回。这个要求经常被
/// 局部变量的 drop 代码（销毁局部变量时运行的代码）打破，因为这些代码是在算出返回值的表达式之后才运行的：
///
/// ```
/// fn example() {
///     let string = "meow".to_owned();
///     println!("{string}");
///     return help(); // this is *not* the last thing that happens in `example`...
/// }
///
/// // ... because it is desugared to this:
/// fn example_desugared() {
///     let string = "meow".to_owned();
///     println!("{string}");
///     let tmp = help();
///     drop(string);
///     return tmp;
/// }
///
/// fn help() {}
/// ```
///
/// 出于这个原因，`become` 还改变了 drop 的顺序，让局部变量
/// 在求值这个调用*之前*就被 drop 掉。
///
/// 为了保证编译器能够进行尾调用，`become`
/// 目前有下面这些要求：
/// 1. 被调用者和调用者必须有相同的 ABI（编译后的代码如何传递参数和返回值的约定）、相同的参数和相同的返回类型
/// 2. 被调用者和调用者都不能有变长参数（varargs）
/// 3. 调用者不能标上 `#[track_caller]`
///    - 被调用者可以标上 `#[track_caller]`，否则
///      再加上 `#[track_caller]` 就会变成破坏性变更（让原有用法失效的改动）。如果被调用者
///      标了 `#[track_caller]`，那么不保证一定是尾调用。
/// 4. 被调用者和调用者都不能是闭包
///    （除非它被强制转换成了函数指针，也就是指向函数的指针）
///
/// 尾调用一个函数指针是可以的：
///
/// ```ignore-wasm,ignore-powerpc,ignore-powerpc64 (tail-call target feature not enabled by default on wasm, PowerPC tail calls are not implemented in LLVM)
/// #![feature(explicit_tail_calls)]
/// #![expect(incomplete_features)]
///
/// #[derive(Copy, Clone)]
/// enum Inst { Inc, Dec }
///
/// fn dispatch(stream: &[Inst], state: u32) -> u32 {
///     const TABLE: &[fn(&[Inst], u32) -> u32] = &[increment, decrement];
///     match stream {
///         [inst, rest @ ..] => become TABLE[*inst as usize](rest, state),
///         [] => state,
///     }
/// }
///
/// fn increment(stream: &[Inst], state: u32) -> u32 {
///     become dispatch(stream, state + 1)
/// }
///
/// fn decrement(stream: &[Inst], state: u32) -> u32 {
///     become dispatch(stream, state - 1)
/// }
///
/// let program = &[Inst::Inc, Inst::Inc, Inst::Dec, Inst::Inc];
/// assert_eq!(dispatch(program, 0), 2);
/// ```
const _: () = ();

#[doc(keyword = "self")]
//
/// 方法的接收者，或者当前模块。
///
/// `self` 用在两种情况下：引用当前模块，以及标明方法的
/// 接收者（调用方法时，方法作用到的那个对象）。
///
/// 在路径（写明某个东西在哪个模块里的写法）中，`self` 可以用来指代当前模块，
/// 既可以用在 [`use`] 语句里，也可以用在访问某个元素的路径里：
///
/// ```
/// # #![allow(unused_imports)]
/// use std::io::{self, Read};
/// ```
///
/// 在功能上和下面这样写是一样的：
///
/// ```
/// # #![allow(unused_imports)]
/// use std::io;
/// use std::io::Read;
/// ```
///
/// 用 `self` 访问当前模块里的一个元素：
///
/// ```
/// # #![allow(dead_code)]
/// # fn main() {}
/// fn foo() {}
/// fn bar() {
///     self::foo()
/// }
/// ```
///
/// `self` 作为方法当前对象的接收者，让你在大多数情况下可以省略这个参数的
/// 类型。除了这一点特别之处，`self` 的用法和其他
/// 参数基本一样：
///
/// ```
/// struct Foo(i32);
///
/// impl Foo {
///     // No `self`.
///     fn new() -> Self {
///         Self(0)
///     }
///
///     // Consuming `self`.
///     fn consume(self) -> Self {
///         Self(self.0 + 1)
///     }
///
///     // Borrowing `self`.
///     fn borrow(&self) -> &i32 {
///         &self.0
///     }
///
///     // Borrowing `self` mutably.
///     fn borrow_mut(&mut self) -> &mut i32 {
///         &mut self.0
///     }
/// }
///
/// // This method must be called with a `Type::` prefix.
/// let foo = Foo::new();
/// assert_eq!(foo.0, 0);
///
/// // Those two calls produces the same result.
/// let foo = Foo::consume(foo);
/// assert_eq!(foo.0, 1);
/// let foo = foo.consume();
/// assert_eq!(foo.0, 2);
///
/// // Borrowing is handled automatically with the second syntax.
/// let borrow_1 = Foo::borrow(&foo);
/// let borrow_2 = foo.borrow();
/// assert_eq!(borrow_1, borrow_2);
///
/// // Borrowing mutably is handled automatically too with the second syntax.
/// let mut foo = Foo::new();
/// *Foo::borrow_mut(&mut foo) += 1;
/// assert_eq!(foo.0, 1);
/// *foo.borrow_mut() += 1;
/// assert_eq!(foo.0, 2);
/// ```
///
/// 注意，调用 `foo.method()` 时发生的这种自动转换并不限于
/// 上面这些例子。更多信息请看 [Rust 参考手册][Reference]。
///
/// [`use`]: keyword.use.html
/// [Reference]: ../reference/items/associated-items.html#methods
const _: () = ();

// FIXME: Once rustdoc can handle URL conflicts on case insensitive file systems, we can replace
// these two lines with `#[doc(keyword = "Self")]` and update `is_doc_keyword` in
// `CheckAttrVisitor`.
#[doc(alias = "Self")]
#[doc(keyword = "SelfTy")]
//
/// 在 [`trait`] 或 [`impl`] 块里，表示实现这个 trait 的那个类型；在类型定义里，表示
/// 当前正在定义的这个类型。
///
/// 在类型定义里：
///
/// ```
/// # #![allow(dead_code)]
/// struct Node {
///     elem: i32,
///     // `Self` is a `Node` here.
///     next: Option<Box<Self>>,
/// }
/// ```
///
/// 在 [`impl`] 块里：
///
/// ```
/// struct Foo(i32);
///
/// impl Foo {
///     fn new() -> Self {
///         Self(0)
///     }
/// }
///
/// assert_eq!(Foo::new().0, Foo(0).0);
/// ```
///
/// 和 `Self` 搭配使用时，泛型参数是隐式的（不用写出来）：
///
/// ```
/// # #![allow(dead_code)]
/// struct Wrap<T> {
///     elem: T,
/// }
///
/// impl<T> Wrap<T> {
///     fn new(elem: T) -> Self {
///         Self { elem }
///     }
/// }
/// ```
///
/// 在 [`trait`] 定义以及与之对应的 [`impl`] 块里：
///
/// ```
/// trait Example {
///     fn example() -> Self;
/// }
///
/// struct Foo(i32);
///
/// impl Example for Foo {
///     fn example() -> Self {
///         Self(42)
///     }
/// }
///
/// assert_eq!(Foo::example().0, Foo(42).0);
/// ```
///
/// [`impl`]: keyword.impl.html
/// [`trait`]: keyword.trait.html
const _: () = ();

#[doc(keyword = "static")]
//
/// static 项是一个值，它在你的程序运行的整个期间都有效，也就是说它的生命周期
/// （引用可以安全使用的时间范围）是 `'static`。
///
/// 从表面上看，`static` 项和 [`const`] 非常相似：两者都存放
/// 一个值，都要求写明类型，也都只能用
/// 常量函数和常量值来初始化。不过，`static` 项有一个明显不同的地方：
/// 它们代表的是内存中的一个位置。这意味着你可以持有
/// 指向 `static` 项的引用，甚至可能修改它们，这让它们
/// 本质上就是全局变量。
///
/// static 项在程序结束时不会调用 [`drop`]。
///
/// `static` 项有两种：声明时带上
/// [`mut`] 关键字的，和不带的。
///
/// static 项不能被移动：
///
/// ```rust,compile_fail,E0507
/// static VEC: Vec<u32> = vec![];
///
/// fn move_vec(v: Vec<u32>) -> Vec<u32> {
///     v
/// }
///
/// // This line causes an error
/// move_vec(VEC);
/// ```
///
/// # <a id="simple-statics"></a>简单的 `static`
///
/// 访问不带 [`mut`] 的 `static` 项被认为是安全的，但有一些
/// 限制。最值得注意的是，`static` 值的类型需要
/// 实现 [`Sync`] trait，这就排除了内部可变性容器，
/// 比如 [`RefCell`]。更多信息请看 [Rust 参考手册][Reference]。
///
/// ```rust
/// static FOO: [i32; 5] = [1, 2, 3, 4, 5];
///
/// let r1 = &FOO as *const _;
/// let r2 = &FOO as *const _;
/// // With a strictly read-only static, references will have the same address
/// assert_eq!(r1, r2);
/// // A static item can be used just like a variable in many cases
/// println!("{FOO:?}");
/// ```
///
/// # <a id="mutable-statics"></a>可变的 `static`
///
/// 如果一个 `static` 项在声明时带上了 [`mut`] 关键字，程序就
/// 可以修改它。然而，访问可变的 `static` 项可能在很多方面
/// 导致未定义行为（Rust 不规定会发生什么），比如在多线程环境里发生数据竞争（同时访问同一内存，至少一方在写且没有同步）。
/// 因此，对可变 `static` 项的每一次访问
/// 都需要放在 [`unsafe`] 块里。
///
/// 如果做得到，通常更好的做法是使用一个不可变的 `static`，并把它的类型选成内部可变的类型，
/// 比如 [`Mutex`]、[`OnceLock`] 或某个[原子类型][atomic]。
///
/// 尽管不安全，可变的 `static` 项在很多场合下是必不可少的：
/// 可以用它们来表示整个程序共享的全局状态，或者用在
/// [`extern`] 块里，绑定到 C 库中的变量。
///
/// 在 [`extern`] 块里：
///
/// ```rust,no_run
/// # #![allow(dead_code)]
/// unsafe extern "C" {
///     static mut ERROR_MESSAGE: *mut std::os::raw::c_char;
/// }
/// ```
///
/// 可变的 `static` 项和普通的 `static` 项一样，也有一些
/// 适用于它们的限制。更多信息请看 [Rust 参考手册][Reference]。
///
/// [`const`]: keyword.const.html
/// [`extern`]: keyword.extern.html
/// [`mut`]: keyword.mut.html
/// [`unsafe`]: keyword.unsafe.html
/// [`Mutex`]: ../std/sync/struct.Mutex.html
/// [`OnceLock`]: ../std/sync/struct.OnceLock.html
/// [`RefCell`]: cell::RefCell
/// [atomic]: sync::atomic
/// [Reference]: ../reference/items/static-items.html
const _: () = ();

#[doc(keyword = "struct")]
//
/// 由其他类型组合而成的类型。
///
/// Rust 中的结构体有三种：字段有名字的结构体、元组结构体，以及
/// 单元结构体。
///
/// ```rust
/// struct Regular {
///     field1: f32,
///     field2: String,
///     pub field3: bool
/// }
///
/// struct Tuple(u32, String);
///
/// struct Unit;
/// ```
///
/// 普通结构体是最常用的。在它里面定义的每个字段都有一个名字和
/// 一个类型，定义好之后就可以用 `example_struct.field` 这种写法来访问。结构体的
/// 各个字段共用结构体的可变性，所以 `foo.bar = 2;` 只有在 `foo` 可变时才成立。给
/// 字段加上 `pub`，能让其他模块里的代码看到它，
/// 也让它可以被直接访问和修改。
///
/// 元组结构体和普通结构体类似，但它的字段没有名字。它们用起来像
/// 元组，可以通过 `let TupleStruct(x, y) = foo;` 这种写法来解构（把里面的值拆出来）。要访问
/// 单个字段，用的是和普通元组一样的写法，也就是 `foo.0`、`foo.1`，
/// 依此类推，从零开始。
///
/// 单元结构体最常用作标记。它们的大小是零字节，但和空枚举不同的是，它们可以被
/// 实例化，这让它们和单元类型 `()` 同构（本质上是一一对应的）。单元结构体在
/// 你需要给某个东西实现 trait、却不需要在里面存放任何数据时
/// 很有用。
///
/// # <a id="instantiation"></a>实例化
///
/// 实例化（创建出结构体的值）有好几种方式，它们都可以
/// 按需要混着用。新建一个结构体最常见的方式是通过构造方法（专门用来创建值的函数），比如
/// `new()`；但如果它不可用（或者你正在自己写这个构造方法），就要用
/// 结构体字面量语法：
///
/// ```rust
/// # struct Foo { field1: f32, field2: String, etc: bool }
/// let example = Foo {
///     field1: 42.0,
///     field2: "blah".to_string(),
///     etc: true,
/// };
/// ```
///
/// 只有当结构体的所有字段对你都可见时，
/// 才能用结构体字面量语法直接实例化它。
///
/// 为了让写构造方法更方便，Rust 提供了几种简写方式，
/// 其中最常用的是字段初始化简写（Field Init shorthand）。当有一个变量和某个字段
/// 同名时，就可以把 `field: field` 简写成 `field`。下面这个
/// 假想的构造方法例子演示了这一点：
///
/// ```rust
/// struct User {
///     name: String,
///     admin: bool,
/// }
///
/// impl User {
///     pub fn new(name: String) -> Self {
///         Self {
///             name,
///             admin: false,
///         }
///     }
/// }
/// ```
///
/// 创建结构体时还有另一种简写方式，用在你想新建一个结构体，
/// 而它的大部分值都和同类型的一个已有结构体相同的情况，这种方式叫作
/// 结构体更新语法（struct update syntax）：
///
/// ```rust
/// # struct Foo { field1: String, field2: () }
/// # let thing = Foo { field1: "".to_string(), field2: () };
/// let updated_thing = Foo {
///     field1: "a new value".to_string(),
///     ..thing
/// };
/// ```
///
/// 元组结构体的实例化方式和元组本身一样，只是要在前面
/// 加上结构体的名字作为前缀：`Foo(123, false, 0.1)`。
///
/// 空结构体只需要写它的名字就能实例化，不需要别的东西。`let thing =
/// EmptyStruct;`
///
/// # <a id="style-conventions"></a>风格约定
///
/// 结构体总是用 UpperCamelCase（大驼峰式，每个单词的首字母都大写）来命名，几乎没有例外。虽然
/// 结构体字段列表末尾的逗号可以省略，但通常会保留它，这样以后
/// 增删字段会更方便。
///
/// 关于结构体的更多信息，请看 [Rust 官方教程（Rust Book）][book] 或
/// [Rust 参考手册][reference]。
///
/// [`PhantomData`]: marker::PhantomData
/// [book]: ../book/ch05-01-defining-structs.html
/// [reference]: ../reference/items/structs.html
const _: () = ();

#[doc(keyword = "super")]
//
/// 当前[模块][module]的父模块（上一级的模块）。
///
/// ```rust
/// # #![allow(dead_code)]
/// # fn main() {}
/// mod a {
///     pub fn foo() {}
/// }
/// mod b {
///     pub fn foo() {
///         super::a::foo(); // call a's foo function
///     }
/// }
/// ```
///
/// `super` 也可以连着用多次：`super::super::foo`，
/// 相当于沿着模块的层级一级一级往上走。
///
/// 更多信息请看[参考手册][Reference]。
///
/// [module]: ../reference/items/modules.html
/// [Reference]: ../reference/paths.html#super
const _: () = ();

#[doc(keyword = "trait")]
//
/// 一组类型共用的接口（interface，约定这些类型都要能做哪些事）。
///
/// `trait` 就像一种接口，数据类型可以去实现它。当一个类型
/// 实现了某个 trait，就可以不再把它当成具体的类型，而是把它当成那个 trait 来用，办法是用泛型（不写死具体类型、能适用于多种类型的写法），
/// 或者用 trait 对象。
///
/// trait 可以由三种关联项（associated items，定义在 trait 里的成员）组成：
///
/// - 函数和方法
/// - 类型
/// - 常量
///
/// trait 还可以带有额外的类型参数。这些类型参数
/// 以及 trait 本身，都可以用别的 trait 来加以约束。
///
/// trait 可以只起标记的作用（只是给类型贴个标签），或者带有一层别的逻辑含义，
/// 而这层含义并不通过它的条目表现出来。当一个类型实现了这样的
/// trait，它就是在承诺会遵守这个 trait 的约定（contract，双方都同意遵守的规则）。[`Send`] 和 [`Sync`] 是
/// 标准库里两个这样的标记 trait。
///
/// 关于 trait 的更多资料，请看[参考手册][Ref-Traits]。
///
/// # <a id="examples"></a>示例
///
/// trait 要用 `trait` 关键字来声明。类型可以实现它们，
/// 写法是用 [`impl`] `Trait` [`for`] `Type`：
///
/// ```rust
/// trait Zero {
///     const ZERO: Self;
///     fn is_zero(&self) -> bool;
/// }
///
/// impl Zero for i32 {
///     const ZERO: Self = 0;
///
///     fn is_zero(&self) -> bool {
///         *self == Self::ZERO
///     }
/// }
///
/// assert_eq!(i32::ZERO, 0);
/// assert!(i32::ZERO.is_zero());
/// assert!(!4.is_zero());
/// ```
///
/// 带一个关联类型（associated type，由实现 trait 的类型来指定是什么类型）：
///
/// ```rust
/// trait Builder {
///     type Built;
///
///     fn build(&self) -> Self::Built;
/// }
/// ```
///
/// trait 可以是泛型的，可以带约束，也可以不带：
///
/// ```rust
/// trait MaybeFrom<T> {
///     fn maybe_from(value: T) -> Option<Self>
///     where
///         Self: Sized;
/// }
/// ```
///
/// trait 可以建立在别的 trait 的要求之上。在下面
/// 的例子里，`Iterator` 是**父 trait**（supertrait，要实现后者就必须先实现它），`ThreeIterator` 是**子 trait**（subtrait）：
///
/// ```rust
/// trait ThreeIterator: Iterator {
///     fn next_three(&mut self) -> Option<[Self::Item; 3]>;
/// }
/// ```
///
/// trait 可以用在函数里，作为参数的类型：
///
/// ```rust
/// # #![allow(dead_code)]
/// fn debug_iter<I: Iterator>(it: I) where I::Item: std::fmt::Debug {
///     for elem in it {
///         println!("{elem:#?}");
///     }
/// }
///
/// // u8_len_1, u8_len_2 and u8_len_3 are equivalent
///
/// fn u8_len_1(val: impl Into<Vec<u8>>) -> usize {
///     val.into().len()
/// }
///
/// fn u8_len_2<T: Into<Vec<u8>>>(val: T) -> usize {
///     val.into().len()
/// }
///
/// fn u8_len_3<T>(val: T) -> usize
/// where
///     T: Into<Vec<u8>>,
/// {
///     val.into().len()
/// }
/// ```
///
/// 也可以用作返回类型：
///
/// ```rust
/// # #![allow(dead_code)]
/// fn from_zero_to(v: u8) -> impl Iterator<Item = u8> {
///     (0..v).into_iter()
/// }
/// ```
///
/// 在这个位置使用 [`impl`] 关键字，写函数的人
/// 就可以把具体是什么类型藏起来，只当作一个实现细节；这个细节以后可以改，
/// 也不会弄坏使用者的代码。
///
/// # <a id="trait-objects"></a>trait 对象
///
/// *trait 对象*是一个不透明（看不到内部实现）的值，它属于另一个类型，那个类型实现了一组
/// trait。trait 对象会实现指定的全部 trait，还会实现它们的
/// 父 trait（如果有的话）。
///
/// 写法如下：`dyn BaseTrait + AutoTrait1 + ... AutoTraitN`。
/// 只能使用一个 `BaseTrait`，所以下面这样写无法通过编译：
///
/// ```rust,compile_fail,E0225
/// trait A {}
/// trait B {}
///
/// let _: Box<dyn A + B>;
/// ```
///
/// 下面这样也不行，它是一个语法错误：
///
/// ```rust,compile_fail
/// trait A {}
/// trait B {}
///
/// let _: Box<dyn A + dyn B>;
/// ```
///
/// 而下面这样是对的：
///
/// ```rust
/// trait A {}
///
/// let _: Box<dyn A + Send + Sync>;
/// ```
///
/// [参考手册][Ref-Trait-Objects]里有关于 trait 对象的更多信息，
/// 包括它们的限制，以及不同版次（edition，Rust 按年份划分的语言规则版本）之间的差异。
///
/// # <a id="unsafe-traits"></a>unsafe trait
///
/// 有些 trait 实现起来可能不安全。在 trait 的声明前面加上 [`unsafe`] 关键字，
/// 就是用来标出这种情况的：
///
/// ```rust
/// unsafe trait UnsafeTrait {}
///
/// unsafe impl UnsafeTrait for i32 {}
/// ```
///
/// # <a id="differences-between-the-2015-and-2018-editions"></a>2015 版次和 2018 版次的差异
///
/// 在 2015 版次里，trait 方法的参数可以不写模式（pattern，也就是参数名那一部分）：
///
/// ```rust,edition2015
/// # #![allow(anonymous_parameters)]
/// trait Tr {
///     fn f(i32);
/// }
/// ```
///
/// 这种写法在 2018 版次里不再合法。
///
/// [`for`]: keyword.for.html
/// [`impl`]: keyword.impl.html
/// [`unsafe`]: keyword.unsafe.html
/// [Ref-Traits]: ../reference/items/traits.html
/// [Ref-Trait-Objects]: ../reference/types/trait-object.html
const _: () = ();

#[doc(keyword = "true")]
//
/// 一个类型为 [`prim@bool`] 的值，表示逻辑上的 **true**。
///
/// 在逻辑上，`true` 并不等于 [`false`]。
///
/// ## <a id="control-structures-that-check-for-true"></a>会检查条件是否为 **true** 的控制结构
///
/// Rust 有好几种控制结构（决定程序执行顺序的写法）会检查某个 `bool` 条件，看它算出来是不是 **true**。
///
///   * [`if`] 表达式里的条件必须是 `bool` 类型。
///     只要这个条件算出来是 **true**，`if` 表达式就取
///     第一个代码块的值。不过，如果条件算出来
///     是 `false`，那么如果写了 `else` 块，这个表达式就取它的值。
///
///   * [`while`] 是另一种要求条件为 `bool` 类型的控制流结构。
///     只要条件算出来一直是 **true**，`while` 循环就会不停地
///     执行跟它配套的代码块。
///
///   * [`match`] 的分支可以带上守卫（guard，额外附加的条件）。
///
/// [`if`]: keyword.if.html
/// [`while`]: keyword.while.html
/// [`match`]: ../reference/expressions/match-expr.html#match-guards
/// [`false`]: keyword.false.html
const _: () = ();

#[doc(keyword = "type")]
//
/// 给已有的类型起一个[别名][alias]。
///
/// 写法是 `type Name = ExistingType;`。
///
/// # <a id="examples"></a>示例
///
/// `type` 并**不会**创造出一个新类型：
///
/// ```rust
/// type Meters = u32;
/// type Kilograms = u32;
///
/// let m: Meters = 3;
/// let k: Kilograms = 3;
///
/// assert_eq!(m, k);
/// ```
///
/// 类型别名可以是泛型的：
///
/// ```rust
/// # use std::sync::{Arc, Mutex};
/// type ArcMutex<T> = Arc<Mutex<T>>;
/// ```
///
/// 在 trait 里，`type` 用来声明[关联类型][associated type]：
///
/// ```rust
/// trait Iterator {
///     // associated type declaration
///     type Item;
///     fn next(&mut self) -> Option<Self::Item>;
/// }
///
/// struct Once<T>(Option<T>);
///
/// impl<T> Iterator for Once<T> {
///     // associated type definition
///     type Item = T;
///     fn next(&mut self) -> Option<Self::Item> {
///         self.0.take()
///     }
/// }
/// ```
///
/// [`trait`]: keyword.trait.html
/// [associated type]: ../reference/items/associated-items.html#associated-types
/// [alias]: ../reference/items/type-aliases.html
const _: () = ();

#[doc(keyword = "unsafe")]
//
/// [内存安全][memory safety]无法由类型
/// 系统验证的代码或接口。
///
/// `unsafe` 关键字有两种用途：
/// - 用来声明存在一些编译器无法检查的约定（contract，双方都同意遵守的规则），
/// - 也用来声明程序员已经检查过，这些约定都得到了遵守。
///
/// 通常，每个 `unsafe` 要么属于第一种，要么属于第二种：`unsafe fn` 和 `unsafe trait`
/// 声明存在一个 unsafe 约定；`unsafe {}` 和 `unsafe impl` 声明的是
/// 某个 unsafe 约定（它必定在别处已经声明过）正在被遵守。
///
/// 不过，从历史上看，这两种用途并不互斥：`unsafe fn` 的函数体
/// 在旧的版次（edition，Rust 按年份划分的语言规则版本）里会被当成一个 unsafe 块，这意味着这里的 `unsafe` 既声明了
/// 调用当前函数所需满足的约定，又声明了这个函数里
/// 各个 unsafe 操作的约定都得到了遵守。`unsafe_op_in_unsafe_fn` 这条 lint（编译器用来检查代码、发现问题就发出警告的规则）可以
/// 开启，用来改变这种情况，让 `unsafe fn` 只扮演前一种角色。这条 lint 从 2024 版次起
/// 就默认开启了。
///
/// # <a id="unsafe-abilities"></a>unsafe 的能力
///
/// **不管怎样，安全的 Rust 代码（Safe Rust）都不可能导致未定义行为（Undefined Behavior，Rust 不规定会发生什么）**。这种性质
/// 被称为[健全性][soundness]：一个类型正确的程序，实际上确实具备我们想要的
/// 性质。关于这个话题，[Nomicon][nomicon-soundness] 里有
/// 更详细的解释。
///
/// 为了保证健全性，Safe Rust 受到了足够的限制，使它可以
/// 被自动检查。不过，有时候确实需要写一些代码，
/// 这些代码是对的，但它们为什么对，道理太巧妙，编译器
/// 理解不了。遇到这种情况，就需要用 Unsafe Rust（用到 unsafe 的那部分 Rust）了。
///
/// 下面是 Unsafe Rust 在 Safe Rust 之外额外具备的能力：
///
/// - 对[裸指针][raw pointers]进行解引用（顺着指针取出它指向的值）
/// - 实现 `unsafe` 的 [`trait`]
/// - 调用 `unsafe` 函数
/// - 修改 [`static`] 变量（包括 [`extern`] 里的那些）
/// - 访问 [`union`] 的字段
///
/// 不过，多出来的能力也带来了多出来的责任：现在得由
/// 你来保证健全性。`unsafe` 关键字能帮上忙：它会清楚地标出
/// 那些需要为这件事操心的代码片段。
///
/// ## <a id="the-different-meanings-of-unsafe"></a>`unsafe` 的几种不同含义
///
/// 并不是所有 `unsafe` 的用法都是一个意思：有的是用来标明，存在
/// 一个必须由程序员检查的约定；有的则是在说“我已经检查过
/// 这个约定了，放心去做吧”。下面这个
/// [Rust Internals 论坛上的讨论][discussion on Rust Internals]对此有更深入的解释，不过
/// 这里先概括一下要点：
///
/// - `unsafe fn`：调用这个函数，就意味着要遵守一个
/// 编译器无法强制执行的约定。
/// - `unsafe trait`：实现这个 [`trait`]，就意味着要遵守一个
/// 编译器无法强制执行的约定。
/// - `unsafe {}`：调用这个块里的操作所需的约定，
/// 程序员已经检查过了，并保证会得到遵守。
/// - `unsafe impl`：实现这个 trait 所需的约定，
/// 程序员已经检查过了，并保证会得到遵守。
///
/// 在旧的版次里，`unsafe fn` 还相当于给函数内部的代码外面套了一个 `unsafe {}` 块。
/// 这意味着，它不只是给调用者的一个信号，还做出了承诺：
/// 函数里各个操作的前置条件（precondition，调用前必须满足的条件）都已满足。把这两种含义混在一起可能
/// 让人糊涂，所以引入了 `unsafe_op_in_unsafe_fn` 这条 lint，并且默认启用，
/// 从 2024 版次起开始这样，目的是警告这种做法，并要求即使在 `unsafe
/// fn` 里也要写出明确的 unsafe 块。
///
/// 更多信息请看 [Rustonomicon] 和[参考手册][Reference]。
///
/// # <a id="examples"></a>示例
///
/// ## <a id="marking-elements-as-unsafe"></a>把元素标记为 `unsafe`
///
/// `unsafe` 可以用在函数上。注意，声明在
/// [`extern`] 块里的函数和静态变量，不用写也会自动被标成 `unsafe`（但声明成
/// `extern "something" fn ...` 的函数不算）。可变静态变量不管声明在哪里，都是 unsafe 的，
/// 方法也可以声明成 `unsafe`：
///
/// ```rust
/// # #![allow(dead_code)]
/// static mut FOO: &str = "hello";
///
/// unsafe fn unsafe_fn() {}
///
/// unsafe extern "C" {
///     fn unsafe_extern_fn();
///     static BAR: *mut u32;
/// }
///
/// trait SafeTraitWithUnsafeMethod {
///     unsafe fn unsafe_method(&self);
/// }
///
/// struct S;
///
/// impl S {
///     unsafe fn unsafe_method_on_struct() {}
/// }
/// ```
///
/// trait 也可以声明成 `unsafe`：
///
/// ```rust
/// unsafe trait UnsafeTrait {}
/// ```
///
/// 由于 `unsafe fn` 和 `unsafe trait` 表明存在一个安全
/// 方面的约定，而编译器无法强制执行它，所以把约定写进文档就很重要。
/// 标准库里有很多这样的例子，比如下面这段，它摘自
/// [`Vec::set_len`]。其中的 `# Safety` 一节解释了
/// 要安全地调用这个函数必须满足的约定。
///
/// ```rust,ignore (stub-to-show-doc-example)
/// /// Forces the length of the vector to `new_len`.
/// ///
/// /// This is a low-level operation that maintains none of the normal
/// /// invariants of the type. Normally changing the length of a vector
/// /// is done using one of the safe operations instead, such as
/// /// `truncate`, `resize`, `extend`, or `clear`.
/// ///
/// /// # Safety
/// ///
/// /// - `new_len` must be less than or equal to `capacity()`.
/// /// - The elements at `old_len..new_len` must be initialized.
/// pub unsafe fn set_len(&mut self, new_len: usize)
/// ```
///
/// ## <a id="using-unsafe--blocks-and-impls"></a>使用 `unsafe {}` 块和 `impl`
///
/// 执行 `unsafe` 操作需要一个 `unsafe {}` 块：
///
/// ```rust
/// # #![allow(dead_code)]
/// #![deny(unsafe_op_in_unsafe_fn)]
///
/// /// Dereference the given pointer.
/// ///
/// /// # Safety
/// ///
/// /// `ptr` must be aligned and must not be dangling.
/// unsafe fn deref_unchecked(ptr: *const i32) -> i32 {
///     // SAFETY: the caller is required to ensure that `ptr` is aligned and dereferenceable.
///     unsafe { *ptr }
/// }
///
/// let a = 3;
/// let b = &a as *const _;
/// // SAFETY: `a` has not been dropped and references are always aligned,
/// // so `b` is a valid address.
/// unsafe { assert_eq!(*b, deref_unchecked(b)); };
/// ```
///
/// ## <a id="unsafe-and-traits"></a>`unsafe` 与 trait
///
/// `unsafe` 和 trait 结合起来的效果可能会让人意外，所以我们来对比一下
/// 两种组合：`unsafe trait` 里的安全 `fn`，以及安全 trait 里的 `unsafe fn`，我们要用两个
/// 例子来说明：
///
/// ```rust
/// /// # Safety
/// ///
/// /// `make_even` must return an even number.
/// unsafe trait MakeEven {
///     fn make_even(&self) -> i32;
/// }
///
/// // SAFETY: Our `make_even` always returns something even.
/// unsafe impl MakeEven for i32 {
///     fn make_even(&self) -> i32 {
///         self << 1
///     }
/// }
///
/// fn use_make_even(x: impl MakeEven) {
///     if x.make_even() % 2 == 1 {
///         // SAFETY: this can never happen, because all `MakeEven` implementations
///         // ensure that `make_even` returns something even.
///         unsafe { std::hint::unreachable_unchecked() };
///     }
/// }
/// ```
///
/// 注意看，这个 trait 的安全约定是如何由实现来遵守的，而实现又用它来
/// 满足 unsafe 函数 `unreachable_unchecked` 的安全约定，这个函数是由
/// `use_make_even` 调用的。`make_even` 本身是一个安全函数，因为它的*调用者*不必
/// 为任何约定操心，只有 `MakeEven` 的*实现*才需要去遵守某个
/// 约定。`use_make_even` 是安全的，因为它可以依赖 `MakeEven` 的实现
/// 所做的承诺，来满足它调用的那个 `unsafe fn unreachable_unchecked` 的安全约定。
///
/// 在普通的安全 `trait` 里也可以有 `unsafe fn`：
///
/// ```rust
/// #![deny(unsafe_op_in_unsafe_fn)]
///
/// trait Indexable {
///     const LEN: usize;
///
///     /// # Safety
///     ///
///     /// The caller must ensure that `idx < LEN`.
///     unsafe fn idx_unchecked(&self, idx: usize) -> i32;
/// }
///
/// // The implementation for `i32` doesn't need to do any contract reasoning.
/// impl Indexable for i32 {
///     const LEN: usize = 1;
///
///     /// See `Indexable` for the safety contract.
///     unsafe fn idx_unchecked(&self, idx: usize) -> i32 {
///         debug_assert_eq!(idx, 0);
///         *self
///     }
/// }
///
/// // The implementation for arrays exploits the function contract to
/// // make use of `get_unchecked` on slices and avoid a run-time check.
/// impl Indexable for [i32; 42] {
///     const LEN: usize = 42;
///
///     /// See `Indexable` for the safety contract.
///     unsafe fn idx_unchecked(&self, idx: usize) -> i32 {
///         // SAFETY: As per this trait's documentation, the caller ensures
///         // that `idx < 42`.
///         unsafe { *self.get_unchecked(idx) }
///     }
/// }
///
/// // The implementation for the never type declares a length of 0,
/// // which means `idx_unchecked` can never be called.
/// impl Indexable for ! {
///     const LEN: usize = 0;
///
///     /// See `Indexable` for the safety contract.
///     unsafe fn idx_unchecked(&self, idx: usize) -> i32 {
///         // SAFETY: As per this trait's documentation, the caller ensures
///         // that `idx < 0`, which is impossible, so this is dead code.
///         unsafe { std::hint::unreachable_unchecked() }
///     }
/// }
///
/// fn use_indexable<I: Indexable>(x: I, idx: usize) -> i32 {
///     if idx < I::LEN {
///         // SAFETY: We have checked that `idx < I::LEN`.
///         unsafe { x.idx_unchecked(idx) }
///     } else {
///         panic!("index out-of-bounds")
///     }
/// }
/// ```
///
/// 这一次，`use_indexable` 是安全的，因为它用一次运行时检查履行了
/// `idx_unchecked` 的安全约定。实现 `Indexable` 也是安全的，因为在编写
/// `idx_unchecked` 时，我们不用担心：需要履行证明义务（proof obligation，必须证明条件已经满足的责任）的是我们的*调用者*，
/// （就像 `use_indexable` 所做的那样），而 `get_unchecked` 的*实现*没有证明义务
/// 需要应付。当然，实现也可以选择调用别的 unsafe 操作，那样的话，
/// 它就需要一个 `unsafe` *块*，用来表明它履行了所调用的那些操作的
/// 证明义务。为了这个目的，它可以利用所有调用者都必须遵守的那个约定，也就是
/// `idx < LEN` 这个事实。
///
/// 注意，和普通的 `unsafe fn` 不同，trait 实现里的 `unsafe fn` 不能
/// 随便挑一个安全约定！它*必须*使用这个 trait 所定义的安全约定，
/// （或者一个前置条件更宽松的约定）。
///
/// 用正式一点的话来说，trait 里的 `unsafe fn` 是一个带有*前置条件*的函数，这些条件超出了
/// 参数类型所表达的范围（比如 `idx < LEN`）；而 `unsafe trait` 可以声明，
/// 它的某些函数带有*后置条件*（postcondition，函数返回后保证成立的条件），超出了返回类型所表达的范围
/// （比如返回一个偶数）。如果一个 trait 需要一个既带额外前置条件、
/// 又带额外后置条件的函数，那它就需要 `unsafe trait` 里的 `unsafe fn`。
///
/// [`extern`]: keyword.extern.html
/// [`trait`]: keyword.trait.html
/// [`static`]: keyword.static.html
/// [`union`]: keyword.union.html
/// [`impl`]: keyword.impl.html
/// [`Vec::set_len`]: ../std/vec/struct.Vec.html#method.set_len
/// [raw pointers]: ../reference/types/pointer.html
/// [memory safety]: ../book/ch19-01-unsafe-rust.html
/// [Rustonomicon]: ../nomicon/index.html
/// [nomicon-soundness]: ../nomicon/safe-unsafe-meaning.html
/// [soundness]: https://rust-lang.github.io/unsafe-code-guidelines/glossary.html#soundness-of-code--of-a-library
/// [Reference]: ../reference/unsafety.html
/// [discussion on Rust Internals]: https://internals.rust-lang.org/t/what-does-unsafe-mean/6696
const _: () = ();

#[doc(keyword = "use")]
//
/// 从其他 crate（Rust 代码包）或模块导入条目，或者给条目改名，按更顺手的克隆规则来使用值，
/// 或者用 `use<..>` 指定精确捕获。
///
/// ## <a id="importing-items"></a>导入条目
///
/// `use` 关键字用来缩短路径，让你引用模块里的某个条目时少写一些。
/// 这个关键字可以出现在模块里、代码块里，甚至函数里，通常写在最上面。
///
/// 这个关键字最基本的用法是 `use path::to::item;`，
/// 不过它还支持不少方便的简写：
///
///   * 一次性绑定（binding，给条目起个名字，之后用这个名字来指它）一串有共同前缀的路径，
///     用的是类似通配符（glob）的花括号写法 `use a::b::{c, d, e::f, g::h::i};`
///   * 一次性绑定一串有共同前缀的路径，连同它们共同的父模块，
///     用的是 [`self`] 关键字，比如 `use a::b::{self, c, d::e};`
///   * 把目标名字重新绑定成一个新的本地名字，写法是 `use p::q::r as x;`。
///     它还可以和上面两种写法合用：`use a::b::{self as ab, c as abc}`。
///   * 绑定匹配某个给定前缀的所有路径，
///     用的是星号通配符写法 `use a::b::*;`。
///   * 把前面这些写法成组地嵌套多层，
///     比如 `use a::b::{self as ab, c, d::{*, e::f}};`
///   * 配合可见性修饰符（visibility modifier，控制谁能看到这个条目的标记）来重新导出（原样转手拿出来），比如 `pub use a::b;`
///   * 用 `_` 来导入，这样只导入某个 trait 的方法，而不把它绑定到一个名字上
///     （比如是为了避免名字冲突）：`use ::std::io::Read as _;`。
///
/// 支持使用 [`crate`]、[`super`] 或 [`self`] 这样的路径限定词：`use crate::a::b;`。
///
/// 注意，对某个类型使用通配符 `*` 时，并不会导入它的方法（不过
/// 对于 `enum`，它导入的是各个变体（variant，枚举里的每个选项），就像下面的例子那样）。
///
/// ```compile_fail,edition2018
/// enum ExampleEnum {
///     VariantA,
///     VariantB,
/// }
///
/// impl ExampleEnum {
///     fn new() -> Self {
///         Self::VariantA
///     }
/// }
///
/// use ExampleEnum::*;
///
/// // Compiles.
/// let _ = VariantA;
///
/// // Does not compile!
/// let n = new();
/// ```
///
/// 关于 `use` 以及路径的更多信息，请看[参考手册][ref-use-decls]。
///
/// 2015 版次（edition，Rust 按年份划分的语言规则版本）和 2018 版次在路径和 `use` 关键字上的差异，
/// 也可以在[参考手册][ref-use-decls]里找到。
///
/// ## <a id="precise-capturing"></a>精确捕获
///
/// `use<..>` 这种写法用在某些 `impl Trait` 约束（bound，对类型提出的限制）里，用来控制哪些泛型
/// 参数会被捕获。这一点对位于返回位置的 `impl Trait`（RPIT）类型很重要，
/// 因为它通过控制哪些泛型参数可以用在
/// 隐藏类型里，来影响借用检查（borrow check，编译器检查引用用得是否合法的步骤）。
///
/// 比如，下面这个函数演示了不做精确捕获时会出的错误，这是在
/// Rust 2021 及更早的版次里的情况：
///
/// ```rust,compile_fail,edition2021
/// fn f(x: &()) -> impl Sized { x }
/// ```
///
/// 用 `use<'_>` 来做精确捕获，就能解决这个问题：
///
/// ```rust
/// fn f(x: &()) -> impl Sized + use<'_> { x }
/// ```
///
/// 这种写法指定了要捕获那个被省略的生命周期（lifetime，引用保持有效的那段时间），这样它就可以
/// 在隐藏类型里使用。
///
/// 在 Rust 2024 里，不透明类型（opaque type，只告诉你它实现了哪些 trait、不告诉你具体是什么类型）会自动捕获作用域内的所有生命周期参数。
/// `use<..>` 这种写法是退出这个默认行为的一种重要方式。
///
/// 关于精确捕获的更多细节，请看[参考手册][ref-impl-trait]。
///
/// ## <a id="ergonomic-clones"></a>更顺手的克隆
///
/// 使用一个值：如果这个值实现了 `Copy`，就复制它的内容；如果这个值
/// 实现了 `UseCloned`，就克隆它的内容；否则就把它移动过去。
///
/// [`crate`]: keyword.crate.html
/// [`self`]: keyword.self.html
/// [`super`]: keyword.super.html
/// [ref-use-decls]: ../reference/items/use-declarations.html
/// [ref-impl-trait]: ../reference/types/impl-trait.html
const _: () = ();

#[doc(keyword = "where")]
//
/// 添加使用某个条目时必须满足的约束。
///
/// `where` 让你可以对生命周期（lifetime，引用保持有效的那段时间）参数和泛型参数指定约束。
/// 引入 `where` 的那份 [RFC]（提案文档，向 Rust 提出改动建议的设计文件）里，有关于这个
/// 关键字的详细信息。
///
/// # <a id="examples"></a>示例
///
/// `where` 可以用来写跟 trait 有关的约束：
///
/// ```rust
/// fn new<T: Default>() -> T {
///     T::default()
/// }
///
/// fn new_where<T>() -> T
/// where
///     T: Default,
/// {
///     T::default()
/// }
///
/// assert_eq!(0.0, new());
/// assert_eq!(0.0, new_where());
///
/// assert_eq!(0, new());
/// assert_eq!(0, new_where());
/// ```
///
/// `where` 也可以用于生命周期。
///
/// 这样写能编译通过，是因为 `longer` 比 `shorter` 活得更久，于是约束条件
/// 得到了满足：
///
/// ```rust
/// fn select<'short, 'long>(s1: &'short str, s2: &'long str, second: bool) -> &'short str
/// where
///     'long: 'short,
/// {
///     if second { s2 } else { s1 }
/// }
///
/// let outer = String::from("Long living ref");
/// let longer = &outer;
/// {
///     let inner = String::from("Short living ref");
///     let shorter = &inner;
///
///     assert_eq!(select(shorter, longer, false), shorter);
///     assert_eq!(select(shorter, longer, true), longer);
/// }
/// ```
///
/// 另一方面，下面这段代码编译不过，因为它缺少 `where 'b: 'a` 这个子句：
/// 也就是说，并不能确定 `'b` 这个生命周期至少和 `'a` 活得一样久，
/// 这就意味着，这个函数没法保证它每次返回的都是有效的引用：
///
/// ```rust,compile_fail
/// fn select<'a, 'b>(s1: &'a str, s2: &'b str, second: bool) -> &'a str
/// {
///     if second { s2 } else { s1 }
/// }
/// ```
///
/// `where` 还可以用来表达更复杂的约束，这些约束没法
/// 用 `<T: Trait>` 这种写法写出来：
///
/// ```rust
/// fn first_or_default<I>(mut i: I) -> I::Item
/// where
///     I: Iterator,
///     I::Item: Default,
/// {
///     i.next().unwrap_or_else(I::Item::default)
/// }
///
/// assert_eq!(first_or_default([1, 2, 3].into_iter()), 1);
/// assert_eq!(first_or_default(Vec::<i32>::new().into_iter()), 0);
/// ```
///
/// 只要是能用泛型参数和生命周期参数的地方，就都能用 `where`，
/// 标准库里的 [`Cow`](../std/borrow/enum.Cow.html) 类型就是一个例子，
/// 它的定义是这样的：
///
/// ```rust
/// # #![allow(dead_code)]
/// pub enum Cow<'a, B>
/// where
///     B: ToOwned + ?Sized,
/// {
///     Borrowed(&'a B),
///     Owned(<B as ToOwned>::Owned),
/// }
/// ```
///
/// [RFC]: https://rust-lang.github.io/rfcs/0135-where.html
const _: () = ();

#[doc(keyword = "while")]
//
/// 只要条件一直成立，就不断循环。
///
/// `while` 表达式用来写谓词循环（按条件的判断结果决定要不要继续的循环）。`while` 表达式会先求出条件表达式的值，
/// 再运行循环体：如果条件表达式的值是
/// `true`，就运行循环体，否则就退出循环。
///
/// ```rust
/// let mut counter = 0;
///
/// while counter < 10 {
///     println!("{counter}");
///     counter += 1;
/// }
/// ```
///
/// 和 [`for`] 表达式一样，我们可以使用 `break` 和 `continue`。`while` 表达式
/// 不能带着一个值跳出循环，而且它的值永远是 `()`，这一点和 [`loop`] 不同。
///
/// ```rust
/// let mut i = 1;
///
/// while i < 100 {
///     i *= 2;
///     if i == 64 {
///         break; // Exit when `i` is 64.
///     }
/// }
/// ```
///
/// 就像 `if` 表达式有一个做模式匹配（检查数据的形状是否对得上）的版本 `if let`，`while`
/// 表达式也有，就是 `while let`。`while let` 表达式会用模式去匹配一个
/// 表达式，如果模式匹配成功，就运行循环体，否则就退出循环。
/// 和在 `while` 里一样，我们在 `while let` 表达式里也可以用 `break` 和 `continue`。
///
/// ```rust
/// let mut counter = Some(0);
///
/// while let Some(i) = counter {
///     if i == 10 {
///         counter = None;
///     } else {
///         println!("{i}");
///         counter = Some (i + 1);
///     }
/// }
/// ```
///
/// 想进一步了解 `while` 以及各种循环，请参阅[参考文档][reference]。
///
/// 另请参阅 [`for`]、[`loop`]。
///
/// [`for`]: keyword.for.html
/// [`loop`]: keyword.loop.html
/// [reference]: ../reference/expressions/loop-expr.html#predicate-loops
const _: () = ();

// 2018 Edition keywords

#[doc(alias = "promise")]
#[doc(keyword = "async")]
//
/// 返回一个 [`Future`]，而不是让当前线程阻塞（停在原地干等）。
///
/// 把 `async` 写在 `fn`、`closure`（闭包）或 `block`（代码块）前面，就能把被标记的代码变成一个 `Future`。
/// 因此，这段代码不会立刻运行，只有等到返回的
/// future 被[`.await`]了，它才会被执行。
///
/// 我们写了一本[异步书][async book]，详细介绍了 `async`/`await`，以及与使用线程相比各有什么利弊。
///
/// ## <a id="control-flow"></a>控制流
/// `async` 块里的 [`return`] 语句和 [`?`][try operator] 运算符并不会
/// 让外层函数返回；相反，它们会让这个块返回的 `Future`
/// 带着那个值返回。
///
/// 例如，下面这个 Rust 函数会返回 `5`，于是 `x` 的类型就成了 [`!` 类型][never type]：
/// ```rust
/// #[expect(unused_variables)]
/// fn example() -> i32 {
///     let x = {
///         return 5;
///     };
/// }
/// ```
/// 对比一下，下面这个异步函数会把一个 `Future<Output = i32>` 赋值给 `x`，
/// 而且只有在对 `x` 使用 `.await` 之后，它才会返回 `5`：
/// ```rust
/// async fn example() -> i32 {
///     let x = async {
///         return 5;
///     };
///
///     x.await
/// }
/// ```
/// 使用 `?` 的代码也是类似的道理：它会让 `async` 块返回一个 [`Result`]，但
/// 不会影响外层函数。
///
/// 注意，你不能在 `async` 块里用 `break` 或 `continue` 来影响
/// 外层函数里循环的控制流（代码执行的走向）。
///
/// 关于 `async` 块里的控制流，[异步书][async book blocks] 里有更详细的说明。
///
/// ## <a id="editions"></a>版本
///
/// 从 2018 版（edition）开始，`async` 就是一个关键字。
///
/// 从 1.39 版本开始，它可以在稳定版 Rust 中使用。
///
/// [`Future`]: future::Future
/// [`.await`]: ../std/keyword.await.html
/// [async book]: https://rust-lang.github.io/async-book/
/// [`return`]: ../std/keyword.return.html
/// [try operator]: ../reference/expressions/operator-expr.html#r-expr.try
/// [never type]: ../reference/types/never.html
/// [`Result`]: result::Result
/// [async book blocks]: https://rust-lang.github.io/async-book/part-guide/more-async-await.html#async-blocks
const _: () = ();

#[doc(keyword = "await")]
//
/// 暂停执行，直到 [`Future`] 的结果准备好为止。
///
/// 对一个 future 使用 `.await`，会让当前函数暂停执行，直到执行器（负责推动 future 运行完的代码）
/// 把这个 future 运行完为止。
///
/// 想详细了解 [`async`]/`await` 和执行器是怎么工作的，请阅读[异步书][async book]。
///
/// ## <a id="editions"></a>版本
///
/// 从 2018 版（edition）开始，`await` 就是一个关键字。
///
/// 从 1.39 版本开始，它可以在稳定版 Rust 中使用。
///
/// [`Future`]: future::Future
/// [async book]: https://rust-lang.github.io/async-book/
/// [`async`]: ../std/keyword.async.html
const _: () = ();

#[doc(keyword = "dyn")]
//
/// `dyn` 是加在[trait 对象][trait object]类型前面的一个前缀。
///
/// `dyn` 关键字是为了强调：对相关 `Trait` 上方法的调用
/// 是[动态分发][dynamically dispatched]的（程序运行时才决定实际调用哪段代码）。要以这种方式使用 trait，它必须是 *dyn 兼容*（dyn compatible）的[^1]。
///
/// 和泛型参数或 `impl Trait` 不同，这时编译器并不知道传进来的
/// 具体类型是什么。也就是说，这个类型已经被[擦除][erased]了。
/// 因此，一个 `dyn Trait` 引用里包含 _两个_ 指针。
/// 一个指针指向数据（例如某个结构体的实例）。
/// 另一个指针指向一张表，这张表把方法的调用名对应到函数指针
/// （这张表叫做虚方法表，也叫 vtable）。
///
/// 在程序运行时，如果需要通过 `dyn Trait` 调用某个方法，就会去查这张 vtable，拿到
/// 对应的函数指针，然后调用这个函数指针指向的函数。
///
/// 想进一步了解 [trait 对象][ref-trait-obj]
/// 和 [dyn 兼容性][ref-dyn-compat]，请参阅参考手册（Reference）。
///
/// ## <a id="trade-offs"></a>利弊
///
/// 上面这种多绕一步的间接调用，就是在 `dyn Trait` 上调用函数时额外要付的运行时开销。
/// 通过动态分发调用的方法，编译器一般没法把它们内联（把函数体直接展开到调用它的地方）。
///
/// 不过，`dyn Trait` 生成的代码很可能比 `impl Trait` 或泛型参数生成的更小，因为
/// 不用为每一种具体类型都复制一份方法。
///
/// [trait object]: ../book/ch17-02-trait-objects.html
/// [dynamically dispatched]: https://en.wikipedia.org/wiki/Dynamic_dispatch
/// [ref-trait-obj]: ../reference/types/trait-object.html
/// [ref-dyn-compat]: ../reference/items/traits.html#dyn-compatibility
/// [erased]: https://en.wikipedia.org/wiki/Type_erasure
/// [^1]: 以前称为*对象安全*（object safe）。
const _: () = ();

#[doc(keyword = "union")]
//
/// [Rust 里相当于 C 风格联合体（union）的东西][union]。
///
/// 从声明方式来看，`union` 长得很像 [`struct`]，但它的所有
/// 字段都占着同一块内存，一个叠在一个上面。举例来说，
/// 如果我们想要内存里的某些二进制位，有时候把它们当作 `u32`，
/// 有时候又当作 `f32`，那就可以这样写：
///
/// ```rust
/// union IntOrFloat {
///     i: u32,
///     f: f32,
/// }
///
/// let mut u = IntOrFloat { f: 1.0 };
/// // Reading the fields of a union is always unsafe
/// assert_eq!(unsafe { u.i }, 1065353216);
/// // Updating through any of the field will modify all of them
/// u.i = 1073741824;
/// assert_eq!(unsafe { u.f }, 2.0);
/// ```
///
/// # <a id="matching-on-unions"></a>对联合体做模式匹配
///
/// 可以对 `union` 使用模式匹配。必须只写一个字段名，
/// 而且它必须是这个 `union` 的某个字段的名字。
/// 和读取 `union` 一样，对 `union` 做模式匹配也需要 `unsafe`。
///
/// ```rust
/// union IntOrFloat {
///     i: u32,
///     f: f32,
/// }
///
/// let u = IntOrFloat { f: 1.0 };
///
/// unsafe {
///     match u {
///         IntOrFloat { i: 10 } => println!("Found exactly ten!"),
///         // Matching the field `f` provides an `f32`.
///         IntOrFloat { f } => println!("Found f = {f} !"),
///     }
/// }
/// ```
///
/// # <a id="references-to-union-fields"></a>指向联合体字段的引用
///
/// `union` 的所有字段都在内存里的同一个位置，这意味着
/// 借用其中一个字段，就是借用了整个 `union`，并且生命周期相同：
///
/// ```rust,compile_fail,E0502
/// union IntOrFloat {
///     i: u32,
///     f: f32,
/// }
///
/// let mut u = IntOrFloat { f: 1.0 };
///
/// let f = unsafe { &u.f };
/// // This will not compile because the field has already been borrowed, even
/// // if only immutably
/// let i = unsafe { &mut u.i };
///
/// *i = 10;
/// println!("f = {f} and i = {i}");
/// ```
///
/// 想进一步了解 `union`，请参阅[参考手册][union]。
///
/// [`struct`]: keyword.struct.html
/// [union]: ../reference/items/unions.html
const _: () = ();
