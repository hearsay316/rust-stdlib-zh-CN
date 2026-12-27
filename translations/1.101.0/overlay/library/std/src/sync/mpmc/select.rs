/// 在阻塞操作期间被初始化、由
/// `read` 或 `write` 消耗掉的临时数据。
///
/// 每个字段包含和特定的通道变体相关联的数据。
#[derive(Debug, Default)]
pub(crate) struct Token {
    pub(crate) array: super::array::ArrayToken,
    pub(crate) list: super::list::ListToken,
    #[allow(dead_code)]
    pub(crate) zero: super::zero::ZeroToken,
}

/// 和某个线程在某个通道上的操作相关联的标识符。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Operation(usize);

impl Operation {
    /// 从一个可变引用创建一个操作标识符。
    ///
    /// 这个函数本质上只是把这个引用的地址变成一个数字。这
    /// 引用应该指向一个属于该线程和该操作的变量，
    /// 并且在整个阻塞操作期间都存活。
    #[inline]
    pub(crate) fn hook<T>(r: &mut T) -> Operation {
        let val = (r as *mut T).addr();
        // Make sure that the pointer address doesn't equal the numerical representation of
        // `Selected::{Waiting, Aborted, Disconnected}`.
        assert!(val > 2);
        Operation(val)
    }
}

/// 一个阻塞操作的当前状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Selected {
    /// 仍在等待一个操作。
    Waiting,

    /// 阻塞当前线程的尝试已经被中止。
    Aborted,

    /// 一个操作变得就绪，因为一个通道断开了连接。
    Disconnected,

    /// 一个操作变得就绪，因为一条消息可以被发送或接收。
    Operation(Operation),
}

impl From<usize> for Selected {
    #[inline]
    fn from(val: usize) -> Selected {
        match val {
            0 => Selected::Waiting,
            1 => Selected::Aborted,
            2 => Selected::Disconnected,
            oper => Selected::Operation(Operation(oper)),
        }
    }
}

impl Into<usize> for Selected {
    #[inline]
    fn into(self) -> usize {
        match self {
            Selected::Waiting => 0,
            Selected::Aborted => 1,
            Selected::Disconnected => 2,
            Selected::Operation(Operation(val)) => val,
        }
    }
}
