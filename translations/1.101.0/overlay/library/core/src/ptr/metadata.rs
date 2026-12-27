#![unstable(feature = "ptr_metadata", issue = "81513")]

use crate::clone::TrivialClone;
use crate::fmt;
use crate::hash::{Hash, Hasher};
use crate::intrinsics::{aggregate_raw_ptr, ptr_metadata};
use crate::marker::{Freeze, PointeeSized};
use crate::ptr::NonNull;

/// 提供任何被指向类型的指针元数据类型。
///
/// # <a id="pointer-metadata"></a>指针元数据
///
/// Rust 中的裸指针类型和引用类型可以被看成由两部分组成：
/// 一个包含值的内存地址的数据指针，以及一些元数据。
///
/// 对于静态确定大小的类型（实现了 `Sized` trait 的类型）
/// 以及 `extern` 类型，
/// 指针被称为“瘦”的：元数据是零大小的，它的类型是 `()`。
///
/// 指向[动态大小类型][dst]的指针被称为“宽”的或“胖”的，
/// 它们有非零大小的元数据：
///
/// * 对于最后一个字段是 DST 的结构体，元数据是最后一个字段的元数据
/// * 对于 `str` 类型，元数据是以 `usize` 表示的字节长度
/// * 对于像 `[T]` 这样的切片类型，元数据是以 `usize` 表示的元素个数
/// * 对于像 `dyn SomeTrait` 这样的 trait 对象，元数据是 [`DynMetadata<Self>`][DynMetadata]
///   （例如 `DynMetadata<dyn SomeTrait>`）
///
/// 将来，Rust 语言可能会增加新的类型种类，
/// 它们有不同的指针元数据。
///
/// [dst]: https://doc.rust-lang.org/nomicon/exotic-sizes.html#dynamically-sized-types-dsts
///
///
/// # <a id="the-pointee-trait"></a>`Pointee` trait
///
/// 这个 trait 的要点是它的 `Metadata` 关联类型，
/// 如上所述，它是 `()`、`usize` 或 `DynMetadata<_>`。
/// 它会为每个类型自动实现。
/// 在泛型上下文中可以假定它已实现，即使没有对应的约束。
///
///
/// # <a id="usage"></a>用法
///
/// 裸指针可以分解为数据指针部分和元数据部分，
/// 用的是它们的 [`to_raw_parts`] 方法。
///
/// 或者，可以只用 [`metadata`] 函数提取元数据。
/// 可以把一个引用传给 [`metadata`]，它会被隐式强制转换。
///
/// 一个（可能是宽的）指针可以从它的数据指针和元数据
/// 用 [`from_raw_parts`] 或 [`from_raw_parts_mut`] 重新拼装起来。
///
/// [`to_raw_parts`]: *const::to_raw_parts
#[lang = "pointee_trait"]
#[rustc_deny_explicit_impl]
#[rustc_dyn_incompatible_trait]
pub trait Pointee: PointeeSized {
    /// 指向 `Self` 的指针和引用中元数据的类型。
    #[lang = "metadata_type"]
    // NOTE: Keep trait bounds in `static_assert_expected_bounds_for_metadata`
    // in `library/core/src/ptr/metadata.rs`
    // in sync with those here:
    // NOTE: The metadata of `dyn Trait + 'a` is `DynMetadata<dyn Trait + 'a>`
    // so a `'static` bound must not be added.
    type Metadata: fmt::Debug + Copy + Send + Sync + Ord + Hash + Unpin + Freeze;
}

/// 指向实现了这个 trait 别名的类型的指针是“瘦”的。
///
/// 这包括静态 `Sized` 的类型和 `extern` 类型。
///
/// # <a id="example"></a>示例
///
/// ```rust
/// #![feature(ptr_metadata)]
///
/// fn this_never_panics<T: std::ptr::Thin>() {
///     assert_eq!(size_of::<&T>(), size_of::<usize>())
/// }
/// ```
#[unstable(feature = "ptr_metadata", issue = "81513")]
// NOTE: don’t stabilize this before trait aliases are stable in the language?
pub trait Thin = Pointee<Metadata = ()> + PointeeSized;

/// 提取指针的元数据部分。
///
/// `*mut T`、`&T` 或 `&mut T` 类型的值可以直接传给这个函数，
/// 因为它们会隐式强制转换为 `*const T`。
///
/// # <a id="example"></a>示例
///
/// ```
/// #![feature(ptr_metadata)]
///
/// assert_eq!(std::ptr::metadata("foo"), 3_usize);
/// ```
#[inline]
pub const fn metadata<T: PointeeSized>(ptr: *const T) -> <T as Pointee>::Metadata {
    ptr_metadata(ptr)
}

/// 用一个数据指针和元数据构成一个（可能是[宽][wide]的）裸指针。
///
/// 这个函数是安全的，但返回的指针不一定能安全地解引用。
/// 对于切片，安全要求请看 [`slice::from_raw_parts`] 的文档。
/// 对于 trait 对象，元数据必须来自指向同一个底层被擦除类型的指针。
///
/// 如果你试图在泛型上下文中拆解一个 DST，以便以后重新构造，
/// 总是可以把 `*const T` 转换为 `*const ()` 来得到一个瘦指针。
///
/// [`slice::from_raw_parts`]: crate::slice::from_raw_parts
/// [wide]: core::ptr#thin-and-wide-pointers
#[unstable(feature = "ptr_metadata", issue = "81513")]
#[inline]
pub const fn from_raw_parts<T: PointeeSized>(
    data_pointer: *const impl Thin,
    metadata: <T as Pointee>::Metadata,
) -> *const T {
    aggregate_raw_ptr(data_pointer, metadata)
}

/// 和 [`from_raw_parts`] 的功能相同，只是
/// 返回的是裸 `*mut` 指针，而不是裸 `*const` 指针。
///
/// 更多细节请看 [`from_raw_parts`] 的文档。
#[unstable(feature = "ptr_metadata", issue = "81513")]
#[inline]
pub const fn from_raw_parts_mut<T: PointeeSized>(
    data_pointer: *mut impl Thin,
    metadata: <T as Pointee>::Metadata,
) -> *mut T {
    aggregate_raw_ptr(data_pointer, metadata)
}

/// `Dyn = dyn SomeTrait` 这种 trait 对象类型的元数据。
///
/// 它是一个指向虚表（virtual call table，虚调用表）的指针，
/// 它表示操纵存储在 trait 对象内部的
/// 具体类型所需的全部信息。
/// 值得注意的是，虚表包含：
///
/// * 类型的大小
/// * 类型的对齐
/// * 一个指向该类型的 `drop_in_place` 实现的指针（对于纯旧数据可能是空操作）
/// * 指向该类型对这个 trait 的实现的所有方法的指针
///
/// 注意前三项很特殊，因为分配、丢弃
/// 和释放任何 trait 对象都需要它们。
///
/// 可以用一个不是 `dyn` trait 对象的类型参数来命名这个结构体
/// （例如 `DynMetadata<u64>`），但不能获得这个结构体的有意义的值。
///
/// 注意，虽然这个类型实现了 `PartialEq`，但比较虚表指针是不可靠的：
/// 指向同一个类型对同一个 trait 的虚表的指针可能比较出不相等（因为虚表会在
/// 多个代码生成单元中重复出现），而指向*不同*类型/trait 的虚表的指针可能
/// 比较出相等（因为相同的虚表可以在一个代码生成单元内被去重）。
#[lang = "dyn_metadata"]
pub struct DynMetadata<Dyn: PointeeSized> {
    _vtable_ptr: NonNull<VTable>,
    _phantom: crate::marker::PhantomData<Dyn>,
}

unsafe extern "C" {
    /// 用于访问虚表的不透明类型。
    ///
    /// `DynMetadata::size_of` 等的私有实现细节。
    /// 从概念上讲，这个指针后面实际上并没有任何抽象机内存。
    type VTable;
}

impl<Dyn: PointeeSized> DynMetadata<Dyn> {
    /// 当 `DynMetadata` 作为宽指针的元数据字段出现时，rustc_middle 的布局
    /// 计算会做一些神奇的事，得到的布局*不是* `FieldsShape::Aggregate`，而是
    /// 一个 `FieldsShape::Primitive`。这意味着同一个类型可以有不同的布局，
    /// 取决于它是作为宽指针的元数据字段出现，还是作为一个独立的
    /// 类型出现，这理所当然地会让代码生成感到困惑，并在试图投影到
    /// `DynMetadata` 的某个字段时导致 ICE（内部编译器错误）。为了绕过这个问题，我们用 `transmute`，
    /// 而不是用字段投影。
    #[inline]
    fn vtable_ptr(self) -> *const VTable {
        // SAFETY: this layout assumption is hard-coded into the compiler.
        // If it's somehow not a size match, the transmute will error.
        unsafe { crate::mem::transmute::<Self, *const VTable>(self) }
    }

    /// 返回和这个虚表关联的类型的大小。
    #[inline]
    pub fn size_of(self) -> usize {
        // Note that "size stored in vtable" is *not* the same as "result of size_of_val_raw".
        // Consider a reference like `&(i32, dyn Send)`: the vtable will only store the size of the
        // `Send` part!
        // SAFETY: DynMetadata always contains a valid vtable pointer
        unsafe { crate::intrinsics::vtable_size(self.vtable_ptr() as *const ()) }
    }

    /// 返回和这个虚表关联的类型的对齐。
    #[inline]
    pub fn align_of(self) -> usize {
        // SAFETY: DynMetadata always contains a valid vtable pointer
        unsafe { crate::intrinsics::vtable_align(self.vtable_ptr() as *const ()) }
    }

    /// 把大小和对齐一起作为一个 `Layout` 返回
    #[inline]
    pub fn layout(self) -> crate::alloc::Layout {
        // SAFETY: the compiler emitted this vtable for a concrete Rust type which
        // is known to have a valid layout. Same rationale as in `Layout::for_value`.
        unsafe { crate::alloc::Layout::from_size_align_unchecked(self.size_of(), self.align_of()) }
    }
}

unsafe impl<Dyn: PointeeSized> Send for DynMetadata<Dyn> {}
unsafe impl<Dyn: PointeeSized> Sync for DynMetadata<Dyn> {}

impl<Dyn: PointeeSized> fmt::Debug for DynMetadata<Dyn> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("DynMetadata").field(&self.vtable_ptr()).finish()
    }
}

// Manual impls needed to avoid `Dyn: $Trait` bounds.

impl<Dyn: PointeeSized> Unpin for DynMetadata<Dyn> {}

impl<Dyn: PointeeSized> Copy for DynMetadata<Dyn> {}

impl<Dyn: PointeeSized> Clone for DynMetadata<Dyn> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}

#[doc(hidden)]
unsafe impl<Dyn: PointeeSized> TrivialClone for DynMetadata<Dyn> {}

impl<Dyn: PointeeSized> Eq for DynMetadata<Dyn> {}

impl<Dyn: PointeeSized> PartialEq for DynMetadata<Dyn> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        crate::ptr::eq::<VTable>(self.vtable_ptr(), other.vtable_ptr())
    }
}

impl<Dyn: PointeeSized> Ord for DynMetadata<Dyn> {
    #[inline]
    #[allow(ambiguous_wide_pointer_comparisons)]
    fn cmp(&self, other: &Self) -> crate::cmp::Ordering {
        <*const VTable>::cmp(&self.vtable_ptr(), &other.vtable_ptr())
    }
}

impl<Dyn: PointeeSized> PartialOrd for DynMetadata<Dyn> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<crate::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<Dyn: PointeeSized> Hash for DynMetadata<Dyn> {
    #[inline]
    fn hash<H: Hasher>(&self, hasher: &mut H) {
        crate::ptr::hash::<VTable, _>(self.vtable_ptr(), hasher)
    }
}
