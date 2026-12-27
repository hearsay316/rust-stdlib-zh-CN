//! 用于 `str` 基本类型（语言自带的最基础的类型）的工具。
//!
//! *[另见 `str` 基本类型](str)。*

#![stable(feature = "rust1", since = "1.0.0")]
// Many of the usings in this module are only used in the test configuration.
// It's cleaner to just turn off the unused_imports warning than to fix them.
#![allow(unused_imports)]

use core::borrow::{Borrow, BorrowMut};
use core::iter::FusedIterator;
use core::mem::MaybeUninit;
#[stable(feature = "encode_utf16", since = "1.8.0")]
pub use core::str::EncodeUtf16;
#[stable(feature = "split_ascii_whitespace", since = "1.34.0")]
pub use core::str::SplitAsciiWhitespace;
#[stable(feature = "split_inclusive", since = "1.51.0")]
pub use core::str::SplitInclusive;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::str::SplitWhitespace;
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::str::pattern;
use core::str::pattern::{DoubleEndedSearcher, Pattern, ReverseSearcher, Searcher, Utf8Pattern};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::str::{Bytes, CharIndices, Chars, from_utf8, from_utf8_mut};
#[stable(feature = "str_escape", since = "1.34.0")]
pub use core::str::{EscapeDebug, EscapeDefault, EscapeUnicode};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::str::{FromStr, Utf8Error};
#[allow(deprecated)]
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::str::{Lines, LinesAny};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::str::{MatchIndices, RMatchIndices};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::str::{Matches, RMatches};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::str::{ParseBoolError, from_utf8_unchecked, from_utf8_unchecked_mut};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::str::{RSplit, Split};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::str::{RSplitN, SplitN};
#[stable(feature = "rust1", since = "1.0.0")]
pub use core::str::{RSplitTerminator, SplitTerminator};
#[stable(feature = "utf8_chunks", since = "1.79.0")]
pub use core::str::{Utf8Chunk, Utf8Chunks};
#[unstable(feature = "str_from_raw_parts", issue = "119206")]
pub use core::str::{from_raw_parts, from_raw_parts_mut};
use core::unicode::conversions;
use core::{mem, ptr};

use crate::borrow::ToOwned;
use crate::boxed::Box;
use crate::slice::{Concat, Join, SliceIndex};
use crate::string::String;
use crate::vec::Vec;

/// 注意：这里的 `Concat<str>` 中的 `str` 并没有什么实际含义。
/// trait（规定类型需提供哪些能力的约定）的这个类型参数，只是为了让另一个 impl（实现）能够存在才设的。
#[cfg(not(no_global_oom_handling))]
#[unstable(feature = "slice_concat_ext", issue = "none", reason = "implementation detail")]
impl<S: Borrow<str>> Concat<str> for [S] {
    type Output = String;

    fn concat(slice: &Self) -> String {
        Join::join(slice, "")
    }
}

#[cfg(not(no_global_oom_handling))]
#[unstable(feature = "slice_concat_ext", issue = "none", reason = "implementation detail")]
impl<S: Borrow<str>> Join<&str> for [S] {
    type Output = String;

    fn join(slice: &Self, sep: &str) -> String {
        // SAFETY: slice can be borrowed as `[&str]` and sep is `&str`, both are valid UTF-8,
        // so the returned `Vec<u8>` of `join_generic_copy` is also valid UTF-8.
        unsafe { String::from_utf8_unchecked(join_generic_copy(slice, sep.as_bytes())) }
    }
}

#[cfg(not(no_global_oom_handling))]
macro_rules! specialize_for_lengths {
    ($separator:expr, $target:expr, $iter:expr; $($num:expr),*) => {{
        let mut target = $target;
        let iter = $iter;
        let sep_bytes = $separator;
        match $separator.len() {
            $(
                // loops with hardcoded sizes run much faster
                // specialize the cases with small separator lengths
                $num => {
                    for s in iter {
                        copy_slice_and_advance!(target, sep_bytes);
                        let content_bytes = s.borrow().as_ref();
                        copy_slice_and_advance!(target, content_bytes);
                    }
                },
            )*
            _ => {
                // arbitrary non-zero size fallback
                for s in iter {
                    copy_slice_and_advance!(target, sep_bytes);
                    let content_bytes = s.borrow().as_ref();
                    copy_slice_and_advance!(target, content_bytes);
                }
            }
        }
        target
    }}
}

#[cfg(not(no_global_oom_handling))]
macro_rules! copy_slice_and_advance {
    ($target:expr, $bytes:expr) => {
        let len = $bytes.len();
        let (head, tail) = { $target }.split_at_mut(len);
        head.copy_from_slice($bytes);
        $target = tail;
    };
}

// Optimized join implementation that works for both Vec<T> (T: Copy) and String's inner vec
// Currently (2018-05-13) there is a bug with type inference and specialization (see issue #36262)
// For this reason SliceConcat<T> is not specialized for T: Copy and SliceConcat<str> is the
// only user of this function. It is left in place for the time when that is fixed.
//
// the bounds for String-join are S: Borrow<str> and for Vec-join Borrow<[T]>
// [T] and str both impl AsRef<[T]> for some T
// => s.borrow().as_ref() and we always have slices
//
// # Safety notes
//
// `Borrow` is a safe trait, and implementations are not required
// to be deterministic. An inconsistent `Borrow` implementation could return slices
// of different lengths on consecutive calls (e.g. by using interior mutability).
//
// This implementation calls `borrow()` multiple times:
// 1. To calculate `reserved_len`, all elements are borrowed once.
// 2. All elements, except the first, are borrowed a second time when building the mapped iterator.
//
// Risks and Mitigations:
// - If elements 2..N GROW on their second borrow, the target slice bounds set by `checked_sub`
//   means that `split_at_mut` inside `copy_slice_and_advance!` will correctly panic.
// - If elements SHRINK on their second borrow, the spare space is never written, and the final
//   length set via `set_len` masks trailing uninitialized bytes.
#[cfg(not(no_global_oom_handling))]
fn join_generic_copy<B, T, S>(slice: &[S], sep: &[T]) -> Vec<T>
where
    T: Copy,
    B: AsRef<[T]> + ?Sized,
    S: Borrow<B>,
{
    let sep_len = sep.len();
    let mut iter = slice.iter();

    // the first slice is the only one without a separator preceding it
    // we take care to only borrow this once during the length calculation
    // to avoid inconsistent Borrow implementations from breaking our assumptions
    let first = match iter.next() {
        Some(first) => first.borrow().as_ref(),
        None => return vec![],
    };

    // compute the exact total length of the joined Vec
    // if the `len` calculation overflows, we'll panic
    // we would have run out of memory anyway and the rest of the function requires
    // the entire Vec pre-allocated for safety
    let reserved_len = sep_len
        .checked_mul(iter.len())
        .and_then(|n| n.checked_add(first.len()))
        .and_then(|n| {
            // iter starts from the second element as we've already taken the first
            // it's cloned so we can reuse the same iterator below
            iter.clone().map(|s| s.borrow().as_ref().len()).try_fold(n, usize::checked_add)
        })
        .expect("attempt to join into collection with len > usize::MAX");

    // prepare an uninitialized buffer
    let mut result = Vec::with_capacity(reserved_len);
    debug_assert!(result.capacity() >= reserved_len);

    result.extend_from_slice(first);

    let pos = result.len();
    debug_assert!(reserved_len >= pos);

    // SAFETY: The size of remaining spare is at least `reserved_len - pos`.
    let target = unsafe { result.spare_capacity_mut().get_unchecked_mut(..reserved_len - pos) };

    // Convert the separator and slices to slices of MaybeUninit
    // to simplify implementation in specialize_for_lengths.
    // SAFETY: `sep` is a slice of `T`, so `sep.as_ptr().cast()` is a valid pointer,
    // and `sep.len()` is the number of elements in the slice, so `from_raw_parts` is safe.
    let sep_uninit = unsafe { core::slice::from_raw_parts(sep.as_ptr().cast(), sep.len()) };
    let iter_uninit = iter.map(|it| {
        let it = it.borrow().as_ref();
        // SAFETY: `it` is a slice of `T`, so `it.as_ptr().cast()` is a valid pointer,
        // and `it.len()` is the number of elements in the slice, so `from_raw_parts` is safe.
        unsafe { core::slice::from_raw_parts(it.as_ptr().cast(), it.len()) }
    });

    // copy separator and slices over without bounds checks.
    // `specialize_for_lengths!` internally calls `s.borrow()`, but because it uses
    // the bounds-checked `split_at_mut` any misbehaving implementation
    // will not write out of bounds.
    let remain = specialize_for_lengths!(sep_uninit, target, iter_uninit; 0, 1, 2, 3, 4);

    // A weird borrow implementation may return different
    // slices for the length calculation and the actual copy.
    // Make sure we don't expose uninitialized bytes to the caller.
    let result_len = reserved_len - remain.len();
    // SAFETY: `result_len` is less than `reserved_len`, and all elements in `0..result_len` are initialized.
    unsafe {
        result.set_len(result_len);
    }

    result
}

/// 处理词尾 sigma（希腊字母在词尾时的小写形式）的辅助函数
#[cfg(not(no_global_oom_handling))]
fn map_uppercase_sigma(from: &str, i: usize) -> char {
    fn case_ignorable_then_cased<I: Iterator<Item = char>>(iter: I) -> bool {
        match iter.skip_while(|&c| c.is_case_ignorable()).next() {
            Some(c) => c.is_cased(),
            None => false,
        }
    }

    // See https://www.unicode.org/versions/latest/core-spec/chapter-3/#G54277
    // for the definition of `Final_Sigma`.
    let is_word_final = case_ignorable_then_cased(from[..i].chars().rev())
        && !case_ignorable_then_cased(from[i + const { 'Σ'.len_utf8() }..].chars());
    if is_word_final { 'ς' } else { 'σ' }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Borrow<str> for String {
    #[inline]
    fn borrow(&self) -> &str {
        &self[..]
    }
}

#[stable(feature = "string_borrow_mut", since = "1.36.0")]
impl BorrowMut<str> for String {
    #[inline]
    fn borrow_mut(&mut self) -> &mut str {
        &mut self[..]
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl ToOwned for str {
    type Owned = String;

    #[inline]
    fn to_owned(&self) -> String {
        // SAFETY: `self` is a valid UTF-8 str.
        unsafe { String::from_utf8_unchecked(self.as_bytes().to_owned()) }
    }

    #[inline]
    fn clone_into(&self, target: &mut String) {
        target.clear();
        target.push_str(self);
    }
}

/// 字符串切片的方法。
impl str {
    /// 把 `Box<str>` 转换成 `Box<[u8]>`，既不复制，也不分配内存。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "this is a string";
    /// let boxed_str = s.to_owned().into_boxed_str();
    /// let boxed_bytes = boxed_str.into_boxed_bytes();
    /// assert_eq!(*boxed_bytes, *s.as_bytes());
    /// ```
    #[rustc_allow_incoherent_impl]
    #[stable(feature = "str_box_extras", since = "1.20.0")]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[inline]
    pub fn into_boxed_bytes(self: Box<Self>) -> Box<[u8]> {
        self.into()
    }

    /// 把所有匹配某个模式（要查找的内容）的地方替换成另一个字符串。
    ///
    /// `replace` 会创建一个新的 [`String`]，并把这个字符串切片里的数据复制进去。
    /// 在复制的同时，它会试着找出与模式匹配的地方。如果找到了，就
    /// 把它们替换成用来替换的那个字符串切片。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "this is old";
    ///
    /// assert_eq!("this is new", s.replace("old", "new"));
    /// assert_eq!("than an old", s.replace("is", "an"));
    /// ```
    ///
    /// 当模式匹配不到任何内容时，它会把这个字符串切片作为 [`String`] 返回：
    ///
    /// ```
    /// let s = "this is old";
    /// assert_eq!(s, s.replace("cookie monster", "little lamb"));
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[must_use = "this returns the replaced string as a new allocation, \
                  without modifying the original"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn replace<P: Pattern>(&self, from: P, to: &str) -> String {
        // Fast path for replacing a single ASCII character with another.
        if let Some(from_byte) = match from.as_utf8_pattern() {
            Some(Utf8Pattern::StringPattern(s)) => match s.as_bytes() {
                [from_byte] => Some(*from_byte),
                _ => None,
            },
            Some(Utf8Pattern::CharPattern(c)) => c.as_ascii().map(|ascii_char| ascii_char.to_u8()),
            _ => None,
        } {
            if let [to_byte] = to.as_bytes() {
                // SAFETY: `self` is a valid UTF-8 str, `from_byte` and `to_byte` are ASCII bytes.
                return unsafe { replace_ascii(self.as_bytes(), from_byte, *to_byte) };
            }
        }
        // Set result capacity to self.len() when from.len() <= to.len()
        let default_capacity = match from.as_utf8_pattern() {
            Some(Utf8Pattern::StringPattern(s)) if s.len() <= to.len() => self.len(),
            Some(Utf8Pattern::CharPattern(c)) if c.len_utf8() <= to.len() => self.len(),
            _ => 0,
        };
        let mut result = String::with_capacity(default_capacity);
        let mut last_end = 0;
        for (start, part) in self.match_indices(from) {
            // SAFETY: `last_end` does not exceed `start`, and `start` does not exceed `self.len()`.
            // Therefore, `last_end..start` is within bounds of `self`.
            // For each iteration, `last_end` and `start` lie on UTF-8 sequence boundaries.
            result.push_str(unsafe { self.get_unchecked(last_end..start) });
            result.push_str(to);
            last_end = start + part.len();
        }
        // SAFETY: `last_end` is the start of the remaining unmatched suffix of `self`.
        // It is 0 or the end of a match returned by `match_indices`, so it is
        // a UTF-8 boundary within `self`. `self.len()` is also a UTF-8 boundary.
        result.push_str(unsafe { self.get_unchecked(last_end..self.len()) });
        result
    }

    /// 把前 N 处匹配某个模式（要查找的内容）的地方替换成另一个字符串。
    ///
    /// `replacen` 会创建一个新的 [`String`]，并把这个字符串切片里的数据复制进去。
    /// 在复制的同时，它会试着找出与模式匹配的地方。如果找到了，就
    /// 把它们替换成用来替换的那个字符串切片，最多替换 `count` 次。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "foo foo 123 foo";
    /// assert_eq!("new new 123 foo", s.replacen("foo", "new", 2));
    /// assert_eq!("faa fao 123 foo", s.replacen('o', "a", 3));
    /// assert_eq!("foo foo new23 foo", s.replacen(char::is_numeric, "new", 1));
    /// ```
    ///
    /// 当模式匹配不到任何内容时，它会把这个字符串切片作为 [`String`] 返回：
    ///
    /// ```
    /// let s = "this is old";
    /// assert_eq!(s, s.replacen("cookie monster", "little lamb", 10));
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[doc(alias = "replace_first")]
    #[must_use = "this returns the replaced string as a new allocation, \
                  without modifying the original"]
    #[stable(feature = "str_replacen", since = "1.16.0")]
    pub fn replacen<P: Pattern>(&self, pat: P, to: &str, count: usize) -> String {
        // Hope to reduce the times of re-allocation
        let mut result = String::with_capacity(32);
        let mut last_end = 0;
        for (start, part) in self.match_indices(pat).take(count) {
            // SAFETY: `last_end` does not exceed `start`, and `start` does not exceed `self.len()`.
            // Therefore, `last_end..start` is within bounds of `self`.
            // For each iteration, `last_end` and `start` lie on UTF-8 sequence boundaries.
            result.push_str(unsafe { self.get_unchecked(last_end..start) });
            result.push_str(to);
            last_end = start + part.len();
        }
        // SAFETY: `last_end` is the start of the remaining suffix of `self`.
        // It is 0 or the end of a match returned by `match_indices`, so it is
        // a UTF-8 boundary within `self`. `self.len()` is also a UTF-8 boundary.
        result.push_str(unsafe { self.get_unchecked(last_end..self.len()) });
        result
    }

    /// 以新的 [`String`] 的形式，返回这个字符串切片对应的小写形式。
    ///
    /// “小写”是按照
    /// Unicode 标准的[第 3 章（一致性）](https://www.unicode.org/versions/latest/core-spec/chapter-3/#G34432)
    /// 中的规定来定义的。
    ///
    /// 由于有些字符在改变大小写时
    /// 会变成多个字符，所以这个函数返回一个 [`String`]，而不是就地
    /// 修改传入的参数。
    ///
    /// 与 [`char::to_lowercase()`] 不同，这个方法能完整处理
    /// 希腊字母 sigma 那种取决于上下文的大小写规则。不过，和那个方法一样，它不处理跟特定语言环境相关的
    /// 大小写规则，比如土耳其语和阿塞拜疆语里的 I/ı/İ/i。要了解
    /// 更多信息，请看它的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let s = "HELLO WORLD";
    ///
    /// assert_eq!("hello world", s.to_lowercase());
    /// ```
    ///
    /// 一些不太直观的例子，和 sigma 有关：
    ///
    /// ```
    /// let sigma = "Σ";
    ///
    /// assert_eq!("σ", sigma.to_lowercase());
    ///
    /// // but at the end of a word, it's ς, not σ:
    /// let odysseus = "ὈΔΥΣΣΕΎΣ";
    ///
    /// assert_eq!("ὀδυσσεύς", odysseus.to_lowercase());
    ///
    /// let odysseus_king_of_ithaca = "Ο ΟΔΥΣΣΈΑΣ ΒΑΣΙΛΙΆΣ ΤΗΣ ΙΘΆΚΗΣ";
    ///
    /// assert_eq!("ο οδυσσέας βασιλιάς της ιθάκης", odysseus_king_of_ithaca.to_lowercase());
    /// ```
    ///
    /// 没有大小写之分的语言不会改变：
    ///
    /// ```
    /// let new_year = "农历新年";
    ///
    /// assert_eq!(new_year, new_year.to_lowercase());
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[must_use = "this returns the lowercase string as a new String, \
                  without modifying the original"]
    #[stable(feature = "unicode_case_mapping", since = "1.2.0")]
    pub fn to_lowercase(&self) -> String {
        // SAFETY: `to_ascii_lowercase` preserves ASCII bytes, so the converted
        // prefix remains valid UTF-8.
        let (mut s, rest) = unsafe { convert_while_ascii(self, u8::to_ascii_lowercase) };

        let prefix_len = s.len();

        for (i, c) in rest.char_indices() {
            if c == 'Σ' {
                // Σ maps to σ, except at the end of a word where it maps to ς.
                // This is the only conditional (contextual) but language-independent mapping
                // in `SpecialCasing.txt`,
                // so hard-code it rather than have a generic "condition" mechanism.
                // See https://github.com/rust-lang/rust/issues/26035
                let sigma_lowercase = map_uppercase_sigma(self, prefix_len + i);
                s.push(sigma_lowercase);
            } else {
                match conversions::to_lower(c) {
                    [a, '\0', _] => s.push(a),
                    [a, b, '\0'] => {
                        s.push(a);
                        s.push(b);
                    }
                    [a, b, c] => {
                        s.push(a);
                        s.push(b);
                        s.push(c);
                    }
                }
            }
        }
        s
    }

    /// 返回这个字符串切片对应的 titlecase（首字母大写）形式，这里假定它
    /// 表示的是单个单词，结果作为
    /// 一个新的 [`String`] 返回。
    ///
    /// 简单来说，就是把第一个有大小写之分的字母
    /// 转成大写（用 [`char::to_titlecase()`]），再把后面的内容全部转成小写。
    ///
    /// “Titlecase”是按照
    /// Unicode 标准的[第 3 章（一致性）](https://www.unicode.org/versions/latest/core-spec/chapter-3/#G34082)
    /// 中的规定来定义的。
    ///
    /// 由于有些字符在改变大小写时
    /// 会变成多个字符，所以这个函数返回一个 [`String`]，而不是就地
    /// 修改传入的参数。
    ///
    /// 与 [`char::to_lowercase()`] 不同，这个方法能完整处理
    /// 希腊字母 sigma 那种取决于上下文的大小写规则。不过，和那个方法一样，它不处理跟特定语言环境相关的
    /// 大小写规则，比如土耳其语和阿塞拜疆语里的 I/ı/İ/i。要了解
    /// 更多信息，请看它的文档。
    ///
    /// 这个方法不会做任何形式的分词（把一串文字切分成一个个单词）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(word_to_titlecase)]
    /// let s = "HELLO WORLD";
    ///
    /// assert_eq!("Hello world", s.word_to_titlecase());
    /// ```
    ///
    /// 第一个*有大小写之分*的字母会被转成大写：
    ///
    /// ```
    /// #![feature(word_to_titlecase)]
    /// let the_night_before_christmas = "'twas";
    ///
    /// assert_eq!("'Twas", the_night_before_christmas.word_to_titlecase());
    /// ```
    ///
    /// 没有大小写之分的语言不会改变：
    ///
    /// ```
    /// #![feature(word_to_titlecase)]
    /// let new_year = "农历新年";
    ///
    /// assert_eq!(new_year, new_year.word_to_titlecase());
    /// ```
    ///
    /// 格鲁吉亚语的大写字母（"Mtavruli"）不会用在 titlecase 形式中：
    ///
    /// ```
    /// #![feature(word_to_titlecase)]
    /// let georgian = "ერთობაშია";
    ///
    /// assert_eq!(georgian, georgian.word_to_titlecase());
    /// ```
    ///
    /// 由于不做分词，
    /// 所以整个字符串里只有第一个有大小写之分的字母会被转成大写：
    ///
    /// ```
    /// #![feature(word_to_titlecase)]
    /// let blazingly_fast = "ferris and I";
    ///
    /// assert_eq!("Ferris and i", blazingly_fast.word_to_titlecase());
    /// ```
    ///
    /// 一些不太直观的例子，和 sigma 有关：
    ///
    /// ```
    /// #![feature(word_to_titlecase)]
    /// let odysseus = "ὈΔΥΣΣΕΎΣ";
    ///
    /// assert_eq!("Ὀδυσσεύς", odysseus.word_to_titlecase());
    ///
    /// let odysseus_king_of_ithaca = "Ο ΟΔΥΣΣΈΑΣ ΒΑΣΙΛΙΆΣ ΤΗΣ ΙΘΆΚΗΣ";
    ///
    /// assert_eq!("Ο οδυσσέας βασιλιάς της ιθάκης", odysseus_king_of_ithaca.word_to_titlecase());
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[must_use = "this returns the titlecase word as a new String, \
                  without modifying the original"]
    #[unstable(feature = "word_to_titlecase", issue = "166361")]
    pub fn word_to_titlecase(&self) -> String {
        let mut s = String::with_capacity(self.len());
        let mut chars = self.char_indices();

        // The first cased character is title-cased; leading uncased characters pass through.
        'until_first_cased_char: for (_, c) in chars.by_ref() {
            if c.is_cased() {
                s.extend(c.to_titlecase());
                break 'until_first_cased_char;
            } else {
                s.push(c);
            }
        }

        // Everything after the first cased character is lower-cased. Use the ASCII fast
        // path (auto-vectorized) for its ASCII prefix, mirroring `to_lowercase`.
        let remainder = chars.as_str();
        let rest_start = self.len() - remainder.len();
        // SAFETY: `to_ascii_lowercase` preserves ASCII bytes, so the prefix stays valid UTF-8.
        let (ascii, rest) = unsafe { convert_while_ascii(remainder, u8::to_ascii_lowercase) };
        s.push_str(&ascii);
        let prefix_len = rest_start + ascii.len();

        for (i, c) in rest.char_indices() {
            if c == 'Σ' {
                // Σ maps to σ, except at the end of a word where it maps to ς.
                // This is the only conditional (contextual) but language-independent mapping
                // in `SpecialCasing.txt`,
                // so hard-code it rather than have a generic "condition" mechanism.
                // See https://github.com/rust-lang/rust/issues/26035
                let sigma_lowercase = map_uppercase_sigma(self, prefix_len + i);
                s.push(sigma_lowercase);
            } else {
                match conversions::to_lower(c) {
                    [a, '\0', _] => s.push(a),
                    [a, b, '\0'] => {
                        s.push(a);
                        s.push(b);
                    }
                    [a, b, c] => {
                        s.push(a);
                        s.push(b);
                        s.push(c);
                    }
                }
            }
        }

        s
    }

    /// 以新的 [`String`] 的形式，返回这个字符串切片对应的大写形式。
    ///
    /// “大写”是按照
    /// Unicode 标准的[第 3 章（一致性）](https://www.unicode.org/versions/latest/core-spec/chapter-3/#G34431)
    /// 中的规定来定义的。
    ///
    /// 由于有些字符在改变大小写时
    /// 会变成多个字符，所以这个函数返回一个 [`String`]，而不是就地
    /// 修改传入的参数。
    ///
    /// 和 [`char::to_uppercase()`] 一样，这个方法不处理跟特定语言相关的
    /// 大小写规则，比如土耳其语和阿塞拜疆语里的 I/ı/İ/i。要了解
    /// 更多信息，请看那个方法的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let s = "hello world";
    ///
    /// assert_eq!("HELLO WORLD", s.to_uppercase());
    /// ```
    ///
    /// 不分大小写的文字（书写系统）不会改变：
    ///
    /// ```
    /// let new_year = "农历新年";
    ///
    /// assert_eq!(new_year, new_year.to_uppercase());
    /// ```
    ///
    /// 一个字符可能变成多个：
    /// ```
    /// let s = "tschüß";
    ///
    /// assert_eq!("TSCHÜSS", s.to_uppercase());
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[must_use = "this returns the uppercase string as a new String, \
                  without modifying the original"]
    #[stable(feature = "unicode_case_mapping", since = "1.2.0")]
    pub fn to_uppercase(&self) -> String {
        // SAFETY: `to_ascii_uppercase` preserves ASCII bytes, so the converted
        // prefix remains valid UTF-8.
        let (mut s, rest) = unsafe { convert_while_ascii(self, u8::to_ascii_uppercase) };

        for c in rest.chars() {
            match conversions::to_upper(c) {
                [a, '\0', _] => s.push(a),
                [a, b, '\0'] => {
                    s.push(a);
                    s.push(b);
                }
                [a, b, c] => {
                    s.push(a);
                    s.push(b);
                    s.push(c);
                }
            }
        }
        s
    }

    /// 以新的 [`String`] 的形式，返回这个字符串切片经过大小写折叠（case folding）之后的结果。
    ///
    /// 大小写折叠是一种转换，它的结果大多和小写形式一样，目的是用来
    /// 做不区分大小写的字符串比较。折叠后的字符串通常不应该
    /// 直接展示给用户。
    ///
    /// 关于大小写折叠的精确定义，请参见
    /// Unicode 标准的[第 3 章（一致性）](https://www.unicode.org/versions/latest/core-spec/chapter-3/#G63737)
    /// 中的规定来定义的。
    ///
    /// 由于有些字符在做大小写折叠时会变成多个字符，
    /// 所以这个函数返回一个 [`String`]，而不是就地修改传入的参数。
    ///
    /// 这个函数不做任何[规范化][normalization]（normalization，例如 NFC 这种形式），所以看起来一样、意思也一样的字符串，
    /// 折叠后的结果仍可能不同。例如，`"Å"`（U+00C5，上面带圆圈的大写拉丁字母 A，LATIN CAPITAL LETTER A WITH RING ABOVE）
    /// 会被认为和 `"Å"`（A 后面跟着 U+030A，一个加在前一个字符上方的圆圈符号，COMBINING RING ABOVE）不是同一个字符串，
    /// 尽管 Unicode 认为它们是规范化等价的（按规定，两者可以算作相同）。
    ///
    /// 和 [`char::to_casefold_unnormalized()`] 一样，这个方法不处理跟特定语言相关的
    /// 大小写规则，比如土耳其语和阿塞拜疆语里的 I/ı/İ/i。要了解
    /// 更多信息，请看那个方法的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(casefold)]
    /// let s0 = "HELLO";
    /// let s1 = "Hello";
    ///
    /// assert_eq!(s0.to_casefold_unnormalized(), s1.to_casefold_unnormalized());
    /// assert_eq!(s0.to_casefold_unnormalized(), "hello")
    /// ```
    ///
    /// 不分大小写的文字（书写系统）不会改变：
    ///
    /// ```
    /// #![feature(casefold)]
    /// let new_year = "农历新年";
    ///
    /// assert_eq!(new_year, new_year.to_casefold_unnormalized());
    /// ```
    ///
    /// 一个字符可能变成多个：
    ///
    /// ```
    /// #![feature(casefold)]
    /// let s0 = "TSCHÜẞ";
    /// let s1 = "TSCHÜSS";
    /// let s2 = "tschüß";
    ///
    /// assert_eq!(s0.to_casefold_unnormalized(), s1.to_casefold_unnormalized());
    /// assert_eq!(s0.to_casefold_unnormalized(), s2.to_casefold_unnormalized());
    /// assert_eq!(s0.to_casefold_unnormalized(), "tschüss");
    /// ```
    ///
    /// 不会做 NFC [规范化][normalization]：
    ///
    /// ```rust
    /// #![feature(casefold)]
    /// // These two strings are visually and semantically identical...
    /// let comp = "Å";
    /// let decomp = "Å";
    ///
    /// // ... but not codepoint-for-codepoint equal.
    /// assert_eq!(comp, "\u{C5}");
    /// assert_eq!(decomp, "A\u{030A}");
    ///
    /// // Their case-foldings are likewise unequal:
    /// assert_eq!(comp.to_casefold_unnormalized(), "\u{E5}");
    /// assert_eq!(decomp.to_casefold_unnormalized(), "a\u{030A}");
    /// ```
    ///
    /// [normalization]: https://www.unicode.org/faq/normalization.html
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[must_use = "this returns the case-folded string as a new String, \
                  without modifying the original"]
    #[unstable(feature = "casefold", issue = "157000")]
    pub fn to_casefold_unnormalized(&self) -> String {
        // SAFETY: `to_ascii_lowercase` preserves ASCII bytes, so the converted
        // prefix remains valid UTF-8.
        let (mut s, rest) = unsafe { convert_while_ascii(self, u8::to_ascii_lowercase) };

        for c in rest.chars() {
            match conversions::to_casefold(c) {
                [a, '\0', _] => s.push(a),
                [a, b, '\0'] => {
                    s.push(a);
                    s.push(b);
                }
                [a, b, c] => {
                    s.push(a);
                    s.push(b);
                    s.push(c);
                }
            }
        }
        s
    }

    /// 把 [`Box<str>`] 转换成 [`String`]，既不复制，也不分配内存。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let string = String::from("birthday gift");
    /// let boxed_str = string.clone().into_boxed_str();
    ///
    /// assert_eq!(boxed_str.into_string(), string);
    /// ```
    #[stable(feature = "box_str", since = "1.4.0")]
    #[rustc_allow_incoherent_impl]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[inline]
    pub fn into_string(self: Box<Self>) -> String {
        let slice = Box::<[u8]>::from(self);
        // SAFETY: `slice` is a valid UTF-8 sequence because it is created from a `Box<str>`.
        unsafe { String::from_utf8_unchecked(slice.into_vec()) }
    }

    /// 把一个字符串重复 `n` 次，创建出一个新的 [`String`]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果算出来的容量会溢出（超出所能表示的最大值），这个函数就会 panic（程序出错并中止当前操作）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// assert_eq!("abc".repeat(4), String::from("abcabcabcabc"));
    /// ```
    ///
    /// 溢出时引发 panic：
    ///
    /// ```should_panic
    /// // this will panic at runtime
    /// let huge = "0123456789abcdef".repeat(usize::MAX);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[must_use]
    #[stable(feature = "repeat_str", since = "1.16.0")]
    #[inline]
    pub fn repeat(&self, n: usize) -> String {
        // SAFETY: The created Vec<u8> is valid UTF-8 because `self` is str.
        unsafe { String::from_utf8_unchecked(self.as_bytes().repeat(n)) }
    }

    /// 返回这个字符串的一份副本，其中每个字符
    /// 都换成了它对应的 ASCII 大写形式。
    ///
    /// ASCII 字母 'a' 到 'z' 会换成 'A' 到 'Z'，
    /// 但非 ASCII 的字母保持不变。
    ///
    /// 要想就地改成大写（直接修改原来的值，而不是复制一份），请使用 [`make_ascii_uppercase`]。
    ///
    /// 如果除了 ASCII 字符之外，还想把非 ASCII 字符也改成大写，请使用
    /// [`to_uppercase`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "Grüße, Jürgen ❤";
    ///
    /// assert_eq!("GRüßE, JüRGEN ❤", s.to_ascii_uppercase());
    /// ```
    ///
    /// [`make_ascii_uppercase`]: str::make_ascii_uppercase
    /// [`to_uppercase`]: #method.to_uppercase
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[must_use = "to uppercase the value in-place, use `make_ascii_uppercase()`"]
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[inline]
    pub fn to_ascii_uppercase(&self) -> String {
        let bytes = self.as_bytes().to_ascii_uppercase();
        // SAFETY: ASCII case conversion only maps a-z to A-Z and leaves
        // all other bytes unchanged as valid UTF-8
        unsafe { String::from_utf8_unchecked(bytes) }
    }

    /// 返回这个字符串的一份副本，其中每个字符
    /// 都换成了它对应的 ASCII 小写形式。
    ///
    /// ASCII 字母 'A' 到 'Z' 会换成 'a' 到 'z'，
    /// 但非 ASCII 的字母保持不变。
    ///
    /// 要想就地改成小写（直接修改原来的值，而不是复制一份），请使用 [`make_ascii_lowercase`]。
    ///
    /// 如果除了 ASCII 字符之外，还想把非 ASCII 字符也改成小写，请使用
    /// [`to_lowercase`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = "Grüße, Jürgen ❤";
    ///
    /// assert_eq!("grüße, jürgen ❤", s.to_ascii_lowercase());
    /// ```
    ///
    /// [`make_ascii_lowercase`]: str::make_ascii_lowercase
    /// [`to_lowercase`]: #method.to_lowercase
    #[cfg(not(no_global_oom_handling))]
    #[rustc_allow_incoherent_impl]
    #[must_use = "to lowercase the value in-place, use `make_ascii_lowercase()`"]
    #[stable(feature = "ascii_methods_on_intrinsics", since = "1.23.0")]
    #[inline]
    pub fn to_ascii_lowercase(&self) -> String {
        let bytes = self.as_bytes().to_ascii_lowercase();
        // SAFETY: ASCII case conversion only maps A-Z to a-z and leaves
        // all other bytes unchanged as valid UTF-8
        unsafe { String::from_utf8_unchecked(bytes) }
    }
}

/// 把一个盒装的字节切片转换成盒装的字符串切片，不检查
/// 这个字符串是不是有效的 UTF-8。
///
/// # <a id="safety"></a>安全要求
///
/// * 传入的字节必须是有效的 UTF-8 序列。
///
/// # <a id="examples"></a>示例
///
/// ```
/// let smile_utf8 = Box::new([226, 152, 186]);
/// let smile = unsafe { std::str::from_boxed_utf8_unchecked(smile_utf8) };
///
/// assert_eq!("☺", &*smile);
/// ```
#[stable(feature = "str_box_extras", since = "1.20.0")]
#[must_use]
#[inline]
pub unsafe fn from_boxed_utf8_unchecked(v: Box<[u8]>) -> Box<str> {
    // SAFETY: Upheld by caller.
    unsafe { Box::from_raw(Box::into_raw(v) as *mut str) }
}

/// 内部使用；和 `from_boxed_utf8_unchecked` 相同，但适用于任何分配器。这个名字
/// 如果原样公开（设为 `pub`），多半不太合适。
#[must_use]
#[inline]
#[cfg(not(no_global_oom_handling))]
pub(crate) unsafe fn from_boxed_utf8_unchecked_in<A: crate::alloc::Allocator>(
    v: Box<[u8], A>,
) -> Box<str, A> {
    let (ptr, alloc) = Box::into_raw_with_allocator(v);
    // SAFETY: Upheld by caller.
    unsafe { Box::from_raw_in(ptr as *mut str, alloc) }
}

/// 通过调用 `convert` 函数，转换 `s` 开头的 ASCII 字节。
///
/// 为了获得更好的平均性能，转换是分块进行的，每块有 `2*size_of::<usize>()` 个字节。
///
/// 返回一个元组（把几个值打包成一组），里面是转换过的前缀，以及从
/// 第一个非 ASCII 字符开始的剩余部分。
///
/// 这个函数之所以是公开的，只是为了能在代码生成测试（codegen test，检查编译器实际生成出来的代码）里验证它，
/// 见 `issue-123712-str-to-lower-autovectorization.rs`。
///
/// # <a id="safety"></a>安全要求
///
/// 对于每一个 ASCII 输入字节，`convert` 都必须返回一个 ASCII 字节。
#[unstable(feature = "str_internals", issue = "none")]
#[doc(hidden)]
#[inline]
#[cfg(not(no_global_oom_handling))]
pub unsafe fn convert_while_ascii(s: &str, convert: fn(&u8) -> u8) -> (String, &str) {
    // Process the input in chunks of 16 bytes to enable auto-vectorization.
    // Previously the chunk size depended on the size of `usize`,
    // but on 32-bit platforms with sse or neon is also the better choice.
    // The only downside on other platforms would be a bit more loop-unrolling.
    const N: usize = 16;

    let mut slice = s.as_bytes();
    let mut out = Vec::with_capacity(slice.len());
    let mut out_slice = out.spare_capacity_mut();

    let mut ascii_prefix_len = 0_usize;
    let mut is_ascii = [false; N];

    while slice.len() >= N {
        // SAFETY: checked in loop condition
        let chunk = unsafe { slice.get_unchecked(..N) };
        // SAFETY: out_slice has at least same length as input slice and gets sliced with the same offsets
        let out_chunk = unsafe { out_slice.get_unchecked_mut(..N) };

        for j in 0..N {
            is_ascii[j] = chunk[j] <= 127;
        }

        // Auto-vectorization for this check is a bit fragile, sum and comparing against the chunk
        // size gives the best result, specifically a pmovmsk instruction on x86.
        // See https://github.com/llvm/llvm-project/issues/96395 for why llvm currently does not
        // currently recognize other similar idioms.
        if is_ascii.iter().map(|x| *x as u8).sum::<u8>() as usize != N {
            break;
        }

        for j in 0..N {
            out_chunk[j] = MaybeUninit::new(convert(&chunk[j]));
        }

        ascii_prefix_len += N;
        // SAFETY: checked in loop condition.
        slice = unsafe { slice.get_unchecked(N..) };
        // SAFETY: out_slice has at least same length as input slice.
        out_slice = unsafe { out_slice.get_unchecked_mut(N..) };
    }

    // handle the remainder as individual bytes
    while !slice.is_empty() {
        let byte = slice[0];
        if byte > 127 {
            break;
        }
        // SAFETY: out_slice has at least same length as input slice
        unsafe {
            *out_slice.get_unchecked_mut(0) = MaybeUninit::new(convert(&byte));
        }
        ascii_prefix_len += 1;
        // SAFETY: slice has at least one byte, so slicing from 1.. is safe
        slice = unsafe { slice.get_unchecked(1..) };
        // SAFETY: out_slice has at least same length as input slice
        out_slice = unsafe { out_slice.get_unchecked_mut(1..) };
    }

    // SAFETY: ascii_prefix_len bytes have been initialized above
    unsafe { out.set_len(ascii_prefix_len) };

    // SAFETY: We have written only valid ascii to the output vec
    let ascii_string = unsafe { String::from_utf8_unchecked(out) };

    // SAFETY: we know this is a valid char boundary
    // since we only skipped over leading ascii bytes
    let rest = unsafe { core::str::from_utf8_unchecked(slice) };

    (ascii_string, rest)
}
#[inline]
#[cfg(not(no_global_oom_handling))]
#[allow(dead_code)]
/// 在把 ASCII 字符替换成 ASCII 字符的情况下，这是一种更快的字符串替换实现。
/// 它应该能生成快速的向量化代码（一条指令同时处理多个数据）。
///
/// # <a id="safety"></a>安全要求
///
/// * `utf8_bytes` 必须包含有效的 UTF-8。
/// * `from` 和 `to` 都必须是 ASCII 字节（最大为 `0x7F`）。
unsafe fn replace_ascii(utf8_bytes: &[u8], from: u8, to: u8) -> String {
    let result: Vec<u8> = utf8_bytes.iter().map(|b| if *b == from { to } else { *b }).collect();
    // SAFETY: We replaced ascii with ascii on valid utf8 strings.
    unsafe { String::from_utf8_unchecked(result) }
}
