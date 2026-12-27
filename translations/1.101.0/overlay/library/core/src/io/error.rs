#![unstable(feature = "core_io", issue = "154046")]

// On 64-bit platforms, `io::Error` may use a bit-packed representation to
// reduce size. However, this representation assumes that error codes are
// always 32-bit wide.
//
// This assumption is invalid on 64-bit UEFI, where error codes are 64-bit.
// Therefore, the packed representation is explicitly disabled for UEFI
// targets, and the unpacked representation must be used instead.
#[cfg_attr(
    all(target_pointer_width = "64", not(target_os = "uefi")),
    path = "error/repr_bitpacked.rs"
)]
#[cfg_attr(
    not(all(target_pointer_width = "64", not(target_os = "uefi"))),
    path = "error/repr_unpacked.rs"
)]
mod repr;

#[cfg_attr(
    all(target_has_atomic_load_store = "ptr", not(no_io_statics)),
    path = "error/os_functions_atomic.rs"
)]
#[cfg_attr(
    not(all(target_has_atomic_load_store = "ptr", not(no_io_statics))),
    path = "error/os_functions.rs"
)]
mod os_functions;

use self::os_functions::{decode_error_kind, format_os_error, is_interrupted, set_functions};
use self::repr::Repr;
use crate::ptr::NonNull;
use crate::{error, fmt, mem, result};

/// 一种专门用于 I/O（输入/输出）操作的 [`Result`] 类型。
///
/// 在 [`std::io`] 中，凡是可能
/// 出错的操作，都广泛使用这个类型。
///
/// 一般使用这个类型别名（给类型起的另一个名字），是为了不必直接写出 [`io::Error`]；
/// 除此之外，它就是直接对应到 [`Result`]。
///
/// 虽然 Rust 的通常风格是直接导入类型，但 [`Result`] 的各个别名
/// 往往不导入，这样更容易把它们区分开。[`Result`] 一般
/// 被认为就是 [`core::result::Result`][`Result`]，所以使用这个别名的人
/// 一般会写 `io::Result`，而不是遮蔽 [prelude]（序言，自动导入的常用内容）所导入的
/// [`core::result::Result`][`Result`]（遮蔽的意思是用同一个名字重新声明）。
///
// FIXME(#74481): Hard-links required to link from `core` to `std`
/// [`std::io`]: ../../std/io/index.html
/// [`io::Error`]: Error
/// [`Result`]: crate::result::Result
/// [prelude]: crate::prelude
///
/// # <a id="examples"></a>示例
///
/// 一个为了方便而写的函数，它把 `io::Result` 直接向上传给调用者：
///
/// ```
/// use std::io;
///
/// fn get_string() -> io::Result<String> {
///     let mut buffer = String::new();
///
///     io::stdin().read_line(&mut buffer)?;
///
///     Ok(buffer)
/// }
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
#[doc(search_unbox)]
pub type Result<T> = result::Result<T, Error>;

/// [`Read`][Read]、[`Write`][Write]、[`Seek`][Seek] 以及相关 trait（特征，规定类型需提供哪些能力的约定）的 I/O（输入/输出）操作
/// 所用的错误类型。
///
/// 错误大多来自底层的操作系统（OS），但也可以创建自定义的
/// `Error` 实例，为它配上自己编写的错误消息和某个特定的
/// [`ErrorKind`] 值。
///
// FIXME(#74481): Hard-links required to link from `core` to `std`
/// [Read]: ../../std/io/trait.Read.html
/// [Write]: crate::io::Write
/// [Seek]: crate::io::Seek
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_has_incoherent_inherent_impls]
pub struct Error {
    repr: Repr,
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.repr, f)
    }
}

/// 供 std 使用的常用错误常量
#[doc(hidden)]
impl Error {
    #[doc(hidden)]
    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    pub const INVALID_UTF8: Self =
        const_error!(ErrorKind::InvalidData, "stream did not contain valid UTF-8");

    #[doc(hidden)]
    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    pub const READ_EXACT_EOF: Self =
        const_error!(ErrorKind::UnexpectedEof, "failed to fill whole buffer");

    #[doc(hidden)]
    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    pub const UNKNOWN_THREAD_COUNT: Self = const_error!(
        ErrorKind::NotFound,
        "the number of hardware threads is not known for the target platform",
    );

    #[doc(hidden)]
    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    pub const UNSUPPORTED_PLATFORM: Self =
        const_error!(ErrorKind::Unsupported, "operation not supported on this platform");

    #[doc(hidden)]
    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    pub const WRITE_ALL_EOF: Self =
        const_error!(ErrorKind::WriteZero, "failed to write whole buffer");

    #[doc(hidden)]
    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    pub const ZERO_TIMEOUT: Self =
        const_error!(ErrorKind::InvalidInput, "cannot set a 0 duration timeout");

    #[doc(hidden)]
    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    pub const NO_ADDRESSES: Self =
        const_error!(ErrorKind::InvalidInput, "could not resolve to any addresses");
}

// Only derive debug in tests, to make sure it
// doesn't accidentally get printed.
#[cfg_attr(test, derive(Debug))]
enum ErrorData<C> {
    Os(RawOsError),
    Simple(ErrorKind),
    SimpleMessage(&'static SimpleMessage),
    Custom(C),
}

// `#[repr(align(4))]` is probably redundant, it should have that value or
// higher already. We include it just because repr_bitpacked.rs's encoding
// requires an alignment >= 4 (note that `#[repr(align)]` will not reduce the
// alignment required by the struct, only increase it).
//
// If we add more variants to ErrorData, this can be increased to 8, but it
// should probably be behind `#[cfg_attr(target_pointer_width = "64", ...)]` or
// whatever cfg we're using to enable the `repr_bitpacked` code, since only the
// that version needs the alignment, and 8 is higher than the alignment we'll
// have on 32 bit platforms.
//
// (For the sake of being explicit: the alignment requirement here only matters
// if `error/repr_bitpacked.rs` is in use — for the unpacked repr it doesn't
// matter at all)
#[doc(hidden)]
#[unstable(feature = "io_const_error_internals", issue = "none")]
#[repr(align(4))]
#[derive(Debug)]
pub struct SimpleMessage {
    pub kind: ErrorKind,
    pub message: &'static str,
}

/// 用一个已知的错误种类和一个字符串字面量（直接写在代码里的字符串文本）创建一个新的 I/O（输入/输出）错误。
///
/// 和 [`Error::new`][new] 不同，这个宏不会分配内存，因此可以用在
/// `const` 语境（需要编译期常量的地方）中。
///
// FIXME(#74481): Hard-links required to link from `core` to `alloc` for incoherent method
/// [new]: ../../alloc/io/struct.Error.html#method.new
///
/// # <a id="example"></a>示例
/// ```
/// #![feature(io_const_error)]
/// use std::io::{const_error, Error, ErrorKind};
///
/// const FAIL: Error = const_error!(ErrorKind::Unsupported, "tried something that never works");
///
/// fn not_here() -> Result<(), Error> {
///     Err(FAIL)
/// }
/// ```
#[rustc_macro_transparency = "semiopaque"]
#[unstable(feature = "io_const_error", issue = "133448")]
#[allow_internal_unstable(core_io, hint_must_use, io_const_error_internals)]
pub macro const_error($kind:expr, $message:expr $(,)?) {
    $crate::hint::must_use($crate::io::Error::from_static_message(
        const { &$crate::io::SimpleMessage { kind: $kind, message: $message } },
    ))
}

/// 它用于那些不会暴露给用户的错误：在这类场合，为了
/// 通过 Error::new 按常规方式构造错误而去堆（按需申请内存的区域）上分配，代价太高。
#[stable(feature = "io_error_from_errorkind", since = "1.14.0")]
impl From<ErrorKind> for Error {
    /// 把 [`ErrorKind`] 转换成 [`Error`]。
    ///
    /// 这个转换会创建一个新错误，其中只用简单的形式表示错误的种类。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::io::{Error, ErrorKind};
    ///
    /// let not_found = ErrorKind::NotFound;
    /// let error = Error::from(not_found);
    /// assert_eq!("entity not found", format!("{error}"));
    /// ```
    #[inline]
    fn from(kind: ErrorKind) -> Error {
        Error { repr: Repr::new_simple(kind) }
    }
}

impl Error {
    /// # <a id="safety"></a>安全要求
    ///
    /// 传入的 `CustomOwner` 必须是由 `alloc` crate 中的 `Box` 构造出来的。
    #[doc(hidden)]
    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    #[must_use]
    #[inline]
    pub unsafe fn from_custom_owner(custom: CustomOwner) -> Error {
        Error { repr: Repr::new_custom(custom) }
    }

    #[doc(hidden)]
    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    #[inline]
    pub fn into_custom_owner(self) -> result::Result<CustomOwner, Self> {
        if matches!(self.repr.data(), ErrorData::Custom(..)) {
            let ErrorData::Custom(c) = self.repr.into_data() else {
                // SAFETY: Checked above using `matches!`.
                unsafe { crate::hint::unreachable_unchecked() }
            };
            Ok(c)
        } else {
            Err(self)
        }
    }

    /// 用一个已知的错误种类和一个常量
    /// 消息创建一个新的 I/O（输入/输出）错误。
    ///
    /// 这个函数不会分配内存。
    ///
    /// 你不应该直接使用它，而应该改用 `const_error!`
    /// 宏：`io::const_error!(ErrorKind::Something, "some_message")`。
    ///
    /// 将来等常量泛型（const generics，把常量当作参数的泛型）允许这样写时，这个函数也许应该改成 `from_static_message<const MSG: &'static
    /// str>(kind: ErrorKind)`。
    #[inline]
    #[doc(hidden)]
    #[unstable(feature = "io_const_error_internals", issue = "none")]
    pub const fn from_static_message(msg: &'static SimpleMessage) -> Error {
        Self { repr: Repr::new_simple_message(msg) }
    }

    /// # <a id="safety"></a>安全要求
    ///
    /// `functions` 必须指向完全恒定不变的数据；它
    /// 不能是在运行时创建的。
    #[doc(hidden)]
    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    #[must_use]
    #[inline]
    pub unsafe fn from_raw_os_error_with_functions(
        code: RawOsError,
        functions: &'static OsFunctions,
    ) -> Error {
        // SAFETY: Caller ensures `functions` is a constant not created at runtime.
        unsafe {
            set_functions(functions);
        }
        Error { repr: Repr::new_os(code) }
    }

    /// 返回这个错误所代表的操作系统错误（如果有的话）。
    ///
    /// 如果这个 [`Error`] 是通过 [`last_os_error`][last_os_error] 或
    /// [`from_raw_os_error`][from_raw_os_error] 构造的，这个函数就会返回 [`Some`]；否则
    /// 它会返回 [`None`]。
    ///
    // FIXME(#74481): Hard-links required to link from `core` to `std` for incoherent method
    /// [last_os_error]: ../../std/io/struct.Error.html#method.last_os_error
    /// [from_raw_os_error]: ../../std/io/struct.Error.html#method.from_raw_os_error
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::io::{Error, ErrorKind};
    ///
    /// fn print_os_error(err: &Error) {
    ///     if let Some(raw_os_err) = err.raw_os_error() {
    ///         println!("raw OS error: {raw_os_err:?}");
    ///     } else {
    ///         println!("Not an OS error");
    ///     }
    /// }
    ///
    /// fn main() {
    ///     // Will print "raw OS error: ...".
    ///     print_os_error(&Error::last_os_error());
    ///     // Will print "Not an OS error".
    ///     print_os_error(&Error::new(ErrorKind::Other, "oh no!"));
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub fn raw_os_error(&self) -> Option<RawOsError> {
        match self.repr.data() {
            ErrorData::Os(i) => Some(i),
            ErrorData::Custom(..) => None,
            ErrorData::Simple(..) => None,
            ErrorData::SimpleMessage(..) => None,
        }
    }

    /// 返回这个错误所包装的内部错误的引用（如果有的话）。
    ///
    /// 如果这个 [`Error`] 是通过 [`new`][new] 构造的，这个函数就会
    /// 返回 [`Some`]；否则它会返回 [`None`]。
    ///
    /// [new]: ../../alloc/io/struct.Error.html#method.new
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::io::{Error, ErrorKind};
    ///
    /// fn print_error(err: &Error) {
    ///     if let Some(inner_err) = err.get_ref() {
    ///         println!("Inner error: {inner_err:?}");
    ///     } else {
    ///         println!("No inner error");
    ///     }
    /// }
    ///
    /// fn main() {
    ///     // Will print "No inner error".
    ///     print_error(&Error::last_os_error());
    ///     // Will print "Inner error: ...".
    ///     print_error(&Error::new(ErrorKind::Other, "oh no!"));
    /// }
    /// ```
    #[stable(feature = "io_error_inner", since = "1.3.0")]
    #[must_use]
    #[inline]
    pub fn get_ref(&self) -> Option<&(dyn error::Error + Send + Sync + 'static)> {
        match self.repr.data() {
            ErrorData::Os(..) => None,
            ErrorData::Simple(..) => None,
            ErrorData::SimpleMessage(..) => None,
            ErrorData::Custom(c) => Some(c.error_ref()),
        }
    }

    /// 返回这个错误所包装的内部错误的可变引用
    /// （如果有的话）。
    ///
    /// 如果这个 [`Error`] 是通过 [`new`][new] 构造的，这个函数就会
    /// 返回 [`Some`]；否则它会返回 [`None`]。
    ///
    // FIXME(#74481): Hard-links required to link from `core` to `std`
    /// [new]: ../../alloc/io/struct.Error.html#method.new
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::io::{Error, ErrorKind};
    /// use std::{error, fmt};
    /// use std::fmt::Display;
    ///
    /// #[derive(Debug)]
    /// struct MyError {
    ///     v: String,
    /// }
    ///
    /// impl MyError {
    ///     fn new() -> MyError {
    ///         MyError {
    ///             v: "oh no!".to_string()
    ///         }
    ///     }
    ///
    ///     fn change_message(&mut self, new_message: &str) {
    ///         self.v = new_message.to_string();
    ///     }
    /// }
    ///
    /// impl error::Error for MyError {}
    ///
    /// impl Display for MyError {
    ///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    ///         write!(f, "MyError: {}", self.v)
    ///     }
    /// }
    ///
    /// fn change_error(mut err: Error) -> Error {
    ///     if let Some(inner_err) = err.get_mut() {
    ///         inner_err.downcast_mut::<MyError>().unwrap().change_message("I've been changed!");
    ///     }
    ///     err
    /// }
    ///
    /// fn print_error(err: &Error) {
    ///     if let Some(inner_err) = err.get_ref() {
    ///         println!("Inner error: {inner_err}");
    ///     } else {
    ///         println!("No inner error");
    ///     }
    /// }
    ///
    /// fn main() {
    ///     // Will print "No inner error".
    ///     print_error(&change_error(Error::last_os_error()));
    ///     // Will print "Inner error: ...".
    ///     print_error(&change_error(Error::new(ErrorKind::Other, MyError::new())));
    /// }
    /// ```
    #[stable(feature = "io_error_inner", since = "1.3.0")]
    #[must_use]
    #[inline]
    pub fn get_mut(&mut self) -> Option<&mut (dyn error::Error + Send + Sync + 'static)> {
        match self.repr.data_mut() {
            ErrorData::Os(..) => None,
            ErrorData::Simple(..) => None,
            ErrorData::SimpleMessage(..) => None,
            ErrorData::Custom(c) => Some(c.error_mut()),
        }
    }

    /// 返回这个错误对应的 [`ErrorKind`]。
    ///
    /// 它可能是构造自定义 `io::Error` 的 Rust 代码设置的一个值；
    /// 而如果这个 `io::Error` 来自操作系统，
    /// 那么它就是根据系统对错误的编码推断出来的值。
    /// 更多细节见 [`last_os_error`][last_os_error]。
    ///
    // FIXME(#74481): Hard-links required to link from `core` to `std`
    /// [last_os_error]: ../../std/io/struct.Error.html#method.last_os_error
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::io::{Error, ErrorKind};
    ///
    /// fn print_error(err: Error) {
    ///     println!("{:?}", err.kind());
    /// }
    ///
    /// fn main() {
    ///     // As no error has (visibly) occurred, this may print anything!
    ///     // It likely prints a placeholder for unidentified (non-)errors.
    ///     print_error(Error::last_os_error());
    ///     // Will print "AddrInUse".
    ///     print_error(Error::new(ErrorKind::AddrInUse, "oh no!"));
    /// }
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    #[inline]
    pub fn kind(&self) -> ErrorKind {
        match self.repr.data() {
            ErrorData::Os(code) => decode_error_kind(code),
            ErrorData::Custom(c) => c.kind,
            ErrorData::Simple(kind) => kind,
            ErrorData::SimpleMessage(m) => m.kind,
        }
    }

    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    #[doc(hidden)]
    #[inline]
    pub fn is_interrupted(&self) -> bool {
        match self.repr.data() {
            ErrorData::Os(code) => is_interrupted(code),
            ErrorData::Custom(c) => c.kind == ErrorKind::Interrupted,
            ErrorData::Simple(kind) => kind == ErrorKind::Interrupted,
            ErrorData::SimpleMessage(m) => m.kind == ErrorKind::Interrupted,
        }
    }
}

impl fmt::Debug for Repr {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.data() {
            ErrorData::Os(code) => fmt
                .debug_struct("Os")
                .field("code", &code)
                .field("kind", &decode_error_kind(code))
                .field(
                    "message",
                    &fmt::from_fn(|fmt| {
                        write!(fmt, "\"{}\"", fmt::from_fn(|fmt| format_os_error(code, fmt)))
                    }),
                )
                .finish(),
            ErrorData::Custom(c) => fmt::Debug::fmt(&c, fmt),
            ErrorData::Simple(kind) => fmt.debug_tuple("Kind").field(&kind).finish(),
            ErrorData::SimpleMessage(msg) => fmt
                .debug_struct("Error")
                .field("kind", &msg.kind)
                .field("message", &msg.message)
                .finish(),
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl fmt::Display for Error {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.repr.data() {
            ErrorData::Os(code) => {
                let detail = fmt::from_fn(|fmt| format_os_error(code, fmt));
                write!(fmt, "{detail} (os error {code})")
            }
            ErrorData::Custom(c) => fmt::Display::fmt(c.error_ref(), fmt),
            ErrorData::Simple(kind) => kind.fmt(fmt),
            ErrorData::SimpleMessage(msg) => msg.message.fmt(fmt),
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl error::Error for Error {
    #[allow(deprecated)]
    fn cause(&self) -> Option<&dyn error::Error> {
        match self.repr.data() {
            ErrorData::Os(..) => None,
            ErrorData::Simple(..) => None,
            ErrorData::SimpleMessage(..) => None,
            ErrorData::Custom(c) => c.error_ref().cause(),
        }
    }

    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self.repr.data() {
            ErrorData::Os(..) => None,
            ErrorData::Simple(..) => None,
            ErrorData::SimpleMessage(..) => None,
            ErrorData::Custom(c) => c.error_ref().source(),
        }
    }
}

fn _assert_error_is_sync_send() {
    fn _is_sync_send<T: Sync + Send>() {}
    _is_sync_send::<Error>();
}

#[doc(hidden)]
#[derive(Debug)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub struct OsFunctions {
    pub format_os_error: fn(_: RawOsError, _: &mut fmt::Formatter<'_>) -> fmt::Result,
    pub decode_error_kind: fn(_: RawOsError) -> ErrorKind,
    pub is_interrupted: fn(_: RawOsError) -> bool,
}

impl OsFunctions {
    const DEFAULT: &'static OsFunctions = &OsFunctions {
        format_os_error: |_, _| Ok(()),
        decode_error_kind: |_| ErrorKind::Uncategorized,
        is_interrupted: |_| false,
    };
}

/// 由用户创建的、分配在堆上的错误。
// As with `SimpleMessage`: `#[repr(align(4))]` here is just because
// repr_bitpacked's encoding requires it. In practice it almost certainly be
// already be this high or higher.
#[doc(hidden)]
#[repr(align(4))]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
pub struct Custom {
    kind: ErrorKind,
    /// 不依赖 `alloc` 的 `Box<dyn Error + ...>`。
    // INVARIANT: `error` must be a valid pointer and it must be safe to call `error_drop`
    // with it once.
    error: NonNull<dyn error::Error + Send + Sync>,
    error_drop: unsafe fn(NonNull<dyn error::Error + Send + Sync>),
    /// 调用它来丢弃（drop）一个指向 `Custom` 的指针。
    // INVARIANT: must be safe to call once with a pointer to `Self` in `CustomOwner`.
    outer_drop: unsafe fn(NonNull<Self>),
}

// SAFETY: All members of `Custom` are `Send`
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
unsafe impl Send for Custom {}

// SAFETY: All members of `Custom` are `Sync`
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
unsafe impl Sync for Custom {}

#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
impl fmt::Debug for Custom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Custom").field("kind", &self.kind).field("error", self.error_ref()).finish()
    }
}

#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
impl Drop for Custom {
    fn drop(&mut self) {
        // SAFETY: by `Custom` invariants, this is a drop call on a valid pointer.
        unsafe {
            (self.error_drop)(self.error);
        }
    }
}

impl Custom {
    /// # <a id="safety"></a>安全要求
    ///
    /// * `error` 必须在最长可达 static（程序运行的整个期间）的生命周期内都有效，并且拥有它所指向的对象。
    /// * `error_drop` 必须能安全地对指针 `error` 恰好调用一次。
    /// * `outer_drop` 必须能安全地在指向这个 `Custom` 实例的指针上调用，
    ///   （这个指针很可能存放在某个 [`CustomOwner`] 里）。
    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    pub unsafe fn from_raw(
        kind: ErrorKind,
        error: NonNull<dyn error::Error + Send + Sync>,
        error_drop: unsafe fn(NonNull<dyn error::Error + Send + Sync>),
        outer_drop: unsafe fn(NonNull<Self>),
    ) -> Custom {
        // INVARIANT: function preconditions match type invariants.
        Custom { kind, error, error_drop, outer_drop }
    }

    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    pub fn into_raw(self) -> NonNull<dyn error::Error + Send + Sync> {
        let ptr = self.error;
        // Avoid `Custom::drop` which would free the error pointer.
        mem::forget(self);
        ptr
    }

    fn error_ref(&self) -> &(dyn error::Error + Send + Sync + 'static) {
        // SAFETY:
        // `from_raw` ensures `error` is a valid pointer up to a static lifetime
        // and is owned by `self`
        unsafe { self.error.as_ref() }
    }

    fn error_mut(&mut self) -> &mut (dyn error::Error + Send + Sync + 'static) {
        // SAFETY:
        // `from_raw` ensures `error` is a valid pointer up to a static lifetime
        // and is owned by `self`
        unsafe { self.error.as_mut() }
    }
}

/// 实际上就是一个不依赖 `alloc` 的 `Box<Custom>`。释放这个指针的调用保存在 `Custom` 里。
// INVARIANT: `self.0.outer_drop` must be safe to call once with `self.0`.
#[derive(Debug)]
#[repr(transparent)]
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
#[doc(hidden)]
pub struct CustomOwner(NonNull<Custom>);

// SAFETY: Custom is `Send`
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
unsafe impl Send for CustomOwner {}

// SAFETY: Custom is `Sync`
#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
unsafe impl Sync for CustomOwner {}

#[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
impl Drop for CustomOwner {
    fn drop(&mut self) {
        // SAFETY: by `CustomOwner` invariants, this is a drop call on a valid pointer.
        unsafe {
            (self.0.as_ref().outer_drop)(self.0);
        }
    }
}

impl CustomOwner {
    /// # <a id="safety"></a>安全要求
    ///
    /// * `custom` 必须指向一个有效的 `Custom`。
    /// * 传入的 `custom` 的 `outer_drop` 必须正是用于这个指针的丢弃（drop）函数。
    #[doc(hidden)]
    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    pub unsafe fn from_raw(custom: NonNull<Custom>) -> CustomOwner {
        // INVARIANT: by the preconditions, `custom.outer_drop` is the drop for `custom`.
        CustomOwner(custom)
    }

    #[unstable(feature = "core_io_internals", reason = "exposed only for libstd", issue = "none")]
    pub fn into_raw(self) -> NonNull<Custom> {
        let ptr = self.0;
        // Avoid `CustomOwner::drop`, which would free the pointer.
        mem::forget(self);
        ptr
    }

    #[allow(dead_code, reason = "only used for unpacked representation")]
    fn custom_ref(&self) -> &Custom {
        // SAFETY:
        // `from_raw` ensures `0` is a valid pointer up to a static lifetime
        // and is owned by `self`
        unsafe { self.0.as_ref() }
    }

    #[allow(dead_code, reason = "only used for unpacked representation")]
    fn custom_mut(&mut self) -> &mut Custom {
        // SAFETY:
        // `from_raw` ensures `0` is a valid pointer up to a static lifetime
        // and is owned by `self`
        unsafe { self.0.as_mut() }
    }
}

/// 操作系统原始错误代码的类型。
///
/// 在目前所有受支持的平台上，它都是 [`i32`]；但将来新增的平台
/// （比如 UEFI）可能会使用别的原生类型（primitive type，语言自带的基础类型），比如
/// [`usize`] 或 [`i16`]。在适用的地方，请用 `as` 或 [`into`] 转换，
/// 以保证最大限度的可移植性。
///
/// [`into`]: Into::into
#[unstable(feature = "raw_os_error_ty", issue = "107792")]
pub type RawOsError = cfg_select! {
    target_os = "uefi" => usize,
    // For 16-bit AVR and MSP430, i16 is equivalent to c_int.
    // Using i16 to be explicit.
    target_pointer_width = "16" => i16,
    _ => i32,
};

/// 一个列表，列出了 I/O（输入/输出）错误的大致类别。
///
/// 这个列表以后还会不断增加新项，所以不建议
/// 对它做穷尽匹配（把每一种情况都列出来、不留兜底分支）。
///
/// 它和 [`io::Error`][error] 类型配合使用。
///
/// [error]: Error
///
/// # <a id="handling-errors-and-matching-on-errorkind"></a>处理错误并对 `ErrorKind` 进行匹配
///
/// 在应用程序代码中，用 `match` 处理你预料到的那些 `ErrorKind` 值；
/// 用 `_` 来匹配“所有其他错误”。
///
/// 在全面而细致的测试中，如果想验证测试不会
/// 返回任何已知的、不正确的错误种类，你可以把这里
/// 当前的完整错误列表复制粘贴到测试代码里，然后
/// 把 `_` 当作正确的情况来匹配。这看起来有违直觉，但它会让你的
/// 测试更健壮（更不容易出错）。特别是，如果你想验证自己的代码确实
/// 会产生某个无法识别的错误种类，那么稳妥的做法是检查所有
/// 能识别的错误种类，并在这些情况下让测试失败。
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "io_errorkind")]
#[allow(deprecated)]
#[non_exhaustive]
pub enum ErrorKind {
    /// 找不到某个实体（往往是一个文件）。
    #[stable(feature = "rust1", since = "1.0.0")]
    NotFound,
    /// 操作缺少完成所需的权限。
    #[stable(feature = "rust1", since = "1.0.0")]
    PermissionDenied,
    /// 连接被远程服务器拒绝了。
    #[stable(feature = "rust1", since = "1.0.0")]
    ConnectionRefused,
    /// 连接被远程服务器重置了。
    #[stable(feature = "rust1", since = "1.0.0")]
    ConnectionReset,
    /// 无法访问远程主机。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    HostUnreachable,
    /// 远程主机所在的网络无法访问。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    NetworkUnreachable,
    /// 连接被远程服务器中止（强行终止）了。
    #[stable(feature = "rust1", since = "1.0.0")]
    ConnectionAborted,
    /// 网络操作失败了，因为还没有建立连接。
    #[stable(feature = "rust1", since = "1.0.0")]
    NotConnected,
    /// 套接字地址（程序收发网络数据所用的地址）无法绑定，因为这个地址已经在
    /// 别处被占用了。
    #[stable(feature = "rust1", since = "1.0.0")]
    AddrInUse,
    /// 请求了一个不存在的网络接口，或者请求的地址并不是
    /// 本机的地址。
    #[stable(feature = "rust1", since = "1.0.0")]
    AddrNotAvailable,
    /// 系统的网络已中断。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    NetworkDown,
    /// 操作失败了，因为某个管道已经关闭。
    #[stable(feature = "rust1", since = "1.0.0")]
    BrokenPipe,
    /// 某个实体已经存在，往往是一个文件。
    #[stable(feature = "rust1", since = "1.0.0")]
    AlreadyExists,
    /// 操作需要阻塞（停下来等待）才能完成，但之前已经要求
    /// 不要进行阻塞操作。
    #[stable(feature = "rust1", since = "1.0.0")]
    WouldBlock,
    /// 某个文件系统对象出乎意料地不是目录。
    ///
    /// 例如，指定了一个文件系统路径，但路径中间的某一级目录
    /// 实际上是一个普通文件。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    NotADirectory,
    /// 某个文件系统对象出乎意料地是目录。
    ///
    /// 期望的是非目录，却指定了一个目录。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    IsADirectory,
    /// 期望的是一个空目录，却指定了一个非空目录。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    DirectoryNotEmpty,
    /// 文件系统或存储介质（真正用来存放数据的硬盘、U 盘等）是只读的，却尝试进行写操作。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    ReadOnlyFilesystem,
    /// 文件系统或 IO（输入/输出）子系统里出现了循环；往往是因为符号链接（指向另一个文件或目录的链接）层数太多。
    ///
    /// 在解析某个文件系统对象
    /// 或文件 IO 对象时，出现了循环（或者过长的链）。
    ///
    /// 在 Unix 上，这通常是符号链接循环造成的；或者是超出了
    /// 系统对符号链接遍历深度所设的上限。
    #[unstable(feature = "io_error_more", issue = "86442")]
    FilesystemLoop,
    /// 网络文件句柄（handle，用来指代已打开文件的凭证）已经失效。
    ///
    /// 在某些网络文件系统（尤其是 NFS）上，一个已打开的文件（或目录）可能会因为
    /// 网络或服务器的问题而失效。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    StaleNetworkFileHandle,
    /// 某个参数不正确。
    #[stable(feature = "rust1", since = "1.0.0")]
    InvalidInput,
    /// 遇到了对这个操作来说无效的数据。
    ///
    /// 和 [`InvalidInput`] 不同，这通常表示操作的
    /// 参数是有效的，错误是由格式不对的
    /// 输入数据引起的。
    ///
    /// 例如，一个把文件读进字符串的函数，
    /// 如果文件的内容不是有效的 UTF-8，就会以 `InvalidData` 报错。
    ///
    /// [`InvalidInput`]: ErrorKind::InvalidInput
    #[stable(feature = "io_invalid_data", since = "1.2.0")]
    InvalidData,
    /// I/O（输入/输出）操作的超时时间到了，于是它被取消了。
    #[stable(feature = "rust1", since = "1.0.0")]
    TimedOut,
    /// 当某个操作因为一次
    /// [`write`][write] 调用返回了 [`Ok(0)`] 而无法完成时，就会返回这个错误。
    ///
    /// 这通常意味着，这个操作只有写入
    /// 特定数量的字节才可能成功，但能写入的字节数
    /// 却更少。
    ///
    /// [write]: crate::io::Write::write
    /// [`Ok(0)`]: Ok
    #[stable(feature = "rust1", since = "1.0.0")]
    WriteZero,
    /// 底层的存储空间（通常是文件系统）已经满了。
    ///
    /// 这不包括超出配额（quota，分配给你的使用额度）的错误。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    StorageFull,
    /// 在无法定位（seek，移动读写位置）的文件上尝试定位。
    ///
    /// 在一个不适合定位的已打开文件句柄上尝试了定位——
    /// 例如，在 Unix 上，用 `File::open` 打开的命名管道（named pipe）。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    NotSeekable,
    /// 超出了文件系统配额（使用额度）或某种其他类型的配额。
    #[stable(feature = "io_error_quota_exceeded", since = "1.85.0")]
    QuotaExceeded,
    /// 文件比允许的或支持的大小更大。
    ///
    /// 这可能是因为达到了底层文件系统或文件访问 API（系统提供给程序调用的接口）的硬性上限，或者是因为
    /// 管理员设定的资源限制。单纯的磁盘已满和超出配额，都
    /// 有它们各自的错误。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    FileTooLarge,
    /// 资源正被占用。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    ResourceBusy,
    /// 可执行文件正被占用。
    ///
    /// 尝试向一个文件写入，而这个文件同时正被当作正在运行的程序使用。（不是所有
    /// 操作系统都能检测到这种情况。）
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    ExecutableFileBusy,
    /// 死锁（已避免）。
    ///
    /// 某个文件加锁操作本会导致死锁（deadlock，几方互相等待、谁也进行不下去）。这种情况即使会被检测到，
    /// 通常也只是尽力而为（不保证一定能发现）。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    Deadlock,
    /// 跨设备或跨文件系统的（硬）链接或重命名。
    #[stable(feature = "io_error_crosses_devices", since = "1.85.0")]
    CrossesDevices,
    /// 指向同一个文件系统对象的（硬）链接太多。
    ///
    /// 这个文件系统不支持给同一个文件建立这么多硬链接。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    TooManyLinks,
    /// 文件名无效。
    ///
    /// 如果超过了名字的长度上限，也会出现这个错误。
    #[stable(feature = "io_error_invalid_filename", since = "1.87.0")]
    InvalidFilename,
    /// 程序的参数列表太长。
    ///
    /// 在尝试运行外部程序时，参数的总大小本来会超出
    /// 系统或进程所规定的上限。
    #[stable(feature = "io_error_a_bit_more", since = "1.83.0")]
    ArgumentListTooLong,
    /// 操作被中断了。
    ///
    /// 被中断的操作通常可以重试。
    #[stable(feature = "rust1", since = "1.0.0")]
    Interrupted,

    /// 这个平台不支持这个操作。
    ///
    /// 这意味着这个操作永远不可能成功。
    #[stable(feature = "unsupported_error", since = "1.53.0")]
    Unsupported,

    // ErrorKinds which are primarily categorisations for OS error
    // codes should be added above.
    //
    /// 当某个操作因为过早地到达了
    /// “文件末尾”（end of file）而无法完成时，就会返回这个错误。
    ///
    /// 这通常意味着，这个操作只有读入
    /// 特定数量的字节才可能成功，但能读到的字节数
    /// 却更少。
    #[stable(feature = "read_exact", since = "1.6.0")]
    UnexpectedEof,

    /// 某个操作无法完成，因为它没能
    /// 分配到足够的内存。
    #[stable(feature = "out_of_memory_error", since = "1.54.0")]
    OutOfMemory,

    /// 操作已经部分成功，由于没有阻塞（停下来等待），
    /// 需要稍后再来检查。
    #[unstable(feature = "io_error_inprogress", issue = "130840")]
    InProgress,

    /// 进程或整个系统已经达到了它对
    /// 已打开文件或套接字（程序收发网络数据用的接口）数量的上限。
    #[unstable(feature = "io_error_too_many_open_files", issue = "158319")]
    TooManyOpenFiles,

    /// 一个底层的输入/输出错误。
    ///
    /// 这通常表示硬件或设备层面的故障，比如某个
    /// 磁盘扇区损坏，或者设备被拔掉了；不过操作系统也可能因为
    /// 其他底层的 I/O（输入/输出）状况而报告它。
    #[unstable(feature = "io_error_input_output_error", issue = "159066")]
    InputOutputError,

    // "Unusual" error kinds which do not correspond simply to (sets
    // of) OS error codes, should be added just above this comment.
    // `Other` and `Uncategorized` should remain at the end:
    //
    /// 一种不属于任何其他 I/O（输入/输出）错误种类的自定义错误。
    ///
    /// 可以用它来构造你自己的 [`Error`][error]，这些错误不匹配任何
    /// [`ErrorKind`]。
    ///
    /// 标准库不使用这个 [`ErrorKind`]。
    ///
    /// 标准库中那些不属于任何 I/O（输入/输出）
    /// 错误种类的错误，没法用 `match` 逐个匹配，只会匹配到通配符（wildcard，能匹配任何剩余情况）模式（`_`）。
    /// 以后可能会为其中一些错误新增 [`ErrorKind`]。
    ///
    /// [error]: Error
    #[stable(feature = "rust1", since = "1.0.0")]
    Other,

    /// 标准库中任何不在这个列表里的 I/O（输入/输出）错误。
    ///
    /// 现在属于 `Uncategorized` 的错误，将来可能会被移到别的或者新的
    /// [`ErrorKind`] 变体里。不建议把错误和
    /// `Uncategorized` 进行匹配；请改用通配符匹配（`_`）。
    #[unstable(feature = "io_error_uncategorized", issue = "none")]
    #[doc(hidden)]
    Uncategorized,
}

impl ErrorKind {
    const fn as_str(&self) -> &'static str {
        use ErrorKind::*;
        match *self {
            // tidy-alphabetical-start
            AddrInUse => "address in use",
            AddrNotAvailable => "address not available",
            AlreadyExists => "entity already exists",
            ArgumentListTooLong => "argument list too long",
            BrokenPipe => "broken pipe",
            ConnectionAborted => "connection aborted",
            ConnectionRefused => "connection refused",
            ConnectionReset => "connection reset",
            CrossesDevices => "cross-device link or rename",
            Deadlock => "deadlock",
            DirectoryNotEmpty => "directory not empty",
            ExecutableFileBusy => "executable file busy",
            FileTooLarge => "file too large",
            FilesystemLoop => "filesystem loop or indirection limit (e.g. symlink loop)",
            HostUnreachable => "host unreachable",
            InProgress => "in progress",
            InputOutputError => "input/output error",
            Interrupted => "operation interrupted",
            InvalidData => "invalid data",
            InvalidFilename => "invalid filename",
            InvalidInput => "invalid input parameter",
            IsADirectory => "is a directory",
            NetworkDown => "network down",
            NetworkUnreachable => "network unreachable",
            NotADirectory => "not a directory",
            NotConnected => "not connected",
            NotFound => "entity not found",
            NotSeekable => "seek on unseekable file",
            Other => "other error",
            OutOfMemory => "out of memory",
            PermissionDenied => "permission denied",
            QuotaExceeded => "quota exceeded",
            ReadOnlyFilesystem => "read-only filesystem or storage medium",
            ResourceBusy => "resource busy",
            StaleNetworkFileHandle => "stale network file handle",
            StorageFull => "no storage space",
            TimedOut => "timed out",
            TooManyLinks => "too many links",
            TooManyOpenFiles => "too many open files",
            Uncategorized => "uncategorized error",
            UnexpectedEof => "unexpected end of file",
            Unsupported => "unsupported",
            WouldBlock => "operation would block",
            WriteZero => "write zero",
            // tidy-alphabetical-end
        }
    }

    // This compiles to the same code as the check+transmute, but doesn't require
    // unsafe, or to hard-code max ErrorKind or its size in a way the compiler
    // couldn't verify.
    #[inline]
    #[allow(dead_code, reason = "only used for packed representation")]
    const fn from_prim(ek: u32) -> Option<Self> {
        macro_rules! from_prim {
            ($prim:expr => $Enum:ident { $($Variant:ident),* $(,)? }) => {{
                // Force a compile error if the list gets out of date.
                const _: fn(e: $Enum) = |e: $Enum| match e {
                    $($Enum::$Variant => (),)*
                };
                match $prim {
                    $(v if v == ($Enum::$Variant as _) => Some($Enum::$Variant),)*
                    _ => None,
                }
            }}
        }
        from_prim!(ek => ErrorKind {
            NotFound,
            PermissionDenied,
            ConnectionRefused,
            ConnectionReset,
            HostUnreachable,
            NetworkUnreachable,
            ConnectionAborted,
            NotConnected,
            AddrInUse,
            AddrNotAvailable,
            NetworkDown,
            BrokenPipe,
            AlreadyExists,
            WouldBlock,
            NotADirectory,
            IsADirectory,
            DirectoryNotEmpty,
            ReadOnlyFilesystem,
            FilesystemLoop,
            StaleNetworkFileHandle,
            InvalidInput,
            InvalidData,
            TimedOut,
            WriteZero,
            StorageFull,
            NotSeekable,
            QuotaExceeded,
            FileTooLarge,
            ResourceBusy,
            ExecutableFileBusy,
            Deadlock,
            CrossesDevices,
            TooManyLinks,
            InvalidFilename,
            ArgumentListTooLong,
            Interrupted,
            Other,
            UnexpectedEof,
            Unsupported,
            OutOfMemory,
            InProgress,
            TooManyOpenFiles,
            InputOutputError,
            Uncategorized,
        })
    }
}

#[stable(feature = "io_errorkind_display", since = "1.60.0")]
impl fmt::Display for ErrorKind {
    /// 显示这个 [`ErrorKind`] 的、人能看懂的描述。
    ///
    /// 这和 `impl Display for Error` 类似，但不需要先转换成 Error。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use core::io::ErrorKind;
    /// assert_eq!("entity not found", ErrorKind::NotFound.to_string());
    /// ```
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt.write_str(self.as_str())
    }
}
