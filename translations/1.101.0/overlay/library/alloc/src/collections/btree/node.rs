// This is an attempt at an implementation following the ideal
//
// ```
// struct BTreeMap<K, V> {
//     height: usize,
//     root: Option<Box<Node<K, V, height>>>
// }
//
// struct Node<K, V, height: usize> {
//     keys: [K; 2 * B - 1],
//     vals: [V; 2 * B - 1],
//     edges: [if height > 0 { Box<Node<K, V, height - 1>> } else { () }; 2 * B],
//     parent: Option<(NonNull<Node<K, V, height + 1>>, u16)>,
//     len: u16,
// }
// ```
//
// Since Rust doesn't actually have dependent types and polymorphic recursion,
// we make do with lots of unsafety.

// A major goal of this module is to avoid complexity by treating the tree as a generic (if
// weirdly shaped) container and avoiding dealing with most of the B-Tree invariants. As such,
// this module doesn't care whether the entries are sorted, which nodes can be underfull, or
// even what underfull means. However, we do rely on a few invariants:
//
// - Trees must have uniform depth/height. This means that every path down to a leaf from a
//   given node has exactly the same length.
// - A node of length `n` has `n` keys, `n` values, and `n + 1` edges.
//   This implies that even an empty node has at least one edge.
//   For a leaf node, "having an edge" only means we can identify a position in the node,
//   since leaf edges are empty and need no data representation. In an internal node,
//   an edge both identifies a position and contains a pointer to a child node.

use core::marker::PhantomData;
use core::mem::{self, MaybeUninit};
use core::num::NonZero;
use core::ptr::{self, NonNull};
use core::slice::SliceIndex;

use crate::alloc::{Allocator, AllocatorClone, Layout};
use crate::boxed::Box;

const B: usize = 6;
pub(super) const CAPACITY: usize = 2 * B - 1;
pub(super) const MIN_LEN_AFTER_SPLIT: usize = B - 1;
const KV_IDX_CENTER: usize = B - 1;
const EDGE_IDX_LEFT_OF_CENTER: usize = B - 1;
const EDGE_IDX_RIGHT_OF_CENTER: usize = B;

/// 这是叶节点（没有子节点的节点）在内存中的表示方式。内部节点（有子节点的节点）也有一部分这样表示。
struct LeafNode<K, V> {
    /// 我们希望这个类型对 `K` 和 `V` 都是协变的（比如能把含有更长寿命引用的节点，当作只要求较短寿命引用的节点用）。
    parent: Option<NonNull<InternalNode<K, V>>>,

    /// 这是本节点在父节点的 `edges` 数组（按位置排成一列的数据）中的索引（位置编号）。
    /// `*node.parent.edges[node.parent_idx]` 应该和 `node` 是同一个节点。
    /// 只有 `parent` 不是空指针（不指向任何位置的指针）时，才保证这个字段已经初始化（写入了可用的值）。
    parent_idx: MaybeUninit<u16>,

    /// 这个节点存放的键的数量，也是值的数量。
    len: u16,

    /// 这些数组存放节点的实际数据。每个数组只有前 `len` 项
    /// 已经初始化，可以使用。
    keys: [MaybeUninit<K>; CAPACITY],
    vals: [MaybeUninit<V>; CAPACITY],
}

impl<K, V> LeafNode<K, V> {
    /// 在原地初始化一个新的 `LeafNode`（直接在预留的那块内存里写入初始数据）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须保证 `this` 指向一个 `LeafNode`。这个节点可以还没有初始化。
    unsafe fn init(this: *mut Self) {
        // As a general policy, we leave fields uninitialized if they can be, as this should
        // be both slightly faster and easier to track in Valgrind.
        // ignore-tidy-undocumented-unsafe
        unsafe {
            // parent_idx, keys, and vals are all MaybeUninit
            (&raw mut (*this).parent).write(None);
            (&raw mut (*this).len).write(0);
        }
    }

    /// 新建一个装在堆上分配的盒子里的 `LeafNode`。堆是按需要申请和释放的内存区域。
    fn new<A: AllocatorClone>(alloc: A) -> Box<Self, A> {
        let mut leaf = Box::new_uninit_in(alloc);

        // SAFETY: `leaf` points to a `LeafNode`.
        unsafe { LeafNode::init(leaf.as_mut_ptr()) };
        // SAFETY: `leaf` was just initialized.
        unsafe { leaf.assume_init() }
    }
}

/// 这是内部节点（有子节点的节点）在内存中的表示方式。和 `LeafNode` 一样，这些节点应该藏在
/// `BoxedNode` 后面，免得对还没初始化的键和值执行析构（销毁时的清理）。只要指针指向
/// `InternalNode`，就能直接把它转换成指向节点内 `LeafNode` 部分的指针。
/// 这样，同一段代码就能处理叶节点和内部节点，甚至不用检查
/// 指针指的是哪一种。能做到这一点，是因为用了 `repr(C)`（按 C 语言的规则摆放字段）。
#[repr(C)]
// gdb_providers.py uses this type name for introspection.
struct InternalNode<K, V> {
    data: LeafNode<K, V>,

    /// 这些指针指向本节点的子节点。通常认为其中有 `len + 1` 个
    /// 已经初始化并且有效；但快要释放完树时，如果借用类型（说明这棵树可以怎样被访问）是
    /// `Dying`，有些指针就会悬空（它们指向的内存已经释放）。
    edges: [MaybeUninit<BoxedNode<K, V>>; 2 * B],
}

impl<K, V> InternalNode<K, V> {
    /// 新建一个装在堆上分配的盒子里的 `InternalNode`。
    ///
    /// # <a id="safety"></a>安全要求
    /// 内部节点有一条不变量（正常情况下始终要成立的规则）：至少有一条边
    /// 已经初始化并且有效。这个函数不会
    /// 创建这样一条边。
    unsafe fn new<A: AllocatorClone>(alloc: A) -> Box<Self, A> {
        let mut node = Box::<Self, _>::new_uninit_in(alloc);

        // SAFETY: argument points to the `node.data` `LeafNode`.
        unsafe { LeafNode::init(&raw mut (*node.as_mut_ptr()).data) };
        // SAFETY: `node.data` was just initialized and `node.edges` is MaybeUninit.
        unsafe { node.assume_init() }
    }
}

/// 这是一个受管理的非空指针（一定不为空的指针），指向它所拥有的节点。
/// 它拥有的要么是 `LeafNode<K, V>`，要么是 `InternalNode<K, V>`。
///
/// 不过，`BoxedNode` 并不记录自己实际装的是两种节点中的哪一种。
/// 部分原因正是缺少这项信息，所以它
/// 并不是单独的类型，也没有析构函数（销毁时自动执行清理的函数）。
type BoxedNode<K, V> = NonNull<LeafNode<K, V>>;

// N.B. `NodeRef` is always covariant in `K` and `V`, even when the `BorrowType`
// is `Mut`. This is technically wrong, but cannot result in any unsafety due to
// internal use of `NodeRef` because we stay completely generic over `K` and `V`.
// However, whenever a public type wraps `NodeRef`, make sure that it has the
// correct variance.
///
/// 指向一个节点的引用（能访问节点，但不用把它搬走）。
///
/// 这个类型有几个参数，它们决定这个引用能做什么：
/// - `BorrowType`：标记类型（只用来说明类别的类型）。它说明借用的种类，并带有生命周期（借用可以用多久）。
///    - 如果是 `Immut<'a>`，`NodeRef` 的用法大致和 `&'a Node` 一样。
///    - 如果是 `ValMut<'a>`，`NodeRef` 的用法也大致和 `&'a Node` 一样，
///      但这只针对键和树结构。对值来说，它还允许
///      树中多个指向值的可变引用（可以用来修改值的引用）同时存在。
///    - 如果是 `Mut<'a>`，`NodeRef` 的用法大致和 `&'a mut Node` 一样，
///      但插入用的方法允许一个指向值的可变指针同时存在。
///    - 如果是 `Owned`，`NodeRef` 的用法大致和 `Box<Node>` 一样，
///      但没有析构函数（销毁时自动执行清理的函数），所以必须手动清理。
///    - 如果是 `Dying`，`NodeRef` 的用法还是大致和 `Box<Node>` 一样，
///      但有方法能一点点销毁这棵树。普通方法虽然
///      没有标为不安全的方法，但用错了仍可能引发未定义行为（UB，Rust 不再保证程序会怎么运行）。
///   任何 `NodeRef` 都能沿树找到其他节点。所以 `BorrowType`
///   实际上管的是整棵树，而不只是当前节点。
/// - `K` 和 `V`：分别是节点所存的键和值的类型。
/// - `Type`：可以是 `Leaf`、`Internal` 或 `LeafOrInternal`。具体来说，
///   如果是 `Leaf`，`NodeRef` 指向叶节点；如果是 `Internal`，
///   `NodeRef` 指向内部节点；如果是 `LeafOrInternal`，
///   `NodeRef` 就可能指向这两种节点中的任意一种。
///   这个参数在 `NodeRef` 外使用时，名字从 `Type` 换成 `NodeType`。
///
/// 我们用 `BorrowType` 和 `NodeType` 限定可以实现哪些方法。
/// 这样就能利用静态类型安全（在编译时用类型检查挡住不合法的操作）。
/// 不过，这样限制也有做不到的地方：
/// - 对每种类型参数，一个方法要么定义成泛型（适用于多种类型），
///   要么只为某一种具体类型定义。比如，下面这个方法就不能两头兼顾：
///   我们不能为所有 `BorrowType` 泛型定义 `into_kv`，也不能只定义一次就让它适用于所有
///   带生命周期的类型，因为我们想让它返回 `&'a` 引用。
///   所以，我们只为能做的事最少的类型 `Immut<'a>` 定义这个方法。
/// - 做不了隐式强制转换（让编译器自动把一种类型转成另一种），比如从 `Mut<'a>` 转成 `Immut<'a>`。
///   所以，碰到可做更多操作的类型时，必须显式调用 `reborrow`（从已有的借用中临时再借一次）。
///   这样才能借助得到的 `NodeRef` 使用 `into_kv` 这类方法。
///
/// `NodeRef` 中会返回引用的方法，分两种：
/// - 按值接收 `self`（传入它本身）。返回的引用用的是 `BorrowType` 携带的生命周期。
///   有时要先调用 `reborrow_mut` 才能用这种方法。
/// - 按引用接收 `self`（只借用它）。返回的引用会自动沿用这个引用的
///   生命周期，而不用 `BorrowType` 携带的生命周期。这样一来，
///   借用检查器（编译时检查借用是否合规的工具）就能保证 `NodeRef` 一直被借用，
///   直到返回的引用不再被使用。
///   为了支持插入，有些方法不完全按这条规则来，而是返回裸指针，
///   也就是不带生命周期标记的指针。
pub(super) struct NodeRef<BorrowType, K, V, Type> {
    /// 这是节点离叶节点所在层的层数，也就是高度。对同一个节点来说，
    /// 这个数是固定的。`Type` 无法完整表达这个数，
    /// 节点本身也不存这个数。只需要存下根节点的高度，
    /// 就能算出其余所有节点的高度。
    /// 如果 `Type` 是 `Leaf`，高度必须是零；如果 `Type` 是 `Internal`，高度必须不为零。
    height: usize,
    /// 这个指针指向叶节点或内部节点。`InternalNode` 的定义
    /// 保证了不管哪一种情况，指针都有效。
    node: NonNull<LeafNode<K, V>>,
    _marker: PhantomData<(BorrowType, Type)>,
}

/// 一棵自有树（归这里所有的树）的根节点。
///
/// 注意，这里没有析构函数（销毁时自动执行清理的函数），所以必须手动清理。
pub(super) type Root<K, V> = NodeRef<marker::Owned, K, V, marker::LeafOrInternal>;

impl<'a, K: 'a, V: 'a, Type> Copy for NodeRef<marker::Immut<'a>, K, V, Type> {}
impl<'a, K: 'a, V: 'a, Type> Clone for NodeRef<marker::Immut<'a>, K, V, Type> {
    fn clone(&self) -> Self {
        *self
    }
}

unsafe impl<BorrowType, K: Sync, V: Sync, Type> Sync for NodeRef<BorrowType, K, V, Type> {}

unsafe impl<K: Sync, V: Sync, Type> Send for NodeRef<marker::Immut<'_>, K, V, Type> {}
unsafe impl<K: Send, V: Send, Type> Send for NodeRef<marker::Mut<'_>, K, V, Type> {}
unsafe impl<K: Send, V: Send, Type> Send for NodeRef<marker::ValMut<'_>, K, V, Type> {}
unsafe impl<K: Send, V: Send, Type> Send for NodeRef<marker::Owned, K, V, Type> {}
unsafe impl<K: Send, V: Send, Type> Send for NodeRef<marker::Dying, K, V, Type> {}

impl<K, V> NodeRef<marker::Owned, K, V, marker::Leaf> {
    pub(super) fn new_leaf<A: AllocatorClone>(alloc: A) -> Self {
        Self::from_new_leaf(LeafNode::new(alloc))
    }

    fn from_new_leaf<A: AllocatorClone>(leaf: Box<LeafNode<K, V>, A>) -> Self {
        // The allocator must be dropped, not leaked.  See also `BTreeMap::alloc`.
        let (node, _alloc) = Box::into_non_null_with_allocator(leaf);
        NodeRef { height: 0, node, _marker: PhantomData }
    }
}

impl<K, V> NodeRef<marker::Owned, K, V, marker::Internal> {
    /// 新建一个内部节点的 `NodeRef`（height > 0）。
    fn new_internal<A: AllocatorClone>(child: Root<K, V>, alloc: A) -> Self {
        // ignore-tidy-undocumented-unsafe
        let mut new_node = unsafe { InternalNode::new(alloc) };
        new_node.edges[0].write(child.node);
        NodeRef::from_new_internal(new_node, NonZero::new(child.height + 1).unwrap())
    }

    /// 用已有的内部节点创建一个新的 `NodeRef`（height > 0）。
    fn from_new_internal<A: AllocatorClone>(
        internal: Box<InternalNode<K, V>, A>,
        height: NonZero<usize>,
    ) -> Self {
        // The allocator must be dropped, not leaked.  See also `BTreeMap::alloc`.
        let (node, _alloc) = Box::into_non_null_with_allocator(internal);
        let mut this = NodeRef { height: height.into(), node: node.cast(), _marker: PhantomData };
        this.borrow_mut().correct_all_childrens_parent_links();
        this
    }
}

impl<BorrowType, K, V> NodeRef<BorrowType, K, V, marker::Internal> {
    /// 解开被包装成 `NodeRef::parent` 的节点引用。
    fn from_internal(node: NonNull<InternalNode<K, V>>, height: usize) -> Self {
        debug_assert!(height > 0);
        NodeRef { height, node: node.cast(), _marker: PhantomData }
    }
}

impl<BorrowType, K, V> NodeRef<BorrowType, K, V, marker::Internal> {
    /// 提供访问内部节点数据的方式。
    ///
    /// 返回裸指针（不带生命周期标记的指针），这样做是为了不让指向同一节点的其他引用失效。
    fn as_internal_ptr(this: &Self) -> *mut InternalNode<K, V> {
        // SAFETY: the static node type is `Internal`.
        this.node.as_ptr() as *mut InternalNode<K, V>
    }
}

impl<'a, K, V> NodeRef<marker::Mut<'a>, K, V, marker::Internal> {
    /// 借用内部节点的数据，并独占访问它的权限。
    fn as_internal_mut(&mut self) -> &mut InternalNode<K, V> {
        let ptr = Self::as_internal_ptr(self);
        // ignore-tidy-undocumented-unsafe
        unsafe { &mut *ptr }
    }
}

impl<BorrowType, K, V, Type> NodeRef<BorrowType, K, V, Type> {
    /// 求节点的长度。这个长度就是键的个数，也等于值的个数。
    /// 边的数量是 `len() + 1`。
    /// 注意，这个函数本身是安全的，但调用它可能有个副作用：
    /// 让不安全代码创建的可变引用（可用来修改数据的引用）失效。
    pub(super) fn len(&self) -> usize {
        // SAFETY: We only access the `len` field here. If BorrowType is marker::ValMut,
        // there might be outstanding mutable references to values that we must not invalidate.
        unsafe { usize::from((*Self::as_leaf_ptr(self)).len) }
    }

    /// 返回这个节点和叶节点相差的层数。
    /// 高度为零，说明它本身就是叶节点。如果把树画成
    /// 根节点在上，这个数表示该节点离最底层有多高。
    /// 如果把树画成叶节点在上，这个数表示
    /// 这棵树从这个节点往上还延伸了几层。
    pub(super) fn height(&self) -> usize {
        self.height
    }

    /// 临时再取出一个指向同一节点的不可变引用（只能读取，不能修改）。
    pub(super) fn reborrow(&self) -> NodeRef<marker::Immut<'_>, K, V, Type> {
        NodeRef { height: self.height, node: self.node, _marker: PhantomData }
    }

    /// 提供访问节点中叶节点那部分数据的方式，不管整个节点是叶节点还是内部节点。
    ///
    /// 返回的是裸指针（不带生命周期标记的指针），这样做是为了不让指向同一节点的其他引用失效。
    fn as_leaf_ptr(this: &Self) -> *mut LeafNode<K, V> {
        // The node must be valid for at least the LeafNode portion.
        // This is not a reference in the NodeRef type because we don't know if
        // it should be unique or shared.
        this.node.as_ptr()
    }
}

impl<BorrowType: marker::BorrowType, K, V, Type> NodeRef<BorrowType, K, V, Type> {
    /// 找出当前节点的父节点（上一层连接到它的节点）。返回 `Ok(handle)` 表示
    /// 当前节点有父节点，且 `handle` 指向父节点中的一条边，
    /// 这条边连到当前节点。如果当前节点没有父节点，就返回 `Err(self)`，
    /// 把原来的 `NodeRef` 还回去。
    ///
    /// 方法名是按根节点在上方的画法来取的。
    ///
    /// `edge.descend().ascend().unwrap()` 和 `node.ascend().unwrap().descend()`
    /// 在成功时都应该回到原处，不会改变什么。
    pub(super) fn ascend(
        self,
    ) -> Result<Handle<NodeRef<BorrowType, K, V, marker::Internal>, marker::Edge>, Self> {
        const {
            assert!(BorrowType::TRAVERSAL_PERMIT);
        }

        // We need to use raw pointers to nodes because, if BorrowType is marker::ValMut,
        // there might be outstanding mutable references to values that we must not invalidate.
        let leaf_ptr: *const _ = Self::as_leaf_ptr(&self);
        // ignore-tidy-undocumented-unsafe
        unsafe { (*leaf_ptr).parent }
            .as_ref()
            .map(|parent| Handle {
                node: NodeRef::from_internal(*parent, self.height + 1),
                // ignore-tidy-undocumented-unsafe
                idx: unsafe { usize::from((*leaf_ptr).parent_idx.assume_init()) },
                _marker: PhantomData,
            })
            .ok_or(self)
    }

    pub(super) fn first_edge(self) -> Handle<Self, marker::Edge> {
        // ignore-tidy-undocumented-unsafe
        unsafe { Handle::new_edge(self, 0) }
    }

    pub(super) fn last_edge(self) -> Handle<Self, marker::Edge> {
        let len = self.len();
        // ignore-tidy-undocumented-unsafe
        unsafe { Handle::new_edge(self, len) }
    }

    /// 注意，`self` 不能为空。
    pub(super) fn first_kv(self) -> Handle<Self, marker::KV> {
        let len = self.len();
        assert!(len > 0);
        // ignore-tidy-undocumented-unsafe
        unsafe { Handle::new_kv(self, 0) }
    }

    /// 注意，`self` 不能为空。
    pub(super) fn last_kv(self) -> Handle<Self, marker::KV> {
        let len = self.len();
        assert!(len > 0);
        // ignore-tidy-undocumented-unsafe
        unsafe { Handle::new_kv(self, len - 1) }
    }
}

impl<BorrowType, K, V, Type> NodeRef<BorrowType, K, V, Type> {
    /// 本来可以把它作为 PartialEq（判断两个值是否相等的规则）的公开实现，但它只在这个模块里用到。
    fn eq(&self, other: &Self) -> bool {
        let Self { node, height, _marker } = self;
        if node.eq(&other.node) {
            debug_assert_eq!(*height, other.height);
            true
        } else {
            false
        }
    }
}

impl<'a, K: 'a, V: 'a, Type> NodeRef<marker::Immut<'a>, K, V, Type> {
    /// 借出一个视图（不用复制就能查看数据），用来读节点里存的键。
    pub(super) fn keys(&self) -> &[K] {
        let len = self.len();
        // Create a reference to only the keys, and not to the node as a whole. An `Immut` handle
        // can come from reborrowing a `ValMut` one, so it is possible for a `&mut V` into this
        // node's values to exist.
        //
        // For more information, see the comment in `Handle::into_kv`.
        let leaf = Self::as_leaf_ptr(self);

        // SAFETY: `leaf` points to an allocated `LeafNode`. `keys` is a field of it, so
        // its address is inside that allocation.
        let keys = unsafe { &raw const (*leaf).keys };
        let keys: *const [MaybeUninit<K>] = keys;

        // SAFETY: A node's `len` is at most `CAPACITY`, the length of `keys`.
        let keys = unsafe { keys.get_unchecked(..len) };

        // SAFETY:
        //
        // * `keys` points to the first `len` keys of a properly aligned node. The tree is
        //   borrowed for `'a`, so that node outlives `'a`.
        // * The first `len` keys of a node are initialized. (What about `Dying`? This is
        //   not true in general for `Dying` nodes, but we don't call this function for them.)
        // * No `&mut K` to any of them exists. `ValMut` handles only give out `&K`, and a
        //   `Mut` handle can't be used while this reborrow of it is alive.
        unsafe { (&*keys).assume_init_ref() }
    }
}

impl<K, V> NodeRef<marker::Dying, K, V, marker::LeafOrInternal> {
    /// 和 `ascend` 类似，它会取得父节点的引用，
    /// 但在这个过程中也会释放当前节点的内存。这样做不安全，因为
    /// 当前节点即使已经释放，仍然可以被访问。
    pub(super) unsafe fn deallocate_and_ascend<A: AllocatorClone>(
        self,
        alloc: A,
    ) -> Option<Handle<NodeRef<marker::Dying, K, V, marker::Internal>, marker::Edge>> {
        let height = self.height;
        let node = self.node;
        let ret = self.ascend().ok();
        // ignore-tidy-undocumented-unsafe
        unsafe {
            alloc.deallocate(
                node.cast(),
                if height > 0 {
                    Layout::new::<InternalNode<K, V>>()
                } else {
                    Layout::new::<LeafNode<K, V>>()
                },
            );
        }
        ret
    }
    /// 析构（执行销毁时的清理）节点里所有的键值对，但不释放节点本身的内存。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// - 节点里的键值对必须已经初始化（写入了可用的值），调用后不得再访问它们。
    /// - 这个函数运行时，不能通过其他路径访问节点里的任何键值对。
    pub(super) unsafe fn drop_kvs(&mut self) {
        struct DropGuard<'a, K, V> {
            node: &'a NodeRef<marker::Dying, K, V, marker::LeafOrInternal>,
            idx: usize,
        }
        impl<'a, K, V> Drop for DropGuard<'a, K, V> {
            fn drop(&mut self) {
                let len = self.node.len();
                for i in self.idx..len {
                    // SAFETY: i < len and the kv has been initialized and
                    // it won't use the i-th kv more than once.
                    unsafe {
                        let kv = Handle::new_kv(ptr::read(self.node), i);
                        kv.drop_key_val();
                    }
                }
            }
        }
        let len = self.len();
        for idx in 0..len {
            // If `kv.drop_key_val()` panics, the guard would drop
            // the rest and skip the panicked kv.
            let guard = DropGuard { node: self, idx: idx + 1 };
            // SAFETY: idx < len and the kv has been initialized and
            // it won't touch the idx-th more than once
            unsafe {
                let kv = Handle::new_kv(ptr::read(self), idx);
                kv.drop_key_val();
            }

            core::mem::forget(guard);
        }
    }
}

impl<'a, K, V, Type> NodeRef<marker::Mut<'a>, K, V, Type> {
    /// 临时再取出一个指向同一节点的可变引用（能用来修改数据的引用）。要小心：
    /// 这个方法非常危险，而且危险可能一时看不出来，
    /// 所以更要留神。
    ///
    /// 可变指针可以在整棵树里到处移动。因此，返回的指针
    /// 很容易让原指针变成悬空指针（指向已释放的内存）、越界（跑到允许的范围外），
    /// 或在栈式借用规则（用分层的访问权限判断借用是否合法）下变得无效。
    // FIXME(@gereeter) consider adding yet another type parameter to `NodeRef`
    // that restricts the use of navigation methods on reborrowed pointers,
    // preventing this unsafety.
    unsafe fn reborrow_mut(&mut self) -> NodeRef<marker::Mut<'_>, K, V, Type> {
        NodeRef { height: self.height, node: self.node, _marker: PhantomData }
    }

    /// 独占借用（只让这一处访问）叶节点或内部节点中的叶节点部分。
    fn as_leaf_mut(&mut self) -> &mut LeafNode<K, V> {
        let ptr = Self::as_leaf_ptr(self);
        // SAFETY: we have exclusive access to the entire node.
        unsafe { &mut *ptr }
    }

    /// 提供对叶节点或内部节点中的叶节点部分的独占访问。
    fn into_leaf_mut(mut self) -> &'a mut LeafNode<K, V> {
        let ptr = Self::as_leaf_ptr(&mut self);
        // SAFETY: we have exclusive access to the entire node.
        unsafe { &mut *ptr }
    }

    /// 返回此节点引用的休眠副本（先去掉生命周期标记，暂时不用），
    /// 以后可以重新唤醒它。
    pub(super) fn dormant(&self) -> NodeRef<marker::DormantMut, K, V, Type> {
        NodeRef { height: self.height, node: self.node, _marker: PhantomData }
    }
}

impl<K, V, Type> NodeRef<marker::DormantMut, K, V, Type> {
    /// 恢复最初保存的独占借用。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 重新借用（从已有的借用中临时再借一次）必须已经结束。也就是说，不能再使用 `new` 返回的引用，
    /// 也不能再使用从它得到的任何指针或引用。
    pub(super) unsafe fn awaken<'a>(self) -> NodeRef<marker::Mut<'a>, K, V, Type> {
        NodeRef { height: self.height, node: self.node, _marker: PhantomData }
    }
}

impl<K, V, Type> NodeRef<marker::Dying, K, V, Type> {
    /// 独占借用一个正在销毁的叶节点或内部节点中的叶节点部分。
    fn as_leaf_dying(&mut self) -> &mut LeafNode<K, V> {
        let ptr = Self::as_leaf_ptr(self);
        // SAFETY: we have exclusive access to the entire node.
        unsafe { &mut *ptr }
    }
}

impl<'a, K: 'a, V: 'a, Type> NodeRef<marker::Mut<'a>, K, V, Type> {
    /// 独占借用节点的键存储区中的某一项。
    ///
    /// # <a id="safety"></a>安全要求
    /// `index` 必须在 0..CAPACITY 范围内。
    unsafe fn key_area_mut<I, Output: ?Sized>(&mut self, index: I) -> &mut Output
    where
        I: SliceIndex<[MaybeUninit<K>], Output = Output>,
    {
        // SAFETY: the caller will not be able to call further methods on self
        // until the key slice reference is dropped, as we have unique access
        // for the lifetime of the borrow.
        unsafe { self.as_leaf_mut().keys.as_mut_slice().get_unchecked_mut(index) }
    }

    /// 独占借用节点的值存储区中的一项或一个切片（连续的一段）。
    ///
    /// # <a id="safety"></a>安全要求
    /// `index` 必须在 0..CAPACITY 范围内。
    unsafe fn val_area_mut<I, Output: ?Sized>(&mut self, index: I) -> &mut Output
    where
        I: SliceIndex<[MaybeUninit<V>], Output = Output>,
    {
        // SAFETY: the caller will not be able to call further methods on self
        // until the value slice reference is dropped, as we have unique access
        // for the lifetime of the borrow.
        unsafe { self.as_leaf_mut().vals.as_mut_slice().get_unchecked_mut(index) }
    }
}

impl<'a, K: 'a, V: 'a> NodeRef<marker::Mut<'a>, K, V, marker::Internal> {
    /// 独占借用节点的边存储区中的一项或一个切片。
    ///
    /// # <a id="safety"></a>安全要求
    /// `index` 必须在 0..CAPACITY + 1 范围内。
    unsafe fn edge_area_mut<I, Output: ?Sized>(&mut self, index: I) -> &mut Output
    where
        I: SliceIndex<[MaybeUninit<BoxedNode<K, V>>], Output = Output>,
    {
        // SAFETY: the caller will not be able to call further methods on self
        // until the edge slice reference is dropped, as we have unique access
        // for the lifetime of the borrow.
        unsafe { self.as_internal_mut().edges.as_mut_slice().get_unchecked_mut(index) }
    }
}

impl<'a, K, V, Type> NodeRef<marker::ValMut<'a>, K, V, Type> {
    /// # <a id="safety"></a>安全要求
    /// - 节点中已初始化（写入了可用的数据）的元素个数必须大于 `idx`。
    unsafe fn into_key_val_mut_at(mut self, idx: usize) -> (&'a K, &'a mut V) {
        // We only create a reference to the one element we are interested in,
        // to avoid aliasing with outstanding references to other elements,
        // in particular, those returned to the caller in earlier iterations.
        let leaf = Self::as_leaf_ptr(&mut self);
        // ignore-tidy-undocumented-unsafe
        let keys = unsafe { &raw const (*leaf).keys };
        // ignore-tidy-undocumented-unsafe
        let vals = unsafe { &raw mut (*leaf).vals };
        // We must coerce to unsized array pointers because of Rust issue #74679.
        let keys: *const [_] = keys;
        let vals: *mut [_] = vals;
        // ignore-tidy-undocumented-unsafe
        let key = unsafe { (&*keys.get_unchecked(idx)).assume_init_ref() };
        // ignore-tidy-undocumented-unsafe
        let val = unsafe { (&mut *vals.get_unchecked_mut(idx)).assume_init_mut() };
        (key, val)
    }
}

impl<'a, K: 'a, V: 'a, Type> NodeRef<marker::Mut<'a>, K, V, Type> {
    /// 独占借用记录节点长度的字段。
    pub(super) fn len_mut(&mut self) -> &mut u16 {
        &mut self.as_leaf_mut().len
    }
}

impl<'a, K, V> NodeRef<marker::Mut<'a>, K, V, marker::Internal> {
    /// # <a id="safety"></a>安全要求
    /// `range` 返回的每一项，都必须是这个节点中有效的边索引（位置编号）。
    unsafe fn correct_childrens_parent_links<R: Iterator<Item = usize>>(&mut self, range: R) {
        for i in range {
            debug_assert!(i <= self.len());
            // ignore-tidy-undocumented-unsafe
            unsafe { Handle::new_edge(self.reborrow_mut(), i) }.correct_parent_link();
        }
    }

    fn correct_all_childrens_parent_links(&mut self) {
        let len = self.len();
        // ignore-tidy-undocumented-unsafe
        unsafe { self.correct_childrens_parent_links(0..=len) };
    }
}

impl<'a, K: 'a, V: 'a> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
    /// 让节点连接到它在父节点中对应的那条边，
    /// 同时保持指向这个节点的其他引用有效。
    fn set_parent_link(&mut self, parent: NonNull<InternalNode<K, V>>, parent_idx: usize) {
        let leaf = Self::as_leaf_ptr(self);
        // ignore-tidy-undocumented-unsafe
        unsafe { (*leaf).parent = Some(parent) };
        // ignore-tidy-undocumented-unsafe
        unsafe { (*leaf).parent_idx.write(parent_idx as u16) };
    }
}

impl<K, V> NodeRef<marker::Owned, K, V, marker::LeafOrInternal> {
    /// 清除根节点到它在原父节点中那条边的连接。
    fn clear_parent_link(&mut self) {
        let mut root_node = self.borrow_mut();
        let leaf = root_node.as_leaf_mut();
        leaf.parent = None;
    }
}

impl<K, V> NodeRef<marker::Owned, K, V, marker::LeafOrInternal> {
    /// 返回一棵新的自有树（自己拥有其中的节点）。它有自己的根，根节点一开始是空的。
    pub(super) fn new<A: AllocatorClone>(alloc: A) -> Self {
        NodeRef::new_leaf(alloc).forget_type()
    }

    /// 新加一个内部节点（下面还有子节点的节点）。它只有一条边，连到原来的根节点。
    /// 把这个新节点设为根并返回它。树的高度会加 1，
    /// 这个操作与 `pop_internal_level` 正好相反。
    pub(super) fn push_internal_level<A: AllocatorClone>(
        &mut self,
        alloc: A,
    ) -> NodeRef<marker::Mut<'_>, K, V, marker::Internal> {
        super::mem::take_mut(self, |old_root| NodeRef::new_internal(old_root, alloc).forget_type());

        // `self.borrow_mut()`, except that we just forgot we're internal now:
        NodeRef { height: self.height, node: self.node, _marker: PhantomData }
    }

    /// 移除内部根节点，让它的第一个子节点成为新根。
    /// 这个方法只打算在根节点恰好有一个子节点时调用，
    /// 所以不会清理键、值或其他子节点。
    /// 树的高度会减 1，这个操作与 `push_internal_level` 正好相反。
    ///
    /// 这个操作不会让任何指向下述子树的句柄（定位用的标记）或引用失效：
    /// 子树是以 `self` 的第一个子节点为根的那一部分。
    ///
    /// 如果树没有内部层，也就是根节点本身是叶节点，就会发生 panic（遇到错误而停止当前操作）。
    pub(super) fn pop_internal_level<A: AllocatorClone>(&mut self, alloc: A) {
        assert!(self.height > 0);

        let top = self.node;

        // SAFETY: we asserted to be internal.
        let mut internal_self = unsafe { self.borrow_mut().cast_to_internal_unchecked() };
        let internal_node = internal_self.as_internal_mut();
        // SAFETY: the first edge is always initialized.
        self.node = unsafe { internal_node.edges[0].assume_init_read() };
        self.height -= 1;
        self.clear_parent_link();

        // ignore-tidy-undocumented-unsafe
        unsafe {
            alloc.deallocate(top.cast(), Layout::new::<InternalNode<K, V>>());
        }
    }
}

impl<K, V, Type> NodeRef<marker::Owned, K, V, Type> {
    /// 可变借用（借来读取或修改）自己拥有的根节点。和 `reborrow_mut` 不同，这样做是安全的：
    /// 返回的值不能用来销毁根节点，而且
    /// 不可能同时有其他引用指向这棵树。
    pub(super) fn borrow_mut(&mut self) -> NodeRef<marker::Mut<'_>, K, V, Type> {
        NodeRef { height: self.height, node: self.node, _marker: PhantomData }
    }

    /// 可变借用自己拥有的根节点，但只允许有限的修改。
    pub(super) fn borrow_valmut(&mut self) -> NodeRef<marker::ValMut<'_>, K, V, Type> {
        NodeRef { height: self.height, node: self.node, _marker: PhantomData }
    }

    /// 单向转换为一种引用（转换后不能改回去）。这种引用能用来遍历树（按顺序走过树中各处），
    /// 也能调用销毁数据的方法，但除此之外几乎不能做别的。
    pub(super) fn into_dying(self) -> NodeRef<marker::Dying, K, V, Type> {
        NodeRef { height: self.height, node: self.node, _marker: PhantomData }
    }
}

impl<'a, K: 'a, V: 'a> NodeRef<marker::Mut<'a>, K, V, marker::Leaf> {
    /// 在节点末尾加一个键值对（配在一起的键和值），然后返回
    /// 刚插入的值的句柄。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 返回的句柄的生命周期（可以使用多久）没有绑定到任何借用上。
    pub(super) unsafe fn push_with_handle<'b>(
        &mut self,
        key: K,
        val: V,
    ) -> Handle<NodeRef<marker::Mut<'b>, K, V, marker::Leaf>, marker::KV> {
        let len = self.len_mut();
        let idx = usize::from(*len);
        assert!(idx < CAPACITY);
        *len += 1;
        // ignore-tidy-undocumented-unsafe
        unsafe {
            self.key_area_mut(idx).write(key);
            self.val_area_mut(idx).write(val);
            Handle::new_kv(
                NodeRef { height: self.height, node: self.node, _marker: PhantomData },
                idx,
            )
        }
    }

    /// 在节点末尾加一个键值对，然后返回
    /// 刚插入的值的可变引用。
    pub(super) fn push(&mut self, key: K, val: V) -> *mut V {
        // SAFETY: The unbound handle is no longer accessible.
        unsafe { self.push_with_handle(key, val).into_val_mut() }
    }
}

impl<'a, K: 'a, V: 'a> NodeRef<marker::Mut<'a>, K, V, marker::Internal> {
    /// 准备一个键值对和一条放在它右边的边，
    /// 把它们加到节点末尾。
    pub(super) fn push(&mut self, key: K, val: V, edge: Root<K, V>) {
        assert!(edge.height == self.height - 1);

        let len = self.len_mut();
        let idx = usize::from(*len);
        assert!(idx < CAPACITY);
        *len += 1;
        // ignore-tidy-undocumented-unsafe
        unsafe {
            self.key_area_mut(idx).write(key);
            self.val_area_mut(idx).write(val);
            self.edge_area_mut(idx + 1).write(edge.node);
            Handle::new_edge(self.reborrow_mut(), idx + 1).correct_parent_link();
        }
    }
}

impl<BorrowType, K, V> NodeRef<BorrowType, K, V, marker::Leaf> {
    /// 去掉编译时用来确认该节点是 `Leaf` 的信息。
    pub(super) fn forget_type(self) -> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
        NodeRef { height: self.height, node: self.node, _marker: PhantomData }
    }
}

impl<BorrowType, K, V> NodeRef<BorrowType, K, V, marker::Internal> {
    /// 去掉编译时用来确认该节点是 `Internal` 的信息。
    pub(super) fn forget_type(self) -> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
        NodeRef { height: self.height, node: self.node, _marker: PhantomData }
    }
}

impl<BorrowType, K, V> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
    /// 检查这个节点是 `Internal` 还是 `Leaf`。
    pub(super) fn force(
        self,
    ) -> ForceResult<
        NodeRef<BorrowType, K, V, marker::Leaf>,
        NodeRef<BorrowType, K, V, marker::Internal>,
    > {
        if self.height == 0 {
            ForceResult::Leaf(NodeRef {
                height: self.height,
                node: self.node,
                _marker: PhantomData,
            })
        } else {
            ForceResult::Internal(NodeRef {
                height: self.height,
                node: self.node,
                _marker: PhantomData,
            })
        }
    }
}

impl<'a, K, V> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
    /// 用不安全的方式向编译器断言（直接告诉编译器，不让它检查）：这个节点是 `Leaf`。
    pub(super) unsafe fn cast_to_leaf_unchecked(
        self,
    ) -> NodeRef<marker::Mut<'a>, K, V, marker::Leaf> {
        debug_assert!(self.height == 0);
        NodeRef { height: self.height, node: self.node, _marker: PhantomData }
    }

    /// 用不安全的方式向编译器断言：这个节点是 `Internal`。
    unsafe fn cast_to_internal_unchecked(self) -> NodeRef<marker::Mut<'a>, K, V, marker::Internal> {
        debug_assert!(self.height > 0);
        NodeRef { height: self.height, node: self.node, _marker: PhantomData }
    }
}

/// 这是指向节点内某个键值对或某条边的引用。`Node` 参数
/// 必须是 `NodeRef`；`Type` 可以是 `KV`（表示指向键值对的句柄），
/// 也可以是 `Edge`（表示指向一条边的句柄）。句柄就是用来找到这些位置的标记。
///
/// 注意，连 `Leaf` 节点也可以有 `Edge` 句柄。这些句柄不指向子节点，
/// 而是指向键值对之间的空位；如果有子节点，指向子节点的指针
/// 就会放在这些位置。例如，长度为 2 的节点有 3 个可能放边的位置：一个
/// 在节点最左边，一个在两对键值之间，一个在节点最右边。
pub(super) struct Handle<Node, Type> {
    node: Node,
    idx: usize,
    _marker: PhantomData<Type>,
}

impl<Node: Copy, Type> Copy for Handle<Node, Type> {}
// We don't need the full generality of `#[derive(Clone)]`, as the only time `Node` will be
// `Clone`able is when it is an immutable reference and therefore `Copy`.
impl<Node: Copy, Type> Clone for Handle<Node, Type> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Node, Type> Handle<Node, Type> {
    /// 取出这个句柄指向的边或键值对所在的节点。
    pub(super) fn into_node(self) -> Node {
        self.node
    }

    /// 返回这个句柄在节点中的位置。
    pub(super) fn idx(&self) -> usize {
        self.idx
    }
}

impl<BorrowType, K, V, NodeType> Handle<NodeRef<BorrowType, K, V, NodeType>, marker::KV> {
    /// 为 `node` 中的一个键值对创建新句柄。
    /// 这项操作不安全，因为调用者必须保证 `idx < node.len()`。
    pub(super) unsafe fn new_kv(node: NodeRef<BorrowType, K, V, NodeType>, idx: usize) -> Self {
        debug_assert!(idx < node.len());

        Handle { node, idx, _marker: PhantomData }
    }

    pub(super) fn left_edge(self) -> Handle<NodeRef<BorrowType, K, V, NodeType>, marker::Edge> {
        // ignore-tidy-undocumented-unsafe
        unsafe { Handle::new_edge(self.node, self.idx) }
    }

    pub(super) fn right_edge(self) -> Handle<NodeRef<BorrowType, K, V, NodeType>, marker::Edge> {
        // ignore-tidy-undocumented-unsafe
        unsafe { Handle::new_edge(self.node, self.idx + 1) }
    }
}

impl<BorrowType, K, V, NodeType, HandleType> PartialEq
    for Handle<NodeRef<BorrowType, K, V, NodeType>, HandleType>
{
    fn eq(&self, other: &Self) -> bool {
        let Self { node, idx, _marker } = self;
        node.eq(&other.node) && *idx == other.idx
    }
}

impl<BorrowType, K, V, NodeType, HandleType>
    Handle<NodeRef<BorrowType, K, V, NodeType>, HandleType>
{
    /// 临时取出另一个指向相同位置的不可变句柄（不能用来修改数据）。
    pub(super) fn reborrow(
        &self,
    ) -> Handle<NodeRef<marker::Immut<'_>, K, V, NodeType>, HandleType> {
        // We can't use Handle::new_kv or Handle::new_edge because we don't know our type
        Handle { node: self.node.reborrow(), idx: self.idx, _marker: PhantomData }
    }
}

impl<'a, K, V, NodeType, HandleType> Handle<NodeRef<marker::Mut<'a>, K, V, NodeType>, HandleType> {
    /// 临时取出另一个指向相同位置的可变句柄。要小心：
    /// 这个方法非常危险，而且危险可能一时看不出来，
    /// 所以更要留神。
    ///
    /// 详细说明见 `NodeRef::reborrow_mut`。
    pub(super) unsafe fn reborrow_mut(
        &mut self,
    ) -> Handle<NodeRef<marker::Mut<'_>, K, V, NodeType>, HandleType> {
        // We can't use Handle::new_kv or Handle::new_edge because we don't know our type
        // ignore-tidy-undocumented-unsafe
        Handle { node: unsafe { self.node.reborrow_mut() }, idx: self.idx, _marker: PhantomData }
    }

    /// 返回这个句柄的休眠副本（暂时不用的副本），以后还能唤醒它。
    ///
    /// 更多说明见 `DormantMutRef`。
    pub(super) fn dormant(
        &self,
    ) -> Handle<NodeRef<marker::DormantMut, K, V, NodeType>, HandleType> {
        Handle { node: self.node.dormant(), idx: self.idx, _marker: PhantomData }
    }
}

impl<K, V, NodeType, HandleType> Handle<NodeRef<marker::DormantMut, K, V, NodeType>, HandleType> {
    /// 恢复最初保存的独占借用（只让这一处访问的借用）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 重新借用（从已有的借用中临时再借一次）必须已经结束。也就是说，不能再使用 `new` 返回的引用，
    /// 也不能再使用从它得到的任何指针或引用。
    pub(super) unsafe fn awaken<'a>(
        self,
    ) -> Handle<NodeRef<marker::Mut<'a>, K, V, NodeType>, HandleType> {
        // ignore-tidy-undocumented-unsafe
        Handle { node: unsafe { self.node.awaken() }, idx: self.idx, _marker: PhantomData }
    }
}

impl<BorrowType, K, V, NodeType> Handle<NodeRef<BorrowType, K, V, NodeType>, marker::Edge> {
    /// 为 `node` 中的一条边创建新句柄。
    /// 这项操作不安全，因为调用者必须保证 `idx <= node.len()`。
    pub(super) unsafe fn new_edge(node: NodeRef<BorrowType, K, V, NodeType>, idx: usize) -> Self {
        debug_assert!(idx <= node.len());

        Handle { node, idx, _marker: PhantomData }
    }

    pub(super) fn left_kv(
        self,
    ) -> Result<Handle<NodeRef<BorrowType, K, V, NodeType>, marker::KV>, Self> {
        if self.idx > 0 {
            // ignore-tidy-undocumented-unsafe
            Ok(unsafe { Handle::new_kv(self.node, self.idx - 1) })
        } else {
            Err(self)
        }
    }

    pub(super) fn right_kv(
        self,
    ) -> Result<Handle<NodeRef<BorrowType, K, V, NodeType>, marker::KV>, Self> {
        if self.idx < self.node.len() {
            // ignore-tidy-undocumented-unsafe
            Ok(unsafe { Handle::new_kv(self.node, self.idx) })
        } else {
            Err(self)
        }
    }
}

pub(super) enum LeftOrRight<T> {
    Left(T),
    Right(T),
}

/// 给出想在已满的节点中插入新项的边索引（边的位置编号），
/// 就能算出一个合适的拆分点（用来分开两边的键值对位置），也能确定新项应该插在哪。
/// 选在这里拆分，是为了把拆分点的键和值送到父节点。
/// 拆分点左边的键、值和边组成左子节点；
/// 右边的键、值和边组成右子节点。
fn splitpoint(edge_idx: usize) -> (usize, LeftOrRight<usize>) {
    debug_assert!(edge_idx <= CAPACITY);
    // Rust issue #74834 tries to explain these symmetric rules.
    match edge_idx {
        0..EDGE_IDX_LEFT_OF_CENTER => (KV_IDX_CENTER - 1, LeftOrRight::Left(edge_idx)),
        EDGE_IDX_LEFT_OF_CENTER => (KV_IDX_CENTER, LeftOrRight::Left(edge_idx)),
        EDGE_IDX_RIGHT_OF_CENTER => (KV_IDX_CENTER, LeftOrRight::Right(0)),
        _ => (KV_IDX_CENTER + 1, LeftOrRight::Right(edge_idx - (KV_IDX_CENTER + 1 + 1))),
    }
}

impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge> {
    /// 在这条边左右两侧的键值对（配在一起的键和值）之间，
    /// 插入一个新的键值对。这个方法假定节点里还有足够的空间，
    /// 能装下这对新数据。
    unsafe fn insert_fit(
        mut self,
        key: K,
        val: V,
    ) -> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::KV> {
        debug_assert!(self.node.len() < CAPACITY);
        let new_len = self.node.len() + 1;

        // ignore-tidy-undocumented-unsafe
        unsafe {
            slice_insert(self.node.key_area_mut(..new_len), self.idx, key);
            slice_insert(self.node.val_area_mut(..new_len), self.idx, val);
            *self.node.len_mut() = new_len as u16;

            Handle::new_kv(self.node, self.idx)
        }
    }
}

impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge> {
    /// 在这条边左右两侧的键值对之间
    /// 插入一个新的键值对。如果空间不够，就把节点拆开。
    ///
    /// 返回新插入项所在节点的休眠句柄（先保存下来，暂时不用的定位标记）。
    /// 等拆分完成了，就可以重新使用这个句柄。
    fn insert<A: AllocatorClone>(
        self,
        key: K,
        val: V,
        alloc: A,
    ) -> (
        Option<SplitResult<'a, K, V, marker::Leaf>>,
        Handle<NodeRef<marker::DormantMut, K, V, marker::Leaf>, marker::KV>,
    ) {
        if self.node.len() < CAPACITY {
            // SAFETY: There is enough space in the node for insertion.
            let handle = unsafe { self.insert_fit(key, val) };
            (None, handle.dormant())
        } else {
            let (middle_kv_idx, insertion) = splitpoint(self.idx);
            // ignore-tidy-undocumented-unsafe
            let middle = unsafe { Handle::new_kv(self.node, middle_kv_idx) };
            let mut result = middle.split(alloc);
            let insertion_edge = match insertion {
                // ignore-tidy-undocumented-unsafe
                LeftOrRight::Left(insert_idx) => unsafe {
                    Handle::new_edge(result.left.reborrow_mut(), insert_idx)
                },
                // ignore-tidy-undocumented-unsafe
                LeftOrRight::Right(insert_idx) => unsafe {
                    Handle::new_edge(result.right.borrow_mut(), insert_idx)
                },
            };
            // SAFETY: We just split the node, so there is enough space for
            // insertion.
            let handle = unsafe { insertion_edge.insert_fit(key, val).dormant() };
            (Some(result), handle)
        }
    }
}

impl<'a, K, V> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Internal>, marker::Edge> {
    /// 修正这条边所连的子节点中的父指针（指向父节点的指针）和索引（位置编号）。
    /// 边的排列顺序改过之后，可以用它来修正这些信息。
    fn correct_parent_link(self) {
        // Create backpointer without invalidating other references to the node.
        // ignore-tidy-undocumented-unsafe
        let ptr = unsafe { NonNull::new_unchecked(NodeRef::as_internal_ptr(&self.node)) };
        let idx = self.idx;
        let mut child = self.descend();
        child.set_parent_link(ptr, idx);
    }
}

impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Internal>, marker::Edge> {
    /// 插入一个新的键值对，再插入一条放在这对数据右边的边。
    /// 插入位置在当前这条边和它右侧的键值对之间。这个方法假定
    /// 节点还有足够的空间，能装下新的一对数据。
    fn insert_fit(&mut self, key: K, val: V, edge: Root<K, V>) {
        debug_assert!(self.node.len() < CAPACITY);
        debug_assert!(edge.height == self.node.height - 1);
        let new_len = self.node.len() + 1;

        // ignore-tidy-undocumented-unsafe
        unsafe {
            slice_insert(self.node.key_area_mut(..new_len), self.idx, key);
            slice_insert(self.node.val_area_mut(..new_len), self.idx, val);
            slice_insert(self.node.edge_area_mut(..new_len + 1), self.idx + 1, edge.node);
            *self.node.len_mut() = new_len as u16;

            self.node.correct_childrens_parent_links(self.idx + 1..new_len + 1);
        }
    }

    /// 插入一个新的键值对，再插入一条放在这对数据右边的边。
    /// 插入位置在当前这条边和它右侧的键值对之间。这个方法在
    /// 空间不足时会把节点拆开。
    fn insert<A: AllocatorClone>(
        mut self,
        key: K,
        val: V,
        edge: Root<K, V>,
        alloc: A,
    ) -> Option<SplitResult<'a, K, V, marker::Internal>> {
        assert!(edge.height == self.node.height - 1);

        if self.node.len() < CAPACITY {
            self.insert_fit(key, val, edge);
            None
        } else {
            let (middle_kv_idx, insertion) = splitpoint(self.idx);
            // ignore-tidy-undocumented-unsafe
            let middle = unsafe { Handle::new_kv(self.node, middle_kv_idx) };
            let mut result = middle.split(alloc);
            let mut insertion_edge = match insertion {
                // ignore-tidy-undocumented-unsafe
                LeftOrRight::Left(insert_idx) => unsafe {
                    Handle::new_edge(result.left.reborrow_mut(), insert_idx)
                },
                // ignore-tidy-undocumented-unsafe
                LeftOrRight::Right(insert_idx) => unsafe {
                    Handle::new_edge(result.right.borrow_mut(), insert_idx)
                },
            };
            insertion_edge.insert_fit(key, val, edge);
            Some(result)
        }
    }
}

impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge> {
    /// 在这条边左右两侧的键值对之间
    /// 插入一个新的键值对。如果空间不够，就拆开节点，并尝试
    /// 递归地（对上一级重复做同样的事）把拆出来的部分插入父节点，最多一直到根节点。
    ///
    /// 如果返回的是某个 `SplitResult`，它的 `left` 字段就是原来的根节点。
    /// 返回的指针指向刚插入的值。如果结果是 `SplitResult`，
    /// 这个值就在 `left` 或 `right` 那棵树里。
    pub(super) fn insert_recursing<A: AllocatorClone>(
        self,
        key: K,
        value: V,
        alloc: A,
        split_root: impl FnOnce(SplitResult<'a, K, V, marker::LeafOrInternal>),
    ) -> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::KV> {
        let (mut split, handle) = match self.insert(key, value, alloc.clone()) {
            // SAFETY: we have finished splitting and can now re-awaken the
            // handle to the inserted element.
            (None, handle) => return unsafe { handle.awaken() },
            (Some(split), handle) => (split.forget_node_type(), handle),
        };

        loop {
            split = match split.left.ascend() {
                Ok(parent) => {
                    match parent.insert(split.kv.0, split.kv.1, split.right, alloc.clone()) {
                        // SAFETY: we have finished splitting and can now re-awaken the
                        // handle to the inserted element.
                        None => return unsafe { handle.awaken() },
                        Some(split) => split.forget_node_type(),
                    }
                }
                Err(root) => {
                    split_root(SplitResult { left: root, ..split });
                    // SAFETY: we have finished splitting and can now re-awaken the
                    // handle to the inserted element.
                    return unsafe { handle.awaken() };
                }
            };
        }
    }
}

impl<BorrowType: marker::BorrowType, K, V>
    Handle<NodeRef<BorrowType, K, V, marker::Internal>, marker::Edge>
{
    /// 找出这条边连到的节点。
    ///
    /// 方法名是按根节点在上方的画法来取的。
    ///
    /// `edge.descend().ascend().unwrap()` 和 `node.ascend().unwrap().descend()`
    /// 在成功时都应该回到原处，不会改变什么。
    pub(super) fn descend(self) -> NodeRef<BorrowType, K, V, marker::LeafOrInternal> {
        const {
            assert!(BorrowType::TRAVERSAL_PERMIT);
        }

        // We need to use raw pointers to nodes because, if BorrowType is
        // marker::ValMut, there might be outstanding mutable references to
        // values that we must not invalidate. There's no worry accessing the
        // height field because that value is copied. Beware that, once the
        // node pointer is dereferenced, we access the edges array with a
        // reference (Rust issue #73987) and invalidate any other references
        // to or inside the array, should any be around.
        let parent_ptr = NodeRef::as_internal_ptr(&self.node);
        // ignore-tidy-undocumented-unsafe
        let node = unsafe { (*parent_ptr).edges.get_unchecked(self.idx).assume_init_read() };
        NodeRef { node, height: self.node.height - 1, _marker: PhantomData }
    }
}

impl<'a, K: 'a, V: 'a, NodeType> Handle<NodeRef<marker::Immut<'a>, K, V, NodeType>, marker::KV> {
    pub(super) fn into_kv(self) -> (&'a K, &'a V) {
        debug_assert!(self.idx < self.node.len());
        // Create references to only the key and value we're going to return, and not to the node as
        // a whole.
        //
        // A node that is borrowed as `Immut` can still have a `&mut V` pointing into it. One
        // way in which that can happen is something like:
        //
        // ```
        // let mut iter = map.iter_mut();
        // let (_, a) = iter.next().unwrap();
        // println!("{iter:?}");
        // *a += 1;
        // ```
        //
        // Here:
        //
        // * Suppose `a` is a `&mut V` to the first value in a leaf.
        // * To print the remaining elements, the `Debug` impl for `IterMut` reborrows the
        //   iterator's range as an `Immut` one, iterates over it, and calls this function on each
        //   element.
        // * By our supposition, those elements are in the same leaf as `a`.
        //
        // So if we created a `&LeafNode` here, it would be a shared reference to the whole node.
        // The node stores its values inline, so that reference would cover the memory that `a`
        // points to, while `a` is a mutable reference to that same memory. This is UB.
        let leaf = NodeRef::as_leaf_ptr(&self.node);

        // SAFETY: `leaf` points to an allocated `LeafNode`. `keys` and `vals` are fields of it, so
        // their addresses are inside that allocation.
        let (keys, vals) = unsafe { (&raw const (*leaf).keys, &raw const (*leaf).vals) };

        let k = keys.cast::<MaybeUninit<K>>();
        let v = vals.cast::<MaybeUninit<V>>();

        // SAFETY: A KV handle always has `idx < len`, and `len <= CAPACITY`, so these pointers are
        // in bounds.
        let (k, v) = unsafe { (k.add(self.idx), v.add(self.idx)) };

        // SAFETY:
        //
        // * `k` and `v` point to slots inside a properly aligned node. The tree is borrowed for
        //   `'a`, so that node outlives `'a`.
        // * (We assume that) the key and value at `idx` are initialized, so reading them is valid.
        // * No `&mut` reference to the key or value at `idx` exists.
        //   * For a tree that is borrowed immutably, there are no `&mut` references at all.
        //   * Other ways to get an `Immut` handle include reborrowing a `ValMut` range -- the
        //     `Debug` impls for iterators like `IterMut` (in `map.rs`) do this. Those impls only
        //     visit elements that the iterator hasn't returned yet, so any `&mut V` the caller
        //     can access necessarily points to a different (previously returned) element.
        unsafe { ((*k).assume_init_ref(), (*v).assume_init_ref()) }
    }
}

impl<'a, K: 'a, V: 'a, NodeType> Handle<NodeRef<marker::Mut<'a>, K, V, NodeType>, marker::KV> {
    pub(super) fn key_mut(&mut self) -> &mut K {
        // ignore-tidy-undocumented-unsafe
        unsafe { self.node.key_area_mut(self.idx).assume_init_mut() }
    }

    pub(super) fn into_val_mut(self) -> &'a mut V {
        debug_assert!(self.idx < self.node.len());
        let leaf = self.node.into_leaf_mut();
        // ignore-tidy-undocumented-unsafe
        unsafe { leaf.vals.get_unchecked_mut(self.idx).assume_init_mut() }
    }

    pub(super) fn into_kv_mut(self) -> (&'a mut K, &'a mut V) {
        debug_assert!(self.idx < self.node.len());
        let leaf = self.node.into_leaf_mut();
        // ignore-tidy-undocumented-unsafe
        let k = unsafe { leaf.keys.get_unchecked_mut(self.idx).assume_init_mut() };
        // ignore-tidy-undocumented-unsafe
        let v = unsafe { leaf.vals.get_unchecked_mut(self.idx).assume_init_mut() };
        (k, v)
    }
}

impl<'a, K, V, NodeType> Handle<NodeRef<marker::ValMut<'a>, K, V, NodeType>, marker::KV> {
    pub(super) fn into_kv_valmut(self) -> (&'a K, &'a mut V) {
        // ignore-tidy-undocumented-unsafe
        unsafe { self.node.into_key_val_mut_at(self.idx) }
    }
}

impl<'a, K: 'a, V: 'a, NodeType> Handle<NodeRef<marker::Mut<'a>, K, V, NodeType>, marker::KV> {
    pub(super) fn kv_mut(&mut self) -> (&mut K, &mut V) {
        debug_assert!(self.idx < self.node.len());
        // We cannot call separate key and value methods, because calling the second one
        // invalidates the reference returned by the first.
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let leaf = self.node.as_leaf_mut();
            let key = leaf.keys.get_unchecked_mut(self.idx).assume_init_mut();
            let val = leaf.vals.get_unchecked_mut(self.idx).assume_init_mut();
            (key, val)
        }
    }

    /// 替换键值对句柄所指向的键和值。
    pub(super) fn replace_kv(&mut self, k: K, v: V) -> (K, V) {
        let (key, val) = self.kv_mut();
        (mem::replace(key, k), mem::replace(val, v))
    }
}

impl<K, V, NodeType> Handle<NodeRef<marker::Dying, K, V, NodeType>, marker::KV> {
    /// 取出键值对句柄所指向的键和值。
    /// # <a id="safety"></a>安全要求
    /// 句柄（定位用的标记）所指的节点必须还没有释放内存。
    pub(super) unsafe fn into_key_val(mut self) -> (K, V) {
        debug_assert!(self.idx < self.node.len());
        let leaf = self.node.as_leaf_dying();
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let key = leaf.keys.get_unchecked_mut(self.idx).assume_init_read();
            let val = leaf.vals.get_unchecked_mut(self.idx).assume_init_read();
            (key, val)
        }
    }

    /// 析构（执行销毁时的清理）键值对句柄指向的键和值。
    /// # <a id="safety"></a>安全要求
    /// 句柄所指的节点必须还没有释放内存。
    #[inline]
    pub(super) unsafe fn drop_key_val(mut self) {
        // Run the destructor of the value even if the destructor of the key panics.
        struct Dropper<'a, T>(&'a mut MaybeUninit<T>);
        impl<T> Drop for Dropper<'_, T> {
            #[inline]
            fn drop(&mut self) {
                // ignore-tidy-undocumented-unsafe
                unsafe {
                    self.0.assume_init_drop();
                }
            }
        }

        debug_assert!(self.idx < self.node.len());
        let leaf = self.node.as_leaf_dying();
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let key = leaf.keys.get_unchecked_mut(self.idx);
            let val = leaf.vals.get_unchecked_mut(self.idx);
            let _guard = Dropper(val);
            key.assume_init_drop();
            // dropping the guard will drop the value
        }
    }
}

impl<'a, K: 'a, V: 'a, NodeType> Handle<NodeRef<marker::Mut<'a>, K, V, NodeType>, marker::KV> {
    /// 这个方法协助为某个具体的 `NodeType` 实现 `split`，
    /// 负责处理叶节点部分的数据。
    fn split_leaf_data(&mut self, new_node: &mut LeafNode<K, V>) -> (K, V) {
        debug_assert!(self.idx < self.node.len());
        let old_len = self.node.len();
        let new_len = old_len - self.idx - 1;
        new_node.len = new_len as u16;
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let k = self.node.key_area_mut(self.idx).assume_init_read();
            let v = self.node.val_area_mut(self.idx).assume_init_read();

            move_to_slice(
                self.node.key_area_mut(self.idx + 1..old_len),
                &mut new_node.keys[..new_len],
            );
            move_to_slice(
                self.node.val_area_mut(self.idx + 1..old_len),
                &mut new_node.vals[..new_len],
            );

            *self.node.len_mut() = self.idx as u16;
            (k, v)
        }
    }
}

impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::KV> {
    /// 把实际的节点拆成三部分：
    ///
    /// - 原来的节点截短，只留下这个句柄
    ///   左边的键值对。
    /// - 取出句柄指向的键和值。
    /// - 把这个句柄右边的所有键值对放到
    ///   刚申请内存的新节点里。
    pub(super) fn split<A: AllocatorClone>(
        mut self,
        alloc: A,
    ) -> SplitResult<'a, K, V, marker::Leaf> {
        let mut new_node = LeafNode::new(alloc);

        let kv = self.split_leaf_data(&mut new_node);

        let right = NodeRef::from_new_leaf(new_node);
        SplitResult { left: self.node, kv, right }
    }

    /// 移除并返回这个句柄指向的键值对，同时返回一条边：
    /// 这条边留在被移除的键值对原来的位置上。
    pub(super) fn remove(
        mut self,
    ) -> ((K, V), Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, marker::Edge>) {
        let old_len = self.node.len();
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let k = slice_remove(self.node.key_area_mut(..old_len), self.idx);
            let v = slice_remove(self.node.val_area_mut(..old_len), self.idx);
            *self.node.len_mut() = (old_len - 1) as u16;
            ((k, v), self.left_edge())
        }
    }
}

impl<'a, K: 'a, V: 'a> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Internal>, marker::KV> {
    /// 把实际的节点拆成三部分：
    ///
    /// - 原来的节点截短，只留下这个句柄
    ///   左边的边和键值对。
    /// - 取出句柄指向的键和值。
    /// - 把这个句柄右边的所有边和键值对都放到
    ///   刚申请内存的新节点里。
    pub(super) fn split<A: AllocatorClone>(
        mut self,
        alloc: A,
    ) -> SplitResult<'a, K, V, marker::Internal> {
        let old_len = self.node.len();
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let mut new_node = InternalNode::new(alloc);
            let kv = self.split_leaf_data(&mut new_node.data);
            let new_len = usize::from(new_node.data.len);
            move_to_slice(
                self.node.edge_area_mut(self.idx + 1..old_len + 1),
                &mut new_node.edges[..new_len + 1],
            );

            // SAFETY: self is `marker::Internal`, so `self.node.height` is positive
            let height = NonZero::new_unchecked(self.node.height);
            let right = NodeRef::from_new_internal(new_node, height);

            SplitResult { left: self.node, kv, right }
        }
    }
}

/// 它记录一次平衡操作（调整两侧节点中的项，使树继续符合要求）所需的信息，用来判断和执行这个操作。
/// 操作围绕内部节点中的一个键值对进行。
pub(super) struct BalancingContext<'a, K, V> {
    parent: Handle<NodeRef<marker::Mut<'a>, K, V, marker::Internal>, marker::KV>,
    left_child: NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>,
    right_child: NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>,
}

impl<'a, K, V> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Internal>, marker::KV> {
    pub(super) fn consider_for_balancing(self) -> BalancingContext<'a, K, V> {
        // ignore-tidy-undocumented-unsafe
        let self1 = unsafe { ptr::read(&self) };
        // ignore-tidy-undocumented-unsafe
        let self2 = unsafe { ptr::read(&self) };
        BalancingContext {
            parent: self,
            left_child: self1.left_edge().descend(),
            right_child: self2.right_edge().descend(),
        }
    }
}

impl<'a, K, V> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
    /// 为这个节点选一组平衡对象。这个节点作为其中一个子节点，
    /// 选的分隔项是父节点中紧贴它左边或右边的键值对。
    /// 没有父节点就返回 `Err`。
    /// 如果父节点是空的，就会发生 panic（遇到错误而停止当前操作）。
    ///
    /// 优先选左边。这样在给出的节点碰巧元素偏少时，更省力。
    /// 这里的“偏少”只指它的元素个数比左兄弟节点
    /// 也比右兄弟节点少（只比较实际存在的兄弟；兄弟节点有同一个父节点）。这时，
    /// 和左兄弟合并更快，因为只要搬动
    /// 当前节点的 N 项。向另一边合并则要先把这 N 项向右移，再把
    /// 超过 N 项放到它们前面。向左兄弟借元素通常也更快，
    /// 因为只要把当前节点的 N 项
    /// 向右挪，不必把右兄弟中至少 N 项
    /// 向左挪。
    pub(super) fn choose_parent_kv(self) -> Result<LeftOrRight<BalancingContext<'a, K, V>>, Self> {
        // ignore-tidy-undocumented-unsafe
        match unsafe { ptr::read(&self) }.ascend() {
            Ok(parent_edge) => match parent_edge.left_kv() {
                Ok(left_parent_kv) => Ok(LeftOrRight::Left(BalancingContext {
                    // ignore-tidy-undocumented-unsafe
                    parent: unsafe { ptr::read(&left_parent_kv) },
                    left_child: left_parent_kv.left_edge().descend(),
                    right_child: self,
                })),
                Err(parent_edge) => match parent_edge.right_kv() {
                    Ok(right_parent_kv) => Ok(LeftOrRight::Right(BalancingContext {
                        // ignore-tidy-undocumented-unsafe
                        parent: unsafe { ptr::read(&right_parent_kv) },
                        left_child: self,
                        right_child: right_parent_kv.right_edge().descend(),
                    })),
                    Err(_) => unreachable!("empty internal node"),
                },
            },
            Err(root) => Err(root),
        }
    }
}

impl<'a, K, V> BalancingContext<'a, K, V> {
    pub(super) fn left_child_len(&self) -> usize {
        self.left_child.len()
    }

    pub(super) fn right_child_len(&self) -> usize {
        self.right_child.len()
    }

    pub(super) fn into_left_child(self) -> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
        self.left_child
    }

    pub(super) fn into_right_child(self) -> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
        self.right_child
    }

    /// 判断能不能合并。也就是看一个节点里的空位够不够，
    /// 能否同时放下中间的键值对和相邻的两个子节点的内容。
    pub(super) fn can_merge(&self) -> bool {
        self.left_child.len() + 1 + self.right_child.len() <= CAPACITY
    }
}

impl<'a, K: 'a, V: 'a> BalancingContext<'a, K, V> {
    /// 执行合并，再由闭包（这里传入的一段可调用代码）决定返回什么。
    fn do_merge<
        F: FnOnce(
            NodeRef<marker::Mut<'a>, K, V, marker::Internal>,
            NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>,
        ) -> R,
        R,
        A: Allocator,
    >(
        self,
        result: F,
        alloc: A,
    ) -> R {
        let Handle { node: mut parent_node, idx: parent_idx, _marker } = self.parent;
        let old_parent_len = parent_node.len();
        let mut left_node = self.left_child;
        let old_left_len = left_node.len();
        let mut right_node = self.right_child;
        let right_len = right_node.len();
        let new_left_len = old_left_len + 1 + right_len;

        assert!(new_left_len <= CAPACITY);

        // ignore-tidy-undocumented-unsafe
        unsafe {
            *left_node.len_mut() = new_left_len as u16;

            let parent_key = slice_remove(parent_node.key_area_mut(..old_parent_len), parent_idx);
            left_node.key_area_mut(old_left_len).write(parent_key);
            move_to_slice(
                right_node.key_area_mut(..right_len),
                left_node.key_area_mut(old_left_len + 1..new_left_len),
            );

            let parent_val = slice_remove(parent_node.val_area_mut(..old_parent_len), parent_idx);
            left_node.val_area_mut(old_left_len).write(parent_val);
            move_to_slice(
                right_node.val_area_mut(..right_len),
                left_node.val_area_mut(old_left_len + 1..new_left_len),
            );

            slice_remove(parent_node.edge_area_mut(..old_parent_len + 1), parent_idx + 1);
            parent_node.correct_childrens_parent_links(parent_idx + 1..old_parent_len);
            *parent_node.len_mut() -= 1;

            if parent_node.height > 1 {
                // SAFETY: the height of the nodes being merged is one below the height
                // of the node of this edge, thus above zero, so they are internal.
                let mut left_node = left_node.reborrow_mut().cast_to_internal_unchecked();
                let mut right_node = right_node.cast_to_internal_unchecked();
                move_to_slice(
                    right_node.edge_area_mut(..right_len + 1),
                    left_node.edge_area_mut(old_left_len + 1..new_left_len + 1),
                );

                left_node.correct_childrens_parent_links(old_left_len + 1..new_left_len + 1);

                alloc.deallocate(right_node.node.cast(), Layout::new::<InternalNode<K, V>>());
            } else {
                alloc.deallocate(right_node.node.cast(), Layout::new::<LeafNode<K, V>>());
            }
        }
        result(parent_node, left_node)
    }

    /// 把父节点中的键值对和相邻的两个子节点合并到
    /// 左子节点里，返回合并后变小的父节点。
    ///
    /// 如果 `.can_merge()` 返回假，就会发生 panic（遇到错误而停止当前操作）。
    pub(super) fn merge_tracking_parent<A: AllocatorClone>(
        self,
        alloc: A,
    ) -> NodeRef<marker::Mut<'a>, K, V, marker::Internal> {
        self.do_merge(|parent, _child| parent, alloc)
    }

    /// 把父节点中的键值对和相邻的两个子节点合并到
    /// 左子节点里，然后返回这个子节点。
    ///
    /// 如果 `.can_merge()` 返回假，就会发生 panic。
    pub(super) fn merge_tracking_child<A: AllocatorClone>(
        self,
        alloc: A,
    ) -> NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal> {
        self.do_merge(|_parent, child| child, alloc)
    }

    /// 把父节点中的键值对和相邻的两个子节点合并到
    /// 左子节点里，然后返回左子节点中的一个边句柄（用来找到一条边的标记）。
    /// 它指向先前追踪的那条子节点的边合并后所在的位置。
    ///
    /// 如果 `.can_merge()` 返回假，就会发生 panic。
    pub(super) fn merge_tracking_child_edge<A: AllocatorClone>(
        self,
        track_edge_idx: LeftOrRight<usize>,
        alloc: A,
    ) -> Handle<NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>, marker::Edge> {
        let old_left_len = self.left_child.len();
        let right_len = self.right_child.len();
        assert!(match track_edge_idx {
            LeftOrRight::Left(idx) => idx <= old_left_len,
            LeftOrRight::Right(idx) => idx <= right_len,
        });
        let child = self.merge_tracking_child(alloc);
        let new_idx = match track_edge_idx {
            LeftOrRight::Left(idx) => idx,
            LeftOrRight::Right(idx) => old_left_len + 1 + idx,
        };
        // ignore-tidy-undocumented-unsafe
        unsafe { Handle::new_edge(child, new_idx) }
    }

    /// 从左子节点取出一个键值对，放进父节点的键值存储区，
    /// 同时把父节点原来的键值对放进右子节点。
    /// 返回右子节点中的一个边句柄，指向原来那条边移动后的所在位置。
    /// 原来的边由 `track_right_edge_idx` 指定。
    pub(super) fn steal_left(
        mut self,
        track_right_edge_idx: usize,
    ) -> Handle<NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>, marker::Edge> {
        self.bulk_steal_left(1);
        // ignore-tidy-undocumented-unsafe
        unsafe { Handle::new_edge(self.right_child, 1 + track_right_edge_idx) }
    }

    /// 从右子节点取出一个键值对，放进父节点的键值存储区，
    /// 同时把父节点原来的键值对放进左子节点。
    /// 返回左子节点中由 `track_left_edge_idx` 指定的那条边的句柄。
    /// 这条边的位置没有变。
    pub(super) fn steal_right(
        mut self,
        track_left_edge_idx: usize,
    ) -> Handle<NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>, marker::Edge> {
        self.bulk_steal_right(1);
        // ignore-tidy-undocumented-unsafe
        unsafe { Handle::new_edge(self.left_child, track_left_edge_idx) }
    }

    /// 和 `steal_left` 一样从左边借元素，不过这里一次借多个。
    pub(super) fn bulk_steal_left(&mut self, count: usize) {
        assert!(count > 0);
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let left_node = &mut self.left_child;
            let old_left_len = left_node.len();
            let right_node = &mut self.right_child;
            let old_right_len = right_node.len();

            // Make sure that we may steal safely.
            assert!(old_right_len + count <= CAPACITY);
            assert!(old_left_len >= count);

            let new_left_len = old_left_len - count;
            let new_right_len = old_right_len + count;
            *left_node.len_mut() = new_left_len as u16;
            *right_node.len_mut() = new_right_len as u16;

            // Move leaf data.
            {
                // Make room for stolen elements in the right child.
                slice_shr(right_node.key_area_mut(..new_right_len), count);
                slice_shr(right_node.val_area_mut(..new_right_len), count);

                // Move elements from the left child to the right one.
                move_to_slice(
                    left_node.key_area_mut(new_left_len + 1..old_left_len),
                    right_node.key_area_mut(..count - 1),
                );
                move_to_slice(
                    left_node.val_area_mut(new_left_len + 1..old_left_len),
                    right_node.val_area_mut(..count - 1),
                );

                // Move the leftmost stolen pair to the parent.
                let k = left_node.key_area_mut(new_left_len).assume_init_read();
                let v = left_node.val_area_mut(new_left_len).assume_init_read();
                let (k, v) = self.parent.replace_kv(k, v);

                // Move parent's key-value pair to the right child.
                right_node.key_area_mut(count - 1).write(k);
                right_node.val_area_mut(count - 1).write(v);
            }

            match (left_node.reborrow_mut().force(), right_node.reborrow_mut().force()) {
                (ForceResult::Internal(mut left), ForceResult::Internal(mut right)) => {
                    // Make room for stolen edges.
                    slice_shr(right.edge_area_mut(..new_right_len + 1), count);

                    // Steal edges.
                    move_to_slice(
                        left.edge_area_mut(new_left_len + 1..old_left_len + 1),
                        right.edge_area_mut(..count),
                    );

                    right.correct_childrens_parent_links(0..new_right_len + 1);
                }
                (ForceResult::Leaf(_), ForceResult::Leaf(_)) => {}
                _ => unreachable!(),
            }
        }
    }

    /// 与 `bulk_steal_left` 做法相同，但左右方向相反。
    pub(super) fn bulk_steal_right(&mut self, count: usize) {
        assert!(count > 0);
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let left_node = &mut self.left_child;
            let old_left_len = left_node.len();
            let right_node = &mut self.right_child;
            let old_right_len = right_node.len();

            // Make sure that we may steal safely.
            assert!(old_left_len + count <= CAPACITY);
            assert!(old_right_len >= count);

            let new_left_len = old_left_len + count;
            let new_right_len = old_right_len - count;
            *left_node.len_mut() = new_left_len as u16;
            *right_node.len_mut() = new_right_len as u16;

            // Move leaf data.
            {
                // Move the rightmost stolen pair to the parent.
                let k = right_node.key_area_mut(count - 1).assume_init_read();
                let v = right_node.val_area_mut(count - 1).assume_init_read();
                let (k, v) = self.parent.replace_kv(k, v);

                // Move parent's key-value pair to the left child.
                left_node.key_area_mut(old_left_len).write(k);
                left_node.val_area_mut(old_left_len).write(v);

                // Move elements from the right child to the left one.
                move_to_slice(
                    right_node.key_area_mut(..count - 1),
                    left_node.key_area_mut(old_left_len + 1..new_left_len),
                );
                move_to_slice(
                    right_node.val_area_mut(..count - 1),
                    left_node.val_area_mut(old_left_len + 1..new_left_len),
                );

                // Fill gap where stolen elements used to be.
                slice_shl(right_node.key_area_mut(..old_right_len), count);
                slice_shl(right_node.val_area_mut(..old_right_len), count);
            }

            match (left_node.reborrow_mut().force(), right_node.reborrow_mut().force()) {
                (ForceResult::Internal(mut left), ForceResult::Internal(mut right)) => {
                    // Steal edges.
                    move_to_slice(
                        right.edge_area_mut(..count),
                        left.edge_area_mut(old_left_len + 1..new_left_len + 1),
                    );

                    // Fill gap where stolen edges used to be.
                    slice_shl(right.edge_area_mut(..old_right_len + 1), count);

                    left.correct_childrens_parent_links(old_left_len + 1..new_left_len + 1);
                    right.correct_childrens_parent_links(0..new_right_len + 1);
                }
                (ForceResult::Leaf(_), ForceResult::Leaf(_)) => {}
                _ => unreachable!(),
            }
        }
    }
}

impl<BorrowType, K, V> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::Edge> {
    pub(super) fn forget_node_type(
        self,
    ) -> Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::Edge> {
        // ignore-tidy-undocumented-unsafe
        unsafe { Handle::new_edge(self.node.forget_type(), self.idx) }
    }
}

impl<BorrowType, K, V> Handle<NodeRef<BorrowType, K, V, marker::Internal>, marker::Edge> {
    pub(super) fn forget_node_type(
        self,
    ) -> Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::Edge> {
        // ignore-tidy-undocumented-unsafe
        unsafe { Handle::new_edge(self.node.forget_type(), self.idx) }
    }
}

impl<BorrowType, K, V> Handle<NodeRef<BorrowType, K, V, marker::Leaf>, marker::KV> {
    pub(super) fn forget_node_type(
        self,
    ) -> Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, marker::KV> {
        // ignore-tidy-undocumented-unsafe
        unsafe { Handle::new_kv(self.node.forget_type(), self.idx) }
    }
}

impl<BorrowType, K, V, Type> Handle<NodeRef<BorrowType, K, V, marker::LeafOrInternal>, Type> {
    /// 检查句柄对应的节点是 `Internal` 还是 `Leaf`。
    pub(super) fn force(
        self,
    ) -> ForceResult<
        Handle<NodeRef<BorrowType, K, V, marker::Leaf>, Type>,
        Handle<NodeRef<BorrowType, K, V, marker::Internal>, Type>,
    > {
        match self.node.force() {
            ForceResult::Leaf(node) => {
                ForceResult::Leaf(Handle { node, idx: self.idx, _marker: PhantomData })
            }
            ForceResult::Internal(node) => {
                ForceResult::Internal(Handle { node, idx: self.idx, _marker: PhantomData })
            }
        }
    }
}

impl<'a, K, V, Type> Handle<NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>, Type> {
    /// 用不安全的方式向编译器断言（直接告诉编译器，不让它检查）：句柄对应的节点是 `Leaf`。
    pub(super) unsafe fn cast_to_leaf_unchecked(
        self,
    ) -> Handle<NodeRef<marker::Mut<'a>, K, V, marker::Leaf>, Type> {
        // ignore-tidy-undocumented-unsafe
        let node = unsafe { self.node.cast_to_leaf_unchecked() };
        Handle { node, idx: self.idx, _marker: PhantomData }
    }
}

impl<'a, K, V> Handle<NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>, marker::Edge> {
    /// 把 `self` 后面的后缀（余下的那一段）从一个节点移到另一个节点。`right` 必须是空的。
    /// `right` 的第一条边保持不变。
    pub(super) fn move_suffix(
        &mut self,
        right: &mut NodeRef<marker::Mut<'a>, K, V, marker::LeafOrInternal>,
    ) {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let new_left_len = self.idx;
            let mut left_node = self.reborrow_mut().into_node();
            let old_left_len = left_node.len();

            let new_right_len = old_left_len - new_left_len;
            let mut right_node = right.reborrow_mut();

            assert!(right_node.len() == 0);
            assert!(left_node.height == right_node.height);

            if new_right_len > 0 {
                *left_node.len_mut() = new_left_len as u16;
                *right_node.len_mut() = new_right_len as u16;

                move_to_slice(
                    left_node.key_area_mut(new_left_len..old_left_len),
                    right_node.key_area_mut(..new_right_len),
                );
                move_to_slice(
                    left_node.val_area_mut(new_left_len..old_left_len),
                    right_node.val_area_mut(..new_right_len),
                );
                match (left_node.force(), right_node.force()) {
                    (ForceResult::Internal(mut left), ForceResult::Internal(mut right)) => {
                        move_to_slice(
                            left.edge_area_mut(new_left_len + 1..old_left_len + 1),
                            right.edge_area_mut(1..new_right_len + 1),
                        );
                        right.correct_childrens_parent_links(1..new_right_len + 1);
                    }
                    (ForceResult::Leaf(_), ForceResult::Leaf(_)) => {}
                    _ => unreachable!(),
                }
            }
        }
    }
}

pub(super) enum ForceResult<Leaf, Internal> {
    Leaf(Leaf),
    Internal(Internal),
}

/// 当节点原有的容量不够、需要扩展时，这是插入操作返回的结果。
pub(super) struct SplitResult<'a, K, V, NodeType> {
    // Altered node in existing tree with elements and edges that belong to the left of `kv`.
    pub left: NodeRef<marker::Mut<'a>, K, V, NodeType>,
    // Some key and value that existed before and were split off, to be inserted elsewhere.
    pub kv: (K, V),
    // Owned, unattached, new node with elements and edges that belong to the right of `kv`.
    pub right: NodeRef<marker::Owned, K, V, NodeType>,
}

impl<'a, K, V> SplitResult<'a, K, V, marker::Leaf> {
    pub(super) fn forget_node_type(self) -> SplitResult<'a, K, V, marker::LeafOrInternal> {
        SplitResult { left: self.left.forget_type(), kv: self.kv, right: self.right.forget_type() }
    }
}

impl<'a, K, V> SplitResult<'a, K, V, marker::Internal> {
    pub(super) fn forget_node_type(self) -> SplitResult<'a, K, V, marker::LeafOrInternal> {
        SplitResult { left: self.left.forget_type(), kv: self.kv, right: self.right.forget_type() }
    }
}

pub(super) mod marker {
    use core::marker::PhantomData;

    pub(crate) enum Leaf {}
    pub(crate) enum Internal {}
    pub(crate) enum LeafOrInternal {}

    pub(crate) enum Owned {}
    pub(crate) enum Dying {}
    pub(crate) enum DormantMut {}
    pub(crate) struct Immut<'a>(PhantomData<&'a ()>);
    pub(crate) struct Mut<'a>(PhantomData<&'a mut ()>);
    pub(crate) struct ValMut<'a>(PhantomData<&'a mut ()>);

    pub(crate) trait BorrowType {
        /// 如果这种借用类型的节点引用允许遍历（沿树的连接走到别处），
        /// 也就是能走到树中的其他节点，这个常量就设为 `true`。它可以用来做
        /// 编译期断言（在编译时检查一个条件是否成立）。
        const TRAVERSAL_PERMIT: bool = true;
    }
    impl BorrowType for Owned {
        /// 禁止从这种引用出发遍历，因为不需要。要遍历时，
        /// 改用 `borrow_mut` 的返回值。
        /// 关掉遍历功能，再只为根节点创建新的引用，
        /// 就能保证 `Owned` 类型的每个引用都指向根节点。
        const TRAVERSAL_PERMIT: bool = false;
    }
    impl BorrowType for Dying {}
    impl<'a> BorrowType for Immut<'a> {}
    impl<'a> BorrowType for Mut<'a> {}
    impl<'a> BorrowType for ValMut<'a> {}
    impl BorrowType for DormantMut {}

    pub(crate) enum KV {}
    pub(crate) enum Edge {}
}

/// 往切片（连续的一段元素）里插入一个值。切片中前面的元素都已初始化（写入可用的值），只有最后一项没有。
///
/// # <a id="safety"></a>安全要求
/// 切片的元素个数必须大于 `idx`。
unsafe fn slice_insert<T>(slice: &mut [MaybeUninit<T>], idx: usize, val: T) {
    let len = slice.len();
    debug_assert!(len > idx);
    let slice_ptr = slice.as_mut_ptr();
    // ignore-tidy-undocumented-unsafe
    unsafe {
        if len > idx + 1 {
            ptr::copy(slice_ptr.add(idx), slice_ptr.add(idx + 1), len - idx - 1);
        }
        (*slice_ptr.add(idx)).write(val);
    }
}

/// 从全部已初始化的切片中移除并返回一个值，切片末尾就会空出
/// 一个未初始化的位置。
///
/// # <a id="safety"></a>安全要求
/// 切片的元素个数必须大于 `idx`。
unsafe fn slice_remove<T>(slice: &mut [MaybeUninit<T>], idx: usize) -> T {
    let len = slice.len();
    debug_assert!(idx < len);
    let slice_ptr = slice.as_mut_ptr();
    // ignore-tidy-undocumented-unsafe
    unsafe {
        let ret = (*slice_ptr.add(idx)).assume_init_read();
        ptr::copy(slice_ptr.add(idx + 1), slice_ptr.add(idx), len - idx - 1);
        ret
    }
}

/// 把切片中的元素向左移 `distance` 个位置。
///
/// # <a id="safety"></a>安全要求
/// 切片至少要有 `distance` 个元素。
unsafe fn slice_shl<T>(slice: &mut [MaybeUninit<T>], distance: usize) {
    let slice_ptr = slice.as_mut_ptr();
    // ignore-tidy-undocumented-unsafe
    unsafe {
        ptr::copy(slice_ptr.add(distance), slice_ptr, slice.len() - distance);
    }
}

/// 把切片中的元素向右移 `distance` 个位置。
///
/// # <a id="safety"></a>安全要求
/// 切片至少要有 `distance` 个元素。
unsafe fn slice_shr<T>(slice: &mut [MaybeUninit<T>], distance: usize) {
    let slice_ptr = slice.as_mut_ptr();
    // ignore-tidy-undocumented-unsafe
    unsafe {
        ptr::copy(slice_ptr, slice_ptr.add(distance), slice.len() - distance);
    }
}

/// 把一个切片中已经初始化的所有值移到另一个
/// 未初始化的切片中。移完后，`src` 的元素全都变成未初始化。
/// 做的事和 `dst.copy_from_slice(src)` 类似，但不要求 `T` 是 `Copy`（可以按位复制的类型）。
fn move_to_slice<T>(src: &mut [MaybeUninit<T>], dst: &mut [MaybeUninit<T>]) {
    assert!(src.len() == dst.len());
    // ignore-tidy-undocumented-unsafe
    unsafe {
        ptr::copy_nonoverlapping(src.as_ptr(), dst.as_mut_ptr(), src.len());
    }
}

#[cfg(test)]
mod tests;
