//! 可选值。
//!
//! [`Option`] 类型表示一个可选值：每个 [`Option`]
//! 要么是 [`Some`] 并包含一个值，要么是 [`None`]，
//! 不包含值。[`Option`] 类型在 Rust 代码中很常见，因为
//! 它们有很多用途：
//!
//! * 初始值
//! * 没有在整个输入范围上定义的函数
//!   的返回值（偏函数）
//! * 以其他方式报告简单错误时的返回值，此时 [`None`]
//!   会在出错时被返回
//! * 可选的结构体字段
//! * 可以被借出或“取走”的结构体字段
//! * 可选的函数参数
//! * 可空指针
//! * 把东西从困难的处境中换出来
//!
//! [`Option`] 通常和模式匹配配合使用，用来查询一个值
//! 是否存在并采取行动，总是把 [`None`] 的情况考虑进去。
//!
//! ```
//! fn divide(numerator: f64, denominator: f64) -> Option<f64> {
//!     if denominator == 0.0 {
//!         None
//!     } else {
//!         Some(numerator / denominator)
//!     }
//! }
//!
//! // The return value of the function is an option
//! let result = divide(2.0, 3.0);
//!
//! // Pattern match to retrieve the value
//! match result {
//!     // The division was valid
//!     Some(x) => println!("Result: {x}"),
//!     // The division was invalid
//!     None    => println!("Cannot divide by 0"),
//! }
//! ```
//!
//! # <a id="options-and-pointers-nullable-pointers"></a>Option 和指针（“可空”指针）
//!
//! Rust 的指针类型必须始终指向一个有效的位置；没有
//! “空”引用。相反，Rust 有*可选*指针，例如
//! 可选的拥有的 box，<code>[Option]<[Box\<T>]></code>。
//!
//! [Box\<T>]: ../../std/boxed/struct.Box.html
//!
//! 下面的例子用 [`Option`] 创建一个可选的
//! [`i32`] 的 box。注意，为了使用内部的 [`i32`] 值，
//! `check_optional` 函数首先需要用模式匹配来
//! 确定这个 box 是否有一个值（也就是它是 [`Some(...)`][`Some`]）还是
//! 没有（[`None`]）。
//!
//! ```
//! let optional = None;
//! check_optional(optional);
//!
//! let optional = Some(Box::new(9000));
//! check_optional(optional);
//!
//! fn check_optional(optional: Option<Box<i32>>) {
//!     match optional {
//!         Some(p) => println!("has value {p}"),
//!         None => println!("has no value"),
//!     }
//! }
//! ```
//!
//! # <a id="the-question-mark-operator-"></a>问号运算符 `?`
//!
//! 和 [`Result`] 类型类似，在编写调用很多返回
//! [`Option`] 类型的函数的代码时，处理 `Some`/`None` 可能会很繁琐。问号
//! 运算符 [`?`] 隐藏了沿调用栈向上传播值的
//! 一些样板代码。
//!
//! 它把下面这种写法：
//!
//! ```
//! # #![allow(dead_code)]
//! fn add_last_numbers(stack: &mut Vec<i32>) -> Option<i32> {
//!     let a = stack.pop();
//!     let b = stack.pop();
//!
//!     match (a, b) {
//!         (Some(x), Some(y)) => Some(x + y),
//!         _ => None,
//!     }
//! }
//!
//! ```
//!
//! 替换为这种写法：
//!
//! ```
//! # #![allow(dead_code)]
//! fn add_last_numbers(stack: &mut Vec<i32>) -> Option<i32> {
//!     Some(stack.pop()? + stack.pop()?)
//! }
//! ```
//!
//! *这样好多了！*
//!
//! 在表达式末尾加上 [`?`]，得到的就是 [`Some`] 解包出来的值，除非
//! 结果是 [`None`]，在这种情况下，[`None`] 会从外层的函数提前返回。
//!
//! [`?`] 可以用在返回 [`Option`] 的函数中，因为它提供了
//! [`None`] 的提前返回。
//!
//! [`?`]: crate::ops::Try
//! [`Some`]: Some
//! [`None`]: None
//!
//! # <a id="representation"></a>表示方式
//!
//! Rust 保证对下面这些类型 `T` 进行优化，使得 [`Option<T>`]
//! 和 `T` 有相同的大小、对齐以及[函数调用 ABI][function call ABI]。因此，
//! 当 `T` 是这些类型之一时，把一个值 `t`（类型为
//! `T`）transmute 成类型 `Option<T>`（得到值 `Some(t)`），以及
//! 把一个类型为 `Option<T>` 的值 `Some(t)` transmute 成类型 `T`（得到
//! 值 `t`），都是健全的。
//!
//! 在其中一些情况下，Rust 还进一步保证：
//! - `transmute::<_, Option<T>>([0u8; size_of::<T>()])` 是健全的，并且产生
//!   `Option::<T>::None`
//! - `transmute::<_, [u8; size_of::<T>()]>(Option::<T>::None)` 是健全的，并且产生
//!   `[0u8; size_of::<T>()]`
//!
//! 这些情况由第二列标出：
//!
//! | `T`  | 在 `[0u8; size_of::<T>()]` 和 `Option::<T>::None` 之间 transmute 是健全的吗？ |
//! |---------------------------------------------------------------------|----------------------------------------------------------------------------|
//! | [`Box<U>`]（具体来说，只有 `Box<U, Global>`） | 当 `U: Sized` 时 |
//! | `&U`  | 当 `U: Sized` 时 |
//! | `&mut U`  | 当 `U: Sized` 时 |
//! | `fn`、`extern "C" fn`[^extern_fn]  | 总是 |
//! | [`num::NonZero*`]  | 总是 |
//! | [`ptr::NonNull<U>`]  | 当 `U: Sized` 时 |
//! | 围绕此列表中某个类型的 `#[repr(transparent)]` 结构体。 | 当它对内部类型成立时 |
//!
//! [^extern_fn]: 这对 `unsafe` 变体、任何参数/返回类型以及任何其他 ABI 仍然成立：`[unsafe] extern "abi" fn`（*例如* `extern "system" fn`）
//!
//! 在某些条件下，上面的类型 `T` 包在 [`Result`][result_repr] 中时也经过空指针优化。
//!
//! [`Box<U>`]: ../../std/boxed/struct.Box.html
//! [`num::NonZero*`]: crate::num
//! [`ptr::NonNull<U>`]: crate::ptr::NonNull
//! [function call ABI]: ../primitive.fn.html#abi-compatibility
//! [result_repr]: crate::result#representation
//!
//! 这叫作“空指针优化”，或者 NPO。
//!
//! 还进一步保证，对于上面的情况，可以
//! 把 `T` 的所有有效值 [`mem::transmute`] 成 `Option<T>`，并且
//! 把 `Some::<T>(_)` 转换成 `T`（但把 `None::<T>` 转换成 `T`
//! 是未定义行为）。
//!
//! # <a id="method-overview"></a>方法概览
//!
//! 除了可以用模式匹配来处理之外，[`Option`] 还提供了
//! 各种各样不同的方法。
//!
//! ## <a id="querying-the-variant"></a>查询变体
//!
//! [`is_some`] 和 [`is_none`] 方法返回 [`true`]，前提是 [`Option`]
//! 分别是 [`Some`] 或 [`None`]。
//!
//! [`is_some_and`] 和 [`is_none_or`] 方法把提供的函数应用
//! 到 [`Option`] 的内容上，以产生一个布尔值。
//! 如果它是 [`None`]，就返回一个默认结果，而不执行这个函数。
//!
//! [`is_none`]: Option::is_none
//! [`is_some`]: Option::is_some
//! [`is_some_and`]: Option::is_some_and
//! [`is_none_or`]: Option::is_none_or
//!
//! ## <a id="adapters-for-working-with-references"></a>处理引用的适配器
//!
//! * [`as_ref`] 把 <code>[&][][Option]\<T></code> 转换为 <code>[Option]<[&]T></code>
//! * [`as_mut`] 把 <code>[&mut] [Option]\<T></code> 转换为 <code>[Option]<[&mut] T></code>
//! * [`as_deref`] 把 <code>[&][][Option]\<T></code> 转换为
//!   <code>[Option]<[&]T::[Target]></code>
//! * [`as_deref_mut`] 把 <code>[&mut] [Option]\<T></code> 转换为
//!   <code>[Option]<[&mut] T::[Target]></code>
//! * [`as_pin_ref`] 把 <code>[Pin]<[&][][Option]\<T>></code> 转换为
//!   <code>[Option]<[Pin]<[&]T>></code>
//! * [`as_pin_mut`] 把 <code>[Pin]<[&mut] [Option]\<T>></code> 转换为
//!   <code>[Option]<[Pin]<[&mut] T>></code>
//! * [`as_slice`] 返回一个包含的值（如果有值的话）的单元素切片。
//!   如果它是 [`None`]，就返回一个空切片。
//! * [`as_mut_slice`] 返回一个包含的值（如果有值的话）的单元素可变切片。
//!   如果它是 [`None`]，就返回一个空切片。
//!
//! [&]: reference "shared reference"
//! [&mut]: reference "mutable reference"
//! [Target]: Deref::Target "ops::Deref::Target"
//! [`as_deref`]: Option::as_deref
//! [`as_deref_mut`]: Option::as_deref_mut
//! [`as_mut`]: Option::as_mut
//! [`as_pin_mut`]: Option::as_pin_mut
//! [`as_pin_ref`]: Option::as_pin_ref
//! [`as_ref`]: Option::as_ref
//! [`as_slice`]: Option::as_slice
//! [`as_mut_slice`]: Option::as_mut_slice
//!
//! ## <a id="extracting-the-contained-value"></a>提取包含的值
//!
//! 这些方法在 [`Option<T>`] 是
//! [`Some`] 变体时提取它包含的值。如果 [`Option`] 是 [`None`]：
//!
//! * [`expect`] 会 panic，并给出一条提供的自定义消息
//! * [`unwrap`] 会 panic，并给出一条通用的消息
//! * [`unwrap_or`] 返回提供的默认值
//! * [`unwrap_or_default`] 返回类型 `T` 的默认值
//!   （这个类型必须实现 [`Default`] trait）
//! * [`unwrap_or_else`] 返回对提供的
//!   函数
//! * [`unwrap_unchecked`] 会产生*[未定义行为][undefined behavior]*
//!
//! [`expect`]: Option::expect
//! [`unwrap`]: Option::unwrap
//! [`unwrap_or`]: Option::unwrap_or
//! [`unwrap_or_default`]: Option::unwrap_or_default
//! [`unwrap_or_else`]: Option::unwrap_or_else
//! [`unwrap_unchecked`]: Option::unwrap_unchecked
//! [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
//!
//! ## <a id="transforming-contained-values"></a>转换包含的值
//!
//! 这些方法把 [`Option`] 转换为 [`Result`]：
//!
//! * [`ok_or`] 把 [`Some(v)`] 转换为 [`Ok(v)`]，并把 [`None`] 转换为
//!   [`Err(err)`]，使用提供的默认 `err` 值
//! * [`ok_or_else`] 把 [`Some(v)`] 转换为 [`Ok(v)`]，并把 [`None`] 转换为
//!   一个 [`Err`] 值，使用提供的函数
//! * [`transpose`] 把一个 [`Result`] 的 [`Option`] 转置为一个
//!   [`Option`] 的 [`Result`]
//!
//! [`Err(err)`]: Err
//! [`Ok(v)`]: Ok
//! [`Some(v)`]: Some
//! [`ok_or`]: Option::ok_or
//! [`ok_or_else`]: Option::ok_or_else
//! [`transpose`]: Option::transpose
//!
//! 这些方法转换 [`Some`] 变体：
//!
//! * [`filter`] 对包含的
//!   值 `t` 调用提供的谓词函数（如果 [`Option`] 是 [`Some(t)`]），并返回 [`Some(t)`]，
//!   如果这个函数返回 `true`；否则，返回 [`None`]
//! * [`flatten`] 去掉一个 [`Option<Option<T>>`] 的一层嵌套
//! * [`inspect`] 方法取得 [`Option`] 的所有权，并且
//!   如果是 [`Some`]，就通过引用对包含的值应用提供的函数
//! * [`map`] 把 [`Option<T>`] 转换为 [`Option<U>`]，做法是
//!   对 [`Some`] 包含的值应用
//!   提供的函数，并让 [`None`] 值保持不变
//!
//! [`Some(t)`]: Some
//! [`filter`]: Option::filter
//! [`flatten`]: Option::flatten
//! [`inspect`]: Option::inspect
//! [`map`]: Option::map
//!
//! 这些方法把 [`Option<T>`] 转换为一个可能是
//! 不同类型 `U` 的值：
//!
//! * [`map_or`] 对包含的值应用提供的函数（当它是
//!   [`Some`] 时），或者如果 [`Option`] 是
//!   [`None`]，就返回提供的默认值
//! * [`map_or_else`] 把提供的函数应用于包含的值
//!   （当它是 [`Some`] 时），或者返回对提供的
//!   后备函数求值的结果，如果 [`Option`] 是 [`None`]
//!
//! [`map_or`]: Option::map_or
//! [`map_or_else`]: Option::map_or_else
//!
//! 这些方法把两个 [`Option`] 值的 [`Some`] 变体组合起来：
//!
//! * [`zip`] 返回 [`Some((s, o))`]，如果 `self` 是 [`Some(s)`]，并且
//!   提供的 [`Option`] 值是 [`Some(o)`]；否则，返回 [`None`]
//! * [`zip_with`] 调用提供的函数 `f` 并返回
//!   [`Some(f(s, o))`]，如果 `self` 是 [`Some(s)`]，并且提供的
//!   [`Option`] 值是 [`Some(o)`]；否则，返回 [`None`]
//!
//! [`Some(f(s, o))`]: Some
//! [`Some(o)`]: Some
//! [`Some(s)`]: Some
//! [`Some((s, o))`]: Some
//! [`zip`]: Option::zip
//! [`zip_with`]: Option::zip_with
//!
//! ## <a id="boolean-operators"></a>布尔运算符
//!
//! 这些方法把 [`Option`] 当作一个布尔值来处理，其中 [`Some`]
//! 的作用像 [`true`]，[`None`] 的作用像 [`false`]。这些方法有两
//! 类：一类接受一个 [`Option`] 作为输入，
//! 另一类接受一个函数作为输入（会被惰性求值）。
//!
//! [`and`]、[`or`] 和 [`xor`] 方法接受另一个 [`Option`] 作为
//! 输入，并产生一个 [`Option`] 作为输出。只有 [`and`] 方法可以
//! 产生一个 [`Option<U>`] 值，它的内部类型 `U` 不同于
//! [`Option<T>`]。
//!
//! | 方法     | self      | 输入      | 输出      |
//! |---------|-----------|-----------|-----------|
//! | [`and`] | `None`    | （忽略）   | `None`    |
//! | [`and`] | `Some(x)` | `None`    | `None`    |
//! | [`and`] | `Some(x)` | `Some(y)` | `Some(y)` |
//! | [`or`]  | `None`    | `None`    | `None`    |
//! | [`or`]  | `None`    | `Some(y)` | `Some(y)` |
//! | [`or`]  | `Some(x)` | （忽略）   | `Some(x)` |
//! | [`xor`] | `None`    | `None`    | `None`    |
//! | [`xor`] | `None`    | `Some(y)` | `Some(y)` |
//! | [`xor`] | `Some(x)` | `None`    | `Some(x)` |
//! | [`xor`] | `Some(x)` | `Some(y)` | `None`    |
//!
//! [`and`]: Option::and
//! [`or`]: Option::or
//! [`xor`]: Option::xor
//!
//! [`and_then`] 和 [`or_else`] 方法接受一个函数作为输入，并且
//! 只在需要产生一个新值时才求值这个函数。只有
//! [`and_then`] 方法可以产生一个 [`Option<U>`] 值，它的
//! 内部类型 `U` 不同于 [`Option<T>`]。
//!
//! | 方法         | self      | 函数输入       | 函数结果         | 输出      |
//! |--------------|-----------|----------------|-----------------|-----------|
//! | [`and_then`] | `None`    | （未提供）      | （未求值）       | `None`    |
//! | [`and_then`] | `Some(x)` | `x`            | `None`          | `None`    |
//! | [`and_then`] | `Some(x)` | `x`            | `Some(y)`       | `Some(y)` |
//! | [`or_else`]  | `None`    | （未提供）      | `None`          | `None`    |
//! | [`or_else`]  | `None`    | （未提供）      | `Some(y)`       | `Some(y)` |
//! | [`or_else`]  | `Some(x)` | （未提供）      | （未求值）       | `Some(x)` |
//!
//! [`and_then`]: Option::and_then
//! [`or_else`]: Option::or_else
//!
//! 这是一个在方法调用管道中使用像 [`and_then`] 和 [`or`] 这样的方法的例子。
//! 管道的早期阶段让失败值
//! （[`None`]）原样通过，并继续处理
//! 成功值（[`Some`]）。接近末尾时，[`or`] 会替换成一条错误
//! 消息，如果它收到的是 [`None`]。
//!
//! ```
//! # use std::collections::BTreeMap;
//! let mut bt = BTreeMap::new();
//! bt.insert(20u8, "foo");
//! bt.insert(42u8, "bar");
//! let res = [0u8, 1, 11, 200, 22]
//!     .into_iter()
//!     .map(|x| {
//!         // `checked_sub()` returns `None` on error
//!         x.checked_sub(1)
//!             // same with `checked_mul()`
//!             .and_then(|x| x.checked_mul(2))
//!             // `BTreeMap::get` returns `None` on error
//!             .and_then(|x| bt.get(&x))
//!             // Substitute an error message if we have `None` so far
//!             .or(Some(&"error!"))
//!             .copied()
//!             // Won't panic because we unconditionally used `Some` above
//!             .unwrap()
//!     })
//!     .collect::<Vec<_>>();
//! assert_eq!(res, ["error!", "error!", "foo", "error!", "bar"]);
//! ```
//!
//! ## <a id="comparison-operators"></a>比较运算符
//!
//! 如果 `T` 实现了 [`PartialOrd`]，那么 [`Option<T>`] 会派生它的
//! [`PartialOrd`] 实现。按照这个顺序，[`None`]
//! 小于任何 [`Some`]，而两个 [`Some`] 的
//! 比较结果和它们包含的值在 `T` 中的比较结果一样。如果 `T` 还实现了
//! [`Ord`]，那么 [`Option<T>`] 也会实现它。
//!
//! ```
//! assert!(None < Some(0));
//! assert!(Some(0) < Some(1));
//! ```
//!
//! ## <a id="iterating-over-option"></a>迭代 `Option`
//!
//! [`Option`] 可以被迭代。如果你需要一个
//! 有条件为空的迭代器，这会很有用。这个迭代器要么产出
//! 一个值（当 [`Option`] 是 [`Some`] 时），要么不产出任何值
//! （当 [`Option`] 是 [`None`] 时）。例如，[`into_iter`] 的行为就像
//! [`once(v)`]（如果 [`Option`] 是 [`Some(v)`]），又像 [`empty()`]（如果
//! [`Option`] 是 [`None`]）。
//!
//! [`Some(v)`]: Some
//! [`empty()`]: crate::iter::empty
//! [`once(v)`]: crate::iter::once
//!
//! 遍历 [`Option<T>`] 的迭代器有三种：
//!
//! * [`into_iter`] 消费 [`Option`] 并产出它包含的
//!   值
//! * [`iter`] 产出一个 `&T` 类型的不可变引用，指向
//!   包含的值
//! * [`iter_mut`] 产出一个 `&mut T` 类型的可变引用，指向
//!   包含的值
//!
//! [`into_iter`]: Option::into_iter
//! [`iter`]: Option::iter
//! [`iter_mut`]: Option::iter_mut
//!
//! 一个遍历 [`Option`] 的迭代器在串联迭代器时很有用，例如
//! 用来有条件地插入项。（你并不总是需要
//! 显式调用迭代器构造函数：很多 [`Iterator`] 方法，它们
//! 接受其他迭代器，也会接受实现了
//! [`IntoIterator`] 的可迭代类型，这包括 [`Option`]。）
//!
//! ```
//! let yep = Some(42);
//! let nope = None;
//! // chain() already calls into_iter(), so we don't have to do so
//! let nums: Vec<i32> = (0..4).chain(yep).chain(4..8).collect();
//! assert_eq!(nums, [0, 1, 2, 3, 42, 4, 5, 6, 7]);
//! let nums: Vec<i32> = (0..4).chain(nope).chain(4..8).collect();
//! assert_eq!(nums, [0, 1, 2, 3, 4, 5, 6, 7]);
//! ```
//!
//! 用这种方式串联迭代器的一个原因是，返回
//! `impl Iterator` 的函数必须让所有可能的返回值都是同一个
//! 具体类型。串联一个迭代后的 [`Option`] 有助于做到这一点。
//!
//! ```
//! fn make_iter(do_insert: bool) -> impl Iterator<Item = i32> {
//!     // Explicit returns to illustrate return types matching
//!     match do_insert {
//!         true => return (0..4).chain(Some(42)).chain(4..8),
//!         false => return (0..4).chain(None).chain(4..8),
//!     }
//! }
//! println!("{:?}", make_iter(true).collect::<Vec<_>>());
//! println!("{:?}", make_iter(false).collect::<Vec<_>>());
//! ```
//!
//! 如果我们试着做同样的事，但使用 [`once()`] 和 [`empty()`]，
//! 我们就不能再返回 `impl Iterator` 了，因为
//! 返回值的具体类型不同。
//!
//! [`empty()`]: crate::iter::empty
//! [`once()`]: crate::iter::once
//!
//! ```compile_fail,E0308
//! # use std::iter::{empty, once};
//! // This won't compile because all possible returns from the function
//! // must have the same concrete type.
//! fn make_iter(do_insert: bool) -> impl Iterator<Item = i32> {
//!     // Explicit returns to illustrate return types not matching
//!     match do_insert {
//!         true => return (0..4).chain(once(42)).chain(4..8),
//!         false => return (0..4).chain(empty()).chain(4..8),
//!     }
//! }
//! ```
//!
//! ## <a id="collecting-into-option"></a>收集到 `Option` 中
//!
//! [`Option`] 实现了 [`FromIterator`][impl-FromIterator] trait，
//! 这使得一个遍历 [`Option`] 值的迭代器可以被收集成一个
//! [`Option`]，其中是一个集合，包含原来的各个
//! [`Option`] 值所包含的值，如果任何一个元素是 [`None`]，它就是 [`None`]。
//!
//! [impl-FromIterator]: Option#impl-FromIterator%3COption%3CT%3E%3E-for-Option%3CV%3E
//!
//! ```
//! let v = [Some(2), Some(4), None, Some(8)];
//! let res: Option<Vec<_>> = v.into_iter().collect();
//! assert_eq!(res, None);
//! let v = [Some(2), Some(4), Some(8)];
//! let res: Option<Vec<_>> = v.into_iter().collect();
//! assert_eq!(res, Some(vec![2, 4, 8]));
//! ```
//!
//! [`Option`] 还实现了 [`Product`][impl-Product] 和
//! [`Sum`][impl-Sum] trait，这使得一个遍历 [`Option`] 值的迭代器
//! 可以提供 [`product`][Iterator::product] 和
//! [`sum`][Iterator::sum] 方法。
//!
//! [impl-Product]: Option#impl-Product%3COption%3CU%3E%3E-for-Option%3CT%3E
//! [impl-Sum]: Option#impl-Sum%3COption%3CU%3E%3E-for-Option%3CT%3E
//!
//! ```
//! let v = [None, Some(1), Some(2), Some(3)];
//! let res: Option<i32> = v.into_iter().sum();
//! assert_eq!(res, None);
//! let v = [Some(1), Some(2), Some(21)];
//! let res: Option<i32> = v.into_iter().product();
//! assert_eq!(res, Some(42));
//! ```
//!
//! ## <a id="modifying-an-option-in-place"></a>就地修改 [`Option`]
//!
//! 这些方法返回一个指向一个
//! [`Option<T>`] 中包含的值的可变引用：
//!
//! * [`insert`] 插入一个值，丢弃任何旧内容
//! * [`get_or_insert`] 得到当前的值，插入一个提供的
//!   默认值，如果它是 [`None`]
//! * [`get_or_insert_default`] 得到当前的值，插入
//!   类型 `T` 的默认值（它必须实现 [`Default`]），如果它是
//!   [`None`]
//! * [`get_or_insert_with`] 得到当前的值，插入一个默认值，
//!   它由提供的函数计算，如果它是 [`None`]
//!
//! [`get_or_insert`]: Option::get_or_insert
//! [`get_or_insert_default`]: Option::get_or_insert_default
//! [`get_or_insert_with`]: Option::get_or_insert_with
//! [`insert`]: Option::insert
//!
//! 这些方法转移包含的值的所有权，这个值在一个
//! [`Option`] 中：
//!
//! * [`take`] 取得一个 [`Option`] 中包含的值的所有权（如果
//!   有的话），把这个 [`Option`] 替换为 [`None`]
//! * [`replace`] 取得一个 [`Option`] 中包含的值的所有权，
//!   如果有的话，把这个 [`Option`] 替换为一个 [`Some`]，其中包含
//!   提供的值
//!
//! [`replace`]: Option::replace
//! [`take`]: Option::take
//!
//! # <a id="examples"></a>示例
//!
//! 对 [`Option`] 进行基本的模式匹配：
//!
//! ```
//! let msg = Some("howdy");
//!
//! // Take a reference to the contained string
//! if let Some(m) = &msg {
//!     println!("{}", *m);
//! }
//!
//! // Remove the contained string, destroying the Option
//! let unwrapped_msg = msg.unwrap_or("default message");
//! ```
//!
//! 在循环前把一个结果初始化为 [`None`]：
//!
//! ```
//! enum Kingdom { Plant(u32, &'static str), Animal(u32, &'static str) }
//!
//! // A list of data to search through.
//! let all_the_big_things = [
//!     Kingdom::Plant(250, "redwood"),
//!     Kingdom::Plant(230, "noble fir"),
//!     Kingdom::Plant(229, "sugar pine"),
//!     Kingdom::Animal(25, "blue whale"),
//!     Kingdom::Animal(19, "fin whale"),
//!     Kingdom::Animal(15, "north pacific right whale"),
//! ];
//!
//! // We're going to search for the name of the biggest animal,
//! // but to start with we've just got `None`.
//! let mut name_of_biggest_animal = None;
//! let mut size_of_biggest_animal = 0;
//! for big_thing in &all_the_big_things {
//!     match *big_thing {
//!         Kingdom::Animal(size, name) if size > size_of_biggest_animal => {
//!             // Now we've found the name of some big animal
//!             size_of_biggest_animal = size;
//!             name_of_biggest_animal = Some(name);
//!         }
//!         Kingdom::Animal(..) | Kingdom::Plant(..) => ()
//!     }
//! }
//!
//! match name_of_biggest_animal {
//!     Some(name) => println!("the biggest animal is {name}"),
//!     None => println!("there are no animals :("),
//! }
//! ```

#![stable(feature = "rust1", since = "1.0.0")]

use crate::clone::TrivialClone;
use crate::iter::{self, FusedIterator, TrustedLen};
use crate::marker::Destruct;
use crate::num::NonZero;
use crate::ops::{self, ControlFlow, Deref, DerefMut, Residual, Try};
use crate::panicking::{panic, panic_display};
use crate::pin::Pin;
use crate::{cmp, hint, mem, slice};

/// `Option` 类型。更多信息请看[模块级文档](self)。
#[doc(search_unbox)]
#[derive(Copy, Debug, Hash)]
#[derive_const(Eq)]
#[rustc_diagnostic_item = "Option"]
#[lang = "Option"]
#[stable(feature = "rust1", since = "1.0.0")]
#[allow(clippy::derived_hash_with_manual_eq)] // PartialEq is manually implemented equivalently
pub enum Option<T> {
    /// 没有值。
    #[lang = "None"]
    #[stable(feature = "rust1", since = "1.0.0")]
    None,
    /// 一个类型为 `T` 的值。
    #[lang = "Some"]
    #[stable(feature = "rust1", since = "1.0.0")]
    Some(#[stable(feature = "rust1", since = "1.0.0")] T),
}

/////////////////////////////////////////////////////////////////////////////
// Type implementation
/////////////////////////////////////////////////////////////////////////////

impl<T> Option<T> {
    /////////////////////////////////////////////////////////////////////////
    // Querying the contained values
    /////////////////////////////////////////////////////////////////////////

    /// 如果 option 是 [`Some`] 值，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Option<u32> = Some(2);
    /// assert_eq!(x.is_some(), true);
    ///
    /// let x: Option<u32> = None;
    /// assert_eq!(x.is_some(), false);
    /// ```
    #[must_use = "if you intended to assert that this has a value, consider `.unwrap()` instead"]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_option_basics", since = "1.48.0")]
    pub const fn is_some(&self) -> bool {
        matches!(*self, Some(_))
    }

    /// 如果 option 是 [`Some`]，并且它里面的值匹配某个谓词，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Option<u32> = Some(2);
    /// assert_eq!(x.is_some_and(|x| x > 1), true);
    ///
    /// let x: Option<u32> = Some(0);
    /// assert_eq!(x.is_some_and(|x| x > 1), false);
    ///
    /// let x: Option<u32> = None;
    /// assert_eq!(x.is_some_and(|x| x > 1), false);
    ///
    /// let x: Option<String> = Some("ownership".to_string());
    /// assert_eq!(x.as_ref().is_some_and(|x| x.len() > 1), true);
    /// println!("still alive {:?}", x);
    /// ```
    #[must_use]
    #[inline]
    #[stable(feature = "is_some_and", since = "1.70.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn is_some_and(self, f: impl [const] FnOnce(T) -> bool + [const] Destruct) -> bool {
        match self {
            None => false,
            Some(x) => f(x),
        }
    }

    /// 如果 option 是 [`None`] 值，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Option<u32> = Some(2);
    /// assert_eq!(x.is_none(), false);
    ///
    /// let x: Option<u32> = None;
    /// assert_eq!(x.is_none(), true);
    /// ```
    #[must_use = "if you intended to assert that this doesn't have a value, consider \
                  wrapping this in an `assert!()` instead"]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_option_basics", since = "1.48.0")]
    pub const fn is_none(&self) -> bool {
        !self.is_some()
    }

    /// 如果 option 是 [`None`]，或者它里面的值匹配某个谓词，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Option<u32> = Some(2);
    /// assert_eq!(x.is_none_or(|x| x > 1), true);
    ///
    /// let x: Option<u32> = Some(0);
    /// assert_eq!(x.is_none_or(|x| x > 1), false);
    ///
    /// let x: Option<u32> = None;
    /// assert_eq!(x.is_none_or(|x| x > 1), true);
    ///
    /// let x: Option<String> = Some("ownership".to_string());
    /// assert_eq!(x.as_ref().is_none_or(|x| x.len() > 1), true);
    /// println!("still alive {:?}", x);
    /// ```
    #[must_use]
    #[inline]
    #[stable(feature = "is_none_or", since = "1.82.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn is_none_or(self, f: impl [const] FnOnce(T) -> bool + [const] Destruct) -> bool {
        match self {
            None => true,
            Some(x) => f(x),
        }
    }

    /////////////////////////////////////////////////////////////////////////
    // Adapter for working with references
    /////////////////////////////////////////////////////////////////////////

    /// 把 `&Option<T>` 转换为 `Option<&T>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 计算一个 <code>Option<[String]></code> 的长度，得到一个 <code>Option<[usize]></code>，
    /// 而不移动 [`String`]。[`map`] 方法按值接受 `self` 参数，
    /// 会消费原来的值，所以这个技巧用 `as_ref` 先取得一个 `Option`，它
    /// 是一个指向原来的值内部的引用的 option。
    ///
    /// [`map`]: Option::map
    /// [String]: ../../std/string/struct.String.html "String"
    /// [`String`]: ../../std/string/struct.String.html "String"
    ///
    /// ```
    /// let text: Option<String> = Some("Hello, world!".to_string());
    /// // First, cast `Option<String>` to `Option<&String>` with `as_ref`,
    /// // then consume *that* with `map`, leaving `text` on the stack.
    /// let text_length: Option<usize> = text.as_ref().map(|s| s.len());
    /// println!("still can print text: {text:?}");
    /// ```
    #[inline]
    #[expect(clippy::match_as_ref, reason = "implements as_ref")]
    #[rustc_const_stable(feature = "const_option_basics", since = "1.48.0")]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub const fn as_ref(&self) -> Option<&T> {
        match *self {
            Some(ref x) => Some(x),
            None => None,
        }
    }

    /// 把 `&mut Option<T>` 转换为 `Option<&mut T>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut x = Some(2);
    /// match x.as_mut() {
    ///     Some(v) => *v = 42,
    ///     None => {},
    /// }
    /// assert_eq!(x, Some(42));
    /// ```
    #[inline]
    #[expect(clippy::match_as_ref, reason = "implements as_mut")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_option", since = "1.83.0")]
    pub const fn as_mut(&mut self) -> Option<&mut T> {
        match *self {
            Some(ref mut x) => Some(x),
            None => None,
        }
    }

    /// 把 <code>[Pin]<[&]Option\<T>></code> 转换为 <code>Option<[Pin]<[&]T>></code>。
    ///
    /// [&]: reference "shared reference"
    #[inline]
    #[must_use]
    #[stable(feature = "pin", since = "1.33.0")]
    #[rustc_const_stable(feature = "const_option_ext", since = "1.84.0")]
    pub const fn as_pin_ref(self: Pin<&Self>) -> Option<Pin<&T>> {
        // FIXME(const-hack): use `map` once that is possible
        match Pin::get_ref(self).as_ref() {
            // SAFETY: `x` is guaranteed to be pinned because it comes from `self`
            // which is pinned.
            Some(x) => unsafe { Some(Pin::new_unchecked(x)) },
            None => None,
        }
    }

    /// 把 <code>[Pin]<[&mut] Option\<T>></code> 转换为 <code>Option<[Pin]<[&mut] T>></code>。
    ///
    /// [&mut]: reference "mutable reference"
    #[inline]
    #[must_use]
    #[stable(feature = "pin", since = "1.33.0")]
    #[rustc_const_stable(feature = "const_option_ext", since = "1.84.0")]
    pub const fn as_pin_mut(self: Pin<&mut Self>) -> Option<Pin<&mut T>> {
        // SAFETY: `get_unchecked_mut` is never used to move the `Option` inside `self`.
        // `x` is guaranteed to be pinned because it comes from `self` which is pinned.
        unsafe {
            // FIXME(const-hack): use `map` once that is possible
            match Pin::get_unchecked_mut(self).as_mut() {
                Some(x) => Some(Pin::new_unchecked(x)),
                None => None,
            }
        }
    }

    #[inline]
    const fn len(&self) -> usize {
        // Using the intrinsic avoids emitting a branch to get the 0 or 1.
        let discriminant: isize = crate::intrinsics::discriminant_value(self);
        discriminant as usize
    }

    /// 返回一个包含的值的切片（如果有值的话）。如果它是 `None`，就返回一个
    /// 空切片。这对于用同一种类型的
    /// 迭代器遍历 `Option` 或切片很有用。
    ///
    /// 注意：如果你有一个 `Option<&T>`，并且想得到一个 `T` 的切片，
    /// 可以通过 `opt.map_or(&[], std::slice::from_ref)` 解包它。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// assert_eq!(
    ///     [Some(1234).as_slice(), None.as_slice()],
    ///     [&[1234][..], &[][..]],
    /// );
    /// ```
    ///
    /// 这个函数的逆操作（不考虑
    /// 借用）是 [`[_]::first`](slice::first)：
    ///
    /// ```rust
    /// for i in [Some(1234_u16), None] {
    ///     assert_eq!(i.as_ref(), i.as_slice().first());
    /// }
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "option_as_slice", since = "1.75.0")]
    #[rustc_const_stable(feature = "const_option_ext", since = "1.84.0")]
    pub const fn as_slice(&self) -> &[T] {
        // SAFETY: When the `Option` is `Some`, we're using the actual pointer
        // to the payload, with a length of 1, so this is equivalent to
        // `slice::from_ref`, and thus is safe.
        // When the `Option` is `None`, the length used is 0, so to be safe it
        // just needs to be aligned, which it is because `&self` is aligned and
        // the offset used is a multiple of alignment.
        //
        // Here we assume that `offset_of!` always returns an offset to an
        // in-bounds and correctly aligned position for a `T` (even if in the
        // `None` case it's just padding).
        unsafe {
            slice::from_raw_parts(
                (self as *const Self).byte_add(core::mem::offset_of!(Self, Some.0)).cast(),
                self.len(),
            )
        }
    }

    /// 返回一个包含的值的可变切片（如果有值的话）。如果它是
    /// `None`，就返回一个空切片。这对于用
    /// 同一种类型的迭代器遍历 `Option` 或切片很有用。
    ///
    /// 注意：如果你有的是一个 `Option<&mut T>`，而不是
    /// 这个方法接受的 `&mut Option<T>`，你可以得到一个可变
    /// 切片，方法是用 `opt.map_or(&mut [], std::slice::from_mut)`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// assert_eq!(
    ///     [Some(1234).as_mut_slice(), None.as_mut_slice()],
    ///     [&mut [1234][..], &mut [][..]],
    /// );
    /// ```
    ///
    /// 结果是一个包含零个或一个项的可变切片，它指向
    /// 我们原来的 `Option`：
    ///
    /// ```rust
    /// let mut x = Some(1234);
    /// x.as_mut_slice()[0] += 1;
    /// assert_eq!(x, Some(1235));
    /// ```
    ///
    /// 这个方法的逆操作（不考虑借用）
    /// 是 [`[_]::first_mut`](slice::first_mut)：
    ///
    /// ```rust
    /// assert_eq!(Some(123).as_mut_slice().first_mut(), Some(&mut 123))
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "option_as_slice", since = "1.75.0")]
    #[rustc_const_stable(feature = "const_option_ext", since = "1.84.0")]
    pub const fn as_mut_slice(&mut self) -> &mut [T] {
        // SAFETY: When the `Option` is `Some`, we're using the actual pointer
        // to the payload, with a length of 1, so this is equivalent to
        // `slice::from_mut`, and thus is safe.
        // When the `Option` is `None`, the length used is 0, so to be safe it
        // just needs to be aligned, which it is because `&self` is aligned and
        // the offset used is a multiple of alignment.
        //
        // In the new version, the intrinsic creates a `*const T` from a
        // mutable reference  so it is safe to cast back to a mutable pointer
        // here. As with `as_slice`, the intrinsic always returns a pointer to
        // an in-bounds and correctly aligned position for a `T` (even if in
        // the `None` case it's just padding).
        unsafe {
            slice::from_raw_parts_mut(
                (self as *mut Self).byte_add(core::mem::offset_of!(Self, Some.0)).cast(),
                self.len(),
            )
        }
    }

    /////////////////////////////////////////////////////////////////////////
    // Getting to contained values
    /////////////////////////////////////////////////////////////////////////

    /// 返回包含的 [`Some`] 值，消费 `self` 值。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果这个值是 [`None`]，就会 panic，并提供一个自定义的 panic 消息，
    /// 它由 `msg` 提供。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Some("value");
    /// assert_eq!(x.expect("fruits are healthy"), "value");
    /// ```
    ///
    /// ```should_panic
    /// let x: Option<&str> = None;
    /// x.expect("fruits are healthy"); // panics with `fruits are healthy`
    /// ```
    ///
    /// # <a id="recommended-message-style"></a>推荐的消息风格
    ///
    /// 我们推荐用 `expect` 的消息来描述你*预期*这个
    /// `Option` 应该是 `Some` 的理由。
    ///
    /// ```should_panic
    /// # let slice: &[u8] = &[];
    /// let item = slice.get(0)
    ///     .expect("slice should not be empty");
    /// ```
    ///
    /// **提示**：如果你记不住该怎么写 expect
    /// 错误消息，请记住要聚焦在“应该”这个词上，比如“环境
    /// 变量应该由某某设置”或者“给定的二进制文件应该是对
    /// 当前用户可用并且可执行的”。
    ///
    /// 关于 expect 消息风格以及我们这个推荐背后的理由的更多细节，请
    /// 参阅 [“常见的消息
    /// 风格”](../../std/error/index.html#common-message-styles) 一节，它在 [`std::error`](../../std/error/index.html) 模块文档中。
    #[inline]
    #[track_caller]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "option_expect"]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    #[rustc_const_stable(feature = "const_option", since = "1.83.0")]
    pub const fn expect(self, msg: &str) -> T {
        match self {
            Some(val) => val,
            None => expect_failed(msg),
        }
    }

    /// 返回包含的 [`Some`] 值，消费 `self` 值。
    ///
    /// 因为这个函数可能 panic，一般不鼓励使用它。
    /// panic 是为不可恢复的错误准备的，并且
    /// [可能中止整个程序][panic-abort]。
    ///
    /// 作为替代，请优先使用模式匹配并显式处理 [`None`]
    /// 的情况，或者调用 [`unwrap_or`]、[`unwrap_or_else`] 或
    /// [`unwrap_or_default`]。在返回 `Option` 的函数中，你可以使用
    /// [`?`（try）运算符][try-option]。
    ///
    /// [panic-abort]: https://doc.rust-lang.org/book/ch09-01-unrecoverable-errors-with-panic.html
    /// [try-option]: https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html#where-the--operator-can-be-used
    /// [`unwrap_or`]: Option::unwrap_or
    /// [`unwrap_or_else`]: Option::unwrap_or_else
    /// [`unwrap_or_default`]: Option::unwrap_or_default
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 self 的值等于 [`None`]，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Some("air");
    /// assert_eq!(x.unwrap(), "air");
    /// ```
    ///
    /// ```should_panic
    /// let x: Option<&str> = None;
    /// assert_eq!(x.unwrap(), "air"); // fails
    /// ```
    #[inline(always)]
    #[track_caller]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "option_unwrap"]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    #[rustc_const_stable(feature = "const_option", since = "1.83.0")]
    pub const fn unwrap(self) -> T {
        match self {
            Some(val) => val,
            None => unwrap_failed(),
        }
    }

    /// 返回包含的 [`Some`] 值，或者一个提供的默认值。
    ///
    /// 传给 `unwrap_or` 的参数是急切求值的；如果你传递的是
    /// 一个函数调用的结果，推荐使用 [`unwrap_or_else`]，
    /// 它是惰性求值的。
    ///
    /// [`unwrap_or_else`]: Option::unwrap_or_else
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(Some("car").unwrap_or("bike"), "car");
    /// assert_eq!(None.unwrap_or("bike"), "bike");
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn unwrap_or(self, default: T) -> T
    where
        T: [const] Destruct,
    {
        match self {
            Some(x) => x,
            None => default,
        }
    }

    /// 返回包含的 [`Some`] 值，或者用闭包计算它。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let k = 10;
    /// assert_eq!(Some(4).unwrap_or_else(|| 2 * k), 4);
    /// assert_eq!(None.unwrap_or_else(|| 2 * k), 20);
    /// ```
    #[inline]
    #[track_caller]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn unwrap_or_else<F>(self, f: F) -> T
    where
        F: [const] FnOnce() -> T + [const] Destruct,
    {
        match self {
            Some(x) => x,
            None => f(),
        }
    }

    /// 返回包含的 [`Some`] 值，或者一个默认值。
    ///
    /// 消费 `self` 参数，然后如果是 [`Some`]，就返回包含的
    /// 值，否则如果是 [`None`]，就返回那个
    /// 类型的[默认值][default value]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Option<u32> = None;
    /// let y: Option<u32> = Some(12);
    ///
    /// assert_eq!(x.unwrap_or_default(), 0);
    /// assert_eq!(y.unwrap_or_default(), 12);
    /// ```
    ///
    /// [default value]: Default::default
    /// [`parse`]: str::parse
    /// [`FromStr`]: crate::str::FromStr
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn unwrap_or_default(self) -> T
    where
        T: [const] Default,
    {
        match self {
            Some(x) => x,
            None => T::default(),
        }
    }

    /// 返回包含的 [`Some`] 值，消费 `self` 值，
    /// 而不检查这个值不是 [`None`]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 对 [`None`] 调用这个方法是*[未定义行为][undefined behavior]*。
    ///
    /// [undefined behavior]: https://doc.rust-lang.org/reference/behavior-considered-undefined.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Some("air");
    /// assert_eq!(unsafe { x.unwrap_unchecked() }, "air");
    /// ```
    ///
    /// ```no_run
    /// let x: Option<&str> = None;
    /// assert_eq!(unsafe { x.unwrap_unchecked() }, "air"); // Undefined behavior!
    /// ```
    #[inline]
    #[track_caller]
    #[stable(feature = "option_result_unwrap_unchecked", since = "1.58.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    #[rustc_const_stable(feature = "const_option", since = "1.83.0")]
    pub const unsafe fn unwrap_unchecked(self) -> T {
        match self {
            Some(val) => val,
            // SAFETY: the safety contract must be upheld by the caller.
            None => unsafe { hint::unreachable_unchecked() },
        }
    }

    /////////////////////////////////////////////////////////////////////////
    // Transforming contained values
    /////////////////////////////////////////////////////////////////////////

    /// 通过对一个包含的值（如果是 `Some`）应用一个函数，把 `Option<T>` 映射为 `Option<U>`，或者返回 `None`（如果是 `None`）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 计算一个 <code>Option<[String]></code> 的长度，得到一个
    /// <code>Option<[usize]></code>，消费原来的值：
    ///
    /// [String]: ../../std/string/struct.String.html "String"
    /// ```
    /// let maybe_some_string = Some(String::from("Hello, World!"));
    /// // `Option::map` takes self *by value*, consuming `maybe_some_string`
    /// let maybe_some_len = maybe_some_string.map(|s| s.len());
    /// assert_eq!(maybe_some_len, Some(13));
    ///
    /// let x: Option<&str> = None;
    /// assert_eq!(x.map(|s| s.len()), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn map<U, F>(self, f: F) -> Option<U>
    where
        F: [const] FnOnce(T) -> U + [const] Destruct,
    {
        match self {
            Some(x) => Some(f(x)),
            None => None,
        }
    }

    /// 如果是 [`Some`]，就用一个指向包含的值的引用调用一个函数。
    ///
    /// 返回原来的 option。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let list = vec![1, 2, 3];
    ///
    /// // prints "got: 2"
    /// let x = list
    ///     .get(1)
    ///     .inspect(|x| println!("got: {x}"))
    ///     .expect("list should be long enough");
    ///
    /// // prints nothing
    /// list.get(5).inspect(|x| println!("got: {x}"));
    /// ```
    #[inline]
    #[stable(feature = "result_option_inspect", since = "1.76.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn inspect<F>(self, f: F) -> Self
    where
        F: [const] FnOnce(&T) + [const] Destruct,
    {
        if let Some(ref x) = self {
            f(x);
        }

        self
    }

    /// 返回提供的默认结果（如果没有值），
    /// 或者对一个包含的值应用一个函数（如果有值）。
    ///
    /// 传给 `map_or` 的 `default` 参数是急切求值的；如果你传递的是
    /// 一个函数调用的结果，推荐使用 [`map_or_else`]，
    /// 它会惰性地求值 `default`。
    ///
    /// [`map_or_else`]: Option::map_or_else
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Some("foo");
    /// assert_eq!(x.map_or(42, |v| v.len()), 3);
    ///
    /// let x: Option<&str> = None;
    /// assert_eq!(x.map_or(42, |v| v.len()), 42);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "if you don't need the returned value, use `if let` instead"]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn map_or<U, F>(self, default: U, f: F) -> U
    where
        F: [const] FnOnce(T) -> U + [const] Destruct,
        U: [const] Destruct,
    {
        match self {
            Some(t) => f(t),
            None => default,
        }
    }

    /// 计算一个默认的函数结果（如果没有值），或者
    /// 对包含的值应用一个不同的函数（如果有值）。
    ///
    /// # <a id="basic-examples"></a>基本示例
    ///
    /// ```
    /// let k = 21;
    ///
    /// let x = Some("foo");
    /// assert_eq!(x.map_or_else(|| 2 * k, |v| v.len()), 3);
    ///
    /// let x: Option<&str> = None;
    /// assert_eq!(x.map_or_else(|| 2 * k, |v| v.len()), 42);
    /// ```
    ///
    /// # <a id="handling-a-result-based-fallback"></a>处理基于 Result 的后备方案
    ///
    /// 在处理可选值和
    /// [`Result<T, E>`] 的组合时，一种比较常见的情况是，如果 option 不存在，就想调用
    /// 一个可能失败的后备方案。这个例子
    /// 解析一个命令行参数（如果存在），或者一个文件的内容来得到一个
    /// 一个整数。不过，和访问命令行参数不同，读取
    /// 文件是可能失败的，所以它必须被包在 `Ok` 里。
    ///
    /// ```no_run
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let v: u64 = std::env::args()
    ///    .nth(1)
    ///    .map_or_else(|| std::fs::read_to_string("/etc/someconfig.conf"), Ok)?
    ///    .parse()?;
    /// #   Ok(())
    /// # }
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn map_or_else<U, D, F>(self, default: D, f: F) -> U
    where
        D: [const] FnOnce() -> U + [const] Destruct,
        F: [const] FnOnce(T) -> U + [const] Destruct,
    {
        match self {
            Some(t) => f(t),
            None => default(),
        }
    }

    /// 通过对包含的值应用函数 `f`，把 `Option<T>` 映射为 `U`
    /// （如果 option 是 [`Some`]），否则如果是 [`None`]，就返回
    /// 类型 `U` 的[默认值][default value]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Option<&str> = Some("hi");
    /// let y: Option<&str> = None;
    ///
    /// assert_eq!(x.map_or_default(|x| x.len()), 2);
    /// assert_eq!(y.map_or_default(|y| y.len()), 0);
    /// ```
    ///
    /// [default value]: Default::default
    #[inline]
    #[stable(feature = "result_option_map_or_default", since = "1.98.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn map_or_default<U, F>(self, f: F) -> U
    where
        U: [const] Default,
        F: [const] FnOnce(T) -> U + [const] Destruct,
    {
        match self {
            Some(t) => f(t),
            None => U::default(),
        }
    }

    /// 把 `Option<T>` 转换为 [`Result<T, E>`]，把 [`Some(v)`] 映射为
    /// [`Ok(v)`]，把 [`None`] 映射为 [`Err(err)`]。
    ///
    /// 传给 `ok_or` 的参数是急切求值的；如果你传递的是
    /// 一个函数调用的结果，推荐使用 [`ok_or_else`]，它是
    /// 惰性求值的。
    ///
    /// [`Ok(v)`]: Ok
    /// [`Err(err)`]: Err
    /// [`Some(v)`]: Some
    /// [`ok_or_else`]: Option::ok_or_else
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Some("foo");
    /// assert_eq!(x.ok_or(0), Ok("foo"));
    ///
    /// let x: Option<&str> = None;
    /// assert_eq!(x.ok_or(0), Err(0));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn ok_or<E: [const] Destruct>(self, err: E) -> Result<T, E> {
        match self {
            Some(v) => Ok(v),
            None => Err(err),
        }
    }

    /// 把 `Option<T>` 转换为 [`Result<T, E>`]，把 [`Some(v)`] 映射为
    /// [`Ok(v)`]，把 [`None`] 映射为 [`Err(err())`]。
    ///
    /// [`Ok(v)`]: Ok
    /// [`Err(err())`]: Err
    /// [`Some(v)`]: Some
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Some("foo");
    /// assert_eq!(x.ok_or_else(|| 0), Ok("foo"));
    ///
    /// let x: Option<&str> = None;
    /// assert_eq!(x.ok_or_else(|| 0), Err(0));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn ok_or_else<E, F>(self, err: F) -> Result<T, E>
    where
        F: [const] FnOnce() -> E + [const] Destruct,
    {
        match self {
            Some(v) => Ok(v),
            None => Err(err()),
        }
    }

    /// 把 `Option<T>`（或 `&Option<T>`）转换为 `Option<&T::Target>`。
    ///
    /// 原来的 Option 保持不动，创建一个新的，它包含一个指向
    /// 原来 Option 的引用，另外还通过 [`Deref`] 对内容进行强制转换。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x: Option<String> = Some("hey".to_owned());
    /// assert_eq!(x.as_deref(), Some("hey"));
    ///
    /// let x: Option<String> = None;
    /// assert_eq!(x.as_deref(), None);
    /// ```
    #[inline]
    #[stable(feature = "option_deref", since = "1.40.0")]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    pub const fn as_deref(&self) -> Option<&T::Target>
    where
        T: [const] Deref,
    {
        self.as_ref().map(Deref::deref)
    }

    /// 把 `Option<T>`（或 `&mut Option<T>`）转换为 `Option<&mut T::Target>`。
    ///
    /// 原来的 `Option` 保持不动，创建一个新的，它包含一个可变引用，指向
    /// 内部类型的 [`Deref::Target`] 类型。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut x: Option<String> = Some("hey".to_owned());
    /// assert_eq!(x.as_deref_mut().map(|x| {
    ///     x.make_ascii_uppercase();
    ///     x
    /// }), Some("HEY".to_owned().as_mut_str()));
    /// ```
    #[inline]
    #[stable(feature = "option_deref", since = "1.40.0")]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    pub const fn as_deref_mut(&mut self) -> Option<&mut T::Target>
    where
        T: [const] DerefMut,
    {
        self.as_mut().map(DerefMut::deref_mut)
    }

    /////////////////////////////////////////////////////////////////////////
    // Iterator constructors
    /////////////////////////////////////////////////////////////////////////

    /// 返回一个遍历可能包含的值的迭代器。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Some(4);
    /// assert_eq!(x.iter().next(), Some(&4));
    ///
    /// let x: Option<u32> = None;
    /// assert_eq!(x.iter().next(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn iter(&self) -> Iter<'_, T> {
        Iter { inner: Item { opt: self.as_ref() } }
    }

    /// 返回一个遍历可能包含的值的可变迭代器。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut x = Some(4);
    /// match x.iter_mut().next() {
    ///     Some(v) => *v = 42,
    ///     None => {},
    /// }
    /// assert_eq!(x, Some(42));
    ///
    /// let mut x: Option<u32> = None;
    /// assert_eq!(x.iter_mut().next(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn iter_mut(&mut self) -> IterMut<'_, T> {
        IterMut { inner: Item { opt: self.as_mut() } }
    }

    /////////////////////////////////////////////////////////////////////////
    // Boolean operations on the values, eager and lazy
    /////////////////////////////////////////////////////////////////////////

    /// 如果 option 是 [`None`]，就返回 [`None`]，否则返回 `optb`。
    ///
    /// 传给 `and` 的参数是急切求值的；如果你传递的是
    /// 一个函数调用的结果，推荐使用 [`and_then`]，它是
    /// 惰性求值的。
    ///
    /// [`and_then`]: Option::and_then
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Some(2);
    /// let y: Option<&str> = None;
    /// assert_eq!(x.and(y), None);
    ///
    /// let x: Option<u32> = None;
    /// let y = Some("foo");
    /// assert_eq!(x.and(y), None);
    ///
    /// let x = Some(2);
    /// let y = Some("foo");
    /// assert_eq!(x.and(y), Some("foo"));
    ///
    /// let x: Option<u32> = None;
    /// let y: Option<&str> = None;
    /// assert_eq!(x.and(y), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn and<U>(self, optb: Option<U>) -> Option<U>
    where
        T: [const] Destruct,
        U: [const] Destruct,
    {
        match self {
            Some(_) => optb,
            None => None,
        }
    }

    /// 如果 option 是 [`None`]，就返回 [`None`]，否则用被包装的值调用 `f`，
    /// 并返回结果。
    ///
    /// 有些语言把这个操作叫作 flatmap。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// fn sq_then_to_string(x: u32) -> Option<String> {
    ///     x.checked_mul(x).map(|sq| sq.to_string())
    /// }
    ///
    /// assert_eq!(Some(2).and_then(sq_then_to_string), Some(4.to_string()));
    /// assert_eq!(Some(1_000_000).and_then(sq_then_to_string), None); // overflowed!
    /// assert_eq!(None.and_then(sq_then_to_string), None);
    /// ```
    ///
    /// 常用于把可能返回 [`None`] 的可能失败的操作串起来。
    ///
    /// ```
    /// let arr_2d = [["A0", "A1"], ["B0", "B1"]];
    ///
    /// let item_0_1 = arr_2d.get(0).and_then(|row| row.get(1));
    /// assert_eq!(item_0_1, Some(&"A1"));
    ///
    /// let item_2_0 = arr_2d.get(2).and_then(|row| row.get(0));
    /// assert_eq!(item_2_0, None);
    /// ```
    #[doc(alias = "flatmap")]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_confusables("flat_map", "flatmap")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn and_then<U, F>(self, f: F) -> Option<U>
    where
        F: [const] FnOnce(T) -> Option<U> + [const] Destruct,
    {
        match self {
            Some(x) => f(x),
            None => None,
        }
    }

    /// 如果 option 是 [`None`]，就返回 [`None`]，否则调用 `predicate`，
    /// 传入被包装的值，并返回：
    ///
    /// - [`Some(t)`]，如果 `predicate` 返回 `true`（其中 `t` 是被包装的
    ///   值），以及
    /// - [`None`]，如果 `predicate` 返回 `false`。
    ///
    /// 这个函数的工作方式和 [`Iterator::filter()`] 类似。你可以把
    /// `Option<T>` 想象成一个遍历一个或零个元素的迭代器。`filter()`
    /// 让你决定保留哪些元素。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// fn is_even(n: &i32) -> bool {
    ///     n % 2 == 0
    /// }
    ///
    /// assert_eq!(None.filter(is_even), None);
    /// assert_eq!(Some(3).filter(is_even), None);
    /// assert_eq!(Some(4).filter(is_even), Some(4));
    /// ```
    ///
    /// [`Some(t)`]: Some
    #[inline]
    #[stable(feature = "option_filter", since = "1.27.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn filter<P>(self, predicate: P) -> Self
    where
        P: [const] FnOnce(&T) -> bool + [const] Destruct,
        T: [const] Destruct,
    {
        if let Some(x) = self {
            if predicate(&x) {
                return Some(x);
            }
        }
        None
    }

    /// 如果 option 包含一个值，就返回它，否则返回 `optb`。
    ///
    /// 传给 `or` 的参数是急切求值的；如果你传递的是
    /// 一个函数调用的结果，推荐使用 [`or_else`]，它是
    /// 惰性求值的。
    ///
    /// [`or_else`]: Option::or_else
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Some(2);
    /// let y = None;
    /// assert_eq!(x.or(y), Some(2));
    ///
    /// let x = None;
    /// let y = Some(100);
    /// assert_eq!(x.or(y), Some(100));
    ///
    /// let x = Some(2);
    /// let y = Some(100);
    /// assert_eq!(x.or(y), Some(2));
    ///
    /// let x: Option<u32> = None;
    /// let y = None;
    /// assert_eq!(x.or(y), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn or(self, optb: Option<T>) -> Option<T>
    where
        T: [const] Destruct,
    {
        match self {
            x @ Some(_) => x,
            None => optb,
        }
    }

    /// 如果 option 包含一个值，就返回它，否则调用 `f` 并
    /// 返回结果。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// fn nobody() -> Option<&'static str> { None }
    /// fn vikings() -> Option<&'static str> { Some("vikings") }
    ///
    /// assert_eq!(Some("barbarians").or_else(vikings), Some("barbarians"));
    /// assert_eq!(None.or_else(vikings), Some("vikings"));
    /// assert_eq!(None.or_else(nobody), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn or_else<F>(self, f: F) -> Option<T>
    where
        F: [const] FnOnce() -> Option<T> + [const] Destruct,
        //FIXME(const_hack): this `T: [const] Destruct` is unnecessary, but even precise live drops can't tell
        // no value of type `T` gets dropped here
        T: [const] Destruct,
    {
        match self {
            x @ Some(_) => x,
            None => f(),
        }
    }

    /// 如果 `self`、`optb` 中恰好有一个是 [`Some`]，就返回 [`Some`]，否则返回 [`None`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Some(2);
    /// let y: Option<u32> = None;
    /// assert_eq!(x.xor(y), Some(2));
    ///
    /// let x: Option<u32> = None;
    /// let y = Some(2);
    /// assert_eq!(x.xor(y), Some(2));
    ///
    /// let x = Some(2);
    /// let y = Some(2);
    /// assert_eq!(x.xor(y), None);
    ///
    /// let x: Option<u32> = None;
    /// let y: Option<u32> = None;
    /// assert_eq!(x.xor(y), None);
    /// ```
    #[inline]
    #[stable(feature = "option_xor", since = "1.37.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn xor(self, optb: Option<T>) -> Option<T>
    where
        T: [const] Destruct,
    {
        match (self, optb) {
            (a @ Some(_), None) => a,
            (None, b @ Some(_)) => b,
            _ => None,
        }
    }

    /////////////////////////////////////////////////////////////////////////
    // Entry-like operations to insert a value and return a reference
    /////////////////////////////////////////////////////////////////////////

    /// 把 `value` 插入 option，然后返回一个指向它的可变引用。
    ///
    /// 如果 option 已经包含一个值，旧值会被丢弃。
    ///
    /// 另请参阅 [`Option::get_or_insert`]，如果
    /// option 已经包含 [`Some`]，它不会更新值。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// let mut opt = None;
    /// let val = opt.insert(1);
    /// assert_eq!(*val, 1);
    /// assert_eq!(opt.unwrap(), 1);
    /// let val = opt.insert(2);
    /// assert_eq!(*val, 2);
    /// *val = 3;
    /// assert_eq!(opt.unwrap(), 3);
    /// ```
    #[must_use = "if you intended to set a value, consider assignment instead"]
    #[inline]
    #[stable(feature = "option_insert", since = "1.53.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn insert(&mut self, value: T) -> &mut T
    where
        T: [const] Destruct,
    {
        *self = Some(value);

        // SAFETY: the code above just filled the option
        unsafe { self.as_mut().unwrap_unchecked() }
    }

    /// 如果 option 是 [`None`]，就把 `value` 插入进去，然后
    /// 返回一个指向包含的值的可变引用。
    ///
    /// 另请参阅 [`Option::insert`]，即使
    /// option 已经包含 [`Some`]，它也会更新值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut x = None;
    ///
    /// {
    ///     let y: &mut u32 = x.get_or_insert(5);
    ///     assert_eq!(y, &5);
    ///
    ///     *y = 7;
    /// }
    ///
    /// assert_eq!(x, Some(7));
    /// ```
    #[inline]
    #[stable(feature = "option_entry", since = "1.20.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn get_or_insert(&mut self, value: T) -> &mut T
    where
        T: [const] Destruct,
    {
        self.get_or_insert_with(const || value)
    }

    /// 如果 option 是 [`None`]，就把默认值插入进去，然后
    /// 返回一个指向包含的值的可变引用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut x = None;
    ///
    /// {
    ///     let y: &mut u32 = x.get_or_insert_default();
    ///     assert_eq!(y, &0);
    ///
    ///     *y = 7;
    /// }
    ///
    /// assert_eq!(x, Some(7));
    /// ```
    #[inline]
    #[stable(feature = "option_get_or_insert_default", since = "1.83.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn get_or_insert_default(&mut self) -> &mut T
    where
        T: [const] Default,
    {
        self.get_or_insert_with(T::default)
    }

    /// 如果 option 是 [`None`]，就把由 `f` 计算出的值插入进去，
    /// 然后返回一个指向包含的值的可变引用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut x = None;
    ///
    /// {
    ///     let y: &mut u32 = x.get_or_insert_with(|| 5);
    ///     assert_eq!(y, &5);
    ///
    ///     *y = 7;
    /// }
    ///
    /// assert_eq!(x, Some(7));
    /// ```
    #[inline]
    #[stable(feature = "option_entry", since = "1.20.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn get_or_insert_with<F>(&mut self, f: F) -> &mut T
    where
        F: [const] FnOnce() -> T + [const] Destruct,
    {
        if let None = self {
            // The effect of the following statement is identical to
            //     *self = Some(f());
            // except that it does not drop the old value of `*self`. This is not a leak, because
            // we just checked that the old value is `None`, which contains no fields to drop.
            // This implementation strategy
            //
            // * avoids needing a `T: [const] Destruct` bound, to the benefit of `const` callers,
            // * and avoids possibly compiling needless drop code (as would sometimes happen in the
            //   previous implementation), to the benefit of non-`const` callers.
            //
            // FIXME(const-hack): It would be nice if this weird trick were made obsolete
            // (though that is likely to be hard/wontfix).
            //
            // It could also be expressed as `unsafe { core::ptr::write(self, Some(f())) }`, but
            // no reason is currently known to use additional unsafe code here.

            mem::forget(self.replace(f()));
        }

        // SAFETY: a `None` variant for `self` would have been replaced by a `Some`
        // variant in the code above.
        unsafe { self.as_mut().unwrap_unchecked() }
    }

    /// 如果 option 是 `None`，就调用这个闭包，如果成功就插入它的输出。
    ///
    /// 如果闭包返回一个残留值（例如 `Err` 或 `None`），
    /// 就返回那个残留值，不插入任何东西。
    ///
    /// 如果 option 是 `Some`，不插入任何东西。
    ///
    /// 除非返回了残留值，否则会输出一个指向 option 的值
    /// 的可变引用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(option_get_or_try_insert_with)]
    /// let mut o1: Option<u32> = None;
    /// let mut o2: Option<u8> = None;
    ///
    /// let number = "12345";
    ///
    /// assert_eq!(o1.get_or_try_insert_with(|| number.parse()).copied(), Ok(12345));
    /// assert!(o2.get_or_try_insert_with(|| number.parse()).is_err());
    /// assert_eq!(o1, Some(12345));
    /// assert_eq!(o2, None);
    /// ```
    #[inline]
    #[unstable(feature = "option_get_or_try_insert_with", issue = "143648")]
    pub fn get_or_try_insert_with<'a, R, F>(
        &'a mut self,
        f: F,
    ) -> <R::Residual as Residual<&'a mut T>>::TryType
    where
        F: FnOnce() -> R,
        R: Try<Output = T, Residual: Residual<&'a mut T>>,
    {
        if let None = self {
            *self = Some(f()?);
        }
        // SAFETY: a `None` variant for `self` would have been replaced by a `Some`
        // variant in the code above.

        Try::from_output(unsafe { self.as_mut().unwrap_unchecked() })
    }

    /////////////////////////////////////////////////////////////////////////
    // Misc
    /////////////////////////////////////////////////////////////////////////

    /// 把值从 option 中取出，在原来的位置留下一个 [`None`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut x = Some(2);
    /// let y = x.take();
    /// assert_eq!(x, None);
    /// assert_eq!(y, Some(2));
    ///
    /// let mut x: Option<u32> = None;
    /// let y = x.take();
    /// assert_eq!(x, None);
    /// assert_eq!(y, None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_option", since = "1.83.0")]
    #[expect(clippy::mem_replace_option_with_none, reason = "implements Option::take")]
    pub const fn take(&mut self) -> Option<T> {
        // FIXME(const-hack) replace `mem::replace` by `mem::take` when the latter is const ready
        mem::replace(self, None)
    }

    /// 把值从 option 中取出，但只当谓词对
    /// 指向这个值的可变引用求值为 `true` 时才这样做。
    ///
    /// 换句话说，如果谓词返回 `true`，就把 `self` 替换为 `None`。
    /// 这个方法的操作和 [`Option::take`] 类似，但是有条件的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut x = Some(42);
    ///
    /// let prev = x.take_if(|v| if *v == 42 {
    ///     *v += 1;
    ///     false
    /// } else {
    ///     false
    /// });
    /// assert_eq!(x, Some(43));
    /// assert_eq!(prev, None);
    ///
    /// let prev = x.take_if(|v| *v == 43);
    /// assert_eq!(x, None);
    /// assert_eq!(prev, Some(43));
    /// ```
    #[inline]
    #[stable(feature = "option_take_if", since = "1.80.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn take_if<P>(&mut self, predicate: P) -> Option<T>
    where
        P: [const] FnOnce(&mut T) -> bool + [const] Destruct,
    {
        if self.as_mut().is_some_and(predicate) { self.take() } else { None }
    }

    /// 用参数给出的值替换 option 中的实际值，
    /// 如果有旧值就返回它，
    /// 在原来的位置留下一个 [`Some`]，两个值都不置为未初始化。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut x = Some(2);
    /// let old = x.replace(5);
    /// assert_eq!(x, Some(5));
    /// assert_eq!(old, Some(2));
    ///
    /// let mut x = None;
    /// let old = x.replace(3);
    /// assert_eq!(x, Some(3));
    /// assert_eq!(old, None);
    /// ```
    #[inline]
    #[stable(feature = "option_replace", since = "1.31.0")]
    #[rustc_const_stable(feature = "const_option", since = "1.83.0")]
    #[expect(clippy::mem_replace_option_with_some, reason = "implements Option::replace")]
    pub const fn replace(&mut self, value: T) -> Option<T> {
        mem::replace(self, Some(value))
    }

    /// 用 `self` 中的值和另一个 `Option` 中的值组成一个元组。
    ///
    /// 如果 `self` 是 `Some(s)` 而 `other` 是 `Some(o)`，这个方法返回 `Some((s, o))`。
    /// 否则，返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Some(1);
    /// let y = Some("hi");
    /// let z = None::<u8>;
    ///
    /// assert_eq!(x.zip(y), Some((1, "hi")));
    /// assert_eq!(x.zip(z), None);
    /// ```
    #[stable(feature = "option_zip_option", since = "1.46.0")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn zip<U>(self, other: Option<U>) -> Option<(T, U)>
    where
        T: [const] Destruct,
        U: [const] Destruct,
    {
        match (self, other) {
            (Some(a), Some(b)) => Some((a, b)),
            _ => None,
        }
    }

    /// 用函数 `f` 把 `self` 中的值和另一个 `Option` 中的值组合起来。
    ///
    /// 如果 `self` 是 `Some(s)` 而 `other` 是 `Some(o)`，这个方法返回 `Some(f(s, o))`。
    /// 否则，返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(option_zip)]
    ///
    /// #[derive(Debug, PartialEq)]
    /// struct Point {
    ///     x: f64,
    ///     y: f64,
    /// }
    ///
    /// impl Point {
    ///     fn new(x: f64, y: f64) -> Self {
    ///         Self { x, y }
    ///     }
    /// }
    ///
    /// let x = Some(17.5);
    /// let y = Some(42.7);
    ///
    /// assert_eq!(x.zip_with(y, Point::new), Some(Point { x: 17.5, y: 42.7 }));
    /// assert_eq!(x.zip_with(None, Point::new), None);
    /// ```
    #[unstable(feature = "option_zip", issue = "70086")]
    #[rustc_const_unstable(feature = "const_option_ops", issue = "143956")]
    pub const fn zip_with<U, F, R>(self, other: Option<U>, f: F) -> Option<R>
    where
        F: [const] FnOnce(T, U) -> R + [const] Destruct,
        T: [const] Destruct,
        U: [const] Destruct,
    {
        match (self, other) {
            (Some(a), Some(b)) => Some(f(a, b)),
            _ => None,
        }
    }

    /// 把两个 option 归约为一个，如果两个都是 `Some` 就使用提供的函数。
    ///
    /// 如果 `self` 是 `Some(s)` 而 `other` 是 `Some(o)`，这个方法返回 `Some(f(s, o))`。
    /// 否则，如果 `self` 和 `other` 中只有一个是 `Some`，就返回那一个。
    /// 如果 `self` 和 `other` 都是 `None`，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(option_reduce)]
    ///
    /// let s12 = Some(12);
    /// let s17 = Some(17);
    /// let n = None;
    /// let f = |a, b| a + b;
    ///
    /// assert_eq!(s12.reduce(s17, f), Some(29));
    /// assert_eq!(s12.reduce(n, f), Some(12));
    /// assert_eq!(n.reduce(s17, f), Some(17));
    /// assert_eq!(n.reduce(n, f), None);
    /// ```
    #[unstable(feature = "option_reduce", issue = "144273")]
    pub fn reduce<U, R, F>(self, other: Option<U>, f: F) -> Option<R>
    where
        T: Into<R>,
        U: Into<R>,
        F: FnOnce(T, U) -> R,
    {
        match (self, other) {
            (Some(a), Some(b)) => Some(f(a, b)),
            (Some(a), _) => Some(a.into()),
            (_, Some(b)) => Some(b.into()),
            _ => None,
        }
    }
}

impl<T: IntoIterator> Option<T> {
    /// 把一个可选的迭代器转换为一个迭代器。
    ///
    /// 如果 `self` 是 `None`，得到的迭代器就是空的。
    /// 否则，用 `Some` 值创建一个迭代器并返回。
    /// # <a id="examples"></a>示例
    /// ```
    /// #![feature(option_into_flat_iter)]
    ///
    /// let o1 = Some([1, 2]);
    /// let o2 = None::<&[usize]>;
    ///
    /// assert_eq!(o1.into_flat_iter().collect::<Vec<_>>(), [1, 2]);
    /// assert_eq!(o2.into_flat_iter().collect::<Vec<_>>(), Vec::<&usize>::new());
    /// ```
    #[unstable(feature = "option_into_flat_iter", issue = "148441")]
    pub fn into_flat_iter(self) -> OptionFlatten<T::IntoIter> {
        OptionFlatten { iter: self.map(IntoIterator::into_iter) }
    }
}

impl<T, U> Option<(T, U)> {
    /// 对一个包含由两个 option 组成的元组的 option 进行解压缩。
    ///
    /// 如果 `self` 是 `Some((a, b))`，这个方法返回 `(Some(a), Some(b))`。
    /// 否则，返回 `(None, None)`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Some((1, "hi"));
    /// let y = None::<(u8, u32)>;
    ///
    /// assert_eq!(x.unzip(), (Some(1), Some("hi")));
    /// assert_eq!(y.unzip(), (None, None));
    /// ```
    #[inline]
    #[stable(feature = "unzip_option", since = "1.66.0")]
    pub fn unzip(self) -> (Option<T>, Option<U>) {
        match self {
            Some((a, b)) => (Some(a), Some(b)),
            None => (None, None),
        }
    }
}

impl<T> Option<&T> {
    /// 把 `Option<&T>` 映射为 `Option<T>`，做法是复制
    /// option 的内容。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 12;
    /// let opt_x = Some(&x);
    /// assert_eq!(opt_x, Some(&12));
    /// let copied = opt_x.copied();
    /// assert_eq!(copied, Some(12));
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "copied", since = "1.35.0")]
    #[rustc_const_stable(feature = "const_option", since = "1.83.0")]
    pub const fn copied(self) -> Option<T>
    where
        T: Copy,
    {
        // FIXME(const-hack): this implementation, which sidesteps using `Option::map` since it's not const
        // ready yet, should be reverted when possible to avoid code repetition
        match self {
            Some(&v) => Some(v),
            None => None,
        }
    }

    /// 把 `Option<&T>` 映射为 `Option<T>`，做法是克隆
    /// option 的内容。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = 12;
    /// let opt_x = Some(&x);
    /// assert_eq!(opt_x, Some(&12));
    /// let cloned = opt_x.cloned();
    /// assert_eq!(cloned, Some(12));
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[expect(clippy::map_clone, reason = "implements Option::cloned")]
    pub fn cloned(self) -> Option<T>
    where
        T: Clone,
    {
        self.map(T::clone)
    }
}

impl<T> Option<&mut T> {
    /// 把 `Option<&mut T>` 映射为 `Option<T>`，做法是复制
    /// option 的内容。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut x = 12;
    /// let opt_x = Some(&mut x);
    /// assert_eq!(opt_x, Some(&mut 12));
    /// let copied = opt_x.copied();
    /// assert_eq!(copied, Some(12));
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "copied", since = "1.35.0")]
    #[rustc_const_stable(feature = "const_option", since = "1.83.0")]
    pub const fn copied(self) -> Option<T>
    where
        T: Copy,
    {
        match self {
            Some(&mut t) => Some(t),
            None => None,
        }
    }

    /// 把 `Option<&mut T>` 映射为 `Option<T>`，做法是克隆
    /// option 的内容。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut x = 12;
    /// let opt_x = Some(&mut x);
    /// assert_eq!(opt_x, Some(&mut 12));
    /// let cloned = opt_x.cloned();
    /// assert_eq!(cloned, Some(12));
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(since = "1.26.0", feature = "option_ref_mut_cloned")]
    pub fn cloned(self) -> Option<T>
    where
        T: Clone,
    {
        self.as_deref().cloned()
    }
}

impl<T, E> Option<Result<T, E>> {
    /// 把一个 [`Result`] 的 `Option` 转置为一个 `Option` 的 [`Result`]。
    ///
    /// <code>[Some]\([Ok]\(\_))</code> 会被映射为 <code>[Ok]\([Some]\(\_))</code>，
    /// <code>[Some]\([Err]\(\_))</code> 会被映射为 <code>[Err]\(\_)</code>，
    /// 而 [`None`] 会被映射为 <code>[Ok]\([None])</code>。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #[derive(Debug, Eq, PartialEq)]
    /// struct SomeErr;
    ///
    /// let x: Option<Result<i32, SomeErr>> = Some(Ok(5));
    /// let y: Result<Option<i32>, SomeErr> = Ok(Some(5));
    /// assert_eq!(x.transpose(), y);
    /// ```
    #[inline]
    #[stable(feature = "transpose_result", since = "1.33.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    #[rustc_const_stable(feature = "const_option", since = "1.83.0")]
    pub const fn transpose(self) -> Result<Option<T>, E> {
        match self {
            Some(Ok(x)) => Ok(Some(x)),
            Some(Err(e)) => Err(e),
            None => Ok(None),
        }
    }
}

#[cfg_attr(not(panic = "immediate-abort"), inline(never))]
#[cfg_attr(panic = "immediate-abort", inline)]
#[cold]
#[track_caller]
const fn unwrap_failed() -> ! {
    panic("called `Option::unwrap()` on a `None` value")
}

// This is a separate function to reduce the code size of .expect() itself.
#[cfg_attr(not(panic = "immediate-abort"), inline(never))]
#[cfg_attr(panic = "immediate-abort", inline)]
#[cold]
#[track_caller]
const fn expect_failed(msg: &str) -> ! {
    panic_display(&msg)
}

/////////////////////////////////////////////////////////////////////////////
// Trait implementations
/////////////////////////////////////////////////////////////////////////////

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_clone", issue = "142757")]
const impl<T> Clone for Option<T>
where
    // FIXME(const_hack): the T: [const] Destruct should be inferred from the Self: [const] Destruct in clone_from.
    // See https://github.com/rust-lang/rust/issues/144207
    T: [const] Clone + [const] Destruct,
{
    #[inline]
    fn clone(&self) -> Self {
        match self {
            Some(x) => Some(x.clone()),
            None => None,
        }
    }

    #[inline]
    fn clone_from(&mut self, source: &Self) {
        match (self, source) {
            (Some(to), Some(from)) => to.clone_from(from),
            (to, from) => *to = from.clone(),
        }
    }
}

#[unstable(feature = "ergonomic_clones", issue = "132290")]
impl<T> crate::clone::UseCloned for Option<T> where T: crate::clone::UseCloned {}

#[doc(hidden)]
#[unstable(feature = "trivial_clone", issue = "none")]
#[rustc_const_unstable(feature = "const_clone", issue = "142757")]
const unsafe impl<T> TrivialClone for Option<T> where T: [const] TrivialClone + [const] Destruct {}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<T> Default for Option<T> {
    /// 返回 [`None`][Option::None]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let opt: Option<u32> = Option::default();
    /// assert!(opt.is_none());
    /// ```
    #[inline]
    fn default() -> Option<T> {
        None
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_iter", issue = "92476")]
const impl<T> IntoIterator for Option<T> {
    type Item = T;
    type IntoIter = IntoIter<T>;

    /// 返回一个遍历可能包含的值的消费迭代器。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = Some("string");
    /// let v: Vec<&str> = x.into_iter().collect();
    /// assert_eq!(v, ["string"]);
    ///
    /// let x = None;
    /// let v: Vec<&str> = x.into_iter().collect();
    /// assert!(v.is_empty());
    /// ```
    #[inline]
    fn into_iter(self) -> IntoIter<T> {
        IntoIter { inner: Item { opt: self } }
    }
}

#[stable(since = "1.4.0", feature = "option_iter")]
impl<'a, T> IntoIterator for &'a Option<T> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

#[stable(since = "1.4.0", feature = "option_iter")]
impl<'a, T> IntoIterator for &'a mut Option<T> {
    type Item = &'a mut T;
    type IntoIter = IterMut<'a, T>;

    fn into_iter(self) -> IterMut<'a, T> {
        self.iter_mut()
    }
}

#[stable(since = "1.12.0", feature = "option_from")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<T> for Option<T> {
    /// 把 `val` 移进一个新的 [`Some`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let o: Option<u8> = Option::from(67);
    ///
    /// assert_eq!(Some(67), o);
    /// ```
    fn from(val: T) -> Option<T> {
        Some(val)
    }
}

#[stable(feature = "option_ref_from_ref_option", since = "1.30.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<'a, T> From<&'a Option<T>> for Option<&'a T> {
    /// 把 `&Option<T>` 转换为 `Option<&T>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 把一个 <code>[Option]<[String]></code> 转换为一个 <code>[Option]<[usize]></code>，同时保留
    /// 原来的值。[`map`] 方法按值接受 `self` 参数，消费原来的值，
    /// 所以这个技巧先用 `from` 取得一个 [`Option`]，
    /// 它包含一个指向原来的 option 内部的值的引用。
    ///
    /// [`map`]: Option::map
    /// [String]: ../../std/string/struct.String.html "String"
    ///
    /// ```
    /// let s: Option<String> = Some(String::from("Hello, Rustaceans!"));
    /// let o: Option<usize> = Option::from(&s).map(|ss: &String| ss.len());
    ///
    /// println!("Can still print s: {s:?}");
    ///
    /// assert_eq!(o, Some(18));
    /// ```
    fn from(o: &'a Option<T>) -> Option<&'a T> {
        o.as_ref()
    }
}

#[stable(feature = "option_ref_from_ref_option", since = "1.30.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<'a, T> From<&'a mut Option<T>> for Option<&'a mut T> {
    /// 把 `&mut Option<T>` 转换为 `Option<&mut T>`
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = Some(String::from("Hello"));
    /// let o: Option<&mut String> = Option::from(&mut s);
    ///
    /// match o {
    ///     Some(t) => *t = String::from("Hello, Rustaceans!"),
    ///     None => (),
    /// }
    ///
    /// assert_eq!(s, Some(String::from("Hello, Rustaceans!")));
    /// ```
    fn from(o: &'a mut Option<T>) -> Option<&'a mut T> {
        o.as_mut()
    }
}

// Ideally, LLVM should be able to optimize our derive code to this.
// Once https://github.com/llvm/llvm-project/issues/52622 is fixed, we can
// go back to deriving `PartialEq`.
#[stable(feature = "rust1", since = "1.0.0")]
impl<T> crate::marker::StructuralPartialEq for Option<T> {}
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T: [const] PartialEq> PartialEq for Option<T> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        // Spelling out the cases explicitly optimizes better than
        // `_ => false`
        match (self, other) {
            (Some(l), Some(r)) => *l == *r,
            (Some(_), None) => false,
            (None, Some(_)) => false,
            (None, None) => true,
        }
    }
}

// Manually implementing here somewhat improves codegen for
// https://github.com/rust-lang/rust/issues/49892, although still
// not optimal.
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T: [const] PartialOrd> PartialOrd for Option<T> {
    /// 细节请看[文档](https://doc.rust-lang.org/std/option/#comparison-operators)。
    /// [`None`] 总是小于任何 [`Some`]
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        match (self, other) {
            (Some(l), Some(r)) => l.partial_cmp(r),
            (Some(_), None) => Some(cmp::Ordering::Greater),
            (None, Some(_)) => Some(cmp::Ordering::Less),
            (None, None) => Some(cmp::Ordering::Equal),
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T: [const] Ord> Ord for Option<T> {
    #[inline]
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        match (self, other) {
            (Some(l), Some(r)) => l.cmp(r),
            (Some(_), None) => cmp::Ordering::Greater,
            (None, Some(_)) => cmp::Ordering::Less,
            (None, None) => cmp::Ordering::Equal,
        }
    }
}

/////////////////////////////////////////////////////////////////////////////
// The Option Iterators
/////////////////////////////////////////////////////////////////////////////

#[derive(Clone, Debug)]
struct Item<A> {
    opt: Option<A>,
}

#[rustc_const_unstable(feature = "const_iter", issue = "92476")]
const impl<A> Iterator for Item<A> {
    type Item = A;

    #[inline]
    fn next(&mut self) -> Option<A> {
        self.opt.take()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = self.opt.len();
        (len, Some(len))
    }
}

impl<A> DoubleEndedIterator for Item<A> {
    #[inline]
    fn next_back(&mut self) -> Option<A> {
        self.opt.take()
    }
}

impl<A> ExactSizeIterator for Item<A> {
    #[inline]
    fn len(&self) -> usize {
        self.opt.len()
    }
}
impl<A> FusedIterator for Item<A> {}
unsafe impl<A> TrustedLen for Item<A> {}

/// 一个遍历对 [`Option`] 的 [`Some`] 变体的引用的迭代器。
///
/// 如果 [`Option`] 是 [`Some`]，迭代器产出一个值，否则不产出任何值。
///
/// 这个 `struct` 由 [`Option::iter`] 函数创建。
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Debug)]
pub struct Iter<'a, A: 'a> {
    inner: Item<&'a A>,
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, A> Iterator for Iter<'a, A> {
    type Item = &'a A;

    #[inline]
    fn next(&mut self) -> Option<&'a A> {
        self.inner.next()
    }
    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, A> DoubleEndedIterator for Iter<'a, A> {
    #[inline]
    fn next_back(&mut self) -> Option<&'a A> {
        self.inner.next_back()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<A> ExactSizeIterator for Iter<'_, A> {}

#[stable(feature = "fused", since = "1.26.0")]
impl<A> FusedIterator for Iter<'_, A> {}

#[unstable(feature = "trusted_len", issue = "37572")]
unsafe impl<A> TrustedLen for Iter<'_, A> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<A> Clone for Iter<'_, A> {
    #[inline]
    fn clone(&self) -> Self {
        Iter { inner: self.inner.clone() }
    }
}

/// 一个遍历对 [`Option`] 的 [`Some`] 变体的可变引用的迭代器。
///
/// 如果 [`Option`] 是 [`Some`]，迭代器产出一个值，否则不产出任何值。
///
/// 这个 `struct` 由 [`Option::iter_mut`] 函数创建。
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Debug)]
pub struct IterMut<'a, A: 'a> {
    inner: Item<&'a mut A>,
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, A> Iterator for IterMut<'a, A> {
    type Item = &'a mut A;

    #[inline]
    fn next(&mut self) -> Option<&'a mut A> {
        self.inner.next()
    }
    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, A> DoubleEndedIterator for IterMut<'a, A> {
    #[inline]
    fn next_back(&mut self) -> Option<&'a mut A> {
        self.inner.next_back()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<A> ExactSizeIterator for IterMut<'_, A> {}

#[stable(feature = "fused", since = "1.26.0")]
impl<A> FusedIterator for IterMut<'_, A> {}
#[unstable(feature = "trusted_len", issue = "37572")]
unsafe impl<A> TrustedLen for IterMut<'_, A> {}

/// 一个遍历 [`Option`] 的 [`Some`] 变体中的值的迭代器。
///
/// 如果 [`Option`] 是 [`Some`]，迭代器产出一个值，否则不产出任何值。
///
/// 这个 `struct` 由 [`Option::into_iter`] 函数创建。
#[derive(Clone, Debug)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct IntoIter<A> {
    inner: Item<A>,
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_iter", issue = "92476")]
const impl<A> Iterator for IntoIter<A> {
    type Item = A;

    #[inline]
    fn next(&mut self) -> Option<A> {
        self.inner.next()
    }
    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<A> DoubleEndedIterator for IntoIter<A> {
    #[inline]
    fn next_back(&mut self) -> Option<A> {
        self.inner.next_back()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<A> ExactSizeIterator for IntoIter<A> {}

#[stable(feature = "fused", since = "1.26.0")]
impl<A> FusedIterator for IntoIter<A> {}

#[unstable(feature = "trusted_len", issue = "37572")]
#[rustc_const_unstable(feature = "const_iter", issue = "92476")]
const unsafe impl<A> TrustedLen for IntoIter<A> {}

/// 由 [`Option::into_flat_iter`] 产生的迭代器。更多信息请看它的文档。
#[derive(Clone, Debug)]
#[unstable(feature = "option_into_flat_iter", issue = "148441")]
pub struct OptionFlatten<A> {
    iter: Option<A>,
}

#[unstable(feature = "option_into_flat_iter", issue = "148441")]
impl<A: Iterator> Iterator for OptionFlatten<A> {
    type Item = A::Item;

    fn next(&mut self) -> Option<Self::Item> {
        match &mut self.iter {
            Some(iter) => iter.next(),
            None => None,
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        match &self.iter {
            Some(iter) => iter.size_hint(),
            None => (0, Some(0)),
        }
    }

    fn advance_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
        match &mut self.iter {
            Some(iter) => iter.advance_by(n),
            None => NonZero::new(n).map_or(Ok(()), Err),
        }
    }

    fn nth(&mut self, n: usize) -> Option<Self::Item> {
        match &mut self.iter {
            Some(iter) => iter.nth(n),
            None => None,
        }
    }

    fn fold<Acc, Fold>(self, init: Acc, fold: Fold) -> Acc
    where
        Fold: FnMut(Acc, Self::Item) -> Acc,
    {
        match self.iter {
            Some(iter) => iter.fold(init, fold),
            None => init,
        }
    }

    fn try_fold<Acc, Fold, R>(&mut self, init: Acc, fold: Fold) -> R
    where
        Fold: FnMut(Acc, Self::Item) -> R,
        R: Try<Output = Acc>,
    {
        match &mut self.iter {
            Some(iter) => iter.try_fold(init, fold),
            None => try { init },
        }
    }

    fn count(self) -> usize {
        match self.iter {
            Some(iter) => iter.count(),
            None => 0,
        }
    }

    fn last(self) -> Option<Self::Item> {
        match self.iter {
            Some(iter) => iter.last(),
            None => None,
        }
    }
}

#[unstable(feature = "option_into_flat_iter", issue = "148441")]
impl<A: DoubleEndedIterator> DoubleEndedIterator for OptionFlatten<A> {
    fn next_back(&mut self) -> Option<Self::Item> {
        match &mut self.iter {
            Some(iter) => iter.next_back(),
            None => None,
        }
    }

    fn advance_back_by(&mut self, n: usize) -> Result<(), NonZero<usize>> {
        match &mut self.iter {
            Some(iter) => iter.advance_back_by(n),
            None => NonZero::new(n).map_or(Ok(()), Err),
        }
    }

    fn nth_back(&mut self, n: usize) -> Option<Self::Item> {
        match &mut self.iter {
            Some(iter) => iter.nth_back(n),
            None => None,
        }
    }

    fn rfold<Acc, Fold>(self, init: Acc, fold: Fold) -> Acc
    where
        Fold: FnMut(Acc, Self::Item) -> Acc,
    {
        match self.iter {
            Some(iter) => iter.rfold(init, fold),
            None => init,
        }
    }

    fn try_rfold<Acc, Fold, R>(&mut self, init: Acc, fold: Fold) -> R
    where
        Fold: FnMut(Acc, Self::Item) -> R,
        R: Try<Output = Acc>,
    {
        match &mut self.iter {
            Some(iter) => iter.try_rfold(init, fold),
            None => try { init },
        }
    }
}

#[unstable(feature = "option_into_flat_iter", issue = "148441")]
impl<A: ExactSizeIterator> ExactSizeIterator for OptionFlatten<A> {}

#[unstable(feature = "option_into_flat_iter", issue = "148441")]
impl<A: FusedIterator> FusedIterator for OptionFlatten<A> {}

#[unstable(feature = "option_into_flat_iter", issue = "148441")]
unsafe impl<A: TrustedLen> TrustedLen for OptionFlatten<A> {}

/////////////////////////////////////////////////////////////////////////////
// FromIterator
/////////////////////////////////////////////////////////////////////////////

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, V: FromIterator<T>> FromIterator<Option<T>> for Option<V> {
    /// 取出 [`Iterator`] 中的每个元素：如果它是 [`None`][Option::None]，
    /// 就不再取出更多的元素，并返回这个 [`None`][Option::None]。
    /// 如果没有出现 [`None`][Option::None]，就返回一个类型为
    /// `V` 的容器，其中包含每个 [`Option`] 的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 下面是一个例子，它给向量中的每个整数加一。
    /// 我们用的是 `add` 的带检查版本，它返回 `None`，如果
    /// 计算会导致溢出的话。
    ///
    /// ```
    /// let items = vec![0_u16, 1, 2];
    ///
    /// let res: Option<Vec<u16>> = items
    ///     .iter()
    ///     .map(|x| x.checked_add(1))
    ///     .collect();
    ///
    /// assert_eq!(res, Some(vec![1, 2, 3]));
    /// ```
    ///
    /// 如你所见，这会返回预期的有效项。
    ///
    /// 下面是另一个例子，它试图从另一个整数列表中
    /// 逐个减一，这次检查是否下溢：
    ///
    /// ```
    /// let items = vec![2_u16, 1, 0];
    ///
    /// let res: Option<Vec<u16>> = items
    ///     .iter()
    ///     .map(|x| x.checked_sub(1))
    ///     .collect();
    ///
    /// assert_eq!(res, None);
    /// ```
    ///
    /// 由于最后一个元素是零，它会下溢。因此，结果的
    /// 值是 `None`。
    ///
    /// 下面是上一个例子的一个变体，它表明
    /// 在遇到第一个 `None` 之后，就不会再从 `iter` 中取出更多的元素。
    ///
    /// ```
    /// let items = vec![3_u16, 2, 1, 10];
    ///
    /// let mut shared = 0;
    ///
    /// let res: Option<Vec<u16>> = items
    ///     .iter()
    ///     .map(|x| { shared += x; x.checked_sub(2) })
    ///     .collect();
    ///
    /// assert_eq!(res, None);
    /// assert_eq!(shared, 6);
    /// ```
    ///
    /// 由于第三个元素导致了下溢，后面的元素都没有被取出，
    /// 所以 `shared` 的最终值是 6（= `3 + 2 + 1`），而不是 16。
    #[inline]
    fn from_iter<I: IntoIterator<Item = Option<T>>>(iter: I) -> Option<V> {
        iter::try_process(iter.into_iter(), |i| i.collect())
    }
}

#[unstable(feature = "try_trait_v2", issue = "84277", old_name = "try_trait")]
#[rustc_const_unstable(feature = "const_try", issue = "74935")]
const impl<T> ops::Try for Option<T> {
    type Output = T;
    type Residual = Option<!>;

    #[inline]
    fn from_output(output: Self::Output) -> Self {
        Some(output)
    }

    #[inline]
    fn branch(self) -> ControlFlow<Self::Residual, Self::Output> {
        match self {
            Some(v) => ControlFlow::Continue(v),
            None => ControlFlow::Break(None),
        }
    }
}

#[unstable(feature = "try_trait_v2", issue = "84277", old_name = "try_trait")]
#[rustc_const_unstable(feature = "const_try", issue = "74935")]
// Note: manually specifying the residual type instead of using the default to work around
// https://github.com/rust-lang/rust/issues/99940
const impl<T> ops::FromResidual<Option<!>> for Option<T> {
    #[inline]
    fn from_residual(residual: Option<!>) -> Self {
        match residual {
            None => None,
        }
    }
}

#[diagnostic::do_not_recommend]
#[unstable(feature = "try_trait_v2_yeet", issue = "96374")]
#[rustc_const_unstable(feature = "const_try", issue = "74935")]
const impl<T> ops::FromResidual<ops::Yeet<()>> for Option<T> {
    #[inline]
    fn from_residual(ops::Yeet(()): ops::Yeet<()>) -> Self {
        None
    }
}

#[unstable(feature = "try_trait_v2_residual", issue = "91285")]
#[rustc_const_unstable(feature = "const_try", issue = "74935")]
const impl<T> ops::Residual<T> for Option<!> {
    type TryType = Option<T>;
}

impl<T> Option<Option<T>> {
    /// 把 `Option<Option<T>>` 转换为 `Option<T>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let x: Option<Option<u32>> = Some(Some(6));
    /// assert_eq!(Some(6), x.flatten());
    ///
    /// let x: Option<Option<u32>> = Some(None);
    /// assert_eq!(None, x.flatten());
    ///
    /// let x: Option<Option<u32>> = None;
    /// assert_eq!(None, x.flatten());
    /// ```
    ///
    /// 摊平一次只会去掉一层嵌套：
    ///
    /// ```
    /// let x: Option<Option<Option<u32>>> = Some(Some(Some(6)));
    /// assert_eq!(Some(Some(6)), x.flatten());
    /// assert_eq!(Some(6), x.flatten().flatten());
    /// ```
    #[inline]
    #[stable(feature = "option_flattening", since = "1.40.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    #[rustc_const_stable(feature = "const_option", since = "1.83.0")]
    pub const fn flatten(self) -> Option<T> {
        // FIXME(const-hack): could be written with `and_then`
        match self {
            Some(inner) => inner,
            None => None,
        }
    }
}

impl<'a, T> Option<&'a Option<T>> {
    /// 把 `Option<&Option<T>>` 转换为 `Option<&T>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(option_reference_flattening)]
    ///
    /// let x: Option<&Option<u32>> = Some(&Some(6));
    /// assert_eq!(Some(&6), x.flatten_ref());
    ///
    /// let x: Option<&Option<u32>> = Some(&None);
    /// assert_eq!(None, x.flatten_ref());
    ///
    /// let x: Option<&Option<u32>> = None;
    /// assert_eq!(None, x.flatten_ref());
    /// ```
    #[inline]
    #[unstable(feature = "option_reference_flattening", issue = "149221")]
    pub const fn flatten_ref(self) -> Option<&'a T> {
        match self {
            Some(inner) => inner.as_ref(),
            None => None,
        }
    }
}

impl<'a, T> Option<&'a mut Option<T>> {
    /// 把 `Option<&mut Option<T>>` 转换为 `&Option<T>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(option_reference_flattening)]
    ///
    /// let y = &mut Some(6);
    /// let x: Option<&mut Option<u32>> = Some(y);
    /// assert_eq!(Some(&6), x.flatten_ref());
    ///
    /// let y: &mut Option<u32> = &mut None;
    /// let x: Option<&mut Option<u32>> = Some(y);
    /// assert_eq!(None, x.flatten_ref());
    ///
    /// let x: Option<&mut Option<u32>> = None;
    /// assert_eq!(None, x.flatten_ref());
    /// ```
    #[inline]
    #[unstable(feature = "option_reference_flattening", issue = "149221")]
    pub const fn flatten_ref(self) -> Option<&'a T> {
        match self {
            Some(inner) => inner.as_ref(),
            None => None,
        }
    }

    /// 把 `Option<&mut Option<T>>` 转换为 `Option<&mut T>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(option_reference_flattening)]
    ///
    /// let y: &mut Option<u32> = &mut Some(6);
    /// let x: Option<&mut Option<u32>> = Some(y);
    /// assert_eq!(Some(&mut 6), x.flatten_mut());
    ///
    /// let y: &mut Option<u32> = &mut None;
    /// let x: Option<&mut Option<u32>> = Some(y);
    /// assert_eq!(None, x.flatten_mut());
    ///
    /// let x: Option<&mut Option<u32>> = None;
    /// assert_eq!(None, x.flatten_mut());
    /// ```
    #[inline]
    #[unstable(feature = "option_reference_flattening", issue = "149221")]
    pub const fn flatten_mut(self) -> Option<&'a mut T> {
        match self {
            Some(inner) => inner.as_mut(),
            None => None,
        }
    }
}

impl<T, const N: usize> [Option<T>; N] {
    /// 把一个 `[Option<T>; N]` 转置为一个 `Option<[T; N]>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(option_array_transpose)]
    /// # use std::option::Option;
    ///
    /// let data = [Some(0); 1000];
    /// let data: Option<[u8; 1000]> = data.transpose();
    /// assert_eq!(data, Some([0; 1000]));
    ///
    /// let data = [Some(0), None];
    /// let data: Option<[u8; 2]> = data.transpose();
    /// assert_eq!(data, None);
    /// ```
    #[inline]
    #[unstable(feature = "option_array_transpose", issue = "130828")]
    pub fn transpose(self) -> Option<[T; N]> {
        self.try_map(core::convert::identity)
    }
}
