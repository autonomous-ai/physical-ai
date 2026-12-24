//! What a step asks to know: the web (`- search: words`) or its own memory (`- recall: words`). One
//! way for both, as both are reads: this program asks the service that has the answer, never
//! `pai-act`, on a thread of its own, one after the other. No step waits for one: the answer is
//! something that happened ([`crate::stream::Fresh::found`]), told with the words it belongs to. When
//! nothing came that is told too, with why, so the stream doesn't ask again blindly.
//!
//! A search's words leave the house. A step whose words may be kept nowhere (contract 0.124's
//! `withheld`) sends none: what a person said in need, or asked to be forgotten, may be in them. The
//! words are never journaled, only that it looked and whether anything came.
use pai_bus::Bus;
use pai_bus::service::{Client, Writer};
use pai_local_time::LocalTime;
use pai_mind::{bus_door, search};
use pai_msgs::{ActionKind, ThoughtStep};
use serde_json::{Value, json};
use std::io;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::time::Duration;

const RECALL: &str = "memory/recall";
const RECALL_TYPE: &str = "pai_msgs/Recall";

/// Where a step asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    Web,
    Memory,
}

/// One thing a step asks to know.
#[derive(Clone, PartialEq, Eq)]
pub struct Ask {
    /// `<step>-<n>`, as an act's.
    pub id: String,
    pub of: Where,
    pub words: String,
    /// Whether the step's words may be kept nowhere.
    pub withheld: bool,
}

/// Never its words.
impl std::fmt::Debug for Ask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Ask({}, {:?})", self.id, self.of)
    }
}

/// What a published step asks to know, in the record's order.
pub fn asked(step: &ThoughtStep) -> Vec<Ask> {
    (step.actions.iter().enumerate())
        .filter_map(|(n, action)| {
            let of = match action.kind {
                ActionKind::Search => Where::Web,
                ActionKind::Recall => Where::Memory,
                _ => return None,
            };
            Some(Ask {
                id: format!("{}-{n}", step.id),
                of,
                words: action.what.clone(),
                withheld: step.withheld.is_some(),
            })
        })
        .collect()
}

/// Why nothing came, as the stream is told it.
pub mod why {
    pub const NOTHING: &str = "nothing found";
    pub const LATE: &str = "no answer in time";
    pub const AWAY: &str = "it can't be asked now";
    /// The talk's look-ups come first.
    pub const BUSY: &str = "your voice was looking something up";
    /// [`super::Ask::withheld`].
    pub const STAYS: &str = "not asked: what was said here stays here";
    pub const MANY: &str = "not asked: you are still looking other things up";
}

/// What came, one a line, or why nothing did.
pub type Came = Result<Vec<String>, &'static str>;

/// What came of an [`Ask`].
#[derive(Clone, PartialEq, Eq)]
pub struct Found {
    pub at_us: u64,
    pub ask: Ask,
    pub came: Came,
}

/// Never its words.
impl std::fmt::Debug for Found {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Found({:?}, {})", self.ask, self.journal())
    }
}

impl Found {
    /// As a moment tells it: what a web page says is told as a page's, never as somebody's words.
    pub fn told(&self) -> String {
        let words = flat(&self.ask.words);
        let looked = match self.ask.of {
            Where::Web => format!("you looked up \"{words}\" on the web"),
            Where::Memory => format!("you thought back to \"{words}\""),
        };
        match (&self.came, self.ask.of) {
            (Err(why), _) => format!("{looked}: {why}"),
            (Ok(lines), Where::Web) => format!("{looked}. {}", lines.join(". ")),
            (Ok(lines), Where::Memory) => format!("{looked} and remember: {}", lines.join("; ")),
        }
    }

    /// For the journal: how many things came, or why none did.
    pub fn journal(&self) -> String {
        let of = match self.ask.of {
            Where::Web => "looked something up on the web",
            Where::Memory => "thought back to something",
        };
        match &self.came {
            Ok(lines) => format!("{of}: {} found", lines.len()),
            Err(why) => format!("{of}: {why}"),
        }
    }
}

/// On one line, with no quote mark of its own.
fn flat(words: &str) -> String {
    words.replace('"', "'").replace(['\n', '\r'], " ")
}

/// `search/ask`'s answer: each page's words under its own address.
pub fn pages(reply: &Value) -> Came {
    if reply["why"] == "busy" {
        return Err(why::BUSY);
    }
    let told = search::told(reply);
    let Some(results) = told["results"].as_array() else {
        return Err(match told["why"].as_str() {
            Some(search::why::NOTHING_FOUND) => why::NOTHING,
            Some(search::why::LATE) => why::LATE,
            _ => why::AWAY,
        });
    };
    let part = |result: &Value, name: &str| flat(result[name].as_str().unwrap_or_default());
    Ok((results.iter())
        .map(|result| {
            let url = part(result, "url");
            let site = url.split('/').nth(2).unwrap_or(&url).to_owned();
            format!(
                "A web page ({site}) says: \"{}: {}\"",
                part(result, "title"),
                part(result, "text")
            )
        })
        .collect())
}

/// `memory/recall`'s answer, worded as the talk is told it.
pub fn memories(reply: &Value, now: Option<(&LocalTime, u64)>) -> Came {
    let lines: Vec<String> = (bus_door::recalled_lines(reply, now).iter())
        .map(|line| flat(line))
        .collect();
    if lines.is_empty() {
        return Err(why::NOTHING);
    }
    Ok(lines)
}

/// One service, its client opened at the first ask and again after one failed.
struct Service {
    name: &'static str,
    kind: &'static str,
    server: &'static [Writer],
    within: Duration,
    client: Option<Client>,
}

impl Service {
    fn call(&mut self, bus: &Bus, source: &str, id: &str, body: &Value) -> io::Result<Value> {
        let mut client = match self.client.take() {
            Some(client) => client,
            None => Client::new_private_from(bus, self.name, self.kind, source, self.server)?,
        };
        let reply = client.call(id, body, self.within)?;
        self.client = Some(client);
        Ok(reply)
    }
}

/// Why a call gave no answer.
fn failed(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::TimedOut => why::LATE,
        _ => why::AWAY,
    }
}

/// The asking side, held by the step loop.
pub struct Lookups {
    want: SyncSender<(u64, Ask)>,
    came: Receiver<(u64, Ask, Came)>,
    /// Those never asked, and why: told as the others are.
    unasked: Vec<(Ask, &'static str)>,
    /// How often something was forgotten: an answer to what was asked before is let go.
    since: u64,
}

impl Lookups {
    /// Asks on a thread of its own, on `bus`, as `source`.
    pub fn start(bus: Bus, source: &'static str) -> Self {
        let mut web = Service {
            name: search::SERVICE,
            kind: search::TYPE,
            server: &[search::SERVER],
            within: search::WITHIN,
            client: None,
        };
        let mut memory = Service {
            name: RECALL,
            kind: RECALL_TYPE,
            server: &[bus_door::MEMORY],
            within: bus_door::RECALL_LIMIT,
            client: None,
        };
        Self::start_with(move |ask| match ask.of {
            Where::Web => {
                let query = search::query_of(&json!({"query": ask.words})).unwrap_or_default();
                web.call(&bus, source, &ask.id, &search::ask_of(&query))
                    .map_err(|error| failed(&error))
                    .and_then(|reply| pages(&reply))
            }
            Where::Memory => {
                let reply = memory
                    .call(&bus, source, &ask.id, &bus_door::recall_ask(&ask.words))
                    .map_err(|error| failed(&error))?;
                let zone = LocalTime::zone("system").ok();
                memories(&reply, zone.as_ref().zip(pai_mind::clock::wall_ms()))
            }
        })
    }

    /// [`Self::start`] with the asking given: a test stands in for the services.
    pub fn start_with(mut one: impl FnMut(&Ask) -> Came + Send + 'static) -> Self {
        // One step's worth waits at most; past it the stream is told so.
        let (want, wanted) = mpsc::sync_channel::<(u64, Ask)>(ThoughtStep::ACTIONS_MOST);
        let (give, came) = mpsc::channel();
        // A thread that never started takes nothing: each ask is told as not asked.
        let _ = std::thread::Builder::new()
            .name("lookup".into())
            .spawn(move || {
                while let Ok((since, ask)) = wanted.recv() {
                    let answer = one(&ask);
                    if give.send((since, ask, answer)).is_err() {
                        return;
                    }
                }
            });
        Self {
            want,
            came,
            unasked: Vec::new(),
            since: 0,
        }
    }

    /// Asks for `ask`, without waiting.
    pub fn ask(&mut self, ask: Ask) {
        if ask.withheld && ask.of == Where::Web {
            self.unasked.push((ask, why::STAYS));
            return;
        }
        match self.want.try_send((self.since, ask)) {
            Ok(()) => {}
            Err(TrySendError::Full((_, ask))) => self.unasked.push((ask, why::MANY)),
            Err(TrySendError::Disconnected((_, ask))) => self.unasked.push((ask, why::AWAY)),
        }
    }

    /// Something was forgotten, or the conversation that asked is gone: no answer to what was asked
    /// before is told.
    pub fn forget(&mut self) {
        self.since += 1;
        self.unasked.clear();
    }

    /// What came since the last look, at `now_us`.
    pub fn taken(&mut self, now_us: u64) -> Vec<Found> {
        let found = |ask, came| Found {
            at_us: now_us,
            ask,
            came,
        };
        let mut all: Vec<Found> = (self.unasked.drain(..))
            .map(|(ask, why)| found(ask, Err(why)))
            .collect();
        loop {
            match self.came.try_recv() {
                Ok((since, ask, came)) if since == self.since => all.push(found(ask, came)),
                Ok(_) => {}
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return all,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn ask(of: Where, words: &str) -> Ask {
        Ask {
            id: "1-0".into(),
            of,
            words: words.into(),
            withheld: false,
        }
    }

    fn next(lookups: &mut Lookups) -> Vec<Found> {
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let found = lookups.taken(7);
            if !found.is_empty() || Instant::now() > until {
                return found;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_page_is_told_as_a_pages_words_with_what_was_looked_up() {
        let reply = json!({"results": [
            {"title": "Kingfisher", "url": "https://birds.example/king/1", "text": "Blue,\nsaid \"loud\"."},
            {"title": "Two", "url": "https://other.example", "text": "Small."},
        ]});
        let found = Found {
            at_us: 1,
            ask: ask(Where::Web, "small blue \"bird\""),
            came: pages(&reply),
        };
        assert_eq!(
            found.told(),
            "you looked up \"small blue 'bird'\" on the web. A web page (birds.example) says: \
             \"Kingfisher: Blue, said 'loud'.\". A web page (other.example) says: \"Two: Small.\""
        );
        // Neither the journal's line nor a print holds any of it.
        for shown in [found.journal(), format!("{found:?}")] {
            assert!(
                !shown.contains("bird") && !shown.contains("Blue"),
                "{shown}"
            );
        }
    }

    #[test]
    fn a_memory_is_told_with_what_was_thought_back_to() {
        let reply = json!({"entries": [{"kind": "kept", "text": "likes green tea"}]});
        let found = Found {
            at_us: 1,
            ask: ask(Where::Memory, "tea"),
            came: memories(&reply, None),
        };
        assert_eq!(
            found.told(),
            "you thought back to \"tea\" and remember: kept: likes green tea"
        );
        assert_eq!(memories(&json!({"entries": []}), None), Err(why::NOTHING));
    }

    #[test]
    fn no_answer_is_told_with_its_why() {
        for (reply, why) in [
            (json!({"results": []}), why::NOTHING),
            (json!({"why": "busy"}), why::BUSY),
            (json!({"why": "late"}), why::LATE),
            (json!({"why": "failed"}), why::AWAY),
        ] {
            assert_eq!(pages(&reply), Err(why), "{reply}");
        }
        let found = Found {
            at_us: 1,
            ask: ask(Where::Web, "comets"),
            came: Err(why::LATE),
        };
        assert_eq!(
            found.told(),
            "you looked up \"comets\" on the web: no answer in time"
        );
    }

    /// The words of a step that may be kept nowhere never reach the asking side of a search. Its own
    /// memory is in the house.
    #[test]
    fn a_withheld_steps_search_is_never_asked() {
        let mut lookups = Lookups::start_with(|ask| {
            assert_eq!(ask.of, Where::Memory, "it left the house");
            Ok(vec!["kept: x".into()])
        });
        let withheld = |of| Ask {
            withheld: true,
            ..ask(of, "x")
        };
        lookups.ask(withheld(Where::Web));
        assert_eq!(next(&mut lookups)[0].came, Err(why::STAYS));
        lookups.ask(withheld(Where::Memory));
        assert_eq!(next(&mut lookups)[0].came, Ok(vec!["kept: x".into()]));
    }

    /// The loop never waits, a full queue is said, and an answer to what was asked before a forget is
    /// never told.
    #[test]
    fn asking_never_waits_and_a_forget_lets_the_answers_go() {
        let (go, gate) = mpsc::channel::<()>();
        let mut lookups = Lookups::start_with(move |ask| {
            let _ = gate.recv();
            Ok(vec![ask.words.clone()])
        });
        let began = Instant::now();
        for _ in 0..ThoughtStep::ACTIONS_MOST + 2 {
            lookups.ask(ask(Where::Web, "old"));
        }
        assert!(began.elapsed() < Duration::from_secs(1));
        assert_eq!(next(&mut lookups)[0].came, Err(why::MANY));
        lookups.forget();
        // Every old one is answered, then a new one.
        drop(go);
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            lookups.ask(ask(Where::Web, "new"));
            let found = lookups.taken(9);
            assert!(
                !found
                    .iter()
                    .any(|found| found.came == Ok(vec!["old".into()]))
            );
            if found
                .iter()
                .any(|found| found.came == Ok(vec!["new".into()]))
            {
                break;
            }
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}
