//! C 的「可变参数」（参数个数可以变）
//!
//! 也就是常说的「varargs」。

#[cfg(not(target_arch = "xtensa"))]
use crate::ffi::c_void;
use crate::fmt;
use crate::intrinsics::{va_arg, va_copy, va_end};
use crate::marker::PhantomCovariantLifetime;
#[allow(unused_imports)]
use crate::num::Complex;

// There are currently three flavors of how a C `va_list` is implemented for
// targets that Rust supports:
//
// - `va_list` is an opaque pointer
// - `va_list` is a struct
// - `va_list` is a single-element array, containing a struct
//
// The opaque pointer approach is the simplest to implement: the pointer just
// points to an array of arguments on the caller's stack.
//
// The struct and single-element array variants are more complex, but
// potentially more efficient because the additional state makes it
// possible to pass variadic arguments via registers.
//
// The Rust `VaList` type is ABI-compatible with the C `va_list`.
// The struct and pointer cases straightforwardly map to their Rust equivalents,
// but the single-element array case is special: in C, this type is subject to
// array-to-pointer decay.
//
// The `#[rustc_pass_indirectly_in_non_rustic_abis]` attribute is used to match
// the pointer decay behavior in Rust, while otherwise matching Rust semantics.
// This attribute ensures that the compiler uses the correct ABI for functions
// like `extern "C" fn takes_va_list(va: VaList<'_>)` by passing `va` indirectly.
//
// The Clang `BuiltinVaListKind` enumerates the `va_list` variations that Clang supports,
// and we mirror these here.
//
// For all current LLVM targets, `va_copy` lowers to `memcpy`. Hence the inner structs below all
// derive `Copy`. However, in the future we might want to support a target where `va_copy`
// allocates, or otherwise violates the requirements of `Copy`. Therefore `VaList` is only `Clone`.
crate::cfg_select! {
    all(
        target_arch = "aarch64",
        not(target_vendor = "apple"),
        not(target_os = "uefi"),
        not(windows)
    ) => {
        /// `va_list` 在 AArch64 ABI（应用二进制接口，规定编译后的程序怎样传参等）的实现。
        ///
        /// 详情见 [AArch64 过程调用标准][AArch64 Procedure Call Standard]。
        ///
        /// `va_copy` 用的是 `memcpy`：<https://github.com/llvm/llvm-project/blob/5aee01a3df011e660f26660bc30a8c94a1651d8e/llvm/lib/Target/AArch64/AArch64ISelLowering.cpp#L12682-L12700>
        ///
        /// [AArch64 Procedure Call Standard]:
        /// http://infocenter.arm.com/help/topic/com.arm.doc.ihi0055b/IHI0055B_aapcs64.pdf
        #[repr(C)]
        #[derive(Debug, Clone, Copy)]
        struct VaListInner {
            stack: *const c_void,
            gr_top: *const c_void,
            vr_top: *const c_void,
            gr_offs: i32,
            vr_offs: i32,
        }
    }
    all(target_arch = "powerpc", not(target_os = "uefi"), not(windows)) => {
        /// `va_list` 在 PowerPC ABI 上的实现。
        ///
        /// 详情见 [LLVM 源码][LLVM source]和 [GCC 头文件][GCC header]。
        ///
        /// `va_copy` 用的是 `memcpy`：<https://github.com/llvm/llvm-project/blob/5aee01a3df011e660f26660bc30a8c94a1651d8e/llvm/lib/Target/PowerPC/PPCISelLowering.cpp#L3755-L3764>
        ///
        /// [LLVM source]:
        /// https://github.com/llvm/llvm-project/blob/af9a4263a1a209953a1d339ef781a954e31268ff/llvm/lib/Target/PowerPC/PPCISelLowering.cpp#L4089-L4111
        /// [GCC header]: https://web.mit.edu/darwin/src/modules/gcc/gcc/ginclude/va-ppc.h
        #[repr(C)]
        #[derive(Debug, Clone, Copy)]
        #[rustc_pass_indirectly_in_non_rustic_abis]
        struct VaListInner {
            gpr: u8,
            fpr: u8,
            reserved: u16,
            overflow_arg_area: *const c_void,
            reg_save_area: *const c_void,
        }
    }
    target_arch = "s390x" => {
        /// `va_list` 在 s390x ABI 上的实现。
        ///
        /// 详情见 [S/390x ELF 应用二进制接口补充说明][S/390x ELF Application Binary Interface Supplement]。
        ///
        /// `va_copy` 用的是 `memcpy`：<https://github.com/llvm/llvm-project/blob/5aee01a3df011e660f26660bc30a8c94a1651d8e/llvm/lib/Target/SystemZ/SystemZISelLowering.cpp#L4457-L4472>
        ///
        /// [S/390x ELF Application Binary Interface Supplement]:
        /// https://docs.google.com/gview?embedded=true&url=https://github.com/IBM/s390x-abi/releases/download/v1.7/lzsabi_s390x.pdf
        #[repr(C)]
        #[derive(Debug, Clone, Copy)]
        #[rustc_pass_indirectly_in_non_rustic_abis]
        struct VaListInner {
            gpr: i64,
            fpr: i64,
            overflow_arg_area: *const c_void,
            reg_save_area: *const c_void,
        }
    }
    all(target_arch = "x86_64", not(target_os = "uefi"), not(windows)) => {
        /// `va_list` 在 x86_64 System V ABI 上的实现。
        ///
        /// 详情见 [System V AMD64 ABI]。
        ///
        /// `va_copy` 用的是 `memcpy`：<https://github.com/llvm/llvm-project/blob/5aee01a3df011e660f26660bc30a8c94a1651d8e/llvm/lib/Target/X86/X86ISelLowering.cpp#26319>
        /// （GitHub 无法显示该文件，请查找 `SDValue LowerVACOPY`。）
        ///
        /// [System V AMD64 ABI]:
        /// https://refspecs.linuxbase.org/elf/x86_64-abi-0.99.pdf
        #[repr(C)]
        #[derive(Debug, Clone, Copy)]
        #[rustc_pass_indirectly_in_non_rustic_abis]
        struct VaListInner {
            gp_offset: i32,
            fp_offset: i32,
            overflow_arg_area: *const c_void,
            reg_save_area: *const c_void,
        }
    }
    target_arch = "xtensa" => {
        /// `va_list` 在 Xtensa ABI 上的实现。
        ///
        /// 详情见 [LLVM 源码][LLVM source]。
        ///
        /// `va_copy` 用的是 `memcpy`：<https://github.com/llvm/llvm-project/blob/5aee01a3df011e660f26660bc30a8c94a1651d8e/llvm/lib/Target/Xtensa/XtensaISelLowering.cpp#L1260>
        ///
        /// [LLVM source]:
        /// https://github.com/llvm/llvm-project/blob/af9a4263a1a209953a1d339ef781a954e31268ff/llvm/lib/Target/Xtensa/XtensaISelLowering.cpp#L1211-L1215
        #[repr(C)]
        #[derive(Debug, Clone, Copy)]
        #[rustc_pass_indirectly_in_non_rustic_abis]
        struct VaListInner {
            stk: *const i32,
            reg: *const i32,
            ndx: i32,
        }
    }

    all(target_arch = "hexagon", target_env = "musl") => {
        /// `va_list` 在 Hexagon Musl 上的实现。
        ///
        /// 详情见 [LLVM 源码][LLVM source]。在裸机（不运行操作系统）上，Hexagon 使用不透明指针（看不到它所指数据的内部结构）。
        ///
        /// `va_copy` 用的是 `memcpy`：<https://github.com/llvm/llvm-project/blob/5aee01a3df011e660f26660bc30a8c94a1651d8e/llvm/lib/Target/Hexagon/HexagonISelLowering.cpp#L1087-L1102>
        ///
        /// [LLVM source]:
        /// https://github.com/llvm/llvm-project/blob/0cdc1b6dd4a870fc41d4b15ad97e0001882aba58/clang/lib/CodeGen/Targets/Hexagon.cpp#L407-L417
        #[repr(C)]
        #[derive(Debug, Clone, Copy)]
        #[rustc_pass_indirectly_in_non_rustic_abis]
        struct VaListInner {
            __current_saved_reg_area_pointer: *const c_void,
            __saved_reg_area_end_pointer: *const c_void,
            __overflow_area_pointer: *const c_void,
        }
    }

    // The fallback implementation, used for:
    //
    // - apple aarch64 (see https://github.com/rust-lang/rust/pull/56599)
    // - windows
    // - powerpc64 & powerpc64le
    // - uefi
    // - any other target for which we don't specify the `VaListInner` above
    //
    // In this implementation the `va_list` type is just an alias for an opaque pointer.
    // That pointer is probably just the next variadic argument on the caller's stack.
    _ => {
        /// `va_list` 的基本实现。
        ///
        /// `va_copy` 用的是 `memcpy`：<https://github.com/llvm/llvm-project/blob/87e8e7d8f0db53060ef2f6ef4ab612fc0f2b4490/llvm/lib/Transforms/IPO/ExpandVariadics.cpp#L127-L129>
        #[repr(transparent)]
        #[derive(Debug, Clone, Copy)]
        struct VaListInner {
            ptr: *const c_void,
        }
    }
}

/// 这是一个可变参数列表，在 ABI（应用二进制接口，规定编译后的程序怎样传参等）上与 C 的 `va_list` 兼容。
///
/// 编译器在 C 可变参数函数中对 `...` 脱糖（把简写展开成基本写法）时，会创建一个 `VaList`。
/// 这个值会自动初始化（相当于在 C 中调用 `va_start`）。
///
/// ```
/// use std::ffi::VaList;
///
/// /// # Safety
/// /// Must be passed at least `count` arguments of type `i32`.
/// unsafe extern "C" fn my_func(count: u32, ap: ...) -> i32 {
///     unsafe { vmy_func(count, ap) }
/// }
///
/// /// # Safety
/// /// Must be passed at least `count` arguments of type `i32`.
/// unsafe fn vmy_func(count: u32, mut ap: VaList<'_>) -> i32 {
///     let mut sum = 0;
///     for _ in 0..count {
///         sum += unsafe { ap.next_arg::<i32>() };
///     }
///     sum
/// }
///
/// assert_eq!(unsafe { my_func(1, 42i32) }, 42);
/// assert_eq!(unsafe { my_func(3, 42i32, -7i32, 20i32) }, 55);
/// ```
///
/// [`VaList::next_arg`] 方法读取可变参数列表中的下一个参数，
/// 相当于 C 的 `va_arg`。
///
/// 克隆 `VaList` 相当于调用 C 的 `va_copy`，会创建一个独立的游标（记录下一个参数的位置）。
/// 从这个游标读取参数，不会影响原游标。销毁 `VaList` 时做的事，
/// 相当于调用 C 的 `va_end`。
///
/// `VaList` 可跨越 FFI（外部函数接口，供不同语言互相调用）使用。它与当前平台的 `va_list`
/// 在内存布局和 ABI 上完全一致。
#[repr(transparent)]
#[lang = "va_list"]
#[stable(feature = "c_variadic", since = "1.99.0")]
pub struct VaList<'a> {
    inner: VaListInner,
    _marker: PhantomCovariantLifetime<'a>,
}

#[stable(feature = "c_variadic", since = "1.99.0")]
impl fmt::Debug for VaList<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // No need to include `_marker` in debug output.
        f.debug_tuple("VaList").field(&self.inner).finish()
    }
}

impl VaList<'_> {
    // Helper used in the implementation of the `va_copy` intrinsic.
    pub(crate) const fn duplicate(&self) -> Self {
        Self { inner: self.inner, _marker: self._marker }
    }
}

#[stable(feature = "c_variadic", since = "1.99.0")]
#[rustc_const_unstable(feature = "const_c_variadic", issue = "151787")]
const impl<'f> Clone for VaList<'f> {
    /// 克隆 [`VaList`]，为同一份可变参数列表创建另一个独立的游标。
    ///
    /// 对应 C 的 `va_copy`。
    #[inline]
    fn clone(&self) -> Self {
        // We only implement Clone and not Copy because some future target might not be able to
        // implement Copy (e.g. because it allocates). For the same reason we use an intrinsic
        // to do the copying: the fact that on all current targets, this is just `memcpy`, is an implementation
        // detail. The intrinsic lets Miri catch UB from code incorrectly relying on that implementation detail.
        va_copy(self)
    }
}

#[stable(feature = "c_variadic", since = "1.99.0")]
#[rustc_const_unstable(feature = "const_c_variadic", issue = "151787")]
const impl<'f> Drop for VaList<'f> {
    /// 销毁 [`VaList`]。
    ///
    /// 对应 C 的 `va_end`。
    #[inline]
    fn drop(&mut self) {
        // Call the rust `va_end` intrinsic, which is a no-op and does not map to LLVM `va_end`.
        // The rust intrinsic exists as a hook for Miri to check for UB.
        //
        // SAFETY: this variable argument list is being dropped, so won't be read from again.
        unsafe { va_end(self) }
    }
}

/// 可以用 [`VaList::next_arg`] 读取的类型。
///
/// 在当前平台上，凡是符合可变参数应用二进制
/// 接口（ABI）的原始类型，都实现了这个 trait（规定某类能力的接口）。以下类型总会实现它：
///
/// - [`c_int`]、[`c_long`] 和 [`c_longlong`]
/// - [`c_uint`]、[`c_ulong`] 和 [`c_ulonglong`]
/// - [`c_double`]
/// - `*const T` 和 `*mut T`
///
/// 不要直接依赖 `i32` 或 `usize` 等类型的实现，
/// 因为并非所有平台都提供这些实现。
///
/// # <a id="safety"></a>安全要求
///
/// C 传递可变参数时，会进行类型提升（用范围更大的类型传值）：比 [`c_int`] 小的有符号整数
/// 提升为 [`c_int`]，比 [`c_uint`] 小的无符号整数提升为 [`c_uint`]，
/// 而 [`c_float`] 提升为 [`c_double`]。凡是按这条规则
/// 要被提升的类型，都不能实现这个 trait。
///
/// 只有平台定义了 `__int128`
/// 类型，128 位整数才会实现这个 trait。
///
/// [`c_int`]: core::ffi::c_int
/// [`c_long`]: core::ffi::c_long
/// [`c_longlong`]: core::ffi::c_longlong
///
/// [`c_uint`]: core::ffi::c_uint
/// [`c_ulong`]: core::ffi::c_ulong
/// [`c_ulonglong`]: core::ffi::c_ulonglong
///
/// [`c_float`]: core::ffi::c_float
/// [`c_double`]: core::ffi::c_double
// We may unseal this trait in the future, but currently our `va_arg` implementations don't support
// types with a non-scalar layout. Inline assembly can be used to accept unsupported types in the
// meantime.
#[lang = "va_arg_safe"]
#[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
#[rustc_dyn_incompatible_trait]
pub impl(self) unsafe trait VaArgSafe {}

crate::cfg_select! {
    target_c_int = "i16" => {
        // When c_int/c_uint are i16/u16:
        //
        // - i8 is implicitly promoted to c_int in C, and cannot implement `VaArgSafe`.
        // - u8 is implicitly promoted to c_uint in C, and cannot implement `VaArgSafe`.
        #[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
        unsafe impl VaArgSafe for i16 {}
        #[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
        unsafe impl VaArgSafe for u16 {}
    }
    target_c_int = "i32" => {
        // When c_int/c_uint are i32/u32:
        //
        // - i8 and i16 are implicitly promoted to c_int in C, and cannot implement `VaArgSafe`.
        // - u8 and u16 are implicitly promoted to c_uint in C, and cannot implement `VaArgSafe`.
    }
}

crate::cfg_select! {
    target_arch = "avr" => {
        // c_double is f32 on this target.
        #[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
        unsafe impl VaArgSafe for f32 {}
    }
    _ => {
        // c_double is f64 on this target.
        //
        // - f32 is implicitly promoted to c_double in C, and cannot implement `VaArgSafe`.
    }
}

#[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
unsafe impl VaArgSafe for i32 {}
#[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
unsafe impl VaArgSafe for i64 {}
#[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
unsafe impl VaArgSafe for isize {}

#[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
unsafe impl VaArgSafe for u32 {}
#[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
unsafe impl VaArgSafe for u64 {}
#[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
unsafe impl VaArgSafe for usize {}

// Implement `VaArgSafe` for 128-bit integers on targets where clang provides `__int128`.
//
// GCC does not implement `__int128` for any 16-bit/32-bit target:
//
// https://gcc.gnu.org/onlinedocs/gcc-15.2.0/gcc/_005f_005fint128.html
//
// > There is no support in GCC for expressing an integer constant of type __int128 for targets
// > with long long integer less than 128 bits wide.
//
// Per https://learn.microsoft.com/en-us/cpp/cpp/data-type-ranges?view=msvc-170, MSVC does not
// define `__int128`.
//
// Clang is slightly more permissive: it defines `__int128` on wasm32 (a 32-bit target) and also
// does provide `__int128` on 64-bit `*-pc-windows-msvc`, and we follow suit.
cfg_select! {
    any(
        target_arch = "wasm32",
        all(target_arch = "x86_64", target_abi = "x32"),
        all(
            target_pointer_width = "64",
            any(
                target_arch = "aarch64",
                target_arch = "amdgpu",
                target_arch = "arm64ec",
                target_arch = "bpf",
                target_arch = "loongarch64",
                target_arch = "mips64",
                target_arch = "mips64r6",
                target_arch = "nvptx64",
                target_arch = "powerpc64",
                target_arch = "riscv64",
                target_arch = "s390x",
                target_arch = "sparc64",
                target_arch = "wasm64",
                target_arch = "x86_64",
            ),
        ),
    ) => {
        #[unstable_feature_bound(c_variadic_int128)]
        #[unstable(feature = "c_variadic_int128", issue = "155752")]
        unsafe impl VaArgSafe for i128 {}
        #[unstable_feature_bound(c_variadic_int128)]
        #[unstable(feature = "c_variadic_int128", issue = "155752")]
        unsafe impl VaArgSafe for u128 {}
    }
    _ => {
        #[repr(transparent)]
        #[derive(Clone, Copy)]
        // When there are no actual implementations on i128, declare the c_variadic_int128 feature
        // on a private type so that the feature is defined on all targets.
        #[unstable(feature = "c_variadic_int128", issue = "155752")]
        struct S(i32);
    }
}

#[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
unsafe impl VaArgSafe for f64 {}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[unstable_feature_bound(complex_numbers)]
#[unstable(feature = "complex_numbers", issue = "154023")]
unsafe impl VaArgSafe for Complex<f32> {}
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[unstable_feature_bound(complex_numbers)]
#[unstable(feature = "complex_numbers", issue = "154023")]
unsafe impl VaArgSafe for Complex<f64> {}

// Implement `VaArgSafe` for f128 on targets where either:
//
// - clang provides `__float128`
// - `long double` is IEEE f128 on the platform.
//
// When updating this cfg, also update the tests to match. Currently this condition
// is duplicated in:
//
// - tests/ui/c-variadic/roundtrip.rs
// - tests/run-make/c-link-to-rust-va-list-fn/checkrust.rs
//
// # Known incompatibilities
//
// Testing versus clang exposed bugs in clang. GCC has no known incompatibilities.
//
// - Clang <= 23 on sparc, see https://github.com/llvm/llvm-project/pull/214981.
// - Clang <= 23 on x86, see https://github.com/llvm/llvm-project/issues/217747.
cfg_select! {
    any(
        all(target_arch = "x86_64", not(target_vendor = "apple"), not(target_env = "msvc")),
        all(target_arch = "x86", not(target_vendor = "apple"), not(target_env = "msvc")),
        // PowerPC requires VSX (only little endian has it enabled by default).
        all(target_arch = "powerpc64", target_feature = "vsx"),
        all(
            not(windows),
            not(target_vendor = "apple"),
            any(
                target_arch = "aarch64",
                target_arch = "loongarch32",
                target_arch = "loongarch64",
                target_arch = "mips64",
                target_arch = "mips64r6",
                target_arch = "riscv32",
                target_arch = "riscv64",
                target_arch = "s390x",
                target_arch = "sparc",
                target_arch = "sparc64",
                target_arch = "wasm32",
                target_arch = "wasm64",
            ),
        ),
    ) => {
        #[unstable_feature_bound(f128)]
        #[unstable(feature = "f128", issue = "116909")]
        unsafe impl VaArgSafe for f128 {}

        #[cfg(target_arch = "x86_64")]
        #[unstable_feature_bound(complex_numbers)]
        #[unstable(feature = "complex_numbers", issue = "154023")]
        unsafe impl VaArgSafe for Complex<f128> {}
    }
    _ => { /* unsupported */ }
}

cfg_select! {
    any(target_os = "android", target_env = "ohos", target_env = "msvc", target_os = "uefi") => {
        /* x87_f80 is not used as long double */
    }
    target_arch = "x86" => {
        #[unstable_feature_bound(x87_f80)]
        #[unstable(feature = "x87_f80", issue = "163982")]
        unsafe impl VaArgSafe for crate::arch::x86::x87_f80 {}

        #[unstable_feature_bound(complex_numbers)]
        #[unstable(feature = "complex_numbers", issue = "154023")]
        unsafe impl VaArgSafe for Complex<crate::arch::x86::x87_f80> {}
    }
    target_arch = "x86_64" => {
        #[unstable_feature_bound(x87_f80)]
        #[unstable(feature = "x87_f80", issue = "163982")]
        unsafe impl VaArgSafe for crate::arch::x86_64::x87_f80 {}

        #[unstable_feature_bound(complex_numbers)]
        #[unstable(feature = "complex_numbers", issue = "154023")]
        unsafe impl VaArgSafe for Complex<crate::arch::x86_64::x87_f80> {}
    }
    _ => { /* x87_f80 is not defined */ }
}

cfg_select! {
    target_arch = "powerpc" => {
        #[unstable_feature_bound(powerpc_ppcf128)]
        #[unstable(feature = "powerpc_ppcf128", issue = "163323")]
        unsafe impl VaArgSafe for crate::arch::powerpc::ppcf128 {}
    }
    target_arch = "powerpc64" => {
        #[unstable_feature_bound(powerpc_ppcf128)]
        #[unstable(feature = "powerpc_ppcf128", issue = "163323")]
        unsafe impl VaArgSafe for crate::arch::powerpc64::ppcf128 {}
    }
    _ => { /* ppcf128 is not defined */ }
}

#[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
unsafe impl<T> VaArgSafe for *mut T {}
#[unstable(feature = "c_variadic_va_arg_safe", issue = "162911", implied_by = "c_variadic")]
unsafe impl<T> VaArgSafe for *const T {}

// Check that relevant `core::ffi` types implement `VaArgSafe`.
const _: () = {
    const fn va_arg_safe_check<T: VaArgSafe>() {}

    va_arg_safe_check::<crate::ffi::c_int>();
    va_arg_safe_check::<crate::ffi::c_uint>();
    va_arg_safe_check::<crate::ffi::c_long>();

    va_arg_safe_check::<crate::ffi::c_ulong>();
    va_arg_safe_check::<crate::ffi::c_longlong>();
    va_arg_safe_check::<crate::ffi::c_ulonglong>();

    va_arg_safe_check::<crate::ffi::c_double>();

    va_arg_safe_check::<*const crate::ffi::c_void>();
    va_arg_safe_check::<*mut crate::ffi::c_void>();

    va_arg_safe_check::<*const crate::ffi::c_char>();
    va_arg_safe_check::<*mut crate::ffi::c_char>();
};

impl<'f> VaList<'f> {
    /// 读取可变参数列表中的下一个参数。
    ///
    /// 只有实现了 [`VaArgSafe`] 的类型才能从可变参数列表中读取。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 只有以下条件全部满足，调用这个函数才是安全的：
    ///
    /// - 还有一个 C 可变参数可以读取。
    /// - 参数的实际类型 `U` 与 `T` 兼容（见下文的定义）。
    /// - 如果 `U` 和 `T` 都是整数类型，调用方传入的值必须
    /// 能用这两种类型表示。
    /// - 如果 `T` 没有实现 [`Copy`]，那么不能已经用 `next_arg`
    /// 从这个 `VaList` 的 [`clone`][VaList::clone] 副本中读过这个参数。
    /// （目前实现 [`VaArgSafe`] 的类型都实现了 [`Copy`]，
    /// 但将来可能会变。）
    ///
    /// 以下情况中，类型 `T` 和 `U` 兼容：
    ///
    /// - `T` 和 `U` 是同一种类型。
    /// - `T` 和 `U` 都是整数类型，且占用的空间一样大。
    /// - `T` 和 `U` 都是指针，且它们指向的类型兼容。
    /// - `T` 是指向 [`c_void`] 的指针，`U` 是指向 [`i8`] 或 [`u8`] 的指针，或者反过来。
    ///
    /// [`c_void`]: core::ffi::c_void
    #[inline] // Avoid codegen when not used to help backends that don't support VaList.
    #[stable(feature = "c_variadic", since = "1.99.0")]
    #[rustc_const_unstable(feature = "const_c_variadic", issue = "151787")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    pub const unsafe fn next_arg<T: VaArgSafe>(&mut self) -> T {
        // SAFETY: the caller must uphold the safety contract for `va_arg`.
        unsafe { va_arg(self) }
    }
}

// Checks (via an assert in `compiler/rustc_ty_utils/src/abi.rs`) that the C ABI for the current
// target correctly implements `rustc_pass_indirectly_in_non_rustic_abis`.
const _: () = {
    #[repr(C)]
    #[rustc_pass_indirectly_in_non_rustic_abis]
    struct Type(usize);

    const extern "C" fn c(_: Type) {}

    c(Type(0))
};
