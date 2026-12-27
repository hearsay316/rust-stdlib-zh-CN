//! 把数据固定在内存中某个位置的类型。
//!
//! 有时能够依赖某个值不能*移动*是很有用的，
//! 也就是说它在内存中的地址不能改变。这特别有用，尤其是当
//! 有一个或多个指向那个值的[*指针*][pointer]时。能够依赖这个
//! 保证——即一个[指针][pointer]所指向的值（它的**被指向的东西**）会
//!
//! 1. 不从它的内存位置被*移出*
//! 2. 更一般地说，在同一个内存位置保持*有效*
//!
//! ——就叫作“固定”。我们会说一个满足这些保证的值已经被
//! “固定”了，因为它已经永久地（直到它的生命期结束）附着在它在
//! 内存中的位置上，就像被钉在钉板上一样。固定一个值是一个极其有用的
//! 构建块，让 [`unsafe`] 代码能够推理指向这个
//! 固定值的裸指针是否仍然有效。[稍后我们会看到][drop-guarantee]，一旦一个值被固定，
//! 它就必然在其内存位置有效，直到它的生命期结束。这个
//! “固定”的概念对于在像自引用
//! 类型和侵入式数据结构这样的东西之上实现安全接口是必要的，这些目前还不能在完全安全的 Rust 中
//! 只用经过借用检查的[引用][reference]来建模。
//!
//! “固定”让我们能把一个存在于内存中某个位置的*值*置于一种状态，
//! 在这种状态下，安全代码不能把这个值*移动*到内存中的另一个位置，也不能
//! 在它当前的位置使它失效（除非它实现了 [`Unpin`]，我们会
//! [在下面讨论][self#unpin]）。任何想以某种方式和这个固定值交互，
//! 而这种方式有可能违反这些保证的东西，必须承诺它不会真的
//! 违反它们，用 [`unsafe`] 关键字标记这个承诺是由用户
//! 而不是编译器维持的。这样，我们可以让其他 [`unsafe`] 代码依赖
//! 指向这个固定值的任何指针在它被固定期间可以安全地解引用。
//!
//! 注意，只要你不使用 [`unsafe`]，就不可能以不健全的方式创建或误用一个固定
//! 值。关于如何固定一个值以及如何使用那个固定值的实际细节，请看 [`Pin<Ptr>`] 的
//! 文档，这是一个从
//! 用户的角度、不使用 [`unsafe`] 的做法。
//!
//! 本文档的其余部分是为了作为 [`Pin<Ptr>`] 用户的权威信息来源，这些用户
//! 正在实现一个为了有效性而依赖固定的接口的 [`unsafe`] 部分；
//! 在安全代码中使用 [`Pin<Ptr>`] 的用户不需要详细阅读它。
//!
//! 本文档有好几个部分：
//!
//! * [什么是“*移动*”？][what-is-moving]
//! * [什么是“固定”？][what-is-pinning]
//! * [地址敏感性，也就是“我们什么时候需要固定？”][address-sensitive-values]
//! * [有地址敏感状态的类型的例子][address-sensitive-examples]
//!   * [自引用结构体][self-ref]
//!   * [侵入式双向链表][linked-list]
//! * [微妙细节和 `Drop` 保证][subtle-details]
//!
//! # <a id="what-is-moving"></a>什么是“*移动*”？
//! [what-is-moving]: self#what-is-moving
//!
//! 当我们说一个值被*移动*了，我们的意思是编译器把它逐字节地
//! 从一个位置复制到另一个位置。在纯机械的意义上，这和
//! 把一个值从内存中的一个地方 [`Copy`] 到另一个地方是一样的。在 Rust 中，“移动”带有
//! 从一个变量到另一个变量的所有权转移的语义，这是
//! [`Copy`] 和移动之间的关键区别。不过，就本模块的文档而言，当我们
//! 用斜体写*移动*时，我们*专门*指的是这个值在
//! 位于内存中一个新位置的机械意义上*移动*了。
//!
//! Rust 中的所有值都是平凡的*可移动*的。这意味着一个值所在的
//! 地址在两次借用之间不一定是稳定的。编译器被允许*移动*一个值
//! 到一个新地址，而不运行任何代码来通知那个值它的地址
//! 变了。虽然编译器不会在没有发生语义移动的地方插入内存*移动*，
//! 但有很多地方一个值*可能*被移动。例如，在做
//! 赋值或把一个值传进一个函数时。
//!
//! ```
//! #[derive(Default)]
//! struct AddrTracker(Option<usize>);
//!
//! impl AddrTracker {
//!     // If we haven't checked the addr of self yet, store the current
//!     // address. If we have, confirm that the current address is the same
//!     // as it was last time, or else panic.
//!     fn check_for_move(&mut self) {
//!         let current_addr = self as *mut Self as usize;
//!         match self.0 {
//!             None => self.0 = Some(current_addr),
//!             Some(prev_addr) => assert_eq!(prev_addr, current_addr),
//!         }
//!     }
//! }
//!
//! // Create a tracker and store the initial address
//! let mut tracker = AddrTracker::default();
//! tracker.check_for_move();
//!
//! // Here we shadow the variable. This carries a semantic move, and may therefore also
//! // come with a mechanical memory *move*
//! let mut tracker = tracker;
//!
//! // May panic!
//! // tracker.check_for_move();
//! ```
//!
//! 在这个意义上，Rust 不保证 `check_for_move()` 永远不会 panic，因为
//! 编译器被允许在许多情况下*移动* `tracker`。
//!
//! 常见的智能指针类型，例如 [`Box<T>`] 和 [`&mut T`]，也允许*移动*它们指向的
//! 底层*值*：你可以从一个 [`Box<T>`] 中移出，或者用 [`mem::replace`]
//! 把一个 `T` 从一个 [`&mut T`] 中移出。因此，把一个值（例如上面的 `tracker`）放在一个
//! 指针后面，本身并不足以确保它的地址不变。
//!
//! # <a id="what-is-pinning"></a>什么是“固定”？
//! [what-is-pinning]: self#what-is-pinning
//!
//! 当一个值被置于一种保证
//! *位于内存中同一个地方*的状态时，从它被固定起直到它的
//! [`drop`] 被调用，我们就说它被*固定*了。
//!
//! ## <a id="address-sensitive-values-aka-when-we-need-pinning"></a>地址敏感的值，也就是“我们什么时候需要固定”
//! [address-sensitive-values]: self#address-sensitive-values-aka-when-we-need-pinning
//!
//! Rust 中的大多数值完全不介意被随意*移动*。
//! 对于那些*任何*值都*总是*可以
//! 被随意*移动*的类型，应该实现 [`Unpin`]，我们会在[下面][self#unpin]更多地讨论它。
//!
//! [`Pin`] 专门针对的是允许在
//! 某些类型周围实现*安全接口*，这些类型有某种状态，在这种状态下它们变得“地址敏感”。处于这种
//! “地址敏感”状态的值*不*接受被随意*移动*。这样一个值在
//! 它生命期的地址敏感部分必须保持*未被移动*且有效，因为某些
//! 接口依赖这些不变量成立才能使它的实现是健全的。
//!
//! 作为一种可能变得地址敏感的类型的例子，考虑一个
//! 包含指向它自己另一部分数据的指针的类型，*也就是*“自引用”类型。为了让
//! 这样的类型被健全地实现，指向 `self` 数据内部的指针必须在
//! 每次被访问时都被证明有效。但如果那个值被*移动*了，这个指针仍然
//! 指向这个值原来所在的旧地址，而不是指向 `self` 的新位置，
//! 因而变得无效。这种自引用类型的一个关键例子是
//! 编译器为 `async fn` 生成的实现 [`Future`] 的状态机。
//!
//! 有*地址敏感*状态的类型通常遵循一个生命周期，
//! 它看起来大致像这样：
//!
//! 1. 创建一个可以自由移动的值。
//!     * 例如调用一个异步函数，它返回一个实现 [`Future`] 的状态机
//! 2. 某个操作使这个值依赖于它自己的地址不变
//!     * 例如第一次对产生的 [`Future`] 调用 [`poll`]
//! 3. 这个类型的安全接口的更多部分使用内部 [`unsafe`] 操作，
//!    它们假定这个值的地址是稳定的
//!     * 例如之后对 [`poll`] 的调用
//! 4. 在这个值失效（例如被释放）之前，它会被*丢弃*，给它一个机会
//!    通知所有持有指向它自己的指针的东西，这些指针将失效
//!     * 例如 [`drop`] 这个 [`Future`] [^pin-drop-future]
//!
//! 有两种可能的方式可以确保上面第 2 点和第 3 点要求的不变量（它们
//! 适用于任何地址敏感类型，不只是自引用类型）不被打破。
//!
//! 1. 让这个值检测它何时被移动，并更新所有指向它自己的指针。
//! 2. 保证在指向它的指针预期有效、
//!    可解引用的期间，这个值的地址不改变（并且那块内存不被
//!    重用于任何其他东西）。
//!
//! 由于如我们所讨论的，Rust 可以在不通知值它们被移动的情况下移动值，
//! 第一个选择被排除了。
//!
//! 为了实现第二个选择，我们必须以某种方式强制执行它的关键不变量，
//! *也就是*防止这个值被*移动*或以其他方式失效（你可能注意到这
//! 听起来非常像*固定*一个值的定义）。在 Rust 中有几种方式
//! 可能可以强制执行这个不变量：
//!
//! 1. 提供一个完全 `unsafe` 的 API 来和这个对象交互，从而要求每个调用者
//!    自己维持这个不变量
//! 2. 把不能被移动的值存储在一个由对象内部仔细管理的指针
//!    之后
//! 3.  利用类型系统，通过呈现一个受限的
//!    API 表面来编码并强制执行这个不变量，用于和*任何*需要这些不变量的对象交互
//!
//! 第一个选择显然是不可取的，因为接口的 [`unsafe`] 性会
//! 传播到所有和这个对象交互的代码中。
//!
//! 对于一些用例，特别是
//! 自引用类型，第二个选择是一个可行的解决方案。在这个模型下，任何有地址敏感状态的类型
//! 最终都会把它的数据存储在像 [`Box<T>`] 这样的东西里，小心地管理对
//! 那些数据的内部访问以确保没有*移动*或其他失效发生，最后
//! 在上面提供一个安全的接口。
//!
//! 使用这个模型有几个相互关联的缺点。最重要的是
//! 每个单独的对象都必须假定它*只能靠自己*来确保
//! 它的数据不会被*移动*或以其他方式失效。由于不同类型的值之间没有共享的
//! 契约，一个对象不能假定和它交互的其他
//! 对象会正确遵守和它的数据交互有关的不变量，因此必须
//! 保护它不受任何人的影响。因此，地址敏感类型的*组合*
//! 每次向其中添加一个新对象时都至少需要一层指针间接
//! （而且，实际上，还需要一次堆分配）。
//!
//! 虽然还有其他原因，但这个组合代价高昂的问题是促使
//! Rust 采用另一种模型的关键因素。特别是当
//! 人们考虑例如把最终组成一个异步任务的 [`Future`] 组合在一起意味着什么时
//! （包括地址敏感的 `async fn` 状态
//! 机），这个问题尤其突出。可以想象，可能有很多层 [`Future`] 组合在一起，
//! 包括处理任务不同部分的多层 `async fn`。在这种情况下，
//! 强制每一层组合都进行间接和分配被认为不可接受。
//!
//! [`Pin<Ptr>`] 是第三个选择的一种实现。它让我们能解决
//! 讨论第二个选择时提到的问题，方法就是围绕
//! “固定”数据的保证构建一种*共享的契约语言*。
//!
//! [^pin-drop-future]: Future 本身永远不需要通知其他代码它们
//! 正在被丢弃，但像基于栈的侵入式链表这样的数据结构需要。
//!
//! ## <a id="using-pinptr-to-pin-values"></a>用 [`Pin<Ptr>`] 固定值
//!
//! 为了固定一个值，我们把一个*指向那个值的指针*（某种类型 `Ptr`）包在一个
//! [`Pin<Ptr>`] 里。[`Pin<Ptr>`] 可以包装任何指针类型，形成一个承诺：**被指向的东西**
//! 不会被*移动*或[以其他方式失效][subtle-details]。
//!
//! 我们把这样一个 [`Pin`] 包装的指针叫作**固定指针，**（或者固定引用、固定
//! `Box` 等），因为它的存在就是在概念上把底层的
//! 被指向的东西固定在原地的东西：它就是那个比喻中把数据固定在钉板
//! （内存）上的“钉子”。
//!
//! 注意，被 [`Pin`] 包装的东西不是我们想要固定的值本身，而
//! 是一个指向那个值的指针！[`Pin<Ptr>`] 固定的不是 `Ptr`；它固定的是
//! 这个指针的***被指向的**值*。
//!
//! ### <a id="pinning-as-a-library-contract"></a>作为一种库契约的固定
//!
//! 固定不需要也不使用任何编译器“魔法”[^noalias]，只是
//! 库 API 的 [`unsafe`] 部分和它的用户之间的一个特定契约。
//!
//! 作为 [`Pin`] API 的 [`unsafe`] 部分的用户，强调这一点很重要。
//! 实际上，这意味着通过创建一个
//! [`Pin<Ptr>`] 来执行“固定”一个值的操作，*并不会*真正改变编译器对
//! 内部值的行为方式！有可能用不正确的 [`unsafe`] 代码创建一个 [`Pin<Ptr>`]，指向一个
//! 实际上不满足固定值必须满足的不变量的值，并以
//! 这种方式导致未定义行为，即使是在（从那一点起）完全安全的代码中。同样，使用
//! [`unsafe`]，你可以从一个 [`Pin<Ptr>`] 得到一个裸的 [`&mut T`]，并
//! 用它无效地*移动*出这个固定值。确保这些不变量不被违反是
//! [`Pin`] API 的 [`unsafe`] 部分的用户的工作。
//!
//! 这和例如 [`UnsafeCell`] 不同，后者会改变程序编译
//! 产物的语义。一个 [`Pin<Ptr>`] 是一个指向某个值的句柄，我们承诺不会从它移出，
//! 但 Rust 仍然认为所有值本身从根本上都是可移动的，*例如*通过
//! 赋值或 [`mem::replace`]。
//!
//! [^noalias]: 这里有一点细微的差别还在决定中，即
//! `Pin<&mut T>` 的别名语义应该是什么，但截至目前这是对的。
//!
//! ### <a id="how-pin-prevents-misuse-in-safe-code"></a>[`Pin`] 如何防止在安全代码中误用
//!
//! 为了实现固定被指向的值这个目标，[`Pin<Ptr>`] 在安全代码中限制了对
//! 被包装的 `Ptr` 类型的访问。具体来说，[`Pin`] 不允许
//! 以会让用户*移动*底层被指向的值的方式访问
//! 被包装的指针，或者在不使用 [`unsafe`] 的情况下把那块内存重用于其他东西。例如，
//! [`Pin<&mut T>`] 让安全地得到被包装的 <code>[&mut] T</code> 变得不可能，因为
//! 通过那个 <code>[&mut] T</code>，可以*移动*底层值，把它移出
//! 这个指针，用的是 [`mem::replace`] 等。
//!
//! 如上所述，这个承诺必须由 [`unsafe`] 代码手动维持，这些代码
//! 和 [`Pin<Ptr>`] 交互，这样其他 [`unsafe`] 代码才能依赖被指向的值
//! *未被移动*且有效。对处于地址敏感状态的值进行操作的接口
//! 会接受一个像 <code>[Pin]<[&mut] T></code> 或 <code>[Pin]<[Box]\<T>></code> 这样的参数，来
//! 向调用者表明这个契约。
//!
//! [如下面所讨论][drop-guarantee]的，在地址敏感类型的接口中选择使用固定保证，
//! 对该类型上一些安全 trait 的实现
//! 也有影响。
//!
//! ## <a id="interaction-between-deref-and-pinptr"></a>[`Deref`] 和 [`Pin<Ptr>`] 之间的交互
//!
//! 由于 [`Pin<Ptr>`] 可以包装任何指针类型，它使用 [`Deref`] 和 [`DerefMut`] 来
//! 识别被固定数据（被指向的东西）的类型，并提供（受限的）对它的访问。
//!
//! 一个 [`Pin<Ptr>`]，其中 [`Ptr: Deref`][Deref]，是一个“`Ptr` 风格”的指向已固定的
//! [`Ptr::Target`][Target] 的固定指针——所以，<code>[Pin]<[Box]\<T>></code> 是一个指向
//! 已固定的 `T` 的拥有的固定指针，而 <code>[Pin]<[Rc]\<T>></code> 是一个指向
//! 已固定的 `T` 的引用计数固定指针。
//!
//! [`Pin<Ptr>`] 还使用 [`<Ptr as Deref>::Target`][Target] 类型信息来修改
//! 它被允许提供的、用于和那份数据交互的接口（例如，当一个
//! 固定指针指向实现了 [`Unpin`] 的固定数据时，如
//! [下面所讨论][self#unpin]的那样）。
//!
//! [`Pin<Ptr>`] 要求 `Ptr` 上的 [`Deref`] 和 [`DerefMut`] 实现
//! 返回一个直接指向固定数据的指针，并且在实现过程中不从 `self` 参数中*移出*，
//! 即在 [`DerefMut::deref_mut`] 的实现中。[`unsafe`] 代码包装带有这种
//! “恶意”[`Deref`] 实现的指针类型是不健全的；请看 [`Pin<Ptr>::new_unchecked`]
//! 了解细节。
//!
//! ## <a id="fixing-addrtracker"></a>修复 `AddrTracker`
//!
//! 稳定地址的保证是让我们的 `AddrTracker` 例子工作所必需的。当
//! `check_for_move` 看到一个 <code>[Pin]<&mut AddrTracker></code> 时，它可以安全地假定那个值
//! 会存在于同一个地址，直到那个值离开作用域，因此多次调用
//! 它*不可能* panic。
//!
//! ```
//! use std::marker::PhantomPinned;
//! use std::pin::Pin;
//! use std::pin::pin;
//!
//! #[derive(Default)]
//! struct AddrTracker {
//!     prev_addr: Option<usize>,
//!     // remove auto-implemented `Unpin` bound to mark this type as having some
//!     // address-sensitive state. This is essential for our expected pinning
//!     // guarantees to work, and is discussed more below.
//!     _pin: PhantomPinned,
//! }
//!
//! impl AddrTracker {
//!     fn check_for_move(self: Pin<&mut Self>) {
//!         let current_addr = &*self as *const Self as usize;
//!         match self.prev_addr {
//!             None => {
//!                 // SAFETY: we do not move out of self
//!                 let self_data_mut = unsafe { self.get_unchecked_mut() };
//!                 self_data_mut.prev_addr = Some(current_addr);
//!             },
//!             Some(prev_addr) => assert_eq!(prev_addr, current_addr),
//!         }
//!     }
//! }
//!
//! // 1. Create the value, not yet in an address-sensitive state
//! let tracker = AddrTracker::default();
//!
//! // 2. Pin the value by putting it behind a pinning pointer, thus putting
//! // it into an address-sensitive state
//! let mut ptr_to_pinned_tracker: Pin<&mut AddrTracker> = pin!(tracker);
//! ptr_to_pinned_tracker.as_mut().check_for_move();
//!
//! // Trying to access `tracker` or pass `ptr_to_pinned_tracker` to anything that requires
//! // mutable access to a non-pinned version of it will no longer compile
//!
//! // 3. We can now assume that the tracker value will never be moved, thus
//! // this will never panic!
//! ptr_to_pinned_tracker.as_mut().check_for_move();
//! ```
//!
//! 注意，这个不变量是通过让调用会
//! 对固定值执行移动的代码变得不可能来强制执行的。之所以如此，是因为访问那个固定
//! 值的唯一方式是通过固定 <code>[Pin]<[&mut] T></code>，而它反过来限制了我们的访问。
//!
//! ## [`Unpin`]
//!
//! 绝大多数 Rust 类型没有地址敏感状态。这些类型
//! 实现 [`Unpin`] 自动 trait，它取消了
//! [`Pin`] 在*被指向的*类型 `T` 是 [`Unpin`] 时的限制效果。当 [`T: Unpin`][Unpin] 时，
//! <code>[Pin]<[Box]\<T>></code> 的功能和一个非固定的 [`Box<T>`] 完全相同；类似地，
//! <code>[Pin]<[&mut] T></code> 不会施加超出普通
//! [`&mut T`] 的额外限制。
//!
//! 这个 trait 的想法是缓解某些 API 降低了的人体工程学，这些 API 为了某些类型的
//! 健全性要求使用 [`Pin`]，但也想被其他
//! 不关心固定的类型使用。这种 API 的典型例子是 [`Future::poll`]。有很多
//! [`Future`] 类型不关心固定。这些 future 可以实现 [`Unpin`]，
//! 从而绕过 API 中和固定有关的限制，同时仍然允许
//! *确实*需要固定的那部分 [`Future`] 被健全地实现。
//!
//! 注意，[`Pin<Ptr>`] 和 [`Unpin`] 之间的交互是通过
//! **被指向的**值的类型 [`<Ptr as Deref>::Target`][Target] 进行的。`Ptr` 类型本身
//! 是否实现 [`Unpin`] 不影响 [`Pin<Ptr>`] 的行为。例如，无论
//! [`Box`] 是否是 [`Unpin`] 的，都对 <code>[Pin]<[Box]\<T>></code> 的行为没有影响，因为
//! `T` 是被指向的值的类型，而不是 [`Box`]。所以，`T` 是否实现 [`Unpin`] 才是
//! 影响 <code>[Pin]<[Box]\<T>></code> 的行为的东西。
//!
//! 属于 [`Unpin`] 的内建类型包括所有原始类型，例如 [`bool`]、[`i32`]、
//! 和 [`f32`]，引用（<code>[&]T</code> 和 <code>[&mut] T</code>）等，以及许多
//! core 和标准库类型，例如 [`Box<T>`]、[`String`] 等。
//! 这些类型被标记为 [`Unpin`]，因为它们没有像我们
//! 上面讨论的那种地址敏感状态。如果它们确实有这样的状态，它们的接口中那些部分
//! 如果不通过固定来表达就是不健全的，那它们就需要
//! 不实现 [`Unpin`]。
//!
//! 编译器可以自由地采取保守的立场把类型标记为 [`Unpin`]，只要
//! 组成它的字段的所有类型也都是 [`Unpin`] 的。这是因为如果一个类型
//! 实现了 [`Unpin`]，那么这个类型的实现依赖
//! 固定相关的保证来保证健全性就是不健全的，*即使*是通过一个“固定”指针来看它！
//! 一个为了健全性而依赖固定的类型，其实现者有责任
//! 通过添加 [`PhantomPinned`] 字段来确保这个类型*没有*被标记为 [`Unpin`]。这
//! 正是我们在上面的 `AddrTracker` 例子中所做的。如果不这样做，你*绝不能*
//! 依赖固定相关的保证适用于你的类型！
//!
//! 如果你确实需要固定一个实现了 [`Unpin`] 的外部类型或内建类型的值，
//! 你就需要为你想固定的 [`Unpin`] 类型创建你自己的包装类型，然后
//! 用 [`PhantomPinned`] 退出 [`Unpin`]。
//!
//! 暴露对你想保持固定的内部字段的访问也必须仔细
//! 考虑！记住，暴露一个方法，它给出对一个
//! <code>[Pin]<[&mut] InnerT></code> 的访问，其中 <code>InnerT: [Unpin]</code>，会让安全代码
//! 轻易地把内部值从那个固定指针中移出，而这正是你
//! 想要防止的！通过一个固定指针暴露一个固定值的字段叫作
//! “投影”一个 pin，而决定一个 pin 在哪些情况下可以
//! 被投影的更一般的情况叫作“结构化固定”。我们会在
//! [下面][structural-pinning]更详细地讨论这一点。
//!
//! # <a id="examples-of-address-sensitive-types"></a>地址敏感类型的例子
//! [address-sensitive-examples]: #examples-of-address-sensitive-types
//!
//! ## <a id="a-self-referential-struct"></a>一个自引用结构体
//! [self-ref]: #a-self-referential-struct
//! [`Unmovable`]: #a-self-referential-struct
//!
//! 自引用结构体是最简单的一种地址敏感类型。
//!
//! 让一个结构体持有指回它自己的指针通常很有用，这
//! 让程序能高效地跟踪结构体的各个部分。
//! 下面，`slice` 字段是一个指向 `data` 字段内部的指针，
//! 我们可以想象它被用来跟踪 `data` 的一个滑动窗口，在解析器
//! 代码中。
//!
//! 如前所述，这个模式也被编译器生成的
//! [`Future`] 广泛使用。
//!
//! ```rust
//! use std::pin::Pin;
//! use std::marker::PhantomPinned;
//! use std::ptr::NonNull;
//!
//! /// This is a self-referential struct because `self.slice` points into `self.data`.
//! struct Unmovable {
//!     /// Backing buffer.
//!     data: [u8; 64],
//!     /// Points at `self.data` which we know is itself non-null. Raw pointer because we can't do
//!     /// this with a normal reference.
//!     slice: NonNull<[u8]>,
//!     /// Suppress `Unpin` so that this cannot be moved out of a `Pin` once constructed.
//!     _pin: PhantomPinned,
//! }
//!
//! impl Unmovable {
//!     /// Creates a new `Unmovable`.
//!     ///
//!     /// To ensure the data doesn't move we place it on the heap behind a pinning Box.
//!     /// Note that the data is pinned, but the `Pin<Box<Self>>` which is pinning it can
//!     /// itself still be moved. This is important because it means we can return the pinning
//!     /// pointer from the function, which is itself a kind of move!
//!     fn new() -> Pin<Box<Self>> {
//!         let res = Unmovable {
//!             data: [0; 64],
//!             // We only create the pointer once the data is in place
//!             // otherwise it will have already moved before we even started.
//!             slice: NonNull::from(&[]),
//!             _pin: PhantomPinned,
//!         };
//!         // First we put the data in a box, which will be its final resting place
//!         let mut boxed = Box::new(res);
//!
//!         // Then we make the slice field point to the proper part of that boxed data.
//!         // From now on we need to make sure we don't move the boxed data.
//!         boxed.slice = NonNull::from(&boxed.data);
//!
//!         // To do that, we pin the data in place by pointing to it with a pinning
//!         // (`Pin`-wrapped) pointer.
//!         //
//!         // `Box::into_pin` makes existing `Box` pin the data in-place without moving it,
//!         // so we can safely do this now *after* inserting the slice pointer above, but we have
//!         // to take care that we haven't performed any other semantic moves of `res` in between.
//!         let pin = Box::into_pin(boxed);
//!
//!         // Now we can return the pinned (through a pinning Box) data
//!         pin
//!     }
//! }
//!
//! let unmovable: Pin<Box<Unmovable>> = Unmovable::new();
//!
//! // The inner pointee `Unmovable` struct will now never be allowed to move.
//! // Meanwhile, we are free to move the pointer around.
//! # #[allow(unused_mut)]
//! let mut still_unmoved = unmovable;
//! assert_eq!(still_unmoved.slice, NonNull::from(&still_unmoved.data));
//!
//! // We cannot mutably dereference a `Pin<Ptr>` unless the pointee is `Unpin` or we use unsafe.
//! // Since our type doesn't implement `Unpin`, this will fail to compile.
//! // let mut new_unmoved = Unmovable::new();
//! // std::mem::swap(&mut *still_unmoved, &mut *new_unmoved);
//! ```
//!
//! ## <a id="an-intrusive-doubly-linked-list"></a>一个侵入式的双向链表
//! [linked-list]: #an-intrusive-doubly-linked-list
//!
//! 在一个侵入式双向链表中，集合本身并不拥有存储
//! 它每个元素的内存。相反，每个客户都可以自由地以它喜欢的任何方式为它
//! 添加到列表中的元素分配空间，包括在栈上！元素可以存储
//! 在一个比集合生命周期更短的栈帧中，前提是它们被从列表中移除，
//! 在那个栈帧离开作用域之前。
//!
//! 要让这样的侵入式数据结构工作，每个元素都在自己的数据中存储指向它的前驱
//! 和后继的指针，而不是由列表结构本身管理那些
//! 指针。正是在这个意义上，这个结构是“侵入式”的：元素在更大的结构中如何
//! 存储的细节“侵入”了元素
//! 类型本身的实现！
//!
//! 这种数据结构的完整实现细节不在本文档的
//! 范围之内，但我们会讨论 [`Pin`] 如何能帮助做到这一点。
//!
//! 使用这样的侵入式模式，元素只有被固定后才能添加。如果我们想想
//! 把未固定的值添加到这样的列表中会有什么后果，这一点就很清楚了：
//!
//! *移动*一个元素的数据或以其他方式使它失效，会让指回它的指针失效，
//! 这些指针存储在它前面和后面的元素中。因此，为了健全地解引用
//! 存储的指向下一个和上一个元素的指针，我们必须满足这个保证：
//! 没有任何东西使这些指针（它们指向我们不拥有的数据）失效。
//!
//! 此外，每个元素的 [`Drop`][Drop] 实现必须以某种方式通知它的
//! 前驱和后继元素，在它被完全
//! 销毁之前它应该从列表中被移除，否则指回它的指针会再次失效。
//!
//! 关键是，这意味着我们必须能够依赖 [`drop`] 总是在一个
//! 元素失效之前被调用。如果一个元素可以在没有
//! 调用 [`drop`] 的情况下被释放或以其他方式失效，那么它的相邻元素中存储的指向它的指针就会
//! 变得无效，这会破坏这个数据结构。
//!
//! 因此，固定数据还附带[“`Drop` 保证”][drop-guarantee]。
//!
//! # <a id="subtle-details-and-the-drop-guarantee"></a>微妙细节和 `Drop` 保证
//! [subtle-details]: self#subtle-details-and-the-drop-guarantee
//! [drop-guarantee]: self#subtle-details-and-the-drop-guarantee
//!
//! 固定的目的*不仅仅*是防止一个值被*移动*，而是更
//! 一般地，能够依赖这个固定的值*保持有效**在一个特定位置***，在
//! 内存中。
//!
//! 为了做到这一点，固定一个值增加了一个*额外的*不变量，要使
//! 已固定数据的使用有效，必须维持这个不变量，它是在同类型的非固定值
//! 要有效就必须维持的那些不变量之上增加的：
//!
//! 从通过构造一个指向某个值的 [`Pin`] 固定指针把它固定起来的那一刻起，这个值
//! 就必须*在内存中的同一个地址上保持**有效***，*直到它的 [`drop`] 处理函数被
//! 调用。*
//!
//! 这里有一些我们还没有详细讨论的微妙之处。上面
//! 描述的不变量意味着，是的，
//!
//! 1. 这个值不能从它在内存中的位置被移出
//!
//! 但它也意味着，
//!
//! 2. 存储这个值的内存位置不能失效或被挪作他用，
//!    在已固定值的生命期内，直到它的 [`drop`] 返回或 panic
//!
//! 这一点很微妙，但对于健全地实现侵入式数据结构是必需的。
//!
//! ## <a id="drop-guarantee"></a>`Drop` 保证
//!
//! 需要有一种方式，让一个已固定的值通知所有依赖它固定
//! 状态的代码它即将被销毁。这样，依赖它的代码可以
//! 从它的数据结构中移除这个固定值的地址，或者在其他方面改变它的行为，因为
//! 它知道不能再依赖那个值存在于它被固定的位置上。
//!
//! 因此，在任何我们可能想覆盖一个固定值的情况下，那个值的 [`drop`] 必须
//! 事先被调用（除非这个固定值实现了 [`Unpin`]，那样的话我们可以像往常一样
//! 忽略 [`Pin`] 的所有保证）。
//!
//! 最常见的存储重用情况是栈上的值作为
//! 函数返回的一部分被销毁，以及堆存储被释放。在这两种情况下，[`drop`] 都会
//! 由 Rust 在使用标准安全代码时替我们运行。不过，对于手动堆分配或
//! 其他自定义分配的存储，[`unsafe`] 代码必须确保先调用 [`ptr::drop_in_place`]，
//! 再释放并重用该存储。
//!
//! 此外，即使没有任何存储被（取消）分配，存储“重用”/失效也可能发生。
//! 例如，如果我们有一个包含 `Some(v)` 的 [`Option`]，其中 `v` 是固定的，那么 `v`
//! 会因为把这个 option 设为 `None` 而失效。
//!
//! 类似地，如果用一个 [`Vec`] 存储已固定的值，并用 [`Vec::set_len`]
//! 手动“杀死”向量的某些元素，所有被“杀死”的项都会失效，
//! 如果这些项是被固定的，那就是*未定义行为*。
//!
//! 这两种情况都有些刻意，但至关重要的是要记住，[`Pin`] 固定的数据
//! 在失效之前*必须*被 [`drop`]；这不仅是为防止内存泄漏，也是
//! 一个健全性问题。作为推论，下面的代码*永远*不可能是安全的：
//!
//! ```rust
//! # use std::mem::ManuallyDrop;
//! # use std::pin::Pin;
//! # struct Type;
//! // Pin something inside a `ManuallyDrop`. This is fine on its own.
//! let mut pin: Pin<Box<ManuallyDrop<Type>>> = Box::pin(ManuallyDrop::new(Type));
//!
//! // However, creating a pinning mutable reference to the type *inside*
//! // the `ManuallyDrop` is not!
//! let inner: Pin<&mut Type> = unsafe {
//!     Pin::map_unchecked_mut(pin.as_mut(), |x| &mut **x)
//! };
//! ```
//!
//! 因为 [`mem::ManuallyDrop`] 抑制了 `Type` 的析构函数，所以当
//! <code>[Box]<[ManuallyDrop]\<Type>></code> 被丢弃时，析构函数不会运行，从而违反了
//! <code>[Pin]<[&mut] Type>></code> 的丢弃保证。
//!
//! 当然，以一种让底层存储永远不会失效
//! 或被重用的方式*泄漏*内存仍然是可以的：[`mem::forget`] 一个 [`Box<T>`] 可以防止它的存储
//! 被重用，所以 [`drop`] 保证仍然得到满足。
//!
//! # <a id="implementing-an-address-sensitive-type"></a>实现地址敏感类型。
//!
//! 本节详细讨论实现你自己的
//! 地址敏感类型时的重要注意事项，这和只是泛型地使用 [`Pin<Ptr>`]
//! 是不同的。
//!
//! ## <a id="implementing-drop-for-types-with-address-sensitive-states"></a>为有地址敏感状态的类型实现 [`Drop`]
//! [drop-impl]: self#implementing-drop-for-types-with-address-sensitive-states
//!
//! [`drop`] 函数接受 [`&mut self`]，但*即使那个 `self` 已经被
//! 固定*，它也会被调用！为有地址敏感状态的类型实现 [`Drop`] 需要一些小心，因为如果 `self`
//! 确实在 [`drop`] 被调用之前处于地址敏感状态，那就好像编译器
//! 自动调用了 [`Pin::get_unchecked_mut`]。
//!
//! 在纯安全代码中这永远不会造成问题，因为创建一个指向
//! 有地址敏感状态的类型（因此不实现 `Unpin`）的固定指针需要 `unsafe`，
//! 但要注意，选择利用固定相关的保证
//! 来为你类型实现中的有效性提供依据，对这个类型的
//! [`Drop`][Drop] 的实现也有影响：如果你的类型的一个元素可能被固定过，
//! 你就必须把 [`Drop`][Drop] 当作隐式地接受 <code>self: [Pin]<[&mut] Self></code>。
//!
//! 你应该像下面这样实现 [`Drop`]：
//!
//! ```rust,no_run
//! # use std::pin::Pin;
//! # struct Type;
//! impl Drop for Type {
//!     fn drop(&mut self) {
//!         // `new_unchecked` is okay because we know this value is never used
//!         // again after being dropped.
//!         inner_drop(unsafe { Pin::new_unchecked(self)});
//!         fn inner_drop(this: Pin<&mut Type>) {
//!             // Actual drop code goes here.
//!         }
//!     }
//! }
//! ```
//!
//! 函数 `inner_drop` 的签名就是 [`drop`] 在这种情况下*应该*有的签名。
//! 这确保你不会意外地以某种方式使用 `self`/`this`，
//! 而这种方式和固定不变量相冲突。
//!
//! 此外，如果你的类型是 [`#[repr(packed)]`][packed] 的，编译器会自动
//! 移动字段以便能丢弃它们。它甚至可能对
//! 碰巧对齐得足够好的字段这样做。因此，你不能
//! 对 [`#[repr(packed)]`][packed] 类型使用固定。
//!
//! ### <a id="implementing-drop-for-pointer-types-which-will-be-used-as-pinning-pointers"></a>为将用作 [`Pin`] 固定指针的指针类型实现 [`Drop`]
//!
//! 还应该注意，创建某种类型 `Ptr` 的固定指针*也*
//! 对 `Ptr` 类型必须如何实现 [`Drop`]
//! （以及 [`Deref`] 和 [`DerefMut`]）有影响！在实现一个可能被用作
//! 固定指针的指针类型时，你也必须像上面描述的那样小心，不要在
//! [`Drop`]、[`Deref`] 或 [`DerefMut`] 的
//! 实现中*移动*或以其他方式使被指向的东西失效。
//!
//! ## <a id="assigning-pinned-data"></a>“赋值”已固定的数据
//!
//! 虽然一般来说，通过一个 [`Pin<Ptr>`] 交换数据或赋值是无效的，原因和
//! 重用一个已固定对象的内存是无效的原因相同，但如果在实现时针对
//! 被修改的那个具体数据结构的需要特别小心，就可以有效地做到。
//! 例如，赋值函数必须知道如何更新所有对已固定
//! 地址的使用（以及任何其他为满足该类型有效性所必需的不变量）。对于
//! [`Unmovable`]（来自上面的例子），我们可以像这样写一个赋值函数：
//!
//! ```
//! # use std::pin::Pin;
//! # use std::marker::PhantomPinned;
//! # use std::ptr::NonNull;
//! # struct Unmovable {
//! #     data: [u8; 64],
//! #     slice: NonNull<[u8]>,
//! #     _pin: PhantomPinned,
//! # }
//! #
//! impl Unmovable {
//!     // Copies the contents of `src` into `self`, fixing up the self-pointer
//!     // in the process.
//!     fn assign(self: Pin<&mut Self>, src: Pin<&mut Self>) {
//!         unsafe {
//!             let unpinned_self = Pin::into_inner_unchecked(self);
//!             let unpinned_src = Pin::into_inner_unchecked(src);
//!             *unpinned_self = Self {
//!                 data: unpinned_src.data,
//!                 slice: NonNull::from(&mut []),
//!                 _pin: PhantomPinned,
//!             };
//!
//!             let data_ptr = unpinned_src.data.as_ptr() as *const u8;
//!             let slice_ptr = unpinned_src.slice.as_ptr() as *const u8;
//!             let offset = slice_ptr.offset_from(data_ptr) as usize;
//!             let len = unpinned_src.slice.as_ptr().len();
//!
//!             unpinned_self.slice = NonNull::from(&mut unpinned_self.data[offset..offset+len]);
//!         }
//!     }
//! }
//! ```
//!
//! 虽然我们不能让编译器替我们做赋值，但可以为
//! 可能需要它的类型编写这样的专门函数。
//!
//! 注意，*确实*可以通过 [`Pin::set()`] 泛型地通过一个 [`Pin<Ptr>`] 赋值。
//! 这不会违反任何保证，因为它会先对被指向的值运行 [`drop`]，然后
//! 再赋新值。因此，[`drop`] 实现仍然有机会在
//! 原来固定的值的内存位置被覆盖之前，向依赖它的值发送
//! 必要的通知。
//!
//! ## <a id="projections-and-structural-pinning"></a>投影和结构化固定
//! [structural-pinning]: self#projections-and-structural-pinning
//!
//! 对于普通的结构体，我们很自然地想添加*投影*方法，让调用者在
//! 能借用整个结构体时，可以
//! 借用结构体内部的一个或多个字段：
//!
//! ```
//! # struct Field;
//! struct Struct {
//!     field: Field,
//!     // ...
//! }
//!
//! impl Struct {
//!     fn field(&mut self) -> &mut Field { &mut self.field }
//! }
//! ```
//!
//! 在处理地址敏感类型时，这些函数的签名应该是什么并不明显。如果
//! `field` 接受 <code>self: [Pin]<[&mut Struct][&mut]></code>，它应该
//! 返回 [`&mut Field`] 还是 <code>[Pin]<[`&mut Field`]></code>？这个问题也会出现在
//! `enum` 和像 [`Vec<T>`]、[`Box<T>`]、[`RefCell<T>`] 这样的包装类型上。（这个问题
//! 同样适用于共享引用，但为了说明，我们会考察更常见的可变
//! 引用的情况）
//!
//! 事实证明，由 `Struct` 的作者决定“投影”应该产生哪种类型。
//! 不过这个选择必须是*一致的*：如果一个 pin 在一个地方被投影到某个字段，
//! 那么很可能不应该在其他地方不经过投影就暴露这个
//! pin。
//!
//! 作为数据结构的作者，你可以为每个字段决定固定是否
//! “传播”到这个字段。会传播的固定也叫“结构化的”，
//! 因为它遵循类型的结构。
//!
//! 这个选择取决于你的 [`unsafe`] 代码要正常工作需要这个字段提供什么保证。
//! 如果这个字段本身是地址敏感的，或者参与了父结构体的地址
//! 敏感性，它就需要被结构化固定。
//!
//! 一个有用的检验是：如果消费 <code>[Pin]\<[&mut Struct][&mut]></code> 的 [`unsafe`] 代码
//! 还需要记录字段本身的地址，这可能是那个字段
//! 被结构化固定的证据。不幸的是，没有一成不变的规则。
//!
//! ### <a id="choosing-pinning-not-to-be-structural-for-field"></a>选择让固定对 `field` *不是*结构化的……
//!
//! 虽然违反直觉，但这往往是更简单的选择：如果你不暴露一个
//! <code>[Pin]<[&mut] Field></code>，你就不需要小心其他代码
//! 从那个字段中移出，你只需要确保永远不会创建一个指向
//! 那个字段的固定引用。当然这也意味着，如果你决定一个字段没有
//! 结构化固定，你就不能编写 [`unsafe`] 代码来（错误地）假定那个
//! 字段*是*结构化固定的！
//!
//! 没有结构化固定的字段可以有一个投影方法，把
//! <code>[Pin]<[&mut] Struct></code> 转换成 [`&mut Field`]：
//!
//! ```rust,no_run
//! # use std::pin::Pin;
//! # type Field = i32;
//! # struct Struct { field: Field }
//! impl Struct {
//!     fn field(self: Pin<&mut Self>) -> &mut Field {
//!         // This is okay because `field` is never considered pinned, therefore we do not
//!         // need to uphold any pinning guarantees for this field in particular. Of course,
//!         // we must not elsewhere assume this field *is* pinned if we choose to expose
//!         // such a method!
//!         unsafe { &mut self.get_unchecked_mut().field }
//!     }
//! }
//! ```
//!
//! 在这种情况下，你还可以 <code>impl [Unpin] for Struct {}</code>，*即使*
//! `field` 的类型不是 [`Unpin`] 的。既然我们已经明确选择不关心
//! `field` 的固定保证，`field` 的类型和固定交互的方式在
//! 它在 `Struct` 中的使用语境下就不再相关了。
//!
//! ### <a id="choosing-pinning-to-be-structural-for-field"></a>选择让固定对 `field` *是*结构化的……
//!
//! 另一种选择是决定固定对 `field` 是“结构化的”，
//! 意思是如果结构体被固定，那么这个字段也是。
//!
//! 这允许写一个创建 <code>[Pin]<[`&mut Field`]></code> 的投影，从而
//! 证明这个字段是固定的：
//!
//! ```rust,no_run
//! # use std::pin::Pin;
//! # type Field = i32;
//! # struct Struct { field: Field }
//! impl Struct {
//!     fn field(self: Pin<&mut Self>) -> Pin<&mut Field> {
//!         // This is okay because `field` is pinned when `self` is.
//!         unsafe { self.map_unchecked_mut(|s| &mut s.field) }
//!     }
//! }
//! ```
//!
//! 结构化固定附带一些额外的要求：
//!
//! 1.  *结构化的 [`Unpin`]。*一个结构体能是 [`Unpin`] 的，只有当它所有的
//!     结构化固定字段也都是。这是 [`Unpin`] 默认的行为。
//!     不过，作为库作者，你有责任不写像
//!     <code>impl\<T> [Unpin] for Struct\<T> {}</code> 这样的东西，然后又提供一个方法，为
//!     `T` 的某个内部字段提供结构化固定，而它可能不是 [`Unpin`] 的！（添加*任何*
//!     投影操作都需要不安全代码，所以 [`Unpin`] 是一个安全 trait 这一事实并不
//!     违背“只有当你使用
//!     [`unsafe`] 时才需要担心这些”的原则。）
//!
//! 2.  *固定时的销毁。*如[上面][drop-impl]所讨论的，[`drop`] 接受
//!     [`&mut self`]，但这个结构体（以及它的字段）之前可能已经被固定。
//!     析构函数的写法必须就像它的参数是
//!     <code>self: [Pin]\<[`&mut Self`]></code>，作为替代。
//!
//!     因此，这个结构体*不能*是 [`#[repr(packed)]`][packed]。
//!
//! 3.  *结构化的销毁通知。*你必须维持
//!     [`Drop` 保证][drop-guarantee]：一旦你的结构体被固定，这个结构体的存储不能
//!     在不调用结构化固定字段的析构函数的情况下被重用。
//!
//!     这可能很棘手，[`VecDeque<T>`] 就是一个例子：如果某个析构函数 panic 了，[`VecDeque<T>`] 的
//!     析构函数可能无法对所有元素调用 [`drop`]。这违反了
//!     [`Drop` 保证][drop-guarantee]，因为它可能导致元素被释放
//!     而没有调用它们的析构函数。
//!
//!     [`VecDeque<T>`] 没有固定投影，所以它的析构函数是健全的。如果它想
//!     提供这样的结构化固定，它的析构函数就需要在有任何
//!     析构函数 panic 时中止进程。
//!
//! 4.  你不能提供任何其他可能导致数据从结构化字段中被*移出*的操作，
//!     当你的类型被固定时。例如，如果结构体包含一个
//!     [`Option<T>`]，并且有一个类似 [`take`][Option::take] 的操作，类型为
//!     <code>fn([Pin]<[&mut Struct\<T>][&mut]>) -> [`Option<T>`]</code>，
//!     那么这个操作可以用来把一个 `T` 从一个已固定的 `Struct<T>` 中移出——这
//!     意味着对于保存这个数据的字段，固定不能是结构化的。
//!
//!     关于从已固定的类型中移出数据的一个更复杂的例子，
//!     想象 [`RefCell<T>`] 有一个方法
//!     <code>fn get_pin_mut(self: [Pin]<[`&mut Self`]>) -> [Pin]<[`&mut T`]></code>。
//!     那么我们可以这样做：
//!     ```compile_fail
//!     fn exploit_ref_cell<T>(mut rc: Pin<&mut RefCell<T>>) {
//!         // Here we get pinned access to the `T`.
//!         let _: Pin<&mut T> = rc.as_mut().get_pin_mut();
//!
//!         // And here we have `&mut T` to the same data.
//!         let shared: &RefCell<T> = rc.into_ref().get_ref();
//!         let mut borrow = shared.borrow_mut();
//!         let content = &mut *borrow;
//!     }
//!     ```
//!     这是灾难性的：它意味着我们可以先固定
//!     [`RefCell<T>`] 的内容（使用 <code>[RefCell]::get_pin_mut</code>），然后用
//!     我们后来得到的可变引用移动那个内容。
//!
//! ### <a id="structural-pinning-examples"></a>结构化固定的例子
//!
//! 对于像 [`Vec<T>`] 这样的类型，两种可能（结构化固定或不固定）都
//! 有意义。一个有结构化固定的 [`Vec<T>`] 可以有 `get_pin`/`get_pin_mut`
//! 方法来得到指向元素的固定引用。不过，它*不能*允许调用
//! [`pop`][Vec::pop]（在一个已固定的 [`Vec<T>`] 上），因为那会移动（结构化
//! 固定的）内容！它也不能允许 [`push`][Vec::push]，这可能会重新分配内存，从而也
//! 移动内容。
//!
//! 一个没有结构化固定的 [`Vec<T>`] 可以
//! <code>impl\<T> [Unpin] for [`Vec<T>`]</code>，因为内容永远不会被固定，
//! 而且 [`Vec<T>`] 本身也可以被移动。
//! 在这种情况下，固定对这个向量根本没有任何影响。
//!
//! 在标准库中，指针类型一般没有结构化固定，
//! 因此它们不提供固定投影。这就是为什么 <code>[`Box<T>`]: [Unpin]</code>
//! 对所有 `T` 都成立。对指针类型这样做是有道理的，因为移动
//! [`Box<T>`] 实际上并不移动 `T`：[`Box<T>`] 可以自由地
//! 移动（也就是 [`Unpin`]），即使 `T` 不是。事实上，即使是 <code>[Pin]<[`Box<T>`]></code> 和
//! <code>[Pin]<[`&mut T`]></code> 本身也总是 [`Unpin`] 的，原因相同：
//! 它们的内容（`T`）是固定的，但指针本身可以移动而不移动
//! 已固定的数据。对于 [`Box<T>`] 和 <code>[Pin]<[`Box<T>`]></code>，
//! 内容是否固定完全独立于
//! 指针是否固定，这意味着固定*不是*结构化的。
//!
//! 在实现 [`Future`] 组合器时，你通常需要对
//! 嵌套的 future 使用结构化固定，因为你需要得到指向它们的固定（[`Pin`] 包装的）引用来
//! 调用 [`poll`]。但如果你的组合器包含其他不需要固定的数据，
//! 你可以让这些字段不是结构化的，从而可以用一个
//! 可变引用自由地访问它们，即使你只有 <code>[Pin]<[`&mut Self`]></code>
//! （例如在你自己的 [`poll`] 实现中）。
//!
//! [`&mut T`]: &mut
//! [`&mut self`]: &mut
//! [`&mut Self`]: &mut
//! [`&mut Field`]: &mut
//! [Deref]: crate::ops::Deref "ops::Deref"
//! [`Deref`]: crate::ops::Deref "ops::Deref"
//! [Target]: crate::ops::Deref::Target "ops::Deref::Target"
//! [`DerefMut`]: crate::ops::DerefMut "ops::DerefMut"
//! [`mem::swap`]: crate::mem::swap "mem::swap"
//! [`mem::forget`]: crate::mem::forget "mem::forget"
//! [ManuallyDrop]: crate::mem::ManuallyDrop "ManuallyDrop"
//! [RefCell]: crate::cell::RefCell "cell::RefCell"
//! [`drop`]: Drop::drop
//! [`ptr::write`]: crate::ptr::write "ptr::write"
//! [`Future`]: crate::future::Future "future::Future"
//! [drop-impl]: #drop-implementation
//! [drop-guarantee]: #drop-guarantee
//! [`poll`]: crate::future::Future::poll "future::Future::poll"
//! [&]: reference "shared reference"
//! [&mut]: reference "mutable reference"
//! [`unsafe`]: ../../std/keyword.unsafe.html "keyword unsafe"
//! [packed]: https://doc.rust-lang.org/nomicon/other-reprs.html#reprpacked
//! [`std::alloc`]: ../../std/alloc/index.html
//! [`Box<T>`]: ../../std/boxed/struct.Box.html
//! [Box]: ../../std/boxed/struct.Box.html "Box"
//! [`Box`]: ../../std/boxed/struct.Box.html "Box"
//! [`Rc<T>`]: ../../std/rc/struct.Rc.html
//! [Rc]: ../../std/rc/struct.Rc.html "rc::Rc"
//! [`Vec<T>`]: ../../std/vec/struct.Vec.html
//! [Vec]: ../../std/vec/struct.Vec.html "Vec"
//! [`Vec`]: ../../std/vec/struct.Vec.html "Vec"
//! [`Vec::set_len`]: ../../std/vec/struct.Vec.html#method.set_len "Vec::set_len"
//! [Vec::pop]: ../../std/vec/struct.Vec.html#method.pop "Vec::pop"
//! [Vec::push]: ../../std/vec/struct.Vec.html#method.push "Vec::push"
//! [`Vec::set_len`]: ../../std/vec/struct.Vec.html#method.set_len
//! [`VecDeque<T>`]: ../../std/collections/struct.VecDeque.html
//! [VecDeque]: ../../std/collections/struct.VecDeque.html "collections::VecDeque"
//! [`String`]: ../../std/string/struct.String.html "String"

#![stable(feature = "pin", since = "1.33.0")]

use crate::hash::{Hash, Hasher};
use crate::ops::{CoerceUnsized, Deref, DerefMut, DerefPure, DispatchFromDyn, LegacyReceiver};
#[allow(unused_imports)]
use crate::{
    cell::{RefCell, UnsafeCell},
    future::Future,
    marker::PhantomPinned,
    mem, ptr,
};
use crate::{cmp, fmt};

mod unsafe_pinned;

#[unstable(feature = "unsafe_pinned", issue = "125735")]
pub use self::unsafe_pinned::UnsafePinned;

/// 一个把它指向的东西固定在原地的指针。
///
/// [`Pin`] 是对某种指针 `Ptr` 的包装，它让那个指针“固定”它
/// 指向的值，从而阻止那个指针引用的值被移动
/// 或者在内存中的那个位置以其他方式失效，除非它实现了 [`Unpin`]。
///
/// *关于固定（pinning）更详尽的探讨，请看 [`pin` 模块][`pin` module] 文档。*
///
/// ## <a id="pinning-values-with-pinptr"></a>用 [`Pin<Ptr>`] 固定值
///
/// 为了固定一个值，我们把一个*指向那个值的指针*（某种类型 `Ptr`）包在一个
/// [`Pin<Ptr>`] 里。[`Pin<Ptr>`] 可以包装任何指针类型，形成一个承诺：**被指向的东西**
/// 不会被*移动*或[以其他方式失效][subtle-details]。如果被指向的值的类型
/// 实现了 [`Unpin`]，我们可以完全无视这些要求，并且可以把任何
/// 指向那个值的指针通过 [`Pin::new`] 直接包进 [`Pin`]。如果被指向的值的类型没有
/// 实现 [`Unpin`]，Rust 就不会让我们直接使用 [`Pin::new`] 函数，
/// 我们就需要用某种更专门的方式构造一个 [`Pin`] 包装的指针，
/// 这些方式在下面讨论。
///
/// 我们把这样一个 [`Pin`] 包装的指针叫作**固定指针**（或者固定引用、固定
/// [`Box`] 等），因为它的存在就是把底层被指向的东西固定在
/// 原地的东西：它就是那个比喻中把数据固定在钉板（内存）上的“钉子”。
///
/// 需要着重强调的是，[`Pin`] 里面的东西不是我们想要固定的值
/// 本身，而是一个指向那个值的指针！[`Pin<Ptr>`] 固定的不是 `Ptr`，而是
/// 这个指针的***被指向的**值*。
///
/// 为了健全性需要固定相关保证的最常见的一组类型是
/// 编译器生成的状态机，它们为下面这样的东西的返回值实现 [`Future`]：
/// `async fn`。这些编译器生成的 [`Future`] 可能包含自引用指针，这是
/// [`Pin`] 最常见的用例之一。关于这一点，更多细节在
/// [`pin` 模块][`pin` module] 文档中提供，但可以这么说，它们需要固定提供的保证才能
/// 被健全地实现。
///
/// 对 `async fn` 实现的这个要求意味着 [`Future`] trait
/// 要求所有对 [`poll`] 的调用都使用 <code>self: [Pin]\<&mut Self></code> 参数，而不是
/// 通常的 `&mut self`。因此，手动轮询一个 future 时，你需要先固定
/// 它。
///
/// 你可能注意到，源自 `async fn` 的 [`Future`] 只占所有
/// 存在的 [`Future`] 的一小部分，但我们不得不为所有 [`Future`] 修改 [`poll`] 的签名
/// 来迁就它们。这很不幸，但语言试图用一种方式
/// 缓解这个 API 选择带来的额外摩擦：[`Unpin`] trait。
///
/// 绝大多数 Rust 类型没有任何理由关心被固定。这些
/// 类型实现了 [`Unpin`] trait，它让这个类型的所有值完全退出
/// 和固定有关的保证。对于这些类型的值，用一个
/// [`Pin<Ptr>`] 指向一个值来固定它不会有任何实际效果。
///
/// 之所以有这个区别，正是为了让像 [`Future::poll`] 这样的 API 能对所有类型接受
/// 一个 [`Pin<Ptr>`] 参数，而只让真正关心固定保证的 [`Future`] 类型
/// 付出人体工程学上的代价。对于大多数 [`Future`] 类型
/// （它们没有理由关心被固定，因此实现了 [`Unpin`]），
/// <code>[Pin]\<&mut Self></code> 的行为会和普通的 `&mut Self` 完全一样，允许直接
/// 访问底层的值。只有*不*实现 [`Unpin`] 的类型会受到限制。
///
/// ### <a id="pinning-a-value-of-a-type-that-implements-unpin"></a>固定一个实现了 [`Unpin`] 的类型的值
///
/// 如果你需要“固定”的值的类型实现了 [`Unpin`]，你可以轻松地把任何
/// 指向那个值的指针包进一个 [`Pin`]，方法是调用 [`Pin::new`]。
///
/// ```
/// use std::pin::Pin;
///
/// // Create a value of a type that implements `Unpin`
/// let mut unpin_future = std::future::ready(5);
///
/// // Pin it by creating a pinning mutable reference to it (ready to be `poll`ed!)
/// let my_pinned_unpin_future: Pin<&mut _> = Pin::new(&mut unpin_future);
/// ```
///
/// ### <a id="pinning-a-value-inside-a-box"></a>把一个值固定在一个 [`Box`] 里
///
/// 固定一个没有实现 [`Unpin`] 的值，最简单也最灵活的方式是把这个值放进
/// 一个 [`Box`] 里，然后把这个 [`Box`] 变成一个“固定 [`Box`]”，方法是把它包在
/// 一个 [`Pin`] 里。你可以用 [`Box::pin`] 一步完成这两件事。让我们看一个
/// 用这个流程固定一个从调用 `async fn` 返回的 [`Future`] 的例子，这是上面描述的常见
/// 用例。
///
/// ```
/// use std::pin::Pin;
///
/// async fn add_one(x: u32) -> u32 {
///     x + 1
/// }
///
/// // Call the async function to get a future back
/// let fut = add_one(42);
///
/// // Pin the future inside a pinning box
/// let pinned_fut: Pin<Box<_>> = Box::pin(fut);
/// ```
///
/// 如果你有一个已经装箱的值，例如 [`Box<dyn Future>`][Box]，你可以用
/// [`Box::into_pin`] 把这个值就地固定在它当前的内存地址上。
///
/// ```
/// use std::pin::Pin;
/// use std::future::Future;
///
/// async fn add_one(x: u32) -> u32 {
///     x + 1
/// }
///
/// fn boxed_add_one(x: u32) -> Box<dyn Future<Output = u32>> {
///     Box::new(add_one(x))
/// }
///
/// let boxed_fut = boxed_add_one(42);
///
/// // Pin the future inside the existing box
/// let pinned_fut: Pin<Box<_>> = Box::into_pin(boxed_fut);
/// ```
///
/// 其他标准库智能指针类型上也有类似的固定方法，
/// 例如 [`Rc`] 和 [`Arc`]。
///
/// ### <a id="pinning-a-value-on-the-stack-using-pin"></a>用 [`pin!`] 把一个值固定在栈上
///
/// 在有些情况下，把一个值固定在栈上它的位置上是可取的，甚至是必需的（例如，在 `#[no_std]`
/// 上下文中，你无法使用标准库，或者一般地无法使用分配），这个值
/// 没有实现 [`Unpin`]。这样做可以
/// 用 [`pin!`] 宏来完成。更多信息请看它的文档。
///
/// ## <a id="layout-and-abi"></a>布局和 ABI
///
/// 保证 [`Pin<Ptr>`] 和 `Ptr` 有相同的内存布局和 ABI[^noalias]。
///
/// [^noalias]: 这里有一点细微的差别还在决定中，即
/// `Pin<&mut T>` 的别名语义是否应该和 `&mut T` 不同，但截至
/// 目前这是对的。
///
/// [`pin!`]: crate::pin::pin "pin!"
/// [`Future`]: crate::future::Future "Future"
/// [`poll`]: crate::future::Future::poll "Future::poll"
/// [`Future::poll`]: crate::future::Future::poll "Future::poll"
/// [`pin` module]: self "pin module"
/// [`Rc`]: ../../std/rc/struct.Rc.html "Rc"
/// [`Arc`]: ../../std/sync/struct.Arc.html "Arc"
/// [Box]: ../../std/boxed/struct.Box.html "Box"
/// [`Box`]: ../../std/boxed/struct.Box.html "Box"
/// [`Box::pin`]: ../../std/boxed/struct.Box.html#method.pin "Box::pin"
/// [`Box::into_pin`]: ../../std/boxed/struct.Box.html#method.into_pin "Box::into_pin"
/// [subtle-details]: self#subtle-details-and-the-drop-guarantee "pin subtle details"
/// [`unsafe`]: ../../std/keyword.unsafe.html "keyword unsafe"
//
// Note: the `Clone` derive below is sound because either `Ptr: PinSafePointer`
// or the pointee is `Unpin`.
#[stable(feature = "pin", since = "1.33.0")]
#[lang = "pin"]
#[fundamental]
#[repr(transparent)]
#[rustc_pub_transparent]
#[derive(Copy, Clone)]
pub struct Pin<Ptr> {
    pointer: Ptr,
}

// The following implementations aren't derived in order to avoid soundness
// issues. `&self.pointer` should not be accessible to untrusted trait
// implementations.
//
// See <https://internals.rust-lang.org/t/unsoundness-in-pin/11311/73> and the
// `PinSafePointer` trait for more details.

#[stable(feature = "pin_trait_impls", since = "1.41.0")]
impl<Ptr: Deref, Q: Deref> PartialEq<Pin<Q>> for Pin<Ptr>
where
    Ptr::Target: PartialEq<Q::Target>,
{
    fn eq(&self, other: &Pin<Q>) -> bool {
        Ptr::Target::eq(self, other)
    }

    fn ne(&self, other: &Pin<Q>) -> bool {
        Ptr::Target::ne(self, other)
    }
}

#[stable(feature = "pin_trait_impls", since = "1.41.0")]
impl<Ptr: Deref<Target: Eq>> Eq for Pin<Ptr> {}

#[stable(feature = "pin_trait_impls", since = "1.41.0")]
impl<Ptr: Deref, Q: Deref> PartialOrd<Pin<Q>> for Pin<Ptr>
where
    Ptr::Target: PartialOrd<Q::Target>,
{
    fn partial_cmp(&self, other: &Pin<Q>) -> Option<cmp::Ordering> {
        Ptr::Target::partial_cmp(self, other)
    }

    fn lt(&self, other: &Pin<Q>) -> bool {
        Ptr::Target::lt(self, other)
    }

    fn le(&self, other: &Pin<Q>) -> bool {
        Ptr::Target::le(self, other)
    }

    fn gt(&self, other: &Pin<Q>) -> bool {
        Ptr::Target::gt(self, other)
    }

    fn ge(&self, other: &Pin<Q>) -> bool {
        Ptr::Target::ge(self, other)
    }
}

#[stable(feature = "pin_trait_impls", since = "1.41.0")]
impl<Ptr: Deref<Target: Ord>> Ord for Pin<Ptr> {
    fn cmp(&self, other: &Self) -> cmp::Ordering {
        Ptr::Target::cmp(self, other)
    }
}

#[stable(feature = "pin_trait_impls", since = "1.41.0")]
impl<Ptr: Deref<Target: Hash>> Hash for Pin<Ptr> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Ptr::Target::hash(self, state);
    }
}

impl<Ptr: Deref<Target: Unpin>> Pin<Ptr> {
    /// 围绕一个指向某种类型的数据的指针构造一个新的 `Pin<Ptr>`，这个类型
    /// 实现了 [`Unpin`]。
    ///
    /// 和 `Pin::new_unchecked` 不同，这个方法是安全的，因为这个指针
    /// `Ptr` 解引用到一个 [`Unpin`] 类型，这取消了固定保证。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::pin::Pin;
    ///
    /// let mut val: u8 = 5;
    ///
    /// // Since `val` doesn't care about being moved, we can safely create a "facade" `Pin`
    /// // which will allow `val` to participate in `Pin`-bound apis  without checking that
    /// // pinning guarantees are actually upheld.
    /// let mut pinned: Pin<&mut u8> = Pin::new(&mut val);
    /// ```
    #[inline(always)]
    #[rustc_const_stable(feature = "const_pin", since = "1.84.0")]
    #[stable(feature = "pin", since = "1.33.0")]
    pub const fn new(pointer: Ptr) -> Pin<Ptr> {
        // SAFETY: the value pointed to is `Unpin`, and so has no requirements
        // around pinning.
        unsafe { Pin::new_unchecked(pointer) }
    }

    /// 解包这个 `Pin<Ptr>`，返回底层的指针。
    ///
    /// 要安全地执行这个操作，要求这个固定指针
    /// 指向的数据实现 [`Unpin`]，这样我们在解包它时就可以忽略固定不变量。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::pin::Pin;
    ///
    /// let mut val: u8 = 5;
    /// let pinned: Pin<&mut u8> = Pin::new(&mut val);
    ///
    /// // Unwrap the pin to get the underlying mutable reference to the value. We can do
    /// // this because `val` doesn't care about being moved, so the `Pin` was just
    /// // a "facade" anyway.
    /// let r = Pin::into_inner(pinned);
    /// assert_eq!(*r, 5);
    /// ```
    #[inline(always)]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    #[rustc_const_stable(feature = "const_pin", since = "1.84.0")]
    #[stable(feature = "pin_into_inner", since = "1.39.0")]
    pub const fn into_inner(pin: Pin<Ptr>) -> Ptr {
        pin.pointer
    }
}

impl<Ptr: Deref> Pin<Ptr> {
    /// 围绕一个指向某种类型的数据的引用构造一个新的 `Pin<Ptr>`，这个类型
    /// 可能实现也可能不实现 [`Unpin`]。
    ///
    /// 如果 `pointer` 解引用到一个 [`Unpin`] 类型，就应该用 [`Pin::new`] 来
    /// 代替。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个构造函数是不安全的，因为我们无法保证
    /// `pointer` 所指向的数据是固定的。固定一个值的核心含义是做出
    /// 这样的保证：这个值的数据不会被移动，它的存储也不会失效，直到
    /// 它被丢弃。关于固定更详尽的解释，请看 [`pin` 模块文档][`pin` module docs]。
    ///
    /// 如果构造这个 `Pin<Ptr>` 的调用者没有确保 `Ptr`
    /// 所指向的数据是固定的，那就违反了 API 契约，并可能在之后的
    /// （甚至是安全的）操作中导致未定义行为。
    ///
    /// 使用这个方法时，你还对几个 trait 实现做出了
    /// 承诺（如果 `Ptr` 自身有的话）。最重要的是，它们
    /// 不能从它们的 `self` 参数中移出：`Pin::as_mut` 和
    /// `Pin::as_ref` 会调用 `DerefMut::deref_mut` 和 `Deref::deref`，*在
    /// 指针类型 `Ptr` 上*，并期望这些方法维持固定
    /// 不变量。这些要求在
    /// [`PinSafePointer`] trait 上有更详细的说明，`Ptr` 必须遵守
    /// 那个 trait 的安全要求。
    ///
    /// 此外，调用这个方法时你承诺 `Ptr`
    /// 解引用到的引用不会再被移出；特别是，
    /// 必须不可能得到一个 `&mut Ptr::Target`，然后
    /// 从那个引用中移出（例如使用 [`mem::swap`]）。
    ///
    /// 例如，在一个 `&'a mut T` 上调用 `Pin::new_unchecked` 是不安全的，因为
    /// 虽然你能在给定的生命周期 `'a` 内固定它，但你无法控制
    /// 在 `'a` 结束之后它是否还被固定，因此无法维持
    /// “一个值一旦被固定，就保持固定直到它被丢弃”这个保证：
    ///
    /// ```
    /// use std::mem;
    /// use std::pin::Pin;
    ///
    /// fn move_pinned_ref<T>(mut a: T, mut b: T) {
    ///     unsafe {
    ///         let p: Pin<&mut T> = Pin::new_unchecked(&mut a);
    ///         // This should mean the pointee `a` can never move again.
    ///     }
    ///     mem::swap(&mut a, &mut b); // Potential UB down the road ⚠️
    ///     // The address of `a` changed to `b`'s stack slot, so `a` got moved even
    ///     // though we have previously pinned it! We have violated the pinning API contract.
    /// }
    /// ```
    /// 一个值一旦被固定，就必须保持固定直到它被丢弃（除非它的类型实现了
    /// `Unpin`）。由于 `Pin<&mut T>` 并不拥有这个值，丢弃 `Pin` 不会丢弃
    /// 这个值，也不会结束固定契约。所以在丢弃
    /// `Pin<&mut T>` 之后移动这个值仍然违反了 API 契约。
    ///
    /// 类似地，在一个 `Rc<T>` 上调用 `Pin::new_unchecked` 是不安全的，因为可能有
    /// 指向同一块数据的别名，它们不受固定限制的约束：
    /// ```
    /// use std::rc::Rc;
    /// use std::pin::Pin;
    ///
    /// fn move_pinned_rc<T>(mut x: Rc<T>) {
    ///     // This should mean the pointee can never move again.
    ///     let pin = unsafe { Pin::new_unchecked(Rc::clone(&x)) };
    ///     {
    ///         let p: Pin<&T> = pin.as_ref();
    ///         // ...
    ///     }
    ///     drop(pin);
    ///
    ///     let content = Rc::get_mut(&mut x).unwrap(); // Potential UB down the road ⚠️
    ///     // Now, if `x` was the only reference, we have a mutable reference to
    ///     // data that we pinned above, which we could use to move it as we have
    ///     // seen in the previous example. We have violated the pinning API contract.
    /// }
    /// ```
    ///
    /// ## <a id="pinning-of-closure-captures"></a>闭包捕获的固定
    ///
    /// 在闭包中使用 `Pin::new_unchecked` 时需要特别注意：
    /// `Pin::new_unchecked(&mut var)`，其中 `var` 是一个按值（移动）捕获的闭包捕获，
    /// 它隐含地承诺了这个闭包本身是固定的，并且对这个闭包捕获的*所有*
    /// 使用都遵守这个固定。
    /// ```
    /// use std::pin::Pin;
    /// use std::task::Context;
    /// use std::future::Future;
    ///
    /// fn move_pinned_closure(mut x: impl Future, cx: &mut Context<'_>) {
    ///     // Create a closure that moves `x`, and then internally uses it in a pinned way.
    ///     let mut closure = move || unsafe {
    ///         let _ignore = Pin::new_unchecked(&mut x).poll(cx);
    ///     };
    ///     // Call the closure, so the future can assume it has been pinned.
    ///     closure();
    ///     // Move the closure somewhere else. This also moves `x`!
    ///     let mut moved = closure;
    ///     // Calling it again means we polled the future from two different locations,
    ///     // violating the pinning API contract.
    ///     moved(); // Potential UB ⚠️
    /// }
    /// ```
    /// 当把一个闭包传给另一个 API 时，它可能随时移动这个闭包，所以
    /// 只有当 API 明确记录了闭包是固定的，才能对闭包捕获使用 `Pin::new_unchecked`。
    /// 否则就不行。
    ///
    /// 更好的替代方案是避开所有这些麻烦，改为在外层函数中
    /// 进行固定（这里使用 [`pin!`][crate::pin::pin] 宏）：
    /// ```
    /// use std::pin::pin;
    /// use std::task::Context;
    /// use std::future::Future;
    ///
    /// fn move_pinned_closure(mut x: impl Future, cx: &mut Context<'_>) {
    ///     let mut x = pin!(x);
    ///     // Create a closure that captures `x: Pin<&mut _>`, which is safe to move.
    ///     let mut closure = move || {
    ///         let _ignore = x.as_mut().poll(cx);
    ///     };
    ///     // Call the closure, so the future can assume it has been pinned.
    ///     closure();
    ///     // Move the closure somewhere else.
    ///     let mut moved = closure;
    ///     // Calling it again here is fine (except that we might be polling a future that already
    ///     // returned `Poll::Ready`, but that is a separate problem).
    ///     moved();
    /// }
    /// ```
    ///
    /// [`mem::swap`]: crate::mem::swap
    /// [`pin` module docs]: self
    #[lang = "new_unchecked"]
    #[inline(always)]
    #[rustc_const_stable(feature = "const_pin", since = "1.84.0")]
    #[stable(feature = "pin", since = "1.33.0")]
    pub const unsafe fn new_unchecked(pointer: Ptr) -> Pin<Ptr> {
        Pin { pointer }
    }

    /// 得到一个指向这个 [`Pin`] 所指向的固定值的共享引用。
    ///
    /// 这是一个泛型方法，用于从 `&Pin<Pointer<T>>` 得到 `Pin<&T>`。
    /// 它是安全的，因为作为 `Pin::new_unchecked` 契约的一部分，
    /// 被指向的东西在 `Pin<Pointer<T>>` 创建之后不能移动。
    /// `Pointer::Deref` 的“恶意”实现同样
    /// 被 `Pin::new_unchecked` 的契约排除在外。
    #[stable(feature = "pin", since = "1.33.0")]
    #[inline(always)]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    pub const fn as_ref(&self) -> Pin<&Ptr::Target>
    where
        Ptr: [const] Deref,
    {
        // SAFETY: see documentation on this function
        unsafe { Pin::new_unchecked(&*self.pointer) }
    }
}

// These methods being in a `Ptr: DerefMut` impl block concerns semver stability.
// Currently, calling e.g. `.set()` on a `Pin<&T>` sees that `Ptr: DerefMut`
// doesn't hold, and goes to check for a `.set()` method on `T`. But, if the
// `where Ptr: DerefMut` bound is moved to the method, rustc sees the impl block
// as a valid candidate, and doesn't go on to check other candidates when it
// sees that the bound on the method.
impl<Ptr: DerefMut> Pin<Ptr> {
    /// 得到一个指向这个 `Pin<Ptr>` 所指向的固定值的可变引用。
    ///
    /// 这是一个泛型方法，用于从 `&mut Pin<Pointer<T>>` 得到 `Pin<&mut T>`。
    /// 它是安全的，因为作为 `Pin::new_unchecked` 契约的一部分，
    /// 被指向的东西在 `Pin<Pointer<T>>` 创建之后不能移动。
    /// `Pointer::DerefMut` 的“恶意”实现同样
    /// 被 `Pin::new_unchecked` 的契约排除在外。
    ///
    /// 当需要多次调用那些消费
    /// 固定指针的函数时，这个方法很有用。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// use std::pin::Pin;
    ///
    /// # struct Type {}
    /// impl Type {
    ///     fn method(self: Pin<&mut Self>) {
    ///         // do something
    ///     }
    ///
    ///     fn call_method_twice(mut self: Pin<&mut Self>) {
    ///         // `method` consumes `self`, so reborrow the `Pin<&mut Self>` via `as_mut`.
    ///         self.as_mut().method();
    ///         self.as_mut().method();
    ///     }
    /// }
    /// ```
    #[stable(feature = "pin", since = "1.33.0")]
    #[inline(always)]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    pub const fn as_mut(&mut self) -> Pin<&mut Ptr::Target>
    where
        Ptr: [const] DerefMut,
    {
        // SAFETY: see documentation on this function
        unsafe { Pin::new_unchecked(&mut *self.pointer) }
    }

    /// 从这个嵌套的 `Pin` 指针得到一个指向底层固定值的 `Pin<&mut T>`。
    ///
    /// 这是一个泛型方法，用于从 `Pin<&mut Pin<Pointer<T>>>` 得到 `Pin<&mut T>`。它
    /// 是安全的，因为 `Pin<Pointer<T>>` 的存在保证了被指向的东西 `T` 不会
    /// 在将来移动，而这个方法不会让被指向的东西移动。
    /// `Ptr::DerefMut` 的“恶意”实现同样被
    /// `Pin::new_unchecked` 的契约排除在外。
    #[stable(feature = "pin_deref_mut", since = "1.84.0")]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[inline(always)]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    pub const fn as_deref_mut(self: Pin<&mut Self>) -> Pin<&mut Ptr::Target>
    where
        Ptr: [const] DerefMut,
    {
        // SAFETY: What we're asserting here is that going from
        //
        //     Pin<&mut Pin<Ptr>>
        //
        // to
        //
        //     Pin<&mut Ptr::Target>
        //
        // is safe.
        //
        // We need to ensure that two things hold for that to be the case:
        //
        // 1) Once we give out a `Pin<&mut Ptr::Target>`, a `&mut Ptr::Target` will not be given out.
        // 2) By giving out a `Pin<&mut Ptr::Target>`, we do not risk violating
        // `Pin<&mut Pin<Ptr>>`
        //
        // The existence of `Pin<Ptr>` is sufficient to guarantee #1: since we already have a
        // `Pin<Ptr>`, it must already uphold the pinning guarantees, which must mean that
        // `Pin<&mut Ptr::Target>` does as well, since `Pin::as_mut` is safe. We do not have to rely
        // on the fact that `Ptr` is _also_ pinned.
        //
        // For #2, we need to ensure that code given a `Pin<&mut Ptr::Target>` cannot cause the
        // `Pin<Ptr>` to move? That is not possible, since `Pin<&mut Ptr::Target>` no longer retains
        // any access to the `Ptr` itself, much less the `Pin<Ptr>`.
        unsafe { self.get_unchecked_mut() }.as_mut()
    }

    /// 把一个新值赋给 `Pin<Ptr>` 所指向的内存位置。
    ///
    /// 这会覆盖已固定的数据，但这是没问题的：原来固定值的析构函数会
    /// 在被覆盖之前运行，而新值也是一个相同类型的有效值，所以
    /// 没有违反任何固定不变量。关于这如何维持固定不变量，请看 [`pin` 模块文档][subtle-details]
    /// 了解更多信息。
    ///
    /// # <a id="example"></a>示例
    ///
    /// ```
    /// use std::pin::Pin;
    ///
    /// let mut val: u8 = 5;
    /// let mut pinned: Pin<&mut u8> = Pin::new(&mut val);
    /// println!("{}", pinned); // 5
    /// pinned.set(10);
    /// println!("{}", pinned); // 10
    /// ```
    ///
    /// [subtle-details]: self#subtle-details-and-the-drop-guarantee
    #[stable(feature = "pin", since = "1.33.0")]
    #[inline(always)]
    pub fn set(&mut self, value: Ptr::Target)
    where
        Ptr::Target: Sized,
    {
        *(self.pointer) = value;
    }
}

impl<Ptr: Deref> Pin<Ptr> {
    /// 解包这个 `Pin<Ptr>`，返回底层的 `Ptr`。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数是不安全的。你必须保证在你调用这个函数之后，会继续
    /// 把指针 `Ptr` 当作固定的来对待，这样
    /// 才能维持 `Pin` 类型的不变量。如果使用得到的
    /// `Ptr` 的代码没有继续维持固定不变量，那
    /// 就违反了 API 契约，并可能在之后的（安全的）操作中导致未定义
    /// 行为。
    ///
    /// 注意，你必须能够保证 `Ptr` 所指向的数据
    /// 会一直被当作固定的来对待，直到它的 `drop` 处理完成为止！
    ///
    /// *更多信息请看 [`pin` 模块文档][self]*
    ///
    /// 如果底层数据是 [`Unpin`] 的，就应该用 [`Pin::into_inner`] 来
    /// 代替。
    #[inline(always)]
    #[rustc_allow_const_fn_unstable(const_precise_live_drops)]
    #[rustc_const_stable(feature = "const_pin", since = "1.84.0")]
    #[stable(feature = "pin_into_inner", since = "1.39.0")]
    pub const unsafe fn into_inner_unchecked(pin: Pin<Ptr>) -> Ptr {
        pin.pointer
    }
}

impl<'a, T: ?Sized> Pin<&'a T> {
    /// 通过映射内部的值来构造一个新的 pin。
    ///
    /// 例如，如果你想得到指向某个东西的一个字段的 `Pin`，
    /// 可以用这个方法在一行代码中访问那个字段。
    /// 不过，这些“固定投影”有几个坑；
    /// 关于这个主题的更多细节，请看 [`pin` 模块][`pin` module] 的文档。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数是不安全的。你必须保证你返回的数据
    /// 在参数值不移动时不移动（例如，
    /// 因为它是那个值的字段之一），并且保证你没有
    /// 从传给内部函数的参数中移出数据。
    ///
    /// [`pin` module]: self#projections-and-structural-pinning
    #[stable(feature = "pin", since = "1.33.0")]
    pub unsafe fn map_unchecked<U, F>(self, func: F) -> Pin<&'a U>
    where
        U: ?Sized,
        F: FnOnce(&T) -> &U,
    {
        let pointer = self.pointer;
        let new_pointer = func(pointer);

        // SAFETY: the safety contract for `new_unchecked` must be
        // upheld by the caller.
        unsafe { Pin::new_unchecked(new_pointer) }
    }

    /// 从一个 pin 中得到一个共享引用。
    ///
    /// 这是安全的，因为不可能从一个共享引用中移出。
    /// 这里看起来可能有一个和内部可变性有关的问题：事实上，
    /// *确实*可以把一个 `T` 从 `&RefCell<T>` 中移出来。不过，
    /// 只要不同时存在一个 `Pin<&T>` 指向
    /// `RefCell` 内部的 `T`，这就不是问题，并且 `RefCell<T>` 不让你得到
    /// 一个指向其内容的 `Pin<&T>` 指针。更多细节请看关于[“固定投影”]["pinning projections"]
    /// 的讨论。
    ///
    /// 注意：`Pin` 也实现了指向目标的 `Deref`，可以用它
    /// 来访问内部的值。不过，`Deref` 只提供一个
    /// 生命周期和 `Pin` 的借用一样长的引用，而不是
    /// `Pin` 中包含的引用的生命周期。这个方法允许把这个 `Pin` 转换成一个引用，
    /// 它的生命周期和它包装的引用相同。
    ///
    /// ["pinning projections"]: self#projections-and-structural-pinning
    #[inline(always)]
    #[must_use]
    #[rustc_const_stable(feature = "const_pin", since = "1.84.0")]
    #[stable(feature = "pin", since = "1.33.0")]
    pub const fn get_ref(self) -> &'a T {
        self.pointer
    }
}

impl<'a, T: ?Sized> Pin<&'a mut T> {
    /// 把这个 `Pin<&mut T>` 转换为一个生命周期相同的 `Pin<&T>`。
    #[inline(always)]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[rustc_const_stable(feature = "const_pin", since = "1.84.0")]
    #[stable(feature = "pin", since = "1.33.0")]
    pub const fn into_ref(self) -> Pin<&'a T> {
        Pin { pointer: self.pointer }
    }

    /// 得到一个指向这个 `Pin` 内部数据的可变引用。
    ///
    /// 这要求这个 `Pin` 内部的数据是 `Unpin` 的。
    ///
    /// 注意：`Pin` 也实现了指向数据的 `DerefMut`，可以用它
    /// 来访问内部的值。不过，`DerefMut` 只提供一个
    /// 生命周期和 `Pin` 的借用一样长的引用，而不是
    /// `Pin` 本身的生命周期。这个方法允许把这个 `Pin` 转换成一个
    /// 和原来的 `Pin` 生命周期相同的引用。
    #[inline(always)]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "pin", since = "1.33.0")]
    #[rustc_const_stable(feature = "const_pin", since = "1.84.0")]
    pub const fn get_mut(self) -> &'a mut T
    where
        T: Unpin,
    {
        self.pointer
    }

    /// 得到一个指向这个 `Pin` 内部数据的可变引用。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数是不安全的。你必须保证永远不会把
    /// 数据从你调用这个函数时得到的可变引用中
    /// 移出，这样才能维持 `Pin` 类型的不变量。
    ///
    /// 如果底层数据是 `Unpin` 的，就应该用 `Pin::get_mut` 来
    /// 代替。
    #[inline(always)]
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "pin", since = "1.33.0")]
    #[rustc_const_stable(feature = "const_pin", since = "1.84.0")]
    pub const unsafe fn get_unchecked_mut(self) -> &'a mut T {
        self.pointer
    }

    /// 通过映射内部的值来构造一个新的 pin。
    ///
    /// 例如，如果你想得到指向某个东西的一个字段的 `Pin`，
    /// 可以用这个方法在一行代码中访问那个字段。
    /// 不过，这些“固定投影”有几个坑；
    /// 关于这个主题的更多细节，请看 [`pin` 模块][`pin` module] 的文档。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数是不安全的。你必须保证你返回的数据
    /// 在参数值不移动时不移动（例如，
    /// 因为它是那个值的字段之一），并且保证你没有
    /// 从传给内部函数的参数中移出数据。
    ///
    /// [`pin` module]: self#projections-and-structural-pinning
    #[must_use = "`self` will be dropped if the result is not used"]
    #[stable(feature = "pin", since = "1.33.0")]
    pub unsafe fn map_unchecked_mut<U, F>(self, func: F) -> Pin<&'a mut U>
    where
        U: ?Sized,
        F: FnOnce(&mut T) -> &mut U,
    {
        // SAFETY: the caller is responsible for not moving the
        // value out of this reference.
        let pointer = unsafe { Pin::get_unchecked_mut(self) };
        let new_pointer = func(pointer);
        // SAFETY: as the value of `this` is guaranteed to not have
        // been moved out, this call to `new_unchecked` is safe.
        unsafe { Pin::new_unchecked(new_pointer) }
    }
}

impl<T: ?Sized> Pin<&'static T> {
    /// 从一个 `&'static` 引用得到一个固定引用。
    ///
    /// 这是安全的，因为 `T` 以 `'static` 生命周期被不可变地借用，而
    /// 它永远不会结束。
    #[stable(feature = "pin_static_ref", since = "1.61.0")]
    #[rustc_const_stable(feature = "const_pin", since = "1.84.0")]
    pub const fn static_ref(r: &'static T) -> Pin<&'static T> {
        // SAFETY: The 'static borrow guarantees the data will not be
        // moved/invalidated until it gets dropped (which is never).
        unsafe { Pin::new_unchecked(r) }
    }
}

impl<T: ?Sized> Pin<&'static mut T> {
    /// 从一个静态可变引用得到一个固定可变引用。
    ///
    /// 这是安全的，因为 `T` 以 `'static` 生命周期被借用，而
    /// 它永远不会结束。
    #[stable(feature = "pin_static_ref", since = "1.61.0")]
    #[rustc_const_stable(feature = "const_pin", since = "1.84.0")]
    pub const fn static_mut(r: &'static mut T) -> Pin<&'static mut T> {
        // SAFETY: The 'static borrow guarantees the data will not be
        // moved/invalidated until it gets dropped (which is never).
        unsafe { Pin::new_unchecked(r) }
    }
}

#[stable(feature = "pin", since = "1.33.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
const impl<Ptr: [const] Deref> Deref for Pin<Ptr> {
    type Target = Ptr::Target;
    fn deref(&self) -> &Ptr::Target {
        Pin::get_ref(Pin::as_ref(self))
    }
}

mod helper {
    /// 一个辅助模块，防止下游 crate 为 `Pin` 实现 `DerefMut`。
    ///
    /// `Pin` 类型实现了不安全的 trait `PinSafePointer`，它本质上要求
    /// 这个类型没有恶意的 `Deref` 或 `DerefMut` 实现。不过，如果没有这个
    /// 辅助模块，下游 crate 就能写 `impl DerefMut for Pin<LocalType>`，只要
    /// 它不和标准库提供的实现重叠。这是因为 `Pin` 是
    /// `#[fundamental]` 的，所以标准库承诺永远不会为 `Pin` 实现它今天没有
    /// 实现的 trait。
    ///
    /// 不过，这是有问题的。下游 crate 可以为下面的东西实现 `DerefMut`：
    /// `Pin<&LocalType>`，而且可以是恶意地实现。为了防止这一点，
    /// `Pin` 的实现委托给了这个辅助模块。由于 `helper::Pin` 不是 `#[fundamental]` 的，
    /// 孤儿规则假定标准库将来可能为 `helper::Pin<&_>` 实现 `helper::DerefMut`。
    /// 因此，下游 crate 不能再为
    /// `Pin<&_>` 提供 `DerefMut` 的实现，因为它可能和一个 trait 实现重叠，而根据
    /// 孤儿规则，标准库可以在将来的版本中不破坏兼容性地引入这个实现。
    ///
    /// 这修复的问题见 <https://github.com/rust-lang/rust/issues/85099>。
    #[repr(transparent)]
    #[unstable(feature = "pin_derefmut_internals", issue = "none")]
    #[allow(missing_debug_implementations)]
    pub struct PinHelper<Ptr> {
        pointer: Ptr,
    }

    #[unstable(feature = "pin_derefmut_internals", issue = "none")]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    #[rustc_diagnostic_item = "PinDerefMutHelper"]
    pub const trait PinDerefMutHelper {
        type Target: ?Sized;
        fn deref_mut(&mut self) -> &mut Self::Target;
    }

    #[unstable(feature = "pin_derefmut_internals", issue = "none")]
    #[rustc_const_unstable(feature = "const_convert", issue = "143773")]
    const impl<Ptr: [const] super::DerefMut> PinDerefMutHelper for PinHelper<Ptr>
    where
        Ptr::Target: crate::marker::Unpin,
    {
        type Target = Ptr::Target;

        #[inline(always)]
        fn deref_mut(&mut self) -> &mut Ptr::Target {
            &mut self.pointer
        }
    }
}

#[stable(feature = "pin", since = "1.33.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
#[cfg(not(doc))]
const impl<Ptr> DerefMut for Pin<Ptr>
where
    Ptr: [const] Deref,
    helper::PinHelper<Ptr>: [const] helper::PinDerefMutHelper<Target = Self::Target>,
{
    #[inline]
    fn deref_mut(&mut self) -> &mut Ptr::Target {
        // SAFETY: Pin and PinHelper have the same layout, so this is equivalent to
        // `&mut self.pointer` which is safe because `Target: Unpin`.
        helper::PinDerefMutHelper::deref_mut(unsafe {
            &mut *(self as *mut Pin<Ptr> as *mut helper::PinHelper<Ptr>)
        })
    }
}

/// `Target` 类型被限制为 `Unpin` 类型，因为获得一个指向
/// 已固定的值的可变引用是不安全的。
///
/// 出于健全性的原因，为 `Pin<T>` 实现 `DerefMut` 会被拒绝，即使 `T` 是
/// 这个 impl 块没有覆盖的本地类型。（由于 `Pin` 是 [fundamental] 的，这样的实现
/// 通常是可能的。）
///
/// [fundamental]: ../../reference/items/implementations.html#r-items.impl.trait.fundamental
#[stable(feature = "pin", since = "1.33.0")]
#[rustc_const_unstable(feature = "const_convert", issue = "143773")]
#[cfg(doc)]
const impl<Ptr> DerefMut for Pin<Ptr>
where
    Ptr: [const] DerefMut,
    <Ptr as Deref>::Target: Unpin,
{
    fn deref_mut(&mut self) -> &mut Ptr::Target {
        Pin::get_mut(Pin::as_mut(self))
    }
}

#[unstable(feature = "deref_pure_trait", issue = "87121")]
unsafe impl<Ptr: DerefPure> DerefPure for Pin<Ptr> {}

#[unstable(feature = "legacy_receiver_trait", issue = "none")]
impl<Ptr: LegacyReceiver> LegacyReceiver for Pin<Ptr> {}

// The following implementations allow untrusted trait implementations to access
// `&self.pointer`, which is only sound because these traits are mentioned in
// the safety requirements of `PinSafePointer`.

#[stable(feature = "pin", since = "1.33.0")]
impl<Ptr: fmt::Debug> fmt::Debug for Pin<Ptr> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.pointer, f)
    }
}

#[stable(feature = "pin", since = "1.33.0")]
impl<Ptr: fmt::Display> fmt::Display for Pin<Ptr> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.pointer, f)
    }
}

#[stable(feature = "pin", since = "1.33.0")]
impl<Ptr: fmt::Pointer> fmt::Pointer for Pin<Ptr> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Pointer::fmt(&self.pointer, f)
    }
}

// Note: this means that any impl of `CoerceUnsized` that allows coercing from
// a type that impls `Deref<Target=impl !Unpin>` to a type that impls
// `Deref<Target=Unpin>` is unsound. Any such impl would probably be unsound
// for other reasons, though, so we just need to take care not to allow such
// impls to land in std.
#[stable(feature = "pin", since = "1.33.0")]
impl<Ptr, U> CoerceUnsized<Pin<U>> for Pin<Ptr>
where
    Ptr: CoerceUnsized<U> + PinSafePointer,
    U: PinSafePointer,
{
}

#[stable(feature = "pin", since = "1.33.0")]
impl<Ptr, U> DispatchFromDyn<Pin<U>> for Pin<Ptr>
where
    Ptr: DispatchFromDyn<U> + PinSafePointer,
    U: PinSafePointer,
{
}

#[unstable(feature = "pin_coerce_unsized_trait", issue = "150112")]
/// 一个 trait，表明这是一个和
/// [`Pin`] 结合时不会行为不当的指针。
///
/// 注意，出于向后兼容的原因，可以创建一个
/// 没有实现这个 trait 的指针类型 `P` 的 [`Pin<P>`]。不过，
/// 只有当 `<P as Deref>::Target` 实现 `Unpin` 时，这样做才是安全的，
/// 这意味着固定没有任何效果。
///
/// # <a id="safety"></a>安全要求
///
/// 实现这个 trait 的类型不能对
/// [`Pin`] 用到的任何安全 trait 提供“恶意的”实现。
///
/// ## <a id="the-pointer-must-always-reference-the-same-object"></a>指针必须始终引用同一个对象
///
/// 在同一个 `Pin<P>` 实例上调用 [`deref`]/[`deref_mut`] 必须
/// 始终引用同一个对象。也就是说，这些方法返回的地址
/// 不能改变。即使指针类型被移动了，这也适用。
///
/// 这些强制转换也必须不改变底层的基本类型。这里，
/// trait 对象的基本类型是虚表所对应的类型。
/// 切片的基本类型是元素类型相同、长度为
/// 元数据中指定长度的数组。有大小的类型的基本类型就是
/// 这个类型本身。
///
/// 例如，在对一个固定的指针进行无大小化强制转换之后，`deref_mut` 不能
/// 返回一个包装它转换前所引用的值的 `#[repr(transparent)]` 包装器，
/// 即使地址没有变。
///
/// ## <a id="the-pointer-must-not-move-its-pointee"></a>指针不能移动它指向的东西
///
/// [`deref_mut`] 方法和指针类型的析构函数是用
/// `&mut self` 接收者调用的，但它们的行为必须就像接收者是 `self: Pin<&mut
/// Self>` 一样。也就是说，它们不能从底层的值中移动出去。
///
/// 例如，`deref_mut` 不能对内部的值调用 `swap`。
///
/// ## <a id="shared-access-to-the-pointer"></a>对指针的共享访问
///
/// 如果这个指针类型用 `&P` 引用作为这个值没有被
/// 固定的证据，那么它不能把传给 [`Clone`] 或格式化 trait 的 `&self` 参数
/// （[`fmt::Debug`]、[`fmt::Display`]、[`fmt::Pointer`]）
/// 当作这样的证据。
///
/// 例如，给定一个 `Pin<Arc<T>>`，没有办法得到一个 `&Arc<T>`
/// （注意 `Deref` 只给出一个 `&T`）。因此，[`Arc`] 类型可以
/// 假定一个 `&Arc<T>` 值只可能在 `T` 没有被固定时存在，
/// 这证明了 [`Arc::get_mut`] 方法的健全性。
///
/// ## <a id="cloning-pinned-pointers"></a>克隆固定的指针
///
/// 当一个 [`Pin<P>`] 被克隆时，`clone` 返回的 `P` 指针值
/// 会被传给 [`Pin::new_unchecked`]。[`Clone`] 的实现必须
/// 返回一个让这样做是健全的值。
///
/// 例如，当一个 `Pin<&T>` 被克隆时，得到的 `&T` 指向
/// 同一个值。这个值已知是固定的，因为存在一个指向它的 `Pin<&T>`，
/// 所以把 `clone` 返回的 `&T` 包进 `Pin` 是安全的。
///
/// [`deref`]: Deref::deref
/// [`deref_mut`]: DerefMut::deref_mut
/// [`clone`]: Clone::clone
/// [`Arc`]: ../../std/sync/struct.Arc.html "Arc"
/// [`Arc::get_mut`]: ../../std/sync/struct.Arc.html#method.get_mut "Arc::get_mut"
pub unsafe trait PinSafePointer: Deref + Sized {}

// A pointer can only be pin safe if it does not implement certain safe traits
// maliciously. Since `&T` is fundamental, downstream crates may be able to
// implement those traits for `&LocalType`, so we must carefully check that
// this is not a problem for each trait.
//
// The `&T` type always implements [`Deref`] and [`Clone`], so despite being
// fundamental, downstream crates cannot implement these traits for
// `&LocalType`.
//
// The `&T` type has a negative blanket implementations for [`DerefMut`], so
// downstream crates cannot implement `DerefMut` for `&LocalType`.
//
// Conversely, downstream crates are able to implement `Debug` and `Display` for
// `&LocalType` as long as `LocalType` does not implement said trait. However,
// the existence of an `&&T` cannot be treated as evidence that the `T` is not
// pinned, so this is not problematic.
#[stable(feature = "pin", since = "1.33.0")]
unsafe impl<'a, T: ?Sized> PinSafePointer for &'a T {}

// A pointer can only be pin safe if it does not implement certain safe traits
// maliciously. Since `&mut T` is fundamental, downstream crates may be able to
// implement those traits for `&mut LocalType`, so we must carefully check that
// this is not a problem for each trait.
//
// The `&mut T` type always implements [`Deref`] and [`DerefMut`], so despite
// being fundamental, downstream crates cannot implement these traits for `&mut
// LocalType`.
//
// The `&mut T` type has a negative blanket implementations for [`Clone`], so
// downstream crates cannot implement `Clone` for `&mut LocalType`.
//
// Conversely, downstream crates are able to implement `Debug` and `Display`
// for `&mut LocalType` as long as `LocalType` does not implement said trait.
// However, the existence of an `&&mut T` cannot be treated as evidence that the
// `T` is not pinned, so this is not problematic.
#[stable(feature = "pin", since = "1.33.0")]
unsafe impl<'a, T: ?Sized> PinSafePointer for &'a mut T {}

// A pointer can only be pin safe if it does not implement certain safe traits
// maliciously. `Pin` implements these traits by forwarding to `P`, which also
// asserts that these implementations are not malicious, so the implementations
// provided by `core` are ok. However, since `Pin<T>` is fundamental,
// downstream crates may be able to implement those traits for `Pin<LocalType>`
// directly, so we must carefully check that if a downstream crate can
// implement these traits for `Pin<LocalType>`, then this does not lead to any
// problems for the `Pin<Pin<LocalType>>` type.
//
// The `Pin<P>` type only implements `Deref` when `P: Deref`, so downstream
// crates can implement `Deref` for `Pin<LocalType>` in cases where `LocalType:
// !Deref`. However, as `Deref` is a super-trait for `PinSafePointer`, we do
// not assert that `Pin<P>` is pin safe in that scenario.
//
// The `Pin<P>` type only implements `DerefMut` when `P: DerefMut` and
// `P::Target: Unpin`, so normally downstream crates would be able to provide
// an implementation of `DerefMut` for `Pin<LocalType>` when `LocalType` does
// not satisfy those conditions. However, a special hack is used to prevent
// such downstream implementations, so this is not a problem. See
// [#145608](https://github.com/rust-lang/rust/pull/145608) for details.
//
// Conversely, downstream crates are able to implement `Clone`, `Debug` and
// `Display` for `Pin<LocalType>` as long as `LocalType` does not implement
// said trait. However, the existence of an `&Pin<P>` cannot be treated as
// evidence that the value is not pinned, so this is not problematic.
//
// Furthermore, in the case of `Clone`, cloning a `Pin<Pin<P>>` will utilize
// `Pin::new_unchecked` to convert from `Pin<P>` to `Pin<Pin<P>>`. However,
// given that the implementation of `Clone` returned a `Pin<P>`, we know that
// the target value is pinned, so this conversion is okay even if `Clone` was
// implemented for `Pin<P>` by a downstream crate.
#[stable(feature = "pin", since = "1.33.0")]
unsafe impl<P: PinSafePointer> PinSafePointer for Pin<P> {}

/// 通过就地固定一个 `value: T`，构造一个 <code>[Pin]<[&mut] T></code>。
///
/// 和 [`Box::pin`] 不同，这不会创建新的堆分配。不过，如下面
/// 所解释的，这个元素仍然可能最终在堆上。
///
/// 这个宏执行的局部固定通常被称为“栈”固定。
/// 在 `async` 上下文之外，局部变量确实存储在栈上。但在
/// `async` 函数或块中，任何跨越 `.await` 点的局部变量
/// 都是 `Future` 捕获的状态的一部分，会使用
/// 它们的存储。那个存储可以在堆上，也可以在栈上。因此，
/// 局部固定是一个更准确的说法。
///
/// 如果给定值的类型没有实现 [`Unpin`]，那么这个宏
/// 会以一种阻止移动的方式把这个值固定在内存中。另一方面，
/// 如果这个类型确实实现了 [`Unpin`]，<code>[Pin]<[&mut] T></code> 的行为
/// 就像 <code>[&mut] T</code> 一样，像
/// [`mem::replace()`][crate::mem::replace] 或 [`mem::take()`](crate::mem::take) 这样的操作
/// 会允许移动这个值。
/// 细节请看[`pin` 模块的 `Unpin` 一节][self#unpin]。
///
/// ## <a id="examples"></a>示例
///
/// ### <a id="basic-usage"></a>基本用法
///
/// ```rust
/// # use core::marker::PhantomPinned as Foo;
/// use core::pin::{pin, Pin};
///
/// fn stuff(foo: Pin<&mut Foo>) {
///     // …
///     # let _ = foo;
/// }
///
/// let pinned_foo = pin!(Foo { /* … */ });
/// stuff(pinned_foo);
/// // or, directly:
/// stuff(pin!(Foo { /* … */ }));
/// ```
///
/// ### <a id="manually-polling-a-future-without-unpin-bounds"></a>手动轮询一个 `Future`（没有 `Unpin` 约束）
///
/// ```rust
/// use std::{
///     future::Future,
///     pin::pin,
///     task::{Context, Poll},
///     thread,
/// };
/// # use std::{sync::Arc, task::Wake, thread::Thread};
///
/// # /// A waker that wakes up the current thread when called.
/// # struct ThreadWaker(Thread);
/// #
/// # impl Wake for ThreadWaker {
/// #     fn wake(self: Arc<Self>) {
/// #         self.0.unpark();
/// #     }
/// # }
/// #
/// /// Runs a future to completion.
/// fn block_on<Fut: Future>(fut: Fut) -> Fut::Output {
///     let waker_that_unparks_thread = // …
///         # Arc::new(ThreadWaker(thread::current())).into();
///     let mut cx = Context::from_waker(&waker_that_unparks_thread);
///     // Pin the future so it can be polled.
///     let mut pinned_fut = pin!(fut);
///     loop {
///         match pinned_fut.as_mut().poll(&mut cx) {
///             Poll::Pending => thread::park(),
///             Poll::Ready(res) => return res,
///         }
///     }
/// }
/// #
/// # assert_eq!(42, block_on(async { 42 }));
/// ```
///
/// ### <a id="with-coroutines"></a>和 `Coroutine` 一起使用
///
/// ```rust
/// #![feature(coroutines)]
/// #![feature(coroutine_trait)]
/// use core::{
///     ops::{Coroutine, CoroutineState},
///     pin::pin,
/// };
///
/// fn coroutine_fn() -> impl Coroutine<Yield = usize, Return = ()> /* not Unpin */ {
///  // Allow coroutine to be self-referential (not `Unpin`)
///  // vvvvvv        so that locals can cross yield points.
///     #[coroutine] static || {
///         let foo = String::from("foo");
///         let foo_ref = &foo; // ------+
///         yield 0;                  // | <- crosses yield point!
///         println!("{foo_ref}"); // <--+
///         yield foo.len();
///     }
/// }
///
/// fn main() {
///     let mut coroutine = pin!(coroutine_fn());
///     match coroutine.as_mut().resume(()) {
///         CoroutineState::Yielded(0) => {},
///         _ => unreachable!(),
///     }
///     match coroutine.as_mut().resume(()) {
///         CoroutineState::Yielded(3) => {},
///         _ => unreachable!(),
///     }
///     match coroutine.resume(()) {
///         CoroutineState::Yielded(_) => unreachable!(),
///         CoroutineState::Complete(()) => {},
///     }
/// }
/// ```
///
/// ## <a id="remarks"></a>备注
///
/// 正是因为值被固定到了局部存储，得到的 <code>[Pin]<[&mut] T></code>
/// 引用最终借用了和那个块绑定的局部变量：它不能逃出那个块。
///
/// 例如，下面的代码编译不过：
///
/// ```rust,compile_fail
/// use core::pin::{pin, Pin};
/// # use core::{marker::PhantomPinned as Foo, mem::drop as stuff};
///
/// let x: Pin<&mut Foo> = {
///     let x: Pin<&mut Foo> = pin!(Foo { /* … */ });
///     x
/// }; // <- Foo is dropped
/// stuff(x); // Error: use of dropped value
/// ```
///
/// <details><summary>错误信息</summary>
///
/// ```console
/// error[E0716]: temporary value dropped while borrowed
///   --> src/main.rs:9:28
///    |
/// 8  | let x: Pin<&mut Foo> = {
///    |     - borrow later stored here
/// 9  |     let x: Pin<&mut Foo> = pin!(Foo { /* … */ });
///    |                            ^^^^^^^^^^^^^^^^^^^^^ creates a temporary value which is freed while still in use
/// 10 |     x
/// 11 | }; // <- Foo is dropped
///    | - temporary value is freed at the end of this statement
///    |
///    = note: consider using a `let` binding to create a longer lived value
/// ```
///
/// </details>
///
/// 这使得 [`pin!`] **不适合在打算*返回*值的时候固定它们**。相反，
/// 这个值应该以*未固定*的状态被传递，直到要消费它的地方，
/// 在那里用 [`pin!`] 就地固定这个值才有用，甚至才合理。
///
/// 如果你确实需要返回一个已固定的值，请考虑改用 [`Box::pin`]。
///
/// 另一方面，用 [`pin!`] 进行局部固定很可能比
/// 用 [`Box::pin`] 固定到一次新的堆分配中更便宜。而且，由于
/// 不需要分配器，[`pin!`] 是主要的非 `unsafe` 的、兼容 `#![no_std]` 的 [`Pin`]
/// 构造方法。
///
/// [`Box::pin`]: ../../std/boxed/struct.Box.html#method.pin
#[stable(feature = "pin_macro", since = "1.68.0")]
#[rustc_macro_transparency = "semiopaque"]
#[allow_internal_unstable(pin_macro_internals, super_let)]
#[rustc_diagnostic_item = "pin_macro"]
// `super` gets removed by rustfmt
#[rustfmt::skip]
#[diagnostic::opaque]
pub macro pin($value:expr $(,)?) {
    {
        super let mut pinned: $crate::pin::PinMacroHelper<_> = $crate::pin::PinMacroHelper { value: $value };

        // SAFETY: The value is pinned: it is the local above which cannot be named outside this macro.
        //
        // In order to make sure that the above local is passed to the below function call
        // without any coercions in between, we wrap the user-provided value in the
        // `PinMacroHelper` type, which we know doesn't implement `DerefMut`. Without such
        // a wrapper, a user might cause a deref coercion on `&mut pinned`, causing the
        // `Pin::new_unchecked` call to pin the wrong thing, which is unsound.
        // See <https://github.com/rust-lang/rust/issues/153438>.
        //
        // To verify that there are no problematic coercions in the below line, we enumerate
        // the list of all possible kinds of coercions that currently exist in the language,
        // and verify that they can't be used to coerce a `&mut PinMacroHelper<T>` into a
        // `&mut PinMacroHelper<U>` (as enforced by the above type annotation on `pinned`,
        // and the type signature of `pin_new_unchecked_in_helper`), where `T` and `U` are
        // different types:
        //
        // * Subtype coercions: `&mut` is invariant over the type being referenced, so subtype
        //   coercion can only change the lifetime of the `&mut` reference itself, which poses
        //   no problems.
        // * Coercions that change the kind of references/pointers: We have the following kinds
        //   of coercions, none of which can produce a `&mut`: `&mut`-to-`&`, `*mut`-to-`*const`,
        //   `&`-to-`*const`, `&mut`-to-`*mut`.
        // * Deref coercions: Does not apply here, since `PinMacroHelper` does not implement
        //   `Deref` or `DerefMut`. And since `PinMacroHelper` is not a fundamental type, users
        //   cannot add any such implementations to the type.
        // * Unsize coercions: Does not apply here, since unsize coercions can only produce a
        //   reference/pointer to an unsized type, and `PinMacroHelper` is always `Sized`.
        // * Coercions from function items or non-capturing closures to function pointers:
        //   Does not apply here. `&mut _` is not a function item or closure.
        // * Never-to-any coercions: If this coercion applies, then we're in unreachable code,
        //   so whatever we do can't possibly cause unsoundness.
        //
        // Furthermore, if we ever add more kinds of coercions to the language, it seems
        // extremely unlikely that user code would be allowed to define new coercions
        // on a stdlib-defined type such as `PinMacroHelper`.
        //
        // I have not verified whether it is possible to cause a coercion in the `let`
        // statement above, before assigning to the `pinned` variable. However, even if
        // such a coercion were possible, it would not affect the soundness of the macro,
        // since the soundness argument only relies on the type of `pinned` being
        // `PinMacroHelper<_>`, which is enforced by the type annotation.
        unsafe { $crate::pin::pin_new_unchecked_in_helper(&mut pinned) }
    }
}

/// `pin!` 的辅助函数，用来强制它的类型签名。
/// 见 <https://github.com/rust-lang/rust/issues/153438>。
#[unstable(feature = "pin_macro_internals", issue = "none")]
#[doc(hidden)]
#[expect(missing_debug_implementations, reason = "this type is only used by the `pin!` macro")]
#[rustc_diagnostic_item = "PinMacroHelper"]
pub struct PinMacroHelper<T> {
    pub value: T,
}

/// `pin!` 的辅助函数，用来强制它的类型签名。
/// 见 <https://github.com/rust-lang/rust/issues/153438>。
///
/// # <a id="safety"></a>安全要求
/// 调用这个函数的安全要求和调用
/// `Pin::new_unchecked`（在 `&mut pinned.value` 上）相同
#[unstable(feature = "pin_macro_internals", issue = "none")]
#[doc(hidden)]
#[inline]
pub const unsafe fn pin_new_unchecked_in_helper<'a, T>(
    pinned: &'a mut PinMacroHelper<T>,
) -> Pin<&'a mut T> {
    // SAFETY: Ensured by the caller.
    unsafe { Pin::new_unchecked(&mut pinned.value) }
}
