//! 扩展精度的“软浮点”（soft float，即用软件而不是硬件来算的浮点数），仅供内部使用。

// This module is only for dec2flt and flt2dec, and only public because of coretests.
// It is not intended to ever be stabilized.
#![doc(hidden)]
#![unstable(
    feature = "core_private_diy_float",
    reason = "internal routines only exposed for testing",
    issue = "none"
)]

/// 一种自定义的 64 位浮点类型，表示 `f * 2^e`。
#[derive(Copy, Clone, Debug)]
#[doc(hidden)]
pub struct Fp {
    /// 整数形式的尾数。
    pub f: u64,
    /// 以 2 为底的指数。
    pub e: i16,
}

impl Fp {
    /// 返回自身与 `other` 的乘积，并已正确舍入。
    pub fn mul(self, other: Self) -> Self {
        let (lo, hi) = self.f.carrying_mul(other.f, 0);
        let f = hi + (lo >> 63) /* round */;
        let e = self.e + other.e + 64;
        Self { f, e }
    }

    /// 对自身做规范化（normalize），使得到的尾数至少为 `2^63`。
    pub fn normalize(self) -> Self {
        let lz = self.f.leading_zeros();
        let f = self.f << lz;
        let e = self.e - lz as i16;
        debug_assert!(f >= (1 << 63));
        Self { f, e }
    }

    /// 对自身做规范化，使它的指数变成双方共用的指数。
    /// 它只能减小指数（因此会增大尾数）。
    pub fn normalize_to(self, e: i16) -> Self {
        let edelta = self.e - e;
        assert!(edelta >= 0);
        let edelta = edelta as usize;
        assert_eq!(self.f << edelta >> edelta, self.f);
        Self { f: self.f << edelta, e }
    }
}
