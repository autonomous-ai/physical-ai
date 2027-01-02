//! Where a test makes its folder: in memory (`/dev/shm`) where there is any, else the system's temp folder, or `/tmp` when that one is
//! too long for the bus's sockets (macOS), as `pai-sim`'s tests do. A lamp keeps its bus in memory too, and these tests hold
//! `pai-seen` to a second: on a disk that others were writing to, one small file took up to 3.4 s, and the disk was judged instead.
use std::path::{Path, PathBuf};

pub fn test_root() -> PathBuf {
    let memory = Path::new("/dev/shm");
    if memory.is_dir() {
        return memory.to_path_buf();
    }
    let temp = std::env::temp_dir();
    if temp.as_os_str().len() > 24 {
        return PathBuf::from("/tmp");
    }
    temp
}
