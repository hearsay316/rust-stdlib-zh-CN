#[rustc_macro_transparency = "semiopaque"]
pub(crate) macro float_impl(
    Self = $SelfT:ty,
    Bits = $BitsT:ty,
    SignedBits = $SignedBitsT:ty,
    // Constants
    BITS = $BITS:literal,
    MANTISSA_DIGITS = $MANTISSA_DIGITS:literal,
    DIGITS = $DIGITS:literal,
    EPSILON = $EPSILON:literal,
    MIN = $MIN:literal,
    MIN_POSITIVE = $MIN_POSITIVE:literal,
    MAX = $MAX:literal,
    MIN_EXP = $MIN_EXP:literal,
    MAX_EXP = $MAX_EXP:literal,
    MIN_10_EXP = $MIN_10_EXP:literal,
    MAX_10_EXP = $MAX_10_EXP:literal,
    SIGN_MASK = $SIGN_MASK:literal,
    EXPONENT_MASK = $EXPONENT_MASK:literal,
    MANTISSA_MASK = $MANTISSA_MASK:literal,
    // Values for docs
    exponent_bias = $exponent_bias:literal,
    // Feature gates
    assoc_int_consts = #[$assoc_int_consts:meta],
    float_bits_const = #[$float_bits_const:meta],
    // Things needed for `f16`/`f128` doctests
    $(feature = $feature:ident,)?
    $(has_reliable_cfg = $has_reliable_cfg:ident,)?
    $(has_reliable_math_cfg = $has_reliable_math_cfg:ident,)?
) {

    /// 内部表示所用的基数（radix，也叫“底数”，即逢几进一），所说的类型是
    #[doc = concat!("`", stringify!($SelfT), "`.")]
    #[$assoc_int_consts]
    pub const RADIX: u32 = 2;

    /// 这个浮点类型的大小（以二进制位计）。
    #[$float_bits_const]
    pub const BITS: u32 = $BITS;

    /// 二进制下的有效位数。
    ///
    /// 注意，在按二进制位存储的表示中，尾数（也就是上面说的有效数字）的位数要比这个数
    /// 小 1，因为开头的那个 1 没有明确地存下来。
    #[$assoc_int_consts]
    pub const MANTISSA_DIGITS: u32 = $MANTISSA_DIGITS;

    /// 十进制下的有效数字的大致个数。
    ///
    /// 它是满足下面这个条件的最大 <i>x</i>：任何有 <i>x</i> 位
    /// 有效数字的十进制数，都能转换成
    #[doc = concat!("`", stringify!($SelfT), "`")]
    /// 再转换回来，不丢失信息。
    ///
    /// 等于 floor(log<sub>10</sub>&nbsp;2<sup>[`MANTISSA_DIGITS`]&nbsp;&minus;&nbsp;1</sup>)。
    ///
    /// [`MANTISSA_DIGITS`]: Self::MANTISSA_DIGITS
    #[$assoc_int_consts]
    pub const DIGITS: u32 = $DIGITS;

    /// [机器 epsilon（machine epsilon）][Machine epsilon]的值，所说的类型是
    #[doc = concat!("`", stringify!($SelfT), "`.")]
    ///
    /// 它是 `1.0` 与下一个比它大、且能被表示出来的数之间的差。
    ///
    /// 等于 2<sup>1&nbsp;&minus;&nbsp;[`MANTISSA_DIGITS`]</sup>。
    ///
    /// [Machine epsilon]: https://en.wikipedia.org/wiki/Machine_epsilon
    /// [`MANTISSA_DIGITS`]: Self::MANTISSA_DIGITS
    #[$assoc_int_consts]
    #[rustc_diagnostic_item = concat!(stringify!($SelfT), "_epsilon")]
    pub const EPSILON: Self = $EPSILON;

    /// 最小的有限
    #[doc = concat!("`", stringify!($SelfT), "`")]
    /// 值。
    ///
    /// 等于 &minus;[`MAX`]。
    ///
    /// [`MAX`]: Self::MAX
    #[$assoc_int_consts]
    pub const MIN: Self = $MIN;
    /// 最小的正
    #[doc = concat!("`", stringify!($SelfT), "`")]
    /// 正规数（normal，按完整精度存储的普通浮点数）。
    ///
    /// 等于 2<sup>[`MIN_EXP`]&nbsp;&minus;&nbsp;1</sup>。
    ///
    /// [`MIN_EXP`]: Self::MIN_EXP
    #[$assoc_int_consts]
    pub const MIN_POSITIVE: Self = $MIN_POSITIVE;
    /// 最大的有限
    #[doc = concat!("`", stringify!($SelfT), "`")]
    /// 值。
    ///
    /// 等于
    /// (1&nbsp;&minus;&nbsp;2<sup>&minus;[`MANTISSA_DIGITS`]</sup>)&nbsp;2<sup>[`MAX_EXP`]</sup>。
    ///
    /// [`MANTISSA_DIGITS`]: Self::MANTISSA_DIGITS
    /// [`MAX_EXP`]: Self::MAX_EXP
    #[$assoc_int_consts]
    pub const MAX: Self = $MAX;

    /// 比*正规*数（normal，按完整精度存储的普通浮点数）可能取到的最小指数（以 2 为底的幂的指数）大 1，这里要求
    /// 尾数（significand）限制在 1 ≤ x < 2 之间（即 IEEE 的定义）。
    ///
    /// 这正好对应*正规*数可能取到的最小指数（以 2 为底的幂的指数）本身，这里要求
    /// 尾数限制在 0.5 ≤ x < 1 之间（即 C 语言的定义）。
    /// 换句话说，这个类型能表示的所有正规数都
    /// 大于或等于 0.5&nbsp;×&nbsp;2<sup><i>MIN_EXP</i></sup>。
    #[$assoc_int_consts]
    pub const MIN_EXP: i32 = $MIN_EXP;
    /// 比可能取到的最大指数（以 2 为底的幂的指数）大 1，这里要求
    /// 尾数（significand）限制在 1 ≤ x < 2 之间（即 IEEE 的定义）。
    ///
    /// 这正好对应可能取到的最大指数（以 2 为底的幂的指数）本身，这里要求
    /// 尾数限制在 0.5 ≤ x < 1 之间（即 C 语言的定义）。
    /// 换句话说，这个类型能表示的所有数都
    /// 严格小于 2<sup><i>MAX_EXP</i></sup>。
    #[$assoc_int_consts]
    pub const MAX_EXP: i32 = $MAX_EXP;

    /// 使 10<sup><i>x</i></sup> 成为正规数的最小 <i>x</i>。
    ///
    /// 等于 ceil(log<sub>10</sub>&nbsp;[`MIN_POSITIVE`])。
    ///
    /// [`MIN_POSITIVE`]: Self::MIN_POSITIVE
    #[$assoc_int_consts]
    pub const MIN_10_EXP: i32 = $MIN_10_EXP;
    /// 使 10<sup><i>x</i></sup> 成为正规数的最大 <i>x</i>。
    ///
    /// 等于 floor(log<sub>10</sub>&nbsp;[`MAX`])。
    ///
    /// [`MAX`]: Self::MAX
    #[$assoc_int_consts]
    pub const MAX_10_EXP: i32 = $MAX_10_EXP;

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
    #[$assoc_int_consts]
    #[rustc_diagnostic_item = concat!(stringify!($SelfT), "_nan")]
    #[allow(clippy::eq_op, clippy::zero_divided_by_zero)]
    pub const NAN: Self = 0.0 / 0.0;
    /// 无穷大（∞）。
    #[$assoc_int_consts]
    pub const INFINITY: Self = 1.0 / 0.0;
    /// 负无穷大（−∞）。
    #[$assoc_int_consts]
    pub const NEG_INFINITY: Self = -1.0 / 0.0;

    /// 能在一个
    #[doc = concat!("[`", stringify!($SelfT), "`]")]
    /// 值中精确表示的最大整数，而且没有别的整数转换后会得到同一个浮点值。
    ///
    /// 对于满足 `MIN_EXACT_INTEGER <= x <= MAX_EXACT_INTEGER` 的整数 `x`，
    /// 在
    #[doc = concat!(" [`", stringify!($SignedBitsT), "`]")]
    /// 和
    #[doc = concat!("[`", stringify!($SelfT), "`]")]
    /// 值之间存在“一对一”的映射。`MAX_EXACT_INTEGER + 1` 也能无损地转换成
    #[doc = concat!("[`", stringify!($SelfT), "`]")]
    /// 再转换回
    #[doc = concat!("[`", stringify!($SignedBitsT), "`],")]
    /// 但 `MAX_EXACT_INTEGER + 2` 会转换成同一个
    #[doc = concat!("[`", stringify!($SelfT), "`]")]
    /// 值（而作为整数再转回来时，得到的是 `MAX_EXACT_INTEGER + 1`），所以就不存在
    /// “一对一”的映射了。
    ///
    /// [`MAX_EXACT_INTEGER`]: Self::MAX_EXACT_INTEGER
    /// [`MIN_EXACT_INTEGER`]: Self::MIN_EXACT_INTEGER
    /// ```
    $(#[doc = concat!("#![feature(", stringify!($feature), ")]")])?
    /// #![feature(float_exact_integer_constants)]
    /// # // FIXME(#152635): Float rounding on `i586` does not adhere to IEEE 754
    /// # #[cfg(not(all(target_arch = "x86", not(target_feature = "sse"))))] {
    $(#[doc = concat!("# #[cfg(", stringify!($has_reliable_cfg), ")] {")])?
    #[doc = concat!("let max_exact_int = ", stringify!($SelfT), "::MAX_EXACT_INTEGER;")]
    #[doc = concat!("assert_eq!(max_exact_int, max_exact_int as ", stringify!($SelfT), " as ", stringify!($SignedBitsT), ");")]
    #[doc = concat!("assert_eq!(max_exact_int + 1, (max_exact_int + 1) as ", stringify!($SelfT), " as ", stringify!($SignedBitsT), ");")]
    #[doc = concat!("assert_ne!(max_exact_int + 2, (max_exact_int + 2) as ", stringify!($SelfT), " as ", stringify!($SignedBitsT), ");")]
    ///
    #[doc = concat!("// Beyond `", stringify!($SelfT), "::MAX_EXACT_INTEGER`, multiple integers can map to one float value")]
    #[doc = concat!("assert_eq!((max_exact_int + 1) as ", stringify!($SelfT), ", (max_exact_int + 2) as ", stringify!($SelfT), ");")]
    #[doc = concat!("# }" $(${ignore($has_reliable_cfg)}, "}")?)]
    /// ```
    #[unstable(feature = "float_exact_integer_constants", issue = "152466")]
    pub const MAX_EXACT_INTEGER: $SignedBitsT = (1 << Self::MANTISSA_DIGITS) - 1;

    /// 能在一个
    #[doc = concat!("[`", stringify!($SelfT), "`]")]
    /// 值中精确表示的最小整数，而且没有别的整数转换后会得到同一个浮点值。
    ///
    /// 对于满足 `MIN_EXACT_INTEGER <= x <= MAX_EXACT_INTEGER` 的整数 `x`，
    /// 在
    #[doc = concat!(" [`", stringify!($SignedBitsT), "`]")]
    /// 和
    #[doc = concat!("[`", stringify!($SelfT), "`]")]
    /// 值之间存在“一对一”的映射。`MAX_EXACT_INTEGER + 1` 也能无损地转换成
    #[doc = concat!("[`", stringify!($SelfT), "`]")]
    /// 再转换回
    #[doc = concat!(" [`", stringify!($SignedBitsT), "`],")]
    /// 但 `MAX_EXACT_INTEGER + 2` 会转换成同一个
    #[doc = concat!("[`", stringify!($SelfT), "`]")]
    /// 值（而作为整数再转回来时，得到的是 `MAX_EXACT_INTEGER + 1`），所以就不存在
    /// “一对一”的映射了。
    ///
    /// 这个常量等于 `-MAX_EXACT_INTEGER`。
    ///
    /// [`MAX_EXACT_INTEGER`]: Self::MAX_EXACT_INTEGER
    /// [`MIN_EXACT_INTEGER`]: Self::MIN_EXACT_INTEGER
    /// ```
    $(#[doc = concat!("#![feature(", stringify!($feature), ")]")])?
    /// #![feature(float_exact_integer_constants)]
    /// # // FIXME(#152635): Float rounding on `i586` does not adhere to IEEE 754
    /// # #[cfg(not(all(target_arch = "x86", not(target_feature = "sse"))))] {
    $(#[doc = concat!("# #[cfg(", stringify!($has_reliable_cfg), ")] {")])?
    #[doc = concat!("let min_exact_int = ", stringify!($SelfT), "::MIN_EXACT_INTEGER;")]
    #[doc = concat!("assert_eq!(min_exact_int, min_exact_int as ", stringify!($SelfT), " as ", stringify!($SignedBitsT), ");")]
    #[doc = concat!("assert_eq!(min_exact_int - 1, (min_exact_int - 1) as ", stringify!($SelfT), " as ", stringify!($SignedBitsT), ");")]
    #[doc = concat!("assert_ne!(min_exact_int - 2, (min_exact_int - 2) as ", stringify!($SelfT), " as ", stringify!($SignedBitsT), ");")]
    ///
    #[doc = concat!("// Below `", stringify!($SelfT), "::MIN_EXACT_INTEGER`, multiple integers can map to one float value")]
    #[doc = concat!("assert_eq!((min_exact_int - 1) as ", stringify!($SelfT), ", (min_exact_int - 2) as ", stringify!($SelfT), ");")]
    #[doc = concat!("# }" $(${ignore($has_reliable_cfg)}, "}")?)]
    /// ```
    #[unstable(feature = "float_exact_integer_constants", issue = "152466")]
    pub const MIN_EXACT_INTEGER: $SignedBitsT = -Self::MAX_EXACT_INTEGER;

    /// 用来编码符号的那一个二进制位的掩码（mask，用来挑出特定二进制位的数），所说的类型是
    #[doc = concat!("[`", stringify!($SelfT), "`].")]
    ///
    /// 符号为负时，这一位被置为 1；符号为
    /// 正时，这一位为 0。
    /// 如果你只需要检查一个值是正还是负，
    /// 可以用 [`is_sign_positive`] 或 [`is_sign_negative`]。
    ///
    /// [`is_sign_positive`]: Self::is_sign_positive
    /// [`is_sign_negative`]: Self::is_sign_negative
    /// ```
    /// #![feature(float_masks)]
    $(#[doc = concat!("#![feature(", stringify!($feature), ")]")])?
    $(#[doc = concat!("# #[cfg(", stringify!($has_reliable_cfg), ")] {")])?
    #[doc = concat!("let sign_mask = ", stringify!($SelfT), "::SIGN_MASK;")]
    #[doc = concat!("let a = 1.6552", stringify!($SelfT), ";")]
    /// let a_bits = a.to_bits();
    ///
    /// assert_eq!(a_bits & sign_mask, 0x0);
    #[doc = concat!("assert_eq!(", stringify!($SelfT), "::from_bits(a_bits ^ sign_mask), -a);")]
    #[doc = concat!("assert_eq!(sign_mask, (-0.0", stringify!($SelfT), ").to_bits());")]
    $(${ignore($has_reliable_cfg)}
        /// # }
    )?
    /// ```
    #[unstable(feature = "float_masks", issue = "154064")]
    pub const SIGN_MASK: $BitsT = $SIGN_MASK;

    /// 用来编码指数的那几个二进制位的掩码，所说的类型是
    #[doc = concat!("[`", stringify!($SelfT), "`].")]
    ///
    /// 注意，指数存的是带偏置的值（也就是真实指数加上一个固定数之后的结果），偏置为
    #[doc = stringify!($exponent_bias)]
    /// 这是针对
    #[doc = concat!("`", stringify!($SelfT), "`.")]
    ///
    /// ```
    /// #![feature(float_masks)]
    $(#[doc = concat!("#![feature(", stringify!($feature), ")]")])?
    $(#[doc = concat!("# #[cfg(", stringify!($has_reliable_cfg), ")] {")])?
    #[doc = concat!("fn get_exp(a: ", stringify!($SelfT), ") -> ", stringify!($SignedBitsT), " {")]
    #[doc = concat!("    let bias = ", $exponent_bias, ";")]
    #[doc = concat!("    let biased = a.to_bits() & ", stringify!($SelfT), "::EXPONENT_MASK;")]
    #[doc = concat!("    (biased >> (", stringify!($SelfT), "::MANTISSA_DIGITS - 1)).cast_signed() - bias")]
    /// }
    ///
    /// assert_eq!(get_exp(0.5), -1);
    /// assert_eq!(get_exp(1.0), 0);
    /// assert_eq!(get_exp(2.0), 1);
    /// assert_eq!(get_exp(4.0), 2);
    $(${ignore($has_reliable_cfg)}
        /// # }
    )?
    /// ```
    #[unstable(feature = "float_masks", issue = "154064")]
    pub const EXPONENT_MASK: $BitsT = $EXPONENT_MASK;

    /// 用来编码尾数的那几个二进制位的掩码，所说的类型是
    #[doc = concat!("[`", stringify!($SelfT), "`].")]
    ///
    /// ```rust
    /// #![feature(float_masks)]
    $(#[doc = concat!("#![feature(", stringify!($feature), ")]")])?
    $(#[doc = concat!("# #[cfg(", stringify!($has_reliable_cfg), ")] {")])?
    #[doc = concat!("let mantissa_mask = ", stringify!($SelfT), "::MANTISSA_MASK;")]
    ///
    #[doc = concat!("assert_eq!(0", stringify!($SelfT), ".to_bits() & mantissa_mask, 0x0);")]
    #[doc = concat!("assert_eq!(1", stringify!($SelfT), ".to_bits() & mantissa_mask, 0x0);")]
    ///
    /// // multiplying a finite value by a power of 2 doesn't change its mantissa
    /// // unless the result or initial value is not normal.
    #[doc = concat!("let a = 1.6552", stringify!($SelfT), ";")]
    /// let b = 4.0 * a;
    /// assert_eq!(a.to_bits() & mantissa_mask, b.to_bits() & mantissa_mask);
    ///
    /// // The maximum and minimum values have a saturated significand
    #[doc = concat!("assert_eq!(", stringify!($SelfT), "::MAX.to_bits() & ", stringify!($SelfT), "::MANTISSA_MASK, ", stringify!($SelfT), "::MANTISSA_MASK);")]
    #[doc = concat!("assert_eq!(", stringify!($SelfT), "::MIN.to_bits() & ", stringify!($SelfT), "::MANTISSA_MASK, ", stringify!($SelfT), "::MANTISSA_MASK);")]
    $(${ignore($has_reliable_cfg)}
        /// # }
    )?
    /// ```
    #[unstable(feature = "float_masks", issue = "154064")]
    pub const MANTISSA_MASK: $BitsT = $MANTISSA_MASK;

    /// 能表示的最小正值（最小的次正规数，subnormal）
    const TINY_BITS: $BitsT = 0x1;

    /// 能表示的最小负值（最小的负次正规数，subnormal）
    const NEG_TINY_BITS: $BitsT = Self::TINY_BITS | Self::SIGN_MASK;
}
