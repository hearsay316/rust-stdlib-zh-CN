//! 可伸缩向量（scalable vector，元素个数不写死、由运行它的 CPU 决定的向量）方面的编译器内在函数（intrinsic，由编译器直接实现的函数）。
//!
//! 在这个模块里，“向量”指任何带有 `#[rustc_scalable_vector]` 属性标注的类型。

/// 创建一个由两个向量组成的元组。
///
/// `SVecTup` 必须是可伸缩向量元组（带有 `#[rustc_scalable_vector]` 属性标注的类型），而 `SVec` 必须是
/// 可伸缩向量（带有 `#[rustc_scalable_vector(N)]` 属性标注的类型）。`SVecTup` 必须是由若干向量组成的元组，
/// 这些向量的类型都是 `SVec`。
///
/// 对应 Clang 的 `__builtin_sve_svcreate2*` 内建函数（builtin，编译器自带、可以直接调用的函数）。
#[rustc_nounwind]
#[rustc_intrinsic]
pub unsafe fn sve_tuple_create2<SVec, SVecTup>(x0: SVec, x1: SVec) -> SVecTup;

/// 创建一个由三个向量组成的元组。
///
/// `SVecTup` 必须是可伸缩向量元组（带有 `#[rustc_scalable_vector]` 属性标注的类型），而 `SVec` 必须是
/// 可伸缩向量（带有 `#[rustc_scalable_vector(N)]` 属性标注的类型）。`SVecTup` 必须是由若干向量组成的元组，
/// 这些向量的类型都是 `SVec`。
///
/// 对应 Clang 的 `__builtin_sve_svcreate3*` 内建函数。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn sve_tuple_create3<SVec, SVecTup>(x0: SVec, x1: SVec, x2: SVec) -> SVecTup;

/// 创建一个由四个向量组成的元组。
///
/// `SVecTup` 必须是可伸缩向量元组（带有 `#[rustc_scalable_vector]` 属性标注的类型），而 `SVec` 必须是
/// 可伸缩向量（带有 `#[rustc_scalable_vector(N)]` 属性标注的类型）。`SVecTup` 必须是由若干向量组成的元组，
/// 这些向量的类型都是 `SVec`。
///
/// 对应 Clang 的 `__builtin_sve_svcreate4*` 内建函数。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn sve_tuple_create4<SVec, SVecTup>(x0: SVec, x1: SVec, x2: SVec, x3: SVec) -> SVecTup;

/// 从由向量组成的元组里取出一个向量。
///
/// `SVecTup` 必须是可伸缩向量元组（带有 `#[rustc_scalable_vector]` 属性标注的类型），而 `SVec` 必须是
/// 可伸缩向量（带有 `#[rustc_scalable_vector(N)]` 属性标注的类型）。`SVecTup` 必须是由若干向量组成的元组，
/// 这些向量的类型都是 `SVec`。
///
/// 对应 Clang 的 `__builtin_sve_svget*` 内建函数。
///
/// # <a id="safety"></a>安全要求
///
/// `IDX` 必须落在元组的范围之内（不能越界）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn sve_tuple_get<SVecTup, SVec, const IDX: i32>(tuple: SVecTup) -> SVec;

/// 更改由向量组成的元组里的一个向量。
///
/// `SVecTup` 必须是可伸缩向量元组（带有 `#[rustc_scalable_vector]` 属性标注的类型），而 `SVec` 必须是
/// 可伸缩向量（带有 `#[rustc_scalable_vector(N)]` 属性标注的类型）。`SVecTup` 必须是由若干向量组成的元组，
/// 这些向量的类型都是 `SVec`。
///
/// 对应 Clang 的 `__builtin_sve_svset*` 内建函数。
///
/// # <a id="safety"></a>安全要求
///
/// `IDX` 必须落在元组的范围之内（不能越界）。
#[rustc_intrinsic]
#[rustc_nounwind]
pub unsafe fn sve_tuple_set<SVecTup, SVec, const IDX: i32>(tuple: SVecTup, x: SVec) -> SVecTup;
