//! SIMD（单指令多数据，即一条指令同时处理多个值）的编译器内在函数（intrinsic，由编译器直接实现的函数）。
//!
//! 在这个模块里，“向量”（vector）指的是任何采用了 `repr(simd)` 的类型。

pub mod scalable;

use crate::marker::ConstParamTy;

/// 往向量里插入一个元素，并返回更新后的向量。
///
/// `T` 必须是元素类型为 `U` 的向量，而且 `idx` 必须是 `const`（编译期常量）。
///
/// # <a id="safety"></a>安全要求
///
/// `idx` 必须在向量的范围内（不能越界）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_insert<T, U>(x: T, idx: u32, val: U) -> T;

/// 从向量中取出一个元素。
///
/// `T` 必须是元素类型为 `U` 的向量，而且 `idx` 必须是 `const`（编译期常量）。
///
/// # <a id="safety"></a>安全要求
///
/// `idx` 必须是常量（const），并且在向量的范围内（不能越界）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_extract<T, U>(x: T, idx: u32) -> U;

/// 往向量里插入一个元素，并返回更新后的向量。
///
/// `T` 必须是元素类型为 `U` 的向量。
///
/// 如果下标（index）是 `const`，[`simd_insert`] 可能会生成更好的汇编代码（assembly，即 CPU 实际执行的指令）。
///
/// # <a id="safety"></a>安全要求
///
/// `idx` 必须在向量的范围内（不能越界）。
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn simd_insert_dyn<T, U>(x: T, idx: u32, val: U) -> T;

/// 从向量中取出一个元素。
///
/// `T` 必须是元素类型为 `U` 的向量。
///
/// 如果下标（index）是 `const`，[`simd_extract`] 可能会生成更好的汇编代码（assembly，即 CPU 实际执行的指令）。
///
/// # <a id="safety"></a>安全要求
///
/// `idx` 必须在向量的范围内（不能越界）。
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn simd_extract_dyn<T, U>(x: T, idx: u32) -> U;

/// 创建一个向量，它的每个通道（lane，向量里放一个元素的位置）都是给定的值。
///
/// `T` 必须是元素类型为 `U` 的向量。
#[rustc_nounwind]
#[rustc_intrinsic]
pub const unsafe fn simd_splat<T, U>(value: U) -> T;

/// 把两个 SIMD 向量逐元素相加（也就是对两个向量里位置相同的元素分别相加）。
///
/// `T` 必须是由整数或浮点数组成的向量。
/// 对整数使用回绕运算（wrapping，溢出时绕到另一头继续算）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_add<T>(x: T, y: T) -> T;

/// 逐元素地用 `lhs` 减去 `rhs`。
///
/// `T` 必须是由整数或浮点数组成的向量。
/// 对整数使用回绕运算（wrapping，溢出时绕到另一头继续算）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_sub<T>(lhs: T, rhs: T) -> T;

/// 把两个 SIMD 向量逐元素相乘。
///
/// `T` 必须是由整数或浮点数组成的向量。
/// 对整数使用回绕运算（wrapping，溢出时绕到另一头继续算）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_mul<T>(x: T, y: T) -> T;

/// 逐元素地用 `lhs` 除以 `rhs`。
///
/// `T` 必须是由整数或浮点数组成的向量。
///
/// # <a id="safety"></a>安全要求
/// 对整数来说，`rhs` 不能包含任何为 0 的元素。
/// 另外，对有符号整数，`<int>::MIN / -1` 属于未定义行为（Rust 不规定会发生什么）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_div<T>(lhs: T, rhs: T) -> T;

/// 逐元素地求两个向量相除的余数。
///
/// `T` 必须是由整数或浮点数组成的向量。
///
/// # <a id="safety"></a>安全要求
/// 对整数来说，`rhs` 不能包含任何为 0 的元素。
/// 另外，对有符号整数，`<int>::MIN / -1` 属于未定义行为（Rust 不规定会发生什么）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_rem<T>(lhs: T, rhs: T) -> T;

/// 逐元素地把向量左移；如果移位溢出，就是未定义行为（UB，Rust 不规定会发生什么）。
///
/// 把 `lhs` 左移 `rhs` 位，空出来的位置补 0。
///
/// `T` 必须是由整数组成的向量。
///
/// # <a id="safety"></a>安全要求
///
/// `rhs` 的每个元素都必须在 `0..<int>::BITS` 这个范围内。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_shl<T>(lhs: T, rhs: T) -> T;

/// 逐元素地把向量右移；如果移位溢出，就是未定义行为（UB，Rust 不规定会发生什么）。
///
/// `T` 必须是由整数组成的向量。
///
/// 把 `lhs` 右移 `rhs` 位；对有符号类型，空出来的位置补上符号位（表示正负的那一位）。
///
/// # <a id="safety"></a>安全要求
///
/// `rhs` 的每个元素都必须在 `0..<int>::BITS` 这个范围内。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_shr<T>(lhs: T, rhs: T) -> T;

/// 逐元素地对向量做漏斗左移（funnel shift）；如果移位溢出，就是未定义行为（UB，Rust 不规定会发生什么）。
///
/// 逐元素地把 `a` 和 `b` 拼接在一起（`a` 放在高位那一半），
/// 得到一个长度相同的向量，但每个元素的宽度都是原来的两倍。
/// 然后把这个向量逐元素左移 `shift` 位，空出来的位置补 0，
/// 再取出每个元素里高位那一半。如果 `a` 和 `b`
/// 相同，这就等价于逐元素的循环左移（rotate left）操作。
///
/// `T` 必须是由整数组成的向量。
///
/// # <a id="safety"></a>安全要求
///
/// `shift` 的每个元素都必须在 `0..<int>::BITS` 这个范围内。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_funnel_shl<T>(a: T, b: T, shift: T) -> T;

/// 逐元素地对向量做漏斗右移（funnel shift）；如果移位溢出，就是未定义行为（UB，Rust 不规定会发生什么）。
///
/// 逐元素地把 `a` 和 `b` 拼接在一起（`a` 放在高位那一半），
/// 得到一个长度相同的向量，但每个元素的宽度都是原来的两倍。
/// 然后把这个向量逐元素右移 `shift` 位，空出来的位置补 0，
/// 再取出每个元素里低位那一半。如果 `a` 和 `b`
/// 相同，这就等价于逐元素的循环右移（rotate right）操作。
///
/// `T` 必须是由整数组成的向量。
///
/// # <a id="safety"></a>安全要求
///
/// `shift` 的每个元素都必须在 `0..<int>::BITS` 这个范围内。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_funnel_shr<T>(a: T, b: T, shift: T) -> T;

/// 计算无进位乘积（carry-less product）。
///
/// 它和竖式乘法类似，只是进位会被直接丢掉。
///
/// 这个运算可以用来模拟多项式环（polynomial ring，把多项式当作元素、可以相加相乘的一套体系）`GF(2)[X]` 里的乘法，这个环建立在
/// `GF(2)`（只含 0 和 1 的域）之上。
///
/// `T` 必须是由整数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn simd_carryless_mul<T>(a: T, b: T) -> T;

/// 对向量逐元素做“与”（AND）运算。
///
/// `T` 必须是由整数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_and<T>(x: T, y: T) -> T;

/// 对向量逐元素做“或”（OR）运算。
///
/// `T` 必须是由整数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_or<T>(x: T, y: T) -> T;

/// 对向量逐元素做“异或”（XOR）运算。
///
/// `T` 必须是由整数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_xor<T>(x: T, y: T) -> T;

/// 对向量逐元素做数值类型转换（cast）。
///
/// `T` 和 `U` 必须是由整数或浮点数组成的向量，并且长度必须相同。
///
/// 把浮点数转换成整数时，结果会被截断（直接去掉小数部分）。如果结果超出了目标类型能表示的范围，就是未定义行为（UB，Rust 不规定会发生什么）。
/// 把整数转换成浮点数时，结果会被舍入（取近似值）。
/// 其他情况下，会截断或扩展这个值；对有符号整数会保持符号不变。
///
/// # <a id="safety"></a>安全要求
/// 从整数类型转换总是安全的。
/// 在两种浮点类型之间转换也总是安全的。
///
/// 把浮点数转换成整数时会截断，遵循的规则和 `to_int_unchecked` 相同。
/// 具体来说，每个元素都必须：
/// * 不是 `NaN`（非数字）
/// * 不是无穷大
/// * 在去掉小数部分之后，能被返回类型表示（也就是落在返回类型能表示的范围内）
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_cast<T, U>(x: T) -> U;

/// 对向量逐元素做数值类型转换（cast）。
///
/// `T` 和 `U` 必须是由整数或浮点数组成的向量，并且长度必须相同。
///
/// 和 `simd_cast` 类似，但浮点数转整数时采用饱和处理（saturating，超出范围就取边界值；NaN 会变成 0）。
/// 这和普通的 `as` 转换一致，而且总是安全的。
///
/// 把浮点数转换成整数时，结果会被截断（直接去掉小数部分）。
/// 把整数转换成浮点数时，结果会被舍入（取近似值）。
/// 其他情况下，会截断或扩展这个值；对有符号整数会保持符号不变。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_as<T, U>(x: T) -> U;

/// 对向量逐元素取相反数（求负）。
///
/// `T` 必须是由整数或浮点数组成的向量。
/// 对整数使用回绕运算（wrapping，溢出时绕到另一头继续算）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_neg<T>(x: T) -> T;

/// 逐元素地返回向量的绝对值。
///
/// `T` 必须是由浮点原始类型（Rust 自带的基本浮点数类型）组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_fabs<T>(x: T) -> T;

/// 逐元素地返回两个向量中较小的那个值。
///
/// `T` 必须是由浮点原始类型（Rust 自带的基本浮点数类型）组成的向量。
///
/// 它的行为和 IEEE 754-2019 标准里的 minimumNumber 一样，*除了*一点：它不会确定地排列带符号的
/// 零（+0 和 -0）的先后顺序。具体来说，对向量里的每个通道（lane，向量里放一个元素的位置）：
/// 如果两个参数中有一个是 NaN（quiet 或 signaling，即静默 NaN 或会发出信号的 NaN），就返回另一个参数。如果
/// 两个参数都是 NaN，就返回 NaN。如果两个输入比较下来相等（比如 `+0.0`
/// 和 `-0.0` 的情况），那么返回哪一个是不确定的。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_minimum_number_nsz<T>(x: T, y: T) -> T;

/// 逐元素地返回两个向量中较大的那个值。
///
/// `T` 必须是由浮点原始类型（Rust 自带的基本浮点数类型）组成的向量。
///
/// 它的行为和 IEEE 754-2019 标准里的 maximumNumber 一样，*除了*一点：它不会确定地排列带符号的
/// 零（+0 和 -0）的先后顺序。具体来说，对向量里的每个通道（lane，向量里放一个元素的位置）：
/// 如果两个参数中有一个是 NaN（quiet 或 signaling，即静默 NaN 或会发出信号的 NaN），就返回另一个参数。如果
/// 两个参数都是 NaN，就返回 NaN。如果两个输入比较下来相等（比如 `+0.0`
/// 和 `-0.0` 的情况），那么返回哪一个是不确定的。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_maximum_number_nsz<T>(x: T, y: T) -> T;

/// 逐元素地检验两个向量是否相等。
///
/// `T` 必须是由整数或浮点数组成的向量。
///
/// `U` 必须是由整数组成的向量，它的元素个数和每个元素的大小（占多少位）都要和 `T` 相同。
///
/// 结果为假时返回 `0`，为真时返回 `!0`（即全部二进制位都是 1 的值）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_eq<T, U>(x: T, y: T) -> U;

/// 逐元素地检验两个向量是否不相等。
///
/// `T` 必须是由整数或浮点数组成的向量。
///
/// `U` 必须是由整数组成的向量，它的元素个数和每个元素的大小（占多少位）都要和 `T` 相同。
///
/// 结果为假时返回 `0`，为真时返回 `!0`（即全部二进制位都是 1 的值）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_ne<T, U>(x: T, y: T) -> U;

/// 逐元素地检验 `x` 是否小于 `y`。
///
/// `T` 必须是由整数或浮点数组成的向量。
///
/// `U` 必须是由整数组成的向量，它的元素个数和每个元素的大小（占多少位）都要和 `T` 相同。
///
/// 结果为假时返回 `0`，为真时返回 `!0`（即全部二进制位都是 1 的值）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_lt<T, U>(x: T, y: T) -> U;

/// 逐元素地检验 `x` 是否小于或等于 `y`。
///
/// `T` 必须是由整数或浮点数组成的向量。
///
/// `U` 必须是由整数组成的向量，它的元素个数和每个元素的大小（占多少位）都要和 `T` 相同。
///
/// 结果为假时返回 `0`，为真时返回 `!0`（即全部二进制位都是 1 的值）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_le<T, U>(x: T, y: T) -> U;

/// 逐元素地检验 `x` 是否大于 `y`。
///
/// `T` 必须是由整数或浮点数组成的向量。
///
/// `U` 必须是由整数组成的向量，它的元素个数和每个元素的大小（占多少位）都要和 `T` 相同。
///
/// 结果为假时返回 `0`，为真时返回 `!0`（即全部二进制位都是 1 的值）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_gt<T, U>(x: T, y: T) -> U;

/// 逐元素地检验 `x` 是否大于或等于 `y`。
///
/// `T` 必须是由整数或浮点数组成的向量。
///
/// `U` 必须是由整数组成的向量，它的元素个数和每个元素的大小（占多少位）都要和 `T` 相同。
///
/// 结果为假时返回 `0`，为真时返回 `!0`（即全部二进制位都是 1 的值）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_ge<T, U>(x: T, y: T) -> U;

/// 按照常量下标（const indices）重排（shuffle）两个向量的元素。
///
/// `T` 必须是一个向量。
///
/// `U` 必须是一个由 `u32` 组成的 **const**（编译期常量）向量。也就是说，它要么引用一个有名字的常量（named
/// const），要么以一个内联的 const 表达式（inline const）的形式给出，也就是写成 `const { ... }`。
///
/// `V` 必须是一个向量，它的元素类型和 `T` 相同，长度和 `U` 相同。
///
/// 返回一个新向量，它的第 `i` 个元素取自 `xy[idx[i]]`，这里的 `xy`
/// 是 `x` 和 `y` 拼接后的向量。如果 `idx[i]` 越界，就会产生编译期错误。越界指的是超出了
/// `xy` 的范围。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_shuffle<T, U, V>(x: T, y: T, idx: U) -> V;

/// 读取一个由指针组成的向量，也就是按其中的指针读出它们指向的值。
///
/// `T` 必须是一个向量。
///
/// `U` 必须是一个由指针组成的向量，这些指针指向 `T` 的元素类型，并且向量长度和 `T` 相同。
///
/// `V` 必须是一个由整数组成的向量，长度和 `T` 相同（但每个元素的大小随意）。
///
/// 对 `ptr` 里的每个指针，如果 `mask` 中对应的值是 `!0`，就读取这个指针指向的值。
/// 否则，如果 `mask` 中对应的值是 `0`，就改为返回
/// `val` 中对应的值。
///
/// # <a id="safety"></a>安全要求
/// `ptr` 中每个指针，只要它在 `mask` 里对应的值是 `!0`，就必须是可读的，就好像用
/// [`ptr::read`][crate::ptr::read] 读取一样（例如，指针要按元素类型对齐）。
///
/// `mask` 里只能包含 `0` 或 `!0` 这两种值。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_gather<T, U, V>(val: T, ptr: U, mask: V) -> T;

/// 对一个由指针组成的向量进行写入，也就是按其中的指针把值写到它们指向的位置。
///
/// `T` 必须是一个向量。
///
/// `U` 必须是一个由指针组成的向量，这些指针指向 `T` 的元素类型，并且向量长度和 `T` 相同。
///
/// `V` 必须是一个由整数组成的向量，长度和 `T` 相同（但每个元素的大小随意）。
///
/// 对 `ptr` 里的每个指针，如果 `mask` 中对应的值是 `!0`，就把
/// `val` 中对应的值写到这个指针指向的位置。
/// 否则，如果 `mask` 中对应的值是 `0`，就什么都不做。
///
/// 这些写入是按从左到右的顺序进行的。
/// （如果有两次写入的内存区域互相重叠，这个顺序就有影响了。）
///
/// # <a id="safety"></a>安全要求
/// `ptr` 中每个指针，只要它在 `mask` 里对应的值是 `!0`，就必须是可写的，就好像用
/// [`ptr::write`][crate::ptr::write] 写入一样（例如，指针要按元素类型对齐）。
///
/// `mask` 里只能包含 `0` 或 `!0` 这两种值。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_scatter<T, U, V>(val: T, ptr: U, mask: V);

/// 一种类型，用来给 SIMD 掩码读取/写入（masked load/store，按掩码决定哪些位置要读、哪些要写）intrinsic提供对齐选项。
#[derive(Debug, ConstParamTy, PartialEq, Eq)]
pub enum SimdAlign {
    // These values must match the compiler's `SimdAlign` defined in
    // `rustc_middle/src/ty/consts/int.rs`!
    /// 对指针没有对齐要求
    Unaligned = 0,
    /// 指针必须按 SIMD 向量的元素类型对齐（地址要满足该元素类型的对齐要求）
    Element = 1,
    /// 指针必须按 SIMD 向量类型对齐
    Vector = 2,
}

/// 读取一个由指针组成的向量，也就是按其中的指针读出它们指向的值。
///
/// `T` 必须是一个向量。
///
/// `U` 必须是一个指针，指向 `T` 的元素类型。
///
/// `V` 必须是一个由整数组成的向量，长度和 `T` 相同（但每个元素的大小随意）。
///
/// 对每个元素，如果 `mask` 中对应的值是 `!0`，就去读取对应的
/// 从 `ptr` 偏移得到的指针。
/// 第一个元素从 `ptr` 读取，第二个从 `ptr.wrapping_offset(1)` 读取，依此类推。
/// 否则，如果 `mask` 中对应的值是 `0`，就改为返回
/// `val` 中对应的值。
///
/// # <a id="safety"></a>安全要求
/// `ptr` 必须按照 `ALIGN` 参数的要求对齐，详情请看 [`SimdAlign`]。
///
/// 从 `ptr` 偏移得到的每个指针，只要它在 `mask` 里对应的值是 `!0`，就必须是可读的，就好像用
/// [`ptr::read`][crate::ptr::read] 读取一样。
///
/// `mask` 里只能包含 `0` 或 `!0` 这两种值。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_masked_load<V, U, T, const ALIGN: SimdAlign>(mask: V, ptr: U, val: T)
-> T;

/// 对一个由指针组成的向量进行写入，也就是按其中的指针把值写到它们指向的位置。
///
/// `T` 必须是一个向量。
///
/// `U` 必须是一个指针，指向 `T` 的元素类型。
///
/// `V` 必须是一个由整数组成的向量，长度和 `T` 相同（但每个元素的大小随意）。
///
/// 对每个元素，如果 `mask` 中对应的值是 `!0`，就把
/// `val` 中对应的值写到从 `ptr` 偏移得到的指针所指向的位置。
/// 第一个元素写到 `ptr`，第二个写到 `ptr.wrapping_offset(1)`，依此类推。
/// 否则，如果 `mask` 中对应的值是 `0`，就什么都不做。
///
/// # <a id="safety"></a>安全要求
/// `ptr` 必须按照 `ALIGN` 参数的要求对齐，详情请看 [`SimdAlign`]。
///
/// 从 `ptr` 偏移得到的每个指针，只要它在 `mask` 里对应的值是 `!0`，就必须是可写的，就好像用
/// [`ptr::write`][crate::ptr::write] 写入一样。
///
/// `mask` 里只能包含 `0` 或 `!0` 这两种值。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_masked_store<V, U, T, const ALIGN: SimdAlign>(mask: V, ptr: U, val: T);

/// 把两个 SIMD 向量逐元素相加，并采用饱和处理（saturating，超出范围就取能表示的最大值或最小值）。
///
/// `T` 必须是由整数原始类型（Rust 自带的基本整数类型）组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_saturating_add<T>(x: T, y: T) -> T;

/// 把两个 SIMD 向量（SIMD 指一条指令同时处理多个数据；向量就是排成一排的多个值）按对应位置逐个相减，并采用饱和运算（结果超出能表示的范围时，停在最大值或最小值，不会绕回去）。
///
/// `T` 必须是由整数基本类型组成的向量。
///
/// 从 `lhs` 中减去 `rhs`。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_saturating_sub<T>(lhs: T, rhs: T) -> T;

/// 从左到右依次把向量里的各个元素相加。
///
/// `T` 必须是由整数或浮点数组成的向量。
///
/// `U` 必须是 `T` 的元素类型。
///
/// 从值 `y` 开始，把 `x` 的各个元素依次加进去，累积出结果。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_reduce_add_ordered<T, U>(x: T, y: U) -> U;

/// 按任意顺序把向量里的各个元素相加。这些加法还可以和输入/输出上的
/// 无序加法（不要求按固定顺序计算的加法）重新结合，也就是改变它们组合的先后顺序。
///
/// `T` 必须是由整数或浮点数组成的向量。
///
/// `U` 必须是 `T` 的元素类型。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn simd_reduce_add_unordered<T, U>(x: T) -> U;

/// 从左到右依次把向量里的各个元素相乘。
///
/// `T` 必须是由整数或浮点数组成的向量。
///
/// `U` 必须是 `T` 的元素类型。
///
/// 从值 `y` 开始，把 `x` 的各个元素依次乘进去，累积出结果。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_reduce_mul_ordered<T, U>(x: T, y: U) -> U;

/// 按任意顺序把向量里的各个元素相乘。这些乘法还可以和输入/输出上的
/// 无序加法（不要求按固定顺序计算的加法）重新结合，也就是改变它们组合的先后顺序。
///
/// `T` 必须是由整数或浮点数组成的向量。
///
/// `U` 必须是 `T` 的元素类型。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn simd_reduce_mul_unordered<T, U>(x: T) -> U;

/// 检查掩码（mask，用每个位置上的值表示真或假的一组标记）里的值是否全部为真。
///
/// `T` 必须是由整数组成的向量。
///
/// # <a id="safety"></a>安全要求
/// `x` 必须只包含 `0` 或 `!0`（对 0 按位取反，也就是每一位都是 1 的值）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_reduce_all<T>(x: T) -> bool;

/// 检查掩码里是否有任何一个值为真。
///
/// `T` 必须是由整数组成的向量。
///
/// # <a id="safety"></a>安全要求
/// `x` 必须只包含 `0` 或 `!0`。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_reduce_any<T>(x: T) -> bool;

/// 返回向量中最大的元素。
///
/// `T` 必须是由整数组成的向量。
///
/// `U` 必须是 `T` 的元素类型。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_reduce_max<T, U>(x: T) -> U;

/// 返回向量中最小的元素。
///
/// `T` 必须是由整数组成的向量。
///
/// `U` 必须是 `T` 的元素类型。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_reduce_min<T, U>(x: T) -> U;

/// 对所有元素做逻辑“与”（and）运算。
///
/// `T` 必须是由整数组成的向量。
///
/// `U` 必须是 `T` 的元素类型。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_reduce_and<T, U>(x: T) -> U;

/// 对所有元素做逻辑“或”（or）运算。
///
/// `T` 必须是由整数组成的向量。
///
/// `U` 必须是 `T` 的元素类型。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_reduce_or<T, U>(x: T) -> U;

/// 对所有元素做逻辑“异或”（exclusive or）运算。
///
/// `T` 必须是由整数组成的向量。
///
/// `U` 必须是 `T` 的元素类型。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_reduce_xor<T, U>(x: T) -> U;

/// 把整数向量截断成位掩码（bitmask，用一个个二进制位记录真假的一种数据）。
///
/// `T` 必须是整数向量。
///
/// `U` 必须是下面两种之一：位数不小于该向量元素个数的最小无符号整数类型，
/// 或者位数总和不小于 `T` 元素个数的最短 `u8` 数组（两种情况下的元素个数，指的都是 `T` 的）。
///
/// 每个元素都被截断成单独一位，再打包进结果里。
///
/// 无论输出是数组还是无符号整数，都把它看作一串
/// 连续的二进制位。位掩码总是打包在输出的最低有效一端（数值最小的那一端），
/// 并在最高有效的几位（数值最大的那几位）里补 0。这些位的排列顺序取决于
/// 字节序（endianness，指多字节数据在内存里哪个字节排在前面）：
///
/// * 在小端序（little endian，低位部分排在前面）下，最低有效位对应向量的第一个元素。
/// * 在大端序（big endian，高位部分排在前面）下，最低有效位对应向量的最后一个元素。
///
/// 例如，`[!0, 0, !0, !0]` 会打包成
/// - 在小端序下是 `0b1101u8` 或 `[0b1101]`，
/// - 在大端序下是 `0b1011u8` 或 `[0b1011]`。
///
/// 再来看一个更大的例子，
/// `[!0, 0, 0, 0, 0, 0, 0, 0, !0, !0, 0, 0, 0, 0, !0, 0]` 会打包成
/// - 在小端序下是 `0b0100001100000001u16` 或 `[0b00000001, 0b01000011]`，
/// - 在大端序下是 `0b1000000011000010u16` 或 `[0b10000000, 0b11000010]`。
///
/// 最后是一个长度不是 2 的幂、并且占多个字节的例子：
/// `[!0, !0, 0, !0, 0, 0, !0, 0, !0, 0]` 会打包成
/// - 在小端序下是 `0b0101001011u16` 或 `[0b01001011, 0b01]`，
/// - 在大端序下是 `0b1101001010u16` 或 `[0b11, 0b01001010]`。
///
/// # <a id="safety"></a>安全要求
/// `x` 必须只包含 `0` 和 `!0`。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_bitmask<T, U>(x: T) -> U;

/// 按照掩码（mask，用来决定每个位置选哪一个的一组真假标记）选取元素。
///
/// `T` 必须是一个向量。
///
/// `M` 必须是和 `T` 长度相同的整数向量（但每个元素的大小可以任意）。
///
/// 对每个元素，如果 `mask` 里对应的值是 `!0`，选中的元素取自
/// `if_true`；如果 `mask` 里对应的值是 `0`，选中的元素取自
/// `if_false`。
///
/// # <a id="safety"></a>安全要求
/// `mask` 必须只包含 `0` 和 `!0`。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_select<M, T>(mask: M, if_true: T, if_false: T) -> T;

/// 按照位掩码（bitmask，用一个个二进制位记录真假的一种数据）选取元素。
///
/// `M` 必须是无符号整数或由 `u8` 组成的数组，并且要和 `simd_bitmask` 所要求的类型一致。
///
/// `T` 必须是一个向量。
///
/// 对每个元素，如果 `mask` 里对应的位是 `1`，选中的元素取自
/// `if_true`；如果 `mask` 里对应的位是 `0`，选中的元素取自
/// `if_false`。
/// 掩码里其余的位会被忽略。
///
/// 位掩码里位的排列顺序和 `simd_bitmask` 一致。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_select_bitmask<M, T>(m: M, yes: T, no: T) -> T;

/// 按对应位置逐个计算指针向量偏移后得到的指针，计算过程中可能发生
/// 回绕（wrapping，数值超出能表示的范围时从另一头绕回来）。
///
/// `T` 必须是由指针组成的向量。
///
/// `U` 必须是由 `isize` 或 `usize` 组成的向量，并且元素个数和 `T` 相同。
///
/// 它的执行效果就如同调用 `<ptr>::wrapping_offset`。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_arith_offset<T, U>(ptr: T, offset: U) -> T;

/// 对由指针组成的向量做类型转换。
///
/// `T` 和 `U` 必须都是由指针组成、并且元素个数相同的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_cast_ptr<T, U>(ptr: T) -> U;

/// 把由指针组成的向量，以由地址组成的向量这种形式暴露出来。
///
/// `T` 必须是由指针组成的向量。
///
/// `U` 必须是由 `usize` 组成的向量，并且长度和 `T` 相同。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn simd_expose_provenance<T, U>(ptr: T) -> U;

/// 用由地址组成的向量创建由指针组成的向量。
///
/// `T` 必须是由 `usize` 组成的向量。
///
/// `U` 必须是由指针组成的向量，并且长度和 `T` 相同。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_with_exposed_provenance<T, U>(addr: T) -> U;

/// 对每个元素做字节交换（byte swap，把它内部字节的排列顺序颠倒过来）。
///
/// `T` 必须是由整数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_bswap<T>(x: T) -> T;

/// 把每个元素内部的二进制位顺序颠倒过来。
///
/// `T` 必须是由整数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_bitreverse<T>(x: T) -> T;

/// 统计每个元素的前导零（leading zeros，从最高位开始连续出现的 0）的个数。
///
/// `T` 必须是由整数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_ctlz<T>(x: T) -> T;

/// 统计每个元素里值为 1 的位的个数。
///
/// `T` 必须是由整数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_ctpop<T>(x: T) -> T;

/// 统计每个元素的末尾零（trailing zeros，从最低位开始连续出现的 0）的个数。
///
/// `T` 必须是由整数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_cttz<T>(x: T) -> T;

/// 把每个元素向上取整，得到不小于它的最小整数值（结果仍然是浮点数）。
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_ceil<T>(x: T) -> T;

/// 把每个元素向下取整，得到不大于它的最大整数值（结果仍然是浮点数）。
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_floor<T>(x: T) -> T;

/// 把每个元素舍入到最接近的整数值（结果仍然是浮点数）。
/// 正好位于两个整数正中间时，向远离 0 的方向舍入。
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_round<T>(x: T) -> T;

/// 把每个元素舍入到最接近的整数值（结果仍然是浮点数）。
/// 正好位于两个整数正中间时，舍入到末位数字为偶数的那个数
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_round_ties_even<T>(x: T) -> T;

/// 返回每个元素的整数部分，结果是一个取值为整数的浮点数。
/// 换句话说，不是整数的值会向 0 的方向截断（直接去掉小数部分）。
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_trunc<T>(x: T) -> T;

/// 求每个元素的平方根。
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn simd_fsqrt<T>(x: T) -> T;

/// 对每个元素计算 `(x*y) + z`，但中间不做任何舍入。
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_fma<T>(x: T, y: T, z: T) -> T;

/// 对每个元素计算 `(x*y) + z`，但具体执行哪种方式并不固定：要么执行
/// 一次融合乘加（fused multiply-add，把乘法和加法合成一步完成），要么执行两次运算，并且会对中间结果进行舍入。
///
/// 如果代码生成器（编译器里负责生成机器码的部分）判断，目标指令集
/// 支持融合运算，并且融合运算比等价的一对分开的乘法和加法指令
/// 更高效，那么这个运算就会采用融合方式。规范并没有规定
/// 是否一定选用融合运算，比如这可能取决于优化级别和上下文。
/// 甚至可能出现这样的情况：SIMD 的某些通道（lane，向量里可以独立运算的一个位置）采用融合运算，
/// 而另一些通道则不采用。
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub const unsafe fn simd_relaxed_fma<T>(x: T, y: T, z: T) -> T;

// Computes the sine of each element.
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn simd_fsin<T>(a: T) -> T;

// Computes the cosine of each element.
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn simd_fcos<T>(a: T) -> T;

// Computes the exponential function of each element.
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn simd_fexp<T>(a: T) -> T;

// Computes 2 raised to the power of each element.
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn simd_fexp2<T>(a: T) -> T;

// Computes the base 10 logarithm of each element.
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn simd_flog10<T>(a: T) -> T;

// Computes the base 2 logarithm of each element.
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn simd_flog2<T>(a: T) -> T;

// Computes the natural logarithm of each element.
///
/// `T` 必须是由浮点数组成的向量。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn simd_flog<T>(a: T) -> T;
