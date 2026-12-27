//! 通用工具，仅供内部使用。

/// 用来处理不可变字节的辅助方法。
pub(crate) trait ByteSlice {
    /// 按小端序（little-endian，低位字节放在前面）读取 8 个字节，作为一个 64 位整数。
    fn read_u64(&self) -> u64;

    /// 把一个 64 位整数按小端序写成 8 个字节。
    fn write_u64(&mut self, value: u64);

    /// 计算两个切片的长度差。
    fn offset_from(&self, other: &Self) -> isize;

    /// 从字节里一个接一个地解析并消耗数字。
    ///
    /// 返回同样的字节，但已消耗的数字被略去。遇到无效的数字就停止。
    fn parse_digits(&self, func: impl FnMut(u8)) -> &Self;
}

impl ByteSlice for [u8] {
    #[inline(always)] // inlining this is crucial to remove bound checks
    fn read_u64(&self) -> u64 {
        let mut tmp = [0; 8];
        tmp.copy_from_slice(&self[..8]);
        u64::from_le_bytes(tmp)
    }

    #[inline(always)] // inlining this is crucial to remove bound checks
    fn write_u64(&mut self, value: u64) {
        self[..8].copy_from_slice(&value.to_le_bytes())
    }

    #[inline]
    fn offset_from(&self, other: &Self) -> isize {
        other.len() as isize - self.len() as isize
    }

    #[inline]
    fn parse_digits(&self, mut func: impl FnMut(u8)) -> &Self {
        let mut s = self;

        while let Some((c, rest)) = s.split_first() {
            let c = c.wrapping_sub(b'0');
            if c < 10 {
                func(c);
                s = rest;
            } else {
                break;
            }
        }

        s
    }
}

/// 判断一个 8 字节的字节串（用一个 `u64` 表示）里的字符是否全是十进制
/// 数字。
///
/// 这里不关心这些字节是按什么顺序载入的。
pub(crate) fn is_8digits(v: u64) -> bool {
    let a = v.wrapping_add(0x4646_4646_4646_4646);
    let b = v.wrapping_sub(0x3030_3030_3030_3030);
    (a | b) & 0x8080_8080_8080_8080 == 0
}

/// 一种自定义的 64 位浮点类型，表示 `m * 2^p`。
/// p 是带偏移的（biased：存的是真实指数加上一个固定值），所以可以直接移位放进指数位里。（译注：原文这里写作 it be）
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct BiasedFp {
    /// 有效数字。
    pub m: u64,
    /// 带偏移的二进制指数。
    pub p_biased: i32,
}

impl BiasedFp {
    /// 表示 `0 ^ p`
    #[inline]
    pub const fn zero_pow2(p_biased: i32) -> Self {
        Self { m: 0, p_biased }
    }
}
