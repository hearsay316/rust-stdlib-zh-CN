use super::join_handle::JoinHandle;
use super::lifecycle::spawn_unchecked;
use crate::io;

/// 线程工厂，可以用它来配置新线程的
/// 各项属性。
///
/// 可以在它上面链式调用各个方法来进行配置。
///
/// 可用的配置有两项：
///
/// - [`name`]：指定线程的[关联名字][naming-threads]
/// - [`stack_size`]：指定线程的[期望栈大小][stack-size]
///
/// [`spawn`] 方法会拿走 builder 的所有权，并按照给定的配置创建线程，
/// 返回一个 [`io::Result`]，里面是指向线程的句柄。
///
/// 自由函数 [`thread::spawn`] 使用的是带默认配置的 `Builder`，
/// 并对它的返回值调用 [`unwrap`]。
///
/// 当你想在线程启动失败后进行恢复时，可能更愿意用 [`spawn`] 而不是 [`thread::spawn`]，
/// 因为自由函数会
/// panic（程序报错并中止），而 `Builder` 的这个方法会返回一个 [`io::Result`]。
///
/// # <a id="examples"></a>示例
///
/// ```
/// use std::thread;
///
/// let builder = thread::Builder::new();
///
/// let handler = builder.spawn(|| {
///     // thread code
/// }).unwrap();
///
/// handler.join().unwrap();
/// ```
///
/// [`stack_size`]: Builder::stack_size
/// [`name`]: Builder::name
/// [`spawn`]: Builder::spawn
/// [`thread::spawn`]: super::spawn
/// [`unwrap`]: crate::result::Result::unwrap
/// [naming-threads]: ./index.html#naming-threads
/// [stack-size]: ./index.html#stack-size
#[must_use = "must eventually spawn the thread"]
#[stable(feature = "rust1", since = "1.0.0")]
#[derive(Debug)]
pub struct Builder {
    /// 给即将创建的线程起的名字，用来在 panic 消息里识别它
    pub(super) name: Option<String>,
    /// 被创建的线程的栈大小，单位是字节
    pub(super) stack_size: Option<usize>,
    /// 跳过运行和继承线程的 spawn 钩子
    pub(super) no_hooks: bool,
}

impl Builder {
    /// 生成创建线程用的基础配置，可以在它上面
    /// 链式调用各个配置方法。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::thread;
    ///
    /// let builder = thread::Builder::new()
    ///                               .name("foo".into())
    ///                               .stack_size(32 * 1024);
    ///
    /// let handler = builder.spawn(|| {
    ///     // thread code
    /// }).unwrap();
    ///
    /// handler.join().unwrap();
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn new() -> Builder {
        Builder { name: None, stack_size: None, no_hooks: false }
    }

    /// 给即将创建的线程起名字。目前这个名字只在 panic（程序报错并中止）消息里
    /// 用来识别线程。
    ///
    /// 名字里不能含有空字符（null 字节，即 `\0`）。
    ///
    /// 想进一步了解有名字的线程，请看
    /// [模块层面的这份文档][naming-threads]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::thread;
    ///
    /// let builder = thread::Builder::new()
    ///     .name("foo".into());
    ///
    /// let handler = builder.spawn(|| {
    ///     assert_eq!(thread::current().name(), Some("foo"))
    /// }).unwrap();
    ///
    /// handler.join().unwrap();
    /// ```
    ///
    /// [naming-threads]: ./index.html#naming-threads
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn name(mut self, name: String) -> Builder {
        self.name = Some(name);
        self
    }

    /// 设置新线程的栈大小（单位是字节）。
    ///
    /// 如果平台规定了最小栈大小，
    /// 实际的栈大小可能会比这个值大。
    ///
    /// 想进一步了解线程的栈大小，请看
    /// [模块层面的这份文档][stack-size]。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::thread;
    ///
    /// let builder = thread::Builder::new().stack_size(32 * 1024);
    /// ```
    ///
    /// [stack-size]: ./index.html#stack-size
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn stack_size(mut self, size: usize) -> Builder {
        self.stack_size = Some(size);
        self
    }

    /// 禁止运行和继承 [spawn 钩子][spawn hooks]。
    ///
    /// 如果父线程和子线程毫无关系，就用上它。
    /// 例如，为线程池按需延迟创建线程的时候。
    ///
    /// [spawn hooks]: super::add_spawn_hook
    #[unstable(feature = "thread_spawn_hook", issue = "132951")]
    pub fn no_hooks(mut self) -> Builder {
        self.no_hooks = true;
        self
    }

    /// 通过拿走 `Builder` 的所有权来创建一个新线程，并返回
    /// 一个 [`io::Result`]，里面是它的 [`JoinHandle`]。
    ///
    /// 被创建的线程可能比调用者活得更久（除非调用者线程
    /// 是主线程；主线程结束时，整个进程都会被终止）。join 句柄可以用来
    /// 阻塞等待被创建的线程
    /// 终止，包括恢复它发生的 panic（程序报错并中止）。
    ///
    /// 更完整的文档请看 [`thread::spawn`]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 和自由的 [`spawn`] 函数不同，这个方法返回一个
    /// [`io::Result`]，以便捕捉在操作系统层面
    /// 创建线程时的任何失败。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果设置了线程名，而名字里含有空字符（null 字节），就会 panic（程序报错并中止）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::thread;
    ///
    /// let builder = thread::Builder::new();
    ///
    /// let handler = builder.spawn(|| {
    ///     // thread code
    /// }).unwrap();
    ///
    /// handler.join().unwrap();
    /// ```
    ///
    /// [`thread::spawn`]: super::spawn
    /// [`spawn`]: super::spawn
    #[stable(feature = "rust1", since = "1.0.0")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    pub fn spawn<F, T>(self, f: F) -> io::Result<JoinHandle<T>>
    where
        F: FnOnce() -> T,
        F: Send + 'static,
        T: Send + 'static,
    {
        unsafe { self.spawn_unchecked(f) }
    }

    /// 创建一个不受任何生命周期限制的新线程，做法是拿走
    /// `Builder` 的所有权；本方法返回一个 [`io::Result`]，里面是它的 [`JoinHandle`]。
    ///
    /// 被创建的线程可能比调用者活得更久（除非调用者线程
    /// 是主线程；主线程结束时，整个进程都会被终止）。join 句柄可以用来
    /// 阻塞等待被创建的线程
    /// 终止，包括恢复它发生的 panic（程序报错并中止）。
    ///
    /// 这个方法和 [`thread::Builder::spawn`][`Builder::spawn`] 完全一样，
    /// 只是放宽了生命周期约束，而正是这一点让它成为不安全的（unsafe）。
    /// 更完整的文档请看 [`thread::spawn`]。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 和自由的 [`spawn`] 函数不同，这个方法返回一个
    /// [`io::Result`]，以便捕捉在操作系统层面
    /// 创建线程时的任何失败。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果设置了线程名，而名字里含有空字符（null 字节），就会 panic（程序报错并中止）。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须确保被创建的线程不会比传入的线程闭包
    /// 及其返回类型里的任何引用活得更久。
    /// 有两种办法可以保证这一点：
    ///
    /// - 确保先调用 [`join`][`JoinHandle::join`]，之后才丢弃（drop）
    /// 任何被引用的数据
    /// - 只使用带 `'static` 生命周期约束的类型，也就是那些不含引用，或者只含
    /// `'static` 引用的类型（[`thread::Builder::spawn`][`Builder::spawn`]
    /// 和 [`thread::spawn`] 都在编译时静态地强制要求这一点）
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::thread;
    ///
    /// let builder = thread::Builder::new();
    ///
    /// let x = 1;
    /// let thread_x = &x;
    ///
    /// let handler = unsafe {
    ///     builder.spawn_unchecked(move || {
    ///         println!("x = {}", *thread_x);
    ///     }).unwrap()
    /// };
    ///
    /// // caller has to ensure `join()` is called, otherwise
    /// // it is possible to access freed memory if `x` gets
    /// // dropped before the thread closure is executed!
    /// handler.join().unwrap();
    /// ```
    ///
    /// [`thread::spawn`]: super::spawn
    /// [`spawn`]: super::spawn
    #[stable(feature = "thread_spawn_unchecked", since = "1.82.0")]
    #[cfg_attr(miri, track_caller)] // even without panics, this helps for Miri backtraces
    pub unsafe fn spawn_unchecked<F, T>(self, f: F) -> io::Result<JoinHandle<T>>
    where
        F: FnOnce() -> T,
        F: Send,
        T: Send,
    {
        let Builder { name, stack_size, no_hooks } = self;
        Ok(JoinHandle(unsafe { spawn_unchecked(name, stack_size, no_hooks, None, f) }?))
    }
}
