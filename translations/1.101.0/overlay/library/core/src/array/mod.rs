//! 数组基本类型用的一些工具。
//!
//! *[另见数组基本类型](array)。*

#![stable(feature = "core_array", since = "1.35.0")]

use crate::borrow::{Borrow, BorrowMut};
use crate::clone::TrivialClone;
use crate::cmp::Ordering;
use crate::error::Error;
use crate::hash::{self, Hash};
use crate::intrinsics::transmute_unchecked;
use crate::iter::{TrustedLen, repeat_n};
use crate::marker::Destruct;
use crate::mem::{self, ManuallyDrop, MaybeUninit};
use crate::ops::{
    ChangeOutputType, ControlFlow, FromResidual, Index, IndexMut, NeverShortCircuit, Residual, Try,
};
use crate::ptr::{null, null_mut};
use crate::slice::{Iter, IterMut};
use crate::{fmt, ptr};

mod ascii;
mod drain;
mod equality;
mod iter;

#[stable(feature = "array_value_iter", since = "1.51.0")]
pub use iter::IntoIter;

/// 通过反复克隆（复制出新的一份）一个值，来创建一个 `[T; N]` 类型的数组。
///
/// 这和 `[val; N]` 的效果一样，但它对没有实现
/// [`Copy`] 的类型也适用。
///
/// 传入的值会作为结果数组的一个元素，
/// 其余位置则用它的克隆来填满，一共克隆 N - 1 次。如果 N 是 0，这个值
/// 会被丢弃（drop，也就是被销毁）。
///
/// # <a id="example"></a>示例
///
/// 创建一个 `String` 的多份副本：
/// ```rust
/// use std::array;
///
/// let string = "Hello there!".to_string();
/// let strings = array::repeat(string);
/// assert_eq!(strings, ["Hello there!", "Hello there!"]);
/// ```
#[inline]
#[must_use = "cloning is often expensive and is not expected to have side effects"]
#[stable(feature = "array_repeat", since = "1.91.0")]
pub fn repeat<T: Clone, const N: usize>(val: T) -> [T; N] {
    let mut iter = repeat_n(val, N);
    // SAFETY: Unless a panic occurs, from_fn will call the closure N times,
    // and repeat_n's next() will return Some for N times.
    from_fn(move |_| unsafe { iter.next().unwrap_unchecked() })
}

/// 创建一个数组：按从前到后的顺序遍历数组，每个元素都通过调用 `f`
/// 并传入该元素的下标来得到。
///
/// 这基本上和写成下面这样是一样的
/// ```text
/// [f(0), f(1), f(2), …, f(N - 2), f(N - 1)]
/// ```
/// 而且和 `(0..i).map(f)` 差不多，只不过它针对的是数组，而不是迭代器（逐个交出元素的东西）。
///
/// 如果 `N == 0`，它会生成一个空数组，而且完全不会调用 `f`。
///
/// # <a id="example"></a>示例
///
/// ```rust
/// // type inference is helping us here, the way `from_fn` knows how many
/// // elements to produce is the length of array down there: only arrays of
/// // equal lengths can be compared, so the const generic parameter `N` is
/// // inferred to be 5, thus creating array of 5 elements.
///
/// let array = core::array::from_fn(|i| i);
/// // indexes are:    0  1  2  3  4
/// assert_eq!(array, [0, 1, 2, 3, 4]);
///
/// let array2: [usize; 8] = core::array::from_fn(|i| i * 2);
/// // indexes are:     0  1  2  3  4  5   6   7
/// assert_eq!(array2, [0, 2, 4, 6, 8, 10, 12, 14]);
///
/// let bool_arr = core::array::from_fn::<_, 5, _>(|i| i % 2 == 0);
/// // indexes are:       0     1      2     3      4
/// assert_eq!(bool_arr, [true, false, true, false, true]);
/// ```
///
/// 你还可以在闭包（可以当作值传递的小函数）里捕获（使用）外面的变量，比如创建一个全是克隆值的数组；
/// 这种情况不能直接用 `[item; N]`，因为它的类型没有实现 `Copy`：
/// ```
/// let my_string: [String; 2] = std::array::from_fn(|i| format!("Hello {i}"));
/// assert_eq!(my_string, ["Hello 0", "Hello 1"]);
/// ```
///
/// 数组是按下标从小到大的顺序生成的，从最前面开始，
/// 一直到最后面，所以你可以使用带有可变状态的闭包：
/// ```
/// let mut state = 1;
/// let a = std::array::from_fn(|_| { let x = state; state *= 2; x });
/// assert_eq!(a, [1, 2, 4, 8, 16, 32]);
/// ```
#[inline]
#[stable(feature = "array_from_fn", since = "1.63.0")]
#[rustc_const_unstable(feature = "const_array", issue = "147606")]
pub const fn from_fn<T: [const] Destruct, const N: usize, F>(f: F) -> [T; N]
where
    F: [const] FnMut(usize) -> T + [const] Destruct,
{
    try_from_fn(NeverShortCircuit::wrap_mut_1(f)).0
}

/// 创建一个 `[T; N]` 数组，其中每个可能失败的数组元素 `T` 都由 `cb` 调用返回。
/// 与 [`from_fn`] 不同（在它那里创建元素不会失败），这个版本在
/// 任何一个元素创建失败时都会返回错误。
///
/// 这个函数的返回类型取决于闭包的返回类型。
/// 如果闭包返回 `Result<T, E>`，你就会得到一个 `Result<[T; N], E>`。
/// 如果闭包返回 `Option<T>`，你就会得到一个 `Option<[T; N]>`。
///
/// # <a id="arguments"></a>参数
///
/// * `cb`：回调（由函数自动调用的函数），传给它的参数是当前数组元素的下标。
///
/// # <a id="example"></a>示例
///
/// ```rust
/// #![feature(array_try_from_fn)]
///
/// let array: Result<[u8; 5], _> = std::array::try_from_fn(|i| i.try_into());
/// assert_eq!(array, Ok([0, 1, 2, 3, 4]));
///
/// let array: Result<[i8; 200], _> = std::array::try_from_fn(|i| i.try_into());
/// assert!(array.is_err());
///
/// let array: Option<[_; 4]> = std::array::try_from_fn(|i| i.checked_add(100));
/// assert_eq!(array, Some([100, 101, 102, 103]));
///
/// let array: Option<[_; 4]> = std::array::try_from_fn(|i| i.checked_sub(100));
/// assert_eq!(array, None);
/// ```
#[inline]
#[unstable(feature = "array_try_from_fn", issue = "89379")]
#[rustc_const_unstable(feature = "array_try_from_fn", issue = "89379")]
pub const fn try_from_fn<R, const N: usize, F>(cb: F) -> ChangeOutputType<R, [R::Output; N]>
where
    R: [const] Try<Residual: [const] Residual<[R::Output; N]>, Output: [const] Destruct>,
    F: [const] FnMut(usize) -> R + [const] Destruct,
{
    let mut array = [const { MaybeUninit::uninit() }; N];
    match try_from_fn_erased(&mut array, cb) {
        ControlFlow::Break(r) => FromResidual::from_residual(r),
        ControlFlow::Continue(()) => {
            // SAFETY: All elements of the array were populated.
            try { unsafe { MaybeUninit::array_assume_init(array) } }
        }
    }
}

/// 把一个指向 `T` 的引用转换成指向长度为 1 的数组的引用（不会复制数据）。
#[stable(feature = "array_from_ref", since = "1.53.0")]
#[rustc_const_stable(feature = "const_array_from_ref_shared", since = "1.63.0")]
pub const fn from_ref<T>(s: &T) -> &[T; 1] {
    // SAFETY: Converting `&T` to `&[T; 1]` is sound.
    unsafe { &*(s as *const T).cast::<[T; 1]>() }
}

/// 把一个指向 `T` 的可变引用转换成指向长度为 1 的数组的可变引用（不会复制数据）。
#[stable(feature = "array_from_ref", since = "1.53.0")]
#[rustc_const_stable(feature = "const_array_from_ref", since = "1.83.0")]
pub const fn from_mut<T>(s: &mut T) -> &mut [T; 1] {
    // SAFETY: Converting `&mut T` to `&mut [T; 1]` is sound.
    unsafe { &mut *(s as *mut T).cast::<[T; 1]>() }
}

/// 把切片（借用一段连续元素得到的视图）转换成数组失败时返回的错误类型。
#[stable(feature = "try_from", since = "1.34.0")]
#[derive(Debug, Copy, Clone)]
pub struct TryFromSliceError(());

#[stable(feature = "core_array", since = "1.35.0")]
impl fmt::Display for TryFromSliceError {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        "could not convert slice to array".fmt(f)
    }
}

#[stable(feature = "try_from", since = "1.34.0")]
impl Error for TryFromSliceError {}

#[stable(feature = "try_from_slice_error", since = "1.36.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl From<!> for TryFromSliceError {
    fn from(x: !) -> TryFromSliceError {
        match x {}
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T, const N: usize> AsRef<[T]> for [T; N] {
    #[inline]
    fn as_ref(&self) -> &[T] {
        &self[..]
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T, const N: usize> AsMut<[T]> for [T; N] {
    #[inline]
    fn as_mut(&mut self) -> &mut [T] {
        &mut self[..]
    }
}

#[stable(feature = "array_borrow", since = "1.4.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T, const N: usize> Borrow<[T]> for [T; N] {
    fn borrow(&self) -> &[T] {
        self
    }
}

#[stable(feature = "array_borrow", since = "1.4.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T, const N: usize> BorrowMut<[T]> for [T; N] {
    fn borrow_mut(&mut self) -> &mut [T] {
        self
    }
}

/// 尝试从切片 `&[T]` 复制数据，创建一个 `[T; N]` 数组。
/// 当 `slice.len() == N` 时成功。
///
/// ```
/// let bytes: [u8; 3] = [1, 0, 2];
///
/// let bytes_head: [u8; 2] = <[u8; 2]>::try_from(&bytes[0..2]).unwrap();
/// assert_eq!(1, u16::from_le_bytes(bytes_head));
///
/// let bytes_tail: [u8; 2] = bytes[1..3].try_into().unwrap();
/// assert_eq!(512, u16::from_le_bytes(bytes_tail));
/// ```
#[stable(feature = "try_from", since = "1.34.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T, const N: usize> TryFrom<&[T]> for [T; N]
where
    T: Copy,
{
    type Error = TryFromSliceError;

    #[inline]
    fn try_from(slice: &[T]) -> Result<[T; N], TryFromSliceError> {
        <&Self>::try_from(slice).copied()
    }
}

/// 尝试从可变切片 `&mut [T]` 复制数据，创建一个 `[T; N]` 数组。
/// 当 `slice.len() == N` 时成功。
///
/// ```
/// let mut bytes: [u8; 3] = [1, 0, 2];
///
/// let bytes_head: [u8; 2] = <[u8; 2]>::try_from(&mut bytes[0..2]).unwrap();
/// assert_eq!(1, u16::from_le_bytes(bytes_head));
///
/// let bytes_tail: [u8; 2] = (&mut bytes[1..3]).try_into().unwrap();
/// assert_eq!(512, u16::from_le_bytes(bytes_tail));
/// ```
#[stable(feature = "try_from_mut_slice_to_array", since = "1.59.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T, const N: usize> TryFrom<&mut [T]> for [T; N]
where
    T: Copy,
{
    type Error = TryFromSliceError;

    #[inline]
    fn try_from(slice: &mut [T]) -> Result<[T; N], TryFromSliceError> {
        <Self>::try_from(&*slice)
    }
}

/// 尝试创建一个数组引用 `&[T; N]`，它来自一个切片引用 `&[T]`。当
/// `slice.len() == N` 时成功。
///
/// ```
/// let bytes: [u8; 3] = [1, 0, 2];
///
/// let bytes_head: &[u8; 2] = <&[u8; 2]>::try_from(&bytes[0..2]).unwrap();
/// assert_eq!(1, u16::from_le_bytes(*bytes_head));
///
/// let bytes_tail: &[u8; 2] = bytes[1..3].try_into().unwrap();
/// assert_eq!(512, u16::from_le_bytes(*bytes_tail));
/// ```
#[stable(feature = "try_from", since = "1.34.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<'a, T, const N: usize> TryFrom<&'a [T]> for &'a [T; N] {
    type Error = TryFromSliceError;

    #[inline]
    fn try_from(slice: &'a [T]) -> Result<&'a [T; N], TryFromSliceError> {
        slice.as_array().ok_or(TryFromSliceError(()))
    }
}

/// 尝试创建一个可变数组引用 `&mut [T; N]`，它来自一个可变切片引用
/// `&mut [T]`。当 `slice.len() == N` 时成功。
///
/// ```
/// let mut bytes: [u8; 3] = [1, 0, 2];
///
/// let bytes_head: &mut [u8; 2] = <&mut [u8; 2]>::try_from(&mut bytes[0..2]).unwrap();
/// assert_eq!(1, u16::from_le_bytes(*bytes_head));
///
/// let bytes_tail: &mut [u8; 2] = (&mut bytes[1..3]).try_into().unwrap();
/// assert_eq!(512, u16::from_le_bytes(*bytes_tail));
/// ```
#[stable(feature = "try_from", since = "1.34.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<'a, T, const N: usize> TryFrom<&'a mut [T]> for &'a mut [T; N] {
    type Error = TryFromSliceError;

    #[inline]
    fn try_from(slice: &'a mut [T]) -> Result<&'a mut [T; N], TryFromSliceError> {
        slice.as_mut_array().ok_or(TryFromSliceError(()))
    }
}

/// 数组的哈希值（哈希：把数据计算成一个较短的摘要值）与对应切片的相同，
/// 这正是 `Borrow` 实现所要求的。
///
/// ```
/// use std::hash::BuildHasher;
///
/// let b = std::hash::RandomState::new();
/// let a: [u8; 3] = [0xa8, 0x3c, 0x09];
/// let s: &[u8] = &[0xa8, 0x3c, 0x09];
/// assert_eq!(b.hash_one(a), b.hash_one(s));
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Hash, const N: usize> Hash for [T; N] {
    fn hash<H: hash::Hasher>(&self, state: &mut H) {
        Hash::hash(&self[..], state)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: fmt::Debug, const N: usize> fmt::Debug for [T; N] {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&&self[..], f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T, const N: usize> IntoIterator for &'a [T; N] {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T, const N: usize> IntoIterator for &'a mut [T; N] {
    type Item = &'a mut T;
    type IntoIter = IterMut<'a, T>;

    fn into_iter(self) -> IterMut<'a, T> {
        self.iter_mut()
    }
}

#[stable(feature = "index_trait_on_arrays", since = "1.50.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const impl<T, I, const N: usize> Index<I> for [T; N]
where
    [T]: [const] Index<I>,
{
    type Output = <[T] as Index<I>>::Output;

    #[inline]
    fn index(&self, index: I) -> &Self::Output {
        Index::index(self as &[T], index)
    }
}

#[stable(feature = "index_trait_on_arrays", since = "1.50.0")]
#[rustc_const_unstable(feature = "const_index", issue = "143775")]
const impl<T, I, const N: usize> IndexMut<I> for [T; N]
where
    [T]: [const] IndexMut<I>,
{
    #[inline]
    fn index_mut(&mut self, index: I) -> &mut Self::Output {
        IndexMut::index_mut(self as &mut [T], index)
    }
}

/// 按[字典顺序](Ord#lexicographical-comparison)（像查词典那样逐项比较）实现数组的比较。
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T: [const] PartialOrd, const N: usize> PartialOrd for [T; N] {
    #[inline]
    fn partial_cmp(&self, other: &[T; N]) -> Option<Ordering> {
        <[T] as PartialOrd>::partial_cmp(self, other)
    }

    #[inline]
    fn lt(&self, other: &[T; N]) -> bool {
        <[T] as PartialOrd>::lt(self, other)
    }
    #[inline]
    fn le(&self, other: &[T; N]) -> bool {
        <[T] as PartialOrd>::le(self, other)
    }
    #[inline]
    fn ge(&self, other: &[T; N]) -> bool {
        <[T] as PartialOrd>::ge(self, other)
    }
    #[inline]
    fn gt(&self, other: &[T; N]) -> bool {
        <[T] as PartialOrd>::gt(self, other)
    }

    #[inline]
    fn __chaining_less(&self, other: &[T; N]) -> ControlFlow<bool> {
        <[T] as PartialOrd>::__chaining_less(self, other)
    }
    #[inline]
    fn __chaining_greater(&self, other: &[T; N]) -> ControlFlow<bool> {
        <[T] as PartialOrd>::__chaining_greater(self, other)
    }
}

/// 按[字典顺序](Ord#lexicographical-comparison)（像查词典那样逐项比较）实现数组的比较。
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T: [const] Ord, const N: usize> Ord for [T; N] {
    #[inline]
    fn cmp(&self, other: &[T; N]) -> Ordering {
        Ord::cmp(&&self[..], &&other[..])
    }
}

#[stable(feature = "copy_clone_array_lib", since = "1.58.0")]
impl<T: Copy, const N: usize> Copy for [T; N] {}

#[stable(feature = "copy_clone_array_lib", since = "1.58.0")]
impl<T: Clone, const N: usize> Clone for [T; N] {
    #[inline]
    fn clone(&self) -> Self {
        SpecArrayClone::clone(self)
    }

    #[inline]
    fn clone_from(&mut self, other: &Self) {
        self.clone_from_slice(other);
    }
}

#[doc(hidden)]
#[unstable(feature = "trivial_clone", issue = "none")]
unsafe impl<T: TrivialClone, const N: usize> TrivialClone for [T; N] {}

trait SpecArrayClone: Clone {
    fn clone<const N: usize>(array: &[Self; N]) -> [Self; N];
}

impl<T: Clone> SpecArrayClone for T {
    #[inline]
    default fn clone<const N: usize>(array: &[T; N]) -> [T; N] {
        let mut ptr: *const T = array.as_ptr();
        // SAFETY: Unless a panic occurs, from_fn will call the closure N times,
        // so our pointer arithmetic will be in bounds for the N-element array.
        // This works even for ZSTs, since in that case, add() is a no-op.
        from_fn(move |_| unsafe {
            let old = ptr;
            ptr = ptr.add(1);
            (&*old).clone()
        })
    }
}

impl<T: TrivialClone> SpecArrayClone for T {
    #[inline]
    fn clone<const N: usize>(array: &[T; N]) -> [T; N] {
        // SAFETY: `TrivialClone` implies that this is equivalent to calling
        // `Clone` on every element.
        unsafe { ptr::read(array) }
    }
}

// The Default impls cannot be done with const generics because `[T; 0]` doesn't
// require Default to be implemented, and having different impl blocks for
// different numbers isn't supported yet.
//
// Trying to improve the `[T; 0]` situation has proven to be difficult.
// Please see these issues for more context on past attempts and crater runs:
// - https://github.com/rust-lang/rust/issues/61415
// - https://github.com/rust-lang/rust/pull/145457

macro_rules! array_impl_default {
    {$n:expr, $t:ident $($ts:ident)*} => {
        #[stable(since = "1.4.0", feature = "array_default")]
        impl<T> Default for [T; $n] where T: Default {
            fn default() -> [T; $n] {
                [$t::default(), $($ts::default()),*]
            }
        }
        array_impl_default!{($n - 1), $($ts)*}
    };
    {$n:expr,} => {
        #[stable(since = "1.4.0", feature = "array_default")]
        impl<T> Default for [T; $n] {
            fn default() -> [T; $n] { [] }
        }
    };
}

array_impl_default! {32, T T T T T T T T T T T T T T T T T T T T T T T T T T T T T T T T}

impl<T, const N: usize> [T; N] {
    /// 返回一个和 `self` 大小相同的数组，其中每个元素都经过函数 `f` 的处理，
    /// 处理按顺序进行。
    ///
    /// 如果你不一定需要一个新的固定大小的数组，可以考虑改用
    /// [`Iterator::map`]。
    ///
    ///
    /// # <a id="note-on-performance-and-stack-usage"></a>关于性能和栈使用的说明
    ///
    /// 注意，这个方法是*急切*的（立即执行，不会等到需要时才算）。它会把 `f` 完整地调用 `N` 次，
    /// 然后才返回新的数组。
    ///
    /// 这意味着 `arr.map(f).map(g)` 一般来说*不*等价于
    /// `array.map(|x| g(f(x)))`：前者会先调用 `f` 4 次，再调用 `g` 4 次，
    /// 而后者是交替调用的（`fgfgfgfg`）。
    ///
    /// 这样做的一个后果是，它可能占用相当多的栈空间，尤其是在
    /// 调试模式下或者数组很长的时候。编译器后端（负责生成机器码的部分）也许能把它优化掉，
    /// 但特别是当映射比较复杂时，它可能优化不掉。
    ///
    /// 如果你只做一步 `map`，并且确实想要一个数组作为结果，
    /// 那就尽管用这个方法。它的实现用了不少技巧，
    /// 来帮助优化器（编译器里负责让代码跑得更快的部分）把它处理好。特别是对于简单的数组，
    /// 比如 `[u8; 3]` 或 `[f32; 4]`，完全不用担心什么。
    ///
    /// 不过，如果你其实并不是非要一个装着结果的*数组*，
    /// 而只是想处理一下这些结果，那么你很可能更应该用 [`Iterator::map`]。
    ///
    /// 举例来说，与其预先把数组里的所有元素都从数组映射到另一个数组、
    /// 等这全部做完之后才开始迭代，
    ///
    /// ```
    /// # let my_array = [1, 2, 3];
    /// # let f = |x: i32| x + 1;
    /// for x in my_array.map(f) {
    ///     // ...
    /// }
    /// ```
    ///
    /// 通常更好的做法是使用一个类似下面这样的迭代器：
    ///
    /// ```
    /// # let my_array = [1, 2, 3];
    /// # let f = |x: i32| x + 1;
    /// for x in my_array.into_iter().map(f) {
    ///     // ...
    /// }
    /// ```
    ///
    /// 因为这样更有可能避免产生很大的临时值（用完就丢的中间结果）。
    ///
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = [1, 2, 3];
    /// let y = x.map(|v| v + 1);
    /// assert_eq!(y, [2, 3, 4]);
    ///
    /// let x = [1, 2, 3];
    /// let mut temp = 0;
    /// let y = x.map(|v| { temp += 1; v * temp });
    /// assert_eq!(y, [1, 4, 9]);
    ///
    /// let x = ["Ferris", "Bueller's", "Day", "Off"];
    /// let y = x.map(|v| v.len());
    /// assert_eq!(y, [6, 9, 3, 3]);
    /// ```
    #[must_use]
    #[stable(feature = "array_map", since = "1.55.0")]
    #[rustc_const_unstable(feature = "const_array", issue = "147606")]
    pub const fn map<F, U>(self, f: F) -> [U; N]
    where
        F: [const] FnMut(T) -> U + [const] Destruct,
        U: [const] Destruct,
        T: [const] Destruct,
    {
        self.try_map(NeverShortCircuit::wrap_mut_1(f)).0
    }

    /// 把一个可能失败的函数 `f` 依次应用到数组 `self` 的每个元素上，
    /// 返回一个和 `self` 大小相同的数组，或者返回遇到的第一个错误。
    ///
    /// 这个函数的返回类型取决于闭包的返回类型。
    /// 如果闭包返回 `Result<T, E>`，你就会得到一个 `Result<[T; N], E>`。
    /// 如果闭包返回 `Option<T>`，你就会得到一个 `Option<[T; N]>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(array_try_map)]
    ///
    /// let a = ["1", "2", "3"];
    /// let b = a.try_map(|v| v.parse::<u32>()).unwrap().map(|v| v + 1);
    /// assert_eq!(b, [2, 3, 4]);
    ///
    /// let a = ["1", "2a", "3"];
    /// let b = a.try_map(|v| v.parse::<u32>());
    /// assert!(b.is_err());
    ///
    /// use std::num::NonZero;
    ///
    /// let z = [1, 2, 0, 3, 4];
    /// assert_eq!(z.try_map(NonZero::new), None);
    ///
    /// let a = [1, 2, 3];
    /// let b = a.try_map(NonZero::new);
    /// let c = b.map(|x| x.map(NonZero::get));
    /// assert_eq!(c, Some(a));
    /// ```
    #[unstable(feature = "array_try_map", issue = "79711")]
    #[rustc_const_unstable(feature = "array_try_map", issue = "79711")]
    pub const fn try_map<R>(
        self,
        mut f: impl [const] FnMut(T) -> R + [const] Destruct,
    ) -> ChangeOutputType<R, [R::Output; N]>
    where
        R: [const] Try<Residual: [const] Residual<[R::Output; N]>, Output: [const] Destruct>,
        T: [const] Destruct,
    {
        let mut me = ManuallyDrop::new(self);
        // SAFETY: try_from_fn calls `f` N times.
        let mut f = unsafe { drain::Drain::new(&mut me, &mut f) };
        try_from_fn(&mut f)
    }

    /// 返回一个包含整个数组的切片。相当于 `&s[..]`。
    #[stable(feature = "array_as_slice", since = "1.57.0")]
    #[rustc_const_stable(feature = "array_as_slice", since = "1.57.0")]
    pub const fn as_slice(&self) -> &[T] {
        self
    }

    /// 返回一个包含整个数组的可变切片。相当于
    /// `&mut s[..]`。
    #[stable(feature = "array_as_slice", since = "1.57.0")]
    #[rustc_const_stable(feature = "const_array_as_mut_slice", since = "1.89.0")]
    pub const fn as_mut_slice(&mut self) -> &mut [T] {
        self
    }

    /// 借用（临时使用，不拿走所有权）每个元素，返回一个由引用组成的数组，它的大小
    /// 和 `self` 相同。
    ///
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// let floats = [3.1, 2.7, -1.0];
    /// let float_refs: [&f64; 3] = floats.each_ref();
    /// assert_eq!(float_refs, [&3.1, &2.7, &-1.0]);
    /// ```
    ///
    /// 这个方法和别的方法配合使用时特别有用，比如
    /// [`map`](#method.map)。这样一来，你就能避免把原来的
    /// 数组移动（把所有权转交出去），只要它的元素不是 [`Copy`]。
    ///
    /// ```
    /// let strings = ["Ferris".to_string(), "♥".to_string(), "Rust".to_string()];
    /// let is_ascii = strings.each_ref().map(|s| s.is_ascii());
    /// assert_eq!(is_ascii, [true, false, true]);
    ///
    /// // We can still access the original array: it has not been moved.
    /// assert_eq!(strings.len(), 3);
    /// ```
    #[stable(feature = "array_methods", since = "1.77.0")]
    #[rustc_const_stable(feature = "const_array_each_ref", since = "1.91.0")]
    pub const fn each_ref(&self) -> [&T; N] {
        let mut buf = [null::<T>(); N];

        // FIXME(const_trait_impl): We would like to simply use iterators for this (as in the original implementation), but this is not allowed in constant expressions.
        let mut i = 0;
        while i < N {
            buf[i] = &raw const self[i];

            i += 1;
        }

        // SAFETY: `*const T` has the same layout as `&T`, and we've also initialised each pointer as a valid reference.
        unsafe { transmute_unchecked(buf) }
    }

    /// 可变地借用每个元素，返回一个由可变引用组成的数组，它的大小
    /// 和 `self` 相同。
    ///
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    ///
    /// let mut floats = [3.1, 2.7, -1.0];
    /// let float_refs: [&mut f64; 3] = floats.each_mut();
    /// *float_refs[0] = 0.0;
    /// assert_eq!(float_refs, [&mut 0.0, &mut 2.7, &mut -1.0]);
    /// assert_eq!(floats, [0.0, 2.7, -1.0]);
    /// ```
    #[stable(feature = "array_methods", since = "1.77.0")]
    #[rustc_const_stable(feature = "const_array_each_ref", since = "1.91.0")]
    pub const fn each_mut(&mut self) -> [&mut T; N] {
        let mut buf = [null_mut::<T>(); N];

        // FIXME(const_trait_impl): We would like to simply use iterators for this (as in the original implementation), but this is not allowed in constant expressions.
        let mut i = 0;
        while i < N {
            buf[i] = &raw mut self[i];

            i += 1;
        }

        // SAFETY: `*mut T` has the same layout as `&mut T`, and we've also initialised each pointer as a valid reference.
        unsafe { transmute_unchecked(buf) }
    }

    /// 在某个下标处把一个数组引用分成两段。
    ///
    /// 第一段包含 `[0, M)` 中的所有下标（不包括
    /// 下标 `M` 本身），第二段则包含
    /// `[M, N)` 中的所有下标（不包括下标 `N` 本身）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `M > N`，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(split_array)]
    ///
    /// let v = [1, 2, 3, 4, 5, 6];
    ///
    /// {
    ///    let (left, right) = v.split_array_ref::<0>();
    ///    assert_eq!(left, &[]);
    ///    assert_eq!(right, &[1, 2, 3, 4, 5, 6]);
    /// }
    ///
    /// {
    ///     let (left, right) = v.split_array_ref::<2>();
    ///     assert_eq!(left, &[1, 2]);
    ///     assert_eq!(right, &[3, 4, 5, 6]);
    /// }
    ///
    /// {
    ///     let (left, right) = v.split_array_ref::<6>();
    ///     assert_eq!(left, &[1, 2, 3, 4, 5, 6]);
    ///     assert_eq!(right, &[]);
    /// }
    /// ```
    #[unstable(
        feature = "split_array",
        reason = "return type should have array as 2nd element",
        issue = "90091"
    )]
    #[inline]
    pub fn split_array_ref<const M: usize>(&self) -> (&[T; M], &[T]) {
        self.split_first_chunk::<M>().unwrap()
    }

    /// 在某个下标处把一个可变的数组引用分成两段。
    ///
    /// 第一段包含 `[0, M)` 中的所有下标（不包括
    /// 下标 `M` 本身），第二段则包含
    /// `[M, N)` 中的所有下标（不包括下标 `N` 本身）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `M > N`，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(split_array)]
    ///
    /// let mut v = [1, 0, 3, 0, 5, 6];
    /// let (left, right) = v.split_array_mut::<2>();
    /// assert_eq!(left, &mut [1, 0][..]);
    /// assert_eq!(right, &mut [3, 0, 5, 6]);
    /// left[1] = 2;
    /// right[1] = 4;
    /// assert_eq!(v, [1, 2, 3, 4, 5, 6]);
    /// ```
    #[unstable(
        feature = "split_array",
        reason = "return type should have array as 2nd element",
        issue = "90091"
    )]
    #[inline]
    pub fn split_array_mut<const M: usize>(&mut self) -> (&mut [T; M], &mut [T]) {
        self.split_first_chunk_mut::<M>().unwrap()
    }

    /// 在从末尾数起的某个下标处，把一个数组引用分成两段。
    ///
    /// 第一段包含 `[0, N - M)` 中的所有下标（不包括
    /// 下标 `N - M` 本身），第二段则包含
    /// `[N - M, N)` 中的所有下标（不包括下标 `N` 本身）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `M > N`，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(split_array)]
    ///
    /// let v = [1, 2, 3, 4, 5, 6];
    ///
    /// {
    ///    let (left, right) = v.rsplit_array_ref::<0>();
    ///    assert_eq!(left, &[1, 2, 3, 4, 5, 6]);
    ///    assert_eq!(right, &[]);
    /// }
    ///
    /// {
    ///     let (left, right) = v.rsplit_array_ref::<2>();
    ///     assert_eq!(left, &[1, 2, 3, 4]);
    ///     assert_eq!(right, &[5, 6]);
    /// }
    ///
    /// {
    ///     let (left, right) = v.rsplit_array_ref::<6>();
    ///     assert_eq!(left, &[]);
    ///     assert_eq!(right, &[1, 2, 3, 4, 5, 6]);
    /// }
    /// ```
    #[unstable(
        feature = "split_array",
        reason = "return type should have array as 2nd element",
        issue = "90091"
    )]
    #[inline]
    pub fn rsplit_array_ref<const M: usize>(&self) -> (&[T], &[T; M]) {
        self.split_last_chunk::<M>().unwrap()
    }

    /// 在从末尾数起的某个下标处，把一个可变的数组引用分成两段。
    ///
    /// 第一段包含 `[0, N - M)` 中的所有下标（不包括
    /// 下标 `N - M` 本身），第二段则包含
    /// `[N - M, N)` 中的所有下标（不包括下标 `N` 本身）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `M > N`，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(split_array)]
    ///
    /// let mut v = [1, 0, 3, 0, 5, 6];
    /// let (left, right) = v.rsplit_array_mut::<4>();
    /// assert_eq!(left, &mut [1, 0]);
    /// assert_eq!(right, &mut [3, 0, 5, 6][..]);
    /// left[1] = 2;
    /// right[1] = 4;
    /// assert_eq!(v, [1, 2, 3, 4, 5, 6]);
    /// ```
    #[unstable(
        feature = "split_array",
        reason = "return type should have array as 2nd element",
        issue = "90091"
    )]
    #[inline]
    pub fn rsplit_array_mut<const M: usize>(&mut self) -> (&mut [T], &mut [T; M]) {
        self.split_last_chunk_mut::<M>().unwrap()
    }
}

/// [`try_from_fn`] 的一个版本，它使用调用者传入的切片，以免
/// 每遇到一种数组长度都要重新单态化（为每种具体类型单独生成一份代码）。
///
/// 这里接收的是一个生成器（能不断产生值的函数）而不是迭代器，这样*在类型层面*
/// 它就永远不用担心值会用完。如果再配合
/// 一个不会失败的 `Try` 类型，那就意味着这个循环很容易被规范化（整理成标准形式），
/// 让它能被很好地优化。
///
/// 把这个函数和 [`iter_next_chunk_erased`] 合并成一个函数、让它同时做两件事，
/// 这样做是*有可能*的，但上次这么写的时候，
/// “源头的元素够不够？”这些检查没能被优化掉，结果生成的机器码（codegen）质量很差。
/// 所以如果你想试一试，一定要留意
/// 代码生成测试中会出现什么情况。
#[inline]
#[rustc_const_unstable(feature = "array_try_from_fn", issue = "89379")]
const fn try_from_fn_erased<R: [const] Try<Output: [const] Destruct>>(
    buffer: &mut [MaybeUninit<R::Output>],
    mut generator: impl [const] FnMut(usize) -> R + [const] Destruct,
) -> ControlFlow<R::Residual> {
    let mut guard = Guard { array_mut: buffer, initialized: 0 };

    while guard.initialized < guard.array_mut.len() {
        let item = generator(guard.initialized).branch()?;

        // SAFETY: The loop condition ensures we have space to push the item
        unsafe { guard.push_unchecked(item) };
    }

    mem::forget(guard);
    ControlFlow::Continue(())
}

/// 在数组增量初始化（逐个元素地初始化）期间起保护作用的 panic 守卫（出问题时让程序 panic）。
///
/// 数组初始化完成后，用 `mem::forget` 解除这个守卫（让它不再起作用）。
///
/// # <a id="safety"></a>安全要求
///
/// 对这个结构体的所有写访问都是 unsafe（不安全操作，编译器不会帮你检查），并且必须保证
/// `initialized`（已初始化元素的个数）的计数是正确的。
///
/// 为了尽量减少间接层（多绕一道弯的访问方式），这些字段仍然是 pub（公开）的，
/// 但调用者至少应该使用 `push_unchecked`，以此表明这里正在做不安全的事情。
struct Guard<'a, T> {
    /// 要被初始化的那个数组。
    pub array_mut: &'a mut [MaybeUninit<T>],
    /// 到目前为止已经初始化的元素个数。
    pub initialized: usize,
}

impl<T> Guard<'_, T> {
    /// 往数组里添加一个元素，并更新“已初始化元素”的计数器。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 已初始化的元素不能超过 N 个。
    #[inline]
    #[rustc_const_unstable(feature = "array_try_from_fn", issue = "89379")]
    pub(crate) const unsafe fn push_unchecked(&mut self, item: T) {
        // SAFETY: If `initialized` was correct before and the caller does not
        // invoke this method more than N times, then writes will be in-bounds
        // and slots will not be initialized more than once.
        unsafe {
            self.array_mut.get_unchecked_mut(self.initialized).write(item);
            self.initialized = self.initialized.unchecked_add(1);
        }
    }
}

#[rustc_const_unstable(feature = "array_try_from_fn", issue = "89379")]
const impl<T: [const] Destruct> Drop for Guard<'_, T> {
    #[inline]
    fn drop(&mut self) {
        debug_assert!(self.initialized <= self.array_mut.len());
        // SAFETY: this slice will contain only initialized objects.
        unsafe {
            self.array_mut.get_unchecked_mut(..self.initialized).assume_init_drop();
        }
    }
}

/// 在数组从后往前增量初始化期间起保护作用的 panic 守卫。
///
/// 数组的元素是从末尾开始、朝着开头的方向逐个填入的。
/// 数组完全初始化之后，用 `mem::forget` 让守卫失效。
///
/// # <a id="safety"></a>安全要求
///
/// 对这个结构体的所有写访问都是 unsafe，并且必须保证
/// `initialized` 元素的计数是正确的。
struct GuardBack<'a, T> {
    /// 要被初始化的那个数组（会从末尾开始填充）。
    pub array_mut: &'a mut [MaybeUninit<T>],
    /// 到目前为止已经初始化的元素个数。
    pub initialized: usize,
}

impl<T> GuardBack<'_, T> {
    /// 往数组里添加一个元素，并更新“已初始化元素”的计数器。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 已初始化的元素不能超过 N 个。
    #[inline]
    pub(crate) unsafe fn push_unchecked(&mut self, item: T) {
        // SAFETY: If `initialized` was correct before and the caller does not
        // invoke this method more than N times, then writes will be in-bounds
        // and slots will not be initialized more than once.
        unsafe {
            let offset = self.initialized.unchecked_add(1);
            let index = self.array_mut.len().unchecked_sub(offset);
            self.array_mut.get_unchecked_mut(index).write(item);
            self.initialized = offset;
        }
    }
}

impl<T: Destruct> Drop for GuardBack<'_, T> {
    #[inline]
    fn drop(&mut self) {
        debug_assert!(self.initialized <= self.array_mut.len());
        let len = self.array_mut.len();
        // SAFETY: this slice will contain only initialized objects.
        unsafe {
            self.array_mut.get_unchecked_mut(len - self.initialized..len).assume_init_drop();
        }
    }
}

/// 从 `iter` 中取出 `N` 个元素，把它们作为一个数组返回。如果迭代器
/// 产出的元素少于 `N` 个，则返回 `Err`，其中包含一个迭代器，
/// 它能遍历那些已经产出的元素。
///
/// 由于迭代器是以可变引用的方式传入的，而且这个函数最多只调用
/// `next` `N` 次，所以之后仍然可以继续使用这个迭代器，
/// 取出剩下的元素。
///
/// 如果 `iter.next()` 引发了 panic，迭代器已经产出的所有元素都会
/// 被丢弃（drop）。
///
/// 用于 [`Iterator::next_chunk`]。
#[rustc_const_unstable(feature = "const_iter", issue = "92476")]
#[inline]
pub(crate) const fn iter_next_chunk<T, const N: usize>(
    iter: &mut impl [const] Iterator<Item = T>,
) -> Result<[T; N], IntoIter<T, N>> {
    iter.spec_next_chunk()
}

pub(crate) const trait SpecNextChunk<T, const N: usize>: Iterator<Item = T> {
    fn spec_next_chunk(&mut self) -> Result<[T; N], IntoIter<T, N>>;
}
#[rustc_const_unstable(feature = "const_iter", issue = "92476")]
const impl<I: [const] Iterator<Item = T>, T, const N: usize> SpecNextChunk<T, N> for I {
    #[inline]
    default fn spec_next_chunk(&mut self) -> Result<[T; N], IntoIter<T, N>> {
        let mut array = [const { MaybeUninit::uninit() }; N];
        let r = iter_next_chunk_erased(&mut array, self);
        match r {
            Ok(()) => {
                // SAFETY: All elements of `array` were populated.
                Ok(unsafe { MaybeUninit::array_assume_init(array) })
            }
            Err(initialized) => {
                // SAFETY: Only the first `initialized` elements were populated
                Err(unsafe { IntoIter::new_unchecked(array, 0..initialized) })
            }
        }
    }
}
#[rustc_const_unstable(feature = "const_iter", issue = "92476")]
const impl<I: [const] Iterator<Item = T> + TrustedLen, T, const N: usize> SpecNextChunk<T, N>
    for I
{
    fn spec_next_chunk(&mut self) -> Result<[T; N], IntoIter<T, N>> {
        let len = (*self).size_hint().0;
        let mut array = [const { MaybeUninit::uninit() }; N];
        if len < N {
            // SAFETY: `TrustedLen`, an unsafe trait, requires that i can get len items out of it.
            unsafe { write(&mut array, self, len) };
            // SAFETY: Only the first `len` elements were populated
            Err(unsafe { IntoIter::new_unchecked(array, 0..len) })
        } else {
            // SAFETY: `TrustedLen`, an unsafe trait, requires that i can get N items out of it.
            unsafe { write(&mut array, self, N) };
            // SAFETY: All N items were populated
            Ok(unsafe { MaybeUninit::array_assume_init(array) })
        }
    }
}
// SAFETY: `from` must have len items, and len items must be < N.
#[rustc_const_unstable(feature = "const_iter", issue = "92476")]
const unsafe fn write<T, const N: usize>(
    to: &mut [MaybeUninit<T>; N],
    from: &mut impl [const] Iterator<Item = T>,
    len: usize,
) {
    let mut guard = Guard { array_mut: to, initialized: 0 };
    while guard.initialized < len {
        // SAFETY: caller has guaranteed, from has len items.
        let item = unsafe { from.next().unwrap_unchecked() };
        // SAFETY: guard.initialized < len < N
        unsafe { guard.push_unchecked(item) };
    }
    crate::mem::forget(guard);
}

/// [`iter_next_chunk`] 的一个版本，它使用调用者传入的切片，以免
/// 每遇到一种数组长度都要重新单态化（为每种具体类型单独生成一份代码）。
///
/// 遗憾的是，这个循环有两个退出条件：缓冲区被填满，
/// 或者迭代器的元素用完了，这导致它往往难以被很好地优化。
#[rustc_const_unstable(feature = "const_iter", issue = "92476")]
#[inline]
const fn iter_next_chunk_erased<T>(
    buffer: &mut [MaybeUninit<T>],
    iter: &mut impl [const] Iterator<Item = T>,
) -> Result<(), usize> {
    // if `Iterator::next` panics, this guard will drop already initialized items
    let mut guard = Guard { array_mut: buffer, initialized: 0 };
    while guard.initialized < guard.array_mut.len() {
        let Some(item) = iter.next() else {
            // Unlike `try_from_fn_erased`, we want to keep the partial results,
            // so we need to defuse the guard instead of using `?`.
            let initialized = guard.initialized;
            mem::forget(guard);
            return Err(initialized);
        };

        // SAFETY: The loop condition ensures we have space to push the item
        unsafe { guard.push_unchecked(item) };
    }

    mem::forget(guard);
    Ok(())
}

/// 从 `iter` 的末尾取出 `N` 个元素，把它们作为一个数组返回。
/// 如果迭代器产出的元素少于 `N` 个，则返回 `Err`，其中包含一个迭代器，
/// 它能遍历那些已经产出的元素。
///
/// 由于迭代器是以可变引用的方式传入的，而且这个函数最多只调用
/// `next_back` `N` 次，所以之后仍然可以继续使用这个迭代器，
/// 取出剩下的元素。
///
/// 如果 `iter.next_back()` 引发了 panic，迭代器已经产出的所有元素都会
/// 被丢弃（drop）。
///
/// 用于 [`DoubleEndedIterator::next_chunk_back`]。
#[inline]
pub(crate) fn iter_next_chunk_back<T, const N: usize>(
    iter: &mut impl DoubleEndedIterator<Item = T>,
) -> Result<[T; N], IntoIter<T, N>> {
    iter.spec_next_chunk_back()
}

pub(crate) trait SpecNextChunkBack<T, const N: usize>:
    DoubleEndedIterator<Item = T>
{
    fn spec_next_chunk_back(&mut self) -> Result<[T; N], IntoIter<T, N>>;
}

impl<I: DoubleEndedIterator<Item = T>, T, const N: usize> SpecNextChunkBack<T, N> for I {
    #[inline]
    default fn spec_next_chunk_back(&mut self) -> Result<[T; N], IntoIter<T, N>> {
        let mut array = [const { MaybeUninit::uninit() }; N];
        let r = iter_next_chunk_back_erased(&mut array, self);
        match r {
            Ok(()) => {
                // SAFETY: All elements of `array` were populated.
                Ok(unsafe { MaybeUninit::array_assume_init(array) })
            }
            Err(initialized) => {
                // SAFETY: Only the last `initialized` elements were populated
                Err(unsafe { IntoIter::new_unchecked(array, N - initialized..N) })
            }
        }
    }
}

impl<I: DoubleEndedIterator<Item = T> + TrustedLen, T, const N: usize> SpecNextChunkBack<T, N>
    for I
{
    fn spec_next_chunk_back(&mut self) -> Result<[T; N], IntoIter<T, N>> {
        let len = (*self).size_hint().0;
        let mut array = [const { MaybeUninit::uninit() }; N];
        if len < N {
            // SAFETY: `TrustedLen`, an unsafe trait, requires that i can get len items out of it.
            unsafe { write_back(&mut array, self, len) };
            // SAFETY: Only the last `len` elements were populated
            Err(unsafe { IntoIter::new_unchecked(array, N - len..N) })
        } else {
            // SAFETY: `TrustedLen`, an unsafe trait, requires that i can get N items out of it.
            unsafe { write_back(&mut array, self, N) };
            // SAFETY: All N items were populated
            Ok(unsafe { MaybeUninit::array_assume_init(array) })
        }
    }
}

// SAFETY: `from` must have len items, and len items must be < N.
unsafe fn write_back<T, const N: usize>(
    to: &mut [MaybeUninit<T>; N],
    from: &mut impl DoubleEndedIterator<Item = T>,
    len: usize,
) {
    let mut guard = GuardBack { array_mut: to, initialized: 0 };
    while guard.initialized < len {
        // SAFETY: caller has guaranteed, from has len items.
        let item = unsafe { from.next_back().unwrap_unchecked() };
        // SAFETY: guard.initialized < len < N
        unsafe { guard.push_unchecked(item) };
    }
    crate::mem::forget(guard);
}

/// [`iter_next_chunk_back`] 的一个版本，它使用调用者传入的切片，
/// 这样就不必每遇到一种数组长度都重新单态化（为每种具体类型单独生成一份代码）。
///
/// 遗憾的是，这个循环有两个退出条件：缓冲区被填满，
/// 或者迭代器的元素用完了，这导致它往往难以被很好地优化。
#[inline]
fn iter_next_chunk_back_erased<T>(
    buffer: &mut [MaybeUninit<T>],
    iter: &mut impl DoubleEndedIterator<Item = T>,
) -> Result<(), usize> {
    // if `Iterator::next_back` panics, this guard will drop already initialized items
    let mut guard = GuardBack { array_mut: buffer, initialized: 0 };
    while guard.initialized < guard.array_mut.len() {
        let Some(item) = iter.next_back() else {
            let initialized = guard.initialized;
            mem::forget(guard);
            return Err(initialized);
        };

        // SAFETY: The loop condition ensures we have space to push the item
        unsafe { guard.push_unchecked(item) };
    }

    mem::forget(guard);
    Ok(())
}
