#![allow(warnings)] // not used on emscripten

use crate::env;
use crate::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6, ToSocketAddrs};
use crate::sync::atomic::{AtomicUsize, Ordering};

/// 一个本地主机地址，它的端口会由操作系统自动选择。
pub const LOCALHOST_IP4: SocketAddr =
    SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(127, 0, 0, 1), 0));
/// 一个本地主机地址，它的端口会由操作系统自动选择。
pub const LOCALHOST_IP6: SocketAddr =
    SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::new(0, 0, 0, 0, 0, 0, 0, 1), 0, 0, 0));

pub fn sa4(a: Ipv4Addr, p: u16) -> SocketAddr {
    SocketAddr::V4(SocketAddrV4::new(a, p))
}

pub fn sa6(a: Ipv6Addr, p: u16) -> SocketAddr {
    SocketAddr::V6(SocketAddrV6::new(a, p, 0, 0))
}

pub fn tsa<A: ToSocketAddrs>(a: A) -> Result<Vec<SocketAddr>, String> {
    match a.to_socket_addrs() {
        Ok(a) => Ok(a.collect()),
        Err(e) => Err(e.to_string()),
    }
}

pub fn compare_ignore_zoneid(a: &SocketAddr, b: &SocketAddr) -> bool {
    match (a, b) {
        (SocketAddr::V6(a), SocketAddr::V6(b)) => {
            a.ip().segments() == b.ip().segments()
                && a.flowinfo() == b.flowinfo()
                && a.port() == b.port()
        }
        _ => a == b,
    }
}

/// 一个只读的匿名映射，内容是 `len` 个零字节。
///
/// 需要比 `c_int::MAX` 更大的缓冲区的测试会用它来代替
/// `Vec`：这些页面是按需置零的，而且从不会被写入，所以它们一直映射到
/// 共享的零页，这个映射实际上并不会占用 `len` 字节的
/// 物理内存。
#[cfg(all(target_pointer_width = "64", unix))]
pub struct ZeroedMmap {
    ptr: *mut libc::c_void,
    len: usize,
}

#[cfg(all(target_pointer_width = "64", unix))]
impl ZeroedMmap {
    pub fn new(len: usize) -> ZeroedMmap {
        let ptr = unsafe {
            libc::mmap(
                crate::ptr::null_mut(),
                len,
                libc::PROT_READ,
                libc::MAP_PRIVATE | libc::MAP_ANON,
                -1,
                0,
            )
        };
        assert_ne!(ptr, libc::MAP_FAILED, "mmap failed: {}", crate::io::Error::last_os_error());
        ZeroedMmap { ptr, len }
    }
}

#[cfg(all(target_pointer_width = "64", unix))]
impl crate::ops::Deref for ZeroedMmap {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        // SAFETY: the mapping is live for `self.len` readable bytes until `Drop`.
        unsafe { crate::slice::from_raw_parts(self.ptr as *const u8, self.len) }
    }
}

#[cfg(all(target_pointer_width = "64", unix))]
impl Drop for ZeroedMmap {
    fn drop(&mut self) {
        // SAFETY: `ptr`/`len` come from the `mmap` call above and are unmapped once.
        unsafe {
            libc::munmap(self.ptr, self.len);
        }
    }
}

#[test]
#[cfg(not(all(windows, skip_unsupported_miri_tests)))] // Miri has no net support on Windows
fn hostname_smoketest() {
    // Just a smoke test to ensure it can be called.
    let name = crate::net::hostname();
    if cfg!(any(all(windows, not(target_vendor = "win7")), unix)) {
        // At least on Windows and Unix, this should succeed.
        // The `win7` Windows targets do not support it yet though.
        name.unwrap();
    }
}
