use crate::future::Future;

/// 转换成 `Future`。
///
/// 给某个类型实现 `IntoFuture`，你就定义了如何把它转换成
/// future（代表一次异步计算、结果可能还没算出来的值）。
///
/// # <a id="await-desugaring"></a>`.await` 的脱糖（把简写展开成基本写法）
///
/// `.await` 关键字会先脱糖成对 `IntoFuture::into_future` 的一次调用，
/// 然后才去轮询这个 future，直到它完成。`IntoFuture` 已经为
/// 所有 `T: Future` 做了实现，这意味着 `into_future` 方法
/// 在所有 future 上都可以使用。
///
/// ```no_run
/// use std::future::IntoFuture;
///
/// # async fn foo() {
/// let v = async { "meow" };
/// let mut fut = v.into_future();
/// assert_eq!("meow", fut.await);
/// # }
/// ```
///
/// # <a id="async-builders"></a>异步构建器
///
/// 手动实现 future 时，常常需要做这样的选择：
/// 是为某个类型实现 `Future`，还是实现 `IntoFuture`。在大多数情况下，实现 `Future`
/// 都是不错的选择。不过，在实现“异步构建器”类型时，实现 `IntoFuture`
/// 最有用；这类类型允许它们的值在被
/// `.await` 之前修改多次。
///
/// ```rust
/// use std::future::{ready, Ready, IntoFuture};
///
/// /// Eventually multiply two numbers
/// pub struct Multiply {
///     num: u16,
///     factor: u16,
/// }
///
/// impl Multiply {
///     /// Constructs a new instance of `Multiply`.
///     pub fn new(num: u16, factor: u16) -> Self {
///         Self { num, factor }
///     }
///
///     /// Set the number to multiply by the factor.
///     pub fn number(mut self, num: u16) -> Self {
///         self.num = num;
///         self
///     }
///
///     /// Set the factor to multiply the number with.
///     pub fn factor(mut self, factor: u16) -> Self {
///         self.factor = factor;
///         self
///     }
/// }
///
/// impl IntoFuture for Multiply {
///     type Output = u16;
///     type IntoFuture = Ready<Self::Output>;
///
///     fn into_future(self) -> Self::IntoFuture {
///         ready(self.num * self.factor)
///     }
/// }
///
/// // NOTE: Rust does not yet have an `async fn main` function, that functionality
/// // currently only exists in the ecosystem.
/// async fn run() {
///     let num = Multiply::new(0, 0)  // initialize the builder to number: 0, factor: 0
///         .number(2)                 // change the number to 2
///         .factor(2)                 // change the factor to 2
///         .await;                    // convert to future and .await
///
///     assert_eq!(num, 4);
/// }
/// ```
///
/// # <a id="usage-in-trait-bounds"></a>在 trait 约束中的用法
///
/// 在 trait 约束里使用 `IntoFuture`，可以让一个函数同时对下面两者泛型（不限定成某一种具体类型）：
/// `Future` 和 `IntoFuture`。这对函数的使用者很方便，这样一来，
/// 他们使用这个函数时，就不必多调用一次
/// `IntoFuture::into_future` 来得到一个 `Future` 实例：
///
/// ```rust
/// use std::future::IntoFuture;
///
/// /// Converts the output of a future to a string.
/// async fn fut_to_string<Fut>(fut: Fut) -> String
/// where
///     Fut: IntoFuture,
///     Fut::Output: std::fmt::Debug,
/// {
///     format!("{:?}", fut.await)
/// }
/// ```
#[stable(feature = "into_future", since = "1.64.0")]
#[rustc_diagnostic_item = "IntoFuture"]
#[diagnostic::on_unimplemented(
    label = "`{Self}` is not a future",
    message = "`{Self}` is not a future",
    note = "{Self} must be a future or must implement `IntoFuture` to be awaited"
)]
pub trait IntoFuture {
    /// 这个 future 完成时会产出的结果。
    #[stable(feature = "into_future", since = "1.64.0")]
    type Output;

    /// 我们会把这个值转换成哪一种 future？
    #[stable(feature = "into_future", since = "1.64.0")]
    type IntoFuture: Future<Output = Self::Output>;

    /// 从一个值创建 future。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```no_run
    /// use std::future::IntoFuture;
    ///
    /// # async fn foo() {
    /// let v = async { "meow" };
    /// let mut fut = v.into_future();
    /// assert_eq!("meow", fut.await);
    /// # }
    /// ```
    #[stable(feature = "into_future", since = "1.64.0")]
    #[lang = "into_future"]
    fn into_future(self) -> Self::IntoFuture;
}

#[stable(feature = "into_future", since = "1.64.0")]
impl<F: Future> IntoFuture for F {
    type Output = F::Output;
    type IntoFuture = F;

    fn into_future(self) -> Self::IntoFuture {
        self
    }
}
