//! 和 FFI 绑定有关的工具。
//!
//! 这个模块提供一些工具，用来处理跨越非 Rust 接口的
//! 数据，比如和其他编程语言以及底层
//! 操作系统之间。它主要用于 FFI（外部函数接口，
//! Foreign Function Interface）绑定，以及需要和其他语言
//! 交换类 C 字符串的代码。
//!
//! # <a id="overview"></a>概述
//!
//! Rust 用 [`String`] 类型表示拥有所有权的字符串，
//! 用 [`str`] 原始类型表示借来的字符串切片。两者
//! 总是 UTF-8 编码的，并且中间可能含有 nul 字节，
//! 也就是说，如果你看一下组成这个字符串的那些字节，其中可能有
//! 一个 `\0`。`String` 和 `str` 都显式地存储了
//! 它们的长度；字符串末尾没有
//! 像 C 里那样的 nul 终止符。
//!
//! C 字符串和 Rust 字符串不同：
//!
//! * **编码** - Rust 字符串是 UTF-8 的，但 C 字符串可能使用
//! 其他编码。如果你在使用一个来自 C 的字符串，就应该
//! 显式检查它的编码，而不是直接假定
//! 它是 UTF-8 的，像在 Rust 里可以做到的那样。
//!
//! * **字符大小** - C 字符串可能使用 `char` 或 `wchar_t` 大小的
//! 字符；请**注意** C 的 `char` 和 Rust 的不同。
//! C 标准没有明确规定这些类型的实际大小，
//! 但为由每种字符类型组成的字符串定义了不同的
//! API。Rust 字符串总是 UTF-8 的，所以不同的
//! Unicode 字符各自会被编码成数量不定的字节。
//! Rust 的 [`char`] 类型表示一个“[Unicode 标量值][Unicode scalar
//! value]”，它和“[Unicode 码点][Unicode
//! code point]”相似，但不完全相同。
//!
//! * **Nul 终止符和隐式的字符串长度** - C 字符串通常
//! 是以 nul 结尾的，也就是说，它们末尾有一个 `\0` 字符。
//! 字符串缓冲区的长度不会被存储，而必须
//! 被计算出来；要计算一个字符串的长度，C 代码必须
//! 手动调用一个像 `strlen()` 这样的函数（对于基于 `char` 的字符串），
//! 或者对基于 `wchar_t` 的字符串调用 `wcslen()`。这些函数返回的是
//! 字符串中的字符数，不包括 nul
//! 终止符，所以缓冲区的长度实际上是 `len+1` 个字符。
//! Rust 字符串没有 nul 终止符；它们的长度总是
//! 被存储着的，不需要计算。在 Rust
//! 中，访问字符串的长度是一个 *O*(1) 操作（因为
//! 长度被存储了）；而在 C 中，它是一个 *O*(*n*) 操作，因为
//! 长度需要通过在字符串中扫描 nul
//! 终止符来计算。
//!
//! * **内部的 nul 字符** - 当 C 字符串有 nul
//! 终止符时，这通常意味着它们中间不能有 nul
//! 字符——一个 nul 字符实际上会
//! 把字符串截断。Rust 字符串中间*可以*有 nul 字符，
//! 因为在 Rust 里 nul 不必标记字符串的
//! 结尾。
//!
//! # <a id="representations-of-non-rust-strings"></a>非 Rust 字符串的表示
//!
//! 当你需要和采用 C ABI 的语言（比如 Python）互相传递 UTF-8 字符串时，[`CString`] 和 [`CStr`]
//! 很有用。
//!
//! * **从 Rust 到 C：** [`CString`] 表示一个拥有所有权的、对 C 友好的
//! 字符串：它以 nul 结尾，并且内部没有 nul 字符。
//! Rust 代码可以用一个普通字符串创建一个 [`CString`]（前提是
//! 这个字符串中间没有 nul 字符），
//! 然后用各种方法得到一个原始的 <code>\*mut [u8]</code>，
//! 再把它作为参数传给那些使用 C
//! 字符串约定的函数。
//!
//! * **从 C 到 Rust：** [`CStr`] 表示一个借来的 C 字符串；它
//! 就是你会用来包装一个从 C 函数得到的原始 <code>\*const [u8]</code> 的东西。
//! 一个 [`CStr`] 保证是一个以 nul 结尾的字节
//! 数组。一旦你有了一个 [`CStr`]，就可以把它转换成一个 Rust
//! <code>&[str]</code>（如果它是有效的 UTF-8），或者通过添加
//! 替换字符来有损地转换它。
//!
//! [`OsString`] 和 [`OsStr`] 在你需要传递
//! 字符串给操作系统本身或从它那里传回来，或者在捕获
//! 外部命令的输出时很有用。[`OsString`]、
//! [`OsStr`] 和 Rust 字符串之间的转换，和 [`CString`]
//! 和 [`CStr`] 之间的转换类似。
//!
//! * [`OsString`] 无损地表示一个拥有所有权的平台字符串。不过，这个
//! 表示不一定是该平台原生的形式。
//! 在 Rust 标准库中，各种在操作系统和程序之间传递字符串的
//! API 都使用 [`OsString`] 而不是普通字符串。例如，
//! [`env::var_os()`] 用来查询环境变量；它
//! 返回一个 <code>[Option]<[OsString]></code>。如果这个环境变量
//! 存在，你就会得到一个 <code>[Some]\(os_string)</code>，你可以
//! *然后*再尝试把它转换成一个 Rust 字符串。这会得到一个 [`Result`]，这样
//! 你的代码就能检测到错误，以防这个环境变量实际上
//! 并不包含有效的 Unicode 数据。
//!
//! * [`OsStr`] 无损地表示对一个平台字符串的借用引用。
//! 不过，这个表示不一定是该平台原生的形式。
//! 它可以转换成一个 UTF-8 的 Rust 字符串切片，方式类似于
//! 转换 [`OsString`] 的方式。
//!
//! # <a id="conversions"></a>转换
//!
//! ## <a id="on-unix"></a>在 Unix 上
//!
//! 在 Unix 上，[`OsStr`] 实现了
//! <code>std::os::unix::ffi::[OsStrExt][unix.OsStrExt]</code> trait，它
//! 为它增加了两个方法：[`from_bytes`] 和 [`as_bytes`]。
//! 这些方法在字节切片之间来回转换，开销很小。
//!
//! 此外，在 Unix 上，[`OsString`] 实现了
//! <code>std::os::unix::ffi::[OsStringExt][unix.OsStringExt]</code> trait，
//! 它提供了 [`from_vec`] 和 [`into_vec`] 方法，这两个方法会消费
//! 它们的参数，接受或产出由 [`u8`] 组成的向量。
//!
//! ## <a id="on-windows"></a>在 Windows 上
//!
//! 一个 [`OsStr`] 可以无损地转换成一个原生的 Windows 字符串。而
//! 一个原生的 Windows 字符串也可以无损地转换成一个 [`OsString`]。
//!
//! 在 Windows 上，[`OsStr`] 实现了
//! <code>std::os::windows::ffi::[OsStrExt][windows.OsStrExt]</code> trait，
//! 它提供了一个 [`encode_wide`] 方法。它提供一个
//! 迭代器，可以被 [`collect`] 成一个由 [`u16`] 组成的向量。在追加一个 nul
//! 字符之后，这就和一个原生的 Windows 字符串一样了。
//!
//! 此外，在 Windows 上，[`OsString`] 实现了
//! <code>std::os::windows:ffi::[OsStringExt][windows.OsStringExt]</code>
//! trait，它提供了一个 [`from_wide`] 方法，用来把一个原生的 Windows
//! 字符串（不带结尾的 nul 字符）转换成一个 [`OsString`]。
//!
//! ## <a id="other-platforms"></a>其他平台
//!
//! 很多其他平台在它们的
//! `std::os::*::ffi` 模块里提供了自己的扩展 trait。
//!
//! ## <a id="on-all-platforms"></a>在所有平台上
//!
//! 在所有平台上，[`OsStr`] 由一个字节序列组成，这个序列编码为 UTF-8 的超集；
//! 关于它在不同平台上的编码，更多细节请参阅 [`OsString`]。
//!
//! 对于和字节之间有限的、开销很小的转换，请参阅 [`OsStr::as_encoded_bytes`] 和
//! [`OsStr::from_encoded_bytes_unchecked`]。
//!
//! 对于基本的字符串处理，请参阅 [`OsStr::slice_encoded_bytes`]。
//!
//! [Unicode scalar value]: https://www.unicode.org/glossary/#unicode_scalar_value
//! [Unicode code point]: https://www.unicode.org/glossary/#code_point
//! [`env::set_var()`]: crate::env::set_var "env::set_var"
//! [`env::var_os()`]: crate::env::var_os "env::var_os"
//! [unix.OsStringExt]: crate::os::unix::ffi::OsStringExt "os::unix::ffi::OsStringExt"
//! [`from_vec`]: crate::os::unix::ffi::OsStringExt::from_vec "os::unix::ffi::OsStringExt::from_vec"
//! [`into_vec`]: crate::os::unix::ffi::OsStringExt::into_vec "os::unix::ffi::OsStringExt::into_vec"
//! [unix.OsStrExt]: crate::os::unix::ffi::OsStrExt "os::unix::ffi::OsStrExt"
//! [`from_bytes`]: crate::os::unix::ffi::OsStrExt::from_bytes "os::unix::ffi::OsStrExt::from_bytes"
//! [`as_bytes`]: crate::os::unix::ffi::OsStrExt::as_bytes "os::unix::ffi::OsStrExt::as_bytes"
//! [`OsStrExt`]: crate::os::unix::ffi::OsStrExt "os::unix::ffi::OsStrExt"
//! [windows.OsStrExt]: crate::os::windows::ffi::OsStrExt "os::windows::ffi::OsStrExt"
//! [`encode_wide`]: crate::os::windows::ffi::OsStrExt::encode_wide "os::windows::ffi::OsStrExt::encode_wide"
//! [`collect`]: crate::iter::Iterator::collect "iter::Iterator::collect"
//! [windows.OsStringExt]: crate::os::windows::ffi::OsStringExt "os::windows::ffi::OsStringExt"
//! [`from_wide`]: crate::os::windows::ffi::OsStringExt::from_wide "os::windows::ffi::OsStringExt::from_wide"

#![stable(feature = "rust1", since = "1.0.0")]

#[stable(feature = "c_str_module", since = "1.88.0")]
pub mod c_str;

#[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
pub use core::ffi::VaArgSafe;
#[stable(feature = "c_variadic", since = "1.99.0")]
pub use core::ffi::VaList;
#[stable(feature = "core_c_void", since = "1.30.0")]
pub use core::ffi::c_void;
#[stable(feature = "core_ffi_c", since = "1.64.0")]
pub use core::ffi::{
    c_char, c_double, c_float, c_int, c_long, c_longlong, c_schar, c_short, c_uchar, c_uint,
    c_ulong, c_ulonglong, c_ushort,
};
#[unstable(feature = "c_size_t", issue = "88345")]
pub use core::ffi::{c_ptrdiff_t, c_size_t, c_ssize_t};

#[doc(inline)]
#[stable(feature = "cstr_from_bytes_until_nul", since = "1.69.0")]
pub use self::c_str::FromBytesUntilNulError;
#[doc(inline)]
#[stable(feature = "cstr_from_bytes", since = "1.10.0")]
pub use self::c_str::FromBytesWithNulError;
#[doc(inline)]
#[stable(feature = "cstring_from_vec_with_nul", since = "1.58.0")]
pub use self::c_str::FromVecWithNulError;
#[doc(inline)]
#[stable(feature = "cstring_into", since = "1.7.0")]
pub use self::c_str::IntoStringError;
#[doc(inline)]
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::c_str::NulError;
#[doc(inline)]
#[stable(feature = "rust1", since = "1.0.0")]
pub use self::c_str::{CStr, CString};
#[stable(feature = "rust1", since = "1.0.0")]
#[doc(inline)]
pub use self::os_str::{OsStr, OsString};

#[stable(feature = "os_str_display", since = "1.87.0")]
pub mod os_str;
