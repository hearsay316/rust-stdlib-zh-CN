//! 用 SVE 加速的 `Vec::retain_mut` 实现。
//!
//! 每个 64 个元素的块（chunk）都按两阶段算法处理：
//! - 阶段 A（标量，即不用向量指令、一次处理一个元素）：按顺序对每个元素恰好求值一次判断函数（predicate，用来判断元素是否该保留的函数），把结果写进一个布尔掩码（bool mask，由 true/false 组成的标记表）。
//! - 阶段 B（SVE）：使用 `COMPACT` 指令把要保留的元素压紧排在一起。

use core::{cmp, mem, ptr};

use super::Vec;
use crate::alloc::Allocator;

const CHUNK_SIZE: usize = 64;

pub(super) const MIN_SVE_SIZE_1: usize = 32;
pub(super) const MIN_SVE_SIZE_2: usize = 32;
pub(super) const MIN_SVE_SIZE_4: usize = 64;
pub(super) const MIN_SVE_SIZE_8: usize = 64;

/// SVE 版 retain 路径所用的守卫（guard，负责在出事时收拾局面的对象）。发生 panic（程序出错中止）时，这个守卫会：
/// 1. 用标量方式（逐个处理）把当前块中已经判定过的前缀部分压紧。
/// 2. 把没有动过的尾部向前复制。
/// 3. 设置 Vec 的长度。
struct PanicGuard<'a, T, A: Allocator> {
    v: &'a mut Vec<T, A>,
    /// 当前块在 Vec 中的起始下标。
    read: usize,
    /// 写入游标（由前面各个块累计得到）。
    write: usize,
    /// 当前块中有多少个元素已经被判断函数判定过了。
    decided: usize,

    mask: &'a mut [bool; CHUNK_SIZE],
    /// Vec 原来的长度。
    original_len: usize,
}

impl<T, A: Allocator> Drop for PanicGuard<'_, T, A> {
    #[cold]
    fn drop(&mut self) {
        // Scalar-compress the decided prefix: move kept elements to write position.
        let mut dst = self.write;
        for i in 0..self.decided {
            if self.mask[i] {
                // SAFETY: read + i < original_len (in-bounds).
                let src = unsafe { self.v.as_ptr().add(self.read + i) };
                // SAFETY: Continued from above.
                let dst_ptr = unsafe { self.v.as_mut_ptr().add(dst) };
                // SAFETY: src and dst_ptr < original_len
                unsafe { ptr::copy(src, dst_ptr, 1) };
                dst += 1;
            }
        }

        // Copy the untouched tail.
        let untouched_start = self.read + self.decided;
        let untouched_len = self.original_len - untouched_start;
        if untouched_len > 0 {
            // SAFETY: untouched_start..original_len are valid; dst + untouched_len <= original_len.
            unsafe {
                ptr::copy(
                    self.v.as_ptr().add(untouched_start),
                    self.v.as_mut_ptr().add(dst),
                    untouched_len,
                );
            }
            dst += untouched_len;
        }

        // SAFETY: After filling holes, all items are in contiguous memory.
        unsafe { self.v.set_len(dst) };
    }
}

/// # <a id="safety"></a>安全要求
///
/// - `size_of::<T>() == 1/2/4/8`
/// - 在 aarch64 + SVE 目标平台上调用。
pub(crate) unsafe fn chunked_retain<T, F, A: Allocator>(v: &mut Vec<T, A>, mut f: F)
where
    F: FnMut(&mut T) -> bool,
{
    let original_len = v.len();
    let mut guard = PanicGuard {
        v,
        read: 0,
        write: 0,
        decided: 0,
        mask: &mut [false; CHUNK_SIZE],
        original_len,
    };

    while guard.read < guard.original_len {
        let chunk_len = cmp::min(CHUNK_SIZE, guard.original_len - guard.read);

        guard.decided = 0;

        // Phase A: scalar predicate evaluation (exactly once, in order).
        for i in 0..chunk_len {
            // SAFETY: read + i < original_len
            let cur = unsafe { &mut *guard.v.as_mut_ptr().add(guard.read + i) };
            guard.mask[i] = f(cur);
            guard.decided = i + 1;
            if !guard.mask[i] {
                // SAFETY: read + i < original_len, and after marking `mask` and `decided`,
                // the guard can properly handles the case where drop_in_place panics.
                unsafe { ptr::drop_in_place(cur) };
            }
        }

        // Phase B: SVE compress.
        let kept = match mem::size_of::<T>() {
            // SAFETY: write <= read and the dispatch guarantees size_of::<T>() matches
            // the kernel lane width.
            1 => unsafe {
                compact8_kernel(
                    guard.v.as_mut_ptr().add(guard.read),
                    guard.v.as_mut_ptr().add(guard.write),
                    guard.mask.as_ptr(),
                    chunk_len,
                )
            },
            // SAFETY: Same as above.
            2 => unsafe {
                compact16_kernel(
                    guard.v.as_mut_ptr().add(guard.read),
                    guard.v.as_mut_ptr().add(guard.write),
                    guard.mask.as_ptr(),
                    chunk_len,
                )
            },
            // SAFETY: Same as above.
            4 => unsafe {
                compact32_kernel(
                    guard.v.as_mut_ptr().add(guard.read),
                    guard.v.as_mut_ptr().add(guard.write),
                    guard.mask.as_ptr(),
                    chunk_len,
                )
            },
            // SAFETY: Same as above.
            8 => unsafe {
                compact64_kernel(
                    guard.v.as_mut_ptr().add(guard.read),
                    guard.v.as_mut_ptr().add(guard.write),
                    guard.mask.as_ptr(),
                    chunk_len,
                )
            },
            _ => unreachable!(),
        };

        guard.write += kept;
        guard.read += chunk_len;
    }

    // SAFETY: write <= original_len, all retained elements are packed at the front.
    unsafe { guard.v.set_len(guard.write) };
    mem::forget(guard);
}

macro_rules! sve_compact_kernel {
    (
        $name:ident,
        size = $size:literal,
        lane = $lane:literal,
        mem_lane = $mem_lane:literal,
        shift = $shift:literal,
        inc = $inc:literal
    ) => {
        /// SVE 压缩内核（kernel，一小段核心计算代码）：把要保留的元素从 `src` 压紧挪到 `dst`，
        /// 保留哪些由 `mask` 决定。返回保留下来的元素个数。
        ///
        /// # <a id="safety"></a>安全要求
        ///
        /// - `src` 有效，可以从中读取 `chunk_len` 个 `T`；`dst` 有效，可以进行 `chunk_len` 次
        ///   写入；`mask` 有效，可以进行 `chunk_len` 次 bool 读取。
        /// - `size_of::<T>()` 等于这个内核的通道宽度（lane width），以字节计。
        #[target_feature(enable = "sve")]
        #[inline]
        unsafe fn $name<T>(
            src: *const T,
            dst: *mut T,
            mask: *const bool,
            chunk_len: usize,
        ) -> usize {
            debug_assert_eq!(mem::size_of::<T>(), $size);

            let idx_in = 0usize;
            let mut idx_out = 0usize;
            // SVE intrinsics require treating the data as integers, which doesn't
            // correctly handle provenance and uninitialized padding.
            //
            // SAFETY: whilelo predicates every load/store to the remaining elements.
            unsafe {
                core::arch::asm!(
                    concat!("whilelo p0.", $lane, ", xzr, {len}"),
                    "2:",
                    concat!("ld1b {{ z0.", $lane, " }}, p0/z, [{mask}, {idx_in}]"),
                    concat!("cmpne p1.", $lane, ", p0/z, z0.", $lane, ", #0"),
                    concat!("ld1", $mem_lane, " {{ z1.", $lane, " }}, p1/z, [{src}, {idx_in}", $shift, "]"),
                    concat!("compact z1.", $lane, ", p1, z1.", $lane),
                    concat!("cntp {kept}, p0, p1.", $lane),
                    concat!("whilelo p2.", $lane, ", xzr, {kept}"),
                    concat!("st1", $mem_lane, " {{ z1.", $lane, " }}, p2, [{dst}, {idx_out}", $shift, "]"),
                    concat!("add {idx_out}, {idx_out}, {kept}"),
                    concat!("inc", $inc, " {idx_in}"),
                    concat!("whilelo p0.", $lane, ", {idx_in}, {len}"),
                    "b.first 2b",
                    src = in(reg) src,
                    dst = in(reg) dst,
                    mask = in(reg) mask,
                    len = in(reg) chunk_len,
                    idx_in = inout(reg) idx_in => _,
                    idx_out = inout(reg) idx_out,
                    kept = out(reg) _,
                    out("p0") _,
                    out("p1") _,
                    out("p2") _,
                    out("z0") _,
                    out("z1") _,
                    options(nostack),
                );
            }
            idx_out
        }
    };
}

sve_compact_kernel!(compact8_kernel, size = 1, lane = "s", mem_lane = "b", shift = "", inc = "w");

sve_compact_kernel!(
    compact16_kernel,
    size = 2,
    lane = "s",
    mem_lane = "h",
    shift = ", lsl #1",
    inc = "w"
);

sve_compact_kernel!(
    compact32_kernel,
    size = 4,
    lane = "s",
    mem_lane = "w",
    shift = ", lsl #2",
    inc = "w"
);

sve_compact_kernel!(
    compact64_kernel,
    size = 8,
    lane = "d",
    mem_lane = "d",
    shift = ", lsl #3",
    inc = "d"
);
