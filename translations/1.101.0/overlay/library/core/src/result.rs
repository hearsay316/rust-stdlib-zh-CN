//! 用 `Result` 类型进行错误处理。
//!
//! [`Result<T, E>`][`Result`] 是用来返回和传播
//! 错误的类型。它是一个枚举，有两个变体：[`Ok(T)`]，表示
//! 成功并包含一个值；以及 [`Err(E)`]，表示错误
//! 并包含一个错误值。
//!
//! ```
//! # #[allow(dead_code)]
//! enum Result<T, E> {
//!    Ok(T),
//!    Err(E),
//! }
//! ```
//!
//! 函数在错误是预期中的、并且错误是可恢复的时候返回 [`Result`]。
//! 在 `std` crate 中，[`Result`] 最常用于
//! [I/O](../../std/io/index.html)。
//!
//! 一个返回 [`Result`] 的简单函数可以像这样
//! 定义和使用：
//!
//! ```
//! #[derive(Debug)]
//! enum Version { Version1, Version2 }
//!
//! fn parse_version(header: &[u8]) -> Result<Version, &'static str> {
//!     match header.get(0) {
//!         None => Err("invalid header length"),
//!         Some(&1) => Ok(Version::Version1),
//!         Some(&2) => Ok(Version::Version2),
//!         Some(_) => Err("invalid version"),
//!     }
//! }
//!
//! let version = parse_version(&[1, 2, 3, 4]);
//! match version {
//!     Ok(v) => println!("working with version: {v:?}"),
//!     Err(e) => println!("error parsing header: {e:?}"),
//! }
//! ```
//!
//! 对于简单的情况，对 [`Result`] 使用模式匹配既清晰又直接，
//! 但 [`Result`] 也附带了一些方便的方法，
//! 让处理它变得更简洁。
//!
//! ```
//! // The `is_ok` and `is_err` methods do what they say.
//! let good_result: Result<i32, i32> = Ok(10);
//! let bad_result: Result<i32, i32> = Err(10);
//! assert!(good_result.is_ok() && !good_result.is_err());
//! assert!(bad_result.is_err() && !bad_result.is_ok());
//!
//! // `map` and `map_err` consume the `Result` and produce another.
//! let good_result: Result<i32, i32> = good_result.map(|i| i + 1);
//! let bad_result: Result<i32, i32> = bad_result.map_err(|i| i - 1);
//! assert_eq!(good_result, Ok(11));
//! assert_eq!(bad_result, Err(9));
//!
//! // Use `and_then` to continue the computation.
//! let good_result: Result<bool, i32> = good_result.and_then(|i| Ok(i == 11));
//! assert_eq!(good_result, Ok(true));
//!
//! // Use `or_else` to handle the error.
//! let bad_result: Result<i32, i32> = bad_result.or_else(|i| Ok(i + 20));
//! assert_eq!(bad_result, Ok(29));
//!
//! // Consume the result and return the contents with `unwrap`.
//! let final_awesome_result = good_result.unwrap();
//! assert!(final_awesome_result)
//! ```
//!
//! # <a id="results-must-be-used"></a>Result 必须被使用
//!
//! 用返回值来表示错误的一个常见问题是，
//! 很容易忽略返回值，从而没有处理
//! 错误。[`Result`] 标注了 `#[must_use]` 属性，
//! 当一个 Result 值被忽略时，这会让编译器
//! 发出一条警告。这使得 [`Result`] 对于那些
//! 可能遇到错误、但除此之外并不返回
//! 有用值的函数特别有用。
//!
//! 考虑为 I/O 类型定义的 [`write_all`] 方法，
//! 它由 [`Write`] trait 定义：
//!
//! ```
//! use std::io;
//!
//! trait Write {
//!     fn write_all(&mut self, bytes: &[u8]) -> Result<(), io::Error>;
//! }
//! ```
//!
//! *注意：[`Write`] 的实际定义使用的是 [`io::Result`]，它
//! 只是 <code>[Result]<T, [io::Error]></code> 的一个别名。*
//!
//! 这个方法不产生任何值，但写入可能
//! 失败。处理错误的情况是至关重要的，*不要*写
//! 成下面这样：
//!
//! ```no_run
//! # #![allow(unused_must_use)] // \o/
//! use std::fs::File;
//! use std::io::prelude::*;
//!
//! let mut file = File::create("valuable_data.txt").unwrap();
//! // If `write_all` errors, then we'll never know, because the return
//! // value is ignored.
//! file.write_all(b"important message");
//! ```
//!
//! 如果你*真的*在 Rust 中这样写了，编译器会给你一条
//! 警告（默认如此，由 `unused_must_use` lint 控制）。
//!
//! 另一种做法是，如果你不想处理错误，就简单地
//! 用 [`expect`] 断言成功。如果写入
//! 失败，这就会 panic，并给出一条消息，解释为什么预期写入
//! 会成功：
//!
//! ```no_run
//! use std::fs::File;
//! use std::io::prelude::*;
//!
//! let mut file = File::create("valuable_data.txt").unwrap();
//! file.write_all(b"important message").expect("writing to the file should succeed");
//! ```
//!
//! 你也可以简单地断言成功：
//!
//! ```no_run
//! # use std::fs::File;
//! # use std::io::prelude::*;
//! # let mut file = File::create("valuable_data.txt").unwrap();
//! assert!(file.write_all(b"important message").is_ok());
//! ```
//!
//! 或者用 [`?`] 把错误沿调用栈向上传播：
//!
//! ```
//! # use std::fs::File;
//! # use std::io::prelude::*;
//! # use std::io;
//! # #[allow(dead_code)]
//! fn write_message() -> io::Result<()> {
//!     let mut file = File::create("valuable_data.txt")?;
//!     file.write_all(b"important message")?;
//!     Ok(())
//! }
//! ```
//!
//! # <a id="the-question-mark-operator-"></a>问号运算符 `?`
//!
//! 在编写调用许多返回
//! [`Result`] 类型的函数的代码时，错误处理可能会很繁琐。问号
//! 运算符 [`?`] 隐藏了沿调用栈向上传播错误的
//! 一些样板代码。
//!
//! 它把下面这种写法：
//!
//! ```
//! # #![allow(dead_code)]
//! use std::fs::File;
//! use std::io::prelude::*;
//! use std::io;
//!
//! struct Info {
//!     name: String,
//!     age: i32,
//!     rating: i32,
//! }
//!
//! fn write_info(info: &Info) -> io::Result<()> {
//!     // Early return on error
//!     let mut file = match File::create("my_best_friends.txt") {
//!            Err(e) => return Err(e),
//!            Ok(f) => f,
//!     };
//!     if let Err(e) = file.write_all(format!("name: {}\n", info.name).as_bytes()) {
//!         return Err(e)
//!     }
//!     if let Err(e) = file.write_all(format!("age: {}\n", info.age).as_bytes()) {
//!         return Err(e)
//!     }
//!     if let Err(e) = file.write_all(format!("rating: {}\n", info.rating).as_bytes()) {
//!         return Err(e)
//!     }
//!     Ok(())
//! }
//! ```
//!
//! 替换为这种写法：
//!
//! ```
//! # #![allow(dead_code)]
//! use std::fs::File;
//! use std::io::prelude::*;
//! use std::io;
//!
//! struct Info {
//!     name: String,
//!     age: i32,
//!     rating: i32,
//! }
//!
//! fn write_info(info: &Info) -> io::Result<()> {
//!     let mut file = File::create("my_best_friends.txt")?;
//!     // Early return on error
//!     file.write_all(format!("name: {}\n", info.name).as_bytes())?;
//!     file.write_all(format!("age: {}\n", info.age).as_bytes())?;
//!     file.write_all(format!("rating: {}\n", info.rating).as_bytes())?;
//!     Ok(())
//! }
//! ```
//!
//! *这样好多了！*
//!
//! 在表达式末尾加上 [`?`]，得到的就是 [`Ok`] 解包出来的值，除非结果
//! 是 [`Err`]，在这种情况下，[`Err`] 会从外层的函数提前返回。
//!
//! [`?`] 可以用在返回 [`Result`] 的函数中，因为它提供了
//! [`Err`] 的提前返回。
//!
//! [`expect`]: Result::expect
//! [`Write`]: ../../std/io/trait.Write.html "io::Write"
//! [`write_all`]: ../../std/io/trait.Write.html#method.write_all "io::Write::write_all"
//! [`io::Result`]: ../../std/io/type.Result.html "io::Result"
//! [`?`]: crate::ops::Try
//! [`Ok(T)`]: Ok
//! [`Err(E)`]: Err
//! [io::Error]: ../../std/io/struct.Error.html "io::Error"
//!
//! # <a id="representation"></a>表示方式
//!
//! 在某些情况下，[`Result<T, E>`] 带有大小、对齐和 ABI
//! 方面的保证。具体来说，`T` 或 `E` 这两个类型中必须有一个
//! 符合 `Option` 的[表示保证][opt-rep]（我们
//! 把这个类型称为 `I`），而*另一个*类型是一个对齐为
//! 1 的零大小类型（“1-ZST”）。
//!
//! 如果是这样，那么 `Result<T, E>` 的大小、对齐和
//! [函数调用 ABI][function call ABI] 就和 `I` 相同（因此也和 `Option<I>` 相同）。如果 `I` 是 `T`，
//! 那么把一个类型为 `I` 的值 `t` 转换（transmute）为类型
//! `Result<T, E>`（得到值 `Ok(t)`），以及把一个类型为
//! `Result<T, E>` 的值 `Ok(t)` 转换为类型 `I`（得到值 `t`），就都是合理的。如果 `I`
//! 是 `E`，同样的道理也适用，只需把 `Ok` 换成 `Err`。
//!
//! 例如，`NonZeroI32` 符合 `Option` 的表示
//! 保证，而 `()` 是一个对齐为 1 的零大小类型。这意味着
//! `Result<NonZeroI32, ()>` 和 `Result<(), NonZeroI32>` 的大小、对齐和 ABI 都与
//! 的大小、对齐和 ABI 与 `NonZeroI32`（以及 `Option<NonZeroI32>`）相同。它们之间
//! 唯一的区别在于隐含的语义：
//!
//! * `Option<NonZeroI32>` 的意思是“可能存在一个非零的 i32”
//! * `Result<NonZeroI32, ()>` 的意思是“一个非零 i32 的成功结果，如果有的话”
//! * `Result<(), NonZeroI32>` 的意思是“一个非零 i32 的错误结果，如果有的话”
//!
//! [opt-rep]: ../option/index.html#representation "Option Representation"
//! [function call ABI]: ../primitive.fn.html#abi-compatibility
//!
//! # <a id="method-overview"></a>方法概览
//!
//! 除了可以用模式匹配来处理之外，[`Result`] 还提供了
//! 各种各样不同的方法。
//!
//! ## <a id="querying-the-variant"></a>查询变体
//!
//! [`is_ok`] 和 [`is_err`] 方法返回 [`true`]，前提是 [`Result`]
//! 分别是 [`Ok`] 或 [`Err`]。
//!
//! [`is_ok_and`] 和 [`is_err_and`] 方法把提供的函数应用
//! 到 [`Result`] 的内容上，以产生一个布尔值。如果 [`Result`] 不是预期的变体，
//! 那么就返回 [`false`]，而不执行这个函数。
//!
//! [`is_err`]: Result::is_err
//! [`is_ok`]: Result::is_ok
//! [`is_ok_and`]: Result::is_ok_and
//! [`is_err_and`]: Result::is_err_and
//!
//! ## <a id="adapters-for-working-with-references"></a>处理引用的适配器
//!
//! * [`as_ref`] 把 `&Result<T, E>` 转换为 `Result<&T, &E>`
//! * [`as_mut`] 把 `&mut Result<T, E>` 转换为 `Result<&mut T, &mut E>`
//! * [`as_deref`] 把 `&Result<T, E>` 转换为 `Result<&T::Target, &E>`
//! * [`as_deref_mut`] 把 `&mut Result<T, E>` 转换为
//!   `Result<&mut T::Target, &mut E>`
//!
//! [`as_deref`]: Result::as_deref
//! [`as_deref_mut`]: Result::as_deref_mut
//! [`as_mut`]: Result::as_mut
//! [`as_ref`]: Result::as_ref
//!
//! ## <a id="extracting-contained-values"></a>提取包含的值
//!
//! 这些方法在 [`Result<T, E>`] 是
//! [`Ok`] 变体时提取它包含的值。如果 [`Result`] 是 [`Err`]：
//!
//! * [`expect`] 会 panic，并给出一条提供的自定义消息
//! * [`unwrap`] 会 panic，并给出一条通用的消息
//! * [`unwrap_or`] 返回提供的默认值
//! * [`unwrap_or_default`] 返回类型 `T` 的默认值
//!   （这个类型必须实现 [`Default`] trait）
//! * [`unwrap_or_else`] 返回对提供的函数
//!   求值的结果
//! * [`unwrap_unchecked`] 会产生*[未定义行为][undefined behavior]*
//!
//! 会 panic 的方法 [`expect`] 和 [`unwrap`] 要求 `E`
//! 实现 [`Debug`] trait。
//!
//! [`Debug`]: crate::fmt::Debug
//! [`expect`]: Result::expect
//! [`unwrap`]: Result::unwrap
//! [`unwrap_or`]: Result::unwrap_or
//! [`unwrap_or_default`]: Result::unwrap_or_default
//! [`unwrap_or_else`]: Result::unwrap_or_else
//! [`unwrap_unchecked`]: Result::unwrap_unchecked
//! [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
//!
//! 这些方法在 [`Result<T, E>`] 是
//! [`Err`] 变体时提取它包含的值。它们要求 `T` 实现 [`Debug`]
//! trait。如果 [`Result`] 是 [`Ok`]：
//!
//! * [`expect_err`] 会 panic，并给出一条提供的自定义消息
//! * [`unwrap_err`] 会 panic，并给出一条通用的消息
//! * [`unwrap_err_unchecked`] 会产生*[未定义行为][undefined behavior]*
//!
//! [`Debug`]: crate::fmt::Debug
//! [`expect_err`]: Result::expect_err
//! [`unwrap_err`]: Result::unwrap_err
//! [`unwrap_err_unchecked`]: Result::unwrap_err_unchecked
//! [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
//!
//! ## <a id="transforming-contained-values"></a>转换包含的值
//!
//! 这些方法把 [`Result`] 转换为 [`Option`]：
//!
//! * [`err`][Result::err] 把 [`Result<T, E>`] 转换为 [`Option<E>`]，
//!   把 [`Err(e)`] 映射为 [`Some(e)`]，把 [`Ok(v)`] 映射为 [`None`]
//! * [`ok`][Result::ok] 把 [`Result<T, E>`] 转换为 [`Option<T>`]，
//!   把 [`Ok(v)`] 映射为 [`Some(v)`]，把 [`Err(e)`] 映射为 [`None`]
//! * [`transpose`] 把一个 [`Option`] 的 [`Result`] 转置为一个
//!   [`Result`] 的 [`Option`]
//!
// Do NOT add link reference definitions for `err` or `ok`, because they
// will generate numerous incorrect URLs for `Err` and `Ok` elsewhere, due
// to case folding.
//!
//! [`Err(e)`]: Err
//! [`Ok(v)`]: Ok
//! [`Some(e)`]: Option::Some
//! [`Some(v)`]: Option::Some
//! [`transpose`]: Result::transpose
//!
//! 这些方法转换 [`Ok`] 变体包含的值：
//!
//! * [`map`] 把 [`Result<T, E>`] 转换为 [`Result<U, E>`]，做法是对
//!   [`Ok`] 包含的值应用提供的函数，并让
//!   [`Err`] 值保持不变
//! * [`inspect`] 取得 [`Result`] 的所有权，
//!   通过引用对包含的值应用提供的函数，
//!   然后返回这个 [`Result`]
//!
//! [`map`]: Result::map
//! [`inspect`]: Result::inspect
//!
//! 这些方法转换 [`Err`] 变体包含的值：
//!
//! * [`map_err`] 把 [`Result<T, E>`] 转换为 [`Result<T, F>`]，做法是
//!   对 [`Err`] 包含的值应用提供的函数，并让
//!   [`Ok`] 值保持不变
//! * [`inspect_err`] 取得 [`Result`] 的所有权，
//!   通过引用对 [`Err`] 包含的值应用提供的函数，
//!   然后返回这个 [`Result`]
//!
//! [`map_err`]: Result::map_err
//! [`inspect_err`]: Result::inspect_err
//!
//! 这些方法把 [`Result<T, E>`] 转换为一个可能是
//! 不同类型 `U` 的值：
//!
//! * [`map_or`] 对包含的值应用提供的函数（当它是
//!   [`Ok`] 时），或者如果 [`Result`] 是
//!   [`Err`]，就返回提供的默认值
//! * [`map_or_else`] 对包含的值应用提供的函数（当它是
//!   [`Ok`] 时），或者对包含的值应用提供的默认后备函数（当它是
//!   [`Err`] 时）
//!
//! [`map_or`]: Result::map_or
//! [`map_or_else`]: Result::map_or_else
//!
//! ## <a id="boolean-operators"></a>布尔运算符
//!
//! 这些方法把 [`Result`] 当作一个布尔值来处理，其中 [`Ok`]
//! 的作用像 [`true`]，[`Err`] 的作用像 [`false`]。这些方法有两
//! 类：一类接受一个 [`Result`] 作为输入，
//! 另一类接受一个函数作为输入（会被惰性求值）。
//!
//! [`and`] 和 [`or`] 方法接受另一个 [`Result`] 作为输入，并
//! 产生一个 [`Result`] 作为输出。[`and`] 方法可以产生一个
//! 内部类型 `U` 不同的 [`Result<U, E>`] 值，不同于
//! [`Result<T, E>`]。[`or`] 方法可以产生一个 [`Result<T, F>`]
//! 值，它的错误类型 `F` 不同于 [`Result<T, E>`]。
//!
//! | 方法     | self     | 输入      | 输出      |
//! |---------|----------|-----------|----------|
//! | [`and`] | `Err(e)` | （忽略）    | `Err(e)` |
//! | [`and`] | `Ok(x)`  | `Err(d)`  | `Err(d)` |
//! | [`and`] | `Ok(x)`  | `Ok(y)`   | `Ok(y)`  |
//! | [`or`]  | `Err(e)` | `Err(d)`  | `Err(d)` |
//! | [`or`]  | `Err(e)` | `Ok(y)`   | `Ok(y)`  |
//! | [`or`]  | `Ok(x)`  | （忽略）    | `Ok(x)`  |
//!
//! [`and`]: Result::and
//! [`or`]: Result::or
//!
//! [`and_then`] 和 [`or_else`] 方法接受一个函数作为输入，并且
//! 只在需要产生一个新值时才求值这个函数。
//! [`and_then`] 方法可以产生一个 [`Result<U, E>`] 值，它的
//! 内部类型 `U` 不同于 [`Result<T, E>`]。[`or_else`] 方法
//! 可以产生一个 [`Result<T, F>`] 值，它的错误类型 `F`
//! 不同于 [`Result<T, E>`]。
//!
//! | 方法         | self     | 函数输入   | 函数结果   | 输出      |
//! |--------------|----------|-----------|-----------|----------|
//! | [`and_then`] | `Err(e)` | （未提供）  | （未求值） | `Err(e)` |
//! | [`and_then`] | `Ok(x)`  | `x`            | `Err(d)`        | `Err(d)` |
//! | [`and_then`] | `Ok(x)`  | `x`            | `Ok(y)`         | `Ok(y)`  |
//! | [`or_else`]  | `Err(e)` | `e`            | `Err(d)`        | `Err(d)` |
//! | [`or_else`]  | `Err(e)` | `e`            | `Ok(y)`         | `Ok(y)`  |
//! | [`or_else`]  | `Ok(x)`  | （未提供）      | （未求值）       | `Ok(x)`  |
//!
//! [`and_then`]: Result::and_then
//! [`or_else`]: Result::or_else
//!
//! ## <a id="comparison-operators"></a>比较运算符
//!
//! 如果 `T` 和 `E` 都实现了 [`PartialOrd`]，那么 [`Result<T, E>`] 会
//! 派生它的 [`PartialOrd`] 实现。按照这个顺序，一个 [`Ok`]
//! 小于任何 [`Err`]，而两个 [`Ok`] 或两个 [`Err`]
//! 的比较结果分别和它们包含的值在 `T` 或 `E` 中的比较结果一样。如果 `T`
//! 和 `E` 还都实现了 [`Ord`]，那么 [`Result<T, E>`] 也会实现它。
//!
//! ```
//! assert!(Ok(1) < Err(0));
//! let x: Result<i32, ()> = Ok(0);
//! let y = Ok(1);
//! assert!(x < y);
//! let x: Result<(), i32> = Err(0);
//! let y = Err(1);
//! assert!(x < y);
//! ```
//!
//! ## <a id="iterating-over-result"></a>迭代 `Result`
//!
//! [`Result`] 可以被迭代。如果你需要一个
//! 有条件为空的迭代器，这会很有用。这个迭代器要么产出
//! 一个值（当 [`Result`] 是 [`Ok`] 时），要么不产出任何值
//! （当 [`Result`] 是 [`Err`] 时）。例如，[`into_iter`] 的行为就像
//! [`once(v)`]（如果 [`Result`] 是 [`Ok(v)`]），又像 [`empty()`]（如果
//! [`Result`] 是 [`Err`]）。
//!
//! [`Ok(v)`]: Ok
//! [`empty()`]: crate::iter::empty
//! [`once(v)`]: crate::iter::once
//!
//! 遍历 [`Result<T, E>`] 的迭代器有三种：
//!
//! * [`into_iter`] 消费 [`Result`] 并产出它包含的
//!   值
//! * [`iter`] 产出一个 `&T` 类型的不可变引用，指向
//!   包含的值
//! * [`iter_mut`] 产出一个 `&mut T` 类型的可变引用，指向
//!   包含的值
//!
//! 关于这有什么用处的一些例子，请参阅[迭代 `Option`][Iterating over `Option`]。
//!
//! [Iterating over `Option`]: crate::option#iterating-over-option
//! [`into_iter`]: Result::into_iter
//! [`iter`]: Result::iter
//! [`iter_mut`]: Result::iter_mut
//!
//! 你可能想用一条迭代器链来多次执行一个
//! 可能失败的操作，但希望忽略失败，同时
//! 继续处理成功的结果。在这个例子中，我们利用
//! [`Result`] 可迭代的特点，只选出
//! [`Ok`] 值，用的是 [`flatten`][Iterator::flatten]。
//!
//! ```
//! # use std::str::FromStr;
//! let mut results = vec![];
//! let mut errs = vec![];
//! let nums: Vec<_> = ["17", "not a number", "99", "-27", "768"]
//!    .into_iter()
//!    .map(u8::from_str)
//!    // Save clones of the raw `Result` values to inspect
//!    .inspect(|x| results.push(x.clone()))
//!    // Challenge: explain how this captures only the `Err` values
//!    .inspect(|x| errs.extend(x.clone().err()))
//!    .flatten()
//!    .collect();
//! assert_eq!(errs.len(), 3);
//! assert_eq!(nums, [17, 99]);
//! println!("results {results:?}");
//! println!("errs {errs:?}");
//! println!("nums {nums:?}");
//! ```
//!
//! ## <a id="collecting-into-result"></a>收集到 `Result` 中
//!
//! [`Result`] 实现了 [`FromIterator`][impl-FromIterator] trait，
//! 这使得一个遍历 [`Result`] 值的迭代器可以被收集成一个
//! [`Result`]，其中是一个集合，包含原来的各个
//! [`Result`] 值所包含的值；如果任何一个元素是 [`Err`]，它就是 [`Err`]。
//!
//! [impl-FromIterator]: Result#impl-FromIterator%3CResult%3CT,+E%3E%3E-for-Result%3CV,+E%3E
//!
//! ```
//! let v = [Ok(2), Ok(4), Err("err!"), Ok(8)];
//! let res: Result<Vec<_>, &str> = v.into_iter().collect();
//! assert_eq!(res, Err("err!"));
//! let v = [Ok(2), Ok(4), Ok(8)];
//! let res: Result<Vec<_>, &str> = v.into_iter().collect();
//! assert_eq!(res, Ok(vec![2, 4, 8]));
//! ```
//!
//! [`Result`] 还实现了 [`Product`][impl-Product] 和
//! [`Sum`][impl-Sum] trait，这使得一个遍历 [`Result`] 值的迭代器
//! 可以提供 [`product`][Iterator::product] 和
//! [`sum`][Iterator::sum] 方法。
//!
//! [impl-Product]: Result#impl-Product%3CResult%3CU,+E%3E%3E-for-Result%3CT,+E%3E
//! [impl-Sum]: Result#impl-Sum%3CResult%3CU,+E%3E%3E-for-Result%3CT,+E%3E
//!
//! ```
//! let v = [Err("error!"), Ok(1), Ok(2), Ok(3), Err("foo")];
//! let res: Result<i32, &str> = v.into_iter().sum();
//! assert_eq!(res, Err("error!"));
//! let v = [Ok(1), Ok(2), Ok(21)];
//! let res: Result<i32, &str> = v.into_iter().product();
//! assert_eq!(res, Ok(42));
//! ```

#![stable(feature = "rust1", since = "1.0.0")]

use crate::iter::{self, FusedIterator, TrustedLen};
use crate::marker::Destruct;
use crate::ops::{self, ControlFlow, Deref, DerefMut};
use crate::{fmt, hint};

/// `Result` 是一个类型，它表示成功（[`Ok`]）或失败（[`Err`]）。
///
/// 详情请参阅[模块文档](self)。
#[doc(search_unbox)]
#[derive(Copy, Debug, Hash)]
#[derive_const(PartialEq, PartialOrd, Eq, Ord)]
#[must_use = "this `Result` may be an `Err` variant, which should be handled"]
#[rustc_diagnostic_item = "Result"]
#[stable(feature = "rust1", since = "1.0.0")]
pub enum Result<T, E> {
    /// 包含成功的值
    #[lang = "Ok"]
    #[stable(feature = "rust1", since = "1.0.0")]
    Ok(#[stable(feature = "rust1", since = "1.0.0")] T),

    /// 包含错误的值
    #[lang = "Err"]
    #[stable(feature = "rust1", since = "1.0.0")]
    Err(#[stable(feature = "rust1", since = "1.0.0")] E),
}

/////////////////////////////////////////////////////////////////////////////
// Type implementation
/////////////////////////////////////////////////////////////////////////////

impl<T, E> Result<T, E> {
    /////////////////////////////////////////////////////////////////////////
    // Querying the contained values
    /////////////////////////////////////////////////////////////////////////

    /// 如果结果是 [`Ok`]，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<i32, &str> = Ok(-3);
    /// assert_eq!(x.is_ok(), true);
    ///
    /// let x: Result<i32, &str> = Err("Some error message");
    /// assert_eq!(x.is_ok(), false);
    /// ```
    #[must_use = "if you intended to assert that this is ok, consider `.unwrap()` instead"]
    #[rustc_const_stable(feature = "const_result_basics", since = "1.48.0")]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const fn is_ok(&self) -> bool {
        matches!(*self, Ok(_))
    }

    /// 如果结果是 [`Ok`]，并且它里面的值匹配某个谓词，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<u32, &str> = Ok(2);
    /// assert_eq!(x.is_ok_and(|x| x > 1), true);
    ///
    /// let x: Result<u32, &str> = Ok(0);
    /// assert_eq!(x.is_ok_and(|x| x > 1), false);
    ///
    /// let x: Result<u32, &str> = Err("hey");
    /// assert_eq!(x.is_ok_and(|x| x > 1), false);
    ///
    /// let x: Result<String, &str> = Ok("ownership".to_string());
    /// assert_eq!(x.as_ref().is_ok_and(|x| x.len() > 1), true);
    /// println!("still alive {:?}", x);
    /// ```
    #[must_use]
    #[inline]
    #[stable(feature = "is_some_and", since = "1.70.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn is_ok_and<F>(self, f: F) -> bool
    where
        F: [const] FnOnce(T) -> bool + [const] Destruct,
        T: [const] Destruct,
        E: [const] Destruct,
    {
        match self {
            Ok(x) => f(x),
            Err(_) => false,
        }
    }

    /// 返回 `true` 的条件：结果是 [`Ok`]，或者它是 [`Err`] 且它里面的错误值
    /// 匹配某个谓词。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(is_ok_err_or)]
    /// let x: Result<u32, &str> = Ok(2);
    /// assert_eq!(x.is_ok_or(|err| err.contains("i")), true);
    ///
    /// let x: Result<u32, &str> = Err("not found");
    /// assert_eq!(x.is_ok_or(|err| err.contains("i")), false);
    ///
    /// let x: Result<u32, &str> = Err("denied");
    /// assert_eq!(x.is_ok_or(|err| err.contains("i")), true);
    ///
    /// let x: Result<u32, String> = Err("ownership".to_string());
    /// assert_eq!(x.as_ref().is_ok_or(|err| err.contains("i")), true);
    /// println!("still alive {:?}", x);
    /// ```
    #[must_use]
    #[inline]
    #[unstable(feature = "is_ok_err_or", issue = "166740")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn is_ok_or<F>(self, f: F) -> bool
    where
        F: [const] FnOnce(E) -> bool + [const] Destruct,
        T: [const] Destruct,
        E: [const] Destruct,
    {
        match self {
            Ok(_) => true,
            Err(e) => f(e),
        }
    }

    /// 如果结果是 [`Err`]，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<i32, &str> = Ok(-3);
    /// assert_eq!(x.is_err(), false);
    ///
    /// let x: Result<i32, &str> = Err("Some error message");
    /// assert_eq!(x.is_err(), true);
    /// ```
    #[must_use = "if you intended to assert that this is err, consider `.unwrap_err()` instead"]
    #[rustc_const_stable(feature = "const_result_basics", since = "1.48.0")]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const fn is_err(&self) -> bool {
        !self.is_ok()
    }

    /// 如果结果是 [`Err`]，并且它里面的值匹配某个谓词，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::io::{Error, ErrorKind};
    ///
    /// let x: Result<u32, Error> = Err(Error::new(ErrorKind::NotFound, "!"));
    /// assert_eq!(x.is_err_and(|err| err.kind() == ErrorKind::NotFound), true);
    ///
    /// let x: Result<u32, Error> = Err(Error::new(ErrorKind::PermissionDenied, "!"));
    /// assert_eq!(x.is_err_and(|err| err.kind() == ErrorKind::NotFound), false);
    ///
    /// let x: Result<u32, Error> = Ok(123);
    /// assert_eq!(x.is_err_and(|err| err.kind() == ErrorKind::NotFound), false);
    ///
    /// let x: Result<u32, String> = Err("ownership".to_string());
    /// assert_eq!(x.as_ref().is_err_and(|err| err.len() > 1), true);
    /// println!("still alive {:?}", x);
    /// ```
    #[must_use]
    #[inline]
    #[stable(feature = "is_some_and", since = "1.70.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn is_err_and<F>(self, f: F) -> bool
    where
        F: [const] FnOnce(E) -> bool + [const] Destruct,
        E: [const] Destruct,
        T: [const] Destruct,
    {
        match self {
            Ok(_) => false,
            Err(e) => f(e),
        }
    }

    /// 返回 `true` 的条件：结果是 [`Err`]，或者它是 [`Ok`] 且它里面的值
    /// 匹配某个谓词。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(is_ok_err_or)]
    /// let x: Result<u32, &str> = Ok(2);
    /// assert_eq!(x.is_err_or(|x| x > 2), false);
    ///
    /// let x: Result<u32, &str> = Ok(10);
    /// assert_eq!(x.is_err_or(|x| x > 2), true);
    ///
    /// let x: Result<u32, &str> = Err("max");
    /// assert_eq!(x.is_err_or(|x| x > 2), true);
    ///
    /// let x: Result<u32, String> = Err("ownership".to_string());
    /// assert_eq!(x.as_ref().is_err_or(|x| *x > 2), true);
    /// println!("still alive {:?}", x);
    /// ```
    #[must_use]
    #[inline]
    #[unstable(feature = "is_ok_err_or", issue = "166740")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn is_err_or<F>(self, f: F) -> bool
    where
        F: [const] FnOnce(T) -> bool + [const] Destruct,
        T: [const] Destruct,
        E: [const] Destruct,
    {
        match self {
            Ok(x) => f(x),
            Err(_) => true,
        }
    }

    /////////////////////////////////////////////////////////////////////////
    // Adapter for each variant
    /////////////////////////////////////////////////////////////////////////

    /// 把 `Result<T, E>` 转换为 [`Option<T>`]。
    ///
    /// 把 `self` 转换为 [`Option<T>`]，消费 `self`，
    /// 并且如果有错误，就把它转换为 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<u32, &str> = Ok(2);
    /// assert_eq!(x.ok(), Some(2));
    ///
    /// let x: Result<u32, &str> = Err("Nothing here");
    /// assert_eq!(x.ok(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    #[rustc_diagnostic_item = "result_ok_method"]
    pub const fn ok(self) -> Option<T>
    where
        T: [const] Destruct,
        E: [const] Destruct,
    {
        match self {
            Ok(x) => Some(x),
            Err(_) => None,
        }
    }

    /// 把 `Result<T, E>` 转换为 [`Option<E>`]。
    ///
    /// 把 `self` 转换为 [`Option<E>`]，消费 `self`，
    /// 并且如果有成功值，就把它丢弃。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<u32, &str> = Ok(2);
    /// assert_eq!(x.err(), None);
    ///
    /// let x: Result<u32, &str> = Err("Nothing here");
    /// assert_eq!(x.err(), Some("Nothing here"));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn err(self) -> Option<E>
    where
        T: [const] Destruct,
        E: [const] Destruct,
    {
        match self {
            Ok(_) => None,
            Err(x) => Some(x),
        }
    }

    /////////////////////////////////////////////////////////////////////////
    // Adapter for working with references
    /////////////////////////////////////////////////////////////////////////

    /// 把 `&Result<T, E>` 转换为 `Result<&T, &E>`。
    ///
    /// 产生一个新的 `Result`，它包含一个指向
    /// 原来的值的引用，原来的值保持不动。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<u32, &str> = Ok(2);
    /// assert_eq!(x.as_ref(), Ok(&2));
    ///
    /// let x: Result<u32, &str> = Err("Error");
    /// assert_eq!(x.as_ref(), Err(&"Error"));
    /// ```
    #[inline]
    #[rustc_const_stable(feature = "const_result_basics", since = "1.48.0")]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const fn as_ref(&self) -> Result<&T, &E> {
        match *self {
            Ok(ref x) => Ok(x),
            Err(ref x) => Err(x),
        }
    }

    /// 把 `&mut Result<T, E>` 转换为 `Result<&mut T, &mut E>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// fn mutate(r: &mut Result<i32, i32>) {
    ///     match r.as_mut() {
    ///         Ok(v) => *v = 42,
    ///         Err(e) => *e = 0,
    ///     }
    /// }
    ///
    /// let mut x: Result<i32, i32> = Ok(2);
    /// mutate(&mut x);
    /// assert_eq!(x.unwrap(), 42);
    ///
    /// let mut x: Result<i32, i32> = Err(13);
    /// mutate(&mut x);
    /// assert_eq!(x.unwrap_err(), 0);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_result", since = "1.83.0")]
    pub const fn as_mut(&mut self) -> Result<&mut T, &mut E> {
        match *self {
            Ok(ref mut x) => Ok(x),
            Err(ref mut x) => Err(x),
        }
    }

    /////////////////////////////////////////////////////////////////////////
    // Transforming contained values
    /////////////////////////////////////////////////////////////////////////

    /// 把 `Result<T, E>` 映射为 `Result<U, E>`，做法是对一个
    /// 包含的 [`Ok`] 值应用一个函数，而 [`Err`] 值保持不变。
    ///
    /// 这个函数可以用来把两个函数的结果组合起来。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 把一个字符串每一行的数字乘以二并打印出来。
    ///
    /// ```
    /// let line = "1\n2\n3\n4\n";
    ///
    /// for num in line.lines() {
    ///     match num.parse::<i32>().map(|i| i * 2) {
    ///         Ok(n) => println!("{n}"),
    ///         Err(..) => {}
    ///     }
    /// }
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn map<U, F>(self, op: F) -> Result<U, E>
    where
        F: [const] FnOnce(T) -> U + [const] Destruct,
    {
        match self {
            Ok(t) => Ok(op(t)),
            Err(e) => Err(e),
        }
    }

    /// 返回提供的默认值（如果是 [`Err`]），或者
    /// 对包含的值应用一个函数（如果是 [`Ok`]）。
    ///
    /// 传给 `map_or` 的 `default` 参数是急切求值的；如果你传递的是
    /// 一个函数调用的结果，推荐使用 [`map_or_else`]，
    /// 它会惰性地求值 `default`。
    ///
    /// [`map_or_else`]: Result::map_or_else
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<_, &str> = Ok("foo");
    /// assert_eq!(x.map_or(42, |v| v.len()), 3);
    ///
    /// let x: Result<&str, _> = Err("bar");
    /// assert_eq!(x.map_or(42, |v| v.len()), 42);
    /// ```
    #[inline]
    #[stable(feature = "result_map_or", since = "1.41.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    #[must_use = "if you don't need the returned value, use `if let` instead"]
    pub const fn map_or<U, F>(self, default: U, f: F) -> U
    where
        F: [const] FnOnce(T) -> U + [const] Destruct,
        T: [const] Destruct,
        E: [const] Destruct,
        U: [const] Destruct,
    {
        match self {
            Ok(t) => f(t),
            Err(_) => default,
        }
    }

    /// 把 `Result<T, E>` 映射为 `U`，做法是用后备函数 `default`
    /// 处理包含的 [`Err`] 值，或者用函数 `f` 处理包含的 [`Ok`] 值。
    ///
    /// 这个函数可以用来解开一个成功的结果，
    /// 同时处理错误。
    ///
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let k = 21;
    ///
    /// let x : Result<_, &str> = Ok("foo");
    /// assert_eq!(x.map_or_else(|e| k * 2, |v| v.len()), 3);
    ///
    /// let x : Result<&str, _> = Err("bar");
    /// assert_eq!(x.map_or_else(|e| k * 2, |v| v.len()), 42);
    /// ```
    #[inline]
    #[stable(feature = "result_map_or_else", since = "1.41.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn map_or_else<U, D, F>(self, default: D, f: F) -> U
    where
        D: [const] FnOnce(E) -> U + [const] Destruct,
        F: [const] FnOnce(T) -> U + [const] Destruct,
    {
        match self {
            Ok(t) => f(t),
            Err(e) => default(e),
        }
    }

    /// 把 `Result<T, E>` 映射为 `U`，做法是用函数 `f` 处理包含的
    /// 值（如果结果是 [`Ok`]），否则如果是 [`Err`]，就返回
    /// 类型 `U` 的[默认值][default value]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<_, &str> = Ok("foo");
    /// let y: Result<&str, _> = Err("bar");
    ///
    /// assert_eq!(x.map_or_default(|x| x.len()), 3);
    /// assert_eq!(y.map_or_default(|y| y.len()), 0);
    /// ```
    ///
    /// [default value]: Default::default
    #[inline]
    #[stable(feature = "result_option_map_or_default", since = "1.98.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn map_or_default<U, F>(self, f: F) -> U
    where
        F: [const] FnOnce(T) -> U + [const] Destruct,
        U: [const] Default,
        T: [const] Destruct,
        E: [const] Destruct,
    {
        match self {
            Ok(t) => f(t),
            Err(_) => U::default(),
        }
    }

    /// 把 `Result<T, E>` 映射为 `Result<T, F>`，做法是对一个
    /// 包含的 [`Err`] 值应用一个函数，而 [`Ok`] 值保持不变。
    ///
    /// 这个函数可以用来在处理错误的同时，
    /// 让成功的结果通过。
    ///
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// fn stringify(x: u32) -> String { format!("error code: {x}") }
    ///
    /// let x: Result<u32, u32> = Ok(2);
    /// assert_eq!(x.map_err(stringify), Ok(2));
    ///
    /// let x: Result<u32, u32> = Err(13);
    /// assert_eq!(x.map_err(stringify), Err("error code: 13".to_string()));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn map_err<F, O>(self, op: O) -> Result<T, F>
    where
        O: [const] FnOnce(E) -> F + [const] Destruct,
    {
        match self {
            Ok(t) => Ok(t),
            Err(e) => Err(op(e)),
        }
    }

    /// 如果是 [`Ok`]，就用一个指向包含的值的引用调用一个函数。
    ///
    /// 返回原来的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: u8 = "4"
    ///     .parse::<u8>()
    ///     .inspect(|x| println!("original: {x}"))
    ///     .map(|x| x.pow(3))
    ///     .expect("literal `4` should parse as a `u8`");
    /// ```
    #[inline]
    #[stable(feature = "result_option_inspect", since = "1.76.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn inspect<F>(self, f: F) -> Self
    where
        F: [const] FnOnce(&T) + [const] Destruct,
    {
        if let Ok(ref t) = self {
            f(t);
        }

        self
    }

    /// 如果是 [`Err`]，就用一个指向包含的值的引用调用一个函数。
    ///
    /// 返回原来的结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::{fs, io};
    ///
    /// fn read() -> io::Result<String> {
    ///     fs::read_to_string("address.txt")
    ///         .inspect_err(|e| eprintln!("failed to read file: {e}"))
    /// }
    /// ```
    #[inline]
    #[stable(feature = "result_option_inspect", since = "1.76.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn inspect_err<F>(self, f: F) -> Self
    where
        F: [const] FnOnce(&E) + [const] Destruct,
    {
        if let Err(ref e) = self {
            f(e);
        }

        self
    }

    /// 把 `Result<T, E>`（或 `&Result<T, E>`）转换为 `Result<&<T as Deref>::Target, &E>`。
    ///
    /// 通过 [`Deref`](crate::ops::Deref) 对原来的 [`Result`] 的 [`Ok`] 变体
    /// 进行解引用强制转换，并返回新的 [`Result`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<String, u32> = Ok("hello".to_string());
    /// let y: Result<&str, &u32> = Ok("hello");
    /// assert_eq!(x.as_deref(), y);
    ///
    /// let x: Result<String, u32> = Err(42);
    /// let y: Result<&str, &u32> = Err(&42);
    /// assert_eq!(x.as_deref(), y);
    /// ```
    #[inline]
    #[stable(feature = "inner_deref", since = "1.47.0")]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    pub const fn as_deref(&self) -> Result<&T::Target, &E>
    where
        T: [const] Deref,
    {
        self.as_ref().map(Deref::deref)
    }

    /// 把 `Result<T, E>`（或 `&mut Result<T, E>`）转换为 `Result<&mut <T as DerefMut>::Target, &mut E>`。
    ///
    /// 通过 [`DerefMut`](crate::ops::DerefMut) 对原来的 [`Result`] 的 [`Ok`] 变体
    /// 进行解引用强制转换，并返回新的 [`Result`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = "HELLO".to_string();
    /// let mut x: Result<String, u32> = Ok("hello".to_string());
    /// let y: Result<&mut str, &mut u32> = Ok(&mut s);
    /// assert_eq!(x.as_deref_mut().map(|x| { x.make_ascii_uppercase(); x }), y);
    ///
    /// let mut i = 42;
    /// let mut x: Result<String, u32> = Err(42);
    /// let y: Result<&mut str, &mut u32> = Err(&mut i);
    /// assert_eq!(x.as_deref_mut().map(|x| { x.make_ascii_uppercase(); x }), y);
    /// ```
    #[inline]
    #[stable(feature = "inner_deref", since = "1.47.0")]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    pub const fn as_deref_mut(&mut self) -> Result<&mut T::Target, &mut E>
    where
        T: [const] DerefMut,
    {
        self.as_mut().map(DerefMut::deref_mut)
    }

    /////////////////////////////////////////////////////////////////////////
    // Iterator constructors
    /////////////////////////////////////////////////////////////////////////

    /// 返回一个遍历可能包含的值的迭代器。
    ///
    /// 如果结果是 [`Result::Ok`]，迭代器产出一个值，否则不产出任何值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<u32, &str> = Ok(7);
    /// assert_eq!(x.iter().next(), Some(&7));
    ///
    /// let x: Result<u32, &str> = Err("nothing!");
    /// assert_eq!(x.iter().next(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn iter(&self) -> Iter<'_, T> {
        Iter { inner: self.as_ref().ok() }
    }

    /// 返回一个遍历可能包含的值的可变迭代器。
    ///
    /// 如果结果是 [`Result::Ok`]，迭代器产出一个值，否则不产出任何值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut x: Result<u32, &str> = Ok(7);
    /// match x.iter_mut().next() {
    ///     Some(v) => *v = 40,
    ///     None => {},
    /// }
    /// assert_eq!(x, Ok(40));
    ///
    /// let mut x: Result<u32, &str> = Err("nothing!");
    /// assert_eq!(x.iter_mut().next(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn iter_mut(&mut self) -> IterMut<'_, T> {
        IterMut { inner: self.as_mut().ok() }
    }

    /////////////////////////////////////////////////////////////////////////
    // Extract a value
    /////////////////////////////////////////////////////////////////////////

    /// 返回包含的 [`Ok`] 值，消费 `self` 值。
    ///
    /// 因为这个函数可能 panic，一般不鼓励使用它。
    /// 作为替代，请优先使用模式匹配并显式处理 [`Err`]
    /// 的情况，或者调用 [`unwrap_or`]、[`unwrap_or_else`] 或
    /// [`unwrap_or_default`]。
    ///
    /// [`unwrap_or`]: Result::unwrap_or
    /// [`unwrap_or_else`]: Result::unwrap_or_else
    /// [`unwrap_or_default`]: Result::unwrap_or_default
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值是 [`Err`]，就会 panic，panic 消息包含
    /// 传入的消息以及 [`Err`] 的内容。
    ///
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```should_panic
    /// let x: Result<u32, &str> = Err("emergency failure");
    /// x.expect("Testing expect"); // panics with `Testing expect: emergency failure`
    /// ```
    ///
    /// # <a id="recommended-message-style"></a>推荐的消息风格
    ///
    /// 我们推荐用 `expect` 的消息来描述你*预期*这个
    /// `Result` 应该是 `Ok` 的理由。
    ///
    /// ```should_panic
    /// let path = std::env::var("IMPORTANT_PATH")
    ///     .expect("env variable `IMPORTANT_PATH` should be set by `wrapper_script.sh`");
    /// ```
    ///
    /// **提示**：如果你记不住该怎么写 expect
    /// 错误消息，请记住要聚焦在“应该”这个词上，比如“环境
    /// 变量应该由某某设置”或者“给定的二进制文件应该是对
    /// 当前用户可用并且可执行的”。
    ///
    /// 关于 expect 消息风格以及我们这个推荐背后的理由的更多细节，请
    /// 参阅 [“常见的消息
    /// 风格”](../../std/error/index.html#common-message-styles) 一节，它在
    /// [`std::error`](../../std/error/index.html) 模块文档中。
    #[inline]
    #[track_caller]
    #[stable(feature = "result_expect", since = "1.4.0")]
    pub fn expect(self, msg: &str) -> T
    where
        E: fmt::Debug,
    {
        match self {
            Ok(t) => t,
            Err(e) => unwrap_failed(msg, e),
        }
    }

    /// 返回包含的 [`Ok`] 值，消费 `self` 值。
    ///
    /// 因为这个函数可能 panic，一般不鼓励使用它。
    /// panic 是为不可恢复的错误准备的，并且
    /// [可能中止整个程序][panic-abort]。
    ///
    /// 作为替代，请优先使用 [`?`（try）运算符][try-operator]，或者模式匹配
    /// 来显式处理 [`Err`] 的情况，或者调用 [`unwrap_or`]、
    /// [`unwrap_or_else`] 或 [`unwrap_or_default`]。
    ///
    /// [panic-abort]: https://doc.rust-lang.org/book/ch09-01-unrecoverable-errors-with-panic.html
    /// [try-operator]: https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html#a-shortcut-for-propagating-errors-the--operator
    /// [`unwrap_or`]: Result::unwrap_or
    /// [`unwrap_or_else`]: Result::unwrap_or_else
    /// [`unwrap_or_default`]: Result::unwrap_or_default
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值是 [`Err`]，就会 panic，并提供一个 panic 消息，
    /// 这个消息由 [`Err`] 的值提供。
    ///
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let x: Result<u32, &str> = Ok(2);
    /// assert_eq!(x.unwrap(), 2);
    /// ```
    ///
    /// ```should_panic
    /// let x: Result<u32, &str> = Err("emergency failure");
    /// x.unwrap(); // panics with `emergency failure`
    /// ```
    #[inline(always)]
    #[track_caller]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn unwrap(self) -> T
    where
        E: fmt::Debug,
    {
        match self {
            Ok(t) => t,
            Err(e) => unwrap_failed("called `Result::unwrap()` on an `Err` value", e),
        }
    }

    /// 返回包含的 [`Ok`] 值，或者一个默认值
    ///
    /// 消费 `self` 参数，然后如果是 [`Ok`]，就返回包含的
    /// 值，否则如果是 [`Err`]，就返回这个类型的
    /// 默认值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 把一个字符串转换为整数，把格式不正确的字符串
    /// 变成 0（整数的默认值）。[`parse`] 把
    /// 字符串转换为任何其他实现了 [`FromStr`] 的类型，出错时返回
    /// [`Err`]。
    ///
    /// ```
    /// let good_year_from_input = "1909";
    /// let bad_year_from_input = "190blarg";
    /// let good_year = good_year_from_input.parse().unwrap_or_default();
    /// let bad_year = bad_year_from_input.parse().unwrap_or_default();
    ///
    /// assert_eq!(1909, good_year);
    /// assert_eq!(0, bad_year);
    /// ```
    ///
    /// [`parse`]: str::parse
    /// [`FromStr`]: crate::str::FromStr
    #[inline]
    #[stable(feature = "result_unwrap_or_default", since = "1.16.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn unwrap_or_default(self) -> T
    where
        T: [const] Default + [const] Destruct,
        E: [const] Destruct,
    {
        match self {
            Ok(x) => x,
            Err(_) => Default::default(),
        }
    }

    /// 返回包含的 [`Err`] 值，消费 `self` 值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值是 [`Ok`]，就会 panic，panic 消息包含
    /// 传入的消息以及 [`Ok`] 的内容。
    ///
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```should_panic
    /// let x: Result<u32, &str> = Ok(10);
    /// x.expect_err("Testing expect_err"); // panics with `Testing expect_err: 10`
    /// ```
    #[inline]
    #[track_caller]
    #[stable(feature = "result_expect_err", since = "1.17.0")]
    pub fn expect_err(self, msg: &str) -> E
    where
        T: fmt::Debug,
    {
        match self {
            Ok(t) => unwrap_failed(msg, t),
            Err(e) => e,
        }
    }

    /// 返回包含的 [`Err`] 值，消费 `self` 值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值是 [`Ok`]，就会 panic，并提供一个自定义的 panic 消息，
    /// 这个消息由 [`Ok`] 的值提供。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```should_panic
    /// let x: Result<u32, &str> = Ok(2);
    /// x.unwrap_err(); // panics with `2`
    /// ```
    ///
    /// ```
    /// let x: Result<u32, &str> = Err("emergency failure");
    /// assert_eq!(x.unwrap_err(), "emergency failure");
    /// ```
    #[inline]
    #[track_caller]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn unwrap_err(self) -> E
    where
        T: fmt::Debug,
    {
        match self {
            Ok(t) => unwrap_failed("called `Result::unwrap_err()` on an `Ok` value", t),
            Err(e) => e,
        }
    }

    /// 返回包含的 [`Ok`] 值，但永远不会 panic。
    ///
    /// 和 [`unwrap`] 不同，这个方法已知在它所实现的
    /// 结果类型上永远不会 panic。因此，可以用它
    /// 代替 `unwrap`，作为一种可维护性保障：如果以后
    /// `Result` 的错误类型被改成一个
    /// 确实可能发生的错误，代码就会编译失败。
    ///
    /// [`unwrap`]: Result::unwrap
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// fn only_good_news() -> Result<String, !> {
    ///     Ok("this is fine".into())
    /// }
    ///
    /// let s: String = only_good_news().into_ok();
    /// println!("{s}");
    /// ```
    #[stable(feature = "unwrap_infallible", since = "1.101.0")]
    #[inline]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    pub const fn into_ok(self) -> T
    where
        E: [const] Into<!>,
    {
        match self {
            Ok(x) => x,
            Err(e) => e.into(),
        }
    }

    /// 返回包含的 [`Err`] 值，但永远不会 panic。
    ///
    /// 和 [`unwrap_err`] 不同，这个方法已知在它所实现的
    /// 结果类型上永远不会 panic。因此，可以用它
    /// 代替 `unwrap_err`，作为一种可维护性保障：如果以后
    /// `Result` 的 ok 类型被改成一个
    /// 确实可能发生的类型，代码就会编译失败。
    ///
    /// [`unwrap_err`]: Result::unwrap_err
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// fn only_bad_news() -> Result<!, String> {
    ///     Err("Oops, it failed".into())
    /// }
    ///
    /// let error: String = only_bad_news().into_err();
    /// println!("{error}");
    /// ```
    #[stable(feature = "unwrap_infallible", since = "1.101.0")]
    #[inline]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    pub const fn into_err(self) -> E
    where
        T: [const] Into<!>,
    {
        match self {
            Ok(x) => x.into(),
            Err(e) => e,
        }
    }

    ////////////////////////////////////////////////////////////////////////
    // Boolean operations on the values, eager and lazy
    /////////////////////////////////////////////////////////////////////////

    /// 如果结果是 [`Ok`]，就返回 `res`，否则返回 `self` 的 [`Err`] 值。
    ///
    /// 传给 `and` 的参数是急切求值的；如果你传递的是
    /// 一个函数调用的结果，推荐使用 [`and_then`]，它是
    /// 惰性求值的。
    ///
    /// [`and_then`]: Result::and_then
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<u32, &str> = Ok(2);
    /// let y: Result<&str, &str> = Err("late error");
    /// assert_eq!(x.and(y), Err("late error"));
    ///
    /// let x: Result<u32, &str> = Err("early error");
    /// let y: Result<&str, &str> = Ok("foo");
    /// assert_eq!(x.and(y), Err("early error"));
    ///
    /// let x: Result<u32, &str> = Err("not a 2");
    /// let y: Result<&str, &str> = Err("late error");
    /// assert_eq!(x.and(y), Err("not a 2"));
    ///
    /// let x: Result<u32, &str> = Ok(2);
    /// let y: Result<&str, &str> = Ok("different result type");
    /// assert_eq!(x.and(y), Ok("different result type"));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn and<U>(self, res: Result<U, E>) -> Result<U, E>
    where
        T: [const] Destruct,
        E: [const] Destruct,
        U: [const] Destruct,
    {
        match self {
            Ok(_) => res,
            Err(e) => Err(e),
        }
    }

    /// 如果结果是 [`Ok`]，就调用 `op`，否则返回 `self` 的 [`Err`] 值。
    ///
    ///
    /// 这个函数可以用于基于 `Result` 值的控制流。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// fn sq_then_to_string(x: u32) -> Result<String, &'static str> {
    ///     x.checked_mul(x).map(|sq| sq.to_string()).ok_or("overflowed")
    /// }
    ///
    /// assert_eq!(Ok(2).and_then(sq_then_to_string), Ok(4.to_string()));
    /// assert_eq!(Ok(1_000_000).and_then(sq_then_to_string), Err("overflowed"));
    /// assert_eq!(Err("not a number").and_then(sq_then_to_string), Err("not a number"));
    /// ```
    ///
    /// 常用于把可能返回 [`Err`] 的可能失败的操作串起来。
    ///
    /// ```
    /// use std::{io::ErrorKind, path::Path};
    ///
    /// // Note: on Windows "/" maps to "C:\"
    /// let root_modified_time = Path::new("/").metadata().and_then(|md| md.modified());
    /// assert!(root_modified_time.is_ok());
    ///
    /// let should_fail = Path::new("/bad/path").metadata().and_then(|md| md.modified());
    /// assert!(should_fail.is_err());
    /// assert_eq!(should_fail.unwrap_err().kind(), ErrorKind::NotFound);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    #[rustc_confusables("flat_map", "flatmap")]
    pub const fn and_then<U, F>(self, op: F) -> Result<U, E>
    where
        F: [const] FnOnce(T) -> Result<U, E> + [const] Destruct,
    {
        match self {
            Ok(t) => op(t),
            Err(e) => Err(e),
        }
    }

    /// 如果结果是 [`Err`]，就返回 `res`，否则返回 `self` 的 [`Ok`] 值。
    ///
    /// 传给 `or` 的参数是急切求值的；如果你传递的是
    /// 一个函数调用的结果，推荐使用 [`or_else`]，它是
    /// 惰性求值的。
    ///
    /// [`or_else`]: Result::or_else
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<u32, &str> = Ok(2);
    /// let y: Result<u32, &str> = Err("late error");
    /// assert_eq!(x.or(y), Ok(2));
    ///
    /// let x: Result<u32, &str> = Err("early error");
    /// let y: Result<u32, &str> = Ok(2);
    /// assert_eq!(x.or(y), Ok(2));
    ///
    /// let x: Result<u32, &str> = Err("not a 2");
    /// let y: Result<u32, &str> = Err("late error");
    /// assert_eq!(x.or(y), Err("late error"));
    ///
    /// let x: Result<u32, &str> = Ok(2);
    /// let y: Result<u32, &str> = Ok(100);
    /// assert_eq!(x.or(y), Ok(2));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn or<F>(self, res: Result<T, F>) -> Result<T, F>
    where
        T: [const] Destruct,
        E: [const] Destruct,
        F: [const] Destruct,
    {
        match self {
            Ok(v) => Ok(v),
            Err(_) => res,
        }
    }

    /// 如果结果是 [`Err`]，就调用 `op`，否则返回 `self` 的 [`Ok`] 值。
    ///
    /// 这个函数可以用于基于结果值的控制流。
    ///
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// fn sq(x: u32) -> Result<u32, u32> { Ok(x * x) }
    /// fn err(x: u32) -> Result<u32, u32> { Err(x) }
    ///
    /// assert_eq!(Ok(2).or_else(sq).or_else(sq), Ok(2));
    /// assert_eq!(Ok(2).or_else(err).or_else(sq), Ok(2));
    /// assert_eq!(Err(3).or_else(sq).or_else(err), Ok(9));
    /// assert_eq!(Err(3).or_else(err).or_else(err), Err(3));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn or_else<F, O>(self, op: O) -> Result<T, F>
    where
        O: [const] FnOnce(E) -> Result<T, F> + [const] Destruct,
    {
        match self {
            Ok(t) => Ok(t),
            Err(e) => op(e),
        }
    }

    /// 返回包含的 [`Ok`] 值，或者一个提供的默认值。
    ///
    /// 传给 `unwrap_or` 的参数是急切求值的；如果你传递的是
    /// 一个函数调用的结果，推荐使用 [`unwrap_or_else`]，
    /// 它是惰性求值的。
    ///
    /// [`unwrap_or_else`]: Result::unwrap_or_else
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let default = 2;
    /// let x: Result<u32, &str> = Ok(9);
    /// assert_eq!(x.unwrap_or(default), 9);
    ///
    /// let x: Result<u32, &str> = Err("error");
    /// assert_eq!(x.unwrap_or(default), default);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn unwrap_or(self, default: T) -> T
    where
        T: [const] Destruct,
        E: [const] Destruct,
    {
        match self {
            Ok(t) => t,
            Err(_) => default,
        }
    }

    /// 返回包含的 [`Ok`] 值，或者用闭包计算它。
    ///
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// fn count(x: &str) -> usize { x.len() }
    ///
    /// assert_eq!(Ok(2).unwrap_or_else(count), 2);
    /// assert_eq!(Err("foo").unwrap_or_else(count), 3);
    /// ```
    #[inline]
    #[track_caller]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_result_trait_fn", issue = "144211")]
    pub const fn unwrap_or_else<F>(self, op: F) -> T
    where
        F: [const] FnOnce(E) -> T + [const] Destruct,
    {
        match self {
            Ok(t) => t,
            Err(e) => op(e),
        }
    }

    /// 返回包含的 [`Ok`] 值，消费 `self` 值，
    /// 而不检查这个值不是 [`Err`]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 对 [`Err`] 调用这个方法是*[未定义行为][undefined behavior]*。
    ///
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<u32, &str> = Ok(2);
    /// assert_eq!(unsafe { x.unwrap_unchecked() }, 2);
    /// ```
    ///
    /// ```no_run
    /// let x: Result<u32, &str> = Err("emergency failure");
    /// unsafe { x.unwrap_unchecked() }; // Undefined behavior!
    /// ```
    #[inline]
    #[track_caller]
    #[stable(feature = "option_result_unwrap_unchecked", since = "1.58.0")]
    #[rustc_const_unstable(feature = "const_result_unwrap_unchecked", issue = "148714")]
    pub const unsafe fn unwrap_unchecked(self) -> T {
        match self {
            Ok(t) => t,
            Err(e) => {
                // FIXME(const-hack): to avoid E: const Destruct bound
                super::mem::forget(e);
                // SAFETY: the safety contract must be upheld by the caller.
                unsafe { hint::unreachable_unchecked() }
            }
        }
    }

    /// 返回包含的 [`Err`] 值，消费 `self` 值，
    /// 而不检查这个值不是 [`Ok`]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 对 [`Ok`] 调用这个方法是*[未定义行为][undefined behavior]*。
    ///
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// let x: Result<u32, &str> = Ok(2);
    /// unsafe { x.unwrap_err_unchecked() }; // Undefined behavior!
    /// ```
    ///
    /// ```
    /// let x: Result<u32, &str> = Err("emergency failure");
    /// assert_eq!(unsafe { x.unwrap_err_unchecked() }, "emergency failure");
    /// ```
    #[inline]
    #[track_caller]
    #[stable(feature = "option_result_unwrap_unchecked", since = "1.58.0")]
    #[rustc_const_unstable(feature = "const_result_unwrap_unchecked", issue = "148714")]
    pub const unsafe fn unwrap_err_unchecked(self) -> E
    where
        T: [const] Destruct,
        E: [const] Destruct,
    {
        match self {
            // SAFETY: the safety contract must be upheld by the caller.
            Ok(_) => unsafe { hint::unreachable_unchecked() },
            Err(e) => e,
        }
    }
}

impl<T, E> Result<&T, E> {
    /// 把 `Result<&T, E>` 映射为 `Result<T, E>`，做法是复制
    /// `Ok` 部分的内容。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let val = 12;
    /// let x: Result<&i32, i32> = Ok(&val);
    /// assert_eq!(x, Ok(&12));
    /// let copied = x.copied();
    /// assert_eq!(copied, Ok(12));
    /// ```
    #[inline]
    #[stable(feature = "result_copied", since = "1.59.0")]
    #[rustc_const_stable(feature = "const_result", since = "1.83.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    pub const fn copied(self) -> Result<T, E>
    where
        T: Copy,
    {
        // FIXME(const-hack): this implementation, which sidesteps using `Result::map` since it's not const
        // ready yet, should be reverted when possible to avoid code repetition
        match self {
            Ok(&v) => Ok(v),
            Err(e) => Err(e),
        }
    }

    /// 把 `Result<&T, E>` 映射为 `Result<T, E>`，做法是克隆
    /// `Ok` 部分的内容。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let val = 12;
    /// let x: Result<&i32, i32> = Ok(&val);
    /// assert_eq!(x, Ok(&12));
    /// let cloned = x.cloned();
    /// assert_eq!(cloned, Ok(12));
    /// ```
    #[inline]
    #[stable(feature = "result_cloned", since = "1.59.0")]
    #[expect(clippy::map_clone, reason = "implements Result::cloned")]
    pub fn cloned(self) -> Result<T, E>
    where
        T: Clone,
    {
        self.map(|t| t.clone())
    }
}

impl<T, E> Result<&mut T, E> {
    /// 把 `Result<&mut T, E>` 映射为 `Result<T, E>`，做法是复制
    /// `Ok` 部分的内容。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut val = 12;
    /// let x: Result<&mut i32, i32> = Ok(&mut val);
    /// assert_eq!(x, Ok(&mut 12));
    /// let copied = x.copied();
    /// assert_eq!(copied, Ok(12));
    /// ```
    #[inline]
    #[stable(feature = "result_copied", since = "1.59.0")]
    #[rustc_const_stable(feature = "const_result", since = "1.83.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    pub const fn copied(self) -> Result<T, E>
    where
        T: Copy,
    {
        // FIXME(const-hack): this implementation, which sidesteps using `Result::map` since it's not const
        // ready yet, should be reverted when possible to avoid code repetition
        match self {
            Ok(&mut v) => Ok(v),
            Err(e) => Err(e),
        }
    }

    /// 把 `Result<&mut T, E>` 映射为 `Result<T, E>`，做法是克隆
    /// `Ok` 部分的内容。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut val = 12;
    /// let x: Result<&mut i32, i32> = Ok(&mut val);
    /// assert_eq!(x, Ok(&mut 12));
    /// let cloned = x.cloned();
    /// assert_eq!(cloned, Ok(12));
    /// ```
    #[inline]
    #[stable(feature = "result_cloned", since = "1.59.0")]
    pub fn cloned(self) -> Result<T, E>
    where
        T: Clone,
    {
        self.map(|t| t.clone())
    }
}

impl<T, E> Result<Option<T>, E> {
    /// 把一个 `Option` 的 `Result` 转置为一个 `Result` 的 `Option`。
    ///
    /// `Ok(None)` 会被映射为 `None`。
    /// `Ok(Some(_))` 和 `Err(_)` 会被映射为 `Some(Ok(_))` 和 `Some(Err(_))`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #[derive(Debug, Eq, PartialEq)]
    /// struct SomeErr;
    ///
    /// let x: Result<Option<i32>, SomeErr> = Ok(Some(5));
    /// let y: Option<Result<i32, SomeErr>> = Some(Ok(5));
    /// assert_eq!(x.transpose(), y);
    /// ```
    #[inline]
    #[stable(feature = "transpose_result", since = "1.33.0")]
    #[rustc_const_stable(feature = "const_result", since = "1.83.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    pub const fn transpose(self) -> Option<Result<T, E>> {
        match self {
            Ok(Some(x)) => Some(Ok(x)),
            Ok(None) => None,
            Err(e) => Some(Err(e)),
        }
    }
}

impl<T, E> Result<Result<T, E>, E> {
    /// 把 `Result<Result<T, E>, E>` 转换为 `Result<T, E>`
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<Result<&'static str, u32>, u32> = Ok(Ok("hello"));
    /// assert_eq!(Ok("hello"), x.flatten());
    ///
    /// let x: Result<Result<&'static str, u32>, u32> = Ok(Err(6));
    /// assert_eq!(Err(6), x.flatten());
    ///
    /// let x: Result<Result<&'static str, u32>, u32> = Err(6);
    /// assert_eq!(Err(6), x.flatten());
    /// ```
    ///
    /// 摊平一次只会去掉一层嵌套：
    ///
    /// ```
    /// let x: Result<Result<Result<&'static str, u32>, u32>, u32> = Ok(Ok(Ok("hello")));
    /// assert_eq!(Ok(Ok("hello")), x.flatten());
    /// assert_eq!(Ok("hello"), x.flatten().flatten());
    /// ```
    #[inline]
    #[stable(feature = "result_flattening", since = "1.89.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    #[rustc_const_stable(feature = "result_flattening", since = "1.89.0")]
    pub const fn flatten(self) -> Result<T, E> {
        // FIXME(const-hack): could be written with `and_then`
        match self {
            Ok(inner) => inner,
            Err(e) => Err(e),
        }
    }
}

// This is a separate function to reduce the code size of the methods
//
// Take `error` by value so that `unwrap` doesn't need to include a landing pad to drop `error`
// during unwinding. This reduces the size of `unwrap` and allows it to be MIR inlined.
#[cfg(not(panic = "immediate-abort"))]
#[rustc_no_mir_inline]
#[cold]
#[track_caller]
fn unwrap_failed<T: fmt::Debug>(msg: &str, error: T) -> ! {
    // Do the actual formatting with a `&dyn Debug` to reduce code size.
    #[inline(never)]
    #[cold]
    #[track_caller]
    fn unwrap_failed_inner(msg: &str, error: &dyn fmt::Debug) -> ! {
        panic!("{msg}: {error:?}")
    }
    unwrap_failed_inner(msg, &error)
}

// This is a separate function to avoid constructing a `dyn Debug`
// that gets immediately thrown away, since vtables don't get cleaned up
// by dead code elimination if a trait object is constructed even if it goes
// unused
#[cfg(panic = "immediate-abort")]
#[inline]
#[cold]
#[track_caller]
const fn unwrap_failed<T>(_msg: &str, _error: T) -> ! {
    panic!()
}

/////////////////////////////////////////////////////////////////////////////
// Trait implementations
/////////////////////////////////////////////////////////////////////////////

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, E> Clone for Result<T, E>
where
    T: Clone,
    E: Clone,
{
    #[inline]
    fn clone(&self) -> Self {
        match self {
            Ok(x) => Ok(x.clone()),
            Err(x) => Err(x.clone()),
        }
    }

    #[inline]
    fn clone_from(&mut self, source: &Self) {
        match (self, source) {
            (Ok(to), Ok(from)) => to.clone_from(from),
            (Err(to), Err(from)) => to.clone_from(from),
            (to, from) => *to = from.clone(),
        }
    }
}

#[unstable(feature = "ergonomic_clones", issue = "132290")]
impl<T, E> crate::clone::UseCloned for Result<T, E>
where
    T: crate::clone::UseCloned,
    E: crate::clone::UseCloned,
{
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, E> IntoIterator for Result<T, E> {
    type Item = T;
    type IntoIter = IntoIter<T>;

    /// 返回一个遍历可能包含的值的消费迭代器。
    ///
    /// 如果结果是 [`Result::Ok`]，迭代器产出一个值，否则不产出任何值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Result<u32, &str> = Ok(5);
    /// let v: Vec<u32> = x.into_iter().collect();
    /// assert_eq!(v, [5]);
    ///
    /// let x: Result<u32, &str> = Err("nothing!");
    /// let v: Vec<u32> = x.into_iter().collect();
    /// assert_eq!(v, []);
    /// ```
    #[inline]
    fn into_iter(self) -> IntoIter<T> {
        IntoIter { inner: self.ok() }
    }
}

#[stable(since = "1.4.0", feature = "result_iter")]
impl<'a, T, E> IntoIterator for &'a Result<T, E> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

#[stable(since = "1.4.0", feature = "result_iter")]
impl<'a, T, E> IntoIterator for &'a mut Result<T, E> {
    type Item = &'a mut T;
    type IntoIter = IterMut<'a, T>;

    fn into_iter(self) -> IterMut<'a, T> {
        self.iter_mut()
    }
}

/////////////////////////////////////////////////////////////////////////////
// The Result Iterators
/////////////////////////////////////////////////////////////////////////////

/// 一个遍历对 [`Result`] 的 [`Ok`] 变体的引用的迭代器。
///
/// 如果结果是 [`Ok`]，迭代器产出一个值，否则不产出任何值。
///
/// 由 [`Result::iter`] 创建。
#[derive(Debug)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct Iter<'a, T: 'a> {
    inner: Option<&'a T>,
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    #[inline]
    fn next(&mut self) -> Option<&'a T> {
        self.inner.take()
    }
    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = if self.inner.is_some() { 1 } else { 0 };
        (n, Some(n))
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T> DoubleEndedIterator for Iter<'a, T> {
    #[inline]
    fn next_back(&mut self) -> Option<&'a T> {
        self.inner.take()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> ExactSizeIterator for Iter<'_, T> {}

#[stable(feature = "fused", since = "1.26.0")]
impl<T> FusedIterator for Iter<'_, T> {}

#[unstable(feature = "trusted_len", issue = "37572")]
unsafe impl<A> TrustedLen for Iter<'_, A> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> Clone for Iter<'_, T> {
    #[inline]
    fn clone(&self) -> Self {
        Iter { inner: self.inner }
    }
}

/// 一个遍历对 [`Result`] 的 [`Ok`] 变体的可变引用的迭代器。
///
/// 由 [`Result::iter_mut`] 创建。
#[derive(Debug)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct IterMut<'a, T: 'a> {
    inner: Option<&'a mut T>,
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = &'a mut T;

    #[inline]
    fn next(&mut self) -> Option<&'a mut T> {
        self.inner.take()
    }
    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = if self.inner.is_some() { 1 } else { 0 };
        (n, Some(n))
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T> DoubleEndedIterator for IterMut<'a, T> {
    #[inline]
    fn next_back(&mut self) -> Option<&'a mut T> {
        self.inner.take()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> ExactSizeIterator for IterMut<'_, T> {}

#[stable(feature = "fused", since = "1.26.0")]
impl<T> FusedIterator for IterMut<'_, T> {}

#[unstable(feature = "trusted_len", issue = "37572")]
unsafe impl<A> TrustedLen for IterMut<'_, A> {}

/// 一个遍历 [`Result`] 的 [`Ok`] 变体中的值的迭代器。
///
/// 如果结果是 [`Ok`]，迭代器产出一个值，否则不产出任何值。
///
/// 这个结构由 [`into_iter`] 方法创建，它属于
/// [`Result`]（由 [`IntoIterator`] trait 提供）。
///
/// [`into_iter`]: IntoIterator::into_iter
#[derive(Clone, Debug)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct IntoIter<T> {
    inner: Option<T>,
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> Iterator for IntoIter<T> {
    type Item = T;

    #[inline]
    fn next(&mut self) -> Option<T> {
        self.inner.take()
    }
    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = if self.inner.is_some() { 1 } else { 0 };
        (n, Some(n))
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> DoubleEndedIterator for IntoIter<T> {
    #[inline]
    fn next_back(&mut self) -> Option<T> {
        self.inner.take()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> ExactSizeIterator for IntoIter<T> {}

#[stable(feature = "fused", since = "1.26.0")]
impl<T> FusedIterator for IntoIter<T> {}

#[unstable(feature = "trusted_len", issue = "37572")]
unsafe impl<A> TrustedLen for IntoIter<A> {}

/////////////////////////////////////////////////////////////////////////////
// FromIterator
/////////////////////////////////////////////////////////////////////////////

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, E, V: FromIterator<T>> FromIterator<Result<T, E>> for Result<V, E> {
    /// 取出 `Iterator` 中的每个元素：如果它是 `Err`，就不再
    /// 取出更多的元素，并返回这个 `Err`。如果没有出现 `Err`，就返回
    /// 一个包含每个 `Result` 的值的容器。
    ///
    /// 下面是一个例子，它给向量中的每个整数加一，
    /// 并检查是否溢出：
    ///
    /// ```
    /// let v = vec![1, 2];
    /// let res: Result<Vec<u32>, &'static str> = v.iter().map(|x: &u32|
    ///     x.checked_add(1).ok_or("Overflow!")
    /// ).collect();
    /// assert_eq!(res, Ok(vec![2, 3]));
    /// ```
    ///
    /// 下面是另一个例子，它试图从另一个整数列表中
    /// 逐个减一，这次检查是否下溢：
    ///
    /// ```
    /// let v = vec![1, 2, 0];
    /// let res: Result<Vec<u32>, &'static str> = v.iter().map(|x: &u32|
    ///     x.checked_sub(1).ok_or("Underflow!")
    /// ).collect();
    /// assert_eq!(res, Err("Underflow!"));
    /// ```
    ///
    /// 下面是上一个例子的一个变体，它表明在第一个
    /// `Err` 之后，就不会再从 `iter` 中取出更多的元素。
    ///
    /// ```
    /// let v = vec![3, 2, 1, 10];
    /// let mut shared = 0;
    /// let res: Result<Vec<u32>, &'static str> = v.iter().map(|x: &u32| {
    ///     shared += x;
    ///     x.checked_sub(2).ok_or("Underflow!")
    /// }).collect();
    /// assert_eq!(res, Err("Underflow!"));
    /// assert_eq!(shared, 6);
    /// ```
    ///
    /// 由于第三个元素导致了下溢，后面的元素都没有被取出，
    /// 所以 `shared` 的最终值是 6（= `3 + 2 + 1`），而不是 16。
    #[inline]
    fn from_iter<I: IntoIterator<Item = Result<T, E>>>(iter: I) -> Result<V, E> {
        iter::try_process(iter.into_iter(), |i| i.collect())
    }
}

#[unstable(feature = "try_trait_v2", issue = "84277", old_name = "try_trait")]
#[rustc_const_unstable(feature = "const_try", issue = "74935")]
const impl<T, E> ops::Try for Result<T, E> {
    type Output = T;
    type Residual = Result<!, E>;

    #[inline]
    fn from_output(output: Self::Output) -> Self {
        Ok(output)
    }

    #[inline]
    fn branch(self) -> ControlFlow<Self::Residual, Self::Output> {
        match self {
            Ok(v) => ControlFlow::Continue(v),
            Err(e) => ControlFlow::Break(Err(e)),
        }
    }
}

#[unstable(feature = "try_trait_v2", issue = "84277", old_name = "try_trait")]
#[rustc_const_unstable(feature = "const_try", issue = "74935")]
const impl<T, E, F: [const] From<E>> ops::FromResidual<Result<!, E>> for Result<T, F> {
    #[inline]
    #[track_caller]
    fn from_residual(residual: Result<!, E>) -> Self {
        match residual {
            Err(e) => Err(From::from(e)),
        }
    }
}
#[diagnostic::do_not_recommend]
#[unstable(feature = "try_trait_v2_yeet", issue = "96374")]
#[rustc_const_unstable(feature = "const_try", issue = "74935")]
const impl<T, E, F: [const] From<E>> ops::FromResidual<ops::Yeet<E>> for Result<T, F> {
    #[inline]
    fn from_residual(ops::Yeet(e): ops::Yeet<E>) -> Self {
        Err(From::from(e))
    }
}

#[unstable(feature = "try_trait_v2_residual", issue = "91285")]
#[rustc_const_unstable(feature = "const_try", issue = "74935")]
const impl<T, E> ops::Residual<T> for Result<!, E> {
    type TryType = Result<T, E>;
}
