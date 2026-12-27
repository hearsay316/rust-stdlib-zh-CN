//! 这个模块及其子模块包含了高效且健壮的排序实现的代码，
//! 以及和它相邻领域的 `select_nth_unstable` 的实现。

pub mod stable;
pub mod unstable;

pub(crate) mod select;
pub(crate) mod shared;
