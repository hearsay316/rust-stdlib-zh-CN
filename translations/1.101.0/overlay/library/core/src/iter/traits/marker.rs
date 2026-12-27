use crate::iter::Step;
use crate::num::NonZero;

/// 和 FusedIterator 相同
///
/// # <a id="safety"></a>安全要求
///
/// 这是用于特化（针对特定类型给出专门实现）的。因此各个实现不能
/// 依赖生命周期（lifetime，表示引用能使用多长时间的标记）。
#[unstable(issue = "none", feature = "trusted_fused")]
#[doc(hidden)]
#[rustc_specialization_trait]
pub unsafe trait TrustedFused {}

/// 一种迭代器，它在元素用完之后会一直给出 `None`。
///
/// 对一个已经返回过一次 `None` 的 fused 迭代器（用完之后会一直返回空的迭代器）调用 next，保证
/// 会再次返回 [`None`]。所有行为符合这一规律的迭代器都应该实现这个 trait（特征），
/// 因为这样就能对 [`Iterator::fuse()`] 进行优化。
///
/// 注意：一般来说，如果你需要的是 fused 迭代器，就不应该在泛型约束（对泛型参数提出的要求）里使用 `FusedIterator`。
/// 相反，你应该直接在迭代器上调用 [`Iterator::fuse()`]。
/// 如果迭代器本来就是 fused 的，那么多包出来的这层 [`Fuse`]
/// 包装就什么也不做，也不会带来性能上的损失。
///
/// [`Fuse`]: crate::iter::Fuse
#[stable(feature = "fused", since = "1.26.0")]
#[unsafe(rustc_allow_lifetime_dependent_specialization)]
// FIXME: this should be a #[marker] and have another blanket impl for T: TrustedFused
// but that ICEs iter::Fuse specializations.
#[lang = "fused_iterator"]
pub trait FusedIterator: Iterator {}

#[stable(feature = "fused", since = "1.26.0")]
impl<I: FusedIterator + ?Sized> FusedIterator for &mut I {}

/// 一种迭代器，它用 size_hint 报告的长度是准确的。
///
/// 这种迭代器报告的大小提示（size hint，用来估计自己还剩多少个元素）要么是精确的
/// （下限等于上限），要么上限是 [`None`]。
/// 只有在迭代器的实际长度超过下面这个值的时候，上限才可以是 [`None`]，这个值就是
/// [`usize::MAX`]。在这种情况下，下限必须是
/// [`usize::MAX`]，这样一来，[`Iterator::size_hint()`] 的结果就是
/// `(usize::MAX, None)`。
///
/// 这种迭代器必须恰好产出它所报告的那个数量的元素，
/// 或者在到达末尾之前发散（再也不返回，例如陷入无限循环或程序中止）。
///
/// # <a id="when-shouldnt-an-adapter-be-trustedlen"></a>适配器在什么情况下*不应该*是 `TrustedLen`？
///
/// 如果一个适配器（adapter，套在迭代器外面、改变它行为的工具）让迭代器按给定的数量变*短*，那么
/// 这个适配器实现 `TrustedLen` 通常是错误的。里面的
/// 迭代器可能会返回超过 `usize::MAX` 个元素，但我们没办法
/// 知道比它少 `k` 个元素是多少，因为里面的迭代器给出的 `size_hint`
/// 已经饱和（停在了能表示的最大值上），丢掉了这部分信息。
///
/// 这就是为什么 [`Skip<I>`](crate::iter::Skip) 不是 `TrustedLen`，
/// 即使 `I` 实现了 `TrustedLen` 也一样。
///
/// # <a id="safety"></a>安全要求
///
/// 只有在遵守了上面的约定时，才可以实现这个 trait。使用
/// 这个 trait 的人必须查看 [`Iterator::size_hint()`] 的上限。
#[unstable(feature = "trusted_len", issue = "37572")]
#[unsafe(rustc_allow_lifetime_dependent_specialization)]
#[rustc_const_unstable(feature = "const_iter", issue = "92476")]
pub const unsafe trait TrustedLen: [const] Iterator {}

#[unstable(feature = "trusted_len", issue = "37572")]
#[rustc_const_unstable(feature = "const_iter", issue = "92476")]
unsafe impl<I: TrustedLen + ?Sized> TrustedLen for &mut I {}

/// 一种迭代器，每当它给出一个元素时，都至少已经取走了一个元素，这些元素来自它的底层
/// [`SourceIter`]（它的来源迭代器）。
///
/// 调用任何能让迭代器往前走的方法（例如 [`next()`] 或 [`try_fold()`]），
/// 都保证每走一步，迭代器底层来源里至少有一个值
/// 已经被移走，并且迭代器链的结果可以插
/// 回它原来的位置，前提是来源的结构限制允许这样的插入。
/// 换句话说，这个 trait 表明：一条迭代器流水线（iterator pipeline，一串首尾相接的迭代器处理步骤）可以原地收集（collect in place，直接把结果写回原来存放元素的位置）。
///
/// 这个 trait 主要用于原地迭代（in-place iteration）。更多信息请参考 [`vec::in_place_collect`]
/// 模块的文档。
///
/// [`vec::in_place_collect`]: ../../../../alloc/vec/in_place_collect/index.html
/// [`SourceIter`]: crate::iter::SourceIter
/// [`next()`]: Iterator::next
/// [`try_fold()`]: Iterator::try_fold
#[unstable(issue = "none", feature = "inplace_iteration")]
#[doc(hidden)]
#[rustc_specialization_trait]
pub unsafe trait InPlaceIterable {
    /// 整条迭代器流水线中发生的“一对多”元素展开的乘积。
    /// 例如，[[u8; 4]; 4].iter().flatten().flatten() 的 `EXPAND_BY` 就是 16。
    /// 这是一个上限，也就是说，这些变换每处理一个
    /// 输入元素，最多只会产出这么多个元素。它是用来做布局计算的。
    const EXPAND_BY: Option<NonZero<usize>>;
    /// 整条迭代器流水线中发生的“多对一”元素合并的乘积。
    /// 例如，[u8].iter().array_chunks::<4>().array_chunks::<4>() 的 `MERGE_BY` 就是 16。
    /// 这是一个下限，也就是说，这些变换每产出一个
    /// 输出元素，至少要消耗这么多个元素。
    const MERGE_BY: Option<NonZero<usize>>;
}

/// 一种遵守了 [`Step`] 的所有不变量（始终必须成立的规则）的类型。
///
/// [`Step::steps_between()`] 的不变量（始终必须成立的规则）是
/// [`TrustedLen`] 的不变量的超集（前者包含后者的全部）。因此，[`TrustedLen`] 也在所有
/// 泛型类型参数相同的范围类型上得到了实现。
///
/// # <a id="safety"></a>安全要求
///
/// 为给定类型编写的 [`Step`] 实现必须保证它的所有
/// 方法的所有不变量都成立。详情请看 [`Step`] trait 的文档，
/// 使用者可以在不安全代码（unsafe code）中放心地依赖这些不变量。
#[unstable(feature = "trusted_step", issue = "85731")]
#[rustc_specialization_trait]
pub unsafe trait TrustedStep: Step + Copy {}
