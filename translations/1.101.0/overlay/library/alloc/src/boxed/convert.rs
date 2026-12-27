use core::any::Any;
use core::error::Error;
#[cfg(not(no_global_oom_handling))]
use core::fmt;
use core::pin::Pin;

use crate::alloc::{Allocator, StaticAllocator};
#[cfg(not(no_global_oom_handling))]
use crate::borrow::Cow;
use crate::boxed::Box;
#[cfg(not(no_global_oom_handling))]
use crate::string::String;
#[cfg(not(no_global_oom_handling))]
use crate::vec::Vec;

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "from_for_ptrs", since = "1.6.0")]
impl<T> From<T> for Box<T> {
    /// 把一个 `T` 转成 `Box<T>`。
    ///
    /// 转换时会在堆（按需申请内存的区域）上分配内存，并把 `t` 从栈
    /// 移进去。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// let x = 5;
    /// let boxed = Box::new(5);
    ///
    /// assert_eq!(Box::from(x), boxed);
    /// ```
    fn from(t: T) -> Self {
        Box::new(t)
    }
}

#[stable(feature = "pin", since = "1.33.0")]
impl<T: ?Sized, A: Allocator> From<Box<T, A>> for Pin<Box<T, A>>
where
    A: StaticAllocator,
{
    /// 把 `Box<T>` 转成 `Pin<Box<T>>`。如果 `T` 没有实现 [`Unpin`]（即使固定后也允许移动的标记），
    /// `*boxed` 就会被固定在内存中的同一个位置，不能再移动。
    ///
    /// 这个转换不会在堆上分配内存，而且会在原处完成。
    ///
    /// 也可以通过 [`Box::into_pin`] 来转换。
    ///
    /// 创建并固定一个 `Box`，写成 <code><Pin<Box\<T>>>::from([Box::new]\(x))</code>
    /// 也可以用更简短的写法 <code>[Box::pin]\(x)</code>。
    /// 如果你已经有一个 `Box<T>`，或者想使用这个 `From` 实现
    /// 用不同于 [`Box::new`] 的方式创建并固定一个 `Box`。
    fn from(boxed: Box<T, A>) -> Self {
        Box::into_pin(boxed)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "box_from_slice", since = "1.17.0")]
impl<T: Clone> From<&[T]> for Box<[T]> {
    /// 把 `&[T]` 转成 `Box<[T]>`。
    ///
    /// 转换时会在堆（按需申请内存的区域）上分配内存，
    /// 并复制 `slice` 及其中的内容。
    ///
    /// # <a id="examples"></a>示例
    /// ```rust
    /// // create a &[u8] which will be used to create a Box<[u8]>
    /// let slice: &[u8] = &[104, 101, 108, 108, 111];
    /// let boxed_slice: Box<[u8]> = Box::from(slice);
    ///
    /// println!("{boxed_slice:?}");
    /// ```
    #[inline]
    fn from(slice: &[T]) -> Box<[T]> {
        Box::clone_from_ref(slice)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "box_from_mut_slice", since = "1.84.0")]
impl<T: Clone> From<&mut [T]> for Box<[T]> {
    /// 把 `&mut [T]` 转成 `Box<[T]>`。
    ///
    /// 转换时会在堆（按需申请内存的区域）上分配内存，
    /// 并复制 `slice` 及其中的内容。
    ///
    /// # <a id="examples"></a>示例
    /// ```rust
    /// // create a &mut [u8] which will be used to create a Box<[u8]>
    /// let mut array = [104, 101, 108, 108, 111];
    /// let slice: &mut [u8] = &mut array;
    /// let boxed_slice: Box<[u8]> = Box::from(slice);
    ///
    /// println!("{boxed_slice:?}");
    /// ```
    #[inline]
    fn from(slice: &mut [T]) -> Box<[T]> {
        Self::from(&*slice)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "box_from_cow", since = "1.45.0")]
impl<T: Clone> From<Cow<'_, [T]>> for Box<[T]> {
    /// 把 `Cow<'_, [T]>` 转成 `Box<[T]>`。
    ///
    /// 如果 `cow` 是 `Cow::Borrowed` 变体（几种取值情况中的一种），这个
    /// 转换会在堆（按需申请内存的区域）上分配内存，并复制
    /// 原切片。否则，会尝试复用自有
    /// `Vec` 的内存。
    #[inline]
    fn from(cow: Cow<'_, [T]>) -> Box<[T]> {
        match cow {
            Cow::Borrowed(slice) => Box::from(slice),
            Cow::Owned(slice) => Box::from(slice),
        }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "box_from_slice", since = "1.17.0")]
impl From<&str> for Box<str> {
    /// 把 `&str` 转成 `Box<str>`。
    ///
    /// 转换时会在堆（按需申请内存的区域）上分配内存，
    /// 并复制 `s`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// let boxed: Box<str> = Box::from("hello");
    /// println!("{boxed}");
    /// ```
    #[inline]
    fn from(s: &str) -> Box<str> {
        Box::clone_from_ref(s)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "box_from_mut_slice", since = "1.84.0")]
impl From<&mut str> for Box<str> {
    /// 把 `&mut str` 转成 `Box<str>`。
    ///
    /// 转换时会在堆（按需申请内存的区域）上分配内存，
    /// 并复制 `s`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// let mut original = String::from("hello");
    /// let original: &mut str = &mut original;
    /// let boxed: Box<str> = Box::from(original);
    /// println!("{boxed}");
    /// ```
    #[inline]
    fn from(s: &mut str) -> Box<str> {
        Self::from(&*s)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "box_from_cow", since = "1.45.0")]
impl From<Cow<'_, str>> for Box<str> {
    /// 把 `Cow<'_, str>` 转成 `Box<str>`。
    ///
    /// 如果 `cow` 是 `Cow::Borrowed` 变体，这个
    /// 转换会在堆（按需申请内存的区域）上分配内存，并复制
    /// 底层的 `str`。否则，会尝试复用自有
    /// `String` 的内存。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// use std::borrow::Cow;
    ///
    /// let unboxed = Cow::Borrowed("hello");
    /// let boxed: Box<str> = Box::from(unboxed);
    /// println!("{boxed}");
    /// ```
    ///
    /// ```rust
    /// # use std::borrow::Cow;
    /// let unboxed = Cow::Owned("hello".to_string());
    /// let boxed: Box<str> = Box::from(unboxed);
    /// println!("{boxed}");
    /// ```
    #[inline]
    fn from(cow: Cow<'_, str>) -> Box<str> {
        match cow {
            Cow::Borrowed(s) => Box::from(s),
            Cow::Owned(s) => Box::from(s),
        }
    }
}

#[stable(feature = "boxed_str_conv", since = "1.19.0")]
impl<A: Allocator> From<Box<str, A>> for Box<[u8], A> {
    /// 把 `Box<str>` 转成 `Box<[u8]>`。
    ///
    /// 这个转换不会在堆上分配内存，而且会在原处完成。
    ///
    /// # <a id="examples"></a>示例
    /// ```rust
    /// // create a Box<str> which will be used to create a Box<[u8]>
    /// let boxed: Box<str> = Box::from("hello");
    /// let boxed_str: Box<[u8]> = Box::from(boxed);
    ///
    /// // create a &[u8] which will be used to create a Box<[u8]>
    /// let slice: &[u8] = &[104, 101, 108, 108, 111];
    /// let boxed_slice = Box::from(slice);
    ///
    /// assert_eq!(boxed_slice, boxed_str);
    /// ```
    #[inline]
    fn from(s: Box<str, A>) -> Self {
        let (raw, alloc) = Box::into_raw_with_allocator(s);
        // SAFETY: All `str`s are also valid if reinterpreted as `[u8]`s.
        unsafe { Box::from_raw_in(raw as *mut [u8], alloc) }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "box_from_array", since = "1.45.0")]
impl<T, const N: usize> From<[T; N]> for Box<[T]> {
    /// 把 `[T; N]` 转成 `Box<[T]>`。
    ///
    /// 这个转换会把数组移到新分配的堆内存里。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// let boxed: Box<[u8]> = Box::from([4, 2]);
    /// println!("{boxed:?}");
    /// ```
    fn from(array: [T; N]) -> Box<[T]> {
        Box::new(array)
    }
}

/// 把盒装切片（用盒子管理的一段连续数据）转成盒装数组。
///
/// # <a id="safety"></a>安全要求
///
/// `boxed_slice.len()` 必须恰好等于 `N`。
unsafe fn boxed_slice_as_array_unchecked<T, A: Allocator, const N: usize>(
    boxed_slice: Box<[T], A>,
) -> Box<[T; N], A> {
    debug_assert_eq!(boxed_slice.len(), N);

    // SAFETY: Caller ensures that the length is correct.
    unsafe { Box::cast_unchecked(boxed_slice) }
}

#[stable(feature = "boxed_slice_try_from", since = "1.43.0")]
impl<T, const N: usize, A: Allocator> TryFrom<Box<[T], A>> for Box<[T; N], A> {
    type Error = Box<[T], A>;

    /// 尝试把 `Box<[T]>` 转成 `Box<[T; N]>`。
    ///
    /// 转换会在原处完成，不需要
    /// 分配新的内存。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果长度不符合要求，就把原来的 `Box<[T]>` 放进 `Err` 变体返回。
    /// 也就是说，`boxed_slice.len()` 不等于 `N`。
    fn try_from(boxed_slice: Box<[T], A>) -> Result<Self, Self::Error> {
        if boxed_slice.len() == N {
            // SAFETY: Checked length.
            Ok(unsafe { boxed_slice_as_array_unchecked(boxed_slice) })
        } else {
            Err(boxed_slice)
        }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "boxed_array_try_from_vec", since = "1.66.0")]
impl<T, const N: usize, A: Allocator> TryFrom<Vec<T, A>> for Box<[T; N], A> {
    type Error = Vec<T, A>;

    /// 尝试把 `Vec<T>` 转成 `Box<[T; N]>`。
    ///
    /// 关于内存分配的行为，见 [`Vec::into_boxed_slice`]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果长度不符合要求，就把原来的 `Vec<T>` 放进 `Err` 变体返回。
    /// 也就是说，`vec.len()` 不等于 `N`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 可以用 [`vec!`] 在堆上创建一个数组：
    ///
    /// ```
    /// let state: Box<[f32; 100]> = vec![1.0; 100].try_into().unwrap();
    /// assert_eq!(state.len(), 100);
    /// ```
    fn try_from(vec: Vec<T, A>) -> Result<Self, Self::Error> {
        if vec.len() == N {
            let boxed_slice = vec.into_boxed_slice();
            // SAFETY: Checked length.
            Ok(unsafe { boxed_slice_as_array_unchecked(boxed_slice) })
        } else {
            Err(vec)
        }
    }
}

impl<T: ?Sized + 'static, A: Allocator> Box<T, A> {
    fn downcast_any<Dst: 'static>(this: Self) -> Result<Box<Dst, A>, Self> {
        if T::type_id(&this) == core::any::TypeId::of::<Dst>() {
            // SAFETY: The type is correct
            Ok(unsafe { Self::cast_unchecked(this) })
        } else {
            Err(this)
        }
    }
}
impl<T: ?Sized, A: Allocator> Box<T, A> {
    /// 通过先把盒子转成裸指针（不带普通引用的安全保证的指针），再转回来，来转换盒子的类型。至于这
    /// 在当前情境里具体是什么意思，取决于使用场景。
    unsafe fn cast_unchecked<Dst>(this: Self) -> Box<Dst, A> {
        // SAFETY: Caller ensures the cast is correct
        unsafe {
            let (raw, alloc) = Box::into_raw_with_allocator(this);
            Box::from_raw_in(raw.cast(), alloc)
        }
    }
}

impl<A: Allocator> Box<dyn Any, A> {
    /// 尝试把盒子里的值转换为某个具体类型（而不是只知道它满足哪些约定的动态类型）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    ///
    /// fn print_if_string(value: Box<dyn Any>) {
    ///     if let Ok(string) = value.downcast::<String>() {
    ///         println!("String ({}): {}", string.len(), string);
    ///     }
    /// }
    ///
    /// let my_string = "Hello World".to_string();
    /// print_if_string(Box::new(my_string));
    /// print_if_string(Box::new(0i8));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn downcast<T: Any>(self) -> Result<Box<T, A>, Self> {
        Self::downcast_any(self)
    }

    /// 把盒子里的值转换为某个具体类型（而不是只知道它满足哪些约定的动态类型）。
    ///
    /// 想找安全的替代方法，请看 [`downcast`]（把动态类型还原成具体类型）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(downcast_unchecked)]
    ///
    /// use std::any::Any;
    ///
    /// let x: Box<dyn Any> = Box::new(1_usize);
    ///
    /// unsafe {
    ///     assert_eq!(*x.downcast_unchecked::<usize>(), 1);
    /// }
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 里面的值必须属于 `T` 类型。用错误的类型调用这个方法
    /// 会导致*未定义行为*（Rust 不规定会发生什么）。
    ///
    /// [`downcast`]: Self::downcast
    #[inline]
    #[unstable(feature = "downcast_unchecked", issue = "90850")]
    pub unsafe fn downcast_unchecked<T: Any>(self) -> Box<T, A> {
        debug_assert!(self.is::<T>());
        // SAFETY: Caller ensures the type is correct.
        unsafe { Self::cast_unchecked(self) }
    }
}

impl<A: Allocator> Box<dyn Any + Send, A> {
    /// 尝试把盒子里的值转换为某个具体类型（而不是只知道它满足哪些约定的动态类型）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    ///
    /// fn print_if_string(value: Box<dyn Any + Send>) {
    ///     if let Ok(string) = value.downcast::<String>() {
    ///         println!("String ({}): {}", string.len(), string);
    ///     }
    /// }
    ///
    /// let my_string = "Hello World".to_string();
    /// print_if_string(Box::new(my_string));
    /// print_if_string(Box::new(0i8));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn downcast<T: Any>(self) -> Result<Box<T, A>, Self> {
        Self::downcast_any(self)
    }

    /// 把盒子里的值转换为某个具体类型（而不是只知道它满足哪些约定的动态类型）。
    ///
    /// 想找安全的替代方法，请看 [`downcast`]（把动态类型还原成具体类型）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(downcast_unchecked)]
    ///
    /// use std::any::Any;
    ///
    /// let x: Box<dyn Any + Send> = Box::new(1_usize);
    ///
    /// unsafe {
    ///     assert_eq!(*x.downcast_unchecked::<usize>(), 1);
    /// }
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 里面的值必须属于 `T` 类型。用错误的类型调用这个方法
    /// 会导致*未定义行为*（Rust 不规定会发生什么）。
    ///
    /// [`downcast`]: Self::downcast
    #[inline]
    #[unstable(feature = "downcast_unchecked", issue = "90850")]
    pub unsafe fn downcast_unchecked<T: Any>(self) -> Box<T, A> {
        debug_assert!(self.is::<T>());
        // SAFETY: Caller ensures the type is correct.
        unsafe { Self::cast_unchecked(self) }
    }
}

impl<A: Allocator> Box<dyn Any + Send + Sync, A> {
    /// 尝试把盒子里的值转换为某个具体类型（而不是只知道它满足哪些约定的动态类型）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::any::Any;
    ///
    /// fn print_if_string(value: Box<dyn Any + Send + Sync>) {
    ///     if let Ok(string) = value.downcast::<String>() {
    ///         println!("String ({}): {}", string.len(), string);
    ///     }
    /// }
    ///
    /// let my_string = "Hello World".to_string();
    /// print_if_string(Box::new(my_string));
    /// print_if_string(Box::new(0i8));
    /// ```
    #[inline]
    #[stable(feature = "box_send_sync_any_downcast", since = "1.51.0")]
    pub fn downcast<T: Any>(self) -> Result<Box<T, A>, Self> {
        Self::downcast_any(self)
    }

    /// 把盒子里的值转换为某个具体类型（而不是只知道它满足哪些约定的动态类型）。
    ///
    /// 想找安全的替代方法，请看 [`downcast`]（把动态类型还原成具体类型）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(downcast_unchecked)]
    ///
    /// use std::any::Any;
    ///
    /// let x: Box<dyn Any + Send + Sync> = Box::new(1_usize);
    ///
    /// unsafe {
    ///     assert_eq!(*x.downcast_unchecked::<usize>(), 1);
    /// }
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 里面的值必须属于 `T` 类型。用错误的类型调用这个方法
    /// 会导致*未定义行为*（Rust 不规定会发生什么）。
    ///
    /// [`downcast`]: Self::downcast
    #[inline]
    #[unstable(feature = "downcast_unchecked", issue = "90850")]
    pub unsafe fn downcast_unchecked<T: Any>(self) -> Box<T, A> {
        debug_assert!(self.is::<T>());
        // SAFETY: Caller ensures the type is correct.
        unsafe { Self::cast_unchecked(self) }
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, E: Error + 'a> From<E> for Box<dyn Error + 'a> {
    /// 把实现了 [`Error`] trait（描述错误的约定）的类型，转换为装有动态 [`Error`] 类型（运行时才确定具体类型）的盒子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::error::Error;
    /// use std::fmt;
    ///
    /// #[derive(Debug)]
    /// struct AnError;
    ///
    /// impl fmt::Display for AnError {
    ///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    ///         write!(f, "An error")
    ///     }
    /// }
    ///
    /// impl Error for AnError {}
    ///
    /// let an_error = AnError;
    /// assert!(0 == size_of_val(&an_error));
    /// let a_boxed_error = Box::<dyn Error>::from(an_error);
    /// assert!(size_of::<Box<dyn Error>>() == size_of_val(&a_boxed_error))
    /// ```
    fn from(err: E) -> Box<dyn Error + 'a> {
        Box::new(err)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, E: Error + Send + Sync + 'a> From<E> for Box<dyn Error + Send + Sync + 'a> {
    /// 把实现了 [`Error`]、[`Send`]（可以在线程间转移）和 [`Sync`]（可以在线程间安全共享）的类型，转换为装有
    /// 动态 [`Error`]、[`Send`] 和 [`Sync`] 类型的盒子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::error::Error;
    /// use std::fmt;
    ///
    /// #[derive(Debug)]
    /// struct AnError;
    ///
    /// impl fmt::Display for AnError {
    ///     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    ///         write!(f, "An error")
    ///     }
    /// }
    ///
    /// impl Error for AnError {}
    ///
    /// unsafe impl Send for AnError {}
    ///
    /// unsafe impl Sync for AnError {}
    ///
    /// let an_error = AnError;
    /// assert!(0 == size_of_val(&an_error));
    /// let a_boxed_error = Box::<dyn Error + Send + Sync>::from(an_error);
    /// assert!(
    ///     size_of::<Box<dyn Error + Send + Sync>>() == size_of_val(&a_boxed_error))
    /// ```
    fn from(err: E) -> Box<dyn Error + Send + Sync + 'a> {
        Box::new(err)
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> From<String> for Box<dyn Error + Send + Sync + 'a> {
    /// 把 [`String`] 转成装有动态 [`Error`]、[`Send`] 和 [`Sync`] 类型的盒子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::error::Error;
    ///
    /// let a_string_error = "a string error".to_string();
    /// let a_boxed_error = Box::<dyn Error + Send + Sync>::from(a_string_error);
    /// assert!(
    ///     size_of::<Box<dyn Error + Send + Sync>>() == size_of_val(&a_boxed_error))
    /// ```
    #[inline]
    fn from(err: String) -> Box<dyn Error + Send + Sync + 'a> {
        struct StringError(String);

        impl Error for StringError {}

        impl fmt::Display for StringError {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }

        // Purposefully skip printing "StringError(..)"
        impl fmt::Debug for StringError {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Debug::fmt(&self.0, f)
            }
        }

        Box::new(StringError(err))
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "string_box_error", since = "1.6.0")]
impl<'a> From<String> for Box<dyn Error + 'a> {
    /// 把 [`String`] 转成装有动态 [`Error`] 类型的盒子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::error::Error;
    ///
    /// let a_string_error = "a string error".to_string();
    /// let a_boxed_error = Box::<dyn Error>::from(a_string_error);
    /// assert!(size_of::<Box<dyn Error>>() == size_of_val(&a_boxed_error))
    /// ```
    fn from(str_err: String) -> Box<dyn Error + 'a> {
        let err1: Box<dyn Error + Send + Sync> = From::from(str_err);
        let err2: Box<dyn Error> = err1;
        err2
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "rust1", since = "1.0.0")]
impl<'a> From<&str> for Box<dyn Error + Send + Sync + 'a> {
    /// 把 [`str`] 转成装有动态 [`Error`]、[`Send`] 和 [`Sync`] 类型的盒子。
    ///
    /// [`str`]: prim@str
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::error::Error;
    ///
    /// let a_str_error = "a str error";
    /// let a_boxed_error = Box::<dyn Error + Send + Sync>::from(a_str_error);
    /// assert!(
    ///     size_of::<Box<dyn Error + Send + Sync>>() == size_of_val(&a_boxed_error))
    /// ```
    #[inline]
    fn from(err: &str) -> Box<dyn Error + Send + Sync + 'a> {
        From::from(String::from(err))
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "string_box_error", since = "1.6.0")]
impl<'a> From<&str> for Box<dyn Error + 'a> {
    /// 把 [`str`] 转成装有动态 [`Error`] 类型的盒子。
    ///
    /// [`str`]: prim@str
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::error::Error;
    ///
    /// let a_str_error = "a str error";
    /// let a_boxed_error = Box::<dyn Error>::from(a_str_error);
    /// assert!(size_of::<Box<dyn Error>>() == size_of_val(&a_boxed_error))
    /// ```
    fn from(err: &str) -> Box<dyn Error + 'a> {
        From::from(String::from(err))
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "cow_box_error", since = "1.22.0")]
impl<'a, 'b> From<Cow<'b, str>> for Box<dyn Error + Send + Sync + 'a> {
    /// 把 [`Cow`] 转成装有动态 [`Error`]、[`Send`] 和 [`Sync`] 类型的盒子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::error::Error;
    /// use std::borrow::Cow;
    ///
    /// let a_cow_str_error = Cow::from("a str error");
    /// let a_boxed_error = Box::<dyn Error + Send + Sync>::from(a_cow_str_error);
    /// assert!(
    ///     size_of::<Box<dyn Error + Send + Sync>>() == size_of_val(&a_boxed_error))
    /// ```
    fn from(err: Cow<'b, str>) -> Box<dyn Error + Send + Sync + 'a> {
        From::from(String::from(err))
    }
}

#[cfg(not(no_global_oom_handling))]
#[stable(feature = "cow_box_error", since = "1.22.0")]
impl<'a, 'b> From<Cow<'b, str>> for Box<dyn Error + 'a> {
    /// 把 [`Cow`] 转成装有动态 [`Error`] 类型的盒子。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::error::Error;
    /// use std::borrow::Cow;
    ///
    /// let a_cow_str_error = Cow::from("a str error");
    /// let a_boxed_error = Box::<dyn Error>::from(a_cow_str_error);
    /// assert!(size_of::<Box<dyn Error>>() == size_of_val(&a_boxed_error))
    /// ```
    fn from(err: Cow<'b, str>) -> Box<dyn Error + 'a> {
        From::from(String::from(err))
    }
}

impl<T: Error + ?Sized + 'static, A: Allocator> Box<T, A> {
    fn downcast_error<Dst: 'static>(this: Self) -> Result<Box<Dst, A>, Self> {
        if core::error::error_type_id::<T>(&this) == core::any::TypeId::of::<Dst>() {
            // SAFETY: The type is correct
            Ok(unsafe { Self::cast_unchecked(this) })
        } else {
            Err(this)
        }
    }
}

impl dyn Error {
    /// 尝试把盒子里的值转换为某个具体类型（而不是只知道它满足哪些约定的动态类型）。
    #[inline]
    #[stable(feature = "error_downcast", since = "1.3.0")]
    #[rustc_allow_incoherent_impl]
    pub fn downcast<T: Error + 'static>(self: Box<Self>) -> Result<Box<T>, Box<dyn Error>> {
        Box::downcast_error(self)
    }
}

impl dyn Error + Send {
    /// 尝试把盒子里的值转换为某个具体类型（而不是只知道它满足哪些约定的动态类型）。
    #[inline]
    #[stable(feature = "error_downcast", since = "1.3.0")]
    #[rustc_allow_incoherent_impl]
    pub fn downcast<T: Error + 'static>(self: Box<Self>) -> Result<Box<T>, Box<dyn Error + Send>> {
        Box::downcast_error(self)
    }
}

impl dyn Error + Send + Sync {
    /// 尝试把盒子里的值转换为某个具体类型（而不是只知道它满足哪些约定的动态类型）。
    #[inline]
    #[stable(feature = "error_downcast", since = "1.3.0")]
    #[rustc_allow_incoherent_impl]
    pub fn downcast<T: Error + 'static>(self: Box<Self>) -> Result<Box<T>, Box<Self>> {
        Box::downcast_error(self)
    }
}
