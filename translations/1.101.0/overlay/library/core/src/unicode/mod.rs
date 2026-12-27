//! liballoc 和 libstd 使用的 Unicode 内部实现。不是公开的 API。
#![unstable(feature = "unicode_internals", issue = "none")]
#![doc(hidden)]

// for use in alloc, not re-exported in std.
#[rustfmt::skip]
pub use unicode_data::conversions;

#[rustfmt::skip]
pub(crate) use unicode_data::alphabetic::lookup as Alphabetic;
pub(crate) use unicode_data::case_ignorable::lookup as Case_Ignorable;
pub(crate) use unicode_data::cf::lookup as Cf;
pub(crate) use unicode_data::cn_planes_0_3::lookup as Cn_planes_0_3;
pub(crate) use unicode_data::default_ignorable_code_point::lookup as Default_Ignorable_Code_Point;
pub(crate) use unicode_data::grapheme_extend::lookup as Grapheme_Extend;
pub(crate) use unicode_data::lowercase::lookup as Lowercase;
pub(crate) use unicode_data::lt::lookup as Lt;
pub(crate) use unicode_data::n::lookup as N;
pub(crate) use unicode_data::uppercase::lookup as Uppercase;
pub(crate) use unicode_data::white_space::lookup as White_Space;
pub(crate) use unicode_data::xid_continue::lookup as XID_Continue;
pub(crate) use unicode_data::xid_start::lookup as XID_Start;

#[allow(unreachable_pub)]
pub mod unicode_data;

/// [Unicode](https://www.unicode.org/) 的版本，它是
/// `char` 和 `str` 方法里和 Unicode 有关的部分的基础。
///
/// Unicode 的新版本会定期发布，随后标准库里所有
/// 依赖 Unicode 的方法都会被更新。因此，
/// 一些 `char` 和 `str` 方法的行为和这个常量的值
/// 会随时间变化，但不会超出 Unicode [稳定性政策][stability policies]的范围。
/// 这*不*被认为是破坏性变更。
///
/// [stability policies]: https://www.unicode.org/policies/stability_policy.html
///
/// 版本编号方案在
/// Unicode 标准的[第 3.1 节（版本编号）][Section 3.1 (Version Numbering)]中有说明。
///
/// [Section 3.1 (Version Numbering)]: https://www.unicode.org/versions/latest/core-spec/chapter-3/#G49512
pub const UNICODE_VERSION: (u8, u8, u8) = unicode_data::UNICODE_VERSION;
