/// 给 `BTreeSet` 内部的值用的零大小类型（ZST，即不占内存的类型）。
/// 用它代替 `()`，是为了区分下面两种情况：
/// * `BTreeMap<T, ()>`（可能是用户自己定义的映射表）
/// * `BTreeMap<T, SetValZST>`（集合在内部的表示方式）
#[derive(Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Clone, Default)]
pub(super) struct SetValZST;

/// 一个 trait（约定），用来区分 `BTreeMap` 的值和 `BTreeSet` 的值。
/// 只有类型 `SetValZST` 会返回 `true`，其他所有类型都返回 `false`（这靠的是一个对所有类型都生效的通用实现）。
/// `TypeId` 要求 `'static` 生命周期（类型必须能一直存活到程序结束），而使用这个 trait 就不受这个限制。
///
/// [`TypeId`]: core::any::TypeId
pub(super) trait IsSetVal {
    fn is_set_val() -> bool;
}

// Blanket implementation
impl<V> IsSetVal for V {
    default fn is_set_val() -> bool {
        false
    }
}

// Specialization
impl IsSetVal for SetValZST {
    fn is_set_val() -> bool {
        true
    }
}
