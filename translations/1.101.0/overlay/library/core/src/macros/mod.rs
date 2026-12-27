#[doc = include_str!("panic.md")]
#[macro_export]
#[rustc_builtin_macro(core_panic)]
#[allow_internal_unstable(edition_panic)]
#[stable(feature = "core", since = "1.6.0")]
#[rustc_diagnostic_item = "core_panic_macro"]
macro_rules! panic {
    // Expands to either `$crate::panic::panic_2015` or `$crate::panic::panic_2021`
    // depending on the edition of the caller.
    ($($arg:tt)*) => {
        /* compiler built-in */
    };
}

/// 断言两个表达式相等（使用 [`PartialEq`]）。
///
/// 无论是调试构建还是发布构建，都会检查断言，而且不能
/// 关闭。对于默认在发布构建中关闭的断言，请参见 [`debug_assert_eq!`]。
/// 关闭。
///
/// [`debug_assert_eq!`]: crate::debug_assert_eq
///
/// 如果发生 panic，此宏会打印表达式的值及其
/// 调试格式。
///
/// 和 [`assert!`] 一样，此宏还有另一种写法，可以提供自定义的
/// panic 消息。
///
/// # <a id="examples"></a>示例
///
/// ```
/// let a = 3;
/// let b = 1 + 2;
/// assert_eq!(a, b);
///
/// assert_eq!(a, b, "we are testing addition with {} and {}", a, b);
/// ```
#[macro_export]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "assert_eq_macro"]
#[allow_internal_unstable(panic_internals)]
#[rustc_diagnostic_opaque]
macro_rules! assert_eq {
    ($left:expr, $right:expr $(,)?) => {{
        match (&$left, &$right) {
            (left_val, right_val) => {
                if !(*left_val == *right_val) {
                    let kind = $crate::panicking::AssertKind::Eq;
                    // The reborrows below are intentional. Without them, the stack slot for the
                    // borrow is initialized even before the values are compared, leading to a
                    // noticeable slow down.
                    $crate::panicking::assert_failed(kind, &*left_val, &*right_val, $crate::option::Option::None);
                }
            }
        }
    }};
    ($left:expr, $right:expr, $($arg:tt)+) => {{
        match (&$left, &$right) {
            (left_val, right_val) => {
                if !(*left_val == *right_val) {
                    let kind = $crate::panicking::AssertKind::Eq;
                    // The reborrows below are intentional. Without them, the stack slot for the
                    // borrow is initialized even before the values are compared, leading to a
                    // noticeable slow down.
                    $crate::panicking::assert_failed(kind, &*left_val, &*right_val, $crate::option::Option::Some($crate::format_args!($($arg)+)));
                }
            }
        }
    }};
}

/// 断言两个表达式不相等（使用 [`PartialEq`]）。
///
/// 无论是调试构建还是发布构建，都会检查断言，而且不能
/// 关闭。对于默认在发布构建中关闭的断言，请参见 [`debug_assert_ne!`]。
/// 关闭。
///
/// [`debug_assert_ne!`]: crate::debug_assert_ne
///
/// 如果发生 panic，此宏会打印表达式的值及其
/// 调试格式。
///
/// 和 [`assert!`] 一样，此宏还有另一种写法，可以提供自定义的
/// panic 消息。
///
/// # <a id="examples"></a>示例
///
/// ```
/// let a = 3;
/// let b = 2;
/// assert_ne!(a, b);
///
/// assert_ne!(a, b, "we are testing that the values are not equal");
/// ```
#[macro_export]
#[stable(feature = "assert_ne", since = "1.13.0")]
#[rustc_diagnostic_item = "assert_ne_macro"]
#[allow_internal_unstable(panic_internals)]
#[rustc_diagnostic_opaque]
macro_rules! assert_ne {
    ($left:expr, $right:expr $(,)?) => {{
        match (&$left, &$right) {
            (left_val, right_val) => {
                if *left_val == *right_val {
                    let kind = $crate::panicking::AssertKind::Ne;
                    // The reborrows below are intentional. Without them, the stack slot for the
                    // borrow is initialized even before the values are compared, leading to a
                    // noticeable slow down.
                    $crate::panicking::assert_failed(kind, &*left_val, &*right_val, $crate::option::Option::None);
                }
            }
        }
    }};
    ($left:expr, $right:expr, $($arg:tt)+) => {{
        match (&($left), &($right)) {
            (left_val, right_val) => {
                if *left_val == *right_val {
                    let kind = $crate::panicking::AssertKind::Ne;
                    // The reborrows below are intentional. Without them, the stack slot for the
                    // borrow is initialized even before the values are compared, leading to a
                    // noticeable slow down.
                    $crate::panicking::assert_failed(kind, &*left_val, &*right_val, $crate::option::Option::Some($crate::format_args!($($arg)+)));
                }
            }
        }
    }};
}

/// 断言一个表达式是否符合给定的模式。
///
/// 与 `assert!(matches!(value, pattern))` 相比，通常更适合用此宏，因为它能打印
/// 实际值的调试格式，让你看出它的形状为何不符合预期。相比之下，
/// 使用 [`assert!`] 只会显示结果不符合预期，却不会说明原因。
///
/// 模式语法与 match 分支和 `matches!` 宏中的完全相同。
/// 还可以使用可选的 if 守卫（额外条件），要求匹配到的值同时满足其他条件；
/// 否则此宏会触发 panic。
///
/// 无论是调试构建还是发布构建，都会检查断言，而且不能
/// 关闭。对于默认在发布构建中关闭的断言，请参见 [`debug_assert_matches!`]。
/// 关闭。
///
/// [`debug_assert_matches!`]: crate::debug_assert_matches
///
/// 如果发生 panic，此宏会打印表达式的值及其调试格式。
///
/// 和 [`assert!`] 一样，此宏还有另一种写法，可以提供自定义的 panic 消息。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::assert_matches;
///
/// let a = Some(345);
/// let b = Some(56);
/// assert_matches!(a, Some(_));
/// assert_matches!(b, Some(_));
///
/// assert_matches!(a, Some(345));
/// assert_matches!(a, Some(345) | None);
///
/// // assert_matches!(a, None); // panics
/// // assert_matches!(b, Some(345)); // panics
/// // assert_matches!(b, Some(345) | None); // panics
///
/// assert_matches!(a, Some(x) if x > 100);
/// // assert_matches!(a, Some(x) if x < 100); // panics
/// ```
#[stable(feature = "assert_matches", since = "1.96.0")]
#[rustc_diagnostic_item = "assert_matches_macro"]
#[allow_internal_unstable(panic_internals)]
#[rustc_macro_transparency = "semiopaque"]
pub macro assert_matches {
    ($left:expr, $(|)? $( $pattern:pat_param )|+ $( if $guard: expr )? $(,)?) => {{
        match $left {
            $( $pattern )|+ $( if $guard )? => {}
            ref left_val => {
                $crate::panicking::assert_matches_failed(
                    left_val,
                    $crate::stringify!($($pattern)|+ $(if $guard)?),
                    $crate::option::Option::None
                );
            }
        }
    }},
    ($left:expr, $(|)? $( $pattern:pat_param )|+ $( if $guard: expr )?, $($arg:tt)+) => {{
        match $left {
            $( $pattern )|+ $( if $guard )? => {}
            ref left_val => {
                $crate::panicking::assert_matches_failed(
                    left_val,
                    $crate::stringify!($($pattern)|+ $(if $guard)?),
                    $crate::option::Option::Some($crate::format_args!($($arg)+))
                );
            }
        }
    }},
}

/// 在编译时根据 `cfg` 条件选择代码。
///
/// 此宏会在编译时依次检查一系列 `cfg` 条件，
/// 选出第一个为真的条件，并生成由该
/// 条件保护的代码。其他条件保护的代码不会生成。
///
/// 可以在末尾加上可选的 `_` 通配模式，指定备用分支。如果
/// 所有条件都不为真，就会生成 [`compile_error`]。
///
/// # <a id="example"></a>示例
///
/// ```
/// cfg_select! {
///     unix => {
///         fn foo() { /* unix specific functionality */ }
///     }
///     target_pointer_width = "32" => {
///         fn foo() { /* non-unix, 32-bit functionality */ }
///     }
///     _ => {
///         fn foo() { /* fallback implementation */ }
///     }
/// }
/// ```
///
/// `cfg_select!` 宏也可以放在表达式的位置使用，右侧可以带花括号，也可以不带：
/// 右侧：
///
/// ```
/// let _some_string = cfg_select! {
///     unix => "With great power comes great electricity bills",
///     _ => { "Behind every successful diet is an unwatched pizza" }
/// };
/// ```
#[stable(feature = "cfg_select", since = "1.95.0")]
#[doc(alias = "cfg_if", alias = "cfg-if")]
#[rustc_diagnostic_item = "cfg_select"]
#[rustc_builtin_macro]
pub macro cfg_select($($tt:tt)*) {
    /* compiler built-in */
}

/// 在运行时断言一个布尔表达式为 `true`。
///
/// 此宏会调用 [`panic!`] 宏，条件是给定的表达式在运行时无法
/// 计算为 `true`。
///
/// 和 [`assert!`] 一样，此宏还有另一种写法，可以提供自定义的 panic
/// 消息。
///
/// # <a id="uses"></a>用途
///
/// 与 [`assert!`] 不同，默认情况下，`debug_assert!` 语句只在未
/// 优化的构建中启用。优化后的构建不会运行
/// `debug_assert!` 语句，除非把 `-C debug-assertions` 传给
/// 编译器。这样，`debug_assert!` 就适合用来做一些检查：它们
/// 放在发布构建里太耗费资源，但在开发时可能有帮助。
/// `debug_assert!` 展开后的结果始终会进行类型检查。
///
/// 不执行检查的断言会让程序在状态不一致时继续
/// 运行，可能造成意外结果；但只要这只发生在安全代码中，就不会引入
/// 不安全性。不过，通常无法测出断言带来的性能开销。
/// 因此，只有经过充分的性能分析后，才建议把 [`assert!`]
/// 换成 `debug_assert!`；
/// 更重要的是，只能在安全代码中这样做！
///
/// # <a id="examples"></a>示例
///
/// ```
/// // the panic message for these assertions is the stringified value of the
/// // expression given.
/// debug_assert!(true);
///
/// fn some_expensive_computation() -> bool {
///     // Some expensive computation here
///     true
/// }
/// debug_assert!(some_expensive_computation());
///
/// // assert with a custom message
/// let x = true;
/// debug_assert!(x, "x wasn't true!");
///
/// let a = 3; let b = 27;
/// debug_assert!(a + b == 30, "a = {}, b = {}", a, b);
/// ```
#[macro_export]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "debug_assert_macro"]
#[allow_internal_unstable(edition_panic)]
#[rustc_diagnostic_opaque]
macro_rules! debug_assert {
    ($($arg:tt)*) => {
        if $crate::cfg!(debug_assertions) {
            $crate::assert!($($arg)*);
        }
    };
}

/// 断言两个表达式相等。
///
/// 如果发生 panic，此宏会打印表达式的值及其
/// 调试格式。
///
/// 与 [`assert_eq!`] 不同，默认情况下，`debug_assert_eq!` 语句只在未
/// 优化的构建中启用。优化后的构建不会运行
/// `debug_assert_eq!` 语句，除非把 `-C debug-assertions` 传给
/// 编译器。这样，`debug_assert_eq!` 就适合用来做一些检查：它们
/// 放在发布构建里太耗费资源，但在开发时可能有帮助。
/// `debug_assert_eq!` 展开后的结果始终会进行类型检查。
///
/// # <a id="examples"></a>示例
///
/// ```
/// let a = 3;
/// let b = 1 + 2;
/// debug_assert_eq!(a, b);
/// ```
#[macro_export]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "debug_assert_eq_macro"]
macro_rules! debug_assert_eq {
    ($($arg:tt)*) => {
        if $crate::cfg!(debug_assertions) {
            $crate::assert_eq!($($arg)*);
        }
    };
}

/// 断言两个表达式不相等。
///
/// 如果发生 panic，此宏会打印表达式的值及其
/// 调试格式。
///
/// 与 [`assert_ne!`] 不同，默认情况下，`debug_assert_ne!` 语句只在未
/// 优化的构建中启用。优化后的构建不会运行
/// `debug_assert_ne!` 语句，除非把 `-C debug-assertions` 传给
/// 编译器。这样，`debug_assert_ne!` 就适合用来做一些检查：它们
/// 放在发布构建里太耗费资源，但在开发时可能有帮助。
/// `debug_assert_ne!` 展开后的结果始终会进行类型检查。
///
/// # <a id="examples"></a>示例
///
/// ```
/// let a = 3;
/// let b = 2;
/// debug_assert_ne!(a, b);
/// ```
#[macro_export]
#[stable(feature = "assert_ne", since = "1.13.0")]
#[rustc_diagnostic_item = "debug_assert_ne_macro"]
macro_rules! debug_assert_ne {
    ($($arg:tt)*) => {
        if $crate::cfg!(debug_assertions) {
            $crate::assert_ne!($($arg)*);
        }
    };
}

/// 断言一个表达式是否符合给定的模式。
///
/// 与 `debug_assert!(matches!(value, pattern))` 相比，通常更适合用此宏，因为它能
/// 打印实际值的调试格式，让你看出它的形状为何不符合预期。相比之下，
/// 使用 [`debug_assert!`] 只会显示结果不符合预期，却不会说明原因。
///
/// 模式语法与 match 分支和 `matches!` 宏中的完全相同。
/// 还可以使用可选的 if 守卫（额外条件），要求匹配到的值同时满足其他条件；
/// 否则此宏会触发 panic。
///
/// 如果发生 panic，此宏会打印表达式的值及其调试格式。
///
/// 和 [`assert!`] 一样，此宏还有另一种写法，可以提供自定义的 panic 消息。
///
/// 与 [`assert_matches!`] 不同，默认情况下，`debug_assert_matches!` 语句只在未优化的
/// 构建中启用。优化后的构建不会运行 `debug_assert_matches!` 语句，除非
/// 把 `-C debug-assertions` 传给编译器。这样，`debug_assert_matches!` 就适合用来做一些检查：
/// 它们放在发布构建里太耗费资源，但在开发时可能有帮助。
/// `debug_assert_matches!` 展开后的结果始终会进行类型检查。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::debug_assert_matches;
///
/// let a = Some(345);
/// let b = Some(56);
/// debug_assert_matches!(a, Some(_));
/// debug_assert_matches!(b, Some(_));
///
/// debug_assert_matches!(a, Some(345));
/// debug_assert_matches!(a, Some(345) | None);
///
/// // debug_assert_matches!(a, None); // panics
/// // debug_assert_matches!(b, Some(345)); // panics
/// // debug_assert_matches!(b, Some(345) | None); // panics
///
/// debug_assert_matches!(a, Some(x) if x > 100);
/// // debug_assert_matches!(a, Some(x) if x < 100); // panics
/// ```
#[stable(feature = "assert_matches", since = "1.96.0")]
#[rustc_diagnostic_item = "debug_assert_matches_macro"]
#[allow_internal_unstable(assert_matches)]
#[rustc_macro_transparency = "semiopaque"]
pub macro debug_assert_matches($($arg:tt)*) {
    if $crate::cfg!(debug_assertions) {
        $crate::assert_matches!($($arg)*);
    }
}

/// 返回给定表达式是否符合指定模式。
///
/// 模式语法与 match 分支中的完全相同。
/// 可以使用可选的 if 守卫（额外条件），要求匹配到的值同时满足其他条件；否则此宏会
/// 返回 `false`。
///
/// 检查一个值是否符合某个模式时，通常更适合使用
/// [`assert_matches!`]，因为断言失败时，它会打印该值的调试格式
/// 。
///
/// # <a id="examples"></a>示例
///
/// ```
/// let foo = 'f';
/// assert!(matches!(foo, 'A'..='Z' | 'a'..='z'));
///
/// let bar = Some(4);
/// assert!(matches!(bar, Some(x) if x > 2));
/// ```
#[macro_export]
#[stable(feature = "matches_macro", since = "1.42.0")]
#[rustc_diagnostic_item = "matches_macro"]
#[allow_internal_unstable(non_exhaustive_omitted_patterns_lint, stmt_expr_attributes)]
#[rustc_diagnostic_opaque]
macro_rules! matches {
    ($expression:expr, $pattern:pat $(if $guard:expr)? $(,)?) => {
        #[allow(non_exhaustive_omitted_patterns)]
        match $expression {
            $pattern $(if $guard)? => true,
            _ => false
        }
    };
}

/// 解开一个 result，或向上传递其中的错误。
///
/// 添加 [`?` 运算符][propagating-errors] 是为了取代 `try!`；
/// 现在应改用它。此外，`try` 在 Rust 2018 中是保留字，
/// 所以如果必须使用它，就要采用
/// [原始标识符语法][ris]：`r#try`。
///
/// [propagating-errors]: https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html#a-shortcut-for-propagating-errors-the--operator
/// [ris]: ../rust-by-example/compatibility/raw_identifiers.html
///
/// `try!` 会匹配给定的 [`Result`]。如果是 `Ok` 变体，
/// 表达式的值就是其中封装的值。
///
/// 如果是 `Err` 变体，它会取出其中的错误。然后 `try!`
/// 使用 `From` 进行转换。这样可以自动把
/// 专用错误转换成更通用的错误。转换后的
/// 错误会立刻返回。
///
/// 因为会提前返回，`try!` 只能用于这样的函数：它们
/// 返回 [`Result`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::io;
/// use std::fs::File;
/// use std::io::prelude::*;
///
/// enum MyError {
///     FileWriteError
/// }
///
/// impl From<io::Error> for MyError {
///     fn from(e: io::Error) -> MyError {
///         MyError::FileWriteError
///     }
/// }
///
/// // The preferred method of quick returning Errors
/// fn write_to_file_question() -> Result<(), MyError> {
///     let mut file = File::create("my_best_friends.txt")?;
///     file.write_all(b"This is a list of my best friends.")?;
///     Ok(())
/// }
///
/// // The previous method of quick returning Errors
/// fn write_to_file_using_try() -> Result<(), MyError> {
///     let mut file = r#try!(File::create("my_best_friends.txt"));
///     r#try!(file.write_all(b"This is a list of my best friends."));
///     Ok(())
/// }
///
/// // This is equivalent to:
/// fn write_to_file_using_match() -> Result<(), MyError> {
///     let mut file = r#try!(File::create("my_best_friends.txt"));
///     match file.write_all(b"This is a list of my best friends.") {
///         Ok(v) => v,
///         Err(e) => return Err(From::from(e)),
///     }
///     Ok(())
/// }
/// ```
#[macro_export]
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(since = "1.39.0", note = "use the `?` operator instead")]
#[doc(alias = "?")]
macro_rules! r#try {
    ($expr:expr $(,)?) => {
        match $expr {
            $crate::result::Result::Ok(val) => val,
            $crate::result::Result::Err(err) => {
                return $crate::result::Result::Err($crate::convert::From::from(err));
            }
        }
    };
}

/// 把格式化后的数据写入缓冲区。
///
/// 此宏接收一个“写入器”、一个格式字符串和一组参数。它会按照指定格式字符串格式化参数，
/// 然后把结果传给写入器。
/// 写入器可以是任何带有 `write_fmt` 方法的值；通常它来自
/// [`fmt::Write`] 或 [`io::Write`] trait 的实现。此宏
/// 会返回 `write_fmt` 方法的返回值；通常是 [`fmt::Result`] 或
/// [`io::Result`]。
///
/// 有关格式字符串语法的更多信息，请参见 [`std::fmt`]。
///
/// [`std::fmt`]: ../std/fmt/index.html
/// [`fmt::Write`]: crate::fmt::Write
/// [`io::Write`]: ../std/io/trait.Write.html
/// [`fmt::Result`]: crate::fmt::Result
/// [`io::Result`]: ../std/io/type.Result.html
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::io::Write;
///
/// fn main() -> std::io::Result<()> {
///     let mut w = Vec::new();
///     write!(&mut w, "test")?;
///     write!(&mut w, "formatted {}", "arguments")?;
///
///     assert_eq!(w, b"testformatted arguments");
///     Ok(())
/// }
/// ```
///
/// 一个模块可以同时导入 `std::fmt::Write` 和 `std::io::Write`，并对实现了其中一个 trait 的对象调用 `write!`，
/// 因为对象通常不会同时实现这两个 trait。不过，模块必须
/// 避免 trait 名称冲突，例如把它们导入为 `_`，或改用其他名称
/// ：
///
/// ```
/// use std::fmt::Write as _;
/// use std::io::Write as _;
///
/// fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let mut s = String::new();
///     let mut v = Vec::new();
///
///     write!(&mut s, "{} {}", "abc", 123)?; // uses fmt::Write::write_fmt
///     write!(&mut v, "s = {:?}", s)?; // uses io::Write::write_fmt
///     assert_eq!(v, b"s = \"abc 123\"");
///     Ok(())
/// }
/// ```
///
/// 如果还需要 trait 名称本身（例如要让自己的类型实现其中一个或两个 trait），
/// 就导入它们所在的模块，再给名称加上前缀：
///
/// ```
/// # #![allow(unused_imports)]
/// use std::fmt::{self, Write as _};
/// use std::io::{self, Write as _};
///
/// struct Example;
///
/// impl fmt::Write for Example {
///     fn write_str(&mut self, _s: &str) -> core::fmt::Result {
///          unimplemented!();
///     }
/// }
/// ```
///
/// 注意：此宏也可以用于 `no_std` 环境。
/// 在 `no_std` 环境中，你需要负责实现这些组件的细节。
///
/// ```no_run
/// use core::fmt::Write;
///
/// struct Example;
///
/// impl Write for Example {
///     fn write_str(&mut self, _s: &str) -> core::fmt::Result {
///          unimplemented!();
///     }
/// }
///
/// let mut m = Example{};
/// write!(&mut m, "Hello World").expect("Writing to `Example` should succeed");
/// ```
#[macro_export]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "write_macro"]
#[rustc_diagnostic_opaque]
macro_rules! write {
    ($dst:expr, $($arg:tt)*) => {
        $dst.write_fmt($crate::format_args!($($arg)*))
    };
    ($($arg:tt)*) => {
        compile_error!("requires a destination and format arguments, like `write!(dest, \"format string\", args...)`")
    };
}

/// 把格式化后的数据写入缓冲区，并在末尾加上换行符。
///
/// 在所有平台上，换行符都只有换行（LINE FEED）字符（`\n`/`U+000A`），
/// 不会再额外加上回车（CARRIAGE RETURN，`\r`/`U+000D`）。
///
/// 详细信息请参见 [`write!`]。格式字符串的语法请参见
/// [`std::fmt`]。
///
/// [`std::fmt`]: ../std/fmt/index.html
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::io::{Write, Result};
///
/// fn main() -> Result<()> {
///     let mut w = Vec::new();
///     writeln!(&mut w)?;
///     writeln!(&mut w, "test")?;
///     writeln!(&mut w, "formatted {}", "arguments")?;
///
///     assert_eq!(&w[..], "\ntest\nformatted arguments\n".as_bytes());
///     Ok(())
/// }
/// ```
#[macro_export]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "writeln_macro"]
#[allow_internal_unstable(format_args_nl)]
#[rustc_diagnostic_opaque]
macro_rules! writeln {
    ($dst:expr $(,)?) => {
        $crate::write!($dst, "\n")
    };
    ($dst:expr, $($arg:tt)*) => {
        $dst.write_fmt($crate::format_args_nl!($($arg)*))
    };
    ($($arg:tt)*) => {
        compile_error!("requires a destination and format arguments, like `writeln!(dest, \"format string\", args...)`")
    };
}

/// 表示这里的代码无法到达。
///
/// 当编译器无法判断某段代码是否无法到达时，这个宏很有用。例如：
/// 例如：
///
/// * 带有守卫条件的 match 分支。
/// * 会根据运行情况结束的循环。
/// * 会根据运行情况结束的迭代器。
///
/// 如果事实证明代码其实能到达，
/// 程序就会立刻通过 [`panic!`] 终止。
///
/// 这个宏对应的不安全函数是 [`unreachable_unchecked`]；如果代码真的运行到那里，
/// 就会导致未定义行为。
///
/// [`unreachable_unchecked`]: crate::hint::unreachable_unchecked
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 此宏一定会触发 [`panic!`]，因为 `unreachable!` 只是 `panic!` 的简写，
/// 用的是一条固定的特定消息。
///
/// 和 `panic!` 一样，此宏还有另一种写法，可以显示自定义值。
///
/// # <a id="examples"></a>示例
///
/// match 分支：
///
/// ```
/// # #[allow(dead_code)]
/// fn foo(x: Option<i32>) {
///     match x {
///         Some(n) if n >= 0 => println!("Some(Non-negative)"),
///         Some(n) if n <  0 => println!("Some(Negative)"),
///         Some(_)           => unreachable!(), // compile error if commented out
///         None              => println!("None")
///     }
/// }
/// ```
///
/// 迭代器：
///
/// ```
/// # #[allow(dead_code)]
/// fn divide_by_three(x: u32) -> u32 { // one of the poorest implementations of x/3
///     for i in 0.. {
///         if 3*i < i { panic!("u32 overflow"); }
///         if x < 3*i { return i-1; }
///     }
///     unreachable!("The loop should always return");
/// }
/// ```
#[macro_export]
#[rustc_builtin_macro(unreachable)]
#[allow_internal_unstable(edition_panic)]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "unreachable_macro"]
macro_rules! unreachable {
    // Expands to either `$crate::panic::unreachable_2015` or `$crate::panic::unreachable_2021`
    // depending on the edition of the caller.
    ($($arg:tt)*) => {
        /* compiler built-in */
    };
}

/// 表示代码尚未实现，并通过 panic 提示“尚未实现”。
///
/// 这样代码就能通过类型检查。这在做原型，或
/// 实现一个包含多个方法的 trait、但暂时不打算使用所有方法时，很有用。
///
/// `unimplemented!` 和 [`todo!`] 的区别是：`todo!`
/// 表示以后会实现该功能，并显示“尚未
/// 实现”；而 `unimplemented!` 不作这样的承诺，它显示“未实现”。
///
/// 此外，有些 IDE 会标出 `todo!`。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 此宏一定会触发 [`panic!`]，因为 `unimplemented!` 只是 `panic!` 的简写，
/// 用的是一条固定的特定消息。
///
/// 和 `panic!` 一样，此宏还有另一种写法，可以显示自定义值。
///
/// [`todo!`]: crate::todo
///
/// # <a id="examples"></a>示例
///
/// 假设我们有一个 trait `Foo`：
///
/// ```
/// trait Foo {
///     fn bar(&self) -> u8;
///     fn baz(&self);
///     fn qux(&self) -> Result<u64, ()>;
/// }
/// ```
///
/// 我们想为 'MyStruct' 实现 `Foo`，但由于某种原因，只适合实现
/// `bar()` 函数。`baz()` 和 `qux()` 仍然必须定义，
/// 但在 `Foo` 的实现中，可以在它们的定义里使用 `unimplemented!`，
/// 这样代码就能编译通过。
///
/// 如果这些尚未实现的方法真的被
/// 调用，我们仍然希望程序停止运行。
///
/// ```
/// # trait Foo {
/// #     fn bar(&self) -> u8;
/// #     fn baz(&self);
/// #     fn qux(&self) -> Result<u64, ()>;
/// # }
/// struct MyStruct;
///
/// impl Foo for MyStruct {
///     fn bar(&self) -> u8 {
///         1 + 1
///     }
///
///     fn baz(&self) {
///         // It makes no sense to `baz` a `MyStruct`, so we have no logic here
///         // at all.
///         // This will display "thread 'main' panicked at 'not implemented'".
///         unimplemented!();
///     }
///
///     fn qux(&self) -> Result<u64, ()> {
///         // We have some logic here,
///         // We can add a message to unimplemented! to display our omission.
///         // This will display:
///         // "thread 'main' panicked at 'not implemented: MyStruct isn't quxable'".
///         unimplemented!("MyStruct isn't quxable");
///     }
/// }
///
/// fn main() {
///     let s = MyStruct;
///     s.bar();
/// }
/// ```
#[macro_export]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "unimplemented_macro"]
#[allow_internal_unstable(panic_internals)]
#[rustc_diagnostic_opaque]
macro_rules! unimplemented {
    () => {
        $crate::panicking::unimplemented_default_msg()
    };
    ($($arg:tt)+) => {
        $crate::panic!("not implemented: {}", $crate::format_args!($($arg)+))
    };
}

/// 表示代码尚未完成。
///
/// 如果你正在制作原型，并且只
/// 想用一个占位内容让代码通过类型检查，这个宏会很有用。
///
/// [`unimplemented!`] 和 `todo!` 的区别是：`todo!` 表示
/// 以后会实现该功能，并显示“尚未
/// 实现”；而 `unimplemented!` 不作这样的承诺，它显示“未实现”。
///
/// 此外，有些 IDE 会标出 `todo!`。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 此宏一定会触发 [`panic!`]，因为 `todo!` 只是 `panic!` 的简写，
/// 用的是一条固定的特定消息。
///
/// 和 `panic!` 一样，此宏还有另一种写法，可以显示自定义值。
///
/// # <a id="examples"></a>示例
///
/// 下面用一段尚未完成的代码作例子。我们有一个 trait `Foo`：
///
/// ```
/// trait Foo {
///     fn bar(&self) -> u8;
///     fn baz(&self);
///     fn qux(&self) -> Result<u64, ()>;
/// }
/// ```
///
/// 我们想让自己的某个类型实现 `Foo`，但想先只处理
/// `bar()`。为了让代码编译通过，我们还需要实现
/// `baz()` 和 `qux()`，所以可以使用 `todo!`：
///
/// ```
/// # trait Foo {
/// #     fn bar(&self) -> u8;
/// #     fn baz(&self);
/// #     fn qux(&self) -> Result<u64, ()>;
/// # }
/// struct MyStruct;
///
/// impl Foo for MyStruct {
///     fn bar(&self) -> u8 {
///         1 + 1
///     }
///
///     fn baz(&self) {
///         // Let's not worry about implementing baz() for now
///         todo!();
///     }
///
///     fn qux(&self) -> Result<u64, ()> {
///         // We can add a message to todo! to display our omission.
///         // This will display:
///         // "thread 'main' panicked at 'not yet implemented: MyStruct is not yet quxable'".
///         todo!("MyStruct is not yet quxable");
///     }
/// }
///
/// fn main() {
///     let s = MyStruct;
///     s.bar();
///
///     // We aren't even using baz() or qux(), so this is fine.
/// }
/// ```
#[macro_export]
#[stable(feature = "todo_macro", since = "1.40.0")]
#[rustc_diagnostic_item = "todo_macro"]
#[allow_internal_unstable(panic_internals)]
#[rustc_diagnostic_opaque]
macro_rules! todo {
    () => {
        $crate::panicking::todo_default_msg()
    };
    ($($arg:tt)+) => {
        $crate::panic!("not yet implemented: {}", $crate::format_args!($($arg)+))
    };
}

/// 内置宏的定义。
///
/// 这里的源代码提供了大多数宏属性（稳定性、可见性等），
/// 但负责把宏输入转换成输出的展开函数除外；
/// 这些函数由编译器提供。
pub(crate) mod builtin {

    /// 遇到此宏时，使用给定的错误消息让编译失败。
    ///
    /// crate 使用条件编译策略时，如果条件有误，可以用此宏给出
    /// 更好的错误消息。它是 [`panic!`] 在编译器层面的对应形式，
    /// 但它会在*编译时*报错，而不是在*运行时*报错。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 两个例子是宏和 `#[cfg]` 环境。
    ///
    /// 如果传给宏的值不合法，就给出更好的编译器错误。没有最后一个分支时，
    /// 编译器仍会报错，但错误消息不会提到这两个
    /// 合法值。
    ///
    /// ```compile_fail
    /// macro_rules! give_me_foo_or_bar {
    ///     (foo) => {};
    ///     (bar) => {};
    ///     ($x:ident) => {
    ///         compile_error!("This macro only accepts `foo` or `bar`");
    ///     }
    /// }
    ///
    /// give_me_foo_or_bar!(neither);
    /// // ^ will fail at compile time with message "This macro only accepts `foo` or `bar`"
    /// ```
    ///
    /// 如果若干功能中有某个不可用，就报编译器错误。
    ///
    /// ```compile_fail
    /// #[cfg(not(any(feature = "foo", feature = "bar")))]
    /// compile_error!("Either feature \"foo\" or \"bar\" must be enabled for this crate.");
    /// ```
    #[stable(feature = "compile_error_macro", since = "1.20.0")]
    #[rustc_builtin_macro]
    #[macro_export]
    macro_rules! compile_error {
        ($msg:expr $(,)?) => {{ /* compiler built-in */ }};
    }

    /// 为其他字符串格式化宏准备参数。
    ///
    /// 此宏接收一个格式字符串字面量，其中包含
    /// 与额外参数一一对应的 `{}`。`format_args!` 会准备好
    /// 额外参数，让输出能被当作字符串来理解，
    /// 并把这些参数统一成一种类型。任何值，只要
    /// 实现了 [`Display`] trait，就可以传给 `format_args!`；同样，任何值只要
    /// 实现了 [`Debug`]，就可以传给格式字符串中的 `{:?}`。
    ///
    /// 此宏会生成 [`fmt::Arguments`] 类型的值。这个值可以传给
    /// [`std::fmt`] 中的宏，用来完成有用的转发。
    /// 其他所有格式化宏（[`format!`]、[`write!`]、[`println!`] 等）都会
    /// 转而调用此宏。与基于它的其他宏不同，`format_args!` 不会
    /// 分配堆内存。
    ///
    /// `format_args!` 返回的是 [`fmt::Arguments`] 类型的值，你可以在
    /// 下面展示的 `Debug` 和 `Display` 环境中使用它。这个例子还展示了
    /// `Debug` 和 `Display` 会得到相同结果：插入后的
    /// `format_args!` 格式字符串。
    ///
    /// ```rust
    /// let args = format_args!("{} foo {:?}", 1, 2);
    /// let debug = format!("{args:?}");
    /// let display = format!("{args}");
    /// assert_eq!("1 foo 2", display);
    /// assert_eq!(display, debug);
    /// ```
    ///
    /// 详细信息请参见 [关于 `std::fmt` 的格式化文档](../std/fmt/index.html)，
    /// 其中介绍了宏参数的语法等内容。
    ///
    /// [`Display`]: crate::fmt::Display
    /// [`Debug`]: crate::fmt::Debug
    /// [`fmt::Arguments`]: crate::fmt::Arguments
    /// [`std::fmt`]: ../std/fmt/index.html
    /// [`format!`]: ../std/macro.format.html
    /// [`println!`]: ../std/macro.println.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::fmt;
    ///
    /// let s = fmt::format(format_args!("hello {}", "world"));
    /// assert_eq!(s, format!("hello {}", "world"));
    /// ```
    ///
    /// # <a id="argument-lifetimes"></a>参数的生命周期
    ///
    /// 除非没有使用格式化参数，
    /// 生成的 `fmt::Arguments` 值会借用临时值。
    /// 为了能把它留到以后使用，参数及其借用的
    /// 临时值的生命周期可能会[延长][extended]，条件是 `format_args!` 出现在
    /// `let` 语句的初始值表达式中。判断临时值生命周期何时延长的语法规则
    /// 记录在[《参考手册》][Reference]中。
    ///
    /// [extended]: ../reference/destructors.html#temporary-lifetime-extension
    /// [Reference]: ../reference/destructors.html#extending-based-on-expressions
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "format_args_macro"]
    #[allow_internal_unsafe]
    #[allow_internal_unstable(fmt_internals, fmt_arguments_from_str)]
    #[rustc_builtin_macro]
    #[macro_export]
    macro_rules! format_args {
        ($fmt:expr) => {{ /* compiler built-in */ }};
        ($fmt:expr, $($args:tt)*) => {{ /* compiler built-in */ }};
    }

    /// 与 [`format_args`] 相同，但可以用于某些 const 环境。
    ///
    /// panic 宏会在 `const_panic` 功能中使用此宏。
    ///
    /// 一旦 `format_args` 可以用于 const 环境，就会移除此宏。
    #[unstable(feature = "const_format_args", issue = "none")]
    #[allow_internal_unstable(fmt_internals, fmt_arguments_from_str)]
    #[rustc_builtin_macro]
    #[macro_export]
    macro_rules! const_format_args {
        ($fmt:expr) => {{ /* compiler built-in */ }};
        ($fmt:expr, $($args:tt)*) => {{ /* compiler built-in */ }};
    }

    /// 与 [`format_args`] 相同，但会在末尾添加换行符。
    #[unstable(
        feature = "format_args_nl",
        issue = "none",
        reason = "`format_args_nl` is only for internal \
                  language use and is subject to change"
    )]
    #[allow_internal_unstable(fmt_internals, fmt_arguments_from_str)]
    #[rustc_builtin_macro]
    #[doc(hidden)]
    #[macro_export]
    macro_rules! format_args_nl {
        ($fmt:expr) => {{ /* compiler built-in */ }};
        ($fmt:expr, $($args:tt)*) => {{ /* compiler built-in */ }};
    }

    /// 在编译时读取环境变量。
    ///
    /// 此宏会在编译时展开为指定环境变量的值，
    /// 结果是 `&'static str` 类型的表达式。如果想在运行时读取值，请使用
    /// [`std::env::var`]。
    ///
    /// [`std::env::var`]: ../std/env/fn.var.html
    ///
    /// 如果没有定义这个环境变量，就会
    /// 报编译错误。若不想报编译错误，请改用 [`option_env!`]
    /// 宏。如果环境变量不是有效的 Unicode 字符串，
    /// 同样会报编译错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let path: &'static str = env!("PATH");
    /// println!("the $PATH variable at the time of compiling was: {path}");
    /// ```
    ///
    /// 可以把字符串作为第二个参数传入，从而自定义错误消息：
    /// 参数：
    ///
    /// ```compile_fail
    /// let doc: &'static str = env!("documentation", "what's that?!");
    /// ```
    ///
    /// 如果没有定义 `documentation` 环境变量，就会看到
    /// 下面的错误：
    ///
    /// ```text
    /// error: what's that?!
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    #[macro_export]
    #[rustc_diagnostic_item = "env_macro"] // useful for external lints
    macro_rules! env {
        ($name:expr $(,)?) => {{ /* compiler built-in */ }};
        ($name:expr, $error_msg:expr $(,)?) => {{ /* compiler built-in */ }};
    }

    /// 在编译时读取环境变量（可选）。
    ///
    /// 如果编译时存在指定的环境变量，此宏会
    /// 展开为 `Option<&'static str>` 类型的表达式，其值是
    /// 环境变量值的 `Some`（如果环境变量不是有效的 Unicode
    /// 字符串，就会报编译错误）。
    /// 如果环境变量不存在，此宏会
    /// 展开为 `None`。有关此类型的更多信息，请参见 [`Option<T>`][Option]。
    /// 而 [`std::env::var`] 可以在
    /// 运行时读取值，需要这种功能时请改用它。
    ///
    /// [`std::env::var`]: ../std/env/fn.var.html
    ///
    /// 只有环境变量存在但不是有效的 Unicode 字符串时，使用此宏才会报
    /// 编译错误。若环境变量不存在也要报编译错误，请使用
    /// 另一个宏来代替，也就是
    /// [`env!`] 宏。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let key: Option<&'static str> = option_env!("SECRET_KEY");
    /// println!("the secret key might be: {key:?}");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    #[macro_export]
    #[rustc_diagnostic_item = "option_env_macro"] // useful for external lints
    macro_rules! option_env {
        ($name:expr $(,)?) => {{ /* compiler built-in */ }};
    }

    /// 把多个字面量拼接成字节切片。
    ///
    /// 此宏接收任意数量、用逗号分隔的字面量，并把它们拼接
    /// 成一个值，结果是 `&[u8; _]` 类型的表达式，表示拼接后的全部字面量，
    /// 拼接顺序从左到右。传入的字面量可以是以下任意组合：
    ///
    /// - 字节字面量（`b'r'`）
    /// - 字节字符串（`b"Rust"`）
    /// - 字节/数字数组（`[b'A', 66, b'C']`）
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(concat_bytes)]
    ///
    /// # fn main() {
    /// let s: &[u8; 6] = concat_bytes!(b'A', b"BC", [68, b'E', 70]);
    /// assert_eq!(s, b"ABCDEF");
    /// # }
    /// ```
    #[unstable(feature = "concat_bytes", issue = "87555")]
    #[rustc_builtin_macro]
    #[macro_export]
    macro_rules! concat_bytes {
        ($($e:literal),+ $(,)?) => {{ /* compiler built-in */ }};
    }

    /// 把多个字面量拼接成静态字符串切片。
    ///
    /// 此宏接收任意数量、用逗号分隔的字面量，生成一个
    /// `&'static str` 类型的表达式，其中包含按从左到右顺序
    /// 拼接起来的全部字面量。
    ///
    /// 整数字面量和浮点数字面量会先被[转成字符串](core::stringify)，
    /// 这样才能拼接起来。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = concat!("test", 10, 'b', true);
    /// assert_eq!(s, "test10btrue");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    #[rustc_diagnostic_item = "macro_concat"]
    #[macro_export]
    macro_rules! concat {
        ($($e:expr),* $(,)?) => {{ /* compiler built-in */ }};
    }

    /// 展开后得到调用此宏时所在的行号。
    ///
    /// 和 [`column!`]、[`file!`] 一起，这几个宏为开发者提供
    /// 源代码中位置相关的调试信息。
    ///
    /// 展开后的表达式类型为 `u32`，并且从 1 开始计数，所以
    /// 每个文件的第一行得到的值是 1，第二行是 2，依此类推。
    /// 这与常见编译器或流行编辑器给出的错误信息一致。
    /// 返回的行号*不一定*是调用 `line!` 本身的那一行，
    /// 而是一路引出这次调用的第一处宏调用所在的行，正是它引出了对
    /// `line!` 宏的调用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let current_line = line!();
    /// println!("defined on line: {current_line}");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    #[macro_export]
    macro_rules! line {
        () => {
            /* compiler built-in */
        };
    }

    /// 展开后得到调用此宏时所在的列号。
    ///
    /// 和 [`line!`]、[`file!`] 一起，这几个宏为开发者提供
    /// 源代码中位置相关的调试信息。
    ///
    /// 展开后的表达式类型为 `u32`，并且从 1 开始计数，所以
    /// 每一行的第一列得到的值是 1，第二列是 2，依此类推。
    /// 这与常见编译器或流行编辑器给出的错误信息一致。
    /// 返回的列号*不一定*是调用 `column!` 本身的那一列（译注：原文此处写的是“行”，按文意应为“列”），
    /// 而是一路引出这次调用的第一处宏调用所在的列，正是它引出了对
    /// `column!` 宏的调用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let current_col = column!();
    /// println!("defined on column: {current_col}");
    /// ```
    ///
    /// `column!` 统计的是 Unicode 码点（code point，一个字符的编码），而不是字节，也不是字素（人眼看到的一个“字”）。
    /// 因此，前两次调用返回的值相同，第三次返回的值则不同。
    ///
    /// ```
    /// let a = ("foobar", column!()).1;
    /// let b = ("人之初性本善", column!()).1;
    /// let c = ("f̅o̅o̅b̅a̅r̅", column!()).1; // Uses combining overline (U+0305)
    ///
    /// assert_eq!(a, b);
    /// assert_ne!(b, c);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    #[macro_export]
    macro_rules! column {
        () => {
            /* compiler built-in */
        };
    }

    /// 展开后得到调用此宏时所在文件的文件名。
    ///
    /// 和 [`line!`]、[`column!`] 一起，这几个宏为开发者提供
    /// 源代码中位置相关的调试信息。
    ///
    /// 展开后的表达式类型为 `&'static str`，而返回的结果
    /// 指向的并不是调用 `file!` 宏本身的那个文件，而是
    /// 一路引出这次调用的第一处宏调用所在的文件，正是它引出了对 `file!`
    /// 宏的调用。
    ///
    /// 文件名是这样得出的：一部分是传给 Rust 编译器的 crate（Rust 代码包）根的源文件路径，
    /// 另一部分是编译器从 crate 根走到
    /// 包含 `file!` 的模块所经过的那一串模块；最后还会按传给 Rust 编译器的选项做修改（例如
    /// `--remap-path-prefix`）。如果这个 crate 的源文件路径是相对路径（从当前目录出发写的路径），那么最初的
    /// 基准目录就是 Rust 编译器的工作目录（程序启动时所在的目录）。例如，如果传给编译器的
    /// 源文件路径是 `./src/lib.rs`，而它里面有一个 `mod foo;`，这个模块的源文件路径是
    /// `src/foo/mod.rs`，那么在 `mod foo;` 里调用 `file!` 得到的就是 `./src/foo/mod.rs`。
    ///
    /// 将来的编译器选项可能会进一步改变 `file!` 的行为，
    /// 甚至可能让它完全变成空的。如果有代码（例如测试库）
    /// 依赖 `file!` 给出一个能打开的文件路径，那么这些代码
    /// 就与这类选项不兼容，或许应该建议别人不要使用这些选项。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let this_file = file!();
    /// println!("defined in file: {this_file}");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    #[macro_export]
    macro_rules! file {
        () => {
            /* compiler built-in */
        };
    }

    /// 把传给此宏的参数转成字符串。
    ///
    /// 此宏会生成一个 `&'static str` 类型的表达式，其内容是
    /// 传给此宏的全部词法单元（token，代码切分出来的小单位）转成的字符串。对于
    /// 此宏调用本身的语法，没有任何限制。
    ///
    /// 注意：输入的词法单元展开后得到的结果，将来有可能
    /// 发生改变。如果你依赖它的输出，请多加小心。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let one_plus_one = stringify!(1 + 1);
    /// assert_eq!(one_plus_one, "1 + 1");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    #[macro_export]
    macro_rules! stringify {
        ($($t:tt)*) => {
            /* compiler built-in */
        };
    }

    /// 把一个 UTF-8 编码的文件作为字符串包含进来。
    ///
    /// 这个文件是相对于当前文件来查找的（查找方式与
    /// 模块类似）。所给的路径会在编译时按各平台自己的方式
    /// 来解释。所以举例来说，如果调用时传入的是一个 Windows 路径，里面带有反斜杠，
    /// 也就是 `\`，那么在 Unix 上就无法正确编译。
    ///
    /// 此宏会生成一个 `&'static str` 类型的表达式，它的值是
    /// 文件的内容。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 假设同一目录下有两个文件，它们的
    /// 内容如下：
    ///
    /// 文件 'spanish.in'：
    ///
    /// ```text
    /// adiós
    /// ```
    ///
    /// 文件 'main.rs'：
    ///
    /// ```ignore (cannot-doctest-external-file-dependency)
    /// fn main() {
    ///     let my_str = include_str!("spanish.in");
    ///     assert_eq!(my_str, "adiós\n");
    ///     print!("{my_str}");
    /// }
    /// ```
    ///
    /// 编译 'main.rs' 并运行得到的可执行文件，会打印 "adiós"。
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    #[macro_export]
    #[rustc_diagnostic_item = "include_str_macro"]
    macro_rules! include_str {
        ($file:expr $(,)?) => {{ /* compiler built-in */ }};
    }

    /// 把一个文件的内容作为字节数组的引用包含进来。
    ///
    /// 这个文件的位置是相对于当前文件来确定的（查找方式与
    /// 模块类似）。所给的路径会在编译时按当前平台特有的方式解释。所以举例来说，
    /// 如果调用时传入的是一个 Windows 路径，
    /// 其中含有反斜杠 `\`，那么在 Unix 上就无法正确编译。
    ///
    /// 此宏会生成一个 `&'static [u8; N]` 类型的表达式，它就是
    /// 文件的内容。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 假设同一目录下有两个文件，它们的
    /// 内容如下：
    ///
    /// 文件 'spanish.in'：
    ///
    /// ```text
    /// adiós
    /// ```
    ///
    /// 文件 'main.rs'：
    ///
    /// ```ignore (cannot-doctest-external-file-dependency)
    /// fn main() {
    ///     let bytes = include_bytes!("spanish.in");
    ///     assert_eq!(bytes, b"adi\xc3\xb3s\n");
    ///     print!("{}", String::from_utf8_lossy(bytes));
    /// }
    /// ```
    ///
    /// 编译 'main.rs' 并运行得到的可执行文件，会打印 "adiós"。
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    #[macro_export]
    #[rustc_diagnostic_item = "include_bytes_macro"]
    macro_rules! include_bytes {
        ($file:expr $(,)?) => {{ /* compiler built-in */ }};
    }

    /// 展开为一个表示当前模块路径的字符串。
    ///
    /// 当前模块路径可以看作模块的层级结构，从当前模块
    /// 一路往上直到 crate（Rust 代码包）的根。所返回路径的第一个部分
    /// 是当前正在编译的 crate 的名字。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// mod test {
    ///     pub fn foo() {
    ///         assert!(module_path!().ends_with("test"));
    ///     }
    /// }
    ///
    /// test::foo();
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    #[macro_export]
    macro_rules! module_path {
        () => {
            /* compiler built-in */
        };
    }

    /// 在编译时计算配置标志（表示是否启用了某项配置的开关）的布尔组合（用与、或、非连接起来的式子）。
    ///
    /// 除了 `#[cfg]` 属性（贴在代码上的标记）之外，还提供了这个宏，用来对
    /// 配置标志做布尔表达式求值。这样常常
    /// 能减少重复的代码。
    ///
    /// 传给这个宏的语法，与 [`cfg`]
    /// 属性的语法相同。
    ///
    /// `cfg!` 与 `#[cfg]` 不同，它不会删除任何代码，只会求值为 true 或 false。
    /// 举个例子，用 `cfg!` 作为
    /// 条件时，if/else 表达式里的所有代码块都必须合法，不管 `cfg!` 计算的是什么。
    ///
    /// [`cfg`]: ../reference/conditional-compilation.html#the-cfg-attribute
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let my_directory = if cfg!(windows) {
    ///     "windows-specific-directory"
    /// } else {
    ///     "unix-directory"
    /// };
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    #[macro_export]
    macro_rules! cfg {
        ($($cfg:tt)*) => {
            /* compiler built-in */
        };
    }

    /// 根据上下文，把一个文件解析成表达式或项（item，函数、结构体这类代码单元）。
    ///
    /// **警告**：对于多文件的 Rust 项目，`include!` 宏很可能不是你
    /// 想要的东西。通常，多文件的 Rust 项目
    /// 使用[模块](https://doc.rust-lang.org/reference/items/modules.html)。多文件项目和模块，在 Rust-by-Example
    /// 一书中有讲解，见
    /// [这里](https://doc.rust-lang.org/rust-by-example/mod/split.html)；模块系统则在 Rust Book
    /// 一书中有讲解，见
    /// [这里](https://doc.rust-lang.org/book/ch07-02-defining-modules-to-control-scope-and-privacy.html)。
    ///
    /// 被包含的文件放到周围代码里时，采用的是
    /// [不卫生](https://doc.rust-lang.org/reference/macros-by-example.html#hygiene)（unhygienic）的方式，也就是说，它里面的名字和周围代码里的名字可能互相混淆。如果
    /// 被包含的文件被解析成了一个表达式，而两个文件里有同名的变量或函数，
    /// 那么实际得到的变量或函数，可能和被包含的
    /// 文件原本期望的不一样。
    ///
    /// 被包含的文件的位置是相对于当前文件来确定的（和查找模块的
    /// 方式类似）。所给的路径会在编译时按当前平台特有的方式解释。所以
    /// 举例来说，如果传入的是含有反斜杠 `\` 的 Windows 路径，在 Unix 上就无法
    /// 正确编译。
    ///
    /// # <a id="uses"></a>用途
    ///
    /// `include!` 宏主要有两个用途。一是用来包含写在单独文件里的
    /// 文档；二是用来包含[构建产物（构建时生成出来的文件），通常来自
    /// `build.rs`
    /// 脚本](https://doc.rust-lang.org/cargo/reference/build-scripts.html#outputs-of-the-build-script)。
    ///
    /// 用 `include` 宏来包含成段的文档时，要记住：
    /// 被包含的文件仍然必须是合法的 Rust 语法。你也可以
    /// 把 [`include_str`] 宏写成 `#![doc = include_str!("...")]`（用在模块层级），或者
    /// `#[doc = include_str!("...")]`（用在项的层级），用来从纯文本
    /// 或 Markdown 文件里引入文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 假设同一目录下有两个文件，内容如下：
    ///
    /// 文件 'monkeys.in'：
    ///
    /// ```ignore (only-for-syntax-highlight)
    /// ['🙈', '🙊', '🙉']
    ///     .iter()
    ///     .cycle()
    ///     .take(6)
    ///     .collect::<String>()
    /// ```
    ///
    /// 文件 'main.rs'：
    ///
    /// ```ignore (cannot-doctest-external-file-dependency)
    /// fn main() {
    ///     let my_string = include!("monkeys.in");
    ///     assert_eq!("🙈🙊🙉🙈🙊🙉", my_string);
    ///     println!("{my_string}");
    /// }
    /// ```
    ///
    /// 编译 'main.rs' 并运行得到的可执行文件，会打印
    /// "🙈🙊🙉🙈🙊🙉"。
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    #[macro_export]
    #[rustc_diagnostic_item = "include_macro"] // useful for external lints
    macro_rules! include {
        ($file:expr $(,)?) => {{ /* compiler built-in */ }};
    }

    /// 此宏使用前向模式自动微分（forward-mode automatic differentiation，让程序自动算出导数的办法）来生成一个新函数。
    /// 它只能用在函数上。新函数会计算
    /// 这个宏所作用的那个函数的导数。
    ///
    /// 预期的用法如下：
    /// `#[autodiff_forward(NAME, INPUT_ACTIVITIES, OUTPUT_ACTIVITY)]`
    ///
    /// - `NAME`：一个字符串，表示一个合法的函数名。
    /// - `INPUT_ACTIVITIES`：为每个输入参数各指定一种合法的活动性（activity，用来标明是否要计算该参数的导数）。
    /// - `OUTPUT_ACTIVITY`：如果函数隐式地什么都不返回
    ///   （或者显式地返回 `-> ()`），就不能设置它。否则，必须把它设为允许的活动性之一。
    ///
    /// ACTIVITIES（活动性）可以是 `Dual` 或 `Const`，以后会提供更多选项。
    ///
    /// `Const` 应该用在非浮点数的参数上；也可以用在浮点数参数上，作为一种优化手段，
    /// 前提是我们不想计算关于这个参数的导数。
    ///
    /// `Dual` 可以用于浮点标量值，也可以用于引用、裸指针（不带普通引用的安全保证的指针）或其他
    /// 间接的输入参数。它还可以用在标量浮点返回值上。
    /// 如果用在返回值上，生成的函数会返回一个由两个浮点标量组成的元组（把几个值按顺序打包在一起的东西）。
    /// 如果用在输入参数上，就会新建一个同类型的影子参数（shadow argument），
    /// 紧跟在原来的参数后面。
    ///
    /// ### <a id="usage-examples"></a>用法示例：
    ///
    /// ```rust,ignore (autodiff requires a -Z flag as well as fat-lto for testing)
    /// #![feature(autodiff)]
    /// use std::autodiff::*;
    /// #[autodiff_forward(rb_fwd1, Dual, Const, Dual)]
    /// #[autodiff_forward(rb_fwd2, Const, Dual, Dual)]
    /// #[autodiff_forward(rb_fwd3, Dual, Dual, Dual)]
    /// fn rosenbrock(x: f64, y: f64) -> f64 {
    ///     (1.0 - x).powi(2) + 100.0 * (y - x.powi(2)).powi(2)
    /// }
    /// #[autodiff_forward(rb_inp_fwd, Dual, Dual, Dual)]
    /// fn rosenbrock_inp(x: f64, y: f64, out: &mut f64) {
    ///     *out = (1.0 - x).powi(2) + 100.0 * (y - x.powi(2)).powi(2);
    /// }
    ///
    /// fn main() {
    ///   let x0 = rosenbrock(1.0, 3.0); // 400.0
    ///   let (x1, dx1) = rb_fwd1(1.0, 1.0, 3.0); // (400.0, -800.0)
    ///   let (x2, dy1) = rb_fwd2(1.0, 3.0, 1.0); // (400.0, 400.0)
    ///   // When seeding both arguments at once the tangent return is the sum of both.
    ///   let (x3, dxy) = rb_fwd3(1.0, 1.0, 3.0, 1.0); // (400.0, -400.0)
    ///
    ///   let mut out = 0.0;
    ///   let mut dout = 0.0;
    ///   rb_inp_fwd(1.0, 1.0, 3.0, 1.0, &mut out, &mut dout);
    ///   // (out, dout) == (400.0, -400.0)
    /// }
    /// ```
    ///
    /// 我们可能想追踪一个输入浮点数如何影响一个或多个输出浮点数。在这种情况下，
    /// 应该把其中一个输入的影子参数初始化为 `1.0`，而其他
    /// 输入的影子参数应该初始化为 `0.0`。输出的影子参数应该初始化为
    /// `0.0`。调用生成的函数之后，输入的影子参数会被清零，
    /// 而输出的影子参数则会包含导数。一般来说，
    /// 如果标记为 `Dual` 的输出浮点数比输入浮点数多，前向模式的效率就更高。
    /// 用“向量-雅可比积”（Vector-Jacobian product，VJP）这个术语，也能搜到相关的资料。
    #[unstable(feature = "autodiff", issue = "124509")]
    #[allow_internal_unstable(rustc_attrs)]
    #[allow_internal_unstable(core_intrinsics)]
    #[rustc_builtin_macro]
    pub macro autodiff_forward($item:item) {
        /* compiler built-in */
    }

    /// 此宏使用反向模式自动微分（reverse-mode automatic differentiation，让程序自动算出导数的办法）来生成一个新函数。
    /// 它只能用在函数上。新函数会计算
    /// 这个宏所作用的那个函数的导数。
    ///
    /// 预期的用法如下：
    /// `#[autodiff_reverse(NAME, INPUT_ACTIVITIES, OUTPUT_ACTIVITY)]`
    ///
    /// - `NAME`：一个字符串，表示一个合法的函数名。
    /// - `INPUT_ACTIVITIES`：为每个输入参数各指定一种合法的活动性（activity，用来标明要不要计算该参数的导数）。
    /// - `OUTPUT_ACTIVITY`：如果函数隐式地什么都不返回
    ///   （或者显式地返回 `-> ()`），就不能设置它。否则，必须把它设为允许的活动性之一。
    ///
    /// ACTIVITIES（活动性）可以是 `Active`、`Duplicated` 或 `Const`，以后会提供更多选项。
    ///
    /// `Active` 可以用于浮点标量值。
    /// 如果用在输入上，生成的函数的返回元组（把几个值按顺序打包在一起的东西）里会追加一个新的浮点数。
    /// 如果函数返回的是浮点标量，返回值也可以用 `Active`，
    /// 这时参数列表里会追加一个浮点标量，它起到种子（seed，计算的起点）的作用。
    ///
    /// `Duplicated` 可以用在引用、裸指针（不带普通引用的安全保证的指针）或其他间接的输入
    /// 参数上。它会新建一个同类型的影子参数（shadow argument），紧跟在原来的参数后面。
    /// 如果参数是 const（不可变）引用或指针，它的影子参数就是一个可变引用或可变指针。
    ///
    /// `Const` 应该用在非浮点数的参数上；也可以用在浮点数参数上，作为一种优化手段，
    /// 前提是我们不想计算关于这个参数的导数。
    ///
    /// ### <a id="usage-examples"></a>用法示例：
    ///
    /// ```rust,ignore (autodiff requires a -Z flag as well as fat-lto for testing)
    /// #![feature(autodiff)]
    /// use std::autodiff::*;
    /// #[autodiff_reverse(rb_rev, Active, Active, Active)]
    /// fn rosenbrock(x: f64, y: f64) -> f64 {
    ///     (1.0 - x).powi(2) + 100.0 * (y - x.powi(2)).powi(2)
    /// }
    /// #[autodiff_reverse(rb_inp_rev, Active, Active, Duplicated)]
    /// fn rosenbrock_inp(x: f64, y: f64, out: &mut f64) {
    ///     *out = (1.0 - x).powi(2) + 100.0 * (y - x.powi(2)).powi(2);
    /// }
    ///
    /// fn main() {
    ///     let (output1, dx1, dy1) = rb_rev(1.0, 3.0, 1.0);
    ///     dbg!(output1, dx1, dy1); // (400.0, -800.0, 400.0)
    ///     let mut output2 = 0.0;
    ///     let mut seed = 1.0;
    ///     let (dx2, dy2) = rb_inp_rev(1.0, 3.0, &mut output2, &mut seed);
    ///     // (dx2, dy2, output2, seed) == (-800.0, 400.0, 400.0, 0.0)
    /// }
    /// ```
    ///
    ///
    /// 我们经常想追踪一个或多个输入浮点数如何影响某一个输出浮点数。这个输出可以
    /// 是标量返回值，也可以是可变引用或可变指针参数。如果是后一种情况，
    /// 应该把那个可变输入标记为 duplicated，并把它的影子参数初始化为 `0.0`。而
    /// 输出的影子参数则应该标记为 active 或 duplicated，并初始化为 `1.0`。调用
    /// 生成的函数之后，各个输入的影子参数会包含导数。各个
    /// 输出的影子参数（“种子”）会被重置为零。
    /// 如果函数里有不止一个输出浮点数被标记为 active 或 duplicated，用户可能想
    /// 把其中一个设为 `1.0`，其余的设为 `0.0`，以此来计算偏导数（只针对其中一个输入计算的导数）。
    /// 和前向模式不同，调用生成的函数并不会重置
    /// 输入的影子参数。
    /// 一般来说，如果 active/duplicated 的输入浮点数比
    /// 输出浮点数多，反向模式的效率就更高。
    ///
    /// 用“雅可比-向量积”（Jacobian-Vector Product，JVP）这个术语，也能搜到相关的资料。
    #[unstable(feature = "autodiff", issue = "124509")]
    #[allow_internal_unstable(rustc_attrs)]
    #[allow_internal_unstable(core_intrinsics)]
    #[rustc_builtin_macro]
    pub macro autodiff_reverse($item:item) {
        /* compiler built-in */
    }

    /// `offload_kernel` 宏用在函数上，会生成两个分开的
    /// 定义：一个是主机端（host，发出调用的一侧）用来分发的包装函数（wrapper，内部只负责转去调用别的函数），另一个是设备端（device，实际执行计算的一侧）的内核（kernel，一小段核心计算代码）。
    ///
    /// 这个宏本身并不执行卸载（offload，把计算任务交给别的设备去运行）。它生成
    /// 编译器的卸载机制所需要的代码。
    ///
    /// ### <a id="usage-example"></a>用法示例：
    ///
    /// ```rust,ignore (offload requires a -Z flag)
    /// #[offload_kernel]
    /// fn foo(a: &[f32], b: &[f32], c: *mut f32) {
    ///     *c = a[0] + b[0];
    /// }
    /// ```
    ///
    /// 它会展开成下面这个主机端的函数：
    ///
    /// ```rust,ignore (offload requires a -Z flag)
    /// #[unsafe(no_mangle)]
    /// #[inline(never)]
    /// fn foo(_: &[f32], _: &[f32], _: *mut f32) {
    ///     ::core::panicking::panic("not implemented")
    /// }
    /// ```
    ///
    /// 以及下面这个设备端的内核：
    ///
    /// ```rust,ignore (offload requires a -Z flag)
    /// #[rustc_offload_kernel]
    /// #[unsafe(no_mangle)]
    /// unsafe extern "gpu-kernel" fn foo(a: &[f32], b: &[f32], c: *mut f32) {
    ///     *c = a[0] + b[0];
    /// }
    /// ```
    #[unstable(feature = "gpu_offload", issue = "131513")]
    #[allow_internal_unstable(rustc_attrs)]
    #[allow_internal_unstable(core_intrinsics)]
    #[rustc_builtin_macro]
    pub macro offload_kernel($item:item) {
        /* compiler built-in */
    }

    /// 在运行时断言某个布尔表达式为 `true`。
    ///
    /// 此宏会调用 [`panic!`] 宏（也就是让程序 panic：报错并中止），条件是给定的表达式在运行时无法
    /// 计算为 `true`。
    ///
    /// # <a id="uses"></a>用途
    ///
    /// 无论是调试构建还是发布构建，都会检查断言，而且不能
    /// 关闭。请参见 [`debug_assert!`]，了解那些默认在
    /// 发布构建中不启用的断言。
    ///
    /// 不安全代码可能依靠 `assert!` 来强制维持运行时的不变量（任何时候都必须成立的规则）；如果
    /// 不变量被破坏，就可能导致不安全性。
    ///
    /// `assert!` 的其他用途包括测试，以及在安全代码中强制维持
    /// 运行时的不变量（即使不变量被破坏，也不会导致不安全性）。
    ///
    /// # <a id="custom-messages"></a>自定义消息
    ///
    /// 此宏还有第二种形式，可以提供自定义的 panic 消息，
    /// 提供时可以带格式化参数，也可以不带。关于这种形式的语法，请参见 [`std::fmt`]。
    /// 用作格式化参数的表达式，只会在
    /// 断言失败时才会被求值。
    ///
    /// [`std::fmt`]: ../std/fmt/index.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // the panic message for these assertions is the stringified value of the
    /// // expression given.
    /// assert!(true);
    ///
    /// fn some_computation() -> bool {
    ///     // Some expensive computation here
    ///     true
    /// }
    ///
    /// assert!(some_computation());
    ///
    /// // assert with a custom message
    /// let x = true;
    /// assert!(x, "x wasn't true!");
    ///
    /// let a = 3; let b = 27;
    /// assert!(a + b == 30, "a = {}, b = {}", a, b);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    #[macro_export]
    #[rustc_diagnostic_item = "assert_macro"]
    #[allow_internal_unstable(
        core_intrinsics,
        panic_internals,
        edition_panic,
        generic_assert_internals
    )]
    macro_rules! assert {
        ($cond:expr $(,)?) => {{ /* compiler built-in */ }};
        ($cond:expr, $($arg:tt)+) => {{ /* compiler built-in */ }};
    }

    /// 把传进来的词法单元（token，代码切分出来的小单位）打印到标准输出。
    #[unstable(
        feature = "log_syntax",
        issue = "29598",
        reason = "`log_syntax!` is not stable enough for use and is subject to change"
    )]
    #[rustc_builtin_macro]
    #[macro_export]
    macro_rules! log_syntax {
        ($($arg:tt)*) => {
            /* compiler built-in */
        };
    }

    /// 打开或关闭跟踪（tracing）功能，这个功能用来调试其他宏。
    #[unstable(
        feature = "trace_macros",
        issue = "29598",
        reason = "`trace_macros` is not stable enough for use and is subject to change"
    )]
    #[rustc_builtin_macro]
    #[macro_export]
    macro_rules! trace_macros {
        (true) => {{ /* compiler built-in */ }};
        (false) => {{ /* compiler built-in */ }};
    }

    /// 属性宏，用来应用派生宏（让编译器自动生成实现代码的宏）。
    ///
    /// 更多信息请参见[语言参考手册][the reference]。
    ///
    /// [the reference]: ../reference/attributes/derive.html
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_builtin_macro]
    pub macro derive($item:item) {
        /* compiler built-in */
    }

    /// 属性宏，用来应用派生宏，在 const 上下文（编译时就能求值的地方）中
    /// 实现 trait（规定类型需提供哪些能力的约定）。
    ///
    /// 更多信息请参见[语言参考手册][the reference]。
    ///
    /// [the reference]: ../../../reference/attributes/derive.html
    #[unstable(feature = "derive_const", issue = "143874")]
    #[rustc_builtin_macro]
    pub macro derive_const($item:item) {
        /* compiler built-in */
    }

    /// 属性宏，用在函数上，把这个函数变成单元测试（检查一小块代码是否正确的测试）。
    ///
    /// 更多信息请参见[语言参考手册][the reference]。
    ///
    /// [the reference]: ../../../reference/attributes/testing.html#the-test-attribute
    #[stable(feature = "rust1", since = "1.0.0")]
    #[allow_internal_unstable(test, rustc_attrs, coverage_attribute)]
    #[rustc_builtin_macro]
    pub macro test($item:item) {
        /* compiler built-in */
    }

    /// 属性宏，用在函数上，把这个函数变成基准测试（测量代码运行快慢的测试）。
    #[unstable(
        feature = "test",
        issue = "50297",
        reason = "`bench` is a part of custom test frameworks which are unstable"
    )]
    #[allow_internal_unstable(test, rustc_attrs, coverage_attribute)]
    #[rustc_builtin_macro]
    pub macro bench($item:item) {
        /* compiler built-in */
    }

    /// `#[test]` 和 `#[bench]` 宏的一个实现细节。
    #[unstable(
        feature = "custom_test_frameworks",
        issue = "50297",
        reason = "custom test frameworks are an unstable feature"
    )]
    #[allow_internal_unstable(test, rustc_attrs)]
    #[rustc_builtin_macro]
    pub macro test_case($item:item) {
        /* compiler built-in */
    }

    /// 属性宏，用在一个 static（静态变量）上，把它注册为全局分配器（为整个程序分配和释放内存的部件）。
    ///
    /// 另请参见 [`std::alloc::GlobalAlloc`](../../../std/alloc/trait.GlobalAlloc.html)。
    #[stable(feature = "global_allocator", since = "1.28.0")]
    #[allow_internal_unstable(rustc_attrs, ptr_alignment_type, core_intrinsics)]
    #[rustc_builtin_macro]
    pub macro global_allocator($item:item) {
        /* compiler built-in */
    }

    /// 属性宏，用在函数上，给它加上一个后置条件（post-condition，函数执行之后必须成立的条件）。
    ///
    /// 这个属性带有一个参数词法单元树（token tree，一串还没解析的代码片段），它会
    /// 最终被解析成一个单参数的闭包（closure，可以当作值传来传去的小函数）表达式，
    /// 调用时传入的是返回值的引用。
    #[unstable(feature = "contracts", issue = "128044")]
    #[allow_internal_unstable(contracts_internals)]
    #[rustc_builtin_macro]
    pub macro contracts_ensures($item:item) {
        /* compiler built-in */
    }

    /// 属性宏，用在函数上，给它加上一个前置条件（precondition，函数执行之前必须成立的条件）。
    ///
    /// 这个属性带有一个参数词法单元树（token tree，一串还没解析的代码片段），它会
    /// 最终被解析成一个布尔表达式，里面可以访问
    /// 函数的形参（定义函数时列出的参数名）。
    #[unstable(feature = "contracts", issue = "128044")]
    #[allow_internal_unstable(contracts_internals)]
    #[rustc_builtin_macro]
    pub macro contracts_requires($item:item) {
        /* compiler built-in */
    }

    /// 属性宏，用在函数上，把这个函数注册为内存分配失败时的处理函数。
    ///
    /// 另请参见 [`std::alloc::handle_alloc_error`](../../../std/alloc/fn.handle_alloc_error.html)。
    #[unstable(feature = "alloc_error_handler", issue = "51540")]
    #[allow_internal_unstable(rustc_attrs)]
    #[rustc_builtin_macro]
    pub macro alloc_error_handler($item:item) {
        /* compiler built-in */
    }

    /// 如果传进来的路径可以访问，就保留它所应用的项（item，函数、结构体这类代码单元）；否则就把它删掉。
    #[unstable(
        feature = "cfg_accessible",
        issue = "64797",
        reason = "`cfg_accessible` is not fully implemented"
    )]
    #[rustc_builtin_macro]
    pub macro cfg_accessible($item:item) {
        /* compiler built-in */
    }

    /// 展开它所应用的代码片段中所有的 `#[cfg]` 和 `#[cfg_attr]` 属性。
    #[unstable(
        feature = "cfg_eval",
        issue = "82679",
        reason = "`cfg_eval` is a recently implemented feature"
    )]
    #[rustc_builtin_macro]
    pub macro cfg_eval($($tt:tt)*) {
        /* compiler built-in */
    }

    /// 提供一组类型别名（给类型起的另一个名字），以及其他含有不透明类型（opaque type，只告诉你它实现了哪些 trait、不告诉你具体是什么类型）的类型定义，
    /// 用在一个带函数体的项上。这份名单会用在那个函数体里，来定义不透明
    /// 类型背后隐藏的真实类型。
    /// 只能用在有函数体的东西上。
    #[unstable(
        feature = "type_alias_impl_trait",
        issue = "63063",
        reason = "`type_alias_impl_trait` has open design concerns"
    )]
    #[rustc_builtin_macro]
    pub macro define_opaque($($tt:tt)*) {
        /* compiler built-in */
    }

    /// 类型标注（type ascription，显式写出某个值应有的类型）的不稳定占位符。
    #[allow_internal_unstable(internal_syntax)]
    #[unstable(
        feature = "type_ascription",
        issue = "101728",
        reason = "placeholder syntax for type ascription"
    )]
    #[diagnostic::opaque]
    pub macro type_ascribe($expr:expr, $ty:ty) {
        k#type_ascribe($expr, $ty)
    }

    /// 解引用模式（deref pattern，按指针所指内容的结构来匹配的模式）的不稳定占位符。
    #[allow_internal_unstable(internal_syntax)]
    #[unstable(
        feature = "deref_patterns",
        issue = "87121",
        reason = "placeholder syntax for deref patterns"
    )]
    #[diagnostic::opaque]
    pub macro deref($pat:pat) {
        k#deref($pat)
    }

    /// 派生宏（让编译器自动生成实现代码的宏），用来生成 `From` trait 的实现。
    /// 目前，它只能用在只有一个字段的结构体上。
    // Note that the macro is in a different module than the `From` trait,
    // to avoid triggering an unstable feature being used if someone imports
    // `std::convert::From`.
    #[rustc_builtin_macro]
    #[unstable(feature = "derive_from", issue = "144889")]
    pub macro From($item: item) {
        /* compiler built-in */
    }

    /// 可在外部实现的项（Externally Implementable Item）：定义一个属性宏，它可以替换掉
    /// 它所应用的那个项。
    #[unstable(feature = "extern_item_impls", issue = "125418")]
    #[rustc_builtin_macro]
    #[allow_internal_unstable(eii_internals, decl_macro, rustc_attrs)]
    pub macro eii($item:item) {
        /* compiler built-in */
    }

    /// 不安全的可在外部实现的项（Unsafely Externally Implementable Item）：定义一个 unsafe 属性宏，它可以替换掉
    /// 它所应用的那个项。
    #[unstable(feature = "extern_item_impls", issue = "125418")]
    #[rustc_builtin_macro]
    #[allow_internal_unstable(eii_internals, decl_macro, rustc_attrs)]
    pub macro unsafe_eii($item:item) {
        /* compiler built-in */
    }

    /// EII（可在外部实现的项）的实现细节
    #[unstable(feature = "eii_internals", issue = "none")]
    #[rustc_builtin_macro]
    pub macro eii_declaration($item:item) {
        /* compiler built-in */
    }
}
