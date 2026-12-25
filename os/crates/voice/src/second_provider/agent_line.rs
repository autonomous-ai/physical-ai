//! A line the voice's turn is for, and the id every program knows it by: the
//! mind hears it on `hearing/line`, and its talk names it
//! (`docs/brain-v3-contract.md`, `voice/say`). A note of the lamp's own is on
//! no `hearing/line`, as nobody said it: it goes to the mind by `mind/hear`,
//! private, under an id made here ([`Notes`]).
use super::overtaken::Overtook;
use pai_bus::{Bus, service::Client};
use pai_msgs::{CalledWhy, HearingTurn, MindHearRequest};
use std::{
    io,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// A line the person ended longer ago than this is not the one asked for.
const LINE_ENDED_WITHIN_US: u64 = 5_000_000;

/// A line for the mind, the voice's own number for it, and what called it.
pub struct AgentLine {
    pub request: u64,
    /// None for a sound that cut the answer `cut` names and brought no words.
    pub words: String,
    pub why: CalledWhy,
    /// The request whose answer was cut last, and how many of its characters
    /// were heard, spaces left out.
    pub cut: Option<(u64, u32)>,
    /// None of that answer was played, as this line came first.
    pub unheard: bool,
    /// The lines called before it and never asked ([`super::overtaken`]).
    pub earlier: Vec<Overtook>,
    /// A care turn ([`crate::care_line::Care::is_turn`]).
    pub care: bool,
}

fn named(request: u64, turn: Option<&HearingTurn>) -> Option<String> {
    crate::hearing::line_of(request).or_else(|| turn.map(|turn| turn.line.clone()))
}

/// The id `hearing/line` has for the voice's line `request`; none for one
/// that was never on it.
pub(crate) fn line_heard(bus: &Bus, request: u64) -> Option<String> {
    named(
        request,
        turn_heard(bus, request, pai_bus::monotonic_us()).as_ref(),
    )
}

/// The voice's line `request` as `hearing/turn` keeps it, being said or only
/// just ended. Any other line's turn is not its own.
fn turn_heard(bus: &Bus, request: u64, now: u64) -> Option<HearingTurn> {
    let kept = bus.latest(HearingTurn::TOPIC).ok().flatten()?;
    let turn: HearingTurn = serde_json::from_value(kept.json().ok()?).ok()?;
    let newest = !kept.expired || now.saturating_sub(turn.since_us) <= LINE_ENDED_WITHIN_US;
    let ours = turn.request == Some(request);
    (ours && newest && turn.check().is_ok()).then_some(turn)
}

/// What the second reading of a person's line brought: its words, the person's alone, or none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadAgain {
    pub words: String,
    /// It was made to its end, and there were no words in the sound: never when none was made, or
    /// it failed or came late.
    pub none_heard: bool,
}

impl ReadAgain {
    /// Whether it brought words, which are the line's from here on.
    pub(crate) fn found(&self) -> bool {
        !self.words.trim().is_empty()
    }
}

/// The lamp's own notes, handed to the mind one at a time.
#[derive(Clone, Default)]
pub(crate) struct Notes(Arc<Mutex<Option<Client>>>);

impl Notes {
    /// Hands `line`'s words over, and gives the id its talk comes under.
    /// Blocks for as long as the mind takes to have it: a moment.
    pub(crate) fn give(&self, bus: &Bus, line: &AgentLine) -> io::Result<String> {
        self.ask(
            bus,
            MindHearRequest {
                line: own_id(),
                words: line.words.trim().to_owned(),
                care: line.care,
                again: false,
                none_heard: false,
            },
        )
    }

    /// Tells the mind that the second reading of the heard `line` is over,
    /// as `read` has it. Blocks as [`Self::give`] does.
    pub(crate) fn read_again(
        &self,
        bus: &Bus,
        line: String,
        read: ReadAgain,
        care: bool,
    ) -> io::Result<()> {
        let words = read.words.trim().to_owned();
        self.ask(
            bus,
            MindHearRequest {
                line,
                words,
                care,
                again: true,
                none_heard: read.none_heard,
            },
        )
        .map(drop)
    }

    fn ask(&self, bus: &Bus, note: MindHearRequest) -> io::Result<String> {
        const WITHIN: Duration = Duration::from_secs(1);
        note.check()
            .map_err(|error| io::Error::other(error.to_string()))?;
        let body = serde_json::to_value(&note)?;
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.is_none() {
            *kept = Some(mind(bus)?);
        }
        let taken = kept
            .as_mut()
            .map(|mind| mind.call(&note.line, &body, WITHIN));
        // One that failed may have lost its reply socket: made again next time.
        if !matches!(taken, Some(Ok(_))) {
            *kept = None;
        }
        taken.transpose()?;
        Ok(note.line)
    }
}

/// Replies only from the mind's own service, as the kernel names it.
#[cfg(all(target_os = "linux", not(test)))]
fn mind(bus: &Bus) -> io::Result<Client> {
    const MIND: &[pai_bus::service::Writer] =
        &[pai_bus::service::Writer::new("pai-mind.service", "pai")];
    let (name, stem) = (MindHearRequest::SERVICE, MindHearRequest::STEM);
    Client::new_private_from(bus, name, stem, crate::bus_out::SOURCE, MIND)
}

/// Off Linux, and in a test's one process, no kernel names the mind.
#[cfg(not(all(target_os = "linux", not(test))))]
fn mind(bus: &Bus) -> io::Result<Client> {
    let (name, stem) = (MindHearRequest::SERVICE, MindHearRequest::STEM);
    Client::new_private(bus, name, stem, crate::bus_out::SOURCE)
}

/// An id no other of this voice's has, for a restart too.
fn own_id() -> String {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    format!("voice-{ms:x}.{:x}-{made}", std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::service::Server;
    use serde_json::json;

    /// The mind gets a note's words and nothing else, under an id made here
    /// that its talk comes back by. With no mind there, none is made up.
    #[test]
    fn a_note_is_handed_to_the_mind_under_an_id_of_its_own() {
        let root = pai_ipc::eyes_who::test_root();
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let note = AgentLine {
            request: 7,
            words: " Tell them the poem is ready. ".into(),
            why: CalledWhy::Computer,
            cut: None,
            unheard: false,
            earlier: Vec::new(),
            care: false,
        };
        let notes = Notes::default();
        assert!(notes.give(&bus, &note).is_err());

        let (name, stem) = (MindHearRequest::SERVICE, MindHearRequest::STEM);
        let me = [pai_bus::service::Writer::same_user()];
        let mut mind = Server::bind_private(&bus, name, stem, "mind", &me).unwrap();
        let taking = std::thread::spawn(move || {
            let mut had = Vec::new();
            while had.len() < 2 {
                let asked = mind.recv(Duration::from_secs(5)).unwrap().expect("a note");
                had.push(asked.body.clone());
                mind.reply(asked, Ok(json!({"accepted": true}))).unwrap();
            }
            had
        });
        let ids = [(); 2].map(|()| notes.give(&bus, &note).unwrap());
        assert_ne!(ids[0], ids[1]);
        let had = taking.join().unwrap();
        for (id, had) in ids.iter().zip(had) {
            assert_eq!(
                had,
                json!({"line": id, "words": "Tell them the poem is ready."})
            );
        }
    }
}
