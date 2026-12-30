//! Every skill folder `load_all_told` passes over is said, with why: a lamp's
//! journal must account for each folder (lamp-52e6, 30 Dec: 12 of 45
//! folders went unloaded and unsaid).
use std::{fs, path::Path};

fn put(root: &Path, name: &str, off: bool) {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/skills/curtsy");
    let to = root.join(name);
    fs::create_dir(&to).unwrap();
    for file in ["SKILL.md", "skill.toml"] {
        let mut text = fs::read_to_string(from.join(file))
            .unwrap()
            .replace("curtsy", name);
        if off && file == "skill.toml" {
            text = format!("enabled = false\n{text}");
        }
        fs::write(to.join(file), text).unwrap();
    }
}

#[test]
fn every_folder_not_loaded_says_why() {
    let root = tempfile::tempdir().unwrap();
    // On, turned off, and a former core skill's name left by an older install.
    let folders = [("curtsy", false), ("bow", true), ("sip-of-water", false)];
    for (name, off) in folders {
        put(root.path(), name, off);
    }
    let (skills, errors, passed) = pai_skills::load_all_told(root.path(), None);
    for (name, _) in folders {
        let loaded = skills.iter().any(|skill| skill.name == name);
        let said = (errors.iter().chain(&passed)).any(|line| line.contains(name));
        assert!(
            loaded || said,
            "{name}: neither loaded nor said; errors: {errors:?}"
        );
    }
    let says = |name: &str, why: &str| {
        passed
            .iter()
            .any(|line| line.ends_with(&format!("{name}: {why}")))
    };
    assert!(says("bow", pai_skills::OFF_WHY), "{passed:?}");
    assert!(says("sip-of-water", pai_skills::RETIRED_WHY), "{passed:?}");
}
