//! `uN::extract_bits` 和 `uN::deposit_bits` 的实现
//!
//! 就这个实现而言，可以把这两个操作想成
//! 把输入的各个位当作一个列表来处理，并从最低
//! 有效位（最右边、代表最小数值的那一位）开始。提取（extraction）就像 `Vec::retain`，它会删掉
//! 掩码（mask，用来标记保留哪些位的一串 0 和 1）中为 0 的位置上的位。沉积（deposition）则像反过来做，
//! 做法是把提取本来会删掉的那些零插回去。
//!
//! 关键观察：每一个被提取或沉积的位都需要移动一定的位数，这个数等于
//! 掩码里从开头数到与它对应的那一位为止，零的个数。
//!
//! 想到了这一点，总体思路就是把操作拆成
//! `0..log2(BITS)` 范围内的一连串阶段，每个阶段把一部分
//! 位移动 `n = 1 << stage` 这么多格。每个阶段用的掩码是
//! 通过对掩码中的零做前缀计数（从头累加到每个位置）算出来的。
//!
//! # <a id="extraction"></a>提取
//!
//! 把输入看成一段段连续的数据（位串 A,B,C,...），
//! 它们被固定宽度的零组（用 '.' 表示）隔开，一开始宽度为 `n = 1`。
//! 数着零组的个数，每个阶段把奇数编号的那些数据段
//! 向右移动 `n` 格，实际效果就是让它们和前面的那些零交换位置。
//! 到了下一个阶段，`n` 会翻倍，因为此时所有的零都已经两两成组。
//! ```text
//! .A.B.C.D.E.F.G.H
//! ..AB..CD..EF..GH
//! ....ABCD....EFGH
//! ........ABCDEFGH
//! ```
//! 让这件事不那么简单的地方在于，各个位串的长度并不
//! 相同。如果用小写字母表示单个的位，上面的过程可能看起来像这样：
//! ```text
//! .a.bbb.ccccc.dd.e..g.hh
//! ..abbb..cccccdd..e..ghh
//! ....abbbcccccdd....eghh
//! ........abbbcccccddeghh
//! ```
//!
//! # <a id="deposition"></a>沉积
//!
//! 对 `deposit_bits` 来说，各个阶段的顺序是反过来的。我们先在低位上放一段连续的
//! 数据。然后每个阶段把每一段数据一分为二，办法是
//! 把其中一部分向左移动 `n` 格；这个数每过一个阶段就减半。
//! ```text
//! ........ABCDEFGH
//! ....ABCD....EFGH
//! ..AB..CD..EF..GH
//! .A.B.C.D.E.F.G.H
//! ```
//!
//! # <a id="stage-masks"></a>各阶段的掩码
//!
//! 为了方便每个阶段的移位，我们计算一个掩码，让它同时覆盖
//! 要移动的那些位串，以及它们要移进去的那些零。
//! ```text
//! .A.B.C.D.E.F.G.H
//!  ##  ##  ##  ##
//! ..AB..CD..EF..GH
//!   ####    ####
//! ....ABCD....EFGH
//!     ########
//! ........ABCDEFGH
//! ```

macro_rules! uint_impl {
    ($U:ident) => {
        pub(in crate::num) mod $U {
            const STAGES: usize = $U::BITS.ilog2() as usize;
            #[inline]
            const fn prepare(sparse: $U) -> [$U; STAGES] {
                // We'll start with `zeros` as a mask of the bits to be removed,
                // and compute into `masks` the parts that shift at each stage.
                let mut zeros = !sparse;
                let mut masks = [0; STAGES];
                let mut stage = 0;
                while stage < STAGES {
                    let n = 1 << stage;
                    // Suppose `zeros` has bits set at ranges `{ a..a+n, b..b+n, ... }`.
                    // Then `parity` will be computed as `{ a.. } XOR { b.. } XOR ...`,
                    // which will be the ranges `{ a..b, c..d, e.. }`.
                    let mut parity = zeros;
                    let mut len = n;
                    while len < $U::BITS {
                        parity ^= parity << len;
                        len <<= 1;
                    }
                    masks[stage] = parity;

                    // Toggle off the bits that are shifted into:
                    // { a..a+n, b..b+n, ... } & !{ a..b, c..d, e.. }
                    // == { b..b+n, d..d+n, ... }
                    zeros &= !parity;
                    // Expand the remaining ranges down to the bits that were
                    // shifted from: { b-n..b+n, d-n..d+n, ... }
                    zeros ^= zeros >> n;

                    stage += 1;
                }
                masks
            }

            #[inline(always)]
            pub(in crate::num) const fn extract_impl(mut x: $U, sparse: $U) -> $U {
                let masks = prepare(sparse);
                x &= sparse;
                let mut stage = 0;
                while stage < STAGES {
                    let n = 1 << stage;
                    // Consider each two runs of data with their leading
                    // groups of `n` 0-bits. Suppose that the run that is
                    // shifted right has length `a`, and the other one has
                    // length `b`. Assume that only zeros are shifted in.
                    // ```text
                    // [0; n], [X; a], [0; n], [Y; b] // x
                    // [0; n], [X; a], [0; n], [0; b] // q
                    // [0; n], [0; a   +   n], [Y; b] // x ^= q
                    // [0; n   +   n], [X; a], [0; b] // q >> n
                    // [0; n], [0; n], [X; a], [Y; b] // x ^= q >> n
                    // ```
                    // Only zeros are shifted out, satisfying the assumption
                    // for the next group.

                    // In effect, the upper run of data is swapped with the
                    // group of `n` zeros below it.
                    let q = x & masks[stage];

                    if cfg!(all(target_arch = "aarch64", target_feature = "neon")) && $U::BITS <= 64
                    {
                        // `q >> n` has no set bits in common with `x ^ q`, so addition
                        // is equivalent to XOR here. For widths up to 64 bits this
                        // allows AArch64 to use `usra`. For `u128`, this add may introduce
                        // a slower cross-limb carry chain.
                        x = (x & !masks[stage]).wrapping_add(q >> n);
                    } else {
                        x ^= q;
                        x ^= q >> n;
                    }
                    stage += 1;
                }
                x
            }
            #[inline(always)]
            pub(in crate::num) const fn deposit_impl(mut x: $U, sparse: $U) -> $U {
                let masks = prepare(sparse);
                let mut stage = STAGES;
                while stage > 0 {
                    stage -= 1;
                    let n = 1 << stage;
                    // Consider each run of data with the `2 * n` arbitrary bits
                    // above it. Suppose that the run has length `a + b`, with
                    // `a` being the length of the part that needs to be
                    // shifted. Assume that only zeros are shifted in.
                    // ```text
                    // [_; n], [_; n], [X; a], [Y; b] // x
                    // [0; n], [_; n], [X; a], [0; b] // q
                    // [_; n], [0; n   +   a], [Y; b] // x ^= q
                    // [_; n], [X; a], [0; b   +   n] // q << n
                    // [_; n], [X; a], [0; n], [Y; b] // x ^= q << n
                    // ```
                    // Only zeros are shifted out, satisfying the assumption
                    // for the next group.

                    // In effect, `n` 0-bits are inserted somewhere in each run
                    // of data to spread it, and the two groups of `n` bits
                    // above are XOR'd together.
                    let q = x & masks[stage];
                    x ^= q;
                    x ^= q << n;
                }
                x & sparse
            }
        }
    };
}

uint_impl!(u8);
uint_impl!(u16);
uint_impl!(u32);
uint_impl!(u64);
uint_impl!(u128);
