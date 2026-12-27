use super::{AllocError, GlobalAllocator};
use crate::alloc::Layout;
use crate::hint::assert_unchecked;
use crate::ptr::NonNull;
use crate::{cmp, ptr};

/// 一种内存分配器（allocator，负责申请和释放内存的部件），可以通过
/// `#[global_allocator]` 属性注册为标准库默认使用的分配器。
///
/// 有些方法要求内存块（一块连续的内存）是*目前
/// 已分配*的状态，也就是由某个分配器分配过。这意味着：
///
/// * 这块内存的起始地址是之前
///   调用某个分配方法时返回的，
///   例如 `alloc`，并且
///
/// * 这块内存后来一直没有被释放。所谓“释放”，是指
///   内存块或者被传给某个释放
///   方法（例如 `dealloc`），或者被
///   传给某个会返回非空指针的重分配（realloc）方法。
///
/// # <a id="example"></a>示例
///
/// ```standalone_crate
/// use std::alloc::{GlobalAlloc, Layout};
/// use std::cell::UnsafeCell;
/// use std::ptr::null_mut;
/// use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
///
/// const ARENA_SIZE: usize = 128 * 1024;
/// const MAX_SUPPORTED_ALIGN: usize = 4096;
/// #[repr(C, align(4096))] // 4096 == MAX_SUPPORTED_ALIGN
/// struct SimpleAllocator {
///     arena: UnsafeCell<[u8; ARENA_SIZE]>,
///     remaining: AtomicUsize, // we allocate from the top, counting down
/// }
///
/// #[global_allocator]
/// static ALLOCATOR: SimpleAllocator = SimpleAllocator {
///     arena: UnsafeCell::new([0x55; ARENA_SIZE]),
///     remaining: AtomicUsize::new(ARENA_SIZE),
/// };
///
/// unsafe impl Sync for SimpleAllocator {}
///
/// unsafe impl GlobalAlloc for SimpleAllocator {
///     unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
///         let size = layout.size();
///         let align = layout.align();
///
///         // `Layout` contract forbids making a `Layout` with align=0, or align not power of 2.
///         // So we can safely use a mask to ensure alignment without worrying about UB.
///         let align_mask_to_round_down = !(align - 1);
///
///         if align > MAX_SUPPORTED_ALIGN {
///             return null_mut();
///         }
///
///         let mut allocated = 0;
///         if self
///             .remaining
///             .try_update(Relaxed, Relaxed, |mut remaining| {
///                 if size > remaining {
///                     return None;
///                 }
///                 remaining -= size;
///                 remaining &= align_mask_to_round_down;
///                 allocated = remaining;
///                 Some(remaining)
///             })
///             .is_err()
///         {
///             return null_mut();
///         };
///         unsafe { self.arena.get().cast::<u8>().add(allocated) }
///     }
///     unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {}
/// }
///
/// fn main() {
///     let _s = format!("allocating a string!");
///     let currently = ALLOCATOR.remaining.load(Relaxed);
///     println!("allocated so far: {}", ARENA_SIZE - currently);
/// }
/// ```
///
/// # <a id="the-global_allocator-attribute"></a>`#[global_allocator]` 属性
///
/// 正如上面的例子所展示的，可以用 `#[global_allocator]` 属性来注册一个
/// 具体类型的 `static`（实现这个 trait 的类型），让它成为*唯一的*全局分配器，
/// 供当前程序使用。可以通过下面这些函数来调用这个全局分配器（即 [`alloc`]、
/// [`alloc_zeroed`]、[`dealloc`] 和 [`realloc`]）。不过要注意，调用这些函数
/// *并不*等同于直接调用所声明的全局分配器上的那些底层方法！
/// 使用全局分配器的人不能对分配器内部做了什么做任何假定（即使他们知道用的是哪个分配器），
/// 而实现分配器的人也不能对程序做了什么做任何假定（即使他们知道分配器是怎么被使用的）。
/// 双方都只能假定这份约定（contract，双方都同意遵守的规则）中对另一方写明的要求。
/// 这意味着：
///
/// - 分配函数有可能完全跳过底层的分配器，而且是否跳过并不固定，例如当
///   编译器能够证明这次分配可以换成一个栈上的变量时。编译器也
///   可以把多次分配操作合并成一次，前提是它也能相应地调整所有
///   对应的释放操作。
/// - 通过调用 [`alloc`]、[`alloc_zeroed`] 或 [`realloc`] 创建的分配，恰好具有
///   `layout` 所规定的大小和最小对齐（alignment，对内存地址的倍数要求），即使底层分配器给出了
///   更强的承诺。
/// - 通过调用 [`alloc`]、[`alloc_zeroed`] 或 [`realloc`] 创建的分配，只能
///   通过调用 [`dealloc`] 或 [`realloc`] 来释放。特别是，把指向这样一块已分配内存的指针直接
///   传给 [`GlobalAlloc`] 上的底层方法是不允许的。在下面这几个函数
///   中的某一个被调用之前，用任何不是由这个函数的返回值派生出来的指针去访问这块分配背后的内存，
///   都属于未定义行为（undefined behavior，Rust 不保证会发生什么），例如使用
///   分配器可能自己留着的内部指针去访问。
/// - 传给 [`dealloc`] 或 [`realloc`] 的指针，必须是通过调用 [`alloc`]、
///   [`alloc_zeroed`] 或 [`realloc`] 得到的。特别是，不允许传入由底层的
///   [`GlobalAlloc`] 上的方法返回的指针。
/// - [`alloc`] 在把这块分配交给用户之前，会先把它的内容标记为未初始化（de-initialize，里面的值不能当作有效数据）。所以，即使
///   底层分配器由你掌控，而且你知道它已经明确地初始化过这块内存，
///   你也不能指望它是已初始化的。对于会把分配变大的 [`realloc`]，这一条适用于
///   新分配出来的那一部分。
/// - [`dealloc`] 会先把这块分配的内容标记为未初始化，再把它交给分配器。
///   所以，即使你知道程序之前已经初始化过这块内存，分配器也
///   不能指望它是已初始化的。对于会把分配变小的 [`realloc`]，这一条适用于
///   被去掉的那一部分。
///
/// [`alloc`]: ../../std/alloc/fn.alloc.html
/// [`alloc_zeroed`]: ../../std/alloc/fn.alloc_zeroed.html
/// [`dealloc`]: ../../std/alloc/fn.dealloc.html
/// [`realloc`]: ../../std/alloc/fn.realloc.html
///
/// 第一点意味着，你不能指望全局分配真的会发生，即使
/// 源代码里明确写了全局分配。优化器可能会发现一些没用处的全局
/// 分配，然后把它们完全删掉，或者挪到栈上，这样一来就根本不会调用
/// 全局分配器。优化器还可以进一步假定分配永远不会失败（infallible），于是，那些
/// 原本会因为分配器失败而失败的代码，现在可能突然就能正常工作了，因为优化器想办法绕开了
/// 对分配的需求。更具体地说，下面这个代码例子是不健全的（unsound，可能破坏内存安全），无论
/// 你的自定义分配器是否支持统计一共发生了多少次分配。
///
/// ```rust,ignore (unsound and has placeholders)
/// drop(Box::new(42));
/// let number_of_heap_allocs = /* call private allocator API */;
/// unsafe { std::hint::assert_unchecked(number_of_heap_allocs > 0); }
/// ```
///
/// 注意，上面提到的优化并不是
/// 唯一可能被采用的优化。一般来说，如果某些全局分配可以在不改变程序行为的前提下去掉，
/// 你就不能指望它们一定会发生。
/// 分配有没有发生，并不算程序行为的一部分，即使
/// 能借助一个会记录分配情况的分配器检测到它——这个分配器通过打印或者用别的方式产生
/// 副作用（side effect，表达式求值时顺带产生的其他影响）。
///
/// # <a id="safety"></a>安全要求
///
/// `GlobalAlloc` trait 之所以是 `unsafe` trait（不安全的 trait），有好几个原因，
/// 而且实现者必须确保遵守下面这些约定：
///
/// * 如果分配器去读取、写入或释放任何
///   处于*当前已分配*状态的内存，就是未定义行为。这些内存归用户所有，分配器不能碰它。
///
/// * 这个 trait 的方法不能发生栈展开（unwind，panic 后逐层退出函数并清理）。用户可以依赖这个保证，而且编译器
///   可能会把这些方法中发生的栈展开当作未定义行为。
///   * 这意味着，实现者要么处理好栈展开（例如用 [`DropGuard`] 来
///     中止程序），要么把所有可能 panic 的 API（比如 [`Option::unwrap`]）都当作未检查的 API
///     （比如 [`Option::unwrap_unchecked`]）来对待。这还包括 `+` 这样的算术运算符，它们在开启溢出检查时
///     可能会 panic！
///   * 将来，这个限制可能会被取消，办法是由编译器自动插入代码，
///     自动把栈展开变成程序中止；但目前，这件事还得由实现者
///     自己正确处理。
///     用户始终可以放心地依赖一点：调用这些方法不会发生栈展开。
///
/// * 这个 trait 的调用者可以依赖每个方法上定义的约定，
///   而实现者必须确保这些约定始终成立。
///
/// # <a id="re-entrance"></a>重入（Re-entrance）
///
/// 实现全局分配器时，必须小心，不要一不小心写出无限递归（反复调用自己、永远停不下来）的
/// 实现，因为 Rust 标准库里的许多东西在它们自己的
/// 实现中可能会分配内存。例如，在某些平台上，[`std::sync::Mutex`] 可能会分配内存，所以在
/// 全局分配器里使用它会带来严重的问题。
///
/// 因此，一般来说，应当只用通过
/// [`core`] 就能用的库功能，并避免在全局分配器里使用 [`std`]。[`std`] 里有少数几项功能
/// 保证不会用 `#[global_allocator]` 来分配内存：
///
///  - [`std::thread_local`]，
///  - [`std::thread::current`]，
///  - [`std::thread::park`]，以及 [`std::thread::Thread`] 的 [`unpark`] 方法和
///    它的 [`Clone`] 实现。
///
/// [`std`]: ../../std/index.html
/// [`std::sync::Mutex`]: ../../std/sync/struct.Mutex.html
/// [`std::thread_local`]: ../../std/macro.thread_local.html
/// [`std::thread::current`]: ../../std/thread/fn.current.html
/// [`std::thread::park`]: ../../std/thread/fn.park.html
/// [`std::thread::Thread`]: ../../std/thread/struct.Thread.html
/// [`unpark`]: ../../std/thread/struct.Thread.html#method.unpark
/// [`DropGuard`]: core::mem::DropGuard
#[stable(feature = "global_alloc", since = "1.28.0")]
pub unsafe trait GlobalAlloc {
    /// 按照给定的 `layout`（内存布局：要多大、地址要怎样对齐）分配内存。
    ///
    /// 返回一个指向新分配出来的内存的指针，
    /// 如果分配失败，则返回 null（空指针）来表示失败。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `layout` 的大小必须不为零。如果试图为大小为零的 `layout` 分配内存，将会
    /// 导致未定义行为（Rust 不规定会发生什么）。
    ///
    /// （扩展这个 trait 的子 trait 可能会对
    /// 行为给出更具体的限定，例如保证在收到大小为零的分配请求时
    /// 返回一个哨兵地址（专门用来表示某种特殊情况的地址）或空指针。）
    ///
    /// 分配出来的这块内存可能是已经初始化的，也可能是没有初始化的。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 返回空指针表示：要么内存已经用完，
    /// 要么 `layout` 不满足这个分配器对大小或对齐（起始地址必须是某个数的倍数）的要求。
    ///
    /// 我们鼓励各实现在内存
    /// 用尽时返回 null，而不是中止程序，但这并不是
    /// 硬性要求。（具体来说，把这个 trait 实现在一个
    /// 底层原生内存分配库之上也是*合法*的，即使那个
    /// 库在内存用尽时会中止程序。）
    ///
    /// 调用方如果想在遇到分配错误时中止
    /// 计算，我们鼓励它调用 [`handle_alloc_error`] 函数，
    /// 而不是直接调用 `panic!` 或类似的东西（但要注意，两者都可能引发栈展开，也就是 panic 后逐层退出函数并做清理）。
    ///
    /// [`handle_alloc_error`]: ../../alloc/alloc/fn.handle_alloc_error.html
    #[stable(feature = "global_alloc", since = "1.28.0")]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8;

    /// 释放由给定 `ptr` 指针指向、符合给定 `layout` 的那块内存。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用方必须保证：
    ///
    /// * `ptr` 指向的是一块目前由这个分配器分配出来的内存，并且
    ///
    /// * `layout` 与当初分配那块
    ///   内存时用的布局相同。
    ///
    /// 否则行为是未定义的（Rust 不规定会发生什么）。
    #[stable(feature = "global_alloc", since = "1.28.0")]
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout);

    /// 行为与 `alloc` 相同，但它还保证里面的内容
    /// 在返回之前都被设为零。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用方必须保证 `layout` 的大小不为零。和 `alloc`
    /// 一样，大小为零的 `layout` 会导致未定义行为。
    /// 不过，分配出来的这块内存保证是已初始化的。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 返回空指针表示：要么内存已经用完，
    /// 要么 `layout` 不满足分配器对大小或对齐的要求，
    /// 这一点和 `alloc` 中一样。
    ///
    /// 调用方如果想在遇到分配错误时中止
    /// 计算，我们鼓励它调用 [`handle_alloc_error`] 函数，
    /// 而不是直接调用 `panic!` 或类似的东西。
    ///
    /// [`handle_alloc_error`]: ../../alloc/alloc/fn.handle_alloc_error.html
    #[stable(feature = "global_alloc", since = "1.28.0")]
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let size = layout.size();
        // SAFETY: the safety contract for `alloc` must be upheld by the caller.
        let ptr = unsafe { self.alloc(layout) };
        if !ptr.is_null() {
            // SAFETY: as allocation succeeded, the region from `ptr`
            // of size `size` is guaranteed to be valid for writes.
            unsafe { ptr::write_bytes(ptr, 0, size) };
        }
        ptr
    }

    /// 把一块内存缩小或扩大到给定的 `new_size`（新大小，单位是字节）。
    /// 这块内存由给定的 `ptr` 指针和 `layout` 来描述。
    ///
    /// 如果本方法返回的是非空指针，那么这块内存的
    /// 所有权（也就是由谁负责使用和释放它）就已经转交给了这个分配器；这块内存由 `ptr` 指向。
    /// 任何对旧 `ptr` 的访问都是未定义行为（Rust 不规定会发生什么），即使
    /// 这块内存没有搬家、还留在原来的位置。现在，新返回的指针是唯一
    /// 能用来访问这块内存的有效指针。
    ///
    /// 新的内存块是按 `layout` 分配的，
    /// 只是把其中的 `size`（大小）改成了 `new_size`，单位是字节。
    /// 之后用 `dealloc` 释放这块新内存时，必须使用这个新的布局。
    /// 新内存块中 `0..min(layout.size(), new_size)` 这个范围内的内容
    /// 保证与原来那块内存中的值相同。
    ///
    /// 如果本方法返回 null，那么这块内存的
    /// 所有权就没有转交给这个分配器，并且
    /// 这块内存里的内容没有发生任何改变。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用方必须保证：
    ///
    /// * `ptr` 是通过这个分配器分配出来的，
    ///
    /// * `layout` 与当初分配那块内存
    ///   时使用的布局相同，
    ///
    /// * `new_size` 大于零。
    ///
    /// * `new_size` 向上取整到 `layout.align()` 最接近的倍数后，
    ///   不会溢出 `isize`（即超出它能表示的范围；也就是说，取整后的值必须小于或
    ///   等于 `isize::MAX`）。
    ///
    /// 如果不遵守这些要求，行为就是未定义的。
    ///
    /// （扩展这个 trait 的子 trait 可能会对
    /// 行为给出更具体的限定，例如保证在收到大小为零的分配请求时
    /// 返回一个哨兵地址（专门用来表示某种特殊情况的地址）或空指针。）
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果新的布局不满足分配器对大小
    /// 和对齐的要求，或者重新分配因为其他原因
    /// 失败，就返回 null。
    ///
    /// 我们鼓励各实现在内存
    /// 用尽时返回 null，而不是 panic 或中止程序，但这并不是
    /// 硬性要求。（具体来说，把这个 trait 实现在一个
    /// 底层原生内存分配库之上也是*合法*的，即使那个
    /// 库在内存用尽时会中止程序。）
    ///
    /// 调用方如果想在遇到重新分配错误时中止
    /// 计算，我们鼓励它调用 [`handle_alloc_error`] 函数，
    /// 而不是直接调用 `panic!` 或类似的东西。
    ///
    /// [`handle_alloc_error`]: ../../alloc/alloc/fn.handle_alloc_error.html
    #[stable(feature = "global_alloc", since = "1.28.0")]
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let alignment = layout.alignment();
        // SAFETY: the caller must ensure that the `new_size` does not overflow
        // when rounded up to the next multiple of `alignment`.
        let new_layout = unsafe { Layout::from_size_alignment_unchecked(new_size, alignment) };
        // SAFETY: the caller must ensure that `new_layout` is greater than zero.
        let new_ptr = unsafe { self.alloc(new_layout) };
        if !new_ptr.is_null() {
            // SAFETY: the previously allocated block cannot overlap the newly allocated block.
            // The safety contract for `dealloc` must be upheld by the caller.
            unsafe {
                ptr::copy_nonoverlapping(ptr, new_ptr, cmp::min(layout.size(), new_size));
                self.dealloc(ptr, layout);
            }
        }
        new_ptr
    }
}

/// 让所有 [`GlobalAllocator`] 都能配合旧式的 [`GlobalAlloc`] 接口使用。
#[stable(feature = "global_alloc", since = "1.28.0")]
unsafe impl<A> GlobalAlloc for A
where
    A: GlobalAllocator + ?Sized,
{
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: guaranteed by the caller.
        // This might lead to the removal of zero-size checks inside the
        // `Allocator` implementation.
        unsafe { assert_unchecked(layout.size() != 0) };
        match self.allocate(layout) {
            Ok(ptr) => ptr.cast().as_ptr(),
            Err(AllocError) => ptr::null_mut(),
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: guaranteed by the caller.
        unsafe { assert_unchecked(layout.size() != 0) };
        // SAFETY: only non-null pointers can be currently allocated.
        let ptr = unsafe { NonNull::new_unchecked(ptr) };
        // SAFETY: guaranteed by caller.
        unsafe { self.deallocate(ptr, layout) };
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: guaranteed by the caller.
        unsafe { assert_unchecked(layout.size() != 0) };
        match self.allocate_zeroed(layout) {
            Ok(ptr) => ptr.cast().as_ptr(),
            Err(AllocError) => ptr::null_mut(),
        }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: guaranteed by the caller.
        unsafe { assert_unchecked(layout.size() != 0) };
        // SAFETY: guaranteed by the caller.
        unsafe { assert_unchecked(new_size != 0) };

        // SAFETY: only non-null pointers can be currently allocated.
        let ptr = unsafe { NonNull::new_unchecked(ptr) };
        let alignment = layout.alignment();
        // SAFETY: the caller must ensure that the `new_size` does not overflow
        // when rounded up to the next multiple of `alignment`.
        let new_layout = unsafe { Layout::from_size_alignment_unchecked(new_size, alignment) };

        // SAFETY:
        // Two preconditions are guaranteed by the caller:
        // * `ptr` is currently allocated with this allocator.
        // * `layout` fits the block of memory.
        // The size precondition is upheld by selecting between `grow` and `shrink`
        // based on the size.
        let ptr = unsafe {
            if new_size >= layout.size() {
                self.grow(ptr, layout, new_layout)
            } else {
                self.shrink(ptr, layout, new_layout)
            }
        };

        match ptr {
            Ok(ptr) => ptr.cast().as_ptr(),
            Err(AllocError) => ptr::null_mut(),
        }
    }
}
