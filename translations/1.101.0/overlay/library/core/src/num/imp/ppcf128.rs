/// IBM 扩展精度（double-double，用两个双精度数拼成）浮点数的语言项（lang item，编译器内部认识的特殊项）。
///
/// 这里只定义语言项本身，面向公众的类型则定义在
/// core_arch 中。它只是把这里的定义透明地包了一层。
///
/// ppcf128 类型只应在 PowerPC 目标平台上使用，不过它总是会被定义出来，
/// 为的是构建文档，具体来说是 stdarch 仓库里的文档构建。
#[doc(hidden)]
#[cfg_attr(any(target_arch = "powerpc", target_arch = "powerpc64"), lang = "ppcf128")]
#[unstable(feature = "num_internals", issue = "none")]
#[allow(non_camel_case_types, dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct ppcf128(u128);
