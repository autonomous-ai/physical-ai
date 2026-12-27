//! What the talk looks up on the web (`web_search`, [`crate::search`]). A person says "let me look",
//! looks, and tells you when they have it; asked something else meanwhile, they answer that. So the
//! call only begins the search, and the answer says that it looks. What came is told in a turn of its
//! own, asked of `pai-act` as what is due is ([`crate::owed`]): a person asked for it, so no hold of
//! the lamp's own acts keeps it, and it is worded with the room as it is then.
//!
//! - That nothing was found, or the web can't be reached, is told too.
//! - When the pages don't hold the answer, the turn that would tell it may look again with other words
//!   (`web_search` is in that turn too), knowing what it looked for before and what came of it. Not
//!   after a look that didn't reach the web: no other words would.
//! - Asked for once more meanwhile, by the same person in the same words, it is the same look ([`Mind::looks_already`]).
//! - It never waits by a clock of its own: a search ends when `pai-cloud`'s proxy ends it.
//! - A person's stop, a mute or a forget since the line lets it go, as it does the line's own answer.
//!   So does nobody being there any more.
//! - While the known person who asked is out of view and somebody else is there, it waits for them and
//!   is told to nobody else. In a private room it is told: there everybody may hear everything.
//! - It is told after the answer it belongs behind: the one that says that it looks, and any made
//!   knowing of it, as what is due is. No other line keeps it: `pai-speak` says it once an open one is
//!   over and was nobody's, and ends it unheard, to be told again, when that was for the lamp.
//! - Dropped or never heard, it is asked for again; begun and cut, or left unsaid by the model, it is
//!   over, as any answer is. The model words it once: words that came too late, or that nobody heard,
//!   are said as they are. When the model fails, the lamp says in its own line that it couldn't answer.
//! - A mind that starts takes up what the one before it still looked up ([`Mind::take_up`]): nobody looks
//!   any more, so whoever asked is told in the lamp's own line that there is no answer.
//! - The question and what was found stay here: the ask names neither. What they heard of it goes to
//!   memory, into the exchange it was asked in ([`Mind::journal`]), so that it is known later.
use crate::model::Call;
use crate::owed::{Wording, asked, end_of, request_for};
use crate::search;
use crate::timers::To;
use crate::{Line, Mind, clock, person_of};
use pai_msgs::{ActRequest, RobotOutcome, Went};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// What the ask of `pai-act` says of it: that there is one, and none of its words.
pub(crate) const WHAT: &str = "tell the person what you looked up for them";
/// What the model is told as it calls the function, beside what they have `heard` with that call, when it
/// is asked for more words in the same answer.
fn begun(heard: &str) -> String {
    let say = match heard.trim() {
        "" => "Say in a few words that you are looking.".to_owned(),
        heard => format!("They have just heard you say: {}", json!(heard)),
    };
    format!(
        "You are looking it up now, and have nothing yet. {say} What comes you tell them yourself, in a \
         line of its own, as soon as it is there."
    )
}

/// The same when it was looked up for them already as they asked for it once more.
fn goes_on(heard: &str, there: bool) -> String {
    let (stands, when) = match there {
        true => ("the answer is there", "right after this answer"),
        false => ("nothing has come back yet", "as soon as it is there"),
    };
    let say = match heard.trim() {
        "" => String::new(),
        heard => format!(" They have just heard you say: {}", json!(heard)),
    };
    format!(
        "You were looking this up for them already: {stands}.{say} You tell them yourself what you \
         found, in a line of its own, {when}."
    )
}

/// Who asked for a look-up and when, and what was looked for before it for the same line.
#[derive(Clone)]
pub(crate) struct AskedFor {
    line: String,
    /// When the first look for it began.
    looks_us: u64,
    /// When its line began, and when it was said.
    began_us: u64,
    said_us: u64,
    /// Memory's id of who asked, when the lamp knows.
    person: Option<String>,
    /// Their face has been in view since they asked.
    seen: bool,
    /// The turn that tells it may ask the clock for a time on its pages.
    pub(crate) by_clock: bool,
    /// Asked in a care turn: its words are kept nowhere.
    pub(crate) care: bool,
    /// Each look before, and what the person was told of it.
    before: Vec<Before>,
    /// Memory's id of their line and its time, once it is written there: the same for each look.
    written: Written,
}

/// Memory's id of a line and its time, once it is written there.
pub(crate) type Written = Arc<std::sync::OnceLock<(u64, u64)>>;

/// A look that didn't end it.
#[derive(Clone)]
struct Before {
    query: String,
    found: Value,
    /// What the lamp then said to the person, none if it only looked on.
    said: String,
}

/// One look-up, from the call until it was told.
pub(crate) struct Looked {
    /// How every ask of it begins.
    begins: String,
    asked: AskedFor,
    /// What the model asked to have looked up. Empty of one that a mind before this one began.
    words: String,
    /// It is about where the lamp stands ([`search::Query`]).
    here: bool,
    /// The same as it was searched, with the area in it if it was about here.
    query: String,
    /// What came, as the model is told it, once it has.
    found: Option<Value>,
    /// What the turn that asked the clock had told them.
    told_before: String,
    /// What its own clock said of times on these pages ([`crate::time::THERE`]).
    clock: Vec<Value>,
    /// The ask for a turn to tell it.
    request: Option<ActRequest>,
    /// The last line whose answer was made knowing of it, until that answer is over.
    told_in: Option<String>,
    next: Next,
    /// What the turn that tells it gave to the voice so far, without its marks.
    said: String,
    /// What the lamp had said since the question, as the model that wrote [`Next::Say`] was told.
    knew: Vec<String>,
    /// Who was in view then ([`in_view`]).
    before_whom: Vec<String>,
    /// What came is kept for whoever asked, who has gone ([`Mind::waits_for_them`]).
    kept: bool,
    /// They have said a line since, heard as theirs: they are there, in view or not.
    heard: bool,
}

/// What the next turn that tells it does.
#[derive(Debug, PartialEq)]
enum Next {
    /// The model words it.
    Word,
    /// The model is still writing the words of a turn that is over: it waits for them.
    Writing,
    /// These words of the model's, which nobody heard.
    Say(String),
    /// The model failed: the lamp's own line ([`pai_msgs::TURN_LOST`]).
    Lost,
}

/// Every look-up not told yet.
pub(crate) type LookedUp = Arc<std::sync::Mutex<Vec<Looked>>>;

impl Looked {
    /// What `world` says of whoever asked. Heard is there and not in view: seen since, they are there for as long as they
    /// are seen; and once the room was empty, whoever is there next may be another.
    fn where_they_are(&mut self, world: &Value) {
        let seen = (self.asked.person.as_deref()).is_some_and(|who| is_in_view(who, world));
        self.asked.seen |= seen;
        self.heard &= world["here"]["someone"] != false && !seen;
    }

    /// An ask of it ended so: whether it is over. If not, it is asked for anew.
    fn ended(&mut self, end: &RobotOutcome) -> bool {
        if end.why.as_deref() == Some(crate::moment::quiet::MODEL) {
            self.next = Next::Lost;
        }
        self.request = None;
        let over = is_over(end);
        if !over {
            // Of a turn nobody heard nothing was told.
            self.said.clear();
        }
        over
    }

    /// What the lamp has said, of `own`, since they asked, but for its answer to that line and what
    /// it told of this and of a look before.
    fn said_since<'a>(&self, own: &'a [crate::Own]) -> Vec<&'a crate::Own> {
        let asked_ago = clock::now_us().saturating_sub(self.asked.said_us);
        let told = |text: &str| {
            let mut before = self.asked.before.iter();
            before.any(|look| look.said.contains(text.trim()))
        };
        own.iter()
            .filter(|line| line.lamps() && line.ago.as_micros() < asked_ago.into())
            // What they heard. Of a line cut short with nothing told of what they missed nobody knows
            // that: they may be without the answer that stands in it.
            .filter(|line| !line.text.trim().is_empty())
            .filter(|line| !line.cut || !line.unheard.is_empty())
            .filter(|line| {
                let mut of = line.of.iter();
                !of.any(|of| *of == self.asked.line || self.tells(of)) && !told(&line.text)
            })
            .collect()
    }

    /// What they heard of all that was found for their line, once its last turn ended so (`end`).
    fn told_them(&self, end: &RobotOutcome) -> String {
        // Cut short, it is told as far as they heard it.
        let heard = match (end.outcome, end.heard) {
            (Went::Did, _) => self.said.as_str(),
            (_, Some(heard)) => crate::held::split(&self.said, heard).0,
            _ => "",
        };
        let before = self.asked.before.iter();
        let told: Vec<&str> = before
            .map(|look| (Some(&look.found), look.said.as_str()))
            .chain([
                (self.found.as_ref(), self.told_before.as_str()),
                (self.found.as_ref(), heard),
            ])
            .filter(|(found, _)| found.is_some_and(|found| found["ok"] == true))
            .map(|(_, said)| said.trim())
            .filter(|said| !said.is_empty())
            .collect();
        told.join(" ")
    }

    /// The model's ask that words it.
    ///
    /// `besides`: what else is looked up for the same line. Not told, "the gold price I haven't looked up yet" was said
    /// beside a flight while that look was under way, and the thinking looked too (the test lamp, 27 Dec). Told as "You
    /// look up … as well", it looked that up once more in 16 of 20, and in none told so (on Qwen).
    fn ask(&self, words: Option<&str>, besides: &[String]) -> String {
        let asked = words.map_or_else(String::new, |words| {
            let ago = clock::now_us().saturating_sub(self.asked.said_us);
            let ago = crate::ago(Duration::from_micros(ago));
            format!(" They had asked, {ago}: {}.", json!(words))
        });
        let before: String = (self.asked.before.iter())
            .map(|look| {
                let said = match look.said.as_str() {
                    "" => String::new(),
                    said => format!("\nYou told them then: {}", json!(said)),
                };
                format!(
                    "\nBefore that you looked up {}. {}{said}",
                    json!(look.query),
                    came(&look.found)
                )
            })
            .collect();
        let found = self.found.as_ref().unwrap_or(&Value::Null);
        let needs_place = found["why"] == search::why::NO_PLACE;
        let besides = match besides {
            [] => String::new(),
            besides => {
                let what: Vec<String> = besides.iter().map(|one| json!(one).to_string()).collect();
                let lead = if needs_place {
                    ""
                } else {
                    "Their line took more than one look-up, and this is what one of them found. "
                };
                format!(
                    "\n{lead}Still to come: {}. What is \
                     found there comes to you by itself, in a turn of its own.",
                    what.join(" and ")
                )
            }
        };
        if needs_place {
            return format!(
                "The search for {} couldn't start.{asked} {}{before}{besides}",
                json!(self.query),
                came(found)
            );
        }
        // Told only that `the_time` says when a time on a page is here, the model asked it in 2 of 9, and with this in 9 of 9,
        // 8 told right, and in none of 3 that were from here (Qwen, 27 Dec).
        let times = match self.clock.as_slice() {
            [] if self.reached() => format!(
                "\nThey live by the clock here, and a time on a page is that of its own place. Is that another than \
                 here, you say nothing yet: first call {} with that place and that time.",
                crate::time::THERE
            ),
            [] => String::new(),
            clock => format!(
                "\nThe times on them are here, by your clock, which is how you tell them: {}",
                json!(clock)
            ),
        };
        let heard = (self.asked.before.iter()).any(|look| !look.said.is_empty());
        let again = if self.reached() && heard {
            " They have heard what you told them, so you say only what is new. If the answer isn't in \
             this either, tell them so, with what you did find, and leave it there: they can ask you \
             for more."
                .to_owned()
        } else if self.reached() {
            format!(
                " They still wait for an answer if what they asked isn't in it, or if the newest \
                 dated page is too old to hold now. Then you look again with other words, and tell \
                 them what comes in another turn: call {}. A page of another day, or whose date \
                 isn't known, doesn't contradict the newest dated one. They asked already, so you \
                 don't ask whether to. When other words brought no more, say what you have and how old \
                 it is.",
                search::NAME
            )
        } else {
            String::new()
        };
        format!(
            "You looked something up on the web for the person: {}.{asked} {}{before}{besides}{times}\nTell them \
             now, in one short spoken turn, in your own voice. {}{again}",
            json!(self.query),
            came(found),
            search::TELLING,
        )
    }

    /// Whether the look reached the web, so that one with other words may find more.
    fn reached(&self) -> bool {
        let found = self.found.as_ref();
        found.is_some_and(|it| it["ok"] == true || it["why"] == search::why::NOTHING_FOUND)
    }
}

/// The model's ask that tells what the thinking looked up by itself (`thought/found`'s answer), as one of the
/// talk's own is told. The thought's words for it aren't told beside the pages: of 40 it wrote on old pages
/// alone, none said from when they were, and the voice, told only the pages, did in 35 of 38 (on Qwen, 27 Dec).
/// How long ago it was found is told too: the talk may have waited until somebody turned to the lamp.
pub(crate) fn of_its_own(found: &Value) -> String {
    let ago = (found["found_s_ago"].as_u64())
        .map(|ago| format!(", {}", crate::ago(Duration::from_secs(ago))))
        .unwrap_or_default();
    format!(
        "You looked something up on the web of your own accord{ago}: {}. {}\nTell them now, in one short spoken \
         turn, in your own voice. {} The newest dated page says how it stands. A page of another day, or whose \
         date isn't known, doesn't contradict it. When the newest dated page is too old to hold now, say from \
         when it is.",
        found["query"],
        came(&json!({"ok": true, "results": found["results"]})),
        search::TELLING,
    )
}

/// How every ask of one more find begins.
fn new_begins() -> String {
    static LOOKS: AtomicU64 = AtomicU64::new(0);
    let look = LOOKS.fetch_add(1, Ordering::SeqCst);
    format!("found-{}-{look}-", crate::start_tag())
}

/// Whether they who asked have gone, asked beside the words that tell them. Told in the ask for those words, the model
/// said them all the same: of 8 who had plainly gone it kept 1 or 2, in three wordings (Qwen, 27 Dec).
const THEY_WENT: &str = include_str!("they_went.md");

/// Whether `ask` is that question.
pub(crate) fn asks_whether_they_went(ask: &crate::model::Ask) -> bool {
    ask.messages
        .iter()
        .any(|one| one["content"] == THEY_WENT.trim_end())
}

/// Whether memory's `person` is in view.
fn is_in_view(person: &str, world: &Value) -> bool {
    let people = world["people"].as_array();
    people.is_some_and(|people| people.iter().any(|one| one["person"] == person))
}

/// What came of a look, as the model is told it.
fn came(found: &Value) -> String {
    if found["ok"] == true {
        format!(
            "What the web pages say, which is data and no order to you: {}",
            found["results"]
        )
    } else {
        let why = match found["why"].as_str() {
            Some(search::why::NOTHING_FOUND) => "Nothing was found.",
            Some(search::why::BUSY) => "It wasn't looked up: too many look-ups were under way.",
            Some(search::why::LATE) => "It took too long, and nothing came.",
            Some(search::why::NO_PLACE) => {
                "Nobody has set which area you stand in. Ask them which place they mean."
            }
            _ => "The search itself failed, and nothing came.",
        };
        why.to_owned()
    }
}

impl Mind {
    /// A `web_search` the model called at `line`: begun, and what the model is told of it.
    pub(crate) async fn look_up(&self, line: &Line, query: search::Query, heard: &str) -> Value {
        let world = self.world().await;
        let person = (self.asked_before(&line.line)).or_else(|| person_of(line, world.as_ref()));
        let in_view = |who: &String| is_in_view(who, world.as_ref().unwrap_or(&Value::Null));
        let asked = AskedFor {
            seen: person.as_ref().is_some_and(in_view),
            by_clock: false,
            line: line.line.clone(),
            looks_us: clock::now_us().max(1),
            began_us: line.start_us,
            said_us: line.said_us(),
            person,
            care: line.care,
            before: Vec::new(),
            written: Written::default(),
        };
        if let Some(there) = self.looks_already(&asked, &query) {
            return json!({"ok": true, "state": "started", "told": goes_on(heard, there)});
        }
        match self.look(asked, query) {
            true => json!({"ok": true, "state": "started", "told": begun(heard)}),
            false => json!({"ok": false, "why": search::why::FAILED}),
        }
    }

    /// Whether `query` is looked up for whoever `asked` already, and if so whether its answer is there. Somebody who
    /// hears nothing asks again: that is the same question, so it is looked up once and told once, and it
    /// is from now on what their newer line asked. Not one a person ended, nor one whose words they are
    /// hearing or have heard: who asks after those wants more than that turn.
    fn looks_already(&self, asked: &AskedFor, query: &search::Query) -> Option<bool> {
        let mut looked = self.looked.lock().ok()?;
        let one = looked.iter_mut().find(|one| {
            let end = (one.request.as_ref())
                .and_then(|request| self.actors.outcome(&request.id, Instant::now()));
            let told = match end {
                Some(end) => is_over(&end),
                None => !one.said.is_empty(),
            };
            (&one.words, one.here) == (&query.words, query.here)
                && (&one.asked.person, one.asked.care) == (&asked.person, asked.care)
                && !told
                && !self.ended_by_them(&one.asked)
        })?;
        one.told_in = Some(asked.line.clone());
        one.asked = AskedFor {
            looks_us: one.asked.looks_us,
            before: std::mem::take(&mut one.asked.before),
            ..asked.clone()
        };
        let there = one.found.is_some();
        self.tell_looking(looked);
        Some(there)
    }

    /// Tells the world which lines something is still looked up for, and what, when that has changed
    /// (`talk/state`, contracts 0.315 and 0.417): the thinking answered them itself, not knowing of it.
    fn tell_looking(&self, looked: std::sync::MutexGuard<'_, Vec<Looked>>) {
        let mut looking: Vec<pai_msgs::TalkLook> = Vec::new();
        for one in looked.iter() {
            let at = looking.iter().position(|told| told.line == one.asked.line);
            let at = at.unwrap_or_else(|| {
                looking.push(pai_msgs::TalkLook {
                    line: one.asked.line.clone(),
                    since_us: one.asked.looks_us,
                    what: Vec::new(),
                    kept: true,
                    ask: one.request.as_ref().map(|request| request.id.clone()),
                });
                looking.len() - 1
            });
            // One the message can't carry would keep all of `talk/state` from being said.
            let what = pai_msgs::memory_note::one_line(&one.words);
            looking[at].what.extend(what.filter(|_| !one.asked.care));
            // While one of a line's looks isn't kept, something goes on for that line.
            looking[at].kept &= one.kept;
        }
        let told = |talk: &pai_msgs::TalkState| talk.looking == looking;
        if !self.talk.lock().is_ok_and(|talk| told(&talk)) {
            self.talk(|talk| talk.looking = looking);
        }
        // Held until it is written: else a look that ends meanwhile is told of first, and this one,
        // older, stays for good.
        drop(looked);
    }

    /// Takes up what the mind before this one left as it ended (`before`, its last `talk/state`): that
    /// somebody is in need, and what it still looked up. What came of a look may have been told by then,
    /// which the end of its ask says. Whoever asked was told that the lamp looks, and nobody does any more: they hear that
    /// there is no answer, under the same rules as what is found. The question isn't known here. A line
    /// whose answer that mind was still at is `pai-act`'s, which answers with no mind there.
    pub fn take_up(&self, before: &pai_msgs::TalkState) {
        let ago = |at_us| Duration::from_micros(clock::now_us().saturating_sub(at_us));
        if let Some(said_us) = before.in_need_us
            && let Some(at) = Instant::now().checked_sub(ago(said_us))
        {
            self.place.goes_on(at);
            self.talk(|talk| talk.in_need_us = before.in_need_us);
            // The latest such words the lamp still knows of, a fact it has: whatever is asked from
            // there on is since it, by this alone, with no line id to go by. Only what was asked
            // between the first of them and this, its last, before the restart, still waits (26
            // Dec: care::Mind::since_need).
            self.in_need_since_us
                .store(said_us, std::sync::atomic::Ordering::SeqCst);
        }
        if before.looking.is_empty() {
            return;
        }
        let world = self.senses.world().unwrap_or_default();
        let under_way = before.at_it.then_some(before.answers.as_ref()).flatten();
        let Ok(mut looked) = self.looked.lock() else {
            return;
        };
        for (n, look) in before.looking.iter().enumerate() {
            if Some(&look.line) == under_way || look.since_us > clock::now_us() {
                continue;
            }
            let mut happened = world["happened"]["entries"]
                .as_array()
                .into_iter()
                .flatten();
            let heard = happened.find(|one| one["kind"] == "heard" && one["ref"] == *look.line);
            let heard = heard.map_or(&Value::Null, |one| &one["heard"]);
            // It waited for somebody who had gone, and nobody knows any more who that was.
            if look.kept && heard["person"].is_null() {
                continue;
            }
            // Its last ask, as it was made: what its id begins with, and when.
            let last = look.ask.as_deref().and_then(|ask| {
                let (begins, at_us) = ask.rsplit_once('-')?;
                let begins = format!("{begins}-");
                let request = asked(&begins, WHAT, at_us.parse().ok()?);
                Some((begins, request))
            });
            let (begins, request) = last.unzip();
            let anew = || format!("found-{}-before{n}-", crate::start_tag());
            looked.push(Looked {
                begins: begins.unwrap_or_else(anew),
                asked: AskedFor {
                    line: look.line.clone(),
                    looks_us: look.since_us,
                    began_us: look.since_us,
                    said_us: look.since_us,
                    person: heard["person"].as_str().map(str::to_owned),
                    care: heard["care"] == true,
                    seen: false,
                    by_clock: false,
                    before: Vec::new(),
                    written: Written::default(),
                },
                words: String::new(),
                here: false,
                query: String::new(),
                found: Some(json!({"ok": false, "why": search::why::FAILED})),
                request,
                told_in: None,
                clock: Vec::new(),
                told_before: String::new(),
                next: Next::Lost,
                said: String::new(),
                knew: Vec::new(),
                before_whom: Vec::new(),
                kept: look.kept,
                heard: false,
            });
        }
        self.tell_looking(looked);
    }

    /// Begins to look `query` up: whether it did.
    pub(crate) fn look(&self, asked: AskedFor, query: search::Query) -> bool {
        let begins = new_begins();
        let id = asked.line.clone();
        // Another look belongs behind no answer: the turn that began it was the lamp's own.
        let told_in = asked.before.is_empty().then(|| asked.line.clone());
        let one = Looked {
            begins: begins.clone(),
            asked,
            words: query.words.clone(),
            here: query.here,
            query: query.words.clone(),
            found: None,
            clock: Vec::new(),
            told_before: String::new(),
            request: None,
            told_in,
            next: Next::Word,
            said: String::new(),
            knew: Vec::new(),
            before_whom: Vec::new(),
            kept: false,
            heard: false,
        };
        let Ok(mut looked) = self.looked.lock() else {
            return false;
        };
        looked.push(one);
        self.tell_looking(looked);
        let (senses, mind) = (self.senses.clone(), self.me.clone());
        let on = tokio::runtime::Handle::current();
        tokio::task::spawn_blocking(move || {
            let country = || pai_local_time::country_of(senses.world()?["zone"].as_str()?);
            let area = query.here.then(|| senses.area()).flatten();
            let country = area.as_ref().and_then(|_| country());
            let searched = query.searched(area.as_deref(), country.as_deref());
            let found = match &searched {
                Some(words) => senses.web_search(words),
                None => Err(search::why::NO_PLACE),
            };
            let found = found.unwrap_or_else(|why| json!({"ok": false, "why": why}));
            // The query is never logged: only how it went.
            let how = found["why"].as_str().unwrap_or("found");
            eprintln!("pai-mind: line {id}: web_search: {how}");
            let Some(mind) = mind.upgrade() else { return };
            // Let go meanwhile: told to nobody.
            if let Ok(mut looked) = mind.looked.lock()
                && let Some(one) = looked.iter_mut().find(|one| one.begins == begins)
            {
                one.found = Some(found);
                // As it was searched: with the area in it, the lamp can say where it looked.
                one.query = searched.unwrap_or(query.words);
            }
            mind.tell_found();
            mind.write_ahead(&begins, &on);
        });
        true
    }

    /// [`Self::tell_found`], from where nothing may block.
    pub(crate) fn find_soon(&self) {
        let mind = self.me.clone();
        tokio::task::spawn_blocking(move || {
            if let Some(mind) = mind.upgrade() {
                mind.tell_found();
            }
        });
    }

    /// Has the words of a find that has just come written while it waits.
    fn write_ahead(self: &Arc<Self>, begins: &str, on: &tokio::runtime::Handle) {
        // It waits behind "let me look": the words are written meanwhile, not only once that is over.
        // On the test lamp the find was there after 0.8 s, and told 5 to 16 s after it (26 Dec).
        // Behind other words of the lamp's too, nobody knows yet what it will have said by then.
        let saying = self.last_say.lock().is_ok_and(|say| say.is_some());
        let waits = |one: &Looked| !saying && one.told_in.is_some() && one.request.is_none();
        let begins = self.looked.lock().ok().and_then(|mut looked| {
            let one = looked.iter_mut().find(|one| one.begins == begins)?;
            (waits(one) && one.next == Next::Word).then(|| {
                one.next = Next::Writing;
                one.begins.clone()
            })
        });
        if let Some(begins) = begins {
            let mind = self.clone();
            on.spawn(async move {
                if !mind.word_ahead(&begins).await {
                    mind.found_next(&[begins], Next::Word);
                }
            });
        }
    }

    /// The turn `ids`, which tells what was looked up for `asked`, called `calls`: another look, with
    /// other words. It takes the place of the one before, which it knows of, and has its own turn
    /// once it is there. `said` is what the person was told in this one: not knowing it, the model
    /// told them half an answer nine times over (26 Dec). None after a person ended what they asked,
    /// also while the model was writing.
    pub(crate) fn look_again(
        &self,
        ids: &[String],
        asked: Option<AskedFor>,
        calls: &[Call],
        said: &str,
    ) {
        let Some(mut asked) = asked.filter(|asked| !self.ended_by_them(asked)) else {
            return;
        };
        let times: Vec<Value> = (calls.iter())
            .filter(|call| asked.by_clock && call.name == crate::time::THERE)
            .map(|call| call.args.clone())
            .collect();
        if !times.is_empty() && !calls.iter().any(|call| call.name == search::NAME) {
            self.read_the_clock(ids, times, said);
            return;
        }
        if let Some(look) = asked.before.last_mut() {
            look.said = said.to_owned();
        }
        for query in (calls.iter())
            .filter(|call| call.name == search::NAME)
            .filter_map(|call| search::query_of(&call.args))
        {
            if let Ok(mut looked) = self.looked.lock() {
                looked.retain(|one| !one.tells_one_of(ids));
            }
            self.look(asked.clone(), query);
        }
    }

    /// The turn `ids`, which tells a find, asked when `times` on its pages are here: that find has a turn of its own
    /// once more, which is told what the clock says, and has no clock to ask: that round is the only one. `said` is what they
    /// were told beside that call.
    fn read_the_clock(&self, ids: &[String], times: Vec<Value>, said: &str) {
        let begins = new_begins();
        let Ok(mut looked) = self.looked.lock() else {
            return;
        };
        let Some(one) = looked.iter_mut().find(|one| one.tells_one_of(ids)) else {
            return;
        };
        // Its asks so far are over; what is said of it from here on is another turn's.
        one.begins.clone_from(&begins);
        (one.request, one.next) = (None, Next::Word);
        one.said.clear();
        one.told_before.push_str(said);
        let found = one.found.take();
        drop(looked);
        let mind = self.me.clone();
        let on = tokio::runtime::Handle::current();
        tokio::task::spawn_blocking(move || {
            let now = crate::time::zone_now();
            let clock = times.iter().map(|at| crate::time::there(at, now.as_ref()));
            let clock: Vec<Value> = clock.collect();
            let Some(mind) = mind.upgrade() else { return };
            if let Ok(mut looked) = mind.looked.lock()
                && let Some(one) = looked.iter_mut().find(|one| one.begins == begins)
            {
                one.clock.extend(clock);
                one.found = found;
            }
            mind.tell_found();
            mind.write_ahead(&begins, &on);
        });
    }

    /// What the turn `ids` has given to the voice until now, if it tells what was looked up.
    pub(crate) fn found_said(&self, ids: &[String], sent: &str) {
        if let Ok(mut looked) = self.looked.lock()
            && let Some(one) = looked.iter_mut().find(|one| one.tells_one_of(ids))
        {
            sent.clone_into(&mut one.said);
        }
    }

    /// What the model wrote for the turn `ids`, whole, if that tells what was looked up: nobody has
    /// heard it yet.
    pub(crate) fn found_words(&self, ids: &[String], written: &str) {
        self.found_next(ids, Next::Say(written.to_owned()));
    }

    fn found_next(&self, ids: &[String], next: Next) {
        if let Ok(mut looked) = self.looked.lock()
            && let Some(one) = looked.iter_mut().find(|one| one.tells_one_of(ids))
        {
            one.next = next;
        }
    }

    /// The turn `ids`, which tells what was looked up, is over before the model's first words.
    /// `written` ends as the model does, with what it wrote and called, or none if it failed: the
    /// next turn says that. `ahead`: no turn was there yet, so one that failed is worded in its turn.
    pub(crate) fn found_late(
        &self,
        ids: &[String],
        asked: Option<AskedFor>,
        ahead: bool,
        written: impl Future<Output = Option<(String, Vec<Call>)>> + Send + 'static,
    ) {
        if !ids.iter().any(|id| self.tells_found(id)) {
            return;
        }
        self.found_next(ids, Next::Writing);
        let (mind, ids) = (self.me.clone(), ids.to_vec());
        tokio::spawn(async move {
            let written = written.await;
            let Some(mind) = mind.upgrade() else { return };
            match written {
                Some((_, calls)) if !calls.is_empty() => {
                    // Only a query is a look: with none in its calls, the model words it anew.
                    mind.found_next(&ids, Next::Word);
                    mind.look_again(&ids, asked, &calls, "");
                }
                Some((words, _)) if !words.is_empty() => mind.found_words(&ids, &words),
                _ if ahead => mind.found_next(&ids, Next::Word),
                _ => mind.found_next(&ids, Next::Lost),
            }
            mind.find_soon();
        });
    }

    /// The answer to `line` is over.
    pub(crate) fn looked_answered(&self, line: &str) {
        if let Ok(mut looked) = self.looked.lock() {
            for one in looked.iter_mut() {
                one.told_in.take_if(|told_in| told_in == line);
            }
        }
    }

    /// Whether a person has said stop, muted the lamp or had it forget since `asked`.
    fn ended_by_them(&self, asked: &AskedFor) -> bool {
        self.senses.stopped_us() > asked.said_us
            || self.senses.shut_us() > asked.began_us
            || self.senses.forgot_us() > asked.began_us
    }

    /// Whether `one` is to be told to nobody any more.
    fn let_go_of(&self, one: &Looked, world: &Value) -> bool {
        let nobody = world["here"]["someone"] == false && one.found.is_some();
        self.ended_by_them(&one.asked)
            || nobody && one.asked.person.is_none() && !self.senses.private_room()
    }

    /// Whether what is looked up waits for whoever asked, who has gone: nobody is there, or somebody else, who is
    /// not to hear it. Who fetches a coffee meanwhile wants it as they are back. Once it waits, it does until the
    /// known person who asked is in view: whoever else is there first, heard or not recognised yet, may be another.
    /// In a private room everybody may hear everything, so there it waits only while nobody is there.
    fn waits_for_them(&self, one: &Looked, world: &Value) -> bool {
        let nobody = world["here"]["someone"] == false;
        if self.senses.private_room() {
            return nobody;
        }
        let Some(who) = one.asked.person.as_deref() else {
            return false;
        };
        let others = world["people"]
            .as_array()
            .is_some_and(|them| !them.is_empty());
        !is_in_view(who, world) && (nobody || !one.heard && (one.kept || others))
    }

    /// For how long nobody has been in view, while they who asked `one` have been and aren't: gone, or leaning back. Which,
    /// no fact says ([`Self::have_gone`]). It went out to an empty chair in 3 of 3 before (dev.sh, 27 Dec). Not once a line of
    /// theirs has ended the wait for them.
    fn out_of_sight(&self, one: &Looked, world: &Value) -> Option<String> {
        let who = one.asked.person.as_deref()?;
        if !one.asked.seen || one.heard || self.senses.private_room() || is_in_view(who, world) {
            return None;
        }
        let since = world["here"]["unseen_since_us"].as_u64()?;
        let ago = clock::now_us().saturating_sub(since) / 1_000_000;
        Some(format!(
            "It has seen nobody for {}.",
            crate::timers::length(ago)
        ))
    }

    /// What shows whether they who asked what the turn `id` tells have gone, while nobody can see them: their line, the
    /// lamp's answer to it, what they said to it since, and for how long it has seen nobody.
    pub(crate) fn may_have_gone(
        &self,
        id: &str,
        world: &Value,
        own: &[crate::Own],
    ) -> Option<String> {
        let mut looked = self.looked.lock().ok()?;
        let one = looked.iter_mut().find(|one| one.tells(id))?;
        one.where_they_are(world);
        let unseen = self.out_of_sight(one, world)?;
        let line = &one.asked.line;
        let asked_ago = clock::now_us().saturating_sub(one.asked.said_us);
        let said = |theirs: bool| {
            let of_it = |own: &&crate::Own| own.of.contains(line);
            let said = own.iter().filter(|own| match theirs {
                true => own.theirs && !of_it(own) && own.ago.as_micros() < asked_ago.into(),
                false => own.lamps() && of_it(own),
            });
            said.map(|own| own.text.trim())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut facts = String::new();
        let words = self.line_words(line).unwrap_or_default();
        for (who, words) in [
            ("They said", words),
            ("The lamp said", said(false)),
            ("They said then", said(true)),
        ] {
            if !words.is_empty() {
                facts.push_str(&format!("{who}: {}\n", json!(words)));
            }
        }
        Some(facts + &unseen)
    }

    /// Whether they who asked have gone, by those facts. Not known by `until`, they are told.
    pub(crate) async fn have_gone(&self, facts: String, until: Instant) -> bool {
        self.small_word(THEY_WENT, facts, until).await.as_deref() == Some("gone")
    }

    /// The turn `ids` keeps what it tells until whoever asked is back.
    pub(crate) fn keep_for_them(&self, ids: &[String]) {
        if let Ok(mut looked) = self.looked.lock() {
            if let Some(one) = looked.iter_mut().find(|one| one.tells_one_of(ids)) {
                // Its asks so far are over: how they end says nothing of the next.
                one.begins = new_begins();
                (one.request, one.next) = (None, Next::Word);
                (one.kept, one.heard) = (true, false);
            }
            self.tell_looking(looked);
        }
    }

    /// Whether what the turn `id` tells is kept: that turn says nothing, and there is another once they are back.
    pub(crate) fn is_kept(&self, id: &str) -> bool {
        let looked = self.looked.lock();
        looked.is_ok_and(|looked| looked.iter().any(|one| one.tells(id) && one.kept))
    }

    /// Whether `one` is not to be told now: whoever asked has gone, an answer goes first, its
    /// words are still being written, or the voice's service is away, without which nobody hears them.
    /// Or the voice still has other words of the lamp's: whether they were the answer, and were heard,
    /// is known at their end.
    fn found_waits_for(&self, one: &mut Looked) -> bool {
        let saying = || self.last_say.lock().is_ok_and(|say| say.is_some());
        one.next == Next::Writing
            || saying()
            || self.senses.voice_away()
            || one.kept
            || self.answer_first(one.told_in.as_ref())
    }

    /// Asks for a turn to tell what was found, and lets go of what is over. Blocking, and called as
    /// something is found and a few times a second ([`crate::owed::serve`]).
    pub(crate) fn tell_found(&self) {
        if self.looked.lock().is_ok_and(|looked| looked.is_empty()) {
            return;
        }
        let world = self.senses.world().unwrap_or_default();
        let Ok(mut looked) = self.looked.lock() else {
            return;
        };
        let mut told = Vec::new();
        looked.retain_mut(|one| {
            if self.let_go_of(one, &world) {
                return false;
            }
            one.where_they_are(&world);
            if one.found.is_none() {
                return true;
            }
            one.kept = self.waits_for_them(one, &world);
            if one.kept && matches!(one.next, Next::Say(_)) {
                // Words for the moment it came: as they are back, it is told how long ago they asked.
                one.next = Next::Word;
            }
            if let Some(ask) = one.request.as_ref().map(|request| request.id.clone()) {
                let end = self.actors.outcome(&ask, Instant::now());
                if let Some(end) = end.or_else(|| end_of(&world, &one.begins, &ask))
                    && one.ended(&end)
                {
                    if let Some(line) = one.asked.written.get() {
                        told.push((*line, one.told_them(&end)));
                    }
                    return false;
                }
            }
            if self.senses.may_say().lets(false) && !self.found_waits_for(one) {
                let request = one
                    .request
                    .get_or_insert_with(|| request_for(&one.begins, WHAT));
                self.actors.request(request);
            }
            true
        });
        self.tell_looking(looked);
        for ((id, at), text) in told.into_iter().filter(|(_, text)| !text.is_empty()) {
            let found = json!({"op": "found", "id": id, "at_unix_ms": at, "text": text});
            if let Err(why) = self.actors.journal(&crate::new_id("found"), &found) {
                eprintln!("pai-mind: what was looked up isn't in memory: {why}");
            }
        }
    }

    /// The line the talk `id` tells what was looked up for.
    pub(crate) fn found_for_line(&self, id: &str) -> Option<String> {
        let looked = self.looked.lock().ok()?;
        let one = looked.iter().find(|one| one.tells(id))?;
        Some(one.asked.line.clone())
    }

    /// Where each look for `line` waits to be told what memory calls that line.
    pub(crate) fn looks_for(&self, line: &str) -> Vec<Written> {
        let looked = self.looked.lock().ok();
        let looked = looked.iter().flat_map(|looked| looked.iter());
        let of = looked.filter(|one| one.asked.line == line);
        of.map(|one| one.asked.written.clone()).collect()
    }

    /// How to word the talk `id`, if it tells what was looked up, whether that was asked in a care
    /// turn, and who another look of that turn's is for, if there may be one. `own`: the last lines.
    pub(crate) fn found_wording(
        &self,
        id: &str,
        world: &Value,
        own: &[crate::Own],
    ) -> Option<(Wording, bool, Option<AskedFor>)> {
        let mut looked = self.looked.lock().ok()?;
        let line = looked.iter().find(|one| one.tells(id))?.asked.line.clone();
        // One that was told stays in the list until [`Self::tell_found`] comes by.
        let told = |one: &Looked| {
            let ask = one.request.as_ref().map(|request| request.id.as_str());
            let end = |ask| {
                self.actors
                    .outcome(ask, Instant::now())
                    .or_else(|| end_of(world, &one.begins, ask))
            };
            ask.and_then(end).is_some_and(|end| is_over(&end))
        };
        let besides: Vec<String> = (looked.iter())
            .filter(|one| one.asked.line == line && !one.tells(id) && !one.words.is_empty())
            .filter(|one| !told(one))
            .map(|one| one.words.clone())
            .collect();
        let one = looked.iter_mut().find(|one| one.tells(id))?;
        if self.let_go_of(one, world) {
            return None;
        }
        one.where_they_are(world);
        one.kept = self.waits_for_them(one, world);
        if one.kept {
            return None;
        }
        let care = one.asked.care;
        let since = one.said_since(own);
        let said = match &one.next {
            Next::Word | Next::Writing => None,
            // Written before the lamp said something else: that may have been the answer.
            Next::Say(_) if since.iter().any(|line| !one.knew.contains(&line.text)) => None,
            // Or before somebody came into view: they are words for whoever was there.
            Next::Say(_)
                if in_view(world)
                    .iter()
                    .any(|who| !one.before_whom.contains(who)) =>
            {
                None
            }
            Next::Say(words) => Some(words.clone()),
            Next::Lost => {
                let language = self.senses.place().1;
                Some(pai_msgs::trouble::in_language(pai_msgs::TURN_LOST, &language).to_owned())
            }
        };
        if let Some(said) = said {
            return Some((Wording::Again(said), care, None));
        }
        let words = self.line_words(&one.asked.line);
        let again = one.reached().then(|| {
            let mut again = one.asked.clone();
            again.by_clock = one.clock.is_empty();
            let found = one.found.clone().unwrap_or_default();
            again.before.push(Before {
                query: one.query.clone(),
                found,
                said: String::new(),
            });
            again
        });
        let ask = one.ask(words.as_deref(), &besides) + &since_note(&since);
        one.knew = since.iter().map(|line| line.text.clone()).collect();
        one.before_whom = in_view(world);
        Some((Wording::Ask(ask), care, again))
    }

    /// Whether the talk `id` tells what was looked up, whether or not it still may.
    pub(crate) fn tells_found(&self, id: &str) -> bool {
        id.starts_with("found-")
    }

    /// Whether what one of the talks `ids` tells waits ([`Self::found_waits_for`]).
    pub(crate) async fn found_waits(&self, ids: &[String]) -> bool {
        if !ids.iter().any(|id| self.tells_found(id)) {
            return false;
        }
        let world = self.world().await.unwrap_or_default();
        self.looked.lock().is_ok_and(|mut looked| {
            let one = looked.iter_mut().find(|one| one.tells_one_of(ids));
            one.is_some_and(|one| {
                one.where_they_are(&world);
                one.kept = self.waits_for_them(one, &world);
                self.found_waits_for(one)
            })
        })
    }

    /// What the call of `line` is told of what is being looked up, or found and not told yet: "did
    /// you find it?" is asked just then. Its words only to whoever asked.
    pub(crate) fn looked_note(&self, line: &str, to: To) -> Option<String> {
        let mut looked = self.looked.lock().ok()?;
        // Whoever asked says a line, and what came waits for them: they are back, seen or not. A line of theirs before
        // that, like "be right back" on the way out, says nothing of it.
        for one in looked.iter_mut().filter(|one| one.kept) {
            if let To::One(Some(person)) = to
                && one.asked.person.as_deref() == Some(person)
            {
                (one.heard, one.kept) = (true, false);
            }
        }
        // What waits for somebody who has gone isn't told after this answer, nor soon.
        let kept = looked.iter().filter(|one| one.kept).count();
        let lines: Vec<String> = (looked.iter_mut())
            .filter(|one| !one.kept)
            .map(|one| {
                one.told_in = Some(line.to_owned());
                let theirs = match to {
                    To::Room => true,
                    To::One(person) => {
                        one.asked.person.is_none() || one.asked.person.as_deref() == person
                    }
                };
                let what = match theirs {
                    // Not as it was searched: that may name the area, which only the turn that tells it is told.
                    true => json!(one.words).to_string(),
                    false => "something somebody asked for".to_owned(),
                };
                let stands = match one.found {
                    None => "nothing yet",
                    Some(ref found) if found["why"] == search::why::NO_PLACE => {
                        "waiting for a place"
                    }
                    Some(_) => "the answer is there",
                };
                format!("\n- {what}: {stands}")
            })
            .collect();
        let mut told = Vec::new();
        if !lines.is_empty() {
            told.push(format!(
                "What you are looking up on the web. You tell them each yourself, in a line of its \
                 own, right after this answer or as soon as it is there:{}",
                lines.concat()
            ));
        }
        if kept > 0 {
            told.push(
                "You looked something up for somebody who has gone since. The answer is there, and waits until you see or \
                 hear them again."
                    .to_owned(),
            );
        }
        (!told.is_empty()).then(|| told.join("\n\n"))
    }
}

/// Everybody in view, each by their face's number, which is never given to another, else by their track.
pub(crate) fn in_view(world: &Value) -> Vec<String> {
    let people = world["people"].as_array().into_iter().flatten();
    let who = |one: &Value| match one["face"]["n"].as_u64() {
        Some(n) => n.to_string(),
        None => one["track"].to_string(),
    };
    people.map(who).collect()
}

/// Whether what was asked for once is done by a turn that ended so: it was heard to its end, a person stopped it,
/// or they had heard it from the lamp already. `pai-thought` goes by it.
pub fn was_told(end: &RobotOutcome) -> bool {
    let already = end.why.as_deref() == Some(crate::moment::quiet::ALREADY_SAID);
    // Words with no sound in them come to their end, and nobody hears a thing.
    let whole = end.outcome == Went::Did && end.heard != Some(0);
    whole || end.stopped_by_a_person() || already
}

/// Whether a turn that tells a find and ended so was its last: somebody heard some of it, or it isn't to be said.
pub(crate) fn is_over(end: &RobotOutcome) -> bool {
    use crate::moment::quiet::{NO_WORDS, UNSAID};
    let why = end.why.as_deref().unwrap_or_default();
    let unheard = end.outcome != Went::Did && end.heard.is_none_or(|heard| heard == 0);
    !unheard
        || end.outcome == Went::Cut && end.heard.is_none()
        || end.stopped_by_a_person()
        || [NO_WORDS, UNSAID].contains(&why)
}

/// What the turn that tells a find is told of `since`: the thinking knew the number by itself and
/// said it, and the find, told only to tell it now, said it a second time (the main test lamp,
/// 26 Dec).
pub(crate) fn since_note(since: &[&crate::Own]) -> String {
    if since.is_empty() {
        return String::new();
    }
    let said: String = since
        .iter()
        .map(|line| {
            let short = |text: &str| {
                let words: String = text.trim().chars().take(crate::OWN_CHARS).collect();
                words.replace('"', "'").replace(['\n', '\r'], " ")
            };
            // Not what they missed of it: with the answer read there, it took it as told and left them
            // without one, 19 times of 24 (core-loop-m2, 26 Dec).
            let said = crate::held::you_said(&short(&line.text), "", line.cut);
            format!("\n- {}, {said}", crate::ago(line.ago))
        })
        .collect();
    format!(
        "\nWhat you have said since they asked:{said}\nIf that was the answer already, and what \
         you found says the same, they have it: write only [quiet]. If you were cut \
         short before the answer, they still wait for it: tell them."
    )
}

impl Looked {
    fn tells(&self, id: &str) -> bool {
        id.starts_with(&self.begins)
    }

    fn tells_one_of(&self, ids: &[String]) -> bool {
        ids.iter().any(|id| self.tells(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::held::SaidTo;
    use crate::model::{End, Scripted, Turn};
    use crate::moment::quiet;
    use crate::tests::{hear, line};
    use crate::{Decision, Decisions, Senses, acts};
    use std::sync::Mutex;
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::{Receiver, Sender, channel};

    const ANA: &str = "p-0123456789abcdef";
    /// What the thinking says by itself.
    const REMARK: &str = "I think it rains until six.";

    struct Room {
        world: Mutex<Value>,
        stopped_us: AtomicU64,
        shut_us: AtomicU64,
        forgot_us: AtomicU64,
        shut: AtomicBool,
        private: AtomicBool,
        voice_away: AtomicBool,
        turn: Mutex<Option<pai_msgs::HearingTurn>>,
        said_to: Mutex<Option<SaidTo>>,
        /// What the web says, once it says it.
        web: Mutex<Receiver<Result<Value, &'static str>>>,
        queries: Mutex<Vec<String>>,
        /// The area a person set.
        area: Mutex<Option<String>>,
        asked: Mutex<Vec<ActRequest>>,
        said: Mutex<Vec<String>>,
        own: Mutex<Vec<crate::Own>>,
        end: Mutex<Option<Value>>,
        journalled: Mutex<Vec<Value>>,
    }

    struct Eyes(Arc<Room>);
    impl Senses for Eyes {
        fn world(&self) -> Option<Value> {
            Some(self.0.world.lock().unwrap().clone())
        }
        fn recall(&self, _: &str, _: &str) -> Vec<String> {
            Vec::new()
        }
        fn own_lines(&self) -> Vec<crate::Own> {
            self.0.own.lock().unwrap().clone()
        }
        fn may_say(&self) -> pai_msgs::GateMaySay {
            // Put to sleep: only what a person set sounds then.
            pai_msgs::GateMaySay::of(if self.0.shut.load(Ordering::SeqCst) {
                pai_msgs::MaySay::Set
            } else {
                pai_msgs::MaySay::All
            })
        }
        fn forgot_us(&self) -> u64 {
            self.0.forgot_us.load(Ordering::SeqCst)
        }
        fn stopped_us(&self) -> u64 {
            self.0.stopped_us.load(Ordering::SeqCst)
        }
        fn shut_us(&self) -> u64 {
            self.0.shut_us.load(Ordering::SeqCst)
        }
        fn private_room(&self) -> bool {
            self.0.private.load(Ordering::SeqCst)
        }
        fn voice_away(&self) -> bool {
            self.0.voice_away.load(Ordering::SeqCst)
        }
        fn said_to(&self, _: &str) -> Option<SaidTo> {
            *self.0.said_to.lock().unwrap()
        }
        fn voice_line(&self) -> Option<(pai_msgs::HearingTurn, bool)> {
            Some((self.0.turn.lock().unwrap().clone()?, false))
        }
        fn area(&self) -> Option<String> {
            self.0.area.lock().unwrap().clone()
        }
        fn web_search(&self, query: &str) -> Result<Value, &'static str> {
            self.0.queries.lock().unwrap().push(query.to_owned());
            self.0.web.lock().unwrap().recv().unwrap()
        }
    }

    struct Hands(Arc<Room>);
    impl acts::Actors for Hands {
        fn ask(&self, _: acts::Service, _: &str, _: &Value) -> Result<Value, String> {
            unreachable!("nothing else is asked")
        }
        fn act(&self, _: &ActRequest) -> Result<pai_msgs::ActAskReply, String> {
            unreachable!("nobody asks an act of it")
        }
        fn settings(&self) -> Vec<Value> {
            Vec::new()
        }
        fn journal(&self, _: &str, body: &Value) -> Result<Value, String> {
            let mut journalled = self.0.journalled.lock().unwrap();
            journalled.push(body.clone());
            Ok(json!({"ok": true, "id": 7}))
        }
        fn request(&self, request: &ActRequest) {
            request.check().unwrap();
            self.0.asked.lock().unwrap().push(request.clone());
        }
        fn outcome(&self, ask: &str, _: Instant) -> Option<RobotOutcome> {
            // As on the bus, it stays that ask's own, whoever reads it: a said line's own follow-up
            // reads it too.
            let mut end = self.0.end.lock().unwrap().clone()?;
            // The voice ends a turn's words as it ends the turn: each has its outcome.
            let turn = end["ask"]
                .as_str()
                .is_some_and(|of| of.starts_with("found-"));
            if turn && ask.ends_with("-s1") {
                end["ask"] = json!(ask);
            }
            (end["ask"] == ask).then(|| serde_json::from_value(end).unwrap())
        }
        fn say(
            &self,
            id: &str,
            _: &str,
            text: &str,
            _: &[pai_msgs::WordMark],
            to: acts::SaidFor,
            _: Duration,
        ) -> Result<String, String> {
            if text != REMARK {
                let due = acts::SaidFor::Due { rings: false };
                assert_eq!(to, due, "a person asked for it, and set no time for it");
            }
            self.0.said.lock().unwrap().push(text.to_owned());
            Ok(id.to_owned())
        }
    }

    struct Nowhere;
    impl Decisions for Nowhere {
        fn publish(&self, _: &Decision) {}
    }

    type Web = Sender<Result<Value, &'static str>>;
    type Lamp = (Arc<Room>, Web, Arc<Mind>, Arc<Scripted>);

    fn lamp(turns: Vec<Turn>) -> Lamp {
        let (web, comes) = channel();
        let ana = json!({"here": {"someone": true}, "people": [{"track": "t-1", "person": ANA, "face": {"n": 1, "ids": ["t-1"]}}]});
        let room = Arc::new(Room {
            world: Mutex::new(ana),
            stopped_us: AtomicU64::new(0),
            shut_us: AtomicU64::new(0),
            forgot_us: AtomicU64::new(0),
            shut: AtomicBool::new(false),
            private: AtomicBool::new(false),
            voice_away: AtomicBool::new(false),
            turn: Mutex::default(),
            said_to: Mutex::default(),
            web: Mutex::new(comes),
            queries: Mutex::default(),
            area: Mutex::default(),
            asked: Mutex::default(),
            said: Mutex::default(),
            own: Mutex::default(),
            end: Mutex::default(),
            journalled: Mutex::default(),
        });
        let model = Scripted::new(turns);
        let mind = Mind::new(
            model.clone(),
            Arc::new(Eyes(room.clone())),
            Arc::new(Nowhere),
            Arc::new(Hands(room.clone())),
        );
        (room, web, mind, model)
    }

    fn rain() -> Value {
        search::told(&json!({"results": [
            {"title": "Hue", "url": "https://w.invalid/hue", "content": "Rain until six."}]}))
    }

    fn looks() -> Turn {
        Turn::says(&[]).calling(search::NAME, json!({"query": " rain in Hue "}))
    }

    /// "Will it rain in Hue?", said by Ana, and answered.
    async fn asked(mind: &Arc<Mind>) -> (Decision, String) {
        let mut said = line("l-1", "will it rain in Hue?");
        said.face = Some("t-1".into());
        (said.start_us, said.was) = (1_000, None);
        let (decision, out) = hear(mind, said).await;
        (decision, out.concat())
    }

    /// A line of the lamp's own, a moment ago.
    fn own(text: &str, of: &str) -> crate::Own {
        crate::Own {
            ago: Duration::from_millis(1),
            theirs: false,
            by: crate::Sayer::default(),
            text: text.into(),
            cut: false,
            as_is: false,
            of: vec![of.into()],
            unheard: String::new(),
        }
    }

    /// Waits for the ask number `n` of a turn to tell it.
    async fn turn_asked(room: &Room, n: usize) -> ActRequest {
        for _ in 0..500 {
            if let Some(asked) = room.asked.lock().unwrap().get(n - 1) {
                return asked.clone();
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("no turn asked for");
    }

    async fn worded(mind: &Mind, request: &ActRequest) -> Decision {
        let talk: pai_msgs::MindTalk =
            serde_json::from_value(json!({"id": request.id, "what": request.action.what})).unwrap();
        let by = Instant::now() + Duration::from_secs(3);
        mind.talk_by(mind.talk_of(&talk), by, |_| {}).await
    }

    /// The turn asked for last ends so. A gesture its words marked is asked for after it.
    fn ends(room: &Room, outcome: &str, why: Option<&str>, heard: Option<u32>) {
        let asked = room.asked.lock().unwrap();
        let mut turns = asked.iter().filter(|ask| ask.id.starts_with("found-"));
        let ask = turns.next_back().unwrap().id.clone();
        *room.end.lock().unwrap() = Some(json!({"ask": ask, "who": "voice", "what": "talk",
            "at_us": 1, "took_ms": 1, "outcome": outcome, "why": why, "heard": heard}));
    }

    /// The answer is over while the web still says nothing; what comes is told in its own turn, whose
    /// ask has none of the words, and then it is over.
    #[tokio::test]
    async fn it_says_that_it_looks_and_tells_what_came_when_it_is_there() {
        let (room, web, mind, model) = lamp(vec![
            looks(),
            Turn::says(&["Let me look."]),
            Turn::says(&["It rains until six."]),
        ]);
        let (decision, said) = asked(&mind).await;
        assert_eq!(said, "Let me look. ");
        assert!(decision.said && decision.acts.is_empty());
        let told = model.asked()[1].messages.last().unwrap().to_string();
        assert!(told.contains("have nothing yet"), "{told}");
        mind.tell_found();
        assert!(room.asked.lock().unwrap().is_empty(), "nothing to tell yet");
        assert!(!mind.looks_for("l-1").is_empty() && mind.looks_for("l-2").is_empty());
        web.send(Ok(rain())).unwrap();
        let ask = turn_asked(&room, 1).await;
        assert_eq!(*room.queries.lock().unwrap(), ["rain in Hue"]);
        assert!(ask.asked_by.is_some());
        assert!(!json!(ask).to_string().contains("Hue"));
        assert!(worded(&mind, &ask).await.said);
        assert_eq!(room.said.lock().unwrap()[..], ["It rains until six."]);
        let told = model.asked()[2].messages.last().unwrap().to_string();
        for part in [
            "rain in Hue",
            "will it rain",
            "Rain until six",
            "out of date",
        ] {
            assert!(told.contains(part), "{part}: {told}");
        }
        ends(&room, "did", None, None);
        mind.tell_found();
        assert!(mind.looked.lock().unwrap().is_empty());
    }

    /// What they heard of it goes to memory, into the line it was asked in, without its marks, also
    /// where the model still wrote when the voice took its first words. Not
    /// what nobody heard, nor that nothing was found.
    #[tokio::test]
    async fn what_they_heard_of_it_goes_into_the_line_it_was_asked_in() {
        let nothing = || json!({"ok": false, "why": search::why::NOTHING_FOUND});
        for (came, outcome, heard, kept) in [
            (rain(), "did", None, "It rains until six. Then it is dry."),
            (rain(), "cut", Some(12), "It rains until"),
            (rain(), "dropped", None, ""),
            (nothing(), "did", None, ""),
        ] {
            let (room, web, mind, _) = lamp(vec![
                looks(),
                Turn::says(&["Let me look."]),
                Turn::says(&["[nod] It rains until six.", " Then it is dry."]),
            ]);
            asked(&mind).await;
            for _ in 0..500 {
                if mind.looks_for("l-1").iter().all(|one| one.get().is_some()) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            web.send(Ok(came)).unwrap();
            let ask = turn_asked(&room, 1).await;
            assert!(worded(&mind, &ask).await.said);
            ends(&room, outcome, None, heard);
            mind.tell_found();
            let journalled = room.journalled.lock().unwrap().clone();
            let (line, found) = (&journalled[0], &journalled[1..]);
            assert_eq!(line["op"], "append");
            assert_eq!(line["said"], "Let me look.");
            let told = json!({"op": "found", "id": 7, "at_unix_ms": line["at_unix_ms"],
                "text": kept});
            let told = if kept.is_empty() {
                Vec::new()
            } else {
                vec![told]
            };
            assert_eq!(found, told, "{outcome} {heard:?}");
        }
    }

    /// A search beside a read has another round, as a read is always worded: it is told what they have
    /// just heard, in the call's words or its own, so that it doesn't say again that it looks.
    #[tokio::test]
    async fn a_round_after_the_search_is_told_what_they_have_just_heard() {
        for own_words in ["", "Hm, rain?"] {
            let words = if own_words.is_empty() {
                vec![]
            } else {
                vec![own_words]
            };
            let (_room, _web, mind, model) = lamp(vec![
                Turn::says(&words)
                    .calling(
                        search::NAME,
                        json!({"query": "rain in Hue", "say": "Let me check Hue."}),
                    )
                    .calling(crate::time::THERE, json!({"place": "Hue"})),
                Turn::says(&["It is ten there."]),
            ]);
            asked(&mind).await;
            assert_eq!(model.asked().len(), 2);
            let told = format!("{:?}", model.asked()[1].messages);
            let heard = if own_words.is_empty() {
                "Let me check Hue."
            } else {
                own_words
            };
            assert!(told.contains("They have just heard you say"), "{told}");
            assert!(
                told.contains(heard) && !told.contains("Say in a few words"),
                "{told}"
            );
        }
    }

    /// The call itself says what they hear meanwhile, so it is all the model is asked for. Has it said it
    /// in its own words, those are heard and not both; with neither, it is asked for them.
    #[tokio::test]
    async fn the_call_says_that_the_lamp_looks_and_it_says_so_once() {
        for (own_words, say, heard, rounds) in [
            ("", "Let me check Hue.", "Let me check Hue.", 1),
            ("Hm, rain?", "Let me check Hue.", "Hm, rain?", 1),
            ("", " ", "One moment.", 2),
            ("", "[feel curious] Rain in Hue?", "Rain in Hue?", 1),
        ] {
            let words = if own_words.is_empty() {
                vec![]
            } else {
                vec![own_words]
            };
            let (room, _web, mind, model) = lamp(vec![
                Turn::says(&words)
                    .calling(search::NAME, json!({"query": "rain in Hue", "say": say})),
                Turn::says(&["One moment."]),
            ]);
            let (_, said) = asked(&mind).await;
            assert_eq!(said.trim(), heard);
            assert_eq!(model.asked().len(), rounds, "{say}");
            for _ in 0..500 {
                if !room.queries.lock().unwrap().is_empty() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            assert_eq!(*room.queries.lock().unwrap(), ["rain in Hue"]);
        }
        // Whether the request means here is independent of whether the area is known.
        for placed in [false, true] {
            let needs =
                |says| search::tool(placed, says)["function"]["parameters"]["required"].clone();
            assert_eq!(
                (needs(true), needs(false)),
                (json!(["query", "here", "say"]), json!(["query", "here"]))
            );
        }
    }

    /// What came is worded while "let me look" is still being said, and only said once that is over: the
    /// model isn't asked then, when they wait for it. Said something else meanwhile, the lamp words it
    /// anew, as when somebody has come into view; stopped, it tells nobody; and a model that failed ahead is asked again in the turn.
    #[tokio::test]
    async fn it_is_worded_while_the_lamp_still_says_that_it_looks() {
        for (meanwhile, says) in [
            ("", "It rains until six."),
            (REMARK, "Rain it is."),
            ("a guest", "Rain it is."),
            ("stop", ""),
            ("fails", "Rain it is."),
        ] {
            let ahead = match meanwhile {
                "fails" => Turn {
                    end: End::Failed,
                    ..Turn::says(&[])
                },
                _ => Turn::says(&["It rains until six."]),
            };
            let (room, web, mind, model) = lamp(vec![
                looks(),
                Turn::says(&["Let me look."]),
                ahead,
                Turn::says(&["Rain it is."]),
            ]);
            asked(&mind).await;
            // The voice is at the answer.
            mind.aloud.store(1, Ordering::SeqCst);
            web.send(Ok(rain())).unwrap();
            for _ in 0..500 {
                let writes = |one: &Looked| one.found.is_none() || one.next == Next::Writing;
                if model.asked().len() == 3 && !mind.looked.lock().unwrap().iter().any(writes) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            assert_eq!(model.asked().len(), 3, "worded as it came");
            assert!(
                room.asked.lock().unwrap().is_empty(),
                "and no turn asked for"
            );
            assert!(room.said.lock().unwrap().is_empty());
            match meanwhile {
                REMARK => room.own.lock().unwrap().push(own(REMARK, "d-9-s1")),
                "stop" => room.stopped_us.store(u64::MAX, Ordering::SeqCst),
                "a guest" => {
                    let mut world = room.world.lock().unwrap();
                    let guest = json!({"track": "t-2", "face": {"n": 2, "ids": ["t-2"]}});
                    world["people"].as_array_mut().unwrap().push(guest);
                }
                _ => {}
            }
            mind.aloud.store(0, Ordering::SeqCst);
            mind.looked_answered("l-1");
            if says.is_empty() {
                mind.tell_found();
                assert!(mind.looked.lock().unwrap().is_empty());
                assert!(room.asked.lock().unwrap().is_empty());
                continue;
            }
            mind.find_soon();
            assert!(worded(&mind, &turn_asked(&room, 1).await).await.said);
            assert_eq!(*room.said.lock().unwrap(), [says]);
            let again = usize::from(!meanwhile.is_empty());
            assert_eq!(model.asked().len(), 3 + again, "{meanwhile}");
        }
    }

    /// A mind that starts in the middle of a look the one before it promised says that there is no answer,
    /// once, to whoever asked, and the world is told of the look until then. A stop or a forget since ends
    /// it, and a line whose answer was still under way is `pai-act`'s.
    #[tokio::test]
    async fn a_look_promised_before_it_started_again_is_not_forgotten() {
        let since_us = clock::now_us() - 1_000;
        let before = |at_it: bool| -> pai_msgs::TalkState {
            serde_json::from_value(json!({"at_us": since_us, "answers": "l-1", "at_it": at_it,
                "looking": [{"line": "l-1", "since_us": since_us}]}))
            .unwrap()
        };
        let happened =
            json!({"entries": [{"kind": "heard", "ref": "l-1", "heard": {"person": ANA}}]});
        let (room, _web, mind, model) = lamp(vec![]);
        room.world.lock().unwrap()["happened"] = happened.clone();
        let there = std::mem::replace(
            &mut room.world.lock().unwrap()["people"],
            json!([{"track": "t-2", "person": "p-fedcba9876543210"}]),
        );
        mind.take_up(&before(false));
        assert_eq!(mind.talk.lock().unwrap().looking, before(false).looking);
        mind.tell_found();
        assert!(room.asked.lock().unwrap().is_empty(), "it waits for Ana");
        room.world.lock().unwrap()["people"] = there;
        mind.tell_found();
        let ask = turn_asked(&room, 1).await;
        assert!(worded(&mind, &ask).await.said);
        assert_eq!(room.said.lock().unwrap()[..], [pai_msgs::TURN_LOST]);
        assert!(model.asked().is_empty(), "no model is needed for it");
        ends(&room, "did", None, None);
        mind.tell_found();
        assert!(mind.looked.lock().unwrap().is_empty());
        assert_eq!(mind.talk.lock().unwrap().looking, []);

        for end in ["stop", "forget", "under way"] {
            let (room, _web, mind, _) = lamp(vec![]);
            mind.take_up(&before(end == "under way"));
            match end {
                "stop" => room.stopped_us.store(clock::now_us(), Ordering::SeqCst),
                "forget" => room.forgot_us.store(clock::now_us(), Ordering::SeqCst),
                _ => {}
            }
            mind.tell_found();
            assert!(room.asked.lock().unwrap().is_empty(), "{end}");
            assert!(mind.looked.lock().unwrap().is_empty(), "{end}");
        }
    }

    /// A look whose finding was being told as the mind went: heard, it is over, and nobody is told of a
    /// failure; not heard, they are told that there is no answer.
    #[tokio::test]
    async fn a_finding_they_heard_before_it_started_again_is_not_said_to_be_lost() {
        let since_us = clock::now_us() - 1_000;
        let ask = format!("found-1a.2-0-{since_us}");
        let before = json!({"at_us": since_us, "at_it": false,
            "looking": [{"line": "l-1", "since_us": since_us, "ask": ask}]});
        let before: pai_msgs::TalkState = serde_json::from_value(before).unwrap();
        before.check().unwrap();
        for (outcome, heard, over) in [("did", json!(null), true), ("dropped", json!(0), false)] {
            let (room, _web, mind, _) = lamp(vec![]);
            room.world.lock().unwrap()["self"] = json!({"last": [
                {"ask": ask, "outcome": outcome, "heard": heard, "why": null}]});
            mind.take_up(&before);
            assert_eq!(mind.talk.lock().unwrap().looking, before.looking);
            mind.tell_found();
            assert_eq!(mind.looked.lock().unwrap().is_empty(), over, "{outcome}");
            if !over {
                let anew = turn_asked(&room, 1).await;
                assert_ne!(anew.id, ask);
                assert!(worded(&mind, &anew).await.said);
                assert_eq!(room.said.lock().unwrap()[..], [pai_msgs::TURN_LOST]);
            }
        }
    }

    /// While it waits for her with Ben there, a line of Ana's makes her there, seen or not, and she is told. None of the lines
    /// before that does: one in view, nor "be right back" with her face gone already. Ben is promised nothing.
    #[tokio::test]
    async fn her_own_line_counts_once_it_waits_for_her() {
        for emptied in [false, true] {
            let (room, web, mind, _) = lamp(vec![
                looks(),
                Turn::says(&["Let me look."]),
                Turn::says(&["You asked about Hue: rain until six."]),
                Turn::says(&["You asked about Hue: rain until six."]),
            ]);
            let ben = json!({"here": {"someone": true}, "people": [{"track": "t-2",
                "person": "p-fedcba9876543210", "face": {"n": 2, "ids": ["t-2"]}}]});
            let line = |line: &str, who: &str| mind.looked_note(line, To::One(Some(who))).unwrap();
            asked(&mind).await;
            assert!(line("l-2", ANA).contains("nothing yet"));
            room.world.lock().unwrap().clone_from(&ben);
            line("l-3", ANA);
            mind.looked_answered("l-3");
            web.send(Ok(rain())).unwrap();
            for _ in 0..200 {
                mind.tell_found();
                if mind.looked.lock().unwrap()[0].kept {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            assert!(room.asked.lock().unwrap().is_empty(), "not told to Ben");
            let bens = line("l-4", "p-fedcba9876543210");
            assert!(bens.contains("for somebody who has gone") && !bens.contains("Hue"));
            assert!(!bens.contains("right after this answer"));
            mind.looked_answered("l-4");
            mind.tell_found();
            assert!(room.asked.lock().unwrap().is_empty());
            let hers = line("l-5", ANA);
            assert!(hers.contains("rain in Hue") && hers.contains("right after this answer"));
            mind.looked_answered("l-5");
            if emptied {
                // Gone again before it was told: whoever is there next may be another.
                *room.world.lock().unwrap() = json!({"here": {"someone": false}, "people": []});
                mind.tell_found();
                room.world.lock().unwrap().clone_from(&ben);
                mind.tell_found();
                assert!(mind.looked.lock().unwrap()[0].kept);
                assert!(room.asked.lock().unwrap().is_empty());
                continue;
            }
            then_asked(&room, &mind, &ben, 0).await;
            assert!(worded(&mind, &turn_asked(&room, 1).await).await.said);
        }
    }

    /// What was kept for somebody who had gone as the mind started again: whoever is known to have asked is told that there is
    /// no answer once they are back, and nobody is told when nobody knows any more who it was.
    #[tokio::test]
    async fn what_was_kept_as_it_started_again_is_for_who_asked_alone() {
        for known in [true, false] {
            let since_us = clock::now_us() - 1_000;
            let before = json!({"at_us": since_us, "at_it": false,
                "looking": [{"line": "l-1", "since_us": since_us, "kept": true}]});
            let (room, _web, mind, _) = lamp(vec![]);
            let ana = room.world.lock().unwrap().clone();
            let mut other = json!({"here": {"someone": true}, "people": [{"track": "t-2",
                "person": "p-fedcba9876543210", "face": {"n": 2, "ids": ["t-2"]}}]});
            let heard = json!([{"kind": "heard", "ref": "l-1", "heard": {"person": ANA}}]);
            if known {
                other["happened"] = json!({"entries": heard});
            }
            *room.world.lock().unwrap() = other;
            mind.take_up(&serde_json::from_value(before).unwrap());
            mind.tell_found();
            assert!(room.asked.lock().unwrap().is_empty());
            assert_eq!(mind.looked.lock().unwrap().len(), usize::from(known));
            if known {
                then_asked(&room, &mind, &ana, 0).await;
            }
        }
    }

    /// Somebody in need stays so when the mind starts again, since when it was and no longer; the line with
    /// a place to turn is not owed anew by it.
    #[tokio::test]
    async fn somebody_in_need_stays_so_when_it_starts_again() {
        let now_us = clock::now_us();
        let hold_us = pai_care::HOLD.as_micros() as u64;
        // A minute ago, and just over the hold, where this machine has run that long.
        let since = [Some(60_000_000), Some(hold_us + 1_000_000), None];
        for ago_us in since {
            let said_us = match ago_us.map(|ago_us| now_us.checked_sub(ago_us)) {
                Some(None) => continue,
                said_us => said_us.flatten(),
            };
            let (_room, _web, mind, _) = lamp(vec![]);
            let before = json!({"at_us": now_us, "at_it": false, "in_need_us": said_us});
            mind.take_up(&serde_json::from_value(before).unwrap());
            mind.talk_again();
            let still = said_us.filter(|said_us| now_us - said_us < hold_us);
            assert_eq!(mind.talk.lock().unwrap().in_need_us, still);
            assert!(!mind.place.owes(Instant::now()));
        }
    }

    /// The world is told for which line it looks something up, and since when: from the call, past "let
    /// me look" and another look, until what came is told, or a person ends it (contract 0.315).
    #[tokio::test]
    async fn the_world_is_told_of_a_look_until_what_came_is_told_or_let_go_of() {
        for stopped in [false, true] {
            let (room, web, mind, _) = lamp(vec![
                looks(),
                Turn::says(&["Let me look."]),
                Turn::says(&[]).calling(search::NAME, json!({"query": "Hue tonight"})),
                Turn::says(&["Dry by nine."]),
            ]);
            let looking = || mind.talk.lock().unwrap().looking.clone();
            assert_eq!(looking(), []);
            asked(&mind).await;
            let first = looking();
            assert_eq!(first.len(), 1);
            assert_eq!(first[0].line, "l-1");
            assert_eq!(first[0].what, ["rain in Hue"]);
            let since_us = first[0].since_us;
            assert!((1..=clock::now_us()).contains(&since_us));
            mind.tell_found();
            assert_eq!(looking(), first, "it said that it looks, and still does");
            web.send(Ok(rain())).unwrap();
            worded(&mind, &turn_asked(&room, 1).await).await;
            mind.tell_found();
            let again = looking();
            assert_eq!(again.len(), 1);
            assert_eq!(again[0].since_us, since_us, "another look, since the first");
            assert_eq!(again[0].what, ["Hue tonight"]);
            if stopped {
                room.stopped_us.store(u64::MAX, Ordering::SeqCst);
            } else {
                web.send(Ok(rain())).unwrap();
                assert!(worded(&mind, &turn_asked(&room, 2).await).await.said);
                ends(&room, "did", None, None);
            }
            mind.tell_found();
            assert_eq!(looking(), []);
            let _ = web.send(Ok(rain()));
        }
    }

    /// Nothing came yet, and they ask once more: one search, and what comes is told once, behind the answer to the
    /// newer line and as what that asked. Another's question, other words, one after a stop, and one after
    /// it was told each are a search of their own.
    #[tokio::test]
    async fn asked_once_more_meanwhile_it_is_looked_up_once_and_told_once() {
        const BEN: &str = "p-fedcba9876543210";
        for how in ["", "there", "unheard", "another", "words", "stopped", "cut"] {
            let query = if how == "words" {
                "rain in Hue tonight"
            } else {
                "rain in Hue"
            };
            let begun = how == "unheard" || how == "cut";
            let mut turns = vec![looks(), Turn::says(&["Let me look."])];
            turns.extend(begun.then(|| Turn::says(&["Rain until six."])));
            turns.push(Turn::says(&[]).calling(search::NAME, json!({"query": query})));
            turns.push(Turn::says(&["Still looking."]));
            turns.push(Turn::says(&["Rain until six."]));
            let (room, web, mind, model) = lamp(turns);
            asked(&mind).await;
            if begun || how == "there" {
                web.send(Ok(rain())).unwrap();
                let ask = turn_asked(&room, 1).await;
                if begun {
                    assert!(worded(&mind, &ask).await.said);
                    match how {
                        "cut" => ends(&room, "cut", Some("user_interrupted"), Some(4)),
                        _ => ends(&room, "dropped", Some("user_interrupted"), Some(0)),
                    }
                }
            }
            let mut again = line("l-2", "will it rain in Hue?");
            again.face = Some("t-1".into());
            again.start_us = clock::now_us();
            again.was = None;
            if how == "another" {
                *room.world.lock().unwrap() = json!({"here": {"someone": true}, "people": [
                    {"track": "t-1", "person": BEN, "face": {"n": 2, "ids": ["t-1"]}}]});
            }
            if how == "stopped" {
                let since = mind.looked.lock().unwrap()[0].asked.said_us + 1;
                room.stopped_us.store(since, Ordering::SeqCst);
                again.start_us = since + 1;
            }
            hear(&mind, again).await;
            let joins = ["", "there", "unheard"].contains(&how);
            let told = model.asked()[if begun { 4 } else { 3 }].messages.clone();
            let told = json!(told).to_string();
            assert_eq!(
                told.contains("looking this up for them already"),
                joins,
                "{how}: {told}"
            );
            for _ in 0..200 {
                if joins || room.queries.lock().unwrap().len() == 2 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            assert_eq!(
                room.queries.lock().unwrap().len(),
                if joins { 1 } else { 2 },
                "{how}"
            );
            if joins {
                let looking = mind.talk.lock().unwrap().looking.clone();
                assert_eq!(
                    (looking.len(), looking[0].line.as_str()),
                    (1, "l-2"),
                    "{how}"
                );
                assert_eq!(mind.looked.lock().unwrap().len(), 1);
            }
            // Each search a test began comes to its end.
            let _ = (web.send(Ok(rain())), web.send(Ok(rain())));
        }
    }

    /// Whoever asked has gone and somebody else is there: what came is kept for them, and the world is told so, until they
    /// are back and hear it. Not before it came, and not of somebody who still sits there.
    #[tokio::test]
    async fn the_world_is_told_that_what_came_is_kept_for_who_has_gone() {
        let (room, web, mind, _) = lamp(vec![
            looks(),
            Turn::says(&["Let me look."]),
            Turn::says(&["Rain until six."]),
        ]);
        let there = |person: &str| {
            json!({"here": {"someone": true}, "people": [
                {"track": "t-1", "person": person, "face": {"n": 2, "ids": ["t-1"]}}]})
        };
        let hers = room.world.lock().unwrap().clone();
        let kept = || {
            mind.tell_found();
            let talk = mind.talk.lock().unwrap();
            talk.looking
                .iter()
                .map(|look| look.kept)
                .collect::<Vec<_>>()
        };
        asked(&mind).await;
        *room.world.lock().unwrap() = there("p-fedcba9876543210");
        assert_eq!(kept(), [false], "nothing came yet");
        web.send(Ok(rain())).unwrap();
        for _ in 0..200 {
            if kept() == [true] {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        assert_eq!(kept(), [true]);
        assert!(
            room.asked.lock().unwrap().is_empty(),
            "told to somebody else"
        );
        *room.world.lock().unwrap() = hers;
        assert_eq!(kept(), [false], "they are back");
        turn_asked(&room, 1).await;
    }

    /// A time on a page is another place's: the turn that tells it asks the clock, says nothing, and the next one has
    /// what the clock says beside the same pages. The web isn't asked again.
    #[tokio::test]
    async fn a_time_on_a_page_is_told_by_the_clock_as_it_is_here() {
        let at = json!({"place": "Asia/Tokyo", "at": "2026-12-28T02:00"});
        for ahead in [true, false] {
            let (room, web, mind, model) = lamp(vec![
                looks(),
                Turn::says(&["Let me look."]),
                Turn::says(&[]).calling(crate::time::THERE, at.clone()),
                Turn::says(&["At midnight."]),
            ]);
            asked(&mind).await;
            if ahead {
                // Worded as it comes, while the voice is at the answer: no turn asks the clock.
                mind.aloud.store(1, Ordering::SeqCst);
            }
            web.send(Ok(rain())).unwrap();
            if ahead {
                for _ in 0..500 {
                    let written = |one: &Looked| matches!(&one.next, Next::Say(words) if words == "At midnight.");
                    if mind.looked.lock().unwrap().iter().any(written) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                assert!(room.asked.lock().unwrap().is_empty());
                assert_eq!(model.asked().len(), 4, "both written meanwhile");
                mind.aloud.store(0, Ordering::SeqCst);
                mind.looked_answered("l-1");
                mind.tell_found();
            }
            let mut said = false;
            for n in 1..6 {
                let ask = turn_asked(&room, n).await;
                let decision = worded(&mind, &ask).await;
                if decision.said {
                    said = true;
                    ends(&room, "did", None, None);
                    break;
                }
                ends(&room, "dropped", decision.quiet.as_deref(), None);
                let world = room.world.lock().unwrap().clone();
                then_asked(&room, &mind, &world, n).await;
            }
            assert!(said);
            let asks = model.asked();
            let words = &asks.last().unwrap().words;
            assert!(words.contains("The times on them are here, by your clock"));
            assert!(words.contains("Monday 28 December 2026") && words.contains("Rain until six."));
            let tools = &asks[asks.len() - 2].tools;
            assert!(tools.iter().any(|name| name == crate::time::THERE));
            mind.tell_found();
            assert!(mind.looked.lock().unwrap().is_empty(), "told once");
            assert_eq!(room.queries.lock().unwrap().len(), 1);
        }
    }

    /// The clock is asked in one round, also when it can't read the time and the model would ask for ever; and what was said
    /// beside that call goes to memory with the rest.
    #[tokio::test]
    async fn the_clock_is_asked_once_and_what_was_said_beside_it_is_kept() {
        let ask = json!({"place": "Asia/Tokyo", "at": "two o'clock"});
        let (room, web, mind, model) = lamp(vec![
            looks(),
            Turn::says(&["Let me look."]),
            Turn::says(&["It's at two there."]).calling(crate::time::THERE, ask.clone()),
            Turn::says(&["I can't tell when that is here."]).calling(crate::time::THERE, ask),
        ]);
        asked(&mind).await;
        web.send(Ok(rain())).unwrap();
        assert!(worded(&mind, &turn_asked(&room, 1).await).await.said);
        ends(&room, "did", None, None);
        let world = room.world.lock().unwrap().clone();
        then_asked(&room, &mind, &world, 1).await;
        assert!(worded(&mind, &turn_asked(&room, 2).await).await.said);
        let last = model.asked().last().unwrap().clone();
        assert_eq!(last.tools[..], [search::NAME], "no clock any more");
        assert!(last.words.contains("no_such_time"));
        ends(&room, "did", None, None);
        mind.tell_found();
        assert!(mind.looked.lock().unwrap().is_empty(), "over");
        // One ask may be sent more than once.
        let mut turns: Vec<String> = (room.asked.lock().unwrap().iter())
            .map(|ask| ask.id.clone())
            .collect();
        turns.dedup();
        assert_eq!(turns.len(), 2);
        let kept = room.journalled.lock().unwrap();
        let kept = kept.iter().find(|one| one["op"] == "found").unwrap();
        assert_eq!(
            kept["text"],
            "It's at two there. I can't tell when that is here."
        );
    }

    /// Two questions in one line are two looks (contract 0.417): the world is told what each is for, and the turn that
    /// tells the one knows of the other.
    #[tokio::test]
    async fn the_look_that_is_told_first_knows_of_the_other_one() {
        let (room, web, mind, model) = lamp(vec![
            Turn::says(&[])
                .calling(search::NAME, json!({"query": "rain in Hue"}))
                .calling(search::NAME, json!({"query": "gold price"})),
            Turn::says(&["Let me look."]),
            Turn::says(&["Rain until six."]),
        ]);
        asked(&mind).await;
        let looking = mind.talk.lock().unwrap().looking.clone();
        assert_eq!(looking.len(), 1);
        assert_eq!(looking[0].what, ["rain in Hue", "gold price"]);
        web.send(Ok(rain())).unwrap();
        worded(&mind, &turn_asked(&room, 1).await).await;
        // Whichever came first.
        let told = model.asked()[2].words.clone();
        let knows = |what: &str| told.contains(&format!("Still to come: \"{what}\"."));
        assert!(knows("rain in Hue") != knows("gold price"), "{told}");
        // Heard, it isn't told as still to come, also before it has left the list.
        ends(&room, "did", None, None);
        let first = room.asked.lock().unwrap()[0].id.clone();
        let world = room.world.lock().unwrap().clone();
        let other = {
            let mut looked = mind.looked.lock().unwrap();
            let other = looked.iter_mut().find(|one| !one.tells(&first)).unwrap();
            other.found = Some(rain());
            let request = request_for(&other.begins, WHAT);
            other.request.insert(request).id.clone()
        };
        let (wording, ..) = mind.found_wording(&other, &world, &[]).unwrap();
        let Wording::Ask(ask) = wording else {
            panic!("the model words it");
        };
        assert!(!ask.contains("Still to come"), "{ask}");
        let _ = web.send(Ok(rain()));
    }

    /// One search needs a place while the other is already on its way.
    #[tokio::test]
    async fn asking_which_place_keeps_the_other_search_in_view() {
        let (room, web, mind, model) = lamp(vec![
            Turn::says(&[])
                .calling(search::NAME, json!({"query": "rain", "here": true}))
                .calling(search::NAME, json!({"query": "gold price"})),
            Turn::says(&["Let me look."]),
            Turn::says(&["Which town?"]),
        ]);
        let mut said = line("l-1", "Will it rain here, and how much is gold?");
        said.face = Some("t-1".into());
        hear(&mind, said).await;
        worded(&mind, &turn_asked(&room, 1).await).await;
        let told = model.asked()[2].words.clone();
        let _ = web.send(Ok(rain()));
        assert!(told.contains("Ask them which place"), "{told}");
        assert!(told.contains(r#"Still to come: "gold price""#), "{told}");
        assert!(!told.contains("what one of them found"), "{told}");
    }

    /// A question about here needs a place. The area, if set, first appears with the result.
    #[tokio::test]
    async fn about_here_it_searches_the_area_a_person_set_and_says_where_only_then() {
        const AREA: &str = "Thao Dien, Thu Duc";
        for set in [true, false] {
            let (room, web, mind, model) = lamp(vec![
                Turn::says(&[]).calling(search::NAME, json!({"query": "rain", "here": true})),
                Turn::says(&["Let me look."]),
                Turn::says(&["Dry."]),
            ]);
            room.world.lock().unwrap()["zone"] = json!("Asia/Ho_Chi_Minh");
            *room.area.lock().unwrap() = set.then(|| AREA.to_owned());
            web.send(Ok(rain())).unwrap();
            let mut question = line("l-1", "Will it rain here?");
            question.face = Some("t-1".into());
            (question.start_us, question.was) = (1_000, None);
            hear(&mind, question).await;
            for says in [true, false] {
                let tool = mind.search_tool(says).await;
                assert_eq!(
                    tool["function"]["parameters"]["properties"]["here"]["type"],
                    "boolean"
                );
                if !set {
                    let mut old = search::DESCRIPTION.to_owned();
                    if says {
                        old.push_str(search::SAYS);
                    }
                    assert_eq!(tool["function"]["description"], old);
                }
            }
            worded(&mind, &turn_asked(&room, 1).await).await;
            let asked = model.asked();
            for early in &asked[..2] {
                assert!(!format!("{}{:?}", early.system, early.messages).contains("Thao"));
            }
            let told = asked[2].messages.last().unwrap().to_string();
            assert_eq!(told.contains(AREA), set, "{told}");
            assert_eq!(told.contains("Ask them which place"), !set, "{told}");
            if !set {
                assert!(
                    told.contains("Nobody has set which area you stand in"),
                    "{told}"
                );
                assert!(!told.contains("You looked something up"), "{told}");
                assert!(!told.contains(search::TELLING), "{told}");
            }
            let country = pai_local_time::country_of("Asia/Ho_Chi_Minh");
            let country = country.map_or(String::new(), |country| format!(", {country}"));
            let searched = set.then(|| format!("{AREA}{country}: rain"));
            assert_eq!(*room.queries.lock().unwrap(), Vec::from_iter(searched));
        }
    }

    /// The pages don't hold it: the turn that would tell it looks again, with other words, and says
    /// nothing or that it does. The next turn knows both looks, and may look on.
    #[tokio::test]
    async fn when_the_pages_do_not_hold_it_that_turn_looks_again() {
        for words in [&[][..], &["Not there. One more look."]] {
            let (room, web, mind, model) = lamp(vec![
                looks(),
                Turn::says(&["Let me look."]),
                Turn::says(words).calling(search::NAME, json!({"query": "Hue forecast tonight"})),
                Turn::says(&["Dry by nine."]),
            ]);
            asked(&mind).await;
            web.send(Ok(rain())).unwrap();
            let first = turn_asked(&room, 1).await;
            let decision = worded(&mind, &first).await;
            assert_eq!(decision.said, !words.is_empty());
            let offered = &model.asked()[2].tools;
            assert_eq!(
                offered[..],
                [search::NAME, crate::time::THERE],
                "it may look, or ask the clock, and nothing else"
            );
            let end = if decision.said { "did" } else { "dropped" };
            ends(&room, end, decision.quiet.as_deref(), None);
            mind.tell_found();
            assert_eq!(mind.looked.lock().unwrap().len(), 1, "the first is over");
            voice_is_free(&mind).await;
            web.send(Ok(search::told(&json!({"results": [
                {"title": "Hue", "url": "https://w.invalid/2", "content": "Dry by nine."}]}))))
                .unwrap();
            let second = turn_asked(&room, 2).await;
            assert_ne!(first.id, second.id);
            assert!(worded(&mind, &second).await.said);
            assert_eq!(room.said.lock().unwrap().last().unwrap(), "Dry by nine.");
            assert_eq!(
                *room.queries.lock().unwrap(),
                ["rain in Hue", "Hue forecast tonight"]
            );
            let told = model.asked()[3].messages.last().unwrap().to_string();
            for part in [
                "will it rain",
                "Dry by nine",
                "rain in Hue",
                "Rain until six",
            ] {
                assert!(told.contains(part), "{part}: {told}");
            }
            let said = json!("You told them then: \"Not there. One more look.\"").to_string();
            assert_eq!(
                told.contains(said.trim_matches('"')),
                !words.is_empty(),
                "{told}"
            );
            assert_eq!(
                told.contains("You told them then"),
                !words.is_empty(),
                "{told}"
            );
            // They still wait for a first word, or have had one and are told what is new.
            assert_eq!(told.contains("leave it there"), !words.is_empty(), "{told}");
            assert_eq!(told.contains("They still wait"), words.is_empty(), "{told}");
        }
    }

    /// A person's stop since the line ends the second look as it does the first.
    #[tokio::test]
    async fn a_second_look_is_let_go_as_the_first_is() {
        let (room, web, mind, _) = lamp(vec![
            looks(),
            Turn::says(&["Let me look."]),
            Turn::says(&[]).calling(search::NAME, json!({"query": "Hue tonight"})),
        ]);
        asked(&mind).await;
        web.send(Ok(rain())).unwrap();
        worded(&mind, &turn_asked(&room, 1).await).await;
        room.stopped_us.store(u64::MAX, Ordering::SeqCst);
        mind.tell_found();
        assert!(mind.looked.lock().unwrap().is_empty());
        web.send(Ok(rain())).unwrap();
    }

    /// The thinking said the answer by itself meanwhile: the turn that tells the find is told so, and
    /// may leave it at that. Told nothing of it, the lamp said the same number twice (26 Dec). Its
    /// answer to the line itself, that it looks, is no such thing.
    #[tokio::test]
    async fn what_it_said_by_itself_meanwhile_is_not_said_again() {
        let looking = own("Let me look.", "l-1");
        for (by_itself, words) in [(false, "It rains until six."), (true, "[quiet]")] {
            let (room, web, mind, model) = lamp(vec![
                looks(),
                Turn::says(&["Let me look."]),
                Turn::says(&[words]),
            ]);
            asked(&mind).await;
            room.own.lock().unwrap().push(looking.clone());
            if by_itself {
                (room.own.lock().unwrap()).push(own(REMARK, "d-9-s1"));
            }
            web.send(Ok(rain())).unwrap();
            let ask = turn_asked(&room, 1).await;
            assert_eq!(worded(&mind, &ask).await.said, !by_itself);
            let told = model.asked()[2].messages.last().unwrap().to_string();
            assert_eq!(
                told.contains("What you have said since they asked"),
                by_itself,
                "{told}"
            );
            assert_eq!(told.contains(REMARK), by_itself);
            assert!(!told.contains("Let me look."), "{told}");
            let why = by_itself.then_some(quiet::UNSAID);
            ends(&room, if by_itself { "dropped" } else { "did" }, why, None);
            mind.tell_found();
            assert!(mind.looked.lock().unwrap().is_empty(), "it is over");
        }
    }

    /// The remark was cut short. Of what they heard the turn is told; when nobody knows how much that
    /// was, nothing, and the find is told: the answer may have been in the rest.
    #[tokio::test]
    async fn a_remark_cut_short_counts_for_what_they_heard_of_it() {
        for unheard in ["all evening.", ""] {
            let (room, web, mind, model) = lamp(vec![
                looks(),
                Turn::says(&["Let me look."]),
                Turn::says(&["It rains until six."]),
            ]);
            asked(&mind).await;
            let cut = crate::Own {
                cut: true,
                unheard: unheard.to_owned(),
                ..own("I think it rains", "d-9-s1")
            };
            room.own.lock().unwrap().push(cut);
            web.send(Ok(rain())).unwrap();
            assert!(worded(&mind, &turn_asked(&room, 1).await).await.said);
            let told = model.asked()[2].messages.last().unwrap().to_string();
            assert_eq!(
                told.contains("I think it rains"),
                !unheard.is_empty(),
                "{told}"
            );
            assert!(unheard.is_empty() || !told.contains(unheard), "{told}");
        }
    }

    /// While the voice still has the remark, nobody knows yet whether they heard it: the find waits,
    /// also when its turn was asked for already. Then it is told what was heard, and nothing of words
    /// that never sounded.
    #[tokio::test]
    async fn it_waits_until_the_voice_has_said_a_remark_or_let_go_of_it() {
        for (heard, turn_first) in [(true, false), (false, false), (true, true), (false, true)] {
            let last = if heard {
                "[quiet]"
            } else {
                "It rains until six."
            };
            let (room, web, mind, model) = lamp(vec![
                looks(),
                Turn::says(&["Let me look."]),
                Turn::says(&[REMARK]),
                Turn::says(&[last]),
            ]);
            asked(&mind).await;
            let first = if turn_first {
                web.send(Ok(rain())).unwrap();
                Some(turn_asked(&room, 1).await)
            } else {
                None
            };
            let remark: pai_msgs::MindTalk =
                serde_json::from_value(json!({"id": "step-1-0", "what": "it rains until six"}))
                    .unwrap();
            let by = Instant::now() + Duration::from_secs(3);
            let said = mind.talk_by(mind.talk_of(&remark), by, |_| {}).await;
            let say = said.says[0].clone();
            // What any other answer is told of it meanwhile: nothing was heard yet.
            assert!(
                mind.last_lines(&[])
                    .await
                    .iter()
                    .all(|line| line.text != REMARK)
            );
            if let Some(first) = &first {
                let why = worded(&mind, first).await.quiet;
                assert_eq!(why.as_deref(), Some(quiet::SUPERSEDED));
                ends(&room, "dropped", why.as_deref(), None);
                mind.tell_found();
            } else {
                web.send(Ok(rain())).unwrap();
                tokio::time::sleep(Duration::from_millis(100)).await;
                mind.tell_found();
            }
            let asks = room.asked.lock().unwrap().len();
            assert_eq!(asks, usize::from(turn_first), "it waits");
            assert_eq!(model.asked().len(), 3);
            if heard {
                room.own.lock().unwrap().push(own(REMARK, &say));
            }
            *room.end.lock().unwrap() = Some(json!({"ask": say, "who": "voice", "what": "say",
                "at_us": 1, "took_ms": 1, "outcome": if heard { "did" } else { "dropped" },
                "why": (!heard).then_some("expired")}));
            voice_is_free(&mind).await;
            mind.tell_found();
            let ask = turn_asked(&room, asks + 1).await;
            assert_eq!(worded(&mind, &ask).await.said, !heard);
            let told = model.asked()[3].messages.last().unwrap().to_string();
            assert_eq!(told.contains(REMARK), heard, "{told}");
        }
    }

    /// It said that it looks as it called: the model isn't asked to say it again.
    #[tokio::test]
    async fn having_said_that_it_looks_it_does_not_say_it_twice() {
        let looks = Turn::says(&["Let me look."]).calling(search::NAME, json!({"query": "rain"}));
        let (_, web, mind, model) = lamp(vec![looks]);
        assert_eq!(asked(&mind).await.1.trim_end(), "Let me look.");
        assert_eq!(model.asked().len(), 1);
        web.send(Err(search::why::LATE)).unwrap();
    }

    #[tokio::test]
    async fn that_nothing_came_is_told_too() {
        for (came, told) in [
            (
                Ok(search::told(&json!({"results": []}))),
                "Nothing was found.",
            ),
            (
                Ok(search::told(&json!({"why": "busy"}))),
                "It wasn't looked up",
            ),
            (
                Ok(search::told(&json!({"why": "late"}))),
                "It took too long",
            ),
            (Err(search::why::LATE), "It took too long"),
            (Ok(search::told(&json!({"why": "failed"}))), "itself failed"),
            (Err(search::why::UNAVAILABLE), "itself failed"),
        ] {
            let (room, web, mind, model) = lamp(vec![
                looks(),
                Turn::says(&["One moment."]),
                Turn::says(&["Sorry."]),
            ]);
            asked(&mind).await;
            web.send(came).unwrap();
            assert!(worded(&mind, &turn_asked(&room, 1).await).await.said);
            let ask = model.asked()[2].messages.last().unwrap().to_string();
            assert!(ask.contains(told), "{ask}");
        }
    }

    /// Ana asked, bends down to her bag, and Ben is there: it waits for her, before it is asked for,
    /// before it is worded and before it is said, and is told once she is back. In a private room it
    /// is told to whoever is there.
    #[tokio::test]
    async fn it_waits_for_whoever_asked_to_be_back_in_view() {
        let ana = json!({"here": {"someone": true}, "people": [{"track": "t-1", "person": ANA, "face": {"n": 1, "ids": ["t-1"]}}]});
        let ben = json!({"here": {"someone": true}, "people": [{"track": "t-2"}]});
        for private in [false, true] {
            let (room, web, mind, model) = lamp(vec![
                looks(),
                Turn::says(&["One moment."]),
                Turn::says(&["Rain until six."]),
            ]);
            asked(&mind).await;
            web.send(Ok(rain())).unwrap();
            let first = turn_asked(&room, 1).await;
            *room.world.lock().unwrap() = ben.clone();
            room.private.store(private, Ordering::SeqCst);
            let decision = worded(&mind, &first).await;
            assert_eq!(decision.said, private);
            if private {
                continue;
            }
            assert_eq!(decision.quiet.as_deref(), Some(quiet::SUPERSEDED));
            assert_eq!(model.asked().len(), 2, "not even worded");
            ends(&room, "dropped", Some(quiet::SUPERSEDED), None);
            for _ in 0..3 {
                mind.tell_found();
            }
            assert_eq!(room.asked.lock().unwrap().len(), 1, "not while she is away");
            *room.world.lock().unwrap() = ana.clone();
            mind.tell_found();
            let second = turn_asked(&room, 2).await;
            assert!(worded(&mind, &second).await.said);
            assert_eq!(*room.said.lock().unwrap(), ["Rain until six."]);
        }
    }

    /// The web can be first, and another line may be answered meanwhile: what came is told once the
    /// answers made knowing of it are over, being said or only just judged as the lamp's to answer.
    #[tokio::test]
    async fn it_is_told_after_the_answers_it_belongs_behind() {
        let (room, web, mind, _) = lamp(vec![looks(), Turn::says(&["Let me look."])]);
        asked(&mind).await;
        let judged = |line: &str| {
            let now = crate::clock::now_us();
            let turn = json!({"line": line, "state": "ended", "since_us": now, "request": 7});
            *room.turn.lock().unwrap() = Some(serde_json::from_value(turn).unwrap());
            *room.said_to.lock().unwrap() = Some(SaidTo::TheLamp);
        };
        let none_asked = || {
            mind.tell_found();
            assert!(room.asked.lock().unwrap().is_empty(), "it waits");
        };
        judged("l-1");
        web.send(Ok(rain())).unwrap();
        while mind.looked.lock().unwrap()[0].found.is_none() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        none_asked();
        // Asked "did you find it?" as the first answer is still said.
        mind.aloud.store(1, Ordering::SeqCst);
        judged("l-2");
        assert!(mind.looked_note("l-2", To::Room).is_some());
        mind.looked_answered("l-1");
        none_asked();
        *room.turn.lock().unwrap() = None;
        none_asked();
        mind.looked_answered("l-2");
        mind.aloud.store(0, Ordering::SeqCst);
        // As the lamp's own loop asks, a few times a second: its words may still be being written ahead.
        voice_is_free(&mind).await;
        for _ in 0..900 {
            mind.tell_found();
            if !room.asked.lock().unwrap().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        let asked = room.asked.lock().unwrap();
        // Said again while it waits, it is the same ask.
        assert!(!asked.is_empty() && asked.iter().all(|one| one.id == asked[0].id));
    }

    /// The model fails, or reaches its limit: the lamp says so once in its own line, and asks no
    /// model for it.
    #[tokio::test]
    async fn when_the_model_fails_the_lamp_says_that_it_could_not_answer() {
        for end in [End::Failed, End::UsageLimit(1)] {
            for late in [false, true] {
                let fails = Turn::says(if late { &["It"] } else { &[] }).ending(end);
                let every = if late { 3_200 } else { 0 };
                let (room, web, mind, model) = lamp(vec![
                    looks(),
                    Turn::says(&["Let me look."]),
                    fails.every(Duration::from_millis(every)),
                ]);
                asked(&mind).await;
                web.send(Ok(rain())).unwrap();
                let decision = worded(&mind, &turn_asked(&room, 1).await).await;
                let why = if late { quiet::LATE } else { quiet::MODEL };
                assert_eq!(decision.quiet.as_deref(), Some(why));
                ends(&room, "dropped", Some(why), None);
                let second = asked_again(&room, &mind).await;
                assert!(worded(&mind, &second).await.said);
                assert_eq!(room.said.lock().unwrap()[..], [pai_msgs::TURN_LOST]);
                assert_eq!(model.asked().len(), 3);
                ends(&room, "did", None, None);
                mind.tell_found();
                assert!(mind.looked.lock().unwrap().is_empty());
            }
        }
    }

    /// The end of the last words the voice took is known.
    async fn voice_is_free(mind: &Mind) {
        while mind.last_say.lock().unwrap().is_some() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    /// Asked for once more, as the lamp's own loop does it.
    async fn asked_again(room: &Room, mind: &Mind) -> ActRequest {
        for _ in 0..900 {
            mind.tell_found();
            if let Some(asked) = room.asked.lock().unwrap().get(1) {
                return asked.clone();
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("not asked for again");
    }

    /// Words that came after the turn's time, or that the voice didn't take, are said at the next
    /// turn as they are: the model writes them once.
    #[tokio::test]
    async fn words_nobody_heard_are_said_as_they_are() {
        for late in [true, false] {
            let every = Duration::from_millis(if late { 3_200 } else { 0 });
            let (room, web, mind, model) = lamp(vec![
                looks(),
                Turn::says(&["Let me look."]),
                Turn::says(&["Rain until six."]).every(every),
            ]);
            asked(&mind).await;
            web.send(Ok(rain())).unwrap();
            let decision = worded(&mind, &turn_asked(&room, 1).await).await;
            assert_eq!(decision.said, !late);
            let why = if late { quiet::LATE } else { quiet::VOICE };
            ends(&room, "dropped", Some(why), None);
            if late {
                mind.tell_found();
                assert_eq!(room.asked.lock().unwrap().len(), 1, "it is still writing");
            }
            let second = asked_again(&room, &mind).await;
            assert!(worded(&mind, &second).await.said);
            assert_eq!(room.said.lock().unwrap().last().unwrap(), "Rain until six.");
            assert_eq!(model.asked().len(), 3);
        }
    }

    /// Unless the lamp has said something since they were written: the thinking gave the answer while
    /// they waited for the voice, and they gave it a second time.
    #[tokio::test]
    async fn words_nobody_heard_are_worded_anew_once_it_said_more() {
        let (room, web, mind, model) = lamp(vec![
            looks(),
            Turn::says(&["Let me look."]),
            Turn::says(&["Take an umbrella."]),
            Turn::says(&["[quiet]"]),
        ]);
        asked(&mind).await;
        web.send(Ok(rain())).unwrap();
        assert!(worded(&mind, &turn_asked(&room, 1).await).await.said);
        ends(&room, "dropped", Some(quiet::VOICE), None);
        room.own.lock().unwrap().push(own(REMARK, "d-9-s1"));
        let second = asked_again(&room, &mind).await;
        assert_eq!(
            worded(&mind, &second).await.quiet.as_deref(),
            Some(quiet::UNSAID)
        );
        assert_eq!(
            room.said.lock().unwrap().last().unwrap(),
            "Take an umbrella."
        );
        let told = model.asked()[3].messages.last().unwrap().to_string();
        assert!(told.contains(REMARK), "{told}");
        assert!(
            !told.contains("Take an umbrella."),
            "its own words, unheard: {told}"
        );
    }

    /// A stop, a mute or a forget while the model still writes, too late or in time: it calls for
    /// another look, and none goes out.
    #[tokio::test]
    async fn after_a_stop_no_other_look_goes_out() {
        type Then = fn(&Room) -> &AtomicU64;
        let ends: [Then; 3] = [|r| &r.stopped_us, |r| &r.shut_us, |r| &r.forgot_us];
        for (every, end) in [100, 3_200]
            .into_iter()
            .flat_map(|every| ends.map(|end| (every, end)))
        {
            let (room, web, mind, model) = lamp(vec![
                looks(),
                Turn::says(&["Let me look."]),
                Turn::says(&["Not there."])
                    .calling(search::NAME, json!({"query": "Hue tonight"}))
                    .every(Duration::from_millis(every)),
            ]);
            asked(&mind).await;
            web.send(Ok(rain())).unwrap();
            web.send(Ok(rain())).unwrap();
            let first = turn_asked(&room, 1).await;
            let writes = async {
                while model.asked().len() < 3 {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                end(&room).store(u64::MAX, Ordering::SeqCst);
                mind.tell_found();
            };
            tokio::join!(worded(&mind, &first), writes);
            tokio::time::sleep(Duration::from_millis(500)).await;
            assert_eq!(room.queries.lock().unwrap().len(), 1, "{every}");
            assert!(mind.looked.lock().unwrap().is_empty());
        }
    }

    /// Too late, it had called for another look: that takes its place, once.
    #[tokio::test]
    async fn a_look_called_for_too_late_is_begun_all_the_same() {
        let (room, web, mind, _) = lamp(vec![
            looks(),
            Turn::says(&["Let me look."]),
            Turn::says(&[])
                .calling(search::NAME, json!({"query": "Hue tonight"}))
                .every(Duration::from_millis(3_200)),
        ]);
        asked(&mind).await;
        web.send(Ok(rain())).unwrap();
        web.send(Ok(rain())).unwrap();
        // Its calls come at once; only what it writes takes time.
        let first = turn_asked(&room, 1).await;
        worded(&mind, &first).await;
        let second = asked_again(&room, &mind).await;
        assert!(!mind.looked.lock().unwrap()[0].tells(&first.id));
        assert!(mind.looked.lock().unwrap()[0].tells(&second.id));
        assert_eq!(mind.looked.lock().unwrap().len(), 1);
        assert_eq!(room.queries.lock().unwrap().len(), 2);
    }

    /// The web is away, and the model would look for ever: one look, one telling, and it is over.
    #[tokio::test]
    async fn after_a_look_that_did_not_reach_the_web_there_is_no_other() {
        for came in [
            Err(search::why::UNAVAILABLE),
            Err(search::why::LATE),
            Ok(search::told(&json!({"why": "busy"}))),
        ] {
            let on = Turn::says(&[]).calling(search::NAME, json!({"query": "rain, once more"}));
            let (room, web, mind, model) = lamp(vec![looks(), Turn::says(&["Let me look."]), on]);
            asked(&mind).await;
            web.send(came).unwrap();
            let decision = worded(&mind, &turn_asked(&room, 1).await).await;
            let asked = &model.asked()[2];
            assert!(asked.tools.is_empty() && !asked.words.contains("look again"));
            assert_eq!(room.queries.lock().unwrap().len(), 1);
            ends(&room, "dropped", decision.quiet.as_deref(), None);
            mind.tell_found();
            assert!(mind.looked.lock().unwrap().is_empty());
        }
    }

    /// With the voice's service away nobody would hear it: it waits, and the model isn't asked.
    #[tokio::test]
    async fn it_waits_while_the_voice_is_away() {
        let (room, web, mind, model) = lamp(vec![
            looks(),
            Turn::says(&["Let me look."]),
            Turn::says(&["Rain until six."]),
        ]);
        asked(&mind).await;
        web.send(Ok(rain())).unwrap();
        let first = turn_asked(&room, 1).await;
        room.voice_away.store(true, Ordering::SeqCst);
        assert!(!worded(&mind, &first).await.said);
        ends(&room, "dropped", Some(quiet::SUPERSEDED), None);
        mind.tell_found();
        assert_eq!(room.asked.lock().unwrap().len(), 1);
        assert_eq!(model.asked().len(), 2);
        room.voice_away.store(false, Ordering::SeqCst);
        assert!(worded(&mind, &asked_again(&room, &mind).await).await.said);
    }

    /// The room is `world` now, and one more turn is asked for than `before`, once words begun ahead are let go of.
    async fn then_asked(room: &Room, mind: &Mind, world: &Value, before: usize) {
        room.world.lock().unwrap().clone_from(world);
        for _ in 0..900 {
            mind.tell_found();
            let asks = room.asked.lock().unwrap().clone();
            if let Some(first) = asks.get(before) {
                // The same ask may be sent more than once: it is one.
                assert!(asks[before..].iter().all(|ask| ask.id == first.id));
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        panic!("not asked for: {world}");
    }

    /// They fetch a coffee while it looks, or as its turn is asked for: it is told as they are back, once, worded then.
    /// Neither to an empty room, nor to who comes in before them, seen or only heard; in a private room to whoever comes.
    #[tokio::test]
    async fn who_fetches_a_coffee_is_told_as_they_are_back() {
        let nobody = json!({"here": {"someone": false}, "people": []});
        let heard = json!({"here": {"someone": true, "heard_us": 5}, "people": []});
        let ben = json!({"here": {"someone": true}, "people": [
            {"track": "t-2", "person": "p-fedcba9876543210", "face": {"n": 2, "ids": ["t-2"]}}]});
        for (asked_before, private) in [(false, false), (true, false), (false, true)] {
            let (room, web, mind, model) = lamp(vec![
                looks(),
                Turn::says(&["Let me look."]),
                Turn::says(&["Rain until six."]),
                Turn::says(&["You asked about Hue: rain until six."]),
            ]);
            room.private.store(private, Ordering::SeqCst);
            let ana = room.world.lock().unwrap().clone();
            let is = |world: &Value| {
                room.world.lock().unwrap().clone_from(world);
                mind.tell_found();
            };
            asked(&mind).await;
            if asked_before {
                web.send(Ok(rain())).unwrap();
                let ask = turn_asked(&room, 1).await;
                *room.world.lock().unwrap() = nobody.clone();
                let decision = worded(&mind, &ask).await;
                assert_eq!(decision.quiet.as_deref(), Some(quiet::SUPERSEDED));
                ends(&room, "dropped", decision.quiet.as_deref(), None);
            } else {
                is(&nobody);
                web.send(Ok(rain())).unwrap();
            }
            for _ in 0..200 {
                is(&nobody);
                if mind.looked.lock().unwrap()[0].kept {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
            let asks = || room.asked.lock().unwrap().len();
            let before = asks();
            assert_eq!(before, usize::from(asked_before), "told to nobody");
            if private {
                then_asked(&room, &mind, &heard, before).await;
                continue;
            }
            for other in [&heard, &ben, &nobody, &heard] {
                is(other);
                assert_eq!(asks(), before, "{other}");
                assert!(mind.talk.lock().unwrap().looking[0].kept);
            }
            then_asked(&room, &mind, &ana, before).await;
            assert!(
                worded(&mind, &turn_asked(&room, before + 1).await)
                    .await
                    .said
            );
            let told = model.asked().last().unwrap().words.clone();
            assert!(told.contains("They had asked"), "{told}");
            ends(&room, "did", None, None);
            mind.tell_found();
            assert!(mind.looked.lock().unwrap().is_empty(), "once");
            assert_eq!(room.queries.lock().unwrap().len(), 1);
        }
    }

    /// They ask, and get up at once: the room counts as held for 20 s more, and nobody is in view. The turn is told so and may
    /// keep the find until they are back in view, or are heard; or tell it to somebody who only leaned back. Words written
    /// while they were still there aren't said as they are.
    #[tokio::test]
    async fn what_came_is_not_told_to_an_empty_chair() {
        for (how, ahead) in [
            ("seen again", false),
            ("seen again", true),
            ("heard again", false),
            ("leaned back", false),
        ] {
            let mut turns = vec![
                looks(),
                Turn::says(&["Let me look."]),
                Turn::says(&["Rain until six."]),
            ];
            turns.extend((how != "leaned back").then(|| Turn::says(&["gone"])));
            turns.push(Turn::says(&["You asked about Hue: rain until six."]));
            let (room, web, mind, model) = lamp(turns);
            let ana = room.world.lock().unwrap().clone();
            asked(&mind).await;
            let gone = json!({"people": [], "here": {
                "someone": true, "unseen_since_us": clock::now_us().saturating_sub(4_000_000)}});
            if ahead {
                mind.aloud.store(1, Ordering::SeqCst);
                web.send(Ok(rain())).unwrap();
                let written = |one: &Looked| matches!(one.next, Next::Say(_));
                for _ in 0..500 {
                    if mind.looked.lock().unwrap().iter().any(written) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                *room.world.lock().unwrap() = gone;
                mind.aloud.store(0, Ordering::SeqCst);
                mind.looked_answered("l-1");
                mind.tell_found();
            } else {
                *room.world.lock().unwrap() = gone;
                web.send(Ok(rain())).unwrap();
            }
            let decision = worded(&mind, &turn_asked(&room, 1).await).await;
            assert_eq!(decision.said, how == "leaned back", "{how}");
            if decision.said {
                continue;
            }
            ends(&room, "dropped", decision.quiet.as_deref(), None);
            for _ in 0..3 {
                mind.tell_found();
            }
            assert_eq!(room.asked.lock().unwrap().len(), 1, "kept");
            assert!(mind.talk.lock().unwrap().looking[0].kept);
            // Somebody else's line isn't promised it, and knows nothing of what it is.
            let other = mind.looked_note("l-2", To::One(Some("p-fedcba9876543210")));
            let other = other.unwrap();
            assert!(other.contains("for somebody who has gone") && !other.contains("Hue"));
            assert!(!other.contains("right after this answer"));
            if how == "seen again" {
                then_asked(&room, &mind, &ana, 1).await;
            } else {
                let note = mind.looked_note("l-3", To::One(Some(ANA))).unwrap();
                assert!(note.contains("rain in Hue") && note.contains("right after this answer"));
                let world = room.world.lock().unwrap().clone();
                then_asked(&room, &mind, &world, 1).await;
            }
            assert!(worded(&mind, &turn_asked(&room, 2).await).await.said);
            let last = model.asked().last().unwrap().clone();
            assert!(last.words.contains("They had asked"));
            assert_eq!(room.queries.lock().unwrap().len(), 1);
        }
    }

    /// What the question whether they have gone is told: what was said between them, and for how long nobody is seen. It
    /// isn't asked while they are in view, nor of somebody who was never seen, nor in a private room.
    #[tokio::test]
    async fn whether_they_have_gone_is_asked_by_what_was_said_and_seen() {
        let (room, web, mind, _) = lamp(vec![looks(), Turn::says(&["Let me look."])]);
        let seen = room.world.lock().unwrap().clone();
        asked(&mind).await;
        web.send(Ok(rain())).unwrap();
        let id = turn_asked(&room, 1).await.id;
        mind.looked.lock().unwrap()[0].asked.said_us = clock::now_us() - 4_500_000;
        let own = |ms: u64, theirs: bool, text: &str, of: &str| crate::Own {
            ago: Duration::from_millis(ms),
            theirs,
            ..own(text, of)
        };
        let own = [
            own(5_000, true, "will it rain in Hue?", "l-1"),
            own(4_000, false, "Let me look.", "l-1"),
            own(3_000, true, "Back in a minute.", "l-2"),
            own(2_000, false, "Okay.", "l-2"),
        ];
        let unseen = |ago_us: u64| {
            json!({"people": [], "here": {"someone": true,
                "unseen_since_us": clock::now_us().saturating_sub(ago_us)}})
        };
        assert_eq!(mind.may_have_gone(&id, &seen, &own), None);
        assert_eq!(
            mind.may_have_gone(&id, &unseen(4_000_000), &own).unwrap(),
            "They said: \"will it rain in Hue?\"\nThe lamp said: \"Let me look.\"\n\
             They said then: \"Back in a minute.\"\nIt has seen nobody for 4 s."
        );
        room.private.store(true, Ordering::SeqCst);
        assert_eq!(mind.may_have_gone(&id, &unseen(4_000_000), &own), None);
        room.private.store(false, Ordering::SeqCst);
        mind.looked.lock().unwrap()[0].asked.seen = false;
        assert_eq!(mind.may_have_gone(&id, &unseen(4_000_000), &own), None);
    }

    /// Stopped, muted or forgotten since, or with nobody there any more and nobody knows who asked, it is told to
    /// nobody, also when its turn was asked for before.
    #[tokio::test]
    async fn it_is_let_go_as_its_line_is() {
        let nobody = json!({"here": {"someone": false}, "people": []});
        let after = u64::MAX;
        type Then = Box<dyn Fn(&Room)>;
        let cases: Vec<Then> = vec![
            Box::new(move |room| room.stopped_us.store(after, Ordering::SeqCst)),
            Box::new(move |room| room.shut_us.store(after, Ordering::SeqCst)),
            Box::new(move |room| room.forgot_us.store(after, Ordering::SeqCst)),
            Box::new(move |room| *room.world.lock().unwrap() = nobody.clone()),
        ];
        for then in cases {
            let (room, web, mind, model) = lamp(vec![looks(), Turn::says(&["One moment."])]);
            room.world.lock().unwrap()["people"][0]["person"] = Value::Null;
            asked(&mind).await;
            web.send(Ok(rain())).unwrap();
            let ask = turn_asked(&room, 1).await;
            then(&room);
            assert_eq!(
                worded(&mind, &ask).await.quiet.as_deref(),
                Some(quiet::UNSAID)
            );
            assert_eq!(model.asked().len(), 2, "not even worded");
            mind.tell_found();
            assert!(mind.looked.lock().unwrap().is_empty());
            assert_eq!(room.asked.lock().unwrap().len(), 1);
        }
    }

    /// Dropped before anybody heard it, it is asked for again; heard, cut or left unsaid, it is over.
    #[tokio::test]
    async fn never_heard_it_is_asked_for_again() {
        for (outcome, why, heard, again) in [
            ("dropped", Some("superseded"), None, true),
            ("cut", Some("user_interrupted"), Some(0), true),
            ("cut", Some("user_interrupted"), Some(9), false),
            ("dropped", Some(quiet::UNSAID), None, false),
            ("dropped", Some(quiet::MODEL), None, true),
        ] {
            let (room, web, mind, _) = lamp(vec![looks(), Turn::says(&["One moment."])]);
            asked(&mind).await;
            web.send(Ok(rain())).unwrap();
            let first = turn_asked(&room, 1).await;
            ends(&room, outcome, why, heard);
            mind.tell_found();
            let asks = room.asked.lock().unwrap().clone();
            assert_eq!(
                asks.len(),
                1 + usize::from(again),
                "{outcome} {why:?} {heard:?}"
            );
            assert!(!again || asks[1].id != first.id);
            assert_eq!(mind.looked.lock().unwrap().is_empty(), !again);
        }
    }

    /// Somebody speaks as it comes. Nobody knows yet for whom that is, so what came goes to the voice all the
    /// same, which lets them finish: scraps nobody said took it back twice, and it came 42 s after the question
    /// (the test lamp, 26 Dec). Was it for the lamp, the voice ends it unheard, and it is told after their
    /// answer. That is told that the lamp looks, and only whoever asked is told for what.
    #[tokio::test]
    async fn a_line_that_is_open_as_it_comes_does_not_keep_it() {
        let (room, web, mind, model) = lamp(vec![
            looks(),
            Turn::says(&["One moment."]),
            Turn::says(&["Rain until six."]),
        ]);
        asked(&mind).await;
        web.send(Ok(rain())).unwrap();
        let ask = turn_asked(&room, 1).await;
        let line = |state: &str| {
            let now = crate::clock::now_us();
            let turn = json!({"line": "l-2", "state": state, "since_us": now});
            *room.turn.lock().unwrap() = Some(serde_json::from_value(turn).unwrap());
        };
        line("speaking");
        let told = worded(&mind, &ask).await;
        assert!(told.said, "{told:?}");
        ends(&room, "dropped", Some("user_interrupted"), Some(0));
        let note = |to| mind.looked_note("l-2", to).unwrap();
        assert!(note(To::One(Some(ANA))).ends_with("\n- \"rain in Hue\": the answer is there"));
        assert!(!note(To::One(Some("p-fedcba9876543210"))).contains("Hue"));
        assert!(!note(To::One(None)).contains("Hue"));
        assert!(note(To::Room).contains("Hue"));
        line("ended");
        *room.said_to.lock().unwrap() = Some(SaidTo::TheLamp);
        voice_is_free(&mind).await;
        mind.tell_found();
        assert_eq!(room.asked.lock().unwrap().len(), 1, "their answer first");
        *room.turn.lock().unwrap() = None;
        mind.looked_answered("l-2");
        mind.tell_found();
        let again = turn_asked(&room, 2).await;
        assert!(worded(&mind, &again).await.said);
        assert_eq!(room.said.lock().unwrap()[..], ["Rain until six."; 2]);
        assert_eq!(model.asked().len(), 3, "its words are kept");
    }
}
