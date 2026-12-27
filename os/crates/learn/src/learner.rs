//! One list per known speaker. Memory joins lines to the speaker who said them, including lines
//! stored with the room. Unassigned talk belongs to nobody. What the lamp noticed is given beside the talk of its day,
//! and only where the world says that they were alone there.
//! Each quiet round updates the lists independently through memory (contract 0.239).
use pai_msgs::memory_page;
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};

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

/// Start between conversations, once at the first opportunity and then at most
/// every [`EVERY_US`]. The room can still be full of speech.
pub fn due(now_us: u64, between: &crate::BetweenTalks, last_try_us: Option<u64>) -> bool {
    between.now(now_us) && last_try_us.is_none_or(|at| now_us.saturating_sub(at) >= EVERY_US)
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

/// The engine's input: `now`, the list, one person's batch of talk and its local times.
pub fn input(
    now: Option<String>,
    list: &[String],
    talk: &[Value],
    notes: &[Value],
    told: impl Fn(u64) -> Option<String>,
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

/// What the lamp noticed with them alone there, on the days `from` to `to`: their page's dated lines
/// (`- YYYY-MM-DD text`), as notes.
fn noticed(page: &str, from: &str, to: &str) -> Vec<Value> {
    let lines = page.lines().filter_map(|line| {
        let (day, text) = line.strip_prefix("- ")?.split_once(' ')?;
        let dated = day.len() == 10 && day.as_bytes()[4] == b'-' && day.as_bytes()[7] == b'-';
        (dated && (from..=to).contains(&day)).then(|| json!({"at": day, "text": text}))
    });
    lines.collect()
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
    /// The day of a time where the lamp stands (`YYYY-MM-DD`); none while that isn't known.
    fn day(&self, _at_unix_ms: u64) -> Option<String> {
        None
    }
    /// Now, and an exchange's time, told where the lamp stands.
    fn told(&self, at_unix_ms: Option<u64>) -> Option<String>;
}

/// What one round did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Made {
    pub entries: usize,
    pub lines: usize,
}

/// Memory's mark and each known speaker's place in their own talk.
#[derive(Debug, Default)]
pub struct Learner {
    mark: Option<u64>,
    each: BTreeMap<String, Place>,
}

/// One person's list between rounds.
#[derive(Debug, Default)]
struct Place {
    /// Cache for an idle speaker. The durable position is on their learned page.
    after: u64,
    /// Rounds in a row that failed before any new conversation was learned.
    stuck: u32,
}

impl Learner {
    /// One round for each person memory knows by their own id. One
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
            self.each.clear();
        }
        // With zero lines back, memory returns the newest exchange id for each speaker.
        let said = world.recall(json!({"op": "said_by", "back": 0}))?;
        let latest: BTreeMap<&str, u64> = said["said"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(scope, _)| pai_msgs::known::is_person_id(scope))
            .filter_map(|(scope, after)| Some((scope.as_str(), after.as_u64()?)))
            .collect();
        let (mut all, mut why) = (None::<Made>, None);
        for (scope, newest) in latest {
            let place = self.each.entry(scope.to_owned()).or_default();
            if place.after == newest {
                continue;
            }
            match place.round(world, mark, scope) {
                Ok(None) => {}
                Ok(Some(made)) => {
                    let all = all.get_or_insert_default();
                    all.entries += made.entries;
                    all.lines += made.lines;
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
    ///
    /// A conversation with no list is asked again the next round. After [`STUCK_ROUNDS`] it's
    /// passed over, but only once a later one is answered: while the model is out of reach
    /// nothing is lost.
    fn round(
        &mut self,
        world: &mut impl World,
        mark: u64,
        scope: &str,
    ) -> Result<Option<Made>, String> {
        let before = self.after;
        let made = self.learn(world, mark, scope);
        self.stuck = if made.is_err() && self.after == before {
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
    ) -> Result<Option<Made>, String> {
        // The list and position must come from one snapshot. A legacy page has no
        // position, so every surviving line must have a chance to enter the list.
        let page = world.page(memory_page::Page::LearnedOf(scope.to_owned()).ask())?;
        let after = page["through"].as_u64().unwrap_or_default();
        let mut list = listed(page["text"].as_str().ok_or("memory gave no learned page")?);
        let who = page["who"].as_str();
        let mut talk = Talk::after(after, MOST_LINES);
        for _ in 0..MOST_PAGES {
            let ask = json!({"op": "said_after", "after": talk.newest,
                             "limit": PAGE_LIMIT, "person": scope});
            let answer = world.recall(ask)?;
            if !talk.take(&answer)? {
                break;
            }
        }
        if talk.lines.is_empty() {
            return Ok(None);
        }
        let mut made = Made {
            entries: list.len(),
            lines: talk.lines.len(),
        };
        let theirs = world.page(memory_page::Page::Person(scope.to_owned()).ask())?;
        let theirs = theirs["text"].as_str().unwrap_or_default();
        let (mut passed, mut why) = (0, None);
        for batch in talk.batches() {
            let day = |line: Option<&Value>| world.day(line?["at_unix_ms"].as_u64()?);
            let notes = match (day(batch.first()), day(batch.last())) {
                (Some(from), Some(to)) => noticed(theirs, &from, &to),
                _ => Vec::new(),
            };
            let mut input = input(world.told(None), &list, &batch, &notes, |at| {
                world.told(Some(at))
            });
            // Memory gives the name for this id, or no name on an older build. Keep ids local.
            input["who"] = json!(who);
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
            let through = batch
                .last()
                .and_then(|line| line["id"].as_u64())
                .ok_or("a batch has no last exchange")?;
            world.remember(json!({"op": "learned", "from": mark, "list": new,
                                  "person": scope, "through": through}))?;
            self.after = through;
            list = new;
            made.entries = list.len();
        }
        // The last one had no list: it is asked again.
        if let Some(why) = why {
            return Err(why);
        }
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
        through: BTreeMap<String, u64>,
        asked: usize,
        read: Vec<u64>,
        fails_on: Option<&'static str>,
        out: bool,
        forgets_on: Option<&'static str>,
        /// Ben's page, and the notes the engine was given with each line of his.
        bens: &'static str,
        given: Vec<(String, Value)>,
    }

    const BEN: &str = "p-0123456789abcdee";
    const ANA: &str = "p-0123456789abcdef";

    impl Desk {
        fn forget(&mut self, words: &str) {
            self.talk.retain(|(_, line)| *line != words);
            self.list.clear();
            self.through.remove(BEN);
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
                let mut said = json!({"everyone": 0, "owner": 0});
                if !self.talk.is_empty() {
                    said[BEN] = json!(start(&self.talk));
                }
                if !self.ana.is_empty() {
                    said[ANA] = json!(start(&self.ana));
                }
                return Ok(json!({"ok": true, "said": said}));
            }
            assert_eq!(body["op"], "said_after");
            let theirs = body["person"] == ANA;
            assert!(theirs || body["person"] == BEN);
            let after = body["after"].as_u64().unwrap();
            self.read.push(after);
            let talk = if theirs { &self.ana } else { &self.talk };
            let limit = body["limit"].as_u64().unwrap() as usize;
            let mut exchanges: Vec<Value> = talk
                .iter()
                .filter(|(id, _)| *id > after)
                .take(limit + 1)
                .map(|(id, heard)| {
                    // Each line ten minutes on: a conversation of its own.
                    json!({"id": id, "at_unix_ms": id * 600_000, "heard": heard, "said": ""})
                })
                .collect();
            let more = exchanges.len() > limit;
            exchanges.truncate(limit);
            Ok(json!({"ok": true, "exchanges": exchanges, "more": more}))
        }
        fn remember(&mut self, body: Value) -> Result<Value, String> {
            if body["begin"] == true {
                return Ok(json!({"ok": true, "from": self.mark}));
            }
            if body["from"] != self.mark {
                return Err("forgotten".into());
            }
            self.through.insert(
                body["person"].as_str().unwrap().to_owned(),
                body["through"].as_u64().unwrap(),
            );
            let list = serde_json::from_value(body["list"].clone()).unwrap();
            if body["person"] == ANA {
                self.anas = list;
            } else {
                assert_eq!(body["person"], BEN);
                self.list = list;
            }
            Ok(json!({"ok": true}))
        }
        fn page(&mut self, body: Value) -> Result<Value, String> {
            if body["page"] == "person" {
                let text = if body["who"] == BEN { self.bens } else { "" };
                return Ok(json!({"text": text}));
            }
            let list = if body["who"] == ANA {
                &self.anas
            } else {
                assert_eq!(body["who"], BEN);
                &self.list
            };
            Ok(match body["page"].as_str() {
                Some("learned") => {
                    json!({"through": self.through.get(body["who"].as_str().unwrap()), "text": list.iter()
                    .map(|entry| format!("- {entry}\n")).collect::<String>()})
                }
                _ => panic!("only a person's own learned page"),
            })
        }
        fn engine(&mut self, input: &Value) -> Result<Vec<String>, String> {
            self.asked += 1;
            if self.out {
                return Err("out of reach".into());
            }
            let mut list: Vec<String> = serde_json::from_value(input["list"].clone()).unwrap();
            for line in input["talk"].as_array().unwrap() {
                let heard = line["heard"].as_str().unwrap();
                self.given.push((heard.to_owned(), input["notes"].clone()));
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
        /// A line in ten minutes: "dog" and "job" on one day, "party" on the next.
        fn day(&self, at_unix_ms: u64) -> Option<String> {
            Some(format!("2026-12-{}", 26 + at_unix_ms / 1_800_000))
        }
    }

    /// What was noticed with them alone there is given beside the talk of its day, with that day, and to nobody else.
    #[test]
    fn what_was_noticed_with_somebody_comes_with_its_day_to_their_list_alone() {
        let (mut desk, mut learner) = (desk(), Learner::default());
        desk.ana = vec![(1, "sister")];
        desk.bens = "# p-0123456789abcdee\n\n## Routines\n- 09:30 mon-fri: coffee\n\n- 2026-12-25 a cake\n\
                     - 2026-12-26 the light set warm\n- 2026-12-27 a red mug\n";
        learner.round(&mut desk).unwrap().unwrap();
        let note = |day: &str, text: &str| json!([{"at": day, "text": text}]);
        let warm = note("2026-12-26", "the light set warm");
        let given = |heard: &str| {
            let of = desk.given.iter().find(|(line, _)| line == heard);
            of.unwrap().1.clone()
        };
        assert_eq!((given("dog"), given("job")), (warm.clone(), warm));
        assert_eq!(given("party"), note("2026-12-27", "a red mug"));
        assert_eq!(given("sister"), json!([]));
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

    /// Two people and the room: nothing one said is on another's list.
    #[test]
    fn each_person_has_a_list_of_their_own_words() {
        let (mut desk, mut learner) = (desk(), Learner::default());
        desk.ana = vec![(1, "sister"), (2, "tea")];
        let made = learner.round(&mut desk).unwrap().unwrap();
        assert_eq!((made.entries, made.lines), (5, 5));
        assert_eq!(desk.anas, ["sister", "tea"]);
        assert_eq!(desk.list, ["dog", "job", "party"]);
        assert_eq!(learner.round(&mut desk), Ok(None));
        desk.ana.push((3, "exam"));
        desk.asked = 0;
        learner.round(&mut desk).unwrap().unwrap();
        assert_eq!(desk.anas, ["sister", "tea", "exam"]);
        assert_eq!(desk.asked, 1, "nothing is asked for Ben");
    }

    /// Ben's never gets an answer: Ana's is made all the same, and the other way round.
    #[test]
    fn a_list_that_fails_holds_up_no_other() {
        for (fails, ben, anas) in [("dog", vec![], vec!["tea"]), ("tea", vec!["dog"], vec![])] {
            let (mut desk, mut learner) = (desk(), Learner::default());
            desk.talk.truncate(1);
            desk.ana = vec![(1, "tea")];
            desk.fails_on = Some(fails);
            assert!(learner.round(&mut desk).is_err());
            assert_eq!((&desk.list, &desk.anas), (&strings(&ben), &strings(&anas)));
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
    fn a_missing_list_recovers_older_facts_on_upgrade_and_after_a_forget() {
        let (mut desk, mut learner) = (desk(), Learner::default());
        desk.talk
            .extend((4..=crate::list::MOST_NEW as u64 + 4).map(|id| (id, "later")));
        learner.round(&mut desk).unwrap().unwrap();
        assert_eq!(desk.read, [0, PAGE_LIMIT, 2 * PAGE_LIMIT]);
        assert_eq!(&desk.list[..3], ["dog", "job", "party"]);
        desk.forget("party");
        learner.round(&mut desk).unwrap().unwrap();
        assert_eq!(&desk.list[..2], ["dog", "job"]);
        assert!(!desk.list.iter().any(|s| s == "party"));
        assert_eq!(learner.round(&mut desk), Ok(None));
    }

    #[test]
    fn a_restart_and_a_changed_mark_resume_a_partial_list_at_the_first_unread_line() {
        for restart in [true, false] {
            let (mut desk, mut learner) = (desk(), Learner::default());
            desk.talk.extend((4..=204).map(|i| (i, "later")));
            desk.fails_on = Some("job");
            assert!(learner.round(&mut desk).is_err());
            assert_eq!(desk.through[BEN], 1);
            desk.fails_on = None;
            if restart {
                learner = Learner::default();
            } else {
                // A memory restart or somebody else's forget leaves Ben's page intact.
                desk.mark += 1;
            }
            desk.read.clear();
            let made = learner.round(&mut desk).unwrap().unwrap();
            assert_eq!(made.lines, 203);
            assert_eq!(desk.read[0], 1);
            assert_eq!(&desk.list[..3], ["dog", "job", "party"]);
            assert_eq!(desk.through[BEN], 204);
            assert_eq!(Learner::default().round(&mut desk), Ok(None));
        }
    }

    #[test]
    fn the_pages_are_read_back_as_written() {
        let learned =
            "# What the lamp has learned\n\n- The person is called Sam.\n- \n- Has a dog.\n";
        assert_eq!(listed(learned), ["The person is called Sam.", "Has a dog."]);
    }

    #[test]
    fn no_profile_for_an_unidentified_room_or_owner_alias() {
        let mut desk = Desk::default();
        assert_eq!(Learner::default().round(&mut desk), Ok(None));
        assert!(desk.read.is_empty());
        assert_eq!(desk.asked, 0);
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
        let mut talk = Talk::after(0, crate::list::MOST_NEW);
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
            &[],
            |at| (at == 250).then(|| "late".to_owned()),
        );
        assert_eq!(input["now"], "now");
        assert_eq!(input["list"][0], "The person is called Sam.");
        assert_eq!(
            input["talk"][39],
            json!({"heard": "h250", "said": "", "at": "late"})
        );
        assert_eq!(input["talk"][0], json!({"heard": "h211", "said": ""}));
        assert_eq!(input["notes"], json!([]));
        // What it makes is what the engine takes.
        assert!(crate::list::ask(&input).is_ok());
    }
}
