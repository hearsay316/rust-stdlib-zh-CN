//! std::fs::remove_dir_all 在 Windows 上的实现。
//!
//! 它需要解决两个问题：
//!
//! - 不能让人把它骗去删除父目录
//!   之外的文件（参见 CVE-2022-21658）。
//! - 如果很多线程或者进程对同一个路径调用 `remove_dir_all`，
//!   它不应该失败。
//!
//! 第一个问题是通过使用低层的 `NtOpenFile` API 来打开文件
//! （相对于某个父目录）来解决的。
//!
//! 第二个问题更棘手。删除文件的做法是把它的“处置（disposition）”
//! 设置为删除。不过，要等到文件被关闭，它才真正被删除。
//! 在这两个事件之间的空档里，文件处于一种类似“悬而未决”的
//! 状态：它仍然存在于文件系统里，但任何试图打开
//! 它的操作都会因出错而失败。
//!
//! 我们在这里采取的缓解措施是：
//!
//! - 在尝试打开文件时，我们把 ERROR_DELETE_PENDING 当作
//!   删除成功。
//! - 如果到了我们尝试删除父目录的时候，文件仍然没有从文件系统里
//!   被移除，我们就试着等它完成。
//!   不过我们不能无限期地等下去，所以在自旋若干次之后，我们就会
//!   放弃并返回一个错误。
//!
//! 简而言之，如果发生
//! 竞态，我们不能保证它总会成功，但我们确实尽了最大努力，让它*应该*能够成功。

use core::ptr;
use core::sync::atomic::{Atomic, AtomicU32, Ordering};

use super::{AsRawHandle, DirBuff, File, FromRawHandle};
use crate::sys::c;
use crate::sys::pal::api::{UnicodeStrRef, WinError, unicode_str};
use crate::thread;

// The maximum number of times to spin when waiting for deletes to complete.
const MAX_RETRIES: usize = 50;

/// 对原始 NtOpenFile 调用的一层封装。
///
/// 这并不是完全安全的，因为 `OBJECT_ATTRIBUTES` 里含有裸指针。
unsafe fn nt_open_file(
    access: u32,
    object_attribute: &c::OBJECT_ATTRIBUTES,
    share: u32,
    options: u32,
) -> Result<File, WinError> {
    unsafe {
        let mut handle = ptr::null_mut();
        let mut io_status = c::IO_STATUS_BLOCK::PENDING;
        let status =
            c::NtOpenFile(&mut handle, access, object_attribute, &mut io_status, share, options);
        if c::nt_success(status) {
            Ok(File::from_raw_handle(handle))
        } else {
            // Convert an NTSTATUS to the more familiar Win32 error code (aka "DosError")
            let win_error = if status == c::STATUS_DELETE_PENDING {
                // We make a special exception for `STATUS_DELETE_PENDING` because
                // otherwise this will be mapped to `ERROR_ACCESS_DENIED` which is
                // very unhelpful because that can also mean a permission error.
                WinError::DELETE_PENDING
            } else {
                WinError::new(c::RtlNtStatusToDosError(status))
            };
            Err(win_error)
        }
    }
}

/// 在目录 `parent` 中打开文件 `path`，并请求给定的 `access` 权限。
/// `options` 会和 `FILE_OPEN_REPARSE_POINT` 做按位或运算。
fn open_link_no_reparse(
    parent: &File,
    path: UnicodeStrRef<'_>,
    access: u32,
    options: u32,
) -> Result<Option<File>, WinError> {
    // This is implemented using the lower level `NtOpenFile` function as
    // unfortunately opening a file relative to a parent is not supported by
    // win32 functions.
    //
    // See https://learn.microsoft.com/windows/win32/api/winternl/nf-winternl-ntopenfile

    // The `OBJ_DONT_REPARSE` attribute ensures that we haven't been
    // tricked into following a symlink. However, it may not be available in
    // earlier versions of Windows.
    static ATTRIBUTES: Atomic<u32> = AtomicU32::new(c::OBJ_DONT_REPARSE);

    let result = unsafe {
        let mut object = c::OBJECT_ATTRIBUTES {
            ObjectName: path.as_ptr().cast_mut(),
            RootDirectory: parent.as_raw_handle(),
            Attributes: ATTRIBUTES.load(Ordering::Relaxed),
            ..c::OBJECT_ATTRIBUTES::with_length()
        };
        let share = c::FILE_SHARE_DELETE | c::FILE_SHARE_READ | c::FILE_SHARE_WRITE;
        let options = c::FILE_OPEN_REPARSE_POINT | options;
        let result = nt_open_file(access, &object, share, options);

        // Retry without OBJ_DONT_REPARSE if it's not supported.
        if matches!(result, Err(WinError::INVALID_PARAMETER))
            && ATTRIBUTES.load(Ordering::Relaxed) == c::OBJ_DONT_REPARSE
        {
            ATTRIBUTES.store(0, Ordering::Relaxed);
            object.Attributes = 0;
            nt_open_file(access, &object, share, options)
        } else {
            result
        }
    };

    // Ignore not found errors
    match result {
        Ok(f) => Ok(Some(f)),
        Err(
            WinError::FILE_NOT_FOUND
            | WinError::PATH_NOT_FOUND
            | WinError::BAD_NETPATH
            | WinError::BAD_NET_NAME
            // `DELETE_PENDING` means something else is already trying to delete it
            // so we assume that will eventually succeed.
            | WinError::DELETE_PENDING,
        ) => Ok(None),
        Err(e) => Err(e),
    }
}

fn open_dir(parent: &File, name: UnicodeStrRef<'_>) -> Result<Option<File>, WinError> {
    // Open the directory for synchronous directory listing.
    open_link_no_reparse(
        parent,
        name,
        c::SYNCHRONIZE | c::FILE_LIST_DIRECTORY,
        // "_IO_NONALERT" means that a synchronous call won't be interrupted.
        c::FILE_SYNCHRONOUS_IO_NONALERT,
    )
}

fn delete(parent: &File, name: UnicodeStrRef<'_>) -> Result<(), WinError> {
    // Note that the `delete` function consumes the opened file to ensure it's
    // dropped immediately. See module comments for why this is important.
    match open_link_no_reparse(parent, name, c::DELETE, 0) {
        Ok(Some(f)) => f.delete(),
        Ok(None) => Ok(()),
        Err(e) => Err(e),
    }
}

/// 一个简单的重试循环，只要 `f` 以给定的
/// 错误码失败，就不断运行它，直到达到 `MAX_RETRIES` 为止。
fn retry<T: PartialEq>(
    mut f: impl FnMut() -> Result<T, WinError>,
    ignore: WinError,
) -> Result<T, WinError> {
    let mut i = MAX_RETRIES;
    loop {
        i -= 1;
        if i == 0 {
            return f();
        } else {
            let result = f();
            if result != Err(ignore) {
                return result;
            }
        }
        thread::yield_now();
    }
}

pub fn remove_dir_all_iterative(dir: File) -> Result<(), WinError> {
    let mut buffer = DirBuff::new();
    let mut dirlist = vec![dir];

    while let Some(dir) = dirlist.pop() {
        let restart = false; // we never have to restart, we iterate every directory only once
        let more_data = dir.fill_dir_buff(&mut buffer, restart)?;
        if !more_data {
            // This directory is done!
            // Attempt to delete, retrying on not empty errors because we may
            // need to wait some time for files to be removed from the filesystem.
            let name = unicode_str!("");
            retry(|| delete(&dir, name), WinError::DIR_NOT_EMPTY)?;
            continue;
        }

        // There is more data, so we have to re-insert `dir` so it gets visited again. We need to
        // push it first so that it gets visited after any subdirs that we push below. We also need
        // to still access it during the `for` loop so remember where we put it.
        let dir_idx = dirlist.len();
        dirlist.push(dir);
        // To avoid indexing `dirlist` each time through the loop, we use a reference that we
        // re-compute whenever the borrow got invalidated.
        let mut dir = &dirlist[dir_idx];

        for (name, is_directory) in buffer.iter() {
            let name = unicode_str!(&name);
            if is_directory {
                let Some(subdir) = open_dir(dir, name)? else { continue };
                dirlist.push(subdir);
                // We need to re-create the borrow.
                dir = &dirlist[dir_idx]
            } else {
                // Attempt to delete, retrying on sharing violation errors as these
                // can often be very temporary. E.g. if something takes just a
                // bit longer than expected to release a file handle.
                retry(|| delete(dir, name), WinError::SHARING_VIOLATION)?;
            }
        }
    }
    Ok(())
}
