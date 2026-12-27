//! # <a id="safer-wrappers-around-windows-api-functions"></a>对 Windows API 函数的（更）安全封装
//!
//! 这个模块里是对 Windows API 函数的一些相当薄的封装，
//! 目的是把安全性集中到一处处理，而不是让 unsafe 块散布在
//! 各处的高层代码里。这样审计 FFI 的安全性就容易多了。
//!
//! 如果没有更多的上下文，并不是所有函数都能做到完全安全，
//! 但即使在这种情况下，我们也应该尽力尽可能减轻调用者的安全
//! 负担。
//!
//! ## <a id="guidelines-for-wrappers"></a>封装函数的编写准则
//!
//! 这里的项的命名应该和对应的原始 Windows API 名字相近，
//! 只是要遵循 Rust 的大小写惯例。例如，函数名用
//! 小写蛇形（lower_snake_case）。这样做的用意是，Windows
//! 的 C/C++ 程序员应该很容易认出被封装的那个底层函数，
//! 同时它在 Rust 代码里又不至于显得太突兀。
//!
//! 每一处使用 `unsafe` 块的地方都必须有一条对应的 SAFETY（安全说明）注释，哪怕
//! 它显然是安全的（例如参见 `get_last_error`）。公开的 unsafe
//! 函数必须写明调用者要怎样才能安全地调用它们。
//!
//! 避免未经检查的 `as` 强制转换。对于整数，要么断言这个整数
//! 在范围内，要么改用 `try_into`。对于指针，尽量
//! 在可能的时候使用 `ptr.cast::<Type>()`。
//!
//! 这个模块只能依赖 core，不能依赖 std 的类型，因为我们最终
//! 希望的是让 std 依赖 sys，而不是反过来。
//! 不过，目前可能还是需要一些粘合代码，所以这类代码
//! 应该放在 sys/pal/windows/mod.rs 里，而不是这里。例子可以看 `IoResult`。

use core::ffi::c_void;
use core::marker::PhantomData;

use super::c;

/// 从一个 str 创建一个以空字符结尾的 UTF-16 字符串。
pub macro wide_str($str:literal) {{
    const _: () = {
        if core::slice::memchr::memchr(0, $str.as_bytes()).is_some() {
            panic!("null terminated strings cannot contain interior nulls");
        }
    };
    crate::sys::pal::windows::api::utf16!(concat!($str, '\0'))
}}

/// 从一个 str 创建一个 UTF-16 字符串，不以空字符结尾。
pub macro utf16($str:expr) {{
    const UTF8: &str = $str;
    const UTF16_LEN: usize = crate::sys::pal::windows::api::utf16_len(UTF8);
    const UTF16: [u16; UTF16_LEN] = crate::sys::pal::windows::api::to_utf16(UTF8);
    &UTF16
}}

#[cfg(test)]
mod tests;

/// 获取一个 UTF-8 字符串的 UTF-16 长度，供 wide_str 宏使用。
pub const fn utf16_len(s: &str) -> usize {
    let s = s.as_bytes();
    let mut i = 0;
    let mut len = 0;
    while i < s.len() {
        // the length of a UTF-8 encoded code-point is given by the number of
        // leading ones, except in the case of ASCII.
        let utf8_len = match s[i].leading_ones() {
            0 => 1,
            n => n as usize,
        };
        i += utf8_len;
        // Note that UTF-16 surrogates (U+D800 to U+DFFF) are not encodable as UTF-8,
        // so (unlike with WTF-8) we don't have to worry about how they'll get re-encoded.
        len += if utf8_len < 4 { 1 } else { 2 };
    }
    len
}

/// 在常量上下文里把 UTF-8 转换成 UTF-16，供 wide_str 宏使用。
///
/// 注意，它是为在 const 上下文里使用而设计的，所以没有做优化。
pub const fn to_utf16<const UTF16_LEN: usize>(s: &str) -> [u16; UTF16_LEN] {
    let mut output = [0_u16; UTF16_LEN];
    let mut pos = 0;
    let s = s.as_bytes();
    let mut i = 0;
    while i < s.len() {
        match s[i].leading_ones() {
            // Decode UTF-8 based on its length.
            // See https://en.wikipedia.org/wiki/UTF-8
            0 => {
                // ASCII is the same in both encodings
                output[pos] = s[i] as u16;
                i += 1;
                pos += 1;
            }
            2 => {
                // Bits: 110xxxxx 10xxxxxx
                output[pos] = ((s[i] as u16 & 0b11111) << 6) | (s[i + 1] as u16 & 0b111111);
                i += 2;
                pos += 1;
            }
            3 => {
                // Bits: 1110xxxx 10xxxxxx 10xxxxxx
                output[pos] = ((s[i] as u16 & 0b1111) << 12)
                    | ((s[i + 1] as u16 & 0b111111) << 6)
                    | (s[i + 2] as u16 & 0b111111);
                i += 3;
                pos += 1;
            }
            4 => {
                // Bits: 11110xxx 10xxxxxx 10xxxxxx 10xxxxxx
                let mut c = ((s[i] as u32 & 0b111) << 18)
                    | ((s[i + 1] as u32 & 0b111111) << 12)
                    | ((s[i + 2] as u32 & 0b111111) << 6)
                    | (s[i + 3] as u32 & 0b111111);
                // re-encode as UTF-16 (see https://en.wikipedia.org/wiki/UTF-16)
                // - Subtract 0x10000 from the code point
                // - For the high surrogate, shift right by 10 then add 0xD800
                // - For the low surrogate, take the low 10 bits then add 0xDC00
                c -= 0x10000;
                output[pos] = ((c >> 10) + 0xD800) as u16;
                output[pos + 1] = ((c & 0b1111111111) + 0xDC00) as u16;
                i += 4;
                pos += 2;
            }
            // valid UTF-8 cannot have any other values
            _ => unreachable!(),
        }
    }
    output
}

/// 辅助方法，用来获取 `T` 的大小，以 u32 表示。
/// 如果大小会溢出，就在编译时报错。
///
/// 虽然大于 u32::MAX 的类型不太可能出现，但由于 bug 之类的缘故，这仍是可能的。
/// 不过，这个函数的一个主要动机是避免人们忍不住
/// 频繁地使用 `as` 强制转换。这很危险，因为它们太强大了。
/// 例如，下面这行代码如今是能编译通过的：
///
/// `size_of::<u64> as u32`
///
/// 注意，`size_of` 其实从来没有被调用，被转换成
/// `u32` 的是一个函数指针。Clippy 会对这种情况发出警告，但遗憾的是，它并没有在标准库
/// 上运行。
const fn win32_size_of<T: Sized>() -> u32 {
    // Const assert that the size does not exceed u32::MAX.
    // Uses a trait to workaround restriction on using generic types in inner items.
    trait Win32SizeOf: Sized {
        const WIN32_SIZE_OF: u32 = {
            let size = size_of::<Self>();
            assert!(size <= u32::MAX as usize);
            size as u32
        };
    }
    impl<T: Sized> Win32SizeOf for T {}

    T::WIN32_SIZE_OF
}

/// `SetFileInformationByHandle` 函数接收一个泛型参数的方式是
/// 让用户指定类型（类 class）、一个指向数据的指针以及数据的
/// 大小。这个 trait 让我们能够把这些信息附加到一个 Rust 类型上，这样
/// 就可以安全地调用 [`set_file_information_by_handle`] 了。
///
/// 这个 trait 在设计上可以支持大小可变的类型。
/// 不过，目前 Rust 的标准库只使用大小固定的结构。
///
/// # <a id="safety"></a>安全要求
///
/// * `as_ptr` 必须返回一个指针，它指向的内存最多可以有 `size` 个字节可读。
/// * `CLASS` 必须准确地反映 `as_ptr` 所指向的类型。例如，
/// `FILE_BASIC_INFO` 结构对应的类是 `FileBasicInfo`。
pub unsafe trait SetFileInformation {
    /// 要设置的信息的类型。
    const CLASS: i32;
    /// 一个指针，指向要设置的文件信息。
    fn as_ptr(&self) -> *const c_void;
    /// `as_ptr` 所指向的类型的大小。
    fn size(&self) -> u32;
}
/// 辅助 trait，用来为静态确定大小的类型实现 `SetFileInformation`。
unsafe trait SizedSetFileInformation: Sized {
    const CLASS: i32;
}
unsafe impl<T: SizedSetFileInformation> SetFileInformation for T {
    const CLASS: i32 = T::CLASS;
    fn as_ptr(&self) -> *const c_void {
        (&raw const *self).cast::<c_void>()
    }
    fn size(&self) -> u32 {
        win32_size_of::<Self>()
    }
}

// SAFETY: FILE_BASIC_INFO, FILE_END_OF_FILE_INFO, FILE_ALLOCATION_INFO,
// FILE_DISPOSITION_INFO, FILE_DISPOSITION_INFO_EX and FILE_IO_PRIORITY_HINT_INFO
// are all plain `repr(C)` structs that only contain primitive types.
// The given information classes correctly match with the struct.
unsafe impl SizedSetFileInformation for c::FILE_BASIC_INFO {
    const CLASS: i32 = c::FileBasicInfo;
}
unsafe impl SizedSetFileInformation for c::FILE_END_OF_FILE_INFO {
    const CLASS: i32 = c::FileEndOfFileInfo;
}
unsafe impl SizedSetFileInformation for c::FILE_ALLOCATION_INFO {
    const CLASS: i32 = c::FileAllocationInfo;
}
unsafe impl SizedSetFileInformation for c::FILE_DISPOSITION_INFO {
    const CLASS: i32 = c::FileDispositionInfo;
}
unsafe impl SizedSetFileInformation for c::FILE_DISPOSITION_INFO_EX {
    const CLASS: i32 = c::FileDispositionInfoEx;
}
unsafe impl SizedSetFileInformation for c::FILE_IO_PRIORITY_HINT_INFO {
    const CLASS: i32 = c::FileIoPriorityHintInfo;
}

#[inline]
pub fn set_file_information_by_handle<T: SetFileInformation>(
    handle: c::HANDLE,
    info: &T,
) -> Result<(), WinError> {
    unsafe fn set_info(
        handle: c::HANDLE,
        class: i32,
        info: *const c_void,
        size: u32,
    ) -> Result<(), WinError> {
        unsafe {
            let result = c::SetFileInformationByHandle(handle, class, info, size);
            (result != 0).then_some(()).ok_or_else(get_last_error)
        }
    }
    // SAFETY: The `SetFileInformation` trait ensures that this is safe.
    unsafe { set_info(handle, T::CLASS, info.as_ptr(), info.size()) }
}

/// 获取最近一个函数产生的错误。
/// 必须在设置这个错误的函数之后立刻调用它，
/// 以免被另一个函数覆盖掉。
pub fn get_last_error() -> WinError {
    // SAFETY: This just returns a thread-local u32 and has no other effects.
    unsafe { WinError { code: c::GetLastError() } }
}

/// 一个错误码，也就是 [`get_last_error`] 返回的那种。
///
/// 它通常是一个 16 位的 Win32 错误码，但也可能是一个 32 位的 HRESULT 或 NTSTATUS。
/// 至于可能出现的错误，请查阅所调用的 Windows API 函数的文档。
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct WinError {
    pub code: u32,
}
impl WinError {
    pub const fn new(code: u32) -> Self {
        Self { code }
    }
}

// Error code constants.
// The constant names should be the same as the winapi constants except for the leading `ERROR_`.
// Due to the sheer number of codes, error codes should only be added here on an as-needed basis.
// However, they should never be removed as the assumption is they may be useful again in the future.
#[allow(unused)]
impl WinError {
    /// 成功不是错误。
    /// 有些 Windows API 确实会用它来区分“返回零表示成功”和“返回值表示错误”，
    /// 但我们绝不应该把它当作错误返回给用户。
    pub const SUCCESS: Self = Self::new(c::ERROR_SUCCESS);
    // tidy-alphabetical-start
    pub const ACCESS_DENIED: Self = Self::new(c::ERROR_ACCESS_DENIED);
    pub const ALREADY_EXISTS: Self = Self::new(c::ERROR_ALREADY_EXISTS);
    pub const BAD_NETPATH: Self = Self::new(c::ERROR_BAD_NETPATH);
    pub const BAD_NET_NAME: Self = Self::new(c::ERROR_BAD_NET_NAME);
    pub const CANT_ACCESS_FILE: Self = Self::new(c::ERROR_CANT_ACCESS_FILE);
    pub const DELETE_PENDING: Self = Self::new(c::ERROR_DELETE_PENDING);
    pub const DIRECTORY: Self = Self::new(c::ERROR_DIRECTORY);
    pub const DIR_NOT_EMPTY: Self = Self::new(c::ERROR_DIR_NOT_EMPTY);
    pub const FILE_NOT_FOUND: Self = Self::new(c::ERROR_FILE_NOT_FOUND);
    pub const INSUFFICIENT_BUFFER: Self = Self::new(c::ERROR_INSUFFICIENT_BUFFER);
    pub const INVALID_FUNCTION: Self = Self::new(c::ERROR_INVALID_FUNCTION);
    pub const INVALID_HANDLE: Self = Self::new(c::ERROR_INVALID_HANDLE);
    pub const INVALID_PARAMETER: Self = Self::new(c::ERROR_INVALID_PARAMETER);
    pub const NOT_FOUND: Self = Self::new(c::ERROR_NOT_FOUND);
    pub const NOT_SUPPORTED: Self = Self::new(c::ERROR_NOT_SUPPORTED);
    pub const NO_MORE_FILES: Self = Self::new(c::ERROR_NO_MORE_FILES);
    pub const OPERATION_ABORTED: Self = Self::new(c::ERROR_OPERATION_ABORTED);
    pub const PATH_NOT_FOUND: Self = Self::new(c::ERROR_PATH_NOT_FOUND);
    pub const SHARING_VIOLATION: Self = Self::new(c::ERROR_SHARING_VIOLATION);
    pub const TIMEOUT: Self = Self::new(c::ERROR_TIMEOUT);
    // tidy-alphabetical-end
}

/// 对 UNICODE_STRING 的一种封装，它等同于 `&[u16]`。
///
/// 最好使用 `unicode_str!` 宏，因为针对 #143078 的缓解措施都在它里面。
///
/// 如果底层 UNICODE_STRING 的 MaximumLength 字段大于
/// Length 字段，那么你可以通过查看字符串后面紧跟的
/// 那个 u16 来检验这个字符串是否以空字符结尾。除此之外，你不能指望它以空字符结尾。
#[derive(Copy, Clone)]
pub struct UnicodeStrRef<'a> {
    s: c::UNICODE_STRING,
    lifetime: PhantomData<&'a [u16]>,
}

static EMPTY_STRING_NULL_TERMINATED: &[u16] = &[0];

impl UnicodeStrRef<'_> {
    const fn new(slice: &[u16], is_null_terminated: bool) -> Self {
        let (len, max_len, ptr) = if slice.is_empty() {
            (0, 2, EMPTY_STRING_NULL_TERMINATED.as_ptr().cast_mut())
        } else {
            let len = slice.len() - (is_null_terminated as usize);
            (len * 2, size_of_val(slice), slice.as_ptr().cast_mut())
        };
        Self {
            s: c::UNICODE_STRING { Length: len as _, MaximumLength: max_len as _, Buffer: ptr },
            lifetime: PhantomData,
        }
    }

    pub const fn from_slice_with_nul(slice: &[u16]) -> Self {
        if !slice.is_empty() {
            debug_assert!(slice[slice.len() - 1] == 0);
        }
        Self::new(slice, true)
    }

    pub const fn from_slice(slice: &[u16]) -> Self {
        Self::new(slice, false)
    }

    /// 返回一个指针，指向底层的 UNICODE_STRING
    pub const fn as_ptr(&self) -> *const c::UNICODE_STRING {
        &self.s
    }
}

/// 从一个字符串字面量或一个 u16 数组创建 UnicodeStringRef。
///
/// 为了缓解 #143078，使用字符串字面量时，创建出来的 UNICODE_STRING
/// 会以空字符结尾。UNICODE_STRING 的 MaximumLength 字段会
/// 被设置得比 Length 字段大，用来表示可能存在一个空字符。
///
/// 如果使用 u16 数组，这个数组会原样使用，你不能
/// 指望这个字符串以空字符结尾。
/// 一般来说，它应该用于来自操作系统的字符串。
///
/// **注意：**我们没有 UNICODE_STRING 的构建器（builder）类型，因为目前
/// 还用不上它。如果需要动态地构建 UNICODE_STRING，构建器
/// 应该设法保证在字符串末尾再往后一个位置处有一个空字符。
pub macro unicode_str {
    ($str:literal) => {const {
        crate::sys::pal::windows::api::UnicodeStrRef::from_slice_with_nul(
            crate::sys::pal::windows::api::wide_str!($str),
        )
    }},
    ($array:expr) => {
        crate::sys::pal::windows::api::UnicodeStrRef::from_slice(
            $array,
        )
    }
}

/// 返回启用的驱动器号列表。
///
/// 这是对 [`GetLogicalDrives`] 的封装。
/// 每个字母都作为一个 ASCII 字节返回。
///
/// [`GetLogicalDrives`]: (https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-getlogicaldrives)
pub fn get_logical_drives() -> impl Iterator<Item = u8> {
    // SAFETY: `GetLogicalDrives` only returns information.
    let drives = unsafe { c::GetLogicalDrives() };
    (b'A'..=b'Z').filter(move |letter| drives >> (letter - b'A') & 1 == 1)
}

/// 获取一个设备名所指向的 NT 路径。
///
/// # <a id="safety"></a>安全要求
///
/// `device_name` 必须以空字符结尾。
// FIXME: Use a null-terminated wide string type to assert validity, similar to CStr.
// Then this function can be safe.
pub unsafe fn query_dos_device<'a>(
    device_name: &[u16],
    buffer: &'a mut [u16],
) -> Option<&'a [u16]> {
    let device_ptr = device_name.as_ptr();
    let buffer_ptr = buffer.as_mut_ptr();
    let buffer_len = buffer.len().try_into().ok()?;
    // SAFETY: `device_ptr` points to a null-terminated u16 string.
    // `buffer_ptr` is writeable up to buffer_len u16s.
    let result = unsafe { c::QueryDosDeviceW(device_ptr, buffer_ptr, buffer_len) } as usize;
    if result > 0 {
        // QueryDosDeviceW returns a list of null-terminated strings where the list itself is also null-terminated
        // In the case where you pass a device name (which we always) it only returns one string.
        // Therefore to get the string we trim off both the list null termination and the string null termination.
        Some(buffer[..result].trim_suffix(&[0, 0]))
    } else {
        None
    }
}
