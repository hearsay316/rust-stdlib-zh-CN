//! rustc（Rust 编译器）内部用来手写 MIR（Rust 的一种中间表示，也就是编译器在生成机器码之前用的一种代码形式）的工具。
//!
//! 如果出于某些原因，你并不是在编写 rustc 测试，却发现自己正在考虑使用
//! 这个功能，那就回头吧。它*极其*不稳定。我们完全没有打算让
//! 除了 rustc 的测试套件（编译器自带的一整套测试）刚好用到的那些东西之外，其他任何写法都能正常工作。如果你打错
//! 一个字，编译器很可能会报内部错误（ICE，即编译器自己出了故障）。说真的，这个功能解决不了你的问题。不如转而
//! 支持 [rustc public 项目组](https://github.com/rust-lang/rustc_public)。
//!
//! 本模块的文档讲的是怎么使用这个功能。如果你感兴趣的是
//! 怎么修改它的实现，那些文档大部分都在
//! `rustc_mir_build/src/build/custom/mod.rs` 里。
//!
//! 典型的用法看起来是这样：
//!
//! ```rust
//! #![feature(core_intrinsics, custom_mir)]
//! #![allow(internal_features)]
//!
//! use core::intrinsics::mir::*;
//!
//! #[custom_mir(dialect = "built")]
//! pub fn simple(x: i32) -> i32 {
//!     mir! {
//!         let temp2: i32;
//!
//!         {
//!             let temp1 = x;
//!             Goto(my_second_block)
//!         }
//!
//!         my_second_block = {
//!             temp2 = Move(temp1);
//!             RET = temp2;
//!             Return()
//!         }
//!     }
//! }
//! ```
//!
//! `custom_mir` 属性告诉编译器把这个函数当作自定义 MIR 来处理。这个
//! 属性只能用在函数上——没有任何办法把自定义 MIR 插到
//! 另一个函数的中间。`dialect` 和 `phase` 这两个参数用来说明你在这里插入的是哪一种 [MIR 版本][dialect
//! docs]。一般来说，你会想用 `#![custom_mir(dialect = "built")]`，
//! 前提是你希望自己写的 MIR 被完整的 MIR 流水线（编译器处理 MIR 时依次执行的一串步骤）修改；否则就用 `#![custom_mir(dialect =
//! "runtime", phase = "optimized")]`。
//!
//! [dialect docs]:
//!     https://doc.rust-lang.org/nightly/nightly-rustc/rustc_middle/mir/enum.MirPhase.html
//!
//! [`mir!`] 宏的输入包括：
//!
//!  - 可选的返回类型标注，写法是 `type RET = ...;`。遇到下面的情况时必须写：
//!    编译器推断不出 RET 的类型。
//!  - 一串局部变量的声明，可以为空。局部变量也可以就地声明，也就是直接写在
//!    用 `let` 赋值的地方。类型推断（编译器自动推出变量的类型）一般都能用；遮蔽（用同一个名字重新声明一个新变量）则不行。
//!  - 一串基本块（一段按顺序执行的代码）。其中第一个是起始块，程序从这里开始执行。
//!    除了起始块，其余每个块都要起一个名字，这样才能在后面
//!    引用它们。
//!     - 每个块都是一串以分号结尾的语句，最后跟着一个终止语句（terminator，决定接下来执行哪个块）。
//!       各种语句和终止语句的写法，都设计得尽可能接近
//!       Rust 本身类似概念的语法。完整列表见下文。
//!
//! # <a id="examples"></a>示例
//!
#![cfg_attr(panic = "unwind", doc = "```rust")]
// This test can't support panic=abort because it generates an UnwindContinue MIR terminator.
#![cfg_attr(panic = "abort", doc = "```ignore")]
//! #![feature(core_intrinsics, custom_mir)]
//! #![allow(internal_features)]
//! #![allow(unused_assignments)]
//!
//! use core::intrinsics::mir::*;
//!
//! #[custom_mir(dialect = "built")]
//! pub fn choose_load(a: &i32, b: &i32, c: bool) -> i32 {
//!     mir! {
//!         {
//!             match c {
//!                 true => t,
//!                 _ => f,
//!             }
//!         }
//!
//!         t = {
//!             let temp = a;
//!             Goto(load_and_exit)
//!         }
//!
//!         f = {
//!             temp = b;
//!             Goto(load_and_exit)
//!         }
//!
//!         load_and_exit = {
//!             RET = *temp;
//!             Return()
//!         }
//!     }
//! }
//!
//! #[custom_mir(dialect = "built")]
//! fn unwrap_unchecked<T>(opt: Option<T>) -> T {
//!     mir! {
//!         {
//!             RET = Move(Field(Variant(opt, 1), 0));
//!             Return()
//!         }
//!     }
//! }
//!
//! #[custom_mir(dialect = "runtime", phase = "optimized")]
//! fn push_and_pop<T>(v: &mut Vec<T>, value: T) {
//!     mir! {
//!         let _unused;
//!         let popped;
//!
//!         {
//!             Call(_unused = Vec::push(v, value), ReturnTo(pop), UnwindContinue())
//!         }
//!
//!         pop = {
//!             Call(popped = Vec::pop(v), ReturnTo(drop), UnwindContinue())
//!         }
//!
//!         drop = {
//!             Drop(popped, ReturnTo(ret), UnwindContinue())
//!         }
//!
//!         ret = {
//!             Return()
//!         }
//!     }
//! }
//!
//! #[custom_mir(dialect = "runtime", phase = "optimized")]
//! fn annotated_return_type() -> (i32, bool) {
//!     mir! {
//!         type RET = (i32, bool);
//!         {
//!             RET.0 = 1;
//!             RET.1 = true;
//!             Return()
//!         }
//!     }
//! }
//! ```
//!
//! 我们也能触发那种要到编译器足够靠后的阶段才会出现的
//! 编译失败：
//!
//! ```rust,compile_fail
//! #![feature(core_intrinsics, custom_mir)]
//!
//! extern crate core;
//! use core::intrinsics::mir::*;
//!
//! #[custom_mir(dialect = "built")]
//! fn borrow_error(should_init: bool) -> i32 {
//!     mir! {
//!         let temp: i32;
//!
//!         {
//!             match should_init {
//!                 true => init,
//!                 _ => use_temp,
//!             }
//!         }
//!
//!         init = {
//!             temp = 0;
//!             Goto(use_temp)
//!         }
//!
//!         use_temp = {
//!             RET = temp;
//!             Return()
//!         }
//!     }
//! }
//! ```
//!
//! ```text
//! error[E0381]: used binding is possibly-uninitialized
//!   --> test.rs:24:13
//!    |
//! 8  | /     mir! {
//! 9  | |         let temp: i32;
//! 10 | |
//! 11 | |         {
//! ...  |
//! 19 | |             temp = 0;
//!    | |             -------- binding initialized here in some conditions
//! ...  |
//! 24 | |             RET = temp;
//!    | |             ^^^^^^^^^^ value used here but it is possibly-uninitialized
//! 25 | |             Return()
//! 26 | |         }
//! 27 | |     }
//!    | |_____- binding declared here but left uninitialized
//!
//! error: aborting due to 1 previous error
//!
//! For more information about this error, try `rustc --explain E0381`.
//! ```
//!
//! # <a id="syntax"></a>语法
//!
//! 下面的列表完整地说明了各种 MIR 结构可以怎样创建。
//! 列表里没有的东西，都应当当作不支持；欢迎大家提交 PR（拉取请求，也就是请求把自己的代码合并进项目）。
//!
//! #### <a id="locals"></a>局部变量
//!
//!  - 返回值所在的局部变量 `_0` 总是可以通过 `RET` 来访问。
//!  - 函数参数可以用它们原本的名字来访问。
//!  - 其余所有局部变量都需要先在某个地方用 `let` 声明，之后就能按名字访问。
//!
//! #### <a id="places"></a>位置（Place）
//!  - 局部变量会隐式地（也就是自动地，不用额外写代码）转换成位置。
//!  - 访问字段、解引用（顺着指针取出它指向的东西）和索引都按平常的写法用。
//!  - 要访问枚举变体（variant，枚举的某一种取值）里的字段，可以用 [`Variant`] 和 [`Field`] 这两个关联函数，
//!    详情请看它们的文档。
//!
//! #### <a id="operands"></a>操作数（Operand）
//!  - 位置会隐式地转换成 `Copy`（复制）操作数。
//!  - `Move`（移动）操作数可以用 [`Move`] 来创建。
//!  - 常量代码块、字面量（直接写在代码里的值）、具名常量和常量参数都能直接使用。
//!  - [`Static`] 和 [`StaticMut`] 可以用来创建指向静态变量的 `&T` 和 `*mut T`。它们在 MIR 里是
//!    常量，也是访问静态变量的唯一方式。
//!
//! #### <a id="statements"></a>语句
//!  - 赋值语句就用 Rust 平常的赋值写法。
//!  - [`StorageLive`]、[`StorageDead`]、[`StorageAlloc`] 这几种语句都有对应的关联函数。
//!
//! #### <a id="rvalues"></a>右值（Rvalue）
//!
//!  - 操作数会隐式地转换成 `Use`（使用）右值。
//!  - `&`、`&mut`、`addr_of!` 和 `addr_of_mut!` 都可以用来创建各自对应的右值。
//!  - [`CastTransmute`]、[`CastPtrToPtr`]、[`CastUnsize`] 和 [`Discriminant`]
//!    都有对应的关联函数。
//!  - 一元运算和二元运算就用 Rust 平常的写法，比如 `a * b`、`!c` 等。
//!  - 二元运算 `Offset`（偏移）可以用 [`Offset`] 来创建。
//!  - 带溢出检查的二元运算，写法是把对应的二元运算包在 [`Checked`] 里。
//!  - 数组重复语法（`[foo; 10]`）会创建对应的右值。
//!
//! #### <a id="terminators"></a>终止语句（Terminator）
//!
//!  - [`Goto`]、[`Return`]、[`Unreachable`] 和 [`Drop`](Drop()) 都有关联函数。
//!  - `match some_int_operand` 会变成 `SwitchInt`。每个分支都应写成 `literal => basic_block`
//!     - 例外的是最后一个分支，它必须写成 `_ => basic_block`，对应的是
//!       “其余情况”分支（前面的值都没匹配上时走的那一支）。
//!  - [`Call`] 也有一个关联函数，写法比较特殊：
//!    `Call(ret_val = function(arg1, arg2, ...), ReturnTo(next_block), UnwindContinue())`。
//!  - [`TailCall`] 没有存放返回值的目标位置，也没有下一个块，所以它的写法只是
//!    `TailCall(function(arg1, arg2, ...))`。
//!
//! #### <a id="debuginfo"></a>调试信息（Debuginfo）
//!
//! 调试信息会把源代码里的变量名（这些变量可能已经不存在了）和
//! 指明该变量的值存放在哪里的 MIR 表达式关联起来。这样写所用的语法
//! 是：
//! ```text
//! debug source_var_name => expression;
//! ```
//! `expression` 里既可以用位置，也可以用常量。
//!
//! ```rust
//! #![allow(internal_features)]
//! #![feature(core_intrinsics, custom_mir)]
//!
//! use core::intrinsics::mir::*;
//!
//! #[custom_mir(dialect = "built")]
//! fn debuginfo(arg: Option<&i32>) {
//!     mir!(
//!         // Debuginfo for a source variable `plain_local` that just duplicates `arg`.
//!         debug plain_local => arg;
//!         // Debuginfo for a source variable `projection` that can be computed by dereferencing
//!         // a field of `arg`.
//!         debug projection => *Field::<&i32>(Variant(arg, 1), 0);
//!         // Debuginfo for a source variable `constant` that always holds the value `5`.
//!         debug constant => 5_usize;
//!         {
//!             Return()
//!         }
//!     )
//! }
//! ```

#![unstable(
    feature = "custom_mir",
    reason = "MIR is an implementation detail and extremely unstable",
    issue = "none"
)]
#![allow(unused_variables, non_snake_case, missing_debug_implementations, missing_docs)]

/// 表示基本块（一段按顺序执行的代码）的类型。
///
/// 所有终止语句的返回类型都是这个类型，这有助于获得一定的类型安全。
#[rustc_diagnostic_item = "mir_basic_block"]
pub enum BasicBlock {
    /// 一个非清理的基本块（也就是普通的基本块）。
    Normal,
    /// 一个处在栈展开（unwind，出错后逐层退出函数并做清理）路径上的基本块。
    Cleanup,
}

/// 在栈展开过程中终止进程的原因。
#[rustc_diagnostic_item = "mir_unwind_terminate_reason"]
pub enum UnwindTerminateReason {
    /// 按照这个函数的 ABI（二进制接口，规定函数怎么被调用），根本不可能进行栈展开。
    Abi,
    /// 我们已经在为一次正在进行的栈展开做清理，这时又出现了*第二次*、*嵌套的*栈展开，它是由
    /// drop 胶水（drop glue，编译器自动生成、负责做清理的代码）触发的。
    InCleanup,
}

pub use UnwindTerminateReason::{Abi as ReasonAbi, InCleanup as ReasonInCleanup};

macro_rules! define {
    ($name:literal, $( #[ $meta:meta ] )* fn $($sig:tt)*) => {
        #[rustc_diagnostic_item = $name]
        #[inline]
        $( #[ $meta ] )*
        pub fn $($sig)* { panic!() }
    }
}

// Unwind actions
pub struct UnwindActionArg;
define!(
    "mir_unwind_continue",
    /// 一种继续栈展开的展开动作。
    fn UnwindContinue() -> UnwindActionArg
);
define!(
    "mir_unwind_unreachable",
    /// 一种会触发未定义行为（编译器不保证结果）的展开动作。
    fn UnwindUnreachable() -> UnwindActionArg
);
define!(
    "mir_unwind_terminate",
    /// 一种终止程序执行的展开动作。
    ///
    /// `UnwindTerminate` 也可以当作终止语句来用。
    fn UnwindTerminate(reason: UnwindTerminateReason) -> UnwindActionArg
);
define!(
    "mir_unwind_cleanup",
    /// 一种让程序在指定的基本块里继续执行的展开动作。
    fn UnwindCleanup(goto: BasicBlock) -> UnwindActionArg
);

// Return destination for `Call`
pub struct ReturnToArg;
define!("mir_return_to", fn ReturnTo(goto: BasicBlock) -> ReturnToArg);

// Terminators
define!("mir_return", fn Return() -> BasicBlock);
define!("mir_goto", fn Goto(destination: BasicBlock) -> BasicBlock);
define!("mir_unreachable", fn Unreachable() -> BasicBlock);
define!("mir_drop",
    /// 丢弃（drop）某个位置里存放的内容。
    ///
    /// 第一个参数必须是一个位置。
    ///
    /// 第二个参数必须写成 `ReturnTo(bb)` 的形式，其中 `bb` 是一个基本块，
    /// 析构函数（负责做清理的函数）返回之后，就会跳到这个块。
    ///
    /// 第三个参数说明发生栈展开时会怎样。它可以是下面几种之一：
    /// - [`UnwindContinue`]
    /// - [`UnwindUnreachable`]
    /// - [`UnwindTerminate`]
    /// - [`UnwindCleanup`]
    fn Drop<T>(place: T, goto: ReturnToArg, unwind_action: UnwindActionArg)
);
define!("mir_call",
    /// 调用一个函数。
    ///
    /// 第一个参数必须写成 `ret_val = fun(arg1, arg2, ...)` 的形式。
    ///
    /// 第二个参数必须写成 `ReturnTo(bb)` 的形式，其中 `bb` 是一个基本块，
    /// 函数返回之后，就会跳到这个块。
    ///
    /// 第三个参数说明发生栈展开时会怎样。它可以是下面几种之一：
    /// - [`UnwindContinue`]
    /// - [`UnwindUnreachable`]
    /// - [`UnwindTerminate`]
    /// - [`UnwindCleanup`]
    fn Call(call: (), goto: ReturnToArg, unwind_action: UnwindActionArg)
);
define!("mir_tail_call",
    /// 调用一个函数。
    ///
    /// 参数必须写成 `fun(arg1, arg2, ...)` 的形式。
    fn TailCall<T>(call: T)
);
define!("mir_unwind_resume",
    /// 一个让栈展开继续进行下去的终止语句。
    fn UnwindResume()
);

define!("mir_storage_live", fn StorageLive<T>(local: T));
define!("mir_storage_dead", fn StorageDead<T>(local: T));
define!(
    "mir_storage_alloc",
    /// 如果这个局部变量是存活的但还没有分配存储空间，就为它分配一块装着未初始化
    /// 字节的存储空间。如果这个局部变量已经有了存储空间，这条语句就没有任何效果。
    fn StorageAlloc<T>(local: T)
);
define!("mir_assume", fn Assume(operand: bool));
define!("mir_checked", fn Checked<T>(binop: T) -> (T, bool));
define!(
    "mir_ptr_metadata",
    fn PtrMetadata<P: ?Sized>(place: *const P) -> <P as ::core::ptr::Pointee>::Metadata
);
define!("mir_move", fn Move<T>(place: T) -> T);
define!("mir_static", fn Static<T>(s: T) -> &'static T);
define!("mir_static_mut", fn StaticMut<T>(s: T) -> *mut T);
define!(
    "mir_discriminant",
    /// 获取某个位置的判别值（discriminant，用来区分枚举是哪一个变体的那个值）。
    fn Discriminant<T>(place: T) -> <T as ::core::marker::DiscriminantKind>::Discriminant
);
define!("mir_set_discriminant", fn SetDiscriminant<T>(place: T, index: u32));
define!("mir_offset", fn Offset<T, U>(ptr: T, count: U) -> T);
define!(
    "mir_field",
    /// 访问某个位置里指定序号的字段。
    ///
    /// 只有和 [`Variant`] 配合使用才有意义。如果你要访问字段的那种类型
    /// 并没有变体，那你直接用平常的字段投影（访问字段）写法就可以了。
    ///
    /// 在 Rust 里，没有正规的办法对变体做位置投影（从某个位置进一步取出其中的一部分），所以这两个
    /// 函数是一种变通办法。要访问变体的某个字段，可以用 `Field(Variant(place,
    /// var_idx), field_idx)`，其中 `var_idx` 和 `field_idx` 要填合适的字面量。有几点
    /// 需要注意：
    ///
    ///  - `Variant` 的返回类型总是 `()`。不用担心这一点，正确的 MIR 照样会
    ///    生成出来。
    ///  - 在某些情况下，`Field` 的返回类型无法被推断出来。遇到这些情况，你可能需要
    ///    在函数上把返回类型标注出来。
    ///  - 由于 `Field` 是一次函数调用，而不是位置表达式（表示内存里某个位置的表达式），所以把它用在表达式
    ///    的左边会被编译器拒绝。[`place!`] 这个宏就是为了
    ///    绕开这个问题而提供的。把赋值语句的左边用这个宏包起来，好让
    ///    编译器相信这样做没问题。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```rust
    /// #![allow(internal_features)]
    /// #![feature(custom_mir, core_intrinsics)]
    ///
    /// use core::intrinsics::mir::*;
    ///
    /// #[custom_mir(dialect = "built")]
    /// fn unwrap_deref(opt: Option<&i32>) -> i32 {
    ///     mir! {
    ///         {
    ///             RET = *Field::<&i32>(Variant(opt, 1), 0);
    ///             Return()
    ///         }
    ///     }
    /// }
    ///
    /// #[custom_mir(dialect = "built")]
    /// fn set(opt: &mut Option<i32>) {
    ///     mir! {
    ///         {
    ///             place!(Field(Variant(*opt, 1), 0)) = 5;
    ///             Return()
    ///         }
    ///     }
    /// }
    /// ```
    fn Field<F>(place: (), field: u32) -> F
);
define!(
    "mir_variant",
    /// 给这个位置加上一个指定序号的变体投影（也就是从它进一步取到某个变体）。
    ///
    /// 文档请看 [`Field`]。
    fn Variant<T>(place: T, index: u32) -> ()
);
define!(
    "mir_cast_transmute",
    /// 生成一个 `CastKind::Transmute` 类型的转换（cast）。
    ///
    /// 用来测试当 `sizeof(T) != sizeof(U)` 时的未定义行为（UB），这种情况没办法
    /// 用普通的 `mem::transmute` 生成出来。
    fn CastTransmute<T, U>(operand: T) -> U
);
define!(
    "mir_cast_ptr_to_ptr",
    /// 生成一个 `CastKind::PtrToPtr` 类型的转换。
    ///
    /// 这样就能绕过正常的检查，生成一些奇怪的转换。
    fn CastPtrToPtr<T, U>(operand: T) -> U
);
define!(
    "mir_cast_unsize",
    /// 生成一个 `CastKind::PointerCoercion(Unsize)` 类型的转换。
    ///
    /// 这样就能绕过正常的检查，生成一些奇怪的转换。
    fn CastUnsize<T, U>(operand: T) -> U
);
define!(
    "mir_make_place",
    #[doc(hidden)]
    fn __internal_make_place<T>(place: T) -> *mut T
);
define!(
    "mir_debuginfo",
    #[doc(hidden)]
    fn __debuginfo<T>(name: &'static str, s: T)
);

#[rustc_diagnostic_item = "mir_cast_fn_ptr_safety"]
pub enum Safety {
    Safe,
    Unsafe,
}
#[rustc_diagnostic_item = "mir_cast_ptr_coercion"]
pub enum PointerCoercion {
    ReifyFnPointer(Safety),
    UnsafeFnPointer,
    ClosureFnPointer(Safety),
    MutToConstPointer,
    ArrayToPointer,
    UnsizePointee,
}
#[rustc_diagnostic_item = "mir_cast_kind"]
pub enum CastKind {
    PointerExposeProvenance,
    PointerWithExposedProvenance,
    IntToInt,
    FloatToInt,
    FloatToFloat,
    IntToFloat,
    PtrToPtr,
    FnPtrToPtr,
    Transmute,
    BoxDerefTransmute,
    Subtype,
    PointerCoercion(PointerCoercion),
}
define!(
    "mir_cast",
    /// 生成一个指定种类的转换。
    fn Cast<T, U>(operand: T, kind: CastKind) -> U
);

/// 用来生成自定义 MIR 的宏。
///
/// 语法的详细说明请看模块文档。这个宏没有什么魔法——它只是把
/// 你写的 MIR 变换成编译器更容易解析的形式。
#[rustc_macro_transparency = "transparent"]
pub macro mir {
    {
        $(type RET = $ret_ty:ty ;)?
        $(let $local_decl:ident $(: $local_decl_ty:ty)? ;)*
        $(debug $dbg_name:ident => $dbg_data:expr ;)*

        {
            $($entry:tt)*
        }

        $(
            $block_name:ident $(($block_cleanup:ident))? = {
                $($block:tt)*
            }
        )*
    } => {{
        // First, we declare all basic blocks.
        __internal_declare_basic_blocks!($(
            $block_name $(($block_cleanup))?
        )*);
        {
            // Now all locals
            #[allow(non_snake_case)]
            let RET $(: $ret_ty)?;
            $(
                let $local_decl $(: $local_decl_ty)? ;
            )*
            ::core::intrinsics::mir::__internal_extract_let!($($entry)*);
            $(
                ::core::intrinsics::mir::__internal_extract_let!($($block)*);
            )*

            {
                // Now debuginfo
                $(
                    __debuginfo(stringify!($dbg_name), $dbg_data);
                )*

                {
                    // Finally, the contents of the basic blocks
                    ::core::intrinsics::mir::__internal_remove_let!({
                        {}
                        { $($entry)* }
                    });
                    $(
                        ::core::intrinsics::mir::__internal_remove_let!({
                            {}
                            { $($block)* }
                        });
                    )*

                    RET
                }
            }
        }
    }}
}

/// 辅助宏，让你能把一个值表达式当作位置表达式来用。
///
/// 为什么需要它、怎么使用它，请看 [`Variant`] 的文档。
pub macro place($e:expr) {
    (*::core::intrinsics::mir::__internal_make_place($e))
}

/// 辅助宏，用来从一串语句里把 `let` 声明抽出来。
///
/// 这个宏用的是“语句咀嚼器”（statement muncher）的写法。每次调用都会解析出输入里的第一条
/// 语句，对它做相应的处理，然后递归地（自己调用自己）调用同一个宏，
/// 去处理剩下的输入。
#[doc(hidden)]
pub macro __internal_extract_let {
    // If it's a `let` like statement, keep the `let`
    (
        let $var:ident $(: $ty:ty)? = $expr:expr; $($rest:tt)*
    ) => {
        let $var $(: $ty)?;
        ::core::intrinsics::mir::__internal_extract_let!($($rest)*);
    },
    // Due to #86730, we have to handle const blocks separately
    (
        let $var:ident $(: $ty:ty)? = const $block:block; $($rest:tt)*
    ) => {
        let $var $(: $ty)?;
        ::core::intrinsics::mir::__internal_extract_let!($($rest)*);
    },
    // Otherwise, output nothing
    (
        $stmt:stmt; $($rest:tt)*
    ) => {
        ::core::intrinsics::mir::__internal_extract_let!($($rest)*);
    },
    (
        $expr:expr
    ) => {}
}

/// 辅助宏，用来把 `let` 声明从一串语句里去掉。
///
/// 因为处在表达式位置的宏没法展开成“语句 + 表达式”，我们在这里需要
/// 稍微想点办法。总体策略和上面一样，也是语句咀嚼，不过宏的输出
/// 会“存”到下一次宏调用里。看例子最容易理解：
/// ```text
/// invoke!(
///     {
///         {
///             x = 5;
///         }
///         {
///             let d = e;
///             Call()
///         }
///     }
/// )
/// ```
/// 会变成
/// ```text
/// invoke!(
///     {
///         {
///             x = 5;
///             d = e;
///         }
///         {
///             Call()
///         }
///     }
/// )
/// ```
#[doc(hidden)]
pub macro __internal_remove_let {
    // If it's a `let` like statement, remove the `let`
    (
        {
            {
                $($already_parsed:tt)*
            }
            {
                let $var:ident $(: $ty:ty)? = $expr:expr;
                $($rest:tt)*
            }
        }
    ) => { ::core::intrinsics::mir::__internal_remove_let!(
        {
            {
                $($already_parsed)*
                $var = $expr;
            }
            {
                $($rest)*
            }
        }
    )},
    // Due to #86730 , we have to handle const blocks separately
    (
        {
            {
                $($already_parsed:tt)*
            }
            {
                let $var:ident $(: $ty:ty)? = const $block:block;
                $($rest:tt)*
            }
        }
    ) => { ::core::intrinsics::mir::__internal_remove_let!(
        {
            {
                $($already_parsed)*
                $var = const $block;
            }
            {
                $($rest)*
            }
        }
    )},
    // Otherwise, keep going
    (
        {
            {
                $($already_parsed:tt)*
            }
            {
                $stmt:stmt;
                $($rest:tt)*
            }
        }
    ) => { ::core::intrinsics::mir::__internal_remove_let!(
        {
            {
                $($already_parsed)*
                $stmt;
            }
            {
                $($rest)*
            }
        }
    )},
    (
        {
            {
                $($already_parsed:tt)*
            }
            {
                $expr:expr
            }
        }
    ) => {
        {
            $($already_parsed)*
            $expr
        }
    },
}

/// 辅助宏，用来声明各个基本块。
#[doc(hidden)]
pub macro __internal_declare_basic_blocks {
    () => {},
    ($name:ident (cleanup) $($rest:tt)*) => {
        let $name = ::core::intrinsics::mir::BasicBlock::Cleanup;
        __internal_declare_basic_blocks!($($rest)*)
    },
    ($name:ident $($rest:tt)*) => {
        let $name = ::core::intrinsics::mir::BasicBlock::Normal;
        __internal_declare_basic_blocks!($($rest)*)
    },
}
