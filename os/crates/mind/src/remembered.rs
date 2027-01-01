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
use crate::acts::{CHANGES_WISH, FROM_NOW_ON, NOT_ANY_MORE};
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

impl Remembered {
    /// What the parts of the world have of it, and whether that is all: where one isn't here, memory itself is asked.
    pub(crate) fn by_world(parts: &crate::parts_had::Parts, person: Option<&str>) -> (Self, bool) {
        use pai_msgs::{WorldKnown, WorldToday};
        let known = |id: &str| parts.told::<WorldKnown>(&WorldKnown::part(id));
        let of = person.and_then(known).map(Into::into);
        let days = parts.told(WorldToday::PART).map(WorldToday::pages);
        let all = days.is_some() && person.is_some() == of.is_some();
        let (today, week) = days.unzip();
        let had = Self {
            week,
            person: of,
            today,
        };
        (had, all)
    }

    /// Whether both know the same of who speaks. None where one of them doesn't say.
    pub(crate) fn same_person(&self, other: &Self) -> Option<bool> {
        let of = |had: &Self| had.person.clone().map(pai_msgs::WorldKnown::from);
        Some(of(self)? == of(other)?)
    }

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
        let text = self.wishes();
        if text.is_empty() {
            return text;
        }
        let number = format!(
            "A number is for {NOT_ANY_MORE}, {FROM_NOW_ON} and the {CHANGES_WISH} of {CORRECT} alone: never say it. Each stands, also after you have \
             said okay, until you call {NOT_ANY_MORE} with its number: when they let you go back to \
             how you were, call it."
        );
        format!("\n\n{TOLD} {number}{text}")
    }

    /// The list of them alone.
    pub fn wishes(&self) -> String {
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
                // Told alone, the talk might do it in its next answer, and it would come once more in its time.
                let once = match one.when {
                    Some(_) => {
                        "Once, and you say it by yourself when that happens, not in an answer: "
                    }
                    None => "",
                };
                text.push_str(&format!("\n- ({number}) {once}{}", one.text));
            }
        }
        text
    }

    /// What of it still holds at this moment.
    fn dated_now(self) -> Self {
        // With no clock that is set nobody can say that a time is past.
        match crate::time::zone_now() {
            Some((zone, now)) => self.on_day(Some(zone.day(now))).by_now(now),
            None => self.on_day(None),
        }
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
    pub fn takes_back(&self, person: Option<&str>) -> Vec<Wish> {
        let theirs = self.person.iter().flat_map(|one| &one.asked);
        let theirs = theirs.map(|one| Wish::of(person, one));
        let rooms = self.today.iter().flat_map(|today| &today.asked);
        theirs.chain(rooms.map(|one| Wish::of(None, one))).collect()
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
/// the lines memory knows were theirs (contract 0.245), but for what they left there (0.527): told of that, it asked again. Told to the thinking, and to the talk that
/// finds the words for what the thinking wants said, or it says "you're back!" and asks nothing.
/// What was said since they came is told elsewhere. Empty for none.
pub fn last_told(of: &MemoryOfPerson, here_s: u32, zone: &LocalTime, now_ms: u64) -> String {
    let came_ms = now_ms.saturating_sub(u64::from(here_s) * 1_000);
    let before = || (of.last.iter()).filter(|line| line.at_unix_ms < came_ms && !line.left);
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

/// One wish the talk was told, as what is done with its number needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wish {
    /// What takes it back.
    pub back: TakeBack,
    /// Its words, as they were told.
    pub text: String,
    /// It is between the two of them.
    pub secret: bool,
    /// It has the body not start at noises.
    pub no_start: bool,
    /// It is to be done once, when something happens, and is no wish for how the lamp is until then.
    pub once: bool,
    /// When it ends, if it does.
    pub until_unix_ms: Option<u64>,
}

impl Wish {
    fn of(person: Option<&str>, one: &pai_msgs::memory_asked::Asked) -> Self {
        Self {
            back: TakeBack::of(person, one.id),
            text: one.text.clone(),
            secret: one.secret,
            no_start: one.no_start,
            once: one.when.is_some(),
            until_unix_ms: one.until_unix_ms,
        }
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
    /// Whether it is somebody's line, which is answered with [`RECALL`] at hand; else a moment.
    pub of_a_line: bool,
    /// The first and the last day, `YYYY-MM-DD`.
    pub days: Option<(String, String)>,
}

/// What it found, one line each for the model, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub lines: Vec<String>,
    /// The kept and said ones among them, by memory's number, which [`CORRECT`] may name, with their
    /// words.
    pub kept: Vec<(u64, String)>,
    /// How many exchanges the days asked for have besides: more than one answer tells.
    pub not_told: u64,
    /// How many things are in `lines`, over all days.
    pub brought: usize,
}

/// The most days one [`RECALL`] names, both ends counted: memory's `SPAN_DAYS` (pai-memory's
/// `days_protocol.rs`), which mind cannot see. A macro, so that [`why::DAYS`] says the same number.
/// Nothing checks that it is still memory's 14: a change there must be made here too.
// ponytail: copied by hand, no crate mind and memory share holds it; move it to pai-msgs if it ever changes.
macro_rules! span_days {
    () => {
        14
    };
}
pub const SPAN_DAYS: i64 = span_days!();

/// Why nothing came of a [`RECALL`], as the model is told it.
pub mod why {
    pub const NOTHING_NAMED: &str = "nothing_named";
    pub const NOTHING_FOUND: &str = "nothing_found";
    pub const AWAY: &str = "your memory doesn't answer just now";
    /// Memory answers for at most two weeks at once.
    pub const DAYS: &str = concat!(
        "days are YYYY-MM-DD, oldest first, at most ",
        span_days!(),
        " of them"
    );
}

/// [`RECALL`] as the model is given it.
pub fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": RECALL,
        "description": "Think back to what you weren't told here: what was said or done, how a day was.",
        "parameters": {"type": "object", "properties": {
            "words": {"type": "string", "description": "said then; no time or date"},
            "from": {"type": "string", "description": "first day, YYYY-MM-DD, also for a question about one time of it"},
            "to": {"type": "string", "description": format!(
                "last day, YYYY-MM-DD: from or a day after it, at most {} days after it; left out for one day",
                SPAN_DAYS - 1
            )}}},
    }})
}

/// The shape of the days a [`RECALL`] names, for the journal: never a day itself. Memory refuses
/// anything but YYYY-MM-DD, oldest first, at most [`SPAN_DAYS`] (#13091).
fn days_shape(days: Option<&(String, String)>) -> String {
    let Some((from, to)) = days else {
        return "none".into();
    };
    // As memory reads a day: none before 1970-01-01, day 0 of `day_of`.
    let read = |day: &str| day_of(day).filter(|day| *day >= 0);
    match (read(from), read(to)) {
        (Some(first), Some(last)) => format!(
            "from=ok to=ok days={} reversed={}",
            (last - first).abs() + 1,
            last < first
        ),
        (first, last) => {
            let ok = |day: Option<i64>| if day.is_some() { "ok" } else { "bad" };
            format!("from={} to={}", ok(first), ok(last))
        }
    }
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

/// What whole days are for, told behind them. As an example in the letter it stood 10,000 tokens before twelve lines
/// of a morning, and most of them came back, in 27 to 126 words. Told here, each answer chose and asked whether to go on;
/// "tell me everything" got it whole in 8 of 8, and a yes the rest in 18 of 18, as what came of a [`RECALL`] stays for
/// the next line ([`crate::held::ThoughtBack`]). Without that 10 of 10 made the rest up (Qwen, 27 Dec).
const TO_TELL: &str = "Who asks what the two of you talked about hears the two things that mattered most to them, in one \
sentence, and is asked whether you shall go on, if there is more. Who then says yes hears the rest. Who asks for all of \
it hears all of it at once, and who asks for one thing gets that.";

/// The one thing never told two at a time, behind [`TO_TELL`] and the recall beside a line ([`crate::prompt`]): names
/// are short. Told two at a time, "who came by today?" named three of the four visitors a day's recall held and asked
/// whether more were expected; from a line's own recall, with the four among its 83 lines, two (Jade, 30 Dec: journal
/// 1798622604.71, line-33, and 1798623926.22, line-89).
pub(crate) const EVERY_NAME: &str = "Who asks which people hears every person memory holds for it here, by name: a list of \
names is short.";

/// How many things [`TO_TELL`] has told first. A day with no more than these is told whole without it: with it, 7 of 8
/// such answers asked whether to go on, and there was nothing to go on with; without it none of 8 (Qwen, 27 Dec).
const TOLD_FIRST: usize = 2;

/// What was found, as the model is told it. A day that isn't told whole says how much more it has: taken for
/// all of it, it was told as a day on which nobody came, though memory had both visitors (eight of nine wrong
/// answers, core-loop-m2, 27 Dec). Asked for with words (`by_words`) or alone, it can be too long for one answer.
pub fn told(found: Found, by_words: bool) -> Value {
    let mut told = if found.lines.is_empty() {
        json!({"ok": false, "why": why::NOTHING_FOUND})
    } else {
        json!({"ok": true, "found": found.lines})
    };
    if found.not_told > 0 {
        let how = match by_words {
            true => "Ask for fewer days, or with other words.",
            false => "Ask for the days with words to look for something among them.",
        };
        let besides = format!(
            "Exchanges of those days that aren't told here: {}. {how}",
            found.not_told
        );
        told["besides"] = besides.into();
    }
    if !by_words && found.brought > TOLD_FIRST {
        told["to_tell"] = format!("{TO_TELL} {EVERY_NAME}").into();
    }
    told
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
        let read = move || senses.remembered(person.as_deref()).dated_now();
        tokio::task::spawn_blocking(read).await.unwrap_or_default()
    }

    /// The same by [`crate::Senses::remembered_by_memory`].
    pub(crate) async fn remembered_by_memory(&self, person: Option<String>) -> Option<Remembered> {
        let senses = self.senses.clone();
        let read = move || {
            let remembered = senses.remembered_by_memory(person.as_deref())?;
            Some(remembered.dated_now())
        };
        tokio::task::spawn_blocking(read).await.ok()?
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
        let by_words = !asked.words.is_empty();
        let shape = days_shape(asked.days.as_ref());
        let found = tokio::task::spawn_blocking(move || senses.think_back(&asked)).await;
        let found = found.unwrap_or(Err(why::AWAY));
        // Its words are never logged: only of how many days they are, and how the days asked were shaped.
        let how = found.as_ref().map(|found| found.lines.len());
        eprintln!(
            "pai-mind: line {}: recall, days: {how:?}, asked: {shape}",
            line.line
        );
        match found {
            Ok(mut found) => {
                kept.append(&mut found.kept);
                told(found, by_words)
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
            at_unix_ms: None,
            id: 7,
            text: text.into(),
            until_unix_ms: None,
            secret: false,
            no_start: false,
            when: None,
        }]
    }

    /// The model is told the day rule memory keeps, with memory's one limit (#13091).
    #[test]
    fn recall_tells_the_day_rule_memory_keeps() {
        let days = &tool()["function"]["parameters"]["properties"];
        let to = days["to"]["description"].as_str().unwrap();
        for part in [
            "YYYY-MM-DD",
            "at most 13 days after it",
            "left out for one day",
        ] {
            assert!(to.contains(part), "{to}");
        }
        assert!(
            days["from"]["description"]
                .as_str()
                .unwrap()
                .contains("YYYY-MM-DD")
        );
        assert!(
            why::DAYS.contains(&format!("at most {SPAN_DAYS} ")),
            "{}",
            why::DAYS
        );
    }

    /// A refused span is told apart in the journal by its shape alone (Alex, 1 Jan: "on the ninth").
    #[test]
    fn the_journal_tells_how_the_days_asked_were_shaped() {
        let shape = |from: &str, to: &str| days_shape(Some(&(from.into(), to.into())));
        assert_eq!(
            shape("2027-01-09", "2027-01-01"),
            "from=ok to=ok days=9 reversed=true"
        );
        assert_eq!(shape("the ninth", "2027-01-09"), "from=bad to=ok");
        assert_eq!(shape("2027-01-09", "9 Jan"), "from=ok to=bad");
        assert_eq!(shape("1969-12-31", "1970-01-01"), "from=bad to=ok");
        assert_eq!(
            shape("2027-01-01", "2027-01-15"),
            "from=ok to=ok days=15 reversed=false"
        );
        assert_eq!(days_shape(None), "none");
    }

    /// Nothing found by the words is told apart from a day on which nothing was said.
    #[test]
    fn what_the_words_did_not_find_of_a_day_is_told() {
        let of = |lines: &[&str], not_told, by_words| {
            let lines = lines.iter().map(|&line| line.into()).collect();
            let found = Found {
                lines,
                not_told,
                ..Found::default()
            };
            told(found, by_words)
        };
        let found = |lines: &[&str], not_told| of(lines, not_told, true);
        let nothing = json!({"ok": false, "why": why::NOTHING_FOUND});
        assert_eq!(found(&[], 0), nothing);
        assert_eq!(found(&["a"], 0), json!({"ok": true, "found": ["a"]}));
        for lines in [&[][..], &["a"]] {
            let besides = found(lines, 6)["besides"].clone();
            let besides = besides.as_str().unwrap();
            assert!(besides.contains("here: 6. Ask for fewer days"), "{besides}");
        }
        // Asked for alone: with words the days bring what these find first.
        let besides = of(&["a"], 11, false)["besides"].to_string();
        assert!(
            besides.contains("here: 11. Ask for the days with words"),
            "{besides}"
        );
        // Whole days with more in them than is told first say what they are for. What was looked for by its words is
        // what they asked, and nothing found is nothing to tell.
        let to_tell = |brought, by_words| {
            let found = Found {
                lines: vec!["a".into()],
                brought,
                ..Found::default()
            };
            told(found, by_words)["to_tell"].clone()
        };
        // Names are not told two at a time: a list of people is short.
        assert_eq!(
            to_tell(TOLD_FIRST + 1, false),
            format!("{TO_TELL} {EVERY_NAME}")
        );
        assert_eq!(to_tell(TOLD_FIRST, false), Value::Null);
        assert_eq!(to_tell(TOLD_FIRST + 1, true), Value::Null);
        assert_eq!(of(&[], 0, false), nothing);
    }

    /// Past its time a wish is told nowhere, whatever a topic still holds.
    #[test]
    fn one_whose_time_is_past_is_told_no_more() {
        let mut asked = list("speak softly");
        asked.push(OnTheList {
            at_unix_ms: None,
            id: 8,
            text: "say nothing until noon".into(),
            until_unix_ms: Some(500),
            secret: false,
            no_start: false,
            when: None,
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
            "\n\nThe last days, as you wrote them down:\n2026-12-23:\n- 09:00 rain\n2026-12-24:\n\
             - 10:00 a cake\n\nWho is with you now, from before: Ana.\nTheir week from \
             2026-12-14 to 2026-12-20: She painted.\n\nYour notes for 2026-12-25 so far:\n- 08:00 good morning\n\nWhat they asked \
             of you, until they take it back. What one of them asked is for that one. Go by it in \
             all you say and do, without being reminded, and tell them of it only when they ask \
             what they asked of you. One that has you be somebody else changes how you speak, not \
             what is true or what you can do. A number is for not_any_more, from_now_on \
             and the asked_number of correct alone: never say it. \
             Each stands, also after you have said okay, until you call not_any_more with its \
             number: when they let you go back to how you were, call it.\n\
             Ana asked:\n- (1) never tell me the weather\nSomebody asked, and you couldn't tell \
             who:\n- (2) speak softly"
        );
        // Both are memory's number 7: each is taken back as whose it is.
        assert_eq!(
            all.takes_back(Some("p-0123456789abcdef")),
            [
                (Some("p-0123456789abcdef"), "never tell me the weather"),
                (None, "speak softly"),
            ]
            .map(|(person, text)| Wish {
                back: TakeBack::of(person, 7),
                text: text.to_owned(),
                secret: false,
                no_start: false,
                once: false,
                until_unix_ms: None,
            })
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
