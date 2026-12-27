//! `Clone` trait（规定类型需提供哪些能力的约定），用在不能“隐式复制”的类型上。
//!
//! 在 Rust 中，一些简单的类型可以“隐式复制”（不用你写代码就会自动复制），当你
//! 给它们赋值或把它们作为参数传递时，接收方拿到的是一份副本，
//! 原来的值保持不动。这些类型不需要
//! 分配内存就能复制，也没有终结器（finalizer，值被丢弃时要执行的清理代码；也就是说，它们既不
//! 包含归自己所有的堆盒（owned box，把数据放在堆上、由这个值负责管理的盒子），也没有实现 [`Drop`]），所以编译器认为
//! 复制它们既省事又安全。对于其他类型，必须显式（明确地写出来）制作副本，
//! 按照惯例，做法是实现 [`Clone`] trait 并调用
//! [`clone`] 方法。
//!
//! [`clone`]: Clone::clone
//!
//! 基本用法示例：
//!
//! ```
//! let s = String::new(); // String type implements Clone
//! let copy = s.clone(); // so we can clone it
//! ```
//!
//! 要想轻松地实现 Clone trait，你也可以使用
//! `#[derive(Clone)]`。示例：
//!
//! ```
//! #[derive(Clone)] // we add the Clone trait to Morpheus struct
//! struct Morpheus {
//!    blue_pill: f32,
//!    red_pill: i64,
//! }
//!
//! fn main() {
//!    let f = Morpheus { blue_pill: 0.0, red_pill: 0 };
//!    let copy = f.clone(); // and now we can clone it!
//! }
//! ```

#![stable(feature = "rust1", since = "1.0.0")]

use crate::marker::{Destruct, PointeeSized};

mod uninit;

/// 一个常用的 trait（规定类型需提供哪些能力的约定），用来显式（明确地写出来）创建一个与原值相同的副本。
///
/// 调用 [`clone`] 总会得到一个新值。
/// 不过，对于指向其他数据的类型（例如智能指针，也就是能访问数据、还能处理额外任务的指针，或者普通引用），
/// 新值指向的可能还是同一份底层数据，而不是把它再复制一份。
/// 更多细节请看 [`Clone::clone`]。
///
/// 这个区别在给某些结构体用 `#[derive(Clone)]` 时尤其重要：这些结构体含有
/// 像 `Arc<Mutex<T>>` 这样的智能指针——克隆出来的结构体会和
/// 原来的结构体共享可变状态。
///
/// 它和 [`Copy`] 的区别在于：[`Copy`] 是隐式的，是不费什么开销的按位复制（bit-wise copy，把内存里的每一位原样照抄一遍），而
/// `Clone` 总是显式的，开销可大可小。[`Copy`] 没有任何方法，所以你
/// 无法改变它的行为；但实现 `Clone` 时，你提供的 `clone` 方法
/// 可以运行任意代码。
///
/// 由于 `Clone` 是 [`Copy`] 的父 trait（supertrait，要实现后者就必须先实现它），任何实现了 `Copy` 的类型都必须同时实现
/// `Clone`。
///
/// ## <a id="derivable"></a>可派生
///
/// 如果所有字段都是 `Clone`，这个 trait 就可以配合 `#[derive]` 使用。用 `derive`（派生，让编译器自动生成实现）得到的
/// [`Clone`] 实现会对每个字段调用 [`clone`]。
///
/// [`clone`]: Clone::clone
///
/// 对于泛型（generic，类型里某些部分先留空、使用时再指定）结构体，`#[derive]` 会有条件地实现 `Clone`，办法是加上 `Clone` 约束（bound，对类型提出的要求），加在
/// 泛型参数上。
///
/// ```
/// // `derive` implements Clone for Reading<T> when T is Clone.
/// #[derive(Clone)]
/// struct Reading<T> {
///     frequency: T,
/// }
/// ```
///
/// ## <a id="how-can-i-implement-clone"></a>如何实现 `Clone`？
///
/// 属于 [`Copy`] 的类型，它们的 `Clone` 实现应该是很简单的（trivial，不做多余的事）。更正式地说：
/// 如果 `T: Copy`、`x: T`、`y: &T`，那么 `let x = y.clone();` 等价于 `let x = *y;`。
/// 手动实现时应当小心保持这条规则始终成立；不过，不安全代码（unsafe code）
/// 不能依赖它来保证内存安全。
///
/// 举个例子：一个存放函数指针（指向函数的地址）的泛型结构体。在这种情况下，它的
/// `Clone` 实现不能用 `derive` 派生得到，但可以这样实现：
///
/// ```
/// struct Generate<T>(fn() -> T);
///
/// impl<T> Copy for Generate<T> {}
///
/// impl<T> Clone for Generate<T> {
///     fn clone(&self) -> Self {
///         *self
///     }
/// }
/// ```
///
/// 如果我们用 `derive` 派生：
///
/// ```
/// #[derive(Copy, Clone)]
/// struct Generate<T>(fn() -> T);
/// ```
///
/// 自动派生出来的实现会带上不必要的 `T: Copy` 和 `T: Clone` 约束：
///
/// ```
/// # struct Generate<T>(fn() -> T);
///
/// // Automatically derived
/// impl<T: Copy> Copy for Generate<T> { }
///
/// // Automatically derived
/// impl<T: Clone> Clone for Generate<T> {
///     fn clone(&self) -> Generate<T> {
///         Generate(Clone::clone(&self.0))
///     }
/// }
/// ```
///
/// 这些约束是没有必要的，因为显然函数本身应该
/// 可以被复制和克隆，即使它的返回类型不可以：
///
/// ```compile_fail,E0599
/// #[derive(Copy, Clone)]
/// struct Generate<T>(fn() -> T);
///
/// struct NotCloneable;
///
/// fn generate_not_cloneable() -> NotCloneable {
///     NotCloneable
/// }
///
/// Generate(generate_not_cloneable).clone(); // error: trait bounds were not satisfied
/// // Note: With the manual implementations the above line will compile.
/// ```
///
/// ## <a id="clone-and-partialeqeq"></a>`Clone` 与 `PartialEq`/`Eq`
/// `Clone` 是为了复制对象而设计的。因此，同时实现
/// `Clone` 和 [`PartialEq`] 时，应当满足下面这条性质：
/// ```text
/// x == x -> x.clone() == x
/// ```
/// 换句话说，如果一个对象和它自己比较的结果是相等，
/// 那么它的克隆和原对象比较的结果也必须是相等。
///
/// 对于还实现了 [`Eq`] 的类型——这类类型的 `x == x` 总是成立——
/// 这就意味着 `x.clone() == x` 必须总是为真。
/// 标准库中的一些集合（collections，用来装多个值的数据结构），比如
/// [`HashMap`]、[`HashSet`]、[`BTreeMap`]、[`BTreeSet`] 和 [`BinaryHeap`]，
/// 它们要正常工作，靠的就是它们的键遵守这条性质。
/// 此外，这些集合还要求克隆一个键之后，
/// 它的 [`Hash`] 和 [`Ord`] 方法得出的结果保持不变。好在，只要 `x.clone() == x` 成立，
/// 这一点就会自动满足——前提是 `Hash` 和 `Ord` 都按照各自的要求正确实现了。
///
/// 用 `#[derive(Clone, PartialEq)]` 同时派生 `Clone` 和 [`PartialEq`] 时，
/// 或者在派生这两者的同时还用 `#[derive(Clone, PartialEq, Eq)]` 派生 [`Eq`] 时，
/// 这条性质会自动得到满足——前提是
/// 组成它们的那些底层类型本身满足这条性质。
///
/// 违反这条性质属于逻辑错误。逻辑错误会带来什么行为并没有
/// 明确规定，但 trait 的使用者必须保证这样的逻辑错误*不会*导致
/// 未定义行为（undefined behavior，Rust 不规定会发生什么）。这意味着 `unsafe` 代码**绝不能**依赖这条性质
/// 得到满足。
///
/// ## <a id="additional-implementors"></a>额外的实现者
///
/// 除了[下面列出的实现者][impls]以外，
/// 下列类型也实现了 `Clone`：
///
/// * 函数项类型（function item type，也就是为每个函数分别定义的、各不相同的类型）
/// * 函数指针类型（例如 `fn() -> i32`）
/// * 闭包类型，前提是它们没有从周围环境里捕获（capture，把外面的变量记住留给自己用）任何值，
///   或者所有这样捕获到的值本身都实现了 `Clone`。
///   注意，通过共享引用（只能读取数据的引用）捕获的变量总是实现 `Clone`，
///   即使被引用的那个值本身没有实现也一样，
///   而通过可变引用（允许修改数据的引用）捕获的变量则绝不会实现 `Clone`。
///
/// [`HashMap`]: ../../std/collections/struct.HashMap.html
/// [`HashSet`]: ../../std/collections/struct.HashSet.html
/// [`BTreeMap`]: ../../std/collections/struct.BTreeMap.html
/// [`BTreeSet`]: ../../std/collections/struct.BTreeSet.html
/// [`BinaryHeap`]: ../../std/collections/struct.BinaryHeap.html
/// [impls]: #implementors
#[stable(feature = "rust1", since = "1.0.0")]
#[lang = "clone"]
#[rustc_diagnostic_item = "Clone"]
#[rustc_const_unstable(feature = "const_clone", issue = "142757")]
pub const trait Clone: Sized {
    /// 返回这个值的一份副本。
    ///
    /// 注意，“副本”的含义因类型而异：
    /// - 对大多数类型来说，这会创建一份深拷贝（deep copy，连同内部数据一起复制）且相互独立的副本
    /// - 对于像 `&T` 这样的引用类型，这会创建另一个指向同一个值的引用
    /// - 对于像 [`Arc`] 或 [`Rc`] 这样的智能指针，这会让引用计数（记录有多少个指针指向同一个值）加一，
    ///   新得到的指针仍然指向同一份底层数据
    ///
    /// [`Arc`]: ../../std/sync/struct.Arc.html
    /// [`Rc`]: ../../std/rc/struct.Rc.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # #![allow(noop_method_call)]
    /// let hello = "Hello"; // &str implements Clone
    ///
    /// assert_eq!("Hello", hello.clone());
    /// ```
    ///
    /// 使用引用计数类型的示例：
    ///
    /// ```
    /// use std::sync::{Arc, Mutex};
    ///
    /// let data = Arc::new(Mutex::new(vec![1, 2, 3]));
    /// let data_clone = data.clone(); // Creates another Arc pointing to the same Mutex
    ///
    /// {
    ///     let mut lock = data.lock().unwrap();
    ///     lock.push(4);
    /// }
    ///
    /// // Changes are visible through the clone because they share the same underlying data
    /// assert_eq!(*data_clone.lock().unwrap(), vec![1, 2, 3, 4]);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "cloning is often expensive and is not expected to have side effects"]
    // Clone::clone is special because the compiler generates MIR to implement it for some types.
    // See InstanceKind::CloneShim.
    #[lang = "clone_fn"]
    fn clone(&self) -> Self;

    /// 执行从 `source` 进行的复制赋值（copy-assignment，把来源值复制过来赋给自己）。
    ///
    /// 在功能上，`a.clone_from(&b)` 与 `a = b.clone()` 等效，
    /// 但它可以被重写，以便复用 `a` 已有的资源，避免不必要的
    /// 内存分配。
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[lang = "clone_from_fn"]
    fn clone_from(&mut self, source: &Self)
    where
        Self: [const] Destruct,
    {
        *self = source.clone()
    }
}

/// 表明这个类型的 `Clone` 实现和直接复制这个值是一回事。
///
/// 标准库把它用在一些优化上：标准库会针对这个 trait 做特化（specialization，针对特定类型选用专门的实现），
/// 为某些函数选出更快的实现，例如
/// [`clone_from_slice`](slice::clone_from_slice)。这个 trait 会被自动实现，
/// 只要使用了 `#[derive(Clone, Copy)]`。
///
/// 注意，这个 trait 并不意味着这个类型就是 `Copy`，因为例如
/// `core::ops::Range<i32>` 就可以健全地（不破坏内存安全）实现这个 trait。
///
/// # <a id="safety"></a>安全要求
/// `Clone::clone` 必须和复制这个值等效，否则调用
/// 像 `slice::clone_from_slice` 这样的函数就可能出现未定义行为（undefined behaviour，Rust 不规定会发生什么）。
#[unstable(
    feature = "trivial_clone",
    reason = "this isn't part of any API guarantee",
    issue = "none"
)]
#[rustc_const_unstable(feature = "const_clone", issue = "142757")]
#[lang = "trivial_clone"]
// SAFETY:
// It is sound to specialize on this because the `clone` implementation cannot be
// lifetime-dependent. Therefore, if `TrivialClone` is implemented for any lifetime,
// its invariant holds whenever `Clone` is implemented, even if the actual
// `TrivialClone` bound would not be satisfied because of lifetime bounds.
#[unsafe(rustc_allow_lifetime_dependent_specialization)]
// If `#[derive(Clone, Clone, Copy)]` is written, there will be multiple
// implementations of `TrivialClone`. To keep it from appearing in error
// messages, make it a `#[marker]` trait.
#[marker]
pub const unsafe trait TrivialClone: [const] Clone {}

/// 派生宏（自动生成实现的宏），用于生成 `Clone` trait 的实现。
#[rustc_builtin_macro]
#[stable(feature = "builtin_macro_prelude", since = "1.38.0")]
#[allow_internal_unstable(core_intrinsics, derive_clone_copy_internals, trivial_clone)]
pub macro Clone($item:item) {
    /* compiler built-in */
}

/// 这个 trait（规定类型需提供哪些能力的约定）适用于这样的类型：对它们执行 [`Clone`] 操作，得到的是指向同一个
/// 逻辑资源或共享状态的另一个别名（alias，指向同一个东西的另一个入口）。
///
/// `Share` 细化了 [`Clone`] 的含义，针对的是这样的类型：克隆它的一个值时，
/// 得到的是指向同一个逻辑资源或
/// 共享状态的另一个句柄、引用或别名，而不是一个独立的自有值。这个区别是
/// 含义层面的，而不是运行方式层面的：`Share` 并不只是表示克隆
/// 很便宜、耗时恒定、不用分配内存，或者很方便。
///
/// `Share` 是理解“再创建一个可用的值”这件事的第三种方式：
///
/// * [`Copy`] 可能隐式地复制出一个值。
/// * [`Clone`] 显式地创建另一个值。
/// * `Share` 显式地创建另一个值，它是同一份底层
///   逻辑资源或共享状态的别名。
///
/// `Share` 不能替代 [`Copy`] 或 [`Clone`]，这两个 trait 中的任何一个也
/// 都不意味着实现了它。例如，整数是 [`Copy`] 但不是 `Share`，因为
/// 复制一个整数会得到一个独立的值。同样，并不是每一个开销很小的
/// [`Clone`] 实现都是 `Share`。
///
/// 共享引用（只能读取数据的引用）、`Rc<T>`、`Arc<T>`、`Sender<T>` 和 `SyncSender<T>` 是
/// 可以用这种方式共享的类型的例子。而像 `Vec<T>`、
/// `String`、`Box<T>`、自有的集合（collections，用来装多个值的数据结构）以及类似的自有值，则不是
/// `Share`，尽管它们实现了 [`Clone`]，因为克隆它们会创建
/// 独立的自有存储空间或独立的值所有权。可变引用（`&mut T`）
/// 既不是 `Clone` 也不是 `Share`，因为同一时间不能有两个同时有效的可变引用。
///
/// 对实现者来说，调用 [`share`](Share::share) 和调用 [`clone`](Clone::clone) 等效，
/// 但它表达的意思是：得到的值是同一个
/// 底层资源的别名。`share` 方法是 final（定死的，不能重写）的，所以实现者应该
/// 通过 [`Clone::clone`] 来定义这个操作，而且只在下述情况下才实现 `Share`：
/// 这种克隆的语义本来就是“克隆即得到别名”的语义。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(share_trait)]
///
/// use std::cell::Cell;
/// use std::clone::Share;
/// use std::rc::Rc;
/// use std::sync::{
///     Arc,
///     atomic::{AtomicUsize, Ordering},
/// };
///
/// let value = 1;
/// let reference = &value;
/// assert!(std::ptr::eq(reference, reference.share()));
///
/// let rc = Rc::new(Cell::new(2));
/// let shared_rc = rc.share();
/// assert!(Rc::ptr_eq(&rc, &shared_rc));
/// shared_rc.set(3);
/// assert_eq!(rc.get(), 3);
///
/// let arc = Arc::new(AtomicUsize::new(4));
/// let shared_arc = arc.share();
/// assert!(Arc::ptr_eq(&arc, &shared_arc));
/// shared_arc.store(5, Ordering::Relaxed);
/// assert_eq!(arc.load(Ordering::Relaxed), 5);
/// ```
///
/// ```
/// #![feature(share_trait)]
///
/// use std::clone::Share;
/// use std::sync::mpsc::{channel, sync_channel};
///
/// let (sender, receiver) = channel();
/// let shared_sender = sender.share();
/// sender.send(1).unwrap();
/// shared_sender.send(2).unwrap();
///
/// let mut received = [receiver.recv().unwrap(), receiver.recv().unwrap()];
/// received.sort();
/// assert_eq!(received, [1, 2]);
///
/// let (sync_sender, sync_receiver) = sync_channel(2);
/// let shared_sync_sender = sync_sender.share();
/// sync_sender.send(3).unwrap();
/// shared_sync_sender.send(4).unwrap();
///
/// let mut received = [sync_receiver.recv().unwrap(), sync_receiver.recv().unwrap()];
/// received.sort();
/// assert_eq!(received, [3, 4]);
/// ```
#[unstable(feature = "share_trait", issue = "156756")]
pub trait Share: Clone {
    /// 创建指向同一个底层资源或共享状态的另一个别名。
    ///
    /// 这和调用 [`Clone::clone`] 是等效的。在调用的地方使用 `share`，
    /// 是为了把“要的是别名”这个意图明确写出来；实现者应该
    /// 通过 [`Clone::clone`] 来定义这个操作，而不是通过重写这个方法。
    #[unstable(feature = "share_trait", issue = "156756")]
    final fn share(&self) -> Self {
        Clone::clone(self)
    }
}

/// 这个 trait（规定类型需提供哪些能力的约定）适用于这样的对象：它们的 [`Clone`] 实现很轻量（例如采用引用计数）
///
/// 一般来说，克隆一个实现了这个 trait 的对象应该做到：
/// - 无论对象管理的数据有多少，都只花 O(1)（常数）时间，
/// - 不需要分配内存，
/// - 需要复制的数据量不超过大约 64 字节（一条缓存行通常就这么大），
/// - 不阻塞（不让线程停下来干等）当前线程，
/// - 不产生任何语义上的副作用（side effect，顺带造成的其他影响，例如占用一个文件描述符），并且
/// - 额外开销不超过几次原子操作。
///
/// `UseCloned` trait 不提供任何方法；它的作用是指明
/// `Clone::clone` 是轻量的，并允许使用 `.use` 语法。
///
/// ## <a id="use-postfix-syntax"></a>.use 后缀语法
///
/// 只要给你想要使用的值加上 `.use` 后缀，就可以对这个值做 `.use` 操作。
///
/// ```ignore (this won't work until we land use)
/// fn foo(f: Foo) {
///     // if `Foo` implements `Copy` f would be copied into x.
///     // if `Foo` implements `UseCloned` f would be cloned into x.
///     // otherwise f would be moved into x.
///     let x = f.use;
///     // ...
/// }
/// ```
///
/// ## <a id="use-closures"></a>use 闭包
///
/// use 闭包（closure，可以捕获周围变量的函数值）可以让被捕获的值自动被 use。
/// 这类似于有一个闭包，你会对其中每个被捕获的值调用 `.use`。
#[unstable(feature = "ergonomic_clones", issue = "132290")]
#[lang = "use_cloned"]
pub trait UseCloned: Clone {
    // Empty.
}

macro_rules! impl_use_cloned {
    ($($t:ty)*) => {
        $(
            #[unstable(feature = "ergonomic_clones", issue = "132290")]
            impl UseCloned for $t {}
        )*
    }
}

impl_use_cloned! {
    usize u8 u16 u32 u64 u128
    isize i8 i16 i32 i64 i128
             f16 f32 f64 f128
    bool char
}

// FIXME(aburka): these structs are used solely by #[derive] to
// assert that every component of a type implements Clone or Copy.
//
// These structs should never appear in user code.
#[doc(hidden)]
#[allow(missing_debug_implementations)]
#[unstable(
    feature = "derive_clone_copy_internals",
    reason = "deriving hack, should not be public",
    issue = "none"
)]
pub struct AssertParamIsClone<T: Clone + PointeeSized> {
    _field: crate::marker::PhantomData<T>,
}
#[doc(hidden)]
#[allow(missing_debug_implementations)]
#[unstable(
    feature = "derive_clone_copy_internals",
    reason = "deriving hack, should not be public",
    issue = "none"
)]
pub struct AssertParamIsCopy<T: Copy + PointeeSized> {
    _field: crate::marker::PhantomData<T>,
}

/// 把 [`Clone`] 的做法推广到存放在任意容器（用来存放一批值的类型）里的[动态大小类型][DST]（dynamically sized type，大小要到运行时才知道的类型）。
///
/// 所有实现了 [`Clone`] 的类型，以及由这些类型构成的[切片](slice)，
/// 还有标准库里的其他动态大小类型，都实现了这个 trait。
/// 你也可以实现这个 trait，让自己定制的 DST（动态大小类型）能够被克隆
/// （也就是含有动态大小字段的结构体）；或者把它用作父 trait（supertrait，要实现某个 trait 就必须先实现的那种 trait），让
/// [trait 对象][trait object]可以被克隆。
///
/// 这个 trait 通常是通过支持 DST 的容器类型上的操作来使用的，
/// 所以一般你不需要显式调用 `.clone_to_uninit()`，除非
/// 你正在实现这样的容器，或者在以其他方式显式地管理某块已分配的内存，
/// 或者正在实现 `CloneToUninit` 本身。
///
/// # <a id="safety"></a>安全要求
///
/// 各个实现必须保证：当 `.clone_to_uninit(dest)` 正常返回、而不是
/// 引发 panic（程序因出错而中止正常流程）时，`*dest` 总是被留在一个已初始化的状态，里面是一个类型为 `Self` 的有效值。
///
/// # <a id="examples"></a>示例
///
// FIXME(#126799): when `Box::clone` allows use of `CloneToUninit`, rewrite these examples with it
// since `Rc` is a distraction.
///
/// 如果你在定义一个 trait，可以把 `CloneToUninit` 加为父 trait（supertrait，要实现某个 trait 就必须先实现的那种 trait），这样
/// 你的 trait 的 `dyn` 值就可以被克隆了：
///
/// ```
/// #![feature(clone_to_uninit)]
/// use std::rc::Rc;
///
/// trait Foo: std::fmt::Debug + std::clone::CloneToUninit {
///     fn modify(&mut self);
///     fn value(&self) -> i32;
/// }
///
/// impl Foo for i32 {
///     fn modify(&mut self) {
///         *self *= 10;
///     }
///     fn value(&self) -> i32 {
///         *self
///     }
/// }
///
/// let first: Rc<dyn Foo> = Rc::new(1234);
///
/// let mut second = first.clone();
/// Rc::make_mut(&mut second).modify(); // make_mut() will call clone_to_uninit()
///
/// assert_eq!(first.value(), 1234);
/// assert_eq!(second.value(), 12340);
/// ```
///
/// 下面是一个为自定义 DST（动态大小类型）实现 `CloneToUninit` 的例子。
/// （它本质上是一种简化版，模拟了 `derive(CloneToUninit)` 会做的事，
/// 如果真有这样的派生宏的话。）
///
/// ```
/// #![feature(clone_to_uninit)]
/// use std::clone::CloneToUninit;
/// use std::mem::offset_of;
/// use std::rc::Rc;
///
/// #[derive(PartialEq)]
/// struct MyDst<T: ?Sized> {
///     label: String,
///     contents: T,
/// }
///
/// unsafe impl<T: ?Sized + CloneToUninit> CloneToUninit for MyDst<T> {
///     unsafe fn clone_to_uninit(&self, dest: *mut u8) {
///         // The offset of `self.contents` is dynamic because it depends on the alignment of T
///         // which can be dynamic (if `T = dyn SomeTrait`). Therefore, we have to obtain it
///         // dynamically by examining `self`, rather than using `offset_of!`.
///         //
///         // SAFETY: `self` by definition points somewhere before `&self.contents` in the same
///         // allocation.
///         let offset_of_contents = unsafe {
///             (&raw const self.contents).byte_offset_from_unsigned(self)
///         };
///
///         // Clone the *sized* fields of `self` (just one, in this example).
///         // (By cloning this first and storing it temporarily in a local variable, we avoid
///         // leaking it in case of any panic, using the ordinary automatic cleanup of local
///         // variables. Such a leak would be sound, but undesirable.)
///         let label = self.label.clone();
///
///         // SAFETY: The caller must provide a `dest` such that these field offsets are valid
///         // to write to.
///         unsafe {
///             // Clone the unsized field directly from `self` to `dest`.
///             self.contents.clone_to_uninit(dest.add(offset_of_contents));
///
///             // Now write all the sized fields.
///             //
///             // Note that we only do this once all of the clone() and clone_to_uninit() calls
///             // have completed, and therefore we know that there are no more possible panics;
///             // this ensures no memory leaks in case of panic.
///             dest.add(offset_of!(Self, label)).cast::<String>().write(label);
///         }
///         // All fields of the struct have been initialized; therefore, the struct is initialized,
///         // and we have satisfied our `unsafe impl CloneToUninit` obligations.
///     }
/// }
///
/// fn main() {
///     // Construct MyDst<[u8; 4]>, then coerce to MyDst<[u8]>.
///     let first: Rc<MyDst<[u8]>> = Rc::new(MyDst {
///         label: String::from("hello"),
///         contents: [1, 2, 3, 4],
///     });
///
///     let mut second = first.clone();
///     // make_mut() will call clone_to_uninit().
///     for elem in Rc::make_mut(&mut second).contents.iter_mut() {
///         *elem *= 10;
///     }
///
///     assert_eq!(first.contents, [1, 2, 3, 4]);
///     assert_eq!(second.contents, [10, 20, 30, 40]);
///     assert_eq!(second.label, "hello");
/// }
/// ```
///
/// # <a id="see-also"></a>另请参阅
///
/// * [`Clone::clone_from`] 是一个安全的函数，当 [`Self: Sized`](Sized)
///   且目标位置已经初始化时，可以用它来代替；它也许能复用
///   目标位置已经拥有的内存分配，而 `clone_to_uninit` 做不到，因为它的目标位置被假定是
///   未初始化的。
/// * [`ToOwned`]，它会分配一个新的目标容器。
///
/// [`ToOwned`]: ../../std/borrow/trait.ToOwned.html
/// [DST]: https://doc.rust-lang.org/reference/dynamically-sized-types.html
/// [trait object]: https://doc.rust-lang.org/reference/types/trait-object.html
#[unstable(feature = "clone_to_uninit", issue = "126799")]
pub unsafe trait CloneToUninit {
    /// 执行从 `self` 到 `dest` 的复制赋值（copy-assignment，把一个值复制过来，赋给目标）。
    ///
    /// 这类似于 `std::ptr::write(dest.cast(), self.clone())`，
    /// 区别在于 `Self` 可以是动态大小类型（[`!Sized`](Sized)）。
    ///
    /// 在调用这个函数之前，`dest` 可以指向未初始化（还不能当作有效值来读）的内存。
    /// 调用这个函数之后，`dest` 将指向已初始化的内存；此时
    /// 用这个指针再配上[指针元数据][pointer metadata]（pointer metadata，胖指针里除了地址以外附带的信息）来创建一个 `&Self` 引用，是健全的（不会造成未定义行为），这些元数据取自
    /// `self`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果违反了下面任何一个条件，行为就是未定义的：
    ///
    /// * `dest` 必须对写入[有效][valid]，范围是 `size_of_val(self)` 个字节。
    /// * `dest` 必须按 `align_of_val(self)` 正确对齐。
    ///
    /// [valid]: crate::ptr#safety
    /// [pointer metadata]: crate::ptr::metadata()
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 这个函数可能引发 panic。（例如，为克隆
    /// `self` 所拥有的某个值而分配内存时失败了，就可能引发 panic。）
    /// 如果这次调用引发了 panic，那么 `*dest` 应当被当作未初始化的内存来对待；一定不能
    /// 读取或丢弃（drop，销毁并清理）它，因为即使它之前是有效的，也可能已经被部分
    /// 覆盖了。
    ///
    /// 调用者最好留意去释放 `dest` 所指向的那块已分配的内存，
    /// 如果适用的话，以避免内存泄漏（该归还的内存没归还）；但这并不是一项必须满足的要求。
    ///
    /// 实现者应当避免泄漏值：在栈展开（发生 panic 后逐层退出函数并清理）时，要把所有
    /// 可能已经创建出来的组成部分的值都丢弃掉。（例如，假设正在克隆一个长度为 3 的 `[Foo]`，
    /// 三次 `Foo::clone()` 调用中的第二次引发了栈展开，那么第一个被克隆出来的 `Foo`
    /// 就应该被丢弃。）
    unsafe fn clone_to_uninit(&self, dest: *mut u8);
}

#[unstable(feature = "clone_to_uninit", issue = "126799")]
unsafe impl<T: Clone> CloneToUninit for T {
    #[inline]
    unsafe fn clone_to_uninit(&self, dest: *mut u8) {
        // SAFETY: we're calling a specialization with the same contract
        unsafe { <T as self::uninit::CopySpec>::clone_one(self, dest.cast::<T>()) }
    }
}

#[unstable(feature = "clone_to_uninit", issue = "126799")]
unsafe impl<T: Clone> CloneToUninit for [T] {
    #[inline]
    #[cfg_attr(debug_assertions, track_caller)]
    unsafe fn clone_to_uninit(&self, dest: *mut u8) {
        let dest: *mut [T] = dest.with_metadata_of(self);
        // SAFETY: we're calling a specialization with the same contract
        unsafe { <T as self::uninit::CopySpec>::clone_slice(self, dest) }
    }
}

#[unstable(feature = "clone_to_uninit", issue = "126799")]
unsafe impl CloneToUninit for str {
    #[inline]
    #[cfg_attr(debug_assertions, track_caller)]
    unsafe fn clone_to_uninit(&self, dest: *mut u8) {
        // SAFETY: str is just a [u8] with UTF-8 invariant
        unsafe { self.as_bytes().clone_to_uninit(dest) }
    }
}

#[unstable(feature = "clone_to_uninit", issue = "126799")]
unsafe impl CloneToUninit for crate::ffi::CStr {
    #[cfg_attr(debug_assertions, track_caller)]
    unsafe fn clone_to_uninit(&self, dest: *mut u8) {
        // SAFETY: For now, CStr is just a #[repr(trasnsparent)] [c_char] with some invariants.
        // And we can cast [c_char] to [u8] on all supported platforms (see: to_bytes_with_nul).
        // The pointer metadata properly preserves the length (so NUL is also copied).
        // See: `cstr_metadata_is_length_with_nul` in tests.
        unsafe { self.to_bytes_with_nul().clone_to_uninit(dest) }
    }
}

#[unstable(feature = "byte_str", issue = "134915")]
unsafe impl CloneToUninit for crate::byte_str::ByteStr {
    #[inline]
    #[cfg_attr(debug_assertions, track_caller)]
    unsafe fn clone_to_uninit(&self, dst: *mut u8) {
        // SAFETY: ByteStr is a `#[repr(transparent)]` wrapper around `[u8]`
        unsafe { self.as_bytes().clone_to_uninit(dst) }
    }
}

/// 为基本类型（语言自带的最基础的类型）实现的 `Clone`。
///
/// 那些无法用 Rust 来描述的实现，
/// 是在 `traits::SelectionContext::copy_clone_conditions()` 中
/// 实现的，它位于 `rustc_trait_selection` 里。
mod impls {
    use super::{Share, TrivialClone};
    use crate::marker::PointeeSized;

    macro_rules! impl_clone {
        ($($t:ty)*) => {
            $(
                #[stable(feature = "rust1", since = "1.0.0")]
                #[rustc_const_unstable(feature = "const_clone", issue = "142757")]
                const impl Clone for $t {
                    #[inline(always)]
                    fn clone(&self) -> Self {
                        *self
                    }
                }

                #[doc(hidden)]
                #[unstable(feature = "trivial_clone", issue = "none")]
                #[rustc_const_unstable(feature = "const_clone", issue = "142757")]
                const unsafe impl TrivialClone for $t {}
            )*
        }
    }

    impl_clone! {
        usize u8 u16 u32 u64 u128
        isize i8 i16 i32 i64 i128
        f16 f32 f64 f128
        bool char
    }

    #[stable(feature = "never_type", since = "1.100.0")]
    #[rustc_const_unstable(feature = "const_clone", issue = "142757")]
    const impl Clone for ! {
        #[inline]
        fn clone(&self) -> Self {
            *self
        }
    }

    #[doc(hidden)]
    #[unstable(feature = "trivial_clone", issue = "none")]
    #[rustc_const_unstable(feature = "const_clone", issue = "142757")]
    const unsafe impl TrivialClone for ! {}

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_clone", issue = "142757")]
    const impl<T: PointeeSized> Clone for *const T {
        #[inline(always)]
        fn clone(&self) -> Self {
            *self
        }
    }

    #[doc(hidden)]
    #[unstable(feature = "trivial_clone", issue = "none")]
    #[rustc_const_unstable(feature = "const_clone", issue = "142757")]
    const unsafe impl<T: PointeeSized> TrivialClone for *const T {}

    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_clone", issue = "142757")]
    const impl<T: PointeeSized> Clone for *mut T {
        #[inline(always)]
        fn clone(&self) -> Self {
            *self
        }
    }

    #[doc(hidden)]
    #[unstable(feature = "trivial_clone", issue = "none")]
    #[rustc_const_unstable(feature = "const_clone", issue = "142757")]
    const unsafe impl<T: PointeeSized> TrivialClone for *mut T {}

    /// 共享引用可以克隆，但可变引用*不能*克隆！
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_clone", issue = "142757")]
    const impl<T: PointeeSized> Clone for &T {
        #[inline(always)]
        #[rustc_diagnostic_item = "noop_method_clone"]
        fn clone(&self) -> Self {
            self
        }
    }

    #[doc(hidden)]
    #[unstable(feature = "trivial_clone", issue = "none")]
    #[rustc_const_unstable(feature = "const_clone", issue = "142757")]
    const unsafe impl<T: PointeeSized> TrivialClone for &T {}

    #[unstable(feature = "share_trait", issue = "156756")]
    impl<T: PointeeSized> Share for &T {}

    /// 共享引用可以克隆，但可变引用*不能*克隆！
    #[stable(feature = "rust1", since = "1.0.0")]
    impl<T: PointeeSized> !Clone for &mut T {}
}
