use crate::alloc::System;
use crate::cell::RefCell;
use crate::sys::thread_local::guard;

#[thread_local]
static DTORS: RefCell<Vec<(*mut u8, unsafe extern "C" fn(*mut u8)), System>> =
    RefCell::new(Vec::new_in(System));

pub unsafe fn register(t: *mut u8, dtor: unsafe extern "C" fn(*mut u8)) {
    let Ok(mut dtors) = DTORS.try_borrow_mut() else {
        rtabort!("the System allocator may not use TLS with destructors")
    };
    guard::enable();

    // Avoid calling the alloc error hook
    if dtors.capacity() == dtors.len() {
        dtors.try_reserve(1).unwrap_or_else(|_| rtabort!("Failed to grow TLS destructor list"))
    }
    dtors.push((t, dtor));
}

/// [`guard`] 模块包含一些和平台有关的函数，如果已经调用过
/// [`guard::enable`]，它们会在线程退出时运行这个函数。
///
/// # <a id="safety"></a>安全要求
///
/// 只能在线程退出时运行，以保证在 TLS 变量被销毁时
/// 没有任何仍然有效的引用指向它们。
pub unsafe fn run() {
    loop {
        let mut dtors = DTORS.borrow_mut();
        match dtors.pop() {
            Some((t, dtor)) => {
                drop(dtors);
                unsafe {
                    dtor(t);
                }
            }
            None => {
                // Free the list memory.
                *dtors = Vec::new_in(System);
                break;
            }
        }
    }
}
