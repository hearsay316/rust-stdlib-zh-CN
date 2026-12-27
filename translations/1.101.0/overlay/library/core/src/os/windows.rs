//! `core` 针对 Windows 平台的特有扩展。

#![unstable(feature = "codeview_annotation", issue = "163964")]
#![doc(cfg(windows))]

#[doc(inline)]
pub use crate::intrinsics::CodeViewAnnotationArgs;

/// 把 [`T::ARGS`](CodeViewAnnotationArgs::ARGS) 作为一个 `S_ANNOTATION` 记录写入 PDB，使用的是
/// [`llvm.codeview.annotation`](https://llvm.org/docs/LangRef.html#llvm-codeview-annotation-intrinsic)。
///
/// 这个函数只在 `msvc` 环境和 LLVM 后端上有效。在其他
/// 环境和后端上它是空操作。
///
/// # <a id="examples"></a>示例
///
/// 要调用 `codeview_annotation`，调用者必须声明一个
/// 实现 [`CodeViewAnnotationArgs`] 的类型，并把它作为类型
/// 参数传给 `codeview_annotation`。字符串参数必须在
/// `CodeViewAnnotationArgs::ARGS` 中指定。
///
#[cfg_attr(windows, doc = "```")]
#[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
/// #![feature(codeview_annotation, core_os)]
/// use core::os::windows::{codeview_annotation, CodeViewAnnotationArgs};
///
/// struct Args;
///
/// impl CodeViewAnnotationArgs for Args {
///     const ARGS: &[&str] = &["Hello", "World"];
/// }
///
/// codeview_annotation::<Args>();
/// ```
#[inline(always)]
#[unstable(feature = "codeview_annotation", issue = "163964")]
pub fn codeview_annotation<T: CodeViewAnnotationArgs>() {
    crate::intrinsics::codeview_annotation::<T>();
}
