use crate::hash::Hash;
use crate::marker::Destruct;
use crate::ops::{Deref, DerefMut, DerefPure};
use crate::ptr;

/// 一种包装类型，用来阻止编译器自动调用 `T` 的
/// 析构函数（destructor，销毁值时负责清理的函数）。这个包装是零开销的。
///
/// 保证 `ManuallyDrop<T>` 的内存布局（数据在内存里的摆放方式）和位有效性（bit validity，哪些二进制位组合算是有效的值）都与
/// `T` 相同，并且和 `T` 一样适用相同的内存布局优化。因此，
/// 它对编译器就其内容所做的假设*没有任何影响*。
/// 例如，初始化一个 `ManuallyDrop<&mut T>` 时如果用的是
/// [`mem::zeroed`]，就是未定义行为（Rust 不规定会发生什么）。如果需要处理未初始化的
/// 数据，请改用 [`MaybeUninit<T>`]。
///
/// 注意，访问 `ManuallyDrop<T>` 里面的值是安全的（可以在普通的安全代码里直接使用）。这意味着
/// 内容已经被丢弃的 `ManuallyDrop<T>` 不能通过公开的安全 API（应用程序接口，也就是提供给外部使用的函数和类型）暴露出去。
/// 与此相应，`ManuallyDrop::drop` 是一个不安全（unsafe）函数。
///
/// # <a id="manuallydrop-and-drop-order"></a>`ManuallyDrop` 与销毁顺序
///
/// Rust 对值的[销毁顺序][drop order]（各个值被清理的先后次序）有明确规定。要想让字段或
/// 局部变量按你指定的顺序销毁，就调整它们的声明位置，使得
/// 自动确定的销毁顺序恰好是正确的。
///
/// 用 `ManuallyDrop` 来控制销毁顺序是可行的，但这
/// 需要写 unsafe 代码（含有不安全操作的代码），而且一旦涉及
/// 栈展开（发生 panic，也就是程序报错时，逐层退出函数并清理），就很难写对。
///
/// 例如，如果你想确保某个特定字段在其他字段之后再
/// 销毁，就把它写成结构体的最后一个字段：
///
/// ```
/// struct Context;
///
/// struct Widget {
///     children: Vec<Widget>,
///     // `context` will be dropped after `children`.
///     // Rust guarantees that fields are dropped in the order of declaration.
///     context: Context,
/// }
/// ```
///
/// # <a id="safety-hazards-when-storing-manuallydrop-in-a-struct-or-an-enum"></a>把 `ManuallyDrop` 存进结构体或枚举时的安全隐患。
///
/// 当下面这些条件全部满足时，需要特别小心：
/// * 某个结构体或枚举里含有 `ManuallyDrop`。
/// * 这个 `ManuallyDrop` 不在 `union`（联合体，多个字段共用同一块内存）里面。
/// * 这个结构体或枚举属于公开 API（对外提供的接口），或者被存放在另一个
///   结构体或枚举里，而那一个也属于公开 API。
/// * 有一个*安全*函数（不需要 unsafe 就能调用），它会销毁 `ManuallyDrop` 字段
///   里的内容，而且在这个结构体或枚举的 `Drop` 实现之外也能调用它。
///
/// 特别是，给这个结构体或枚举派生 `Debug`、`Clone`、`PartialEq`、`PartialOrd`、`Ord`、
/// `Hash`，可能是不健全的（不再保证内存安全），因为这些 trait 的派生实现
/// 会访问 `ManuallyDrop` 字段。
///
/// 例如，在下面的代码里，`derive(Debug)` 和另一处调用组合起来是不健全的，
/// 那处调用就是 `Foo::new` 里的 `ManuallyDrop::drop`：
///
/// ```no_run
/// # use std::mem::ManuallyDrop;
/// #[derive(Debug)]
/// pub struct Foo {
///     /// Invariant: this value may have been dropped!
///     value: ManuallyDrop<String>,
/// }
/// impl Foo {
///     pub fn new() -> Self {
///         let mut temp = Self {
///             value: ManuallyDrop::new(String::from("Unsafe rust is hard."))
///         };
///         unsafe {
///             // SAFETY: `value` hasn't been dropped yet.
///             ManuallyDrop::drop(&mut temp.value);
///         }
///         temp
///     }
/// }
/// ```
///
/// 因为这样一来，就可以借助 `Debug` 的实现，访问一个已经被销毁的
/// 字段：
///
/// ```rust,ignore (uses-type-from-separate-snippet)
/// let foo = Foo::new();
/// println!("{foo:?}"); // Undefined behavior!
/// ```
///
/// 注意，不用 `derive` 也可能出现类似的不健全问题。造成不健全的
/// 原因，是有些公开 API 允许访问一个已经被销毁的值，
/// 而这个值就在 `ManuallyDrop` 里面。
///
/// # <a id="pre-196-interaction-with-box"></a>`1.96` 之前与 `Box` 的相互影响
///
/// 在 Rust `1.96.0` 之前，如果你有一个 `ManuallyDrop<T>`，而其中的类型 `T`
/// 是一个 `Box`，或者里面含有 `Box`，那么先销毁这个 `T`，接着再
/// 移动这个 `ManuallyDrop<T>`，曾被[认为是
/// 未定义行为](https://github.com/rust-lang/unsafe-code-guidelines/issues/245)（也就是程序不再保证按预期运行）。
/// 也就是说，下面的代码会导致未定义行为：
///
/// ```no_run
/// use std::mem::ManuallyDrop;
///
/// let mut x = ManuallyDrop::new(Box::new(42));
/// unsafe {
///     ManuallyDrop::drop(&mut x);
/// }
/// let y = x; // Undefined behavior! (pre 1.96.0)
/// ```
///
/// 注意，使用泛型类型（留了空位、以后可以填入具体类型的类型）时，这种情况也可能
/// 出现：提供该类型的库的使用者，可以把泛型参数换成 `Box<_>`，
/// 然后再移动这个库里的类型：
///
/// ```no_run
/// use std::mem::ManuallyDrop;
///
/// pub struct BadOption<T> {
///     // Invariant: Has been dropped if `is_some` is false.
///     value: ManuallyDrop<T>,
///     is_some: bool,
/// }
/// impl<T> BadOption<T> {
///     pub fn new(value: T) -> Self {
///         Self { value: ManuallyDrop::new(value), is_some: true }
///     }
///     pub fn change_to_none(&mut self) {
///         if self.is_some {
///             self.is_some = false;
///             unsafe {
///                 // SAFETY: `value` hasn't been dropped yet, as per the invariant
///                 // (This is actually unsound pre rust 1.96.0!)
///                 ManuallyDrop::drop(&mut self.value);
///             }
///         }
///     }
/// }
///
/// // In another crate:
///
/// let mut option = BadOption::new(Box::new(42));
/// option.change_to_none();
/// let option2 = option; // Undefined behavior! (pre 1.96)
/// ```
///
/// [drop order]: https://doc.rust-lang.org/reference/destructors.html
/// [`mem::zeroed`]: crate::mem::zeroed
/// [`MaybeUninit<T>`]: crate::mem::MaybeUninit
/// [`MaybeUninit`]: crate::mem::MaybeUninit
#[stable(feature = "manually_drop", since = "1.20.0")]
#[lang = "manually_drop"]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
#[rustc_pub_transparent]
pub struct ManuallyDrop<T: ?Sized> {
    value: T,
}

impl<T> ManuallyDrop<T> {
    /// 把一个值包起来，让它改由你手动销毁。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::mem::ManuallyDrop;
    /// let mut x = ManuallyDrop::new(String::from("Hello World!"));
    /// x.truncate(5); // You can still safely operate on the value
    /// assert_eq!(*x, "Hello");
    /// // But `Drop` will not be run here
    /// # // FIXME(https://github.com/rust-lang/miri/issues/3670):
    /// # // use -Zmiri-disable-leak-check instead of unleaking in tests meant to leak.
    /// # let _ = ManuallyDrop::into_inner(x);
    /// ```
    #[must_use = "if you don't need the wrapper, you can use `mem::forget` instead"]
    #[stable(feature = "manually_drop", since = "1.20.0")]
    #[rustc_const_stable(feature = "const_manually_drop", since = "1.32.0")]
    #[inline(always)]
    #[rustc_no_writable]
    pub const fn new(value: T) -> ManuallyDrop<T> {
        ManuallyDrop { value }
    }

    /// 从 `ManuallyDrop` 容器里取出值。
    ///
    /// 这样，这个值就可以再次被销毁。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::mem::ManuallyDrop;
    /// let x = ManuallyDrop::new(Box::new(()));
    /// let _: Box<()> = ManuallyDrop::into_inner(x); // This drops the `Box`.
    /// ```
    #[stable(feature = "manually_drop", since = "1.20.0")]
    #[rustc_const_stable(feature = "const_manually_drop", since = "1.32.0")]
    #[inline(always)]
    pub const fn into_inner(slot: ManuallyDrop<T>) -> T {
        slot.value
    }

    /// 把值从 `ManuallyDrop<T>` 容器里取出去。
    ///
    /// 这个方法主要是为在 drop（销毁）时把值移出去而准备的。
    /// 与其用 [`ManuallyDrop::drop`] 来手动销毁这个值，
    /// 不如用这个方法把值取出来，想怎么用就怎么用。
    ///
    /// 只要有可能，最好改用 [`into_inner`][`ManuallyDrop::into_inner`]，
    /// 这样能防止 `ManuallyDrop<T>` 里的内容被复制出重复的一份。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数在含义上就是把里面装的值移走，但它不会阻止你之后继续使用，
    /// 容器的状态保持不变。
    /// 你要自己负责确保这个 `ManuallyDrop` 不会再被使用。
    ///
    #[must_use = "if you don't need the value, you can use `ManuallyDrop::drop` instead"]
    #[stable(feature = "manually_drop_take", since = "1.42.0")]
    #[rustc_const_unstable(feature = "const_manually_drop_take", issue = "148773")]
    #[inline]
    pub const unsafe fn take(slot: &mut ManuallyDrop<T>) -> T {
        // SAFETY: we are reading from a reference, which is guaranteed
        // to be valid for reads.
        unsafe { ptr::read(&slot.value) }
    }
}

impl<T: ?Sized> ManuallyDrop<T> {
    /// 手动销毁里面装的值。
    ///
    /// 这完全等价于用一个指向里面那个值的指针来调用 [`ptr::drop_in_place`]。
    /// 因此，除非里面装的值是 packed 结构体（字段在内存里紧密排列、不留空隙的结构体），
    /// 否则析构函数（清理这个值的函数）会在原地被调用，不需要移动这个
    /// 值，所以可以用它来安全地销毁[固定][pinned]的数据。
    ///
    /// 如果你拥有这个值的所有权（负责管理这个值），可以改用 [`ManuallyDrop::into_inner`]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数会运行其中值的析构函数（清理这个值的函数）。
    /// 除了析构函数本身做出的改动，内存不变。所以在编译器看来，
    /// 内存里的位模式（一串二进制位）对类型 `T` 仍然有效。
    ///
    /// 但不要把这种“僵尸”值交给安全代码（不用写不安全操作的代码）。这个函数
    /// 也不能调用多次。销毁后再使用，或对同一个值销毁多次，
    /// 都可能导致未定义行为（程序不再保证按预期运行）。这取决于 `drop` 做了什么。
    /// 类型系统（编译器用来检查值和操作是否匹配的一套规则）通常会拦住这类错误，但使用 `ManuallyDrop` 时，
    /// 必须自己守住这些保证，不能指望编译器帮忙。
    ///
    /// [pinned]: crate::pin
    #[stable(feature = "manually_drop", since = "1.20.0")]
    #[inline]
    #[rustc_const_unstable(feature = "const_drop_in_place", issue = "109342")]
    pub const unsafe fn drop(slot: &mut ManuallyDrop<T>)
    where
        T: [const] Destruct,
    {
        // SAFETY: we are dropping the value pointed to by a mutable reference
        // which is guaranteed to be valid for writes.
        // It is up to the caller to make sure that `slot` isn't dropped again.
        unsafe { ptr::drop_in_place(&mut slot.value) }
    }
}

#[stable(feature = "manually_drop", since = "1.20.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: ?Sized> Deref for ManuallyDrop<T> {
    type Target = T;
    #[inline(always)]
    fn deref(&self) -> &T {
        &self.value
    }
}

#[stable(feature = "manually_drop", since = "1.20.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T: ?Sized> DerefMut for ManuallyDrop<T> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

#[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl<T: ?Sized> DerefPure for ManuallyDrop<T> {}
