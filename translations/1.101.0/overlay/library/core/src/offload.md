这个模块提供对 GPU 卸载（offloading，把计算交给 GPU 等别的设备去做）的支持。关于 `offload_kernel`
和 `offload!` 宏的技术细节，请看它们各自的文档。

## <a id="general-usage"></a>一般用法
可以把 `offload_kernel` 宏应用到一个函数上，让它生成在目标设备上启动
内核（kernel，在设备上运行的那段计算）所需的代码。

```rust,ignore (optional component)
#[offload_kernel]
fn kernel(x: *mut [f64; 256]) {
    // SAFETY:
    // calling our `arch` functions and dereferencing a raw pointer is unsafe
    unsafe {
        let n = (*x).len();
        let i = (thread_idx_x() + block_idx_x() * block_dim_x()) as usize;
        if i < n {
            (*x)[i] = i as f64;
        }
    }
}
```

要启动一个已卸载的内核，请用 `offload!` 宏。它可以让你指定内核、
工作组（workgroup）和线程的维度、要卸载到哪个设备，以及要转发给
设备的参数。

```rust,ignore (optional component)
let mut x = [0.0f64; 256];
core::offload::offload! {
    kernel = kernel,
    workgroup_dim = [256, 1, 1],
    args = (&mut x as *mut [f64; 256],),
}
```

关于底层 `offload` 内置函数（intrinsic，编译器直接支持的特殊函数）的精确信息，请看它自己的文档。

## <a id="current-limitations"></a>当前的限制：

- 只能使用当前的设备映射（device-mapping）实现所支持的类型。
- 不支持以 dyn Trait（特征对象，编译时不知道具体是哪种类型）为参数的函数。
