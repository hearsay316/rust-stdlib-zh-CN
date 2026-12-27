use crate::async_iter::AsyncIterator;
use crate::cell::UnsafeCell;
use crate::fmt;
use crate::future::Future;
use crate::marker::PointeeSized;
use crate::ops::{Deref, DerefMut};
use crate::pin::Pin;
use crate::ptr::NonNull;
use crate::task::{Context, Poll};

/// 一个标记 trait，表示 Rust 中“panic 安全”的类型。
///
/// 这个 trait 默认为许多类型实现，在实现的推断方面它的行为和
/// [`Send`] 和 [`Sync`] trait 类似。这个
/// trait 的目的是编码哪些类型可以安全地跨越 [`catch_unwind`]
/// 边界而不用担心展开安全性。
///
/// [`catch_unwind`]: ../../std/panic/fn.catch_unwind.html
///
/// ## <a id="what-is-unwind-safety"></a>什么是展开安全性？
///
/// 在 Rust 中，一个函数可以“提前返回”，如果它 panic 了，或者调用了
/// 一个间接地 panic 的函数。这种控制流并不总是
/// 被预料到的，并且有可能通过
/// 两个关键组成部分的结合导致微妙的 bug：
///
/// 1. 当线程
///    panic 时，一个数据结构处于暂时无效的状态。
/// 2. 这个被破坏的不变量之后被观察到。
///
/// 通常在 Rust 中，很难执行第 (2) 步，因为捕获一个
/// panic 要么需要生成一个线程（这反过来使得之后很难
/// 见到被破坏的不变量），要么需要使用这个模块中的 `catch_unwind` 函数。
/// 此外，即使见到了一个被破坏的不变量，在 Rust 中它通常也不是
/// 问题，因为没有未初始化的值（不像在 C 或 C++ 中）。
///
/// 不过，在 Rust 中**逻辑**不变量有可能被破坏，
/// 这最终可能导致行为上的 bug。展开安全性在
/// Rust 中的另一个关键方面是，在没有 `unsafe` 代码的情况下，panic 不会导致
/// 内存不安全。
///
/// 上面对展开安全性的介绍有点走马观花，关于展开安全性
/// 以及它如何适用于 Rust 的更多信息，请看[相关的 RFC][rfc]。
///
/// [rfc]: https://rust-lang.github.io/rfcs/1236-stabilize-catch-panic.html
///
/// ## <a id="what-is-unwindsafe"></a>什么是 `UnwindSafe`？
///
/// 现在我们已经对 Rust 中的展开安全性有了一个概念，
/// 理解这个 trait 代表什么也很重要。如上所述，
/// 见到被破坏的不变量的一种方式是通过这个模块中的 `catch_unwind` 函数，
/// 因为它允许捕获一个 panic，然后重新使用
/// 闭包的环境。
///
/// 简单地说，如果一个类型 `T` 实现了 `UnwindSafe`，它就不容易让人
/// 通过使用 `catch_unwind`（捕获一个
/// panic）见到被破坏的不变量。这个 trait 是一个自动 trait，所以它自动为
/// 很多类型实现，而且它也是按结构组合的（例如，如果一个结构体的所有组件都是展开
/// 安全的，它就是展开安全的）。
///
/// 不过注意，这不是一个 unsafe trait，所以它没有提供一个
/// 简洁的契约。相反，它的意图更像是一个
/// “减速带”，用来提醒 `catch_unwind` 的用户可能见到
/// 被破坏的不变量，可能需要加以考虑。
///
/// ## <a id="who-implements-unwindsafe"></a>谁实现 `UnwindSafe`？
///
/// 像 `&mut T` 和 `&RefCell<T>` 这样的类型是**不**
/// 展开安全的例子。一般的想法是，任何可以跨越
/// `catch_unwind` 共享的可变状态默认都不是展开安全的。这是因为在
/// `catch_unwind` 之外很容易见到被破坏的不变量，因为数据只是
/// 像往常一样被访问。
///
/// 不过，像 `&Mutex<T>` 这样的类型是展开安全的，因为它们默认
/// 实现了毒化（poisoning）。它们仍然允许见到被破坏的不变量，但
/// 它们已经提供了自己的“减速带”来做到这一点。
///
/// ## <a id="when-should-unwindsafe-be-used"></a>什么时候应该用 `UnwindSafe`？
///
/// 大多数类型或函数都不需要担心这个 trait，这不是它们的本意。
/// 它只被用作 `catch_unwind` 函数的一个约束，而且如上所述，
/// 它不是 `unsafe` 的意味着它主要是一个建议。
/// [`AssertUnwindSafe`] 包装结构体可以用来强制这个 trait 为
/// 任何传给 `catch_unwind` 的被捕获变量实现。
#[stable(feature = "catch_unwind", since = "1.9.0")]
#[rustc_diagnostic_item = "unwind_safe_trait"]
#[diagnostic::on_unimplemented(
    message = "the type `{Self}` may not be safely transferred across an unwind boundary",
    label = "`{Self}` may not be safely transferred across an unwind boundary"
)]
pub auto trait UnwindSafe {}

/// 一个标记 trait，表示那些其共享引用被认为是
/// 展开安全的类型。
///
/// 值得注意的是，这个 trait 没有被 [`UnsafeCell`] 实现，而它是一切
/// 内部可变性的根源。
///
/// 这是一个“辅助标记 trait”，用来为
/// [`UnwindSafe`] trait 提供实现块，更多信息请看那个文档。
#[stable(feature = "catch_unwind", since = "1.9.0")]
#[rustc_diagnostic_item = "ref_unwind_safe_trait"]
#[diagnostic::on_unimplemented(
    message = "the type `{Self}` may contain interior mutability and a reference may not be safely \
               transferable across a catch_unwind boundary",
    label = "`{Self}` may contain interior mutability and a reference may not be safely \
             transferable across a catch_unwind boundary"
)]
pub auto trait RefUnwindSafe {}

/// 一个简单的包装类型，用来断言一个类型是展开安全的。
///
/// 使用 [`catch_unwind`] 时，可能有某些被捕获的
/// 变量不是展开安全的。例如，如果捕获了 `&mut T`，
/// 编译器会生成一条警告，指出它不是展开安全的。不过，
/// 如果特别考虑了展开安全性，这可能实际上并不是一个问题，
/// 因为 [`catch_unwind`] 的具体用法可能并不受影响。这个包装结构体对于
/// 快速而轻量地
/// 标注一个变量确实是展开安全的很有用。
///
/// [`catch_unwind`]: ../../std/panic/fn.catch_unwind.html
///
/// # <a id="examples"></a>示例
///
/// 使用 `AssertUnwindSafe` 的一种方式是断言整个闭包
/// 本身是展开安全的，绕过对所有变量的所有检查：
///
/// ```
/// use std::panic::{self, AssertUnwindSafe};
///
/// let mut variable = 4;
///
/// // This code will not compile because the closure captures `&mut variable`
/// // which is not considered unwind safe by default.
///
/// // panic::catch_unwind(|| {
/// //     variable += 3;
/// // });
///
/// // This, however, will compile due to the `AssertUnwindSafe` wrapper
/// let result = panic::catch_unwind(AssertUnwindSafe(|| {
///     variable += 3;
/// }));
/// // ...
/// ```
///
/// 包装整个闭包等于笼统地断言所有被捕获的
/// 变量都是展开安全的。这样做的缺点是，如果将来添加了新的捕获，
/// 它们也会被认为是展开安全的。因此，
/// 你可能更愿意只包装单个捕获，如下所示。这需要
/// 更多的标注，但它确保如果添加了一个不是
/// 展开安全的新捕获，你会在那时得到一个编译错误，这会
/// 让你考虑那个新捕获实际上是否代表一个 bug
/// 还是不是。
///
/// ```
/// use std::panic::{self, AssertUnwindSafe};
///
/// let mut variable = 4;
/// let other_capture = 3;
///
/// let result = {
///     let mut wrapper = AssertUnwindSafe(&mut variable);
///     panic::catch_unwind(move || {
///         **wrapper += other_capture;
///     })
/// };
/// // ...
/// ```
#[stable(feature = "catch_unwind", since = "1.9.0")]
pub struct AssertUnwindSafe<T>(#[stable(feature = "catch_unwind", since = "1.9.0")] pub T);

// Implementations of the `UnwindSafe` trait:
//
// * By default everything is unwind safe
// * pointers T contains mutability of some form are not unwind safe
// * Types like Mutex/RwLock which are explicitly poisoned are unwind safe
// * Our custom AssertUnwindSafe wrapper is indeed unwind safe

#[stable(feature = "catch_unwind", since = "1.9.0")]
impl<T: PointeeSized> !UnwindSafe for &mut T {}
#[stable(feature = "catch_unwind", since = "1.9.0")]
impl<T: RefUnwindSafe + PointeeSized> UnwindSafe for &T {}
#[stable(feature = "catch_unwind", since = "1.9.0")]
impl<T: RefUnwindSafe + PointeeSized> UnwindSafe for *const T {}
#[stable(feature = "catch_unwind", since = "1.9.0")]
impl<T: RefUnwindSafe + PointeeSized> UnwindSafe for *mut T {}
#[stable(feature = "nonnull", since = "1.25.0")]
impl<T: RefUnwindSafe + PointeeSized> UnwindSafe for NonNull<T> {}
#[stable(feature = "catch_unwind", since = "1.9.0")]
impl<T> UnwindSafe for AssertUnwindSafe<T> {}

// Pretty simple implementations for the `RefUnwindSafe` marker trait,
// basically just saying that `UnsafeCell` is the
// only thing which doesn't implement it (which then transitively applies to
// everything else).
#[stable(feature = "catch_unwind", since = "1.9.0")]
impl<T: ?Sized> !RefUnwindSafe for UnsafeCell<T> {}
#[stable(feature = "catch_unwind", since = "1.9.0")]
impl<T> RefUnwindSafe for AssertUnwindSafe<T> {}

#[cfg(target_has_atomic_load_store = "ptr")]
#[stable(feature = "unwind_safe_atomic_refs", since = "1.14.0")]
impl RefUnwindSafe for crate::sync::atomic::AtomicIsize {}
#[cfg(target_has_atomic_load_store = "8")]
#[stable(feature = "integer_atomics_stable", since = "1.34.0")]
impl RefUnwindSafe for crate::sync::atomic::AtomicI8 {}
#[cfg(target_has_atomic_load_store = "16")]
#[stable(feature = "integer_atomics_stable", since = "1.34.0")]
impl RefUnwindSafe for crate::sync::atomic::AtomicI16 {}
#[cfg(target_has_atomic_load_store = "32")]
#[stable(feature = "integer_atomics_stable", since = "1.34.0")]
impl RefUnwindSafe for crate::sync::atomic::AtomicI32 {}
#[cfg(target_has_atomic_load_store = "64")]
#[stable(feature = "integer_atomics_stable", since = "1.34.0")]
impl RefUnwindSafe for crate::sync::atomic::AtomicI64 {}
#[cfg(target_has_atomic_load_store = "128")]
#[unstable(feature = "integer_atomics", issue = "99069")]
impl RefUnwindSafe for crate::sync::atomic::AtomicI128 {}

#[cfg(target_has_atomic_load_store = "ptr")]
#[stable(feature = "unwind_safe_atomic_refs", since = "1.14.0")]
impl RefUnwindSafe for crate::sync::atomic::AtomicUsize {}
#[cfg(target_has_atomic_load_store = "8")]
#[stable(feature = "integer_atomics_stable", since = "1.34.0")]
impl RefUnwindSafe for crate::sync::atomic::AtomicU8 {}
#[cfg(target_has_atomic_load_store = "16")]
#[stable(feature = "integer_atomics_stable", since = "1.34.0")]
impl RefUnwindSafe for crate::sync::atomic::AtomicU16 {}
#[cfg(target_has_atomic_load_store = "32")]
#[stable(feature = "integer_atomics_stable", since = "1.34.0")]
impl RefUnwindSafe for crate::sync::atomic::AtomicU32 {}
#[cfg(target_has_atomic_load_store = "64")]
#[stable(feature = "integer_atomics_stable", since = "1.34.0")]
impl RefUnwindSafe for crate::sync::atomic::AtomicU64 {}
#[cfg(target_has_atomic_load_store = "128")]
#[unstable(feature = "integer_atomics", issue = "99069")]
impl RefUnwindSafe for crate::sync::atomic::AtomicU128 {}

#[cfg(target_has_atomic_load_store = "8")]
#[stable(feature = "unwind_safe_atomic_refs", since = "1.14.0")]
impl RefUnwindSafe for crate::sync::atomic::AtomicBool {}

#[cfg(target_has_atomic_load_store = "ptr")]
#[stable(feature = "unwind_safe_atomic_refs", since = "1.14.0")]
impl<T> RefUnwindSafe for crate::sync::atomic::AtomicPtr<T> {}

#[stable(feature = "catch_unwind", since = "1.9.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> Deref for AssertUnwindSafe<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

#[stable(feature = "catch_unwind", since = "1.9.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> DerefMut for AssertUnwindSafe<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

#[stable(feature = "catch_unwind", since = "1.9.0")]
impl<R, F: FnOnce() -> R> FnOnce<()> for AssertUnwindSafe<F> {
    type Output = R;

    #[inline]
    extern "rust-call" fn call_once(self, _args: ()) -> R {
        (self.0)()
    }
}

#[stable(feature = "std_debug", since = "1.16.0")]
impl<T: fmt::Debug> fmt::Debug for AssertUnwindSafe<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("AssertUnwindSafe").field(&self.0).finish()
    }
}

#[stable(feature = "assertunwindsafe_default", since = "1.62.0")]
impl<T: Default> Default for AssertUnwindSafe<T> {
    fn default() -> Self {
        Self(Default::default())
    }
}

#[stable(feature = "futures_api", since = "1.36.0")]
impl<F: Future> Future for AssertUnwindSafe<F> {
    type Output = F::Output;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        // SAFETY: pin projection. AssertUnwindSafe follows structural pinning.
        let pinned_field = unsafe { Pin::map_unchecked_mut(self, |x| &mut x.0) };
        F::poll(pinned_field, cx)
    }
}

#[unstable(feature = "async_iterator", issue = "79024")]
impl<S: AsyncIterator> AsyncIterator for AssertUnwindSafe<S> {
    type Item = S::Item;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<S::Item>> {
        // SAFETY: pin projection. AssertUnwindSafe follows structural pinning.
        unsafe { self.map_unchecked_mut(|x| &mut x.0) }.poll_next(cx)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

/// 如果一个值的类型已经是 `UnwindSafe`，
/// 把它包在 `AssertUnwindSafe` 里永远是不会错的。
#[stable(feature = "from_wrapper_impls", since = "1.96.0")]
impl<T> From<T> for AssertUnwindSafe<T>
where
    T: UnwindSafe,
{
    #[inline(always)]
    fn from(value: T) -> Self {
        Self(value)
    }
}
