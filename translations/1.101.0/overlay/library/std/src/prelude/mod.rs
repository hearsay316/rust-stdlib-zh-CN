//! # <a id="the-rust-prelude"></a>Rust 预导入模块
//!
//! Rust 的标准库里带着各种各样的东西。不过，如果
//! 你必须手动导入你用到的每一个东西，那会
//! 非常啰嗦。但导入程序从来不用的大量东西也
//! 不好。需要取得一个平衡。
//!
//! *预导入模块*（prelude）就是 Rust 自动导入到
//! 每个 Rust 程序里的东西的列表。它被保持得尽可能小，并且专注于
//! 东西，特别是 trait，它们几乎在每个 Rust
//! 程序里都会用到。
//!
//! # <a id="other-preludes"></a>其他预导入模块
//!
//! 预导入模块可以被看作一种模式，用来让多个类型的使用更
//! 方便。因此，你会在标准库里找到其他预导入模块，
//! 例如 [`std::io::prelude`]。Rust 生态系统中的各种库也可能
//! 定义它们自己的预导入模块。
//!
//! [`std::io::prelude`]: crate::io::prelude
//!
//! “这个预导入模块”和其他这些预导入模块的区别在于，它们
//! 不会被自动 `use`，必须手动导入。但这仍然
//! 比导入它们的所有组成部分要容易。
//!
//! # <a id="prelude-contents"></a>预导入模块的内容
//!
//! 预导入模块里包含哪些项取决于 crate 的版次（edition）。
//! 预导入模块的第一个版本用在 Rust 2015 和 Rust 2018 中，
//! 它位于 [`std::prelude::v1`]。
//! [`std::prelude::rust_2015`] 和 [`std::prelude::rust_2018`] 重新导出了这个预导入模块。
//! 它重新导出了以下内容：
//!
//! * <code>[std::marker]::{[Copy], [Send], [Sized], [Sync], [Unpin]}</code>，
//!   它们是表明类型基本性质的标记 trait（marker trait）。
//! * <code>[std::ops]::{[Fn], [FnMut], [FnOnce]}</code>，以及和它们类似的
//!   异步 trait，<code>[std::ops]::{[AsyncFn], [AsyncFnMut], [AsyncFnOnce]}</code>。
//! * <code>[std::ops]::[Drop]</code>，用来实现析构函数。
//! * <code>[std::mem]::[drop]</code>，一个便捷函数，用来显式地
//!   丢弃（drop）一个值。
//! * <code>[std::mem]::{[size_of], [size_of_val]}</code>，用来获取
//!   一个类型或值的大小。
//! * <code>[std::mem]::{[align_of], [align_of_val]}</code>，用来获取
//!   一个类型或值的对齐方式。
//! * <code>[std::boxed]::[Box]</code>，一种在堆上分配值的方式。
//! * <code>[std::borrow]::[ToOwned]</code>，那个转换 trait，它定义了
//!   [`to_owned`]，即用来从借用的类型
//!   创建拥有的类型的通用方法。
//! * <code>[std::clone]::[Clone]</code>，那个无处不在的 trait，它定义了
//!   [`clone`][Clone::clone]，用来产生一个值的副本的方法。
//! * <code>[std::cmp]::{[PartialEq], [PartialOrd], [Eq], [Ord]}</code>，
//!   它们是比较 trait，实现了比较运算符，经常
//!   出现在 trait 约束里。
//! * <code>[std::convert]::{[AsRef], [AsMut], [Into], [From]}</code>，
//!   通用转换，聪明的 API 作者用它们来创建重载的方法。
//! * <code>[std::default]::[Default]</code>，表示有默认值的类型。
//! * <code>[std::iter]::{[Iterator], [Extend], [IntoIterator], [DoubleEndedIterator],
//!   [ExactSizeIterator]}</code>，各种各样的迭代器。
//! * 大多数标准宏。
//! * <code>[std::option]::[Option]::{[self][Option], [Some], [None]}</code>，一个
//!   表示有或没有某个值的类型。这个类型用得非常
//!   普遍，所以它的变体也被导出了。
//! * <code>[std::result]::[Result]::{[self][Result], [Ok], [Err]}</code>，一个
//!   用于可能成功或失败的函数的类型。和 [`Option`] 一样，它的变体
//!   也被导出了。
//! * <code>[std::string]::{[String], [ToString]}</code>，堆分配的字符串。
//! * <code>[std::vec]::[Vec]</code>，一个可增长的、堆分配的向量（vector，可变长度的数组）。
//!
//! Rust 2021 中使用的预导入模块 [`std::prelude::rust_2021`] 包含上面所有内容，
//! 此外还重新导出了：
//!
//! * <code>[std::convert]::{[TryFrom], [TryInto]}</code>。
//! * <code>[std::iter]::[FromIterator]</code>。
//!
//! Rust 2024 中使用的预导入模块 [`std::prelude::rust_2024`] 包含上面所有内容，
//! 此外还重新导出了：
//!
//! * <code>[std::future]::{[Future], [IntoFuture]}</code>。
//!
//! [std::borrow]: crate::borrow
//! [std::boxed]: crate::boxed
//! [std::clone]: crate::clone
//! [std::cmp]: crate::cmp
//! [std::convert]: crate::convert
//! [std::default]: crate::default
//! [std::future]: crate::future
//! [std::iter]: crate::iter
//! [std::marker]: crate::marker
//! [std::mem]: crate::mem
//! [std::ops]: crate::ops
//! [std::option]: crate::option
//! [`std::prelude::v1`]: v1
//! [`std::prelude::rust_2015`]: rust_2015
//! [`std::prelude::rust_2018`]: rust_2018
//! [`std::prelude::rust_2021`]: rust_2021
//! [`std::prelude::rust_2024`]: rust_2024
//! [std::result]: crate::result
//! [std::slice]: crate::slice
//! [std::string]: crate::string
//! [std::vec]: mod@crate::vec
//! [`to_owned`]: crate::borrow::ToOwned::to_owned
//! [book-closures]: ../../book/ch13-01-closures.html
//! [book-dtor]: ../../book/ch15-03-drop.html
//! [book-enums]: ../../book/ch06-01-defining-an-enum.html
//! [book-iter]: ../../book/ch13-02-iterators.html
//! [Future]: crate::future::Future
//! [IntoFuture]: crate::future::IntoFuture

// No formatting: this file is nothing but re-exports, and their order is worth preserving.
#![cfg_attr(rustfmt, rustfmt::skip)]

#![stable(feature = "rust1", since = "1.0.0")]

pub mod v1;

/// Rust 标准库预导入模块的 2015 版。
///
/// 更多信息请参阅[模块级文档](self)。
#[stable(feature = "prelude_2015", since = "1.55.0")]
pub mod rust_2015 {
    #[stable(feature = "prelude_2015", since = "1.55.0")]
    #[doc(no_inline)]
    pub use super::v1::*;
}

/// Rust 标准库预导入模块的 2018 版。
///
/// 更多信息请参阅[模块级文档](self)。
#[stable(feature = "prelude_2018", since = "1.55.0")]
pub mod rust_2018 {
    #[stable(feature = "prelude_2018", since = "1.55.0")]
    #[doc(no_inline)]
    pub use super::v1::*;
}

/// Rust 标准库预导入模块的 2021 版。
///
/// 更多信息请参阅[模块级文档](self)。
#[stable(feature = "prelude_2021", since = "1.55.0")]
pub mod rust_2021 {
    #[stable(feature = "prelude_2021", since = "1.55.0")]
    #[doc(no_inline)]
    pub use super::v1::*;

    #[stable(feature = "prelude_2021", since = "1.55.0")]
    #[doc(no_inline)]
    pub use core::prelude::rust_2021::*;

    // There are two different panic macros, one in `core` and one in `std`. They are slightly
    // different. For `std` we explicitly want the one defined in `std`.
    #[stable(feature = "prelude_2021", since = "1.55.0")]
    pub use super::v1::panic;
}

/// Rust 标准库预导入模块的 2024 版。
///
/// 更多信息请参阅[模块级文档](self)。
#[stable(feature = "prelude_2024", since = "1.85.0")]
pub mod rust_2024 {
    #[stable(feature = "rust1", since = "1.0.0")]
    #[doc(no_inline)]
    pub use super::v1::*;

    #[stable(feature = "prelude_2024", since = "1.85.0")]
    #[doc(no_inline)]
    pub use core::prelude::rust_2024::*;

    // There are two different panic macros, one in `core` and one in `std`. They are slightly
    // different. For `std` we explicitly want the one defined in `std`.
    #[stable(feature = "prelude_2024", since = "1.85.0")]
    pub use super::v1::panic;
}

/// Rust 标准库预导入模块的 Future 版。
///
/// 更多信息请参阅[模块级文档](self)。
#[doc(hidden)]
#[unstable(feature = "prelude_future", issue = "none")]
pub mod rust_future {
    #[stable(feature = "rust1", since = "1.0.0")]
    #[doc(no_inline)]
    pub use super::v1::*;

    #[unstable(feature = "prelude_next", issue = "none")]
    #[doc(no_inline)]
    pub use core::prelude::rust_future::*;

    // There are two different panic macros, one in `core` and one in `std`. They are slightly
    // different. For `std` we explicitly want the one defined in `std`.
    #[unstable(feature = "prelude_next", issue = "none")]
    pub use super::v1::panic;
}
