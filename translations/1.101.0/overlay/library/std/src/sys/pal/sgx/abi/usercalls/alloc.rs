#![allow(unused)]

use fortanix_sgx_abi::*;

use super::super::mem::{is_enclave_range, is_user_range};
use crate::arch::asm;
use crate::cell::UnsafeCell;
use crate::convert::TryInto;
use crate::mem::{self, ManuallyDrop, MaybeUninit};
use crate::ops::{CoerceUnsized, Deref, DerefMut, Index, IndexMut};
use crate::ptr::{self, NonNull};
use crate::slice::SliceIndex;
use crate::{cmp, intrinsics, slice};

/// 一种类型，可以安全地从用户空间读取或者向用户空间写入。
///
/// 读写时需要满足的具体要求（并不完整）：
/// * **类型实现了 `Copy`**（因此也没有实现 `Drop`）。从用户空间复制进、复制出时
///   会产生副本。析构函数不会被调用。
/// * **不能包含引用或 Rust 风格的拥有型指针**（`Vec`、`Arc` 等）。从
///   用户空间读取时，不得创建指向飞地内存的
///   引用。另外，只有飞地内存才被视为受 Rust
///   编译器静态分析的管理。从用户空间读取时，无法
///   保证这个值完全符合该
///   类型所期望的形式。向用户空间写入时，飞地
///   内存中数据的地址不得泄漏出去，这是出于保密的考虑。出于同样的原因，`User` 和
///   `UserRef` 也不允许。
/// * **不能包含胖指针。** 从用户空间读取时，其中的大小信息或虚表
///   指针可能会被代码自动解释并使用。向
///   用户空间写入时，不得出于保密的考虑泄漏飞地内存中数据的地址（比如
///   虚表指针）。
///
/// 从用户空间读取时需要满足的具体要求（并不完整）：
/// * **任何位模式对这个类型都是合法的**（也就是说不能是 `enum`）。无法
///   保证这个值完全符合该
///   类型所期望的形式，所以任何值都必须是这个类型的合法值。
///
/// 向用户空间写入时需要满足的具体要求（并不完整）：
/// * **不能包含指向飞地内存的指针。** 出于保密的考虑，不得泄漏飞地
///   内存中数据的地址。
/// * **不能包含内部填充。** 填充部分可能包含先前存放在那个内存位置上的、已经初始化过的
///   秘密数据，出于
///   保密方面的原因，它们不得泄漏出去。
#[unstable(feature = "sgx_platform", issue = "56975")]
pub unsafe trait UserSafeSized: Copy + Sized {}

#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl UserSafeSized for u8 {}
#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl<T> UserSafeSized for FifoDescriptor<T> {}
#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl UserSafeSized for ByteBuffer {}
#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl UserSafeSized for Usercall {}
#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl UserSafeSized for Return {}
#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl UserSafeSized for Cancel {}
#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl<T: UserSafeSized> UserSafeSized for [T; 2] {}

/// 一种类型，它在内存里可以表示成一个或多个 `UserSafeSized`。
#[unstable(feature = "sgx_platform", issue = "56975")]
pub unsafe trait UserSafe {
    /// 等价于 `align_of::<Self>`。
    fn align_of() -> usize;

    /// 根据用户空间里的一个内存范围，构造一个指向 `Self` 的指针。
    ///
    /// 注意：它接收的是大小（字节数），而不是长度（元素个数）！
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须确保这个内存范围位于用户内存里，
    /// 大小正确、对齐正确，并且指向正确的类型。
    unsafe fn from_raw_sized_unchecked(ptr: *mut u8, size: usize) -> *mut Self;

    /// 根据一个内存范围，构造一个指向 `Self` 的指针。
    ///
    /// 注意：它接收的是大小（字节数），而不是长度（元素个数）！
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须确保这个内存范围指向正确的类型。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 在以下情况下，这个函数会 panic：
    ///
    /// * 指针没有对齐。
    /// * 指针为空。
    /// * 指向的范围超出了地址空间。
    /// * 指向的范围不在用户内存里。
    unsafe fn from_raw_sized(ptr: *mut u8, size: usize) -> NonNull<Self> {
        assert!(ptr.wrapping_add(size) >= ptr);
        // SAFETY: The caller has guaranteed the pointer is valid
        let ret = unsafe { Self::from_raw_sized_unchecked(ptr, size) };
        unsafe {
            Self::check_ptr(ret);
            NonNull::new_unchecked(ret as _)
        }
    }

    /// 检查一个指针是否可能指向用户内存里的 `Self`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须确保这个内存范围指向正确的类型和
    /// 长度（如果它是切片的话）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 在以下情况下，这个函数会 panic：
    ///
    /// * 指针没有对齐。
    /// * 指针为空。
    /// * 指向的范围不在用户内存里。
    unsafe fn check_ptr(ptr: *const Self) {
        let is_aligned = |p: *const u8| -> bool { p.is_aligned_to(Self::align_of()) };

        assert!(is_aligned(ptr as *const u8));
        assert!(is_user_range(ptr as _, size_of_val(unsafe { &*ptr })));
        assert!(!ptr.is_null());
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl<T: UserSafeSized> UserSafe for T {
    fn align_of() -> usize {
        align_of::<T>()
    }

    unsafe fn from_raw_sized_unchecked(ptr: *mut u8, size: usize) -> *mut Self {
        assert_eq!(size, size_of::<T>());
        ptr as _
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl<T: UserSafeSized> UserSafe for [T] {
    fn align_of() -> usize {
        align_of::<T>()
    }

    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 在以下情况下，这个函数会 panic：
    ///
    /// * 元素的大小不能整除总大小
    unsafe fn from_raw_sized_unchecked(ptr: *mut u8, size: usize) -> *mut Self {
        let elem_size = size_of::<T>();
        assert_eq!(size % elem_size, 0);
        let len = size / elem_size;
        ptr.cast::<T>().cast_slice(len)
    }
}

/// 指向用户空间内存里某种类型的一个引用。`&UserRef<T>` 之于用户空间内存，就相当于
/// `&T` 之于飞地内存。对这块内存的访问只允许通过复制来进行，
/// 以避免 TOCTTOU（检查时和使用时不一致）的问题。复制之后，代码应该确保完整地
/// 检查这个值之后再使用它。
///
/// 也可以获取可变引用 `&mut UserRef<T>`。和
/// 普通的可变引用不同，它们并不是独占的。用户空间随时
/// 都可能写它背后的内存，所以不能假设
/// 所指向的内存是被独占借用的。这两种不同的引用类型
/// 仅仅用来表明意图：可变引用用于写入
/// 用户内存，不可变引用用于从用户内存读取。
#[unstable(feature = "sgx_platform", issue = "56975")]
#[repr(transparent)]
pub struct UserRef<T: ?Sized>(UnsafeCell<T>);
/// 一种位于用户空间内存里、拥有所有权的类型。`User<T>` 之于用户内存，就像 `Box<T>`
/// 之于飞地内存。对这块内存的访问只允许通过复制来进行，以避免
/// TOCTTOU（检查时和使用时不一致）的问题。这个值被丢弃时，相应的用户内存会被释放。
/// 复制之后，代码应该确保在使用之前完整地
/// 检查这个值。
#[unstable(feature = "sgx_platform", issue = "56975")]
pub struct User<T: UserSafe + ?Sized>(NonNull<UserRef<T>>);

#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl<T: UserSafeSized> Send for User<T> {}

#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl<T: UserSafeSized> Send for User<[T]> {}

trait NewUserRef<T: ?Sized> {
    unsafe fn new_userref(v: T) -> Self;
}

impl<T: ?Sized> NewUserRef<*mut T> for NonNull<UserRef<T>> {
    unsafe fn new_userref(v: *mut T) -> Self {
        // SAFETY: The caller has guaranteed the pointer is valid
        unsafe { NonNull::new_unchecked(v as _) }
    }
}

impl<T: ?Sized> NewUserRef<NonNull<T>> for NonNull<UserRef<T>> {
    unsafe fn new_userref(v: NonNull<T>) -> Self {
        // SAFETY: The caller has guaranteed the pointer is valid
        unsafe { NonNull::new_userref(v.as_ptr()) }
    }
}

/// 一种类型，它可以作为从用户空间安全复制数据的目的地。
///
/// # <a id="safety"></a>安全要求
///
/// 要求 `T` 和 `Self` 具有完全相同的内存布局。
#[unstable(feature = "sgx_platform", issue = "56975")]
pub unsafe trait UserSafeCopyDestination<T: ?Sized> {
    /// 返回一个指针，用来写入这个值。
    fn as_mut_ptr(&mut self) -> *mut T;
}

#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl<T> UserSafeCopyDestination<T> for T {
    fn as_mut_ptr(&mut self) -> *mut T {
        self as _
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl<T> UserSafeCopyDestination<[T]> for [T] {
    fn as_mut_ptr(&mut self) -> *mut [T] {
        self as _
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl<T> UserSafeCopyDestination<T> for MaybeUninit<T> {
    fn as_mut_ptr(&mut self) -> *mut T {
        self as *mut Self as _
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
unsafe impl<T> UserSafeCopyDestination<[T]> for [MaybeUninit<T>] {
    fn as_mut_ptr(&mut self) -> *mut [T] {
        self as *mut Self as _
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<T: ?Sized> User<T>
where
    T: UserSafe,
{
    // This function returns memory that is practically uninitialized, but is
    // not considered "unspecified" or "undefined" for purposes of an
    // optimizing compiler. This is achieved by returning a pointer from
    // from outside as obtained by `super::alloc`.
    fn new_uninit_bytes(size: usize) -> Self {
        unsafe {
            // Mustn't call alloc with size 0.
            let ptr = if size > 0 {
                rtunwrap!(Ok, super::alloc(size, T::align_of())) as _
            } else {
                crate::ptr::dangling_mut() // dangling pointer ok for size 0
            };
            if let Ok(v) = crate::panic::catch_unwind(|| T::from_raw_sized(ptr, size)) {
                User(NonNull::new_userref(v))
            } else {
                rtabort!("Got invalid pointer from alloc() usercall")
            }
        }
    }

    /// 把 `val` 复制到用户内存里新分配的空间中。
    pub fn new_from_enclave(val: &T) -> Self {
        unsafe {
            let mut user = Self::new_uninit_bytes(size_of_val(val));
            user.copy_from_enclave(val);
            user
        }
    }

    /// 从一个裸指针创建一个拥有所有权的 `User<T>`。
    ///
    /// # <a id="safety"></a>安全要求
    /// 调用者必须确保 `ptr` 指向一个 `T`，可以用 `free`
    /// usercall 释放，满足 `T` 的对齐要求，并且是被独占拥有的。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    /// 在以下情况下，这个函数会 panic：
    ///
    /// * 指针没有对齐
    /// * 指针为空
    /// * 指向的范围不在用户内存里
    pub unsafe fn from_raw(ptr: *mut T) -> Self {
        // SAFETY: the caller must uphold the safety contract for `from_raw`.
        unsafe { T::check_ptr(ptr) };
        User(unsafe { NonNull::new_userref(ptr) })
    }

    /// 把这个值转换成一个裸指针。这个值之后就不会再
    /// 被自动释放了。
    pub fn into_raw(self) -> *mut T {
        ManuallyDrop::new(self).0.as_ptr() as _
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<T> User<T>
where
    T: UserSafe,
{
    /// 在用户内存里为 `T` 分配空间。
    pub fn uninitialized() -> Self {
        Self::new_uninit_bytes(size_of::<T>())
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<T> User<[T]>
where
    [T]: UserSafe,
{
    /// 在用户内存里为一个含 `n` 个元素的 `[T]` 分配空间。
    pub fn uninitialized(n: usize) -> Self {
        Self::new_uninit_bytes(n * size_of::<T>())
    }

    /// 从一个裸的瘦指针和一个切片长度创建一个拥有所有权的 `User<[T]>`。
    ///
    /// # <a id="safety"></a>安全要求
    /// 调用者必须确保 `ptr` 指向 `len` 个 `T` 类型的元素，
    /// 可以用 `free` usercall 释放、满足 `T` 的对齐要求，并且
    /// 是被独占拥有的。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    /// 在以下情况下，这个函数会 panic：
    ///
    /// * 指针没有对齐
    /// * 指针为空
    /// * 指向的范围超出了地址空间
    /// * 指向的范围不在用户内存里
    pub unsafe fn from_raw_parts(ptr: *mut T, len: usize) -> Self {
        User(unsafe { NonNull::new_userref(<[T]>::from_raw_sized(ptr as _, len * size_of::<T>())) })
    }
}

/// 把切片 `(ptr, len)` 分成三部分，其中中间那一部分是
/// 按 `u64` 对齐的。
///
/// 返回值 `(prefix_len, mid_len, suffix_len)` 加起来等于 `len`。
/// 返回值满足这样的条件：内存区域 `(ptr + prefix_len,
/// mid_len)` 是可能的最大区域，其中 `ptr + prefix_len` 按
/// `u64` 对齐，并且 `mid_len` 是 `u64` 的字节大小的整数倍。这
/// 意味着可以保证 `prefix_len` 和 `suffix_len` 都小于
/// `u64` 的字节大小，并且 `(ptr, prefix_len)` 和 `(ptr + prefix_len +
/// mid_len, suffix_len)` 都不会跨越对齐边界。
// Standard Rust functions such as `<[u8]>::align_to::<u64>` and
// `<*const u8>::align_offset` aren't _guaranteed_ to compute the largest
// possible middle region, and as such can't be used.
fn u64_align_to_guaranteed(ptr: *const u8, mut len: usize) -> (usize, usize, usize) {
    const QWORD_SIZE: usize = size_of::<u64>();

    let offset = ptr as usize % QWORD_SIZE;

    let prefix_len = if intrinsics::unlikely(offset > 0) { QWORD_SIZE - offset } else { 0 };

    len = match len.checked_sub(prefix_len) {
        Some(remaining_len) => remaining_len,
        None => return (len, 0, 0),
    };

    let suffix_len = len % QWORD_SIZE;
    len -= suffix_len;

    (prefix_len, len, suffix_len)
}

unsafe fn copy_quadwords(src: *const u8, dst: *mut u8, len: usize) {
    unsafe {
        asm!(
            "rep movsq (%rsi), (%rdi)",
            inout("rcx") len / 8 => _,
            inout("rdi") dst => _,
            inout("rsi") src => _,
            options(att_syntax, nostack, preserves_flags)
        );
    }
}

/// 把 `len` 字节的数据从飞地指针 `src` 复制到用户空间的 `dst`
///
/// 这个函数通过确保所有对不可信内存的写入都满足下面两条之一，来缓解残留数据（stale data）漏洞：
///  - 前面有 VERW 指令，后面跟着 MFENCE; LFENCE 指令序列
///  - 或者是以 8 字节为单位，并且按 8 字节边界对齐
///
/// # <a id="panics"></a>可能引发 panic 的情况
/// 在以下情况下，这个函数会 panic：
///
/// * `src` 指针为空
/// * `dst` 指针为空
/// * `src` 内存范围不在飞地内存里
/// * `dst` 内存范围不在用户内存里
///
/// # <a id="references"></a>参考资料
///  - https://www.intel.com/content/www/us/en/security-center/advisory/intel-sa-00615.html
///  - https://www.intel.com/content/www/us/en/developer/articles/technical/software-security-guidance/technical-documentation/processor-mmio-stale-data-vulnerabilities.html#inpage-nav-3-2-2
pub(crate) unsafe fn copy_to_userspace(src: *const u8, dst: *mut u8, len: usize) {
    /// 和 `ptr::copy(src, dst, len)` 类似，只不过它使用的是英特尔推荐的
    /// 指令序列来处理未对齐的写入。
    unsafe fn write_bytewise_to_userspace(src: *const u8, dst: *mut u8, len: usize) {
        if intrinsics::likely(len == 0) {
            return;
        }

        unsafe {
            let mut seg_sel: u16 = 0;
            for off in 0..len {
                asm!("
                    mov %ds, ({seg_sel})
                    verw ({seg_sel})
                    movb {val}, ({dst})
                    mfence
                    lfence
                    ",
                    val = in(reg_byte) *src.add(off),
                    dst = in(reg) dst.add(off),
                    seg_sel = in(reg) &mut seg_sel,
                    options(nostack, att_syntax)
                );
            }
        }
    }

    assert!(!src.is_null());
    assert!(!dst.is_null());
    assert!(is_enclave_range(src, len));
    assert!(is_user_range(dst, len));
    assert!(len < isize::MAX as usize);
    assert!(!src.addr().overflowing_add(len).1);
    assert!(!dst.addr().overflowing_add(len).1);

    unsafe {
        let (len1, len2, len3) = u64_align_to_guaranteed(dst, len);
        let (src1, dst1) = (src, dst);
        let (src2, dst2) = (src1.add(len1), dst1.add(len1));
        let (src3, dst3) = (src2.add(len2), dst2.add(len2));

        write_bytewise_to_userspace(src1, dst1, len1);
        copy_quadwords(src2, dst2, len2);
        write_bytewise_to_userspace(src3, dst3, len3);
    }
}

/// 把 `len` 字节的数据从用户空间指针 `src` 复制到飞地指针 `dst`
///
/// 这个函数通过确保所有对不可信内存的读取都是按 8 字节对齐的，来缓解 AEPIC 泄漏漏洞
///
/// # <a id="panics"></a>可能引发 panic 的情况
/// 在以下情况下，这个函数会 panic：
///
/// * `src` 指针为空
/// * `dst` 指针为空
/// * `src` 内存范围不在用户内存里
/// * `dst` 内存范围不在飞地内存里
///
/// # <a id="references"></a>参考资料
///  - https://www.intel.com/content/www/us/en/security-center/advisory/intel-sa-00657.html
///  - https://www.intel.com/content/www/us/en/developer/articles/technical/software-security-guidance/advisory-guidance/stale-data-read-from-xapic.html
pub(crate) unsafe fn copy_from_userspace(src: *const u8, dst: *mut u8, len: usize) {
    /// 和 `ptr::copy(src, dst, len)` 类似，只不过它只使用按 u64 对齐的读取。
    ///
    /// # <a id="safety"></a>安全要求
    /// 源内存区域不能跨越对齐边界。
    unsafe fn read_misaligned_from_userspace(src: *const u8, dst: *mut u8, len: usize) {
        if intrinsics::likely(len == 0) {
            return;
        }

        unsafe {
            let offset: usize;
            let data: u64;
            // doing a memory read that's potentially out of bounds for `src`,
            // this isn't supported by Rust, so have to use assembly
            asm!("
                movl {src:e}, {offset:e}
                andl $7, {offset:e}
                andq $-8, {src}
                movq ({src}), {dst}
                ",
                src = inout(reg) src => _,
                offset = out(reg) offset,
                dst = out(reg) data,
                options(nostack, att_syntax, readonly, pure)
            );
            let data = data.to_le_bytes();
            ptr::copy_nonoverlapping(data.as_ptr().add(offset), dst, len);
        }
    }

    assert!(!src.is_null());
    assert!(!dst.is_null());
    assert!(is_user_range(src, len));
    assert!(is_enclave_range(dst, len));
    assert!(len < isize::MAX as usize);
    assert!(!(src as usize).overflowing_add(len).1);
    assert!(!(dst as usize).overflowing_add(len).1);

    unsafe {
        let (len1, len2, len3) = u64_align_to_guaranteed(src, len);
        let (src1, dst1) = (src, dst);
        let (src2, dst2) = (src1.add(len1), dst1.add(len1));
        let (src3, dst3) = (src2.add(len2), dst2.add(len2));

        read_misaligned_from_userspace(src1, dst1, len1);
        copy_quadwords(src2, dst2, len2);
        read_misaligned_from_userspace(src3, dst3, len3);
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<T: ?Sized> UserRef<T>
where
    T: UserSafe,
{
    /// 从一个裸指针创建一个 `&UserRef<[T]>`。
    ///
    /// # <a id="safety"></a>安全要求
    /// 调用者必须确保 `ptr` 指向一个 `T`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    /// 在以下情况下，这个函数会 panic：
    ///
    /// * 指针没有对齐
    /// * 指针为空
    /// * 指向的范围不在用户内存里
    pub unsafe fn from_ptr<'a>(ptr: *const T) -> &'a Self {
        // SAFETY: The caller must uphold the safety contract for `from_ptr`.
        unsafe { T::check_ptr(ptr) };
        unsafe { &*(ptr as *const Self) }
    }

    /// 从一个裸指针创建一个 `&mut UserRef<[T]>`。关于
    /// `&mut UserRef<T>` 的一些细微之处，请参阅这个结构的文档。
    ///
    /// # <a id="safety"></a>安全要求
    /// 调用者必须确保 `ptr` 指向一个 `T`。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    /// 在以下情况下，这个函数会 panic：
    ///
    /// * 指针没有对齐
    /// * 指针为空
    /// * 指向的范围不在用户内存里
    pub unsafe fn from_mut_ptr<'a>(ptr: *mut T) -> &'a mut Self {
        // SAFETY: The caller must uphold the safety contract for `from_mut_ptr`.
        unsafe { T::check_ptr(ptr) };
        unsafe { &mut *(ptr as *mut Self) }
    }

    /// 把 `val` 复制到用户内存里。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    /// 如果目的地的大小和来源的大小不一样，这个函数就会 panic。
    /// 对于切片这类动态大小的类型，这种情况是可能发生的。
    pub fn copy_from_enclave(&mut self, val: &T) {
        unsafe {
            assert_eq!(size_of_val(val), size_of_val(&*self.0.get()));
            copy_to_userspace(
                val as *const T as *const u8,
                self.0.get() as *mut T as *mut u8,
                size_of_val(val),
            );
        }
    }

    /// 从用户内存里复制出这个值，并把它放到 `dest` 里。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    /// 如果目的地的大小和来源的大小不一样，这个函数就会 panic。
    /// 对于切片这类动态大小的类型，这种情况是可能发生的。
    pub fn copy_to_enclave<U: ?Sized + UserSafeCopyDestination<T>>(&self, dest: &mut U) {
        unsafe {
            assert_eq!(size_of_val(dest), size_of_val(&*self.0.get()));
            copy_from_userspace(
                self.0.get() as *const T as *const u8,
                dest.as_mut_ptr() as *mut u8,
                size_of_val(dest),
            );
        }
    }

    /// 从这个引用获取一个裸指针。
    pub fn as_raw_ptr(&self) -> *const T {
        self as *const _ as _
    }

    /// 从这个引用获取一个裸指针。
    pub fn as_raw_mut_ptr(&mut self) -> *mut T {
        self as *mut _ as _
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<T> UserRef<T>
where
    T: UserSafe,
{
    /// 从用户内存里复制出这个值，放到飞地内存里。
    pub fn to_enclave(&self) -> T {
        unsafe {
            let mut data = mem::MaybeUninit::uninit();
            copy_from_userspace(self.0.get() as _, data.as_mut_ptr() as _, size_of::<T>());
            data.assume_init()
        }
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<T> UserRef<[T]>
where
    [T]: UserSafe,
{
    /// 从一个裸的瘦指针和一个切片长度创建一个 `&UserRef<[T]>`。
    ///
    /// # <a id="safety"></a>安全要求
    /// 调用者必须确保 `ptr` 指向 `n` 个 `T` 类型的元素。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    /// 在以下情况下，这个函数会 panic：
    ///
    /// * 指针没有对齐
    /// * 指针为空
    /// * 指向的范围超出了地址空间
    /// * 指向的范围不在用户内存里
    pub unsafe fn from_raw_parts<'a>(ptr: *const T, len: usize) -> &'a Self {
        // SAFETY: The caller must uphold the safety contract for `from_raw_parts`.
        unsafe { &*(<[T]>::from_raw_sized(ptr as _, len * size_of::<T>()).as_ptr() as *const Self) }
    }

    /// 从一个裸的瘦指针和一个切片长度创建一个 `&mut UserRef<[T]>`。
    /// 关于
    /// `&mut UserRef<T>` 的一些细微之处，请参阅这个结构的文档。
    ///
    /// # <a id="safety"></a>安全要求
    /// 调用者必须确保 `ptr` 指向 `n` 个 `T` 类型的元素。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    /// 在以下情况下，这个函数会 panic：
    ///
    /// * 指针没有对齐
    /// * 指针为空
    /// * 指向的范围超出了地址空间
    /// * 指向的范围不在用户内存里
    pub unsafe fn from_raw_parts_mut<'a>(ptr: *mut T, len: usize) -> &'a mut Self {
        // SAFETY: The caller must uphold the safety contract for `from_raw_parts_mut`.
        unsafe {
            &mut *(<[T]>::from_raw_sized(ptr as _, len * size_of::<T>()).as_ptr() as *mut Self)
        }
    }

    /// 获取一个指向这个用户切片第一个元素的裸指针。
    pub fn as_ptr(&self) -> *const T {
        self.0.get() as _
    }

    /// 获取一个指向这个用户切片第一个元素的裸指针。
    pub fn as_mut_ptr(&mut self) -> *mut T {
        self.0.get() as _
    }

    /// 获取这个用户切片里的元素个数。
    pub fn len(&self) -> usize {
        unsafe { self.0.get().len() }
    }

    /// 从用户内存里复制出这个值，并把它追加到 `dest`。
    pub fn append_to_enclave_vec(&self, dest: &mut Vec<T>) {
        dest.reserve(self.len());
        self.copy_to_enclave(&mut dest.spare_capacity_mut()[..self.len()]);
        // SAFETY: We reserve enough space above.
        unsafe { dest.set_len(dest.len() + self.len()) };
    }

    /// 从用户内存里复制出这个值，放到飞地内存里的一个向量中。
    pub fn to_enclave(&self) -> Vec<T> {
        let mut ret = Vec::with_capacity(self.len());
        self.append_to_enclave_vec(&mut ret);
        ret
    }

    /// 返回一个遍历这个切片的迭代器。
    pub fn iter(&self) -> Iter<'_, T>
    where
        T: UserSafe, // FIXME: should be implied by [T]: UserSafe?
    {
        unsafe { Iter((&*self.as_raw_ptr()).iter()) }
    }

    /// 返回一个允许修改每个值的迭代器。
    pub fn iter_mut(&mut self) -> IterMut<'_, T>
    where
        T: UserSafe, // FIXME: should be implied by [T]: UserSafe?
    {
        unsafe { IterMut((&mut *self.as_raw_mut_ptr()).iter_mut()) }
    }
}

/// 不可变的用户切片迭代器
///
/// 这个结构是由 `UserRef<[T]>` 上的 `iter` 方法创建的。
#[unstable(feature = "sgx_platform", issue = "56975")]
pub struct Iter<'a, T: 'a + UserSafe>(slice::Iter<'a, T>);

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<'a, T: UserSafe> Iterator for Iter<'a, T> {
    type Item = &'a UserRef<T>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        unsafe { self.0.next().map(|e| UserRef::from_ptr(e)) }
    }
}

/// 可变的用户切片迭代器
///
/// 这个结构是由 `UserRef<[T]>` 上的 `iter_mut` 方法创建的。
#[unstable(feature = "sgx_platform", issue = "56975")]
pub struct IterMut<'a, T: 'a + UserSafe>(slice::IterMut<'a, T>);

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<'a, T: UserSafe> Iterator for IterMut<'a, T> {
    type Item = &'a mut UserRef<T>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        unsafe { self.0.next().map(|e| UserRef::from_mut_ptr(e)) }
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<T: ?Sized> Deref for User<T>
where
    T: UserSafe,
{
    type Target = UserRef<T>;

    fn deref(&self) -> &Self::Target {
        unsafe { &*self.0.as_ptr() }
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<T: ?Sized> DerefMut for User<T>
where
    T: UserSafe,
{
    fn deref_mut(&mut self) -> &mut Self::Target {
        unsafe { &mut *self.0.as_ptr() }
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<T: ?Sized> Drop for User<T>
where
    T: UserSafe,
{
    fn drop(&mut self) {
        unsafe {
            let ptr = (*self.0.as_ptr()).0.get();
            super::free(ptr as _, size_of_val(&mut *ptr), T::align_of());
        }
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<T: CoerceUnsized<U>, U> CoerceUnsized<UserRef<U>> for UserRef<T> {}

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<T, I> Index<I> for UserRef<[T]>
where
    [T]: UserSafe,
    I: SliceIndex<[T]>,
    I::Output: UserSafe,
{
    type Output = UserRef<I::Output>;

    #[inline]
    fn index(&self, index: I) -> &UserRef<I::Output> {
        unsafe {
            if let Some(slice) = index.get(&*self.as_raw_ptr()) {
                UserRef::from_ptr(slice)
            } else {
                rtabort!("index out of range for user slice");
            }
        }
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
impl<T, I> IndexMut<I> for UserRef<[T]>
where
    [T]: UserSafe,
    I: SliceIndex<[T]>,
    I::Output: UserSafe,
{
    #[inline]
    fn index_mut(&mut self, index: I) -> &mut UserRef<I::Output> {
        unsafe {
            if let Some(slice) = index.get_mut(&mut *self.as_raw_mut_ptr()) {
                UserRef::from_mut_ptr(slice)
            } else {
                rtabort!("index out of range for user slice");
            }
        }
    }
}

#[unstable(feature = "sgx_platform", issue = "56975")]
impl UserRef<super::raw::ByteBuffer> {
    /// 把用户的 `ByteBuffer` 所指向的用户内存范围复制
    /// 到飞地内存里。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    /// 在用户的 `ByteBuffer` 中，如果出现以下情况，这个函数就会 panic：
    ///
    /// * 指针为空
    /// * 指向的范围超出了地址空间
    /// * 指向的范围不在用户内存里
    pub fn copy_user_buffer(&self) -> Vec<u8> {
        unsafe {
            let buf = self.to_enclave();
            if buf.len > 0 {
                User::from_raw_parts(buf.data as _, buf.len).to_enclave()
            } else {
                // Mustn't look at `data` or call `free` if `len` is `0`.
                Vec::with_capacity(0)
            }
        }
    }
}
