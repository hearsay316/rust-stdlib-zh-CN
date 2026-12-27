//! 对套接字地址的 Linux 和 Android 特有扩展。

use crate::os::unix::net::SocketAddr;

/// 对 [`SocketAddr`] 的平台特有扩展。
#[stable(feature = "unix_socket_abstract", since = "1.70.0")]
pub impl(in crate::os) trait SocketAddrExt {
    /// 在抽象命名空间（abstract namespace）中创建一个 Unix 套接字地址。
    ///
    /// 抽象命名空间是 Linux 特有的一种扩展，它让 Unix
    /// 套接字在绑定时不需要创建文件系统中的条目。
    /// 抽象套接字不受文件系统布局或权限的影响，
    /// 而且套接字关闭时也不需要做任何清理。
    ///
    /// 抽象套接字地址的名字可以包含任意字节，包括零。
    ///
    /// # <a id="errors"></a>错误
    ///
    /// 如果名字比 `SUN_LEN - 1` 长，会返回一个错误。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(
        any(target_os = "linux", target_os = "android", target_os = "cygwin"),
        doc = "```no_run"
    )]
    #[cfg_attr(
        not(any(target_os = "linux", target_os = "android", target_os = "cygwin")),
        doc = "```ignore (needs linux)"
    )]
    /// use std::os::unix::net::{UnixListener, SocketAddr};
    /// #[cfg(target_os = "linux")]
    /// use std::os::linux::net::SocketAddrExt;
    /// #[cfg(target_os = "android")]
    /// use std::os::android::net::SocketAddrExt;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let addr = SocketAddr::from_abstract_name(b"hidden")?;
    ///     let listener = match UnixListener::bind_addr(&addr) {
    ///         Ok(sock) => sock,
    ///         Err(err) => {
    ///             println!("Couldn't bind: {err:?}");
    ///             return Err(err);
    ///         }
    ///     };
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "unix_socket_abstract", since = "1.70.0")]
    fn from_abstract_name<N>(name: N) -> crate::io::Result<SocketAddr>
    where
        N: AsRef<[u8]>;

    /// 如果这个地址在抽象命名空间中，就返回它的内容。
    ///
    /// # <a id="examples"></a>示例
    ///
    #[cfg_attr(
        any(target_os = "linux", target_os = "android", target_os = "cygwin"),
        doc = "```no_run"
    )]
    #[cfg_attr(
        not(any(target_os = "linux", target_os = "android", target_os = "cygwin")),
        doc = "```ignore (needs linux)"
    )]
    /// use std::os::unix::net::{UnixListener, SocketAddr};
    /// #[cfg(target_os = "linux")]
    /// use std::os::linux::net::SocketAddrExt;
    /// #[cfg(target_os = "android")]
    /// use std::os::android::net::SocketAddrExt;
    ///
    /// fn main() -> std::io::Result<()> {
    ///     let name = b"hidden";
    ///     let name_addr = SocketAddr::from_abstract_name(name)?;
    ///     let socket = UnixListener::bind_addr(&name_addr)?;
    ///     let local_addr = socket.local_addr().expect("Couldn't get local address");
    ///     assert_eq!(local_addr.as_abstract_name(), Some(&name[..]));
    ///     Ok(())
    /// }
    /// ```
    #[stable(feature = "unix_socket_abstract", since = "1.70.0")]
    fn as_abstract_name(&self) -> Option<&[u8]>;
}
