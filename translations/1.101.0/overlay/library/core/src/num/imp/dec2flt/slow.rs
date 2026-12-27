//! 慢速的后备算法，用于 Eisel-Lemire 算法无法完成舍入的情况。

use dec2flt::common::BiasedFp;
use dec2flt::decimal_seq::{DecimalSeq, parse_decimal_seq};

use crate::num::imp::{Float, dec2flt};

/// 解析一个浮点数的有效数字和带偏移的二进制指数。
///
/// 这是一个后备算法，它用大整数来表示
/// 这个浮点数，所以比那些更快的
/// 近似算法慢得多。不过，它总能确定该如何把
/// 有效数字舍入到最近的机器浮点数，让我们
/// 能处理接近正中间的情况。
///
/// 接近正中间（near half-way）的情况，就是处在两个相邻机器浮点数正中间的情况。
/// 例如，浮点数 `16777217.0` 的二进制表示是
/// `100000000000000000000000 1`。把它舍入成单精度浮点数时，
/// 末尾的 `1` 会被截掉。使用“就近舍入、平局取偶”（round-nearest, tie-even）时，任何
/// 大于 `16777217.0` 的值都必须向上舍入到 `16777218.0`，而
/// 任何小于或等于 `16777217.0` 的值都必须向下舍入
/// 到 `16777216.0`。因此，这些接近正中间的转换可能需要
/// 很多位数字，才能没有歧义地确定该怎么舍入。
///
/// 这里描述的算法基于《Processing Long Numbers Quickly》（快速处理长数字）一文，
/// 可以在这里读到：<https://arxiv.org/pdf/2101.11408.pdf#section.11>。
pub(crate) fn parse_long_mantissa<F: Float>(s: &[u8]) -> BiasedFp {
    const MAX_SHIFT: usize = 60;
    const NUM_POWERS: usize = 19;
    const POWERS: [u8; 19] =
        [0, 3, 6, 9, 13, 16, 19, 23, 26, 29, 33, 36, 39, 43, 46, 49, 53, 56, 59];

    let get_shift = |n| {
        if n < NUM_POWERS { POWERS[n] as usize } else { MAX_SHIFT }
    };

    let fp_zero = BiasedFp::zero_pow2(0);
    let fp_inf = BiasedFp::zero_pow2(F::INFINITE_POWER);

    let mut d = parse_decimal_seq(s);

    // Short-circuit if the value can only be a literal 0 or infinity.
    if d.num_digits == 0 || d.decimal_point < -324 {
        return fp_zero;
    } else if d.decimal_point >= 310 {
        return fp_inf;
    }
    let mut exp2 = 0_i32;
    // Shift right toward (1/2 ... 1].
    while d.decimal_point > 0 {
        let n = d.decimal_point as usize;
        let shift = get_shift(n);
        d.right_shift(shift);
        if d.decimal_point < -DecimalSeq::DECIMAL_POINT_RANGE {
            return fp_zero;
        }
        exp2 += shift as i32;
    }
    // Shift left toward (1/2 ... 1].
    while d.decimal_point <= 0 {
        let shift = if d.decimal_point == 0 {
            match d.digits[0] {
                digit if digit >= 5 => break,
                0 | 1 => 2,
                _ => 1,
            }
        } else {
            get_shift((-d.decimal_point) as _)
        };
        d.left_shift(shift);
        if d.decimal_point > DecimalSeq::DECIMAL_POINT_RANGE {
            return fp_inf;
        }
        exp2 -= shift as i32;
    }
    // We are now in the range [1/2 ... 1] but the binary format uses [1 ... 2].
    exp2 -= 1;
    while F::EXP_MIN > exp2 {
        let mut n = (F::EXP_MIN - exp2) as usize;
        if n > MAX_SHIFT {
            n = MAX_SHIFT;
        }
        d.right_shift(n);
        exp2 += n as i32;
    }
    if (exp2 - F::EXP_MIN + 1) >= F::INFINITE_POWER {
        return fp_inf;
    }
    // Shift the decimal to the hidden bit, and then round the value
    // to get the high mantissa+1 bits.
    d.left_shift(F::SIG_BITS as usize + 1);
    let mut mantissa = d.round();
    if mantissa >= (1_u64 << (F::SIG_BITS + 1)) {
        // Rounding up overflowed to the carry bit, need to
        // shift back to the hidden bit.
        d.right_shift(1);
        exp2 += 1;
        mantissa = d.round();
        if (exp2 - F::EXP_MIN + 1) >= F::INFINITE_POWER {
            return fp_inf;
        }
    }
    let mut power2 = exp2 - F::EXP_MIN + 1;
    if mantissa < (1_u64 << F::SIG_BITS) {
        power2 -= 1;
    }
    // Zero out all the bits above the explicit mantissa bits.
    mantissa &= (1_u64 << F::SIG_BITS) - 1;
    BiasedFp { m: mantissa, p_biased: power2 }
}
