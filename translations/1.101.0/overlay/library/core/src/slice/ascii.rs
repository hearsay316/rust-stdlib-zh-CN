//! 对 ASCII `[u8]` 的操作。

use core::ascii::EscapeDefault;

use crate::fmt::{self, Write};
#[cfg(not(all(target_arch = "loongarch64", target_feature = "lsx")))]
use crate::intrinsics::const_eval_select;
use crate::{ascii, iter, ops};
#[unstable(feature = "u8_split_ascii_whitespace", issue = "147878")]
use crate::{
    iter::{Filter, FusedIterator},
    slice::Split,
    str::{BytesIsNotEmpty, IsAsciiWhitespace},
};

impl [u8] {
    /// 检查这个切片中的所有字节是否都在 ASCII 范围内。
    ///
    /// 空切片返回 `true`。
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_slice_is_ascii", since = "1.74.0")]
    #[must_use]
    #[inline]
    pub const fn is_ascii(&self) -> bool {
        is_ascii(self)
    }

    /// 如果这个切片 [`is_ascii`](Self::is_ascii)，就把它作为
    /// [ASCII 字符](ascii::Char)的切片返回，否则返回 `None`。
    #[unstable(feature = "ascii_char", issue = "110998")]
    #[must_use]
    #[inline]
    pub const fn as_ascii(&self) -> Option<&[ascii::Char]> {
        if self.is_ascii() {
            // SAFETY: Just checked that it's ASCII
            Some(unsafe { self.as_ascii_unchecked() })
        } else {
            None
        }
    }

    /// 把这个字节切片转换成 ASCII 字符的切片，
    /// 不检查它们是否有效。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 切片中的每个字节都必须在 `0..=127` 内，否则这就是未定义行为（UB）。
    #[unstable(feature = "ascii_char", issue = "110998")]
    #[must_use]
    #[inline]
    pub const unsafe fn as_ascii_unchecked(&self) -> &[ascii::Char] {
        let byte_ptr: *const [u8] = self;
        let ascii_ptr = byte_ptr as *const [ascii::Char];
        // SAFETY: The caller promised all the bytes are ASCII
        unsafe { &*ascii_ptr }
    }

    /// 检查两个切片在忽略 ASCII 大小写的情况下是否匹配。
    ///
    /// 和 `to_ascii_lowercase(a) == to_ascii_lowercase(b)` 相同，
    /// 但不分配内存，也不复制临时值。
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_eq_ignore_ascii_case", since = "1.89.0")]
    #[must_use]
    #[inline]
    pub const fn eq_ignore_ascii_case(&self, other: &[u8]) -> bool {
        if self.len() != other.len() {
            return false;
        }

        #[cfg(any(
            all(target_arch = "x86_64", target_feature = "sse2"),
            all(target_arch = "aarch64", target_feature = "neon")
        ))]
        {
            const CHUNK_SIZE: usize = 16;
            // The following function has two invariants:
            // 1. The slice lengths must be equal, which we checked above.
            // 2. The slice lengths must greater than or equal to N, which this
            //    if-statement is checking.
            if self.len() >= CHUNK_SIZE {
                return self.eq_ignore_ascii_case_chunks::<CHUNK_SIZE>(other);
            }
        }

        self.eq_ignore_ascii_case_simple(other)
    }

    /// 不使用一次处理一个块的优化的
    /// ASCII 忽略大小写相等性检查。
    #[inline]
    const fn eq_ignore_ascii_case_simple(&self, other: &[u8]) -> bool {
        // FIXME(const-hack): This implementation can be reverted when
        // `core::iter::zip` is allowed in const. The original implementation:
        //  self.len() == other.len() && iter::zip(self, other).all(|(a, b)| a.eq_ignore_ascii_case(b))
        let mut a = self;
        let mut b = other;

        while let ([first_a, rest_a @ ..], [first_b, rest_b @ ..]) = (a, b) {
            if first_a.eq_ignore_ascii_case(first_b) {
                a = rest_a;
                b = rest_b;
            } else {
                return false;
            }
        }

        true
    }

    /// `eq_ignore_ascii_case` 的优化版本，一次处理一个块。
    ///
    /// 有 SIMD 指令的平台用这个实现可能会比用
    /// `eq_ignore_ascii_case_simple` 更好。
    ///
    /// # <a id="invariants"></a>不变量
    ///
    /// 调用者必须保证这些切片的长度相等，并且
    /// 切片的长度大于或等于 `N` 个字节。
    #[cfg(any(
        all(target_arch = "x86_64", target_feature = "sse2"),
        all(target_arch = "aarch64", target_feature = "neon")
    ))]
    #[inline]
    const fn eq_ignore_ascii_case_chunks<const N: usize>(&self, other: &[u8]) -> bool {
        // FIXME(const-hack): The while-loops that follow should be replaced by
        // for-loops when available in const.

        let (self_chunks, self_rem) = self.as_chunks::<N>();
        let (other_chunks, _) = other.as_chunks::<N>();

        // Branchless check to encourage auto-vectorization
        #[inline(always)]
        const fn eq_ignore_ascii_inner<const L: usize>(lhs: &[u8; L], rhs: &[u8; L]) -> bool {
            let mut equal_ascii = true;
            let mut j = 0;
            while j < L {
                equal_ascii &= lhs[j].eq_ignore_ascii_case(&rhs[j]);
                j += 1;
            }

            equal_ascii
        }

        // Process the chunks, returning early if an inequality is found
        let mut i = 0;
        while i < self_chunks.len() && i < other_chunks.len() {
            if !eq_ignore_ascii_inner(&self_chunks[i], &other_chunks[i]) {
                return false;
            }
            i += 1;
        }

        // Check the length invariant which is necessary for the tail-handling
        // logic to be correct. This should have been upheld by the caller,
        // otherwise lengths less than N will compare as true without any
        // checking.
        debug_assert!(self.len() >= N);

        // If there are remaining tails, load the last N bytes in the slices to
        // avoid falling back to per-byte checking.
        if !self_rem.is_empty() {
            if let (Some(a_rem), Some(b_rem)) = (self.last_chunk::<N>(), other.last_chunk::<N>()) {
                if !eq_ignore_ascii_inner(a_rem, b_rem) {
                    return false;
                }
            }
        }

        true
    }

    /// 就地把这个切片转换成它的 ASCII 大写形式。
    ///
    /// ASCII 字母 'a' 到 'z' 会被映射为 'A' 到 'Z'，
    /// 但非 ASCII 字母保持不变。
    ///
    /// 要在不修改现有值的情况下返回一个新的大写值，请使用
    /// [`to_ascii_uppercase`]。
    ///
    /// [`to_ascii_uppercase`]: #method.to_ascii_uppercase
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_make_ascii", since = "1.84.0")]
    #[inline]
    pub const fn make_ascii_uppercase(&mut self) {
        // FIXME(const-hack): We would like to simply iterate using `for` loops but this isn't currently allowed in constant expressions.
        let mut i = 0;
        while i < self.len() {
            let byte = &mut self[i];
            byte.make_ascii_uppercase();
            i += 1;
        }
    }

    /// 就地把这个切片转换成它的 ASCII 小写形式。
    ///
    /// ASCII 字母 'A' 到 'Z' 会被映射为 'a' 到 'z'，
    /// 但非 ASCII 字母保持不变。
    ///
    /// 要在不修改现有值的情况下返回一个新的小写值，请使用
    /// [`to_ascii_lowercase`]。
    ///
    /// [`to_ascii_lowercase`]: #method.to_ascii_lowercase
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[rustc_const_stable(feature = "const_make_ascii", since = "1.84.0")]
    #[inline]
    pub const fn make_ascii_lowercase(&mut self) {
        // FIXME(const-hack): We would like to simply iterate using `for` loops but this isn't currently allowed in constant expressions.
        let mut i = 0;
        while i < self.len() {
            let byte = &mut self[i];
            byte.make_ascii_lowercase();
            i += 1;
        }
    }

    /// 返回一个迭代器，它把这个切片当作 ASCII 字符串处理，
    /// 产出它的一个转义版本。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = b"0\t\r\n'\"\\\x9d";
    /// let escaped = s.escape_ascii().to_string();
    /// assert_eq!(escaped, "0\\t\\r\\n\\'\\\"\\\\\\x9d");
    /// ```
    #[must_use = "this returns the escaped bytes as an iterator, \
                  without modifying the original"]
    #[stable(feature = "inherent_ascii_escape", since = "1.60.0")]
    pub fn escape_ascii(&self) -> EscapeAscii<'_> {
        EscapeAscii { inner: self.iter().flat_map(EscapeByte) }
    }

    /// 返回一个去掉了开头的 ASCII 空白字节的字节切片。
    ///
    /// 这里的“空白”指的是
    /// [`u8::is_ascii_whitespace`] 所使用的定义。重要的是，这个定义不包括
    /// `\0x0B` 字节，尽管它具有 Unicode 的 [`White_Space`] 属性，
    /// 并且会被 [`str::trim_start`] 去掉。
    ///
    /// [`White_Space`]: https://www.unicode.org/reports/tr44/#White_Space
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(b" \t hello world\n".trim_ascii_start(), b"hello world\n");
    /// assert_eq!(b"  ".trim_ascii_start(), b"");
    /// assert_eq!(b"".trim_ascii_start(), b"");
    /// ```
    #[stable(feature = "byte_slice_trim_ascii", since = "1.80.0")]
    #[rustc_const_stable(feature = "byte_slice_trim_ascii", since = "1.80.0")]
    #[inline]
    pub const fn trim_ascii_start(&self) -> &[u8] {
        let mut bytes = self;
        // Note: A pattern matching based approach (instead of indexing) allows
        // making the function const.
        while let [first, rest @ ..] = bytes {
            if first.is_ascii_whitespace() {
                bytes = rest;
            } else {
                break;
            }
        }
        bytes
    }

    /// 返回一个去掉了末尾的 ASCII 空白字节的字节切片。
    ///
    /// 这里的“空白”指的是
    /// [`u8::is_ascii_whitespace`] 所使用的定义。重要的是，这个定义不包括
    /// `\0x0B` 字节，尽管它具有 Unicode 的 [`White_Space`] 属性，
    /// 并且会被 [`str::trim_end`] 去掉。
    ///
    /// [`White_Space`]: https://www.unicode.org/reports/tr44/#White_Space
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(b"\r hello world\n ".trim_ascii_end(), b"\r hello world");
    /// assert_eq!(b"  ".trim_ascii_end(), b"");
    /// assert_eq!(b"".trim_ascii_end(), b"");
    /// ```
    #[stable(feature = "byte_slice_trim_ascii", since = "1.80.0")]
    #[rustc_const_stable(feature = "byte_slice_trim_ascii", since = "1.80.0")]
    #[inline]
    pub const fn trim_ascii_end(&self) -> &[u8] {
        let mut bytes = self;
        // Note: A pattern matching based approach (instead of indexing) allows
        // making the function const.
        while let [rest @ .., last] = bytes {
            if last.is_ascii_whitespace() {
                bytes = rest;
            } else {
                break;
            }
        }
        bytes
    }

    /// 返回一个字节切片，其中开头的 ASCII 空白字节和末尾的 ASCII 空白字节
    /// 都已被去掉。
    ///
    /// 这里的“空白”指的是
    /// [`u8::is_ascii_whitespace`] 所使用的定义。重要的是，这个定义不包括
    /// `\0x0B` 字节，尽管它具有 Unicode 的 [`White_Space`] 属性，
    /// 并且会被 [`str::trim`] 去掉。
    ///
    /// [`White_Space`]: https://www.unicode.org/reports/tr44/#White_Space
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(b"\r hello world\n ".trim_ascii(), b"hello world");
    /// assert_eq!(b"  ".trim_ascii(), b"");
    /// assert_eq!(b"".trim_ascii(), b"");
    /// ```
    #[stable(feature = "byte_slice_trim_ascii", since = "1.80.0")]
    #[rustc_const_stable(feature = "byte_slice_trim_ascii", since = "1.80.0")]
    #[inline]
    pub const fn trim_ascii(&self) -> &[u8] {
        self.trim_ascii_start().trim_ascii_end()
    }

    /// 按 ASCII 空白切分一个字节切片。
    ///
    /// 返回的迭代器产出的字节切片是原始字节切片的子切片，
    /// 它们之间由任意数量的 ASCII 空白分隔。
    ///
    /// 这里使用和 [`u8::is_ascii_whitespace`] 相同的定义。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(u8_split_ascii_whitespace)]
    ///
    /// let mut iter = b"A few words".split_ascii_whitespace();
    ///
    /// assert_eq!(Some(&b"A"[..]), iter.next());
    /// assert_eq!(Some(&b"few"[..]), iter.next());
    /// assert_eq!(Some(&b"words"[..]), iter.next());
    ///
    /// assert_eq!(None, iter.next());
    /// ```
    ///
    /// 各种 ASCII 空白都会被考虑
    /// （参见 [`u8::is_ascii_whitespace`]）：
    ///
    /// ```
    /// #![feature(u8_split_ascii_whitespace)]
    ///
    /// let mut iter = b" Mary   had\ta little  \n\t lamb".split_ascii_whitespace();
    ///
    /// assert_eq!(Some(&b"Mary"[..]), iter.next());
    /// assert_eq!(Some(&b"had"[..]), iter.next());
    /// assert_eq!(Some(&b"a"[..]), iter.next());
    /// assert_eq!(Some(&b"little"[..]), iter.next());
    /// assert_eq!(Some(&b"lamb"[..]), iter.next());
    ///
    /// assert_eq!(None, iter.next());
    /// ```
    ///
    /// 如果字节切片是空的，或者只包含 ASCII 空白，迭代器
    /// 就不会产出任何字节切片：
    ///
    /// ```
    /// #![feature(u8_split_ascii_whitespace)]
    ///
    /// assert_eq!(b"".split_ascii_whitespace().next(), None);
    /// assert_eq!(b"   ".split_ascii_whitespace().next(), None);
    /// ```
    #[must_use = "this returns the split byte slice as an iterator, without modifying the original"]
    #[unstable(feature = "u8_split_ascii_whitespace", issue = "147878")]
    #[inline]
    pub fn split_ascii_whitespace(&self) -> SplitAsciiWhitespace<'_> {
        let inner = self.split(IsAsciiWhitespace).filter(BytesIsNotEmpty);
        SplitAsciiWhitespace { inner }
    }
}

/// 一个遍历字节切片中非 ASCII 空白子切片的迭代器，这些子切片之间
/// 由任意数量的 ASCII 空白分隔。
///
/// 这个结构由 [`[u8]`][byteslice] 上的 [`split_ascii_whitespace`] 方法创建。
/// 更多信息请参阅它的文档。
///
/// [`split_ascii_whitespace`]: slice::split_ascii_whitespace
/// [byteslice]: prim@slice
#[unstable(feature = "u8_split_ascii_whitespace", issue = "147878")]
#[derive(Clone, Debug)]
pub struct SplitAsciiWhitespace<'a> {
    pub(crate) inner: Filter<Split<'a, u8, IsAsciiWhitespace>, BytesIsNotEmpty>,
}

#[unstable(feature = "u8_split_ascii_whitespace", issue = "147878")]
impl<'a> Iterator for SplitAsciiWhitespace<'a> {
    type Item = &'a [u8];

    #[inline]
    fn next(&mut self) -> Option<&'a [u8]> {
        self.inner.next()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }

    #[inline]
    fn last(mut self) -> Option<&'a [u8]> {
        self.next_back()
    }
}

#[unstable(feature = "u8_split_ascii_whitespace", issue = "147878")]
impl<'a> DoubleEndedIterator for SplitAsciiWhitespace<'a> {
    #[inline]
    fn next_back(&mut self) -> Option<&'a [u8]> {
        self.inner.next_back()
    }
}

#[unstable(feature = "u8_split_ascii_whitespace", issue = "147878")]
impl FusedIterator for SplitAsciiWhitespace<'_> {}

impl<'a> SplitAsciiWhitespace<'a> {
    /// 返回被切分切片的剩余部分。
    ///
    /// 如果迭代器是空的，就返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(u8_split_ascii_whitespace)]
    ///
    /// let mut split = b"Mary had a little lamb".split_ascii_whitespace();
    /// assert_eq!(split.remainder(), Some(b"Mary had a little lamb".as_slice()));
    ///
    /// split.next();
    /// assert_eq!(split.remainder(), Some(b"had a little lamb".as_slice()));
    ///
    /// split.by_ref().for_each(drop);
    /// assert_eq!(split.remainder(), None);
    /// ```
    #[inline]
    #[must_use]
    // This is also blocked on: https://github.com/rust-lang/rust/issues/77998
    #[unstable(feature = "u8_split_ascii_whitespace", issue = "147878")]
    pub fn remainder(&self) -> Option<&'a [u8]> {
        if self.inner.iter.finished {
            return None;
        }

        Some(self.inner.iter.v)
    }
}

impl_fn_for_zst! {
    #[derive(Clone)]
    struct EscapeByte impl Fn = |byte: &u8| -> ascii::EscapeDefault {
        ascii::escape_default(*byte)
    };
}

/// 一个遍历字节切片的转义版本的迭代器。
///
/// 这个 `struct` 由 [`slice::escape_ascii`] 方法创建。更多信息
/// 请参阅它的文档。
#[stable(feature = "inherent_ascii_escape", since = "1.60.0")]
#[derive(Clone)]
#[must_use = "iterators are lazy and do nothing unless consumed"]
pub struct EscapeAscii<'a> {
    inner: iter::FlatMap<super::Iter<'a, u8>, ascii::EscapeDefault, EscapeByte>,
}

#[stable(feature = "inherent_ascii_escape", since = "1.60.0")]
impl<'a> iter::Iterator for EscapeAscii<'a> {
    type Item = u8;
    #[inline]
    fn next(&mut self) -> Option<u8> {
        self.inner.next()
    }
    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.inner.size_hint()
    }
    #[inline]
    fn try_fold<Acc, Fold, R>(&mut self, init: Acc, fold: Fold) -> R
    where
        Fold: FnMut(Acc, Self::Item) -> R,
        R: ops::Try<Output = Acc>,
    {
        self.inner.try_fold(init, fold)
    }
    #[inline]
    fn fold<Acc, Fold>(self, init: Acc, fold: Fold) -> Acc
    where
        Fold: FnMut(Acc, Self::Item) -> Acc,
    {
        self.inner.fold(init, fold)
    }
    #[inline]
    fn last(mut self) -> Option<u8> {
        self.next_back()
    }
}

#[stable(feature = "inherent_ascii_escape", since = "1.60.0")]
impl<'a> iter::DoubleEndedIterator for EscapeAscii<'a> {
    fn next_back(&mut self) -> Option<u8> {
        self.inner.next_back()
    }
}
#[stable(feature = "inherent_ascii_escape", since = "1.60.0")]
impl<'a> iter::FusedIterator for EscapeAscii<'a> {}
#[stable(feature = "inherent_ascii_escape", since = "1.60.0")]
impl<'a> fmt::Display for EscapeAscii<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // disassemble iterator, including front/back parts of flatmap in case it has been partially consumed
        let (front, slice, back) = self.clone().inner.into_parts();
        let front = front.unwrap_or(EscapeDefault::empty());
        let mut bytes = slice.unwrap_or_default().as_slice();
        let back = back.unwrap_or(EscapeDefault::empty());

        // usually empty, so the formatter won't have to do any work
        for byte in front {
            f.write_char(byte as char)?;
        }

        fn needs_escape(b: u8) -> bool {
            b > 0x7E || b < 0x20 || b == b'\\' || b == b'\'' || b == b'"'
        }

        while !bytes.is_empty() {
            // fast path for the printable, non-escaped subset of ascii
            let prefix = bytes.iter().take_while(|&&b| !needs_escape(b)).count();
            // SAFETY: prefix length was derived by counting bytes in the same splice, so it's in-bounds
            let (prefix, remainder) = unsafe { bytes.split_at_unchecked(prefix) };
            // SAFETY: prefix is a valid utf8 sequence, as it's a subset of ASCII
            let prefix = unsafe { crate::str::from_utf8_unchecked(prefix) };

            f.write_str(prefix)?; // the fast part

            bytes = remainder;

            if let Some(&b) = bytes.first() {
                // guaranteed to be non-empty, better to write it as a str
                fmt::Display::fmt(&ascii::escape_default(b), f)?;
                bytes = &bytes[1..];
            }
        }

        // also usually empty
        for byte in back {
            f.write_char(byte as char)?;
        }
        Ok(())
    }
}
#[stable(feature = "inherent_ascii_escape", since = "1.60.0")]
impl<'a> fmt::Debug for EscapeAscii<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EscapeAscii").finish_non_exhaustive()
    }
}

/// *不*使用一次处理一个块的优化的 ASCII 测试。
///
/// 这里的结构是精心安排的，为的是生成漂亮的小代码——它比“显而易见的”写法
/// 生成的代码更小：它用 `-O`，而后者用 `-C opt-level=s`。如果你
/// 改动了它，一定要运行（并在需要时更新）汇编测试。
#[unstable(feature = "str_internals", issue = "none")]
#[doc(hidden)]
#[inline]
pub const fn is_ascii_simple(mut bytes: &[u8]) -> bool {
    while let [rest @ .., last] = bytes {
        if !last.is_ascii() {
            break;
        }
        bytes = rest;
    }
    bytes.is_empty()
}

/// 优化过的 ASCII 测试，它会（在可能的时候）使用一次处理一个 usize 的操作，
/// 而不是一次处理一个字节的操作。
///
/// 这里用的算法相当简单。如果 `s` 太短，我们就
/// 逐个检查每个字节，然后结束。否则：
///
/// - 用一次非对齐的加载读取第一个机器字。
/// - 把指针对齐，然后用对齐的加载读取后续的机器字，直到末尾。
/// - 用一次非对齐的加载从 `s` 读取最后一个 `usize`。
///
/// 如果这些加载中的任何一个得到了让（上面的）`contains_nonascii`
/// 返回 true 的东西，那么我们就知道答案是 false。
#[cfg(not(any(
    all(target_arch = "x86_64", target_feature = "sse2"),
    all(target_arch = "loongarch64", target_feature = "lsx"),
    all(target_arch = "aarch64", target_feature = "neon")
)))]
#[inline]
#[rustc_allow_const_fn_unstable(const_eval_select)] // fallback impl has same behavior
const fn is_ascii(s: &[u8]) -> bool {
    // The runtime version behaves the same as the compiletime version, it's
    // just more optimized.
    const_eval_select!(
        @capture { s: &[u8] } -> bool:
        if const {
            is_ascii_simple(s)
        } else {
            /// 如果机器字 `v` 中有任何字节不是 ASCII（>= 128），就返回 `true`。取自
            /// `../str/mod.rs`，那里对 utf8 校验做了类似的事情。
            const fn contains_nonascii(v: usize) -> bool {
                const NONASCII_MASK: usize = usize::repeat_u8(0x80);
                (NONASCII_MASK & v) != 0
            }

            const USIZE_SIZE: usize = size_of::<usize>();

            let len = s.len();
            let align_offset = s.as_ptr().align_offset(USIZE_SIZE);

            // If we wouldn't gain anything from the word-at-a-time implementation, fall
            // back to a scalar loop.
            //
            // We also do this for architectures where `size_of::<usize>()` isn't
            // sufficient alignment for `usize`, because it's a weird edge case.
            if len < USIZE_SIZE || len < align_offset || USIZE_SIZE < align_of::<usize>() {
                return is_ascii_simple(s);
            }

            // We always read the first word unaligned, which means that if
            // `align_offset` is 0, we'd read the same value again for the aligned read.
            let offset_to_aligned = if align_offset == 0 { USIZE_SIZE } else { align_offset };

            let start = s.as_ptr();
            // SAFETY: We verify `len < USIZE_SIZE` above.
            let first_word = unsafe { (start as *const usize).read_unaligned() };

            if contains_nonascii(first_word) {
                return false;
            }
            // We checked this above, somewhat implicitly. Note that `offset_to_aligned`
            // is either `align_offset` or `USIZE_SIZE`, both of are explicitly checked
            // above.
            debug_assert!(offset_to_aligned <= len);

            // SAFETY: word_ptr is the (properly aligned) usize ptr we use to read the
            // middle chunk of the slice.
            let mut word_ptr = unsafe { start.add(offset_to_aligned) as *const usize };

            // `byte_pos` is the byte index of `word_ptr`, used for loop end checks.
            let mut byte_pos = offset_to_aligned;

            // Paranoia check about alignment, since we're about to do a bunch of
            // unaligned loads. In practice this should be impossible barring a bug in
            // `align_offset` though.
            // While this method is allowed to spuriously fail in CTFE, if it doesn't
            // have alignment information it should have given a `usize::MAX` for
            // `align_offset` earlier, sending things through the scalar path instead of
            // this one, so this check should pass if it's reachable.
            debug_assert!(word_ptr.is_aligned_to(align_of::<usize>()));

            // Read subsequent words until the last aligned word, excluding the last
            // aligned word by itself to be done in tail check later, to ensure that
            // tail is always one `usize` at most to extra branch `byte_pos == len`.
            while byte_pos < len - USIZE_SIZE {
                // Sanity check that the read is in bounds
                debug_assert!(byte_pos + USIZE_SIZE <= len);
                // And that our assumptions about `byte_pos` hold.
                debug_assert!(word_ptr.cast::<u8>() == start.wrapping_add(byte_pos));

                // SAFETY: We know `word_ptr` is properly aligned (because of
                // `align_offset`), and we know that we have enough bytes between `word_ptr` and the end
                let word = unsafe { word_ptr.read() };
                if contains_nonascii(word) {
                    return false;
                }

                byte_pos += USIZE_SIZE;
                // SAFETY: We know that `byte_pos <= len - USIZE_SIZE`, which means that
                // after this `add`, `word_ptr` will be at most one-past-the-end.
                word_ptr = unsafe { word_ptr.add(1) };
            }

            // Sanity check to ensure there really is only one `usize` left. This should
            // be guaranteed by our loop condition.
            debug_assert!(byte_pos <= len && len - byte_pos <= USIZE_SIZE);

            // SAFETY: This relies on `len >= USIZE_SIZE`, which we check at the start.
            let last_word = unsafe { (start.add(len - USIZE_SIZE) as *const usize).read_unaligned() };

            !contains_nonascii(last_word)
        }
    )
}

/// 用于 SSE2 向量化 ASCII 检查的块大小（4 次 16 字节的加载）。
#[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
const SSE2_CHUNK_SIZE: usize = 64;

#[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
#[inline]
fn is_ascii_sse2(bytes: &[u8]) -> bool {
    use crate::arch::x86_64::{__m128i, _mm_loadu_si128, _mm_movemask_epi8, _mm_or_si128};

    let (chunks, rest) = bytes.as_chunks::<SSE2_CHUNK_SIZE>();

    for chunk in chunks {
        let ptr = chunk.as_ptr();
        // SAFETY: chunk is 64 bytes. SSE2 is baseline on x86_64.
        let mask = unsafe {
            let a1 = _mm_loadu_si128(ptr as *const __m128i);
            let a2 = _mm_loadu_si128(ptr.add(16) as *const __m128i);
            let b1 = _mm_loadu_si128(ptr.add(32) as *const __m128i);
            let b2 = _mm_loadu_si128(ptr.add(48) as *const __m128i);
            // OR all chunks - if any byte has high bit set, combined will too.
            let combined = _mm_or_si128(_mm_or_si128(a1, a2), _mm_or_si128(b1, b2));
            // Create a mask from the MSBs of each byte.
            // If any byte is >= 128, its MSB is 1, so the mask will be non-zero.
            _mm_movemask_epi8(combined)
        };
        if mask != 0 {
            return false;
        }
    }

    // Handle remaining bytes
    rest.iter().all(|b| b.is_ascii())
}

/// 用于 NEON 向量化 ASCII 检查的块大小（4 次 16 字节的加载）。
#[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
const NEON_CHUNK_SIZE: usize = 64;

/// 单个 NEON 向量的宽度，用来向量化处理被展开的
/// `NEON_CHUNK_SIZE` 循环剩下的尾巴。
#[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
const NEON_VECTOR_SIZE: usize = 16;

#[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
#[inline]
fn is_ascii_neon(bytes: &[u8]) -> bool {
    use crate::arch::aarch64::{vld1q_u8, vmaxvq_u8, vorrq_u8};

    let (chunks, rest) = bytes.as_chunks::<NEON_CHUNK_SIZE>();

    for chunk in chunks {
        let ptr = chunk.as_ptr();
        // SAFETY: chunk is 64 bytes, and `vld1q_u8` has no alignment requirement.
        let max = unsafe {
            let a1 = vld1q_u8(ptr);
            let a2 = vld1q_u8(ptr.add(16));
            let b1 = vld1q_u8(ptr.add(32));
            let b2 = vld1q_u8(ptr.add(48));
            // OR all chunks - if any byte has high bit set, combined will too.
            let combined = vorrq_u8(vorrq_u8(a1, a2), vorrq_u8(b1, b2));
            // `vmaxvq_u8` is a horizontal reduction with a longer latency than
            // `vorrq_u8`, so it runs once per 64 bytes rather than once per load.
            vmaxvq_u8(combined)
        };
        if max >= 128 {
            return false;
        }
    }

    // The unrolled loop above leaves up to 63 bytes, so sweep those a vector at
    // a time before falling back to a byte-at-a-time check.
    let (vectors, rest) = rest.as_chunks::<NEON_VECTOR_SIZE>();

    for vector in vectors {
        // SAFETY: vector is 16 bytes, and `vld1q_u8` has no alignment requirement.
        let max = unsafe { vmaxvq_u8(vld1q_u8(vector.as_ptr())) };
        if max >= 128 {
            return false;
        }
    }

    // Handle remaining bytes
    rest.iter().all(|b| b.is_ascii())
}

/// 使用显式的 SIMD 内建函数，以防止 LLVM 用有问题的代码自动向量化
/// （例如在 x86-64 上逐个提取掩码位的 AVX-512）。
#[cfg(any(
    all(target_arch = "x86_64", target_feature = "sse2"),
    all(target_arch = "aarch64", target_feature = "neon")
))]
#[inline]
#[rustc_allow_const_fn_unstable(const_eval_select)]
const fn is_ascii(bytes: &[u8]) -> bool {
    const USIZE_SIZE: usize = size_of::<usize>();
    const NONASCII_MASK: usize = usize::MAX / 255 * 0x80;

    #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
    const SIMD_MIN_LEN: usize = SSE2_CHUNK_SIZE;
    #[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
    const SIMD_MIN_LEN: usize = NEON_CHUNK_SIZE;

    const_eval_select!(
        @capture { bytes: &[u8] } -> bool:
        if const {
            is_ascii_simple(bytes)
        } else {
            // For small inputs, use usize-at-a-time processing to avoid SSE2 call overhead.
            if bytes.len() < SIMD_MIN_LEN {
                let (chunks, remainder) = bytes.as_chunks::<USIZE_SIZE>();
                for chunk in chunks {
                    let word = usize::from_ne_bytes(*chunk);
                    if (word & NONASCII_MASK) != 0 {
                        return false;
                    }
                }
                return remainder.iter().all(|b| b.is_ascii());
            }

            #[cfg(all(target_arch = "x86_64", target_feature = "sse2"))]
            { is_ascii_sse2(bytes) }
            #[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
            { is_ascii_neon(bytes) }
        }
    )
}

/// 优化为在 `loongarch64` 上使用 `vmskltz.b` 指令的 ASCII 测试。
///
/// 其他平台不太可能从这种代码结构中受益，所以它们
/// 使用 SWAR（在一个寄存器内做 SIMD）技术，按 `usize` 大小的块来检测 ASCII。
#[cfg(all(target_arch = "loongarch64", target_feature = "lsx"))]
#[inline]
const fn is_ascii(bytes: &[u8]) -> bool {
    // Process chunks of 32 bytes at a time in the fast path to enable
    // auto-vectorization and use of `vmskltz.b`. Two 128-bit vector registers
    // can be OR'd together and then the resulting vector can be tested for
    // non-ASCII bytes.
    const CHUNK_SIZE: usize = 32;

    let mut i = 0;

    while i + CHUNK_SIZE <= bytes.len() {
        let chunk_end = i + CHUNK_SIZE;

        // Get LLVM to produce a `vmskltz.b` instruction on loongarch64 which
        // creates a mask from the most significant bit of each byte.
        // ASCII bytes are less than 128 (0x80), so their most significant
        // bit is unset.
        let mut count = 0;
        while i < chunk_end {
            count += bytes[i].is_ascii() as u8;
            i += 1;
        }

        // All bytes should be <= 127 so count is equal to chunk size.
        if count != CHUNK_SIZE as u8 {
            return false;
        }
    }

    // Process the remaining `bytes.len() % N` bytes.
    let mut is_ascii = true;
    while i < bytes.len() {
        is_ascii &= bytes[i].is_ascii();
        i += 1;
    }

    is_ascii
}
