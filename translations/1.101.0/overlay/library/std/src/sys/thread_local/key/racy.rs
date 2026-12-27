//! 一种使用有竞争初始化的 `LazyKey` 实现。
//!
//! 遗憾的是，`std` 目前支持的平台中，没有一个允许
//! 在编译时创建 TLS 键。因此我们需要一种延迟创建键的办法。
//! 我们不用 `OnceLock` 这样会阻塞的接口，而是使用有竞争的初始化，它
//! 应该更轻量，而且能避免和其余的
//! `std` 代码形成循环依赖。

use crate::sync::atomic::{Atomic, AtomicUsize, Ordering};

/// 一种用于静态分配的 TLS 键的类型。
///
/// 它基本上就是一个 `LazyLock<Key>`，但避免了阻塞，也避免了
/// 和 `std` 其余部分之间的循环依赖。
pub struct LazyKey {
    /// 内部的静态 TLS 键（内部细节）。
    key: Atomic<usize>,
    /// TLS 值的析构函数。
    dtor: Option<unsafe extern "C" fn(*mut u8)>,
}

/// 一个不太可能作为 TLS 键被返回的哨兵值。
const KEY_SENTVAL: usize = cfg_select! {
    any(target_os = "nto", target_os = "qnx") => {
        // On QNX SDP, 0 is always returned when currently not in use.
        // Using 0 would mean to always create two keys and remove the first
        // one (with value of 0) immediately afterwards.
        libc::PTHREAD_KEYS_MAX + 1
    }
    _ => 0,
};

impl LazyKey {
    pub const fn new(dtor: Option<unsafe extern "C" fn(*mut u8)>) -> LazyKey {
        LazyKey { key: AtomicUsize::new(KEY_SENTVAL), dtor }
    }

    #[inline]
    pub fn force(&self) -> super::Key {
        match self.key.load(Ordering::Acquire) {
            KEY_SENTVAL => self.lazy_init() as super::Key,
            n => n as super::Key,
        }
    }

    #[cold]
    fn lazy_init(&self) -> usize {
        // POSIX allows the key created here to be KEY_SENTVAL, but the compare_exchange
        // below relies on using KEY_SENTVAL as a sentinel value to check who won the
        // race to set the shared TLS key. As far as I know, there is no
        // guaranteed value that cannot be returned as a posix_key_create key,
        // so there is no value we can initialize the inner key with to
        // prove that it has not yet been set. As such, we'll continue using a
        // value of KEY_SENTVAL, but with some gyrations to make sure we have a non-KEY_SENTVAL
        // value returned from the creation routine.
        // FIXME: this is clearly a hack, and should be cleaned up.
        let key1 = super::create(self.dtor);
        let key = if key1 as usize != KEY_SENTVAL {
            key1
        } else {
            let key2 = super::create(self.dtor);
            unsafe {
                super::destroy(key1);
            }
            key2
        };
        rtassert!(key as usize != KEY_SENTVAL);
        match self.key.compare_exchange(
            KEY_SENTVAL,
            key as usize,
            Ordering::Release,
            Ordering::Acquire,
        ) {
            // The CAS succeeded, so we've created the actual key
            Ok(_) => key as usize,
            // If someone beat us to the punch, use their key instead
            Err(n) => unsafe {
                super::destroy(key);
                n
            },
        }
    }
}
