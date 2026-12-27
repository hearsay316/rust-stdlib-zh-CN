//! 定义了 [`SyncView`]。

use core::clone::TrivialClone;
use core::cmp::Ordering;
use core::fmt;
use core::future::Future;
use core::hash::{Hash, Hasher};
use core::marker::{StructuralPartialEq, Tuple};
use core::ops::{Coroutine, CoroutineState};
use core::pin::Pin;
use core::task::{Context, Poll};

/// `SyncView` 提供对底层值的*可变*访问，也叫*独占*
/// 访问。不过，只有当底层值满足下面的条件时，它才允许对底层值进行*不可变*访问，或者叫*共享*
/// 访问：这个值必须实现 [`Sync`]。
///
/// 这看起来可能没什么用，但它让 `SyncView` 可以*无条件地*
/// 实现 `Sync`。确实，`Sync` 的安全要求是：`SyncView`
/// 要成为 `Sync`，跨线程*共享*它必须是健全的，也就是说，让
/// 让 `&SyncView` 跨越线程边界必须是健全的。按设计，一个 `&SyncView<T>`，如果它的 `Sync`
/// 要求没有被满足（也就是说 `T` 没有实现这个标记 trait），那就没有任何可用的 API，这让它毫无用处，因此无害，因此是内存安全的。
///
/// 某些结构（比如 [`Future`]）只能在拥有*独占*访问时使用，
/// 它们通常实现了 [`Send`] 但没有实现 `Sync`，所以 `SyncView` 可以作为一种提示，告诉
/// Rust 编译器：实际上某个东西满足 `Sync` 的要求。
///
/// ## <a id="examples"></a>示例
///
/// 一个非 `Sync` 的字段会让包裹它的结构体无法成为 `Sync`：
///
/// ```compile_fail,E0277
/// use std::sync::mpsc::{self, Receiver};
///
/// struct Inbox {
///     name: &'static str,
///     receiver: Receiver<u32>,
/// }
///
/// fn require_send<T: Send>() {}
/// fn require_send_sync<T: Send + Sync>() {}
///
/// require_send::<Inbox>();      // compiled
/// require_send_sync::<Inbox>(); // compile-failed
/// ```
///
/// `SyncView` 让这个值变成 `Sync` 的，同时又不会夺走这个结构体
/// 的功能：
///
/// ```ignore-wasm
/// use std::sync::SyncView;
/// use std::sync::mpsc::{self, Receiver};
/// use std::thread;
///
/// struct Inbox {
///     name: &'static str,
///     receiver: SyncView<Receiver<u32>>,
/// }
///
/// impl Inbox {
///     fn name(&self) -> &'static str {
///         self.name
///     }
///
///     fn recv(&mut self) -> u32 {
///         self.receiver.as_mut().recv().unwrap()
///     }
/// }
///
/// let (sender, receiver) = mpsc::channel();
/// let mut inbox = Inbox { name: "jobs", receiver: SyncView::new(receiver) };
/// sender.send(42).unwrap();
/// drop(sender);
///
/// thread::scope(|scope| {
///     let reader = scope.spawn(|| inbox.name());
///     assert_eq!(inbox.name(), "jobs");
///     assert_eq!(reader.join().unwrap(), "jobs");
/// });
///
/// let message = thread::spawn(move || inbox.recv()).join().unwrap();
/// assert_eq!(message, 42);
/// println!("Shared Inbox across threads, then moved it to a worker and received 42");
/// ```
///
/// ## <a id="parallels-with-a-mutex"></a>和互斥锁的相似之处
///
/// 从某种意义上说，`SyncView` 可以看作是互斥锁的一个*编译期*版本，
/// 因为借用检查器保证了对任何值都只能存在一个 `&mut`。
/// 这和下面这件事很相似：
/// `&` 和 `&mut` 引用加在一起，可以看作是读写锁的一个*编译期*
/// 版本。
#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
#[doc(alias = "SyncWrapper")]
#[doc(alias = "SyncCell")]
#[doc(alias = "Unique")]
#[doc(alias = "Exclusive")]
// `SyncView` can't have derived `PartialOrd`, `Clone`, etc. impls as they would
// use `&` access to the inner value, violating the `Sync` impl's safety
// requirements.
#[repr(transparent)]
pub struct SyncView<T: ?Sized> {
    inner: T,
}

// See `SyncView`'s docs for justification.
#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
unsafe impl<T: ?Sized> Sync for SyncView<T> {}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl<T> Default for SyncView<T>
where
    T: [const] Default,
{
    #[inline]
    fn default() -> Self {
        Self { inner: Default::default() }
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
impl<T: ?Sized> fmt::Debug for SyncView<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> Result<(), fmt::Error> {
        f.debug_struct("SyncView").finish_non_exhaustive()
    }
}

impl<T: Sized> SyncView<T> {
    /// 把一个值包进一个 `SyncView`
    #[stable(feature = "exclusive_wrapper", since = "1.101.0")]
    #[rustc_const_stable(feature = "exclusive_wrapper", since = "1.101.0")]
    #[must_use]
    #[inline]
    pub const fn new(t: T) -> Self {
        Self { inner: t }
    }

    /// 取出 `SyncView` 里包含的值
    #[stable(feature = "exclusive_wrapper", since = "1.101.0")]
    #[rustc_const_stable(feature = "exclusive_wrapper", since = "1.101.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    #[must_use]
    #[inline]
    pub const fn into_inner(self) -> T {
        self.inner
    }
}

impl<T: ?Sized> SyncView<T> {
    /// 获取对底层值的已固定（pinned）的独占访问。
    ///
    /// `SyncView` 被认为会*结构性地固定*（structurally pin）底层
    /// 的值，这意味着*未固定的* `SyncView` 能产生对底层值的*未固定的*
    /// 访问，但*已固定的* `SyncView` 只
    /// 能产生对底层值的*已固定的*访问。
    #[stable(feature = "exclusive_wrapper", since = "1.101.0")]
    #[rustc_const_stable(feature = "exclusive_wrapper", since = "1.101.0")]
    #[must_use]
    #[inline]
    pub const fn as_pin_mut(self: Pin<&mut Self>) -> Pin<&mut T> {
        // SAFETY: `SyncView` can only produce `&mut T` if itself is unpinned
        // `Pin::map_unchecked_mut` is not const, so we do this conversion manually
        unsafe { Pin::new_unchecked(&mut self.get_unchecked_mut().inner) }
    }

    /// 构建一个指向 `SyncView<T>` 的*可变*引用，它来自
    /// 一个指向 `T` 的*可变*引用。这让你可以跳过
    /// 用 [`SyncView::new`] 构建一个 `SyncView` 的步骤。
    #[stable(feature = "exclusive_wrapper", since = "1.101.0")]
    #[rustc_const_stable(feature = "exclusive_wrapper", since = "1.101.0")]
    #[must_use]
    #[inline]
    pub const fn from_mut(r: &'_ mut T) -> &'_ mut SyncView<T> {
        // SAFETY: repr is ≥ C, so refs have the same layout; and `SyncView` properties are `&mut`-agnostic
        unsafe { &mut *(r as *mut T as *mut SyncView<T>) }
    }

    /// 构建一个指向 `SyncView<T>` 的*已固定的可变*引用，它来自
    /// 一个指向 `T` 的*已固定的可变*引用。这让你可以跳过
    /// 用 [`SyncView::new`] 构建一个 `SyncView` 的步骤。
    #[stable(feature = "exclusive_wrapper", since = "1.101.0")]
    #[rustc_const_stable(feature = "exclusive_wrapper", since = "1.101.0")]
    #[must_use]
    #[inline]
    pub const fn from_pin_mut(r: Pin<&'_ mut T>) -> Pin<&'_ mut SyncView<T>> {
        // SAFETY: `SyncView` can only produce `&mut T` if itself is unpinned
        // `Pin::map_unchecked_mut` is not const, so we do this conversion manually
        unsafe { Pin::new_unchecked(Self::from_mut(r.get_unchecked_mut())) }
    }
}

impl<T: ?Sized + Sync> SyncView<T> {
    /// 获取对底层值的已固定的共享访问。
    ///
    /// `SyncView` 被认为会*结构性地固定*（structurally pin）底层
    /// 的值，这意味着*未固定的* `SyncView` 能产生对底层值的*未固定的*
    /// 访问，但*已固定的* `SyncView` 只
    /// 能产生对底层值的*已固定的*访问。
    #[stable(feature = "exclusive_wrapper", since = "1.101.0")]
    #[rustc_const_stable(feature = "exclusive_wrapper", since = "1.101.0")]
    #[must_use]
    #[inline]
    pub const fn as_pin_ref(self: Pin<&Self>) -> Pin<&T> {
        // SAFETY: `SyncView` can only produce `&T` if itself is unpinned
        // `Pin::map_unchecked` is not const, so we do this conversion manually
        unsafe { Pin::new_unchecked(&self.get_ref().inner) }
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<T> for SyncView<T> {
    #[inline]
    fn from(t: T) -> Self {
        Self::new(t)
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
#[rustc_const_unstable(feature = "const_trait_impl", issue = "143874")]
const impl<F, Args> FnOnce<Args> for SyncView<F>
where
    F: [const] FnOnce<Args>,
    Args: Tuple,
{
    type Output = F::Output;

    extern "rust-call" fn call_once(self, args: Args) -> Self::Output {
        self.into_inner().call_once(args)
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
#[rustc_const_unstable(feature = "const_trait_impl", issue = "143874")]
const impl<F, Args> FnMut<Args> for SyncView<F>
where
    F: [const] FnMut<Args>,
    Args: Tuple,
{
    extern "rust-call" fn call_mut(&mut self, args: Args) -> Self::Output {
        self.as_mut().call_mut(args)
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
#[rustc_const_unstable(feature = "const_trait_impl", issue = "143874")]
const impl<F, Args> Fn<Args> for SyncView<F>
where
    F: Sync + [const] Fn<Args>,
    Args: Tuple,
{
    extern "rust-call" fn call(&self, args: Args) -> Self::Output {
        self.as_ref().call(args)
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
impl<F, Args> AsyncFnOnce<Args> for SyncView<F>
where
    F: AsyncFnOnce<Args>,
    Args: Tuple,
{
    type CallOnceFuture = F::CallOnceFuture;

    type Output = F::Output;

    extern "rust-call" fn async_call_once(self, args: Args) -> Self::CallOnceFuture {
        self.into_inner().async_call_once(args)
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
impl<F, Args> AsyncFnMut<Args> for SyncView<F>
where
    F: AsyncFnMut<Args>,
    Args: Tuple,
{
    type CallRefFuture<'a>
        = F::CallRefFuture<'a>
    where
        F: 'a;

    extern "rust-call" fn async_call_mut(&mut self, args: Args) -> Self::CallRefFuture<'_> {
        self.as_mut().async_call_mut(args)
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
impl<F, Args> AsyncFn<Args> for SyncView<F>
where
    F: Sync + AsyncFn<Args>,
    Args: Tuple,
{
    extern "rust-call" fn async_call(&self, args: Args) -> Self::CallRefFuture<'_> {
        self.as_ref().async_call(args)
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
impl<T> Future for SyncView<T>
where
    T: Future + ?Sized,
{
    type Output = T::Output;

    #[inline]
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        self.as_pin_mut().poll(cx)
    }
}

#[unstable(feature = "coroutine_trait", issue = "43122")] // also #98407
impl<R, G> Coroutine<R> for SyncView<G>
where
    G: Coroutine<R> + ?Sized,
{
    type Yield = G::Yield;
    type Return = G::Return;

    #[inline]
    fn resume(self: Pin<&mut Self>, arg: R) -> CoroutineState<Self::Yield, Self::Return> {
        G::resume(self.as_pin_mut(), arg)
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> AsRef<T> for SyncView<T>
where
    T: Sync + ?Sized,
{
    /// 获取对底层值的共享访问。
    #[inline]
    fn as_ref(&self) -> &T {
        &self.inner
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> AsMut<T> for SyncView<T>
where
    T: ?Sized,
{
    /// 获取对底层值的独占访问。
    #[inline]
    fn as_mut(&mut self) -> &mut T {
        &mut self.inner
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
#[rustc_const_unstable(feature = "const_clone", issue = "142757")]
const impl<T> Clone for SyncView<T>
where
    T: Sync + [const] Clone,
{
    #[inline]
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone() }
    }
}

#[doc(hidden)]
#[unstable(feature = "trivial_clone", issue = "none")]
#[rustc_const_unstable(feature = "const_clone", issue = "142757")]
const unsafe impl<T> TrivialClone for SyncView<T> where T: Sync + [const] TrivialClone {}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
impl<T> Copy for SyncView<T> where T: Sync + Copy {}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T, U> PartialEq<SyncView<U>> for SyncView<T>
where
    T: Sync + [const] PartialEq<U> + ?Sized,
    U: Sync + ?Sized,
{
    #[inline]
    fn eq(&self, other: &SyncView<U>) -> bool {
        self.inner == other.inner
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
impl<T> StructuralPartialEq for SyncView<T> where T: Sync + StructuralPartialEq + ?Sized {}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T> Eq for SyncView<T> where T: Sync + [const] Eq + ?Sized {}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
impl<T> Hash for SyncView<T>
where
    T: Sync + Hash + ?Sized,
{
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        Hash::hash(&self.inner, state)
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T, U> PartialOrd<SyncView<U>> for SyncView<T>
where
    T: Sync + [const] PartialOrd<U> + ?Sized,
    U: Sync + ?Sized,
{
    #[inline]
    fn partial_cmp(&self, other: &SyncView<U>) -> Option<Ordering> {
        self.inner.partial_cmp(&other.inner)
    }
}

#[stable(feature = "exclusive_wrapper", since = "1.101.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl<T> Ord for SyncView<T>
where
    T: Sync + [const] Ord + ?Sized,
{
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.inner.cmp(&other.inner)
    }
}
