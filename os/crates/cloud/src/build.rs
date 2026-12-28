//! A page built from the app's chat (Build from chat, 28 Dec): the owner
//! types "build me …" in the app's assistant, the app asks `build.make`,
//! and the lamp's Hermes writes one self-contained web page,
//! `index.html`, in a make's own folder on pai-tasks' make socket
//! (`pai_tasks::skill_make::builds`). The app polls `build.made` for the
//! file's text, renders it and takes the picture itself: the lamp has no
//! screen and no browser.
//!
//! Off until the owner switches it on (`build.set`), which pai-tasks keeps
//! in its own folder and takes only while Hermes is the lamp's agent and
//! takes makes; turning it on in the app is the owner's yes, and the app's
//! assistant asks before every build. The owner's words and the page are
//! never in a journal.
//!
//! - `build.get` (`{}`): `{"on", "ready", "why"?}`, `why` `no_agent`,
//!   `agent_unknown`, `agent_not_ready` or `off`, as pai-tasks says it.
//! - `build.set` (`{"on"}`): answered `starting`, then `success` with
//!   `{"on"}`, or `failure` with the code pai-tasks refused it with
//!   (`no_agent`, `agent_unknown` or `agent_not_ready` for an `on` while
//!   not ready, `unsaved`), or [`UNREACHED`].
//! - `build.make` (`{"request_id", "ask"}`): `{"request_id", "state":
//!   "making"}`, or a failure: `off`, `busy`, `not_ready`, `bad_request`,
//!   [`UNREACHED`].
//! - `build.made` (`{"request_id"}`): `{"request_id", "state"}`, `making`,
//!   `done` with `files: [{"path": "index.html", "text"}]` and `note`,
//!   `failed` with `why`, or `unknown`; `failed` with `too_large` in place
//!   of a page whose reply would be past [`MOST_REPLY_BYTES`] ([`carried`]).
//!
//! A failure's code is said as V1's `error` and as `data.why` ([`with_why`]).
use serde_json::{Map, Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The kinds, in `can`'s order: `build.get`, `build.set` and `build.made`
/// whenever the lamp has the part, so a page already built is still
/// fetched once the switch is off or a readiness poll was missed;
/// `build.make` only while it is on and ready.
pub const KINDS: [&str; 4] = ["build.get", "build.set", "build.make", "build.made"];

/// The owner's switch: answered `starting`, then its result.
pub const SET_KIND: &str = KINDS[1];

/// pai-tasks' make socket, the typed skill's own ([`crate::make_skill::SOCKET`]).
pub const SOCKET: &str = crate::make_skill::SOCKET;

/// pai-tasks answers at once (a build runs after, on its own thread); the
/// broker's loop waits on it, so it is bounded short, as a typed skill's.
pub const WAIT: Duration = crate::make_skill::WAIT;

/// The most bytes of the owner's ask, as pai-tasks takes it
/// (`pai_tasks::skill_make::builds::MOST_ASK_BYTES`, held by a test).
pub const MOST_ASK_BYTES: usize = 3000;

/// The most bytes of a page pai-tasks reads back
/// (`pai_tasks::skill_make::builds::MOST_PAGE_BYTES`, held by a test).
pub const MOST_PAGE_BYTES: usize = 512 * 1024;

/// The most bytes of pai-tasks' answer to `build.made`: the page with every
/// byte escaped at worst (`\u00XX`, six bytes), and room for the rest.
pub const MOST_TOLD_BYTES: usize = 6 * MOST_PAGE_BYTES + 64 * 1024;

/// The most bytes of any other answer of pai-tasks'.
const MOST_SHORT_BYTES: usize = 8_192;

/// The most bytes of a `build.made` reply as it is sent: what the broker
/// certainly carries. rumqttc holds what it sends to the broker's own
/// CONNACK maximum, unknown here, and a publish past it drops the link:
/// the reply lost and, with `clean_start`, every later poll's again. The
/// app's photo packets, about 1.37 MB, are the largest known carried.
/// The topic and the packet's header add well under 1 KiB.
pub const MOST_REPLY_BYTES: usize = 1 << 20;

/// How often pai-cloud asks pai-tasks whether a build is on and ready
/// ([`watch`]), for `can`.
pub const READY_EVERY: Duration = Duration::from_secs(60);

/// What the app is told when pai-tasks can't be reached or doesn't answer
/// in its shape: nothing was asked.
pub const UNREACHED: &str = "unreached";

/// A request not of the kind's shape: refused here, pai-tasks never asked.
pub const BAD_REQUEST: &str = "bad_request";

/// The newest answers, read by `can` with no wait.
static ON: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);

/// The owner's switch as pai-tasks said it last.
pub fn is_on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Whether a build could be made, as pai-tasks said it last.
pub fn is_ready() -> bool {
    READY.load(Ordering::Relaxed)
}

/// A request id as pai-tasks takes one: 8 to 64 bytes of `[A-Za-z0-9_-]`.
pub fn id_ok(id: &str) -> bool {
    (8..=64).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// The owner's ask as pai-tasks takes it: not blank, no NUL, at most
/// [`MOST_ASK_BYTES`] of UTF-8.
pub fn ask_ok(ask: &str) -> bool {
    !ask.trim().is_empty() && ask.len() <= MOST_ASK_BYTES && !ask.contains('\0')
}

/// `data` with exactly the fields `names`, or [`BAD_REQUEST`]; for none,
/// `{}` or no `data` at all.
fn exactly<'a>(data: &'a Value, names: &[&str]) -> Result<Option<&'a Map<String, Value>>, String> {
    match data {
        Value::Null if names.is_empty() => Ok(None),
        Value::Object(fields)
            if fields.len() == names.len() && names.iter().all(|n| fields.contains_key(*n)) =>
        {
            Ok(Some(fields))
        }
        _ => Err(BAD_REQUEST.to_owned()),
    }
}

/// One line to pai-tasks, one line back, of at most `most` bytes.
fn exchange(socket: &Path, line: &Value, most: usize) -> Result<Value, String> {
    let asked = || -> std::io::Result<String> {
        let mut stream = UnixStream::connect(socket)?;
        stream.set_read_timeout(Some(WAIT))?;
        stream.set_write_timeout(Some(WAIT))?;
        stream.write_all(format!("{line}\n").as_bytes())?;
        let mut reply = String::new();
        BufReader::new(stream.take(most as u64)).read_line(&mut reply)?;
        Ok(reply)
    };
    let reply = asked().map_err(|error| {
        eprintln!(
            "pai-cloud: building a page: pai-tasks did not answer: {}",
            error.kind()
        );
        UNREACHED.to_owned()
    })?;
    let told: Value = serde_json::from_str(reply.trim()).map_err(|_| UNREACHED.to_owned())?;
    match told.get("refused").and_then(Value::as_str) {
        Some(why) => Err(why.to_owned()),
        None => Ok(told),
    }
}

/// pai-tasks' `{"on", "ready", "why"?}`, kept for `can` and said in the
/// same shape; any other is [`UNREACHED`].
fn state(told: &Value) -> Result<Value, String> {
    let (Some(on), Some(ready)) = (told["on"].as_bool(), told["ready"].as_bool()) else {
        return Err(UNREACHED.to_owned());
    };
    ON.store(on, Ordering::Relaxed);
    READY.store(ready, Ordering::Relaxed);
    let mut said = json!({"on": on, "ready": ready});
    if let Some(why) = told["why"].as_str() {
        said["why"] = json!(why);
    }
    Ok(said)
}

/// `build.get` (`{}`): the switch and whether a build could be made now.
pub fn get(socket: &Path, data: &Value) -> Result<Option<Value>, String> {
    exactly(data, &[])?;
    state(&exchange(
        socket,
        &json!({"build_get": {}}),
        MOST_SHORT_BYTES,
    )?)
    .map(Some)
}

/// `build.set`'s request: exactly `{"on": true | false}`, checked before
/// it is answered `starting`.
pub fn set_asked(data: &Value) -> Result<bool, String> {
    exactly(data, &["on"])?
        .and_then(|fields| fields["on"].as_bool())
        .ok_or_else(|| BAD_REQUEST.to_owned())
}

/// `build.set`'s result: pai-tasks keeps the switch, and refuses `on`
/// while a build couldn't be made. `{"on"}` as kept.
pub fn set(socket: &Path, on: bool) -> Result<Option<Value>, String> {
    let told = state(&exchange(
        socket,
        &json!({"build_set": {"on": on}}),
        MOST_SHORT_BYTES,
    )?)?;
    eprintln!(
        "pai-cloud: building a page: the owner switched it {}",
        if told["on"] == true { "on" } else { "off" }
    );
    Ok(Some(json!({"on": told["on"]})))
}

/// `build.make` (`{"request_id", "ask"}`): handed to pai-tasks, which
/// answers `making` at once and builds after. Never the ask in the journal.
pub fn make(socket: &Path, data: &Value) -> Result<Option<Value>, String> {
    let fields = exactly(data, &["request_id", "ask"])?.ok_or(BAD_REQUEST)?;
    let id = fields["request_id"]
        .as_str()
        .filter(|id| id_ok(id))
        .ok_or(BAD_REQUEST)?;
    let ask = fields["ask"]
        .as_str()
        .filter(|ask| ask_ok(ask))
        .ok_or(BAD_REQUEST)?;
    let told = exchange(
        socket,
        &json!({"build_make": {"request_id": id, "ask": ask}}),
        MOST_SHORT_BYTES,
    )?;
    if told["state"] != "making" || told["request_id"] != id {
        return Err(UNREACHED.to_owned());
    }
    eprintln!("pai-cloud: building a page: asked, request_id {id}");
    Ok(Some(json!({"request_id": id, "state": "making"})))
}

/// `build.made` (`{"request_id"}`): where that build is, as pai-tasks
/// tells it; once done, the page's text whole.
pub fn made(socket: &Path, data: &Value) -> Result<Option<Value>, String> {
    let fields = exactly(data, &["request_id"])?.ok_or(BAD_REQUEST)?;
    let id = fields["request_id"]
        .as_str()
        .filter(|id| id_ok(id))
        .ok_or(BAD_REQUEST)?;
    let told = exchange(
        socket,
        &json!({"build_made": {"request_id": id}}),
        MOST_TOLD_BYTES,
    )?;
    if told["request_id"] != id {
        return Err(UNREACHED.to_owned());
    }
    let mut said = json!({"request_id": id, "state": told["state"]});
    match told["state"].as_str() {
        Some("making" | "unknown") => {}
        Some("done") => {
            let text = told["files"]
                .as_array()
                .filter(|files| files.len() == 1)
                .and_then(|files| files[0].as_object())
                .filter(|file| file.len() == 2 && file.get("path") == Some(&json!("index.html")))
                .and_then(|file| file.get("text").and_then(Value::as_str))
                .filter(|text| text.len() <= MOST_PAGE_BYTES)
                .ok_or(UNREACHED)?;
            said["files"] = json!([{"path": "index.html", "text": text}]);
            said["note"] = json!(told["note"].as_str().unwrap_or_default());
        }
        Some("failed") => said["why"] = json!(told["why"].as_str().unwrap_or("failed")),
        _ => return Err(UNREACHED.to_owned()),
    }
    Ok(Some(said))
}

/// A failed reply to one of [`KINDS`] says its code in `data.why` too, as
/// the app reads it; V1's `error` keeps it as well.
pub fn with_why(reply: &mut Value, kind: &str, result: &Result<Option<Value>, String>) {
    if let Err(why) = result
        && KINDS.contains(&kind)
    {
        reply["data"]["why"] = json!(why);
    }
}

/// `build.made`'s `reply`, as it is to be sent, kept within
/// [`MOST_REPLY_BYTES`]: past it, `failed` with `too_large` in place of
/// the page (a page of at most [`MOST_PAGE_BYTES`] escaped past it, as
/// quotes or control characters are). Any other reply as it is.
pub fn carried(reply: &mut Value, kind: &str) {
    if kind != KINDS[3] || reply["data"]["state"] != "done" {
        return;
    }
    let bytes = reply.to_string().len();
    if bytes <= MOST_REPLY_BYTES {
        return;
    }
    let id = reply["data"]["request_id"].clone();
    eprintln!(
        "pai-cloud: building a page: request_id {} told too_large, its reply {bytes} bytes",
        id.as_str().unwrap_or("?")
    );
    reply["data"] = json!({"request_id": id, "state": "failed", "why": "too_large"});
}

/// The journal's line for what pai-tasks said.
fn ready_line(said: &Result<Value, String>) -> String {
    match said {
        Ok(state) => format!(
            "pai-cloud: building a page from chat is {} and {}{}",
            if state["on"] == true { "on" } else { "off" },
            if state["ready"] == true {
                "ready"
            } else {
                "not ready"
            },
            state["why"]
                .as_str()
                .map_or_else(String::new, |why| format!(": {why}"))
        ),
        Err(why) => format!("pai-cloud: building a page from chat can't be read: {why}"),
    }
}

/// Asks pai-tasks at once and every [`READY_EVERY`] on a thread of its
/// own, so `can` names `build.make` only while it is on and ready. The
/// journal says each change, never more.
pub fn watch(socket: PathBuf) {
    let spawned = std::thread::Builder::new()
        .name("lamp-cloud-build-ready".into())
        .spawn(move || {
            let mut was = None;
            loop {
                let now = get(&socket, &json!({}));
                if now.is_err() {
                    READY.store(false, Ordering::Relaxed);
                }
                let now = now.map(Option::unwrap_or_default);
                if was.as_ref() != Some(&now) {
                    eprintln!("{}", ready_line(&now));
                    was = Some(now);
                }
                std::thread::sleep(READY_EVERY);
            }
        });
    if let Err(error) = spawned {
        eprintln!("pai-cloud: building a page: its readiness can't be watched: {error}");
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    /// Held by each test that has pai-tasks say a state, so none reads
    /// [`is_on`] and [`is_ready`] while another stores them.
    pub fn said() -> std::sync::MutexGuard<'static, ()> {
        static SAID: std::sync::Mutex<()> = std::sync::Mutex::new(());
        SAID.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A stand-in pai-tasks on a short path: each line asked, and the
    /// canned answers in turn.
    pub fn tasks(name: &str, answers: Vec<Value>) -> (PathBuf, std::sync::mpsc::Receiver<Value>) {
        let dir = PathBuf::from(format!("/tmp/bd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let socket = dir.join("make.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        let (seen, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for answer in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                seen.send(serde_json::from_str(&line).unwrap()).unwrap();
                writeln!(stream, "{answer}").unwrap();
            }
        });
        (socket, lines)
    }

    const ASK: &str = "Build me a page that counts down to New Year.";

    #[test]
    fn the_bounds_are_the_ones_pai_tasks_takes() {
        use pai_tasks::skill_make::builds;
        assert_eq!(MOST_ASK_BYTES, builds::MOST_ASK_BYTES);
        assert_eq!(MOST_PAGE_BYTES as u64, builds::MOST_PAGE_BYTES);
        for id in [
            "abcdefgh",
            "a-b_c-D9",
            &"x".repeat(64),
            "short",
            &"x".repeat(65),
            "abc.defgh",
            "abc defgh",
            "ábcdefgh",
        ] {
            assert_eq!(id_ok(id), builds::id_ok(id), "{id:?}");
        }
        for ask in [
            ASK,
            " ",
            "",
            "a\u{0}b",
            &"a".repeat(3000),
            &"a".repeat(3001),
            &"ộ".repeat(1000),
            &"ộ".repeat(1001),
        ] {
            assert_eq!(ask_ok(ask), builds::ask_ok(ask), "{ask:?}");
        }
        assert!(ask_ok(&"ộ".repeat(1000)) && !ask_ok(&"ộ".repeat(1001)));
        assert_eq!(SOCKET, pai_tasks::skill_make::MAKE_SOCKET);
    }

    #[test]
    fn a_request_not_of_its_shape_is_refused_here_and_pai_tasks_never_asked() {
        let nowhere = Path::new("/nowhere/make.sock");
        for data in [
            json!({"request_id": "abcdefgh"}),
            json!({"request_id": "abcdefgh", "ask": ASK, "more": true}),
            json!({"request_id": "short", "ask": ASK}),
            json!({"request_id": "abcdefgh", "ask": "   "}),
            json!({"request_id": "abcdefgh", "ask": "a".repeat(MOST_ASK_BYTES + 1)}),
            json!({"request_id": 12345678, "ask": ASK}),
            json!([1]),
            Value::Null,
        ] {
            assert_eq!(make(nowhere, &data), Err(BAD_REQUEST.to_owned()), "{data}");
        }
        for data in [
            json!({}),
            json!({"request_id": "abc"}),
            json!({"request_id": "abcdefgh", "x": 1}),
        ] {
            assert_eq!(made(nowhere, &data), Err(BAD_REQUEST.to_owned()), "{data}");
        }
        for data in [
            json!({}),
            json!({"on": "yes"}),
            json!({"on": true, "by": "app"}),
            Value::Null,
        ] {
            assert_eq!(set_asked(&data), Err(BAD_REQUEST.to_owned()), "{data}");
        }
        assert_eq!(set_asked(&json!({"on": true})), Ok(true));
        assert_eq!(set_asked(&json!({"on": false})), Ok(false));
        assert_eq!(get(nowhere, &json!({"x": 1})), Err(BAD_REQUEST.to_owned()));
        // Well formed, with no pai-tasks: unreached.
        assert_eq!(get(nowhere, &Value::Null), Err(UNREACHED.to_owned()));
        assert_eq!(
            make(nowhere, &json!({"request_id": "abcdefgh", "ask": ASK})),
            Err(UNREACHED.to_owned())
        );
    }

    #[test]
    fn each_kind_is_handed_to_pai_tasks_and_its_answer_told() {
        let _said = said();
        let page = "<!doctype html><p>Soon</p>".repeat(1000);
        let (socket, seen) = tasks(
            "kinds",
            vec![
                json!({"on": false, "ready": true, "why": "off"}),
                json!({"on": true, "ready": true}),
                json!({"refused": "agent_not_ready"}),
                json!({"request_id": "build-001", "state": "making"}),
                json!({"refused": "busy"}),
                json!({"request_id": "build-001", "state": "done",
                    "files": [{"path": "index.html", "text": page}], "note": "A countdown."}),
                json!({"request_id": "build-002", "state": "failed", "why": "too_large"}),
                json!({"request_id": "build-003", "state": "unknown"}),
                json!({"request_id": "build-004", "state": "done",
                    "files": [{"path": "../etc/passwd", "text": "x"}], "note": ""}),
                json!({"request_id": "build-005", "state": "done",
                    "files": [{"path": "index.html", "body": "x"}], "note": ""}),
            ],
        );
        assert_eq!(
            get(&socket, &json!({})),
            Ok(Some(json!({"on": false, "ready": true, "why": "off"})))
        );
        assert_eq!(seen.recv().unwrap(), json!({"build_get": {}}));
        assert!(!is_on() && is_ready());
        assert_eq!(set(&socket, true), Ok(Some(json!({"on": true}))));
        assert_eq!(seen.recv().unwrap(), json!({"build_set": {"on": true}}));
        assert!(is_on(), "kept for can at once");
        assert_eq!(set(&socket, true), Err("agent_not_ready".to_owned()));
        seen.recv().unwrap();
        let asked = json!({"request_id": "build-001", "ask": ASK});
        assert_eq!(
            make(&socket, &asked),
            Ok(Some(json!({"request_id": "build-001", "state": "making"})))
        );
        assert_eq!(
            seen.recv().unwrap(),
            json!({"build_make": {"request_id": "build-001", "ask": ASK}})
        );
        assert_eq!(make(&socket, &asked), Err("busy".to_owned()));
        seen.recv().unwrap();
        let done = made(&socket, &json!({"request_id": "build-001"}))
            .unwrap()
            .unwrap();
        assert_eq!(
            seen.recv().unwrap(),
            json!({"build_made": {"request_id": "build-001"}})
        );
        assert_eq!(
            done,
            json!({"request_id": "build-001", "state": "done",
                "files": [{"path": "index.html", "text": page}], "note": "A countdown."})
        );
        assert_eq!(
            made(&socket, &json!({"request_id": "build-002"})),
            Ok(Some(
                json!({"request_id": "build-002", "state": "failed", "why": "too_large"})
            ))
        );
        assert_eq!(
            made(&socket, &json!({"request_id": "build-003"})),
            Ok(Some(json!({"request_id": "build-003", "state": "unknown"})))
        );
        // A file but `index.html` is never passed on.
        assert_eq!(
            made(&socket, &json!({"request_id": "build-004"})),
            Err(UNREACHED.to_owned())
        );
        // Its one file with no text: refused, never a panic.
        assert_eq!(
            made(&socket, &json!({"request_id": "build-005"})),
            Err(UNREACHED.to_owned())
        );
        let _ = std::fs::remove_dir_all(socket.parent().unwrap());
    }

    /// A reply past what the broker certainly carries is never sent: the
    /// page in it is told `failed`, `too_large`. One within, as it is.
    #[test]
    fn a_page_whose_reply_is_past_a_mebibyte_is_told_too_large() {
        let reply = |text: &str| {
            json!({"cmd": "data", "kind": "build.made", "status": "success",
                "data": {"request_id": "build-big", "state": "done",
                    "files": [{"path": "index.html", "text": text}], "note": "n"}})
        };
        // Plain bytes: the largest page fits.
        let mut fits = reply(&"a".repeat(MOST_PAGE_BYTES));
        let was = fits.clone();
        carried(&mut fits, "build.made");
        assert_eq!(fits, was);
        // Quotes escape to two bytes each, control characters to six: past.
        for text in [
            "\"".repeat(MOST_PAGE_BYTES),
            "\u{1}".repeat(MOST_PAGE_BYTES / 2),
        ] {
            let mut past = reply(&text);
            assert!(past.to_string().len() > MOST_REPLY_BYTES);
            carried(&mut past, "build.made");
            assert_eq!(
                past["data"],
                json!({"request_id": "build-big", "state": "failed", "why": "too_large"})
            );
            assert!(past.to_string().len() < 1024);
        }
        // Only `build.made`'s page.
        let mut other = reply(&"\"".repeat(MOST_PAGE_BYTES));
        let was = other.clone();
        carried(&mut other, "build.get");
        assert_eq!(other, was);
    }

    /// The largest page, each byte escaped at worst, still fits what is
    /// read of pai-tasks' answer.
    #[test]
    fn the_largest_page_escaped_at_worst_is_read_whole() {
        let page = "\u{1}".repeat(MOST_PAGE_BYTES);
        let told = json!({"request_id": "build-big", "state": "done",
            "files": [{"path": "index.html", "text": page}], "note": "n"});
        assert!(
            told.to_string().len() < MOST_TOLD_BYTES,
            "{}",
            told.to_string().len()
        );
        let (socket, _seen) = tasks("big", vec![told]);
        let done = made(&socket, &json!({"request_id": "build-big"}))
            .unwrap()
            .unwrap();
        assert_eq!(
            done["files"][0]["text"].as_str().unwrap().len(),
            MOST_PAGE_BYTES
        );
        let _ = std::fs::remove_dir_all(socket.parent().unwrap());
    }

    #[test]
    fn a_failure_says_its_code_as_why_only_for_these_kinds() {
        let mut reply = json!({"status": "failure", "error": "busy"});
        with_why(&mut reply, "build.make", &Err("busy".into()));
        assert_eq!(reply["data"], json!({"why": "busy"}));
        let mut other = json!({"status": "failure", "error": "x"});
        with_why(&mut other, "skills.make", &Err("x".into()));
        assert!(other.get("data").is_none());
        let mut fine = json!({"status": "success", "data": {"on": true}});
        with_why(&mut fine, "build.get", &Ok(None));
        assert_eq!(fine["data"], json!({"on": true}));
    }
}
