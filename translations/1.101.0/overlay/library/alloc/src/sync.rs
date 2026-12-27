#![stable(feature = "rust1", since = "1.0.0")]

//! 线程安全（多个线程同时使用也符合安全规则）的引用计数（记录有多少个指针指向同一个值）指针。
//!
//! 更多细节请看 [`Arc<T>`][Arc] 的文档。
//!
//! **注意**：这个模块只在支持对指针进行原子（整个操作一次完成，不会只做一半）
//! 读取和写入的平台上可用。这一点可以在编译时用
//! `#[cfg(target_has_atomic = "ptr")]` 来检测。

#[unstable(feature = "unique_rc_arc", issue = "112566")]
pub use crate::rcs::arc::UniqueArc;
#[stable(feature = "rust1", since = "1.0.0")]
pub use crate::rcs::arc::{Arc, Weak};
