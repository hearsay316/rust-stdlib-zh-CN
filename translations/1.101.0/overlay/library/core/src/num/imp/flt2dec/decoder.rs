//! 把一个浮点数值解码成各个组成部分和误差范围。

use crate::num::FpCategory;
use crate::num::imp::FloatExt;

/// 解码后的无符号有限值，它满足：
///
/// - 原来的值等于 `mant * 2^exp`。
///
/// - 从 `(mant - minus) * 2^exp` 到 `(mant + plus) * 2^exp` 之间的任何数都会
///   舍入成原来的值。只有当
///   `inclusive` 为 `true` 时，这个范围才是两端都包含的。
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Decoded {
    /// 缩放后的尾数。
    pub mant: u64,
    /// 下方（较小一侧）的误差范围。
    pub minus: u64,
    /// 上方（较大一侧）的误差范围。
    pub plus: u64,
    /// 共用的以 2 为底的指数。
    pub exp: i16,
    /// 当误差范围包含端点时为 true。
    ///
    /// 在 IEEE 754 中，当原来的尾数是偶数时，它为 true。
    pub inclusive: bool,
}

/// 解码后的无符号值。
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FullDecoded {
    /// 非数（NaN，即“不是数”的值）。
    Nan,
    /// 无穷大，可以是正的也可以是负的。
    Infinite,
    /// 零，可以是正的也可以是负的。
    Zero,
    /// 有限数，并带有进一步解码得到的各个字段。
    Finite(Decoded),
}

/// 一种可以被 `decode`（解码）的浮点数类型。
pub trait DecodableFloat: FloatExt + Copy {
    /// 最小的正规格化值（“规格化”指按标准形式存储，最高位为 1）。
    fn min_pos_norm_value() -> Self;
}

#[cfg(target_has_reliable_f16)]
impl DecodableFloat for f16 {
    fn min_pos_norm_value() -> Self {
        f16::MIN_POSITIVE
    }
}

impl DecodableFloat for f32 {
    fn min_pos_norm_value() -> Self {
        f32::MIN_POSITIVE
    }
}

impl DecodableFloat for f64 {
    fn min_pos_norm_value() -> Self {
        f64::MIN_POSITIVE
    }
}

/// 返回符号（负数时为 true）以及一个 `FullDecoded` 值，
/// 它们由给定的浮点数得来。
pub fn decode<T: DecodableFloat>(v: T) -> (/*negative?*/ bool, FullDecoded) {
    let (mant, exp, sign) = v.integer_decode();
    let even = (mant & 1) == 0;
    let decoded = match v.classify() {
        FpCategory::Nan => FullDecoded::Nan,
        FpCategory::Infinite => FullDecoded::Infinite,
        FpCategory::Zero => FullDecoded::Zero,
        FpCategory::Subnormal => {
            // neighbors: (mant - 2, exp) -- (mant, exp) -- (mant + 2, exp)
            // Float::integer_decode always preserves the exponent,
            // so the mantissa is scaled for subnormals.
            FullDecoded::Finite(Decoded { mant, minus: 1, plus: 1, exp, inclusive: even })
        }
        FpCategory::Normal => {
            let minnorm = <T as DecodableFloat>::min_pos_norm_value().integer_decode();
            if mant == minnorm.0 {
                // neighbors: (maxmant, exp - 1) -- (minnormmant, exp) -- (minnormmant + 1, exp)
                // where maxmant = minnormmant * 2 - 1
                FullDecoded::Finite(Decoded {
                    mant: mant << 2,
                    minus: 1,
                    plus: 2,
                    exp: exp - 2,
                    inclusive: even,
                })
            } else {
                // neighbors: (mant - 1, exp) -- (mant, exp) -- (mant + 1, exp)
                FullDecoded::Finite(Decoded {
                    mant: mant << 1,
                    minus: 1,
                    plus: 1,
                    exp: exp - 1,
                    inclusive: even,
                })
            }
        }
    };
    (sign < 0, decoded)
}
