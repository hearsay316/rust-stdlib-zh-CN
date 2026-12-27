//! 一个用来支持旧版本 Windows 的“兼容层”
//!
//! 标准库用到了一些 Windows API 函数，它们在
//! 旧版本 Windows 上并不存在。（注意，Rust 支持的最旧的 Windows
//! 版本是 Windows 7（客户端）和 Windows Server 2008（服务器）。）
//! 这个模块实现了一种延迟绑定 DLL 导入的机制，
//! 它使用 `GetModuleHandle` 和 `GetProcAddress` 在
//! 运行时查找 DLL 的入口点。
//!
//! 它的实现很简单：把一个函数指针存放在一个原子变量里。
//! 加载并调用这个函数，和调用其他任何动态导入的函数
//! 相比，开销很小，甚至完全没有。
//!
//! 存放的那个函数指针一开始指向一个导入器函数，
//! 第一次被调用时，它会把自己替换成真正的函数。如果
//! 真正的函数导入不了，就会用一个后备函数来
//! 顶替它。对于顺利的情况（函数已经
//! 加载好了）来说这开销很低，但这确实意味着第一次
//! 调用这个函数时会有一些额外开销。在最坏的情况下，多个线程可能
//! 最终都在多余地导入同一个函数。

use crate::ffi::{CStr, c_void};
use crate::ptr::{self, NonNull};
use crate::sync::LazyLock;
use crate::sys::c;

// This uses a static initializer to preload some imported functions.
// The CRT (C runtime) executes static initializers before `main`
// is called (for binaries) and before `DllMain` is called (for DLLs).
//
// It works by contributing a global symbol to the `.CRT$XCT` section.
// The linker builds a table of all static initializer functions.
// The CRT startup code then iterates that table, calling each
// initializer function.
//
// NOTE: User code should instead use .CRT$XCU to reliably run after std's initializer.
// If you're reading this and would like a guarantee here, please
// file an issue for discussion; currently we don't guarantee any functionality
// before main.
// See https://docs.microsoft.com/en-us/cpp/c-runtime-library/crt-initialization?view=msvc-170
#[cfg(target_vendor = "win7")]
#[used]
#[unsafe(link_section = ".CRT$XCT")]
static INIT_TABLE_ENTRY: unsafe extern "C" fn() = init;

/// 预先加载一些导入的函数。
///
/// 注意，这里列出的任何函数都会被无条件地加载到
/// 最终的二进制文件里，不管它们实际上有没有被用到。
///
/// 因此，这里应该只限于那些必须预先加载的 `compat_fn_optional` 函数，
/// 或者任何在实际使用中因为加载太懒（太晚）而
/// 表现出性能下降的函数。
///
/// 目前我们只预先加载 `WaitOnAddress` 和 `WakeByAddressSingle`。
#[cfg(target_vendor = "win7")]
unsafe extern "C" fn init() {
    // In an exe this code is executed before main() so is single threaded.
    // In a DLL the system's loader lock will be held thereby synchronizing
    // access. So the same best practices apply here as they do to running in DllMain:
    // https://docs.microsoft.com/en-us/windows/win32/dlls/dynamic-link-library-best-practices
    //
    // DO NOT do anything interesting or complicated in this function! DO NOT call
    // any Rust functions or CRT functions if those functions touch any global state,
    // because this function runs during global initialization. For example, DO NOT
    // do any dynamic allocation, don't call LoadLibrary, etc.

    // Attempt to preload the synch functions.
    load_synch_functions();
}

/// 辅助宏，用来从字面量和符号名创建 CStr。
macro_rules! ansi_str {
    (sym $ident:ident) => {{ crate::sys::compat::const_cstr_from_bytes(concat!(stringify!($ident), "\0").as_bytes()) }};
    ($lit:literal) => {{ crate::sys::compat::const_cstr_from_bytes(concat!($lit, "\0").as_bytes()) }};
}

/// 在常量上下文里，从一个字节切片创建一个 C 字符串包装。
///
/// 这是一个工具函数，供 [`ansi_str`] 宏使用。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 如果切片不是以空字符结尾，或者含有空字符（最后一项除外），就会 panic
pub(crate) const fn const_cstr_from_bytes(bytes: &'static [u8]) -> &'static CStr {
    if !matches!(bytes.last(), Some(&0)) {
        panic!("A CStr must be null terminated");
    }
    let mut i = 0;
    // At this point `len()` is at least 1.
    while i < bytes.len() - 1 {
        if bytes[i] == 0 {
            panic!("A CStr must not have interior nulls")
        }
        i += 1;
    }
    // SAFETY: The safety is ensured by the above checks.
    unsafe { crate::ffi::CStr::from_bytes_with_nul_unchecked(bytes) }
}

/// 表示一个已加载的模块。
///
/// 注意，std 所依赖的模块不能被卸载。
/// 因此，一个 `Module` 在 std 的整个生存期内始终有效。
#[derive(Copy, Clone)]
pub(in crate::sys) struct Module(NonNull<c_void>);
impl Module {
    /// 尝试获取一个已加载模块的句柄。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这只应该用于在 std 的整个生存期内都存在的模块
    /// （例如 kernel32 和 ntdll）。
    pub unsafe fn new(name: &CStr) -> Option<Self> {
        // SAFETY: A CStr is always null terminated.
        unsafe {
            let module = c::GetModuleHandleA(name.as_ptr().cast::<u8>());
            NonNull::new(module).map(Self)
        }
    }

    /// 尝试加载一个模块句柄。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这只应该用于在 std 的整个生存期内都存在的模块。
    pub unsafe fn load(name: &CStr) -> Option<Self> {
        // SAFETY: A CStr is always null terminated.
        unsafe {
            let module = c::LoadLibraryExA(
                /* lpLibFileName */ name.as_ptr().cast::<u8>(),
                /* hReserved */ ptr::null_mut(),
                /* dwFlags */ c::LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            NonNull::new(module).map(Self)
        }
    }

    // Try to get the address of a function.
    pub fn proc_address(self, name: &CStr) -> Option<NonNull<c_void>> {
        unsafe {
            // SAFETY:
            // `self.0` will always be a valid module.
            // A CStr is always null terminated.
            let proc = c::GetProcAddress(self.0.as_ptr(), name.as_ptr().cast::<u8>());
            // SAFETY: `GetProcAddress` returns None on null.
            proc.map(|p| NonNull::new_unchecked(p as *mut c_void))
        }
    }
}

unsafe impl Send for Module {}
unsafe impl Sync for Module {}

type LazyLoadModule = impl FnOnce() -> Option<Module> + Send + Sync + 'static;

#[define_opaque(LazyLoadModule)]
const fn lazy_load_module(name: &'static CStr) -> LazyLoadModule {
    move || unsafe { Module::load(name) }
}

/// 表示一个已加载的模块。
///
/// 注意，std 所依赖的模块不能被卸载。
/// 因此，一个 `Module` 在 std 的整个生存期内始终有效。
pub(in crate::sys) struct LazyModule(LazyLock<Option<Module>, LazyLoadModule>);
impl LazyModule {
    ///  创建一个模块的延迟加载句柄。
    pub const unsafe fn new(name: &'static CStr) -> Self {
        Self(LazyLock::new(lazy_load_module(name)))
    }

    /// 获取模块句柄，必要时先加载它。
    pub fn load(&self) -> Option<Module> {
        *LazyLock::force(&self.0)
    }
}

/// 加载某个函数；如果加载失败，就改用一个后备实现。
macro_rules! compat_fn_with_fallback {
    (pub static $module:ident: &CStr = $name:expr; $(
        $(#[$meta:meta])*
        $vis:vis fn $symbol:ident($($argname:ident: $argtype:ty),*) -> $rettype:ty $fallback_body:block
    )*) => (
        pub static $module: &CStr = $name;
    $(
        $(#[$meta])*
        pub mod $symbol {
            #[allow(unused_imports)]
            use super::*;
            use crate::mem;
            use crate::ffi::CStr;
            use crate::sync::atomic::{Atomic, AtomicPtr, Ordering};
            use crate::sys::compat::Module;

            type F = unsafe extern "system" fn($($argtype),*) -> $rettype;

            /// `PTR` 里存放的是一个函数指针，它可能指向三个函数之一。
            /// 一开始它是 `load` 函数。
            /// 调用它的时候，它会尝试加载所请求的符号。
            /// 如果成功，`PTR` 就会被设成那个符号的地址。
            /// 如果失败，`PTR` 就会被设成 `fallback`。
            static PTR: Atomic<*mut c_void> = AtomicPtr::new(load as unsafe extern "system" fn($($argname: $argtype),*) -> $rettype as *mut _);

            unsafe extern "system" fn load($($argname: $argtype),*) -> $rettype {
                unsafe {
                    let func = load_from_module(Module::new($module));
                    func($($argname),*)
                }
            }

            fn load_from_module(module: Option<Module>) -> F {
                unsafe {
                    static SYMBOL_NAME: &CStr = ansi_str!(sym $symbol);
                    if let Some(f) = module.and_then(|m| m.proc_address(SYMBOL_NAME)) {
                        PTR.store(f.as_ptr(), Ordering::Relaxed);
                        mem::transmute(f)
                    } else {
                        PTR.store(fallback as unsafe extern "system" fn($($argname: $argtype),*) -> $rettype as *mut _, Ordering::Relaxed);
                        fallback
                    }
                }
            }

            #[allow(unused_variables)]
            unsafe extern "system" fn fallback($($argname: $argtype),*) -> $rettype {
                $fallback_body
            }

            #[inline(always)]
            pub unsafe fn call($($argname: $argtype),*) -> $rettype {
                unsafe {
                    let func: F = mem::transmute(PTR.load(Ordering::Relaxed));
                    func($($argname),*)
                }
            }
        }
        #[allow(unused)]
        $(#[$meta])*
        $vis use $symbol::call as $symbol;
    )*);
    (#[lazy] pub static $module:ident: &CStr = $name:expr; $(
        $(#[$meta:meta])*
        $vis:vis fn $symbol:ident($($argname:ident: $argtype:ty),*) -> $rettype:ty $fallback_body:block
    )*) => (
        pub static $module: &CStr = $name;
    $(
        $(#[$meta])*
        pub mod $symbol {
            #[allow(unused_imports)]
            use super::*;
            use crate::mem;
            use crate::ffi::CStr;
            use crate::sync::atomic::{Atomic, AtomicPtr, Ordering};
            use crate::sys::compat::{LazyModule, Module};

            type F = unsafe extern "system" fn($($argtype),*) -> $rettype;

            /// `PTR` 里存放的是一个函数指针，它可能指向三个函数之一。
            /// 一开始它是 `load` 函数。
            /// 调用它的时候，它会尝试加载所请求的符号。
            /// 如果成功，`PTR` 就会被设成那个符号的地址。
            /// 如果失败，`PTR` 就会被设成 `fallback`。
            static PTR: Atomic<*mut c_void> = AtomicPtr::new(load as unsafe extern "system" fn($($argname: $argtype),*) -> $rettype as *mut _);

            unsafe extern "system" fn load($($argname: $argtype),*) -> $rettype {
                static MODULE: LazyModule = unsafe { LazyModule::new($module) };
                unsafe {
                    let func = load_from_module(MODULE.load());
                    func($($argname),*)
                }
            }

            fn load_from_module(module: Option<Module>) -> F {
                unsafe {
                    static SYMBOL_NAME: &CStr = ansi_str!(sym $symbol);
                    if let Some(f) = module.and_then(|m| m.proc_address(SYMBOL_NAME)) {
                        PTR.store(f.as_ptr(), Ordering::Relaxed);
                        mem::transmute(f)
                    } else {
                        PTR.store(fallback as unsafe extern "system" fn($($argname: $argtype),*) -> $rettype as *mut _, Ordering::Relaxed);
                        fallback
                    }
                }
            }

            #[allow(unused_variables)]
            unsafe extern "system" fn fallback($($argname: $argtype),*) -> $rettype {
                $fallback_body
            }

            #[inline(always)]
            pub unsafe fn call($($argname: $argtype),*) -> $rettype {
                unsafe {
                    let func: F = mem::transmute(PTR.load(Ordering::Relaxed));
                    func($($argname),*)
                }
            }
        }
        $(#[$meta])*
        $vis use $symbol::call as $symbol;
    )*)
}

/// 可选加载的函数。
///
/// 依赖在别处预先加载好的函数。
#[cfg(target_vendor = "win7")]
macro_rules! compat_fn_optional {
    ($(
        $(#[$meta:meta])*
        $vis:vis fn $symbol:ident($($argname:ident: $argtype:ty),*) $(-> $rettype:ty)?;
    )+) => (
        $(
            pub mod $symbol {
                #[allow(unused_imports)]
                use super::*;
                use crate::ffi::c_void;
                use crate::mem;
                use crate::ptr::{self, NonNull};
                use crate::sync::atomic::{Atomic, AtomicPtr, Ordering};

                pub(in crate::sys) static PTR: Atomic<*mut c_void> = AtomicPtr::new(ptr::null_mut());

                type F = unsafe extern "system" fn($($argtype),*) $(-> $rettype)?;

                #[inline(always)]
                pub fn option() -> Option<F> {
                    NonNull::new(PTR.load(Ordering::Relaxed)).map(|f| unsafe { mem::transmute(f) })
                }
            }
            #[inline]
            pub unsafe extern "system" fn $symbol($($argname: $argtype),*) $(-> $rettype)? {
                unsafe { $symbol::option().unwrap()($($argname),*) }
            }
        )+
    )
}

/// 从 "api-ms-win-core-synch-l1-2-0" 加载所有需要的函数。
#[cfg(target_vendor = "win7")]
pub(super) fn load_synch_functions() {
    fn try_load() -> Option<()> {
        use crate::sync::atomic::Ordering;
        const MODULE_NAME: &CStr = c"api-ms-win-core-synch-l1-2-0";
        const WAIT_ON_ADDRESS: &CStr = c"WaitOnAddress";
        const WAKE_BY_ADDRESS_SINGLE: &CStr = c"WakeByAddressSingle";

        // Try loading the library and all the required functions.
        // If any step fails, then they all fail.
        let library = unsafe { Module::new(MODULE_NAME) }?;
        let wait_on_address = library.proc_address(WAIT_ON_ADDRESS)?;
        let wake_by_address_single = library.proc_address(WAKE_BY_ADDRESS_SINGLE)?;

        c::WaitOnAddress::PTR.store(wait_on_address.as_ptr(), Ordering::Relaxed);
        c::WakeByAddressSingle::PTR.store(wake_by_address_single.as_ptr(), Ordering::Relaxed);
        Some(())
    }

    try_load();
}
