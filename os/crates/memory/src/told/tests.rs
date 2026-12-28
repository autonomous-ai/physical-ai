use super::*;
use crate::store::LocalTime;
use crate::{Options, days::Days};
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;

const PERSON: &str = "p-0123456789abcdef";
/// 2026-12-22 09:05 at UTC+7.
const NOW: u64 = 1_797_905_100_000;
const DAY_MS: u64 = 86_400_000;

struct Lamp {
    dir: PathBuf,
    bus: Bus,
    pages: Pages,
    store: Days,
    told: ToldOut,
}

impl Drop for Lamp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Lamp {
    fn new(name: &str) -> Self {
        let dir = PathBuf::from(format!("/tmp/pmt-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for made in ["", "bus", "memory"] {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(dir.join(made))
                .unwrap();
        }
        fs::write(dir.join("owner"), "Mai\n").unwrap();
        let local = || LocalTime::Offset(420);
        let store = Days::open(
            Options {
                dir: dir.join("memory"),
                keep_days: 30,
                local: local(),
            },
            NOW,
        )
        .unwrap();
        let pages = Pages::open(&dir.join("memory"), local(), 30)
            .unwrap()
            .owner_file(Some(dir.join("owner")));
        let told = ToldOut::on_clock(&dir.join("bus"), Clock::Host).unwrap();
        Self {
            bus: Bus::new(dir.join("bus")).unwrap(),
            dir,
            pages,
            store,
            told,
        }
    }

    fn tell(&mut self, now: u64) {
        self.told.tell(&self.pages, &mut self.store, now).unwrap();
    }

    fn ask(&mut self, ask: Value) -> Value {
        let answer = self.store.answer(ask.to_string().as_bytes(), NOW);
        let answer: Value = serde_json::from_str(&answer.line).unwrap();
        assert_eq!(answer["ok"], true, "{answer}");
        answer
    }

    /// What is kept on `topic` and which message of its writer's it is.
    fn said(&self, topic: &str) -> Option<(u64, Value)> {
        let message = self.bus.latest(topic).unwrap()?;
        Some((message.header.seq, message.json().unwrap()))
    }

    fn person(&self, id: &str) -> Option<MemoryOfPerson> {
        let topic = pai_msgs::person_topic(id).unwrap();
        let (_, said) = self.said(&topic)?;
        let person: MemoryOfPerson = serde_json::from_value(said).unwrap();
        assert_eq!(person.check(), Ok(()));
        Some(person)
    }

    fn keep(&mut self, person: Option<&str>, text: &str) {
        let keep = pai_msgs::memory_asked::Keep::of(person, NOW, text).unwrap();
        let ask = crate::asked::keep(&serde_json::to_value(keep).unwrap()).unwrap();
        self.ask(ask);
    }
}

fn day(name: &str) -> i64 {
    pai_local_time::day_of(name).unwrap()
}

#[test]
fn the_tests_day_is_the_one_they_name() {
    assert_eq!(LocalTime::Offset(420).day(NOW), day("2026-12-22"));
}

/// One answer has what the topics keep, so a reader that starts late misses nothing; of a person
/// only when asked for them, and a forget is gone from the very next one.
#[test]
fn one_answer_has_all_that_the_topics_keep() {
    let mut lamp = Lamp::new("answer");
    lamp.pages.note(NOW - DAY_MS, "rain all day").unwrap();
    lamp.pages.note(NOW, "the first coffee").unwrap();
    lamp.keep(None, "Never whistle.");
    lamp.keep(Some(PERSON), "Speak softly.");
    lamp.ask(json!({"op": "remember", "person": PERSON, "at_unix_ms": NOW, "text": "likes tea"}));
    lamp.tell(NOW);
    let names = Names::new();
    let mut told = |who| now(&lamp.pages, &mut lamp.store, who, &names, NOW).unwrap();
    let all = told(Some(PERSON));
    let nobody = told(None);
    assert_eq!(nobody.person, None);
    assert_eq!((&nobody.week, &nobody.today), (&all.week, &all.today));
    let kept = |topic: &str| lamp.said(topic).unwrap().1;
    assert_eq!(kept(MemoryToday::TOPIC), json!(all.today));
    assert_eq!(kept(MemoryWeek::TOPIC), json!(all.week));
    assert_eq!(lamp.person(PERSON), all.person);
    assert_eq!(all.person.unwrap().asked[0].text, "Speak softly.");
    lamp.ask(json!({"op": "forget_all", "person": null}));
    lamp.pages.forget_all().unwrap();
    let after = now(
        &lamp.pages,
        &mut lamp.store,
        Some(PERSON),
        &Names::new(),
        NOW,
    )
    .unwrap();
    assert_eq!((after.today.text.as_str(), after.week.days.len()), ("", 0));
    assert!(after.person.unwrap().nothing_known());
    // Before its clock is set a lamp has no day.
    let early = now(&lamp.pages, &mut lamp.store, None, &Names::new(), 5).unwrap();
    let forgot = lamp.pages.forgot();
    assert_eq!(
        early.today,
        MemoryToday {
            forgot: forgot.clone(),
            ..MemoryToday::default()
        }
    );
    assert_eq!(
        early.week,
        MemoryWeek {
            forgot,
            ..MemoryWeek::default()
        }
    );
    assert_eq!(early.person, None);
}

/// Somebody new, or who only asked something of the lamp, is on no list memory tells from. Once the
/// talk has asked for their page, what changes of it is said on their topic, after memory has
/// started again too.
#[test]
fn a_person_the_talk_asked_for_is_followed_through_a_new_start() {
    let mut lamp = Lamp::new("follow");
    lamp.tell(NOW);
    assert_eq!(lamp.person(PERSON), None);
    lamp.told.follow(PERSON);
    lamp.tell(NOW);
    assert!(lamp.person(PERSON).unwrap().nothing_known());
    lamp.told = ToldOut::on_clock(&lamp.dir.join("bus"), Clock::Host).unwrap();
    lamp.keep(Some(PERSON), "Speak softly.");
    lamp.tell(NOW);
    let said = lamp.person(PERSON).unwrap();
    assert_eq!(said.asked[0].text, "Speak softly.");
}

#[test]
fn today_and_the_week_are_said_once_a_change_and_turn_with_the_day() {
    let mut lamp = Lamp::new("days");
    lamp.pages.note(NOW - DAY_MS, "rain all day").unwrap();
    lamp.pages.note(NOW, "the first coffee").unwrap();
    lamp.keep(None, "Never whistle.");
    lamp.tell(NOW);
    let (first, said) = lamp.said(MemoryToday::TOPIC).unwrap();
    let today: MemoryToday = serde_json::from_value(said).unwrap();
    assert_eq!(today.check(), Ok(()));
    assert_eq!(today.day, "2026-12-22");
    assert!(today.text.ends_with("the first coffee\n"), "{}", today.text);
    assert_eq!(today.asked[0].text, "Never whistle.");
    let week = |lamp: &Lamp| -> MemoryWeek {
        let week: MemoryWeek =
            serde_json::from_value(lamp.said(MemoryWeek::TOPIC).unwrap().1).unwrap();
        assert_eq!(week.check(), Ok(()));
        week
    };
    let days = |week: &MemoryWeek| -> Vec<String> {
        week.days.iter().map(|day| day.day.clone()).collect()
    };
    assert_eq!(days(&week(&lamp)), ["2026-12-21"], "today is not in it");
    lamp.tell(NOW + 1_000);
    assert_eq!(lamp.said(MemoryToday::TOPIC).unwrap().0, first, "no news");
    // Nobody asks anything, and the day turns.
    lamp.tell(NOW + DAY_MS);
    let (_, said) = lamp.said(MemoryToday::TOPIC).unwrap();
    assert_eq!(
        (&said["day"], &said["text"]),
        (&json!("2026-12-23"), &json!(""))
    );
    assert_eq!(days(&week(&lamp)), ["2026-12-21", "2026-12-22"]);
    lamp.tell(NOW + 7 * DAY_MS);
    assert_eq!(
        days(&week(&lamp)),
        ["2026-12-22"],
        "seven days back, no more"
    );
}

/// The night's writing that fails once is still to tell: else the talk has the old day's page until
/// something else of memory changes.
#[test]
fn a_day_that_could_not_be_told_at_midnight_is_told_at_the_next_look() {
    let mut lamp = Lamp::new("midnight");
    lamp.pages.note(NOW, "the first coffee").unwrap();
    lamp.tell(NOW);
    let next = NOW + DAY_MS;
    // A page that can't be read, for the first look alone.
    let days = lamp.dir.join("memory").join(crate::pages::DIR).join("days");
    let page = days.join("2026-12-23.md");
    fs::create_dir(&page).unwrap();
    assert!(lamp.told.to_tell(&lamp.pages, next));
    let told = lamp.told.tell(&lamp.pages, &mut lamp.store, next);
    assert!(told.is_err());
    assert_eq!(
        lamp.said(MemoryToday::TOPIC).unwrap().1["day"],
        "2026-12-22"
    );
    fs::remove_dir(&page).unwrap();
    assert!(lamp.told.to_tell(&lamp.pages, next), "it is still owed");
    lamp.tell(next);
    assert_eq!(
        lamp.said(MemoryToday::TOPIC).unwrap().1["day"],
        "2026-12-23"
    );
    assert!(!lamp.told.to_tell(&lamp.pages, next), "and told once");
}

#[test]
fn a_long_week_keeps_its_newest_days() {
    let lamp = Lamp::new("long");
    for back in 1..=3 {
        for n in 0..40 {
            let text = format!("{back} days ago, {n}: {}", "x".repeat(80));
            lamp.pages.note(NOW - back * DAY_MS + n, &text).unwrap();
        }
    }
    let week = MemoryWeek {
        days: lamp.pages.week(NOW).unwrap(),
        forgot: lamp.pages.forgot(),
    };
    assert_eq!(week.check(), Ok(()));
    let yesterday = week.days.last().unwrap();
    assert_eq!(yesterday.day, "2026-12-21");
    assert!(yesterday.text.contains(", 0: "), "yesterday is whole");
    let oldest = &week.days[0];
    assert!(oldest.text.contains(", 39: ") && !oldest.text.contains(", 0: "));
}

#[test]
fn each_person_has_their_own_topic_and_nothing_of_another() {
    let mut lamp = Lamp::new("people");
    let owner = known::person_id("Mai");
    lamp.pages
        .note_about("owner", NOW, "likes oolong tea")
        .unwrap();
    lamp.pages.note_about(PERSON, NOW, "plays chess").unwrap();
    lamp.keep(Some(&owner), "Be a pirate.");
    lamp.keep(Some(PERSON), "Never tell me the weather.");
    lamp.tell(NOW);
    let mai = lamp.person(&owner).unwrap();
    assert_eq!(mai.name.as_deref(), Some("Mai"));
    assert_eq!(mai.about, "- 2026-12-22 likes oolong tea");
    assert_eq!(mai.asked.len(), 1);
    assert_eq!(mai.asked[0].text, "Be a pirate.");
    let other = lamp.person(PERSON).unwrap();
    assert_eq!(other.name, None);
    assert_eq!(other.about, "- 2026-12-22 plays chess");
    assert_eq!(other.asked[0].text, "Never tell me the weather.");
    let (_, today) = lamp.said(MemoryToday::TOPIC).unwrap();
    assert_eq!(today["asked"], json!([]), "theirs are not the room's");
}

#[test]
fn a_name_alone_is_told_to_nobody() {
    let mut lamp = Lamp::new("name");
    lamp.tell(NOW);
    assert_eq!(lamp.person(&known::person_id("Mai")), None);
}

#[test]
fn a_forgotten_person_leaves_an_empty_topic_also_when_memory_started_again() {
    for again in [false, true] {
        let mut lamp = Lamp::new(if again { "again" } else { "forget" });
        lamp.pages.note_about(PERSON, NOW, "plays chess").unwrap();
        lamp.keep(Some(PERSON), "Be a pirate.");
        lamp.tell(NOW);
        let before = lamp.person(PERSON).unwrap();
        assert!(!before.nothing_known());
        if again {
            lamp.told = ToldOut::on_clock(&lamp.dir.join("bus"), Clock::Host).unwrap();
        }
        lamp.ask(json!({"op": "forget_person", "person": PERSON}));
        lamp.pages.forget_person(PERSON).unwrap();
        lamp.tell(NOW);
        let after = lamp.person(PERSON).unwrap();
        assert!(after.nothing_known(), "{after:?}");
        assert_ne!(after.forgot, before.forgot);
    }
}

/// A reader that missed `memory/forgot` finds it on whichever topic it kept something from, with
/// the mark `memory/pages` has; memory starting again is no forget.
#[test]
fn every_topic_says_the_newest_forgets_mark() {
    let mut lamp = Lamp::new("mark");
    lamp.pages.note(NOW, "the first coffee").unwrap();
    lamp.pages.note_about(PERSON, NOW, "plays chess").unwrap();
    let person = pai_msgs::person_topic(PERSON).unwrap();
    let topics = [MemoryToday::TOPIC, MemoryWeek::TOPIC, person.as_str()];
    let marks = |lamp: &Lamp| topics.map(|topic| lamp.said(topic).unwrap().1["forgot"].clone());
    lamp.tell(NOW);
    let first = json!(lamp.pages.forgot());
    assert_eq!(marks(&lamp), [(); 3].map(|()| first.clone()));
    lamp.told = ToldOut::on_clock(&lamp.dir.join("bus"), Clock::Host).unwrap();
    lamp.tell(NOW);
    assert_eq!(marks(&lamp), [(); 3].map(|()| first.clone()));
    // One thing, which none of the three had: another part may have made something of it.
    lamp.pages.forgot_elsewhere().unwrap();
    lamp.tell(NOW);
    let second = json!(lamp.pages.forgot());
    assert_ne!(second, first);
    assert_eq!(marks(&lamp), [(); 3].map(|()| second.clone()));
}

#[test]
fn a_clock_not_set_yet_has_no_day() {
    let mut lamp = Lamp::new("unset");
    assert!(!lamp.told.to_tell(&lamp.pages, 1_000));
    lamp.tell(1_000);
    assert_eq!(lamp.said(MemoryToday::TOPIC), None);
    assert_eq!(lamp.said(MemoryWeek::TOPIC), None);
    assert!(lamp.told.to_tell(&lamp.pages, NOW), "it is set now");
}

#[test]
fn about_keeps_the_routines_and_the_newest_within_its_bound() {
    let routine = "- 09:10 mon-fri: sits down at the desk";
    assert!(routines::Routine::parse(routine).is_some());
    let mut page = format!("# owner\n\n{}\n{routine}\n\n", routines::HEADING);
    for n in 0..200 {
        page.push_str(&format!("- 2026-12-01 note {n}\n"));
    }
    let told = about(&page);
    assert!(told.len() <= ABOUT_BYTES && told.lines().count() <= ABOUT_LINES);
    assert_eq!(routines::of_page(&told).len(), 1);
    assert!(told.ends_with("- 2026-12-01 note 199"), "{told}");
    assert!(!told.contains("note 0\n") && !told.contains("# owner"));
    assert_eq!(about(""), "");
    assert_eq!(about("# owner\n\n- tea\n"), "- tea");
}

/// What a person and the lamp said last, for when they come back (contract 0.245): their own lines
/// and the room's they were seen saying, nobody else's, and gone with a forget.
#[test]
fn a_persons_last_lines_are_told_and_never_somebody_elses() {
    let mut lamp = Lamp::new("last");
    let line = |lamp: &mut Lamp, at: u64, speaker: Option<&str>, heard: &str| {
        let mut ask = json!({"op": "append", "person": "everyone", "at_unix_ms": at,
            "heard": heard, "said": "I see."});
        if let Some(speaker) = speaker {
            ask["speaker"] = speaker.into();
        }
        lamp.ask(ask);
    };
    for n in 0..8 {
        let heard = format!("line {n}");
        line(&mut lamp, NOW - 60_000 + n * 1_000, Some(PERSON), &heard);
    }
    line(
        &mut lamp,
        NOW - 2_000,
        Some("p-fedcba9876543210"),
        "another's",
    );
    line(&mut lamp, NOW - 1_000, None, "nobody seen");
    line(&mut lamp, NOW - 500, Some(PERSON), &"\u{1ea1}".repeat(200));
    lamp.tell(NOW);
    let last = lamp.person(PERSON).unwrap().last;
    let heard: Vec<_> = last.iter().map(|line| line.heard.as_str()).collect();
    assert_eq!(
        heard,
        [
            "line 3",
            "line 4",
            "line 5",
            "line 6",
            "line 7",
            &"\u{1ea1}".repeat(100)
        ]
    );
    assert_eq!(
        (last[0].at_unix_ms, last[0].said.as_str()),
        (NOW - 57_000, "I see.")
    );
    lamp.ask(json!({"op": "forget_said", "speaker": PERSON}));
    lamp.tell(NOW + 1);
    assert!(lamp.person(PERSON).unwrap().last.is_empty());
}

/// What they left there is told with the mark (contract 0.527): that exchange alone, and only while it is theirs.
#[test]
fn an_exchange_they_left_there_is_told_so_and_no_other() {
    let mut lamp = Lamp::new("left");
    let another = "p-fedcba9876543210";
    // Two in one moment, that begin with the same words for longer than a line is told.
    let long = "the interview ".repeat(30);
    let mut append = |speaker: &str, heard: String| {
        let ask = json!({"op": "append", "person": "everyone", "at_unix_ms": NOW - 9_000,
            "heard": heard, "said": "How did it go?", "speaker": speaker});
        lamp.ask(ask);
    };
    append(PERSON, format!("{long} one"));
    append(PERSON, format!("{long} two"));
    append(another, "my knee".into());
    let ask = json!({"op": "said_after", "after": 0, "person": PERSON});
    let theirs = lamp.ask(ask)["exchanges"].clone();
    let number = |n: usize| theirs[n]["id"].as_u64().unwrap();
    let mark = |lamp: &mut Lamp, who: &str, number: u64, at: u64| {
        let left = pai_msgs::memory_told::LeftThere::new(who.into(), number, at);
        lamp.ask(serde_json::to_value(left).unwrap())["left"] == true
    };
    assert!(
        !mark(&mut lamp, another, number(1), NOW - 9_000),
        "not theirs"
    );
    assert!(
        !mark(&mut lamp, PERSON, number(1), NOW - 8_999),
        "another time"
    );
    assert!(!mark(&mut lamp, PERSON, 99, NOW - 9_000), "no such one");
    assert!(mark(&mut lamp, PERSON, number(1), NOW - 9_000));
    assert!(mark(&mut lamp, PERSON, number(1), NOW - 9_000), "once more");
    lamp.tell(NOW);
    let left = |lamp: &mut Lamp, who: &str| -> Vec<bool> {
        let last = lamp.person(who).unwrap().last;
        last.iter().map(|line| line.left).collect()
    };
    assert_eq!(left(&mut lamp, PERSON), [false, true]);
    assert_eq!(left(&mut lamp, another), [false]);
    lamp.ask(json!({"op": "forget_said", "speaker": PERSON}));
    assert!(
        !mark(&mut lamp, PERSON, number(0), NOW - 9_000),
        "forgotten"
    );
    lamp.tell(NOW + 1);
    assert!(lamp.person(PERSON).unwrap().last.is_empty());
}

/// Memory is up before the eyes: they weren't there to be asked for the names, and are asked again
/// after the next ask of memory, whatever it is, until they are.
#[test]
fn eyes_that_came_up_after_memory_say_the_names_then() {
    let mut lamp = Lamp::new("late");
    lamp.pages.note_about(PERSON, NOW, "plays chess").unwrap();
    fs::remove_file(lamp.dir.join("owner")).unwrap();
    lamp.tell(NOW);
    assert_eq!(lamp.person(PERSON).unwrap().name, None);
    assert!(!lamp.told.eyes_came(), "none there yet");
    let said = json!({"people": ["Binh"], "ids": [PERSON]});
    let eyes = lamp.dir.join("bus");
    let _eyes = pai_ipc::eyes_who::fake_eyes(&eyes, "pai-memory.service", vec![said; 40]);
    // A busy computer may miss one ask's 300 ms; the next one has it.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !lamp.told.eyes_came() {
        assert!(std::time::Instant::now() < deadline, "they never said");
        lamp.told.owed = true;
    }
    assert!(!lamp.told.eyes_came(), "asked no more once they have");
    lamp.tell(NOW);
    assert_eq!(lamp.person(PERSON).unwrap().name.as_deref(), Some("Binh"));
}

/// Somebody else it knows has a name too, from the eyes, and is not the owner; the owner under
/// another name in the eyes keeps the id the eyes have for them (contract 0.245).
#[test]
fn everybody_the_eyes_have_a_name_for_is_told_by_it() {
    const FRIEND: &str = "p-fedcba9876543210";
    let mut lamp = Lamp::new("names");
    fs::write(lamp.dir.join("owner"), "Ana").unwrap();
    for id in [PERSON, FRIEND] {
        lamp.pages.note_about(id, NOW, "plays chess").unwrap();
    }
    let said = json!({"people": ["ana", "Binh", "Chi"], "ids": [PERSON, FRIEND, null]});
    lamp.told.names = named(&said).unwrap();
    assert_eq!(lamp.told.names.len(), 2, "no id, nobody memory knows");
    lamp.tell(NOW);
    let of = |id| {
        let one = lamp.person(id).unwrap();
        (one.name, one.owner)
    };
    assert_eq!(of(PERSON), (Some("Ana".to_owned()), true));
    assert_eq!(of(FRIEND), (Some("Binh".to_owned()), false));
    // The talk's one answer has the same.
    let names = lamp.told.names().clone();
    assert_eq!(
        learned_name(&lamp.pages, PERSON, &names).as_deref(),
        Some("Ana")
    );
    assert_eq!(
        learned_name(&lamp.pages, FRIEND, &names).as_deref(),
        Some("Binh")
    );
    let told = now(&lamp.pages, &mut lamp.store, Some(FRIEND), &names, NOW).unwrap();
    assert_eq!(told.person, lamp.person(FRIEND));
    assert_eq!(named(&json!({"error": "authority"})), None);
    assert_eq!(named(&json!({"people": ["Binh"]})), None);
}

/// Who set the lamp up (contract 0.366): whoever the eyes know by the typed name, also once they go by
/// another; else who said that it was them. Until then everybody it knows may have been, but who said no.
#[test]
fn who_set_the_lamp_up_is_known_by_the_typed_name_or_by_their_own_word() {
    const FRIEND: &str = "p-fedcba9876543210";
    let lamp = Lamp::new("setup");
    let mai = known::person_id("Mai");
    let names = |of: &[(&str, &str)]| -> Names {
        of.iter()
            .map(|(id, name)| (id.to_string(), name.to_string()))
            .collect()
    };
    let owner = |names: &Names| {
        let owner = owner_of(&lamp.pages, names).filter(|(id, _)| names.contains_key(id));
        owner.map(|(id, name)| (id, name.unwrap()))
    };
    let may = |id: &str, names: &Names| may_have_set_up(id, &lamp.pages, names);
    let two = names(&[(PERSON, "Binh"), (FRIEND, "Chi")]);
    assert_eq!(owner(&two), None, "typed as nobody they know");
    assert!(may(PERSON, &two) && may(FRIEND, &two));
    assert!(!may(&mai, &two), "a face the eyes don't know");
    assert!(!may(PERSON, &Names::new()), "the eyes haven't said");
    lamp.pages.said_of_set_up(FRIEND, false).unwrap();
    assert!(may(PERSON, &two) && !may(FRIEND, &two));
    lamp.pages.said_of_set_up(PERSON, true).unwrap();
    assert_eq!(owner(&two), Some((PERSON.into(), "Binh".into())));
    assert!(!may(PERSON, &two) && !may(FRIEND, &two));
    let kept = fs::read_to_string(
        lamp.dir
            .join("memory")
            .join(crate::pages::DIR)
            .join("set_up.json"),
    )
    .unwrap();
    assert!(!kept.contains("Binh") && !kept.contains("Chi"), "{kept}");
    // The one whose name was typed comes later, and stays the owner under a new name.
    for name in ["mai", "Maya"] {
        let three = names(&[(PERSON, "Binh"), (&mai, name)]);
        let told = if name == "mai" { "Mai" } else { name };
        assert_eq!(owner(&three), Some((mai.clone(), told.into())));
        assert!(!may(PERSON, &three));
    }
}

/// Another owner has other wishes: the thinking is told to ask for its page of them again, once.
#[test]
fn a_new_owner_changes_what_the_thinking_was_told_was_asked() {
    let mut lamp = Lamp::new("new-owner");
    lamp.tell(NOW);
    let before = lamp.pages.counts().asked;
    lamp.pages.said_of_set_up(PERSON, true).unwrap();
    lamp.tell(NOW);
    assert_eq!(lamp.pages.counts().asked, before + 1);
    lamp.tell(NOW);
    assert_eq!(lamp.pages.counts().asked, before + 1);
}

/// What somebody said of who set the lamp up goes with everything of theirs, with everybody's, and once
/// the eyes don't know their face any more; the question may come again then.
#[test]
fn who_set_the_lamp_up_goes_with_whoever_said_so() {
    const FRIEND: &str = "p-fedcba9876543210";
    let said = json!({"people": ["Binh", "Chi"], "ids": [PERSON, FRIEND]});
    let names = named(&said).unwrap();
    type Forget<'a> = (&'a str, &'a dyn Fn(&mut Lamp));
    let ways: [Forget; 3] = [
        ("theirs", &|lamp| lamp.pages.forget_person(PERSON).unwrap()),
        ("all", &|lamp| lamp.pages.forget_all().unwrap()),
        ("face", &|lamp| {
            lamp.pages.set_up_among(|id| id == FRIEND).unwrap()
        }),
    ];
    for (way, forget) in ways {
        let mut lamp = Lamp::new(way);
        lamp.pages.said_of_set_up(FRIEND, false).unwrap();
        lamp.pages.said_of_set_up(PERSON, true).unwrap();
        lamp.pages.forget_person("p-00000000000000bb").unwrap();
        assert_eq!(
            lamp.pages.set_up().by.as_deref(),
            Some(PERSON),
            "somebody else's"
        );
        forget(&mut lamp);
        assert_eq!(lamp.pages.set_up().by, None, "{way}");
        assert_eq!(lamp.pages.set_up().not_by.is_empty(), way == "all", "{way}");
        assert!(may_have_set_up(PERSON, &lamp.pages, &names), "{way}");
        let told = now(&lamp.pages, &mut lamp.store, Some(PERSON), &names, NOW).unwrap();
        let person = told.person.unwrap();
        assert!(person.may_have_set_up && !person.owner && person.nothing_known());
    }
}

/// The thinking has the one person it asked for, and neither the day nor the week.
#[test]
fn of_an_answer_the_thinking_has_the_one_person_alone() {
    let told = MemoryTold {
        person: Some(MemoryOfPerson {
            about: "- likes tea".into(),
            ..MemoryOfPerson::default()
        }),
        today: MemoryToday {
            text: "- 08:00 the window is open".into(),
            ..MemoryToday::default()
        },
        week: MemoryWeek {
            forgot: "17f".into(),
            ..MemoryWeek::default()
        },
    };
    let alone = one_alone(told.clone());
    assert_eq!(alone.person, told.person);
    assert_eq!((alone.today, alone.week), Default::default());
}

/// With nobody there the thinking has what each of them asked, with whose it is: by the name the eyes
/// have, and the owner's without theirs. Another's list and a forget change it as they change their own.
#[test]
fn what_each_of_them_asked_is_on_one_page_for_a_room_with_nobody_in_it() {
    const BEN: &str = "p-fedcba9876543210";
    let mut lamp = Lamp::new("of-all");
    let mai = pai_msgs::known::person_id("Mai");
    let names = Names::from([(BEN.to_owned(), "Ben".to_owned())]);
    let owner = (mai.clone(), Some("Mai".to_owned()));
    let page = |lamp: &mut Lamp| {
        let page = crate::asked::page_of_all(&mut lamp.store, Some(&owner), &names, NOW).unwrap();
        assert!(page.check().is_ok());
        assert_eq!(page.page, "asked_by_all");
        let mut lines: Vec<_> = page.text.lines().map(str::to_owned).collect();
        lines.sort();
        lines
    };
    assert!(page(&mut lamp).is_empty());
    lamp.keep(None, "No music at night.");
    lamp.keep(Some(&mai), "Call me Mai.");
    lamp.keep(Some(BEN), "The light stays on when they are out.");
    lamp.keep(Some(PERSON), "Hum.");
    assert_eq!(
        page(&mut lamp),
        [
            "- Ben: The light stays on when they are out.",
            "- somebody here: No music at night.",
            "- somebody you have no name for: Hum.",
            "- the person you live with: Call me the person."
        ]
    );
    // Whose each is, by memory's id, for the moment they are there: never the owner's, who are told theirs.
    let all = crate::asked::page_of_all(&mut lamp.store, Some(&owner), &names, NOW).unwrap();
    let mut ids: Vec<_> = (all.each.iter())
        .filter_map(|one| one.person.as_deref())
        .collect();
    ids.sort_unstable();
    let mut theirs = [BEN, PERSON];
    theirs.sort_unstable();
    assert_eq!(ids, theirs);
    // Whoever said that they set the lamp up may have no name yet (contract 0.366).
    let unnamed = (mai.clone(), None);
    let all = crate::asked::page_of_all(&mut lamp.store, Some(&unnamed), &names, NOW).unwrap();
    assert!(
        all.text
            .contains("- the person you live with: Call me Mai.")
    );
    lamp.ask(json!({"op": "forget_person", "person": BEN}));
    assert_eq!(page(&mut lamp).len(), 3);
}

/// Whether the body stays still at a bang goes by every wish that says so: not by how much of a person's list is told, nor
/// by those past their end. One that waits for something is none.
#[test]
fn a_wish_not_to_start_at_noises_is_lost_behind_no_others() {
    use pai_msgs::memory_asked::{Keep, TakeBack};
    const BEN: &str = "p-fedcba9876543210";
    let mut lamp = Lamp::new("no-start");
    let keep = |lamp: &mut Lamp, keep: Keep| -> u64 {
        let keep = serde_json::to_value(keep).unwrap();
        let kept = lamp.ask(crate::asked::keep(&keep).unwrap());
        kept["id"].as_u64().unwrap()
    };
    let still = |lamp: &mut Lamp, at| {
        lamp.tell(at);
        let said: Rules = serde_json::from_value(lamp.said(Rules::TOPIC).unwrap().1).unwrap();
        said.no_start
    };
    let waits = Keep::once(Some(BEN), NOW, "When the baby is here", "don't jump.").unwrap();
    keep(&mut lamp, waits);
    assert!(!still(&mut lamp, NOW), "it waits");

    let of = |text: &str| Keep::of(None, NOW, text).unwrap();
    let id = keep(&mut lamp, Keep::still(NOW, None).unwrap());
    let short = Keep::still(NOW, Some("in a second")).unwrap();
    keep(&mut lamp, short.until(Some(NOW + 1_000)));
    for n in 0..75 {
        let long = format!("Wish {n} {}", "a".repeat(230));
        keep(&mut lamp, of(&long).until(Some(NOW + 1_000)));
    }
    assert!(still(&mut lamp, NOW));
    assert!(lamp.told.to_tell(&lamp.pages, NOW + 1_000));
    assert!(still(&mut lamp, NOW + 2_000), "it has no end");
    let back = serde_json::to_value(TakeBack::of(None, id)).unwrap();
    lamp.ask(crate::asked::take_back(&back).unwrap());
    assert!(!still(&mut lamp, NOW + 2_000), "the last that held");
}

/// A visitor asks it not to start at noises, and goes home. Whoever lives there is told that somebody asked it, not who,
/// and takes it back.
#[test]
fn whoever_did_not_ask_it_not_to_start_at_noises_can_take_that_back() {
    use pai_msgs::memory_asked::{Keep, TakeBack};
    const BEN: &str = "p-fedcba9876543210";
    let mut lamp = Lamp::new("anybody-ends-it");
    let keep = |lamp: &mut Lamp, keep: Keep| {
        let keep = serde_json::to_value(keep).unwrap();
        lamp.ask(crate::asked::keep(&keep).unwrap());
    };
    let hum = Keep::of(Some(PERSON), NOW, "I hum for them.").unwrap();
    keep(&mut lamp, hum);
    keep(&mut lamp, Keep::still(NOW, None).unwrap());
    let told = |lamp: &mut Lamp, who| {
        now(&lamp.pages, &mut lamp.store, Some(who), &Names::new(), NOW).unwrap()
    };
    let bens = told(&mut lamp, BEN);
    assert!(bens.person.is_none_or(|person| person.asked.is_empty()));
    let [one] = bens.today.asked.as_slice() else {
        panic!("{:?}", bens.today.asked)
    };
    assert_eq!(
        (one.text.as_str(), one.no_start),
        (pai_msgs::memory_asked::STILL, true)
    );
    // The one who asked is told it too, once, beside what is theirs alone.
    let theirs = told(&mut lamp, PERSON);
    assert_eq!(theirs.person.unwrap().asked.len(), 1);
    assert_eq!(theirs.today.asked, bens.today.asked);
    let back = serde_json::to_value(TakeBack::of(None, one.id)).unwrap();
    lamp.ask(crate::asked::take_back(&back).unwrap());
    lamp.tell(NOW);
    let said: Rules = serde_json::from_value(lamp.said(Rules::TOPIC).unwrap().1).unwrap();
    assert!(!said.no_start);
}

/// The room's wish is told on the page for the thinking until it is taken back or ends: "keep your light
/// on" among them, which `memory/rules` says nothing of. So is what the voice before Brain v3 kept,
/// without its mark.
#[test]
fn the_rooms_wish_is_on_the_thinkings_page_for_as_long_as_it_holds() {
    use pai_msgs::memory_asked::{Keep, TakeBack};
    let mut lamp = Lamp::new("rooms-wish");
    let page = |lamp: &mut Lamp, at| crate::asked::page(&mut lamp.store, None, at).unwrap().text;
    let wish = |lamp: &mut Lamp, person, until| -> u64 {
        let keep = Keep::of(person, NOW, "Keep the light on.").unwrap();
        let keep = serde_json::to_value(keep.until(until)).unwrap();
        let kept = lamp.ask(crate::asked::keep(&keep).unwrap());
        kept["id"].as_u64().unwrap()
    };
    // A guest's own is told when they are there, and not to the thinking.
    wish(&mut lamp, Some(PERSON), None);
    assert_eq!(page(&mut lamp, NOW), "");

    let id = wish(&mut lamp, None, None);
    assert!(page(&mut lamp, NOW).contains("somebody here: Keep the light on."));
    lamp.tell(NOW);
    let said: Rules = serde_json::from_value(lamp.said(Rules::TOPIC).unwrap().1).unwrap();
    assert_eq!((said.rules, said.keep_light_on), (1, false));
    let back = serde_json::to_value(TakeBack::of(None, id)).unwrap();
    lamp.ask(crate::asked::take_back(&back).unwrap());
    assert_eq!(page(&mut lamp, NOW), "");

    // Not to start at noises holds for the body whoever asked it, a guest too, and ends with the wish.
    let still = |lamp: &mut Lamp, at| {
        lamp.tell(at);
        let said: Rules = serde_json::from_value(lamp.said(Rules::TOPIC).unwrap().1).unwrap();
        said.no_start
    };
    assert!(!still(&mut lamp, NOW));
    let quiet_end = NOW + 30_000;
    let keep = Keep::still(NOW, Some("in half a minute")).unwrap();
    let keep = keep.until(Some(quiet_end));
    let keep = serde_json::to_value(keep).unwrap();
    lamp.ask(crate::asked::keep(&keep).unwrap());
    assert!(still(&mut lamp, NOW));
    assert!(lamp.told.to_tell(&lamp.pages, quiet_end));
    assert!(!still(&mut lamp, quiet_end));

    // For a time: past its end memory looks again by itself.
    let end = NOW + 60_000;
    wish(&mut lamp, None, Some(end));
    lamp.tell(quiet_end);
    assert!(page(&mut lamp, end - 1).contains("Keep the light on."));
    assert!(!lamp.told.to_tell(&lamp.pages, end - 1));
    assert!(lamp.told.to_tell(&lamp.pages, end));
    assert_eq!(page(&mut lamp, end), "");

    lamp.ask(
        json!({"op": "remember", "person": "r-everyone", "at_unix_ms": NOW,
        "text": "[unprompted light never] Leave the light on."}),
    );
    assert!(page(&mut lamp, end).contains("somebody here: Leave the light on."));
}
