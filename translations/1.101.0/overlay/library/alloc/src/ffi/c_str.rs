//! [`CString`] 以及和它相关的类型。

use core::borrow::Borrow;
use core::ffi::{CStr, c_char};
use core::num::NonZero;
use core::slice::memchr;
use core::str::{self, FromStr, Utf8Error};
use core::{fmt, mem, ops, ptr, slice};

use crate::alloc::Allocator;
use crate::borrow::{Cow, ToOwned};
use crate::boxed::Box;
use crate::rc::Rc;
use crate::string::String;
#[cfg(target_has_atomic = "ptr")]
use crate::sync::Arc;
use crate::vec::Vec;

/// 一种类型，表示一个自己拥有的、与 C 兼容的字符串。它以 nul 字节（值为 0 的字节）结尾，中间
/// 没有 nul 字节。
///
/// 这个类型的作用，是让你能够安全地生成一个
/// 与 C 兼容的字符串，来源可以是 Rust 的字节切片（一段连续字节的视图）或向量。这个类型的一个值
/// 就代表一项静态保证（由类型本身保证、不用在运行时检查）：它底层的字节里，中间没有 0
/// 字节（即“nul 字符”），而且最后一个字节一定是 0（即“nul 结尾符”）。
///
/// `CString` 和 <code>&[CStr]</code> 的关系，跟 [`String`] 和 <code>&[str]</code> 的关系一样：每一对里，前一个
/// 是自己拥有的字符串，后一个则是借来的
/// 引用。
///
/// # <a id="creating-a-cstring"></a>创建 `CString`
///
/// `CString` 可以用字节切片或字节向量创建，
/// 也可以用任何实现了 <code>[Into]<[Vec]<[u8]>></code> 的类型。比如，
/// 你可以直接用一个 [`String`] 来构建 `CString`，也可以
/// 用一个 <code>&[str]</code>，因为这两者都实现了那个 trait（规定类型需提供哪些能力的约定）。
/// 你可以用 `CString::from(c"Text")` 从字面量创建一个 `CString`。
///
/// [`CString::new`] 方法会真的去检查传入的 <code>&[[u8]]</code>
/// 中间有没有 0 字节；如果
/// 找到了，就返回一个错误。
///
/// # <a id="extracting-a-raw-pointer-to-the-whole-c-string"></a>取出指向整个 C 字符串的裸指针
///
/// `CString` 通过 [`Deref`] trait（规定类型需提供哪些能力的约定）实现了 [`as_ptr`][`CStr::as_ptr`] 方法。这个方法
/// 会给你一个 `*const c_char`，它是一个裸指针（不带普通引用那样的安全保证）；你可以
/// 把它直接传给那些期望参数是以 nul 结尾的
/// 字符串的外部函数（extern 函数，也就是用 C 等语言写的函数），比如 C 语言的 `strdup()`。注意，[`as_ptr`][`CStr::as_ptr`] 返回的是
/// 只读指针；如果 C 代码往里面写数据，就会导致
/// 未定义行为（Rust 不规定会发生什么）。
///
/// # <a id="extracting-a-slice-of-the-whole-c-string"></a>取出整个 C 字符串的切片
///
/// 另外，也可以得到一个 <code>&[[u8]]</code> 切片，它来自某个
/// `CString`，做法是调用 [`CString::as_bytes`] 方法。用这种方式得到的
/// 切片*不*包含结尾的 nul 结尾符。这一点很有用，
/// 比如当你要调用的外部函数带有一个 `*const
/// u8` 参数，这个参数不一定要以 nul 结尾，另外还要传一个
/// 参数来给出字符串的长度，就像 C 语言的 `strndup()` 那样。
/// 当然，你可以用切片自己的
/// [`len`][slice::len] 方法得到它的长度。
///
/// 如果你需要一个*包含* nul 结尾符的 <code>&[[u8]]</code> 切片，
/// 可以改用 [`CString::as_bytes_with_nul`]。
///
/// 只要拿到了你需要的那种切片（带或不带 nul
/// 结尾符），就可以调用切片自己的
/// [`as_ptr`][slice::as_ptr] 方法，得到一个只读的裸指针，好把它传给
/// 外部函数。关于如何保证这个裸指针的生命周期（引用保持有效的时段），请看那个函数的文档，
/// 那里有相关的讨论。
///
/// [str]: prim@str "str"
/// [`Deref`]: ops::Deref
///
/// # <a id="examples"></a>示例
///
/// ```ignore (extern-declaration)
/// # fn main() {
/// use std::ffi::CString;
/// use std::os::raw::c_char;
///
/// extern "C" {
///     fn my_printer(s: *const c_char);
/// }
///
/// // We are certain that our string doesn't have 0 bytes in the middle,
/// // so we can .expect()
/// let c_to_print = CString::new("Hello, world!").expect("we provided a string without NUL bytes, so CString::new should not fail");
/// unsafe {
///     my_printer(c_to_print.as_ptr());
/// }
/// # }
/// ```
///
/// # <a id="safety"></a>安全要求
///
/// `CString` 是用来处理传统的 C 风格字符串的
/// （也就是一串非 nul 字节，最后跟一个 nul 字节作为结尾）；这种字符串
/// 主要用在和 C 风格的代码互相配合的场景。你经常需要在这段外部
/// 代码和 Rust 之间转移所有权（由谁负责管理、释放这块数据）。强烈建议你在使用前
/// 完整读一遍
/// `CString` 的文档，因为如果没有正确管理
/// `CString` 实例的所有权，就可能
/// 导致非法的内存访问、内存泄漏（用完的内存没有归还）和其他内存错误。
#[derive(PartialEq, PartialOrd, Eq, Ord, Hash, Clone)]
#[rustc_diagnostic_item = "cstring_type"]
#[rustc_insignificant_dtor]
#[stable(feature = "alloc_c_string", since = "1.64.0")]
pub struct CString {
    // Invariant 1: the slice ends with a zero byte and has a length of at least one.
    // Invariant 2: the slice contains only one zero byte.
    // Improper usage of unsafe function can break Invariant 2, but not Invariant 1.
    inner: Box<[u8]>,
}

/// 一种错误，表示在字符串中间发现了 nul 字节。
///
/// Rust 字符串的中间可以有 nul 字节，但 C 字符串
/// 不行，因为这个字节实际上会把字符串截断。
///
/// 这个错误是由下面这个方法产生的：[`new`][`CString::new`]，它定义在
/// [`CString`] 上。更多内容请看它的文档。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::ffi::{CString, NulError};
///
/// let _: NulError = CString::new(b"f\0oo".to_vec()).unwrap_err();
/// ```
#[derive(Clone, PartialEq, Eq, Debug)]
#[stable(feature = "alloc_c_string", since = "1.64.0")]
pub struct NulError(usize, Vec<u8>);

#[derive(Clone, PartialEq, Eq, Debug)]
enum FromBytesWithNulErrorKind {
    InteriorNul(usize),
    NotNulTerminated,
}

/// 一种错误，表示 nul 字节没有处在预期的位置。
///
/// 用来创建 [`CString`] 的向量必须恰好有一个 nul 字节，
/// 而且它必须位于末尾。
///
/// 这个错误是由 [`CString::from_vec_with_nul`] 方法创建的。
/// 更多内容请看它的文档。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::ffi::{CString, FromVecWithNulError};
///
/// let _: FromVecWithNulError = CString::from_vec_with_nul(b"f\0oo".to_vec()).unwrap_err();
/// ```
#[derive(Clone, PartialEq, Eq, Debug)]
#[stable(feature = "alloc_c_string", since = "1.64.0")]
pub struct FromVecWithNulError {
    error_kind: FromBytesWithNulErrorKind,
    bytes: Vec<u8>,
}

#[stable(feature = "cstring_from_vec_with_nul", since = "1.58.0")]
impl FromVecWithNulError {
    /// 返回一个由 [`u8`] 字节组成的切片，这些字节就是当初试图转换成 [`CString`] 的那一些。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// use std::ffi::CString;
    ///
    /// // Some invalid bytes in a vector
    /// let bytes = b"f\0oo".to_vec();
    ///
    /// let value = CString::from_vec_with_nul(bytes.clone());
    ///
    /// assert_eq!(&bytes[..], value.unwrap_err().as_bytes());
    /// ```
    #[must_use]
    #[stable(feature = "cstring_from_vec_with_nul", since = "1.58.0")]
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes[..]
    }

    /// 返回当初试图转换成 [`CString`] 的那些字节。
    ///
    /// 这个方法经过精心设计，可以避免分配内存。它会
    /// 消耗这个错误（调用后不能再用原来的值），把字节移出来，这样就不必再复制一份
    /// 字节了。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 基本用法：
    ///
    /// ```
    /// use std::ffi::CString;
    ///
    /// // Some invalid bytes in a vector
    /// let bytes = b"f\0oo".to_vec();
    ///
    /// let value = CString::from_vec_with_nul(bytes.clone());
    ///
    /// assert_eq!(bytes, value.unwrap_err().into_bytes());
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "cstring_from_vec_with_nul", since = "1.58.0")]
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}

/// 一种错误，表示把 [`CString`] 转换成 [`String`] 时遇到了无效的 UTF-8。
///
/// `CString` 只是在一段字节缓冲区外面加了一层包装，并在末尾放了一个 nul 结尾符；
/// [`CString::into_string`] 会对这些字节做 UTF-8 校验（检查它们是不是有效的 UTF-8 编码），并可能
/// 返回这个错误。
///
/// 这个 `struct` 是由 [`CString::into_string()`] 创建的。更多内容请看
/// 它的文档。
#[derive(Clone, PartialEq, Eq, Debug)]
#[stable(feature = "alloc_c_string", since = "1.64.0")]
pub struct IntoStringError {
    inner: CString,
    error: Utf8Error,
}

impl CString {
    /// 用一个装着字节的容器创建一个新的、与 C 兼容的字符串。
    ///
    /// 这个函数会消耗（取得所有权，调用后不能再使用原值）传入的数据，并用它
    /// 底层的字节来构造一个新字符串，并确保
    /// 结尾有一个 0 字节。这个结尾的 0 字节会由
    /// 这个函数自己追加；传入的数据里*不*应该
    /// 包含任何 0 字节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```ignore (extern-declaration)
    /// use std::ffi::CString;
    /// use std::os::raw::c_char;
    ///
    /// extern "C" { fn puts(s: *const c_char); }
    ///
    /// let to_print = CString::new("Hello!").expect("we provided a string without NUL bytes, so CString::new should not fail");
    /// unsafe {
    ///     puts(to_print.as_ptr());
    /// }
    /// ```
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果传入的字节里含有
    /// 中间的 0 字节，这个函数就会返回一个错误。返回的 [`NulError`] 里会包含那些字节，以及
    /// 这个 nul 字节的位置。
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn new<T: Into<Vec<u8>>>(t: T) -> Result<CString, NulError> {
        trait SpecNewImpl {
            fn spec_new_impl(self) -> Result<CString, NulError>;
        }

        impl<T: Into<Vec<u8>>> SpecNewImpl for T {
            default fn spec_new_impl(self) -> Result<CString, NulError> {
                let bytes: Vec<u8> = self.into();
                match memchr::memchr(0, &bytes) {
                    Some(i) => Err(NulError(i, bytes)),
                    // SAFETY: We ensured there's no null bytes.
                    None => Ok(unsafe { CString::_from_vec_unchecked(bytes) }),
                }
            }
        }

        // Specialization for avoiding reallocation
        #[inline(always)] // Without that it is not inlined into specializations
        fn spec_new_impl_bytes(bytes: &[u8]) -> Result<CString, NulError> {
            // We cannot have such large slice that we would overflow here
            // but using `checked_add` allows LLVM to assume that capacity never overflows
            // and generate twice shorter code.
            // `saturating_add` doesn't help for some reason.
            let capacity = bytes.len().checked_add(1).unwrap();

            // Allocate before validation to avoid duplication of allocation code.
            // We still need to allocate and copy memory even if we get an error.
            let mut buffer = Vec::with_capacity(capacity);
            buffer.extend(bytes);

            // Check memory of self instead of new buffer.
            // This allows better optimizations if lto enabled.
            match memchr::memchr(0, bytes) {
                Some(i) => Err(NulError(i, buffer)),
                // SAFETY: We ensured there's no null bytes.
                None => Ok(unsafe { CString::_from_vec_unchecked(buffer) }),
            }
        }

        impl SpecNewImpl for &'_ [u8] {
            fn spec_new_impl(self) -> Result<CString, NulError> {
                spec_new_impl_bytes(self)
            }
        }

        impl SpecNewImpl for &'_ str {
            fn spec_new_impl(self) -> Result<CString, NulError> {
                spec_new_impl_bytes(self.as_bytes())
            }
        }

        impl SpecNewImpl for &'_ mut [u8] {
            fn spec_new_impl(self) -> Result<CString, NulError> {
                spec_new_impl_bytes(self)
            }
        }

        t.spec_new_impl()
    }

    /// 消耗一个字节向量来创建一个与 C 兼容的字符串，
    /// 但不检查中间有没有 0 字节。
    ///
    /// 结尾的 0 字节会由这个函数自己追加。
    ///
    /// 这个方法和 [`CString::new`] 等价，只是它不会在运行时
    /// 断言（检查条件是否成立，不成立就会 panic）`v` 中没有 0 字节；而且它要求传入
    /// 的是一个真正的字节向量，而不是任何能用 Into 转换成字节向量的东西。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须保证 `v` 的内容里没有 nul 字节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::CString;
    ///
    /// let raw = b"foo".to_vec();
    /// unsafe {
    ///     let c_string = CString::from_vec_unchecked(raw);
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub unsafe fn from_vec_unchecked(v: Vec<u8>) -> Self {
        debug_assert!(memchr::memchr(0, &v).is_none());
        // SAFETY: Upheld by caller.
        unsafe { Self::_from_vec_unchecked(v) }
    }

    unsafe fn _from_vec_unchecked(mut v: Vec<u8>) -> Self {
        v.reserve_exact(1);
        v.push(0);
        Self { inner: v.into_boxed_slice() }
    }

    /// 重新取得一个 `CString` 的所有权，这个字符串之前通过
    /// [`CString::into_raw`] 交给了 C。
    ///
    /// 另外，字符串的长度会根据这个指针重新计算出来。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 只能把这样的指针传给这个函数：它是之前
    /// 调用 [`CString::into_raw`] 得到的；并且它指向的内存，在重新构造出来的
    /// `CString` 存活期间，不能通过任何其他指针来访问。
    /// 其他用法（例如，试图取得一个由外部代码分配的字符串的所有权）
    /// 很可能导致未定义行为（Rust 不规定会发生什么），或者把分配器（申请和归还内存的部件）的内部数据弄坏。
    ///
    /// 这个函数不会检查这个裸指针（不带普通引用那样的安全保证的指针）指向的内存归谁所有。
    /// 如果对同一个裸指针调用这个函数两次，就可能发生重复释放（同一块内存被释放两次）。
    /// 此外，调用者必须保证这个指针不是悬空指针（不指向可用内存的指针）。
    ///
    /// 需要注意，长度并不只是“重新计算”而已，还要求
    /// 重新计算出来的长度必须和当初调用
    /// [`CString::into_raw`] 时的原始长度一致。这意味着，[`CString::into_raw`]/`from_raw` 这两个方法
    /// 不应该在下面这种情况下使用：把字符串传给
    /// 会修改字符串长度的 C 函数。
    ///
    /// > **注意：** 如果你需要借用（临时使用，但不取得所有权）一个由
    /// > 外部代码分配的字符串，请用 [`CStr`]。如果你需要取得
    /// > 一个由外部代码分配的字符串的所有权，就需要
    /// > 自己想办法正确地释放它，通常
    /// > 要用外部代码提供的 API 来做这件事。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 创建一个 `CString`，把所有权交给一个 `extern` 函数（通过裸指针），然后再用
    /// `from_raw` 把所有权收回来：
    ///
    /// ```ignore (extern-declaration)
    /// use std::ffi::CString;
    /// use std::os::raw::c_char;
    ///
    /// extern "C" {
    ///     fn some_extern_function(s: *mut c_char);
    /// }
    ///
    /// let c_string = CString::from(c"Hello!");
    /// let raw = c_string.into_raw();
    /// unsafe {
    ///     some_extern_function(raw);
    ///     let c_string = CString::from_raw(raw);
    /// }
    /// ```
    #[must_use = "call `drop(from_raw(ptr))` if you intend to drop the `CString`"]
    #[stable(feature = "cstr_memory", since = "1.4.0")]
    pub unsafe fn from_raw(ptr: *mut c_char) -> CString {
        // SAFETY: This is called with a pointer that was obtained from a call
        // to `CString::into_raw` and the length has not been modified. As such,
        // we know there is a NUL byte (and only one) at the end and that the
        // information about the size of the allocation is correct on Rust's
        // side.
        unsafe {
            unsafe extern "C" {
                /// 由 libc 或 compiler_builtins 提供。
                fn strlen(s: *const c_char) -> usize;
            }
            let len = strlen(ptr) + 1; // Including the NUL byte
            let slice = slice::from_raw_parts_mut(ptr, len);
            CString { inner: Box::from_raw(slice as *mut [c_char] as *mut [u8]) }
        }
    }

    /// 消耗这个 `CString`（调用后不能再用原来的字符串），并把它的所有权（由谁负责释放它）交给 C 代码的调用方。
    ///
    /// 这个函数返回的指针必须交还给 Rust，并用
    /// [`CString::from_raw`] 重新还原，才能正确释放内存。具体来说，
    /// *不应*使用 C 标准库的 `free()` 函数来释放
    /// 这个字符串。
    ///
    /// 如果没有调用 [`CString::from_raw`]，就会造成内存泄漏（用完的内存没有归还）。
    ///
    /// 在字符串交回 Rust 之前，C 代码那一侧**不得**修改它的长度（比如在字符串
    /// 中间的某个位置写入一个 NUL 字节，或者删掉末尾那个 NUL 字节）。交回时用的是
    /// [`CString::from_raw`]。安全要求部分请看
    /// [`CString::from_raw`] 的文档。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::CString;
    ///
    /// let c_string = CString::from(c"foo");
    ///
    /// let ptr = c_string.into_raw();
    ///
    /// unsafe {
    ///     assert_eq!(b'f', *ptr as u8);
    ///     assert_eq!(b'o', *ptr.add(1) as u8);
    ///     assert_eq!(b'o', *ptr.add(2) as u8);
    ///     assert_eq!(b'\0', *ptr.add(3) as u8);
    ///
    ///     // retake pointer to free memory
    ///     let _ = CString::from_raw(ptr);
    /// }
    /// ```
    #[inline]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "cstr_memory", since = "1.4.0")]
    pub fn into_raw(self) -> *mut c_char {
        Box::into_raw(self.into_inner()) as *mut c_char
    }

    /// 如果这个 `CString` 里是有效的 UTF-8 数据，就把它转换成 [`String`]。
    ///
    /// 如果转换失败，原来的 `CString` 的所有权会原样返回。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::CString;
    ///
    /// let valid_utf8 = vec![b'f', b'o', b'o'];
    /// let cstring = CString::new(valid_utf8).expect("we provided bytes that do not have a NUL byte, so CString::new should not fail");
    /// assert_eq!(cstring.into_string().expect("we provided bytes that are valid UTF-8, so `into_string` should not fail"), "foo");
    ///
    /// let invalid_utf8 = vec![b'f', 0xff, b'o', b'o'];
    /// let cstring = CString::new(invalid_utf8).expect("we provided bytes that do not have a NUL byte, so CString::new should not fail");
    /// let err = cstring.into_string().expect_err("we provided bytes that are invalid UTF-8, so `into_string` should fail");
    /// assert_eq!(err.utf8_error().valid_up_to(), 1);
    /// ```
    #[stable(feature = "cstring_into", since = "1.7.0")]
    pub fn into_string(self) -> Result<String, IntoStringError> {
        String::from_utf8(self.into_bytes()).map_err(|e| IntoStringError {
            error: e.utf8_error(),
            // SAFETY: `CString`s never contain null bytes.
            inner: unsafe { Self::_from_vec_unchecked(e.into_bytes()) },
        })
    }

    /// 消耗这个 `CString`（调用后不能再用原来的字符串），并返回它底层的字节缓冲区（存放字节的内存块）。
    ///
    /// 返回的缓冲区**不**包含末尾的 NUL
    /// 终止符，而且保证中间没有任何 NUL
    /// 字节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::CString;
    ///
    /// let c_string = CString::from(c"foo");
    /// let bytes = c_string.into_bytes();
    /// assert_eq!(bytes, vec![b'f', b'o', b'o']);
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "cstring_into", since = "1.7.0")]
    pub fn into_bytes(self) -> Vec<u8> {
        let mut vec = self.into_inner().into_vec();
        let _nul = vec.pop();
        debug_assert_eq!(_nul, Some(0u8));
        vec
    }

    /// 这个方法与 [`CString::into_bytes()`] 等价，区别只在于
    /// 返回的向量（可以动态增长的一排元素）包含末尾的 NUL 终止符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::CString;
    ///
    /// let c_string = CString::from(c"foo");
    /// let bytes = c_string.into_bytes_with_nul();
    /// assert_eq!(bytes, vec![b'f', b'o', b'o', b'\0']);
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "cstring_into", since = "1.7.0")]
    pub fn into_bytes_with_nul(self) -> Vec<u8> {
        self.into_inner().into_vec()
    }

    /// 以字节切片（一段连续字节的视图）的形式返回这个 `CString` 的内容。
    ///
    /// 返回的切片**不**包含末尾的 NUL
    /// 终止符，而且保证中间没有任何 NUL
    /// 字节。如果你需要末尾的 NUL 终止符，请改用
    /// [`CString::as_bytes_with_nul`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::CString;
    ///
    /// let c_string = CString::from(c"foo");
    /// let bytes = c_string.as_bytes();
    /// assert_eq!(bytes, &[b'f', b'o', b'o']);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn as_bytes(&self) -> &[u8] {
        // SAFETY: CString has a length at least 1
        unsafe { self.inner.get_unchecked(..self.inner.len() - 1) }
    }

    /// 这个方法与 [`CString::as_bytes()`] 等价，区别只在于
    /// 返回的切片包含末尾的 NUL 终止符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::CString;
    ///
    /// let c_string = CString::from(c"foo");
    /// let bytes = c_string.as_bytes_with_nul();
    /// assert_eq!(bytes, &[b'f', b'o', b'o', b'\0']);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn as_bytes_with_nul(&self) -> &[u8] {
        &self.inner
    }

    /// 提取一个包含整个字符串的 [`CStr`] 切片。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::{CString, CStr};
    ///
    /// let c_string = CString::from(c"foo");
    /// let cstr = c_string.as_c_str();
    /// assert_eq!(cstr,
    ///            CStr::from_bytes_with_nul(b"foo\0").expect("we provided bytes that has one NUL byte exactly at the end, so CStr::from_bytes_with_nul should not fail"));
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "as_c_str", since = "1.20.0")]
    #[rustc_diagnostic_item = "cstring_as_c_str"]
    pub fn as_c_str(&self) -> &CStr {
        // SAFETY: Ensured by `as_bytes_with_nul`.
        unsafe { CStr::from_bytes_with_nul_unchecked(self.as_bytes_with_nul()) }
    }

    /// 把这个 `CString` 转换成盒装的 [`CStr`]（放在堆上、由盒子管理的值）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let c_string = c"foo".to_owned();
    /// let boxed = c_string.into_boxed_c_str();
    /// assert_eq!(boxed.to_bytes_with_nul(), b"foo\0");
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "into_boxed_c_str", since = "1.20.0")]
    pub fn into_boxed_c_str(self) -> Box<CStr> {
        // SAFETY: Typecast of [u8] to CStr is valid and we know contents have
        // no nulls except for the terminating byte.
        unsafe { Box::from_raw(Box::into_raw(self.into_inner()) as *mut CStr) }
    }

    /// 绕过“不能从实现了 [`Drop`] trait（接口）的结构体里把值移出去”这条限制。
    #[inline]
    fn into_inner(self) -> Box<[u8]> {
        let this = mem::ManuallyDrop::new(self);
        // SAFETY: `mem::forget(self)` invalidates the previous call to `ptr::read(&self.inner)`
        // so we use `ManuallyDrop` to ensure `self` is not dropped.
        // Then we can return the box directly without invalidating it.
        // See https://github.com/rust-lang/rust/issues/62553.
        unsafe { ptr::read(&this.inner) }
    }

    /// 把 <code>[Vec]<[u8]></code> 转换成 [`CString`]，但不检查给定的
    /// [`Vec`] 的不变量（它必须始终满足的条件）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 给定的 [`Vec`] 的最后一个元素**必须**是一个 NUL 字节。
    /// 也就是说，它不能是空的，其他任何位置也不能再有 NUL 字节。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// use std::ffi::CString;
    /// assert_eq!(
    ///     unsafe { CString::from_vec_with_nul_unchecked(b"abc\0".to_vec()) },
    ///     unsafe { CString::from_vec_unchecked(b"abc".to_vec()) }
    /// );
    /// ```
    #[must_use]
    #[stable(feature = "cstring_from_vec_with_nul", since = "1.58.0")]
    pub unsafe fn from_vec_with_nul_unchecked(v: Vec<u8>) -> Self {
        debug_assert!(memchr::memchr(0, &v).unwrap() + 1 == v.len());
        // SAFETY: Upheld by caller.
        unsafe { Self::_from_vec_with_nul_unchecked(v) }
    }

    unsafe fn _from_vec_with_nul_unchecked(v: Vec<u8>) -> Self {
        Self { inner: v.into_boxed_slice() }
    }

    /// 尝试把 <code>[Vec]<[u8]></code> 转换成 [`CString`]。
    ///
    /// 这个方法会在程序运行时做检查，确保
    /// [`Vec`] 里只有一个 NUL 字节，而且它就是最后一个元素。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果有 NUL 字节但它不是最后一个元素，或者根本没有
    /// NUL 字节，就会返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 转换成功时，得到的结果与调用 [`CString::new`]
    /// 且不传入结尾 NUL 字节时相同。
    ///
    /// ```
    /// use std::ffi::CString;
    /// assert_eq!(
    ///     CString::from_vec_with_nul(b"abc\0".to_vec())
    ///         .expect("we provided bytes that has one NUL byte exactly at the end, so CString::from_vec_with_nul should not fail"),
    ///     c"abc".to_owned()
    /// );
    /// ```
    ///
    /// 格式不正确的 [`Vec`] 会产生一个错误。
    ///
    /// ```
    /// use std::ffi::{CString, FromVecWithNulError};
    /// // Interior nul byte
    /// let _: FromVecWithNulError = CString::from_vec_with_nul(b"a\0bc".to_vec()).unwrap_err();
    /// // No nul byte
    /// let _: FromVecWithNulError = CString::from_vec_with_nul(b"abc".to_vec()).unwrap_err();
    /// ```
    #[stable(feature = "cstring_from_vec_with_nul", since = "1.58.0")]
    pub fn from_vec_with_nul(v: Vec<u8>) -> Result<Self, FromVecWithNulError> {
        let nul_pos = memchr::memchr(0, &v);
        match nul_pos {
            Some(nul_pos) if nul_pos + 1 == v.len() => {
                // SAFETY: We know there is only one nul byte, at the end
                // of the vec.
                Ok(unsafe { Self::_from_vec_with_nul_unchecked(v) })
            }
            Some(nul_pos) => Err(FromVecWithNulError {
                error_kind: FromBytesWithNulErrorKind::InteriorNul(nul_pos),
                bytes: v,
            }),
            None => Err(FromVecWithNulError {
                error_kind: FromBytesWithNulErrorKind::NotNulTerminated,
                bytes: v,
            }),
        }
    }
}

// Turns this `CString` into an empty string to prevent
// memory-unsafe code from working by accident. Inline
// to prevent LLVM from optimizing it away in debug builds.
#[stable(feature = "cstring_drop", since = "1.13.0")]
impl Drop for CString {
    #[inline]
    fn drop(&mut self) {
        // SAFETY: Length is always at least one.
        unsafe {
            *self.inner.get_unchecked_mut(0) = 0;
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl ops::Deref for CString {
    type Target = CStr;

    #[inline]
    fn deref(&self) -> &CStr {
        self.as_c_str()
    }
}

/// 这项工作交给 [`CStr`] 对 [`fmt::Debug`] 的实现来完成，
/// 无效的 UTF-8 会显示成十六进制转义符（用十六进制数表示字节的写法）。
#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for CString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_c_str(), f)
    }
}

#[stable(feature = "cstring_into", since = "1.7.0")]
impl From<CString> for Vec<u8> {
    /// 把 [`CString`] 转换成 <code>[Vec]<[u8]></code>。
    ///
    /// 这个转换会消耗 [`CString`]（调用后不能再用原来的值），并去掉结尾的 NUL 终止符。
    #[inline]
    fn from(s: CString) -> Vec<u8> {
        s.into_bytes()
    }
}

#[stable(feature = "cstr_default", since = "1.10.0")]
impl Default for CString {
    /// 创建一个空的 `CString`。
    fn default() -> CString {
        let a: &CStr = Default::default();
        a.to_owned()
    }
}

#[stable(feature = "cstr_borrow", since = "1.3.0")]
impl Borrow<CStr> for CString {
    #[inline]
    fn borrow(&self) -> &CStr {
        self
    }
}

#[stable(feature = "cstring_from_cow_cstr", since = "1.28.0")]
impl<'a> From<Cow<'a, CStr>> for CString {
    /// 把 `Cow<'a, CStr>` 转换成 `CString`。如果内容是
    /// 借来的（可以使用，但不归自己管理），就先复制一份。
    #[inline]
    fn from(s: Cow<'a, CStr>) -> Self {
        s.into_owned()
    }
}

#[stable(feature = "box_from_c_str", since = "1.17.0")]
impl From<&CStr> for Box<CStr> {
    /// 把 `&CStr` 转换成 `Box<CStr>`，
    /// 做法是把内容复制到一个新分配的 [`Box`] 里。
    fn from(s: &CStr) -> Box<CStr> {
        Box::clone_from_ref(s)
    }
}

#[stable(feature = "box_from_mut_slice", since = "1.84.0")]
impl From<&mut CStr> for Box<CStr> {
    /// 把 `&mut CStr` 转换成 `Box<CStr>`，
    /// 做法是把内容复制到一个新分配的 [`Box`] 里。
    fn from(s: &mut CStr) -> Box<CStr> {
        Self::from(&*s)
    }
}

#[stable(feature = "box_from_cow", since = "1.45.0")]
impl From<Cow<'_, CStr>> for Box<CStr> {
    /// 把 `Cow<'a, CStr>` 转换成 `Box<CStr>`。如果内容是
    /// 借来的（可以使用，但不归自己管理），就先复制一份。
    #[inline]
    fn from(cow: Cow<'_, CStr>) -> Box<CStr> {
        match cow {
            Cow::Borrowed(s) => Box::from(s),
            Cow::Owned(s) => Box::from(s),
        }
    }
}

#[stable(feature = "c_string_from_box", since = "1.18.0")]
impl From<Box<CStr>> for CString {
    /// 把 <code>[Box]<[CStr]></code> 转换成 [`CString`]，既不复制，也不新分配内存。
    #[inline]
    fn from(s: Box<CStr>) -> CString {
        let raw = Box::into_raw(s) as *mut [u8];
        // SAFETY: Converting a *mut CStr -> *mut [u8] -> CString is valid.
        CString { inner: unsafe { Box::from_raw(raw) } }
    }
}

#[stable(feature = "cstring_from_vec_of_nonzerou8", since = "1.43.0")]
impl From<Vec<NonZero<u8>>> for CString {
    /// 把 <code>[Vec]<[NonZero]<[u8]>></code> 转换成 [`CString`]，
    /// 既不复制，也不检查里面有没有 NUL 字节。
    #[inline]
    fn from(v: Vec<NonZero<u8>>) -> CString {
        // Transmute `Vec<NonZero<u8>>` to `Vec<u8>`.
        let v: Vec<u8> = {
            let (ptr, len, cap): (*mut NonZero<u8>, _, _) = Vec::into_raw_parts(v);
            // SAFETY:
            //   - transmuting between `NonZero<u8>` and `u8` is sound;
            //   - `alloc::Layout<NonZero<u8>> == alloc::Layout<u8>`.
            unsafe { Vec::from_raw_parts(ptr.cast::<u8>(), len, cap) }
        };
        // SAFETY: `v` cannot contain nul bytes, given the type-level
        // invariant of `NonZero<u8>`.
        unsafe { Self::_from_vec_unchecked(v) }
    }
}

#[stable(feature = "c_string_from_str", since = "1.85.0")]
impl FromStr for CString {
    type Err = NulError;

    /// 把字符串 `s` 转换成 [`CString`]。
    ///
    /// 这个方法与 [`CString::new`] 等价。
    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

#[stable(feature = "c_string_from_str", since = "1.85.0")]
impl TryFrom<CString> for String {
    type Error = IntoStringError;

    /// 如果 [`CString`] 里是有效的 UTF-8 数据，就把它转换成 [`String`]。
    ///
    /// 这个方法与 [`CString::into_string`] 等价。
    #[inline]
    fn try_from(value: CString) -> Result<Self, Self::Error> {
        value.into_string()
    }
}

#[stable(feature = "more_box_slice_clone", since = "1.29.0")]
impl<A: Allocator + Clone> Clone for Box<CStr, A> {
    #[inline]
    fn clone(&self) -> Self {
        Box::clone_from_ref_in(&**self, Self::allocator(self).clone())
    }
}

#[stable(feature = "box_from_c_string", since = "1.20.0")]
impl From<CString> for Box<CStr> {
    /// 把 [`CString`] 转换成 <code>[Box]<[CStr]></code>，既不复制，也不新分配内存。
    #[inline]
    fn from(s: CString) -> Box<CStr> {
        s.into_boxed_c_str()
    }
}

#[stable(feature = "cow_from_cstr", since = "1.28.0")]
impl<'a> From<CString> for Cow<'a, CStr> {
    /// 把 [`CString`] 转换成自己拥有数据的 [`Cow`]，既不复制，也不新分配内存。
    #[inline]
    fn from(s: CString) -> Cow<'a, CStr> {
        Cow::Owned(s)
    }
}

#[stable(feature = "cow_from_cstr", since = "1.28.0")]
impl<'a> From<&'a CStr> for Cow<'a, CStr> {
    /// 把 [`CStr`] 转换成借用数据的 [`Cow`]，既不复制，也不新分配内存。
    #[inline]
    fn from(s: &'a CStr) -> Cow<'a, CStr> {
        Cow::Borrowed(s)
    }
}

#[stable(feature = "cow_from_cstr", since = "1.28.0")]
impl<'a> From<&'a CString> for Cow<'a, CStr> {
    /// 把 `&`[`CString`] 转换成借用数据的 [`Cow`]，既不复制，也不新分配内存。
    #[inline]
    fn from(s: &'a CString) -> Cow<'a, CStr> {
        Cow::Borrowed(s.as_c_str())
    }
}

#[cfg(target_has_atomic = "ptr")]
#[stable(feature = "shared_from_slice2", since = "1.24.0")]
impl From<CString> for Arc<CStr> {
    /// 把 [`CString`] 转换成 <code>[Arc]<[CStr]></code>，做法是把 [`CString`] 的
    /// 数据移到一个新的 [`Arc`] 缓冲区里。
    #[inline]
    fn from(s: CString) -> Arc<CStr> {
        let arc: Arc<[u8]> = Arc::from(s.into_inner());
        // SAFETY: Type conversion is valid.
        unsafe { Arc::from_raw(Arc::into_raw(arc) as *const CStr) }
    }
}

#[cfg(target_has_atomic = "ptr")]
#[stable(feature = "shared_from_slice2", since = "1.24.0")]
impl From<&CStr> for Arc<CStr> {
    /// 把 `&CStr` 转换成 `Arc<CStr>`，
    /// 做法是把内容复制到一个新分配的 [`Arc`] 里。
    #[inline]
    fn from(s: &CStr) -> Arc<CStr> {
        let arc: Arc<[u8]> = Arc::from(s.to_bytes_with_nul());
        // SAFETY: Type conversion is valid.
        unsafe { Arc::from_raw(Arc::into_raw(arc) as *const CStr) }
    }
}

#[cfg(target_has_atomic = "ptr")]
#[stable(feature = "shared_from_mut_slice", since = "1.84.0")]
impl From<&mut CStr> for Arc<CStr> {
    /// 把 `&mut CStr` 转换成 `Arc<CStr>`，
    /// 做法是把内容复制到一个新分配的 [`Arc`] 里。
    #[inline]
    fn from(s: &mut CStr) -> Arc<CStr> {
        Arc::from(&*s)
    }
}

#[stable(feature = "shared_from_slice2", since = "1.24.0")]
impl From<CString> for Rc<CStr> {
    /// 把 [`CString`] 转换成 <code>[Rc]<[CStr]></code>，做法是把 [`CString`] 的
    /// 数据移到一个新的 [`Rc`] 缓冲区里。
    #[inline]
    fn from(s: CString) -> Rc<CStr> {
        let rc: Rc<[u8]> = Rc::from(s.into_inner());
        // SAFETY: Type conversion is valid.
        unsafe { Rc::from_raw(Rc::into_raw(rc) as *const CStr) }
    }
}

#[stable(feature = "shared_from_slice2", since = "1.24.0")]
impl From<&CStr> for Rc<CStr> {
    /// 把 `&CStr` 转换成 `Rc<CStr>`，
    /// 做法是把内容复制到一个新分配的 [`Rc`] 里。
    #[inline]
    fn from(s: &CStr) -> Rc<CStr> {
        let rc: Rc<[u8]> = Rc::from(s.to_bytes_with_nul());
        // SAFETY: Type conversion is valid.
        unsafe { Rc::from_raw(Rc::into_raw(rc) as *const CStr) }
    }
}

#[stable(feature = "shared_from_mut_slice", since = "1.84.0")]
impl From<&mut CStr> for Rc<CStr> {
    /// 把 `&mut CStr` 转换成 `Rc<CStr>`，
    /// 做法是把内容复制到一个新分配的 [`Rc`] 里。
    #[inline]
    fn from(s: &mut CStr) -> Rc<CStr> {
        Rc::from(&*s)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "more_rc_default_impls", since = "1.80.0")]
impl Default for Rc<CStr> {
    /// 在 Rc 里创建一个空的 CStr
    ///
    /// 它可能会与同一线程（程序里独立运行的一条执行流程）上的其他 Rc 共用一块已分配的内存，也可能不共用。
    #[inline]
    fn default() -> Self {
        Rc::from(c"")
    }
}

#[stable(feature = "default_box_extra", since = "1.17.0")]
impl Default for Box<CStr> {
    fn default() -> Box<CStr> {
        Box::from(c"")
    }
}

impl NulError {
    /// 返回切片中那个 NUL 字节的位置，正是它导致
    /// [`CString::new`] 失败。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::CString;
    ///
    /// let nul_error = CString::new("foo\0bar").unwrap_err();
    /// assert_eq!(nul_error.nul_position(), 3);
    ///
    /// let nul_error = CString::new("foo bar\0").unwrap_err();
    /// assert_eq!(nul_error.nul_position(), 7);
    /// ```
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn nul_position(&self) -> usize {
        self.0
    }

    /// 消耗这个错误（调用后不能再用原来的值），并返回底层那个字节向量，正是它
    /// 当初导致了这个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::CString;
    ///
    /// let nul_error = CString::new("foo\0bar").unwrap_err();
    /// assert_eq!(nul_error.into_vec(), b"foo\0bar");
    /// ```
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn into_vec(self) -> Vec<u8> {
        self.1
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for NulError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "nul byte found in provided data at position: {}", self.0)
    }
}

#[stable(feature = "cstring_from_vec_with_nul", since = "1.58.0")]
impl fmt::Display for FromVecWithNulError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.error_kind {
            FromBytesWithNulErrorKind::InteriorNul(pos) => {
                write!(f, "data provided contains an interior nul byte at pos {pos}")
            }
            FromBytesWithNulErrorKind::NotNulTerminated => {
                write!(f, "data provided is not nul terminated")
            }
        }
    }
}

impl IntoStringError {
    /// 消耗这个错误（调用后不能再用原来的值），并返回原来的 [`CString`]，这个错误就是由它
    /// 产生的。
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "cstring_into", since = "1.7.0")]
    pub fn into_cstring(self) -> CString {
        self.inner
    }

    /// 取出导致这个错误的那个底层 UTF-8 错误。
    #[must_use]
    #[stable(feature = "cstring_into", since = "1.7.0")]
    pub fn utf8_error(&self) -> Utf8Error {
        self.error
    }
}

#[stable(feature = "cstring_into", since = "1.7.0")]
impl fmt::Display for IntoStringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        "C string contained non-utf8 bytes".fmt(f)
    }
}

#[stable(feature = "cstr_borrow", since = "1.3.0")]
impl ToOwned for CStr {
    type Owned = CString;

    fn to_owned(&self) -> CString {
        CString { inner: self.to_bytes_with_nul().into() }
    }

    fn clone_into(&self, target: &mut CString) {
        let src = self.to_bytes_with_nul();
        // If the lengths match, we can reuse the existing allocation without any overhead.
        if target.inner.len() == src.len() {
            target.inner.copy_from_slice(src);
        } else {
            // Reuse the existing allocation's capacity by converting to a Vec.
            // We temporarily replace `target` with a valid dummy to remain panic-safe.
            let mut b = mem::replace(&mut target.inner, Box::new([0])).into_vec();
            self.to_bytes_with_nul().clone_into(&mut b);
            target.inner = b.into_boxed_slice();
        }
    }
}

#[stable(feature = "cstring_asref", since = "1.7.0")]
impl From<&CStr> for CString {
    /// 把 <code>&[CStr]</code> 转换成 [`CString`]，
    /// 做法是把内容复制到一块新分配的内存里。
    fn from(s: &CStr) -> CString {
        s.to_owned()
    }
}

#[stable(feature = "c_string_eq_c_str", since = "1.90.0")]
impl PartialEq<CStr> for CString {
    #[inline]
    fn eq(&self, other: &CStr) -> bool {
        **self == *other
    }

    #[inline]
    fn ne(&self, other: &CStr) -> bool {
        **self != *other
    }
}

#[stable(feature = "c_string_eq_c_str", since = "1.90.0")]
impl PartialEq<&CStr> for CString {
    #[inline]
    fn eq(&self, other: &&CStr) -> bool {
        **self == **other
    }

    #[inline]
    fn ne(&self, other: &&CStr) -> bool {
        **self != **other
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "c_string_eq_c_str", since = "1.90.0")]
impl PartialEq<Cow<'_, CStr>> for CString {
    #[inline]
    fn eq(&self, other: &Cow<'_, CStr>) -> bool {
        **self == **other
    }

    #[inline]
    fn ne(&self, other: &Cow<'_, CStr>) -> bool {
        **self != **other
    }
}

#[stable(feature = "cstring_asref", since = "1.7.0")]
impl ops::Index<ops::RangeFull> for CString {
    type Output = CStr;

    #[inline]
    fn index(&self, _index: ops::RangeFull) -> &CStr {
        self
    }
}

#[stable(feature = "cstring_asref", since = "1.7.0")]
impl AsRef<CStr> for CString {
    #[inline]
    fn as_ref(&self) -> &CStr {
        self
    }
}

impl CStr {
    /// 把 `CStr` 转换成 <code>[Cow]<[str]></code>。
    ///
    /// 如果 `CStr` 的内容是有效的 UTF-8 数据，这个
    /// 函数会返回 <code>[Cow]::[Borrowed]\(&[str])</code>，
    /// 里面是对应的 <code>&[str]</code> 切片。否则，它会
    /// 把所有无效的 UTF-8 序列替换成
    /// [`U+FFFD REPLACEMENT CHARACTER`][U+FFFD]（替换字符），并返回一个
    /// <code>[Cow]::[Owned]\([String])</code>，里面是替换后的结果。
    ///
    /// [str]: prim@str "str"
    /// [Borrowed]: Cow::Borrowed
    /// [Owned]: Cow::Owned
    /// [U+FFFD]: char::REPLACEMENT_CHARACTER
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 对包含有效 UTF-8 的 `CStr` 调用 `to_string_lossy`。字符串字面量
    /// （代码里直接写出的那串文字）前面的 `c` 表示这是一个 `CStr`。
    ///
    /// ```
    /// use std::borrow::Cow;
    ///
    /// assert_eq!(c"Hello World".to_string_lossy(), Cow::Borrowed("Hello World"));
    /// ```
    ///
    /// 对包含无效 UTF-8 的 `CStr` 调用 `to_string_lossy`：
    ///
    /// ```
    /// use std::borrow::Cow;
    ///
    /// assert_eq!(
    ///     c"Hello \xF0\x90\x80World".to_string_lossy(),
    ///     Cow::Owned(String::from("Hello �World")) as Cow<'_, str>
    /// );
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "cstr_to_str", since = "1.4.0")]
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        String::from_utf8_lossy(self.to_bytes())
    }

    /// 把 <code>[Box]<[CStr]></code> 转换成 [`CString`]，既不复制，也不新分配内存。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::{CStr, CString};
    ///
    /// let boxed: Box<CStr> = Box::from(c"foo");
    /// let c_string: CString = c"foo".to_owned();
    ///
    /// assert_eq!(boxed.into_c_string(), c_string);
    /// ```
    #[rustc_allow_incoherent_impl]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "into_boxed_c_str", since = "1.20.0")]
    pub fn into_c_string(self: Box<Self>) -> CString {
        CString::from(self)
    }
}

#[stable(feature = "c_string_eq_c_str", since = "1.90.0")]
impl PartialEq<CString> for CStr {
    #[inline]
    fn eq(&self, other: &CString) -> bool {
        *self == **other
    }

    #[inline]
    fn ne(&self, other: &CString) -> bool {
        *self != **other
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "c_string_eq_c_str", since = "1.90.0")]
impl PartialEq<Cow<'_, Self>> for CStr {
    #[inline]
    fn eq(&self, other: &Cow<'_, Self>) -> bool {
        *self == **other
    }

    #[inline]
    fn ne(&self, other: &Cow<'_, Self>) -> bool {
        *self != **other
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "c_string_eq_c_str", since = "1.90.0")]
impl PartialEq<CStr> for Cow<'_, CStr> {
    #[inline]
    fn eq(&self, other: &CStr) -> bool {
        **self == *other
    }

    #[inline]
    fn ne(&self, other: &CStr) -> bool {
        **self != *other
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "c_string_eq_c_str", since = "1.90.0")]
impl PartialEq<&CStr> for Cow<'_, CStr> {
    #[inline]
    fn eq(&self, other: &&CStr) -> bool {
        **self == **other
    }

    #[inline]
    fn ne(&self, other: &&CStr) -> bool {
        **self != **other
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "c_string_eq_c_str", since = "1.90.0")]
impl PartialEq<CString> for Cow<'_, CStr> {
    #[inline]
    fn eq(&self, other: &CString) -> bool {
        **self == **other
    }

    #[inline]
    fn ne(&self, other: &CString) -> bool {
        **self != **other
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl core::error::Error for NulError {}

#[stable(feature = "cstring_from_vec_with_nul", since = "1.58.0")]
impl core::error::Error for FromVecWithNulError {}

#[stable(feature = "cstring_into", since = "1.7.0")]
impl core::error::Error for IntoStringError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        Some(&self.error)
    }
}
