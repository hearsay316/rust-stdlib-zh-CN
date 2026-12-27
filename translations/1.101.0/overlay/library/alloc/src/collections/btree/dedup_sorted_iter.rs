use core::iter::Peekable;

/// 这是一个迭代器（逐个提供元素的工具），用于给已经排序的迭代器的键去重（删掉重复项）。
/// 遇到重复的键时，只会返回最后一组键值对。
///
/// [`BTreeMap::bulk_build_from_sorted_iter`][1] 会用到它。
///
/// [1]: crate::collections::BTreeMap::bulk_build_from_sorted_iter
pub(super) struct DedupSortedIter<K, V, I>
where
    I: Iterator<Item = (K, V)>,
{
    iter: Peekable<I>,
}

impl<K, V, I> DedupSortedIter<K, V, I>
where
    I: Iterator<Item = (K, V)>,
{
    pub(super) fn new(iter: I) -> Self {
        Self { iter: iter.peekable() }
    }
}

impl<K, V, I> Iterator for DedupSortedIter<K, V, I>
where
    K: Eq,
    I: Iterator<Item = (K, V)>,
{
    type Item = (K, V);

    fn next(&mut self) -> Option<(K, V)> {
        loop {
            let next = match self.iter.next() {
                Some(next) => next,
                None => return None,
            };

            let peeked = match self.iter.peek() {
                Some(peeked) => peeked,
                None => return Some(next),
            };

            if next.0 != peeked.0 {
                return Some(next);
            }
        }
    }
}
