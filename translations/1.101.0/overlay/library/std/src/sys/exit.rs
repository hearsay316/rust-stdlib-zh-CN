cfg_select! {
    target_os = "linux" => {
        /// 针对 <https://github.com/rust-lang/rust/issues/126600> 的缓解措施
        ///
        /// 在 glibc 上，已经观察到 `libc::exit` 并不总是线程安全的。
        /// 目前还不清楚这是一个 glibc 的 bug，还是标准允许的行为。
        /// 为了缓解这个问题，我们确保只有一个
        /// Rust 线程会调用 `libc::exit`（或者从 `main` 返回），办法是在调用
        /// `libc::exit`（或者从 `main` 返回）之前先调用这个函数。
        ///
        /// 严格来说，这并不足以保证健全性，因为其他直接调用
        /// `libc::exit` 的代码仍然会与之竞争。
        ///
        /// *这个函数本身并不调用 `libc::exit`。* 这样它也可以
        /// 用来保护从 `main` 返回这件事。
        ///
        /// 在一个进程里，这个函数只会在第一次被调用时返回。
        ///
        /// * 如果在第一次调用的同一个线程上再次调用它，它会中止程序。
        /// * 如果在另一个线程上再次调用它，它会在循环里等待
        ///   （等待进程退出）。
        pub fn unique_thread_exit() {
            use crate::ffi::c_int;
            use crate::ptr;
            use crate::sync::atomic::AtomicPtr;
            use crate::sync::atomic::Ordering::{Acquire, Relaxed};

            static EXITING_THREAD_ID: AtomicPtr<c_int> = AtomicPtr::new(ptr::null_mut());

            // We use the address of `errno` as a cheap and safe way to identify
            // threads. As the C standard mandates that `errno` must have thread
            // storage duration, we can rely on its address not changing over the
            // lifetime of the thread. Additionally, accesses to `errno` are
            // async-signal-safe, so this function is available in all imaginable
            // circumstances.
            let this_thread_id = crate::sys::io::errno_location();
            match EXITING_THREAD_ID.compare_exchange(
                ptr::null_mut(),
                this_thread_id,
                Acquire,
                Relaxed,
            ) {
                Ok(_) => {
                    // This is the first thread to call `unique_thread_exit`,
                    // and this is the first time it is called. Continue exiting.
                }
                Err(exiting_thread_id) if exiting_thread_id == this_thread_id => {
                    // This is the first thread to call `unique_thread_exit`,
                    // but this is the second time it is called.
                    // Abort the process.
                    core::panicking::panic_nounwind("std::process::exit called re-entrantly")
                }
                Err(_) => {
                    // This is not the first thread to call `unique_thread_exit`.
                    // Pause until the process exits.
                    loop {
                        // Safety: libc::pause is safe to call.
                        unsafe {
                            libc::pause();
                        }
                    }
                }
            }
        }
    }
    _ => {
        /// 针对 <https://github.com/rust-lang/rust/issues/126600> 的缓解措施
        ///
        /// 这个平台上***没有***实现缓解措施，要么是因为这个平台
        /// 不受影响，要么是因为还没有为这个平台实现缓解措施。
        #[cfg_attr(any(test, doctest), expect(dead_code))]
        pub fn unique_thread_exit() {
            // Mitigation not required on platforms where `exit` is thread-safe.
        }
    }
}

#[cfg(not(test))]
cfg_select! {
    any(target_family = "unix", target_os = "wasi") => {
        // Used by rustc for checking the definitions of other function with the same symbol names
        //
        // See the `invalid_runtime_symbols_definitions` lint.
        mod runtime_symbols {
            unsafe extern "C" {
                #[rustc_canonical_symbol]
                fn exit(status: core::ffi::c_int) -> !;
            }
        }
    }
    _ => {}
}

pub fn exit(code: i32) -> ! {
    cfg_select! {
        target_os = "hermit" => unsafe { hermit_abi::exit(code) },
        target_os = "linux" => unsafe {
            unique_thread_exit();
            libc::exit(code)
        },
        target_os = "motor" => moto_rt::process::exit(code),
        all(target_vendor = "fortanix", target_env = "sgx") => {
            crate::sys::pal::abi::exit_with_code(code as _)
        }
        target_os = "solid_asp3" => {
            rtabort!("exit({}) called", code)
        }
        target_os = "teeos" => {
            let _ = code;
            rtabort!("TA should not call `exit`")
        }
        target_os = "uefi" => {
            use r_efi::base::Status;

            use crate::os::uefi::env;

            if let (Some(boot_services), Some(handle)) =
                (env::boot_services(), env::try_image_handle())
            {
                let boot_services = boot_services.cast::<r_efi::efi::BootServices>();
                let _ = unsafe {
                    ((*boot_services.as_ptr()).exit)(
                        handle.as_ptr(),
                        Status::from_usize(code as usize),
                        0,
                        crate::ptr::null_mut(),
                    )
                };
            }
            crate::intrinsics::abort_immediate()
        }
        any(target_family = "unix", target_os = "wasi", target_os = "web") => unsafe {
            libc::exit(code as crate::ffi::c_int)
        },
        target_os = "vexos" => {
            let _ = code;

            unsafe {
                vex_sdk::vexSystemExitRequest();

                loop {
                    vex_sdk::vexTasksRun();
                }
            }
        }
        target_os = "windows" => unsafe { crate::sys::pal::c::ExitProcess(code as u32) },
        target_os = "xous" => crate::os::xous::ffi::exit(code as u32),
        _ => {
            let _ = code;
            crate::intrinsics::abort_immediate()
        }
    }
}
