//! The list kept on the lamp (contract 0.100): when nobody is talking and there's something new,
//! the talk `pai-memory` journalled since the last list and today's notes go to the engine
//! ([`crate::list`]) with the list as it is, and the new list replaces the `learned` page. Each
//! person memory knows has a list of their own, made from their own lines alone, wherever they stand
//! (contract 0.239); all that stands with the room, and the notes, go on the room's. This
//! module is the part with no bus and no model: when to learn ([`due`]), what's new, and the
//! pages read back ([`listed`], [`noted`]).
use pai_msgs::memory_page;
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};

/// Nobody has spoken for this long, by any line heard: the list is made only then, so it never
/// holds up a reply.
pub const QUIET_US: u64 = 60_000_000;
/// The least time between two lists.
pub const EVERY_US: u64 = 300_000_000;
/// Exchanges asked of memory at once (`said_after`'s most).
pub const PAGE_LIMIT: u64 = 100;
/// The most asks for exchanges in one list.
pub const MOST_PAGES: usize = 64;
/// The most lines of talk one list reads after the first: all that's new, a conversation
/// at a time ([`Talk::batches`]), each asked with the list the one before made (Reviewer 4 on
/// #12783: a busy day must not lose its oldest lines).
pub const MOST_LINES: usize = MOST_PAGES * PAGE_LIMIT as usize;
/// The most lines of talk the first list after a start reads: the newest. What came before was
/// read by the lists made before the start, which the `learned` page holds.
pub const FIRST_LINES: usize = crate::list::MOST_NEW;
/// The scope the room's talk is journalled under, as memory names it.
const ROOM: &str = "everyone";
/// Two lines further apart than this are two conversations.
pub const TALK_GAP_MS: u64 = 300_000;
/// The most lines of one batch: a longer conversation goes in several. Small ones are learned
/// better: in batches of about 60 lines the same evening gave 15 to 16 right answers of 23,
/// against 19 to 20 with one conversation each (core-loop-m2 on #12464, 24 Dec, 01:0x).
pub const MOST_BATCH: usize = 40;

/// After this many rounds that got no further, a conversation with no list is passed over, so one
/// the model never answers doesn't hold up all the talk after it.
pub const STUCK_ROUNDS: u32 = 2;
/// The most conversations passed over in one round: with the model out of reach none is answered,
/// and each costs its whole wait.
pub const MOST_PASSED: usize = 3;

/// Whether to make the list now: quiet for [`QUIET_US`] since the last line heard (or none heard
/// since the start), and [`EVERY_US`] since the last try (or none yet).
pub fn due(now_us: u64, last_line_us: Option<u64>, last_try_us: Option<u64>) -> bool {
    last_line_us.is_none_or(|at| now_us.saturating_sub(at) >= QUIET_US)
        && last_try_us.is_none_or(|at| now_us.saturating_sub(at) >= EVERY_US)
}

/// The list on the `learned` page as memory wrote it: each `- ` line's text.
pub fn listed(page: &str) -> Vec<String> {
    page.lines()
        .filter_map(|line| line.strip_prefix("- "))
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Today's page's notes, oldest first, as memory wrote them (`- HH:MM what`): each as a note for
/// the engine, `{at: "DAY HH:MM", text}`.
pub fn noted(day: &str, page: &str) -> Vec<Value> {
    page.lines()
        .filter_map(|line| line.strip_prefix("- "))
        .filter_map(|line| {
            let (time, text) = line.split_once(' ')?;
            let text = text.trim();
            let timed = time.len() == 5 && time.as_bytes()[2] == b':';
            (timed && !text.is_empty())
                .then(|| json!({"at": format!("{day} {time}"), "text": text}))
        })
        .collect()
}

/// Where one list left off: the last exchange read, and how many of which day's notes.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Seen {
    /// The id of the newest exchange the last list read; 0 before the first.
    pub after: u64,
    /// The day of the notes read, as memory's page names it.
    pub day: Option<String>,
    /// How many of that day's notes were read.
    pub notes: usize,
}

impl Seen {
    /// The notes of `day`'s page not read yet: all of a new day's.
    pub fn new_notes(&self, day: &str, notes: Vec<Value>) -> Vec<Value> {
        let from = if self.day.as_deref() == Some(day) {
            self.notes.min(notes.len())
        } else {
            0
        };
        notes.into_iter().skip(from).collect()
    }
}

/// The exchanges read from memory's pages of `said_after`, the newest `keep` of them kept,
/// and the newest id read.
#[derive(Debug)]
pub struct Talk {
    pub lines: VecDeque<Value>,
    pub newest: u64,
    keep: usize,
}

impl Talk {
    /// The talk after exchange `after`, its newest `keep` lines kept.
    pub fn after(after: u64, keep: usize) -> Self {
        Self {
            lines: VecDeque::new(),
            newest: after,
            keep: keep.max(1),
        }
    }

    /// The lines in batches, oldest first: one conversation each ([`TALK_GAP_MS`]), of at most
    /// [`MOST_BATCH`] lines.
    pub fn batches(&self) -> Vec<Vec<Value>> {
        let mut batches: Vec<Vec<Value>> = Vec::new();
        let mut before = None;
        for line in &self.lines {
            let at = line["at_unix_ms"].as_u64();
            let apart =
                matches!((before, at), (Some(before), Some(at)) if at > before + TALK_GAP_MS);
            before = at.or(before);
            match batches.last_mut() {
                Some(batch) if !apart && batch.len() < MOST_BATCH => batch.push(line.clone()),
                _ => batches.push(vec![line.clone()]),
            }
        }
        batches
    }

    /// Takes one answer of `said_after`: its exchanges, and whether there are more.
    pub fn take(&mut self, answer: &Value) -> Result<bool, String> {
        let exchanges = answer["exchanges"]
            .as_array()
            .ok_or("memory's answer has no exchanges")?;
        for exchange in exchanges {
            let id = exchange["id"].as_u64().ok_or("an exchange has no id")?;
            self.newest = self.newest.max(id);
            if self.lines.len() == self.keep {
                self.lines.pop_front();
            }
            self.lines.push_back(exchange.clone());
        }
        Ok(answer["more"] == true && !exchanges.is_empty())
    }
}

/// Whether the engine's `new` list is taken in place of `old`: not an empty one while there is
/// a list, since one bad answer must never empty it (Reviewer 4 on #12783). A forget that takes
/// the list removes the page in `pai-memory` itself.
pub fn taken(old: &[String], new: &[String]) -> bool {
    !new.is_empty() || old.is_empty()
}

/// The engine's input: `now`, the list, a batch of talk (each line's time told by `told`) and the
/// notes.
pub fn input(
    now: Option<String>,
    list: &[String],
    talk: &[Value],
    told: impl Fn(u64) -> Option<String>,
    notes: Vec<Value>,
) -> Value {
    let talk: Vec<Value> = talk
        .iter()
        .map(|exchange| {
            let mut line = json!({"heard": exchange["heard"], "said": exchange["said"]});
            if let Some(at) = exchange["at_unix_ms"].as_u64().and_then(&told) {
                line["at"] = json!(at);
            }
            line
        })
        .collect();
    let mut input = json!({"list": list, "talk": talk, "notes": notes});
    if let Some(now) = now {
        input["now"] = json!(now);
    }
    input
}

/// What a round reads and writes, given by the program: memory's three services and the engine.
pub trait World {
    /// `memory/recall`.
    fn recall(&mut self, body: Value) -> Result<Value, String>;
    /// `memory/remember`.
    fn remember(&mut self, body: Value) -> Result<Value, String>;
    /// `memory/page`.
    fn page(&mut self, body: Value) -> Result<Value, String>;
    /// The engine's list from `input` ([`crate::list`]).
    fn engine(&mut self, input: &Value) -> Result<Vec<String>, String>;
    /// Now, and an exchange's time, told where the lamp stands.
    fn told(&self, at_unix_ms: Option<u64>) -> Option<String>;
}

/// What one round did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Made {
    pub entries: usize,
    pub lines: usize,
    pub notes: usize,
}

/// The learner between rounds: memory's mark of the lists, and where each was left, by the scope its
/// talk is journalled under.
#[derive(Debug, Default)]
pub struct Learner {
    mark: Option<u64>,
    each: BTreeMap<String, Place>,
}

/// One list between rounds: the room's, or one person's.
#[derive(Debug, Default)]
struct Place {
    seen: Seen,
    /// Rounds in a row that failed before any new conversation was learned.
    stuck: u32,
}

impl Learner {
    /// One round for each list: the room's, and that of each person memory has a scope for. One
    /// that fails holds up no other. None when nothing is new on any.
    ///
    /// Memory's mark of the lists is taken first. Another than the last means something was
    /// forgotten, and the list it was on with it (or that memory started again): the talk that's
    /// left is read as at a start. Memory refuses a list whose mark no longer stands.
    pub fn round(&mut self, world: &mut impl World) -> Result<Option<Made>, String> {
        let begun = world.remember(json!({"op": "learned", "begin": true}))?;
        let mark = begun["from"].as_u64().ok_or("memory gave no mark")?;
        if self.mark != Some(mark) {
            self.mark = Some(mark);
            for place in self.each.values_mut() {
                place.seen = Seen::default();
            }
        }
        let said = world.recall(json!({"op": "said_by", "back": FIRST_LINES}))?;
        let mut start: BTreeMap<&str, u64> = said["said"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(scope, _)| memory_page::person_id(scope))
            .filter_map(|(scope, after)| Some((scope.as_str(), after.as_u64()?)))
            .collect();
        // The room's has the notes too, so it is read when nobody spoke.
        start.entry(ROOM).or_default();
        let (mut all, mut why) = (None::<Made>, None);
        for (scope, start) in start {
            let place = self.each.entry(scope.to_owned()).or_default();
            match place.round(world, mark, scope, start) {
                Ok(None) => {}
                Ok(Some(made)) => {
                    let all = all.get_or_insert_default();
                    all.entries += made.entries;
                    all.lines += made.lines;
                    all.notes += made.notes;
                }
                Err(no) => why = why.or(Some(no)),
            }
        }
        match why {
            Some(why) => Err(why),
            None => Ok(all),
        }
    }
}

impl Place {
    /// What's new since the last, a conversation at a time, each list written before the next
    /// conversation is read, so one that fails loses none before it. None when nothing is new.
    /// The newest lines of `scope`, all that a first list reads, come after `start`.
    ///
    /// A conversation with no list is asked again the next round. After [`STUCK_ROUNDS`] it's
    /// passed over, but only once a later one is answered: while the model is out of reach
    /// nothing is lost.
    fn round(
        &mut self,
        world: &mut impl World,
        mark: u64,
        scope: &str,
        start: u64,
    ) -> Result<Option<Made>, String> {
        let before = self.seen.after;
        let made = self.learn(world, mark, scope, start);
        self.stuck = if made.is_err() && self.seen.after == before {
            self.stuck.saturating_add(1)
        } else {
            0
        };
        made
    }

    fn learn(
        &mut self,
        world: &mut impl World,
        mark: u64,
        scope: &str,
        start: u64,
    ) -> Result<Option<Made>, String> {
        let person = (scope != ROOM).then_some(scope);
        let mut talk = if self.seen.after == 0 {
            // Near the newest, never through the whole store.
            Talk::after(start, FIRST_LINES)
        } else {
            Talk::after(self.seen.after, MOST_LINES)
        };
        for _ in 0..MOST_PAGES {
            let mut ask = json!({"op": "said_after", "after": talk.newest,
                                 "limit": PAGE_LIMIT});
            if let Some(person) = person {
                ask["person"] = json!(person);
            }
            let answer = world.recall(ask)?;
            if !talk.take(&answer)? {
                break;
            }
        }
        // The day's notes are nobody's own, so only the room's list is made from them.
        let (day, notes) = if person.is_none() {
            let today = world.page(memory_page::Page::Today.ask())?;
            let day = today["day"].as_str().unwrap_or_default().to_owned();
            let notes = noted(&day, today["text"].as_str().unwrap_or_default());
            (day, notes)
        } else {
            (String::new(), Vec::new())
        };
        let count = notes.len();
        let new_notes = self.seen.new_notes(&day, notes);
        if talk.lines.is_empty() && new_notes.is_empty() {
            return Ok(None);
        }
        let page = person.map_or(memory_page::Page::Learned, |id| {
            memory_page::Page::LearnedOf(id.to_owned())
        });
        let learned = world.page(page.ask())?;
        let mut list = listed(learned["text"].as_str().unwrap_or_default());
        let mut made = Made {
            entries: list.len(),
            lines: talk.lines.len(),
            notes: new_notes.len(),
        };
        // Each batch with the list the one before made; the notes with the last.
        let mut batches = talk.batches();
        if batches.is_empty() {
            batches.push(Vec::new());
        }
        let last = batches.len() - 1;
        let (mut passed, mut why) = (0, None);
        for (n, batch) in batches.iter().enumerate() {
            let input = input(
                world.told(None),
                &list,
                batch,
                |at| world.told(Some(at)),
                if n == last {
                    new_notes.clone()
                } else {
                    Vec::new()
                },
            );
            let new = match world.engine(&input) {
                Ok(new) if taken(&list, &new) => new,
                no => {
                    let no = no.err().unwrap_or_else(|| {
                        "the model gave an empty list: the list as it was is kept".into()
                    });
                    passed += 1;
                    if self.stuck < STUCK_ROUNDS || passed > MOST_PASSED {
                        return Err(no);
                    }
                    why = Some(no);
                    continue;
                }
            };
            why = None;
            let mut kept = json!({"op": "learned", "from": mark, "list": new});
            if let Some(person) = person {
                kept["person"] = json!(person);
            }
            world.remember(kept)?;
            list = new;
            made.entries = list.len();
            if let Some(id) = batch.last().and_then(|line| line["id"].as_u64()) {
                self.seen.after = id;
            }
        }
        // The last one had no list: it, and the notes with it, are asked again.
        if let Some(why) = why {
            return Err(why);
        }
        self.seen.day = Some(day);
        self.seen.notes = count;
        Ok(Some(made))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Memory and an engine of this test's own: the engine's list is every line's words.
    #[derive(Default)]
    struct Desk {
        talk: Vec<(u64, &'static str)>,
        list: Vec<String>,
        /// What Ana said, and their list.
        ana: Vec<(u64, &'static str)>,
        anas: Vec<String>,
        mark: u64,
        asked: usize,
        read: Vec<u64>,
        fails_on: Option<&'static str>,
        out: bool,
        forgets_on: Option<&'static str>,
        notes: &'static str,
    }

    const ANA: &str = "p-0123456789abcdef";

    impl Desk {
        fn forget(&mut self, words: &str) {
            self.talk.retain(|(_, line)| *line != words);
            self.list.clear();
            self.mark += 1;
        }
    }

    impl World for Desk {
        fn recall(&mut self, body: Value) -> Result<Value, String> {
            if body["op"] == "said_by" {
                let back = body["back"].as_u64().unwrap() as usize;
                let start = |talk: &[(u64, &str)]| {
                    let before = talk.len().checked_sub(back + 1);
                    before.map_or(0, |n| talk[n].0)
                };
                let mut said = json!({"everyone": start(&self.talk)});
                if !self.ana.is_empty() {
                    said[ANA] = json!(start(&self.ana));
                }
                return Ok(json!({"ok": true, "said": said}));
            }
            assert_eq!(body["op"], "said_after");
            let theirs = body["person"] == ANA;
            assert!(theirs || body.get("person").is_none());
            let after = body["after"].as_u64().unwrap();
            self.read.push(after);
            let talk = if theirs { &self.ana } else { &self.talk };
            let exchanges: Vec<Value> = talk
                .iter()
                .filter(|(id, _)| *id > after)
                .map(|(id, heard)| {
                    // Each line ten minutes on: a conversation of its own.
                    json!({"id": id, "at_unix_ms": id * 600_000, "heard": heard, "said": ""})
                })
                .collect();
            Ok(json!({"ok": true, "exchanges": exchanges, "more": false}))
        }
        fn remember(&mut self, body: Value) -> Result<Value, String> {
            if body["begin"] == true {
                return Ok(json!({"ok": true, "from": self.mark}));
            }
            if body["from"] != self.mark {
                return Err("forgotten".into());
            }
            let list = serde_json::from_value(body["list"].clone()).unwrap();
            if body["person"] == ANA {
                self.anas = list;
            } else {
                self.list = list;
            }
            Ok(json!({"ok": true}))
        }
        fn page(&mut self, body: Value) -> Result<Value, String> {
            let list = if body["who"] == ANA {
                &self.anas
            } else {
                &self.list
            };
            Ok(match body["page"].as_str() {
                Some("learned") => json!({"text": list.iter()
                    .map(|entry| format!("- {entry}\n")).collect::<String>()}),
                _ => json!({"day": "2026-12-24", "text": self.notes}),
            })
        }
        fn engine(&mut self, input: &Value) -> Result<Vec<String>, String> {
            self.asked += 1;
            if self.out {
                return Err("out of reach".into());
            }
            let mut list: Vec<String> = serde_json::from_value(input["list"].clone()).unwrap();
            for note in input["notes"].as_array().unwrap() {
                list.push(note["text"].as_str().unwrap().to_owned());
            }
            for line in input["talk"].as_array().unwrap() {
                let heard = line["heard"].as_str().unwrap();
                if self.fails_on == Some(heard) {
                    return Err("no answer".into());
                }
                if self.forgets_on == Some(heard) {
                    self.forgets_on = None;
                    self.forget(heard);
                }
                list.push(heard.to_owned());
            }
            Ok(list)
        }
        fn told(&self, _: Option<u64>) -> Option<String> {
            None
        }
    }

    fn desk() -> Desk {
        Desk {
            talk: vec![(1, "dog"), (2, "job"), (3, "party")],
            ..Desk::default()
        }
    }

    #[test]
    fn after_a_forget_the_list_is_made_again_from_the_talk_thats_left() {
        let (mut desk, mut learner) = (desk(), Learner::default());
        let made = learner.round(&mut desk).unwrap().unwrap();
        assert_eq!((made.entries, made.lines), (3, 3));
        assert_eq!(learner.round(&mut desk), Ok(None), "nothing new");
        desk.forget("party");
        learner.round(&mut desk).unwrap().unwrap();
        assert_eq!(desk.list, ["dog", "job"], "all but what was forgotten");
        assert_eq!(learner.round(&mut desk), Ok(None));
    }

    /// Two people and the room: nothing one said is on another's list, nor a note on a person's.
    #[test]
    fn each_person_has_a_list_of_their_own_words() {
        let (mut desk, mut learner) = (desk(), Learner::default());
        desk.ana = vec![(1, "sister"), (2, "tea")];
        desk.notes = "- 10:00 the window is open\n";
        let made = learner.round(&mut desk).unwrap().unwrap();
        assert_eq!((made.entries, made.lines, made.notes), (6, 5, 1));
        assert_eq!(desk.anas, ["sister", "tea"]);
        assert_eq!(desk.list, ["dog", "job", "the window is open", "party"]);
        assert_eq!(learner.round(&mut desk), Ok(None));
        desk.ana.push((3, "exam"));
        desk.asked = 0;
        learner.round(&mut desk).unwrap().unwrap();
        assert_eq!(desk.anas, ["sister", "tea", "exam"]);
        assert_eq!(desk.asked, 1, "nothing is asked for the room");
    }

    /// The room's never gets an answer: Ana's is made all the same, and the other way round.
    #[test]
    fn a_list_that_fails_holds_up_no_other() {
        for (fails, room, anas) in [("dog", vec![], vec!["tea"]), ("tea", vec!["dog"], vec![])] {
            let (mut desk, mut learner) = (desk(), Learner::default());
            desk.talk.truncate(1);
            desk.ana = vec![(1, "tea")];
            desk.fails_on = Some(fails);
            assert!(learner.round(&mut desk).is_err());
            assert_eq!((&desk.list, &desk.anas), (&strings(&room), &strings(&anas)));
            desk.fails_on = None;
            learner.round(&mut desk).unwrap().unwrap();
            assert_eq!(
                (desk.list, desk.anas),
                (strings(&["dog"]), strings(&["tea"]))
            );
        }
    }

    fn strings(list: &[&str]) -> Vec<String> {
        list.iter().map(|entry| (*entry).to_owned()).collect()
    }

    #[test]
    fn a_list_made_across_a_forget_is_never_kept() {
        let (mut desk, mut learner) = (desk(), Learner::default());
        desk.forgets_on = Some("job");
        assert_eq!(learner.round(&mut desk), Err("forgotten".into()));
        assert!(desk.list.is_empty());
        learner.round(&mut desk).unwrap().unwrap();
        assert_eq!(desk.list, ["dog", "party"]);
    }

    #[test]
    fn a_conversation_that_fails_loses_none_before_it() {
        let (mut desk, mut learner) = (desk(), Learner::default());
        desk.fails_on = Some("party");
        assert!(learner.round(&mut desk).is_err());
        assert_eq!(desk.list, ["dog", "job"]);
        (desk.fails_on, desk.asked) = (None, 0);
        learner.round(&mut desk).unwrap().unwrap();
        assert_eq!(desk.list, ["dog", "job", "party"]);
        assert_eq!(desk.asked, 1, "only the one that failed is asked again");
    }

    #[test]
    fn a_conversation_never_answered_is_passed_over_but_not_while_none_is() {
        let (mut desk, mut learner) = (desk(), Learner::default());
        desk.fails_on = Some("job");
        for _ in 0..STUCK_ROUNDS {
            assert!(learner.round(&mut desk).is_err());
            assert_eq!(desk.list, ["dog"]);
        }
        // The round that learned "dog" got further, so it isn't counted.
        assert!(learner.round(&mut desk).is_err());
        assert!(learner.round(&mut desk).unwrap().is_some());
        assert_eq!(desk.list, ["dog", "party"]);
        assert_eq!(learner.round(&mut desk), Ok(None));
        // The model out of reach for an hour: nothing is passed over.
        desk.talk.extend([(4, "cat"), (5, "tea")]);
        desk.out = true;
        for _ in 0..12 {
            assert!(learner.round(&mut desk).is_err());
        }
        desk.out = false;
        learner.round(&mut desk).unwrap().unwrap();
        assert_eq!(desk.list, ["dog", "party", "cat", "tea"]);
    }

    #[test]
    fn the_first_round_begins_near_the_newest_line() {
        let (mut desk, mut learner) = (desk(), Learner::default());
        desk.talk = (1..=FIRST_LINES as u64).map(|id| (id, "new")).collect();
        desk.talk.splice(0..0, [(0, "long ago")]);
        desk.talk.iter_mut().for_each(|(id, _)| *id += 6_000);
        learner.round(&mut desk).unwrap().unwrap();
        assert_eq!(desk.read, [6_000]);
        assert!(!desk.list.iter().any(|line| line == "long ago"));
    }

    #[test]
    fn it_learns_only_in_a_quiet_and_not_too_often() {
        let minute = 60_000_000;
        assert!(due(10 * minute, None, None), "the first, at once");
        assert!(
            !due(10 * minute, Some(10 * minute - 1), None),
            "someone just spoke"
        );
        assert!(due(10 * minute, Some(9 * minute), None));
        assert!(!due(10 * minute, None, Some(6 * minute)), "tried 4 min ago");
        assert!(due(10 * minute, Some(9 * minute), Some(5 * minute)));
    }

    #[test]
    fn the_pages_are_read_back_as_written() {
        let learned =
            "# What the lamp has learned\n\n- The person is called Sam.\n- \n- Has a dog.\n";
        assert_eq!(listed(learned), ["The person is called Sam.", "Has a dog."]);
        let today = "# 2026-12-24\n\n- 00:12 Sam leaned back\n- 0012 not a note\n- 00:40 \n- 01:05 talk: hello\n";
        assert_eq!(
            noted("2026-12-24", today),
            [
                json!({"at": "2026-12-24 00:12", "text": "Sam leaned back"}),
                json!({"at": "2026-12-24 01:05", "text": "talk: hello"}),
            ]
        );
    }

    #[test]
    fn only_the_notes_not_read_yet_are_new_and_a_new_day_starts_over() {
        let notes = |n: usize| (0..n).map(|k| json!({"text": k})).collect::<Vec<_>>();
        let seen = Seen {
            after: 0,
            day: Some("2026-12-23".into()),
            notes: 3,
        };
        assert_eq!(seen.new_notes("2026-12-23", notes(5)).len(), 2);
        assert_eq!(seen.new_notes("2026-12-23", notes(2)).len(), 0);
        assert_eq!(seen.new_notes("2026-12-24", notes(2)).len(), 2);
    }

    #[test]
    fn an_empty_answer_never_empties_a_list() {
        let list = ["The person is called Sam.".to_owned()];
        assert!(!taken(&list, &[]));
        assert!(taken(&list, &["Has a dog.".to_owned()]));
        assert!(taken(&[], &[]));
    }

    #[test]
    fn a_busy_day_goes_in_batches_and_loses_no_line() {
        let mut talk = Talk::after(0, MOST_LINES);
        let page = json!({"more": false, "exchanges": (1..=450)
            .map(|id| json!({"id": id, "heard": format!("h{id}")}))
            .collect::<Vec<_>>()});
        talk.take(&page).unwrap();
        let batches = talk.batches();
        assert_eq!(
            batches.iter().map(Vec::len).collect::<Vec<_>>(),
            [[40; 11].as_slice(), &[10]].concat()
        );
        assert_eq!(batches[0][0]["id"], 1);
        assert_eq!(batches[11][9]["id"], 450);
    }

    #[test]
    fn each_conversation_is_a_batch_of_its_own() {
        let mut talk = Talk::after(0, MOST_LINES);
        // Three lines, a pause of exactly the gap, one more; then two over a minute past it.
        let minutes = [0, 1, 2, 7, 13, 14];
        let page = json!({"more": false, "exchanges": minutes.iter().enumerate()
            .map(|(n, at)| json!({"id": n + 1, "at_unix_ms": at * 60_000, "heard": "h"}))
            .collect::<Vec<_>>()});
        talk.take(&page).unwrap();
        let sizes: Vec<usize> = talk.batches().iter().map(Vec::len).collect();
        assert_eq!(sizes, [4, 2]);
    }

    #[test]
    fn the_talk_keeps_its_newest_lines_and_the_newest_id() {
        let mut talk = Talk::after(0, FIRST_LINES);
        let page = |from: u64, n: u64, more: bool| {
            json!({"ok": true, "more": more, "exchanges": (from..from + n)
                .map(|id| json!({"id": id, "at_unix_ms": id, "heard": format!("h{id}"), "said": ""}))
                .collect::<Vec<_>>()})
        };
        assert!(talk.take(&page(1, 150, true)).unwrap());
        assert!(!talk.take(&page(151, 100, false)).unwrap());
        assert_eq!(talk.lines.len(), crate::list::MOST_NEW);
        assert_eq!(talk.lines[0]["id"], 51);
        assert_eq!(talk.newest, 250);
        assert!(!talk.take(&json!({"exchanges": [], "more": true})).unwrap());
        assert!(talk.take(&json!({"ok": true})).is_err());
        let input = input(
            Some("now".into()),
            &["The person is called Sam.".to_owned()],
            &talk.batches()[4],
            |at| (at == 250).then(|| "late".to_owned()),
            vec![json!({"text": "a note"})],
        );
        assert_eq!(input["now"], "now");
        assert_eq!(input["list"][0], "The person is called Sam.");
        assert_eq!(
            input["talk"][39],
            json!({"heard": "h250", "said": "", "at": "late"})
        );
        assert_eq!(input["talk"][0], json!({"heard": "h211", "said": ""}));
        assert_eq!(input["notes"][0]["text"], "a note");
        // What it makes is what the engine takes.
        assert!(crate::list::ask(&input).is_ok());
    }
}
