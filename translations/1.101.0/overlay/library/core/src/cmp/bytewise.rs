use crate::num::NonZero;

/// 表示这样的类型：它们的 `==` 和 `!=` 等价于比较底层的字节。
///
/// 需要特别注意的是，这就不包括浮点数（带小数点的数）类型，因为它们可以有不同的
/// 字节表示（比如 `-0` 和 `+0`），而这些不同的表示比较起来是相等的。
/// 由于字节数组是 `Eq`，这意味着这些类型多半也
/// 是 `Eq`，不过严格来说，使用这个 trait 并不要求这一点。
///
/// *实际上* `Rhs` 总是 `Self`，但把这个参数单独列出来很重要，
/// 为的是避免在使用它时出现 `specializing impl repeats parameter` 错误。
///
/// # <a id="safety"></a>安全要求
///
/// - `Self` 和 `Rhs` 都没有填充（padding，为了对齐而多占用的空闲字节）。
/// - `Self` 和 `Rhs` 的内存布局相同（大小和对齐要求都一样）。
/// - `Self` 和 `Rhs` 都不带来源信息（provenance，指针自带的“它来自哪块内存”的信息），所以直接按整数比较是正确的。
/// - `<Self as PartialEq<Rhs>>::{eq,ne}` 等价于比较这些字节。
#[rustc_specialization_trait]
pub(crate) const unsafe trait BytewiseEq<Rhs = Self>:
    [const] PartialEq<Rhs> + Sized
{
}

macro_rules! is_bytewise_comparable {
    ($($t:ty),+ $(,)?) => {$(
        const unsafe impl BytewiseEq for $t {}
    )+};
}

// SAFETY: All the ordinary integer types have no padding, and are not pointers.
is_bytewise_comparable!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize);

// SAFETY: These have *niches*, but no *padding* and no *provenance*,
// so we can compare them directly.
is_bytewise_comparable!(bool, char, super::Ordering, crate::ascii::Char);

// SAFETY: Similarly, the `NonZero` type has a niche, but no undef and no pointers,
// and they compare like their underlying numeric type.
is_bytewise_comparable!(
    NonZero<u8>,
    NonZero<u16>,
    NonZero<u32>,
    NonZero<u64>,
    NonZero<u128>,
    NonZero<usize>,
    NonZero<i8>,
    NonZero<i16>,
    NonZero<i32>,
    NonZero<i64>,
    NonZero<i128>,
    NonZero<isize>,
);

// SAFETY: The `NonZero` type has the "null" optimization guaranteed, and thus
// are also safe to equality-compare bitwise inside an `Option`.
// The way `PartialOrd` is defined for `Option` means that this wouldn't work
// for `<` or `>` on the signed types, but since we only do `==` it's fine.
is_bytewise_comparable!(
    Option<NonZero<u8>>,
    Option<NonZero<u16>>,
    Option<NonZero<u32>>,
    Option<NonZero<u64>>,
    Option<NonZero<u128>>,
    Option<NonZero<usize>>,
    Option<NonZero<i8>>,
    Option<NonZero<i16>>,
    Option<NonZero<i32>>,
    Option<NonZero<i64>>,
    Option<NonZero<i128>>,
    Option<NonZero<isize>>,
);

macro_rules! is_bytewise_comparable_array_length {
    ($($n:literal),+ $(,)?) => {$(
        // SAFETY: Arrays have no padding between elements, so if the elements are
        // `BytewiseEq`, then the whole array can be too.
        unsafe impl<T: BytewiseEq<U>, U> BytewiseEq<[U; $n]> for [T; $n] {}
    )+};
}

// Frustratingly, this can't be made const-generic as it gets
//    error: specializing impl repeats parameter `N`
// so just do it for a couple of plausibly-common ones.
is_bytewise_comparable_array_length!(0, 1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64);
