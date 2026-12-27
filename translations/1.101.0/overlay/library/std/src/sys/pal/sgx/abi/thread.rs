use fortanix_sgx_abi::Tcs;

/// 获取当前线程的 ID。保证这个 ID 在
/// 飞地里所有正在运行的线程中是唯一的，并且保证
/// 在这个线程的整个生存期内保持不变。更具体地说，在 SGX 上，
/// 这个 ID 和 TCS 的地址是一一对应的。
#[unstable(feature = "sgx_platform", issue = "56975")]
pub fn current() -> Tcs {
    unsafe extern "C" {
        fn get_tcs_addr() -> *mut u8;
    }
    let addr = unsafe { get_tcs_addr() };
    match Tcs::new(addr) {
        Some(tcs) => tcs,
        None => rtabort!("TCS must not be placed at address zero (this is a linker error)"),
    }
}
