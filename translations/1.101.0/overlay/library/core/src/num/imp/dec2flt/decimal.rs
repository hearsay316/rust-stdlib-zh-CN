//! 把浮点数表示成有效数字加指数的形式。

use dec2flt::Lemire;
use dec2flt::fpu::set_precision;

use crate::num::imp::dec2flt;

const INT_POW10: [u64; 16] = [
    1,
    10,
    100,
    1000,
    10000,
    100000,
    1000000,
    10000000,
    100000000,
    1000000000,
    10000000000,
    100000000000,
    1000000000000,
    10000000000000,
    100000000000000,
    1000000000000000,
];

/// 一种浮点数：尾数最多 64 位，指数用 `i64` 表示。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Decimal {
    pub exponent: i64,
    pub mantissa: u64,
    pub negative: bool,
    pub many_digits: bool,
}

impl Decimal {
    /// 检测能否用原生浮点数（native float，机器自带的浮点类型）准确地重建这个浮点数。
    #[inline]
    fn can_use_fast_path<F: Lemire>(&self) -> bool {
        F::MIN_EXPONENT_FAST_PATH <= self.exponent
            && self.exponent <= F::MAX_EXPONENT_DISGUISED_FAST_PATH
            && self.mantissa <= F::MAX_MANTISSA_FAST_PATH
            && !self.many_digits
    }

    /// 尝试把这个十进制数变成精确的浮点表示，用的是机器字大小（一个机器字装得下的）整数
    /// 和浮点数。
    ///
    /// 把这段逻辑单独抽成一个函数，是为了在构造
    /// Decimal 之前先尝试一下。只有当尾数和指数
    /// 都能用机器浮点数精确表示时这才行得通，因为 IEEE-754（译注：原文这里写作 IEE-754）保证
    /// 不会发生舍入。
    ///
    /// 有一个例外：那些伪装起来的快速路径（fast-path，本来能直接算出来的情况），这时可以把
    /// 10 的若干次幂从指数挪到有效数字上。
    pub fn try_fast_path<F: Lemire>(&self) -> Option<F> {
        // Here we need to work around <https://github.com/rust-lang/rust/issues/114479>.
        // The fast path crucially depends on arithmetic being rounded to the correct number of bits
        // without any intermediate rounding. On x86 (without SSE or SSE2) this requires the precision
        // of the x87 FPU stack to be changed so that it directly rounds to 64/32 bit.
        // The `set_precision` function takes care of setting the precision on architectures which
        // require setting it by changing the global state (like the control word of the x87 FPU).
        let _cw = set_precision::<F>();

        if !self.can_use_fast_path::<F>() {
            return None;
        }

        let value = if self.exponent <= F::MAX_EXPONENT_FAST_PATH {
            // normal fast path
            let value = F::from_u64(self.mantissa);
            if self.exponent < 0 {
                value / F::pow10_fast_path((-self.exponent) as _)
            } else {
                value * F::pow10_fast_path(self.exponent as _)
            }
        } else {
            // disguised fast path
            let shift = self.exponent - F::MAX_EXPONENT_FAST_PATH;
            let mantissa = self.mantissa.checked_mul(INT_POW10[shift as usize])?;
            if mantissa > F::MAX_MANTISSA_FAST_PATH {
                return None;
            }
            F::from_u64(mantissa) * F::pow10_fast_path(F::MAX_EXPONENT_FAST_PATH as _)
        };

        if self.negative { Some(-value) } else { Some(value) }
    }
}
