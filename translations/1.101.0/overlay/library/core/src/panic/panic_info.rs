use crate::fmt::{self, Display};
use crate::panic::Location;

/// 一个提供关于某个 panic 的信息的结构体。
///
/// `PanicInfo` 结构体会被传给由 `#[panic_handler]` 定义的 panic 处理函数。
///
/// 关于 `std` 中 panic 钩子机制所用的类型，请看 [`std::panic::PanicHookInfo`]。
///
/// [`std::panic::PanicHookInfo`]: ../../std/panic/struct.PanicHookInfo.html
#[lang = "panic_info"]
#[stable(feature = "panic_hooks", since = "1.10.0")]
#[derive(Debug)]
pub struct PanicInfo<'a> {
    message: &'a fmt::Arguments<'a>,
    location: &'static Location<'static>,
    can_unwind: bool,
    force_no_backtrace: bool,
}

/// 传给 `panic!()` 宏的一条消息。
///
/// 这个类型的 [`Display`] 实现会用传给
/// `panic!()` 宏的参数格式化这条消息。
///
/// 请看 [`PanicInfo::message`]。
#[stable(feature = "panic_info_message", since = "1.81.0")]
pub struct PanicMessage<'a> {
    message: &'a fmt::Arguments<'a>,
}

impl<'a> PanicInfo<'a> {
    #[inline]
    pub(crate) fn new(
        message: &'a fmt::Arguments<'a>,
        location: &'static Location<'static>,
        can_unwind: bool,
        force_no_backtrace: bool,
    ) -> Self {
        PanicInfo { location, message, can_unwind, force_no_backtrace }
    }

    /// 传给 `panic!` 宏的消息。
    ///
    /// # <a id="example"></a>示例
    ///
    /// 这个方法返回的类型实现了 `Display`，所以它可以
    /// 被直接传给 [`write!()`] 及类似的宏。
    ///
    /// [`write!()`]: core::write
    ///
    /// ```ignore (no_std)
    /// #[panic_handler]
    /// fn panic_handler(panic_info: &PanicInfo<'_>) -> ! {
    ///     write!(DEBUG_OUTPUT, "panicked: {}", panic_info.message());
    ///     loop {}
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "panic_info_message", since = "1.81.0")]
    pub fn message(&self) -> PanicMessage<'_> {
        PanicMessage { message: self.message }
    }

    /// 返回关于 panic 发生源头的位置的信息，
    /// 如果可用的话。
    ///
    /// 这个方法目前总是返回 [`Some`]，但在将来的版本中
    /// 这可能会改变。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```ignore (no_std)
    /// #[panic_handler]
    /// fn panic_handler(panic_info: &PanicInfo<'_>) -> ! {
    ///     if let Some(location) = panic_info.location() {
    ///         write!(DEBUG_OUTPUT, "panicked at {}", location);
    ///     } else {
    ///         write!(DEBUG_OUTPUT, "panicked at unknown location");
    ///     }
    ///     loop {}
    /// }
    /// ```
    #[must_use]
    #[stable(feature = "panic_hooks", since = "1.10.0")]
    pub fn location(&self) -> Option<&'static Location<'static>> {
        // NOTE: If this is changed to sometimes return None,
        // deal with that case in std::panicking::panic_handler and core::panicking::panic_fmt.
        Some(self.location)
    }

    /// 返回和这个 panic 相关的有效载荷。
    ///
    /// 对于这个类型 `core::panic::PanicInfo`，这个方法永远不会返回任何有用的东西。
    /// 它的存在只是为了和 [`std::panic::PanicHookInfo`] 兼容，
    /// 它曾经是同一个类型。
    ///
    /// 请看 [`std::panic::PanicHookInfo::payload`]。
    ///
    /// [`std::panic::PanicHookInfo`]: ../../std/panic/struct.PanicHookInfo.html
    /// [`std::panic::PanicHookInfo::payload`]: ../../std/panic/struct.PanicHookInfo.html#method.payload
    #[deprecated(since = "1.81.0", note = "this never returns anything useful")]
    #[stable(feature = "panic_hooks", since = "1.10.0")]
    #[allow(deprecated)]
    pub fn payload(&self) -> &(dyn crate::any::Any + Send) {
        struct NoPayload;
        &NoPayload
    }

    /// 返回 panic 处理函数是否被允许从
    /// panic 发生的位置展开栈。
    ///
    /// 对于大多数种类的 panic，这是 true，除了那些
    /// 试图从一个 `Drop` 实现或一个 ABI 不支持展开的函数
    /// 中展开出去导致的 panic。
    ///
    /// 即使这个函数返回 false，panic 处理函数展开也是
    /// 安全的，不过这只会导致 panic 处理函数被
    /// 再次被调用。
    #[must_use]
    #[unstable(feature = "panic_can_unwind", issue = "92988")]
    pub fn can_unwind(&self) -> bool {
        self.can_unwind
    }

    #[unstable(
        feature = "panic_internals",
        reason = "internal details of the implementation of the `panic!` and related macros",
        issue = "none"
    )]
    #[doc(hidden)]
    #[inline]
    pub fn force_no_backtrace(&self) -> bool {
        self.force_no_backtrace
    }
}

#[stable(feature = "panic_hook_display", since = "1.26.0")]
impl Display for PanicInfo<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("panicked at ")?;
        self.location.fmt(formatter)?;
        formatter.write_str(":\n")?;
        formatter.write_fmt(*self.message)?;
        Ok(())
    }
}

impl<'a> PanicMessage<'a> {
    /// 得到格式化后的消息，前提是它没有需要在运行时格式化的参数。
    ///
    /// 在某些情况下，这可以用来避免分配。
    ///
    /// # <a id="guarantees"></a>保证
    ///
    /// 对于 `panic!("just a literal")`，保证这个函数
    /// 返回 `Some("just a literal")`。
    ///
    /// 对于大多数带有占位符的情况，这个函数会返回 `None`。
    ///
    /// 细节请看 [`fmt::Arguments::as_str`]。
    #[stable(feature = "panic_info_message", since = "1.81.0")]
    #[rustc_const_stable(feature = "const_arguments_as_str", since = "1.84.0")]
    #[must_use]
    #[inline]
    pub const fn as_str(&self) -> Option<&'static str> {
        self.message.as_str()
    }
}

#[stable(feature = "panic_info_message", since = "1.81.0")]
impl Display for PanicMessage<'_> {
    #[inline]
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_fmt(*self.message)
    }
}

#[stable(feature = "panic_info_message", since = "1.81.0")]
impl fmt::Debug for PanicMessage<'_> {
    #[inline]
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_fmt(*self.message)
    }
}
