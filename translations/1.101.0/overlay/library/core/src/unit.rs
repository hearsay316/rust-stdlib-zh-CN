use crate::intrinsics::reflection::type_id;

/// 把迭代器里的所有单元（unit）项合并成一个。
///
/// 当它和更高层的抽象结合使用时更有用，比如
/// 收集成一个 `Result<(), E>`，这时你只关心错误：
///
/// ```
/// use std::io::*;
/// let data = vec![1, 2, 3, 4, 5];
/// let res: Result<()> = data.iter()
///     .map(|x| writeln!(stdout(), "{x}"))
///     .collect();
/// assert!(res.is_ok());
/// ```
#[stable(feature = "unit_from_iter", since = "1.23.0")]
impl FromIterator<()> for () {
    fn from_iter<I: IntoIterator<Item = ()>>(iter: I) -> Self {
        iter.into_iter().for_each(|()| {})
    }
}

pub(crate) trait IsUnit {
    const IS_UNIT: bool;
}

impl<T: ?Sized> IsUnit for T {
    // `type_id` erases lifetimes, but that's OK here because "is it ()" never depends on lifetimes
    const IS_UNIT: bool = type_id::<Self>() == type_id::<()>();
}
