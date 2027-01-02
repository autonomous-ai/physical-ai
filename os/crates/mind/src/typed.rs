//! A line typed on the lamp itself: the text version of talking to it, from the page Inside the
//! lamp. It skips the name and the words' hearing, and everything after is the real path: the mind
//! answers it aloud, its acts and moves are asked, and the stream hears it.
//!
//! - **Only from the lamp itself:** a socket in the mind's own folder ([`SOCKET`], `0600` in a
//!   `0700` folder), and on Linux only a root peer is heard (`SO_PEERCRED`). The page reaches it
//!   over its SSH session, as root, by `pai-mind type '{"text":"…"}'` ([`ask`]).
//! - **One JSON line in, one out:** `{"text"}`, 1 to [`MOST_CHARS`] characters, and
//!   `{"accepted":true,"line":…}` or `{"accepted":false,"line":null,"why":…}` ([`Outcome`]).
//! - **Taken as a person's line:** its words go on `hearing/line`, final and called for `typed`,
//!   with no `who`, as nobody was heard. There the mind and every other reader take it up as any
//!   line, so nothing here can take it back.
//! - **Not while the lamp is muted, its slide shut, or it is paused:** nobody types to it either.
//! - **A stop is not kept waiting:** the line is said as it comes, though the lamp speaks, and is
//!   judged as a spoken one is ([`crate::call`]).
//! - **The journal:** counts and codes only, never the words typed.
use crate::Senses;
use pai_bus::Bus;
use pai_msgs::{Called, CalledWhy, HearingLine, OpenedBy, Pause};
use serde::{Deserialize, Serialize};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// The socket, in the mind's own runtime folder.
pub const SOCKET: &str = "/run/pai-mind/typed.sock";
/// The most characters a typed line holds.
pub const MOST_CHARS: usize = 300;
/// The longest `pai-mind type` waits for the running mind's answer.
const ANSWER_WITHIN: Duration = Duration::from_secs(4);
/// The longest the mind waits for the one line of whoever opened its socket.
const ASKED_WITHIN: Duration = Duration::from_secs(2);
/// The most a request line may be, in bytes.
const MOST_BYTES: u64 = 4096;
/// The one user the lamp takes a typed line from.
const ROOT: u32 = 0;

/// What became of a typed line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub accepted: bool,
    /// Its `hearing/line` id, when it was said there.
    pub line: Option<String>,
    /// Why it wasn't taken: `bad_text`, `muted`, `paused`, `no_voice` (nobody there to take it), or
    /// `not_root`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl Outcome {
    fn taken(line: String) -> Self {
        Self {
            accepted: true,
            line: Some(line),
            why: None,
        }
    }

    fn refused(why: &str) -> Self {
        Self {
            accepted: false,
            line: None,
            why: Some(why.to_owned()),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    text: String,
}

/// The text of a typed line, trimmed, if it is one: 1 to [`MOST_CHARS`] characters, one line.
fn text_of(line: &str) -> Option<String> {
    let asked: Asked = serde_json::from_str(line).ok()?;
    let text = asked.text.trim();
    let chars = text.chars().count();
    (chars > 0 && chars <= MOST_CHARS && !text.contains(['\n', '\r'])).then(|| text.to_owned())
}

/// `words` as the line they are, typed at `at_us`: whole at once, called, and said by nobody seen.
pub(crate) fn line_of(words: String, at_us: u64) -> HearingLine {
    let harm = pai_care::said_harm(&words);
    HearingLine {
        name_in_line: None,
        words_before_name: false,
        since_name: false,
        another_voice: false,
        line: format!("typed-{}-{at_us:x}", std::process::id()),
        r#final: true,
        called: Called {
            open: true,
            why: Some(CalledWhy::Typed),
        },
        who: None,
        face: None,
        seen_by: None,
        not_by: Vec::new(),
        faced: false,
        start_us: at_us,
        words: Some(words),
        until_us: None,
        voices: Vec::new(),
        person_sure: None,
        sound: None,
        opened: Some(OpenedBy::Typed),
        care: harm,
        harm,
        cut_answer: false,
        words_unknown: false,
        again: None,
        language: None,
        other_reading: None,
        first_words: None,
        read_from_us: None,
    }
}

/// Whether the keeper has paused the lamp: it would hold the answer back.
fn paused(bus: &Bus) -> bool {
    let said = bus.latest(Pause::TOPIC).ok().flatten();
    said.and_then(|said| said.parse::<Pause>().ok())
        .is_some_and(|pause| pause.paused)
}

/// Takes typed lines on [`SOCKET`] and says each on `bus`. It returns only when it can't listen.
pub fn serve(bus: &Bus, senses: &Arc<dyn Senses>) -> io::Result<()> {
    serve_at(Path::new(SOCKET), ROOT, bus, senses)
}

/// [`serve`] at `path`, taking lines from the user `from` alone.
fn serve_at(path: &Path, from: u32, bus: &Bus, senses: &Arc<dyn Senses>) -> io::Result<()> {
    let mut lines =
        bus.publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "mind")?;
    let mut say = |words: String| {
        if !senses.open() {
            return Outcome::refused("muted");
        }
        if paused(bus) {
            return Outcome::refused("paused");
        }
        let at_us = crate::clock::now_us().max(1);
        let line = line_of(words, at_us);
        match lines.publish_json(at_us, &line) {
            Ok(_) => Outcome::taken(line.line),
            Err(error) => {
                eprintln!("pai-mind: a typed line can't be said: {error}");
                Outcome::refused("no_voice")
            }
        }
    };
    for stream in bind(path)?.incoming().flatten() {
        answer(stream, from, &mut say);
    }
    Ok(())
}

/// Listens at `path`. A socket a mind that is gone left there is taken over.
fn bind(path: &Path) -> io::Result<UnixListener> {
    match std::fs::symlink_metadata(path) {
        Ok(there) if there.file_type().is_socket() => std::fs::remove_file(path)?,
        _ => {}
    }
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

fn answer(mut stream: UnixStream, from: u32, say: &mut impl FnMut(String) -> Outcome) {
    let _ = stream.set_read_timeout(Some(ASKED_WITHIN));
    // Read also when it is refused: a socket closed on words still in it takes the answer with it.
    let mut line = String::new();
    let read = BufReader::new((&stream).take(MOST_BYTES)).read_line(&mut line);
    let outcome = if is_from(&stream, from) {
        let text = read.ok().and_then(|_| text_of(&line));
        text.map_or_else(|| Outcome::refused("bad_text"), say)
    } else {
        Outcome::refused("not_root")
    };
    eprintln!(
        "pai-mind: a typed line: {}",
        match &outcome.why {
            None => "taken".to_owned(),
            Some(why) => format!("not taken ({why})"),
        }
    );
    if let Ok(mut text) = serde_json::to_string(&outcome) {
        text.push('\n');
        let _ = stream.write_all(text.as_bytes());
    }
}

/// Whether the peer is the user `from` (Linux only; elsewhere, for a developer's machine, anyone
/// who can open the socket, which is the mind's own user alone).
#[cfg(target_os = "linux")]
fn is_from(stream: &UnixStream, from: u32) -> bool {
    rustix::net::sockopt::socket_peercred(stream).is_ok_and(|peer| peer.uid.as_raw() == from)
}

#[cfg(not(target_os = "linux"))]
fn is_from(_stream: &UnixStream, _from: u32) -> bool {
    true
}

/// `pai-mind type JSON`: hands `json` to the running mind at `path` and gives its answer line. A
/// mind that can't be reached is `no_voice`.
pub fn ask(path: &Path, json: &str) -> String {
    let answer = || -> io::Result<String> {
        let mut stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(ANSWER_WITHIN))?;
        stream.write_all(json.trim().as_bytes())?;
        stream.write_all(b"\n")?;
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line)?;
        Ok(line.trim().to_owned())
    };
    answer()
        .ok()
        .filter(|line| serde_json::from_str::<Outcome>(line).is_ok())
        .or_else(|| serde_json::to_string(&Outcome::refused("no_voice")).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn a_typed_line_is_one_short_line_of_text() {
        assert_eq!(
            text_of(r#"{"text":"  do a happy wiggle "}"#).as_deref(),
            Some("do a happy wiggle")
        );
        for bad in [
            r#"{"text":""}"#,
            r#"{"text":"   "}"#,
            r#"{"text":"two\nlines"}"#,
            r#"{"text":"x","more":1}"#,
            r#"{"words":"x"}"#,
            "not json",
        ] {
            assert_eq!(text_of(bad), None, "{bad}");
        }
        let of = |text: String| text_of(&format!(r#"{{"text":"{text}"}}"#));
        assert!(
            of("é".repeat(MOST_CHARS)).is_some(),
            "characters, not bytes"
        );
        assert_eq!(of("a".repeat(MOST_CHARS + 1)), None);
    }

    /// Words of self-harm say so on the line itself, typed as heard, so no reader keeps them.
    #[test]
    fn a_typed_line_passes_the_contracts_check_and_says_when_it_is_of_self_harm() {
        for (words, harm) in [("I wish I was dead", true), ("what's the weather", false)] {
            let line = line_of(words.into(), 5_000);
            line.check().unwrap();
            assert_eq!((line.care, line.harm), (harm, harm), "{words}");
        }
    }

    struct Gate(AtomicBool);
    impl Senses for Gate {
        fn world(&self) -> Option<serde_json::Value> {
            None
        }
        fn recall(&self, _line: &str, _words: &str) -> Vec<String> {
            Vec::new()
        }
        fn open(&self) -> bool {
            self.0.load(Ordering::SeqCst)
        }
    }

    /// Over the socket and onto the bus: said once, as a person's line that is called. A bad one, one
    /// for a muted or a paused lamp and another user's are refused, and none of them is said.
    #[test]
    fn a_typed_line_is_said_once_and_a_refused_one_never() {
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::new(dir.path().join("bus")).unwrap();
        let mut heard = bus
            .subscribe_typed(HearingLine::TOPIC, "test_typed", HearingLine::TYPE)
            .unwrap();
        let mut keeper = bus
            .publisher_declared(Pause::TOPIC, &Pause::declaration(), "keeper")
            .unwrap();
        let gate = Arc::new(Gate(AtomicBool::new(true)));
        let senses: Arc<dyn Senses> = gate.clone();
        // The test's own user stands in for root, whoever runs it.
        let me = std::os::unix::fs::MetadataExt::uid(&std::fs::metadata(dir.path()).unwrap());
        let listen = |name: &str, from: u32| {
            let path = dir.path().join(name);
            let (at, bus, senses) = (path.clone(), bus.clone(), Arc::clone(&senses));
            std::thread::spawn(move || serve_at(&at, from, &bus, &senses));
            // Its file is there before anybody listens at it.
            while std::os::unix::net::UnixStream::connect(&path).is_err() {
                std::thread::sleep(Duration::from_millis(2));
            }
            path
        };
        let typed = listen("typed.sock", me);
        let wiggle = r#"{"text":"do a happy wiggle"}"#;
        let why = |json: &str| {
            let said: Outcome = serde_json::from_str(&ask(&typed, json)).unwrap();
            (said.line, said.why)
        };
        let refused = |code: &str| (None, Some(code.to_owned()));

        let (line, none) = why(wiggle);
        assert_eq!(none, None);
        let said = heard.recv(Duration::from_secs(5)).unwrap().unwrap();
        let said: HearingLine = said.parse().unwrap();
        assert_eq!(Some(&said.line), line.as_ref());
        assert_eq!(said.words.as_deref(), Some("do a happy wiggle"));
        assert_eq!(said.called.why, Some(CalledWhy::Typed));

        assert_eq!(why(r#"{"text":""}"#), refused("bad_text"));
        gate.0.store(false, Ordering::SeqCst);
        assert_eq!(why(wiggle), refused("muted"));
        gate.0.store(true, Ordering::SeqCst);
        let mut pause = |paused| {
            let now_us = pai_bus::monotonic_us();
            keeper.publish_json(now_us, &Pause { paused }).unwrap();
        };
        pause(true);
        assert_eq!(why(wiggle), refused("paused"));
        pause(false);
        #[cfg(target_os = "linux")]
        {
            let others = listen("others.sock", me + 1);
            assert_eq!(
                ask(&others, wiggle),
                r#"{"accepted":false,"line":null,"why":"not_root"}"#
            );
        }
        assert_eq!(
            ask(&dir.path().join("none.sock"), wiggle),
            r#"{"accepted":false,"line":null,"why":"no_voice"}"#
        );
        assert!(heard.recv(Duration::from_millis(200)).unwrap().is_none());
        // The next one is a line of its own; and a mind that begins again takes the socket over.
        assert_ne!(why(wiggle).0, line);
        assert!(bind(&typed).is_ok() && bind(&typed).is_ok());
    }
}
