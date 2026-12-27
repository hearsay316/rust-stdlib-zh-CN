//! 这个模块里是 `cabi_realloc` 函数的一个规范定义，
//! 供组件模型（component model）使用。
//!
//! 组件模型的规范 ABI（canonical ABI）在内存中表示数据类型时，
//! 例如在传递列表和字符串时就会用到这个函数。
//! 这个函数的行为和 C 的 `realloc` 类似，但它还会
//! 把对齐考虑在内。
//!
//! 值得注意的是，组件并不是必须导出这个函数，不过
//! 目前几乎所有组件最后都会导出它。标准库里的这个定义
//! 免去了让每次编译都自己定义它的必要。
//!
//! 关于规范 ABI 的更多信息可以在下面找到：
//! <https://github.com/WebAssembly/component-model/blob/main/design/mvp/CanonicalABI.md>
//!
//! 注意，这个函数的名字目前在正式的 ABI 里还没有
//! 标准化。它只是“组件化过程”（也就是把一个核心
//! wasm 模块转换成组件的过程）约定使用的一个名字。
//! 此外，这个函数并不是只有这一种可能的定义，所以
//! 它被定义成一个“弱”符号。这意味着，在一次编译中如果出现了其他
//! 定义，就允许那些定义覆盖它。

use crate::alloc::{self, Layout};
use crate::ptr;

#[used]
static FORCE_CODEGEN_OF_CABI_REALLOC: unsafe extern "C" fn(
    *mut u8,
    usize,
    usize,
    usize,
) -> *mut u8 = cabi_realloc;

#[linkage = "weak"]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cabi_realloc(
    old_ptr: *mut u8,
    old_len: usize,
    align: usize,
    new_len: usize,
) -> *mut u8 {
    let layout;
    let ptr = if old_len == 0 {
        if new_len == 0 {
            return ptr::without_provenance_mut(align);
        }
        layout = Layout::from_size_align_unchecked(new_len, align);
        alloc::alloc(layout)
    } else {
        debug_assert_ne!(new_len, 0, "non-zero old_len requires non-zero new_len!");
        layout = Layout::from_size_align_unchecked(old_len, align);
        alloc::realloc(old_ptr, layout, new_len)
    };
    if ptr.is_null() {
        // Print a nice message in debug mode, but in release mode don't
        // pull in so many dependencies related to printing so just emit an
        // `unreachable` instruction.
        if cfg!(debug_assertions) {
            alloc::handle_alloc_error(layout);
        } else {
            super::abort_internal();
        }
    }
    return ptr;
}
