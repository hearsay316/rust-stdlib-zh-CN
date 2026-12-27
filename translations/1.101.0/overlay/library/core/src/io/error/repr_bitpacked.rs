//! 这是一种紧密打包的错误表示形式，用在指针为
//! 64 位的目标平台上。
//!
//! （注意，这里的 `bitpacked`（位打包）与 `unpacked`（非位打包）之分，和
//! `#[repr(packed)]` 没有关系，它只是指尝试利用所有可用的位（bit），
//! 而且用得比 `rustc` 默认的布局算法更巧妙。）
//!
//! 从概念上说，它存放的数据和我们在其他目标平台上用的“非压缩”（unpacked）版本相同。
//! 具体来说，你可以把它想象成下面这个枚举（enum，一种只能取几种固定形态之一的类型）的优化版本
//! （它大致等同于
//! `repr_unpacked::Repr` 所存放的内容，例如 `super::ErrorData<Box<Custom>>`）：
//!
//! ```ignore (exposition-only)
//! enum ErrorData {
//!    Os(i32),
//!    Simple(ErrorKind),
//!    SimpleMessage(&'static SimpleMessage),
//!    Custom(Box<Custom>),
//! }
//! ```
//!
//! 不过，它把这些数据紧凑地打包进了一个 64 位、且不为零的值里。
//!
//! 这样的优化不仅让 `io::Error` 只占一个指针的大小，
//! 连 `io::Result` 也跟着受益，尤其是在
//! `io::Result<()>`（现在是 64 位）或 `io::Result<u64>`（现在是
//! 128 位）这类很常见的情况下。
//!
//! # <a id="layout-1"></a>布局
//! 带标签的值一共 64 位，其中最低的 2 位（最右边的两位）用来存放
//! 标签。也就是说，一共有 4 种“变体”：
//!
//! - **标签 0b00**：第一个变体等同于
//!   `ErrorData::SimpleMessage`，它直接存放一个 `&'static SimpleMessage`。
//!
//!   `SimpleMessage` 的对齐要求（起始地址必须是某个数的倍数）>= 4（这是用
//!   `#[repr(align)]` 提出来的，并在本文件末尾用静态检查（编译时就能做的检查）确认过），这
//!   意味着每个 `&'static SimpleMessage` 的两个标签位都应该是 0，
//!   也就是说，它带标签和不带标签时的表示方式是一样的。
//!
//!   这意味着我们可以跳过给它打标签这一步，而这是必须的，因为这个变体可以
//!   在 `const fn`（编译时就能执行的函数）里构造，而这类函数多半没法给指针打标签（或者
//!   至少这么做会很麻烦）。
//!
//! - **标签 0b01**：另一个存放指针的变体，存放的是
//!   `ErrorData::Custom` 的数据，剩下的 62 位用来存放一个
//!   `Box<Custom>`。`Custom` 的对齐要求也 >= 4，所以最低的两位
//!   是空闲的，可以用来放标签。
//!
//!   唯一需要特别说明的是，这里是用 `ptr::wrapping_add` 和
//!   `ptr::wrapping_sub` 来给指针打标签的，而不是用按位
//!   运算。这样做应该能保住指针的来源信息（provenance，指针自带的“它来自哪块内存”的信息），否则这些信息就
//!   会丢失。
//!
//! - **标签 0b10**：存放的是 `ErrorData::Os(i32)` 的数据。我们把 `i32`
//!   存在这个指针最高的 32 位（最左边的那 32 位）里，而 `2..32` 这些位不派
//!   任何用场。之所以用最高的 32 位，只是为了让我们能轻松地
//!   恢复出正负号正确的 `i32` 错误码。
//!
//! - **标签 0b11**：存放的是 `ErrorData::Simple(ErrorKind)` 的数据。这里同样把
//!   `ErrorKind` 存在最高的 32 位里，尽管它远远用不了
//!   那么多位。这里大部分位都空着没用，不过目前也
//!   没有别的地方要用到它们。
//!
//! # <a id="use-of-nonnull"></a>`NonNull<()>` 的使用
//!
//! 所有的东西都存放在一个 `NonNull<()>` 里，这看起来很奇怪，但其实是有
//! 道理的。
//!
//! 从概念上说，你或许更愿意把它想成这样：
//!
//! ```ignore (exposition-only)
//! union Repr {
//!     // holds integer (Simple/Os) variants, and
//!     // provides access to the tag bits.
//!     bits: NonZero<u64>,
//!     // Tag is 0, so this is stored untagged.
//!     msg: &'static SimpleMessage,
//!     // Tagged (offset) `Box<Custom>` pointer.
//!     tagged_custom: NonNull<()>,
//! }
//! ```
//!
//! 但这样写有几个问题：
//!
//! 1. 访问联合体（union，同一块内存可以按几种不同类型来解读的类型）的成员，相当于做一次 transmute（不改变内存里的内容、只改变类型的转换），所以这种表示方式
//!    要求我们至少在一个方向上
//!    在整数和指针之间做这种转换，而这可能是 UB（未定义行为）；就算不是，
//!    编译器分析起来也可能比明确的“指针转整数”操作更费劲。
//!
//! 2. 就算联合体的所有字段都有空位（niche，类型里用不到的取值，编译器可以拿它做优化），联合体本身也没有，
//!    尽管这一点将来可能会变。这会让像
//!    `io::Result<()>` 和 `io::Result<usize>` 这样的类型变大，这就违背了
//!    做这种位打包的部分初衷。
//!
//! 把所有东西存进一个 `NonZero<usize>`（或者别的什么整数）里，对于给指针打标签这种做法来说
//! 会更传统一些，但这样做会丢掉来源信息（provenance），
//! 没法在 `const fn` 里构造，而且多半
//! 还会碰上别的问题。
//!
//! `NonNull<()>` 看起来是唯一的替代方案，
//! 尽管用指针类型去存放一个有时
//! 可能是整数的东西，确实相当奇怪。

use core::marker::PhantomData;
use core::num::NonZeroUsize;
use core::ptr::NonNull;

use super::{Custom, CustomOwner, ErrorData, ErrorKind, RawOsError, SimpleMessage};

// The 2 least-significant bits are used as tag.
const TAG_MASK: usize = 0b11;
const TAG_SIMPLE_MESSAGE: usize = 0b00;
const TAG_CUSTOM: usize = 0b01;
const TAG_OS: usize = 0b10;
const TAG_SIMPLE: usize = 0b11;

/// 内部的表示方式。
///
/// 更多说明请看模块文档。这里只是为了硬加进一项检查，用来确认我们
/// 确实不是 unwind 安全的（unwind-safe，指在 panic 引发栈展开期间也能被安全使用）。
///
/// ```compile_fail,E0277
/// fn is_unwind_safe<T: core::panic::UnwindSafe>() {}
/// is_unwind_safe::<std::io::Error>();
/// ```
#[repr(transparent)]
#[rustc_insignificant_dtor]
pub(super) struct Repr(NonNull<()>, PhantomData<ErrorData<CustomOwner>>);

// All the types `Repr` stores internally are Send + Sync, and so is it.
unsafe impl Send for Repr {}
unsafe impl Sync for Repr {}

impl Repr {
    pub(super) fn new_custom(b: CustomOwner) -> Self {
        let p = b.into_raw().as_ptr().cast::<u8>();
        // Should only be possible if an allocator handed out a pointer with
        // wrong alignment.
        debug_assert_eq!(p.addr() & TAG_MASK, 0);
        // Note: We know `TAG_CUSTOM <= size_of::<Custom>()` (static_assert at
        // end of file), and both the start and end of the expression must be
        // valid without address space wraparound due to `Box`'s semantics.
        //
        // This means it would be correct to implement this using `ptr::add`
        // (rather than `ptr::wrapping_add`), but it's unclear this would give
        // any benefit, so we just use `wrapping_add` instead.
        let tagged = p.wrapping_add(TAG_CUSTOM).cast::<()>();
        // SAFETY:
        // `TAG_CUSTOM + p` is the same as `TAG_CUSTOM | p`,
        // because `p`'s alignment means it isn't allowed to have any of the
        // `TAG_BITS` set (you can verify that addition and bitwise-or are the
        // same when the operands have no bits in common using a truth table).
        //
        // Then, `TAG_CUSTOM | p` is not zero, as that would require
        // `TAG_CUSTOM` and `p` both be zero, and neither is (as `p` came from a
        // box, and `TAG_CUSTOM` just... isn't zero -- it's `0b01`). Therefore,
        // `TAG_CUSTOM + p` isn't zero and so `tagged` can't be, and the
        // `new_unchecked` is safe.
        let ptr = unsafe { NonNull::new_unchecked(tagged) };
        let res = Self(ptr, PhantomData);
        // quickly smoke-check we encoded the right thing (This generally will
        // only run in std's tests, unless the user uses -Zbuild-std)
        debug_assert!(matches!(res.data(), ErrorData::Custom(_)), "repr(custom) encoding failed");
        res
    }

    #[inline]
    pub(super) fn new_os(code: RawOsError) -> Self {
        let utagged = ((code as usize) << 32) | TAG_OS;
        // SAFETY: `TAG_OS` is not zero, so the result of the `|` is not 0.
        let utagged = unsafe { NonZeroUsize::new_unchecked(utagged) };
        let res = Self(NonNull::without_provenance(utagged), PhantomData);
        // quickly smoke-check we encoded the right thing (This generally will
        // only run in std's tests, unless the user uses -Zbuild-std)
        debug_assert!(
            matches!(res.data(), ErrorData::Os(c) if c == code),
            "repr(os) encoding failed for {code}"
        );
        res
    }

    #[inline]
    pub(super) fn new_simple(kind: ErrorKind) -> Self {
        let utagged = ((kind as usize) << 32) | TAG_SIMPLE;
        // SAFETY: `TAG_SIMPLE` is not zero, so the result of the `|` is not 0.
        let utagged = unsafe { NonZeroUsize::new_unchecked(utagged) };
        let res = Self(NonNull::without_provenance(utagged), PhantomData);
        // quickly smoke-check we encoded the right thing (This generally will
        // only run in std's tests, unless the user uses -Zbuild-std)
        debug_assert!(
            matches!(res.data(), ErrorData::Simple(k) if k == kind),
            "repr(simple) encoding failed {:?}",
            kind,
        );
        res
    }

    #[inline]
    pub(super) const fn new_simple_message(m: &'static SimpleMessage) -> Self {
        // SAFETY: References are never null.
        let ptr = unsafe { NonNull::new_unchecked(m as *const _ as *mut ()) };
        Self(ptr, PhantomData)
    }

    #[inline]
    pub(super) fn data(&self) -> ErrorData<&Custom> {
        // SAFETY: We're a Repr, decode_repr is fine.
        unsafe { decode_repr(self.0, |c| &*c) }
    }

    #[inline]
    pub(super) fn data_mut(&mut self) -> ErrorData<&mut Custom> {
        // SAFETY: We're a Repr, decode_repr is fine.
        unsafe { decode_repr(self.0, |c| &mut *c) }
    }

    #[inline]
    pub(super) fn into_data(self) -> ErrorData<CustomOwner> {
        let this = core::mem::ManuallyDrop::new(self);
        // SAFETY: We're a Repr, decode_repr is fine. The `Box::from_raw` is
        // safe because we prevent double-drop using `ManuallyDrop`.
        unsafe {
            decode_repr(this.0, |p| CustomOwner::from_raw(core::ptr::NonNull::new_unchecked(p)))
        }
    }
}

impl Drop for Repr {
    #[inline]
    fn drop(&mut self) {
        // SAFETY: We're a Repr, decode_repr is fine. The `Box::from_raw` is
        // safe because we're being dropped.
        unsafe {
            let _ = decode_repr(self.0, |p| {
                CustomOwner::from_raw(core::ptr::NonNull::new_unchecked(p))
            });
        }
    }
}

// Shared helper to decode a `Repr`'s internal pointer into an ErrorData.
//
// Safety: `ptr`'s bits should be encoded as described in the document at the
// top (it should `some_repr.0`)
#[inline]
unsafe fn decode_repr<C, F>(ptr: NonNull<()>, make_custom: F) -> ErrorData<C>
where
    F: FnOnce(*mut Custom) -> C,
{
    let bits = ptr.as_ptr().addr();
    match bits & TAG_MASK {
        TAG_OS => {
            let code = ((bits as i64) >> 32) as RawOsError;
            ErrorData::Os(code)
        }
        TAG_SIMPLE => {
            let kind_bits = (bits >> 32) as u32;
            let kind = ErrorKind::from_prim(kind_bits).unwrap_or_else(|| {
                debug_assert!(false, "Invalid io::error::Repr bits: `Repr({:#018x})`", bits);
                // SAFETY: This means the `ptr` passed in was not valid, which violates
                // the unsafe contract of `decode_repr`.
                //
                // Using this rather than unwrap meaningfully improves the code
                // for callers which only care about one variant (usually
                // `Custom`)
                unsafe { core::hint::unreachable_unchecked() };
            });
            ErrorData::Simple(kind)
        }
        TAG_SIMPLE_MESSAGE => {
            // SAFETY: per tag
            unsafe { ErrorData::SimpleMessage(&*ptr.cast::<SimpleMessage>().as_ptr()) }
        }
        TAG_CUSTOM => {
            // It would be correct for us to use `ptr::byte_sub` here (see the
            // comment above the `wrapping_add` call in `new_custom` for why),
            // but it isn't clear that it makes a difference, so we don't.
            let custom = ptr.as_ptr().wrapping_byte_sub(TAG_CUSTOM).cast::<Custom>();
            ErrorData::Custom(make_custom(custom))
        }
        _ => {
            // Can't happen, and compiler can tell
            unreachable!();
        }
    }
}

// Some static checking to alert us if a change breaks any of the assumptions
// that our encoding relies on for correctness and soundness. (Some of these are
// a bit overly thorough/cautious, admittedly)
//
// If any of these are hit on a platform that std supports, we should likely
// just use `repr_unpacked.rs` there instead (unless the fix is easy).
macro_rules! static_assert {
    ($condition:expr) => {
        const _: () = assert!($condition);
    };
    (@usize_eq: $lhs:expr, $rhs:expr) => {
        const _: [(); $lhs] = [(); $rhs];
    };
}

// The bitpacking we use requires pointers be exactly 64 bits.
static_assert!(@usize_eq: size_of::<NonNull<()>>(), 8);

// We also require pointers and usize be the same size.
static_assert!(@usize_eq: size_of::<NonNull<()>>(), size_of::<usize>());

// `Custom` and `SimpleMessage` need to be thin pointers.
static_assert!(@usize_eq: size_of::<&'static SimpleMessage>(), 8);
static_assert!(@usize_eq: size_of::<CustomOwner>(), 8);

static_assert!((TAG_MASK + 1).is_power_of_two());
// And they must have sufficient alignment.
static_assert!(align_of::<SimpleMessage>() > TAG_MASK);
static_assert!(align_of::<Custom>() > TAG_MASK);

static_assert!(@usize_eq: TAG_MASK & TAG_SIMPLE_MESSAGE, TAG_SIMPLE_MESSAGE);
static_assert!(@usize_eq: TAG_MASK & TAG_CUSTOM, TAG_CUSTOM);
static_assert!(@usize_eq: TAG_MASK & TAG_OS, TAG_OS);
static_assert!(@usize_eq: TAG_MASK & TAG_SIMPLE, TAG_SIMPLE);

// This is obviously true (`TAG_CUSTOM` is `0b01`), but in `Repr::new_custom` we
// offset a pointer by this value, and expect it to both be within the same
// object, and to not wrap around the address space. See the comment in that
// function for further details.
//
// Actually, at the moment we use `ptr::wrapping_add`, not `ptr::add`, so this
// check isn't needed for that one, although the assertion that we don't
// actually wrap around in that wrapping_add does simplify the safety reasoning
// elsewhere considerably.
static_assert!(size_of::<Custom>() >= TAG_CUSTOM);

// These two store a payload which is allowed to be zero, so they must be
// non-zero to preserve the `NonNull`'s range invariant.
static_assert!(TAG_OS != 0);
static_assert!(TAG_SIMPLE != 0);
// We can't tag `SimpleMessage`s, the tag must be 0.
static_assert!(@usize_eq: TAG_SIMPLE_MESSAGE, 0);

// Check that the point of all of this still holds.
//
// We'd check against `io::Error`, but *technically* it's allowed to vary,
// as it's not `#[repr(transparent)]`/`#[repr(C)]`. We could add that, but
// the `#[repr()]` would show up in rustdoc, which might be seen as a stable
// commitment.
static_assert!(@usize_eq: size_of::<Repr>(), 8);
static_assert!(@usize_eq: size_of::<Option<Repr>>(), 8);
static_assert!(@usize_eq: size_of::<Result<(), Repr>>(), 8);
static_assert!(@usize_eq: size_of::<Result<usize, Repr>>(), 16);
