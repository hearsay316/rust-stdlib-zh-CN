//! 拥有（owned）和借用（borrowed）的操作系统句柄。

#![stable(feature = "io_safety", since = "1.63.0")]

use super::raw::{AsRawHandle, FromRawHandle, IntoRawHandle, RawHandle};
use crate::alloc::Allocator;
use crate::macros::rustdoc_skip_body;
use crate::marker::PhantomData;
use crate::mem::ManuallyDrop;
use crate::sys::{AsInner, FromInner, IntoInner, cvt};
use crate::{fmt, fs, io, ptr, sys};

/// 一个借用的句柄。
///
/// 它有一个生命周期参数，把它和拥有这个句柄的某个东西的
/// 生命周期绑在一起。
///
/// 它使用 `repr(transparent)`，内存表示和宿主（host）的句柄相同，
/// 所以在 FFI 中，凡是把句柄当作
/// 参数传递（不会被保存，也不会被消耗）的地方都可以使用它。
///
/// 注意，它*可能*具有值 `-1`，在 `BorrowedHandle` 中，它总是
/// 表示一个有效的句柄值，例如[当前进程的句柄][the current process handle]，而
/// 不是 `INVALID_HANDLE_VALUE`，尽管这两者的值相同。完整的情况请参阅
/// [这里][here]。
///
/// 另外，它*可能*具有值 `NULL`（0），这可能发生在控制台从进程
/// 分离出去的时候，或者使用了 `windows_subsystem` 的时候。
///
/// 这个类型的 `.to_owned()` 实现返回的是另一个 `BorrowedHandle`，
/// 而不是一个 `OwnedHandle`。它只是对原始
/// 句柄做一次简单的复制，然后这个副本在同一个生命周期下被借用。
///
/// [here]: https://devblogs.microsoft.com/oldnewthing/20040302-00/?p=40443
/// [the current process handle]: https://docs.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getcurrentprocess#remarks
#[derive(Copy, Clone)]
#[repr(transparent)]
#[stable(feature = "io_safety", since = "1.63.0")]
pub struct BorrowedHandle<'handle> {
    handle: RawHandle,
    _phantom: PhantomData<&'handle OwnedHandle>,
}

/// 一个拥有的句柄。
///
/// 它在 drop 时会关闭这个句柄。
///
/// 注意，它*可能*具有值 `-1`，在 `OwnedHandle` 中，它总是
/// 表示一个有效的句柄值，例如[当前进程的句柄][the current process handle]，而
/// 不是 `INVALID_HANDLE_VALUE`，尽管这两者的值相同。完整的情况请参阅
/// [这里][here]。
///
/// 另外，它*可能*具有值 `NULL`（0），这可能发生在控制台从进程
/// 分离出去的时候，或者使用了 `windows_subsystem` 的时候。
///
/// `OwnedHandle` 用 [`CloseHandle`] 在 drop 时关闭它的句柄。因此，
/// 它不能用于已打开的注册表项的句柄，那些句柄需要
/// 改用 [`RegCloseKey`] 来关闭。
///
/// [`CloseHandle`]: https://docs.microsoft.com/en-us/windows/win32/api/handleapi/nf-handleapi-closehandle
/// [`RegCloseKey`]: https://docs.microsoft.com/en-us/windows/win32/api/winreg/nf-winreg-regclosekey
///
/// [here]: https://devblogs.microsoft.com/oldnewthing/20040302-00/?p=40443
/// [the current process handle]: https://docs.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getcurrentprocess#remarks
#[repr(transparent)]
#[stable(feature = "io_safety", since = "1.63.0")]
pub struct OwnedHandle {
    handle: RawHandle,
}

/// 用于返回值或输出参数中的句柄的 FFI 类型，这里用 `NULL`
/// 作为表示错误的哨兵值（sentry value），例如在 `CreateThread` 的返回值中。它使用
/// `repr(transparent)`，内存表示和宿主的句柄相同，这样它就可以用在这样的
/// FFI 声明中。
///
/// 对一个 `HandleOrNull`，你唯一能做的有用的事是把它转换成一个
/// `OwnedHandle`，用的是它的 [`TryFrom`] 实现；这个转换会负责检查
/// `NULL`。这确保了这样的 FFI 调用不会在
/// 先检查 `NULL` 之前就开始使用这个句柄。
///
/// 这个类型可以保存 [`OwnedHandle`] 可以保存的任何句柄值。和 `OwnedHandle` 一样，当
/// 它保存的是 `-1` 时，这个值被解释为一个有效的句柄值，例如
/// [当前进程的句柄][the current process handle]，而不是 `INVALID_HANDLE_VALUE`。
///
/// 如果它保存的是一个非 null 的句柄，它会在 drop 时关闭这个句柄。
///
/// [the current process handle]: https://docs.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getcurrentprocess#remarks
#[repr(transparent)]
#[stable(feature = "io_safety", since = "1.63.0")]
#[derive(Debug)]
pub struct HandleOrNull(RawHandle);

/// 用于返回值或输出参数中的句柄的 FFI 类型，这里用 `INVALID_HANDLE_VALUE`
/// 作为表示错误的哨兵值（sentry value），例如在 `CreateFileW` 的返回值中。它使用
/// `repr(transparent)`，内存表示和宿主的句柄相同，这样它就可以用在这样的
/// FFI 声明中。
///
/// 对一个 `HandleOrInvalid`，你唯一能做的有用的事是把它转换成一个
/// `OwnedHandle`，用的是它的 [`TryFrom`] 实现；这个转换会负责检查
/// `INVALID_HANDLE_VALUE`。这确保了这样的 FFI 调用不会在
/// 先检查 `INVALID_HANDLE_VALUE` 之前就开始使用这个句柄。
///
/// 这个类型可以保存 [`OwnedHandle`] 可以保存的任何句柄值，只不过当它保存
/// `-1` 时，这个值被解释为 `INVALID_HANDLE_VALUE`。
///
/// 如果它保存的是 `INVALID_HANDLE_VALUE` 之外的句柄，它会在 drop 时关闭这个句柄。
#[repr(transparent)]
#[stable(feature = "io_safety", since = "1.63.0")]
#[derive(Debug)]
pub struct HandleOrInvalid(RawHandle);

// The Windows [`HANDLE`] type may be transferred across and shared between
// thread boundaries (despite containing a `*mut void`, which in general isn't
// `Send` or `Sync`).
//
// [`HANDLE`]: std::os::windows::raw::HANDLE
#[stable(feature = "io_safety", since = "1.63.0")]
unsafe impl Send for OwnedHandle {}
#[stable(feature = "io_safety", since = "1.63.0")]
unsafe impl Send for HandleOrNull {}
#[stable(feature = "io_safety", since = "1.63.0")]
unsafe impl Send for HandleOrInvalid {}
#[stable(feature = "io_safety", since = "1.63.0")]
unsafe impl Send for BorrowedHandle<'_> {}
#[stable(feature = "io_safety", since = "1.63.0")]
unsafe impl Sync for OwnedHandle {}
#[stable(feature = "io_safety", since = "1.63.0")]
unsafe impl Sync for HandleOrNull {}
#[stable(feature = "io_safety", since = "1.63.0")]
unsafe impl Sync for HandleOrInvalid {}
#[stable(feature = "io_safety", since = "1.63.0")]
unsafe impl Sync for BorrowedHandle<'_> {}

impl BorrowedHandle<'_> {
    /// 返回一个持有给定原始句柄的 `BorrowedHandle`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `handle` 所指向的资源必须是一个有效的、打开的句柄，而且
    /// 在返回的 `BorrowedHandle` 存续期间必须保持打开。
    ///
    /// 注意，它*可能*具有值 `INVALID_HANDLE_VALUE`（-1），它
    /// 有时是一个有效的句柄值。完整的情况请参阅[这里][here]。
    ///
    /// 另外，它*可能*具有值 `NULL`（0），这可能发生在控制台从进程
    /// 分离出去的时候，或者使用了 `windows_subsystem` 的时候。
    ///
    /// [here]: https://devblogs.microsoft.com/oldnewthing/20040302-00/?p=40443
    #[inline]
    #[rustc_const_stable(feature = "io_safety", since = "1.63.0")]
    #[stable(feature = "io_safety", since = "1.63.0")]
    pub const unsafe fn borrow_raw(handle: RawHandle) -> Self {
        Self { handle, _phantom: PhantomData }
    }

    /// 把一个 `BorrowedHandle` 转换成指向一个类文件类型的引用。
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// # #![feature(fd_view)]
    /// # use std::fs::File;
    /// # use std::io;
    /// # use std::os::windows::io::AsHandle;
    /// let meta = io::stdout().as_handle().to_view::<File>().metadata().unwrap();
    /// if meta.is_file() {
    ///     println!("stdout is a regular file");
    /// }
    /// ```
    #[unstable(feature = "fd_view", issue = "160402")]
    pub fn to_view<T>(&self) -> &T
    where
        Self: AsRef<T>,
    {
        self.as_ref()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl TryFrom<HandleOrNull> for OwnedHandle {
    type Error = NullHandleError;

    #[inline]
    fn try_from(handle_or_null: HandleOrNull) -> Result<Self, NullHandleError> {
        let handle_or_null = ManuallyDrop::new(handle_or_null);
        if handle_or_null.is_valid() {
            // SAFETY: The handle is not null.
            Ok(unsafe { OwnedHandle::from_raw_handle(handle_or_null.0) })
        } else {
            Err(NullHandleError(()))
        }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl Drop for HandleOrNull {
    #[inline]
    #[rustdoc_skip_body]
    fn drop(&mut self) {
        if self.is_valid() {
            unsafe {
                let _ = sys::c::CloseHandle(self.0);
            }
        }
    }
}

impl OwnedHandle {
    /// 创建一个新的 `OwnedHandle` 实例，它共享同一个底层
    /// 对象，和已有的 `OwnedHandle` 实例一样。
    #[stable(feature = "io_safety", since = "1.63.0")]
    pub fn try_clone(&self) -> io::Result<Self> {
        self.as_handle().try_clone_to_owned()
    }
}

impl BorrowedHandle<'_> {
    /// 创建一个新的 `OwnedHandle` 实例，它共享同一个底层
    /// 对象，和已有的 `BorrowedHandle` 实例一样。
    #[stable(feature = "io_safety", since = "1.63.0")]
    #[rustdoc_skip_body]
    pub fn try_clone_to_owned(&self) -> io::Result<OwnedHandle> {
        self.duplicate(0, false, sys::c::DUPLICATE_SAME_ACCESS)
    }

    #[rustdoc_skip_body]
    pub(crate) fn duplicate(
        &self,
        access: u32,
        inherit: bool,
        options: u32,
    ) -> io::Result<OwnedHandle> {
        let handle = self.as_raw_handle();

        // `Stdin`, `Stdout`, and `Stderr` can all hold null handles, such as
        // in a process with a detached console. `DuplicateHandle` would fail
        // if we passed it a null handle, but we can treat null as a valid
        // handle which doesn't do any I/O, and allow it to be duplicated.
        if handle.is_null() {
            return unsafe { Ok(OwnedHandle::from_raw_handle(handle)) };
        }

        let mut ret = ptr::null_mut();
        cvt(unsafe {
            let cur_proc = sys::c::GetCurrentProcess();
            sys::c::DuplicateHandle(
                cur_proc,
                handle,
                cur_proc,
                &mut ret,
                access,
                inherit as sys::c::BOOL,
                options,
            )
        })?;
        unsafe { Ok(OwnedHandle::from_raw_handle(ret)) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl TryFrom<HandleOrInvalid> for OwnedHandle {
    type Error = InvalidHandleError;

    #[inline]
    fn try_from(handle_or_invalid: HandleOrInvalid) -> Result<Self, InvalidHandleError> {
        let handle_or_invalid = ManuallyDrop::new(handle_or_invalid);
        if handle_or_invalid.is_valid() {
            // SAFETY: The handle is not invalid.
            Ok(unsafe { OwnedHandle::from_raw_handle(handle_or_invalid.0) })
        } else {
            Err(InvalidHandleError(()))
        }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl Drop for HandleOrInvalid {
    #[inline]
    #[rustdoc_skip_body]
    fn drop(&mut self) {
        if self.is_valid() {
            unsafe {
                let _ = sys::c::CloseHandle(self.0);
            }
        }
    }
}

/// 这是 [`HandleOrNull`] 在尝试转换
/// 成一个句柄时使用的错误类型，用来表示这个值是 null。
// The empty field prevents constructing this, and allows extending it in the future.
#[stable(feature = "io_safety", since = "1.63.0")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NullHandleError(());

#[stable(feature = "io_safety", since = "1.63.0")]
impl fmt::Display for NullHandleError {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        "A HandleOrNull could not be converted to a handle because it was null".fmt(fmt)
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl crate::error::Error for NullHandleError {}

/// 这是 [`HandleOrInvalid`] 在尝试
/// 转换成一个句柄时使用的错误类型，用来表示这个值是
/// `INVALID_HANDLE_VALUE`。
// The empty field prevents constructing this, and allows extending it in the future.
#[stable(feature = "io_safety", since = "1.63.0")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidHandleError(());

#[stable(feature = "io_safety", since = "1.63.0")]
impl fmt::Display for InvalidHandleError {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        "A HandleOrInvalid could not be converted to a handle because it was INVALID_HANDLE_VALUE"
            .fmt(fmt)
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl crate::error::Error for InvalidHandleError {}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsRawHandle for BorrowedHandle<'_> {
    #[inline]
    fn as_raw_handle(&self) -> RawHandle {
        self.handle
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsRawHandle for OwnedHandle {
    #[inline]
    fn as_raw_handle(&self) -> RawHandle {
        self.handle
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl IntoRawHandle for OwnedHandle {
    #[inline]
    fn into_raw_handle(self) -> RawHandle {
        ManuallyDrop::new(self).handle
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl FromRawHandle for OwnedHandle {
    #[inline]
    unsafe fn from_raw_handle(handle: RawHandle) -> Self {
        Self { handle }
    }
}

impl HandleOrNull {
    /// 用一个给定的 `RawHandle` 构造一个 `Self` 的新实例，这个句柄
    /// 是从一个用 null 表示失败的 Windows API 那里返回的，例如
    /// `CreateThread`。
    ///
    /// 对于某些 API，请改用 `HandleOrInvalid`，而不是 `HandleOrNull`，这些 API
    /// 用 `INVALID_HANDLE_VALUE` 表示失败。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 传入的 `handle` 值必须要么满足
    /// [`FromRawHandle::from_raw_handle`] 的安全要求，要么是 null。注意，并不是所有
    /// Windows API 都用 null 表示错误；完整的情况请参阅[这里][here]。
    ///
    /// [here]: https://devblogs.microsoft.com/oldnewthing/20040302-00/?p=40443
    #[stable(feature = "io_safety", since = "1.63.0")]
    #[inline]
    pub unsafe fn from_raw_handle(handle: RawHandle) -> Self {
        Self(handle)
    }

    fn is_valid(&self) -> bool {
        !self.0.is_null()
    }
}

impl HandleOrInvalid {
    /// 用一个给定的 `RawHandle` 构造一个 `Self` 的新实例，这个句柄
    /// 是从一个用 `INVALID_HANDLE_VALUE` 表示
    /// 失败的 Windows API 那里返回的，例如 `CreateFileW`。
    ///
    /// 对于某些 API，请改用 `HandleOrNull`，而不是 `HandleOrInvalid`，这些 API
    /// 用 null 表示失败。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 传入的 `handle` 值必须要么满足
    /// [`FromRawHandle::from_raw_handle`] 的安全要求，要么是
    /// `INVALID_HANDLE_VALUE`（-1）。注意，并不是所有 Windows API 都
    /// 用 `INVALID_HANDLE_VALUE` 表示错误；完整的情况请参阅[这里][here]。
    ///
    /// [here]: https://devblogs.microsoft.com/oldnewthing/20040302-00/?p=40443
    #[stable(feature = "io_safety", since = "1.63.0")]
    #[inline]
    pub unsafe fn from_raw_handle(handle: RawHandle) -> Self {
        Self(handle)
    }

    fn is_valid(&self) -> bool {
        self.0 != sys::c::INVALID_HANDLE_VALUE
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl Drop for OwnedHandle {
    #[inline]
    fn drop(&mut self) {
        unsafe {
            let _ = sys::c::CloseHandle(self.handle);
        }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl fmt::Debug for BorrowedHandle<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BorrowedHandle").field("handle", &self.handle).finish()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl fmt::Debug for OwnedHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OwnedHandle").field("handle", &self.handle).finish()
    }
}

macro_rules! impl_is_terminal {
    ($($t:ty),*$(,)?) => {$(
        #[stable(feature = "is_terminal", since = "1.70.0")]
        impl io::IsTerminal for $t {
            #[inline]
            fn is_terminal(&self) -> bool {
                crate::sys::io::is_terminal(self)
            }
        }
    )*}
}

impl_is_terminal!(BorrowedHandle<'_>, OwnedHandle);

/// 一个从底层对象借用句柄的 trait。
#[stable(feature = "io_safety", since = "1.63.0")]
pub trait AsHandle {
    /// 借用句柄。
    ///
    /// # <a id="example"></a>示例
    ///
    #[cfg_attr(windows, doc = "```no_run")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// use std::fs::File;
    /// # use std::io;
    /// use std::os::windows::io::{AsHandle, BorrowedHandle};
    ///
    /// let mut f = File::open("foo.txt")?;
    /// let borrowed_handle: BorrowedHandle<'_> = f.as_handle();
    /// # Ok::<(), io::Error>(())
    /// ```
    #[stable(feature = "io_safety", since = "1.63.0")]
    fn as_handle(&self) -> BorrowedHandle<'_>;
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<T: AsHandle + ?Sized> AsHandle for &T {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        T::as_handle(self)
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<T: AsHandle + ?Sized> AsHandle for &mut T {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        T::as_handle(self)
    }
}

#[stable(feature = "as_windows_ptrs", since = "1.71.0")]
/// 这个实现让我们可以在 Arc 上实现需要 `AsHandle` 的 trait。
/// ```
/// # #[cfg(windows)] mod group_cfg {
/// # use std::os::windows::io::AsHandle;
/// use std::fs::File;
/// use std::sync::Arc;
///
/// trait MyTrait: AsHandle {}
/// impl MyTrait for Arc<File> {}
/// impl MyTrait for Box<File> {}
/// # }
/// ```
impl<T: AsHandle + ?Sized> AsHandle for crate::sync::Arc<T> {
    #[inline]
    #[rustdoc_skip_body]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        (**self).as_handle()
    }
}

#[stable(feature = "as_windows_ptrs", since = "1.71.0")]
impl<T: AsHandle + ?Sized> AsHandle for crate::rc::Rc<T> {
    #[inline]
    #[rustdoc_skip_body]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        (**self).as_handle()
    }
}

#[unstable(feature = "unique_rc_arc", issue = "112566")]
impl<T: AsHandle + ?Sized> AsHandle for crate::rc::UniqueRc<T> {
    #[inline]
    #[rustdoc_skip_body]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        (**self).as_handle()
    }
}

#[stable(feature = "as_windows_ptrs", since = "1.71.0")]
impl<T: AsHandle + ?Sized, A: Allocator> AsHandle for Box<T, A> {
    #[inline]
    #[rustdoc_skip_body]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        (**self).as_handle()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsHandle for BorrowedHandle<'_> {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        *self
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsHandle for OwnedHandle {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        // Safety: `OwnedHandle` and `BorrowedHandle` have the same validity
        // invariants, and the `BorrowedHandle` is bounded by the lifetime
        // of `&self`.
        unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsHandle for fs::File {
    #[inline]
    #[rustdoc_skip_body]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        self.as_inner().as_handle()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<fs::File> for OwnedHandle {
    /// 接管一个 [`File`](fs::File) 的底层文件句柄的所有权。
    #[inline]
    #[rustdoc_skip_body]
    fn from(file: fs::File) -> OwnedHandle {
        file.into_inner().into_inner().into_inner()
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<OwnedHandle> for fs::File {
    /// 返回一个 [`File`](fs::File)，它接管给定句柄的所有权。
    #[inline]
    #[rustdoc_skip_body]
    fn from(owned: OwnedHandle) -> Self {
        Self::from_inner(FromInner::from_inner(FromInner::from_inner(owned)))
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsHandle for io::Stdin {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<'a> AsHandle for io::StdinLock<'a> {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsHandle for io::Stdout {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<'a> AsHandle for io::StdoutLock<'a> {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsHandle for io::Stderr {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<'a> AsHandle for io::StderrLock<'a> {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsHandle for crate::process::ChildStdin {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<crate::process::ChildStdin> for OwnedHandle {
    /// 接管一个 [`ChildStdin`](crate::process::ChildStdin) 的文件句柄的所有权。
    #[inline]
    fn from(child_stdin: crate::process::ChildStdin) -> OwnedHandle {
        unsafe { OwnedHandle::from_raw_handle(child_stdin.into_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsHandle for crate::process::ChildStdout {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<crate::process::ChildStdout> for OwnedHandle {
    /// 接管一个 [`ChildStdout`](crate::process::ChildStdout) 的文件句柄的所有权。
    #[inline]
    fn from(child_stdout: crate::process::ChildStdout) -> OwnedHandle {
        unsafe { OwnedHandle::from_raw_handle(child_stdout.into_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsHandle for crate::process::ChildStderr {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<crate::process::ChildStderr> for OwnedHandle {
    /// 接管一个 [`ChildStderr`](crate::process::ChildStderr) 的文件句柄的所有权。
    #[inline]
    fn from(child_stderr: crate::process::ChildStderr) -> OwnedHandle {
        unsafe { OwnedHandle::from_raw_handle(child_stderr.into_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<T> AsHandle for crate::thread::JoinHandle<T> {
    #[inline]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        unsafe { BorrowedHandle::borrow_raw(self.as_raw_handle()) }
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl<T> From<crate::thread::JoinHandle<T>> for OwnedHandle {
    #[inline]
    #[rustdoc_skip_body]
    fn from(join_handle: crate::thread::JoinHandle<T>) -> OwnedHandle {
        join_handle.into_inner().into_handle().into_inner()
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl AsHandle for io::PipeReader {
    #[rustdoc_skip_body]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        self.0.as_handle()
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl From<io::PipeReader> for OwnedHandle {
    #[rustdoc_skip_body]
    fn from(pipe: io::PipeReader) -> Self {
        pipe.into_inner().into_inner()
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl AsHandle for io::PipeWriter {
    #[rustdoc_skip_body]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        self.0.as_handle()
    }
}

/// 实现从 `BorrowedHandle` 到指定类型的 `AsRef<$t>` 转换。
///
/// # <a id="safety"></a>安全要求
///
/// 把 `&BorrowedHandle` transmute 成 `&$t` 必须是健全的。
///
/// 这通常意味着：
///
/// - $t 必须是一个包装类型，其中 `BorrowedHandle`、`OwnedHandle` 或 `RawHandle` 是唯一的非 ZST 字段。
///   名义上它还要求 repr(transparent)，但 std 可以作弊，因为我们可以
///   和 rustc 的布局实现细节保持同步。
/// - `&$t` 不能有任何允许关闭文件描述符的方法。
/// - `&$t` 的实现必须容忍实例从任何种类的文件描述符创建出来，而不
///   经过某个专门的构造函数，类似于 `From<OwnedHandle>` 是一个空操作（noop）的
///   转换。
pub(crate) macro unsafe_impl_handle_asrefs {
    ($($t:ty),*$(,)?) => {$(
        #[unstable(feature = "fd_view", issue = "160402")]
        #[unstable_feature_bound(fd_view)]
        impl AsRef<$t> for BorrowedHandle<'_> {
            #[inline]
            fn as_ref(&self) -> &$t {
                use core::mem;

                // These are neither necessary nor sufficient, but generally
                // a type that implements them is more likely to have the required behavior.
                fn type_check<T: From<OwnedHandle> + Into<OwnedHandle> + AsHandle>() {}

                // sanity check in case layouts change
                const {
                    assert!(mem::size_of::<RawHandle>() == mem::size_of::<$t>());
                    assert!(mem::size_of::<RawHandle>() == mem::size_of::<BorrowedHandle<'_>>());
                }
                type_check::<$t>();
                // SAFETY: See macro-level requirements.
                unsafe { mem::transmute::<&BorrowedHandle<'_>, &$t>(self) }
            }
        }
    )*}
}

unsafe_impl_handle_asrefs!(crate::fs::File, io::PipeWriter, io::PipeReader,);

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl From<io::PipeWriter> for OwnedHandle {
    #[rustdoc_skip_body]
    fn from(pipe: io::PipeWriter) -> Self {
        pipe.into_inner().into_inner()
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl From<OwnedHandle> for io::PipeReader {
    #[rustdoc_skip_body]
    fn from(owned_handle: OwnedHandle) -> Self {
        Self::from_inner(FromInner::from_inner(owned_handle))
    }
}

#[stable(feature = "anonymous_pipe", since = "1.87.0")]
impl From<OwnedHandle> for io::PipeWriter {
    #[rustdoc_skip_body]
    fn from(owned_handle: OwnedHandle) -> Self {
        Self::from_inner(FromInner::from_inner(owned_handle))
    }
}
