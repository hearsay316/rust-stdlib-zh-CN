//! 16 位脑浮点类型（一种只占 16 位、却能表示很大数值范围的浮点格式）。

#![unstable(feature = "f16b", issue = "160630")]

use crate::{fmt, mem};

/// 一个 16 位脑浮点数。
///
/// 这个类型用 bfloat16 编码来存储数值。它特意只提供这几种操作：
/// 按原始位构造（直接用一串二进制位拼出数值）、比较、格式化，以及无损
/// 拓宽（转成位数更多的类型而不丢失信息）为 [`f32`]。
///
/// 16 位脑浮点（bfloat16）的目标是保住 32 位浮点数的动态范围
/// （能表示的数从最小到最大跨越的范围），同时只用一半的存储空间。它的做法是
/// 指数（表示 2 的几次方）用 8 位，和 `f32` 一样，但尾数（有效数字那部分）只
/// 用 7 位。更多信息请见 [维基百科上关于 bfloat16 的条目][wikipedia]，
/// 那里讲得更详细。
///
/// [wikipedia]: https://en.wikipedia.org/wiki/Bfloat16_floating-point_format
#[lang = "f16b"]
#[doc(alias = "bf16")] // what hardware often names it
#[doc(alias = "bfloat")] // LLVM's name
#[doc(alias = "bfloat16")] // Wikipedia's name
#[doc(alias = "bfloat16_t")] // The C++ `stdfloat` name
#[allow(non_camel_case_types)]
#[repr(transparent)]
#[unstable(feature = "f16b", issue = "160630")]
pub struct f16b(u16);

#[doc(test(attr(
    feature(cfg_target_has_reliable_f16b),
    allow(internal_features, unused_features)
)))]
impl f16b {
    /// 这个浮点类型的大小（以二进制位计）。
    #[unstable(feature = "f16b", issue = "160630")]
    pub const BITS: u32 = 16;

    /// `f16b` 内部表示所用的基数（radix，也叫“底数”，即逢几进一）。
    #[unstable(feature = "f16b", issue = "160630")]
    pub const RADIX: u32 = 2;

    /// 比可能取到的最大指数（以 2 为底的幂的指数）大 1，这里要求
    /// 尾数（significand）限制在 1 ≤ x < 2 之间（即 IEEE 的定义）。
    ///
    /// 这正好对应可能取到的最大指数（以 2 为底的幂的指数）本身，这里要求
    /// 尾数限制在 0.5 ≤ x < 1 之间（即 C 语言的定义）。
    /// 换句话说，这个类型能表示的所有数都
    /// 严格小于 2<sup><i>MAX_EXP</i></sup>。
    #[unstable(feature = "f16b", issue = "160630")]
    pub const MAX_EXP: i32 = 128;

    /// 比*正规*数（normal，按完整精度存储的普通浮点数）可能取到的最小指数（以 2 为底的幂的指数）大 1，这里要求
    /// 尾数限制在 1 ≤ x < 2 之间（即 IEEE 的定义）。
    ///
    /// 这正好对应*正规*数可能取到的最小指数（以 2 为底的幂的指数）本身，这里要求
    /// 尾数限制在 0.5 ≤ x < 1 之间（即 C 语言的定义）。
    /// 换句话说，这个类型能表示的所有正规数都
    /// 大于或等于 0.5&nbsp;×&nbsp;2<sup><i>MIN_EXP</i></sup>。
    #[unstable(feature = "f16b", issue = "160630")]
    pub const MIN_EXP: i32 = -125;

    /// 使 10<sup><i>x</i></sup> 成为正规数的最小 <i>x</i>。
    ///
    /// 等于 ceil(log<sub>10</sub>&nbsp;[`MIN_POSITIVE`])。
    ///
    /// [`MIN_POSITIVE`]: f16b::MIN_POSITIVE
    #[unstable(feature = "f16b", issue = "160630")]
    pub const MIN_10_EXP: i32 = -37;

    /// 使 10<sup><i>x</i></sup> 成为正规数的最大 <i>x</i>。
    ///
    /// 等于 floor(log<sub>10</sub>&nbsp;[`MAX`])。
    ///
    /// [`MAX`]: f16b::MAX
    #[unstable(feature = "f16b", issue = "160630")]
    pub const MAX_10_EXP: i32 = 38;

    /// 二进制下的有效位数。
    ///
    /// 注意，在按二进制位存储的表示中，尾数（也就是上面说的有效数字）的位数要比这个数
    /// 小 1，因为开头的那个 1 没有明确地存下来。
    #[unstable(feature = "f16b", issue = "160630")]
    pub const MANTISSA_DIGITS: u32 = 8;

    /// 最小的有限 `f16b` 值。
    ///
    /// 等于 &minus;[`MAX`]。
    ///
    /// [`MAX`]: f16b::MAX
    #[unstable(feature = "f16b", issue = "160630")]
    pub const MIN: f16b = f16b::from_bits(0xff7f);

    /// 最小的正 `f16b` 正规数（normal，按完整精度存储的普通浮点数）。
    #[unstable(feature = "f16b", issue = "160630")]
    pub const MIN_POSITIVE: f16b = f16b::from_bits(0x0080);

    /// 最大的有限 `f16b` 值。
    ///
    /// 等于
    /// (1&nbsp;&minus;&nbsp;2<sup>&minus;[`MANTISSA_DIGITS`]</sup>)&nbsp;2<sup>[`MAX_EXP`]</sup>.
    ///
    /// [`MANTISSA_DIGITS`]: f16b::MANTISSA_DIGITS
    /// [`MAX_EXP`]: f16b::MAX_EXP
    #[unstable(feature = "f16b", issue = "160630")]
    pub const MAX: f16b = f16b::from_bits(0x7f7f);

    /// `f16b` 的[机器 epsilon（machine epsilon）][Machine epsilon]值。
    ///
    /// 它是 `1.0` 与下一个比它大、且能被表示出来的数之间的差。
    ///
    /// 等于 2<sup>1&nbsp;&minus;&nbsp;[`MANTISSA_DIGITS`]</sup>。
    ///
    /// [Machine epsilon]: https://en.wikipedia.org/wiki/Machine_epsilon
    /// [`MANTISSA_DIGITS`]: f16b::MANTISSA_DIGITS
    #[unstable(feature = "f16b", issue = "160630")]
    pub const EPSILON: f16b = f16b::from_bits(0x3c00);

    /// 无穷大（∞）。
    #[unstable(feature = "f16b", issue = "160630")]
    pub const INFINITY: f16b = f16b::from_bits(0x7f80);

    /// 负无穷大（-∞）。
    #[unstable(feature = "f16b", issue = "160630")]
    pub const NEG_INFINITY: f16b = f16b::from_bits(0xff80);

    /// 非数字（NaN，Not a Number，表示“不是有效数字”的特殊值）。
    ///
    /// 请注意，IEEE 754 并没有只定义一个 NaN 值；许许多多种位模式（二进制位的排列方式）都
    /// 算作 NaN。此外，这个标准还区分“信号”（signaling）NaN 和
    /// “静默”（quiet）NaN，并且允许查看它的“载荷”（payload，也就是位模式里没有规定用途的那些位）
    /// 以及它的符号。更多信息请见 [NaN 位模式的规范](f32#nan-bit-patterns)，
    /// 那里讲得更详细。
    ///
    /// 这个常量保证是一个静默 NaN（在遵循 Rust 下面这条假设的目标平台上：
    /// 静默/信号（quiet/signaling）位为 1 就表示静默 NaN）。除此之外，这里选用的
    /// 具体位模式没有任何保证：载荷和符号都是任意的。
    /// 具体的位模式在不同的 Rust 版本和目标平台上都可能发生变化。
    #[unstable(feature = "f16b", issue = "160630")]
    pub const NAN: f16b = f16b::from_bits(0x7fc0);

    /// 用来编码 [`f16b`] 的符号的那一个二进制位的掩码（mask，用来挑出特定二进制位的数）。
    ///
    /// 符号为负时，这一位被置为 1；符号为
    /// 正时，这一位为 0。
    #[unstable(feature = "f16b", issue = "160630")]
    pub const SIGN_MASK: u16 = 0x8000;

    /// 用来编码 [`f16b`] 的指数的那几个二进制位的掩码。
    ///
    /// 注意，指数存的是带偏置的值（也就是真实指数加上一个固定数之后的结果），`f16b` 的偏置是 127。
    #[unstable(feature = "f16b", issue = "160630")]
    pub const EXPONENT_MASK: u16 = 0x7f80;

    /// 用来编码 [`f16b`] 的尾数的那几个二进制位的掩码。
    #[unstable(feature = "f16b", issue = "160630")]
    pub const MANTISSA_MASK: u16 = 0x007f;

    /// 把 `u16` 按位重解释（直接把内存里的二进制位当作另一种类型来看，不做数值转换）为本类型。
    ///
    /// 目前在所有平台上，这都与 `transmute::<u16, f16b>(v)` 完全相同。
    /// 事实证明，这个操作的可移植性非常好，原因有两个：
    ///
    /// * 在所有受支持的平台上，浮点数和整数的字节序（endianness，多字节数据里各个字节排列的先后顺序）都相同。
    /// * IEEE 754 非常精确地规定了浮点数的位布局（各个二进制位怎样排列）。
    ///
    /// 不过有一点要注意：在 2008 版的 IEEE 754 之前，
    /// NaN 的信号位（signaling bit）该怎么解释，其实并没有规定。大多数平台
    /// （尤其是 x86 和 ARM）选择了后来最终在 2008 年
    /// 被定为标准的那种解释，但有些平台没有这样做（尤其是 MIPS）。结果是，
    /// MIPS 上的信号 NaN（signaling NaN）在 x86 上全都是静默 NaN（quiet NaN），反过来也一样。
    ///
    /// 与其设法让“是不是信号 NaN”这一性质在各个平台上都保持不变，这个
    /// 实现更愿意原样保留每一个二进制位。这意味着，
    /// NaN 里编码的任何载荷（payload）都会被保留，即使这个方法的结果
    /// 通过网络从一台 x86 机器发到了 MIPS 机器上。
    ///
    /// 如果这个方法的结果只由生成它的同一种
    /// 处理器架构（architecture，这里指 CPU 的类型）来处理，那就没有可移植性（换到别的平台上还能不能正常工作）方面的问题。
    ///
    /// 如果输入不是 NaN，那就没有可移植性方面的问题。
    ///
    /// 如果你不关心“是不是信号 NaN”（很可能你并不关心），那就没有
    /// 可移植性方面的问题。
    ///
    /// 注意，这个函数和 `as` 转换不一样：后者试图
    /// 保留的是*数值*，而不是二进制位。
    ///
    /// ```no_run
    /// #![feature(f16b)]
    /// # #[cfg(target_has_reliable_f16b)] {
    /// use core::num::f16b;
    ///
    /// let v = f16b::from_bits(0x4148);
    /// assert_eq!(f32::from(v), 12.5);
    /// # }
    /// ```
    #[inline]
    #[must_use]
    #[unstable(feature = "f16b", issue = "160630")]
    pub const fn from_bits(bits: u16) -> Self {
        // SAFETY: `f16b` and `u16` have the same size, and every bit pattern is valid.
        unsafe { mem::transmute(bits) }
    }

    /// 按位重解释（直接把内存里的二进制位当作另一种类型来看，不做数值转换）为 `u16`。
    ///
    /// 目前在所有平台上，这都与 `transmute::<f16b, u16>(self)` 完全相同。
    ///
    /// 关于这个操作的可移植性（换到别的平台上还能不能正常工作）有一些讨论，请参见 [`from_bits`](#method.from_bits)；
    /// 其实这方面几乎没有任何问题。
    ///
    /// 注意，这个函数和 `as` 转换不一样：后者试图
    /// 保留的是*数值*，而不是二进制位。
    ///
    /// ```no_run
    /// #![feature(f16b)]
    /// # #[cfg(target_has_reliable_f16b)] {
    /// use core::num::f16b;
    ///
    /// assert_eq!(f16b::from_bits(0x4148).to_bits(), 0x4148);
    /// # }
    /// ```
    #[inline]
    #[unstable(feature = "f16b", issue = "160630")]
    #[must_use = "this returns the result of the operation, without modifying the original"]
    pub const fn to_bits(self) -> u16 {
        // SAFETY: `f16b` and `u16` have the same size, and every bit pattern is valid.
        unsafe { mem::transmute(self) }
    }
}

// FIXME(f16b) - This should be a `#[rustc_intrinsic]` using LLVM's `fpext`
// with this implementation constituting the fallback.
#[inline]
const fn widen(value: f16b) -> f32 {
    f32::from_bits((value.to_bits() as u32) << 16)
}

#[unstable(feature = "f16b", issue = "160630")]
impl Copy for f16b {}

#[unstable(feature = "f16b", issue = "160630")]
impl Clone for f16b {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

#[unstable(feature = "f16b", issue = "160630")]
impl Default for f16b {
    #[inline]
    fn default() -> Self {
        Self::from_bits(0)
    }
}

#[unstable(feature = "f16b", issue = "160630")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl PartialEq for f16b {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        widen(*self).eq(&widen(*other))
    }
}

#[unstable(feature = "f16b", issue = "160630")]
impl PartialOrd for f16b {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<crate::cmp::Ordering> {
        widen(*self).partial_cmp(&widen(*other))
    }
}

#[unstable(feature = "f16b", issue = "160630")]
impl From<f16b> for f32 {
    #[inline]
    fn from(value: f16b) -> Self {
        widen(value)
    }
}

#[unstable(feature = "f16b", issue = "160630")]
impl fmt::Debug for f16b {
    #[inline]
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&widen(*self), formatter)
    }
}

#[cfg(not(no_fp_fmt_parse))]
#[unstable(feature = "f16b", issue = "160630")]
impl fmt::LowerExp for f16b {
    #[inline]
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::LowerExp::fmt(&widen(*self), formatter)
    }
}

#[cfg(not(no_fp_fmt_parse))]
#[unstable(feature = "f16b", issue = "160630")]
impl fmt::UpperExp for f16b {
    #[inline]
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::UpperExp::fmt(&widen(*self), formatter)
    }
}
