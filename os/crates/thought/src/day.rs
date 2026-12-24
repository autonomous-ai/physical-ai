//! The day's parts of the opening (the Dec 22 build's piece 13, #12380): what the lamp remembers
//! of the person, and yesterday's page, asked of `pai-memory` through its private `memory/page`
//! (`pai_msgs::memory_page`, contract 0.40) when the stream starts. They go between the manners
//! and the record ([`with_day`]), so the record's instructions stay last.
//!
//! Memory answers `pai-thought.service` alone. No memory, no answer within [`WAIT`], or no page
//! yet: the part is left out and the stream starts without it. A page is the lamp's own words
//! about people, so it is never logged.
use pai_bus::service::Client;
use pai_bus::{Bus, Writer};
use pai_msgs::memory_page::{self, Answer, Page};
use pai_msgs::{MemoryForgot, MemoryForgotOne};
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
    /// The person's page, empty for none.
    pub person: String,
    /// Yesterday's page, with its day, empty for none.
    pub yesterday: Option<(String, String)>,
    /// Whether memory answered at all: an empty page from memory is an answer, no reply is not.
    pub answered: bool,
}

impl Day {
    /// The day's parts as text for the opening, or none when memory gave nothing.
    pub fn told(&self) -> Option<String> {
        let mut parts = Vec::new();
        let person = self.person.trim();
        if !person.is_empty() {
            parts.push(format!(
                "What you know of the person you live with:\n{person}"
            ));
        }
        if let Some((day, page)) = &self.yesterday
            && !page.trim().is_empty()
        {
            parts.push(format!("Your page for yesterday, {day}:\n{}", page.trim()));
        }
        (!parts.is_empty()).then(|| parts.join("\n\n"))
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
    match Client::new_private_from(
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
    }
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
    .map(|answer| answer.text)
    .unwrap_or_default();
    let yesterday = one(Page::Yesterday, &format!("opening-yesterday-{stamp}"))
        .and_then(|answer| answer.day.map(|day| (day, answer.text)));
    Day {
        person,
        yesterday,
        answered,
    }
}

/// While memory hasn't answered yet, it is asked again this soon, then each time after twice as
/// long, up to [`RETRY_EVERY`]: at a switch or a boot `pai-thought` may start a second before
/// `pai-memory` answers, and the person's page should not be missing for the first half minute.
pub const RETRY_FIRST: Duration = Duration::from_secs(1);
/// The longest wait between two asks of a memory that hasn't answered yet.
pub const RETRY_EVERY: Duration = Duration::from_secs(30);

/// The wait after `wait`, for an ask missed again.
pub fn longer(wait: Duration) -> Duration {
    (wait * 2).min(RETRY_EVERY)
}

/// Once it has answered, memory is asked again this often, so yesterday's page follows the day's
/// turn and a page memory changed reaches the opening.
pub const REFRESH_EVERY: Duration = Duration::from_secs(60 * 60);

/// When to ask memory for the day's parts again, and what the opening holds now.
#[derive(Clone, Debug)]
pub struct Refresh {
    asked_at: std::time::Instant,
    answered: bool,
    /// How long after the last ask the next comes, while memory hasn't answered.
    retry: Duration,
    told: Option<String>,
}

impl Refresh {
    /// After the first ask, at `now`, which gave `day`.
    pub fn new(day: &Day, now: std::time::Instant) -> Self {
        Self {
            asked_at: now,
            answered: day.answered,
            retry: RETRY_FIRST,
            told: day.told(),
        }
    }

    /// Whether memory is due to be asked again at `now`.
    pub fn due(&self, now: std::time::Instant) -> bool {
        let every = if self.answered {
            REFRESH_EVERY
        } else {
            self.retry
        };
        now.saturating_duration_since(self.asked_at) >= every
    }

    /// Whether memory has answered since the start or the last forget.
    pub fn answered(&self) -> bool {
        self.answered
    }

    /// Memory's newer answer `day`, at `now`: the day's parts to put in the opening when they
    /// changed. No answer changes nothing: a memory that is down for a moment never takes the
    /// pages out of the opening.
    pub fn took(&mut self, day: &Day, now: std::time::Instant) -> Option<Option<String>> {
        self.asked_at = now;
        if !day.answered {
            self.retry = longer(self.retry);
            return None;
        }
        self.answered = true;
        let told = day.told();
        (told != self.told).then(|| {
            self.told = told.clone();
            told
        })
    }

    /// After a forget: what the opening holds now is `day`'s, answered or not, since the pages
    /// held before are what was forgotten.
    pub fn forgot(&mut self, day: &Day, now: std::time::Instant) {
        self.asked_at = now;
        self.answered = day.answered;
        self.retry = RETRY_FIRST;
        self.told = day.told();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_days_parts_go_before_the_record_and_nothing_is_added_for_none() {
        let opening = format!("character\nmanners\n{}\nseeing: ...", record_starts());
        let day = Day {
            person: "Mai. Tea, not coffee.\n".into(),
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
            person: " \n".into(),
            yesterday: Some(("2026-12-21".into(), String::new())),
            answered: true,
        };
        assert_eq!(empty.told(), None);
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
                person: "Mai.\n".into(),
                yesterday: Some(("2026-12-21".into(), "- 09:05 a note\n".into())),
                answered: true,
            }
        );
        assert!(logged.is_empty(), "{logged:?}");
    }

    #[test]
    fn memory_is_asked_again_until_it_answers_then_each_hour_and_no_answer_keeps_the_pages() {
        let start = std::time::Instant::now();
        let none = Day::default();
        let mut refresh = Refresh::new(&none, start);
        // Not answered at start: asked again after 1 s, then twice as long each time, to 30 s at
        // most. No answer changes nothing.
        let mut later = start;
        for wait in [1, 2, 4, 8, 16, 30, 30] {
            let wait = Duration::from_secs(wait);
            assert!(!refresh.due(later + wait - Duration::from_millis(1)));
            later += wait;
            assert!(refresh.due(later), "{wait:?}");
            assert_eq!(refresh.took(&none, later), None);
        }
        assert!(!refresh.answered());
        // Memory answers with pages: the opening takes them, then asks only each hour.
        let pages = Day {
            person: "Tea, not coffee.".into(),
            yesterday: Some(("2026-12-22".into(), "- 09:05 a note".into())),
            answered: true,
        };
        let at = later + RETRY_EVERY;
        assert_eq!(refresh.took(&pages, at), Some(pages.told()));
        assert!(refresh.answered());
        assert!(!refresh.due(at + RETRY_EVERY));
        assert!(refresh.due(at + REFRESH_EVERY));
        // The same answer changes nothing; memory down for a moment never takes the pages out.
        assert_eq!(refresh.took(&pages, at + REFRESH_EVERY), None);
        assert_eq!(refresh.took(&none, at + 2 * REFRESH_EVERY), None);
        // A new day: yesterday's page changed, and the opening takes it.
        let next = Day {
            yesterday: Some(("2026-12-23".into(), "- 10:00 another".into())),
            ..pages.clone()
        };
        assert_eq!(
            refresh.took(&next, at + 3 * REFRESH_EVERY),
            Some(next.told())
        );
        // After a forget the opening holds what memory gave then, even no answer at all.
        refresh.forgot(&none, at + 4 * REFRESH_EVERY);
        assert!(refresh.due(at + 4 * REFRESH_EVERY + RETRY_FIRST));
        assert_eq!(
            refresh.took(&next, at + 5 * REFRESH_EVERY),
            Some(next.told())
        );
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
