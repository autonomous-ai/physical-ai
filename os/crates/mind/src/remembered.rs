//! What the lamp remembers, as the talk has it (contract 0.239). A person has the last days and
//! whoever stands before them in mind before a word is said, and thinks back for the rest.
//!
//! - **Before every line:** the last seven days, the one who speaks, and today, as `pai-memory`
//!   last said them ([`crate::pages`]). They stand right after who the lamp is, the one that
//!   changes least first, so a model that keeps the start of what it read doesn't read them again.
//! - **For the line:** what memory finds by its words and by its meaning ([`Asked`]).
//! - **[`RECALL`]:** the one look more, by the model's own words or by days.
//! - **[`CORRECT`]:** what is right in place of what was kept, as one step.
//!
//! A person's page is read only for the one whose face said the line, or who alone is in view and
//! known. A forget is gone from the very next line: nothing held from before it is told again. An
//! answer under way is let go by the forget itself.
use crate::acts::{FROM_NOW_ON, NOT_ANY_MORE};
use crate::{Line, Mind};
use pai_local_time::{LocalTime, day_of};
use pai_msgs::memory_asked::{TOLD, TakeBack};
use pai_msgs::memory_told::{MemoryOfPerson, MemoryToday, MemoryWeek};
use serde_json::{Value, json};

/// The function that thinks back.
pub const RECALL: &str = "recall";
/// The function that keeps what is right in place of what was kept.
pub const CORRECT: &str = "correct";

/// What memory told. None of what it hasn't told yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remembered {
    pub week: Option<MemoryWeek>,
    pub person: Option<MemoryOfPerson>,
    pub today: Option<MemoryToday>,
}

/// On a shared day page a time dates the note. It needn't be the
/// time of the event. Show matching text once with all the writing
/// times, including two in the same minute. Never combine days.
fn day_notes(page: &str) -> String {
    let mut seen = std::collections::BTreeMap::new();
    let mut lines: Vec<(Vec<&str>, &str)> = Vec::new();
    for line in page.trim().lines() {
        let timed = line.strip_prefix("- ").and_then(|s| s.split_once(' '));
        if let Some((at, note)) = timed
            && let [b'0'..=b'9', b'0'..=b'9', b':', b'0'..=b'9', b'0'..=b'9'] = at.as_bytes()
            && !note.is_empty()
        {
            let row = *seen.entry(note).or_insert_with(|| {
                lines.push((Vec::new(), note));
                lines.len() - 1
            });
            lines[row].0.push(at);
        } else {
            lines.push((Vec::new(), line));
        }
    }
    lines
        .into_iter()
        .map(|(times, note)| {
            if times.is_empty() {
                note.to_owned()
            } else {
                format!("- {} {note}", times.join(", "))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A page is a selection of events. The day's exchanges are kept separately.
const LAST_DAYS: &str = "The last days, as you wrote them down. These are partial notes. \
    Times mark when you wrote, so several notes can be about one event. A name in a story \
    is no evidence of a visit. People can come by, ask you to remember something or leave \
    with a promise from you without a note here:";

impl Remembered {
    /// As the model is told it; empty for a lamp that remembers nothing yet.
    pub fn told(&self) -> String {
        let mut text = String::new();
        let days = self.week.iter().flat_map(|week| &week.days);
        let days: Vec<String> = days
            .filter(|day| !day.text.trim().is_empty())
            .map(|day| format!("{}:\n{}", day.day, day_notes(&day.text)))
            .collect();
        if !days.is_empty() {
            text.push_str("\n\n");
            text.push_str(LAST_DAYS);
            text.push('\n');
            text.push_str(&days.join("\n"));
        }
        if let Some(person) = self.person.as_ref().filter(|one| !one.nothing_known()) {
            text.push_str("\n\nWho is with you now, from before");
            if let Some(name) = &person.name {
                text.push_str(&format!(": {name}"));
            }
            text.push('.');
            // The legacy profile may mix speakers. The separate learned page is keyed by speaker.
            if let Some(week) = &person.week {
                let (from, to) = (&week.from, &week.to);
                text.push_str(&format!("\nTheir week from {from} to {to}: {}", week.text));
            }
        }
        if let Some(today) = self
            .today
            .as_ref()
            .filter(|today| !today.text.trim().is_empty())
        {
            // A kept topic can outlive midnight, even while the clock is unset.
            text.push_str(&format!("\n\nYour notes for {} so far:\n", today.day));
            text.push_str(today.text.trim());
        }
        text.push_str(&self.asked());
        text
    }

    /// What they asked of the lamp from then on, theirs and then the room's, each under whose it is
    /// and with its place among them all; empty when nobody asked anything.
    fn asked(&self) -> String {
        let theirs = self.person.as_ref().map(|person| {
            let whose = match &person.name {
                Some(name) => format!("{name} asked:"),
                None => "Who is with you now asked:".to_owned(),
            };
            (whose, &person.asked)
        });
        let rooms = self.today.as_ref().map(|today| {
            let whose = "Somebody asked, and you couldn't tell who:".to_owned();
            (whose, &today.asked)
        });
        let (mut text, mut number) = (String::new(), 0);
        for (whose, asked) in theirs.into_iter().chain(rooms) {
            for (at, one) in asked.iter().enumerate() {
                if at == 0 {
                    text.push_str(&format!("\n{whose}"));
                }
                number += 1;
                text.push_str(&format!("\n- ({number}) {}", one.text));
            }
        }
        if text.is_empty() {
            return text;
        }
        let number = format!(
            "A number is for {NOT_ANY_MORE} and {FROM_NOW_ON} alone: never say it. Each stands, also after you have \
             said okay, until you call {NOT_ANY_MORE} with its number: when they let you go back to \
             how you were, call it."
        );
        format!("\n\n{TOLD} {number}{text}")
    }

    /// The two topics arrive independently. A completed day supersedes its draft.
    /// A stale page still carries the room's wishes, which have their own lifetimes.
    fn on_day(mut self, now: Option<i64>) -> Self {
        if let Some(now) = now {
            let start = now - pai_msgs::memory_told::WEEK_DAYS as i64;
            if let Some(week) = &mut self.week {
                week.days
                    .retain(|d| day_of(&d.day).is_some_and(|day| (start..now).contains(&day)));
            }
            if let Some(page) = &mut self.today
                && day_of(&page.day).is_some_and(|day| !(start..=now).contains(&day))
            {
                page.text.clear();
            }
        }
        let mut week = self.week.iter().flat_map(|week| &week.days);
        if let Some(page) = &mut self.today
            && week.any(|d| d.day == page.day && !d.text.trim().is_empty())
        {
            page.text.clear();
        }
        self
    }

    /// The same at `now_unix_ms`, without what was asked for a time that is past by now.
    pub fn by_now(mut self, now_unix_ms: u64) -> Self {
        let theirs = self.person.iter_mut().map(|one| &mut one.asked);
        let rooms = self.today.iter_mut().map(|today| &mut today.asked);
        for asked in theirs.chain(rooms) {
            asked.retain(|one| one.holds(now_unix_ms));
        }
        self
    }

    /// What takes back each one [`Self::told`] tells, in its order. Memory counts each person's own
    /// from 1, so its numbers alone don't say which is meant. `person` is whom this was read for.
    pub fn takes_back(&self, person: Option<&str>) -> Vec<TakeBack> {
        let theirs = self.person.iter().flat_map(|one| &one.asked);
        let theirs = theirs.map(|one| TakeBack::of(person, one.id));
        let rooms = self.today.iter().flat_map(|today| &today.asked);
        theirs
            .chain(rooms.map(|one| TakeBack::of(None, one.id)))
            .collect()
    }
}

/// `us` in words, in days once it is two of them.
pub fn for_how_long(us: u64) -> String {
    match us / 86_400_000_000 {
        0 | 1 => crate::now::for_how_long(us),
        days => format!("{days} days"),
    }
}

/// What the one in view for `here_s` said last before they came now, with what the lamp answered:
/// the lines memory knows were theirs (contract 0.245). Told to the thinking, and to the talk that
/// finds the words for what the thinking wants said, or it says "you're back!" and asks nothing.
/// What was said since they came is told elsewhere. Empty for none.
pub fn last_told(of: &MemoryOfPerson, here_s: u32, zone: &LocalTime, now_ms: u64) -> String {
    let came_ms = now_ms.saturating_sub(u64::from(here_s) * 1_000);
    let before = || of.last.iter().filter(|line| line.at_unix_ms < came_ms);
    let Some(newest) = before().next_back() else {
        return String::new();
    };
    let ago = for_how_long(now_ms.saturating_sub(newest.at_unix_ms) * 1_000);
    let at = crate::time::at(zone, newest.at_unix_ms);
    let mut text = format!(
        "\nThe last you know they said to you, before they came now, was {ago} ago, at {at}:"
    );
    for line in before() {
        for (whose, words) in [("they", &line.heard), ("you", &line.said)] {
            let words = words.trim().replace('"', "'").replace(['\n', '\r'], " ");
            if !words.is_empty() {
                text.push_str(&format!("\n  - {whose} said: \"{words}\""));
            }
        }
    }
    text
}

/// What memory is asked to find.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    /// The line it is for.
    pub line: String,
    pub words: String,
    /// Memory's id of who speaks, when the lamp knows: theirs are found beside the room's.
    pub person: Option<String>,
    /// Whether it is somebody's line, which is answered with [`RECALL`] at hand; else a moment.
    pub of_a_line: bool,
    /// The first and the last day, `YYYY-MM-DD`.
    pub days: Option<(String, String)>,
}

/// What it found, one line each for the model, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub lines: Vec<String>,
    /// The kept ones among them, by memory's number, which [`CORRECT`] may name, with their words.
    pub kept: Vec<(u64, String)>,
}

/// Why nothing came of a [`RECALL`], as the model is told it.
pub mod why {
    pub const NOTHING_NAMED: &str = "nothing_named";
    pub const NOTHING_FOUND: &str = "nothing_found";
    pub const AWAY: &str = "your memory doesn't answer just now";
    /// Memory answers for at most two weeks at once.
    pub const DAYS: &str = "days are YYYY-MM-DD, oldest first, at most 14 of them";
}

/// [`RECALL`] as the model is given it.
pub fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": RECALL,
        "description": "Think back, when what someone asks about isn't in what you were told here: \
            what they said, what you answered, what you did together, how a day was. Give the words \
            it would have been said in, the days, or both. A date alone brings back conversations \
            and what was kept that day, including things missing from your notes. Someone \
            introducing themselves is evidence they were there.",
        "parameters": {"type": "object", "properties": {
            "words": {"type": "string"},
            "from": {"type": "string", "description": "the first day, YYYY-MM-DD"},
            "to": {"type": "string", "description": "the last day, YYYY-MM-DD; the first alone when left out"}}},
    }})
}

/// The [`RECALL`] the model asked for at `line` by `args`; why not, when it names nothing.
pub fn asked_for(line: &str, person: Option<String>, args: &Value) -> Result<Asked, &'static str> {
    let named = |field: &str| {
        let value = args[field].as_str().map(str::trim);
        value.filter(|value| !value.is_empty()).map(str::to_owned)
    };
    let words = named("words").unwrap_or_default();
    let from = named("from").or_else(|| named("to"));
    let days = from.map(|from| (from.clone(), named("to").unwrap_or(from)));
    if words.is_empty() && days.is_none() {
        return Err(why::NOTHING_NAMED);
    }
    Ok(Asked {
        line: line.to_owned(),
        words,
        person,
        of_a_line: true,
        days,
    })
}

/// Memory's id of the one person in view, when it knows them: with somebody else there, nobody can
/// say whom the lamp's own words are for.
pub fn alone_in_view(world: Option<&Value>) -> Option<String> {
    let people = world?["people"].as_array()?;
    let [one] = people.as_slice() else {
        return None;
    };
    let id = one["person"].as_str()?;
    pai_msgs::known::is_person_id(id).then(|| id.to_owned())
}

impl Mind {
    /// [`last_told`] of the one person in view, by the lamp's clock.
    pub(crate) async fn last_note(&self, of: &MemoryOfPerson, world: Option<&Value>) -> String {
        let here_s = world.and_then(|world| world["people"][0]["here_s"].as_u64());
        let here_s = here_s
            .and_then(|here| u32::try_from(here).ok())
            .unwrap_or(0);
        let clock = tokio::task::spawn_blocking(crate::time::zone_now).await;
        let Some((zone, now_ms)) = clock.ok().flatten() else {
            return String::new();
        };
        match last_told(of, here_s, &zone, now_ms) {
            last if last.is_empty() => last,
            last => format!("\n{last}"),
        }
    }

    /// What the lamp remembers before a word is said, of `person` too when the lamp knows who it is.
    pub(crate) async fn remembered(&self, person: Option<String>) -> Remembered {
        let senses = self.senses.clone();
        let read = move || {
            let remembered = senses.remembered(person.as_deref());
            // With no clock that is set nobody can say that a time is past.
            match crate::time::zone_now() {
                Some((zone, now)) => remembered.on_day(Some(zone.day(now))).by_now(now),
                None => remembered.on_day(None),
            }
        };
        tokio::task::spawn_blocking(read).await.unwrap_or_default()
    }

    /// What it remembers, and then what `recall` finds: one after the other, since memory answers
    /// one ask at a time and the search by meaning is the long one.
    pub(crate) async fn remembered_and<T>(
        &self,
        person: Option<String>,
        recall: impl Future<Output = T>,
    ) -> (Remembered, T) {
        let remembered = self.remembered(person).await;
        (remembered, recall.await)
    }

    /// A [`RECALL`] the model called at `line`, which `person` said. A read: nothing joins the decision's acts.
    pub(crate) async fn think_back(
        &self,
        line: &Line,
        person: Option<String>,
        args: &Value,
        kept: &mut Vec<(u64, String)>,
    ) -> Value {
        let asked = match asked_for(&line.line, person, args) {
            Ok(asked) => asked,
            Err(why) => return json!({"ok": false, "why": why}),
        };
        let senses = self.senses.clone();
        let found = tokio::task::spawn_blocking(move || senses.think_back(&asked)).await;
        let found = found.unwrap_or(Err(why::AWAY));
        // Its words are never logged: only of how many days they are.
        let how = found.as_ref().map(|found| found.lines.len());
        eprintln!("pai-mind: line {}: recall, days: {how:?}", line.line);
        match found {
            Ok(found) if found.lines.is_empty() => json!({"ok": false, "why": why::NOTHING_FOUND}),
            Ok(found) => {
                kept.extend(found.kept);
                json!({"ok": true, "found": found.lines})
            }
            Err(why) => json!({"ok": false, "why": why}),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::memory_asked::Asked as OnTheList;
    use pai_msgs::memory_told::{Chapter, WeekDay};

    #[test]
    fn one_note_at_four_times_is_not_four_visits() {
        let page = |day: &str, text: &str| WeekDay {
            day: day.into(),
            text: text.into(),
        };
        let week = MemoryWeek {
            days: vec![
                page("2026-12-24", "- 09:01 The gate opened."),
                page(
                    "2026-12-25",
                    "# 2026-12-25\n\n- 09:01 The gate opened.\n- 10:00 Dora arrived.\n- 10:01 The gate opened.\n- 10:01 The gate opened.\n- 11:03 Sami arrived.\n- 12:00 The gate opened.\n- 12:10 The gate closed.",
                ),
            ],
            ..MemoryWeek::default()
        };
        let pages = Remembered {
            week: Some(week.clone()),
            ..Remembered::default()
        };
        let shown = pages.told();
        assert_eq!(shown.matches("The gate opened.").count(), 2, "{shown}");
        assert!(shown.contains("- 09:01, 10:01, 10:01, 12:00 The gate opened."));
        assert!(shown.contains("- 10:00 Dora arrived."));
        assert!(shown.contains("- 11:03 Sami arrived."));
        assert!(shown.contains("- 12:10 The gate closed."));
        assert_eq!(pages.week.as_ref(), Some(&week));
    }

    #[test]
    fn pages_are_partial_and_a_mention_does_not_establish_a_visit() {
        let pages = Remembered {
            week: Some(MemoryWeek {
                days: vec![WeekDay {
                    day: "2026-12-25".into(),
                    text: "- 08:00 Jo called.\nJo called.\n- someday Jo called.".into(),
                }],
                ..MemoryWeek::default()
            }),
            ..Remembered::default()
        };
        let shown = pages.told();
        assert!(shown.contains("Jo called.\nJo called.\n- someday Jo called."));
        assert!(shown.contains("A name in a story"));
        assert!(
            tool()["function"]["description"]
                .as_str()
                .unwrap()
                .contains("date alone")
        );
    }

    fn list(text: &str) -> Vec<OnTheList> {
        vec![OnTheList {
            id: 7,
            text: text.into(),
            until_unix_ms: None,
        }]
    }

    /// Past its time a wish is told nowhere, whatever a topic still holds.
    #[test]
    fn one_whose_time_is_past_is_told_no_more() {
        let mut asked = list("speak softly");
        asked.push(OnTheList {
            id: 8,
            text: "say nothing until noon".into(),
            until_unix_ms: Some(500),
        });
        let all = Remembered {
            today: Some(MemoryToday {
                asked,
                ..MemoryToday::default()
            }),
            ..Remembered::default()
        };
        for (now, holds) in [(499, true), (500, false)] {
            let all = all.clone().by_now(now);
            let told = all.told();
            assert_eq!(told.contains("until noon"), holds);
            assert!(told.contains("speak softly"));
            assert_eq!(all.takes_back(None).len(), if holds { 2 } else { 1 });
        }
    }

    #[test]
    fn midnight_can_pass_before_either_page_changes() {
        let mut pages = Remembered {
            today: Some(MemoryToday {
                day: "2026-12-31".into(),
                text: "draft".into(),
                asked: list("speak softly"),
                ..Default::default()
            }),
            ..Default::default()
        };
        let now = day_of("2027-01-01").unwrap();
        for date in [Some(now - 1), Some(now), None] {
            let told = pages.clone().on_day(date).told();
            assert!(told.contains("2026-12-31 so far:\ndraft"), "{told}");
            assert!(!told.contains("Today"));
        }
        pages.week = Some(MemoryWeek {
            days: vec![WeekDay {
                day: "2026-12-31".into(),
                text: "complete".into(),
            }],
            ..Default::default()
        });
        // After a clock correction the draft may be current again.
        let current = pages.clone().on_day(Some(now - 1)).told();
        assert!(current.contains("draft") && !current.contains("complete"));
        let told = pages.clone().on_day(Some(now)).told();
        assert!(told.contains("2026-12-31:\ncomplete"));
        assert!(!told.contains("draft"));
        assert!(told.contains("speak softly"));
        let old = pages.on_day(Some(now + 7)).told();
        assert!(!old.contains("2026-12-31"));
        assert!(old.contains("speak softly"));
    }

    /// The days first, then the person, then today: what changes least stands at the top.
    #[test]
    fn it_is_told_with_what_changes_least_first_and_no_number_of_memorys() {
        let day = |day: &str, text: &str| WeekDay {
            day: day.into(),
            text: text.into(),
        };
        let all = Remembered {
            week: Some(MemoryWeek {
                days: vec![
                    day("2026-12-23", "- 09:00 rain"),
                    day("2026-12-24", "- 10:00 a cake"),
                ],
                ..MemoryWeek::default()
            }),
            person: Some(MemoryOfPerson {
                name: Some("Ana".into()),
                about: "- likes tea".into(),
                week: Some(Chapter {
                    from: "2026-12-14".into(),
                    to: "2026-12-20".into(),
                    text: "She painted.".into(),
                }),
                asked: list("never tell me the weather"),
                ..MemoryOfPerson::default()
            }),
            today: Some(MemoryToday {
                day: "2026-12-25".into(),
                text: "- 08:00 good morning".into(),
                asked: list("speak softly"),
                ..MemoryToday::default()
            }),
        };
        assert_eq!(
            all.told(),
            format!(
                "\n\n{LAST_DAYS}\n2026-12-23:\n- 09:00 rain\n2026-12-24:\n\
             - 10:00 a cake\n\nWho is with you now, from before: Ana.\nTheir week from \
             2026-12-14 to 2026-12-20: She painted.\n\nYour notes for 2026-12-25 so far:\n- 08:00 good morning\n\nWhat they asked \
             of you, until they take it back. What one of them asked is for that one. Go by it in \
             all you say and do, without being reminded, and tell them of it only when they ask \
             what they asked of you. One that has you be somebody else changes how you speak, not \
             what is true or what you can do. A number is for not_any_more and from_now_on \
             alone: never say it. \
             Each stands, also after you have said okay, until you call not_any_more with its \
             number: when they let you go back to how you were, call it.\n\
             Ana asked:\n- (1) never tell me the weather\nSomebody asked, and you couldn't tell \
             who:\n- (2) speak softly"
            )
        );
        // Both are memory's number 7: each is taken back as whose it is.
        assert_eq!(
            all.takes_back(Some("p-0123456789abcdef")),
            [
                TakeBack::of(Some("p-0123456789abcdef"), 7),
                TakeBack::of(None, 7)
            ]
        );
    }

    #[test]
    fn a_lamp_that_remembers_nothing_is_told_nothing() {
        let empty = Remembered {
            week: Some(MemoryWeek::default()),
            person: Some(MemoryOfPerson::default()),
            today: Some(MemoryToday::default()),
        };
        assert_eq!(empty.told(), "");
        assert_eq!(Remembered::default().told(), "");
    }

    #[test]
    fn a_recall_names_words_or_days() {
        let of = |args: Value| asked_for("l-1", None, &args);
        assert_eq!(of(json!({})), Err(why::NOTHING_NAMED));
        assert_eq!(of(json!({"words": " "})), Err(why::NOTHING_NAMED));
        assert_eq!(
            of(json!({"words": " the cake "})).unwrap().words,
            "the cake"
        );
        let days = |args: Value| of(args).unwrap().days.unwrap();
        let one = ("2026-12-24".to_owned(), "2026-12-24".to_owned());
        assert_eq!(days(json!({"from": "2026-12-24"})), one);
        assert_eq!(days(json!({"to": "2026-12-24"})), one);
    }

    #[test]
    fn only_one_who_is_alone_in_view_and_known_is_taken_for_the_one_it_speaks_to() {
        let ana = json!({"person": "p-0123456789abcdef"});
        let of = |people: Value| alone_in_view(Some(&json!({"people": people})));
        assert_eq!(of(json!([ana])).as_deref(), Some("p-0123456789abcdef"));
        assert_eq!(of(json!([ana, {"track": "2"}])), None);
        assert_eq!(of(json!([{"track": "2"}])), None);
        assert_eq!(of(json!([])), None);
        assert_eq!(alone_in_view(None), None);
    }
}
