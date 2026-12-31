//! What a program did, and why, handed to `pai-memory` a row at a time (`memory/record`, contract
//! 0.124): what `pai-mind`, `pai-thought` and `pai-act` each say of a step, an answer or an act, by
//! its id. Memory alone keeps them, for a day, and lets them all go at a forget.
//!
//! Nothing waits for it: a row goes to a thread of its own by a bounded queue, and one that finds the
//! queue full, or that memory doesn't take, is let go and counted in the journal.
use pai_bus::{Bus, service::Client};
use pai_msgs::memory_record::{self, Part, Row, Withheld};
use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The most rows waiting to be handed over.
const QUEUE: usize = 256;
/// How long memory has to take one.
const TAKES: Duration = Duration::from_secs(2);
/// Rows lost are said in the journal at most this often.
const SAYS: Duration = Duration::from_secs(60);

/// `text` as a [`Part`], and what a row's words have in its place.
pub fn part(text: &str) -> (Part, Value) {
    let digest = Sha256::digest(text.as_bytes());
    let is: String = digest[..8].iter().map(|b| format!("{b:02x}")).collect();
    let named = json!({"part": is});
    let text = text.to_owned();
    (Part { is, text }, named)
}

/// `world` as a row has it, with each thing that happened as a [`Part`]: a thought is told the last few dozen of them,
/// nearly all told to the one before it too, and written out each time they were most of the day's room (#13006, 28 Dec).
///
/// Not what the other reader made of a line, and not what the lamp was to say and nobody heard: no record has either
/// (contracts 0.540, 0.589). Whoever takes a line's words out for care has taken all of them then.
pub fn world(mut world: Value) -> (Value, Vec<Part>) {
    if let Some(happened) = world.get_mut("happened").and_then(Value::as_object_mut) {
        happened.remove("unheard");
    }
    // The same words once more, as they were heard and said, also those of a care turn and what is withheld, which are taken out of `happened` alone; and
    // that such a turn is on (contracts 0.590, 0.604).
    if let Some(signals) = world.get_mut("signals").and_then(Value::as_object_mut) {
        signals.remove("steps");
        if let Some(now) = signals.get_mut("now").and_then(Value::as_object_mut) {
            for said in ["saying", "words", "care"] {
                now.remove(said);
            }
        }
    }
    let entries = (world.pointer_mut("/happened/entries")).and_then(Value::as_array_mut);
    let parts = entries.into_iter().flatten().map(|entry| {
        if let Some(heard) = entry.get_mut("heard").and_then(Value::as_object_mut) {
            heard.remove("other_reading");
            heard.remove("first_words");
        }
        let (once, named) = part(&entry.to_string());
        *entry = named;
        once
    });
    let parts = parts.collect();
    (world, parts)
}

/// One program's hand on the record. Clones hand to the same thread.
#[derive(Clone)]
pub struct DayRecord {
    to: SyncSender<Row>,
    lost: Arc<AtomicU64>,
}

/// One thing's rows: a step, an answer or an act, by its id.
#[derive(Clone)]
pub struct About {
    record: DayRecord,
    id: String,
    began_us: u64,
    forgot_us: Option<u64>,
    withheld: Option<Withheld>,
}

impl DayRecord {
    /// A hand on `bus`, on the host's clock, for the program `source`. `log` is given a line when
    /// rows are lost: how many, never a word of them.
    pub fn open(bus: &Bus, source: &'static str, log: fn(&str)) -> io::Result<Self> {
        let (to, rows) = sync_channel(QUEUE);
        let lost = Arc::new(AtomicU64::new(0));
        let (bus, counted) = (bus.clone(), lost.clone());
        std::thread::Builder::new()
            .name("day-record".to_owned())
            .spawn(move || hand(&bus, source, &rows, &counted, log))?;
        Ok(Self { to, lost })
    }

    /// A hand whose rows go to `Receiver`, for a recorded hour played through a program with no bus and no memory.
    pub fn handing() -> (Self, Receiver<Row>) {
        let (to, rows) = sync_channel(QUEUE * 16);
        let lost = Arc::default();
        (Self { to, lost }, rows)
    }

    /// A hand whose rows go to the test, as they would to memory.
    #[cfg(any(test, feature = "test-seam"))]
    pub fn for_test() -> (Self, Receiver<Row>) {
        let (to, rows) = sync_channel(QUEUE);
        let lost = Arc::default();
        (Self { to, lost }, rows)
    }

    /// The rows of the thing `id`, which begins now.
    pub fn about(&self, id: &str) -> About {
        About {
            record: self.clone(),
            id: id.to_owned(),
            began_us: crate::monotonic_us(),
            forgot_us: None,
            withheld: None,
        }
    }
}

impl About {
    /// It is told from what knows of no forget after `forgot_us` ([`Row::forgot_us`]): the oldest of
    /// all it is told from counts.
    pub fn knows(&mut self, forgot_us: u64) {
        self.forgot_us = Some(self.forgot_us.map_or(forgot_us, |had| had.min(forgot_us)));
    }

    /// No words of it are handed over from here on: they are a care turn's or from before a forget,
    /// or it was told of such words and may say them again.
    pub fn withhold(&mut self, why: Withheld) {
        self.withheld = Some(why);
    }

    /// Hands over a row at `at_us`, on the lamp's one clock. `facts` are ids, times and codes,
    /// always kept; `words` are all else, with the `parts` they name.
    pub fn row(&self, what: &str, at_us: u64, facts: Value, words: Value, parts: Vec<Part>) {
        let out = self.withheld.is_some();
        let row = Row {
            id: self.id.clone(),
            what: what.to_owned(),
            at_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| since.as_millis() as u64),
            at_us,
            began_us: self.began_us,
            forgot_us: self.forgot_us,
            withheld: self.withheld,
            facts: fields(facts),
            words: if out { Map::new() } else { fields(words) },
            parts: if out { Vec::new() } else { parts },
        };
        if self.record.to.try_send(row).is_err() {
            self.record.lost.fetch_add(1, Ordering::SeqCst);
        }
    }
}

fn fields(value: Value) -> Map<String, Value> {
    match value {
        Value::Object(fields) => fields,
        _ => Map::new(),
    }
}

fn hand(bus: &Bus, source: &str, rows: &Receiver<Row>, lost: &AtomicU64, log: fn(&str)) {
    let mut client = None::<Client>;
    let (mut told, mut said) = (0, None::<Instant>);
    for (n, row) in rows.iter().enumerate() {
        let taken = hand_over(bus, source, &mut client, n, &row);
        if taken.is_err() {
            // In doubt after a failure: a new one for the next row.
            client = None;
            lost.fetch_add(1, Ordering::SeqCst);
        }
        let now = lost.load(Ordering::SeqCst);
        if now != told && said.is_none_or(|at| at.elapsed() >= SAYS) {
            (told, said) = (now, Some(Instant::now()));
            let why = taken
                .err()
                .map_or(String::new(), |error| format!(": {error}"));
            log(&format!(
                "the day's record: {now} rows lost since the start{why}"
            ));
        }
    }
}

fn hand_over(
    bus: &Bus,
    source: &str,
    client: &mut Option<Client>,
    n: usize,
    row: &Row,
) -> io::Result<()> {
    if client.is_none() {
        *client = Some(crate::private_call::client(
            bus,
            memory_record::SERVICE,
            memory_record::TYPE,
            source,
            memory_record::SERVER,
        )?);
    }
    let Some(client) = client else { return Ok(()) };
    let bytes = serde_json::to_vec(row)?;
    let call = format!("r{}-{n}", std::process::id());
    client
        .call_attached(&call, &json!({}), Some(&bytes), 0, TAKES)
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What happened is named in its place, in its order, and each is there whole; all else of the world stays as it is.
    #[test]
    fn what_happened_is_said_once_and_named_where_it_stood() {
        let heard = json!({"id": "h-1", "heard": {"words": "is it late?"}});
        let said = json!({"id": "h-2", "said": {"text": "Not yet."}});
        let told = |entries: Value| json!({"people_in_view": 1, "happened": {"forgot_us": 4, "entries": entries}});
        let (first, parts) = world(told(json!([heard, said])));
        let named: Vec<Value> = parts.iter().map(|one| json!({"part": one.is})).collect();
        assert_eq!(first, told(json!(named)));
        let whole: Vec<Value> = (parts.iter())
            .map(|one| serde_json::from_str(&one.text).unwrap())
            .collect();
        assert_eq!(whole, [heard, said.clone()]);
        // The next one told of the same thing names the same.
        assert_eq!(world(told(json!([said]))).1[0].is, parts[1].is);
        for bare in [Value::Null, json!({"people_in_view": 1})] {
            assert_eq!(world(bare.clone()), (bare, Vec::new()));
        }
    }

    /// What the other reader made of a line can say what its own words no longer say, of care too: no row has it. Nor what the lamp
    /// was to say and nobody heard.
    #[test]
    fn no_row_has_a_lines_other_readings_or_what_nobody_heard() {
        let line = json!({"heard": {"care": true, "other_reading": {"language": "en", "words": "a secret"},
            "first_words": "a secret"}});
        let written = json!({"said": {"text": "a secret"}});
        let list = json!({"n": 2, "entries": [line], "unheard": [written]});
        let (row, parts) = world(json!({"happened": list}));
        assert_eq!(parts[0].text, r#"{"heard":{"care":true}}"#);
        assert_eq!(row["happened"]["unheard"], Value::Null);
        assert!(!format!("{row}{parts:?}").contains("secret"));
    }

    /// What was just heard and said stands in the world a second time, word for word, for the programs that go by each step. No row has it.
    #[test]
    fn no_row_has_what_was_just_heard_and_said_a_second_time() {
        let now = json!({"saying": [{"words": "a secret"}], "words": [{"words": "a secret"}], "care": {"line": "a secret"}, "paused": false});
        let signals =
            json!({"steps": {"lines": [{"words": "a secret"}]}, "now": now, "camera": true});
        let (row, _) = world(json!({"signals": signals}));
        assert_eq!(
            row,
            json!({"signals": {"now": {"paused": false}, "camera": true}})
        );
    }

    /// A care turn's words never leave the program: its rows have ids and times only, from the
    /// moment it is known, and what was said before that keeps its words.
    #[test]
    fn a_care_turns_words_are_not_handed_over() {
        let (to, rows) = sync_channel(1);
        let record = DayRecord {
            to,
            lost: Arc::default(),
        };
        let mut about = record.about("d-1");
        let (text, named) = part("you are a lamp");
        assert_eq!(named["part"], text.is.as_str());
        let say = |about: &About| {
            let words = json!({"messages": [named.clone(), "hello"]});
            about.row("asked", 7, json!({"round": 1}), words, vec![text.clone()]);
        };
        say(&about);
        let row = rows.try_recv().unwrap();
        assert_eq!((row.check(), row.parts.len()), (Ok(()), 1));
        assert_eq!(row.words["messages"][1], "hello");
        about.withhold(Withheld::Care);
        say(&about);
        // The queue is full: the next is let go and counted, and nobody waited.
        say(&about);
        assert_eq!(record.lost.load(Ordering::SeqCst), 1);
        let row = rows.try_recv().unwrap();
        assert_eq!((row.check(), row.withheld), (Ok(()), Some(Withheld::Care)));
        assert!(row.words.is_empty() && row.parts.is_empty());
        assert_eq!((row.facts["round"].as_u64(), row.at_us), (Some(1), 7));
        assert_eq!(row.forgot_us, None);
        // The oldest of all it is told from counts.
        for (told, knows) in [(9, 9), (4, 4), (6, 4)] {
            about.knows(told);
            say(&about);
            assert_eq!(rows.try_recv().unwrap().forgot_us, Some(knows));
        }
    }
}
