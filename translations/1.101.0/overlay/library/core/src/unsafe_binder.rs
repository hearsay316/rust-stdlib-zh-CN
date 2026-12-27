//! 用来把类型变成不安全绑定器（unsafe binder）再变回来的运算符。

/// 把一个不安全绑定器解包成它的底层类型。
#[allow_internal_unstable(internal_syntax)]
#[unstable(feature = "unsafe_binders", issue = "130516")]
#[diagnostic::opaque]
pub macro unwrap_binder($expr:expr $( ; $ty:ty )?) {
    k#unwrap_binder($expr $( , $ty )?)
}

/// 把一个类型包进一个不安全绑定器。
#[allow_internal_unstable(internal_syntax)]
#[unstable(feature = "unsafe_binders", issue = "130516")]
#[diagnostic::opaque]
pub macro wrap_binder($expr:expr $( ; $ty:ty )?) {
    k#wrap_binder($expr $( , $ty )?)
}
