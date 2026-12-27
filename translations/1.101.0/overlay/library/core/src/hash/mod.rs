//! 通用的哈希（hash）支持。
//!
//! 这个模块提供了一种通用的方法，用来计算一个值的[哈希值][hash]（哈希：把数据经过计算得到一个较短的摘要值）。
//! 哈希值最常见的用途是配合 [`HashMap`] 和 [`HashSet`] 使用。
//!
//! [hash]: https://en.wikipedia.org/wiki/Hash_function
//! [`HashMap`]: ../../std/collections/struct.HashMap.html
//! [`HashSet`]: ../../std/collections/struct.HashSet.html
//!
//! 让一个类型可以计算哈希值的最简单办法是使用 `#[derive(Hash)]`：
//!
//! # <a id="examples"></a>示例
//!
//! ```rust
//! use std::hash::{DefaultHasher, Hash, Hasher};
//!
//! #[derive(Hash)]
//! struct Person {
//!     id: u32,
//!     name: String,
//!     phone: u64,
//! }
//!
//! let person1 = Person {
//!     id: 5,
//!     name: "Janet".to_string(),
//!     phone: 555_666_7777,
//! };
//! let person2 = Person {
//!     id: 5,
//!     name: "Bob".to_string(),
//!     phone: 555_666_7777,
//! };
//!
//! assert!(calculate_hash(&person1) != calculate_hash(&person2));
//!
//! fn calculate_hash<T: Hash>(t: &T) -> u64 {
//!     let mut s = DefaultHasher::new();
//!     t.hash(&mut s);
//!     s.finish()
//! }
//! ```
//!
//! 如果你想更多地控制一个值怎样被计算哈希值，就需要实现
//! [`Hash`] trait：
//!
//! ```rust
//! use std::hash::{DefaultHasher, Hash, Hasher};
//!
//! struct Person {
//!     id: u32,
//!     # #[allow(dead_code)]
//!     name: String,
//!     phone: u64,
//! }
//!
//! impl Hash for Person {
//!     fn hash<H: Hasher>(&self, state: &mut H) {
//!         self.id.hash(state);
//!         self.phone.hash(state);
//!     }
//! }
//!
//! let person1 = Person {
//!     id: 5,
//!     name: "Janet".to_string(),
//!     phone: 555_666_7777,
//! };
//! let person2 = Person {
//!     id: 5,
//!     name: "Bob".to_string(),
//!     phone: 555_666_7777,
//! };
//!
//! assert_eq!(calculate_hash(&person1), calculate_hash(&person2));
//!
//! fn calculate_hash<T: Hash>(t: &T) -> u64 {
//!     let mut s = DefaultHasher::new();
//!     t.hash(&mut s);
//!     s.finish()
//! }
//! ```

#![stable(feature = "rust1", since = "1.0.0")]

#[stable(feature = "rust1", since = "1.0.0")]
#[allow(deprecated)]
pub use self::sip::SipHasher;
#[unstable(feature = "hashmap_internals", issue = "none")]
#[doc(hidden)]
pub use self::sip::SipHasher13;
use crate::{fmt, marker};

mod sip;

/// 可以计算哈希值的类型（哈希：把数据经过计算得到一个较短的摘要值）。
///
/// 实现了 `Hash` 的类型，可以调用 [`hash`] 把数据交给
/// 一个 [`Hasher`]（哈希器，负责算出哈希值的对象）实例，从而算出哈希值。
///
/// ## <a id="implementing-hash"></a>实现 `Hash`
///
/// 如果所有字段都实现了 `Hash`，你就可以用 `#[derive(Hash)]` 派生（让编译器自动生成实现）`Hash`。
/// 得到的哈希值，是把各个字段分别调用
/// [`hash`] 得到的值组合起来的结果。
///
/// ```
/// #[derive(Hash)]
/// struct Rustacean {
///     name: String,
///     country: String,
/// }
/// ```
///
/// 如果你想更多地控制一个值怎样被计算哈希值，当然也可以
/// 自己实现 `Hash` trait：
///
/// ```
/// use std::hash::{Hash, Hasher};
///
/// struct Person {
///     id: u32,
///     name: String,
///     phone: u64,
/// }
///
/// impl Hash for Person {
///     fn hash<H: Hasher>(&self, state: &mut H) {
///         self.id.hash(state);
///         self.phone.hash(state);
///     }
/// }
/// ```
///
/// ## <a id="hash-and-eq"></a>`Hash` 和 `Eq`
///
/// 同时实现 `Hash` 和 [`Eq`] 时，必须保证下面这条性质成立，
/// 这一点很重要：
///
/// ```text
/// k1 == k2 -> hash(k1) == hash(k2)
/// ```
///
/// 换句话说，如果两个键相等，它们的哈希值也必须相等。
/// [`HashMap`] 和 [`HashSet`] 都依赖这一行为。
///
/// 好在，在下面这种情况下，你不用操心怎样维持这条性质：
/// 用 `#[derive(PartialEq, Eq, Hash)]` 同时派生 [`Eq`] 和 `Hash` 的时候。
///
/// 违反这条性质属于逻辑错误（程序本身的错误）。
/// 逻辑错误会导致什么行为并没有明确规定，但 trait 的使用者必须确保这类逻辑错误*不会*导致
/// 未定义行为（Rust 不规定会发生什么）。这就是说，`unsafe` 代码**绝不能**指望下面这一点：
/// 这些方法总是正确的。
///
/// ## <a id="prefix-collisions"></a>前缀冲突
///
/// `hash` 的实现应该保证：
/// 传给 `Hasher` 的数据是“无前缀的”（prefix-free）。也就是说，
/// 不相等的值应当写出两串不同的值序列，
/// 而且这两串序列中的任何一串都不应该是另一串的前缀。
///
/// 举个例子，[`&str` 的 `Hash` 标准实现][impl]会额外传一个
/// `0xFF` 字节给 `Hasher`，使得 `("ab", "c")` 和 `("a",
/// "bc")` 这两个值算出的哈希值不同。
///
/// ## <a id="portability"></a>可移植性
///
/// 由于字节序（endianness，多字节数据中各个字节的排列顺序）和类型大小存在差异，`Hash` 传给 `Hasher` 的数据
/// 不应该被看作是可以跨平台移植的。此外，大多数标准库类型传出的数据，
/// 也不应该被看作在不同编译器版本之间保持稳定。
///
/// 这意味着，测试不应该去检查写死的哈希值，或者传给 `Hasher` 的数据，
/// 而应该检查与 `Eq` 的一致性（相等的值要有相等的哈希值）。
///
/// 如果一种序列化格式（把数据转成能保存或传输的形式的格式）想要做到跨平台或跨编译器版本都可移植，就应该
/// 要么不把哈希值编码进去，要么只依赖 `Hash` 和 `Hasher` 的实现，并且这些实现能
/// 提供额外的保证。
///
/// [`HashMap`]: ../../std/collections/struct.HashMap.html
/// [`HashSet`]: ../../std/collections/struct.HashSet.html
/// [`hash`]: Hash::hash
/// [impl]: ../../std/primitive.str.html#impl-Hash-for-str
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "Hash"]
pub trait Hash: marker::PointeeSized {
    /// 把这个值送入给定的 [`Hasher`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::hash::{DefaultHasher, Hash, Hasher};
    ///
    /// let mut hasher = DefaultHasher::new();
    /// 7920.hash(&mut hasher);
    /// println!("Hash is {:x}!", hasher.finish());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn hash<H: Hasher>(&self, state: &mut H);

    /// 把这种类型的一个切片送入给定的 [`Hasher`]。
    ///
    /// 这个方法只是为了图个方便，但它的实现方式
    /// 也明确不作规定。并不保证它等同于
    /// 反复调用 [`hash`]。所以，
    /// [`Hash`] 的实现者要记住这一点，在需要时自己调用 [`hash`]，也就是当
    /// 切片在 [`PartialEq`]
    /// 的实现里没有被当成一个整体的时候。
    ///
    /// 例如，给 [`VecDeque`] 实现这个 trait 时，可能会想当然地调用
    /// [`as_slices`]，然后对每个切片调用 [`hash_slice`]，但这样做
    /// 是错的，因为只要调用一次
    /// [`make_contiguous`]，这两个切片就会改变，而 [`PartialEq`]
    /// 的比较结果却不受影响。因为这些切片并不是被当作单独的
    /// 单元，而只是更大的双端队列（两头都能添加和取出的队列）的一部分，所以这个方法
    /// 不能使用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::hash::{DefaultHasher, Hash, Hasher};
    ///
    /// let mut hasher = DefaultHasher::new();
    /// let numbers = [6, 28, 496, 8128];
    /// Hash::hash_slice(&numbers, &mut hasher);
    /// println!("Hash is {:x}!", hasher.finish());
    /// ```
    ///
    /// [`VecDeque`]: ../../std/collections/struct.VecDeque.html
    /// [`as_slices`]: ../../std/collections/struct.VecDeque.html#method.as_slices
    /// [`make_contiguous`]: ../../std/collections/struct.VecDeque.html#method.make_contiguous
    /// [`hash`]: Hash::hash
    /// [`hash_slice`]: Hash::hash_slice
    #[stable(feature = "hash_slice", since = "1.3.0")]
    fn hash_slice<H: Hasher>(data: &[Self], state: &mut H)
    where
        Self: Sized,
    {
        for piece in data {
            piece.hash(state)
        }
    }
}

// Separate module to reexport the macro `Hash` from prelude without the trait `Hash`.
pub(crate) mod macros {
    /// 派生宏（自动生成实现的宏），用于生成 `Hash` trait 的实现。
    #[rustc_builtin_macro]
    #[stable(feature = "builtin_macro_prelude", since = "1.38.0")]
    #[allow_internal_unstable(core_intrinsics)]
    pub macro Hash($item:item) {
        /* compiler built-in */
    }
}
#[stable(feature = "builtin_macro_prelude", since = "1.38.0")]
#[doc(inline)]
pub use macros::Hash;

/// 一个用来对任意的字节流（一串连续的字节）做哈希的 trait（规定类型需要提供哪些能力的约定）。
///
/// `Hasher` 的实例通常代表一种状态，它在对数据做哈希的过程中会不断
/// 发生变化。
///
/// `Hasher` 提供的接口（可以调用的一组方法）相当简单：既可以取回算好的哈希值
/// （用 [`finish`]），也可以把整数以及字节切片写入它的
/// 实例（用 [`write`] 和 [`write_u8`] 等）。大多数时候，`Hasher`
/// 的实例都是和 [`Hash`] trait 配合使用的。
///
/// 这个 trait 不保证各种 `write_*` 方法是怎样
/// 定义的，所以 [`Hash`] 的实现不应该假定它们按某种
/// 特定的方式工作。例如，你不能假设调用一次 [`write_u32`]
/// 就相当于调用四次 [`write_u8`]。你也不能假设相邻的
/// `write` 调用会被合并起来。所以，举例来说，
/// ```
/// # fn foo(hasher: &mut impl std::hash::Hasher) {
/// hasher.write(&[1, 2]);
/// hasher.write(&[3, 4, 5, 6]);
/// # }
/// ```
/// 和
/// ```
/// # fn foo(hasher: &mut impl std::hash::Hasher) {
/// hasher.write(&[1, 2, 3, 4]);
/// hasher.write(&[5, 6]);
/// # }
/// ```
/// 最后可能算出不同的哈希值。
///
/// 因此，要想得到相同的哈希值，[`Hash`] 的实现必须保证：
/// 对于相等的项，做出的调用序列完全相同，也就是
/// 用相同的方法、传相同的参数，并且顺序也相同。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::hash::{DefaultHasher, Hasher};
///
/// let mut hasher = DefaultHasher::new();
///
/// hasher.write_u32(1989);
/// hasher.write_u8(11);
/// hasher.write_u8(9);
/// hasher.write(b"Huh?");
///
/// println!("Hash is {:x}!", hasher.finish());
/// ```
///
/// [`finish`]: Hasher::finish
/// [`write`]: Hasher::write
/// [`write_u8`]: Hasher::write_u8
/// [`write_u32`]: Hasher::write_u32
#[stable(feature = "rust1", since = "1.0.0")]
pub trait Hasher {
    /// 返回到目前为止写入的值所对应的哈希值。
    ///
    /// 尽管名字如此，这个方法并不会重置哈希器（负责计算哈希值的对象）内部的
    /// 状态。之后再 [`write`]，会从当前的值接着算。
    /// 如果你需要从头开始算一个新的哈希值，就得创建
    /// 一个新的哈希器。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::hash::{DefaultHasher, Hasher};
    ///
    /// let mut hasher = DefaultHasher::new();
    /// hasher.write(b"Cool!");
    ///
    /// println!("Hash is {:x}!", hasher.finish());
    /// ```
    ///
    /// [`write`]: Hasher::write
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    fn finish(&self) -> u64;

    /// 把一些数据写入这个 `Hasher`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::hash::{DefaultHasher, Hasher};
    ///
    /// let mut hasher = DefaultHasher::new();
    /// let data = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];
    ///
    /// hasher.write(&data);
    ///
    /// println!("Hash is {:x}!", hasher.finish());
    /// ```
    ///
    /// # <a id="note-to-implementers"></a>给实现者的说明
    ///
    /// 一般来说，实现这个方法时不应该自己加长度前缀（在数据前面先写上数据的长度）。
    /// 这件事应该由 [`Hash`] 的实现来做：在写入需要长度前缀的序列之前，
    /// 先调用 [`Hasher::write_length_prefix`]。
    #[stable(feature = "rust1", since = "1.0.0")]
    fn write(&mut self, bytes: &[u8]);

    /// 把一个 `u8` 写入这个哈希器（负责计算哈希值的对象）。
    #[inline]
    #[stable(feature = "hasher_write", since = "1.3.0")]
    fn write_u8(&mut self, i: u8) {
        self.write(&[i])
    }
    /// 把一个 `u16` 写入这个哈希器（负责计算哈希值的对象）。
    #[inline]
    #[stable(feature = "hasher_write", since = "1.3.0")]
    fn write_u16(&mut self, i: u16) {
        self.write(&i.to_ne_bytes())
    }
    /// 把一个 `u32` 写入这个哈希器（负责计算哈希值的对象）。
    #[inline]
    #[stable(feature = "hasher_write", since = "1.3.0")]
    fn write_u32(&mut self, i: u32) {
        self.write(&i.to_ne_bytes())
    }
    /// 把一个 `u64` 写入这个哈希器（负责计算哈希值的对象）。
    #[inline]
    #[stable(feature = "hasher_write", since = "1.3.0")]
    fn write_u64(&mut self, i: u64) {
        self.write(&i.to_ne_bytes())
    }
    /// 把一个 `u128` 写入这个哈希器（负责计算哈希值的对象）。
    #[inline]
    #[stable(feature = "i128", since = "1.26.0")]
    fn write_u128(&mut self, i: u128) {
        self.write(&i.to_ne_bytes())
    }
    /// 把一个 `usize` 写入这个哈希器（负责计算哈希值的对象）。
    #[inline]
    #[stable(feature = "hasher_write", since = "1.3.0")]
    fn write_usize(&mut self, i: usize) {
        self.write(&i.to_ne_bytes())
    }

    /// 把一个 `i8` 写入这个哈希器（负责计算哈希值的对象）。
    #[inline]
    #[stable(feature = "hasher_write", since = "1.3.0")]
    fn write_i8(&mut self, i: i8) {
        self.write_u8(i as u8)
    }
    /// 把一个 `i16` 写入这个哈希器（负责计算哈希值的对象）。
    #[inline]
    #[stable(feature = "hasher_write", since = "1.3.0")]
    fn write_i16(&mut self, i: i16) {
        self.write_u16(i as u16)
    }
    /// 把一个 `i32` 写入这个哈希器（负责计算哈希值的对象）。
    #[inline]
    #[stable(feature = "hasher_write", since = "1.3.0")]
    fn write_i32(&mut self, i: i32) {
        self.write_u32(i as u32)
    }
    /// 把一个 `i64` 写入这个哈希器（负责计算哈希值的对象）。
    #[inline]
    #[stable(feature = "hasher_write", since = "1.3.0")]
    fn write_i64(&mut self, i: i64) {
        self.write_u64(i as u64)
    }
    /// 把一个 `i128` 写入这个哈希器（负责计算哈希值的对象）。
    #[inline]
    #[stable(feature = "i128", since = "1.26.0")]
    fn write_i128(&mut self, i: i128) {
        self.write_u128(i as u128)
    }
    /// 把一个 `isize` 写入这个哈希器（负责计算哈希值的对象）。
    #[inline]
    #[stable(feature = "hasher_write", since = "1.3.0")]
    fn write_isize(&mut self, i: isize) {
        self.write_usize(i as usize)
    }

    /// 把一个长度前缀（先写上后面数据的长度）写入这个哈希器，作为做到无前缀（一个值写出的内容不会正好是另一个值写出的开头）的一部分。
    ///
    /// 如果你在为自定义的集合实现 [`Hash`]，请先调用这个方法，再把集合的内容
    /// 写入这个 `Hasher`。这样一来，
    /// `(collection![1, 2, 3], collection![4, 5])` 和
    /// `(collection![1, 2], collection![3, 4, 5])` 提供给
    /// `Hasher` 的值序列就会不同。
    ///
    /// `impl<T> Hash for [T]` 里已经调用了这个方法，所以如果你是通过切片
    /// （或数组、向量）自己的 `Hash::hash` 方法来计算哈希，
    /// 就**不应该**自己再调用它。
    ///
    /// 这个方法只用来做域分隔（给不同用途的数据加上不同的标记，让它们不会混淆）。如果你想对
    /// 一个属于 *数据* 一部分的 `usize` 计算哈希，那么
    /// 一定要把它交给 [`Hasher::write_usize`]，而不是这个方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(hasher_prefixfree_extras)]
    /// # // Stubs to make the `impl` below pass the compiler
    /// # #![allow(non_local_definitions)]
    /// # struct MyCollection<T>(Option<T>);
    /// # impl<T> MyCollection<T> {
    /// #     fn len(&self) -> usize { todo!() }
    /// # }
    /// # impl<'a, T> IntoIterator for &'a MyCollection<T> {
    /// #     type Item = T;
    /// #     type IntoIter = std::iter::Empty<T>;
    /// #     fn into_iter(self) -> Self::IntoIter { todo!() }
    /// # }
    ///
    /// use std::hash::{Hash, Hasher};
    /// impl<T: Hash> Hash for MyCollection<T> {
    ///     fn hash<H: Hasher>(&self, state: &mut H) {
    ///         state.write_length_prefix(self.len());
    ///         for elt in self {
    ///             elt.hash(state);
    ///         }
    ///     }
    /// }
    /// ```
    ///
    /// # <a id="note-to-implementers"></a>给实现者的说明
    ///
    /// 如果你已经决定，让你的 `Hasher` 甘愿承受
    /// 哈希拒绝服务攻击（Hash-DoS：攻击者故意构造大量哈希值相同的输入，让程序变得极慢），那么为了提高性能，
    /// 你可以考虑不把传入的 `len` 全部拿去算哈希，甚至完全不算。
    #[inline]
    #[unstable(feature = "hasher_prefixfree_extras", issue = "96762")]
    fn write_length_prefix(&mut self, len: usize) {
        self.write_usize(len);
    }

    /// 把一个 `str` 写入这个哈希器（负责计算哈希值的对象）。
    ///
    /// 如果你在实现 [`Hash`]，一般不需要调用这个方法，
    /// 因为 `impl Hash for str` 已经会调用它，所以你应该优先用那个。
    ///
    /// 这个方法已经自带了域分隔符（区分数据用途的标记），用来做到无前缀（一个值写出的内容不会正好是另一个值写出的开头），所以你
    /// **不应该**在调用它之前再调用 `Self::write_length_prefix`。
    ///
    /// # <a id="note-to-implementers"></a>给实现者的说明
    ///
    /// 要实现这个方法，至少有两种合理的默认做法。
    /// 至于哪一种会成为默认做法，目前还没有定，所以现在
    /// 你最好专门写一个实现来覆盖它。
    ///
    /// ## <a id="the-general-answer"></a>通用的做法
    ///
    /// 用长度前缀来实现这个方法，永远都是正确的：
    ///
    /// ```
    /// # #![feature(hasher_prefixfree_extras)]
    /// # struct Foo;
    /// # impl std::hash::Hasher for Foo {
    /// # fn finish(&self) -> u64 { unimplemented!() }
    /// # fn write(&mut self, _bytes: &[u8]) { unimplemented!() }
    /// fn write_str(&mut self, s: &str) {
    ///     self.write_length_prefix(s.len());
    ///     self.write(s.as_bytes());
    /// }
    /// # }
    /// ```
    ///
    /// 而且，如果你的 `Hasher` 是按 `usize` 大小的块来工作的，这样做很可能
    /// 非常高效，因为任何更复杂的做法都很可能
    /// 最后比只拿着长度多跑一轮（round，哈希算法里处理一块数据的那一步）还要慢。
    ///
    /// ## <a id="if-your-hasher-works-byte-wise"></a>如果你的 `Hasher` 是按字节工作的
    ///
    /// `str` 采用 UTF-8 编码有一个好处：`b'\xFF'` 这个字节
    /// 永远不会出现。这意味着你可以把它追加到要哈希的字节流
    /// 的末尾，同时保持无前缀：
    ///
    /// ```
    /// # #![feature(hasher_prefixfree_extras)]
    /// # struct Foo;
    /// # impl std::hash::Hasher for Foo {
    /// # fn finish(&self) -> u64 { unimplemented!() }
    /// # fn write(&mut self, _bytes: &[u8]) { unimplemented!() }
    /// fn write_str(&mut self, s: &str) {
    ///     self.write(s.as_bytes());
    ///     self.write_u8(0xff);
    /// }
    /// # }
    /// ```
    ///
    /// 但这要求你的实现不要额外填充（padding，补一些多余的字节），
    /// 因此一般要求你维护一个缓冲区，等缓冲区满了
    /// （或者调用了 `finish`）才跑一轮。
    ///
    /// 这是因为，如果 `write` 把数据填充到固定大小的块，
    /// 那么它的填充方式很可能让 `"a"` 和 `"a\x00"`
    /// 最后要哈希的序列变得一模一样，从而造成冲突。
    #[inline]
    #[unstable(feature = "hasher_prefixfree_extras", issue = "96762")]
    fn write_str(&mut self, s: &str) {
        self.write(s.as_bytes());
        self.write_u8(0xff);
    }
}

#[stable(feature = "indirect_hasher_impl", since = "1.22.0")]
impl<H: Hasher + ?Sized> Hasher for &mut H {
    fn finish(&self) -> u64 {
        (**self).finish()
    }
    fn write(&mut self, bytes: &[u8]) {
        (**self).write(bytes)
    }
    fn write_u8(&mut self, i: u8) {
        (**self).write_u8(i)
    }
    fn write_u16(&mut self, i: u16) {
        (**self).write_u16(i)
    }
    fn write_u32(&mut self, i: u32) {
        (**self).write_u32(i)
    }
    fn write_u64(&mut self, i: u64) {
        (**self).write_u64(i)
    }
    fn write_u128(&mut self, i: u128) {
        (**self).write_u128(i)
    }
    fn write_usize(&mut self, i: usize) {
        (**self).write_usize(i)
    }
    fn write_i8(&mut self, i: i8) {
        (**self).write_i8(i)
    }
    fn write_i16(&mut self, i: i16) {
        (**self).write_i16(i)
    }
    fn write_i32(&mut self, i: i32) {
        (**self).write_i32(i)
    }
    fn write_i64(&mut self, i: i64) {
        (**self).write_i64(i)
    }
    fn write_i128(&mut self, i: i128) {
        (**self).write_i128(i)
    }
    fn write_isize(&mut self, i: isize) {
        (**self).write_isize(i)
    }
    fn write_length_prefix(&mut self, len: usize) {
        (**self).write_length_prefix(len)
    }
    fn write_str(&mut self, s: &str) {
        (**self).write_str(s)
    }
}

/// 一个用来创建 [`Hasher`] 实例的 trait（规定类型需要提供哪些能力的约定）。
///
/// `BuildHasher` 通常用来（例如由 [`HashMap`] 使用）为每个键
/// 创建 [`Hasher`]，这样各个键的哈希就是彼此独立的，
/// 因为 [`Hasher`] 是带有状态的。
///
/// 对于每一个 `BuildHasher` 实例，由它创建的 [`Hasher`]
/// （通过 [`build_hasher`]）应当是完全相同的。也就是说，如果把同样的字节流
/// 送入每个哈希器（负责计算哈希值的对象），得到的输出也会相同。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::hash::{BuildHasher, Hasher, RandomState};
///
/// let s = RandomState::new();
/// let mut hasher_1 = s.build_hasher();
/// let mut hasher_2 = s.build_hasher();
///
/// hasher_1.write_u32(8128);
/// hasher_2.write_u32(8128);
///
/// assert_eq!(hasher_1.finish(), hasher_2.finish());
/// ```
///
/// [`build_hasher`]: BuildHasher::build_hasher
/// [`HashMap`]: ../../std/collections/struct.HashMap.html
#[cfg_attr(not(test), rustc_diagnostic_item = "BuildHasher")]
#[stable(since = "1.7.0", feature = "build_hasher")]
pub trait BuildHasher {
    /// 将要创建的哈希器的类型。
    #[stable(since = "1.7.0", feature = "build_hasher")]
    type Hasher: Hasher;

    /// 创建一个新的哈希器。
    ///
    /// 在同一个实例上每次调用 `build_hasher`，都应该产生完全相同的
    /// [`Hasher`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::hash::{BuildHasher, RandomState};
    ///
    /// let s = RandomState::new();
    /// let new_s = s.build_hasher();
    /// ```
    #[stable(since = "1.7.0", feature = "build_hasher")]
    fn build_hasher(&self) -> Self::Hasher;

    /// 计算单个值的哈希。
    ///
    /// 这个方法是为了方便那些 *使用* 哈希值的代码，例如
    /// 哈希表（按键快速查找数据的表）的实现，或者用来检查
    /// 自定义的 [`Hash`] 实现是否符合预期的单元测试（检查一小块代码是否正确的测试）。
    ///
    /// 这个方法绝对不能用在任何 *生成* 哈希值的代码里，比如
    /// [`Hash`] 的实现里。要把多个值合并算出一个哈希值，正确做法是：多次调用
    /// [`Hash::hash`]，并且每次都用同一个
    /// [`Hasher`]，而不是反复调用这个方法，再把得到的结果合并起来。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// use std::cmp::{max, min};
    /// use std::hash::{BuildHasher, Hash, Hasher};
    /// struct OrderAmbivalentPair<T: Ord>(T, T);
    /// impl<T: Ord + Hash> Hash for OrderAmbivalentPair<T> {
    ///     fn hash<H: Hasher>(&self, hasher: &mut H) {
    ///         min(&self.0, &self.1).hash(hasher);
    ///         max(&self.0, &self.1).hash(hasher);
    ///     }
    /// }
    ///
    /// // Then later, in a `#[test]` for the type...
    /// let bh = std::hash::RandomState::new();
    /// assert_eq!(
    ///     bh.hash_one(OrderAmbivalentPair(1, 2)),
    ///     bh.hash_one(OrderAmbivalentPair(2, 1))
    /// );
    /// assert_eq!(
    ///     bh.hash_one(OrderAmbivalentPair(10, 2)),
    ///     bh.hash_one(&OrderAmbivalentPair(2, 10))
    /// );
    /// ```
    #[stable(feature = "build_hasher_simple_hash_one", since = "1.71.0")]
    #[expect(clippy::manual_hash_one, reason = "implements hash_one")]
    fn hash_one<T: Hash>(&self, x: T) -> u64
    where
        Self: Sized,
        Self::Hasher: Hasher,
    {
        let mut hasher = self.build_hasher();
        x.hash(&mut hasher);
        hasher.finish()
    }
}

/// 用来创建一个默认的 [`BuildHasher`] 实例，供那些实现了
/// [`Hasher`] 和 [`Default`] 的类型使用。
///
/// `BuildHasherDefault<H>` 可以用在这样的情况：某个类型 `H` 实现了 [`Hasher`] 和
/// [`Default`]，而你又需要一个与之对应的 [`BuildHasher`] 实例，却没有
/// 现成的时候。
///
/// 任何 `BuildHasherDefault` 都是[大小为零][zero-sized]的（本身不占用内存）。可以通过
/// [`default`][method.default] 来创建它。如果把 `BuildHasherDefault` 用在 [`HashMap`] 或
/// [`HashSet`] 上，就不必这么做，因为它们自己实现了合适的
/// [`Default`] 实例。
///
/// # <a id="examples"></a>示例
///
/// 下面用 `BuildHasherDefault` 指定一个自定义的 [`BuildHasher`]，它将用于
/// [`HashMap`]：
///
/// ```
/// use std::collections::HashMap;
/// use std::hash::{BuildHasherDefault, Hasher};
///
/// #[derive(Default)]
/// struct MyHasher;
///
/// impl Hasher for MyHasher {
///     fn write(&mut self, bytes: &[u8]) {
///         // Your hashing algorithm goes here!
///        unimplemented!()
///     }
///
///     fn finish(&self) -> u64 {
///         // Your hashing algorithm goes here!
///         unimplemented!()
///     }
/// }
///
/// type MyBuildHasher = BuildHasherDefault<MyHasher>;
///
/// let hash_map = HashMap::<u32, u32, MyBuildHasher>::default();
/// ```
///
/// [method.default]: BuildHasherDefault::default
/// [`HashMap`]: ../../std/collections/struct.HashMap.html
/// [`HashSet`]: ../../std/collections/struct.HashSet.html
/// [zero-sized]: https://doc.rust-lang.org/nomicon/exotic-sizes.html#zero-sized-types-zsts
#[stable(since = "1.7.0", feature = "build_hasher")]
pub struct BuildHasherDefault<H>(marker::PhantomData<fn() -> H>);

impl<H> BuildHasherDefault<H> {
    /// 为哈希器（负责计算哈希值的对象）`H` 创建一个新的 BuildHasherDefault。
    #[stable(feature = "build_hasher_default_const_new", since = "1.85.0")]
    #[rustc_const_stable(feature = "build_hasher_default_const_new", since = "1.85.0")]
    pub const fn new() -> Self {
        BuildHasherDefault(marker::PhantomData)
    }
}

#[stable(since = "1.9.0", feature = "core_impl_debug")]
impl<H> fmt::Debug for BuildHasherDefault<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BuildHasherDefault").finish()
    }
}

#[stable(since = "1.7.0", feature = "build_hasher")]
impl<H: Default + Hasher> BuildHasher for BuildHasherDefault<H> {
    type Hasher = H;

    fn build_hasher(&self) -> H {
        H::default()
    }
}

#[stable(since = "1.7.0", feature = "build_hasher")]
impl<H> Clone for BuildHasherDefault<H> {
    fn clone(&self) -> BuildHasherDefault<H> {
        BuildHasherDefault(marker::PhantomData)
    }
}

#[stable(since = "1.7.0", feature = "build_hasher")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<H> Default for BuildHasherDefault<H> {
    fn default() -> BuildHasherDefault<H> {
        Self::new()
    }
}

#[stable(since = "1.29.0", feature = "build_hasher_eq")]
impl<H> PartialEq for BuildHasherDefault<H> {
    fn eq(&self, _other: &BuildHasherDefault<H>) -> bool {
        true
    }
}

#[stable(since = "1.29.0", feature = "build_hasher_eq")]
impl<H> Eq for BuildHasherDefault<H> {}

mod impls {
    use super::*;
    use crate::slice;

    macro_rules! impl_write {
        ($(($ty:ident, $meth:ident),)*) => {$(
            #[stable(feature = "rust1", since = "1.0.0")]
            impl Hash for $ty {
                #[inline]
                fn hash<H: Hasher>(&self, state: &mut H) {
                    state.$meth(*self)
                }

                #[inline]
                fn hash_slice<H: Hasher>(data: &[$ty], state: &mut H) {
                    let newlen = size_of_val(data);
                    let ptr = data.as_ptr() as *const u8;
                    // SAFETY: `ptr` is valid and aligned, as this macro is only used
                    // for numeric primitives which have no padding. The new slice only
                    // spans across `data` and is never mutated, and its total size is the
                    // same as the original `data` so it can't be over `isize::MAX`.
                    state.write(unsafe { slice::from_raw_parts(ptr, newlen) })
                }
            }
        )*}
    }

    impl_write! {
        (u8, write_u8),
        (u16, write_u16),
        (u32, write_u32),
        (u64, write_u64),
        (usize, write_usize),
        (i8, write_i8),
        (i16, write_i16),
        (i32, write_i32),
        (i64, write_i64),
        (isize, write_isize),
        (u128, write_u128),
        (i128, write_i128),
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    impl Hash for bool {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_u8(*self as u8)
        }
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    impl Hash for char {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_u32(*self as u32)
        }
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    impl Hash for str {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_str(self);
        }
    }

    #[stable(feature = "never_hash", since = "1.29.0")]
    impl Hash for ! {
        #[inline]
        fn hash<H: Hasher>(&self, _: &mut H) {
            *self
        }
    }

    macro_rules! impl_hash_tuple {
        () => (
            #[stable(feature = "rust1", since = "1.0.0")]
            impl Hash for () {
                #[inline]
                fn hash<H: Hasher>(&self, _state: &mut H) {}
            }
        );

        ( $($name:ident)+) => (
            maybe_tuple_doc! {
                $($name)+ @
                #[stable(feature = "rust1", since = "1.0.0")]
                impl<$($name: Hash),+> Hash for ($($name,)+) {
                    #[allow(non_snake_case)]
                    #[inline]
                    fn hash<S: Hasher>(&self, state: &mut S) {
                        let ($(ref $name,)+) = *self;
                        $($name.hash(state);)+
                    }
                }
            }
        );
    }

    macro_rules! maybe_tuple_doc {
        ($a:ident @ #[$meta:meta] $item:item) => {
            #[doc(fake_variadic)]
            #[doc = "这个 trait（接口）是为最多十二个元素的元组实现的。"]
            #[$meta]
            $item
        };
        ($a:ident $($rest_a:ident)+ @ #[$meta:meta] $item:item) => {
            #[doc(hidden)]
            #[$meta]
            $item
        };
    }

    impl_hash_tuple! {}
    impl_hash_tuple! { T }
    impl_hash_tuple! { T B }
    impl_hash_tuple! { T B C }
    impl_hash_tuple! { T B C D }
    impl_hash_tuple! { T B C D E }
    impl_hash_tuple! { T B C D E F }
    impl_hash_tuple! { T B C D E F G }
    impl_hash_tuple! { T B C D E F G H }
    impl_hash_tuple! { T B C D E F G H I }
    impl_hash_tuple! { T B C D E F G H I J }
    impl_hash_tuple! { T B C D E F G H I J K }
    impl_hash_tuple! { T B C D E F G H I J K L }

    #[stable(feature = "rust1", since = "1.0.0")]
    impl<T: Hash> Hash for [T] {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            state.write_length_prefix(self.len());
            Hash::hash_slice(self, state)
        }
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    impl<T: ?Sized + marker::PointeeSized + Hash> Hash for &T {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            (**self).hash(state);
        }
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    impl<T: ?Sized + marker::PointeeSized + Hash> Hash for &mut T {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            (**self).hash(state);
        }
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    impl<T: ?Sized + marker::PointeeSized> Hash for *const T {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            let (address, metadata) = self.to_raw_parts();
            state.write_usize(address.addr());
            metadata.hash(state);
        }
    }

    #[stable(feature = "rust1", since = "1.0.0")]
    impl<T: ?Sized + marker::PointeeSized> Hash for *mut T {
        #[inline]
        fn hash<H: Hasher>(&self, state: &mut H) {
            let (address, metadata) = self.to_raw_parts();
            state.write_usize(address.addr());
            metadata.hash(state);
        }
    }
}
