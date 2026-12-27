//! 定义用于和 Objective-C 互操作的类型和宏。

#![unstable(feature = "darwin_objc", issue = "145496")]
#![allow(nonstandard_style)]

use crate::fmt;

/// 等价于 Objective-C 的 `struct objc_class` 类型。
#[repr(u8)]
pub enum objc_class {
    #[unstable(
        feature = "objc_class_variant",
        reason = "temporary implementation detail",
        issue = "none"
    )]
    #[doc(hidden)]
    __variant1,
    #[unstable(
        feature = "objc_class_variant",
        reason = "temporary implementation detail",
        issue = "none"
    )]
    #[doc(hidden)]
    __variant2,
}

impl fmt::Debug for objc_class {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("objc_class").finish()
    }
}

/// 等价于 Objective-C 的 `struct objc_selector` 类型。
#[repr(u8)]
pub enum objc_selector {
    #[unstable(
        feature = "objc_selector_variant",
        reason = "temporary implementation detail",
        issue = "none"
    )]
    #[doc(hidden)]
    __variant1,
    #[unstable(
        feature = "objc_selector_variant",
        reason = "temporary implementation detail",
        issue = "none"
    )]
    #[doc(hidden)]
    __variant2,
}

impl fmt::Debug for objc_selector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("objc_selector").finish()
    }
}

/// 等价于 Objective-C 的 `Class` 类型。
pub type Class = *mut objc_class;

/// 等价于 Objective-C 的 `SEL` 类型。
pub type SEL = *mut objc_selector;

/// 得到一个指向 Objective-C 类的引用。
///
/// 对于给定的类名字符串字面量，这个宏会产生一个 [`Class`] 类型的表达式。
///
/// # <a id="example"></a>示例
///
#[cfg_attr(target_os = "macos", doc = "```no_run")]
#[cfg_attr(not(target_os = "macos"), doc = "```ignore (needs macos)")]
/// #![feature(darwin_objc)]
/// use core::os::darwin::objc;
///
/// let string_class = objc::class!("NSString");
/// ```
#[allow_internal_unstable(core_os, rustc_attrs)]
pub macro class($classname:expr) {{
    // Since static Objective-C class references actually end up with multiple definitions
    // across dylib boundaries, we only expose the value of the static and don't provide a way to
    // get the address of or a reference to the static.
    unsafe extern "C" {
        #[rustc_objc_class = $classname]
        safe static VAL: $crate::os::darwin::objc::Class;
    }
    VAL
}}

/// 得到一个指向 Objective-C 选择器的引用。
///
/// 对于给定的方法名字符串字面量，这个宏会产生一个 [`SEL`] 类型的表达式。
///
/// 它类似于 Objective-C 的 `@selector` 指令。
///
/// # <a id="examples"></a>示例
///
#[cfg_attr(target_os = "macos", doc = "```no_run")]
#[cfg_attr(not(target_os = "macos"), doc = "```ignore (needs macos)")]
/// #![feature(darwin_objc)]
/// use core::os::darwin::objc;
///
/// let alloc_sel = objc::selector!("alloc");
/// let init_sel = objc::selector!("initWithCString:encoding:");
/// ```
#[allow_internal_unstable(core_os, rustc_attrs)]
pub macro selector($methname:expr) {{
    // Since static Objective-C selector references actually end up with multiple definitions
    // across dylib boundaries, we only expose the value of the static and don't provide a way to
    // get the address of or a reference to the static.
    unsafe extern "C" {
        #[rustc_objc_selector = $methname]
        safe static VAL: $crate::os::darwin::objc::SEL;
    }
    VAL
}}
