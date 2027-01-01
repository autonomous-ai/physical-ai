use super::*;
use pai_msgs::Called;

fn heard(line: &str, who: Option<PersonSlot>) -> HearingLine {
    HearingLine {
        name_in_line: None,
        words_before_name: false,
        since_name: false,
        another_voice: false,
        line: line.into(),
        r#final: false,
        called: Called {
            open: false,
            why: None,
        },
        who,
        face: None,
        seen_by: None,
        not_by: Vec::new(),
        faced: false,
        start_us: 1,
        until_us: None,
        voices: Vec::new(),
        person_sure: None,
        words: None,
        sound: None,
        opened: None,
        care: false,
        harm: false,
        cut_answer: false,
        words_unknown: false,
        again: None,
        language: None,
        other_reading: None,
        first_words: None,
    }
}

fn reply(entries: usize) -> Value {
    let entries: Vec<Value> = (0..entries)
        .map(|n| json!({"kind":"kept","id":n,"text":"likes green tea"}))
        .collect();
    json!({"ok": true, "entries": entries})
}

const PERSON: &str = "p-0123456789abcdef";
const OTHER: &str = "p-fedcba9876543210";

/// On a scene's clock the watcher takes the scene's line and says
/// `memory/ahead` on that clock, renewed by the scene's seconds.
#[test]
fn on_a_scenes_clock_the_line_and_what_is_said_are_the_scenes() {
    const BOOT: &str = "pai-sim-scene";
    const AT_US: u64 = 5_000_000;
    const WALL_MS: u64 = 1_700_000_000_000;
    let root = PathBuf::from(format!("/tmp/lmc{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir(&root).unwrap();
    let file = root.join("clock");
    let tick = |at_us: u64| {
        let next = root.join("clock.next");
        std::fs::write(&next, format!("{at_us} {}", WALL_MS + at_us / 1_000)).unwrap();
        std::fs::rename(&next, &file).unwrap();
    };
    assert!(Clock::scene(&file, BOOT).is_err());
    tick(AT_US);
    let clock = Clock::scene(&file, BOOT).unwrap();
    assert_eq!(clock.now_us(), AT_US);
    let bus_root = root.join("b");
    let bus = clock.bus(&bus_root).unwrap();
    let mut said = bus.subscribe_typed(TOPIC, "observer", TYPE).unwrap();
    let mut voice = bus
        .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "voice")
        .unwrap();
    voice.stamp_monotonic_clock();
    let stop = Arc::new(AtomicBool::new(false));
    let watcher = watch(
        &bus_root,
        root.join("m"),
        Shared::default(),
        Arc::clone(&stop),
        clock.clone(),
    )
    .unwrap();
    // Until the line is said, and then once more for no change but the
    // scene's second passing. Never waits forever.
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    let (mut at_us, mut heard_at) = (AT_US, Vec::new());
    while heard_at.len() < 2 {
        assert!(std::time::Instant::now() < deadline, "{heard_at:?}");
        at_us += 100_000;
        tick(at_us);
        voice.publish_json(at_us, &heard("l-1", None)).unwrap();
        while let Some(message) = said.recv(Duration::from_millis(30)).unwrap() {
            let ahead: MemoryAhead = message.parse().unwrap();
            assert_eq!(message.header.clock.as_deref(), Some(BOOT));
            assert_eq!(ahead.at_us, message.header.at_us);
            if ahead.line.as_deref() == Some("l-1") {
                assert_eq!((ahead.known, ahead.state), (false, State::None));
                heard_at.push(ahead.at_us);
            }
        }
    }
    assert!((AT_US..=at_us).contains(&heard_at[0]), "{heard_at:?}");
    assert!(heard_at[1] - heard_at[0] >= HEARTBEAT_US, "{heard_at:?}");
    stop.store(true, Ordering::Relaxed);
    watcher.join().unwrap();
    // The scene's folder gone: the time holds where it was.
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(clock.now_us(), at_us);
}

/// A kept recall for `line`, placed on slot 0 and `PERSON`, ready at `at`.
fn ready(line: &str, at: u64) -> Kept {
    let mut kept = Kept::default();
    kept.open(line, Some((0, PERSON)), at);
    kept.recalled(line, Some(reply(2)), at);
    kept
}

#[test]
fn a_line_opens_once_and_follows_its_placement() {
    let mut lines = Lines::default();
    // Placed on nobody as it opens: opened, with no slot.
    assert_eq!(lines.heard(&heard("l1", None)), Some(("l1".into(), None)));
    assert_eq!(lines.heard(&heard("l1", None)), None);
    // Placed later in the same line: its slot, once.
    assert_eq!(
        lines.heard(&heard("l1", Some(0))),
        Some(("l1".into(), Some(0)))
    );
    assert_eq!(lines.heard(&heard("l1", Some(0))), None);
    // Its final message takes the placement back: no slot now.
    let mut taken_back = heard("l1", None);
    taken_back.r#final = true;
    assert_eq!(lines.heard(&taken_back), Some(("l1".into(), None)));
    assert_eq!(lines.heard(&taken_back), None);
    // A new line, placed as it opens, then moved to another slot.
    assert_eq!(
        lines.heard(&heard("l2", Some(1))),
        Some(("l2".into(), Some(1)))
    );
    assert_eq!(lines.heard(&heard("l2", Some(1))), None);
    assert_eq!(
        lines.heard(&heard("l2", Some(0))),
        Some(("l2".into(), Some(0)))
    );
}

/// The second reading of a line comes while the next one is open: that one stays open.
#[test]
fn a_second_reading_opens_no_line_again() {
    let mut lines = Lines::default();
    let slot = Some(0);
    assert!(lines.heard(&heard("l-1", slot)).is_some());
    assert!(lines.heard(&heard("l-2", slot)).is_some());
    let mut better = heard("l-1", slot);
    better.r#final = true;
    better.again = Some(pai_msgs::ReadAgain::Better);
    assert_eq!(lines.heard(&better), None);
    assert_eq!(lines.heard(&heard("l-2", slot)), None);
}

#[test]
fn a_placement_taken_back_drops_what_was_kept() {
    let mut kept = ready("a", 0);
    assert!(kept.answer(&json!("a"), None, 1).is_ok());
    // The same line opened again with no one placed on it.
    assert_eq!(kept.open("a", None, 2), None);
    assert_eq!(kept.answer(&json!("a"), None, 3), Err("none".to_owned()));
    assert!(!kept.said(3).known);
}

#[test]
fn only_the_one_known_person_alone_in_view_at_that_slot_counts() {
    let alone = json!({"people_in_view":1,"known_in_view":1,"people":[{"known":true}]});
    assert!(alone_and_known(&alone, 0));
    // Another slot, a room of two, nobody known, or no people: no.
    assert!(!alone_and_known(&alone, 1));
    let two =
        json!({"people_in_view":2,"known_in_view":1,"people":[{"known":true},{"known":false}]});
    assert!(!alone_and_known(&two, 0));
    let unknown = json!({"people_in_view":1,"known_in_view":0,"people":[{"known":false}]});
    assert!(!alone_and_known(&unknown, 0));
    assert!(!alone_and_known(
        &json!({"people_in_view":1,"known_in_view":1}),
        0
    ));
    assert!(!alone_and_known(&json!({}), 0));
}

#[test]
fn a_line_is_recalled_only_for_a_person_it_is_placed_on() {
    let mut kept = Kept::default();
    // A line placed on nobody (someone off camera speaks while a known
    // person sits there): nothing is recalled.
    assert_eq!(kept.open("a", None, 10), None);
    assert_eq!(kept.said(10).state, State::None);
    assert!(!kept.said(10).known);
    assert_eq!(kept.answer(&json!("a"), None, 10), Err("none".to_owned()));
    // Something that is no person id the eyes give: nobody.
    assert_eq!(kept.open("b", Some((0, "everyone")), 20), None);
    assert_eq!(
        kept.open("c", Some((0, PERSON)), 30).as_deref(),
        Some(PERSON)
    );
    assert!(kept.said(30).known);
    assert_eq!(kept.said(30).state, State::Recalling);
    // The next line, placed on nobody: the last one's person is gone.
    assert_eq!(kept.open("d", None, 40), None);
    kept.recalled("d", Some(reply(1)), 50);
    assert_eq!(kept.said(50).state, State::None);
}

#[test]
fn a_kept_recall_is_handed_over_only_for_its_own_line() {
    let mut kept = Kept::default();
    assert_eq!(
        kept.answer(&json!("a"), Some(PERSON), 5),
        Err("none".to_owned())
    );
    kept.open("a", Some((0, PERSON)), 1_000);
    assert_eq!(
        kept.answer(&json!("a"), Some(PERSON), 1_000),
        Err("not_ready".to_owned())
    );
    kept.recalled("a", Some(reply(2)), 31_000);
    let said = kept.said(40_000);
    assert_eq!(
        (said.line.as_deref(), said.state, said.entries, said.took_ms),
        (Some("a"), State::Ready, 2, Some(30))
    );
    // No words and no id on the topic.
    let text = serde_json::to_string(&said).unwrap();
    assert!(!text.contains("tea") && !text.contains(PERSON), "{text}");
    let answer = kept.answer(&json!("a"), None, 40_000).unwrap();
    assert_eq!(answer["entries"].as_array().unwrap().len(), 2);
    assert_eq!(answer["ahead"], "a");
    assert!(kept.answer(&json!("a"), Some(PERSON), 40_000).is_ok());
    // The wrong line id, or the newest line (`true`): nothing.
    assert_eq!(
        kept.answer(&json!("b"), None, 40_000),
        Err("none".to_owned())
    );
    assert_eq!(
        kept.answer(&json!(true), None, 40_000),
        Err("none".to_owned())
    );
    assert_eq!(
        kept.answer(&json!(3), None, 40_000),
        Err("bad_ahead".to_owned())
    );
    // A caller naming another person's turn: nothing.
    assert_eq!(
        kept.answer(&json!("a"), Some(OTHER), 40_000),
        Err("none".to_owned())
    );
    // A summary counts as one.
    kept.open("s", Some((0, PERSON)), 2_000);
    kept.recalled(
        "s",
        Some(json!({"ok":true,"summary":{"text":"x"},"entries":[]})),
        3_000,
    );
    assert_eq!(
        (kept.said(0).state, kept.said(0).entries),
        (State::Ready, 1)
    );
    // A recall of a line no longer the newest is dropped.
    kept.open("b", Some((0, PERSON)), 50_000);
    kept.recalled("a", Some(reply(1)), 60_000);
    assert_eq!(
        kept.answer(&json!("b"), None, 60_000),
        Err("not_ready".to_owned())
    );
    // Nothing found, or the recall failed: nothing to answer.
    kept.recalled("b", Some(reply(0)), 60_000);
    assert_eq!(kept.said(60_000).state, State::None);
    kept.open("c", Some((0, PERSON)), 70_000);
    kept.recalled("c", None, 80_000);
    assert_eq!(
        kept.answer(&json!("c"), None, 80_000),
        Err("none".to_owned())
    );
    // Its time passes: nothing is kept.
    let mut kept = ready("d", 100_000);
    assert!(!kept.expire(100_000 + KEPT_FOR_US - 1));
    assert!(kept.expire(100_000 + KEPT_FOR_US));
    assert_eq!(kept.said(0).line, None);
    // A forget: nothing is kept.
    let mut kept = ready("e", 0);
    kept.forget();
    assert_eq!(kept.answer(&json!("e"), None, 1), Err("none".to_owned()));
}

#[test]
fn it_is_handed_over_only_while_the_eyes_still_know_the_same_person() {
    let mut kept = ready("a", 0);
    // Asked again only once CONFIRM_EVERY_US has passed.
    assert_eq!(kept.to_confirm(CONFIRM_EVERY_US - 1), None);
    assert_eq!(kept.to_confirm(CONFIRM_EVERY_US), Some(0));
    // The same person: confirmed, and handed over while that is fresh.
    assert!(!kept.confirm(Some(PERSON), CONFIRM_EVERY_US));
    assert!(
        kept.answer(
            &json!("a"),
            None,
            CONFIRM_EVERY_US + CONFIRMED_WITHIN_US - 1
        )
        .is_ok()
    );
    // No answer from the eyes since (the eyes away, or stalled): nothing.
    assert_eq!(
        kept.answer(&json!("a"), None, CONFIRM_EVERY_US + CONFIRMED_WITHIN_US),
        Err("none".to_owned())
    );

    // The person leaves and another known person sits down within the same
    // line: what was kept goes at once, and the line is no one's.
    let mut kept = ready("b", 0);
    assert!(kept.confirm(Some(OTHER), CONFIRM_EVERY_US));
    let said = kept.said(CONFIRM_EVERY_US);
    assert_eq!(
        (said.line.as_deref(), said.known, said.state, said.entries),
        (Some("b"), false, State::None, 0)
    );
    assert_eq!(
        kept.answer(&json!("b"), None, CONFIRM_EVERY_US),
        Err("none".to_owned())
    );
    assert_eq!(kept.to_confirm(10 * CONFIRM_EVERY_US), None);
    // A recall that comes back after that is not kept.
    kept.recalled("b", Some(reply(1)), CONFIRM_EVERY_US);
    assert_eq!(kept.said(0).state, State::None);

    // The eyes away, or nobody known alone there: the same.
    let mut kept = ready("c", 0);
    assert!(kept.confirm(None, CONFIRM_EVERY_US));
    assert_eq!(
        kept.answer(&json!("c"), None, CONFIRM_EVERY_US),
        Err("none".to_owned())
    );
}

/// Each line that opens, by its own topic and by the world: both the same, the world a little later; one that only one of them tells of is said. What the
/// world still has from before is no opening.
#[test]
fn the_world_tells_of_each_line_as_its_own_topic_does() {
    let root = PathBuf::from(format!("/tmp/pmw-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let bus = Bus::new(&root).unwrap();
    let mut world =
        (bus.publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "lamp_world"))
            .unwrap();
    let mut from_world = FromWorld::on(&bus, 1_000).unwrap();
    let step = |n: u64, at_us: u64, line: &str| {
        let mut step = serde_json::to_value(heard(line, None)).unwrap();
        (step["n"], step["at_us"], step["boot"]) = (json!(n), json!(at_us), json!("ear-1"));
        step
    };
    // Told 23 ms behind its newest line, however late it is read here.
    let mut says = |lines: &[Value]| {
        let state = json!({"signals": {"steps": {"lines": lines}}});
        let newest_us = lines.last().unwrap()["at_us"].as_u64().unwrap();
        (world.publish_json(newest_us + 23_000, &state)).unwrap();
        let new = from_world.since();
        assert!(new.iter().all(|(_, behind_us)| *behind_us == 23_000));
        new.into_iter()
            .map(|(line, _)| line.line)
            .collect::<Vec<_>>()
    };
    let (old, one, two) = (
        step(5, 900, "l-0"),
        step(6, 2_000, "l-1"),
        step(7, 3_000, "l-2"),
    );
    assert!(says(std::slice::from_ref(&old)).is_empty());
    assert_eq!(says(&[old, one.clone()]), ["l-1"]);
    assert_eq!(says(&[one, two]), ["l-2"], "each once");

    let mut beside = Beside::default();
    assert!(beside.opened("l-1", None, 10_000).is_none());
    let same = beside.opened("l-1", Some(23_000), 1_800_000).unwrap();
    assert!(
        same.contains("1 the same by both, 0 by one alone, the world at most 23 ms behind"),
        "{same}"
    );
    beside.opened("l-2", Some(4_000), 40_000);
    assert!(beside.left(50_000).is_none(), "the other may still come");
    let left = beside.left(40_001 + 3_000_000).unwrap();
    assert!(
        left.contains("1 by one alone") && left.contains("1 of them by the world alone"),
        "{left}"
    );
    assert!(beside.left(9_000_000).is_none(), "said once");
    let _ = std::fs::remove_dir_all(&root);
}
