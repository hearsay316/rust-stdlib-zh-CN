use crate::mem::MaybeUninit;

/// 这个 trait（规定类型需要具备哪些能力的约定）用来说明：实现它的整数写成十进制最多有多少位数字。
#[unstable(feature = "fmt_internals", issue = "none")]
pub trait NumBufferTrait {
    /// 用来初始化 `NumberBuffer` 值。
    #[unstable(feature = "fmt_internals", issue = "none")]
    const DEFAULT: Self::Buf;
    /// 实际使用的底层类型。
    #[unstable(feature = "fmt_internals", issue = "none")]
    type Buf: AsRef<[MaybeUninit<u8>]> + AsMut<[MaybeUninit<u8>]>;
}

macro_rules! impl_NumBufferTrait {
    ($($signed:ident, $unsigned:ident,)*) => {
        $(
            #[stable(feature = "int_format_into", since = "1.98.0")]
            impl NumBufferTrait for $signed {
                // `+ 2` and not `+ 1` to include the `-` character.
                const DEFAULT: Self::Buf = [MaybeUninit::<u8>::uninit(); $signed::MAX.ilog10() as usize + 2];
                type Buf = [MaybeUninit<u8>; $signed::MAX.ilog10() as usize + 2];
            }
            #[stable(feature = "int_format_into", since = "1.98.0")]
            impl NumBufferTrait for $unsigned {
                const DEFAULT: Self::Buf = [MaybeUninit::<u8>::uninit(); $unsigned::MAX.ilog10() as usize + 1];
                type Buf = [MaybeUninit<u8>; $unsigned::MAX.ilog10() as usize + 1];
            }
        )*
    }
}

impl_NumBufferTrait! {
    i8, u8,
    i16, u16,
    i32, u32,
    i64, u64,
    isize, usize,
    i128, u128,
}

/// 一块内存，用来配合 [`T::format_into()`][u8::format_into] 把数字格式化（转成文字）。
///
/// 这个类型是一块足够大的内存，放得下一个数字可能有的最长的十进制字符串表示，
/// 这个数字的类型是 `T`。
/// 它只能通过调用 `format_into()` 来使用；没有别的办法访问它里面的内容。
/// 它的用途是让数字格式化不必用到动态派发（运行时才决定调用哪段代码），也就是不涉及
/// [`fmt`] 系统；如果程序在别处并没有用到 [`fmt`]，这样做可能更高效。
///
/// [`fmt`]: crate::fmt
///
/// # <a id="examples"></a>示例
///
/// ```
/// use core::fmt::NumBuffer;
///
/// let mut buf = NumBuffer::new();
/// let n1 = 1972u32;
/// assert_eq!(n1.format_into(&mut buf), "1972");
///
/// // Formatting a negative integer includes the sign.
/// let mut buf = NumBuffer::new();
/// let n2 = -1972i32;
/// assert_eq!(n2.format_into(&mut buf), "-1972");
/// ```
#[stable(feature = "int_format_into", since = "1.98.0")]
pub struct NumBuffer<T: NumBufferTrait> {
    pub(crate) buf: T::Buf,
    phantom: core::marker::PhantomData<T>,
}

#[stable(feature = "int_format_into", since = "1.98.0")]
impl<T: NumBufferTrait> core::fmt::Debug for NumBuffer<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("NumBuffer").finish()
    }
}

#[stable(feature = "int_format_into", since = "1.98.0")]
impl<T: NumBufferTrait> NumBuffer<T> {
    /// 初始化内部缓冲区（一块临时存放数据的内存）。
    #[stable(feature = "int_format_into", since = "1.98.0")]
    #[rustc_const_stable(feature = "int_format_into", since = "1.98.0")]
    pub const fn new() -> Self {
        NumBuffer { buf: T::DEFAULT, phantom: core::marker::PhantomData }
    }
}

#[stable(feature = "num_buffer_default", since = "1.101.0")]
impl<T: NumBufferTrait> Default for NumBuffer<T> {
    fn default() -> Self {
        Self::new()
    }
}
