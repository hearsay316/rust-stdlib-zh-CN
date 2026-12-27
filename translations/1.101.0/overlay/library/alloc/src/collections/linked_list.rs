//! 一个双向链表（每个节点都指向前后两个邻居），节点归链表自己所有。
//!
//! `LinkedList` 允许在任意一端压入（push，放入）和弹出（pop，取出）元素，
//! 而且花费的时间是固定的（不会因为链表变长而变慢）。
//!
//! 注意：几乎在所有情况下，都更推荐使用 [`Vec`] 或 [`VecDeque`]，因为
//! 基于数组的容器（用来存放一批值的类型）通常更快，
//! 更省内存，也能更好地利用 CPU 缓存（CPU 里取数据很快的小块存储）。
//!
//! [`Vec`]: crate::vec::Vec
//! [`VecDeque`]: super::vec_deque::VecDeque

#![stable(feature = "rust1", since = "1.0.0")]

use core::alloc::AllocatorClone;
use core::cmp::Ordering;
use core::hash::{Hash, Hasher};
use core::iter::{FusedIterator, TrustedLen};
use core::marker::PhantomData;
use core::ptr::NonNull;
use core::{fmt, mem};

use super::SpecExtend;
use crate::alloc::{Allocator, Global};
use crate::boxed::Box;

#[cfg(test)]
mod tests;

/// 一个双向链表（每个节点都指向前后两个邻居），节点归链表自己所有。
///
/// `LinkedList` 允许在任意一端压入（push，放入）和弹出（pop，取出）元素，
/// 而且花费的时间是固定的（不会因为链表变长而变慢）。
///
/// 如果已经知道 `LinkedList` 里要放哪些元素，可以直接用数组创建它：
/// ```
/// use std::collections::LinkedList;
///
/// let list = LinkedList::from([1, 2, 3]);
/// ```
///
/// 注意：几乎在所有情况下，都更推荐使用 [`Vec`] 或 [`VecDeque`]，因为
/// 基于数组的容器（用来存放一批值的类型）通常更快，
/// 更省内存，也能更好地利用 CPU 缓存（CPU 里取数据很快的小块存储）。
///
/// [`Vec`]: crate::vec::Vec
/// [`VecDeque`]: super::vec_deque::VecDeque
#[stable(feature = "rust1", since = "1.0.0")]
#[cfg_attr(not(test), rustc_diagnostic_item = "LinkedList")]
#[rustc_insignificant_dtor]
pub struct LinkedList<
    T,
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")] A: Allocator = Global,
> {
    head: Option<NonNull<Node<T>>>,
    tail: Option<NonNull<Node<T>>>,
    len: usize,
    alloc: A,
    marker: PhantomData<Box<Node<T>, A>>,
}

struct Node<T> {
    next: Option<NonNull<Node<T>>>,
    prev: Option<NonNull<Node<T>>>,
    element: T,
}

/// 遍历 `LinkedList` 中元素的迭代器（逐个提供元素的工具）。
///
/// 这个 `struct` 是由 [`LinkedList::iter()`] 创建的。更多内容请看它的
/// 文档。
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct Iter<'a, T: 'a> {
    head: Option<NonNull<Node<T>>>,
    tail: Option<NonNull<Node<T>>>,
    len: usize,
    marker: PhantomData<&'a Node<T>>,
}

#[stable(feature = "collection_debug", since = "1.17.0")]
impl<T: fmt::Debug> fmt::Debug for Iter<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Iter")
            .field(&*mem::ManuallyDrop::new(LinkedList {
                head: self.head,
                tail: self.tail,
                len: self.len,
                alloc: Global,
                marker: PhantomData,
            }))
            .field(&self.len)
            .finish()
    }
}

// FIXME(#26925) Remove in favor of `#[derive(Clone)]`
#[stable(feature = "rust1", since = "1.0.0")]
impl<T> Clone for Iter<'_, T> {
    fn clone(&self) -> Self {
        Iter { ..*self }
    }
}

/// 可变地遍历 `LinkedList` 中元素的迭代器（遍历时可以修改元素）。
///
/// 这个 `struct` 是由 [`LinkedList::iter_mut()`] 创建的。更多内容请看它的
/// 文档。
#[must_use = "iterators are lazy and do nothing unless consumed"]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct IterMut<'a, T: 'a> {
    head: Option<NonNull<Node<T>>>,
    tail: Option<NonNull<Node<T>>>,
    len: usize,
    marker: PhantomData<&'a mut Node<T>>,
}

#[stable(feature = "collection_debug", since = "1.17.0")]
impl<T: fmt::Debug> fmt::Debug for IterMut<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("IterMut")
            .field(&*mem::ManuallyDrop::new(LinkedList {
                head: self.head,
                tail: self.tail,
                len: self.len,
                alloc: Global,
                marker: PhantomData,
            }))
            .field(&self.len)
            .finish()
    }
}

/// 拥有 `LinkedList` 中元素的迭代器（元素归它所有，由它逐个交给你）。
///
/// 这个 `struct` 是由 [`LinkedList`] 的 [`into_iter`] 方法创建的，
/// 这个方法由 [`IntoIterator`] trait（规定怎样把东西变成迭代器的约定）提供。更多说明见该方法的文档。
///
/// [`into_iter`]: LinkedList::into_iter
#[derive(Clone)]
#[stable(feature = "rust1", since = "1.0.0")]
pub struct IntoIter<
    T,
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")] A: Allocator = Global,
> {
    list: LinkedList<T, A>,
}

#[stable(feature = "collection_debug", since = "1.17.0")]
impl<T: fmt::Debug, A: Allocator> fmt::Debug for IntoIter<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("IntoIter").field(&self.list).finish()
    }
}

impl<T, A: Allocator> IntoIter<T, A> {
    /// 返回底层分配器（负责申请和归还内存的部件）的引用。
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    #[inline]
    pub fn allocator(&self) -> &A {
        self.list.allocator()
    }
}

impl<T> Node<T> {
    fn new(element: T) -> Self {
        Node { next: None, prev: None, element }
    }

    fn into_element<A: Allocator>(self: Box<Self, A>) -> T {
        self.element
    }
}

// private methods
impl<T, A: Allocator> LinkedList<T, A> {
    /// 把给定的节点加到链表的最前面。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `node` 必须指向一个有效的自有节点（由你负责释放），并且它是用链表的分配器分配的。
    #[inline]
    unsafe fn push_front_node(&mut self, node: NonNull<Node<T>>) {
        // SAFETY: This method takes care not to create mutable references to
        // whole nodes, to maintain validity of aliasing pointers into `element`.
        unsafe {
            (*node.as_ptr()).next = self.head;
            (*node.as_ptr()).prev = None;
            let node = Some(node);

            match self.head {
                None => self.tail = node,
                // Not creating new mutable (unique!) references overlapping `element`.
                Some(head) => (*head.as_ptr()).prev = node,
            }

            self.head = node;
            self.len += 1;
        }
    }

    /// 移除并返回链表最前面的节点。
    #[inline]
    fn pop_front_node(&mut self) -> Option<Box<Node<T>, &A>> {
        // SAFETY: This method takes care not to create mutable references to
        // whole nodes, to maintain validity of aliasing pointers into `element`.
        self.head.map(|node| unsafe {
            let node = Box::from_raw_in(node.as_ptr(), &self.alloc);
            self.head = node.next;

            match self.head {
                None => self.tail = None,
                // Not creating new mutable (unique!) references overlapping `element`.
                Some(head) => (*head.as_ptr()).prev = None,
            }

            self.len -= 1;
            node
        })
    }

    /// 把给定的节点加到链表的最后面。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// `node` 必须指向一个有效的自有节点（由你负责释放），并且它是用链表的分配器分配的。
    #[inline]
    unsafe fn push_back_node(&mut self, node: NonNull<Node<T>>) {
        // SAFETY: This method takes care not to create mutable references to
        // whole nodes, to maintain validity of aliasing pointers into `element`.
        unsafe {
            (*node.as_ptr()).next = None;
            (*node.as_ptr()).prev = self.tail;
            let node = Some(node);

            match self.tail {
                None => self.head = node,
                // Not creating new mutable (unique!) references overlapping `element`.
                Some(tail) => (*tail.as_ptr()).next = node,
            }

            self.tail = node;
            self.len += 1;
        }
    }

    /// 移除并返回链表最后面的节点。
    #[inline]
    fn pop_back_node(&mut self) -> Option<Box<Node<T>, &A>> {
        // SAFETY: This method takes care not to create mutable references to
        // whole nodes, to maintain validity of aliasing pointers into `element`.
        self.tail.map(|node| unsafe {
            let node = Box::from_raw_in(node.as_ptr(), &self.alloc);
            self.tail = node.prev;

            match self.tail {
                None => self.head = None,
                // Not creating new mutable (unique!) references overlapping `element`.
                Some(tail) => (*tail.as_ptr()).next = None,
            }

            self.len -= 1;
            node
        })
    }

    /// 把指定的节点从当前链表中摘下来。
    ///
    /// 这个方法会小心地不创建指向 `element` 的可变引用，
    /// 以保证别名指针（和别的指针指向同一个地方的指针）一直有效。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// 传入的节点必须属于当前链表。
    #[inline]
    unsafe fn unlink_node(&mut self, mut node: NonNull<Node<T>>) {
        // SAFETY: This is ours now, we can create a &mut.
        let node = unsafe { node.as_mut() };

        // Not creating new mutable (unique!) references overlapping `element`.
        match node.prev {
            // SAFETY: `prev` is a live node in this list.
            Some(prev) => unsafe { (*prev.as_ptr()).next = node.next },
            // this node is the head node
            None => self.head = node.next,
        };

        match node.next {
            // SAFETY: `next` is a live node in this list.
            Some(next) => unsafe { (*next.as_ptr()).prev = node.prev },
            // this node is the tail node
            None => self.tail = node.prev,
        };

        self.len -= 1;
    }

    /// 把一连串节点接到两个已有节点之间。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * 传入的节点必须属于这两个已有的链表。
    /// * `splice_length` 必须正好等于 `splice_start` 和 `splice_end` 之间的节点数（两端都算在内）。
    /// * `splice_start` 和 `splice_end` 必须在同一个链表里，而且 `splice_start` 必须排在 `splice_end` 前面。
    /// * 如果 `existing_prev` 是 `None`，那么 `existing_next` 必须是 `self` 的头节点。
    ///   如果 `existing_next` 是 `None`，那么 `existing_prev` 必须是 `self` 的尾节点。
    ///   在其他情况下，`existing_prev` 必须是 `self` 中 `existing_next` 的前一个节点。
    #[inline]
    unsafe fn splice_nodes(
        &mut self,
        existing_prev: Option<NonNull<Node<T>>>,
        existing_next: Option<NonNull<Node<T>>>,
        mut splice_start: NonNull<Node<T>>,
        mut splice_end: NonNull<Node<T>>,
        splice_length: usize,
    ) {
        // This method takes care not to create multiple mutable references to whole nodes at the same time,
        // to maintain validity of aliasing pointers into `element`.
        if let Some(mut existing_prev) = existing_prev {
            // SAFETY: `existing_prev` points to a live node owned by `self`, which don't have any other mutable references.
            unsafe {
                existing_prev.as_mut().next = Some(splice_start);
            }
        } else {
            self.head = Some(splice_start);
        }
        if let Some(mut existing_next) = existing_next {
            // SAFETY: `existing_next` points to a live node owned by `self`, which don't have any other mutable references.
            unsafe {
                existing_next.as_mut().prev = Some(splice_end);
            }
        } else {
            self.tail = Some(splice_end);
        }
        // SAFETY: This method takes care not to create multiple mutable references to whole nodes at the same time,
        // to maintain validity of aliasing pointers into `element`.
        unsafe {
            splice_start.as_mut().prev = existing_prev;
            splice_end.as_mut().next = existing_next;
        }

        self.len += splice_length;
    }

    /// 把链表里的所有节点都取下来，变成一连串节点。
    #[inline]
    fn detach_all_nodes(mut self) -> Option<(NonNull<Node<T>>, NonNull<Node<T>>, usize)> {
        let head = self.head.take();
        let tail = self.tail.take();
        let len = mem::replace(&mut self.len, 0);
        if let Some(head) = head {
            // SAFETY: In a LinkedList, either both the head and tail are None because
            // the list is empty, or both head and tail are Some because the list is populated.
            // Since we have verified the head is Some, we are sure the tail is Some too.
            let tail = unsafe { tail.unwrap_unchecked() };
            Some((head, tail, len))
        } else {
            None
        }
    }

    /// 在 `split_node` 之前把链表分开。
    ///
    /// `self` 保留 `split_node` 和它之后的所有节点，而返回的链表包含
    /// `split_node` 之前的所有节点。如果 `split_node` 是 `None`，那么所有节点都会被移到
    /// 返回的链表里，而 `self` 会变成空的。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * 如果 `split_node` 是 `Some`，它必须指向 `self` 中的一个节点。
    /// * 如果 `split_node` 是 `Some`，`at` 必须等于它在 `self` 中从 0 开始数的下标。
    #[inline]
    unsafe fn split_off_before_node(
        &mut self,
        split_node: Option<NonNull<Node<T>>>,
        at: usize,
    ) -> Self
    where
        A: AllocatorClone,
    {
        // The split node is the new head node of the second part
        if let Some(mut split_node) = split_node {
            let first_part_head;
            let first_part_tail;
            // SAFETY: `split_node` points to a live node in `self`, which don't have any other mutable references.
            unsafe {
                first_part_tail = split_node.as_mut().prev.take();
            }
            if let Some(mut tail) = first_part_tail {
                // SAFETY: `tail` is the live predecessor of `split_node`, which don't have any other mutable references.
                unsafe {
                    tail.as_mut().next = None;
                }
                first_part_head = self.head;
            } else {
                first_part_head = None;
            }

            let first_part = LinkedList {
                head: first_part_head,
                tail: first_part_tail,
                len: at,
                alloc: self.alloc.clone(),
                marker: PhantomData,
            };

            // Fix the head ptr of the second part
            self.head = Some(split_node);
            self.len -= at;

            first_part
        } else {
            mem::replace(self, LinkedList::new_in(self.alloc.clone()))
        }
    }

    /// 在 `split_node` 之后把链表分开。
    ///
    /// `self` 保留 `split_node` 和它之前的所有节点，而返回的链表包含
    /// `split_node` 之后的所有节点。如果 `split_node` 是 `None`，那么所有节点都会被移到
    /// 返回的链表里，而 `self` 会变成空的。
    ///
    /// # <a id="safety"></a>安全要求
    ///
    /// * 如果 `split_node` 是 `Some`，它必须指向 `self` 中的一个节点。
    /// * 如果 `split_node` 是 `Some`，`at` 必须等于它在 `self` 中从 0 开始数的下标加一。
    #[inline]
    unsafe fn split_off_after_node(
        &mut self,
        split_node: Option<NonNull<Node<T>>>,
        at: usize,
    ) -> Self
    where
        A: AllocatorClone,
    {
        // The split node is the new tail node of the first part and owns
        // the head of the second part.
        if let Some(mut split_node) = split_node {
            let second_part_head;
            let second_part_tail;
            // SAFETY: `split_node` points to a live node in `self`, which don't have any other mutable references.
            unsafe {
                second_part_head = split_node.as_mut().next.take();
            }
            if let Some(mut head) = second_part_head {
                // SAFETY: `head` is the live successor of `split_node`, which don't have any other mutable references.
                unsafe {
                    head.as_mut().prev = None;
                }
                second_part_tail = self.tail;
            } else {
                second_part_tail = None;
            }

            let second_part = LinkedList {
                head: second_part_head,
                tail: second_part_tail,
                len: self.len - at,
                alloc: self.alloc.clone(),
                marker: PhantomData,
            };

            // Fix the tail ptr of the first part
            self.tail = Some(split_node);
            self.len = at;

            second_part
        } else {
            mem::replace(self, LinkedList::new_in(self.alloc.clone()))
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> Default for LinkedList<T> {
    /// 创建一个空的 `LinkedList<T>`。
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl<T> LinkedList<T> {
    /// 创建一个空的 `LinkedList`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let list: LinkedList<u32> = LinkedList::new();
    /// ```
    #[inline]
    #[rustc_const_stable(feature = "const_linked_list_new", since = "1.39.0")]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[must_use]
    pub const fn new() -> Self {
        LinkedList { head: None, tail: None, len: 0, alloc: Global, marker: PhantomData }
    }

    /// 把 `other` 中的所有元素移到本链表的末尾。
    ///
    /// 这会复用 `other` 中的所有节点，并把它们移到 `self` 中。操作之后，
    /// `other` 会变成空的。
    ///
    /// 这个操作应该只需 *O*(1) 时间和 *O*(1) 内存（即耗时和额外内存都是固定的，不随链表长度变化）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut list1 = LinkedList::new();
    /// list1.push_back('a');
    ///
    /// let mut list2 = LinkedList::new();
    /// list2.push_back('b');
    /// list2.push_back('c');
    ///
    /// list1.append(&mut list2);
    ///
    /// let mut iter = list1.iter();
    /// assert_eq!(iter.next(), Some(&'a'));
    /// assert_eq!(iter.next(), Some(&'b'));
    /// assert_eq!(iter.next(), Some(&'c'));
    /// assert!(iter.next().is_none());
    ///
    /// assert!(list2.is_empty());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn append(&mut self, other: &mut Self) {
        match self.tail {
            None => mem::swap(self, other),
            Some(mut tail) => {
                if let Some(mut other_head) = other.head.take() {
                    // SAFETY: `as_mut` is okay here because we have exclusive
                    // access to the entirety of both lists.
                    unsafe {
                        tail.as_mut().next = Some(other_head);
                        other_head.as_mut().prev = Some(tail);
                    }

                    self.tail = other.tail.take();
                    self.len += mem::replace(&mut other.len, 0);
                }
            }
        }
    }
}

impl<T, A: Allocator> LinkedList<T, A> {
    /// 构造一个空的 `LinkedList<T, A>`。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::alloc::System;
    /// use std::collections::LinkedList;
    ///
    /// let list: LinkedList<i32, System> = LinkedList::new_in(System);
    /// ```
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub const fn new_in(alloc: A) -> Self {
        LinkedList { head: None, tail: None, len: 0, alloc, marker: PhantomData }
    }

    /// 返回底层分配器（负责申请和归还内存的部件）的引用。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(allocator_ext)]
    ///
    /// use std::alloc::System;
    /// use std::collections::LinkedList;
    ///
    /// let list: LinkedList<i32, System> = LinkedList::new_in(System);
    /// let _alloc: &System = list.allocator();
    /// ```
    #[inline]
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")]
    pub const fn allocator(&self) -> &A {
        &self.alloc
    }

    /// 提供一个从前往后遍历的迭代器（逐个给出元素的工具）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut list: LinkedList<u32> = LinkedList::new();
    ///
    /// list.push_back(0);
    /// list.push_back(1);
    /// list.push_back(2);
    ///
    /// let mut iter = list.iter();
    /// assert_eq!(iter.next(), Some(&0));
    /// assert_eq!(iter.next(), Some(&1));
    /// assert_eq!(iter.next(), Some(&2));
    /// assert_eq!(iter.next(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn iter(&self) -> Iter<'_, T> {
        Iter { head: self.head, tail: self.tail, len: self.len, marker: PhantomData }
    }

    /// 提供一个从前往后遍历的迭代器，给出的是可变引用（通过它可以修改元素）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut list: LinkedList<u32> = LinkedList::new();
    ///
    /// list.push_back(0);
    /// list.push_back(1);
    /// list.push_back(2);
    ///
    /// for element in list.iter_mut() {
    ///     *element += 10;
    /// }
    ///
    /// let mut iter = list.iter();
    /// assert_eq!(iter.next(), Some(&10));
    /// assert_eq!(iter.next(), Some(&11));
    /// assert_eq!(iter.next(), Some(&12));
    /// assert_eq!(iter.next(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn iter_mut(&mut self) -> IterMut<'_, T> {
        IterMut { head: self.head, tail: self.tail, len: self.len, marker: PhantomData }
    }

    /// 提供一个指向最前面元素的游标。
    ///
    /// 如果链表是空的，游标会指向“幽灵”非元素（一个并不真实存在的假想位置）。
    #[inline]
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn cursor_front(&self) -> Cursor<'_, T, A> {
        Cursor { index: 0, current: self.head, list: self }
    }

    /// 提供一个指向最前面元素的游标，它带有编辑操作。
    ///
    /// 如果链表是空的，游标会指向“幽灵”非元素（一个并不真实存在的假想位置）。
    #[inline]
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn cursor_front_mut(&mut self) -> CursorMut<'_, T, A> {
        CursorMut { index: 0, current: self.head, list: self }
    }

    /// 提供一个指向最后面元素的游标。
    ///
    /// 如果链表是空的，游标会指向“幽灵”非元素（一个并不真实存在的假想位置）。
    #[inline]
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn cursor_back(&self) -> Cursor<'_, T, A> {
        Cursor { index: self.len.saturating_sub(1), current: self.tail, list: self }
    }

    /// 提供一个指向最后面元素的游标，它带有编辑操作。
    ///
    /// 如果链表是空的，游标会指向“幽灵”非元素（一个并不真实存在的假想位置）。
    #[inline]
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn cursor_back_mut(&mut self) -> CursorMut<'_, T, A> {
        CursorMut { index: self.len.saturating_sub(1), current: self.tail, list: self }
    }

    /// 如果 `LinkedList` 是空的，就返回 `true`。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut dl = LinkedList::new();
    /// assert!(dl.is_empty());
    ///
    /// dl.push_front("foo");
    /// assert!(!dl.is_empty());
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_linked_list_len", since = "1.101.0")]
    pub const fn is_empty(&self) -> bool {
        self.head.is_none()
    }

    /// 返回 `LinkedList` 的长度。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut dl = LinkedList::new();
    ///
    /// dl.push_front(2);
    /// assert_eq!(dl.len(), 1);
    ///
    /// dl.push_front(1);
    /// assert_eq!(dl.len(), 2);
    ///
    /// dl.push_back(3);
    /// assert_eq!(dl.len(), 3);
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_const_stable(feature = "const_linked_list_len", since = "1.101.0")]
    #[rustc_confusables("length", "size")]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// 移除 `LinkedList` 中的所有元素。
    ///
    /// 这个操作应该只需 *O*(*n*) 时间（即耗时和链表长度成正比）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut dl = LinkedList::new();
    ///
    /// dl.push_front(2);
    /// dl.push_front(1);
    /// assert_eq!(dl.len(), 2);
    /// assert_eq!(dl.front(), Some(&1));
    ///
    /// dl.clear();
    /// assert_eq!(dl.len(), 0);
    /// assert_eq!(dl.front(), None);
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn clear(&mut self) {
        // We need to drop the nodes while keeping self.alloc
        // We can do this by moving (head, tail, len) into a new list that borrows self.alloc
        drop(LinkedList {
            head: self.head.take(),
            tail: self.tail.take(),
            len: mem::take(&mut self.len),
            alloc: &self.alloc,
            marker: PhantomData,
        });
    }

    /// 返回 `true` 的情况是：`LinkedList` 中含有等于
    /// 给定值的元素。
    ///
    /// 这个操作应该以线性方式耗时，即 *O*(*n*) 时间（元素越多，花的时间按同样倍数增加）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut list: LinkedList<u32> = LinkedList::new();
    ///
    /// list.push_back(0);
    /// list.push_back(1);
    /// list.push_back(2);
    ///
    /// assert_eq!(list.contains(&0), true);
    /// assert_eq!(list.contains(&10), false);
    /// ```
    #[stable(feature = "linked_list_contains", since = "1.12.0")]
    pub fn contains(&self, x: &T) -> bool
    where
        T: PartialEq<T>,
    {
        self.iter().any(|e| e == x)
    }

    /// 返回最前面元素的引用；如果返回的是 `None`，说明链表是
    /// 空的。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut dl = LinkedList::new();
    /// assert_eq!(dl.front(), None);
    ///
    /// dl.push_front(1);
    /// assert_eq!(dl.front(), Some(&1));
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_confusables("first")]
    pub fn front(&self) -> Option<&T> {
        // SAFETY: `self` is immutable borrowed, so the head node can be immutable borrowed as well.
        unsafe { self.head.as_ref().map(|node| &node.as_ref().element) }
    }

    /// 返回指向最前面元素的可变引用（通过它可以修改元素）；如果返回的是 `None`，说明链表
    /// 是空的。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut dl = LinkedList::new();
    /// assert_eq!(dl.front(), None);
    ///
    /// dl.push_front(1);
    /// assert_eq!(dl.front(), Some(&1));
    ///
    /// match dl.front_mut() {
    ///     None => {},
    ///     Some(x) => *x = 5,
    /// }
    /// assert_eq!(dl.front(), Some(&5));
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn front_mut(&mut self) -> Option<&mut T> {
        // SAFETY: `self` is mutable borrowed, so the head node can be mutable borrowed as well.
        unsafe { self.head.as_mut().map(|node| &mut node.as_mut().element) }
    }

    /// 返回最后面元素的引用；如果返回的是 `None`，说明链表是
    /// 空的。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut dl = LinkedList::new();
    /// assert_eq!(dl.back(), None);
    ///
    /// dl.push_back(1);
    /// assert_eq!(dl.back(), Some(&1));
    /// ```
    #[inline]
    #[must_use]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn back(&self) -> Option<&T> {
        // SAFETY: `self` is immutable borrowed, so the tail node can be immutable borrowed as well.
        unsafe { self.tail.as_ref().map(|node| &node.as_ref().element) }
    }

    /// 返回指向最后面元素的可变引用（通过它可以修改元素）；如果返回的是 `None`，说明链表
    /// 是空的。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut dl = LinkedList::new();
    /// assert_eq!(dl.back(), None);
    ///
    /// dl.push_back(1);
    /// assert_eq!(dl.back(), Some(&1));
    ///
    /// match dl.back_mut() {
    ///     None => {},
    ///     Some(x) => *x = 5,
    /// }
    /// assert_eq!(dl.back(), Some(&5));
    /// ```
    #[inline]
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn back_mut(&mut self) -> Option<&mut T> {
        // SAFETY: `self` is mutable borrowed, so the tail node can be mutable borrowed as well.
        unsafe { self.tail.as_mut().map(|node| &mut node.as_mut().element) }
    }

    /// 在链表最前面添加一个元素。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut dl = LinkedList::new();
    ///
    /// dl.push_front(2);
    /// assert_eq!(dl.front().unwrap(), &2);
    ///
    /// dl.push_front(1);
    /// assert_eq!(dl.front().unwrap(), &1);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn push_front(&mut self, elt: T) {
        let _ = self.push_front_mut(elt);
    }

    /// 在链表最前面添加一个元素，并返回指向它的引用。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut dl = LinkedList::from([1, 2, 3]);
    ///
    /// let ptr = dl.push_front_mut(2);
    /// *ptr += 4;
    /// assert_eq!(dl.front().unwrap(), &6);
    /// ```
    #[stable(feature = "push_mut", since = "1.95.0")]
    #[must_use = "if you don't need a reference to the value, use `LinkedList::push_front` instead"]
    pub fn push_front_mut(&mut self, elt: T) -> &mut T {
        let mut node =
            Box::into_non_null_with_allocator(Box::new_in(Node::new(elt), &self.alloc)).0;
        // SAFETY: node is a unique pointer to a node in self.alloc
        unsafe {
            self.push_front_node(node);
            &mut node.as_mut().element
        }
    }

    /// 移除第一个元素并返回它；如果返回的是 `None`，说明链表是
    /// 空的。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut d = LinkedList::new();
    /// assert_eq!(d.pop_front(), None);
    ///
    /// d.push_front(1);
    /// d.push_front(3);
    /// assert_eq!(d.pop_front(), Some(3));
    /// assert_eq!(d.pop_front(), Some(1));
    /// assert_eq!(d.pop_front(), None);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn pop_front(&mut self) -> Option<T> {
        self.pop_front_node().map(Node::into_element)
    }

    /// 在链表最后面添加一个元素。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut d = LinkedList::new();
    /// d.push_back(1);
    /// d.push_back(3);
    /// assert_eq!(3, *d.back().unwrap());
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    #[rustc_confusables("push", "append")]
    pub fn push_back(&mut self, elt: T) {
        let _ = self.push_back_mut(elt);
    }

    /// 在链表最后面添加一个元素，并返回指向它的引用（借用它来访问或修改，不会把它从链表里拿走）。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut dl = LinkedList::from([1, 2, 3]);
    ///
    /// let ptr = dl.push_back_mut(2);
    /// *ptr += 4;
    /// assert_eq!(dl.back().unwrap(), &6);
    /// ```
    #[stable(feature = "push_mut", since = "1.95.0")]
    #[must_use = "if you don't need a reference to the value, use `LinkedList::push_back` instead"]
    pub fn push_back_mut(&mut self, elt: T) -> &mut T {
        let mut node =
            Box::into_non_null_with_allocator(Box::new_in(Node::new(elt), &self.alloc)).0;
        // SAFETY: node is a unique pointer to a node in self.alloc
        unsafe {
            self.push_back_node(node);
            &mut node.as_mut().element
        }
    }

    /// 移除链表的最后一个元素并返回它；如果返回的是 `None`，说明链表
    /// 是空的。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut d = LinkedList::new();
    /// assert_eq!(d.pop_back(), None);
    /// d.push_back(1);
    /// d.push_back(3);
    /// assert_eq!(d.pop_back(), Some(3));
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn pop_back(&mut self) -> Option<T> {
        self.pop_back_node().map(Node::into_element)
    }

    /// 在给定的下标（元素在链表中的位置编号）处把链表分成两部分。返回给定下标之后的全部元素，
    /// 包括该下标处的元素。
    ///
    /// 这个操作应该只需 *O*(*n*) 时间（即耗时和链表长度成正比）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    ///
    /// 如果 `at > len`，就会发生 panic（程序遇到错误而中止当前操作）。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut d = LinkedList::new();
    ///
    /// d.push_front(1);
    /// d.push_front(2);
    /// d.push_front(3);
    ///
    /// let mut split = d.split_off(2);
    ///
    /// assert_eq!(split.pop_front(), Some(1));
    /// assert_eq!(split.pop_front(), None);
    /// ```
    #[stable(feature = "rust1", since = "1.0.0")]
    pub fn split_off(&mut self, at: usize) -> LinkedList<T, A>
    where
        A: AllocatorClone,
    {
        let len = self.len();
        assert!(at <= len, "Cannot split off at a nonexistent index");
        if at == 0 {
            return mem::replace(self, Self::new_in(self.alloc.clone()));
        } else if at == len {
            return Self::new_in(self.alloc.clone());
        }

        // Below, we iterate towards the `i-1`th node, either from the start or the end,
        // depending on which would be faster.
        let split_node = if at - 1 <= len - 1 - (at - 1) {
            let mut iter = self.iter_mut();
            // instead of skipping using .skip() (which creates a new struct),
            // we skip manually so we can access the head field without
            // depending on implementation details of Skip
            for _ in 0..at - 1 {
                iter.next();
            }
            iter.head
        } else {
            // better off starting from the end
            let mut iter = self.iter_mut();
            for _ in 0..len - 1 - (at - 1) {
                iter.next_back();
            }
            iter.tail
        };
        // SAFETY: `split_node` is a valid node in `self`, and `at` is `index_of(split_node) + 1`.
        unsafe { self.split_off_after_node(split_node, at) }
    }

    /// 移除给定下标处的元素，并返回它。
    ///
    /// 这个操作应该只需 *O*(*n*) 时间（即耗时和链表长度成正比）。
    ///
    /// # <a id="panics"></a>可能引发 panic 的情况
    /// 如果 at >= len，就会 panic。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(linked_list_remove)]
    /// use std::collections::LinkedList;
    ///
    /// let mut d = LinkedList::new();
    ///
    /// d.push_front(1);
    /// d.push_front(2);
    /// d.push_front(3);
    ///
    /// assert_eq!(d.remove(1), 2);
    /// assert_eq!(d.remove(0), 3);
    /// assert_eq!(d.remove(0), 1);
    /// ```
    #[unstable(feature = "linked_list_remove", issue = "69210")]
    #[rustc_confusables("delete", "take")]
    pub fn remove(&mut self, at: usize) -> T {
        let len = self.len();
        assert!(at < len, "Cannot remove at an index outside of the list bounds");

        // Below, we iterate towards the node at the given index, either from
        // the start or the end, depending on which would be faster.
        let offset_from_end = len - at - 1;
        if at <= offset_from_end {
            let mut cursor = self.cursor_front_mut();
            for _ in 0..at {
                cursor.move_next();
            }
            cursor.remove_current().unwrap()
        } else {
            let mut cursor = self.cursor_back_mut();
            for _ in 0..offset_from_end {
                cursor.move_prev();
            }
            cursor.remove_current().unwrap()
        }
    }

    /// 只保留判断函数（predicate，用来判断元素是否该留下的函数）指定的元素。
    ///
    /// 换句话说，就是移除所有让 `f(&mut e)` 返回 false 的元素 `e`。
    /// 这个方法会直接在原来的链表上修改（不另建新链表），按原来的顺序把每个元素恰好访问一次，
    /// 并保持保留下来的元素的先后顺序。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// ```
    /// #![feature(linked_list_retain)]
    /// use std::collections::LinkedList;
    ///
    /// let mut d = LinkedList::new();
    ///
    /// d.push_front(1);
    /// d.push_front(2);
    /// d.push_front(3);
    ///
    /// d.retain(|&mut x| x % 2 == 0);
    ///
    /// assert_eq!(d.pop_front(), Some(2));
    /// assert_eq!(d.pop_front(), None);
    /// ```
    ///
    /// 因为每个元素都会按原来的顺序被恰好访问一次，
    /// 所以可以借助外部状态（比如方法外面的变量）来决定保留哪些元素。
    ///
    /// ```
    /// #![feature(linked_list_retain)]
    /// use std::collections::LinkedList;
    ///
    /// let mut d = LinkedList::new();
    ///
    /// d.push_front(1);
    /// d.push_front(2);
    /// d.push_front(3);
    ///
    /// let keep = [false, true, false];
    /// let mut iter = keep.iter();
    /// d.retain(|_| *iter.next().unwrap());
    /// assert_eq!(d.pop_front(), Some(2));
    /// assert_eq!(d.pop_front(), None);
    /// ```
    #[unstable(feature = "linked_list_retain", issue = "114135")]
    pub fn retain<F>(&mut self, mut f: F)
    where
        F: FnMut(&mut T) -> bool,
    {
        let mut cursor = self.cursor_front_mut();
        while let Some(node) = cursor.current() {
            if !f(node) {
                cursor.remove_current().unwrap();
            } else {
                cursor.move_next();
            }
        }
    }

    /// 创建一个迭代器（逐个给出元素的工具），它用一个闭包（传进去的小函数）来判断某个元素该不该移除。
    ///
    /// 如果闭包返回 `true`，这个元素就会从链表中移除，并
    /// 交给迭代器。如果闭包返回 `false`，或者闭包发生了 panic，这个元素会留在
    /// 链表里，不会被交给迭代器。
    ///
    /// 如果返回的 `ExtractIf` 还没用完，比如它还没开始迭代就被丢弃了，
    /// 或者迭代到一半就提前停了，那么剩下的元素都会留在链表里。
    /// 如果你不需要用返回的迭代器，可以写成 `extract_if().for_each(drop)`。
    ///
    /// 这个迭代器还让你能在闭包里修改每个元素的值，
    /// 不管你决定保留还是移除它。
    ///
    /// # <a id="examples"></a>示例
    ///
    /// 把一个链表拆成偶数和奇数两部分，并且复用原来的链表：
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let mut numbers: LinkedList<u32> = LinkedList::new();
    /// numbers.extend(&[1, 2, 3, 4, 5, 6, 8, 9, 11, 13, 14, 15]);
    ///
    /// let evens = numbers.extract_if(|x| *x % 2 == 0).collect::<LinkedList<_>>();
    /// let odds = numbers;
    ///
    /// assert_eq!(evens.into_iter().collect::<Vec<_>>(), vec![2, 4, 6, 8, 14]);
    /// assert_eq!(odds.into_iter().collect::<Vec<_>>(), vec![1, 3, 5, 9, 11, 13, 15]);
    /// ```
    #[stable(feature = "extract_if", since = "1.87.0")]
    pub fn extract_if<F>(&mut self, filter: F) -> ExtractIf<'_, T, F, A>
    where
        F: FnMut(&mut T) -> bool,
    {
        // avoid borrow issues.
        let it = self.head;
        let old_len = self.len;

        ExtractIf { list: self, it, pred: filter, idx: 0, old_len }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<#[may_dangle] T, A: Allocator> Drop for LinkedList<T, A> {
    fn drop(&mut self) {
        struct DropGuard<'a, T, A: Allocator>(&'a mut LinkedList<T, A>);

        impl<'a, T, A: Allocator> Drop for DropGuard<'a, T, A> {
            fn drop(&mut self) {
                // Continue the same loop we do below. This only runs when a destructor has
                // panicked. If another one panics this will abort.
                while self.0.pop_front_node().is_some() {}
            }
        }

        // Wrap self so that if a destructor panics, we can try to keep looping
        let guard = DropGuard(self);
        while guard.0.pop_front_node().is_some() {}
        mem::forget(guard);
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    #[inline]
    fn next(&mut self) -> Option<&'a T> {
        if self.len == 0 {
            return None;
        }
        // SAFETY: When `len > 0`, `head` and `tail` are guaranteed to be `Some`.
        // The lifetime of the returned reference is bound to the lifetime of the iterator,
        // which is valid because the iterator holds a reference to the list.
        Some(unsafe {
            // Need an unbound lifetime to get 'a
            let node = &*self.head.unwrap_unchecked().as_ptr();
            self.len -= 1;
            self.head = node.next;
            &node.element
        })
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.len, Some(self.len))
    }

    #[inline]
    fn last(mut self) -> Option<&'a T> {
        self.next_back()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T> DoubleEndedIterator for Iter<'a, T> {
    #[inline]
    fn next_back(&mut self) -> Option<&'a T> {
        if self.len == 0 {
            return None;
        }
        // SAFETY: When `len > 0`, `head` and `tail` are guaranteed to be `Some`.
        // The lifetime of the returned reference is bound to the lifetime of the iterator,
        // which is valid because the iterator holds a reference to the list.
        Some(unsafe {
            // Need an unbound lifetime to get 'a
            let node = &*self.tail.unwrap_unchecked().as_ptr();
            self.len -= 1;
            self.tail = node.prev;
            &node.element
        })
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> ExactSizeIterator for Iter<'_, T> {}

#[stable(feature = "fused", since = "1.26.0")]
impl<T> FusedIterator for Iter<'_, T> {}

#[unstable(feature = "trusted_len", issue = "37572")]
unsafe impl<T> TrustedLen for Iter<'_, T> {}

#[stable(feature = "default_iters", since = "1.70.0")]
impl<T> Default for Iter<'_, T> {
    /// 创建一个空的 `linked_list::Iter`。
    ///
    /// ```
    /// # use std::collections::linked_list;
    /// let iter: linked_list::Iter<'_, u8> = Default::default();
    /// assert_eq!(iter.len(), 0);
    /// ```
    fn default() -> Self {
        Iter { head: None, tail: None, len: 0, marker: Default::default() }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = &'a mut T;

    #[inline]
    fn next(&mut self) -> Option<&'a mut T> {
        if self.len == 0 {
            return None;
        }
        // SAFETY: When `len > 0`, `head` and `tail` are guaranteed to be `Some`.
        // The lifetime of the returned reference is bound to the lifetime of the iterator,
        // which is valid because the iterator holds a reference to the list.
        Some(unsafe {
            // Need an unbound lifetime to get 'a
            let node = &mut *self.head.unwrap_unchecked().as_ptr();
            self.len -= 1;
            self.head = node.next;
            &mut node.element
        })
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.len, Some(self.len))
    }

    #[inline]
    fn last(mut self) -> Option<&'a mut T> {
        self.next_back()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T> DoubleEndedIterator for IterMut<'a, T> {
    #[inline]
    fn next_back(&mut self) -> Option<&'a mut T> {
        if self.len == 0 {
            return None;
        }
        // SAFETY: When `len > 0`, `head` and `tail` are guaranteed to be `Some`.
        // The lifetime of the returned reference is bound to the lifetime of the iterator,
        // which is valid because the iterator holds a reference to the list.
        Some(unsafe {
            // Need an unbound lifetime to get 'a
            let node = &mut *self.tail.unwrap_unchecked().as_ptr();
            self.len -= 1;
            self.tail = node.prev;
            &mut node.element
        })
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> ExactSizeIterator for IterMut<'_, T> {}

#[stable(feature = "fused", since = "1.26.0")]
impl<T> FusedIterator for IterMut<'_, T> {}

#[unstable(feature = "trusted_len", issue = "37572")]
unsafe impl<T> TrustedLen for IterMut<'_, T> {}

#[stable(feature = "default_iters", since = "1.70.0")]
impl<T> Default for IterMut<'_, T> {
    fn default() -> Self {
        IterMut { head: None, tail: None, len: 0, marker: Default::default() }
    }
}

/// 一个用来遍历 `LinkedList` 的游标（在链表里移动、记录当前位置的标记）。
///
/// `Cursor` 很像迭代器（逐个给出元素的工具），区别是它可以自由地来回移动。
///
/// 游标总是停在链表中两个元素之间，并且按逻辑上的环形方式（把链表看作首尾相接的环）计算下标（位置编号）。
/// 为了做到这一点，有一个“幽灵”非元素（一个并不真实存在的假想位置），它交出 `None`，位置在
/// 链表的头和尾之间。
///
/// 刚创建时，游标从链表的最前面开始；如果链表是空的，则从“幽灵”非元素开始。
#[unstable(feature = "linked_list_cursors", issue = "58533")]
pub struct Cursor<
    'a,
    T: 'a,
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")] A: Allocator = Global,
> {
    index: usize,
    current: Option<NonNull<Node<T>>>,
    list: &'a LinkedList<T, A>,
}

#[unstable(feature = "linked_list_cursors", issue = "58533")]
impl<T, A: Allocator> Clone for Cursor<'_, T, A> {
    fn clone(&self) -> Self {
        let Cursor { index, current, list } = *self;
        Cursor { index, current, list }
    }
}

#[unstable(feature = "linked_list_cursors", issue = "58533")]
impl<T: fmt::Debug, A: Allocator> fmt::Debug for Cursor<'_, T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Cursor").field(&self.list).field(&self.index()).finish()
    }
}

/// 一个用来遍历 `LinkedList`、并且带有编辑操作的游标。
///
/// `Cursor` 很像迭代器（逐个给出元素的工具），区别是它可以自由地来回移动，而且可以
/// 在迭代过程中安全地修改链表。这是因为游标交出的引用（借来使用元素、不把它拿走的方式），
/// 它们的生命周期（引用还能使用多久）绑定在游标自己的生命周期上，而不只是绑定在底层链表上。这意味着
/// 游标一次不能同时交出多个元素。
///
/// 游标总是停在链表中两个元素之间，并且按逻辑上的环形方式（把链表看作首尾相接的环）计算下标。
/// 为了做到这一点，有一个“幽灵”非元素，它交出 `None`，位置在
/// 链表的头和尾之间。
#[unstable(feature = "linked_list_cursors", issue = "58533")]
pub struct CursorMut<
    'a,
    T: 'a,
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")] A: Allocator = Global,
> {
    index: usize,
    current: Option<NonNull<Node<T>>>,
    list: &'a mut LinkedList<T, A>,
}

#[unstable(feature = "linked_list_cursors", issue = "58533")]
impl<T: fmt::Debug, A: Allocator> fmt::Debug for CursorMut<'_, T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("CursorMut").field(&self.list).field(&self.index()).finish()
    }
}

impl<'a, T, A: Allocator> Cursor<'a, T, A> {
    /// 返回游标当前位置在 `LinkedList` 中的下标。
    ///
    /// 如果游标当前指向的是“幽灵”非元素，这个方法返回的就是 `None`，而不是
    /// 一个下标。
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn index(&self) -> Option<usize> {
        let _ = self.current?;
        Some(self.index)
    }

    /// 把游标移到 `LinkedList` 中的下一个元素上。
    ///
    /// 如果游标正指向“幽灵”非元素，这个方法会把它移到
    /// `LinkedList` 中的第一个元素上。如果游标正指向
    /// `LinkedList` 中的最后一个元素，这个方法会把它移到“幽灵”非元素上。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn move_next(&mut self) {
        match self.current.take() {
            // We had no current element; the cursor was sitting at the start position
            // Next element should be the head of the list
            None => {
                self.current = self.list.head;
                self.index = 0;
            }
            // We had a previous element, so let's go to its next
            // SAFETY: `current` is a pointer to a live node in `list`, which don't have mutable reference.
            Some(current) => unsafe {
                self.current = current.as_ref().next;
                self.index += 1;
            },
        }
    }

    /// 把游标移到 `LinkedList` 中的上一个元素上。
    ///
    /// 如果游标正指向“幽灵”非元素，这个方法会把它移到
    /// `LinkedList` 中的最后一个元素上。如果游标正指向
    /// `LinkedList` 中的第一个元素，这个方法会把它移到“幽灵”非元素上。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn move_prev(&mut self) {
        match self.current.take() {
            // No current. We're at the start of the list. Yield None and jump to the end.
            None => {
                self.current = self.list.tail;
                self.index = self.list.len().saturating_sub(1);
            }
            // Have a prev. Yield it and go to the previous element.
            // SAFETY: `current` is a pointer to a live node in `list`, which don't have mutable reference.
            Some(current) => unsafe {
                self.current = current.as_ref().prev;
                self.index = self.index.checked_sub(1).unwrap_or_else(|| self.list.len());
            },
        }
    }

    /// 返回一个引用（借来使用元素、不把它拿走的方式），它指向游标当前
    /// 所指的元素。
    ///
    /// 如果游标当前指向的是“幽灵”非元素，这个方法返回的就是 `None`，而不是
    /// 一个引用。
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn current(&self) -> Option<&'a T> {
        // SAFETY: If `self.current` is `Some`, then `current` is a pointer to a live node in `list`.
        unsafe { self.current.map(|current| &(*current.as_ptr()).element) }
    }

    /// 返回下一个元素的引用。
    ///
    /// 如果游标正指向“幽灵”非元素，这个方法返回
    /// `LinkedList` 中的第一个元素。如果游标正指向
    /// `LinkedList` 中的最后一个元素，这个方法返回 `None`。
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn peek_next(&self) -> Option<&'a T> {
        // SAFETY: If `self.current` is `Some`, then `current` is a pointer to a live node in `list`,
        // and `current` does not have mutable reference.
        // If `next` is `Some`, then we can get inner pointer which points at a live node in `list`.
        unsafe {
            let next = match self.current {
                None => self.list.head,
                Some(current) => current.as_ref().next,
            };
            next.map(|next| &(*next.as_ptr()).element)
        }
    }

    /// 返回上一个元素的引用。
    ///
    /// 如果游标正指向“幽灵”非元素，这个方法返回
    /// `LinkedList` 中的最后一个元素。如果游标正指向
    /// `LinkedList` 中的第一个元素，这个方法返回 `None`。
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn peek_prev(&self) -> Option<&'a T> {
        // SAFETY: If `self.current` is `Some`, then `current` is a pointer to a live node in `list`,
        // and `current` does not have mutable reference.
        // If `prev` is `Some`, then we can get inner pointer which points at a live node in `list`.
        unsafe {
            let prev = match self.current {
                None => self.list.tail,
                Some(current) => current.as_ref().prev,
            };
            prev.map(|prev| &(*prev.as_ptr()).element)
        }
    }

    /// 返回游标所属链表中最前面元素的引用，
    /// 链表为空时返回 None。
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    #[rustc_confusables("first")]
    pub fn front(&self) -> Option<&'a T> {
        self.list.front()
    }

    /// 返回游标所属链表中最后面元素的引用，
    /// 链表为空时返回 None。
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    #[rustc_confusables("last")]
    pub fn back(&self) -> Option<&'a T> {
        self.list.back()
    }

    /// 返回游标所属链表的引用。
    #[must_use]
    #[inline(always)]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn as_list(&self) -> &'a LinkedList<T, A> {
        self.list
    }
}

impl<'a, T, A: Allocator> CursorMut<'a, T, A> {
    /// 返回游标当前位置在 `LinkedList` 中的下标。
    ///
    /// 如果游标当前指向的是“幽灵”非元素，这个方法返回的就是 `None`，而不是
    /// 一个下标。
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn index(&self) -> Option<usize> {
        let _ = self.current?;
        Some(self.index)
    }

    /// 把游标移到 `LinkedList` 中的下一个元素上。
    ///
    /// 如果游标正指向“幽灵”非元素，这个方法会把它移到
    /// `LinkedList` 中的第一个元素上。如果游标正指向
    /// `LinkedList` 中的最后一个元素，这个方法会把它移到“幽灵”非元素上。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn move_next(&mut self) {
        match self.current.take() {
            // We had no current element; the cursor was sitting at the start position
            // Next element should be the head of the list
            None => {
                self.current = self.list.head;
                self.index = 0;
            }
            // We had a previous element, so let's go to its next
            // SAFETY: `current` is a pointer to a live node in `list`, which don't have mutable reference.
            Some(current) => unsafe {
                self.current = current.as_ref().next;
                self.index += 1;
            },
        }
    }

    /// 把游标移到 `LinkedList` 中的上一个元素上。
    ///
    /// 如果游标正指向“幽灵”非元素，这个方法会把它移到
    /// `LinkedList` 中的最后一个元素上。如果游标正指向
    /// `LinkedList` 中的第一个元素，这个方法会把它移到“幽灵”非元素上。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn move_prev(&mut self) {
        match self.current.take() {
            // No current. We're at the start of the list. Yield None and jump to the end.
            None => {
                self.current = self.list.tail;
                self.index = self.list.len().saturating_sub(1);
            }
            // Have a prev. Yield it and go to the previous element.
            // SAFETY: `current` is a pointer to a live node in `list`, which don't have mutable reference.
            Some(current) => unsafe {
                self.current = current.as_ref().prev;
                self.index = self.index.checked_sub(1).unwrap_or_else(|| self.list.len());
            },
        }
    }

    /// 返回一个引用（借来使用元素、不把它拿走的方式），它指向游标当前
    /// 所指的元素。
    ///
    /// 如果游标当前指向的是“幽灵”非元素，这个方法返回的就是 `None`，而不是
    /// 一个引用。
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn current(&mut self) -> Option<&mut T> {
        // SAFETY: If `self.current` is `Some`, then `current` is a pointer to a live node in `list`.
        unsafe { self.current.map(|current| &mut (*current.as_ptr()).element) }
    }

    /// 返回下一个元素的引用。
    ///
    /// 如果游标正指向“幽灵”非元素，这个方法返回
    /// `LinkedList` 中的第一个元素。如果游标正指向
    /// `LinkedList` 中的最后一个元素，这个方法返回 `None`。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn peek_next(&mut self) -> Option<&mut T> {
        // SAFETY: If `self.current` is `Some`, then `current` is a pointer to a live node in `list`,
        // and `current` does not have mutable reference.
        // If `next` is `Some`, then we can get inner pointer which points at a live node in `list`.
        unsafe {
            let next = match self.current {
                None => self.list.head,
                Some(current) => current.as_ref().next,
            };
            next.map(|next| &mut (*next.as_ptr()).element)
        }
    }

    /// 返回上一个元素的引用。
    ///
    /// 如果游标正指向“幽灵”非元素，这个方法返回
    /// `LinkedList` 中的最后一个元素。如果游标正指向
    /// `LinkedList` 中的第一个元素，这个方法返回 `None`。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn peek_prev(&mut self) -> Option<&mut T> {
        // SAFETY: If `self.current` is `Some`, then `current` is a pointer to a live node in `list`,
        // and `current` does not have mutable reference.
        // If `prev` is `Some`, then we can get inner pointer which points at a live node in `list`.
        unsafe {
            let prev = match self.current {
                None => self.list.tail,
                Some(current) => current.as_ref().prev,
            };
            prev.map(|prev| &mut (*prev.as_ptr()).element)
        }
    }

    /// 返回一个只读游标，它指向当前元素。
    ///
    /// 返回的 `Cursor` 的生命周期（引用还能使用多久）绑定在
    /// `CursorMut` 上。这意味着它不能比 `CursorMut` 存在得更久，而且在
    /// `Cursor` 还存在时，`CursorMut` 会被冻结（暂时不能修改）。
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn as_cursor(&self) -> Cursor<'_, T, A> {
        Cursor { list: self.list, current: self.current, index: self.index }
    }

    /// 返回游标所属链表的只读引用。
    ///
    /// 返回的引用的生命周期（引用还能使用多久）绑定在
    /// `CursorMut` 上。这意味着它不能比 `CursorMut` 存在得更久，而且在
    /// 这个引用还存在期间，`CursorMut` 会被冻结（暂时不能修改）。
    #[must_use]
    #[inline(always)]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn as_list(&self) -> &LinkedList<T, A> {
        self.list
    }
}

// Now the list editing operations

impl<'a, T> CursorMut<'a, T> {
    /// 把给定 `LinkedList` 中的元素插入到当前元素之后。
    ///
    /// 如果游标正指向“幽灵”非元素，那么这些新元素会
    /// 被插入到 `LinkedList` 的最前面。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn splice_after(&mut self, list: LinkedList<T>) {
        let Some((splice_head, splice_tail, splice_len)) = list.detach_all_nodes() else {
            return;
        };
        // SAFETY:
        // * If `self.current` is `Some`, then `node` is a pointer to a live node in `list`
        //   and don't have mutable reference.
        // * `self.current` (possible `None`) and `node_next` belong to `self.list`,
        //   while `splice_head` and `splice_tail` belong to `list`.
        // * `splice_len` is the length of the new nodes to be spliced in.
        // * `splice_head` and `splice_tail` are the head and tail of the new nodes to be spliced in.
        // * If `self.current` is `None`, then `node_next` is the head of the list.
        //   If `self.current` is `Some`, then `node_next` is the next node after `self.current`.
        unsafe {
            let node_next = match self.current {
                None => self.list.head,
                Some(node) => node.as_ref().next,
            };
            self.list.splice_nodes(self.current, node_next, splice_head, splice_tail, splice_len);
        }
        if self.current.is_none() {
            // The "ghost" non-element's index has changed.
            self.index = self.list.len;
        }
    }

    /// 把给定 `LinkedList` 中的元素插入到当前元素之前。
    ///
    /// 如果游标正指向“幽灵”非元素，那么这些新元素会
    /// 被插入到 `LinkedList` 的末尾。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn splice_before(&mut self, list: LinkedList<T>) {
        let (splice_head, splice_tail, splice_len) = match list.detach_all_nodes() {
            Some(parts) => parts,
            _ => return,
        };
        // SAFETY:
        // * If `self.current` is `Some`, then `node` is a pointer to a live node in `list`
        //   and don't have mutable reference.
        // * `self.current` (possible `None`) and `node_prev` belong to `self.list`,
        //   while `splice_head` and `splice_tail` belong to `list`.
        // * `splice_len` is the length of the new nodes to be spliced in.
        // * `splice_head` and `splice_tail` are the head and tail of the new nodes to be spliced in.
        // * If `self.current` is `None`, then `node_prev` is the tail of the list.
        //   If `self.current` is `Some`, then `node_prev` is the previous node before `self.current`.
        unsafe {
            let node_prev = match self.current {
                None => self.list.tail,
                Some(node) => node.as_ref().prev,
            };
            self.list.splice_nodes(node_prev, self.current, splice_head, splice_tail, splice_len);
        }
        self.index += splice_len;
    }
}

impl<'a, T, A: Allocator> CursorMut<'a, T, A> {
    /// 把一个新元素插入 `LinkedList`，放在当前元素之后。
    ///
    /// 如果游标正指向“幽灵”非元素，那么这个新元素会
    /// 被插入到 `LinkedList` 的最前面。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn insert_after(&mut self, item: T) {
        let spliced_node =
            Box::into_non_null_with_allocator(Box::new_in(Node::new(item), &self.list.alloc)).0;
        // SAFETY:
        // * If `self.current` is `Some`, then `node` is a pointer to a live node in `list`
        //   and don't have mutable reference.
        // * `self.current` (possible `None`) and `node_next` belong to `self.list`,
        //   while `spliced_node` does not belong to any list.
        // * This method only inserts one node, so `spliced_node` is both the head and tail of the new nodes to be spliced in.
        // * The length of the new nodes to be spliced in is 1.
        // * If `self.current` is `None`, then `node_next` is the head of the list.
        //   If `self.current` is `Some`, then `node_next` is the next node after `self.current`.
        unsafe {
            let node_next = match self.current {
                None => self.list.head,
                Some(node) => node.as_ref().next,
            };
            self.list.splice_nodes(self.current, node_next, spliced_node, spliced_node, 1);
        }
        if self.current.is_none() {
            // The "ghost" non-element's index has changed.
            self.index = self.list.len;
        }
    }

    /// 把一个新元素插入 `LinkedList`，放在当前元素之前。
    ///
    /// 如果游标正指向“幽灵”非元素，那么这个新元素会
    /// 被插入到 `LinkedList` 的末尾。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn insert_before(&mut self, item: T) {
        let spliced_node =
            Box::into_non_null_with_allocator(Box::new_in(Node::new(item), &self.list.alloc)).0;
        // SAFETY:
        // * If `self.current` is `Some`, then `node` is a pointer to a live node in `list`
        //   and don't have mutable reference.
        // * `self.current` (possible `None`) and `node_prev` belong to `self.list`,
        //   while `spliced_node` does not belong to any list.
        // * This method only inserts one node, so `spliced_node` is both the head and tail of the new nodes to be spliced in.
        // * The length of the new nodes to be spliced in is 1.
        // * If `self.current` is `None`, then `node_prev` is the tail of the list.
        //   If `self.current` is `Some`, then `node_prev` is the previous node before `self.current`.
        unsafe {
            let node_prev = match self.current {
                None => self.list.tail,
                Some(node) => node.as_ref().prev,
            };
            self.list.splice_nodes(node_prev, self.current, spliced_node, spliced_node, 1);
        }
        self.index += 1;
    }

    /// 从 `LinkedList` 中移除当前元素。
    ///
    /// 被移除的元素会被返回，同时游标会
    /// 被移动到 `LinkedList` 中的下一个元素上。
    ///
    /// 如果游标当前正指向“幽灵”非元素，那么不会有元素
    /// 被移除，并且返回 `None`。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn remove_current(&mut self) -> Option<T> {
        let unlinked_node = self.current?;
        // SAFETY: `unlinked_node` is a pointer to a live node owned by `self.list`.
        // It is safe to unlink it and construct a `Box` from it.
        unsafe {
            self.current = unlinked_node.as_ref().next;
            self.list.unlink_node(unlinked_node);
            let unlinked_node = Box::from_raw_in(unlinked_node.as_ptr(), &self.list.alloc);
            Some(unlinked_node.element)
        }
    }

    /// 从 `LinkedList` 中移除当前元素，但不释放它所在节点（链表中存放一个元素的小单元）的内存。
    ///
    /// 被移除的节点会作为一个新的 `LinkedList` 返回，这个新链表只包含这一个节点。
    /// 游标会被移动到当前 `LinkedList` 中的下一个元素上。
    ///
    /// 如果游标当前正指向“幽灵”非元素，那么不会有元素
    /// 被移除，并且返回 `None`。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn remove_current_as_list(&mut self) -> Option<LinkedList<T, A>>
    where
        A: AllocatorClone,
    {
        let mut unlinked_node = self.current?;
        // SAFETY: `unlinked_node` is a pointer to a live node owned by `self.list`.
        // It is safe to unlink it. Also, `unlinked_node` does not have any mutable reference.
        unsafe {
            self.current = unlinked_node.as_ref().next;
            self.list.unlink_node(unlinked_node);

            unlinked_node.as_mut().prev = None;
            unlinked_node.as_mut().next = None;
        }
        Some(LinkedList {
            head: Some(unlinked_node),
            tail: Some(unlinked_node),
            len: 1,
            alloc: self.list.alloc.clone(),
            marker: PhantomData,
        })
    }

    /// 在当前元素之后把链表分成两部分。这个方法会返回一个
    /// 新链表，它由游标之后的所有元素组成，而原来的
    /// 链表保留之前的所有元素。
    ///
    /// 如果游标正指向“幽灵”非元素，那么
    /// `LinkedList` 的全部内容都会被移过去。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn split_after(&mut self) -> LinkedList<T, A>
    where
        A: AllocatorClone,
    {
        let split_off_idx = if self.index == self.list.len { 0 } else { self.index + 1 };
        if self.index == self.list.len {
            // The "ghost" non-element's index has changed to 0.
            self.index = 0;
        }
        // SAFETY: If `self.current` is `Some`, it contains a pointer to a live node in `list`,
        // and `split_off_idx` is `self.index + 1`.
        unsafe { self.list.split_off_after_node(self.current, split_off_idx) }
    }

    /// 在当前元素之前把链表分成两部分。这个方法会返回一个
    /// 新链表，它由游标之前的所有元素组成，而原来的
    /// 链表保留之后的所有元素。
    ///
    /// 如果游标正指向“幽灵”非元素，那么
    /// `LinkedList` 的全部内容都会被移过去。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn split_before(&mut self) -> LinkedList<T, A>
    where
        A: AllocatorClone,
    {
        let split_off_idx = self.index;
        self.index = 0;
        // SAFETY: If `self.current` is `Some`, it contains a pointer to a live node in `list`,
        // and `split_off_idx` is the index of `self.current`.
        unsafe { self.list.split_off_before_node(self.current, split_off_idx) }
    }

    /// 在游标所属链表的最前面添加一个元素。游标
    /// 所指向的节点（链表中存放一个元素的小单元）保持不变，即使它指向的是“幽灵”节点。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    // `push_front` continues to point to "ghost" when it adds a node to mimic
    // the behavior of `insert_before` on an empty list.
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn push_front(&mut self, elt: T) {
        // Safety: We know that `push_front` does not change the position in
        // memory of other nodes. This ensures that `self.current` remains
        // valid.
        self.list.push_front(elt);
        self.index += 1;
    }

    /// 在游标所属链表的最后面添加一个元素。游标
    /// 所指向的节点保持不变，即使它指向的是“幽灵”节点。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    #[rustc_confusables("push", "append")]
    pub fn push_back(&mut self, elt: T) {
        // Safety: We know that `push_back` does not change the position in
        // memory of other nodes. This ensures that `self.current` remains
        // valid.
        self.list.push_back(elt);
        if self.current().is_none() {
            // The index of "ghost" is the length of the list, so we just need
            // to increment self.index to reflect the new length of the list.
            self.index += 1;
        }
    }

    /// 从游标所属链表中移除第一个元素并返回它，
    /// 链表为空时返回 None。游标所指向的元素保持
    /// 不变，除非它原来指向的就是最前面那个元素。在这种情况下，它
    /// 会指向现在排在最前面的元素。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn pop_front(&mut self) -> Option<T> {
        // We can't check if current is empty, we must check the list directly.
        // It is possible for `self.current == None` and the list to be
        // non-empty.
        if self.list.is_empty() {
            None
        } else {
            // We can't point to the node that we pop. Copying the behavior of
            // `remove_current`, we move on to the next node in the sequence.
            // If the list is of length 1 then we end pointing to the "ghost"
            // node at index 0, which is expected.
            if self.list.head == self.current {
                self.move_next();
            }
            // An element was removed before (or at) our current position, so
            // the index must be decremented. `saturating_sub` handles the
            // ghost node case where index could be 0.
            self.index = self.index.saturating_sub(1);
            self.list.pop_front()
        }
    }

    /// 从游标所属链表中移除最后一个元素并返回它，
    /// 链表为空时返回 None。游标所指向的元素保持
    /// 不变，除非它原来指向的就是最后面那个元素。在这种情况下，它
    /// 会指向“幽灵”元素。
    ///
    /// 这个操作应该只需 *O*(1) 时间（即耗时固定，不随链表长度变化）。
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    #[rustc_confusables("pop")]
    pub fn pop_back(&mut self) -> Option<T> {
        if self.list.is_empty() {
            None
        } else {
            if self.list.tail == self.current {
                // The index now reflects the length of the list. It was the
                // length of the list minus 1, but now the list is 1 smaller. No
                // change is needed for `index`.
                self.current = None;
            } else if self.current.is_none() {
                self.index = self.list.len - 1;
            }
            self.list.pop_back()
        }
    }

    /// 返回游标所属链表中最前面元素的引用，
    /// 链表为空时返回 None。
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    #[rustc_confusables("first")]
    pub fn front(&self) -> Option<&T> {
        self.list.front()
    }

    /// 返回一个指向游标所属链表
    /// 最前面元素的可变引用（通过它可以修改元素）；链表为空时返回 None。
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn front_mut(&mut self) -> Option<&mut T> {
        self.list.front_mut()
    }

    /// 返回游标所属链表中最后面元素的引用，
    /// 链表为空时返回 None。
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    #[rustc_confusables("last")]
    pub fn back(&self) -> Option<&T> {
        self.list.back()
    }

    /// 返回一个指向游标所属链表
    /// 最后面元素的可变引用（通过它可以修改元素）；链表为空时返回 `None`。
    ///
    /// # <a id="examples"></a>示例
    /// 用游标构建并修改一个链表，然后取得最后面的元素：
    /// ```
    /// #![feature(linked_list_cursors)]
    /// use std::collections::LinkedList;
    /// let mut dl = LinkedList::new();
    /// dl.push_front(3);
    /// dl.push_front(2);
    /// dl.push_front(1);
    /// let mut cursor = dl.cursor_front_mut();
    /// *cursor.current().unwrap() = 99;
    /// *cursor.back_mut().unwrap() = 0;
    /// let mut contents = dl.into_iter();
    /// assert_eq!(contents.next(), Some(99));
    /// assert_eq!(contents.next(), Some(2));
    /// assert_eq!(contents.next(), Some(0));
    /// assert_eq!(contents.next(), None);
    /// ```
    #[must_use]
    #[unstable(feature = "linked_list_cursors", issue = "58533")]
    pub fn back_mut(&mut self) -> Option<&mut T> {
        self.list.back_mut()
    }
}

/// 这个 `struct` 是由 [`LinkedList`] 的 [`extract_if`] 方法创建的。
///
/// [`extract_if`]: LinkedList::extract_if
#[stable(feature = "extract_if", since = "1.87.0")]
#[must_use = "iterators are lazy and do nothing unless consumed; \
    use `extract_if().for_each(drop)` to remove and discard elements"]
pub struct ExtractIf<
    'a,
    T: 'a,
    F: 'a,
    #[unstable(feature = "allocator_ext", issue = "163177", implied_by = "allocator_api")] A: Allocator = Global,
> {
    list: &'a mut LinkedList<T, A>,
    it: Option<NonNull<Node<T>>>,
    pred: F,
    idx: usize,
    old_len: usize,
}

#[stable(feature = "extract_if", since = "1.87.0")]
impl<T, F, A: Allocator> Iterator for ExtractIf<'_, T, F, A>
where
    F: FnMut(&mut T) -> bool,
{
    type Item = T;

    fn next(&mut self) -> Option<T> {
        while let Some(mut node) = self.it {
            // SAFETY: `node` is a pointer to a live node in `list`, which don't have mutable reference.
            unsafe {
                self.it = node.as_ref().next;
                self.idx += 1;

                if (self.pred)(&mut node.as_mut().element) {
                    // `unlink_node` is okay with aliasing `element` references.
                    self.list.unlink_node(node);
                    return Some(Box::from_raw_in(node.as_ptr(), &self.list.alloc).element);
                }
            }
        }

        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.old_len - self.idx))
    }
}

#[stable(feature = "extract_if", since = "1.87.0")]
impl<T, F, A> fmt::Debug for ExtractIf<'_, T, F, A>
where
    T: fmt::Debug,
    A: Allocator,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // SAFETY: If `node` is `Some`, then `node` is a pointer to a live node in `list`.
        let peek = self.it.map(|node| unsafe { &node.as_ref().element });
        f.debug_struct("ExtractIf").field("peek", &peek).finish_non_exhaustive()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, A: Allocator> Iterator for IntoIter<T, A> {
    type Item = T;

    #[inline]
    fn next(&mut self) -> Option<T> {
        self.list.pop_front()
    }

    #[inline]
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.list.len, Some(self.list.len))
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, A: Allocator> DoubleEndedIterator for IntoIter<T, A> {
    #[inline]
    fn next_back(&mut self) -> Option<T> {
        self.list.pop_back()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, A: Allocator> ExactSizeIterator for IntoIter<T, A> {}

#[stable(feature = "fused", since = "1.26.0")]
impl<T, A: Allocator> FusedIterator for IntoIter<T, A> {}

#[unstable(feature = "trusted_len", issue = "37572")]
unsafe impl<T, A: Allocator> TrustedLen for IntoIter<T, A> {}

#[stable(feature = "default_iters", since = "1.70.0")]
impl<T> Default for IntoIter<T> {
    /// 创建一个空的 `linked_list::IntoIter`。
    ///
    /// ```
    /// # use std::collections::linked_list;
    /// let iter: linked_list::IntoIter<u8> = Default::default();
    /// assert_eq!(iter.len(), 0);
    /// ```
    fn default() -> Self {
        LinkedList::new().into_iter()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T> FromIterator<T> for LinkedList<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut list = Self::new();
        list.extend(iter);
        list
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, A: Allocator> IntoIterator for LinkedList<T, A> {
    type Item = T;
    type IntoIter = IntoIter<T, A>;

    /// 消耗这个链表（把它拿走，之后不能再使用），转成一个迭代器，逐个交出元素本身（按值交出，而不是交出引用）。
    #[inline]
    fn into_iter(self) -> IntoIter<T, A> {
        IntoIter { list: self }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T, A: Allocator> IntoIterator for &'a LinkedList<T, A> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<'a, T, A: Allocator> IntoIterator for &'a mut LinkedList<T, A> {
    type Item = &'a mut T;
    type IntoIter = IterMut<'a, T>;

    fn into_iter(self) -> IterMut<'a, T> {
        self.iter_mut()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T, A: Allocator> Extend<T> for LinkedList<T, A> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        <Self as SpecExtend<I>>::spec_extend(self, iter);
    }

    #[inline]
    fn extend_one(&mut self, elem: T) {
        self.push_back(elem);
    }
}

impl<I: IntoIterator, A: Allocator> SpecExtend<I> for LinkedList<I::Item, A> {
    default fn spec_extend(&mut self, iter: I) {
        iter.into_iter().for_each(move |elt| self.push_back(elt));
    }
}

impl<T> SpecExtend<LinkedList<T>> for LinkedList<T> {
    fn spec_extend(&mut self, ref mut other: LinkedList<T>) {
        self.append(other);
    }
}

#[stable(feature = "extend_ref", since = "1.2.0")]
impl<'a, T: 'a + Copy, A: Allocator> Extend<&'a T> for LinkedList<T, A> {
    fn extend<I: IntoIterator<Item = &'a T>>(&mut self, iter: I) {
        self.extend(iter.into_iter().cloned());
    }

    #[inline]
    fn extend_one(&mut self, &elem: &'a T) {
        self.push_back(elem);
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PartialEq, A: Allocator> PartialEq for LinkedList<T, A> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().eq(other)
    }

    fn ne(&self, other: &Self) -> bool {
        self.len() != other.len() || self.iter().ne(other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Eq, A: Allocator> Eq for LinkedList<T, A> {}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: PartialOrd, A: Allocator> PartialOrd for LinkedList<T, A> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.iter().partial_cmp(other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Ord, A: Allocator> Ord for LinkedList<T, A> {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.iter().cmp(other)
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Clone, A: Allocator + Clone> Clone for LinkedList<T, A> {
    fn clone(&self) -> Self {
        let mut list = Self::new_in(self.alloc.clone());
        list.extend(self.iter().cloned());
        list
    }

    /// 用 `source` 内容的克隆（副本）覆盖 `self` 的内容。
    ///
    /// 与简单地写 `source.clone()` 再赋值给 `self` 相比，更推荐用这个方法，
    /// 因为这样可以避免为链表的节点（存放一个元素的小单元）重新分配内存。此外，
    /// 如果元素类型 `T` 重写了 `clone_from()`（提供了自己的实现），这个方法还会复用
    /// `self` 的元素原有的资源。
    fn clone_from(&mut self, source: &Self) {
        let mut source_iter = source.iter();
        for elem in self.iter_mut() {
            let Some(source_elem) = source_iter.next() else {
                break;
            };
            elem.clone_from(source_elem);
        }
        while self.len() > source.len() {
            self.pop_back();
        }
        if !source_iter.is_empty() {
            self.extend(source_iter.cloned());
        }
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: fmt::Debug, A: Allocator> fmt::Debug for LinkedList<T, A> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self).finish()
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
impl<T: Hash, A: Allocator> Hash for LinkedList<T, A> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_length_prefix(self.len());
        for elt in self {
            elt.hash(state);
        }
    }
}

#[stable(feature = "std_collections_from_array", since = "1.56.0")]
impl<T, const N: usize> From<[T; N]> for LinkedList<T> {
    /// 把一个 `[T; N]`（长度为 N 的数组）转换成 `LinkedList<T>`。
    ///
    /// ```
    /// use std::collections::LinkedList;
    ///
    /// let list1 = LinkedList::from([1, 2, 3, 4]);
    /// let list2: LinkedList<_> = [1, 2, 3, 4].into();
    /// assert_eq!(list1, list2);
    /// ```
    fn from(arr: [T; N]) -> Self {
        Self::from_iter(arr)
    }
}

// Ensure that `LinkedList` and its read-only iterators are covariant in their type parameters.
#[allow(dead_code)]
fn assert_covariance() {
    fn a<'a>(x: LinkedList<&'static str>) -> LinkedList<&'a str> {
        x
    }
    fn b<'i, 'a>(x: Iter<'i, &'static str>) -> Iter<'i, &'a str> {
        x
    }
    fn c<'a>(x: IntoIter<&'static str>) -> IntoIter<&'a str> {
        x
    }
}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: Send, A: Allocator + Send> Send for LinkedList<T, A> {}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: Sync, A: Allocator + Sync> Sync for LinkedList<T, A> {}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: Sync> Send for Iter<'_, T> {}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: Sync> Sync for Iter<'_, T> {}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: Send> Send for IterMut<'_, T> {}

#[stable(feature = "rust1", since = "1.0.0")]
unsafe impl<T: Sync> Sync for IterMut<'_, T> {}

#[unstable(feature = "linked_list_cursors", issue = "58533")]
unsafe impl<T: Sync, A: Allocator + Sync> Send for Cursor<'_, T, A> {}

#[unstable(feature = "linked_list_cursors", issue = "58533")]
unsafe impl<T: Sync, A: Allocator + Sync> Sync for Cursor<'_, T, A> {}

#[unstable(feature = "linked_list_cursors", issue = "58533")]
unsafe impl<T: Send, A: Allocator + Send> Send for CursorMut<'_, T, A> {}

#[unstable(feature = "linked_list_cursors", issue = "58533")]
unsafe impl<T: Sync, A: Allocator + Sync> Sync for CursorMut<'_, T, A> {}
