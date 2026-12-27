//! 把十进制字符串转换成 IEEE 754 二进制浮点数。
//!
//! # <a id="problem-statement"></a>问题描述
//!
//! 给定一个十进制字符串，比如 `12.34e56`。这个字符串由整数部分（`12`）、
//! 小数部分（`34`）和指数部分（`56`）组成。所有部分都可以省略，省略时
//! 就按默认值（1 或 0）来理解。
//!
//! 我们要找的是离这个十进制
//! 字符串的精确值最近的那个 IEEE 754 浮点数。众所周知，很多十进制字符串用二进制表示时小数位写不完（没有有限表示），
//! 所以我们舍入到最末一位（last place）的 0.5 个单位以内（换句话说，已经尽可能精确了）。
//! 平局（ties，即某个十进制值正好落在两个相邻浮点数的正中间）的情况，用
//! “一半取偶”（half-to-even）策略来解决，这种策略也叫银行家舍入法（banker's rounding）。
//!
//! 不用说，这是相当难的：既难在实现的复杂度上，也难在
//! 它要花掉多少 CPU 周期上。
//!
//! # <a id="implementation"></a>实现
//!
//! 首先，我们不管正负号。更准确地说，我们在转换过程的
//! 一开始把它去掉，到最后再把它加回来。这在所有边界情况（edge cases，也就是那些特殊、极端的情况）下都成立，因为 IEEE
//! 浮点数关于零对称，把一个浮点数取负只是把它的第一位翻转一下。
//!
//! 然后，我们通过调整指数来去掉小数点：从概念上讲，`12.34e56` 变成
//! `1234e54`，我们用一个正整数 `f = 1234` 和一个整数 `e = 54` 来描述它。
//! 解析阶段之后的几乎所有代码用的都是 `(f, e)` 这种表示。
//!
//! 接着，我们尝试一长串特殊情况的处理办法，它们一个比一个更通用、也更花代价，用的是
//! 机器字大小的整数，以及小型的、位数固定的浮点数（先是 `f32`/`f64`，然后
//! 是一种尾数为 64 位的类型）。扩展精度算法
//! 用的是 Eisel-Lemire 算法，该算法使用 128 位（或 192 位）的
//! 表示，能又准又快地算出绝大多数
//! 浮点数。如果这些办法全都失败了，我们就只好硬着头皮，改用
//! 大十进制数表示：把数字移进合适的范围，算出
//! 高位的有效位，然后精确地舍入到最接近的表示。
//!
//! 另一个需要注意的地方是 ``RawFloat`` trait，几乎所有函数都通过它
//! 来做泛型参数化。有人可能觉得，只要先解析成 `f64`，再把结果转换成
//! `f32` 就够了。可惜现实并不是这样，而且这和是否使用
//! 二进制或者“一半取偶”舍入没有关系。
//!
//! 举个例子：设有 `d2` 和 `d4` 两种类型，分别表示保留两位小数
//! 和四位小数的十进制类型，输入取 "0.01499"。我们用 half-up 舍入（也就是通常说的四舍五入）。
//! 直接舍入到两位小数得到 `0.01`，但如果先舍入到四位小数，
//! 我们得到 `0.0150`，它再向上舍入就成了 `0.02`。同样的道理也适用于其他
//! 运算：如果你想要 0.5 ULP（最末一位的半个单位）的精度，就必须让*所有计算*都用完整精度进行，
//! 并且*恰好只舍入一次，而且在最后*，做法是把所有被截断的位一次性考虑进来。
//!
//! 这个模块和它的子模块主要实现的是下面这篇文章里描述的算法：
//! 《Number Parsing at a Gigabyte per Second》（《每秒解析 1 GB 的数字》），在网上可以读到：
//! <https://arxiv.org/abs/2101.11408>。
//!
//! # <a id="other"></a>其他
//!
//! 这个转换*永远*不应该 panic（程序出错并中断运行）。代码里有断言和显式写出的 panic，
//! 但它们永远不应该被触发，只是用作内部的合理性检查。任何 panic 都
//! 应当被当成 bug（程序缺陷）。
//!
//! 这里有单元测试，但它们在保证正确性方面少得可怜，只覆盖了
//! 一小部分可能出现的错误。范围广得多的测试放在目录
//! `src/tools/test-float-parse` 里，是一个 Rust 程序。
//!
//! 关于整数溢出的说明：这个文件的很多地方都要拿十进制
//! 指数 `e` 来做算术运算。主要是把小数点挪来挪去：挪到第一个十进制数字之前、
//! 最后一个十进制数字之后，等等。这样做的时候一不小心就可能溢出。我们依靠
//! 解析子模块只交出足够小的指数，这里说的“足够”是指
//! “指数加上或减去十进制数字的位数之后，仍然能装进一个 64 位整数”。
//! 更大的指数也会被接受，但我们不对它们做算术运算，而是立刻把它们
//! 变成 {正,负} 的 {零,无穷大} 之一。
//!
//! # <a id="notation"></a>记号
//!
//! 这个模块使用的记号和 Lemire 的论文一样：
//!
//! - `m`：二进制尾数；总是非负的
//! - `p`：二进制指数；有符号整数
//! - `w`：十进制尾数；总是非负的
//! - `q`：十进制指数；有符号整数
//!
//! 这样，二进制浮点数就用 `m * 2^p` 表示，而 `w * 10^q` 就是它
//! 对应的十进制等价形式。

#![doc(hidden)]
#![unstable(
    feature = "dec2flt",
    reason = "internal routines only exposed for testing",
    issue = "none"
)]

use common::BiasedFp;
use lemire::compute_float;
use parse::{parse_inf_nan, parse_number};
use slow::parse_long_mantissa;

use crate::f64;
use crate::num::imp::FloatExt;
use crate::num::{FloatErrorKind, ParseFloatError};

mod common;
pub mod decimal;
pub mod decimal_seq;
mod fpu;
pub mod lemire;
pub mod parse;
mod slow;
mod table;

/// 对 `Float` 的扩展，是用 Lemire 方法做解析时所必需的。
///
/// 为什么需要它，请看父模块的文档注释。
///
/// 不打算在 `dec2flt` 模块之外使用。
#[doc(hidden)]
pub trait Lemire: FloatExt {
    /// 快速路径（fast path，指能一步直接算出结果的简便办法）情况下的最大指数，即 `⌊(SIG_BITS+1)/log2(5)⌋`
    // assuming FLT_EVAL_METHOD = 0
    const MAX_EXPONENT_FAST_PATH: i64 = {
        let log2_5 = f64::consts::LOG2_10 - 1.0;
        (Self::SIG_TOTAL_BITS as f64 / log2_5) as i64
    };

    /// 快速路径情况下的最小指数，即 `-⌊(SIG_BITS+1)/log2(5)⌋`
    const MIN_EXPONENT_FAST_PATH: i64 = -Self::MAX_EXPONENT_FAST_PATH;

    /// 伪装的快速路径（disguised fast path）情况下所能表示的最大指数。
    /// 它是 `MAX_EXPONENT_FAST_PATH + ⌊(SIG_BITS+1)/log2(10)⌋`
    const MAX_EXPONENT_DISGUISED_FAST_PATH: i64 =
        Self::MAX_EXPONENT_FAST_PATH + (Self::SIG_TOTAL_BITS as f64 / f64::consts::LOG2_10) as i64;

    /// 快速路径所允许的最大尾数（对 f64 来说是 `1 << 53`）。
    const MAX_MANTISSA_FAST_PATH: u64 = 1 << Self::SIG_TOTAL_BITS;

    /// 取一个小的 10 的幂，供快速路径做乘法时使用。
    fn pow10_fast_path(exponent: usize) -> Self;

    /// 通过 as 强制转换把整数变成浮点数。
    /// 它只在快速路径算法里被调用，因此
    /// 不会丢失精度，因为这个值总能
    /// 被精确表示，而这只有在值 <= Self::MAX_MANTISSA_FAST_PATH 时才成立。（译注：原文这里句子不完整，这里的意思是按上下文补全的）
    fn from_u64(v: u64) -> Self;
}

#[cfg(target_has_reliable_f16)]
impl Lemire for f16 {
    fn pow10_fast_path(exponent: usize) -> Self {
        #[allow(clippy::use_self)]
        const TABLE: [f16; 8] = [1e0, 1e1, 1e2, 1e3, 1e4, 0.0, 0.0, 0.];
        TABLE[exponent & 7]
    }

    #[inline]
    fn from_u64(v: u64) -> Self {
        debug_assert!(v <= Self::MAX_MANTISSA_FAST_PATH);
        v as _
    }
}

impl Lemire for f32 {
    fn pow10_fast_path(exponent: usize) -> Self {
        #[allow(clippy::use_self)]
        const TABLE: [f32; 16] =
            [1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 0., 0., 0., 0., 0.];
        TABLE[exponent & 15]
    }

    #[inline]
    fn from_u64(v: u64) -> Self {
        debug_assert!(v <= Self::MAX_MANTISSA_FAST_PATH);
        v as _
    }
}

impl Lemire for f64 {
    fn pow10_fast_path(exponent: usize) -> Self {
        const TABLE: [f64; 32] = [
            1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
            1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22, 0., 0., 0., 0., 0., 0., 0., 0., 0.,
        ];
        TABLE[exponent & 31]
    }

    #[inline]
    fn from_u64(v: u64) -> Self {
        debug_assert!(v <= Self::MAX_MANTISSA_FAST_PATH);
        v as _
    }
}

#[inline]
pub(super) fn pfe_empty() -> ParseFloatError {
    ParseFloatError { kind: FloatErrorKind::Empty }
}

// Only used in unit tests, keep public.
#[inline]
pub fn pfe_invalid() -> ParseFloatError {
    ParseFloatError { kind: FloatErrorKind::Invalid }
}

/// 把 `BiasedFp` 转换成最接近的机器浮点类型。
fn biased_fp_to_float<F: FloatExt>(x: BiasedFp) -> F {
    let mut word = x.m;
    word |= (x.p_biased as u64) << F::SIG_BITS;
    F::from_u64_bits(word)
}

/// 把十进制字符串转换成浮点数。
#[inline(always)] // Will be inlined into a function with `#[inline(never)]`, see above
pub fn dec2flt<F: Lemire>(s: &str) -> Result<F, ParseFloatError> {
    let mut s = s.as_bytes();
    let Some(&c) = s.first() else { return Err(pfe_empty()) };
    let negative = c == b'-';
    if c == b'-' || c == b'+' {
        s = &s[1..];
    }
    if s.is_empty() {
        return Err(pfe_invalid());
    }

    let mut num = match parse_number(s) {
        Some(r) => r,
        None if let Some(value) = parse_inf_nan(s, negative) => return Ok(value),
        None => return Err(pfe_invalid()),
    };
    num.negative = negative;
    if !cfg!(feature = "optimize_for_size") {
        if let Some(value) = num.try_fast_path::<F>() {
            return Ok(value);
        }
    }

    // If significant digits were truncated, then we can have rounding error
    // only if `mantissa + 1` produces a different result. We also avoid
    // redundantly using the Eisel-Lemire algorithm if it was unable to
    // correctly round on the first pass.
    let mut fp = compute_float::<F>(num.exponent, num.mantissa);
    if num.many_digits
        && fp.p_biased >= 0
        && fp != compute_float::<F>(num.exponent, num.mantissa + 1)
    {
        fp.p_biased = -1;
    }
    // Unable to correctly round the float using the Eisel-Lemire algorithm.
    // Fallback to a slower, but always correct algorithm.
    if fp.p_biased < 0 {
        fp = parse_long_mantissa::<F>(s);
    }

    let mut float = biased_fp_to_float::<F>(fp);
    if num.negative {
        float = -float;
    }
    Ok(float)
}
