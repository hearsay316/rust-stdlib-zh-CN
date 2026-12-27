//! 内存分配 API（让程序申请和释放内存的接口）

#![stable(feature = "alloc_module", since = "1.28.0")]

mod global;
mod layout;

#[stable(feature = "global_alloc", since = "1.28.0")]
pub use self::global::GlobalAlloc;
#[stable(feature = "alloc_layout", since = "1.28.0")]
pub use self::layout::Layout;
#[stable(feature = "alloc_layout", since = "1.28.0")]
#[deprecated(
    since = "1.52.0",
    note = "Name does not follow std convention, use LayoutError",
    suggestion = "LayoutError"
)]
#[allow(deprecated)]
pub use self::layout::LayoutErr;
#[stable(feature = "alloc_layout_error", since = "1.50.0")]
pub use self::layout::LayoutError;
use crate::error::Error;
use crate::fmt;
use crate::ptr::{self, NonNull};

/// `AllocError` 这个错误表示内存分配失败，
/// 原因可能是系统资源已经耗尽，也可能是
/// 把给定的输入参数和这个
/// 分配器（负责申请和释放内存的部件）搭配使用时出了问题。
#[stable(feature = "allocator_api", since = "1.100.0")]
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct AllocError;

#[stable(feature = "allocator_api", since = "1.100.0")]
impl Error for AllocError {}

// (we need this for downstream impl of trait Error)
#[stable(feature = "allocator_api", since = "1.100.0")]
impl fmt::Display for AllocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("memory allocation failed")
    }
}

/// 实现 `Allocator` trait（规定类型需提供哪些能力的约定）的类型，可以分配、扩大、缩小和释放任意大小的
/// 数据块，这些数据块由 [`Layout`][] 描述。
///
/// `Allocator` 主要设计用来实现在 ZST（零大小类型，即不占内存的类型）、引用或智能指针（带额外功能的指针）上，
/// 但也可以直接实现在真正拥有内存的那种底层类型上，只要它
/// 能守住必要的保证。一般来说，`MyAlloc([u8; N])` 这种类型的分配器，
/// 必须先被固定（pin，让它一直留在内存里的同一个位置），或者用别的办法让它不可移动，否则就
/// 无法安全地创建出来，也就谈不上正确。
///
/// 和 [`GlobalAlloc`][] 不同，`Allocator` 允许分配大小为零的内存。如果底层
/// 分配器不支持这种分配（比如 jemalloc），或者对此返回空指针（值是空地址的指针）
/// （比如 `libc::malloc`），实现就必须发现并处理好这种情况。
///
/// # <a id="examples"></a>示例
///
/// 下面这个例子会记录当前存在（还没释放）的分配数量：
///
/// ```
/// use std::alloc::{AllocError, Allocator, Layout, System};
/// use std::ptr::NonNull;
/// use std::sync::atomic::{AtomicUsize, Ordering};
///
/// static LIVE_ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
///
/// struct CountingAllocator;
///
/// unsafe impl Allocator for CountingAllocator {
///     fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
///         let ptr = System.allocate(layout)?;
///         LIVE_ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
///         Ok(ptr)
///     }
///
///     unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
///         // SAFETY: the caller guarantees `ptr` was allocated by this allocator with `layout`,
///         // and every block from this allocator was allocated by `System` with the same layout.
///         unsafe { System.deallocate(ptr, layout) };
///         LIVE_ALLOCATIONS.fetch_sub(1, Ordering::Relaxed);
///     }
/// }
///
/// // The Box allocates through our allocator.
/// let new_box = Box::new_in(10, CountingAllocator);
/// assert_eq!(LIVE_ALLOCATIONS.load(Ordering::Relaxed), 1);
/// drop(new_box);
/// assert_eq!(LIVE_ALLOCATIONS.load(Ordering::Relaxed), 0);
/// ```
///
/// ## <a id="implementation-requirements"></a>实现要求
///
/// 为了让这个 trait 既能灵活使用，又不破坏内存安全，实现者
/// 必须遵守下文详细说明的语义（各种情况下具体该怎么做的规定）；为此，先给出下面这些术语，
/// 作为讨论分配器安全性和实现要求时的统一用词：
///
/// ### <a id="equivalent-allocators"></a>等价的分配器
///
/// 多个分配器的值有时可以互相替换着用。
/// 如果是这样，我们就说这些分配器彼此
/// *等价*。
///
/// 使用分配器的人可以假定，等价的分配器满足下面这些规则，
/// 而实现者必须保证这些规则成立：
/// * 一个分配器与它自己等价。（等价关系是自反的。）
/// * 如果一个分配器与第二个分配器等价，那么
///   第二个分配器也与第一个分配器等价。（等价关系是对称的。）
/// * 如果一个分配器与第二个分配器等价，并且
///   第二个分配器与第三个分配器等价，那么
///   第一个分配器也与第三个分配器等价。
///   （等价关系是传递的。）
/// * 移动分配器、做子类型转换（subtyping，把一个类型当作与它兼容的另一个类型来用）、转成大小不确定的类型（unsize coercion，比如把数组转成切片），或者做 trait 向上转型（trait upcasting，把子 trait 的对象当作父 trait 的对象），都不会改变
///   这个分配器与哪些分配器等价。
/// * 复制或克隆一个分配器，会得到一个与它等价的分配器，前提是实现
///   了 [`AllocatorClone`] trait。
///
/// 此外，`Allocator` 的实现者还可以规定额外的等价关系，
/// 也就是指定哪些分配器彼此等价。这些实现者有责任保证
/// 等价的分配器拥有“兼容”的 `Allocator` 实现。
/// 具体来说，标准库规定了下面这些等价关系：
/// * 指向分配器的引用（`&` 或 `&mut` 都行）与
///   它所指向的那个分配器等价。
/// * 装着分配器的 `Box`、`Rc` 或 `Arc` 与
///   里面的那个分配器等价。
/// * 所有 `Global` 分配器的实例（这种类型的具体值）都彼此等价。
/// * 所有 `System` 分配器的实例（这种类型的具体值）都彼此等价。
///
/// ### <a id="memory-ownership"></a>内存所有权
///
/// 分配器要想交出一块内存，就必须先拥有这块内存的*所有权*（负责管理它的资格）。
/// 从某个分配方法把指向这块内存的指针返回出去，这个动作
/// 会把这块内存的所有权转移给调用者。
///
/// 所有权是独占的。对于分配器已经交出所有权的内存块，去读取、写入、让它失效（使它不能再合法使用），
/// 或者把它再返回出去，都属于未定义行为（Rust 不规定会发生什么），直到分配器重新拿回所有权为止。
/// 这块内存归调用者所有；分配器不能碰它，也不能重用它。
///
/// 出现下面任何一种情况时，分配器就重新拿回了一块内存的所有权：
/// * 这块内存被释放了。具体发生在：这块内存
///   被当作参数传给了 [`deallocate`] 调用，或者被当作参数
///   传给了返回 `Ok` 的 [`grow`]、[`grow_zeroed`] 或 [`shrink`] 调用。
/// * 对于这个分配器的所有等价实例，下面几件事中至少发生了一件：
///   * 分配器的析构函数（销毁值时负责清理的函数）运行了。
///   * 分配器通过某个接收 `&mut` 访问的公开 API（或者别的不可信的 API）被修改了。
///   * 分配器类型中，借用检查器（检查引用使用是否合法的编译器部分）管理的某个生命周期（引用允许使用的时间范围）到期了。
///
/// 所有权只能交还给当初提供这块内存的那个分配器（或者
/// 与它等价的分配器）。如果这个分配器的内存是从某个内层分配器那里拿来的，你就不能
/// “跳过”它，直接用内层的那个分配器来释放内存。
///
/// 分配器重新拿回一块内存的所有权之后，使用方就不能再使用这块内存了；只有
/// 分配器可以碰它。
///
/// 注意，在某些情况下，有些分配器可能会选择不收回内存块。
/// 这时，分配器可以在文档里写明：所有权仍归使用方。
/// 例如，`Arc<Global>` 是一个带析构函数的分配器，但这个析构函数
/// 并没有做任何与 `Allocator` API 相关的事情，因为 `Global` 没有析构函数；
/// 所以，当这个分配器自己离开作用域时，不会有任何内存被收回。
///
/// #### <a id="collections"></a>集合
///
/// 由[*所有权*][*ownership*]一节中收回所有权的条件可知，集合（collection，用来装多个值的数据结构）可以按照下面的做法，把一块内存用作
/// 存储空间：
/// * 不释放这块内存，
/// * 拥有当初提供这块内存的那个分配器（或者一个等价的分配器），并且
/// * 不公开提供对该分配器的 `&mut` 访问。
///
/// 注意，只是拿着一个指向这块内存的指针，一般是不够的，因为
/// 当分配器被单独修改或丢弃（drop，不再使用时被清理）时，集合可能会失去所有权。
///
/// 即使还存在其他确定仍然活着的等价分配器，集合也仍然
/// 不应该公开提供对自己分配器的 `&mut` 访问，因为这样的 API 可以被用来替换
/// 分配器，而一旦内存块被用错误的
/// 分配器释放，就会导致未定义行为。
///
/// 另一方面，集合可以安全地把自己分配器的 `&` 访问公开给不可信的代码。
/// 这是因为，一个分配器在只拿到
/// `&` 访问时，它的安全公开 API 不能用来释放内存，也不能把
/// 内存块的所有权交给分配器。此外，分配器的 unsafe（不安全）公开 API 如果只拿到
/// `&` 访问，就必须在文档里说明它对所有权、以及对受影响内存的有效性有什么影响
/// （例如，从 [`Global`] 分配来的内存，可以用独立的 [`dealloc`]
/// 函数来释放）。
///
/// 注意，如果你把一个分配器移动到它自己分配出来的一块内存里，那么
/// 你就不能释放这块内存，也不能丢弃这个分配器（如果它的析构函数会收回这块内存），
/// 直到你把它从这块内存里移出来为止。
/// 如果这样做，分配器 API 的 `&(mut) self` 参数就会是从指向这块内存的
/// 指针派生出来的；这不算是对这块内存的独占所有权，
/// 而且，如果分配器让某些内存失效，而某个
/// `&(mut) self` 参数仍然指向这些内存，就可能立即导致未定义行为。
/// 一般来说，释放其他内存块仍然是可以的；此外，也可以用一个等价的分配器
/// （前提是它不会把事情转交给内存块里的那个分配器）来释放它。
///
/// #### <a id="wrapping-allocators"></a>包装型分配器
///
/// 让一个分配器从另一个分配器那里获取内存，这种做法有时是说得通的。
/// 这类分配器常常可以写成一个包装器，包住某个泛型分配器类型。
///
/// 任何这类想要把从另一个分配器拿来的内存再分出去的分配器，都应该遵循
/// 和集合一样的[步骤](#collections)，来保证内存有效。
/// 否则，它可能无法控制内层分配器的最后一个实例何时
/// 被修改，因此也就无法向它的调用者保证足够的[*所有权*][*ownership*]。
///
/// 这样自然就形成了一条所有权链：分配器可以包装其他分配器，并按需要
/// 把从内层分配器那里拿到的内存的一部分的所有权传下去。
///
/// 注意，在一串包装型分配器中，有可能形成环。例如，某个
/// 分配器 `A` 到头来可能包着分配器 `B`，而后者又包着 `&A`。这会让 `A` 从自己那里拿
/// 出内存来分配；在 `B` 看来，这可能像是 `A` 把指向同一块
/// 内存的指针交出了两次。这是允许的，因为 `A` 也把这块内存的所有权转给了它自己。
///
/// 因此，一般来说，假定来自一个分配器的内存块
/// 互不重叠是不正确的，除非这两块内存当前都归你所有。
///
/// ### <a id="memory-fitting"></a>内存适配
///
/// 有些方法要求某个 `layout`（布局）*适配*一块内存，或者反过来。这
/// 意味着下面这些条件必须成立：
///  * 这块内存是从某个分配方法那里得到的，
///  * [`layout.align()`] 必须与分配这块内存时所用的布局的对齐要求相同，并且
///  * [`layout.size()`] 必须落在 `min ..= max` 这个范围内，其中：
///    - `min` 是分配这块内存时所用的布局的大小，并且
///    - `max` 是 [`allocate`]、[`allocate_zeroed`]、
///      [`grow`]、[`grow_zeroed`] 或 [`shrink`] 实际返回的大小。
///
/// # <a id="safety"></a>安全要求
///
/// `Allocator` 的实现者必须保证，它们
/// 从某个分配方法返回的每一块内存都指向有效的内存，
/// 直到实现者收回这块内存的[*所有权*][*ownership*]为止。注意，调整内存大小的
/// 方法（比如 [`grow`]）只是暂时拿走这块内存的所有权，
/// 这种情况只在调整大小失败时出现；此时这块内存必须仍然有效。
///
/// 实现者还必须保证，不通过分配器等价关系来破坏 `Allocator` 的任何
/// 不变量（任何时候都必须成立的规则），只要这些等价关系是实现者自己能控制的。
///
/// 此外，分配器返回的任何内存块都必须
/// 满足 `core::ptr` 中描述的分配不变量（分配出的内存必须满足的条件）。
/// 具体来说，如果某个内存块的起始地址是 `p`、大小是 `n`，
/// 那么必须满足 `p as usize + n <= usize::MAX`。
/// 这样才能保证在内存块内部做指针运算（比如 `ptr.add(len)`）时不会
/// 超出地址空间（所有可用地址的范围）。
///
/// 所有分配方法和释放方法都不允许发生栈展开（unwind，发生 panic 后逐层退出函数并清理）。这个限制
/// 将来可能会取消，办法是保证从分配函数里向外展开时总是
/// 直接中止程序。如果 `Allocator` 的实现者还带有 drop 胶水（drop glue，销毁值时自动生成的清理代码），或者直接实现了 `Drop`，
/// 那么丢弃这个分配器也不能引发栈展开。
/// 不过要注意，使用 `Allocator` API 的一方如果用
/// [`handle_alloc_error`] 来处理错误，将来仍然可能发生栈展开。
///
/// 这个 trait 上的方法必须是*正确的*；具体来说，所有权和有效性
/// 必须按文档说的方式处理，必须遵守所请求的布局，如果文档有要求，调用时必须把
/// 内存清零；重新分配内存的方法如果返回 `AllocError`，
/// 就必须保证把所有权交还给调用者；而释放/重新分配的
/// 调用必须接受各自文档所定义范围内的布局。
///
/// 实现者还必须遵守前面几节所描述的 `Allocator` 总体
/// 约定（contract，双方都要遵守的规则）。
///
/// [`allocate`]: Allocator::allocate
/// [`allocate_zeroed`]: Allocator::allocate_zeroed
/// [`dealloc`]: ../../alloc/alloc/fn.dealloc.html
/// [`deallocate`]: Allocator::deallocate
/// [`grow`]: Allocator::grow
/// [`grow_zeroed`]: Allocator::grow_zeroed
/// [`Global`]: ../../alloc/alloc/struct.Global.html
/// [`layout.align()`]: Layout::align
/// [`layout.size()`]: Layout::size
/// [*ownership*]: #memory-ownership
/// [`shrink`]: Allocator::shrink
/// [`handle_alloc_error`]: ../../std/alloc/fn.handle_alloc_error.html
#[stable(feature = "allocator_api", since = "1.100.0")]
#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
pub const unsafe trait Allocator {
    /// 尝试分配一块内存。
    ///
    /// 成功时，返回一个 [`NonNull<[u8]>`][NonNull]，它满足大小和
    /// 对齐方面的保证，这些保证由 `layout` 给出。返回的内存块，其大小可能大于
    /// `layout.size()` 指定的大小；里面的内容可能已经初始化，也可能没有。
    /// 如果需要把内存初始化为零，请用 [`allocate_zeroed`]。
    ///
    /// 建议只在代价很小时，才像上面说的那样超额分配（给的空间比申请的多）；
    /// 因为并不能保证调用者能够利用
    /// 多返回的那部分空间。实现者完全可以另外提供一个方法来查询
    /// 可用的多余空间，如果这样做代价很高、应该留给调用者自己去做的话。
    ///
    /// 调用者获得返回的内存块的[*所有权*][*ownership*]，分配器
    /// 保证会尊重这一点。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 返回 `Err` 表示要么内存已经耗尽，要么 `layout` 不满足
    /// 分配器对大小或对齐的约束。
    ///
    /// 我们鼓励实现在内存耗尽时返回 `Err`，而不是
    /// 中止程序，但这并不是硬性要求。（具体来说，在一个底层原生内存分配库的基础上实现这个 trait 是*合法*的，这种库直接跟操作系统打交道，
    /// 即使它在内存耗尽时会中止程序。）
    ///
    /// 想在遇到分配错误时停止运行的调用方，建议
    /// 调用 [`handle_alloc_error`] 函数，而不要直接调用 `panic!` 或类似的东西。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::alloc::{Allocator, Layout, System};
    ///
    /// let s = "Hello, world!";
    /// let layout = Layout::array::<u8>(s.len()).unwrap();
    // FIXME(slice_ptr_get): use `.as_non_null_ptr()` once stable
    /// let ptr = System.allocate(layout).expect("allocation failed").cast::<u8>();
    ///
    /// // SAFETY: the block is at least `s.len()` bytes long and was just allocated,
    /// // so it cannot overlap `s`.
    /// unsafe { ptr.as_ptr().copy_from_nonoverlapping(s.as_ptr(), s.len()) };
    ///
    /// // SAFETY: the first `s.len()` bytes were initialized by the copy above.
    /// let bytes = unsafe { std::slice::from_raw_parts(ptr.as_ptr(), s.len()) };
    /// assert_eq!(bytes, s.as_bytes());
    ///
    /// // SAFETY: `ptr` was allocated by `System` with `layout`.
    /// unsafe { System.deallocate(ptr, layout) };
    /// ```
    ///
    /// [`handle_alloc_error`]: ../../alloc/alloc/fn.handle_alloc_error.html
    /// [*ownership*]: #memory-ownership
    /// [`allocate_zeroed`]: Allocator::allocate_zeroed
    #[stable(feature = "allocator_api", since = "1.100.0")]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError>;

    /// 尝试分配一块清零的内存（里面的字节全部初始化为零）。
    ///
    /// 这个方法的约定和 [`allocate`] 相同，只是多了一点：返回的
    /// 内存保证已经清零，在返回的全部长度上都是零。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 返回 `Err` 表示要么内存已经耗尽，要么 `layout` 不满足
    /// 分配器对大小或对齐的约束。
    ///
    /// 我们鼓励实现在内存耗尽时返回 `Err`，而不是
    /// 中止程序，但这并不是硬性要求。（具体来说，在一个底层原生内存分配库的基础上实现这个 trait 是*合法*的，这种库直接跟操作系统打交道，
    /// 即使它在内存耗尽时会中止程序。）
    ///
    /// 想在遇到分配错误时停止运行的调用方，建议
    /// 调用 [`handle_alloc_error`] 函数，而不要直接调用 `panic!` 或类似的东西。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::alloc::{Allocator, Layout, System};
    ///
    /// let layout = Layout::new::<u64>();
    /// let ptr = System.allocate_zeroed(layout).expect("allocation failed");
    ///
    /// // N.B. the below would be unsound with `allocate` rather than `allocate_zeroed`.
    /// // SAFETY: `allocate_zeroed` returns a valid, initialized block.
    /// let bytes = unsafe { ptr.as_ref() };
    /// assert!(bytes.iter().all(|&b| b == 0));
    ///
    /// // SAFETY: `ptr` was allocated by `System` with `layout`.
    // FIXME(slice_ptr_get): use `.as_non_null_ptr()` once stable
    /// unsafe { System.deallocate(ptr.cast(), layout) };
    /// ```
    ///
    /// [`handle_alloc_error`]: ../../alloc/alloc/fn.handle_alloc_error.html
    /// [`allocate`]: Allocator::allocate
    #[stable(feature = "allocator_api", since = "1.100.0")]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        let ptr = self.allocate(layout)?;
        // SAFETY: `alloc` returns a valid memory block
        unsafe { ptr.as_non_null_ptr().as_ptr().write_bytes(0, ptr.len()) }
        Ok(ptr)
    }

    /// 释放 `ptr` 所指向的内存块。
    ///
    /// 这会把这块内存的[*所有权*][*ownership*]交还给分配器。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * `ptr` 必须指向从这个分配器（或一个等价的分配器）那里得到的一块内存，
    /// * `layout` 必须[*适配*][*fit*]那块内存，并且
    /// * 必须遵守分配器的所有权约定。
    ///
    /// [*fit*]: #memory-fitting
    /// [*ownership*]: #memory-ownership
    #[stable(feature = "allocator_api", since = "1.100.0")]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout);

    /// 尝试扩大一块内存。
    ///
    /// 调用这个方法时，这块内存的[*所有权*][*ownership*]会交还给分配器。
    ///
    /// 返回一个新的 [`NonNull<[u8]>`][NonNull]，里面包含一个指针，以及实际分配的
    /// 内存的大小。这个指针适合用来存放 `new_layout` 所描述的数据。为了做到
    /// 这一点，分配器可以扩展 `ptr` 所指向的内存块，让它适配新的布局。
    ///
    /// 如果返回的是 `Ok`，那么 `ptr` 所指向的内存块的所有权仍然留在分配器手里，
    /// （返回的内存块里与之重叠的部分除外，如果有的话）。
    /// 不能再用旧的 `ptr` 来访问这块内存，即使内存块是在原地扩大的。
    /// 现在，新返回的指针是唯一可以用来访问这块内存的有效指针；所有权（负责管理这块内存的资格）
    /// 也经由它转交，并且对应的是更新后的布局（记录内存块大小和对齐要求的信息）。
    ///
    /// 旧内存块开头 `old_layout.size()` 个字节里的内容会被搬进新的内存块，
    /// 这项搬运由分配器（负责分配和释放内存的部件）完成。超出这个范围的那部分内存，内容是不确定的，应当
    /// 当作尚未初始化（里面还没有写入有用的数据）；想把新增的字节全部清零，请用 [`grow_zeroed`]。
    ///
    /// 如果这个方法返回 `Err`，调用方（调用这个方法的代码）会重新取得整块内存的所有权。
    /// 内存里的内容保持原样，`ptr` 仍然可以用来对这块内存进行读取和写入。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * `ptr` 必须指向一块从当前这个分配器（或者一个等价的分配器）那里取得的内存，
    /// * `old_layout` 必须[*适合*][*fit*]这块内存（`new_layout` 这个参数不需要适合它），
    /// * `new_layout.size()` 必须大于或等于 `old_layout.size()`，并且
    /// * 必须遵守分配器关于所有权的约定。
    ///
    /// 注意，`new_layout.align()` 可以和 `old_layout.align()` 不一样。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 在下面的情况下返回 `Err`：新布局不满足分配器对大小和
    /// 对齐（要求内存地址是某个数的倍数）的限制，或者扩大内存块因为别的原因失败了。
    ///
    /// 建议各个实现在内存耗尽时返回 `Err`，而不是
    /// 中止程序，但这并不是硬性要求。（具体来说，*允许*基于
    /// 一个底层的原生分配库（系统或运行环境自带的那一层分配库）来实现这个 trait（规定类型需要提供哪些能力的约定），即使那个库在内存耗尽时会中止程序。）
    ///
    /// 如果调用方想在遇到分配错误时停止后续的计算，建议
    /// 调用 [`handle_alloc_error`] 函数，而不是直接调用 `panic!` 或类似的东西。
    ///
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::alloc::{Allocator, Layout, System};
    ///
    /// let s1 = "Hello";
    /// let s2 = ", world!";
    ///
    /// let old_layout = Layout::array::<u8>(s1.len()).unwrap();
    // FIXME(slice_ptr_get): use `.as_non_null_ptr()` once stable
    /// let ptr = System.allocate(old_layout).expect("allocation failed").cast::<u8>();
    ///
    /// // SAFETY: the block is at least `s1.len()` bytes long and was just allocated,
    /// // so it cannot overlap `s1`.
    /// unsafe { ptr.as_ptr().copy_from_nonoverlapping(s1.as_ptr(), s1.len()) };
    ///
    /// let new_layout = Layout::array::<u8>(s1.len() + s2.len()).unwrap();
    ///
    /// // N.B. the original `ptr` is invalidated by this operation
    /// // SAFETY: `ptr` was allocated in `System` with `old_layout`,
    /// // and `new_layout` is at least as large as `old_layout`.
    // FIXME(slice_ptr_get): use `.as_non_null_ptr()` once stable
    /// let ptr = unsafe { System.grow(ptr, old_layout, new_layout) }
    ///     .expect("grow failed").cast::<u8>();
    ///
    /// // SAFETY: the block is at least `s1.len() + s2.len()` bytes long, so writing
    /// // `s2.len()` bytes at offset `s1.len()` stays in bounds; it cannot overlap `s2`.
    /// unsafe {
    ///     ptr.as_ptr().add(s1.len()).copy_from_nonoverlapping(s2.as_ptr(), s2.len());
    /// }
    ///
    /// // SAFETY: all bytes within `new_layout.size()` are now initialized.
    /// let bytes = unsafe { std::slice::from_raw_parts(ptr.as_ptr(), new_layout.size()) };
    /// assert_eq!(bytes, b"Hello, world!");
    ///
    /// // SAFETY: `ptr` was allocated in `System` with `new_layout`.
    /// unsafe { System.deallocate(ptr, new_layout) };
    /// ```
    ///
    /// [`handle_alloc_error`]: ../../alloc/alloc/fn.handle_alloc_error.html
    /// [*fit*]: #memory-fitting
    /// [*ownership*]: #memory-ownership
    /// [`grow_zeroed`]: Allocator::grow_zeroed
    #[stable(feature = "allocator_api", since = "1.100.0")]
    unsafe fn grow(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        debug_assert!(
            new_layout.size() >= old_layout.size(),
            "`new_layout.size()` must be greater than or equal to `old_layout.size()`"
        );

        let new_ptr = self.allocate(new_layout)?;

        // SAFETY: because `new_layout.size()` must be greater than or equal to
        // `old_layout.size()`, both the old and new memory block are valid for reads and
        // writes for `old_layout.size()` bytes. Because the method holds exclusive ownership
        // of both memory blocks, they cannot overlap. Thus, the call to `copy_nonoverlapping` is
        // safe. The safety contract for `dealloc` must be upheld by the caller.
        unsafe {
            ptr::copy_nonoverlapping(ptr.as_ptr(), new_ptr.as_mut_ptr(), old_layout.size());
            self.deallocate(ptr, old_layout);
        }

        Ok(new_ptr)
    }

    /// 行为和 [`grow`] 一样，但它还会保证新增的内容在
    /// 返回之前都被设成零。
    ///
    /// 这个方法和 [`grow`] 有相同的约定，另外还多了下面几点：
    ///
    /// 在成功调用
    /// `grow_zeroed` 之后，内存块里会包含下面这些内容：
    ///   * `0..old_layout.size()` 范围内的字节是从原来的内存块里搬过来的。
    ///   * `old_layout.size()..new_size` 范围内的字节都是零。`new_size` 指的是
    ///     调用 `grow_zeroed` 之后返回的那块内存的大小，它可能比
    ///     `new_layout.size()` 更大。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 和 [`grow`] 相同。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 在下面的情况下返回 `Err`：新布局（记录内存块大小和对齐要求的信息）不满足分配器对大小和
    /// 对齐（要求内存地址是某个数的倍数）的限制，或者扩大内存块因为别的原因失败了。
    ///
    /// 建议各个实现在内存耗尽时返回 `Err`，而不是
    /// 中止程序，但这并不是硬性要求。（具体来说，*允许*基于
    /// 一个底层的原生分配库（系统或运行环境自带的那一层分配库）来实现这个 trait（规定类型需要提供哪些能力的约定），即使那个库在内存耗尽时会中止程序。）
    ///
    /// 如果调用方想在遇到分配错误时停止后续的计算，建议
    /// 调用 [`handle_alloc_error`] 函数，而不是直接调用 `panic!` 或类似的东西。
    ///
    /// [`handle_alloc_error`]: ../../alloc/alloc/fn.handle_alloc_error.html
    /// [*fit*]: #memory-fitting
    /// [`grow`]: Allocator::grow
    #[stable(feature = "allocator_api", since = "1.100.0")]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        debug_assert!(
            new_layout.size() >= old_layout.size(),
            "`new_layout.size()` must be greater than or equal to `old_layout.size()`"
        );

        let new_ptr = self.allocate_zeroed(new_layout)?;

        // SAFETY: because `new_layout.size()` must be greater than or equal to
        // `old_layout.size()`, both the old and new memory block are valid for reads and
        // writes for `old_layout.size()` bytes. Because the method holds exclusive ownership
        // of both memory blocks, they cannot overlap. Thus, the call to `copy_nonoverlapping` is
        // safe. The safety contract for `dealloc` must be upheld by the caller.
        unsafe {
            ptr::copy_nonoverlapping(ptr.as_ptr(), new_ptr.as_mut_ptr(), old_layout.size());
            self.deallocate(ptr, old_layout);
        }

        Ok(new_ptr)
    }

    /// 尝试缩小一块内存。
    ///
    /// 返回一个新的 [`NonNull<[u8]>`][NonNull]，里面是一个指针，以及实际分配到的
    /// 内存的大小。这个指针适合用来存放 `new_layout` 所描述的数据。为了做到
    /// 这一点，分配器可以把 `ptr` 所指向的内存块缩小，让它符合新的布局。
    ///
    /// 调用这个方法时，内存的[*所有权*][*ownership*]会交还给分配器。
    ///
    /// 如果返回 `Ok`，那么 `ptr` 所指向的那块内存仍然归分配器所有
    /// （如果返回的新内存块和它有重叠的部分，那么重叠的部分除外）。
    /// 不能再通过旧的 `ptr` 访问这块内存，即使内存块是在原地（位置没有变）改了大小也不行。
    /// 现在，新返回的指针是唯一可以用来访问这块内存的有效指针；所有权
    /// 经由它转交，并且对应的是更新后的布局。
    ///
    /// 注意，这个方法返回的大小可以任意大，所以它可能并没有真正
    /// 缩小内存块。这个方法的主要作用是：之后调用分配器时，
    /// 可以用更小的布局（记录内存块大小和对齐要求的信息），即使分配器返回的内存块并没有变小。
    /// 旧内存块开头 `new_layout.size()` 个字节（这个数可能小于返回的大小）里的内容，
    /// 会被分配器搬到新内存块的开头。
    ///
    /// 即使内存块是在原地缩小的，超出返回大小的那部分也不可以访问。
    /// 调用方并不拥有那部分内存；拿新指针去访问超出新大小的范围，甚至可能是无效的。
    ///
    /// 如果这个方法返回 `Err`，调用方（调用这个方法的代码）会重新取得整块内存的所有权。
    /// 内存里的内容保持原样，`ptr` 仍然可以用来对这块内存进行读取和写入。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * `ptr` 必须指向一块从当前这个分配器（或者一个等价的分配器）那里取得的内存，
    /// * `old_layout` 必须[*适合*][*fit*]这块内存（`new_layout` 这个参数不需要适合它），
    /// * `new_layout.size()` 必须小于或等于 `old_layout.size()`，并且
    /// * 必须遵守分配器关于所有权的约定。
    ///
    /// 注意，`new_layout.align()` 可以和 `old_layout.align()` 不一样。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 在下面的情况下返回 `Err`：新布局不满足分配器对大小和
    /// 对齐（要求内存地址是某个数的倍数）的限制，或者缩小内存块因为别的原因失败了。
    ///
    /// 建议各个实现在内存耗尽时返回 `Err`，而不是
    /// 中止程序，但这并不是硬性要求。（具体来说，*允许*基于
    /// 一个底层的原生分配库（系统或运行环境自带的那一层分配库）来实现这个 trait（规定类型需要提供哪些能力的约定），即使那个库在内存耗尽时会中止程序。）
    ///
    /// 如果调用方想在遇到分配错误时停止后续的计算，建议
    /// 调用 [`handle_alloc_error`] 函数，而不是直接调用 `panic!` 或类似的东西。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::alloc::{Allocator, Layout, System};
    ///
    /// let old_layout = Layout::array::<u32>(4).unwrap();
    /// let ptr = System.allocate(old_layout).expect("allocation failed");
    ///
    /// // SAFETY: the block holds at least 4 `u32`s and is aligned for `u32`.
    /// unsafe { ptr.cast::<[u32; 4]>().write([7, 8, 9, 10]) };
    ///
    /// let new_layout = Layout::array::<u32>(2).unwrap();
    ///
    /// // N.B. the original `ptr` is invalidated by this operation
    /// // SAFETY: `ptr` was allocated in `System` with `old_layout`,
    /// // and `new_layout` is no larger than `old_layout`.
    /// let ptr = unsafe { System.shrink(ptr.cast(), old_layout, new_layout) }
    ///     .expect("shrink failed");
    ///
    /// // The contents that fit in the new layout are preserved.
    /// // SAFETY: the first two `u32`s were written above and `shrink` kept them.
    /// assert_eq!(unsafe { ptr.cast::<[u32; 2]>().read() }, [7, 8]);
    ///
    /// // SAFETY: `ptr` was allocated in `System` with `new_layout`.
    /// unsafe { System.deallocate(ptr.cast(), new_layout) };
    /// ```
    ///
    /// [*fit*]: #memory-fitting
    /// [*ownership*]: #memory-ownership
    /// [`handle_alloc_error`]: ../../alloc/alloc/fn.handle_alloc_error.html
    #[stable(feature = "allocator_api", since = "1.100.0")]
    unsafe fn shrink(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        debug_assert!(
            new_layout.size() <= old_layout.size(),
            "`new_layout.size()` must be smaller than or equal to `old_layout.size()`"
        );

        let new_ptr = self.allocate(new_layout)?;

        // SAFETY: because `new_layout.size()` must be lower than or equal to
        // `old_layout.size()`, both the old and new memory block are valid for reads and
        // writes for `new_layout.size()` bytes. Because the method holds exclusive ownership
        // of both memory blocks, they cannot overlap. Thus, the call to `copy_nonoverlapping` is
        // safe. The safety contract for `dealloc` must be upheld by the caller.
        unsafe {
            ptr::copy_nonoverlapping(ptr.as_ptr(), new_ptr.as_mut_ptr(), new_layout.size());
            self.deallocate(ptr, old_layout);
        }

        Ok(new_ptr)
    }
}

/// 一种 [`Allocator`]，可以通过
/// `#[global_allocator]` 属性（贴在代码上的标记）把它注册为标准库默认使用的分配器。
///
/// 实现了这个 trait（规定类型需要提供哪些能力的约定）的类型，可以作为默认分配器，
/// 负责 `Box`、`Vec` 以及各种集合类型背后的内存分配。
/// 例如，`System` 分配器就实现了这个 trait，因此可以像下面这样
/// 明确地把它设为默认分配器：
/// ```
/// use std::alloc::System;
///
/// #[global_allocator]
/// static ALLOCATOR: System = System;
/// ```
///
/// `Global` 分配器会把所有内存分配请求都转发给
/// 用 `#[global_allocator]` 标注的那个 `static`（整个程序运行期间都存在的固定变量）。因此，`Global` 自己并不
/// 实现 `GlobalAllocator`，因为那样会导致无限递归（函数一层层不停地调用自己，永远停不下来）。
///
/// # <a id="note-to-implementors"></a>给实现者的说明
///
/// 这个 trait 的作用，是防止出现无限递归：如果默认分配器
/// 试图通过 `Global` 来分配内存
/// （也就是向它自己要内存），就会出现这种无限递归。
///
/// 什么时候应该实现这个 trait：
/// * 自定义的全局分配器（为整个程序分配和释放内存的部件），并且它只使用系统提供的内存分配
///   服务。
/// * 包装了另一个分配器的分配器，而且被包装的那个分配器实现了 `GlobalAllocator`。
///
/// 什么时候**不应该**实现这个 trait：
/// * 包装任意分配器的包装器（被包装的有可能正好是 `Global`，
///   那样就会导致无限递归）。
///
/// # <a id="safety"></a>安全要求
///
/// 实现全局分配器时，必须小心，不要一不小心写出无限
/// 递归的实现，因为 Rust 标准库里的许多功能在内部可能会分配内存。
/// 例如，在某些平台上，[`std::sync::Mutex`] 可能会分配内存，
/// 所以在全局分配器里使用它会带来很大的问题。
///
/// 因此，一般来说，应该只使用
/// [`core`] 提供的标准库功能，避免在全局分配器里使用 [`std`]。[`std`] 里有少数几个功能
/// 保证不会用 `#[global_allocator]` 来分配内存：
///
///  - [`std::thread_local`]，
///  - [`std::thread::current`]，
///  - [`std::thread::park`]，以及 [`std::thread::Thread`] 的 [`unpark`] 方法和
/// 它的 [`Clone`] 实现。
///
/// [`std`]: ../../std/index.html
/// [`std::sync::Mutex`]: ../../std/sync/struct.Mutex.html
/// [`std::thread_local`]: ../../std/macro.thread_local.html
/// [`std::thread::current`]: ../../std/thread/fn.current.html
/// [`std::thread::park`]: ../../std/thread/fn.park.html
/// [`std::thread::Thread`]: ../../std/thread/struct.Thread.html
/// [`unpark`]: ../../std/thread/struct.Thread.html#method.unpark
#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
#[expect(multiple_supertrait_upcastable)]
pub unsafe trait GlobalAllocator: StaticAllocator + Sync + 'static {}

/// 标明一个类型的 [`Clone`] 实现，就 [`Allocator`] 的等价性而言是健全的（不会破坏内存安全）。
/// 实现者必须保证：克隆之后，得到的两个分配器是等价的
/// （也就是说，用其中一个分配的内存，可以用另一个来释放）。
///
/// 这意味着，只要克隆出来的分配器还存在，只修改或丢弃（drop，销毁并清理）其中一个分配器，
/// 并不会让它分配出来的内存块的所有权被收回。
///
/// 此外，分配器在分配或释放内存时不得进行栈展开（逐层退出函数并清理）这条限制，
/// 同样适用于这里：必须保证分配器在被克隆时也不会栈展开。
///
/// 另外，实现了 `AllocatorClone` 的类型，要么必须明确地不可以复制
/// （例如包含一个 `!Copy` 类型的字段），要么复制它也必须像克隆它一样遵守分配器的
/// 等价性要求。
#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
pub unsafe trait AllocatorClone: Allocator + Clone {}

/// 标明某个分配器以及它的父类型（它能够被当作的那些上层类型）永远不会收回内存的[*所有权*][*ownership*]，除非
/// 这块内存被明确地传给了它的某个释放或重新分配内存的方法。
///
/// 即使分配器被丢弃，或者它的某个生命周期（值能够存活的那段时间）结束了，也能保证
/// 从这个分配器那里得到的内存，仍然归当前的所有者所有。
///
/// 仍然可以用等价的分配器来收回内存。
///
/// 配合 [`Pin`] 使用时，这一点是必不可少的，因为只有承诺了
/// 内存绝不会在没有运行析构函数（值被销毁时负责清理的函数）的情况下被重复使用的分配器，才可以用来支撑被固定（pin）的指针。
///
/// # <a id="safety"></a>安全要求
///
/// 实现者不得收回从这个分配器那里得到的内存块的所有权，除非
/// 这些内存块被传给了 [`Allocator`] 的某个释放或重新分配内存的方法。
///
/// 这条要求必须由实现了这个 trait（规定类型需要提供哪些能力的约定）的类型的所有实例遵守，还必须由这个类型各个父类型的*所有*实例遵守
/// （不只是通过子类型转换，也就是把它当作父类型来用，而得到的实例）。
///
/// 举例来说，假设 `A` 是一种在被丢弃时会收回内存的分配器，而且通过 `&'static A` 得到的内存块
/// 只有在显式调用释放时才会被收回，即便如此，`&'static A` 仍然*不能*实现
/// 这个 trait。这是因为：可以先用 `A` 的一个实例，通过 `&A` 来分配内存，然后
/// 丢弃 `A`，这样不用显式调用释放就能收回内存。`&A` 是 `&'static A` 的父类型，所以
/// 这就违反了“所有父类型的所有实例都要遵守”这条要求。
///
/// 这条要求非常严格，为的是防范与例如 `Pin::clone` 之间在[极端情况下的相互影响][pin-clone-issue]。
///
/// 具体来说，必须保证以下几点：
/// - 分配器的析构函数不会收回已分配的内存；
/// - 分配器不提供能用来收回已分配内存的安全 API（即使是经由 `&mut` 也不行）；
/// - 分配器的生命周期结束之后，不能让等价的分配器（例如 `&'a A` 对应的 `A`）
///   有机会收回已分配的内存；并且
/// - 以上几条对所有等价的分配器也同样成立（见 [`Allocator`] 的文档）。
///
/// 对于 `System` 或 `Global` 这样的分配器来说，这个 trait 的安全要求自然就能满足。
///
/// [`Pin`]: core::pin::Pin
/// [*ownership*]: Allocator#memory-ownership
/// [pin-clone-issue]: https://github.com/rust-lang/rust/issues/157089
#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
pub unsafe trait StaticAllocator: Allocator {}

#[stable(feature = "allocator_api", since = "1.100.0")]
#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
const unsafe impl<A> Allocator for &A
where
    A: [const] Allocator + ?Sized,
{
    #[inline]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        (**self).allocate(layout)
    }

    #[inline]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        (**self).allocate_zeroed(layout)
    }

    #[inline]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).deallocate(ptr, layout) }
    }

    #[inline]
    unsafe fn grow(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).grow(ptr, old_layout, new_layout) }
    }

    #[inline]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).grow_zeroed(ptr, old_layout, new_layout) }
    }

    #[inline]
    unsafe fn shrink(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).shrink(ptr, old_layout, new_layout) }
    }
}

#[stable(feature = "allocator_api", since = "1.100.0")]
#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
const unsafe impl<A> Allocator for &mut A
where
    A: [const] Allocator + ?Sized,
{
    #[inline]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        (**self).allocate(layout)
    }

    #[inline]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        (**self).allocate_zeroed(layout)
    }

    #[inline]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).deallocate(ptr, layout) }
    }

    #[inline]
    unsafe fn grow(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).grow(ptr, old_layout, new_layout) }
    }

    #[inline]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).grow_zeroed(ptr, old_layout, new_layout) }
    }

    #[inline]
    unsafe fn shrink(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).shrink(ptr, old_layout, new_layout) }
    }
}

/// 把工作直接交给被固定的分配器去做。要求
/// [`Pin`](core::pin::Pin) 里面的智能指针（能访问数据，还能处理额外任务的指针）是行为正常的。
///
/// 这个 trait（规定类型需要提供哪些能力的约定）的实现还不稳定，只能在 nightly（每日构建的开发版）上配合 `feature(allocator_ext)` 使用。
/// 将来它可能会被修改或删除。
// FIXME: We may want to weaken the `Allocator` bound here to some `PinnedAllocator`
// supertrait that takes `self: Pin<&Self>` in its methods. This should be non-breaking
// to do later once we have a way to add supertraits to traits after the fact
// (e.g. the `auto impl` proposal)
#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
#[unstable_feature_bound(allocator_ext)]
const unsafe impl<P> Allocator for core::pin::Pin<P>
where
    P: [const] core::ops::Deref<Target: [const] Allocator> + core::pin::PinSafePointer,
{
    #[inline]
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        (**self).allocate(layout)
    }

    #[inline]
    fn allocate_zeroed(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        (**self).allocate_zeroed(layout)
    }

    #[inline]
    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).deallocate(ptr, layout) }
    }

    #[inline]
    unsafe fn grow(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).grow(ptr, old_layout, new_layout) }
    }

    #[inline]
    unsafe fn grow_zeroed(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).grow_zeroed(ptr, old_layout, new_layout) }
    }

    #[inline]
    unsafe fn shrink(
        &self,
        ptr: NonNull<u8>,
        old_layout: Layout,
        new_layout: Layout,
    ) -> Result<NonNull<[u8]>, AllocError> {
        // SAFETY: the safety contract must be upheld by the caller
        unsafe { (**self).shrink(ptr, old_layout, new_layout) }
    }
}

/// 这个 trait（规定类型需要提供哪些能力的约定）的实现还不稳定，只能在 nightly（每日构建的开发版）上配合 `feature(allocator_ext)` 使用。
#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
#[unstable_feature_bound(allocator_ext)]
impl<P> AllocatorNightly for core::pin::Pin<P> where
    P: core::ops::Deref<Target: Allocator> + core::pin::PinSafePointer
{
}

#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
unsafe impl<A: Allocator + ?Sized> AllocatorClone for &A {}

// If an allocator is `StaticAllocator` all equivalent allocators must also uphold
// its semantics, and references are equivalent to the allocator they reference.
#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
unsafe impl<A: StaticAllocator + ?Sized> StaticAllocator for &A {}

#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
unsafe impl<A: StaticAllocator + ?Sized> StaticAllocator for &mut A {}

// FIXME: The safety requirements for `PinSafePointer` are not strict enough to
// ensure correctness of this impl, due to the "all instances of all supertypes"
// requirement of `StaticAllocator` (though no implementors of `PinSafePointer`
// currently violate this).
// The impl is mainly a reservation, because `Pin` is `#[fundamental]`.
#[unstable(feature = "internal_reserve_pin_static_allocator", issue = "none")]
#[unstable_feature_bound(internal_reserve_pin_static_allocator, allocator_ext)]
#[doc(hidden)]
unsafe impl<P> StaticAllocator for core::pin::Pin<P> where
    P: core::ops::Deref<Target: StaticAllocator> + core::pin::PinSafePointer
{
}

/// 用于分配器的标记 trait（没有任何方法，只是给类型贴个标签），在稳定版里只有 `Global` 实现了它。
///
/// 启用 `feature(allocator_ext)` 之后，标准库（std）里的全部分配器都会实现这个 trait，
/// 任何显式实现它的下游分配器（使用这个库的外部代码里的分配器）也会实现。
///
/// 每当一个函数构造出的类型带有
/// `#[unstable] A: Allocator = Global` 参数，而这个函数可能在
/// `A != Global` 的情况下被调用，就会把这个 trait 用作约束（对泛型参数提出的条件）。
///
/// 这样做是为了防止稳定版代码构造出 `Arc<T, NotGlobal>` 这样的东西，例如
/// 通过 `From<Box<T, A>> for Arc<T, A>` 这个实现来构造。
///
/// 注意，这个 trait 将来*一定*会被删除，不过
/// 下游分配器（使用这个库的外部代码里的分配器）仍然可以放心地在 nightly 上实现它，
/// 好让它们的分配器能够用上所有不稳定的分配器 API。
#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
pub trait AllocatorNightly: Allocator {}

/// 这个 trait（规定类型需要提供哪些能力的约定）的实现还不稳定，只能在 nightly（每日构建的开发版）上配合 `feature(allocator_ext)` 使用。
#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
#[unstable_feature_bound(allocator_ext)]
impl<A: Allocator + ?Sized> AllocatorNightly for &A {}

/// 这个 trait（规定类型需要提供哪些能力的约定）的实现还不稳定，只能在 nightly（每日构建的开发版）上配合 `feature(allocator_ext)` 使用。
#[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
#[unstable_feature_bound(allocator_ext)]
impl<A: Allocator + ?Sized> AllocatorNightly for &mut A {}
