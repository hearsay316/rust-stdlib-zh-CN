//! 用来处理内存、值和类型的一些基础函数。
//!
//! 这个模块里的内容可以分成几大类：
//!
//! * [`drop`]、[`replace`]、[`swap`] 和 [`take`]
//!   是安全函数，用来按特定的方式移动值。
//!   在日常的 Rust 代码里很实用。
//!
//! * [`size_of`]、[`size_of_val`]、[`align_of`]、[`align_of_val`] 和 [`offset_of`]
//!   给出值在内存中如何存放（值的内存表示）的信息。
//!
//! * [`discriminant`] 可以在忽略字段的情况下
//!   比较 [`enum`] 值属于哪个变体（enum 的某一种取值）。
//!
//! * [`DropGuard`] 可以按需添加析构函数（销毁值时负责清理的函数）；
//!   [`forget`] 和 [`ManuallyDrop`] 用来阻止析构函数运行，
//!   某些种类的所有权（负责管理一个值的资格）转移会用到这一点；还有，
//!   [`needs_drop`] 告诉你某个类型的析构函数到底会不会做点事情。
//!
//! * [`transmute`]、[`transmute_copy`]、[`MaybeUninit`] 和 [`conjure_zst`]
//!   用 [`unsafe`] 的方式转换和构造值。
//!
//! 更多针对内存的底层操作，可以看看 [`alloc`] 和 [`ptr`] 模块。
//!
// core::alloc exists but doesn’t contain all the items we want to discuss
//! [`alloc`]: ../../std/alloc/index.html
//! [`enum`]: ../../std/keyword.enum.html
//! [`ptr`]: crate::ptr
//! [`unsafe`]: ../../std/keyword.unsafe.html

#![stable(feature = "rust1", since = "1.0.0")]

use crate::alloc::Layout;
use crate::clone::TrivialClone;
use crate::cmp::Ordering;
use crate::marker::{Destruct, DiscriminantKind};
use crate::panic::const_assert;
use crate::ub_checks::assert_unsafe_precondition;
use crate::{clone, cmp, fmt, hash, intrinsics, ptr};

mod alignment;
#[stable(feature = "alignment_type", since = "1.102.0")]
pub use alignment::Alignment;

mod manually_drop;
#[stable(feature = "manually_drop", since = "1.20.0")]
pub use manually_drop::ManuallyDrop;

mod maybe_uninit;
#[stable(feature = "maybe_uninit", since = "1.36.0")]
pub use maybe_uninit::MaybeUninit;

mod maybe_dangling;
#[unstable(feature = "maybe_dangling", issue = "118166")]
pub use maybe_dangling::MaybeDangling;

mod transmutability;
#[unstable(feature = "transmutability", issue = "99571")]
pub use transmutability::{Assume, TransmuteFrom};

mod drop_guard;
#[stable(feature = "drop_guard", since = "1.100.0")]
pub use drop_guard::DropGuard;

// This one has to be a re-export (rather than wrapping the underlying intrinsic) so that we can do
// the special magic "types have equal size" check at the call site.
#[stable(feature = "rust1", since = "1.0.0")]
#[doc(inline)]
pub use crate::intrinsics::transmute;

#[unstable(feature = "type_info", issue = "146922")]
pub mod type_info;

/// 接管值的所有权（负责管理这个值的资格），然后把这个值“忘掉”，**不运行它的析构函数**（销毁值时负责清理的函数）。
///
/// 这个值管理的各种资源，比如堆内存（堆是按需申请内存的区域）或文件句柄（代表一个打开的文件的编号），都会
/// 永远留在没人能访问到的状态。不过，它并不保证指向这块
/// 内存的指针仍然有效。
///
/// * 如果你想让内存泄漏（该释放的内存没有释放），请看 [`Box::leak`]。
/// * 如果你想拿到指向这块内存的裸指针（不带普通引用的安全保证的指针），请看 [`Box::into_raw`]。
/// * 如果你想妥善地处理掉一个值，也就是运行它的析构函数，请看
///   [`mem::drop`]。
///
/// # <a id="safety"></a>安全要求
///
/// `forget` 没有被标成 `unsafe`，这是因为 Rust 的安全保证
/// 并不包含“析构函数一定会运行”这一条。例如，
/// 程序可以用 [`Rc`][rc] 制造出引用环（几个引用绕成一圈，互相指着对方），也可以调用
/// [`process::exit`][exit] 直接退出，不运行任何析构函数。所以，允许
/// 在安全代码里使用 `mem::forget`，并不会从根本上改变 Rust 的安全
/// 保证。
///
/// 话虽如此，泄漏内存、I/O（输入/输出）对象之类的资源，通常并不是我们想要的。
/// 只有在 FFI（外部函数接口，让程序能调用其他语言写的函数）或不安全代码的一些专门用法里，才需要它；不过
/// 即使在那种时候，通常也更推荐用 [`ManuallyDrop`]。
///
/// 由于“忘掉”一个值是允许的，你写的任何 `unsafe` 代码都必须
/// 把这种可能性考虑进去。你不能返回一个值，就指望
/// 调用者一定会运行这个值的析构函数。
///
/// [rc]: ../../std/rc/struct.Rc.html
/// [exit]: ../../std/process/fn.exit.html
///
/// # <a id="examples"></a>示例
///
/// `mem::forget` 最典型的安全用法，是绕过某个值的析构函数，
/// 也就是由 `Drop` trait 实现的那个函数。例如，下面的代码会泄漏一个 `File`：
/// 也就是说，变量占用的空间被收回了，但底层的系统资源却永远不会被关闭：
///
/// ```no_run
/// use std::mem;
/// use std::fs::File;
///
/// let file = File::open("foo.txt").unwrap();
/// mem::forget(file);
/// ```
///
/// 如果底层资源的所有权（负责管理它的资格）之前已经
/// 转交给了 Rust 之外的代码，这样做就很有用。例如，把原始的
/// 文件描述符（系统给打开的文件分配的整数编号）传给了 C 代码。
///
/// # <a id="relationship-with-manuallydrop"></a>与 `ManuallyDrop` 的关系
///
/// 虽然 `mem::forget` 也可以用来转移*内存*的所有权，但这样做很容易出错。
/// 这时应该改用 [`ManuallyDrop`]。比如，看看下面这段代码：
///
/// ```
/// use std::mem;
///
/// let mut v = vec![65, 122];
/// // Build a `String` using the contents of `v`
/// let s = unsafe { String::from_raw_parts(v.as_mut_ptr(), v.len(), v.capacity()) };
/// // leak `v` because its memory is now managed by `s`
/// mem::forget(v);  // ERROR - v is invalid and must not be passed to a function
/// assert_eq!(s, "Az");
/// // `s` is implicitly dropped and its memory deallocated.
/// ```
///
/// 上面这个例子有两个问题：
///
/// * 如果在创建 `String` 和调用
///   `mem::forget()` 之间还加了别的代码，那么其中的 panic（程序报错并中止）就会导致重复释放（同一块内存被释放两次），因为同一块内存
///   同时归 `v` 和 `s` 管理。
/// * 在调用 `v.as_mut_ptr()`、把这份数据的所有权转交给 `s` 之后，
///   `v` 这个值就已经无效了。即使只是把一个值移动给 `mem::forget`（它并不会
///   检查这个值），有些类型对自己的值也有很严格的要求：
///   值一旦悬空（指向的内存已经不能再用）或者不再被任何人拥有，就算无效。以任何
///   方式使用无效的值（包括把它传给函数，或者从函数返回它），都属于
///   未定义行为（这时编译器不对程序的行为做任何保证），还可能破坏编译器原先的假设。
///
/// 改用 `ManuallyDrop` 就能避开这两个问题：
///
/// ```
/// use std::mem::ManuallyDrop;
///
/// let v = vec![65, 122];
/// // Before we disassemble `v` into its raw parts, make sure it
/// // does not get dropped!
/// let mut v = ManuallyDrop::new(v);
/// // Now disassemble `v`. These operations cannot panic, so there cannot be a leak.
/// let (ptr, len, cap) = (v.as_mut_ptr(), v.len(), v.capacity());
/// // Finally, build a `String`.
/// let s = unsafe { String::from_raw_parts(ptr, len, cap) };
/// assert_eq!(s, "Az");
/// // `s` is implicitly dropped and its memory deallocated.
/// ```
///
/// `ManuallyDrop` 能稳妥地防止重复释放，因为我们先禁用了 `v` 的析构函数，
/// 然后才做别的。`mem::forget()` 做不到这一点，因为它会消耗掉自己的
/// 参数，所以我们只能先从 `v` 里取出需要的一切，然后才能调用它。即使
/// 在创建 `ManuallyDrop` 和构建
/// 字符串之间真的出现了 panic（按上面展示的代码，这不可能发生），结果也只是一次泄漏，而不是
/// 重复释放。换句话说，`ManuallyDrop` 犯错时宁可错在泄漏这一边，也
/// 不愿错在（重复）析构那一边。
///
/// 另外，`ManuallyDrop` 让我们不必再去“碰” `v`——哪怕是在转移
/// 所有权给 `s` 之后，为了销毁 `v` 而又不运行它的
/// 析构函数，最后还得跟它打一次交道。这最后一步现在完全免了。
///
/// [`Box`]: ../../std/boxed/struct.Box.html
/// [`Box::leak`]: ../../std/boxed/struct.Box.html#method.leak
/// [`Box::into_raw`]: ../../std/boxed/struct.Box.html#method.into_raw
/// [`mem::drop`]: drop
/// [ub]: ../../reference/behavior-considered-undefined.html
#[inline]
#[rustc_const_stable(feature = "const_forget", since = "1.46.0")]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "mem_forget"]
#[rustc_no_writable]
pub const fn forget<T>(t: T) {
    let _ = ManuallyDrop::new(t);
}

/// 和 [`forget`] 类似，但它还能接受未定大小（unsized，编译时不知道占多少空间）的值。
///
/// 自从 [#111942] 把未定大小的局部变量从 Rust 中移除之后，Rust 就不再允许这样的局部变量了，不过
/// 仍然可以用未定大小的值来调用函数，只要这个值来自函数参数
/// 或者位置表达式（表示内存里某个位置的表达式）。
///
/// ```rust
/// #![feature(unsized_fn_params, forget_unsized)]
/// #![allow(internal_features)]
///
/// use std::mem::forget_unsized;
///
/// pub fn in_place() {
///     forget_unsized(*Box::<str>::from("str"));
/// }
///
/// pub fn param(x: str) {
///     forget_unsized(x);
/// }
/// ```
///
/// 这样能行得通，是因为编译器会改动这些函数，让它们改为按引用传递
/// 参数。要支持 `Box<dyn FnOnce()>: FnOnce()`，就必须用这一招。
/// 更多信息请看 [#68304] 和 [#71170]。
///
/// [#111942]: https://github.com/rust-lang/rust/issues/111942
/// [#68304]: https://github.com/rust-lang/rust/issues/68304
/// [#71170]: https://github.com/rust-lang/rust/pull/71170
#[inline]
#[unstable(feature = "forget_unsized", issue = "none")]
pub fn forget_unsized<T: ?Sized>(t: T) {
    intrinsics::forget(t)
}

/// 返回某个类型的大小，单位是字节。
///
/// 更具体地说，它是以这种类型为元素类型的数组里，相邻两个元素之间相隔的字节数，
/// 其中算上了为对齐（要求内存地址是某个数的倍数）而填充的字节。因此，对于任意
/// 类型 `T` 和长度 `n`，`[T; n]` 的大小都等于 `n * size_of::<T>()`。
///
/// 一般来说，一个类型的大小在不同的编译之间并不保持不变，
/// 但基本类型（primitive，语言里最基础的那几种类型）这类特定类型的大小是稳定的。
///
/// 下表给出了基本类型的大小。
///
/// 类型 | `size_of::<Type>()`
/// ---- | ---------------
/// () | 0
/// bool | 1
/// u8 | 1
/// u16 | 2
/// u32 | 4
/// u64 | 8
/// u128 | 16
/// i8 | 1
/// i16 | 2
/// i32 | 4
/// i64 | 8
/// i128 | 16
/// f32 | 4
/// f64 | 8
/// char | 4
///
/// 此外，`usize` 和 `isize` 的大小相同。
///
/// [`*const T`]、`&T`、[`Box<T>`]、[`Option<&T>`] 和 `Option<Box<T>>` 这几种类型的大小都
/// 相同。如果 `T` 是 `Sized`，那么这些类型的大小都和 `usize` 一样。
///
/// 指针能不能修改它指向的数据（可变性），并不影响它的大小。所以 `&T` 和 `&mut T`
/// 的大小相同。`*const T` 和 `*mut T` 也是一样。
///
/// # <a id="size-of-reprc-items"></a>`#[repr(C)]` 项的大小
///
/// 给项指定 `C` 表示法（决定数据在内存里如何排列）后，它的布局就是确定的。采用这种布局时，
/// 只要所有字段的大小都稳定，项的大小也就稳定。
///
/// ## <a id="size-of-structs"></a>结构体的大小
///
/// 对于 `struct`（结构体），大小由下面的算法决定。
///
/// 按照声明的顺序，依次对结构体里的每个字段做如下操作：
///
/// 1. 把这个字段的大小加到总大小上。
/// 2. 把当前的大小向上取整，凑成下一个字段的[对齐][alignment]值的倍数。
///
/// 最后，把结构体的大小向上取整，凑成它的[对齐][alignment]值的倍数。
/// 结构体的对齐值通常就是它所有
/// 字段的对齐值中最大的那一个；使用 `repr(align(N))` 可以改变它。
///
/// 和 `C` 不同，大小为零的结构体的大小不会被向上取整到 1 个字节。
///
/// ## <a id="size-of-enums"></a>枚举的大小
///
/// 除了判别值（discriminant，用来区分各个变体的那个值）之外不带任何数据的枚举，大小和 C 语言的枚举一样，
/// 这里比较的是编译时所面向的那个平台上的大小。
///
/// ## <a id="size-of-unions"></a>联合体（union）的大小
///
/// 联合体的大小等于它最大字段的大小，再向上取整，凑成联合体的
/// 对齐值（也就是它所有字段的对齐值中最大的那个）的倍数。
///
/// 和 `C` 不同，大小为零的联合体的大小不会被向上取整到 1 个字节。
///
/// # <a id="examples"></a>示例
///
/// ```
/// // Some primitives
/// assert_eq!(4, size_of::<i32>());
/// assert_eq!(8, size_of::<f64>());
/// assert_eq!(0, size_of::<()>());
///
/// // Some arrays
/// assert_eq!(8, size_of::<[i32; 2]>());
/// assert_eq!(12, size_of::<[i32; 3]>());
/// assert_eq!(0, size_of::<[i32; 0]>());
///
///
/// // Pointer size equality
/// assert_eq!(size_of::<&i32>(), size_of::<*const i32>());
/// assert_eq!(size_of::<&i32>(), size_of::<Box<i32>>());
/// assert_eq!(size_of::<&i32>(), size_of::<Option<&i32>>());
/// assert_eq!(size_of::<Box<i32>>(), size_of::<Option<Box<i32>>>());
/// ```
///
/// 使用 `#[repr(C)]`。
///
/// ```
/// #[repr(C)]
/// struct FieldStruct {
///     first: u8,
///     second: u16,
///     third: u8
/// }
///
/// // The size of the first field is 1, so add 1 to the size. Size is 1.
/// // The alignment of the second field is 2, so add 1 to the size for padding. Size is 2.
/// // The size of the second field is 2, so add 2 to the size. Size is 4.
/// // The alignment of the third field is 1, so add 0 to the size for padding. Size is 4.
/// // The size of the third field is 1, so add 1 to the size. Size is 5.
/// // Finally, the alignment of the struct is 2 (because the largest alignment amongst its
/// // fields is 2), so add 1 to the size for padding. Size is 6.
/// assert_eq!(6, size_of::<FieldStruct>());
///
/// #[repr(C)]
/// struct TupleStruct(u8, u16, u8);
///
/// // Tuple structs follow the same rules.
/// assert_eq!(6, size_of::<TupleStruct>());
///
/// // Note that reordering the fields can lower the size. We can remove both padding bytes
/// // by putting `third` before `second`.
/// #[repr(C)]
/// struct FieldStructOptimized {
///     first: u8,
///     third: u8,
///     second: u16
/// }
///
/// assert_eq!(4, size_of::<FieldStructOptimized>());
///
/// // Union size is the size of the largest field.
/// #[repr(C)]
/// union ExampleUnion {
///     smaller: u8,
///     larger: u16
/// }
///
/// assert_eq!(2, size_of::<ExampleUnion>());
/// ```
///
/// [alignment]: align_of
/// [`*const T`]: primitive@pointer
/// [`Box<T>`]: ../../std/boxed/struct.Box.html
/// [`Option<&T>`]: crate::option::Option
///
#[inline(always)]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_promotable]
#[rustc_const_stable(feature = "const_mem_size_of", since = "1.24.0")]
#[rustc_diagnostic_item = "mem_size_of"]
pub const fn size_of<T>() -> usize {
    // By making this a constant, we also guarantee that the constant can be successfully evaluated
    // in any program execution that actually executes `size_of`. Which is relevant because the
    // constant can fail to evaluate if the type is too big. Someone might do something cursed where
    // soundness relies on a certain type not being too big, and they check that by just invoking
    // size_of on the type to ensure it exists, so if we fully DCE'd size_of calls that would be
    // considered unsound... but by making this a constant, it participates in the usual "required
    // consts" system, and we are safe.
    <T as SizedTypeProperties>::SIZE
}

/// 返回指针所指向的值的大小，单位是字节。
///
/// 它通常和 [`size_of::<T>()`] 相同。不过，如果 `T` *确实*没有
/// 编译时就已知的大小，例如切片 [`[T]`][slice] 或 [trait 对象][trait object]，
/// 那么可以用 `size_of_val` 得到它在运行时才知道的大小。
///
/// [trait object]: ../../book/ch17-02-trait-objects.html
///
/// # <a id="examples"></a>示例
///
/// ```
/// assert_eq!(4, size_of_val(&5i32));
///
/// let x: [u8; 13] = [0; 13];
/// let y: &[u8] = &x;
/// assert_eq!(13, size_of_val(y));
/// ```
///
/// [`size_of::<T>()`]: size_of
#[inline]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_size_of_val", since = "1.85.0")]
#[rustc_diagnostic_item = "mem_size_of_val"]
pub const fn size_of_val<T: ?Sized>(val: &T) -> usize {
    // SAFETY: `val` is a reference, so it's a valid raw pointer
    unsafe { intrinsics::size_of_val(val) }
}

/// 返回指针所指向的值的大小，单位是字节。
///
/// 它通常和 [`size_of::<T>()`] 相同。不过，如果 `T` *确实*没有
/// 编译时就已知的大小，例如切片 [`[T]`][slice] 或 [trait 对象][trait object]，
/// 那么可以用 `size_of_val_raw` 得到它在运行时才知道的大小。
///
/// # <a id="safety"></a>安全要求
///
/// 如果把这个指针重新借用（reborrow，转成另一种引用来使用）为 `&T` 是安全的，那么调用这个函数就是安全的
/// （这种情况下你也可以直接调用 [`size_of_val`]）。
/// 否则，必须满足下面的条件：
///
/// - 如果 `T` 是 `Sized`，调用这个函数总是安全的。
/// - 如果 `T` 的*未定大小尾部*是：
///     - [切片][slice] `[U]`、`str`，或者 [trait 对象][trait object] `dyn Trait`，那么*整个值*的大小
///       （动态的尾部长度 + 大小固定的前缀）必须能装进 `isize` 能表示的范围里。
///       有一种特殊情况：如果动态尾部的长度是 0，这个函数
///       调用起来就是安全的。
//        NOTE: the reason this is safe is that if an overflow were to occur already with size 0,
//        then we would stop compilation as even the "statically known" part of the type would
//        already be too big (or the call may be in dead code and optimized away, but then it
//        doesn't matter).
///     - 目前不存在其他种类的未定大小尾部能满足这个
///       函数的 trait 约束。如果将来引入了更多种类的未定大小尾部，必须先扩充这个
///       函数的文档，然后才能把它用在这些类型上。
///
/// 这里的*未定大小尾部*指的是这样一个类型：沿着元组或结构体的最后一个
/// 字段一层层往下找，直到碰到内置的未定大小类型为止，最后得到的那个类型。
///
/// 由这些规则可以推出：只要允许把 `val` 转换
/// 成共享引用，就同样允许调用这个函数。
///
/// [`size_of::<T>()`]: size_of
/// [trait object]: ../../book/ch17-02-trait-objects.html
/// [extern type]: ../../unstable-book/language-features/extern-types.html
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::mem;
///
/// assert_eq!(4, size_of_val(&5i32));
///
/// let x: [u8; 13] = [0; 13];
/// let y: &[u8] = &x;
/// assert_eq!(13, unsafe { mem::size_of_val_raw(y) });
/// ```
#[inline]
#[must_use]
#[stable(feature = "layout_for_ptr", since = "1.99.0")]
#[rustc_const_stable(feature = "layout_for_ptr", since = "1.99.0")]
pub const unsafe fn size_of_val_raw<T: ?Sized>(val: *const T) -> usize {
    // SAFETY: the caller must provide a valid raw pointer
    unsafe { intrinsics::size_of_val(val) }
}

/// 返回 [ABI] 要求的类型最小对齐值，单位是字节。
///
/// 指向 `T` 类型的值的每个引用，它的地址都必须是这个数的倍数。
///
/// 这是结构体字段所用的对齐值，它可能比首选对齐值（preferred alignment）小。
///
/// [ABI]: https://en.wikipedia.org/wiki/Application_binary_interface
///
/// # <a id="examples"></a>示例
///
/// ```
/// # #![allow(deprecated)]
/// use std::mem;
///
/// assert_eq!(4, mem::min_align_of::<i32>());
/// ```
#[inline]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(note = "use `align_of` instead", since = "1.2.0", suggestion = "align_of")]
pub fn min_align_of<T>() -> usize {
    <T as SizedTypeProperties>::ALIGN
}

/// 返回 `val` 所指向的值的类型的 [ABI] 要求的最小对齐值，
/// 单位是字节。
///
/// 指向 `T` 类型的值的每个引用，它的地址都必须是这个数的倍数。
///
/// [ABI]: https://en.wikipedia.org/wiki/Application_binary_interface
///
/// # <a id="examples"></a>示例
///
/// ```
/// # #![allow(deprecated)]
/// use std::mem;
///
/// assert_eq!(4, mem::min_align_of_val(&5i32));
/// ```
#[inline]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[deprecated(note = "use `align_of_val` instead", since = "1.2.0", suggestion = "align_of_val")]
pub fn min_align_of_val<T: ?Sized>(val: &T) -> usize {
    // SAFETY: val is a reference, so it's a valid raw pointer
    unsafe { intrinsics::align_of_val(val) }
}

/// 返回 [ABI] 要求的类型最小对齐值，单位是字节。
///
/// 指向 `T` 类型的值的每个引用，它的地址都必须是这个数的倍数。
///
/// 这是结构体字段所用的对齐值，它可能比首选对齐值（preferred alignment）小。
///
/// [ABI]: https://en.wikipedia.org/wiki/Application_binary_interface
///
/// # <a id="examples"></a>示例
///
/// ```
/// assert_eq!(4, align_of::<i32>());
/// ```
///
/// （注意：`i32` 的对齐值是 `4` 这一点[并没有保证][type-layout]；
/// 也就是说，上面那条断言并不是在所有平台上都能通过。）
///
/// [type-layout]: ../../reference/type-layout.html#r-layout.primitive
#[inline(always)]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_promotable]
#[rustc_const_stable(feature = "const_align_of", since = "1.24.0")]
#[rustc_diagnostic_item = "mem_align_of"]
pub const fn align_of<T>() -> usize {
    <T as SizedTypeProperties>::ALIGN
}

/// 返回 `val` 所指向的值的类型的 [ABI] 要求的最小对齐值，
/// 单位是字节。
///
/// 只要 <code>T: [Sized]</code> 成立，这个函数就和 [`align_of::<T>()`][align_of] 完全一样，
/// 不过它还能确定 `dyn Trait` 值所要求的对齐值，也就是
/// 它背后那个具体类型（concrete type，实际的那种类型）的对齐值。
///
/// [ABI]: https://en.wikipedia.org/wiki/Application_binary_interface
///
/// # <a id="examples"></a>示例
///
/// ```
/// assert_eq!(4, align_of_val(&5i32));
/// ```
///
/// （注意：`i32` 的对齐值是 `4` 这一点[并没有保证][type-layout]；
/// 也就是说，例子里这条断言并不是在所有平台上都能通过。）
///
/// `dyn` 类型的不同值可能有不同的对齐值；
/// 可以用 `align_of_val` 查出这些对齐值：
///
/// ```
/// let a: &dyn ToString = &1234u16;
/// let b: &dyn ToString = &String::from("abcd");
///
/// assert_eq!(align_of_val(a), align_of::<u16>());
/// assert_eq!(align_of_val(b), align_of::<String>());
/// ```
///
/// [type-layout]: ../../reference/type-layout.html#r-layout.primitive
#[inline]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_align_of_val", since = "1.85.0")]
pub const fn align_of_val<T: ?Sized>(val: &T) -> usize {
    // SAFETY: val is a reference, so it's a valid raw pointer
    unsafe { intrinsics::align_of_val(val) }
}

/// 返回 `val` 所指向的值的类型的 [ABI] 要求的最小对齐值，
/// 单位是字节。
///
/// 这个函数和 [`align_of_val()`] 完全一样，只是它可以直接用于裸指针（raw pointer，没有安全保证的指针），
/// 适用于某些场合：在这些场合，把指针转换
/// 成 [`&` 引用][primitive@reference] 并因此受别名规则（aliasing rules，限制哪些引用可以同时使用同一块内存）约束，是不健全（可能破坏 Rust 的安全保证）的，或者并不合适。
///
/// [ABI]: https://en.wikipedia.org/wiki/Application_binary_interface
///
/// # <a id="safety"></a>安全要求
///
/// 如果把这个指针重新借用（reborrow，转成另一种引用来使用）为 `&T` 是安全的，那么调用这个函数就是安全的
/// （这种情况下你也可以直接调用 [`align_of_val`]）。
/// 否则，必须满足下面的条件：
///
/// - 如果 `T` 是 `Sized`，调用这个函数总是安全的。
/// - 如果 `T` 的未定大小尾部是：
///     - [切片][slice] `[U]`、`str`，或者 [trait 对象][trait object] `dyn Trait`，那么*整个值*的大小
///       （动态的尾部长度 + 大小固定的前缀）必须能装进 `isize` 能表示的范围里。
///       有一种特殊情况：如果动态尾部的长度是 0，这个函数
///       调用起来就是安全的。
//        NOTE: the reason this is safe is that if an overflow were to occur already with size 0,
//        then we would stop compilation as even the "statically known" part of the type would
//        already be too big (or the call may be in dead code and optimized away, but then it
//        doesn't matter).
///     - 目前不存在其他种类的未定大小尾部能满足这个
///       函数的 trait 约束。如果将来引入了更多种类的未定大小尾部，必须先扩充这个
///       函数的文档，然后才能把它用在这些类型上。
///
/// 这里的*未定大小尾部*指的是这样一个类型：沿着元组或结构体的最后一个
/// 字段一层层往下找，直到碰到内置的未定大小类型为止，最后得到的那个类型。
///
/// 由这些规则可以推出：只要允许把 `val` 转换
/// 成共享引用，就同样允许调用这个函数。
///
/// [trait object]: ../../book/ch17-02-trait-objects.html
/// [extern type]: ../../unstable-book/language-features/extern-types.html
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::mem;
///
/// assert_eq!(4, unsafe { mem::align_of_val_raw(&5i32) });
/// ```
///
/// （注意：`i32` 的对齐值是 `4` 这一点[并没有保证][type-layout]；
/// 也就是说，上面那条断言并不是在所有平台上都能通过。）
///
/// [type-layout]: ../../reference/type-layout.html#r-layout.primitive
#[inline]
#[must_use]
#[stable(feature = "layout_for_ptr", since = "1.99.0")]
#[rustc_const_stable(feature = "layout_for_ptr", since = "1.99.0")]
pub const unsafe fn align_of_val_raw<T: ?Sized>(val: *const T) -> usize {
    // SAFETY: the caller must provide a valid raw pointer
    unsafe { intrinsics::align_of_val(val) }
}

/// 如果丢弃（drop，也就是销毁值并运行它的析构函数）类型为 `T` 的值这件事有影响，就返回 `true`。
///
/// 这个结果只是一个纯粹用于优化的提示，实现时可以偏保守：
/// 对于实际上并不需要丢弃的类型，它也可能返回 `true`。
/// 因此，永远返回 `true` 也可以是这个函数的一种合法实现。
/// 不过，如果这个函数实际上返回了 `false`，那你
/// 就可以肯定丢弃 `T` 不会有任何副作用。
///
/// 像集合（collection，用来装很多值的容器）这样的东西，其底层实现需要手动
/// 丢弃自己的数据，这时就应该用这个函数，免得不必要地
/// 在自己被销毁时去尝试丢弃全部内容。这样做也许不会
/// 给发布构建（release build）带来区别（因为没有副作用的循环很容易被
/// 发现并删除），但对调试构建（debug build）来说往往是很大的收获。
///
/// 注意，[`drop_in_place`] 自己已经会做这项检查，所以如果你的工作
/// 可以归结为次数不多的几次 [`drop_in_place`] 调用，那就没必要再用这个函数。
/// 特别要注意，你可以对一个切片调用 [`drop_in_place`]，
/// 这样它对所有值只做一次 needs_drop 检查。
///
/// 所以，像 Vec 这样的类型只是直接 `drop_in_place(&mut self[..])`，并不显式使用
/// `needs_drop`。而像 [`HashMap`] 这样的类型，则必须
/// 一次丢弃一个值，所以应该使用这个 API。
///
/// [`drop_in_place`]: crate::ptr::drop_in_place
/// [`HashMap`]: ../../std/collections/struct.HashMap.html
///
/// # <a id="examples"></a>示例
///
/// 下面举例说明一个集合可以怎样使用 `needs_drop`：
///
/// ```
/// use std::{mem, ptr};
///
/// pub struct MyCollection<T> {
/// #   data: [T; 1],
///     /* ... */
/// }
/// # impl<T> MyCollection<T> {
/// #   fn iter_mut(&mut self) -> &mut [T] { &mut self.data }
/// #   fn free_buffer(&mut self) {}
/// # }
///
/// impl<T> Drop for MyCollection<T> {
///     fn drop(&mut self) {
///         unsafe {
///             // drop the data
///             if mem::needs_drop::<T>() {
///                 for x in self.iter_mut() {
///                     ptr::drop_in_place(x);
///                 }
///             }
///             self.free_buffer();
///         }
///     }
/// }
/// ```
#[inline]
#[must_use]
#[stable(feature = "needs_drop", since = "1.21.0")]
#[rustc_const_stable(feature = "const_mem_needs_drop", since = "1.36.0")]
#[rustc_diagnostic_item = "needs_drop"]
pub const fn needs_drop<T: ?Sized>() -> bool {
    const { intrinsics::needs_drop::<T>() }
}

/// 返回全零字节模式（每个字节都是 0）所代表的 `T` 类型的值。
///
/// 这意味着，举例来说，`(u8, u16)` 里的填充字节（padding，为了对齐而补上的字节）并不
/// 一定是零。
///
/// 它的效果和 [`MaybeUninit::zeroed().assume_init()`][zeroed] 相同。
/// 它在 FFI（外部函数接口，让程序能调用其他语言写的函数）中有时很有用，但一般应当避免使用。
///
///
/// # <a id="safety"></a>安全要求
///
/// 全零字节模式必须能表示 `T` 类型的一个合法值。
/// 例如，它对引用类型（`&T`、`&mut T`）或函数指针
/// 来说就不合法。在这些类型上使用 `zeroed` 会立刻导致[未定义行为][ub]（Rust 不规定会发生什么），
/// 因为 [Rust 编译器假定][inv]，在它认为已经初始化的
/// 变量里总是存着一个合法的值。
///
/// [zeroed]: MaybeUninit::zeroed
/// [ub]: ../../reference/behavior-considered-undefined.html
/// [inv]: MaybeUninit#initialization-invariant
///
/// # <a id="examples"></a>示例
///
/// 正确用法：用零初始化一个整数。
///
/// ```
/// use std::mem;
///
/// let x: i32 = unsafe { mem::zeroed() };
/// assert_eq!(0, x);
/// ```
///
/// *错误*用法：用零初始化一个引用。
///
/// ```rust,no_run
/// # #![allow(invalid_value)]
/// use std::mem;
///
/// let _x: &i32 = unsafe { mem::zeroed() }; // Undefined behavior!
/// let _y: fn() = unsafe { mem::zeroed() }; // And again!
/// ```
#[inline(always)]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "mem_zeroed"]
#[track_caller]
#[rustc_const_stable(feature = "const_mem_zeroed", since = "1.75.0")]
pub const unsafe fn zeroed<T>() -> T {
    // SAFETY: the caller must guarantee that an all-zero value is valid for `T`.
    unsafe {
        intrinsics::assert_zero_valid::<T>();
        MaybeUninit::zeroed().assume_init()
    }
}

/// 绕过 Rust 对“内存是否已初始化”的常规检查：它假装要
/// 生成一个 `T` 类型的值，实际上却什么都没做。
///
/// **这个函数已弃用（不再推荐使用）。** 请改用 [`MaybeUninit<T>`]。
/// 另外，由于专门加了一些防范措施，它可能比使用 `MaybeUninit<T>` 更慢；加这些措施是为了
/// 限制旧代码错误使用这个函数时可能造成的危害。
///
/// 之所以弃用它，是因为这个函数基本上没法
/// 用对：它的效果和 [`MaybeUninit::uninit().assume_init()`][uninit] 一样。
/// 正如 [`assume_init` 的文档][assume_init] 所解释的，
/// [Rust 编译器假定][inv]任何值都已经正确初始化了。
///
/// 像这里返回的那样真正未初始化的内存
/// 有一个特别之处：编译器知道它的值并不固定。
/// 正因如此，变量里只要有未初始化的数据，就是未定义行为（Rust 不规定会发生什么），哪怕
/// 这个变量是整数类型。
///
/// 因此，对几乎所有类型调用这个函数都会立刻造成未定义行为，
/// 包括整数类型和由整数类型组成的数组，而且就算用不到结果也一样。
///
/// [uninit]: MaybeUninit::uninit
/// [assume_init]: MaybeUninit::assume_init
/// [inv]: MaybeUninit#initialization-invariant
#[inline(always)]
#[must_use]
#[deprecated(since = "1.39.0", note = "use `mem::MaybeUninit` instead")]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_diagnostic_item = "mem_uninitialized"]
#[track_caller]
pub unsafe fn uninitialized<T>() -> T {
    // SAFETY: the caller must guarantee that an uninitialized value is valid for `T`.
    unsafe {
        intrinsics::assert_mem_uninitialized_valid::<T>();
        let mut val = MaybeUninit::<T>::uninit();

        // Fill memory with 0x01, as an imperfect mitigation for old code that uses this function on
        // bool, nonnull, and noundef types. But don't do this if we actively want to detect UB.
        if !cfg!(any(miri, sanitize = "memory")) {
            val.as_mut_ptr().write_bytes(0x01, 1);
        }

        val.assume_init()
    }
}

/// 交换两个可变位置上的值，而且不会让任何一个位置变成未初始化的状态。
///
/// * 如果你想拿一个默认值或占位值来参与交换，请看 [`take`]。
/// * 如果你想用传进来的值来交换，并拿回旧值，请看 [`replace`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::mem;
///
/// let mut x = 5;
/// let mut y = 42;
///
/// mem::swap(&mut x, &mut y);
///
/// assert_eq!(42, x);
/// assert_eq!(5, y);
/// ```
#[inline]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_swap", since = "1.85.0")]
#[rustc_diagnostic_item = "mem_swap"]
pub const fn swap<T>(x: &mut T, y: &mut T) {
    // SAFETY: `&mut` guarantees these are typed readable and writable
    // as well as non-overlapping.
    unsafe { intrinsics::typed_swap_nonoverlapping(x, y) }
}

/// 把 `dest` 替换成 `T` 的默认值，并返回 `dest` 原来的值。
///
/// * 如果你想交换两个变量的值，请看 [`swap`]。
/// * 如果你想用传进来的值（而不是默认值）来替换，请看 [`replace`]。
///
/// # <a id="examples"></a>示例
///
/// 一个简单的例子：
///
/// ```
/// use std::mem;
///
/// let mut v: Vec<i32> = vec![1, 2];
///
/// let old_v = mem::take(&mut v);
/// assert_eq!(vec![1, 2], old_v);
/// assert!(v.is_empty());
/// ```
///
/// `take` 让你能取得结构体某个字段的所有权（由你负责在用完后清理这个值），办法是把它换成一个“空”值。
/// 不用 `take` 的话，你可能会碰到下面这样的麻烦：
///
/// ```compile_fail,E0507
/// struct Buffer<T> { buf: Vec<T> }
///
/// impl<T> Buffer<T> {
///     fn get_and_reset(&mut self) -> Vec<T> {
///         // error: cannot move out of dereference of `&mut`-pointer
///         let buf = self.buf;
///         self.buf = Vec::new();
///         buf
///     }
/// }
/// ```
///
/// 注意，`T` 不一定实现了 [`Clone`]，所以这里连克隆后重置
/// `self.buf` 这种办法都用不了。不过可以用 `take` 把 `self.buf` 原来的值与
/// `self` 脱离开来，这样就能把它返回了：
///
/// ```
/// use std::mem;
///
/// # struct Buffer<T> { buf: Vec<T> }
/// impl<T> Buffer<T> {
///     fn get_and_reset(&mut self) -> Vec<T> {
///         mem::take(&mut self.buf)
///     }
/// }
///
/// let mut buffer = Buffer { buf: vec![0, 1] };
/// assert_eq!(buffer.buf.len(), 2);
///
/// assert_eq!(buffer.get_and_reset(), vec![0, 1]);
/// assert_eq!(buffer.buf.len(), 0);
/// ```
#[inline]
#[stable(feature = "mem_take", since = "1.40.0")]
#[rustc_const_unstable(feature = "const_default", issue = "143894")]
pub const fn take<T: [const] Default>(dest: &mut T) -> T {
    replace(dest, T::default())
}

/// 把 `src` 移动到 `dest` 所引用的位置，并返回 `dest` 原来的值。
///
/// 两个值都不会被销毁。
///
/// * 如果你想交换两个变量的值，请看 [`swap`]。
/// * 如果你想用默认值来替换，请看 [`take`]。
///
/// # <a id="examples"></a>示例
///
/// 一个简单的例子：
///
/// ```
/// use std::mem;
///
/// let mut v: Vec<i32> = vec![1, 2];
///
/// let old_v = mem::replace(&mut v, vec![3, 4, 5]);
/// assert_eq!(vec![1, 2], old_v);
/// assert_eq!(vec![3, 4, 5], v);
/// ```
///
/// `replace` 让你能“消费”掉结构体的某个字段（把它拿走并用完），办法是把它换成另一个值。
/// 不用 `replace` 的话，你可能会碰到下面这样的麻烦：
///
/// ```compile_fail,E0507
/// struct Buffer<T> { buf: Vec<T> }
///
/// impl<T> Buffer<T> {
///     fn replace_index(&mut self, i: usize, v: T) -> T {
///         // error: cannot move out of dereference of `&mut`-pointer
///         let t = self.buf[i];
///         self.buf[i] = v;
///         t
///     }
/// }
/// ```
///
/// 注意，`T` 不一定实现了 [`Clone`]，所以我们连“克隆一份 `self.buf[i]` 来避免移动（把值转交给别人）”
/// 都做不到。不过可以用 `replace` 把那个下标处原来的值与
/// `self` 脱离开来，这样就能把它返回了：
///
/// ```
/// # #![allow(dead_code)]
/// use std::mem;
///
/// # struct Buffer<T> { buf: Vec<T> }
/// impl<T> Buffer<T> {
///     fn replace_index(&mut self, i: usize, v: T) -> T {
///         mem::replace(&mut self.buf[i], v)
///     }
/// }
///
/// let mut buffer = Buffer { buf: vec![0, 1] };
/// assert_eq!(buffer.buf[0], 0);
///
/// assert_eq!(buffer.replace_index(0, 2), 0);
/// assert_eq!(buffer.buf[0], 2);
/// ```
#[inline]
#[stable(feature = "rust1", since = "1.0.0")]
#[must_use = "if you don't need the old value, you can just assign the new value directly"]
#[rustc_const_stable(feature = "const_replace", since = "1.83.0")]
#[rustc_diagnostic_item = "mem_replace"]
pub const fn replace<T>(dest: &mut T, src: T) -> T {
    // It may be tempting to use `swap` to avoid `unsafe` here. Don't!
    // The compiler optimizes the implementation below to two `memcpy`s
    // while `swap` would require at least three. See PR#83022 for details.

    // SAFETY: We read from `dest` but directly write `src` into it afterwards,
    // such that the old value is not duplicated. Nothing is dropped and
    // nothing here can panic.
    unsafe {
        // Ideally we wouldn't use the intrinsics here, but going through the
        // `ptr` methods introduces two unnecessary UbChecks, so until we can
        // remove those for pointers that come from references, this uses the
        // intrinsics instead so this stays very cheap in MIR (and debug).

        let result = crate::intrinsics::read_via_copy(dest);
        crate::intrinsics::write_via_move(dest, src);
        result
    }
}

/// 销毁一个值。
///
/// 对于实现了 `Copy` 的类型，这个函数实际上什么也不做，例如
/// 整数。这样的值是先被复制，*然后*才移进函数里的，所以
/// 调用这个函数之后，值依然存在。
///
/// 这个函数没有什么魔法，它实际上就是这样定义的：
///
/// ```
/// pub fn drop<T>(_x: T) {}
/// ```
///
/// 因为 `_x` 被移动进了函数里，所以它会被自动[销毁][drop]，而且是在
/// 函数返回之前。
///
/// [drop]: Drop
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// let v = vec![1, 2, 3];
///
/// drop(v); // explicitly drop the vector
/// ```
///
/// 由于 [`RefCell`] 是在程序运行时才检查借用规则的，所以 `drop` 可以
/// 用来提前释放对 [`RefCell`] 的借用（暂时借用其中值的访问权）：
///
/// ```
/// use std::cell::RefCell;
///
/// let x = RefCell::new(1);
///
/// let mut mutable_borrow = x.borrow_mut();
/// *mutable_borrow = 1;
///
/// drop(mutable_borrow); // relinquish the mutable borrow on this slot
///
/// let borrow = x.borrow();
/// println!("{}", *borrow);
/// ```
///
/// 整数以及其他实现了 [`Copy`] 的类型不受 `drop` 影响。
///
/// ```
/// # #![allow(dropping_copy_types)]
/// #[derive(Copy, Clone)]
/// struct Foo(u8);
///
/// let x = 1;
/// let y = Foo(2);
/// drop(x); // a copy of `x` is moved and dropped
/// drop(y); // a copy of `y` is moved and dropped
///
/// println!("x: {}, y: {}", x, y.0); // still available
/// ```
///
/// [`RefCell`]: crate::cell::RefCell
#[inline]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_unstable(feature = "const_destruct", issue = "133214")]
#[rustc_diagnostic_item = "mem_drop"]
pub const fn drop<T>(_x: T)
where
    T: [const] Destruct,
{
}

/// 按位复制一个值（把内存里的每一位原样抄一份）。
///
/// 这个函数没有什么魔法，它实际上就是这样定义的：
/// ```
/// pub const fn copy<T: Copy>(x: &T) -> T { *x }
/// ```
///
/// 当你想把一个函数指针传给组合子（combinator，接收函数作为参数的辅助函数），而又不想另外定义一个新闭包时，这个函数很有用。
///
/// 示例：
/// ```
/// #![feature(mem_copy_fn)]
/// use core::mem::copy;
/// let result_from_ffi_function: Result<(), &i32> = Err(&1);
/// let result_copied: Result<(), i32> = result_from_ffi_function.map_err(copy);
/// ```
#[inline]
#[unstable(feature = "mem_copy_fn", issue = "98262")]
pub const fn copy<T: Copy>(x: &T) -> T {
    *x
}

/// 把 `src` 解释成 `&Dst` 类型，然后读取 `src`，但不移动
/// 里面的值。
///
/// 这个函数会不加检查地假定指针 `src` 指向的内存有 [`size_of::<Dst>`][size_of]
/// 个字节是有效的：它先把 `&Src` 重新解释成 `&Dst`，再读取这个 `&Dst`（不过这一步的做法，
/// 就算 `&Dst` 的对齐要求比 `&Src` 更严格，也是正确的）。
/// 它还会不加检查地把里面的值复制一份，而不是从 `src` 里把值移动出去。
///
/// 如果 `Src` 和 `Dst` 的大小不一样，并不会产生编译错误，但
/// 我们强烈建议只在 `Src` 和 `Dst` 大小
/// 相同的地方调用这个函数。如果 `Dst` 更大，这个函数就会引发[未定义行为][ub]（Rust 不规定会发生什么），
/// 也就是说，比 `Src` 更大。
///
/// [ub]: ../../reference/behavior-considered-undefined.html
///
/// 如果你手里的是裸指针（raw pointer，不受 Rust 安全检查保护的指针）而不是引用，那么你可能想找的是
/// `src.cast::<Dst>().`[`read_unaligned()`](pointer#method.read_unaligned)。
///
/// # <a id="safety"></a>安全要求
///
/// - 要求 `size_of_val::<Src>(src) >= size_of::<Dst>()`
/// - `src` 后面的前 `size_of::<Dst>()` 个字节必须是*可读的*
/// - `src` 后面的前 `size_of::<Dst>()` 个字节，在
///   按 `Dst` 解释时必须是*[有效][valid]*
///
/// 除此之外，请记住，大多数类型除了“在类型层面算作已初始化”之外，
/// 还有额外的不变量（必须始终满足的条件）。例如，一个用 `1` 初始化出来的 [`Vec<T>`]
/// 算作已初始化（按目前的实现来看是这样；但这并不构成
/// 稳定的保证），因为编译器对它唯一知道的要求，
/// 就是数据指针不能为空。创建这样一个 `Vec<T>` 不会
/// *立即*造成未定义行为（UB，Rust 不规定会发生什么），但在执行大多数安全操作时
/// （包括丢弃它）都会造成未定义行为。
///
/// [valid]: ../../reference/behavior-considered-undefined.html#r-undefined.validity
/// [`Vec<T>`]: ../../std/vec/struct.Vec.html
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::mem;
///
/// #[repr(packed)]
/// struct Foo {
///     bar: u8,
/// }
///
/// let foo_array = [10u8];
///
/// unsafe {
///     // Copy the data from 'foo_array' and treat it as a 'Foo'
///     let mut foo_struct: Foo = mem::transmute_copy(&foo_array);
///     assert_eq!(foo_struct.bar, 10);
///
///     // Modify the copied data
///     foo_struct.bar = 20;
///     assert_eq!(foo_struct.bar, 20);
/// }
///
/// // The contents of 'foo_array' should not have changed
/// assert_eq!(foo_array, [10]);
///
/// let bytes: &[u8] = &[1, 2, 3, 4, 5, 6, 7];
/// assert_eq!(
///     unsafe { mem::transmute_copy::<[u8], u32>(bytes) },
///     u32::from_ne_bytes(*bytes.first_chunk().unwrap()),
/// );
/// ```
#[inline]
#[must_use]
#[track_caller]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_transmute_copy", since = "1.74.0")]
pub const unsafe fn transmute_copy<Src: ?Sized, Dst>(src: &Src) -> Dst {
    // library UB because it's possible for the `Src` to be only a subset of the allocation
    // and thus for a failure to not be immediate language UB
    assert_unsafe_precondition!(
        check_library_ub,
        "cannot transmute_copy if Dst is larger than Src",
        (
            src_size: usize = size_of_val::<Src>(src),
            dst_size: usize = Dst::SIZE,
        ) => src_size >= dst_size
    );

    // If Dst has a higher alignment requirement, src might not be suitably aligned.
    if align_of::<Dst>() > align_of_val::<Src>(src) {
        // SAFETY: `src` is a reference which is guaranteed to be valid for reads.
        // The caller must guarantee that the actual transmutation is safe.
        unsafe { ptr::read_unaligned(src as *const Src as *const Dst) }
    } else {
        // SAFETY: `src` is a reference which is guaranteed to be valid for reads.
        // We just checked that `src as *const Dst` was properly aligned.
        // The caller must guarantee that the actual transmutation is safe.
        unsafe { ptr::read(src as *const Src as *const Dst) }
    }
}

/// 类似于 [`transmute`]，但它只初始化目标值的“公共前缀”，也就是前
/// `min(size_of::<Src>(), size_of::<Dst>())` 个字节，内容取自源值中
/// 对应的字节。
///
/// 这相当于借助一个带 `#[repr(C)]` 的 `union`（联合体，让几种类型共用同一块内存）来做一次“联合体转换”（union cast）。
///
/// 这意味着有些大小不一致的情况并不算 UB（未定义行为），比如从 `[T; 2]` 转成 `[T; 1]`。
/// 把类型变大时，通常会由于初始化得不够充分而导致 UB——比如
/// 从 `u8` 转成 `u32`——但也并不总是这样。  例如，从 `u8` 转成
/// `#[repr(C, align(4))] AlignedU8(u8);` 就是健全的（不会造成未定义行为）。
///
/// 能用普通的 `transmute` 时就尽量用它，因为它会多做一些检查；
/// 毕竟只要两者都能编译通过，它们在运行时做的事情就完全一样。
///
/// # <a id="safety"></a>安全要求
///
/// 如果 `size_of::<Src>() >= size_of::<Dst>()`，那么开头的前 `size_of::<Dst>()` 个字节
/// （也就是 `src` 的这一部分）在当作 `Dst` 解释时必须是*有效的*。  （在这种情况下，
/// 前置条件和 `transmute_copy(&ManuallyDrop::new(src))` 的一样。）
///
/// 如果 `size_of::<Src>() <= size_of::<Dst>()`，那么 `src` 的各个字节在后面
/// 用未初始化的字节补齐，直到总大小达到 `size_of::<Dst>()`，
/// 这样得到的整体在当作 `Dst` 解释时必须是*有效的*。
///
/// 在这两种情况下，`Dst` 类型自身的所有安全前提条件也都必须满足。
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(transmute_prefix)]
/// use std::mem::transmute_prefix;
///
/// assert_eq!(unsafe { transmute_prefix::<[i32; 4], [i32; 2]>([1, 2, 3, 4]) }, [1, 2]);
///
/// let expected = if cfg!(target_endian = "little") { 0x34 } else { 0x12 };
/// assert_eq!(unsafe { transmute_prefix::<u16, u8>(0x1234) }, expected);
///
/// // Would be UB because the destination is incompletely initialized.
/// // transmute_prefix::<u8, u16>(123)
///
/// // OK because the destination is allowed to be partially initialized.
/// let _: std::mem::MaybeUninit<u16> = unsafe { transmute_prefix(123_u8) };
/// ```
#[unstable(feature = "transmute_prefix", issue = "155079")]
#[rustc_no_writable]
pub const unsafe fn transmute_prefix<Src, Dst>(src: Src) -> Dst {
    #[repr(C)]
    union Transmute<A, B> {
        a: ManuallyDrop<A>,
        b: ManuallyDrop<B>,
    }

    match const { Ord::cmp(&Src::SIZE, &Dst::SIZE) } {
        // SAFETY: When Dst is bigger, the union is the size of Dst
        Ordering::Less => unsafe {
            let a = transmute_neo(src);
            intrinsics::transmute_unchecked(Transmute::<Src, Dst> { a })
        },
        // SAFETY: When they're the same size, we can use the MIR primitive
        Ordering::Equal => unsafe { intrinsics::transmute_unchecked::<Src, Dst>(src) },
        // SAFETY: When Src is bigger, the union is the size of Src
        Ordering::Greater => unsafe {
            let u: Transmute<Src, Dst> = intrinsics::transmute_unchecked(src);
            transmute_neo(u.b)
        },
    }
}

/// 新版的 `transmute`，用这个名字单独提供出来，这样就能对它反复改进，
/// 而不用冒破坏那些使用“真正的” transmute 的代码的风险。
///
/// 它用 `const`-`assert` 来检查大小，而不是靠类型检查（typeck，编译器核对类型是否匹配的过程）里的一些取巧办法，
/// 除此之外，它在语义上和 `transmute` 完全相同。
///
/// 它不会以这个名字稳定下来（成为正式、长期保证不变的功能）。
///
/// # <a id="safety"></a>安全要求
///
/// 安全要求请参阅 [`transmute`]。
/// 这个函数在语义上和 `transmute` 完全相同。
///
/// [`transmute`]: crate::mem::transmute
///
/// # <a id="examples"></a>示例
///
/// ```
/// #![feature(transmute_neo)]
/// use std::mem::transmute_neo;
///
/// assert_eq!(unsafe { transmute_neo::<f32, u32>(0.0) }, 0);
/// ```
///
/// ```compile_fail,E0080
/// #![feature(transmute_neo)]
/// use std::mem::transmute_neo;
///
/// unsafe { transmute_neo::<u32, u16>(123) };
/// ```
#[unstable(feature = "transmute_neo", issue = "155079")]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[inline]
#[rustc_no_writable]
pub const unsafe fn transmute_neo<Src, Dst>(src: Src) -> Dst {
    const { assert!(Src::SIZE == Dst::SIZE) };

    // SAFETY: the const-assert just checked that they're the same size,
    // and any other safety invariants need to be upheld by the caller.
    unsafe { intrinsics::transmute_unchecked(src) }
}

/// 一种不透明类型（opaque type，看不到它内部是什么样的类型），用来表示枚举的判别值（discriminant，也就是枚举给每个变体分配的编号）。
///
/// 更多信息请看本模块中的 [`discriminant`] 函数。
#[stable(feature = "discriminant_value", since = "1.21.0")]
pub struct Discriminant<T>(<T as DiscriminantKind>::Discriminant);

/// 这是 [`Discriminant::ord`] 的实现细节。
#[unstable(feature = "discriminant_ord", issue = "165438")]
pub struct DiscriminantOrd<T>(<T as DiscriminantKind>::Discriminant);

impl<T> Discriminant<T> {
    /// 返回一个给这个 [`Discriminant`] 排序用的键。这个键的实现，就某种意义上来说
    /// 是不稳定的，这里说的是*语义化版本号*（semantic versioning，给软件版本编号的一套约定）方面。请不要把它和下面这个概念混为一谈：
    /// [*“不稳定排序”*]["unstable sort"]。
    ///
    /// 因为所有类型都有一个可以公开访问的 [`Discriminant`]，
    /// 不管该类型的顺序是否属于它的稳定性保证的一部分，
    /// 所以不能指望返回的 [`DiscriminantOrd`] 的确切顺序
    /// 在跨 crate（Rust 的代码包）使用时保持稳定。这一点和某个类型大小的
    /// 稳定性很相似，类型的大小是由 [`size_of`] 返回的。
    ///
    /// 来自枚举的判别值，会按照各个变体（variant，枚举的一种可能取值）在源码中
    /// 声明的先后顺序以及各自被赋予的值来排序，这和派生（derive，让编译器自动生成）出来的
    /// [`PartialOrd`] 和 [`Ord`] 实现是一致的。其他所有种类的判别值，它们的顺序
    /// 都是*未指定的*，不过*通常*都会被简单地判成相等。
    ///
    /// 使用这个函数的人，应当尽可能改为依赖 [`Ord`] 的实现，
    /// 也就是 `T` 实现的那一个。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(discriminant_ord)]
    ///
    /// use std::cmp::Ordering;
    /// use std::mem::discriminant;
    /// # use std::assert_matches;
    ///
    /// enum Foo { A(i32), B(i32) }
    ///
    /// // Equivalent variants will compare equal regardless of contained data
    /// assert_matches!(
    ///     discriminant(&Foo::A(1)).ord().cmp(&discriminant(&Foo::A(2)).ord()),
    ///     Ordering::Equal,
    /// );
    ///
    /// // Non-equivalent variants will compare not-equal
    /// assert_matches!(
    ///     discriminant(&Foo::A(1)).ord().cmp(&discriminant(&Foo::B(1)).ord()),
    ///     Ordering::Less | Ordering::Greater,
    /// );
    /// ```
    ///
    /// 上游的各个库和编译器随时都可以改变判别值的
    /// 确切顺序，除非文档明确说明了它是稳定的。
    /// 下面的代码*可能*随时失效：
    ///
    /// ```should_panic
    /// # #![feature(discriminant_ord)]
    /// #
    /// # use std::cmp::Ordering;
    /// # use std::mem::discriminant;
    /// # use std::assert_matches;
    /// #
    /// # enum Foo { B(i32), A(i32) } // Deliberately swapped so this example panics
    /// #
    /// // Foo::A is declared before Foo::B, but that ordering is not stable
    /// assert_matches!(
    ///     discriminant(&Foo::A(0)).ord().cmp(&discriminant(&Foo::B(0)).ord()),
    ///     Ordering::Less,
    /// );
    /// ```
    ///
    /// ["unstable sort"]: slice::sort_unstable
    #[unstable(feature = "discriminant_ord", issue = "165438")]
    #[must_use]
    #[inline]
    pub const fn ord(&self) -> DiscriminantOrd<T> {
        DiscriminantOrd::<T>(self.0)
    }
}

// N.B. These trait implementations cannot be derived because we don't want any bounds on T.

#[stable(feature = "discriminant_value", since = "1.21.0")]
impl<T> Copy for Discriminant<T> {}

#[stable(feature = "discriminant_value", since = "1.21.0")]
impl<T> clone::Clone for Discriminant<T> {
    fn clone(&self) -> Self {
        *self
    }
}

#[doc(hidden)]
#[unstable(feature = "trivial_clone", issue = "none")]
unsafe impl<T> TrivialClone for Discriminant<T> {}

#[stable(feature = "discriminant_value", since = "1.21.0")]
impl<T> cmp::PartialEq for Discriminant<T> {
    fn eq(&self, rhs: &Self) -> bool {
        self.0 == rhs.0
    }
}

#[stable(feature = "discriminant_value", since = "1.21.0")]
impl<T> cmp::Eq for Discriminant<T> {}

#[stable(feature = "discriminant_value", since = "1.21.0")]
impl<T> hash::Hash for Discriminant<T> {
    fn hash<H: hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

#[stable(feature = "discriminant_value", since = "1.21.0")]
impl<T> fmt::Debug for Discriminant<T> {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt.debug_tuple("Discriminant").field(&self.0).finish()
    }
}

#[unstable(feature = "discriminant_ord", issue = "165438")]
impl<T> Copy for DiscriminantOrd<T> {}

#[unstable(feature = "discriminant_ord", issue = "165438")]
impl<T> clone::Clone for DiscriminantOrd<T> {
    fn clone(&self) -> Self {
        *self
    }
}

#[doc(hidden)]
#[unstable(feature = "trivial_clone", issue = "none")]
unsafe impl<T> TrivialClone for DiscriminantOrd<T> {}

#[unstable(feature = "discriminant_ord", issue = "165438")]
impl<T> cmp::PartialEq for DiscriminantOrd<T> {
    fn eq(&self, rhs: &Self) -> bool {
        self.0 == rhs.0
    }
}

#[unstable(feature = "discriminant_ord", issue = "165438")]
impl<T> cmp::Eq for DiscriminantOrd<T> {}

#[unstable(feature = "discriminant_ord", issue = "165438")]
impl<T> hash::Hash for DiscriminantOrd<T> {
    fn hash<H: hash::Hasher>(&self, state: &mut H) {
        self.0.hash(state);
    }
}

#[unstable(feature = "discriminant_ord", issue = "165438")]
impl<T> fmt::Debug for DiscriminantOrd<T> {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt.debug_tuple("DiscriminantOrd").field(&self.0).finish()
    }
}

#[unstable(feature = "discriminant_ord", issue = "165438")]
impl<T> cmp::PartialOrd for DiscriminantOrd<T> {
    fn partial_cmp(&self, other: &Self) -> Option<cmp::Ordering> {
        self.0.partial_cmp(&other.0)
    }
}

#[unstable(feature = "discriminant_ord", issue = "165438")]
impl<T> cmp::Ord for DiscriminantOrd<T> {
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

/// 返回一个值，它能唯一地标识 `v` 所在的枚举变体（variant，枚举的一种可能取值）。
///
/// 如果 `T` 不是枚举，调用这个函数不会导致未定义行为（UB，Rust 不规定会发生什么），但
/// 返回值是未指定的。
///
/// # <a id="stability"></a>稳定性
///
/// 如果枚举的定义变了，枚举变体的判别值也可能跟着变。不过，只要用的是同一个编译器，某个变体的判别值
/// 在多次编译之间是不会变的。更多细节请看 [Rust 参考手册][Reference]，
/// 那里有进一步的说明。
///
/// [Reference]: ../../reference/items/enumerations.html#custom-discriminant-values-for-fieldless-enumerations
///
/// [`Discriminant<T>`] 的值和 `T` 中的任何*自由生命周期*（free lifetime，像普通参数那样直接写出来的生命周期）都没有关系。因此，
/// 把 `Discriminant<Foo<'a>>` 当作 `Discriminant<Foo<'b>>` 来读或写（无论是通过
/// [`transmute`] 还是别的办法），永远是健全的（不会造成未定义行为）。但请注意，这一点对其他种类的
/// 泛型参数，以及对高阶生命周期（higher-ranked lifetime，意思是“对任意生命周期都成立”）来说，**并不**成立；`Discriminant<Foo<A>>` 和
/// `Discriminant<Foo<B>>`，以及 `Discriminant<Bar<dyn for<'a> Trait<'a>>>` 和
/// `Discriminant<Bar<dyn Trait<'static>>>`，可能互不兼容。
///
/// # <a id="examples"></a>示例
///
/// 可以用它来比较带有数据的枚举，同时不管
/// 数据具体是什么：
///
/// ```
/// use std::mem;
///
/// enum Foo { A(&'static str), B(i32), C(i32) }
///
/// assert_eq!(mem::discriminant(&Foo::A("bar")), mem::discriminant(&Foo::A("baz")));
/// assert_eq!(mem::discriminant(&Foo::B(1)), mem::discriminant(&Foo::B(2)));
/// assert_ne!(mem::discriminant(&Foo::B(3)), mem::discriminant(&Foo::C(3)));
/// ```
///
/// ## <a id="accessing-the-numeric-value-of-the-discriminant"></a>获取判别值的数值
///
/// 注意，用 [`transmute`] 把 [`Discriminant`] 转换成基本类型（primitive，像整数这样的简单类型）是*未定义行为*！
///
/// 如果一个枚举只有单元变体（不带任何数据的变体），那么可以通过
/// [`as`] 强制转换来获取判别值的数值：
///
/// ```
/// enum Enum {
///     Foo,
///     Bar,
///     Baz,
/// }
///
/// assert_eq!(0, Enum::Foo as isize);
/// assert_eq!(1, Enum::Bar as isize);
/// assert_eq!(2, Enum::Baz as isize);
/// ```
///
/// 如果一个枚举明确选用了[原始表示形式][primitive representation]来存放它的判别值，
/// 那么就可以用指针去读取存放判别值的那块内存位置。
/// 但是，对于使用[默认表示形式][default representation]的枚举，**不能**这样做，因为
/// 判别值采用什么样的布局（layout，数据在内存里怎样排列）、存放在哪里，都是没有定义的——它甚至可能
/// 根本没有被存储！
///
/// [`as`]: ../../std/keyword.as.html
/// [primitive representation]: ../../reference/type-layout.html#primitive-representations
/// [default representation]: ../../reference/type-layout.html#the-default-representation
/// ```
/// #[repr(u8)]
/// enum Enum {
///     Unit,
///     Tuple(bool),
///     Struct { a: bool },
/// }
///
/// impl Enum {
///     fn discriminant(&self) -> u8 {
///         // SAFETY: Because `Self` is marked `repr(u8)`, its layout is a `repr(C)` `union`
///         // between `repr(C)` structs, each of which has the `u8` discriminant as its first
///         // field, so we can read the discriminant without offsetting the pointer.
///         unsafe { *<*const _>::from(self).cast::<u8>() }
///     }
/// }
///
/// let unit_like = Enum::Unit;
/// let tuple_like = Enum::Tuple(true);
/// let struct_like = Enum::Struct { a: false };
/// assert_eq!(0, unit_like.discriminant());
/// assert_eq!(1, tuple_like.discriminant());
/// assert_eq!(2, struct_like.discriminant());
///
/// // ⚠️ This is undefined behavior. Don't do this. ⚠️
/// // assert_eq!(0, unsafe { std::mem::transmute::<_, u8>(std::mem::discriminant(&unit_like)) });
/// ```
#[stable(feature = "discriminant_value", since = "1.21.0")]
#[rustc_const_stable(feature = "const_discriminant", since = "1.75.0")]
#[rustc_diagnostic_item = "mem_discriminant"]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
pub const fn discriminant<T>(v: &T) -> Discriminant<T> {
    Discriminant(intrinsics::discriminant_value(v))
}

/// 返回枚举类型 `T` 中变体的个数。
///
/// 如果 `T` 不是枚举，调用这个函数不会导致未定义行为（UB，Rust 不规定会发生什么），但
/// 返回值是未指定的。同样，如果 `T` 是一个变体个数超过 `usize::MAX` 的枚举，
/// 返回值也是未指定的。无值变体（uninhabited，不可能存在任何值的变体）也会被计入。
///
/// 注意，枚举将来可能会增加新的变体，
/// 而这属于非破坏性变更（non-breaking change，不会让已有代码失效的改动），例如它被标上了 `#[non_exhaustive]` 的时候；
/// 这样一来，这个函数的结果就会改变。
///
/// # <a id="examples"></a>示例
///
/// ```
/// # #![feature(variant_count)]
///
/// use std::mem;
///
/// enum Void {}
/// enum Foo { A(&'static str), B(i32), C(i32) }
///
/// assert_eq!(mem::variant_count::<Void>(), 0);
/// assert_eq!(mem::variant_count::<Foo>(), 3);
///
/// assert_eq!(mem::variant_count::<Option<!>>(), 2);
/// assert_eq!(mem::variant_count::<Result<!, !>>(), 2);
/// ```
#[inline(always)]
#[must_use]
#[unstable(feature = "variant_count", issue = "73662")]
#[rustc_const_unstable(feature = "variant_count", issue = "73662")]
#[rustc_diagnostic_item = "mem_variant_count"]
pub const fn variant_count<T>() -> usize {
    const { intrinsics::variant_count::<T>() }
}

/// 为类型的各种有用属性提供关联常量，
/// 让它们在我们的代码里有一个统一的标准写法，读起来也更容易。
///
/// 它放在这里只是为了简化这个库（library）里我们需要做的所有 ZST（零大小类型，也就是不占内存的类型）检查。
/// 它目前并没有处在走向稳定化的过程中（暂时不打算成为正式、长期保证不变的功能）。
#[doc(hidden)]
#[unstable(feature = "sized_type_properties", issue = "none")]
pub trait SizedTypeProperties: Sized {
    #[doc(hidden)]
    #[unstable(feature = "sized_type_properties", issue = "none")]
    #[lang = "mem_size_const"]
    const SIZE: usize = intrinsics::size_of::<Self>();

    #[doc(hidden)]
    #[unstable(feature = "sized_type_properties", issue = "none")]
    #[lang = "mem_align_const"]
    const ALIGN: usize = intrinsics::align_of::<Self>();

    #[doc(hidden)]
    #[unstable(feature = "sized_type_properties", issue = "none")]
    const ALIGNMENT: Alignment = {
        // This can't panic since type alignment is always a power of two.
        Alignment::new(Self::ALIGN).unwrap()
    };

    /// 如果这个类型不需要任何存储空间，就是 `true`。
    /// 如果它的[大小](size_of)大于零，就是 `false`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(sized_type_properties)]
    /// use core::mem::SizedTypeProperties;
    ///
    /// fn do_something_with<T>() {
    ///     if T::IS_ZST {
    ///         // ... special approach ...
    ///     } else {
    ///         // ... the normal thing ...
    ///     }
    /// }
    ///
    /// struct MyUnit;
    /// assert!(MyUnit::IS_ZST);
    ///
    /// // For negative checks, consider using UFCS to emphasize the negation
    /// assert!(!<i32>::IS_ZST);
    /// // As it can sometimes hide in the type otherwise
    /// assert!(!String::IS_ZST);
    /// ```
    #[doc(hidden)]
    #[unstable(feature = "sized_type_properties", issue = "none")]
    const IS_ZST: bool = Self::SIZE == 0;

    #[doc(hidden)]
    #[unstable(feature = "sized_type_properties", issue = "none")]
    const LAYOUT: Layout = {
        // SAFETY: if the type is instantiated, rustc already ensures that its
        // layout is valid. Use the unchecked constructor to avoid inserting a
        // panicking codepath that needs to be optimized out.
        unsafe { Layout::from_size_align_unchecked(Self::SIZE, Self::ALIGN) }
    };

    /// `[Self]` 可以安全使用的最大长度。
    ///
    /// 比这更大的值会让 `size_of_val` 的结果超出 `isize::MAX`，
    /// 而单个对象是绝不允许出现这种情况的。
    #[doc(hidden)]
    #[unstable(feature = "sized_type_properties", issue = "none")]
    const MAX_SLICE_LEN: usize = match Self::SIZE {
        0 => usize::MAX,
        n => (isize::MAX as usize) / n,
    };
}
#[doc(hidden)]
#[unstable(feature = "sized_type_properties", issue = "none")]
impl<T> SizedTypeProperties for T {}

/// 展开后得到某个字段相对于给定类型起始位置的字节偏移量（offset，相距多少个字节）。
///
/// 这个类型可以是 `struct`、`enum`、`union` 或者元组。
///
/// 这个字段可以是嵌套的字段（`field1.field2`），但不能是数组下标。
/// 这个字段必须在调用处是可见的。
///
/// 偏移量以 [`usize`] 类型返回。
///
/// # <a id="offsets-of-and-in-dynamically-sized-types"></a>动态大小类型自身的偏移量，以及它内部字段的偏移量
///
/// 字段的类型必须是 [`Sized`]（大小已知的），但这个字段可以位于一个[动态大小][dynamically sized]的容器里。
/// 如果字段的类型是动态大小的，那你就不能用 `offset_of!`（因为这个字段的
/// 对齐方式（alignment，地址必须是多少的倍数）可能也是动态的，因而它的偏移量也可能动态变化），而必须改为从一个
/// 指向该容器的真实指针来取得偏移量。
///
/// ```
/// # use core::mem;
/// # use core::fmt::Debug;
/// #[repr(C)]
/// pub struct Struct<T: ?Sized> {
///     a: u8,
///     b: T,
/// }
///
/// #[derive(Debug)]
/// #[repr(C, align(4))]
/// struct Align4(u32);
///
/// assert_eq!(mem::offset_of!(Struct<dyn Debug>, a), 0); // OK — Sized field
/// assert_eq!(mem::offset_of!(Struct<Align4>, b), 4); // OK — not DST
///
/// // assert_eq!(mem::offset_of!(Struct<dyn Debug>, b), 1);
/// // ^^^ error[E0277]: ... cannot be known at compilation time
///
/// // To obtain the offset of a !Sized field, examine a concrete value
/// // instead of using offset_of!.
/// let value: Struct<Align4> = Struct { a: 1, b: Align4(2) };
/// let ref_unsized: &Struct<dyn Debug> = &value;
/// let offset_of_b = unsafe {
///     (&raw const ref_unsized.b).byte_offset_from_unsigned(ref_unsized)
/// };
/// assert_eq!(offset_of_b, 4);
/// ```
///
/// 如果你需要取得某个 `!Sized` 类型中一个字段的偏移量，那么，由于这个偏移量可能
/// 取决于实际存储的那个值（特别是，`dyn Trait` 的值的
/// 对齐方式是动态确定的），你必须从一个具体的引用
/// 或者指针那里取得偏移量，所以不带上这样的引用或指针，你就没法用 `offset_of!` 来干活。
///
/// # <a id="layout-is-subject-to-change"></a>布局可能会改变
///
/// 请注意，类型的布局（layout，数据在内存里怎样排列）一般来说[可能会改变，并且
/// 和平台有关](https://doc.rust-lang.org/reference/type-layout.html)。如果
/// 需要布局保持稳定，可以考虑使用[显式的 `repr` 属性][explicit `repr` attribute]。
///
/// Rust 保证：在程序运行的整个期间，某个给定类型中某个给定字段的偏移量
/// 不会改变。不过，同一个程序经过两次不同的编译，
/// 可能得到不同的布局。另外，即使在同一次
/// 程序运行过程中，对于那些*相似*但
/// 并非*完全相同*的类型，也不做任何保证，例如：
///
/// ```
/// struct Wrapper<T, U>(T, U);
///
/// type A = Wrapper<u8, u8>;
/// type B = Wrapper<u8, i8>;
///
/// // Not necessarily identical even though `u8` and `i8` have the same layout!
/// // assert_eq!(mem::offset_of!(A, 1), mem::offset_of!(B, 1));
///
/// #[repr(transparent)]
/// struct U8(u8);
///
/// type C = Wrapper<u8, U8>;
///
/// // Not necessarily identical even though `u8` and `U8` have the same layout!
/// // assert_eq!(mem::offset_of!(A, 1), mem::offset_of!(C, 1));
///
/// struct Empty<T>(core::marker::PhantomData<T>);
///
/// // Not necessarily identical even though `PhantomData` always has the same layout!
/// // assert_eq!(mem::offset_of!(Empty<u8>, 0), mem::offset_of!(Empty<i8>, 0));
/// ```
///
/// [explicit `repr` attribute]: https://doc.rust-lang.org/reference/type-layout.html#representations
///
/// # <a id="unstable-features"></a>不稳定特性
///
/// 下面这些不稳定特性扩展了 `offset_of!` 的功能：
///
/// * [`offset_of_enum`]——允许像访问字段那样访问 `enum` 的变体。
/// * [`offset_of_slice`]——允许取得 `[T]` 类型中某个字段的偏移量。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::mem;
/// #[repr(C)]
/// struct FieldStruct {
///     first: u8,
///     second: u16,
///     third: u8
/// }
///
/// assert_eq!(mem::offset_of!(FieldStruct, first), 0);
/// assert_eq!(mem::offset_of!(FieldStruct, second), 2);
/// assert_eq!(mem::offset_of!(FieldStruct, third), 4);
///
/// #[repr(C)]
/// struct NestedA {
///     b: NestedB
/// }
///
/// #[repr(C)]
/// struct NestedB(u8);
///
/// assert_eq!(mem::offset_of!(NestedA, b.0), 0);
/// ```
///
/// [dynamically sized]: https://doc.rust-lang.org/reference/dynamically-sized-types.html
/// [`offset_of_enum`]: https://doc.rust-lang.org/nightly/unstable-book/language-features/offset-of-enum.html
/// [`offset_of_slice`]: https://doc.rust-lang.org/nightly/unstable-book/language-features/offset-of-slice.html
#[stable(feature = "offset_of", since = "1.77.0")]
#[diagnostic::on_unmatched_args(
    note = "this macro expects a container type and a (nested) field path, like `offset_of!(Type, field)`"
)]
#[doc(alias = "memoffset")]
#[allow_internal_unstable(core_intrinsics, internal_syntax)]
#[diagnostic::opaque]
pub macro offset_of($Container:ty, $($fields:expr)+ $(,)?) {
    const { k#offset_of($Container, $($fields)+) }
}

/// 为有值的 ZST 类型 `T`（inhabited ZST，也就是至少能存在一个值、并且不占内存的类型）创建一个全新的实例。
///
/// 在下面这种地方，请优先用它，而不是 [`zeroed`]、[`uninitialized`] 或 [`transmute_copy`]：
/// 你知道 `T` 是零大小类型，却没有
/// （像 [`Default`] 这样的）能让你用安全代码创建出实例的约束。
///
/// 如果你不确定 `T` 是不是有值的 ZST，那就应该
/// 使用 [`MaybeUninit`]，而不是这个函数。
///
/// # <a id="panics"></a>可能引发 panic 的情况
///
/// 当 `size_of::<T>() != 0` 时。
///
/// # <a id="safety"></a>安全要求
///
/// - `T` 必须是*[有值的][inhabited]*（inhabited），也就是说，要能构造出它的值。这意味着，
///   像没有任何变体的枚举和 [`!`] 这样的类型，凭空变出它们的值是不健全的（unsound，会破坏 Rust 的安全保证）。
/// - 你使用这个值的方式，不能违反该类型的任何*安全性*
///   不变量。
///
/// 虽然为一个有值的 ZST 创建一个*有效的*实例很容易，因为在它的表示形式里
/// 没有任何位（bit），这就意味着它只可能有一个值，但这
/// 并不表示这样做永远是*健全*的。
///
/// 例如，一个库可以设计出大小为零（不占任何字节）的令牌（token，一种当“凭证”用的小对象），并且让它们是 `!Default + !Clone` 的（没有默认值，也不能克隆），
/// 这样就能限制令牌的创建：只有负责初始化某些状态、或者划定一个作用域的函数，才能创建它们。可要是凭空变出这样一个
/// 令牌，就可能破坏不变量（invariant，必须始终成立的规则），并导致不健全（unsoundness，指破坏了 Rust 的安全保证）。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::mem::conjure_zst;
///
/// assert_eq!(unsafe { conjure_zst::<()>() }, ());
/// assert_eq!(unsafe { conjure_zst::<[i32; 0]>() }, []);
/// ```
///
/// [inhabited]: https://doc.rust-lang.org/reference/glossary.html#inhabited
#[stable(feature = "mem_conjure_zst", since = "1.100.0")]
#[rustc_const_stable(feature = "mem_conjure_zst", since = "1.100.0")]
#[rustc_allow_const_fn_unstable(const_type_name)] // type_name() called only at run time
pub const unsafe fn conjure_zst<T>() -> T {
    const_assert!(
        T::IS_ZST,
        "mem::conjure_zst invoked on a non-zero-sized type",
        "mem::conjure_zst invoked on type {name}, which is not zero-sized",
        name: &str = crate::any::type_name::<T>()
    );

    // SAFETY: because the caller must guarantee that it's inhabited and zero-sized,
    // there's nothing in the representation that needs to be set.
    // `assume_init` calls `assert_inhabited`, so we don't need to here.
    unsafe {
        #[allow(clippy::uninit_assumed_init)]
        MaybeUninit::uninit().assume_init()
    }
}
