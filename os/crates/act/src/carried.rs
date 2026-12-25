//! What `pai-act` carries: the build's own library of acts, and the program that runs one. Laid out as it
//! starts, in a folder of its own that the scripts' unit reads and can't write.
use std::fs;
use std::io;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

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

/// Becomes the program that runs one act from the library's `folders`, the build's first: this comes back
/// only with why it couldn't (`pai-act-run@.service`).
pub fn play(folders: &[String]) -> io::Error {
    let Some(laid) = folders.first().and_then(|own| Path::new(own).parent()) else {
        return io::Error::new(io::ErrorKind::InvalidInput, "no library named");
    };
    let command = command(laid);
    Command::new(&command[0])
        .args(&command[1..])
        .args(folders)
        .exec()
}

/// The command that runs an act, its folders to follow.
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
