//! 用于 GPU（显卡上的处理器）目标平台（程序要运行的那类机器）的内在函数（intrinsic，由编译器直接实现的函数）。
//!
//! 这个模块里的intrinsic是打算在 GPU 目标平台上使用的。
//! 它们可能只适用于特定的平台，不过总的来说，各个 GPU 目标平台都很相似。

#![unstable(feature = "gpu_intrinsics", issue = "none")]

/// 返回指向工作组内存的指针，这块内存在 GPU 上启动（launch）时分配。
///
/// 工作组内存（workgroup memory）是一块内存区域，由同一个工作组（workgroup，也就是一起执行的一组线程）里的
/// 所有线程（程序里独立运行的一条执行流程）共享。访问它比访问其他内存更快，但这些指针在
/// 获取它的那个工作组之外就不管用了。
/// 工作组内存可以静态分配（在编译时就定好），也可以在编译之后分配，也就是在
/// 启动 GPU 核函数（gpu-kernel，在 GPU 上运行的函数）的时候。`gpu_launch_sized_workgroup_mem` 返回的指针指向
/// 启动时分配的那块内存。
/// 这块内存的大小在每次启动 GPU 核函数时都可以不同，取决于
/// 启动时指定了什么。
/// 不过，对齐要求（地址必须是某个数的倍数）是由核函数本身在编译时固定下来的。
///
/// 返回的指针是工作组内存区域的起点，这块区域是
/// 在启动时分配的。
/// 在同一个工作组里，对 `gpu_launch_sized_workgroup_mem` 的所有调用，不管
/// 使用的泛型类型是什么，返回的都是同一个地址，因此它们互为别名，指向的是同一块内存。
/// 返回的指针至少按照 `T` 的对齐要求来对齐。
///
/// 如果用多个不同的类型多次调用 `gpu_launch_sized_workgroup_mem`，而这些类型的
/// 对齐要求又各不相同，那么对于得到的指针，
/// 你只能在调用过 `gpu_launch_sized_workgroup_mem::<T>` 之后，才依赖它具有 `T` 的对齐，
/// 而且这次调用必须发生在当前这次程序运行当中。
///
/// # <a id="safety"></a>安全要求
///
/// 从起点（也就是返回的那个指针）开始，一直到
/// 启动当前 GPU 核函数时指定的工作组内存大小为止，这段范围内的指针都可以安全地解引用（顺着指针去访问数据）。
/// 这个分配出来的大小和 `T` 没有任何关系。
///
/// 用户必须负责同步（协调好各个线程的访问顺序）同一工作组内
/// 各线程对工作组内存的访问。通常的数据竞争（同时访问同一内存，至少一方在写且没有同步）规则在这里同样适用。
///
/// # <a id="other-apis"></a>其他 API
///
/// CUDA 和 HIP 把它叫做动态共享内存（dynamic shared memory），由一个块（block）内的线程共享。
/// OpenCL 和 SYCL 把它叫做局部内存（local memory），由一个工作组（work-group）内的线程共享。
/// GLSL 把它叫做共享内存（shared memory），由一个工作组（work group）内的各个调用（invocation，类似线程的一次执行）共享。
/// DirectX 把它叫做组共享内存（groupshared memory），由一个线程组（thread-group）内的线程共享。
#[must_use = "returns a pointer that does nothing unless used"]
#[rustc_intrinsic]
#[rustc_nounwind]
#[cfg(any(doc, target_arch = "amdgpu", target_arch = "nvptx64"))]
pub fn gpu_launch_sized_workgroup_mem<T>() -> *mut T;

/// 返回一个指向 HSA 核函数分发包（kernel dispatch packet）的指针。
///
/// 在 amdgpu 上，`gpu-kernel` 总是通过一个核函数分发包（kernel dispatch packet）来启动的。
/// 分发包里包含工作组的大小、启动大小和其他数据。
/// 它的内容由 [HSA 平台系统架构规范][HSA Platform System Architecture Specification] 定义，
/// 例如 AMD 的 [hsa.h] 就实现了这份规范。
/// 这个intrinsic返回一个指向单元类型（不携带任何数据的类型）的指针，这样 rustc（Rust 编译器）就不需要知道这个数据包的结构体是什么样的。
/// 这个指针在整个程序运行期间都有效。
///
/// [HSA Platform System Architecture Specification]: https://hsafoundation.com/wp-content/uploads/2021/02/HSA-SysArch-1.2.pdf
/// [hsa.h]: https://github.com/ROCm/rocm-systems/blob/rocm-7.1.0/projects/rocr-runtime/runtime/hsa-runtime/inc/hsa.h#L2959
#[rustc_nounwind]
#[rustc_intrinsic]
#[cfg(any(doc, target_arch = "amdgpu"))]
#[must_use = "returns a pointer that does nothing unless used"]
pub fn amdgpu_dispatch_ptr() -> *const ();
