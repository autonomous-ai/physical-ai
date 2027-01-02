//! The process runner against a fake `codex` / `claude`: a shell script
//! that prints a recorded stream (`tests/fixtures`) and then does what the
//! test needs (sleeps, ignores SIGTERM, starts a child of its own).

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::{Config, Session};
use crate::{AgentSession, Error, Outcome, Phase, Turn, TurnKind};

const CODEX: &str = include_str!("../../tests/fixtures/codex-0.165/tool-and-answer.jsonl");
const CODEX_FAILED: &str = include_str!("../../tests/fixtures/codex-0.165/failed.jsonl");
const CLAUDE: &str = include_str!("../../tests/fixtures/claude-2.1.293/tool-and-answer.jsonl");
const CLAUDE_FAILED: &str = include_str!("../../tests/fixtures/claude-2.1.293/failed.jsonl");

/// A fake program in its own folder: prints `stream`, then runs `then`.
/// Its arguments are kept in `args` there.
fn fake(stream: &str, then: &str) -> (tempfile::TempDir, Config) {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    std::fs::write(d.join("stream.jsonl"), stream).unwrap();
    let program = d.join("agent");
    std::fs::write(
        &program,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{0}/args'\npwd >> '{0}/cwd'\ncat '{0}/stream.jsonl'\n{then}\n",
            d.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let cfg = Config {
        program,
        work_dir: d.to_path_buf(),
        max_runs: 2,
        grace: Duration::from_millis(300),
        gate: None,
        kept: None,
    };
    (dir, cfg)
}

fn quiet(s: Session) -> Session {
    s.with_logger(Arc::new(|_: &str| {}))
}

fn turn(id: &str) -> Turn {
    Turn {
        work: None,
        task_id: id.to_owned(),
        message: format!("New task {id}: say hi"),
        kind: TurnKind::Spoken,
        folder: None,
    }
}

fn until(what: &str, ok: impl Fn() -> bool) {
    let by = Instant::now() + Duration::from_secs(5);
    while !ok() {
        assert!(Instant::now() < by, "never: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn alive(pid: &str) -> bool {
    std::process::Command::new("kill")
        .args(["-0", pid.trim()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[test]
fn a_codex_answer_and_its_tool_are_read_from_the_stream() {
    let (dir, cfg) = fake(CODEX, "");
    let mut s = quiet(crate::codex::session(cfg));
    s.ready(Duration::ZERO).unwrap();
    let run = s.send(&turn("t1")).unwrap();
    let Outcome::Answered { text, progress } = s.wait(&run, Duration::from_secs(5)).unwrap() else {
        panic!("not answered")
    };
    assert_eq!(text, "Done: hi");
    assert_eq!(progress.tools_done, 1);
    assert_eq!(progress.last_tool.unwrap().name, "command_execution");
    let args = std::fs::read_to_string(dir.path().join("args")).unwrap();
    assert_eq!(
        args.lines().collect::<Vec<_>>(),
        [
            "exec",
            "--json",
            "--skip-git-repo-check",
            "New task t1: say hi"
        ]
    );
}

#[test]
fn a_claude_answer_is_its_result() {
    let (_dir, cfg) = fake(CLAUDE, "");
    let mut s = quiet(crate::claude::session(cfg));
    let run = s.send(&turn("t1")).unwrap();
    let Outcome::Answered { text, progress } = s.wait(&run, Duration::from_secs(5)).unwrap() else {
        panic!("not answered")
    };
    assert_eq!(text, "Done: hi");
    assert_eq!(progress.last_tool.unwrap().name, "Bash");
}

#[test]
fn a_running_tool_shows_in_progress() {
    let started = "{\"type\":\"turn.started\"}\n{\"type\":\"item.started\",\"item\":{\"id\":\"item_1\",\"type\":\"command_execution\",\"command\":\"make\",\"status\":\"in_progress\"}}\n";
    let (_dir, cfg) = fake(started, "sleep 30");
    let mut s = quiet(crate::codex::session(cfg));
    let run = s.send(&turn("t1")).unwrap();
    until("the tool", || {
        s.progress(&run).is_some_and(|p| p.phase == Phase::Tool)
    });
    let tool = s.progress(&run).unwrap().last_tool.unwrap();
    assert!(tool.running);
    assert_eq!(tool.brief, "make");
    s.abort(&run).unwrap();
}

#[test]
fn an_error_end_fails_the_run_with_its_words() {
    let (_dir, cfg) = fake(CODEX_FAILED, "exit 1");
    let mut s = quiet(crate::codex::session(cfg));
    let run = s.send(&turn("t1")).unwrap();
    let Outcome::Failed { why, .. } = s.wait(&run, Duration::from_secs(5)).unwrap() else {
        panic!("not failed")
    };
    assert!(why.contains("model refused the key"), "{why}");

    let (_dir, cfg) = fake(CLAUDE_FAILED, "exit 1");
    let mut s = quiet(crate::claude::session(cfg));
    let run = s.send(&turn("t2")).unwrap();
    let Outcome::Failed { why, .. } = s.wait(&run, Duration::from_secs(5)).unwrap() else {
        panic!("not failed")
    };
    assert_eq!(why, "API Error: 400 model refused the key");
}

#[test]
fn a_process_gone_with_no_end_fails_with_the_last_error_it_said() {
    let retry = "{\"type\":\"turn.started\"}\n{\"type\":\"error\",\"message\":\"Reconnecting... waiting for network\"}\n";
    let (_dir, cfg) = fake(retry, "exit 1");
    let mut s = quiet(crate::codex::session(cfg));
    let run = s.send(&turn("t1")).unwrap();
    let Outcome::Failed { why, .. } = s.wait(&run, Duration::from_secs(5)).unwrap() else {
        panic!("not failed")
    };
    assert_eq!(why, "Reconnecting... waiting for network");
}

#[test]
fn a_stop_mid_run_kills_the_whole_group_and_says_stopped() {
    let (dir, cfg) = fake(
        "{\"type\":\"turn.started\"}\n",
        "sleep 300 &\necho $! > \"$(dirname \"$0\")/child\"\nwait",
    );
    let mut s = quiet(crate::codex::session(cfg));
    let run = s.send(&turn("t1")).unwrap();
    let pid_file = dir.path().join("child");
    until("the child started", || {
        std::fs::read_to_string(&pid_file).is_ok_and(|p| p.ends_with('\n'))
    });
    let pid = std::fs::read_to_string(&pid_file).unwrap();
    assert!(alive(&pid));
    s.abort(&run).unwrap();
    let Outcome::Aborted { confirmed, .. } = s.wait(&run, Duration::ZERO).unwrap() else {
        panic!("not aborted")
    };
    assert!(confirmed, "stopped, as Hermes's cancelled");
    until("the group's child gone", || !alive(&pid));
}

#[test]
fn a_process_that_ignores_sigterm_is_killed_after_the_grace() {
    let (dir, cfg) = fake(
        "{\"type\":\"turn.started\"}\n",
        "trap '' TERM\n: > \"$(dirname \"$0\")/deaf\"\nwhile :; do sleep 0.1; done",
    );
    let mut s = quiet(crate::codex::session(cfg));
    let run = s.send(&turn("t1")).unwrap();
    until("started", || {
        s.progress(&run).is_some_and(|p| p.phase == Phase::Thinking)
    });
    // It says that it has started before it ignores SIGTERM: one that came in between ended it at once.
    let deaf = dir.path().join("deaf");
    until("it ignores SIGTERM", || deaf.exists());
    let began = Instant::now();
    s.abort(&run).unwrap();
    assert!(
        began.elapsed() >= Duration::from_millis(300),
        "SIGKILL after the grace"
    );
    assert!(matches!(
        s.wait(&run, Duration::ZERO).unwrap(),
        Outcome::Aborted {
            confirmed: true,
            ..
        }
    ));
}

#[test]
fn runs_past_the_cap_wait_until_one_ends() {
    let (_dir, mut cfg) = fake("{\"type\":\"turn.started\"}\n", "sleep 30");
    cfg.max_runs = 1;
    let mut s = quiet(crate::claude::session(cfg));
    let first = s.send(&turn("t1")).unwrap();
    assert!(matches!(s.send(&turn("t2")), Err(Error::Full(_))));
    assert_eq!(s.running().len(), 1);
    s.abort(&first).unwrap();
    let second = s.send(&turn("t2")).unwrap();
    assert_eq!(s.known("t2"), Some(second.clone()));
    s.abort(&second).unwrap();
}

#[test]
fn not_ready_until_installed() {
    let mut s = quiet(crate::codex::session(Config::lamp("codex-not-here")));
    let Err(Error::NotReady(why)) = s.ready(Duration::ZERO) else {
        panic!("ready with no program")
    };
    assert!(why.contains("not installed"), "{why}");
    assert!(matches!(s.send(&turn("t1")), Err(Error::NotReady(_))));
    assert!(!Path::new("/usr/local/bin/codex-not-here").exists());
}

/// #9646, #9647: a skill's run reaches the program with its kind's
/// arguments (Claude Code: the launcher alone allowed), the words last.
#[test]
fn a_skill_turn_reaches_the_program_with_its_kinds_arguments() {
    let (dir, cfg) = fake(CLAUDE, "");
    let mut s = quiet(crate::claude::session(cfg));
    let mut skill = turn("t1");
    skill.kind = TurnKind::SkillTask;
    let run = s.send(&skill).unwrap();
    assert!(matches!(
        s.wait(&run, Duration::from_secs(5)).unwrap(),
        Outcome::Answered { .. }
    ));
    let args = std::fs::read_to_string(dir.path().join("args")).unwrap();
    assert_eq!(
        args.lines().collect::<Vec<_>>(),
        crate::claude::args("New task t1: say hi", TurnKind::SkillTask)
    );
    assert!(args.contains("Bash(/usr/local/lib/pai/skill-start:*)\n-p\n"));
}

/// #9646, #9647 (P3-1): the lamp's work root is `/var/lib/pai-<engine>/work`,
/// never the agent's config home; a session is ready only with it there.
#[test]
fn the_lamps_work_root_is_not_the_config_home() {
    assert_eq!(
        Config::lamp("codex").work_dir,
        Path::new("/var/lib/pai-codex/work")
    );
    assert_eq!(
        Config::lamp("claude").work_dir,
        Path::new("/var/lib/pai-claude/work")
    );
    let (dir, mut cfg) = fake(CODEX, "");
    cfg.work_dir = dir.path().join("work");
    let mut s = quiet(crate::codex::session(cfg));
    let Err(Error::NotReady(why)) = s.ready(Duration::ZERO) else {
        panic!("ready with no work root")
    };
    assert!(why.contains("no work folder"), "{why}");
    std::fs::create_dir(dir.path().join("work")).unwrap();
    s.ready(Duration::ZERO).unwrap();
}

/// The folders the fake program ran in, in order.
fn cwds(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("cwd"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

/// #9646, #9647 (P3-1): each turn works in a fresh folder of its own in the
/// work root, gone once its process ended, answered or stopped, when the
/// turn wrote nothing in it (one with files stays, #13400); a make's
/// turn works in its own folder, which stays (pai-tasks removes it).
#[test]
fn each_turn_works_in_a_fresh_folder_gone_after_it() {
    let (dir, cfg) = fake(CODEX, "");
    let mut s = quiet(crate::codex::session(cfg));
    for id in ["t1", "t2"] {
        let run = s.send(&turn(id)).unwrap();
        assert!(matches!(
            s.wait(&run, Duration::from_secs(5)).unwrap(),
            Outcome::Answered { .. }
        ));
    }
    let seen = cwds(dir.path());
    assert_eq!(seen.len(), 2, "{seen:?}");
    assert_ne!(seen[0], seen[1]);
    let root = std::fs::canonicalize(dir.path()).unwrap();
    for cwd in &seen {
        let cwd = Path::new(cwd);
        assert_eq!(cwd.parent(), Some(root.as_path()), "{cwd:?}");
        until("its folder gone", || !cwd.exists());
    }
    // A stopped turn's folder goes too.
    let (dir, cfg) = fake("{\"type\":\"turn.started\"}\n", "sleep 30");
    let mut s = quiet(crate::codex::session(cfg));
    let run = s.send(&turn("t3")).unwrap();
    until("started", || cwds(dir.path()).len() == 1);
    let cwd = cwds(dir.path())[0].clone();
    assert!(Path::new(&cwd).is_dir());
    s.abort(&run).unwrap();
    until("the stopped turn's folder gone", || {
        !Path::new(&cwd).exists()
    });
    // A make's or a skill run's turn: the run's own folder, left in place.
    for (kind, name) in [(TurnKind::Make, "make-1"), (TurnKind::SkillTask, "skill-1")] {
        let (dir, cfg) = fake(CLAUDE, "");
        let mut s = quiet(crate::claude::session(cfg));
        let own = dir.path().join(name);
        std::fs::create_dir(&own).unwrap();
        let mut its = turn("t4");
        its.kind = kind;
        its.folder = Some(own.clone());
        let run = s.send(&its).unwrap();
        let _ = s.wait(&run, Duration::from_secs(5)).unwrap();
        assert_eq!(
            cwds(dir.path()),
            [std::fs::canonicalize(&own).unwrap().display().to_string()]
        );
        assert!(own.is_dir());
    }
}

/// #13400: a turn's files outlive its process, answered, failed or
/// stopped: its folder in the work root is kept with them, so a file job's
/// output is still there to reach once the job is done.
#[test]
fn a_turns_files_are_kept_after_its_process_ends() {
    // Answered: its end is told before its process exits, so the file is
    // looked at once the process is gone (reaped), which may be just
    // before the folder's drop runs: no regression guard alone. The failed
    // and stopped ends below are told only after the drop, so they are.
    let (dir, cfg) = fake(
        CODEX,
        "date > time-log.txt\necho $$ > \"$(dirname \"$0\")/pid\"",
    );
    let mut s = quiet(crate::codex::session(cfg));
    let run = s.send(&turn("t1")).unwrap();
    assert!(matches!(
        s.wait(&run, Duration::from_secs(5)).unwrap(),
        Outcome::Answered { .. }
    ));
    let pid_file = dir.path().join("pid");
    until("its pid", || {
        std::fs::read_to_string(&pid_file).is_ok_and(|p| p.ends_with('\n'))
    });
    let pid = std::fs::read_to_string(&pid_file).unwrap();
    until("its process gone", || !alive(&pid));
    let log = dir.path().join(&run.0).join("time-log.txt");
    assert!(log.is_file(), "the answered turn's file is gone");
    // Failed (gone with no end) and stopped: each end is told only after
    // the process is gone, so the file is looked at once it is told.
    let (dir, cfg) = fake("{\"type\":\"turn.started\"}\n", "date > time-log.txt");
    let mut s = quiet(crate::codex::session(cfg));
    let run = s.send(&turn("t2")).unwrap();
    assert!(matches!(
        s.wait(&run, Duration::from_secs(5)).unwrap(),
        Outcome::Failed { .. }
    ));
    let log = dir.path().join(&run.0).join("time-log.txt");
    assert!(log.is_file(), "the failed turn's file is gone");
    let (dir, cfg) = fake(
        "{\"type\":\"turn.started\"}\n",
        "date > time-log.txt\nsleep 30",
    );
    let mut s = quiet(crate::codex::session(cfg));
    let run = s.send(&turn("t3")).unwrap();
    let log = dir.path().join(&run.0).join("time-log.txt");
    until("its file written", || log.is_file());
    s.abort(&run).unwrap();
    assert!(matches!(
        s.wait(&run, Duration::ZERO).unwrap(),
        Outcome::Aborted {
            confirmed: true,
            ..
        }
    ));
    assert!(log.is_file(), "the stopped turn's file is gone");
}

/// #13400: the owner's "forget everything" ([`super::forget`], pai-tasks'
/// `forget_sessions`) removes every turn's folder in the work root with its
/// files, a kept one (a folder it made read-only in it too) and one still
/// in use, and keeps the root; a link in it is removed, not followed.
/// Asked again, or of a root not there or a link, it has nothing to forget.
#[test]
fn the_owners_forget_everything_removes_every_turns_kept_files() {
    let (dir, mut cfg) = fake(CODEX, "date > time-log.txt");
    let root = dir.path().join("work");
    std::fs::create_dir(&root).unwrap();
    cfg.work_dir = root.clone();
    let mut s = quiet(crate::codex::session(cfg));
    let run = s.send(&turn("t1")).unwrap();
    assert!(matches!(
        s.wait(&run, Duration::from_secs(5)).unwrap(),
        Outcome::Answered { .. }
    ));
    let kept = root.join(&run.0);
    until("its file kept", || kept.join("time-log.txt").is_file());
    // A folder the turn made read-only, with a file in it.
    use std::os::unix::fs::PermissionsExt;
    let locked = kept.join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::write(locked.join("notes.txt"), "the person's").unwrap();
    // A link in it to a read-only folder outside: the opening up never
    // follows it.
    let fenced = dir.path().join("fenced");
    std::fs::create_dir(&fenced).unwrap();
    std::os::unix::fs::symlink(&fenced, locked.join("out")).unwrap();
    std::fs::set_permissions(&fenced, std::fs::Permissions::from_mode(0o500)).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
    assert!(
        std::fs::write(locked.join("probe"), "").is_err(),
        "run as root: a read-only folder blocks nothing here"
    );
    let outside = dir.path().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("keep.txt"), "not a turn's").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
    assert!(
        super::forget(&root).unwrap(),
        "there was something to forget"
    );
    assert!(!kept.exists(), "the kept turn's files are still there");
    assert!(std::fs::symlink_metadata(root.join("link")).is_err());
    assert!(outside.join("keep.txt").is_file(), "the link was followed");
    let mode = std::fs::metadata(&fenced).unwrap().permissions().mode();
    assert_eq!(
        mode & 0o777,
        0o500,
        "the link in the turn's folder was followed"
    );
    std::fs::set_permissions(&fenced, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(root.is_dir(), "the work root is kept");
    assert!(!super::forget(&root).unwrap());
    assert!(!super::forget(&dir.path().join("not-here")).unwrap());
    // A work root that is a link is no work root: nothing behind it goes.
    let linked = dir.path().join("linked-work");
    std::os::unix::fs::symlink(&outside, &linked).unwrap();
    assert!(!super::forget(&linked).unwrap());
    assert!(
        outside.join("keep.txt").is_file(),
        "the root's link was followed"
    );
    // A turn still running loses its folder too.
    let (dir, mut cfg) = fake(
        "{\"type\":\"turn.started\"}\n",
        "date > time-log.txt\nsleep 30",
    );
    let root = dir.path().join("work");
    std::fs::create_dir(&root).unwrap();
    cfg.work_dir = root.clone();
    let mut s = quiet(crate::codex::session(cfg));
    let run = s.send(&turn("t2")).unwrap();
    let folder = root.join(&run.0);
    until("its file written", || folder.join("time-log.txt").is_file());
    assert!(super::forget(&root).unwrap());
    assert!(!folder.exists(), "the running turn's files are still there");
    s.abort(&run).unwrap();
    assert!(!folder.exists());
}

/// #13400: as a turn starts, kept turn folders past the newest the session
/// keeps go, the oldest first, as pai-tasks' work records past their count
/// go; age alone takes none (the Lead, 1 Jan). A run not yet waited on
/// keeps its folder and is not counted, and what is no folder stays.
#[test]
fn kept_turn_folders_past_the_newest_go_as_a_turn_starts() {
    let hour = Duration::from_secs(3_600);
    let aged = |folder: &Path, ago: Duration| {
        std::fs::create_dir(folder).unwrap();
        std::fs::write(folder.join("time-log.txt"), "09:00").unwrap();
        let at = std::time::SystemTime::now() - ago;
        std::fs::File::open(folder)
            .unwrap()
            .set_modified(at)
            .unwrap();
    };
    let left = |root: &Path| {
        let mut names: Vec<String> = std::fs::read_dir(root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    let (dir, mut cfg) = fake(CODEX, "");
    let root = dir.path().join("work");
    std::fs::create_dir(&root).unwrap();
    cfg.work_dir = root.clone();
    aged(&root.join("codex-9-month-old"), 30 * 24 * hour);
    aged(&root.join("codex-2-third"), 3 * hour);
    aged(&root.join("codex-3-second"), 2 * hour);
    aged(&root.join("codex-4-newest"), hour);
    std::fs::write(root.join("not-a-folder"), "").unwrap();
    // Named against their age, so only the time orders them.
    let all = [
        "codex-2-third",
        "codex-3-second",
        "codex-4-newest",
        "codex-9-month-old",
        "not-a-folder",
    ];
    let newest = ["codex-3-second", "codex-4-newest", "not-a-folder"];
    // Room for four: a month-old one stays. Room for two: the two oldest go.
    for (most, left_then) in [(4, &all[..]), (2, &newest[..])] {
        let mut cfg = cfg.clone();
        cfg.kept = Some(most);
        let mut s = quiet(crate::codex::session(cfg));
        let run = s.send(&turn("t1")).unwrap();
        let _ = s.wait(&run, Duration::from_secs(5)).unwrap();
        until("the turn's own empty folder gone", || {
            !root.join(&run.0).exists()
        });
        assert_eq!(left(&root), left_then, "with room for {most}");
    }
    // A kept folder's time is its run's end, whatever the turn set it to.
    let (dir, mut cfg) = fake(
        "{\"type\":\"turn.started\"}\n",
        "date > time-log.txt\ntouch -t 200001010000 .",
    );
    cfg.work_dir = dir.path().join("work");
    std::fs::create_dir(&cfg.work_dir).unwrap();
    let mut s = quiet(crate::codex::session(cfg.clone()));
    let run = s.send(&turn("t4")).unwrap();
    assert!(matches!(
        s.wait(&run, Duration::from_secs(5)).unwrap(),
        Outcome::Failed { .. }
    ));
    let changed = std::fs::metadata(cfg.work_dir.join(&run.0))
        .unwrap()
        .modified()
        .unwrap();
    assert!(
        changed.elapsed().unwrap_or_default() < hour,
        "a kept folder's time is not its run's end"
    );
    // A run still going keeps its folder, however old.
    let (dir, mut cfg) = fake(
        "{\"type\":\"turn.started\"}\n",
        "date > time-log.txt\nsleep 30",
    );
    let root = dir.path().join("work");
    std::fs::create_dir(&root).unwrap();
    cfg.work_dir = root.clone();
    cfg.kept = Some(0);
    let mut s = quiet(crate::codex::session(cfg));
    let first = s.send(&turn("t2")).unwrap();
    let folder = root.join(&first.0);
    until("its file written", || folder.join("time-log.txt").is_file());
    let at = std::time::SystemTime::now() - 30 * 24 * hour;
    std::fs::File::open(&folder)
        .unwrap()
        .set_modified(at)
        .unwrap();
    aged(&root.join("codex-1-ended"), hour);
    let second = s.send(&turn("t3")).unwrap();
    assert!(
        folder.join("time-log.txt").is_file(),
        "the running turn's folder went"
    );
    assert!(!root.join("codex-1-ended").exists(), "past a count of none");
    s.abort(&first).unwrap();
    s.abort(&second).unwrap();
}

/// #9646, #9647 (P2-2 on #9947): a session whose gate says no (pai-tasks':
/// the agent's program is not lamp-update's namespaced one) is not ready,
/// and a spoken turn is refused with nothing started.
#[test]
fn a_closed_gate_refuses_every_turn() {
    let (dir, mut cfg) = fake(CODEX, "");
    cfg.gate = Some(|| Err("not in its own namespace".into()));
    let mut s = quiet(crate::codex::session(cfg));
    let Err(Error::NotReady(why)) = s.ready(Duration::ZERO) else {
        panic!("ready with the gate closed")
    };
    assert_eq!(why, "not in its own namespace");
    assert!(matches!(s.send(&turn("t1")), Err(Error::NotReady(_))));
    assert!(!dir.path().join("args").exists(), "nothing started");
    let (_dir, mut cfg) = fake(CODEX, "");
    cfg.gate = Some(|| Ok(()));
    let mut s = quiet(crate::codex::session(cfg));
    s.ready(Duration::ZERO).unwrap();
}
