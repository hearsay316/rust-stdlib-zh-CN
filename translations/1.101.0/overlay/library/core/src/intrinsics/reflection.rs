//! 用于编译时反射（reflection）的内在函数（intrinsic，由编译器直接实现的函数）
//!
//! 这里都是对 [`TypeId`](core::any::TypeId) 进行操作的方法，而它是
//! 所有编译时反射的入口。

use crate::marker::DiscriminantKind;
use crate::mem::type_info::VariantId;
use crate::ptr;

/// 得到一个在全局范围内唯一对应于指定类型的标识符（identifier，用来认出东西的值）。这个
/// 函数对同一个类型总是返回同一个值，不管它是在
/// 哪个 crate（单独编译的一个代码包）里被调用。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，它只能在编译时调用，
/// 因为后端（编译器里负责生成机器码的部分）没有为它提供实现。唯一的调用者（也就是它
/// 稳定后的对应函数）把这个intrinsic的调用包在一个 `const` 块里，这样
/// 后端只会看到一个已经算出结果的常量。
///
/// 这个intrinsic的稳定版本是 [`core::any::TypeId::of`]。
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id<T: ?Sized>() -> crate::any::TypeId;

/// 计算一个具体类型（concrete type，已经完全确定的类型）的类型信息。
/// 它只能在编译时调用，因为后端（编译器里负责生成机器码的部分）并没有
/// 实现它。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_type_of(_id: crate::any::TypeId) -> crate::mem::type_info::TypeKind;

/// 在编译时检查两个 [`crate::any::TypeId`] 实例是否表示
/// 同一个类型。之所以需要它，是因为在常量求值（const-eval，在编译时直接算出值的阶段）时，真正用来区分类型的
/// 数据是不透明的（opaque，看不到里面的内容），没法直接查看。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）的稳定版本，是为 [`core::any::TypeId`] 实现的 [PartialEq]。
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_do_not_const_check]
pub const fn type_id_eq(a: crate::any::TypeId, b: crate::any::TypeId) -> bool {
    // SAFETY: we know `TypeId` is 16 bytes of initialized data.
    // This is runtime-only code so we do not have to worry about provenance.
    unsafe { crate::mem::transmute::<_, u128>(a) == crate::mem::transmute::<_, u128>(b) }
}

#[rustc_intrinsic]
#[rustc_comptime]
/// 检查由某个 `TypeId` 所表示的类型，是否实现了另一个 `TypeId` 所表示的 trait。
/// 它只能在编译时调用，因为后端（编译器里负责生成机器码的部分）并没有
/// 实现它。如果这个类型实现了该 trait，就会返回它的 dyn 元数据（dyn metadata，附在指针上、用来说明所指向的 trait 对象的额外信息），以便访问虚表（vtable，一种记录类型大小、对齐方式等信息的表）。
pub fn type_id_vtable(
    _id: crate::any::TypeId,
    _trait: crate::any::TypeId,
) -> Option<ptr::DynMetadata<*const ()>>;

/// 得到一个静态字符串切片（程序运行期间一直有效的一段文字），里面是某个类型的名字。
///
/// 注意，和大多数内在函数（intrinsic，由编译器直接实现的函数）不同，它只能在编译时调用，
/// 因为后端（编译器里负责生成机器码的部分）没有为它提供实现。唯一的调用者（也就是它
/// 稳定后的对应函数）把这个intrinsic的调用包在一个 `const` 块里，这样
/// 后端只会看到一个已经算出结果的常量。
///
/// 这个intrinsic的稳定版本是 [`core::any::type_name`]。
#[rustc_nounwind]
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_name<T: ?Sized>() -> &'static str;

/// 返回这个 `TypeId` 所表示的类型是不是有符号整数。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）有一个更便于使用的版本，即 [`core::any::TypeId::is_signed`]。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_is_signed(_id: crate::any::TypeId) -> bool;

/// 得到这个 `TypeId` 所表示的数组的长度。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）有一个更便于使用的版本，即 [`core::any::TypeId::array_len`]。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_array_len(_id: crate::any::TypeId) -> usize;

/// 得到这个 `TypeId` 所表示的数组或切片中每个元素的类型。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）有一个更便于使用的版本，即 [`core::any::TypeId::element_ty`]。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_element_ty(_id: crate::any::TypeId) -> Option<crate::any::TypeId>;

/// 得到这个 `TypeId` 所表示的类型的大小。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）有一个更便于使用的版本，即 [`core::any::TypeId::size`]。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_size_of(_id: crate::any::TypeId) -> Option<usize>;

/// 得到这个 `TypeId` 所表示的类型的对齐值。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）有一个更便于使用的版本，即 [`core::any::TypeId::alignment`]。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_align_of(_id: crate::any::TypeId) -> usize;

/// 得到这个 `TypeId` 所表示的类型的变体个数。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）有一个更便于使用的版本，即 [`core::any::TypeId::variants`]。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_variants(_id: crate::any::TypeId) -> usize;

/// 得到由基准 `TypeId` 和 variant_idx（变体序号）共同表示的那个变体的名字。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）有一个更便于使用的版本，即 [`core::mem::type_info::VariantId::name`]。
///
/// [`TypeId`]: crate::any::TypeId
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_variant_name(_base: crate::any::TypeId, _variant_index: usize) -> &'static str;

/// 返回作用在某个变体上的反射（reflection）属性，这个变体由基准 `TypeId` 和 variant_idx（变体序号）共同表示。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）有一个更便于使用的版本，即 [`core::mem::type_info::VariantId::reflected_attrs`]。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_variant_reflected_attrs(
    _base: crate::any::TypeId,
    _variant_index: usize,
) -> &'static [&'static str];

/// 取得由基准 `TypeId`（即包含该变体的类型）和 variant_idx 共同确定的变体（variant，枚举的某一种取值）的原始文档属性。
///
/// 这个内在函数（intrinsic，由编译器直接实现的函数）更好用的版本是 [`core::mem::type_info::VariantId::docs`]。
///
/// [`TypeId`]: crate::any::TypeId
#[rustc_intrinsic]
#[unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_comptime]
pub fn type_id_variant_docs(
    _base: crate::any::TypeId,
    _variant_index: usize,
) -> &'static [&'static str];

/// 如果由基准 `TypeId` 和 variant_idx 共同确定的变体是非穷尽的（non-exhaustive，
/// 即它的写法以后还可能扩充），就返回 true。
///
/// 这个intrinsic更好用的版本是
/// [`core::mem::type_info::VariantId::non_exhaustive`]。
///
/// [`TypeId`]: crate::any::TypeId
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_variant_non_exhaustive(base: crate::any::TypeId, variant: usize) -> bool;

/// 取得这个 `TypeId` 所表示的类型里，`variant_index` 指定的那个变体有几个字段。
///
/// 这个intrinsic更好用的版本是 [`core::any::TypeId::fields`]。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_fields(_id: crate::any::TypeId, _variant_index: usize) -> usize;

/// 如果传入的 `TypeId` 表示的是一个有名字的项（item，比如结构体、枚举
/// 或 trait），就返回一个非空字符串；否则返回空字符串。
///
/// 这个intrinsic更好用的版本是 [`core::any::TypeId::name`]。
#[rustc_intrinsic]
#[unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_comptime]
pub fn type_id_name(_type_id: crate::any::TypeId) -> &'static str;

/// 检查这个类型是不是非穷尽的（non-exhaustive，意思是以后还可能增加新的变体或字段）。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_non_exhaustive(_id: crate::any::TypeId) -> bool;

/// 返回这个类型上的泛型参数（generic args）列表。
/// 只有对 ADT（代数数据类型，指结构体、枚举、联合体这类类型）、闭包等才有意义。其他类型都返回空切片。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_generics(_id: crate::any::TypeId) -> &'static [crate::mem::type_info::Generic];

/// 取得这个 `TypeId` 所表示的类型中，给定下标（index）处那个字段的 [`FieldRepresentingType`] 的 `TypeId`。
///
/// 这个intrinsic更好用的版本是 [`core::any::TypeId::field`]。
///
/// [`FieldRepresentingType`]: crate::field::FieldRepresentingType
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_field_representing(
    _id: crate::any::TypeId,
    _variant_index: usize,
    _field_index: usize,
) -> crate::any::TypeId;

/// 取得 [`FieldRepresentingType`] 的 `TypeId` 所代表的那个字段的实际 `TypeId`。
///
/// 这个intrinsic更好用的版本是 [`core::mem::type_info::FieldId::type_id`]。
///
/// [`FieldRepresentingType`]: crate::field::FieldRepresentingType
#[rustc_intrinsic]
#[unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_comptime]
pub fn type_id_field_representing_outer_type_id(
    _frt_type_id: crate::any::TypeId,
) -> crate::any::TypeId;

/// 取得由 [`FieldRepresentingType`] 的 `TypeId` 所代表的字段的名称。
///
/// 这个intrinsic更好用的版本是 [`core::mem::type_info::FieldId::name`]。
///
/// [`FieldRepresentingType`]: crate::field::FieldRepresentingType
#[rustc_intrinsic]
#[unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_comptime]
pub fn type_id_field_representing_field_offset(_frt_type_id: crate::any::TypeId) -> usize;

/// 给定一个表示指针的 `TypeId`，这个函数会返回该指针所指向类型的 `TypeId`。
/// 如果对其他类型调用，则返回 None。
///
/// 这个intrinsic更好用的版本是 [`core::any::TypeId::points_to`]。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_points_to(_id: crate::any::TypeId) -> Option<crate::any::TypeId>;

/// 给定一个表示指针的 `TypeId`，返回该指针是否可变。
/// 如果对其他情况调用，则返回 `false`。
///
/// 这个intrinsic更好用的版本是 [`core::any::TypeId::points_mutably`]。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_points_mutably(_id: crate::any::TypeId) -> bool;

/// 给定一个表示动态 trait 类型（dyn trait）的 `TypeId`，会返回一个 [`core::mem::type_info::DynTrait`]。如果对别的类型调用，
/// 则返回 `None`。
///
/// 这个intrinsic更好用的版本是 [`core::any::TypeId::dyn_trait`]。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_dyn_trait(_type_id: crate::any::TypeId) -> Option<crate::mem::type_info::DynTrait>;

/// 给定一个表示函数指针的 `TypeId`，会返回一个 [`core::mem::type_info::FnPtr`]。
/// 如果对别的类型调用，则返回 `None`。
///
/// 这个intrinsic更好用的版本是 [`core::any::TypeId::function_ptr`]。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_function_ptr(_type_id: crate::any::TypeId) -> Option<crate::mem::type_info::FnPtr>;

/// 给定一个表示结构体、枚举或联合体（union）的 `TypeId`，或者一个 `FieldId`，返回它的反射属性（reflection attributes，写在代码上、供反射功能读取的标记）。
///
/// 这个intrinsic更好用的版本是 [`core::any::TypeId::reflected_attrs`]。
#[rustc_intrinsic]
#[rustc_comptime]
pub fn type_id_reflected_attrs(_type_id: crate::any::TypeId) -> &'static [&'static str];

/// 给定一个表示结构体、枚举或联合体的 `TypeId`，或者一个 `FieldId`，返回它的原始文档属性（也就是未经处理的文档注释标记）。
///
/// 这个intrinsic更好用的版本是 [`core::any::TypeId::docs`]。
#[rustc_intrinsic]
#[unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_comptime]
pub fn type_id_docs(_type_id: crate::any::TypeId) -> &'static [&'static str];

/// 返回一个类型为 `P` 的函数指针，它指向 `TypeId` 所表示的函数项类型（function item type，直接写函数名时得到的那个值的类型）。在下面这种情况会返回 `None`：`TypeId` 表示的不是函数项，
/// 或者 `P` 与这个函数的指针类型不匹配。
///
/// 这个intrinsic更好用的版本是 [`core::any::TypeId::fn_def_to_fn_ptr`]。
#[rustc_intrinsic]
#[unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_comptime]
pub fn type_id_fn_def_to_fn_ptr<P>(_type_id: crate::any::TypeId) -> Option<P>;

/// 返回一个指向 `TypeId` 所表示的函数类型的 `NonNull<Code>`。如果 `TypeId` 表示的不是函数项，则返回 `None`。
#[rustc_intrinsic]
#[unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_comptime]
pub fn type_id_fn_def_to_code(
    _type_id: crate::any::TypeId,
) -> Option<crate::ptr::NonNull<crate::ops::Code>>;

/// 返回一个 `TypeId`，它表示一个函数项类型，这个函数项类型属于 `name` 所指定的那个固有关联函数（inherent associated function，直接定义在类型自己身上的函数），而且这个函数不是泛型的。这个函数定义在一个结构体、枚举或联合体上，而这个类型由
/// `TypeId` 表示。如果不存在这样的固有函数，或者 `self` 表示的不是结构体、枚举或联合体，则返回 `None`。
///
/// 这个intrinsic更好用的版本是 [`core::any::TypeId::get_impl_fn_ty`]。
#[rustc_intrinsic]
#[unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_comptime]
pub fn type_id_get_impl_fn_ty(
    _type_id: crate::any::TypeId,
    _name: &'static str,
) -> Option<crate::any::TypeId>;

/// 返回一个 `TypeId` 和一个指向常量值的原始数据指针（raw data pointer）。这个常量是 `name` 所指定的固有关联常量（直接定义在类型自己身上的常量），它定义在一个结构体、枚举或联合体上，而这个类型由
/// `TypeId` 表示。如果不存在这样的固有常量，或者 `self` 表示的不是结构体、枚举或联合体，则返回 `None`。
///
/// 这个intrinsic更好用的版本是 [`core::any::TypeId::get_impl_const`]。
#[rustc_intrinsic]
#[unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_comptime]
pub fn type_id_get_impl_const(
    _type_id: crate::any::TypeId,
    _name: &'static str,
) -> Option<(crate::any::TypeId, *const ())>;

/// 返回一个函数指针，用来在运行时取得枚举的 `VariantId`（用来标识变体）。
///
/// # <a id="safety"></a>安全要求
/// 请看 [`core::any::TypeId::variant_getter`]。
///
/// # <a id="note"></a>注意
/// 这个intrinsic更好用的版本是 [`core::any::TypeId::variant_getter`]
#[rustc_intrinsic]
#[unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_comptime]
pub fn type_id_variant_getter(_type_id: crate::any::TypeId) -> unsafe fn(*const ()) -> VariantId;

/// **请不要直接使用这个intrinsic。**
///
/// 它返回一张查找表（lookup table），用来在 VariantId 和 Discriminant（判别值，即枚举里用来区分不同变体的那个值）之间互相转换。这个表会在内部被
/// [`variant_getter`](core::any::TypeId::variant_getter) 使用。
///
/// 如果想在运行时取得枚举的 `VariantId`，更好用的办法是使用
/// [`core::any::TypeId::variant_getter`] 返回的那个函数指针。
#[rustc_intrinsic]
#[unstable(feature = "core_intrinsics", issue = "none")]
#[rustc_comptime]
pub fn type_id_variant_lookup_table<T>() -> &'static [<T as DiscriminantKind>::Discriminant];
