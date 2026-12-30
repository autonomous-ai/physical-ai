//! `skills/state` (#10709): what `pai-skills` keeps in its `--state-dir`,
//! read for `pai-cloud` on a private service, as the eyes answer `eyes/who`
//! (`docs/bus.md`, "Private calls"), never from the folder.
//!
//! One service, two asks, each `{"op"}`:
//! - `read`: `{"off", "camera", "seen_more"}`, the names in
//!   [`crate::OFF_FILE`], [`crate::CAMERA_FILE`] and [`crate::SEEN_MORE_FILE`]
//!   as [`crate::read_names`] reads them, each `null` when its file can't be
//!   read (no file is no names).
//! - `runs`: the totals in [`crate::usage::RUNS_FILE`]
//!   ([`crate::usage::Totals`]), `null` when they can't be read.
//!
//! An answer too large for one bus message (60,000 bytes) is refused by
//! the bus itself, `reply too large`, told to the asker at once. Private:
//! the seen_more yeses name skills the journal hides ([`crate::journal::hide`]). Asked by `pai-cloud` alone
//! ([`callers`]); where the lamp's user `pai` is, the asker takes answers
//! from [`SKILLS_STATE_SERVER`] alone (`pai-cloud`'s `state_client`).
use crate::usage::Totals;
use pai_bus::service::{Client, Server, Writer};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The service's name.
pub const SKILLS_STATE: &str = "skills/state";
/// Its request and reply's stem.
pub const SKILLS_STATE_TYPE: &str = "pai_msgs/SkillsState";
/// The only server an asker takes answers from, where the lamp's user `pai`
/// is: `pai-skills`' unit, as `pai`.
pub const SKILLS_STATE_SERVER: &[Writer] = &[Writer::new("pai-skills.service", "pai")];
/// How long a caller waits: `pai-skills` answers from its folder at once.
pub const WAIT: Duration = Duration::from_secs(1);

/// Who may ask: `pai-cloud` (the skills page, Share, the reports), and
/// [`crate::with_own_user`]'s.
pub fn callers() -> Vec<Writer> {
    crate::with_own_user(vec![Writer::new("pai-cloud.service", "pai")])
}

/// The answer to one ask, from `state` (`--state-dir`), for the skills in `skills`.
pub fn answer(state: &Path, skills: &Path, body: &Value) -> Result<Value, String> {
    let names = |file: &str| crate::read_names(&state.join(file)).ok();
    match body.get("op").and_then(Value::as_str) {
        Some("read") => Ok(json!({
            "off": names(crate::OFF_FILE).map(|off| whole(off, skills)),
            "camera": names(crate::CAMERA_FILE),
            "seen_more": names(crate::SEEN_MORE_FILE),
        })),
        Some("runs") => Ok(json!(crate::usage::read(
            &state.join(crate::usage::RUNS_FILE)
        ))),
        _ => Err("bad_request".to_owned()),
    }
}

/// `off` as the skills page knows skills: one with kinds is off when each of them is.
fn whole(mut off: BTreeSet<String>, skills: &Path) -> BTreeSet<String> {
    for skill in (crate::load_each(skills).into_iter()).filter_map(|(_, skill)| skill.ok()) {
        if !skill.was.is_empty() && !skill.was.values().all(|switch| off.contains(switch)) {
            off.remove(&skill.name);
        }
    }
    off
}

/// `server`'s asks answered from `state` on a thread of its own, for as long
/// as the program runs.
pub fn serve(mut server: Server, state: PathBuf, skills: PathBuf) -> io::Result<()> {
    std::thread::Builder::new()
        .name("skills-state".into())
        .spawn(move || {
            loop {
                match server.recv(Duration::from_millis(500)) {
                    Ok(Some(request)) => {
                        let answer = answer(&state, &skills, &request.body);
                        if let Err(error) = server.reply(request, answer) {
                            eprintln!("pai-skills: {SKILLS_STATE} not answered: {error}");
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("pai-skills: {SKILLS_STATE}: {error}");
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }
            }
        })
        .map(|_| ())
}

/// What `read` answers: each `None` when `pai-skills` could not read it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Read {
    pub off: Option<BTreeSet<String>>,
    pub camera: Option<BTreeSet<String>>,
    pub seen_more: Option<BTreeSet<String>>,
}

/// `read` asked on `client`, a private caller of [`SKILLS_STATE`]
/// (`pai-cloud`'s `state_client`); none when `pai-skills` did not answer.
pub fn read(client: &mut Client) -> Option<Read> {
    serde_json::from_value(ask(client, "read")?).ok()
}

/// `runs` asked on `client`; none when `pai-skills` did not answer or could
/// not read them.
pub fn runs(client: &mut Client) -> Option<Totals> {
    serde_json::from_value(ask(client, "runs")?).ok()
}

fn ask(client: &mut Client, op: &str) -> Option<Value> {
    client.call(&call_id(), &json!({ "op": op }), WAIT).ok()
}

/// A call id no other call has: the server keeps its last answers by caller
/// and id, and a reused one would be given the old answer.
fn call_id() -> String {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicU64, Ordering};
    static STARTED: OnceLock<u128> = OnceLock::new();
    static CALLS: AtomicU64 = AtomicU64::new(0);
    let started = STARTED.get_or_init(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_nanos())
    });
    format!(
        "state.{}.{started}.{}",
        std::process::id(),
        CALLS.fetch_add(1, Ordering::Relaxed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::service::Caller;

    fn place(name: &str) -> PathBuf {
        // Under `/tmp`: a Mac's `$TMPDIR` is too long for a socket's path.
        let dir = PathBuf::from(format!("/tmp/kept-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bus")).unwrap();
        std::fs::create_dir_all(dir.join("state")).unwrap();
        dir
    }

    /// Each file's names come back as `pai-skills` reads them; a file not
    /// there is none, one that can't be read (a folder in its place) is
    /// `null`, and the runs' totals come back whole.
    #[test]
    fn the_kept_names_and_runs_are_answered_from_the_folder() {
        let dir = place("answer");
        let state = dir.join("state");
        std::fs::write(state.join(crate::OFF_FILE), "sip\nnot a name\n").unwrap();
        std::fs::create_dir(state.join(crate::SEEN_MORE_FILE)).unwrap();
        let read: Read =
            serde_json::from_value(answer(&state, &state, &json!({"op": "read"})).unwrap())
                .unwrap();
        assert_eq!(read.off, Some(BTreeSet::from(["sip".to_owned()])));
        assert_eq!(read.camera, Some(BTreeSet::new()));
        assert_eq!(read.seen_more, None);
        let mut totals = Totals::default();
        totals.add(&crate::usage::Source::Core, 3);
        std::fs::write(
            state.join(crate::usage::RUNS_FILE),
            serde_json::to_string(&totals).unwrap(),
        )
        .unwrap();
        let runs: Totals =
            serde_json::from_value(answer(&state, &state, &json!({"op": "runs"})).unwrap())
                .unwrap();
        assert_eq!(runs.core, 3);
        assert!(answer(&state, &state, &json!({"op": "write"})).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A `read` too large for one bus message is refused by the bus, told
    /// to the asker at once: no names, and no wait for the deadline.
    #[test]
    fn an_answer_past_the_bus_bound_is_refused_at_once() {
        let dir = place("most");
        let bus = pai_bus::Bus::new(dir.join("bus")).unwrap();
        let names: String = (0..4_000).map(|n| format!("skill-number-{n}\n")).collect();
        std::fs::write(dir.join("state").join(crate::CAMERA_FILE), names).unwrap();
        let cloud = Caller {
            pid: 1,
            uid: 0,
            unit: Some("pai-cloud.service".into()),
        };
        let server = Server::bind_private_for_test(
            &bus,
            SKILLS_STATE,
            SKILLS_STATE_TYPE,
            "skills",
            &[Writer::new("pai-cloud.service", "root")],
            cloud,
        )
        .unwrap();
        serve(server, dir.join("state"), dir.join("skills")).unwrap();
        let mut client =
            Client::new_private(&bus, SKILLS_STATE, SKILLS_STATE_TYPE, "cloud").unwrap();
        let asked = std::time::Instant::now();
        assert_eq!(read(&mut client), None);
        assert!(asked.elapsed() < WAIT, "{:?}", asked.elapsed());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The product's callers: `pai-cloud.service` as `pai`, first, and on a
    /// lamp (Linux, not the virtual lamp's container) no one else.
    #[test]
    fn only_pai_cloud_may_ask_on_a_lamp() {
        let callers = callers();
        assert_eq!(callers[0], Writer::new("pai-cloud.service", "pai"));
        if cfg!(target_os = "linux") && pai_env::var_os("LAMPOS_CONTAINER").is_none() {
            assert_eq!(callers.len(), 1);
        }
    }

    /// Over the bus: a caller the server names (`pai-cloud.service`, root
    /// standing in for `pai`, no user on a test machine) is answered from
    /// the folder, and one it doesn't is refused: no names. The asker takes
    /// the answer only from the server it names (as [`SKILLS_STATE_SERVER`],
    /// root here): one from another unit is passed over, counted, and the
    /// ask has no answer.
    #[test]
    fn the_service_answers_its_caller_only_and_the_asker_its_server_only() {
        const SERVER: &[Writer] = &[Writer::new("pai-skills.service", "root")];
        let named = |unit: &str| Caller {
            pid: 1,
            uid: 0,
            unit: Some(unit.into()),
        };
        let cases = [
            ("asked", "pai-cloud.service", "pai-skills.service", true),
            ("refused", "pai-voice.service", "pai-skills.service", false),
            ("spoofed", "pai-cloud.service", "pai-eyes.service", false),
        ];
        for (name, asker, server, answered) in cases {
            let dir = place(name);
            let bus = pai_bus::Bus::new(dir.join("bus")).unwrap();
            std::fs::write(dir.join("state").join(crate::CAMERA_FILE), "peek\n").unwrap();
            let bound = Server::bind_private_for_test(
                &bus,
                SKILLS_STATE,
                SKILLS_STATE_TYPE,
                "skills",
                &[Writer::new("pai-cloud.service", "root")],
                named(asker),
            )
            .unwrap();
            serve(bound, dir.join("state"), dir.join("skills")).unwrap();
            let server: &'static str = server;
            let mut client = Client::new_private_from_naming(
                &bus,
                SKILLS_STATE,
                SKILLS_STATE_TYPE,
                "cloud",
                SERVER,
                Box::new(move |_| Some(named(server))),
            )
            .unwrap();
            let camera = read(&mut client).and_then(|read| read.camera);
            let want = answered.then(|| BTreeSet::from(["peek".to_owned()]));
            assert_eq!(camera, want, "{name}");
            assert_eq!(client.refused(), u64::from(name == "spoofed"), "{name}");
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}
