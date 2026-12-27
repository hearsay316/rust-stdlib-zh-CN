use crate::marker::ConstParamTy_;

/// 标明 `Src` 可以 transmute（按位重新解释，也就是把内存里同样的比特当作另一种类型来读）成 `Self`。
///
/// # <a id="implementation"></a>实现
///
/// 这个 trait（特征，有点像“接口”）没法手动实现。编译器会当场（on-the-fly）为所有满足下列条件的类型实现它，条件是：
/// 对于类型 `Src` 和 `Self`，在给定一组由程序员承担的安全
/// 义务（见 [`Assume`]）之后，编译器已经证明
/// `Src` 类型的值的比特可以被健全地（soundly，不会破坏安全保证）重新解释为 `Self`。
///
/// # <a id="safety"></a>安全要求
///
/// 如果 `Dst: TransmuteFrom<Src, ASSUMPTIONS>`，编译器保证：
/// `Src` 可以健全地*联合 transmute*（union-transmute）成 `Dst` 类型的值，前提是
/// 程序员已经保证：给定的 [`ASSUMPTIONS`](Assume)
/// 都得到了满足。
///
/// 联合 transmute 指的是任何下面这种形式的按位重新解释（bit-reinterpretation）转换：
///
/// ```rust
/// pub unsafe fn transmute_via_union<Src, Dst>(src: Src) -> Dst {
///     use core::mem::ManuallyDrop;
///
///     #[repr(C)]
///     union Transmute<Src, Dst> {
///         src: ManuallyDrop<Src>,
///         dst: ManuallyDrop<Dst>,
///     }
///
///     let transmute = Transmute {
///         src: ManuallyDrop::new(src),
///     };
///
///     let dst = unsafe { transmute.dst };
///
///     ManuallyDrop::into_inner(dst)
/// }
/// ```
///
/// 注意，这种写法比
/// [`mem::transmute_copy`](super::transmute_copy) 更宽松；联合 transmute 允许
/// 这样的转换：在 `Src` 的比特后面接上填充（padding，不存放有效数据的字节），用来填满
/// `Self` 末尾那些未初始化的字节；例如：
///
/// ```rust
/// #![feature(transmutability)]
///
/// use core::mem::{Assume, TransmuteFrom};
///
/// let src = 42u8; // size = 1
///
/// #[repr(C, align(2))]
/// struct Dst(u8); // size = 2
//
/// let _ = unsafe {
///     <Dst as TransmuteFrom<u8, { Assume::SAFETY }>>::transmute(src)
/// };
/// ```
///
/// # <a id="caveats"></a>注意事项
///
/// ## <a id="portability"></a>可移植性
///
/// 这个 trait 的实现不提供任何可移植性（portability，指换一套环境后结果保持不变）方面的保证，
/// 无论是换一套工具链（toolchain，编译用的整套工具）、换个目标平台，还是重新编译一次。
/// 对于 `Src`、`Self` 和 `ASSUME` 的某些组合，这个 trait 可能只在
/// 某些工具链、目标平台或某几次编译里有实现，在另一些里则没有。例如，如果
/// `Src` 或 `Self` 的布局（layout，即数据在内存里怎么排列）是非确定的（non-deterministic，每次编译的结果可能不同），那么这个 trait 到底有没有
/// 实现，也可能是不确定的。即使 `Src`
/// 和 `Self` 的布局是确定的（deterministic，每次编译都一样；例如它们是 `repr(C)` 结构体），
/// Rust 并没有规定它的基本整数类型（primitive integer type，内建的整数类型）的对齐（alignment，对内存地址的倍数要求），而且
/// 凡是包含这些类型的布局，都可能随着工具链、目标平台或者
/// 不同次的编译而变化。
///
/// ## <a id="stability"></a>稳定性
///
/// 这个 trait 的实现不提供任何 SemVer（语义化版本号，版本号的变化用来表明兼容性有没有被破坏）
/// 稳定性保证：定义 `Src` 和 `Self` 类型的 crate（代码包）换了版本之后，不能指望实现保持不变。
/// 如果 SemVer 稳定性对你的程序至关重要，你必须去查
/// 定义 `Src` 和 `Self` 的那些 crate 的文档。注意，仅仅写了
/// `repr(C)`，并不代表它带有“SemVer 稳定”这条安全不变量。
/// 此外，稳定并不等于可移植。例如，
/// `usize` 的大小是稳定的，但不可移植。
#[unstable(feature = "transmutability", issue = "99571")]
#[unstable_feature_bound(transmutability)]
#[lang = "transmute_trait"]
#[rustc_deny_explicit_impl]
#[rustc_dyn_incompatible_trait]
#[rustc_coinductive]
pub unsafe trait TransmuteFrom<Src, const ASSUME: Assume = { Assume::NOTHING }>
where
    Src: ?Sized,
{
    /// 把一个 `Src` 类型的值 transmute（按位重新解释）成 `Self`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者要承担哪些安全义务，取决于 `ASSUME` 的值：
    /// - 如果设置了 [`ASSUME.alignment`](Assume::alignment)，调用者必须保证：
    ///   返回的 `Self` 里各个引用（reference，安全地指向另一个值的访问方式）的地址，都满足
    ///   它们所指向类型的对齐要求。
    /// - 如果设置了 [`ASSUME.lifetimes`](Assume::lifetimes)，调用者必须保证：
    ///   返回的 `Self` 里的引用不会比
    ///   它们所指向的值活得更久。
    /// - 如果设置了 [`ASSUME.safety`](Assume::safety)，返回的值可能不
    ///   满足 `Self` 的库级安全不变量（library safety invariant，由写这个库的人规定的安全规则），所以调用者必须
    ///   保证：在使用
    ///   返回的值时不会出现未定义行为（undefined behavior，Rust 不保证程序会怎样运行）。
    /// - 如果设置了 [`ASSUME.validity`](Assume::validity)，调用者必须保证：
    ///   `src` 是一个比特层面合法（bit-valid）的 `Self` 实例。
    ///
    /// 在履行上述义务（如果有的话）时，调用者*不能*
    /// 认为这个 trait 本身对布局的
    /// [可移植性](#portability)或[稳定性](#stability)提供了任何保证。
    unsafe fn transmute(src: Src) -> Self
    where
        Src: Sized,
        Self: Sized,
    {
        use super::ManuallyDrop;

        #[repr(C)]
        union Transmute<Src, Dst> {
            src: ManuallyDrop<Src>,
            dst: ManuallyDrop<Dst>,
        }

        let transmute = Transmute { src: ManuallyDrop::new(src) };

        // SAFETY: It is safe to reinterpret the bits of `src` as a value of
        // type `Self`, because, by combination of invariant on this trait and
        // contract on the caller, `src` has been proven to satisfy both the
        // language and library invariants of `Self`. For all invariants not
        // `ASSUME`'d by the caller, the safety obligation is supplied by the
        // compiler. Conversely, for all invariants `ASSUME`'d by the caller,
        // the safety obligation is supplied by contract on the caller.
        let dst = unsafe { transmute.dst };

        ManuallyDrop::into_inner(dst)
    }
}

/// [`TransmuteFrom`] 的可配置证明假设（proof assumption，即你可以指定哪些条件不用编译器证明、由程序员自己保证）。
///
/// 为 `false` 时，相应的证明义务归编译器；而为
/// `true` 时，安全证明的重担就落在程序员身上。
#[unstable(feature = "transmutability", issue = "99571")]
#[lang = "transmute_opts"]
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub struct Assume {
    /// 为 `false` 时，[`TransmuteFrom`] 不会为某些 transmute 转换提供实现，也就是
    /// 可能违反引用对齐要求的那一类；例如：
    ///
    /// ```compile_fail,E0277
    /// #![feature(transmutability)]
    /// use core::mem::TransmuteFrom;
    ///
    /// assert_eq!(align_of::<[u8; 2]>(), 1);
    /// assert_eq!(align_of::<u16>(), 2);
    ///
    /// let src: &[u8; 2] = &[0xFF, 0xFF];
    ///
    /// // SAFETY: No safety obligations.
    /// let dst: &u16 = unsafe {
    ///     <_ as TransmuteFrom<_>>::transmute(src)
    /// };
    /// ```
    ///
    /// 为 `true` 时，[`TransmuteFrom`] 会假定*你*已经确保：
    /// transmute 之后得到的值里的引用，满足
    /// 所指向类型的对齐要求；例如：
    ///
    /// ```rust
    /// #![feature(pointer_is_aligned_to, transmutability)]
    /// use core::mem::{Assume, TransmuteFrom};
    ///
    /// let src: &[u8; 2] = &[0xFF, 0xFF];
    ///
    /// let maybe_dst: Option<&u16> = if <*const _>::is_aligned_to(src, align_of::<u16>()) {
    ///     // SAFETY: We have checked above that the address of `src` satisfies the
    ///     // alignment requirements of `u16`.
    ///     Some(unsafe {
    ///         <_ as TransmuteFrom<_, { Assume::ALIGNMENT }>>::transmute(src)
    ///     })
    /// } else {
    ///     None
    /// };
    ///
    /// assert!(matches!(maybe_dst, Some(&u16::MAX) | None));
    /// ```
    pub alignment: bool,

    /// 为 `false` 时，[`TransmuteFrom`] 不会为下面这类 transmute 转换提供实现：
    /// 会延长引用生命周期（lifetime，值保持有效的期限）的转换。
    ///
    /// 为 `true` 时，[`TransmuteFrom`] 会假定*你*已经确保：
    /// transmute 之后得到的值里的引用，不会比它们所指向的值活得更久。
    pub lifetimes: bool,

    /// 为 `false` 时，[`TransmuteFrom`] 不会为下面这类 transmute 转换提供实现：
    /// 可能违反目标类型（destination type，即转换之后得到的类型）的库级安全不变量
    /// 的那种转换；例如：
    ///
    /// ```compile_fail,E0277
    /// #![feature(transmutability)]
    /// use core::mem::TransmuteFrom;
    ///
    /// let src: u8 = 3;
    ///
    /// struct EvenU8 {
    ///     // SAFETY: `val` must be an even number.
    ///     val: u8,
    /// }
    ///
    /// // SAFETY: No safety obligations.
    /// let dst: EvenU8 = unsafe {
    ///     <_ as TransmuteFrom<_>>::transmute(src)
    /// };
    /// ```
    ///
    /// 为 `true` 时，[`TransmuteFrom`] 会假定*你*已经确保：
    /// 使用 transmute 之后得到的值不会引发未定义行为；
    /// 例如：
    ///
    /// ```rust
    /// #![feature(transmutability)]
    /// use core::mem::{Assume, TransmuteFrom};
    ///
    /// let src: u8 = 42;
    ///
    /// struct EvenU8 {
    ///     // SAFETY: `val` must be an even number.
    ///     val: u8,
    /// }
    ///
    /// let maybe_dst: Option<EvenU8> = if src % 2 == 0 {
    ///     // SAFETY: We have checked above that the value of `src` is even.
    ///     Some(unsafe {
    ///         <_ as TransmuteFrom<_, { Assume::SAFETY }>>::transmute(src)
    ///     })
    /// } else {
    ///     None
    /// };
    ///
    /// assert!(matches!(maybe_dst, Some(EvenU8 { val: 42 })));
    /// ```
    pub safety: bool,

    /// 为 `false` 时，[`TransmuteFrom`] 不会为下面这类 transmute 转换提供实现：
    /// 可能违反目标类型在语言层面（language-level，由 Rust 本身规定的）的“比特有效”（bit-valid）不变量
    /// 的那种转换；例如：
    ///
    /// ```compile_fail,E0277
    /// #![feature(transmutability)]
    /// use core::mem::TransmuteFrom;
    ///
    /// let src: u8 = 3;
    ///
    /// // SAFETY: No safety obligations.
    /// let dst: bool = unsafe {
    ///     <_ as TransmuteFrom<_>>::transmute(src)
    /// };
    /// ```
    ///
    /// 为 `true` 时，[`TransmuteFrom`] 会假定*你*已经确保：
    /// 被 transmute 的那个值，是
    /// 转换目标类型的一个比特有效（bit-valid）实例（译注：原文这里写的是“transmute 后的值”）；例如：
    ///
    /// ```rust
    /// #![feature(transmutability)]
    /// use core::mem::{Assume, TransmuteFrom};
    ///
    /// let src: u8 = 1;
    ///
    /// let maybe_dst: Option<bool> = if src == 0 || src == 1 {
    ///     // SAFETY: We have checked above that the value of `src` is a bit-valid
    ///     // instance of `bool`.
    ///     Some(unsafe {
    ///         <_ as TransmuteFrom<_, { Assume::VALIDITY }>>::transmute(src)
    ///     })
    /// } else {
    ///     None
    /// };
    ///
    /// assert_eq!(maybe_dst, Some(true));
    /// ```
    pub validity: bool,
}

#[unstable(feature = "transmutability", issue = "99571")]
#[unstable_feature_bound(transmutability)]
impl ConstParamTy_ for Assume {}

impl Assume {
    /// 用这个值时，[`TransmuteFrom`] 不会假定你已经满足了任何安全
    /// 义务，而是只靠它自己的分析来证明（或否定）
    /// 是否可以 transmute。
    #[unstable(feature = "transmutability", issue = "99571")]
    pub const NOTHING: Self =
        Self { alignment: false, lifetimes: false, safety: false, validity: false };

    /// 用这个值时，[`TransmuteFrom`] 只假定你已经确保：
    /// transmute 之后得到的值里的引用，满足
    /// 所指向类型的对齐要求。示例见 [`Assume::alignment`]。
    #[unstable(feature = "transmutability", issue = "99571")]
    pub const ALIGNMENT: Self = Self { alignment: true, ..Self::NOTHING };

    /// 用这个值时，[`TransmuteFrom`] 只假定你已经确保：
    /// transmute 之后得到的值里的引用，不会比它们所指向的值活得更久。示例见
    /// [`Assume::lifetimes`]。
    #[unstable(feature = "transmutability", issue = "99571")]
    pub const LIFETIMES: Self = Self { lifetimes: true, ..Self::NOTHING };

    /// 用这个值时，[`TransmuteFrom`] 只假定你已经确保：
    /// 使用 transmute 之后得到的值不会引发未定义行为。示例见
    /// [`Assume::safety`]。
    #[unstable(feature = "transmutability", issue = "99571")]
    pub const SAFETY: Self = Self { safety: true, ..Self::NOTHING };

    /// 用这个值时，[`TransmuteFrom`] 只假定你已经确保：
    /// 被 transmute 的那个值，是转换目标类型的一个比特有效（bit-valid）实例（译注：原文这里写的是“transmute 后的值”）。
    /// 示例见 [`Assume::validity`]。
    #[unstable(feature = "transmutability", issue = "99571")]
    pub const VALIDITY: Self = Self { validity: true, ..Self::NOTHING };

    /// 把 `self` 和 `other_assumptions` 的假设合并起来。
    ///
    /// 在泛型（generic，适用于多种类型的代码）上下文里想给 [`Assume`] 增加假设时，这尤其有用；
    /// 例如：
    ///
    /// ```rust
    /// #![feature(
    ///     adt_const_params,
    ///     generic_const_exprs,
    ///     pointer_is_aligned_to,
    ///     transmutability,
    /// )]
    /// #![allow(incomplete_features)]
    /// use core::mem::{Assume, TransmuteFrom};
    ///
    /// /// Attempts to transmute `src` to `&Dst`.
    /// ///
    /// /// Returns `None` if `src` violates the alignment requirements of `&Dst`.
    /// ///
    /// /// # Safety
    /// ///
    /// /// The caller guarantees that the obligations required by `ASSUME`, except
    /// /// alignment, are satisfied.
    /// unsafe fn try_transmute_ref<'a, Src, Dst, const ASSUME: Assume>(src: &'a Src) -> Option<&'a Dst>
    /// where
    ///     &'a Dst: TransmuteFrom<&'a Src, { ASSUME.and(Assume::ALIGNMENT) }>,
    /// {
    ///     if <*const _>::is_aligned_to(src, align_of::<Dst>()) {
    ///         // SAFETY: By the above dynamic check, we have ensured that the address
    ///         // of `src` satisfies the alignment requirements of `&Dst`. By contract
    ///         // on the caller, the safety obligations required by `ASSUME` have also
    ///         // been satisfied.
    ///         Some(unsafe {
    ///             <_ as TransmuteFrom<_, { ASSUME.and(Assume::ALIGNMENT) }>>::transmute(src)
    ///         })
    ///     } else {
    ///         None
    ///     }
    /// }
    ///
    /// let src: &[u8; 2] = &[0xFF, 0xFF];
    ///
    /// // SAFETY: No safety obligations.
    /// let maybe_dst: Option<&u16> = unsafe {
    ///     try_transmute_ref::<_, _, { Assume::NOTHING }>(src)
    /// };
    ///```
    #[unstable(feature = "transmutability", issue = "99571")]
    pub const fn and(self, other_assumptions: Self) -> Self {
        Self {
            alignment: self.alignment || other_assumptions.alignment,
            lifetimes: self.lifetimes || other_assumptions.lifetimes,
            safety: self.safety || other_assumptions.safety,
            validity: self.validity || other_assumptions.validity,
        }
    }

    /// 从 `self` 的义务中去掉 `other_assumptions` 所列出的那些（译注：原文这句漏了 from）；例如：
    ///
    /// ```rust
    /// #![feature(transmutability)]
    /// use core::mem::Assume;
    ///
    /// let assumptions = Assume::ALIGNMENT.and(Assume::SAFETY);
    /// let to_be_removed = Assume::SAFETY.and(Assume::VALIDITY);
    ///
    /// assert_eq!(
    ///     assumptions.but_not(to_be_removed),
    ///     Assume::ALIGNMENT,
    /// );
    /// ```
    #[unstable(feature = "transmutability", issue = "99571")]
    pub const fn but_not(self, other_assumptions: Self) -> Self {
        Self {
            alignment: self.alignment && !other_assumptions.alignment,
            lifetimes: self.lifetimes && !other_assumptions.lifetimes,
            safety: self.safety && !other_assumptions.safety,
            validity: self.validity && !other_assumptions.validity,
        }
    }
}

// FIXME(jswrenn): This const op is not actually usable. Why?
// https://github.com/rust-lang/rust/pull/100726#issuecomment-1219928926
#[unstable(feature = "transmutability", issue = "99571")]
impl core::ops::Add for Assume {
    type Output = Assume;

    fn add(self, other_assumptions: Assume) -> Assume {
        self.and(other_assumptions)
    }
}

// FIXME(jswrenn): This const op is not actually usable. Why?
// https://github.com/rust-lang/rust/pull/100726#issuecomment-1219928926
#[unstable(feature = "transmutability", issue = "99571")]
impl core::ops::Sub for Assume {
    type Output = Assume;

    fn sub(self, other_assumptions: Assume) -> Assume {
        self.but_not(other_assumptions)
    }
}
