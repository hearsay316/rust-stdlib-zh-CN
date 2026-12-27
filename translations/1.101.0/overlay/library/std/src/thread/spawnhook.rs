use super::thread::Thread;
use crate::cell::Cell;
use crate::iter;
use crate::sync::{Arc, UniqueArc};

crate::thread_local! {
    /// 一个线程本地的链表，里面存放着 spawn 钩子。
    ///
    /// 它是一个由 Arc 组成的链表，这样新创建出来的线程就能以很低的代价继承它。
    ///
    /// （严格说来，这使它成为一组共享尾部的链表，也就是一棵链式树。）
    static SPAWN_HOOKS: Cell<SpawnHooks> = const { Cell::new(SpawnHooks { first: None }) };
}

#[derive(Default, Clone)]
struct SpawnHooks {
    first: Option<Arc<SpawnHook>>,
}

// Manually implement drop to prevent deep recursion when dropping linked Arc list.
impl Drop for SpawnHooks {
    fn drop(&mut self) {
        let mut next = self.first.take();
        while let Some(SpawnHook { hook, next: n }) = next.and_then(Arc::into_inner) {
            drop(hook);
            next = n;
        }
    }
}

struct SpawnHook {
    hook: Box<dyn Send + Sync + Fn(&Thread) -> Box<dyn Send + FnOnce()>>,
    next: Option<Arc<SpawnHook>>,
}

/// 注册一个函数，每当有线程被新创建出来时都会运行它。
///
/// 这个钩子（hook，在某个事件发生时自动调用的函数）在父线程里执行，并返回一个函数，
/// 返回的这个函数将在新线程里执行。
///
/// 调用这个钩子时，会把新线程的 `Thread` 句柄传给它。
///
/// 钩子只会添加给当前线程，并由它创建出来的线程继承。
/// 换句话说，添加钩子不会影响已经在运行的线程（当前
/// 线程除外），也不会影响这些线程将来可能创建出来的线程。
///
/// 这些钩子会按相反的顺序运行，从最近添加的那个开始。
///
/// 钩子只能添加，不能移除。
/// 注意，这*并不*意味着保证它们一定会运行。请看 [`Builder::no_hooks`]。
/// 你不能把“某个钩子会运行”当作前提来保证内存安全（soundness）。
///
/// # <a id="usage"></a>用法
///
/// ```
/// #![feature(thread_spawn_hook)]
///
/// std::thread::add_spawn_hook(|_| {
///     ..; // This will run in the parent (spawning) thread.
///     move || {
///         ..; // This will run it the child (spawned) thread.
///     }
/// });
/// ```
///
/// # <a id="example"></a>示例
///
/// spawn 钩子可以用来从父线程那里“继承”一个线程本地变量：
///
/// ```
/// #![feature(thread_spawn_hook)]
///
/// use std::cell::Cell;
///
/// thread_local! {
///     static X: Cell<u32> = Cell::new(0);
/// }
///
/// // This needs to be done once in the main thread before spawning any threads.
/// std::thread::add_spawn_hook(|_| {
///     // Get the value of X in the spawning thread.
///     let value = X.get();
///     // Set the value of X in the newly spawned thread.
///     move || X.set(value)
/// });
///
/// X.set(123);
///
/// std::thread::spawn(|| {
///     assert_eq!(X.get(), 123);
/// }).join().unwrap();
/// ```
///
/// [`Builder::no_hooks`]: crate::thread::Builder::no_hooks
#[unstable(feature = "thread_spawn_hook", issue = "132951")]
pub fn add_spawn_hook<F, G>(hook: F)
where
    F: 'static + Send + Sync + Fn(&Thread) -> G,
    G: 'static + Send + FnOnce(),
{
    SPAWN_HOOKS.with(|h| {
        // Perform all fallible operations before taking the current hooks (see #159923)
        let mut new_first = UniqueArc::new(SpawnHook {
            hook: Box::new(move |thread| Box::new(hook(thread))),
            next: None,
        });
        let mut hooks = h.take();
        new_first.next = hooks.first.take();
        hooks.first = Some(UniqueArc::into_arc(new_first));
        h.set(hooks);
    });
}

/// 运行所有的 spawn 钩子。
///
/// 在父线程里调用。
///
/// 返回那些将在新创建出来的线程里被调用的函数。
pub(super) fn run_spawn_hooks(thread: &Thread) -> ChildSpawnHooks {
    // Get a snapshot of the spawn hooks.
    // (Increments the refcount to the first node.)
    if let Ok(hooks) = SPAWN_HOOKS.try_with(|hooks| {
        let snapshot = hooks.take();
        hooks.set(snapshot.clone());
        snapshot
    }) {
        // Iterate over the hooks, run them, and collect the results in a vector.
        let to_run: Vec<_> = iter::successors(hooks.first.as_deref(), |hook| hook.next.as_deref())
            .map(|hook| (hook.hook)(thread))
            .collect();
        // Pass on the snapshot of the hooks and the results to the new thread,
        // which will then run SpawnHookResults::run().
        ChildSpawnHooks { hooks, to_run }
    } else {
        // TLS has been destroyed. Skip running the hooks.
        // See https://github.com/rust-lang/rust/issues/138696
        ChildSpawnHooks::default()
    }
}

/// 运行 spawn 钩子得到的结果。
///
/// 这个结构体会被发送给新线程。
/// 它包含继承来的钩子，以及将要运行的闭包。
#[derive(Default)]
pub(super) struct ChildSpawnHooks {
    hooks: SpawnHooks,
    to_run: Vec<Box<dyn FnOnce() + Send>>,
}

impl ChildSpawnHooks {
    // This is run on the newly spawned thread, directly at the start.
    pub(super) fn inherit_and_run(self) {
        SPAWN_HOOKS.set(self.hooks);
        for run in self.to_run {
            run();
        }
    }
}
