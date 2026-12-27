use crate::fmt;
use crate::mem::take;
use crate::ops::{Deref, DerefMut};

cfg_select! {
    any(
        target_family = "unix",
        target_os = "hermit",
        target_os = "solid_asp3",
        target_os = "trusty",
        target_os = "wasi",
        target_os = "web",
    ) => {
        #[path = "io_slice/repr_iovec.rs"]
        mod repr;
    }
    target_os = "windows" => {
        #[path = "io_slice/repr_windows.rs"]
        mod repr;
    }
    target_os = "uefi" => {
        #[path = "io_slice/repr_uefi.rs"]
        mod repr;
    }
    _ => {
        #[path = "io_slice/repr_generic.rs"]
        mod repr;
    }
}

/// 一种缓冲区类型，配合 `Read::read_vectored` 使用。
///
/// 从含义上讲，它只是对 `&mut [u8]` 的一层包装，但它保证与
/// Unix 平台上的 `iovec` 类型以及 `WSABUF` 类型 ABI（编译后的代码如何表示和传递数据的约定）兼容，后者用在
/// Windows 上。
#[stable(feature = "iovec", since = "1.36.0")]
#[repr(transparent)]
pub struct IoSliceMut<'a>(repr::IoSliceMut<'a>);

#[stable(feature = "iovec_send_sync", since = "1.44.0")]
unsafe impl<'a> Send for IoSliceMut<'a> {}

#[stable(feature = "iovec_send_sync", since = "1.44.0")]
unsafe impl<'a> Sync for IoSliceMut<'a> {}

#[stable(feature = "iovec", since = "1.36.0")]
impl<'a> fmt::Debug for IoSliceMut<'a> {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.0.as_slice(), fmt)
    }
}

impl<'a> IoSliceMut<'a> {
    /// 创建一个新的 `IoSliceMut`，它包着一个字节切片。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 在 Windows 上，如果切片大于 4GB，就会 panic。
    #[stable(feature = "iovec", since = "1.36.0")]
    #[rustc_const_unstable(feature = "io_slice_const", issue = "146459")]
    #[inline]
    pub const fn new(buf: &'a mut [u8]) -> IoSliceMut<'a> {
        IoSliceMut(repr::IoSliceMut::new(buf))
    }

    /// 把这个切片的内部游标向前移动。
    ///
    /// 另见 [`IoSliceMut::advance_slices`]，它可以推进
    /// 多个缓冲区的游标。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果试图把游标推进到超出切片末尾的位置，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::io::IoSliceMut;
    /// use std::ops::Deref;
    ///
    /// let mut data = [1; 8];
    /// let mut buf = IoSliceMut::new(&mut data);
    ///
    /// // Mark 3 bytes as read.
    /// buf.advance(3);
    /// assert_eq!(buf.deref(), [1; 5].as_ref());
    /// ```
    #[stable(feature = "io_slice_advance", since = "1.81.0")]
    #[rustc_const_unstable(feature = "io_slice_const", issue = "146459")]
    #[inline]
    pub const fn advance(&mut self, n: usize) {
        self.0.advance(n)
    }

    /// 推进一个由切片组成的切片。
    ///
    /// 它会缩短这个切片，去掉那些已经被完全越过的 `IoSliceMut`。
    /// 如果游标最后停在某个 `IoSliceMut` 的中间，就会修改它，
    /// 让它从游标所在的位置开始。
    ///
    /// 例如，假设我们有一个切片，里面是两个各 8 字节的 `IoSliceMut`，我们推进 10 字节，
    /// 那么结果里只会剩下第二个 `IoSliceMut`，并且它已经推进了 2 字节。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果试图把游标推进到超出这些切片末尾的位置，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::io::IoSliceMut;
    /// use std::ops::Deref;
    ///
    /// let mut buf1 = [1; 8];
    /// let mut buf2 = [2; 16];
    /// let mut buf3 = [3; 8];
    /// let mut bufs = &mut [
    ///     IoSliceMut::new(&mut buf1),
    ///     IoSliceMut::new(&mut buf2),
    ///     IoSliceMut::new(&mut buf3),
    /// ][..];
    ///
    /// // Mark 10 bytes as read.
    /// IoSliceMut::advance_slices(&mut bufs, 10);
    /// assert_eq!(bufs[0].deref(), [2; 14].as_ref());
    /// assert_eq!(bufs[1].deref(), [3; 8].as_ref());
    /// ```
    #[stable(feature = "io_slice_advance", since = "1.81.0")]
    #[inline]
    pub fn advance_slices(bufs: &mut &mut [IoSliceMut<'a>], n: usize) {
        // Number of buffers to remove.
        let mut remove = 0;
        // Remaining length before reaching n.
        let mut left = n;
        for buf in bufs.iter() {
            if let Some(remainder) = left.checked_sub(buf.len()) {
                left = remainder;
                remove += 1;
            } else {
                break;
            }
        }

        *bufs = &mut take(bufs)[remove..];
        if bufs.is_empty() {
            assert!(left == 0, "advancing io slices beyond their length");
        } else {
            bufs[0].advance(left);
        }
    }

    /// 把底层的字节以可变切片的形式取出，并保留原来的生命周期。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(io_slice_as_bytes)]
    /// use std::io::IoSliceMut;
    ///
    /// let mut data = *b"abcdef";
    /// let io_slice = IoSliceMut::new(&mut data);
    /// io_slice.into_slice()[0] = b'A';
    ///
    /// assert_eq!(&data, b"Abcdef");
    /// ```
    #[unstable(feature = "io_slice_as_bytes", issue = "132818")]
    pub const fn into_slice(self) -> &'a mut [u8] {
        self.0.into_slice()
    }
}

#[stable(feature = "iovec", since = "1.36.0")]
impl<'a> Deref for IoSliceMut<'a> {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

#[stable(feature = "iovec", since = "1.36.0")]
impl<'a> DerefMut for IoSliceMut<'a> {
    #[inline]
    fn deref_mut(&mut self) -> &mut [u8] {
        self.0.as_mut_slice()
    }
}

/// 一种缓冲区类型，配合 `Write::write_vectored` 使用。
///
/// 从含义上讲，它只是对 `&[u8]` 的一层包装，但它保证与
/// Unix 平台上的 `iovec` 类型以及 `WSABUF` 类型 ABI（编译后的代码如何表示和传递数据的约定）兼容，后者用在
/// Windows 上。
#[stable(feature = "iovec", since = "1.36.0")]
#[derive(Copy, Clone)]
#[repr(transparent)]
pub struct IoSlice<'a>(repr::IoSlice<'a>);

#[stable(feature = "iovec_send_sync", since = "1.44.0")]
unsafe impl<'a> Send for IoSlice<'a> {}

#[stable(feature = "iovec_send_sync", since = "1.44.0")]
unsafe impl<'a> Sync for IoSlice<'a> {}

#[stable(feature = "iovec", since = "1.36.0")]
impl<'a> fmt::Debug for IoSlice<'a> {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.0.as_slice(), fmt)
    }
}

impl<'a> IoSlice<'a> {
    /// 创建一个新的 `IoSlice`，它包着一个字节切片。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 在 Windows 上，如果切片大于 4GB，就会 panic。
    #[stable(feature = "iovec", since = "1.36.0")]
    #[rustc_const_unstable(feature = "io_slice_const", issue = "146459")]
    #[must_use]
    #[inline]
    pub const fn new(buf: &'a [u8]) -> IoSlice<'a> {
        IoSlice(repr::IoSlice::new(buf))
    }

    /// 把这个切片的内部游标向前移动。
    ///
    /// 另见 [`IoSlice::advance_slices`]，它可以推进多个
    /// 缓冲区的游标。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果试图把游标推进到超出切片末尾的位置，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::io::IoSlice;
    /// use std::ops::Deref;
    ///
    /// let data = [1; 8];
    /// let mut buf = IoSlice::new(&data);
    ///
    /// // Mark 3 bytes as read.
    /// buf.advance(3);
    /// assert_eq!(buf.deref(), [1; 5].as_ref());
    /// ```
    #[stable(feature = "io_slice_advance", since = "1.81.0")]
    #[rustc_const_unstable(feature = "io_slice_const", issue = "146459")]
    #[inline]
    pub const fn advance(&mut self, n: usize) {
        self.0.advance(n)
    }

    /// 推进一个由切片组成的切片。
    ///
    /// 它会缩短这个切片，去掉那些已经被完全越过的 `IoSlice`。
    /// 如果游标最后停在某个 `IoSlice` 的中间，就会修改它，
    /// 让它从游标所在的位置开始。
    ///
    /// 例如，假设我们有一个切片，里面是两个各 8 字节的 `IoSlice`，我们推进 10 字节，
    /// 那么结果里只会剩下第二个 `IoSlice`，并且它已经推进了 2 字节。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果试图把游标推进到超出这些切片末尾的位置，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::io::IoSlice;
    /// use std::ops::Deref;
    ///
    /// let buf1 = [1; 8];
    /// let buf2 = [2; 16];
    /// let buf3 = [3; 8];
    /// let mut bufs = &mut [
    ///     IoSlice::new(&buf1),
    ///     IoSlice::new(&buf2),
    ///     IoSlice::new(&buf3),
    /// ][..];
    ///
    /// // Mark 10 bytes as written.
    /// IoSlice::advance_slices(&mut bufs, 10);
    /// assert_eq!(bufs[0].deref(), [2; 14].as_ref());
    /// assert_eq!(bufs[1].deref(), [3; 8].as_ref());
    #[stable(feature = "io_slice_advance", since = "1.81.0")]
    #[inline]
    pub fn advance_slices(bufs: &mut &mut [IoSlice<'a>], n: usize) {
        // Number of buffers to remove.
        let mut remove = 0;
        // Remaining length before reaching n. This prevents overflow
        // that could happen if the length of slices in `bufs` were instead
        // accumulated. Those slice may be aliased and, if they are large
        // enough, their added length may overflow a `usize`.
        let mut left = n;
        for buf in bufs.iter() {
            if let Some(remainder) = left.checked_sub(buf.len()) {
                left = remainder;
                remove += 1;
            } else {
                break;
            }
        }

        *bufs = &mut take(bufs)[remove..];
        if bufs.is_empty() {
            assert!(left == 0, "advancing io slices beyond their length");
        } else {
            bufs[0].advance(left);
        }
    }

    /// 把底层的字节以切片的形式取出，并保留原来的生命周期。
    ///
    /// 这个方法不会从 `self` 借用，所以限制比调用
    /// `.deref()` 更少，因为后者会借用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(io_slice_as_bytes)]
    /// use std::io::IoSlice;
    ///
    /// let data = b"abcdef";
    ///
    /// let mut io_slice = IoSlice::new(data);
    /// let tail = &io_slice.as_slice()[3..];
    ///
    /// // This works because `tail` doesn't borrow `io_slice`
    /// io_slice = IoSlice::new(tail);
    ///
    /// assert_eq!(io_slice.as_slice(), b"def");
    /// ```
    #[unstable(feature = "io_slice_as_bytes", issue = "132818")]
    pub const fn as_slice(self) -> &'a [u8] {
        self.0.as_slice()
    }
}

#[stable(feature = "iovec", since = "1.36.0")]
impl<'a> Deref for IoSlice<'a> {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        self.0.as_slice()
    }
}
