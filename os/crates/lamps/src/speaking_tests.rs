use super::*;

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn it_says_it_speaks_once_and_then_how_long() {
    let mut own = Speaking::default();
    let now = Instant::now();
    assert_eq!(own.says("say-1", now), Some(Say::On));
    assert_eq!(own.says("say-1", now + SECOND), None);
    assert_eq!(own.played("say-1", false, now + SECOND), None);
    assert_eq!(
        own.played("say-1", true, now + 3 * SECOND),
        Some(Say::Off { ms: 3000 })
    );
    // A sound that is no saying, a chime or music, is not speaking.
    assert_eq!(own.played("chime-1", false, now + 4 * SECOND), None);
}

#[test]
fn a_long_one_is_said_again_and_a_lost_end_is_not_waited_for_for_ever() {
    let mut own = Speaking::default();
    let now = Instant::now();
    own.says("say-1", now);
    for second in 1..10 {
        assert_eq!(own.played("say-1", false, now + second * SECOND), None);
    }
    assert_eq!(own.played("say-1", false, now + AGAIN), Some(Say::On));
    assert_eq!(own.tick(now + AGAIN + QUIET), Some(Say::Off { ms: 15_000 }));
}

#[test]
fn a_persons_stop_ends_what_is_told_and_a_late_sentence_says_nothing() {
    let mut own = Speaking::default();
    let now = Instant::now();
    own.says("say-1", now);
    assert_eq!(own.stop(now + SECOND), Some(Say::Off { ms: 1000 }));
    assert_eq!(own.says("say-1", now + SECOND), None);
    assert_eq!(own.says("say-2", now + 2 * SECOND), Some(Say::On));
}

#[test]
fn nothing_but_that_it_speaks_and_how_long_is_told_or_taken() {
    assert_eq!(Say::On.data(), json!({"act": "speaking", "on": true}));
    assert_eq!(
        Say::Off { ms: 5 }.data(),
        json!({"act": "speaking", "on": false, "ms": 5})
    );
    // Words another lamp sends beside are not taken: there is nowhere here to put them.
    let mut others = Others::default();
    let now = Instant::now();
    let said = json!({"act": "speaking", "on": true, "words": "zanzibar"});
    assert_eq!(others.hear("lamp-b", &said, now), Some(Say::On));
    assert_eq!(others.hear("lamp-b", &said, now), None);
    let done = json!({"act": "speaking", "on": false, "ms": 70, "words": "zanzibar"});
    assert_eq!(others.hear("lamp-b", &done, now), Some(Say::Off { ms: 70 }));
    assert_eq!(others.hear("lamp-b", &done, now), None);
}

#[test]
fn a_lamp_that_falls_silent_or_leaves_is_no_longer_speaking() {
    let mut others = Others::default();
    let now = Instant::now();
    let on = Say::On.data();
    others.hear("lamp-b", &on, now);
    others.hear("lamp-c", &on, now);
    let both = ["lamp-b".to_owned(), "lamp-c".to_owned()];
    assert!(others.over(&both, now + LOST - SECOND).is_empty());
    assert_eq!(others.over(&both[..1], now + SECOND), ["lamp-c"]);
    assert_eq!(others.over(&both, now + LOST), ["lamp-b"]);
}
