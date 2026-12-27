/// 一个内部 trait，用来让 `Read::size_hint` 和
/// `Iterator::size_hint` 可以使用特化（specialization，针对特定类型用的专门实现）。
///
/// 所有类型都是通过一个通用的默认实现（blanket implementation，对所有类型都适用的实现）来实现它的，它返回的提示是
/// `(0, None)`。
///
/// 实现这个 trait 的人应该只提供 [`lower_bound`](SizeHint::lower_bound) 和
/// [`upper_bound`](SizeHint::upper_bound)。
/// [`size_hint`](SizeHint::size_hint) 则以 `final` 方法（不允许实现者自行改写的方法）的形式提供，用来
/// 保证正确性。
#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub trait SizeHint {
    /// 返回一个下界，表示这个类似容器的项至少包含多少个
    /// 元素。
    /// 例如，数组 `[u8; 12]` 的正确实现可以返回 `0` 到
    /// `12` 之间（包括两端）的任意值。
    ///
    /// 通过特化（specialization，针对特定类型用的专门实现），所有类型都实现了这个方法，默认返回的
    /// 值是 `0`。
    ///
    /// 各个实现*必须*保证返回的值小于或等于
    /// 真实的元素个数。
    fn lower_bound(&self) -> usize;

    /// 返回一个上界，表示这个类似容器的项最多包含多少个
    /// 元素；如果无法确定，就返回 `None`。
    ///
    /// 通过特化，所有类型都实现了这个方法，默认返回的
    /// 值是 `None`。
    ///
    /// 各个实现*必须*保证返回的值大于或等于
    /// 真实的元素个数。
    fn upper_bound(&self) -> Option<usize>;

    /// 返回一个估计值，表示这个类似容器的类型包含多少个
    /// 元素。
    ///
    /// 这是一个 `final` 方法，它保证返回
    /// `(self.lower_bound(), self.upper_bound())`。
    ///
    /// 没有特化时，实现这个 trait 的类型会返回 `(0, None)`。
    final fn size_hint(&self) -> (usize, Option<usize>) {
        (self.lower_bound(), self.upper_bound())
    }
}

#[doc(hidden)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
impl<T: ?Sized> SizeHint for T {
    #[inline]
    default fn lower_bound(&self) -> usize {
        0
    }

    #[inline]
    default fn upper_bound(&self) -> Option<usize> {
        None
    }
}
