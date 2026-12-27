//! 来自 `/dev/urandom` 的随机数据
//!
//! 在 `getentropy` 于 2024 年被标准化之前，UNIX 没有一种标准的
//! 获取随机数据的办法，所以各个系统只是沿着 Linux 开创的先例，
//! 在 `/dev/random` 和 `/dev/urandom` 这两个路径上提供随机设备。因此，
//! 对于少数既不支持 `arc4random_buf` 也不支持 `getentropy` 的
//! 系统来说，我们就直接从这个文件读取。

use crate::fs::File;
use crate::io::Read;
use crate::sync::OnceLock;

static DEVICE: OnceLock<File> = OnceLock::new();

pub fn fill_bytes(bytes: &mut [u8]) {
    DEVICE
        .get_or_try_init(|| File::open("/dev/urandom"))
        .and_then(|mut dev| dev.read_exact(bytes))
        .expect("failed to generate random data");
}
