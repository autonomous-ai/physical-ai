//! The files `pai-act` carries (`carried.rs`): the library of acts (`os/acts`) and the small Python program
//! that runs one of them (`sdk/python/src/pai_act`). A new file there is carried with the next build.
use std::{env, fs, io, path::Path};

fn walk(folder: &Path, place: &str, out: &mut Vec<String>) -> io::Result<()> {
    println!("cargo::rerun-if-changed={}", folder.display());
    let mut entries = fs::read_dir(folder)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let (path, name) = (entry.path(), entry.file_name());
        let place = format!("{place}/{}", name.to_string_lossy());
        if path.is_dir() {
            if name != "__pycache__" {
                walk(&path, &place, out)?;
            }
        } else if path
            .extension()
            .is_some_and(|end| end == "py" || end == "json")
        {
            println!("cargo::rerun-if-changed={}", path.display());
            out.push(format!("({place:?}, include_bytes!({path:?})),"));
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let mut files = Vec::new();
    walk(&root.join("acts"), "library", &mut files)?;
    walk(
        &root.join("../sdk/python/src/pai_act"),
        "python/pai_act",
        &mut files,
    )?;
    let out = env::var("OUT_DIR").map_err(io::Error::other)?;
    fs::write(
        Path::new(&out).join("carried.rs"),
        format!("&[{}]", files.join("\n")),
    )
}
