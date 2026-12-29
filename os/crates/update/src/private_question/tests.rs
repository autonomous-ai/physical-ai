use super::*;
use crate::records::{Build, State};
use std::os::unix::fs::symlink;

struct Lamp {
    root: tempfile::TempDir,
}

impl Lamp {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        for tool in TOOLS {
            let path = root.path().join(tool.trim_start_matches('/'));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        for part in PARTS.into_iter().chain(["selftest"]) {
            let folder = root.path().join(format!("opt/pai/{part}"));
            fs::create_dir_all(folder.join("build")).unwrap();
            fs::write(folder.join(format!("build/pai-{part}")), "").unwrap();
            symlink("build", folder.join("current")).unwrap();
        }
        let lamp = Self { root };
        lamp.build(7);
        lamp
    }

    fn records(&self) -> PathBuf {
        self.root.path().join("records")
    }

    fn build(&self, sequence: u64) {
        fs::create_dir_all(self.records()).unwrap();
        let state = State {
            installed: Some(Build {
                sequence,
                commit: String::new(),
            }),
            ..State::default()
        };
        fs::write(
            self.records().join("state.json"),
            serde_json::to_vec(&state).unwrap(),
        )
        .unwrap();
    }

    /// One call: what it said, how it ended, how many questions it asked.
    fn call(
        &self,
        wrong: bool,
        answer: fn() -> Result<(), Unproved>,
    ) -> (Vec<String>, Result<(), String>, u8) {
        let said = std::cell::RefCell::new(Vec::new());
        let mut asked = 0;
        let ended = by_hand(
            self.root.path(),
            &Records::new(self.records()),
            wrong,
            &mut |line| said.borrow_mut().push(line.to_owned()),
            &mut |_, _, _| {
                // The most is said before the question goes out.
                assert!(said.borrow()[0].starts_with("this call asks 1 paid question at most"));
                asked += 1;
                answer()
            },
        );
        (said.into_inner(), ended, asked)
    }

    /// The count last written.
    fn count(&self) -> Asked {
        let all: Vec<Asked> =
            serde_json::from_slice(&fs::read(self.records().join(COUNT)).unwrap()).unwrap();
        *all.last().unwrap()
    }
}

fn mismatched() -> Result<(), Unproved> {
    Err(Unproved {
        why: "heard other words".into(),
        wrong: true,
    })
}

fn unfinished() -> Result<(), Unproved> {
    Err("failed at reply".into())
}

#[test]
fn a_call_says_its_most_first_and_asks_once() {
    let lamp = Lamp::new();
    let (said, ended, asked) = lamp.call(false, || Ok(()));
    assert_eq!((ended, asked), (Ok(()), 1));
    assert!(
        said[0].ends_with("build 7 has been asked 0 of 6"),
        "{said:?}"
    );
    assert!(
        said[1].ends_with("asked 1 of 6, right 1, wrong 0"),
        "{said:?}"
    );
}

#[test]
fn the_six_count_over_all_calls_however_they_end() {
    let lamp = Lamp::new();
    for answer in [
        || Ok(()),
        || Ok(()),
        mismatched,
        unfinished,
        unfinished,
        mismatched,
    ] {
        assert_eq!(lamp.call(false, answer).2, 1);
    }
    let (_, ended, asked) = lamp.call(false, || Ok(()));
    assert_eq!(asked, 0);
    assert!(ended.unwrap_err().contains("has had its 6 questions"));
    assert_eq!((lamp.count().right, lamp.count().wrong), (2, 2));
    lamp.build(8);
    assert_eq!(lamp.call(false, || Ok(())).2, 1);
}

#[test]
fn a_call_broken_off_has_counted_what_it_asked() {
    let lamp = Lamp::new();
    let broken = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        lamp.call(false, || panic!("the power goes"))
    }));
    assert!(broken.is_err());
    assert_eq!(
        lamp.count(),
        Asked {
            build: 7,
            asked: 1,
            right: 0,
            wrong: 0
        }
    );
    let (said, ..) = lamp.call(false, || Ok(()));
    assert!(said[0].ends_with("has been asked 1 of 6"), "{said:?}");
}

#[test]
fn the_wrong_pair_on_purpose_passes_only_when_it_is_heard_as_wrong() {
    let lamp = Lamp::new();
    assert_eq!(lamp.call(true, mismatched).1, Ok(()));
    assert!(lamp.call(true, || Ok(())).1.is_err());
    assert!(lamp.call(true, unfinished).1.is_err());
    assert!(lamp.call(false, mismatched).1.is_err());
}

#[test]
fn nothing_is_asked_or_counted_without_what_the_guest_needs() {
    let lamp = Lamp::new();
    fs::remove_file(lamp.root.path().join(TOOLS[1].trim_start_matches('/'))).unwrap();
    let (_, ended, asked) = lamp.call(false, || Ok(()));
    assert!(ended.unwrap_err().contains("pocketsphinx_continuous"));
    assert_eq!(asked, 0);
    assert!(!lamp.records().join(COUNT).exists());
}

#[test]
fn an_unreadable_count_leaves_nothing_to_ask() {
    let lamp = Lamp::new();
    fs::write(lamp.records().join(COUNT), "torn").unwrap();
    assert_eq!(lamp.call(false, || Ok(())).2, 0);
}

#[test]
fn the_wrong_pair_is_asked_of_the_guest_by_its_word() {
    for (wrong, ending) in [
        (false, "--private-question 7 9"),
        (true, "--private-question 7 9 --wrong"),
    ] {
        let root = tempfile::tempdir().unwrap();
        units(root.path(), 7, 9, wrong).unwrap();
        let gate =
            fs::read_to_string(root.path().join("etc/systemd/system/pai-gate.service")).unwrap();
        assert!(
            gate.lines()
                .any(|line| line.starts_with("ExecStart=") && line.ends_with(ending)),
            "{gate}"
        );
    }
}

#[test]
fn a_mismatch_counts_although_the_guest_ends_in_failure() {
    let ended = |well, line: &str| judged(well, line, 7, 9);
    assert!(ended(false, "7 9 answer mismatch\n").unwrap_err().wrong);
    assert!(ended(true, "7 9 answer whole\n").is_ok());
    assert!(!ended(false, "7 9 answer whole\n").unwrap_err().wrong);
}

#[test]
fn an_earlier_build_that_returns_has_what_it_had() {
    let lamp = Lamp::new();
    for _ in 0..6 {
        assert_eq!(lamp.call(false, || Ok(())).2, 1);
    }
    lamp.build(8);
    assert_eq!(lamp.call(false, || Ok(())).2, 1);
    lamp.build(7);
    let (_, ended, asked) = lamp.call(false, || Ok(()));
    assert_eq!(asked, 0);
    assert!(ended.unwrap_err().contains("has had its 6 questions"));
}

#[test]
fn after_a_count_that_cannot_be_read_a_newer_build_starts_from_nothing() {
    let lamp = Lamp::new();
    fs::write(lamp.records().join(COUNT), "torn").unwrap();
    assert_eq!(lamp.call(false, || Ok(())).2, 0);
    lamp.build(8);
    assert_eq!(lamp.call(false, || Ok(())).2, 1);
}
