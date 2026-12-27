// offload module
use core::ptr::NonNull;

#[unstable(feature = "gpu_offload", issue = "131513")]
pub use crate::macros::builtin::offload_kernel;
#[unstable(feature = "gpu_offload", issue = "131513")]
pub use crate::offload;

/// 在一个 offload 设备（例如 GPU）上启动一个内核。
///
/// 这个宏是 `offload` 内建函数之上的一个接口。内核本身必须
/// 用 [`offload_kernel`] 宏定义。
///
/// 接受下列命名参数：
///
/// - `kernel`：要 offload 的内核函数。必须是一个函数项。（必需）
/// - `args`：一个由转发给 `kernel` 的参数组成的元组。（必需）
/// - `workgroup_dim`：一个 3D 大小，指定要启动的工作组数量。
///   默认为 `[1, 1, 1]`。
/// - `thread_dim`：一个 3D 大小，指定每个工作组的线程数量。
///   默认为 `[1, 1, 1]`。
/// - `dyn_cache`：要为内核分配的动态共享内存量，以字节为单位。
///   默认为 `0`。
/// - `device`：要 offload 到的设备的下标。必须 `>= 0`。如果省略，
///   就使用默认设备。用 [`crate::intrinsics::offload_get_num_devices`] 来发现
///   哪些设备 id 是有效的。
///
/// 每个参数只能指定一次。
///
/// # <a id="examples"></a>示例
///
/// ```rust,ignore (offload requires a -Z flag)
/// let mut x = [0.0f64; 256];
/// core::offload::offload! {
///     kernel = kernel,
///     workgroup_dim = [256, 1, 1],
///     args = (&mut x as *mut [f64; 256],),
/// }
/// ```
#[macro_export]
#[unstable(feature = "gpu_offload", issue = "131513")]
#[allow_internal_unstable(core_intrinsics, gpu_offload)]
macro_rules! offload {
    (@munch [kernel = $val:expr $(, $($rest:tt)*)?]; kernel = NONE; workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = $d:tt; device = $device:tt; args = $a:tt) => {
        $crate::offload!(@munch [ $($($rest)*)? ]; kernel = (SOME $val); workgroup_dim = $w; thread_dim = $t; dyn_cache = $d; device = $device; args = $a)
    };
    (@munch [kernel = $val:expr $(, $($rest:tt)*)?]; kernel = (SOME $old:expr); workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = $d:tt; device = $device:tt; args = $a:tt) => {
        compile_error!("duplicate field `kernel`")
    };
    (@munch [workgroup_dim = $val:expr $(, $($rest:tt)*)?]; kernel = $k:tt; workgroup_dim = ([1, 1, 1]); thread_dim = $t:tt; dyn_cache = $d:tt; device = $device:tt; args = $a:tt) => {
        $crate::offload!(@munch [ $($($rest)*)? ]; kernel = $k; workgroup_dim = (SOME $val); thread_dim = $t; dyn_cache = $d; device = $device; args = $a)
    };
    (@munch [workgroup_dim = $val:expr $(, $($rest:tt)*)?]; kernel = $k:tt; workgroup_dim = (SOME $old:expr); thread_dim = $t:tt; dyn_cache = $d:tt; device = $device:tt; args = $a:tt) => {
        compile_error!("duplicate field `workgroup_dim`")
    };
    (@munch [thread_dim = $val:expr $(, $($rest:tt)*)?]; kernel = $k:tt; workgroup_dim = $w:tt; thread_dim = ([1, 1, 1]); dyn_cache = $d:tt; device = $device:tt; args = $a:tt) => {
        $crate::offload!(@munch [ $($($rest)*)? ]; kernel = $k; workgroup_dim = $w; thread_dim = (SOME $val); dyn_cache = $d; device = $device; args = $a)
    };
    (@munch [thread_dim = $val:expr $(, $($rest:tt)*)?]; kernel = $k:tt; workgroup_dim = $w:tt; thread_dim = (SOME $old:expr); dyn_cache = $d:tt; device = $device:tt; args = $a:tt) => {
        compile_error!("duplicate field `thread_dim`")
    };
    (@munch [dyn_cache = $val:expr $(, $($rest:tt)*)?]; kernel = $k:tt; workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = (0); device = $device:tt; args = $a:tt) => {
        $crate::offload!(@munch [ $($($rest)*)? ]; kernel = $k; workgroup_dim = $w; thread_dim = $t; dyn_cache = (SOME $val); device = $device; args = $a)
    };
    (@munch [dyn_cache = $val:expr $(, $($rest:tt)*)?]; kernel = $k:tt; workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = (SOME $old:expr); device = $device:tt; args = $a:tt) => {
        compile_error!("duplicate field `dyn_cache`")
    };
    (@munch [device = $val:expr $(, $($rest:tt)*)?]; kernel = $k:tt; workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = $d:tt; device = NONE; args = $a:tt) => {
        $crate::offload!(@munch [ $($($rest)*)? ]; kernel = $k; workgroup_dim = $w; thread_dim = $t; dyn_cache = $d; device = (SOME $val); args = $a)
    };
    (@munch [device = $val:expr $(, $($rest:tt)*)?]; kernel = $k:tt; workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = $d:tt; device = (SOME $old:expr); args = $a:tt) => {
        compile_error!("duplicate field `device`")
    };
    (@munch [args = ($($arg:expr),* $(,)?) $(, $($rest:tt)*)?]; kernel = $k:tt; workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = $d:tt; device = $device:tt; args = NONE) => {
        $crate::offload!(@munch [ $($($rest)*)? ]; kernel = $k; workgroup_dim = $w; thread_dim = $t; dyn_cache = $d; device = $device; args = (SOME_TUPLE ($($arg),*)))
    };
    (@munch [args = $val:expr $(, $($rest:tt)*)?]; kernel = $k:tt; workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = $d:tt; device = $device:tt; args = NONE) => {
        $crate::offload!(@munch [ $($($rest)*)? ]; kernel = $k; workgroup_dim = $w; thread_dim = $t; dyn_cache = $d; device = $device; args = (SOME $val))
    };
    (@munch [args = $val:expr $(, $($rest:tt)*)?]; kernel = $k:tt; workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = $d:tt; device = $device:tt; args = (SOME $old:expr)) => {
        compile_error!("duplicate field `args`")
    };
    (@munch [args = $val:expr $(, $($rest:tt)*)?]; kernel = $k:tt; workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = $d:tt; device = $device:tt; args = (SOME_TUPLE $old:tt)) => {
        compile_error!("duplicate field `args`")
    };

    (@munch [$invalid:ident = $val:expr $(, $($rest:tt)*)?]; kernel = $k:tt; workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = $d:tt; device = $device:tt; args = $a:tt) => {
        compile_error!(concat!("unknown field `", stringify!($invalid), "`"))
    };

    (@munch []; kernel = NONE; workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = $d:tt; device = $device:tt; args = $a:tt) => {
        compile_error!("missing `kernel`")
    };
    (@munch []; kernel = $k:tt; workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = $d:tt; device = $device:tt; args = NONE) => {
        compile_error!("missing `args`")
    };
    (@munch []; kernel = (SOME $kernel:expr); workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = $d:tt; device = $device:tt; args = (SOME_TUPLE ($($arg:expr),* $(,)?))) => {{
        #[allow(unused_imports)]
        use $crate::offload::{DefaultLaunchCheck as _, RegionLaunchCheck as _};

        let __offload_grid = $crate::offload!(@value $w);
        let __offload_block = $crate::offload!(@value $t);

        $crate::intrinsics::offload::<_, _, ()>(
            $kernel,
            __offload_grid,
            __offload_block,
            $crate::offload!(@value $d),
            $crate::offload!(@device $device),
            ($({
                let __offload_arg = $arg;
                (&__offload_arg).__offload_check_launch(__offload_grid, __offload_block);
                __offload_arg
            },)*),
        )
    }};
    // Accepting an arbitrary expression here would let callers bypass the per-argument launch
    // performed for `args = (..)` by binding the tuple to avariable first.
    // FIXME(offload): run those checks on arbitrary expressions
    (@munch []; kernel = (SOME $kernel:expr); workgroup_dim = $w:tt; thread_dim = $t:tt; dyn_cache = $d:tt; device = $device:tt; args = (SOME $args:expr)) => {
        compile_error!(
            "`args` must be a tuple literal"
        )
    };

    (@value (SOME $val:expr)) => { $val };
    (@value ($val:expr)) => { $val };

    // if `device` is omitted (`NONE), we use the OpenMP default device (`-1`)
    (@device NONE) => { -1 };
    (@device (SOME $val:expr)) => { {
        const { $crate::assert!($val >= 0, "offload device must be non-negative; omit `device` to use the default device") };
        let device: i32 = $val;
        $crate::assert!(
            device < $crate::intrinsics::offload_get_num_devices(),
            "offload device {} is not available",
            device,
        );
        device
    } };

    ( $($tt:tt)* ) => {
        $crate::offload!(@munch
            [ $($tt)* ];
            kernel = NONE;
            workgroup_dim = ([1, 1, 1]);
            thread_dim = ([1, 1, 1]);
            dyn_cache = (0);
            device = NONE;
            args = NONE
        )
    };
}

// Region & Partitioning Strategy

/// 由 [`PartitioningStrategy::check_launch`] 返回的错误，当一次启动
/// 配置和一个分区策略不兼容时。
#[derive(Debug)]
#[unstable(feature = "gpu_offload", issue = "131513")]
pub struct LaunchError {
    message: &'static str,
}

impl LaunchError {
    /// 用给定的消息创建一个新的 [`LaunchError`]。
    #[unstable(feature = "gpu_offload", issue = "131513")]
    pub const fn new(message: &'static str) -> Self {
        Self { message }
    }
}

#[unstable(feature = "gpu_offload", issue = "131513")]
impl core::fmt::Display for LaunchError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message)
    }
}

/// 定义执行单元如何访问内存区域。
///
/// # <a id="safety"></a>安全要求
///
/// 实现必须保证生成的视图互不相交。
///
/// 实现还必须正确地实现 [`check_launch`]，因为它对健全性至关重要。
///
/// [`check_launch`]: PartitioningStrategy::check_launch
#[unstable(feature = "gpu_offload", issue = "131513")]
pub unsafe trait PartitioningStrategy {
    /// 用于分区内存区域的只读视图类型。
    type View<'a, T: 'a>;

    /// 用于分区内存区域的可变视图类型。
    type ViewMut<'a, T: 'a>;

    /// 返回当前单元的执行下标。
    fn index() -> usize;

    /// 为当前执行上下文返回这个区域的一个只读视图。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `ptr` 必须指向 `len` 个类型为 `T` 的有效、已初始化的元素。
    /// 这块内存必须在生命周期 `'a` 内保持有效。
    unsafe fn get<'a, T>(ptr: NonNull<T>, len: usize) -> Option<Self::View<'a, T>>;

    /// 为当前执行上下文返回这个区域的一个可变视图。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `ptr` 必须指向 `len` 个类型为 `T` 的有效、已初始化的元素。
    /// 这块内存必须在生命周期 `'a` 内保持有效。
    /// 返回的视图必须和所有其他活动视图互不相交。
    unsafe fn get_mut<'a, T>(ptr: NonNull<T>, len: usize) -> Option<Self::ViewMut<'a, T>>;

    /// 检查使用这个策略的内核能否用 `len` 个
    /// 元素在 `grid` 乘 `block` 的启动配置下启动。
    ///
    /// 这会在内核启动之前被自动调用。
    ///
    /// # <a id="soundness"></a>健全性
    ///
    /// 这个检查对健全性至关重要。它只能无条件地返回 `Ok`，
    /// 当且仅当启动对于任意的 `len`、`grid` 和 `block` 值都是有效的。
    /// 如果存在任何配置，这个策略会为它产生不正确的
    /// 结果或导致未定义行为，它就必须改为返回一个 [`LaunchError`]。
    fn check_launch(len: usize, grid: [u32; 3], block: [u32; 3]) -> Result<(), LaunchError>;
}

/// 绑定到一个分区策略的内存区域。
#[derive(Debug)]
#[unstable(feature = "gpu_offload", issue = "131513")]
#[rustc_diagnostic_item = "offload_region"]
pub struct Region<'a, T, S: PartitioningStrategy> {
    ptr: NonNull<T>,
    len: usize,
    _marker: core::marker::PhantomData<(&'a mut [T], S)>,
}

/// 用来从常见的聚合类型构建一个 [`Region`] 的原始表示。
#[derive(Debug)]
#[unstable(feature = "gpu_offload", issue = "131513")]
pub struct RawRegion<'a, T> {
    ptr: NonNull<T>,
    len: usize,
    _marker: core::marker::PhantomData<&'a mut [T]>,
}

impl<'a, T> From<&'a mut [T]> for RawRegion<'a, T> {
    fn from(data: &'a mut [T]) -> Self {
        // SAFETY: `data.as_mut_ptr()` is non-null, because it is derived from a reference.
        let ptr = unsafe { NonNull::new_unchecked(data.as_mut_ptr()) };
        Self { ptr, len: data.len(), _marker: core::marker::PhantomData }
    }
}

impl<'a, T, const N: usize> From<&'a mut [T; N]> for RawRegion<'a, T> {
    fn from(data: &'a mut [T; N]) -> Self {
        // SAFETY: `data.as_mut_ptr()` is non-null, because it is derived from a reference.
        let ptr = unsafe { NonNull::new_unchecked(data.as_mut_ptr()) };
        Self { ptr, len: N, _marker: core::marker::PhantomData }
    }
}

#[unstable(feature = "gpu_offload", issue = "131513")]
impl<'a, T, S: PartitioningStrategy> Region<'a, T, S> {
    /// 从可以转换为 [`RawRegion`] 的数据创建一个新的分区区域。
    pub fn new<D>(data: D) -> Self
    where
        D: Into<RawRegion<'a, T>>,
    {
        let raw = data.into();
        Self { ptr: raw.ptr, len: raw.len, _marker: core::marker::PhantomData }
    }

    /// 为当前执行上下文返回一个只读视图。
    pub fn get(&self) -> Option<S::View<'_, T>> {
        // SAFETY: `self.ptr` points to `self.len` valid elements for lifetime `'a`.
        unsafe { S::get(self.ptr, self.len) }
    }

    /// 为当前执行上下文返回一个可变视图。
    pub fn get_mut(&mut self) -> Option<S::ViewMut<'_, T>> {
        // SAFETY: `self.ptr` points to `self.len` valid elements for lifetime `'a`.
        // The strategy guarantees that the returned view is disjoint.
        unsafe { S::get_mut(self.ptr, self.len) }
    }

    /// 检查这个区域能否用给定的配置启动。
    ///
    /// 在启动内核之前由 [`offload!`] 宏自动调用。
    pub fn check_launch(&self, grid: [u32; 3], block: [u32; 3]) -> Result<(), LaunchError> {
        S::check_launch(self.len, grid, block)
    }

    /// 重新借用这个区域，产生一个新的区域，它别名同一块内存，
    /// 生命周期是这次借用的生命周期。
    pub fn reborrow(&mut self) -> Region<'_, T, S> {
        Region { ptr: self.ptr, len: self.len, _marker: core::marker::PhantomData }
    }
}

// Launch validation helpers.

/// [`offload!`] 的实现细节：校验一个 [`Region`] 参数，
/// 对照的是一次 offload 调用的启动配置。
#[doc(hidden)]
#[unstable(feature = "gpu_offload", issue = "131513")]
pub trait RegionLaunchCheck {
    /// 如果这个区域的分区策略拒绝启动，就会 panic。
    fn __offload_check_launch(&self, grid: [u32; 3], block: [u32; 3]);
}

#[unstable(feature = "gpu_offload", issue = "131513")]
impl<'a, T, S: PartitioningStrategy> RegionLaunchCheck for Region<'a, T, S> {
    fn __offload_check_launch(&self, grid: [u32; 3], block: [u32; 3]) {
        if let Err(err) = self.check_launch(grid, block) {
            panic!(
                "offload launch is not supported by the region's partitioning strategy: {}",
                err,
            );
        }
    }
}

/// 对不是 [`Region`] 的内核参数进行的空操作启动检查。
#[doc(hidden)]
#[unstable(feature = "gpu_offload", issue = "131513")]
pub trait DefaultLaunchCheck {
    /// 什么也不做。
    fn __offload_check_launch(&self, grid: [u32; 3], block: [u32; 3]);
}

#[unstable(feature = "gpu_offload", issue = "131513")]
impl<T: ?Sized> DefaultLaunchCheck for &T {
    fn __offload_check_launch(&self, _grid: [u32; 3], _block: [u32; 3]) {}
}
