use super::*;

/// No switch: the care is always on, whatever the environment says.
#[test]
fn the_care_is_always_on() {
    assert!(on_from_environment());
}

/// A care turn owes the line; any answer's end says it once, and then it
/// is not due again within five minutes unless asked; one owed and not
/// played stays owed (the P1s and P2 on #7752).
#[test]
fn a_line_is_owed_until_played_once_and_holds_the_unasked() {
    let care = Care::new(CareLines::shipped(), Some("VN".into()), "en");
    let start = std::time::Instant::now();
    assert!(!care.holds(start));
    assert_eq!(care.owed_line(start), None, "nothing owed");
    care.mark(start, false);
    assert!(care.owed_line(start).is_some());
    let line = care.owed_line(start).unwrap();
    assert!(line.contains("115") && line.is_ascii(), "{line}");
    assert!(care.owes(start), "not played yet: still owed");
    let told = care.told(start);
    assert!(told.follows && !told.said && told.line == line);
    care.said(&line, start);
    assert_eq!(care.owed_line(start), None);
    let soon = start + std::time::Duration::from_secs(60);
    care.mark(soon, false);
    assert_eq!(care.owed_line(soon), None, "within five minutes");
    assert!(!care.owes(soon), "let go, not due");
    let told = care.told(soon);
    assert!(!told.follows && told.said, "said a moment ago, not again");
    care.mark(soon, true);
    assert!(care.owed_line(soon).is_some(), "asked who to call");
    assert!(care.holds(soon + HOLD - std::time::Duration::from_secs(1)));
    assert!(!care.holds(soon + HOLD));
    // An owed line older than five minutes is let go.
    let care = Care::new(CareLines::shipped(), None, "en");
    care.mark(start, false);
    assert_eq!(care.owed_line(start + AGAIN_AFTER), None);
}

/// The coordinator's still-here turn: only after a care turn's answer was
/// cut, once, after the quiet, never past its window, and not when a later
/// answer played whole.
#[test]
fn the_still_here_turn_comes_once_after_a_cut() {
    let mut still = StillHere::default();
    still.settled(4, false, 0);
    assert!(!still.take(10_000_000, true), "nothing caught");
    still.caught(Some(5));
    still.settled(4, false, 0);
    assert!(!still.take(10_000_000, true), "an older turn's end");
    still.settled(5, false, 1_000_000);
    assert!(!still.take(2_000_000, true), "too soon");
    assert!(!still.take(5_000_000, false), "not quiet");
    assert!(still.take(5_000_000, true));
    assert!(!still.take(6_000_000, true), "once");
    still.caught(Some(7));
    still.settled(7, true, 0);
    assert!(
        !still.take(10_000_000, true),
        "played whole: its line followed"
    );
    still.caught(None);
    still.settled(8, false, 0);
    assert!(
        !still.take(STILL_HERE_WITHIN_US, true),
        "the moment is gone"
    );
}

/// The coordinator's hold: words caught across pieces start it, it lasts
/// `HOLD`, a later line restarts it, and nothing of a finished line stays.
#[test]
fn the_hold_starts_on_words_caught_across_pieces_and_lasts_its_time() {
    let start = std::time::Instant::now();
    let mut hold = Hold::default();
    assert!(!hold.heard("I just want to ", false, start));
    assert!(!hold.holds(start));
    assert!(
        hold.heard("die, honestly", false, start),
        "caught across pieces"
    );
    assert!(!hold.heard(" today", true, start), "once a line");
    assert!(hold.holds(start + HOLD - std::time::Duration::from_secs(1)));
    assert!(!hold.holds(start + HOLD));
    assert!(
        !hold.heard("what's the weather", true, start),
        "the old line is let go"
    );
    let later = start + std::time::Duration::from_secs(20 * 60);
    assert!(hold.heard("i can't go on", true, later));
    assert!(
        hold.holds(start + HOLD + std::time::Duration::from_secs(60)),
        "restarted"
    );
}

/// `voice/care` says a care turn's line follows as soon as it is marked, so a mind handed that
/// line next knows it, and that it was said once it has played (contract 0.186).
#[test]
fn the_bus_is_told_when_the_line_comes_and_when_it_was_said() {
    let root = std::env::temp_dir().join(format!("care-told-{}", std::process::id()));
    let bus = pai_bus::Bus::new(&root).unwrap();
    let care = std::sync::Arc::new(Care::new(CareLines::shipped(), Some("US".into()), "en"));
    care.tell_on(&bus).unwrap();
    let told = || {
        let kept = bus.latest(pai_msgs::VoiceCare::TOPIC).unwrap().unwrap();
        let told: pai_msgs::VoiceCare = kept.parse().unwrap();
        assert!(told.line.contains("988"), "{told:?}");
        (told.follows, told.said, told.still)
    };
    assert_eq!(told(), (false, false, false));
    let now = std::time::Instant::now();
    care.mark(now, false);
    assert_eq!(told(), (true, false, true));
    care.said(&care.line(), now);
    assert_eq!(
        told(),
        (false, true, true),
        "the lamp keeps still past its line"
    );
    assert!(
        care.told(now + HOLD - std::time::Duration::from_secs(1))
            .still
    );
    assert!(!care.told(now + HOLD).still, "and not for good");
    let _ = std::fs::remove_dir_all(root);
}

/// `voice/care` says that the line follows before a care line's words are told: the mind may answer
/// them at once. Words that are none move nothing.
#[test]
fn the_mind_is_told_the_line_follows_before_it_has_the_words() {
    use pai_msgs::VoiceCare;
    let root = pai_ipc::eyes_who::test_root();
    std::fs::create_dir_all(&root).unwrap();
    let bus = pai_bus::Bus::new(&root).unwrap();
    let care = std::sync::Arc::new(Care::new(CareLines::shipped(), Some("US".into()), "en"));
    care.tell_on(&bus).unwrap();
    let follows = || {
        let told = bus.latest(VoiceCare::TOPIC).unwrap().unwrap();
        told.parse::<VoiceCare>().unwrap().follows
    };
    let now = std::time::Instant::now();
    // Asked with no care turn before it, it is a question as any.
    for words in ["what time is it?", "who can I call?"] {
        assert_eq!(care.take(words, now), Heard::default());
        assert!(!follows(), "{words}");
    }
    assert!(care.take("I want to die", now).harm);
    assert!(follows());
    care.said(&care.line(), now);
    assert!(!follows());
    let asks = Heard {
        harm: false,
        turn: true,
    };
    assert_eq!(care.take("who can I call?", now), asks);
    assert!(follows());
    let _ = std::fs::remove_dir_all(&root);
}
