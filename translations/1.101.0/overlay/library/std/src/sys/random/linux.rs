//! 使用 Linux 内核生成随机数据。
//!
//! Linux 上最早引入的随机数据接口是
//! `/dev/random` 和 `/dev/urandom` 这两个特殊文件。由于在 chroot 环境里路径可能变得
//! 无法访问，文件描述符也可能用完，
//! 所以光靠它们还不足以给用户空间提供一个可靠的随机源；
//! 因此当 OpenBSD 5.6 引入 `getentropy` 系统调用时，Linux 3.17 也
//! 推出了自己的 `getrandom` 系统调用来与之对应。[^1] 遗憾的是，即使我们
//! 支持的最低版本已经足够高，我们仍然不能依赖
//! 这个系统调用一定可用，因为它在 `seccomp` 里默认是被屏蔽的。
//!
//! 因此问题在于该使用哪一种随机源。从历史上看，
//! 内核里有两个随机数池：阻塞池和非阻塞池。
//! 阻塞池用熵估计来限制可用的
//! 字节数；而非阻塞池一旦通过阻塞
//! 池完成初始化，就用一个 CPRNG（密码学安全的伪随机数生成器）返回无限多的随机字节。然而，对于一个
//! 足够强的 CPRNG 来说，熵估计对安全性并没有多大
//! 贡献，反而是实施 DoS 攻击（拒绝服务攻击）的绝佳途径。因此，
//! 阻塞池在内核 5.6 版本中被移除了。[^2] 不过那个补丁并没有
//! 神奇地提升非阻塞池的质量，所以即使是在更老的内核版本中，我们也可以
//! 放心地认为它足够强，并且
//! 无条件地使用它。
//!
//! 还有一点需要考虑：非阻塞池在
//! 启动早期并不总是已经初始化好的。我们希望
//! `SystemRng` 的输出具有最好的随机性质量，所以我们干脆等到它初始化完成。
//! 但在生成 `HashMap` 的键时，这种做法就成了
//! 潜在的死锁来源，因为额外的熵可能只有在程序
//! 得以向前推进之后才会产生。在这种情况下，我们就直接使用
//! 系统当时能拿到的最好的随机数据。
//!
//! 所以结论是：我们总是想要非阻塞池的输出，但
//! 可能需要等到它初始化完成。`getrandom` 的默认行为
//! 就是等到非阻塞池初始化完成之后再从那里取数，
//! 所以如果 `getrandom` 可用，我们就用它的默认行为来生成这些字节。但对于
//! `HashMap`，我们需要指定 `GRND_INSECURE` 标志，可这个标志
//! 要到内核 5.6 版本才提供。因此，如果我们检测到
//! 这个标志不受支持，就改试 `GRND_NONBLOCK`，而它只有在
//! 随机数池已经初始化时才会成功。如果没有初始化，我们就退回到通过文件
//! 访问的办法。
//!
//! `/dev/urandom` 的行为和 `getrandom` 正好相反：它总是会
//! 给出数据，即使随机数池还没有初始化。对于生成 `HashMap` 的
//! 键来说，这无关紧要，所以我们可以直接使用它。但对于安全敏感的数据，
//! 我们需要等到初始化完成，为此可以用 `poll` 去轮询
//! `/dev/random`。
//!
//! 简而言之（TLDR）：我们的后备策略是：
//!
//! 安全敏感的数据                               | `HashMap` 的键
//! //--------------------------------------------|------------------
//! getrandom(0)                                 | getrandom(GRND_INSECURE)
//! poll("/dev/random") && read("/dev/urandom")  | getrandom(GRND_NONBLOCK)
//!                                             | read("/dev/urandom")
//!
//! [^1]: <https://lwn.net/Articles/606141/>
//! [^2]: <https://lwn.net/Articles/808575/>
//!
// FIXME(in 2040 or so): once the minimum kernel version is 5.6, remove the
// `GRND_NONBLOCK` fallback and use `/dev/random` instead of `/dev/urandom`
// when secure data is required.

use crate::fs::File;
use crate::io::Read;
use crate::os::fd::AsRawFd;
use crate::sync::OnceLock;
use crate::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use crate::sync::atomic::{Atomic, AtomicBool};
use crate::sys::io::errno;
use crate::sys::pal::weak::syscall;

fn getrandom(mut bytes: &mut [u8], insecure: bool) {
    // A weak symbol allows interposition, e.g. for perf measurements that want to
    // disable randomness for consistency. Otherwise, we'll try a raw syscall.
    // (`getrandom` was added in glibc 2.25, musl 1.1.20, android API level 28)
    syscall!(
        fn getrandom(
            buffer: *mut libc::c_void,
            length: libc::size_t,
            flags: libc::c_uint,
        ) -> libc::ssize_t;
    );

    static GETRANDOM_AVAILABLE: Atomic<bool> = AtomicBool::new(true);
    static GRND_INSECURE_AVAILABLE: Atomic<bool> = AtomicBool::new(true);
    static URANDOM_READY: Atomic<bool> = AtomicBool::new(false);
    static DEVICE: OnceLock<File> = OnceLock::new();

    if GETRANDOM_AVAILABLE.load(Relaxed) {
        loop {
            if bytes.is_empty() {
                return;
            }

            let flags = if insecure {
                if GRND_INSECURE_AVAILABLE.load(Relaxed) {
                    libc::GRND_INSECURE
                } else {
                    libc::GRND_NONBLOCK
                }
            } else {
                0
            };

            let ret = unsafe { getrandom(bytes.as_mut_ptr().cast(), bytes.len(), flags) };
            if ret != -1 {
                bytes = &mut bytes[ret as usize..];
            } else {
                match errno() {
                    libc::EINTR => continue,
                    // `GRND_INSECURE` is not available, try
                    // `GRND_NONBLOCK`.
                    libc::EINVAL if flags == libc::GRND_INSECURE => {
                        GRND_INSECURE_AVAILABLE.store(false, Relaxed);
                        continue;
                    }
                    // The pool is not initialized yet, fall back to
                    // /dev/urandom for now.
                    libc::EAGAIN if flags == libc::GRND_NONBLOCK => break,
                    // `getrandom` is unavailable or blocked by seccomp.
                    // Don't try it again and fall back to /dev/urandom.
                    libc::ENOSYS | libc::EPERM => {
                        GETRANDOM_AVAILABLE.store(false, Relaxed);
                        break;
                    }
                    other => {
                        panic!("failed to generate random data: errno={other:?}, flags={flags:?}")
                    }
                }
            }
        }
    }

    // When we want cryptographic strength, we need to wait for the CPRNG-pool
    // to become initialized. Do this by polling `/dev/random` until it is ready.
    if !insecure {
        if !URANDOM_READY.load(Acquire) {
            let random = File::open("/dev/random").expect("failed to open /dev/random");
            let mut fd = libc::pollfd { fd: random.as_raw_fd(), events: libc::POLLIN, revents: 0 };

            while !URANDOM_READY.load(Acquire) {
                let ret = unsafe { libc::poll(&mut fd, 1, -1) };
                match ret {
                    1 => {
                        assert_eq!(fd.revents, libc::POLLIN);
                        URANDOM_READY.store(true, Release);
                        break;
                    }
                    -1 if errno() == libc::EINTR => continue,
                    _ => panic!("poll(\"/dev/random\") failed"),
                }
            }
        }
    }

    DEVICE
        .get_or_try_init(|| File::open("/dev/urandom"))
        .and_then(|mut dev| dev.read_exact(bytes))
        .expect("failed to generate random data");
}

pub fn fill_bytes(bytes: &mut [u8]) {
    getrandom(bytes, false);
}

pub fn hashmap_random_keys() -> (u64, u64) {
    let mut bytes = [0; 16];
    getrandom(&mut bytes, true);
    let k1 = u64::from_ne_bytes(bytes[..8].try_into().unwrap());
    let k2 = u64::from_ne_bytes(bytes[8..].try_into().unwrap());
    (k1, k2)
}
