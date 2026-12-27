#![unstable(feature = "core_io_borrowed_buf", issue = "117693")]

use crate::fmt::{self, Debug, Formatter};
use crate::mem::MaybeUninit;
use crate::ptr::NonNull;
use crate::slice;

/// 一个借用来的缓冲区（buffer，用来临时存放一段数据的内存），里面的元素一开始都没有初始化，之后会逐步被填充。
///
/// 有了这个类型，使用 `MaybeUninit`（表示“可能还没初始化”的类型）缓冲区会更安全，比如可以往缓冲区里
/// 读入数据，而不必先把它初始化。它会记录哪一段元素已经被填充，
/// 以及还没填充的那一段是否已经初始化。
///
/// 总结一下，缓冲区里的内容可以画成这样：
/// ```not_rust
/// [                capacity                ]
/// [ filled | unfilled (may be initialized) ]
/// ```
///
/// `BorrowedBuf` 是围绕着一组已有的元素（或者一块能容纳元素的容量）创建的，创建时要用到一个独占
/// 引用（`&mut`，同一时刻只能有一个的引用）。可以对这个 `BorrowedBuf` 做一些配置（例如使用 `clear` 或 `set_init`），但
/// 不能直接往里面写数据。要往缓冲区里写数据，请用 `unfilled` 创建一个
/// `BorrowedCursor`（游标）。这个游标对缓冲区里还没填充的那部分只有写的权限（你
/// 可以把它想成一个只能写的迭代器）。
///
/// 生命周期（lifetime，引用保持有效的时间段）`'data` 是对底层元素存活时间的一个限制。
///
/// 这个类型最常用来管理字节，但它也能管理任何类型的元素。
pub struct BorrowedBuf<'data, T> {
    /// 缓冲区底层的元素。
    buf: &'data mut [MaybeUninit<T>],
    /// `self.buf` 中已知已经被填充的元素个数。
    filled: usize,
    /// `self.buf` 中整个还没填充的部分是否已经被明确地初始化过。
    init: bool,
}

impl<T> Debug for BorrowedBuf<'_, T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        BorrowedBufDebug { init: self.init, filled: self.filled, capacity: self.capacity() }.fmt(f)
    }
}

struct BorrowedBufDebug {
    init: bool,
    filled: usize,
    capacity: usize,
}

impl Debug for BorrowedBufDebug {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("BorrowedBuf")
            .field("init", &self.init)
            .field("filled", &self.filled)
            .field("capacity", &self.capacity)
            .finish()
    }
}

/// 用一个已经完全初始化的切片创建一个新的 `BorrowedBuf`。
impl<'data, T: Copy> From<&'data mut [T]> for BorrowedBuf<'data, T> {
    #[inline]
    fn from(slice: &'data mut [T]) -> BorrowedBuf<'data, T> {
        BorrowedBuf {
            // SAFETY: no initialized element is ever uninitialized as per `BorrowedBuf`'s invariant
            buf: unsafe { &mut *(slice as *mut [T] as *mut [MaybeUninit<T>]) },
            filled: 0,
            init: true,
        }
    }
}

/// 用一个没有初始化的缓冲区创建一个新的 `BorrowedBuf`。
impl<'data, T: Copy> From<&'data mut [MaybeUninit<T>]> for BorrowedBuf<'data, T> {
    #[inline]
    fn from(buf: &'data mut [MaybeUninit<T>]) -> BorrowedBuf<'data, T> {
        BorrowedBuf { buf, filled: 0, init: false }
    }
}

/// 用一个游标创建一个新的 `BorrowedBuf`。
///
/// 请改用 `BorrowedCursor::with_unfilled_buf`，它是更安全的选择。
impl<'data, T: Copy> From<BorrowedCursor<'data, T>> for BorrowedBuf<'data, T> {
    #[inline]
    fn from(buf: BorrowedCursor<'data, T>) -> BorrowedBuf<'data, T> {
        let filled = buf.filled();
        let init = buf.is_buf_init();
        let len = buf.buf_len();
        BorrowedBuf {
            // SAFETY: no initialized element is ever uninitialized as per `BorrowedBuf`'s
            // invariant, and the cursor holds the unique access to those elements for `'data`
            buf: unsafe { slice::from_raw_parts_mut(buf.buf.as_ptr().add(filled), len - filled) },
            filled: 0,
            init,
        }
    }
}

impl<'data, T> BorrowedBuf<'data, T> {
    /// 返回缓冲区的总容量。
    #[inline]
    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    /// 返回缓冲区中已填充部分的长度。
    #[inline]
    pub fn len(&self) -> usize {
        self.filled
    }

    /// 如果缓冲区已经初始化，返回 `true`。
    #[unstable(feature = "borrowed_buf_init", issue = "160476")]
    #[inline]
    pub fn is_init(&self) -> bool {
        self.init
    }
}

impl<'data, T: Copy> BorrowedBuf<'data, T> {
    /// 返回一个指向缓冲区已填充部分的共享引用。
    #[inline]
    pub fn filled(&self) -> &[T] {
        // SAFETY: We only slice the filled part of the buffer, which is always valid
        unsafe {
            let buf = self.buf.get_unchecked(..self.filled);
            buf.assume_init_ref()
        }
    }

    /// 返回一个指向缓冲区已填充部分的可变引用。
    #[inline]
    pub fn filled_mut(&mut self) -> &mut [T] {
        // SAFETY: We only slice the filled part of the buffer, which is always valid
        unsafe {
            let buf = self.buf.get_unchecked_mut(..self.filled);
            buf.assume_init_mut()
        }
    }

    /// 返回一个指向缓冲区已填充部分的共享引用，并保留它原本的生命周期。
    #[inline]
    pub fn into_filled(self) -> &'data [T] {
        // SAFETY: We only slice the filled part of the buffer, which is always valid
        unsafe {
            let buf = self.buf.get_unchecked(..self.filled);
            buf.assume_init_ref()
        }
    }

    /// 返回一个指向缓冲区已填充部分的可变引用，并保留它原本的生命周期。
    #[inline]
    pub fn into_filled_mut(self) -> &'data mut [T] {
        // SAFETY: We only slice the filled part of the buffer, which is always valid
        unsafe {
            let buf = self.buf.get_unchecked_mut(..self.filled);
            buf.assume_init_mut()
        }
    }

    /// 返回一个用于访问缓冲区未填充部分的游标。
    #[inline]
    pub fn unfilled<'this>(&'this mut self) -> BorrowedCursor<'this, T> {
        let borrowed_buf = NonNull::from_mut(self);
        BorrowedCursor { buf: NonNull::from_mut(self.buf).cast(), borrowed_buf }
    }

    /// 清空缓冲区，把已填充的区域重置为空。
    ///
    /// 缓冲区里的内容不会被修改。
    #[inline]
    pub fn clear(&mut self) -> &mut Self {
        self.filled = 0;
        self
    }

    /// 断言（assert，声明某件事一定成立，不成立就报错）缓冲区未填充的部分已经初始化。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 缓冲区里的所有元素都必须已经初始化。
    #[unstable(feature = "borrowed_buf_init", issue = "160476")]
    #[inline]
    pub unsafe fn set_init(&mut self) -> &mut Self {
        self.init = true;
        self
    }
}

/// 对 [`BorrowedBuf`] 中未填充部分的一种可写视图（view，也就是从另一个角度访问同一块数据的方式）。
///
/// 未填充的部分可能还没有初始化；详情见 [`BorrowedBuf`]。
///
/// 可以用 [`append`](BorrowedCursor::append) 直接往游标里写数据，
/// 也可以间接地写：先取得游标的一部分或全部所对应的一个切片，再往这个切片里写。在后一种
/// （间接的）做法中，调用者必须在写完后调用 [`advance`](BorrowedCursor::advance)，
/// 告诉游标已经写入了多少个元素。
///
/// 元素一旦写入了游标，它们就会成为它底下那个
/// `BorrowedBuf` 已填充部分的一部分，游标再也不能访问或重新写入它们。换句话说，
/// 游标跟踪的是底层 `BorrowedBuf` 里还没填充的那部分。
///
/// 生命周期 `'a` 是对底层缓冲区存活时间的一个限制（这也意味着，按传递关系，它同样是对
/// 那个缓冲区里各个元素存活时间的限制）。
pub struct BorrowedCursor<'a, T> {
    /// 创建这个游标时所用的那个缓冲区里，元素的起始位置。
    /// 安全性不变量（safety invariant，为了保证安全必须始终成立的条件）：它指向 `*borrowed_buf` 的*整个*缓冲区的开头，并且
    /// 对 `(*borrowed_buf).buf.len()` 个元素来说，用它进行读取和写入都是有效的，这样一来
    /// `(*borrowed_buf).filled` 作为下标时总能落在这个缓冲区的范围之内。
    buf: NonNull<MaybeUninit<T>>,
    /// 创建这个游标时所用的缓冲区。
    /// 安全性不变量：
    /// 1. 在上面那个 `buf` 字段还存活期间，被指向者（pointee，也就是指针所指向的那个对象）的拥有者*绝不*会访问 `(*borrowed_buf).buf`，
    ///    因为只要游标还存活，这个对象身上就一直有一个 `&mut` 引用。
    /// 2. 我们保证只访问 `filled` 和 `init` 这两个字段，以及 `buf` 字段的
    ///    元数据（metadata，例如切片的长度这类附带信息），并且只通过 `borrowed_buf` 指针访问，绝不触发对 `buf` 的指针的任何重新标记（retag，
    ///    借用检查模型里给引用重新打标签的动作），因为上面那个 `buf` 字段保存的是对它的再借用（reborrow，
    ///    基于一个引用再借出来的引用），而如果再次去访问它的父对象，对这个再借用来说就是一次来自外部的访问（foreign access）。这也包括：
    ///    不要用 `borrowed_buf` 造出指向整个被指向者的引用，而只能通过
    ///    直接操作指针的方式来访问这几个字段。
    borrowed_buf: NonNull<BorrowedBuf<'a, T>>,
}

// SAFETY: A `BorrowedCursor<'a, T>` is a unique borrow of a `BorrowedBuf<'a, T>`, which is a
// `&'a mut [MaybeUninit<T>]` and two `Copy` fields. The `buf` raw pointer is used like
// `&mut [MaybeUninit<T>]` so `T: Send` -> `Send` and  is: `T: Sync` -> `Sync`, and the
// `borrowed_buf` only touches two `Copy` fields, without depending of `T`.
unsafe impl<T: Send> Send for BorrowedCursor<'_, T> {}
// SAFETY: See the `Send` impl above.
unsafe impl<T: Sync> Sync for BorrowedCursor<'_, T> {}

impl<T> Debug for BorrowedCursor<'_, T> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let buf = BorrowedBufDebug {
            init: self.is_buf_init(),
            filled: self.filled(),
            capacity: self.buf_len(),
        };

        f.debug_struct("BorrowedCursor").field("buf", &buf).finish()
    }
}

// Helpers to access underlying buffer state.
impl<'a, T> BorrowedCursor<'a, T> {
    #[inline]
    fn buf_mut(&mut self) -> &mut [MaybeUninit<T>] {
        let len = self.buf_len();
        // SAFETY: `buf` points to `len` elements that this cursor borrows exclusively.
        unsafe { slice::from_raw_parts_mut(self.buf.as_ptr(), len) }
    }

    #[inline]
    fn buf_len(&self) -> usize {
        // SAFETY: We read just the metadata of `buf` and avoid retagging the reference.
        unsafe {
            let borrowed_buf = self.borrowed_buf.as_ptr();
            let buf_ptr: *const &'a mut [MaybeUninit<T>] = &raw const (*borrowed_buf).buf;
            // Same layout:
            // https://doc.rust-lang.org/reference/type-layout.html#r-layout.pointer.intro
            let buf_ptr: *const *const [MaybeUninit<T>] = buf_ptr.cast();
            let buf: *const [MaybeUninit<T>] = *buf_ptr;
            buf.len()
        }
    }

    #[inline]
    fn unfilled_slice(&mut self) -> &mut [MaybeUninit<T>] {
        let filled = self.filled();
        // SAFETY: always in bounds
        unsafe { self.buf_mut().get_unchecked_mut(filled..) }
    }

    #[inline]
    fn filled(&self) -> usize {
        // SAFETY: We access just `filled` and avoid foreign read on `buf`.
        unsafe { (*self.borrowed_buf.as_ptr()).filled }
    }

    #[inline]
    fn is_buf_init(&self) -> bool {
        // SAFETY: We access just `init` and avoid foreign read on `buf`.
        unsafe { (*self.borrowed_buf.as_ptr()).init }
    }

    /// # <a id="safety"></a>安全要求
    ///
    /// 如果传入的是 `true`，那么游标里的所有元素都必须已经初始化。
    #[inline]
    unsafe fn set_buf_init(&mut self, init: bool) {
        // SAFETY: We access just `init` and avoid foreign read on `buf`.
        unsafe {
            (*self.borrowed_buf.as_ptr()).init = init;
        }
    }

    /// # <a id="safety"></a>安全要求
    ///
    /// 游标接下来的 `n` 个元素必须已经初始化。
    #[inline]
    unsafe fn add_filled(&mut self, n: usize) {
        // SAFETY: We access just `filled` and avoid foreign read on `buf`.
        unsafe {
            (*self.borrowed_buf.as_ptr()).filled += n;
        }
    }
}

impl<'a, T: Copy> BorrowedCursor<'a, T> {
    /// 通过克隆出一个生命周期更短的游标，来对这个游标做再借用（reborrow）。
    ///
    /// 由于游标对它底层的缓冲区保持着独占访问，所以只要新游标还存在，被借用的那个游标就
    /// 无法访问。
    #[inline]
    pub fn reborrow<'this>(&'this mut self) -> BorrowedCursor<'this, T> {
        BorrowedCursor { buf: self.buf, borrowed_buf: self.borrowed_buf }
    }

    /// 返回游标里还可以使用的空间大小。
    #[inline]
    pub fn capacity(&self) -> usize {
        self.buf_len() - self.filled()
    }

    /// 返回已经写入创建这个游标时所用的那个 `BorrowedBuf` 的元素个数。
    ///
    /// 特别地，这个游标的所有再借用共享同一个计数，返回的都是这个数。
    #[inline]
    pub fn written(&self) -> usize {
        self.filled()
    }

    /// 如果缓冲区已经初始化，返回 `true`。
    #[unstable(feature = "borrowed_buf_init", issue = "160476")]
    #[inline]
    pub fn is_init(&self) -> bool {
        self.is_buf_init()
    }

    /// 把缓冲区标记为已经完全初始化。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 游标里的所有元素都必须已经初始化。
    #[unstable(feature = "borrowed_buf_init", issue = "160476")]
    #[inline]
    pub unsafe fn set_init(&mut self) {
        // SAFETY: the caller guarantees that all the elements of the cursor are initialized.
        unsafe { self.set_buf_init(true) }
    }

    /// 返回一个指向整个游标的可变引用。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果游标已经初始化，调用者就不能把游标里的任何元素变回未初始化的状态。
    #[inline]
    pub unsafe fn as_mut(&mut self) -> &mut [MaybeUninit<T>] {
        self.unfilled_slice()
    }

    /// 推进游标，前提是断言已经有 `n` 个元素被填充。
    ///
    /// 推进之后，这 `n` 个元素就不能再通过游标访问了，而只能
    /// 通过底层缓冲区访问。也就是说，缓冲区的已填充部分增加 `n` 个元素，
    /// 而它未填充的部分（以及这个游标的容量）减少 `n` 个元素。
    ///
    /// 如果（从游标的角度看）已经初始化的元素少于 `n` 个，就应该先把 `set_init` 调用
    /// 一遍。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果已经初始化的元素少于 `n` 个，就会 panic（程序报错并中止）。
    #[unstable(feature = "borrowed_buf_init", issue = "160476")]
    #[inline]
    pub fn advance_checked(&mut self, n: usize) -> &mut Self {
        // The subtraction cannot underflow by invariant of this type.
        let init_unfilled = if self.is_buf_init() { self.buf_len() - self.filled() } else { 0 };
        assert!(n <= init_unfilled);

        // SAFETY: the next `n` elements are initialized, as asserted above.
        unsafe { self.advance(n) };
        self
    }

    /// 推进游标，前提是断言已经有 `n` 个元素被填充。
    ///
    /// 推进之后，这 `n` 个元素就不能再通过游标访问了，而只能
    /// 通过底层缓冲区访问。也就是说，缓冲区的已填充部分增加 `n` 个元素，
    /// 而它未填充的部分（以及这个游标的容量）减少 `n` 个元素。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须保证游标的前 `n` 个元素已经初始化。
    #[inline]
    pub unsafe fn advance(&mut self, n: usize) -> &mut Self {
        // SAFETY: the caller guarantees that the first `n` elements of the cursor are initialized.
        unsafe { self.add_filled(n) };
        self
    }

    /// 把元素追加到游标里，并在它的缓冲区中把位置向前推进。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `self.capacity()` 小于 `buf.len()`，就会 panic。
    #[inline]
    pub fn append(&mut self, buf: &[T]) {
        assert!(self.capacity() >= buf.len());

        // SAFETY: we do not de-initialize any of the elements of the slice
        unsafe {
            self.as_mut()[..buf.len()].write_copy_of_slice(buf);
        }

        // SAFETY: these elements have just been initialized.
        unsafe { self.advance(buf.len()) };
    }

    /// 用一个 `BorrowedBuf` 来运行给定的闭包（可以当作值传来传去的函数），这个缓冲区装的是游标中
    /// 还没填充的那部分。
    ///
    /// 这样就能检查之前写进游标的内容了。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果传给闭包的那个 `BorrowedBuf` 被换成了
    /// 另一个，就会 panic。
    pub fn with_unfilled_buf<R>(&mut self, f: impl FnOnce(&mut BorrowedBuf<'_, T>) -> R) -> R {
        let mut buf = BorrowedBuf::from(self.reborrow());
        let prev_ptr = buf.buf as *const _;
        let res = f(&mut buf);

        // Check that the caller didn't replace the `BorrowedBuf`.
        // This is necessary for the safety of the code below: if the check wasn't
        // there, one could mark some elements as initialized even though they aren't.
        assert!(core::ptr::eq(prev_ptr, buf.buf));

        let filled = buf.filled;
        let init = buf.init;

        // Update `init` and `filled` fields with what was written to the buffer.
        // `self.buf.filled` was the starting length of the `BorrowedBuf`.
        //
        // SAFETY: These elements were initialized/filled in the `BorrowedBuf`, and therefore they
        // are initialized/filled in the cursor too, because the buffer wasn't replaced.
        unsafe {
            self.set_buf_init(init);
            self.advance(filled);
        }

        res
    }
}

impl<'a, T: Default + Copy> BorrowedCursor<'a, T> {
    /// 用默认值初始化游标中的所有元素，然后
    /// 把它们返回。
    #[unstable(feature = "borrowed_buf_init", issue = "160476")]
    #[inline]
    pub fn ensure_init(&mut self) -> &mut [T] {
        if !self.is_buf_init() {
            self.unfilled_slice().write_default();
            // SAFETY: buf is now initialized.
            unsafe { self.set_buf_init(true) };
        }

        // SAFETY: these elements have just been initialized if they weren't before
        unsafe { self.unfilled_slice().assume_init_mut() }
    }
}
