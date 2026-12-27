//! 随机值生成。
//!
//! 这个模块提供了两个用于生成随机数的底层接口：
//! * [`Rng`] trait 抽象了所有的随机数生成器（RNG），
//!   打算用在所有由标准库来选择 RNG 的场合；
//!   用户。它提供了 [`fill_bytes`](Rng::fill_bytes) 方法，用来把
//!   一个 [`u8`] 缓冲区填满新生成的随机数据。
//! * [`SystemRng`] 实现 [`Rng`] trait 的方式是，在每次调用时
//!   向操作系统请求密码学安全的随机数据，调用的是
//!   `fill_bytes`。
//!
//! 将来，这个模块可能会加入更高层的接口，例如从分布中
//! 采样。在那之前，`fill_bytes` 的使用者应该
//! 注意，在用填充好的字节缓冲区创建
//! 另一个类型的实例时，避免采样偏差。特别是，取模运算**并不**
//! 适合用来约束一个无约束数字的范围：
//! ```compile_fail
//! let mut buf = [0; 2];
//! rng.fill_bytes(&mut buf);
//! // 💀 **DO NOT DO THIS** 💀
//! // Numbers below ca. 22000 will be twice as likely.
//! let very_bad_random_number = u16::from_ne_bytes(buf) % 45000;
//! ```
//!
//! # <a id="examples"></a>示例
//!
//! 生成一个以文本表示的 [版本 4/变体 1 UUID][version 4/variant 1 UUID]：
//! ```
//! #![feature(random)]
//!
//! use std::random::{Rng, SystemRng};
//!
//! fn uuid(rng: &mut impl Rng) -> String {
//!     let mut buf = [0; 16];
//!     rng.fill_bytes(&mut buf);
//!     // Use little-endian to make the result reproducible across architectures.
//!     let bits = u128::from_le_bytes(buf);
//!     let g1 = (bits >> 96) as u32;
//!     let g2 = (bits >> 80) as u16;
//!     let g3 = (0x4000 | (bits >> 64) & 0x0fff) as u16;
//!     let g4 = (0x8000 | (bits >> 48) & 0x3fff) as u16;
//!     let g5 = (bits & 0xffffffffffff) as u64;
//!     format!("{g1:08x}-{g2:04x}-{g3:04x}-{g4:04x}-{g5:012x}")
//! }
//!
//! println!("{}", uuid(&mut SystemRng));
//! ```
//!
//! [version 4/variant 1 UUID]: https://en.wikipedia.org/wiki/Universally_unique_identifier#Version_4_(random)

#[unstable(feature = "random", issue = "130703")]
pub use core::random::*;

use crate::sys::random as sys;

/// 系统随机数生成器。
///
/// 它向系统请求适合用于密码学目的的随机数据，
/// 例如密钥生成。如果你关心安全性，请查阅下面的平台
/// 文档，了解你的目标平台提供的具体保证。
///
/// 这个来源提供的随机性质量很高，这意味着
/// 它在某些目标平台上可能相当慢。如果你需要大量的随机数，
/// 而又不关心安全性，你可能需要考虑使用另一个
/// 随机数生成器。话虽如此，`std` 会尝试使用系统上
/// 能提供强安全性的最快来源。自定义的随机
/// 数生成器在几乎所有情况下安全属性都比
/// `SystemRng` 弱。
///
/// # <a id="blocking"></a>阻塞
///
/// 底层的系统调用可能会阻塞调用它的线程，直到系统中
/// 有足够的[熵][entropy]来给一个过程式随机数
/// 生成器播种。这通常只在程序紧接着
/// 系统启动之后就运行时才需要担心。
///
/// # <a id="panicking"></a>可能引发 panic 的情况
///
/// 调用 `fill_bytes` 会 panic，如果系统无法提供所需的
/// 随机数据。由于上面描述的阻塞行为，这在几乎所有情况下都是一种
/// 永久性的状况，意味着系统缺乏
/// 收集熵所需的设施（硬件或软件）。
/// 非嵌入式系统通常不受这个限制的影响。
///
/// [entropy]: https://en.wikipedia.org/wiki/Entropy_(information_theory)
///
/// # <a id="underlying-sources"></a>底层的来源
///
/// 平台                    | 来源
/// -----------------------|---------------------------------------------------------------
/// Linux                  | 在轮询过 `/dev/random` 之后，使用 [`getrandom`] 或 [`/dev/urandom`]
/// Windows                | [`ProcessPrng`](https://learn.microsoft.com/en-us/windows/win32/seccng/processprng)
/// Apple                  | `CCRandomGenerateBytes`
/// DragonFly              | [`arc4random_buf`](https://man.dragonflybsd.org/?command=arc4random)
/// ESP-IDF                | [`esp_fill_random`](https://docs.espressif.com/projects/esp-idf/en/latest/esp32/api-reference/system/random.html#_CPPv415esp_fill_randomPv6size_t)
/// FreeBSD                | [`arc4random_buf`](https://man.freebsd.org/cgi/man.cgi?query=arc4random)
/// Fuchsia                | [`cprng_draw`](https://fuchsia.dev/reference/syscalls/cprng_draw)
/// Haiku                  | `arc4random_buf`
/// Illumos                | [`arc4random_buf`](https://www.illumos.org/man/3C/arc4random)
/// NetBSD                 | [`arc4random_buf`](https://man.netbsd.org/arc4random.3)
/// OpenBSD                | [`arc4random_buf`](https://man.openbsd.org/arc4random.3)
/// Solaris                | [`arc4random_buf`](https://docs.oracle.com/cd/E88353_01/html/E37843/arc4random-3c.html)
/// Vita                   | `arc4random_buf`
/// Hermit                 | `read_entropy`
/// Horizon, Cygwin, Redox | `getrandom`
/// AIX, Hurd, QNX         | `/dev/urandom`
/// RTEMS                  | [`arc4random_buf`](https://docs.rtems.org/branches/main/bsp-howto/getentropy.html)
/// SGX                    | [`rdrand`](https://en.wikipedia.org/wiki/RDRAND)
/// SOLID                  | `SOLID_RNG_SampleRandomBytes`
/// TEEOS                  | `TEE_GenerateRandom`
/// UEFI                   | [`EFI_RNG_PROTOCOL`](https://uefi.org/specs/UEFI/2.10/37_Secure_Technologies.html#random-number-generator-protocol)
/// VxWorks                | 在等待 `randSecure` 变成就绪之后使用 `randABytes`
/// WASIp1                 | [`random_get`](https://github.com/WebAssembly/WASI/blob/wasi-0.1/preview1/docs.md#-random_getbuf-pointeru8-buf_len-size---result-errno)
/// WASIp2                 | [`get-random-bytes`]
/// WASIp3                 | [`get-random-bytes`]
/// ZKVM                   | `sys_rand`
///
/// 注意，所使用的来源可能会随时间改变。
///
/// 请查阅你所支持的目标平台上底层操作的
/// 文档，以确定它们是否提供了你想要的特定性质，
/// 例如支持在虚拟机 fork 操作时重新播种。
///
/// [`getrandom`]: https://www.man7.org/linux/man-pages/man2/getrandom.2.html
/// [`/dev/urandom`]: https://www.man7.org/linux/man-pages/man4/random.4.html
/// [`get-random-bytes`]: https://github.com/WebAssembly/WASI/blob/main/proposals/random/imports.md#get-random-bytes-func
///
/// # <a id="examples"></a>示例
///
/// 用随机字节填充一个缓冲区
/// ```
/// #![feature(random)]
///
/// use std::random::{Rng, SystemRng};
///
/// let mut buf = [0; 16];
/// SystemRng.fill_bytes(&mut buf);
/// dbg!(buf);
/// ```
#[doc(alias = "getrandom", alias = "getentropy", alias = "arc4random")]
#[derive(Default, Debug, Clone, Copy)]
#[unstable(feature = "random", issue = "130703")]
pub struct SystemRng;

#[unstable(feature = "random", issue = "130703")]
impl Rng for SystemRng {
    fn fill_bytes(&mut self, bytes: &mut [u8]) {
        sys::fill_bytes(bytes)
    }
}

/// 用默认的随机来源从一个分布中生成一个随机值。
///
/// 这是 `dist.sample(&mut SystemRng)` 的一个便捷函数，它会按照
/// 底层 [`Distribution`] trait 实现的相同分布来采样。请参阅 [`SystemRng`]
/// 的文档，了解更多关于随机性是怎样获取的信息。
///
/// # <a id="examples"></a>示例
///
/// 生成一个以文本表示的 [版本 4/变体 1 UUID][version 4/variant 1 UUID]：
/// ```
/// #![feature(random)]
///
/// use std::random::random;
///
/// let bits: u128 = random(..);
/// let g1 = (bits >> 96) as u32;
/// let g2 = (bits >> 80) as u16;
/// let g3 = (0x4000 | (bits >> 64) & 0x0fff) as u16;
/// let g4 = (0x8000 | (bits >> 48) & 0x3fff) as u16;
/// let g5 = (bits & 0xffffffffffff) as u64;
/// let uuid = format!("{g1:08x}-{g2:04x}-{g3:04x}-{g4:04x}-{g5:012x}");
/// println!("{uuid}");
/// ```
///
/// [version 4/variant 1 UUID]: https://en.wikipedia.org/wiki/Universally_unique_identifier#Version_4_(random)
#[unstable(feature = "random", issue = "130703")]
pub fn random<T>(dist: impl Distribution<T>) -> T {
    dist.sample(&mut SystemRng)
}
