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
//! - **Taken as a person's line:** a written turn marked typed (`ProviderInput::Written`'s
//!   `typed`), started when the lamp is free as any written turn is: nothing in hand, nobody
//!   heard, the speaker free. Its words go on `voice/heard` with its request, and its line on
//!   `hearing/line`, final and called for `typed`, by the voice's other process, which hears
//!   (`crate::hearing::typed_line`): there `pai-call` and the mind take it up as any line. It never talks over a person: a lamp mid-line for [`WAIT_FREE`] answers
//!   `busy`, and a muted or paused one `muted`.
//! - **A stop is not kept waiting:** the line is said on `hearing/line` as it comes, though the
//!   lamp speaks, so `pai-call` judges it at once. One it takes for a stop or a pause cuts the
//!   speech as a spoken one does (`crate::pause_in`), and is taken, with no answer ([`settled`]).
//! - **The journal:** counts and codes only, never the words typed.
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    io::{self, BufRead, BufReader, Write},
    os::unix::net::UnixStream,
    path::Path,
    sync::{Mutex, mpsc},
    time::{Duration, Instant},
};

/// The socket, in the voice's own runtime folder.
pub const SOCKET: &str = "/run/pai-voice/typed.sock";
/// The most characters a typed line holds.
pub const MOST_CHARS: usize = 300;
/// The longest a typed line waits for the lamp to be free.
pub const WAIT_FREE: Duration = Duration::from_secs(3);
/// The written turn's basis (`crate::coordinator`'s `commit_written_turn`).
pub const BASIS: &str = "typed";
/// The most a request line may be, in bytes.
const MOST_BYTES: u64 = 4096;

/// What became of a typed line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outcome {
    pub accepted: bool,
    /// Its `hearing/line` id, when it was said there.
    pub line: Option<String>,
    /// The voice's request for it: `voice/heard` and `voice/said` carry it. None for a stop or a
    /// pause, which is not answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub request: Option<u64>,
    /// Why it wasn't taken: `bad_text`, `muted`, `busy`, `no_voice`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl Outcome {
    pub fn taken(line: Option<String>, request: u64) -> Self {
        Self {
            accepted: true,
            line,
            request: Some(request),
            why: None,
        }
    }

    pub fn refused(why: &str) -> Self {
        Self {
            accepted: false,
            line: None,
            request: None,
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

/// A typed line waiting for the lamp to be free.
pub struct Ask {
    pub text: String,
    /// Its `hearing/line` id, when it was said there.
    pub line: Option<String>,
    asked: Instant,
    told: mpsc::Sender<Outcome>,
}

impl Ask {
    /// Waited longer than [`WAIT_FREE`].
    fn expired(&self) -> bool {
        self.asked.elapsed() > WAIT_FREE
    }

    pub fn answer(self, outcome: Outcome) {
        let _ = self.told.send(outcome);
    }
}

/// The one user the lamp takes a typed line from.
const ROOT: u32 = 0;

static ASKS: Mutex<VecDeque<Ask>> = Mutex::new(VecDeque::new());

/// The oldest typed line waiting, for the coordinator. One that waited past [`WAIT_FREE`] is
/// refused here, free lamp or not: the page is told, or was, that it wasn't taken, so it is
/// never answered later.
pub fn next() -> Option<Ask> {
    loop {
        let ask = ASKS.lock().ok()?.pop_front()?;
        if !ask.expired() {
            return Some(ask);
        }
        ask.answer(Outcome::refused("busy"));
    }
}

/// `ask`, not taken yet, back at the front.
pub fn put_back(ask: Ask) {
    if let Ok(mut asks) = ASKS.lock() {
        asks.push_front(ask);
    }
}

/// The line `line` was a stop or a pause, which its verdict has already done: taken, and no
/// turn is made of it. A line not typed, or not waiting, is none of these.
pub fn settled(line: &str) {
    let ask = ASKS.lock().ok().and_then(|mut asks| {
        let at = asks
            .iter()
            .position(|ask| ask.line.as_deref() == Some(line))?;
        asks.remove(at)
    });
    if let Some(ask) = ask {
        ask.answer(Outcome {
            accepted: true,
            line: Some(line.to_owned()),
            request: None,
            why: None,
        });
    }
}

/// Says `text` on `hearing/line`, queues it and waits for what became of it. Muted, it is not
/// said there.
pub fn hand_over(text: String) -> Outcome {
    // The queue to the hearing thread is the process's: in a test, another test's thread would
    // say this line as its own.
    let line = if cfg!(test) { None } else { said_as(&text) };
    let (told, outcome) = mpsc::channel();
    match ASKS.lock() {
        Ok(mut asks) => asks.push_back(Ask {
            text,
            line,
            asked: Instant::now(),
            told,
        }),
        Err(_) => return Outcome::refused("no_voice"),
    }
    outcome
        .recv_timeout(WAIT_FREE + Duration::from_secs(2))
        .unwrap_or_else(|_| Outcome::refused("no_voice"))
}

/// The `hearing/line` id `text` was said under, by the process that hears; none when it was not
/// said there.
fn said_as(text: &str) -> Option<String> {
    let bus = pai_bus::Bus::from_environment().ok()?;
    let mut hand = crate::second_provider::Hand::on(&bus)
        .inspect_err(|error| eprintln!("pai-voice: a typed line can't be said: {error}"))
        .ok()?;
    let now_us = pai_bus::monotonic_us();
    hand.typed(
        &format!("typed-{}-{now_us:x}", std::process::id()),
        text,
        now_us,
    )
}

/// Binds [`SOCKET`] and answers it on a thread of its own, for as long as the voice runs.
pub fn start() {
    start_at(Path::new(SOCKET), ROOT);
}

/// [`start`] at `path`, taking lines from the user `from` alone.
fn start_at(path: &Path, from: u32) {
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
                serve(stream, from);
            }
        });
    if let Err(error) = started {
        eprintln!("pai-voice: a typed line can't be taken: {error}");
    }
}

fn serve(stream: UnixStream, from: u32) {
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
            Some(text) => hand_over(text),
            None => Outcome::refused("bad_text"),
        }
    };
    eprintln!(
        "pai-voice: a typed line: {}",
        match &outcome.why {
            None => format!(
                "taken, request {}",
                outcome
                    .request
                    .map_or_else(|| "-".into(), |r| r.to_string())
            ),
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
        stream.set_read_timeout(Some(WAIT_FREE + Duration::from_secs(4)))?;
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
            serde_json::to_string(&Outcome::taken(Some("voice-typed-3".into()), 41)).unwrap(),
            r#"{"accepted":true,"line":"voice-typed-3","request":41}"#
        );
        assert_eq!(
            serde_json::to_string(&Outcome::refused("busy")).unwrap(),
            r#"{"accepted":false,"line":null,"why":"busy"}"#
        );
    }

    /// Over the socket: a typed line is handed to whoever takes it from the queue, and its
    /// answer comes back as one line; a bad one is refused without reaching the queue; with no
    /// voice there, the command says `no_voice`.
    #[test]
    fn a_typed_line_reaches_the_queue_and_its_answer_comes_back() {
        let dir = std::env::temp_dir().join(format!("pai-typed-{}", std::process::id()));
        let path = dir.join("typed.sock");
        // The test's own user stands in for root, whoever runs it.
        std::fs::create_dir_all(&dir).unwrap();
        let me = std::os::unix::fs::MetadataExt::uid(&std::fs::metadata(&dir).unwrap());
        start_at(&path, me);
        #[cfg(target_os = "linux")]
        {
            let other = dir.join("other.sock");
            start_at(&other, me + 1);
            assert_eq!(
                ask(&other, r#"{"text":"do a happy wiggle"}"#),
                r#"{"accepted":false,"line":null,"why":"not_root"}"#,
                "another user's line"
            );
        }
        let taker = std::thread::spawn(|| {
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(3) {
                if let Some(ask) = next() {
                    assert_eq!(ask.text, "do a happy wiggle");
                    ask.answer(Outcome::taken(Some("voice-typed-1".into()), 7));
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("never handed over");
        });
        let answer = ask(&path, r#"{"text":"do a happy wiggle"}"#);
        taker.join().unwrap();
        // One judged a stop while it waited is taken with no request, and leaves the queue. In
        // this test, not one of its own: the queue is the process's.
        let (told, outcome) = mpsc::channel();
        put_back(Ask {
            text: "stop".into(),
            line: Some("voice-typed-2".into()),
            asked: Instant::now(),
            told,
        });
        settled("voice-line-9");
        assert!(outcome.try_recv().is_err(), "another line's stop");
        settled("voice-typed-2");
        assert_eq!(
            serde_json::to_string(&outcome.try_recv().unwrap()).unwrap(),
            r#"{"accepted":true,"line":"voice-typed-2"}"#
        );
        assert!(next().is_none());
        // One that waited too long is refused, however free the lamp is now.
        let (told, outcome) = mpsc::channel();
        put_back(Ask {
            text: "hi".into(),
            line: None,
            asked: Instant::now() - WAIT_FREE - Duration::from_millis(1),
            told,
        });
        assert!(next().is_none());
        assert_eq!(outcome.try_recv().unwrap(), Outcome::refused("busy"));
        assert_eq!(
            answer,
            r#"{"accepted":true,"line":"voice-typed-1","request":7}"#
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
}
