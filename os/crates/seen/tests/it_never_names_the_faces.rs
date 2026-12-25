//! `pai-seen` sends frames off the lamp with the account's key, inside the
//! process that keeps the faces (docs/seen.md, "In the eyes' process"). Its
//! own unit used to hide the faces' folders from it. Now it is handed what
//! it may read (`serve::Config`), it can't call the eyes (they depend on it),
//! and this holds that its code names none of the eyes' own places.
use std::path::Path;

fn code(folder: &Path, files: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            code(&path, files);
        } else if path.extension().is_some_and(|kind| kind == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            let lines = text
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            files.push((path.display().to_string(), lines));
        }
    }
}

#[test]
fn it_names_none_of_the_eyes_own_places() {
    let mut files = Vec::new();
    code(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    assert!(files.len() > 15, "{}", files.len());
    for (path, text) in &files {
        for place in [
            "lib/pai-eyes",
            "/run/pai-eyes/",
            "/run/pai-eyes\"",
            "pai-eyes-kept",
            "people.json",
            "STATE_DIRECTORY",
            "/var/lib/pai/consent",
            "/var/lib/pai-control",
        ] {
            assert!(!text.contains(place), "{path} names {place}");
        }
    }
}
