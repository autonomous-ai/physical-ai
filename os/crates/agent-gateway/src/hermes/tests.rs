//! The session against the fake API server ([`super::fake`]).

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::json;

use super::fake::{self, Fake};
use super::{ApprovalRequest, Config, Decision, Session, fence_policy};
use crate::{AgentSession, DROPPED, Error, Outcome, Phase, RunId, Turn, TurnKind};

const SECOND: Duration = Duration::from_secs(1);

fn quiet() -> super::Logger {
    Arc::new(|_: &str| {})
}

fn config(f: &Fake) -> Config {
    Config {
        url: f.url(),
        key_path: f.key_path(),
        state_path: Some(f.state_path()),
        pictures: vec![f.pictures()],
        call_timeout: 2 * SECOND,
        stream_idle: 2 * SECOND,
        settle: 2 * SECOND,
        poll: Duration::from_millis(50),
        recheck: Duration::from_millis(200),
        ..Config::default()
    }
}

fn session(f: &Fake) -> Session {
    Session::new(config(f)).with_logger(quiet())
}

fn ready(f: &Fake) -> Session {
    let mut s = session(f);
    s.ready(5 * SECOND).expect("ready");
    s
}

fn turn(task: &str, message: &str) -> Turn {
    Turn {
        task_id: task.to_owned(),
        work: None,
        message: message.to_owned(),
        kind: TurnKind::Spoken,
        folder: None,
    }
}

fn eventually(within: Duration, mut cond: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    cond()
}

fn answered(o: Outcome) -> (String, crate::Progress) {
    match o {
        Outcome::Answered { text, progress } => (text, progress),
        other => panic!("not answered: {other:?}"),
    }
}

/// The sessions the file says Hermes holds.
fn held(f: &Fake) -> Vec<String> {
    let bytes = std::fs::read(f.state_path()).expect("state file");
    let file: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    serde_json::from_value(file["sessions"].clone()).expect("a list")
}

/// Hermes holds no session, and the file says so.
fn all_gone(f: &Fake) -> bool {
    eventually(5 * SECOND, || f.sessions().is_empty() && held(f).is_empty())
}

/// The hand-overs (`POST /v1/runs` itself, not a run's `/stop`).
fn runs_posted(f: &Fake) -> Vec<fake::Rec> {
    f.reqs("POST", "/v1/runs")
        .into_iter()
        .filter(|r| r.path == "/v1/runs")
        .collect()
}

/// Waits until the run's stream is open (its `GET .../events` seen).
fn following(f: &Fake, run: &RunId, n: usize) {
    f.wait_req("GET", &format!("/v1/runs/{}/events", run.0), n, 5 * SECOND);
}

// ---- ready ---------------------------------------------------------------

#[test]
fn ready_checks_health_and_capabilities_and_makes_no_session() {
    let f = Fake::start();
    let s = ready(&f);
    assert_eq!(s.server_version(), Some("0.22.2"));
    assert!(f.sessions().is_empty());
    let caps = &f.reqs("GET", "/v1/capabilities")[0];
    assert_eq!(
        caps.header("authorization"),
        Some(format!("Bearer {}", fake::KEY).as_str())
    );
    // /health takes no key and is never sent one.
    assert_eq!(f.reqs("GET", "/health")[0].header("authorization"), None);
}

/// The file a lamp before this one wrote names its one kept conversation:
/// deleted like any other left behind.
#[test]
fn the_conversation_an_earlier_version_kept_is_deleted() {
    let f = Fake::start();
    f.set_messages("lamp-main-1", vec![json!({"role": "user", "content": "x"})]);
    std::fs::write(
        f.state_path(),
        r#"{"session_id": "lamp-main-1", "created": 1, "turns": 7, "tokens": 99}"#,
    )
    .unwrap();
    ready(&f);
    assert!(all_gone(&f));
}

#[test]
fn a_bad_key_is_refused_at_once() {
    let f = Fake::start();
    std::fs::write(f.key_path(), "not-the-key").unwrap();
    let mut s = session(&f);
    let started = Instant::now();
    match s.ready(5 * SECOND) {
        Err(Error::Refused(why)) => {
            assert!(why.contains("gateway_auth_failed"), "{why}");
            assert!(!why.contains("not-the-key"), "{why}");
        }
        other => panic!("{other:?}"),
    }
    assert!(started.elapsed() < 2 * SECOND);
}

#[test]
fn no_key_or_no_health_is_not_ready() {
    let f = Fake::start();
    std::fs::remove_file(f.key_path()).unwrap();
    let mut s = session(&f);
    assert!(
        matches!(s.ready(Duration::from_millis(300)), Err(Error::NotReady(w)) if w.contains("no API key"))
    );
    let f = Fake::start();
    f.knobs(|k| k.health_down = true);
    let mut s = session(&f);
    assert!(matches!(
        s.ready(Duration::from_millis(300)),
        Err(Error::NotReady(_))
    ));
    f.knobs(|k| k.health_down = false);
    s.ready(5 * SECOND).expect("ready once healthy");
}

#[test]
fn a_server_without_the_runs_api_is_refused() {
    let f = Fake::start();
    f.knobs(|k| k.missing_feature = Some("run_events_sse"));
    let mut s = session(&f);
    assert!(matches!(s.ready(5 * SECOND), Err(Error::Refused(w)) if w.contains("run_events_sse")));
}

#[test]
fn a_dead_server_is_not_ready_and_backs_off() {
    let f = Fake::start();
    f.kill();
    let mut s = session(&f);
    assert!(matches!(
        s.ready(Duration::from_millis(200)),
        Err(Error::NotReady(_))
    ));
    f.revive();
    // The 1 s backoff is waited out within a longer bound.
    s.ready(5 * SECOND).expect("ready after the revive");
}

/// The agent switch: a back-off grown to 30 s while the server was down
/// is forgotten when the lamp's default is switched to Hermes, so the
/// server, up now, is checked at once, not 30 s on.
#[test]
fn a_reset_backoff_checks_the_server_at_once() {
    let f = Fake::start();
    let mut s = session(&f);
    s.backoff.fails = 6;
    s.backoff.next_at = Some(Instant::now() + 30 * SECOND);
    s.reset_backoff();
    let started = Instant::now();
    s.ready(2 * SECOND)
        .expect("checked at once after the reset");
    assert!(started.elapsed() < SECOND, "{:?}", started.elapsed());
}

/// The lamp's default (2 s from pai-tasks): a dead server never pushes
/// the next check past 2 s; 30 s stays the bound until told.
#[test]
fn a_capped_backoff_never_waits_past_its_most() {
    let f = Fake::start();
    f.kill();
    let mut s = session(&f);
    let mut waits = Vec::new();
    for most in [None, Some(2 * SECOND)] {
        s.backoff.reset();
        if let Some(most) = most {
            s.set_backoff_most(most);
        }
        let mut longest = Duration::ZERO;
        for _ in 0..8 {
            s.backoff.next_at = None;
            assert!(matches!(
                s.ready(Duration::from_millis(50)),
                Err(Error::NotReady(_))
            ));
            let next = s.backoff.next_at.expect("a failed check backs off");
            longest = longest.max(next.saturating_duration_since(Instant::now()));
        }
        waits.push(longest);
    }
    assert!(waits[0] > 16 * SECOND, "uncapped: {:?}", waits[0]);
    assert!(waits[1] <= 2 * SECOND, "capped: {:?}", waits[1]);
}

// ---- hand-over, progress, done -------------------------------------------

#[test]
fn a_turn_is_handed_over_into_a_session_of_its_own() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "New task t1: hello")).expect("send");
    let post = &runs_posted(&f)[0];
    assert_eq!(post.body["input"], "New task t1: hello");
    let key = post.header("idempotency-key").unwrap();
    assert!(key.starts_with("lamp-t1-"), "{key}");
    assert_eq!(post.body["session_id"], json!(key));
    assert_eq!(held(&f), [key]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(f.state_path())
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    assert_eq!(run.0, f.run_ids()[0]);
    assert_eq!(s.progress(&run).unwrap().phase, Phase::Queued);
    assert_eq!(s.running().len(), 1);
}

#[test]
fn events_become_progress_and_the_answer() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "look")).unwrap();
    following(&f, &run, 1);
    f.push(&run.0, "reasoning.available", json!({"text": "thinking"}));
    f.push(
        &run.0,
        "tool.started",
        json!({"tool": "terminal", "preview": "ls -la"}),
    );
    assert!(eventually(3 * SECOND, || s.progress(&run).unwrap().phase
        == Phase::Tool));
    let step = s.progress(&run).unwrap().last_tool.unwrap();
    assert_eq!((step.name.as_str(), step.running), ("terminal", true));
    assert!(step.brief.contains("ls -la"));
    f.push(
        &run.0,
        "tool.completed",
        json!({"tool": "terminal", "duration": 0.2, "error": false}),
    );
    f.push(&run.0, "message.delta", json!({"delta": "It is "}));
    f.push(&run.0, "message.delta", json!({"delta": "done."}));
    assert!(eventually(3 * SECOND, || {
        s.progress(&run).unwrap().last_text.as_deref() == Some("It is done.")
    }));
    assert!(matches!(
        s.wait(&run, Duration::from_millis(50)),
        Err(Error::TimedOut)
    ));
    f.push(
        &run.0,
        "run.completed",
        json!({"output": "It is done.", "usage": {"input_tokens": 1200, "output_tokens": 30}}),
    );
    let (text, p) = answered(s.wait(&run, 5 * SECOND).unwrap());
    assert_eq!(text, "It is done.");
    assert_eq!((p.phase, p.tools_done), (Phase::Done, 1));
    assert!(s.running().is_empty());
}

/// The robot's tools learn whose call it is from the session's id.
#[test]
fn a_numbered_tasks_session_names_its_number() {
    let f = Fake::start();
    let mut s = ready(&f);
    let numbered = Turn {
        work: Some(12),
        ..turn("lamp-0123", "x")
    };
    s.send(&numbered).unwrap();
    let id = held(&f)[0].clone();
    assert!(id.starts_with("work-12-"), "{id}");
}

/// Two runs side by side, each in its own session: one's end deletes its
/// session alone, and the other goes on.
#[test]
fn runs_go_side_by_side_and_each_end_deletes_its_own_session() {
    let f = Fake::start();
    let mut s = ready(&f);
    let one = s.send(&turn("t1", "x")).unwrap();
    let two = s.send(&turn("t2", "y")).unwrap();
    following(&f, &one, 1);
    following(&f, &two, 1);
    let ids: Vec<String> = runs_posted(&f)
        .iter()
        .map(|post| post.body["session_id"].as_str().unwrap().to_owned())
        .collect();
    f.push(&two.0, "run.completed", json!({"output": "two"}));
    assert_eq!(answered(s.wait(&two, 5 * SECOND).unwrap()).0, "two");
    assert!(eventually(5 * SECOND, || held(&f) == ids[..1]));
    assert_eq!(f.sessions(), ids[..1]);
    assert_eq!(s.running().len(), 1);
    f.push(&one.0, "run.completed", json!({"output": "one"}));
    assert_eq!(answered(s.wait(&one, 5 * SECOND).unwrap()).0, "one");
    assert!(all_gone(&f));
}

/// Hermes says the end before its turn lets go of the session: the answer
/// doesn't wait for the delete, and the delete is asked again.
#[test]
fn a_session_its_turn_still_holds_is_deleted_once_let_go() {
    let f = Fake::start();
    let mut s = ready(&f);
    f.knobs(|k| k.deletes_refused = 3);
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    f.push(&run.0, "run.completed", json!({"output": "ok"}));
    answered(s.wait(&run, 5 * SECOND).unwrap());
    assert!(all_gone(&f));
}

/// A run a drop ended here while its turn goes on in Hermes (#13125): the
/// turn's lease refuses the delete, so the run is asked to stop, once, and
/// the session goes at a look after the run's end.
#[test]
fn a_turn_a_drop_left_running_is_stopped_once_and_its_session_goes_after_its_end() {
    let f = Fake::start();
    f.knobs(|k| {
        k.turn_holds_lease = true;
        k.stop_ignored = true;
    });
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    let id = held(&f)[0].clone();
    f.kill();
    match s.wait(&run, 5 * SECOND).unwrap() {
        Outcome::Failed { why, .. } => assert_eq!(why, DROPPED),
        other => panic!("not dropped: {other:?}"),
    }
    f.revive();
    let stop = format!("/v1/runs/{}/stop", run.0);
    assert!(eventually(5 * SECOND, || {
        let _ = s.ready(SECOND);
        !f.reqs("POST", &stop).is_empty()
    }));
    for _ in 0..3 {
        s.ready(5 * SECOND).unwrap();
    }
    assert!(f.has_session(&id));
    assert_eq!(f.reqs("POST", &stop).len(), 1);
    f.push(&run.0, "run.cancelled", json!({}));
    assert!(eventually(5 * SECOND, || {
        let _ = s.ready(SECOND);
        f.sessions().is_empty() && held(&f).is_empty()
    }));
    assert_eq!(f.reqs("POST", &stop).len(), 1);
}

/// A run that ended by itself while its turn still holds the session past
/// the settle (#13128's pre-review): its session goes at a later look once
/// the turn lets go, and the ended run is not asked to stop.
#[test]
fn a_session_held_past_a_runs_own_end_goes_at_a_later_look() {
    let f = Fake::start();
    let mut s = ready(&f);
    f.knobs(|k| k.deletes_refused = 10_000);
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    let id = held(&f)[0].clone();
    f.push(&run.0, "run.completed", json!({"output": "ok"}));
    answered(s.wait(&run, 5 * SECOND).unwrap());
    // Past the settle: the run's thread has let go of the delete.
    std::thread::sleep(3 * SECOND);
    f.knobs(|k| k.deletes_refused = 0);
    for _ in 0..3 {
        s.ready(5 * SECOND).unwrap();
    }
    assert!(!f.has_session(&id));
    assert!(held(&f).is_empty());
    assert!(
        f.reqs("POST", &format!("/v1/runs/{}/stop", run.0))
            .is_empty()
    );
}

/// A session an earlier start left that a turn still holds (#13125) is
/// asked for again at each look, its refusal logged once, not every look.
#[test]
fn a_held_session_is_asked_for_at_each_look_and_its_refusal_logged_once() {
    let f = Fake::start();
    std::fs::write(f.state_path(), r#"{"sessions": ["left"]}"#).unwrap();
    f.set_messages("left", Vec::new());
    f.knobs(|k| k.deletes_refused = 3);
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = lines.clone();
    let mut s = Session::new(config(&f)).with_logger(Arc::new(move |l: &str| {
        sink.lock().unwrap().push(l.to_owned())
    }));
    for _ in 0..4 {
        s.ready(5 * SECOND).unwrap();
    }
    assert_eq!(f.reqs("DELETE", "/api/sessions/left").len(), 4);
    assert!(all_gone(&f));
    let refusals = lines
        .lock()
        .unwrap()
        .iter()
        .filter(|l| l.starts_with("session left not deleted yet"))
        .count();
    assert_eq!(refusals, 1);
}

/// A conversation Hermes made shorter goes on in another session: both go.
#[test]
fn the_sessions_a_long_run_went_on_in_are_deleted_too() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    let id = held(&f)[0].clone();
    f.goes_on_in(&id, "second");
    f.goes_on_in("second", "third");
    f.push(&run.0, "run.completed", json!({"output": "ok"}));
    answered(s.wait(&run, 5 * SECOND).unwrap());
    assert!(all_gone(&f));
}

/// Hermes writes each picture a tool gives it to a file and says its path in
/// the conversation: a run's own go with its session, another's stay, and no
/// other file does, whatever an agent wrote.
#[test]
fn a_runs_pictures_go_with_its_session_and_no_other_file_does() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    let folder = f.pictures();
    std::fs::create_dir_all(&folder).unwrap();
    let file = |name: &str| {
        let place = folder.join(name);
        std::fs::write(&place, "the room").unwrap();
        place
    };
    let own = [file("img_0123456789ab.jpg"), file("img_ba9876543210.png")];
    let others = file("img_ffffffffffff.jpg");
    let not_a_picture = file("img_notes.txt");
    let outside = folder.parent().unwrap().join("config.yaml");
    std::fs::write(&outside, "x: 1").unwrap();
    let said = |path: &std::path::Path| {
        json!({"role": "tool", "content":
            json!({"result": format!("{{}}\nMEDIA:{}", path.display())}).to_string()})
    };
    f.set_messages(
        &held(&f)[0],
        vec![
            said(&own[0]),
            said(&own[1]),
            said(&not_a_picture),
            json!({"role": "assistant", "content": "MEDIA:img_/../config.yaml"}),
        ],
    );
    f.push(&run.0, "run.completed", json!({"output": "ok"}));
    answered(s.wait(&run, 5 * SECOND).unwrap());
    assert!(all_gone(&f));
    assert!(own.iter().all(|place| !place.exists()));
    assert!(others.exists() && not_a_picture.exists() && outside.exists());
}

#[test]
fn failed_and_cancelled_runs_end_as_such() {
    let f = Fake::start();
    let mut s = ready(&f);
    let a = s.send(&turn("a", "x")).unwrap();
    following(&f, &a, 1);
    f.push(&a.0, "run.failed", json!({"error": "provider 400"}));
    assert!(
        matches!(s.wait(&a, 5 * SECOND).unwrap(), Outcome::Failed { why, .. } if why == "provider 400")
    );
    let b = s.send(&turn("b", "y")).unwrap();
    following(&f, &b, 1);
    f.push(&b.0, "run.cancelled", json!({}));
    assert!(matches!(
        s.wait(&b, 5 * SECOND).unwrap(),
        Outcome::Aborted { .. }
    ));
    assert!(matches!(
        s.wait(&RunId("nope".to_owned()), SECOND),
        Err(Error::UnknownRun(_))
    ));
}

#[test]
fn a_broken_stream_is_reopened_from_the_last_seq() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    f.push(&run.0, "tool.started", json!({"tool": "a", "preview": ""}));
    f.push(&run.0, "tool.completed", json!({"tool": "a"}));
    assert!(eventually(3 * SECOND, || s
        .progress(&run)
        .unwrap()
        .tools_done
        == 1));
    f.break_streams();
    let again = f.wait_req("GET", &format!("/v1/runs/{}/events", run.0), 2, 5 * SECOND);
    assert_eq!(again.header("last-event-id"), Some("1"));
    // The status was read between: the run goes on.
    assert!(
        !f.reqs("GET", &format!("/v1/runs/{}", run.0))
            .iter()
            .all(|r| r.path.ends_with("/events"))
    );
    f.push(&run.0, "run.completed", json!({"output": "ok"}));
    let (text, p) = answered(s.wait(&run, 5 * SECOND).unwrap());
    assert_eq!((text.as_str(), p.tools_done), ("ok", 1));
}

#[test]
fn a_stream_lost_before_its_end_is_settled_from_the_status() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    f.settle_quietly(&run.0, "completed", json!({"output": "from the status"}));
    f.break_streams();
    let (text, _) = answered(s.wait(&run, 5 * SECOND).unwrap());
    assert_eq!(text, "from the status");
}

#[test]
fn a_silent_stream_is_taken_as_broken() {
    let f = Fake::start();
    let mut s = Session::new(Config {
        stream_idle: Duration::from_millis(100),
        ..config(&f)
    })
    .with_logger(quiet());
    s.ready(5 * SECOND).unwrap();
    // The fake writes a keepalive every 200 ms: longer than the bound.
    let run = s.send(&turn("t1", "x")).unwrap();
    f.wait_req("GET", &format!("/v1/runs/{}/events", run.0), 2, 5 * SECOND);
    f.push(&run.0, "run.completed", json!({"output": "ok"}));
    assert!(matches!(
        s.wait(&run, 5 * SECOND).unwrap(),
        Outcome::Answered { .. }
    ));
}

// ---- drops ----------------------------------------------------------------

#[test]
fn the_server_gone_mid_run_ends_it_at_once_with_the_drop_words() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "New task t1: long")).unwrap();
    following(&f, &run, 1);
    f.push(&run.0, "tool.started", json!({"tool": "a", "preview": ""}));
    let started = Instant::now();
    f.kill();
    match s.wait(&run, 5 * SECOND).unwrap() {
        Outcome::Failed { why, .. } => assert_eq!(why, DROPPED),
        other => panic!("{other:?}"),
    }
    assert!(
        started.elapsed() < 2 * SECOND,
        "at once, not after a settle"
    );
    // The same turn again: the ended run back, nothing posted.
    f.revive();
    let again = s.send(&turn("t1", "New task t1: long")).unwrap();
    assert_eq!(again, run);
    assert_eq!(runs_posted(&f).len(), 1);
    // A new task works at once, with its own key.
    let next = s.send(&turn("t2", "New task t2: hi")).expect("next task");
    let keys: Vec<String> = runs_posted(&f)
        .iter()
        .map(|r| r.header("idempotency-key").unwrap().to_owned())
        .collect();
    assert_eq!(keys.len(), 2);
    assert_ne!(keys[0], keys[1]);
    following(&f, &next, 1);
    f.push(&next.0, "run.completed", json!({"output": "hi"}));
    assert!(matches!(
        s.wait(&next, 5 * SECOND).unwrap(),
        Outcome::Answered { .. }
    ));
}

#[test]
fn a_restart_that_interrupted_the_run_ends_it_with_the_drop_words() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    f.restart();
    match s.wait(&run, 5 * SECOND).unwrap() {
        Outcome::Failed { why, .. } => assert_eq!(why, DROPPED),
        other => panic!("{other:?}"),
    }
}

#[test]
fn run_interrupted_by_a_shutdown_ends_with_the_drop_words() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    f.push(
        &run.0,
        "run.interrupted",
        json!({"error": "Gateway shutdown interrupted the run."}),
    );
    assert!(
        matches!(s.wait(&run, 5 * SECOND).unwrap(), Outcome::Failed { why, .. } if why == DROPPED)
    );
}

/// The gateway dies under a run: its session is still known, and deleted
/// once a gateway is there again; the next task has one of its own.
#[test]
fn a_session_a_drop_left_behind_is_deleted_at_the_next_look() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "New task t1: long")).unwrap();
    following(&f, &run, 1);
    f.kill();
    assert!(
        matches!(s.wait(&run, 5 * SECOND).unwrap(), Outcome::Failed { why, .. } if why == DROPPED)
    );
    f.revive();
    assert_eq!(held(&f).len(), 1);
    assert!(eventually(5 * SECOND, || {
        s.ready(5 * SECOND).expect("ready again");
        held(&f).is_empty()
    }));
    assert!(f.sessions().is_empty());
    let next = s.send(&turn("t2", "New task t2: hello")).unwrap();
    following(&f, &next, 1);
    f.push(&next.0, "run.completed", json!({"output": "Hi"}));
    assert_eq!(answered(s.wait(&next, 5 * SECOND).unwrap()).0, "Hi");
}

/// pai-tasks restarted under a run: the file still names its session.
#[test]
fn a_session_a_restart_of_pai_tasks_left_behind_is_deleted() {
    let f = Fake::start();
    let mut s = ready(&f);
    s.send(&turn("t1", "x")).unwrap();
    drop(s);
    assert_eq!(f.sessions().len(), 1);
    ready(&f);
    assert!(all_gone(&f));
}

/// #13137: pai-tasks restarted mid-run. The run Hermes took is in the file
/// with its task, so the new session follows it again to its answer, and
/// sends nothing.
#[test]
fn a_run_handed_over_before_a_restart_is_followed_again_to_its_answer() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    drop(s);
    let mut s = ready(&f);
    assert_eq!(s.resume("t2"), None, "no run kept for another task");
    assert_eq!(s.resume("t1"), Some(run.clone()));
    following(&f, &run, 2);
    f.push(&run.0, "message.delta", json!({"delta": "Vienna."}));
    f.push(&run.0, "run.completed", json!({"output": "Vienna."}));
    let (text, _) = answered(s.wait(&run, 5 * SECOND).unwrap());
    assert_eq!(text, "Vienna.");
    assert_eq!(s.resume("t1"), Some(run), "the same run, once followed");
    assert_eq!(runs_posted(&f).len(), 1, "nothing sent again");
}

/// #13137: the run ended while pai-tasks was down: its answer is read back.
#[test]
fn a_run_that_ended_during_a_restart_still_gives_its_answer() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    drop(s);
    f.push(
        &run.0,
        "run.completed",
        json!({"output": "Two days in Hue."}),
    );
    let mut s = ready(&f);
    assert_eq!(s.resume("t1"), Some(run.clone()));
    let (text, _) = answered(s.wait(&run, 5 * SECOND).unwrap());
    assert_eq!(text, "Two days in Hue.");
    assert_eq!(runs_posted(&f).len(), 1, "nothing sent again");
}

/// #13137: a run Hermes no longer knows after the restart ends failed with
/// that reason (never a drop, which would end the turns queued since);
/// nothing is sent again.
#[test]
fn a_run_hermes_no_longer_knows_after_a_restart_ends_failed() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    drop(s);
    f.forget(&run.0);
    let mut s = ready(&f);
    assert_eq!(s.resume("t1"), Some(run.clone()));
    match s.wait(&run, 5 * SECOND).unwrap() {
        Outcome::Failed { why, .. } => {
            assert_ne!(why, DROPPED);
            assert!(why.contains("no longer knows"), "{why}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(runs_posted(&f).len(), 1, "nothing sent again");
}

/// #13137: a picked-up run Hermes answers `interrupted` ends failed with
/// Hermes' reason, never the drop's words.
#[test]
fn a_picked_up_run_hermes_interrupted_ends_failed_not_dropped() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    drop(s);
    f.restart();
    let mut s = ready(&f);
    assert_eq!(s.resume("t1"), Some(run.clone()));
    match s.wait(&run, 5 * SECOND).unwrap() {
        Outcome::Failed { why, .. } => {
            assert_eq!(why, "The gateway restarted before this run settled.")
        }
        other => panic!("{other:?}"),
    }
}

/// #13137: the gateway refusing connections under a picked-up run ends it
/// failed with that reason, never the drop's words.
#[test]
fn a_picked_up_run_whose_gateway_refuses_ends_failed_not_dropped() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    drop(s);
    let mut s = ready(&f);
    assert_eq!(s.resume("t1"), Some(run.clone()));
    following(&f, &run, 1);
    f.kill();
    match s.wait(&run, 5 * SECOND).unwrap() {
        Outcome::Failed { why, .. } => assert_ne!(why, DROPPED),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_unconfirmed_hand_over_is_sent_again_with_its_key_and_replayed() {
    let f = Fake::start();
    let mut s = ready(&f);
    f.knobs(|k| k.runs_delay = 3 * SECOND);
    assert!(matches!(s.send(&turn("t1", "x")), Err(Error::Lost(_))));
    f.knobs(|k| k.runs_delay = Duration::ZERO);
    let run = s.send(&turn("t1", "x")).expect("replayed");
    let posts = runs_posted(&f);
    assert_eq!(posts.len(), 2);
    assert_eq!(
        posts[0].header("idempotency-key"),
        posts[1].header("idempotency-key")
    );
    assert_eq!(f.run_ids(), vec![run.0.clone()]);
    // One turn, one session.
    assert_eq!((f.sessions().len(), held(&f).len()), (1, 1));
}

#[test]
fn refusals_and_a_busy_server_answer_as_such() {
    let f = Fake::start();
    let mut s = ready(&f);
    f.knobs(|k| k.runs_status = Some(429));
    assert!(matches!(s.send(&turn("t1", "x")), Err(Error::Full(_))));
    f.knobs(|k| k.runs_status = Some(503));
    assert!(matches!(s.send(&turn("t1", "x")), Err(Error::NotReady(_))));
    f.knobs(|k| k.runs_status = Some(400));
    assert!(matches!(s.send(&turn("t1", "x")), Err(Error::Refused(_))));
    f.knobs(|k| k.runs_status = None);
    std::fs::write(f.key_path(), "rotated").unwrap();
    f.knobs(|k| k.runs_status = Some(401));
    assert!(matches!(s.send(&turn("t1", "x")), Err(Error::Refused(_))));
}

// ---- approvals ------------------------------------------------------------

#[test]
fn approvals_are_answered_at_once_by_the_fence() {
    let f = Fake::start();
    let mut s = Session::new(Config {
        fence: "/usr/local/lib/pai/skill-start".into(),
        ..config(&f)
    })
    .with_logger(quiet());
    s.ready(5 * SECOND).unwrap();
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    let ask = |rid: &str, cmd: &str| {
        json!({"command": cmd, "pattern_key": "k", "pattern_keys": ["k"], "description": "d",
               "allow_permanent": true, "allow_session": true, "request_id": rid,
               "choices": ["once", "session", "always", "deny"]})
    };
    f.push(
        &run.0,
        "approval.request",
        ask("r1", "/usr/local/lib/pai/skill-start run-42"),
    );
    f.push(&run.0, "approval.request", ask("r2", "rm -rf /"));
    f.push(
        &run.0,
        "approval.request",
        ask("r3", "/usr/local/lib/pai/skill-start x; rm -rf /"),
    );
    f.push(&run.0, "approval.request", ask("r4", "skill-start run-43"));
    let path = format!("/v1/runs/{}/approval", run.0);
    let got: Vec<(String, String)> = (1..=4)
        .map(|n| {
            let r = f.wait_req("POST", &path, n, 5 * SECOND);
            (
                r.body["request_id"].as_str().unwrap().to_owned(),
                r.body["choice"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            ("r1".to_owned(), "once".to_owned()),
            ("r2".to_owned(), "deny".to_owned()),
            ("r3".to_owned(), "deny".to_owned()),
            ("r4".to_owned(), "once".to_owned()),
        ]
    );
}

#[test]
fn the_fence_policy_allows_only_the_launcher_with_plain_words() {
    let p = fence_policy("/usr/local/lib/pai/skill-start".into());
    let ask = |cmd: &str, choices: &[&str]| ApprovalRequest {
        request_id: "r".to_owned(),
        command: cmd.to_owned(),
        description: String::new(),
        pattern_keys: Vec::new(),
        choices: choices.iter().map(|c| (*c).to_owned()).collect(),
        raw: json!({}),
    };
    let launcher = "/usr/local/lib/pai/skill-start abc-1";
    assert_eq!(p(&ask(launcher, &["once", "deny"])), Decision::Once);
    assert_eq!(p(&ask(launcher, &[])), Decision::Once);
    assert_eq!(p(&ask(launcher, &["deny"])), Decision::Deny);
    assert_eq!(
        p(&ask("skill-start abc-1", &["once", "deny"])),
        Decision::Once
    );
    for bad in [
        "skill-start",
        "skill-starter abc",
        "/tmp/skill-start abc",
        "/usr/local/lib/pai/skill-start $(id)",
        "/usr/local/lib/pai/skill-start a && b",
        "/usr/local/lib/pai/skill-start 'a b'",
        "/usr/local/lib/pai/skill-starter a",
        "sudo /usr/local/lib/pai/skill-start a",
    ] {
        assert_eq!(p(&ask(bad, &["once", "deny"])), Decision::Deny, "{bad}");
    }
    assert_eq!(Decision::Once.word(), "once");
    assert_eq!(Decision::Deny.word(), "deny");
}

// ---- abort, reset, size -----------------------------------------------------

#[test]
fn abort_stops_the_run() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    s.abort(&run).expect("abort");
    assert_eq!(f.reqs("POST", &format!("/v1/runs/{}/stop", run.0)).len(), 1);
    // The server's own `cancelled`: a confirmed end.
    assert!(matches!(
        s.wait(&run, SECOND).unwrap(),
        Outcome::Aborted {
            confirmed: true,
            ..
        }
    ));
    // Again: nothing to do.
    s.abort(&run).expect("abort again");
    assert_eq!(f.reqs("POST", &format!("/v1/runs/{}/stop", run.0)).len(), 1);
}

#[test]
fn a_stuck_run_is_aborted_and_the_next_task_runs() {
    let f = Fake::start();
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "New task t1: hang")).unwrap();
    following(&f, &run, 1);
    f.push(
        &run.0,
        "tool.started",
        json!({"tool": "terminal", "preview": "sleep 999"}),
    );
    assert!(eventually(3 * SECOND, || s.progress(&run).unwrap().phase
        == Phase::Tool));
    // Keepalives are no events: the run's clock stands still, which is what
    // pai-tasks' no-event stuck rule reads.
    let at = s.progress(&run).unwrap().updated_at;
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(s.progress(&run).unwrap().updated_at, at);
    s.abort(&run).expect("abort");
    f.wait_req("POST", &format!("/v1/runs/{}/stop", run.0), 1, SECOND);
    assert!(matches!(
        s.wait(&run, SECOND).unwrap(),
        Outcome::Aborted { .. }
    ));
    assert!(s.running().is_empty());
    let next = s
        .send(&turn("t2", "New task t2: hi"))
        .expect("the next task");
    following(&f, &next, 1);
    f.push(&next.0, "message.delta", json!({"delta": "hi"}));
    f.push(&next.0, "run.completed", json!({"output": "hi"}));
    let (text, _) = answered(s.wait(&next, 5 * SECOND).unwrap());
    assert_eq!(text, "hi");
}

#[test]
fn an_abort_whose_stop_never_lands_keeps_following_the_run() {
    let f = Fake::start();
    let mut s = Session::new(Config {
        call_timeout: Duration::from_millis(500),
        ..config(&f)
    })
    .with_logger(quiet());
    s.ready(5 * SECOND).unwrap();
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    f.knobs(|k| k.stop_ignored = true);
    s.abort(&run).expect("abort");
    // No end made up here while the server still says `stopping` (the
    // Reviewer's P2 3 on #8996): the run is still open and followed.
    assert_eq!(
        s.wait(&run, Duration::from_millis(300)),
        Err(Error::TimedOut)
    );
    assert_eq!(s.running().len(), 1);
    // A second abort asks the server again.
    s.abort(&run).expect("abort again");
    assert_eq!(f.reqs("POST", &format!("/v1/runs/{}/stop", run.0)).len(), 2);
    // Its later end is still read: here, the server's own `cancelled`.
    f.push(&run.0, "run.cancelled", json!({}));
    assert!(matches!(
        s.wait(&run, 5 * SECOND).unwrap(),
        Outcome::Aborted {
            confirmed: true,
            ..
        }
    ));
}

/// A reset deletes what was left behind, and a run under way goes on.
#[test]
fn a_reset_leaves_a_run_under_way_alone() {
    let f = Fake::start();
    std::fs::write(f.state_path(), r#"{"sessions": ["left"]}"#).unwrap();
    f.set_messages("left", Vec::new());
    f.knobs(|k| k.deletes_refused = 1);
    let mut s = ready(&f);
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    assert!(f.has_session("left"));
    s.reset().expect("reset");
    assert!(!f.has_session("left"));
    assert_eq!((f.sessions().len(), held(&f).len()), (1, 1));
    f.push(&run.0, "run.completed", json!({"output": "ok"}));
    assert_eq!(answered(s.wait(&run, 5 * SECOND).unwrap()).0, "ok");
    assert!(all_gone(&f));
}

#[test]
fn logs_never_carry_the_key() {
    let f = Fake::start();
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = lines.clone();
    let mut s = Session::new(config(&f)).with_logger(Arc::new(move |l: &str| {
        sink.lock().unwrap().push(l.to_owned())
    }));
    s.ready(5 * SECOND).unwrap();
    let run = s.send(&turn("t1", "x")).unwrap();
    following(&f, &run, 1);
    f.push(&run.0, "run.completed", json!({"output": "ok"}));
    s.wait(&run, 5 * SECOND).unwrap();
    let lines = lines.lock().unwrap();
    assert!(!lines.is_empty());
    assert!(lines.iter().all(|l| !l.contains(fake::KEY)), "{lines:?}");
}
