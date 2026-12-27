use core::borrow::Borrow;
use core::cmp::Ordering;
use core::ops::{Bound, RangeBounds};

use SearchBound::*;
use SearchResult::*;

use super::node::ForceResult::*;
use super::node::{Handle, NodeRef, marker};

pub(super) enum SearchBound<T> {
    /// 用来查找的包含式边界（等于边界值也算在内），和 `Bound::Included(T)` 一样。
    Included(T),
    /// 用来查找的排除式边界（等于边界值不算在内），和 `Bound::Excluded(T)` 一样。
    Excluded(T),
    /// 无条件包含的边界（所有键都满足这一边的条件），和 `Bound::Unbounded` 一样。
    AllIncluded,
    /// 无条件排除的边界（所有键都不满足这一边的条件）。
    AllExcluded,
}

impl<T> SearchBound<T> {
    pub(super) fn from_range(range_bound: Bound<T>) -> Self {
        match range_bound {
            Bound::Included(t) => Included(t),
            Bound::Excluded(t) => Excluded(t),
            Bound::Unbounded => AllIncluded,
        }
    }
}

/// 检查给出的范围是否合法，不管树有没有根节点。
#[track_caller]
pub(super) fn validate_range<Q: ?Sized + Ord, V>(
    range: &impl RangeBounds<Q>,
) -> (Bound<&Q>, Bound<&Q>) {
    let is_set = <V as super::set_val::IsSetVal>::is_set_val();

    // Search with the same bounds we validate. An adversarial implementation of
    // RangeBounds could return different bounds on subsequent calls (#81138).
    let (start, end) = (range.start_bound(), range.end_bound());
    match (start, end) {
        (Bound::Excluded(s), Bound::Excluded(e)) if s == e => {
            if is_set {
                panic!("range start and end are equal and excluded in BTreeSet")
            } else {
                panic!("range start and end are equal and excluded in BTreeMap")
            }
        }
        (Bound::Included(s) | Bound::Excluded(s), Bound::Included(e) | Bound::Excluded(e))
            if s > e =>
        {
            if is_set {
                panic!("range start is greater than range end in BTreeSet")
            } else {
                panic!("range start is greater than range end in BTreeMap")
            }
        }
        _ => {}
    }
    (start, end)
}

pub(super) enum SearchResult<BorrowType, K, V, FoundType, GoDownType> {
    Found(Handle<NodeRef<BorrowType, K, V, FoundType>, marker::KV>),
    GoDown(Handle<NodeRef<BorrowType, K, V, GoDownType>, marker::Edge>),
}

pub(super) enum IndexResult {
    KV(usize),
    Edge(usize),
}

impl<BorrowType: marker::BorrowType, K, V> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
    /// 从这个节点开始，在它下面的树或子树中递归查键（到下一层再做同样的查找）。
    /// 找到时返回 `Found`，带上对应键值对的句柄（用来定位的标记）。否则，
    /// 返回 `GoDown`，带上这个键应当放入的叶边的句柄。
    ///
    /// 只有树里的项目按键排序时，结果才有意义。
    /// `BTreeMap` 里的树就是按键排序的。
    pub(super) fn search_tree<Q: ?Sized>(
        mut self,
        key: &Q,
    ) -> SearchResult<BorrowType, K, V, marker::LeafOrInternal, marker::Leaf>
    where
        Q: Ord,
        K: Borrow<Q>,
    {
        loop {
            self = match self.search_node(key) {
                Found(handle) => return Found(handle),
                GoDown(handle) => match handle.force() {
                    Leaf(leaf) => return GoDown(leaf),
                    Internal(internal) => internal.descend(),
                },
            }
        }
    }

    /// 向下找到最近的一个节点，使范围下界（起点这一侧的限制）对应的边
    /// 和范围上界（终点这一侧的限制）对应的边不同。也就是说，
    /// 要找最近的、至少有一个键落在范围内的节点。
    ///
    /// 找到时返回 `Ok`。里面有该节点，还有一对严格递增（后一项一定比前一项大）的
    /// 边索引（边的位置编号），用来圈出指定范围；返回值里也有对应的
    /// 一对边界。如果这个节点是内部节点（下面还有子节点），就用这对边界
    /// 去它的子节点中继续查找。
    ///
    /// 没找到就返回 `Err`，带上对应于整个范围的
    /// 那条叶边。
    ///
    /// 为了方便排查，如果给的边界不可能成立，就会发生 panic（遇到错误而停止当前操作）。
    ///
    /// 只有树里的项目按键排序时，结果才有意义。
    pub(super) fn search_tree_for_bifurcation<'r, Q: ?Sized, R>(
        mut self,
        range: &'r R,
    ) -> Result<
        (
            NodeRef<BorrowType, K, V, marker::LeafOrInternal>,
            usize,
            usize,
            SearchBound<&'r Q>,
            SearchBound<&'r Q>,
        ),
        Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>,
    >
    where
        Q: Ord,
        K: Borrow<Q>,
        R: RangeBounds<Q>,
    {
        let (start, end) = validate_range::<Q, V>(range);
        let mut lower_bound = SearchBound::from_range(start);
        let mut upper_bound = SearchBound::from_range(end);
        loop {
            let (lower_edge_idx, lower_child_bound) = self.find_lower_bound_index(lower_bound);
            let (upper_edge_idx, upper_child_bound) =
                // ignore-tidy-undocumented-unsafe
                unsafe { self.find_upper_bound_index(upper_bound, lower_edge_idx) };
            if lower_edge_idx < upper_edge_idx {
                return Ok((
                    self,
                    lower_edge_idx,
                    upper_edge_idx,
                    lower_child_bound,
                    upper_child_bound,
                ));
            }
            debug_assert_eq!(lower_edge_idx, upper_edge_idx);
            // ignore-tidy-undocumented-unsafe
            let common_edge = unsafe { Handle::new_edge(self, lower_edge_idx) };
            match common_edge.force() {
                Leaf(common_edge) => return Err(common_edge),
                Internal(common_edge) => {
                    self = common_edge.descend();
                    lower_bound = lower_child_bound;
                    upper_bound = upper_child_bound;
                }
            }
        }
    }

    /// 在节点中找到确定范围下界的边。
    /// 同时返回继续查找要用的下界；如果
    /// `self` 是内部节点，就用这个下界去对应的子节点中查找。
    ///
    /// 只有树里的项目按键排序时，结果才有意义。
    pub(super) fn find_lower_bound_edge<'r, Q>(
        self,
        bound: SearchBound<&'r Q>,
    ) -> (Handle<Self, marker::Edge>, SearchBound<&'r Q>)
    where
        Q: ?Sized + Ord,
        K: Borrow<Q>,
    {
        let (edge_idx, bound) = self.find_lower_bound_index(bound);
        // ignore-tidy-undocumented-unsafe
        let edge = unsafe { Handle::new_edge(self, edge_idx) };
        (edge, bound)
    }

    /// 做法与 `find_lower_bound_edge` 一样，不过查的是上界。
    pub(super) fn find_upper_bound_edge<'r, Q>(
        self,
        bound: SearchBound<&'r Q>,
    ) -> (Handle<Self, marker::Edge>, SearchBound<&'r Q>)
    where
        Q: ?Sized + Ord,
        K: Borrow<Q>,
    {
        // ignore-tidy-undocumented-unsafe
        let (edge_idx, bound) = unsafe { self.find_upper_bound_index(bound, 0) };
        // ignore-tidy-undocumented-unsafe
        let edge = unsafe { Handle::new_edge(self, edge_idx) };
        (edge, bound)
    }
}

impl<BorrowType, K, V, Type> NodeRef<BorrowType, K, V, Type> {
    /// 在当前节点里查找给定的键，不用递归（不调用自身到下一层继续找）。
    /// 找到就返回 `Found`，带上对应键值对（配在一起的键和值）的句柄（用来定位的标记）。否则，
    /// 返回 `GoDown`，带上这样一条边的句柄：
    /// 如果当前是内部节点（有子节点的节点），可能顺着这条边找到键；否则，这里就是能插入该键的位置。
    ///
    /// 只有树里的项目按键排序时，结果才有意义。
    /// `BTreeMap` 里的树就是按键排序的。
    pub(super) fn search_node<Q: ?Sized>(
        self,
        key: &Q,
    ) -> SearchResult<BorrowType, K, V, Type, Type>
    where
        Q: Ord,
        K: Borrow<Q>,
    {
        // ignore-tidy-undocumented-unsafe
        match unsafe { self.find_key_index(key, 0) } {
            // ignore-tidy-undocumented-unsafe
            IndexResult::KV(idx) => Found(unsafe { Handle::new_kv(self, idx) }),
            // ignore-tidy-undocumented-unsafe
            IndexResult::Edge(idx) => GoDown(unsafe { Handle::new_edge(self, idx) }),
        }
    }

    /// 如果找到了这个键（或与它等价的键），就返回它在节点中的键值对索引（位置编号）。
    /// 否则就返回这个键应放在的边索引。整个查找从给定的索引开始。
    ///
    /// 只有树里的项目按键排序时，结果才有意义。
    /// `BTreeMap` 里的树就是按键排序的。
    ///
    /// # <a id="safety"></a>安全要求
    /// `start_index` 必须是这个节点中有效的边索引。
    unsafe fn find_key_index<Q: ?Sized>(&self, key: &Q, start_index: usize) -> IndexResult
    where
        Q: Ord,
        K: Borrow<Q>,
    {
        let node = self.reborrow();
        let keys = node.keys();
        debug_assert!(start_index <= keys.len());
        // ignore-tidy-undocumented-unsafe
        for (offset, k) in unsafe { keys.get_unchecked(start_index..) }.iter().enumerate() {
            match key.cmp(k.borrow()) {
                Ordering::Greater => {}
                Ordering::Equal => return IndexResult::KV(start_index + offset),
                Ordering::Less => return IndexResult::Edge(start_index + offset),
            }
        }
        IndexResult::Edge(keys.len())
    }

    /// 找到节点中确定范围下界（起点这一侧的限制）的边，返回它的索引。
    /// 同时返回继续查找要用的下界；如果
    /// `self` 是内部节点，就用这个下界去对应的子节点中查找。
    ///
    /// 只有树里的项目按键排序时，结果才有意义。
    fn find_lower_bound_index<'r, Q>(
        &self,
        bound: SearchBound<&'r Q>,
    ) -> (usize, SearchBound<&'r Q>)
    where
        Q: ?Sized + Ord,
        K: Borrow<Q>,
    {
        match bound {
            // ignore-tidy-undocumented-unsafe
            Included(key) => match unsafe { self.find_key_index(key, 0) } {
                IndexResult::KV(idx) => (idx, AllExcluded),
                IndexResult::Edge(idx) => (idx, bound),
            },
            // ignore-tidy-undocumented-unsafe
            Excluded(key) => match unsafe { self.find_key_index(key, 0) } {
                IndexResult::KV(idx) => (idx + 1, AllIncluded),
                IndexResult::Edge(idx) => (idx, bound),
            },
            AllIncluded => (0, AllIncluded),
            AllExcluded => (self.len(), AllExcluded),
        }
    }

    /// 这个方法与 `find_lower_bound_index` 对应，不过查的是上界（终点这一侧的限制），
    /// 而且多了一个参数，用来跳过键数组（按位置排成一列的键）中的一段。
    ///
    /// # <a id="safety"></a>安全要求
    /// `start_index` 必须是这个节点中有效的边索引。
    unsafe fn find_upper_bound_index<'r, Q>(
        &self,
        bound: SearchBound<&'r Q>,
        start_index: usize,
    ) -> (usize, SearchBound<&'r Q>)
    where
        Q: ?Sized + Ord,
        K: Borrow<Q>,
    {
        match bound {
            // ignore-tidy-undocumented-unsafe
            Included(key) => match unsafe { self.find_key_index(key, start_index) } {
                IndexResult::KV(idx) => (idx + 1, AllExcluded),
                IndexResult::Edge(idx) => (idx, bound),
            },
            // ignore-tidy-undocumented-unsafe
            Excluded(key) => match unsafe { self.find_key_index(key, start_index) } {
                IndexResult::KV(idx) => (idx, AllIncluded),
                IndexResult::Edge(idx) => (idx, bound),
            },
            AllIncluded => (self.len(), AllIncluded),
            AllExcluded => (start_index, AllExcluded),
        }
    }
}
