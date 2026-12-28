//! `skills/folder` (#10709): the manage helper says the skills folder after
//! an install, `say-folder` after a write by anything else, and the running
//! program reads the folder again when the topic says it changed, not by
//! looking at it; with another folder said, it looks at the folder itself,
//! as before the topic.
use pai_bus::Bus;
use pai_msgs::SkillFolder;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn skills_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills")
}

/// A core skill of the tests' own.
fn a_core_skill() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/skills/curtsy")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// `folder` said on `bus` with `fingerprint`, as a writer says it.
fn say(bus: &Bus, folder: &Path, fingerprint: &str) {
    bus.publisher_declared(SkillFolder::TOPIC, &SkillFolder::declaration(), "test")
        .unwrap()
        .publish_json(
            pai_bus::monotonic_us(),
            &SkillFolder {
                folder: folder.to_string_lossy().into_owned(),
                fingerprint: fingerprint.into(),
            },
        )
        .unwrap();
}

/// Whether the running program's tools file lists Dance's tool, waited for
/// up to 10 s to be `wanted`.
fn dance_offered(tools: &Path, wanted: bool, stderr: &Path) {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let offered = fs::read_to_string(tools.join("tools.json"))
            .is_ok_and(|text| text.contains("\"curtsy\""));
        if offered == wanted {
            return;
        }
        assert!(
            Instant::now() < until,
            "dance offered {offered}, not {wanted}: {}",
            fs::read_to_string(stderr).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_folder_is_read_again_when_skills_folder_says_it_changed_and_only_then() {
    let dir = tempfile::Builder::new()
        .prefix("sf")
        .tempdir_in("/tmp")
        .unwrap();
    let root = dir.path();
    let skills = root.join("skills");
    copy(&a_core_skill(), &skills.join("curtsy"));
    for folder in ["state", "tools"] {
        fs::create_dir(root.join(folder)).unwrap();
    }
    let bus = Bus::new(root.join("bus")).unwrap();
    say(&bus, &skills, "first");
    let stderr = root.join("stderr");
    let _child = Running(
        Command::new(env!("CARGO_BIN_EXE_pai-skills"))
            .env_clear()
            .env("PAI_SKILLS_ANY_ASKER", "on")
            .env("PAI_SKILLS_ASK", "skip")
            .env("PAI_SKILLS_DAILY_FILE", root.join("state/daily.json"))
            .arg("--trust-clock")
            .args(["--zone", "UTC", "--boot-id", "folder-host"])
            .arg("--dir")
            .arg(&skills)
            .arg("--bus-root")
            .arg(root.join("bus"))
            .arg("--tools-dir")
            .arg(root.join("tools"))
            .arg("--say-socket")
            .arg(root.join("say.sock"))
            .arg("--actions-socket")
            .arg(root.join("actions.sock"))
            .arg("--gaze-socket")
            .arg(root.join("gaze.sock"))
            .arg("--mood-socket")
            .arg(root.join("mood.sock"))
            .stdout(Stdio::null())
            .stderr(fs::File::create(&stderr).unwrap())
            .spawn()
            .unwrap(),
    );
    let tools = root.join("tools");
    dance_offered(&tools, true, &stderr);
    // Taken out with nothing said: the program, which looks at the folder
    // every 2 s, still offers it three looks later.
    fs::remove_dir_all(skills.join("curtsy")).unwrap();
    std::thread::sleep(Duration::from_secs(7));
    dance_offered(&tools, true, &stderr);
    // Said changed: read again.
    say(&bus, &skills, "second");
    dance_offered(&tools, false, &stderr);
    // Another folder said is not this one's: the folder is looked at.
    say(&bus, &root.join("elsewhere"), "third");
    copy(&a_core_skill(), &skills.join("curtsy"));
    dance_offered(&tools, true, &stderr);
}

#[test]
fn the_manage_helper_says_the_folder_after_an_install() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let skills = root.join("skills");
    copy(&a_core_skill(), &skills.join("curtsy"));
    fs::create_dir(root.join("state")).unwrap();
    let bus = Bus::new(root.join("bus")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_pai-skills"))
        .env("PAI_BUS_ROOT", root.join("bus"))
        .arg("install")
        .arg("--dir")
        .arg(&skills)
        .arg("--state-dir")
        .arg(root.join("state"))
        .arg(a_core_skill().with_file_name("desk-tutor"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(skills.join("desk-tutor").is_dir());
    let said = bus
        .latest(SkillFolder::TOPIC)
        .unwrap()
        .unwrap_or_else(|| {
            panic!(
                "skills/folder not said: {}",
                String::from_utf8_lossy(&out.stderr)
            )
        })
        .parse::<SkillFolder>()
        .unwrap();
    assert_eq!(
        said,
        SkillFolder::now(&skills.to_string_lossy(), &skills),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `say-folder` says the folder for a write by anything else; another
/// `--dir` than the product's is never said on the lamp's bus, only on one
/// `PAI_BUS_ROOT` names.
#[test]
fn say_folder_says_only_the_product_folder_on_the_lamps_bus() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let skills = root.join("skills");
    copy(&a_core_skill(), &skills.join("curtsy"));
    let say_folder = |bus_root: &Path| {
        Command::new(env!("CARGO_BIN_EXE_pai-skills"))
            .env("PAI_BUS_ROOT", bus_root)
            .arg("say-folder")
            .arg("--dir")
            .arg(&skills)
            .output()
            .unwrap()
    };
    // The lamp's bus: not said, and nothing opened there.
    let out = say_folder(Path::new(pai_bus::DEFAULT_ROOT));
    assert!(out.status.success(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("is not the product's skills folder"),
        "{out:?}"
    );
    // A bus of its own: said, once.
    let bus = Bus::new(root.join("bus")).unwrap();
    let out = say_folder(&root.join("bus"));
    assert!(out.status.success(), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stdout).starts_with("skills/folder said for"),
        "{out:?}"
    );
    let said = bus
        .latest(SkillFolder::TOPIC)
        .unwrap()
        .unwrap()
        .parse::<SkillFolder>()
        .unwrap();
    assert_eq!(said, SkillFolder::now(&skills.to_string_lossy(), &skills));
    let out = say_folder(&root.join("bus"));
    assert!(
        String::from_utf8_lossy(&out.stdout).starts_with("skills/folder already said so"),
        "{out:?}"
    );
}
