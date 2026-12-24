//! The night's tidy for routines (the PM's 08:37 and 14:03 on #12464, Brain Loop's 12:54): once
//! a day, when nobody is around, the owner's routines are found in their memory pages and
//! written back as their page's "Routines" section, for the stream's opening to read. A routine
//! is a fact, never a rule (`pai_msgs::routines`).
//!
//! - **When:** nobody seen or heard for [`ALONE_FOR`] by `world/state`, or `mood/state` says
//!   the lamp has fallen asleep (it never does while sleep is parked), and the last tidy was at
//!   least [`AGAIN_AFTER_MS`] ago (kept in the store's [`LAST_FILE`], so a
//!   restart doesn't run it twice).
//! - **What it reads:** the owner's page and the pages of their last [`routines::MOST_DAYS`]
//!   days, through `memory/routines`' read (`{who, days}`), which `pai-memory` gives this unit
//!   alone.
//!   A day's page begins with when someone came to the lamp and when nobody was there, as the
//!   world said it, so what a person does each day is found also when nobody spoke of it. With
//!   them come the counts ([`routines::There`]): on how many days someone was there at a time of
//!   day, and on how many nobody was. Without those the model sees only where days are alike and
//!   makes routines of chance (18 of 20 runs, c8044438216 on #12831).
//! - **What it asks:** the model, through pai-cloud's forwarder, as the watch judge does
//!   ([`crate::think`]): what they usually do at a time, each a line in the one form. How many days
//!   make a routine is the model's to say, from the counts.
//! - **What it keeps:** only lines in that form ([`routines::Routine::parse`]), at most
//!   [`routines::MOST`]. A reply with none and not saying `none` writes nothing, so a bad night
//!   never clears the section; `none` clears it.
//! - **What it says:** one journal line, counts and codes only, never a word of the pages.
use pai_bus::{Bus, Writer, service::Client};
use pai_msgs::{WorldState, routines};
use serde_json::{Value, json};
use std::{
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// Whose routines: the person the lamp lives with.
pub const WHO: &str = "owner";
/// The least time between two tidies.
pub const AGAIN_AFTER_MS: u64 = 20 * 60 * 60 * 1000;
/// How long nobody is seen or heard before a tidy: as long as the one sleep rule waits.
pub const ALONE_FOR: Duration = Duration::from_secs(15 * 60);
/// How often `world/state` and `mood/state` are looked at.
pub const LOOK_EVERY: Duration = Duration::from_secs(30);
/// The store's file with the last tidy's time (unix ms).
pub const LAST_FILE: &str = "night-routines.last";
/// The longest the model is waited for.
pub const MODEL_WAIT: Duration = Duration::from_secs(60);
/// The longest `pai-memory` is waited for.
const MEMORY_WAIT: Duration = Duration::from_secs(5);
const SOURCE: &str = "tasks";
const MEMORY: Writer = Writer::new("pai-memory.service", "pai-memory");

/// What the model is asked.
pub const ASK: &str = "You look through a person's notes from the last two weeks and find their \
routines: what they usually do at about the same time, on the days it belongs to. Write each one on its \
own line in exactly this form: `- HH:MM DAYS: what`, with a 24-hour time, DAYS as daily, mon-fri, \
sat-sun, or days like mon,wed,fri, and what in a few plain words with no names. A day may \
begin with when someone came to the lamp's place and when nobody was there: it isn't known who \
that was, so write a routine found only there as someone coming or leaving. For each time of day \
you are told on how many of the days someone was there and on how many nobody was: a usual coming \
or leaving is where that turns from nearly no days to nearly all, or back. Where it stays mixed \
all day, they come and go at other times each day, and that is no routine. At most 8 lines, \
and only lines in that form. Leave out health, money and anything about other people. If there are \
none, write: none";

/// How a night's tidy ended, for the journal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// Written: how many days were read, and how many routines.
    Written { days: usize, routines: usize },
    /// Nothing written, and why (`no_pages`, `unread`, `no_model`, `no_routines_form`,
    /// `forgotten`, `unwritten`).
    Not(&'static str),
}

impl Ended {
    pub fn line(&self) -> String {
        match self {
            Self::Written { days, routines } => format!(
                "[pai-tasks] night's tidy: {days} days read, {routines} routines written for the owner"
            ),
            Self::Not(why) => format!("[pai-tasks] night's tidy: nothing written ({why})"),
        }
    }
}

/// The model's messages for `pages`.
pub fn messages(pages: &routines::Pages) -> Vec<Value> {
    let mut data = format!(
        "Their page:\n{}\n\nThe last days' pages:\n",
        pages.person.trim()
    );
    for day in &pages.days {
        let weekday = routines::DAY_NAMES[usize::from(day.weekday) % 7];
        data.push_str(&format!(
            "\n## {weekday} {}\n{}\n",
            day.day,
            day.text.trim()
        ));
    }
    if !pages.there.is_empty() {
        data.push_str(&format!("\n{THERE_HEADING}\n{}", counted(&pages.there)));
    }
    vec![
        json!({"role": "system", "content": ASK}),
        json!({"role": "user", "content": data}),
    ]
}

/// Heads the counts of `there` in what the model is given.
const THERE_HEADING: &str = "On how many of these days someone was there, looked at each half hour \
(a day the lamp didn't look at that time is left out):";

/// `there` in words, a line for each time of day, times in a row that are alike in one line.
fn counted(there: &[routines::There]) -> String {
    let clock = |minute: u16| format!("{:02}:{:02}", minute / 60, minute % 60);
    let alike = |a: &routines::There, b: &routines::There| {
        (a.someone, a.looked) == (b.someone, b.looked)
            && b.minute == a.minute + routines::LOOK_EVERY_MIN
    };
    let mut lines = String::new();
    for run in there.chunk_by(alike) {
        let (first, last) = (&run[0], &run[run.len() - 1]);
        let sum = |days: &[u8; 7]| days.iter().map(|n| u32::from(*n)).sum::<u32>();
        let (someone, looked) = (sum(&first.someone), sum(&first.looked));
        let by_day: Vec<String> = routines::DAY_NAMES
            .iter()
            .zip(first.someone.iter().zip(&first.looked))
            .filter(|(_, (_, looked))| **looked > 0)
            .map(|(day, (someone, looked))| format!("{day} {someone} of {looked}"))
            .collect();
        let mut time = clock(first.minute);
        if run.len() > 1 {
            time.push_str(&format!(" to {}", clock(last.minute)));
        }
        lines.push_str(&format!(
            "- {time}: someone on {someone} of {looked} days, nobody on {} ({})\n",
            looked.saturating_sub(someone),
            by_day.join(", ")
        ));
    }
    lines
}

/// The routines in the model's `reply`, each in the one form and written as the form writes it,
/// at most [`routines::MOST`], none twice. `Some(empty)` when it says `none`; `None` when it
/// gives no line in the form and doesn't say `none`.
pub fn found(reply: &str) -> Option<Vec<String>> {
    let mut lines: Vec<String> = Vec::new();
    for line in reply.lines() {
        let line = line.trim().trim_matches('`');
        if let Some(routine) = routines::Routine::parse(line) {
            let line = routine.to_string();
            if !lines.contains(&line) && lines.len() < routines::MOST {
                lines.push(line);
            }
        }
    }
    let none = reply
        .trim()
        .trim_matches(|c: char| !c.is_alphanumeric())
        .eq_ignore_ascii_case("none");
    match (lines.is_empty(), none) {
        (false, _) => Some(lines),
        (true, true) => Some(Vec::new()),
        (true, false) => None,
    }
}

/// One tidy: `read` the pages, `ask` the model, `write` the routines.
pub fn tidy(
    read: impl FnOnce() -> Option<routines::Pages>,
    ask: impl FnOnce(Vec<Value>) -> Option<String>,
    write: impl FnOnce(Vec<String>, u64) -> Option<routines::Answer>,
) -> Ended {
    let Some(pages) = read() else {
        return Ended::Not("unread");
    };
    if pages.person.trim().is_empty() && pages.days.is_empty() {
        return Ended::Not("no_pages");
    }
    let days = pages.days.len();
    let Some(reply) = ask(messages(&pages)) else {
        return Ended::Not("no_model");
    };
    let Some(lines) = found(&reply) else {
        return Ended::Not("no_routines_form");
    };
    let count = lines.len();
    match write(lines, pages.forgets) {
        Some(routines::Answer { taken: true, .. }) => Ended::Written {
            days,
            routines: count,
        },
        // Something was forgotten while the model was asked: nothing of it is written.
        Some(routines::Answer { why: Some(why), .. }) if why == "forgotten" => {
            Ended::Not("forgotten")
        }
        _ => Ended::Not("unwritten"),
    }
}

/// Whether a tidy is due at `now_ms` after the last at `last_ms`.
pub fn due(last_ms: Option<u64>, now_ms: u64) -> bool {
    last_ms.is_none_or(|last| now_ms.saturating_sub(last) >= AGAIN_AFTER_MS)
}

/// Starts the night's tidy on a thread of its own, looking at `world/state` and
/// `mood/state` on `bus`, its last time kept in `store`.
pub fn start(bus: &Bus, store: &Path) -> io::Result<()> {
    let bus = bus.clone();
    let last = store.join(LAST_FILE);
    std::thread::Builder::new()
        .name("night-routines".into())
        .spawn(move || watch(&bus, &last))
        .map(|_| ())
}

/// Whether the lamp is asleep now, by a fresh `mood/state`: not while none is.
fn asleep(bus: &Bus) -> bool {
    bus.latest(pai_msgs::MoodState::TOPIC)
        .ok()
        .flatten()
        .and_then(|message| pai_msgs::MoodState::fresh_in(&message, pai_bus::monotonic_us()))
        .is_some_and(|mood| mood.asleep)
}

/// Whether nobody is in view, talking, or heard in the last minute, by a fresh `world/state`:
/// not while none is, as with `pai-world` stopped.
fn nobody(bus: &Bus) -> bool {
    bus.latest(WorldState::TOPIC)
        .ok()
        .flatten()
        .filter(|message| {
            message.header.source == WorldState::SOURCE
                && pai_bus::monotonic_us().saturating_sub(message.header.at_us)
                    <= WorldState::LASTS.as_micros() as u64
        })
        .and_then(|message| message.parse::<WorldState>().ok())
        .is_some_and(|world| {
            world.people_in_view == 0
                && world.voices_recent == 0
                && !world.someone_talking
                && !world.conversation_open
        })
}

/// How long nobody has been around, on looks it is given.
#[derive(Default)]
struct Alone(Option<Instant>);

impl Alone {
    /// One look: whether nobody has been around for [`ALONE_FOR`] by now.
    fn looked(&mut self, nobody: bool, now: Instant) -> bool {
        if !nobody {
            self.0 = None;
            return false;
        }
        now.saturating_duration_since(*self.0.get_or_insert(now)) >= ALONE_FOR
    }
}

fn watch(bus: &Bus, last: &PathBuf) {
    let mut alone = Alone::default();
    // Left alone or asleep when last looked: a tidy goes as either begins.
    let mut was_quiet = false;
    loop {
        let quiet = alone.looked(nobody(bus), Instant::now()) || asleep(bus);
        if quiet && !was_quiet {
            let now = now_ms();
            if due(read_last(last), now) {
                let ended = tidy_on(bus);
                eprintln!("{}", ended.line());
                // One whose read or model failed may try again the next time nobody is around.
                if matches!(
                    ended,
                    Ended::Written { .. } | Ended::Not("no_pages" | "forgotten")
                ) {
                    let _ = std::fs::write(last, now.to_string());
                }
            }
        }
        was_quiet = quiet;
        std::thread::sleep(LOOK_EVERY);
    }
}

fn tidy_on(bus: &Bus) -> Ended {
    let Ok(mut client) = memory_client(bus) else {
        return Ended::Not("unread");
    };
    let read = |client: &mut Client| {
        client
            .call(
                &call_id("read"),
                &json!({"who": WHO, "days": routines::MOST_DAYS}),
                MEMORY_WAIT,
            )
            .ok()
            .and_then(|body| serde_json::from_value::<routines::Pages>(body).ok())
    };
    let pages = read(&mut client);
    tidy(
        || pages,
        ask_model,
        |lines, forgets| {
            client
                .call(
                    &call_id("write"),
                    &json!({"who": WHO, "routines": lines, "forgets": forgets}),
                    MEMORY_WAIT,
                )
                .ok()
                .and_then(|body| serde_json::from_value::<routines::Answer>(body).ok())
        },
    )
}

/// `memory/routines`' client: replies taken only from `pai-memory`'s unit.
fn memory_client(bus: &Bus) -> io::Result<Client> {
    #[cfg(target_os = "linux")]
    let client =
        Client::new_private_from(bus, routines::SERVICE, routines::TYPE, SOURCE, &[MEMORY]);
    // Off Linux no reply's sender is named, and a named server's reply is never taken.
    #[cfg(not(target_os = "linux"))]
    let client = {
        let _ = MEMORY;
        Client::new_private(bus, routines::SERVICE, routines::TYPE, SOURCE)
    };
    client
}

/// The model's reply, through pai-cloud's forwarder with its token, as the watch judge asks.
fn ask_model(messages: Vec<Value>) -> Option<String> {
    let token = crate::think::read_token(Path::new(crate::hermes_config::TOKEN_PATH)).ok()?;
    let client = crate::think::client(MODEL_WAIT).ok()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    runtime
        .block_on(async {
            tokio::time::timeout(
                MODEL_WAIT,
                crate::think::ask(&client, &crate::think::endpoint(), &token, messages),
            )
            .await
        })
        .ok()?
        .ok()
}

fn call_id(what: &str) -> String {
    format!("night-routines-{what}-{}", now_ms())
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

fn read_last(file: &Path) -> Option<u64> {
    std::fs::read_to_string(file).ok()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages(person: &str, days: &[(&str, &str)]) -> routines::Pages {
        routines::Pages {
            person: person.into(),
            days: days
                .iter()
                .map(|(day, text)| routines::DayPage {
                    day: (*day).into(),
                    weekday: 1,
                    text: (*text).into(),
                })
                .collect(),
            there: Vec::new(),
            forgets: 7,
        }
    }

    /// The lamp is asleep only by a fresh `mood/state` that says so.
    #[test]
    fn asleep_is_a_fresh_moods() {
        use pai_msgs::{ClockStamp, Familiarity, MoodState};
        let root = PathBuf::from(format!("/tmp/pai-tasks-asleep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        assert!(!asleep(&bus), "nothing said yet");
        let mut moods = bus
            .publisher_declared(
                MoodState::TOPIC,
                &MoodState::declaration(),
                MoodState::SOURCE,
            )
            .unwrap();
        let mut say = |asleep: bool, at_us: u64| {
            let mood = MoodState {
                stamp: ClockStamp {
                    clock_id: "test".into(),
                    at_us,
                    sequence: 1,
                },
                session_id: "thought".into(),
                awake: if asleep { 0.0 } else { 1.0 },
                energy: 0.4,
                warmth: 0.6,
                asleep,
                attention: None,
                familiarity: Familiarity::Unknown,
                familiar: None,
                breath: None,
                felt: None,
            };
            moods.publish_json(at_us, &mood).unwrap();
        };
        let now = pai_bus::monotonic_us();
        say(false, now);
        assert!(!asleep(&bus), "awake");
        say(true, now);
        assert!(asleep(&bus));
        say(true, now - 10_000_000);
        assert!(!asleep(&bus), "one ten seconds old says nothing");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Nobody is around only by a fresh `world/state` with no one in view and no one heard.
    #[test]
    fn nobody_is_a_fresh_worlds() {
        let root = PathBuf::from(format!("/tmp/pai-tasks-nobody-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        assert!(!nobody(&bus), "nothing said yet");
        let mut worlds = bus
            .publisher_declared(
                WorldState::TOPIC,
                &WorldState::declaration(),
                WorldState::SOURCE,
            )
            .unwrap();
        let mut say = |people: u8, voices: u8, at_us: u64| {
            let world = json!({
                "people_in_view": people, "known_in_view": 0, "facing_lamp": 0,
                "someone_talking": false, "talking_to": "unknown", "voices_recent": voices,
                "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
                "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
                "at_ms": at_us / 1000, "seq": 1,
            });
            worlds.publish_json(at_us, &world).unwrap();
        };
        let now = pai_bus::monotonic_us();
        say(0, 0, now);
        assert!(nobody(&bus));
        say(1, 0, now);
        assert!(!nobody(&bus), "someone in view");
        say(0, 1, now);
        assert!(!nobody(&bus), "a voice in the last minute");
        say(0, 0, now - 10_000_000);
        assert!(!nobody(&bus), "one ten seconds old says nothing");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn alone_is_fifteen_minutes_with_nobody_in_a_row() {
        let start = Instant::now();
        let at = |minutes: u64| start + Duration::from_secs(minutes * 60);
        let mut alone = Alone::default();
        assert!(!alone.looked(true, at(0)));
        assert!(!alone.looked(true, at(14)));
        assert!(!alone.looked(false, at(14)), "someone came by");
        assert!(!alone.looked(true, at(16)), "counted from here again");
        assert!(!alone.looked(true, at(30)));
        assert!(alone.looked(true, at(31)));
    }

    /// Only lines in the one form are kept, written as the form writes them, none twice and at
    /// most eight; `none` is an empty list, and anything else is no answer at all.
    #[test]
    fn only_routines_in_the_one_form_are_kept() {
        let reply = "Here you go:\n- 09:30 mon-fri: coffee\n`- 07:00 daily: walk`\n- 09:30 mon-fri: coffee\nmost mornings tea\n- 25:00 daily: nope";
        assert_eq!(
            found(reply),
            Some(vec![
                "- 09:30 mon-fri: coffee".to_owned(),
                "- 07:00 daily: walk".to_owned()
            ])
        );
        assert_eq!(found("none"), Some(Vec::new()));
        assert_eq!(found("None."), Some(Vec::new()));
        assert_eq!(found("They like coffee in the mornings."), None);
        let many: String = (0..12)
            .map(|hour| format!("- {hour:02}:00 daily: thing {hour}\n"))
            .collect();
        assert_eq!(found(&many).unwrap().len(), routines::MOST);
    }

    /// A tidy reads, asks with the pages beside the ask, and writes what it found; with no
    /// pages, no model or no line in the form, it writes nothing.
    #[test]
    fn a_tidy_writes_what_the_model_found_in_the_pages() {
        let read = || {
            Some(pages(
                "# Owner",
                &[
                    ("2026-12-21", "coffee at 9:30"),
                    ("2026-12-22", "coffee again"),
                ],
            ))
        };
        let mut asked = Vec::new();
        let mut written = Vec::new();
        let ended = tidy(
            read,
            |messages| {
                asked = messages;
                Some("- 09:30 mon-fri: coffee".into())
            },
            |lines, forgets| {
                assert_eq!(forgets, 7, "the read's forgets go back with the write");
                written = lines;
                Some(routines::Answer {
                    taken: true,
                    why: None,
                })
            },
        );
        assert_eq!(
            ended,
            Ended::Written {
                days: 2,
                routines: 1
            }
        );
        assert_eq!(asked[0]["content"], ASK);
        let data = asked[1]["content"].as_str().unwrap();
        assert!(
            data.contains("# Owner") && data.contains("## tue 2026-12-22\ncoffee again"),
            "{data}"
        );
        assert_eq!(written, vec!["- 09:30 mon-fri: coffee".to_owned()]);
        let never =
            |_: Vec<String>, _: u64| -> Option<routines::Answer> { panic!("nothing is written") };
        assert_eq!(
            tidy(|| Some(pages("", &[])), |_| panic!("not asked"), never),
            Ended::Not("no_pages")
        );
        assert_eq!(tidy(read, |_| None, never), Ended::Not("no_model"));
        assert_eq!(
            tidy(read, |_| Some("coffee, mostly".into()), never),
            Ended::Not("no_routines_form")
        );
        assert_eq!(
            tidy(|| None, |_| panic!("not asked"), never),
            Ended::Not("unread")
        );
        assert_eq!(
            tidy(
                read,
                |_| Some("none".into()),
                |lines, _| {
                    assert!(lines.is_empty());
                    Some(routines::Answer {
                        taken: false,
                        why: Some("failed".into()),
                    })
                }
            ),
            Ended::Not("unwritten")
        );
        // A forget while the model was asked: memory refuses the write, and it is said so.
        assert_eq!(
            tidy(
                read,
                |_| Some("- 09:30 mon-fri: coffee".into()),
                |_, _| Some(routines::Answer {
                    taken: false,
                    why: Some("forgotten".into()),
                })
            ),
            Ended::Not("forgotten")
        );
    }

    /// The model is told on how many days someone was there at a time and on how many nobody was, by
    /// the day of the week; a day the lamp didn't look is in neither, and times alike in a row are
    /// one line.
    #[test]
    fn the_days_seen_and_not_seen_are_told() {
        let there = |minute, someone, looked| routines::There {
            minute,
            someone,
            looked,
        };
        let mut read = pages("", &[("2026-12-22", "- 09:10 someone came")]);
        assert!(!messages(&read)[1].to_string().contains("nobody on"));
        read.there = vec![
            there(8 * 60, [0; 7], [2, 2, 0, 0, 0, 0, 1]),
            there(8 * 60 + 30, [0; 7], [2, 2, 0, 0, 0, 0, 1]),
            there(9 * 60, [0; 7], [2, 1, 0, 0, 0, 0, 1]),
            there(9 * 60 + 30, [2, 1, 0, 0, 0, 0, 0], [2, 2, 0, 0, 0, 0, 1]),
            there(11 * 60, [2, 1, 0, 0, 0, 0, 0], [2, 2, 0, 0, 0, 0, 1]),
        ];
        let messages = messages(&read);
        let data = messages[1]["content"].as_str().unwrap();
        let (_, told) = data.split_once(THERE_HEADING).unwrap();
        assert_eq!(
            told,
            "\n- 08:00 to 08:30: someone on 0 of 5 days, nobody on 5 (mon 0 of 2, tue 0 of 2, sun 0 of 1)\n\
             - 09:00: someone on 0 of 4 days, nobody on 4 (mon 0 of 2, tue 0 of 1, sun 0 of 1)\n\
             - 09:30: someone on 3 of 5 days, nobody on 2 (mon 2 of 2, tue 1 of 2, sun 0 of 1)\n\
             - 11:00: someone on 3 of 5 days, nobody on 2 (mon 2 of 2, tue 1 of 2, sun 0 of 1)\n"
        );
    }

    #[test]
    fn a_tidy_is_due_once_in_twenty_hours() {
        assert!(due(None, 5));
        assert!(!due(Some(1_000), 1_000 + AGAIN_AFTER_MS - 1));
        assert!(due(Some(1_000), 1_000 + AGAIN_AFTER_MS));
    }

    /// Its journal line holds counts and codes only.
    #[test]
    fn the_journal_says_counts_only() {
        assert_eq!(
            Ended::Written {
                days: 14,
                routines: 3
            }
            .line(),
            "[pai-tasks] night's tidy: 14 days read, 3 routines written for the owner"
        );
        assert_eq!(
            Ended::Not("no_model").line(),
            "[pai-tasks] night's tidy: nothing written (no_model)"
        );
    }
}
