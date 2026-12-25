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
use crate::acts::NOT_ANY_MORE;
use crate::{Line, Mind};
use pai_msgs::memory_asked::{TOLD, TakeBack};
use pai_msgs::memory_told::{MemoryOfPerson, MemoryToday, MemoryWeek};
use serde_json::{Value, json};

/// Whether what somebody said ends what they asked before: a question of its own, one word back, as
/// the function that takes one back is called for 22 of 40 lines that do ("You can talk to me again"
/// is a may, and asks for nothing). So asked: 26 of 32 lines that end one, and 1 of 32 that only
/// touch it (core-loop-m2, 26 Dec).
pub(crate) const OVER: &str = "A person asked a small lamp on a desk to do something from then on. You \
are given what they asked, and something they have said to the lamp since. Does what they said now \
end that wish: do they no longer want it, or say that the lamp may do again what it had stopped? \
What is only about the same thing, for one time only, or said of somebody else ends nothing. Answer \
with one word: yes or no.";

/// What [`OVER`] is asked of. The clock is not told: a wish for a time has its end beside it
/// ([`Remembered::by_now`]), and told here it cost the question 5 of 32 (core-loop-m2, 26 Dec).
pub(crate) fn over_of(wish: &str, said: &str) -> String {
    let quoted = |words: &str| format!("\"{}\"", words.replace('"', "'"));
    let (wish, said) = (quoted(wish), quoted(said));
    format!("What they asked: {wish}\nWhat they said now: {said}")
}

/// One thing asked of the lamp from then on, as it was told for a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wish {
    pub text: String,
    /// What takes it back. Memory counts each person's own from 1, so its number alone doesn't say
    /// which is meant.
    pub takes: TakeBack,
}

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

impl Remembered {
    /// As the model is told it; empty for a lamp that remembers nothing yet.
    pub fn told(&self) -> String {
        let mut text = String::new();
        let days = self.week.iter().flat_map(|week| &week.days);
        let days: Vec<String> = days
            .filter(|day| !day.text.trim().is_empty())
            .map(|day| format!("{}:\n{}", day.day, day.text.trim()))
            .collect();
        if !days.is_empty() {
            text.push_str("\n\nThe last days, as you wrote them down:\n");
            text.push_str(&days.join("\n"));
        }
        if let Some(person) = self.person.as_ref().filter(|one| !one.nothing_known()) {
            text.push_str("\n\nWho is with you now, from before");
            if let Some(name) = &person.name {
                text.push_str(&format!(": {name}"));
            }
            text.push('.');
            if !person.about.trim().is_empty() {
                text.push('\n');
                text.push_str(person.about.trim());
            }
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
            text.push_str("\n\nToday so far, as you wrote it down:\n");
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
        let number = format!("A number is for {NOT_ANY_MORE} alone: never say it.");
        format!("\n\n{TOLD} {number}{text}")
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

    /// Each one [`Self::told`] tells, in its order. `person` is whom this was read for.
    pub fn wishes(&self, person: Option<&str>) -> Vec<Wish> {
        let of = |person: Option<&str>, one: &pai_msgs::memory_asked::Asked| Wish {
            text: one.text.clone(),
            takes: TakeBack::of(person, one.id),
        };
        let theirs = self.person.iter().flat_map(|one| &one.asked);
        let theirs = theirs.map(|one| of(person, one));
        let rooms = self.today.iter().flat_map(|today| &today.asked);
        theirs.chain(rooms.map(|one| of(None, one))).collect()
    }

    /// The same once more, for just before the person's line in their own message; empty when nobody
    /// asked anything. In the list alone, far above the line, the talk went by a wish in 11 of 24
    /// answers; with this beside the line in 20 (core-loop-m2, 26 Dec).
    pub fn still_holds(&self) -> String {
        let name = self.person.as_ref().and_then(|one| one.name.as_deref());
        let theirs = self.person.iter().map(|one| &one.asked);
        let theirs = theirs.map(|asked| (name.unwrap_or("They"), asked));
        let rooms = self.today.iter().map(|today| ("Somebody", &today.asked));
        let mut text = String::new();
        for (who, asked) in theirs.chain(rooms).filter(|(_, asked)| !asked.is_empty()) {
            let all: Vec<&str> = asked.iter().map(|one| one.text.as_str()).collect();
            let all = all.join(" ");
            text.push_str(&format!(
                "({who} asked you for this before, and it still holds: {all})\n"
            ));
        }
        text
    }
}

/// What memory is asked to find.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    /// The line it is for.
    pub line: String,
    pub words: String,
    /// Memory's id of who speaks, when the lamp knows: theirs are found beside the room's.
    pub person: Option<String>,
    /// The first and the last day, `YYYY-MM-DD`.
    pub days: Option<(String, String)>,
}

/// What it found, one line each for the model, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub lines: Vec<String>,
    /// Memory's numbers of the kept ones among them: what [`CORRECT`] may name.
    pub kept: Vec<u64>,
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
            what they said, what you did together, how a day was. Give the words it would have been \
            said in, the days, or both.",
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
    /// What the lamp remembers before a word is said, of `person` too when the lamp knows who it is.
    pub(crate) async fn remembered(&self, person: Option<String>) -> Remembered {
        let senses = self.senses.clone();
        let read = move || {
            let remembered = senses.remembered(person.as_deref());
            // With no clock that is set nobody can say that a time is past.
            match crate::time::zone_now() {
                Some((_, now_unix_ms)) => remembered.by_now(now_unix_ms),
                None => remembered,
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
        kept: &mut Vec<u64>,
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

    fn list(text: &str) -> Vec<OnTheList> {
        vec![OnTheList {
            id: 7,
            text: text.into(),
            until_unix_ms: None,
        }]
    }

    /// Past its time a wish is told nowhere, whatever a topic still holds: not in the list, not
    /// beside the line, and nothing asks about it.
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
            let told = [all.told(), all.still_holds()];
            assert!(told.iter().all(|one| one.contains("until noon") == holds));
            assert!(told.iter().all(|one| one.contains("speak softly")));
            assert_eq!(all.wishes(None).len(), if holds { 2 } else { 1 });
        }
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
            "\n\nThe last days, as you wrote them down:\n2026-12-23:\n- 09:00 rain\n2026-12-24:\n\
             - 10:00 a cake\n\nWho is with you now, from before: Ana.\n- likes tea\nTheir week from \
             2026-12-14 to 2026-12-20: She painted.\n\nToday so far, as you wrote it down:\n- 08:00 good morning\n\nWhat they asked \
             of you, until they take it back. What one of them asked is for that one. Go by it in \
             all you say and do, without being reminded, and tell them of it only when they ask \
             what they asked of you. One that has you be somebody else changes how you speak, not \
             what is true or what you can do. A number is for not_any_more alone: never say it.\n\
             Ana asked:\n- (1) never tell me the weather\nSomebody asked, and you couldn't tell \
             who:\n- (2) speak softly"
        );
        // Both are memory's number 7: each is taken back as whose it is.
        assert_eq!(
            all.wishes(Some("p-0123456789abcdef")),
            [
                Wish {
                    text: "never tell me the weather".into(),
                    takes: TakeBack::of(Some("p-0123456789abcdef"), 7)
                },
                Wish {
                    text: "speak softly".into(),
                    takes: TakeBack::of(None, 7)
                }
            ]
        );
        assert_eq!(
            all.still_holds(),
            "(Ana asked you for this before, and it still holds: never tell me the weather)\n\
             (Somebody asked you for this before, and it still holds: speak softly)\n"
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
        assert_eq!(empty.still_holds(), "");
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
