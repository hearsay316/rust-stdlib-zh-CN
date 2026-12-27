//! 对 [`std::process`] 模块中基本类型的 Windows 特有扩展。
//!
//! [`std::process`]: crate::process

#![stable(feature = "process_extensions", since = "1.2.0")]

use crate::ffi::{OsStr, c_void};
use crate::macros::rustdoc_skip_body;
use crate::mem::MaybeUninit;
use crate::os::windows::io::{
    AsHandle, AsRawHandle, BorrowedHandle, FromRawHandle, IntoRawHandle, OwnedHandle, RawHandle,
};
use crate::sys::{AsInner, AsInnerMut, FromInner, IntoInner};
use crate::{io, marker, process, ptr, sys};

#[stable(feature = "process_extensions", since = "1.2.0")]
impl FromRawHandle for process::Stdio {
    #[rustdoc_skip_body]
    unsafe fn from_raw_handle(handle: RawHandle) -> process::Stdio {
        let handle = unsafe { sys::handle::Handle::from_raw_handle(handle as *mut _) };
        let io = sys::process::Stdio::Handle(handle);
        process::Stdio::from_inner(io)
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<OwnedHandle> for process::Stdio {
    /// 接管一个句柄的所有权，返回一个 [`Stdio`](process::Stdio)，
    /// 它可以把一个流附加到这个句柄上。
    #[rustdoc_skip_body]
    fn from(handle: OwnedHandle) -> process::Stdio {
        let handle = sys::handle::Handle::from_inner(handle);
        let io = sys::process::Stdio::Handle(handle);
        process::Stdio::from_inner(io)
    }
}

#[stable(feature = "process_extensions", since = "1.2.0")]
impl AsRawHandle for process::Child {
    #[inline]
    #[rustdoc_skip_body]
    fn as_raw_handle(&self) -> RawHandle {
        self.as_inner().handle().as_raw_handle() as *mut _
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl AsHandle for process::Child {
    #[inline]
    #[rustdoc_skip_body]
    fn as_handle(&self) -> BorrowedHandle<'_> {
        self.as_inner().handle().as_handle()
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawHandle for process::Child {
    #[rustdoc_skip_body]
    fn into_raw_handle(self) -> RawHandle {
        self.into_inner().into_handle().into_raw_handle() as *mut _
    }
}

#[stable(feature = "io_safety", since = "1.63.0")]
impl From<process::Child> for OwnedHandle {
    /// 接管一个 [`Child`](process::Child) 的进程句柄的所有权。
    #[rustdoc_skip_body]
    fn from(child: process::Child) -> OwnedHandle {
        child.into_inner().into_handle().into_inner()
    }
}

#[stable(feature = "process_extensions", since = "1.2.0")]
impl AsRawHandle for process::ChildStdin {
    #[inline]
    #[rustdoc_skip_body]
    fn as_raw_handle(&self) -> RawHandle {
        self.as_inner().handle().as_raw_handle() as *mut _
    }
}

#[stable(feature = "process_extensions", since = "1.2.0")]
impl AsRawHandle for process::ChildStdout {
    #[inline]
    #[rustdoc_skip_body]
    fn as_raw_handle(&self) -> RawHandle {
        self.as_inner().handle().as_raw_handle() as *mut _
    }
}

#[stable(feature = "process_extensions", since = "1.2.0")]
impl AsRawHandle for process::ChildStderr {
    #[inline]
    #[rustdoc_skip_body]
    fn as_raw_handle(&self) -> RawHandle {
        self.as_inner().handle().as_raw_handle() as *mut _
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawHandle for process::ChildStdin {
    #[rustdoc_skip_body]
    fn into_raw_handle(self) -> RawHandle {
        self.into_inner().into_handle().into_raw_handle() as *mut _
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawHandle for process::ChildStdout {
    #[rustdoc_skip_body]
    fn into_raw_handle(self) -> RawHandle {
        self.into_inner().into_handle().into_raw_handle() as *mut _
    }
}

#[stable(feature = "into_raw_os", since = "1.4.0")]
impl IntoRawHandle for process::ChildStderr {
    #[rustdoc_skip_body]
    fn into_raw_handle(self) -> RawHandle {
        self.into_inner().into_handle().into_raw_handle() as *mut _
    }
}

/// 用提供的 `OwnedHandle` 创建一个 `ChildStdin`。
///
/// 提供的句柄必须是异步的，因为
/// 对它的读取和写入是用异步 API 实现的。
#[stable(feature = "child_stream_from_fd", since = "1.74.0")]
impl From<OwnedHandle> for process::ChildStdin {
    #[rustdoc_skip_body]
    fn from(handle: OwnedHandle) -> process::ChildStdin {
        let handle = sys::handle::Handle::from_inner(handle);
        let pipe = sys::process::ChildPipe::from_inner(handle);
        process::ChildStdin::from_inner(pipe)
    }
}

/// 用提供的 `OwnedHandle` 创建一个 `ChildStdout`。
///
/// 提供的句柄必须是异步的，因为
/// 对它的读取和写入是用异步 API 实现的。
#[stable(feature = "child_stream_from_fd", since = "1.74.0")]
impl From<OwnedHandle> for process::ChildStdout {
    #[rustdoc_skip_body]
    fn from(handle: OwnedHandle) -> process::ChildStdout {
        let handle = sys::handle::Handle::from_inner(handle);
        let pipe = sys::process::ChildPipe::from_inner(handle);
        process::ChildStdout::from_inner(pipe)
    }
}

/// 用提供的 `OwnedHandle` 创建一个 `ChildStderr`。
///
/// 提供的句柄必须是异步的，因为
/// 对它的读取和写入是用异步 API 实现的。
#[stable(feature = "child_stream_from_fd", since = "1.74.0")]
impl From<OwnedHandle> for process::ChildStderr {
    #[rustdoc_skip_body]
    fn from(handle: OwnedHandle) -> process::ChildStderr {
        let handle = sys::handle::Handle::from_inner(handle);
        let pipe = sys::process::ChildPipe::from_inner(handle);
        process::ChildStderr::from_inner(pipe)
    }
}

/// 对 [`process::ExitStatus`] 的 Windows 特有扩展。
#[stable(feature = "exit_status_from", since = "1.12.0")]
pub impl(self) trait ExitStatusExt {
    /// 用原始底层的 `u32` 返回值创建一个新的 `ExitStatus`，这个返回值来自
    /// 一个进程。
    #[stable(feature = "exit_status_from", since = "1.12.0")]
    fn from_raw(raw: u32) -> Self;
}

#[stable(feature = "exit_status_from", since = "1.12.0")]
impl ExitStatusExt for process::ExitStatus {
    #[rustdoc_skip_body]
    fn from_raw(raw: u32) -> Self {
        process::ExitStatus::from_inner(From::from(raw))
    }
}

/// 对 [`process::Command`] 构建器的 Windows 特有扩展。
#[stable(feature = "windows_process_extensions", since = "1.16.0")]
pub impl(self) trait CommandExt {
    /// 设置要传给 `CreateProcess` 的[进程创建标志][1]。
    ///
    /// 它们总是会和 `CREATE_UNICODE_ENVIRONMENT` 进行 OR 运算。
    ///
    /// [1]: https://docs.microsoft.com/en-us/windows/win32/procthread/process-creation-flags
    #[stable(feature = "windows_process_extensions", since = "1.16.0")]
    fn creation_flags(&mut self, flags: u32) -> &mut process::Command;

    /// 把子进程放到名为 `desktop` 的桌面上，做法是设置
    /// 传给 `CreateProcess` 的 [STARTUPINFO][1] 的 `lpDesktop` 字段。
    ///
    /// 这个名字可以是一个桌面，也可以是一个 `window-station\desktop` 路径。
    ///
    /// [1]: <https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/ns-processthreadsapi-startupinfow>
    #[unstable(feature = "windows_process_extensions_desktop", issue = "158852")]
    fn desktop<S: AsRef<OsStr>>(&mut self, desktop: S) -> &mut process::Command;

    /// 设置传给 `CreateProcess` 的 [STARTUPINFO][1] 的 `wShowWindow` 字段。
    /// 允许的值是
    /// <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-showwindow>
    ///
    /// [1]: <https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/ns-processthreadsapi-startupinfow>
    #[stable(feature = "windows_process_extensions_show_window", since = "1.100.0")]
    fn show_window(&mut self, cmd_show: u16) -> &mut process::Command;

    /// 强制把所有参数都用引号（`"`）字符包起来。
    ///
    /// 这对于给基于 [MSYS2/Cygwin][1] 的
    /// 可执行文件传参数很有用：这些程序会展开包含
    /// 通配符（`?` 和 `*`）的未加引号的参数，做法是搜索任何
    /// 匹配这个通配符模式的文件路径。
    ///
    /// 给使用
    /// [msvcrt][2] 的程序传参数时，加引号没有效果。这包括用
    /// MinGW 和 MSVC 构建的程序。
    ///
    /// [1]: <https://github.com/msys2/MSYS2-packages/issues/2176>
    /// [2]: <https://msdn.microsoft.com/en-us/library/17w5ykft.aspx>
    #[unstable(feature = "windows_process_extensions_force_quotes", issue = "82227")]
    fn force_quotes(&mut self, enabled: bool) -> &mut process::Command;

    /// 把字面文本追加到命令行，不做任何引号或转义处理。
    ///
    /// 这对于给不遵循
    /// 标准 C 运行时转义规则的应用程序（例如 `cmd.exe /c`）传参数很有用。
    ///
    /// # <a id="batch-files"></a>批处理文件
    ///
    /// 注意，`cmd /c` 命令行的转义规则和批处理文件
    /// 本身的略有不同。如果可能，把复杂的参数写进一个临时
    /// `.bat` 文件（做好适当的转义），然后直接像这样运行它，可能更好：
    ///
    /// ```no_run
    /// # use std::process::Command;
    /// # let temp_bat_file = "";
    /// # #[allow(unused)]
    /// let output = Command::new("cmd").args(["/c", &format!("\"{temp_bat_file}\"")]).output();
    /// ```
    ///
    /// # <a id="example"></a>示例
    ///
    /// 用可信的和不可信的参数运行一个批处理脚本。
    ///
    /// ```no_run
    /// #[cfg(windows)]
    /// // `my_script_path` is a path to known bat file.
    /// // `user_name` is an untrusted name given by the user.
    /// fn run_script(
    ///     my_script_path: &str,
    ///     user_name: &str,
    /// ) -> Result<std::process::Output, std::io::Error> {
    ///     use std::io::{Error, ErrorKind};
    ///     use std::os::windows::process::CommandExt;
    ///     use std::process::Command;
    ///
    ///     // Create the command line, making sure to quote the script path.
    ///     // This assumes the fixed arguments have been tested to work with the script we're using.
    ///     let mut cmd_args = format!(r#""{my_script_path}" "--features=[a,b,c]""#);
    ///
    ///     // Make sure the user name is safe. In particular we need to be
    ///     // cautious of ascii symbols that cmd may interpret specially.
    ///     // Here we only allow alphanumeric characters.
    ///     if !user_name.chars().all(|c| c.is_alphanumeric()) {
    ///         return Err(Error::new(ErrorKind::InvalidInput, "invalid user name"));
    ///     }
    ///
    ///     // now we have validated the user name, let's add that too.
    ///     cmd_args.push_str(" --user ");
    ///     cmd_args.push_str(user_name);
    ///
    ///     // call cmd.exe and return the output
    ///     Command::new("cmd.exe")
    ///         .arg("/c")
    ///         // surround the entire command in an extra pair of quotes, as required by cmd.exe.
    ///         .raw_arg(&format!("\"{cmd_args}\""))
    ///         .output()
    /// }
    /// ````
    #[stable(feature = "windows_process_extensions_raw_arg", since = "1.62.0")]
    fn raw_arg<S: AsRef<OsStr>>(&mut self, text_to_append_as_is: S) -> &mut process::Command;

    /// 当 [`process::Command`] 创建管道时，请求让我们这一端总是异步的。
    ///
    /// 默认情况下，[`process::Command`] 可能会选择使用两端
    /// 都是为同步读写操作而打开的管道。使用
    /// `async_pipes(true)` 会覆盖这个行为，让我们这一端
    /// 总是异步的。
    ///
    /// 这很重要，因为要做异步 I/O，管道或文件必须
    /// 是为异步访问而打开的。
    ///
    /// 送给子进程的那一端管道总是同步的，
    /// 和这个选项无关。
    ///
    /// # <a id="example"></a>示例
    ///
    #[cfg_attr(windows, doc = "```")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// #![feature(windows_process_extensions_async_pipes)]
    /// use std::os::windows::process::CommandExt;
    /// use std::process::{Command, Stdio};
    ///
    /// # let program = "";
    ///
    /// Command::new(program)
    ///     .async_pipes(true)
    ///     .stdin(Stdio::piped())
    ///     .stdout(Stdio::piped())
    ///     .stderr(Stdio::piped());
    /// ```
    #[unstable(feature = "windows_process_extensions_async_pipes", issue = "98289")]
    fn async_pipes(&mut self, always_async: bool) -> &mut process::Command;

    /// 把这个命令作为子进程执行，使用给定的
    /// [`ProcThreadAttributeList`]，并返回指向它的句柄。
    ///
    /// 这个方法让你可以在 Windows 系统上
    /// 自定义被启动的子进程的属性。
    /// 属性为进程创建提供了扩展的可配置性，
    /// 但它们的用法可能很复杂，而且可能不安全。
    ///
    /// # <a id="note"></a>注意
    ///
    /// 默认情况下，标准输入、标准输出和标准错误都是从父
    /// 进程继承的。
    ///
    /// # <a id="example"></a>示例
    ///
    #[cfg_attr(windows, doc = "```")]
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    /// #![feature(windows_process_extensions_raw_attribute)]
    /// # if cfg!(skip_unsupported_miri_tests) { return Ok(()); }
    /// use std::os::windows::io::AsRawHandle;
    /// use std::os::windows::process::{CommandExt, ProcThreadAttributeList};
    /// use std::process::Command;
    ///
    /// # struct ProcessDropGuard(std::process::Child);
    /// # impl Drop for ProcessDropGuard {
    /// #     fn drop(&mut self) {
    /// #         let _ = self.0.kill();
    /// #     }
    /// # }
    /// #
    /// let parent = Command::new("cmd").spawn()?;
    /// let parent_process_handle = parent.as_raw_handle();
    /// # let parent = ProcessDropGuard(parent);
    ///
    /// const PROC_THREAD_ATTRIBUTE_PARENT_PROCESS: usize = 0x00020000;
    /// let mut attribute_list = ProcThreadAttributeList::build()
    ///     .attribute(PROC_THREAD_ATTRIBUTE_PARENT_PROCESS, &parent_process_handle)
    ///     .finish()
    ///     .unwrap();
    ///
    /// let mut child = Command::new("cmd").spawn_with_attributes(&attribute_list)?;
    /// #
    /// # child.kill()?;
    /// # Ok::<(), std::io::Error>(())
    /// ```
    #[unstable(feature = "windows_process_extensions_raw_attribute", issue = "114854")]
    fn spawn_with_attributes(
        &mut self,
        attribute_list: &ProcThreadAttributeList<'_>,
    ) -> io::Result<process::Child>;

    /// 为 true 时，在把 [STARTUPINFO][1] 结构传给 `CreateProcess` 之前，设置它的 `STARTF_RUNFULLSCREEN` 标志。
    ///
    /// [1]: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/ns-processthreadsapi-startupinfoa
    #[unstable(feature = "windows_process_extensions_startupinfo", issue = "141010")]
    fn startupinfo_fullscreen(&mut self, enabled: bool) -> &mut process::Command;

    /// 为 true 时，在把 [STARTUPINFO][1] 结构传给 `CreateProcess` 之前，设置它的 `STARTF_UNTRUSTEDSOURCE` 标志。
    ///
    /// [1]: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/ns-processthreadsapi-startupinfoa
    #[unstable(feature = "windows_process_extensions_startupinfo", issue = "141010")]
    fn startupinfo_untrusted_source(&mut self, enabled: bool) -> &mut process::Command;

    /// 指定时，在把 [STARTUPINFO][1] 结构传给 `CreateProcess` 之前，设置以下标志：
    /// - 如果是 `Some(true)`，设置 `STARTF_FORCEONFEEDBACK`
    /// - 如果是 `Some(false)`，就设置 `STARTF_FORCEOFFFEEDBACK`
    /// - 如果是 `None`，则不设置任何标志
    ///
    /// [1]: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/ns-processthreadsapi-startupinfoa
    #[unstable(feature = "windows_process_extensions_startupinfo", issue = "141010")]
    fn startupinfo_force_feedback(&mut self, enabled: Option<bool>) -> &mut process::Command;

    /// 如果把这个标志设为 `true`，调用进程中的每一个可继承句柄（操作系统用来指代文件、管道等资源的编号）
    /// 都会被新进程继承。如果该标志为 `false`，这些
    /// 句柄就不会被继承。
    ///
    /// 这个标志的默认值是 `true`。
    ///
    /// **注意**，继承来的句柄与原来的句柄有着相同的值和
    /// 访问权限。有关可继承句柄的更多讨论，
    /// 请参阅 `CreateProcessW` 文档中的[备注][1]部分。
    ///
    /// [1]: https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createprocessw#remarks
    #[stable(feature = "windows_process_extensions_inherit_handles", since = "1.101.0")]
    fn inherit_handles(&mut self, inherit_handles: bool) -> &mut process::Command;
}

#[stable(feature = "windows_process_extensions", since = "1.16.0")]
impl CommandExt for process::Command {
    #[rustdoc_skip_body]
    fn creation_flags(&mut self, flags: u32) -> &mut process::Command {
        self.as_inner_mut().creation_flags(flags);
        self
    }

    #[rustdoc_skip_body]
    fn desktop<S: AsRef<OsStr>>(&mut self, desktop: S) -> &mut process::Command {
        self.as_inner_mut().desktop(desktop.as_ref());
        self
    }

    #[rustdoc_skip_body]
    fn show_window(&mut self, cmd_show: u16) -> &mut process::Command {
        self.as_inner_mut().show_window(Some(cmd_show));
        self
    }

    #[rustdoc_skip_body]
    fn force_quotes(&mut self, enabled: bool) -> &mut process::Command {
        self.as_inner_mut().force_quotes(enabled);
        self
    }

    #[rustdoc_skip_body]
    fn raw_arg<S: AsRef<OsStr>>(&mut self, raw_text: S) -> &mut process::Command {
        self.as_inner_mut().raw_arg(raw_text.as_ref());
        self
    }

    fn async_pipes(&mut self, always_async: bool) -> &mut process::Command {
        // FIXME: This currently has an intentional no-op implementation.
        // For the time being our side of the pipes will always be async.
        // Once the ecosystem has adjusted, we may then be able to start making
        // use of synchronous pipes within the standard library.
        let _ = always_async;
        self
    }

    #[rustdoc_skip_body]
    fn spawn_with_attributes(
        &mut self,
        attribute_list: &ProcThreadAttributeList<'_>,
    ) -> io::Result<process::Child> {
        self.as_inner_mut()
            .spawn_with_attributes(sys::process::Stdio::Inherit, true, Some(attribute_list))
            .map(process::Child::from_inner)
    }

    #[rustdoc_skip_body]
    fn startupinfo_fullscreen(&mut self, enabled: bool) -> &mut process::Command {
        self.as_inner_mut().startupinfo_fullscreen(enabled);
        self
    }

    #[rustdoc_skip_body]
    fn startupinfo_untrusted_source(&mut self, enabled: bool) -> &mut process::Command {
        self.as_inner_mut().startupinfo_untrusted_source(enabled);
        self
    }

    #[rustdoc_skip_body]
    fn startupinfo_force_feedback(&mut self, enabled: Option<bool>) -> &mut process::Command {
        self.as_inner_mut().startupinfo_force_feedback(enabled);
        self
    }

    #[rustdoc_skip_body]
    fn inherit_handles(&mut self, inherit_handles: bool) -> &mut process::Command {
        self.as_inner_mut().inherit_handles(inherit_handles);
        self
    }
}

#[stable(feature = "windows_process_extensions_main_thread_handle", since = "1.100.0")]
pub impl(self) trait ChildExt {
    /// 取出主线程的原始句柄，但不取得它的所有权
    #[stable(feature = "windows_process_extensions_main_thread_handle", since = "1.100.0")]
    fn main_thread_handle(&self) -> BorrowedHandle<'_>;
}

#[stable(feature = "windows_process_extensions_main_thread_handle", since = "1.100.0")]
impl ChildExt for process::Child {
    #[rustdoc_skip_body]
    fn main_thread_handle(&self) -> BorrowedHandle<'_> {
        self.handle.main_thread_handle()
    }
}

/// [`process::ExitCode`] 在 Windows 上特有的扩展。
#[stable(feature = "windows_process_exit_code_from", since = "1.101.0")]
pub impl(self) trait ExitCodeExt {
    /// 根据原始的底层 `u32` 返回值创建一个新的 `ExitCode`，该返回值来自
    /// 某个进程。
    ///
    /// 退出码不应该是 259，因为它会和 `STILL_ACTIVE`
    /// 冲突——这个宏（macro，预先定义好名字的常量或代码片段）由 `GetExitCodeProcess` 函数返回，用来表示
    /// 进程尚未运行完毕。
    #[stable(feature = "windows_process_exit_code_from", since = "1.101.0")]
    fn from_raw(raw: u32) -> Self;
}

#[stable(feature = "windows_process_exit_code_from", since = "1.101.0")]
impl ExitCodeExt for process::ExitCode {
    #[rustdoc_skip_body]
    fn from_raw(raw: u32) -> Self {
        process::ExitCode::from_inner(From::from(raw))
    }
}

/// 对 Windows 的 [`ProcThreadAttributeList`][1] 的封装。
///
/// [1]: <https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-initializeprocthreadattributelist>
#[derive(Debug)]
#[unstable(feature = "windows_process_extensions_raw_attribute", issue = "114854")]
pub struct ProcThreadAttributeList<'a> {
    attribute_list: Box<[MaybeUninit<u8>]>,
    _lifetime_marker: marker::PhantomData<&'a ()>,
}

#[unstable(feature = "windows_process_extensions_raw_attribute", issue = "114854")]
impl<'a> ProcThreadAttributeList<'a> {
    /// 创建一个新的构建器（builder，用来一步步搭出所需对象的工具），用于构造 [`ProcThreadAttributeList`]。
    pub fn build() -> ProcThreadAttributeListBuilder<'a> {
        ProcThreadAttributeListBuilder::new()
    }

    /// 返回指向底层属性列表的指针。
    #[doc(hidden)]
    pub fn as_ptr(&self) -> *const MaybeUninit<u8> {
        self.attribute_list.as_ptr()
    }
}

#[unstable(feature = "windows_process_extensions_raw_attribute", issue = "114854")]
impl<'a> Drop for ProcThreadAttributeList<'a> {
    /// 删除这个属性列表。
    ///
    /// 这个方法会调用 [`DeleteProcThreadAttributeList`][1] 来删除
    /// 底层的属性列表。
    ///
    /// [1]: <https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-deleteprocthreadattributelist>
    #[rustdoc_skip_body]
    fn drop(&mut self) {
        let lp_attribute_list =
            self.attribute_list.as_mut_ptr().cast::<sys::c::_PROC_THREAD_ATTRIBUTE_LIST>();
        unsafe { sys::c::DeleteProcThreadAttributeList(lp_attribute_list) }
    }
}

/// 用于构造 [`ProcThreadAttributeList`] 的构建器。
#[derive(Clone, Debug)]
#[unstable(feature = "windows_process_extensions_raw_attribute", issue = "114854")]
pub struct ProcThreadAttributeListBuilder<'a> {
    attributes: alloc::collections::BTreeMap<usize, ProcThreadAttributeValue>,
    _lifetime_marker: marker::PhantomData<&'a ()>,
}

#[unstable(feature = "windows_process_extensions_raw_attribute", issue = "114854")]
impl<'a> ProcThreadAttributeListBuilder<'a> {
    fn new() -> Self {
        ProcThreadAttributeListBuilder {
            attributes: alloc::collections::BTreeMap::new(),
            _lifetime_marker: marker::PhantomData,
        }
    }

    /// 在属性列表上设置一个属性。
    ///
    /// `attribute` 参数指定要设置的原始属性，
    /// 而 `value` 参数保存与该属性关联的值。
    /// 有效属性的列表请参阅 [Windows 文档][1]。
    ///
    /// # <a id="note"></a>注意
    ///
    /// 属性的最大数量是 [`u32::MAX`] 的值。如果
    /// 超过了这个限制，对 [`Self::finish`] 的调用会返回一个 `Error`，
    /// 表示已经超过了属性的最大数量。
    ///
    /// # <a id="safety-note"></a>安全性注意事项
    ///
    /// 请记住，不当使用属性可能导致未定义行为
    /// 或安全漏洞。一定要查阅文档，并确保
    /// 使用了正确的属性值。
    ///
    /// [1]: <https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute#parameters>
    pub fn attribute<T>(self, attribute: usize, value: &'a T) -> Self {
        unsafe {
            self.raw_attribute(attribute, ptr::addr_of!(*value).cast::<c_void>(), size_of::<T>())
        }
    }

    /// 在属性列表上设置一个原始属性。
    ///
    /// 这个函数用来设置带有指针或大小的属性，这些指针或大小
    /// 无法直接从它们的值推导出来。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个函数被标为 `unsafe`，因为它处理的是裸指针
    /// 和大小。调用者有责任确保这个值
    /// 比得到的 [`ProcThreadAttributeList`] 活得更久，并且
    /// 保证大小参数是有效的。
    ///
    /// # <a id="example"></a>示例
    ///
    #[cfg_attr(not(windows), doc = "```ignore (needs windows)")]
    #[cfg_attr(all(windows, target_vendor = "win7"), doc = "```no_run")]
    #[cfg_attr(all(windows, not(target_vendor = "win7")), doc = "```")]
    /// #![feature(windows_process_extensions_raw_attribute)]
    /// # if cfg!(skip_unsupported_miri_tests) { return Ok(()); }
    /// use std::ffi::c_void;
    /// use std::os::windows::process::{CommandExt, ProcThreadAttributeList};
    /// use std::os::windows::raw::HANDLE;
    /// use std::process::Command;
    ///
    /// #[repr(C)]
    /// pub struct COORD {
    ///     pub X: i16,
    ///     pub Y: i16,
    /// }
    ///
    /// unsafe extern "system" {
    ///     fn CreatePipe(
    ///         hreadpipe: *mut HANDLE,
    ///         hwritepipe: *mut HANDLE,
    ///         lppipeattributes: *const c_void,
    ///         nsize: u32,
    ///     ) -> i32;
    ///     fn CreatePseudoConsole(
    ///         size: COORD,
    ///         hinput: HANDLE,
    ///         houtput: HANDLE,
    ///         dwflags: u32,
    ///         phpc: *mut isize,
    ///     ) -> i32;
    ///     fn CloseHandle(hobject: HANDLE) -> i32;
    /// }
    ///
    /// let [mut input_read_side, mut output_write_side, mut output_read_side, mut input_write_side] =
    ///     [unsafe { std::mem::zeroed::<HANDLE>() }; 4];
    ///
    /// unsafe {
    ///     CreatePipe(&mut input_read_side, &mut input_write_side, std::ptr::null(), 0);
    ///     CreatePipe(&mut output_read_side, &mut output_write_side, std::ptr::null(), 0);
    /// }
    ///
    /// let size = COORD { X: 60, Y: 40 };
    /// let mut h_pc = unsafe { std::mem::zeroed() };
    /// unsafe { CreatePseudoConsole(size, input_read_side, output_write_side, 0, &mut h_pc) };
    ///
    /// unsafe { CloseHandle(input_read_side) };
    /// unsafe { CloseHandle(output_write_side) };
    ///
    /// const PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE: usize = 131094;
    ///
    /// let attribute_list = unsafe {
    ///     ProcThreadAttributeList::build()
    ///         .raw_attribute(
    ///             PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE,
    ///             h_pc as *const c_void,
    ///             size_of::<isize>(),
    ///         )
    ///         .finish()?
    /// };
    ///
    /// let mut child = Command::new("cmd").spawn_with_attributes(&attribute_list)?;
    /// #
    /// # child.kill()?;
    /// # Ok::<(), std::io::Error>(())
    /// ```
    pub unsafe fn raw_attribute<T>(
        mut self,
        attribute: usize,
        value_ptr: *const T,
        value_size: usize,
    ) -> Self {
        self.attributes.insert(
            attribute,
            ProcThreadAttributeValue { ptr: value_ptr.cast::<c_void>(), size: value_size },
        );
        self
    }

    /// 完成 `ProcThreadAttributeList` 的构造。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果超过了属性的最大数量，
    /// 或者在初始化期间发生了 I/O 错误，会返回一个错误。
    #[rustdoc_skip_body]
    pub fn finish(&self) -> io::Result<ProcThreadAttributeList<'a>> {
        // To initialize our ProcThreadAttributeList, we need to determine
        // how many bytes to allocate for it. The Windows API simplifies this
        // process by allowing us to call `InitializeProcThreadAttributeList`
        // with a null pointer to retrieve the required size.
        let mut required_size = 0;
        let Ok(attribute_count) = self.attributes.len().try_into() else {
            return Err(io::const_error!(
                io::ErrorKind::InvalidInput,
                "maximum number of ProcThreadAttributes exceeded",
            ));
        };
        unsafe {
            sys::c::InitializeProcThreadAttributeList(
                ptr::null_mut(),
                attribute_count,
                0,
                &mut required_size,
            )
        };

        let mut attribute_list = vec![MaybeUninit::uninit(); required_size].into_boxed_slice();

        // Once we've allocated the necessary memory, it's safe to invoke
        // `InitializeProcThreadAttributeList` to properly initialize the list.
        sys::cvt(unsafe {
            sys::c::InitializeProcThreadAttributeList(
                attribute_list.as_mut_ptr().cast::<sys::c::_PROC_THREAD_ATTRIBUTE_LIST>(),
                attribute_count,
                0,
                &mut required_size,
            )
        })?;

        // # Add our attributes to the buffer.
        // It's theoretically possible for the attribute count to exceed a u32
        // value. Therefore, we ensure that we don't add more attributes than
        // the buffer was initialized for.
        for (&attribute, value) in self.attributes.iter().take(attribute_count as usize) {
            sys::cvt(unsafe {
                sys::c::UpdateProcThreadAttribute(
                    attribute_list.as_mut_ptr().cast::<sys::c::_PROC_THREAD_ATTRIBUTE_LIST>(),
                    0,
                    attribute,
                    value.ptr,
                    value.size,
                    ptr::null_mut(),
                    ptr::null_mut(),
                )
            })?;
        }

        Ok(ProcThreadAttributeList { attribute_list, _lifetime_marker: marker::PhantomData })
    }
}

/// 对要用作进程线程属性的值数据的包装。
#[derive(Clone, Debug)]
struct ProcThreadAttributeValue {
    ptr: *const c_void,
    size: usize,
}
