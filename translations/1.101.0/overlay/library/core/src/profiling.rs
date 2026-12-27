//! 用于编译器插桩的性能分析标记。

/// 移动操作的性能分析标记。
///
/// 这个函数在运行时永远不会被调用。当启用 `-Z annotate-moves` 时，
/// 编译器会创建合成的调试信息，让移动操作在性能分析器中
/// 显示为对这个函数的调用。
///
/// `SIZE` 参数编码了被复制的类型的大小。它和
/// `size_of::<T>()` 相同，只是为了方便才提供的。
#[unstable(feature = "profiling_marker_api", issue = "148197")]
#[lang = "compiler_move"]
pub fn compiler_move<T, const SIZE: usize>(_src: *const T, _dst: *mut T) {
    unreachable!(
        "compiler_move marks where the compiler-generated a memcpy for moves. It is never actually called."
    )
}

/// 复制操作的性能分析标记。
///
/// 这个函数在运行时永远不会被调用。当启用 `-Z annotate-moves` 时，
/// 编译器会创建合成的调试信息，让复制操作在性能分析器中
/// 显示为对这个函数的调用。
///
/// `SIZE` 参数编码了被复制的类型的大小。它和
/// `size_of::<T>()` 相同，只是为了方便才提供的。
#[unstable(feature = "profiling_marker_api", issue = "148197")]
#[lang = "compiler_copy"]
pub fn compiler_copy<T, const SIZE: usize>(_src: *const T, _dst: *mut T) {
    unreachable!(
        "compiler_copy marks where the compiler-generated a memcpy for Copies. It is never actually called."
    )
}
