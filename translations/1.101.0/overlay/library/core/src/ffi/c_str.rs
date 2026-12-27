//! [`CStr`] 以及与它相关的类型。

use crate::cmp::Ordering;
use crate::error::Error;
use crate::ffi::c_char;
use crate::intrinsics::const_eval_select;
use crate::iter::FusedIterator;
use crate::marker::PhantomData;
use crate::num::niche_types::UsizeNoHighBitMinusOne;
use crate::ptr::NonNull;
use crate::slice::memchr;
use crate::{fmt, ops, range, slice, str};

// FIXME: because this is doc(inline)d, we *have* to use intra-doc links because the actual link
//   depends on where the item is being documented. however, since this is libcore, we can't
//   actually reference libstd or liballoc in intra-doc links. so, the best we can do is remove the
//   links to `CString` and `String` for now until a solution is developed

/// C 字符串的一种动态大小（大小在编译时不确定）的视图。
///
/// `&CStr` 类型表示一个引用，指向借来的、以 NUL 结尾的
/// 字节数组。它可以通过 <code>&[[u8]]</code> 安全地构造，
/// 也可以不安全地从一个裸指针 `*const c_char` 构造。它还可以写成
/// `c"Hello world"` 这样的字面量。
///
/// 之后，`&CStr` 可以经过 UTF-8 校验转换成 Rust 的 <code>&[str]</code>，
/// 也可以转换成拥有所有权的 `CString`。
///
/// `&CStr` 与 `CString` 的关系，就像 <code>&[str]</code> 与 `String` 的关系：每一对里，前者
/// 是借来的引用；后者是拥有所有权的
/// 字符串。
///
/// 注意，这个结构体**没有**保证的内存布局（即便有 `repr(transparent)` 也
/// 一样），所以不应该把它放进 FFI（Rust 与 C 等其他语言互相调用的接口）函数的签名里。
/// 作为替代，FFI 函数的安全包装可以借助 [`CStr::as_ptr`] 和不安全的
/// [`CStr::from_ptr`] 构造函数，向其他使用者提供一个安全的接口。
///
/// # <a id="examples"></a>示例
///
/// 查看一个来自外部代码的 C 字符串：
///
/// ```
/// use std::ffi::CStr;
/// use std::os::raw::c_char;
///
/// # /* Extern functions are awkward in doc comments - fake it instead
/// extern "C" { fn my_string() -> *const c_char; }
/// # */ unsafe extern "C" fn my_string() -> *const c_char { c"hello".as_ptr() }
///
/// unsafe {
///     let slice = CStr::from_ptr(my_string());
///     println!("string buffer size without nul terminator: {}", slice.to_bytes().len());
/// }
/// ```
///
/// 传递一个源自 Rust 的 C 字符串：
///
/// ```
/// use std::ffi::CStr;
/// use std::os::raw::c_char;
///
/// fn work(data: &CStr) {
///     unsafe extern "C" fn work_with(s: *const c_char) {}
///     unsafe { work_with(data.as_ptr()) }
/// }
///
/// let s = c"Hello world!";
/// work(&s);
/// ```
///
/// 把一个来自外部的 C 字符串转换成 Rust 的 `String`：
///
/// ```
/// use std::ffi::CStr;
/// use std::os::raw::c_char;
///
/// # /* Extern functions are awkward in doc comments - fake it instead
/// extern "C" { fn my_string() -> *const c_char; }
/// # */ unsafe extern "C" fn my_string() -> *const c_char { c"hello".as_ptr() }
///
/// fn my_string_safe() -> String {
///     let cstr = unsafe { CStr::from_ptr(my_string()) };
///     // Get a copy-on-write Cow<'_, str>, then extract the
///     // allocated String (or allocate a fresh one if needed).
///     cstr.to_string_lossy().into_owned()
/// }
///
/// println!("string: {}", my_string_safe());
/// ```
///
/// [str]: prim@str "str"
#[derive(Hash)]
#[derive_const(PartialEq, Eq)]
#[stable(feature = "core_c_str", since = "1.64.0")]
#[rustc_diagnostic_item = "cstr_type"]
#[rustc_has_incoherent_inherent_impls]
#[lang = "CStr"]
// `fn from` in `impl From<&CStr> for Box<CStr>` current implementation relies
// on `CStr` being layout-compatible with `[u8]`.
// However, `CStr` layout is considered an implementation detail and must not be relied upon. We
// want `repr(transparent)` but we don't want it to show up in rustdoc, so we hide it under
// `cfg(doc)`. This is an ad-hoc implementation of attribute privacy.
#[repr(transparent)]
pub struct CStr {
    // FIXME: this should not be represented with a DST slice but rather with
    //        just a raw `c_char` along with some form of marker to make
    //        this an unsized type. Essentially `sizeof(&CStr)` should be the
    //        same as `sizeof(&c_char)` but `CStr` should be an unsized type.
    inner: [c_char],
}

/// 一种错误，表示 NUL 字节不在预期的位置上。
///
/// 用来创建 [`CStr`] 的切片必须恰好有一个 NUL 字节，
/// 而且它必须在末尾。
///
/// 这个错误由 [`CStr::from_bytes_with_nul`] 方法创建。
/// 更多信息请看它的文档。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::ffi::{CStr, FromBytesWithNulError};
///
/// let _: FromBytesWithNulError = CStr::from_bytes_with_nul(b"f\0oo").unwrap_err();
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[stable(feature = "core_c_str", since = "1.64.0")]
pub enum FromBytesWithNulError {
    /// 提供的数据在 `position` 位置有一个中间 NUL 字节。
    InteriorNul {
        /// 中间那个 NUL 字节的位置。
        position: usize,
    },
    /// 提供的数据没有以 NUL 结尾。
    NotNulTerminated,
}

#[stable(feature = "frombyteswithnulerror_impls", since = "1.17.0")]
impl fmt::Display for FromBytesWithNulError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InteriorNul { position } => {
                write!(f, "data provided contains an interior nul byte at byte position {position}")
            }
            Self::NotNulTerminated => write!(f, "data provided is not nul terminated"),
        }
    }
}

#[stable(feature = "frombyteswithnulerror_impls", since = "1.17.0")]
impl Error for FromBytesWithNulError {}

/// 一种错误，表示没有 NUL 字节。
///
/// 用来创建 [`CStr`] 的切片必须在切片的某个位置
/// 含有一个 NUL 字节。
///
/// 这个错误由 [`CStr::from_bytes_until_nul`] 方法创建。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[stable(feature = "cstr_from_bytes_until_nul", since = "1.69.0")]
pub struct FromBytesUntilNulError(());

#[stable(feature = "cstr_from_bytes_until_nul", since = "1.69.0")]
impl fmt::Display for FromBytesUntilNulError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "data provided does not contain a nul")
    }
}

/// 把底层的字节当作普通字符串显示，其中无效的 UTF-8
/// 会显示成十六进制转义符（用十六进制数表示字节的写法）。
#[stable(feature = "cstr_debug", since = "1.3.0")]
impl fmt::Debug for CStr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(crate::byte_str::ByteStr::from_bytes(self.to_bytes()), f)
    }
}

#[stable(feature = "cstr_default", since = "1.10.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
const impl Default for &CStr {
    #[inline]
    fn default() -> Self {
        c""
    }
}

impl CStr {
    /// 把一个原始 C 字符串包装进安全的 C 字符串包装类型。
    ///
    /// 这个函数会用 `CStr` 包装类型把传入的 `ptr` 包起来，这样
    /// 就可以查看并非自己拥有的 C 字符串，并和它们交互。带结尾符的缓冲区在内存中的总
    /// 大小必须小于 [`isize::MAX`] **字节**
    /// （这是 [`slice::from_raw_parts`] 带来的限制）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * `ptr` 指向的内存必须在字符串的
    ///   末尾含有一个有效的 NUL 终止符。
    ///
    /// * `ptr` 必须对读取[有效][valid]，范围是直到 NUL 终止符（包括终止符）为止的字节。
    ///   具体来说，这意味着：
    ///
    ///     * 这个 `CStr` 占用的整段内存必须在同一次分配（同一次申请得到的内存）之内！
    ///     * 即使 C 字符串长度为零，`ptr` 也必须不是空指针。
    ///
    /// * 返回的 `CStr` 所引用的内存，在
    ///   生命周期 `'a`（值能存活多久）的整个期间都不能被修改。
    ///
    /// * NUL 终止符与 `ptr` 的距离必须在 `isize::MAX` 以内
    ///
    /// > **注意**：这个操作本意是一次零开销的类型转换，但
    /// > 目前的实现会先算出
    /// > 字符串的长度。这一点并不保证以后一直如此。
    ///
    /// # <a id="caveat"></a>注意事项
    ///
    /// 返回的切片的生命周期是从它的用法推断出来的。为了防止不小心用错，
    /// 建议把这个生命周期绑定到在当前上下文中安全的那个来源生命周期上，
    /// 比如写一个辅助函数，让它以某个宿主值的生命周期作为切片的生命周期，
    /// 或者显式地标注出来。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::{c_char, CStr};
    ///
    /// fn my_string() -> *const c_char {
    ///     c"hello".as_ptr()
    /// }
    ///
    /// unsafe {
    ///     let slice = CStr::from_ptr(my_string());
    ///     assert_eq!(slice.to_str().unwrap(), "hello");
    /// }
    /// ```
    ///
    /// ```
    /// use std::ffi::{c_char, CStr};
    ///
    /// const HELLO_PTR: *const c_char = {
    ///     const BYTES: &[u8] = b"Hello, world!\0";
    ///     BYTES.as_ptr().cast()
    /// };
    /// const HELLO: &CStr = unsafe { CStr::from_ptr(HELLO_PTR) };
    ///
    /// assert_eq!(c"Hello, world!", HELLO);
    /// ```
    ///
    /// [valid]: core::ptr#safety
    #[inline] // inline is necessary for codegen to see strlen.
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_cstr_from_ptr", since = "1.81.0")]
    pub const unsafe fn from_ptr<'a>(ptr: *const c_char) -> &'a CStr {
        // SAFETY: The caller has provided a pointer that points to a valid C
        // string with a NUL terminator less than `isize::MAX` from `ptr`.
        let len = unsafe { strlen(ptr) };

        // SAFETY: The caller has provided a valid pointer with length less than
        // `isize::MAX`, so `from_raw_parts` is safe. The content remains valid
        // and doesn't change for the lifetime of the returned `CStr`. This
        // means the call to `from_bytes_with_nul_unchecked` is correct.
        //
        // The cast from c_char to u8 is ok because a c_char is always one byte.
        unsafe {
            Self::from_bytes_with_nul_unchecked(slice::from_raw_parts(
                ptr.cast(),
                len.as_inner() + 1,
            ))
        }
    }

    /// 用一个可以含有任意数量 NUL 的字节切片创建一个 C 字符串包装类型。
    ///
    /// 这个方法可以从任何字节切片创建 `CStr`，只要切片
    /// 至少含有一个 NUL 字节。与 [`CStr::from_bytes_with_nul`] 不同，调用方
    /// 不需要知道 NUL 字节在哪里。
    ///
    /// 如果第一个字节就是 NUL 字符，这个方法会返回一个
    /// 空的 `CStr`。如果有多个 NUL 字符，`CStr` 会在
    /// 第一个 NUL 处结束。
    ///
    /// 如果切片只在末尾有一个 NUL 字节，这个方法就
    /// 等价于 [`CStr::from_bytes_with_nul`]。
    ///
    /// # <a id="examples"></a>示例
    /// ```
    /// use std::ffi::CStr;
    ///
    /// let mut buffer = [0u8; 16];
    /// unsafe {
    ///     // Here we might call an unsafe C function that writes a string
    ///     // into the buffer.
    ///     let buf_ptr = buffer.as_mut_ptr();
    ///     buf_ptr.write_bytes(b'A', 8);
    /// }
    /// // Attempt to extract a C nul-terminated string from the buffer.
    /// let c_str = CStr::from_bytes_until_nul(&buffer[..]).unwrap();
    /// assert_eq!(c_str.to_str().unwrap(), "AAAAAAAA");
    /// ```
    ///
    #[stable(feature = "cstr_from_bytes_until_nul", since = "1.69.0")]
    #[rustc_const_stable(feature = "cstr_from_bytes_until_nul", since = "1.69.0")]
    pub const fn from_bytes_until_nul(bytes: &[u8]) -> Result<&CStr, FromBytesUntilNulError> {
        let nul_pos = memchr::memchr(0, bytes);
        match nul_pos {
            Some(nul_pos) => {
                // FIXME(const-hack) replace with range index
                // SAFETY: nul_pos + 1 <= bytes.len()
                let subslice = unsafe { crate::slice::from_raw_parts(bytes.as_ptr(), nul_pos + 1) };
                // SAFETY: We know there is a nul byte at nul_pos, so this slice
                // (ending at the nul byte) is a well-formed C string.
                Ok(unsafe { CStr::from_bytes_with_nul_unchecked(subslice) })
            }
            None => Err(FromBytesUntilNulError(())),
        }
    }

    /// 用一个恰好带有一个 NUL
    /// 终止符的字节切片创建一个 C 字符串包装类型。
    ///
    /// 这个函数会把传入的 `bytes` 转成 `CStr`
    /// 包装类型，转换之前会先确认这个字节切片以 NUL 结尾，
    /// 并且中间没有任何 NUL 字节。
    ///
    /// 如果 NUL 字节可能不在末尾，
    /// 可以改用 [`CStr::from_bytes_until_nul`]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::CStr;
    ///
    /// let cstr = CStr::from_bytes_with_nul(b"hello\0");
    /// assert_eq!(cstr, Ok(c"hello"));
    /// ```
    ///
    /// 如果末尾没有 NUL 终止符（表示字符串结束的零字节），创建 `CStr` 就会报错：
    ///
    /// ```
    /// use std::ffi::{CStr, FromBytesWithNulError};
    ///
    /// let cstr = CStr::from_bytes_with_nul(b"hello");
    /// assert_eq!(cstr, Err(FromBytesWithNulError::NotNulTerminated));
    /// ```
    ///
    /// 如果中间有 NUL 字节，创建 `CStr` 也会报错：
    ///
    /// ```
    /// use std::ffi::{CStr, FromBytesWithNulError};
    ///
    /// let cstr = CStr::from_bytes_with_nul(b"he\0llo\0");
    /// assert_eq!(cstr, Err(FromBytesWithNulError::InteriorNul { position: 2 }));
    /// ```
    #[stable(feature = "cstr_from_bytes", since = "1.10.0")]
    #[rustc_const_stable(feature = "const_cstr_methods", since = "1.72.0")]
    pub const fn from_bytes_with_nul(bytes: &[u8]) -> Result<&Self, FromBytesWithNulError> {
        let nul_pos = memchr::memchr(0, bytes);
        match nul_pos {
            Some(nul_pos) if nul_pos + 1 == bytes.len() => {
                // SAFETY: We know there is only one nul byte, at the end
                // of the byte slice.
                Ok(unsafe { Self::from_bytes_with_nul_unchecked(bytes) })
            }
            Some(position) => Err(FromBytesWithNulError::InteriorNul { position }),
            None => Err(FromBytesWithNulError::NotNulTerminated),
        }
    }

    /// 以不安全的方式，把字节切片（一段连续字节的视图）包装成 C 字符串。
    ///
    /// 这个函数会直接把传入的 `bytes` 转成 `CStr` 包装类型，
    /// 不检查数据是否符合要求。
    ///
    /// # <a id="safety"></a>安全要求
    /// 传入的切片**必须**以 NUL 结尾，中间
    /// 不能有 NUL 字节。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::ffi::CStr;
    ///
    /// let bytes = b"Hello world!\0";
    ///
    /// let cstr = unsafe { CStr::from_bytes_with_nul_unchecked(bytes) };
    /// assert_eq!(cstr.to_bytes_with_nul(), bytes);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "cstr_from_bytes", since = "1.10.0")]
    #[rustc_const_stable(feature = "const_cstr_unchecked", since = "1.59.0")]
    #[rustc_allow_const_fn_unstable(const_eval_select)]
    pub const unsafe fn from_bytes_with_nul_unchecked(bytes: &[u8]) -> &CStr {
        const_eval_select!(
            @capture { bytes: &[u8] } -> &CStr:
            if const {
                // Saturating so that an empty slice panics in the assert with a good
                // message, not here due to underflow.
                let mut i = bytes.len().saturating_sub(1);
                assert!(!bytes.is_empty() && bytes[i] == 0, "input was not nul-terminated");

                // Ending nul byte exists, skip to the rest.
                while i != 0 {
                    i -= 1;
                    let byte = bytes[i];
                    assert!(byte != 0, "input contained interior nul");
                }

                // SAFETY: See runtime cast comment below.
                unsafe { &*(bytes as *const [u8] as *const CStr) }
            } else {
                // Chance at catching some UB at runtime with debug builds.
                debug_assert!(!bytes.is_empty() && bytes[bytes.len() - 1] == 0);

                // SAFETY: Casting to CStr is safe because its internal representation
                // is a [u8] too (safe only inside std).
                // Dereferencing the obtained pointer is safe because it comes from a
                // reference. Making a reference is then safe because its lifetime
                // is bound by the lifetime of the given `bytes`.
                unsafe { &*(bytes as *const [u8] as *const CStr) }
            }
        )
    }

    /// 返回这个 C 字符串内部的指针（记录内存地址的值）。
    ///
    /// 只要 `self` 仍然有效，返回的指针就有效。它指向
    /// 一块连续的内存。这块内存以一个值为 0 的字节
    /// 标记字符串的结尾。
    ///
    /// 返回的指针类型是
    /// [`*const c_char`][crate::ffi::c_char]。它是
    /// `*const i8` 还是 `*const u8` 的别名，取决于平台。
    ///
    /// **警告**
    ///
    /// 返回的指针只能用来读取。通过它写入（包括把它交给
    /// 会写入该地址的 C 代码）会导致未定义行为（程序结果无法保证）。
    ///
    /// 你必须确保这块内存不会被
    /// 过早释放。例如，下面的代码在
    /// `unsafe` 块内使用 `ptr` 时会导致未定义行为：
    ///
    /// ```no_run
    /// # #![expect(dangling_pointers_from_temporaries)]
    /// use std::ffi::{CStr, CString};
    ///
    /// // 💀 The meaning of this entire program is undefined,
    /// // 💀 and nothing about its behavior is guaranteed,
    /// // 💀 not even that its behavior resembles the code as written,
    /// // 💀 just because it contains a single instance of undefined behavior!
    ///
    /// // 🚨 creates a dangling pointer to a temporary `CString`
    /// // 🚨 that is deallocated at the end of the statement
    /// let ptr = CString::new("Hi!".to_uppercase()).unwrap().as_ptr();
    ///
    /// // without undefined behavior, you would expect that `ptr` equals:
    /// dbg!(CStr::from_bytes_with_nul(b"HI!\0").unwrap());
    ///
    /// // 🙏 Possibly the program behaved as expected so far,
    /// // 🙏 and this just shows `ptr` is now garbage..., but
    /// // 💀 this violates `CStr::from_ptr`'s safety contract
    /// // 💀 leading to a dereference of a dangling pointer,
    /// // 💀 which is immediate undefined behavior.
    /// // 💀 *BOOM*, you're dead, your entire program has no meaning.
    /// dbg!(unsafe { CStr::from_ptr(ptr) });
    /// ```
    ///
    /// 这是因为 `as_ptr` 返回的指针不携带任何
    /// 生命周期信息（它能用多久）。而 `CString` 会在
    /// 包含它的表达式一求值完就被释放。
    /// 要解决这个问题，请把 `CString` 存到一个局部变量中：
    ///
    /// ```
    /// use std::ffi::{CStr, CString};
    ///
    /// let c_str = CString::new("Hi!".to_uppercase()).unwrap();
    /// let ptr = c_str.as_ptr();
    ///
    /// assert_eq!(unsafe { CStr::from_ptr(ptr) }, c"HI!");
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_str_as_ptr", since = "1.32.0")]
    #[lint::as_ptr]
    #[lint::never_returns_null_ptr]
    pub const fn as_ptr(&self) -> *const c_char {
        self.inner.as_ptr()
    }

    /// 如果有需要，将来也可以把这个接口公开。
    #[inline]
    #[must_use]
    const fn as_non_null_ptr(&self) -> NonNull<c_char> {
        // FIXME(const_trait_impl) replace with `NonNull::from`
        // SAFETY: a reference is never null
        unsafe { NonNull::new_unchecked(&self.inner as *const [c_char] as *mut [c_char]) }
            .as_non_null_ptr()
    }

    /// 返回 `self` 的长度。与 C 的 `strlen` 一样，不计入末尾的 NUL 终止符。
    ///
    /// > **注意**：目前此方法只做一次常数时间（耗时不随数据大小变化）的
    /// > 类型转换。不过将来计划改为：
    /// > 每次调用这个方法时都计算长度。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(c"foo".count_bytes(), 3);
    /// assert_eq!(c"".count_bytes(), 0);
    /// ```
    #[inline]
    #[must_use]
    #[doc(alias("len", "strlen"))]
    #[stable(feature = "cstr_count_bytes", since = "1.79.0")]
    #[rustc_const_stable(feature = "const_cstr_from_ptr", since = "1.81.0")]
    pub const fn count_bytes(&self) -> usize {
        // SAFETY: This length includes the nul-terminator, so it's at least one.
        unsafe { self.inner.len().unchecked_sub(1) }
    }

    /// 如果 `self.to_bytes()` 的长度为 0，就返回 `true`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert!(!c"foo".is_empty());
    /// assert!(c"".is_empty());
    /// ```
    #[inline]
    #[stable(feature = "cstr_is_empty", since = "1.71.0")]
    #[rustc_const_stable(feature = "cstr_is_empty", since = "1.71.0")]
    pub const fn is_empty(&self) -> bool {
        // SAFETY: We know there is at least one byte; for empty strings it
        // is the NUL terminator.
        // FIXME(const-hack): use get_unchecked
        unsafe { *self.inner.as_ptr() == 0 }
    }

    /// 把这个 C 字符串转换成字节切片（一段连续字节的视图）。
    ///
    /// 返回的切片**不包含**这个 C 字符串
    /// 末尾的 NUL 终止符（表示结束的零字节）。
    ///
    /// > **注意**：目前此方法只做一次常数时间（耗时不随数据大小变化）的
    /// > 类型转换。不过将来计划改为：
    /// > 每次调用这个方法时都计算长度。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(c"foo".to_bytes(), b"foo");
    /// ```
    #[inline]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_cstr_methods", since = "1.72.0")]
    pub const fn to_bytes(&self) -> &[u8] {
        let bytes = self.to_bytes_with_nul();
        // FIXME(const-hack) replace with range index
        // SAFETY: to_bytes_with_nul returns slice with length at least 1
        unsafe { slice::from_raw_parts(bytes.as_ptr(), bytes.len() - 1) }
    }

    /// 把这个 C 字符串转换成字节切片，包含末尾值为 0 的字节。
    ///
    /// 这个函数与 [`CStr::to_bytes`] 一样，只是
    /// 它会保留末尾的 NUL 终止符，而不是去掉它。
    ///
    /// > **注意**：目前这个方法只做一次零开销的类型转换。不过，
    /// > 将来计划改为：
    /// > 每次调用这个方法时都计算长度。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(c"foo".to_bytes_with_nul(), b"foo\0");
    /// ```
    #[inline]
    #[must_use = "this returns the result of the operation, \
                  without modifying the original"]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_cstr_methods", since = "1.72.0")]
    pub const fn to_bytes_with_nul(&self) -> &[u8] {
        // SAFETY: Transmuting a slice of `c_char`s to a slice of `u8`s
        // is safe on all supported targets.
        let bytes = unsafe { &*((&raw const self.inner) as *const [u8]) };

        // SAFETY: A valid `CStr` always contains at least its trailing nul byte.
        unsafe { crate::hint::assert_unchecked(!bytes.is_empty()) };

        bytes
    }

    /// 依次读取这个 C 字符串里的字节。
    ///
    /// 返回的迭代器（逐项读取数据的工具）**不会**产出这个 C 字符串末尾的
    /// NUL 终止符。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(cstr_bytes)]
    ///
    /// assert!(c"foo".bytes().eq(*b"foo"));
    /// ```
    #[inline]
    #[unstable(feature = "cstr_bytes", issue = "112115")]
    pub fn bytes(&self) -> Bytes<'_> {
        Bytes::new(self)
    }

    /// 如果 `CStr` 包含有效的 UTF-8（一种文本编码），就得到一个 <code>&[str]</code> 切片。
    ///
    /// 如果 `CStr` 的内容是有效的 UTF-8 数据，
    /// 这个函数就会返回对应的 <code>&[str]</code> 切片。否则，
    /// 它会返回错误，并指出 UTF-8 检查在哪里失败。
    ///
    /// [str]: prim@str "str"
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(c"foo".to_str(), Ok("foo"));
    /// ```
    #[stable(feature = "cstr_to_str", since = "1.4.0")]
    #[rustc_const_stable(feature = "const_cstr_methods", since = "1.72.0")]
    pub const fn to_str(&self) -> Result<&str, str::Utf8Error> {
        // N.B., when `CStr` is changed to perform the length check in `.to_bytes()`
        // instead of in `from_ptr()`, it may be worth considering if this should
        // be rewritten to do the UTF-8 check inline with the length calculation
        // instead of doing it afterwards.
        str::from_utf8(self.to_bytes())
    }

    /// 返回一个实现了 [`Display`] 的对象，即使 [`CStr`] 中可能含有
    /// 非 Unicode 数据，也能安全地把它打印出来。Unicode 规定了如何给字符编号。
    ///
    /// 效果就像先把 `self` 有损转换成 `str`（不保留所有原始信息），把无效的 UTF-8
    /// 显示成 Unicode 替换字符：�。
    ///
    /// [`Display`]: fmt::Display
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let cstr = c"Hello, world!";
    /// println!("{}", cstr.display());
    /// ```
    #[stable(feature = "cstr_display", since = "1.101.0")]
    #[must_use = "this does not display the `CStr`; \
                  it returns an object that can be displayed"]
    #[inline]
    pub fn display(&self) -> Display<'_> {
        Display { c_str: self }
    }

    /// 以字符串切片 `&CStr` 的形式返回同一个字符串。
    ///
    /// 直接对 `&CStr` 调用这个方法没有必要，但
    /// 它能把其他类似字符串的类型解引用（沿引用取值）成字符串切片，
    /// 例如对 `Box<CStr>` 或 `Arc<CStr>` 的引用。
    #[inline]
    #[unstable(feature = "str_as_str", issue = "130366")]
    pub const fn as_c_str(&self) -> &CStr {
        self
    }
}

#[stable(feature = "c_string_eq_c_str", since = "1.90.0")]
impl PartialEq<&Self> for CStr {
    #[inline]
    fn eq(&self, other: &&Self) -> bool {
        *self == **other
    }

    #[inline]
    fn ne(&self, other: &&Self) -> bool {
        *self != **other
    }
}

// `.to_bytes()` representations are compared instead of the inner `[c_char]`s,
// because `c_char` is `i8` (not `u8`) on some platforms.
// That is why this is implemented manually and not derived.
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl PartialOrd for CStr {
    #[inline]
    fn partial_cmp(&self, other: &CStr) -> Option<Ordering> {
        self.to_bytes().partial_cmp(other.to_bytes())
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_cmp", issue = "143800")]
const impl Ord for CStr {
    #[inline]
    fn cmp(&self, other: &CStr) -> Ordering {
        self.to_bytes().cmp(other.to_bytes())
    }
}

#[stable(feature = "cstr_range_from", since = "1.47.0")]
impl ops::Index<ops::RangeFrom<usize>> for CStr {
    type Output = CStr;

    #[inline]
    fn index(&self, index: ops::RangeFrom<usize>) -> &CStr {
        let bytes = self.to_bytes_with_nul();
        // we need to manually check the starting index to account for the null
        // byte, since otherwise we could get an empty string that doesn't end
        // in a null.
        if index.start < bytes.len() {
            // SAFETY: Non-empty tail of a valid `CStr` is still a valid `CStr`.
            unsafe { CStr::from_bytes_with_nul_unchecked(&bytes[index.start..]) }
        } else {
            panic!(
                "index out of bounds: the len is {} but the index is {}",
                bytes.len(),
                index.start
            );
        }
    }
}

#[stable(feature = "new_range_from_api", since = "1.96.0")]
impl ops::Index<range::RangeFrom<usize>> for CStr {
    type Output = CStr;

    #[inline]
    fn index(&self, index: range::RangeFrom<usize>) -> &CStr {
        ops::Index::index(self, ops::RangeFrom::from(index))
    }
}

#[stable(feature = "cstring_asref", since = "1.7.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl AsRef<CStr> for CStr {
    #[inline]
    fn as_ref(&self) -> &CStr {
        self
    }
}

/// 计算以 NUL 结尾的字符串长度。能用 C 的 `strlen` 时就交给它计算。
///
/// # <a id="safety"></a>安全要求
///
/// 指针必须指向有效的缓冲区（一块用来存放数据的内存），且其中有 NUL 终止符。这个 NUL
/// 与 `ptr` 的距离不得超过 `isize::MAX`。
#[inline]
#[unstable(feature = "cstr_internals", issue = "none")]
#[rustc_allow_const_fn_unstable(const_eval_select)]
const unsafe fn strlen(ptr: *const c_char) -> UsizeNoHighBitMinusOne {
    const_eval_select!(
        @capture { s: *const c_char = ptr } -> UsizeNoHighBitMinusOne:
        if const {
            let mut len = 0;

            // SAFETY: Outer caller has provided a pointer to a valid C string.
            while unsafe { *s.add(len) } != 0 {
                len += 1;
            }

            UsizeNoHighBitMinusOne::new(len).unwrap()
        } else {
            unsafe extern "C" {
                /// 由 libc 或 compiler_builtins 提供。
                fn strlen(s: *const c_char) -> usize;
            }

            // SAFETY: Outer caller has provided a pointer to a valid C string,
            // and its length is within bounds.
            unsafe { UsizeNoHighBitMinusOne::new_unchecked(strlen(s)) }
        }
    )
}

/// 逐个读取 [`CStr`] 字节的迭代器，不会产出 NUL 终止符。
///
/// 这个结构体（把相关数据放在一起的类型）由 [`CStr`] 的 [`bytes`] 方法创建。
/// 详细用法见该方法的文档。
///
/// [`bytes`]: CStr::bytes
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[unstable(feature = "cstr_bytes", issue = "112115")]
#[derive(Clone, Debug)]
pub struct Bytes<'a> {
    // since we know the string is nul-terminated, we only need one pointer
    ptr: NonNull<u8>,
    phantom: PhantomData<&'a [c_char]>,
}

#[unstable(feature = "cstr_bytes", issue = "112115")]
unsafe impl Send for Bytes<'_> {}

#[unstable(feature = "cstr_bytes", issue = "112115")]
unsafe impl Sync for Bytes<'_> {}

impl<'a> Bytes<'a> {
    #[inline]
    fn new(s: &'a CStr) -> Self {
        Self { ptr: s.as_non_null_ptr().cast(), phantom: PhantomData }
    }

    #[inline]
    fn is_empty(&self) -> bool {
        // SAFETY: We uphold that the pointer is always valid to dereference
        // by starting with a valid C string and then never incrementing beyond
        // the nul terminator.
        unsafe { self.ptr.read() == 0 }
    }
}

#[unstable(feature = "cstr_bytes", issue = "112115")]
impl Iterator for Bytes<'_> {
    type Item = u8;

    #[inline]
    fn next(&mut self) -> Option<u8> {
        // SAFETY: We only choose a pointer from a valid C string, which must
        // be non-null and contain at least one value. Since we always stop at
        // the nul terminator, which is guaranteed to exist, we can assume that
        // the pointer is non-null and valid. This lets us safely dereference
        // it and assume that adding 1 will create a new, non-null, valid
        // pointer.
        unsafe {
            let ret = self.ptr.read();
            if ret == 0 {
                None
            } else {
                self.ptr = self.ptr.add(1);
                Some(ret)
            }
        }
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        if self.is_empty() { (0, Some(0)) } else { (1, None) }
    }

    #[inline]
    fn count(self) -> usize {
        // SAFETY: We always hold a valid pointer to a C string
        unsafe { strlen(self.ptr.as_ptr().cast()) }.as_inner()
    }
}

#[unstable(feature = "cstr_bytes", issue = "112115")]
impl FusedIterator for Bytes<'_> {}

/// 这是一个辅助结构体，用于通过 [`format!`] 和 `{}` 安全地打印 [`CStr`]。
///
/// [`CStr`] 可能含有非 Unicode 数据。这个 `struct` 实现了
/// [`Display`] trait（规定如何显示值的接口）来处理这种情况。它由
/// [`CStr`] 的 [`display`](CStr::display) 方法创建。这可能会做有损
/// 转换（不保留所有原始信息），具体取决于平台。如果希望把
/// [`CStr`] 中的内容转义（用特殊写法表示），请改用 [`Debug`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// let s = c"Hello, world!";
/// println!("{}", s.display());
/// ```
///
/// [`Display`]: fmt::Display
/// [`format!`]: ../../../std/macro.format.html
#[stable(feature = "cstr_display", since = "1.101.0")]
pub struct Display<'a> {
    c_str: &'a CStr,
}

#[stable(feature = "cstr_display", since = "1.101.0")]
impl fmt::Debug for Display<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.c_str, f)
    }
}

#[stable(feature = "cstr_display", since = "1.101.0")]
impl fmt::Display for Display<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(crate::byte_str::ByteStr::from_bytes(self.c_str.to_bytes()), f)
    }
}
