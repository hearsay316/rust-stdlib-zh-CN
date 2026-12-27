//! 线程本地存储
//!
//! 目前，我们最多只能有 1023 个 TLS 条目。这些条目
//! 位于一块每个进程各自独有的一页内存中，它
//! 保存在 `$tp` 寄存器里。如果这个寄存器是 0，说明
//! TLS 还没有被初始化，可以跳过线程清理。
//!
//! 在这个寄存器里查找用的下标就是 `key`。这个键在
//! 所有线程之间都是相同的，但它在这个
//! 指针里索引到的偏移量各不相同。
//!
//! # <a id="dtor-registration-stolen-from-windows"></a>析构函数注册（照搬自 Windows）
//!
//! Xous 没有运行析构函数的原生支持，所以我们自己管理一份
//! 析构函数列表，用来记录怎样销毁各个键。当某个线程
//! 或者进程退出时，会调用 `run_dtors`，它会遍历
//! 这个列表并运行各个析构函数。
//!
//! 目前不支持从这个列表里注销。析构函数可以
//! 被注册，但不能被取消注册。这样做有各种简化方面的原因，
//! 其中主要的几条是：
//!
//! 1. 目前我们甚至不支持释放 TLS 键，所以正常使用时
//!    不需要释放析构函数。
//! 2. 不存在一个我们确信可以取消注册析构函数的时间点，
//!    因为它随时可能正在被某个远程线程运行。
//!
//! 通常，进程拥有的 TLS 键集合在编译时就已确定，而且相当
//! 小，而且说实在的，我们本来也想让这块内存在整个进程期间
//! 都保持有效。
//!
//! 也许有一天，我们可以把这里的 `Box` 并入一块静态分配的内存，
//! 把 `LazyKey` 结构扩展成不仅包含一个存放 TLS
//! 键的槽位，还包含一个存放 Windows 上析构函数队列的槽位。这是留给
//! 将来某一天做的优化！

// FIXME(joboet): implement support for native TLS instead.

use core::arch::asm;

use crate::alloc::System;
use crate::mem::ManuallyDrop;
use crate::os::xous::ffi::{MemoryFlags, map_memory, unmap_memory};
use crate::ptr;
use crate::sync::atomic::Ordering::{Acquire, Relaxed, Release};
use crate::sync::atomic::{Atomic, AtomicPtr, AtomicUsize};

pub type Key = usize;
pub type Dtor = unsafe extern "C" fn(*mut u8);

const TLS_MEMORY_SIZE: usize = 4096;

/// TLS 键从 `1` 开始。索引 `0` 没有被使用
#[cfg(not(test))]
#[unsafe(export_name = "_ZN16__rust_internals3std3sys4xous16thread_local_key13TLS_KEY_INDEXE")]
static TLS_KEY_INDEX: Atomic<usize> = AtomicUsize::new(1);

#[cfg(not(test))]
#[unsafe(export_name = "_ZN16__rust_internals3std3sys4xous16thread_local_key9DTORSE")]
static DTORS: Atomic<*mut Node> = AtomicPtr::new(ptr::null_mut());

#[cfg(test)]
unsafe extern "Rust" {
    #[link_name = "_ZN16__rust_internals3std3sys4xous16thread_local_key13TLS_KEY_INDEXE"]
    static TLS_KEY_INDEX: Atomic<usize>;

    #[link_name = "_ZN16__rust_internals3std3sys4xous16thread_local_key9DTORSE"]
    static DTORS: Atomic<*mut Node>;
}

#[inline]
fn tls_ptr_addr() -> *mut *mut u8 {
    let tp: *mut *mut u8;
    unsafe {
        asm!(
            "mv {}, tp",
            out(reg) tp,
        );
    }
    tp
}

/// 创建一块每个线程各自独有的内存区域。这块区域将
/// 包含所有的线程本地指针。
#[inline]
fn tls_table() -> &'static mut [*mut u8] {
    let tp = tls_ptr_addr();

    if !tp.is_null() {
        unsafe { core::slice::from_raw_parts_mut(tp, TLS_MEMORY_SIZE / size_of::<*mut u8>()) }
    } else {
        tls_table_slow()
    }
}

#[cold]
fn tls_table_slow() -> &'static mut [*mut u8] {
    // If the TP register is `0`, then this thread hasn't initialized
    // its TLS yet. Allocate a new page to store this memory.
    let tp: &mut [*mut u8] = unsafe {
        map_memory(
            None,
            None,
            TLS_MEMORY_SIZE / size_of::<*mut u8>(),
            MemoryFlags::R | MemoryFlags::W,
        )
        .unwrap_or_else(|_| rtabort!("Unable to allocate memory for thread local storage"))
    };

    for val in tp.iter() {
        rtassert!((*val).is_null());
    }

    unsafe {
        // Set the thread's `$tp` register
        asm!(
            "mv tp, {}",
            in(reg) tp.as_mut_ptr(),
        );
    }
    tp
}

#[inline]
pub fn create(dtor: Option<Dtor>) -> Key {
    // Allocate a new TLS key. These keys are shared among all threads.
    #[allow(unused_unsafe)]
    let key = unsafe { TLS_KEY_INDEX.fetch_add(1, Relaxed) };
    if let Some(f) = dtor {
        unsafe { register_dtor(key, f) };
    }
    key
}

#[inline]
pub unsafe fn set(key: Key, value: *mut u8) {
    rtassert!((key < 1022) && (key >= 1));
    let table = tls_table();
    *rtunwrap!(Some, table.get_mut(key)) = value;
}

#[inline]
pub unsafe fn get(key: Key) -> *mut u8 {
    rtassert!((key < 1022) && (key >= 1));
    let table = tls_table();
    *rtunwrap!(Some, table.get(key))
}

#[inline]
pub unsafe fn destroy(_key: Key) {
    // Just leak the key. Probably not great on long-running systems that create
    // lots of TLS variables, but in practice that's not an issue.
}

struct Node {
    dtor: Dtor,
    key: Key,
    next: *mut Node,
}

unsafe fn register_dtor(key: Key, dtor: Dtor) {
    // We use the System allocator here to avoid interfering with a potential
    // Global allocator using thread-local storage.
    let mut node =
        ManuallyDrop::new(Box::new_in(Node { key, dtor, next: ptr::null_mut() }, System));

    #[allow(unused_unsafe)]
    let mut head = unsafe { DTORS.load(Acquire) };
    loop {
        node.next = head;
        #[allow(unused_unsafe)]
        match unsafe { DTORS.compare_exchange(head, &mut **node, Release, Acquire) } {
            Ok(_) => return, // nothing to drop, we successfully added the node to the list
            Err(cur) => head = cur,
        }
    }
}

pub unsafe fn destroy_tls() {
    let tp = tls_ptr_addr();

    // If the pointer address is 0, then this thread has no TLS.
    if tp.is_null() {
        return;
    }

    unsafe { run_dtors() };

    // Finally, free the TLS array
    let result = unsafe {
        unmap_memory(core::slice::from_raw_parts_mut(tp, TLS_MEMORY_SIZE / size_of::<usize>()))
    };
    rtunwrap!(Ok, result);
}

// This is marked inline(never) to prevent dealloc calls from being reordered
// to after the TLS has been destroyed.
// See https://github.com/rust-lang/rust/pull/144465#pullrequestreview-3289729950
// for more context.
#[inline(never)]
unsafe fn run_dtors() {
    let mut any_run = true;

    // Run the destructor "some" number of times. This is 5x on Windows,
    // so we copy it here. This allows TLS variables to create new
    // TLS variables upon destruction that will also get destroyed.
    // Keep going until we run out of tries or until we have nothing
    // left to destroy.
    for _ in 0..5 {
        if !any_run {
            break;
        }
        any_run = false;
        #[allow(unused_unsafe)]
        let mut cur = unsafe { DTORS.load(Acquire) };
        while !cur.is_null() {
            let ptr = unsafe { get((*cur).key) };

            if !ptr.is_null() {
                unsafe { set((*cur).key, ptr::null_mut()) };
                unsafe { ((*cur).dtor)(ptr as *mut _) };
                any_run = true;
            }

            unsafe { cur = (*cur).next };
        }
    }

    crate::rt::thread_cleanup();
}
