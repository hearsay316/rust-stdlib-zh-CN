//! 通过裸指针手动管理内存。
//!
//! *[另请参阅指针的原始类型](pointer)。*
//!
//! # <a id="safety"></a>安全要求
//!
//! 这个模块中的很多函数接受裸指针作为参数，并且从它们读取或者向它们写入。要
//! 让这样做是安全的，这些指针必须对给定的访问*有效*。一个指针是否有效
//! 取决于它被用于的操作（读还是写），以及被访问的内存的
//! 范围（也就是读/写了多少字节）——问“这个指针
//! 有效吗”是没有意义的；必须问“这个指针对给定的访问有效吗”。大多数函数用 `*mut T`
//! 和 `*const T` 只访问一个值，在这种情况下文档会省略大小，并
//! 隐式假定它是 `size_of::<T>()` 个字节。
//!
//! 关于有效性的精确规则还没有确定。目前
//! 提供的保证是非常少的：
//!
//! * [空][null]指针*永远*对读/写无效。
//! * 对于[大小为零][zst]的内存访问，*每个*非空指针对读/写都有效。
//!   下面几点只关心非零大小的访问。
//! * 一个指针对读/写有效，必要（但并不总是充分）的条件是
//!   这个指针*可解引用*。这个指针的[来源信息][provenance]用来确定它是从哪次
//!   [分配][allocation]派生的；如果从该指针开始的、给定
//!   大小的内存范围完全包含在那次分配的边界之内，这个指针就是可解引用的。注意
//!   在 Rust 中，每个（栈上分配的）变量都被视为一次单独的分配。
//! * 这个模块中的函数执行的所有访问都是*非原子的*，这是就
//!   用于线程间同步的[原子操作][atomic operations]而言的。这意味着
//!   从不同的线程对同一个位置执行两个并发访问是
//!   未定义行为，除非这两个访问都只从内存读取。
//! * 把引用转换成指针的结果对读/写有效，只要
//!   底层分配还活着，并且没有引用（只有裸指针）被用来
//!   访问同一块内存。也就是说，引用访问和指针访问不能
//!   交错进行。
//!
//! 这些公理，再加上用 [`offset`] 做指针算术时的谨慎使用，
//! 足以在不安全代码中正确实现很多有用的东西。更强的保证
//! 最终会提供，因为[别名][aliasing]规则正在被确定。更多
//! 信息请看[书][book]，以及 reference 中专门讨论
//! [未定义行为][ub]的那一节。
//!
//! 注意，像 [`read`] 和 [`write`][`write()`] 这样的一些操作确实允许空指针，只要
//! 访问的总大小为零。不过，其他操作会在内部把指针转换成
//! 引用。因此，“对读/写有效”的一般概念不包括空指针，
//! 而允许空指针的那些具体操作会把这一点作为例外提到。此外，
//! [`read_volatile`] 和 [`write_volatile`] 可以用在更多的情况下；细节请看它们的
//! 文档。
//!
//! 如果一个指针对任何非零大小的访问都无效，我们就说它是“悬垂的”。这
//! 意味着越界的指针、指向已释放内存的指针、空指针，以及用
//! [`NonNull::dangling`] 创建的指针都是悬垂的。
//!
//! ## <a id="alignment"></a>对齐
//!
//! 上面定义的有效裸指针不一定是正确对齐的（这里
//! “正确”的对齐是由被指向的类型定义的，也就是说 `*const T` 必须
//! 对齐到 `align_of::<T>()`）。不过，大多数函数要求它们的
//! 参数正确对齐，并且会在文档中显式
//! 说明这个要求。值得注意的例外有
//! [`read_unaligned`] 和 [`write_unaligned`]。
//!
//! 当一个函数要求正确对齐时，即使访问
//! 的大小是 0，也就是说即使实际上没有触碰内存，它也这样要求。在这种情况下请考虑使用
//! [`NonNull::dangling`]。
//!
//! ## <a id="pointer-to-reference-conversion"></a>指针到引用的转换
//!
//! 把指针转换为引用时（例如通过 `&*ptr` 或 `&mut *ptr`），
//! 有几条规则必须遵守：
//!
//! * 这个指针必须正确对齐。
//!
//! * 它必须是非空的。
//!
//! * 按照上面定义的含义，它必须是“可解引用的”。
//!
//! * 这个指针必须指向一个类型为 `T` 的[有效值][valid value]。
//!
//! * 你必须遵守 Rust 的别名规则。确切的别名规则还没有确定，所以
//!   我们这里只给出一个粗略的概述。这些规则还取决于要创建的是可变引用还是
//!   共享引用。
//!   * 创建可变引用时，只要这个引用还存在，它指向的内存就
//!     不能通过任何不是从这个引用派生的其他指针或引用
//!     被访问（读取或写入）。
//!   * 创建共享引用时，只要这个引用还存在，它指向的内存就
//!     不能被修改（在 `UnsafeCell` 内部除外）。
//!
//! 如果一个指针遵守了所有这些规则，就说它
//! *可以转换为（可变或共享）引用*。
// ^ we use this term instead of saying that the produced reference must
// be valid, as the validity of a reference is easily confused for the
// validity of the thing it refers to, and while the two concepts are
// closely related, they are not identical.
//!
//! 即使结果没有被使用，这些规则也适用！
//! （关于必须已初始化的那部分还没有完全确定，但在
//! 确定之前，唯一安全的做法是确保它们确实是已初始化的。）
//!
//! 上面这些规则的一个推论的例子是，像
//! `unsafe { &*(0 as *const u8) }` 这样的表达式是立即的未定义行为。
//!
//! [valid value]: ../../reference/behavior-considered-undefined.html#invalid-values
//!
//! ## <a id="allocation"></a>分配
//!
//! <a id="allocated-object"></a> <!-- 保持旧 URL 可用 -->
//!
//! *分配*是程序内存的一个子集，它可以从
//! Rust 寻址，并且在其中可以进行指针算术。
//! 分配的例子包括堆分配、栈上分配的变量、
//! 静态变量和常量。一些 Rust 操作（-
//! 例如 `offset` 和字段投影（`expr.field`））的安全前提条件，是
//! 用它们所操作的分配来定义的。
//!
//! 一次分配有一个基地址、一个大小，以及一个内存
//! 地址集合。一次分配的大小可以是零，但
//! 这样的一次分配仍然会有一个基地址。一次分配的
//! 基地址不一定是唯一的。虽然目前一次分配的内存地址
//! 集合总是完全连续的（也就是说，没有“洞”），但是没有任何保证
//! 说这种情况不会在将来
//! 改变。
//!
//! 一次分配可以是可变的（常见情况）或者*只读*的。
//! 编译器会为没有内部可变性的 `static` 项隐式地引入只读分配，也会为
//! `const` 项这样做。对只读分配进行写入或者创建指向只读分配的可变引用
//! 是未定义行为，而且大多数原子操作
//! 对只读分配也不支持（例外情况见[这里][atomic-ro]）。
//! 此外，有些特定于目标平台的内建函数在只读
//! 分配上也不受支持，即使它们的内存写入被屏蔽掉了，例如 [`_mm_maskmoveu_si128`]。
//!
//! [atomic-ro]: crate::sync::atomic#atomic-accesses-to-read-only-memory
//! [`_mm_maskmoveu_si128`]: ../../core/arch/x86/fn._mm_maskmoveu_si128.html
//!
//! 分配的行为必须像“正常”内存一样：特别是，读取不能有
//! 副作用，而写入必须通过通常的同步
//! 原语对其他线程变得可见。
//! 分配必须支持目标平台可用的所有原子操作（由
//! `target_has_atomic*` 这组 cfg 标志决定）。
//! 只读分配只需要支持[那里允许的][atomic-ro]操作。
//! 原子操作所使用的确切指令通常是没有保证的，所以可移植的
//! 软件应该把所有 Rust 分配放在支持所有原子
//! 指令的内存区域中。
//!
//! 对于任何有基地址 `base`、大小 `size` 以及一组
//! 地址 `addresses` 的分配，保证以下几点：
//! - 对于 `addresses` 中的所有地址 `a`，`a` 在范围 `base .. (base +
//!   size)` 内（注意这要求 `a < base + size`，而不是 `a <= base + size`）
//! - `base` 不等于 [`null()`]（也就是数值
//!   为 0 的地址）
//! - `base + size <= usize::MAX`
//! - `size <= isize::MAX`
//!
//! 作为这些保证的推论，给定任何地址 `a`，它属于
//! 一次分配的地址集合：
//! - 保证 `a - base` 不会溢出 `isize`
//! - 保证 `a - base` 是非负的
//! - 保证在给定 `o = a - base`（也就是 `a` 在
//!   这次分配内的偏移量）的情况下，`base + o` 不会回绕地址空间（换句
//!   话说，不会溢出 `usize`）
//!
//! 分配通常有一个不能改变的固定大小。不过，通过
//! 直接调用操作系统的页表操作（例如通过 `mmap`）创建的分配，允许
//! 通过在末尾添加更多页来增长。在开头之前添加更多页，或者
//! 取消映射分配的一部分（也就是缩小它或者在它上面打洞），目前
//! 不受支持。通过“编译器认可的”操作创建的分配，例如 `std::alloc`
//! 的方法或 `libc::malloc`，永远不能改变它们的大小，即使它们底层用的是 `mmap`。
//!
//! [`null()`]: null
//!
//! # <a id="thin-and-wide-pointers"></a>瘦指针和宽指针
//!
//! 有些指针在被指向的东西的地址之外还可以携带额外的元数据。它们叫作
//! **宽指针**（或者**胖指针**）。
//! 只存储被指向的东西的地址的指针则叫作**瘦指针**，每个
//! 指向有大小的类型的指针都保证是瘦的。
//!
//! 目前，宽指针的大小是瘦指针的两倍，
//! 不过这在将来可能会改变。
//!
//! 宽指针在处理 [`DSTs`] 时很常用。
//!
//! [`DSTs`]: https://doc.rust-lang.org/reference/dynamically-sized-types.html
//!
//! # <a id="provenance"></a>来源信息
//!
//! 指针*不*仅仅是“整数”或“地址”。例如，没有争议的是，
//! 释放后使用显然是未定义行为，即使你“走运”
//! 并且被释放的内存在你的读/写之前被重新分配了（事实上这是
//! 最坏的情况，如果不发生这种情况，释放后使用（UAF）就不那么令人担心了！）。
//! 再举一个例子，考虑 [`wrapping_offset`] 的文档说它会“记住”
//! 原来的指针所指向的那次分配，即使它被偏移到了
//! 那次分配所占用的内存范围之外很远的地方。
//! 为了给这样的说法一个合理的解释，指针必须在某种程度上*不止*是它们的地址：
//! 它们必须具有**来源信息（provenance）**。
//!
//! 在 Rust 中，一个指针值在语义上包含以下信息：
//!
//! * 它指向的**地址**，可以用一个 `usize` 表示。
//! * 它具有的**来源信息**，定义了它有权限访问的内存。来源信息可以
//!   是缺失的，在这种情况下这个指针没有权限访问任何内存。
//!
//! 来源信息的确切结构尚未指定，但一个
//! 指针的来源信息所定义的权限有一个*空间*部分、一个*时间*部分和一个*可变性*
//! 部分：
//!
//! * 空间：这个指针被允许访问的内存地址集合。
//! * 时间：这个指针被允许访问那些内存地址的时间段。
//! * 可变性：这个指针是只可以读取这块内存，还是也可以
//!   写入它。注意这可能和其他部分相互作用，例如一个指针可能只允许
//!   对地址的一个子集进行修改，或者只对它的最大时间段的一个子集进行修改。
//!
//! 当一个[分配][allocation]被创建时，它有一个唯一的原始指针。对于 alloc
//! API 来说，这就是调用返回的那个指针，而对于局部变量和静态变量来说，
//! 这就是变量/静态变量的名字。（为了简洁/便于说明，这里稍微
//! 重载了“指针”这个词。）
//!
//! 一次分配的原始指针所具有的来源信息把这个指针的*空间*
//! 权限限制为这次分配的内存范围，并把*时间*
//! 权限限制为这次分配的生命周期。来源信息会被所有
//! 通过像 [`offset`]、
//! 借用和指针转换这样的操作从原始指针传递派生的指针隐式继承。有些操作可能会*缩小*派生的
//! 来源信息的权限，限制它能访问多少内存或者它能有效多久（例如借用一个
//! 子字段和子切片可以缩小来源信息的空间部分，而所有借用都
//! 可以缩小来源信息的时间部分）。不过，没有任何操作能够*扩大*
//! 派生来源信息的权限：即使你“知道”有一个更大的分配，你
//! 也不能派生一个有更大来源信息的指针。同样，你不能把两个
//! 相邻的来源信息“重新合并”成一个（例如用一个 `fn merge(&[T], &[T]) -> &[T]`）。
//!
//! 指向某个位置的引用总是至少对这个位置占用的内存拥有来源信息。
//! 指向某个切片的引用总是至少对这个切片描述的范围拥有来源信息。
//! 一个引用的来源信息是否以及究竟何时会被“缩小”到*正好*覆盖
//! 它指向的内存，目前还没有确定。
//!
//! *共享*引用拥有的来源信息永远只允许从内存读取，
//! 永远不允许写入，但在 [`UnsafeCell`] 内部除外。
//!
//! 来源信息会影响一个程序是否有未定义行为：
//!
//! * 通过一个对该内存没有来源信息的指针访问
//!   那块内存是未定义行为。注意，位于其来源信息“末尾”的指针实际上并没有超出它的
//!   来源信息，它只是有 0 个可以加载/存储的字节。零大小的访问不需要任何
//!   来源信息，因为它们访问的是一个空的内存范围。
//!
//! * 用 [`offset`] 把一个指针移动跨越一段不包含在
//!   它派生自的那次分配中的内存范围，或者用 [`offset_from`] 计算两个指针的距离，而它们不是
//!   从同一次分配派生的。来源信息用来确切说明“派生自”到底
//!   是什么意思：一个指针的谱系会被追溯到它所源自的原始指针，
//!   这样就确定了相关的分配。特别是，移动一个
//!   派生自现在已经释放的东西的指针总是未定义行为（UB），除非偏移量是 0。
//!
//! 但下面这些仍然是健全的：
//!
//! * 只从一个地址创建一个没有来源信息的指针（见 [`without_provenance`]）。这样的
//!   指针不能用于内存访问（零大小的访问除外）。这仍然
//!   可以用于像 `null` 这样的哨兵值，*或者*用来表示一个永远不会被
//!   解引用的带标记指针。一般来说，一个整数“为了
//!   好玩”假装成指针总是健全的，只要你不对它使用要求它有效的操作（非零大小的
//!   偏移、读取、写入等）。
//!
//! * 在任何对齐足够且非空的地址上伪造一个大小为零的分配。
//!   也就是说，通常的“ZST 是假的，想怎么做就怎么做”规则适用。
//!
//! * 用 [`wrapping_offset`] 把指针移到它的来源信息之外。这包括
//!   “没有”来源信息的指针。特别是，这使得做指针标记技巧是健全的。
//!
//! * 按地址比较任意的指针。指针比较忽略来源信息，而地址
//!   *本来*就是整数，所以总是有一个连贯的答案，即使这些指针是悬垂的
//!   或者来自不同的来源信息。注意，如果你“幸运地”发现一次分配末尾的
//!   指针和另一次分配开头的地址“相同”，
//!   你用这个事实做的任何事*很可能*都是胡言乱语。这种胡言乱语
//!   的范围受到控制，因为这两个指针*仍然*不被允许
//!   访问对方的分配（字节），因为它们仍然有不同的来源信息。
//!
//! 注意，Rust 中来源信息的完整定义还没有确定，因为它和
//! 尚未决定的[别名][aliasing]规则有交互。
//!
//! ## <a id="pointers-vs-integers"></a>指针与整数
//!
//! 从这个讨论中可以很清楚地看到，`usize` *不能*准确地表示一个指针，
//! 而且从指针转换到 `usize` 通常是一个*只*提取
//! 地址的操作。把这个地址转换回指针需要以某种方式回答这个问题：
//! 得到的指针应该有哪个来源信息？
//!
//! Rust 提供了两种处理这种情况的方式：*严格的来源信息*和*暴露的来源信息*。
//!
//! 注意，指针*可以*表示一个 `usize`（通过 [`without_provenance`]），所以在
//! 一个值“有时是指针有时是裸 `usize`”的情况下，正确使用的类型是
//! 指针类型。
//!
//! ## <a id="strict-provenance"></a>严格的来源信息
//!
//! “严格的来源信息”指的是一组 API，它们被设计用来让处理来源信息更加
//! 明确。它们旨在替代把指针转换成整数再转回来的做法。
//!
//! 完全避免整数到指针的转换，就成功地避开了
//! 那个操作固有的歧义。这有利于编译器优化，而且它基本上是
//! 使用 [Miri] 这样的工具和 [CHERI] 这样的架构的前提，它们的目标是检测和诊断指针
//! 的误用。
//!
//! 让*完全不*用整数到指针转换的编程变得可行的关键洞察是
//! [`with_addr`] 方法：
//!
//! ```text
//! /// Creates a new pointer with the given address and the provenance  of `self`.
//! ///
//! /// This is similar to a `addr as *const T` cast,
//! /// but copies the provenance of `self` to the new pointer.
//! /// This avoids the inherent ambiguity of the unary cast.
//! ///
//! /// This is equivalent to using `wrapping_offset` to offset `self` to the given address,
//! /// and therefore has all the same capabilities and restrictions.
//! pub fn with_addr(self, addr: usize) -> Self;
//! ```
//!
//! 所以你仍然可以下降到地址表示，做任何
//! 你想做的聪明的位运算技巧，*只要*你能留着一个指针，
//! 它指向你关心的那次分配，能“重新构成”来源信息。
//! 通常这很容易，因为你只是拿到一个指针，折腾一下地址，
//! 然后立刻转换回指针。为了让这个用法更符合人体工学，
//! 我们提供了 [`map_addr`] 方法。
//!
//! 为了帮助表明代码“遵循”严格来源信息语义，我们还提供了
//! [`addr`] 方法，它承诺返回的地址不会是
//! 指针-整数-指针往返的一部分。将来我们可能会为指针<->整数
//! 转换提供一个 lint，帮助你审查代码是否符合严格来源信息。
//!
//! ### <a id="using-strict-provenance"></a>使用严格的来源信息
//!
//! 大多数代码不需要改动就能符合严格来源信息，因为唯一真正令人担心的
//! 操作是从 `usize` 到指针的转换。对于*确实*把 `usize` 转换成指针的代码，
//! 改动的范围取决于你具体在做什么。
//!
//! 一般来说，你只需要确保：如果你想把一个 `usize` 地址转换成
//! 指针，然后用这个指针读/写内存，你就需要留着一个指针，它
//! 有足够的来源信息来自己执行那次读/写。这样，你所有
//! 从地址到指针的转换本质上都只是在施加偏移/索引。
//!
//! 对于像带标记的指针这样的简单情况，这通常是很容易做到的，*只要你
//! 把带标记的指针表示成一个真正的指针而不是 `usize`*。例如：
//!
//! ```
//! // A flag we want to pack into our pointer
//! static HAS_DATA: usize = 0x1;
//! static FLAG_MASK: usize = !HAS_DATA;
//!
//! // Our value, which must have enough alignment to have spare least-significant-bits.
//! let my_precious_data: u32 = 17;
//! assert!(align_of::<u32>() > 1);
//!
//! // Create a tagged pointer
//! let ptr = &my_precious_data as *const u32;
//! let tagged = ptr.map_addr(|addr| addr | HAS_DATA);
//!
//! // Check the flag:
//! if tagged.addr() & HAS_DATA != 0 {
//!     // Untag and read the pointer
//!     let data = unsafe { *tagged.map_addr(|addr| addr & FLAG_MASK) };
//!     assert_eq!(data, 17);
//! } else {
//!     unreachable!()
//! }
//! ```
//!
//! （是的，如果你一直在并发数据结构中用 [`AtomicUsize`] 存指针，你就应该
//! 改用 [`AtomicPtr`]。如果这会搞乱你原子地操作指针的方式，
//! 我们想知道为什么，以及需要做什么来修复它。）
//!
//! 对于那些*必须*只从一个地址创建有效指针的情况，例如访问固定地址上
//! 内存映射接口的裸机代码，目前无法用严格的
//! 来源信息 API 处理，应该用[暴露的来源信息](#exposed-provenance)。
//!
//! ## <a id="exposed-provenance"></a>暴露的来源信息
//!
//! 如上所述，用严格的来源信息 API 无法进行整数到指针的转换。
//! 这是有意为之的：严格来源信息的目标是提供一个清晰的规范，我们
//! 相信它可以被无歧义地形式化，并且可以进行精确的形式推理。
//! 整数到指针的转换（目前）没有这样一个清晰的规范。
//!
//! 然而，存在一些无法避免整数到指针转换的情况，或者
//! 避免它们需要大规模重构的情况。传统的平台 API 也经常假定
//! `usize` 能捕捉构成一个指针的所有信息。
//! 裸机平台也可能需要“凭空”合成一个指针，而
//! 没有任何地方可以获得合适的来源信息。
//!
//! Rust 处理整数到指针转换的模型叫作*暴露的来源信息*。然而，
//! 暴露的来源信息的语义比起严格来源信息来立足点要薄弱得多，而且
//! 目前还不清楚能否为暴露的来源信息定义一个令人满意的无歧义语义。
//! （如果这听起来很糟，那么请放心，其他提供
//! 整数到指针转换的流行语言表现得也不好。）此外，暴露的来源信息
//! （无法很好地）和 [Miri] 和 [CHERI] 这样的工具配合。
//!
//! 暴露的来源信息由 [`expose_provenance`] 和 [`with_exposed_provenance`] 方法提供，
//! 它们等价于指针和整数之间的 `as` 转换。
//! - [`expose_provenance`] 很像 [`addr`]，但它还把这个
//!   指针的来源信息加到一个全局的“已暴露”来源信息列表里。（这个列表纯粹是概念上的，它的存在
//!   只是为了规范 Rust，在实际执行中并不真实存在，除了在
//!   [Miri] 这样的工具中。）
//!   不受 Rust 抽象机控制的内存（例如 MMIO 寄存器）
//!   总是被认为是已暴露的，只要这块内存和
//!   抽象机会使用的内存（例如栈、堆和静态变量）不相交。
//! - [`with_exposed_provenance`] 可以用来构造一个带有这些之前
//!   “已暴露”的来源信息之一的指针。[`with_exposed_provenance`] 只接受 `addr: usize` 作为参数，所以
//!   和 [`with_addr`] 不同，没有任何信息表明返回的
//!   指针正确的来源信息是什么——而这正是让整数到指针的转换如此难以严格
//!   规范的原因！编译器会尽最大努力为你选取正确的来源信息但目前我们
//!   无法对得到的指针会有哪个来源信息提供任何保证。只有一件
//!   事是清楚的：如果*没有*之前“已暴露”的来源信息能为
//!   返回的指针的使用方式提供依据，程序就有未定义行为。
//!
//! 只要有可能，我们就鼓励把代码移植到 [Strict Provenance] API 上，从而避免
//! 需要暴露的来源信息。最大化这类代码的数量，对于避免
//! 规范的复杂性以及推广 [CHERI] 和 [Miri] 这样的工具是一个重大的胜利，它们可以
//! 大大有助于提高人们对（不安全的）Rust 代码的信心。然而我们承认，这
//! 并不总是可能的，所以提供暴露的来源信息，作为一种明确地“选择退出”严格来源信息的
//! 定义良好的语义、“选择加入”定义不明确的
//! 整数到指针转换的语义的方式。
//!
//! [aliasing]: ../../nomicon/aliasing.html
//! [allocation]: #allocation
//! [provenance]: #provenance
//! [book]: ../../book/ch19-01-unsafe-rust.html#dereferencing-a-raw-pointer
//! [ub]: ../../reference/behavior-considered-undefined.html
//! [zst]: ../../nomicon/exotic-sizes.html#zero-sized-types-zsts
//! [atomic operations]: crate::sync::atomic
//! [`offset`]: pointer::offset
//! [`offset_from`]: pointer::offset_from
//! [`wrapping_offset`]: pointer::wrapping_offset
//! [`with_addr`]: pointer::with_addr
//! [`map_addr`]: pointer::map_addr
//! [`addr`]: pointer::addr
//! [`AtomicUsize`]: crate::sync::atomic::AtomicUsize
//! [`AtomicPtr`]: crate::sync::atomic::AtomicPtr
//! [`expose_provenance`]: pointer::expose_provenance
//! [`with_exposed_provenance`]: with_exposed_provenance
//! [Miri]: https://github.com/rust-lang/miri
//! [CHERI]: https://www.cl.cam.ac.uk/research/security/ctsrd/cheri/
//! [Strict Provenance]: #strict-provenance
//! [`UnsafeCell`]: core::cell::UnsafeCell

#![stable(feature = "rust1", since = "1.0.0")]
// There are many unsafe functions taking pointers that don't dereference them.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

use crate::cmp::Ordering;
use crate::intrinsics::const_eval_select;
use crate::marker::{Destruct, PointeeSized};
use crate::mem::{self, MaybeUninit, SizedTypeProperties};
use crate::num::NonZero;
use crate::ops::FnPtr;
use crate::{fmt, hash, intrinsics, ub_checks};

mod metadata;
#[unstable(feature = "ptr_metadata", issue = "81513")]
pub use metadata::{DynMetadata, Pointee, Thin, from_raw_parts, from_raw_parts_mut, metadata};

mod non_null;
#[stable(feature = "nonnull", since = "1.25.0")]
pub use non_null::NonNull;

mod const_ptr;
mod mut_ptr;

// Some functions are defined here because they accidentally got made
// available in this module on stable. See <https://github.com/rust-lang/rust/issues/15702>.
// (`transmute` also falls into this category, but it cannot be wrapped due to the
// check that `T` and `U` have the same size.)

/// 从 `src` 向 `dst` 复制 `count * size_of::<T>()` 个字节。源位置
/// 和目标位置*不*能重叠。
///
/// 对于可能重叠的内存区域，请改用 [`copy`]。
///
/// `copy_nonoverlapping` 在语义上等价于 C 的 [`memcpy`]，但
/// 源参数和目标参数的位置是交换的，
/// 并且 `count` 数的是 `T` 的个数而不是字节数。
///
/// 这个复制是“无类型的”，意思是数据可以是未初始化的，或者以其他方式违反
/// `T` 的要求。初始化状态会被精确保留。
///
/// [`memcpy`]: https://en.cppreference.com/w/c/string/byte/memcpy
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `src` 必须对 `count * size_of::<T>()` 个字节的读取[有效][valid]，或者这个数量必须是 0。
///
/// * `dst` 必须对 `count * size_of::<T>()` 个字节的写入[有效][valid]，或者这个数量必须是 0。
///
/// * `src` 和 `dst` 都必须正确对齐。
///
/// * 从 `src` 开始、大小为 `count *
///   size_of::<T>()` 个字节的内存区域*不*能和另一个内存区域
///   重叠，那个区域从 `dst` 开始，大小相同。
///
/// 和 [`read`] 一样，`copy_nonoverlapping` 会创建 `T` 的一个按位复制的副本，不管
/// `T` 是不是 [`Copy`]。如果 `T` 不是 [`Copy`]，*同时*使用
/// 从 `*src` 开始的区域中的值和从 `*dst` 开始的区域中的值可能
/// [违反内存安全][read-ownership]。
///
/// 注意，即使实际复制的大小（`count * size_of::<T>()`）是
/// `0`，这些指针也必须正确对齐。
///
/// [`read`]: crate::ptr::read
/// [read-ownership]: crate::ptr::read#ownership-of-the-returned-value
/// [valid]: crate::ptr#safety
///
/// # <a id="examples"></a>示例
///
/// 手动实现 [`Vec::append`]：
///
/// ```
/// use std::ptr;
///
/// /// Moves all the elements of `src` into `dst`, leaving `src` empty.
/// fn append<T>(dst: &mut Vec<T>, src: &mut Vec<T>) {
///     let src_len = src.len();
///     let dst_len = dst.len();
///
///     // Ensure that `dst` has enough capacity to hold all of `src`.
///     dst.reserve(src_len);
///
///     unsafe {
///         // The call to add is always safe because `Vec` will never
///         // allocate more than `isize::MAX` bytes.
///         let dst_ptr = dst.as_mut_ptr().add(dst_len);
///         let src_ptr = src.as_ptr();
///
///         // Truncate `src` without dropping its contents. We do this first,
///         // to avoid problems in case something further down panics.
///         src.set_len(0);
///
///         // The two regions cannot overlap because mutable references do
///         // not alias, and two different vectors cannot own the same
///         // memory.
///         ptr::copy_nonoverlapping(src_ptr, dst_ptr, src_len);
///
///         // Notify `dst` that it now holds the contents of `src`.
///         dst.set_len(dst_len + src_len);
///     }
/// }
///
/// let mut a = vec!['r'];
/// let mut b = vec!['u', 's', 't'];
///
/// append(&mut a, &mut b);
///
/// assert_eq!(a, &['r', 'u', 's', 't']);
/// assert!(b.is_empty());
/// ```
///
/// [`Vec::append`]: ../../std/vec/struct.Vec.html#method.append
#[doc(alias = "memcpy")]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_intrinsic_copy", since = "1.83.0")]
#[inline(always)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_diagnostic_item = "ptr_copy_nonoverlapping"]
pub const unsafe fn copy_nonoverlapping<T>(src: *const T, dst: *mut T, count: usize) {
    ub_checks::assert_unsafe_precondition!(
        check_language_ub,
        "ptr::copy_nonoverlapping requires that both pointer arguments are aligned and non-null \
        and the specified memory ranges do not overlap",
        (
            src: *const () = src as *const (),
            dst: *mut () = dst as *mut (),
            size: usize = size_of::<T>(),
            align: usize = align_of::<T>(),
            count: usize = count,
        ) => {
            let zero_size = count == 0 || size == 0;
            ub_checks::maybe_is_aligned_and_not_null(src, align, zero_size)
                && ub_checks::maybe_is_aligned_and_not_null(dst, align, zero_size)
                && ub_checks::maybe_is_nonoverlapping(src, dst, size, count)
        }
    );

    // SAFETY: the safety contract for `copy_nonoverlapping` must be
    // upheld by the caller.
    unsafe { crate::intrinsics::copy_nonoverlapping(src, dst, count) }
}

/// 从 `src` 向 `dst` 复制 `count * size_of::<T>()` 个字节。源位置
/// 和目标位置可以重叠。
///
/// 如果源位置和目标位置*永远*不会重叠，
/// 可以改用 [`copy_nonoverlapping`]。
///
/// `copy` 在语义上等价于 C 的 [`memmove`]，但
/// 源参数和目标参数的位置是交换的，
/// 并且 `count` 数的是 `T` 的个数而不是字节数。
/// 复制的过程就像把这些字节从 `src` 复制到
/// 一个临时数组，然后再从这个数组复制到 `dst`。
///
/// 这个复制是“无类型的”，意思是数据可以是未初始化的，或者以其他方式违反
/// `T` 的要求。初始化状态会被精确保留。
///
/// [`memmove`]: https://en.cppreference.com/w/c/string/byte/memmove
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `src` 必须对 `count * size_of::<T>()` 个字节的读取[有效][valid]，或者这个数量必须是 0。
///
/// * `dst` 必须对 `count * size_of::<T>()` 个字节的写入[有效][valid]，或者这个数量必须是 0，
///   而且 `dst` 必须保持有效，即使在为复制 `count * size_of::<T>()` 个字节而读取 `src` 时也是如此。（这
///   意味着如果内存范围重叠，`dst` 指针不能因为读取 `src` 而失效。）
///
/// * `src` 和 `dst` 都必须正确对齐。
///
/// 和 [`read`] 一样，`copy` 会创建 `T` 的一个按位复制的副本，不管
/// `T` 是不是 [`Copy`]。如果 `T` 不是 [`Copy`]，同时使用
/// 从 `*src` 开始的区域中的值和从 `*dst` 开始的区域中的值可能
/// [违反内存安全][read-ownership]。
///
/// 注意，即使实际复制的大小（`count * size_of::<T>()`）是
/// `0`，这些指针也必须正确对齐。
///
/// [`read`]: crate::ptr::read
/// [read-ownership]: crate::ptr::read#ownership-of-the-returned-value
/// [valid]: crate::ptr#safety
///
/// # <a id="examples"></a>示例
///
/// 从一个不安全的缓冲区高效地创建一个 Rust 向量：
///
/// ```
/// use std::ptr;
///
/// /// # Safety
/// ///
/// /// * `ptr` must be correctly aligned for its type and non-zero.
/// /// * `ptr` must be valid for reads of `elts` contiguous elements of type `T`.
/// /// * Those elements must not be used after calling this function unless `T: Copy`.
/// # #[allow(dead_code)]
/// unsafe fn from_buf_raw<T>(ptr: *const T, elts: usize) -> Vec<T> {
///     let mut dst = Vec::with_capacity(elts);
///
///     // SAFETY: Our precondition ensures the source is aligned and valid,
///     // and `Vec::with_capacity` ensures that we have usable space to write them.
///     unsafe { ptr::copy(ptr, dst.as_mut_ptr(), elts); }
///
///     // SAFETY: We created it with this much capacity earlier,
///     // and the previous `copy` has initialized these elements.
///     unsafe { dst.set_len(elts); }
///     dst
/// }
/// ```
#[doc(alias = "memmove")]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_intrinsic_copy", since = "1.83.0")]
#[inline(always)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_diagnostic_item = "ptr_copy"]
pub const unsafe fn copy<T>(src: *const T, dst: *mut T, count: usize) {
    // SAFETY: the safety contract for `copy` must be upheld by the caller.
    unsafe {
        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "ptr::copy requires that both pointer arguments are aligned and non-null",
            (
                src: *const () = src as *const (),
                dst: *mut () = dst as *mut (),
                align: usize = align_of::<T>(),
                zero_size: bool = T::IS_ZST || count == 0,
            ) =>
            ub_checks::maybe_is_aligned_and_not_null(src, align, zero_size)
                && ub_checks::maybe_is_aligned_and_not_null(dst, align, zero_size)
        );
        crate::intrinsics::copy(src, dst, count)
    }
}

/// 把从 `dst` 开始的 `count * size_of::<T>()` 个字节的内存设置为
/// `val`。
///
/// `write_bytes` 和 C 的 [`memset`] 类似，但它把 `count *
/// size_of::<T>()` 个字节设置为 `val`。
///
/// [`memset`]: https://en.cppreference.com/w/c/string/byte/memset
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `dst` 必须对 `count * size_of::<T>()` 个字节的写入[有效][valid]，或者这个数量必须是 0。
///
/// * `dst` 必须正确对齐。
///
/// 注意，即使实际复制的大小（`count * size_of::<T>()`）是
/// `0`，这个指针也必须正确对齐。
///
/// 此外，注意用这种方式改变 `*dst`，如果写入的字节不是某个
/// `T` 的有效表示，之后很容易导致未定义行为（UB）。例如，
/// 下面是这个函数的一种**不正确**用法：
///
/// ```rust,no_run
/// unsafe {
///     let mut value: u8 = 0;
///     let ptr: *mut bool = &mut value as *mut u8 as *mut bool;
///     let _bool = ptr.read(); // This is fine, `ptr` points to a valid `bool`.
///     ptr.write_bytes(42u8, 1); // This function itself does not cause UB...
///     let _bool = ptr.read(); // ...but it makes this operation UB! ⚠️
/// }
/// ```
///
/// [valid]: crate::ptr#safety
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// use std::ptr;
///
/// let mut vec = vec![0u32; 4];
/// unsafe {
///     let vec_ptr = vec.as_mut_ptr();
///     ptr::write_bytes(vec_ptr, 0xfe, 2);
/// }
/// assert_eq!(vec, [0xfefefefe, 0xfefefefe, 0, 0]);
/// ```
#[doc(alias = "memset")]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_ptr_write", since = "1.83.0")]
#[inline(always)]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[rustc_diagnostic_item = "ptr_write_bytes"]
pub const unsafe fn write_bytes<T>(dst: *mut T, val: u8, count: usize) {
    // SAFETY: the safety contract for `write_bytes` must be upheld by the caller.
    unsafe {
        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "ptr::write_bytes requires that the destination pointer is aligned and non-null",
            (
                addr: *const () = dst as *const (),
                align: usize = align_of::<T>(),
                zero_size: bool = T::IS_ZST || count == 0,
            ) => ub_checks::maybe_is_aligned_and_not_null(addr, align, zero_size)
        );
        crate::intrinsics::write_bytes(dst, val, count)
    }
}

/// 运行被指向的值的析构函数（如果有的话）。
///
/// 这和调用 [`ptr::read`] 并丢弃
/// 结果几乎是相同的，但有下面这些优点：
// FIXME: say something more useful than "almost the same"?
// There are open questions here: `read` requires the value to be fully valid, e.g. if `T` is a
// `bool` it must be 0 or 1, if it is a reference then it must be dereferenceable. `drop_in_place`
// only requires that `*to_drop` be "valid for dropping" and we have not defined what that means. In
// Miri it currently (May 2024) requires nothing at all for types without drop glue.
///
/// * 必须用 `drop_in_place` 来丢弃无大小类型，例如
///   trait 对象，因为它们不能被读出到栈上并
///   正常丢弃。
///
/// * 在丢弃手动分配的内存时，这样做比用 [`ptr::read`]
///   对优化器更友好（例如在以下东西的实现中：
///   `Box`/`Rc`/`Vec`），因为编译器不需要证明省略这次复制
///   是健全的。
///
/// * 它可以用来丢弃[被固定][pinned]的数据，只要 `T` 不是 `repr(packed)`
///   （被固定的数据在丢弃前不能被移动）。
///
/// 未对齐的值不能就地丢弃，必须先把它们复制到一个对齐的
/// 位置，用的是 [`ptr::read_unaligned`]。对于 packed 结构体，这个移动
/// 是由编译器自动完成的。这意味着 packed 结构体的字段
/// 不是就地丢弃的。
///
/// [`ptr::read`]: self::read
/// [`ptr::read_unaligned`]: self::read_unaligned
/// [pinned]: crate::pin
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `to_drop` 必须对读取和写入都[有效][valid]。
///
/// * `to_drop` 必须正确对齐，即使 `T` 的大小是 0。
///
/// * `to_drop` 必须非空，即使 `T` 的大小是 0。
///
/// * `to_drop` 指向的值必须是可以有效丢弃的，这可能意味着
///   它必须维持额外的不变量。这些不变量取决于
///   被丢弃的值的类型。例如，在丢弃一个 Box 时，这个 box 的
///   指向堆的指针必须是有效的。
///
/// * 在 `drop_in_place` 执行期间，访问
///   `to_drop` 各部分的唯一方式是通过 `&mut self` 引用，这些引用被提供给
///   `drop_in_place` 调用的 `Drop::drop` 方法。
///
/// 此外，如果 `T` 不是 [`Copy`]，在
/// 调用 `drop_in_place` 之后使用被指向的值可能导致未定义行为。注意 `*to_drop =
/// foo` 算作使用，因为它会导致这个值再次被
/// 丢弃。[`write()`] 可以用来覆盖数据而不丢弃
/// 它。
///
/// [valid]: self#safety
///
/// # <a id="examples"></a>示例
///
/// 手动从向量中移除最后一项：
///
/// ```
/// use std::ptr;
/// use std::rc::Rc;
///
/// let last = Rc::new(1);
/// let weak = Rc::downgrade(&last);
///
/// let mut v = vec![Rc::new(0), last];
///
/// unsafe {
///     // Get a raw pointer to the last element in `v`.
///     let ptr = &mut v[1] as *mut _;
///     // Shorten `v` to prevent the last item from being dropped. We do that first,
///     // to prevent issues if the `drop_in_place` below panics.
///     v.set_len(1);
///     // Without a call `drop_in_place`, the last item would never be dropped,
///     // and the memory it manages would be leaked.
///     ptr::drop_in_place(ptr);
/// }
///
/// assert_eq!(v, &[0.into()]);
///
/// // Ensure that the last item was dropped.
/// assert!(weak.upgrade().is_none());
/// ```
#[inline(always)]
#[stable(feature = "drop_in_place", since = "1.8.0")]
#[rustc_diagnostic_item = "ptr_drop_in_place"]
#[rustc_const_unstable(feature = "const_drop_in_place", issue = "109342")]
pub const unsafe fn drop_in_place<T: PointeeSized>(to_drop: *mut T)
where
    T: [const] Destruct,
{
    // Due to historic reasons, `drop_in_place` takes a pointer rather than a reference,
    // which results in worse codegen since we don't apply noalias/dereferenceable llvm
    // attributes to pointer arguments. To workaround this without breaking public
    // interface, `drop_in_place` calls the lang item, rather than being one directly.

    // SAFETY:
    // - compiler glue has the same safety requirements as this function
    // - the pointer must be valid as per the safety requirement of this function
    unsafe { drop_glue(&mut *to_drop) }
}

/// `drop_in_place` 的辅助函数。编译器会把它替换成实际的丢弃胶水（drop glue）。
#[lang = "drop_glue"]
pub(crate) const unsafe fn drop_glue<T: PointeeSized>(_: &mut T)
where
    T: [const] Destruct,
{
    // Code here does not matter - this is replaced by the
    // real drop glue by the compiler.
}

/// 创建一个空的裸指针。
///
/// 这个函数等价于把这个指针零初始化：
/// `MaybeUninit::<*const T>::zeroed().assume_init()`。
/// 得到的指针的地址是 0。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::ptr;
///
/// let p: *const i32 = ptr::null();
/// assert!(p.is_null());
/// assert_eq!(p as usize, 0); // this pointer has the address 0
/// ```
#[inline(always)]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_promotable]
#[rustc_const_stable(feature = "const_ptr_null", since = "1.24.0")]
#[rustc_diagnostic_item = "ptr_null"]
pub const fn null<T: PointeeSized + Thin>() -> *const T {
    from_raw_parts(without_provenance::<()>(0), ())
}

/// 创建一个空的可变裸指针。
///
/// 这个函数等价于把这个指针零初始化：
/// `MaybeUninit::<*mut T>::zeroed().assume_init()`。
/// 得到的指针的地址是 0。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::ptr;
///
/// let p: *mut i32 = ptr::null_mut();
/// assert!(p.is_null());
/// assert_eq!(p as usize, 0); // this pointer has the address 0
/// ```
#[inline(always)]
#[must_use]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_promotable]
#[rustc_const_stable(feature = "const_ptr_null", since = "1.24.0")]
#[rustc_diagnostic_item = "ptr_null_mut"]
pub const fn null_mut<T: PointeeSized + Thin>() -> *mut T {
    from_raw_parts_mut(without_provenance_mut::<()>(0), ())
}

/// 创建一个指针，它有给定的地址，但没有[来源信息][crate::ptr#provenance]。
///
/// 这等价于 `ptr::null().with_addr(addr)`。
///
/// 没有来源信息，这个指针就没有和任何实际的分配相关联。这样的
/// 无来源信息的指针可以用于零大小的内存访问（如果对齐合适的话），但
/// 用无来源信息的指针进行非零大小的内存访问是未定义行为（UB）。无来源信息的指针
/// 只不过是一个伪装的 `usize` 地址。
///
/// 这和 `addr as *const T` 不同，后者创建的指针会选取一个之前
/// 暴露的来源信息。关于那个操作的更多细节，请看 [`with_exposed_provenance`]。
///
/// 这是一个[严格的来源信息（Strict Provenance）][crate::ptr#strict-provenance] API。
#[inline(always)]
#[must_use]
#[stable(feature = "strict_provenance", since = "1.84.0")]
#[rustc_const_stable(feature = "strict_provenance", since = "1.84.0")]
#[rustc_diagnostic_item = "ptr_without_provenance"]
pub const fn without_provenance<T>(addr: usize) -> *const T {
    without_provenance_mut(addr)
}

/// 创建一个新指针，它是悬垂的，但非空并且满足对齐要求。
///
/// 这对于初始化那些延迟分配内存的类型很有用，就像
/// `Vec::new` 所做的那样。
///
/// 注意，返回的指针的地址有可能
/// 是一个有效指针的地址，这意味着不能把它用作
/// 表示“尚未初始化”的哨兵值。
/// 延迟分配内存的类型必须用其他方式来跟踪初始化状态。
#[inline(always)]
#[must_use]
#[stable(feature = "strict_provenance", since = "1.84.0")]
#[rustc_const_stable(feature = "strict_provenance", since = "1.84.0")]
pub const fn dangling<T>() -> *const T {
    dangling_mut()
}

/// 创建一个指针，它有给定的地址，但没有[来源信息][crate::ptr#provenance]。
///
/// 这等价于 `ptr::null_mut().with_addr(addr)`。
///
/// 没有来源信息，这个指针就没有和任何实际的分配相关联。这样的
/// 无来源信息的指针可以用于零大小的内存访问（如果对齐合适的话），但
/// 用无来源信息的指针进行非零大小的内存访问是未定义行为（UB）。无来源信息的指针
/// 只不过是一个伪装的 `usize` 地址。
///
/// 这和 `addr as *mut T` 不同，后者创建的指针会选取一个之前
/// 暴露的来源信息。关于那个操作的更多细节，请看 [`with_exposed_provenance_mut`]。
///
/// 这是一个[严格的来源信息（Strict Provenance）][crate::ptr#strict-provenance] API。
#[inline(always)]
#[must_use]
#[stable(feature = "strict_provenance", since = "1.84.0")]
#[rustc_const_stable(feature = "strict_provenance", since = "1.84.0")]
#[rustc_diagnostic_item = "ptr_without_provenance_mut"]
#[allow(integer_to_ptr_transmutes)] // Expected semantics here.
pub const fn without_provenance_mut<T>(addr: usize) -> *mut T {
    // An int-to-pointer transmute currently has exactly the intended semantics: it creates a
    // pointer without provenance. Note that this is *not* a stable guarantee about transmute
    // semantics, it relies on sysroot crates having special status.
    // SAFETY: every valid integer is also a valid pointer (as long as you don't dereference that
    // pointer).
    unsafe { mem::transmute(addr) }
}

/// 创建一个新指针，它是悬垂的，但非空并且满足对齐要求。
///
/// 这对于初始化那些延迟分配内存的类型很有用，就像
/// `Vec::new` 所做的那样。
///
/// 注意，返回的指针的地址有可能
/// 是一个有效指针的地址，这意味着不能把它用作
/// 表示“尚未初始化”的哨兵值。
/// 延迟分配内存的类型必须用其他方式来跟踪初始化状态。
#[inline(always)]
#[must_use]
#[stable(feature = "strict_provenance", since = "1.84.0")]
#[rustc_const_stable(feature = "strict_provenance", since = "1.84.0")]
pub const fn dangling_mut<T>() -> *mut T {
    NonNull::dangling().as_ptr()
}

/// 把一个地址转换回指针，并带上一些之前“暴露”的
/// [来源信息][crate::ptr#provenance]。
///
/// 这完全等价于 `addr as *const T`。返回的指针的来源信息是
/// *某个*之前被暴露过的指针的来源信息，暴露的方式是把它传给
/// [`expose_provenance`][pointer::expose_provenance]，或者做一个 `ptr as usize` 转换。此外，
/// 不受 Rust 抽象机控制的内存（例如 MMIO 寄存器）
/// 总是被认为可以用暴露的来源信息访问，只要这块内存和
/// 抽象机会使用的内存（例如栈、堆和静态变量）不相交。
///
/// 究竟会选取哪个来源信息并未指定。编译器会尽最大努力为你选取
/// “正确的”来源信息（不管它是什么），但目前我们无法提供任何
/// 关于得到的指针会有哪个来源信息的保证——因此也
/// 没有明确的规范说明得到的指针可以访问哪些内存。
///
/// 如果*没有*之前“暴露”的来源信息能为返回的指针的
/// 使用方式提供依据，程序就有未定义行为。特别是，别名规则仍然适用：
/// 由于别名访问而失效的指针和引用不能再
/// 使用，即使它们已经被暴露过！
///
/// 由于固有的歧义，帮助你
/// 遵守 Rust 内存模型的工具可能不支持这个操作。推荐使用[严格的
/// 来源信息（Strict Provenance）][self#strict-provenance] API，例如 [`with_addr`][pointer::with_addr]，只要
/// 有可能就这么做。
///
/// 在大多数平台上，这会产生一个和地址字节相同的值。
/// 需要在指针中存储额外信息的平台可能不支持这个操作，
/// 因为通常不可能真正*计算*出返回的指针
/// 应该选取哪个来源信息。
///
/// 这是一个[暴露的来源信息（Exposed Provenance）][crate::ptr#exposed-provenance] API。
#[must_use]
#[inline(always)]
#[stable(feature = "exposed_provenance", since = "1.84.0")]
#[rustc_const_stable(feature = "const_exposed_provenance", since = "1.91.0")]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[allow(implicit_provenance_casts)] // this *is* the explicit provenance API one should use instead
pub const fn with_exposed_provenance<T>(addr: usize) -> *const T {
    addr as *const T
}

/// 把一个地址转换回可变指针，并带上一些之前“暴露”的
/// [来源信息][crate::ptr#provenance]。
///
/// 这完全等价于 `addr as *mut T`。返回的指针的来源信息是
/// *某个*之前被暴露过的指针的来源信息，暴露的方式是把它传给
/// [`expose_provenance`][pointer::expose_provenance]，或者做一个 `ptr as usize` 转换。此外，
/// 不受 Rust 抽象机控制的内存（例如 MMIO 寄存器）
/// 总是被认为可以用暴露的来源信息访问，只要这块内存和
/// 抽象机会使用的内存（例如栈、堆和静态变量）不相交。
///
/// 究竟会选取哪个来源信息并未指定。编译器会尽最大努力为你选取
/// “正确的”来源信息（不管它是什么），但目前我们无法提供任何
/// 关于得到的指针会有哪个来源信息的保证——因此也
/// 没有明确的规范说明得到的指针可以访问哪些内存。
///
/// 如果*没有*之前“暴露”的来源信息能为返回的指针的
/// 使用方式提供依据，程序就有未定义行为。特别是，别名规则仍然适用：
/// 由于别名访问而失效的指针和引用不能再
/// 使用，即使它们已经被暴露过！
///
/// 由于固有的歧义，帮助你
/// 遵守 Rust 内存模型的工具可能不支持这个操作。推荐使用[严格的
/// 来源信息（Strict Provenance）][self#strict-provenance] API，例如 [`with_addr`][pointer::with_addr]，只要
/// 有可能就这么做。
///
/// 在大多数平台上，这会产生一个和地址字节相同的值。
/// 需要在指针中存储额外信息的平台可能不支持这个操作，
/// 因为通常不可能真正*计算*出返回的指针
/// 应该选取哪个来源信息。
///
/// 这是一个[暴露的来源信息（Exposed Provenance）][crate::ptr#exposed-provenance] API。
#[must_use]
#[inline(always)]
#[stable(feature = "exposed_provenance", since = "1.84.0")]
#[rustc_const_stable(feature = "const_exposed_provenance", since = "1.91.0")]
#[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
#[allow(implicit_provenance_casts)] // this *is* the explicit provenance API one should use instead
pub const fn with_exposed_provenance_mut<T>(addr: usize) -> *mut T {
    addr as *mut T
}

/// 把一个引用转换为裸指针。
///
/// 对于 `r: &T`，`from_ref(r)` 等价于 `r as *const T`（除了下面提到的注意事项），
/// 但它稍微安全一点，因为它绝不会悄悄地改变类型或可变性，特别是当
/// 代码被重构的时候。
///
/// 调用者必须确保被指向的东西比这个函数返回的指针活得更久，否则它
/// 最终会悬垂。
///
/// 调用者还必须确保永远不会用这个指针或从它派生的任何指针
/// 写入这个指针（非传递地）指向的内存（在 `UnsafeCell` 内部除外）。如果
/// 你需要修改被指向的东西，请用 [`from_mut`]。具体来说，要把可变引用 `m:
/// &mut T` 转换为 `*const T`，优先用 `from_mut(m).cast_const()` 来得到一个以后可以
/// 用来修改的指针。
///
/// ## <a id="interaction-with-lifetime-extension"></a>和生命周期延长规则的交互
///
/// 注意，这和尾表达式中临时值的生命周期延长规则有一些微妙的交互。
/// 下面这段代码是合法的，虽然方式并不明显：
/// ```rust
/// # type T = i32;
/// # fn foo() -> T { 42 }
/// // The temporary holding the return value of `foo` has its lifetime extended,
/// // because the surrounding expression involves no function call.
/// let p = &foo() as *const T;
/// unsafe { p.read() };
/// ```
/// 天真地把这个转换换成 `from_ref` 是不合法的：
/// ```rust,no_run
/// # use std::ptr;
/// # type T = i32;
/// # fn foo() -> T { 42 }
/// // The temporary holding the return value of `foo` does *not* have its lifetime extended,
/// // because the surrounding expression involves a function call.
/// let p = ptr::from_ref(&foo());
/// unsafe { p.read() }; // UB! Reading from a dangling pointer ⚠️
/// ```
/// 推荐的写法是在涉及裸指针时
/// 避免依赖生命周期延长：
/// ```rust
/// # use std::ptr;
/// # type T = i32;
/// # fn foo() -> T { 42 }
/// let x = foo();
/// let p = ptr::from_ref(&x);
/// unsafe { p.read() };
/// ```
#[inline(always)]
#[must_use]
#[stable(feature = "ptr_from_ref", since = "1.76.0")]
#[rustc_const_stable(feature = "ptr_from_ref", since = "1.76.0")]
#[lint::never_returns_null_ptr]
#[rustc_diagnostic_item = "ptr_from_ref"]
pub const fn from_ref<T: PointeeSized>(r: &T) -> *const T {
    r
}

/// 把一个可变引用转换为裸指针。
///
/// 对于 `r: &mut T`，`from_mut(r)` 等价于 `r as *mut T`（除了下面提到的
/// 注意事项），但它稍微安全一点，因为它绝不会悄悄地改变类型或可变性，特别是当
/// 代码被重构的时候。
///
/// 调用者必须确保被指向的东西比这个函数返回的指针活得更久，否则它
/// 最终会悬垂。
///
/// ## <a id="interaction-with-lifetime-extension"></a>和生命周期延长规则的交互
///
/// 注意，这和尾表达式中临时值的生命周期延长规则有一些微妙的交互。
/// 下面这段代码是合法的，虽然方式并不明显：
/// ```rust
/// # type T = i32;
/// # fn foo() -> T { 42 }
/// // The temporary holding the return value of `foo` has its lifetime extended,
/// // because the surrounding expression involves no function call.
/// let p = &mut foo() as *mut T;
/// unsafe { p.write(T::default()) };
/// ```
/// 天真地把这个转换换成 `from_mut` 是不合法的：
/// ```rust,no_run
/// # use std::ptr;
/// # type T = i32;
/// # fn foo() -> T { 42 }
/// // The temporary holding the return value of `foo` does *not* have its lifetime extended,
/// // because the surrounding expression involves a function call.
/// let p = ptr::from_mut(&mut foo());
/// unsafe { p.write(T::default()) }; // UB! Writing to a dangling pointer ⚠️
/// ```
/// 推荐的写法是在涉及裸指针时
/// 避免依赖生命周期延长：
/// ```rust
/// # use std::ptr;
/// # type T = i32;
/// # fn foo() -> T { 42 }
/// let mut x = foo();
/// let p = ptr::from_mut(&mut x);
/// unsafe { p.write(T::default()) };
/// ```
#[inline(always)]
#[must_use]
#[stable(feature = "ptr_from_ref", since = "1.76.0")]
#[rustc_const_stable(feature = "ptr_from_ref", since = "1.76.0")]
#[lint::never_returns_null_ptr]
pub const fn from_mut<T: PointeeSized>(r: &mut T) -> *mut T {
    r
}

/// 用一个指针和一个长度构成一个裸切片。
///
/// `len` 参数是**元素**的个数，而不是字节数。
///
/// 这个函数是安全的，但实际使用它的返回值是不安全的。
/// 关于切片的安全要求，请看 [`slice::from_raw_parts`] 的文档。
///
/// [`slice::from_raw_parts`]: crate::slice::from_raw_parts
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// use std::ptr;
///
/// // create a slice pointer when starting out with a pointer to the first element
/// let x = [5, 6, 7];
/// let raw_pointer = x.as_ptr();
/// let slice = ptr::slice_from_raw_parts(raw_pointer, 3);
/// assert_eq!(unsafe { &*slice }[2], 7);
/// ```
///
/// 在解引用这个裸切片之前，你必须确保指针有效且不为空。
/// 切片引用绝不能有空指针，即使它是空的。
///
/// ```rust,should_panic
/// use std::ptr;
/// let danger: *const [u8] = ptr::slice_from_raw_parts(ptr::null(), 0);
/// unsafe {
///     danger.as_ref().expect("references must not be null");
/// }
/// ```
#[inline]
#[stable(feature = "slice_from_raw_parts", since = "1.42.0")]
#[rustc_const_stable(feature = "const_slice_from_raw_parts", since = "1.64.0")]
#[rustc_diagnostic_item = "ptr_slice_from_raw_parts"]
pub const fn slice_from_raw_parts<T>(data: *const T, len: usize) -> *const [T] {
    from_raw_parts(data, len)
}

/// 用一个指针和一个长度构成一个裸可变切片。
///
/// `len` 参数是**元素**的个数，而不是字节数。
///
/// 和 [`slice_from_raw_parts`] 的功能相同，只是
/// 返回的是裸可变切片，而不是裸不可变切片。
///
/// 这个函数是安全的，但实际使用它的返回值是不安全的。
/// 关于切片的安全要求，请看 [`slice::from_raw_parts_mut`] 的文档。
///
/// [`slice::from_raw_parts_mut`]: crate::slice::from_raw_parts_mut
///
/// # <a id="examples"></a>示例
///
/// ```rust
/// use std::ptr;
///
/// let x = &mut [5, 6, 7];
/// let raw_pointer = x.as_mut_ptr();
/// let slice = ptr::slice_from_raw_parts_mut(raw_pointer, 3);
///
/// unsafe {
///     (*slice)[2] = 99; // assign a value at an index in the slice
/// };
///
/// assert_eq!(unsafe { &*slice }[2], 99);
/// ```
///
/// 在解引用这个裸切片之前，你必须确保指针有效且不为空。
/// 切片引用绝不能有空指针，即使它是空的。
///
/// ```rust,should_panic
/// use std::ptr;
/// let danger: *mut [u8] = ptr::slice_from_raw_parts_mut(ptr::null_mut(), 0);
/// unsafe {
///     danger.as_mut().expect("references must not be null");
/// }
/// ```
#[inline]
#[stable(feature = "slice_from_raw_parts", since = "1.42.0")]
#[rustc_const_stable(feature = "const_slice_from_raw_parts_mut", since = "1.83.0")]
#[rustc_diagnostic_item = "ptr_slice_from_raw_parts_mut"]
pub const fn slice_from_raw_parts_mut<T>(data: *mut T, len: usize) -> *mut [T] {
    from_raw_parts_mut(data, len)
}

/// 交换两个相同类型的可变位置上的值，不
/// 把任何一个置为未初始化。
///
/// 除了下面这些例外，这个函数在语义上
/// 等价于 [`mem::swap`]：
///
/// * 它操作的是裸指针而不是引用。如果有
///   引用可用，应该优先用 [`mem::swap`]。
///
/// * 被指向的两个值可以重叠。如果这些值确实重叠，那么会
///   使用 `x` 那边重叠的内存区域。下面的第二个例子
///   演示了这一点。
///
/// * 这个操作是“无类型的”，意思是数据可以是未初始化的，或者以其他方式违反
///   `T` 的要求。初始化状态会被精确保留。
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `x` 和 `y` 都必须对读取和写入[有效][valid]。即使通过
///   另一个指针进行了写入，它们也必须保持有效。（这意味着如果内存范围重叠，
///   这两个指针之间不能存在别名限制。）
///
/// * `x` 和 `y` 都必须正确对齐。
///
/// 注意，即使 `T` 的大小是 `0`，这些指针也必须正确对齐。
///
/// [valid]: self#safety
///
/// # <a id="examples"></a>示例
///
/// 交换两个不重叠的区域：
///
/// ```
/// use std::ptr;
///
/// let mut array = [0, 1, 2, 3];
///
/// let (x, y) = array.split_at_mut(2);
/// let x = x.as_mut_ptr().cast::<[u32; 2]>(); // this is `array[0..2]`
/// let y = y.as_mut_ptr().cast::<[u32; 2]>(); // this is `array[2..4]`
///
/// unsafe {
///     ptr::swap(x, y);
///     assert_eq!([2, 3, 0, 1], array);
/// }
/// ```
///
/// 交换两个重叠的区域：
///
/// ```
/// use std::ptr;
///
/// let mut array: [i32; 4] = [0, 1, 2, 3];
///
/// let array_ptr: *mut i32 = array.as_mut_ptr();
///
/// let x = array_ptr as *mut [i32; 3]; // this is `array[0..3]`
/// let y = unsafe { array_ptr.add(1) } as *mut [i32; 3]; // this is `array[1..4]`
///
/// unsafe {
///     ptr::swap(x, y);
///     // The indices `1..3` of the slice overlap between `x` and `y`.
///     // Reasonable results would be for to them be `[2, 3]`, so that indices `0..3` are
///     // `[1, 2, 3]` (matching `y` before the `swap`); or for them to be `[0, 1]`
///     // so that indices `1..4` are `[0, 1, 2]` (matching `x` before the `swap`).
///     // This implementation is defined to make the latter choice.
///     assert_eq!([1, 0, 1, 2], array);
/// }
/// ```
#[inline(always)]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_swap", since = "1.85.0")]
#[rustc_diagnostic_item = "ptr_swap"]
pub const unsafe fn swap<T>(x: *mut T, y: *mut T) {
    // Give ourselves some scratch space to work with.
    // We do not have to worry about drops: `MaybeUninit` does nothing when dropped.
    let mut tmp = MaybeUninit::<T>::uninit();

    // Perform the swap
    // SAFETY: the caller must guarantee that `x` and `y` are
    // valid for writes and properly aligned. `tmp` cannot be
    // overlapping either `x` or `y` because `tmp` was just allocated
    // on the stack as a separate allocation.
    unsafe {
        copy_nonoverlapping(x, tmp.as_mut_ptr(), 1);
        copy(y, x, 1); // `x` and `y` may overlap
        copy_nonoverlapping(tmp.as_ptr(), y, 1);
    }
}

/// 在两个内存区域之间交换 `count * size_of::<T>()` 个字节，这两个区域分别
/// 从 `x` 和 `y` 开始。这两个区域*不*能重叠。
///
/// 这个操作是“无类型的”，意思是数据可以是未初始化的，或者以其他方式违反
/// `T` 的要求。初始化状态会被精确保留。
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `x` 和 `y` 都必须对 `count *
///   size_of::<T>()` 个字节的读取和写入[有效][valid]。
///
/// * `x` 和 `y` 都必须正确对齐。
///
/// * 从 `x` 开始、大小为 `count *
///   size_of::<T>()` 个字节的内存区域*不*能和另一个内存区域
///   重叠，那个区域从 `y` 开始，大小相同。
///
/// 注意，即使实际复制的大小（`count * size_of::<T>()`）是 `0`，
/// 这些指针也必须正确对齐。
///
/// [valid]: self#safety
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// use std::ptr;
///
/// let mut x = [1, 2, 3, 4];
/// let mut y = [7, 8, 9];
///
/// unsafe {
///     ptr::swap_nonoverlapping(x.as_mut_ptr(), y.as_mut_ptr(), 2);
/// }
///
/// assert_eq!(x, [7, 8, 3, 4]);
/// assert_eq!(y, [1, 2, 9]);
/// ```
#[inline]
#[stable(feature = "swap_nonoverlapping", since = "1.27.0")]
#[rustc_const_stable(feature = "const_swap_nonoverlapping", since = "1.88.0")]
#[rustc_diagnostic_item = "ptr_swap_nonoverlapping"]
#[rustc_allow_const_fn_unstable(const_eval_select)] // both implementations behave the same
#[track_caller]
pub const unsafe fn swap_nonoverlapping<T>(x: *mut T, y: *mut T, count: usize) {
    ub_checks::assert_unsafe_precondition!(
        check_library_ub,
        "ptr::swap_nonoverlapping requires that both pointer arguments are aligned and non-null \
        and the specified memory ranges do not overlap",
        (
            x: *mut () = x as *mut (),
            y: *mut () = y as *mut (),
            size: usize = size_of::<T>(),
            align: usize = align_of::<T>(),
            count: usize = count,
        ) => {
            let zero_size = size == 0 || count == 0;
            ub_checks::maybe_is_aligned_and_not_null(x, align, zero_size)
                && ub_checks::maybe_is_aligned_and_not_null(y, align, zero_size)
                && ub_checks::maybe_is_nonoverlapping(x, y, size, count)
        }
    );

    const_eval_select!(
        @capture[T] { x: *mut T, y: *mut T, count: usize }:
        if const {
            // At compile-time we don't need all the special code below.
            // SAFETY: Same preconditions as this function
            unsafe { swap_nonoverlapping_const(x, y, count) }
        } else {
            // Going though a slice here helps codegen know the size fits in `isize`
            let slice = slice_from_raw_parts_mut(x, count);
            // SAFETY: This is all readable from the pointer, meaning it's one
            // allocation, and thus cannot be more than isize::MAX bytes.
            let bytes = unsafe { mem::size_of_val_raw::<[T]>(slice) };
            if let Some(bytes) = NonZero::new(bytes) {
                // SAFETY: These are the same ranges, just expressed in a different
                // type, so they're still non-overlapping.
                unsafe { swap_nonoverlapping_bytes(x.cast(), y.cast(), bytes) };
            }
        }
    )
}

/// 行为和安全条件和 [`swap_nonoverlapping`] 相同
#[inline]
const unsafe fn swap_nonoverlapping_const<T>(x: *mut T, y: *mut T, count: usize) {
    let mut i = 0;
    while i < count {
        // SAFETY: By precondition, `i` is in-bounds because it's below `n`
        let x = unsafe { x.add(i) };
        // SAFETY: By precondition, `i` is in-bounds because it's below `n`
        // and it's distinct from `x` since the ranges are non-overlapping
        let y = unsafe { y.add(i) };

        // SAFETY: we're only ever given pointers that are valid to read/write,
        // including being aligned, and nothing here panics so it's drop-safe.
        unsafe {
            // Note that it's critical that these use `copy_nonoverlapping`,
            // rather than `read`/`write`, to avoid #134713 if T has padding.
            let mut temp = MaybeUninit::<T>::uninit();
            copy_nonoverlapping(x, temp.as_mut_ptr(), 1);
            copy_nonoverlapping(y, x, 1);
            copy_nonoverlapping(temp.as_ptr(), y, 1);
        }

        i += 1;
    }
}

// Don't let MIR inline this, because we really want it to keep its noalias metadata
#[rustc_no_mir_inline]
#[inline]
fn swap_chunk<const N: usize>(x: &mut MaybeUninit<[u8; N]>, y: &mut MaybeUninit<[u8; N]>) {
    let a = *x;
    let b = *y;
    *x = b;
    *y = a;
}

#[inline]
unsafe fn swap_nonoverlapping_bytes(x: *mut u8, y: *mut u8, bytes: NonZero<usize>) {
    // Same as `swap_nonoverlapping::<[u8; N]>`.
    unsafe fn swap_nonoverlapping_chunks<const N: usize>(
        x: *mut MaybeUninit<[u8; N]>,
        y: *mut MaybeUninit<[u8; N]>,
        chunks: NonZero<usize>,
    ) {
        let chunks = chunks.get();
        for i in 0..chunks {
            // SAFETY: i is in [0, chunks) so the adds and dereferences are in-bounds.
            unsafe { swap_chunk(&mut *x.add(i), &mut *y.add(i)) };
        }
    }

    // Same as `swap_nonoverlapping_bytes`, but accepts at most 1+2+4=7 bytes
    #[inline]
    unsafe fn swap_nonoverlapping_short(x: *mut u8, y: *mut u8, bytes: NonZero<usize>) {
        // Tail handling for auto-vectorized code sometimes has element-at-a-time behaviour,
        // see <https://github.com/rust-lang/rust/issues/134946>.
        // By swapping as different sizes, rather than as a loop over bytes,
        // we make sure not to end up with, say, seven byte-at-a-time copies.

        let bytes = bytes.get();
        let mut i = 0;
        macro_rules! swap_prefix {
            ($($n:literal)+) => {$(
                if (bytes & $n) != 0 {
                    // SAFETY: `i` can only have the same bits set as those in bytes,
                    // so these `add`s are in-bounds of `bytes`.  But the bit for
                    // `$n` hasn't been set yet, so the `$n` bytes that `swap_chunk`
                    // will read and write are within the usable range.
                    unsafe { swap_chunk::<$n>(&mut*x.add(i).cast(), &mut*y.add(i).cast()) };
                    i |= $n;
                }
            )+};
        }
        swap_prefix!(4 2 1);
        debug_assert_eq!(i, bytes);
    }

    const CHUNK_SIZE: usize = size_of::<*const ()>();
    let bytes = bytes.get();

    let chunks = bytes / CHUNK_SIZE;
    let tail = bytes % CHUNK_SIZE;
    if let Some(chunks) = NonZero::new(chunks) {
        // SAFETY: this is bytes/CHUNK_SIZE*CHUNK_SIZE bytes, which is <= bytes,
        // so it's within the range of our non-overlapping bytes.
        unsafe { swap_nonoverlapping_chunks::<CHUNK_SIZE>(x.cast(), y.cast(), chunks) };
    }
    if let Some(tail) = NonZero::new(tail) {
        const { assert!(CHUNK_SIZE <= 8) };
        let delta = chunks * CHUNK_SIZE;
        // SAFETY: the tail length is below CHUNK SIZE because of the remainder,
        // and CHUNK_SIZE is at most 8 by the const assert, so tail <= 7
        unsafe { swap_nonoverlapping_short(x.add(delta), y.add(delta), tail) };
    }
}

/// 把 `src` 移动到 `dst` 所指向的位置，返回 `dst` 原来的值。
///
/// 两个值都不会被丢弃。
///
/// 这个函数在语义上等价于 [`mem::replace`]，只是它
/// 操作的是裸指针而不是引用。如果有
/// 引用可用，应该优先用 [`mem::replace`]。
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `dst` 必须对读取和写入都[有效][valid]，或者 `T` 必须是 ZST。
///
/// * `dst` 必须正确对齐。
///
/// * `dst` 必须指向一个类型为 `T` 的正确初始化的值。
///
/// 注意，即使 `T` 的大小是 `0`，这个指针也必须正确对齐。
///
/// [valid]: self#safety
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::ptr;
///
/// let mut rust = vec!['b', 'u', 's', 't'];
///
/// // `mem::replace` would have the same effect without requiring the unsafe
/// // block.
/// let b = unsafe {
///     ptr::replace(&mut rust[0], 'r')
/// };
///
/// assert_eq!(b, 'b');
/// assert_eq!(rust, &['r', 'u', 's', 't']);
/// ```
#[inline(always)]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_replace", since = "1.83.0")]
#[rustc_diagnostic_item = "ptr_replace"]
#[track_caller]
pub const unsafe fn replace<T>(dst: *mut T, src: T) -> T {
    // SAFETY: the caller must guarantee that `dst` is valid to be
    // cast to a mutable reference (valid for writes, aligned, initialized),
    // and cannot overlap `src` since `dst` must point to a distinct
    // allocation. We are excluding null (with a ZST check) before creating a reference.
    unsafe {
        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "ptr::replace requires that the pointer argument is aligned and non-null",
            (
                addr: *const () = dst as *const (),
                align: usize = align_of::<T>(),
                is_zst: bool = T::IS_ZST,
            ) => ub_checks::maybe_is_aligned_and_not_null(addr, align, is_zst)
        );
        if T::IS_ZST {
            // If `T` is a ZST, `dst` is allowed to be null. We therefore cannot create a reference
            // and call `mem::replace`. We still want full language UB though, so we need to
            // ensure `dst` is aligned. We therefore do a load and then forget the result.
            mem::forget(dst.read());
            // All values of type `T` are bit-identical, so we can just return `src` here.
            return src;
        }
        mem::replace(&mut *dst, src)
    }
}

/// 读取 `src` 中的值，但不移动它。这样
/// `src` 中的内存保持不变。
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `src` 必须对读取[有效][valid]，或者 `T` 必须是 ZST。
///
/// * `src` 必须正确对齐。如果没有对齐，请用 [`read_unaligned`] 来
///   代替。
///
/// * `src` 必须指向一个类型为 `T` 的正确初始化的值。
///
/// 注意，即使 `T` 的大小是 `0`，这个指针也必须正确对齐。
///
/// 要注意[返回值的所有权](#ownership-of-the-returned-value)问题。
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// let x = 12;
/// let y = &x as *const i32;
///
/// unsafe {
///     assert_eq!(std::ptr::read(y), 12);
/// }
/// ```
///
/// 手动实现 [`mem::swap`]：
///
/// ```
/// use std::ptr;
///
/// fn swap<T>(a: &mut T, b: &mut T) {
///     unsafe {
///         // Create a bitwise copy of the value at `a` in `tmp`.
///         let tmp = ptr::read(a);
///
///         // Exiting at this point (either by explicitly returning or by
///         // calling a function which panics) would cause the value in `tmp` to
///         // be dropped while the same value is still referenced by `a`. This
///         // could trigger undefined behavior if `T` is not `Copy`.
///
///         // Create a bitwise copy of the value at `b` in `a`.
///         // This is safe because mutable references cannot alias.
///         ptr::copy_nonoverlapping(b, a, 1);
///
///         // As above, exiting here could trigger undefined behavior because
///         // the same value is referenced by `a` and `b`.
///
///         // Move `tmp` into `b`.
///         ptr::write(b, tmp);
///
///         // `tmp` has been moved (`write` takes ownership of its second argument),
///         // so nothing is dropped implicitly here.
///     }
/// }
///
/// let mut foo = "foo".to_owned();
/// let mut bar = "bar".to_owned();
///
/// swap(&mut foo, &mut bar);
///
/// assert_eq!(foo, "bar");
/// assert_eq!(bar, "foo");
/// ```
///
/// ## <a id="ownership-of-the-returned-value"></a>返回值的所有权
///
/// `read` 会创建 `T` 的一个按位复制的副本，不管 `T` 是不是 [`Copy`]。
/// 如果 `T` 不是 [`Copy`]，同时使用返回的值和
/// `*src` 处的值可能违反内存安全。注意给 `*src` 赋值也算作
/// 使用，因为它会试图丢弃 `*src` 处的值。
///
/// [`write()`] 可以用来覆盖数据而不丢弃它。
///
/// ```
/// use std::ptr;
///
/// let mut s = String::from("foo");
/// unsafe {
///     // `s2` now points to the same underlying memory as `s`.
///     let mut s2: String = ptr::read(&s);
///
///     assert_eq!(s2, "foo");
///
///     // Assigning to `s2` causes its original value to be dropped. Beyond
///     // this point, `s` must no longer be used, as the underlying memory has
///     // been freed.
///     s2 = String::default();
///     assert_eq!(s2, "");
///
///     // Assigning to `s` would cause the old value to be dropped again,
///     // resulting in undefined behavior.
///     // s = String::from("bar"); // ERROR
///
///     // `ptr::write` can be used to overwrite a value without dropping it.
///     ptr::write(&mut s, String::from("bar"));
/// }
///
/// assert_eq!(s, "bar");
/// ```
///
/// [valid]: self#safety
#[inline(always)]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_ptr_read", since = "1.71.0")]
#[track_caller]
#[rustc_diagnostic_item = "ptr_read"]
pub const unsafe fn read<T>(src: *const T) -> T {
    // It would be semantically correct to implement this via `copy_nonoverlapping`
    // and `MaybeUninit`, as was done before PR #109035. Calling `assume_init`
    // provides enough information to know that this is a typed operation.

    // However, as of March 2023 the compiler was not capable of taking advantage
    // of that information. Thus, the implementation here switched to an intrinsic,
    // which lowers to `_0 = *src` in MIR, to address a few issues:
    //
    // - Using `MaybeUninit::assume_init` after a `copy_nonoverlapping` was not
    //   turning the untyped copy into a typed load. As such, the generated
    //   `load` in LLVM didn't get various metadata, such as `!range` (#73258),
    //   `!nonnull`, and `!noundef`, resulting in poorer optimization.
    // - Going through the extra local resulted in multiple extra copies, even
    //   in optimized MIR.  (Ignoring StorageLive/Dead, the intrinsic is one
    //   MIR statement, while the previous implementation was eight.)  LLVM
    //   could sometimes optimize them away, but because `read` is at the core
    //   of so many things, not having them in the first place improves what we
    //   hand off to the backend.  For example, `mem::replace::<Big>` previously
    //   emitted 4 `alloca` and 6 `memcpy`s, but is now 1 `alloc` and 3 `memcpy`s.
    // - In general, this approach keeps us from getting any more bugs (like
    //   #106369) that boil down to "`read(p)` is worse than `*p`", as this
    //   makes them look identical to the backend (or other MIR consumers).
    //
    // Future enhancements to MIR optimizations might well allow this to return
    // to the previous implementation, rather than using an intrinsic.

    // SAFETY: the caller must guarantee that `src` is valid for reads.
    unsafe {
        #[cfg(debug_assertions)] // Too expensive to always enable (for now?)
        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "ptr::read requires that the pointer argument is aligned and non-null",
            (
                addr: *const () = src as *const (),
                align: usize = align_of::<T>(),
                is_zst: bool = T::IS_ZST,
            ) => ub_checks::maybe_is_aligned_and_not_null(addr, align, is_zst)
        );
        crate::intrinsics::read_via_copy(src)
    }
}

/// 读取 `src` 中的值，但不移动它。这样
/// `src` 中的内存保持不变。
///
/// 和 [`read`] 不同，`read_unaligned` 可以用于未对齐的指针。
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `src` 必须对读取[有效][valid]。
///
/// * `src` 必须指向一个类型为 `T` 的正确初始化的值。
///
/// 和 [`read`] 一样，`read_unaligned` 会创建 `T` 的一个按位复制的副本，不管
/// `T` 是不是 [`Copy`]。如果 `T` 不是 [`Copy`]，同时使用返回的
/// 值和 `*src` 处的值可能[违反内存安全][read-ownership]。
///
/// [read-ownership]: read#ownership-of-the-returned-value
/// [valid]: self#safety
///
/// ## <a id="on-packed-structs"></a>关于 `packed` 结构体
///
/// 试图创建一个指向结构体中 `unaligned` 字段的裸指针，所用
/// 的表达式像 `&packed.unaligned as *const FieldType`，这会创建一个
/// 中间的未对齐引用，然后才把它转换为裸指针。
/// 这个引用是临时的并且立刻就被转换了，这并不重要，
/// 因为编译器总是期望引用是正确对齐的。
/// 因此，使用 `&packed.unaligned as *const FieldType` 会立即在你的程序中造成
/// *未定义行为*。
///
/// 作为替代，你必须用 `&raw const` 语法来创建这个指针。
/// 你可以把这样构造的指针和这个函数一起使用。
///
/// 下面是一个例子，说明什么不该做，以及这和 `read_unaligned` 的关系：
///
/// ```
/// #[repr(packed, C)]
/// struct Packed {
///     _padding: u8,
///     unaligned: u32,
/// }
///
/// let packed = Packed {
///     _padding: 0x00,
///     unaligned: 0x01020304,
/// };
///
/// // Take the address of a 32-bit integer which is not aligned.
/// // In contrast to `&packed.unaligned as *const _`, this has no undefined behavior.
/// let unaligned = &raw const packed.unaligned;
///
/// let v = unsafe { std::ptr::read_unaligned(unaligned) };
/// assert_eq!(v, 0x01020304);
/// ```
///
/// 不过，直接访问未对齐的字段，例如用 `packed.unaligned`，是安全的。
///
/// # <a id="examples"></a>示例
///
/// 从一个字节缓冲区读取一个 `usize` 值：
///
/// ```
/// fn read_usize(x: &[u8]) -> usize {
///     assert!(x.len() >= size_of::<usize>());
///
///     let ptr = x.as_ptr() as *const usize;
///
///     unsafe { ptr.read_unaligned() }
/// }
/// ```
#[inline(always)]
#[stable(feature = "ptr_unaligned", since = "1.17.0")]
#[rustc_const_stable(feature = "const_ptr_read", since = "1.71.0")]
#[track_caller]
#[rustc_diagnostic_item = "ptr_read_unaligned"]
pub const unsafe fn read_unaligned<T>(src: *const T) -> T {
    // Always true thanks to the repr, but to demonstrate
    const {
        assert!(mem::offset_of!(Unaligned::<T>, 0) == 0);
        assert!(size_of::<T>() == size_of::<Unaligned<T>>());
    }

    let src = src.cast::<Unaligned<T>>();
    // SAFETY: the caller must guarantee that `src` is valid for reads.
    // Reading it as `Unaligned<T>` instead of `T` reads those same bytes because
    // it's the same size (thus zero offset), but with alignment 1 instead.
    //
    // Similarly, because it's the same bytes it's sound to transmute from the
    // `Unaligned<T>` to `T`.  Transmute is a value-based (not a place-based)
    // operation that doesn't care about alignment.
    unsafe {
        let unaligned = read(src);
        // Can't just destructure because that's not allowed in const fn
        mem::transmute_neo(unaligned)
    }
}

/// 用给定的值覆盖一个内存位置，不读取也不
/// 丢弃旧的值。
///
/// `write` 不会丢弃 `dst` 的内容。这是安全的，但它可能泄漏
/// 分配或资源，所以要小心不要覆盖一个
/// 应该被丢弃的对象。
///
/// 此外，它不会丢弃 `src`。在语义上，`src` 被移动到了
/// `dst` 所指向的位置。
///
/// 这适合用来初始化未初始化的内存，或者覆盖
/// 之前已经从中[`read`] 过数据的内存。
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `dst` 必须对写入[有效][valid]，或者 `T` 必须是 ZST。
///
/// * `dst` 必须正确对齐。如果没有对齐，请用 [`write_unaligned`] 来
///   代替。
///
/// 注意，即使 `T` 的大小是 `0`，这个指针也必须正确对齐。
///
/// [valid]: self#safety
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// let mut x = 0;
/// let y = &mut x as *mut i32;
/// let z = 12;
///
/// unsafe {
///     std::ptr::write(y, z);
///     assert_eq!(std::ptr::read(y), 12);
/// }
/// ```
///
/// 手动实现 [`mem::swap`]：
///
/// ```
/// use std::ptr;
///
/// fn swap<T>(a: &mut T, b: &mut T) {
///     unsafe {
///         // Create a bitwise copy of the value at `a` in `tmp`.
///         let tmp = ptr::read(a);
///
///         // Exiting at this point (either by explicitly returning or by
///         // calling a function which panics) would cause the value in `tmp` to
///         // be dropped while the same value is still referenced by `a`. This
///         // could trigger undefined behavior if `T` is not `Copy`.
///
///         // Create a bitwise copy of the value at `b` in `a`.
///         // This is safe because mutable references cannot alias.
///         ptr::copy_nonoverlapping(b, a, 1);
///
///         // As above, exiting here could trigger undefined behavior because
///         // the same value is referenced by `a` and `b`.
///
///         // Move `tmp` into `b`.
///         ptr::write(b, tmp);
///
///         // `tmp` has been moved (`write` takes ownership of its second argument),
///         // so nothing is dropped implicitly here.
///     }
/// }
///
/// let mut foo = "foo".to_owned();
/// let mut bar = "bar".to_owned();
///
/// swap(&mut foo, &mut bar);
///
/// assert_eq!(foo, "bar");
/// assert_eq!(bar, "foo");
/// ```
#[inline(always)]
#[stable(feature = "rust1", since = "1.0.0")]
#[rustc_const_stable(feature = "const_ptr_write", since = "1.83.0")]
#[rustc_diagnostic_item = "ptr_write"]
#[track_caller]
pub const unsafe fn write<T>(dst: *mut T, src: T) {
    // Semantically, it would be fine for this to be implemented as a
    // `copy_nonoverlapping` and appropriate drop suppression of `src`.

    // However, implementing via that currently produces more MIR than is ideal.
    // Using an intrinsic keeps it down to just the simple `*dst = move src` in
    // MIR (11 statements shorter, at the time of writing), and also allows
    // `src` to stay an SSA value in codegen_ssa, rather than a memory one.

    // SAFETY: the caller must guarantee that `dst` is valid for writes.
    // `dst` cannot overlap `src` because the caller has mutable access
    // to `dst` while `src` is owned by this function.
    unsafe {
        #[cfg(debug_assertions)] // Too expensive to always enable (for now?)
        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "ptr::write requires that the pointer argument is aligned and non-null",
            (
                addr: *mut () = dst as *mut (),
                align: usize = align_of::<T>(),
                is_zst: bool = T::IS_ZST,
            ) => ub_checks::maybe_is_aligned_and_not_null(addr, align, is_zst)
        );
        intrinsics::write_via_move(dst, src)
    }
}

/// 用给定的值覆盖一个内存位置，不读取也不
/// 丢弃旧的值。
///
/// 和 [`write()`] 不同，这里指针可以是不对齐的。
///
/// `write_unaligned` 不会丢弃 `dst` 的内容。这是安全的，但它
/// 可能泄漏分配或资源，所以要小心不要覆盖
/// 一个应该被丢弃的对象。
///
/// 此外，它不会丢弃 `src`。在语义上，`src` 被移动到了
/// `dst` 所指向的位置。
///
/// 这适合用来初始化未初始化的内存，或者覆盖
/// 之前已经用 [`read_unaligned`] 读取过的内存。
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `dst` 必须对写入[有效][valid]。
///
/// [valid]: self#safety
///
/// ## <a id="on-packed-structs"></a>关于 `packed` 结构体
///
/// 试图创建一个指向结构体中 `unaligned` 字段的裸指针，所用
/// 的表达式像 `&packed.unaligned as *const FieldType`，这会创建一个
/// 中间的未对齐引用，然后才把它转换为裸指针。
/// 这个引用是临时的并且立刻就被转换了，这并不重要，
/// 因为编译器总是期望引用是正确对齐的。
/// 因此，使用 `&packed.unaligned as *const FieldType` 会在你的程序中
/// 立即导致*未定义行为*。
///
/// 作为替代，你必须用 `&raw mut` 语法来创建这个指针。
/// 你可以把这样构造的指针和这个函数一起使用。
///
/// 下面是一个例子，说明怎么做，以及这和 `write_unaligned` 的关系：
///
/// ```
/// #[repr(packed, C)]
/// struct Packed {
///     _padding: u8,
///     unaligned: u32,
/// }
///
/// let mut packed: Packed = unsafe { std::mem::zeroed() };
///
/// // Take the address of a 32-bit integer which is not aligned.
/// // In contrast to `&packed.unaligned as *mut _`, this has no undefined behavior.
/// let unaligned = &raw mut packed.unaligned;
///
/// unsafe { std::ptr::write_unaligned(unaligned, 42) };
///
/// assert_eq!({packed.unaligned}, 42); // `{...}` forces copying the field instead of creating a reference.
/// ```
///
/// 不过，直接访问未对齐的字段，例如用 `packed.unaligned`，是安全的
/// （正如上面 `assert_eq!` 中可以看到的那样）。
///
/// # <a id="examples"></a>示例
///
/// 把一个 `usize` 值写入一个字节缓冲区：
///
/// ```
/// fn write_usize(x: &mut [u8], val: usize) {
///     assert!(x.len() >= size_of::<usize>());
///
///     let ptr = x.as_mut_ptr() as *mut usize;
///
///     unsafe { ptr.write_unaligned(val) }
/// }
/// ```
#[inline(always)]
#[stable(feature = "ptr_unaligned", since = "1.17.0")]
#[rustc_const_stable(feature = "const_ptr_write", since = "1.83.0")]
#[rustc_diagnostic_item = "ptr_write_unaligned"]
#[track_caller]
pub const unsafe fn write_unaligned<T>(dst: *mut T, src: T) {
    // Always true thanks to the repr, but to demonstrate
    const {
        assert!(mem::offset_of!(Unaligned::<T>, 0) == 0);
        assert!(size_of::<T>() == size_of::<Unaligned<T>>());
    }

    let dst = dst.cast::<Unaligned<T>>();
    let src = Unaligned(src);
    // SAFETY: the caller must guarantee that `dst` is valid for writes.
    // Writing it as `Unaligned<T>` instead of `T` writes those same bytes because
    // it's the same size (thus zero offset), but with alignment 1 instead.
    unsafe { write(dst, src) }
}

/// 对 `src` 中的值执行易变读取（volatile 读取），但不移动它。
///
/// 易变操作（volatile 操作）用于访问 I/O 内存。因此，它们被认为是外部
/// 可观察的事件（就像系统调用一样，只是没那么不透明），并且保证不会被编译器
/// 省略，也不会被编译器调换到其他外部可观察的事件之外。记住这一点，需要
/// 区分两种用法：
///
/// - 当易变操作用于某次[分配][allocation]内部的内存时，它的行为和
///   [`read`] 完全一样，只是多了一个保证：它不会被省略，也不会被调换到
///   其他外部可观察的事件之外（见上文）。这意味着这个操作会
///   真正访问内存，而不会比如被降级为复用之前一次读取的数据。除此之外，
///   通常的内存访问规则都适用（包括来源信息）。特别是，就像
///   在 C 中一样，一个操作是否是易变的，对于涉及
///   从多个线程并发访问的问题没有任何影响。在这方面，易变访问的行为和非原子
///   访问完全一样。
///
/// - 不过，易变操作也可以用来访问任何 Rust 分配*之外*的内存。
///   在这种用法中，这个指针*不*需要对读取[有效][valid]。这
///   通常用于必须通过 I/O 内存映射来访问的 CPU 寄存器和外设寄存器，
///   最常见的是位于硬件保留的固定地址上。它们往往有和其操作相关联的特殊
///   语义，不能用作通用内存。
///   在这里，任何地址值都是可能的，包括 0 和 [`usize::MAX`]，只要这种读取的
///   语义被目标硬件明确定义。这个指针的来源信息是
///   无关紧要的，它可以用 [`without_provenance`] 创建。这个访问可以
///   触发陷阱（trap），这时必须立即中止进程。它也可能导致其他副作用，但
///   这些副作用绝不能以任何方式影响 Rust 分配的内存。这种访问仍然不被认为是
///   [原子的][atomic]，因此不能用于线程间同步。
///
/// 注意，当 T 是零大小类型时，易变内存操作是空操作，可以被忽略。
///
/// 在 const 求值期间调用时，它的行为就像一次普通的读取。特别是，这种
/// 读取必须总是属于上面两种情况中的第一种。
///
/// [allocation]: crate::ptr#allocated-object
/// [atomic]: crate::sync::atomic#memory-model-for-atomic-accesses
///
/// # <a id="load-splitting"></a>加载的拆分
///
/// 这个函数究竟执行哪些硬件加载，通常高度依赖于目标平台。
///
/// 对于一个简单的标量，例如当 `T` 是瘦指针时，这通常是一次加载，前提是
/// 你的目标平台支持正好那种大小和对齐的加载。
///
/// 对于其他任何东西，它会以某种未指定的方式拆分成多次加载。
/// 这甚至可能发生在标量上：特别是，在许多平台上加载一个 `u128` 仍然需要拆分，
/// 尽管它是“一个”标量。在许多平台上，加载任何比指针大的东西都需要拆分。
/// 在所有当前的目标平台上，大于 64 字节的加载都需要拆分。
/// 任何大小不是 2 的幂的加载也几乎肯定需要拆分。
///
/// 对于拆分如何发生，没有任何稳定性保证。它随时可能改变。
///
/// # <a id="safety"></a>安全要求
///
/// 和 [`read`] 一样，`read_volatile` 会创建 `T` 的一个按位复制的副本，不管 `T` 是不是
/// [`Copy`]。如果 `T` 不是 [`Copy`]，同时使用返回的值和 `*src` 处的值可能
/// [违反内存安全][read-ownership]。不过，把非 [`Copy`] 的类型存储在易变内存中
/// 几乎肯定是错误的。
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `src` 必须对读取[有效][valid]，或者 `T` 必须是 ZST（零大小类型），或者 `src` 必须指向
///   所有 Rust 分配之外的内存，并且读取这块内存不能导致任何
///   Rust 分配内部的内存被修改。
///
/// * `src` 必须正确对齐。
///
/// * 从 `src` 读取必须产生一个类型为 `T` 的正确初始化的值。
///
/// 注意，即使 `T` 的大小是 `0`，这个指针也必须正确对齐。
///
/// [valid]: self#safety
/// [read-ownership]: read#ownership-of-the-returned-value
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// let x = 12;
/// let y = &raw const x;
///
/// unsafe {
///     assert_eq!(std::ptr::read_volatile(y), 12);
/// }
/// ```
///
/// 通过把这个类型包在一个 packed 结构体里，可以进行未对齐的读取：
///
/// ```
/// #[repr(packed)]
/// struct Align1<T>(T);
///
/// let mut buf = 42u32.to_ne_bytes();
/// unsafe {
///     let ptr = buf.as_mut_ptr().cast::<Align1<u32>>();
///     let val = std::ptr::read_volatile(ptr).0;
///     assert_eq!(val, 42);
/// }
/// ```
#[inline(always)]
#[stable(feature = "volatile", since = "1.9.0")]
#[rustc_const_unstable(feature = "const_volatile", issue = "159094")]
#[track_caller]
#[rustc_diagnostic_item = "ptr_read_volatile"]
pub const unsafe fn read_volatile<T>(src: *const T) -> T {
    // SAFETY: the caller must uphold the safety contract for `volatile_load`.
    unsafe {
        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "ptr::read_volatile requires that the pointer argument is aligned",
            (
                addr: *const () = src as *const (),
                align: usize = align_of::<T>(),
            ) => ub_checks::maybe_is_aligned(addr, align)
        );
        intrinsics::volatile_load(src)
    }
}

/// 用给定的值对一个内存位置执行易变写入（volatile 写入），不读取也不丢弃
/// 旧的值。
///
/// 易变操作（volatile 操作）用于访问 I/O 内存。因此，它们被认为是外部
/// 可观察的事件（就像系统调用一样），并且保证不会被编译器省略，也不会被编译器调换到
/// 其他外部可观察的事件之外。记住这一点，需要区分两种
/// 用法：
///
/// - 当易变操作用于某次[分配][allocation]内部的内存时，它的行为和
///   [`write`][write()] 完全一样，只是多了一个保证：它不会被省略，也不会被调换到
///   其他外部可观察的事件之外（见上文）。这意味着这个操作会
///   真正访问内存，而不会比如被降级为一次寄存器访问。除此之外，所有
///   通常的内存访问规则都适用（包括来源信息）。特别是，就像在 C 中一样，
///   一个操作是否是易变的，对于涉及从多个线程并发
///   访问的问题没有任何影响。在这方面，易变访问的行为和非原子访问
///   完全一样。
///
/// - 不过，易变操作也可以用来访问任何 Rust 分配*之外*的内存。
///   在这种用法中，这个指针*不*需要对写入[有效][valid]。这
///   通常用于必须通过 I/O 内存映射来访问的 CPU 寄存器和外设寄存器，
///   最常见的是位于硬件保留的固定地址上。它们往往有和其操作相关联的特殊
///   语义，不能用作通用内存。
///   在这里，任何地址值都是可能的，包括 0 和 [`usize::MAX`]，只要这种写入的
///   语义被目标硬件明确定义。这个指针的来源信息是
///   无关紧要的，它可以用 [`without_provenance_mut`] 创建。这个访问可以
///   触发陷阱（trap），这时必须立即中止进程。它也可能导致其他副作用，但
///   这些副作用绝不能以任何方式影响 Rust 分配的内存。这种访问仍然不被认为是
///   [原子的][atomic]，因此不能用于线程间同步。
///
/// 注意，对零大小类型的易变内存操作（例如，如果把一个零大小类型传给
/// `write_volatile`）是空操作，可以被忽略。
///
/// `write_volatile` 不会丢弃 `dst` 的内容。这是安全的，但可能泄漏
/// 分配或资源，所以在 Rust 内存上操作时，要小心不要覆盖一个应该被
/// 丢弃的对象。此外，它不会丢弃 `src`。在语义上，`src`
/// 被移动到了 `dst` 所指向的位置。
///
/// 在 const 求值期间调用时，它的行为就像一次普通的写入。特别是，这种
/// 读取必须总是属于上面两种情况中的第一种。
///
/// [allocation]: crate::ptr#allocated-object
/// [atomic]: crate::sync::atomic#memory-model-for-atomic-accesses
///
/// # <a id="store-splitting"></a>存储的拆分
///
/// 这个函数究竟执行哪些硬件存储，通常高度依赖于目标平台。
///
/// 对于一个简单的标量，例如当 `T` 是瘦指针时，这通常是一次存储，前提是
/// 你的目标平台支持正好那种大小和对齐的存储。
///
/// 对于其他任何东西，它会以某种未指定的方式拆分成多次存储。
/// 这甚至可能发生在标量上：特别是，在许多平台上存储一个 `u128` 仍然需要拆分，
/// 尽管它是“一个”标量。在许多平台上，存储任何比指针大的东西都需要拆分。
/// 在所有当前的目标平台上，大于 64 字节的存储都需要拆分。
/// 任何大小不是 2 的幂的存储也几乎肯定需要拆分。
///
/// 对于拆分如何发生，没有任何稳定性保证。它随时可能改变。
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `dst` 必须对写入[有效][valid]，或者 `T` 必须是 ZST（零大小类型），或者 `dst` 必须指向
///   所有 Rust 分配之外的内存，并且写入这块内存不能导致任何
///   Rust 分配内部的内存被修改。
///
/// * `dst` 必须正确对齐。
///
/// 注意，即使 `T` 的大小是 `0`，这个指针也必须正确对齐。
///
/// [valid]: self#safety
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// let mut x = 0;
/// let y = &raw mut x;
///
/// unsafe {
///     std::ptr::write_volatile(y, 12);
///     assert_eq!(x, 12);
/// }
/// ```
///
/// 通过把这个类型包在一个 packed 结构体里，可以进行未对齐的写入：
///
/// ```
/// #[repr(packed)]
/// struct Align1<T>(T);
///
/// let mut buf = [0u8; 4];
/// unsafe {
///     let ptr = buf.as_mut_ptr().cast::<Align1<u32>>();
///     std::ptr::write_volatile(ptr, Align1(42));
///     let val = u32::from_ne_bytes(buf);
///     assert_eq!(val, 42);
/// }
/// ```
#[inline(always)]
#[stable(feature = "volatile", since = "1.9.0")]
#[rustc_const_unstable(feature = "const_volatile", issue = "159094")]
#[rustc_diagnostic_item = "ptr_write_volatile"]
#[track_caller]
pub const unsafe fn write_volatile<T>(dst: *mut T, src: T) {
    // SAFETY: the caller must uphold the safety contract for `volatile_store`.
    unsafe {
        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "ptr::write_volatile requires that the pointer argument is aligned",
            (
                addr: *mut () = dst as *mut (),
                align: usize = align_of::<T>(),
            ) => ub_checks::maybe_is_aligned(addr, align)
        );
        intrinsics::volatile_store(dst, src);
    }
}

/// 执行一系列易变写入（volatile 写入），把 `count * size_of::<T>()` 个字节的内存
/// （从 `dst` 开始）设置为 `val`。
///
/// 易变操作被认为是外部可观察的事件（就像系统调用一样），并且
/// 保证不会被编译器省略，也不会被编译器调换到其他外部可观察的
/// 事件之外。关于易变写入的更详细的解释，请看 [`write_volatile`]。
///
/// # <a id="store-splitting"></a>存储的拆分
///
/// 这个函数究竟执行哪些硬件存储并未指定。
/// 目标缓冲区中的每个字节都会被覆盖至少一次，但顺序和粒度
/// 未指定，并且有些字节可能被写入多次。
///
/// 对于拆分如何发生，没有任何稳定性保证。它随时可能改变。
///
/// 因此，这个操作通常对 I/O 内存没什么用，除非 I/O 设备
/// 不关心存储操作的顺序、次数和粒度。
/// 不过，这个操作仍然可以用来确保编译器不会省略对
/// [`write_bytes`] 的调用。
///
/// # <a id="safety"></a>安全要求
///
/// 如果违反了下面任何一个条件，行为就是未定义的：
///
/// * `dst` 必须对 `count * size_of::<T>()` 个字节的写入[有效][valid]，或者这个数量
///   必须是 0，或者 `dst` 必须指向所有 Rust 分配之外的内存，并且写入这块内存
///   不能导致任何 Rust 分配内部的内存被修改。
///
/// * `dst` 必须正确对齐。
///
/// 注意，即使实际复制的大小（`count * size_of::<T>()`）是
/// `0`，这个指针也必须正确对齐。
///
/// 此外，注意用这种方式改变 `*dst`，如果写入的字节不是某个
/// `T` 的有效表示，之后很容易导致未定义行为（UB）。
///
/// [valid]: self#safety
///
/// # <a id="examples"></a>示例
///
/// 基本用法：
///
/// ```
/// #![feature(write_bytes_volatile)]
/// use std::ptr;
///
/// let mut vec = vec![0u32; 4];
/// unsafe {
///     let vec_ptr = vec.as_mut_ptr();
///     ptr::write_bytes_volatile(vec_ptr, 0xfe, 2);
/// }
/// assert_eq!(vec, [0xfefefefe, 0xfefefefe, 0, 0]);
/// ```
#[inline(always)]
#[unstable(feature = "write_bytes_volatile", issue = "167610")]
#[rustc_const_unstable(feature = "write_bytes_volatile", issue = "167610")]
// #[rustc_const_unstable(feature = "const_volatile", issue = "159094")]
#[track_caller]
pub const unsafe fn write_bytes_volatile<T>(dst: *mut T, val: u8, count: usize) {
    // SAFETY: the safety contract for `write_bytes_volatile` must be upheld by the caller.
    unsafe {
        ub_checks::assert_unsafe_precondition!(
            check_language_ub,
            "ptr::write_bytes_volatile requires that the destination pointer is aligned",
            (
                addr: *const () = dst as *const (),
                align: usize = align_of::<T>(),
            ) => ub_checks::maybe_is_aligned(addr, align)
        );
        crate::intrinsics::volatile_set_memory(dst, val, count)
    }
}

/// 计算一个能提高指针对齐程度的元素偏移量。
///
/// 计算一个元素偏移量（不是字节偏移量），把它加到给定的指针 `p` 上，会把 `p` 的对齐至少提高到给定的对齐 `a`。
///
/// # <a id="safety"></a>安全要求
/// `a` 必须是 2 的幂。
///
/// # <a id="notes"></a>注意
/// 这个实现经过精心调整，不会 panic。如果它 panic 了，就是未定义行为（UB）。
/// 这里唯一真正可以做的改动，是修改 `INV_TABLE_MOD_16` 以及相关的
/// 常量。
///
/// 如果我们决定让这个内建函数可以用不是 2 的幂的 `a` 来调用，那么很可能
/// 直接改用一个朴素的实现会更稳妥，而不是
/// 试图调整这段代码来适应那个变化。
///
/// 有任何问题请找 @nagisa。
#[allow(ptr_to_integer_transmute_in_consts)]
pub(crate) unsafe fn align_offset<T: Sized>(p: *const T, a: usize) -> usize {
    // FIXME(#75598): Direct use of these intrinsics improves codegen significantly at opt-level <=
    // 1, where the method versions of these operations are not inlined.
    use intrinsics::{
        assume, cttz_nonzero, exact_div, mul_with_overflow, unchecked_rem, unchecked_shl,
        unchecked_shr, unchecked_sub, wrapping_add, wrapping_mul, wrapping_sub,
    };

    /// 计算 `x` 模 `m` 的乘法模逆。
    ///
    /// 这个实现是为 `align_offset` 量身定制的，它有以下前提条件：
    ///
    /// * `m` 是 2 的幂；
    /// * `x < m`；（如果 `x ≥ m`，请改为传入 `x % m`）
    ///
    /// 这个函数的实现绝不能 panic。永远不能。
    #[inline]
    const unsafe fn mod_inv(x: usize, m: usize) -> usize {
        /// 模 2⁴ = 16 的乘法模逆表。
        ///
        /// 注意，这个表不包含逆元不存在的值（也就是
        /// `0⁻¹ mod 16`、`2⁻¹ mod 16` 等）
        const INV_TABLE_MOD_16: [u8; 8] = [1, 11, 13, 7, 9, 3, 5, 15];
        /// `INV_TABLE_MOD_16` 所针对的模数。
        const INV_TABLE_MOD: usize = 16;

        // SAFETY: `m` is required to be a power-of-two, hence non-zero.
        let m_minus_one = unsafe { unchecked_sub(m, 1) };
        let mut inverse = INV_TABLE_MOD_16[(x & (INV_TABLE_MOD - 1)) >> 1] as usize;
        let mut mod_gate = INV_TABLE_MOD;
        // We iterate "up" using the following formula:
        //
        // $$ xy ≡ 1 (mod 2ⁿ) → xy (2 - xy) ≡ 1 (mod 2²ⁿ) $$
        //
        // This application needs to be applied at least until `2²ⁿ ≥ m`, at which point we can
        // finally reduce the computation to our desired `m` by taking `inverse mod m`.
        //
        // This computation is `O(log log m)`, which is to say, that on 64-bit machines this loop
        // will always finish in at most 4 iterations.
        loop {
            // y = y * (2 - xy) mod n
            //
            // Note, that we use wrapping operations here intentionally – the original formula
            // uses e.g., subtraction `mod n`. It is entirely fine to do them `mod
            // usize::MAX` instead, because we take the result `mod n` at the end
            // anyway.
            if mod_gate >= m {
                break;
            }
            inverse = wrapping_mul(inverse, wrapping_sub(2usize, wrapping_mul(x, inverse)));
            let (new_gate, overflow) = mul_with_overflow(mod_gate, mod_gate);
            if overflow {
                break;
            }
            mod_gate = new_gate;
        }
        inverse & m_minus_one
    }

    let stride = size_of::<T>();

    let addr: usize = p.addr();

    // SAFETY: `a` is a power-of-two, therefore non-zero.
    let a_minus_one = unsafe { unchecked_sub(a, 1) };

    if stride == 0 {
        // SPECIAL_CASE: handle 0-sized types. No matter how many times we step, the address will
        // stay the same, so no offset will be able to align the pointer unless it is already
        // aligned. This branch _will_ be optimized out as `stride` is known at compile-time.
        let p_mod_a = addr & a_minus_one;
        return if p_mod_a == 0 { 0 } else { usize::MAX };
    }

    // SAFETY: `stride == 0` case has been handled by the special case above.
    let a_mod_stride = unsafe { unchecked_rem(a, stride) };
    if a_mod_stride == 0 {
        // SPECIAL_CASE: In cases where the `a` is divisible by `stride`, byte offset to align a
        // pointer can be computed more simply through `-p (mod a)`. In the off-chance the byte
        // offset is not a multiple of `stride`, the input pointer was misaligned and no pointer
        // offset will be able to produce a `p` aligned to the specified `a`.
        //
        // The naive `-p (mod a)` equation inhibits LLVM's ability to select instructions
        // like `lea`. We compute `(round_up_to_next_alignment(p, a) - p)` instead. This
        // redistributes operations around the load-bearing, but pessimizing `and` instruction
        // sufficiently for LLVM to be able to utilize the various optimizations it knows about.
        //
        // LLVM handles the branch here particularly nicely. If this branch needs to be evaluated
        // at runtime, it will produce a mask `if addr_mod_stride == 0 { 0 } else { usize::MAX }`
        // in a branch-free way and then bitwise-OR it with whatever result the `-p mod a`
        // computation produces.

        let aligned_address = wrapping_add(addr, a_minus_one) & wrapping_sub(0, a);
        let byte_offset = wrapping_sub(aligned_address, addr);
        // FIXME: Remove the assume after <https://github.com/llvm/llvm-project/issues/62502>
        // SAFETY: Masking by `-a` can only affect the low bits, and thus cannot have reduced
        // the value by more than `a-1`, so even though the intermediate values might have
        // wrapped, the byte_offset is always in `[0, a)`.
        unsafe { assume(byte_offset < a) };

        // SAFETY: `stride == 0` case has been handled by the special case above.
        let addr_mod_stride = unsafe { unchecked_rem(addr, stride) };

        return if addr_mod_stride == 0 {
            // SAFETY: `stride` is non-zero. This is guaranteed to divide exactly as well, because
            // addr has been verified to be aligned to the original type’s alignment requirements.
            unsafe { exact_div(byte_offset, stride) }
        } else {
            usize::MAX
        };
    }

    // GENERAL_CASE: From here on we’re handling the very general case where `addr` may be
    // misaligned, there isn’t an obvious relationship between `stride` and `a` that we can take an
    // advantage of, etc. This case produces machine code that isn’t particularly high quality,
    // compared to the special cases above. The code produced here is still within the realm of
    // miracles, given the situations this case has to deal with.

    // SAFETY: a is power-of-two hence non-zero. stride == 0 case is handled above.
    // FIXME(const-hack) replace with min
    let gcdpow = unsafe {
        let x = cttz_nonzero(stride);
        let y = cttz_nonzero(a);
        if x < y { x } else { y }
    };
    // SAFETY: gcdpow has an upper-bound that’s at most the number of bits in a `usize`.
    let gcd = unsafe { unchecked_shl(1usize, gcdpow) };
    // SAFETY: gcd is always greater or equal to 1.
    if addr & unsafe { unchecked_sub(gcd, 1) } == 0 {
        // This branch solves for the following linear congruence equation:
        //
        // ` p + so = 0 mod a `
        //
        // `p` here is the pointer value, `s` - stride of `T`, `o` offset in `T`s, and `a` - the
        // requested alignment.
        //
        // With `g = gcd(a, s)`, and the above condition asserting that `p` is also divisible by
        // `g`, we can denote `a' = a/g`, `s' = s/g`, `p' = p/g`, then this becomes equivalent to:
        //
        // ` p' + s'o = 0 mod a' `
        // ` o = (a' - (p' mod a')) * (s'^-1 mod a') `
        //
        // The first term is "the relative alignment of `p` to `a`" (divided by the `g`), the
        // second term is "how does incrementing `p` by `s` bytes change the relative alignment of
        // `p`" (again divided by `g`). Division by `g` is necessary to make the inverse well
        // formed if `a` and `s` are not co-prime.
        //
        // Furthermore, the result produced by this solution is not "minimal", so it is necessary
        // to take the result `o mod lcm(s, a)`. This `lcm(s, a)` is the same as `a'`.

        // SAFETY: `gcdpow` has an upper-bound not greater than the number of trailing 0-bits in
        // `a`.
        let a2 = unsafe { unchecked_shr(a, gcdpow) };
        // SAFETY: `a2` is non-zero. Shifting `a` by `gcdpow` cannot shift out any of the set bits
        // in `a` (of which it has exactly one).
        let a2minus1 = unsafe { unchecked_sub(a2, 1) };
        // SAFETY: `gcdpow` has an upper-bound not greater than the number of trailing 0-bits in
        // `a`.
        let s2 = unsafe { unchecked_shr(stride & a_minus_one, gcdpow) };
        // SAFETY: `gcdpow` has an upper-bound not greater than the number of trailing 0-bits in
        // `a`. Furthermore, the subtraction cannot overflow, because `a2 = a >> gcdpow` will
        // always be strictly greater than `(p % a) >> gcdpow`.
        let minusp2 = unsafe { unchecked_sub(a2, unchecked_shr(addr & a_minus_one, gcdpow)) };
        // SAFETY: `a2` is a power-of-two, as proven above. `s2` is strictly less than `a2`
        // because `(s % a) >> gcdpow` is strictly less than `a >> gcdpow`.
        return wrapping_mul(minusp2, unsafe { mod_inv(s2, a2) }) & a2minus1;
    }

    // Cannot be aligned at all.
    usize::MAX
}

/// 比较两个裸指针是否相等。
///
/// 这和使用 `==` 运算符相同，只是不那么泛型：
/// 参数必须是 `*const T` 裸指针，
/// 而不是任何实现了 `PartialEq` 的东西。
///
/// 这可以用来按地址比较 `&T` 引用（它们会隐式强制转换为 `*const T`），
/// 而不是比较它们指向的值
/// （`PartialEq for &T` 的实现做的就是后者）。
///
/// 比较宽指针时，地址和元数据都会被比较。
/// 不过，注意比较 trait 对象指针（`*const dyn Trait`）是不可靠的：指向
/// 相同底层类型的值的指针可能比较出不相等（因为虚表会在
/// 多个代码生成单元中重复出现），而指向*不同*底层类型的值的指针可能比较出相等
/// （因为相同的虚表可以在一个代码生成单元内被去重）。
///
/// # <a id="examples"></a>示例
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
/// assert!(ptr::eq(five_ref, same_five_ref));
///
/// assert!(five_ref == other_five_ref);
/// assert!(!ptr::eq(five_ref, other_five_ref));
/// ```
///
/// 切片也会按它们的长度来比较（胖指针）：
///
/// ```
/// let a = [1, 2, 3];
/// assert!(std::ptr::eq(&a[..3], &a[..3]));
/// assert!(!std::ptr::eq(&a[..2], &a[..3]));
/// assert!(!std::ptr::eq(&a[0..2], &a[1..3]));
/// ```
#[stable(feature = "ptr_eq", since = "1.17.0")]
#[inline(always)]
#[must_use = "pointer comparison produces a value"]
#[rustc_diagnostic_item = "ptr_eq"]
#[allow(ambiguous_wide_pointer_comparisons)] // it's actually clear here
pub fn eq<T: PointeeSized>(a: *const T, b: *const T) -> bool {
    a == b
}

/// 比较两个指针的*地址*是否相等，
/// 忽略[宽](core::ptr#thin-and-wide-pointers)指针中的任何元数据。
///
/// 如果参数是相同类型的瘦指针，
/// 那么这和 [`eq`] 相同。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::ptr;
///
/// let whole: &[i32; 3] = &[1, 2, 3];
/// let first: &i32 = &whole[0];
///
/// assert!(ptr::addr_eq(whole, first));
/// assert!(!ptr::eq::<dyn std::fmt::Debug>(whole, first));
/// ```
#[stable(feature = "ptr_addr_eq", since = "1.76.0")]
#[inline(always)]
#[must_use = "pointer comparison produces a value"]
pub fn addr_eq<T: PointeeSized, U: PointeeSized>(p: *const T, q: *const U) -> bool {
    (p as *const ()) == (q as *const ())
}

/// 比较两个函数指针的*地址*是否相等。
///
/// 这和 `f == g` 相同，但用这个函数可以清楚地表明这里涉及
/// 函数指针比较那些可能令人意外的语义。
///
/// 关于函数是如何被编译的，**基本上没有任何保证**，因为函数没有内在的
/// “身份”；特别是，这个比较：
///
/// * 可能意外地返回 `true`，即使这些函数在逻辑上并不等价，
///   只要它们被编译成了相同的机器码。
///
///   例如，下面的程序很可能（但不保证）打印 `(true, true)`，
///   如果开启优化编译的话：
///
///   ```
///   use std::hint::assert_unchecked;
///
///   let f: fn(i32) -> i32 = |x| x;
///   let g: fn(u32) -> u32 = |x| x + 0;  // different type, different body
///   let h: unsafe fn(i32) -> i32 = |x| unsafe { assert_unchecked(x != 0); x };  // different unsafe preconditions
///   // These three functions are allowed but not guaranteed to compare equal.
///   dbg!(std::ptr::fn_addr_eq(f, g), std::ptr::fn_addr_eq(f, h));
///   ```
///
///   换句话说，比较相等的函数可能有着不同的行为！即使
///   `fn_addr_eq(f, h)` 为 true，调用 `h(0)` 仍然是未定义行为，而 `f(0)`
///   是可以安全调用的。
///
///   对此的解释是函数指针带有[来源信息][crate::ptr#provenance]。
///   如果一些函数有相同的汇编代码并被合并了，它们的来源信息决定了会调用这个函数的
///   哪个变体。因此 `f` 和 `h` 最终地址相同，但来源信息不同，
///   而 `fn_addr_eq` 只比较地址。
///
/// * 在任何情况下都可能返回 `false`。
///
///   这对于泛型函数尤其可能发生，但也可能发生在任何函数上。
///   （从实现的角度来看，这是可能的，因为函数有时会被
///   编译器处理多次，导致产生重复的机器码。）
///
/// 这些限制意味着比较函数指针（通过这个函数或通过 `==`）只在
/// 极其小众的情况下有用。例如，如果一个库维护了一组
/// 回调，并且不保证其中哪些会被实际调用（也就是说，回调可能被
/// 莫名其妙地跳过），那么基于 `fn_addr_eq` 对回调去重就是合理的。
/// 这绝不会引入未定义行为，因为它只是跳过执行一些
/// 已注册的回调。
#[stable(feature = "ptr_fn_addr_eq", since = "1.85.0")]
#[inline(always)]
#[must_use = "function pointer comparison produces a value"]
pub fn fn_addr_eq<T: FnPtr, U: FnPtr>(f: T, g: U) -> bool {
    f.addr() == g.addr()
}

/// 对一个裸指针进行哈希。
///
/// 这可以用来按地址哈希一个 `&T` 引用（它会隐式强制转换为 `*const T`），
/// 而不是按它指向的值来哈希
/// （`Hash for &T` 的实现做的就是后者）。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::hash::{DefaultHasher, Hash, Hasher};
/// use std::ptr;
///
/// let five = 5;
/// let five_ref = &five;
///
/// let mut hasher = DefaultHasher::new();
/// ptr::hash(five_ref, &mut hasher);
/// let actual = hasher.finish();
///
/// let mut hasher = DefaultHasher::new();
/// (five_ref as *const i32).hash(&mut hasher);
/// let expected = hasher.finish();
///
/// assert_eq!(actual, expected);
/// ```
#[stable(feature = "ptr_hash", since = "1.35.0")]
pub fn hash<T: PointeeSized, S: hash::Hasher>(hashee: *const T, into: &mut S) {
    use crate::hash::Hash;
    hashee.hash(into);
}

#[stable(feature = "fnptr_impls", since = "1.4.0")]
#[diagnostic::on_const(
    message = "pointers cannot be reliably compared during const eval",
    note = "see issue #53020 <https://github.com/rust-lang/rust/issues/53020> for more information"
)]
impl<F: FnPtr> PartialEq for F {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.addr() == other.addr()
    }
}
#[stable(feature = "fnptr_impls", since = "1.4.0")]
#[diagnostic::on_const(
    message = "pointers cannot be reliably compared during const eval",
    note = "see issue #53020 <https://github.com/rust-lang/rust/issues/53020> for more information"
)]
impl<F: FnPtr> Eq for F {}

#[stable(feature = "fnptr_impls", since = "1.4.0")]
#[diagnostic::on_const(
    message = "pointers cannot be reliably compared during const eval",
    note = "see issue #53020 <https://github.com/rust-lang/rust/issues/53020> for more information"
)]
impl<F: FnPtr> PartialOrd for F {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.addr().partial_cmp(&other.addr())
    }
}
#[stable(feature = "fnptr_impls", since = "1.4.0")]
#[diagnostic::on_const(
    message = "pointers cannot be reliably compared during const eval",
    note = "see issue #53020 <https://github.com/rust-lang/rust/issues/53020> for more information"
)]
impl<F: FnPtr> Ord for F {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.addr().cmp(&other.addr())
    }
}

#[stable(feature = "fnptr_impls", since = "1.4.0")]
impl<F: FnPtr> hash::Hash for F {
    fn hash<HH: hash::Hasher>(&self, state: &mut HH) {
        state.write_usize(self.addr())
    }
}

#[stable(feature = "fnptr_impls", since = "1.4.0")]
impl<F: FnPtr> fmt::Pointer for F {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::pointer_fmt_inner(self.addr(), f)
    }
}

#[stable(feature = "fnptr_impls", since = "1.4.0")]
impl<F: FnPtr> fmt::Debug for F {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::pointer_fmt_inner(self.addr(), f)
    }
}

/// 创建一个指向某个位置（place）的 `const` 裸指针，不创建中间的引用。
///
/// `addr_of!(expr)` 等价于 `&raw const expr`。这个宏已经被*软弃用*；
/// 请改用 `&raw const`。
///
/// 在什么条件下允许通过 `addr_of!` 创建的
/// 指针进行写入，仍然是一个未决问题。如果表达式 `expr` 求值得到的位置是基于一个裸指针的，那么
/// `addr_of!` 的结果会继承那个裸指针的所有权限。不过，如果这个位置是
/// 基于引用、局部变量或 `static` 的，那么在所有细节确定之前，适用
/// 和共享引用相同的规则：通过这个操作创建的指针进行写入是未定义行为（UB），
/// 但位于 `UnsafeCell` 内部的字节除外。请用 `&raw mut`（或 [`addr_of_mut`]）
/// 来创建一个明确允许修改的裸指针。
///
/// 用 `&`/`&mut` 创建引用只有在该指针正确对齐
/// 并且指向已初始化的数据时才被允许。对于不满足这些要求的情况，
/// 应该改用裸指针。不过，`&expr as *const _` 会先创建一个引用，
/// 再把它转换为裸指针，而那个引用要遵守和
/// 所有其他引用一样的规则。这个宏可以创建一个裸指针，*而不*先创建
/// 引用。
///
/// 关于如何创建指向未初始化数据的指针，请看 [`addr_of_mut`]。
/// 用 `addr_of` 这样做没有多大意义，因为只能
/// 读取数据，而那是未定义行为。
///
/// # <a id="safety"></a>安全要求
///
/// `addr_of!(expr)` 中的 `expr` 会作为一个位置表达式来求值，但绝不会从那个
/// 位置加载数据，也不要求那个位置可解引用。这意味着 `addr_of!((*ptr).field)`
/// 仍然要求到 `field` 的投影在边界内，使用和 [`offset`] 相同的规则。
/// 不过，即使 `ptr` 是空的、悬垂的或者没有对齐，`addr_of!(*ptr)` 也是已定义的行为。
///
/// 注意，`Deref`/`Index` 强制转换（以及它们的可变版本）在
/// `addr_of!` 内部也会像在其他地方一样被应用，这时会创建一个引用来调用 `Deref::deref` 或
/// `Index::index`。上面的那些说法只在没有应用这类
/// 强制转换时才成立。
///
/// [`offset`]: pointer::offset
///
/// # <a id="example"></a>示例
///
/// **正确用法：创建一个指向未对齐数据的指针**
///
/// ```
/// use std::ptr;
///
/// #[repr(packed)]
/// struct Packed {
///     f1: u8,
///     f2: u16,
/// }
///
/// let packed = Packed { f1: 1, f2: 2 };
/// // `&packed.f2` would create an unaligned reference, and thus be Undefined Behavior!
/// let raw_f2 = ptr::addr_of!(packed.f2);
/// assert_eq!(unsafe { raw_f2.read_unaligned() }, 2);
/// ```
///
/// **不正确用法：越界的字段投影**
///
/// ```rust,no_run
/// use std::ptr;
///
/// #[repr(C)]
/// struct MyStruct {
///     field1: i32,
///     field2: i32,
/// }
///
/// let ptr: *const MyStruct = ptr::null();
/// let fieldptr = unsafe { ptr::addr_of!((*ptr).field2) }; // Undefined Behavior ⚠️
/// ```
///
/// 字段投影 `.field2` 会把指针偏移 4 个字节，
/// 但对于 4 个字节来说，这个指针并不在一次分配的边界之内，
/// 所以这个偏移是未定义行为。
/// 关于边界内指针算术的完整要求列表，请看 [`offset`] 的文档；同样的
/// 要求也适用于字段投影，即使是在 `addr_of!` 内部。（特别是，
/// 指针是空的还是悬垂的都没有区别。）
#[stable(feature = "raw_ref_macros", since = "1.51.0")]
#[rustc_macro_transparency = "semiopaque"]
pub macro addr_of($place:expr) {
    &raw const $place
}

/// 创建一个指向某个位置（place）的 `mut` 裸指针，不创建中间的引用。
///
/// `addr_of_mut!(expr)` 等价于 `&raw mut expr`。这个宏已经被*软弃用*；
/// 请改用 `&raw mut`。
///
/// 用 `&`/`&mut` 创建引用只有在该指针正确对齐
/// 并且指向已初始化的数据时才被允许。对于不满足这些要求的情况，
/// 应该改用裸指针。不过，`&mut expr as *mut _` 会先创建一个引用，
/// 再把它转换为裸指针，而那个引用要遵守和
/// 所有其他引用一样的规则。这个宏可以创建一个裸指针，*而不*先创建
/// 引用。
///
/// # <a id="safety"></a>安全要求
///
/// `addr_of_mut!(expr)` 中的 `expr` 会作为一个位置表达式来求值，但绝不会从那个
/// 位置加载数据，也不要求那个位置可解引用。这意味着 `addr_of_mut!((*ptr).field)`
/// 仍然要求到 `field` 的投影在边界内，使用和 [`offset`] 相同的规则。
/// 不过，即使 `ptr` 是空的、悬垂的或者没有对齐，`addr_of_mut!(*ptr)` 也是已定义的行为。
///
/// 注意，`Deref`/`Index` 强制转换（以及它们的可变版本）在
/// `addr_of_mut!` 内部也会像在其他地方一样被应用，这时会创建一个引用来调用 `Deref::deref` 或
/// `Index::index`。上面的那些说法只在没有应用这类
/// 强制转换时才成立。
///
/// [`offset`]: pointer::offset
///
/// # <a id="examples"></a>示例
///
/// **正确用法：创建一个指向未对齐数据的指针**
///
/// ```
/// use std::ptr;
///
/// #[repr(packed)]
/// struct Packed {
///     f1: u8,
///     f2: u16,
/// }
///
/// let mut packed = Packed { f1: 1, f2: 2 };
/// // `&mut packed.f2` would create an unaligned reference, and thus be Undefined Behavior!
/// let raw_f2 = ptr::addr_of_mut!(packed.f2);
/// unsafe { raw_f2.write_unaligned(42); }
/// assert_eq!({packed.f2}, 42); // `{...}` forces copying the field instead of creating a reference.
/// ```
///
/// **正确用法：创建一个指向未初始化数据的指针**
///
/// ```rust
/// use std::{ptr, mem::MaybeUninit};
///
/// struct Demo {
///     field: bool,
/// }
///
/// let mut uninit = MaybeUninit::<Demo>::uninit();
/// // `&uninit.as_mut().field` would create a reference to an uninitialized `bool`,
/// // and thus be Undefined Behavior!
/// let f1_ptr = unsafe { ptr::addr_of_mut!((*uninit.as_mut_ptr()).field) };
/// unsafe { f1_ptr.write(true); }
/// let init = unsafe { uninit.assume_init() };
/// ```
///
/// **不正确用法：越界的字段投影**
///
/// ```rust,no_run
/// use std::ptr;
///
/// #[repr(C)]
/// struct MyStruct {
///     field1: i32,
///     field2: i32,
/// }
///
/// let ptr: *mut MyStruct = ptr::null_mut();
/// let fieldptr = unsafe { ptr::addr_of_mut!((*ptr).field2) }; // Undefined Behavior ⚠️
/// ```
///
/// 字段投影 `.field2` 会把指针偏移 4 个字节，
/// 但对于 4 个字节来说，这个指针并不在一次分配的边界之内，
/// 所以这个偏移是未定义行为。
/// 关于边界内指针算术的完整要求列表，请看 [`offset`] 的文档；同样的
/// 要求也适用于字段投影，即使是在 `addr_of_mut!` 内部。（特别是，指针
/// 是空的还是悬垂的都没有区别。）
#[stable(feature = "raw_ref_macros", since = "1.51.0")]
#[rustc_macro_transparency = "semiopaque"]
pub macro addr_of_mut($place:expr) {
    &raw mut $place
}

/// 在 [`read_unaligned`] 和 [`write_unaligned`] 中使用，用来以对齐 1 来加载和存储 `T`，
/// 而不是它通常的 `align_of::<T>()` 对齐。
#[repr(Rust, packed)]
struct Unaligned<T>(T);
