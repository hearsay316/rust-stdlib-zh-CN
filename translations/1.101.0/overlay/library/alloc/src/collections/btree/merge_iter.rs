use core::cmp::Ordering;
use core::fmt::{self, Debug};
use core::iter::FusedIterator;

/// 这是合并迭代器的核心。迭代器用来一项项取数据；这里合并的是两路严格递增（下一项总比上一项大）的数据。
/// 比如，可以用它求并集（至少在一路中出现的项），或求对称差集（只在一路中出现的项）。
pub(super) struct MergeIterInner<I: Iterator> {
    a: I,
    b: I,
    peeked: Option<Peeked<I>>,
}

/// 基准测试（实际计时比较）表明，这比把两个迭代器都包进 Peekable（可先看下一项而不取出的工具）更快。
/// 可能是因为这里可以加上 FusedIterator 约束，要求迭代器结束后一直返回空。
#[derive(Clone, Debug)]
enum Peeked<I: Iterator> {
    A(I::Item),
    B(I::Item),
}

impl<I: Iterator> Clone for MergeIterInner<I>
where
    I: Clone,
    I::Item: Clone,
{
    fn clone(&self) -> Self {
        Self { a: self.a.clone(), b: self.b.clone(), peeked: self.peeked.clone() }
    }
}

impl<I: Iterator> Debug for MergeIterInner<I>
where
    I: Debug,
    I::Item: Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("MergeIterInner").field(&self.a).field(&self.b).field(&self.peeked).finish()
    }
}

impl<I: Iterator> MergeIterInner<I> {
    /// 创建一个新的迭代器核心，用来合并两路数据。
    pub(super) fn new(a: I, b: I) -> Self {
        MergeIterInner { a, b, peeked: None }
    }

    /// 从这两路正在合并的数据中往下取，
    /// 返回一对结果。如果两边的可空结果（可以有值，也可以为空）都有值，
    /// 那么两边的值相等，也就是这个值在两路中都出现了。如果只有一边
    /// 有值，那么另一路没有这个值（也可能是
    /// 输入并没有严格递增）。如果两边
    /// 都没有值，迭代就结束了。以后再调用，
    /// 返回的这一对结果也都为空。
    pub(super) fn nexts<Cmp: Fn(&I::Item, &I::Item) -> Ordering>(
        &mut self,
        cmp: Cmp,
    ) -> (Option<I::Item>, Option<I::Item>)
    where
        I: FusedIterator,
    {
        let mut a_next;
        let mut b_next;
        match self.peeked.take() {
            Some(Peeked::A(next)) => {
                a_next = Some(next);
                b_next = self.b.next();
            }
            Some(Peeked::B(next)) => {
                b_next = Some(next);
                a_next = self.a.next();
            }
            None => {
                a_next = self.a.next();
                b_next = self.b.next();
            }
        }
        if let (Some(a1), Some(b1)) = (&a_next, &b_next) {
            match cmp(a1, b1) {
                Ordering::Less => self.peeked = b_next.take().map(Peeked::B),
                Ordering::Greater => self.peeked = a_next.take().map(Peeked::A),
                Ordering::Equal => (),
            }
        }
        (a_next, b_next)
    }

    /// 返回两个上限，供合并后的迭代器计算 `size_hint`（对剩余项数范围的估计）。
    pub(super) fn lens(&self) -> (usize, usize)
    where
        I: ExactSizeIterator,
    {
        match self.peeked {
            Some(Peeked::A(_)) => (1 + self.a.len(), self.b.len()),
            Some(Peeked::B(_)) => (self.a.len(), 1 + self.b.len()),
            _ => (self.a.len(), self.b.len()),
        }
    }
}
