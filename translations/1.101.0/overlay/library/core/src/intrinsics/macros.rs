//! 用来声明内在函数（intrinsic，由编译器直接实现的函数）的宏。

/// 声明一个对其类型是泛型（适用于多种类型）的内在函数（intrinsic），但它的后备函数体（fallback body）必须
/// 按每种类型分别编写。浮点intrinsic就需要这样做，因为它们是泛型的，但
/// 每种浮点宽度（浮点数占用的位数）可能会有不同的后备函数体。
///
/// ```ignore (illustrative)
/// intrinsic_dispatch_on_type! {
///     /// Returns the exponential of a float.
///     #[rustc_nounwind]
///     #[rustc_intrinsic]
///     pub fn expf<T: bounds::FloatPrimitive>(x: T) -> T;
///
///     f16 => { expf(x as f32) as f16 }
///     f32 => { libm::likely_available::expf(x) }
///     f64 => { libm::likely_available::exp(x) }
///     f128 => { libm::maybe_available::expf128(x) }
/// }
/// ```
macro_rules! intrinsic_dispatch_on_type {
    (
        $(#[$attr:meta])*
        $vis:vis fn $name:ident<$generic:ident: $bound:path>(
            $($arg:ident: $arg_ty:ty),* $(,)?
        ) -> $ret_ty:ty;
        $($concrete:ty => $body:block)*
    ) => {
        intrinsic_dispatch_on_type! {
            @declare [] [] $(#[$attr])*
            $vis fn $name<$generic: $bound>($($arg: $arg_ty),*) -> $ret_ty;
            $($concrete => $body)*
        }
    };

    (
        $(#[$attr:meta])*
        $vis:vis const unsafe fn $name:ident<$generic:ident: $bound:path>(
            $($arg:ident: $arg_ty:ty),* $(,)?
        ) -> $ret_ty:ty;
        $($concrete:ty => $body:block)*
    ) => {
        intrinsic_dispatch_on_type! {
            @declare [const] [unsafe] $(#[$attr])*
            $vis fn $name<$generic: $bound>($($arg: $arg_ty),*) -> $ret_ty;
            $($concrete => $body)*
        }
    };

    (
        $(#[$attr:meta])*
        $vis:vis const fn $name:ident<$generic:ident: $bound:path>(
            $($arg:ident: $arg_ty:ty),* $(,)?
        ) -> $ret_ty:ty;
        $($concrete:ty => $body:block)*
    ) => {
        intrinsic_dispatch_on_type! {
            @declare [const] [] $(#[$attr])*
            $vis fn $name<$generic: $bound>($($arg: $arg_ty),*) -> $ret_ty;
            $($concrete => $body)*
        }
    };

    (
        @declare [$($constness:tt)?] [$($safety:tt)?] $(#[$attr:meta])*
        $vis:vis fn $name:ident<$generic:ident: $bound:path>(
            $($arg:ident: $arg_ty:ty),*
        ) -> $ret_ty:ty;
        $($concrete:ty => $body:block)*
    ) => {
        mod $name {
            use super::*;

            pub trait Dispatch<$generic = Self>: $bound {
                fn dispatch($($arg: $arg_ty),*) -> $ret_ty;
            }

            intrinsic_dispatch_on_type! {
                @impls $generic, ($($arg: $arg_ty),*) -> $ret_ty,
                $($concrete => $body)*
            }
        }

        $(#[$attr])*
        $vis $($constness)? $($safety)? fn $name<$generic: $name::Dispatch>($($arg: $arg_ty),*) -> $ret_ty {
            <$generic as $name::Dispatch>::dispatch($($arg),*)
        }
    };

    (
        @impls $generic:ident, $args:tt -> $ret_ty:ty,
        $($concrete:ty => $body:block)*
    ) => {
        $(intrinsic_dispatch_on_type! { @impl $generic = $concrete, $args -> $ret_ty $body })*
    };

    (
        @impl $generic:ident = $concrete:ty,
        ($($arg:ident: $arg_ty:ty),*) -> $ret_ty:ty $body:block
    ) => {
        // We need a const block here to define a type alias for the type var ($generic),
        // because the arguments in `fn dispatch` are the ones used to define the intrinsic.
        //
        // For instance, when defining `fn exp<T: bounds::FloatPrimitive>(x: T) -> T`,
        // the definition of `dispatch` below is going to be `fn dispatch(x: T) -> T`.
        const _: () = {
            type $generic = $concrete;

            impl Dispatch<$concrete> for $concrete {
                #[inline]
                fn dispatch($($arg: $arg_ty),*) -> $ret_ty $body
            }
        };
    };
}

pub(super) use intrinsic_dispatch_on_type;
