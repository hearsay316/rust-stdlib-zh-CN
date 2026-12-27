//! 这是个 MVP（minimum viable product，最小可用版本），用来以
//! 运行时或编译期常量求值（const-eval）都能处理的方式，公开类型的编译期信息。

use crate::any::TypeId;
use crate::marker::{DiscriminantKind, PointeeSized};
use crate::mem::{Alignment, Discriminant};
use crate::ops::Code;
use crate::ptr::{DynMetadata, NonNull};
use crate::{fmt, intrinsics};

/// 这个函数不会被直接调用。取而代之的是，会有一个指针指向它单态化（monomorphized，泛型代入具体类型之后）后的
/// 实例，这个指针由 [`TypeId::variant_getter`] 返回。
///
/// # <a id="errors"></a>错误
/// 用不是枚举的东西调用它，会造成 ICE（internal compiler error，编译器内部错误）。这一点已经由
/// [`TypeId::variant_getter`] 帮你防住了。
///
/// # <a id="safety"></a>安全要求
///
/// 关于如何安全地使用这个函数，请看 [`TypeId::variant_getter`]。
#[lang = "variant_getter"]
unsafe fn variant_getter<T>(val: *const ()) -> VariantId
where
    <T as DiscriminantKind>::Discriminant: 'static,
{
    // SAFETY: up to the caller to uphold, documented in `TypeId::variant_getter`.
    let v: &T = unsafe { &*val.cast::<T>() };
    let discriminant = core::mem::discriminant(v);
    let lookup_table: &'static [<T as DiscriminantKind>::Discriminant] =
        const { intrinsics::reflection::type_id_variant_lookup_table::<T>() };

    if lookup_table.is_empty() {
        // for types other then enums the table will be empty
        return VariantId { base: const { of::<T>() }, variant: 0 };
    }

    let variant = lookup_table
        .iter()
        .position(|d| Discriminant(*d) == discriminant)
        .expect("table contains all possible discriminants");
    VariantId { base: const { of::<T>() }, variant }
}

/// 编译期的类型信息。
#[derive(Debug)]
#[non_exhaustive]
#[lang = "type_kind"]
#[unstable(feature = "type_info", issue = "146922")]
pub enum TypeKind {
    /// 元组（按顺序放在一起的一组值）。
    Tuple,
    /// 数组（固定长度的同类型元素序列）。
    Array,
    /// 切片（slice，指向一段连续序列的视图）。
    Slice,
    /// 动态 trait（也就是写成 dyn Trait 的那种类型）。
    DynTrait,
    /// 结构体（把若干字段放在一起的类型）。
    Struct,
    /// 枚举（可选值有多种形式的类型）。
    Enum,
    /// 联合体（union，多个字段共用同一块内存的类型）。
    Union,
    /// 基本布尔类型。
    Bool,
    /// 基本字符类型。
    Char,
    /// 基本的有符号和无符号整数类型。
    Int,
    /// 基本浮点类型（floating-point，带小数点的数）。
    Float,
    /// 字符串切片类型（string slice，一段 UTF-8 文字的视图）。
    Str,
    /// 引用。
    Reference,
    /// 指针。
    Pointer,
    /// 函数指针。
    FnPtr,
    /// Never 类型（永不类型，不可能有值的类型）。
    Never,
    /// FIXME(#146922)：把所有常见类型都加进来
    /// 这份列表并不完整
    /// - Type（类型别名）
    Other,
}

/// 某个 trait 实现的信息，你可以用 [Self::get_vtable] 取得它的虚表（vtable，一张函数指针表，列出这个实现提供的各个方法）
#[derive(Debug, PartialEq, Eq)]
#[unstable(feature = "type_info", issue = "146922")]
pub struct TraitImpl<T: PointeeSized> {
    pub(crate) vtable: DynMetadata<T>,
}

impl<T: PointeeSized> TraitImpl<T> {
    /// 取得用于类型反射（reflection，在运行时查看类型信息）映射的原始虚表（vtable）。
    pub const fn get_vtable(&self) -> DynMetadata<T> {
        self.vtable
    }
}

impl TypeId {
    /// 计算某个具体类型（concrete type，已经确定了是什么的类型）的类型信息。
    /// 它只能在编译期调用。
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn info(self) -> TypeKind {
        intrinsics::reflection::type_id_type_of(self)
    }
}

impl TypeKind {
    /// 返回泛型类型参数的类型信息。
    ///
    /// 注意：跟 `TypeId`（指通过 `TypeId::of` 得到的那些）不同，`Type`
    /// 结构体和它的各个字段所包含的 `TypeId`，不一定
    /// 是从满足 `'static` 生命周期约束（类型里不包含指向更短生命周期数据的引用）的类型得来的。这意味着，使用
    /// 从这个函数（直接或间接）得到的 `TypeId`，
    /// 有可能破坏其他使用 `TypeId` 的 crate（代码包）
    /// 可能默认成立的不变量。
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    pub const fn of<T: ?Sized>() -> Self {
        const { intrinsics::reflection::type_id::<T>().info() }
    }
}

// FIXME(reflection): get rid of the static lifetime bound on TypeId and remove this function.
/// 返回泛型类型参数的 [TypeId]。
///
/// 它和 [TypeId::of] 完全一样，只是没有静态生命周期（'static）的约束。它将来会被
/// 移除。
#[must_use]
#[unstable(feature = "type_info", issue = "146922")]
#[rustc_const_unstable(feature = "type_info", issue = "146922")]
pub const fn of<T: ?Sized>() -> TypeId {
    const { intrinsics::reflection::type_id::<T>() }
}

/// 关于动态 trait 的编译期类型信息。
/// FIXME(#146922)：补上父 trait（supertrait，实现它之前必须先实现的其他 trait）和泛型
#[derive(Debug)]
#[non_exhaustive]
#[lang = "DynTrait"]
#[unstable(feature = "type_info", issue = "146922")]
pub struct DynTrait {
    /// 动态 trait 的各个谓词（predicate，对类型提出的一条要求）。
    pub predicates: &'static [DynTraitPredicate],
}

/// 关于动态 trait 谓词的编译期类型信息。
#[derive(Debug)]
#[non_exhaustive]
#[unstable(feature = "type_info", issue = "146922")]
pub struct DynTraitPredicate {
    /// 把这个 trait 当作动态 trait 类型时的类型。
    pub trait_ty: Trait,
}

/// 关于某个 trait 的编译期类型信息。
#[derive(Debug)]
#[non_exhaustive]
#[unstable(feature = "type_info", issue = "146922")]
pub struct Trait {
    /// 这个 trait 作为动态类型时的 TypeId
    pub ty: TypeId,
    /// 这个 trait 是不是自动 trait（auto trait，不用手写实现、编译器会自动替你实现的那种）
    pub is_auto: bool,
}

/// 关于结构体、枚举的变体和联合体的变体里已经实例化（instantiated，泛型已经代入具体类型）的泛型的编译期类型信息。
#[derive(Debug)]
#[non_exhaustive]
#[unstable(feature = "type_info", issue = "146922")]
#[lang = "type_info_generic"]
pub enum Generic {
    /// 生命周期。
    Lifetime(Lifetime),
    /// 类型。
    Type(GenericType),
    /// 常量参数（const parameter，编译期就已确定的值参数）。
    Const(Const),
}

/// 关于泛型生命周期的编译期类型信息。
#[derive(Debug)]
#[non_exhaustive]
#[unstable(feature = "type_info", issue = "146922")]
pub struct Lifetime {
    // No additional information to provide for now.
}

/// 关于已经实例化（instantiated，泛型已经代入具体类型）的泛型类型的编译期类型信息。
#[derive(Debug)]
#[non_exhaustive]
#[unstable(feature = "type_info", issue = "146922")]
pub struct GenericType {
    /// 类型本身。
    pub ty: TypeId,
}

/// 关于泛型常量参数的编译期类型信息。
#[derive(Debug)]
#[non_exhaustive]
#[unstable(feature = "type_info", issue = "146922")]
pub struct Const {
    /// 这个常量的类型。
    pub ty: TypeId,
}

/// 关于字符串切片类型的编译期类型信息。
#[derive(Debug)]
#[non_exhaustive]
#[unstable(feature = "type_info", issue = "146922")]
pub struct Str {
    // No additional information to provide for now.
}

#[derive(Debug)]
#[lang = "FnPtr"]
#[unstable(feature = "type_info", issue = "146922")]
/// 函数指针，例如 fn(u8)，
pub struct FnPtr {
    is_unsafe: bool,
    abi: Abi,
    inputs: &'static [TypeId],
    output: TypeId,
    variadic: bool,
    // FIXME(splat): should these fields be private, or merged into an Option<u8/u16>?
    /// 是否有函数参数被展开了（splat，把一个元组参数拆成多个参数）？
    is_splatted: bool,

    splatted_index: u8,
}

impl FnPtr {
    /// 返回被展开的那个函数参数的序号；如果没有参数被展开，则返回 `None`。
    ///
    /// 例如，在 `fn overload(a: u8, #[rustc_splat] b: (f32, usize))` 中，这个序号是 1，
    /// 而调用时可以写成 `overload(a, 1.0, 2)`。
    pub const fn splatted(&self) -> Option<u8> {
        if self.is_splatted { Some(self.splatted_index) } else { None }
    }
    /// 这个函数是不是可变参数函数（variadic，参数个数不固定），例如 extern "C" fn add(n: usize, mut args: ...);
    pub const fn is_variadic(&self) -> bool {
        self.variadic
    }
    /// 它指向的是不是 unsafe 函数（不安全函数，调用时需要程序员自己保证安全的函数）。
    pub const fn is_unsafe(&self) -> bool {
        self.is_unsafe
    }
    /// 返回应用二进制接口（ABI，application binary interface，规定函数调用时参数、返回值等在机器层面怎么传递的约定）。例如 extern "C"。
    pub const fn abi(&self) -> Abi {
        self.abi
    }
    /// 函数各个参数的类型
    pub const fn inputs(&self) -> &'static [TypeId] {
        self.inputs
    }
    /// 函数返回的各个类型的列表。对于没有指定输出
    /// 的函数，这里返回 `TypeId::of<()>`。
    pub const fn output(&self) -> TypeId {
        self.output
    }
}

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[unstable(feature = "type_info", issue = "146922")]
/// [FnPtr] 的 ABI
pub enum Abi {
    /// 有名字的 ABI，例如 extern "custom"、"stdcall" 等。
    Named(&'static str),

    /// 默认
    #[default]
    ExternRust,

    /// C 调用约定（calling convention）
    ExternC,
}

impl TypeId {
    /// 如果这个 `TypeId` 所表示的类型是有符号整数，则返回 `true`。
    ///
    /// 其他情况都返回 false。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// assert_eq!(const { TypeId::of::<i32>().is_signed() }, true);
    /// assert_eq!(const { TypeId::of::<u8>().is_signed() }, false);
    /// assert_eq!(const { TypeId::of::<bool>().is_signed() }, false);
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn is_signed(self) -> bool {
        intrinsics::reflection::type_id_is_signed(self)
    }

    /// 如果在一个表示数组或切片的 `TypeId` 上调用，这个方法返回
    /// 每个元素的类型；其他情况则返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// assert_eq!(const { TypeId::of::<[u32; 16]>().element_ty() }, Some(TypeId::of::<u32>()));
    /// assert_eq!(const { TypeId::of::<u8>().element_ty() }, None); // not an array or slice
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn element_ty(self) -> Option<TypeId> {
        intrinsics::reflection::type_id_element_ty(self)
    }

    /// 给定一个表示 dyn trait（动态 trait）的 `TypeId`，返回一个
    /// [`DynTrait`]。在其他类型上调用时，返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    /// use std::fmt::Debug;
    ///
    /// #[derive(Debug)]
    /// struct A;
    ///
    /// const {
    ///     let dyn_id = TypeId::of::<dyn Debug + Send>();
    ///     let predicates = dyn_id.dyn_trait().unwrap().predicates;
    ///
    ///     let debug_ty = predicates[0].trait_ty.ty;
    ///     let send_ty = predicates[1].trait_ty.ty;
    ///
    ///     let type_id = TypeId::of::<A>();
    ///
    ///     assert!(type_id.trait_info_of_trait_type_id(debug_ty).is_some());
    ///     assert!(type_id.trait_info_of_trait_type_id(send_ty).is_none());
    /// }
    /// ```
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn dyn_trait(self) -> Option<DynTrait> {
        intrinsics::reflection::type_id_dyn_trait(self)
    }

    /// 如果在一个表示数组的 `TypeId` 上调用，这个方法返回数组的长度；
    /// 其他所有情况都返回零。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// assert_eq!(const { TypeId::of::<[u32; 16]>().array_len() }, 16);
    /// assert_eq!(const { TypeId::of::<u8>().array_len() }, 0); // not an array
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn array_len(self) -> usize {
        intrinsics::reflection::type_id_array_len(self)
    }

    /// 返回这个 `TypeId` 所表示类型的大小。如果它是动态大小类型（unsized，大小在编译期无法确定的类型），则返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// assert_eq!(const { TypeId::of::<u32>().size() }, Some(4));
    /// assert_eq!(const { TypeId::of::<[u8; 16]>().size() }, Some(16));
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn size(self) -> Option<usize> {
        intrinsics::reflection::type_id_size_of(self)
    }

    /// 返回这个 `TypeId` 所表示类型的对齐值。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// assert_eq!(const { TypeId::of::<u32>().alignment().as_usize() }, 4);
    /// assert_eq!(const { TypeId::of::<[u8; 16]>().alignment().as_usize() }, 1);
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn alignment(self) -> Alignment {
        // SAFETY: we're getting an Align from the type system which is always a power of two
        // already. We don't expect that to ever change.
        unsafe { Alignment::new_unchecked(intrinsics::reflection::type_id_align_of(self)) }
    }

    /// 返回这个 `TypeId` 所表示类型的变体数量。
    ///
    /// 对于枚举，这是变体的个数；对于结构体和联合体，这一直是 1。
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// assert_eq!(const { TypeId::of::<Option<()>>().variants() }, 2);
    ///
    /// struct Unit;
    /// struct Point {
    ///     x: u32,
    ///     y: u32,
    /// }
    /// assert_eq!(const { TypeId::of::<Unit>().variants() }, 1);
    /// assert_eq!(const { TypeId::of::<Point>().variants() }, 1);
    /// assert_eq!(const { TypeId::of::<(f32, f32)>().variants() }, 1);
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn variants(self) -> usize {
        intrinsics::reflection::type_id_variants(self)
    }

    // FIXME(reflection): make the errors nicer. This is a wider problem,
    // TypeId::fields has nice errors in the docs but those are not the ones shown
    // by rustc.
    /// 返回一个类型，它代表这个 `TypeId` 所表示类型中给定序号位置上的变体。可以用它来
    /// 取得枚举变体的名字，或者检查它是否标了 non_exhaustive（非穷尽，表示将来还可能补充内容）。
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// enum Enum {
    ///     Unit,
    ///     Tuple(u32, u64),
    ///     #[non_exhaustive]
    ///     Struct { x: u32, y: u32, z: String },
    /// }
    /// assert_eq!(const { TypeId::of::<Enum>().variant(1).name() }, "Tuple");
    /// assert_eq!(const { TypeId::of::<Enum>().variant(2).name() }, "Struct");
    ///
    /// assert_eq!(const { TypeId::of::<Enum>().variant(1).non_exhaustive() }, false);
    /// assert_eq!(const { TypeId::of::<Enum>().variant(2).non_exhaustive() }, true);
    /// ```
    ///
    /// 变体序号（variant index）指的是某个变体在它的类型里按源码书写顺序排列的序号。
    ///
    /// 变体序号总是 `0..variant_count`，不管有没有定义自定义的判别值（discriminant，枚举变体背后对应的那个整数）。
    ///
    /// ```
    /// enum Enum {
    ///     Foo,  // variant index == 0
    ///     Bar,  // variant index == 1
    /// }
    /// ```
    ///
    /// 在表示结构体的 TypeId 上调用 variant，会被当作编译期错误。枚举的
    /// 索引越界时也是如此。
    ///
    /// ```compile_fail,E0080
    /// # #![feature(type_info)]
    /// # use std::any::TypeId;
    /// #
    /// # struct Point {
    /// #     x: u32,
    /// #     y: u32,
    /// # }
    /// # enum Enum {
    /// #     Unit,
    /// #     Tuple(u32, u64),
    /// #     Struct { x: u32, y: u32, z: String },
    /// # }
    /// const {
    ///     _ = TypeId::of::<Point>().variant(0); // error: cannot get the variant of a struct
    ///     _ = TypeId::of::<Enum>().variant(10); // error: indexing out of bounds: the len is 3 but the index is 10
    /// }
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn variant(self, variant_index: usize) -> VariantId {
        intrinsics::reflection::type_id_fields(self, variant_index);
        VariantId { base: self, variant: variant_index }
    }

    /// 返回这个 `TypeId` 所表示的类型在给定的 `variant_index` 处的字段数量。
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// assert_eq!(const { TypeId::of::<u32>().fields(0) }, 0);
    ///
    /// struct Point {
    ///     x: u32,
    ///     y: u32,
    /// }
    /// assert_eq!(const { TypeId::of::<Point>().fields(0) }, 2);
    ///
    /// enum Enum {
    ///     Unit,
    ///     Tuple(u32, u64),
    ///     Struct { x: u32, y: u32, z: String },
    /// }
    /// assert_eq!(const { TypeId::of::<Enum>().fields(0) }, 0);
    /// assert_eq!(const { TypeId::of::<Enum>().fields(1) }, 2);
    /// assert_eq!(const { TypeId::of::<Enum>().fields(2) }, 3);
    /// ```
    ///
    /// 变体序号（variant index）指的是某个变体在它的类型里按源码书写顺序排列的序号。
    ///
    /// 对于枚举，这些序号总是 `0..variant_count`，不管有没有定义自定义的判别值（discriminant，枚举变体背后对应的那个整数）。
    /// `struct`（结构体）、`tuples`（元组）和 `unions`（联合体）都被视为只有一个变体，其变体序号为零。
    ///
    /// ```
    /// enum Number {
    ///     Seven = 7, // variant index == 0
    ///     Six = 6,   // variant index == 1
    /// }
    /// ```
    ///
    /// 越界索引会被当作编译期错误。
    ///
    /// ```compile_fail,E0080
    /// # #![feature(type_info)]
    /// # use std::any::TypeId;
    /// #
    /// # struct Point {
    /// #     x: u32,
    /// #     y: u32,
    /// # }
    /// # enum Enum {
    /// #     Unit,
    /// #     Tuple(u32, u64),
    /// #     Struct { x: u32, y: u32, z: String },
    /// # }
    /// const {
    ///     _ = TypeId::of::<Point>().fields(10); // error: indexing out of bounds: the len is 2 but the index is 10
    ///     _ = TypeId::of::<Enum>().fields(10); // error: indexing out of bounds: the len is 3 but the index is 10
    /// }
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    // FIXME(type_info): Add enum variant pattern types and use them to represent individual variants
    // Then add a `variant` method to get a wrapper around such a pattern type (similar to the FRT
    // type we have) and add methods on that. It's the only way to really sensibly represent
    // things like `non_exhaustive` which can be applied to variants as well.
    pub fn fields(self, variant_index: usize) -> usize {
        intrinsics::reflection::type_id_fields(self, variant_index)
    }

    /// 返回一个类型，它代表这个 `TypeId` 所表示类型中给定序号位置上的字段。
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// struct Point {
    ///     x: u32,
    ///     y: u32,
    /// }
    /// assert_eq!(const { TypeId::of::<Point>().field(0, 0).type_id() }, TypeId::of::<u32>());
    /// assert_eq!(const { TypeId::of::<Point>().field(0, 1).type_id() }, TypeId::of::<u32>());
    ///
    /// enum Enum {
    ///     Unit,
    ///     Tuple(u32, u64),
    ///     Struct { x: u32, y: u32, z: String },
    /// }
    /// assert_eq!(const { TypeId::of::<Enum>().field(1, 0).type_id() }, TypeId::of::<u32>());
    /// assert_eq!(const { TypeId::of::<Enum>().field(2, 2).type_id() }, TypeId::of::<String>());
    /// ```
    ///
    /// 变体序号和字段序号，分别指的是某个变体在它的类型里按源码书写顺序排列的序号，
    /// 以及某个字段在它的变体里按源码书写顺序排列的序号。
    ///
    /// 对于枚举，变体序号总是 `0..variant_count`，不管有没有定义自定义的判别值。
    /// `struct`（结构体）、`tuples`（元组）和 `unions`（联合体）都被视为只有一个变体，其变体序号为零。
    ///
    /// 至于字段序号，对于 `repr(Rust)` 类型，它可能和内存布局（layout，数据在内存里的排列）顺序不一样；但对于 `repr(C)` 类型，两者是一致的。
    ///
    /// ```
    /// enum Enum {
    ///     Foo,  // variant index == 0
    ///     Bar { // variant index == 1
    ///         a: (), // field index == 0 in `Bar`
    ///         b: (), // field index == 1 in `Bar`
    ///     }
    /// }
    /// ```
    ///
    /// 越界索引会被当作编译期错误。
    ///
    /// ```compile_fail,E0080
    /// # #![feature(type_info)]
    /// # use std::any::TypeId;
    /// #
    /// # struct Point {
    /// #     x: u32,
    /// #     y: u32,
    /// # }
    /// # enum Enum {
    /// #     Unit,
    /// #     Tuple(u32, u64),
    /// #     Struct { x: u32, y: u32, z: String },
    /// # }
    /// const {
    ///     _ = TypeId::of::<Point>().field(0, 10); // error: indexing out of bounds: the len is 2 but the index is 10
    ///     _ = TypeId::of::<Enum>().field(2, 10); // error: indexing out of bounds: the len is 3 but the index is 10
    /// }
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn field(self, variant_index: usize, field_index: usize) -> FieldId {
        FieldId {
            frt_type_id: intrinsics::reflection::type_id_field_representing(
                self,
                variant_index,
                field_index,
            ),
        }
    }

    /// 给定一个 `TypeId`，如果它表示的是有名字的项，比如
    /// 结构体、枚举或 trait，就返回一个非空字符串；否则返回空字符串。
    /// ```
    /// #![feature(type_info)]
    /// # use std::any::TypeId;
    ///
    /// struct Kitty;
    /// enum Color {}
    /// trait Cute {}
    ///
    /// assert_eq!(const { TypeId::of::<Kitty>().name() },"Kitty");
    /// assert_eq!(const { TypeId::of::<Vec<Kitty>>().name() },"Vec");
    /// assert_eq!(const { TypeId::of::<Color>().name() }, "Color");
    /// assert_eq!(const { TypeId::of::<dyn Cute>().name() }, "Cute");
    ///
    /// assert_eq!(const { TypeId::of::<()>().name() }, "");
    /// assert_eq!(const { TypeId::of::<fn(u8)>().name() }, "");
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn name(self) -> &'static str {
        intrinsics::reflection::type_id_name(self)
    }

    /// 返回某个类型有没有标 `#[non_exhaustive]`（非穷尽，表示将来还可能补充内容）。
    /// 对 ADT（algebraic data type，代数数据类型，也就是结构体、枚举和联合体）以外的所有类型，都返回 `false`。
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn non_exhaustive(self) -> bool {
        intrinsics::reflection::type_id_non_exhaustive(self)
    }

    /// 返回这个类型的泛型参数列表。
    /// 对于所有没有泛型的类型，返回空切片。
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn generics(self) -> &'static [Generic] {
        intrinsics::reflection::type_id_generics(self)
    }

    /// 给定一个表示指针的 `TypeId`，这个方法返回一个 `TypeId`，
    /// 它表示该指针所指向的类型。在其他东西上调用时，返回
    /// None。
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// assert_eq!(
    ///     const { TypeId::of::<&i32>().points_to() },
    ///     const { Some(TypeId::of::<i32>()) },
    /// );
    ///
    /// assert_eq!(
    ///     const { TypeId::of::<*const i32>().points_to() },
    ///     const { Some(TypeId::of::<i32>()) },
    /// );
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn points_to(self) -> Option<TypeId> {
        intrinsics::reflection::type_id_points_to(self)
    }

    /// 给定一个表示指针的 `TypeId`，返回该指针是否可变。
    /// 在其他东西上调用时，返回 `false`。
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// assert!(const { TypeId::of::<&mut i32>().points_mutably() });
    /// assert!(const { !TypeId::of::<&i32>().points_mutably() });
    ///
    /// assert!(!const { TypeId::of::<*const i32>().points_mutably() });
    /// assert!(const { TypeId::of::<*mut i32>().points_mutably() });
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn points_mutably(self) -> bool {
        intrinsics::reflection::type_id_points_mutably(self)
    }

    /// 给定一个表示函数指针的 `TypeId`，返回一个
    /// [`FnPtr`]。在别的东西上调用时，返回 `None`。
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    /// use std::mem::type_info::{Abi, FnPtr};
    ///
    /// const F: FnPtr = TypeId::of::<fn(u8, u16) -> usize>()
    ///     .function_ptr()
    ///     .expect("TypeId of a function ptr");
    ///
    /// assert!(F.inputs() == [TypeId::of::<u8>(), TypeId::of::<u16>()]);
    /// assert!(F.output() == TypeId::of::<usize>());
    /// assert!(F.abi() == Abi::default());
    /// ```
    /// ```
    /// #![feature(type_info)]
    /// # use std::any::TypeId;
    /// # use std::mem::type_info::{Abi, FnPtr};
    /// #
    /// const F: FnPtr = TypeId::of::<unsafe fn()>()
    ///     .function_ptr()
    ///     .expect("TypeId of a function ptr");
    ///
    /// assert!(F.inputs() == []);
    /// assert!(F.output() == TypeId::of::<()>());
    /// assert!(F.abi() == Abi::default());
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn function_ptr(self) -> Option<FnPtr> {
        intrinsics::reflection::type_id_function_ptr(self)
    }

    /// 给定一个 `TypeId`，如果它表示结构体、枚举或联合体，就返回一个属性列表。
    /// 只返回标为 `reflect` 的工具的属性，其他属性都不返回。
    /// 这些属性用字符串表示。
    ///
    /// ```
    /// #![feature(type_info)]
    /// #![feature(register_tool)]
    /// #![register_tool(foo(reflect))]
    /// # use std::any::TypeId;
    ///
    /// #[foo::a(1, false)]
    /// #[foo::bar=123]
    /// struct A;
    ///
    /// assert_eq!(const { TypeId::of::<A>().reflected_attrs() }, ["#[foo::a(1, false)]", "#[foo::bar = 123]"]);
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn reflected_attrs(self) -> &'static [&'static str] {
        intrinsics::reflection::type_id_reflected_attrs(self)
    }

    /// 给定一个表示结构体、枚举或联合体的 `TypeId`，返回原始的文档属性。
    /// ```
    /// #![feature(type_info)]
    /// # use std::any::TypeId;
    ///
    /// #[doc = "first"]
    /// /** second
    /// *  third
    /// */
    /// struct A;
    ///
    /// assert_eq!(const { TypeId::of::<A>().docs() }, ["first", " second\n*  third\n"]);
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn docs(self) -> &'static [&'static str] {
        intrinsics::reflection::type_id_docs(self)
    }

    /// 返回一个 `P` 类型的函数指针，它指向 `TypeId` 所表示的函数项类型（function item type，把函数本身当作一个值时，这个值所属的类型）。以下情况会返回 `None`：`TypeId`
    /// 表示的不是函数项，或者 `P` 和这个函数的指针类型不匹配。
    ///
    /// 注意：目前不支持查询带有早绑定（early bound）变量的函数指针，这种情况会返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(type_info)]
    /// # use std::any::TypeId;
    ///
    /// struct Bar;
    /// impl Bar {
    ///     fn add_one(x: i32) -> i32 { x + 1 }
    /// }
    ///
    /// let ptr = const {
    ///     let fn_ty = TypeId::of::<Bar>().get_impl_fn_ty("add_one").unwrap();
    ///     fn_ty.fn_def_to_fn_ptr::<fn(i32) -> i32>().unwrap()
    /// };
    /// assert_eq!(ptr(41), 42);
    /// ```
    ///
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn fn_def_to_fn_ptr<P>(self) -> Option<P> {
        intrinsics::reflection::type_id_fn_def_to_fn_ptr::<P>(self)
    }

    /// 返回一个指向 `TypeId` 所表示的函数类型的 `NonNull<Code>`。如果 `TypeId` 不是函数项，则返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(type_info)]
    /// #![feature(fn_static)]
    /// # use std::any::TypeId;
    /// # use std::ops::{Code, FnPtr};
    /// # use std::ptr::NonNull;
    ///
    /// struct Bar;
    /// impl Bar {
    ///     fn add_one(x: i32) -> i32 {
    ///         x + 1
    ///     }
    /// }
    ///
    /// let add_one_ptr: NonNull<Code> = const {
    ///     let fn_ty = TypeId::of::<Bar>().get_impl_fn_ty("add_one").unwrap();
    ///     fn_ty.fn_def_to_code().unwrap()
    /// };
    ///
    /// type AddOneFn = fn(i32) -> i32;
    ///
    /// let add_one = unsafe { <fn(i32) -> i32>::from_ptr(add_one_ptr) };
    /// assert!(add_one(66) == 67);
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn fn_def_to_code(self) -> Option<NonNull<Code>> {
        intrinsics::reflection::type_id_fn_def_to_code(self)
    }

    /// 返回一个 `TypeId`，它表示某个非泛型函数项的类型；这个函数是名为 `name` 的固有函数（inherently associated function，直接定义在类型自己的 impl 块里、而不是来自 trait 的函数），位于
    /// `TypeId` 所表示的结构体、枚举或联合体上。如果没有这样的固有函数，或者 `self` 表示的不是结构体、枚举或联合体，则返回 `None`。
    ///
    /// 注意：目前不支持查询声明在带生命周期泛型的 `impl` 块里的这种函数项，这种情况会返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(type_info, const_cmp, const_trait_impl)]
    /// # use std::any::TypeId;
    /// # const fn type_id_of_val<T: 'static>(_: &T) -> TypeId { TypeId::of::<T>() }
    ///
    /// struct Bar;
    /// impl Bar {
    ///     fn one() -> i32 { 1 }
    /// }
    ///
    /// const {
    ///     let fn_ty = TypeId::of::<Bar>().get_impl_fn_ty("one").unwrap();
    ///     assert!(fn_ty == type_id_of_val(&Bar::one));
    /// };
    /// ```
    ///
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn get_impl_fn_ty(self, name: &'static str) -> Option<Self> {
        intrinsics::reflection::type_id_get_impl_fn_ty(self, name)
    }

    /// 返回某个 `TypeId`，以及指向某个常量值的原始数据指针；这个常量是名为 `name` 的固有常量（inherently associated constant，直接定义在类型自己的 impl 块里、而不是来自 trait 的常量），位于
    /// `TypeId` 所表示的结构体、枚举或联合体上。如果没有这样的固有常量，或者 `self` 表示的不是结构体、枚举或联合体，则返回 `None`。
    ///
    /// 返回的 `*const ()` 指针指向这个常量的值，可以把它转换成 `TypeId` 所表示的那个类型。
    ///
    /// 注意：目前不支持查询声明在带生命周期泛型的 `impl` 块里的这种常量项，这种情况会返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(type_info, const_cmp, const_trait_impl)]
    /// # use std::any::TypeId;
    ///
    /// struct Bar;
    /// impl Bar {
    ///     const ANSWER: i32 = 42;
    /// }
    ///
    /// const {
    ///     let (ty, ptr) = TypeId::of::<Bar>().get_impl_const("ANSWER").unwrap();
    ///     assert!(ty == TypeId::of::<i32>());
    ///     assert!(unsafe { *(ptr as *const i32) } == 42);
    /// };
    /// ```
    ///
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn get_impl_const(self, name: &'static str) -> Option<(Self, *const ())> {
        intrinsics::reflection::type_id_get_impl_const(self, name)
    }

    /// 在一个表示某个枚举 `T` 的 `TypeId` 上调用时，返回一个函数指针，
    /// 可以用它取得 `T` 的某个实例在运行时的 `VariantId`。
    ///
    /// 如果传入的 `TypeId` 表示的不是枚举，返回的
    /// 函数仍然可以被调用。这时它的返回值和
    /// [`TypeId::variant(0)`](TypeId::variant) 的返回值相同。
    ///
    /// 我们建议你检查一下，从返回的函数那里得到的 [`VariantId`] 对应的是不是
    /// 你期望的那个类型，办法是检查它的 `TypeId`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 虽然调用这个函数本身是完全安全的，但返回的函数指针
    /// 只能接收能转成 `T` 引用（借用这个值的访问方式）的指针（存着内存地址的值）。
    /// 转换有哪些要求？请参阅[将指针转成引用](https://doc.rust-lang.org/stable/std/ptr/index.html#pointer-to-reference-conversion)
    ///
    /// 给返回的函数传入别的值，会导致未定义行为（Rust 不保证程序会怎样运行）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// # #![feature(const_trait_impl)]
    /// # #![feature(const_heap)]
    /// # #![feature(type_info)]
    /// use std::any::TypeId;
    /// enum Kitty {
    ///     Sleepy,
    ///     Playful,
    ///     Cuddly,
    /// }

    /// let names = const {
    ///     let type_id = TypeId::of::<Kitty>();
    ///     let mut names = Vec::new();

    ///     while names.len() < type_id.variants() {
    ///         let variant_id = type_id.variant(names.len());
    ///         names.push((variant_id, variant_id.name()));
    ///     }
    ///     names.const_make_global()
    /// };
    /// let variant_getter = const { TypeId::of::<Kitty>().variant_getter() };

    /// let kitty = Kitty::Playful;
    /// // Normally when using the getter you are manually offsetting pointers and you have no type.
    /// // We'll pretend here for brevity.
    /// let kitty_ptr = &kitty as *const Kitty;
    /// let kitty_ptr = kitty_ptr.cast::<()>();

    /// let variant_id = unsafe { variant_getter(kitty_ptr) };
    /// debug_assert_eq!(variant_id.type_id(), const { TypeId::of::<Kitty>() });
    ///
    /// let kitty_is_feeling = names
    ///     .iter()
    ///     .find(|(id, _)| *id == variant_id)
    ///     .map(|(_, variant_name)| *variant_name)
    ///     .expect("We have a list of steps for each VariantId")
    ///     .to_lowercase();

    /// assert_eq!(kitty_is_feeling, "playful");
    /// ```
    ///
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn variant_getter(self) -> unsafe fn(*const ()) -> VariantId {
        intrinsics::reflection::type_id_variant_getter(self)
    }
}

/// 变体的类型 ID（用来标识它的编号）。它代表枚举（可选值有多种形式的类型）的一个变体（其中一种形式）。
#[derive(Copy, PartialOrd, Ord, Hash)]
#[derive_const(Clone, PartialEq, Eq)]
#[unstable(feature = "type_info", issue = "146922")]
#[lang = "VariantId"]
pub struct VariantId {
    base: TypeId,
    variant: usize,
}

#[unstable(feature = "type_info", issue = "146922")]
impl fmt::Debug for VariantId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Variant({:#034x}-{})", self.base.as_u128(), self.variant)
    }
}

impl VariantId {
    /// 返回变体的名字。
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// enum Enum {
    ///     Unit,
    ///     Tuple(bool),
    ///     Struct { a: bool },
    /// }
    /// assert_eq!(
    ///     const { TypeId::of::<Enum>().variant(1).name() },
    ///     "Tuple",
    /// );
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn name(self) -> &'static str {
        intrinsics::reflection::type_id_variant_name(self.base, self.variant)
    }

    /// 给定 `VariantId`，返回原始的文档属性（源码中用来附加文档信息的标记）。
    /// ```
    /// #![feature(type_info)]
    /// # use std::any::TypeId;
    ///
    /// enum A {
    ///     #[doc = "first"]
    ///     /** second
    ///      * third*/
    ///     B,
    ///     C,
    /// }
    ///
    /// assert_eq!(const { TypeId::of::<A>().variant(0).docs() }, ["first", " second\n     * third"]);
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn docs(self) -> &'static [&'static str] {
        intrinsics::reflection::type_id_variant_docs(self.base, self.variant)
    }

    /// 返回这个变体是否有 `#[non_exhaustive]` 标记（表示将来还可能补充内容）。
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn non_exhaustive(self) -> bool {
        intrinsics::reflection::type_id_variant_non_exhaustive(self.base, self.variant)
    }

    /// 给定 `VariantId`，返回属性列表。
    /// 只返回标为 `reflect` 的工具的属性。其他属性都不返回。
    /// 这些属性用字符串表示。
    ///
    /// ```
    /// #![feature(type_info)]
    /// #![feature(register_tool)]
    /// #![register_tool(foo(reflect))]
    /// # use std::any::TypeId;
    ///
    /// enum A {
    ///     #[foo::a(1, false)]
    ///     #[foo::bar=123]
    ///     VarA,
    ///     VarB,
    /// }
    ///
    /// assert_eq!(const { TypeId::of::<A>().variant(0).reflected_attrs() }, &["#[foo::a(1, false)]", "#[foo::bar = 123]"]);
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn reflected_attrs(self) -> &'static [&'static str] {
        intrinsics::reflection::type_id_variant_reflected_attrs(self.base, self.variant)
    }

    /// 返回 `VariantId` 所属类型的 [`TypeId`]。
    ///
    /// # <a id="example"></a>示例
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// enum Enum {
    ///     Unit,
    ///     Tuple(bool),
    ///     Struct { a: bool },
    /// }
    /// let variant = const { TypeId::of::<Enum>().variant(1) };
    /// assert_eq!(
    ///     variant.type_id(),
    ///     const { TypeId::of::<Enum>() }
    /// );
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    pub const fn type_id(&self) -> TypeId {
        self.base
    }
}

/// 字段的类型 ID。它代表结构体（把若干字段放在一起的类型）、元组（按顺序放在一起的一组值）或枚举变体中的一个字段（组成它的一项）。
#[derive(Copy, PartialOrd, Ord, Hash)]
#[derive_const(Clone, PartialEq, Eq)]
#[unstable(feature = "type_info", issue = "146922")]
pub struct FieldId {
    frt_type_id: TypeId,
}

#[unstable(feature = "type_info", issue = "146922")]
impl fmt::Debug for FieldId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FieldId({:#034x})", self.frt_type_id.as_u128())
    }
}

impl FieldId {
    /// 返回字段实际类型的 `TypeId`。
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// struct Point {
    ///     x: u32,
    ///     y: u32,
    /// }
    /// assert_eq!(
    ///     const { TypeId::of::<Point>().field(0, 0).type_id() },
    ///     TypeId::of::<u32>()
    /// );
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn type_id(self) -> TypeId {
        intrinsics::reflection::type_id_field_representing_outer_type_id(self.frt_type_id)
    }

    /// 返回字段的名字。
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// struct Point {
    ///     x: u32,
    ///     y: u32,
    /// }
    /// assert_eq!(
    ///     const { TypeId::of::<Point>().field(0, 0).name() },
    ///     "x",
    /// );
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn name(self) -> &'static str {
        intrinsics::reflection::type_id_name(self.frt_type_id)
    }

    /// 给定 `FieldId`，返回原始的文档属性。
    /// ```
    /// #![feature(type_info)]
    /// # use std::any::TypeId;
    ///
    /// struct A {
    ///     #[doc = "first"]
    ///     /// second
    ///     first: u8,
    /// }
    ///
    /// assert_eq!(const { TypeId::of::<A>().field(0, 0).docs() }, ["first", " second"]);
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn docs(self) -> &'static [&'static str] {
        intrinsics::reflection::type_id_docs(self.frt_type_id)
    }

    /// 返回字段相对于所属类型起始位置的偏移量（相隔的距离）。
    ///
    /// ```
    /// #![feature(type_info)]
    /// use std::any::TypeId;
    ///
    /// #[repr(C)]
    /// struct Point {
    ///     x: u32,
    ///     y: u32,
    /// }
    /// assert_eq!(
    ///     const { TypeId::of::<Point>().field(0, 1).offset() },
    ///     4,
    /// );
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn offset(self) -> usize {
        intrinsics::reflection::type_id_field_representing_field_offset(self.frt_type_id)
    }

    /// 给定 `FieldId`，返回属性列表。
    /// 只返回标为 `reflect` 的工具的属性。其他属性都不返回。
    /// 这些属性用字符串表示。
    ///
    /// ```
    /// #![feature(type_info)]
    /// #![feature(register_tool)]
    /// #![register_tool(foo(reflect))]
    /// # use std::any::TypeId;
    ///
    /// struct A {
    ///     #[foo::a(1, false)]
    ///     #[foo::bar=123]
    ///     first: u8,
    /// }
    ///
    /// assert_eq!(const { TypeId::of::<A>().field(0, 0).reflected_attrs() }, &["#[foo::a(1, false)]", "#[foo::bar = 123]"]);
    /// ```
    #[unstable(feature = "type_info", issue = "146922")]
    #[rustc_const_unstable(feature = "type_info", issue = "146922")]
    #[rustc_comptime]
    pub fn reflected_attrs(self) -> &'static [&'static str] {
        intrinsics::reflection::type_id_reflected_attrs(self.frt_type_id)
    }
}
