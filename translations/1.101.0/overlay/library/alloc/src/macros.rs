/// 创建一个包含这些参数的 [`Vec`]。
///
/// `vec!` 让你能用和数组表达式相同的语法来定义 `Vec`。
/// 这个宏有两种写法：
///
/// - 创建一个包含给定元素列表的 [`Vec`]：
///
/// ```
/// let v = vec![1, 2, 3];
/// assert_eq!(v[0], 1);
/// assert_eq!(v[1], 2);
/// assert_eq!(v[2], 3);
/// ```
///
/// - 用给定的一个元素和数量创建一个 [`Vec`]：
///
/// ```
/// let v = vec![1; 3];
/// assert_eq!(v, [1, 1, 1]);
/// ```
///
/// 注意，和数组表达式不同，这种写法支持所有
/// 实现了 [`Clone`] 的元素，而且元素的个数不必
/// 是常量。
///
/// 这会用 `clone` 来复制一个表达式，所以把它用于
/// `Clone` 实现不太标准的类型时要小心。举个例子，
/// `vec![Rc::new(1); 5]` 会创建一个向量，里面的五个引用
/// 都指向同一个装箱的整数值，而不是五个引用各自指向独立装箱的
/// 整数。
///
/// 另外，注意 `vec![expr; 0]` 是允许的，它会生成一个空向量。
/// 不过，它仍然会对 `expr` 求值，然后立刻丢弃得到的结果值，所以要
/// 留意副作用（表达式求值时顺带产生的其他影响）。
///
/// [`Vec`]: crate::vec::Vec
#[cfg(not(no_global_oom_handling))]
#[macro_export]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "vec_macro"]
#[allow_internal_unstable(rustc_attrs, liballoc_internals)]
#[rustc_diagnostic_opaque]
macro_rules! vec {
    () => (
        $crate::vec::Vec::new()
    );
    ($elem:expr; $n:expr) => (
        $crate::vec::from_elem_global($elem, $n)
    );
    ($($x:expr),+ $(,)?) => (
        // Using `write_box_via_move` produces a dramatic improvement in stack usage for unoptimized
        // programs using this code path to construct large Vecs. We can't use `write_via_move`
        // because this entire invocation has to remain a call chain without `let` bindings, or else
        // inference and temporary lifetimes change and things break (see `vec-macro-rvalue-scope`,
        // `vec-macro-coercions`, and `autoderef-vec-box-fn-36786` tests).
        //
        // `box_assume_init_into_vec_unsafe` isn't actually safe but the way we use it here is. We
        // can't use an unsafe block as that would also wrap `$x`.
        $crate::boxed::box_assume_init_into_vec_unsafe(
            $crate::intrinsics::write_box_via_move($crate::boxed::Box::new_uninit(), [$($x),+])
        )
    );
}

/// 通过插值（interpolation，把表达式的值填进字符串里）运行时表达式来创建一个 `String`。
///
/// `format!` 接收的第一个参数是格式化字符串。它必须是一个字符串
/// 字面量。格式化字符串的强大之处在于其中包含的 `{}`。
/// 传给 `format!` 的额外参数会替换掉格式化字符串里的 `{}`，
/// 默认按参数给出的顺序来替换；如果使用了具名参数（带名字的参数）或位置参数（按编号指定用第几个），
/// 就不按这个顺序了。
///
/// 请看 [`std::fmt` 中的格式化语法文档](../std/fmt/index.html)，
/// 了解详细内容。
///
/// `format!` 的一个常见用途是拼接字符串和插值。
/// [`print!`] 和 [`write!`] 宏也使用同样的约定，
/// 具体用哪个取决于字符串要写到哪里；所有这些宏在内部都使用 [`format_args!`]。
///
/// 要把单个值转换成字符串，请使用 [`to_string`] 方法。它
/// 会使用 [`Display`] 这个格式化 trait。
///
/// 要把几个字面量拼接成一个 `&'static str`，请使用 [`concat!`] 宏。
///
/// [`print!`]: ../std/macro.print.html
/// [`write!`]: core::write
/// [`format_args!`]: core::format_args
/// [`to_string`]: crate::string::ToString
/// [`Display`]: core::fmt::Display
/// [`concat!`]: core::concat
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果格式化 trait 的实现返回了错误，`format!` 就会 panic。
/// 这说明该实现写得不对，
/// 因为 `fmt::Write for String` 本身从不返回错误。
///
/// # <a id="examples"></a>示例
///
/// ```
/// # #![allow(unused_must_use)]
/// format!("test");                             // => "test"
/// format!("hello {}", "world!");               // => "hello world!"
/// format!("x = {}, y = {val}", 10, val = 30);  // => "x = 10, y = 30"
/// let (x, y) = (1, 2);
/// format!("{x} + {y} = 3");                    // => "1 + 2 = 3"
/// ```
#[macro_export]
#[stable(feature = "rust1", since = "1.0.0")]
#[allow_internal_unstable(hint_must_use, liballoc_internals)]
#[rustc_diagnostic_item = "format_macro"]
#[rustc_diagnostic_opaque]
macro_rules! format {
    ($($arg:tt)*) => {
        $crate::__export::must_use({
            $crate::fmt::format($crate::__export::format_args!($($arg)*))
        })
    }
}
