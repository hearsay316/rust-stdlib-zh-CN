//! 一种连续的、可以增长的数组类型，它的内容存放在堆（按需申请内存的区域）里，
//! 写作 `Vec<T>`。
//!
//! 向量支持 *O*(1)（用时固定，不随元素个数变化）的按下标（位置编号）访问；在末尾 push（添加）元素均摊（把偶尔较慢的一次分摊到很多次操作上再平均）下来是 *O*(1)，
//! 从末尾 pop（取出）元素也是 *O*(1)。
//!
//! 向量保证自己分配的内存绝不会超过 `isize::MAX` 字节。
//!
//! # <a id="examples"></a>示例
//!
//! 可以显式地创建一个 [`Vec`]，用的就是 [`Vec::new`]：
//!
//! ```
//! let v: Vec<i32> = Vec::new();
//! ```
//!
//! ……或者使用 [`vec!`] 宏（在编译时展开成代码的写法）来创建：
//!
//! ```
//! let v: Vec<i32> = vec![];
//!
//! let v = vec![1, 2, 3, 4, 5];
//!
//! let v = vec![0; 10]; // ten zeroes
//! ```
//!
//! 可以用 [`push`] 把值添加到向量的末尾（向量会按需要随之
//! 变大）：
//!
//! ```
//! let mut v = vec![1, 2];
//!
//! v.push(3);
//! ```
//!
//! 取出（pop）值的做法也基本一样：
//!
//! ```
//! let mut v = vec![1, 2];
//!
//! let two = v.pop();
//! ```
//!
//! 向量也支持下标访问（通过 [`Index`] 和 [`IndexMut`] 这两个 trait，也就是规定类型要提供哪些能力的约定）：
//!
//! ```
//! let mut v = vec![1, 2, 3];
//! let three = v[2];
//! v[1] = v[1] + 5;
//! ```
//!
//! # <a id="memory-layout"></a>内存布局
//!
//! 从概念上讲，一个 [`Vec`] 由下面几部分组成：指向已分配内存起点的裸指针（不带普通引用的安全保证的指针）`ptr`、
//! 长度 `len`、容量 `cap`，以及一个分配器（申请和归还内存的部件）`alloc`。
//! 虽然具体有哪些字段、字段按什么顺序排列都没有明确规定，但可以用下面这些方法把 [`Vec`] 拆成
//! 上面这几部分，或者从这几部分还原出它：[`Vec::into_raw_parts_with_allocator`]、[`Vec::from_raw_parts_in`]、
//! [`Vec::into_raw_parts`] 和 [`Vec::from_raw_parts`]，以及它们基于 [`NonNull`] 的
//! 版本。
//!
//! [`Vec`] 的各个部分必须满足下面这些不变量（任何时候都必须成立的规则）：
//!
//! * 如果 [`size_of::<T>()`](size_of) 和 `cap` 都不为零，那么：
//!   - `ptr` 必须指向用 `alloc` 分配出来的一块内存的起点；这块内存由向量接管
//!     所有权（也就是说，向量负责管理它）。
//!   - [`Layout::array::<T>(cap)`] 必须 [*fit*]（放得下）`ptr` 所指的那块内存。具体来说，
//!     * `T` 的对齐要求必须和分配 `ptr` 时所用的 [`Layout`] 相同，并且
//!     * `size_of::<T>() * cap` 必须不小于分配 `ptr` 时所用的 [`Layout`] 的大小，
//!       并且不大于分配器返回的那块内存的大小。
//!   - `size_of::<T>() * cap` 最大不能超过 [`isize::MAX`]。
//!     请看 [`pointer::offset`] 的安全说明。
//! * 如果 [`size_of::<T>()`](size_of) 或 `cap` 为零，那么 `ptr` 可以是任意一个对齐满足要求、且不为空的指针。
//!
//!   注意：[`Vec`] 的析构函数（销毁值时负责清理的函数）不会把 `ptr` 交给分配器去释放，
//!   在这种（大小为零的）情况下就是如此。因此，这里用一个从分配器那里得来的指针是不明智的，因为
//!   多申请的那部分内存最后可能会泄漏（一直得不到释放）。请改用 [`ptr::dangling`]。
//! * 下面这些条件必须始终满足：
//!   - `len` 必须小于或等于 `cap`。
//!   - 从 `ptr` 开始，至少有 `len` 个类型为 `T` 的有效值，它们一个接一个地连续排布，
//!     （就像数组那样）。这些值被视为归 [`Vec`] 所有。
//!
//! 用满足这些不变量的各个部分来创建 [`Vec`]，是健全的（不会造成未定义行为，也就是结果无法预料的情况）。
//!
//! 反过来，`ptr` 背后的那块内存如果是从 [`Vec::as_mut_ptr`] 或
//! 类似 [`Vec::into_raw_parts_with_allocator`] 的方法得到的，就可以被释放：
//! 释放时使用分配器，布局（Layout，描述一块内存的大小和对齐方式的信息）为 [`Layout::array::<T>(cap)`]，前提是
//! [`size_of::<T>()`](size_of) 或 `cap` 不为零。
//! 如果想自动处理分配大小为零的情况，
//! 推荐使用 [`Vec::from_raw_parts_in`]，而不是自己手动
//! 释放内存。
//!
//! [*fit*]: crate::alloc::Allocator#memory-fitting
//! [`allocate`]: crate::alloc::Allocator::allocate
//! [`push`]: Vec::push
//! [`ptr::NonNull::dangling`]: NonNull::dangling
//! [`Layout`]: crate::alloc::Layout
//! [`Layout::array::<T>(cap)`]: crate::alloc::Layout::array

#![stable(feature = "rust1", since = "1.0.0")]

#[cfg(not(no_global_oom_handling))]
use core::clone::TrivialClone;
use core::cmp::Ordering;
use core::hash::{Hash, Hasher};
#[cfg(not(no_global_oom_handling))]
use core::iter;
use core::marker::{Destruct, Freeze, PhantomData};
use core::mem::{self, Assume, ManuallyDrop, MaybeUninit, SizedTypeProperties, TransmuteFrom};
use core::ops::{self, Index, IndexMut, Range, RangeBounds};
use core::ptr::{self, NonNull};
use core::slice::{self, SliceIndex};
use core::{cmp, fmt, hint, intrinsics, ub_checks};

#[stable(feature = "extract_if", since = "1.87.0")]
pub use self::extract_if::ExtractIf;
use crate::alloc::{Allocator, AllocatorNightly, Global};
use crate::borrow::{Cow, ToOwned};
use crate::boxed::Box;
use crate::collections::TryReserveError;
use crate::collections::retain::retain_raw;
use crate::raw_vec::RawVec;

mod extract_if;

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "vec_splice", since = "1.21.0")]
pub use self::splice::Splice;

#[cfg(not(no_global_oom_handling))]
mod splice;

#[stable(feature = "drain", since = "1.6.0")]
pub use self::drain::Drain;

mod drain;

#[cfg(not(no_global_oom_handling))]
mod cow;

#[cfg(not(no_global_oom_handling))]
pub(crate) use self::in_place_collect::AsVecIntoIter;
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::into_iter::IntoIter;

mod into_iter;

#[cfg(not(no_global_oom_handling))]
use self::is_zero::IsZero;

#[cfg(not(no_global_oom_handling))]
mod is_zero;

#[cfg(not(no_global_oom_handling))]
mod in_place_collect;

mod partial_eq;

#[unstable(feature = "vec_peek_mut", issue = "122742")]
pub use self::peek_mut::PeekMut;

mod peek_mut;

#[cfg(not(no_global_oom_handling))]
use self::spec_from_elem::SpecFromElem;

#[cfg(not(no_global_oom_handling))]
mod spec_from_elem;

#[cfg(not(no_global_oom_handling))]
use self::set_len_on_drop::SetLenOnDrop;

#[cfg(not(no_global_oom_handling))]
mod set_len_on_drop;

#[cfg(not(no_global_oom_handling))]
use self::in_place_drop::{InPlaceDrop, InPlaceDstDataSrcBufDrop};

#[cfg(not(no_global_oom_handling))]
mod in_place_drop;

#[cfg(not(no_global_oom_handling))]
use self::spec_from_iter_nested::SpecFromIterNested;

#[cfg(not(no_global_oom_handling))]
mod spec_from_iter_nested;

#[cfg(not(no_global_oom_handling))]
use self::spec_from_iter::SpecFromIter;

#[cfg(not(no_global_oom_handling))]
mod spec_from_iter;

#[cfg(not(no_global_oom_handling))]
use self::spec_extend::SpecExtend;

#[cfg(not(no_global_oom_handling))]
mod spec_extend;

#[cfg(not(no_global_oom_handling))]
use self::spec_extend_with::SpecExtendWith;

#[cfg(not(no_global_oom_handling))]
mod spec_extend_with;

#[cfg(all(target_arch = "aarch64", target_feature = "sve"))]
mod sve_retain;

/// 一种连续的、可以增长的数组类型，写作 `Vec<T>`，是“vector（向量）”的缩写。
///
/// # <a id="examples"></a>示例
///
/// ```
/// let mut vec = Vec::new();
/// vec.push(1);
/// vec.push(2);
///
/// assert_eq!(vec.len(), 2);
/// assert_eq!(vec[0], 1);
///
/// assert_eq!(vec.pop(), Some(2));
/// assert_eq!(vec.len(), 1);
///
/// vec[0] = 7;
/// assert_eq!(vec[0], 7);
///
/// vec.extend([1, 2, 3]);
///
/// for x in &vec {
///     println!("{x}");
/// }
/// assert_eq!(vec, [7, 1, 2, 3]);
/// ```
///
/// 为了方便初始化，还提供了 [`vec!`] 宏：
///
/// ```
/// let mut vec1 = vec![1, 2, 3];
/// vec1.push(4);
/// let vec2 = Vec::from([1, 2, 3, 4]);
/// assert_eq!(vec1, vec2);
/// ```
///
/// 它还可以用给定的值来初始化 `Vec<T>` 的每一个元素。
/// 这可能比把分配内存和初始化分成两步来做更有效率，
/// 尤其是在初始化一个全为零的向量时：
///
/// ```
/// let vec = vec![0; 5];
/// assert_eq!(vec, [0, 0, 0, 0, 0]);
///
/// // The following is equivalent, but potentially slower:
/// let mut vec = Vec::with_capacity(5);
/// vec.resize(5, 0);
/// assert_eq!(vec, [0, 0, 0, 0, 0]);
/// ```
///
/// 想了解更多信息，请看
/// [容量与重新分配](#capacity-and-reallocation)一节。
///
/// 把 `Vec<T>` 当作高效的栈（只能从同一端放入和取出元素的数据结构）来使用：
///
/// ```
/// let mut stack = Vec::new();
///
/// stack.push(1);
/// stack.push(2);
/// stack.push(3);
///
/// while let Some(top) = stack.pop() {
///     // Prints 3, 2, 1
///     println!("{top}");
/// }
/// ```
///
/// # <a id="indexing"></a>下标访问
///
/// `Vec` 类型允许按下标访问值，因为它实现了
/// [`Index`] trait（规定类型需提供哪些能力的约定）。看一个例子会更清楚：
///
/// ```
/// let v = vec![0, 2, 4, 6];
/// println!("{}", v[1]); // it will display '2'
/// ```
///
/// 不过要小心：如果你试图访问 `Vec` 里并不存在的下标，
/// 程序就会 panic（异常中断）！你不能这样做：
///
/// ```should_panic
/// let v = vec![0, 2, 4, 6];
/// println!("{}", v[6]); // it will panic!
/// ```
///
/// 如果想检查下标是否有效，可以用 [`get`] 和 [`get_mut`]，它们能判断下标是否落在
/// `Vec` 的范围之内。
///
/// # <a id="slicing"></a>切片
///
/// `Vec` 可以是可变的。而切片（连续的一段数据）则是只读的对象。
/// 要得到一个[切片][prim@slice]，使用 [`&`]。例如：
///
/// ```
/// fn read_slice(slice: &[usize]) {
///     // ...
/// }
///
/// let v = vec![0, 1];
/// read_slice(&v);
///
/// // ... and that's all!
/// // you can also do it like this:
/// let u: &[usize] = &v;
/// // or like this:
/// let u: &[_] = &v;
/// ```
///
/// 在 Rust 中，如果只是想提供只读访问，更常见的做法是传递切片，而不是传递向量。同样的道理也适用于
/// [`String`] 和
/// [`&str`]。
///
/// # <a id="capacity-and-reallocation"></a>容量与重新分配
///
/// 向量的容量（capacity）指的是已经分配好、留给以后添加到向量里的
/// 元素使用的空间大小。不要把它和向量的
/// *长度*（length）混为一谈，长度指定的是
/// 向量里实际元素的个数。如果向量的长度超过了它的容量，它的容量
/// 会自动增加，但它的元素将不得不
/// 重新分配（搬到新申请的内存里）。
///
/// 举个例子：一个容量为 10、长度为 0 的向量就是一个空向量，
/// 还留有可以再放 10 个元素的空间。往这个
/// 向量里推入（push）10 个或更少的元素，不会改变它的容量，也不会引起重新分配。不过，
/// 如果向量的长度增加到了 11，它就必须重新分配，而重新分配
/// 可能很慢。因此，只要有可能，就推荐使用 [`Vec::with_capacity`]，
/// 提前说明这个向量预计会变得多大。
///
/// # <a id="guarantees"></a>保证
///
/// 下面的内容应当看作
/// [内存布局](self#memory-layout)一节的补充说明来读。
///
/// 由于 `Vec` 是极其基础的类型，它对自己的设计给出了很多
/// 保证。这些保证确保了它在一般情况下的开销尽可能地低，并且
/// 能够用一些底层的原始方式被正确地操作，也就是
/// 由 unsafe（不安全）代码来操作。
///
/// 一个容量为 4、含有元素 `'a'` 和 `'b'` 的向量，可以
/// 画成下面这样。上面那部分是 `Vec` 结构体，它包含一个
/// 指向堆（按需申请内存的区域）上那块已分配内存起点的指针，以及长度和容量。
/// 下面那部分是堆上的那块已分配内存，是一段连续的内存块。
///
/// ```text
///             ptr      len  capacity
///        +--------+--------+--------+
///        | 0x0123 |      2 |      4 |
///        +--------+--------+--------+
///             |
///             v
/// Heap   +--------+--------+--------+--------+
///        |    'a' |    'b' | uninit | uninit |
///        +--------+--------+--------+--------+
/// ```
///
/// - **uninit** 表示尚未初始化的内存，参见 [`MaybeUninit`]。
/// - 注意：ABI（二进制接口，即编译后的代码在内存里怎样排布、怎样互相配合的约定）并不稳定，`Vec` 也不对自己的内存
///   布局（包括字段的顺序）作任何保证。
///
/// `Vec` 永远不会做“小优化”（也就是当元素很少时，把元素直接
/// 存在栈上，即函数内部自动管理的那块内存里），原因有两个：
///
/// * 那会让 unsafe 代码更难正确地操作
///   `Vec`。那样的话，`Vec` 哪怕只是被移动一下，里面内容所在的地址也会变，不再稳定，
///   而且要判断一个 `Vec` 是否
///   真的分到了内存也会变得更困难。
///
/// * 那会让一般情况变慢，因为每次访问都要
///   多做一次分支判断（多检查一个条件）。
///
/// `Vec` 永远不会自动缩小自己占用的内存，即使它已经完全空了。
/// 这样就确保了不会发生没必要的内存分配或释放。把一个 `Vec` 清空，
/// 再把它重新填到同样的 [`len`]，应该完全不需要
/// 调用分配器。如果你想释放用不着的内存，请使用
/// [`shrink_to_fit`] 或 [`shrink_to`]。
///
/// 只要报告出来的容量足够，[`push`] 和 [`insert`] 就绝不会（重新）分配内存。
/// 够用。但如果执行 [`push`] 和 [`insert`] 时有
/// <code>[len] == [capacity]</code>，它们就*一定*会（重新）分配内存。也就是说，报告出来的容量是完全
/// 准确的，可以放心信赖。只要愿意，甚至可以用它来手动释放
/// `Vec` 分配的内存。批量插入的方法*可能*会重新分配内存，
/// 即使并没有必要。
///
/// `Vec` 不保证在装满后重新分配内存时采用某种特定的增长策略（每次扩容时把容量扩大多少），
/// 在调用 [`reserve`] 时也不保证。目前的策略很基本，
/// 而且以后也许会改用不是固定倍数的增长方式。不过无论
/// 用的是哪种策略，都当然会保证 [`push`] 均摊下来是 *O*(1)。
///
/// 为了尊重程序员的意图，有一点是有保证的：
/// `vec![e_1, e_2, ..., e_n]`、`vec![x; n]` 以及 [`Vec::with_capacity(n)`] 得到的 `Vec`，
/// 都会向分配器申请恰好够放 `n` 个元素的大小的内存，
/// 而不是别的大小（比如向上取整到最近的 2 的幂的大小）。
/// 分配器返回的内存至少有所申请的那么大，但也可能更大。
///
/// 有保证的是，[`Vec::capacity`] 方法返回的值至少是你请求的容量，
/// 并且不超过实际分配到的容量。
///
/// [`Vec::shrink_to_fit`] 方法会尝试丢掉分配器多给 `Vec` 的那部分容量。
/// 如果 <code>[len] == [capacity]</code>，那么一个 `Vec<T>` 可以转换成
/// [`Box<[T]>`][owned slice]（装在盒子里的切片），也可以从它转换回来，期间不会重新分配内存，也不会移动元素。
/// `Vec` 在实现常见的转换时，会尽可能合理地利用这一事实，
/// 比如 [`into_boxed_slice`]。
///
/// `Vec` 不会特意去覆盖从它里面移除的数据，
/// 但也不会特意保留这些数据。它那些尚未初始化的内存相当于
/// 草稿纸，它想怎么用就怎么用。它一般只会
/// 采用效率最高或者实现起来最简单的做法。不要指望
/// 被移除的数据会出于安全目的而被擦除。即使你 drop（丢弃）了一个 `Vec`，它的
/// 缓冲区（存放元素的那块内存）也可能只是被另一次内存分配直接拿去重用。即使你先把 `Vec` 的内存
/// 全部写成零，这件事也未必真的会发生，因为优化器（编译器里负责让程序跑得更快的部分）并不认为
/// 这种写入是必须保留下来的副作用。不过有一种情况我们
/// 保证不会被破坏：用 `unsafe` 代码往多余的容量里写入数据，
/// 然后把长度相应地调大，这种做法永远是合法的。
///
/// 目前，`Vec` 不保证元素被 drop（丢弃）的顺序。
/// 这个顺序以前变过，以后还可能再变。
///
/// [`get`]: slice::get
/// [`get_mut`]: slice::get_mut
/// [`String`]: crate::string::String
/// [`&str`]: type@str
/// [`shrink_to_fit`]: Vec::shrink_to_fit
/// [`shrink_to`]: Vec::shrink_to
/// [capacity]: Vec::capacity
/// [`capacity`]: Vec::capacity
/// [`Vec::capacity`]: Vec::capacity
/// [size_of::\<T>]: size_of
/// [len]: Vec::len
/// [`len`]: Vec::len
/// [`push`]: Vec::push
/// [`insert`]: Vec::insert
/// [`reserve`]: Vec::reserve
/// [`Vec::with_capacity(n)`]: Vec::with_capacity
/// [`MaybeUninit`]: core::mem::MaybeUninit
/// [owned slice]: Box
/// [`into_boxed_slice`]: Vec::into_boxed_slice
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "Vec"]
#[rustc_insignificant_dtor]
#[doc(alias = "list")]
#[doc(alias = "vector")]
pub struct Vec<T, #[stable(feature = "allocator_api", since = "1.100.0")] A: Allocator = Global> {
    buf: RawVec<T, A>,
    len: usize,
}

////////////////////////////////////////////////////////////////////////////////
// Inherent methods
////////////////////////////////////////////////////////////////////////////////

impl<T> Vec<T> {
    /// 构造一个新的、空的 `Vec<T>`。
    ///
    /// 在往里面推入（push）元素之前，这个向量不会分配内存。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # #![allow(unused_mut)]
    /// let mut vec: Vec<i32> = Vec::new();
    /// ```
    #[inline]
    #[rustc_const_stable(feature = "const_vec_new", since = "1.39.0")]
    #[rustc_diagnostic_item = "vec_new"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub const fn new() -> Self {
        Vec { buf: RawVec::new(), len: 0 }
    }

    /// 构造一个新的、空的 `Vec<T>`，它的容量至少是指定的大小。
    ///
    /// 这个向量不重新分配内存就能放下至少 `capacity` 个元素。
    /// 这个方法允许分配的内存比实际需要的更多，能放下的元素多于
    /// `capacity` 个。如果 `capacity` 为零，向量[不会分配内存][will not allocate]。
    ///
    /// 有一点很重要，要注意：虽然返回的向量具有所指定的最小
    /// *容量*（capacity），但向量的*长度*（length）会是零。关于
    /// 长度和容量有什么区别，讲解请看
    /// *[容量与重新分配][Capacity and reallocation]*。
    ///
    /// 如果确切知道一个 `Vec` 实际分配到的容量很重要，
    /// 就一定要在创建之后调用 [`capacity`] 方法。
    ///
    /// 对于 `T` 是零大小类型（ZST，不占内存的类型）的 `Vec<T>`，这个向量
    /// [不会分配内存][will not allocate]，并且容量永远是 `usize::MAX`。
    ///
    /// [Capacity and reallocation]: #capacity-and-reallocation
    /// [`capacity`]: Vec::capacity
    /// [will not allocate]: self#memory-layout
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新容量超过 `isize::MAX` *字节*，就会 panic（异常中断）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = Vec::with_capacity(10);
    ///
    /// // The vector contains no items, even though it has capacity for more
    /// assert_eq!(vec.len(), 0);
    /// assert!(vec.capacity() >= 10);
    ///
    /// // These are all done without reallocating...
    /// for i in 0..10 {
    ///     vec.push(i);
    /// }
    /// assert_eq!(vec.len(), 10);
    /// assert!(vec.capacity() >= 10);
    ///
    /// // ...but this may make the vector reallocate
    /// vec.push(11);
    /// assert_eq!(vec.len(), 11);
    /// assert!(vec.capacity() >= 11);
    ///
    /// // A vector of a zero-sized type will always over-allocate, since no
    /// // allocation is necessary
    /// let vec_units = Vec::<()>::with_capacity(10);
    /// assert_eq!(vec_units.capacity(), usize::MAX);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[rustc_diagnostic_item = "vec_with_capacity"]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    pub const fn with_capacity(capacity: usize) -> Self {
        Self::with_capacity_in(capacity, Global)
    }

    /// 构造一个新的、空的 `Vec<T>`，它的容量至少是指定的大小。
    ///
    /// 这个向量不重新分配内存就能放下至少 `capacity` 个元素。
    /// 这个方法允许分配的内存比实际需要的更多，能放下的元素多于
    /// `capacity` 个。如果 `capacity` 为零，向量[不会分配内存][will not allocate]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果容量超过 `isize::MAX` *字节*，
    /// 或者分配器报告内存分配失败，就返回一个错误。
    ///
    /// [will not allocate]: self#memory-layout
    #[inline]
    #[unstable(feature = "try_with_capacity", issue = "91913")]
    pub fn try_with_capacity(capacity: usize) -> Result<Self, TryReserveError> {
        Self::try_with_capacity_in(capacity, Global)
    }

    /// 直接用一个指针、一个长度和一个容量来创建 `Vec<T>`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这几个部分必须满足[内存布局][memory layout]一节中描述的那些不变量，
    /// 使用的分配器是 [`Global`]。
    ///
    /// 违反这些条件可能引发问题，比如破坏分配器
    /// 内部的数据结构。举个例子：通常这样做**不**安全——用一个指向 C 语言
    /// `char` 数组的指针来构建 `Vec<u8>`，这个数组的长度是
    /// `size_t`；只有当这个数组最初是由
    /// `Vec` 或 `String` 分配的，这样做才是安全的。
    /// 同样，从一个 `Vec<u16>` 和它的长度来构建这样的向量也不安全，因为
    /// 分配器在意对齐方式，而这两个类型的
    /// 对齐值不同。这块缓冲区当初是按对齐值 2（对应 `u16`）分配的，但把它
    /// 转成 `Vec<u8>` 之后，释放它时按的却是对齐值 1。要避开
    /// 这些问题，通常更好的做法是做类型转换（casting/transmuting）时改用
    /// [`slice::from_raw_parts`]。
    ///
    /// `ptr` 的所有权（由谁负责管理它）实际上转交给了这个
    /// `Vec<T>`，之后它可以随意释放、重新分配这块内存，或者改动
    /// 指针所指内存里的内容。一定要确保，调用这个
    /// 函数之后，不再有别的地方使用这个
    /// 指针。
    ///
    /// [`String`]: crate::string::String
    /// [memory layout]: self#memory-layout
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ptr;
    ///
    /// let v = vec![1, 2, 3];
    ///
    /// // Deconstruct the vector into parts.
    /// let (p, len, cap) = v.into_raw_parts();
    ///
    /// unsafe {
    ///     // Overwrite memory with 4, 5, 6
    ///     for i in 0..len {
    ///         ptr::write(p.add(i), 4 + i);
    ///     }
    ///
    ///     // Put everything back together into a Vec
    ///     let rebuilt = Vec::from_raw_parts(p, len, cap);
    ///     assert_eq!(rebuilt, [4, 5, 6]);
    /// }
    /// ```
    ///
    /// 使用在别处分配的内存：
    ///
    /// ```rust
    /// use std::alloc::{alloc, Layout};
    ///
    /// fn main() {
    ///     let layout = Layout::array::<u32>(16).expect("16 u32s take 64 bytes, so it shouldn't overflow");
    ///
    ///     let vec = unsafe {
    ///         let mem = alloc(layout).cast::<u32>();
    ///         if mem.is_null() {
    ///             return;
    ///         }
    ///
    ///         mem.write(1_000_000);
    ///
    ///         Vec::from_raw_parts(mem, 1, 16)
    ///     };
    ///
    ///     assert_eq!(vec, &[1_000_000]);
    ///     assert_eq!(vec.capacity(), 16);
    /// }
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    pub const unsafe fn from_raw_parts(ptr: *mut T, length: usize, capacity: usize) -> Self {
        // SAFETY: Upheld by caller.
        unsafe { Self::from_raw_parts_in(ptr, length, capacity, Global) }
    }

    #[doc(alias = "from_non_null_parts")]
    /// 直接用一个 `NonNull` 指针（保证不是空地址的指针）、一个长度和一个容量，创建 `Vec<T>`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这几部分必须满足 [内存布局][memory layout] 一节里描述的不变量（任何时候都必须成立的规则），
    /// 并且使用分配器 [`Global`]。
    ///
    /// 违反这些条件可能带来麻烦，比如破坏分配器内部的
    /// 数据结构。举个例子：通常**并不**安全的做法是
    /// 用一个指向 C 语言 `char` 数组的指针来构造 `Vec<u8>`，数组长度的类型是
    /// `size_t`；只有当这个数组最初是由
    /// `Vec` 或 `String` 分配的，这样做才安全。
    /// 同样，用一个 `Vec<u16>` 和它的长度来构造这样的向量也不安全，因为
    /// 分配器在意对齐值（它规定内存起始地址必须是几的倍数），而这两种类型的
    /// 对齐值不同。这块缓冲区当初是按对齐值 2（对应 `u16`）分配的，但把它
    /// 转成 `Vec<u8>` 之后，释放它时按的却是对齐值 1。要避开
    /// 这些问题，通常更好的做法是做类型转换（casting/transmuting）时改用
    /// [`NonNull::slice_from_raw_parts`]。
    ///
    /// `ptr` 的所有权实际上转交给了这个
    /// `Vec<T>`，之后它可以随意释放、重新分配这块内存，或者改动
    /// 指针所指内存里的内容。一定要确保，调用这个
    /// 函数之后，不再有别的地方使用这个
    /// 指针。
    ///
    /// [`String`]: crate::string::String
    /// [memory layout]: self#memory-layout
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = vec![1, 2, 3];
    ///
    /// // Deconstruct the vector into parts.
    /// let (p, len, cap) = v.into_parts();
    ///
    /// unsafe {
    ///     // Overwrite memory with 4, 5, 6
    ///     for i in 0..len {
    ///         p.add(i).write(4 + i);
    ///     }
    ///
    ///     // Put everything back together into a Vec
    ///     let rebuilt = Vec::from_parts(p, len, cap);
    ///     assert_eq!(rebuilt, [4, 5, 6]);
    /// }
    /// ```
    ///
    /// 使用在别处分配的内存：
    ///
    /// ```rust
    /// use std::alloc::{alloc, Layout};
    /// use std::ptr::NonNull;
    ///
    /// fn main() {
    ///     let layout = Layout::array::<u32>(16).expect("16 u32s take 64 bytes, so it shouldn't overflow");
    ///
    ///     let vec = unsafe {
    ///         let Some(mem) = NonNull::new(alloc(layout).cast::<u32>()) else {
    ///             return;
    ///         };
    ///
    ///         mem.write(1_000_000);
    ///
    ///         Vec::from_parts(mem, 1, 16)
    ///     };
    ///
    ///     assert_eq!(vec, &[1_000_000]);
    ///     assert_eq!(vec.capacity(), 16);
    /// }
    /// ```
    #[inline]
    #[stable(feature = "box_vec_non_null", since = "1.99.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    pub const unsafe fn from_parts(ptr: NonNull<T>, length: usize, capacity: usize) -> Self {
        // SAFETY: Upheld by caller.
        unsafe { Self::from_parts_in(ptr, length, capacity, Global) }
    }

    /// 创建一个 `Vec<T>`，它的每个元素都是调用 `f` 得到的，
    /// 调用时传入的是该元素的下标，并且是沿着 `Vec<T>` 从前往后依次生成的。
    ///
    /// 这基本上等同于下面这种写法：
    ///
    /// ```text
    /// vec![f(0), f(1), f(2), …, f(length - 2), f(length - 1)]
    /// ```
    /// 它和 `(0..i).map(f)` 类似，只不过针对的是 `Vec<T>`，而不是迭代器（用来逐个取值的工具）。
    ///
    /// 如果 `length == 0`，它会生成一个空的 `Vec<T>`，而且完全不会调用 `f`。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```rust
    /// let vec = Vec::from_fn(5, |i| i);
    ///
    /// // indexes are:  0  1  2  3  4
    /// assert_eq!(vec, [0, 1, 2, 3, 4]);
    ///
    /// let vec2 = Vec::from_fn(8, |i| i * 2);
    ///
    /// // indexes are:   0  1  2  3  4  5   6   7
    /// assert_eq!(vec2, [0, 2, 4, 6, 8, 10, 12, 14]);
    ///
    /// let bool_vec = Vec::from_fn(5, |i| i % 2 == 0);
    ///
    /// // indexes are:       0     1      2     3      4
    /// assert_eq!(bool_vec, [true, false, true, false, true]);
    /// ```
    ///
    /// 这个 `Vec<T>` 是按下标从小到大的顺序生成的，从最前面开始，
    /// 一直到最后面，所以你可以使用带有可变状态的闭包（能记住并修改自己内部数据的函数）：
    /// ```
    /// let mut state = 1;
    /// let a = Vec::from_fn(6, |_| { let x = state; state *= 2; x });
    ///
    /// assert_eq!(a, [1, 2, 4, 8, 16, 32]);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "vec_from_fn", since = "1.100.0")]
    pub fn from_fn<F>(length: usize, f: F) -> Self
    where
        F: FnMut(usize) -> T,
    {
        (0..length).map(f).collect()
    }

    /// 把一个 `Vec<T>` 拆成它的原始组成部分：`(pointer, length, capacity)`。
    ///
    /// 它返回指向底层数据的裸指针（没有引用那样的安全保证的指针）、向量的
    /// 长度（以元素个数计），以及数据的已分配
    /// 容量（以元素个数计）。这几个值，和传给
    /// [`from_raw_parts`] 的参数相同，顺序也相同。
    ///
    /// 调用这个函数后，要由调用者负责管理
    /// 这个 `Vec` 原先管理的内存。最常见的做法是：
    /// 把裸指针、长度和容量重新变回一个
    /// `Vec`，用的是 [`from_raw_parts`] 函数；更一般地讲，
    /// 如果 `T` 的大小不为零，并且容量也不为零，那么可以使用
    /// 任何会调用 [`dealloc`] 的方法，只要传给它的布局（描述内存大小和对齐要求的信息）是
    /// `Layout::array::<T>(capacity)`；如果 `T` 是零大小类型（不占内存的类型），或者
    /// 容量是零，那就什么都不用做。
    ///
    /// [`from_raw_parts`]: Vec::from_raw_parts
    /// [`dealloc`]: crate::alloc::GlobalAlloc::dealloc
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v: Vec<i32> = vec![-1, 0, 1];
    ///
    /// let (ptr, len, cap) = v.into_raw_parts();
    ///
    /// let rebuilt = unsafe {
    ///     // We can now make changes to the components, such as
    ///     // transmuting the raw pointer to a compatible type.
    ///     let ptr = ptr as *mut u32;
    ///
    ///     Vec::from_raw_parts(ptr, len, cap)
    /// };
    /// assert_eq!(rebuilt, [4294967295, 0, 1]);
    /// ```
    #[must_use = "losing the pointer will leak memory"]
    #[stable(feature = "vec_into_raw_parts", since = "1.93.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    pub const fn into_raw_parts(self) -> (*mut T, usize, usize) {
        let mut me = ManuallyDrop::new(self);
        (me.as_mut_ptr(), me.len(), me.capacity())
    }

    #[doc(alias = "into_non_null_parts")]
    /// 把一个 `Vec<T>` 拆成它的原始组成部分：`(NonNull pointer, length, capacity)`。
    ///
    /// 它返回指向底层数据的 `NonNull` 指针、向量的
    /// 长度（以元素个数计），以及数据的已分配
    /// 容量（以元素个数计）。这几个值，和传给
    /// [`from_parts`] 的参数相同，顺序也相同。
    ///
    /// 调用这个函数后，要由调用者负责管理
    /// 这个 `Vec` 原先管理的内存。要做到这一点，唯一的办法是
    /// 把 `NonNull` 指针、长度和容量重新变回
    /// 一个 `Vec`，用的是 [`from_parts`] 函数，这样
    /// 析构函数才能完成清理工作。
    ///
    /// [`from_parts`]: Vec::from_parts
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v: Vec<i32> = vec![-1, 0, 1];
    ///
    /// let (ptr, len, cap) = v.into_parts();
    ///
    /// let rebuilt = unsafe {
    ///     // We can now make changes to the components, such as
    ///     // transmuting the raw pointer to a compatible type.
    ///     let ptr = ptr.cast::<u32>();
    ///
    ///     Vec::from_parts(ptr, len, cap)
    /// };
    /// assert_eq!(rebuilt, [4294967295, 0, 1]);
    /// ```
    #[must_use = "losing the pointer will leak memory"]
    #[stable(feature = "box_vec_non_null", since = "1.99.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    pub const fn into_parts(self) -> (NonNull<T>, usize, usize) {
        let (ptr, len, capacity) = self.into_raw_parts();
        // SAFETY: A `Vec` always has a non-null pointer.
        (unsafe { NonNull::new_unchecked(ptr) }, len, capacity)
    }

    /// 驻留（intern，把数据固定存放到只读内存里）这个 `Vec<T>`，让底层内存变成只读。这个方法
    /// 应该在编译期（把代码变成程序的时候）调用。（如果在运行期，也就是程序正在运行的时候调用，它什么也不做）
    ///
    /// 如果 `Vec` 用到的内存需要出现在常量的最终
    /// 值里，就必须调用这个方法。
    #[unstable(feature = "const_heap", issue = "79597")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    pub const fn const_make_global(mut self) -> &'static [T]
    where
        T: Freeze,
    {
        // `const_make_global` requires the pointer to point to the beginning of a heap allocation,
        // which is not the case when `self.capacity()` is 0, or if `T::IS_ZST`,
        // which is why we instead return a new slice in this case.
        if self.capacity() == 0 || T::IS_ZST {
            let me = ManuallyDrop::new(self);
            // ignore-tidy-undocumented-unsafe
            unsafe { slice::from_raw_parts(NonNull::<T>::dangling().as_ptr(), me.len) }
        } else {
            // ignore-tidy-undocumented-unsafe
            unsafe { core::intrinsics::const_make_global(self.as_mut_ptr().cast()) };
            let me = ManuallyDrop::new(self);
            // ignore-tidy-undocumented-unsafe
            unsafe { slice::from_raw_parts(me.as_ptr(), me.len) }
        }
    }
}

#[cfg(not(no_global_oom_handling))]
#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
#[rustfmt::skip] // FIXME(fee1-dead): temporary measure before rustfmt is bumped
const impl<T, A: [const] Allocator + [const] Destruct> Vec<T, A> {
    /// 构造一个新的、空的 `Vec<T, A>`，容量至少为指定的值，
    /// 并且使用传入的分配器。
    ///
    /// 不重新分配内存的话，这个向量也至少能装下 `capacity` 个元素。
    /// 这个方法允许分配能装下更多元素的空间，也就是能装下的元素个数多于
    /// `capacity`。如果 `capacity` 是零，这个向量[不会分配内存][will not allocate]。
    ///
    /// 有一点很重要：虽然返回的向量具有指定的最小
    /// *容量*，但它的*长度*是零。关于
    /// 长度和容量有什么区别，请看
    /// *[容量与重新分配][Capacity and reallocation]*。
    ///
    /// 如果需要准确知道一个 `Vec` 实际分配到的容量，
    /// 那么构造之后一定要用 [`capacity`] 方法来查看。
    ///
    /// 对于 `T` 是零大小类型的 `Vec<T, A>`，这个向量
    /// [不会分配内存][will not allocate]，并且它的容量永远会是 `usize::MAX`。
    ///
    /// [Capacity and reallocation]: #capacity-and-reallocation
    /// [`capacity`]: Vec::capacity
    /// [will not allocate]: self#memory-layout
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新容量超过 `isize::MAX` _字节_，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::alloc::System;
    ///
    /// let mut vec = Vec::with_capacity_in(10, System);
    ///
    /// // The vector contains no items, even though it has capacity for more
    /// assert_eq!(vec.len(), 0);
    /// assert!(vec.capacity() >= 10);
    ///
    /// // These are all done without reallocating...
    /// for i in 0..10 {
    ///     vec.push(i);
    /// }
    /// assert_eq!(vec.len(), 10);
    /// assert!(vec.capacity() >= 10);
    ///
    /// // ...but this may make the vector reallocate
    /// vec.push(11);
    /// assert_eq!(vec.len(), 11);
    /// assert!(vec.capacity() >= 11);
    ///
    /// // A vector of a zero-sized type will always over-allocate, since no
    /// // allocation is necessary
    /// let vec_units = Vec::<(), System>::with_capacity_in(10, System);
    /// assert_eq!(vec_units.capacity(), usize::MAX);
    /// ```
    #[inline]
    #[stable(feature = "allocator_api", since = "1.100.0")]
    pub fn with_capacity_in(capacity: usize, alloc: A) -> Self {
        Vec { buf: RawVec::with_capacity_in(capacity, alloc), len: 0 }
    }

    /// 在集合的末尾添加一个元素。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新容量超过 `isize::MAX` _字节_，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![1, 2];
    /// vec.push(3);
    /// assert_eq!(vec, [1, 2, 3]);
    /// ```
    ///
    /// # <a id="time-complexity"></a>时间复杂度
    ///
    /// 均摊下来的用时是 *O*(1)。如果推入元素后，向量的长度会超过它的
    /// 容量，那么就要花 *O*(*capacity*) 的时间，把向量的元素
    /// 复制到一块更大的内存里。这次很费时间的操作，
    /// 会被它带来的 *capacity* 次 *O*(1) 插入抵消掉。
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_confusables("push_back", "put", "append")]
    pub fn push(&mut self, value: T) {
        let _ = self.push_mut(value);
    }

    /// 在集合的末尾添加一个元素，并返回指向这个元素的引用。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新容量超过 `isize::MAX` _字节_，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![1, 2];
    /// let last = vec.push_mut(3);
    /// assert_eq!(*last, 3);
    /// assert_eq!(vec, [1, 2, 3]);
    ///
    /// let last = vec.push_mut(3);
    /// *last += 1;
    /// assert_eq!(vec, [1, 2, 3, 4]);
    /// ```
    ///
    /// # <a id="time-complexity"></a>时间复杂度
    ///
    /// 均摊下来的用时是 *O*(1)。如果推入元素后，向量的长度会超过它的
    /// 容量，那么就要花 *O*(*capacity*) 的时间，把向量的元素
    /// 复制到一块更大的内存里。这次很费时间的操作，
    /// 会被它带来的 *capacity* 次 *O*(1) 插入抵消掉。
    #[inline]
    #[stable(feature = "push_mut", since = "1.95.0")]
    #[must_use = "if you don't need a reference to the value, use `Vec::push` instead"]
    pub fn push_mut(&mut self, value: T) -> &mut T {
        // Inform codegen that the length does not change across grow_one().
        let len = self.len;
        // This will panic or abort if we would allocate > isize::MAX bytes
        // or if the length increment would overflow for zero-sized types.
        if len == self.buf.capacity() {
            self.buf.grow_one();
        }
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let end = self.as_mut_ptr().add(len);
            ptr::write(end, value);
            self.len = len + 1;
            // SAFETY: We just wrote a value to the pointer that will live the lifetime of the reference.
            &mut *end
        }
    }
}

impl<T, A: Allocator> Vec<T, A> {
    /// 构造一个新的、空的 `Vec<T, A>`。
    ///
    /// 在有元素被推入之前，这个向量不会分配内存。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::alloc::System;
    ///
    /// let vec: Vec<i32, System> = Vec::new_in(System);
    /// ```
    #[inline]
    #[stable(feature = "allocator_api", since = "1.100.0")]
    #[rustc_const_unstable(feature = "allocator_ext", issue = "163177")]
    pub const fn new_in(alloc: A) -> Self {
        Vec { buf: RawVec::new_in(alloc), len: 0 }
    }

    /// 构造一个新的、空的 `Vec<T, A>`，容量至少为指定的值，
    /// 并且使用传入的分配器。
    ///
    /// 不重新分配内存的话，这个向量也至少能装下 `capacity` 个元素。
    /// 这个方法允许分配能装下更多元素的空间，也就是能装下的元素个数多于
    /// `capacity`。如果 `capacity` 是零，这个向量[不会分配内存][will not allocate]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果容量超过 `isize::MAX` _字节_，就返回错误；
    /// 如果分配器报告分配失败，也返回错误。
    ///
    /// [will not allocate]: self#memory-layout
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    // #[unstable(feature = "try_with_capacity", issue = "91913")]
    pub fn try_with_capacity_in(capacity: usize, alloc: A) -> Result<Self, TryReserveError> {
        Ok(Vec { buf: RawVec::try_with_capacity_in(capacity, alloc)?, len: 0 })
    }

    /// 创建一个 `Vec<T, A>`，它直接来自一个指针、一个长度、一个容量，
    /// 以及一个分配器。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这几部分必须满足 [内存布局][memory layout] 一节里描述的不变量。
    ///
    /// 违反这些条件可能带来麻烦，比如破坏分配器内部的
    /// 数据结构。举个例子：通常**并不**安全的做法是
    /// 用一个指向 C 语言 `char` 数组的指针来构造 `Vec<u8>`，数组长度的类型是 `size_t`。
    /// 同样，用一个 `Vec<u16>` 和它的长度来构造这样的向量也不安全，因为
    /// 分配器在意对齐值，而这两种类型的
    /// 对齐值不同。这块缓冲区当初是按对齐值 2（对应 `u16`）分配的，但把它
    /// 转成 `Vec<u8>` 之后，释放它时按的却是对齐值 1。
    ///
    /// `ptr` 的所有权实际上转交给了这个
    /// `Vec<T>`，之后它可以随意释放、重新分配这块内存，或者改动
    /// 指针所指内存里的内容。一定要确保，调用这个
    /// 函数之后，不再有别的地方使用这个
    /// 指针。
    ///
    /// [`String`]: crate::string::String
    /// [`allocate`]: crate::alloc::Allocator::allocate
    /// [memory layout]: self#memory-layout
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::alloc::System;
    ///
    /// use std::ptr;
    ///
    /// let mut v = Vec::with_capacity_in(3, System);
    /// v.push(1);
    /// v.push(2);
    /// v.push(3);
    ///
    /// // Deconstruct the vector into parts.
    /// let (p, len, cap, alloc) = v.into_raw_parts_with_allocator();
    ///
    /// unsafe {
    ///     // Overwrite memory with 4, 5, 6
    ///     for i in 0..len {
    ///         ptr::write(p.add(i), 4 + i);
    ///     }
    ///
    ///     // Put everything back together into a Vec
    ///     let rebuilt = Vec::from_raw_parts_in(p, len, cap, alloc.clone());
    ///     assert_eq!(rebuilt, [4, 5, 6]);
    /// }
    /// ```
    ///
    /// 使用在别处分配的内存：
    ///
    /// ```rust
    /// use std::alloc::{AllocError, Allocator, Global, Layout};
    ///
    /// fn main() {
    ///     let layout = Layout::array::<u32>(16).expect("16 u32s take 64 bytes, so it shouldn't overflow");
    ///
    ///     let vec = unsafe {
    ///         let mem = match Global.allocate(layout) {
    ///             Ok(mem) => mem.cast::<u32>().as_ptr(),
    ///             Err(AllocError) => return,
    ///         };
    ///
    ///         mem.write(1_000_000);
    ///
    ///         Vec::from_raw_parts_in(mem, 1, 16, Global)
    ///     };
    ///
    ///     assert_eq!(vec, &[1_000_000]);
    ///     assert_eq!(vec.capacity(), 16);
    /// }
    /// ```
    #[inline]
    #[stable(feature = "allocator_api", since = "1.100.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    pub const unsafe fn from_raw_parts_in(
        ptr: *mut T,
        length: usize,
        capacity: usize,
        alloc: A,
    ) -> Self {
        ub_checks::assert_unsafe_precondition!(
            check_library_ub,
            "Vec::from_raw_parts_in requires that length <= capacity",
            (length: usize = length, capacity: usize = capacity) => length <= capacity
        );
        // SAFETY: Upheld by caller.
        unsafe { Vec { buf: RawVec::from_raw_parts_in(ptr, capacity, alloc), len: length } }
    }

    #[doc(alias = "from_non_null_parts_in")]
    /// 创建一个 `Vec<T, A>`，它直接来自一个 `NonNull` 指针、一个长度、一个容量，
    /// 以及一个分配器。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这几部分必须满足 [内存布局][memory layout] 一节里描述的不变量。
    ///
    /// 违反这些条件可能带来麻烦，比如破坏分配器内部的
    /// 数据结构。举个例子：通常**并不**安全的做法是
    /// 用一个指向 C 语言 `char` 数组的指针来构造 `Vec<u8>`，数组长度的类型是 `size_t`。
    /// 同样，用一个 `Vec<u16>` 和它的长度来构造这样的向量也不安全，因为
    /// 分配器在意对齐值，而这两种类型的
    /// 对齐值不同。这块缓冲区当初是按对齐值 2（对应 `u16`）分配的，但把它
    /// 转成 `Vec<u8>` 之后，释放它时按的却是对齐值 1。
    ///
    /// `ptr` 的所有权实际上转交给了这个
    /// `Vec<T>`，之后它可以随意释放、重新分配这块内存，或者改动
    /// 指针所指内存里的内容。一定要确保，调用这个
    /// 函数之后，不再有别的地方使用这个
    /// 指针。
    ///
    /// [`String`]: crate::string::String
    /// [`dealloc`]: crate::alloc::GlobalAlloc::dealloc
    /// [memory layout]: self#memory-layout
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::alloc::System;
    ///
    /// let mut v = Vec::with_capacity_in(3, System);
    /// v.push(1);
    /// v.push(2);
    /// v.push(3);
    ///
    /// // Deconstruct the vector into parts.
    /// let (p, len, cap, alloc) = v.into_parts_with_allocator();
    ///
    /// unsafe {
    ///     // Overwrite memory with 4, 5, 6
    ///     for i in 0..len {
    ///         p.add(i).write(4 + i);
    ///     }
    ///
    ///     // Put everything back together into a Vec
    ///     let rebuilt = Vec::from_parts_in(p, len, cap, alloc.clone());
    ///     assert_eq!(rebuilt, [4, 5, 6]);
    /// }
    /// ```
    ///
    /// 使用在别处分配的内存：
    ///
    /// ```rust
    /// use std::alloc::{AllocError, Allocator, Global, Layout};
    ///
    /// fn main() {
    ///     let layout = Layout::array::<u32>(16).expect("16 u32s take 64 bytes, so it shouldn't overflow");
    ///
    ///     let vec = unsafe {
    ///         let mem = match Global.allocate(layout) {
    ///             Ok(mem) => mem.cast::<u32>(),
    ///             Err(AllocError) => return,
    ///         };
    ///
    ///         mem.write(1_000_000);
    ///
    ///         Vec::from_parts_in(mem, 1, 16, Global)
    ///     };
    ///
    ///     assert_eq!(vec, &[1_000_000]);
    ///     assert_eq!(vec.capacity(), 16);
    /// }
    /// ```
    #[inline]
    #[stable(feature = "allocator_api", since = "1.100.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    pub const unsafe fn from_parts_in(
        ptr: NonNull<T>,
        length: usize,
        capacity: usize,
        alloc: A,
    ) -> Self {
        ub_checks::assert_unsafe_precondition!(
            check_library_ub,
            "Vec::from_parts_in requires that length <= capacity",
            (length: usize = length, capacity: usize = capacity) => length <= capacity
        );
        // SAFETY: Upheld by caller.
        unsafe { Vec { buf: RawVec::from_nonnull_in(ptr, capacity, alloc), len: length } }
    }

    /// 把一个 `Vec<T>` 拆成它的原始组成部分：`(pointer, length, capacity, allocator)`。
    ///
    /// 它返回指向底层数据的裸指针、向量的长度（以元素个数计）、
    /// 数据的已分配容量（以元素个数计），以及分配器。这些值
    /// 和传给 [`from_raw_parts_in`] 的参数相同，顺序也相同。
    ///
    /// 调用这个函数后，要由调用者负责管理
    /// 这个 `Vec` 原先管理的内存。要做到这一点，唯一的办法是
    /// 把裸指针、长度和容量重新变回
    /// 一个 `Vec`，用的是 [`from_raw_parts_in`] 函数，这样
    /// 析构函数才能完成清理工作。
    ///
    /// [`from_raw_parts_in`]: Vec::from_raw_parts_in
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::alloc::System;
    ///
    /// let mut v: Vec<i32, System> = Vec::new_in(System);
    /// v.push(-1);
    /// v.push(0);
    /// v.push(1);
    ///
    /// let (ptr, len, cap, alloc) = v.into_raw_parts_with_allocator();
    ///
    /// let rebuilt = unsafe {
    ///     // We can now make changes to the components, such as
    ///     // transmuting the raw pointer to a compatible type.
    ///     let ptr = ptr as *mut u32;
    ///
    ///     Vec::from_raw_parts_in(ptr, len, cap, alloc)
    /// };
    /// assert_eq!(rebuilt, [4294967295, 0, 1]);
    /// ```
    #[must_use = "losing the pointer will leak memory"]
    #[stable(feature = "allocator_api", since = "1.100.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    pub const fn into_raw_parts_with_allocator(self) -> (*mut T, usize, usize, A) {
        let mut me = ManuallyDrop::new(self);
        let len = me.len();
        let capacity = me.capacity();
        let ptr = me.as_mut_ptr();
        // ignore-tidy-undocumented-unsafe
        let alloc = unsafe { ptr::read(me.allocator()) };
        (ptr, len, capacity, alloc)
    }

    #[doc(alias = "into_non_null_parts_with_alloc")]
    /// 把一个 `Vec<T>` 拆成它的原始组成部分：`(NonNull pointer, length, capacity, allocator)`。
    ///
    /// 它返回指向底层数据的 `NonNull` 指针、向量的长度（以元素个数计）、
    /// 数据的已分配容量（以元素个数计），以及分配器。这些值
    /// 和传给 [`from_parts_in`] 的参数相同，顺序也相同。
    ///
    /// 调用这个函数后，要由调用者负责管理
    /// 这个 `Vec` 原先管理的内存。要做到这一点，唯一的办法是
    /// 把 `NonNull` 指针、长度和容量重新变回
    /// 一个 `Vec`，用的是 [`from_parts_in`] 函数，这样
    /// 析构函数才能完成清理工作。
    ///
    /// [`from_parts_in`]: Vec::from_parts_in
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::alloc::System;
    ///
    /// let mut v: Vec<i32, System> = Vec::new_in(System);
    /// v.push(-1);
    /// v.push(0);
    /// v.push(1);
    ///
    /// let (ptr, len, cap, alloc) = v.into_parts_with_allocator();
    ///
    /// let rebuilt = unsafe {
    ///     // We can now make changes to the components, such as
    ///     // transmuting the raw pointer to a compatible type.
    ///     let ptr = ptr.cast::<u32>();
    ///
    ///     Vec::from_parts_in(ptr, len, cap, alloc)
    /// };
    /// assert_eq!(rebuilt, [4294967295, 0, 1]);
    /// ```
    #[must_use = "losing the pointer will leak memory"]
    #[stable(feature = "allocator_api", since = "1.100.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    pub const fn into_parts_with_allocator(self) -> (NonNull<T>, usize, usize, A) {
        let (ptr, len, capacity, alloc) = self.into_raw_parts_with_allocator();
        // SAFETY: A `Vec` always has a non-null pointer.
        (unsafe { NonNull::new_unchecked(ptr) }, len, capacity, alloc)
    }

    /// 返回在不重新分配内存的前提下，这个向量总共能装下的
    /// 元素个数。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec: Vec<i32> = Vec::with_capacity(10);
    /// vec.push(42);
    /// assert!(vec.capacity() >= 10);
    /// ```
    ///
    /// 元素是零大小类型的向量，它的容量永远会是 usize::MAX：
    ///
    /// ```
    /// #[derive(Clone)]
    /// struct ZeroSized;
    ///
    /// fn main() {
    ///     assert_eq!(std::mem::size_of::<ZeroSized>(), 0);
    ///     let v = vec![ZeroSized; 0];
    ///     assert_eq!(v.capacity(), usize::MAX);
    /// }
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    pub const fn capacity(&self) -> usize {
        self.buf.capacity()
    }

    /// 预留容量，至少能再放下 `additional` 个元素，供插入到
    /// 给定的 `Vec<T>` 里。这个集合可能会多预留一些空间，
    /// 以尽量避免频繁地重新分配内存。调用 `reserve` 之后，
    /// 容量会大于或等于 `self.len() + additional`。
    /// 如果容量已经足够，就什么也不做。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新容量超过 `isize::MAX` _字节_，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![1];
    /// vec.reserve(10);
    /// assert!(vec.capacity() >= 11);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "vec_reserve"]
    pub fn reserve(&mut self, additional: usize) {
        self.buf.reserve(self.len, additional);
    }

    /// 预留最少的容量，至少能再放下 `additional` 个元素，供插入到
    /// 给定的 `Vec<T>` 里。和 [`reserve`] 不同，它不会
    /// 为了提前避免频繁分配内存而特意多分配空间。
    /// 调用 `reserve_exact` 之后，容量会大于或等于
    /// `self.len() + additional`。如果容量已经足够，
    /// 就什么也不做。
    ///
    /// 注意，分配器给这个集合的空间可能比它申请的要多。
    /// 因此，不能指望容量恰好是最小值。
    /// 如果以后还会插入元素，请优先用 [`reserve`]。
    ///
    /// [`reserve`]: Vec::reserve
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新容量超过 `isize::MAX` _字节_，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![1];
    /// vec.reserve_exact(10);
    /// assert!(vec.capacity() >= 11);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn reserve_exact(&mut self, additional: usize) {
        self.buf.reserve_exact(self.len, additional);
    }

    /// 尝试预留容量，至少能再放下 `additional` 个元素，供插入到
    /// 给定的 `Vec<T>` 里。这个集合可能会多预留一些空间，以尽量避免
    /// 频繁地重新分配内存。调用 `try_reserve` 之后，容量会
    /// 大于或等于 `self.len() + additional`，前提是它返回
    /// `Ok(())`。如果容量已经足够，就什么也不做。即使出现错误，这个方法
    /// 也会保留原有的内容。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果容量溢出（超出了能表示的最大值），或者分配器报告失败，那么会返回一个
    /// 错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::TryReserveError;
    ///
    /// fn process_data(data: &[u32]) -> Result<Vec<u32>, TryReserveError> {
    ///     let mut output = Vec::new();
    ///
    ///     // Pre-reserve the memory, exiting if we can't
    ///     output.try_reserve(data.len())?;
    ///
    ///     // Now we know this can't OOM in the middle of our complex work
    ///     output.extend(data.iter().map(|&val| {
    ///         val * 2 + 5 // very complicated
    ///     }));
    ///
    ///     Ok(output)
    /// }
    /// # process_data(&[1, 2, 3]).expect("this test needs 12 bytes, so it shouldn't fail");
    /// ```
    #[stable(feature = "try_reserve", since = "1.57.0")]
    pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
        self.buf.try_reserve(self.len, additional)
    }

    /// 尝试预留最少的容量，至少能再放下 `additional`
    /// 个元素，供插入到给定的 `Vec<T>` 里。和 [`try_reserve`] 不同，它不会
    /// 为了提前避免频繁分配内存而特意多分配空间。
    /// 调用 `try_reserve_exact` 之后，容量
    /// 会大于或等于 `self.len() + additional`，前提是它返回 `Ok(())`。
    /// 如果容量已经足够，就什么也不做。
    ///
    /// 注意，分配器给这个集合的空间可能比它申请的要多。
    /// 因此，不能指望容量恰好是最小值。
    /// 如果以后还会插入元素，请优先用 [`try_reserve`]。
    ///
    /// [`try_reserve`]: Vec::try_reserve
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果容量溢出，或者分配器报告失败，那么会返回一个
    /// 错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::TryReserveError;
    ///
    /// fn process_data(data: &[u32]) -> Result<Vec<u32>, TryReserveError> {
    ///     let mut output = Vec::new();
    ///
    ///     // Pre-reserve the memory, exiting if we can't
    ///     output.try_reserve_exact(data.len())?;
    ///
    ///     // Now we know this can't OOM in the middle of our complex work
    ///     output.extend(data.iter().map(|&val| {
    ///         val * 2 + 5 // very complicated
    ///     }));
    ///
    ///     Ok(output)
    /// }
    /// # process_data(&[1, 2, 3]).expect("this test needs 12 bytes, so it shouldn't fail");
    /// ```
    #[stable(feature = "try_reserve", since = "1.57.0")]
    pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
        self.buf.try_reserve_exact(self.len, additional)
    }

    /// 尽可能地缩小向量的容量。
    ///
    /// 当 `vec.len() == vec.capacity()` 时，已分配的内存保持不变。否则，
    /// 这个方法的行为取决于分配器：它可能就地把向量缩小（内存位置不变），也可能
    /// 重新分配内存。得到的向量可能仍然有一些多余的容量，就像
    /// 使用 [`with_capacity`] 时那样。更多细节请看 [`Allocator::shrink`]。
    ///
    /// [`with_capacity`]: Vec::with_capacity
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = Vec::with_capacity(10);
    /// vec.extend([1, 2, 3]);
    /// assert!(vec.capacity() >= 10);
    /// vec.shrink_to_fit();
    /// assert!(vec.capacity() >= 3);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn shrink_to_fit(&mut self) {
        // The capacity is never less than the length, and there's nothing to do when
        // they are equal, so we can avoid the panic case in `RawVec::shrink_to_fit`
        // by only calling it with a greater capacity.
        if self.capacity() > self.len {
            self.buf.shrink_to_fit(self.len);
        }
    }

    /// 按给定的下限缩小向量的容量。
    ///
    /// 缩小后，容量仍然至少和下面两者一样大：向量的长度
    /// 以及传入的值。
    ///
    /// 如果当前容量已经小于这个下限，就什么也不做。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = Vec::with_capacity(10);
    /// vec.extend([1, 2, 3]);
    /// assert!(vec.capacity() >= 10);
    /// vec.shrink_to(4);
    /// assert!(vec.capacity() >= 4);
    /// vec.shrink_to(0);
    /// assert!(vec.capacity() >= 3);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "shrink_to", since = "1.56.0")]
    pub fn shrink_to(&mut self, min_capacity: usize) {
        if self.capacity() > min_capacity {
            self.buf.shrink_to_fit(cmp::max(self.len, min_capacity));
        }
    }

    /// 尝试尽可能地缩小向量的容量
    ///
    /// 这个方法的行为取决于分配器：它可能就地把向量缩小，也可能
    /// 重新分配内存。得到的向量可能仍然有一些多余的容量，就像
    /// 使用 [`with_capacity`] 时那样。更多细节请看 [`Allocator::shrink`]。
    ///
    /// [`with_capacity`]: Vec::with_capacity
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果分配器（负责申请和释放内存的部件）没能缩小已分配的内存，这个函数会返回错误，
    /// 不过此后的向量仍然可以安全使用，只是容量保持不变。
    /// 详见 [`Allocator::shrink`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(vec_fallible_shrink)]
    ///
    /// let mut vec = Vec::with_capacity(10);
    /// vec.extend([1, 2, 3]);
    /// assert!(vec.capacity() >= 10);
    /// vec.try_shrink_to_fit().expect("for this test, shrink shouldn't fail");
    /// assert!(vec.capacity() >= 3);
    /// ```
    #[unstable(feature = "vec_fallible_shrink", issue = "152350")]
    #[inline]
    pub fn try_shrink_to_fit(&mut self) -> Result<(), TryReserveError> {
        if self.capacity() > self.len { self.buf.try_shrink_to_fit(self.len) } else { Ok(()) }
    }

    /// 缩小向量的容量，但不会小于给定的下限。
    ///
    /// 缩小之后，容量仍然不会小于向量的长度，
    /// 也不会小于你给出的值。
    ///
    /// 如果当前容量已经小于这个下限，这个方法什么也不做。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果分配器（负责申请和释放内存的部件）没能缩小已分配的内存，这个函数会返回错误，
    /// 不过此后的向量仍然可以安全使用，只是容量保持不变。
    /// 详见 [`Allocator::shrink`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(vec_fallible_shrink)]
    ///
    /// let mut vec = Vec::with_capacity(10);
    /// vec.extend([1, 2, 3]);
    /// assert!(vec.capacity() >= 10);
    /// vec.try_shrink_to(4).expect("for this test, shrink shouldn't fail");
    /// assert!(vec.capacity() >= 4);
    /// vec.try_shrink_to(0).expect("this is a no-op and thus the allocator isn't involved.");
    /// assert!(vec.capacity() >= 3);
    /// ```
    #[unstable(feature = "vec_fallible_shrink", issue = "152350")]
    #[inline]
    pub fn try_shrink_to(&mut self, min_capacity: usize) -> Result<(), TryReserveError> {
        if self.capacity() > min_capacity {
            self.buf.try_shrink_to_fit(cmp::max(self.len, min_capacity))
        } else {
            Ok(())
        }
    }

    /// 把向量转换成装箱的切片（boxed slice，也就是由 Box 持有、放在堆上的切片）。
    ///
    /// 如果 `vec.len() == vec.capacity()`，这个转换会直接在原来的内存上完成。
    ///
    /// 在转换之前，这个方法会先按需要调整向量的内存分配，
    /// 这样一来，只要背后确实分配过内存，返回的切片的布局（数据在内存里的排列方式）
    /// 就[*正好适合*][*fits*]这块内存。因此，释放内存时不再需要靠向量原来的容量
    /// 来确定一个适合释放的布局。
    ///
    /// [*fits*]: crate::alloc::Allocator#memory-fitting
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = vec![1, 2, 3];
    ///
    /// let slice = v.into_boxed_slice();
    /// ```
    ///
    /// 向量多余的容量不会被保留：
    ///
    /// ```
    /// let mut vec = Vec::with_capacity(10);
    /// vec.extend([1, 2, 3]);
    ///
    /// assert!(vec.capacity() >= 10);
    /// let slice = vec.into_boxed_slice();
    /// assert_eq!(slice.into_vec().capacity(), 3);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn into_boxed_slice(mut self) -> Box<[T], A> {
        self.shrink_to_fit();
        let me = ManuallyDrop::new(self);
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let buf = ptr::read(&me.buf);
            let len = me.len();
            buf.into_box(len).assume_init()
        }
    }

    /// 把 Vec 转换成装箱的数组。这个转换会丢弃所有多余的容量，
    /// 如果有的话；参见 [`Vec::into_boxed_slice`]。
    /// 如果你只是想要一个指向数组的引用，请用 [`as_array`](https://doc.rust-lang.org/stable/std/primitive.slice.html#method.as_array)。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果 [`Vec::len`] 不等于 `N`，会把原来的 `Vec<T>` 放在 `Err` 变体（表示出错的那一种结果）里返回。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(alloc_slice_into_array)]
    /// let vec: Vec<i32> = vec![1, 2, 3];
    /// let box_array: Box<[i32; 3]> = vec.clone().into_array().unwrap();
    /// let not_enough_elements: Result<Box<[i32; 4]>, Vec<i32>> = vec.into_array::<4>();
    /// assert_eq!(not_enough_elements, Err(vec![1, 2, 3]));
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "alloc_slice_into_array", issue = "148082")]
    pub fn into_array<const N: usize>(self) -> Result<Box<[T; N], A>, Self> {
        if self.len() == N {
            // SAFETY: `Box::into_array` is guaranteed to return `Ok` if the
            // length of the slice is equal to `N`.
            // `self.into_boxed_slice().len()` is equal to `self.len()`,
            // which we just checked.
            Ok(unsafe { self.into_boxed_slice().into_array().unwrap_unchecked() })
        } else {
            Err(self)
        }
    }

    /// 把向量截短：只保留前 `len` 个元素，其余的
    /// 元素都会被丢弃（drop）。
    ///
    /// 如果 `len` 大于或等于向量当前的长度，这个方法
    /// 不会有任何效果。
    ///
    /// [`drain`] 方法可以用来达到和 `truncate` 一样的效果，不过多出来的那些
    /// 元素会被返回，而不是被丢弃。
    ///
    /// 注意，这个方法不会影响向量已经分配到的
    /// 容量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 把一个有五个元素的向量截短到两个元素：
    ///
    /// ```
    /// let mut vec = vec![1, 2, 3, 4, 5];
    /// vec.truncate(2);
    /// assert_eq!(vec, [1, 2]);
    /// ```
    ///
    /// 当 `len` 大于或等于向量当前的长度时，
    /// 不会发生截短：
    ///
    /// ```
    /// let mut vec = vec![1, 2, 3];
    /// vec.truncate(8);
    /// assert_eq!(vec, [1, 2, 3]);
    /// ```
    ///
    /// 当 `len == 0` 时截短，等同于调用 [`clear`]
    /// 方法。
    ///
    /// ```
    /// let mut vec = vec![1, 2, 3];
    /// vec.truncate(0);
    /// assert_eq!(vec, []);
    /// ```
    ///
    /// [`clear`]: Vec::clear
    /// [`drain`]: Vec::drain
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn truncate(&mut self, len: usize) {
        // SAFETY: `BufWriter::flush_buf` assumes that this will not
        // de-initialize any elements of the spare capacity.

        // This is safe because:
        //
        // * the slice passed to `drop_in_place` is valid; the `len >= self.len`
        //   case avoids creating an invalid slice, and
        // * the `len` of the vector is shrunk before calling `drop_in_place`,
        //   such that no value will be dropped twice in case `drop_in_place`
        //   were to panic once (if it panics twice, the program aborts).
        unsafe {
            if len >= self.len {
                return;
            }
            let remaining_len = self.len - len;
            let s = self.as_mut_ptr().add(len).cast_slice(remaining_len);
            self.len = len;
            ptr::drop_in_place(s);
        }
    }

    /// 提取一个包含整个向量的切片。
    ///
    /// 等同于 `&s[..]`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::io::{self, Write};
    /// let buffer = vec![1, 2, 3, 5, 8];
    /// io::sink().write(buffer.as_slice()).unwrap();
    /// ```
    #[inline]
    #[stable(feature = "vec_as_slice", since = "1.7.0")]
    #[rustc_diagnostic_item = "vec_as_slice"]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    pub const fn as_slice(&self) -> &[T] {
        // SAFETY: `slice::from_raw_parts` requires pointee is a contiguous, aligned buffer of size
        // `len` containing properly-initialized `T`s. Data must not be mutated for the returned
        // lifetime. Further, `len * size_of::<T>` <= `isize::MAX`, and allocation does not
        // "wrap" through overflowing memory addresses.
        //
        // * Vec API guarantees that self.buf:
        //      * contains only properly-initialized items within 0..len
        //      * is aligned, contiguous, and valid for `len` reads
        //      * obeys size and address-wrapping constraints
        //
        // * We only construct `&mut` references to `self.buf` through `&mut self` methods; borrow-
        //   check ensures that it is not possible to mutably alias `self.buf` within the
        //   returned lifetime.
        unsafe {
            // normally this would use `slice::from_raw_parts`, but it's
            // instantiated often enough that avoiding the UB check is worth it
            &*core::intrinsics::aggregate_raw_ptr::<*const [T], _, _>(self.as_ptr(), self.len)
        }
    }

    /// 提取一个包含整个向量的可变切片。
    ///
    /// 等同于 `&mut s[..]`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::io::{self, Read};
    /// let mut buffer = vec![0; 3];
    /// io::repeat(0b101).read_exact(buffer.as_mut_slice()).unwrap();
    /// ```
    #[inline]
    #[stable(feature = "vec_as_slice", since = "1.7.0")]
    #[rustc_diagnostic_item = "vec_as_mut_slice"]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    pub const fn as_mut_slice(&mut self) -> &mut [T] {
        // SAFETY: `BufWriter::flush_buf` assumes that this will not
        // de-initialize any elements of the spare capacity.

        // SAFETY: `slice::from_raw_parts_mut` requires pointee is a contiguous, aligned buffer of
        // size `len` containing properly-initialized `T`s. Data must not be accessed through any
        // other pointer for the returned lifetime. Further, `len * size_of::<T>` <=
        // `isize::MAX` and allocation does not "wrap" through overflowing memory addresses.
        //
        // * Vec API guarantees that self.buf:
        //      * contains only properly-initialized items within 0..len
        //      * is aligned, contiguous, and valid for `len` reads
        //      * obeys size and address-wrapping constraints
        //
        // * We only construct references to `self.buf` through `&self` and `&mut self` methods;
        //   borrow-check ensures that it is not possible to construct a reference to `self.buf`
        //   within the returned lifetime.
        unsafe {
            // normally this would use `slice::from_raw_parts_mut`, but it's
            // instantiated often enough that avoiding the UB check is worth it
            &mut *core::intrinsics::aggregate_raw_ptr::<*mut [T], _, _>(self.as_mut_ptr(), self.len)
        }
    }

    /// 返回一个指向向量缓冲区（存放元素的那块内存）的裸指针（raw pointer，直接表示内存地址、不受安全检查保护的指针）；如果向量
    /// [没有分配过内存][didn't allocate]，则返回一个悬垂（不指向任何有效内存）的裸指针，这种指针只在读取零长度数据时有效。
    ///
    /// 调用者必须保证向量的存活时间比这个函数返回的指针
    /// 更长，否则这个指针最后会变成悬垂指针。
    /// 修改向量可能会导致它的缓冲区被重新分配，
    /// 这也会让所有指向它的指针失效。
    ///
    /// 调用者还必须保证：这个指针直接指向的内存（不包括顺着它再指到的其他内存），
    /// 从来不会通过这个指针、或者任何由它派生出来的指针被写入（在 `UnsafeCell` 里面除外）。
    /// 如果你需要修改切片里的内容，请用 [`as_mut_ptr`]。
    ///
    /// 这个方法保证：就别名模型（aliasing model，规定指针和引用可以怎样重叠使用的规则）而言，它
    /// 不会实际生成一个指向底层切片的引用，因此返回的指针
    /// 和 [`as_ptr`]、[`as_mut_ptr`]
    /// 以及 [`as_non_null`] 的其他调用混在一起使用时，仍然有效。
    /// 注意，如果调用了其他会实际生成可变引用的方法——不管引用的是整个切片，
    /// 还是你打算通过这个指针访问的某个特定元素，
    /// 或者往这些元素里写入数据，都仍然可能让这个指针失效。
    /// 怎样利用这项保证，请看下面的第二个示例。
    ///
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = vec![1, 2, 4];
    /// let x_ptr = x.as_ptr();
    ///
    /// unsafe {
    ///     for i in 0..x.len() {
    ///         assert_eq!(*x_ptr.add(i), 1 << i);
    ///     }
    /// }
    /// ```
    ///
    /// 多亏了上面关于别名的保证，下面这段代码是合法的：
    ///
    /// ```rust
    /// unsafe {
    ///     let mut v = vec![0, 1, 2];
    ///     let ptr1 = v.as_ptr();
    ///     let _ = ptr1.read();
    ///     let ptr2 = v.as_mut_ptr().offset(2);
    ///     ptr2.write(2);
    ///     // Notably, the write to `ptr2` did *not* invalidate `ptr1`
    ///     // because it mutated a different element:
    ///     let _ = ptr1.read();
    /// }
    /// ```
    ///
    /// [`as_mut_ptr`]: Vec::as_mut_ptr
    /// [`as_ptr`]: Vec::as_ptr
    /// [`as_non_null`]: Vec::as_non_null
    /// [didn't allocate]: self#memory-layout
    #[stable(feature = "vec_as_ptr", since = "1.37.0")]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    #[inline]
    #[lint::as_ptr]
    #[lint::never_returns_null_ptr]
    pub const fn as_ptr(&self) -> *const T {
        // We shadow the slice method of the same name to avoid going through
        // `deref`, which creates an intermediate reference.
        self.buf.ptr()
    }

    /// 返回一个指向向量缓冲区（存放元素的那块内存）的可变裸指针；如果向量
    /// [没有分配过内存][didn't allocate]，则返回一个悬垂（不指向任何有效内存）的裸指针，这种指针只在读取零长度数据时有效。
    ///
    /// 调用者必须保证向量的存活时间比这个函数返回的指针
    /// 更长，否则这个指针最后会变成悬垂指针。
    /// 修改向量可能会导致它的缓冲区被重新分配，
    /// 这也会让所有指向它的指针失效。
    ///
    /// 这个方法保证：就别名模型（aliasing model，规定指针和引用可以怎样重叠使用的规则）而言，它
    /// 不会实际生成一个指向底层切片的引用，因此返回的指针
    /// 和 [`as_ptr`]、[`as_mut_ptr`]
    /// 以及 [`as_non_null`] 的其他调用混在一起使用时，仍然有效。
    /// 注意，如果调用了其他会实际生成引用的方法——不管引用的是整个切片，
    /// 还是你打算通过这个指针访问的某个特定元素，
    /// 都仍然可能让这个指针失效。
    /// 怎样利用这项保证，请看下面的第二个示例。
    ///
    /// 这个方法还保证：只要 `T` 不是零大小类型（占用的内存为零字节），并且容量
    /// 不为零，就可以把这个指针传给 [`dealloc`]，同时传入布局（数据在内存里的排列方式）
    /// `Layout::array::<T>(capacity)`，用它来释放背后的内存。如果你这样做了，
    /// 一定要小心，不要让这个 `Vec` 运行析构函数（值被丢弃时用来做清理的代码），因为丢弃它会导致
    /// 同一块内存被释放两次。要做到这一点，通常的做法是把 `Vec` 包在一个 [`ManuallyDrop`] 里。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // Allocate vector big enough for 4 elements.
    /// let size = 4;
    /// let mut x: Vec<i32> = Vec::with_capacity(size);
    /// let x_ptr = x.as_mut_ptr();
    ///
    /// // Initialize elements via raw pointer writes, then set length.
    /// unsafe {
    ///     for i in 0..size {
    ///         *x_ptr.add(i) = i as i32;
    ///     }
    ///     x.set_len(size);
    /// }
    /// assert_eq!(&*x, &[0, 1, 2, 3]);
    /// ```
    ///
    /// 多亏了上面关于别名的保证，下面这段代码是合法的：
    ///
    /// ```rust
    /// unsafe {
    ///     let mut v = vec![0];
    ///     let ptr1 = v.as_mut_ptr();
    ///     ptr1.write(1);
    ///     let ptr2 = v.as_mut_ptr();
    ///     ptr2.write(2);
    ///     // Notably, the write to `ptr2` did *not* invalidate `ptr1`:
    ///     ptr1.write(3);
    /// }
    /// ```
    ///
    /// 用 [`Box`]（它内部会用 [`dealloc`]）来释放一个向量：
    ///
    /// ```
    /// use std::mem::{ManuallyDrop, MaybeUninit};
    ///
    /// let mut v = ManuallyDrop::new(vec![0, 1, 2]);
    /// let ptr = v.as_mut_ptr();
    /// let capacity = v.capacity();
    /// let slice_ptr: *mut [MaybeUninit<i32>] =
    ///     std::ptr::slice_from_raw_parts_mut(ptr.cast(), capacity);
    /// drop(unsafe { Box::from_raw(slice_ptr) });
    /// ```
    ///
    /// [`as_mut_ptr`]: Vec::as_mut_ptr
    /// [`as_ptr`]: Vec::as_ptr
    /// [`as_non_null`]: Vec::as_non_null
    /// [`dealloc`]: crate::alloc::GlobalAlloc::dealloc
    /// [`ManuallyDrop`]: core::mem::ManuallyDrop
    /// [didn't allocate]: self#memory-layout
    #[stable(feature = "vec_as_ptr", since = "1.37.0")]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    #[lint::as_ptr]
    #[lint::never_returns_null_ptr]
    #[inline]
    pub const fn as_mut_ptr(&mut self) -> *mut T {
        // We shadow the slice method of the same name to avoid going through
        // `deref_mut`, which creates an intermediate reference.
        self.buf.ptr()
    }

    /// 返回一个指向向量缓冲区（存放元素的那块内存）的 `NonNull` 指针；如果向量
    /// [没有分配过内存][didn't allocate]，则返回一个悬垂（不指向任何有效内存）的 `NonNull` 指针，这种指针只在读取零长度数据时有效。
    ///
    /// 调用者必须保证向量的存活时间比这个函数返回的指针
    /// 更长，否则这个指针最后会变成悬垂指针。
    /// 修改向量可能会导致它的缓冲区被重新分配，
    /// 这也会让所有指向它的指针失效。
    ///
    /// 这个方法保证：就别名模型（aliasing model，规定指针和引用可以怎样重叠使用的规则）而言，它
    /// 不会实际生成一个指向底层切片的引用，因此返回的指针
    /// 和 [`as_ptr`]、[`as_mut_ptr`]
    /// 以及 [`as_non_null`] 的其他调用混在一起使用时，仍然有效。
    /// 注意，如果调用了其他会实际生成引用的方法——不管引用的是整个切片，
    /// 还是你打算通过这个指针访问的某个特定元素，
    /// 都仍然可能让这个指针失效。
    /// 怎样利用这项保证，请看下面的第二个示例。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(vec_as_non_null)]
    ///
    /// // Allocate vector big enough for 4 elements.
    /// let size = 4;
    /// let mut x: Vec<i32> = Vec::with_capacity(size);
    /// let x_ptr = x.as_non_null();
    ///
    /// // Initialize elements via raw pointer writes, then set length.
    /// unsafe {
    ///     for i in 0..size {
    ///         x_ptr.add(i).write(i as i32);
    ///     }
    ///     x.set_len(size);
    /// }
    /// assert_eq!(&*x, &[0, 1, 2, 3]);
    /// ```
    ///
    /// 多亏了上面关于别名的保证，下面这段代码是合法的：
    ///
    /// ```rust
    /// #![feature(vec_as_non_null)]
    ///
    /// unsafe {
    ///     let mut v = vec![0];
    ///     let ptr1 = v.as_non_null();
    ///     ptr1.write(1);
    ///     let ptr2 = v.as_non_null();
    ///     ptr2.write(2);
    ///     // Notably, the write to `ptr2` did *not* invalidate `ptr1`:
    ///     ptr1.write(3);
    /// }
    /// ```
    ///
    /// [`as_mut_ptr`]: Vec::as_mut_ptr
    /// [`as_ptr`]: Vec::as_ptr
    /// [`as_non_null`]: Vec::as_non_null
    /// [didn't allocate]: self#memory-layout
    #[unstable(feature = "vec_as_non_null", issue = "157843")]
    #[rustc_const_unstable(feature = "vec_as_non_null", issue = "157843")]
    #[lint::as_ptr]
    #[inline]
    pub const fn as_non_null(&mut self) -> NonNull<T> {
        self.buf.non_null()
    }

    /// 返回一个指向底层分配器的引用。
    #[stable(feature = "allocator_api", since = "1.100.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    #[inline]
    pub const fn allocator(&self) -> &A {
        self.buf.allocator()
    }

    /// 强制把向量的长度设为 `new_len`。
    ///
    /// 这是一个底层操作，它完全不维护这个类型平时
    /// 应当满足的不变量（必须始终成立的规则）。通常，改变向量长度的做法是
    /// 改用某种安全的操作，比如
    /// [`truncate`]、[`resize`]、[`extend`] 或 [`clear`]。
    ///
    /// [`truncate`]: Vec::truncate
    /// [`resize`]: Vec::resize
    /// [`extend`]: Extend::extend
    /// [`clear`]: Vec::clear
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// - `new_len` 必须小于或等于 [`capacity()`]。
    /// - `old_len..new_len` 范围内的元素必须已经初始化（已经放好了有效的值）。
    ///
    /// [`capacity()`]: Vec::capacity
    ///
    /// # <a id="examples"></a>示例
    ///
    /// [`spare_capacity_mut()`] 里有一个示例，示范了怎样安全地
    /// 初始化多余容量里的元素，并使用这个方法。
    ///
    /// 在向量被用作其他代码的缓冲区（临时存放数据的地方）时，`set_len()` 可能很有用，
    /// 在通过 FFI（外部函数接口，也就是和别的编程语言写的代码打交道的接口）时尤其如此：
    ///
    /// ```no_run
    /// # #![allow(dead_code)]
    /// # // This is just a minimal skeleton for the doc example;
    /// # // don't use this as a starting point for a real library.
    /// # pub struct StreamWrapper { strm: *mut std::ffi::c_void }
    /// # const Z_OK: i32 = 0;
    /// # unsafe extern "C" {
    /// #     fn deflateGetDictionary(
    /// #         strm: *mut std::ffi::c_void,
    /// #         dictionary: *mut u8,
    /// #         dictLength: *mut usize,
    /// #     ) -> i32;
    /// # }
    /// # impl StreamWrapper {
    /// pub fn get_dictionary(&self) -> Option<Vec<u8>> {
    ///     // Per the FFI method's docs, "32768 bytes is always enough".
    ///     let mut dict = Vec::with_capacity(32_768);
    ///     let mut dict_length = 0;
    ///     // SAFETY: When `deflateGetDictionary` returns `Z_OK`, it holds that:
    ///     // 1. `dict_length` elements were initialized.
    ///     // 2. `dict_length` <= the capacity (32_768)
    ///     // which makes `set_len` safe to call.
    ///     unsafe {
    ///         // Make the FFI call...
    ///         let r = deflateGetDictionary(self.strm, dict.as_mut_ptr(), &mut dict_length);
    ///         if r == Z_OK {
    ///             // ...and update the length to what was initialized.
    ///             dict.set_len(dict_length);
    ///             Some(dict)
    ///         } else {
    ///             None
    ///         }
    ///     }
    /// }
    /// # }
    /// ```
    ///
    /// 虽然下面这个示例在内存安全上是正确的，但它存在内存泄漏（用完的内存没有归还），因为
    /// 在调用 `set_len` 之前，里面的那些内层向量并没有被释放：
    ///
    /// ```
    /// let mut vec = vec![vec![1, 0, 0],
    ///                    vec![0, 1, 0],
    ///                    vec![0, 0, 1]];
    /// // SAFETY:
    /// // 1. `old_len..0` is empty so no elements need to be initialized.
    /// // 2. `0 <= capacity` always holds whatever `capacity` is.
    /// unsafe {
    ///     vec.set_len(0);
    /// #   // FIXME(https://github.com/rust-lang/miri/issues/3670):
    /// #   // use -Zmiri-disable-leak-check instead of unleaking in tests meant to leak.
    /// #   vec.set_len(3);
    /// }
    /// ```
    ///
    /// 在这种情况下，通常应该改用 [`clear`]，这样才能正确地丢弃
    /// 里面的内容，也就不会泄漏内存了。
    ///
    /// [`spare_capacity_mut()`]: Vec::spare_capacity_mut
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    pub const unsafe fn set_len(&mut self, new_len: usize) {
        ub_checks::assert_unsafe_precondition!(
            check_library_ub,
            "Vec::set_len requires that new_len <= capacity()",
            (new_len: usize = new_len, capacity: usize = self.capacity()) => new_len <= capacity
        );

        self.len = new_len;
    }

    /// 从向量中移除一个元素并把它返回。
    ///
    /// 被移除的元素原来的位置，由向量的最后一个元素填补。
    ///
    /// 这样做不会保持剩余元素原来的顺序，不过用时是 *O*(1)（不随元素个数变化）。
    /// 如果需要保持元素的顺序，请改用 [`remove`]。
    ///
    /// [`remove`]: Vec::remove
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `index` 越界（下标超出了元素个数的范围），就会引发 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = vec!["foo", "bar", "baz", "qux"];
    ///
    /// assert_eq!(v.swap_remove(1), "bar");
    /// assert_eq!(v, ["foo", "qux", "baz"]);
    ///
    /// assert_eq!(v.swap_remove(0), "foo");
    /// assert_eq!(v, ["baz", "qux"]);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn swap_remove(&mut self, index: usize) -> T {
        #[cold]
        #[cfg_attr(not(panic = "immediate-abort"), inline(never))]
        #[optimize(size)]
        fn assert_failed(index: usize, len: usize) -> ! {
            panic!("swap_remove index (is {index}) should be < len (is {len})");
        }

        let len = self.len();
        if index >= len {
            assert_failed(index, len);
        }
        // ignore-tidy-undocumented-unsafe
        unsafe {
            // We replace self[index] with the last element. Note that if the
            // bounds check above succeeds there must be a last element (which
            // can be self[index] itself).
            let value = ptr::read(self.as_ptr().add(index));
            let base_ptr = self.as_mut_ptr();
            ptr::copy(base_ptr.add(len - 1), base_ptr.add(index), 1);
            self.set_len(len - 1);
            value
        }
    }

    /// 在向量的 `index` 位置插入一个元素，把位置之后的所有
    /// 元素都向右挪动。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `index > len`，就会引发 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec!['a', 'b', 'c'];
    /// vec.insert(1, 'd');
    /// assert_eq!(vec, ['a', 'd', 'b', 'c']);
    /// vec.insert(4, 'e');
    /// assert_eq!(vec, ['a', 'd', 'b', 'c', 'e']);
    /// ```
    ///
    /// # <a id="time-complexity"></a>时间复杂度
    ///
    /// 需要 *O*([`Vec::len`]) 的时间（和元素个数成正比）。插入位置之后的所有元素都必须
    /// 向右挪动。最坏的情况下，所有元素都要挪动，也就是
    /// 插入位置为 0 的时候。
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[track_caller]
    pub fn insert(&mut self, index: usize, element: T) {
        let _ = self.insert_mut(index, element);
    }

    /// 在向量的 `index` 位置插入一个元素，把位置之后的所有
    /// 元素向右挪动，并返回一个指向新
    /// 元素的引用。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `index > len`，就会引发 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![1, 3, 5, 9];
    /// let x = vec.insert_mut(3, 6);
    /// *x += 1;
    /// assert_eq!(vec, [1, 3, 5, 7, 9]);
    /// ```
    ///
    /// # <a id="time-complexity"></a>时间复杂度
    ///
    /// 需要 *O*([`Vec::len`]) 的时间（和元素个数成正比）。插入位置之后的所有元素都必须
    /// 向右挪动。最坏的情况下，所有元素都要挪动，也就是
    /// 插入位置为 0 的时候。
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "push_mut", since = "1.95.0")]
    #[track_caller]
    #[must_use = "if you don't need a reference to the value, use `Vec::insert` instead"]
    pub fn insert_mut(&mut self, index: usize, element: T) -> &mut T {
        #[cold]
        #[cfg_attr(not(panic = "immediate-abort"), inline(never))]
        #[track_caller]
        #[optimize(size)]
        fn assert_failed(index: usize, len: usize) -> ! {
            panic!("insertion index (is {index}) should be <= len (is {len})");
        }

        let len = self.len();
        if index > len {
            assert_failed(index, len);
        }

        // space for the new element
        if len == self.buf.capacity() {
            self.buf.grow_one();
        }

        // ignore-tidy-undocumented-unsafe
        unsafe {
            // infallible
            // The spot to put the new value
            let p = self.as_mut_ptr().add(index);
            {
                if index < len {
                    // Shift everything over to make space. (Duplicating the
                    // `index`th element into two consecutive places.)
                    ptr::copy(p, p.add(1), len - index);
                }
                // Write it in, overwriting the first copy of the `index`th
                // element.
                ptr::write(p, element);
            }
            self.set_len(len + 1);
            &mut *p
        }
    }

    /// 移除并返回向量中 `index` 位置的元素，
    /// 并把位置之后的所有元素向左挪动。
    ///
    /// 注意：因为要挪动剩下的元素，所以它
    /// 最坏情况下的用时是 *O*(*n*)。如果你不需要保持元素的顺序，
    /// 请改用 [`swap_remove`]。如果你想移除的是
    /// `Vec` 开头的元素，可以考虑改用
    /// [`VecDeque::pop_front`]。
    ///
    /// [`swap_remove`]: Vec::swap_remove
    /// [`VecDeque::pop_front`]: crate::collections::VecDeque::pop_front
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `index` 越界（下标超出了元素个数的范围），就会引发 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = vec!['a', 'b', 'c'];
    /// assert_eq!(v.remove(1), 'b');
    /// assert_eq!(v, ['a', 'c']);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[track_caller]
    #[rustc_confusables("delete", "take")]
    pub fn remove(&mut self, index: usize) -> T {
        #[cold]
        #[cfg_attr(not(panic = "immediate-abort"), inline(never))]
        #[track_caller]
        #[optimize(size)]
        fn assert_failed(index: usize, len: usize) -> ! {
            panic!("removal index (is {index}) should be < len (is {len})");
        }

        match self.try_remove(index) {
            Some(elem) => elem,
            None => assert_failed(index, self.len()),
        }
    }

    /// 移除并返回向量中 `index` 位置的元素，并把位置之后的所有元素向左挪动；
    /// 如果这个位置的元素不存在，就改为返回 [`None`]，
    /// 而不是元素。
    ///
    /// 注意：因为要挪动剩下的元素，所以它
    /// 最坏情况下的用时是 *O*(*n*)。如果你想移除的元素
    /// 位于 `Vec` 的开头，可以考虑改用
    /// [`VecDeque::pop_front`]。
    ///
    /// [`VecDeque::pop_front`]: crate::collections::VecDeque::pop_front
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = vec![1, 2, 3];
    /// assert_eq!(v.try_remove(0), Some(1));
    /// assert_eq!(v.try_remove(2), None);
    /// ```
    #[stable(feature = "vec_try_remove", since = "1.101.0")]
    #[rustc_confusables("delete", "take", "remove")]
    pub fn try_remove(&mut self, index: usize) -> Option<T> {
        let len = self.len();
        if index >= len {
            return None;
        }
        // infallible
        let ret;
        // ignore-tidy-undocumented-unsafe
        unsafe {
            {
                // the place we are taking from.
                let ptr = self.as_mut_ptr().add(index);
                // copy it out, unsafely having a copy of the value on
                // the stack and in the vector at the same time.
                ret = ptr::read(ptr);

                // Shift everything down to fill in that spot.
                ptr::copy(ptr.add(1), ptr, len - index - 1);
            }
            self.set_len(len - 1);
        }
        Some(ret)
    }

    /// 只保留判断函数（predicate）指定的那些元素。
    ///
    /// 换句话说，就是把所有让 `f(&e)` 返回 `false` 的元素 `e` 都移除。
    /// 这个方法会直接在原来的向量上操作，把每个元素恰好访问一次，访问的顺序
    /// 就是元素原来的顺序；保留下来的元素也会保持原来的先后顺序。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![1, 2, 3, 4];
    /// vec.retain(|&x| x % 2 == 0);
    /// assert_eq!(vec, [2, 4]);
    /// ```
    ///
    /// 因为每个元素都会按原来的顺序被恰好访问一次，
    /// 所以可以借助外面的状态（向量之外的数据）来决定保留哪些元素。
    ///
    /// ```
    /// let mut vec = vec![1, 2, 3, 4, 5];
    /// let keep = [false, true, true, false, true];
    /// let mut iter = keep.iter();
    /// vec.retain(|_| *iter.next().unwrap());
    /// assert_eq!(vec, [2, 3, 5]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn retain<F>(&mut self, mut f: F)
    where
        F: FnMut(&T) -> bool,
    {
        self.retain_mut(|elem| f(elem));
    }

    /// 只保留判断函数（predicate）指定的那些元素，并把元素的可变引用传给判断函数。
    ///
    /// 换句话说，就是把所有让 `f(&mut e)` 返回 `false` 的元素 `e` 都移除。
    /// 这个方法会直接在原来的向量上操作，把每个元素恰好访问一次，访问的顺序
    /// 就是元素原来的顺序；保留下来的元素也会保持原来的先后顺序。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![1, 2, 3, 4];
    /// vec.retain_mut(|x| if *x <= 3 {
    ///     *x += 1;
    ///     true
    /// } else {
    ///     false
    /// });
    /// assert_eq!(vec, [2, 3, 4]);
    /// ```
    #[stable(feature = "vec_retain_mut", since = "1.61.0")]
    pub fn retain_mut<F>(&mut self, f: F)
    where
        F: FnMut(&mut T) -> bool,
    {
        #[cfg(all(target_arch = "aarch64", target_feature = "sve"))]
        {
            let original_len = self.len();
            let long_enough = match mem::size_of::<T>() {
                1 => original_len >= sve_retain::MIN_SVE_SIZE_1,
                2 => original_len >= sve_retain::MIN_SVE_SIZE_2,
                4 => original_len >= sve_retain::MIN_SVE_SIZE_4,
                8 => original_len >= sve_retain::MIN_SVE_SIZE_8,
                _ => false,
            };
            if long_enough {
                // SAFETY: size_of::<T>() is 1, 2, 4 or 8, matching
                // the kernel lane widths.
                return unsafe { sve_retain::chunked_retain(self, f) };
            }
        }

        let buf = self.as_mut_ptr();
        let front_len = self.len();
        // SAFETY: `buf[..len]` is initialized. `front_len == self.len`,
        // so `back` won't be accessed.
        // Specify `SINGLE_REGION` true because `front_len` always equals `self.len`.
        unsafe { retain_raw::<true, _, _>(buf, front_len, buf, &mut self.len, f) }
    }

    /// 只保留判断函数（predicate）指定的那些元素，并把元素的可变引用传给判断函数。
    ///
    /// 换句话说，就是把所有让 `f(&mut e)` 返回 `false` 的元素 `e` 都移除。
    /// 这个方法不会保持保留下来的元素之间的相对顺序。如果顺序很重要，
    /// 请考虑改用 [`Vec::retain_mut`]。不过，如果没有移除任何元素，那么所有元素
    /// 都留在原来的位置上。
    ///
    /// 由于它对顺序的保证比较弱，这个方法通常比 [`Vec::retain_mut`] 更快。
    ///
    /// [`Vec::retain_mut`]: crate::vec::Vec::retain_mut
    ///
    /// 时间复杂度：*O*(*n*)
    ///
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(retain_unstable)]
    /// let mut vec = vec![4, 3, 2, 1];
    /// vec.retain_unstable(|x| if *x <= 3 {
    ///     *x += 1;
    ///     true
    /// } else {
    ///     false
    /// });
    ///
    /// vec.sort(); // it might be in any order, so normalize before asserting
    /// assert_eq!(vec, [2, 3, 4]);
    /// ```
    #[unstable(feature = "retain_unstable", issue = "164152")]
    pub fn retain_unstable<F>(&mut self, mut f: F)
    where
        F: FnMut(&mut T) -> bool,
    {
        // Currently this does the following:
        // 1) Search backward until you find an element you want to remove
        // 2) Swap this element with an element that was kept in the back
        //    (or if there are no remaining elements, simply truncate the vec)
        // 3) Repeat from 1) until there's no element to iterate through

        let original_len = self.len();

        if original_len == 0 {
            // Empty case: explicit return allows better optimization, vs letting compiler infer it
            return;
        }

        let mut read_back = original_len;
        let mut hole = loop {
            if read_back == 0 {
                // All elements are kept
                return;
            }
            // SAFETY: read_back - 1 < original_len
            let cur = unsafe { &mut *self.as_mut_ptr().add(read_back - 1) };
            if hint::unlikely(!f(cur)) {
                break cur;
            }
            read_back -= 1;
        };

        if read_back < self.len {
            let swap = self.pop().unwrap();
            *hole = swap;
        } else {
            self.truncate(self.len - 1);
        }
        read_back -= 1;

        while read_back > 0 {
            // SAFETY: read_back - 1 is always less than current length of
            // the vector and the loop condition, read_back > 0, prevents
            // read_back from underflowing
            hole = unsafe { &mut *self.as_mut_ptr().add(read_back - 1) };
            if !f(hole) {
                if read_back < self.len {
                    let swap = self.pop().unwrap();
                    *hole = swap;
                } else {
                    self.truncate(self.len - 1);
                }
            }
            read_back -= 1;
        }
    }

    /// 对于向量中一连串相邻、并且算出来的键（key）相同的
    /// 元素，只保留第一个，其余的都移除。
    ///
    /// 如果向量已经排好序，这样就会移除所有的重复元素。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![10, 20, 21, 30, 20];
    ///
    /// vec.dedup_by_key(|i| *i / 10);
    ///
    /// assert_eq!(vec, [10, 20, 30, 20]);
    /// ```
    #[stable(feature = "dedup_by", since = "1.16.0")]
    #[inline]
    pub fn dedup_by_key<F, K>(&mut self, mut key: F)
    where
        F: FnMut(&mut T) -> K,
        K: PartialEq,
    {
        self.dedup_by(|a, b| key(a) == key(b))
    }

    /// 对于向量中一连串相邻、并且按照给定的判断函数被看作
    /// “相等”的元素，只保留第一个，其余的都移除。
    ///
    /// 判断函数 `same_bucket(x, p)` 会收到两个元素的引用。
    /// 如果它返回 `true`，元素 `x` 就会从向量中被移除。
    ///
    /// 元素 `p` 在向量中排在 `x` *之前*（`[.., p, .., x, ..]`），
    /// 所以传给 `same_bucket(x, p)` 的两个元素的顺序是反过来的（这和 [`windows`] 不一样）。
    ///
    /// 如果向量已经排好序，这样就会移除所有的重复元素。不过对于更复杂的判断函数，
    /// 排序方式（升序还是降序）可能会有影响。
    ///
    /// [`windows`]: slice::windows
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec!["foo", "bar", "Bar", "baz", "bar"];
    /// vec.dedup_by(|x, p| x.eq_ignore_ascii_case(p));
    /// assert_eq!(vec, ["foo", "bar", "baz", "bar"]);
    /// ```
    ///
    /// 传给 `same_bucket` 的两个引用都是可变的。
    /// 这样就可以通过修改 `p` 并返回 `true` 来把元素合并：
    ///
    /// ```
    /// let mut ranges = vec![1..2, 2..4, 2..5, 8..9];
    ///
    /// // Sort ranges by start, and if equal, by end (lexicographically)
    /// // Sorting in reverse instead (`x.start.cmp(&p.start)...`) would later fail
    /// ranges.sort_unstable_by(|p, x| p.start.cmp(&x.start).then(p.end.cmp(&x.end)));
    ///
    /// // Merge touching (`1..2` and `2..4`) and then overlapping (`1..4` and `2..5`) ranges
    /// ranges.dedup_by(|x, p| {
    ///     if p.end >= x.start {
    ///         p.end = p.end.max(x.end);
    ///         true
    ///     } else {
    ///         false
    ///     }
    /// });
    ///
    /// assert_eq!(ranges, [1..5, 8..9]);
    /// ```
    #[stable(feature = "dedup_by", since = "1.16.0")]
    pub fn dedup_by<F>(&mut self, mut same_bucket: F)
    where
        F: FnMut(&mut T, &mut T) -> bool,
    {
        let len = self.len();
        if len <= 1 {
            return;
        }

        // Check if we ever want to remove anything.
        // This allows to use copy_non_overlapping in next cycle.
        // And avoids any memory writes if we don't need to remove anything.
        let mut first_duplicate_idx: usize = 1;
        let start = self.as_mut_ptr();
        while first_duplicate_idx != len {
            let found_duplicate = {
                // SAFETY: first_duplicate always in range [1..len).
                // Note that we start iteration from 1 so we never overflow.
                let prev = unsafe { start.add(first_duplicate_idx.wrapping_sub(1)) };
                // ignore-tidy-undocumented-unsafe
                let current = unsafe { start.add(first_duplicate_idx) };
                // We explicitly say in docs that references are reversed.
                // ignore-tidy-undocumented-unsafe
                unsafe { same_bucket(&mut *current, &mut *prev) }
            };
            if found_duplicate {
                break;
            }
            first_duplicate_idx += 1;
        }
        // Don't need to remove anything.
        // We cannot get bigger than len.
        if first_duplicate_idx == len {
            return;
        }
        // SAFETY: first_duplicate_idx always in range [1..len)
        unsafe {
            self.dedup_tail(same_bucket, first_duplicate_idx);
        }
    }

    /// 在找到第一个重复的元素之后，继续去重（去掉重复的元素）。
    ///
    /// 这个函数会把 `self[first_duplicate]` 当作第一个重复的
    /// 元素，并把它丢弃。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `1 <= first_duplicate < self.len()`
    unsafe fn dedup_tail<F>(&mut self, mut same_bucket: F, first_duplicate: usize)
    where
        F: FnMut(&mut T, &mut T) -> bool,
    {
        /* INVARIANT: vec.len() > read > write > write-1 >= 0 */
        struct FillGapOnDrop<'a, T, A: core::alloc::Allocator> {
            /* Offset of the element we want to check if it is duplicate */
            read: usize,

            /* Offset of the place where we want to place the non-duplicate
             * when we find it. */
            write: usize,

            /* The Vec that would need correction if `same_bucket` panicked */
            vec: &'a mut Vec<T, A>,
        }

        impl<'a, T, A: core::alloc::Allocator> Drop for FillGapOnDrop<'a, T, A> {
            fn drop(&mut self) {
                /* This code gets executed when `same_bucket` panics */

                // SAFETY: invariant guarantees that `read - write`
                // and `len - read` never overflow and that the copy is always
                // in-bounds.
                unsafe {
                    let ptr = self.vec.as_mut_ptr();
                    let len = self.vec.len();

                    /* How many items were left when `same_bucket` panicked.
                     * Basically vec[read..].len() */
                    let items_left = len.wrapping_sub(self.read);

                    /* Pointer to first item in vec[write..write+items_left] slice */
                    let dropped_ptr = ptr.add(self.write);
                    /* Pointer to first item in vec[read..] slice */
                    let valid_ptr = ptr.add(self.read);

                    /* Copy `vec[read..]` to `vec[write..write+items_left]`.
                     * The slices can overlap, so `copy_nonoverlapping` cannot be used */
                    ptr::copy(valid_ptr, dropped_ptr, items_left);

                    /* How many items have been already dropped
                     * Basically vec[read..write].len() */
                    let dropped = self.read.wrapping_sub(self.write);

                    self.vec.set_len(len - dropped);
                }
            }
        }

        let start = self.as_mut_ptr();
        let len = self.len();

        /* Drop items while going through Vec, it should be more efficient than
         * doing slice partition_dedup + truncate */

        // Construct gap first and then drop item to avoid memory corruption if `T::drop` panics.
        let mut gap =
            FillGapOnDrop { read: first_duplicate + 1, write: first_duplicate, vec: self };

        // SAFETY: By this function's safety contract, `first_duplicate < self.len()`.
        // If drop panics, `gap` would remove this item without drop.
        unsafe {
            ptr::drop_in_place(start.add(first_duplicate));
        }

        // SAFETY: Because of the invariant, read_ptr, prev_ptr and write_ptr
        // are always in-bounds and read_ptr never aliases prev_ptr
        unsafe {
            while gap.read < len {
                let read_ptr = start.add(gap.read);
                let prev_ptr = start.add(gap.write.wrapping_sub(1));

                // We explicitly say in docs that references are reversed.
                let found_duplicate = same_bucket(&mut *read_ptr, &mut *prev_ptr);
                if found_duplicate {
                    // Increase `gap.read` now since the drop may panic.
                    gap.read += 1;
                    /* We have found duplicate, drop it in-place */
                    ptr::drop_in_place(read_ptr);
                } else {
                    let write_ptr = start.add(gap.write);

                    /* read_ptr cannot be equal to write_ptr because at this point
                     * we guaranteed to skip at least one element (before loop starts).
                     */
                    ptr::copy_nonoverlapping(read_ptr, write_ptr, 1);

                    /* We have filled that place, so go further */
                    gap.write += 1;
                    gap.read += 1;
                }
            }

            /* Technically we could let `gap` clean up with its Drop, but
             * when `same_bucket` is guaranteed to not panic, this bloats a little
             * the codegen, so we just do it manually */
            gap.vec.set_len(gap.write);
            mem::forget(gap);
        }
    }

    /// 如果剩余的容量足够，就追加一个元素并返回指向它的引用，
    /// 否则会返回一个错误，元素也随着错误一起还回来。
    ///
    /// 和 [`push`] 不同，容量不够时这个方法不会重新分配内存。
    /// 调用者应该先用 [`reserve`] 或 [`try_reserve`] 来确保容量足够。
    ///
    /// [`push`]: Vec::push
    /// [`reserve`]: Vec::reserve
    /// [`try_reserve`]: Vec::try_reserve
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 下面是一个手写的、不会引发 panic 的写法，可以代替 [`FromIterator`]：
    ///
    /// ```
    /// #![feature(vec_push_within_capacity)]
    ///
    /// use std::collections::TryReserveError;
    /// fn from_iter_fallible<T>(iter: impl Iterator<Item=T>) -> Result<Vec<T>, TryReserveError> {
    ///     let mut vec = Vec::new();
    ///     for value in iter {
    ///         if let Err(value) = vec.push_within_capacity(value) {
    ///             vec.try_reserve(1)?;
    ///             // this cannot fail, the previous line either returned or added at least 1 free slot
    ///             let _ = vec.push_within_capacity(value);
    ///         }
    ///     }
    ///     Ok(vec)
    /// }
    /// assert_eq!(from_iter_fallible(0..100), Ok(Vec::from_iter(0..100)));
    /// ```
    ///
    /// # <a id="time-complexity"></a>时间复杂度
    ///
    /// 需要 *O*(1) 的时间。
    #[inline]
    #[unstable(feature = "vec_push_within_capacity", issue = "100486")]
    pub fn push_within_capacity(&mut self, value: T) -> Result<&mut T, T> {
        if self.len == self.buf.capacity() {
            return Err(value);
        }

        // ignore-tidy-undocumented-unsafe
        let end = unsafe { self.as_mut_ptr().add(self.len) };
        // ignore-tidy-undocumented-unsafe
        unsafe { ptr::write(end, value) };
        self.len += 1;

        // SAFETY: We just wrote a value to the pointer that will live the lifetime of the reference.
        Ok(unsafe { &mut *end })
    }

    /// 移除向量中的最后一个元素并把它返回；如果向量是空的，则返回 [`None`]。这里的“空”
    /// 指的是向量里一个元素也没有。
    ///
    /// 如果你想弹出（pop，取出并移除）第一个元素，可以考虑改用
    /// [`VecDeque::pop_front`]。
    ///
    /// [`VecDeque::pop_front`]: crate::collections::VecDeque::pop_front
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![1, 2, 3];
    /// assert_eq!(vec.pop(), Some(3));
    /// assert_eq!(vec, [1, 2]);
    /// ```
    ///
    /// # <a id="time-complexity"></a>时间复杂度
    ///
    /// 需要 *O*(1) 的时间。
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "vec_pop"]
    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            None
        } else {
            self.len -= 1;
            // ignore-tidy-undocumented-unsafe
            unsafe {
                core::hint::assert_unchecked(self.len < self.capacity());
                Some(ptr::read(self.as_ptr().add(self.len())))
            }
        }
    }

    /// 如果判断函数对向量的最后一个元素
    /// 返回 `true`，就移除并返回这个元素；如果判断函数返回 false，或者向量是空的，则返回 [`None`]
    /// （向量是空的时候，根本不会调用判断函数）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![1, 2, 3, 4];
    /// let pred = |x: &mut i32| *x % 2 == 0;
    ///
    /// assert_eq!(vec.pop_if(pred), Some(4));
    /// assert_eq!(vec, [1, 2, 3]);
    /// assert_eq!(vec.pop_if(pred), None);
    /// ```
    #[stable(feature = "vec_pop_if", since = "1.86.0")]
    pub fn pop_if(&mut self, predicate: impl FnOnce(&mut T) -> bool) -> Option<T> {
        let last = self.last_mut()?;
        if predicate(last) { self.pop() } else { None }
    }

    /// 返回一个指向向量中最后一个元素的可变引用；
    /// 如果向量是空的，则返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(vec_peek_mut)]
    /// let mut vec = Vec::new();
    /// assert!(vec.peek_mut().is_none());
    ///
    /// vec.push(1);
    /// vec.push(5);
    /// vec.push(2);
    /// assert_eq!(vec.last(), Some(&2));
    /// if let Some(mut val) = vec.peek_mut() {
    ///     *val = 0;
    /// }
    /// assert_eq!(vec.last(), Some(&0));
    /// ```
    #[inline]
    #[unstable(feature = "vec_peek_mut", issue = "122742")]
    pub fn peek_mut(&mut self) -> Option<PeekMut<'_, T, A>>
    where
        A: AllocatorNightly,
    {
        PeekMut::new(self)
    }

    /// 把 `other` 中的所有元素都移动到 `self` 里，让 `other` 变空。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新的容量超过 `isize::MAX` *字节*，就会引发 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![1, 2, 3];
    /// let mut vec2 = vec![4, 5, 6];
    /// vec.append(&mut vec2);
    /// assert_eq!(vec, [1, 2, 3, 4, 5, 6]);
    /// assert_eq!(vec2, []);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "append", since = "1.4.0")]
    pub fn append(&mut self, other: &mut Self) {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            self.append_elements(other.as_slice() as _);
            other.set_len(0);
        }
    }

    /// 把另一个缓冲区里的元素追加到 `self`。
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    unsafe fn append_elements(&mut self, other: *const [T]) {
        self.reserve(other.len());
        // ignore-tidy-undocumented-unsafe
        unsafe {
            self.append_elements_unreserved(other);
        }
    }

    /// 把另一个缓冲区里的元素追加到 `self`，内存不足（OOM）时返回 [`TryReserveError`]。
    #[inline]
    unsafe fn try_append_elements(&mut self, other: *const [T]) -> Result<(), TryReserveError> {
        self.try_reserve(other.len())?;
        // ignore-tidy-undocumented-unsafe
        unsafe {
            self.append_elements_unreserved(other);
        }
        Ok(())
    }

    /// 把另一个缓冲区里的元素追加到 `self`，但不会额外预留容量。
    #[inline]
    unsafe fn append_elements_unreserved(&mut self, other: *const [T]) {
        let count = other.len();
        let len = self.len();
        if count > 0 {
            // ignore-tidy-undocumented-unsafe
            unsafe {
                ptr::copy_nonoverlapping(other as *const T, self.as_mut_ptr().add(len), count)
            };
        }
        self.len += count;
    }

    /// 从向量（能自动变长的数组）里移除给定范围所指的那一段子切片，
    /// 并返回一个双向迭代器（可以从两头逐个取元素的工具），用来遍历被移除的那段子切片。
    ///
    /// 如果这个迭代器还没有被完全消费完（还没取完所有元素）就被丢弃（drop），
    /// 它会把剩下那些被移除的元素也一并丢弃。
    ///
    /// 返回的迭代器会一直持有这个向量的可变借用（暂时独占使用它），这样是为了优化
    /// 迭代器自身的实现。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果范围的 `start_bound > end_bound`，或者范围在某一端有边界，
    /// 而且这个边界超出了向量的长度，就会引发 panic（程序报错并中止）。
    ///
    /// # <a id="leaking"></a>泄漏
    ///
    /// 如果返回的迭代器离开作用域时没有被丢弃（例如因为
    /// [`mem::forget`] 之类的缘故），向量可能已经丢失并泄漏了任意一些元素，
    /// 其中也包括范围之外的元素。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = vec![1, 2, 3];
    /// let u: Vec<_> = v.drain(1..).collect();
    /// assert_eq!(v, &[1]);
    /// assert_eq!(u, &[2, 3]);
    ///
    /// // A full range clears the vector, like `clear()` does
    /// v.drain(..);
    /// assert_eq!(v, &[]);
    /// ```
    #[stable(feature = "drain", since = "1.6.0")]
    pub fn drain<R>(&mut self, range: R) -> Drain<'_, T, A>
    where
        A: AllocatorNightly,
        R: RangeBounds<usize>,
    {
        // Memory safety
        //
        // When the Drain is first created, it shortens the length of
        // the source vector to make sure no uninitialized or moved-from elements
        // are accessible at all if the Drain's destructor never gets to run.
        //
        // Drain will ptr::read out the values to remove.
        // When finished, remaining tail of the vec is copied back to cover
        // the hole, and the vector length is restored to the new length.
        //
        let len = self.len();
        let Range { start, end } = slice::range(range, ..len);

        // ignore-tidy-undocumented-unsafe
        unsafe {
            // set self.vec length's to start, to be safe in case Drain is leaked
            self.set_len(start);
            let range_slice = slice::from_raw_parts(self.as_ptr().add(start), end - start);
            Drain {
                tail_start: end,
                tail_len: len - end,
                iter: range_slice.iter(),
                vec: NonNull::from(self),
            }
        }
    }

    /// 清空向量，移除其中所有的值。
    ///
    /// 注意，这个方法不会影响向量已经分配到的
    /// 容量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = vec![1, 2, 3];
    ///
    /// v.clear();
    ///
    /// assert!(v.is_empty());
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn clear(&mut self) {
        // Though this is equivalent to `truncate(0)`, the manual version
        // optimizes better, justifying the additional complexity
        // (see #96002 and #154095 for context).

        let elems: *mut [T] = self.as_mut_slice();

        // SAFETY:
        // - `elems` comes directly from `as_mut_slice` and is therefore valid.
        // - Setting `self.len` before calling `drop_in_place` means that,
        //   if an element's `Drop` impl panics, the vector's `Drop` impl will
        //   do nothing (leaking the rest of the elements) instead of dropping
        //   some twice.
        unsafe {
            self.len = 0;
            ptr::drop_in_place(elems);
        }
    }

    /// 返回向量中元素的个数，这个数也叫做
    /// 向量的 'length'（长度）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = vec![1, 2, 3];
    /// assert_eq!(a.len(), 3);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    #[rustc_confusables("length", "size")]
    pub const fn len(&self) -> usize {
        let len = self.len;

        // SAFETY: The maximum capacity of `Vec<T>` is `isize::MAX` bytes, so the maximum value can
        // be returned is `usize::checked_div(size_of::<T>()).unwrap_or(usize::MAX)`, which
        // matches the definition of `T::MAX_SLICE_LEN`.
        unsafe { intrinsics::assume(len <= T::MAX_SLICE_LEN) };

        len
    }

    /// 如果向量中一个元素都没有，则返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = Vec::new();
    /// assert!(v.is_empty());
    ///
    /// v.push(1);
    /// assert!(!v.is_empty());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "vec_is_empty"]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 在给定的索引处把这个集合拆成两部分。
    ///
    /// 返回一个新分配的向量，里面是范围
    /// `[at, len)` 里的元素。调用之后，原来的向量里剩下的是
    /// `[0, at)` 里的元素，它原有的容量保持不变。
    ///
    /// - 如果你想取得整个向量的全部内容和容量的所有权，
    ///   请看 [`mem::take`] 或 [`mem::replace`]。
    /// - 如果你根本不需要返回的那个向量，请看 [`Vec::truncate`]。
    /// - 如果你想取得任意一段子切片的所有权，或者你不一定想把
    ///   移除的元素存进向量里，请看 [`Vec::drain`]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `at > len`，就会引发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec!['a', 'b', 'c'];
    /// let vec2 = vec.split_off(1);
    /// assert_eq!(vec, ['a']);
    /// assert_eq!(vec2, ['b', 'c']);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[must_use = "use `.truncate()` if you don't need the other half"]
    #[stable(feature = "split_off", since = "1.4.0")]
    #[track_caller]
    pub fn split_off(&mut self, at: usize) -> Self
    where
        A: Clone,
    {
        #[cold]
        #[cfg_attr(not(panic = "immediate-abort"), inline(never))]
        #[track_caller]
        #[optimize(size)]
        fn assert_failed(at: usize, len: usize) -> ! {
            panic!("`at` split index (is {at}) should be <= len (is {len})");
        }

        if at > self.len() {
            assert_failed(at, self.len());
        }

        let other_len = self.len - at;
        let mut other = Vec::with_capacity_in(other_len, self.allocator().clone());

        // Unsafely `set_len` and copy items to `other`.
        // ignore-tidy-undocumented-unsafe
        unsafe {
            self.set_len(at);
            other.set_len(other_len);

            ptr::copy_nonoverlapping(self.as_ptr().add(at), other.as_mut_ptr(), other.len());
        }
        other
    }

    /// 直接在原来的 `Vec` 上调整大小（不新建一个），让 `len` 等于 `new_len`。
    ///
    /// 如果 `new_len` 大于 `len`，`Vec` 会
    /// 变长，多出的长度就是两者之差，每个多出来的位置都填上
    /// 调用闭包 `f`（可以作为参数传递的小函数）得到的结果。`f` 的返回值会
    /// 按生成的先后顺序放进 `Vec` 里。
    ///
    /// 如果 `new_len` 小于或等于 `len`，那么 `Vec` 只是
    /// 被截短而已。
    ///
    /// 这个方法每压入一个新元素，就用闭包创建一个新值。如果
    /// 你更想复制（[`Clone`]）某个给定的值，请用 [`Vec::resize`]。如果你
    /// 想用 [`Default`] trait（特征，一组共有的方法）来生成值，可以
    /// 把 [`Default::default`] 作为第二个参数传进去。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新的容量超过了 `isize::MAX` 个*字节*，就会引发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![1, 2, 3];
    /// vec.resize_with(5, Default::default);
    /// assert_eq!(vec, [1, 2, 3, 0, 0]);
    ///
    /// let mut vec = vec![];
    /// let mut p = 1;
    /// vec.resize_with(4, || { p *= 2; p });
    /// assert_eq!(vec, [2, 4, 8, 16]);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "vec_resize_with", since = "1.33.0")]
    pub fn resize_with<F>(&mut self, new_len: usize, f: F)
    where
        F: FnMut() -> T,
    {
        let len = self.len();
        if new_len > len {
            self.extend_trusted(iter::repeat_with(f).take(new_len - len));
        } else {
            self.truncate(new_len);
        }
    }

    /// 消耗并泄漏这个 `Vec`（调用后不能再用它，它的内存也不会被释放），返回一个指向其内容的可变引用，
    /// 类型是 `&'a mut [T]`。
    ///
    /// 注意，类型 `T` 的存活时间必须比选定的生命周期 `'a`（引用有效的时长）长。如果
    /// 这个类型只含有静态引用，或者根本不含引用，那么可以把这个生命周期选为
    /// `'static`。
    ///
    /// 从 Rust 1.57 起，这个方法不会重新分配内存，也不会缩小 `Vec`，
    /// 所以泄漏出去的那块内存可能包含没用到的容量，这部分容量并不属于
    /// 返回的切片。
    ///
    /// 这个函数主要用在这样的数据上：它会一直存活到
    /// 程序结束。丢弃返回的引用会导致内存
    /// 泄漏。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 简单用法：
    ///
    /// ```
    /// let x = vec![1, 2, 3];
    /// let static_ref: &'static mut [usize] = x.leak();
    /// static_ref[0] += 1;
    /// assert_eq!(static_ref, &[2, 2, 3]);
    /// # // FIXME(https://github.com/rust-lang/miri/issues/3670):
    /// # // use -Zmiri-disable-leak-check instead of unleaking in tests meant to leak.
    /// # drop(unsafe { Box::from_raw(static_ref) });
    /// ```
    #[stable(feature = "vec_leak", since = "1.47.0")]
    #[inline]
    pub fn leak<'a>(self) -> &'a mut [T]
    where
        A: 'a,
    {
        let mut me = ManuallyDrop::new(self);
        // ignore-tidy-undocumented-unsafe
        unsafe { slice::from_raw_parts_mut(me.as_mut_ptr(), me.len) }
    }

    /// 把向量剩余的空闲容量作为一个切片返回，切片的元素类型是
    /// `MaybeUninit<T>`。
    ///
    /// 返回的切片可以用来先往向量里填数据（例如从
    /// 文件里读取），之后再把数据标记为已初始化，这一步要调用
    /// [`set_len`] 方法。
    ///
    /// [`set_len`]: Vec::set_len
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // Allocate vector big enough for 10 elements.
    /// let mut v = Vec::with_capacity(10);
    ///
    /// // Fill in the first 3 elements.
    /// let uninit = v.spare_capacity_mut();
    /// uninit[0].write(0);
    /// uninit[1].write(1);
    /// uninit[2].write(2);
    ///
    /// // Mark the first 3 elements of the vector as being initialized.
    /// unsafe {
    ///     v.set_len(3);
    /// }
    ///
    /// assert_eq!(&v, &[0, 1, 2]);
    /// ```
    #[stable(feature = "vec_spare_capacity", since = "1.60.0")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    #[inline]
    pub const fn spare_capacity_mut(&mut self) -> &mut [MaybeUninit<T>] {
        // Note:
        // This method is not implemented in terms of `split_at_spare_mut`,
        // to prevent invalidation of pointers to the buffer.
        // ignore-tidy-undocumented-unsafe
        unsafe {
            slice::from_raw_parts_mut(
                self.as_mut_ptr().add(self.len) as *mut MaybeUninit<T>,
                self.buf.capacity() - self.len,
            )
        }
    }

    /// 把向量的内容作为一个 `T` 类型的切片返回，同时返回向量剩余的空闲
    /// 容量，它是一个 `MaybeUninit<T>` 类型的切片。
    ///
    /// 返回的空闲容量切片可以用来先往向量里填数据
    /// （例如从文件里读取），之后再把数据标记为已初始化，这一步要使用
    /// [`set_len`] 方法。
    ///
    /// [`set_len`]: Vec::set_len
    ///
    /// 注意，这是一个底层（更接近内存、细节更多）的 API，只在为了
    /// 优化时才应该谨慎使用。如果你需要往 `Vec` 里追加数据，
    /// 可以使用 [`push`]、[`extend`]、[`extend_from_slice`]、
    /// [`extend_from_within`]、[`insert`]、[`append`]、[`resize`] 或
    /// [`resize_with`]，具体选哪个取决于你的实际需要。
    ///
    /// [`push`]: Vec::push
    /// [`extend`]: Vec::extend
    /// [`extend_from_slice`]: Vec::extend_from_slice
    /// [`extend_from_within`]: Vec::extend_from_within
    /// [`insert`]: Vec::insert
    /// [`append`]: Vec::append
    /// [`resize`]: Vec::resize
    /// [`resize_with`]: Vec::resize_with
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(vec_split_at_spare)]
    ///
    /// let mut v = vec![1, 1, 2];
    ///
    /// // Reserve additional space big enough for 10 elements.
    /// v.reserve(10);
    ///
    /// let (init, uninit) = v.split_at_spare_mut();
    /// let sum = init.iter().copied().sum::<u32>();
    ///
    /// // Fill in the next 4 elements.
    /// uninit[0].write(sum);
    /// uninit[1].write(sum * 2);
    /// uninit[2].write(sum * 3);
    /// uninit[3].write(sum * 4);
    ///
    /// // Mark the 4 elements of the vector as being initialized.
    /// unsafe {
    ///     let len = v.len();
    ///     v.set_len(len + 4);
    /// }
    ///
    /// assert_eq!(&v, &[1, 1, 2, 4, 8, 12, 16]);
    /// ```
    #[unstable(feature = "vec_split_at_spare", issue = "81944")]
    #[rustc_const_unstable(feature = "const_heap", issue = "79597")]
    #[inline]
    pub const fn split_at_spare_mut(&mut self) -> (&mut [T], &mut [MaybeUninit<T>]) {
        // SAFETY:
        // - len is ignored and so never changed
        let (init, spare, _) = unsafe { self.split_at_spare_mut_with_len() };
        (init, spare)
    }

    /// 安全方面：修改返回值中的 .2（&mut usize），等同于调用 `.set_len(_)`。
    ///
    /// 在 `extend_from_within` 中，这个方法可以一次性独占访问向量的所有部分。
    const unsafe fn split_at_spare_mut_with_len(
        &mut self,
    ) -> (&mut [T], &mut [MaybeUninit<T>], &mut usize) {
        let ptr = self.as_mut_ptr();
        // SAFETY:
        // - `ptr` is guaranteed to be valid for `self.len` elements
        // - but the allocation extends out to `self.buf.capacity()` elements, possibly
        // uninitialized
        let spare_ptr = unsafe { ptr.add(self.len) };
        let spare_ptr = spare_ptr.cast_uninit();
        let spare_len = self.buf.capacity() - self.len;

        // SAFETY:
        // - `ptr` is guaranteed to be valid for `self.len` elements
        // - `spare_ptr` is pointing one element past the buffer, so it doesn't overlap with `initialized`
        unsafe {
            let initialized = slice::from_raw_parts_mut(ptr, self.len);
            let spare = slice::from_raw_parts_mut(spare_ptr, spare_len);

            (initialized, spare, &mut self.len)
        }
    }

    /// 把 `Vec<T>` 中每 `N` 个元素分成一组，生成一个 `Vec<[T; N]>`，并丢弃
    /// 余下来不够一组的那些元素。`N` 必须大于零。
    ///
    /// 如果容量不是每组元素个数的整数倍，缓冲区会缩小到
    /// 最接近的那个整数倍，这会通过一次重新分配或释放内存来完成。
    ///
    /// 这个函数可以用来撤销 [`Vec::into_flattened`] 的效果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(vec_into_chunks)]
    ///
    /// let vec = vec![0, 1, 2, 3, 4, 5, 6, 7];
    /// assert_eq!(vec.into_chunks::<3>(), [[0, 1, 2], [3, 4, 5]]);
    ///
    /// let vec = vec![0, 1, 2, 3];
    /// let chunks: Vec<[u8; 10]> = vec.into_chunks();
    /// assert!(chunks.is_empty());
    ///
    /// let flat = vec![0; 8 * 8 * 8];
    /// let reshaped: Vec<[[[u8; 8]; 8]; 8]> = flat.into_chunks().into_chunks().into_chunks();
    /// assert_eq!(reshaped.len(), 1);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "vec_into_chunks", issue = "142137")]
    pub fn into_chunks<const N: usize>(mut self) -> Vec<[T; N], A> {
        const {
            assert!(N != 0, "chunk size must be greater than zero");
        }

        let (len, cap) = (self.len(), self.capacity());

        let len_remainder = len % N;
        if len_remainder != 0 {
            self.truncate(len - len_remainder);
        }

        let cap_remainder = cap % N;
        if !T::IS_ZST && cap_remainder != 0 {
            self.buf.shrink_to_fit(cap - cap_remainder);
        }

        let (ptr, _, _, alloc) = self.into_raw_parts_with_allocator();

        // SAFETY:
        // - `ptr` and `alloc` were just returned from `self.into_raw_parts_with_allocator()`
        // - `[T; N]` has the same alignment as `T`
        // - `size_of::<[T; N]>() * cap / N == size_of::<T>() * cap`
        // - `len / N <= cap / N` because `len <= cap`
        // - the allocated memory consists of `len / N` valid values of type `[T; N]`
        // - `cap / N` fits the size of the allocated memory after shrinking
        unsafe { Vec::from_raw_parts_in(ptr.cast(), len / N, cap / N, alloc) }
    }

    /// 这会清空当前这个 `Vec`，并把已分配的内存回收利用，变成一个新的 `Vec`。
    /// 新 `Vec` 的元素类型需要有相同的大小和
    /// 对齐方式，即和原来的 `Vec` 的元素类型相同。
    ///
    /// # <a id="examples"></a>示例
    ///
    ///  ```
    /// #![feature(vec_recycle, transmutability)]
    /// let a: Vec<u8> = vec![0; 100];
    /// let capacity = a.capacity();
    /// let addr = a.as_ptr().addr();
    /// let b: Vec<i8> = a.recycle();
    /// assert_eq!(b.len(), 0);
    /// assert_eq!(b.capacity(), capacity);
    /// assert_eq!(b.as_ptr().addr(), addr);
    /// ```
    ///
    /// 由于有 `Recyclable` 这个约束，当 `T` 和 `U` 的大小不同时，就无法调用这个方法；例如：
    ///
    ///  ```compile_fail,E0277
    /// #![feature(vec_recycle, transmutability)]
    /// let vec: Vec<[u8; 2]> = Vec::new();
    /// let _: Vec<[u8; 1]> = vec.recycle();
    /// ```
    /// ……或者对齐方式不同时：
    ///
    ///  ```compile_fail,E0277
    /// #![feature(vec_recycle, transmutability)]
    /// let vec: Vec<[u16; 0]> = Vec::new();
    /// let _: Vec<[u8; 0]> = vec.recycle();
    /// ```
    ///
    /// 不过，由于 `Recyclable` 的实现暂时还有一些限制，
    /// 当 `T` 或 `U` 是切片、trait 对象（像 dyn Trait 这样的类型）、
    /// 或其他特殊类型时，这个方法还调用不了；例如：
    ///
    /// ```compile_fail,E0277
    /// #![feature(vec_recycle, transmutability)]
    /// # let inputs = ["a b c", "d e f"];
    /// # fn process(_: &[&str]) {}
    /// let mut storage: Vec<&[&str]> = Vec::new();
    ///
    /// for input in inputs {
    ///     let mut buffer: Vec<&str> = storage.recycle();
    ///     buffer.extend(input.split(" "));
    ///     process(&buffer);
    ///     storage = buffer.recycle();
    /// }
    /// ```
    #[unstable(feature = "vec_recycle", issue = "148227")]
    #[expect(private_bounds)]
    pub fn recycle<U>(mut self) -> Vec<U, A>
    where
        U: Recyclable<T>,
    {
        self.clear();
        const {
            // FIXME(const-hack, 146097): compare `Layout`s
            assert!(size_of::<T>() == size_of::<U>());
            assert!(align_of::<T>() == align_of::<U>());
        };
        let (ptr, length, capacity, alloc) = self.into_parts_with_allocator();
        debug_assert_eq!(length, 0);
        // SAFETY:
        // - `ptr` and `alloc` were just returned from `self.into_raw_parts_with_allocator()`
        // - `T` & `U` have the same layout, so `capacity` does not need to be changed and we can safely use `alloc.dealloc` later
        // - the original vector was cleared, so there is no problem with "transmuting" the stored values
        unsafe { Vec::from_parts_in(ptr.cast::<U>(), length, capacity, alloc) }
    }
}

/// 表示给 `From` 分配的内存可以回收再利用，拿来给 `Self` 用。
///
/// # <a id="safety"></a>安全要求
///
/// 如果 `Layout::new::<Self>() == Layout::new::<From>()`，那么 `Self` 就是 `Recyclable<From>`。
unsafe trait Recyclable<From: Sized>: Sized {}

#[unstable_feature_bound(transmutability)]
// SAFETY: enforced by `TransmuteFrom`
unsafe impl<From, To> Recyclable<From> for To
where
    for<'a> &'a MaybeUninit<To>: TransmuteFrom<&'a MaybeUninit<From>, { Assume::SAFETY }>,
    for<'a> &'a MaybeUninit<From>: TransmuteFrom<&'a MaybeUninit<To>, { Assume::SAFETY }>,
{
}

impl<T: Clone> Vec<T, Global> {
    /// 创建一个新的 `Vec`，里面放着 `n` 个 `elem`。
    ///
    /// 这个方法要求 `T` 实现了 [`Clone`]，
    /// 这样才能克隆（复制一份）传进来的值。
    ///
    /// 如果 `n` 是零，向量就不会分配内存。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `size_of::<T>() * n` 超过了 `isize::MAX` 字节，就会引发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(vec_repeat)]
    /// let vec = Vec::repeat(0, 3);
    /// assert_eq!(vec, [0; 3]);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "vec_repeat", issue = "164215")]
    #[inline]
    pub fn repeat(elem: T, n: usize) -> Self {
        <T as SpecFromElem>::from_elem(elem, n, Global)
    }
}

impl<T: Clone, A: Allocator> Vec<T, A> {
    /// 用给定的分配器（负责申请和归还内存的部件）创建一个新的 `Vec`，里面放着 `n` 个 `elem`。
    ///
    /// 这个方法要求 `T` 实现了 [`Clone`]，
    /// 这样才能克隆传进来的值。
    ///
    /// 如果 `n` 是零，向量就不会分配内存。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `size_of::<T>() * n` 超过了 `isize::MAX` 字节，就会引发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(vec_repeat)]
    /// use std::alloc::System;
    ///
    /// let vec = Vec::repeat_in(0, 3, System);
    /// assert_eq!(vec, [0; 3]);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "vec_repeat", issue = "164215")]
    #[inline]
    pub fn repeat_in(elem: T, n: usize, alloc: A) -> Self {
        <T as SpecFromElem>::from_elem(elem, n, alloc)
    }

    /// 直接在原来的 `Vec` 上调整大小（不新建一个），让 `len` 等于 `new_len`。
    ///
    /// 如果 `new_len` 大于 `len`，`Vec` 会
    /// 变长，多出的长度就是两者之差，每个多出来的位置都填上 `value`。
    /// 如果 `new_len` 小于或等于 `len`，那么 `Vec` 只是
    /// 被截短而已。
    ///
    /// 这个方法要求 `T` 实现了 [`Clone`]，
    /// 这样才能克隆传进来的值。
    /// 如果你需要更灵活一些（或者想用 [`Default`] 而不是
    /// [`Clone`]），请用 [`Vec::resize_with`]。
    /// 如果你只是想把大小调小一些，请用 [`Vec::truncate`]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新的容量超过了 `isize::MAX` 个*字节*，就会引发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec!["hello"];
    /// vec.resize(3, "world");
    /// assert_eq!(vec, ["hello", "world", "world"]);
    ///
    /// let mut vec = vec!['a', 'b', 'c', 'd'];
    /// vec.resize(2, '_');
    /// assert_eq!(vec, ['a', 'b']);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "vec_resize", since = "1.5.0")]
    pub fn resize(&mut self, new_len: usize, value: T) {
        let len = self.len();

        if new_len > len {
            self.extend_with(new_len - len, value)
        } else {
            self.truncate(new_len);
        }
    }

    /// 克隆一个切片中的所有元素，并把它们追加到这个 `Vec` 里。
    ///
    /// 遍历切片 `other`，克隆其中的每个元素，然后把它追加到
    /// 这个 `Vec` 里。遍历 `other` 切片时是按原来的顺序进行的。
    ///
    /// 注意，这个函数和 [`extend`] 是一样的，
    /// 区别只在于它还能处理那种实现了 Clone 但没有实现 Copy 的切片元素。
    /// 如果 Rust 以后支持了特化（specialization，让同一个方法对不同类型有不同的实现），这个函数可能会被弃用。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新的容量超过了 `isize::MAX` 个*字节*，就会引发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![1];
    /// vec.extend_from_slice(&[2, 3, 4]);
    /// assert_eq!(vec, [1, 2, 3, 4]);
    /// ```
    ///
    /// [`extend`]: Vec::extend
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "vec_extend_from_slice", since = "1.6.0")]
    pub fn extend_from_slice(&mut self, other: &[T]) {
        self.spec_extend(other.iter())
    }

    /// 给定一个范围 `src`，克隆这个范围内的那段元素，并把它追加到向量的末尾。
    ///
    /// `src` 必须是一个能构成这个 `Vec` 的有效子切片的范围。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果起始索引大于结束索引，或者索引
    /// 大于向量的长度，或者新的容量超过了
    /// `isize::MAX` 个*字节*，就会引发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut characters = vec!['a', 'b', 'c', 'd', 'e'];
    /// characters.extend_from_within(2..);
    /// assert_eq!(characters, ['a', 'b', 'c', 'd', 'e', 'c', 'd', 'e']);
    ///
    /// let mut numbers = vec![0, 1, 2, 3, 4];
    /// numbers.extend_from_within(..2);
    /// assert_eq!(numbers, [0, 1, 2, 3, 4, 0, 1]);
    ///
    /// let mut strings = vec![String::from("hello"), String::from("world"), String::from("!")];
    /// strings.extend_from_within(1..=2);
    /// assert_eq!(strings, ["hello", "world", "!", "world", "!"]);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "vec_extend_from_within", since = "1.53.0")]
    pub fn extend_from_within<R>(&mut self, src: R)
    where
        R: RangeBounds<usize>,
    {
        let range = slice::range(src, ..self.len());
        self.reserve(range.len());

        // SAFETY:
        // - `slice::range` guarantees that the given range is valid for indexing self
        unsafe {
            self.spec_extend_from_within(range);
        }
    }
}

impl<A: Allocator> Vec<u8, A> {
    #[cfg_attr(
        not(no_global_oom_handling),
        expect(
            dead_code,
            reason = "currently only used in IO module when global OOM handling is disabled"
        )
    )]
    pub(crate) fn try_extend_from_slice_of_bytes(
        &mut self,
        other: &[u8],
    ) -> Result<(), TryReserveError> {
        // ignore-tidy-undocumented-unsafe
        unsafe { self.try_append_elements(other) }
    }
}

impl<T, A: Allocator, const N: usize> Vec<[T; N], A> {
    /// 接收一个 `Vec<[T; N]>`，把它压平成一个 `Vec<T>`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果得到的向量的长度会超出 `usize` 能表示的范围（溢出），就会引发 panic。
    ///
    /// 只有在压平“元素为零大小类型（不占内存空间的类型）组成的数组”的向量时，
    /// 才可能出现这种情况，所以实际上一般不用在意。如果
    /// `size_of::<T>() > 0`，就绝不会引发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![[1, 2, 3], [4, 5, 6], [7, 8, 9]];
    /// assert_eq!(vec.pop(), Some([7, 8, 9]));
    ///
    /// let mut flattened = vec.into_flattened();
    /// assert_eq!(flattened.pop(), Some(6));
    /// ```
    #[stable(feature = "slice_flatten", since = "1.80.0")]
    pub fn into_flattened(self) -> Vec<T, A> {
        let (ptr, len, cap, alloc) = self.into_raw_parts_with_allocator();
        let (new_len, new_cap) = if T::IS_ZST {
            (
                len.checked_mul(N).expect("the product of vec len and N shouldn't overflow"),
                usize::MAX,
            )
        } else {
            // SAFETY:
            // - `cap * N` cannot overflow because the allocation is already in
            // the address space.
            // - Each `[T; N]` has `N` valid elements, so there are `len * N`
            // valid elements in the allocation.
            unsafe { (len.unchecked_mul(N), cap.unchecked_mul(N)) }
        };
        // SAFETY:
        // - `ptr` was allocated by `self`
        // - `ptr` is well-aligned because `[T; N]` has the same alignment as `T`.
        // - `new_cap` refers to the same sized allocation as `cap` because
        // `new_cap * size_of::<T>()` == `cap * size_of::<[T; N]>()`
        // - `len` <= `cap`, so `len * N` <= `cap * N`.
        unsafe { Vec::<T, A>::from_raw_parts_in(ptr.cast(), new_len, new_cap, alloc) }
    }
}

impl<T: Clone, A: Allocator> Vec<T, A> {
    #[cfg(not(no_global_oom_handling))]
    /// 用 value 的 `n` 份克隆来扩展这个向量。
    fn extend_with(&mut self, n: usize, value: T) {
        self.spec_extend_with(n, value);
    }
}

impl<T: PartialEq, A: Allocator> Vec<T, A> {
    /// 移除向量中连续重复的元素，判断是否重复依据的是
    /// [`PartialEq`] trait（特征）的实现。
    ///
    /// 如果向量已经排好序，这样做会移除所有的重复元素。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut vec = vec![1, 2, 2, 3, 2];
    ///
    /// vec.dedup();
    ///
    /// assert_eq!(vec, [1, 2, 3, 2]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn dedup(&mut self) {
        // Vectorize the process of finding first duplicate if possible
        if let Some(chunk_size) = dedup_simd_chunk_size::<T>() {
            // Unlike dedup_by, we don't guarantee the order
            // and time in which we call `PartialEq::eq`.
            let Some(first_duplicate) = find_first_duplicate(self.as_slice(), chunk_size) else {
                return;
            };

            // SAFETY: `1 <= first_duplicate < self.len()`
            unsafe {
                self.dedup_tail(|a, b| a == b, first_duplicate);
            }
        } else {
            self.dedup_by(|a, b| a == b);
        }
    }
}

const fn dedup_simd_chunk_size<T>() -> Option<usize> {
    // The minimal SIMD width on supported platforms
    #[allow(unused)]
    const SIMD_WIDTH: usize = 16;
    let size = size_of::<T>();

    // We only have SIMD implementations for these element sizes.
    if !matches!(size, 1 | 2 | 4 | 8) {
        return None;
    }

    let simd_width: Option<usize> = cfg_select! {
        all(target_arch = "arm", target_feature = "neon") => {
            // Packed 64-bit integer lane equality is unavailable on arm neon
            if size == 8 { None } else { Some(SIMD_WIDTH) }
        }

        all(target_arch = "aarch64", target_feature = "neon") => Some(SIMD_WIDTH),

        all(any(target_arch = "x86", target_arch = "x86_64"), target_feature = "sse4.1") => {
            Some(SIMD_WIDTH)
        }

        all(any(target_arch = "x86", target_arch = "x86_64"), target_feature = "sse2") => {
            // Packed 64-bit integer lane equality is only available on sse4.1
            if size == 8 { None } else { Some(SIMD_WIDTH) }
        }

        all(any(target_arch = "riscv32", target_arch = "riscv64"), target_feature = "v") => {
            Some(SIMD_WIDTH)
        }

        all(any(target_arch = "loongarch32", target_arch = "loongarch64"), target_feature = "lsx") => {
            Some(SIMD_WIDTH)
        }

        _ => None,
    };

    if let Some(simd_width) = simd_width { Some(simd_width * 2 / size) } else { None }
}

fn find_first_duplicate<T: PartialEq>(v: &[T], chunk_size: usize) -> Option<usize> {
    let len = v.len();
    if len <= 1 {
        return None;
    }

    let mut i = 1;

    // The scalar fallback path if the length is not long enough
    if len < chunk_size + 1 {
        while i < len {
            // It keeps the same comparison order as `dedup_tail`
            //
            // SAFETY: i always in range [1..len)
            if unsafe { v.get_unchecked(i) == v.get_unchecked(i - 1) } {
                return Some(i);
            }
            i += 1;
        }
        return None;
    }

    /// # <a id="safety"></a>安全要求
    /// - `start > 0` 且 `start + chunk_size <= v.len()`
    /// - `0 < chunk_size <= 32`
    #[inline(always)]
    unsafe fn find_duplicate<T: PartialEq>(
        v: &[T],
        start: usize,
        chunk_size: usize,
    ) -> Option<usize> {
        let mut mask: u32 = 0;
        debug_assert!(
            u32::BITS as usize >= chunk_size,
            "the bit width of mask must be greater than or equal to chunk_size"
        );
        for j in 0..chunk_size {
            // SAFETY: start + j always in range [1..v.len())
            let eq = unsafe { v.get_unchecked(start + j) == v.get_unchecked(start + j - 1) };
            mask |= (eq as u32) << j;
        }
        if mask != 0 {
            return Some(start + mask.trailing_zeros() as usize);
        }
        None
    }

    // This loop performs chunk_size comparisons in parallel without early exit,
    // which is what allows for SIMD optimization.
    while i + chunk_size <= len {
        // SAFETY: `i >= 1` and `i + chunk_size <= len`
        if let Some(duplicate) = unsafe { find_duplicate(v, i, chunk_size) } {
            return Some(duplicate);
        }
        i += chunk_size;
    }

    // This may check the same elements multiple times.
    // However we don't guarantee `PartialEq::eq` is only called once per pair.
    if i < len {
        let start = len - chunk_size;
        // SAFETY: `len - chunk_size >= 1` and `start + chunk_size <= len`
        if let Some(duplicate) = unsafe { find_duplicate(v, start, chunk_size) } {
            return Some(duplicate);
        }
    }

    None
}

////////////////////////////////////////////////////////////////////////////////
// Internal methods and functions
////////////////////////////////////////////////////////////////////////////////

// This function is no longer used internally (`from_elem_global` is used instead).
// It is only kept so as not to break a few crates who mistakenly used it at a
// time when we didn't have the ability to gate internal methods used by public macros.
#[doc(hidden)]
#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
// NOTE: the real deprecation version is the same as the stabilization version.
// I.e. it should never have been used even in version 1.0.
#[deprecated(since = "1.101.0", note = "use the `vec!` macro instead")]
pub fn from_elem<T: Clone>(elem: T, n: usize) -> Vec<T> {
    vec![elem; n]
}

// This function is required because it ensures the `vec_from_elem` diagnostic
// item is emitted, which is consumed by Clippy to detect calls to
// `vec![elem; n]`. We cannot add the item to `Vec::repeat` because then we
// would end up confusing Clippy.
#[doc(hidden)]
#[cfg(not(no_global_oom_handling))]
#[unstable(feature = "liballoc_internals", issue = "none")]
#[rustc_diagnostic_item = "vec_from_elem"]
pub fn from_elem_global<T: Clone>(elem: T, n: usize) -> Vec<T> {
    Vec::repeat(elem, n)
}

#[cfg(not(no_global_oom_handling))]
trait ExtendFromWithinSpec {
    /// # <a id="safety"></a>安全要求
    ///
    /// - `src` 必须是有效的索引
    /// - `self.capacity() - self.len()` 必须 `>= src.len()`
    unsafe fn spec_extend_from_within(&mut self, src: Range<usize>);
}

#[cfg(not(no_global_oom_handling))]
impl<T: Clone, A: Allocator> ExtendFromWithinSpec for Vec<T, A> {
    default unsafe fn spec_extend_from_within(&mut self, src: Range<usize>) {
        // SAFETY:
        // - len is increased only after initializing elements
        let (this, spare, len) = unsafe { self.split_at_spare_mut_with_len() };

        // SAFETY:
        // - caller guarantees that src is a valid index
        let to_clone = unsafe { this.get_unchecked(src) };

        iter::zip(to_clone, spare)
            .map(|(src, dst)| dst.write(src.clone()))
            // Note:
            // - Element was just initialized with `MaybeUninit::write`, so it's ok to increase len
            // - len is increased after each element to prevent leaks (see issue #82533)
            .for_each(|_| *len += 1);
    }
}

#[cfg(not(no_global_oom_handling))]
impl<T: TrivialClone, A: Allocator> ExtendFromWithinSpec for Vec<T, A> {
    unsafe fn spec_extend_from_within(&mut self, src: Range<usize>) {
        let count = src.len();
        {
            let (init, spare) = self.split_at_spare_mut();

            // SAFETY:
            // - caller guarantees that `src` is a valid index
            let source = unsafe { init.get_unchecked(src) };

            // SAFETY:
            // - Both pointers are created from unique slice references (`&mut [_]`)
            //   so they are valid and do not overlap.
            // - Elements implement `TrivialClone` so this is equivalent to calling
            //   `clone` on every one of them.
            // - `count` is equal to the len of `source`, so source is valid for
            //   `count` reads
            // - `.reserve(count)` guarantees that `spare.len() >= count` so spare
            //   is valid for `count` writes
            unsafe { ptr::copy_nonoverlapping(source.as_ptr(), spare.as_mut_ptr() as _, count) };
        }

        // SAFETY:
        // - The elements were just initialized by `copy_nonoverlapping`
        self.len += count;
    }
}

////////////////////////////////////////////////////////////////////////////////
// Common trait implementations for Vec
////////////////////////////////////////////////////////////////////////////////

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T, A: Allocator> ops::Deref for Vec<T, A> {
    type Target = [T];

    #[inline]
    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T, A: Allocator> ops::DerefMut for Vec<T, A> {
    #[inline]
    fn deref_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

#[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl<T, A: Allocator> ops::DerefPure for Vec<T, A> {}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Clone, A: Allocator + Clone> Clone for Vec<T, A> {
    /// 通过深拷贝（连同元素内部的数据一起复制）一个现有 `Vec` 的内容，来创建一个新的 `Vec`。
    ///
    /// 这个方法会分配一个新的 `Vec`，并把 `self` 的所有内容都 `clone`
    /// 到其中。复制出来的 `Vec` 的容量不强制要求和原来那个的
    /// 容量相同。
    fn clone(&self) -> Self {
        let alloc = self.allocator().clone();
        <[T]>::to_vec_in(self, alloc)
    }

    /// 用 `source` 内容的一份克隆覆盖 `self` 的内容。
    ///
    /// 我们更推荐用这个方法，而不是直接把 `source.clone()` 赋值给 `self`，
    /// 因为只要有可能，它就能避免重新分配内存。此外，如果元素类型
    /// `T` 重写了 `clone_from()`，它还会复用 `self` 的各个
    /// 元素占用的资源。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = vec![5, 6, 7];
    /// let mut y = vec![8, 9, 10];
    /// let yp: *const i32 = y.as_ptr();
    ///
    /// y.clone_from(&x);
    ///
    /// // The value is the same
    /// assert_eq!(x, y);
    ///
    /// // And no reallocation occurred
    /// assert_eq!(yp, y.as_ptr());
    /// ```
    fn clone_from(&mut self, source: &Self) {
        crate::slice::SpecCloneIntoVec::clone_into(source.as_slice(), self);
    }
}

/// 向量的哈希值和它对应切片的哈希值相同，
/// 这是 `core::borrow::Borrow` 的实现所要求的。
///
/// ```
/// use std::hash::BuildHasher;
///
/// let b = std::hash::RandomState::new();
/// let v: Vec<u8> = vec![0xa8, 0x3c, 0x09];
/// let s: &[u8] = &[0xa8, 0x3c, 0x09];
/// assert_eq!(b.hash_one(v), b.hash_one(s));
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Hash, A: Allocator> Hash for Vec<T, A> {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        Hash::hash(&**self, state)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const impl<T, I: [const] SliceIndex<[T]>, A: Allocator> Index<I> for Vec<T, A> {
    type Output = I::Output;

    #[inline]
    fn index(&self, index: I) -> &Self::Output {
        Index::index(&**self, index)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const impl<T, I: [const] SliceIndex<[T]>, A: Allocator> IndexMut<I> for Vec<T, A> {
    #[inline]
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        IndexMut::index_mut(&mut **self, index)
    }
}

/// 把一个迭代器（逐个提供元素的工具）收集到一个 Vec 中，通常是通过 [`Iterator::collect()`] 来调用的
///
/// # <a id="allocation-behavior"></a>分配行为
///
/// 一般来说，`Vec` 不保证采用任何特定的增长策略或分配策略。
/// 这一点同样适用于这个 trait 实现。
///
/// **注意：**这一节讲的是实现细节，因此不受
/// 稳定性保证的约束。
///
/// Vec 可能使用下面任何一种策略，也可能一种都不用，
/// 具体取决于传进来的迭代器：
///
/// * 根据 [`Iterator::size_hint()`] 预先分配内存
///   * 如果元素的数量不在所给的上下界之内，就引发 panic
/// * 使用一种均摊（把偶尔的大开销平均分摊到每次操作上）的增长策略，类似于一次只 `pushing` 一个元素
/// * 直接在迭代器背后的那块原有内存上就地迭代
///
/// 最后一种情况值得留意。它是一种优化，在很多情况下能减少峰值内存
/// 占用，并改善缓存局部性（数据放得集中，读取更快）。但是，如果创建的内存块很大、存活时间又很短，
/// 却只收集了其中一小部分元素，多出来的容量后来也用不上，
/// 而且得到的 `Vec` 又被移动到一个存活时间更长的结构里，那么这种优化就可能让那块很大的
/// 内存活得比需要的更久，结果反而增加内存
/// 占用。
///
/// 如果这成了问题，可以用 [`Vec::shrink_to()`]、
/// [`Vec::shrink_to_fit()`]，或者改成收集到 [`Box<[T]>`][owned slice] 里，这样还能额外缩小
/// 那个存活时间很长的结构的大小。
///
/// [owned slice]: Box
///
/// ```rust
/// # use std::sync::Mutex;
/// static LONG_LIVED: Mutex<Vec<Vec<u16>>> = Mutex::new(Vec::new());
///
/// for i in 0..10 {
///     let big_temporary: Vec<u16> = (0..1024).collect();
///     // discard most items
///     let mut result: Vec<_> = big_temporary.into_iter().filter(|i| i % 100 == 0).collect();
///     // without this a lot of unused capacity might be moved into the global
///     result.shrink_to_fit();
///     LONG_LIVED.lock().unwrap().push(result);
/// }
/// ```
#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<T> FromIterator<T> for Vec<T> {
    #[inline]
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Vec<T> {
        <Self as SpecFromIter<T, I::IntoIter>>::from_iter(iter.into_iter())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, A: Allocator> IntoIterator for Vec<T, A> {
    type Item = T;
    type IntoIter = IntoIter<T, A>;

    /// 创建一个消耗型迭代器（会取得向量里所有元素的所有权），也就是说，它会把每个值从
    /// 向量中移出去（从开头到末尾）。调用这个方法后，就不能再使用
    /// 这个向量了。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let v = vec!["a".to_string(), "b".to_string()];
    /// let mut v_iter = v.into_iter();
    ///
    /// let first_element: Option<String> = v_iter.next();
    ///
    /// assert_eq!(first_element, Some("a".to_string()));
    /// assert_eq!(v_iter.next(), Some("b".to_string()));
    /// assert_eq!(v_iter.next(), None);
    /// ```
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        let me = ManuallyDrop::new(self);
        // ignore-tidy-undocumented-unsafe
        unsafe {
            let alloc = ManuallyDrop::new(ptr::read(me.allocator()));
            let buf = me.buf.non_null();
            let begin = buf.as_ptr();
            let end = if T::IS_ZST {
                begin.wrapping_byte_add(me.len())
            } else {
                begin.add(me.len()) as *const T
            };
            let cap = me.buf.capacity();
            IntoIter { buf, phantom: PhantomData, cap, alloc, ptr: buf, end }
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T, A: Allocator> IntoIterator for &'a Vec<T, A> {
    type Item = &'a T;
    type IntoIter = slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T, A: Allocator> IntoIterator for &'a mut Vec<T, A> {
    type Item = &'a mut T;
    type IntoIter = slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<T, A: Allocator> Extend<T> for Vec<T, A> {
    #[inline]
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        <Self as SpecExtend<T, I::IntoIter>>::spec_extend(self, iter.into_iter())
    }

    #[inline]
    fn extend_one(&mut self, item: T) {
        self.push(item);
    }

    #[inline]
    fn extend_reserve(&mut self, additional: usize) {
        self.reserve(additional);
    }

    #[inline]
    unsafe fn extend_one_unchecked(&mut self, item: T) {
        // SAFETY: Our preconditions ensure the space has been reserved, and `extend_reserve` is implemented correctly.
        unsafe {
            let len = self.len();
            ptr::write(self.as_mut_ptr().add(len), item);
            self.set_len(len + 1);
        }
    }
}

impl<T, A: Allocator> Vec<T, A> {
    // leaf method to which various SpecFrom/SpecExtend implementations delegate when
    // they have no further optimizations to apply
    #[cfg(not(no_global_oom_handling))]
    fn extend_desugared<I: Iterator<Item = T>>(&mut self, mut iterator: I) {
        // This is the case for a general iterator.
        //
        // This function should be the moral equivalent of:
        //
        //      for item in iterator {
        //          self.push(item);
        //      }
        while let Some(element) = iterator.next() {
            let len = self.len();
            if len == self.capacity() {
                let (lower, _) = iterator.size_hint();
                self.reserve(lower.saturating_add(1));
            }
            // ignore-tidy-undocumented-unsafe
            unsafe {
                ptr::write(self.as_mut_ptr().add(len), element);
                // Since next() executes user code which can panic we have to bump the length
                // after each step.
                // NB can't overflow since we would have had to alloc the address space
                self.set_len(len + 1);
            }
        }
    }

    // specific extend for `TrustedLen` iterators, called both by the specializations
    // and internal places where resolving specialization makes compilation slower
    #[cfg(not(no_global_oom_handling))]
    fn extend_trusted(&mut self, iterator: impl iter::TrustedLen<Item = T>) {
        let (low, high) = iterator.size_hint();
        if let Some(additional) = high {
            debug_assert_eq!(
                low,
                additional,
                "TrustedLen iterator's size hint is not exact: {:?}",
                (low, high)
            );
            self.reserve(additional);
            let ptr = self.as_mut_ptr();
            let mut local_len = SetLenOnDrop::new(&mut self.len);
            // ignore-tidy-undocumented-unsafe
            unsafe {
                iterator.for_each(move |element| {
                    ptr::write(ptr.add(local_len.current_len()), element);
                    // Since the loop executes user code which can panic we have to update
                    // the length every step to correctly drop what we've written.
                    // NB can't overflow since we would have had to alloc the address space
                    local_len.increment_len(1);
                });
            }
        } else {
            // Per TrustedLen contract a `None` upper bound means that the iterator length
            // truly exceeds usize::MAX, which would eventually lead to a capacity overflow anyway.
            // Since the other branch already panics eagerly (via `reserve()`) we do the same here.
            // This avoids additional codegen for a fallback code path which would eventually
            // panic anyway.
            panic!("capacity overflow");
        }
    }

    /// 创建一个拼接（splice）迭代器，它会把向量中指定的范围
    /// 替换成给定的 `replace_with` 迭代器产生的元素，并逐个交出被移除的那些元素。
    /// `replace_with` 的长度不需要和 `range` 相同。
    ///
    /// 即使 `Splice` 迭代器在被丢弃之前没有被消费完（没有取完元素），`range` 也照样会被移除。
    ///
    /// 会从向量中移除多少个元素是没有明确规定的（当
    /// `Splice` 值被泄漏时）。
    ///
    /// 输入的迭代器 `replace_with` 只有在 `Splice` 值被丢弃时才会被消费。
    ///
    /// 在下列情况下，这样做是最优的：
    ///
    /// * 尾部（向量中位于 `range` 之后的元素）为空，
    /// * 或者 `replace_with` 产生的元素个数少于或等于 `range` 的长度
    /// * 或者它的 `size_hint()` 的下界是准确的。
    ///
    /// 否则，就会分配一个临时向量，并且尾部元素要被移动两次。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果范围的 `start_bound > end_bound`，或者范围在某一端有边界，
    /// 而且这个边界超出了向量的长度，就会引发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = vec![1, 2, 3, 4];
    /// let new = [7, 8, 9];
    /// let u: Vec<_> = v.splice(1..3, new).collect();
    /// assert_eq!(v, [1, 7, 8, 9, 4]);
    /// assert_eq!(u, [2, 3]);
    /// ```
    ///
    /// 用 `splice` 在向量中的指定位置高效地插入新元素，
    /// 这个位置由一个空范围指出：
    ///
    /// ```
    /// let mut v = vec![1, 5];
    /// let new = [2, 3, 4];
    /// v.splice(1..1, new);
    /// assert_eq!(v, [1, 2, 3, 4, 5]);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "vec_splice", since = "1.21.0")]
    pub fn splice<R, I>(&mut self, range: R, replace_with: I) -> Splice<'_, I::IntoIter, A>
    where
        A: AllocatorNightly,
        R: RangeBounds<usize>,
        I: IntoIterator<Item = T>,
    {
        Splice { drain: self.drain(range), replace_with: replace_with.into_iter() }
    }

    /// 创建一个迭代器，它用一个闭包（可以作为参数传递的小函数）来判断范围内的某个元素是否应该被移除。
    ///
    /// 如果闭包返回 `true`，这个元素就会从向量中移除，
    /// 并被交出来。如果闭包返回 `false`，或者引发了 panic，这个元素
    /// 会留在向量里，不会被交出来。
    ///
    /// 只有落在给定范围内的元素才会被考虑取出，但是
    /// 只要有元素被取出了，范围之后的所有元素仍然需要被移动。
    ///
    /// 如果返回的 `ExtractIf` 没有被用完，例如因为它还没有迭代就被丢弃，
    /// 或者迭代提前中止了，那么剩下的元素会被保留下来。
    /// 如果你不需要返回的迭代器，请用 `extract_if().for_each(drop)`，
    /// 或者，如果你也不需要限定范围，可以用 [`retain_mut`] 并把判断条件反过来写（取反）。
    ///
    /// [`retain_mut`]: Vec::retain_mut
    ///
    /// 使用这个方法，效果等同于下面这段代码：
    ///
    /// ```
    /// # let some_predicate = |x: &mut i32| { *x % 2 == 1 };
    /// # let mut vec = vec![0, 1, 2, 3, 4, 5, 6];
    /// # let mut vec2 = vec.clone();
    /// # let range = 1..5;
    /// let mut i = range.start;
    /// let end_items = vec.len() - range.end;
    /// # let mut extracted = vec![];
    ///
    /// while i < vec.len() - end_items {
    ///     if some_predicate(&mut vec[i]) {
    ///         let val = vec.remove(i);
    ///         // your code here
    /// #         extracted.push(val);
    ///     } else {
    ///         i += 1;
    ///     }
    /// }
    ///
    /// # let extracted2: Vec<_> = vec2.extract_if(range, some_predicate).collect();
    /// # assert_eq!(vec, vec2);
    /// # assert_eq!(extracted, extracted2);
    /// ```
    ///
    /// 不过 `extract_if` 用起来更简单。`extract_if` 也更高效，
    /// 因为它可以一次性批量地把数组中后面的元素往前挪。
    ///
    /// 另外，这个迭代器让你可以在闭包里修改每个元素的
    /// 值，无论你选择保留还是移除它。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `range` 越界，就会引发 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 把一个向量拆成偶数和奇数两部分，并复用原来的向量：
    ///
    /// ```
    /// let mut numbers = vec![1, 2, 3, 4, 5, 6, 8, 9, 11, 13, 14, 15];
    ///
    /// let evens = numbers.extract_if(.., |x| *x % 2 == 0).collect::<Vec<_>>();
    /// let odds = numbers;
    ///
    /// assert_eq!(evens, vec![2, 4, 6, 8, 14]);
    /// assert_eq!(odds, vec![1, 3, 5, 9, 11, 13, 15]);
    /// ```
    ///
    /// 利用范围参数，只处理向量的一部分：
    ///
    /// ```
    /// let mut items = vec![0, 0, 0, 0, 0, 0, 0, 1, 2, 1, 2, 1, 2];
    /// let ones = items.extract_if(7.., |x| *x == 1).collect::<Vec<_>>();
    /// assert_eq!(items, vec![0, 0, 0, 0, 0, 0, 0, 2, 2, 2]);
    /// assert_eq!(ones.len(), 3);
    /// ```
    #[stable(feature = "extract_if", since = "1.87.0")]
    pub fn extract_if<F, R>(&mut self, range: R, filter: F) -> ExtractIf<'_, T, F, A>
    where
        A: AllocatorNightly,
        F: FnMut(&mut T) -> bool,
        R: RangeBounds<usize>,
    {
        ExtractIf::new(self, filter, range)
    }
}

/// 这是一个 Extend 实现：它会先把元素从引用中复制出来，然后再压入 Vec。
///
/// 这个实现针对切片迭代器有专门的处理，此时它会用 [`copy_from_slice`] 来
/// 一次性追加整个切片。
///
/// [`copy_from_slice`]: slice::copy_from_slice
#[cfg(not(no_global_oom_handling))]
#[stable(feature = "extend_ref", since = "1.2.0")]
impl<'a, T: Copy + 'a, A: Allocator> Extend<&'a T> for Vec<T, A> {
    fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
        self.spec_extend(iter.into_iter())
    }

    #[inline]
    fn extend_one(&mut self, &item: &'a T) {
        self.push(item);
    }

    #[inline]
    fn extend_reserve(&mut self, additional: usize) {
        self.reserve(additional);
    }

    #[inline]
    unsafe fn extend_one_unchecked(&mut self, &item: &'a T) {
        // SAFETY: Our preconditions ensure the space has been reserved, and `extend_reserve` is implemented correctly.
        unsafe {
            let len = self.len();
            ptr::write(self.as_mut_ptr().add(len), item);
            self.set_len(len + 1);
        }
    }
}

/// 实现向量的比较，比较时采用[字典序](Ord#lexicographical-comparison)（像查词典那样逐个比较）。
#[stable(feature = "rust1", since = "1.0.0")]
impl<T, A1, A2> PartialOrd<Vec<T, A2>> for Vec<T, A1>
where
    T: PartialOrd,
    A1: Allocator,
    A2: Allocator,
{
    #[inline]
    fn partial_cmp(&self, other: &Vec<T, A2>) -> Option<Ordering> {
        PartialOrd::partial_cmp(&**self, &**other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Eq, A: Allocator> Eq for Vec<T, A> {}

/// 实现向量之间先后顺序的比较，比较时采用[字典序](Ord#lexicographical-comparison)（像查词典那样逐个比较）。
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Ord, A: Allocator> Ord for Vec<T, A> {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        Ord::cmp(&**self, &**other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_heap", issue = "79597")]
const unsafe impl<#[may_dangle] T: [const] Destruct, A: [const] Allocator + [const] Destruct> Drop
    for Vec<T, A>
{
    fn drop(&mut self) {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            // use drop for [T]
            // use a raw slice to refer to the elements of the vector as weakest necessary type;
            // could avoid questions of validity in certain cases
            self.as_mut_ptr().cast_slice(self.len).drop_in_place()
        }
        // RawVec handles deallocation
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<T> Default for Vec<T> {
    /// 创建一个空的 `Vec<T>`。
    ///
    /// 在往这个向量里压入元素之前，它不会分配内存。
    fn default() -> Vec<T> {
        Vec::new()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: fmt::Debug, A: Allocator> fmt::Debug for Vec<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, A: Allocator> AsRef<Vec<T, A>> for Vec<T, A> {
    fn as_ref(&self) -> &Vec<T, A> {
        self
    }
}

#[stable(feature = "vec_as_mut", since = "1.5.0")]
impl<T, A: Allocator> AsMut<Vec<T, A>> for Vec<T, A> {
    fn as_mut(&mut self) -> &mut Vec<T, A> {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, A: Allocator> AsRef<[T]> for Vec<T, A> {
    fn as_ref(&self) -> &[T] {
        self
    }
}

#[stable(feature = "vec_as_mut", since = "1.5.0")]
impl<T, A: Allocator> AsMut<[T]> for Vec<T, A> {
    fn as_mut(&mut self) -> &mut [T] {
        self
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Clone> From<&[T]> for Vec<T> {
    /// 分配一个 `Vec<T>`，并通过克隆 `s` 的元素把它填满。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(Vec::from(&[1, 2, 3][..]), vec![1, 2, 3]);
    /// ```
    fn from(s: &[T]) -> Vec<T> {
        s.to_vec()
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "vec_from_mut", since = "1.19.0")]
impl<T: Clone> From<&mut [T]> for Vec<T> {
    /// 分配一个 `Vec<T>`，并通过克隆 `s` 的元素把它填满。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(Vec::from(&mut [1, 2, 3][..]), vec![1, 2, 3]);
    /// ```
    fn from(s: &mut [T]) -> Vec<T> {
        s.to_vec()
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "vec_from_array_ref", since = "1.74.0")]
impl<T: Clone, const N: usize> From<&[T; N]> for Vec<T> {
    /// 分配一个 `Vec<T>`，并通过克隆 `s` 的元素把它填满。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(Vec::from(&[1, 2, 3]), vec![1, 2, 3]);
    /// ```
    fn from(s: &[T; N]) -> Vec<T> {
        Self::from(s.as_slice())
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "vec_from_array_ref", since = "1.74.0")]
impl<T: Clone, const N: usize> From<&mut [T; N]> for Vec<T> {
    /// 分配一个 `Vec<T>`，并通过克隆 `s` 的元素把它填满。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(Vec::from(&mut [1, 2, 3]), vec![1, 2, 3]);
    /// ```
    fn from(s: &mut [T; N]) -> Vec<T> {
        Self::from(s.as_mut_slice())
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "vec_from_array", since = "1.44.0")]
impl<T, const N: usize> From<[T; N]> for Vec<T> {
    /// 分配一个 `Vec<T>`，并把 `s` 的元素移动到里面。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(Vec::from([1, 2, 3]), vec![1, 2, 3]);
    /// ```
    fn from(s: [T; N]) -> Vec<T> {
        <[T]>::into_vec(Box::new(s))
    }
}

#[stable(feature = "vec_from_cow_slice", since = "1.14.0")]
impl<'a, T> From<Cow<'a, [T]>> for Vec<T>
where
    [T]: ToOwned<Owned = Vec<T>>,
{
    /// 把一个写时复制（clone-on-write，只在需要修改时才复制一份）的切片转换成向量。
    ///
    /// 如果 `s` 本来就拥有一个 `Vec<T>`，会直接把它返回。
    /// 如果 `s` 借用的是一个切片，就会分配一个新的 `Vec<T>`，
    /// 并通过克隆 `s` 的元素把它填满。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # use std::borrow::Cow;
    /// let o: Cow<'_, [i32]> = Cow::Owned(vec![1, 2, 3]);
    /// let b: Cow<'_, [i32]> = Cow::Borrowed(&[1, 2, 3]);
    /// assert_eq!(Vec::from(o), Vec::from(b));
    /// ```
    fn from(s: Cow<'a, [T]>) -> Vec<T> {
        s.into_owned()
    }
}

#[stable(feature = "vec_from_box", since = "1.18.0")]
impl<T, A: Allocator> From<Box<[T], A>> for Vec<T, A> {
    /// 把盒装切片（用盒子管理的一段连续数据）转换成向量，做法是把已有的堆内存（在堆上申请的那块内存）的
    /// 所有权（负责管理它的资格）转移过来。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let b: Box<[i32]> = vec![1, 2, 3].into_boxed_slice();
    /// assert_eq!(Vec::from(b), vec![1, 2, 3]);
    /// ```
    fn from(s: Box<[T], A>) -> Self {
        s.into_vec()
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "box_from_vec", since = "1.20.0")]
impl<T, A: Allocator> From<Vec<T, A>> for Box<[T], A> {
    /// 把向量转换成盒装切片。
    ///
    /// 这等同于 [`Vec::into_boxed_slice`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(Box::from(vec![1, 2, 3]), vec![1, 2, 3].into_boxed_slice());
    /// ```
    fn from(v: Vec<T, A>) -> Self {
        v.into_boxed_slice()
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl From<&str> for Vec<u8> {
    /// 分配一个 `Vec<u8>`，并用一个 UTF-8 字符串填充它。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(Vec::from("123"), vec![b'1', b'2', b'3']);
    /// ```
    fn from(s: &str) -> Vec<u8> {
        From::from(s.as_bytes())
    }
}

#[stable(feature = "array_try_from_vec", since = "1.48.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: [const] Destruct, A: [const] Allocator + [const] Destruct, const N: usize>
    TryFrom<Vec<T, A>> for [T; N]
{
    type Error = Vec<T, A>;

    /// 把 `Vec<T>` 的全部内容作为一个数组取出，
    /// 前提是它的大小恰好与所请求的数组相同。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(vec![1, 2, 3].try_into(), Ok([1, 2, 3]));
    /// assert_eq!(<Vec<i32>>::new().try_into(), Ok([]));
    /// ```
    ///
    /// 如果长度不匹配，输入会放在 `Err` 里返回：
    /// ```
    /// let r: Result<[i32; 4], _> = (0..10).collect::<Vec<_>>().try_into();
    /// assert_eq!(r, Err(vec![0, 1, 2, 3, 4, 5, 6, 7, 8, 9]));
    /// ```
    ///
    /// 如果你只取 `Vec<T>` 的前缀（开头的一段）也能接受，
    /// 可以先调用 [`.truncate(N)`](Vec::truncate)。
    /// ```
    /// let mut v = String::from("hello world").into_bytes();
    /// v.sort();
    /// v.truncate(2);
    /// let [a, b]: [_; 2] = v.try_into().unwrap();
    /// assert_eq!(a, b' ');
    /// assert_eq!(b, b'd');
    /// ```
    fn try_from(mut vec: Vec<T, A>) -> Result<[T; N], Vec<T, A>> {
        if vec.len() != N {
            return Err(vec);
        }

        // SAFETY: `.set_len(0)` is always sound.
        unsafe { vec.set_len(0) };

        // SAFETY: A `Vec`'s pointer is always aligned properly, and
        // the alignment the array needs is the same as the items.
        // We checked earlier that we have sufficient items.
        // The items will not double-drop as the `set_len`
        // tells the `Vec` not to also drop them.
        let array = unsafe { ptr::read(vec.as_ptr() as *const [T; N]) };
        Ok(array)
    }
}
