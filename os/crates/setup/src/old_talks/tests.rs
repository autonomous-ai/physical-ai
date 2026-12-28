use super::*;
use std::os::unix::fs::symlink;

/// A folder of one test's own, gone when it is dropped.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("old-talks-{}-{next}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const DAY: u64 = 24 * 60 * 60;
const OLD_RUN: &str = "0123456789abcdef0123456789abcdef";
const NEW_RUN: &str = "fedcba9876543210fedcba9876543210";

struct Lamp {
    root: Folder,
    now: SystemTime,
}

impl Lamp {
    fn new() -> Self {
        Self {
            root: Folder::new(),
            now: SystemTime::now(),
        }
    }

    fn at(&self, path: &str) -> PathBuf {
        self.root.path().join(path.trim_start_matches('/'))
    }

    fn voice(&self, path: &str) -> PathBuf {
        self.at(VOICE).join(path)
    }

    fn put(&self, path: &str, text: &str, days: u64) {
        let path = self.voice(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        self.aged(&path, days);
    }

    fn aged(&self, path: &Path, days: u64) {
        fs::File::open(path)
            .unwrap()
            .set_modified(self.now - Duration::from_secs(days * DAY))
            .unwrap();
    }

    /// A run's folder whose every part is `days` old.
    fn session(&self, folder: &str, days: u64) {
        self.put(&format!("{folder}/metadata/events-0.jsonl"), "talk", days);
        for folder in [format!("{folder}/metadata"), folder.to_owned()] {
            self.aged(&self.voice(&folder), days);
        }
    }

    fn run(&mut self) -> Ran {
        run(self.root.path(), self.now, true).unwrap()
    }

    fn done(&self) -> bool {
        self.at(DONE).exists()
    }
}

#[test]
fn a_record_of_13_days_stays_and_one_of_15_goes() {
    let mut lamp = Lamp::new();
    lamp.session(&format!("sessions/{OLD_RUN}"), 15);
    lamp.session(&format!("sessions/{NEW_RUN}"), 13);
    lamp.put("first-output/first-output-1-1.jsonl", "heard", 15);
    lamp.put("first-output/first-output-2-2.jsonl", "heard", 13);
    let ran = lamp.run();
    assert_eq!((ran.removed, ran.left), (2, 2));
    assert!(!lamp.voice(&format!("sessions/{OLD_RUN}")).exists());
    assert!(!lamp.voice("first-output/first-output-1-1.jsonl").exists());
    assert!(lamp.voice(&format!("sessions/{NEW_RUN}")).exists());
    assert!(lamp.voice("first-output/first-output-2-2.jsonl").exists());
    assert!(!lamp.done());
}

#[test]
fn a_run_still_written_to_stays_however_old_its_folder() {
    let mut lamp = Lamp::new();
    let folder = format!("sessions/{OLD_RUN}");
    lamp.session(&folder, 40);
    lamp.put(&format!("{folder}/metadata/events-1.jsonl"), "talk", 1);
    lamp.aged(&lamp.voice(&format!("{folder}/metadata")), 40);
    assert_eq!(lamp.run().removed, 0);
}

#[test]
fn anything_else_in_the_folder_stays() {
    let mut lamp = Lamp::new();
    lamp.session(&format!("sessions/{OLD_RUN}"), 40);
    let others = [
        "near-call.json",
        "history-marks.json",
        "privacy-pending.json",
        "onboarding/done.json",
        "mute/record.json",
        "marked/copy.jsonl",
        "sessions/notes.txt",
        "sessions/not-a-run/events-0.jsonl",
        "first-output/notes.txt",
        "first-output/other-1.jsonl",
    ];
    for path in others {
        lamp.put(path, "kept", 400);
    }
    // A link named like a record is not followed.
    symlink(
        lamp.voice("onboarding"),
        lamp.voice(&format!("sessions/{NEW_RUN}")),
    )
    .unwrap();
    assert_eq!(lamp.run().removed, 1);
    for path in others {
        assert!(lamp.voice(path).exists(), "{path}");
    }
}

#[test]
fn with_the_keep_file_nothing_is_removed_and_it_is_asked_at_each_run() {
    let mut lamp = Lamp::new();
    lamp.session(&format!("sessions/{OLD_RUN}"), 40);
    lamp.put("first-output/first-output-1-1.jsonl", "heard", 40);
    lamp.put("keep-talks", "", 40);
    let ran = lamp.run();
    assert_eq!((ran.removed, ran.left, ran.keep), (0, 2, Some(Keep::There)));
    assert!(!lamp.done());
    fs::remove_file(lamp.voice("keep-talks")).unwrap();
    // A link to nowhere is there all the same.
    symlink("/no/such/file", lamp.voice("keep-talks")).unwrap();
    assert_eq!(lamp.run().keep, Some(Keep::There));
    // Really not there: the two weeks go on.
    fs::remove_file(lamp.voice("keep-talks")).unwrap();
    let ran = lamp.run();
    assert_eq!((ran.removed, ran.keep), (2, None));
}

#[test]
fn a_keep_file_that_cannot_be_asked_about_keeps_every_record_and_says_so_each_run() {
    let mut lamp = Lamp::new();
    // A broken folder: the voice's folder is a plain file, so asking fails
    // and not with "not found".
    fs::create_dir_all(lamp.at("/var/lib/pai")).unwrap();
    fs::write(lamp.at(VOICE), "").unwrap();
    for _ in 0..2 {
        let ran = lamp.run();
        assert!(matches!(ran.keep, Some(Keep::Unknown(_))), "{ran:?}");
        assert_eq!(ran.removed, 0);
        assert!(!lamp.done());
    }
}

#[test]
fn no_right_to_ask_for_the_keep_file_keeps_every_record() {
    use std::os::unix::fs::PermissionsExt;
    let lamp = Lamp::new();
    let record = format!("sessions/{OLD_RUN}");
    lamp.session(&record, 40);
    let mode =
        |mode| fs::set_permissions(lamp.voice(""), fs::Permissions::from_mode(mode)).unwrap();
    mode(0o000);
    // Root may ask whatever the mode says.
    let barred = fs::symlink_metadata(lamp.voice("keep-talks"))
        .is_err_and(|error| error.kind() == io::ErrorKind::PermissionDenied);
    let ran = run(lamp.root.path(), lamp.now, true);
    mode(0o700);
    if barred {
        let ran = ran.unwrap();
        assert!(matches!(ran.keep, Some(Keep::Unknown(_))), "{ran:?}");
        assert!(lamp.voice(&record).exists());
    }
}

#[test]
fn it_ends_once_the_last_record_is_gone() {
    let mut lamp = Lamp::new();
    lamp.session(&format!("sessions/{OLD_RUN}"), 13);
    assert_eq!(lamp.run().left, 1);
    assert!(!lamp.done());
    lamp.now += Duration::from_secs(DAY);
    assert_eq!(lamp.run().removed, 1);
    assert!(lamp.done());
    let service = include_str!("../../../../deploy/product/pai-setup-old-talks.service");
    assert!(service.contains("ConditionPathExists=!/var/lib/pai/voice/onboarding/old-talks-done"));
    assert!(
        service
            .contains("ExecCondition=/bin/sh -c '! systemctl is-active --quiet pai-voice.service'")
    );
}

#[test]
fn a_waiting_forget_stays_as_it_is_and_the_records_go_by_age() {
    let mut lamp = Lamp::new();
    lamp.session(&format!("sessions/{OLD_RUN}"), 40);
    let waiting = r#"{"all":["p-1"],"ids":{"":["e.:1"]}}"#;
    lamp.put("history-forget.json", waiting, 40);
    assert_eq!(lamp.run().removed, 1);
    assert_eq!(
        fs::read_to_string(lamp.voice("history-forget.json")).unwrap(),
        waiting
    );
    assert!(lamp.done());
}

#[test]
fn a_record_that_cannot_be_removed_is_left_and_the_rest_go() {
    use std::os::unix::fs::PermissionsExt;
    let mut lamp = Lamp::new();
    let stuck = format!("sessions/.lamp-records-trash/{OLD_RUN}");
    lamp.session(&stuck, 40);
    lamp.session(&format!("sessions/{NEW_RUN}"), 40);
    let metadata = lamp.voice(&format!("{stuck}/metadata"));
    let mode = |mode| fs::set_permissions(&metadata, fs::Permissions::from_mode(mode)).unwrap();
    mode(0o500);
    // Root removes whatever the mode says.
    let barred = fs::write(metadata.join("probe"), "").is_err();
    let ran = lamp.run();
    mode(0o700);
    if barred {
        assert_eq!((ran.removed, ran.left), (1, 1));
        assert!(lamp.voice(&stuck).exists());
        assert!(!lamp.voice(&format!("sessions/{NEW_RUN}")).exists());
        assert!(!lamp.done());
    }
}

#[test]
fn until_the_clock_is_set_no_record_is_removed() {
    let mut lamp = Lamp::new();
    lamp.session(&format!("sessions/{OLD_RUN}"), 40);
    let ran = run(lamp.root.path(), lamp.now, false).unwrap();
    assert_eq!((ran.removed, ran.left), (0, 1));
    assert!(!lamp.done());
    assert_eq!(lamp.run().removed, 1);
}

#[test]
fn it_is_not_done_while_the_lamp_still_has_the_old_voices_unit() {
    let mut lamp = Lamp::new();
    let unit = lamp.at(OLD_VOICE);
    fs::create_dir_all(unit.parent().unwrap()).unwrap();
    // Stopped, starting or fallen over: the unit is there all the same.
    fs::write(&unit, "[Service]\n").unwrap();
    lamp.run();
    assert!(!lamp.done());
    lamp.session(&format!("sessions/{OLD_RUN}"), 40);
    assert_eq!(lamp.run().removed, 1);
    assert!(!lamp.done());
    fs::remove_file(&unit).unwrap();
    lamp.run();
    assert!(lamp.done());
}
