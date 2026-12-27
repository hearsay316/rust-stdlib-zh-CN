#![expect(missing_docs, reason = "WIP")]

use crate::marker::PhantomData;
use crate::ptr::{NonNull, Pointee};

#[unstable(feature = "field_projections", issue = "145383")]
pub trait PlaceProxy {
    #[unstable(feature = "field_projections", issue = "145383")]
    type Target: ?Sized;
}

#[unstable(feature = "field_projections", issue = "145383")]
pub trait PlaceHandle: Sized {
    #[unstable(feature = "field_projections", issue = "145383")]
    type Target: ?Sized;
}

#[unstable(feature = "field_projections", issue = "145383")]
#[lang = "deref_place"]
pub unsafe trait DerefPlace: PlaceHandle
where
    Self::Target: PlaceProxy,
{
    #[unstable(feature = "field_projections", issue = "145383")]
    #[lang = "deref_place_pointee_handle"]
    type PointeeHandle: PlaceHandle<Target = <Self::Target as PlaceProxy>::Target>;

    #[unstable(feature = "field_projections", issue = "145383")]
    #[lang = "deref_place_deref_place"]
    unsafe fn deref_place(self) -> Self::PointeeHandle;
}

#[unstable(feature = "field_projections", issue = "145383")]
#[lang = "project_place"]
pub unsafe trait ProjectPlace<S>: PlaceHandle
where
    S: Subplace<Source = Self::Target>,
{
    #[unstable(feature = "field_projections", issue = "145383")]
    #[lang = "project_place_projected"]
    type Projected: PlaceHandle<Target = S::Target>;

    #[unstable(feature = "field_projections", issue = "145383")]
    #[lang = "project_place_project_place"]
    unsafe fn project_place(self, subplace: S) -> Self::Projected;
}

#[unstable(feature = "field_projections", issue = "145383")]
pub unsafe trait Subplace: Sized {
    #[unstable(feature = "field_projections", issue = "145383")]
    type Source: ?Sized;
    #[unstable(feature = "field_projections", issue = "145383")]
    type Target: ?Sized;

    #[unstable(feature = "field_projections", issue = "145383")]
    fn offset(
        self,
        metadata: <Self::Source as Pointee>::Metadata,
    ) -> (usize, <Self::Target as Pointee>::Metadata);
}

use crate::field::Field;

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<F: Field> Subplace for F {
    type Source = F::Base;
    type Target = F::Type;

    fn offset(
        self,
        _metadata: <Self::Source as Pointee>::Metadata,
    ) -> (usize, <Self::Target as Pointee>::Metadata) {
        (F::OFFSET, ())
    }
}

/// 指向一个局部变量或内存位置的原始句柄。
///
/// # <a id="design-tradeoff--intermediate-status"></a>设计权衡和中间状态
///
/// `LocalHandle` 是一个中间性的具体句柄，引入它是为了能够开发、
/// 测试和验证 place 投影（`ProjectPlace`）和子 place（`Subplace`），
/// 在编译器完全原生支持 place 之前。
///
/// 在完整的字段投影设计中：
/// - place 的能力和生命周期被静态划分到专门的句柄
///   类型中（例如 `MutHandle<'a, T>` 和 `RefHandle<'a, T>`）。
/// - 访问权限由借用检查器通过终端操作
///   trait（`BorrowPlace`、`WritePlace`、`ReadPlace`）来检查。
///
/// 在这个中间里程碑中：
/// - `LocalHandle<T>` 作为一个统一的具体句柄，存储一个 `*mut T`。
/// - 共享访问权限和独占访问权限没有划分到不同的类型中；
///   当通过裸指针获取或修改时，调用者必须维持 `unsafe` 前提条件，
///   用的是 [`as_mut_ptr`](Self::as_mut_ptr)。
#[lang = "local_handle"]
#[unstable(feature = "field_projections", issue = "145383")]
pub struct LocalHandle<T: ?Sized> {
    ptr: *mut T,
}

/// 创建一个指向某个 place 表达式的原始 place 句柄。
#[unstable(feature = "field_projections", issue = "145383")]
#[allow_internal_unstable(internal_syntax)]
#[rustc_macro_transparency = "semiopaque"]
pub macro raw_handle($place:expr) {
    k#raw_handle($place)
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> Clone for LocalHandle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> Copy for LocalHandle<T> {}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> crate::fmt::Debug for LocalHandle<T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
        f.debug_struct("LocalHandle").field("ptr", &self.ptr).finish()
    }
}

impl<T: ?Sized> LocalHandle<T> {
    /// 得到一个指向这个位置的 const 裸指针。
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const fn as_ptr(&self) -> *const T {
        self.ptr
    }

    /// 得到一个指向这个位置的可变裸指针。
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const fn as_mut_ptr(&self) -> *mut T {
        self.ptr
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> PlaceHandle for LocalHandle<T> {
    type Target = T;
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<S> ProjectPlace<S> for LocalHandle<S::Source>
where
    S: Subplace,
    S::Source: Sized,
    S::Target: Sized,
{
    type Projected = LocalHandle<S::Target>;

    unsafe fn project_place(self, subplace: S) -> Self::Projected {
        let (offset, _) = subplace.offset(());
        // SAFETY: `subplace` guarantees that `offset` produces a valid byte offset
        // within the allocation of `self`.
        let new_ptr = unsafe { (self.ptr as *mut u8).add(offset) as *mut S::Target };
        LocalHandle { ptr: new_ptr }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> PlaceProxy for &T {
    type Target = T;
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> PlaceProxy for &mut T {
    type Target = T;
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> PlaceProxy for *const T {
    type Target = T;
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<T: ?Sized> PlaceProxy for *mut T {
    type Target = T;
}

/// 指向一个位于共享引用后面的 place 的句柄。
#[unstable(feature = "field_projections", issue = "145383")]
pub struct RefHandle<'a, T: ?Sized> {
    ptr: NonNull<T>,
    _lt: PhantomData<&'a T>,
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> Clone for RefHandle<'a, T> {
    fn clone(&self) -> Self {
        *self
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> Copy for RefHandle<'a, T> {}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> crate::fmt::Debug for RefHandle<'a, T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
        f.debug_struct("RefHandle").field("ptr", &self.ptr).finish()
    }
}

impl<'a, T: ?Sized> RefHandle<'a, T> {
    /// 得到一个指向这个位置的 const 裸指针。
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const fn as_ptr(&self) -> *const T {
        self.ptr.as_ptr()
    }

    /// 得到一个指向这个位置的共享引用。
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const unsafe fn as_ref(&self) -> &'a T {
        // SAFETY: Guaranteed by the caller to be a valid dereferenceable shared reference.
        unsafe { self.ptr.as_ref() }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> PlaceHandle for RefHandle<'a, T> {
    type Target = T;
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, S> ProjectPlace<S> for RefHandle<'a, S::Source>
where
    S: Subplace,
    S::Source: Sized,
    S::Target: Sized + 'a,
{
    type Projected = RefHandle<'a, S::Target>;

    unsafe fn project_place(self, subplace: S) -> Self::Projected {
        let (offset, _) = subplace.offset(());
        // SAFETY: `subplace` guarantees that `offset` produces a valid byte offset
        // within the allocation of `self`, and references are non-null.
        unsafe {
            let new_ptr = (self.ptr.as_ptr() as *mut u8).add(offset) as *mut S::Target;
            RefHandle { ptr: NonNull::new_unchecked(new_ptr), _lt: PhantomData }
        }
    }
}

/// 指向一个位于独占引用后面的 place 的句柄。
#[unstable(feature = "field_projections", issue = "145383")]
pub struct MutHandle<'a, T: ?Sized> {
    ptr: NonNull<T>,
    _lt: PhantomData<&'a mut T>,
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> Clone for MutHandle<'a, T> {
    fn clone(&self) -> Self {
        *self
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> Copy for MutHandle<'a, T> {}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> crate::fmt::Debug for MutHandle<'a, T> {
    fn fmt(&self, f: &mut crate::fmt::Formatter<'_>) -> crate::fmt::Result {
        f.debug_struct("MutHandle").field("ptr", &self.ptr).finish()
    }
}

impl<'a, T: ?Sized> MutHandle<'a, T> {
    /// 得到一个指向这个位置的 const 裸指针。
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const fn as_ptr(&self) -> *const T {
        self.ptr.as_ptr()
    }

    /// 得到一个指向这个位置的可变裸指针。
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const fn as_mut_ptr(&self) -> *mut T {
        self.ptr.as_ptr()
    }

    /// 得到一个指向这个位置的共享引用。
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const unsafe fn as_ref(&self) -> &'a T {
        // SAFETY: Guaranteed by the caller to be a valid dereferenceable reference.
        unsafe { self.ptr.as_ref() }
    }

    /// 得到一个指向这个位置的独占引用。
    #[unstable(feature = "field_projections", issue = "145383")]
    pub const unsafe fn as_mut(&mut self) -> &'a mut T {
        // SAFETY: Guaranteed by the caller to be a valid dereferenceable mutable reference.
        unsafe { self.ptr.as_mut() }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
impl<'a, T: ?Sized> PlaceHandle for MutHandle<'a, T> {
    type Target = T;
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, S> ProjectPlace<S> for MutHandle<'a, S::Source>
where
    S: Subplace,
    S::Source: Sized,
    S::Target: Sized + 'a,
{
    type Projected = MutHandle<'a, S::Target>;

    unsafe fn project_place(self, subplace: S) -> Self::Projected {
        let (offset, _) = subplace.offset(());
        // SAFETY: `subplace` guarantees that `offset` produces a valid byte offset
        // within the allocation of `self`, and references are non-null.
        unsafe {
            let new_ptr = (self.ptr.as_ptr() as *mut u8).add(offset) as *mut S::Target;
            MutHandle { ptr: NonNull::new_unchecked(new_ptr), _lt: PhantomData }
        }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, T: ?Sized> DerefPlace for LocalHandle<&'a mut T> {
    type PointeeHandle = MutHandle<'a, T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a mutable pointer.
        unsafe {
            let ptr_val = *(self.ptr as *const *mut T);
            MutHandle { ptr: NonNull::new_unchecked(ptr_val), _lt: PhantomData }
        }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, T: ?Sized> DerefPlace for LocalHandle<&'a T> {
    type PointeeHandle = RefHandle<'a, T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a pointer.
        unsafe {
            let ptr_val = *(self.ptr as *const *const T);
            RefHandle { ptr: NonNull::new_unchecked(ptr_val as *mut T), _lt: PhantomData }
        }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, 'b, T: ?Sized> DerefPlace for RefHandle<'b, &'a T> {
    type PointeeHandle = RefHandle<'a, T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a reference pointer.
        unsafe {
            let ptr_val = *(self.ptr.as_ptr() as *const *const T);
            RefHandle { ptr: NonNull::new_unchecked(ptr_val as *mut T), _lt: PhantomData }
        }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, 'b, T: ?Sized> DerefPlace for MutHandle<'b, &'a mut T> {
    type PointeeHandle = MutHandle<'a, T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a mutable pointer.
        unsafe {
            let ptr_val = *(self.ptr.as_ptr() as *const *mut T);
            MutHandle { ptr: NonNull::new_unchecked(ptr_val), _lt: PhantomData }
        }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<'a, 'b, T: ?Sized> DerefPlace for MutHandle<'b, &'a T> {
    type PointeeHandle = RefHandle<'a, T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a reference pointer.
        unsafe {
            let ptr_val = *(self.ptr.as_ptr() as *const *const T);
            RefHandle { ptr: NonNull::new_unchecked(ptr_val as *mut T), _lt: PhantomData }
        }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<T: ?Sized> DerefPlace for LocalHandle<*mut T> {
    type PointeeHandle = LocalHandle<T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a pointer.
        let ptr_val = unsafe { *(self.ptr as *const *mut T) };
        LocalHandle { ptr: ptr_val }
    }
}

#[unstable(feature = "field_projections", issue = "145383")]
unsafe impl<T: ?Sized> DerefPlace for LocalHandle<*const T> {
    type PointeeHandle = LocalHandle<T>;
    unsafe fn deref_place(self) -> Self::PointeeHandle {
        // SAFETY: `self` refers to a valid proxy location containing a pointer.
        let ptr_val = unsafe { *(self.ptr as *const *const T) };
        LocalHandle { ptr: ptr_val as *mut T }
    }
}
