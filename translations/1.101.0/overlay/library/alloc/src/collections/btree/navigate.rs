use core::borrow::Borrow;
use core::ops::RangeBounds;
use core::{hint, ptr};

use super::node::ForceResult::*;
use super::node::{Handle, NodeRef, marker};
use super::search::SearchBound;
use crate::alloc::AllocatorClone;
// `front` and `back` are always both `None` or both `Some`.
pub(super) struct LeafRange<BorrowType, K, V> {
    front: Option<Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>>,
    back: Option<Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>>,
}

impl<'a, K: 'a, V: 'a> Clone for LeafRange<marker::Immut<'a>, K, V> {
    fn clone(&self) -> Self {
        LeafRange { front: self.front.clone(), back: self.back.clone() }
    }
}

impl<B, K, V> Default for LeafRange<B, K, V> {
    fn default() -> Self {
        LeafRange { front: None, back: None }
    }
}

impl<BorrowType, K, V> LeafRange<BorrowType, K, V> {
    pub(super) fn none() -> Self {
        LeafRange { front: None, back: None }
    }

    fn is_empty(&self) -> bool {
        self.front == self.back
    }

    /// 临时取出一个表示同一范围的只读副本。
    pub(super) fn reborrow(&self) -> LeafRange<marker::Immut<'_>, K, V> {
        LeafRange {
            front: self.front.as_ref().map(|f| f.reborrow()),
            back: self.back.as_ref().map(|b| b.reborrow()),
        }
    }
}

impl<'a, K, V> LeafRange<marker::Immut<'a>, K, V> {
    #[inline]
    pub(super) fn next_checked(&mut self) -> Option<(&'a K, &'a V)> {
        self.perform_next_checked(|kv| kv.into_kv())
    }

    #[inline]
    pub(super) fn next_back_checked(&mut self) -> Option<(&'a K, &'a V)> {
        self.perform_next_back_checked(|kv| kv.into_kv())
    }
}

impl<'a, K, V> LeafRange<marker::ValMut<'a>, K, V> {
    #[inline]
    pub(super) fn next_checked(&mut self) -> Option<(&'a K, &'a mut V)> {
        // ignore-tidy-undocumented-unsafe
        self.perform_next_checked(|kv| unsafe { ptr::read(kv) }.into_kv_valmut())
    }

    #[inline]
    pub(super) fn next_back_checked(&mut self) -> Option<(&'a K, &'a mut V)> {
        // ignore-tidy-undocumented-unsafe
        self.perform_next_back_checked(|kv| unsafe { ptr::read(kv) }.into_kv_valmut())
    }
}

impl<BorrowType: marker::BorrowType, K, V> LeafRange<BorrowType, K, V> {
    /// 如果后面还有键值对（配在一起的键和值），就从中取出所需结果，再移到它后面的边（两项之间或两端的位置）。
    fn perform_next_checked<F, R>(&mut self, f: F) -> Option<R>
    where
        F: Fn(&Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>) -> R,
    {
        if self.is_empty() {
            None
        } else {
            // SAFETY: The range is nonempty, so there is an unvisited KV before the back cursor.
            Some(unsafe { self.front.as_mut().unwrap().perform_next_unchecked(f) })
        }
    }

    /// 如果前面还有键值对，就从中取出所需结果，再移到它前面的边。
    fn perform_next_back_checked<F, R>(&mut self, f: F) -> Option<R>
    where
        F: Fn(&Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>) -> R,
    {
        if self.is_empty() {
            None
        } else {
            // SAFETY: The range is nonempty, so there is an unvisited KV before the front cursor.
            Some(unsafe { self.back.as_mut().unwrap().perform_next_back_unchecked(f) })
        }
    }
}

enum LazyLeafHandle<BorrowType, K, V> {
    Root(NodeRef<BorrowType, K, V, marker::LeafOrInternal>), // not yet descended
    Edge(Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>),
}

impl<'a, K: 'a, V: 'a> Clone for LazyLeafHandle<marker::Immut<'a>, K, V> {
    fn clone(&self) -> Self {
        match self {
            LazyLeafHandle::Root(root) => LazyLeafHandle::Root(*root),
            LazyLeafHandle::Edge(edge) => LazyLeafHandle::Edge(*edge),
        }
    }
}

impl<BorrowType, K, V> LazyLeafHandle<BorrowType, K, V> {
    fn reborrow(&self) -> LazyLeafHandle<marker::Immut<'_>, K, V> {
        match self {
            LazyLeafHandle::Root(root) => LazyLeafHandle::Root(root.reborrow()),
            LazyLeafHandle::Edge(edge) => LazyLeafHandle::Edge(edge.reborrow()),
        }
    }
}

// `front` and `back` are always both `None` or both `Some`.
pub(super) struct LazyLeafRange<BorrowType, K, V> {
    front: Option<LazyLeafHandle<BorrowType, K, V>>,
    back: Option<LazyLeafHandle<BorrowType, K, V>>,
}

impl<B, K, V> Default for LazyLeafRange<B, K, V> {
    fn default() -> Self {
        LazyLeafRange { front: None, back: None }
    }
}

impl<'a, K: 'a, V: 'a> Clone for LazyLeafRange<marker::Immut<'a>, K, V> {
    fn clone(&self) -> Self {
        LazyLeafRange { front: self.front.clone(), back: self.back.clone() }
    }
}

impl<BorrowType, K, V> LazyLeafRange<BorrowType, K, V> {
    pub(super) fn none() -> Self {
        LazyLeafRange { front: None, back: None }
    }

    /// 临时取出一个表示同一范围的只读副本。
    pub(super) fn reborrow(&self) -> LazyLeafRange<marker::Immut<'_>, K, V> {
        LazyLeafRange {
            front: self.front.as_ref().map(|f| f.reborrow()),
            back: self.back.as_ref().map(|b| b.reborrow()),
        }
    }
}

impl<'a, K, V> LazyLeafRange<marker::Immut<'a>, K, V> {
    #[inline]
    pub(super) unsafe fn next_unchecked(&mut self) -> (&'a K, &'a V) {
        // SAFETY: Upheld by caller.
        unsafe { self.init_front().unwrap().next_unchecked() }
    }

    #[inline]
    pub(super) unsafe fn next_back_unchecked(&mut self) -> (&'a K, &'a V) {
        // SAFETY: Upheld by caller.
        unsafe { self.init_back().unwrap().next_back_unchecked() }
    }
}

impl<'a, K, V> LazyLeafRange<marker::ValMut<'a>, K, V> {
    #[inline]
    pub(super) unsafe fn next_unchecked(&mut self) -> (&'a K, &'a mut V) {
        // SAFETY: Upheld by caller.
        unsafe { self.init_front().unwrap().next_unchecked() }
    }

    #[inline]
    pub(super) unsafe fn next_back_unchecked(&mut self) -> (&'a K, &'a mut V) {
        // SAFETY: Upheld by caller.
        unsafe { self.init_back().unwrap().next_back_unchecked() }
    }
}

impl<K, V> LazyLeafRange<marker::Dying, K, V> {
    fn take_front(
        &mut self,
    ) -> Option<Handle<NodeRef<marker::Dying, K, V, marker::Leaf>, marker::Edge>> {
        match self.front.take()? {
            LazyLeafHandle::Root(root) => Some(root.first_leaf_edge()),
            LazyLeafHandle::Edge(edge) => Some(edge),
        }
    }

    #[inline]
    pub(super) unsafe fn deallocating_next_unchecked<A: AllocatorClone>(
        &mut self,
        alloc: A,
    ) -> Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV> {
        debug_assert!(self.front.is_some());
        let front = self.init_front().unwrap();
        // ignore-tidy-undocumented-unsafe
        unsafe { front.deallocating_next_unchecked(alloc) }
    }

    #[inline]
    pub(super) unsafe fn deallocating_next_back_unchecked<A: AllocatorClone>(
        &mut self,
        alloc: A,
    ) -> Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV> {
        debug_assert!(self.back.is_some());
        let back = self.init_back().unwrap();
        // ignore-tidy-undocumented-unsafe
        unsafe { back.deallocating_next_back_unchecked(alloc) }
    }

    #[inline]
    pub(super) fn deallocating_end<A: AllocatorClone>(&mut self, alloc: A) {
        if let Some(front) = self.take_front() {
            front.deallocating_end(alloc)
        }
    }
}

impl<BorrowType: marker::BorrowType, K, V> LazyLeafRange<BorrowType, K, V> {
    fn init_front(
        &mut self,
    ) -> Option<&mut Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>> {
        if let Some(LazyLeafHandle::Root(root)) = &self.front {
            // ignore-tidy-undocumented-unsafe
            self.front = Some(LazyLeafHandle::Edge(unsafe { ptr::read(root) }.first_leaf_edge()));
        }
        match &mut self.front {
            None => None,
            Some(LazyLeafHandle::Edge(edge)) => Some(edge),
            // SAFETY: the code above would have replaced it.
            Some(LazyLeafHandle::Root(_)) => unsafe { hint::unreachable_unchecked() },
        }
    }

    fn init_back(
        &mut self,
    ) -> Option<&mut Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>> {
        if let Some(LazyLeafHandle::Root(root)) = &self.back {
            // ignore-tidy-undocumented-unsafe
            self.back = Some(LazyLeafHandle::Edge(unsafe { ptr::read(root) }.last_leaf_edge()));
        }
        match &mut self.back {
            None => None,
            Some(LazyLeafHandle::Edge(edge)) => Some(edge),
            // SAFETY: the code above would have replaced it.
            Some(LazyLeafHandle::Root(_)) => unsafe { hint::unreachable_unchecked() },
        }
    }
}

impl<BorrowType: marker::BorrowType, K, V> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
    /// 找到两条不同的叶边（最底层节点中两项之间或两端的位置），它们围出树中指定的范围。
    ///
    /// 如果这两条不同的边存在，就按从小到大的顺序返回。也就是说，
    /// 可以在结果的 `front` 上调用 `next_unchecked` 向里走，
    /// 也可以在结果的 `back` 上调用 `next_back_unchecked` 向里走，或两边都走。
    /// 走若干步后，两端就能到达同一条边。
    ///
    /// 如果找不到这样的边，也就是树中没有键落在
    /// 指定范围内，返回的 `front` 和 `back` 都为空。
    ///
    /// # <a id="safety"></a>安全要求
    /// 除非 `BorrowType` 是 `Immut`，否则不要用这两个句柄（用来找到树中某个位置的标记）
    /// 两次访问同一个键值对（配在一起的键和值）。
    unsafe fn find_leaf_edges_spanning_range<Q: ?Sized, R>(
        self,
        range: R,
    ) -> LeafRange<BorrowType, K, V>
    where
        Q: Ord,
        K: Borrow<Q>,
        R: RangeBounds<Q>,
    {
        match self.search_tree_for_bifurcation(&range) {
            Err(_) => LeafRange::none(),
            Ok((
                node,
                lower_edge_idx,
                upper_edge_idx,
                mut lower_child_bound,
                mut upper_child_bound,
            )) => {
                // ignore-tidy-undocumented-unsafe
                let mut lower_edge = unsafe { Handle::new_edge(ptr::read(&node), lower_edge_idx) };
                // ignore-tidy-undocumented-unsafe
                let mut upper_edge = unsafe { Handle::new_edge(node, upper_edge_idx) };
                loop {
                    match (lower_edge.force(), upper_edge.force()) {
                        (Leaf(f), Leaf(b)) => return LeafRange { front: Some(f), back: Some(b) },
                        (Internal(f), Internal(b)) => {
                            (lower_edge, lower_child_bound) =
                                f.descend().find_lower_bound_edge(lower_child_bound);
                            (upper_edge, upper_child_bound) =
                                b.descend().find_upper_bound_edge(upper_child_bound);
                        }
                        _ => unreachable!("BTreeMap has different depths"),
                    }
                }
            }
        }
    }
}

fn full_range<BorrowType: marker::BorrowType, K, V>(
    root1: NodeRef<BorrowType, K, V, marker::LeafOrInternal>,
    root2: NodeRef<BorrowType, K, V, marker::LeafOrInternal>,
) -> LazyLeafRange<BorrowType, K, V> {
    LazyLeafRange {
        front: Some(LazyLeafHandle::Root(root1)),
        back: Some(LazyLeafHandle::Root(root2)),
    }
}

impl<'a, K: 'a, V: 'a> NodeRef<marker::Immut<'a>, K, V, marker::LeafOrInternal> {
    /// 找到树中的一对叶边（最底层节点中两项之间或两端的位置），用它们圈出指定范围。
    ///
    /// 只有树里的项目按键排序时，结果才有意义。
    /// `BTreeMap` 里的树就是按键排序的。
    pub(super) fn range_search<Q, R>(self, range: R) -> LeafRange<marker::Immut<'a>, K, V>
    where
        Q: ?Sized + Ord,
        K: Borrow<Q>,
        R: RangeBounds<Q>,
    {
        // SAFETY: our borrow type is immutable.
        unsafe { self.find_leaf_edges_spanning_range(range) }
    }

    /// 找到圈住整棵树的一对叶边。
    pub(super) fn full_range(self) -> LazyLeafRange<marker::Immut<'a>, K, V> {
        full_range(self, self)
    }
}

impl<'a, K: 'a, V: 'a> NodeRef<marker::ValMut<'a>, K, V, marker::LeafOrInternal> {
    /// 把一个独占引用（只允许这一处访问的引用）拆开，得到划定指定范围的一对叶边。
    /// 得到的是非独占引用（不止一个引用能指向同一棵树）。它们允许做某些修改，
    /// 所以必须小心使用。
    ///
    /// 只有树里的项目按键排序时，结果才有意义。
    /// `BTreeMap` 里的树就是按键排序的。
    ///
    /// # <a id="safety"></a>安全要求
    /// 不要用拆出来的两个句柄两次访问同一个键值对。
    pub(super) fn range_search<Q, R>(self, range: R) -> LeafRange<marker::ValMut<'a>, K, V>
    where
        Q: ?Sized + Ord,
        K: Borrow<Q>,
        R: RangeBounds<Q>,
    {
        // ignore-tidy-undocumented-unsafe
        unsafe { self.find_leaf_edges_spanning_range(range) }
    }

    /// 把一个独占引用拆开，得到圈住整棵树的一对叶边。
    /// 得到的是非独占引用，允许改值，但不能改键。
    /// 因此要小心使用。
    pub(super) fn full_range(self) -> LazyLeafRange<marker::ValMut<'a>, K, V> {
        // SAFETY: We duplicate the root NodeRef here -- we will never visit the
        // same KV twice, and never end up with overlapping value references.
        let self2 = unsafe { ptr::read(&self) };
        full_range(self, self2)
    }
}

impl<K, V> NodeRef<marker::Dying, K, V, marker::LeafOrInternal> {
    /// 把一个独占引用拆开，得到圈住整棵树的一对叶边。
    /// 得到的是非独占引用，允许做会大范围破坏树结构的修改，
    /// 所以使用时必须格外小心。
    pub(super) fn full_range(self) -> LazyLeafRange<marker::Dying, K, V> {
        // SAFETY: We duplicate the root NodeRef here -- we will never access
        // it in a way that overlaps references obtained from the root.
        let self2 = unsafe { ptr::read(&self) };
        full_range(self, self2)
    }
}

impl<BorrowType: marker::BorrowType, K, V>
    Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>
{
    /// 给定一个叶边句柄，返回带有相邻键值对句柄的 [`Result::Ok`]。
    /// 这个键值对在右边，可能在同一个叶节点，也可能在祖先节点（沿树向上能到达的节点）里。
    /// 如果这条叶边是树里的最后一条边，就返回带有根节点（整棵树最顶上的节点）的 [`Result::Err`]。
    pub(super) fn next_kv(
        self,
    ) -> Result<
        Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>,
        NodeRef<BorrowType, K, V, marker::LeafOrInternal>,
    > {
        let mut edge = self.forget_node_type();
        loop {
            edge = match edge.right_kv() {
                Ok(kv) => return Ok(kv),
                Err(last_edge) => match last_edge.into_node().ascend() {
                    Ok(parent_edge) => parent_edge.forget_node_type(),
                    Err(root) => return Err(root),
                },
            }
        }
    }

    /// 给定一个叶边句柄（用来找到最底层某条边的标记），返回带有相邻键值对句柄的 [`Result::Ok`]。
    /// 这个键值对在左边，可能在同一个叶节点，也可能在祖先节点（沿树向上能到达的节点）里。
    /// 如果这条叶边是树里的第一条边，就返回带有根节点（整棵树最顶上的节点）的 [`Result::Err`]。
    pub(super) fn next_back_kv(
        self,
    ) -> Result<
        Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>,
        NodeRef<BorrowType, K, V, marker::LeafOrInternal>,
    > {
        let mut edge = self.forget_node_type();
        loop {
            edge = match edge.left_kv() {
                Ok(kv) => return Ok(kv),
                Err(last_edge) => match last_edge.into_node().ascend() {
                    Ok(parent_edge) => parent_edge.forget_node_type(),
                    Err(root) => return Err(root),
                },
            }
        }
    }
}

impl<BorrowType: marker::BorrowType, K, V>
    Handle<NodeRef<BorrowType, K, V, marker::Internal>, marker::Edge>
{
    /// 给定一个内部边句柄（用来找到通往子节点的边的标记），返回带有相邻键值对句柄的 [`Result::Ok`]。
    /// 这个键值对在右边，可能在同一个内部节点（下面还有子节点的节点），也可能在祖先节点里。
    /// 如果这条内部边是树里的最后一条边，就返回带有根节点的 [`Result::Err`]。
    fn next_kv(
        self,
    ) -> Result<
        Handle<NodeRef<BorrowType, K, V, marker::Internal>, marker::KV>,
        NodeRef<BorrowType, K, V, marker::Internal>,
    > {
        let mut edge = self;
        loop {
            edge = match edge.right_kv() {
                Ok(internal_kv) => return Ok(internal_kv),
                Err(last_edge) => match last_edge.into_node().ascend() {
                    Ok(parent_edge) => parent_edge,
                    Err(root) => return Err(root),
                },
            }
        }
    }
}

impl<K, V> Handle<NodeRef<marker::Dying, K, V, marker::Leaf>, marker::Edge> {
    /// 给定正在释放的树中的一个叶边句柄，返回下一条叶边，
    /// 也就是右边那条，以及两条边之间的键值对（如果它们存在）。
    ///
    /// 如果给出的边是该叶节点的最后一条边，这个方法就会释放
    /// 该叶节点的内存。向上经过的祖先节点，只要走到了它们的最后一条边，也一并释放。
    /// 也就是说，如果后面再没有键值对，整棵树
    /// 的内存都已释放，没东西可以返回了。
    ///
    /// # <a id="safety"></a>安全要求
    /// - 给定的边不能是反向方法之前返回的边。
    ///   这个反向方法是 `deallocating_next_back`。
    /// - 返回的键值对句柄只能用来访问键和值，
    ///   而且只在下次调用 `deallocating_` 开头的方法前有效。
    unsafe fn deallocating_next<A: AllocatorClone>(
        self,
        alloc: A,
    ) -> Option<(Self, Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV>)>
    {
        let mut edge = self.forget_node_type();
        loop {
            edge = match edge.right_kv() {
                // ignore-tidy-undocumented-unsafe
                Ok(kv) => return Some((unsafe { ptr::read(&kv) }.next_leaf_edge(), kv)),
                Err(last_edge) => {
                    // ignore-tidy-undocumented-unsafe
                    match unsafe { last_edge.into_node().deallocate_and_ascend(alloc.clone()) } {
                        Some(parent_edge) => parent_edge.forget_node_type(),
                        None => return None,
                    }
                }
            }
        }
    }

    /// 给定正在释放的树中的一个叶边句柄，返回下一条叶边，
    /// 也就是左边那条，以及两条边之间的键值对（如果它们存在）。
    ///
    /// 如果给出的边是该叶节点的第一条边，这个方法就会释放
    /// 该叶节点的内存。向上经过的祖先节点，只要走到了它们的第一条边，也一并释放。
    /// 也就是说，如果前面再没有键值对，整棵树
    /// 的内存都已释放，没东西可以返回了。
    ///
    /// # <a id="safety"></a>安全要求
    /// - 给定的边不能是反向方法之前返回的边。
    ///   这个反向方法是 `deallocating_next`。
    /// - 返回的键值对句柄只能用来访问键和值，
    ///   而且只在下次调用 `deallocating_` 开头的方法前有效。
    unsafe fn deallocating_next_back<A: AllocatorClone>(
        self,
        alloc: A,
    ) -> Option<(Self, Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV>)>
    {
        let mut edge = self.forget_node_type();
        loop {
            edge = match edge.left_kv() {
                // ignore-tidy-undocumented-unsafe
                Ok(kv) => return Some((unsafe { ptr::read(&kv) }.next_back_leaf_edge(), kv)),
                Err(last_edge) => {
                    // ignore-tidy-undocumented-unsafe
                    match unsafe { last_edge.into_node().deallocate_and_ascend(alloc.clone()) } {
                        Some(parent_edge) => parent_edge.forget_node_type(),
                        None => return None,
                    }
                }
            }
        }
    }

    /// 从叶节点一路向上释放内存，直到根节点。
    /// 这是释放树中剩余内存的唯一办法。此时，
    /// `deallocating_next` 和 `deallocating_next_back` 已经从树的两边
    /// 一点点释放节点，最后碰到了同一条边。这个方法只打算在
    /// 所有键和值都已返回后调用，
    /// 所以不会再清理任何键或值。
    fn deallocating_end<A: AllocatorClone>(self, alloc: A) {
        let mut edge = self.forget_node_type();
        while let Some(parent_edge) =
            // ignore-tidy-undocumented-unsafe
            unsafe { edge.into_node().deallocate_and_ascend(alloc.clone()) }
        {
            edge = parent_edge.forget_node_type();
        }
    }
}

impl<'a, K, V> Handle<NodeRef<marker::Immut<'a>, K, V, marker::Leaf>, marker::Edge> {
    /// 把叶边句柄移到下一条叶边，然后返回引用（用来访问原数据，不用搬走它），
    /// 分别指向两条边之间的键和值。
    ///
    /// # <a id="safety"></a>安全要求
    /// 沿移动的方向必须还有一个键值对。
    unsafe fn next_unchecked(&mut self) -> (&'a K, &'a V) {
        // SAFETY: guaranteed by caller
        unsafe { self.perform_next_unchecked(|node| node.into_kv()) }
    }

    /// 把叶边句柄移到上一条叶边，然后返回引用，
    /// 分别指向两条边之间的键和值。
    ///
    /// # <a id="safety"></a>安全要求
    /// 沿移动的方向必须还有一个键值对。
    unsafe fn next_back_unchecked(&mut self) -> (&'a K, &'a V) {
        // SAFETY: guaranteed by caller
        unsafe { self.perform_next_back_unchecked(|node| node.into_kv()) }
    }
}

impl<'a, K, V> Handle<NodeRef<marker::ValMut<'a>, K, V, marker::Leaf>, marker::Edge> {
    /// 把叶边句柄移到下一条叶边，然后返回引用，
    /// 分别指向两条边之间的键和值。
    ///
    /// # <a id="safety"></a>安全要求
    /// - 沿移动的方向必须还有一个键值对。
    /// - 本次返回的键值对不能有可变引用的别名，也就是说，
    ///   不能有另一个仍有效的可变引用（可用来修改数据的引用）指向它。
    unsafe fn next_unchecked(&mut self) -> (&'a K, &'a mut V) {
        // SAFETY: guaranteed by caller
        unsafe { self.perform_next_unchecked(|kv| ptr::read(kv).into_kv_valmut()) }
    }

    /// 把叶边句柄移到上一条叶边，然后返回引用，
    /// 分别指向两条边之间的键和值。
    ///
    /// # <a id="safety"></a>安全要求
    /// - 沿移动的方向必须还有一个键值对。
    /// - 本次返回的键值对不能被另一个
    ///   仍有效的可变引用指向。
    unsafe fn next_back_unchecked(&mut self) -> (&'a K, &'a mut V) {
        // SAFETY: guaranteed by caller
        unsafe { self.perform_next_back_unchecked(|kv| ptr::read(kv).into_kv_valmut()) }
    }
}

impl<BorrowType: marker::BorrowType, K, V>
    Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>
{
    /// # <a id="safety"></a>安全要求
    /// - 沿移动的方向必须还有一个键值对。
    /// - 本次得到的键值对不能被另一个
    ///   仍有效的可变引用（可用来修改数据的引用）指向。
    unsafe fn perform_next_unchecked<F, R>(&mut self, f: F) -> R
    where
        F: Fn(&Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>) -> R,
    {
        let idx = self.idx();
        let len = self.reborrow().into_node().len();
        // The fast path when the next KV is still in the same node
        if idx < len {
            // SAFETY: `self` will be immediately replaced below
            let node = unsafe { ptr::read(self) }.into_node();
            // SAFETY: `idx + 1 <= node.len()`. The copy of `node` is only used
            // to form the next edge; `node` is consumed below to access the current KV.
            *self = unsafe { Handle::new_edge(ptr::read(&node), idx + 1) };
            // SAFETY: `idx < node.len()`.
            f(&unsafe { Handle::new_kv(node, idx) }.forget_node_type())
        } else {
            let kv = super::mem::replace(self, |leaf_edge| {
                let kv = leaf_edge.next_kv().ok().unwrap();
                // SAFETY: The copy of `kv` is only used to form the next edge
                (unsafe { ptr::read(&kv) }.next_leaf_edge(), kv)
            });
            f(&kv)
        }
    }

    /// # <a id="safety"></a>安全要求
    /// - 沿移动的方向必须还有一个键值对。
    /// - 本次得到的键值对不能被另一个
    ///   仍有效的可变引用指向。
    unsafe fn perform_next_back_unchecked<F, R>(&mut self, f: F) -> R
    where
        F: Fn(&Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>) -> R,
    {
        let idx = self.idx();
        // The fast path when the next KV is still in the same node
        if idx > 0 {
            // SAFETY: `self` will be replaced below
            let node = unsafe { ptr::read(self) }.into_node();
            // SAFETY: `0 <= idx - 1 < node.len()`. The copy of `node` is only used
            // to form the next edge; `node` is consumed below to access the current KV.
            *self = unsafe { Handle::new_edge(ptr::read(&node), idx - 1) };
            // SAFETY: `0 <= idx - 1 < node.len()`
            f(&unsafe { Handle::new_kv(node, idx - 1) }.forget_node_type())
        } else {
            let kv = super::mem::replace(self, |leaf_edge| {
                let kv = leaf_edge.next_back_kv().ok().unwrap();
                // SAFETY: The copy of `kv` is only used to form the next edge
                (unsafe { ptr::read(&kv) }.next_back_leaf_edge(), kv)
            });
            f(&kv)
        }
    }
}

impl<K, V> Handle<NodeRef<marker::Dying, K, V, marker::Leaf>, marker::Edge> {
    /// 把叶边句柄移到下一条叶边，返回两条边之间的键和值。
    /// 走过后不再用的节点会释放内存，但对应的边还留在
    /// 父节点（上一层连接到它的节点）中，成了悬空边（指向的节点已经释放）。
    ///
    /// # <a id="safety"></a>安全要求
    /// - 沿移动的方向必须还有一个键值对。
    /// - 这个键值对不能是反向方法先前返回的。
    ///   不论用哪个句柄副本调用 `deallocating_next_back_unchecked`，
    ///   只要这个副本来自正在遍历（按顺序走过树中各处）的句柄，都算在内。
    ///
    /// 更新后，只能安全地比较这个句柄、丢弃它，
    /// 或用它再次调用本方法或反向方法 `deallocating_next_back_unchecked`。
    unsafe fn deallocating_next_unchecked<A: AllocatorClone>(
        &mut self,
        alloc: A,
    ) -> Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV> {
        // ignore-tidy-undocumented-unsafe
        super::mem::replace(self, |leaf_edge| unsafe {
            leaf_edge.deallocating_next(alloc).unwrap()
        })
    }

    /// 把叶边句柄移到上一条叶边，返回两条边之间的键和值。
    /// 走过后不再用的节点会释放内存，但对应的边还留在
    /// 父节点中，成了悬空边（指向的节点已经释放）。
    ///
    /// # <a id="safety"></a>安全要求
    /// - 沿移动的方向必须还有一个键值对。
    /// - 这条叶边不能是反向方法先前返回的。
    ///   不论用哪个句柄副本调用 `deallocating_next_unchecked`，
    ///   只要这个副本来自正在遍历的句柄，都算在内。
    ///
    /// 更新后，只能安全地比较这个句柄、丢弃它，
    /// 或用它再次调用本方法或反向方法 `deallocating_next_unchecked`。
    unsafe fn deallocating_next_back_unchecked<A: AllocatorClone>(
        &mut self,
        alloc: A,
    ) -> Handle<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>, marker::KV> {
        // ignore-tidy-undocumented-unsafe
        super::mem::replace(self, |leaf_edge| unsafe {
            leaf_edge.deallocating_next_back(alloc).unwrap()
        })
    }
}

impl<BorrowType: marker::BorrowType, K, V> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
    /// 返回节点中或节点下面最靠左的叶边。
    /// 也就是向前走时最先要用的边（向后走时最后用）。
    #[inline]
    pub(super) fn first_leaf_edge(
        self,
    ) -> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge> {
        let mut node = self;
        loop {
            match node.force() {
                Leaf(leaf) => return leaf.first_edge(),
                Internal(internal) => node = internal.first_edge().descend(),
            }
        }
    }

    /// 返回节点中或节点下面最靠右的叶边。
    /// 也就是向前走时最后要用的边（向后走时最先用）。
    #[inline]
    pub(super) fn last_leaf_edge(
        self,
    ) -> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge> {
        let mut node = self;
        loop {
            match node.force() {
                Leaf(leaf) => return leaf.last_edge(),
                Internal(internal) => node = internal.last_edge().descend(),
            }
        }
    }
}

pub(super) enum Position<BorrowType, K, V> {
    Leaf(NodeRef<BorrowType, K, V, marker::Leaf>),
    Internal(NodeRef<BorrowType, K, V, marker::Internal>),
    InternalKV,
}

impl<'a, K: 'a, V: 'a> NodeRef<marker::Immut<'a>, K, V, marker::LeafOrInternal> {
    /// 按键从小到大的顺序访问叶节点和内部节点里的键值对。
    /// 此外，每个内部节点本身按深度优先的顺序访问（沿一个分支往深处走，再走其他分支）。
    /// 也就是说，先访问内部节点本身，再访问其中的键值对和它的子节点。
    pub(super) fn visit_nodes_in_order<F>(self, mut visit: F)
    where
        F: FnMut(Position<marker::Immut<'a>, K, V>),
    {
        match self.force() {
            Leaf(leaf) => visit(Position::Leaf(leaf)),
            Internal(internal) => {
                visit(Position::Internal(internal));
                let mut edge = internal.first_edge();
                loop {
                    edge = match edge.descend().force() {
                        Leaf(leaf) => {
                            visit(Position::Leaf(leaf));
                            match edge.next_kv() {
                                Ok(kv) => {
                                    visit(Position::InternalKV);
                                    kv.right_edge()
                                }
                                Err(_) => return,
                            }
                        }
                        Internal(internal) => {
                            visit(Position::Internal(internal));
                            internal.first_edge()
                        }
                    }
                }
            }
        }
    }

    /// 计算一棵树或子树（由某个节点及下面所有节点组成的树）中的元素个数。
    pub(super) fn calc_length(self) -> usize {
        let mut result = 0;
        self.visit_nodes_in_order(|pos| match pos {
            Position::Leaf(node) => result += node.len(),
            Position::Internal(node) => result += node.len(),
            Position::InternalKV => (),
        });
        result
    }
}

impl<BorrowType: marker::BorrowType, K, V>
    Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV>
{
    /// 返回向前走时离该键值对最近的叶边。
    pub(super) fn next_leaf_edge(
        self,
    ) -> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge> {
        match self.force() {
            Leaf(leaf_kv) => leaf_kv.right_edge(),
            Internal(internal_kv) => {
                let next_internal_edge = internal_kv.right_edge();
                next_internal_edge.descend().first_leaf_edge()
            }
        }
    }

    /// 返回向后走时离该键值对最近的叶边。
    pub(super) fn next_back_leaf_edge(
        self,
    ) -> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge> {
        match self.force() {
            Leaf(leaf_kv) => leaf_kv.left_edge(),
            Internal(internal_kv) => {
                let next_internal_edge = internal_kv.left_edge();
                next_internal_edge.descend().last_leaf_edge()
            }
        }
    }
}

impl<BorrowType: marker::BorrowType, K, V> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
    /// 找到第一个满足给定边界条件（规定范围到哪里的条件）的位置，
    /// 返回对应的叶边。
    pub(super) fn lower_bound<Q: ?Sized>(
        self,
        mut bound: SearchBound<&Q>,
    ) -> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>
    where
        Q: Ord,
        K: Borrow<Q>,
    {
        let mut node = self;
        loop {
            let (edge, new_bound) = node.find_lower_bound_edge(bound);
            match edge.force() {
                Leaf(edge) => return edge,
                Internal(edge) => {
                    node = edge.descend();
                    bound = new_bound;
                }
            }
        }
    }

    /// 找到最后一个满足给定边界条件的位置，
    /// 返回对应的叶边。
    pub(super) fn upper_bound<Q: ?Sized>(
        self,
        mut bound: SearchBound<&Q>,
    ) -> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge>
    where
        Q: Ord,
        K: Borrow<Q>,
    {
        let mut node = self;
        loop {
            let (edge, new_bound) = node.find_upper_bound_edge(bound);
            match edge.force() {
                Leaf(edge) => return edge,
                Internal(edge) => {
                    node = edge.descend();
                    bound = new_bound;
                }
            }
        }
    }
}

impl<K, V> NodeRef<marker::Dying, K, V, marker::LeafOrInternal> {
    /// # <a id="safety"></a>安全要求
    /// - `self` 必须是根节点（整棵树最顶上的节点）。
    /// - 之后不得再访问这棵树。
    pub(super) unsafe fn drop_tree<A: AllocatorClone>(self, alloc: A) {
        struct DropGuard<K, V, A: AllocatorClone> {
            node: Option<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>>,
            alloc: A,
        }

        impl<K, V, A: AllocatorClone> Drop for DropGuard<K, V, A> {
            fn drop(&mut self) {
                if let Some(cur) = self.node.take() {
                    let mut next =
                        // SAFETY: When unwinding reached this guard, all kvs in cur
                        // have already been dropped in `drop_kvs`, while the node itself has not
                        // yet been deallocated.
                        unsafe { deallocate_and_next_postorder_node(cur, self.alloc.clone()) };

                    while let Some(mut node) = next {
                        // SAFETY: Every node only calls the function once
                        unsafe { node.drop_kvs() };
                        next =
                            // SAFETY: `drop_kvs()` above only dropped kvs and the node is still accessible,
                            // and also each node is deallocated exactly once.
                            unsafe { deallocate_and_next_postorder_node(node, self.alloc.clone()) }
                    }
                }
            }
        }
        /// 释放 `node` 的内存，并返回后序遍历（先走完子节点，再处理父节点）中的下一个节点。
        ///
        /// # <a id="safety"></a>安全要求
        ///
        /// 节点必须已初始化（写入可用的数据），其中所有键值对都必须已经
        /// 析构（执行销毁时的清理）或移出；所有子节点的内存也必须已经释放。
        /// 此后不能再访问该节点。
        unsafe fn deallocate_and_next_postorder_node<K, V, A: AllocatorClone>(
            node: NodeRef<marker::Dying, K, V, marker::LeafOrInternal>,
            alloc: A,
        ) -> Option<NodeRef<marker::Dying, K, V, marker::LeafOrInternal>> {
            // SAFETY: guaranteed by the caller
            let parent = unsafe { node.deallocate_and_ascend(alloc) }?;

            Some(match parent.right_kv() {
                Ok(kv) => kv.right_edge().descend().first_leaf_edge().into_node().forget_type(),
                Err(last_edge) => last_edge.into_node().forget_type(),
            })
        }

        let node = self.first_leaf_edge().into_node().forget_type();
        let mut guard = DropGuard { node: Some(node), alloc };
        loop {
            // SAFETY: all kvs of each node are dropped once
            unsafe { guard.node.as_mut().unwrap().drop_kvs() };
            // SAFETY: Nodes are deallocated in postorder, and each node is deallocated exactly once.
            if let Some(next) = unsafe {
                deallocate_and_next_postorder_node(guard.node.take().unwrap(), guard.alloc.clone())
            } {
                guard.node = Some(next);
            } else {
                return;
            }
        }
    }
}
