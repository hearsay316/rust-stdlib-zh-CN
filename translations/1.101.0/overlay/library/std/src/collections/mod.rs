//! 集合类型。
//!
//! Rust 的标准集合库为最常见的通用编程数据结构提供了高效的
//! 实现。通过使用这些
//! 标准实现，两个库之间应该就有可能
//! 通信，而不需要进行大量的数据转换。
//!
//! 先把最重要的事说了：你多半应该直接用 [`Vec`] 或 [`HashMap`]。
//! 这两个集合覆盖了通用数据存储和
//! 处理的大多数用法。它们做自己擅长的事情做得特别出色。标准库里所有其他的
//! 集合都有一些特定的用法，在这些用法里它们是
//! 最佳选择，但相比之下这些用法差不多算是*小众*的。
//! 即使 `Vec` 和 `HashMap` 在技术上并不是最优的，作为起步它们大概也是
//! 足够好的选择。
//!
//! Rust 的集合可以分成四大类：
//!
//! * 序列：[`Vec`]、[`VecDeque`]、[`LinkedList`]
//! * 映射：[`HashMap`]、[`BTreeMap`]
//! * 集合：[`HashSet`]、[`BTreeSet`]
//! * 其他：[`BinaryHeap`]
//!
//! # <a id="when-should-you-use-which-collection"></a>什么时候应该用哪种集合？
//!
//! 下面是对什么时候应该考虑每种集合的相当高层次、快速的概述。
//! 对各个集合的优缺点的
//! 详细讨论可以在它们各自的文档页面里找到。
//!
//! ### <a id="use-a-vec-when"></a>在下面这些情况下用 [`Vec`]：
//! * 你想把一些项收集起来，之后再去处理或者发往别处，并且
//!   不关心实际存储的值有什么性质。
//! * 你想要一个按特定顺序排列的元素序列，并且只会
//!   在末尾（或接近末尾的地方）追加。
//! * 你想要一个栈。
//! * 你想要一个大小可以调整的数组。
//! * 你想要一个在堆上分配的数组。
//!
//! ### <a id="use-a-vecdeque-when"></a>在下面这些情况下用 [`VecDeque`]：
//! * 你想要一个 [`Vec`]，它支持在序列的
//!   两端高效地插入。
//! * 你想要一个队列。
//! * 你想要一个双端队列（deque）。
//!
//! ### <a id="use-a-linkedlist-when"></a>在下面这些情况下用 [`LinkedList`]：
//! * 你想要一个大小未知的 [`Vec`] 或 [`VecDeque`]，并且不能容忍
//!   均摊开销（偶尔出现的一次较慢的操作）。
//! * 你想要高效地拆分和拼接列表。
//! * 你*绝对*确定自己*真的*、*确实*想要一个
//!   双向链表。
//!
//! ### <a id="use-a-hashmap-when"></a>在下面这些情况下用 [`HashMap`]：
//! * 你想把任意的键和任意的值关联起来。
//! * 你想要一个缓存。
//! * 你想要一个映射，不需要任何额外的功能。
//!
//! ### <a id="use-a-btreemap-when"></a>在下面这些情况下用 [`BTreeMap`]：
//! * 你想要一个按键排序的映射。
//! * 你想要能够按需获取一个范围内的条目。
//! * 你关心最小或最大的键值对是什么。
//! * 你想找出比某个东西更小或更大的键中最
//!   大或最小的那个。
//!
//! ### <a id="use-the-set-variant-of-any-of-these-maps-when"></a>在下面这些情况下用上面这些 `Map` 的 `Set` 变体：
//! * 你只是想记住自己见过哪些键。
//! * 没有什么有意义的值可以和你的键关联。
//! * 你只是想要一个集合。
//!
//! ### <a id="use-a-binaryheap-when"></a>在下面这些情况下用 [`BinaryHeap`]：
//!
//! * 你想存储一堆元素，但在任何时刻都只想处理其中
//!   “最大的”或“最重要的”那一个。
//! * 你想要一个优先队列。
//!
//! # <a id="performance"></a>性能
//!
//! 为手头的任务选择合适的集合，需要了解每种集合
//! 擅长什么。这里我们简要总结各种集合在某些
//! 重要操作上的性能。更多细节
//! 请参阅每种类型的文档，并注意对于某些集合，
//! 实际方法的名称可能和下面的表格不同。
//!
//! 在整篇文档中，我们对操作的记号
//! 遵循下面这些约定：
//!
//! * 集合的大小用 `n` 表示。
//! * 如果涉及第二个集合，它的大小用 `m` 表示。
//! * 项的下标用 `i` 表示。
//! * 具有*均摊*开销的操作后面带有 `*`。
//! * 具有*期望*开销的操作后面带有 `~`。
//!
//! 调用往集合里添加东西的操作，偶尔会需要
//! 调整集合的大小——这是一个额外的操作，需要 *O*(*n*) 时间。
//!
//! *均摊*开销是这样计算的：把这种调整大小的操作的时间开销
//! *摊到足够长的一系列操作上*。由于集合调整大小是零星发生的，
//! 单个操作可能更慢或者更快，不过每个操作的平均开销会趋近于
//! 均摊
//! 开销。
//!
//! Rust 的集合从不会自动缩小，所以移除操作没有
//! 均摊开销。
//!
//! [`HashMap`] 使用的是*期望*开销。理论上，它有可能表现出
//! 明显差于期望开销的性能，尽管这非常不可能发生。这是因为 [`HashMap`] 所用的哈希具有概率性质——
//! 也就是说，对于某个输入的键，有可能产生重复的哈希值，
//! 这会
//! 需要额外的计算来纠正。
//!
//! ## <a id="cost-of-collection-operations"></a>集合操作的开销
//!
//!
//! |                  | get(i)（获取）      | insert(i)（插入）      | remove(i)（移除）      | append(Vec(m))（追加） | split_off(i)（拆分）   | range（范围）   | append（追加） |
//! |----------------|------------------------|-------------------------|------------------------|-------------------|------------------------|-----------------|--------------|
//! | [`Vec`]        | *O*(1)                 | *O*(*n*-*i*)*           | *O*(*n*-*i*)           | *O*(*m*)*         | *O*(*n*-*i*)           | 不适用          | 不适用        |
//! | [`VecDeque`]   | *O*(1)                 | *O*(min(*i*, *n*-*i*))* | *O*(min(*i*, *n*-*i*)) | *O*(*m*)*         | *O*(min(*i*, *n*-*i*)) | 不适用          | 不适用        |
//! | [`LinkedList`] | *O*(min(*i*, *n*-*i*)) | *O*(min(*i*, *n*-*i*))  | *O*(min(*i*, *n*-*i*)) | *O*(1)            | *O*(min(*i*, *n*-*i*)) | 不适用          | 不适用        |
//! | [`HashMap`]    | *O*(1)~                | *O*(1)~*                | *O*(1)~                | 不适用            | 不适用                  | 不适用          | 不适用        |
//! | [`BTreeMap`]   | *O*(log(*n*))          | *O*(log(*n*))           | *O*(log(*n*))          | 不适用            | 不适用                  | *O*(log(*n*))   | *O*(*n*+*m*) |
//!
//! 注意，在开销相同的情况下，[`Vec`] 一般会比
//! [`VecDeque`] 快，而 [`VecDeque`] 一般会比
//! [`LinkedList`] 快。
//!
//! 对于集合（Set），所有操作的开销和等价的映射（Map）操作相同。
//!
//! # <a id="correct-and-efficient-usage-of-collections"></a>正确且高效地使用集合
//!
//! 当然，知道哪种集合适合手头的任务，并不
//! 意味着你马上就能正确地使用它。这里有一些简短的提示，
//! 讲的是一般如何高效且正确地使用标准集合。如果你
//! 想了解某个特定集合具体怎么用，请查阅
//! 它的文档，里面有详细的讨论和代码示例。
//!
//! ## <a id="capacity-management"></a>容量管理
//!
//! 很多集合都提供了几个和“容量”有关的
//! 构造函数和方法。这些集合一般是建立在一个数组之上的。
//! 最理想的情况是，这个数组的大小刚好只够放下
//! 集合里存储的元素，但让集合做到这一点会
//! 非常低效。如果底层数组在任何时候都刚好是合适的大小，
//! 那么每次插入一个元素时，集合都不得不
//! 扩大数组来装下它。由于在大多数计算机上内存分配和管理的方式，
//! 这几乎肯定需要分配一个全新的
//! 数组，并把每一个元素从旧数组复制到新数组里。
//! 希望你能看出，每次操作都这样做
//! 不会很高效。
//!
//! 因此，大多数集合使用一种*均摊*的分配策略。它们
//! 一般会让自己保有相当多未被占用的空间，这样它们
//! 只需要偶尔扩大一次。当它们确实要扩大时，会分配一个
//! 大得多的数组来把元素移过去，这样要过
//! 一段时间才会需要再次扩大。虽然这个策略总体上很好，
//! 但如果集合*永远*都不需要调整它的底层
//! 数组，那就更好了。不幸的是，集合自己没有足够的
//! 信息来做到这一点。因此，这要靠我们程序员来给
//! 它提示。
//!
//! 任何 `with_capacity` 构造函数都会让集合为
//! 指定数量的元素分配足够的空间。最理想的情况是刚好为
//! 那么多元素分配，但一些实现细节可能会阻止
//! 这一点。细节请参阅各个集合的文档。一般来说，
//! 当你确切知道会插入多少个元素时，请使用 `with_capacity`；
//! 至少要对这个数字有一个合理的上界。
//!
//! 当预计会有大量元素涌进来时，可以用 `reserve` 这一族的
//! 方法来提示集合应该为即将到来的项腾出
//! 多少空间。和 `with_capacity` 一样，
//! 这些方法的确切行为取决于具体所用的集合。
//!
//! 为了获得最佳性能，集合一般会避免缩小
//! 自己缩小。如果你认为一个集合不久之后不会再包含更多的
//! 元素，或者确实很需要那块内存，`shrink_to_fit` 方法会让
//! 集合把底层数组缩小到能装下其元素的
//! 最小大小。
//!
//! 最后，如果你想知道一个集合的实际
//! 容量是多少，大多数集合都提供了一个 `capacity` 方法来按需查询这个
//! 信息。这对于调试很有用，也可以
//! 和 `reserve` 系列方法配合使用。
//!
//! ## <a id="iterators"></a>迭代器
//!
//! [迭代器][crate::iter]
//! 是 Rust 的标准库里到处使用的一种强大而稳健的机制。迭代器以一种通用的、
//! 安全、高效且方便的方式提供一个值的序列。迭代器的
//! 内容通常是
//! *惰性*求值的，所以只有真正需要的值才会
//! 被真正产出，也不需要为了临时存储它们而进行任何分配。
//! 迭代器主要用 `for` 循环来消费，
//! 不过很多函数也接受迭代器，
//! 只要是需要一个集合或值序列的地方。
//!
//! 所有的标准集合都提供了几个迭代器，用来对它们的内容进行
//! 批量操作。几乎每个集合都应该提供的三个主要迭代器是
//! `iter`、`iter_mut` 和 `into_iter`。
//! 在某些集合上，提供这些迭代器是不健全的或者
//! 不合理的，这些集合就不提供其中的一些。
//!
//! `iter` 提供一个迭代器，它以最“自然”的顺序产出指向集合全部内容的不可变引用。
//! 对于像 [`Vec`] 这样的序列集合，这意味着
//! 项会按下标从 0 开始递增的顺序被产出。对于像
//! [`BTreeMap`] 这样有序的集合，这意味着项
//! 会按排序的顺序被产出。对于像 [`HashMap`] 这样的无序集合，
//! 项会按内部表示觉得最
//! 方便的顺序被产出。这很适合用来通读集合的
//! 全部内容。
//!
//! ```
//! let vec = vec![1, 2, 3, 4];
//! for x in vec.iter() {
//!    println!("vec contained {x:?}");
//! }
//! ```
//!
//! `iter_mut` 提供一个产出*可变*引用的迭代器，它的顺序和
//! `iter` 相同。这很适合用来修改集合的全部内容。
//!
//! ```
//! let mut vec = vec![1, 2, 3, 4];
//! for x in vec.iter_mut() {
//!    *x += 1;
//! }
//! ```
//!
//! `into_iter` 把集合本身按值转换成一个遍历其
//! 内容的迭代器。当集合本身不再
//! 需要，而值在别处需要时，这很有用。把 `extend` 和 `into_iter` 一起用
//! 是把一个集合的内容移到另一个集合里的主要方式。
//! `extend` 会自动调用 `into_iter`，并且接受任何 <code>T: [IntoIterator]</code>。
//! 对迭代器本身调用 `collect` 也是把一个
//! 集合转换成另一个集合的好办法。这两个方法内部都应该
//! 使用上一节讨论的容量管理工具，
//! 尽可能高效地完成这件事。
//!
//! ```
//! let mut vec1 = vec![1, 2, 3, 4];
//! let vec2 = vec![10, 20, 30, 40];
//! vec1.extend(vec2);
//! ```
//!
//! ```
//! use std::collections::VecDeque;
//!
//! let vec = [1, 2, 3, 4];
//! let buf: VecDeque<_> = vec.into_iter().collect();
//! ```
//!
//! 迭代器还提供了一系列*适配器*方法，用来对序列执行常用的
//! 操作。这些适配器里有函数式编程中备受喜爱的 `map`、
//! `fold`、`skip` 和 `take`。对集合来说特别值得关注的是
//! `rev` 适配器，它能把任何支持这个操作的迭代器反转。大多数
//! 集合都提供可反转的迭代器，作为反向遍历它们的
//! 方式。
//!
//! ```
//! let vec = vec![1, 2, 3, 4];
//! for x in vec.iter().rev() {
//!    println!("vec contained {x:?}");
//! }
//! ```
//!
//! 还有几个其他的集合方法也会返回迭代器，用来产出一系列
//! 结果，同时避免分配一整个集合来存放结果。
//! 这提供了最大的灵活性，因为可以调用
//! [`collect`][crate::iter::Iterator::collect] 或者
//! [`extend`][crate::iter::Extend::extend]，来
//! 在需要的时候把这个序列“灌进”任何集合。否则，这个序列
//! 可以用 `for` 循环来遍历。迭代器也可以
//! 在只用了部分之后就被丢弃，这样就不会计算那些用不到的项。
//!
//! ## <a id="entries"></a>条目
//!
//! `entry` API 的目的是提供一种高效的机制，
//! 让人能根据某个键存在与否有条件地
//! 操作映射的内容。促成它的主要用例是提供高效的
//! 累加映射。例如，如果想维护一个计数，记录每个键
//! 被看到的次数，就得执行一些
//! 条件逻辑，判断这是不是第一次看到这个键。
//! 通常，这需要先 `find` 再 `insert`，
//! 实际上在每次插入时都把查找的工作做了两遍。
//!
//! 当用户调用 `map.entry(key)` 时，映射会查找这个键，
//! 然后产出 `Entry` 枚举的一个变体。
//!
//! 如果产出的是一个 `Vacant(entry)`，那就说明*没有*找到这个键。在这种情况下，
//! 唯一有效的操作是向这个条目 `insert` 一个值。这样做
//! 之后，这个空条目就被消费掉，并转换成一个可变引用，指向
//! 被插入的那个值。这让人们可以在查找本身的生命周期之外
//! 继续操作这个值。如果需要对值执行复杂的
//! 逻辑，而不管这个值是不是刚刚才
//! 插入的，这就很有用。
//!
//! 如果产出的是一个 `Occupied(entry)`，那就说明*找到了*这个键。在这种情况下，
//! 用户有好几个选择：可以对这个被占用的条目的值执行 `get`、`insert` 或 `remove`。
//! 此外，他们可以把这个被占用的
//! 条目转换成一个指向它的值的可变引用，这和空条目的
//! `insert` 情况是对称的。
//!
//! ### <a id="examples"></a>示例
//!
//! 下面是 `entry` 的两种主要用法。首先是一个简单的
//! 例子，其中对值执行的逻辑很简单。
//!
//! #### <a id="counting-the-number-of-times-each-character-in-a-string-occurs"></a>统计字符串中每个字符出现的次数
//!
//! ```
//! use std::collections::btree_map::BTreeMap;
//!
//! let mut count = BTreeMap::new();
//! let message = "she sells sea shells by the sea shore";
//!
//! for c in message.chars() {
//!     *count.entry(c).or_insert(0) += 1;
//! }
//!
//! assert_eq!(count.get(&'s'), Some(&8));
//!
//! println!("Number of occurrences of each character");
//! for (char, count) in &count {
//!     println!("{char}: {count}");
//! }
//! ```
//!
//! 当要对值执行的逻辑更复杂时，我们可以只是
//! 用 `entry` API 确保值已经初始化，然后再执行
//! 那些逻辑。
//!
//! #### <a id="tracking-the-inebriation-of-customers-at-a-bar"></a>跟踪酒吧里顾客的醉酒程度
//!
//! ```
//! use std::collections::btree_map::BTreeMap;
//!
//! // A client of the bar. They have a blood alcohol level.
//! struct Person { blood_alcohol: f32 }
//!
//! // All the orders made to the bar, by client ID.
//! let orders = vec![1, 2, 1, 2, 3, 4, 1, 2, 2, 3, 4, 1, 1, 1];
//!
//! // Our clients.
//! let mut blood_alcohol = BTreeMap::new();
//!
//! for id in orders {
//!     // If this is the first time we've seen this customer, initialize them
//!     // with no blood alcohol. Otherwise, just retrieve them.
//!     let person = blood_alcohol.entry(id).or_insert(Person { blood_alcohol: 0.0 });
//!
//!     // Reduce their blood alcohol level. It takes time to order and drink a beer!
//!     person.blood_alcohol *= 0.9;
//!
//!     // Check if they're sober enough to have another beer.
//!     if person.blood_alcohol > 0.3 {
//!         // Too drunk... for now.
//!         println!("Sorry {id}, I have to cut you off");
//!     } else {
//!         // Have another!
//!         person.blood_alcohol += 0.1;
//!     }
//! }
//! ```
//!
//! # <a id="insert-and-complex-keys"></a>插入和复杂的键
//!
//! 如果我们有一个更复杂的键，调用 `insert` 就不会
//! 更新键的值。例如：
//!
//! ```
//! use std::cmp::Ordering;
//! use std::collections::BTreeMap;
//! use std::hash::{Hash, Hasher};
//!
//! #[derive(Debug)]
//! struct Foo {
//!     a: u32,
//!     b: &'static str,
//! }
//!
//! // we will compare `Foo`s by their `a` value only.
//! impl PartialEq for Foo {
//!     fn eq(&self, other: &Self) -> bool { self.a == other.a }
//! }
//!
//! impl Eq for Foo {}
//!
//! // we will hash `Foo`s by their `a` value only.
//! impl Hash for Foo {
//!     fn hash<H: Hasher>(&self, h: &mut H) { self.a.hash(h); }
//! }
//!
//! impl PartialOrd for Foo {
//!     fn partial_cmp(&self, other: &Self) -> Option<Ordering> { self.a.partial_cmp(&other.a) }
//! }
//!
//! impl Ord for Foo {
//!     fn cmp(&self, other: &Self) -> Ordering { self.a.cmp(&other.a) }
//! }
//!
//! let mut map = BTreeMap::new();
//! map.insert(Foo { a: 1, b: "baz" }, 99);
//!
//! // We already have a Foo with an a of 1, so this will be updating the value.
//! map.insert(Foo { a: 1, b: "xyz" }, 100);
//!
//! // The value has been updated...
//! assert_eq!(map.values().next().unwrap(), &100);
//!
//! // ...but the key hasn't changed. b is still "baz", not "xyz".
//! assert_eq!(map.keys().next().unwrap().b, "baz");
//! ```

#![stable(feature = "rust1", since = "1.0.0")]

#[stable(feature = "try_reserve", since = "1.57.0")]
pub use alloc_crate::collections::TryReserveError;
#[unstable(
    feature = "try_reserve_kind",
    reason = "Uncertain how much info should be exposed",
    issue = "48043"
)]
pub use alloc_crate::collections::TryReserveErrorKind;
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::collections::{BTreeMap, BTreeSet, BinaryHeap};
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::collections::{LinkedList, VecDeque};
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::collections::{binary_heap, btree_map, btree_set};
#[stable(feature = "rust1", since = "1.0.0")]
pub use alloc_crate::collections::{linked_list, vec_deque};

#[stable(feature = "rust1", since = "1.0.0")]
#[doc(inline)]
pub use self::hash_map::HashMap;
#[stable(feature = "rust1", since = "1.0.0")]
#[doc(inline)]
pub use self::hash_set::HashSet;
#[stable(feature = "rust1", since = "1.0.0")]
// FIXME(#82080) The deprecation here is only theoretical, and does not actually produce a warning.
#[deprecated(note = "moved to `std::ops::Bound`", since = "1.26.0")]
#[doc(hidden)]
pub use crate::ops::Bound;

mod hash;

#[stable(feature = "rust1", since = "1.0.0")]
pub mod hash_map {
    //! 一个用二次探测和 SIMD 查找实现的哈希表。
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::hash::map::*;
    #[stable(feature = "hashmap_build_hasher", since = "1.7.0")]
    pub use crate::hash::random::DefaultHasher;
    #[stable(feature = "hashmap_build_hasher", since = "1.7.0")]
    pub use crate::hash::random::RandomState;
}

#[stable(feature = "rust1", since = "1.0.0")]
pub mod hash_set {
    //! 一个实现为 `HashMap` 的哈希集合，其中的值是 `()`。
    #[stable(feature = "rust1", since = "1.0.0")]
    pub use super::hash::set::*;
}
