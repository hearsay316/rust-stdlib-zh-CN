//! Apple 平台上的随机数据。
//!
//! `CCRandomGenerateBytes` 会以 `kCCRandomDefault` 为参数调用 `CCRandomCopyBytes`。
//! `CCRandomCopyBytes` 管理一个 CSPRNG（能产生难以预测数据的伪随机数生成器），其种子（生成数据的起点）来自内核的 CSPRNG。
//! 我们用 `CCRandomGenerateBytes` 而不是 `SecCopyBytes`，因为前者可以通过
//! `libSystem`（libc）调用，后者则需要链接 `Security.framework`。
//!
//! 其实也可以用 `arc4random_buf`，但它调用的还是
//! 同一个系统服务，而且 `CCRandomGenerateBytes` 已经确认
//! 符合 App Store 的要求。

pub fn fill_bytes(bytes: &mut [u8]) {
    let ret = unsafe { libc::CCRandomGenerateBytes(bytes.as_mut_ptr().cast(), bytes.len()) };
    assert_eq!(ret, libc::kCCSuccess, "failed to generate random data");
}
