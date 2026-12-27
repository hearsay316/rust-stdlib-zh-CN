//! 用来处理借用数据（可以使用，但不归你所有的数据）的工具。

#![stable(feature = "rust1", since = "1.0.0")]

/// 一个用于借用数据的 trait（规定类型需要提供哪些能力的约定）。
///
/// 在 Rust 中，针对不同的使用场景提供同一个类型的不同表示形式，
/// 这是很常见的做法。例如，一个值的
/// 存放位置和管理方式，可以借助
/// 诸如 [`Box<T>`] 或 [`Rc<T>`] 这样的指针类型，按具体用途来专门选择。除了这些
/// 能用于任何类型的通用包装类型之外，有些类型还提供可选的附加部分，用来提供
/// 可能开销不小的功能。这类类型的一个例子是
/// [`String`]，它在基本的
/// [`str`] 的基础上增加了延长字符串的能力。这需要保存额外的信息，而对于
/// 简单的不可变字符串来说，这些信息并不需要。
///
/// 这些类型让你通过指向底层数据所属类型的引用，来访问
/// 底层数据。这时就说它们被“借用为”那种类型。
/// 例如，[`Box<T>`] 可以借用为 `T`，而 [`String`]
/// 可以借用为 `str`。
///
/// 类型通过实现 trait 来表明自己可以借用为某个类型 `T`。具体做法是实现
/// `Borrow<T>`，并提供一个指向 `T` 的引用；这个引用是在 trait 的
/// [`borrow`] 方法里给出的。一个类型可以随意地借用为好几种不同的类型。
/// 如果它想以可变的方式借用为这个类型，也就是允许修改底层的数据，
/// 那就可以另外再实现 [`BorrowMut<T>`]。
///
/// 此外，在为其他 trait 提供实现时，需要
/// 考虑：既然这个类型是底层类型的一种表示形式，这些实现的行为
/// 是否就应该和底层类型的相应实现完全相同。
/// 泛型代码通常会使用 `Borrow<T>`，用在它依赖
/// 这些额外 trait 实现具有一致行为的情况下。
/// 这些 trait 很可能会以额外 trait 约束的形式出现。
///
/// 特别是，`Eq`、`Ord` 和 `Hash` 对于借用的值和拥有的值必须是等价的：
/// `x.borrow() == y.borrow()` 应该给出
/// 和 `x == y` 相同的结果。
///
/// 如果泛型代码只需要对所有能
/// 提供指向相关类型 `T` 的引用的类型都行得通，那么通常更好的选择是使用
/// [`AsRef<T>`]，因为有更多的类型能安全地实现它。
///
/// [`Box<T>`]: ../../std/boxed/struct.Box.html
/// [`Mutex<T>`]: ../../std/sync/struct.Mutex.html
/// [`Rc<T>`]: ../../std/rc/struct.Rc.html
/// [`String`]: ../../std/string/struct.String.html
/// [`borrow`]: Borrow::borrow
///
/// # <a id="examples"></a>示例
///
/// [`HashMap<K, V>`] 是一种存放数据的集合，键和值都归它所有。如果
/// 键的实际数据被包在某种起管理作用的类型里，那么
/// 仍然应该可以只拿着一个引用去查找值，这个引用指向的是
/// 键的数据。举个例子，如果键是字符串，那么
/// 它多半会以 [`String`] 的形式存放在哈希表（按键快速查找数据的表）里，而查找时
/// 应该可以用 [`&str`][`str`] 来进行。因此，`insert` 需要处理的是
/// `String`，而 `get` 需要能使用 `&str`。
///
/// 稍微简化一下，`HashMap<K, V>` 中相关的部分看起来像
/// 下面这样：
///
/// ```
/// use std::borrow::Borrow;
/// use std::hash::Hash;
///
/// pub struct HashMap<K, V> {
///     # marker: ::std::marker::PhantomData<(K, V)>,
///     // fields omitted
/// }
///
/// impl<K, V> HashMap<K, V> {
///     pub fn insert(&self, key: K, value: V) -> Option<V>
///     where K: Hash + Eq
///     {
///         # unimplemented!()
///         // ...
///     }
///
///     pub fn get<Q>(&self, k: &Q) -> Option<&V>
///     where
///         K: Borrow<Q>,
///         Q: Hash + Eq + ?Sized
///     {
///         # unimplemented!()
///         // ...
///     }
/// }
/// ```
///
/// 整个哈希表对键的类型 `K` 是泛型的（可以让同一份代码适用于多种类型）。由于这些键
/// 要存放在哈希表里，所以这个类型必须拥有键的数据。
/// 插入键值对时，哈希表会拿到一个这样的 `K`，它需要
/// 找到正确的哈希桶（哈希表里的小格子，数据该放在哪一格由它的哈希值决定），并检查这个键是否已经存在，
/// 检查时依据的就是那个 `K`。因此它要求 `K: Hash + Eq`。
///
/// 然而，在哈希表里查找值时，如果必须提供一个
/// `K` 的引用作为要查找的键，就意味着每次都得先
/// 创建这样一个拥有所有权的值。对于字符串键，这意味着只为了查找就得创建一个 `String`
/// 值，哪怕手头有的只是一个
/// `str`。
///
/// 取而代之，`get` 方法对底层键数据的类型是泛型的，
/// 这个类型在上面的方法签名里叫作 `Q`。它表明 `K`
/// 可以借用为 `Q`，做法是要求 `K: Borrow<Q>`。此外，再
/// 要求 `Q: Hash + Eq`，这就表明了一项要求：`K` 和 `Q`
/// 对 `Hash` 和 `Eq` 这两个 trait（特征，用来规定一组方法的接口）的实现必须产生完全相同的
/// 结果。
///
/// `get` 的实现尤其依赖于完全一致的
/// `Hash` 实现：它通过调用
/// `Hash::hash` 处理 `Q` 值来确定键所在的哈希桶，
/// 尽管当初插入这个键时，依据的是用 `K` 值算出的哈希值。
///
/// 因此，如果某个包着 `Q` 值的 `K`
/// 算出的哈希值与 `Q` 不同，哈希表就无法正常工作了。举个例子，假设你有一个
/// 类型，它包着一个字符串，但比较 ASCII 字母时不区分大小写：
///
/// ```
/// pub struct CaseInsensitiveString(String);
///
/// impl PartialEq for CaseInsensitiveString {
///     fn eq(&self, other: &Self) -> bool {
///         self.0.eq_ignore_ascii_case(&other.0)
///     }
/// }
///
/// impl Eq for CaseInsensitiveString { }
/// ```
///
/// 因为两个相等的值必须产生相同的哈希值，所以
/// `Hash` 的实现也必须忽略 ASCII 大小写：
///
/// ```
/// # use std::hash::{Hash, Hasher};
/// # pub struct CaseInsensitiveString(String);
/// impl Hash for CaseInsensitiveString {
///     fn hash<H: Hasher>(&self, state: &mut H) {
///         for c in self.0.as_bytes() {
///             c.to_ascii_lowercase().hash(state)
///         }
///     }
/// }
/// ```
///
/// `CaseInsensitiveString` 能实现 `Borrow<str>` 吗？它当然可以
/// 通过它内部保存的那个拥有所有权的字符串，提供一个指向字符串切片（连续的一段字符串）的引用。
/// 但由于它的 `Hash` 实现不一样，它的行为和
/// `str` 不同，所以实际上不可以实现 `Borrow<str>`。
/// 如果它想让别人能访问底层的 `str`，可以
/// 通过 `AsRef<str>` 来做到，它不附带任何额外的要求。
///
/// [`Hash`]: crate::hash::Hash
/// [`HashMap<K, V>`]: ../../std/collections/struct.HashMap.html
/// [`String`]: ../../std/string/struct.String.html
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "Borrow"]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
pub const trait Borrow<Borrowed: ?Sized> {
    /// 不可变借用（只读访问）一个拥有所有权的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::borrow::Borrow;
    ///
    /// fn check<T: Borrow<str>>(s: T) {
    ///     assert_eq!("Hello", s.borrow());
    /// }
    ///
    /// let s = "Hello".to_string();
    ///
    /// check(s);
    ///
    /// let s = "Hello";
    ///
    /// check(s);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn borrow(&self) -> &Borrowed;
}

/// 一个用来以可变方式借用数据的 trait（特征，也就是规定一组方法的接口）。
///
/// 作为 [`Borrow<T>`] 的配套，这个 trait 让一个类型可以借用成
/// 底层的类型，方式是提供一个可变引用。请看 [`Borrow<T>`]，
/// 了解关于借用成另一种类型的更多信息。
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "BorrowMut"]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
pub const trait BorrowMut<Borrowed: ?Sized>: [const] Borrow<Borrowed> {
    /// 可变借用（可以修改）一个拥有所有权的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::borrow::BorrowMut;
    ///
    /// fn check<T: BorrowMut<[i32]>>(mut v: T) {
    ///     assert_eq!(&mut [1, 2, 3], v.borrow_mut());
    /// }
    ///
    /// let v = vec![1, 2, 3];
    ///
    /// check(v);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    fn borrow_mut(&mut self) -> &mut Borrowed;
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: ?Sized> Borrow<T> for T {
    #[rustc_diagnostic_item = "noop_method_borrow"]
    fn borrow(&self) -> &T {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: ?Sized> BorrowMut<T> for T {
    fn borrow_mut(&mut self) -> &mut T {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: ?Sized> Borrow<T> for &T {
    fn borrow(&self) -> &T {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: ?Sized> Borrow<T> for &mut T {
    fn borrow(&self) -> &T {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: ?Sized> BorrowMut<T> for &mut T {
    fn borrow_mut(&mut self) -> &mut T {
        self
    }
}
