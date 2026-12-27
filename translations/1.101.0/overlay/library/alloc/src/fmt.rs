//! 用来格式化（按指定样式写出）和打印 `String` 的工具。
//!
//! 这个模块为 [`format!`] 这项语法扩展提供运行时支持（程序运行时才用到的功能）。
//! 这个宏由编译器实现，它会生成对这个模块的调用，
//! 好在程序运行时把参数格式化成字符串。
//!
//! # <a id="usage"></a>用法
//!
//! [`format!`] 宏的设计目的是：让那些用过 C 的
//! `printf`/`fprintf` 函数或 Python 的 `str.format` 函数的人也觉得熟悉。
//!
//! 下面是 [`format!`] 扩展的几个例子：
//!
//! ```
//! # #![allow(unused_must_use)]
//! format!("Hello");                 // => "Hello"
//! format!("Hello, {}!", "world");   // => "Hello, world!"
//! format!("The number is {}", 1);   // => "The number is 1"
//! format!("{:?}", (3, 4));          // => "(3, 4)"
//! format!("{value}", value=4);      // => "4"
//! let people = "Rustaceans";
//! format!("Hello {people}!");       // => "Hello Rustaceans!"
//! format!("{} {}", 1, 2);           // => "1 2"
//! format!("{:04}", 42);             // => "0042" with leading zeros
//! format!("{:#?}", (100, 200));     // => "(
//!                                   //       100,
//!                                   //       200,
//!                                   //     )"
//! ```
//!
//! 从这些例子可以看出，第一个参数是格式字符串。编译器要求它
//! 必须是字符串字面量（代码里直接写出的字符串），不能是传进来的
//! 变量（这样才能做有效性检查）。编译器
//! 随后会解析这个格式字符串，判断所提供的参数列表
//! 是否适合传给这个格式字符串。
//!
//! 要把单个值转换成字符串，请用 [`to_string`] 方法。它
//! 会使用 [`Display`] 这个用于格式化的 trait（接口）。
//!
//! ## <a id="positional-parameters"></a>位置参数
//!
//! 每个格式化参数都可以指定自己引用的是哪一个值参数；
//! 如果省略不指定，就默认它是“下一个参数”。比如，
//! 格式字符串 `{} {} {}` 要接收三个参数，它们会
//! 按给出的先后顺序被格式化。而格式字符串
//! `{2} {1} {0}` 则会按相反的顺序格式化参数。
//!
//! 一旦开始把两类位置说明符（格式字符串里指明该用哪个参数的写法）混在一起用，事情就会有点绕。
//! “下一个参数”说明符可以看成是一个遍历参数的
//! 迭代器（逐个取出元素的工具）。每遇到一个“下一个参数”说明符，
//! 迭代器就往前走一步。于是就会出现这样的行为：
//!
//! ```
//! # #![allow(unused_must_use)]
//! format!("{1} {} {0} {}", 1, 2); // => "2 1 1 2"
//! ```
//!
//! 遍历参数的内部迭代器在遇到第一个
//! `{}` 之前还没有往前走，所以它打印的是第一个参数。等到遇到
//! 第二个 `{}` 时，迭代器已经前进到了第二个参数。
//! 本质上，就位置说明符而言，明确指定了自己所用参数的格式化参数，不会影响
//! 没有指定所用参数的格式化参数。
//!
//! 格式字符串必须用上它的所有参数，否则就会出现
//! 编译时错误（编译阶段报的错）。同一个参数可以在
//! 格式字符串里被引用多次。
//!
//! ## <a id="named-parameters"></a>命名参数
//!
//! Rust 本身没有 Python 那样的函数命名参数，
//! 但 [`format!`] 宏是一项语法扩展，让这门语言也能
//! 用上命名参数。命名参数写在
//! 参数列表的末尾，写法如下：
//!
//! ```text
//! identifier '=' expression
//! ```
//!
//! 例如，下面这些 [`format!`] 表达式都用到了命名参数：
//!
//! ```
//! # #![allow(unused_must_use)]
//! format!("{argument}", argument = "test");   // => "test"
//! format!("{name} {}", 1, name = 2);          // => "2 1"
//! format!("{a} {c} {b}", a="a", b='b', c=3);  // => "a 3 b"
//! ```
//!
//! 如果某个命名参数没有出现在参数列表里，`format!` 会
//! 去引用当前作用域（当前这段代码里能看到的变量范围）中同名的变量。
//!
//! ```
//! # #![allow(unused_must_use)]
//! let argument = 2 + 2;
//! format!("{argument}");   // => "4"
//!
//! fn make_string(a: u32, b: &str) -> String {
//!     format!("{b} {a}")
//! }
//! make_string(927, "label"); // => "label 927"
//! ```
//!
//! 把位置参数（没有名字的那些）放在有名字的
//! 参数后面是不合法的。和位置参数一样，提供了
//! 格式字符串没有用到的命名参数，也是不合法的。
//!
//! # <a id="formatting-parameters"></a>格式化参数
//!
//! 每个被格式化的参数都可以被一系列格式化
//! 参数改变样子（这些参数对应[语法](#syntax)中的 `format_spec`）。这些
//! 参数会影响被格式化内容最终显示成什么样的字符串。
//!
//! 在格式语法中，冒号 `:` 用来分隔输入数据的标识符（指明要格式化的是哪个数据）和
//! 格式化选项。冒号本身不改变任何东西，只是
//! 引出后面的选项。
//!
//! ```
//! let a = 5;
//! let b = &a;
//! println!("{a:e} {b:p}"); // => 5e0 0x7ffe37b7273c
//! ```
//!
//! ## <a id="width"></a>宽度
//!
//! ```
//! // All of these print "Hello x    !"
//! println!("Hello {:5}!", "x");
//! println!("Hello {:1$}!", "x", 5);
//! println!("Hello {1:0$}!", 5, "x");
//! println!("Hello {:width$}!", "x", width = 5);
//! let width = 5;
//! println!("Hello {:width$}!", "x");
//! ```
//!
//! 这个参数指定“最小宽度”，也就是格式化结果至少要占多宽。
//! 如果这个值的字符串没有占满这么多字符，就会用
//! 填充/对齐方式指定的填充内容来占满所需的
//! 空间（见下文）。
//!
//! 宽度也可以动态地给出，办法是引用另一个参数，写法是加上
//! `$` 后缀。用 `{:N$}` 引用第 N 个位置参数
//! （N 是一个整数），或者用 `{:name$}` 引用一个命名参数。被
//! 引用的参数必须是 [`usize`] 类型。目前，如果宽度超过
//! [`u16::MAX`]，格式化就会触发 panic（程序因出错而中止当前操作）。
//!
//! 用美元符号语法引用参数，不会影响“下一个
//! 参数”计数器，所以通常更好的做法是按位置引用参数，
//! 或者使用命名参数。
//!
//! ## <a id="fillalignment"></a>填充/对齐
//!
//! ```
//! assert_eq!(format!("Hello {:<5}!", "x"),  "Hello x    !");
//! assert_eq!(format!("Hello {:-<5}!", "x"), "Hello x----!");
//! assert_eq!(format!("Hello {:^5}!", "x"),  "Hello   x  !");
//! assert_eq!(format!("Hello {:>5}!", "x"),  "Hello     x!");
//! ```
//!
//! 可选的填充字符和对齐方式，通常要和
//! [`width`](#width)（宽度）参数一起给出。它必须写在 `width` 之前，紧跟在 `:` 之后。
//! 这表示：如果被格式化的值比
//! `width` 窄，就会在它周围多打印一些字符。
//! 对于不同的对齐方式，填充有下面这几种写法：
//!
//! * `[fill]<` - 参数在 `width` 列内左对齐
//! * `[fill]^` - 参数在 `width` 列内居中对齐
//! * `[fill]>` - 参数在 `width` 列内右对齐
//!
//! 对非数值类型，默认的[填充/对齐](#fillalignment)是空格填充、
//! 左对齐。数值类型的
//! 格式化器默认也用空格字符填充，但是右对齐。如果
//! 给数值指定了 `0` 标志（见下文），那么默认的填充字符就是
//! `0`。
//!
//! 注意，有些类型可能没有实现对齐（让内容靠左、居中或靠右显示）。尤其是，
//! `Debug` trait（规定怎样打印调试信息的接口）一般没有实现它。要确保一定
//! 补上填充（用指定字符把内容补够宽度），一个好办法是先把你的输入格式化，再给得到的字符串
//! 补上填充，从而得到输出：
//!
//! ```
//! println!("Hello {:^15}!", format!("{:?}", Some("hi"))); // => "Hello   Some("hi")   !"
//! ```
//!
//! ## <a id="sign0"></a>正负号/`#`/`0`
//!
//! ```
//! assert_eq!(format!("Hello {:+}!", 5), "Hello +5!");
//! assert_eq!(format!("{:#x}!", 27), "0x1b!");
//! assert_eq!(format!("Hello {:05}!", 5),  "Hello 00005!");
//! assert_eq!(format!("Hello {:05}!", -5), "Hello -0005!");
//! assert_eq!(format!("{:#010x}!", 27), "0x0000001b!");
//! ```
//!
//! 这些都是用来改变格式化器（负责把值转成文字的部分）行为的标志。
//!
//! * `+` - 这是给数值类型用的，表示符号
//!         总要打印出来。默认情况下，只有带符号值（能表示正数和负数的类型）的负号
//!         会被打印，正数和无符号值（只表示非负数的类型）的符号则省略。
//!         这个标志表示正确的符号（`+` 或 `-`）总要打印出来。
//! * `-` - 目前没有用到
//! * `#` - 这个标志表示打印时应该使用“备用”形式（alternate，也就是换一种写法）。
//!         备用形式包括：
//!     * `#?` - 美化打印（pretty-print）[`Debug`] 格式（会加上换行和缩进）
//!     * `#x` - 在参数前面加上 `0x`
//!     * `#X` - 在参数前面加上 `0x`
//!     * `#b` - 在参数前面加上 `0b`
//!     * `#o` - 在参数前面加上 `0o`
//!
//!   请看[格式化 trait](#formatting-traits)，了解 `?`、`x`、`X`、
//!   `b` 和 `o` 这些标志各自的作用。
//!
//! * `0` - 这是给整数格式用的，表示补到 `width`（宽度）的填充
//!         既要用 `0` 字符来做，又要考虑正负号的位置。像
//!         `{:08}` 这样的格式，用于整数 `1` 会得到 `00000001`，而
//!         同样的格式用于整数 `-1` 会得到 `-0000001`。注意，
//!         负数版本比正数版本少一个 0。
//!         注意，用来填充的 0 总是放在符号（如果有的话）之后、
//!         数字之前。和 `#` 标志一起使用时，也有类似的
//!         规则：填充的 0 插在前缀之后、
//!         数字之前。前缀算在总宽度之内。
//!         这个标志会覆盖[填充字符和对齐标志](#fillalignment)。
//!
//! ## <a id="precision"></a>精度
//!
//! 对非数值类型，可以把精度看作“最大宽度”。如果得到的字符串
//! 比这个宽度还长，就会被截断（只保留前面一部分），只留下这么多字符；截断后的值，
//! 如果设置了 `fill`（填充字符）、`alignment`（对齐方式）和 `width`（宽度），就会按它们来输出。
//!
//! 对整数类型，精度会被忽略。
//!
//! 对浮点数类型（带小数点的数），精度表示小数点后面要打印
//! 多少位数字。
//!
//! 想指定 `precision`（精度），有三种写法：
//!
//! 1. 一个整数 `.N`：
//!
//!    整数 `N` 本身就是精度。
//!
//! 2. 一个整数或名字，后面跟美元符号 `.N$`：
//!
//!    把格式化*参数* `N` 的值（它必须是 `usize`）当作精度。
//!    整数指的是位置参数（按顺序编号的参数），名字指的是具名参数（取了名字的参数）。
//!
//! 3. 一个星号 `.*`：
//!
//!    `.*` 表示这个 `{...}` 对应的是*两个*格式化输入，而不是一个：
//!    - 如果用的是 `{:<spec>.*}` 这种形式的格式化字符串，那么第一个输入存放
//!      `usize` 类型的精度，第二个输入存放要打印的值。
//!    - 如果用的是 `{<arg>:<spec>.*}` 这种形式的格式化字符串，那么 `<arg>` 部分
//!      指的是要打印的值，而 `precision` 的取法，就像指定它时用的是
//!      省略了编号的位置参数（写成 `{}`，而不是 `{<arg>:}`）。
//!
//! 例如，下面这些调用打印的都是同样的内容 `Hello x is 0.01000`：
//!
//! ```
//! // Hello {arg 0 ("x")} is {arg 1 (0.01) with precision specified inline (5)}
//! println!("Hello {0} is {1:.5}", "x", 0.01);
//!
//! // Hello {arg 1 ("x")} is {arg 2 (0.01) with precision specified in arg 0 (5)}
//! println!("Hello {1} is {2:.0$}", 5, "x", 0.01);
//!
//! // Hello {arg 0 ("x")} is {arg 2 (0.01) with precision specified in arg 1 (5)}
//! println!("Hello {0} is {2:.1$}", "x", 5, 0.01);
//!
//! // Hello {next arg -> arg 0 ("x")} is {second of next two args -> arg 2 (0.01) with precision
//! //                          specified in first of next two args -> arg 1 (5)}
//! println!("Hello {} is {:.*}",    "x", 5, 0.01);
//!
//! // Hello {arg 1 ("x")} is {arg 2 (0.01) with precision
//! //                          specified in next arg -> arg 0 (5)}
//! println!("Hello {1} is {2:.*}",  5, "x", 0.01);
//!
//! // Hello {next arg -> arg 0 ("x")} is {arg 2 (0.01) with precision
//! //                          specified in next arg -> arg 1 (5)}
//! println!("Hello {} is {2:.*}",   "x", 5, 0.01);
//!
//! // Hello {next arg -> arg 0 ("x")} is {arg "number" (0.01) with precision specified
//! //                          in arg "prec" (5)}
//! println!("Hello {} is {number:.prec$}", "x", prec = 5, number = 0.01);
//! ```
//!
//! 而下面这些：
//!
//! ```
//! println!("{}, `{name:.*}` has 3 fractional digits", "Hello", 3, name=1234.56);
//! println!("{}, `{name:.*}` has 3 characters", "Hello", 3, name="1234.56");
//! println!("{}, `{name:>8.*}` has 3 right-aligned characters", "Hello", 3, name="1234.56");
//! ```
//!
//! 打印出的三个结果却大不相同：
//!
//! ```text
//! Hello, `1234.560` has 3 fractional digits
//! Hello, `123` has 3 characters
//! Hello, `     123` has 3 right-aligned characters
//! ```
//!
//! 截断这些值时，Rust 采用[舍入到偶数](https://en.wikipedia.org/wiki/Rounding#Rounding_half_to_even), 即 round half-to-even（正好卡在中间时，取偶数那一侧），
//! 这是 IEEE 754（一种浮点数标准）中默认的舍入方式。
//! 例如，
//!
//! ```
//! print!("{0:.1$e}", 12345, 3);
//! print!("{0:.1$e}", 12355, 3);
//! ```
//!
//! 会得到：
//!
//! ```text
//! 1.234e4
//! 1.236e4
//! ```
//!
//! ## <a id="localization"></a>本地化
//!
//! 在有些编程语言里，字符串格式化函数的行为
//! 取决于操作系统的区域设置。而 Rust 标准库提供的格式化函数
//! 完全没有区域设置这个概念，
//! 不管用户怎么
//! 配置，在所有系统上都会得到相同的结果。
//!
//! 例如，下面这段代码总是会打印 `1.5`，即使系统的
//! 区域设置（locale）使用的小数分隔符不是句点。
//!
//! ```
//! println!("The value is {}", 1.5);
//! ```
//!
//! # <a id="escaping"></a>转义
//!
//! 要在字符串里写出 `{` 和 `}` 这两个字符本身，可以在它们前面
//! 再加一个同样的字符。例如，要转义 `{` 字符，就写成
//! `{{`；要转义 `}` 字符，就写成 `}}`。
//!
//! ```
//! assert_eq!(format!("Hello {{}}"), "Hello {}");
//! assert_eq!(format!("{{ Hello"), "{ Hello");
//! ```
//!
//! # <a id="syntax"></a>语法
//!
//! 下面总结一下：这里是格式化字符串的完整语法规则。
//! 这里用的格式化语言，语法借鉴自其他语言，
//! 所以应该不会太陌生。参数的写法类似 Python：
//! 参数用 `{}` 括起来，而不是像 C 语言那样
//! 用 `%`。格式化语法的实际语法规则是：
//!
//! ```text
//! format_string := text [ maybe_format text ] *
//! maybe_format := '{' '{' | '}' '}' | format
//! format := '{' [ argument ] [ ':' format_spec ] [ ws ] * '}'
//! argument := integer | identifier
//!
//! format_spec := [[fill]align][sign]['#']['0'][width]['.' precision][type]
//! fill := character
//! align := '<' | '^' | '>'
//! sign := '+' | '-'
//! width := count
//! precision := count | '*'
//! type := '?' | 'x?' | 'X?' | 'o' | 'x' | 'X' | 'p' | 'b' | 'e' | 'E'
//! count := parameter | integer
//! parameter := argument '$'
//! ```
//! 在上面的语法规则中，
//! - `text` 不能包含 `'{'` 或 `'}'` 字符，
//! - `ws` 是任何让 [`char::is_whitespace`] 返回 `true` 的字符，它没有任何
//!   含义，而且完全可以省略，
//! - `integer` 是一个十进制整数，可以带前导零，必须能放进 `usize` 里，并且
//! - `identifier` 是一个 `IDENTIFIER_OR_KEYWORD`（不是 `IDENTIFIER`），其定义见
//!   [Rust 语言
//!   参考](https://doc.rust-lang.org/reference/identifiers.html), 但
//!   单独一个 `_` 除外。
//!
//! # <a id="formatting-traits"></a>格式化 trait
//!
//! 当你要求用某个特定类型来格式化一个参数时，你
//! 实际上是在要求这个参数实现某个特定的 trait（接口，规定了一组共同的行为）。
//! 这样一来，多种实际的类型都可以通过 `{:x}` 来格式化（比如 [`i8`]，
//! 还有 [`isize`]）。目前类型到 trait 的对应关系是：
//!
//! * *什么也不写* ⇒ [`Display`]
//! * `?` ⇒ [`Debug`]
//! * `x?` ⇒ [`Debug`]，整数用小写的十六进制（用 0-9 和 a-f 表示的记数法）
//! * `X?` ⇒ [`Debug`]，整数用大写的十六进制
//! * `o` ⇒ [`Octal`]
//! * `x` ⇒ [`LowerHex`]
//! * `X` ⇒ [`UpperHex`]
//! * `p` ⇒ [`Pointer`]
//! * `b` ⇒ [`Binary`]
//! * `e` ⇒ [`LowerExp`]
//! * `E` ⇒ [`UpperExp`]
//!
//! 这意味着，任何实现了
//! [`fmt::Binary`][`Binary`] trait 的参数类型，都可以用 `{:b}` 来格式化。此外，
//! 标准库也为许多基本类型（语言自带的最基础的类型）提供了这些 trait 的实现。
//! 如果没有指定格式（比如 `{}` 或 `{:6}`），
//! 那么用的格式化 trait 就是 [`Display`] trait。
//!
//! 给你自己的类型实现格式化 trait 时，你必须
//! 实现一个具有下面这个签名（方法的参数和返回类型的写法）的方法：
//!
//! ```
//! # #![allow(dead_code)]
//! # use std::fmt;
//! # struct Foo; // our custom type
//! # impl fmt::Display for Foo {
//! fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
//! # write!(f, "testing, testing")
//! # } }
//! ```
//!
//! 你的类型会通过引用作为 `self` 传进来，然后这个函数
//! 应该把输出写到实现了 `fmt::Write` 的 Formatter（格式化器）`f` 里。至于是否
//! 正确遵守所要求的格式化参数，就要靠每个格式化 trait 的实现了。
//! 这些参数的值可以通过
//! [`Formatter`] 结构体的方法来访问。为了帮助做到这一点，[`Formatter`] 结构体还
//! 提供了一些辅助方法。
//!
//! 另外，这个函数的返回值是 [`fmt::Result`]，它是
//! <code>[Result]<(), [std::fmt::Error]></code> 的类型别名（给已有类型另起的另一个名字）。格式化的实现
//! 应该确保把来自 [`Formatter`] 的错误传递出去（例如，在
//! 调用 [`write!`] 时）。不过，它们绝不应该无缘无故地返回错误。也就是说，
//! 格式化的实现必须、且只有在
//! 传入的 [`Formatter`] 返回错误时，才返回错误。这是因为，与函数签名可能给人的印象相反，
//! 字符串格式化其实是一种不会失败的操作。这个函数返回
//! [`Result`]，只是因为写入底层数据流可能失败，它必须提供一种方式，把
//! “发生了错误”这件事沿着调用栈（一层层调用上来的那些函数）
//! 往回传。
//!
//! 实现这些格式化 trait 的例子看起来会
//! 像下面这样：
//!
//! ```
//! use std::fmt;
//!
//! #[derive(Debug)]
//! struct Vector2D {
//!     x: isize,
//!     y: isize,
//! }
//!
//! impl fmt::Display for Vector2D {
//!     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
//!         // The `f` value implements the `Write` trait, which is what the
//!         // write! macro is expecting. Note that this formatting ignores the
//!         // various flags provided to format strings.
//!         write!(f, "({}, {})", self.x, self.y)
//!     }
//! }
//!
//! // Different traits allow different forms of output of a type. The meaning
//! // of this format is to print the magnitude of a vector.
//! impl fmt::Binary for Vector2D {
//!     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
//!         let magnitude = (self.x * self.x + self.y * self.y) as f64;
//!         let magnitude = magnitude.sqrt();
//!
//!         // Respect the formatting flags by using the helper method
//!         // `pad_integral` on the Formatter object. See the method
//!         // documentation for details, and the function `pad` can be used
//!         // to pad strings.
//!         let decimals = f.precision().unwrap_or(3);
//!         let string = format!("{magnitude:.decimals$}");
//!         f.pad_integral(true, "", &string)
//!     }
//! }
//!
//! fn main() {
//!     let myvector = Vector2D { x: 3, y: 4 };
//!
//!     println!("{myvector}");       // => "(3, 4)"
//!     println!("{myvector:?}");     // => "Vector2D {x: 3, y:4}"
//!     println!("{myvector:10.3b}"); // => "     5.000"
//! }
//! ```
//!
//! ### <a id="fmtdisplay-vs-fmtdebug"></a>`fmt::Display` 与 `fmt::Debug`
//!
//! 这两个格式化 trait 各有各的用途：
//!
//! - 实现 [`fmt::Display`][`Display`]，意味着承诺这个类型在任何时候都能
//!   被忠实地表示成一个 UTF-8 字符串。**并不**指望
//!   所有类型都实现 [`Display`] trait。
//! - **所有**公开类型都应该实现 [`fmt::Debug`][`Debug`]。
//!   它的输出通常会尽可能忠实地反映内部状态。
//!   [`Debug`] trait 的目的是方便调试 Rust 代码。在
//!   大多数情况下，用 `#[derive(Debug)]` 就足够了，也推荐这样做。
//!
//! 下面是这两个 trait 的输出的一些例子：
//!
//! ```
//! assert_eq!(format!("{} {:?}", 3, 4), "3 4");
//! assert_eq!(format!("{} {:?}", 'a', 'b'), "a 'b'");
//! assert_eq!(format!("{} {:?}", "foo\n", "bar\n"), "foo\n \"bar\\n\"");
//! ```
//!
//! # <a id="related-macros"></a>相关的宏
//!
//! [`format!`] 家族里有一些相关的宏（macro，一种能自动生成代码的写法）。目前
//! 已经实现的有：
//!
//! ```ignore (only-for-syntax-highlight)
//! format!      // described above
//! write!       // first argument is either a &mut io::Write or a &mut fmt::Write, the destination
//! writeln!     // same as write but appends a newline
//! print!       // the format string is printed to the standard output
//! println!     // same as print but appends a newline
//! eprint!      // the format string is printed to the standard error
//! eprintln!    // same as eprint but appends a newline
//! format_args! // described below.
//! ```
//!
//! ### `write!`
//!
//! [`write!`] 和 [`writeln!`] 是两个宏，用来把格式化字符串
//! 输出到指定的流（stream，可以连续写入数据的地方）。这样做是为了避免为
//! 格式化字符串做中间的内存分配，而是直接写出输出。在内部，这个
//! 函数实际上调用的是 [`write_fmt`] 函数，它定义在
//! [`std::io::Write`] 和 [`std::fmt::Write`] trait 上。用法示例如下：
//!
//! ```
//! # #![allow(unused_must_use)]
//! use std::io::Write;
//! let mut w = Vec::new();
//! write!(&mut w, "Hello {}!", "world");
//! ```
//!
//! ### `print!`
//!
//! 这个宏和 [`println!`] 把输出写到标准输出（stdout）。和 [`write!`]
//! 宏一样，这些宏的目标是避免在
//! 打印输出时做中间的内存分配。用法示例如下：
//!
//! ```
//! print!("Hello {}!", "world");
//! println!("I have a newline {}", "character at the end");
//! ```
//! ### `eprint!`
//!
//! [`eprint!`] 和 [`eprintln!`] 这两个宏分别与
//! [`print!`] 和 [`println!`] 完全相同，只是它们把
//! 输出写到标准错误（stderr）。
//!
//! ### `format_args!`
//!
//! [`format_args!`] 是一个有点特别的宏，用来安全地传递
//! 一个描述格式化字符串的不透明（看不到内部实现）对象。这个对象
//! 创建时不需要任何堆分配（在运行时向系统申请内存），它只
//! 引用栈上（函数调用时临时使用的内存）的信息。在内部，所有的
//! 相关宏都是基于它实现的。首先
//! 来看一些用法的例子：
//!
//! ```
//! # #![allow(unused_must_use)]
//! use std::fmt;
//! use std::io::{self, Write};
//!
//! let mut some_writer = io::stdout();
//! write!(&mut some_writer, "{}", format_args!("print with a {}", "macro"));
//!
//! fn my_fmt_fn(args: fmt::Arguments<'_>) {
//!     write!(&mut io::stdout(), "{args}");
//! }
//! my_fmt_fn(format_args!(", or a {} too", "function"));
//! ```
//!
//! [`format_args!`] 宏的结果是一个 [`fmt::Arguments`] 类型的值。
//! 然后可以把这个结构体传给本模块中的 [`write`] 和 [`format`] 函数，
//! 以便处理格式化字符串。
//! 这个宏的目标是更进一步地避免中间的内存分配，具体来说是在
//! 处理格式化字符串的时候。
//!
//! 例如，一个日志库可以使用标准的格式化语法，但
//! 它在内部会一直传递这个结构体，直到确定了
//! 输出应该写到哪里为止。
//!
//! [`fmt::Result`]: Result "fmt::Result"
//! [Result]: core::result::Result "std::result::Result"
//! [std::fmt::Error]: Error "fmt::Error"
//! [`write`]: write() "fmt::write"
//! [`to_string`]: crate::string::ToString::to_string "ToString::to_string"
//! [`write_fmt`]: ../../std/io/trait.Write.html#method.write_fmt
//! [`std::io::Write`]: ../../std/io/trait.Write.html
//! [`std::fmt::Write`]: ../../std/fmt/trait.Write.html
//! [`print!`]: ../../std/macro.print.html "print!"
//! [`println!`]: ../../std/macro.println.html "println!"
//! [`eprint!`]: ../../std/macro.eprint.html "eprint!"
//! [`eprintln!`]: ../../std/macro.eprintln.html "eprintln!"
//! [`format_args!`]: ../../std/macro.format_args.html "format_args!"
//! [`fmt::Arguments`]: Arguments "fmt::Arguments"
//! [`format`]: format() "fmt::format"

#![stable(feature = "rust1", since = "1.0.0")]

#[stable(feature = "fmt_flags_align", since = "1.28.0")]
pub use core::fmt::Alignment;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::fmt::Error;
#[stable(feature = "fmt_numbuffer", since = "1.100.0")]
pub use core::fmt::NumBuffer;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::fmt::{Arguments, write};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::fmt::{Binary, Octal};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::fmt::{Debug, Display};
#[unstable(feature = "formatting_options", issue = "118117")]
pub use core::fmt::{DebugAsHex, FormattingOptions, Sign};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::fmt::{DebugList, DebugMap, DebugSet, DebugStruct, DebugTuple};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::fmt::{Formatter, Result, Write};
#[stable(feature = "fmt_from_fn", since = "1.93.0")]
pub use core::fmt::{FromFn, from_fn};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::fmt::{LowerExp, UpperExp};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::fmt::{LowerHex, Pointer, UpperHex};

#[cfg(not(no_global_oom_handling))]
use crate::string;

/// 接收一个 [`Arguments`] 结构体，返回格式化后得到的字符串。
///
/// [`Arguments`] 实例可以用 [`format_args!`] 宏来创建。
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// use std::fmt;
///
/// let s = fmt::format(format_args!("Hello, {}!", "world"));
/// assert_eq!(s, "Hello, world!");
/// ```
///
/// 请注意，使用 [`format!`] 可能更好。
/// 示例：
///
/// ```
/// let s = format!("Hello, {}!", "world");
/// assert_eq!(s, "Hello, world!");
/// ```
///
/// [`format_args!`]: core::format_args
/// [`format!`]: crate::format
#[cfg(not(no_global_oom_handling))]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[inline]
pub fn format(args: Arguments<'_>) -> string::String {
    fn format_inner(args: Arguments<'_>) -> string::String {
        let capacity = args.estimated_capacity();
        let mut output = string::String::with_capacity(capacity);
        output
            .write_fmt(args)
            .expect("a formatting trait implementation returned an error when the underlying stream did not");
        output
    }

    args.as_str().map_or_else(|| format_inner(args), crate::borrow::ToOwned::to_owned)
}
