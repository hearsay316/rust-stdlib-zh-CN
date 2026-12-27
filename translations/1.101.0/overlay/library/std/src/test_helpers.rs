use rand::{RngCore, SeedableRng};

use crate::hash::{BuildHasher, Hash, Hasher, RandomState};
use crate::panic::Location;
use crate::path::{Path, PathBuf};
use crate::{env, fs, thread};

/// 只在测试中使用的 `rand::thread_rng()` 替代品；后者对我们来说用不了，
/// 因为我们希望允许在第 3 层（tier-3）目标上运行标准库测试，而这些目标可能
/// 不支持 `getrandom`。
///
/// 它费了点周折来保证每次调用得到的种子都
/// 不一样（可惜有些测试依赖这一点），但并没有下太大功夫。
///
/// 这段代码在 `core`、`alloc` 的测试套件（以及
/// `std` 的集成测试）里是重复的，但想出一个共享它们的机制，似乎比
/// 把一个 7 行的函数复制粘贴
/// 几次要痛苦得多，因为即使是在一个永久不稳定的 feature 之下，我也不认为我们
/// 想从 `std` 里暴露出 `rand` 的类型。
#[track_caller]
pub(crate) fn test_rng() -> rand_xorshift::XorShiftRng {
    let mut hasher = RandomState::new().build_hasher();
    Location::caller().hash(&mut hasher);
    let hc64 = hasher.finish();
    let seed_vec = hc64.to_le_bytes().into_iter().chain(0u8..8).collect::<Vec<u8>>();
    let seed: [u8; 16] = seed_vec.as_slice().try_into().unwrap();
    SeedableRng::from_seed(seed)
}

pub(crate) struct TempDir(PathBuf);

impl TempDir {
    pub(crate) fn join(&self, path: &str) -> PathBuf {
        let TempDir(ref p) = *self;
        p.join(path)
    }

    pub(crate) fn path(&self) -> &Path {
        let TempDir(ref p) = *self;
        p
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // Gee, seeing how we're testing the fs module I sure hope that we
        // at least implement this correctly!
        let TempDir(ref p) = *self;
        let result = fs::remove_dir_all(p);
        // Avoid panicking while panicking as this causes the process to
        // immediately abort, without displaying test results.
        if !thread::panicking() {
            result.unwrap();
        }
    }
}

#[track_caller] // for `test_rng`
pub(crate) fn tmpdir() -> TempDir {
    let p = env::temp_dir();
    let mut r = test_rng();
    let ret = p.join(&format!("rust-{}", r.next_u32()));
    fs::create_dir(&ret).unwrap();
    TempDir(ret)
}
