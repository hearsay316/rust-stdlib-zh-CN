//! 内部实现用到的数值相关 trait（特征，规定一组类型共同具备的能力）。

#![doc(hidden)]
#![unstable(
    feature = "num_internals",
    reason = "internal routines only exposed for testing",
    issue = "none"
)]

use crate::num::FpCategory;
use crate::{f64, fmt, ops};

/// 两种类型之间用 `as` 进行的有损（可能丢失信息）转换。
pub trait CastInto<T: Copy>: Copy {
    fn cast(self) -> T;
}

/// 一组 trait，让我们能写出对整数位数通用的泛型（不限定某一种具体类型）代码。
pub trait Int:
    Sized
    + Clone
    + Copy
    + fmt::Debug
    + ops::Shr<u32, Output = Self>
    + ops::Shl<u32, Output = Self>
    + ops::BitAnd<Output = Self>
    + ops::BitOr<Output = Self>
    + PartialEq
    + CastInto<i16>
{
    const ZERO: Self;
    const ONE: Self;
}

macro_rules! int {
    ($($ty:ty),+) => {
        $(
            impl CastInto<i16> for $ty {
                fn cast(self) -> i16 {
                    self as i16
                }
            }

            impl Int for $ty {
                const ZERO: Self = 0;
                const ONE: Self = 1;
            }
        )+
    }
}

int!(u16, u32, u64);

/// 一个辅助用的 trait，免得为各种 IEEE 754（一种浮点数标准）浮点数几乎把转换代码全重写一遍。
#[doc(hidden)]
pub trait Float:
    Sized
    + ops::Div<Output = Self>
    + ops::Neg<Output = Self>
    + ops::Mul<Output = Self>
    + ops::Add<Output = Self>
    + fmt::Debug
    + PartialEq
    + PartialOrd
    + Default
    + Clone
    + Copy
{
    /// 与这个浮点数大小相同的无符号整数
    type Int: Int + Into<u64>;

    /* general constants */

    const INFINITY: Self;
    const NEG_INFINITY: Self;
    const NAN: Self;
    const NEG_NAN: Self;

    /// 浮点数的位宽（占用多少位）
    const BITS: u32;

    /// 有效数字（significand）的位数，*包括*隐藏的那一位。
    const SIG_TOTAL_BITS: u32;

    const EXP_MASK: Self::Int;
    const SIG_MASK: Self::Int;

    /// 有效数字（significand）的位数，*不包括*隐藏的那一位。
    const SIG_BITS: u32 = Self::SIG_TOTAL_BITS - 1;

    /// 指数的位数。
    const EXP_BITS: u32 = Self::BITS - Self::SIG_BITS - 1;

    /// 指数的饱和值（位模式最大时的值），也就是无穷大的
    /// 表示方式。
    ///
    /// 这个值是整体移到最右边的那个；需要移位后的值，请用 `EXP_MASK`。
    const EXP_SAT: u32 = (1 << Self::EXP_BITS) - 1;

    /// `EXP_SAT` 的有符号版本，因为我们经常要做转换。
    const INFINITE_POWER: i32 = Self::EXP_SAT as i32;

    /// 指数的偏移量（bias，存指数时加上的那个数）。这也是指数的最大值。
    const EXP_BIAS: u32 = Self::EXP_SAT >> 1;

    /// 正规数（normal，普通形式的浮点数）的指数最小值。
    const EXP_MIN: i32 = -(Self::EXP_BIAS as i32 - 1);

    /// 只有 q 为负值时才会发生舍入到偶数（round-to-even，正好在中间时取偶数那一侧），并且要求：在 64 位的情况下
    /// q ≥ −4，在 32 位的情况下
    /// q ≥ −17。
    ///
    /// 当 q ≥ 0 时，我们有 5^q ≤ 2m+1。在 64 位情况下，我们
    /// 有 5^q ≤ 2m+1 ≤ 2^54，也就是 q ≤ 23。在 32 位情况下，我们
    /// 有 5^q ≤ 2m+1 ≤ 2^25，也就是 q ≤ 10。
    ///
    /// 当 q < 0 时，我们有 w ≥ (2m+1)×5^−q。我们必须有 w < 2^64，
    /// 于是 (2m+1)×5^−q < 2^64。我们有 2m+1 > 2^53（64 位情况），
    /// 或者 2m+1 > 2^24（32 位情况）。因此，我们必须有 2^53×5^−q < 2^64
    /// （64 位），以及 2^24×5^−q < 2^64（32 位）。因此我们有 5^−q < 2^11
    /// 或者 q ≥ −4（64 位情况），以及 5^−q < 2^40 或者 q ≥ −17（32 位情况）。
    ///
    /// 由此可知，我们只需要在下面的情况下才把正好落在中间的值舍入到偶数：
    /// 也就是 q ∈ \[−4,23\]（64 位情况），或者 q∈[−17,10]
    /// （32 位情况）。在这两种情况下，5 的幂（5^|q|）
    /// 都放得进一个 64 位的字（word）里。
    const MIN_EXPONENT_ROUND_TO_EVEN: i32;
    const MAX_EXPONENT_ROUND_TO_EVEN: i32;

    /// 非无穷大的值所能有的最大十进制指数。
    ///
    /// 这是把二进制下的最大指数换算成十进制下的最大指数。这样一来，就可以对任何大于
    /// `10^LARGEST_POWER_OF_TEN` 的值走快速路径（fast path，省去完整计算的捷径），这些值会舍入成无穷大。
    const LARGEST_POWER_OF_TEN: i32 = {
        let largest_pow2 = Self::EXP_BIAS + 1;
        pow2_to_pow10(largest_pow2 as i64) as i32
    };

    /// 非零的值所能有的最小十进制指数。这样一来，就可以对任何小于
    /// `10^SMALLEST_POWER_OF_TEN` 的值走快速路径（省去完整计算的捷径），这些值会舍入成零。
    ///
    /// 最小的 10 的幂由 `⌊log10(2^-n / (2^64 - 1))⌋` 给出，其中 `n` 是
    /// 最小的 2 的幂。分母 `2^64 - 1)` 来自
    /// 中间存储格式所能表示的值的个数。我其实并不知道*为什么*
    /// 这里会牵涉到存储格式。
    ///
    /// 这些值可以用上面的公式算出来。可惜我们没法在
    /// 编译期算出它们，因为计算的中间结果超出了 `f64` 能表示的范围。
    const SMALLEST_POWER_OF_TEN: i32;

    /// 返回这个数所属的类别。
    fn classify(self) -> FpCategory;

    /// 按位转成整数表示形式（transmute，把同样的二进制位当作另一种类型来读）
    fn to_bits(self) -> Self::Int;
}

/// 这些项按理说应该放在 `Float` 上，但它们并不适用于所有浮点类型，因为它们
/// 依赖“尾数能装进一个 `u64`”这一点（而对 `f128` 来说并非如此）。
#[doc(hidden)]
pub trait FloatExt: Float {
    /// 从整数做一次原样的按位重新解释（transmute）。
    fn from_u64_bits(v: u64) -> Self;

    /// 以整数形式返回尾数、指数和符号。
    ///
    /// 它返回 `(m, p, s)`，使得 `s * m * 2^p` 就表示原来的浮点数。对于 0，
    /// 指数会是 `-(EXP_BIAS + SIG_BITS)`，也就是次正规数（subnormal）中最小的那个幂次。对于
    /// 无穷大或 NaN，指数会是 `EXP_SAT - EXP_BIAS - SIG_BITS`。
    ///
    /// 如果是次正规数，尾数会向左移一位。否则，返回的尾数
    /// 会带上显式位（explicit bit），除此之外没有移位
    ///
    /// `s` 只会是 +/-1。
    fn integer_decode(self) -> (u64, i16, i8) {
        let bits = self.to_bits();
        let sign: i8 = if bits >> (Self::BITS - 1) == Self::Int::ZERO { 1 } else { -1 };
        let mut exponent: i16 = ((bits & Self::EXP_MASK) >> Self::SIG_BITS).cast();
        let mantissa = if exponent == 0 {
            (bits & Self::SIG_MASK) << 1
        } else {
            (bits & Self::SIG_MASK) | (Self::Int::ONE << Self::SIG_BITS)
        };
        // Exponent bias + mantissa shift
        exponent -= (Self::EXP_BIAS + Self::SIG_BITS) as i16;
        (mantissa.into(), exponent, sign)
    }
}

/// 求出 `10^b = 2^a` 中的 `b`
const fn pow2_to_pow10(a: i64) -> i64 {
    let res = (a as f64) / f64::consts::LOG2_10;
    res as i64
}

#[cfg(target_has_reliable_f16)]
impl Float for f16 {
    type Int = u16;

    const INFINITY: Self = Self::INFINITY;
    const NEG_INFINITY: Self = Self::NEG_INFINITY;
    const NAN: Self = Self::NAN;
    const NEG_NAN: Self = -Self::NAN;

    const BITS: u32 = 16;
    const SIG_TOTAL_BITS: u32 = Self::MANTISSA_DIGITS;
    const EXP_MASK: Self::Int = Self::EXPONENT_MASK;
    const SIG_MASK: Self::Int = Self::MANTISSA_MASK;

    const MIN_EXPONENT_ROUND_TO_EVEN: i32 = -22;
    const MAX_EXPONENT_ROUND_TO_EVEN: i32 = 5;
    const SMALLEST_POWER_OF_TEN: i32 = -27;

    fn to_bits(self) -> Self::Int {
        self.to_bits()
    }

    fn classify(self) -> FpCategory {
        self.classify()
    }
}

#[cfg(target_has_reliable_f16)]
impl FloatExt for f16 {
    #[inline]
    fn from_u64_bits(v: u64) -> Self {
        Self::from_bits((v & 0xFFFF) as u16)
    }
}

impl Float for f32 {
    type Int = u32;

    const INFINITY: Self = f32::INFINITY;
    const NEG_INFINITY: Self = f32::NEG_INFINITY;
    const NAN: Self = f32::NAN;
    const NEG_NAN: Self = -f32::NAN;

    const BITS: u32 = 32;
    const SIG_TOTAL_BITS: u32 = Self::MANTISSA_DIGITS;
    const EXP_MASK: Self::Int = Self::EXPONENT_MASK;
    const SIG_MASK: Self::Int = Self::MANTISSA_MASK;

    const MIN_EXPONENT_ROUND_TO_EVEN: i32 = -17;
    const MAX_EXPONENT_ROUND_TO_EVEN: i32 = 10;
    const SMALLEST_POWER_OF_TEN: i32 = -65;

    fn to_bits(self) -> Self::Int {
        self.to_bits()
    }

    fn classify(self) -> FpCategory {
        self.classify()
    }
}

impl FloatExt for f32 {
    #[inline]
    fn from_u64_bits(v: u64) -> Self {
        f32::from_bits((v & 0xFFFFFFFF) as u32)
    }
}

impl Float for f64 {
    type Int = u64;

    const INFINITY: Self = Self::INFINITY;
    const NEG_INFINITY: Self = Self::NEG_INFINITY;
    const NAN: Self = Self::NAN;
    const NEG_NAN: Self = -Self::NAN;

    const BITS: u32 = 64;
    const SIG_TOTAL_BITS: u32 = Self::MANTISSA_DIGITS;
    const EXP_MASK: Self::Int = Self::EXPONENT_MASK;
    const SIG_MASK: Self::Int = Self::MANTISSA_MASK;

    const MIN_EXPONENT_ROUND_TO_EVEN: i32 = -4;
    const MAX_EXPONENT_ROUND_TO_EVEN: i32 = 23;
    const SMALLEST_POWER_OF_TEN: i32 = -342;

    fn to_bits(self) -> Self::Int {
        self.to_bits()
    }

    fn classify(self) -> FpCategory {
        self.classify()
    }
}

impl FloatExt for f64 {
    #[inline]
    fn from_u64_bits(v: u64) -> Self {
        f64::from_bits(v)
    }
}
