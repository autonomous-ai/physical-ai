//! What a step asks to know of the world: `- search: words`. It is a read, so this program asks
//! `pai-search` itself, never `pai-act`, on a thread of its own, one after the other. No step waits
//! for one: the answer is something that happened ([`crate::stream::Fresh::found`]), told with the
//! words it belongs to. When nothing came that is told too, with why, so the stream doesn't ask
//! again blindly.
//!
//! A search's words leave the house. A step whose words may be kept nowhere (contract 0.124's
//! `withheld`) sends none: what a person said in need, or asked to be forgotten, may be in them. The
//! words are never journaled, only that it looked and whether anything came.
use pai_bus::Bus;
use pai_bus::service::{Client, Server};
use pai_mind::search;
use pai_msgs::thought_found::{self, GONE};
use pai_msgs::{ActionKind, ThoughtStep};
use serde_json::{Value, json};
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// One thing a step asks to know.
#[derive(Clone, PartialEq, Eq)]
pub struct Ask {
    /// `<step>-<n>`, as an act's.
    pub id: String,
    pub words: String,
    /// The line said to the lamp that it goes with. The talk may look something up for that one too.
    pub line: Option<String>,
    /// Whether the step's words may be kept nowhere.
    pub withheld: bool,
}

/// Never its words.
impl std::fmt::Debug for Ask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Ask({})", self.id)
    }
}

/// What a published step asks to know, in the record's order.
pub fn asked(step: &ThoughtStep) -> Vec<Ask> {
    (step.actions.iter().enumerate())
        .filter(|(_, action)| action.kind == ActionKind::Search)
        .map(|(n, action)| Ask {
            id: format!("{}-{n}", step.id),
            words: action.what.clone(),
            line: action.answers.clone(),
            withheld: step.withheld.is_some(),
        })
        .collect()
}

/// Why nothing came, as the stream is told it.
pub mod why {
    pub const NOTHING: &str = "nothing found";
    pub const LATE: &str = "no answer in time";
    pub const AWAY: &str = "it can't be asked now";
    /// Its one place was taken.
    pub const BUSY: &str = "something else was being looked up";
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
        // One that never left the lamp was wished for, not looked up.
        let did = match self.came {
            Err(why::STAYS | why::MANY | why::BUSY | why::AWAY) => "wanted to look up",
            _ => "looked up",
        };
        let looked = format!("you {did} \"{}\" on the web", flat(&self.ask.words));
        match &self.came {
            Err(why) => format!("{looked}: {why}"),
            Ok(lines) => format!("{looked}. {}", lines.join(". ")),
        }
    }

    /// For the journal: how many things came, or why none did.
    pub fn journal(&self) -> String {
        let looked = "looked something up on the web";
        match &self.came {
            Ok(lines) => format!("{looked}: {} found", lines.len()),
            Err(why) => format!("{looked}: {why}"),
        }
    }
}

/// On one line, with no quote mark of its own.
fn flat(words: &str) -> String {
    words.replace('"', "'").replace(['\n', '\r'], " ")
}

/// The pages of a look-up the thinking is told, and how much of each: they stand in its history for the rest
/// of the day, where the talk's go with one answer. `pai-search` has more of both.
const PAGES: usize = 3;
const PAGE_CHARS: usize = 500;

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
    let part = |result: &Value, name: &str| {
        let words = result[name].as_str().unwrap_or_default();
        flat(&words.chars().take(PAGE_CHARS).collect::<String>())
    };
    Ok((results.iter().take(PAGES))
        .map(|result| {
            let url = part(result, "url");
            let site = url.split('/').nth(2).unwrap_or(&url).to_owned();
            let of = match part(result, "date") {
                date if date == search::NO_DATE => format!("{site}, its date isn't known"),
                date => format!("{site}, {date}"),
            };
            format!(
                "A web page ({of}) says: \"{}: {}\"",
                part(result, "title"),
                part(result, "text")
            )
        })
        .collect())
}

/// Asks `pai-search`: the client is opened at the first ask, and again after one failed.
fn asked_of(
    bus: &Bus,
    source: &str,
    client: &mut Option<Client>,
    id: &str,
    body: &Value,
) -> io::Result<Value> {
    let mut asking = match client.take() {
        Some(client) => client,
        None => Client::new_private_from(
            bus,
            search::SERVICE,
            search::TYPE,
            source,
            &[search::SERVER],
        )?,
    };
    let reply = asking.call(id, body, search::WITHIN)?;
    *client = Some(asking);
    Ok(reply)
}

/// Why a call gave no answer.
fn failed(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::TimedOut => why::LATE,
        _ => why::AWAY,
    }
}

/// How long the answering thread sleeps when nobody asks. An ask wakes it at once.
const SERVE_WAIT: Duration = Duration::from_secs(1);

/// The pages of what was found in this conversation, by the look-up's id, for the voice to tell
/// ([`thought_found`]): the thinking says that it wants to tell them, and one program words what the web
/// said, its own finds and these. A forget empties it.
#[derive(Clone, Default)]
pub struct Shelf(Arc<Mutex<Vec<(String, Instant, Value)>>>);

impl Shelf {
    fn put(&self, ask: &Ask, results: Value) {
        if let Ok(mut kept) = self.0.lock() {
            let told = json!({"query": ask.words, "results": results});
            kept.push((ask.id.clone(), Instant::now(), told));
        }
    }

    fn clear(&self) {
        if let Ok(mut kept) = self.0.lock() {
            kept.clear();
        }
    }

    /// The answer to one ask, with how long ago it was found: a talk may wait until somebody turns to it.
    pub fn answer(&self, body: &Value) -> Result<Value, String> {
        let id = body["id"].as_str().unwrap_or_default();
        let kept = self.0.lock().map_err(|_| GONE.to_owned())?;
        let (_, came, found) = (kept.iter().find(|(of, ..)| of == id)).ok_or(GONE)?;
        let mut found = found.clone();
        found["found_s_ago"] = json!(came.elapsed().as_secs());
        Ok(found)
    }

    /// Answers `pai-mind` on a thread of its own, until the bus goes.
    pub fn serve(self, bus: &Bus, source: &str) -> io::Result<()> {
        let mut server = Server::bind_private(
            bus,
            thought_found::SERVICE,
            thought_found::TYPE,
            source,
            thought_found::CALLERS,
        )?;
        std::thread::Builder::new()
            .name("found".into())
            .spawn(move || {
                loop {
                    match server.recv(SERVE_WAIT) {
                        Ok(Some(request)) => {
                            let said = self.answer(&request.body);
                            let _ = server.reply(request, said);
                        }
                        Ok(None) => {}
                        Err(error) => {
                            eprintln!(
                                "pai-thought: {}: the bus gave an error ({error}); no pages are given until this program starts again",
                                thought_found::SERVICE
                            );
                            return;
                        }
                    }
                }
            })?;
        Ok(())
    }
}

/// The asking side, held by the step loop.
pub struct Lookups {
    want: SyncSender<(u64, Ask)>,
    came: Receiver<(u64, Ask, Came, Value)>,
    /// The pages of those that found some.
    pub shelf: Shelf,
    /// Those never asked, and why: told as the others are.
    unasked: Vec<(Ask, &'static str)>,
    /// How often something was forgotten: what was asked before is asked no more, and its answer is
    /// let go.
    since: Arc<AtomicU64>,
}

impl Lookups {
    /// Asks on a thread of its own, on `bus`, as `source`.
    pub fn start(bus: Bus, source: &'static str) -> Self {
        let mut client = None;
        Self::start_whole(move |ask| {
            let query = search::query_of(&json!({"query": ask.words})).map(|query| query.words);
            let query = query.unwrap_or_default();
            match asked_of(&bus, source, &mut client, &ask.id, &search::ask_of(&query)) {
                Ok(reply) => (pages(&reply), search::told(&reply)["results"].take()),
                Err(error) => (Err(failed(&error)), Value::Null),
            }
        })
    }

    /// [`Self::start`] with the asking given: a test stands in for the services.
    pub fn start_with(mut one: impl FnMut(&Ask) -> Came + Send + 'static) -> Self {
        Self::start_whole(move |ask| (one(ask), Value::Null))
    }

    /// `one` gives what the thinking is told, and the pages as the voice is.
    fn start_whole(mut one: impl FnMut(&Ask) -> (Came, Value) + Send + 'static) -> Self {
        // One step's worth waits at most; past it the stream is told so.
        let (want, wanted) = mpsc::sync_channel::<(u64, Ask)>(ThoughtStep::ACTIONS_MOST);
        let (give, came) = mpsc::channel();
        let since = Arc::new(AtomicU64::new(0));
        let now = Arc::clone(&since);
        // A thread that never started takes nothing: each ask is told as not asked.
        let _ = std::thread::Builder::new()
            .name("lookup".into())
            .spawn(move || {
                while let Ok((since, ask)) = wanted.recv() {
                    // Forgotten while it waited: its words stay here.
                    if since != now.load(Ordering::Acquire) {
                        continue;
                    }
                    let (came, results) = one(&ask);
                    if give.send((since, ask, came, results)).is_err() {
                        return;
                    }
                }
            });
        Self {
            want,
            came,
            shelf: Shelf::default(),
            unasked: Vec::new(),
            since,
        }
    }

    /// Asks for `ask`, without waiting.
    pub fn ask(&mut self, ask: Ask) {
        if ask.withheld {
            self.unasked.push((ask, why::STAYS));
            return;
        }
        match self
            .want
            .try_send((self.since.load(Ordering::Acquire), ask))
        {
            Ok(()) => {}
            Err(TrySendError::Full((_, ask))) => self.unasked.push((ask, why::MANY)),
            Err(TrySendError::Disconnected((_, ask))) => self.unasked.push((ask, why::AWAY)),
        }
    }

    /// Keep completed, unrelated pages by id. A result still on the way
    /// has no checkable text yet and cannot cross this revision.
    pub fn forget_about(&mut self, change: &pai_msgs::thought_forget::ForgetChange) -> Vec<String> {
        self.since.fetch_add(1, Ordering::AcqRel);
        self.unasked.retain(|(ask, _)| !change.matches(&ask.words));
        let mut lost = Vec::new();
        if let Ok(mut kept) = self.shelf.0.lock() {
            kept.retain(|(id, _, result)| {
                let content = result["results"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_object)
                    .flat_map(|fields| fields.values())
                    .filter_map(Value::as_str);
                let words = result["query"]
                    .as_str()
                    .into_iter()
                    .chain(content)
                    .collect::<Vec<_>>()
                    .join(" ");
                if change.matches(&words) {
                    lost.push(id.clone());
                    false
                } else {
                    true
                }
            });
        }
        lost
    }

    /// Something was forgotten, or the conversation that asked is gone: what still waits is never
    /// asked, and no answer to what was asked before is told.
    pub fn forget(&mut self) {
        self.since.fetch_add(1, Ordering::AcqRel);
        self.unasked.clear();
        self.shelf.clear();
    }

    /// What came since the last look, at `now_us`.
    pub fn taken(&mut self, now_us: u64) -> Vec<Found> {
        let found = |ask, came| Found {
            at_us: now_us,
            ask,
            came,
        };
        let now = self.since.load(Ordering::Acquire);
        let mut all: Vec<Found> = (self.unasked.drain(..))
            .map(|(ask, why)| found(ask, Err(why)))
            .collect();
        loop {
            match self.came.try_recv() {
                Ok((since, ask, came, results)) if since == now => {
                    if came.is_ok() {
                        self.shelf.put(&ask, results);
                    }
                    all.push(found(ask, came));
                }
                Ok(_) => {}
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return all,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(words: &str) -> Ask {
        Ask {
            id: "1-0".into(),
            words: words.into(),
            line: None,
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
            {"title": "Kingfisher", "url": "https://birds.example/king/1", "text": "Blue,\nsaid \"loud\".",
             "date": "2026-11-20"},
            {"title": "Two", "url": "https://other.example", "text": "Small."},
        ]});
        let found = Found {
            at_us: 1,
            ask: ask("small blue \"bird\""),
            came: pages(&reply),
        };
        assert_eq!(
            found.told(),
            "you looked up \"small blue 'bird'\" on the web. A web page (birds.example, 2026-11-20) says: \
             \"Kingfisher: Blue, said 'loud'.\". A web page (other.example, its date isn't known) says: \"Two: Small.\""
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
            ask: ask("comets"),
            came: Err(why::LATE),
        };
        assert_eq!(
            found.told(),
            "you looked up \"comets\" on the web: no answer in time"
        );
        // What was never asked isn't told as looked up.
        let found = Found {
            came: Err(why::STAYS),
            ..found
        };
        assert_eq!(
            found.told(),
            "you wanted to look up \"comets\" on the web: not asked: what was said here stays here"
        );
    }

    #[test]
    fn a_forgotten_result_takes_its_page_but_not_the_next_look_up() {
        let mut lookups = Lookups::start_with(|_| Ok(vec![]));
        for (id, words, text) in [
            ("a", "tea", "a green cup"),
            ("b", "cups", "blue"),
            ("c", "rice", "a bowl"),
        ] {
            lookups.shelf.put(
                &Ask {
                    id: id.into(),
                    ..ask(words)
                },
                json!([{"text":text}]),
            );
        }
        let change = pai_msgs::thought_forget::ForgetChange {
            before: "a".into(),
            after: "b".into(),
            about: vec![vec!["cup".into()]],
        };
        assert_eq!(lookups.forget_about(&change), ["a", "b"]);
        assert!(lookups.shelf.answer(&json!({"id":"a"})).is_err());
        assert!(lookups.shelf.answer(&json!({"id":"b"})).is_err());
        assert_eq!(
            lookups.shelf.answer(&json!({"id":"c"})).unwrap()["query"],
            "rice"
        );
    }

    /// The voice is given a look-up's pages by its id, as it is told its own finds, until a forget.
    #[test]
    fn a_finds_pages_are_given_by_its_id_until_a_forget() {
        let reply = json!({"results": [
            {"title": "Gold", "url": "https://gold.example/now", "text": "3,645 dollars.", "date": "2026-12-26"},
        ]});
        let told = search::told(&reply)["results"].clone();
        let mut lookups =
            Lookups::start_whole(move |_| (pages(&reply), search::told(&reply)["results"].take()));
        lookups.ask(ask("gold price"));
        assert!(next(&mut lookups)[0].came.is_ok());
        let asked = json!({"id": "1-0"});
        let given = lookups.shelf.answer(&asked).unwrap();
        assert_eq!(given["query"], "gold price");
        assert_eq!(given["results"], told);
        assert!(given["found_s_ago"].as_u64().is_some_and(|ago| ago < 20));
        for none in [json!({"id": "1-1"}), json!({})] {
            assert_eq!(lookups.shelf.answer(&none), Err(GONE.to_owned()), "{none}");
        }
        // Neither those there nor one still on its way when it was forgotten.
        lookups.ask(Ask {
            id: "2-0".into(),
            ..ask("silver price")
        });
        lookups.forget();
        lookups.ask(Ask {
            id: "3-0".into(),
            ..ask("tin price")
        });
        while lookups.shelf.answer(&json!({"id": "3-0"})).is_err() {
            assert!(!next(&mut lookups).is_empty());
        }
        for gone in ["1-0", "2-0"] {
            let asked = json!({"id": gone});
            assert_eq!(lookups.shelf.answer(&asked), Err(GONE.to_owned()));
        }
    }

    /// The words of a step that may be kept nowhere never reach the asking side, and the stream is
    /// told so.
    #[test]
    fn a_withheld_steps_search_is_never_asked() {
        let mut lookups = Lookups::start_with(|ask| {
            assert!(!ask.withheld, "it left the house");
            Ok(vec!["found".into()])
        });
        lookups.ask(Ask {
            withheld: true,
            ..ask("x")
        });
        assert_eq!(next(&mut lookups)[0].came, Err(why::STAYS));
        lookups.ask(ask("y"));
        assert_eq!(next(&mut lookups)[0].came, Ok(vec!["found".into()]));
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
            lookups.ask(ask("old"));
        }
        assert!(began.elapsed() < Duration::from_secs(1));
        assert_eq!(next(&mut lookups)[0].came, Err(why::MANY));
        lookups.forget();
        // Every old one is answered, then a new one.
        drop(go);
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            lookups.ask(ask("new"));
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

    /// Reviewer 1's: what waits at a forget never leaves the house.
    #[test]
    fn what_waits_at_a_forget_is_never_asked() {
        let (go, gate) = mpsc::channel::<()>();
        let (began, first) = mpsc::channel::<String>();
        let mut lookups = Lookups::start_with(move |ask| {
            began.send(ask.words.clone()).unwrap();
            let _ = gate.recv();
            Err(why::NOTHING)
        });
        for words in ["one", "two", "three"] {
            lookups.ask(ask(words));
        }
        let within = Duration::from_secs(10);
        assert_eq!(first.recv_timeout(within).unwrap(), "one");
        lookups.forget();
        lookups.ask(ask("after"));
        drop(go);
        assert_eq!(first.recv_timeout(within).unwrap(), "after");
        assert_eq!(next(&mut lookups)[0].ask.words, "after");
    }
}
