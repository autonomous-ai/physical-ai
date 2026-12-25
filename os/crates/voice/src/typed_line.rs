//! A line typed on the lamp itself (the product owner's ask, the PM's 15:14 on #12464): the
//! text version of talking to the lamp, from the page Inside the lamp. It skips the name and
//! the words' hearing and goes straight in, and everything after is the real path: the talker
//! answers it aloud, its acts and moves are asked, and the stream hears it.
//!
//! - **Only from the lamp itself:** a socket in the voice's own folder ([`SOCKET`], `0600` in a
//!   `0700` folder, root's), and on Linux only a root peer is heard (`SO_PEERCRED`). The page
//!   reaches it over its SSH session as `sudo -n pai-voice type '{"text":"…"}'` ([`ask`]).
//! - **One JSON line in, one out:** `{"text"}`, 1 to [`MOST_CHARS`] characters, and
//!   `{"accepted":true,"line":…,"request":…}` or `{"accepted":false,"why":…}` ([`Outcome`]).
//! - **Taken as a person's line:** its words go on `hearing/line`, final and called for `typed`,
//!   said by the voice's other process, which hears (`crate::hearing::typed_line`). There
//!   `pai-call` and the mind take it up as any line. Once it is there it is taken, and the page is
//!   told so: nothing here can take it back from the mind.
//! - **Its answer** is a talk the voice holds no turn open for, as nothing was heard: one is opened
//!   when its words come ([`is_one`], `crate::say::action::talk`), so it never talks over a person.
//! - **A stop is not kept waiting:** the line is said as it comes, though the lamp speaks, so
//!   `pai-call` judges it at once. One it takes for a stop or a pause cuts the speech as a spoken
//!   one does (`crate::pause_in`).
//! - **The journal:** counts and codes only, never the words typed.
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    io::{self, BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::Path,
    sync::Mutex,
    time::Duration,
};

/// The socket, in the voice's own runtime folder.
pub const SOCKET: &str = "/run/pai-voice/typed.sock";
/// The most characters a typed line holds.
pub const MOST_CHARS: usize = 300;
/// The longest `pai-voice type` waits for the running voice's answer: past the second the
/// process that hears has for saying the line.
const ANSWER_WITHIN: Duration = Duration::from_secs(4);
/// The most a request line may be, in bytes.
const MOST_BYTES: u64 = 4096;

/// What became of a typed line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub accepted: bool,
    /// Its `hearing/line` id, when it was said there.
    pub line: Option<String>,
    /// Why it wasn't taken: `bad_text`, `muted`, `paused`, `no_voice`, `not_root`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl Outcome {
    pub fn taken(line: String) -> Self {
        Self {
            accepted: true,
            line: Some(line),
            why: None,
        }
    }

    pub fn refused(why: &str) -> Self {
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
pub fn text_of(line: &str) -> Option<String> {
    let asked: Asked = serde_json::from_str(line).ok()?;
    let text = asked.text.trim();
    let chars = text.chars().count();
    (chars > 0 && chars <= MOST_CHARS && !text.contains(['\n', '\r'])).then(|| text.to_owned())
}

/// The one user the lamp takes a typed line from.
const ROOT: u32 = 0;

/// The newest typed lines the mind has, by their `hearing/line` ids.
static TAKEN: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Whether `line` was typed, so that the voice has no turn open for its answer.
pub(crate) fn is_one(line: &str) -> bool {
    TAKEN
        .lock()
        .is_ok_and(|taken| taken.iter().any(|of| of == line))
}

pub(crate) fn took(line: &str) {
    if let Ok(mut taken) = TAKEN.lock() {
        taken.push_back(line.to_owned());
        while taken.len() > crate::settled::KEPT {
            taken.pop_front();
        }
    }
}

/// Says `text` on `hearing/line`, by the process that hears: taken once it is there, since the
/// mind answers it from there. Muted, or paused by the keeper, it is not said.
fn hand_over(text: &str) -> Outcome {
    hand_over_on(pai_bus::Bus::from_environment(), text)
}

fn hand_over_on(bus: io::Result<pai_bus::Bus>, text: &str) -> Outcome {
    // A paused lamp would hold the answer back, so the mind isn't given the line.
    if let Ok(bus) = &bus
        && pai_body::pause_in::PauseIn::on(bus.clone()).paused()
    {
        return Outcome::refused("paused");
    }
    let said = bus
        .and_then(|bus| crate::second_provider::Hand::on(&bus))
        .map_err(|error| error.to_string())
        .and_then(|mut hand| {
            let now_us = pai_bus::monotonic_us();
            let id = format!("typed-{}-{now_us:x}", std::process::id());
            hand.typed(&id, text, now_us)
        });
    match said {
        Ok(Some(line)) => {
            took(&line);
            Outcome::taken(line)
        }
        Ok(None) => Outcome::refused("muted"),
        Err(error) => {
            eprintln!("pai-voice: a typed line can't be said: {error}");
            Outcome::refused("no_voice")
        }
    }
}

/// Binds [`SOCKET`] and answers it on a thread of its own, for as long as the voice runs.
pub fn start() {
    start_at(Path::new(SOCKET), ROOT, hand_over);
}

/// [`start`] at `path`, taking lines from the user `from` alone, each handed to `hand_over`.
fn start_at(path: &Path, from: u32, hand_over: fn(&str) -> Outcome) {
    let (listener, bound) = match crate::say::bind(path, None) {
        Ok(bound) => bound,
        Err(error) => {
            eprintln!("pai-voice: a typed line can't be taken: {error}");
            return;
        }
    };
    let started = std::thread::Builder::new()
        .name("pai-voice-typed".into())
        .spawn(move || {
            let _bound = bound;
            for stream in listener.incoming().flatten() {
                serve(stream, from, hand_over);
            }
        });
    if let Err(error) = started {
        eprintln!("pai-voice: a typed line can't be taken: {error}");
    }
}

fn serve(stream: UnixStream, from: u32, hand_over: fn(&str) -> Outcome) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let outcome = if !is_from(&stream, from) {
        Outcome::refused("not_root")
    } else {
        let mut line = String::new();
        let read = BufReader::new(stream.try_clone().ok().map_or_else(
            || Box::new(io::empty()) as Box<dyn io::Read>,
            |s| Box::new(io::Read::take(s, MOST_BYTES)),
        ))
        .read_line(&mut line);
        match read.ok().and_then(|_| text_of(&line)) {
            Some(text) => hand_over(&text),
            None => Outcome::refused("bad_text"),
        }
    };
    eprintln!(
        "pai-voice: a typed line: {}",
        match &outcome.why {
            None => "taken".to_owned(),
            Some(why) => format!("not taken ({why})"),
        }
    );
    let mut stream = stream;
    if let Ok(mut text) = serde_json::to_string(&outcome) {
        text.push('\n');
        let _ = stream.write_all(text.as_bytes());
    }
}

/// Whether the peer is the user `from` (Linux only; elsewhere, for a developer's machine, anyone
/// who can open the socket, which is the voice's own user alone).
fn is_from(stream: &UnixStream, from: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        rustix::net::sockopt::socket_peercred(stream).is_ok_and(|peer| peer.uid.as_raw() == from)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (stream, from);
        true
    }
}

/// `pai-voice type JSON`: hands `json` to the running voice at `path` and gives its answer
/// line; a voice that can't be reached is `no_voice`.
pub fn ask(path: &Path, json: &str) -> String {
    let answer = (|| -> io::Result<String> {
        let mut stream = UnixStream::connect(path)?;
        stream.set_read_timeout(Some(ANSWER_WITHIN))?;
        stream.write_all(json.trim().as_bytes())?;
        stream.write_all(b"\n")?;
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line)?;
        Ok(line.trim().to_owned())
    })();
    match answer {
        Ok(line) if serde_json::from_str::<Outcome>(&line).is_ok() => line,
        _ => serde_json::to_string(&Outcome::refused("no_voice")).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let long = format!(r#"{{"text":"{}"}}"#, "é".repeat(MOST_CHARS));
        assert!(text_of(&long).is_some(), "300 characters, not bytes");
        let longer = format!(r#"{{"text":"{}"}}"#, "a".repeat(MOST_CHARS + 1));
        assert_eq!(text_of(&longer), None);
    }

    #[test]
    fn the_answer_is_one_json_line() {
        assert_eq!(
            serde_json::to_string(&Outcome::taken("voice-typed-3".into())).unwrap(),
            r#"{"accepted":true,"line":"voice-typed-3"}"#
        );
        assert_eq!(
            serde_json::to_string(&Outcome::refused("muted")).unwrap(),
            r#"{"accepted":false,"line":null,"why":"muted"}"#
        );
    }

    /// Over the socket: a typed line is handed over once, and what became of it comes back as one
    /// line; a bad one is refused without being handed over; with no voice there, the command says
    /// `no_voice`.
    #[test]
    fn a_typed_line_is_handed_over_and_its_answer_comes_back() {
        fn heard(text: &str) -> Outcome {
            assert_eq!(text, "do a happy wiggle");
            Outcome::taken("voice-typed-1".into())
        }
        let dir = std::env::temp_dir().join(format!("pai-typed-{}", std::process::id()));
        let path = dir.join("typed.sock");
        // The test's own user stands in for root, whoever runs it.
        std::fs::create_dir_all(&dir).unwrap();
        let me = std::os::unix::fs::MetadataExt::uid(&std::fs::metadata(&dir).unwrap());
        start_at(&path, me, heard);
        #[cfg(target_os = "linux")]
        {
            let other = dir.join("other.sock");
            start_at(&other, me + 1, heard);
            assert_eq!(
                ask(&other, r#"{"text":"do a happy wiggle"}"#),
                r#"{"accepted":false,"line":null,"why":"not_root"}"#,
                "another user's line"
            );
        }
        assert_eq!(
            ask(&path, r#"{"text":"do a happy wiggle"}"#),
            r#"{"accepted":true,"line":"voice-typed-1"}"#
        );
        assert_eq!(
            ask(&path, r#"{"text":""}"#),
            r#"{"accepted":false,"line":null,"why":"bad_text"}"#
        );
        assert_eq!(
            ask(&dir.join("none.sock"), r#"{"text":"hi"}"#),
            r#"{"accepted":false,"line":null,"why":"no_voice"}"#
        );
    }

    /// A paused lamp isn't given the line: with no process that hears on this bus, one asked
    /// for it would be `no_voice`.
    #[test]
    fn a_paused_lamp_refuses_a_typed_line_before_it_is_said() {
        let root = std::env::temp_dir().join(format!("pai-typed-pause-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut keeper = bus
            .publisher_declared(
                pai_msgs::Pause::TOPIC,
                &pai_msgs::Pause::declaration(),
                "keeper",
            )
            .unwrap();
        for (paused, why) in [(true, "paused"), (false, "no_voice")] {
            let now_us = pai_bus::monotonic_us();
            keeper
                .publish_json(now_us, &pai_msgs::Pause { paused })
                .unwrap();
            let bus = pai_bus::Bus::new(&root);
            assert_eq!(hand_over_on(bus, "hi"), Outcome::refused(why));
        }
        let _ = std::fs::remove_dir_all(root);
    }

    /// The newest are known, whatever came of them.
    #[test]
    fn a_line_that_was_typed_is_known_as_one() {
        took("voice-typed-of-this-test");
        assert!(is_one("voice-typed-of-this-test"));
        assert!(!is_one("voice-line-of-this-test"));
    }
}
