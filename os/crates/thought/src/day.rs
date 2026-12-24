//! The day's parts of the opening (the Dec 22 build's piece 13, #12380): what the lamp remembers
//! of the person, and yesterday's page, asked of `pai-memory` through its private `memory/page`
//! (`pai_msgs::memory_page`, contract 0.40) when the stream starts. They go between the manners
//! and the record ([`with_day`]), so the record's instructions stay last. First of them is the
//! person's name, from memory's private `memory/person` (contract 0.127).
//!
//! Memory answers `pai-thought.service` alone. No memory, no answer within [`WAIT`], or no page
//! yet: the part is left out and the stream starts without it. A page is the lamp's own words
//! about people, so it is never logged.
use pai_bus::service::Client;
use pai_bus::{Bus, Writer};
use pai_msgs::memory_page::{self, Answer, Line, Page};
use pai_msgs::memory_person::{self, Person};
use pai_msgs::{MemoryForgot, MemoryForgotOne, MemoryPages, SkillsChanged};
use std::time::Duration;

/// How long memory is waited for, for each page: it answers from files.
pub const WAIT: Duration = Duration::from_millis(500);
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
    /// The name of the person it lives with, as they typed it at setup: none within for no name, and
    /// none at all when memory didn't answer that ask.
    pub name: Option<Person>,
    /// The person's page, empty for none.
    pub person: String,
    /// Its notes, each with the id a later note can name (contract 0.130): none from a memory before
    /// that.
    pub lines: Vec<Line>,
    /// Yesterday's page, with its day, empty for none.
    pub yesterday: Option<(String, String)>,
    /// Whether memory answered at all: an empty page from memory is an answer, no reply is not.
    pub answered: bool,
}

impl Day {
    /// The day's parts as text for the opening, or none when memory gave nothing.
    pub fn told(&self) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(name) = self.name.as_ref().and_then(|person| person.name.as_deref()) {
            parts.push(format!(
                "The person you live with is called {name}. They told you so themselves, when you were set up."
            ));
        }
        let person = self.person.trim();
        if !person.is_empty() {
            parts.push(format!(
                "What you know of the person you live with{}:\n{}",
                self.about_lines(),
                self.with_ids(person)
            ));
        }
        if let Some((day, page)) = &self.yesterday
            && !page.trim().is_empty()
        {
            parts.push(format!("Your page for yesterday, {day}:\n{}", page.trim()));
        }
        (!parts.is_empty()).then(|| parts.join("\n\n"))
    }

    /// What the page's lines need said once: that they have ids, and of those from before contract
    /// 0.130 that nobody knows who said them, so none is taken for something the lamp saw.
    fn about_lines(&self) -> &'static str {
        if self.lines.is_empty() {
            ""
        } else if self.lines.iter().all(|line| line.said_by.is_some()) {
            ". A note's line begins with its id"
        } else {
            ". A note's line begins with its id. Where a line doesn't tell who said it, nobody knows"
        }
    }

    /// The page with each note's id at its start. Routines have none: the night writes them.
    fn with_ids(&self, page: &str) -> String {
        let told: Vec<String> = page
            .lines()
            .map(|line| {
                let id = self.lines.iter().find(|noted| {
                    let text = Line::text(&noted.text, noted.said_by);
                    line.trim_end() == format!("- {} {text}", noted.day)
                });
                match (id, line.strip_prefix("- ")) {
                    (Some(noted), Some(rest)) => format!("- {} {rest}", noted.id),
                    _ => line.to_owned(),
                }
            })
            .collect();
        told.join("\n")
    }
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
pub fn ask(bus: &Bus, source: &str, log: &mut dyn FnMut(&str)) -> Day {
    let day = match Client::new_private_from(
        bus,
        memory_page::SERVICE,
        memory_page::TYPE,
        source,
        &[MEMORY],
    ) {
        Ok(client) => ask_on(client, log),
        Err(_) => {
            log("memory/page can't be asked: the opening has no day's parts");
            Day::default()
        }
    };
    let name = Client::new_private_from(
        bus,
        memory_person::SERVICE,
        memory_person::TYPE,
        source,
        &[MEMORY],
    );
    let name = name.ok().and_then(name_on);
    if name.is_none() {
        log("memory/person didn't answer: the opening has no newer name");
    }
    Day { name, ..day }
}

/// The owner's name on a client already open, never logged: none when memory gave no fit answer.
fn name_on(mut client: Client) -> Option<Person> {
    let id = format!("opening-name-{}", pai_bus::monotonic_us());
    let answer = client.call(&id, &memory_person::ask_owner(), WAIT).ok()?;
    let person: Person = serde_json::from_value(answer).ok()?;
    person.check().is_ok().then_some(person)
}

/// [`ask`] on a client already open: a test names its server.
pub fn ask_on(mut client: Client, log: &mut dyn FnMut(&str)) -> Day {
    let mut answered = false;
    let mut one = |page: Page, id: &str| -> Option<Answer> {
        match client.call(id, &page.ask(), WAIT) {
            Ok(answer) => {
                answered = true;
                let got = page_of(&page, &answer);
                if got.is_none() {
                    log(&format!("memory/page gave no {} page", page.name()));
                }
                got
            }
            Err(_) => {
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
    let person = one(
        Page::Person(PERSON.to_owned()),
        &format!("opening-person-{stamp}"),
    )
    .unwrap_or_default();
    let yesterday = one(Page::Yesterday, &format!("opening-yesterday-{stamp}"))
        .and_then(|answer| answer.day.map(|day| (day, answer.text)));
    Day {
        name: None,
        person: person.text,
        lines: person.lines,
        yesterday,
        answered,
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

/// `memory/pages`' count of the opening's two pages, with memory's run.
pub type PagesMark = (String, u64, u64);

pub fn pages_mark(said: &MemoryPages) -> PagesMark {
    (said.run.clone(), said.pages.person, said.pages.yesterday)
}

/// What the opening holds of the day, and whether memory has answered since the start.
#[derive(Clone, Debug)]
pub struct Told {
    answered: bool,
    name: Option<Person>,
    told: Option<String>,
}

impl Told {
    pub fn new(day: &Day) -> Self {
        Self {
            answered: day.answered,
            name: day.name.clone(),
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
        if day.name.is_some() {
            self.name = day.name.clone();
        }
        // An ask for the name that failed takes no name out, as for the pages.
        let told = Day {
            name: self.name.clone(),
            ..day.clone()
        }
        .told();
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

    #[test]
    fn the_days_parts_go_before_the_record_and_nothing_is_added_for_none() {
        let opening = format!("character\nmanners\n{}\nseeing: ...", record_starts());
        let day = Day {
            name: None,
            person: "Mai. Tea, not coffee.\n".into(),
            lines: vec![],
            yesterday: Some((
                "2026-12-21".into(),
                "# 2026-12-21\n\n- 09:05 a note\n".into(),
            )),
            answered: true,
        };
        let told = day.told().unwrap();
        assert_eq!(
            told,
            "What you know of the person you live with:\nMai. Tea, not coffee.\n\n\
             Your page for yesterday, 2026-12-21:\n# 2026-12-21\n\n- 09:05 a note"
        );
        let with = with_day(&opening, Some(&told));
        assert!(with.starts_with("character\nmanners\n\nWhat you know of the person"));
        assert!(with.ends_with(&format!(
            "- 09:05 a note\n\n{}\nseeing: ...",
            record_starts()
        )));
        assert_eq!(with_day(&opening, None), opening);
        assert_eq!(with_day(&opening, Some("  ")), opening);
        assert_eq!(Day::default().told(), None);
        let empty = Day {
            name: Some(Person::default()),
            person: " \n".into(),
            lines: vec![],
            yesterday: Some(("2026-12-21".into(), String::new())),
            answered: true,
        };
        assert_eq!(empty.told(), None);
        // Contract 0.127: the name comes first, and alone when there is nothing else.
        let named = |name: &str| {
            Some(Person {
                name: Some(name.into()),
            })
        };
        let alone = Day {
            name: named("Mai"),
            ..empty
        };
        let line = "The person you live with is called Mai. They told you so themselves, when you were set up.";
        assert_eq!(alone.told().as_deref(), Some(line));
        let both = Day {
            name: named("Mai"),
            ..day
        };
        assert_eq!(both.told(), Some(format!("{line}\n\n{told}")));
        // An opening with no record line takes the parts at its end.
        assert_eq!(with_day("character", Some("day")), "character\n\nday");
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
            while asked.len() < 4 {
                let Ok(Some(request)) = server.recv(Duration::from_secs(5)) else {
                    break;
                };
                let answer = match request.body["page"].as_str() {
                    Some("person") if asked.len() < 2 => {
                        json!({"page": "person", "day": null, "text": "Mai.\n"})
                    }
                    Some("person") => json!({"page": "person", "day": null, "text": "Lan.\n"}),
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
        let day = ask_on(client(), &mut |line| logged.push(line.to_owned()));
        // Asked again, it is answered anew: never the server's kept answer to the first ask.
        let again = ask_on(client(), &mut |line| logged.push(line.to_owned()));
        let asked = memory.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(
            asked,
            [
                Page::Person("owner".into()).ask(),
                Page::Yesterday.ask(),
                Page::Person("owner".into()).ask(),
                Page::Yesterday.ask()
            ]
        );
        assert_eq!(again.person, "Lan.\n");
        assert_eq!(
            day,
            Day {
                name: None,
                person: "Mai.\n".into(),
                lines: vec![],
                yesterday: Some(("2026-12-21".into(), "- 09:05 a note\n".into())),
                answered: true,
            }
        );
        assert!(logged.is_empty(), "{logged:?}");
    }

    /// Contract 0.127: the name is asked as `pai-skills` asks it, and only a fit answer is taken.
    #[test]
    fn the_name_is_asked_of_memory_and_an_unfit_answer_is_none() {
        use pai_bus::caller::Caller;
        use pai_bus::service::Server;
        let root = std::path::PathBuf::from(format!("/tmp/ltn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        const THOUGHT: Writer = Writer::new("pai-thought.service", "root");
        const NAMED: &[Writer] = &[Writer::new("pai-memory.service", "root")];
        let who = |unit: &str| Caller {
            pid: std::process::id(),
            uid: 0,
            unit: Some(unit.to_owned()),
        };
        let mut server = Server::bind_private_for_test(
            &bus,
            memory_person::SERVICE,
            memory_person::TYPE,
            "memory",
            &[THOUGHT],
            who(THOUGHT.unit),
        )
        .unwrap();
        let answers = [
            json!({"name": "Mai"}),
            json!({"name": null}),
            json!({"name": "Mai\nAn"}),
        ];
        let memory = std::thread::spawn(move || {
            for answer in answers {
                let request = server.recv(Duration::from_secs(5)).unwrap().unwrap();
                assert!(memory_person::asks_owner(&request.body));
                server.reply(request, Ok(answer)).unwrap();
            }
        });
        let mut ask = || {
            let client = Client::new_private_from_naming(
                &bus,
                memory_person::SERVICE,
                memory_person::TYPE,
                "thought",
                NAMED,
                Box::new(move |_| Some(who("pai-memory.service"))),
            );
            name_on(client.unwrap())
        };
        assert_eq!(ask().and_then(|person| person.name).as_deref(), Some("Mai"));
        assert_eq!(ask(), Some(Person::default()));
        assert_eq!(ask(), None, "two lines are no name");
        memory.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Contract 0.130: each note of the page is told with the id a later note can name, a routine
    /// with none, and what nobody knows any more is said once. A memory before that gives no ids.
    #[test]
    fn a_pages_notes_are_told_with_their_ids() {
        use pai_msgs::memory_note::SaidBy;
        let known = Line::text("Drinks tea.", Some(SaidBy::Known));
        let page = format!(
            "# About them\n\n## Routines\n- 08:00 mon: tea\n\n- 2026-12-22 Called Ming.\n- 2026-12-24 {known}\n"
        );
        let lines: Vec<Line> = page.lines().filter_map(Line::of).collect();
        assert_eq!(lines.len(), 2);
        let mut day = Day {
            person: page.clone(),
            lines: lines.clone(),
            ..Day::default()
        };
        let told = day.told().unwrap();
        for (line, rest) in [
            (&lines[0], "2026-12-22 Called Ming.".to_owned()),
            (&lines[1], format!("2026-12-24 {known}")),
        ] {
            assert!(told.contains(&format!("\n- {} {rest}", line.id)), "{told}");
        }
        assert!(told.contains("\n- 08:00 mon: tea\n"), "{told}");
        assert_eq!(told.matches("nobody knows").count(), 1, "{told}");
        day.lines.remove(0);
        let told = day.told().unwrap();
        assert!(
            !told.contains("nobody knows") && told.contains("its id"),
            "{told}"
        );
        day.lines.clear();
        assert_eq!(
            day.told().unwrap(),
            format!(
                "What you know of the person you live with:\n{}",
                page.trim()
            )
        );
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
        assert!(
            had.moved(&pages_mark(&said("b", 0, 0))),
            "memory started again"
        );
        had = Follow::new();
        assert!(had.moved(&first), "after a forget");
    }

    #[test]
    fn the_opening_takes_what_changed_and_no_answer_keeps_the_pages() {
        let none = Day::default();
        let mut told = Told::new(&none);
        assert_eq!(told.took(&none), None);
        assert!(!told.answered());
        let pages = Day {
            name: Some(Person {
                name: Some("Mai".into()),
            }),
            person: "Tea, not coffee.".into(),
            lines: vec![],
            yesterday: Some(("2026-12-22".into(), "- 09:05 a note".into())),
            answered: true,
        };
        assert_eq!(told.took(&pages), Some(pages.told()));
        assert!(told.answered());
        // The same answer changes nothing; memory down for a moment never takes the pages out.
        assert_eq!(told.took(&pages), None);
        assert_eq!(told.took(&none), None);
        // The pages came and the name's ask failed: the name stays. No name set takes it out.
        let unnamed = Day {
            name: None,
            ..pages.clone()
        };
        assert_eq!(told.took(&unnamed), None);
        let cleared = Day {
            name: Some(Person::default()),
            ..pages.clone()
        };
        assert_eq!(told.took(&cleared), Some(cleared.told()));
        assert_eq!(told.took(&pages), Some(pages.told()));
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
