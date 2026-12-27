//! A folder left by the old voice must work without its writer or index.
use pai_skills::{Call, Engine, package};
use std::{fs, os::unix::fs::PermissionsExt, path::Path};
const TOML: &str = r#"kind = "installable"
version = "1.0.0"
needs = ["light"]

[permissions]
topics = ["voice/state"]
light = true

[trigger]
topic = "voice/state"
field = "state"
equals = "resting"
cooldown = "12h"
during = { from = "22:00", to = "22:30" }

[ask]
policy = "nudge"

[[do]]
light = { dim = 1 }
"#;

fn folders_to(dir: &Path, mode: u32) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        if entry.file_type().unwrap().is_dir() {
            folders_to(&entry.path(), mode);
        }
    }
    fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
}
pub(super) fn stored(skills: &Path, name: &str, manifest: &str) -> std::path::PathBuf {
    let folder = skills.join(name);
    fs::create_dir_all(&folder).unwrap();
    // Rebuild the on-disk record from a genuine unsigned format-1 package.
    // There is no current writer or pending approval in the test.
    let card = format!(
        "---\nname: {name}\ndescription: A saved skill.\nmade: here\nmade_by: voice\n---\n\n# {name}\n"
    );
    let files = [
        ("SKILL.md", card.as_bytes()),
        ("skill.toml", manifest.as_bytes()),
    ];
    let listed = package::Manifest {
        format: 1,
        name: name.into(),
        version: "1.0.0".into(),
        files: files
            .iter()
            .map(|(path, data)| package::Entry {
                path: (*path).to_owned(),
                size: data.len() as u64,
                sha256: package::sha256_hex(data),
            })
            .collect(),
    };
    let bytes = crate::store::tar_of(&[
        (
            package::MANIFEST,
            serde_json::to_vec(&listed).unwrap(),
            None,
        ),
        (&format!("{name}/SKILL.md"), card.into_bytes(), None),
        (
            &format!("{name}/skill.toml"),
            manifest.as_bytes().to_vec(),
            None,
        ),
    ]);
    let checked = package::read_package_bytes(&bytes, None).unwrap();
    for (path, bytes) in checked.files {
        fs::write(folder.join(path), bytes).unwrap();
    }
    let record = package::Installed {
        sha256: checked.sha256,
        manifest: checked.manifest,
        from_store: false,
    };
    fs::write(
        folder.join(package::INSTALLED_FROM),
        serde_json::to_vec(&record).unwrap(),
    )
    .unwrap();
    folder
}

#[test]
fn an_existing_evening_dim_runs_after_the_writer_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let folder = stored(dir.path(), "evening-dim", TOML);
    let skill = pai_skills::load(&folder).unwrap();
    assert!(skill.made_here);
    let mut engine = Engine::new(vec![skill]);
    engine.clock(0, 0, 20_000 * 86_400_000 + (22 * 60 + 10) * 60_000);
    let mut dim = 0;
    for second in 0..120 {
        let now = second * 1_000_000;
        let mut runs = engine.tick(now);
        runs.extend(engine.observe("voice/state", now, br#"{"state":"resting"}"#, Some(2000)));
        dim += runs
            .iter()
            .flat_map(|r| &r.calls)
            .filter(|c| matches!(c, Call::Dim { .. }))
            .count();
    }
    assert_eq!(dim, 1);
}

#[test]
fn an_existing_greeting_ignores_a_glance_away_but_runs_on_return() {
    const S: u64 = 1_000_000;
    const FACE: &[u8] = br#"{"faces":[{"id":1,"xmin":0.4,"xmax":0.6,"ymin":0.3,"ymax":0.55}]}"#;
    const NOBODY: &[u8] = br#"{"faces":[]}"#;
    let greetings = |skill: pai_skills::Skill| {
        let mut engine = pai_skills::Engine::new(vec![skill]);
        let mut at_s = Vec::new();
        for at in 0..260u64 {
            let faces = match at {
                0..70 => NOBODY,
                // A frame without the face: a glance away.
                100 => NOBODY,
                70..130 => FACE,
                // Away 70 s, then back.
                130..200 => NOBODY,
                _ => FACE,
            };
            let mut runs = engine.tick(at * S);
            runs.extend(engine.observe("humans/faces/tracked", at * S, faces, Some(2_000)));
            if runs.iter().any(|run| {
                run.events
                    .iter()
                    .any(|event| event.stage == pai_msgs::SkillStage::Triggered)
            }) {
                at_s.push(at);
            }
        }
        at_s
    };
    let dir = tempfile::tempdir().unwrap();
    let saved = r#"kind = "installable"
version = "1.0.0"
needs = ["body"]
[permissions]
topics = ["humans/faces/tracked"]
body = true
[trigger]
topic = "humans/faces/tracked"
when = "appears"
absent_for = "1m"
[ask]
policy = "nudge"
[[do]]
body = { gesture = "greeting" }
"#;
    let folder = stored(dir.path(), "face-hello", saved);
    let skill = pai_skills::load(&folder).unwrap();
    assert!(skill.made_here);
    assert_eq!(greetings(skill), [70, 200]);
}

#[test]
fn retired_writer_cannot_install_by_digest() {
    let dir = tempfile::tempdir().unwrap();
    let mut answer = Vec::new();
    let request = format!("{{\"install_made\":\"{}\"}}\n", "ab".repeat(32));
    let installed = package::asked(
        dir.path(),
        dir.path(),
        dir.path(),
        std::time::Duration::from_secs(1),
        None,
        None,
        request.as_bytes(),
        &mut answer,
    )
    .unwrap();
    assert!(!installed);
}

#[test]
fn the_manage_helper_deletes_what_an_unfinished_remove_left_as_it_starts() {
    let dir = tempfile::tempdir().unwrap();
    let skills = dir.path().join("skills");
    fs::create_dir_all(&skills).unwrap();
    for left in [".removed-pebble-chime-4242", ".install-pebble-hello-7"] {
        fs::create_dir_all(skills.join(left).join("scripts")).unwrap();
        fs::write(skills.join(left).join("SKILL.md"), "made: here").unwrap();
    }
    let elsewhere = dir.path().join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    fs::write(elsewhere.join("keep.txt"), "not the skills'").unwrap();
    std::os::unix::fs::symlink(&elsewhere, skills.join(".removed-x-12")).unwrap();
    fs::write(skills.join(".removed-y-7"), "a file").unwrap();
    fs::create_dir(skills.join(".removed-notes")).unwrap();
    let ask = |line: &[u8]| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_pai-skills"))
            .args(["asked", "--dir"])
            .arg(&skills)
            .arg("--state-dir")
            .arg(dir.path().join("state"))
            .env(package::ANY_ASKER, "on")
            // Its skills/folder on a bus of its own (#10709).
            .env("PAI_BUS_ROOT", dir.path().join("bus"))
            .env_remove(package::STORE_SWITCH)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                use std::io::Write;
                child.stdin.take().unwrap().write_all(line)?;
                child.wait_with_output()
            })
            .unwrap();
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    let journal = ask(b"{\"task_asks\": \"pebble-chime\"}\n");
    let lines: Vec<&str> = journal
        .lines()
        .filter(|line| line.contains("an unfinished install or remove left"))
        .collect();
    assert_eq!(
        lines,
        [format!(
            "pai-skills: asked: deleted 2 folders an unfinished install or remove left in {}: .install-pebble-hello-7, .removed-pebble-chime-4242",
            skills.display()
        )],
        "{journal}"
    );
    let mut kept: Vec<String> = fs::read_dir(&skills)
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    kept.sort();
    assert_eq!(kept, [".removed-notes", ".removed-x-12", ".removed-y-7"]);
    assert_eq!(
        fs::read_to_string(elsewhere.join("keep.txt")).unwrap(),
        "not the skills'"
    );
    let journal = ask(b"{\"task_asks\": \"pebble-chime\"}\n");
    assert!(!journal.contains("left in"), "{journal}");
}

#[test]
fn a_made_skill_its_remover_cannot_delete_is_refused_and_nothing_is_set_aside() {
    let dir = tempfile::tempdir().unwrap();
    let skills = dir.path().join("skills");
    let made = stored(&skills, "pebble-chime", TOML);
    let names = |skills: &Path| {
        let mut names: Vec<String> = fs::read_dir(skills)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(&skills), ["pebble-chime"]);

    folders_to(&made, 0o555);
    let refused = package::remove(&skills, None, "pebble-chime");
    for name in names(&skills) {
        folders_to(&skills.join(name), 0o755);
    }
    let why = refused.unwrap_err();
    assert!(why.starts_with("not removed: pebble-chime:"), "{why}");
    assert!(why.contains("manage helper"), "{why}");
    assert!(!why.contains(".removed-"), "{why}");
    assert_eq!(names(&skills), ["pebble-chime"]);
    assert!(pai_skills::load(&made).unwrap().made_here);

    let said = package::remove(&skills, None, "pebble-chime").unwrap();
    assert!(said.starts_with("removed pebble-chime"), "{said}");
    assert!(names(&skills).is_empty(), "{:?}", names(&skills));
}
