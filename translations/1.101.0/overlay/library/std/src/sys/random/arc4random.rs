//! 用 `arc4random_buf` 生成随机数据。
//!
//! 和它的名字相反，`arc4random` 实际上已经不再使用那个漏洞百出的
//! RC4 密码算法了，至少在现代系统上不再使用，而是使用类似
//! ChaCha20 这样的算法，并不断地从操作系统获取新的种子。这使它成为
//! 大量获取密码学安全数据的理想来源，而这
//! 正是我们为 `SystemRng` 所需要的。遗憾的是，并不是所有
//! UNIX 系统上都有它，最突出的是 Linux（直到最近才有，而它只是
//! `getrandom` 的一层包装。既然我们反正都需要直接接入 `getrandom`，
//! `HashMap` 的键也是这样，所以我们就保留了自己的版本）。

#[cfg(not(target_os = "vita"))]
use libc::arc4random_buf;

// FIXME: move this to libc
#[cfg(target_os = "vita")] // See https://github.com/vitasdk/newlib/blob/b89e5bc183b516945f9ee07eef483ecb916e45ff/newlib/libc/include/stdlib.h#L74
unsafe extern "C" {
    fn arc4random_buf(buf: *mut core::ffi::c_void, nbytes: libc::size_t);
}

pub fn fill_bytes(bytes: &mut [u8]) {
    unsafe { arc4random_buf(bytes.as_mut_ptr().cast(), bytes.len()) }
}
