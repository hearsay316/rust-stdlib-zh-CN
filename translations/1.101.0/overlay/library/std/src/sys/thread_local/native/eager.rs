use crate::cell::{Cell, UnsafeCell};
use crate::ptr::{self, drop_in_place};
use crate::sys::thread_local::{abort_on_dtor_unwind, destructors};

#[derive(Clone, Copy)]
enum State {
    Alive = 0,
    Unregistered,
    Destroyed,
}

#[allow(missing_debug_implementations)]
#[repr(C)]
pub struct Storage<T> {
    // This field must be first, for correctness of `#[rustc_align_static]`
    val: UnsafeCell<T>,
    state: Cell<State>,
}

impl<T> Storage<T> {
    pub const fn new(val: T) -> Storage<T> {
        Storage { state: Cell::new(State::Unregistered), val: UnsafeCell::new(val) }
    }

    /// 获取一个指向这个 TLS 值的指针。如果这个 TLS 变量已经被销毁，
    /// 就返回空指针。
    ///
    /// 一旦线程已经被销毁，
    /// 得到的这个指针就不能再使用了。
    ///
    /// # <a id="safety"></a>安全要求
    /// `self` 引用必须一直保持有效，直到 TLS 析构函数被运行。
    #[inline]
    pub unsafe fn get(&self) -> *const T {
        if let State::Alive = self.state.get() {
            self.val.get()
        } else {
            unsafe { self.get_or_init_slow() }
        }
    }

    #[cold]
    unsafe fn get_or_init_slow(&self) -> *const T {
        match self.state.get() {
            State::Unregistered => {}
            State::Alive => return self.val.get(),
            State::Destroyed => return ptr::null(),
        }

        // Register the destructor.

        // SAFETY:
        // The caller guarantees that `self` will be valid until thread destruction.
        unsafe {
            destructors::register(ptr::from_ref(self).cast_mut().cast(), destroy::<T>);
        }

        self.state.set(State::Alive);
        self.val.get()
    }
}

/// 把一个处于 `Alive` 状态的 TLS 变量转换到 `Destroyed` 状态，并丢弃（drop）它的
/// 值。
///
/// # <a id="safety"></a>安全要求
/// * 只能在线程销毁时调用。
/// * `ptr` 必须指向一个处于 `Alive` 状态的 `Storage` 实例，并且
///   在访问这个实例期间保持有效。
unsafe extern "C" fn destroy<T>(ptr: *mut u8) {
    // Print a nice abort message if a panic occurs.
    abort_on_dtor_unwind(|| {
        let storage = unsafe { &*(ptr as *const Storage<T>) };
        // Update the state before running the destructor as it may attempt to
        // access the variable.
        storage.state.set(State::Destroyed);
        unsafe {
            drop_in_place(storage.val.get());
        }
    })
}
