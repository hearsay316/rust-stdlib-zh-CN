//! 通过 `getentropy` 生成随机数据。
//!
//! 从第 8 版（2024 年）开始，POSIX 规范要求必须提供
//! `getentropy` 函数，它往一个切片里填入随机数据（最多 `GETENTROPY_MAX` 字节，
//! 在所有已知平台上都是 256）。遗憾的是，它
//! 只是用来给别的 CPRNG 提供种子的，而我们没有 CPRNG，所以我们只在
//! `arc4random_buf` 及其同类函数不可用或者不安全的地方使用它（目前
//! 只有 Emscripten 是这种情况）。

pub fn fill_bytes(bytes: &mut [u8]) {
    // GETENTROPY_MAX isn't defined yet on most platforms, but it's mandated
    // to be at least 256, so just use that as limit.
    for chunk in bytes.chunks_mut(256) {
        let r = unsafe { libc::getentropy(chunk.as_mut_ptr().cast(), chunk.len()) };
        assert_ne!(r, -1, "failed to generate random data");
    }
}
