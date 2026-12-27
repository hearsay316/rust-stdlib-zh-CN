//! impl bool {}

use crate::intrinsics;
use crate::marker::Destruct;
use crate::ub_checks::assert_unsafe_precondition;

impl bool {
    /// 如果这个 `bool` 是 [`true`](../std/keyword.true.html)，就返回 `Some(t)`，
    /// 否则返回 `None`。
    ///
    /// 传给 `then_some` 的参数会被立即求值（不管布尔值是 true 还是 false，参数的值都会先算出来）；如果你传的是
    /// 某个函数调用的结果，建议改用
    /// [`then`]，它是惰性求值（等到需要时才计算）的。
    ///
    /// [`then`]: bool::then
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(false.then_some(0), None);
    /// assert_eq!(true.then_some(0), Some(0));
    /// ```
    ///
    /// ```
    /// let mut a = 0;
    /// let mut function_with_side_effects = || { a += 1; };
    ///
    /// true.then_some(function_with_side_effects());
    /// false.then_some(function_with_side_effects());
    ///
    /// // `a` is incremented twice because the value passed to `then_some` is
    /// // evaluated eagerly.
    /// assert_eq!(a, 2);
    /// ```
    #[stable(feature = "bool_to_option", since = "1.62.0")]
    #[rustc_const_unstable(feature = "const_bool", issue = "151531")]
    #[inline]
    pub const fn then_some<T: [const] Destruct>(self, t: T) -> Option<T> {
        if self { Some(t) } else { None }
    }

    /// 如果这个 `bool` 是 [`true`](../std/keyword.true.html)，就返回 `Some(f())`，
    /// 否则返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(false.then(|| 0), None);
    /// assert_eq!(true.then(|| 0), Some(0));
    /// ```
    ///
    /// ```
    /// let mut a = 0;
    ///
    /// true.then(|| { a += 1; });
    /// false.then(|| { a += 1; });
    ///
    /// // `a` is incremented once because the closure is evaluated lazily by
    /// // `then`.
    /// assert_eq!(a, 1);
    /// ```
    #[doc(alias = "then_with")]
    #[stable(feature = "lazy_bool_to_option", since = "1.50.0")]
    #[rustc_diagnostic_item = "bool_then"]
    #[rustc_const_unstable(feature = "const_bool", issue = "151531")]
    #[inline]
    pub const fn then<T, F: [const] FnOnce() -> T + [const] Destruct>(self, f: F) -> Option<T> {
        if self { Some(f()) } else { None }
    }

    /// 如果这个 `bool` 是 [`true`](../std/keyword.true.html)，就返回 `Ok(())`，
    /// 否则返回 `Err(err)`。
    ///
    /// 传给 `ok_or` 的参数会被立即求值（不管布尔值是 true 还是 false，参数的值都会先算出来）；如果你传的是
    /// 某个函数调用的结果，建议改用
    /// [`ok_or_else`]，它是惰性求值（等到需要时才计算）的。
    ///
    /// [`ok_or_else`]: bool::ok_or_else
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(false.ok_or(0), Err(0));
    /// assert_eq!(true.ok_or(0), Ok(()));
    /// ```
    ///
    /// ```
    /// let mut a = 0;
    /// let mut function_with_side_effects = || { a += 1; };
    ///
    /// assert!(true.ok_or(function_with_side_effects()).is_ok());
    /// assert!(false.ok_or(function_with_side_effects()).is_err());
    ///
    /// // `a` is incremented twice because the value passed to `ok_or` is
    /// // evaluated eagerly.
    /// assert_eq!(a, 2);
    /// ```
    #[stable(feature = "bool_to_result", since = "1.98.0")]
    #[rustc_const_unstable(feature = "const_bool", issue = "151531")]
    #[inline]
    pub const fn ok_or<E: [const] Destruct>(self, err: E) -> Result<(), E> {
        if self { Ok(()) } else { Err(err) }
    }

    /// 如果这个 `bool` 是 [`true`](../std/keyword.true.html)，就返回 `Ok(())`，
    /// 否则返回 `Err(f())`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// assert_eq!(false.ok_or_else(|| 0), Err(0));
    /// assert_eq!(true.ok_or_else(|| 0), Ok(()));
    /// ```
    ///
    /// ```
    /// let mut a = 0;
    ///
    /// assert!(true.ok_or_else(|| { a += 1; }).is_ok());
    /// assert!(false.ok_or_else(|| { a += 1; }).is_err());
    ///
    /// // `a` is incremented once because the closure is evaluated lazily by
    /// // `ok_or_else`.
    /// assert_eq!(a, 1);
    /// ```
    #[stable(feature = "bool_to_result", since = "1.98.0")]
    #[rustc_const_unstable(feature = "const_bool", issue = "151531")]
    #[inline]
    pub const fn ok_or_else<E, F: [const] FnOnce() -> E + [const] Destruct>(
        self,
        f: F,
    ) -> Result<(), E> {
        if self { Ok(()) } else { Err(f()) }
    }

    /// 就地切换 `self` 的值（把它变成相反的值）。
    ///
    /// - 如果 `self` 是 [`true`]，就把 `self` 设为 [`false`]。
    /// - 如果 `self` 是 [`false`]，就把 `self` 设为 [`true`]。
    ///
    /// 等价于 `value = !value`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// let mut boolean = false;
    ///
    /// boolean.toggle();
    /// assert_eq!(boolean, true);
    ///
    /// boolean.toggle();
    /// assert_eq!(boolean, false);
    /// ```
    ///
    /// [`true`]: ../std/keyword.true.html
    /// [`false`]: ../std/keyword.false.html
    #[stable(feature = "bool_toggle", since = "1.100.0")]
    #[rustc_const_stable(feature = "bool_toggle", since = "1.100.0")]
    #[inline]
    pub const fn toggle(&mut self) {
        *self = !*self;
    }

    /// 互斥的按位或（disjoint bitwise or）。计算 `self | rhs`，前提是两个值中最多只有一个为 true。
    ///
    /// 实际上，这要求 `self | rhs` 和 `self ^ rhs` 得出的
    /// 结果相同，这样在代码生成（codegen）阶段，这两种运算用哪个都行——取决于
    /// 哪个代价最小。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(disjoint_bitor)]
    ///
    /// assert_eq!(
    ///     // SAFETY: Only one, true value is passed.
    ///     unsafe { false.unchecked_disjoint_bitor(true) },
    ///     true,
    /// );
    ///
    /// assert_eq!(
    ///     // SAFETY: No true values are passed.
    ///     unsafe { false.unchecked_disjoint_bitor(false) },
    ///     false,
    /// );
    /// ```
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 如果 `self` 和 `rhs` 都为 true，就会导致未定义行为（Rust 不规定会发生什么）。
    #[unstable(feature = "disjoint_bitor", issue = "135758")]
    #[rustc_const_unstable(feature = "disjoint_bitor", issue = "135758")]
    #[must_use = "this returns the result of the operation, \
                      without modifying the original"]
    #[inline]
    pub const unsafe fn unchecked_disjoint_bitor(self, rhs: Self) -> Self {
        assert_unsafe_precondition!(
            check_language_ub,
            "bool::unchecked_disjoint_bitor cannot bitor two truths",
            (
                lhs: bool = self,
                rhs: bool = rhs,
            ) => !(lhs & rhs),
        );

        // SAFETY: Same precondition.
        unsafe { intrinsics::disjoint_bitor(self, rhs) }
    }
}
