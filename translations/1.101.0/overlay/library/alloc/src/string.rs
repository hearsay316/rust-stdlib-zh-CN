//! 一种按 UTF-8 编码、可以增长的字符串。
//!
//! 这个模块包含 [`String`] 类型、用来把别的值转换成字符串的 [`ToString`] trait（规定类型需提供哪些能力的约定），以及几种
//! 可能在使用
//! [`String`] 时产生的错误类型。
//!
//! # <a id="examples"></a>示例
//!
//! 用字符串字面量（直接写在代码里的字符串文本）创建新的 [`String`] 有多种方法：
//!
//! ```
//! let s = "Hello".to_string();
//!
//! let s = String::from("world");
//! let s: String = "also this".into();
//! ```
//!
//! 你可以用拼接的办法，从一个已有的 [`String`] 创建出一个新的字符串，拼接时要用
//! `+` 运算符：
//!
//! ```
//! let s = "Hello".to_string();
//!
//! let message = s + " world!";
//! ```
//!
//! 如果你有一个装着有效 UTF-8 字节的向量，就可以用它做出一个 [`String`]。
//! 反过来做也可以。
//!
//! ```
//! let sparkle_heart = vec![240, 159, 146, 150];
//!
//! // We know these bytes are valid, so we'll use `unwrap()`.
//! let sparkle_heart = String::from_utf8(sparkle_heart).unwrap();
//!
//! assert_eq!("💖", sparkle_heart);
//!
//! let bytes = sparkle_heart.into_bytes();
//!
//! assert_eq!(bytes, [240, 159, 146, 150]);
//! ```

#![stable(feature = "rust1", since = "1.0.0")]

#[cfg(not(no_global_oom_handling))]
use core::ascii;
use core::error::Error;
use core::iter::FusedIterator;
#[cfg(not(no_global_oom_handling))]
use core::iter::from_fn;
#[cfg(not(no_global_oom_handling))]
use core::mem::MaybeUninit;
#[cfg(not(no_global_oom_handling))]
use core::num::Saturating;
#[cfg(not(no_global_oom_handling))]
use core::ops::Add;
#[cfg(not(no_global_oom_handling))]
use core::ops::AddAssign;
use core::ops::{self, Range, RangeBounds};
use core::str::pattern::{Pattern, Utf8Pattern};
use core::{fmt, hash, ptr, slice};

#[cfg(not(no_global_oom_handling))]
use crate::alloc::Allocator;
#[cfg(not(no_global_oom_handling))]
use crate::borrow::{Cow, ToOwned};
use crate::boxed::Box;
use crate::collections::TryReserveError;
use crate::str::{self, CharIndices, Chars, Utf8Error, from_utf8_unchecked_mut};
#[cfg(not(no_global_oom_handling))]
use crate::str::{FromStr, from_boxed_utf8_unchecked};
use crate::vec::{self, Vec};

/// 一种按 UTF-8 编码、可以增长的字符串。
///
/// `String` 是最常见的字符串类型。它拥有字符串内容的
/// 所有权，这些内容存放在堆（程序运行时动态分配的内存区域）里的一块缓冲区中（参见[表示方式](#representation)）。
/// 它和与它对应的借用形式，也就是基本类型 [`str`]，关系非常密切。
///
/// # <a id="examples"></a>示例
///
/// 对于[字面量字符串][`&str`]，可以用 [`String::from`] 创建一个 `String`：
///
/// [`String::from`]: From::from
///
/// ```
/// let hello = String::from("Hello, world!");
/// ```
///
/// 可以给 `String` 追加一个 [`char`]，用的是 [`push`] 方法；
/// 也可以追加一段 [`&str`]，用的是 [`push_str`] 方法：
///
/// ```
/// let mut hello = String::from("Hello, ");
///
/// hello.push('w');
/// hello.push_str("orld!");
/// ```
///
/// [`push`]: String::push
/// [`push_str`]: String::push_str
///
/// 如果你有一个装着 UTF-8 字节的向量，就可以用它创建一个 `String`，用的是
/// [`from_utf8`] 方法：
///
/// ```
/// // some bytes, in a vector
/// let sparkle_heart = vec![240, 159, 146, 150];
///
/// // We know these bytes are valid, so we'll use `unwrap()`.
/// let sparkle_heart = String::from_utf8(sparkle_heart).unwrap();
///
/// assert_eq!("💖", sparkle_heart);
/// ```
///
/// [`from_utf8`]: String::from_utf8
///
/// # UTF-8
///
/// `String` 总是有效的 UTF-8。如果你需要不是 UTF-8 的字符串，可以考虑
/// [`OsString`]。两者类似，只是没有必须满足 UTF-8 的限制。由于 UTF-8
/// 是一种宽度可变的编码（每个字符占用的字节数不同），所以 `String` 通常比
/// 由相同的 `char` 组成的数组更小：
///
/// ```
/// // `s` is ASCII which represents each `char` as one byte
/// let s = "hello";
/// assert_eq!(s.len(), 5);
///
/// // A `char` array with the same contents would be longer because
/// // every `char` is four bytes
/// let s = ['h', 'e', 'l', 'l', 'o'];
/// let size: usize = s.into_iter().map(|c| size_of_val(&c)).sum();
/// assert_eq!(size, 20);
///
/// // However, for non-ASCII strings, the difference will be smaller
/// // and sometimes they are the same
/// let s = "💖💖💖💖💖";
/// assert_eq!(s.len(), 20);
///
/// let s = ['💖', '💖', '💖', '💖', '💖'];
/// let size: usize = s.into_iter().map(|c| size_of_val(&c)).sum();
/// assert_eq!(size, 20);
/// ```
///
/// 这就引出了一些有意思的问题：`s[i]` 应该怎样工作？
/// 这里的 `i` 应该是什么？有几种选择，包括字节索引（按字节的位置编号），以及
/// `char` 索引；不过，因为是 UTF-8 编码，只有字节索引
/// 才能做到常数时间的索引（花的时间不随字符串长度而变）。例如，要取得第 `i` 个 `char`，
/// 可以用 [`chars`]：
///
/// ```
/// let s = "hello";
/// let third_character = s.chars().nth(2);
/// assert_eq!(third_character, Some('l'));
///
/// let s = "💖💖💖💖💖";
/// let third_character = s.chars().nth(2);
/// assert_eq!(third_character, Some('💖'));
/// ```
///
/// 接下来，`s[i]` 应该返回什么？由于索引返回的是指向
/// 底层数据的引用，所以它可能返回 `&u8`、`&[u8]`，或者类似的东西。
/// 由于我们只提供了一个索引，返回 `&u8` 是最合理的，但这
/// 可能不是用户期望的结果，而且这个结果本来就可以明确地通过
/// [`as_bytes()`] 得到：
///
/// ```
/// // The first byte is 104 - the byte value of `'h'`
/// let s = "hello";
/// assert_eq!(s.as_bytes()[0], 104);
/// // or
/// assert_eq!(s.as_bytes()[0], b'h');
///
/// // The first byte is 240 which isn't obviously useful
/// let s = "💖💖💖💖💖";
/// assert_eq!(s.as_bytes()[0], 240);
/// ```
///
/// 由于有这些含糊之处和限制，用 `usize` 做索引干脆就被
/// 禁止了：
///
/// ```compile_fail,E0277
/// let s = "hello";
///
/// // The following will not compile!
/// println!("The first letter of s is {}", s[0]);
/// ```
///
/// 不过，`&s[i..j]` 应该怎么工作就比较清楚了（也就是
/// 用范围做索引）。它应该接受字节索引（这样才能是常数时间），
/// 并返回一个按 UTF-8 编码的 `&str`。这种做法也叫“字符串切片”（string slicing）。
/// 注意：如果给出的字节索引（按字节计数的位置编号）不是字符
/// 边界（字符在字节序列里开始或结束的位置），就会发生 panic（程序报错并中断操作）。详情见 [`is_char_boundary`]。关于字符串切片的更多细节，请看为
/// [`SliceIndex<str>`] 提供的那些实现。想要不会 panic 的
/// 字符串切片版本，请用 [`get`]。
///
/// [`OsString`]: ../../std/ffi/struct.OsString.html "ffi::OsString"
/// [`SliceIndex<str>`]: core::slice::SliceIndex
/// [`as_bytes()`]: str::as_bytes
/// [`get`]: str::get
/// [`is_char_boundary`]: str::is_char_boundary
///
/// [`bytes`] 和 [`chars`] 这两个方法返回的都是迭代器（能一个一个取出元素的东西），分别用来遍历字符串的
/// 字节和码点（Unicode 给每个字符分配的编号，可以粗略地当成一个字符）。如果想连同
/// 字节索引一起遍历码点，请用 [`char_indices`]。
///
/// [`bytes`]: str::bytes
/// [`chars`]: str::chars
/// [`char_indices`]: str::char_indices
///
/// # <a id="deref"></a>Deref（解引用）
///
/// `String` 实现了 <code>[Deref]<Target = [str]></code>，所以继承了 [`str`] 的全部
/// 方法。此外，这意味着你可以把 `String` 传给一个
/// 接受 [`&str`] 的函数，只要在前面加上一个和号（`&`）：
///
/// ```
/// fn takes_str(s: &str) { }
///
/// let s = String::from("Hello");
///
/// takes_str(&s);
/// ```
///
/// 这样会从这个 `String` 创建出一个 [`&str`]，并把它传进去。这种
/// 转换的开销非常小，所以一般来说，函数都会接受
/// [`&str`] 作为参数，除非它们需要 `String`，而且是出于某种具体的
/// 理由。
///
/// 在某些情况下，Rust 没有足够的信息来完成这种
/// 转换，这种转换叫作 [`Deref`] 强制转换（解引用强制转换：编译器自动帮你顺着引用取出它指向的值，把一种引用变成另一种引用）。在下面的例子中，一个字符串
/// 切片 [`&'a str`][`&str`] 实现了 `TraitExample` 这个 trait（接口，规定了一组方法），而函数
/// `example_func` 接受任何实现了这个 trait 的东西。在这个例子中，Rust
/// 需要做两次隐式（不用你写出来、自动进行的）转换，而 Rust 没有办法
/// 做到这一点。因此，下面的例子无法通过编译。
///
/// ```compile_fail,E0277
/// trait TraitExample {}
///
/// impl<'a> TraitExample for &'a str {}
///
/// fn example_func<A: TraitExample>(example_arg: A) {}
///
/// let example_string = String::from("example_string");
/// example_func(&example_string);
/// ```
///
/// 有两种行得通的替代做法。第一种是把
/// `example_func(&example_string);` 这一行改成
/// `example_func(example_string.as_str());`，这里用到了 [`as_str()`] 方法，
/// 它能明确地取出这段文字所在的字符串切片。第二种
/// 做法是把 `example_func(&example_string);` 改成
/// `example_func(&*example_string);`。在这种情况下，我们是先把一个
/// `String` 解引用成 [`str`]，再取得这个 [`str`] 的引用，把它变回
/// [`&str`]。第二种写法更符合 Rust 的惯用写法，不过两种写法都能明确地完成
/// 转换，而不必依赖隐式转换。
///
/// # <a id="representation"></a>内存布局
///
/// 一个 `String` 由三个部分组成：一个指向某些字节的指针（记录一块内存放在哪里的值）、一个
/// 长度，以及一个容量。指针指向 `String` 用来
/// 存放数据的内部缓冲区（一块用来存放数据的连续内存）。长度是目前已经存放在
/// 缓冲区里的字节数，容量则是缓冲区的大小（以字节计）。因此，
/// 长度总是小于或等于容量。
///
/// 这个缓冲区总是存放在堆（程序运行时可以按需要申请、用完再归还的内存区域）上。
///
/// 你可以用 [`as_ptr`]、[`len`] 和 [`capacity`] 这几个
/// 方法来查看这几项：
///
/// ```
/// let story = String::from("Once upon a time...");
///
/// // Deconstruct the String into parts.
/// let (ptr, len, capacity) = story.into_raw_parts();
///
/// // story has nineteen bytes
/// assert_eq!(19, len);
///
/// // We can re-build a String out of ptr, len, and capacity. This is all
/// // unsafe because we are responsible for making sure the components are
/// // valid:
/// let s = unsafe { String::from_raw_parts(ptr, len, capacity) } ;
///
/// assert_eq!(String::from("Once upon a time..."), s);
/// ```
///
/// [`as_ptr`]: str::as_ptr
/// [`len`]: String::len
/// [`capacity`]: String::capacity
///
/// 如果一个 `String` 有足够的容量，那么往里面添加元素时就不会
/// 重新分配内存。比如，看看下面这个程序：
///
/// ```
/// let mut s = String::new();
///
/// println!("{}", s.capacity());
///
/// for _ in 0..5 {
///     s.push_str("hello");
///     println!("{}", s.capacity());
/// }
/// ```
///
/// 它会输出下面的内容：
///
/// ```text
/// 0
/// 8
/// 16
/// 16
/// 32
/// 32
/// ```
///
/// 一开始，我们完全没有分配任何内存；但随着我们不断往字符串后面
/// 追加内容，它会相应地增加自己的容量。如果我们换一种做法，用
/// [`with_capacity`] 方法在一开始就分配好正确的容量：
///
/// ```
/// let mut s = String::with_capacity(25);
///
/// println!("{}", s.capacity());
///
/// for _ in 0..5 {
///     s.push_str("hello");
///     println!("{}", s.capacity());
/// }
/// ```
///
/// [`with_capacity`]: String::with_capacity
///
/// 最后得到的输出就不一样了：
///
/// ```text
/// 25
/// 25
/// 25
/// 25
/// 25
/// 25
/// ```
///
/// 在这里，就不需要在循环里面再分配更多内存了。
///
/// [str]: prim@str "str"
/// [`str`]: prim@str "str"
/// [`&str`]: prim@str "&str"
/// [Deref]: core::ops::Deref "ops::Deref"
/// [`Deref`]: core::ops::Deref "ops::Deref"
/// [`as_str()`]: String::as_str
#[derive(PartialEq, PartialOrd, Eq, Ord)]
#[stable(feature = "rust1", since = "1.0.0")]
#[lang = "String"]
pub struct String {
    vec: Vec<u8>,
}

/// 把一个 UTF-8 字节向量（一种可以增长的数组）转换成 `String` 时可能得到的错误值。
///
/// 这个类型是 [`String`] 上 [`from_utf8`] 方法的错误类型。它
/// 的设计刻意避免了重新分配内存：
/// [`into_bytes`] 方法会把当初用来尝试
/// 转换的那个字节向量交还给你。
///
/// [`from_utf8`]: String::from_utf8
/// [`into_bytes`]: FromUtf8Error::into_bytes
///
/// [`std::str`] 提供的 [`Utf8Error`] 类型表示一种错误：把一个
/// [`u8`] 切片转换成 [`&str`] 时可能会发生这种错误。从这个意义上说，它相当于
/// `FromUtf8Error` 的对应物，而且你可以从一个 `FromUtf8Error`
/// 通过 [`utf8_error`] 方法得到它。
///
/// [`Utf8Error`]: str::Utf8Error "std::str::Utf8Error"
/// [`std::str`]: core::str "std::str"
/// [`&str`]: prim@str "&str"
/// [`utf8_error`]: FromUtf8Error::utf8_error
///
/// # <a id="examples"></a>示例
///
/// ```
/// // some invalid bytes, in a vector
/// let bytes = vec![0, 159];
///
/// let value = String::from_utf8(bytes);
///
/// assert!(value.is_err());
/// assert_eq!(vec![0, 159], value.unwrap_err().into_bytes());
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(no_global_oom_handling), derive(Clone))]
#[derive(Debug, PartialEq, Eq)]
pub struct FromUtf8Error {
    bytes: Vec<u8>,
    error: Utf8Error,
}

/// 把一个 UTF-16 字节切片转换成 `String` 时可能得到的错误值。
///
/// 这个类型是 [`String`] 上 [`from_utf16`] 方法的错误类型。
///
/// [`from_utf16`]: String::from_utf16
///
/// # <a id="examples"></a>示例
///
/// ```
/// // 𝄞mu<invalid>ic
/// let v = &[0xD834, 0xDD1E, 0x006d, 0x0075,
///           0xD800, 0x0069, 0x0063];
///
/// assert!(String::from_utf16(v).is_err());
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FromUtf16Error {
    kind: FromUtf16ErrorKind,
}

#[cfg_attr(no_global_oom_handling, expect(dead_code))]
#[derive(Clone, PartialEq, Eq, Debug)]
enum FromUtf16ErrorKind {
    LoneSurrogate,
    OddBytes,
}

impl String {
    /// 创建一个新的空 `String`。
    ///
    /// 由于这个 `String` 是空的，它不会分配任何初始
    /// 缓冲区。虽然这让最初这一步操作的开销非常
    /// 小，但等你以后添加
    /// 数据时，它可能会导致过多的内存分配。如果你大概知道这个 `String` 会装多少数据，
    /// 可以考虑用 [`with_capacity`] 方法，避免之后出现过多的
    /// 重新分配内存。
    ///
    /// [`with_capacity`]: String::with_capacity
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = String::new();
    /// ```
    #[inline]
    #[rustc_const_stable(feature = "const_string_new", since = "1.39.0")]
    #[rustc_diagnostic_item = "string_new"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub const fn new() -> String {
        String { vec: Vec::new() }
    }

    /// 创建一个新的空 `String`，它的容量至少是指定的大小。
    ///
    /// `String` 内部有一个缓冲区用来存放数据。容量就是
    /// 这个缓冲区的长度，可以用 [`capacity`]
    /// 方法查询到。这个方法会创建一个空的 `String`，不过它一开始就带有
    /// 一个至少能容纳 `capacity` 个字节的缓冲区。当你
    /// 可能要往这个 `String` 里追加大量数据时，这就很有用，它能减少
    /// 它需要重新分配内存的次数。
    ///
    /// [`capacity`]: String::capacity
    ///
    /// 如果给定的容量是 `0`，就不会分配任何内存，这时这个方法
    /// 和 [`new`] 方法完全一样。
    ///
    /// [`new`]: String::new
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果容量（按 _字节_ 计）超过了 `isize::MAX`，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::with_capacity(10);
    ///
    /// // The String contains no chars, even though it has capacity for more
    /// assert_eq!(s.len(), 0);
    ///
    /// // These are all done without reallocating...
    /// let cap = s.capacity();
    /// for _ in 0..10 {
    ///     s.push('a');
    /// }
    ///
    /// assert_eq!(s.capacity(), cap);
    ///
    /// // ...but this may make the string reallocate
    /// s.push('a');
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub fn with_capacity(capacity: usize) -> String {
        String { vec: Vec::with_capacity(capacity) }
    }

    /// 创建一个新的空 `String`，它的容量至少是指定的大小。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果容量超过了 `isize::MAX` 个字节，就返回 [`Err`]；
    /// 内存分配器（负责申请和归还内存的部件）报告失败时也一样。
    ///
    #[inline]
    #[unstable(feature = "try_with_capacity", issue = "91913")]
    pub fn try_with_capacity(capacity: usize) -> Result<String, TryReserveError> {
        Ok(String { vec: Vec::try_with_capacity(capacity)? })
    }

    /// 把一个字节向量转换成 `String`。
    ///
    /// 字符串（[`String`]）是由字节（[`u8`]）组成的，而字节向量
    /// （[`Vec<u8>`]）也是由字节组成的，所以这个函数只是在这两者
    /// 之间转换。不过，并不是所有字节切片都是合法的 `String`，因为 `String`
    /// 要求内容必须是合法的 UTF-8。`from_utf8()` 会先检查，
    /// 确认这些字节是合法的 UTF-8，然后才进行转换。
    ///
    /// 如果你确定这个字节切片是合法的 UTF-8，并且不想
    /// 花费有效性检查的开销，那么有一个不安全（unsafe）的版本
    /// 可以用：[`from_utf8_unchecked`]，它的行为
    /// 相同，只是跳过了检查。
    ///
    /// 这个方法会注意做到不复制这个向量，
    /// 这是为了效率。
    ///
    /// 如果你要的是 [`&str`] 而不是 `String`，请考虑
    /// 使用 [`str::from_utf8`]。
    ///
    /// 与这个方法相反的操作是 [`into_bytes`]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果这个切片不是合法的 UTF-8，就返回 [`Err`]，其中带有说明，解释
    /// 为什么给出的这些字节不是 UTF-8。你传进来的那个向量也会包含在里面。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// // some bytes, in a vector
    /// let sparkle_heart = vec![240, 159, 146, 150];
    ///
    /// // We know these bytes are valid, so we'll use `unwrap()`.
    /// let sparkle_heart = String::from_utf8(sparkle_heart).unwrap();
    ///
    /// assert_eq!("💖", sparkle_heart);
    /// ```
    ///
    /// 不正确的字节：
    ///
    /// ```
    /// // some invalid bytes, in a vector
    /// let sparkle_heart = vec![0, 159, 146, 150];
    ///
    /// assert!(String::from_utf8(sparkle_heart).is_err());
    /// ```
    ///
    /// 更多细节请看 [`FromUtf8Error`] 的文档，那里说明了你可以拿
    /// 这个错误做什么。
    ///
    /// [`from_utf8_unchecked`]: String::from_utf8_unchecked
    /// [`Vec<u8>`]: crate::vec::Vec "Vec"
    /// [`&str`]: prim@str "&str"
    /// [`into_bytes`]: String::into_bytes
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "string_from_utf8"]
    pub fn from_utf8(vec: Vec<u8>) -> Result<String, FromUtf8Error> {
        match str::from_utf8(&vec) {
            Ok(..) => Ok(String { vec }),
            Err(e) => Err(FromUtf8Error { bytes: vec, error: e }),
        }
    }

    /// 把一个字节切片转换成字符串，其中无效的字符也会被一并处理。
    ///
    /// 字符串是由字节（[`u8`]）组成的，而字节切片
    /// （[`&[u8]`][byteslice]）也是由字节组成的，所以这个函数是在
    /// 这两者之间转换。不过，并不是所有字节切片都是合法的字符串，因为字符串
    /// 必须是合法的 UTF-8。在这次转换过程中，
    /// `from_utf8_lossy()` 会把所有无效的 UTF-8 序列替换成
    /// [`U+FFFD REPLACEMENT CHARACTER`][U+FFFD]，它看起来是这样的：�
    ///
    /// [byteslice]: prim@slice
    /// [U+FFFD]: char::REPLACEMENT_CHARACTER
    ///
    /// 如果你确定这个字节切片是合法的 UTF-8，并且不想
    /// 花费转换的开销，那么有一个不安全（unsafe）的版本
    /// 可以用：[`from_utf8_unchecked`]，它的行为
    /// 相同，只是跳过了检查。
    ///
    /// [`from_utf8_unchecked`]: String::from_utf8_unchecked
    ///
    /// 这个函数返回一个 [`Cow<'a, str>`]。如果我们的字节切片不是合法的
    /// UTF-8，就需要插入替换字符，这会
    /// 改变字符串的大小，因此需要一个 `String`。但如果
    /// 它本来就是合法的 UTF-8，就不需要新分配内存。这个返回
    /// 类型让我们能处理这两种情况。
    ///
    /// [`Cow<'a, str>`]: crate::borrow::Cow "borrow::Cow"
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// // some bytes, in a vector
    /// let sparkle_heart = vec![240, 159, 146, 150];
    ///
    /// let sparkle_heart = String::from_utf8_lossy(&sparkle_heart);
    ///
    /// assert_eq!("💖", sparkle_heart);
    /// ```
    ///
    /// 不正确的字节：
    ///
    /// ```
    /// // some invalid bytes
    /// let input = b"Hello \xF0\x90\x80World";
    /// let output = String::from_utf8_lossy(input);
    ///
    /// assert_eq!("Hello �World", output);
    /// ```
    #[must_use]
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn from_utf8_lossy(v: &[u8]) -> Cow<'_, str> {
        let mut iter = v.utf8_chunks();

        let Some(chunk) = iter.next() else {
            return Cow::Borrowed("");
        };
        let first_valid = chunk.valid();
        if chunk.invalid().is_empty() {
            debug_assert_eq!(first_valid.len(), v.len());
            return Cow::Borrowed(first_valid);
        }

        const REPLACEMENT: &str = "\u{FFFD}";

        let mut res = String::with_capacity(v.len());
        res.push_str(first_valid);
        res.push_str(REPLACEMENT);

        for chunk in iter {
            res.push_str(chunk.valid());
            if !chunk.invalid().is_empty() {
                res.push_str(REPLACEMENT);
            }
        }

        Cow::Owned(res)
    }

    /// 把一个 [`Vec<u8>`] 转换成 `String`，并把无效的 UTF-8
    /// 序列替换成替换字符。
    ///
    /// 更多细节请看 [`from_utf8_lossy`]。
    ///
    /// [`from_utf8_lossy`]: String::from_utf8_lossy
    ///
    /// 注意：这个函数不保证会重新利用原来的 `Vec`
    /// 分配到的那块内存。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// // some bytes, in a vector
    /// let sparkle_heart = vec![240, 159, 146, 150];
    ///
    /// let sparkle_heart = String::from_utf8_lossy_owned(sparkle_heart);
    ///
    /// assert_eq!(String::from("💖"), sparkle_heart);
    /// ```
    ///
    /// 不正确的字节：
    ///
    /// ```
    /// // some invalid bytes
    /// let input: Vec<u8> = b"Hello \xF0\x90\x80World".into();
    /// let output = String::from_utf8_lossy_owned(input);
    ///
    /// assert_eq!(String::from("Hello �World"), output);
    /// ```
    #[must_use]
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "string_from_utf8_lossy_owned", since = "1.99.0")]
    pub fn from_utf8_lossy_owned(v: Vec<u8>) -> String {
        if let Cow::Owned(string) = String::from_utf8_lossy(&v) {
            string
        } else {
            // SAFETY: `String::from_utf8_lossy`'s contract ensures that if
            // it returns a `Cow::Borrowed`, it is a valid UTF-8 string.
            // Otherwise, it returns a new allocation of an owned `String`, with
            // replacement characters for invalid sequences, which is returned
            // above.
            unsafe { String::from_utf8_unchecked(v) }
        }
    }

    /// 把一个用本机字节序（这台机器保存多字节数据时用的排列顺序）的 UTF-16 编码的向量 `v` 解码成 `String`，
    /// 如果 `v` 里含有任何无效数据，就返回 [`Err`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // 𝄞music
    /// let v = &[0xD834, 0xDD1E, 0x006d, 0x0075,
    ///           0x0073, 0x0069, 0x0063];
    /// assert_eq!(String::from("𝄞music"),
    ///            String::from_utf16(v).unwrap());
    ///
    /// // 𝄞mu<invalid>ic
    /// let v = &[0xD834, 0xDD1E, 0x006d, 0x0075,
    ///           0xD800, 0x0069, 0x0063];
    /// assert!(String::from_utf16(v).is_err());
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn from_utf16(v: &[u16]) -> Result<String, FromUtf16Error> {
        Self::from_utf16_units(v.iter().cloned(), v.len())
    }

    /// 把一个装着 UTF-16 码元（UTF-16 里每个 16 位的编码单位）的迭代器解码成 `String`，
    /// 遇到第一个落单的代理项（UTF-16 中要成对出现才有效的特殊码元）时返回 [`Err`]。`capacity` 应当是
    /// 码元的个数，它用来预先分配输出缓冲区。
    // This isn't done via `collect::<Result<_, _>>()` for performance reasons.
    // The iterator's `size_hint` counts characters, but the String capacity is
    // measured in bytes, so it would allocate fewer bytes than needed, causing
    // it to need to reallocate.
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    fn from_utf16_units(
        units: impl Iterator<Item = u16>,
        capacity: usize,
    ) -> Result<String, FromUtf16Error> {
        let mut ret = String::with_capacity(capacity);
        for c in char::decode_utf16(units) {
            let Ok(c) = c else {
                return Err(FromUtf16Error { kind: FromUtf16ErrorKind::LoneSurrogate });
            };
            ret.push(c);
        }
        Ok(ret)
    }

    /// 把一个用本机字节序的 UTF-16 编码的切片 `v` 解码成 `String`，
    /// 并把无效数据替换成[替换字符（`U+FFFD`）][U+FFFD]。
    ///
    /// 与返回 [`Cow<'a, str>`] 的 [`from_utf8_lossy`] 不同，
    /// `from_utf16_lossy` 返回的是一个 `String`，因为 UTF-16 到 UTF-8 的
    /// 转换需要分配内存。
    ///
    /// [`from_utf8_lossy`]: String::from_utf8_lossy
    /// [`Cow<'a, str>`]: crate::borrow::Cow "borrow::Cow"
    /// [U+FFFD]: char::REPLACEMENT_CHARACTER
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // 𝄞mus<invalid>ic<invalid>
    /// let v = &[0xD834, 0xDD1E, 0x006d, 0x0075,
    ///           0x0073, 0xDD1E, 0x0069, 0x0063,
    ///           0xD834];
    ///
    /// assert_eq!(String::from("𝄞mus\u{FFFD}ic\u{FFFD}"),
    ///            String::from_utf16_lossy(v));
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[must_use]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn from_utf16_lossy(v: &[u16]) -> String {
        Self::from_utf16_lossy_units(v.iter().copied(), v.len())
    }

    /// 把一个由 UTF-16 码元组成的迭代器解码成 `String`，并把
    /// 无效数据替换成替换字符 `U+FFFD`。
    /// `capacity` 应当是码元的个数，它用来
    /// 预先分配输出缓冲区。
    // This isn't done via `collect::<String>()` for performance reasons.
    // The iterator's `size_hint` counts characters, but the String capacity is
    // measured in bytes, so it would allocate fewer bytes than needed, causing
    // it to need to reallocate.
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    fn from_utf16_lossy_units(units: impl Iterator<Item = u16>, capacity: usize) -> String {
        let mut ret = String::with_capacity(capacity);
        for c in char::decode_utf16(units) {
            ret.push(c.unwrap_or(char::REPLACEMENT_CHARACTER));
        }
        ret
    }

    /// 把一个用 UTF-16LE（小端序的 UTF-16：低位的字节排在前面）编码的向量 `v` 解码成 `String`，
    /// 如果 `v` 里含有任何无效数据，就返回 [`Err`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// // 𝄞music
    /// let v = &[0x34, 0xD8, 0x1E, 0xDD, 0x6d, 0x00, 0x75, 0x00,
    ///           0x73, 0x00, 0x69, 0x00, 0x63, 0x00];
    /// assert_eq!(String::from("𝄞music"),
    ///            String::from_utf16le(v).unwrap());
    ///
    /// // 𝄞mu<invalid>ic
    /// let v = &[0x34, 0xD8, 0x1E, 0xDD, 0x6d, 0x00, 0x75, 0x00,
    ///           0x00, 0xD8, 0x69, 0x00, 0x63, 0x00];
    /// assert!(String::from_utf16le(v).is_err());
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "str_from_utf16_endian", since = "1.98.0")]
    pub fn from_utf16le(v: &[u8]) -> Result<String, FromUtf16Error> {
        let (chunks, []) = v.as_chunks::<2>() else {
            return Err(FromUtf16Error { kind: FromUtf16ErrorKind::OddBytes });
        };
        // SAFETY: The aligned part of `v` can be transmuted into a valid u16 slice.
        match (cfg!(target_endian = "little"), unsafe { v.align_to::<u16>() }) {
            (true, ([], v, [])) => Self::from_utf16(v),
            _ => {
                Self::from_utf16_units(chunks.iter().copied().map(u16::from_le_bytes), chunks.len())
            }
        }
    }

    /// 把一个用 UTF-16LE 编码的切片 `v` 解码成 `String`，并把
    /// 无效数据替换成[替换字符（`U+FFFD`）][U+FFFD]。
    ///
    /// 与返回 [`Cow<'a, str>`] 的 [`from_utf8_lossy`] 不同，
    /// `from_utf16le_lossy` 返回的是一个 `String`，因为 UTF-16 到 UTF-8 的
    /// 转换需要分配内存。
    ///
    /// [`from_utf8_lossy`]: String::from_utf8_lossy
    /// [`Cow<'a, str>`]: crate::borrow::Cow "borrow::Cow"
    /// [U+FFFD]: char::REPLACEMENT_CHARACTER
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// // 𝄞mus<invalid>ic<invalid>
    /// let v = &[0x34, 0xD8, 0x1E, 0xDD, 0x6d, 0x00, 0x75, 0x00,
    ///           0x73, 0x00, 0x1E, 0xDD, 0x69, 0x00, 0x63, 0x00,
    ///           0x34, 0xD8];
    ///
    /// assert_eq!(String::from("𝄞mus\u{FFFD}ic\u{FFFD}"),
    ///            String::from_utf16le_lossy(v));
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "str_from_utf16_endian", since = "1.98.0")]
    pub fn from_utf16le_lossy(v: &[u8]) -> String {
        // SAFETY: The aligned part of `v` can be transmuted into a valid u16 slice.
        match (cfg!(target_endian = "little"), unsafe { v.align_to::<u16>() }) {
            (true, ([], v, [])) => Self::from_utf16_lossy(v),
            (true, ([], v, [_remainder])) => Self::from_utf16_lossy(v) + "\u{FFFD}",
            _ => {
                let (chunks, remainder) = v.as_chunks::<2>();
                let string = Self::from_utf16_lossy_units(
                    chunks.iter().copied().map(u16::from_le_bytes),
                    chunks.len(),
                );
                if remainder.is_empty() { string } else { string + "\u{FFFD}" }
            }
        }
    }

    /// 把一个用 UTF-16BE（大端序的 UTF-16：高位的字节排在前面）编码的向量 `v` 解码成 `String`，
    /// 如果 `v` 里含有任何无效数据，就返回 [`Err`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// // 𝄞music
    /// let v = &[0xD8, 0x34, 0xDD, 0x1E, 0x00, 0x6d, 0x00, 0x75,
    ///           0x00, 0x73, 0x00, 0x69, 0x00, 0x63];
    /// assert_eq!(String::from("𝄞music"),
    ///            String::from_utf16be(v).unwrap());
    ///
    /// // 𝄞mu<invalid>ic
    /// let v = &[0xD8, 0x34, 0xDD, 0x1E, 0x00, 0x6d, 0x00, 0x75,
    ///           0xD8, 0x00, 0x00, 0x69, 0x00, 0x63];
    /// assert!(String::from_utf16be(v).is_err());
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "str_from_utf16_endian", since = "1.98.0")]
    pub fn from_utf16be(v: &[u8]) -> Result<String, FromUtf16Error> {
        let (chunks, []) = v.as_chunks::<2>() else {
            return Err(FromUtf16Error { kind: FromUtf16ErrorKind::OddBytes });
        };
        // SAFETY: The aligned part of `v` can be transmuted into a valid u16 slice.
        match (cfg!(target_endian = "big"), unsafe { v.align_to::<u16>() }) {
            (true, ([], v, [])) => Self::from_utf16(v),
            _ => {
                Self::from_utf16_units(chunks.iter().copied().map(u16::from_be_bytes), chunks.len())
            }
        }
    }

    /// 把一个用 UTF-16BE 编码的切片 `v` 解码成 `String`，并把
    /// 无效数据替换成[替换字符（`U+FFFD`）][U+FFFD]。
    ///
    /// 与返回 [`Cow<'a, str>`] 的 [`from_utf8_lossy`] 不同，
    /// `from_utf16le_lossy` 返回的是一个 `String`，因为 UTF-16 到 UTF-8 的
    /// 转换需要分配内存。
    ///
    /// [`from_utf8_lossy`]: String::from_utf8_lossy
    /// [`Cow<'a, str>`]: crate::borrow::Cow "borrow::Cow"
    /// [U+FFFD]: char::REPLACEMENT_CHARACTER
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// // 𝄞mus<invalid>ic<invalid>
    /// let v = &[0xD8, 0x34, 0xDD, 0x1E, 0x00, 0x6d, 0x00, 0x75,
    ///           0x00, 0x73, 0xDD, 0x1E, 0x00, 0x69, 0x00, 0x63,
    ///           0xD8, 0x34];
    ///
    /// assert_eq!(String::from("𝄞mus\u{FFFD}ic\u{FFFD}"),
    ///            String::from_utf16be_lossy(v));
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "str_from_utf16_endian", since = "1.98.0")]
    pub fn from_utf16be_lossy(v: &[u8]) -> String {
        // SAFETY: The aligned part of `v` can be transmuted into a valid u16 slice.
        match (cfg!(target_endian = "big"), unsafe { v.align_to::<u16>() }) {
            (true, ([], v, [])) => Self::from_utf16_lossy(v),
            (true, ([], v, [_remainder])) => Self::from_utf16_lossy(v) + "\u{FFFD}",
            _ => {
                let (chunks, remainder) = v.as_chunks::<2>();
                let string = Self::from_utf16_lossy_units(
                    chunks.iter().copied().map(u16::from_be_bytes),
                    chunks.len(),
                );
                if remainder.is_empty() { string } else { string + "\u{FFFD}" }
            }
        }
    }

    /// 把一个 `String` 拆成它的原始组成部分：`(pointer, length, capacity)`。
    ///
    /// 返回指向底层数据的裸指针（raw pointer，一种不受 Rust 安全检查保护的指针）、字符串的
    /// 长度（以字节计），以及这份数据已分配的
    /// 容量（以字节计）。这些值和
    /// [`from_raw_parts`] 的参数相同，顺序也相同。
    ///
    /// 调用这个函数之后，调用者就要负责处理
    /// 先前由这个 `String` 管理的那块内存。要做到这一点的唯一办法是
    /// 把裸指针、长度和容量重新转换
    /// 回 `String`，用的是 [`from_raw_parts`] 函数，这样
    /// 析构函数（值被销毁时自动运行、负责收尾工作的函数）才能完成清理。
    ///
    /// 如果 `capacity == 0`，那么 `pointer` 可能是悬垂的（不指向任何有效的内存）。否则，
    /// 用它读写 `capacity` 个
    /// 字节的范围总是有效的，并且它指向字符串的起点。
    ///
    /// [`from_raw_parts`]: String::from_raw_parts
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = String::from("hello");
    ///
    /// let (ptr, len, cap) = s.into_raw_parts();
    ///
    /// let rebuilt = unsafe { String::from_raw_parts(ptr, len, cap) };
    /// assert_eq!(rebuilt, "hello");
    /// ```
    #[must_use = "losing the pointer will leak memory"]
    #[stable(feature = "vec_into_raw_parts", since = "1.93.0")]
    #[inline]
    pub fn into_raw_parts(self) -> (*mut u8, usize, usize) {
        self.vec.into_raw_parts()
    }

    /// 用一个指针、一个长度和一个容量创建一个新的 `String`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数非常不安全，因为有许多必须遵守的条件（不变量）并没有被
    /// 检查：
    ///
    /// * [`Vec::<u8>::from_raw_parts`] 的全部安全要求。
    /// * [`String::from_utf8_unchecked`] 的全部安全要求。
    ///
    /// 违反这些条件可能引发问题，比如破坏分配器
    /// 内部的数据结构。例如，下面这种做法通常**不**安全：用一个指针来构造
    /// `String`，这个指针指向一个存有 UTF-8 的 C 语言 `char` 数组，
    /// _除非_ 你能确定这个数组最初是由
    /// Rust 标准库的分配器分配的。
    ///
    /// `buf` 的所有权（负责管理并最终释放它的资格）实际上被转移给了这个
    /// `String`，之后它就可以随意释放内存、重新分配内存，或者修改
    /// 这个指针所指向的内存中的内容。
    /// 请确保在调用这个
    /// 函数之后，没有别的地方再使用这个指针。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// unsafe {
    ///     let s = String::from("hello");
    ///
    ///     // Deconstruct the String into parts.
    ///     let (ptr, len, capacity) = s.into_raw_parts();
    ///
    ///     let s = String::from_raw_parts(ptr, len, capacity);
    ///
    ///     assert_eq!(String::from("hello"), s);
    /// }
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub unsafe fn from_raw_parts(buf: *mut u8, length: usize, capacity: usize) -> String {
        // SAFETY: Upheld by caller.
        unsafe { String { vec: Vec::from_raw_parts(buf, length, capacity) } }
    }

    /// 把一个字节向量转换成 `String`，但不检查
    /// 这个字符串是否含有合法的 UTF-8。
    ///
    /// 更多细节请看安全版本 [`from_utf8`]。
    ///
    /// [`from_utf8`]: String::from_utf8
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数之所以不安全，是因为它不检查传给它的
    /// 字节是不是合法的 UTF-8。如果违反了这个限制，就可能造成
    /// 内存不安全的问题（程序可能访问到不该访问的内存），影响之后使用 `String` 的人，因为标准库的其余部分都假定
    /// `String` 是合法的 UTF-8。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // some bytes, in a vector
    /// let sparkle_heart = vec![240, 159, 146, 150];
    ///
    /// let sparkle_heart = unsafe {
    ///     String::from_utf8_unchecked(sparkle_heart)
    /// };
    ///
    /// assert_eq!("💖", sparkle_heart);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub unsafe fn from_utf8_unchecked(bytes: Vec<u8>) -> String {
        String { vec: bytes }
    }

    /// 把一个 `String` 转换成字节向量。
    ///
    /// 这会消耗掉这个 `String`（之后就不能再使用它了），所以我们不需要复制它的内容。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = String::from("hello");
    /// let bytes = s.into_bytes();
    ///
    /// assert_eq!(&[104, 101, 108, 108, 111][..], &bytes[..]);
    /// ```
    #[inline]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    pub const fn into_bytes(self) -> Vec<u8> {
        self.vec
    }

    /// 取出一个字符串切片，它包含整个 `String`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = String::from("foo");
    ///
    /// assert_eq!("foo", s.as_str());
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "string_as_str", since = "1.7.0")]
    #[rustc_diagnostic_item = "string_as_str"]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    pub const fn as_str(&self) -> &str {
        // SAFETY: String contents are stipulated to be valid UTF-8, invalid contents are an error
        // at construction.
        unsafe { str::from_utf8_unchecked(self.vec.as_slice()) }
    }

    /// 把一个 `String` 转换成可变的字符串切片。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("foobar");
    /// let s_mut_str = s.as_mut_str();
    ///
    /// s_mut_str.make_ascii_uppercase();
    ///
    /// assert_eq!("FOOBAR", s_mut_str);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "string_as_str", since = "1.7.0")]
    #[rustc_diagnostic_item = "string_as_mut_str"]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    pub const fn as_mut_str(&mut self) -> &mut str {
        // SAFETY: String contents are stipulated to be valid UTF-8, invalid contents are an error
        // at construction.
        unsafe { str::from_utf8_unchecked_mut(self.vec.as_mut_slice()) }
    }

    /// 把给定的字符串切片追加到这个 `String` 的末尾。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新容量超过 `isize::MAX` _字节_，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("foo");
    ///
    /// s.push_str("bar");
    ///
    /// assert_eq!("foobar", s);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_confusables("append", "push")]
    #[rustc_diagnostic_item = "string_push_str"]
    pub fn push_str(&mut self, string: &str) {
        self.vec.extend_from_slice(string.as_bytes())
    }

    /// 把给定的字符串切片（指向一段字符串文本的引用）追加到这个 `String` 的末尾，做不到时
    /// 返回 [`TryReserveError`]。
    #[cfg_attr(
        not(no_global_oom_handling),
        expect(
            dead_code,
            reason = "currently only used in IO module when global OOM handling is disabled"
        )
    )]
    pub(crate) fn try_push_str(&mut self, string: &str) -> Result<(), TryReserveError> {
        self.vec.try_extend_from_slice_of_bytes(string.as_bytes())
    }

    #[cfg(not(no_global_oom_handling))]
    #[inline]
    fn push_str_slice(&mut self, slice: &[&str]) {
        // use saturating arithmetic to ensure that in the case of an overflow, reserve() throws OOM
        let additional: Saturating<usize> = slice.iter().map(|x| Saturating(x.len())).sum();
        self.reserve(additional.0);
        let (ptr, len, cap) = core::mem::take(self).into_raw_parts();
        // SAFETY: `self` have reserved enough space for strs in `slice`, and we are copying from valid UTF-8 slices.
        // Therefore all unsafe operations are safe.
        unsafe {
            let mut dst = ptr.add(len);
            for new in slice {
                core::ptr::copy_nonoverlapping(new.as_ptr(), dst, new.len());
                dst = dst.add(new.len());
            }
            *self = String::from_raw_parts(ptr, len + additional.0, cap);
        }
    }

    /// 把 `src` 范围内的元素复制到字符串的末尾。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 在下面的情况下会 panic（程序报错并中止）：范围的 `start_bound > end_bound`；
    /// 范围的某一端有边界，却没有落在 [`char`]（Rust 的字符类型）的边界上；
    /// 或者新容量超过了 `isize::MAX` 字节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut string = String::from("abcde");
    ///
    /// string.extend_from_within(2..);
    /// assert_eq!(string, "abcdecde");
    ///
    /// string.extend_from_within(..2);
    /// assert_eq!(string, "abcdecdeab");
    ///
    /// string.extend_from_within(4..8);
    /// assert_eq!(string, "abcdecdeabecde");
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "string_extend_from_within", since = "1.87.0")]
    #[track_caller]
    pub fn extend_from_within<R>(&mut self, src: R)
    where
        R: RangeBounds<usize>,
    {
        let src @ Range { start, end } = slice::range(src, ..self.len());

        assert!(self.is_char_boundary(start));
        assert!(self.is_char_boundary(end));

        self.vec.extend_from_within(src);
    }

    /// 返回这个 `String` 的容量（已经申请好、可以用来放内容的空间大小），单位是字节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = String::with_capacity(10);
    ///
    /// assert!(s.capacity() >= 10);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    pub const fn capacity(&self) -> usize {
        self.vec.capacity()
    }

    /// 预留容量，让它至少能比当前长度再多放 `additional` 个字节。
    /// 分配器（负责申请和释放内存的部分）可能会多预留一些空间，
    /// 提前避免以后频繁分配内存。调用 `reserve` 之后，
    /// 容量会大于或等于 `self.len() + additional`。
    /// 如果容量已经足够，就什么也不做。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新容量超过 `isize::MAX` _字节_，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let mut s = String::new();
    ///
    /// s.reserve(10);
    ///
    /// assert!(s.capacity() >= 10);
    /// ```
    ///
    /// 这个方法不一定真的会增加容量：
    ///
    /// ```
    /// let mut s = String::with_capacity(10);
    /// s.push('a');
    /// s.push('b');
    ///
    /// // s now has a length of 2 and a capacity of at least 10
    /// let capacity = s.capacity();
    /// assert_eq!(2, s.len());
    /// assert!(capacity >= 10);
    ///
    /// // Since we already have at least an extra 8 capacity, calling this...
    /// s.reserve(8);
    ///
    /// // ... doesn't actually increase.
    /// assert_eq!(capacity, s.capacity());
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn reserve(&mut self, additional: usize) {
        self.vec.reserve(additional)
    }

    /// 只预留最少的容量，让它至少能比当前长度再多放 `additional` 个字节。
    /// 和 [`reserve`] 不同，这个方法不会
    /// 为了提前避免频繁分配内存而特意多分配一些空间。
    /// 调用 `reserve_exact` 之后，容量会大于或等于
    /// `self.len() + additional`。如果容量已经足够，
    /// 就什么也不做。
    ///
    /// [`reserve`]: String::reserve
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新容量超过 `isize::MAX` _字节_，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let mut s = String::new();
    ///
    /// s.reserve_exact(10);
    ///
    /// assert!(s.capacity() >= 10);
    /// ```
    ///
    /// 这个方法不一定真的会增加容量：
    ///
    /// ```
    /// let mut s = String::with_capacity(10);
    /// s.push('a');
    /// s.push('b');
    ///
    /// // s now has a length of 2 and a capacity of at least 10
    /// let capacity = s.capacity();
    /// assert_eq!(2, s.len());
    /// assert!(capacity >= 10);
    ///
    /// // Since we already have at least an extra 8 capacity, calling this...
    /// s.reserve_exact(8);
    ///
    /// // ... doesn't actually increase.
    /// assert_eq!(capacity, s.capacity());
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn reserve_exact(&mut self, additional: usize) {
        self.vec.reserve_exact(additional)
    }

    /// 尝试预留容量，让它至少能比当前长度再多放 `additional` 个字节，
    /// 分配器（负责申请和释放内存的部分）可能会多预留一些空间，
    /// 提前避免以后频繁分配内存。调用 `try_reserve` 后，
    /// 如果操作成功，容量就会大于或等于 `self.len() + additional`；
    /// 成功时它返回 `Ok(())`。如果容量已经足够，就什么也不做。即使出错，
    /// 这个方法也会保留原有的内容。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果容量溢出（超出了能表示的最大值），或者分配器报告失败，就会
    /// 返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::TryReserveError;
    ///
    /// fn process_data(data: &str) -> Result<String, TryReserveError> {
    ///     let mut output = String::new();
    ///
    ///     // Pre-reserve the memory, exiting if we can't
    ///     output.try_reserve(data.len())?;
    ///
    ///     // Now we know this can't OOM in the middle of our complex work
    ///     output.push_str(data);
    ///
    ///     Ok(output)
    /// }
    /// # process_data("rust").expect("reserving capacity for 12 bytes should never fail");
    /// ```
    #[stable(feature = "try_reserve", since = "1.57.0")]
    pub fn try_reserve(&mut self, additional: usize) -> Result<(), TryReserveError> {
        self.vec.try_reserve(additional)
    }

    /// 尝试只预留最少的容量，让它至少能比当前长度多放 `additional` 个字节。
    /// 和 [`try_reserve`] 不同，这个方法不会
    /// 为了提前避免频繁分配内存而特意多分配一些空间。
    /// 调用 `try_reserve_exact` 后，
    /// 如果返回 `Ok(())`（表示成功），容量就会大于或等于 `self.len() + additional`。
    /// 如果容量已经足够，就什么也不做。
    ///
    /// 注意，分配器给这个集合的空间可能比它申请的更多。
    /// 因此，不能指望容量正好等于最低需要的大小。
    /// 如果以后还要插入内容，建议用 [`try_reserve`]。
    ///
    /// [`try_reserve`]: String::try_reserve
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果容量溢出（超出了能表示的最大值），或者分配器报告失败，就会
    /// 返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::TryReserveError;
    ///
    /// fn process_data(data: &str) -> Result<String, TryReserveError> {
    ///     let mut output = String::new();
    ///
    ///     // Pre-reserve the memory, exiting if we can't
    ///     output.try_reserve_exact(data.len())?;
    ///
    ///     // Now we know this can't OOM in the middle of our complex work
    ///     output.push_str(data);
    ///
    ///     Ok(output)
    /// }
    /// # process_data("rust").expect("reserving capacity for 12 bytes should never fail");
    /// ```
    #[stable(feature = "try_reserve", since = "1.57.0")]
    pub fn try_reserve_exact(&mut self, additional: usize) -> Result<(), TryReserveError> {
        self.vec.try_reserve_exact(additional)
    }

    /// 缩小这个 `String` 的容量，让它和长度相等。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("foo");
    ///
    /// s.reserve(100);
    /// assert!(s.capacity() >= 100);
    ///
    /// s.shrink_to_fit();
    /// assert_eq!(3, s.capacity());
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn shrink_to_fit(&mut self) {
        self.vec.shrink_to_fit()
    }

    /// 缩小这个 `String` 的容量，但有一个下限。
    ///
    /// 缩小后的容量至少和字符串的长度、
    /// 以及你给出的值一样大。
    ///
    /// 如果当前容量已经小于这个下限，就什么也不做。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("foo");
    ///
    /// s.reserve(100);
    /// assert!(s.capacity() >= 100);
    ///
    /// s.shrink_to(10);
    /// assert!(s.capacity() >= 10);
    /// s.shrink_to(0);
    /// assert!(s.capacity() >= 3);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "shrink_to", since = "1.56.0")]
    pub fn shrink_to(&mut self, min_capacity: usize) {
        self.vec.shrink_to(min_capacity)
    }

    /// 把给定的 [`char`]（Rust 的字符类型）追加到这个 `String` 的末尾。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果新容量超过 `isize::MAX` _字节_，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("abc");
    ///
    /// s.push('1');
    /// s.push('2');
    /// s.push('3');
    ///
    /// assert_eq!("abc123", s);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn push(&mut self, ch: char) {
        let len = self.len();
        let ch_len = ch.len_utf8();
        self.reserve(ch_len);

        // SAFETY: Just reserved capacity for at least the length needed to encode `ch`.
        unsafe {
            core::char::encode_utf8_raw_unchecked(ch as u32, self.vec.as_mut_ptr().add(len));
            self.vec.set_len(len + ch_len);
        }
    }

    /// 返回一个字节切片（按字节看的一段数据），里面是这个 `String` 的内容。
    ///
    /// 和这个方法相反的操作是 [`from_utf8`]。
    ///
    /// [`from_utf8`]: String::from_utf8
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = String::from("hello");
    ///
    /// assert_eq!(&[104, 101, 108, 108, 111], s.as_bytes());
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    pub const fn as_bytes(&self) -> &[u8] {
        self.vec.as_slice()
    }

    /// 把这个 `String` 截短到指定的长度。
    ///
    /// 如果 `new_len` 大于或等于字符串当前的长度，
    /// 这个方法就什么也不做。
    ///
    /// 注意，这个方法对字符串已分配的容量
    /// 没有任何影响
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `new_len` 没有落在 [`char`]（Rust 的字符类型）的边界上，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("hello");
    ///
    /// s.truncate(2);
    ///
    /// assert_eq!("he", s);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[track_caller]
    pub fn truncate(&mut self, new_len: usize) {
        if new_len >= self.len() {
            return;
        }
        assert!(self.is_char_boundary(new_len));
        self.vec.truncate(new_len)
    }

    /// 移除字符串缓冲区（存放字符串内容的那块内存）里的最后一个字符，并把它返回。
    ///
    /// 如果这个 `String` 是空的，就返回 [`None`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("abč");
    ///
    /// assert_eq!(s.pop(), Some('č'));
    /// assert_eq!(s.pop(), Some('b'));
    /// assert_eq!(s.pop(), Some('a'));
    ///
    /// assert_eq!(s.pop(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn pop(&mut self) -> Option<char> {
        let ch = self.chars().rev().next()?;
        let newlen = self.len() - ch.len_utf8();
        // SAFETY: `newlen` is less than old length.
        unsafe {
            self.vec.set_len(newlen);
        }
        Some(ch)
    }

    /// 移除这个 `String` 中位于字节位置 `idx` 处的一个 [`char`]（Rust 的字符类型），并把它返回。
    ///
    /// 被移除的字符后面的所有字节都会被复制到新的位置。
    ///
    /// 注意，在循环里调用它可能导致平方级的行为（循环次数翻倍时，总耗时大约变成四倍）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `idx` 大于或等于 `String` 的长度，
    /// 或者它没有落在 [`char`]（Rust 的字符类型）的边界上，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("abç");
    ///
    /// assert_eq!(s.remove(0), 'a');
    /// assert_eq!(s.remove(1), 'ç');
    /// assert_eq!(s.remove(0), 'b');
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[track_caller]
    #[rustc_confusables("delete", "take")]
    pub fn remove(&mut self, idx: usize) -> char {
        let ch = match self[idx..].chars().next() {
            Some(ch) => ch,
            None => panic!("cannot remove a char from the end of a string"),
        };

        let next = idx + ch.len_utf8();
        let len = self.len();
        // SAFETY:
        // * Since `next` is not bigger than `len`, `self.vec.as_ptr().add(next)`
        //   is valid for reads and `self.vec.as_mut_ptr().add(idx)` is valid for writes.
        //   Both pointers are valid for `len - next` bytes.
        // * new length is less than old length.
        unsafe {
            ptr::copy(self.vec.as_ptr().add(next), self.vec.as_mut_ptr().add(idx), len - next);
            self.vec.set_len(len - (next - idx));
        }
        ch
    }

    /// 删除这个 `String` 中所有匹配模式 `pat` 的内容。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(string_remove_matches)]
    /// let mut s = String::from("Trees are not green, the sky is not blue.");
    /// s.remove_matches("not ");
    /// assert_eq!("Trees are green, the sky is blue.", s);
    /// ```
    ///
    /// 匹配的内容会被一个接一个地找出来并删除，所以当
    /// 模式之间有重叠时，只有第一个会被删除：
    ///
    /// ```
    /// #![feature(string_remove_matches)]
    /// let mut s = String::from("banana");
    /// s.remove_matches("ana");
    /// assert_eq!("bna", s);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "string_remove_matches", issue = "72826")]
    pub fn remove_matches<P: Pattern>(&mut self, pat: P) {
        use core::str::pattern::Searcher;

        let rejections = {
            let mut searcher = pat.into_searcher(self);
            // Per Searcher::next:
            //
            // A Match result needs to contain the whole matched pattern,
            // however Reject results may be split up into arbitrary many
            // adjacent fragments. Both ranges may have zero length.
            //
            // In practice the implementation of Searcher::next_match tends to
            // be more efficient, so we use it here and do some work to invert
            // matches into rejections since that's what we want to copy below.
            let mut front = 0;
            let rejections: Vec<_> = from_fn(|| {
                let (start, end) = searcher.next_match()?;
                let prev_front = front;
                front = end;
                Some((prev_front, start))
            })
            .collect();
            rejections.into_iter().chain(core::iter::once((front, self.len())))
        };

        let mut len = 0;
        let ptr = self.vec.as_mut_ptr();

        for (start, end) in rejections {
            let count = end - start;
            if start != len {
                // SAFETY: per Searcher::next:
                //
                // The stream of Match and Reject values up to a Done will
                // contain index ranges that are adjacent, non-overlapping,
                // covering the whole haystack, and laying on utf8
                // boundaries.
                unsafe {
                    ptr::copy(ptr.add(start), ptr.add(len), count);
                }
            }
            len += count;
        }

        // SAFETY: `len` is less than or equal to the original length of the string.
        unsafe {
            self.vec.set_len(len);
        }
    }

    /// 只保留判断函数（对每个字符回答真或假的函数）所指定的字符。
    ///
    /// 换句话说，删除所有让 `f(c)` 返回 `false` 的字符 `c`。
    /// 这个方法直接在原来的字符串上修改，按原来的顺序把每个字符恰好访问一次，
    /// 并保持被保留字符的先后顺序。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("f_o_ob_ar");
    ///
    /// s.retain(|c| c != '_');
    ///
    /// assert_eq!(s, "foobar");
    /// ```
    ///
    /// 因为元素是按原来的顺序、每个恰好访问一次的，
    /// 所以可以借助外部状态（这个方法之外的数据，比如外面的变量）来决定保留哪些元素。
    ///
    /// ```
    /// let mut s = String::from("abcde");
    /// let keep = [false, true, true, false, true];
    /// let mut iter = keep.iter();
    /// s.retain(|_| *iter.next().unwrap());
    /// assert_eq!(s, "bce");
    /// ```
    #[inline]
    #[stable(feature = "string_retain", since = "1.26.0")]
    pub fn retain<F>(&mut self, mut f: F)
    where
        F: FnMut(char) -> bool,
    {
        struct SetLenOnDrop<'a> {
            s: &'a mut String,
            idx: usize,
            del_bytes: usize,
        }

        impl<'a> Drop for SetLenOnDrop<'a> {
            fn drop(&mut self) {
                let new_len = self.idx - self.del_bytes;
                debug_assert!(new_len <= self.s.len());
                // SAFETY: Restore the string length to the number of bytes written so far.
                unsafe { self.s.vec.set_len(new_len) };
            }
        }

        let len = self.len();
        let mut guard = SetLenOnDrop { s: self, idx: 0, del_bytes: 0 };

        while guard.idx < len {
            let ch =
                // SAFETY: `guard.idx` is positive-or-zero and less that len so the `get_unchecked`
                // is in bound. `self` is valid UTF-8 like string and the returned slice starts at
                // a unicode code point so the `Chars` always return one character.
                unsafe { guard.s.get_unchecked(guard.idx..len).chars().next().unwrap_unchecked() };
            let ch_len = ch.len_utf8();

            if !f(ch) {
                guard.del_bytes += ch_len;
            } else if guard.del_bytes > 0 {
                // SAFETY: `guard.idx` is in bound and `guard.del_bytes` represent the number of
                // bytes that are erased from the string so the resulting `guard.idx -
                // guard.del_bytes` always represent a valid unicode code point.
                //
                // `guard.del_bytes` >= `ch.len_utf8()`, so taking a slice with `ch.len_utf8()` len
                // is safe.
                ch.encode_utf8(unsafe {
                    crate::slice::from_raw_parts_mut(
                        guard.s.as_mut_ptr().add(guard.idx - guard.del_bytes),
                        ch.len_utf8(),
                    )
                });
            }

            // Point idx to the next char
            guard.idx += ch_len;
        }

        drop(guard);
    }

    /// 在这个 `String` 的字节位置 `idx` 处插入一个字符。
    ///
    /// 如果 `self.capacity()` 不够用，就会重新分配内存（申请新的内存，再把数据搬过去），这可能需要复制全部
    /// `self.capacity()` 个字节。为了给插入的内容腾出位置，还会把
    /// `&self[idx..]` 的所有字节都复制到新的位置。
    ///
    /// 注意，在循环里调用它可能导致平方级的行为（循环次数翻倍时，总耗时大约变成四倍）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `idx` 大于 `String` 的长度，或者它没有
    /// 落在 [`char`]（Rust 的字符类型）的边界上，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::with_capacity(3);
    ///
    /// s.insert(0, 'f');
    /// s.insert(1, 'o');
    /// s.insert(2, 'o');
    ///
    /// assert_eq!("foo", s);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[track_caller]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_confusables("set")]
    pub fn insert(&mut self, idx: usize, ch: char) {
        assert!(self.is_char_boundary(idx));

        let len = self.len();
        let ch_len = ch.len_utf8();
        self.reserve(ch_len);

        // Move the bytes starting from `idx` to their new location `ch_len` bytes ahead.
        // SAFETY: Sufficient capacity was reserved, and `idx` is a char boundary.
        unsafe {
            ptr::copy(
                self.vec.as_ptr().add(idx),
                self.vec.as_mut_ptr().add(idx + ch_len),
                len - idx,
            );
        }

        // Encode the character into the vacated region if `idx != len`,
        // or into the uninitialized spare capacity otherwise.
        // SAFETY: `idx + ch_len` is in bounds in either case, and `idx` is a char boundary.
        unsafe {
            core::char::encode_utf8_raw_unchecked(ch as u32, self.vec.as_mut_ptr().add(idx));
        }

        // Update the length to include the newly added bytes.
        // SAFETY: We just wrote to all locations in the range `idx..len + ch_len`.
        unsafe {
            self.vec.set_len(len + ch_len);
        }
    }

    /// 在这个 `String` 的字节位置 `idx` 处插入一个字符串切片（指向一段字符串文本的引用）。
    ///
    /// 如果 `self.capacity()` 不够用，就会重新分配内存（申请新的内存，再把数据搬过去），这可能需要复制全部
    /// `self.capacity()` 个字节。为了给插入的内容腾出位置，还会把
    /// `&self[idx..]` 的所有字节都复制到新的位置。
    ///
    /// 注意，在循环里调用它可能导致平方级的行为（循环次数翻倍时，总耗时大约变成四倍）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `idx` 大于 `String` 的长度，或者它没有
    /// 落在 [`char`]（Rust 的字符类型）的边界上，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("bar");
    ///
    /// s.insert_str(0, "foo");
    ///
    /// assert_eq!("foobar", s);
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[track_caller]
    #[stable(feature = "insert_str", since = "1.16.0")]
    #[rustc_diagnostic_item = "string_insert_str"]
    pub fn insert_str(&mut self, idx: usize, string: &str) {
        assert!(self.is_char_boundary(idx));

        let len = self.len();
        let amt = string.len();
        self.reserve(amt);

        // Move the bytes starting from `idx` to their new location `amt` bytes ahead.
        // SAFETY: Sufficient capacity was just reserved, and `idx` is a char boundary.
        unsafe {
            ptr::copy(self.vec.as_ptr().add(idx), self.vec.as_mut_ptr().add(idx + amt), len - idx);
        }

        // Copy the new string slice into the vacated region if `idx != len`,
        // or into the uninitialized spare capacity otherwise.
        // SAFETY: The borrow checker ensures that the source and destination do not overlap.
        unsafe {
            ptr::copy_nonoverlapping(string.as_ptr(), self.vec.as_mut_ptr().add(idx), amt);
        }

        // Update the length to include the newly added bytes.
        // SAFETY: We just wrote to all locations in the range `idx..len + amt`.
        unsafe {
            self.vec.set_len(len + amt);
        }
    }

    /// 返回一个可变引用（允许通过它修改所指内容的引用），指向这个 `String` 的内容。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数是不安全的（unsafe），因为通过返回的 `&mut Vec` 可以写入
    /// 不是有效 UTF-8 的字节。如果违反了这个要求，
    /// 在丢弃 `&mut Vec` 之后再使用原来的 `String`，就可能破坏内存安全，
    /// 因为标准库的其余部分都假定 `String` 是
    /// 有效的 UTF-8。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("hello");
    ///
    /// unsafe {
    ///     let vec = s.as_mut_vec();
    ///     assert_eq!(&[104, 101, 108, 108, 111][..], &vec[..]);
    ///
    ///     vec.reverse();
    /// }
    /// assert_eq!(s, "olleh");
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    pub const unsafe fn as_mut_vec(&mut self) -> &mut Vec<u8> {
        &mut self.vec
    }

    /// 返回这个 `String` 的长度，单位是字节，而不是 [`char`]（Rust 的字符类型）的个数，也不是
    /// 字素（人眼看到的一个“字”）的个数。换句话说，它可能不等于人认为的
    /// 字符串长度。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let a = String::from("foo");
    /// assert_eq!(a.len(), 3);
    ///
    /// let fancy_f = String::from("ƒoo");
    /// assert_eq!(fancy_f.len(), 4);
    /// assert_eq!(fancy_f.chars().count(), 3);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    #[rustc_confusables("length", "size")]
    #[lint::no_implicit_autorefs]
    pub const fn len(&self) -> usize {
        self.vec.len()
    }

    /// 如果这个 `String` 的长度为零，就返回 `true`，否则返回 `false`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut v = String::new();
    /// assert!(v.is_empty());
    ///
    /// v.push('a');
    /// assert!(!v.is_empty());
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_vec_string_slice", since = "1.87.0")]
    #[lint::no_implicit_autorefs]
    pub const fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 在给定的字节索引处把字符串分成两段。
    ///
    /// 它返回一个新分配的 `String`。`self` 保留字节 `[0, at)` 范围的内容，
    /// 返回的 `String` 则包含字节 `[at, len)` 范围的内容。`at` 必须落在
    /// 某个 UTF-8 码点（code point，一个字符的编码）的边界上。
    ///
    /// 注意，`self` 的容量不会改变。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `at` 不在 `UTF-8` 码点的边界上，或者它超出了字符串的最后一个
    /// 码点的位置，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # fn main() {
    /// let mut hello = String::from("Hello, World!");
    /// let world = hello.split_off(7);
    /// assert_eq!(hello, "Hello, ");
    /// assert_eq!(world, "World!");
    /// # }
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[inline]
    #[track_caller]
    #[stable(feature = "string_split_off", since = "1.16.0")]
    #[must_use = "use `.truncate()` if you don't need the other half"]
    pub fn split_off(&mut self, at: usize) -> String {
        assert!(self.is_char_boundary(at));
        let other = self.vec.split_off(at);
        // SAFETY: `other` contains only valid UTF-8 because `at` is on a `UTF-8` code point boundary.
        unsafe { String::from_utf8_unchecked(other) }
    }

    /// 截断这个 `String`，把它的内容全部移除。
    ///
    /// 虽然这意味着 `String` 的长度会变成零，但它的容量
    /// 并不会受到影响。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("foo");
    ///
    /// s.clear();
    ///
    /// assert!(s.is_empty());
    /// assert_eq!(0, s.len());
    /// assert_eq!(3, s.capacity());
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn clear(&mut self) {
        self.vec.clear()
    }

    /// 一次性从字符串中移除指定的范围，并把所有
    /// 被移除的字符作为一个迭代器（逐个取出元素的工具）返回。
    ///
    /// 返回的迭代器会一直持有这个字符串的可变借用（可以修改字符串的引用），以便
    /// 优化它自己的实现。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果范围的 `start_bound > end_bound`，或者范围在某一端有边界、
    /// 却没有落在 [`char`]（Rust 的字符类型）的边界上，就会 panic（程序报错并中止）。
    ///
    /// # <a id="leaking"></a>泄漏
    ///
    /// 如果返回的迭代器离开作用域时没有被丢弃（例如因为调用了
    /// [`core::mem::forget`]），字符串里可能还留着被移除字符的副本，也可能已经
    /// 任意丢失了一些字符，
    /// 包括范围之外的字符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("α is alpha, β is beta");
    /// let beta_offset = s.find('β').unwrap_or(s.len());
    ///
    /// // Remove the range up until the β from the string
    /// let t: String = s.drain(..beta_offset).collect();
    /// assert_eq!(t, "α is alpha, ");
    /// assert_eq!(s, "β is beta");
    ///
    /// // A full range clears the string, like `clear()` does
    /// s.drain(..);
    /// assert_eq!(s, "");
    /// ```
    #[stable(feature = "drain", since = "1.6.0")]
    #[track_caller]
    pub fn drain<R>(&mut self, range: R) -> Drain<'_>
    where
        R: RangeBounds<usize>,
    {
        // Memory safety
        //
        // The String version of Drain does not have the memory safety issues
        // of the vector version. The data is just plain bytes.
        // Because the range removal happens in Drop, if the Drain iterator is leaked,
        // the removal will not happen.
        let Range { start, end } = slice::range(range, ..self.len());
        assert!(self.is_char_boundary(start));
        assert!(self.is_char_boundary(end));

        // Take out two simultaneous borrows. The &mut String won't be accessed
        // until iteration is over, in Drop.
        let self_ptr = self as *mut _;
        // SAFETY: `slice::range` and `is_char_boundary` do the appropriate bounds checks.
        let chars_iter = unsafe { self.get_unchecked(start..end) }.chars();

        Drain { start, end, iter: chars_iter, string: self_ptr }
    }

    /// 把一个 `String` 转成迭代器（逐个取出元素的工具），用来逐个访问字符串中的 [`char`]（Rust 的字符类型）。
    ///
    /// 因为字符串由有效的 UTF-8 组成，所以我们可以
    /// 按 [`char`] 一个一个地遍历字符串。这个方法返回的就是这样的迭代器。
    ///
    /// 一定要记住，[`char`] 代表的是 Unicode 标量值（Unicode Scalar Value，可以粗略理解成 Unicode 给字符编的号），
    /// 它可能和你平时理解的“字符”不一样。你真正想要的可能是
    /// 按字素簇（grapheme cluster，人眼看到的一个字符）来遍历。这个功能
    /// Rust 标准库没有提供，请到 crates.io 上找。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// let word = String::from("goodbye");
    ///
    /// let mut chars = word.into_chars();
    ///
    /// assert_eq!(Some('g'), chars.next());
    /// assert_eq!(Some('o'), chars.next());
    /// assert_eq!(Some('o'), chars.next());
    /// assert_eq!(Some('d'), chars.next());
    /// assert_eq!(Some('b'), chars.next());
    /// assert_eq!(Some('y'), chars.next());
    /// assert_eq!(Some('e'), chars.next());
    ///
    /// assert_eq!(None, chars.next());
    /// ```
    ///
    /// 记住，[`char`] 可能和你直觉里的“字符”不一样：
    ///
    /// ```
    /// let y = String::from("y̆");
    ///
    /// let mut chars = y.into_chars();
    ///
    /// assert_eq!(Some('y'), chars.next()); // not 'y̆'
    /// assert_eq!(Some('\u{0306}'), chars.next());
    ///
    /// assert_eq!(None, chars.next());
    /// ```
    ///
    /// [`char`]: prim@char
    #[inline]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "string_into_chars", since = "1.101.0")]
    pub fn into_chars(self) -> IntoChars {
        IntoChars { bytes: self.into_bytes().into_iter() }
    }

    /// 移除字符串中指定的范围，
    /// 并用给定的字符串替换它。
    /// 给定的字符串不需要和这个范围一样长。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果范围的 `start_bound > end_bound`，或者范围在某一端有边界、
    /// 却没有落在 [`char`]（Rust 的字符类型）的边界上，就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("α is alpha, β is beta");
    /// let beta_offset = s.find('β').unwrap_or(s.len());
    ///
    /// // Replace the range up until the β from the string
    /// s.replace_range(..beta_offset, "Α is capital alpha; ");
    /// assert_eq!(s, "Α is capital alpha; β is beta");
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "splice", since = "1.27.0")]
    #[track_caller]
    pub fn replace_range<R>(&mut self, range: R, replace_with: &str)
    where
        R: RangeBounds<usize>,
    {
        // We avoid #81138 (nondeterministic RangeBounds impls) because we only use `range` once, here.
        let checked_range = slice::range(range, ..self.len());

        assert!(
            self.is_char_boundary(checked_range.start),
            "start of range should be a character boundary"
        );
        assert!(
            self.is_char_boundary(checked_range.end),
            "end of range should be a character boundary"
        );

        if replace_with.len() > checked_range.len() {
            self.reserve(replace_with.len() - checked_range.len());
        }
        // SAFETY: We ensure that we're not replacing across a char boundary and
        // that the new contents are valid UTF-8. The only potentially-unsound
        // unwind from `splice` that would leave the string in an invalid state
        // would be from an error growing the allocation, which we protect against
        // by reserving it preemptively.
        unsafe { self.as_mut_vec() }.splice(checked_range, replace_with.bytes());
    }

    /// 就地（直接修改这个字符串本身，不另建新的）把最左边那一处匹配模式的内容替换成另一个字符串。
    ///
    /// 比起 [`string = string.replacen(..., 1);`][replacen]，更推荐用这个方法，
    /// 因为只要 `String` 现有的容量够用，它就能利用这些容量，避免重新分配内存
    /// （申请一块新的内存，再把内容搬过去）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(string_replace_in_place)]
    ///
    /// let mut s = String::from("Test Results: ❌❌❌");
    ///
    /// // Replace the leftmost ❌ with a ✅
    /// s.replace_first('❌', "✅");
    /// assert_eq!(s, "Test Results: ✅❌❌");
    /// ```
    ///
    /// [replacen]: ../../std/primitive.str.html#method.replacen
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "string_replace_in_place", issue = "147949")]
    pub fn replace_first<P: Pattern>(&mut self, from: P, to: &str) {
        let range = match self.match_indices(from).next() {
            Some((start, match_str)) => start..start + match_str.len(),
            None => return,
        };

        self.replace_range(range, to);
    }

    /// 就地（直接修改这个字符串本身，不另建新的）把最右边那一处匹配模式的内容替换成另一个字符串。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// #![feature(string_replace_in_place)]
    ///
    /// let mut s = String::from("Test Results: ❌❌❌");
    ///
    /// // Replace the rightmost ❌ with a ✅
    /// s.replace_last('❌', "✅");
    /// assert_eq!(s, "Test Results: ❌❌✅");
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[unstable(feature = "string_replace_in_place", issue = "147949")]
    pub fn replace_last<P: Pattern>(&mut self, from: P, to: &str)
    where
        for<'a> P::Searcher<'a>: core::str::pattern::ReverseSearcher<'a>,
    {
        let range = match self.rmatch_indices(from).next() {
            Some((start, match_str)) => start..start + match_str.len(),
            None => return,
        };

        self.replace_range(range, to);
    }

    /// 把这个 `String` 转换成 <code>[Box]<[str]></code>。
    ///
    /// 转换之前，这个方法会像 [`shrink_to_fit`] 那样丢掉多余的容量。
    /// 注意，这个调用可能会重新分配内存，并复制字符串的字节。
    ///
    /// [`shrink_to_fit`]: String::shrink_to_fit
    /// [str]: prim@str "str"
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s = String::from("hello");
    ///
    /// let b = s.into_boxed_str();
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "box_str", since = "1.4.0")]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[inline]
    pub fn into_boxed_str(self) -> Box<str> {
        let slice = self.vec.into_boxed_slice();
        // SAFETY: `slice` contains only valid UTF-8 because `String` is guaranteed to be valid UTF-8.
        unsafe { from_boxed_utf8_unchecked(slice) }
    }

    /// 消耗掉（取得它的所有权）并泄漏这个 `String`，返回一个指向它内容的可变引用，
    /// 也就是 `&'a mut str`。
    ///
    /// 调用者可以随意选择返回值的生命周期（引用保持有效的时段），包括 `'static`（整个程序运行期间都有效）。
    /// 事实上，这个函数最适合用在要一直存活到程序结束的数据上，
    /// 因为丢弃返回的引用会造成内存泄漏（这块内存再也不会被释放，白白占着）。
    ///
    /// 它不会重新分配内存，也不会缩小这个 `String`，所以泄漏出去的那块已分配内存可能包含没用上的
    /// 容量，而这部分并不在返回的切片里。如果你想丢掉多余的容量，
    /// 可以改为调用 [`into_boxed_str`]，然后再调用 [`Box::leak`]。不过要记住，
    /// 修剪容量可能会导致一次重新分配内存和复制。
    ///
    /// [`into_boxed_str`]: Self::into_boxed_str
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let x = String::from("bucket");
    /// let static_ref: &'static mut str = x.leak();
    /// assert_eq!(static_ref, "bucket");
    /// # // FIXME(https://github.com/rust-lang/miri/issues/3670):
    /// # // use -Zmiri-disable-leak-check instead of unleaking in tests meant to leak.
    /// # drop(unsafe { Box::from_raw(static_ref) });
    /// ```
    #[stable(feature = "string_leak", since = "1.72.0")]
    #[inline]
    pub fn leak<'a>(self) -> &'a mut str {
        let slice = self.vec.leak();
        // SAFETY: `slice` contains only valid UTF-8 because `String` is guaranteed to be valid UTF-8.
        unsafe { from_utf8_unchecked_mut(slice) }
    }
}

impl FromUtf8Error {
    /// 返回一个由 [`u8`]（字节）组成的切片，里面是当初试图转换成 `String` 的那些字节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // some invalid bytes, in a vector
    /// let bytes = vec![0, 159];
    ///
    /// let value = String::from_utf8(bytes);
    ///
    /// assert_eq!(&[0, 159], value.unwrap_err().as_bytes());
    /// ```
    #[must_use]
    #[stable(feature = "from_utf8_error_as_bytes", since = "1.26.0")]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..]
    }

    /// 把这些字节有损转换（不保证保留全部原始内容）成 `String`，把无效的 UTF-8
    /// 序列替换成替换字符。
    ///
    /// 关于如何替换无效序列的更多细节，请看 [`String::from_utf8_lossy`]；
    /// 如果想知道和这个函数对应的那个函数，请看 [`String::from_utf8_lossy_owned`]，它会返回
    /// `String`。
    ///
    /// 这个方法和 [`String::from_utf8`] 搭配使用很有用：当你需要
    /// 根据字节是不是有效的 UTF-8 来走不同的分支，但又想在出错时
    /// 仍然拿到一个有损转换后的 `String`。如果你总是需要有损转换的结果，就用
    /// [`String::from_utf8_lossy_owned`]，它总会给出一个
    /// `String`。
    ///
    /// 由于原来的 [`String::from_utf8`] 错误已经记录了校验停在什么地方，
    /// 这个方法就不需要再检查一遍字节序列里前面那段已经有效的部分，
    /// 也就是那段前缀。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // some invalid bytes
    /// let input: Vec<u8> = b"Hello \xF0\x90\x80World".into();
    ///
    /// let (output, had_invalid_utf8) = match String::from_utf8(input) {
    ///     Ok(output) => (output, false),
    ///     Err(error) => {
    ///         // The bytes were not valid UTF-8, but we can still recover a string.
    ///         (error.into_utf8_lossy(), true)
    ///     }
    /// };
    ///
    /// assert_eq!(String::from("Hello �World"), output);
    /// assert!(had_invalid_utf8);
    /// ```
    #[must_use]
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "string_from_utf8_lossy_owned", since = "1.99.0")]
    pub fn into_utf8_lossy(self) -> String {
        const REPLACEMENT: &str = "\u{FFFD}";

        let mut res = {
            let mut v = Vec::with_capacity(self.bytes.len());

            // `Utf8Error::valid_up_to` returns the maximum index of validated
            // UTF-8 bytes. Copy the valid bytes into the output buffer.
            v.extend_from_slice(&self.bytes[..self.error.valid_up_to()]);

            // SAFETY: This is safe because the only bytes present in the buffer
            // were validated as UTF-8 by the call to `String::from_utf8` which
            // produced this `FromUtf8Error`.
            unsafe { String::from_utf8_unchecked(v) }
        };

        let iter = self.bytes[self.error.valid_up_to()..].utf8_chunks();

        for chunk in iter {
            res.push_str(chunk.valid());
            if !chunk.invalid().is_empty() {
                res.push_str(REPLACEMENT);
            }
        }

        res
    }

    /// 返回当初试图转换成 `String` 的那些字节。
    ///
    /// 这个方法经过精心设计，可以避免分配内存。它会
    /// 消耗掉这个错误值，把字节移动出来，这样就不必
    /// 再复制一份字节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // some invalid bytes, in a vector
    /// let bytes = vec![0, 159];
    ///
    /// let value = String::from_utf8(bytes);
    ///
    /// assert_eq!(vec![0, 159], value.unwrap_err().into_bytes());
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// 取出一个 `Utf8Error`，以了解这次转换失败的更多细节。
    ///
    /// [`Utf8Error`] 类型（由 [`std::str`] 提供）代表一种错误，它可能
    /// 出现在把 [`u8`] 切片转换成 [`&str`] 的时候。从这个意义上说，它
    /// 和 `FromUtf8Error` 是类似的。关于如何使用它，
    /// 更多细节请看它的文档。
    ///
    /// [`std::str`]: core::str "std::str"
    /// [`&str`]: prim@str "&str"
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// // some invalid bytes, in a vector
    /// let bytes = vec![0, 159];
    ///
    /// let error = String::from_utf8(bytes).unwrap_err().utf8_error();
    ///
    /// // the first byte is invalid here
    /// assert_eq!(1, error.valid_up_to());
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn utf8_error(&self) -> Utf8Error {
        self.error
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for FromUtf8Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.error, f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for FromUtf16Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.kind {
            FromUtf16ErrorKind::LoneSurrogate => "invalid utf-16: lone surrogate found",
            FromUtf16ErrorKind::OddBytes => "invalid utf-16: odd number of bytes",
        }
        .fmt(f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl Error for FromUtf8Error {}

#[stable(feature = "rust1", since = "1.0.0")]
impl Error for FromUtf16Error {}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl Clone for String {
    fn clone(&self) -> Self {
        String { vec: self.vec.clone() }
    }

    /// 把 `source` 的内容克隆（复制一份）到 `self` 中。
    ///
    /// 和直接把 `source.clone()` 赋值给 `self` 相比，更推荐用这个方法，
    /// 因为只要有可能，它就会避免重新分配内存。
    fn clone_from(&mut self, source: &Self) {
        self.vec.clone_from(&source.vec);
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl FromIterator<char> for String {
    fn from_iter<I: IntoIterator<Item = char>>(iter: I) -> String {
        FromCharIterSpec::to_string_spec(iter.into_iter())
    }
}

#[cfg(not(no_global_oom_handling))]
trait FromCharIterSpec: Iterator<Item = char> {
    fn to_string_spec(self) -> String;
}

#[cfg(not(no_global_oom_handling))]
impl<T> FromCharIterSpec for T
where
    T: Iterator<Item = char>,
{
    default fn to_string_spec(self) -> String {
        let mut buf = String::new();
        buf.extend(self);
        buf
    }
}

#[cfg(not(no_global_oom_handling))]
impl FromCharIterSpec for core::str::EscapeDefault<'_> {
    fn to_string_spec(self) -> String {
        // go through the ToString specialization
        self.to_string()
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "string_from_iter_by_ref", since = "1.17.0")]
impl<'a> FromIterator<&'a char> for String {
    fn from_iter<I: IntoIterator<Item = &'a char>>(iter: I) -> String {
        let mut buf = String::new();
        buf.extend(iter);
        buf
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> FromIterator<&'a str> for String {
    fn from_iter<I: IntoIterator<Item = &'a str>>(iter: I) -> String {
        let mut buf = String::new();
        buf.extend(iter);
        buf
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "extend_string", since = "1.4.0")]
impl FromIterator<String> for String {
    fn from_iter<I: IntoIterator<Item = String>>(iter: I) -> String {
        let mut iterator = iter.into_iter();

        // Because we're iterating over `String`s, we can avoid at least
        // one allocation by getting the first string from the iterator
        // and appending to it all the subsequent strings.
        match iterator.next() {
            None => String::new(),
            Some(mut buf) => {
                buf.extend(iterator);
                buf
            }
        }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "box_str2", since = "1.45.0")]
impl<A: Allocator> FromIterator<Box<str, A>> for String {
    fn from_iter<I: IntoIterator<Item = Box<str, A>>>(iter: I) -> String {
        let mut buf = String::new();
        buf.extend(iter);
        buf
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "herd_cows", since = "1.19.0")]
impl<'a> FromIterator<Cow<'a, str>> for String {
    fn from_iter<I: IntoIterator<Item = Cow<'a, str>>>(iter: I) -> String {
        let mut iterator = iter.into_iter();

        // Because we're iterating over CoWs, we can (potentially) avoid at least
        // one allocation by getting the first item and appending to it all the
        // subsequent items.
        match iterator.next() {
            None => String::new(),
            Some(cow) => {
                let mut buf = cow.into_owned();
                buf.extend(iterator);
                buf
            }
        }
    }
}

#[cfg(not(no_global_oom_handling))]
#[unstable(feature = "ascii_char", issue = "110998")]
impl FromIterator<core::ascii::Char> for String {
    fn from_iter<I: IntoIterator<Item = core::ascii::Char>>(iter: I) -> Self {
        let buf = iter.into_iter().map(core::ascii::Char::to_u8).collect();
        // SAFETY: `buf` is guaranteed to be valid UTF-8 because the `core::ascii::Char` type
        // only contains ASCII values (0x00-0x7F), which are valid UTF-8.
        unsafe { String::from_utf8_unchecked(buf) }
    }
}

#[cfg(not(no_global_oom_handling))]
#[unstable(feature = "ascii_char", issue = "110998")]
impl<'a> FromIterator<&'a core::ascii::Char> for String {
    fn from_iter<I: IntoIterator<Item = &'a core::ascii::Char>>(iter: I) -> Self {
        let buf = iter.into_iter().copied().map(core::ascii::Char::to_u8).collect();
        // SAFETY: `buf` is guaranteed to be valid UTF-8 because the `core::ascii::Char` type
        // only contains ASCII values (0x00-0x7F), which are valid UTF-8.
        unsafe { String::from_utf8_unchecked(buf) }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl Extend<char> for String {
    fn extend<I: IntoIterator<Item = char>>(&mut self, iter: I) {
        SpecExtendChars::spec_extend_into(iter, self);
    }

    #[inline]
    fn extend_one(&mut self, c: char) {
        self.push(c);
    }

    #[inline]
    fn extend_reserve(&mut self, additional: usize) {
        self.reserve(additional);
    }
}

#[cfg(not(no_global_oom_handling))]
trait SpecExtendChars {
    fn spec_extend_into(self, s: &mut String);
}

#[cfg(not(no_global_oom_handling))]
impl<T: IntoIterator<Item = char>> SpecExtendChars for T {
    default fn spec_extend_into(self, target: &mut String) {
        let iterator = self.into_iter();
        let (lower_bound, _) = iterator.size_hint();
        target.reserve(lower_bound);
        iterator.for_each(move |c| target.push(c));
    }
}

#[cfg(not(no_global_oom_handling))]
impl SpecExtendChars for core::str::EscapeDefault<'_> {
    fn spec_extend_into(self, target: &mut String) {
        target.extend_from_escape_default(self);
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "extend_ref", since = "1.2.0")]
impl<'a> Extend<&'a char> for String {
    fn extend<I: IntoIterator<Item = &'a char>>(&mut self, iter: I) {
        self.extend(iter.into_iter().cloned());
    }

    #[inline]
    fn extend_one(&mut self, &c: &'a char) {
        self.push(c);
    }

    #[inline]
    fn extend_reserve(&mut self, additional: usize) {
        self.reserve(additional);
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> Extend<&'a str> for String {
    fn extend<I: IntoIterator<Item = &'a str>>(&mut self, iter: I) {
        <I as SpecExtendStr>::spec_extend_into(iter, self)
    }

    #[inline]
    fn extend_one(&mut self, s: &'a str) {
        self.push_str(s);
    }
}

#[cfg(not(no_global_oom_handling))]
trait SpecExtendStr {
    fn spec_extend_into(self, s: &mut String);
}

#[cfg(not(no_global_oom_handling))]
impl<'a, T: IntoIterator<Item = &'a str>> SpecExtendStr for T {
    default fn spec_extend_into(self, target: &mut String) {
        self.into_iter().for_each(move |s| target.push_str(s));
    }
}

#[cfg(not(no_global_oom_handling))]
impl SpecExtendStr for [&str] {
    fn spec_extend_into(self, target: &mut String) {
        target.push_str_slice(&self);
    }
}

#[cfg(not(no_global_oom_handling))]
impl<const N: usize> SpecExtendStr for [&str; N] {
    fn spec_extend_into(self, target: &mut String) {
        target.push_str_slice(&self[..]);
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "box_str2", since = "1.45.0")]
impl<A: Allocator> Extend<Box<str, A>> for String {
    fn extend<I: IntoIterator<Item = Box<str, A>>>(&mut self, iter: I) {
        iter.into_iter().for_each(move |s| self.push_str(&s));
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "extend_string", since = "1.4.0")]
impl Extend<String> for String {
    fn extend<I: IntoIterator<Item = String>>(&mut self, iter: I) {
        iter.into_iter().for_each(move |s| self.push_str(&s));
    }

    #[inline]
    fn extend_one(&mut self, s: String) {
        self.push_str(&s);
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "herd_cows", since = "1.19.0")]
impl<'a> Extend<Cow<'a, str>> for String {
    fn extend<I: IntoIterator<Item = Cow<'a, str>>>(&mut self, iter: I) {
        iter.into_iter().for_each(move |s| self.push_str(&s));
    }

    #[inline]
    fn extend_one(&mut self, s: Cow<'a, str>) {
        self.push_str(&s);
    }
}

#[cfg(not(no_global_oom_handling))]
#[unstable(feature = "ascii_char", issue = "110998")]
impl Extend<core::ascii::Char> for String {
    #[inline]
    fn extend<I: IntoIterator<Item = core::ascii::Char>>(&mut self, iter: I) {
        self.vec.extend(iter.into_iter().map(|c| c.to_u8()));
    }

    #[inline]
    fn extend_one(&mut self, c: core::ascii::Char) {
        self.vec.push(c.to_u8());
    }
}

#[cfg(not(no_global_oom_handling))]
#[unstable(feature = "ascii_char", issue = "110998")]
impl<'a> Extend<&'a core::ascii::Char> for String {
    #[inline]
    fn extend<I: IntoIterator<Item = &'a core::ascii::Char>>(&mut self, iter: I) {
        self.extend(iter.into_iter().cloned());
    }

    #[inline]
    fn extend_one(&mut self, c: &'a core::ascii::Char) {
        self.vec.push(c.to_u8());
    }
}

/// 一个为了方便而提供的实现，它只是把工作交给针对 `&str` 的实现去做。
///
/// # <a id="examples"></a>示例
///
/// ```
/// assert_eq!(String::from("Hello world").find("world"), Some(6));
/// ```
#[unstable(
    feature = "pattern",
    reason = "API not fully fleshed out and ready to be stabilized",
    issue = "27721"
)]
unsafe impl<'b> Pattern for &'b String {
    type Searcher<'a> = <&'b str as Pattern>::Searcher<'a>;

    fn into_searcher(self, haystack: &str) -> <&'b str as Pattern>::Searcher<'_> {
        self[..].into_searcher(haystack)
    }

    #[inline]
    fn is_contained_in(self, haystack: &str) -> bool {
        self[..].is_contained_in(haystack)
    }

    #[inline]
    fn is_prefix_of(self, haystack: &str) -> bool {
        self[..].is_prefix_of(haystack)
    }

    #[inline]
    fn strip_prefix_of(self, haystack: &str) -> Option<&str> {
        self[..].strip_prefix_of(haystack)
    }

    #[inline]
    fn is_suffix_of<'a>(self, haystack: &'a str) -> bool
    where
        Self::Searcher<'a>: core::str::pattern::ReverseSearcher<'a>,
    {
        self[..].is_suffix_of(haystack)
    }

    #[inline]
    fn strip_suffix_of<'a>(self, haystack: &'a str) -> Option<&'a str>
    where
        Self::Searcher<'a>: core::str::pattern::ReverseSearcher<'a>,
    {
        self[..].strip_suffix_of(haystack)
    }

    #[inline]
    fn as_utf8_pattern(&self) -> Option<Utf8Pattern<'_>> {
        Some(Utf8Pattern::StringPattern(self.as_str()))
    }
}

macro_rules! impl_eq {
    ($lhs:ty, $rhs: ty) => {
        #[stable(feature = "rust1", since = "1.0.0")]
        impl PartialEq<$rhs> for $lhs {
            #[inline]
            fn eq(&self, other: &$rhs) -> bool {
                PartialEq::eq(&self[..], &other[..])
            }
            #[inline]
            fn ne(&self, other: &$rhs) -> bool {
                PartialEq::ne(&self[..], &other[..])
            }
        }

        #[stable(feature = "rust1", since = "1.0.0")]
        impl PartialEq<$lhs> for $rhs {
            #[inline]
            fn eq(&self, other: &$lhs) -> bool {
                PartialEq::eq(&self[..], &other[..])
            }
            #[inline]
            fn ne(&self, other: &$lhs) -> bool {
                PartialEq::ne(&self[..], &other[..])
            }
        }
    };
}

impl_eq! { String, str }
impl_eq! { String, &str }
#[cfg(not(no_global_oom_handling))]
impl_eq! { Cow<'_, str>, str }
#[cfg(not(no_global_oom_handling))]
impl_eq! { Cow<'_, str>, &'_ str }
#[cfg(not(no_global_oom_handling))]
impl_eq! { Cow<'_, str>, String }

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl Default for String {
    /// 创建一个空的 `String`。
    #[inline]
    fn default() -> String {
        String::new()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for String {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&**self, f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for String {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl hash::Hash for String {
    #[inline]
    fn hash<H: hash::Hasher>(&self, hasher: &mut H) {
        (**self).hash(hasher)
    }
}

/// 实现 `+` 运算符，用来把两个字符串拼接起来。
///
/// 它会取得左边 `String` 的所有权，并重复使用它的缓冲区（存放内容的那块内存；必要时会把这块内存扩大）。
/// 这样做是为了避免每次操作都分配一个新的 `String`，并把全部内容复制过去，
/// 因为那样的话，靠一次次反复拼接来构造一个 *n* 字节的字符串时，运行时间就会达到 *O*(*n*^2)，
/// 也就是平方级的时间。
///
/// 右边的字符串只是被借用（临时引用，不拿走所有权）；它的内容会被复制到返回的
/// `String` 里。
///
/// # <a id="examples"></a>示例
///
/// 拼接两个 `String` 时，第一个是按值取得（它的所有权被拿走）的，第二个只是被借用：
///
/// ```
/// let a = String::from("hello");
/// let b = String::from(" world");
/// let c = a + &b;
/// // `a` is moved and can no longer be used here.
/// ```
///
/// 如果你还想继续使用第一个 `String`，可以先克隆它，然后改为往克隆出来的那一个后面追加：
///
/// ```
/// let a = String::from("hello");
/// let b = String::from(" world");
/// let c = a.clone() + &b;
/// // `a` is still valid here.
/// ```
///
/// 要拼接 `&str` 切片，可以把第一个转换成 `String` 再拼接：
///
/// ```
/// let a = "hello";
/// let b = " world";
/// let c = a.to_string() + b;
/// ```
#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl Add<&str> for String {
    type Output = String;

    #[inline]
    fn add(mut self, other: &str) -> String {
        self.push_str(other);
        self
    }
}

/// 实现 `+=` 运算符，用来往一个 `String` 后面追加内容。
///
/// 它的行为和 [`push_str`][String::push_str] 方法相同。
#[cfg(not(no_global_oom_handling))]
#[stable(feature = "stringaddassign", since = "1.12.0")]
impl AddAssign<&str> for String {
    #[inline]
    fn add_assign(&mut self, other: &str) {
        self.push_str(other);
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<I> ops::Index<I> for String
where
    I: slice::SliceIndex<str>,
{
    type Output = I::Output;

    #[inline]
    fn index(&self, index: I) -> &I::Output {
        index.index(self.as_str())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<I> ops::IndexMut<I> for String
where
    I: slice::SliceIndex<str>,
{
    #[inline]
    fn index_mut(&mut self, index: I) -> &mut I::Output {
        index.index_mut(self.as_mut_str())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl ops::Deref for String {
    type Target = str;

    #[inline]
    fn deref(&self) -> &str {
        self.as_str()
    }
}

#[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl ops::DerefPure for String {}

#[stable(feature = "derefmut_for_string", since = "1.3.0")]
impl ops::DerefMut for String {
    #[inline]
    fn deref_mut(&mut self) -> &mut str {
        self.as_mut_str()
    }
}

/// [`!`] 的类型别名（给一个类型起的另一个名字）。
///
/// 保留这个别名是为了向后兼容（让旧代码继续可用），将来可能会被弃用（标记为不建议再用）。
#[stable(feature = "str_parse_error", since = "1.5.0")]
pub type ParseError = !;

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl FromStr for String {
    type Err = !;
    #[inline]
    fn from_str(s: &str) -> Result<String, !> {
        Ok(String::from(s))
    }
}

/// 一个 trait（特征，规定一类事情该怎么做），用来把值转换成 `String`。
///
/// 任何类型只要实现了
/// [`Display`] trait，系统就会自动为它实现这个 trait。因此，不应该直接实现 `ToString`：
/// 应该改为实现 [`Display`]，这样你就能免费得到 `ToString` 的
/// 实现。
///
/// [`Display`]: fmt::Display
#[rustc_diagnostic_item = "ToString"]
#[stable(feature = "rust1", since = "1.0.0")]
pub trait ToString {
    /// 把给定的值转换成 `String`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let i = 5;
    /// let five = String::from("5");
    ///
    /// assert_eq!(five, i.to_string());
    /// ```
    #[rustc_conversion_suggestion]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_diagnostic_item = "to_string_method"]
    fn to_string(&self) -> String;
}

/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 在这个实现中，`to_string` 方法会 panic（程序报错并中止），
/// 条件是 `Display` 的实现返回了错误。
/// 这说明 `Display` 的实现不正确，
/// 因为 `fmt::Write for String` 本身从不返回错误。
#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<T: fmt::Display + ?Sized> ToString for T {
    #[inline]
    fn to_string(&self) -> String {
        <Self as SpecToString>::spec_to_string(self)
    }
}

#[cfg(not(no_global_oom_handling))]
trait SpecToString {
    fn spec_to_string(&self) -> String;
}

#[cfg(not(no_global_oom_handling))]
impl<T: fmt::Display + ?Sized> SpecToString for T {
    // A common guideline is to not inline generic functions. However,
    // removing `#[inline]` from this method causes non-negligible regressions.
    // See <https://github.com/rust-lang/rust/pull/74852>, the last attempt
    // to try to remove it.
    #[inline]
    default fn spec_to_string(&self) -> String {
        let mut buf = String::new();
        let mut formatter =
            core::fmt::Formatter::new(&mut buf, core::fmt::FormattingOptions::new());
        // Bypass format_args!() to avoid write_str with zero-length strs
        fmt::Display::fmt(self, &mut formatter)
            .expect("a Display implementation returned an error unexpectedly");
        buf
    }
}

#[cfg(not(no_global_oom_handling))]
impl SpecToString for core::ascii::Char {
    #[inline]
    fn spec_to_string(&self) -> String {
        self.as_str().to_owned()
    }
}

#[cfg(not(no_global_oom_handling))]
impl SpecToString for char {
    #[inline]
    fn spec_to_string(&self) -> String {
        String::from(self.encode_utf8(&mut [0; char::MAX_LEN_UTF8]))
    }
}

#[cfg(not(no_global_oom_handling))]
impl SpecToString for bool {
    #[inline]
    fn spec_to_string(&self) -> String {
        String::from(if *self { "true" } else { "false" })
    }
}

macro_rules! impl_to_string {
    ($($signed:ident, $unsigned:ident,)*) => {
        $(
        #[cfg(not(no_global_oom_handling))]
        #[cfg(not(feature = "optimize_for_size"))]
        impl SpecToString for $signed {
            #[inline]
            fn spec_to_string(&self) -> String {
                const SIZE: usize = $signed::MAX.ilog10() as usize + 1;
                let mut buf = [core::mem::MaybeUninit::<u8>::uninit(); SIZE];
                // Only difference between signed and unsigned are these 8 lines.
                let mut out;
                if *self < 0 {
                    out = String::with_capacity(SIZE + 1);
                    out.push('-');
                } else {
                    out = String::with_capacity(SIZE);
                }

                // SAFETY: `buf` is always big enough to contain all the digits.
                unsafe { out.push_str(self.unsigned_abs()._fmt(&mut buf)); }
                out
            }
        }
        #[cfg(not(no_global_oom_handling))]
        #[cfg(not(feature = "optimize_for_size"))]
        impl SpecToString for $unsigned {
            #[inline]
            fn spec_to_string(&self) -> String {
                const SIZE: usize = $unsigned::MAX.ilog10() as usize + 1;
                let mut buf = [core::mem::MaybeUninit::<u8>::uninit(); SIZE];

                // SAFETY: `buf` is always big enough to contain all the digits.
                unsafe { self._fmt(&mut buf).to_string() }
            }
        }
        )*
    }
}

impl_to_string! {
    i8, u8,
    i16, u16,
    i32, u32,
    i64, u64,
    isize, usize,
    i128, u128,
}

#[cfg(not(no_global_oom_handling))]
#[cfg(feature = "optimize_for_size")]
impl SpecToString for u8 {
    #[inline]
    fn spec_to_string(&self) -> String {
        let mut buf = String::with_capacity(3);
        let mut n = *self;
        if n >= 10 {
            if n >= 100 {
                buf.push((b'0' + n / 100) as char);
                n %= 100;
            }
            buf.push((b'0' + n / 10) as char);
            n %= 10;
        }
        buf.push((b'0' + n) as char);
        buf
    }
}

#[cfg(not(no_global_oom_handling))]
#[cfg(feature = "optimize_for_size")]
impl SpecToString for i8 {
    #[inline]
    fn spec_to_string(&self) -> String {
        let mut buf = String::with_capacity(4);
        if self.is_negative() {
            buf.push('-');
        }
        let mut n = self.unsigned_abs();
        if n >= 10 {
            if n >= 100 {
                buf.push('1');
                n -= 100;
            }
            buf.push((b'0' + n / 10) as char);
            n %= 10;
        }
        buf.push((b'0' + n) as char);
        buf
    }
}

#[cfg(not(no_global_oom_handling))]
macro_rules! to_string_str {
    {$($type:ty,)*} => {
        $(
            impl SpecToString for $type {
                #[inline]
                fn spec_to_string(&self) -> String {
                    let s: &str = self;
                    String::from(s)
                }
            }
        )*
    };
}

#[cfg(not(no_global_oom_handling))]
to_string_str! {
    Cow<'_, str>,
    String,
    // Generic/generated code can sometimes have multiple, nested references
    // for strings, including `&&&str`s that would never be written
    // by hand.
    &&&&&&&&&&&&str,
    &&&&&&&&&&&str,
    &&&&&&&&&&str,
    &&&&&&&&&str,
    &&&&&&&&str,
    &&&&&&&str,
    &&&&&&str,
    &&&&&str,
    &&&&str,
    &&&str,
    &&str,
    &str,
    str,
}

#[cfg(not(no_global_oom_handling))]
impl SpecToString for fmt::Arguments<'_> {
    #[inline]
    fn spec_to_string(&self) -> String {
        crate::fmt::format(*self)
    }
}

#[cfg(not(no_global_oom_handling))]
impl SpecToString for core::str::EscapeDefault<'_> {
    fn spec_to_string(&self) -> String {
        let mut s = String::new();
        s.extend_from_escape_default(self.clone());
        s
    }
}

#[cfg(not(no_global_oom_handling))]
impl String {
    #[inline]
    fn extend_from_escape_default(&mut self, escaper: core::str::EscapeDefault<'_>) {
        let (front, middle, tail) = escaper.into_parts();
        let lengths = front.as_ref().map_or_default(|f| f.size_hint().0)
            + middle.as_ref().map_or_default(|m| m.size_hint().0)
            + tail.as_ref().map_or_default(|t| t.size_hint().0);
        self.reserve(lengths);

        if let Some(front) = front {
            self.extend(front);
        }
        if let Some(middle) = middle {
            /// 确保有 N 字节的空闲容量（已经分配好、还没用上的空间），然后把它作为一个 MaybeUninit 切片
            /// 传给一个闭包（作为参数传入的一段代码），由闭包返回写入了多少字节，然后
            /// 更新长度。
            ///
            /// # <a id="safety"></a>安全要求：
            ///
            /// 调用者必须初始化闭包返回的那个字节数那么多的字节（给它们写入有效的值）。
            #[inline]
            unsafe fn with_spare<const N: usize, T>(
                bytes: &mut Vec<u8>,
                then: impl FnOnce(&mut [MaybeUninit<T>; N]) -> usize,
            ) {
                const {
                    assert!(core::mem::size_of::<T>() == 1);
                }
                bytes.reserve(N);
                let old_len = bytes.len();
                // SAFETY: We reserved enough space for the requested number of bytes.
                unsafe {
                    let spare: &mut [MaybeUninit<T>; N] = bytes
                        .spare_capacity_mut()
                        .as_mut_ptr()
                        .cast::<T>()
                        .cast_uninit()
                        .cast_array::<N>()
                        .as_mut_unchecked();
                    let written = then(spare);
                    bytes.set_len(old_len + written);
                }
            }

            for c in middle {
                match c {
                    '\'' | '\"' | '\\' => {
                        self.push('\\');
                        self.push(c);
                    }
                    '\x20'..='\x7e' => self.push(c),
                    '\t' => {
                        self.push('\\');
                        self.push('t');
                    }
                    '\r' => {
                        self.push('\\');
                        self.push('r');
                    }
                    '\n' => {
                        self.push('\\');
                        self.push('n');
                    }
                    c => {
                        // SAFETY: We only let the function write ascii chars, so it remains valid utf8.
                        // and it returns the number of bytes written, so so with_spare ensures the rest for us.
                        unsafe {
                            with_spare::<10, ascii::Char>(self.as_mut_vec(), |spare| {
                                escape_unicode_into(spare, c)
                            });
                        }
                    }
                }
            }
        }

        if let Some(tail) = tail {
            self.extend(tail);
        }
    }
}

#[cfg(not(no_global_oom_handling))]
#[inline]
// adapted from core::escape::escape_unicode, but it's left-aligned instead of right-aligned.
fn escape_unicode_into(output: &mut [MaybeUninit<ascii::Char>; 10], c: char) -> usize {
    const HEX_DIGITS: [ascii::Char; 16] = *b"0123456789abcdef".as_ascii().unwrap();

    let c = c as u32;
    // OR-ing `1` ensures that for `c == 0` the code computes that
    // one digit should be printed.
    let prefix_skip = (c | 1).leading_zeros() as usize / 4 - 2;

    // Always write all digits, but for shorter representations the unused
    // digits get overwritten by later writes.
    output[3usize.saturating_sub(prefix_skip)].write(HEX_DIGITS[((c >> 20) & 15) as usize]);
    output[4usize.saturating_sub(prefix_skip)].write(HEX_DIGITS[((c >> 16) & 15) as usize]);
    output[5usize.saturating_sub(prefix_skip)].write(HEX_DIGITS[((c >> 12) & 15) as usize]);
    output[6usize.saturating_sub(prefix_skip)].write(HEX_DIGITS[((c >> 8) & 15) as usize]);
    output[7usize.saturating_sub(prefix_skip)].write(HEX_DIGITS[((c >> 4) & 15) as usize]);
    output[8usize.saturating_sub(prefix_skip)].write(HEX_DIGITS[(c & 15) as usize]);

    output[0].write(ascii::Char::ReverseSolidus);
    output[1].write(ascii::Char::SmallU);
    output[2].write(ascii::Char::LeftCurlyBracket);
    output[9 - prefix_skip].write(ascii::Char::RightCurlyBracket);

    10 - prefix_skip
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<str> for String {
    #[inline]
    fn as_ref(&self) -> &str {
        self
    }
}

#[stable(feature = "string_as_mut", since = "1.43.0")]
impl AsMut<str> for String {
    #[inline]
    fn as_mut(&mut self) -> &mut str {
        self
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl AsRef<[u8]> for String {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl From<&str> for String {
    /// 把 `&str` 转换成 [`String`]。
    ///
    /// 结果分配在堆（heap，程序运行时可以动态申请的内存区域）上。
    #[inline]
    fn from(s: &str) -> String {
        s.to_owned()
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "from_mut_str_for_string", since = "1.44.0")]
impl From<&mut str> for String {
    /// 把 `&mut str` 转换成 [`String`]。
    ///
    /// 结果分配在堆（heap，程序运行时可以动态申请的内存区域）上。
    #[inline]
    fn from(s: &mut str) -> String {
        s.to_owned()
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "from_ref_string", since = "1.35.0")]
impl From<&String> for String {
    /// 把 `&String` 转换成 [`String`]。
    ///
    /// 这会克隆 `s`，并返回克隆出来的那一份。
    #[inline]
    fn from(s: &String) -> String {
        s.clone()
    }
}

// note: test pulls in std, which causes errors here
#[stable(feature = "string_from_box", since = "1.18.0")]
impl From<Box<str>> for String {
    /// 把给定的装箱（boxed，放在堆上的）`str` 切片转换成 [`String`]。
    /// 值得注意的是，这个 `str` 切片是自己拥有的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s1: String = String::from("hello world");
    /// let s2: Box<str> = s1.into_boxed_str();
    /// let s3: String = String::from(s2);
    ///
    /// assert_eq!("hello world", s3)
    /// ```
    fn from(s: Box<str>) -> String {
        s.into_string()
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "box_from_str", since = "1.20.0")]
impl From<String> for Box<str> {
    /// 把给定的 [`String`] 转成一个自己拥有的盒装 `str` 切片（装在盒子里的切片）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s1: String = String::from("hello world");
    /// let s2: Box<str> = Box::from(s1);
    /// let s3: String = String::from(s2);
    ///
    /// assert_eq!("hello world", s3)
    /// ```
    fn from(s: String) -> Box<str> {
        s.into_boxed_str()
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "string_from_cow_str", since = "1.14.0")]
impl<'a> From<Cow<'a, str>> for String {
    /// 把一个写时克隆（需要改动时才复制一份）的字符串转成一个自己拥有的
    /// [`String`] 实例。
    ///
    /// 它会取出那个自己拥有的字符串，
    /// 如果这个字符串还不是自己拥有的，就先克隆（复制出）一份。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::borrow::Cow;
    /// // If the string is not owned...
    /// let cow: Cow<'_, str> = Cow::Borrowed("eggplant");
    /// // It will allocate on the heap and copy the string.
    /// let owned: String = String::from(cow);
    /// assert_eq!(&owned[..], "eggplant");
    /// ```
    fn from(s: Cow<'a, str>) -> String {
        s.into_owned()
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> From<&'a str> for Cow<'a, str> {
    /// 把字符串切片转成 [`Borrowed`] 变体（几种固定形式中的一种）。
    /// 这个过程不会在堆（按需申请内存的区域）上分配内存，字符串也
    /// 不会被复制。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::borrow::Cow;
    /// assert_eq!(Cow::from("eggplant"), Cow::Borrowed("eggplant"));
    /// ```
    ///
    /// [`Borrowed`]: crate::borrow::Cow::Borrowed "borrow::Cow::Borrowed"
    #[inline]
    fn from(s: &'a str) -> Cow<'a, str> {
        Cow::Borrowed(s)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> From<String> for Cow<'a, str> {
    /// 把 [`String`] 转成 [`Owned`] 变体。
    /// 这个过程不会在堆（按需申请内存的区域）上分配内存，字符串也
    /// 不会被复制。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::borrow::Cow;
    /// let s = "eggplant".to_string();
    /// let s2 = "eggplant".to_string();
    /// assert_eq!(Cow::from(s), Cow::<'static, str>::Owned(s2));
    /// ```
    ///
    /// [`Owned`]: crate::borrow::Cow::Owned "borrow::Cow::Owned"
    #[inline]
    fn from(s: String) -> Cow<'a, str> {
        Cow::Owned(s)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "cow_from_string_ref", since = "1.28.0")]
impl<'a> From<&'a String> for Cow<'a, str> {
    /// 把 [`String`] 的引用转成 [`Borrowed`] 变体。
    /// 这个过程不会在堆（按需申请内存的区域）上分配内存，字符串也
    /// 不会被复制。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// # use std::borrow::Cow;
    /// let s = "eggplant".to_string();
    /// assert_eq!(Cow::from(&s), Cow::Borrowed("eggplant"));
    /// ```
    ///
    /// [`Borrowed`]: crate::borrow::Cow::Borrowed "borrow::Cow::Borrowed"
    #[inline]
    fn from(s: &'a String) -> Cow<'a, str> {
        Cow::Borrowed(s.as_str())
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "cow_str_from_iter", since = "1.12.0")]
impl<'a> FromIterator<char> for Cow<'a, str> {
    fn from_iter<I: IntoIterator<Item = char>>(it: I) -> Cow<'a, str> {
        Cow::Owned(FromIterator::from_iter(it))
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "cow_str_from_iter", since = "1.12.0")]
impl<'a, 'b> FromIterator<&'b str> for Cow<'a, str> {
    fn from_iter<I: IntoIterator<Item = &'b str>>(it: I) -> Cow<'a, str> {
        Cow::Owned(FromIterator::from_iter(it))
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "cow_str_from_iter", since = "1.12.0")]
impl<'a> FromIterator<String> for Cow<'a, str> {
    fn from_iter<I: IntoIterator<Item = String>>(it: I) -> Cow<'a, str> {
        Cow::Owned(FromIterator::from_iter(it))
    }
}

#[cfg(not(no_global_oom_handling))]
#[unstable(feature = "ascii_char", issue = "110998")]
impl<'a> FromIterator<core::ascii::Char> for Cow<'a, str> {
    fn from_iter<I: IntoIterator<Item = core::ascii::Char>>(it: I) -> Self {
        Cow::Owned(FromIterator::from_iter(it))
    }
}

#[stable(feature = "from_string_for_vec_u8", since = "1.14.0")]
impl From<String> for Vec<u8> {
    /// 把给定的 [`String`] 转成一个向量 [`Vec`]（可以增长的动态数组），里面存放 [`u8`] 类型的值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s1 = String::from("hello world");
    /// let v1 = Vec::from(s1);
    ///
    /// for b in v1 {
    ///     println!("{b}");
    /// }
    /// ```
    fn from(string: String) -> Vec<u8> {
        string.into_bytes()
    }
}

#[stable(feature = "try_from_vec_u8_for_string", since = "1.87.0")]
impl TryFrom<Vec<u8>> for String {
    type Error = FromUtf8Error;
    /// 如果给定的 [`Vec<u8>`] 里装的是有效的 UTF-8 数据，就把它转成一个 [`String`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let s1 = b"hello world".to_vec();
    /// let v1 = String::try_from(s1).unwrap();
    /// assert_eq!(v1, "hello world");
    ///
    /// ```
    fn try_from(bytes: Vec<u8>) -> Result<Self, Self::Error> {
        Self::from_utf8(bytes)
    }
}

/// 注意，这个 trait（规定类型需要提供哪些能力的约定）的所有方法都是把内容追加到 `String` 已有的
/// 内容后面；它们从不截断或替换已有的内容。具体来说，
/// [`fmt::Write::write_str`] 用的是 [`push_str`][String::push_str]，
/// 而 [`fmt::Write::write_char`] 用的是 [`push`][String::push]。
#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Write for String {
    #[inline]
    fn write_str(&mut self, s: &str) -> fmt::Result {
        self.push_str(s);
        Ok(())
    }

    #[inline]
    fn write_char(&mut self, c: char) -> fmt::Result {
        self.push(c);
        Ok(())
    }
}

/// 一个迭代器（逐个提供元素的工具），用来逐个访问字符串里的 [`char`]。
///
/// 这个结构体是由 [`String`] 的 [`into_chars`] 方法创建的。
/// 更多内容请看它的文档。
///
/// [`char`]: prim@char
/// [`into_chars`]: String::into_chars
#[cfg_attr(not(no_global_oom_handling), derive(Clone))]
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[stable(feature = "string_into_chars", since = "1.101.0")]
pub struct IntoChars {
    bytes: vec::IntoIter<u8>,
}

#[stable(feature = "string_into_chars", since = "1.101.0")]
impl fmt::Debug for IntoChars {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("IntoChars").field(&self.as_str()).finish()
    }
}

impl IntoChars {
    /// 把底层数据看成原数据的一段子切片（从原数据里切出来的连续小段）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut chars = String::from("abc").into_chars();
    ///
    /// assert_eq!(chars.as_str(), "abc");
    /// chars.next();
    /// assert_eq!(chars.as_str(), "bc");
    /// chars.next();
    /// chars.next();
    /// assert_eq!(chars.as_str(), "");
    /// ```
    #[stable(feature = "string_into_chars", since = "1.101.0")]
    #[must_use]
    #[inline]
    pub fn as_str(&self) -> &str {
        // SAFETY: `bytes` is a valid UTF-8 string.
        unsafe { str::from_utf8_unchecked(self.bytes.as_slice()) }
    }

    /// 消耗 `IntoChars`（调用后就不能再用它），并返回剩下的字符串。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let chars = String::from("abc").into_chars();
    /// assert_eq!(chars.into_string(), "abc");
    ///
    /// let mut chars = String::from("def").into_chars();
    /// chars.next();
    /// assert_eq!(chars.into_string(), "ef");
    /// ```
    #[cfg(not(no_global_oom_handling))]
    #[stable(feature = "string_into_chars", since = "1.101.0")]
    #[inline]
    pub fn into_string(self) -> String {
        // SAFETY: `bytes` are kept in UTF-8 form, only removing whole `char`s at a time.
        unsafe { String::from_utf8_unchecked(self.bytes.collect()) }
    }

    #[inline]
    fn iter(&self) -> CharIndices<'_> {
        self.as_str().char_indices()
    }
}

#[stable(feature = "string_into_chars", since = "1.101.0")]
impl Iterator for IntoChars {
    type Item = char;

    #[inline]
    fn next(&mut self) -> Option<char> {
        let mut iter = self.iter();
        match iter.next() {
            None => None,
            Some((_, ch)) => {
                let offset = iter.offset();
                // `offset` is a valid index.
                let _ = self.bytes.advance_by(offset);
                Some(ch)
            }
        }
    }

    #[inline]
    fn count(self) -> usize {
        self.iter().count()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter().size_hint()
    }

    #[inline]
    fn last(mut self) -> Option<char> {
        self.next_back()
    }
}

#[stable(feature = "string_into_chars", since = "1.101.0")]
impl DoubleEndedIterator for IntoChars {
    #[inline]
    fn next_back(&mut self) -> Option<char> {
        let len = self.as_str().len();
        let mut iter = self.iter();
        match iter.next_back() {
            None => None,
            Some((idx, ch)) => {
                // `idx` is a valid index.
                let _ = self.bytes.advance_back_by(len - idx);
                Some(ch)
            }
        }
    }
}

#[stable(feature = "string_into_chars", since = "1.101.0")]
impl FusedIterator for IntoChars {}

/// 逐个取出并移除 `String` 中字符的迭代器（逐个提供元素的工具）。
///
/// 这个结构体是由 [`String`] 的 [`drain`] 方法创建的。更多内容请看它的
/// 文档。
///
/// [`drain`]: String::drain
#[stable(feature = "drain", since = "1.6.0")]
pub struct Drain<'a> {
    /// 在析构函数（销毁值时负责清理的函数）里，会把它当作 &'a mut String 使用
    string: *mut String,
    /// 要移除那一段的起点
    start: usize,
    /// 要移除那一段的终点
    end: usize,
    /// 当前剩下还要移除的范围
    iter: Chars<'a>,
}

#[stable(feature = "collection_debug", since = "1.17.0")]
impl fmt::Debug for Drain<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Drain").field(&self.as_str()).finish()
    }
}

#[stable(feature = "drain", since = "1.6.0")]
unsafe impl Sync for Drain<'_> {}
#[stable(feature = "drain", since = "1.6.0")]
unsafe impl Send for Drain<'_> {}

#[stable(feature = "drain", since = "1.6.0")]
impl Drop for Drain<'_> {
    fn drop(&mut self) {
        // Use Vec::drain. "Reaffirm" the bounds checks to avoid
        // panic code being inserted again.
        // SAFETY: We only use the returned Vec to call drain.
        let self_vec = unsafe { &mut *(*self.string).as_mut_vec() };
        if self.start <= self.end && self.end <= self_vec.len() {
            self_vec.drain(self.start..self.end);
        }
    }
}

impl<'a> Drain<'a> {
    /// 以切片的形式返回这个迭代器剩下的（子）字符串。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut s = String::from("abc");
    /// let mut drain = s.drain(..);
    /// assert_eq!(drain.as_str(), "abc");
    /// let _ = drain.next().unwrap();
    /// assert_eq!(drain.as_str(), "bc");
    /// ```
    #[must_use]
    #[stable(feature = "string_drain_as_str", since = "1.55.0")]
    pub fn as_str(&self) -> &str {
        self.iter.as_str()
    }
}

#[stable(feature = "string_drain_as_str", since = "1.55.0")]
impl<'a> AsRef<str> for Drain<'a> {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

#[stable(feature = "string_drain_as_str", since = "1.55.0")]
impl<'a> AsRef<[u8]> for Drain<'a> {
    fn as_ref(&self) -> &[u8] {
        self.as_str().as_bytes()
    }
}

#[stable(feature = "drain", since = "1.6.0")]
impl Iterator for Drain<'_> {
    type Item = char;

    #[inline]
    fn next(&mut self) -> Option<char> {
        self.iter.next()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }

    #[inline]
    fn last(mut self) -> Option<char> {
        self.next_back()
    }
}

#[stable(feature = "drain", since = "1.6.0")]
impl DoubleEndedIterator for Drain<'_> {
    #[inline]
    fn next_back(&mut self) -> Option<char> {
        self.iter.next_back()
    }
}

#[stable(feature = "fused", since = "1.26.0")]
impl FusedIterator for Drain<'_> {}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "from_char_for_string", since = "1.46.0")]
impl From<char> for String {
    /// 用单个字符分配并创建一个自己拥有的 [`String`]。
    ///
    /// # <a id="example"></a>示例
    /// ```rust
    /// let c: char = 'a';
    /// let s: String = String::from(c);
    /// assert_eq!("a", &s[..]);
    /// ```
    #[inline]
    fn from(c: char) -> Self {
        c.to_string()
    }
}
