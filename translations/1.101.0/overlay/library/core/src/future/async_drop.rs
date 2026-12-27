#![unstable(feature = "async_drop", issue = "126482")]

#[allow(unused_imports)]
use core::future::Future;

#[allow(unused_imports)]
use crate::pin::Pin;
#[allow(unused_imports)]
use crate::task::{Context, Poll};

/// Drop trait 的异步版本（“异步”指遇到等待时不必卡住整个程序，可以先去做别的事）。
///
/// 当一个值不再被需要时，Rust 会对它运行“析构函数”（销毁值时负责清理的函数）。
/// 一个值不再被需要，最常见的原因是它离开了作用域（它在代码中有效的范围）。
/// 不过在别的情况下，析构函数也可能运行；这里的示例只关注离开作用域这一种情况。
/// 想了解其他那些情况，
/// 请看[参考文档][the reference]里讲析构函数的部分。
///
/// [the reference]: https://doc.rust-lang.org/reference/destructors.html
///
/// ## <a id="copy-and-dropasyncdrop-are-exclusive"></a>`Copy` 和 ([`Drop`]|`AsyncDrop`) 互斥（不能同时实现）
///
/// 你不能在同一个类型上同时实现 [`Copy`] 和 ([`Drop`]|`AsyncDrop`)。
/// 那些实现了 `Copy` 的类型，编译器会悄悄地复制它的值，
/// 这就让人很难预测析构函数会在什么时候运行、运行多少次。
/// 因此，这些类型不能有析构函数。
#[unstable(feature = "async_drop", issue = "126482")]
#[lang = "async_drop"]
pub trait AsyncDrop {
    /// 执行这个类型的异步析构函数。
    ///
    /// 当值离开作用域时，这个方法会被隐式（不用你写代码去调用）调用，
    /// 而且不能显式（在代码里直接写出来）调用。
    ///
    /// 这个方法被调用时，`self` 还没有被释放（占用的内存还没有归还）。
    /// 要等这个方法结束之后，才会释放。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    #[allow(async_fn_in_trait)]
    async fn drop(self: Pin<&mut Self>);
}

/// 异步 drop（以异步的方式销毁值）。
///
/// # <a id="safety"></a>安全要求
///
/// 指针 `_to_drop` 必须既能用来读、又能用来写，
/// 而且不只是在这个函数调用期间要这样，
/// 还要一直保持到返回的 future（代表一次异步计算的值）完成为止。
/// 其他安全方面需要注意的地方，请看 [ptr::drop_in_place]。
///
/// [ptr::drop_in_place]: crate::ptr::drop_in_place()
#[unstable(feature = "async_drop", issue = "126482")]
#[lang = "async_drop_in_place"]
pub async unsafe fn async_drop_in_place<T: ?Sized>(_to_drop: &mut T) {
    // Code here does not matter - this is replaced by the
    // real implementation by the compiler.
}
