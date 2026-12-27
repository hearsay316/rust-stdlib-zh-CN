//! 标准库宏
//!
//! 这个模块包含一组从标准库
//! 导出的宏。在链接到标准
//! 库时，每个宏都可以使用。
// ignore-tidy-file-dbg

#[cfg(test)]
mod tests;

#[doc = include_str!("../../core/src/macros/panic.md")]
#[macro_export]
#[rustc_builtin_macro(std_panic)]
#[stable(feature = "rust1", since = "1.0.0")]
#[allow_internal_unstable(edition_panic)]
#[cfg_attr(not(test), rustc_diagnostic_item = "std_panic_macro")]
macro_rules! panic {
    // Expands to either `$crate::panic::panic_2015` or `$crate::panic::panic_2021`
    // depending on the edition of the caller.
    ($($arg:tt)*) => {
        /* compiler built-in */
    };
}

/// 打印到标准输出。
///
/// 和 [`println!`] 宏等价，只是不会
/// 在消息的末尾打印换行符。
///
/// 注意，标准输出默认通常是按行缓冲的，所以
/// 可能需要使用 [`io::stdout().flush()`][flush] 来确保输出
/// 立即被发出去。
///
/// `print!` 宏在每次调用时都会锁定标准输出。如果你
/// 在一个热点循环（频繁执行的循环）里调用 `print!`，这种行为可能成为循环的瓶颈。
/// 为了避免这一点，用 [`io::stdout().lock()`][lock] 来锁定标准输出：
/// ```
/// use std::io::{stdout, Write};
///
/// let mut lock = stdout().lock();
/// write!(lock, "hello world").unwrap();
/// ```
///
/// `print!` 只应该用于程序的主要输出。
/// 错误消息和进度消息请改用 [`eprint!`] 来打印。
///
/// 关于宏参数语法的细节，请参阅 [`std::fmt`](crate::fmt) 中的
/// 格式化文档。
///
/// [flush]: crate::io::Write::flush
/// [`println!`]: crate::println
/// [`eprint!`]: crate::eprint
/// [lock]: crate::io::Stdout
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 写入 `io::stdout()` 失败时会 panic。
///
/// 向非阻塞的标准输出写入可能导致错误，这会让
/// 这个宏 panic。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::io::{self, Write};
///
/// print!("this ");
/// print!("will ");
/// print!("be ");
/// print!("on ");
/// print!("the ");
/// print!("same ");
/// print!("line ");
///
/// io::stdout().flush().unwrap();
///
/// print!("this string has a newline, why not choose println! instead?\n");
///
/// io::stdout().flush().unwrap();
/// ```
#[macro_export]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "print_macro")]
#[allow_internal_unstable(print_internals)]
#[rustc_diagnostic_opaque]
macro_rules! print {
    ($($arg:tt)*) => {{
        $crate::io::_print($crate::format_args!($($arg)*));
    }};
}

/// 打印到标准输出，并带上一个换行符。
///
/// 在所有平台上，这个换行符都只是换行符（LINE FEED）字符（`\n`/`U+000A`），
/// （没有额外的回车符（CARRIAGE RETURN，`\r`/`U+000D`)）。
///
/// 这个宏使用和 [`format!`] 相同的语法，只是改为写入标准输出。
/// 更多信息请参阅 [`std::fmt`]。
///
/// `println!` 宏在每次调用时都会锁定标准输出。如果你
/// 在一个热点循环（频繁执行的循环）里调用 `println!`，这种行为可能成为循环的瓶颈。
/// 为了避免这一点，用 [`io::stdout().lock()`][lock] 来锁定标准输出：
/// ```
/// use std::io::{stdout, Write};
///
/// let mut lock = stdout().lock();
/// writeln!(lock, "hello world").unwrap();
/// ```
///
/// `println!` 只应该用于程序的主要输出。
/// 错误消息和进度消息请改用 [`eprintln!`] 来打印。
///
/// 关于宏参数语法的细节，请参阅 [`std::fmt`](crate::fmt) 中的
/// 格式化文档。
///
/// [`std::fmt`]: crate::fmt
/// [`eprintln!`]: crate::eprintln
/// [lock]: crate::io::Stdout
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 写入 [`io::stdout`] 失败时会 panic。
///
/// 向非阻塞的标准输出写入可能导致错误，这会让
/// 这个宏 panic。
///
/// [`io::stdout`]: crate::io::stdout
///
/// # <a id="examples"></a>示例
///
/// ```
/// println!(); // prints just a newline
/// println!("hello there!");
/// println!("format {} arguments", "some");
/// let local_variable = "some";
/// println!("format {local_variable} arguments");
/// ```
#[macro_export]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "println_macro")]
#[allow_internal_unstable(print_internals, format_args_nl)]
#[rustc_diagnostic_opaque]
macro_rules! println {
    () => {
        $crate::print!("\n")
    };
    ($($arg:tt)*) => {{
        $crate::io::_print($crate::format_args_nl!($($arg)*));
    }};
}

/// 打印到标准错误。
///
/// 和 [`print!`] 宏等价，只是输出会写到
/// [`io::stderr`] 而不是 [`io::stdout`]。使用示例请参阅 [`print!`] 的
/// 文档。
///
/// `eprint!` 只应该用于错误消息和进度消息。请改用 `print!`
/// 来输出程序的主要结果。
///
/// [`io::stderr`]: crate::io::stderr
/// [`io::stdout`]: crate::io::stdout
///
/// 关于宏参数语法的细节，请参阅 [`std::fmt`](crate::fmt) 中的
/// 格式化文档。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 写入 `io::stderr` 失败时会 panic。
///
/// 向非阻塞的标准错误写入可能导致错误，这会让
/// 这个宏 panic。
///
/// # <a id="examples"></a>示例
///
/// ```
/// eprint!("Error: Could not complete task");
/// ```
#[macro_export]
#[stable(feature = "eprint", since = "1.19.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "eprint_macro")]
#[allow_internal_unstable(print_internals)]
macro_rules! eprint {
    ($($arg:tt)*) => {{
        $crate::io::_eprint($crate::format_args!($($arg)*));
    }};
}

/// 打印到标准错误，并带上一个换行符。
///
/// 和 [`println!`] 宏等价，只是输出会写到
/// [`io::stderr`] 而不是 [`io::stdout`]。使用示例请参阅 [`println!`] 的
/// 文档。
///
/// `eprintln!` 只应该用于错误消息和进度消息。请改用 `println!`
/// 来输出程序的主要结果。
///
/// 关于宏参数语法的细节，请参阅 [`std::fmt`](crate::fmt) 中的
/// 格式化文档。
///
/// [`io::stderr`]: crate::io::stderr
/// [`io::stdout`]: crate::io::stdout
/// [`println!`]: crate::println
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 写入 `io::stderr` 失败时会 panic。
///
/// 向非阻塞的标准错误写入可能导致错误，这会让
/// 这个宏 panic。
///
/// # <a id="examples"></a>示例
///
/// ```
/// eprintln!("Error: Could not complete task");
/// ```
#[macro_export]
#[stable(feature = "eprint", since = "1.19.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "eprintln_macro")]
#[allow_internal_unstable(print_internals, format_args_nl)]
macro_rules! eprintln {
    () => {
        $crate::eprint!("\n")
    };
    ($($arg:tt)*) => {{
        $crate::io::_eprint($crate::format_args_nl!($($arg)*));
    }};
}

/// 打印并返回给定表达式的值，用于快速而粗糙的
/// 调试。
///
/// 一个例子：
///
/// ```rust
/// let a = 2;
/// let b = dbg!(a * 2) + 1;
/// //      ^-- prints: [src/main.rs:2:9] a * 2 = 4
/// assert_eq!(b, 5);
/// ```
///
/// 这个宏的工作方式是：使用给定表达式所属类型的 `Debug` 实现，
/// 把这个值打印到 [stderr]，同时打印
/// 宏调用在源码中的位置，以及这个表达式的
/// 源代码。
///
/// 在一个表达式上调用这个宏会移动它并获得它的
/// 所有权，然后原样返回求值后的表达式。如果
/// 表达式的类型没有实现 `Copy`，而你又不想
/// 放弃所有权，那么可以改用 `dbg!(&expr)` 来
/// 借用某个表达式 `expr`。
///
/// `dbg!` 宏在发行构建（release 构建）里的工作方式完全相同。
/// 这在调试只在发行
/// 构建中出现的问题时很有用，在发行模式下调试明显更快时也很有用。
///
/// 注意，这个宏是当作调试工具来设计的，因此
/// 你应该避免让对它的使用长期留在版本控制里
/// （测试及类似的地方除外）。
/// 生产代码里的调试输出最好用别的工具
/// 来做，例如 [`log`] crate 里的 [`debug!`] 宏。
///
/// # <a id="stability"></a>稳定性
///
/// 不应该依赖这个宏打印的确切输出，
/// 它将来可能会变。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 写入 `io::stderr` 失败时会 panic。
///
/// # <a id="further-examples"></a>更多示例
///
/// 和方法调用一起用：
///
/// ```rust
/// fn foo(n: usize) {
///     if let Some(_) = dbg!(n.checked_sub(4)) {
///         // ...
///     }
/// }
///
/// foo(3)
/// ```
///
/// 这会打印到 [stderr]：
///
/// ```text,ignore
/// [src/main.rs:2:22] n.checked_sub(4) = None
/// ```
///
/// 朴素的阶乘实现：
///
/// ```rust
/// fn factorial(n: u32) -> u32 {
///     if dbg!(n <= 1) {
///         dbg!(1)
///     } else {
///         dbg!(n * factorial(n - 1))
///     }
/// }
///
/// dbg!(factorial(4));
/// ```
///
/// 这会打印到 [stderr]：
///
/// ```text,ignore
/// [src/main.rs:2:8] n <= 1 = false
/// [src/main.rs:2:8] n <= 1 = false
/// [src/main.rs:2:8] n <= 1 = false
/// [src/main.rs:2:8] n <= 1 = true
/// [src/main.rs:3:9] 1 = 1
/// [src/main.rs:7:9] n * factorial(n - 1) = 2
/// [src/main.rs:7:9] n * factorial(n - 1) = 6
/// [src/main.rs:7:9] n * factorial(n - 1) = 24
/// [src/main.rs:9:1] factorial(4) = 24
/// ```
///
/// `dbg!(..)` 宏会移动输入：
///
/// ```compile_fail
/// /// A wrapper around `usize` which importantly is not Copyable.
/// #[derive(Debug)]
/// struct NoCopy(usize);
///
/// let a = NoCopy(42);
/// let _ = dbg!(a); // <-- `a` is moved here.
/// let _ = dbg!(a); // <-- `a` is moved again; error!
/// ```
///
/// 你也可以不带值地使用 `dbg!()`，只是
/// 在执行到它时打印文件和行号。
///
/// 最后，如果你想用 `dbg!(..)` 处理多个值，它会
/// 把它们当作一个元组（并且也会返回它）：
///
/// ```
/// assert_eq!(dbg!(1usize, 2u32), (1, 2));
/// ```
///
/// 不过，带尾随逗号的单个参数仍然不会被当作
/// 元组，这遵循了宏
/// 调用中忽略尾随逗号的惯例。如果你需要一个一元组（只含一个元素的元组），可以直接使用它：
///
/// ```
/// assert_eq!(1, dbg!(1u32,)); // trailing comma ignored
/// assert_eq!((1,), dbg!((1u32,))); // 1-tuple
/// ```
///
/// [stderr]: https://en.wikipedia.org/wiki/Standard_streams#Standard_error_(stderr)
/// [`debug!`]: https://docs.rs/log/*/log/macro.debug.html
/// [`log`]: https://crates.io/crates/log
#[macro_export]
#[cfg_attr(not(test), rustc_diagnostic_item = "dbg_macro")]
#[stable(feature = "dbg_macro", since = "1.32.0")]
#[rustc_diagnostic_opaque]
macro_rules! dbg {
    // NOTE: We cannot use `concat!` to make a static string as a format argument
    // of `eprintln!` because `file!` could contain a `{` or
    // `$val` expression could be a block (`{ .. }`), in which case the `eprintln!`
    // will be malformed.
    () => {
        $crate::eprintln!("[{}:{}:{}]", $crate::file!(), $crate::line!(), $crate::column!())
    };
    ($val:expr $(,)?) => {
        // Use of `match` here is intentional because it affects the lifetimes
        // of temporaries - https://stackoverflow.com/a/48732525/1063961
        match $val {
            tmp => {
                $crate::eprintln!("[{}:{}:{}] {} = {:#?}",
                    $crate::file!(),
                    $crate::line!(),
                    $crate::column!(),
                    $crate::stringify!($val),
                    // The `&T: Debug` check happens here (not in the format literal desugaring)
                    // to avoid format literal related messages and suggestions.
                    &&tmp as &dyn $crate::fmt::Debug,
                );
                tmp
            }
        }
    };
    ($($val:expr),+ $(,)?) => {
        ($($crate::dbg!($val)),+,)
    };
}

#[doc(hidden)]
#[macro_export]
#[allow_internal_unstable(hash_map_internals)]
#[unstable(feature = "hash_map_internals", issue = "none")]
macro_rules! repetition_utils {
    (@count $($tokens:tt),*) => {{
        [$($crate::repetition_utils!(@replace $tokens => ())),*].len()
    }};

    (@replace $x:tt => $y:tt) => { $y }
}

/// 创建一个包含这些参数的 [`HashMap`]。
///
/// `hash_map!` 让你可以指定
/// 组成 [`HashMap`] 的条目，其中键和值用 `=>` 分隔。
///
/// 条目之间用逗号分隔，允许有尾随逗号。
///
/// 它在语义上等价于反复使用 [`HashMap::insert`]，
/// 作用在一个新创建的哈希表上。
///
/// `hash_map!` 会通过
/// 使用 [`HashMap::with_capacity`] 来尽量避免重复的重新分配。
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// #![feature(hash_map_macro)]
/// use std::hash_map;
///
/// let map = hash_map! {
///     "key" => "value",
///     "key1" => "value1"
/// };
///
/// assert_eq!(map.get("key"), Some(&"value"));
/// assert_eq!(map.get("key1"), Some(&"value1"));
/// assert!(map.get("brrrrrrooooommm").is_none());
/// ```
///
/// 加上尾随逗号也可以
///
///```rust
/// #![feature(hash_map_macro)]
/// use std::hash_map;
///
/// let map = hash_map! {
///     "key" => "value", // notice the ,
/// };
///
/// assert_eq!(map.get("key"), Some(&"value"));
/// ```
///
/// 键和值会被移动到这个 HashMap 里。
///
/// [`HashMap`]: crate::collections::HashMap
/// [`HashMap::insert`]: crate::collections::HashMap::insert
/// [`HashMap::with_capacity`]: crate::collections::HashMap::with_capacity
#[macro_export]
#[allow_internal_unstable(hash_map_internals)]
#[unstable(feature = "hash_map_macro", issue = "144032")]
macro_rules! hash_map {
    () => {{
        $crate::collections::HashMap::new()
    }};

    ( $( $key:expr => $value:expr ),* $(,)? ) => {{
        let mut map = $crate::collections::HashMap::with_capacity(
            const { $crate::repetition_utils!(@count $($key),*) }
        );
        $( map.insert($key, $value); )*
        map
    }}
}

/// 一个属性宏，在 rustdoc 下把函数体替换成 `loop {}`。
///
/// 这让针对特定目标的函数可以在其他目标上
/// 也生成文档，即使它们的函数体引用了在用于
/// 构建文档的目标上不可用的项。把它和 `#[cfg(any(doc, ...))]` 一起使用，就能把
/// 这样的函数包含在文档构建里。
///
/// 这个函数的签名在文档目标上仍然必须是有效的。
#[rustc_builtin_macro]
#[allow(unused_macros)]
pub(crate) macro rustdoc_skip_body($item:item) {
    /* compiler built-in */
}
