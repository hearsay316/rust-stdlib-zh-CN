//! 自制的任意精度数（arbitrary-precision number，位数不受限制的大数，也叫 bignum）实现。
//!
//! 它的设计目的就是避免堆分配（在堆上申请内存），代价是多用栈内存。
//! 最常用的 bignum 类型（可以在 `Big32x40` 和 `Big64x20` 之间选择）最多有 32 × 40 = 1,280 个二进制位，
//! 最多占用 160 字节的栈内存。这绰绰有余，足以完成
//! 所有可能的有限 `f64` 值的往返转换（转成另一种形式再转回来而保持不变）。
//!
//! 原则上，可以准备多种 bignum 类型，分别用于不同的
//! 输入，但我们没有这样做，为的是避免代码膨胀（编译出来的代码变得又多又大）。每个 bignum 仍然会
//! 按实际用途被跟踪，所以这通常没什么影响。

// This module is only for dec2flt and flt2dec, and only public because of coretests.
// It is not intended to ever be stabilized.
#![doc(hidden)]
#![unstable(
    feature = "core_private_bignum",
    reason = "internal routines only exposed for testing",
    issue = "none"
)]
#![macro_use]

/// bignum 需要的算术运算。
pub trait FullOps: Sized {
    /// 返回 `(carry', v')`，满足 `carry' * 2^W + v' = self * other + other2 + carry`，
    /// 其中 `W` 是 `Self` 的位数。
    fn full_mul_add(self, other: Self, other2: Self, carry: Self) -> (Self /* carry */, Self);

    /// 返回 `(quo, rem)`，满足 `borrow * 2^W + self = quo * other + rem`
    /// 并且 `0 <= rem < other`，其中 `W` 是 `Self` 的位数。
    fn full_div_rem(self, other: Self, borrow: Self)
    -> (Self /* quotient */, Self /* remainder */);
}

macro_rules! impl_full_ops {
    ($($ty:ty: add($addfn:path), mul/div($bigty:ident);)*) => (
        $(
            impl FullOps for $ty {
                fn full_mul_add(self, other: $ty, other2: $ty, carry: $ty) -> ($ty, $ty) {
                    // This cannot overflow;
                    // the output is between `0` and `2^nbits * (2^nbits - 1)`.
                    let (lo, hi) = self.carrying_mul_add(other, other2, carry);
                    (hi, lo)
                }

                fn full_div_rem(self, other: $ty, borrow: $ty) -> ($ty, $ty) {
                    debug_assert!(borrow < other);
                    // This cannot overflow; the output is between `0` and `other * (2^nbits - 1)`.
                    let lhs = ((borrow as $bigty) << <$ty>::BITS) | (self as $bigty);
                    let rhs = other as $bigty;
                    ((lhs / rhs) as $ty, (lhs % rhs) as $ty)
                }
            }
        )*
    )
}

impl_full_ops! {
    u8:  add(intrinsics::u8_add_with_overflow),  mul/div(u16);
    u16: add(intrinsics::u16_add_with_overflow), mul/div(u32);
    u32: add(intrinsics::u32_add_with_overflow), mul/div(u64);
    u64: add(intrinsics::u64_add_with_overflow), mul/div(u128);
}

/// 能用一个“位”（digit）表示的 5 的幂的表。具体来说，就是 {u8, u16, u32, u64} 各自能容纳的最大的
/// 那个 5 的幂，以及对应的指数。用在 `mul_pow5` 里。
const SMALL_POW5: [(u64, usize); 4] =
    [(125, 3), (15625, 6), (1_220_703_125, 13), (7_450_580_596_923_828_125, 27)];

macro_rules! define_bignum {
    ($name:ident: type=$ty:ty, n=$n:expr) => {
        /// 在栈上分配的任意精度（有一定上限）整数。
        ///
        /// 它背后是一个固定大小的数组，数组的元素是指定类型（叫作“位”，digit）。
        /// 虽然这个数组不算很大（通常是几百字节），
        /// 但不加考虑地复制它，可能会让性能下降。
        /// 所以这个类型故意没有实现 `Copy`。
        ///
        /// bignum 的所有运算在发生溢出时都会 panic（程序报错并中止）。
        /// 调用方要负责选用足够大的 bignum 类型。
        pub struct $name {
            /// 正在使用的最高“位”的下标（offset）再加 1。
            /// 这个值不会减小，所以要注意计算的顺序。
            /// `base[size..]` 应当全为零。
            size: usize,
            /// 各个“位”（digit）。`[a, b, c, ...]` 表示 `a + b*2^W + c*2^(2W) + ...`
            /// 其中 `W` 是 digit 类型（“位”的类型）所含的二进制位数。
            base: [$ty; $n],
        }

        impl $name {
            /// 用一个“位”（digit）构造一个 bignum。
            pub fn from_small(v: $ty) -> $name {
                let mut base = [0; $n];
                base[0] = v;
                $name { size: 1, base }
            }

            /// 用一个 `u64` 值构造一个 bignum。
            pub fn from_u64(mut v: u64) -> $name {
                let mut base = [0; $n];
                let mut sz = 0;
                while v > 0 {
                    base[sz] = v as $ty;
                    v = v.unbounded_shr(<$ty>::BITS);
                    sz += 1;
                }
                $name { size: sz, base }
            }

            /// 以切片 `[a, b, c, ...]` 的形式返回内部的各个“位”，这个切片表示的数值为
            /// `a + b * 2^W + c * 2^(2W) + ...`，其中 `W` 是 digit 类型（“位”的类型）
            /// 所含的二进制位数。
            pub fn digits(&self) -> &[$ty] {
                &self.base[..self.size]
            }

            /// 返回第 `i` 个二进制位，其中第 0 个二进制位是最低有效位（最靠右、权重最小的那一位）。
            /// 换句话说，就是权重为 `2^i` 的那一位。
            pub fn get_bit(&self, i: usize) -> u8 {
                let digitbits = <$ty>::BITS as usize;
                let d = i / digitbits;
                let b = i % digitbits;
                ((self.base[d] >> b) & 1) as u8
            }

            /// 如果这个 bignum 是零，就返回 `true`。
            pub fn is_zero(&self) -> bool {
                self.digits().iter().all(|&v| v == 0)
            }

            /// 返回表示这个值所需的二进制位数。注意，零
            /// 被认为需要 0 位。
            pub fn bit_length(&self) -> usize {
                let digitbits = <$ty>::BITS as usize;
                let digits = self.digits();
                // Find the most significant non-zero digit.
                let msd = digits.iter().rposition(|&x| x != 0);
                match msd {
                    Some(msd) => msd * digitbits + digits[msd].ilog2() as usize + 1,
                    // There are no non-zero digits, i.e., the number is zero.
                    _ => 0,
                }
            }

            /// 把 `other` 加到自身，并返回自身的可变引用。
            pub fn add<'a>(&'a mut self, other: &$name) -> &'a mut $name {
                use crate::{cmp, iter};

                let mut sz = cmp::max(self.size, other.size);
                let mut carry = false;
                for (a, b) in iter::zip(&mut self.base[..sz], &other.base[..sz]) {
                    let (v, c) = (*a).carrying_add(*b, carry);
                    *a = v;
                    carry = c;
                }
                if carry {
                    self.base[sz] = 1;
                    sz += 1;
                }
                self.size = sz;
                self
            }

            pub fn add_small(&mut self, other: $ty) -> &mut $name {
                let (v, mut carry) = self.base[0].carrying_add(other, false);
                self.base[0] = v;
                let mut i = 1;
                while carry {
                    let (v, c) = self.base[i].carrying_add(0, carry);
                    self.base[i] = v;
                    carry = c;
                    i += 1;
                }
                if i > self.size {
                    self.size = i;
                }
                self
            }

            /// 从自身减去 `other`，并返回自身的可变引用。
            pub fn sub<'a>(&'a mut self, other: &$name) -> &'a mut $name {
                use crate::{cmp, iter};

                let sz = cmp::max(self.size, other.size);
                let mut noborrow = true;
                for (a, b) in iter::zip(&mut self.base[..sz], &other.base[..sz]) {
                    let (v, c) = (*a).carrying_add(!*b, noborrow);
                    *a = v;
                    noborrow = c;
                }
                assert!(noborrow);
                self.size = sz;
                self
            }

            /// 自身乘以一个“位”大小的 `other`，并返回自身的
            /// 可变引用。
            pub fn mul_small(&mut self, other: $ty) -> &mut $name {
                let mut sz = self.size;
                let mut carry = 0;
                for a in &mut self.base[..sz] {
                    let (v, c) = (*a).carrying_mul(other, carry);
                    *a = v;
                    carry = c;
                }
                if carry > 0 {
                    self.base[sz] = carry;
                    sz += 1;
                }
                self.size = sz;
                self
            }

            /// 自身乘以 `2^bits`，并返回自身的可变引用。
            pub fn mul_pow2(&mut self, bits: usize) -> &mut $name {
                let digitbits = <$ty>::BITS as usize;
                let digits = bits / digitbits;
                let bits = bits % digitbits;

                assert!(digits < $n);
                debug_assert!(self.base[$n - digits..].iter().all(|&v| v == 0));
                debug_assert!(bits == 0 || (self.base[$n - digits - 1] >> (digitbits - bits)) == 0);

                // shift by `digits * digitbits` bits
                for i in (0..self.size).rev() {
                    self.base[i + digits] = self.base[i];
                }
                for i in 0..digits {
                    self.base[i] = 0;
                }

                // shift by `bits` bits
                let mut sz = self.size + digits;
                if bits > 0 {
                    let last = sz;
                    let overflow = self.base[last - 1] >> (digitbits - bits);
                    if overflow > 0 {
                        self.base[last] = overflow;
                        sz += 1;
                    }
                    for i in (digits + 1..last).rev() {
                        self.base[i] =
                            (self.base[i] << bits) | (self.base[i - 1] >> (digitbits - bits));
                    }
                    self.base[digits] <<= bits;
                    // self.base[..digits] is zero, no need to shift
                }

                self.size = sz;
                self
            }

            /// 自身乘以 `5^e`，并返回自身的可变引用。
            pub fn mul_pow5(&mut self, mut e: usize) -> &mut $name {
                use crate::num::imp::bignum::SMALL_POW5;

                // There are exactly n trailing zeros on 2^n, and the only relevant digit sizes
                // are consecutive powers of two, so this is well suited index for the table.
                let table_index = size_of::<$ty>().trailing_zeros() as usize;
                let (small_power, small_e) = SMALL_POW5[table_index];
                let small_power = small_power as $ty;

                // Multiply with the largest single-digit power as long as possible ...
                while e >= small_e {
                    self.mul_small(small_power);
                    e -= small_e;
                }

                // ... then finish off the remainder.
                let mut rest_power = 1;
                for _ in 0..e {
                    rest_power *= 5;
                }
                self.mul_small(rest_power);

                self
            }

            /// 自身乘以一个数，这个数由 `other[0] + other[1] * 2^W +
            /// other[2] * 2^(2W) + ...` 描述（其中 `W` 是 digit 类型（用来存一个数位的整数类型）的位数）
            /// 并返回自身的可变引用。
            pub fn mul_digits<'a>(&'a mut self, other: &[$ty]) -> &'a mut $name {
                // the internal routine. works best when aa.len() <= bb.len().
                fn mul_inner(ret: &mut [$ty; $n], aa: &[$ty], bb: &[$ty]) -> usize {
                    use crate::num::imp::bignum::FullOps;

                    let mut retsz = 0;
                    for (i, &a) in aa.iter().enumerate() {
                        if a == 0 {
                            continue;
                        }
                        let mut sz = bb.len();
                        let mut carry = 0;
                        for (j, &b) in bb.iter().enumerate() {
                            let (c, v) = a.full_mul_add(b, ret[i + j], carry);
                            ret[i + j] = v;
                            carry = c;
                        }
                        if carry > 0 {
                            ret[i + sz] = carry;
                            sz += 1;
                        }
                        if retsz < i + sz {
                            retsz = i + sz;
                        }
                    }
                    retsz
                }

                let mut ret = [0; $n];
                let retsz = if self.size < other.len() {
                    mul_inner(&mut ret, &self.digits(), other)
                } else {
                    mul_inner(&mut ret, other, &self.digits())
                };
                self.base = ret;
                self.size = retsz;
                self
            }

            /// 用一个数位大小的 `other` 除自身，并返回自身的
            /// 可变引用，*以及*余数。
            pub fn div_rem_small(&mut self, other: $ty) -> (&mut $name, $ty) {
                use crate::num::imp::bignum::FullOps;

                assert!(other > 0);

                let sz = self.size;
                let mut borrow = 0;
                for a in self.base[..sz].iter_mut().rev() {
                    let (q, r) = (*a).full_div_rem(other, borrow);
                    *a = q;
                    borrow = r;
                }
                (self, borrow)
            }
        }

        impl crate::cmp::PartialEq for $name {
            fn eq(&self, other: &$name) -> bool {
                self.base[..] == other.base[..]
            }
        }

        impl crate::cmp::Eq for $name {}

        impl crate::cmp::PartialOrd for $name {
            fn partial_cmp(&self, other: &$name) -> crate::option::Option<crate::cmp::Ordering> {
                crate::option::Option::Some(self.cmp(other))
            }
        }

        impl crate::cmp::Ord for $name {
            fn cmp(&self, other: &$name) -> crate::cmp::Ordering {
                use crate::cmp::max;
                let sz = max(self.size, other.size);
                let lhs = self.base[..sz].iter().cloned().rev();
                let rhs = other.base[..sz].iter().cloned().rev();
                lhs.cmp(rhs)
            }
        }

        impl crate::clone::Clone for $name {
            fn clone(&self) -> Self {
                Self { size: self.size, base: self.base }
            }
        }

        impl crate::clone::UseCloned for $name {}

        impl crate::fmt::Debug for $name {
            fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
                let sz = if self.size < 1 { 1 } else { self.size };
                let digitlen = <$ty>::BITS as usize / 4;

                write!(f, "{:#x}", self.base[sz - 1])?;
                for &v in self.base[..sz - 1].iter().rev() {
                    write!(f, "_{:01$x}", v, digitlen)?;
                }
                crate::result::Result::Ok(())
            }
        }
    };
}

/// `Big32x40` 的数位类型
pub type Digit32 = u32;

#[cfg(any(target_pointer_width = "16", target_pointer_width = "32"))]
define_bignum!(Big32x40: type=Digit32, n=40);

/// `Big64x20` 的数位类型。
pub type Digit64 = u64;

#[cfg(target_pointer_width = "64")]
define_bignum!(Big64x20: type=Digit64, n=20);

#[cfg(any(target_pointer_width = "16", target_pointer_width = "32"))]
pub type Big = Big32x40;
#[cfg(target_pointer_width = "64")]
pub type Big = Big64x20;

#[cfg(any(target_pointer_width = "16", target_pointer_width = "32"))]
pub type Digit = Digit32;
#[cfg(target_pointer_width = "64")]
pub type Digit = Digit64;

// this one is used for testing only.
#[doc(hidden)]
pub mod tests {
    define_bignum!(Big8x3: type=u8, n=3);
}
