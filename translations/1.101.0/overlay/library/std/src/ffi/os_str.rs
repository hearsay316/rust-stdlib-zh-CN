//! [`OsStr`] 和 [`OsString`] 类型以及相关的工具。

#[cfg(test)]
mod tests;

use core::clone::CloneToUninit;

use crate::alloc::Allocator;
use crate::borrow::{Borrow, Cow};
use crate::collections::TryReserveError;
use crate::hash::{Hash, Hasher};
use crate::ops::{self, Range};
use crate::rc::Rc;
use crate::str::FromStr;
use crate::sync::Arc;
use crate::sys::os_str::{Buf, Slice};
use crate::sys::{AsInner, FromInner, IntoInner};
use crate::{cmp, fmt, slice};

/// 一个能表示拥有所有权的、可变的平台原生字符串的类型，但
/// 它和 Rust 字符串之间的转换很廉价。
///
/// 需要这个类型，是因为：
///
/// * 在 Unix 系统上，字符串常常是任意的非零
///   字节序列，在很多情况下被解释为 UTF-8。
///
/// * 在 Windows 上，字符串常常是任意的非零 16 位
///   值序列，在合法的时候被解释为 UTF-16。
///
/// * 在 Rust 中，字符串总是有效的 UTF-8，可能含有零。
///
/// `OsString` 和 [`OsStr`] 弥合了这个差距：它们同时表示 Rust
/// 的字符串值和平台原生的字符串值，特别是，如果可能的话，
/// 允许把一个 Rust 字符串零开销地转换成一个“OS”字符串。这样做的
/// 一个后果是 `OsString` 实例*不是*以 `NUL` 结尾的；要把它
/// 传给比如 Unix 系统调用，你应该创建一个 [`CStr`]。
///
/// `OsString` 之于 <code>&[OsStr]</code>，就像 [`String`] 之于 <code>&[str]</code>：每一对里
/// 前者是拥有所有权的字符串；后者是借来的
/// 引用。
///
/// 注意，`OsString` 和 [`OsStr`] 内部不一定是用
/// 平台原生的形式保存字符串的；虽然在 Unix 上，字符串存储为
/// 8 位值的序列，但在 Windows 上（如刚才所说，那里的字符串是基于 16 位值的），
/// 字符串实际上也是存储为 8 位
/// 值的序列，用一种不那么严格的 UTF-8 变体编码。在处理
/// 容量和长度值时，理解这一点很有用。
///
/// # <a id="capacity-of-osstring"></a>`OsString` 的容量
///
/// 对于从有效 Unicode 创建的 OS 字符串，容量的单位是 UTF-8 字节；
/// 对于其他内容，容量的单位是某种未指定编码下的字节。在一个给定的目标平台上，所有
/// `OsString` 和 `OsStr` 值的容量都用同样的单位，所以下面的代码可以正常工作：
/// ```
/// use std::ffi::{OsStr, OsString};
///
/// fn concat_os_strings(a: &OsStr, b: &OsStr) -> OsString {
///     let mut ret = OsString::with_capacity(a.len() + b.len()); // This will allocate
///     ret.push(a); // This will not allocate further
///     ret.push(b); // This will not allocate further
///     ret
/// }
/// ```
///
/// # <a id="creating-an-osstring"></a>创建 `OsString`
///
/// **从 Rust 字符串创建**：`OsString` 实现了
/// <code>[From]<[String]></code>，所以你可以用 <code>my_string.[into]\()</code>
/// 从一个普通的 Rust 字符串创建一个 `OsString`。
///
/// **从切片创建：**就像你可以从一个空的 Rust
/// [`String`] 开始，然后用 [`String::push_str`] 往里面推一些 <code>&[str]</code>
/// 子字符串切片一样，你也可以创建一个空的 `OsString`，
/// 用的是 [`OsString::new`] 方法，然后用
/// [`OsString::push`] 方法往里面推字符串切片。
///
/// # <a id="extracting-a-borrowed-reference-to-the-whole-os-string"></a>取出指向整个 OS 字符串的借用引用
///
/// 你可以用 [`OsString::as_os_str`] 方法得到一个 <code>&[OsStr]</code>，
/// 它来自一个 `OsString`；这实际上是指向整个
/// 字符串的借用引用。
///
/// # <a id="conversions"></a>转换
///
/// 请参阅[模块顶层的关于转换的文档][conversions]，那里讨论了
/// `OsString` 为了在原生表示之间进行[转换][conversions]而实现的 trait。
///
/// [`CStr`]: crate::ffi::CStr
/// [conversions]: super#conversions
/// [into]: Into::into
#[cfg_attr(not(test), rustc_diagnostic_item = "OsString")]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct OsString {
    inner: Buf,
}

/// 对一个 OS 字符串的借用引用（见 [`OsString`]）。
///
/// 这个类型表示对一个字符串的借用引用，这个字符串采用的是操作系统
/// 首选的表示形式。
///
/// `&OsStr` 之于 [`OsString`]，就像 <code>&[str]</code> 之于 [`String`]：
/// 每一对里前者是借来的引用；后者是拥有所有权的字符串。
///
/// 请参阅[模块顶层的关于转换的文档][conversions]，那里讨论了
/// `OsStr` 为了在原生表示之间进行[转换][conversions]而实现的 trait。
///
/// [conversions]: super#conversions
#[cfg_attr(not(test), rustc_diagnostic_item = "OsStr")]
#[stable(feature = "rust1", since = "1.0.0")]
// `OsStr::from_inner` and `impl CloneToUninit for OsStr` current implementation relies
// on `OsStr` being layout-compatible with `Slice`.
// However, `OsStr` layout is considered an implementation detail and must not be relied upon.
#[repr(transparent)]
pub struct OsStr {
    inner: Slice,
}

impl OsString {
    /// 构造一个新的空 `OsString`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// let os_string = OsString::new();
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    #[rustc_const_stable(feature = "const_pathbuf_osstring_new", since = "1.91.0")]
    pub const fn new() -> OsString {
        OsString { inner: Buf::from_string(String::new()) }
    }

    /// 把一些字节转换成一个 `OsString`，不检查这些字节是否包含
    /// 有效的 [`OsStr`] 编码数据。
    ///
    /// 这种字节编码是 UTF-8 的一个未指定的、平台特有的、自同步的超集。
    /// 由于它是 UTF-8 的一个自同步的超集，这个编码也是 7 位
    /// ASCII 的超集。
    ///
    /// 关于安全的、跨平台的在原生表示之间进行的[转换][conversions]，请参阅[模块顶层的关于转换的文档][conversions]，
    /// 那里有讨论。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 由于这种编码是未指定的，调用者传入的字节必须来源于两部分混合：经过验证的
    /// UTF-8，以及来自 [`OsStr::as_encoded_bytes`] 的字节，并且来自同一个 Rust 版本、
    /// 为同一个目标平台构建。例如，用通过网络发送或存放在文件里的字节重新构造一个 `OsString`，
    /// 很可能会违反这些安全规则。
    ///
    /// 由于这种编码是自同步的，来自 [`OsStr::as_encoded_bytes`] 的字节可以
    /// 在任何有效的非空 UTF-8 子串之前或之后立即切分。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// use std::ffi::OsStr;
    ///
    /// let os_str = OsStr::new("Mary had a little lamb");
    /// let bytes = os_str.as_encoded_bytes();
    /// let words = bytes.split(|b| *b == b' ');
    /// let words: Vec<&OsStr> = words.map(|word| {
    ///     // SAFETY:
    ///     // - Each `word` only contains content that originated from `OsStr::as_encoded_bytes`
    ///     // - Only split with ASCII whitespace which is a non-empty UTF-8 substring
    ///     unsafe { OsStr::from_encoded_bytes_unchecked(word) }
    /// }).collect();
    /// ```
    ///
    /// [conversions]: super#conversions
    #[inline]
    #[stable(feature = "os_str_bytes", since = "1.74.0")]
    pub unsafe fn from_encoded_bytes_unchecked(bytes: Vec<u8>) -> Self {
        OsString { inner: unsafe { Buf::from_encoded_bytes_unchecked(bytes) } }
    }

    /// 转换成一个 [`OsStr`] 切片。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::{OsString, OsStr};
    ///
    /// let os_string = OsString::from("foo");
    /// let os_str = OsStr::new("foo");
    /// assert_eq!(os_string.as_os_str(), os_str);
    /// ```
    #[cfg_attr(not(test), rustc_diagnostic_item = "os_string_as_os_str")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub fn as_os_str(&self) -> &OsStr {
        self
    }

    /// 把这个 `OsString` 转换成一个字节向量。要把这个字节向量再转换回
    /// `OsString`，请使用 [`OsString::from_encoded_bytes_unchecked`] 函数。
    ///
    /// 这种字节编码是 UTF-8 的一个未指定的、平台特有的、自同步的超集。
    /// 由于它是 UTF-8 的一个自同步的超集，这个编码也是 7 位
    /// ASCII 的超集。
    ///
    /// 注意：由于这种编码是未指定的，任何不是有效 UTF-8 的字节子切片都应该
    /// 被当作不透明的数据，只能在为同一个
    /// 目标平台构建的同一个 Rust 版本内部进行比较。例如，通过网络发送这些字节，或者把它们存进文件，
    /// 很可能会得到互不兼容的数据。更多编码细节请参阅 [`OsString`]，
    /// 平台特有的、有明确规定的转换请参阅 [`std::ffi`]。
    ///
    /// [`std::ffi`]: crate::ffi
    #[inline]
    #[stable(feature = "os_str_bytes", since = "1.74.0")]
    pub fn into_encoded_bytes(self) -> Vec<u8> {
        self.inner.into_encoded_bytes()
    }

    /// 如果这个 `OsString` 包含有效的 Unicode 数据，就把它转换成一个 [`String`]。
    ///
    /// 失败时，会返回原来的 `OsString` 的所有权。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// let os_string = OsString::from("foo");
    /// let string = os_string.into_string();
    /// assert_eq!(string, Ok(String::from("foo")));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    pub fn into_string(self) -> Result<String, OsString> {
        self.inner.into_string().map_err(|buf| OsString { inner: buf })
    }

    /// 用给定的 <code>&[OsStr]</code> 切片扩展这个字符串。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// let mut os_string = OsString::from("foo");
    /// os_string.push("bar");
    /// assert_eq!(&os_string, "foobar");
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[inline]
    #[rustc_confusables("append", "put")]
    pub fn push<T: AsRef<OsStr>>(&mut self, s: T) {
        trait SpecPushTo {
            fn spec_push_to(&self, buf: &mut OsString);
        }

        impl<T: AsRef<OsStr>> SpecPushTo for T {
            #[inline]
            default fn spec_push_to(&self, buf: &mut OsString) {
                buf.inner.push_slice(&self.as_ref().inner);
            }
        }

        // Use a more efficient implementation when the string is UTF-8.
        macro spec_str($T:ty) {
            impl SpecPushTo for $T {
                #[inline]
                fn spec_push_to(&self, buf: &mut OsString) {
                    buf.inner.push_str(self);
                }
            }
        }
        spec_str!(str);
        spec_str!(String);

        s.spec_push_to(self)
    }

    /// 创建一个新的 `OsString`，容量至少为给定的值。
    ///
    /// 这个字符串不用重新分配内存就能容纳至少 `capacity` 个长度单位的其他
    /// OS 字符串。这个方法允许为
    /// 更多的单位分配内存，多于 `capacity`。如果 `capacity` 是 0，这个字符串就不会
    /// 分配内存。
    ///
    /// 关于编码和容量单位的信息，请参阅 `OsString` 的主文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// let mut os_string = OsString::with_capacity(10);
    /// let capacity = os_string.capacity();
    ///
    /// // This push is done without reallocating
    /// os_string.push("foo");
    ///
    /// assert_eq!(capacity, os_string.capacity());
    /// ```
    #[stable(feature = "osstring_simple_functions", since = "1.9.0")]
    #[must_use]
    #[inline]
    pub fn with_capacity(capacity: usize) -> OsString {
        OsString { inner: Buf::with_capacity(capacity) }
    }

    /// 把这个 `OsString` 截断为零长度。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// let mut os_string = OsString::from("foo");
    /// assert_eq!(&os_string, "foo");
    ///
    /// os_string.clear();
    /// assert_eq!(&os_string, "");
    /// ```
    #[stable(feature = "osstring_simple_functions", since = "1.9.0")]
    #[inline]
    pub fn clear(&mut self) {
        self.inner.clear()
    }

    /// 返回这个 `OsString` 不用重新分配内存就能容纳的容量。
    ///
    /// 关于编码和容量单位的信息，请参阅 `OsString` 的主文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// let os_string = OsString::with_capacity(10);
    /// assert!(os_string.capacity() >= 10);
    /// ```
    #[stable(feature = "osstring_simple_functions", since = "1.9.0")]
    #[must_use]
    #[inline]
    pub fn capacity(&self) -> usize {
        self.inner.capacity()
    }

    /// 为至少再插入 `additional` 个容量单位预留容量，
    /// 插入到给定的 `OsString` 里。如果容量已经
    /// 足够了，就什么也不做。
    ///
    /// 这个集合可能会预留更多的空间，以推测性地避免频繁的重新分配。
    ///
    /// 关于编码和容量单位的信息，请参阅 `OsString` 的主文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// let mut s = OsString::new();
    /// s.reserve(10);
    /// assert!(s.capacity() >= 10);
    /// ```
    #[stable(feature = "osstring_simple_functions", since = "1.9.0")]
    #[inline]
    pub fn reserve(&mut self, additional: usize) {
        self.inner.reserve(additional)
    }

    /// 尝试为至少再插入 `additional` 个长度单位预留容量，
    /// 插入到给定的 `OsString` 里。这个字符串可能会预留更多的空间，以推测性地避免
    /// 频繁的重新分配。调用 `try_reserve` 之后，
    /// 如果它返回了 `Ok(())`，容量就会大于或等于 `self.len() + additional`。
    /// 如果容量已经足够，就什么也不做。即使发生了错误，这个方法也会
    /// 保留原来的内容。
    ///
    /// 关于编码和容量单位的信息，请参阅 `OsString` 的主文档。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果容量溢出了，或者分配器报告了失败，就会
    /// 返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::{OsStr, OsString};
    /// use std::collections::TryReserveError;
    ///
    /// fn process_data(data: &str) -> Result<OsString, TryReserveError> {
    ///     let mut s = OsString::new();
    ///
    ///     // Pre-reserve the memory, exiting if we can't
    ///     s.try_reserve(OsStr::new(data).len())?;
    ///
    ///     // Now we know this can't OOM in the middle of our complex work
    ///     s.push(data);
    ///
    ///     Ok(s)
    /// }
    /// # process_data("123").expect("why is the test harness OOMing on 3 bytes?");
    /// ```
    #[stable(feature = "try_reserve_2", since = "1.63.0")]
    #[inline]
    pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
        self.inner.try_reserve(additional)
    }

    /// 为至少再插入 `additional` 个容量单位预留最少的容量，
    /// 插入到给定的 `OsString` 里。如果容量已经
    /// 足够了，就什么也不做。
    ///
    /// 注意，分配器给这个集合的空间可能比它
    /// 请求的更多。因此，不能指望容量恰好是
    /// 最小的。如果预计之后还会插入，请优先用 [`reserve`]。
    ///
    /// [`reserve`]: OsString::reserve
    ///
    /// 关于编码和容量单位的信息，请参阅 `OsString` 的主文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// let mut s = OsString::new();
    /// s.reserve_exact(10);
    /// assert!(s.capacity() >= 10);
    /// ```
    #[stable(feature = "osstring_simple_functions", since = "1.9.0")]
    #[inline]
    pub fn reserve_exact(&mut self, additional: usize) {
        self.inner.reserve_exact(additional)
    }

    /// 尝试为至少再插入 `additional`
    /// 个长度单位预留最少的容量，插入到给定的 `OsString` 里。调用
    /// `try_reserve_exact` 之后，
    /// 如果它返回了 `Ok(())`，容量就会大于或等于 `self.len() + additional`。
    /// 如果容量已经足够，就什么也不做。
    ///
    /// 注意，分配器给这个 `OsString` 的空间可能比它
    /// 请求的更多。因此，不能指望容量恰好是
    /// 最小的。如果预计之后还会插入，请优先用 [`try_reserve`]。
    ///
    /// [`try_reserve`]: OsString::try_reserve
    ///
    /// 关于编码和容量单位的信息，请参阅 `OsString` 的主文档。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果容量溢出了，或者分配器报告了失败，就会
    /// 返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::{OsStr, OsString};
    /// use std::collections::TryReserveError;
    ///
    /// fn process_data(data: &str) -> Result<OsString, TryReserveError> {
    ///     let mut s = OsString::new();
    ///
    ///     // Pre-reserve the memory, exiting if we can't
    ///     s.try_reserve_exact(OsStr::new(data).len())?;
    ///
    ///     // Now we know this can't OOM in the middle of our complex work
    ///     s.push(data);
    ///
    ///     Ok(s)
    /// }
    /// # process_data("123").expect("why is the test harness OOMing on 3 bytes?");
    /// ```
    #[stable(feature = "try_reserve_2", since = "1.63.0")]
    #[inline]
    pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
        self.inner.try_reserve_exact(additional)
    }

    /// 缩小这个 `OsString` 的容量，使它和长度相匹配。
    ///
    /// 关于编码和容量单位的信息，请参阅 `OsString` 的主文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// let mut s = OsString::from("foo");
    ///
    /// s.reserve(100);
    /// assert!(s.capacity() >= 100);
    ///
    /// s.shrink_to_fit();
    /// assert_eq!(3, s.capacity());
    /// ```
    #[stable(feature = "osstring_shrink_to_fit", since = "1.19.0")]
    #[inline]
    pub fn shrink_to_fit(&mut self) {
        self.inner.shrink_to_fit()
    }

    /// 带一个下界地缩小这个 `OsString` 的容量。
    ///
    /// 容量会保持至少和长度
    /// 以及给定的值一样大。
    ///
    /// 如果当前容量已经小于这个下限，这个操作就什么也不做。
    ///
    /// 关于编码和容量单位的信息，请参阅 `OsString` 的主文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// let mut s = OsString::from("foo");
    ///
    /// s.reserve(100);
    /// assert!(s.capacity() >= 100);
    ///
    /// s.shrink_to(10);
    /// assert!(s.capacity() >= 10);
    /// s.shrink_to(0);
    /// assert!(s.capacity() >= 3);
    /// ```
    #[inline]
    #[stable(feature = "shrink_to", since = "1.56.0")]
    pub fn shrink_to(&mut self, min_capacity: usize) {
        self.inner.shrink_to(min_capacity)
    }

    /// 把这个 `OsString` 转换成一个装箱的 [`OsStr`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::{OsString, OsStr};
    ///
    /// let s = OsString::from("hello");
    ///
    /// let b: Box<OsStr> = s.into_boxed_os_str();
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "into_boxed_os_str", since = "1.20.0")]
    pub fn into_boxed_os_str(self) -> Box<OsStr> {
        let rw = Box::into_raw(self.inner.into_box()) as *mut OsStr;
        unsafe { Box::from_raw(rw) }
    }

    /// 消费并泄漏这个 `OsString`，返回一个指向其内容的可变引用，
    /// 即 `&'a mut OsStr`。
    ///
    /// 调用者可以自由选择返回的生命周期，包括 'static。
    /// 确实，这个函数最适合用于那些要活到
    /// 程序余下寿命的数据，因为 drop 返回的引用会导致内存泄漏。
    ///
    /// 它不会重新分配或缩小这个 `OsString`，所以被泄漏的那块内存可能包括
    /// 没用到的容量，这部分不在返回的切片里。如果你想丢弃多余的
    /// 容量，请改为调用 [`into_boxed_os_str`]，然后再调用 [`Box::leak`]。
    /// 不过要记住，修剪容量可能导致一次重新分配和复制。
    ///
    /// [`into_boxed_os_str`]: Self::into_boxed_os_str
    #[stable(feature = "os_string_pathbuf_leak", since = "1.89.0")]
    #[inline]
    pub fn leak<'a>(self) -> &'a mut OsStr {
        OsStr::from_inner_mut(self.inner.leak())
    }

    /// 把这个 `OsString` 截断到指定的长度。
    ///
    /// 如果 `new_len` 大于或等于这个字符串当前的长度，
    /// 这就没有任何效果。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `len` 不在一个有效的 `OsStr` 边界上，
    /// （边界的定义见 [`OsStr::slice_encoded_bytes`]），就会触发 panic。
    #[inline]
    #[unstable(feature = "os_string_truncate", issue = "133262")]
    pub fn truncate(&mut self, len: usize) {
        if len >= self.len() {
            return;
        }
        self.as_os_str().inner.check_public_boundary(len);
        // SAFETY: The length was just checked to be at a valid boundary.
        unsafe { self.inner.truncate_unchecked(len) };
    }

    /// 为 `Vec::extend_from_slice` 提供底层支持，而不给出完整的
    /// 对这个 `Vec` 的可变访问。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个切片必须是平台编码下有效的（如
    /// [`OsStr::from_encoded_bytes_unchecked`] 所描述的那样）。
    ///
    /// 这会绕过依赖于编码的代理项拼接，所以要么
    /// `self` 不能以前导代理项的一半结尾，要么 `other` 不能
    /// 以后随代理项的一半开头。
    #[inline]
    pub(crate) unsafe fn extend_from_slice_unchecked(&mut self, other: &[u8]) {
        // SAFETY: Guaranteed by caller.
        unsafe { self.inner.extend_from_slice_unchecked(other) };
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl From<String> for OsString {
    /// 把一个 [`String`] 转换成一个 [`OsString`]。
    ///
    /// 这个转换不进行分配，也不复制内存。
    #[inline]
    fn from(s: String) -> OsString {
        OsString { inner: Buf::from_string(s) }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: ?Sized + AsRef<OsStr>> From<&T> for OsString {
    /// 把任何实现了 <code>[AsRef]&lt;[OsStr]&gt;</code> 的值复制
    /// 到一个新分配的 [`OsString`] 里。
    fn from(s: &T) -> OsString {
        trait SpecToOsString {
            fn spec_to_os_string(&self) -> OsString;
        }

        impl<T: AsRef<OsStr>> SpecToOsString for T {
            #[inline]
            default fn spec_to_os_string(&self) -> OsString {
                self.as_ref().to_os_string()
            }
        }

        // Preserve the known-UTF-8 property for strings.
        macro spec_str($T:ty) {
            impl SpecToOsString for $T {
                #[inline]
                fn spec_to_os_string(&self) -> OsString {
                    OsString::from(String::from(self))
                }
            }
        }
        spec_str!(str);
        spec_str!(String);

        s.spec_to_os_string()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl ops::Index<ops::RangeFull> for OsString {
    type Output = OsStr;

    #[inline]
    fn index(&self, _index: ops::RangeFull) -> &OsStr {
        OsStr::from_inner(self.inner.as_slice())
    }
}

#[stable(feature = "mut_osstr", since = "1.44.0")]
impl ops::IndexMut<ops::RangeFull> for OsString {
    #[inline]
    fn index_mut(&mut self, _index: ops::RangeFull) -> &mut OsStr {
        OsStr::from_inner_mut(self.inner.as_mut_slice())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl ops::Deref for OsString {
    type Target = OsStr;

    #[inline]
    fn deref(&self) -> &OsStr {
        &self[..]
    }
}

#[stable(feature = "mut_osstr", since = "1.44.0")]
impl ops::DerefMut for OsString {
    #[inline]
    fn deref_mut(&mut self) -> &mut OsStr {
        &mut self[..]
    }
}

#[stable(feature = "osstring_default", since = "1.9.0")]
impl Default for OsString {
    /// 构造一个空的 `OsString`。
    #[inline]
    fn default() -> OsString {
        OsString::new()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Clone for OsString {
    #[inline]
    fn clone(&self) -> Self {
        OsString { inner: self.inner.clone() }
    }

    /// 把 `source` 的内容克隆到 `self` 里。
    ///
    /// 这个方法比直接把 `source.clone()` 赋值给 `self` 更好，
    /// 因为它会尽可能避免重新分配。
    #[inline]
    fn clone_from(&mut self, source: &Self) {
        self.inner.clone_from(&source.inner)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for OsString {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, formatter)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialEq for OsString {
    #[inline]
    fn eq(&self, other: &OsString) -> bool {
        **self == **other
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialEq<str> for OsString {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        &**self == other
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialEq<OsString> for str {
    #[inline]
    fn eq(&self, other: &OsString) -> bool {
        &**other == self
    }
}

#[stable(feature = "os_str_str_ref_eq", since = "1.29.0")]
impl PartialEq<&str> for OsString {
    #[inline]
    fn eq(&self, other: &&str) -> bool {
        **self == **other
    }
}

#[stable(feature = "os_str_str_ref_eq", since = "1.29.0")]
impl<'a> PartialEq<OsString> for &'a str {
    #[inline]
    fn eq(&self, other: &OsString) -> bool {
        **other == **self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Eq for OsString {}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialOrd for OsString {
    #[inline]
    fn partial_cmp(&self, other: &OsString) -> Option<cmp::Ordering> {
        (**self).partial_cmp(&**other)
    }
    #[inline]
    fn lt(&self, other: &OsString) -> bool {
        **self < **other
    }
    #[inline]
    fn le(&self, other: &OsString) -> bool {
        **self <= **other
    }
    #[inline]
    fn gt(&self, other: &OsString) -> bool {
        **self > **other
    }
    #[inline]
    fn ge(&self, other: &OsString) -> bool {
        **self >= **other
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialOrd<str> for OsString {
    #[inline]
    fn partial_cmp(&self, other: &str) -> Option<cmp::Ordering> {
        (**self).partial_cmp(other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Ord for OsString {
    #[inline]
    fn cmp(&self, other: &OsString) -> cmp::Ordering {
        (**self).cmp(&**other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Hash for OsString {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        (**self).hash(state)
    }
}

#[stable(feature = "os_string_fmt_write", since = "1.64.0")]
impl fmt::Write for OsString {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.push(s);
        Ok(())
    }
}

impl OsStr {
    /// 强制转换成一个 `OsStr` 切片。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsStr;
    ///
    /// let os_str = OsStr::new("foo");
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    pub const fn new<S: [const] AsRef<OsStr> + ?Sized>(s: &S) -> &OsStr {
        s.as_ref()
    }

    /// 把一个字节切片转换成一个 OS 字符串切片，不检查这个字符串是否包含
    /// 有效的 `OsStr` 编码数据。
    ///
    /// 这种字节编码是 UTF-8 的一个未指定的、平台特有的、自同步的超集。
    /// 由于它是 UTF-8 的一个自同步的超集，这个编码也是 7 位
    /// ASCII 的超集。
    ///
    /// 关于安全的、跨平台的在原生表示之间进行的[转换][conversions]，请参阅[模块顶层的关于转换的文档][conversions]，
    /// 那里有讨论。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 由于这种编码是未指定的，调用者传入的字节必须来源于两部分混合：经过验证的
    /// UTF-8，以及来自 [`OsStr::as_encoded_bytes`] 的字节，并且来自同一个 Rust 版本、
    /// 为同一个目标平台构建。例如，用通过网络发送或存放在文件里的字节重新构造一个 `OsStr`，
    /// 很可能会违反这些安全规则。
    ///
    /// 由于这种编码是自同步的，来自 [`OsStr::as_encoded_bytes`] 的字节可以
    /// 在任何有效的非空 UTF-8 子串之前或之后立即切分。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// use std::ffi::OsStr;
    ///
    /// let os_str = OsStr::new("Mary had a little lamb");
    /// let bytes = os_str.as_encoded_bytes();
    /// let words = bytes.split(|b| *b == b' ');
    /// let words: Vec<&OsStr> = words.map(|word| {
    ///     // SAFETY:
    ///     // - Each `word` only contains content that originated from `OsStr::as_encoded_bytes`
    ///     // - Only split with ASCII whitespace which is a non-empty UTF-8 substring
    ///     unsafe { OsStr::from_encoded_bytes_unchecked(word) }
    /// }).collect();
    /// ```
    ///
    /// [conversions]: super#conversions
    #[inline]
    #[stable(feature = "os_str_bytes", since = "1.74.0")]
    pub unsafe fn from_encoded_bytes_unchecked(bytes: &[u8]) -> &Self {
        Self::from_inner(unsafe { Slice::from_encoded_bytes_unchecked(bytes) })
    }

    #[inline]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    const fn from_inner(inner: &Slice) -> &OsStr {
        // SAFETY: OsStr is just a wrapper of Slice,
        // therefore converting &Slice to &OsStr is safe.
        unsafe { &*(inner as *const Slice as *const OsStr) }
    }

    #[inline]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    const fn from_inner_mut(inner: &mut Slice) -> &mut OsStr {
        // SAFETY: OsStr is just a wrapper of Slice,
        // therefore converting &mut Slice to &mut OsStr is safe.
        // Any method that mutates OsStr must be careful not to
        // break platform-specific encoding, in particular Wtf8 on Windows.
        unsafe { &mut *(inner as *mut Slice as *mut OsStr) }
    }

    /// 如果这个 `OsStr` 是有效的 Unicode，就产出一个 <code>&[str]</code> 切片。
    ///
    /// 这个转换可能需要做一次 UTF-8 有效性检查。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsStr;
    ///
    /// let os_str = OsStr::new("foo");
    /// assert_eq!(os_str.to_str(), Some("foo"));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub fn to_str(&self) -> Option<&str> {
        self.inner.to_str().ok()
    }

    /// 把一个 `OsStr` 转换成一个 <code>[Cow]<[str]></code>。
    ///
    /// 任何非 UTF-8 的序列都会被替换成
    /// [`U+FFFD REPLACEMENT CHARACTER`][U+FFFD]（U+FFFD 替换字符）。
    ///
    /// [U+FFFD]: char::REPLACEMENT_CHARACTER
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 在一个含有无效 Unicode 的 `OsStr` 上调用 `to_string_lossy`：
    ///
    /// ```
    /// // Note, due to differences in how Unix and Windows represent strings,
    /// // we are forced to complicate this example, setting up example `OsStr`s
    /// // with different source data and via different platform extensions.
    /// // Understand that in reality you could end up with such example invalid
    /// // sequences simply through collecting user command line arguments, for
    /// // example.
    ///
    /// #[cfg(unix)] {
    ///     use std::ffi::OsStr;
    ///     use std::os::unix::ffi::OsStrExt;
    ///
    ///     // Here, the values 0x66 and 0x6f correspond to 'f' and 'o'
    ///     // respectively. The value 0x80 is a lone continuation byte, invalid
    ///     // in a UTF-8 sequence.
    ///     let source = [0x66, 0x6f, 0x80, 0x6f];
    ///     let os_str = OsStr::from_bytes(&source[..]);
    ///
    ///     assert_eq!(os_str.to_string_lossy(), "fo�o");
    /// }
    /// #[cfg(windows)] {
    ///     use std::ffi::OsString;
    ///     use std::os::windows::prelude::*;
    ///
    ///     // Here the values 0x0066 and 0x006f correspond to 'f' and 'o'
    ///     // respectively. The value 0xD800 is a lone surrogate half, invalid
    ///     // in a UTF-16 sequence.
    ///     let source = [0x0066, 0x006f, 0xD800, 0x006f];
    ///     let os_string = OsString::from_wide(&source[..]);
    ///     let os_str = os_string.as_os_str();
    ///
    ///     assert_eq!(os_str.to_string_lossy(), "fo�o");
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        self.inner.to_string_lossy()
    }

    /// 把这个切片复制到一个拥有所有权的 [`OsString`] 里。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::{OsStr, OsString};
    ///
    /// let os_str = OsStr::new("foo");
    /// let os_string = os_str.to_os_string();
    /// assert_eq!(os_string, OsString::from("foo"));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[inline]
    #[cfg_attr(not(test), rustc_diagnostic_item = "os_str_to_os_string")]
    pub fn to_os_string(&self) -> OsString {
        OsString { inner: self.inner.to_owned() }
    }

    /// 检查这个 `OsStr` 是否为空。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsStr;
    ///
    /// let os_str = OsStr::new("");
    /// assert!(os_str.is_empty());
    ///
    /// let os_str = OsStr::new("foo");
    /// assert!(!os_str.is_empty());
    /// ```
    #[stable(feature = "osstring_simple_functions", since = "1.9.0")]
    #[must_use]
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.inner.inner.is_empty()
    }

    /// 返回这个 `OsStr` 的长度。
    ///
    /// 注意，这**不会**返回这个字符串
    /// 以 OS 字符串形式表示时的字节数。
    ///
    /// 返回的长度是 `OsStr` 使用的底层存储的长度。
    /// 正如 [`OsString`] 的介绍中所讨论的，[`OsString`] 和 `OsStr`
    /// 用一种最适合在原生平台字符串形式和 Rust 字符串形式之间进行廉价转换的形式
    /// 存储字符串，这种形式可能和两者都有很大
    /// 不同，包括在存储大小和编码方面。
    ///
    /// 这个数只是用来传给其他方法很有用，比如
    /// 传给 [`OsString::with_capacity`] 来避免重新分配。
    ///
    /// 关于编码和容量单位的信息，请参阅 `OsString` 的主文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsStr;
    ///
    /// let os_str = OsStr::new("");
    /// assert_eq!(os_str.len(), 0);
    ///
    /// let os_str = OsStr::new("foo");
    /// assert_eq!(os_str.len(), 3);
    /// ```
    #[stable(feature = "osstring_simple_functions", since = "1.9.0")]
    #[must_use]
    #[inline]
    pub fn len(&self) -> usize {
        self.inner.inner.len()
    }

    /// 把一个 <code>[Box]<[OsStr]></code> 转换成一个 [`OsString`]，不进行复制，也不进行分配。
    #[stable(feature = "into_boxed_os_str", since = "1.20.0")]
    #[must_use = "`self` will be dropped if the result is not used"]
    pub fn into_os_string(self: Box<Self>) -> OsString {
        let boxed = unsafe { Box::from_raw(Box::into_raw(self) as *mut Slice) };
        OsString { inner: Buf::from_box(boxed) }
    }

    /// 在某个下标处把一个字符串切片分成两半。
    ///
    /// 返回的两个切片，一个从字符串切片的开头到 `mid`，另一个从 `mid` 到字符串切片的末尾。
    ///
    /// 参数 `mid` 应该是从字符串开头算起的一个字节偏移量。
    /// 它还必须位于一个有效的 `OsStr` 边界上。
    /// 关于有效边界的定义，请参阅 [`split_at_checked`][Self::split_at_checked]。
    ///
    /// 可能引发 panic 的情况
    ///
    /// 如果 `mid` 不在有效的边界上，或者超过了字符串切片最后一个码点的末尾，就会触发 panic。
    /// 不会 panic 的替代方案请参阅 [`split_at_checked`][Self::split_at_checked]。
    #[unstable(feature = "os_str_split_at", issue = "none")]
    pub fn split_at(&self, mid: usize) -> (&OsStr, &OsStr) {
        self.inner.check_public_boundary(mid);

        // SAFETY: we've checked it's in bounds and a valid boundary
        unsafe { self.split_at_unchecked(mid) }
    }

    /// 在某个下标处把一个字符串切片分成两半。
    ///
    /// 返回的两个切片，一个从字符串切片的开头到 `mid`，另一个从 `mid` 到字符串切片的末尾。
    ///
    /// 参数 `mid` 应该是从字符串开头算起的一个有效的字节偏移量。
    /// 它还必须位于一个有效的 `OsStr` 边界上。
    /// 如果不是这样，这个方法会返回 `None`。
    /// 一个有效的 `OsStr` 边界是下面几种位置之一：
    /// - 字符串的开头
    /// - 字符串的末尾
    /// - 一个有效的非空 UTF-8 子串的开头
    /// - 紧跟在一个有效的非空 UTF-8 子串之后
    #[unstable(feature = "os_str_split_at", issue = "none")]
    pub fn split_at_checked(&self, mid: usize) -> Option<(&OsStr, &OsStr)> {
        self.inner.try_check_public_boundary(mid)?;

        // SAFETY: we've checked it's in bounds and a valid boundary
        unsafe { Some(self.split_at_unchecked(mid)) }
    }

    /// 切分一个 `OsStr`，但不检查 `mid` 是不是有效的边界。
    /// 你应该改用 `split_at` 或 `split_at_checked`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须确保 `mid` 在边界范围内，并且位于
    /// 当前平台的一个有效的 `OsStr` 边界上。
    #[unstable(feature = "str_split_at_unchecked", issue = "165545")]
    pub unsafe fn split_at_unchecked(&self, mid: usize) -> (&OsStr, &OsStr) {
        debug_assert!(
            self.inner.try_check_public_boundary(mid).is_some(),
            "OsStr::split_at_unchecked requires the index to be on a valid `OsStr` boundary",
        );

        // SAFETY: it's up to the caller to ensure this is safe.
        unsafe {
            let (first, second) = self.as_encoded_bytes().split_at_unchecked(mid);
            (Self::from_encoded_bytes_unchecked(first), Self::from_encoded_bytes_unchecked(second))
        }
    }

    /// 把一个操作系统字符串切片转换成一个字节切片。要把这个字节切片再转换回操作系统
    /// 字符串切片，请使用 [`OsStr::from_encoded_bytes_unchecked`] 函数。
    ///
    /// 这种字节编码是 UTF-8 的一个未指定的、平台特有的、自同步的超集。
    /// 由于它是 UTF-8 的一个自同步的超集，这个编码也是 7 位
    /// ASCII 的超集。
    ///
    /// 注意：由于这种编码是未指定的，任何不是有效 UTF-8 的字节子切片都应该
    /// 被当作不透明的数据，只有在为同一个
    /// 目标平台构建的同一个 Rust 版本里才可以比较。例如，通过网络发送这个切片，或者把它存进文件，
    /// 很可能会得到互不兼容的字节切片。更多编码细节请参阅 [`OsString`]，
    /// 平台特有的、有明确规定的转换请参阅 [`std::ffi`]。
    ///
    /// [`std::ffi`]: crate::ffi
    #[inline]
    #[stable(feature = "os_str_bytes", since = "1.74.0")]
    pub fn as_encoded_bytes(&self) -> &[u8] {
        self.inner.as_encoded_bytes()
    }

    /// 根据一个范围（range）取出一个子串，这个范围对应于
    /// [`OsStr::as_encoded_bytes`] 的返回值。
    ///
    /// 这个范围的开头和结尾必须位于有效的 `OsStr` 边界上。
    /// 一个有效的 `OsStr` 边界是下面几种位置之一：
    /// - 字符串的开头
    /// - 字符串的末尾
    /// - 紧挨在一个有效的非空 UTF-8 子串之前
    /// - 紧挨在一个有效的非空 UTF-8 子串之后
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `range` 不在有效的 `OsStr` 边界上，或者它
    /// 超出了字符串的末尾，就会 panic。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// #![feature(os_str_slice)]
    ///
    /// use std::ffi::OsStr;
    ///
    /// let os_str = OsStr::new("foo=bar");
    /// let bytes = os_str.as_encoded_bytes();
    /// if let Some(index) = bytes.iter().position(|b| *b == b'=') {
    ///     let key = os_str.slice_encoded_bytes(..index);
    ///     let value = os_str.slice_encoded_bytes(index + 1..);
    ///     assert_eq!(key, "foo");
    ///     assert_eq!(value, "bar");
    /// }
    /// ```
    #[unstable(feature = "os_str_slice", issue = "118485")]
    pub fn slice_encoded_bytes<R: ops::RangeBounds<usize>>(&self, range: R) -> &Self {
        let encoded_bytes = self.as_encoded_bytes();
        let Range { start, end } = slice::range(range, ..encoded_bytes.len());

        // `check_public_boundary` should panic if the index does not lie on an
        // `OsStr` boundary as described above. It's possible to do this in an
        // encoding-agnostic way, but details of the internal encoding might
        // permit a more efficient implementation.
        self.inner.check_public_boundary(start);
        self.inner.check_public_boundary(end);

        // SAFETY: `slice::range` ensures that `start` and `end` are valid
        let slice = unsafe { encoded_bytes.get_unchecked(start..end) };

        // SAFETY: `slice` comes from `self` and we validated the boundaries
        unsafe { Self::from_encoded_bytes_unchecked(slice) }
    }

    /// 就地（in-place，直接修改自身）把这个字符串转换成它的小写 ASCII 形式。
    ///
    /// ASCII 字母 'A' 到 'Z' 会被映射成 'a' 到 'z'，
    /// 但非 ASCII 字母保持不变。
    ///
    /// 要在不修改现有值的情况下得到一个新的小写值，请使用
    /// [`OsStr::to_ascii_lowercase`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// let mut s = OsString::from("GRÜßE, JÜRGEN ❤");
    ///
    /// s.make_ascii_lowercase();
    ///
    /// assert_eq!("grÜße, jÜrgen ❤", s);
    /// ```
    #[stable(feature = "osstring_ascii", since = "1.53.0")]
    #[inline]
    pub fn make_ascii_lowercase(&mut self) {
        self.inner.make_ascii_lowercase()
    }

    /// 就地（in-place，直接修改自身）把这个字符串转换成它的大写 ASCII 形式。
    ///
    /// ASCII 字母 'a' 到 'z' 会被映射成 'A' 到 'Z'，
    /// 但非 ASCII 字母保持不变。
    ///
    /// 要在不修改现有值的情况下得到一个新的大写值，请使用
    /// [`OsStr::to_ascii_uppercase`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// let mut s = OsString::from("Grüße, Jürgen ❤");
    ///
    /// s.make_ascii_uppercase();
    ///
    /// assert_eq!("GRüßE, JüRGEN ❤", s);
    /// ```
    #[stable(feature = "osstring_ascii", since = "1.53.0")]
    #[inline]
    pub fn make_ascii_uppercase(&mut self) {
        self.inner.make_ascii_uppercase()
    }

    /// 返回这个字符串的一份副本，其中每个字符都被映射成它的
    /// 小写 ASCII 形式。
    ///
    /// ASCII 字母 'A' 到 'Z' 会被映射成 'a' 到 'z'，
    /// 但非 ASCII 字母保持不变。
    ///
    /// 要就地（in-place）把这个值转成小写，请使用 [`OsStr::make_ascii_lowercase`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    /// let s = OsString::from("Grüße, Jürgen ❤");
    ///
    /// assert_eq!("grüße, jürgen ❤", s.to_ascii_lowercase());
    /// ```
    #[must_use = "to lowercase the value in-place, use `make_ascii_lowercase`"]
    #[stable(feature = "osstring_ascii", since = "1.53.0")]
    pub fn to_ascii_lowercase(&self) -> OsString {
        OsString::from_inner(self.inner.to_ascii_lowercase())
    }

    /// 返回这个字符串的一份副本，其中每个字符都被映射成它的
    /// 大写 ASCII 形式。
    ///
    /// ASCII 字母 'a' 到 'z' 会被映射成 'A' 到 'Z'，
    /// 但非 ASCII 字母保持不变。
    ///
    /// 要就地（in-place）把这个值转成大写，请使用 [`OsStr::make_ascii_uppercase`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    /// let s = OsString::from("Grüße, Jürgen ❤");
    ///
    /// assert_eq!("GRüßE, JüRGEN ❤", s.to_ascii_uppercase());
    /// ```
    #[must_use = "to uppercase the value in-place, use `make_ascii_uppercase`"]
    #[stable(feature = "osstring_ascii", since = "1.53.0")]
    pub fn to_ascii_uppercase(&self) -> OsString {
        OsString::from_inner(self.inner.to_ascii_uppercase())
    }

    /// 检查这个字符串里的所有字符是否都在 ASCII 范围内。
    ///
    /// 空字符串会返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// let ascii = OsString::from("hello!\n");
    /// let non_ascii = OsString::from("Grüße, Jürgen ❤");
    ///
    /// assert!(ascii.is_ascii());
    /// assert!(!non_ascii.is_ascii());
    /// ```
    #[stable(feature = "osstring_ascii", since = "1.53.0")]
    #[must_use]
    #[inline]
    pub fn is_ascii(&self) -> bool {
        self.inner.is_ascii()
    }

    /// 检查两个字符串在忽略 ASCII 大小写的情况下是否相同。
    ///
    /// 和 `to_ascii_lowercase(a) == to_ascii_lowercase(b)` 一样，
    /// 但不需要分配内存和复制临时值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsString;
    ///
    /// assert!(OsString::from("Ferris").eq_ignore_ascii_case("FERRIS"));
    /// assert!(OsString::from("Ferrös").eq_ignore_ascii_case("FERRöS"));
    /// assert!(!OsString::from("Ferrös").eq_ignore_ascii_case("FERRÖS"));
    /// ```
    #[stable(feature = "osstring_ascii", since = "1.53.0")]
    pub fn eq_ignore_ascii_case<S: AsRef<OsStr>>(&self, other: S) -> bool {
        self.inner.eq_ignore_ascii_case(&other.as_ref().inner)
    }

    /// 返回一个实现了 [`Display`] 的对象，用来安全地打印
    /// 可能包含非 Unicode 数据的 [`OsStr`]。这可能会进行有损
    /// 转换，取决于平台。如果你想要一个
    /// 会对 [`OsStr`] 做转义的实现，那么请改用 [`Debug`]，
    /// 而不是这个。
    ///
    /// [`Display`]: fmt::Display
    /// [`Debug`]: fmt::Debug
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::OsStr;
    ///
    /// let s = OsStr::new("Hello, world!");
    /// println!("{}", s.display());
    /// ```
    #[stable(feature = "os_str_display", since = "1.87.0")]
    #[must_use = "this does not display the `OsStr`; \
                  it returns an object that can be displayed"]
    #[inline]
    pub fn display(&self) -> Display<'_> {
        Display { os_str: self }
    }

    /// 以字符串切片 `&OsStr` 的形式返回同样的字符串。
    ///
    /// 直接在 `&OsStr` 上使用时，这个方法是多余的，但
    /// 它有助于把其他类似字符串的类型解引用成字符串切片，
    /// 比如指向 `Box<OsStr>` 或 `Arc<OsStr>` 的引用。
    #[inline]
    #[unstable(feature = "str_as_str", issue = "130366")]
    pub const fn as_os_str(&self) -> &OsStr {
        self
    }
}

#[stable(feature = "box_from_os_str", since = "1.17.0")]
impl From<&OsStr> for Box<OsStr> {
    /// 把这个字符串复制到一个新分配的 <code>[Box]&lt;[OsStr]&gt;</code> 里。
    #[inline]
    fn from(s: &OsStr) -> Box<OsStr> {
        Box::clone_from_ref(s)
    }
}

#[stable(feature = "box_from_mut_slice", since = "1.84.0")]
impl From<&mut OsStr> for Box<OsStr> {
    /// 把这个字符串复制到一个新分配的 <code>[Box]&lt;[OsStr]&gt;</code> 里。
    #[inline]
    fn from(s: &mut OsStr) -> Box<OsStr> {
        Self::from(&*s)
    }
}

#[stable(feature = "box_from_cow", since = "1.45.0")]
impl From<Cow<'_, OsStr>> for Box<OsStr> {
    /// 把一个 `Cow<'a, OsStr>` 转换成 <code>[Box]&lt;[OsStr]&gt;</code>，
    /// 如果内容是借来的，就复制一份。
    #[inline]
    fn from(cow: Cow<'_, OsStr>) -> Box<OsStr> {
        match cow {
            Cow::Borrowed(s) => Box::from(s),
            Cow::Owned(s) => Box::from(s),
        }
    }
}

#[stable(feature = "os_string_from_box", since = "1.18.0")]
impl From<Box<OsStr>> for OsString {
    /// 把一个 <code>[Box]<[OsStr]></code> 转换成 [`OsString`]，不进行复制，也
    /// 不进行分配。
    #[inline]
    fn from(boxed: Box<OsStr>) -> OsString {
        boxed.into_os_string()
    }
}

#[stable(feature = "box_from_os_string", since = "1.20.0")]
impl From<OsString> for Box<OsStr> {
    /// 把一个 [`OsString`] 转换成 <code>[Box]<[OsStr]></code>，不进行复制，也不进行分配。
    #[inline]
    fn from(s: OsString) -> Box<OsStr> {
        s.into_boxed_os_str()
    }
}

#[stable(feature = "more_box_slice_clone", since = "1.29.0")]
impl<A: Allocator + Clone> Clone for Box<OsStr, A> {
    #[inline]
    fn clone(&self) -> Self {
        Box::clone_from_ref_in(&**self, Self::allocator(self).clone())
    }
}

#[unstable(feature = "clone_to_uninit", issue = "126799")]
unsafe impl CloneToUninit for OsStr {
    #[inline]
    #[cfg_attr(debug_assertions, track_caller)]
    unsafe fn clone_to_uninit(&self, dst: *mut u8) {
        // SAFETY: we're just a transparent wrapper around a platform-specific Slice
        unsafe { self.inner.clone_to_uninit(dst) }
    }
}

#[stable(feature = "shared_from_slice2", since = "1.24.0")]
impl From<OsString> for Arc<OsStr> {
    /// 把一个 [`OsString`] 转换成 <code>[Arc]<[OsStr]></code>，方法是把 [`OsString`] 的
    /// 数据移动到一个新的 [`Arc`] 缓冲区里。
    #[inline]
    fn from(s: OsString) -> Arc<OsStr> {
        let arc = s.inner.into_arc();
        unsafe { Arc::from_raw(Arc::into_raw(arc) as *const OsStr) }
    }
}

#[stable(feature = "shared_from_slice2", since = "1.24.0")]
impl From<&OsStr> for Arc<OsStr> {
    /// 把这个字符串复制到一个新分配的 <code>[Arc]&lt;[OsStr]&gt;</code> 里。
    #[inline]
    fn from(s: &OsStr) -> Arc<OsStr> {
        let arc = s.inner.into_arc();
        unsafe { Arc::from_raw(Arc::into_raw(arc) as *const OsStr) }
    }
}

#[stable(feature = "shared_from_mut_slice", since = "1.84.0")]
impl From<&mut OsStr> for Arc<OsStr> {
    /// 把这个字符串复制到一个新分配的 <code>[Arc]&lt;[OsStr]&gt;</code> 里。
    #[inline]
    fn from(s: &mut OsStr) -> Arc<OsStr> {
        Arc::from(&*s)
    }
}

#[stable(feature = "shared_from_slice2", since = "1.24.0")]
impl From<OsString> for Rc<OsStr> {
    /// 把一个 [`OsString`] 转换成 <code>[Rc]<[OsStr]></code>，方法是把 [`OsString`] 的
    /// 数据移动到一个新的 [`Rc`] 缓冲区里。
    #[inline]
    fn from(s: OsString) -> Rc<OsStr> {
        let rc = s.inner.into_rc();
        unsafe { Rc::from_raw(Rc::into_raw(rc) as *const OsStr) }
    }
}

#[stable(feature = "shared_from_slice2", since = "1.24.0")]
impl From<&OsStr> for Rc<OsStr> {
    /// 把这个字符串复制到一个新分配的 <code>[Rc]&lt;[OsStr]&gt;</code> 里。
    #[inline]
    fn from(s: &OsStr) -> Rc<OsStr> {
        let rc = s.inner.into_rc();
        unsafe { Rc::from_raw(Rc::into_raw(rc) as *const OsStr) }
    }
}

#[stable(feature = "shared_from_mut_slice", since = "1.84.0")]
impl From<&mut OsStr> for Rc<OsStr> {
    /// 把这个字符串复制到一个新分配的 <code>[Rc]&lt;[OsStr]&gt;</code> 里。
    #[inline]
    fn from(s: &mut OsStr) -> Rc<OsStr> {
        Rc::from(&*s)
    }
}

#[stable(feature = "cow_from_osstr", since = "1.28.0")]
impl<'a> From<OsString> for Cow<'a, OsStr> {
    /// 把这个字符串移动到一个 [`Cow::Owned`] 里。
    #[inline]
    fn from(s: OsString) -> Cow<'a, OsStr> {
        Cow::Owned(s)
    }
}

#[stable(feature = "cow_from_osstr", since = "1.28.0")]
impl<'a> From<&'a OsStr> for Cow<'a, OsStr> {
    /// 把这个字符串引用转换成一个 [`Cow::Borrowed`]。
    #[inline]
    fn from(s: &'a OsStr) -> Cow<'a, OsStr> {
        Cow::Borrowed(s)
    }
}

#[stable(feature = "cow_from_osstr", since = "1.28.0")]
impl<'a> From<&'a OsString> for Cow<'a, OsStr> {
    /// 把这个字符串引用转换成一个 [`Cow::Borrowed`]。
    #[inline]
    fn from(s: &'a OsString) -> Cow<'a, OsStr> {
        Cow::Borrowed(s.as_os_str())
    }
}

#[stable(feature = "osstring_from_cow_osstr", since = "1.28.0")]
impl<'a> From<Cow<'a, OsStr>> for OsString {
    /// 把一个 `Cow<'a, OsStr>` 转换成一个 [`OsString`]，
    /// 如果内容是借来的，就复制一份。
    #[inline]
    fn from(s: Cow<'a, OsStr>) -> Self {
        s.into_owned()
    }
}

#[stable(feature = "str_tryfrom_osstr_impl", since = "1.72.0")]
impl<'a> TryFrom<&'a OsStr> for &'a str {
    type Error = crate::str::Utf8Error;

    /// 尝试把一个 `&OsStr` 转换成 `&str`。
    ///
    /// ```
    /// use std::ffi::OsStr;
    ///
    /// let os_str = OsStr::new("foo");
    /// let as_str = <&str>::try_from(os_str).unwrap();
    /// assert_eq!(as_str, "foo");
    /// ```
    fn try_from(value: &'a OsStr) -> Result<Self, Self::Error> {
        value.inner.to_str()
    }
}

#[stable(feature = "box_default_extra", since = "1.17.0")]
impl Default for Box<OsStr> {
    #[inline]
    fn default() -> Box<OsStr> {
        let rw = Box::into_raw(Slice::empty_box()) as *mut OsStr;
        unsafe { Box::from_raw(rw) }
    }
}

#[stable(feature = "osstring_default", since = "1.9.0")]
impl Default for &OsStr {
    /// 创建一个空的 `OsStr`。
    #[inline]
    fn default() -> Self {
        OsStr::new("")
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialEq for OsStr {
    #[inline]
    fn eq(&self, other: &OsStr) -> bool {
        self.as_encoded_bytes().eq(other.as_encoded_bytes())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialEq<str> for OsStr {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        *self == *OsStr::new(other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialEq<OsStr> for str {
    #[inline]
    fn eq(&self, other: &OsStr) -> bool {
        *other == *OsStr::new(self)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Eq for OsStr {}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialOrd for OsStr {
    #[inline]
    fn partial_cmp(&self, other: &OsStr) -> Option<cmp::Ordering> {
        self.as_encoded_bytes().partial_cmp(other.as_encoded_bytes())
    }
    #[inline]
    fn lt(&self, other: &OsStr) -> bool {
        self.as_encoded_bytes().lt(other.as_encoded_bytes())
    }
    #[inline]
    fn le(&self, other: &OsStr) -> bool {
        self.as_encoded_bytes().le(other.as_encoded_bytes())
    }
    #[inline]
    fn gt(&self, other: &OsStr) -> bool {
        self.as_encoded_bytes().gt(other.as_encoded_bytes())
    }
    #[inline]
    fn ge(&self, other: &OsStr) -> bool {
        self.as_encoded_bytes().ge(other.as_encoded_bytes())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl PartialOrd<str> for OsStr {
    #[inline]
    fn partial_cmp(&self, other: &str) -> Option<cmp::Ordering> {
        self.partial_cmp(OsStr::new(other))
    }
}

// FIXME (#19470): cannot provide PartialOrd<OsStr> for str until we
// have more flexible coherence rules.

#[stable(feature = "rust1", since = "1.0.0")]
impl Ord for OsStr {
    #[inline]
    fn cmp(&self, other: &OsStr) -> cmp::Ordering {
        self.as_encoded_bytes().cmp(other.as_encoded_bytes())
    }
}

macro_rules! impl_cmp {
    ($lhs:ty, $rhs: ty) => {
        #[stable(feature = "cmp_os_str", since = "1.8.0")]
        impl PartialEq<$rhs> for $lhs {
            #[inline]
            fn eq(&self, other: &$rhs) -> bool {
                <OsStr as PartialEq>::eq(self, other)
            }
        }

        #[stable(feature = "cmp_os_str", since = "1.8.0")]
        impl PartialEq<$lhs> for $rhs {
            #[inline]
            fn eq(&self, other: &$lhs) -> bool {
                <OsStr as PartialEq>::eq(self, other)
            }
        }

        #[stable(feature = "cmp_os_str", since = "1.8.0")]
        impl PartialOrd<$rhs> for $lhs {
            #[inline]
            fn partial_cmp(&self, other: &$rhs) -> Option<cmp::Ordering> {
                <OsStr as PartialOrd>::partial_cmp(self, other)
            }
        }

        #[stable(feature = "cmp_os_str", since = "1.8.0")]
        impl PartialOrd<$lhs> for $rhs {
            #[inline]
            fn partial_cmp(&self, other: &$lhs) -> Option<cmp::Ordering> {
                <OsStr as PartialOrd>::partial_cmp(self, other)
            }
        }
    };
}

impl_cmp!(OsString, OsStr);
impl_cmp!(OsString, &OsStr);
impl_cmp!(Cow<'_, OsStr>, OsStr);
impl_cmp!(Cow<'_, OsStr>, &OsStr);
impl_cmp!(Cow<'_, OsStr>, OsString);

#[stable(feature = "rust1", since = "1.0.0")]
impl Hash for OsStr {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_encoded_bytes().hash(state)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for OsStr {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.inner, formatter)
    }
}

/// 这是一个辅助结构体，用于通过 [`format!`] 和 `{}` 安全地打印 [`OsStr`]。
///
/// 一个 [`OsStr`] 可能包含非 Unicode 的数据。这个 `struct` 实现
/// [`Display`] trait 的方式能减轻这个问题。它是由
/// [`display`](OsStr::display) 方法创建的，这个方法在 [`OsStr`] 上。它可能会进行有损
/// 转换，取决于平台。如果你想要一个
/// 会对 [`OsStr`] 做转义的实现，请改用 [`Debug`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::ffi::OsStr;
///
/// let s = OsStr::new("Hello, world!");
/// println!("{}", s.display());
/// ```
///
/// [`Display`]: fmt::Display
/// [`format!`]: crate::format
#[stable(feature = "os_str_display", since = "1.87.0")]
pub struct Display<'a> {
    os_str: &'a OsStr,
}

#[stable(feature = "os_str_display", since = "1.87.0")]
impl fmt::Debug for Display<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.os_str, f)
    }
}

#[stable(feature = "os_str_display", since = "1.87.0")]
impl fmt::Display for Display<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.os_str.inner, f)
    }
}

#[unstable(feature = "slice_concat_ext", issue = "none", reason = "implementation detail")]
impl<S: Borrow<OsStr>> alloc::slice::Join<&OsStr> for [S] {
    type Output = OsString;

    fn join(slice: &Self, sep: &OsStr) -> OsString {
        let Some((first, suffix)) = slice.split_first() else {
            return OsString::new();
        };
        let first_owned = first.borrow().to_owned();
        suffix.iter().fold(first_owned, |mut a, b| {
            a.push(sep);
            a.push(b.borrow());
            a
        })
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Borrow<OsStr> for OsString {
    #[inline]
    fn borrow(&self) -> &OsStr {
        &self[..]
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl ToOwned for OsStr {
    type Owned = OsString;
    #[inline]
    fn to_owned(&self) -> OsString {
        self.to_os_string()
    }
    #[inline]
    fn clone_into(&self, target: &mut OsString) {
        self.inner.clone_into(&mut target.inner)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl AsRef<OsStr> for OsStr {
    #[inline]
    fn as_ref(&self) -> &OsStr {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<OsStr> for OsString {
    #[inline]
    fn as_ref(&self) -> &OsStr {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<OsStr> for str {
    #[inline]
    fn as_ref(&self) -> &OsStr {
        OsStr::from_inner(Slice::from_str(self))
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<OsStr> for String {
    #[inline]
    fn as_ref(&self) -> &OsStr {
        (**self).as_ref()
    }
}

impl FromInner<Buf> for OsString {
    #[inline]
    fn from_inner(buf: Buf) -> OsString {
        OsString { inner: buf }
    }
}

impl IntoInner<Buf> for OsString {
    #[inline]
    fn into_inner(self) -> Buf {
        self.inner
    }
}

impl AsInner<Slice> for OsStr {
    #[inline]
    fn as_inner(&self) -> &Slice {
        &self.inner
    }
}

#[stable(feature = "osstring_from_str", since = "1.45.0")]
impl FromStr for OsString {
    type Err = !;

    #[inline]
    fn from_str(s: &str) -> Result<Self, !> {
        Ok(OsString::from(s))
    }
}

#[stable(feature = "osstring_extend", since = "1.52.0")]
impl Extend<OsString> for OsString {
    #[inline]
    fn extend<I: IntoIterator<Item = OsString>>(&mut self, iter: I) {
        for s in iter {
            self.push(&s);
        }
    }
}

#[stable(feature = "osstring_extend", since = "1.52.0")]
impl<'a> Extend<&'a OsStr> for OsString {
    #[inline]
    fn extend<I: IntoIterator<Item = &'a OsStr>>(&mut self, iter: I) {
        for s in iter {
            self.push(s);
        }
    }
}

#[stable(feature = "osstring_extend", since = "1.52.0")]
impl<'a> Extend<Cow<'a, OsStr>> for OsString {
    #[inline]
    fn extend<I: IntoIterator<Item = Cow<'a, OsStr>>>(&mut self, iter: I) {
        for s in iter {
            self.push(&s);
        }
    }
}

#[stable(feature = "osstring_extend", since = "1.52.0")]
impl FromIterator<OsString> for OsString {
    #[inline]
    fn from_iter<I: IntoIterator<Item = OsString>>(iter: I) -> Self {
        let mut iterator = iter.into_iter();

        // Because we're iterating over `OsString`s, we can avoid at least
        // one allocation by getting the first string from the iterator
        // and appending to it all the subsequent strings.
        match iterator.next() {
            None => OsString::new(),
            Some(mut buf) => {
                buf.extend(iterator);
                buf
            }
        }
    }
}

#[stable(feature = "osstring_extend", since = "1.52.0")]
impl<'a> FromIterator<&'a OsStr> for OsString {
    #[inline]
    fn from_iter<I: IntoIterator<Item = &'a OsStr>>(iter: I) -> Self {
        let mut buf = Self::new();
        for s in iter {
            buf.push(s);
        }
        buf
    }
}

#[stable(feature = "osstring_extend", since = "1.52.0")]
impl<'a> FromIterator<Cow<'a, OsStr>> for OsString {
    #[inline]
    fn from_iter<I: IntoIterator<Item = Cow<'a, OsStr>>>(iter: I) -> Self {
        let mut iterator = iter.into_iter();

        // Because we're iterating over `OsString`s, we can avoid at least
        // one allocation by getting the first owned string from the iterator
        // and appending to it all the subsequent strings.
        match iterator.next() {
            None => OsString::new(),
            Some(Cow::Owned(mut buf)) => {
                buf.extend(iterator);
                buf
            }
            Some(Cow::Borrowed(buf)) => {
                let mut buf = OsString::from(buf);
                buf.extend(iterator);
                buf
            }
        }
    }
}
