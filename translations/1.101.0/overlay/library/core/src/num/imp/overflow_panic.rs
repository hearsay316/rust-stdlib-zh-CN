//! 用来在溢出时触发 panic（让程序带着错误信息中止运行）的函数。
//!
//! 尤其是整数的 `strict_` 系列方法会用到它们。

#[cold]
#[track_caller]
pub(in crate::num) const fn add() -> ! {
    panic!("attempt to add with overflow")
}

#[cold]
#[track_caller]
pub(in crate::num) const fn sub() -> ! {
    panic!("attempt to subtract with overflow")
}

#[cold]
#[track_caller]
pub(in crate::num) const fn mul() -> ! {
    panic!("attempt to multiply with overflow")
}

#[cold]
#[track_caller]
pub(in crate::num) const fn rem() -> ! {
    panic!("attempt to calculate the remainder with overflow")
}

#[cold]
#[track_caller]
pub(in crate::num) const fn neg() -> ! {
    panic!("attempt to negate with overflow")
}

#[cold]
#[track_caller]
pub(in crate::num) const fn shr() -> ! {
    panic!("attempt to shift right with overflow")
}

#[cold]
#[track_caller]
pub(in crate::num) const fn shl() -> ! {
    panic!("attempt to shift left with overflow")
}

#[cold]
#[track_caller]
pub(in crate::num) const fn pow() -> ! {
    panic!("attempt to exponentiate with overflow")
}

#[cold]
#[track_caller]
pub(crate) const fn cast_integer() -> ! {
    panic!("attempt to cast integer with overflow")
}
