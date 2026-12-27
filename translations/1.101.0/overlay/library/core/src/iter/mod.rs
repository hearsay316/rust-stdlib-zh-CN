//! 可组合（可以把多个处理步骤拼接起来）的外部迭代（由使用者主动逐个索取元素）。
//!
//! 如果你手上有了某种集合，并且需要
//! 对这个集合里的元素做某种操作，那你很快就会
//! 碰到“迭代器”（iterator，能让你一个接一个取出元素的对象）。迭代器在地道的 Rust 代码里用得非常多，所以
//! 值得花时间去熟悉它们。
//!
//! 在进一步解释之前，先说说这个模块是怎么组织的：
//!
//! # <a id="organization"></a>模块结构
//!
//! 这个模块大体上是按类型来组织的：
//!
//! * [Traits]（trait，规定类型需要提供哪些能力的约定）是核心部分：这些 trait 定义了有哪些种类的迭代器，
//!   以及可以用它们做什么。这些 trait 的方法值得
//!   多花一些时间深入学习。
//! * [函数][Functions] 提供了一些实用的方法，可以用来创建一些基础的迭代器。
//! * [结构体][Structs]（struct，把若干数据打包在一起的自定义类型）经常是这个
//!   模块里各个 trait 的方法所返回的类型。你通常应该去看创建
//!   那个 `struct` 的方法，而不是去看 `struct` 本身。想详细了解原因，
//!   请看“[实现迭代器](#implementing-iterator)”。
//!
//! [Traits]: #traits
//! [Functions]: #functions
//! [Structs]: #structs
//!
//! 就是这些！下面我们来深入了解迭代器。
//!
//! # <a id="iterator"></a>迭代器
//!
//! 这个模块的核心与灵魂就是 [`Iterator`] trait。
//! [`Iterator`] 的核心部分看起来是这样的：
//!
//! ```
//! trait Iterator {
//!     type Item;
//!     fn next(&mut self) -> Option<Self::Item>;
//! }
//! ```
//!
//! 迭代器有一个方法 [`next`]（意思是“取下一个”），调用它会返回一个
//! <code>[Option]\<Item></code>（也就是“要么有一个元素，要么没有”）。只要还有元素，调用 [`next`] 就会返回 [`Some(Item)`]；
//! 等所有元素都取完，它就会返回 `None`，
//! 用来表示迭代已经结束。各个迭代器可以自己选择
//! 要不要恢复迭代，因此之后再次调用 [`next`] 时，最后可能
//! 会在某个时刻重新开始返回 [`Some(Item)`]，也可能不会（例如，参见 [`TryIter`]）。
//!
//! [`Iterator`] 的完整定义里还包括不少其他方法，
//! 不过它们都是默认方法（不用自己写就自带的方法），是在 [`next`] 的基础上实现的，所以你
//! 不用额外做什么就能直接用上它们。
//!
//! 迭代器还可以组合使用，把一个个迭代器串接起来完成
//! 更复杂的处理是很常见的做法。更多细节请看下面的[适配器](#adapters)一节，
//! 那里有详细说明。
//!
//! [`Some(Item)`]: Some
//! [`next`]: Iterator::next
//! [`TryIter`]: ../../std/sync/mpsc/struct.TryIter.html
//!
//! # <a id="the-three-forms-of-iteration"></a>迭代的三种形式
//!
//! 有三个常见的方法可以用一个集合创建迭代器：
//!
//! * `iter()`，遍历的是 `&T`。
//! * `iter_mut()`，遍历的是 `&mut T`。
//! * `into_iter()`，遍历的是 `T`。
//!
//! 标准库里的各种类型，只要合适，就可能会实现这三种方法中的
//! 一种或多种。
//!
//! # <a id="implementing-iterator"></a>实现迭代器
//!
//! 创建你自己的迭代器需要两步：先创建一个 `struct`，
//! 用它保存迭代器的状态；然后再为这个 `struct` 实现 [`Iterator`]。
//! 这个模块里有这么多 `struct`，原因就在这里：每个
//! 迭代器和迭代器适配器（把一个迭代器变成另一个迭代器的类型）都各自对应着一个。
//!
//! 我们来做一个名为 `Counter` 的迭代器，让它从 `1` 数到 `5`：
//!
//! ```
//! // First, the struct:
//!
//! /// An iterator which counts from one to five
//! struct Counter {
//!     count: usize,
//! }
//!
//! // we want our count to start at one, so let's add a new() method to help.
//! // This isn't strictly necessary, but is convenient. Note that we start
//! // `count` at zero, we'll see why in `next()`'s implementation below.
//! impl Counter {
//!     fn new() -> Counter {
//!         Counter { count: 0 }
//!     }
//! }
//!
//! // Then, we implement `Iterator` for our `Counter`:
//!
//! impl Iterator for Counter {
//!     // we will be counting with usize
//!     type Item = usize;
//!
//!     // next() is the only required method
//!     fn next(&mut self) -> Option<Self::Item> {
//!         // Increment our count. This is why we started at zero.
//!         self.count += 1;
//!
//!         // Check to see if we've finished counting or not.
//!         if self.count < 6 {
//!             Some(self.count)
//!         } else {
//!             None
//!         }
//!     }
//! }
//!
//! // And now we can use it!
//!
//! let mut counter = Counter::new();
//!
//! assert_eq!(counter.next(), Some(1));
//! assert_eq!(counter.next(), Some(2));
//! assert_eq!(counter.next(), Some(3));
//! assert_eq!(counter.next(), Some(4));
//! assert_eq!(counter.next(), Some(5));
//! assert_eq!(counter.next(), None);
//! ```
//!
//! 像这样调用 [`next`] 实在很重复。Rust 有一种语法结构，可以
//! 替你对你的迭代器调用 [`next`]，直到它得到 `None`。接下来
//! 我们就来讲讲它。
//!
//! 另外要注意，`Iterator` 为 `nth` 和 `fold` 这样的方法提供了默认实现，
//! 这些默认实现在内部会调用 `next`。不过，如果某个迭代器能够更高效地算出
//! `nth` 和 `fold` 这类方法的结果，而不需要调用
//! `next`，那么也可以为它们编写自定义的实现。
//!
//! # <a id="for-loops-and-intoiterator"></a>`for` 循环与 `IntoIterator`
//!
//! Rust 的 `for` 循环语法其实是迭代器的语法糖（一种更简洁的写法，背后用的还是迭代器）。下面是
//! 一个 `for` 的简单例子：
//!
//! ```
//! let values = vec![1, 2, 3, 4, 5];
//!
//! for x in values {
//!     println!("{x}");
//! }
//! ```
//!
//! 这段代码会打印 1 到 5 这几个数字，每个数字单独占一行。不过
//! 你会注意到一点：我们并没有对向量（vector，可以变长的数组）调用任何方法来
//! 得到迭代器。这是为什么呢？
//!
//! 标准库里有一个 trait，专门用来把某种东西转换成
//! 迭代器：它就是 [`IntoIterator`]。这个 trait 只有一个方法 [`into_iter`]，
//! 它把实现了 [`IntoIterator`] 的那个东西转换成迭代器。
//! 我们再来看一下那个 `for` 循环，以及编译器把它转换
//! 成了什么：
//!
//! [`into_iter`]: IntoIterator::into_iter
//!
//! ```
//! let values = vec![1, 2, 3, 4, 5];
//!
//! for x in values {
//!     println!("{x}");
//! }
//! ```
//!
//! Rust 把这段语法糖展开之后是：
//!
//! ```
//! let values = vec![1, 2, 3, 4, 5];
//! {
//!     let result = match IntoIterator::into_iter(values) {
//!         mut iter => loop {
//!             let next;
//!             match iter.next() {
//!                 Some(val) => next = val,
//!                 None => break,
//!             };
//!             let x = next;
//!             let () = { println!("{x}"); };
//!         },
//!     };
//!     result
//! }
//! ```
//!
//! 首先，我们对这个值调用 `into_iter()`。然后，对它返回的迭代器做 match（按情况分支判断），
//! 一次又一次地调用 [`next`]，直到看到 `None`。到
//! 那时候，我们就用 `break` 跳出循环，迭代就完成了。
//!
//! 这里还有一个细微的地方：标准库里有一个
//! 很有意思的 [`IntoIterator`] 实现：
//!
//! ```ignore (only-for-syntax-highlight)
//! impl<I: Iterator> IntoIterator for I
//! ```
//!
//! 换句话说，所有的 [`Iterator`] 都实现了 [`IntoIterator`]，实现方式就是
//! 直接返回它们自己。这意味着两件事：
//!
//! 1. 如果你在写一个 [`Iterator`]，就可以把它用在 `for` 循环里。
//! 2. 如果你在创建一种集合，为它实现 [`IntoIterator`]
//!    就能让你的集合用在 `for` 循环里。
//!
//! # <a id="iterating-by-reference"></a>按引用迭代
//!
//! 由于 [`into_iter()`] 是按值取得 `self` 的，所以用 `for` 循环
//! 遍历一个集合，就会消耗掉这个集合（用过之后就不能再用了）。很多时候，你可能想
//! 在不消耗集合的情况下遍历它。很多集合都提供了
//! 基于引用的迭代器，按照惯例，这些方法分别叫作 `iter()` 和
//! `iter_mut()`：
//!
//! ```
//! let mut values = vec![41];
//! for x in values.iter_mut() {
//!     *x += 1;
//! }
//! for x in values.iter() {
//!     assert_eq!(*x, 42);
//! }
//! assert_eq!(values.len(), 1); // `values` is still owned by this function.
//! ```
//!
//! 如果一个集合类型 `C` 提供了 `iter()`，那么它通常也会
//! 为 `&C` 实现 `IntoIterator`，实现方式就是直接调用 `iter()`。
//! 同样，提供了 `iter_mut()` 的集合 `C` 一般也会
//! 为 `&mut C` 实现 `IntoIterator`，做法是转交给 `iter_mut()` 去处理。这样就能用
//! 一种方便的简写：
//!
//! ```
//! let mut values = vec![41];
//! for x in &mut values {
//!     //   ^ same as `values.iter_mut()`
//!     *x += 1;
//! }
//! for x in &values {
//!     //   ^ same as `values.iter()`
//!     assert_eq!(*x, 42);
//! }
//! assert_eq!(values.len(), 1);
//! ```
//!
//! 虽然很多集合都提供 `iter()`，但并不是所有集合都提供 `iter_mut()`。比如，
//! 如果修改 [`HashSet<T>`] 的键时键的哈希值（hash，由键算出来、用来快速查找的数值）跟着变了，
//! 就可能让这个集合进入不一致的状态，所以这种集合
//! 只提供 `iter()`。
//!
//! [`into_iter()`]: IntoIterator::into_iter
//! [`HashSet<T>`]: ../../std/collections/struct.HashSet.html
//!
//! # <a id="adapters"></a>适配器
//!
//! 接收一个 [`Iterator`] 并返回另一个 [`Iterator`] 的函数，
//! 通常叫作“迭代器适配器”，因为它们是“适配器
//! 模式”（adapter pattern）的一种。
//!
//! 常见的迭代器适配器有 [`map`]、[`take`] 和 [`filter`]。
//! 想了解更多，请看它们的文档。
//!
//! 如果迭代器适配器引发了 panic（程序出错并中止当前操作），迭代器就会处于一种没有明确规定的（但
//! 内存安全的）状态。而且不保证这个状态在
//! 不同版本的 Rust 之间保持一致，所以你应该避免依赖
//! 引发过 panic 的迭代器返回的具体值。
//!
//! [`map`]: Iterator::map
//! [`take`]: Iterator::take
//! [`filter`]: Iterator::filter
//!
//! # <a id="laziness"></a>惰性
//!
//! 迭代器（以及迭代器[适配器](#adapters)）是*惰性*的（lazy，不催就不动）。这意味着
//! 仅仅创建一个迭代器，*并不会真的做什么*。在你
//! 调用 [`next`] 之前，什么事都不会真正发生。如果你创建
//! 迭代器只是为了利用它的副作用（除了给出元素之外顺带造成的其他影响），这一点有时就会让人困惑。例如，[`map`]
//! 方法会对它遍历到的每个元素调用一个闭包（closure，可以当作值传来传去的小函数）：
//!
//! ```
//! # #![allow(unused_must_use)]
//! # #![allow(map_unit_fn)]
//! let v = vec![1, 2, 3, 4, 5];
//! v.iter().map(|x| println!("{x}"));
//! ```
//!
//! 这段代码不会打印任何值，因为我们只是创建了一个迭代器，并没有
//! 使用它。编译器会对这种行为发出警告：
//!
//! ```text
//! warning: unused result that must be used: iterators are lazy and
//! do nothing unless consumed
//! ```
//!
//! 如果写 [`map`] 是为了它的副作用，那么地道的写法是用
//! `for` 循环，或者调用 [`for_each`] 方法：
//!
//! ```
//! let v = vec![1, 2, 3, 4, 5];
//!
//! v.iter().for_each(|x| println!("{x}"));
//! // or
//! for x in &v {
//!     println!("{x}");
//! }
//! ```
//!
//! [`map`]: Iterator::map
//! [`for_each`]: Iterator::for_each
//!
//! 另一种常见的对迭代器求值（让它真正开始计算）的方法是使用 [`collect`]
//! 方法来生成一个新的集合。
//!
//! [`collect`]: Iterator::collect
//!
//! # <a id="infinity"></a>无限
//!
//! 迭代器不一定是有限的。举个例子，一个没有尽头的区间（range）就是一个
//! 无限迭代器：
//!
//! ```
//! let numbers = 0..;
//! ```
//!
//! 通常会用 [`take`] 迭代器适配器把一个无限
//! 迭代器变成有限的：
//!
//! ```
//! let numbers = 0..;
//! let five_numbers = numbers.take(5);
//!
//! for number in five_numbers {
//!     println!("{number}");
//! }
//! ```
//!
//! 这段代码会打印 `0` 到 `4` 这些数字，每个数字单独占一行。
//!
//! 请记住，对无限迭代器调用方法时，即使某个方法的结果
//! 在数学上可以在有限时间内算出来，它也可能一直运行、永不结束。
//! 具体来说，像 [`min`] 这样的方法，一般情况下需要
//! 遍历迭代器里的每一个元素，所以对任何无限迭代器，它们
//! 都很可能无法成功地返回。
//!
//! ```no_run
//! let ones = std::iter::repeat(1);
//! let least = ones.min().unwrap(); // Oh no! An infinite loop!
//! // `ones.min()` causes an infinite loop, so we won't reach this point!
//! println!("The smallest number one is {least}.");
//! ```
//!
//! [`take`]: Iterator::take
//! [`min`]: Iterator::min

#![stable(feature = "rust1", since = "1.0.0")]

// This needs to be up here in order to be usable in the child modules
macro_rules! impl_fold_via_try_fold {
    (fold -> try_fold) => {
        impl_fold_via_try_fold! { @internal fold -> try_fold }
    };
    (rfold -> try_rfold) => {
        impl_fold_via_try_fold! { @internal rfold -> try_rfold }
    };
    (spec_fold -> spec_try_fold) => {
        impl_fold_via_try_fold! { @internal spec_fold -> spec_try_fold }
    };
    (spec_rfold -> spec_try_rfold) => {
        impl_fold_via_try_fold! { @internal spec_rfold -> spec_try_rfold }
    };
    (@internal $fold:ident -> $try_fold:ident) => {
        #[inline]
        fn $fold<AAA, FFF>(mut self, init: AAA, fold: FFF) -> AAA
        where
            FFF: FnMut(AAA, Self::Item) -> AAA,
        {
            use crate::ops::NeverShortCircuit;

            self.$try_fold(init, NeverShortCircuit::wrap_mut_2(fold)).0
        }
    };
}

#[unstable(feature = "iter_array_chunks", issue = "100450")]
pub use self::adapters::ArrayChunks;
#[unstable(feature = "std_internals", issue = "none")]
pub use self::adapters::ByRefSized;
#[stable(feature = "iter_cloned", since = "1.1.0")]
pub use self::adapters::Cloned;
#[stable(feature = "iter_copied", since = "1.36.0")]
pub use self::adapters::Copied;
#[stable(feature = "iterator_flatten", since = "1.29.0")]
pub use self::adapters::Flatten;
#[stable(feature = "iter_map_while", since = "1.57.0")]
pub use self::adapters::MapWhile;
#[unstable(feature = "iter_map_windows", issue = "87155")]
pub use self::adapters::MapWindows;
#[unstable(feature = "inplace_iteration", issue = "none")]
pub use self::adapters::SourceIter;
#[stable(feature = "iterator_step_by", since = "1.28.0")]
pub use self::adapters::StepBy;
#[unstable(feature = "trusted_random_access", issue = "none")]
pub use self::adapters::TrustedRandomAccess;
#[unstable(feature = "trusted_random_access", issue = "none")]
pub use self::adapters::TrustedRandomAccessNoCoerce;
#[stable(feature = "iter_chain", since = "1.91.0")]
pub use self::adapters::chain;
pub(crate) use self::adapters::try_process;
#[stable(feature = "iter_zip", since = "1.59.0")]
pub use self::adapters::zip;
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::adapters::{
    Chain, Cycle, Enumerate, Filter, FilterMap, FlatMap, Fuse, Inspect, Map, Peekable, Rev, Scan,
    Skip, SkipWhile, Take, TakeWhile, Zip,
};
#[unstable(feature = "iter_intersperse", issue = "79524")]
pub use self::adapters::{Intersperse, IntersperseWith};
#[unstable(
    feature = "step_trait",
    reason = "likely to be replaced by finer-grained traits",
    issue = "42168"
)]
pub use self::range::Step;
#[unstable(feature = "iter_macro", issue = "142269", reason = "generators are unstable")]
pub use self::sources::iter;
#[stable(feature = "iter_empty", since = "1.2.0")]
pub use self::sources::{Empty, empty};
#[unstable(
    feature = "iter_from_coroutine",
    issue = "43122",
    reason = "coroutines are unstable"
)]
pub use self::sources::{FromCoroutine, from_coroutine};
#[stable(feature = "iter_from_fn", since = "1.34.0")]
pub use self::sources::{FromFn, from_fn};
#[stable(feature = "iter_once", since = "1.2.0")]
pub use self::sources::{Once, once};
#[stable(feature = "iter_once_with", since = "1.43.0")]
pub use self::sources::{OnceWith, once_with};
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::sources::{Repeat, repeat};
#[stable(feature = "iter_repeat_n", since = "1.82.0")]
pub use self::sources::{RepeatN, repeat_n};
#[stable(feature = "iterator_repeat_with", since = "1.28.0")]
pub use self::sources::{RepeatWith, repeat_with};
#[stable(feature = "iter_successors", since = "1.34.0")]
pub use self::sources::{Successors, successors};
#[stable(feature = "fused", since = "1.26.0")]
pub use self::traits::FusedIterator;
#[unstable(issue = "none", feature = "inplace_iteration")]
pub use self::traits::InPlaceIterable;
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::traits::Iterator;
#[unstable(issue = "none", feature = "trusted_fused")]
pub use self::traits::TrustedFused;
#[unstable(feature = "trusted_len", issue = "37572")]
pub use self::traits::TrustedLen;
#[unstable(feature = "trusted_step", issue = "85731")]
pub use self::traits::TrustedStep;
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::traits::{
    DoubleEndedIterator, ExactSizeIterator, Extend, FromIterator, IntoIterator, Product, Sum,
};

mod adapters;
mod range;
mod sources;
mod traits;
