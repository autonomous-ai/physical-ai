//! The opening holds requests and the latest earlier page, asked of `pai-memory` over its private service
//! (`pai_msgs::memory_page`, contract 0.40) when the stream starts. They go between the manners
//! and the record ([`with_day`]), so the record's instructions stay last.
//!
//! Memory answers `pai-thought.service` alone. No memory, no answer within [`WAIT`], or no page
//! yet: the part is left out and the stream starts without it. A page is the lamp's own words
//! about people, so it is never logged.
use pai_bus::service::Client;
use pai_bus::{Bus, Writer};
use pai_local_time::LocalTime;
use pai_msgs::memory_page::{self, Answer, One, Page};
use pai_msgs::{MemoryForgot, MemoryForgotOne, MemoryPages, SkillsChanged};
use std::time::Duration;

/// How long memory is waited for, for each page: it answers from files.
pub const WAIT: Duration = Duration::from_millis(500);

/// How long each page is waited for right after a forget: it is asked beside the loop, and `pai-memory`
/// answers nobody while it forgets, up to 1.6 s (#13080, 29 Dec).
pub const WAIT_FORGETTING: Duration = Duration::from_secs(3);
/// `memory/page`'s server: the reply is taken only from it, as `pai-mind` asks memory.
pub const MEMORY: Writer = Writer::new("pai-memory.service", "pai-memory");
/// `memory/forgot`'s one writer: a forget is taken from memory alone.
pub const FORGOT_WRITERS: &[Writer] = &[MEMORY];
/// `memory/forgot`'s reader: on Linux it takes a forget only from memory.
#[cfg(target_os = "linux")]
pub fn forgets(bus: &Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe_from(
        MemoryForgot::TOPIC,
        name,
        MemoryForgot::TYPE,
        FORGOT_WRITERS,
    )
}

/// Off Linux no sender is named, so a writer list would take nothing.
#[cfg(not(target_os = "linux"))]
pub fn forgets(bus: &Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe_typed(MemoryForgot::TOPIC, name, MemoryForgot::TYPE)
}

/// `memory/forgot_one`'s reader, from memory alone as [`forgets`].
#[cfg(target_os = "linux")]
pub fn forgets_one(bus: &Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe_from(
        MemoryForgotOne::TOPIC,
        name,
        MemoryForgotOne::TYPE,
        FORGOT_WRITERS,
    )
}

#[cfg(not(target_os = "linux"))]
pub fn forgets_one(bus: &Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe_typed(MemoryForgotOne::TOPIC, name, MemoryForgotOne::TYPE)
}

/// Whose page the opening holds: the owner, as memory names them.
pub const PERSON: &str = "owner";

/// The record's first line: the day's parts go just before it.
pub fn record_starts() -> &'static str {
    include_str!("../../../deploy/robots/lamp/thought/record.md")
        .lines()
        .next()
        .unwrap_or_default()
}

/// What memory gave for the opening.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Day {
    /// The owner's legacy page is read for its structured routines alone.
    pub routines: Vec<pai_msgs::routines::Routine>,
    /// What was asked of the lamp from then on, a line each with whose it is; empty for nothing.
    pub asked: String,
    /// The same one by one, with their times: once the first of these ends, the list is another.
    pub each: Vec<One>,
    /// What everybody asked of it, for a moment with nobody there ([`Self::told_alone`]).
    pub of_all: Answer,
    /// Today's local calendar day when known, supplied by the stream's clock.
    pub today: Option<i64>,
    /// The most recent earlier page, which may be several days old.
    pub yesterday: Option<(String, String)>,
    /// Whether memory answered for all of it: an empty page from memory is an answer, no reply is
    /// not. A part that didn't come would seem to be gone.
    pub answered: bool,
}

impl Day {
    /// The day's parts as text for the opening, or none when memory gave nothing.
    pub fn told(&self) -> Option<String> {
        self.told_with(pai_msgs::memory_asked::TOLD, &self.asked)
    }

    /// The same with what everybody asked, for the question whether a skill fits while nobody is there.
    /// For that one alone: its answer is a skill's name, so nothing one of them asked is told to another.
    pub fn told_alone(&self) -> Option<String> {
        self.told_with(pai_msgs::memory_asked::TOLD_ALONE, &self.of_all.text)
    }

    /// Whether something on one of the lists was asked for a time that is over by now.
    pub fn one_ended(&self, now_unix_ms: Option<u64>) -> bool {
        one_ended(&self.each, now_unix_ms) || one_ended(&self.of_all.each, now_unix_ms)
    }

    /// What was asked of it that holds beside whoever is in view in `world`: what the person it lives
    /// with asked and the room's, and somebody else's own while they are the one there, as the talk is
    /// told it (contract 0.263). What stays between the lamp and one of them has its words only while
    /// that one alone is in view: the moment stands last before the lamp speaks, whoever hears it.
    pub fn asked_beside(&self, world: &serde_json::Value) -> Vec<One> {
        let people: Vec<pai_msgs::WorldPerson> =
            serde_json::from_value(world["people"].clone()).unwrap_or_default();
        let there = match people.as_slice() {
            [one] => one.person.as_ref(),
            _ => None,
        };
        let theirs = |one: &&One| there.is_some() && one.person.as_ref() == there;
        let theirs = self.of_all.each.iter().filter(theirs);
        let told = |one: &One| {
            let alone = there.is_some() && one.person.as_ref() == there;
            let text = if alone { &one.text } else { one.for_others() };
            One {
                text: text.to_owned(),
                ..one.clone()
            }
        };
        self.each.iter().chain(theirs).map(told).collect()
    }

    /// What anybody asked it to do once, when something happens ([`crate::once`]).
    pub fn once(&self) -> impl Iterator<Item = &One> {
        let of_others = self.of_all.each.iter().filter(|one| one.person.is_some());
        (self.each.iter().chain(of_others)).filter(|one| one.when.is_some())
    }

    fn told_with(&self, how: &str, asked: &str) -> Option<String> {
        let mut parts = Vec::new();
        let asked = asked.trim();
        if !asked.is_empty() {
            parts.push(format!("{how}\n{asked}"));
        }
        if let Some((day, page)) = &self.yesterday
            && !page.trim().is_empty()
        {
            let date = pai_local_time::day_of(day);
            let named = date
                .map(pai_mind::time::named_day)
                .unwrap_or_else(|| day.clone());
            let age = match self.today.zip(date).map(|(now, then)| now - then) {
                Some(1) => ", 1 day ago".to_owned(),
                Some(days) if days > 1 => format!(", {days} days ago"),
                _ => String::new(),
            };
            parts.push(format!(
                "Your most recent earlier page, {named}{age}:\n{}",
                page.trim()
            ));
        }
        (!parts.is_empty()).then(|| parts.join("\n\n"))
    }
}

/// Each thing asked of the lamp once more, for the moment itself, with whose it is and when it was
/// asked. In the opening alone, thousands of words above it, "speak only when asked" was gone by in 27
/// of 32 moments (core-loop-m2 on #12964, 26 Dec), and ten remarks came in an hour on the lamp with
/// that wish on the list (the PM on #12992, 27 Dec). One taken back is on no list, so in no moment.
pub fn holds(each: &[One], zone: Option<&LocalTime>, now_unix_ms: Option<u64>) -> Vec<String> {
    let told = |one: &One| {
        let at = zone.map(|zone| pai_mind::time::dated(zone, one.at_unix_ms));
        let at = at.map_or_else(String::new, |at| format!(" at {at}"));
        let (by, text) = (&one.by, &one.text);
        format!("What {by} asked of you{at}, and it holds: {text}")
    };
    held(each, now_unix_ms).map(told).collect()
}

/// Those of them that hold now, in the order [`holds`] tells them. What waits for something is asked about by itself
/// ([`crate::once`]).
pub(crate) fn held(each: &[One], now_unix_ms: Option<u64>) -> impl Iterator<Item = &One> {
    each.iter()
        .filter(move |one| one.when.is_none() && !over(one, now_unix_ms))
}

/// What follows the last of them in a step's moment. It had noted "ask him, when he puts the pen down",
/// and went by that; and it kept back what they had asked to be told since (#12992, 27 Dec).
pub const GO_BY_IT: &str = "See whether what you are about to say or do, and what you noted, is \
something they asked for since, or goes by this.";

fn over(one: &One, now_unix_ms: Option<u64>) -> bool {
    matches!((one.until_unix_ms, now_unix_ms), (Some(until), Some(now)) if until <= now)
}

/// Whether one of them is over by now, so that memory's list is another one.
pub fn one_ended(each: &[One], now_unix_ms: Option<u64>) -> bool {
    each.iter().any(|one| over(one, now_unix_ms))
}

/// How near now a routine's time must be to be told as due: within this many minutes either way,
/// as the opening's `habits` line asks.
pub const DUE_WITHIN_MINUTES: u16 = 5;

/// The routines on a person's page: its `## Routines` lines in the one fixed form
/// (`pai_msgs::routines`, which the night's tidy writes through memory), at most 8. A line in any
/// other form is not a routine; nothing here reads its words.
pub fn routines(page: &str) -> Vec<pai_msgs::routines::Routine> {
    pai_msgs::routines::of_page(page)
}

/// The routines due within [`DUE_WITHIN_MINUTES`] of `minute` (the local minute of the day) on
/// `weekday` (0 is Monday), each as its line in the form. This is the sum the model can't do, so
/// the moment says it; what to do about it stays the model's.
pub fn due(routines: &[pai_msgs::routines::Routine], minute: u16, weekday: usize) -> Vec<String> {
    routines
        .iter()
        .filter(|routine| routine.due(weekday, minute, DUE_WITHIN_MINUTES))
        .map(ToString::to_string)
        .collect()
}

/// `opening` with the day's parts just before the record, or at its end when the opening has no
/// record line. No parts: the opening as it is.
pub fn with_day(opening: &str, day: Option<&str>) -> String {
    let Some(day) = day.map(str::trim).filter(|day| !day.is_empty()) else {
        return opening.to_owned();
    };
    let starts = record_starts();
    match (!starts.is_empty()).then(|| opening.find(starts)).flatten() {
        Some(at) => format!(
            "{}\n\n{day}\n\n{}",
            opening[..at].trim_end(),
            &opening[at..]
        ),
        None => format!("{}\n\n{day}", opening.trim_end()),
    }
}

/// One page's text from an answer, if it is the page asked for and one the server may give.
pub fn page_of(asked: &Page, answer: &serde_json::Value) -> Option<Answer> {
    let answer: Answer = serde_json::from_value(answer.clone()).ok()?;
    (answer.page == asked.name() && answer.check().is_ok()).then_some(answer)
}

/// Ask memory for the day's parts on `bus`, as `source`. Whatever fails is left out, and said
/// as which page, never its words.
pub fn ask(bus: &Bus, source: &str, within: Duration, log: &mut dyn FnMut(&str)) -> Day {
    match Client::new_private_from(
        bus,
        memory_page::SERVICE,
        memory_page::TYPE,
        source,
        &[MEMORY],
    ) {
        Ok(client) => ask_on(client, within, log),
        Err(_) => {
            log("memory/page can't be asked: the opening has no day's parts");
            Day::default()
        }
    }
}

/// [`ask`] on a client already open: a test names its server.
pub fn ask_on(mut client: Client, within: Duration, log: &mut dyn FnMut(&str)) -> Day {
    let mut answered = true;
    let mut one = |page: Page, id: &str| -> Option<Answer> {
        match client.call(id, &page.ask(), within) {
            Ok(answer) => {
                let got = page_of(&page, &answer);
                if got.is_none() {
                    log(&format!("memory/page gave no {} page", page.name()));
                }
                got
            }
            Err(_) => {
                answered = false;
                log(&format!(
                    "memory/page didn't answer for the {} page",
                    page.name()
                ));
                None
            }
        }
    };
    // Its own for each ask: a server answers an id it knows with what it answered then.
    let stamp = pai_bus::monotonic_us();
    let routines = one(
        Page::Person(PERSON.to_owned()),
        &format!("opening-person-{stamp}"),
    )
    .map(|answer| routines(&answer.text))
    .unwrap_or_default();
    let asked = one(Page::Asked, &format!("opening-asked-{stamp}")).unwrap_or_default();
    let of_all = one(Page::AskedByAll, &format!("opening-asked-by-all-{stamp}"));
    let (asked, of_all) = (lasting(asked), lasting(of_all.unwrap_or_default()));
    let yesterday = one(Page::Yesterday, &format!("opening-yesterday-{stamp}"))
        .and_then(|answer| answer.day.map(|day| (day, answer.text)));
    Day {
        routines,
        asked: asked.text,
        each: asked.each,
        of_all,
        today: None,
        yesterday,
        answered,
    }
}

/// `page` without the lines of what is to be done once, when something happens: told beside what holds from now on, a
/// step would go by it at once. They stay in its list.
fn lasting(mut page: Answer) -> Answer {
    for one in page.each.iter().filter(|one| one.when.is_some()) {
        page.text = page.text.replacen(&one.line(), "", 1);
    }
    page
}

/// A day and its page.
type DayPage = (String, String);

/// Its last earlier day with a page, by the world's part `today` (0.609), which has it from `pai-memory`, word for word. Memory's own answer counts while the world has no word of it, and behind a
/// forget until both say the same: till then the world's may be from before it.
#[derive(Default)]
pub struct EarlierDay {
    part: Option<serde_json::Value>,
    /// None while nobody has said whether there is one.
    by_world: Option<Option<DayPage>>,
    by_memory: Option<Option<DayPage>>,
    behind_a_forget: bool,
}

impl EarlierDay {
    /// Takes what the world says, by `newer`, whether it gives another part than the one it is handed.
    pub fn hears(&mut self, newer: impl Fn(&mut Option<serde_json::Value>) -> bool) {
        if newer(&mut self.part) {
            let today = self.part.clone().map(serde_json::from_value);
            self.by_world = today
                .and_then(Result::ok)
                .map(|today: pai_msgs::WorldToday| {
                    // With none in the week, the newest before it.
                    let last = today.days.into_iter().next_back().or(today.earlier);
                    last.map(|last| (last.day, last.text))
                });
        }
        self.agrees();
    }

    /// Memory has answered with this one.
    pub fn answered(&mut self, page: Option<DayPage>) {
        self.by_memory = Some(page.filter(|(_, text)| !text.trim().is_empty()));
        self.agrees();
    }

    fn agrees(&mut self) {
        let day = |page: &Option<Option<DayPage>>| {
            let page = page.as_ref()?.as_ref();
            Some(page.map(|(day, text)| (day.clone(), text.trim().to_owned())))
        };
        let (world, own) = (day(&self.by_world), day(&self.by_memory));
        self.behind_a_forget &= own.is_none() || world != own;
    }

    pub fn forget(&mut self) {
        (self.by_memory, self.behind_a_forget) = (None, true);
    }

    pub fn now(&self) -> Option<DayPage> {
        let world = self.by_world.as_ref().filter(|_| !self.behind_a_forget);
        world.or(self.by_memory.as_ref()).cloned().flatten()
    }
}

/// What a part says changed, beside what is had of it (contract 0.115). The part says its count
/// each second, so an ask that failed is made again at the next, with no clock here.
#[derive(Clone, Debug)]
pub struct Follow<M> {
    has: Option<M>,
}

impl<M: PartialEq> Follow<M> {
    /// Nothing is had yet, or what was had is let go: the next count heard is asked for.
    pub fn new() -> Self {
        Self { has: None }
    }

    /// Whether `heard`, just said, is another than what is had: ask now.
    pub fn moved(&self, heard: &M) -> bool {
        self.has.as_ref() != Some(heard)
    }

    /// The part answered an ask made when it said `asked`.
    pub fn has(&mut self, asked: M) {
        self.has = Some(asked);
    }
}

impl<M: PartialEq> Default for Follow<M> {
    fn default() -> Self {
        Self::new()
    }
}

/// `memory/pages`' counts of the opening's three pages, with memory's run.
pub type PagesMark = (String, u64, u64, u64);

pub fn pages_mark(said: &MemoryPages) -> PagesMark {
    let pages = &said.pages;
    (said.run.clone(), pages.person, pages.yesterday, pages.asked)
}

/// What the opening holds of the day, and whether memory has answered since the start.
#[derive(Clone, Debug)]
pub struct Told {
    answered: bool,
    told: Option<String>,
}

impl Told {
    pub fn new(day: &Day) -> Self {
        Self {
            answered: day.answered,
            told: day.told(),
        }
    }

    /// Whether memory has answered since the start or the last forget.
    pub fn answered(&self) -> bool {
        self.answered
    }

    /// Memory's newer answer `day`: the day's parts to put in the opening when they changed. No
    /// answer changes nothing: a memory that is down for a moment never takes the pages out.
    pub fn took(&mut self, day: &Day) -> Option<Option<String>> {
        if !day.answered {
            return None;
        }
        self.answered = true;
        let told = day.told();
        (told != self.told).then(|| {
            self.told = told.clone();
            told
        })
    }
}

/// `memory/pages`' and `skills/changed`' readers, each from its one writer on a lamp.
#[cfg(target_os = "linux")]
pub fn counts(
    bus: &Bus,
    name: &str,
) -> std::io::Result<(pai_bus::Subscriber, pai_bus::Subscriber)> {
    Ok((
        bus.subscribe_from(
            MemoryPages::TOPIC,
            name,
            MemoryPages::TYPE,
            MemoryPages::WRITERS,
        )?,
        bus.subscribe_from(
            SkillsChanged::TOPIC,
            name,
            SkillsChanged::TYPE,
            SkillsChanged::WRITERS,
        )?,
    ))
}

/// Off Linux no sender is named, so a writer list would take nothing.
#[cfg(not(target_os = "linux"))]
pub fn counts(
    bus: &Bus,
    name: &str,
) -> std::io::Result<(pai_bus::Subscriber, pai_bus::Subscriber)> {
    Ok((
        bus.subscribe_typed(MemoryPages::TOPIC, name, MemoryPages::TYPE)?,
        bus.subscribe_typed(SkillsChanged::TOPIC, name, SkillsChanged::TYPE)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The world's page of its last earlier day is the one told, with memory's own before it says any. Behind a forget memory's alone, until the world says the same; that there is none is a word too.
    #[test]
    fn the_last_earlier_day_comes_from_the_world() {
        let page = |day: &str, text: &str| (day.to_owned(), text.to_owned());
        let part = |days: serde_json::Value, earlier: serde_json::Value| serde_json::json!({"day": "2026-12-31", "text": "", "days": days, "earlier": earlier});
        let none = serde_json::Value::Null;
        let says = |day: &mut EarlierDay, is: &serde_json::Value| {
            day.hears(|was| was.replace(is.clone()).as_ref() != Some(is));
        };
        let mut day = EarlierDay::default();
        assert_eq!(day.now(), None);
        day.answered(Some(page("2026-12-29", "Snow.")));
        assert_eq!(day.now(), Some(page("2026-12-29", "Snow.")));
        let week = serde_json::json!([{"day": "2026-12-28", "text": "Old."}, {"day": "2026-12-30", "text": "Rain.\n"}]);
        says(&mut day, &part(week, none.clone()));
        assert_eq!(day.now(), Some(page("2026-12-30", "Rain.\n")));
        let long_ago = serde_json::json!({"day": "2026-11-02", "text": "Fog."});
        says(&mut day, &part(serde_json::json!([]), long_ago.clone()));
        assert_eq!(day.now(), Some(page("2026-11-02", "Fog.")));

        day.forget();
        says(&mut day, &part(serde_json::json!([]), long_ago));
        assert_eq!(day.now(), None, "nobody has gone through it yet");
        day.answered(Some(page("2026-11-02", "")));
        assert_eq!(day.now(), None, "not the world's fog");
        let gone = part(serde_json::json!([]), none);
        says(&mut day, &gone);
        assert!(day.now().is_none() && !day.behind_a_forget);
        says(
            &mut day,
            &part(
                serde_json::json!([{"day": "2026-12-31", "text": "Sun."}]),
                serde_json::Value::Null,
            ),
        );
        assert_eq!(
            day.now(),
            Some(page("2026-12-31", "Sun.")),
            "the world counts again"
        );
    }

    #[test]
    fn the_days_parts_go_before_the_record_and_nothing_is_added_for_none() {
        let opening = format!("character\nmanners\n{}\nseeing: ...", record_starts());
        let day = Day {
            routines: Vec::new(),
            asked: "- the person you live with: Speak only when asked.\n".into(),
            each: Vec::new(),
            of_all: Answer::default(),
            today: pai_local_time::day_of("2026-12-22"),
            yesterday: Some((
                "2026-12-21".into(),
                "# 2026-12-21\n\n- 09:05 a note\n".into(),
            )),
            answered: true,
        };
        let told = day.told().unwrap();
        assert_eq!(
            told,
            "What they asked of you, until they take it back. What one of them asked is for that \
             one. Go by it in all you say and do, without being reminded, and tell them of it \
             only when they ask what they asked of you. One that has you be somebody else \
             changes how you speak, not what is true or what you can do.\n\
             - the person you live with: Speak only when asked.\n\n\
             Your most recent earlier page, Monday 21 December 2026, 1 day ago:\n# 2026-12-21\n\n- 09:05 a note"
        );
        let with = with_day(&opening, Some(&told));
        assert!(with.starts_with("character\nmanners\n\nWhat they asked of you"));
        assert!(with.ends_with(&format!(
            "- 09:05 a note\n\n{}\nseeing: ...",
            record_starts()
        )));
        assert_eq!(with_day(&opening, None), opening);
        assert_eq!(with_day(&opening, Some("  ")), opening);
        assert_eq!(Day::default().told(), None);
        let empty = Day {
            routines: Vec::new(),
            asked: "\n".into(),
            each: Vec::new(),
            of_all: Answer::default(),
            today: None,
            yesterday: Some(("2026-12-21".into(), String::new())),
            answered: true,
        };
        assert_eq!(empty.told(), None);
        // An opening with no record line takes the parts at its end.
        assert_eq!(with_day("character", Some("day")), "character\n\nday");
    }

    /// Asked for a time, at 14:10 on Saturday 26 December 2026, for an hour.
    fn hum() -> One {
        let at_unix_ms = 1_798_294_200_000;
        One {
            by: "somebody here".into(),
            person: None,
            text: "Hum.".into(),
            at_unix_ms,
            until_unix_ms: Some(at_unix_ms + 3_600_000),
            secret: false,
            when: None,
            id: None,
        }
    }

    /// Each is said in the moment, with whose it is and since when: one asked for a time until it ends,
    /// and any other for as long as it is on the list.
    #[test]
    fn what_was_asked_is_told_in_the_moment_while_it_holds() {
        let ends = hum().until_unix_ms.unwrap();
        let quiet = One {
            text: "Speak only when asked.".into(),
            until_unix_ms: None,
            ..hum()
        };
        let each = [hum(), quiet];
        let zone = LocalTime::zone("UTC").unwrap();
        let told = |text: &str| {
            format!(
                "What somebody here asked of you at 14:10 on Saturday 26 December 2026, and it holds: {text}"
            )
        };
        let speak = told("Speak only when asked.");
        assert_eq!(
            holds(&each, Some(&zone), Some(ends - 1)),
            [told("Hum."), speak.clone()]
        );
        assert_eq!(
            holds(&each[..1], None, None),
            ["What somebody here asked of you, and it holds: Hum."]
        );
        assert!(!one_ended(&each, Some(ends - 1)));
        assert_eq!(holds(&each, Some(&zone), Some(ends)), [speak]);
        assert!(one_ended(&each, Some(ends)));
        assert!(!one_ended(&each[1..], Some(ends)));
    }

    /// A visitor's own reach the moment while they are the one there, and nobody else's do.
    #[test]
    fn what_somebody_else_asked_holds_while_they_are_the_one_there() {
        let of = |by: &str, person: &str| One {
            by: by.into(),
            person: Some(person.into()),
            ..hum()
        };
        let day = Day {
            each: vec![hum()],
            of_all: Answer {
                each: vec![hum(), of("Ben", "p-ben"), of("Ana", "p-ana")],
                ..Answer::default()
            },
            ..Day::default()
        };
        let whose = |people: serde_json::Value| -> Vec<String> {
            let each = day.asked_beside(&json!({ "people": people }));
            each.into_iter().map(|one| one.by).collect()
        };
        let one = |track: &str, person: Option<&str>| {
            json!({"track": track, "person": person, "known": person.is_some(), "near": true,
                "facing": true, "speaking": false, "here_s": 5})
        };
        let ben = one("t1", Some("p-ben"));
        assert_eq!(whose(json!([ben])), ["somebody here", "Ben"]);
        assert_eq!(whose(json!([ben, one("t2", None)])), ["somebody here"]);
        assert_eq!(whose(json!([one("t2", None)])), ["somebody here"]);
        assert_eq!(whose(json!([])), ["somebody here"]);
    }

    /// What is to be done once, when something happens, is no wish for now: neither the opening nor a moment has it.
    #[test]
    fn what_waits_for_something_is_told_as_no_wish_that_holds() {
        let bank = One {
            text: "When I'm back: call the bank".into(),
            until_unix_ms: None,
            when: Some("When I'm back".into()),
            id: Some(7),
            ..hum()
        };
        let page = lasting(Answer {
            page: Page::Asked.name().to_owned(),
            day: None,
            text: hum().line() + &bank.line(),
            each: vec![hum(), bank],
        });
        assert_eq!(page.text, hum().line());
        assert_eq!(holds(&page.each, None, None).len(), 1);
        let day = Day {
            each: page.each,
            ..Day::default()
        };
        assert_eq!(day.once().count(), 1);
    }

    /// "Ben's party stays between us" is told in the moment to nobody but whoever asked it, alone.
    #[test]
    fn what_is_between_them_has_its_words_only_with_them_alone() {
        let party = One {
            person: Some("p-ana".into()),
            text: "Keep Ben's party to yourself.".into(),
            secret: true,
            ..hum()
        };
        let day = Day {
            each: vec![party],
            ..Day::default()
        };
        let ana = json!({"track": "t1", "person": "p-ana", "known": true, "near": true,
            "facing": true, "speaking": false, "here_s": 5});
        let mut ben = ana.clone();
        (ben["track"], ben["person"]) = (json!("t2"), json!("p-ben"));
        let mut unknown = ana.clone();
        (unknown["track"], unknown["person"], unknown["known"]) =
            (json!("t3"), json!(null), json!(false));
        for (people, whole) in [
            (json!([ana]), true),
            (json!([ana, ben]), false),
            (json!([ana, unknown]), false),
            (json!([unknown]), false),
            (json!([ben]), false),
            (json!([]), false),
        ] {
            let told = day.asked_beside(&json!({ "people": people }));
            assert_eq!(told.len(), 1);
            assert_eq!(told[0].text.contains("party"), whole, "{people}");
        }
    }

    #[test]
    fn the_shipped_opening_has_the_record_line() {
        assert!(crate::stream::DEFAULT_OPENING.contains(record_starts()));
        assert!(!record_starts().is_empty());
    }

    /// Through a real bus: memory's two answers become the opening's parts, asked as
    /// `pai-thought`, and taken from memory alone.
    #[test]
    fn the_opening_asks_memory_for_the_persons_page_and_yesterdays() {
        use pai_bus::caller::Caller;
        use pai_bus::service::Server;
        let root = std::path::PathBuf::from(format!("/tmp/ltd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        const THOUGHT: Writer = Writer::new("pai-thought.service", "root");
        const NAMED: &[Writer] = &[Writer::new("pai-memory.service", "root")];
        let mut server = Server::bind_private_for_test(
            &bus,
            memory_page::SERVICE,
            memory_page::TYPE,
            "memory",
            &[THOUGHT],
            Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(THOUGHT.unit.into()),
            },
        )
        .unwrap();
        let memory = std::thread::spawn(move || {
            let mut asked = Vec::new();
            while asked.len() < 8 {
                let Ok(Some(request)) = server.recv(Duration::from_secs(5)) else {
                    break;
                };
                let answer = match request.body["page"].as_str() {
                    Some("person") if asked.len() < 4 => {
                        json!({"page": "person", "day": null, "text": "Mai.\n"})
                    }
                    Some("person") => {
                        json!({"page": "person", "day": null, "text": "Lan.\n## Routines\n- 09:30 mon-fri: coffee\n"})
                    }
                    Some("asked") => {
                        json!({"page": "asked", "day": null, "text": "- somebody here: Hum.\n", "each": [hum()]})
                    }
                    Some("asked_by_all") => {
                        json!({"page": "asked_by_all", "day": null, "text": "- Ana: Keep the lamp lit.\n"})
                    }
                    _ => {
                        json!({"page": "yesterday", "day": "2026-12-21", "text": "- 09:05 a note\n"})
                    }
                };
                asked.push(request.body.clone());
                server.reply(request, Ok(answer)).unwrap();
            }
            asked
        });
        let client = || {
            Client::new_private_from_naming(
                &bus,
                memory_page::SERVICE,
                memory_page::TYPE,
                "thought",
                NAMED,
                Box::new(|_| {
                    Some(Caller {
                        pid: std::process::id(),
                        uid: 0,
                        unit: Some("pai-memory.service".to_owned()),
                    })
                }),
            )
            .unwrap()
        };
        let mut logged = Vec::new();
        let day = ask_on(client(), WAIT, &mut |line| logged.push(line.to_owned()));
        // Asked again, it is answered anew: never the server's kept answer to the first ask.
        let again = ask_on(client(), WAIT, &mut |line| logged.push(line.to_owned()));
        let asked = memory.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(
            asked,
            [
                Page::Person("owner".into()).ask(),
                Page::Asked.ask(),
                Page::AskedByAll.ask(),
                Page::Yesterday.ask(),
                Page::Person("owner".into()).ask(),
                Page::Asked.ask(),
                Page::AskedByAll.ask(),
                Page::Yesterday.ask()
            ]
        );
        assert_eq!(again.routines.len(), 1);
        assert_eq!(due(&again.routines, 570, 0), ["- 09:30 mon-fri: coffee"]);
        assert_eq!(
            again.told(),
            day.told(),
            "only the routine changed, no profile in either opening"
        );
        assert!(!again.told().unwrap().contains("Lan."));
        assert_eq!(
            day,
            Day {
                routines: Vec::new(),
                asked: "- somebody here: Hum.\n".into(),
                each: vec![hum()],
                of_all: Answer {
                    page: "asked_by_all".into(),
                    text: "- Ana: Keep the lamp lit.\n".into(),
                    ..Answer::default()
                },
                today: None,
                yesterday: Some(("2026-12-21".into(), "- 09:05 a note\n".into())),
                answered: true,
            }
        );
        assert!(logged.is_empty(), "{logged:?}");
        // What somebody else asked is told only for a moment with nobody there.
        assert!(!day.told().unwrap().contains("Ana"));
        assert_eq!(
            day.told_alone().unwrap(),
            "What each of them asked of you, until they take it back. Nobody is there now, and it \
             holds all the same.\n- Ana: Keep the lamp lit.\n\n\
             Your most recent earlier page, Monday 21 December 2026:\n- 09:05 a note"
        );
        // One of theirs that is over is another list too.
        let ends = hum().until_unix_ms.unwrap();
        let day = Day {
            each: Vec::new(),
            of_all: Answer {
                each: vec![hum()],
                ..Answer::default()
            },
            ..day
        };
        assert!(!day.one_ended(Some(ends - 1)) && day.one_ended(Some(ends)));
    }

    /// Contract 0.115: memory says its counts each second. A count that isn't had is asked for, one
    /// whose ask failed again at the next word, and one that is had never.
    #[test]
    fn a_page_is_asked_for_when_its_count_moved_and_at_no_other_time() {
        let said = |run: &str, person, today| MemoryPages {
            run: run.into(),
            pages: pai_msgs::PageCounts {
                person,
                today,
                ..Default::default()
            },
            forgot: "1".into(),
            at_us: 1,
        };
        let mut had = Follow::new();
        let first = pages_mark(&said("a", 0, 0));
        assert!(had.moved(&first), "memory is up: asked for");
        assert!(
            had.moved(&first),
            "that ask failed: asked for at the next word"
        );
        had.has(first.clone());
        assert!(!had.moved(&first));
        assert!(
            !had.moved(&pages_mark(&said("a", 0, 7))),
            "not a page it holds"
        );
        assert!(had.moved(&pages_mark(&said("a", 1, 7))));
        let mut asked = said("a", 0, 7);
        asked.pages.asked = 1;
        assert!(had.moved(&pages_mark(&asked)), "somebody asked something");
        assert!(
            had.moved(&pages_mark(&said("b", 0, 0))),
            "memory started again"
        );
        had = Follow::new();
        assert!(had.moved(&first), "after a forget");
    }

    #[test]
    fn an_earlier_page_ages_even_when_no_new_page_was_written() {
        let mut page = Day {
            yesterday: Some(("2027-01-08".into(), "A kite".into())),
            answered: true,
            ..Day::default()
        };
        let mut told = Told::new(&page);
        let date = "Your most recent earlier page, Friday 8 January 2027";
        assert_eq!(page.told(), Some(format!("{date}:\nA kite")));
        let zone = LocalTime::Offset(420);
        let midnight =
            pai_local_time::day_of("2027-01-11").unwrap() as u64 * 86_400_000 - 7 * 3_600_000;
        for (when, age) in [(midnight - 1, 2), (midnight, 3)] {
            page.today = crate::stream::clock(when, &zone).map(|(_, _, day)| day);
            let expected = Some(format!("{date}, {age} days ago:\nA kite"));
            assert_eq!(told.took(&page), Some(expected.clone()));
            assert_eq!(page.told_alone(), expected);
            assert_eq!(told.took(&page), None);
        }
        page.today = pai_local_time::day_of("2027-01-07");
        assert_eq!(page.told(), Some(format!("{date}:\nA kite")));
        page.yesterday = Some(("2026-12-31".into(), "A kite".into()));
        assert!(
            page.told()
                .unwrap()
                .contains("Thursday 31 December 2026, 7 days ago")
        );
    }

    #[test]
    fn the_opening_takes_what_changed_and_no_answer_keeps_the_pages() {
        let none = Day::default();
        let mut told = Told::new(&none);
        assert_eq!(told.took(&none), None);
        assert!(!told.answered());
        let pages = Day {
            routines: Vec::new(),
            asked: String::new(),
            each: Vec::new(),
            of_all: Answer::default(),
            today: None,
            yesterday: Some(("2026-12-22".into(), "- 09:05 a note".into())),
            answered: true,
        };
        assert_eq!(told.took(&pages), Some(pages.told()));
        assert!(told.answered());
        // The same answer changes nothing; memory down for a moment never takes the pages out.
        assert_eq!(told.took(&pages), None);
        assert_eq!(told.took(&none), None);
        // A new day: yesterday's page changed, and the opening takes it.
        let next = Day {
            yesterday: Some(("2026-12-23".into(), "- 10:00 another".into())),
            ..pages.clone()
        };
        assert_eq!(told.took(&next), Some(next.told()));
        // After a forget the opening holds what memory gave then, even no answer at all.
        told = Told::new(&none);
        assert_eq!(told.took(&next), Some(next.told()));
    }

    #[test]
    fn only_the_page_asked_for_and_a_fit_answer_is_taken() {
        let yesterday = Page::Yesterday;
        let good = json!({"page": "yesterday", "day": "2026-12-21", "text": "x"});
        assert_eq!(page_of(&yesterday, &good).unwrap().text, "x");
        assert!(
            page_of(
                &yesterday,
                &json!({"page": "today", "day": null, "text": "x"})
            )
            .is_none()
        );
        let long = json!({"page": "yesterday", "day": null, "text": "a".repeat(memory_page::MOST_BYTES + 1)});
        assert!(page_of(&yesterday, &long).is_none());
        assert!(page_of(&yesterday, &json!({"text": 3})).is_none());
    }
}
