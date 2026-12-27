//! 对时间的量化计量。
//!
//! # <a id="examples"></a>示例
//!
//! 创建新的 [`Duration`] 有好几种办法：
//!
//! ```
//! # use std::time::Duration;
//! let five_seconds = Duration::from_secs(5);
//! assert_eq!(five_seconds, Duration::from_millis(5_000));
//! assert_eq!(five_seconds, Duration::from_micros(5_000_000));
//! assert_eq!(five_seconds, Duration::from_nanos(5_000_000_000));
//!
//! let ten_seconds = Duration::from_secs(10);
//! let seven_nanos = Duration::from_nanos(7);
//! let total = ten_seconds + seven_nanos;
//! assert_eq!(total, Duration::new(10, 7));
//! ```
//!
//! 用 [`Instant`] 来计算一个函数运行了多久：
//!
//! ```ignore (incomplete)
//! let now = Instant::now();
//!
//! // Calling a slow function, it may take a while
//! slow_function();
//!
//! let elapsed_time = now.elapsed();
//! println!("Running slow_function() took {} seconds.", elapsed_time.as_secs());
//! ```

#![stable(feature = "time", since = "1.3.0")]

use core::num::niche_types::Nanoseconds;
#[stable(feature = "time", since = "1.3.0")]
pub use core::time::Duration;
#[stable(feature = "duration_checked_float", since = "1.66.0")]
pub use core::time::TryFromFloatSecsError;

use crate::error::Error;
use crate::fmt;
use crate::ops::{Add, AddAssign, Sub, SubAssign};
use crate::sys::{FromInner, IntoInner, time};

const NANOS_PER_SEC: u32 = 1_000_000_000;

pub(crate) mod ops {
    use core::num::niche_types::Nanoseconds;

    use super::{Duration, NANOS_PER_SEC};

    type Timeval = (i64, Nanoseconds);

    pub(crate) fn add((secs, nanos): Timeval, dur: Duration) -> Option<Timeval> {
        let mut secs = secs.checked_add_unsigned(dur.as_secs())?;

        // Nanosecond calculations can't overflow because `Nanoseconds` can only
        // represent values lower than 1B, hence this sum must be lower than 2B.
        let mut nanos = dur.subsec_nanos() + nanos.as_inner();
        if nanos >= NANOS_PER_SEC {
            nanos -= NANOS_PER_SEC;
            secs = secs.checked_add(1)?;
        }

        let nanos = unsafe { Nanoseconds::new_unchecked(nanos) };
        Some((secs, nanos))
    }

    pub(crate) fn sub((secs, nanos): Timeval, dur: Duration) -> Option<Timeval> {
        let mut secs = secs.checked_sub_unsigned(dur.as_secs())?;

        // The value represented by `Nanoseconds` is always lower than 1B, hence
        // this subtraction cannot wrap.
        let mut nanos = nanos.as_inner() as i32 - dur.subsec_nanos() as i32;
        if nanos < 0 {
            nanos += NANOS_PER_SEC as i32;
            secs = secs.checked_sub(1)?;
        }

        let nanos = unsafe { Nanoseconds::new_unchecked(nanos as u32) };
        Some((secs, nanos))
    }

    pub(crate) fn diff(from: Timeval, to: Timeval) -> Result<Duration, Duration> {
        let mut nanos = from.1.as_inner() as i32 - to.1.as_inner() as i32;
        if from.0 > to.0 {
            let mut secs = from.0.wrapping_sub(to.0).cast_unsigned();
            if nanos < 0 {
                nanos += NANOS_PER_SEC as i32;
                secs -= 1;
            }

            Ok(Duration::new(secs, nanos as u32))
        } else if from.0 == to.0 {
            if nanos >= 0 {
                Ok(Duration::new(0, nanos as u32))
            } else {
                Err(Duration::new(0, (-nanos) as u32))
            }
        } else {
            // `to` is definitely smaller than `from`. Continue as if `to` and
            // `from` were flipped in the subtraction.
            let mut secs = to.0.wrapping_sub(from.0).cast_unsigned();
            nanos = -nanos;

            if nanos < 0 {
                nanos += NANOS_PER_SEC as i32;
                secs -= 1;
            }

            Err(Duration::new(secs, nanos as u32))
        }
    }
}

/// 对一个单调不减（只会往前走、不会倒退）的时钟的一次读数。
/// 它是不透明（看不到内部实现）的类型，只有和 [`Duration`] 配合才有用。
///
/// 只要没有遇到[平台 bug][platform bugs]，时刻（instant）就保证不会早于之前
/// 测量到的任何时刻。时刻常用来做这类事情：测量
/// 性能基准测试，或者给一个操作计时。
///
/// 不过要注意，并**不**保证时刻是**稳定均匀的**。换
/// 句话说，底层时钟每一“滴答”的长度可能不一样（比如
/// 有的秒会比别的秒长）。时刻可能向前跳，或者
/// 出现时间膨胀（变慢或者变快），但它永远不会
/// 倒退。
/// 作为“不做保证”的一部分，系统挂起（电脑睡眠）的时间算不算在
/// 已流逝的时间里，也没有规定。这种行为在不同平台和不同 Rust 版本上各不相同。
///
/// 时刻是不透明（看不到内部实现）的类型，只能拿时刻和时刻相互比较。
/// 没有什么方法能从一个时刻里取出“秒数”。相反，它只能
/// 可以用来测量两个时刻之间的时长（或者比较两个
/// 时刻的先后）。
///
/// 举例：
///
/// ```no_run
/// use std::time::{Duration, Instant};
/// use std::thread::sleep;
///
/// fn main() {
///    let now = Instant::now();
///
///    // we sleep for 2 seconds
///    sleep(Duration::new(2, 0));
///    // it prints '2'
///    println!("{}", now.elapsed().as_secs());
/// }
/// ```
///
/// [platform bugs]: Instant#monotonicity
///
/// # <a id="underlying-system-calls"></a>底层使用的系统调用
///
/// 下面这些系统调用[目前][currently]被 `now()` 用来查出
/// 当前的时间：
///
/// |  平台 |               系统调用                                            |
/// |-----------|----------------------------------------------------------------------|
/// | SGX       | [`insecure_time` usercall]。更多信息见[SGX 中的计时][timekeeping in SGX] |
/// | UNIX      | 用 `CLOCK_MONOTONIC` 调用 [clock_gettime]                               |
/// | WASI      | 用 `CLOCK_MONOTONIC` 调用 [clock_gettime]                               |
/// | Darwin    | 用 `CLOCK_UPTIME_RAW` 调用 [clock_gettime]                              |
/// | VXWorks   | 用 `CLOCK_MONOTONIC` 调用 [clock_gettime]                               |
/// | SOLID     | `get_tim`                                                            |
/// | Windows   | [QueryPerformanceCounter]                                            |
///
/// [currently]: crate::io#platform-specific-behavior
/// [QueryPerformanceCounter]: https://docs.microsoft.com/en-us/windows/win32/api/profileapi/nf-profileapi-queryperformancecounter
/// [`insecure_time` usercall]: https://edp.fortanix.com/docs/api/fortanix_sgx_abi/struct.Usercalls.html#method.insecure_time
/// [timekeeping in SGX]: https://edp.fortanix.com/docs/concepts/rust-std/#codestdtimecode
/// [clock_gettime]: https://pubs.opengroup.org/onlinepubs/9799919799/functions/clock_getres.html
///
/// **免责声明：**这些系统调用（程序请操作系统做事的请求）将来可能会发生变化。
///
/// > 注意：像 [`add`] 这样的数学运算可能会 panic（程序报错并中止），
/// > 条件是新的时刻没法表示。
///
/// [`add`]: Instant::add
///
/// ## <a id="monotonicity"></a>单调性
///
/// 在所有平台上，只要有能保证单调行为的操作系统接口（API），`Instant` 都会尽量使用它；
/// 所有[第 1 层（tier 1）][tier 1]平台都有这样的接口。
/// 在实际使用中，这些保证在极少数情况下会被破坏，原因是硬件、虚拟化
/// 或者操作系统的 bug。为了绕开这些 bug，以及绕开那些不提供单调时钟的平台，
/// [`duration_since`]、[`elapsed`] 和 [`sub`](#impl-Sub-for-Instant) 在溢出时会饱和到零。在较旧的
/// Rust 版本里，这种情况会导致 panic（程序报错并中止）。[`checked_duration_since`] 可以用来发现
/// 并处理两种情况：单调性被破坏，或者几个 `Instant` 相减的顺序不对。
///
/// 这种变通做法会把“较早和较晚的时刻不小心
/// 弄反了”这类编程错误掩盖掉。因此，将来的 Rust 版本可能会重新引入 panic（程序报错并中止）。
///
/// [tier 1]: https://doc.rust-lang.org/rustc/platform-support.html
/// [`duration_since`]: Instant::duration_since
/// [`elapsed`]: Instant::elapsed
/// [`sub`]: Instant::sub
/// [`checked_duration_since`]: Instant::checked_duration_since
///
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[stable(feature = "time2", since = "1.8.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "Instant")]
pub struct Instant {
    pub(crate) secs: i64,
    pub(crate) nanos: Nanoseconds,
}

/// 这是对系统时钟的一次读数，适合用来和
/// 文件系统或者其他进程这样的“外部东西”打交道。
///
/// 和 [`Instant`] 类型不同，这种时间读数**不是
/// 单调的**。也就是说，你可以先往文件系统里保存一个文件，然后
/// 再保存另一个文件，**而第二个文件的
/// `SystemTime` 读数却比第一个还早**。换句话说，一个操作
/// 在现实中发生在另一个操作之后，它记录的
/// `SystemTime` 却可能更早！
///
/// 因此，比较两个 `SystemTime` 实例来了解它们之间的
/// 时间长度时，返回的是 [`Result`]，而不是不会出错的 [`Duration`]，
/// 为的是提醒你：这种时间漂移可能发生，需要处理好。
///
/// 虽然没法直接查看一个 `SystemTime` 里面是什么，但这个模块提供了 [`UNIX_EPOCH`]
/// 常量，作为时间上的一个基准点（锚点），用来了解
/// 某个 `SystemTime` 的信息。只要算出从
/// 这个固定的时刻开始经过的时长，就能把一个 `SystemTime` 换算成人能读懂的时间，
/// 或者换算成别的某种字符串表示形式。
///
/// `SystemTime` 结构体的大小可能不一样，具体取决于
/// 目标操作系统。
///
/// `SystemTime` 不统计闰秒。
/// `SystemTime::now()` 在闰秒（为了对上地球自转的变化，偶尔人为多加的一秒）前后的行为
/// 和操作系统的墙上时钟（电脑显示的日常时间）一样。
/// 闰秒前后的精确行为
/// （比如时钟看起来是走慢了、走快了，还是停住不动或者突然跳变）
/// 取决于平台和系统配置，
/// 所以不应该依赖它。
///
/// 举例：
///
/// ```no_run
/// use std::time::{Duration, SystemTime};
/// use std::thread::sleep;
///
/// fn main() {
///    let now = SystemTime::now();
///
///    // we sleep for 2 seconds
///    sleep(Duration::new(2, 0));
///    match now.elapsed() {
///        Ok(elapsed) => {
///            // it prints '2'
///            println!("{}", elapsed.as_secs());
///        }
///        Err(e) => {
///            // the system clock went backwards!
///            println!("Great Scott! {e:?}");
///        }
///    }
/// }
/// ```
///
/// # <a id="platform-specific-behavior"></a>平台特有的行为
///
/// `SystemTime` 的精度可能取决于底层操作系统特有的时间格式。
/// 举例来说，在 Windows 上，时间是以 100 纳秒为单位来表示的；而 Linux
/// 可以表示以纳秒为单位的时间。
///
/// 下面这些系统调用[目前][currently]被 `now()` 用来查出
/// 当前的时间：
///
/// |  平台 |               系统调用                                            |
/// |-----------|----------------------------------------------------------------------|
/// | SGX       | [`insecure_time` usercall]。更多信息见[SGX 中的计时][timekeeping in SGX] |
/// | UNIX      | [clock_gettime（实时时钟）][clock_gettime (Realtime Clock)] |
/// | WASI      | [clock_gettime（实时时钟）][clock_gettime (Realtime Clock)] |
/// | Darwin    | [clock_gettime（实时时钟）][clock_gettime (Realtime Clock)] |
/// | VXWorks   | [clock_gettime（实时时钟）][clock_gettime (Realtime Clock)] |
/// | SOLID     | `SOLID_RTC_ReadTime`                                                 |
/// | Windows   | [GetSystemTimePreciseAsFileTime] / [GetSystemTimeAsFileTime]         |
///
/// [currently]: crate::io#platform-specific-behavior
/// [`insecure_time` usercall]: https://edp.fortanix.com/docs/api/fortanix_sgx_abi/struct.Usercalls.html#method.insecure_time
/// [timekeeping in SGX]: https://edp.fortanix.com/docs/concepts/rust-std/#codestdtimecode
/// [clock_gettime (Realtime Clock)]: https://pubs.opengroup.org/onlinepubs/9799919799/functions/clock_getres.html
/// [GetSystemTimePreciseAsFileTime]: https://docs.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-getsystemtimepreciseasfiletime
/// [GetSystemTimeAsFileTime]: https://docs.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-getsystemtimeasfiletime
///
/// **免责声明：**这些系统调用（程序请操作系统做事的请求）将来可能会发生变化。
///
/// > 注意：像 [`add`] 这样的数学运算可能会 panic（程序报错并中止），
/// > 条件是底层的结构表示不了新的时刻。
///
/// [`add`]: SystemTime::add
/// [`UNIX_EPOCH`]: SystemTime::UNIX_EPOCH
#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[stable(feature = "time2", since = "1.8.0")]
pub struct SystemTime(time::SystemTime);

/// 这是从 `duration_since` 和 `elapsed` 这两个方法返回的错误，这两个方法
/// 属于 `SystemTime`；可以用它来弄清某个系统时间
/// 在相反的方向上差了多远。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::thread::sleep;
/// use std::time::{Duration, SystemTime};
///
/// let sys_time = SystemTime::now();
/// sleep(Duration::from_secs(1));
/// let new_sys_time = SystemTime::now();
/// match sys_time.duration_since(new_sys_time) {
///     Ok(_) => {}
///     Err(e) => println!("SystemTimeError difference: {:?}", e.duration()),
/// }
/// ```
#[derive(Clone, Debug)]
#[stable(feature = "time2", since = "1.8.0")]
pub struct SystemTimeError(Duration);

impl Instant {
    /// 返回与“现在”相对应的时刻。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::time::Instant;
    ///
    /// let now = Instant::now();
    /// ```
    #[must_use]
    #[stable(feature = "time2", since = "1.8.0")]
    #[cfg_attr(not(test), rustc_diagnostic_item = "instant_now")]
    pub fn now() -> Instant {
        time::now()
    }

    /// 返回从另一个时刻到这个时刻之间经过的时间长度；
    /// 如果那个时刻比这个时刻晚，就返回零时长。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 以前的 Rust 版本在 `earlier` 晚于 `self` 时会 panic（程序报错并中止）。现在这个
    /// 方法改为饱和处理（结果停在零时长，不报错）。以后的版本在某些情况下可能会重新引入 panic。
    /// 请看 [Monotonicity]。
    ///
    /// [Monotonicity]: Instant#monotonicity
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::time::{Duration, Instant};
    /// use std::thread::sleep;
    ///
    /// let now = Instant::now();
    /// sleep(Duration::new(1, 0));
    /// let new_now = Instant::now();
    /// println!("{:?}", new_now.duration_since(now));
    /// println!("{:?}", now.duration_since(new_now)); // 0ns
    /// ```
    #[must_use]
    #[stable(feature = "time2", since = "1.8.0")]
    pub fn duration_since(&self, earlier: Instant) -> Duration {
        self.checked_duration_since(earlier).unwrap_or_default()
    }

    /// 返回从另一个时刻到这个时刻之间经过的时间长度；
    /// 如果那个时刻比这个时刻晚，则返回 None。
    ///
    /// 由于存在[单调性方面的 bug][monotonicity bugs]，即使传入的几个 `Instant` 在逻辑顺序上是对的，
    /// 这个方法也可能返回 `None`。
    ///
    /// [monotonicity bugs]: Instant#monotonicity
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::time::{Duration, Instant};
    /// use std::thread::sleep;
    ///
    /// let now = Instant::now();
    /// sleep(Duration::new(1, 0));
    /// let new_now = Instant::now();
    /// println!("{:?}", new_now.checked_duration_since(now));
    /// println!("{:?}", now.checked_duration_since(new_now)); // None
    /// ```
    #[must_use]
    #[stable(feature = "checked_duration_since", since = "1.39.0")]
    pub fn checked_duration_since(&self, earlier: Instant) -> Option<Duration> {
        match ops::diff((self.secs, self.nanos), (earlier.secs, earlier.nanos)) {
            Ok(dur) => Some(dur),
            // On Windows there is a threshold below which we consider two timestamps
            // equivalent due to measurement error. For more details and documentation
            // consult the documentation of `epsilon`.
            Err(dur) if dur <= time::epsilon() => Some(Duration::ZERO),
            Err(_) => None,
        }
    }

    /// 返回从另一个时刻到这个时刻之间经过的时间长度；
    /// 如果那个时刻比这个时刻晚，就返回零时长。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::time::{Duration, Instant};
    /// use std::thread::sleep;
    ///
    /// let now = Instant::now();
    /// sleep(Duration::new(1, 0));
    /// let new_now = Instant::now();
    /// println!("{:?}", new_now.saturating_duration_since(now));
    /// println!("{:?}", now.saturating_duration_since(new_now)); // 0ns
    /// ```
    #[must_use]
    #[stable(feature = "checked_duration_since", since = "1.39.0")]
    pub fn saturating_duration_since(&self, earlier: Instant) -> Duration {
        self.checked_duration_since(earlier).unwrap_or_default()
    }

    /// 返回从这个时刻到现在经过的时间长度。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 以前的 Rust 版本在当前时间早于 self 时会 panic（程序报错并中止）。现在遇到这种情况，
    /// 这个方法会返回一个长度为零的时长（Duration）。以后的版本可能会重新引入 panic。
    /// 请看 [Monotonicity]。
    ///
    /// [Monotonicity]: Instant#monotonicity
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::thread::sleep;
    /// use std::time::{Duration, Instant};
    ///
    /// let instant = Instant::now();
    /// let three_secs = Duration::from_secs(3);
    /// sleep(three_secs);
    /// assert!(instant.elapsed() >= three_secs);
    /// ```
    #[must_use]
    #[stable(feature = "time2", since = "1.8.0")]
    pub fn elapsed(&self) -> Duration {
        Instant::now() - *self
    }

    /// 返回 `Some(t)`，其中 `t` 是时刻 `self + duration`，前提是 `t` 能表示成
    /// `Instant`；否则返回 `None`。
    #[stable(feature = "time_checked_add", since = "1.34.0")]
    pub fn checked_add(&self, duration: Duration) -> Option<Instant> {
        let (secs, nanos) = ops::add((self.secs, self.nanos), duration)?;
        Some(Instant { secs, nanos })
    }

    /// 返回 `Some(t)`，其中 `t` 是时刻 `self - duration`，前提是 `t` 能表示成
    /// `Instant`；否则返回 `None`。
    #[stable(feature = "time_checked_add", since = "1.34.0")]
    pub fn checked_sub(&self, duration: Duration) -> Option<Instant> {
        let (secs, nanos) = ops::sub((self.secs, self.nanos), duration)?;
        Some(Instant { secs, nanos })
    }
}

#[stable(feature = "time2", since = "1.8.0")]
impl Add<Duration> for Instant {
    type Output = Instant;

    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果算出来的时刻没法表示，这个函数可能会 panic（程序报错并中止）。
    /// 想用不会 panic 的版本，请看 [`Instant::checked_add`]。
    #[track_caller]
    fn add(self, other: Duration) -> Instant {
        self.checked_add(other).expect("overflow when adding duration to instant")
    }
}

#[stable(feature = "time_augmented_assignment", since = "1.9.0")]
impl AddAssign<Duration> for Instant {
    fn add_assign(&mut self, other: Duration) {
        *self = *self + other;
    }
}

#[stable(feature = "time2", since = "1.8.0")]
impl Sub<Duration> for Instant {
    type Output = Instant;

    #[track_caller]
    fn sub(self, other: Duration) -> Instant {
        self.checked_sub(other).expect("overflow when subtracting duration from instant")
    }
}

#[stable(feature = "time_augmented_assignment", since = "1.9.0")]
impl SubAssign<Duration> for Instant {
    fn sub_assign(&mut self, other: Duration) {
        *self = *self - other;
    }
}

#[stable(feature = "time2", since = "1.8.0")]
impl Sub<Instant> for Instant {
    type Output = Duration;

    /// 返回从另一个时刻到这个时刻之间经过的时间长度；
    /// 如果那个时刻比这个时刻晚，就返回零时长。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 以前的 Rust 版本在 `other` 晚于 `self` 时会 panic（程序报错并中止）。现在这个
    /// 方法改为饱和处理（结果停在零时长，不报错）。以后的版本在某些情况下可能会重新引入 panic。
    /// 请看 [Monotonicity]。
    ///
    /// [Monotonicity]: Instant#monotonicity
    fn sub(self, other: Instant) -> Duration {
        self.duration_since(other)
    }
}

impl SystemTime {
    /// 这是时间上的一个基准点（锚点），可以用来创建新的 `SystemTime` 实例，
    /// 也可以用来弄清楚某个 `SystemTime` 落在时间轴的什么位置。
    //
    // NOTE! this documentation is duplicated, here and in std::time::UNIX_EPOCH.
    // The two copies are not quite identical, because of the difference in naming.
    ///
    /// 按照系统时钟来算，在所有系统上这个常量都定义为“1970-01-01 00:00:00 UTC”。
    /// 可以调用 `duration_since`（在一个已经存在的
    /// `SystemTime` 实例上调用），知道某次测量得到的时刻离这个基准点有多远；
    /// 也可以用 `UNIX_EPOCH + duration` 创建一个新的
    /// `SystemTime` 实例，用来表示另一个固定的时刻。
    ///
    /// `duration_since(UNIX_EPOCH).unwrap().as_secs()` 返回的是
    /// 从 1970 年初（UTC，协调世界时）开始算起、不含闰秒的秒数。
    /// 这就是 POSIX（一种操作系统接口标准）里的 `time_t`（这里用 `u64` 表示），
    /// 也是许多互联网协议（网络上计算机之间约定好的通信规则）使用的同一种时间表示方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::time::SystemTime;
    ///
    /// match SystemTime::now().duration_since(SystemTime::UNIX_EPOCH) {
    ///     Ok(n) => println!("1970-01-01 00:00:00 UTC was {} seconds ago!", n.as_secs()),
    ///     Err(_) => panic!("SystemTime before UNIX EPOCH!"),
    /// }
    /// ```
    #[stable(feature = "assoc_unix_epoch", since = "1.28.0")]
    pub const UNIX_EPOCH: SystemTime = UNIX_EPOCH;

    /// 表示在这个平台上 [`SystemTime`] 能表示的最大值。
    ///
    /// 这个值在不同平台上差别很大，不过有一点总是成立：
    /// 把一个值为正、并且大小不小于操作系统能分辨的最小时间单位的 [`Duration`]
    /// （也就是说，它的值大于或等于操作系统的时间精度）
    /// 加到 [`SystemTime::MAX`] 上，都一定会失败。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(time_systemtime_limits)]
    /// use std::time::{Duration, SystemTime};
    ///
    /// // Adding zero will change nothing.
    /// assert_eq!(SystemTime::MAX.checked_add(Duration::ZERO), Some(SystemTime::MAX));
    ///
    /// // But adding just one second will already fail ...
    /// //
    /// // Keep in mind that this in fact may succeed, if the Duration is
    /// // smaller than the time precision of the operating system, which
    /// // happens to be 1ns on most operating systems, with Windows being the
    /// // notable exception by using 100ns, hence why this example uses 1s.
    /// assert_eq!(SystemTime::MAX.checked_add(Duration::new(1, 0)), None);
    ///
    /// // Utilize this for saturating arithmetic to improve error handling.
    /// // In this case, we will use a certificate with a timestamp in the
    /// // future as a practical example.
    /// let configured_offset = Duration::from_secs(60 * 60 * 24);
    /// let valid_after =
    ///     SystemTime::now()
    ///         .checked_add(configured_offset)
    ///         .unwrap_or(SystemTime::MAX);
    /// ```
    #[unstable(feature = "time_systemtime_limits", issue = "149067")]
    pub const MAX: SystemTime = SystemTime(time::SystemTime::MAX);

    /// 表示在这个平台上 [`SystemTime`] 能表示的最小值。
    ///
    /// 这个值在不同平台上差别很大，不过有一点总是成立：
    /// 把一个值为正、并且大小不小于操作系统能分辨的最小时间单位的 [`Duration`]
    /// （也就是说，它的值大于或等于操作系统的时间精度）
    /// 从 [`SystemTime::MIN`] 里减去，都一定会失败。
    ///
    /// 在不同的平台上，它可能小于或者等于
    /// [`SystemTime::UNIX_EPOCH`]，具体取决于操作系统
    /// 支不支持表示 Unix 纪元（1970 年 1 月 1 日零点 UTC）之前的时间戳。
    /// 不过可以保证，[`SystemTime::UNIX_EPOCH`] 总是
    /// 落在 [`SystemTime::MIN`] 和 [`SystemTime::MAX`] 之间。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(time_systemtime_limits)]
    /// use std::time::{Duration, SystemTime};
    ///
    /// // Subtracting zero will change nothing.
    /// assert_eq!(SystemTime::MIN.checked_sub(Duration::ZERO), Some(SystemTime::MIN));
    ///
    /// // But subtracting just one second will already fail.
    /// //
    /// // Keep in mind that this in fact may succeed, if the Duration is
    /// // smaller than the time precision of the operating system, which
    /// // happens to be 1ns on most operating systems, with Windows being the
    /// // notable exception by using 100ns, hence why this example uses 1s.
    /// assert_eq!(SystemTime::MIN.checked_sub(Duration::new(1, 0)), None);
    ///
    /// // Utilize this for saturating arithmetic to improve error handling.
    /// // In this case, we will use a cache expiry as a practical example.
    /// let configured_expiry = Duration::from_secs(60 * 3);
    /// let expiry_threshold =
    ///     SystemTime::now()
    ///         .checked_sub(configured_expiry)
    ///         .unwrap_or(SystemTime::MIN);
    /// ```
    #[unstable(feature = "time_systemtime_limits", issue = "149067")]
    pub const MIN: SystemTime = SystemTime(time::SystemTime::MIN);

    /// 返回与“现在”对应的系统时间。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::time::SystemTime;
    ///
    /// let sys_time = SystemTime::now();
    /// ```
    #[must_use]
    #[stable(feature = "time2", since = "1.8.0")]
    pub fn now() -> SystemTime {
        SystemTime(time::SystemTime::now())
    }

    /// 返回从某个更早的时刻到现在过去的时间长度。
    ///
    /// 这个函数可能失败，因为较早进行的测量
    /// 并不保证一定早于较晚进行的测量（比如系统时钟
    /// 可能被往前或者往后调整，这类异常情况都会导致它不成立）。
    /// 想在没有这种失败风险的情况下测量经过的时间，可以用 [`Instant`]。
    ///
    /// 如果成功，就返回 <code>[Ok]\([Duration])</code>，其中的时长表示
    /// 从指定的那次测量到这一次测量之间经过了多少时间。
    ///
    /// 如果 `earlier` 晚于 `self`，就返回一个 [`Err`]，错误里
    /// 记录了这个时间和 `self` 相差多少。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::time::SystemTime;
    ///
    /// let sys_time = SystemTime::now();
    /// let new_sys_time = SystemTime::now();
    /// let difference = new_sys_time.duration_since(sys_time)
    ///     .expect("Clock may have gone backwards");
    /// println!("{difference:?}");
    /// ```
    #[stable(feature = "time2", since = "1.8.0")]
    pub fn duration_since(&self, earlier: SystemTime) -> Result<Duration, SystemTimeError> {
        self.0.sub_time(&earlier.0).map_err(SystemTimeError)
    }

    /// 返回从这个系统时间到
    /// 当前时钟时间之间的差。
    ///
    /// 这个函数可能失败，因为底层的系统时钟可能会发生漂移
    /// （走时慢慢变得不准），也可能被更新（比如系统时钟可能往回拨），所以这个
    /// 函数不一定会成功。如果成功，就返回 <code>[Ok]\([Duration])</code>，
    /// 其中的时长表示从
    /// 这次测量到当前时间之间经过了多少时间。
    ///
    /// 想可靠地测量经过的时间，请改用 [`Instant`]。
    ///
    /// 如果 `self` 晚于当前的系统时间，就返回一个 [`Err`]，
    /// 错误里记录了 `self` 离当前的系统时间有多远。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::thread::sleep;
    /// use std::time::{Duration, SystemTime};
    ///
    /// let sys_time = SystemTime::now();
    /// let one_sec = Duration::from_secs(1);
    /// sleep(one_sec);
    /// assert!(sys_time.elapsed().unwrap() >= one_sec);
    /// ```
    #[stable(feature = "time2", since = "1.8.0")]
    pub fn elapsed(&self) -> Result<Duration, SystemTimeError> {
        SystemTime::now().duration_since(*self)
    }

    /// 返回 `Some(t)`，其中 `t` 是时刻 `self + duration`，前提是 `t` 能表示成
    /// `SystemTime`；如果表示不了，就改为返回 `None`。这里的“能表示成”
    /// 是指没有超出程序内部存放时间所用的数据结构能表示的范围。
    ///
    /// 如果 `duration` 比操作系统能分辨的最小时间单位还短，
    /// 就会返回 `Some(self)`。
    #[stable(feature = "time_checked_add", since = "1.34.0")]
    pub fn checked_add(&self, duration: Duration) -> Option<SystemTime> {
        self.0.checked_add_duration(&duration).map(SystemTime)
    }

    /// 返回 `Some(t)`，其中 `t` 是时刻 `self - duration`，前提是 `t` 能表示成
    /// `SystemTime`；如果表示不了，就改为返回 `None`。这里的“能表示成”
    /// 是指没有超出程序内部存放时间所用的数据结构能表示的范围。
    ///
    /// 如果 `duration` 比操作系统能分辨的最小时间单位还短，
    /// 就会返回 `Some(self)`。
    #[stable(feature = "time_checked_add", since = "1.34.0")]
    pub fn checked_sub(&self, duration: Duration) -> Option<SystemTime> {
        self.0.checked_sub_duration(&duration).map(SystemTime)
    }

    /// 饱和（结果超出范围时不报错，而是停在最大值或最小值）的 [`SystemTime`] 加法：计算 `self + duration`，
    /// 如果溢出，就返回 [`SystemTime::MAX`]。
    ///
    /// 如果 `duration` 比操作系统
    /// 能分辨的最小时间单位还短，就会返回 `self`。
    #[unstable(feature = "time_saturating_systemtime", issue = "151199")]
    pub fn saturating_add(&self, duration: Duration) -> SystemTime {
        self.checked_add(duration).unwrap_or(SystemTime::MAX)
    }

    /// 饱和的 [`SystemTime`] 减法：计算 `self - duration`，
    /// 如果溢出，就返回 [`SystemTime::MIN`]。
    ///
    /// 如果 `duration` 比操作系统
    /// 能分辨的最小时间单位还短，就会返回 `self`。
    #[unstable(feature = "time_saturating_systemtime", issue = "151199")]
    pub fn saturating_sub(&self, duration: Duration) -> SystemTime {
        self.checked_sub(duration).unwrap_or(SystemTime::MIN)
    }

    /// 饱和地计算从某个更早的时刻到本时刻流逝了多长时间：
    /// 如果 `earlier` 不比本时刻早（比它晚，或者和它相等），就返回 [`Duration::ZERO`]；
    /// 这里的“本时刻”就是 `self`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// #![feature(time_saturating_systemtime)]
    /// use std::time::{Duration, SystemTime};
    ///
    /// let now = SystemTime::now();
    /// let prev = now.saturating_sub(Duration::new(1, 0));
    ///
    /// // now - prev should return non-zero.
    /// assert_eq!(now.saturating_duration_since(prev), Duration::new(1, 0));
    /// assert!(now.duration_since(prev).is_ok());
    ///
    /// // prev - now should return zero (and fail with the non-saturating).
    /// assert_eq!(prev.saturating_duration_since(now), Duration::ZERO);
    /// assert!(prev.duration_since(now).is_err());
    ///
    /// // now - now should return zero (and work with the non-saturating).
    /// assert_eq!(now.saturating_duration_since(now), Duration::ZERO);
    /// assert!(now.duration_since(now).is_ok());
    /// ```
    #[unstable(feature = "time_saturating_systemtime", issue = "151199")]
    pub fn saturating_duration_since(&self, earlier: SystemTime) -> Duration {
        self.duration_since(earlier).unwrap_or(Duration::ZERO)
    }
}

#[stable(feature = "time2", since = "1.8.0")]
impl Add<Duration> for SystemTime {
    type Output = SystemTime;

    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果算出来的时刻超出了底层数据结构能表示的范围，这个函数可能会 panic（程序报错并中止）。
    /// 不想让它 panic 的话，可以改用不会 panic 的版本 [`SystemTime::checked_add`]。
    #[track_caller]
    fn add(self, dur: Duration) -> SystemTime {
        self.checked_add(dur).expect("overflow when adding duration to `SystemTime`")
    }
}

#[stable(feature = "time_augmented_assignment", since = "1.9.0")]
impl AddAssign<Duration> for SystemTime {
    fn add_assign(&mut self, other: Duration) {
        *self = *self + other;
    }
}

#[stable(feature = "time2", since = "1.8.0")]
impl Sub<Duration> for SystemTime {
    type Output = SystemTime;

    #[track_caller]
    fn sub(self, dur: Duration) -> SystemTime {
        self.checked_sub(dur).expect("overflow when subtracting duration from `SystemTime`")
    }
}

#[stable(feature = "time_augmented_assignment", since = "1.9.0")]
impl SubAssign<Duration> for SystemTime {
    fn sub_assign(&mut self, other: Duration) {
        *self = *self - other;
    }
}

#[stable(feature = "time2", since = "1.8.0")]
impl fmt::Debug for SystemTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// 这是时间上的一个基准点（锚点），可以用来创建新的 `SystemTime` 实例，
/// 也可以用来弄清楚某个 `SystemTime` 落在时间轴的什么位置。
//
// NOTE! this documentation is duplicated, here and in SystemTime::UNIX_EPOCH.
// The two copies are not quite identical, because of the difference in naming.
///
/// 按照系统时钟来算，在所有系统上这个常量都定义为“1970-01-01 00:00:00 UTC”。
/// 可以调用 `duration_since`（在一个已经存在的
/// [`SystemTime`] 实例上调用），知道某次测量得到的时刻离这个基准点有多远；
/// 也可以用 `UNIX_EPOCH + duration` 创建一个新的
/// [`SystemTime`] 实例，用来表示另一个固定的时刻。
///
/// `duration_since(UNIX_EPOCH).unwrap().as_secs()` 返回的是
/// 从 1970 年初（UTC，协调世界时）开始算起、不含闰秒的秒数。
/// 这就是 POSIX（一种操作系统接口标准）里的 `time_t`（这里用 `u64` 表示），
/// 也是许多互联网协议（网络上计算机之间约定好的通信规则）使用的同一种时间表示方法。
///
/// # <a id="examples"></a>示例
///
/// ```no_run
/// use std::time::{SystemTime, UNIX_EPOCH};
///
/// match SystemTime::now().duration_since(UNIX_EPOCH) {
///     Ok(n) => println!("1970-01-01 00:00:00 UTC was {} seconds ago!", n.as_secs()),
///     Err(_) => panic!("SystemTime before UNIX EPOCH!"),
/// }
/// ```
#[stable(feature = "time2", since = "1.8.0")]
pub const UNIX_EPOCH: SystemTime = SystemTime(time::UNIX_EPOCH);

impl SystemTimeError {
    /// 返回一个正的时长（一段时间的长短），表示第二个系统时间
    /// 比第一个晚了多少。
    ///
    /// `SystemTimeError` 是 [`SystemTime::duration_since`]
    /// 和 [`SystemTime::elapsed`] 这两个方法会返回的错误：只要第二个系统时间
    /// 表示的时刻晚于调用方法时的 `self`，就会返回它。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```no_run
    /// use std::thread::sleep;
    /// use std::time::{Duration, SystemTime};
    ///
    /// let sys_time = SystemTime::now();
    /// sleep(Duration::from_secs(1));
    /// let new_sys_time = SystemTime::now();
    /// match sys_time.duration_since(new_sys_time) {
    ///     Ok(_) => {}
    ///     Err(e) => println!("SystemTimeError difference: {:?}", e.duration()),
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "time2", since = "1.8.0")]
    pub fn duration(&self) -> Duration {
        self.0
    }
}

#[stable(feature = "time2", since = "1.8.0")]
impl Error for SystemTimeError {}

#[stable(feature = "time2", since = "1.8.0")]
impl fmt::Display for SystemTimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "second time provided was later than self")
    }
}

impl FromInner<time::SystemTime> for SystemTime {
    fn from_inner(time: time::SystemTime) -> SystemTime {
        SystemTime(time)
    }
}

impl IntoInner<time::SystemTime> for SystemTime {
    fn into_inner(self) -> time::SystemTime {
        self.0
    }
}
