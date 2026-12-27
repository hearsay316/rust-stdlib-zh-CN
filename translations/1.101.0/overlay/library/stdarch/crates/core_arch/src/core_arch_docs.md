SIMD 和厂商内置函数（intrinsic，由编译器直接支持、通常对应一条机器指令的函数）模块。

这个模块是用来进入针对特定架构的
内置函数的入口，这些函数通常和 SIMD 有关（但不总是！）。Rust 能编译到的
每种架构都可以在这里有一个子模块，这
意味着这个模块不是可移植的！如果你在编写可移植的
库，使用这些 API 时要小心！

在这个模块下面，你会找到以架构命名的模块，例如
`x86_64`。Rust 能编译到的每种 `#[cfg(target_arch)]` 都可以在这里有一个
模块条目，它只在对应的目标平台上出现。例如，
`i686-pc-windows-msvc` 目标平台在这里会有一个 `x86` 模块，而
`x86_64-pc-windows-msvc` 有的是 `x86_64`。

[rfc]: https://github.com/rust-lang/rfcs/pull/2325
[tracked]: https://github.com/rust-lang/rust/issues/48556

# <a id="overview"></a>概述

这个模块提供厂商特有的内置函数，它们通常对应
一条机器指令。这些内置函数不是可移植的：它们
是否可用取决于架构，而且并非该架构的
所有机器都提供这个内置函数。

`arch` 模块打算作为
更高层 API 的底层实现细节。要正确地使用它可能相当棘手，因为你需要
保证至少做到下面几点：

* 使用正确的架构模块。例如，`arm` 模块在
  `x86_64-unknown-linux-gnu` 目标平台上是不可用的。通常的做法是，
  在使用这个模块时确保恰当地使用了 `#[cfg]`，以此
  来保证这一点。
* 程序当前运行所在的 CPU 支持被
  调用的函数。例如，在不真正支持 AVX2 的 CPU 上
  调用 AVX2 函数是不安全的。

由于后一条保证，这个模块里的所有内置函数
在调用者没有启用所需的目标特性（target feature）时都是 `unsafe` 的，
调用它们时需要格外小心！

# <a id="cpu-feature-detection"></a>CPU 特性检测

为了安全地调用这些 API，有多种
机制可以用来确保所需的 CPU 特性是可用的，
以便调用某个内置函数。举个例子，我们来考虑 `_mm256_add_epi64`
这个内置函数，它用在 `x86` 和 `x86_64` 架构上。这个函数需要
AVX2 特性（如 [Intel 的文档][intel-dox] 所述），所以要正确地调用
这个函数，我们需要 (a) 保证只在 `x86`/`x86_64` 上调用它，
并且 (b) 确保这个 CPU 特性是可用的。

[intel-dox]: https://www.intel.com/content/www/us/en/docs/intrinsics-guide/index.html#text=_mm256_add_epi64&expand=100

## <a id="static-cpu-feature-detection"></a>静态的 CPU 特性检测

我们的第一种选择是通过
`#[cfg]` 属性有条件地编译代码。CPU 特性对应于 `target_feature` 这个 cfg，
可以像这样使用：

```ignore
#[cfg(
    all(
        any(target_arch = "x86", target_arch = "x86_64"),
        target_feature = "avx2"
    )
)]
fn foo() {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::_mm256_add_epi64;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::_mm256_add_epi64;

    unsafe {
        _mm256_add_epi64(...);
    }
}
```

这里我们用 `#[cfg(target_feature = "avx2")]` 来有条件地编译
这个函数编译进我们的模块。这意味着，如果 `avx2` 特性是
*静态启用的*，那么在运行时我们就会使用 `_mm256_add_epi64` 函数。
这里的 `unsafe` 块是有理由的，因为我们用
`#[cfg]` 保证只在
安全保证成立的情况下才编译这段代码。

静态地启用某个特性，通常是用传给编译器的 `-C
target-feature` 或 `-C target-cpu` 标志。例如，如果
你本地的 CPU 支持 AVX2，那么你可以这样编译上面的函数：

```sh
$ RUSTFLAGS='-C target-cpu=native' cargo build
```

或者，你也可以只专门启用 AVX2 这一个特性：

```sh
$ RUSTFLAGS='-C target-feature=+avx2' cargo build
```

注意，当你启用了某个特性来编译一个二进制文件时，
一定要确保只在满足
所需特性集合的系统上运行这个二进制文件。

## <a id="dynamic-cpu-feature-detection"></a>动态的 CPU 特性检测

有时静态分发（在编译时决定用哪段代码）并不完全是你想要的。你可能
更想构建一个能在各种 CPU 上运行的可移植二进制文件，
但它在运行时会选择可用的、优化得最好的实现。这样你就可以
构建一个“最小公分母”式的二进制文件，它的某些
部分针对不同的 CPU 做了更多的优化。

还是拿前面那个例子来说，我们编译二进制文件时
*不*启用 AVX2 支持，但我们想只为一个函数启用它。
我们可以这样做：

```ignore
fn foo() {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        if is_x86_feature_detected!("avx2") {
            return unsafe { foo_avx2() };
        }
    }

    // fallback implementation without using AVX2
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
unsafe fn foo_avx2() {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::_mm256_add_epi64;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::_mm256_add_epi64;

    unsafe { _mm256_add_epi64(...); }
}
```

这里涉及到几个组成部分，让我们
详细地逐个看一看！

* 首先我们注意到 `is_x86_feature_detected!` 宏。这个宏由
  标准库提供，它会做必要的运行时检测，
  以判断程序运行所在的 CPU 是否支持
  指定的特性。在这个例子中，这个宏会展开成一个布尔
  表达式，求值的结果就是本地 CPU 到底是有 AVX2 特性，
  还是没有。

  注意，这个宏和 `arch` 模块一样，是针对特定平台的。
  例如，在 ARM 上调用 `is_x86_feature_detected!("avx2")` 会是一个
  编译时错误。为了确保不会遇到这个错误，这里用了一个语句级的
  `#[cfg]`，让这个宏只在 `x86`/`x86_64` 上被编译使用。

* 接下来我们看到启用了 AVX2 的函数 `foo_avx2`。这个函数
  带有 `#[target_feature]` 属性，这个属性只为这一个函数
  启用一项 CPU 特性。使用像 `-C
  target-feature=+avx2` 这样的编译器标志会为整个程序启用 AVX2，而使用
  属性只会为这一个函数启用它。目前，使用
  `#[target_feature]` 属性要求函数同时是
  `unsafe` 的，就像这里看到的那样。这是因为这个函数只能在
  具有 AVX2 的系统上被正确地调用（和内置函数
  本身一样）。

做完这些，我们应该就得到了一个能工作的程序！这个程序能在
所有机器上运行，并且在
检测到支持 AVX2 的机器上使用优化过的 AVX2 实现。

# <a id="differences-from-pure-hardware-behavior"></a>和纯硬件行为的差别

虽然这个模块里的内置函数是为了暴露底层硬件的特定指令，但
它们并非都*完全*表现得和对应的指令一样。

* 浮点运算遵循 Rust 通常的 [关于 NaN
  值的语义][nan]。
* 读写浮点状态寄存器的操作，一般无法有意义地
  使用，因为 Rust 不保证浮点运算可以在什么时候、在哪里
  执行。特别是，改变默认的舍入行为或
  异常行为，一般是未定义行为。
* 有些操作具有特殊的内存模型效应，和 Rust 抽象
  机不兼容，这意味着它们要满足比在
  汇编程序中更严格的要求。最明显的是，这适用于 [x86 上的非临时（non-temporal，“流式”）
  存储][non-temporal]。

[nan]: ../../core/primitive.f32.html#nan-bit-patterns
[non-temporal]: ../../core/arch/x86/fn._mm_sfence.html#safety-of-non-temporal-stores

# <a id="ergonomics"></a>易用性

需要特别注意的是，使用 `arch` 模块可不是
世界上最容易的事，所以如果你想试着用它，可能得
做好面对一些啰嗦写法的心理准备！

这个模块的主要目的，是让 crates.io 上使用稳定版 Rust 的
crate 能够构建出好用得多的抽象，而这些抽象最终会在
底层使用 SIMD。随着时间的推移，这些抽象也可能
进入标准库本身，但目前这个模块的任务是提供
在稳定版 Rust 上使用厂商内置函数所必需的最基本的东西。

# <a id="other-architectures"></a>其他架构

这份文档只针对某一种特定的架构，你可以在下面找到
其他架构的文档：

* [`x86`]
* [`x86_64`]
* [`arm`]
* [`aarch64`]
* [`amdgpu`]
* [`hexagon`]
* [`riscv32`]
* [`riscv64`]
* [`mips`]
* [`mips64`]
* [`powerpc`]
* [`powerpc64`]
* [`nvptx`]
* [`wasm32`]
* [`loongarch32`]
* [`loongarch64`]
* [`s390x`]

[`x86`]: ../../core/arch/x86/index.html
[`x86_64`]: ../../core/arch/x86_64/index.html
[`arm`]: ../../core/arch/arm/index.html
[`aarch64`]: ../../core/arch/aarch64/index.html
[`amdgpu`]: ../../core/arch/amdgpu/index.html
[`hexagon`]: ../../core/arch/hexagon/index.html
[`riscv32`]: ../../core/arch/riscv32/index.html
[`riscv64`]: ../../core/arch/riscv64/index.html
[`mips`]: ../../core/arch/mips/index.html
[`mips64`]: ../../core/arch/mips64/index.html
[`powerpc`]: ../../core/arch/powerpc/index.html
[`powerpc64`]: ../../core/arch/powerpc64/index.html
[`nvptx`]: ../../core/arch/nvptx/index.html
[`wasm32`]: ../../core/arch/wasm32/index.html
[`loongarch32`]: ../../core/arch/loongarch32/index.html
[`loongarch64`]: ../../core/arch/loongarch64/index.html
[`s390x`]: ../../core/arch/s390x/index.html

# <a id="examples"></a>示例

首先，我们来看一个不实际使用任何内置函数的例子，而是
利用 LLVM 的自动向量化（auto-vectorization，自动把多次运算合并成一条向量指令），为
AVX2 以及默认平台生成优化过的向量化代码。

```rust
fn main() {
    let mut dst = [0];
    add_quickly(&[1], &[2], &mut dst);
    assert_eq!(dst[0], 3);
}

fn add_quickly(a: &[u8], b: &[u8], c: &mut [u8]) {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        // Note that this `unsafe` block is safe because we're testing
        // that the `avx2` feature is indeed available on our CPU.
        if is_x86_feature_detected!("avx2") {
            return unsafe { add_quickly_avx2(a, b, c) };
        }
    }

    add_quickly_fallback(a, b, c)
}

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
unsafe fn add_quickly_avx2(a: &[u8], b: &[u8], c: &mut [u8]) {
    add_quickly_fallback(a, b, c) // the function below is inlined here
}

fn add_quickly_fallback(a: &[u8], b: &[u8], c: &mut [u8]) {
    for ((a, b), c) in a.iter().zip(b).zip(c) {
        *c = *a + *b;
    }
}
```

接下来，我们来看一个手动使用内置函数的例子。这里
我们会用 SSE4.1 的特性来实现十六进制编码。

```
fn main() {
    let mut dst = [0; 32];
    hex_encode(b"\x01\x02\x03", &mut dst);
    assert_eq!(&dst[..6], b"010203");

    let mut src = [0; 16];
    for i in 0..16 {
        src[i] = (i + 1) as u8;
    }
    hex_encode(&src, &mut dst);
    assert_eq!(&dst, b"0102030405060708090a0b0c0d0e0f10");
}

pub fn hex_encode(src: &[u8], dst: &mut [u8]) {
    let len = src.len().checked_mul(2).unwrap();
    assert!(dst.len() >= len);

    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        if is_x86_feature_detected!("sse4.1") {
            return unsafe { hex_encode_sse41(src, dst) };
        }
    }

    hex_encode_fallback(src, dst)
}

// translated from
// <https://github.com/Matherunner/bin2hex-sse/blob/master/base16_sse4.cpp>
#[target_feature(enable = "sse4.1")]
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
unsafe fn hex_encode_sse41(mut src: &[u8], dst: &mut [u8]) {
    #[cfg(target_arch = "x86")]
    use std::arch::x86::*;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::*;

    unsafe {
        let ascii_zero = _mm_set1_epi8(b'0' as i8);
        let nines = _mm_set1_epi8(9);
        let ascii_a = _mm_set1_epi8((b'a' - 9 - 1) as i8);
        let and4bits = _mm_set1_epi8(0xf);

        let mut i = 0_isize;
        while src.len() >= 16 {
            let invec = _mm_loadu_si128(src.as_ptr() as *const _);

            let masked1 = _mm_and_si128(invec, and4bits);
            let masked2 = _mm_and_si128(_mm_srli_epi64(invec, 4), and4bits);

            // return 0xff corresponding to the elements > 9, or 0x00 otherwise
            let cmpmask1 = _mm_cmpgt_epi8(masked1, nines);
            let cmpmask2 = _mm_cmpgt_epi8(masked2, nines);

            // add '0' or the offset depending on the masks
            let masked1 = _mm_add_epi8(
                masked1,
                _mm_blendv_epi8(ascii_zero, ascii_a, cmpmask1),
            );
            let masked2 = _mm_add_epi8(
                masked2,
                _mm_blendv_epi8(ascii_zero, ascii_a, cmpmask2),
            );

            // interleave masked1 and masked2 bytes
            let res1 = _mm_unpacklo_epi8(masked2, masked1);
            let res2 = _mm_unpackhi_epi8(masked2, masked1);

            _mm_storeu_si128(dst.as_mut_ptr().offset(i * 2) as *mut _, res1);
            _mm_storeu_si128(
                dst.as_mut_ptr().offset(i * 2 + 16) as *mut _,
                res2,
            );
            src = &src[16..];
            i += 16;
        }

        let i = i as usize;
        hex_encode_fallback(src, &mut dst[i * 2..]);
    }
}

fn hex_encode_fallback(src: &[u8], dst: &mut [u8]) {
    fn hex(byte: u8) -> u8 {
        static TABLE: &[u8] = b"0123456789abcdef";
        TABLE[byte as usize]
    }

    for (byte, slots) in src.iter().zip(dst.chunks_mut(2)) {
        slots[0] = hex((*byte >> 4) & 0xf);
        slots[1] = hex(*byte & 0xf);
    }
}
```
