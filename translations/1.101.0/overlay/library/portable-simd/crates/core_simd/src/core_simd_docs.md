可移植的 SIMD（单指令多数据，即一条指令同时处理多个值）模块。

这个模块为 SIMD 操作提供了一种可移植的抽象，
它不绑定于任何特定的硬件架构。

# <a id="what-is-portable"></a>什么叫“可移植”？

这个模块提供的 SIMD 实现在任何目标平台上都又快又可预测。

### <a id="portable-simd-works-on-every-target"></a>可移植的 SIMD 在每个目标平台上都能用

和 `std::arch` 里针对特定平台的 SIMD 不同，可移植的 SIMD 在每个目标平台上都能编译。
在这一点上，它就和“普通”的 Rust 一样。

### <a id="portable-simd-is-consistent-between-targets"></a>可移植的 SIMD 在不同目标平台之间是一致的

使用可移植 SIMD 的程序可以预期在任何目标平台上都有相同的行为。
在大多数方面，[`Simd<T, N>`] 可以看作并行化的 `[T; N]`，它的行为就像一串 `T`。

有一个值得注意的例外：少数较老的架构（例如 `armv7` 和 `powerpc`）会把[次正规数（subnormal，绝对值特别小、精度会降低的数）](`f32::is_subnormal`)的 `f32` 值刷成零。
在这些架构上，次正规数的 `f32` 输入值会被替换成零，任何本应产生次正规数 `f32` 值的操作产生的都是零。
这不影响大多数架构或程序。

### <a id="operations-use-the-best-instructions-available"></a>操作会使用可用的最好指令

这个模块提供的操作会编译成当前可用的最好的 SIMD 指令。

可移植的 SIMD 不是厂商提供的底层库，可移植 SIMD 里的操作_并不_一定对应一条指令。
相反，它们对应的是针对当前目标平台的一个合理的实现。

不会为了使用更快或更少的指令，而牺牲不同目标平台之间的一致性。
在某些情况下，`std::arch` 会提供一个更快的函数，但它的行为和 `std::simd` 里的对应功能稍有不同。
例如，`_mm_min_ps`[^1] 可能比 [`SimdFloat::simd_min`](`num::SimdFloat::simd_min`) 稍快一些，但它并不遵循 [`f32::min`] 也采用的 IEEE 标准。
必要时，可以把 [`Simd<T, N>`] 转换成 `std::arch` 提供的类型，以便使用针对特定平台的函数。

很多目标平台根本没有 SIMD，或者不支持对某种特定的元素类型使用 SIMD。
在这些情况下，会改为生成普通的标量（scalar，一次只处理一个值）操作。

[^1]: `_mm_min_ps(x, y)` 等价于 `x.simd_lt(y).select(x, y)`
