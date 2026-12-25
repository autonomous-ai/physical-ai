//! What `pai-act` carries: the build's own library of acts, and the program that runs one. Laid out as it
//! starts, in a folder of its own that the scripts' unit reads and can't write.
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Each file's place and bytes (`build.rs`).
pub const FILES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/carried.rs"));

/// Writes them under `folder`, and gives the library's own folder there.
pub fn lay_out(folder: &Path) -> io::Result<PathBuf> {
    for (place, bytes) in FILES {
        let path = folder.join(place);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, bytes)?;
    }
    Ok(folder.join("library"))
}

/// The command that runs an act where no systemd starts it, as `pai-act-run@.service` does.
pub fn command(folder: &Path) -> Vec<String> {
    let path = format!("PYTHONPATH={}", folder.join("python").display());
    let words = [
        "env",
        &path,
        "PYTHONDONTWRITEBYTECODE=1",
        "python3",
        "-m",
        "pai_act",
    ];
    words.map(str::to_owned).to_vec()
}
