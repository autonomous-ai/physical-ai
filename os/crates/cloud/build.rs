//! The workspace's own Rust source files, as `file!()` names them
//! (`crates/<crate>/…`), for the crash report: a stop note's or a panic's
//! line is said only when its file is one of these (`reports::crash_body`),
//! so a note can carry no other text.
use std::{env, fs, path::Path};

fn walk(root: &Path, folder: &Path, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if kind.is_dir() {
            if name != "target" && !name.starts_with('.') {
                walk(root, &path, found);
            }
        } else if kind.is_file()
            && name.ends_with(".rs")
            && let Ok(relative) = path.strip_prefix(root)
            && let Some(relative) = relative.to_str()
            && relative
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"/_.-".contains(&b))
        {
            found.push(format!("crates/{relative}"));
        }
    }
}

fn main() {
    let manifest = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let crates = Path::new(&manifest)
        .parent()
        .expect("the crates folder")
        .to_owned();
    println!("cargo::rerun-if-changed={}", crates.display());
    let mut found = Vec::new();
    walk(&crates, &crates, &mut found);
    found.sort();
    let mut said = String::from("/// The workspace's own source files (`build.rs`).\n");
    said.push_str("pub const SOURCES: &[&str] = &[\n");
    for file in &found {
        said.push_str(&format!("    {file:?},\n"));
    }
    said.push_str("];\n");
    let out = env::var("OUT_DIR").expect("OUT_DIR");
    fs::write(Path::new(&out).join("sources.rs"), said).expect("sources.rs written");
}
