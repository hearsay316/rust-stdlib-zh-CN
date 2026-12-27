#[rustc_doc_primitive = "bool"]
#[doc(alias = "true")]
#[doc(alias = "false")]
/// 布尔类型。
///
/// `bool` 表示一个值，它只能是 [`true`] 或 [`false`]。如果你把
/// `bool` 转换为整数，[`true`] 会是 1，[`false`] 会是 0。
///
/// # <a id="basic-usage"></a>基本用法
///
/// `bool` 实现了各种 trait，例如 [`BitAnd`]、[`BitOr`]、[`Not`] 等，
/// 它们让我们能用 `&`、`|` 和 `!` 进行布尔运算。
///
/// [`if`] 需要一个 `bool` 值作为它的条件。[`assert!`] 是
/// 测试中一个重要的宏，它检查一个表达式是否为 [`true`]，如果不是
/// 就 panic。
///
/// ```
/// let bool_val = true & false | false;
/// assert!(!bool_val);
/// ```
///
/// [`true`]: ../std/keyword.true.html
/// [`false`]: ../std/keyword.false.html
/// [`BitAnd`]: ops::BitAnd
/// [`BitOr`]: ops::BitOr
/// [`Not`]: ops::Not
/// [`if`]: ../std/keyword.if.html
///
/// # <a id="examples"></a>示例
///
/// 一个使用 `bool` 的简单例子：
///
/// ```
/// let praise_the_borrow_checker = true;
///
/// // using the `if` conditional
/// if praise_the_borrow_checker {
///     println!("oh, yeah!");
/// } else {
///     println!("what?!!");
/// }
///
/// // ... or, a match pattern
/// match praise_the_borrow_checker {
///     true => println!("keep praising!"),
///     false => println!("you should praise!"),
/// }
/// ```
///
/// 另外，由于 `bool` 实现了 [`Copy`] trait，我们
/// 不用担心移动语义（就像整数和浮点数原始类型一样）。
///
/// 现在是一个把 `bool` 转换为整数类型的例子：
///
/// ```
/// assert_eq!(true as i32, 1);
/// assert_eq!(false as i32, 0);
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "never"]
#[doc(alias = "!")]
/// `!` 类型，也叫“never”（永不）。
///
/// `!` 是典型的无值类型（uninhabited）。`!` 表示永不返回的计算的类型——
/// 也就是永远不会得到任何值的计算。
///
/// 另一种角度看，由于 `!` 没有任何值（因为它是无值类型），它是
/// 不可达代码的标记。
///
/// 例如，exit 函数被定义为返回 `!`，表示它不会正常
/// 返回（因为它会退出进程）。因此，调用 [`exit`] 之后的任何代码都
/// 是不可达的。（[`panic!`] 的原理相同。）
///
/// 类似地，[`return`]、[`break`]、[`continue`]、[`become`] 和无限 [`loop`] 表达式
/// 的类型都是 `!`，因为它们后面的代码是不可达的。
///
/// ```
/// fn meow() -> u32 {
///     let _: ! = return 123;
///     // code following the `return` is unreachable...
///     // since it returns from the function
/// }
/// ```
///
/// 上面的 `let` 绑定没有意义，但它表明 `return` 表达式的类型是 `!`。
///
/// [`return`]: ../std/keyword.return.html
/// [`break`]: ../std/keyword.break.html
/// [`continue`]: ../std/keyword.loop.html
/// [`become`]: ../std/keyword.become.html
/// [`loop`]: ../std/keyword.loop.html
/// [`exit`]: ../std/process/fn.exit.html
///
/// # <a id="never-to-any-coercion"></a>never 到任何类型的强制转换
///
/// never 类型可以强制转换为任何类型：
///
/// ```
/// fn nyaa<T>(x: !) -> T {
///     x // there is an implicit ! -> T coercion here
/// }
/// ```
///
/// 这是健全的，因为 `!` 类型的值永远不可能存在，对这样一个值的任何强制转换
/// 永远不会真正执行。
///
/// 这在 `if` 分支或 `match` 分支提前返回（或者 panic，或者陷入
/// 无限循环等）时很有用。
///
/// ```
/// fn mrrrow(option: Option<u32>) {
///     let value = match option {
///         // `x` has type `u32`
///         Some(x) => x,
///         // `return` has type `!`, which is then coerced to `u32`,
///         // allowing the `match` to pass type checking.
///         None => return,
///     };
///     // ...
/// #   _ = value;
/// }
///
/// fn miau(fallible: impl Fn() -> Result<i64, u32>) -> i64 {
///     loop {
///         let err = match fallible() {
///              Ok(res) => break res,
///              Err(err) => err,
///         };
///         // retry logic...
/// #       _ = err;
///     }
/// }
/// ```
///
/// # <a id="infallible-errors--disabling-enum-variants"></a>不会失败的错误和禁用枚举变体
///
/// never 类型还可以用来把操作标记为不会失败的。
///
/// 考虑 [`FromStr`] trait：
///
/// ```
/// trait FromStr: Sized {
///     type Err;
///     fn from_str(s: &str) -> Result<Self, Self::Err>;
/// }
/// ```
///
/// 为 [`String`] 实现这个 trait 时，我们需要为
/// [`Err`][str::FromStr::Err] 选一个类型。而由于把字符串转换成字符串永远不会产生
/// 错误，我们想向调用者保证永远不会返回 [`Err(_)`][Err]。
///
/// 一种做法是把错误类型设为 `!`。由于 never 类型没有任何值，
/// [`Result<T, !>`] 的 [`Err`] 变体也无法被构造。而且，编译器
/// 能认出这个事实，不要求你处理 [`Err`] 的情况：
///
/// ```
/// # use std::str::FromStr;
/// // we can exhaustively pattern match with just `Ok`
/// let Ok(s) = String::from_str("hello");
/// ```
///
/// 同样的做法对任何枚举都有效，不只是 [`Result`]，对任何无值类型也都有效，不只是
/// `!`：
///
/// ```
/// // An enum with no variants is an example of an uninhabited type
/// enum Void {}
///
/// enum Onomatopoeias {
///     // This variant can't be created and thus doesn't have to be matched
///     Miu(!),
///     // It doesn't matter if there are other fields,
///     // as long as at least one of them is uninhabited
///     Nya(u32, !),
///     // Other uninhabited types have the same effect as the never type
///     Mjau(Void),
///
///     // Variants without uninhabited fields have to be handled as usual of course
///     Miaow,
///     // Even though `!` is uninhabited, `Option<!>` is inhabited by the `None` variant
///     Myaaoo(Option<!>)
/// }
///
/// use Onomatopoeias::*;
///
/// _ = |x: Onomatopoeias| match x {
///     Miaow => 0,
///     Myaaoo(None) => 1,
/// };
/// ```
///
/// [`FromStr`]: str::FromStr
/// [`String`]: ../std/string/struct.String.html
/// [`Ok(_)`]: Ok
///
/// # <a id="implementing-traits-for-"></a>为 `!` 实现 trait
///
/// 乍一看，没有理由为 `!` 实现任何 trait。很多 trait 方法
/// 接受 `self` 作为参数，所以不可能在 `!` 上调用它们。
///
/// 不过，当 `!` 被用作泛型参数时，它仍然必须满足施加在
/// 它身上的任何 trait 约束。例如，如果 `T` 和 `E` 都实现了 [`Clone`]，`Result<T, E>` 就实现它。
/// 为了让 `Result<T, !>` 实现 `Clone`，`!` 也必须实现它。
///
/// 一般来说，如果一个 trait 只有接受 `self` 参数（或 `&self`，或
/// `Self` 类型的参数等）的方法，请考虑为 `!` 实现它。在这种情况下，实现是
/// 平凡的，多亏了 never 到任何类型的强制转换。例如，拿 [`Debug`] trait 来说：
///
/// ```
/// # use std::fmt;
/// # trait Debug {
/// #     fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result;
/// # }
/// impl Debug for ! {
///     fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
///         // we can dereference `self` (which has type `&!`) to get `!`,
///         // which then coerces to `fmt::Result`
///         *self
///     }
/// }
/// ```
///
/// 另一方面，一个不适合为 `!` 实现的 trait 是 [`Default`]：
///
/// ```
/// trait Default {
///     fn default() -> Self;
/// }
/// ```
///
/// 由于 `!` 没有任何值，它也没有默认值。没有有意义的
/// `default` 实现，因为它必须返回 `!`——换句话说，它需要永不返回。
/// 虽然*可以*用 `panic!` 或无限循环之类的
/// 东西写一个实现，但那没有什么用。
///
/// [`Debug`]: fmt::Debug
/// [`default()`]: Default::default
///
/// # <a id="-as-impl-trait"></a>把 `!` 用作 `impl Trait`
///
/// 在给函数做原型时，可以用 [`todo!`]（它的类型是 `!`）让不完整的
/// 代码通过类型检查：
///
/// ```
/// fn mrnjau() -> u32 {
///     todo!() // `!` coerces to `u32`
/// }
/// ```
///
/// 不过，即使 `!` 可以强制转换为任何类型，这对返回
/// `impl Trait` 的函数并不总是有效：
///
/// ```compile_fail,E0277
/// fn mjav() -> impl Iterator<Item = f32> {
///     todo!()
/// }
/// ```
/// ```text
/// error[E0277]: `!` is not an iterator
///  --> src/lib.rs:1:14
///   |
/// 1 | fn mjav() -> impl Iterator<Item = f32> {
///   |              ^^^^^^^^^^^^^^^^^^^^^^^^^ `!` is not an iterator
/// 2 |     todo!()
///   |     ------- return type was inferred to be `!` here
///   |
///   = help: the trait `Iterator` is not implemented for `!`
/// ```
///
/// 这是因为 `impl Trait` 不是一个具体类型，而是一种告诉编译器
/// 函数的返回类型被隐藏起来的方式，而关于这个被隐藏的
/// 类型，唯一可以假定的是它实现了 `Trait`。
///
/// 在这个例子中，被隐藏的返回类型被推断为 `!`，它没有实现
/// `Iterator`。一种修复方法是显式地把 `!` 转换为一个实现了这个 trait 的类型：
///
/// ```
/// fn mjav() -> impl Iterator<Item = f32> {
///     todo!() as std::iter::Empty<_>
/// }
/// ```
#[stable(feature = "never_type", since = "1.100.0")]
const _: () = ();

// Required to make auto trait impls render.
// See src/librustdoc/passes/collect_trait_impls.rs:collect_trait_impls
#[doc(hidden)]
impl ! {}

#[rustc_doc_primitive = "char"]
#[allow(rustdoc::invalid_rust_codeblocks)]
/// 字符类型。
///
/// `char` 类型表示单个字符。更准确地说，由于
/// “字符”在 Unicode 中不是一个定义良好的概念，`char` 是一个'[Unicode
/// 标量值][Unicode scalar value]'。
///
/// 本文档描述了一些方法和 trait 实现，它们在
/// `char` 类型上。由于技术原因，还有额外的、单独的
/// 文档在 [`std::char` 模块](char/index.html)中。
///
/// # <a id="validity-and-layout"></a>有效性和布局
///
/// `char` 是一个'[Unicode 标量值][Unicode scalar value]'，也就是任何不是
/// [代理码点][surrogate code point]的'[Unicode 码点][Unicode code point]'。这有一个固定的数值定义：
/// 码点在 0 到 0x10FFFF 的范围内，含两端。
/// UTF-16 使用的代理码点在 0xD800 到 0xDFFF 的范围内。
///
/// 不能构造任何不是 Unicode 标量值的 `char`，
/// 无论是作为字面量还是在运行时。违反这条规则会导致未定义行为。
///
/// ```compile_fail
/// // Each of these is a compiler error
/// ['\u{D800}', '\u{DFFF}', '\u{110000}'];
/// ```
///
/// ```should_panic
/// // Panics; from_u32 returns None.
/// char::from_u32(0xDE01).unwrap();
/// ```
///
/// ```no_run
/// // Undefined behavior
/// let _ = unsafe { char::from_u32_unchecked(0x110000) };
/// ```
///
/// Unicode 标量值也正好是可以用 UTF-8 编码的那组值。因为
/// `char` 的值是 Unicode 标量值，并且函数可以假定[传入的 `str` 值是
/// 有效的 UTF-8](primitive.str.html#invariant)，所以把任何 `char` 存进一个 `str`，或者
/// 从 `str` 中读出任何字符作为 `char`，都是安全的。
///
/// 编译器理解有效 `char` 值中间的空隙，所以在
/// 下面的例子中，这两个范围被理解为覆盖了
/// 所有可能的 `char` 值，[非穷尽的匹配][non-exhaustive match]不会产生错误。
///
/// ```
/// let c: char = 'a';
/// match c {
///     '\0' ..= '\u{D7FF}' => false,
///     '\u{E000}' ..= '\u{10FFFF}' => true,
/// };
/// ```
///
/// 所有的 Unicode 标量值都是有效的 `char` 值，但并非所有标量值都代表一个真正的
/// 字符。许多 Unicode 标量值目前没有分配给任何字符，但将来可能会
/// （“保留的”）；有些永远不会是字符（“非字符”）；有些可能被
/// 不同的用户赋予不同的含义（“私用”）。
///
/// 保证在所有平台上，`char` 和 `u32` 有相同的大小、对齐和函数调用
/// ABI。
/// ```
/// use std::alloc::Layout;
/// assert_eq!(Layout::new::<char>(), Layout::new::<u32>());
/// ```
///
/// [Unicode code point]: https://www.unicode.org/glossary/#code_point
/// [Unicode scalar value]: https://www.unicode.org/glossary/#unicode_scalar_value
/// [non-exhaustive match]: ../book/ch06-02-match.html#matches-are-exhaustive
/// [surrogate code point]: https://www.unicode.org/glossary/#surrogate_code_point
///
/// # <a id="representation"></a>表示方式
///
/// `char` 的大小总是四个字节。这和
/// 一个给定的字符作为 [`String`] 的一部分时的表示是不同的。例如：
///
/// ```
/// let v = vec!['h', 'e', 'l', 'l', 'o'];
///
/// // five elements times four bytes for each element
/// assert_eq!(20, v.len() * size_of::<char>());
///
/// let s = String::from("hello");
///
/// // five elements times one byte per element
/// assert_eq!(5, s.len() * size_of::<u8>());
/// ```
///
/// [`String`]: ../std/string/struct.String.html
///
/// 和往常一样，记住人类对“字符”的直觉可能和
/// Unicode 的定义不一致。例如，尽管看起来相似，'é'
/// 字符是一个 Unicode 码点，而 'é' 是两个 Unicode 码点：
///
/// ```
/// let mut chars = "é".chars();
/// // U+00e9: 'latin small letter e with acute'
/// assert_eq!(Some('\u{00e9}'), chars.next());
/// assert_eq!(None, chars.next());
///
/// let mut chars = "é".chars();
/// // U+0065: 'latin small letter e'
/// assert_eq!(Some('\u{0065}'), chars.next());
/// // U+0301: 'combining acute accent'
/// assert_eq!(Some('\u{0301}'), chars.next());
/// assert_eq!(None, chars.next());
/// ```
///
/// 这意味着上面第一个字符串的内容*能*放进一个
/// `char`，而第二个字符串的内容*不能*。试图用
/// 第二个字符串的内容创建一个 `char` 字面量会得到一个错误：
///
/// ```text
/// error: character literal may only contain one codepoint: 'é'
/// let c = 'é';
///         ^^^
/// ```
///
/// `char` 固定 4 字节大小的另一个含义是，
/// 按 `char` 处理最终可能会用多得多的内存：
///
/// ```
/// let s = String::from("love: ❤️");
/// let v: Vec<char> = s.chars().collect();
///
/// assert_eq!(12, size_of_val(&s[..]));
/// assert_eq!(32, size_of_val(&v[..]));
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "unit"]
#[doc(alias = "(")]
#[doc(alias = ")")]
#[doc(alias = "()")]
//
/// `()` 类型，也叫“单元”（unit）。
///
/// `()` 类型恰好有一个值 `()`，在没有
/// 其他有意义的值可以返回时使用。`()` 最
/// 常见的是隐式出现的：没有 `-> ...` 的函数隐式
/// 具有返回类型 `()`，也就是说，下面这些是等价的：
///
/// ```rust
/// fn long() -> () {}
///
/// fn short() {}
/// ```
///
/// 分号 `;` 可以用来丢弃一个
/// 表达式在块末尾的结果，使得这个表达式（以及
/// 整个块）的值为 `()`。例如，
///
/// ```rust
/// fn returns_i64() -> i64 {
///     1i64
/// }
/// fn returns_unit() {
///     1i64;
/// }
///
/// let is_i64 = {
///     returns_i64()
/// };
/// let is_unit = {
///     returns_i64();
/// };
/// ```
///
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

// Required to make auto trait impls render.
// See src/librustdoc/passes/collect_trait_impls.rs:collect_trait_impls
#[doc(hidden)]
impl () {}

#[rustc_doc_primitive = "pointer"]
#[doc(alias = "ptr")]
#[doc(alias = "*")]
#[doc(alias = "*const")]
#[doc(alias = "*mut")]
//
/// 裸的、不安全的指针，`*const T` 和 `*mut T`。
///
/// *[另请参阅 `std::ptr` 模块](ptr)。*
///
/// 在 Rust 中使用裸指针并不常见，通常只限于少数几种模式。裸指针
/// 可以是越界的、未对齐的，或者[`null`]。不过，从裸
/// 指针加载或向它存储时，它必须对给定的访问[有效][valid]并且对齐。当在裸指针上使用字段表达式、
/// 元组索引表达式或数组/切片索引表达式时，它遵循
/// [边界内指针算术][`offset`]的规则。
///
/// 用 `*ptr = data` 通过裸指针存储会对旧值调用 `drop`，所以
/// 如果类型有丢弃胶水（drop glue）并且内存还没有被初始化，就必须用 [`write`]——
/// 否则会对未初始化的内存调用 `drop`。
///
/// 用 [`null`] 和 [`null_mut`] 函数创建空指针，用
/// `*const T` 和 `*mut T` 类型的 [`is_null`] 方法检查是否为空。
/// `*const T` 和 `*mut T` 类型还定义了 [`offset`] 方法，用于
/// 指针运算。
///
/// # <a id="common-ways-to-create-raw-pointers"></a>创建裸指针的常见方式
///
/// ## <a id="1-coerce-a-reference-t-or-mutable-reference-mut-t"></a>1. 把引用（`&T`）或可变引用（`&mut T`）强制转换。
///
/// ```
/// let my_num: i32 = 10;
/// let my_num_ptr: *const i32 = &my_num;
/// let mut my_speed: i32 = 88;
/// let my_speed_ptr: *mut i32 = &mut my_speed;
/// ```
///
/// 要得到一个指向装箱值的指针，解引用这个 box：
///
/// ```
/// let my_num: Box<i32> = Box::new(10);
/// let my_num_ptr: *const i32 = &*my_num;
/// let mut my_speed: Box<i32> = Box::new(88);
/// let my_speed_ptr: *mut i32 = &mut *my_speed;
/// ```
///
/// 这不会取得原来那次分配的所有权，
/// 之后也不需要管理资源，
/// 但在这个指针的生命周期结束后你不能再用它。
///
/// ## <a id="2-consume-a-box-boxt"></a>2. 消费一个 box（`Box<T>`）。
///
/// [`into_raw`] 函数消费一个 box 并返回
/// 裸指针。它不会销毁 `T`，也不会释放任何内存。
///
/// ```
/// let my_speed: Box<i32> = Box::new(88);
/// let my_speed: *mut i32 = Box::into_raw(my_speed);
///
/// // By taking ownership of the original `Box<T>` though
/// // we are obligated to put it together later to be destroyed.
/// unsafe {
///     drop(Box::from_raw(my_speed));
/// }
/// ```
///
/// 注意这里调用 [`drop`] 是为了清楚起见——它表明
/// 我们已经用完了这个值，它应该被销毁。
///
/// ## <a id="3-create-it-using-raw"></a>3. 用 `&raw` 创建它
///
/// 除了把引用强制转换为裸指针，你还可以使用裸借用
/// 运算符 `&raw const`（用于 `*const T`）和 `&raw mut`（用于 `*mut T`）。
/// 这些运算符让你能创建指向某些字段的裸指针，这些字段你无法
/// 为其创建引用（而不导致未定义行为），例如
/// 未对齐的字段。如果涉及 packed 结构体或未初始化的
/// 内存，这可能是必要的。
///
/// ```
/// #[derive(Debug, Default, Copy, Clone)]
/// #[repr(C, packed)]
/// struct S {
///     aligned: u8,
///     unaligned: u32,
/// }
/// let s = S::default();
/// let p = &raw const s.unaligned; // not allowed with coercion
/// ```
///
/// ## <a id="4-get-it-from-c"></a>4. 从 C 得到它。
///
/// ```
/// # mod libc {
/// # pub unsafe fn malloc(_size: usize) -> *mut core::ffi::c_void { core::ptr::NonNull::dangling().as_ptr() }
/// # pub unsafe fn free(_ptr: *mut core::ffi::c_void) {}
/// # }
/// # #[cfg(false)]
/// #[allow(unused_extern_crates)]
/// extern crate libc;
///
/// unsafe {
///     let my_num: *mut i32 = libc::malloc(size_of::<i32>()) as *mut i32;
///     if my_num.is_null() {
///         panic!("failed to allocate memory");
///     }
///     libc::free(my_num as *mut core::ffi::c_void);
/// }
/// ```
///
/// 通常你不会真的在 Rust 中使用 `malloc` 和 `free`，
/// 但 C API 一般会给出很多指针，所以是 Rust 中裸指针的一个
/// 常见来源。
///
/// [`null`]: ptr::null
/// [`null_mut`]: ptr::null_mut
/// [`is_null`]: pointer::is_null
/// [`offset`]: pointer::offset
/// [`into_raw`]: ../std/boxed/struct.Box.html#method.into_raw
/// [`write`]: ptr::write
/// [valid]: ptr#safety
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "array"]
#[doc(alias = "[]")]
#[doc(alias = "[T;N]")] // unfortunately, rustdoc doesn't have fuzzy search for aliases
#[doc(alias = "[T; N]")]
/// 一个固定大小的数组，记作 `[T; N]`，对应元素类型 `T`，以及
/// 非负的编译期常量大小 `N`。
///
/// 创建数组有两种语法形式：
///
/// * 一个列出每个元素的列表，即 `[x, y, z]`。
/// * 一个重复表达式 `[expr; N]`，其中 `N` 是 `expr` 在数组中重复的次数。`expr` 必须是：
///
///   * 一个实现了 [`Copy`] trait 的类型的值
///   * 一个 `const` 值
///
/// 注意，`[expr; 0]` 是允许的，它产生一个空数组。
/// 不过，这仍会求值 `expr`，并立刻丢弃得到的值，所以
/// 要注意副作用。
///
/// *任意*大小的数组都实现下面的 trait，前提是元素类型允许：
///
/// - [`Copy`]
/// - [`Clone`]
/// - [`Debug`]
/// - [`IntoIterator`]（为 `[T; N]`、`&[T; N]` 和 `&mut [T; N]` 实现）
/// - [`PartialEq`], [`PartialOrd`], [`Eq`], [`Ord`]
/// - [`Hash`]
/// - [`AsRef`], [`AsMut`]
/// - [`Borrow`], [`BorrowMut`]
///
/// 大小从 0 到 32（含）的数组实现 [`Default`] trait，
/// 前提是元素类型允许。作为一种权宜之计，trait 实现是
/// 静态生成的，最多到大小 32。
///
/// 大小从 1 到 12（含）的数组实现 [`From<Tuple>`]，其中 `Tuple`
/// 是长度合适的同构[元组][prim@tuple]。
///
/// 数组会强制转换为[切片（`[T]`）][slice]，所以切片方法可以在
/// 数组上调用。实际上，这提供了处理数组的大部分 API。
///
/// 切片有动态大小，不会强制转换为数组。请改用
/// `slice.try_into().unwrap()` 或 `<ArrayType>::try_from(slice).unwrap()`。
///
/// 数组的 `try_from(slice)` 实现（以及对应的 `slice.try_into()`
/// 数组实现）在输入切片长度和结果
/// 数组长度相同时成功。当优化器能容易地确定
/// 切片长度时，它们的优化效果特别好，例如 `<[u8; 4]>::try_from(&slice[4..8]).unwrap()`。数组实现了
/// [TryFrom](crate::convert::TryFrom)，返回：
///
/// - `[T; N]` 从切片的元素复制
/// - `&[T; N]` 引用原来切片的元素
/// - `&mut [T; N]` 引用原来切片的元素
///
/// 你可以用[切片模式][slice pattern]把元素移出数组。如果你只想要
/// 一个元素，请看 [`mem::replace`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// let mut array: [i32; 3] = [0; 3];
///
/// array[1] = 1;
/// array[2] = 2;
///
/// assert_eq!([1, 2], &array[1..]);
///
/// // This loop prints: 0 1 2
/// for x in array {
///     print!("{x} ");
/// }
/// ```
///
/// 你也可以遍历对数组元素的引用：
///
/// ```
/// let array: [i32; 3] = [0; 3];
///
/// for x in &array { }
/// ```
///
/// 你可以用 `<ArrayType>::try_from(slice)` 或 `slice.try_into()` 从切片
/// 得到一个数组：
///
/// ```
/// let bytes: [u8; 3] = [1, 0, 2];
/// assert_eq!(1, u16::from_le_bytes(<[u8; 2]>::try_from(&bytes[0..2]).unwrap()));
/// assert_eq!(512, u16::from_le_bytes(bytes[1..3].try_into().unwrap()));
/// ```
///
/// 你可以用[切片模式][slice pattern]把元素移出数组：
///
/// ```
/// fn move_away(_: String) { /* Do interesting things. */ }
///
/// let [john, roa] = ["John".to_string(), "Roa".to_string()];
/// move_away(john);
/// move_away(roa);
/// ```
///
/// 数组可以从长度合适的同构元组创建：
///
/// ```
/// let tuple: (u32, u32, u32) = (1, 2, 3);
/// let array: [u32; 3] = tuple.into();
/// ```
///
/// # <a id="editions"></a>Edition
///
/// 在 Rust 1.53 之前，数组没有按值实现 [`IntoIterator`]，所以方法调用
/// `array.into_iter()` 会自动引用成一个[切片迭代器](slice::iter)。目前，旧的
/// 行为在 Rust 的 2015 和 2018 edition 中为了兼容性被保留了下来，忽略了
/// 按值的 [`IntoIterator`]。将来，2015 和 2018 edition 上的行为
/// 可能会被改成和后来的 edition 的行为一致。
///
/// ```rust,edition2018
/// // Rust 2015 and 2018:
///
/// # #![allow(array_into_iter)] // override our `deny(warnings)`
/// let array: [i32; 3] = [0; 3];
///
/// // This creates a slice iterator, producing references to each value.
/// for item in array.into_iter().enumerate() {
///     let (i, x): (usize, &i32) = item;
///     println!("array[{i}] = {x}");
/// }
///
/// // The `array_into_iter` lint suggests this change for future compatibility:
/// for item in array.iter().enumerate() {
///     let (i, x): (usize, &i32) = item;
///     println!("array[{i}] = {x}");
/// }
///
/// // You can explicitly iterate an array by value using `IntoIterator::into_iter`
/// for item in IntoIterator::into_iter(array).enumerate() {
///     let (i, x): (usize, i32) = item;
///     println!("array[{i}] = {x}");
/// }
/// ```
///
/// 从 2021 edition 开始，`array.into_iter()` 正常使用 `IntoIterator` 按值
/// 迭代，而按引用迭代应该像之前的 edition 那样使用 `iter()`。
///
/// ```rust,edition2021
/// // Rust 2021:
///
/// let array: [i32; 3] = [0; 3];
///
/// // This iterates by reference:
/// for item in array.iter().enumerate() {
///     let (i, x): (usize, &i32) = item;
///     println!("array[{i}] = {x}");
/// }
///
/// // This iterates by value:
/// for item in array.into_iter().enumerate() {
///     let (i, x): (usize, i32) = item;
///     println!("array[{i}] = {x}");
/// }
/// ```
///
/// 将来的语言版本可能会开始把 2015 和 2018 edition 上的 `array.into_iter()`
/// 语法当作和 2021 edition 上一样来处理。所以使用
/// 这些较旧 edition 的代码在编写时仍应考虑到这个变化，以
/// 防止将来被破坏。要做到这一点，最安全的方式是
/// 避免在这些 edition 上使用 `into_iter` 语法。如果更新 edition 不可行/
/// 不想要，还有多种替代方案：
/// * 使用 `iter`，等价于旧的行为，创建引用
/// * 使用 [`IntoIterator::into_iter`]，等价于 2021 之后的行为（Rust 1.53+）
/// * 把 `for ... in array.into_iter() {` 替换为 `for ... in array {`，
///   等价于 2021 之后的行为（Rust 1.53+）
///
/// ```rust,edition2018
/// // Rust 2015 and 2018:
///
/// let array: [i32; 3] = [0; 3];
///
/// // This iterates by reference:
/// for item in array.iter() {
///     let x: &i32 = item;
///     println!("{x}");
/// }
///
/// // This iterates by value:
/// for item in IntoIterator::into_iter(array) {
///     let x: i32 = item;
///     println!("{x}");
/// }
///
/// // This iterates by value:
/// for item in array {
///     let x: i32 = item;
///     println!("{x}");
/// }
///
/// // IntoIter can also start a chain.
/// // This iterates by value:
/// for item in IntoIterator::into_iter(array).enumerate() {
///     let (i, x): (usize, i32) = item;
///     println!("array[{i}] = {x}");
/// }
/// ```
///
/// [slice]: prim@slice
/// [`Debug`]: fmt::Debug
/// [`Hash`]: hash::Hash
/// [`Borrow`]: borrow::Borrow
/// [`BorrowMut`]: borrow::BorrowMut
/// [slice pattern]: ../reference/patterns.html#slice-patterns
/// [`From<Tuple>`]: convert::From
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "slice"]
#[doc(alias = "[")]
#[doc(alias = "]")]
#[doc(alias = "[]")]
/// 对连续序列 `[T]` 的一个动态大小的视图。
///
/// 这里的“连续”意思是元素的排列方式使得每个元素与相邻元素的
/// 距离都相同。
///
/// *[另请参阅 `std::slice` 模块](crate::slice)。*
///
/// 切片是对一块内存的视图，由一个指针和一个
/// 长度表示。
///
/// ```
/// // slicing a Vec
/// let vec = vec![1, 2, 3];
/// let int_slice = &vec[..];
/// // coercing an array to a slice
/// let str_slice: &[&str] = &["one", "two", "three"];
/// ```
///
/// 切片要么是可变的，要么是共享的。共享切片的类型是 `&[T]`，
/// 而可变切片的类型是 `&mut [T]`，其中 `T` 表示元素
/// 类型。例如，你可以修改可变切片所指向的那块
/// 内存：
///
/// ```
/// let mut x = [1, 2, 3];
/// let x = &mut x[..]; // Take a full slice of `x`.
/// x[1] = 7;
/// assert_eq!(x, &[1, 7, 3]);
/// ```
///
/// 可以用空的范围（包括 `slice.len()..slice.len()`）来切出切片的空子范围：
/// ```
/// let x = [1, 2, 3];
/// let empty = &x[0..0];   // subslice before the first element
/// assert_eq!(empty, &[]);
/// let empty = &x[..0];    // same as &x[0..0]
/// assert_eq!(empty, &[]);
/// let empty = &x[1..1];   // empty subslice in the middle
/// assert_eq!(empty, &[]);
/// let empty = &x[3..3];   // subslice after the last element
/// assert_eq!(empty, &[]);
/// let empty = &x[3..];    // same as &x[3..3]
/// assert_eq!(empty, &[]);
/// ```
///
/// 不允许使用下界大于 `slice.len()` 的子范围：
/// ```should_panic
/// let x = vec![1, 2, 3];
/// let _ = &x[4..4];
/// ```
///
/// 由于切片存储了它们所引用序列的长度，所以它们的大小是指向
/// [`Sized`](marker/trait.Sized.html) 类型的指针的两倍。
/// 另请参阅 reference 中关于
/// [动态大小类型](../reference/dynamically-sized-types.html)的部分。
///
/// ```
/// # use std::rc::Rc;
/// let pointer_size = size_of::<&u8>();
/// assert_eq!(2 * pointer_size, size_of::<&[u8]>());
/// assert_eq!(2 * pointer_size, size_of::<*const [u8]>());
/// assert_eq!(2 * pointer_size, size_of::<Box<[u8]>>());
/// assert_eq!(2 * pointer_size, size_of::<Rc<[u8]>>());
/// ```
///
/// ## <a id="trait-implementations-1"></a>trait 实现
///
/// 如果元素类型实现了某个 trait，一些 trait 就会为切片实现
/// 该 trait。这包括 [`Eq`]、[`Hash`] 和 [`Ord`]。
///
/// ## <a id="iteration"></a>迭代
///
/// 切片实现了 `IntoIterator`。迭代器产出指向切片
/// 元素的引用。
///
/// ```
/// let numbers: &[i32] = &[0, 1, 2];
/// for n in numbers {
///     println!("{n} is a number!");
/// }
/// ```
///
/// 可变切片产出指向元素的可变引用：
///
/// ```
/// let mut scores: &mut [i32] = &mut [7, 8, 9];
/// for score in scores {
///     *score += 1;
/// }
/// ```
///
/// 这个迭代器产出指向切片元素的可变引用，所以虽然
/// 切片的元素类型是 `i32`，但迭代器的元素类型是
/// `&mut i32`。
///
/// * [`.iter`] 和 [`.iter_mut`] 是返回默认
///   迭代器的显式方法。
/// * 其他返回迭代器的方法有 [`.split`]、[`.splitn`]、
///   [`.chunks`]、[`.windows`] 等。
///
/// [`Hash`]: core::hash::Hash
/// [`.iter`]: slice::iter
/// [`.iter_mut`]: slice::iter_mut
/// [`.split`]: slice::split
/// [`.splitn`]: slice::splitn
/// [`.chunks`]: slice::chunks
/// [`.windows`]: slice::windows
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "str"]
/// 字符串切片。
///
/// *[另请参阅 `std::str` 模块](crate::str)。*
///
/// `str` 类型，也叫“字符串切片”，是最原始的字符串
/// 类型。它通常以借用的形式 `&str` 出现。它也是字符串字面量
/// 的类型，即 `&'static str`。
///
/// # <a id="basic-usage"></a>基本用法
///
/// 字符串字面量是字符串切片：
///
/// ```
/// let hello_world = "Hello, World!";
/// ```
///
/// 这里我们声明了一个用字符串字面量初始化的字符串切片。
/// 字符串字面量具有静态生命周期，这意味着字符串 `hello_world`
/// 保证在整个程序运行期间都有效。
/// 我们也可以显式地指定 `hello_world` 的生命周期：
///
/// ```
/// let hello_world: &'static str = "Hello, world!";
/// ```
///
/// # <a id="representation"></a>表示方式
///
/// `&str` 由两个部分组成：一个指向某些字节的指针，以及一个
/// 长度。你可以用 [`as_ptr`] 和 [`len`] 方法查看它们：
///
/// ```
/// use std::slice;
/// use std::str;
///
/// let story = "Once upon a time...";
///
/// let ptr = story.as_ptr();
/// let len = story.len();
///
/// // story has nineteen bytes
/// assert_eq!(19, len);
///
/// // We can re-build a str out of ptr and len. This is all unsafe because
/// // we are responsible for making sure the two components are valid:
/// let s = unsafe {
///     // First, we build a &[u8]...
///     let slice = slice::from_raw_parts(ptr, len);
///
///     // ... and then convert that slice into a string slice
///     str::from_utf8(slice)
/// };
///
/// assert_eq!(s, Ok(story));
/// ```
///
/// [`as_ptr`]: str::as_ptr
/// [`len`]: str::len
///
/// 注意：这个例子展示了 `&str` 的内部情况。`unsafe` 不应该
/// 在正常情况下被用来获取字符串切片。请改用 `as_str`
/// 来代替。
///
/// # <a id="invariant"></a>不变量
///
/// Rust 库可以假定字符串切片总是有效的 UTF-8。
///
/// 构造一个非 UTF-8 的字符串切片不会立即导致未定义行为，但任何
/// 在字符串切片上调用的函数都可以假定它是有效的 UTF-8，这意味着非 UTF-8 字符串
/// 切片可能在以后导致未定义行为。
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "tuple"]
#[doc(alias = "(")]
#[doc(alias = ")")]
#[doc(alias = "()")]
//
/// 一个有限的异构序列，`(T, U, ..)`。
///
/// 让我们依次介绍这两个特点：
///
/// 元组是*有限的*。换句话说，元组有长度。下面是一个长度
/// 为 `3` 的元组：
///
/// ```
/// ("hello", 5, 'c');
/// ```
///
/// “长度”在这里有时也叫“元数”（arity）；每个长度
/// 不同的元组都是不同的、独立的类型。
///
/// 元组是*异构的*。这意味着元组的每个元素都可以
/// 有不同的类型。上面那个元组的类型是：
///
/// ```
/// # let _:
/// (&'static str, i32, char)
/// # = ("hello", 5, 'c');
/// ```
///
/// 元组是一个*序列*。这意味着可以通过位置来访问它们；
/// 这叫作“元组索引”，它看起来像这样：
///
/// ```rust
/// let tuple = ("hello", 5, 'c');
///
/// assert_eq!(tuple.0, "hello");
/// assert_eq!(tuple.1, 5);
/// assert_eq!(tuple.2, 'c');
/// ```
///
/// 元组的顺序性质也适用于它对各种
/// trait 的实现。例如，在 [`PartialOrd`] 和 [`Ord`] 中，元素会被
/// 按顺序比较，直到找到第一对不相等的元素。
///
/// 关于元组的更多内容，请看[书](../book/ch03-02-data-types.html#the-tuple-type)。
///
// Hardcoded anchor in src/librustdoc/html/format.rs
// linked to as `#trait-implementations-1`
/// # <a id="trait-implementations-1"></a>trait 实现
///
/// 在这篇文档中，简写 `(T₁, T₂, …, Tₙ)` 用来表示长度各异的
/// 元组。使用这个简写时，对 `T` 表达的任何 trait 约束都独立地适用于
/// 元组的每个元素。注意这只是一种方便的记法，用来避免重复的
/// 文档，并不是合法的 Rust 语法。
///
/// 由于 Rust 类型系统的一个临时限制，下面的 trait 只在
/// 元数为 12 或更少的元组上实现。将来这可能改变：
///
/// * [`PartialEq`]
/// * [`Eq`]
/// * [`PartialOrd`]
/// * [`Ord`]
/// * [`Debug`]
/// * [`Default`]
/// * [`Hash`]
/// * [`From<[T; N]>`][from]
///
/// [from]: convert::From
/// [`Debug`]: fmt::Debug
/// [`Hash`]: hash::Hash
///
/// 下面的 trait 为任意长度的元组实现。这些 trait 的
/// 实现是由编译器自动生成的，所以不受
/// 缺失的语言特性限制。
///
/// * [`Clone`]
/// * [`Copy`]
/// * [`Send`]
/// * [`Sync`]
/// * [`Unpin`]
/// * [`UnwindSafe`]
/// * [`RefUnwindSafe`]
///
/// [`UnwindSafe`]: panic::UnwindSafe
/// [`RefUnwindSafe`]: panic::RefUnwindSafe
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// let tuple = ("hello", 5, 'c');
///
/// assert_eq!(tuple.0, "hello");
/// ```
///
/// 当你想返回不止
/// 一个值时，元组经常被用作返回类型：
///
/// ```
/// fn calculate_point() -> (i32, i32) {
///     // Don't do a calculation, that's not the point of the example
///     (4, 5)
/// }
///
/// let point = calculate_point();
///
/// assert_eq!(point.0, 4);
/// assert_eq!(point.1, 5);
///
/// // Combining this with patterns can be nicer.
///
/// let (x, y) = calculate_point();
///
/// assert_eq!(x, 4);
/// assert_eq!(y, 5);
/// ```
///
/// 同构元组可以从长度合适的数组创建：
///
/// ```
/// let array: [u32; 3] = [1, 2, 3];
/// let tuple: (u32, u32, u32) = array.into();
/// ```
///
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

// Required to make auto trait impls render.
// See src/librustdoc/passes/collect_trait_impls.rs:collect_trait_impls
#[doc(hidden)]
impl<T> (T,) {}

#[rustc_doc_primitive = "f16"]
#[doc(alias = "half")]
/// 16 位浮点类型（具体来说，是 IEEE 754-2008 中定义的“binary16”类型）。
///
/// 这个类型和 [`prim@f32`] 非常相似，但精度较低，因为它使用的位数只有它的
/// 一半。更多信息请看[`f32` 的文档](prim@f32)或[维基百科上关于半精度
/// 值的文章][wikipedia]了解更多信息。
///
/// 注意，如果不启用额外的目标平台特性，大多数常见的平台都不会在硬件上支持 `f16`，
/// 一个显著的例外是 Apple Silicon（也叫 M1、M2 等）处理器。
/// 在 x86/x86-64 上的硬件支持需要 avx512fp16 或 avx10.1 特性，而 RISC-V 需要
/// Zfh，Arm/AArch64 需要 FEAT_FP16。通常，后备实现会使用 `f32`
/// 硬件（如果存在），并在进行数学运算时在 `f16` 和 `f32` 之间转换。
///
/// *[另请参阅 `std::f16::consts` 模块](crate::f16::consts)。*
///
/// [wikipedia]: https://en.wikipedia.org/wiki/Half-precision_floating-point_format
#[unstable(feature = "f16", issue = "116909")]
const _: () = ();

#[rustc_doc_primitive = "f32"]
#[doc(alias = "single")]
/// 32 位浮点类型（具体来说，是 IEEE 754-2008 中定义的“binary32”类型）。
///
/// 这个类型可以表示范围很广的十进制数，例如 `3.5`、`27`、
/// `-113.75`、`0.0078125`、`34359738368`、`0`、`-1`。所以和整数类型
/// （例如 `i32`）不同，浮点类型也可以表示非整数
/// 的数。
///
/// 不过，能够表示这么广范围的数是以
/// 精度为代价的：浮点数只能表示一部分实数，
/// 用浮点数进行的计算会舍入到附近的一个可表示数。例如，
/// `5.0` 和 `1.0` 可以精确地表示为 `f32`，但 `1.0 / 5.0` 的结果是
/// `0.20000000298023223876953125`，因为 `0.2` 不能精确地表示
/// 为 `f32`。不过注意，用 `println` 及其同类函数打印浮点数
/// 通常会丢弃无意义的数字：`println!("{}", 1.0f32 / 5.0f32)` 会
/// 打印 `0.2`。
///
/// 此外，`f32` 可以表示一些特殊的值：
///
/// - −0.0：IEEE 754 浮点数有一个指示符号的位，所以 −0.0 是一个
///   可能的值。在比较时 −0.0 = +0.0，但浮点运算可以
///   把符号位带过算术运算。这意味着 −0.0 × +0.0 得到 −0.0，并且
///   一个负数舍入到比浮点数能表示的值更小的值时也会得到 −0.0。
/// - [∞](#associatedconstant.INFINITY) 和
///   [−∞](#associatedconstant.NEG_INFINITY)：这些值来自像
///   `1.0 / 0.0` 这样的计算。
/// - [NaN（not a number，非数字）](#associatedconstant.NAN)：这个值来自
///   像 `(-1.0).sqrt()` 这样的计算。NaN 有一些可能出乎意料的
///   行为：
///   - 它不等于任何浮点数，包括它自己！这就是 `f32`
///     不实现 `Eq` trait 的原因。
///   - 它也不小于也不大于任何浮点数，这使得
///     无法用默认的比较操作进行排序，这就是
///     `f32` 不实现 `Ord` trait 的原因。
///   - 它还被认为具有*传染性*，因为几乎所有有一个
///     操作数是 NaN 的计算也会得到 NaN。本
///     页的说明只有在偏离了这个默认
///     行为时才会明确记录对 NaN 操作数的行为。
///   - 最后，有多种位模式被认为是 NaN。
///     Rust 目前不保证 NaN 的位模式在算术运算中
///     被保留，也不保证它们是
///     可移植的，甚至不保证是完全确定的！这意味着在检查位模式时可能有一些
///     出人意料的结果，
///     因为相同的计算可能产生位模式不同的 NaN。
///     这也影响 NaN 的符号：对 NaN 检查 `is_sign_positive` 或 `is_sign_negative`
///     是遇到这些出人意料结果的最常见方式。
///     （检查 `x >= 0.0` 或 `x <= 0.0` 可以避免这些意外，但也要注意负零/正零
///     是如何被处理的。）
///     关于 NaN 的位模式到底保证了什么，请看下面的一节。
///
/// 当对这个类型执行基本运算（加法、减法、乘法、
/// 除法或平方根）时，结果会按照
/// IEEE 754-2008 中定义的 roundTiesToEven（就近舍入，平局取偶）方向舍入。这意味着：
///
/// - 如果存在唯一一个最接近真实值的可表示值，
///   结果就是它。这包括[次正规][subnormal]数；
///   它们不会被冲刷成零（flushed to zero）。
/// - 如果真实值正好在两个可表示值的正中间，
///   结果是二进制最低位为偶数的那个。
/// - 如果真实值的大小 ≥ `f32::MAX` + 2<sup>(`f32::MAX_EXP` −
///   `f32::MANTISSA_DIGITS` − 1)</sup>，结果是 ∞ 或 −∞（保留
///   真实值的符号）。
/// - 如果和的结果正好等于零，结果是 +0.0，除非
///   两个参数都是负数，那么结果是 -0.0。减法 `a - b`
///   被看作和 `a + (-b)`。
///
/// 注意，Rust 不支持 IEEE 状态标志（例如 inexact、underflow、overflow）。
/// 没有办法从 Rust 代码中读取这些标志，而使用内联汇编
/// 或外来语言代码直接从硬件读取它们会产生未指定的结果。
///
/// 关于浮点数的更多信息，请看 [Wikipedia][wikipedia]。
///
/// [subnormal]: https://en.wikipedia.org/wiki/Subnormal_number
///
/// *[另请参阅 `std::f32::consts` 模块](crate::f32::consts)。*
///
/// [wikipedia]: https://en.wikipedia.org/wiki/Single-precision_floating-point_format
///
/// # <a id="nan-bit-patterns"></a>NaN 位模式
///
/// 本节定义浮点运算可能返回的 NaN 位模式。
///
/// 一个浮点 NaN 值的位模式由以下部分定义：
/// - 一个符号位。
/// - 一个 quiet/signaling（安静/信号）位。Rust 假定 quiet/signaling 位为 `1` 表示
///   静默 NaN（quiet NaN，QNaN），值为 `0` 表示信号 NaN（signaling NaN，SNaN）。
///   在下文中我们就把它叫作“quiet 位”。
/// - 一个载荷（payload），它构成了有效数字（significand，也就是尾数 mantissa）中除
///   quiet 位以外的其余部分。
///
/// NaN 值的规则在*算术*运算和*非算术*（或“按位”）
/// 运算之间是不同的。非算术运算有一元 `-`、`abs`、`copysign`、`signum`、
/// `{to,from}_bits`、`{to,from}_{be,le,ne}_bytes` 和 `is_sign_{positive,negative}`。这些
/// 运算保证精确保留输入的位模式，只是可能会
/// 改变符号位。
///
/// 当算术运算返回 NaN 值时，适用以下规则：
/// - 结果的符号是不确定的（non-deterministic）。
/// - quiet 位和载荷从下面的选项集合中
///   不确定地选取：
///
///   - **首选 NaN**：quiet 位被置为 1，载荷全为零。
///   - **安静化 NaN 传播**：quiet 位被置为 1，载荷从任何
///     是 NaN 的输入操作数复制而来。如果输入和输出的载荷大小不同（也就是对于
///     `as` 转换），那么
///     - 如果输出比输入小，载荷的低位会被丢弃。
///     - 如果输出比输入大，载荷的低位
///       会用 0 填充。
///   - **不变 NaN 传播**：quiet 位和载荷从任何
///     是 NaN 的输入操作数复制而来。如果输入和输出的大小不同（也就是对于 `as` 转换），
///     适用和“安静化 NaN 传播”相同的规则，但有一点需要注意：如果输出比
///     输入小，丢弃低位可能导致载荷为 0；载荷为 0 对于
///     信号 NaN 来说是不可能的（全 0 的有效数字编码的是无穷大），所以对某些输入
///     不可能发生不变 NaN 传播。
///   - **目标平台特有的 NaN**：quiet 位被置为 1，载荷从一个目标平台特有的
///     “额外”可能 NaN 载荷集合中选取。这个集合可能取决于输入操作数的值。
///     关于这个集合在各种目标平台上包含的具体 NaN，请看下面的表。
///
/// 特别是，如果所有输入 NaN 都是安静的（或者没有输入 NaN），那么输出 NaN
/// 肯定是安静的。信号 NaN 输出只可能在它作为输入
/// 值提供时出现。同样，如果所有输入 NaN 都是首选的（或者没有输入 NaN）并且目标平台
/// 没有任何“额外”NaN 载荷，那么输出 NaN 保证是首选的。
///
/// 这个不确定的选择发生在运算执行的时候；也就是说，产生
/// NaN 的浮点运算的结果是一个稳定的位模式（多次查看这些位
/// 会得到一致的结果），但用相同的输入运行同一个运算两次
/// 可能产生不同的结果。
///
/// 这些保证和 IEEE 754 的保证相比既不强也不弱：IEEE 754 保证
/// 运算永远不会返回信号 NaN，而像
/// `SNAN * 1.0` 这样的运算在 Rust 中可能返回信号 NaN。反过来，IEEE 754 完全没有
/// 说明会返回哪个静默 NaN，而 Rust 把可能结果的集合限制为
/// 上面列出的那些。
///
/// 除非另有说明，同样的规则也适用于其他库函数
/// （例如 `min`、`minimum`、`max`、`maximum`）返回的 NaN；它们语义的其他方面以及它们对应哪个 IEEE 754
/// 运算，都在各个函数的文档中说明。
///
/// 当在 `const` 上下文中执行算术浮点运算时，同样的规则
/// 适用：对于会返回上面描述的哪种 NaN 位模式，没有任何
/// 保证。结果不必和在运行时执行相同代码时
/// 发生的情况一致，并且结果可能随编译器版本和标志等因素而变化。
///
/// ### <a id="target-specific-extra-nan-values"></a>目标平台特有的“额外”NaN 值
// FIXME: Is there a better place to put this?
///
/// | `target_arch` | 这个平台上可能的额外载荷 |
/// |---------------|------------------------------------------|
// Sorted alphabetically
/// | `aarch64`, `arm`, `arm64ec`, `loongarch64`, `powerpc`（除了当 `target_abi = "spe"` 时）, `powerpc64`, `riscv32`, `riscv64`, `s390x`, `x86`, `x86_64` | 无 |
/// | `nvptx64` | 所有载荷 |
/// | `sparc`, `sparc64` | 全 1 载荷 |
/// | `wasm32`, `wasm64` | 如果所有输入 NaN 都是全零载荷的静默 NaN：无。<br> 否则：所有载荷。 |
///
/// 对于不在此表中的目标平台，所有载荷都是可能的。
///
/// # <a id="algebraic-operators"></a>代数运算符
///
/// `a.algebraic_*(b)` 形式的代数运算符允许编译器
/// 使用实数的所有通常的代数性质来优化浮点运算——
/// 尽管这些性质*不*适用于浮点数。
/// 这可以带来很大的性能提升，因为它可能解锁向量化。
///
/// 确切的优化集合未指定，但通常允许合并运算、
/// 根据数学性质重新排列一系列运算、在除法和
/// 倒数乘法之间转换，以及忽略零的符号。这意味着
/// 基本运算的结果可能有未定义的精度，而“非数学”值
/// （例如 NaN、+/-Inf 或 -0.0）可能以意外的方式表现，但这些运算
/// 永远不会导致未定义行为。
///
/// 代数运算是不确定的。这意味着即使在一次程序运行中，用相同输入
/// 调用两次这样的运算也可能产生不同的结果。对于
/// 单个运算的结果没有任何保证，只保证它们产生*某个*
/// 有效的浮点值。**不安全代码绝不能为了健全性而依赖返回值的任何
/// 性质。**不过，实现通常会尽最大努力在
/// 性能和结果精度之间选择一个合理的折中。
///
/// 例如：
///
/// ```
/// # #![allow(unused_assignments)]
/// # let mut x: f32 = 0.0;
/// # let a: f32 = 1.0;
/// # let b: f32 = 2.0;
/// # let c: f32 = 3.0;
/// # let d: f32 = 4.0;
/// x = a.algebraic_add(b).algebraic_add(c).algebraic_add(d);
/// ```
///
/// 可能被改写为：
///
/// ```
/// # #![allow(unused_assignments)]
/// # let mut x: f32 = 0.0;
/// # let a: f32 = 1.0;
/// # let b: f32 = 2.0;
/// # let c: f32 = 3.0;
/// # let d: f32 = 4.0;
/// x = ((a + b) + c) + d; // As written
/// x = (a + c) + (b + d); // Reordered to shorten critical path and enable vectorization
/// ```
///
/// 下面的例子演示了这种不确定性：
///
/// ```
/// # #![allow(unused_assignments)]
/// # let a: f32 = 1.0;
/// # let b: f32 = 2.0;
/// let x1 = a.algebraic_add(b);
/// let x2 = a.algebraic_add(b);
/// assert_eq!(x1.to_bits(), x1.to_bits()); // this is guaranteed
/// # if false {
/// assert_eq!(x1.to_bits(), x2.to_bits()); // but this may fail
/// assert!(!x2.is_nan()); // this may also fail, even if there was no NaN input
/// # }
/// ```
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "f64"]
#[doc(alias = "double")]
/// 64 位浮点类型（具体来说，是 IEEE 754-2008 中定义的“binary64”类型）。
///
/// 这个类型和 [`prim@f32`] 非常相似，但精度更高，因为它使用的位数是它的两倍。
/// 更多信息请看[`f32` 的文档](prim@f32)或[维基百科上关于双精度
/// 值的文章][wikipedia]。
///
/// *[另请参阅 `std::f64::consts` 模块](crate::f64::consts)。*
///
/// [wikipedia]: https://en.wikipedia.org/wiki/Double-precision_floating-point_format
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "f128"]
#[doc(alias = "quad")]
/// 128 位浮点类型（具体来说，是 IEEE 754-2008 中定义的“binary128”类型）。
///
/// 这个类型和 [`prim@f32`] 与 [`prim@f64`] 非常相似，但精度更高，因为它使用的
/// 位数是 `f64` 的两倍。更多信息请看[`f32` 的文档](prim@f32)或[维基百科上关于
/// 四精度值的文章][wikipedia]。
///
/// 注意，如果不启用目标平台特有的特性，没有任何平台有 `f128` 的硬件支持，
/// 因为对于所有指令集架构，`f128` 都被认为是可选特性。只有 Power ISA
/// （“PowerPC”）和 RISC-V（通过 Q 扩展）指定了它，并且只有某些微架构
/// 真正实现了它。对于 x86-64 和 AArch64，ISA 支持甚至没有被指定，所以它永远
/// 是一个显著慢于 `f64` 的软件实现。
///
/// _注意：`f128` 的支持是不完整的。许多平台将无法链接数学函数。特别地，在
/// x86 上，这些函数确实能链接，但它们的结果总是不正确的。_
///
/// *[另请参阅 `std::f128::consts` 模块](crate::f128::consts)。*
///
/// [wikipedia]: https://en.wikipedia.org/wiki/Quadruple-precision_floating-point_format
#[unstable(feature = "f128", issue = "116909")]
const _: () = ();

#[rustc_doc_primitive = "i8"]
//
/// 8 位有符号整数类型。
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "i16"]
//
/// 16 位有符号整数类型。
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "i32"]
//
/// 32 位有符号整数类型。
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "i64"]
//
/// 64 位有符号整数类型。
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "i128"]
//
/// 128 位有符号整数类型。
///
/// # <a id="abi-compatibility"></a>ABI 兼容性
///
/// Rust 的 `i128` 预期在类型可用的平台上和 C 的 `__int128` ABI 兼容，
/// 这包括大多数 64 位架构。如果有任何未指定
/// `__int128` 的平台被更新以引入它，那么相关目标平台上 Rust `i128` 的 ABI 将被改变
/// 以匹配。
///
/// 重要的是要注意，在 C 中，`__int128` *不*等同于 `_BitInt(128)`，并且这两种
/// 类型允许有不同的 ABI。特别地，在 x86 上，`__int128` 和 `_BitInt(128)`
/// 不使用相同的对齐。`i128` 的意图是始终匹配 `__int128`，而不会
/// 试图在没有 `__int128` 的平台上匹配 `_BitInt(128)`。
#[stable(feature = "i128", since = "1.26.0")]
const _: () = ();

#[rustc_doc_primitive = "u8"]
//
/// 8 位无符号整数类型。
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "u16"]
//
/// 16 位无符号整数类型。
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "u32"]
//
/// 32 位无符号整数类型。
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "u64"]
//
/// 64 位无符号整数类型。
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "u128"]
//
/// 128 位无符号整数类型。
///
/// 关于 ABI 兼容性的信息，请看[`i128` 的文档](prim@i128)。
#[stable(feature = "i128", since = "1.26.0")]
const _: () = ();

#[rustc_doc_primitive = "isize"]
//
/// 指针大小的有符号整数类型。
///
/// 这个原始类型的大小是引用内存中任意
/// 位置所需的字节数。例如，在 32 位目标平台上，这是 4 字节，
/// 在 64 位目标平台上，这是 8 字节。
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "usize"]
//
/// 指针大小的无符号整数类型。
///
/// 这个原始类型的大小是引用内存中任意
/// 位置所需的字节数。例如，在 32 位目标平台上，这是 4 字节，
/// 在 64 位目标平台上，这是 8 字节。
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "reference"]
#[doc(alias = "&")]
#[doc(alias = "&mut")]
//
/// 引用，`&T` 和 `&mut T`。
///
/// 引用表示对某个拥有的值的借用。你可以通过对一个值使用 `&` 或 `&mut`
/// 运算符来得到一个引用，或者使用 [`ref`](../std/keyword.ref.html) 或
/// <code>[ref](../std/keyword.ref.html) [mut](../std/keyword.mut.html)</code> 模式。
///
/// 对于熟悉指针的人来说，引用只是一个被假定
/// 对齐、非空、并且指向包含 `T` 的有效值的内存的指针——例如，
/// <code>&[bool]</code> 只能指向包含整数值 `1`
/// （[`true`](../std/keyword.true.html)）或 `0`（[`false`](../std/keyword.false.html)）的分配，但
/// 创建一个 <code>&[bool]</code>，它指向一个包含
/// 值 `3` 的分配，这会导致未定义行为。
/// 事实上，<code>[Option]\<&T></code> 和一个
/// 可空但对齐的指针有相同的内存表示，并且可以这样跨 FFI 边界传递。
///
/// 在大多数情况下，引用可以像原来的值一样使用。字段访问、方法
/// 调用和索引的工作方式相同（当然，可变性规则除外）。此外，
/// 比较运算符会透明地交给被引用的值的实现，这使得引用
/// 可以和拥有的值一样进行比较。
///
/// 引用带有一个生命周期，它表示这个借用的
/// 有效范围。如果一个生命周期所代表的范围和另一个一样长或
/// 更长，就说它“比另一个活得久”。`'static` 生命周期是最长的生命周期，它代表
/// 程序的整个生命期。例如，字符串字面量具有 `'static` 生命周期，因为
/// 文本数据被嵌入到了程序的二进制文件中，而不是在一个需要
/// 动态管理的分配中。
///
/// `&mut T` 引用可以自由地强制转换为被引用类型相同的 `&T` 引用，
/// 生命周期更长的引用可以自由地强制转换为生命周期更短的引用。
///
/// [`PartialEq`] 会比较被引用的值。可以比较引用的地址，
/// 方法是使用引用到指针的强制转换以及通过 [`ptr::eq`] 进行的裸指针相等比较。
///
/// ```
/// use std::ptr;
///
/// let five = 5;
/// let other_five = 5;
/// let five_ref = &five;
/// let same_five_ref = &five;
/// let other_five_ref = &other_five;
///
/// assert!(five_ref == same_five_ref);
/// assert!(five_ref == other_five_ref);
///
/// assert!(ptr::eq(five_ref, same_five_ref));
/// assert!(!ptr::eq(five_ref, other_five_ref));
/// ```
///
/// 关于如何使用引用的更多信息，请看[书中关于“引用与
/// 借用”的一节][book-refs]。
///
/// [book-refs]: ../book/ch04-02-references-and-borrowing.html
///
/// # <a id="trait-implementations-1"></a>trait 实现
///
/// 下面的 trait 为所有 `&T` 实现，不管它被引用的类型是什么：
///
/// * [`Copy`]
/// * [`Clone`] \(注意，即使 `T` 的 `Clone` 实现存在，这也不会交给它！\)
/// * [`Deref`]
/// * [`Borrow`]
/// * [`fmt::Pointer`]
///
/// [`Deref`]: ops::Deref
/// [`Borrow`]: borrow::Borrow
///
/// `&mut T` 引用拥有上面所有的 trait，除了 `Copy` 和 `Clone`（为了防止创建
/// 多个同时存在的可变借用），再加上下面的，不管它被引用的
/// 类型是什么：
///
/// * [`DerefMut`]
/// * [`BorrowMut`]
///
/// [`DerefMut`]: ops::DerefMut
/// [`BorrowMut`]: borrow::BorrowMut
/// [bool]: prim@bool
///
/// 如果底层的 `T` 也实现了某个 trait，那么下面的 trait 就为 `&T` 引用
/// 实现该 trait：
///
/// * [`std::fmt`] 中的所有 trait，除了 [`fmt::Pointer`]（无论被引用的类型是什么它都会实现）和 [`fmt::Write`]
/// * [`PartialOrd`]
/// * [`Ord`]
/// * [`PartialEq`]
/// * [`Eq`]
/// * [`AsRef`]
/// * [`Fn`] \(另外，`&T` 引用在 `T: Fn` 时还得到 [`FnMut`] 和 [`FnOnce`]\)
/// * [`Hash`]
/// * [`ToSocketAddrs`]
/// * [`Sync`]
///
/// [`std::fmt`]: fmt
/// [`Hash`]: hash::Hash
/// [`ToSocketAddrs`]: ../std/net/trait.ToSocketAddrs.html
///
/// `&mut T` 引用拥有上面所有的 trait，除了 `ToSocketAddrs`，再加上下面的，如果 `T`
/// 实现该 trait：
///
/// * [`AsMut`]
/// * [`FnMut`] \(另外，`&mut T` 引用在 `T: FnMut` 时还得到 [`FnOnce`]\)
/// * [`fmt::Write`]
/// * [`Iterator`]
/// * [`DoubleEndedIterator`]
/// * [`ExactSizeIterator`]
/// * [`FusedIterator`]
/// * [`TrustedLen`]
/// * [`Send`]
/// * [`io::Write`]
/// * [`Read`]
/// * [`Seek`]
/// * [`BufRead`]
///
/// [`FusedIterator`]: iter::FusedIterator
/// [`TrustedLen`]: iter::TrustedLen
/// [`Seek`]: ../std/io/trait.Seek.html
/// [`BufRead`]: ../std/io/trait.BufRead.html
/// [`Read`]: ../std/io/trait.Read.html
/// [`io::Write`]: ../std/io/trait.Write.html
///
/// 此外，`&T` 引用实现 [`Send`] 当且仅当 `T` 实现 [`Sync`]。
///
/// 注意，由于方法调用的解引用强制转换，直接调用一个 trait 方法，效果就像它
/// 既能用于引用也能用于拥有的值一样！这里描述的实现
/// 是为泛型上下文准备的，在那里最终类型 `T` 是一个类型参数，或者在
/// 局部是未知的。
///
/// # <a id="safety"></a>安全要求
///
/// 对于所有类型 `T: ?Sized`，以及所有 `t: &T` 或 `t: &mut T`，当这样的值跨越 API
/// 边界时，通常必须维持以下不变量：
///
/// * `t` 非空
/// * `t` 对齐到 `align_of_val(t)`
/// * 如果 `size_of_val(t) > 0`，那么 `t` 对 `size_of_val(t)` 个字节是可解引用的
///
/// 如果 `t` 指向地址 `a`，那么对 N 个字节“可解引用”意思是内存范围
/// `[a, a + N)` 全部包含在单次[分配][allocation]之内。
///
/// 例如，这意味着安全函数中的不安全代码可以假定这些不变量对于
/// 调用者传入的参数是确保的，并且可以假定这些不变量对于
/// 它调用的任何安全函数的返回值也是确保的。
///
/// 反过来，事情就更复杂了：当不安全代码向安全函数传递参数
/// 或者从安全函数返回值时，它们通常必须*至少*
/// 不违反这些不变量。完整的要求更强，因为引用通常
/// 必须指向可以安全地当作类型 `T` 使用的数据。
///
/// 不安全代码是否可以在内部数据上暂时违反这些不变量，目前还没有决定。
/// 因此，在内部数据上暂时违反这些不变量的不安全代码
/// 可能是不健全的，或者在未来版本的 Rust 中变得不健全，取决于这个问题如何
/// 被决定。
///
/// [allocation]: ptr#allocation
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

#[rustc_doc_primitive = "fn"]
//
/// 函数指针，例如 `fn(usize) -> bool`。
///
/// *另请参阅 [`Fn`]、[`FnMut`] 和 [`FnOnce`] 这几个 trait。*
///
/// 函数指针是指向*代码*而不是数据的指针。它们可以
/// 像函数一样被调用。和引用一样，函数指针被假定（除了别的以外）
/// 不为空，所以如果你想通过 FFI 传递一个函数指针，并且要能容纳空
/// 指针，请把你的类型设为 [`Option<fn()>`](core::option#options-and-pointers-nullable-pointers)，
/// 并带上你需要的签名。
///
/// 注意，FFI 需要格外小心，以确保调用双方的 ABI 匹配。
/// 确切的要求目前没有文档。
///
/// ### <a id="safety"></a>安全要求
///
/// 普通的函数指针可以通过转换普通函数，或者不
/// 捕获环境的闭包来得到：
///
/// ```
/// fn add_one(x: usize) -> usize {
///     x + 1
/// }
///
/// let ptr: fn(usize) -> usize = add_one;
/// assert_eq!(ptr(5), 6);
///
/// let clos: fn(usize) -> usize = |x| x + 5;
/// assert_eq!(clos(5), 10);
/// ```
///
/// 除了签名不同之外，函数指针还有两种口味：安全
/// 的和不安全的。普通的 `fn()` 函数指针只能指向安全的函数，
/// 而 `unsafe fn()` 函数指针可以指向安全的或不安全的函数。
///
/// ```
/// fn add_one(x: usize) -> usize {
///     x + 1
/// }
///
/// unsafe fn add_one_unsafely(x: usize) -> usize {
///     x + 1
/// }
///
/// let safe_ptr: fn(usize) -> usize = add_one;
///
/// //ERROR: mismatched types: expected normal fn, found unsafe fn
/// //let bad_ptr: fn(usize) -> usize = add_one_unsafely;
///
/// let unsafe_ptr: unsafe fn(usize) -> usize = add_one_unsafely;
/// let really_safe_ptr: unsafe fn(usize) -> usize = add_one;
/// ```
///
/// ### ABI
///
/// 除此之外，函数指针还可以根据它们使用的 ABI 而不同。这是
/// 通过在类型前加上 `extern` 关键字，后面跟上
/// 相应的 ABI 来实现的。默认的 ABI 是 "Rust"，也就是说，`fn()` 和
/// `extern "Rust" fn()` 是完全相同的类型。指向 C ABI 函数的指针的类型
/// 是 `extern "C" fn()`。
///
/// `extern "ABI" { ... }` 块声明带有 ABI "ABI" 的函数。这里的默认
/// 值是 "C"，也就是说，在 `extern {...}` 块中声明的函数具有 "C"
/// ABI。
///
/// 更多信息和支持的 ABI 列表，请看[nomicon 中关于
/// 外部调用约定的一节][nomicon-abi]。
///
/// [nomicon-abi]: ../nomicon/ffi.html#foreign-calling-conventions
///
/// ### <a id="variadic-functions"></a>可变参数函数
///
/// 带有 "C" 或 "cdecl" ABI 的 extern 函数声明也可以是*可变参数的*，这允许
/// 用数量可变的参数调用它们。普通的 Rust 函数，即使是带有
/// `extern "ABI"`，不能是可变参数的。更多信息请看[nomicon 中关于
/// 可变参数函数][nomicon-variadic]的一节。
///
/// [nomicon-variadic]: ../nomicon/ffi.html#variadic-functions
///
/// ### <a id="creating-function-pointers"></a>创建函数指针
///
/// 当 `bar` 是一个函数的名字时，表达式 `bar` *不是*
/// 函数指针。相反，它表示一个无法命名的类型的值，这个类型
/// 唯一地标识函数 `bar`。这个值是零大小的，因为这个
/// 类型已经标识了这个函数。这样做的优点是“调用”
/// 这个值（它实现了 `Fn*` trait）不需要动态
/// 分派。
///
/// 这个零大小类型会*强制转换*为普通的函数指针。例如：
///
/// ```rust
/// fn bar(x: i32) {}
///
/// let not_bar_ptr = bar; // `not_bar_ptr` is zero-sized, uniquely identifying `bar`
/// assert_eq!(size_of_val(&not_bar_ptr), 0);
///
/// let bar_ptr: fn(i32) = not_bar_ptr; // force coercion to function pointer
/// assert_eq!(size_of_val(&bar_ptr), size_of::<usize>());
///
/// let footgun = &bar; // this is a shared reference to the zero-sized type identifying `bar`
/// ```
///
/// 最后一行表明 `&bar` 也不是函数指针。相反，它
/// 是一个指向该函数特有的 ZST 的引用。`&bar` 基本上从来不是你
/// 想要的东西，当 `bar` 是一个函数时。
///
/// ### <a id="casting-to-and-from-integers"></a>和整数之间的转换
///
/// 你可以把函数指针直接转换为整数：
///
/// ```rust
/// let fnptr: fn(i32) -> i32 = |x| x+2;
/// let fnptr_addr = fnptr as usize;
/// ```
///
/// 不过，不能直接转换回去。你需要用 `transmute`：
///
/// ```rust
/// # #[cfg(not(miri))] { // disabled because it fails with -Zmiri-strict-provenance
/// # let fnptr: fn(i32) -> i32 = |x| x+2;
/// # let fnptr_addr = fnptr as usize;
/// let fnptr = fnptr_addr as *const ();
/// let fnptr: fn(i32) -> i32 = unsafe { std::mem::transmute(fnptr) };
/// assert_eq!(fnptr(40), 42);
/// # }
/// ```
///
/// 关键是，在 `transmute` 成函数指针之前，我们先 `as` 转换成裸指针。
/// 这避免了整数到指针的 `transmute`，那可能有问题。
/// 在裸指针和函数指针之间（也就是两种指针类型之间）transmute 是没问题的。
///
/// 注意，在函数指针和数据指针
/// 大小不同的平台上，这一切都不可移植。
///
/// ### <a id="abi-compatibility"></a>ABI 兼容性
/// [ABI compatibility]: #abi-compatibility
///
/// 一般来说，当一个函数用一种签名声明，而通过一个具有
/// 不同签名的函数指针调用时，这两个签名必须*ABI 兼容*，否则通过
/// 那个函数指针调用这个函数就是未定义行为。ABI 兼容比仅仅
/// 有相同的内存布局要严格得多；例如，即使 `i32` 和 `f32` 有相同的大小和
/// 对齐，它们也可能被传到不同的寄存器中，因而不 ABI 兼容。
///
/// ABI 兼容性问题只出现在改变函数指针类型的代码中，
/// 以及通过 `extern` 块导入函数的代码中。改变函数指针的类型是
/// 极其不安全的（也就是说，比 [`transmute_copy`][mem::transmute_copy] 还要不安全得多），
/// 只应该在最特殊的情况下发生。大多数 Rust 代码只是通过
/// `use` 导入函数。所以，你很可能不需要担心 ABI 兼容性。
///
/// 但假设出现了这种情况，规则是什么呢？在本节中，我们只考虑
/// 直接的 Rust 到 Rust 调用（定义和调用点都对
/// Rust 编译器可见）的 ABI，而不是一般的链接——一旦函数通过 `extern` 块导入，就
/// 有更多需要考虑的事情，我们在这里不深入讨论。注意这也适用于
/// 通过函数指针跨语言边界传递/调用函数。
///
/// **本节中的任何内容都不应被当作对非 Rust 到 Rust 调用的保证，即使使用了
/// `core::ffi` 或 `libc` 中的类型**。
///
/// 要认为两个签名*ABI 兼容*，它们必须使用兼容的 ABI 字符串，
/// 必须接受相同数量的参数，并且各个参数类型和返回类型
/// 必须 ABI 兼容。ABI 字符串通过 `extern "ABI" fn(...) -> ...` 声明；注意
/// `fn name(...) -> ...` 隐式使用 `"Rust"` ABI 字符串，而 `extern fn name(...) -> ...`
/// 隐式使用 `"C"` ABI 字符串。
///
/// 如果两个 ABI 字符串相同，或者其中一个是
/// `$X-unwind` 而另一个是 `$X`，那么保证它们是兼容的，其中 `$X` 是下列之一："C"、"aapcs"、
/// "fastcall"、"stdcall"、"system"、"sysv64"、"thiscall"、"vectorcall"、"win64"。（注意，[函数展开是
/// 未定义行为][unwind-ub]，除非*调用者和被调用者双方*都使用
/// 允许展开的签名，例如 "C-unwind"。Rust 保证用
/// 像 "C" 这样的非展开 ABI 定义的函数永远不会因为 panic 而展开，所以未定义行为只可能
/// 在被调用者的 ABI 是 `$X-unwind` 而调用者的 ABI 是 `$X` 时，或者在发生非 Rust 展开时
/// 出现。）
///
/// 下面的类型保证是 ABI 兼容的：
///
/// - `*const T`、`*mut T`、`&T`、`&mut T`、`Box<T>`（具体来说，只有 `Box<T, Global>`）和
///   `NonNull<T>` 对所有的 `T` 都彼此 ABI 兼容。
///   对于*不同的* `T`，如果它们有相同的元数据类型（`<T as
///   Pointee>::Metadata`），它们也彼此 ABI 兼容。不过，注意事项请看[控制流完整性][cfi-docs]的文档。
/// - `usize` 和相同大小的 `uN` 整数类型 ABI 兼容，同样，`isize`
///   和相同大小的 `iN` 整数类型 ABI 兼容。
/// - `char` 和 `u32` ABI 兼容。
/// - 任意两个 `fn`（函数指针）类型，如果它们有相同的
///   ABI 字符串，或者 ABI 字符串只是末尾的 `-unwind` 不同，那么它们就彼此 ABI 兼容，和
///   它们签名的其余部分无关。（这意味着你可以把 `fn()` 传给一个期望 `fn(i32)` 的函数，并且
///   这次调用在 ABI 上是合法的。被调用者收到的是把函数指针
///   从 `fn()` transmute 成 `fn(i32)` 的结果；这个 transmute 本身是一个定义良好的操作，只是
///   之后调用那个函数指针几乎肯定是未定义行为（UB）。）
/// - 任意两个具有“平凡 ABI”的类型 ABI 兼容。
///   如果一个类型满足以下所有条件，它就是平凡 ABI：
///   - 它的大小是 0。
///   - 它的对齐是 1。
///   - 满足以下之一：
///     - 它是一个 `repr(Rust)` 的 `struct`、`enum` 或 `union`（不管它的字段是什么，
///       不管 `repr(Rust)` 是显式指定的还是通过隐式默认使用的，
///       并且可能带有额外的 `repr` 修饰符，例如 `packed`）。
///     - 它是一个[元组][prim@tuple]（不管它的字段是什么，也包括[`()`][prim@unit]）。
///     - 它是一个 `repr(transparent)` 的 `struct`、`enum` 或 `union`，并且所有字段都是平凡 ABI。
///     - 它是一个数组，并且它的元素类型是平凡 ABI。（这个要求甚至适用于长度为 0 的数组。）
///     - 它是[never 类型 `!`][never]。
//     - It is a pattern type or an unsafe binder type, and the inner type has trivial ABI.
//       (These are still unstable so intentionally not included in the user-visible doc comment, as their rules may change.)
///     - 它是函数项类型或闭包类型。
/// - 一个 `repr(transparent)` 类型和它唯一的非平凡 ABI
///   （按上面的定义）的字段 ABI 兼容，如果这样的字段存在的话。（注意如果不存在这样的字段，那么这个 `repr(transparent)` 类型本身就是平凡 ABI，所以适用上面的情况。）
/// - `i32` 和 `NonZero<i32>` ABI 兼容，其他所有整数类型也类似。
/// - 如果 `T` 保证适用[空指针
///   优化](option/index.html#representation)，并且 `E` 是一个满足以下
///   要求的枚举，那么 `T` 和 `E` ABI 兼容。这样的枚举 `E` 被称为“类 option”的。
///   - 枚举 `E` 使用 [`Rust` 表示][`Rust` representation]，并且没有被 `align` 或
///     `packed` 表示修饰符修改。
///   - 枚举 `E` 恰好有两个变体。
///   - 一个变体恰好有一个字段，类型为 `T`。
///   - 另一个变体的所有字段都是零大小的，并且对齐为 1 字节。
///
/// 此外，ABI 兼容性满足以下一般性质：
///
/// - 每个类型都和它自己 ABI 兼容。
/// - 如果 `T1` 和 `T2` ABI 兼容，并且 `T2` 和 `T3` ABI 兼容，那么 `T1` 和
///   `T3` 也 ABI 兼容（也就是说，ABI 兼容性是传递的）。
/// - 如果 `T1` 和 `T2` ABI 兼容，那么 `T2` 和 `T1` 也 ABI 兼容（也就是说，ABI 兼容性是
///   对称的）。
///
/// 在特定目标平台上，可能有更多签名是 ABI 兼容的，但不应依赖这一点，
/// 因为它不可移植，也不是一个稳定的保证。
///
/// 值得注意的、通常*不* ABI 兼容的类型例子有：
/// * `bool` 对 `u8`、`i32` 对 `u32`、`char` 对 `i32`：在一些目标平台上，它们的调用约定
///   有所不同：对于寄存器中未被值使用的剩余
///   比特位，这些类型所保证的东西不一样。
/// * `i32` 和 `f32` 也不兼容，上面已经提到过。
/// * `struct Foo(u32)` 和 `u32` 不兼容（没有 `repr(transparent)` 时），因为结构体是
///   聚合类型，传递方式常常和 `i32` 这样的基本类型不同。
///
/// 注意，这些规则描述的是两个完全已知的类型何时 ABI 兼容。在
/// 考虑在另一个 crate（包括标准
/// 库）中声明的类型的 ABI 兼容性时，要考虑到任何有私有字段或带有 `#[non_exhaustive]` 属性的类型
/// 都可能在非破坏性更新中改变布局，除非文档另有说明——所以例如，
/// 即使这样一个类型现在是 1-ZST 或 `repr(transparent)`，这也可能随任何
/// 库版本升级而改变。
///
/// 如果声明的签名和函数指针的签名是 ABI 兼容的，那么
/// 函数调用的行为就像每个参数都从函数指针中的类型[`transmute`][mem::transmute]
/// 成了函数声明处的类型，而返回值
/// 从声明中的类型[`transmute`][mem::transmute]成了
/// 指针中的类型。所有关于 transmute 的常见注意事项和担忧都适用；例如，如果
/// 函数期望一个 `NonZero<i32>`，而函数指针使用的是 ABI 兼容的类型
/// `Option<NonZero<i32>>`，并且用于该参数的值是 `None`，那么这个调用就是未定义
/// 行为，因为把 `None::<NonZero<i32>>` transmute 成 `NonZero<i32>` 违反了非零
/// 要求。
///
/// [unwind-ub]: ../reference/behavior-considered-undefined.html#r-undefined.call
/// [cfi-docs]: ../unstable-book/compiler-flags/sanitizer.html#controlflowintegrity
///
/// ### <a id="trait-implementations-1"></a>trait 实现
///
/// 在这篇文档中，简写 `fn(T₁, T₂, …, Tₙ)` 用来表示非可变参数（non-variadic）的
/// 不同长度的函数指针。注意这只是一种方便的记法，用来避免
/// 重复的文档，并不是合法的 Rust 语法。
///
/// 下面的 trait 为任意参数个数和
/// 任意 ABI 的函数指针实现。
///
/// * [`PartialEq`]
/// * [`Eq`]
/// * [`PartialOrd`]
/// * [`Ord`]
/// * [`Hash`]
/// * [`Pointer`]
/// * [`Debug`]
/// * [`Clone`]
/// * [`Copy`]
/// * [`Send`]
/// * [`Sync`]
/// * [`Unpin`]
/// * [`UnwindSafe`]
/// * [`RefUnwindSafe`]
///
/// 注意，虽然这个类型实现了 `PartialEq`，但比较函数指针是不可靠的：
/// 指向同一个函数的指针可能比较出不相等（因为函数会在多个
/// 代码生成单元中重复出现），而指向*不同*函数的指针可能比较出相等（因为相同的
/// 函数可以在一个代码生成单元内被去重）。
///
/// [`Hash`]: hash::Hash
/// [`Pointer`]: fmt::Pointer
/// [`UnwindSafe`]: panic::UnwindSafe
/// [`RefUnwindSafe`]: panic::RefUnwindSafe
/// [`Rust` representation]: <https://doc.rust-lang.org/reference/type-layout.html#the-rust-representation>
///
/// 此外，所有*安全*函数指针都实现了 [`Fn`]、[`FnMut`] 和 [`FnOnce`]，因为
/// 编译器特别了解这些 trait。
#[stable(feature = "rust1", since = "1.0.0")]
const _: () = ();

// Required to make auto trait impls render.
// See src/librustdoc/passes/collect_trait_impls.rs:collect_trait_impls
#[doc(hidden)]
impl<Ret, T> fn(T) -> Ret {}
