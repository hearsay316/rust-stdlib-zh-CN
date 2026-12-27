//! 不使用 `pthread_rwlock_t` 的高效读写锁。
//!
//! `pthread` 库提供的读写锁有不少问题，使得它
//! 对 `std` 来说并不是一个理想的选择：
//!
//! * 它不能被移动，所以需要把它分配出来（而且要延迟分配，为的是让构造函数成为 `const`）。
//! * `pthread` 是一个外部库，这意味着获取一把没有竞争的锁的快速路径
//! 无法被内联。
//! * 有些平台（至少 2.25 之前的 glibc）的实现有 bug，如果没有妥善防范，
//! 很容易让安全的 Rust 代码出现未定义行为。
//! * 在有些平台上（比如 macOS），这把锁非常慢。
//!
//! 因此，我们自己实现了 [`RwLock`]！想得简单的话，人们可能会选自旋锁，但
//! 在锁有竞争的时候，自旋锁可能相当[有问题][problematic]。
//!
//! 相反，这个 [`RwLock`] 的实现策略照搬了 Windows 的 [SRWLOCK] 和
//! [usync] 库的实现。
//!
//! 快速路径仍然使用自旋，但自旋是有上限的：自旋失败之后，线程会
//! 以无锁的方式把一个信息结构（[`Node`]，里面含有一个 [`Thread`] 句柄）加入一个
//! 和这把锁关联的等待者队列。锁的持有者在释放锁时会扫描
//! 整个队列，并适当地唤醒线程，被唤醒的线程随后会
//! 自己尝试获取这把锁。
//!
//! 这样得到的 [`RwLock`]：
//!
//! * 是自适应的，因为它会先自旋，然后才去做重量级的 park 操作
//! * 不需要分配内存，除了每个线程都有的 [`Thread`] 句柄之外；这个句柄在使用
//! 由 `std` 创建的线程时，反正都会被分配
//! * 偏向写者，尽管有些读者仍可能钻空子
//! * 不公平的，这减少了上下文切换，从而大幅提升了性能
//!
//! 而且在大多数情况下也相当快。
//!
//! [problematic]: https://matklad.github.io/2020/01/02/spinlocks-considered-harmful.html
//! [SRWLOCK]: https://learn.microsoft.com/en-us/windows/win32/sync/slim-reader-writer--srw--locks
//! [usync]: https://crates.io/crates/usync
//!
//! # <a id="implementation"></a>实现
//!
//! ## <a id="state"></a>状态
//!
//! 用一个 [`AtomicPtr`] 作为状态变量。最低的四位用来表示
//! 其余各位的含义：
//!
//! | [`LOCKED`] | [`QUEUED`] | [`QUEUE_LOCKED`] | [`DOWNGRADED`] | 其余部分 | |
//! |------------|:-----------|:-----------------|:---------------|:-------------|:----------------------------------------------------------------------------------------------------------------------------|
//! | 0 | 0 | 0 | 0 | 0 | 锁没有被锁住，没有线程在等待 |
//! | 1 | 0 | 0 | 0 | 0 | 锁处于写锁定状态，没有线程在等待 |
//! | 1 | 0 | 0 | 0 | n > 0 | 锁处于读锁定状态，有 n 个读者 |
//! | 0 | 1 | * | 0 | `*mut Node` | 锁没有被锁住，但有一些线程在等待。只有写者可以锁住这把锁 |
//! | 1 | 1 | * | * | `*mut Node` | 锁被锁住了，但有一些线程在等待。如果锁处于读锁定状态，队列的最后一个节点里存着读者数量 |
//!
//! ## <a id="waiter-queue"></a>等待者队列
//!
//! 当有线程在锁上等待时（`QUEUE` 位被置位），锁状态指向一个
//! 等待者队列，它实现为一个链表，其中的节点存放在栈上，以避免
//! 内存分配。
//!
//! 为了让新节点能够无锁地加入队列，这个链表在
//! 创建时是单向链接的。
//!
//! 当锁处于读锁定状态时，锁计数（读者的数量）存放在队列的最后一个
//! 链接节点里。线程在释放锁时必须遍历队列，找到最后一个元素。
//! 为了避免每次想访问读者数量时都得遍历整个链表，有一个
//! 指向找到的尾部的指针会被缓存在队列（当前）的第一个元素里。
//!
//! 另外，虽然出于性能原因这把锁是不公平的，但最好还是先唤醒尾部节点
//! （先进先出的顺序）。由于我们总是从队列的尾部弹出节点，所以必须
//! 存储指向前一个节点的反向链接，这样才能更新 `tail` 字段，也就是
//! 队列（当前）第一个元素里存的那个。添加反向链接是和寻找尾部同时进行的（通过
//! [`find_tail_and_add_backlinks`] 函数），因此，在一个节点上遇到已经设置好的 tail 字段
//! 就说明队列中所有在它之后的节点都已经初始化了。
//!
//! 简而言之（TLDR）：下面是一张示意图，说明这个队列长什么样：
//!
//! ```text
//! state
//!   │
//!   ▼
//! ╭───────╮ next ╭───────╮ next ╭───────╮ next ╭───────╮
//! │       ├─────►│       ├─────►│       ├─────►│ count │
//! │       │      │       │      │       │      │       │
//! │       │      │       │◄─────┤       │◄─────┤       │
//! ╰───────╯      ╰───────╯ prev ╰───────╯ prev ╰───────╯
//!                      │                           ▲
//!                      └───────────────────────────┘
//!                                  tail
//! ```
//!
//! 不变量：
//! 1. 至少有一个节点必须包含一个非空且是最新的 `tail` 字段。
//! 2. 第一个非空的 `tail` 字段必须是合法且最新的。
//! 3. 在这个节点之前的所有节点，都必须有一个正确且非空的 `next` 字段。
//! 4. 在这个节点之后的所有节点，都必须有一个正确且非空的 `prev` 字段。
//!
//! 对队列的访问由 `QUEUE_LOCKED` 位控制。线程会在两种情况下尝试设置这一位：
//! 一种是在线程把自己加入队列、并迫不及待地为队列添加反向链接时
//! （这会大幅提升性能）；另一种是在线程解锁之后，要
//! 唤醒下一个（或几个）等待者时。
//!
//! `QUEUE_LOCKED` 是和入队、解锁操作同时以原子方式设置的。
//! 释放 `QUEUE_LOCKED` 位的线程会检查锁的状态（特别是有没有
//! 通过 [`DOWNGRADED`] 位请求降级），并适当地唤醒等待者。这
//! 就保证了程序总能向前推进，即使解锁的线程没能拿到队列锁。
//!
//! ## <a id="memory-orderings"></a>内存顺序
//!
//! 为了正确地同步对锁所保护数据的修改，获取锁和
//! 释放锁分别使用 [`Acquire`] 和 [`Release`] 顺序。为了传递
//! 节点的初始化，对队列锁的修改也使用这些顺序。

#![forbid(unsafe_op_in_unsafe_fn)]

use crate::cell::OnceCell;
use crate::hint::spin_loop;
use crate::mem;
use crate::ptr::{self, NonNull, null_mut, without_provenance_mut};
use crate::sync::atomic::Ordering::{AcqRel, Acquire, Relaxed, Release};
use crate::sync::atomic::{Atomic, AtomicBool, AtomicPtr};
use crate::thread::{self, Thread};

/// 原子的锁状态。
type AtomicState = Atomic<State>;
/// 内部的锁状态。
type State = *mut ();

const UNLOCKED: State = without_provenance_mut(0);
const LOCKED: usize = 1 << 0;
const QUEUED: usize = 1 << 1;
const QUEUE_LOCKED: usize = 1 << 2;
const DOWNGRADED: usize = 1 << 3;
const SINGLE: usize = 1 << 4;
const STATE: usize = DOWNGRADED | QUEUE_LOCKED | QUEUED | LOCKED;
const NODE_MASK: usize = !STATE;

/// 加锁使用指数退避（每失败一次就多等一会儿再试）。`SPIN_COUNT` 表示加锁操作
/// 会被重试多少次。
///
/// 换句话说，`spin_loop` 会被调用 `2.pow(SPIN_COUNT) - 1` 次。
const SPIN_COUNT: usize = 7;

/// 如果可能的话，把状态标记为写锁定。
#[inline]
fn write_lock(state: State) -> Option<State> {
    if state.addr() & LOCKED == 0 { Some(state.map_addr(|addr| addr | LOCKED)) } else { None }
}

/// 如果可能的话，把状态标记为读锁定。
#[inline]
fn read_lock(state: State) -> Option<State> {
    if state.addr() & QUEUED == 0 && state.addr() != LOCKED {
        Some(without_provenance_mut(state.addr().checked_add(SINGLE)? | LOCKED))
    } else {
        None
    }
}

/// 把一个 `State` 转换成 `Node`，方法是把状态的低位比特屏蔽掉，这里假定
/// 该状态指向一个队列节点。
///
/// # <a id="safety"></a>安全要求
///
/// 这个状态必须包含一个指向队列节点的合法指针。
#[inline]
unsafe fn to_node(state: State) -> NonNull<Node> {
    unsafe { NonNull::new_unchecked(state.mask(NODE_MASK)).cast() }
}

/// 一个正在锁队列上等待的线程的表示形式。
///
/// 我们在线程的执行栈上初始化这些 `Node`，以避免分配内存。
///
/// 注意，我们需要 16 字节的对齐，以确保任何
/// 指向 `Node` 的指针的最低 4 位始终为零（这是为了模块
/// 文档里描述的那些标志位）。
#[repr(align(16))]
struct Node {
    next: AtomicLink,
    prev: AtomicLink,
    tail: AtomicLink,
    write: bool,
    thread: OnceCell<Thread>,
    completed: Atomic<bool>,
}

/// 一个使用 relaxed（宽松）操作的原子节点指针。
struct AtomicLink(Atomic<*mut Node>);

impl AtomicLink {
    fn new(v: Option<NonNull<Node>>) -> AtomicLink {
        AtomicLink(AtomicPtr::new(v.map_or(null_mut(), NonNull::as_ptr)))
    }

    fn get(&self) -> Option<NonNull<Node>> {
        NonNull::new(self.0.load(Relaxed))
    }

    fn set(&self, v: Option<NonNull<Node>>) {
        self.0.store(v.map_or(null_mut(), NonNull::as_ptr), Relaxed);
    }
}

impl Node {
    /// 创建一个新的队列节点。
    fn new(write: bool) -> Node {
        Node {
            next: AtomicLink::new(None),
            prev: AtomicLink::new(None),
            tail: AtomicLink::new(None),
            write,
            thread: OnceCell::new(),
            completed: AtomicBool::new(false),
        }
    }

    /// 让这个节点做好等待的准备。
    fn prepare(&mut self) {
        // Fall back to creating an unnamed `Thread` handle to allow locking in TLS destructors.
        self.thread.get_or_init(thread::current_or_unnamed);
        self.completed = AtomicBool::new(false);
    }

    /// 等待，直到另一个线程把这个节点标记为已完成（[`complete`](Node::complete)）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 只能由创建这个节点的那个线程调用。
    unsafe fn wait(&self) {
        while !self.completed.load(Acquire) {
            unsafe {
                self.thread.get().unwrap().park();
            }
        }
    }

    /// 以原子操作把这个节点标记为已完成。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `node` 必须指向一个合法的 `Node`，并且这个节点不能比这次调用活得更久。
    unsafe fn complete(node: NonNull<Node>) {
        // Since the node may be destroyed immediately after the completed flag is set, clone the
        // thread handle before that.
        let thread = unsafe { node.as_ref().thread.get().unwrap().clone() };
        unsafe {
            node.as_ref().completed.store(true, Release);
        }
        thread.unpark();
    }
}

/// 遍历队列并找到尾部，在遍历的同时给队列加上反向链接。
///
/// 只要队列没有在被修改，就可以从多个线程同时调用这个函数
/// （在为多个读者解锁时就会发生这种情况）。
///
/// # <a id="safety"></a>安全要求
///
/// * `head` 必须指向一个合法队列中的某个节点。
/// * `head` 必须位于上一次执行移除操作时所用的前一个头节点之前。
/// * 从 `head` 开始的那部分队列在这次调用期间不能被修改。
unsafe fn find_tail_and_add_backlinks(head: NonNull<Node>) -> NonNull<Node> {
    let mut current = head;

    // Traverse the queue until we find a node that has a set `tail`.
    let tail = loop {
        let c = unsafe { current.as_ref() };
        if let Some(tail) = c.tail.get() {
            break tail;
        }

        // SAFETY: All `next` fields before the first node with a set `tail` are non-null and valid
        // (by Invariant 3).
        unsafe {
            let next = c.next.get().unwrap_unchecked();
            next.as_ref().prev.set(Some(current));
            current = next;
        }
    };

    unsafe {
        head.as_ref().tail.set(Some(tail));
        tail
    }
}

/// 把以 `tail` 结尾的队列中的所有线程都标记为已完成（[`complete`](Node::complete)）。
///
/// # <a id="safety"></a>安全要求
///
/// * `tail` 必须是一个完全链接好的队列的合法尾部。
/// * 当前线程必须独占地访问那个队列。
unsafe fn complete_all(tail: NonNull<Node>) {
    let mut current = tail;

    // Traverse backwards through the queue (FIFO) and `complete` all of the nodes.
    loop {
        let prev = unsafe { current.as_ref().prev.get() };
        unsafe {
            Node::complete(current);
        }
        match prev {
            Some(prev) => current = prev,
            None => return,
        }
    }
}

/// 一种用来防范“节点所在的栈因为 panic 而被展开”的类型。
struct PanicGuard;

impl Drop for PanicGuard {
    fn drop(&mut self) {
        rtabort!("tried to drop node in intrusive list.");
    }
}

/// 公开的内部 `RwLock` 类型。
pub struct RwLock {
    state: AtomicState,
}

impl RwLock {
    #[inline]
    pub const fn new() -> RwLock {
        RwLock { state: AtomicPtr::new(UNLOCKED) }
    }

    #[inline]
    pub fn try_read(&self) -> bool {
        self.state.try_update(Acquire, Relaxed, read_lock).is_ok()
    }

    #[inline]
    pub fn read(&self) {
        if !self.try_read() {
            self.lock_contended(false)
        }
    }

    #[inline]
    pub fn try_write(&self) -> bool {
        // Atomically set the `LOCKED` bit. This is lowered to a single atomic instruction on most
        // modern processors (e.g. "lock bts" on x86 and "ldseta" on modern AArch64), and therefore
        // is more efficient than `try_update(lock(true))`, which can spuriously fail if a new
        // node is appended to the queue.
        self.state.fetch_or(LOCKED, Acquire).addr() & LOCKED == 0
    }

    #[inline]
    pub fn write(&self) {
        if !self.try_write() {
            self.lock_contended(true)
        }
    }

    #[cold]
    fn lock_contended(&self, write: bool) {
        let mut node = Node::new(write);
        let mut state = self.state.load(Relaxed);
        let mut count = 0;
        let update_fn = if write { write_lock } else { read_lock };

        loop {
            // Optimistically update the state.
            if let Some(next) = update_fn(state) {
                // The lock is available, try locking it.
                match self.state.compare_exchange_weak(state, next, Acquire, Relaxed) {
                    Ok(_) => return,
                    Err(new) => state = new,
                }
                continue;
            } else if state.addr() & QUEUED == 0 && count < SPIN_COUNT {
                // If the lock is not available and no threads are queued, optimistically spin for a
                // while, using exponential backoff to decrease cache contention.
                for _ in 0..(1 << count) {
                    spin_loop();
                }
                state = self.state.load(Relaxed);
                count += 1;
                continue;
            }
            // The optimistic paths did not succeed, so fall back to parking the thread.

            // First, prepare the node.
            node.prepare();

            // If there are threads queued, this will set the `next` field to be a pointer to the
            // first node in the queue.
            // If the state is read-locked, this will set `next` to the lock count.
            // If it is write-locked, it will set `next` to zero.
            node.next.0 = AtomicPtr::new(state.mask(NODE_MASK).cast());
            node.prev = AtomicLink::new(None);

            // Set the `QUEUED` bit and preserve the `LOCKED` and `DOWNGRADED` bit.
            let mut next = ptr::from_ref(&node)
                .map_addr(|addr| addr | QUEUED | (state.addr() & (DOWNGRADED | LOCKED)))
                as State;

            let mut is_queue_locked = false;
            if state.addr() & QUEUED == 0 {
                // If this is the first node in the queue, set the `tail` field to the node itself
                // to ensure there is a valid `tail` field in the queue (Invariants 1 & 2).
                // This needs to use `set` to avoid invalidating the new pointer.
                node.tail.set(Some(NonNull::from(&node)));
            } else {
                // Otherwise, the tail of the queue is not known.
                node.tail.set(None);

                // Try locking the queue to eagerly add backlinks.
                next = next.map_addr(|addr| addr | QUEUE_LOCKED);

                // Track if we changed the `QUEUE_LOCKED` bit from off to on.
                is_queue_locked = state.addr() & QUEUE_LOCKED == 0;
            }

            // Register the node, using release ordering to propagate our changes to the waking
            // thread.
            if let Err(new) = self.state.compare_exchange_weak(state, next, AcqRel, Relaxed) {
                // The state has changed, just try again.
                state = new;
                continue;
            }
            // The node has been registered, so the structure must not be mutably accessed or
            // destroyed while other threads may be accessing it.

            // Guard against unwinds using a `PanicGuard` that aborts when dropped.
            let guard = PanicGuard;

            // If the current thread locked the queue, unlock it to eagerly adding backlinks.
            if is_queue_locked {
                // SAFETY: This thread set the `QUEUE_LOCKED` bit above.
                unsafe {
                    self.unlock_queue(next);
                }
            }

            // Wait until the node is removed from the queue.
            // SAFETY: the node was created by the current thread.
            unsafe {
                node.wait();
            }

            // The node was removed from the queue, disarm the guard.
            mem::forget(guard);

            // Reload the state and try again.
            state = self.state.load(Relaxed);
            count = 0;
        }
    }

    #[inline]
    pub unsafe fn read_unlock(&self) {
        match self.state.try_update(Release, Acquire, |state| {
            if state.addr() & QUEUED == 0 {
                // If there are no threads queued, simply decrement the reader count.
                let count = state.addr() - (SINGLE | LOCKED);
                Some(if count > 0 { without_provenance_mut(count | LOCKED) } else { UNLOCKED })
            } else if state.addr() & DOWNGRADED != 0 {
                // This thread used to have exclusive access, but requested a downgrade. This has
                // not been completed yet, so we still have exclusive access.
                // Retract the downgrade request and unlock, but leave waking up new threads to the
                // thread that already holds the queue lock.
                Some(state.mask(!(DOWNGRADED | LOCKED)))
            } else {
                None
            }
        }) {
            Ok(_) => {}
            // There are waiters queued and the lock count was moved to the tail of the queue.
            Err(state) => unsafe { self.read_unlock_contended(state) },
        }
    }

    /// # <a id="safety"></a>安全要求
    ///
    /// * 锁上必须已经有线程在排队。
    /// * `state` 必须是指向一个合法队列中某个节点的指针。
    /// * 不能有一个 `downgrade` 正在进行。
    #[cold]
    unsafe fn read_unlock_contended(&self, state: State) {
        // SAFETY:
        // The state was observed with acquire ordering above, so the current thread will have
        // observed all node initializations.
        // We also know that no threads can be modifying the queue starting at `state`: because new
        // read-locks cannot be acquired while there are any threads queued on the lock, all
        // queue-lock owners will observe a set `LOCKED` bit in `self.state` and will not modify
        // the queue. The other case that a thread could modify the queue is if a downgrade is in
        // progress (removal of the entire queue), but since that is part of this function's safety
        // contract, we can guarantee that no other threads can modify the queue.
        let tail = unsafe { find_tail_and_add_backlinks(to_node(state)).as_ref() };

        // The lock count is stored in the `next` field of `tail`.
        // Decrement it, making sure to observe all changes made to the queue by the other lock
        // owners by using acquire-release ordering.
        let was_last = tail.next.0.fetch_byte_sub(SINGLE, AcqRel).addr() - SINGLE == 0;
        if was_last {
            // SAFETY: Other threads cannot read-lock while threads are queued. Also, the `LOCKED`
            // bit is still set, so there are no writers. Thus the current thread exclusively owns
            // this lock, even though it is a reader.
            unsafe { self.unlock_contended(state) }
        }
    }

    #[inline]
    pub unsafe fn write_unlock(&self) {
        if let Err(state) =
            self.state.compare_exchange(without_provenance_mut(LOCKED), UNLOCKED, Release, Relaxed)
        {
            // SAFETY: Since other threads cannot acquire the lock, the state can only have changed
            // because there are threads queued on the lock.
            unsafe { self.unlock_contended(state) }
        }
    }

    /// # <a id="safety"></a>安全要求
    ///
    /// * 这个锁必须由当前线程独占持有。
    /// * 锁上必须已经有线程在排队。
    /// * `state` 必须是指向一个合法队列中某个节点的指针。
    /// * 不能有一个 `downgrade` 正在进行。
    #[cold]
    unsafe fn unlock_contended(&self, state: State) {
        debug_assert_eq!(state.addr() & (DOWNGRADED | QUEUED | LOCKED), QUEUED | LOCKED);

        let mut current = state;

        // We want to atomically release the lock and try to acquire the queue lock.
        loop {
            // First check if the queue lock is already held.
            if current.addr() & QUEUE_LOCKED != 0 {
                // Another thread holds the queue lock, so let them wake up waiters for us.
                let next = current.mask(!LOCKED);
                match self.state.compare_exchange_weak(current, next, Release, Relaxed) {
                    Ok(_) => return,
                    Err(new) => {
                        current = new;
                        continue;
                    }
                }
            }

            // Atomically release the lock and try to acquire the queue lock.
            let next = current.map_addr(|addr| (addr & !LOCKED) | QUEUE_LOCKED);
            match self.state.compare_exchange_weak(current, next, AcqRel, Relaxed) {
                // Now that we have the queue lock, we can wake up the next waiter.
                Ok(_) => {
                    // SAFETY: This thread just acquired the queue lock, and this function's safety
                    // contract requires that there are threads already queued on the lock.
                    unsafe { self.unlock_queue(next) };
                    return;
                }
                Err(new) => current = new,
            }
        }
    }

    /// # <a id="safety"></a>安全要求
    ///
    /// * 这个锁必须被当前线程以写模式锁住。
    #[inline]
    pub unsafe fn downgrade(&self) {
        // Optimistically change the state from write-locked with a single writer and no waiters to
        // read-locked with a single reader and no waiters.
        if let Err(state) = self.state.compare_exchange(
            without_provenance_mut(LOCKED),
            without_provenance_mut(SINGLE | LOCKED),
            Release,
            Relaxed,
        ) {
            // SAFETY: The only way the state can have changed is if there are threads queued.
            // Wake all of them up.
            unsafe { self.downgrade_slow(state) }
        }
    }

    /// 在有线程正在
    /// 等待队列上等待的情况下，把这个锁从写锁定降级为读锁定。
    ///
    /// 这个函数要么唤醒等待队列上的所有等待者，要么指定
    /// 队列锁的当前持有者去代为唤醒所有等待者。等待者
    /// 一旦被唤醒，就会继续执行 `lock_contended` 的执行循环。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * 这个锁必须被当前线程以写模式锁住。
    /// * `state` 必须是指向一个合法队列中某个节点的指针。
    /// * 锁上必须已经有线程在排队。
    #[cold]
    unsafe fn downgrade_slow(&self, mut state: State) {
        debug_assert_eq!(state.addr() & (DOWNGRADED | QUEUED | LOCKED), QUEUED | LOCKED);

        // Attempt to wake up all waiters by taking ownership of the entire waiter queue.
        loop {
            if state.addr() & QUEUE_LOCKED != 0 {
                // Another thread already holds the queue lock. Tell it to wake up all waiters.
                // If the other thread succeeds in waking up waiters before we release our lock, the
                // effect will be just the same as if we had changed the state below.
                // Otherwise, the `DOWNGRADED` bit will still be set, meaning that when this thread
                // calls `read_unlock` later (because it holds a read lock and must unlock
                // eventually), it will realize that the lock is still exclusively locked and act
                // accordingly.
                let next = state.map_addr(|addr| addr | DOWNGRADED);
                match self.state.compare_exchange_weak(state, next, Release, Relaxed) {
                    Ok(_) => return,
                    Err(new) => state = new,
                }
            } else {
                // Grab the entire queue by swapping the `state` with a single reader.
                let next = ptr::without_provenance_mut(SINGLE | LOCKED);
                if let Err(new) = self.state.compare_exchange_weak(state, next, AcqRel, Relaxed) {
                    state = new;
                    continue;
                }

                // SAFETY: We have full ownership of this queue now, so nobody else can modify it.
                let tail = unsafe { find_tail_and_add_backlinks(to_node(state)) };

                // Wake up all waiters.
                // SAFETY: `tail` was just computed, meaning the whole queue is linked, and we have
                // full ownership of the queue, so we have exclusive access.
                unsafe { complete_all(tail) };

                return;
            }
        }
    }

    /// 解锁队列。如果有人请求了降级，就唤醒所有线程；否则，如果锁已经解锁，就唤醒
    /// 下一个（或几个）符合条件的线程。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * 队列锁必须由当前线程持有。
    /// * `state` 必须是指向一个合法队列中某个节点的指针。
    /// * 锁上必须已经有线程在排队。
    unsafe fn unlock_queue(&self, mut state: State) {
        debug_assert_eq!(state.addr() & (QUEUED | QUEUE_LOCKED), QUEUED | QUEUE_LOCKED);

        loop {
            // SAFETY: Since we have the queue lock, nobody else can be modifying the queue.
            let tail = unsafe { find_tail_and_add_backlinks(to_node(state)) };

            if state.addr() & (DOWNGRADED | LOCKED) == LOCKED {
                // Another thread has locked the lock and no downgrade was requested.
                // Leave waking up waiters to them by releasing the queue lock.
                match self.state.compare_exchange_weak(
                    state,
                    state.mask(!QUEUE_LOCKED),
                    Release,
                    Acquire,
                ) {
                    Ok(_) => return,
                    Err(new) => {
                        state = new;
                        continue;
                    }
                }
            }

            // Since we hold the queue lock and downgrades cannot be requested if the lock is
            // already read-locked, we have exclusive control over the queue here and can make
            // modifications.

            let downgrade = state.addr() & DOWNGRADED != 0;
            let is_writer = unsafe { tail.as_ref().write };
            if !downgrade
                && is_writer
                && let Some(prev) = unsafe { tail.as_ref().prev.get() }
            {
                // If we are not downgrading and the next thread is a writer, only wake up that
                // writing thread.

                // Split off `tail`.
                // There are no set `tail` links before the node pointed to by `state`, so the first
                // non-null tail field will be current (Invariant 2).
                // We also fulfill Invariant 4 since `find_tail` was called on this node, which
                // ensures all backlinks are set.
                unsafe {
                    to_node(state).as_ref().tail.set(Some(prev));
                }

                // Try to release the queue lock. We need to check the state again since another
                // thread might have acquired the lock and requested a downgrade.
                let next = state.mask(!QUEUE_LOCKED);
                if let Err(new) = self.state.compare_exchange_weak(state, next, Release, Acquire) {
                    // Undo the tail modification above, so that we can find the tail again above.
                    // As mentioned above, we have exclusive control over the queue, so no other
                    // thread could have noticed the change.
                    unsafe {
                        to_node(state).as_ref().tail.set(Some(tail));
                    }
                    state = new;
                    continue;
                }

                // The tail was split off and the lock was released. Mark the node as completed.
                unsafe {
                    return Node::complete(tail);
                }
            } else {
                // We are either downgrading, the next waiter is a reader, or the queue only
                // consists of one waiter. In any case, just wake all threads.

                // Clear the queue.
                let next =
                    if downgrade { ptr::without_provenance_mut(SINGLE | LOCKED) } else { UNLOCKED };
                if let Err(new) = self.state.compare_exchange_weak(state, next, Release, Acquire) {
                    state = new;
                    continue;
                }

                // SAFETY: we computed `tail` above, and no new nodes can have been added since
                // (otherwise the CAS above would have failed).
                // Thus we have complete control over the whole queue.
                unsafe {
                    return complete_all(tail);
                }
            }
        }
    }
}
