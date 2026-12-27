//! `Default` trait，供有默认值的类型使用。

#![stable(feature = "rust1", since = "1.0.0")]

use crate::ascii::Char as AsciiChar;

/// 一个用来给类型提供一个有用默认值的 trait。
///
/// 有时候，你想退而使用某种默认值，但
/// 并不太在意它具体是什么。`struct`（结构体）
/// 用来定义一组选项时，这种情况就很常见：
///
/// ```
/// # #[allow(dead_code)]
/// struct SomeOptions {
///     foo: i32,
///     bar: f32,
/// }
/// ```
///
/// 怎样定义默认值呢？可以用 `Default`：
///
/// ```
/// # #[allow(dead_code)]
/// #[derive(Default)]
/// struct SomeOptions {
///     foo: i32,
///     bar: f32,
/// }
///
/// fn main() {
///     let options: SomeOptions = Default::default();
/// }
/// ```
///
/// 这样，各项默认值就都有了。Rust 为各种基本类型（语言内置的最基础的类型）实现了 `Default`。
///
/// 如果你想改掉其中某一个选项，同时保留其他选项的默认值：
///
/// ```
/// # #[allow(dead_code)]
/// # #[derive(Default)]
/// # struct SomeOptions {
/// #     foo: i32,
/// #     bar: f32,
/// # }
/// fn main() {
///     let options = SomeOptions { foo: 42, ..Default::default() };
/// }
/// ```
///
/// ## <a id="derivable"></a>可派生
///
/// 这个 trait（规定类型需提供哪些能力的约定）可以配合 `#[derive]`（派生：让编译器自动生成实现）使用，前提是类型的所有字段都实现了
/// `Default`。用 `derive` 派生时，它会使用每个字段所属类型的默认值。
///
/// ### <a id="enums"></a>`enum`（枚举）
///
/// 对 `enum` 使用 `#[derive(Default)]` 时，你需要选一个单元变体（枚举里不带任何数据的那种取值）作为
/// 默认值。做法是把 `#[default]` 属性标在这个变体上。
///
/// ```
/// #[derive(Default)]
/// enum Kind {
///     #[default]
///     A,
///     B,
///     C,
/// }
/// ```
///
/// `#[default]` 属性不能用在非单元变体（带数据的变体）或非穷尽变体（标记为 non_exhaustive，以后还可能增加新变体）上。
///
/// `#[default]` 属性在 Rust 1.62.0 中成为稳定功能。
///
/// ## <a id="how-can-i-implement-default"></a>如何实现 `Default`？
///
/// 为 `default()` 方法提供一个实现，让它返回你的类型中
/// 应该作为默认值的那个值：
///
/// ```
/// # #![allow(dead_code)]
/// enum Kind {
///     A,
///     B,
///     C,
/// }
///
/// impl Default for Kind {
///     fn default() -> Self { Kind::A }
/// }
/// ```
///
/// # <a id="examples"></a>示例
///
/// ```
/// # #[allow(dead_code)]
/// #[derive(Default)]
/// struct SomeOptions {
///     foo: i32,
///     bar: f32,
/// }
/// ```
#[rustc_diagnostic_item = "Default"]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
pub const trait Default: Sized {
    /// 返回一个类型的“默认值”。
    ///
    /// 默认值常常是某种初始值、单位元（和别的值运算时，对方保持不变，比如加法中的 0），或者其他任何
    /// 当作默认值都有道理的东西。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 使用内置的默认值：
    ///
    /// ```
    /// let i: i8 = Default::default();
    /// let (x, y): (Option<String>, f64) = Default::default();
    /// let (a, b, (c, d)): (i32, u32, (bool, bool)) = Default::default();
    /// ```
    ///
    /// 自己动手实现默认值：
    ///
    /// ```
    /// # #[allow(dead_code)]
    /// enum Kind {
    ///     A,
    ///     B,
    ///     C,
    /// }
    ///
    /// impl Default for Kind {
    ///     fn default() -> Self { Kind::A }
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "default_fn"]
    fn default() -> Self;
}

/// 派生宏（自动生成实现的宏），用于生成 `Default` trait 的实现。
#[rustc_builtin_macro(Default, attributes(default))]
#[stable(feature = "builtin_macro_prelude", since = "1.38.0")]
#[allow_internal_unstable(core_intrinsics)]
pub macro Default($item:item) {
    /* compiler built-in */
}

macro_rules! default_impl {
    ($t:ty, $v:expr, $doc:tt) => {
        #[stable(feature = "rust1", since = "1.0.0")]
        #[rustc_const_unstable(feature = "const_default", issue = "143894")]
        const impl Default for $t {
            #[inline(always)]
            #[doc = $doc]
            fn default() -> $t {
                $v
            }
        }
    };
}

default_impl! { (), (), "Returns the default value of `()`" }
default_impl! { bool, false, "Returns the default value of `false`" }
default_impl! { char, '\x00', "Returns the default value of `\\x00`" }
default_impl! { AsciiChar, AsciiChar::Null, "Returns the default value of `Null`" }

default_impl! { usize, 0, "Returns the default value of `0`" }
default_impl! { u8, 0, "Returns the default value of `0`" }
default_impl! { u16, 0, "Returns the default value of `0`" }
default_impl! { u32, 0, "Returns the default value of `0`" }
default_impl! { u64, 0, "Returns the default value of `0`" }
default_impl! { u128, 0, "Returns the default value of `0`" }

default_impl! { isize, 0, "Returns the default value of `0`" }
default_impl! { i8, 0, "Returns the default value of `0`" }
default_impl! { i16, 0, "Returns the default value of `0`" }
default_impl! { i32, 0, "Returns the default value of `0`" }
default_impl! { i64, 0, "Returns the default value of `0`" }
default_impl! { i128, 0, "Returns the default value of `0`" }

default_impl! { f16, 0.0f16, "Returns the default value of `0.0`" }
default_impl! { f32, 0.0f32, "Returns the default value of `0.0`" }
default_impl! { f64, 0.0f64, "Returns the default value of `0.0`" }
default_impl! { f128, 0.0f128, "Returns the default value of `0.0`" }
