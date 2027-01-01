//! #10529: what the person at the desk is doing, as the lamp's own eyes read
//! it, stays on the lamp. `humans/doing_now` and `HumanDoingNow` are said by
//! the eyes and named by the parts that keep them home: pai-skills' never-read
//! list, the voice evals' count of topics left out, and the unit's comment
//! pinned by the update's test. No other part names them: not the cloud, the
//! voice, memory, the records, the reports, telemetry or any skill. A part that
//! should is added here on purpose, by the one who adds it, with the reason.
use std::fs;
use std::path::{Path, PathBuf};

/// Crates that may name the topic or the type, and why.
const MAY_NAME_IT: &[(&str, &str)] = &[
    ("msgs", "the type and its topic"),
    (
        "eyes",
        "reads what the person is doing and says it on the lamp's bus",
    ),
    (
        "skills",
        "names the topic in NEVER_READ, so that no skill is ever given it",
    ),
    (
        "update",
        "its stable_writes test pins pai-eyes.service, whose comment names the topic",
    ),
    (
        "world",
        "the one new reader (Brain v3 contract 0.5, the vision owner's rule on #10529): \
         sets world/state's open only, while fresh and the seen-activity yes holds, and \
         passes the kind on world/doing, which stays on the lamp, for pai-mind and pai-thought alone, \
         which hold their words by it; pai-thought tells it to the lamp's own thinking too (0.621)",
    ),
];

/// Single files that may name it, and why: outside the crates, or in a crate that otherwise may not.
const FILES_MAY_NAME_IT: &[(&str, &str)] = &[
    (
        "sdk/reference/gen.py",
        "keeps it off the bridge's pages (STAYS_HOME) and describes it as staying on the lamp",
    ),
    (
        "os/crates/thought/tests/senses_told.rs",
        "the test that plays it through pai-world and shows that neither model is told it",
    ),
    (
        "os/crates/sim/src/scene.rs",
        "the virtual lamp's eyes: they say it of a made-up person, and it reads it of nobody",
    ),
];

const NAMES: &[&str] = &["humans/doing_now", "HumanDoingNow", "DoingNow"];

fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path
                .file_name()
                .is_some_and(|name| name == "target" || name == "node_modules" || name == ".git")
            {
                continue;
            }
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| {
            matches!(
                ext.to_str(),
                Some("rs" | "toml" | "py" | "sh" | "json" | "js" | "ts")
            )
        }) {
            found.push(path);
        }
    }
}

/// Whether `file` is one of [`FILES_MAY_NAME_IT`].
fn may_name_it(file: &Path) -> bool {
    let file = file.canonicalize().unwrap();
    FILES_MAY_NAME_IT
        .iter()
        .any(|(allowed, _)| file.ends_with(allowed))
}

fn names_it(file: &Path) -> bool {
    let text = fs::read_to_string(file).unwrap_or_default();
    NAMES.iter().any(|name| text.contains(name))
}

#[test]
fn no_part_that_leaves_the_lamp_or_lasts_reads_what_the_person_is_doing() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    // The kit's crates under `sdk/` (pai-bridge) are parts too.
    let kit = fs::read_dir(crates.join("../../sdk"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join("Cargo.toml").is_file());
    let mut reached = Vec::new();
    for entry in fs::read_dir(&crates).unwrap().flatten().chain(kit) {
        let name = entry.file_name().to_string_lossy().into_owned();
        if MAY_NAME_IT.iter().any(|(allowed, _)| *allowed == name) || !entry.path().is_dir() {
            continue;
        }
        let mut files = Vec::new();
        sources(&entry.path(), &mut files);
        for file in files {
            if names_it(&file) && !may_name_it(&file) {
                reached.push(format!("{name}: {}", file.display()));
            }
        }
    }
    assert!(
        reached.is_empty(),
        "a part names humans/doing_now without being in MAY_NAME_IT: {reached:?}"
    );
    for never in [
        "cloud",
        "voice",
        "records",
        "memory",
        "reports",
        "telemetry",
        "seen",
        "bridge",
    ] {
        assert!(
            MAY_NAME_IT.iter().all(|(name, _)| *name != never),
            "{never}"
        );
    }
}

/// The skills, the SDK and the tools' scripts, outside the crates, never name
/// it, but for [`FILES_MAY_NAME_IT`].
#[test]
fn no_skill_or_script_outside_the_crates_names_what_the_person_is_doing() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut reached = Vec::new();
    for dir in ["skills", "sdk", "os/tools", "os/deploy", "models", "robots"] {
        let mut files = Vec::new();
        sources(&root.join(dir), &mut files);
        for file in files {
            let relative = file
                .strip_prefix(&root)
                .unwrap_or(&file)
                .to_string_lossy()
                .into_owned();
            if names_it(&file) && !may_name_it(&file) {
                reached.push(relative);
            }
        }
    }
    assert!(reached.is_empty(), "{reached:?}");
    // The allowed files are there and do name it, so the list never goes stale.
    for (allowed, _) in FILES_MAY_NAME_IT {
        assert!(
            names_it(&root.join(allowed)),
            "{allowed} no longer names it: take it off the list"
        );
    }
}
