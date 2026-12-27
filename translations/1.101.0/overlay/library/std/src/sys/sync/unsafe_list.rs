//! 一个双向链表，其中列表里各个节点的
//! 内存分配由调用者负责。
//!
//! # <a id="safety"></a>安全要求
//!
//! `UnsafeList` 自己不会对它的任何内存访问做同步，所以
//! 调用者必须让对一个列表的所有操作串行进行，比如用一把锁。
//!
//! 传给 `push` 的条目还在列表里的时候，不能让它失效，
//! 下面会解释一个例外情况。让条目失效（也就是为它新建一个
//! 独占引用），会让列表中存放的
//! 指向这个条目的指针失效。条目会经历下面两种流程之一（另见每个操作的
//! 安全性文档）：
//!
//! * `push` -> `pop`：通常 `pop` 是在另一个线程上执行的。列表中
//!   存放的条目指针保留着它在 `push` 时获得的来源（provenance）。如前所述，
//!   为了让它在 `pop` 里解引用时仍然有效，执行 push 的那个调用者在
//!   这期间不能访问这个条目。`pop` 之后，指向 `value` 的各个引用
//!   （分别由 `push` 和 `pop` 返回）会被同时持有，可能是被两个线程同时持有。这
//!   是合法的，因为它们都是共享引用；但要想修改 `value`，需要内部
//!   可变性以及同步。这个同步还必须确保：
//!   只有在执行 pop 的那个线程最后一次访问这个条目之后，才释放它。
//! * `push` -> `remove`：在执行 push 的那个线程上进行。调用者
//!   把指向某个条目的引用传给 `remove`，以此收回这个被 push 的
//!   条目。这个条目必须还在列表里。`remove` 的调用者必须为这个条目
//!   新建一个独占引用，这会让列表里存放的指向这个条目的指针失效。
//!   在这种情况下没问题，因为 `remove` 只会覆盖这些指针，
//!   从来不会对它们解引用。

// # Aliasing
//
// The list is self-referential: it stores pointers to its own `head_tail`
// field in the list entries' links. `UnsafePinned` is used to ensure pointer
// validity.
//
// Pointers to the other entries are derived from the exclusive reference passed
// to `push` and stay valid while the entry is in the list (see the safety
// requirements in the module documentation). Multiple immutable references may
// exist to values of entries in the list, while the links in the list may be
// mutated simultaneously. Creating mutable references to entries to update the
// links would invalidate any outstanding shared references. As such, all links
// are updated via raw-pointer place expressions instead, keeping the value
// references valid.
//
// # Pointer dereferencing
//
// All pointers stored in the list are valid to dereference:
//
// 1. The head/tail pointer is derived from `head_tail`'s `UnsafePinned`
//    wherever it is needed. Because of the `UnsafePinned` wrapper, no
//    exclusive reference to the list (or a structure containing it) makes an
//    aliasing claim on `head_tail`, so every derived pointer and every copy
//    of it stored in the links stay valid for the list's lifetime.
// 2. Pointers to other entries, stored in the links, are derived from the
//    exclusive reference passed to `push` and stay valid while the entry is
//    in the list, as ensured by the safety requirements in the module
//    documentation.
//
// Both points rely on this code never creating references to entries, as
// those would make their own aliasing claims on the entries.
//
// # Pinning
//
// Once initialized, the list is self-referential, so it must not be moved.
// `UnsafeList` is `!Unpin` and the operations take `Pin<&mut Self>`, letting
// the compiler enforce this. Dropping the list while entries are still
// linked would leave those entries dangling; `Drop` checks this, and `Pin`'s
// drop guarantee ensures every path that invalidates the list's storage
// (including in-place replacement with `Pin::set`) runs the check.

#[cfg(test)]
mod tests;

use crate::pin::{Pin, UnsafePinned};
use crate::ptr::{self, NonNull};

/// 由调用者分配内存的列表条目。
///
/// 当这个条目在某个列表里的时候，列表持有一个指针，它是从
/// 传给 `UnsafeList::push` 的独占引用派生出来的，所以调用者都不能
/// 访问它，直到这个条目被从列表里移除为止。`UnsafeList::push`
/// 返回一个借用了这个条目的引用，而 `UnsafeList::remove`
/// 会独占地重新借用它，所以对于安全的
/// 访问来说，借用检查器会强制执行这条规则。
pub(crate) struct UnsafeListEntry<T> {
    next: NonNull<UnsafeListEntry<T>>,
    prev: NonNull<UnsafeListEntry<T>>,
    value: Option<T>,
}

impl<T> UnsafeListEntry<T> {
    const fn dummy() -> Self {
        UnsafeListEntry { next: NonNull::dangling(), prev: NonNull::dangling(), value: None }
    }

    pub(crate) fn new(value: T) -> Self {
        UnsafeListEntry { value: Some(value), ..Self::dummy() }
    }
}

// WARNING: self-referential struct! Must not be moved once initialized, see
// the `Pinning` explanation at the top of the file.
pub(crate) struct UnsafeList<T> {
    // UnsafePinned isn't required to implement this code, but it makes it a lot
    // simpler. Without UnsafePinned, the provenance of each entry link pointer
    // would need to be re-established prior to dereferencing, whenever it points
    // to `head_tail`.
    head_tail: UnsafePinned<UnsafeListEntry<T>>,
}

impl<T> UnsafeList<T> {
    /// 创建一个新列表。
    ///
    /// 在使用之前，列表必须被放到它最终的位置，并且
    /// 用 `init` 初始化，使它成为自引用的；从那以后
    /// 它就不能再被移动，只能通过
    /// `Pin<&mut Self>` 来操作（参见文件开头的 `Pinning` 说明，
    /// 就在最前面）。`WaitVariable::new` 执行的就是这一串步骤。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 在做任何其他使用之前，调用者必须先用 `init` 初始化这个列表，
    /// 包括丢弃（drop）它之前也要先初始化。
    pub(crate) const unsafe fn new() -> Self {
        UnsafeList { head_tail: UnsafePinned::new(UnsafeListEntry::dummy()) }
    }

    fn head_tail(&mut self) -> NonNull<UnsafeListEntry<T>> {
        // SAFETY: `get_mut_unchecked` returns the address of `head_tail`,
        // which is non-null.
        unsafe { NonNull::new_unchecked(self.head_tail.get_mut_unchecked()) }
    }

    /// 使列表成为自引用的：列表必须处于它的最终
    /// 位置，并且之后永远不能被移动。每个列表恰好调用一次，
    /// 是在构造期间调用的（`WaitVariable::new`），所以列表
    /// 在使用之前总是已经初始化好了。
    pub(crate) fn init(&mut self) {
        let head_tail = self.head_tail();
        // SAFETY: `head_tail` is valid to dereference (see point 1 of the
        // `Pointer dereferencing` explanation at the top of the file).
        unsafe { (*head_tail.as_ptr()).next = head_tail };
        unsafe { (*head_tail.as_ptr()).prev = head_tail };
    }

    pub(crate) fn is_empty(&self) -> bool {
        // SAFETY: `get` returns the address of `head_tail`, which is
        // non-null.
        let head_tail = unsafe { NonNull::new_unchecked(self.head_tail.get()) };
        // SAFETY: `head_tail` is valid to dereference (see point 1
        // of the `Pointer dereferencing` explanation at the top of the
        // file).
        let first = unsafe { (*head_tail.as_ptr()).next };
        if first == head_tail {
            // ,-------> /---------\ next ---,
            // |         |head_tail|         |
            // `--- prev \---------/ <-------`
            // SAFETY: `head_tail` is valid to dereference.
            unsafe { rtassert!((*head_tail.as_ptr()).prev == first) };
            true
        } else {
            false
        }
    }

    /// 把一个条目压入列表的尾部。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 这个条目必须一直保持已分配的状态，直到它被从列表里移除，
    /// 并且弹出它的那个调用者也用完了它为止。在
    /// `push` 的调用者那里需要特别小心，确保栈展开（unwind）不会
    /// 销毁包含这个条目的栈帧。当这个条目还在
    /// 列表里的时候，不能访问它，除非通过这里
    /// 返回的引用，或者把这个条目传给 `remove`。
    pub(crate) unsafe fn push<'a>(
        self: Pin<&mut Self>,
        entry: &'a mut UnsafeListEntry<T>,
    ) -> &'a T {
        // SAFETY: the list is not moved out of the pinned reference.
        let this = unsafe { self.get_unchecked_mut() };

        // BEFORE:
        //     /---------\ next ---> /---------\
        // ... |prev_tail|           |head_tail| ...
        //     \---------/ <--- prev \---------/
        //
        // AFTER:
        //     /---------\ next ---> /-----\ next ---> /---------\
        // ... |prev_tail|           |entry|           |head_tail| ...
        //     \---------/ <--- prev \-----/ <--- prev \---------/
        let entry = unsafe { NonNull::new_unchecked(entry) };
        let head_tail = this.head_tail();
        // SAFETY: `head_tail` is valid to dereference (see point 1
        // of the `Pointer dereferencing` explanation at the top of the
        // file).
        let prev_tail = unsafe { ptr::replace(&raw mut (*head_tail.as_ptr()).prev, entry) };
        // SAFETY: `entry` is valid to dereference: it was derived from an
        // exclusive reference above.
        unsafe { (*entry.as_ptr()).prev = prev_tail };
        unsafe { (*entry.as_ptr()).next = head_tail };
        // SAFETY: `prev_tail` was loaded from the list's links, so it is
        // valid to dereference (see points 1 and 2 of the
        // `Pointer dereferencing` explanation at the top of the file).
        unsafe { (*prev_tail.as_ptr()).next = entry };
        // unwrap ok: always `Some` on non-dummy entries
        unsafe { (*entry.as_ptr()).value.as_ref() }.unwrap()
    }

    /// 从列表的头部弹出一个条目。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须确保“结束对返回值的借用”
    /// 和“释放包含该返回值的条目”这两件事是同步的。
    pub(crate) unsafe fn pop<'a>(self: Pin<&mut Self>) -> Option<&'a T> {
        if self.is_empty() {
            None
        } else {
            // SAFETY: the list is not moved out of the pinned reference.
            let this = unsafe { self.get_unchecked_mut() };

            // BEFORE:
            //     /---------\ next ---> /-----\ next ---> /------\
            // ... |head_tail|           |first|           |second| ...
            //     \---------/ <--- prev \-----/ <--- prev \------/
            //
            // AFTER:
            //     /---------\ next ---> /------\
            // ... |head_tail|           |second| ...
            //     \---------/ <--- prev \------/

            let head_tail = this.head_tail();
            // SAFETY: `head_tail` is valid to dereference (see point 1
            // of the `Pointer dereferencing` explanation at the top of the
            // file).
            let first = unsafe { (*head_tail.as_ptr()).next };
            // SAFETY: `first` was loaded from the list's links, so it is
            // valid to dereference (see point 2 of the
            // `Pointer dereferencing` explanation at the top of the file).
            let second = unsafe { (*first.as_ptr()).next };
            unsafe { (*head_tail.as_ptr()).next = second };
            // SAFETY: `second` was loaded from the list's links, so it is
            // valid to dereference (see points 1 and 2 of the
            // `Pointer dereferencing` explanation at the top of the file).
            unsafe { (*second.as_ptr()).prev = head_tail };
            unsafe { (*first.as_ptr()).next = NonNull::dangling() };
            unsafe { (*first.as_ptr()).prev = NonNull::dangling() };
            // unwrap ok: always `Some` on non-dummy entries
            Some(unsafe { (*first.as_ptr()).value.as_ref() }.unwrap())
        }
    }

    /// 从列表里移除一个条目。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 调用者必须确保 `entry` 在这次调用之前已经被压入 `self`，
    /// 从那以后一直没有从列表里被移除
    /// （通过 `pop` 或 `remove`），并且自从被压入之后一直没有移动过。
    pub(crate) unsafe fn remove(self: Pin<&mut Self>, entry: &mut UnsafeListEntry<T>) {
        rtassert!(!self.is_empty());

        // BEFORE:
        //     /----\ next ---> /-----\ next ---> /----\
        // ... |prev|           |entry|           |next| ...
        //     \----/ <--- prev \-----/ <--- prev \----/
        //
        // AFTER:
        //     /----\ next ---> /----\
        // ... |prev|           |next| ...
        //     \----/ <--- prev \----/

        // The exclusive reference `entry`, created by the caller, has
        // invalidated the pointers to `entry` stored in its neighbors (see
        // the module documentation); those are only overwritten below,
        // never dereferenced.
        let prev = entry.prev;
        let next = entry.next;
        // SAFETY: `prev` and `next` were loaded from `entry`'s links, so
        // they are valid to dereference (see points 1 and 2 of the
        // `Pointer dereferencing` explanation at the top of the file).
        unsafe { (*prev.as_ptr()).next = next };
        unsafe { (*next.as_ptr()).prev = prev };
        entry.next = NonNull::dangling();
        entry.prev = NonNull::dangling();
    }
}

impl<T> Drop for UnsafeList<T> {
    fn drop(&mut self) {
        // A non-empty list would leave its entries with dangling links.
        // `Pin`'s drop guarantee routes every path that invalidates the
        // list's storage (including in-place replacement via `Pin::set`)
        // through this check.
        rtassert!(self.is_empty());
    }
}
