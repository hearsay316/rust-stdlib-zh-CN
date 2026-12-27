#![unstable(feature = "phantom_variance_markers", issue = "135806")]

use super::PhantomData;
use crate::any::type_name;
use crate::clone::TrivialClone;
use crate::cmp::Ordering;
use crate::fmt;
use crate::hash::{Hash, Hasher};

macro_rules! first_token {
    ($first:tt $($rest:tt)*) => {
        $first
    };
}

macro_rules! phantom_type {
    ($(
        $(#[$attr:meta])*
        pub struct $name:ident <$(#[$param_attr:meta])? $t:ident> ($($inner:tt)*);
    )*) => {$(
        $(#[$attr])*
        pub struct $name<$(#[$param_attr])? $t>($($inner)*) where $t: ?Sized;

        impl<T> $name<T>
            where T: ?Sized
        {
            /// 创建一个新的型变标记实例。
            pub const fn new() -> Self {
                Self(PhantomData)
            }
        }

        impl<T> self::private_items::PrivateItems for $name<T> where T: ?Sized {
            const VALUE: Self = Self::new();
        }
        impl<T> Variance for $name<T> where T: ?Sized {}

        impl<T> Default for $name<T>
            where T: ?Sized
        {
            fn default() -> Self {
                Self(PhantomData)
            }
        }

        impl<T> fmt::Debug for $name<T>
            where T: ?Sized
        {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}<{}>", stringify!($name), type_name::<T>())
            }
        }

        impl<T> Clone for $name<T>
            where T: ?Sized
        {
            fn clone(&self) -> Self {
                *self
            }
        }

        impl<T> Copy for $name<T> where T: ?Sized {}

        #[doc(hidden)]
        unsafe impl<T> TrivialClone for $name<T> where T: ?Sized {}

        impl<T> PartialEq for $name<T>
            where T: ?Sized
        {
            fn eq(&self, _: &Self) -> bool {
                true
            }
        }

        impl<T> Eq for $name<T> where T: ?Sized {}

        impl<T> PartialOrd for $name<T>
            where T: ?Sized
        {
            fn partial_cmp(&self, _: &Self) -> Option<Ordering> {
                Some(Ordering::Equal)
            }
        }

        impl<T> Ord for $name<T>
            where T: ?Sized
        {
            fn cmp(&self, _: &Self) -> Ordering {
                Ordering::Equal
            }
        }

        impl<T> Hash for $name<T>
            where T: ?Sized
        {
            fn hash<H: Hasher>(&self, _: &mut H) {}
        }
    )*};
}

macro_rules! phantom_lifetime {
    ($(
        $(#[$attr:meta])*
        pub struct $name:ident <$(#[$param_attr:meta])? $lt:lifetime> ($($inner:tt)*);
    )*) => {$(
        $(#[$attr])*
        #[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name<$(#[$param_attr])? $lt>($($inner)*);

        impl $name<'_> {
            /// 创建一个新的型变标记实例。
            pub const fn new() -> Self {
                Self(first_token!($($inner)*)(PhantomData))
            }
        }

        impl self::private_items::PrivateItems for $name<'_> {
            const VALUE: Self = Self::new();
        }
        impl Variance for $name<'_> {}

        impl fmt::Debug for $name<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}", stringify!($name))
            }
        }
    )*};
}

phantom_lifetime! {
    /// 零大小类型（ZST，不占内存的类型），用来把一个生命周期（引用能使用的时间范围）标记为协变的（covariant）。
    ///
    /// 协变的生命周期实际存活的时间，必须至少和声明的一样长。请看[参考手册][1]了解
    /// 更多信息。
    ///
    /// [1]: https://doc.rust-lang.org/stable/reference/subtyping.html#variance
    ///
    /// 注意：如果 `'a` 在别处是逆变的或不变的，那么得到的类型是不变的。
    ///
    /// ## <a id="layout-1"></a>内存布局
    ///
    /// 对所有的 `'a`，以下几点是有保证的：
    /// * `size_of::<PhantomCovariantLifetime<'a>>() == 0`
    /// * `align_of::<PhantomCovariantLifetime<'a>>() == 1`
    #[rustc_pub_transparent]
    #[repr(transparent)]
    pub struct PhantomCovariantLifetime<#[rustc_assert_variance(covariant)] 'a>(PhantomCovariant<&'a ()>);
    /// 零大小类型（ZST，不占内存的类型），用来把一个生命周期标记为逆变的（contravariant）。
    ///
    /// 逆变的生命周期实际存活的时间，至多和声明的一样长。请看[参考手册][1]了解
    /// 更多信息。
    ///
    /// [1]: https://doc.rust-lang.org/stable/reference/subtyping.html#variance
    ///
    /// 注意：如果 `'a` 在别处是协变的或不变的，那么得到的类型是不变的。
    ///
    /// ## <a id="layout-1"></a>内存布局
    ///
    /// 对所有的 `'a`，以下几点是有保证的：
    /// * `size_of::<PhantomContravariantLifetime<'a>>() == 0`
    /// * `align_of::<PhantomContravariantLifetime<'a>>() == 1`
    #[rustc_pub_transparent]
    #[repr(transparent)]
    pub struct PhantomContravariantLifetime<#[rustc_assert_variance(contravariant)] 'a>(PhantomContravariant<&'a ()>);
    /// 零大小类型（ZST，不占内存的类型），用来把一个生命周期标记为不变的（invariant）。
    ///
    /// 不变的生命周期实际存活的时间必须正好是声明的长度，既不能更短，也不能更长。
    /// 更多信息请看[参考手册][1]。
    ///
    /// [1]: https://doc.rust-lang.org/stable/reference/subtyping.html#variance
    ///
    /// ## <a id="layout-1"></a>内存布局
    ///
    /// 对所有的 `'a`，以下几点是有保证的：
    /// * `size_of::<PhantomInvariantLifetime<'a>>() == 0`
    /// * `align_of::<PhantomInvariantLifetime<'a>>() == 1`
    #[rustc_pub_transparent]
    #[repr(transparent)]
    pub struct PhantomInvariantLifetime<#[rustc_assert_variance(invariant)] 'a>(PhantomInvariant<&'a ()>);
}

phantom_type! {
    /// 零大小类型（ZST，不占内存的类型），用来把一个类型参数标记为协变的。
    ///
    /// 用作函数返回值一部分的类型是协变的。如果这个类型 _也_
    /// 被当作参数传入，那么它就是[不变的][PhantomInvariant]。请看[参考手册][1]了解
    /// 更多信息。
    ///
    /// [1]: https://doc.rust-lang.org/stable/reference/subtyping.html#variance
    ///
    /// 注意：如果 `T` 在别处是逆变的或不变的，那么得到的类型是不变的。
    ///
    /// ## <a id="layout-1"></a>内存布局
    ///
    /// 对所有的 `T`，以下几点是有保证的：
    /// * `size_of::<PhantomCovariant<T>>() == 0`
    /// * `align_of::<PhantomCovariant<T>>() == 1`
    #[rustc_pub_transparent]
    #[repr(transparent)]
    pub struct PhantomCovariant<#[rustc_assert_variance(covariant)] T>(PhantomData<fn() -> T>);
    /// 零大小类型（ZST，不占内存的类型），用来把一个类型参数标记为逆变的。
    ///
    /// 作为参数传给函数的类型是逆变的。如果这个类型 _还_ 是函数
    /// 返回值的一部分，那么它就是[不变的][PhantomInvariant]。更多信息请看
    /// [参考手册][1]。
    ///
    /// [1]: https://doc.rust-lang.org/stable/reference/subtyping.html#variance
    ///
    /// 注意：如果 `T` 在别处是协变的或不变的，那么得到的类型是不变的。
    ///
    /// ## <a id="layout-1"></a>内存布局
    ///
    /// 对所有的 `T`，以下几点是有保证的：
    /// * `size_of::<PhantomContravariant<T>>() == 0`
    /// * `align_of::<PhantomContravariant<T>>() == 1`
    #[rustc_pub_transparent]
    #[repr(transparent)]
    pub struct PhantomContravariant<#[rustc_assert_variance(contravariant)] T>(PhantomData<fn(T)>);
    /// 零大小类型（ZST，不占内存的类型），用来把一个类型参数标记为不变的。
    ///
    /// 既被当作参数传入，*又* 被用作函数
    /// 返回值一部分的类型是不变的。更多信息请看[参考手册][1]。
    ///
    /// [1]: https://doc.rust-lang.org/stable/reference/subtyping.html#variance
    ///
    /// ## <a id="layout-1"></a>内存布局
    ///
    /// 对所有的 `T`，以下几点是有保证的：
    /// * `size_of::<PhantomInvariant<T>>() == 0`
    /// * `align_of::<PhantomInvariant<T>>() == 1`
    #[rustc_pub_transparent]
    #[repr(transparent)]
    pub struct PhantomInvariant<#[rustc_assert_variance(invariant)] T>(PhantomData<fn(T) -> T>);
}

mod private_items {
    #[unstable(feature = "std_internals", issue = "none")]
    pub trait PrivateItems {
        const VALUE: Self;
    }
}

/// 给幽灵型变类型（phantom variance types）用的标记 trait（没有任何方法，只是给类型贴个标签）。
pub trait Variance: private_items::PrivateItems + Default {}

/// 构造一个型变标记；相当于 [`Default::default`]。
///
/// 这个类型可以是下面任意一种。不过一般来说，你不需要
/// 明确写出这个类型的名字。
///
/// - [`PhantomCovariant`]
/// - [`PhantomContravariant`]
/// - [`PhantomInvariant`]
/// - [`PhantomCovariantLifetime`]
/// - [`PhantomContravariantLifetime`]
/// - [`PhantomInvariantLifetime`]
///
/// # <a id="example"></a>示例
///
/// ```rust
/// #![feature(phantom_variance_markers)]
///
/// use core::marker::{PhantomCovariant, variance};
///
/// struct BoundFn<F, P, R>
/// where
///     F: Fn(P) -> R,
/// {
///     function: F,
///     parameter: P,
///     return_value: PhantomCovariant<R>,
/// }
///
/// let bound_fn = BoundFn {
///     function: core::convert::identity,
///     parameter: 5u8,
///     return_value: variance(),
/// };
/// ```
pub const fn variance<T>() -> T
where
    T: Variance,
{
    T::VALUE
}
