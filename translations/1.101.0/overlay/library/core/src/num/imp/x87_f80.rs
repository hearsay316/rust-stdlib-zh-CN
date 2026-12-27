/// 原始的（raw）x87 80 位扩展精度浮点类型。
///
/// 这个类型的大小是 80 位，对应的是存储大小（store size，即一次读取或写入内存的操作实际碰到的字节数）
/// 在 x87_f80 上的取值。它不同于 LLVM 所说的分配大小（alloc size）。分配大小是指用来
/// 计算字段偏移量、或者一次 alloca（在栈上分配内存的操作）所占大小的字节数。
///
/// 下面这个 `x87_f80` 包装类型对应的是分配大小：它按目标平台各自的对齐要求（alignment）来对齐，
/// 于是总大小增大到 12 或 16。
///
/// 注意：除了下面的 x87_f80 包装类型，这个类型不应当在任何地方使用。编译器后端（backend）
/// 处理它没有问题，但在计算调用约定（callconv）时很可能会 panic（程序报错并中止）。
#[cfg_attr(any(target_arch = "x86", target_arch = "x86_64"), lang = "x87_f80_raw")]
#[allow(non_camel_case_types)]
#[derive(Clone, Copy)]
struct x87_f80_raw {}

/// x87 80 位扩展精度浮点数的语言项（lang item，编译器内部认识的特殊项）。
///
/// 这里只定义语言项本身，面向公众的类型则定义在
/// core_arch 中。它只是把这里的定义透明地包了一层。
///
/// x87_f80 类型只应在 x86 和 x86_64 目标平台上使用，不过它总是会被定义出来，
/// 为的是构建文档，具体来说是 stdarch 仓库里的文档构建。
#[doc(hidden)]
#[cfg_attr(any(target_arch = "x86", target_arch = "x86_64"), lang = "x87_f80")]
#[unstable(feature = "num_internals", issue = "none")]
#[allow(non_camel_case_types, dead_code)]
#[derive(Clone, Copy)]
pub struct x87_f80(x87_f80_raw);

#[unstable(feature = "num_internals", issue = "none")]
impl crate::fmt::Debug for x87_f80 {
    fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
        f.debug_tuple("x87_f80").finish()
    }
}
