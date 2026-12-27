use crate::cell::UnsafeCell;
use crate::marker::Unpin;
use crate::ops::{CoerceUnsized, DispatchFromDyn};
use crate::pin::Pin;
use crate::{fmt, ptr};

/// 这个类型提供了一种完全退出通常的别名规则的方式；
/// 具体来说，不保证 `&mut UnsafePinned<T>` 是唯一的指针。
/// 这也包含了 `UnsafeCell` 的效果，也就是说，`&UnsafePinned<T>` 可能指向
/// 正在被修改的数据。
///
/// 不过，即使你像 `pub struct Wrapper(UnsafePinned<...>)` 这样定义你的类型，有一个
/// 和其他东西别名的 `&mut Wrapper` 仍然非常危险。很多泛型地处理
/// `&mut T` 的函数都假定存储 `T` 的内存是被唯一拥有的（例如
/// `mem::swap`）。换句话说，虽然 `&mut Wrapper` 存在别名不是立即的
/// 未定义行为，但把这样一个可变引用暴露给你不控制的
/// 代码仍然是不健全的！需要用像通过 [`Pin`] 固定这样的技术来保证健全性。
///
/// 和 [`UnsafeCell`](crate::cell::UnsafeCell) 类似，`UnsafePinned` 通常不会出现在
/// 库的公开 API 中。它是库的内部实现细节，这些库需要
/// 支持别名可变引用。
///
/// 这个类型和 `UnsafeCell` 一样阻止空位（niche）优化。
#[lang = "unsafe_pinned"]
#[repr(transparent)]
#[unstable(feature = "unsafe_pinned", issue = "125735")]
pub struct UnsafePinned<T: ?Sized> {
    value: UnsafeCell<T>,
}

// Override the manual `!Sync` in `UnsafeCell`.
#[unstable(feature = "unsafe_pinned", issue = "125735")]
unsafe impl<T: ?Sized + Sync> Sync for UnsafePinned<T> {}

/// 使用这个类型时，几乎肯定意味着安全 API 需要使用固定（pinning）来避免
/// 这些别名失效。所以我们把它标记为 `!Unpin`。你总是可以
/// 用一个 `impl` 块重新选择加入 `Unpin`，只要你的 API 在未固定时仍然是健全的。
#[unstable(feature = "unsafe_pinned", issue = "125735")]
impl<T: ?Sized> !Unpin for UnsafePinned<T> {}

// `Send` and `Sync` are inherited from `T`. This is similar to `SyncUnsafeCell`, since
// we eventually concluded that `UnsafeCell` implicitly making things `!Sync` is sometimes
// unergonomic. A type that needs to be `!Send`/`!Sync` should really have an explicit
// opt-out itself, e.g. via an `PhantomData<*mut T>` or (one day) via `impl !Send`/`impl !Sync`.

impl<T> UnsafePinned<T> {
    /// 构造一个新的 `UnsafePinned` 实例，它会包装指定的值。
    ///
    /// 通过 `&UnsafePinned<T>`、`&mut UnsafePinned<T>` 或
    /// `Pin<&mut UnsafePinned<T>>` 对内部值的所有访问都需要 `unsafe` 代码。
    #[inline(always)]
    #[must_use]
    #[unstable(feature = "unsafe_pinned", issue = "125735")]
    pub const fn new(value: T) -> Self {
        UnsafePinned { value: UnsafeCell::new(value) }
    }

    /// 解包这个值，消费这个 `UnsafePinned`。
    #[inline(always)]
    #[must_use]
    #[unstable(feature = "unsafe_pinned", issue = "125735")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    pub const fn into_inner(self) -> T {
        self.value.into_inner()
    }
}

impl<T: ?Sized> UnsafePinned<T> {
    /// 得到对一个已固定的 `UnsafePinned` 的内容的读写访问。
    #[inline(always)]
    #[must_use]
    #[unstable(feature = "unsafe_pinned", issue = "125735")]
    pub const fn get_mut_pinned(self: Pin<&mut Self>) -> *mut T {
        // SAFETY: we're not using `get_unchecked_mut` to unpin anything
        unsafe { self.get_unchecked_mut() }.get_mut_unchecked()
    }

    /// 得到一个 `UnsafePinned` 的内容的读写访问。
    ///
    /// 你通常应该改用 `get_mut_pinned`，以显式地跟踪这块
    /// 内存因为存在别名而“被固定”的事实。
    #[inline(always)]
    #[must_use]
    #[unstable(feature = "unsafe_pinned", issue = "125735")]
    pub const fn get_mut_unchecked(&mut self) -> *mut T {
        ptr::from_mut(self) as *mut T
    }

    /// 得到一个共享的 `UnsafePinned` 的内容的可变访问。
    ///
    /// 它可以被转换为任何种类的指针。创建引用时，你必须遵守
    /// 别名规则；更多讨论和注意事项请看 [`UnsafeCell`]。
    ///
    /// [`UnsafeCell`]: crate::cell::UnsafeCell#aliasing-rules
    ///
    /// ```rust,no_run
    /// #![feature(unsafe_pinned)]
    /// use std::pin::UnsafePinned;
    ///
    /// unsafe {
    ///     let mut x = UnsafePinned::new(0);
    ///     let ptr = x.get();
    ///     x.get_mut_unchecked().write(1);
    ///     assert_eq!(ptr.read(), 1);
    /// }
    /// ```
    #[inline(always)]
    #[must_use]
    #[unstable(feature = "unsafe_pinned", issue = "125735")]
    pub const fn get(&self) -> *mut T {
        self.value.get()
    }

    /// 得到一个指向被包装值的不可变指针。
    ///
    /// 和 [`get`] 的区别在于这个函数接受一个裸指针，这有助于
    /// 避免创建临时引用。
    ///
    /// [`get`]: UnsafePinned::get
    #[inline(always)]
    #[must_use]
    #[unstable(feature = "unsafe_pinned", issue = "125735")]
    pub const fn raw_get(this: *const Self) -> *mut T {
        this as *const T as *mut T
    }

    /// 得到一个指向被包装值的可变指针。
    ///
    /// 和 [`get_mut_pinned`] 与 [`get_mut_unchecked`] 的区别在于这个函数
    /// 接受一个裸指针，这有助于避免创建临时引用。
    ///
    /// [`get_mut_pinned`]: UnsafePinned::get_mut_pinned
    /// [`get_mut_unchecked`]: UnsafePinned::get_mut_unchecked
    #[inline(always)]
    #[must_use]
    #[unstable(feature = "unsafe_pinned", issue = "125735")]
    pub const fn raw_get_mut(this: *mut Self) -> *mut T {
        this as *mut T
    }
}

#[unstable(feature = "unsafe_pinned", issue = "125735")]
impl<T: Default> Default for UnsafePinned<T> {
    /// 创建一个 `UnsafePinned`，使用 T 的 `Default` 值。
    fn default() -> Self {
        UnsafePinned::new(T::default())
    }
}

#[unstable(feature = "unsafe_pinned", issue = "125735")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<T> From<T> for UnsafePinned<T> {
    /// 创建一个新的 `UnsafePinned<T>`，包含给定的值。
    fn from(value: T) -> Self {
        UnsafePinned::new(value)
    }
}

#[unstable(feature = "unsafe_pinned", issue = "125735")]
impl<T: ?Sized> fmt::Debug for UnsafePinned<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UnsafePinned").finish_non_exhaustive()
    }
}

#[unstable(feature = "coerce_unsized", issue = "18598")]
// #[unstable(feature = "unsafe_pinned", issue = "125735")]
impl<T: CoerceUnsized<U>, U> CoerceUnsized<UnsafePinned<U>> for UnsafePinned<T> {}

// Allow types that wrap `UnsafePinned` to also implement `DispatchFromDyn`
// and become dyn-compatible method receivers.
// Note that currently `UnsafePinned` itself cannot be a method receiver
// because it does not implement Deref.
// In other words:
// `self: UnsafePinned<&Self>` won't work
// `self: UnsafePinned<Self>` becomes possible
// FIXME(unsafe_pinned) this logic is copied from UnsafeCell, is it still sound?
#[unstable(feature = "dispatch_from_dyn", issue = "none")]
// #[unstable(feature = "unsafe_pinned", issue = "125735")]
impl<T: DispatchFromDyn<U>, U> DispatchFromDyn<UnsafePinned<U>> for UnsafePinned<T> {}
