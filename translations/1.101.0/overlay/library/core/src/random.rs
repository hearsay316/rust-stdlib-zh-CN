//! 随机值的生成。

use crate::range::{RangeFull, RangeInclusive};

/// 一个随机性的来源。
#[unstable(feature = "random", issue = "130703")]
pub trait Rng {
    /// 用随机字节填充 `bytes`。
    ///
    /// 注意，多次调用 `fill_bytes` 并不等价于用一个更大的缓冲区调用一次 `fill_bytes`。
    /// 对于这两种情况，`Rng` 可以返回不同的字节。例如，
    /// 这允许 `Rng` 一次生成一个机器字，如果没有
    /// 需要，就把其中的一部分扔掉。
    fn fill_bytes(&mut self, bytes: &mut [u8]);
}

/// 为指向随机数生成器的可变引用实现 `Rng`，
/// 做法是把所有方法转发给被引用的生成器。
#[unstable(feature = "random", issue = "130703")]
impl<'a, R: Rng + ?Sized> Rng for &'a mut R {
    fn fill_bytes(&mut self, bytes: &mut [u8]) {
        R::fill_bytes(self, bytes);
    }
}

/// 一个 trait，表示某个类型的随机值的一种分布。
#[unstable(feature = "random", issue = "130703")]
pub trait Distribution<T> {
    /// 使用指定的随机源，从这个分布中采样一个随机值。
    fn sample(&self, source: &mut (impl Rng + ?Sized)) -> T;
}

impl<T, DT: Distribution<T>> Distribution<T> for &DT {
    fn sample(&self, source: &mut (impl Rng + ?Sized)) -> T {
        (*self).sample(source)
    }
}

impl Distribution<bool> for RangeFull {
    fn sample(&self, source: &mut (impl Rng + ?Sized)) -> bool {
        let byte: u8 = RangeFull.sample(source);
        byte & 1 == 1
    }
}

macro_rules! impl_full {
    ($t:ty) => {
        impl Distribution<$t> for RangeFull {
            fn sample(&self, source: &mut (impl Rng + ?Sized)) -> $t {
                let mut bytes = (0 as $t).to_ne_bytes();
                source.fill_bytes(&mut bytes);
                // Always use little-endian for reproducibility. Since the vast majority of code is
                // mainly or exclusively tested on LE targets, giving different PRNG results for the
                // same seed on BE targets is a serious portability hazard.
                <$t>::from_le_bytes(bytes)
            }
        }
    };
}

impl_full!(u8);
impl_full!(i8);
impl_full!(u16);
impl_full!(i16);
impl_full!(u32);
impl_full!(i32);
impl_full!(u64);
impl_full!(i64);
impl_full!(u128);
impl_full!(i128);
impl_full!(usize);
impl_full!(isize);

#[cold]
fn empty_range() -> ! {
    panic!("cannot sample from an empty distribution")
}

macro_rules! lemire_sample {
    ($name:ident($ty:ty)) => {
        // Unbiased uniform sampling of a number within the range [0, bound).
        //
        // By performing some clever modular arithmetic, this algorithm manages
        // to both reduce divisions and minimize the chance of sample rejections.
        //
        // Algorithm from:
        // spellchecker:off
        // Daniel Lemire. 2019. Fast Random Integer Generation in an Interval.
        // ACM Trans. Model. Comput. Simul. 29, 1, Article 3 (January 2019), 12 pages.
        // https://doi.org/10.1145/3230636
        // spellchecker:on
        fn $name(bound: $ty, source: &mut (impl Rng + ?Sized)) -> $ty {
            debug_assert_ne!(bound, 0);

            let sample: $ty = (..).sample(source);

            let (mut l, mut res) = sample.carrying_mul(bound, 0);
            if l < bound {
                let t = bound.wrapping_neg() % bound;
                while l < t {
                    let sample: $ty = (..).sample(source);
                    (l, res) = sample.carrying_mul(bound, 0);
                }
            }

            debug_assert!(res < bound);
            res
        }
    };
}

lemire_sample!(bounded32(u32));
lemire_sample!(bounded64(u64));
lemire_sample!(bounded128(u128));

macro_rules! impl_range {
    ($unsigned:ty, $signed:ty as $base:ty => $bounded:ident) => {
        impl Distribution<$unsigned> for RangeInclusive<$unsigned> {
            /// 在这个范围内选一个随机数。
            ///
            /// 每一种可能的结果值出现的可能性都相同。换句话说，
            /// 这个操作使用的是无偏的均匀采样。
            ///
            /// # <a id="panics"></a>可能引发 panic 的情况
            ///
            /// 如果范围是空的，就会 panic。
            ///
            /// # <a id="side-channels"></a>侧信道
            ///
            /// 这个实现并不声称能够抵抗侧信道
            /// 攻击。特别是，这个操作的执行时间
            /// 可能会泄露关于返回值的信息，而不仅仅是关于范围边界的
            /// 值的信息。虽然这个实现尽量避免
            /// 执行时间特别依赖数据的操作（例如
            /// 除法），但 Rust 作为一门语言并没有保证
            /// 时间和数据无关的手段，所以关于抗侧信道的
            /// 一切承诺都作废。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// 掷一次 D20 骰子：
            /// ```
            /// #![feature(random)]
            ///
            /// use std::random::{Distribution, SystemRng};
            /// use std::range::RangeInclusive;
            ///
            /// let roll = RangeInclusive::from(1..=20).sample(&mut SystemRng);
            /// assert!(1 <= roll && roll <= 20);
            /// if roll == 20 {
            ///     println!("Wow! You achieve writing a sound linked list.");
            /// } else {
            ///     println!("Miri attacks!");
            /// }
            /// ```
            #[inline]
            fn sample(&self, source: &mut (impl Rng + ?Sized)) -> $unsigned {
                if self.start > self.last {
                    empty_range();
                }

                if self.start == self.last {
                    return self.start;
                }

                let Some(bound) = (self.last - self.start).checked_add(1) else {
                    // Overflow can only occur for Self::MIN..=Self::MAX, meaning
                    // the range is effectively unbounded.
                    return RangeFull.sample(source);
                };

                let offset = if bound.is_power_of_two() {
                    let sample: $unsigned = RangeFull.sample(source);
                    sample & (bound - 1)
                } else {
                    $bounded(bound as $base, source) as $unsigned
                };

                self.start + offset
            }
        }

        impl Distribution<$signed> for RangeInclusive<$signed> {
            /// 在这个范围内选一个随机数。
            ///
            /// 每一种可能的结果值出现的可能性都相同。换句话说，
            /// 这个操作使用的是无偏的均匀采样。
            ///
            /// # <a id="panics"></a>可能引发 panic 的情况
            ///
            /// 如果范围是空的，就会 panic。
            ///
            /// # <a id="side-channels"></a>侧信道
            ///
            /// 这个实现并不声称能够抵抗侧信道
            /// 攻击。特别是，这个操作的执行时间
            /// 可能会泄露关于返回值的信息，而不仅仅是关于范围边界的
            /// 值的信息。虽然这个实现尽量避免
            /// 执行时间特别依赖数据的操作（例如
            /// 除法），但 Rust 作为一门语言并没有保证
            /// 时间和数据无关的手段，所以关于抗侧信道的
            /// 一切承诺都作废。
            ///
            /// # <a id="examples"></a>示例
            ///
            /// 掷一次 D20 骰子：
            /// ```
            /// #![feature(random)]
            ///
            /// use std::random::{Distribution, SystemRng};
            /// use std::range::RangeInclusive;
            ///
            /// let roll = RangeInclusive::from(1..=20).sample(&mut SystemRng);
            /// assert!(1 <= roll && roll <= 20);
            /// if roll == 20 {
            ///     println!("Wow! You achieve writing a sound linked list.");
            /// } else {
            ///     println!("Miri attacks!");
            /// }
            /// ```
            #[inline]
            fn sample(&self, source: &mut (impl Rng + ?Sized)) -> $signed {
                if self.start > self.last {
                    empty_range();
                }

                if self.start == self.last {
                    return self.start;
                }

                let Some(bound) = self.last.wrapping_sub(self.start).cast_unsigned().checked_add(1)
                else {
                    // Overflow can only occur for Self::MIN..=Self::MAX, meaning
                    // the range is effectively unbounded.
                    return RangeFull.sample(source);
                };

                let offset = if bound.is_power_of_two() {
                    let sample: $unsigned = RangeFull.sample(source);
                    sample & (bound - 1)
                } else {
                    $bounded(bound as $base, source) as $unsigned
                };

                self.start.wrapping_add_unsigned(offset)
            }
        }
    };
}

// Use 32-bit integers for small integers since it reduces the likelihood of
// sample rejections.
impl_range!(u8, i8 as u32 => bounded32);
impl_range!(u16, i16 as u32 => bounded32);

impl_range!(u32, i32 as u32 => bounded32);
impl_range!(u64, i64 as u64 => bounded64);
impl_range!(u128, i128 as u128 => bounded128);
#[cfg(any(target_pointer_width = "16", target_pointer_width = "32",))]
impl_range!(usize, isize as u32 => bounded32);
#[cfg(target_pointer_width = "64")]
impl_range!(usize, isize as u64 => bounded64);
