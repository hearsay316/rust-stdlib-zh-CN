use crate::iter::InPlaceIterable;
use crate::num::NonZero;
use crate::ops::{ChangeOutputType, ControlFlow, FromResidual, Residual, Try};

mod array_chunks;
mod by_ref_sized;
mod chain;
mod cloned;
mod copied;
mod cycle;
mod enumerate;
mod filter;
mod filter_map;
mod flatten;
mod fuse;
mod inspect;
mod intersperse;
mod map;
mod map_while;
mod map_windows;
mod peekable;
mod rev;
mod scan;
mod skip;
mod skip_while;
mod step_by;
mod take;
mod take_while;
mod zip;

#[unstable(feature = "iter_array_chunks", issue = "100450")]
pub use self::array_chunks::ArrayChunks;
#[unstable(feature = "std_internals", issue = "none")]
pub use self::by_ref_sized::ByRefSized;
#[stable(feature = "iter_chain", since = "1.91.0")]
pub use self::chain::chain;
#[stable(feature = "iter_cloned", since = "1.1.0")]
pub use self::cloned::Cloned;
#[stable(feature = "iter_copied", since = "1.36.0")]
pub use self::copied::Copied;
#[stable(feature = "iterator_flatten", since = "1.29.0")]
pub use self::flatten::Flatten;
#[unstable(feature = "iter_intersperse", issue = "79524")]
pub use self::intersperse::{Intersperse, IntersperseWith};
#[stable(feature = "iter_map_while", since = "1.57.0")]
pub use self::map_while::MapWhile;
#[unstable(feature = "iter_map_windows", issue = "87155")]
pub use self::map_windows::MapWindows;
#[stable(feature = "iterator_step_by", since = "1.28.0")]
pub use self::step_by::StepBy;
#[unstable(feature = "trusted_random_access", issue = "none")]
pub use self::zip::TrustedRandomAccess;
#[unstable(feature = "trusted_random_access", issue = "none")]
pub use self::zip::TrustedRandomAccessNoCoerce;
#[stable(feature = "iter_zip", since = "1.59.0")]
pub use self::zip::zip;
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::{
    chain::Chain, cycle::Cycle, enumerate::Enumerate, filter::Filter, filter_map::FilterMap,
    flatten::FlatMap, fuse::Fuse, inspect::Inspect, map::Map, peekable::Peekable, rev::Rev,
    scan::Scan, skip::Skip, skip_while::SkipWhile, take::Take, take_while::TakeWhile, zip::Zip,
};

/// 这个 trait（接口，规定了一组方法）让你能一层层穿过迭代器适配器流水线，访问它最开始的源头。流水线就是把若干适配器包在迭代器（逐个提供元素的工具）外面、一层层串起来得到的一串东西。前提是
/// 要满足以下条件：
/// * 迭代器的源头 `S` 自己实现了 `SourceIter<Source = S>`
/// * 对于流水线里的每一个适配器，都有这个 trait 的一种委托式实现（实现里只是把调用转交给它包着的下一层）；这些适配器位于
///   源头和流水线使用者之间。
///
/// 当源头是一个自己拥有元素的迭代器结构体（元素归它所有，而不是借用别处的；这种结构体通常叫做 `IntoIter`）时，那么
/// 这可以用来给 [`FromIterator`] 的实现做特化（针对特定类型选用专门的做法），或者在迭代器被用掉一部分后取回
/// 剩下的元素。
///
/// 注意，各实现并不一定要让你访问到一条流水线
/// 最里层的源头。一个带状态的中间适配器可能会急切地（提前，而不是等到需要时）算出流水线的一部分，
/// 并把它自己的内部存储当作源头提供出来。
///
/// 这个 trait 是 unsafe（不安全）的，因为实现它的人必须额外保证一些安全性质。
/// 详情见 [`as_inner`]。
///
/// 这个 trait 主要用在原地迭代（直接在原来的存储位置上遍历，而不是遍历一份副本）上。更多信息请参考 [`vec::in_place_collect`]
/// 模块的文档。
///
/// [`vec::in_place_collect`]: ../../../../alloc/vec/in_place_collect/index.html
///
/// # <a id="examples"></a>示例
///
/// 取回一个已经被用掉一部分的源头：
///
/// ```
/// # #![feature(inplace_iteration)]
/// # use std::iter::SourceIter;
///
/// let mut iter = vec![9, 9, 9].into_iter().map(|i| i * i);
/// let _ = iter.next();
/// let mut remainder = std::mem::replace(unsafe { iter.as_inner() }, Vec::new().into_iter());
/// println!("n = {} elements remaining", remainder.len());
/// ```
///
/// [`FromIterator`]: crate::iter::FromIterator
/// [`as_inner`]: SourceIter::as_inner
#[unstable(issue = "none", feature = "inplace_iteration")]
#[doc(hidden)]
#[rustc_specialization_trait]
pub unsafe trait SourceIter {
    /// 迭代器流水线中的源头阶段（整条流水线最开始的那一段）。
    type Source;

    /// 取出迭代器流水线的源头。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 在各自的存活期内，实现必须始终返回同一个可变引用，除非
    /// 调用方替换了它。
    ///
    /// 调用方只有在已经停止迭代，并且在取出源头之后
    /// 就丢弃整条迭代器流水线的情况下，才可以替换这个引用。
    ///
    /// 这意味着，迭代器适配器可以放心假定：在迭代过程中源头不会改变，
    /// 但在它们自己的 Drop（丢弃值时自动运行的清理代码）实现中不能这样假定。
    ///
    /// 实现了这个方法，就意味着适配器放弃了只有自己才能访问自己
    /// 源头的权利，只能依靠根据方法接收者类型（方法拿到的是只读引用还是可变引用之类）做出的保证。
    /// 访问不再受限，这也要求适配器必须遵守源头的
    /// 公开 API（对外提供的接口）的约定，即使它们能访问源头的内部数据也一样。
    ///
    /// 反过来，调用方必须想到：源头可能处于任何与它的
    /// 公开 API 不冲突的状态，因为夹在调用方和源头之间的适配器拥有同样的
    /// 访问权限。特别是，适配器取走的元素可能比严格需要的多。
    ///
    /// 这些要求的总体目标，是让流水线的使用者能够利用
    /// * 迭代停止后源头里剩下的所有东西
    /// * 消耗型迭代器（自己拥有元素、逐个取走元素的迭代器）往前走之后空出来的内存
    ///
    /// [`next()`]: Iterator::next()
    unsafe fn as_inner(&mut self) -> &mut Self::Source;
}

/// 一种迭代器适配器：只要下层的
/// 迭代器给出的值经 `Try::branch` 判断后是 `ControlFlow::Continue`，它就一直产生输出。
///
/// 如果遇到 `ControlFlow::Break`，迭代器就会停下，并把
/// 残余部分（residual）保存起来。
pub(crate) struct GenericShunt<'a, I, R> {
    iter: I,
    residual: &'a mut Option<R>,
}

/// 处理给定的迭代器，就像它给出的是每一项的 `Try::Output`
/// 类型一样。遇到的任何 `Try::Residual` 都会让内部迭代器停下，
/// 并被传回去，放进整体的结果里。
pub(crate) fn try_process<I, T, R, F, U>(iter: I, mut f: F) -> ChangeOutputType<I::Item, U>
where
    I: Iterator<Item: Try<Output = T, Residual = R>>,
    for<'a> F: FnMut(GenericShunt<'a, I, R>) -> U,
    R: Residual<U>,
{
    // FIXME(#11084): we might be able to get rid of GenericShunt in favor of
    // Iterator::scan, as performance should be comparable

    let mut residual = None;
    let shunt = GenericShunt { iter, residual: &mut residual };
    let value = f(shunt);
    match residual {
        Some(r) => FromResidual::from_residual(r),
        None => Try::from_output(value),
    }
}

impl<I, R> Iterator for GenericShunt<'_, I, R>
where
    I: Iterator<Item: Try<Residual = R>>,
{
    type Item = <I::Item as Try>::Output;

    fn next(&mut self) -> Option<Self::Item> {
        self.try_for_each(ControlFlow::Break).break_value()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.residual.is_some() {
            (0, Some(0))
        } else {
            let (_, upper) = self.iter.size_hint();
            (0, upper)
        }
    }

    fn try_fold<B, F, T>(&mut self, init: B, mut f: F) -> T
    where
        F: FnMut(B, Self::Item) -> T,
        T: Try<Output = B>,
    {
        self.iter
            .try_fold(init, |acc, x| match Try::branch(x) {
                ControlFlow::Continue(x) => ControlFlow::from_try(f(acc, x)),
                ControlFlow::Break(r) => {
                    *self.residual = Some(r);
                    ControlFlow::Break(try { acc })
                }
            })
            .into_try()
    }

    impl_fold_via_try_fold! { fold -> try_fold }
}

#[unstable(issue = "none", feature = "inplace_iteration")]
unsafe impl<I, R> SourceIter for GenericShunt<'_, I, R>
where
    I: SourceIter,
{
    type Source = I::Source;

    #[inline]
    unsafe fn as_inner(&mut self) -> &mut Self::Source {
        // SAFETY: unsafe function forwarding to unsafe function with the same requirements
        unsafe { SourceIter::as_inner(&mut self.iter) }
    }
}

// SAFETY: GenericShunt::next calls `I::try_for_each`, which has to advance `iter`
// in order to return `Some(_)`. Since `iter` has type `I: InPlaceIterable` it's
// guaranteed that at least one item will be moved out from the underlying source.
#[unstable(issue = "none", feature = "inplace_iteration")]
unsafe impl<I, R> InPlaceIterable for GenericShunt<'_, I, R>
where
    I: InPlaceIterable,
{
    const EXPAND_BY: Option<NonZero<usize>> = I::EXPAND_BY;
    const MERGE_BY: Option<NonZero<usize>> = I::MERGE_BY;
}
