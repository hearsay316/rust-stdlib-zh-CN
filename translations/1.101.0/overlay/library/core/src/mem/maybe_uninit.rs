use crate::any::type_name;
use crate::clone::TrivialClone;
use crate::marker::{Destruct, Freeze};
use crate::mem::{ManuallyDrop, transmute_neo};
use crate::{fmt, intrinsics, ptr, slice};

/// 这是个包装类型（把另一个类型的值包起来的类型），可用来构造未初始化（尚未设好初始值）的 `T` 实例。
///
/// # <a id="initialization-invariant"></a>初始化不变条件（初始化必须一直满足的条件）
///
/// 通常，编译器会假定变量已经[正确初始化，也就是“有效”][validity]。
/// 具体要求由变量的类型决定。例如，
/// 引用类型的变量必须对齐（地址符合类型要求），也不能是空指针。这条不变条件
/// *始终*要满足，即使是在不安全代码里。因此，如果用全零来初始化一个
/// 引用类型的变量，就会立刻触发未定义行为（程序不再保证按预期运行），
/// 无论之后有没有用这个引用访问内存：
///
/// ```rust,no_run
/// # #![allow(invalid_value)]
/// use std::mem::{self, MaybeUninit};
///
/// let x: &i32 = unsafe { mem::zeroed() }; // undefined behavior! ⚠️
/// // The equivalent code with `MaybeUninit<&i32>`:
/// let x: &i32 = unsafe { MaybeUninit::zeroed().assume_init() }; // undefined behavior! ⚠️
/// ```
///
/// 编译器会利用这条规则来做各种优化，比如省去
/// 运行时检查（程序运行时才做的检查），以及改进 `enum` 的内存布局（各部分在内存中的排法）。
///
/// 同样，完全未初始化的内存里可以有任意内容，而 `bool`
/// 只能是 `true` 或 `false`。所以，创建未初始化的 `bool` 会触发未定义行为：
///
/// ```rust,no_run
/// # #![allow(invalid_value)]
/// use std::mem::{self, MaybeUninit};
///
/// let b: bool = unsafe { mem::uninitialized() }; // undefined behavior! ⚠️
/// // The equivalent code with `MaybeUninit<bool>`:
/// let b: bool = unsafe { MaybeUninit::uninit().assume_init() }; // undefined behavior! ⚠️
/// ```
///
/// 未初始化的内存还有一点特殊：它没有固定值（这里说的“固定”，
/// 意思是“不写入就不会变”）。反复读取同一个未初始化的字节，
/// 每次可能得到不同结果。因此，变量里含有
/// 未初始化的数据就是未定义行为，即使这个变量是整数类型。整数类型本来可以容纳
/// 任意*固定*的位模式（一串二进制位）：
///
/// ```rust,no_run
/// # #![allow(invalid_value)]
/// use std::mem::{self, MaybeUninit};
///
/// let x: i32 = unsafe { mem::uninitialized() }; // undefined behavior! ⚠️
/// // The equivalent code with `MaybeUninit<i32>`:
/// let x: i32 = unsafe { MaybeUninit::uninit().assume_init() }; // undefined behavior! ⚠️
/// ```
///
/// 反过来，有时不必把 `MaybeUninit` 里的*所有*字节都初始化，
/// 就可以调用 `assume_init`。例如，不必初始化填充字节（为了对齐而留出的字节）。
/// 下面逐字段初始化结构体的例子就展示了这一点。
///
/// 另外，多数类型除了满足类型层面上的初始化条件，还得满足各自额外的条件。
/// 例如，用 `1` 填充初始化的 [`Vec<T>`]
/// 会被认为已经初始化（按当前实现如此，
/// 但这不构成稳定保证）。这是因为就编译器知道的条件而言，
/// 只要求数据指针不是空指针。造出这样的 `Vec<T>` 不会
/// *立刻*触发未定义行为，但对它进行大多数
/// 安全操作时（包括销毁它），就会触发未定义行为。
///
/// [`Vec<T>`]: ../../std/vec/struct.Vec.html
///
/// # <a id="examples"></a>示例
///
/// `MaybeUninit<T>` 让不安全代码能处理未初始化的数据。
/// 它在告诉编译器：这里的数据可能*还没有*
/// 初始化：
///
/// ```rust
/// use std::mem::MaybeUninit;
///
/// // Create an explicitly uninitialized reference. The compiler knows that data inside
/// // a `MaybeUninit<T>` may be invalid, and hence this is not UB:
/// let mut x = MaybeUninit::<&i32>::uninit();
/// // Set it to a valid value.
/// x.write(&0);
/// // Extract the initialized data -- this is only allowed *after* properly
/// // initializing `x`!
/// let x = unsafe { x.assume_init() };
/// ```
///
/// 编译器知道这一点，就不会对这段代码作出错误的假设或据此进行优化。
///
/// 可以把 `MaybeUninit<T>` 想象成有点像 `Option<T>`，但它
/// 不会在运行时记录状态，也不做安全检查。
///
/// ## <a id="out-pointers"></a>输出指针（指向用来存结果的位置）
///
/// 可以用 `MaybeUninit<T>` 实现“输出指针”：函数不直接返回数据，
/// 而是接收一个指向某块未初始化内存的指针，把
/// 结果写到那里。如果调用者需要决定
/// 存放结果的内存怎么分配，而且希望省掉
/// 不必要的移动，这个办法就有用。
///
/// ```
/// use std::mem::MaybeUninit;
///
/// unsafe fn make_vec(out: *mut Vec<i32>) {
///     // `write` does not drop the old contents, which is important.
///     unsafe { out.write(vec![1, 2, 3]); }
/// }
///
/// let mut v = MaybeUninit::uninit();
/// unsafe { make_vec(v.as_mut_ptr()); }
/// // Now we know `v` is initialized! This also makes sure the vector gets
/// // properly dropped.
/// let v = unsafe { v.assume_init() };
/// assert_eq!(&v, &[1, 2, 3]);
/// ```
///
/// ## <a id="initializing-an-array-element-by-element"></a>逐个元素初始化数组
///
/// 可以用 `MaybeUninit<T>` 逐个初始化大型数组中的元素：
///
/// ```
/// use std::mem::{self, MaybeUninit};
///
/// let data = {
///     // Create an uninitialized array of `MaybeUninit`.
///     let mut data: [MaybeUninit<Vec<u32>>; 1000] = [const { MaybeUninit::uninit() }; 1000];
///
///     // Dropping a `MaybeUninit` does nothing, so if there is a panic during this loop,
///     // we have a memory leak, but there is no memory safety issue.
///     for elem in &mut data[..] {
///         elem.write(vec![42]);
///     }
///
///     // Everything is initialized. Transmute the array to the
///     // initialized type.
///     unsafe { mem::transmute::<_, [Vec<u32>; 1000]>(data) }
/// };
///
/// assert_eq!(&data[0], &[42]);
/// ```
///
/// 也可以使用只初始化了一部分元素的数组。
/// 这类数组可能出现在底层数据结构里。
///
/// ```
/// use std::mem::MaybeUninit;
///
/// // Create an uninitialized array of `MaybeUninit`.
/// let mut data: [MaybeUninit<String>; 1000] = [const { MaybeUninit::uninit() }; 1000];
/// // Count the number of elements we have assigned.
/// let mut data_len: usize = 0;
///
/// for elem in &mut data[0..500] {
///     elem.write(String::from("hello"));
///     data_len += 1;
/// }
///
/// // For each item in the array, drop if we allocated it.
/// for elem in &mut data[0..data_len] {
///     unsafe { elem.assume_init_drop(); }
/// }
/// ```
///
/// ## <a id="initializing-a-struct-field-by-field"></a>逐个字段初始化结构体
///
/// 可以使用 `MaybeUninit<T>` 和 [`&raw mut`] 语法，逐个初始化结构体的字段：
///
/// ```rust
/// use std::mem::MaybeUninit;
///
/// #[derive(Debug, PartialEq)]
/// pub struct Foo {
///     name: String,
///     list: Vec<u8>,
/// }
///
/// let foo = {
///     let mut uninit: MaybeUninit<Foo> = MaybeUninit::uninit();
///     let ptr = uninit.as_mut_ptr();
///
///     // Initializing the `name` field
///     // Using `write` instead of assignment via `=` to not call `drop` on the
///     // old, uninitialized value.
///     unsafe { (&raw mut (*ptr).name).write("Bob".to_string()); }
///
///     // Initializing the `list` field
///     // If there is a panic here, then the `String` in the `name` field leaks.
///     unsafe { (&raw mut (*ptr).list).write(vec![0, 1, 2]); }
///
///     // All the fields are initialized, so we call `assume_init` to get an initialized Foo.
///     unsafe { uninit.assume_init() }
/// };
///
/// assert_eq!(
///     foo,
///     Foo {
///         name: "Bob".to_string(),
///         list: vec![0, 1, 2]
///     }
/// );
/// ```
/// [`&raw mut`]: https://doc.rust-lang.org/reference/types/pointer.html#r-type.pointer.raw.constructor
/// [validity]: ../../reference/behavior-considered-undefined.html#r-undefined.validity
///
/// 注意，这里没初始化填充字节（为了对齐留下的字节）。这没关系，因为它们不用
/// 初始化。事实上，就算初始化了 `uninit` 的填充字节，复制结果时也会丢掉这些字节：
/// 无论 `uninit` 的填充字节里原来是什么，
/// 它们在 `foo` 中都会是未初始化的。
///
/// # <a id="layout-1"></a>布局
///
/// `MaybeUninit<T>` 保证与 `T` 有着相同的大小、对齐要求和 ABI（程序的二进制接口约定）：
///
/// ```rust
/// use std::mem::MaybeUninit;
/// assert_eq!(size_of::<MaybeUninit<u64>>(), size_of::<u64>());
/// assert_eq!(align_of::<MaybeUninit<u64>>(), align_of::<u64>());
/// ```
///
/// 不过，*包含* `MaybeUninit<T>` 的类型不一定保持原有的
/// 内存布局（各部分在内存中的排法）。通常，Rust 不保证 `Foo<T>` 的字段顺序与
/// `Foo<U>` 相同，即使 `T` 和 `U` 的大小和对齐要求都相同。另外，任何
/// 位值对 `MaybeUninit<T>` 都有效，因此编译器不能利用非零保证或空位填充（利用类型原本用不到的位模式）
/// 来优化。这可能会使类型变大：
///
/// ```rust
/// # use std::mem::MaybeUninit;
/// assert_eq!(size_of::<Option<bool>>(), 1);
/// assert_eq!(size_of::<Option<MaybeUninit<bool>>>(), 2);
/// ```
///
/// 如果 `T` 可以安全地用于 FFI（让不同语言编写的代码互相调用的接口），`MaybeUninit<T>` 也可以。
///
/// 虽然 `MaybeUninit` 带有 `#[repr(transparent)]`（表明其大小、
/// 对齐要求和 ABI 与 `T` 相同），上面提到的限制*仍然*成立。`Option<T>` 和
/// `Option<MaybeUninit<T>>` 的大小还是可能不同。含有一个
/// `T` 类型字段的类型，其布局和大小也可能不同于将该字段换成 `MaybeUninit<T>` 后的情况。
/// `MaybeUninit` 是一个联合体（union，多个字段共用同一块内存）类型，而联合体上的 `#[repr(transparent)]` 还是不稳定的特性（尚未定稿；见[跟进这件事的
/// issue](https://github.com/rust-lang/rust/issues/60405)）。随着时间推移，
/// 用在联合体上的 `#[repr(transparent)]` 到底保证什么，可能会变化，`MaybeUninit` 也可能
/// 继续使用、也可能不再使用 `#[repr(transparent)]`。话虽如此，`MaybeUninit<T>` *永远*保证它具有
/// 与 `T` 相同的大小、对齐要求和 ABI；只是 `MaybeUninit` 实现这一保证的
/// 方式可能会变化。
///
/// 注意，尽管 `T` 和 `MaybeUninit<T>` 在 ABI 上兼容，
/// 但用 transmute（强行按另一个类型重新解释）把 `&mut T` 转成 `&mut MaybeUninit<T>`，再交给安全代码，
/// 仍然是不健全的（不再保证内存安全），因为这会让安全代码访问未初始化的内存：
///
/// ```rust,no_run
/// use core::mem::MaybeUninit;
///
/// fn unsound_transmute<T>(val: &mut T) -> &mut MaybeUninit<T> {
///     unsafe { core::mem::transmute(val) }
/// }
///
/// fn main() {
///     let mut code = 0;
///     let code = &mut code;
///     let code2 = unsound_transmute(code);
///     *code2 = MaybeUninit::uninit();
///     std::process::exit(*code); // UB! Accessing uninitialized memory.
/// }
/// ```
///
/// # <a id="validity"></a>有效性
///
/// `MaybeUninit<T>` 没有有效性要求——任何长度合适的[字节][bytes]
/// 序列，不管已经初始化还是未初始化，都是一种有效的
/// 表示形式。
///
/// 移动或复制一个 `MaybeUninit<T>` 类型的值（也就是做一次“按类型复制”），会原样保留
/// 其中一些字节的内容：在这个值的表示形式里，凡是属于类型
/// `T` 的非填充字节，它们的[来源（指针附带的内存访问权限信息）][provenance]也会一并保留，
/// 一字不差。
///
/// 因此，可以用 `MaybeUninit` 让一个值来回转换：先把类型为
/// `T` 的值转成类型 `MaybeUninit<U>`，再转回类型 `T`，同时保住
/// 原来的值，前提是满足两个条件。第一个条件是，类型 `U` 的大小
/// 必须和类型 `T` 相同。第二个条件是，在类型 `U` 有填充字节的每个字节位置上，
/// 这个值的表示形式里对应的那些字节都必须是
/// 未初始化的。
///
/// 例如，由于类型 `[u8; size_of::<T>]` 没有
/// 填充字节，所以对任何类型 `T` 来说，下面这段代码都符合安全要求，并且会返回
/// 原来的值：
///
/// ```rust,no_run
/// # use core::mem::{MaybeUninit, transmute};
/// # struct T;
/// fn identity(t: T) -> T {
///     unsafe {
///         let u: MaybeUninit<[u8; size_of::<T>()]> = transmute(t);
///         transmute(u) // OK.
///     }
/// }
/// ```
///
/// 注意：复制一个含有引用的值时，可能会隐式地重新借用（reborrow，以原引用为基础再借一次）这些引用，
/// 这样一来，返回值的来源（指针附带的内存访问权限信息）可能不同于原值。
/// 即使是直接返回传入值的恒等函数，也是一样：
///
/// ```rust,no_run
/// fn trivial_identity<T>(t: T) -> T { t }
/// ```
///
/// 注意：如果一个值在本应是填充字节的位置存有已初始化的字节，
/// 移动或复制这个值时，可能会丢掉那些字节原有的
/// 内容。因此，虽然原值不变，
/// 用来*表示*这个值的字节却可能改变。同样，
/// 这也适用于 `trivial_identity`。
///
/// 注意：如果类型 `U` 的填充字节位置，
/// 在原值中对应的是已初始化的字节，来回转换就可能
/// 触发未定义行为，或得到不同的值。例如，下面的做法
/// 不符合安全要求，因为 `T` 要求所有字节都已初始化：
///
/// ```rust,no_run
/// # use core::mem::{MaybeUninit, transmute};
/// #[repr(C)] struct T([u8; 4]);
/// #[repr(C)] struct U(u8, u16);
/// fn unsound_identity(t: T) -> T {
///     unsafe {
///         let u: MaybeUninit<U> = transmute(t);
///         transmute(u) // UB.
///     }
/// }
/// ```
///
/// 反过来，下面的做法符合安全要求，因为 `T` 允许值的表示中
/// 有未初始化的字节。不过，来回转换可能会改变这个值：
///
/// ```rust,no_run
/// # use core::mem::{MaybeUninit, transmute};
/// #[repr(C)] struct T(MaybeUninit<[u8; 4]>);
/// #[repr(C)] struct U(u8, u16);
/// fn non_identity(t: T) -> T {
///     unsafe {
///         // May lose an initialized byte.
///         let u: MaybeUninit<U> = transmute(t);
///         transmute(u)
///     }
/// }
/// ```
///
/// [bytes]: ../../reference/memory-model.html#bytes
/// [provenance]: crate::ptr#provenance
#[stable(feature = "maybe_uninit", since = "1.36.0")]
// Lang item so we can wrap other types in it. This is useful for coroutines.
#[lang = "maybe_uninit"]
#[derive(Copy)]
#[repr(transparent)]
#[rustc_pub_transparent]
pub union MaybeUninit<T> {
    uninit: (),
    value: ManuallyDrop<T>,
}

#[stable(feature = "maybe_uninit", since = "1.36.0")]
impl<T: Copy> Clone for MaybeUninit<T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        // Not calling `T::clone()`, we cannot know if we are initialized enough for that.
        *self
    }
}

// SAFETY: the clone implementation is a copy, see above.
#[doc(hidden)]
#[unstable(feature = "trivial_clone", issue = "none")]
unsafe impl<T> TrivialClone for MaybeUninit<T> where MaybeUninit<T>: Clone {}

#[stable(feature = "maybe_uninit_debug", since = "1.41.0")]
impl<T> fmt::Debug for MaybeUninit<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // NB: there is no `.pad_fmt` so we can't use a simpler `format_args!("MaybeUninit<{..}>").
        let full_name = type_name::<Self>();
        let prefix_len = full_name.find("MaybeUninit").unwrap();
        f.pad(&full_name[prefix_len..])
    }
}

impl<T> MaybeUninit<T> {
    /// 用给定值初始化并创建一个新的 `MaybeUninit<T>`。
    /// 可以安全地对这个函数的返回值调用 [`assume_init`]。
    ///
    /// 注意：销毁 `MaybeUninit<T>` 时，绝不会运行 `T` 的析构代码（用来清理值的代码）。
    /// 如果 `T` 已初始化，你得负责让它得到清理。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// use std::mem::MaybeUninit;
    ///
    /// let v: MaybeUninit<Vec<u8>> = MaybeUninit::new(vec![42]);
    /// # // Prevent leaks for Miri
    /// # unsafe { let _ = MaybeUninit::assume_init(v); }
    /// ```
    ///
    /// [`assume_init`]: MaybeUninit::assume_init
    #[stable(feature = "maybe_uninit", since = "1.36.0")]
    #[rustc_const_stable(feature = "const_maybe_uninit", since = "1.36.0")]
    #[must_use = "use `forget` to avoid running Drop code"]
    #[inline(always)]
    pub const fn new(val: T) -> MaybeUninit<T> {
        MaybeUninit { value: ManuallyDrop::new(val) }
    }

    /// 创建一个新的、处于未初始化状态的 `MaybeUninit<T>`。
    ///
    /// 注意：销毁 `MaybeUninit<T>` 时，绝不会运行 `T` 的析构代码。
    /// 如果 `T` 已初始化，你得负责让它得到清理。
    ///
    /// 可以在[类型文档][MaybeUninit]里找到一些示例。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// use std::mem::MaybeUninit;
    ///
    /// let v: MaybeUninit<String> = MaybeUninit::uninit();
    /// ```
    #[stable(feature = "maybe_uninit", since = "1.36.0")]
    #[rustc_const_stable(feature = "const_maybe_uninit", since = "1.36.0")]
    #[must_use]
    #[inline(always)]
    #[rustc_diagnostic_item = "maybe_uninit_uninit"]
    pub const fn uninit() -> MaybeUninit<T> {
        MaybeUninit { uninit: () }
    }

    /// 创建一个新的 `MaybeUninit<T>`。它处于未初始化状态，但内存中的
    /// 字节都填成 `0`。这是否算正确初始化，要看 `T` 的要求。
    /// 例如，`MaybeUninit<usize>::zeroed()` 得到的内容是已初始化的，
    /// 但 `MaybeUninit<&'static i32>::zeroed()` 不是，因为引用不能
    /// 是空指针。
    ///
    /// 注意，如果 `T` 有填充字节（为对齐而留出的字节），在返回
    /// `MaybeUninit<T>` 值时，这些字节*不会*原样保留，所以
    /// 不保证它们是零。
    ///
    /// 注意：销毁 `MaybeUninit<T>` 时，绝不会运行 `T` 的析构代码。
    /// 如果 `T` 已初始化，你得负责让它得到清理。
    ///
    /// # <a id="example"></a>示例
    ///
    /// 这个函数的正确用法：用零初始化结构体，前提是它的每个
    /// 字段都把全零的位模式（内存里的那串二进制位）当作有效值。
    ///
    /// ```rust
    /// use std::mem::MaybeUninit;
    ///
    /// let x = MaybeUninit::<(u8, bool)>::zeroed();
    /// let x = unsafe { x.assume_init() };
    /// assert_eq!(x, (0, false));
    /// ```
    ///
    /// 在 const 上下文（编译时就能求值的地方）也可以用它。例如，
    /// 在注册插件时，用它标记静态数组的末尾。
    ///
    /// 这个函数的*错误*用法：调用 `x.zeroed().assume_init()`，
    /// 但 `0` 并不是该类型的有效位模式：
    ///
    /// ```rust,no_run
    /// use std::mem::MaybeUninit;
    ///
    /// enum NotZero { One = 1, Two = 2 }
    ///
    /// let x = MaybeUninit::<(u8, NotZero)>::zeroed();
    /// let x = unsafe { x.assume_init() };
    /// // Inside a pair, we create a `NotZero` that does not have a valid discriminant.
    /// // This is undefined behavior. ⚠️
    /// ```
    #[inline]
    #[must_use]
    #[rustc_diagnostic_item = "maybe_uninit_zeroed"]
    #[stable(feature = "maybe_uninit", since = "1.36.0")]
    #[rustc_const_stable(feature = "const_maybe_uninit_zeroed", since = "1.75.0")]
    pub const fn zeroed() -> MaybeUninit<T> {
        let mut u = MaybeUninit::<T>::uninit();
        // SAFETY: `u.as_mut_ptr()` points to allocated memory.
        unsafe { u.as_mut_ptr().write_bytes(0u8, 1) };
        u
    }

    /// 设置 `MaybeUninit<T>` 中的值。
    ///
    /// 这会覆盖旧值，但不销毁它。所以别调用两次，
    /// 除非你有意跳过析构函数（清理旧值的函数）。
    /// 为方便使用，这还会返回一个可变引用（可以通过它修改值），
    /// 指向 `self` 中现已安全初始化的内容。
    ///
    /// 由于内容存在 `ManuallyDrop` 里，析构函数不会自动
    /// 清理内部数据。如果 MaybeUninit 离开作用域（变量可用的范围）前没调用
    /// [`assume_init`]、[`assume_init_drop`] 或类似的方法，就不会清理。拿到
    /// 这个方法返回的可变引用后，需要记住
    /// 这一点。Rust 的安全规则认为泄漏（不再用的资源没被释放）不算不安全，但
    /// 通常仍应避免。不过，这个可变引用
    /// 用起来就像其他可变引用一样。所以通过它写入新值，
    /// 还是会销毁旧内容。
    ///
    /// [`assume_init`]: Self::assume_init
    /// [`assume_init_drop`]: Self::assume_init_drop
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 这个方法的正确用法：
    ///
    /// ```rust
    /// use std::mem::MaybeUninit;
    ///
    /// let mut x = MaybeUninit::<Vec<u8>>::uninit();
    ///
    /// {
    ///     let hello = x.write((&b"Hello, world!").to_vec());
    ///     // Setting hello does not leak prior allocations, but drops them
    ///     *hello = (&b"Hello").to_vec();
    ///     hello[0] = 'h' as u8;
    /// }
    /// // x is initialized now:
    /// let s = unsafe { x.assume_init() };
    /// assert_eq!(b"hello", s.as_slice());
    /// ```
    ///
    /// 这样使用这个方法会造成泄漏（不再用的内存没有被释放）：
    ///
    /// ```rust
    /// use std::mem::MaybeUninit;
    ///
    /// let mut x = MaybeUninit::<String>::uninit();
    ///
    /// x.write("Hello".to_string());
    /// # // FIXME(https://github.com/rust-lang/miri/issues/3670):
    /// # // use -Zmiri-disable-leak-check instead of unleaking in tests meant to leak.
    /// # unsafe { MaybeUninit::assume_init_drop(&mut x); }
    /// // This leaks the contained string:
    /// x.write("hello".to_string());
    /// // x is initialized now:
    /// let s = unsafe { x.assume_init() };
    /// ```
    ///
    /// 在某些情况下，可以用这个方法来避免写 unsafe 代码（不安全代码）。下面的示例
    /// 展示了一个固定大小的 arena（事先划好的一整块内存，对象都放在里面）的部分实现，它借出的是
    /// 被固定的引用（留在内存中的同一个位置，不能移动）。
    /// 有了 `write`，我们就不必通过裸指针（不带安全保证的指针）来写入了：
    ///
    /// ```rust
    /// use core::pin::Pin;
    /// use core::mem::MaybeUninit;
    ///
    /// struct PinArena<T> {
    ///     memory: Box<[MaybeUninit<T>]>,
    ///     len: usize,
    /// }
    ///
    /// impl <T> PinArena<T> {
    ///     pub fn capacity(&self) -> usize {
    ///         self.memory.len()
    ///     }
    ///     pub fn push(&mut self, val: T) -> Pin<&mut T> {
    ///         if self.len >= self.capacity() {
    ///             panic!("Attempted to push to a full pin arena!");
    ///         }
    ///         let ref_ = self.memory[self.len].write(val);
    ///         self.len += 1;
    ///         unsafe { Pin::new_unchecked(ref_) }
    ///     }
    /// }
    /// ```
    #[inline(always)]
    #[stable(feature = "maybe_uninit_write", since = "1.55.0")]
    #[rustc_const_stable(feature = "const_maybe_uninit_write", since = "1.85.0")]
    pub const fn write(&mut self, val: T) -> &mut T {
        *self = MaybeUninit::new(val);
        // SAFETY: We just initialized this value.
        unsafe { self.assume_init_mut() }
    }

    /// 取得一个指向里面装的值的指针。从这个指针读取数据，或者把它变成引用，
    /// 在 `MaybeUninit<T>` 还没初始化时，都是未定义行为（Rust 不规定会发生什么）。
    /// 往这个指针直接指向的内存写数据（不包括顺着里面的指针再找到的其他内存），是未定义行为，
    /// 只有在 `UnsafeCell<T>` 里面时除外。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 这个方法的正确用法：
    ///
    /// ```rust
    /// use std::mem::MaybeUninit;
    ///
    /// let mut x = MaybeUninit::<Vec<u32>>::uninit();
    /// x.write(vec![0, 1, 2]);
    /// // Create a reference into the `MaybeUninit<T>`. This is okay because we initialized it.
    /// let x_vec = unsafe { &*x.as_ptr() };
    /// assert_eq!(x_vec.len(), 3);
    /// # // Prevent leaks for Miri
    /// # unsafe { MaybeUninit::assume_init_drop(&mut x); }
    /// ```
    ///
    /// 这个方法的*错误*用法：
    ///
    /// ```rust,no_run
    /// use std::mem::MaybeUninit;
    ///
    /// let x = MaybeUninit::<Vec<u32>>::uninit();
    /// let x_vec = unsafe { &*x.as_ptr() };
    /// // We have created a reference to an uninitialized vector! This is undefined behavior. ⚠️
    /// ```
    ///
    /// （注意：关于“指向未初始化数据的引用”的规则还没有最终确定，
    /// 但在确定之前，最好避免使用这样的引用。）
    #[stable(feature = "maybe_uninit", since = "1.36.0")]
    #[rustc_const_stable(feature = "const_maybe_uninit_as_ptr", since = "1.59.0")]
    #[lint::as_ptr]
    #[inline(always)]
    pub const fn as_ptr(&self) -> *const T {
        // `MaybeUninit` and `ManuallyDrop` are both `repr(transparent)` so we can cast the pointer.
        self as *const _ as *const T
    }

    /// 取得一个指向里面装的值的可变指针。从这个指针读取数据，或者把它变成引用，
    /// 在 `MaybeUninit<T>` 还没初始化时，都是未定义行为。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 这个方法的正确用法：
    ///
    /// ```rust
    /// use std::mem::MaybeUninit;
    ///
    /// let mut x = MaybeUninit::<Vec<u32>>::uninit();
    /// x.write(vec![0, 1, 2]);
    /// // Create a reference into the `MaybeUninit<Vec<u32>>`.
    /// // This is okay because we initialized it.
    /// let x_vec = unsafe { &mut *x.as_mut_ptr() };
    /// x_vec.push(3);
    /// assert_eq!(x_vec.len(), 4);
    /// # // Prevent leaks for Miri
    /// # unsafe { MaybeUninit::assume_init_drop(&mut x); }
    /// ```
    ///
    /// 这个方法的*错误*用法：
    ///
    /// ```rust,no_run
    /// use std::mem::MaybeUninit;
    ///
    /// let mut x = MaybeUninit::<Vec<u32>>::uninit();
    /// let x_vec = unsafe { &mut *x.as_mut_ptr() };
    /// // We have created a reference to an uninitialized vector! This is undefined behavior. ⚠️
    /// ```
    ///
    /// （注意：关于“指向未初始化数据的引用”的规则还没有最终确定，
    /// 但在确定之前，最好避免使用这样的引用。）
    #[stable(feature = "maybe_uninit", since = "1.36.0")]
    #[rustc_const_stable(feature = "const_maybe_uninit_as_mut_ptr", since = "1.83.0")]
    #[lint::as_ptr]
    #[inline(always)]
    pub const fn as_mut_ptr(&mut self) -> *mut T {
        // `MaybeUninit` and `ManuallyDrop` are both `repr(transparent)` so we can cast the pointer.
        self as *mut _ as *mut T
    }

    /// 从 `MaybeUninit<T>` 容器里取出值。这是一个确保数据会被
    /// 销毁的好办法，因为取出来的 `T` 会
    /// 按通常的方式被销毁。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须保证 `MaybeUninit<T>` 确实处于已初始化的
    /// 状态，也就是[对类型 `T` 来说“有效”的状态][validity]。如果内容还没有
    /// 完全初始化就调用这个方法，会立刻导致未定义行为。
    /// 关于这条初始化不变条件，[类型文档][inv]里有
    /// 更多信息。
    ///
    /// 一个常见的错误想法是：因为整数能容纳所有的位模式（内存里的那串二进制位），
    /// 所以在整数上调用这个函数是安全的。另一个常见的错误想法是：只要有任何一个
    /// 字节还没初始化，调用这个函数就是 UB（未定义行为）。这两种想法都不对。如果你
    /// 觉得这很出乎意料，请读一读[类型文档][inv]。
    ///
    /// [inv]: #initialization-invariant
    /// [validity]: ../../reference/behavior-considered-undefined.html#r-undefined.validity
    ///
    /// 此外还要记住，大多数类型除了“在类型层面算得上已初始化”之外，还有别的必须一直
    /// 满足的条件。例如，一个用 `1` 初始化出来的 [`Vec<T>`]
    /// 算得上已初始化（按目前的实现来说；这并不构成稳定的保证），因为编译器知道的
    /// 关于它的唯一要求，
    /// 就是数据指针不能为空。创建这样的 `Vec<T>` 不会
    /// 导致*立刻*出现的未定义行为，但在大多数安全操作（包括销毁它）下
    /// 都会导致未定义行为。
    ///
    /// [`Vec<T>`]: ../../std/vec/struct.Vec.html
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 这个方法的正确用法：
    ///
    /// ```rust
    /// use std::mem::MaybeUninit;
    ///
    /// let mut x = MaybeUninit::<bool>::uninit();
    /// x.write(true);
    /// let x_init = unsafe { x.assume_init() };
    /// assert_eq!(x_init, true);
    /// ```
    ///
    /// 这个方法的*错误*用法：
    ///
    /// ```rust,no_run
    /// # #![allow(invalid_value)]
    /// use std::mem::MaybeUninit;
    ///
    /// let x: i32 = unsafe { MaybeUninit::uninit().assume_init() }; // undefined behavior! ⚠️
    /// ```
    ///
    /// 更多示例可以看[类型文档][#examples]。
    #[stable(feature = "maybe_uninit", since = "1.36.0")]
    #[rustc_const_stable(feature = "const_maybe_uninit_assume_init_by_value", since = "1.59.0")]
    #[inline(always)]
    #[rustc_diagnostic_item = "assume_init"]
    #[track_caller]
    pub const unsafe fn assume_init(self) -> T {
        // SAFETY: the caller must guarantee that `self` is initialized.
        // This also means that `self` must be a `value` variant.
        unsafe {
            intrinsics::assert_inhabited::<T>();
            // We do this via a transmute instead of `ManuallyDrop::into_inner` so that there's
            // no trace of `ManuallyDrop` in Miri's error messages here.
            transmute_neo(self)
        }
    }

    /// 读取 `MaybeUninit<T>` 容器里的值。得到的 `T` 会
    /// 按通常的方式被销毁。
    ///
    /// 只要有可能，更推荐改用 [`assume_init`]，因为它能避免
    /// 把 `MaybeUninit<T>` 里的内容再复制一份。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须保证 `MaybeUninit<T>` 确实处于已初始化的
    /// 状态。如果在内容还没有完全初始化时调用它，就会导致未定义
    /// 行为。关于这条初始化不变条件，[类型文档][inv]里有
    /// 更多信息。
    ///
    /// 此外，和 [`ptr::read`] 函数类似，这个函数会对内容做一份
    /// 按位复制（把内存里的二进制位原样抄一遍），而不管里面的类型
    /// 有没有实现 [`Copy`] trait（表示这个类型的值可以随便复制的约定）。如果要用同一份数据的
    /// 多个副本（比如多次调用 `assume_init_read`，或者先调用
    /// `assume_init_read`、再调用 [`assume_init`]），那么你得负责
    /// 确保这份数据确实可以复制多份。
    ///
    /// [inv]: #initialization-invariant
    /// [`assume_init`]: MaybeUninit::assume_init
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 这个方法的正确用法：
    ///
    /// ```rust
    /// use std::mem::MaybeUninit;
    ///
    /// let mut x = MaybeUninit::<u32>::uninit();
    /// x.write(13);
    /// let x1 = unsafe { x.assume_init_read() };
    /// // `u32` is `Copy`, so we may read multiple times.
    /// let x2 = unsafe { x.assume_init_read() };
    /// assert_eq!(x1, x2);
    ///
    /// let mut x = MaybeUninit::<Option<Vec<u32>>>::uninit();
    /// x.write(None);
    /// let x1 = unsafe { x.assume_init_read() };
    /// // Duplicating a `None` value is okay, so we may read multiple times.
    /// let x2 = unsafe { x.assume_init_read() };
    /// assert_eq!(x1, x2);
    /// ```
    ///
    /// 这个方法的*错误*用法：
    ///
    /// ```rust,no_run
    /// use std::mem::MaybeUninit;
    ///
    /// let mut x = MaybeUninit::<Option<Vec<u32>>>::uninit();
    /// x.write(Some(vec![0, 1, 2]));
    /// let x1 = unsafe { x.assume_init_read() };
    /// let x2 = unsafe { x.assume_init_read() };
    /// // We now created two copies of the same vector, leading to a double-free ⚠️ when
    /// // they both get dropped!
    /// ```
    #[stable(feature = "maybe_uninit_extra", since = "1.60.0")]
    #[rustc_const_stable(feature = "const_maybe_uninit_assume_init_read", since = "1.75.0")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn assume_init_read(&self) -> T {
        // SAFETY: the caller must guarantee that `self` is initialized.
        // Reading from `self.as_ptr()` is safe since `self` should be initialized.
        unsafe {
            intrinsics::assert_inhabited::<T>();
            self.as_ptr().read()
        }
    }

    /// 在原地销毁里面装的值。
    ///
    /// 如果你拥有这个 `MaybeUninit` 的所有权，也可以改用
    /// [`assume_init`]。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须保证 `MaybeUninit<T>` 确实处于
    /// 已初始化的状态。如果在内容还没有完全初始化时调用它，
    /// 就会导致未定义行为。
    ///
    /// 此外，类型 `T` 的所有其他必须满足的条件也都要
    /// 成立，因为 `T`（或它的成员）的 `Drop` 实现可能
    /// 依赖这些条件。例如，把一个 `Vec<T>` 的指针设成一个无效但
    /// 不为空的地址，会让它算得上已初始化（按目前的实现来说；
    /// 这并不构成稳定的保证），因为编译器知道的
    /// 关于它的唯一要求，就是数据指针必须
    /// 不为空。然而，销毁这样一个 `Vec<T>` 会导致未定义
    /// 行为。
    ///
    /// [`assume_init`]: MaybeUninit::assume_init
    #[stable(feature = "maybe_uninit_extra", since = "1.60.0")]
    #[rustc_const_unstable(feature = "const_drop_in_place", issue = "109342")]
    pub const unsafe fn assume_init_drop(&mut self)
    where
        T: [const] Destruct,
    {
        // SAFETY: the caller must guarantee that `self` is initialized and
        // satisfies all invariants of `T`.
        // Dropping the value in place is safe if that is the case.
        unsafe { ptr::drop_in_place(self.as_mut_ptr()) }
    }

    /// 取得一个指向里面装的值的共享引用。
    ///
    /// 当我们想访问一个 `MaybeUninit`，它已经初始化了，但我们并不拥有这个
    /// `MaybeUninit`（这样就用不了
    /// `.assume_init()`）时，这个方法会很有用。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果在内容还没有完全初始化时调用它，就会导致未定义行为：
    /// 调用者必须保证 `MaybeUninit<T>` 确实
    /// 处于已初始化的状态。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ### <a id="correct-usage-of-this-method"></a>这个方法的正确用法：
    ///
    /// ```rust
    /// use std::mem::MaybeUninit;
    ///
    /// let mut x = MaybeUninit::<Vec<u32>>::uninit();
    /// # let mut x_mu = x;
    /// # let mut x = &mut x_mu;
    /// // Initialize `x`:
    /// x.write(vec![1, 2, 3]);
    /// // Now that our `MaybeUninit<_>` is known to be initialized, it is okay to
    /// // create a shared reference to it:
    /// let x: &Vec<u32> = unsafe {
    ///     // SAFETY: `x` has been initialized.
    ///     x.assume_init_ref()
    /// };
    /// assert_eq!(x, &vec![1, 2, 3]);
    /// # // Prevent leaks for Miri
    /// # unsafe { MaybeUninit::assume_init_drop(&mut x_mu); }
    /// ```
    ///
    /// ### <a id="incorrect-usages-of-this-method"></a>这个方法的*错误*用法：
    ///
    /// ```rust,no_run
    /// use std::mem::MaybeUninit;
    ///
    /// let x = MaybeUninit::<Vec<u32>>::uninit();
    /// let x_vec: &Vec<u32> = unsafe { x.assume_init_ref() };
    /// // We have created a reference to an uninitialized vector! This is undefined behavior. ⚠️
    /// ```
    ///
    /// ```rust,no_run
    /// use std::{cell::Cell, mem::MaybeUninit};
    ///
    /// let b = MaybeUninit::<Cell<bool>>::uninit();
    /// // Initialize the `MaybeUninit` using `Cell::set`:
    /// unsafe {
    ///     b.assume_init_ref().set(true);
    ///     //^^^^^^^^^^^^^^^ Reference to an uninitialized `Cell<bool>`: UB!
    /// }
    /// ```
    #[stable(feature = "maybe_uninit_ref", since = "1.55.0")]
    #[rustc_const_stable(feature = "const_maybe_uninit_assume_init_ref", since = "1.59.0")]
    #[inline(always)]
    pub const unsafe fn assume_init_ref(&self) -> &T {
        // SAFETY: the caller must guarantee that `self` is initialized.
        // This also means that `self` must be a `value` variant.
        unsafe {
            intrinsics::assert_inhabited::<T>();
            &*self.as_ptr()
        }
    }

    /// 取得一个指向里面装的值的可变（独占的）引用。
    ///
    /// 当我们想访问一个 `MaybeUninit`，它已经初始化了，但我们并不拥有这个
    /// `MaybeUninit`（这样就用不了
    /// `.assume_init()`）时，这个方法会很有用。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果在内容还没有完全初始化时调用它，就会导致未定义行为：
    /// 调用者必须保证 `MaybeUninit<T>` 确实
    /// 处于已初始化的状态。举例来说，不能用 `.assume_init_mut()` 来
    /// 初始化一个 `MaybeUninit`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ### <a id="correct-usage-of-this-method"></a>这个方法的正确用法：
    ///
    /// ```rust
    /// # #![allow(unexpected_cfgs)]
    /// use std::mem::MaybeUninit;
    ///
    /// # unsafe extern "C" fn initialize_buffer(buf: *mut [u8; 1024]) { unsafe { *buf = [0; 1024] } }
    /// # #[cfg(FALSE)]
    /// extern "C" {
    ///     /// Initializes *all* the bytes of the input buffer.
    ///     fn initialize_buffer(buf: *mut [u8; 1024]);
    /// }
    ///
    /// let mut buf = MaybeUninit::<[u8; 1024]>::uninit();
    ///
    /// // Initialize `buf`:
    /// unsafe { initialize_buffer(buf.as_mut_ptr()); }
    /// // Now we know that `buf` has been initialized, so we could `.assume_init()` it.
    /// // However, using `.assume_init()` may trigger a `memcpy` of the 1024 bytes.
    /// // To assert our buffer has been initialized without copying it, we upgrade
    /// // the `&mut MaybeUninit<[u8; 1024]>` to a `&mut [u8; 1024]`:
    /// let buf: &mut [u8; 1024] = unsafe {
    ///     // SAFETY: `buf` has been initialized.
    ///     buf.assume_init_mut()
    /// };
    ///
    /// // Now we can use `buf` as a normal slice:
    /// buf.sort_unstable();
    /// assert!(
    ///     buf.windows(2).all(|pair| pair[0] <= pair[1]),
    ///     "buffer is sorted",
    /// );
    /// ```
    ///
    /// ### <a id="incorrect-usages-of-this-method"></a>这个方法的*错误*用法：
    ///
    /// 你不能用 `.assume_init_mut()` 来初始化一个值：
    ///
    /// ```rust,no_run
    /// use std::mem::MaybeUninit;
    ///
    /// let mut b = MaybeUninit::<bool>::uninit();
    /// unsafe {
    ///     *b.assume_init_mut() = true;
    ///     // We have created a (mutable) reference to an uninitialized `bool`!
    ///     // This is undefined behavior. ⚠️
    /// }
    /// ```
    ///
    /// 举例来说，你不能用 [`Read`] 往一个未初始化的缓冲区里读入数据：
    ///
    /// [`Read`]: ../../std/io/trait.Read.html
    ///
    /// ```rust,no_run
    /// use std::{io, mem::MaybeUninit};
    ///
    /// fn read_chunk (reader: &'_ mut dyn io::Read) -> io::Result<[u8; 64]>
    /// {
    ///     let mut buffer = MaybeUninit::<[u8; 64]>::uninit();
    ///     reader.read_exact(unsafe { buffer.assume_init_mut() })?;
    ///     //                         ^^^^^^^^^^^^^^^^^^^^^^^^
    ///     // (mutable) reference to uninitialized memory!
    ///     // This is undefined behavior.
    ///     Ok(unsafe { buffer.assume_init() })
    /// }
    /// ```
    ///
    /// 你也不能通过直接访问字段来一个字段一个字段地逐步初始化：
    ///
    /// ```rust,no_run
    /// use std::{mem::MaybeUninit, ptr};
    ///
    /// struct Foo {
    ///     a: u32,
    ///     b: u8,
    /// }
    ///
    /// let foo: Foo = unsafe {
    ///     let mut foo = MaybeUninit::<Foo>::uninit();
    ///     ptr::write(&mut foo.assume_init_mut().a as *mut u32, 1337);
    ///     //              ^^^^^^^^^^^^^^^^^^^^^
    ///     // (mutable) reference to uninitialized memory!
    ///     // This is undefined behavior.
    ///     ptr::write(&mut foo.assume_init_mut().b as *mut u8, 42);
    ///     //              ^^^^^^^^^^^^^^^^^^^^^
    ///     // (mutable) reference to uninitialized memory!
    ///     // This is undefined behavior.
    ///     foo.assume_init()
    /// };
    /// ```
    #[stable(feature = "maybe_uninit_ref", since = "1.55.0")]
    #[rustc_const_stable(feature = "const_maybe_uninit_assume_init", since = "1.84.0")]
    #[inline(always)]
    pub const unsafe fn assume_init_mut(&mut self) -> &mut T {
        // SAFETY: the caller must guarantee that `self` is initialized.
        // This also means that `self` must be a `value` variant.
        unsafe {
            intrinsics::assert_inhabited::<T>();
            &mut *self.as_mut_ptr()
        }
    }

    /// 从一个由 `MaybeUninit` 容器组成的数组中取出所有的值。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须保证数组里的所有元素都
    /// 处于已初始化的状态。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(maybe_uninit_array_assume_init)]
    /// use std::mem::MaybeUninit;
    ///
    /// let mut array: [MaybeUninit<i32>; 3] = [MaybeUninit::uninit(); 3];
    /// array[0].write(0);
    /// array[1].write(1);
    /// array[2].write(2);
    ///
    /// // SAFETY: Now safe as we initialised all elements
    /// let array = unsafe {
    ///     MaybeUninit::array_assume_init(array)
    /// };
    ///
    /// assert_eq!(array, [0, 1, 2]);
    /// ```
    #[unstable(feature = "maybe_uninit_array_assume_init", issue = "96097")]
    #[inline(always)]
    #[track_caller]
    pub const unsafe fn array_assume_init<const N: usize>(array: [Self; N]) -> [T; N] {
        // SAFETY:
        // * The caller guarantees that all elements of the array are initialized
        // * `MaybeUninit<T>` and T are guaranteed to have the same layout
        // * `MaybeUninit` does not drop, so there are no double-frees
        // And thus the conversion is safe
        unsafe {
            intrinsics::assert_inhabited::<[T; N]>();
            intrinsics::transmute_unchecked(array)
        }
    }

    /// 把这个 `MaybeUninit` 的内容作为一个切片返回，切片中的字节可能是未初始化的。
    ///
    /// 注意，即使 `MaybeUninit` 的内容已经初始化，这个值里仍可能
    /// 含有填充字节（为对齐而留出的字节），它们是没有初始化的。
    ///
    /// 这个方法要求 `T: Freeze`。对带有内部可变性（不用可变引用也能修改里面的值）的类型，
    /// 比如 `Cell<T>`，这个方法不可用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(maybe_uninit_as_bytes)]
    /// use std::mem::MaybeUninit;
    ///
    /// let val = 0x12345678_i32;
    /// let uninit = MaybeUninit::new(val);
    /// let uninit_bytes = uninit.as_bytes();
    /// let bytes = unsafe { uninit_bytes.assume_init_ref() };
    /// assert_eq!(bytes, val.to_ne_bytes());
    /// ```
    #[unstable(feature = "maybe_uninit_as_bytes", issue = "93092")]
    pub const fn as_bytes(&self) -> &[MaybeUninit<u8>]
    where
        T: Freeze,
    {
        // SAFETY: MaybeUninit<u8> is always valid, even for padding bytes
        unsafe {
            slice::from_raw_parts(self.as_ptr().cast::<MaybeUninit<u8>>(), super::size_of::<T>())
        }
    }

    /// 把这个 `MaybeUninit` 的内容作为一个可变切片返回，切片中的字节可能是
    /// 未初始化的。
    ///
    /// 注意，即使 `MaybeUninit` 的内容已经初始化，这个值里仍可能
    /// 含有填充字节（为对齐而留出的字节），它们是没有初始化的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(maybe_uninit_as_bytes)]
    /// use std::mem::MaybeUninit;
    ///
    /// let val = 0x12345678_i32;
    /// let mut uninit = MaybeUninit::new(val);
    /// let uninit_bytes = uninit.as_bytes_mut();
    /// if cfg!(target_endian = "little") {
    ///     uninit_bytes[0].write(0xcd);
    /// } else {
    ///     uninit_bytes[3].write(0xcd);
    /// }
    /// let val2 = unsafe { uninit.assume_init() };
    /// assert_eq!(val2, 0x123456cd);
    /// ```
    #[unstable(feature = "maybe_uninit_as_bytes", issue = "93092")]
    pub const fn as_bytes_mut(&mut self) -> &mut [MaybeUninit<u8>] {
        // SAFETY: MaybeUninit<u8> is always valid, even for padding bytes
        unsafe {
            slice::from_raw_parts_mut(
                self.as_mut_ptr().cast::<MaybeUninit<u8>>(),
                super::size_of::<T>(),
            )
        }
    }

    /// 把 `&T` 转换成 `&MaybeUninit<T>`。
    ///
    /// 值仍然是已初始化的。这个函数只改变引用的类型。
    ///
    /// 没有对应的 `from_mut` 方法，因为那样就可能把未初始化的内存
    /// 写进原来的值里。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(maybe_uninit_from_ref, maybe_uninit_as_bytes)]
    /// use std::mem::MaybeUninit;
    ///
    /// let val = 0x12345678_u32;
    /// let uninit = MaybeUninit::from_ref(&val);
    /// let bytes = uninit.as_bytes();
    ///
    /// // All bytes of a u32 are initialized, so assume_init is sound here:
    /// let byte_val = unsafe { bytes[0].assume_init() };
    /// assert_eq!(byte_val, val.to_ne_bytes()[0]);
    /// ```
    #[unstable(feature = "maybe_uninit_from_ref", issue = "165213")]
    #[inline]
    #[must_use]
    pub const fn from_ref(r: &T) -> &MaybeUninit<T> {
        // SAFETY: `MaybeUninit<T>` is repr(transparent) and every initialized T is a valid MaybeUninit<T>
        unsafe { &*ptr::from_ref(r).cast() }
    }
}

impl<T> [MaybeUninit<T>] {
    /// 把 `src` 中的元素复制到 `self` 中，
    /// 并返回一个可变引用，指向 `self` 中现已初始化的内容。
    ///
    /// 如果 `T` 没有实现 `Copy`，请改用 [`write_clone_of_slice`]。
    ///
    /// 它和 [`slice::copy_from_slice`] 类似。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个切片的长度不同，这个函数就会 panic（程序报错并中断执行）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::mem::MaybeUninit;
    ///
    /// let mut dst = [MaybeUninit::uninit(); 32];
    /// let src = [0; 32];
    ///
    /// let init = dst.write_copy_of_slice(&src);
    ///
    /// assert_eq!(init, src);
    /// ```
    ///
    /// ```
    /// let mut vec = Vec::with_capacity(32);
    /// let src = [0; 16];
    ///
    /// vec.spare_capacity_mut()[..src.len()].write_copy_of_slice(&src);
    ///
    /// // SAFETY: we have just copied all the elements of len into the spare capacity
    /// // the first src.len() elements of the vec are valid now.
    /// unsafe {
    ///     vec.set_len(src.len());
    /// }
    ///
    /// assert_eq!(vec, src);
    /// ```
    ///
    /// [`write_clone_of_slice`]: slice::write_clone_of_slice
    #[stable(feature = "maybe_uninit_write_slice", since = "1.93.0")]
    #[rustc_const_stable(feature = "maybe_uninit_write_slice", since = "1.93.0")]
    pub const fn write_copy_of_slice(&mut self, src: &[T]) -> &mut [T]
    where
        T: Copy,
    {
        // SAFETY: &[T] and &[MaybeUninit<T>] have the same layout
        let uninit_src: &[MaybeUninit<T>] = unsafe { super::transmute(src) };

        self.copy_from_slice(uninit_src);

        // SAFETY: Valid elements have just been copied into `self` so it is initialized
        unsafe { self.assume_init_mut() }
    }

    /// 把 `src` 中的元素克隆到 `self` 中，
    /// 并返回一个可变引用，指向 `self` 中现已初始化的内容。
    /// 已经初始化过的元素不会被销毁。
    ///
    /// 如果 `T` 实现了 `Copy`，请改用 [`write_copy_of_slice`]。
    ///
    /// 它和 [`slice::clone_from_slice`] 类似，但不会销毁已有的元素。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果两个切片的长度不同，或者 `Clone` 的实现发生了 panic，这个函数就会 panic。
    ///
    /// 如果发生了 panic，已经克隆好的元素会被销毁。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::mem::MaybeUninit;
    ///
    /// let mut dst = [const { MaybeUninit::uninit() }; 5];
    /// let src = ["wibbly", "wobbly", "timey", "wimey", "stuff"].map(|s| s.to_string());
    ///
    /// let init = dst.write_clone_of_slice(&src);
    ///
    /// assert_eq!(init, src);
    ///
    /// # // Prevent leaks for Miri
    /// # unsafe { std::ptr::drop_in_place(init); }
    /// ```
    ///
    /// ```
    /// let mut vec = Vec::with_capacity(32);
    /// let src = ["rust", "is", "a", "pretty", "cool", "language"].map(|s| s.to_string());
    ///
    /// vec.spare_capacity_mut()[..src.len()].write_clone_of_slice(&src);
    ///
    /// // SAFETY: we have just cloned all the elements of len into the spare capacity
    /// // the first src.len() elements of the vec are valid now.
    /// unsafe {
    ///     vec.set_len(src.len());
    /// }
    ///
    /// assert_eq!(vec, src);
    /// ```
    ///
    /// [`write_copy_of_slice`]: slice::write_copy_of_slice
    #[stable(feature = "maybe_uninit_write_slice", since = "1.93.0")]
    pub fn write_clone_of_slice(&mut self, src: &[T]) -> &mut [T]
    where
        T: Clone,
    {
        // unlike copy_from_slice this does not call clone_from_slice on the slice
        // this is because `MaybeUninit<T: Clone>` does not implement Clone.

        assert_eq!(self.len(), src.len(), "destination and source slices have different lengths");

        // NOTE: We need to explicitly slice them to the same length
        // for bounds checking to be elided, and the optimizer will
        // generate memcpy for simple cases (for example T = u8).
        let len = self.len();
        let src = &src[..len];

        // guard is needed b/c panic might happen during a clone
        let mut guard = Guard { slice: self, initialized: 0 };

        for i in 0..len {
            guard.slice[i].write(src[i].clone());
            guard.initialized += 1;
        }

        super::forget(guard);

        // SAFETY: Valid elements have just been written into `self` so it is initialized
        unsafe { self.assume_init_mut() }
    }

    /// 通过克隆 `value` 来用元素填满一个切片，并返回一个可变引用，指向
    /// 这个切片中现已初始化的内容。
    /// 之前已经初始化的元素不会被销毁。
    ///
    /// 它和 [`slice::fill`] 类似。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果任何一次对 `Clone` 的调用发生了 panic，这个函数就会 panic。
    ///
    /// 如果出现了这样的 panic，在这次操作中之前已经初始化的所有元素都会被
    /// 销毁。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(maybe_uninit_fill)]
    /// use std::mem::MaybeUninit;
    ///
    /// let mut buf = [const { MaybeUninit::uninit() }; 10];
    /// let initialized = buf.write_filled(1);
    /// assert_eq!(initialized, &mut [1; 10]);
    /// ```
    #[doc(alias = "memset")]
    #[unstable(feature = "maybe_uninit_fill", issue = "117428")]
    pub fn write_filled(&mut self, value: T) -> &mut [T]
    where
        T: Clone,
    {
        SpecFill::spec_fill(self, value);
        // SAFETY: Valid elements have just been filled into `self` so it is initialized
        unsafe { self.assume_init_mut() }
    }

    /// 对每个下标调用一个闭包（可以当作值传来传去的小函数），用返回的元素填满一个切片。
    ///
    /// 这个方法用闭包来创建新值。如果你更想 `Clone` 一个给定的值，请用
    /// [`slice::write_filled`]。如果你想用 `Default` trait 来生成值，请用
    /// [`slice::write_default`]。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果任何一次对所提供的闭包的调用发生了 panic，这个函数就会 panic。
    ///
    /// 如果出现了这样的 panic，在这次操作中之前已经初始化的所有元素都会被
    /// 销毁。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(maybe_uninit_fill)]
    /// use std::mem::MaybeUninit;
    ///
    /// let mut buf = [const { MaybeUninit::<usize>::uninit() }; 5];
    /// let initialized = buf.write_with(|idx| idx + 1);
    /// assert_eq!(initialized, &mut [1, 2, 3, 4, 5]);
    /// ```
    #[unstable(feature = "maybe_uninit_fill", issue = "117428")]
    pub fn write_with<F>(&mut self, mut f: F) -> &mut [T]
    where
        F: FnMut(usize) -> T,
    {
        let mut guard = Guard { slice: self, initialized: 0 };

        for (idx, element) in guard.slice.iter_mut().enumerate() {
            element.write(f(idx));
            guard.initialized += 1;
        }

        super::forget(guard);

        // SAFETY: Valid elements have just been written into `this` so it is initialized
        unsafe { self.assume_init_mut() }
    }

    /// 对每个下标调用 [`Default::default`]，用返回的元素填满一个切片。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果任何一次对 [`Default::default`] 的调用发生了 panic，这个函数就会 panic。
    ///
    /// 如果出现了这样的 panic，在这次操作中之前已经初始化的所有元素都会被
    /// 销毁。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(maybe_uninit_fill)]
    /// use std::mem::MaybeUninit;
    ///
    /// let mut buf = [const { MaybeUninit::<usize>::uninit() }; 5];
    /// let initialized = buf.write_default();
    /// assert_eq!(initialized, &mut [0, 0, 0, 0, 0]);
    /// ```
    #[unstable(feature = "maybe_uninit_fill", issue = "117428")]
    pub fn write_default(&mut self) -> &mut [T]
    where
        T: Default,
    {
        trait DefaultSpec: Default {
            fn write_default(buf: &mut [MaybeUninit<Self>]) -> &mut [Self];
        }

        impl<T: Default> DefaultSpec for T {
            default fn write_default(buf: &mut [MaybeUninit<Self>]) -> &mut [Self] {
                buf.write_with(|_| T::default())
            }
        }

        macro_rules! spec_default_zero {
            ($ty:ty) => {
                impl DefaultSpec for $ty {
                    fn write_default(buf: &mut [MaybeUninit<Self>]) -> &mut [Self] {
                        // SAFETY:
                        // `Default::default` is equivalent to zero-initialization
                        // for all these types, and this initializes the entire
                        // slice.
                        unsafe {
                            buf.as_mut_ptr().write_bytes(0, buf.len());
                            buf.assume_init_mut()
                        }
                    }
                }
            };
        }

        spec_default_zero!(bool); // The default is `false == 0`.
        spec_default_zero!(char);
        spec_default_zero!(i8);
        spec_default_zero!(u8);
        spec_default_zero!(i16);
        spec_default_zero!(u16);
        spec_default_zero!(i32);
        spec_default_zero!(u32);
        spec_default_zero!(i64);
        spec_default_zero!(u64);
        spec_default_zero!(i128);
        spec_default_zero!(u128);
        spec_default_zero!(isize);
        spec_default_zero!(usize);
        // +0.0 has binary representation of all-zeros:
        spec_default_zero!(f16);
        spec_default_zero!(f32);
        spec_default_zero!(f64);
        spec_default_zero!(f128);

        T::write_default(self)
    }

    /// 用迭代器（逐个产出元素的对象）产出的元素来填满一个切片，直到所有元素都已
    /// 初始化，或者迭代器已经没有元素为止。
    ///
    /// 返回两个切片。第一个切片包含原切片中已经初始化的部分。
    /// 第二个切片是原切片中仍未初始化的剩余部分。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果迭代器的 `next` 函数发生了 panic，这个函数也会 panic。
    ///
    /// 如果出现了这样的 panic，在这次操作中之前已经初始化的所有元素都会被
    /// 销毁。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 完全填满切片：
    ///
    /// ```
    /// #![feature(maybe_uninit_fill)]
    /// use std::mem::MaybeUninit;
    ///
    /// let mut buf = [const { MaybeUninit::uninit() }; 5];
    ///
    /// let iter = [1, 2, 3].into_iter().cycle();
    /// let (initialized, remainder) = buf.write_iter(iter);
    ///
    /// assert_eq!(initialized, &mut [1, 2, 3, 1, 2]);
    /// assert_eq!(remainder.len(), 0);
    /// ```
    ///
    /// 只填满切片的一部分：
    ///
    /// ```
    /// #![feature(maybe_uninit_fill)]
    /// use std::mem::MaybeUninit;
    ///
    /// let mut buf = [const { MaybeUninit::uninit() }; 5];
    /// let iter = [1, 2];
    /// let (initialized, remainder) = buf.write_iter(iter);
    ///
    /// assert_eq!(initialized, &mut [1, 2]);
    /// assert_eq!(remainder.len(), 3);
    /// ```
    ///
    /// 填满切片后检查迭代器：
    ///
    /// ```
    /// #![feature(maybe_uninit_fill)]
    /// use std::mem::MaybeUninit;
    ///
    /// let mut buf = [const { MaybeUninit::uninit() }; 3];
    /// let mut iter = [1, 2, 3, 4, 5].into_iter();
    /// let (initialized, remainder) = buf.write_iter(iter.by_ref());
    ///
    /// assert_eq!(initialized, &mut [1, 2, 3]);
    /// assert_eq!(remainder.len(), 0);
    /// assert_eq!(iter.as_slice(), &[4, 5]);
    /// ```
    #[unstable(feature = "maybe_uninit_fill", issue = "117428")]
    pub fn write_iter<I>(&mut self, it: I) -> (&mut [T], &mut [MaybeUninit<T>])
    where
        I: IntoIterator<Item = T>,
    {
        let iter = it.into_iter();
        let mut guard = Guard { slice: self, initialized: 0 };

        for (element, val) in guard.slice.iter_mut().zip(iter) {
            element.write(val);
            guard.initialized += 1;
        }

        let initialized_len = guard.initialized;
        super::forget(guard);

        // SAFETY: guard.initialized <= self.len()
        let (initted, remainder) = unsafe { self.split_at_mut_unchecked(initialized_len) };

        // SAFETY: Valid elements have just been written into `init`, so that portion
        // of `this` is initialized.
        (unsafe { initted.assume_init_mut() }, remainder)
    }

    /// 把这个 `MaybeUninit` 的内容作为一个切片返回，切片中的字节可能是未初始化的。
    ///
    /// 注意，即使 `MaybeUninit` 的内容已经初始化，这个值里仍可能
    /// 含有填充字节（为对齐而留出的字节），它们是没有初始化的。
    ///
    /// 这个方法要求 `T: Freeze`。对带有内部可变性（不用可变引用也能修改里面的值）的类型，
    /// 比如 `Cell<T>`，这个方法不可用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(maybe_uninit_as_bytes)]
    /// use std::mem::MaybeUninit;
    ///
    /// let uninit = [MaybeUninit::new(0x1234u16), MaybeUninit::new(0x5678u16)];
    /// let uninit_bytes = uninit.as_bytes();
    /// let bytes = unsafe { uninit_bytes.assume_init_ref() };
    /// let val1 = u16::from_ne_bytes(bytes[0..2].try_into().unwrap());
    /// let val2 = u16::from_ne_bytes(bytes[2..4].try_into().unwrap());
    /// assert_eq!(&[val1, val2], &[0x1234u16, 0x5678u16]);
    /// ```
    #[unstable(feature = "maybe_uninit_as_bytes", issue = "93092")]
    pub const fn as_bytes(&self) -> &[MaybeUninit<u8>]
    where
        T: Freeze,
    {
        // SAFETY: MaybeUninit<u8> is always valid, even for padding bytes
        unsafe {
            slice::from_raw_parts(self.as_ptr().cast::<MaybeUninit<u8>>(), super::size_of_val(self))
        }
    }

    /// 把这个 `MaybeUninit` 切片的内容作为一个可变切片返回，切片中的字节可能是
    /// 未初始化的。
    ///
    /// 注意，即使 `MaybeUninit` 的内容已经初始化，这个值里仍可能
    /// 含有填充字节（为对齐而留出的字节），它们是没有初始化的。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(maybe_uninit_as_bytes)]
    /// use std::mem::MaybeUninit;
    ///
    /// let mut uninit = [MaybeUninit::<u16>::uninit(), MaybeUninit::<u16>::uninit()];
    /// let uninit_bytes = uninit.as_bytes_mut();
    /// uninit_bytes.write_copy_of_slice(&[0x12, 0x34, 0x56, 0x78]);
    /// let vals = unsafe { uninit.assume_init_ref() };
    /// if cfg!(target_endian = "little") {
    ///     assert_eq!(vals, &[0x3412u16, 0x7856u16]);
    /// } else {
    ///     assert_eq!(vals, &[0x1234u16, 0x5678u16]);
    /// }
    /// ```
    #[unstable(feature = "maybe_uninit_as_bytes", issue = "93092")]
    pub const fn as_bytes_mut(&mut self) -> &mut [MaybeUninit<u8>] {
        // SAFETY: MaybeUninit<u8> is always valid, even for padding bytes
        unsafe {
            slice::from_raw_parts_mut(
                self.as_mut_ptr() as *mut MaybeUninit<u8>,
                super::size_of_val(self),
            )
        }
    }

    /// 在原地销毁里面装的所有值。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须保证切片中的每一个 `MaybeUninit<T>` 都
    /// 确实处于已初始化的状态。如果在内容还没有完全初始化时调用它，
    /// 就会导致未定义行为。
    ///
    /// 此外，类型 `T` 的所有其他必须满足的条件也都要
    /// 成立，因为 `T`（或它的成员）的 `Drop` 实现可能
    /// 依赖这些条件。例如，把一个 `Vec<T>` 的指针设成一个无效但
    /// 不为空的地址，会让它算得上已初始化（按目前的实现来说；
    /// 这并不构成稳定的保证），因为编译器知道的
    /// 关于它的唯一要求，就是数据指针必须
    /// 不为空。然而，销毁这样一个 `Vec<T>` 会导致未定义
    /// 行为。
    #[stable(feature = "maybe_uninit_slice", since = "1.93.0")]
    #[inline(always)]
    #[rustc_const_unstable(feature = "const_drop_in_place", issue = "109342")]
    pub const unsafe fn assume_init_drop(&mut self)
    where
        T: [const] Destruct,
    {
        if !self.is_empty() {
            // SAFETY: the caller must guarantee that every element of `self`
            // is initialized and satisfies all invariants of `T`.
            // Dropping the value in place is safe if that is the case.
            unsafe { ptr::drop_in_place(self as *mut [MaybeUninit<T>] as *mut [T]) }
        }
    }

    /// 取得一个指向里面装的值的共享引用。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果在内容还没有完全初始化时调用它，就会导致未定义行为：
    /// 调用者必须保证切片中的每一个 `MaybeUninit<T>` 都
    /// 确实处于已初始化的状态。
    #[stable(feature = "maybe_uninit_slice", since = "1.93.0")]
    #[rustc_const_stable(feature = "maybe_uninit_slice", since = "1.93.0")]
    #[inline(always)]
    pub const unsafe fn assume_init_ref(&self) -> &[T] {
        // SAFETY: casting `slice` to a `*const [T]` is safe since the caller guarantees that
        // `slice` is initialized, and `MaybeUninit` is guaranteed to have the same layout as `T`.
        // The pointer obtained is valid since it refers to memory owned by `slice` which is a
        // reference and thus guaranteed to be valid for reads.
        unsafe { &*(self as *const Self as *const [T]) }
    }

    /// 取得一个指向里面装的值的可变（独占的）引用。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果在内容还没有完全初始化时调用它，就会导致未定义行为：
    /// 调用者必须保证，切片里的每个 `MaybeUninit<T>`
    /// 都确实处于已初始化的状态。例如，不能用 `.assume_init_mut()`
    /// 来初始化一个 `MaybeUninit` 切片。
    #[stable(feature = "maybe_uninit_slice", since = "1.93.0")]
    #[rustc_const_stable(feature = "maybe_uninit_slice", since = "1.93.0")]
    #[inline(always)]
    pub const unsafe fn assume_init_mut(&mut self) -> &mut [T] {
        // SAFETY: similar to safety notes for `slice_get_ref`, but we have a
        // mutable reference which is also guaranteed to be valid for writes.
        unsafe { &mut *(self as *mut Self as *mut [T]) }
    }
}

impl<T, const N: usize> MaybeUninit<[T; N]> {
    /// 把 `MaybeUninit<[T; N]>` 转置（调换两层包装的里外顺序）成 `[MaybeUninit<T>; N]`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(maybe_uninit_uninit_array_transpose)]
    /// # use std::mem::MaybeUninit;
    ///
    /// let data: [MaybeUninit<u8>; 1000] = MaybeUninit::uninit().transpose();
    /// ```
    #[unstable(feature = "maybe_uninit_uninit_array_transpose", issue = "96097")]
    #[inline]
    pub const fn transpose(self) -> [MaybeUninit<T>; N] {
        // SAFETY: T and MaybeUninit<T> have the same layout
        unsafe { intrinsics::transmute_unchecked(self) }
    }
}

#[stable(feature = "more_conversion_trait_impls", since = "1.95.0")]
impl<T, const N: usize> From<[MaybeUninit<T>; N]> for MaybeUninit<[T; N]> {
    #[inline]
    fn from(arr: [MaybeUninit<T>; N]) -> Self {
        arr.transpose()
    }
}

#[stable(feature = "more_conversion_trait_impls", since = "1.95.0")]
impl<T, const N: usize> AsRef<[MaybeUninit<T>; N]> for MaybeUninit<[T; N]> {
    #[inline]
    fn as_ref(&self) -> &[MaybeUninit<T>; N] {
        // SAFETY: T and MaybeUninit<T> have the same layout
        unsafe { &*ptr::from_ref(self).cast() }
    }
}

#[stable(feature = "more_conversion_trait_impls", since = "1.95.0")]
impl<T, const N: usize> AsRef<[MaybeUninit<T>]> for MaybeUninit<[T; N]> {
    #[inline]
    fn as_ref(&self) -> &[MaybeUninit<T>] {
        AsRef::<[MaybeUninit<T>; N]>::as_ref(self)
    }
}

#[stable(feature = "more_conversion_trait_impls", since = "1.95.0")]
impl<T, const N: usize> AsMut<[MaybeUninit<T>; N]> for MaybeUninit<[T; N]> {
    #[inline]
    fn as_mut(&mut self) -> &mut [MaybeUninit<T>; N] {
        // SAFETY: T and MaybeUninit<T> have the same layout
        unsafe { &mut *ptr::from_mut(self).cast() }
    }
}

#[stable(feature = "more_conversion_trait_impls", since = "1.95.0")]
impl<T, const N: usize> AsMut<[MaybeUninit<T>]> for MaybeUninit<[T; N]> {
    #[inline]
    fn as_mut(&mut self) -> &mut [MaybeUninit<T>] {
        &mut *AsMut::<[MaybeUninit<T>; N]>::as_mut(self)
    }
}

#[stable(feature = "more_conversion_trait_impls", since = "1.95.0")]
impl<T, const N: usize> From<MaybeUninit<[T; N]>> for [MaybeUninit<T>; N] {
    #[inline]
    fn from(arr: MaybeUninit<[T; N]>) -> Self {
        arr.transpose()
    }
}

impl<T, const N: usize> [MaybeUninit<T>; N] {
    /// 把 `[MaybeUninit<T>; N]` 转置（调换两层包装的里外顺序）成 `MaybeUninit<[T; N]>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(maybe_uninit_uninit_array_transpose)]
    /// # use std::mem::MaybeUninit;
    ///
    /// let data = [MaybeUninit::<u8>::uninit(); 1000];
    /// let data: MaybeUninit<[u8; 1000]> = data.transpose();
    /// ```
    #[unstable(feature = "maybe_uninit_uninit_array_transpose", issue = "96097")]
    #[inline]
    pub const fn transpose(self) -> MaybeUninit<[T; N]> {
        // SAFETY: T and MaybeUninit<T> have the same layout
        unsafe { intrinsics::transmute_unchecked(self) }
    }
}

struct Guard<'a, T> {
    slice: &'a mut [MaybeUninit<T>],
    initialized: usize,
}

impl<'a, T> Drop for Guard<'a, T> {
    fn drop(&mut self) {
        let initialized_part = &mut self.slice[..self.initialized];
        // SAFETY: this raw sub-slice will contain only initialized objects.
        unsafe {
            initialized_part.assume_init_drop();
        }
    }
}

trait SpecFill<T> {
    fn spec_fill(&mut self, value: T);
}

impl<T: Clone> SpecFill<T> for [MaybeUninit<T>] {
    default fn spec_fill(&mut self, value: T) {
        let mut guard = Guard { slice: self, initialized: 0 };

        if let Some((last, elems)) = guard.slice.split_last_mut() {
            for el in elems {
                el.write(value.clone());
                guard.initialized += 1;
            }

            last.write(value);
        }
        super::forget(guard);
    }
}

impl<T: TrivialClone> SpecFill<T> for [MaybeUninit<T>] {
    fn spec_fill(&mut self, value: T) {
        // SAFETY: because `T` is `TrivialClone`, this is equivalent to calling
        // `T::clone` for every element. Notably, `TrivialClone` also implies
        // that the `clone` implementation will not panic, so we can avoid
        // initialization guards and such.
        self.fill_with(|| MaybeUninit::new(unsafe { ptr::read(&value) }));
    }
}
