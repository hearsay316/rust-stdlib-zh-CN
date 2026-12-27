use crate::mem::MaybeUninit;
use crate::pin::{Pin, UnsafePinned};

/// 对不透明的 C 对象的一层封装。
///
/// 有些库，比如 UNIX 的 pthread，有一些数据类型必须
/// 被当作完全不透明的（看不到内部实现）。要健全地包装这些类型非常困难，因为
/// Rust 的操作语义在很多方面都严格得多，比如
/// 数据类型的初始化状态和指针别名。例如，
/// 像 `pthread_mutexattr_init` 这样的函数可能不会把传给它的
/// `libc::pthread_mutexattr_t` 完全初始化，所以像下面这样做
/// ```ignore (for-illustration-purposes-only)
/// let mut attr = MaybeUninit::uninit();
/// pthread_mutexattr_init(attr.as_mut_ptr());
/// let attr = attr.assume_init();
/// ```
/// 是不健全的。另一个例子：在 macOS 这样的平台上，`pthread_mutex_t`
/// 不能被移动，因为它的实现会把一些内部
/// 字段动态地对齐到比定义所要求的更高的对齐上。此外，
/// `pthread_cond_t` 的一些实现（例如 AIX 上的）使用了内部
/// 链表，因此像下面这样做
/// ```ignore (for-illustration-purposes-only)
/// pub struct Condvar(UnsafeCell<libc::pthread_cont_t>);
///
/// /* initialization and usage omitted for brevity */
///
/// impl Drop for Condvar {
///     fn drop(&mut self) {
///         unsafe { libc::pthread_cond_destroy(self.0.get()) };
///     }
/// }
/// ```
/// 会导致未定义行为（即使使用了 `Pin` 来保证
/// 不可移动也是如此），因为创建传给 `drop` 的那个 `&mut Condvar`
/// 会让链表里的其他指针失效。
///
/// `COpaque` 有助于避开所有这些陷阱：
/// * 它把里面的值包在 `MaybeUninit` 里，因此完全不在意
///   它的初始化状态。
/// * [`COpaque::get`] 接收一个 `Pin`，因此能防止意外地移动。
/// * 它利用 `UnsafePinned` 放宽了下面这种可变引用的别名保证：
///   指向 `COpaque` 的可变引用。
///
/// 访问里面的值的唯一办法是通过 [`COpaque::get`]。它返回
/// 一个指针，这个指针应该直接传给平台的函数。
///
/// 实际上，这个包装类型的一个被固定（pin）住的实例，用起来非常像一个 C 变量。
pub struct COpaque<T> {
    inner: UnsafePinned<MaybeUninit<T>>,
}

impl<T> COpaque<T> {
    /// 为 `T` 创建一个未初始化的、类似 C 的存储空间。
    ///
    /// 如果你在 C 里会这样写：
    /// ```c
    /// T var;
    /// ```
    /// 那么等价的 Rust 代码是：
    /// ```ignore (for-illustration-purposes-only)
    /// let var = pin!(COpaque::uninit());
    /// ```
    pub fn uninit() -> COpaque<T> {
        COpaque { inner: UnsafePinned::new(MaybeUninit::uninit()) }
    }

    /// 为 `T` 创建一个零初始化的、类似 C 的存储空间。
    ///
    /// 如果你在 C 里会这样写：
    /// ```c
    /// T var = {};
    /// ```
    /// 那么等价的 Rust 代码是：
    /// ```ignore (for-illustration-purposes-only)
    /// let var = pin!(COpaque::zeroed());
    /// ```
    pub fn zeroed() -> COpaque<T> {
        COpaque { inner: UnsafePinned::new(MaybeUninit::zeroed()) }
    }

    /// 为 `T` 创建一个预先初始化好的、类似 C 的存储空间。
    ///
    /// 如果你在 C 里会这样写：
    /// ```c
    /// T var = T_INITIALIZER;
    /// ```
    /// 那么等价的 Rust 代码是：
    /// ```ignore (for-illustration-purposes-only)
    /// let var = pin!(COpaque::new(T_INITIALIZER));
    /// ```
    pub fn new(initializer: T) -> COpaque<T> {
        COpaque { inner: UnsafePinned::new(MaybeUninit::new(initializer)) }
    }

    /// 获取一个指向这个值的指针。
    ///
    /// 把它当作 C 里取地址符号（&）的替代品来使用。
    pub fn get(self: Pin<&Self>) -> *mut T {
        self.inner.get().cast_init()
    }
}
