//! `skills/state` (#10709): what `pai-skills` keeps in its `--state-dir`,
//! read for another part on a private service, as the eyes answer
//! `eyes/who` (`docs/bus.md`, "Private calls"), never from the folder.
//!
//! One service, two asks, each `{"op"}`:
//! - `read`: `{"off", "camera", "seen_more"}`, the names in
//!   [`crate::OFF_FILE`], [`crate::CAMERA_FILE`] and [`crate::SEEN_MORE_FILE`]
//!   as [`crate::read_names`] reads them, each `null` when its file can't be
//!   read (no file is no names).
//! - `runs`: the totals in [`crate::usage::RUNS_FILE`]
//!   ([`crate::usage::Totals`]), `null` when they can't be read.
//!
//! Private: the seen_more yeses name skills the journal hides
//! ([`crate::journal::hide`]). Asked by `pai-cloud` alone ([`callers`]). The
//! caller takes its answer as the eyes' callers take `eyes/who`'s
//! (`pai_ipc::eyes_who`), from the service's socket; its ask carries
//! nothing.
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
/// How long a caller waits: `pai-skills` answers from its folder at once.
pub const WAIT: Duration = Duration::from_secs(1);

/// Who may ask: `pai-cloud` (the skills page, the reports); off Linux or in
/// the virtual lamp's container, `pai-skills`' own user too, as
/// `skills/brief` takes it.
pub fn callers() -> Vec<Writer> {
    let mut callers = vec![Writer::new("pai-cloud.service", "pai")];
    if cfg!(not(target_os = "linux"))
        || pai_env::var_os("LAMPOS_CONTAINER").is_some_and(|value| value == "1")
    {
        callers.push(Writer::same_user());
    }
    callers
}

/// The answer to one ask, from `state` (`--state-dir`).
pub fn answer(state: &Path, body: &Value) -> Result<Value, String> {
    let names = |file: &str| crate::read_names(&state.join(file)).ok();
    match body.get("op").and_then(Value::as_str) {
        Some("read") => Ok(json!({
            "off": names(crate::OFF_FILE),
            "camera": names(crate::CAMERA_FILE),
            "seen_more": names(crate::SEEN_MORE_FILE),
        })),
        Some("runs") => Ok(json!(crate::usage::read(
            &state.join(crate::usage::RUNS_FILE)
        ))),
        _ => Err("bad_request".to_owned()),
    }
}

/// `server`'s asks answered from `state` on a thread of its own, for as long
/// as the program runs.
pub fn serve(mut server: Server, state: PathBuf) -> io::Result<()> {
    std::thread::Builder::new()
        .name("skills-state".into())
        .spawn(move || {
            loop {
                match server.recv(Duration::from_millis(500)) {
                    Ok(Some(request)) => {
                        let answer = answer(&state, &request.body);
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

/// `read` asked on `client`, a private caller of [`SKILLS_STATE`] (`pai-cloud`'s,
/// `crate::skills::state_client` there); none when `pai-skills` did not answer.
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
            serde_json::from_value(answer(&state, &json!({"op": "read"})).unwrap()).unwrap();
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
            serde_json::from_value(answer(&state, &json!({"op": "runs"})).unwrap()).unwrap();
        assert_eq!(runs.core, 3);
        assert!(answer(&state, &json!({"op": "write"})).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Over the bus: a caller the server names (`pai-cloud.service`) is
    /// answered from the folder, and one it doesn't is refused: no names.
    #[test]
    fn the_service_answers_its_caller_only() {
        let named = |unit: &str| Caller {
            pid: 1,
            uid: 0,
            unit: Some(unit.into()),
        };
        for (asker, answered) in [("pai-cloud.service", true), ("pai-voice.service", false)] {
            let dir = place(if answered { "asked" } else { "refused" });
            let bus = pai_bus::Bus::new(dir.join("bus")).unwrap();
            std::fs::write(dir.join("state").join(crate::CAMERA_FILE), "peek\n").unwrap();
            let server = Server::bind_private_for_test(
                &bus,
                SKILLS_STATE,
                SKILLS_STATE_TYPE,
                "skills",
                &[Writer::new("pai-cloud.service", "root")],
                named(asker),
            )
            .unwrap();
            serve(server, dir.join("state")).unwrap();
            let mut client =
                Client::new_private(&bus, SKILLS_STATE, SKILLS_STATE_TYPE, "cloud").unwrap();
            let camera = read(&mut client).and_then(|read| read.camera);
            let want = answered.then(|| BTreeSet::from(["peek".to_owned()]));
            assert_eq!(camera, want, "{asker}");
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}
