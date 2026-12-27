//! # <a id="legacy-range-types"></a>旧式的范围类型
//!
//! 这个模块中的类型将被这些类型取代：
//! [`Range`]、[`RangeInclusive`]、[`RangeToInclusive`] 和 [`RangeFrom`]，它们在父
//! 模块 [`core::range`] 中。
//!
//! 这里的类型和 [`core::ops`] 中的那些是等价的。

#[doc(inline)]
#[stable(feature = "new_range_api_legacy", since = "1.98.0")]
pub use crate::ops::{Range, RangeFrom, RangeInclusive, RangeToInclusive};
