//! 对 `std::env` 模块中基本类型的 UEFI 特有扩展

#![unstable(feature = "uefi_std", issue = "100499")]

use crate::ffi::c_void;
use crate::ptr::NonNull;
use crate::sync::atomic::Ordering;

#[doc(hidden)]
#[cfg(not(test))]
pub mod globals {
    use crate::ffi::c_void;
    use crate::sync::atomic::{Atomic, AtomicBool, AtomicPtr};

    pub static SYSTEM_TABLE: Atomic<*mut c_void> = AtomicPtr::new(crate::ptr::null_mut());
    pub static IMAGE_HANDLE: Atomic<*mut c_void> = AtomicPtr::new(crate::ptr::null_mut());
    // Flag to check if BootServices are still valid.
    // Start with assuming that they are not available
    pub static BOOT_SERVICES_FLAG: Atomic<bool> = AtomicBool::new(false);
}

#[cfg(not(test))]
use globals::*;
#[cfg(test)]
use realstd::os::uefi::env::globals::*;

/// 初始化全局的系统表（System Table）指针和映像句柄（Image Handle）指针。
///
/// 标准库需要访问 UEFI 系统表（System Table）和应用程序映像句柄（Application Image Handle）
/// 才能工作。它们是通过应用程序的入口点提供给 UEFI 应用程序的。通过
/// 调用 `init_globals()`，这些指针会被标准库保留下来，供以后使用。
/// 因此，在使用任何标准库服务之前都必须调用这个函数。
///
/// 这些指针永远不会暴露给这个应用程序之外的任何实体，并且保证
/// 一旦应用程序退出，这些指针就永远不会再被解引用。
///
/// 调用者必须保证这些指针在这个
/// 应用程序的整个生命周期内都是有效的。特别是，一定不能退出 UEFI 启动服务（Boot Services），当一个带
/// 标准库的应用程序还被加载着时。
///
/// # <a id="safety"></a>安全要求
/// 调用这个函数多次会 panic。
pub(crate) unsafe fn init_globals(handle: NonNull<c_void>, system_table: NonNull<c_void>) {
    IMAGE_HANDLE
        .compare_exchange(
            crate::ptr::null_mut(),
            handle.as_ptr(),
            Ordering::Release,
            Ordering::Acquire,
        )
        .unwrap();
    SYSTEM_TABLE
        .compare_exchange(
            crate::ptr::null_mut(),
            system_table.as_ptr(),
            Ordering::Release,
            Ordering::Acquire,
        )
        .unwrap();
    BOOT_SERVICES_FLAG.store(true, Ordering::Release)
}

/// 获取系统表（SystemTable）指针。
///
/// 如果你想使用 `BootServices`，请使用 [`boot_services`]，因为它会做一些
/// 额外的检查。
///
/// 注意：如果没有初始化系统表或映像句柄，这个函数会 panic。
pub fn system_table() -> NonNull<c_void> {
    try_system_table().unwrap()
}

/// 获取映像句柄（ImageHandle）指针。
///
/// 注意：如果没有初始化系统表或映像句柄，这个函数会 panic。
pub fn image_handle() -> NonNull<c_void> {
    try_image_handle().unwrap()
}

/// 获取启动服务（BootServices）指针。
///
/// 这个函数还会检查 `ExitBootServices` 是否已经被调用过。
pub fn boot_services() -> Option<NonNull<c_void>> {
    if BOOT_SERVICES_FLAG.load(Ordering::Acquire) {
        let system_table: NonNull<r_efi::efi::SystemTable> = try_system_table()?.cast();
        let boot_services = unsafe { (*system_table.as_ptr()).boot_services };
        NonNull::new(boot_services).map(|x| x.cast())
    } else {
        None
    }
}

/// 获取系统表（SystemTable）指针。
///
/// 这个函数主要是为不能 panic 的场合准备的。
pub(crate) fn try_system_table() -> Option<NonNull<c_void>> {
    NonNull::new(SYSTEM_TABLE.load(Ordering::Acquire))
}

/// 获取系统句柄（SystemHandle）指针。
///
/// 这个函数主要是为不能 panic 的场合准备的。
pub(crate) fn try_image_handle() -> Option<NonNull<c_void>> {
    NonNull::new(IMAGE_HANDLE.load(Ordering::Acquire))
}

pub(crate) fn disable_boot_services() {
    BOOT_SERVICES_FLAG.store(false, Ordering::Release)
}
