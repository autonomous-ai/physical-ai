use super::*;

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn it_says_it_speaks_once_and_then_how_long() {
    let mut own = Speaking::default();
    let now = Instant::now();
    assert_eq!(own.says("say-1", now), Some(Say::On { name: false }));
    assert_eq!(own.says("say-1", now + SECOND), None);
    assert_eq!(
        own.ended("say-1", now + 3 * SECOND),
        Some(Say::Off { ms: 3000 })
    );
    // A sound that is no saying, a chime or music, is not speaking.
    assert_eq!(own.ended("chime-1", now + 4 * SECOND), None);
}

#[test]
fn a_pause_in_the_middle_is_still_speaking_and_a_long_one_is_said_again() {
    let mut own = Speaking::default();
    let now = Instant::now();
    own.says("say-1", now);
    assert_eq!(own.tick(now + AGAIN - SECOND), None);
    assert_eq!(own.tick(now + AGAIN), Some(Say::On { name: false }));
    // An end that may have been lost is not waited for.
    assert_eq!(
        own.lost(now + AGAIN + SECOND),
        Some(Say::Off { ms: 31_000 })
    );
    assert_eq!(
        own.says("say-1", now + AGAIN + SECOND),
        Some(Say::On { name: false })
    );
}

#[test]
fn a_persons_stop_ends_what_is_told_and_a_late_sentence_says_nothing() {
    let mut own = Speaking::default();
    let now = Instant::now();
    own.says("say-1", now);
    assert_eq!(own.stop(now + SECOND), Some(Say::Off { ms: 1000 }));
    assert_eq!(own.says("say-1", now + SECOND), None);
    assert!(!own.under_way("say-1"));
    assert_eq!(
        own.says("say-2", now + 2 * SECOND),
        Some(Say::On { name: false })
    );
}

#[test]
fn nothing_but_that_it_speaks_and_how_long_is_told_or_taken() {
    assert_eq!(
        Say::On { name: false }.data(),
        json!({"act": "speaking", "on": true})
    );
    assert_eq!(
        Say::Off { ms: 5 }.data(),
        json!({"act": "speaking", "on": false, "ms": 5})
    );
    // Words another lamp sends beside are not taken: there is nowhere here to put them.
    let mut others = Others::default();
    let now = Instant::now();
    let said = json!({"act": "speaking", "on": true, "words": "zanzibar"});
    assert_eq!(
        others.hear("lamp-b", &said, now),
        Some(Say::On { name: false })
    );
    assert_eq!(others.hear("lamp-b", &said, now), None);
    let done = json!({"act": "speaking", "on": false, "ms": 70, "words": "zanzibar"});
    assert_eq!(others.hear("lamp-b", &done, now), Some(Say::Off { ms: 70 }));
    assert_eq!(others.hear("lamp-b", &done, now), None);
}

#[test]
fn a_lamp_that_falls_silent_or_leaves_is_no_longer_speaking() {
    let mut others = Others::default();
    let now = Instant::now();
    let on = Say::On { name: false }.data();
    others.hear("lamp-b", &on, now);
    others.hear("lamp-c", &on, now);
    let both = ["lamp-b".to_owned(), "lamp-c".to_owned()];
    assert!(others.over(&both, now + LOST - SECOND).is_empty());
    assert_eq!(others.over(&both[..1], now + SECOND), ["lamp-c"]);
    assert_eq!(others.over(&both, now + LOST), ["lamp-b"]);
}

#[cfg(feature = "compare-words")]
#[test]
fn the_comparisons_words_are_one_short_line_of_a_speaking_frame() {
    let said = json!({"act": "speaking", "on": true, "words": "two\nlines"});
    assert_eq!(words(&said).as_deref(), Some("two lines"));
    let long = json!({"act": "speaking", "words": "đ".repeat(400)});
    assert_eq!(words(&long).unwrap().chars().count(), WORDS_MOST);
    assert_eq!(words(&json!({"act": "dance", "words": "x"})), None);
    assert_eq!(words(&json!({"act": "speaking"})), None);
}

#[test]
fn its_name_sounding_is_told_at_once_and_so_is_its_end() {
    let now = Instant::now();
    let (mut own, mut others) = (Speaking::default(), Others::default());
    assert_eq!(own.name(true, now), None, "quiet, it says nothing");
    let on = own.says("say-1", now).unwrap();
    others.hear("lamp-b", &on.data(), now);
    let named = own.name(true, now).unwrap();
    assert_eq!(
        named.data(),
        json!({"act": "speaking", "on": true, "name": true})
    );
    assert_eq!(
        others.hear("lamp-b", &named.data(), now),
        Some(Say::On { name: true })
    );
    assert_eq!(own.name(true, now), None, "told once");
    assert_eq!(others.hear("lamp-b", &named.data(), now), None);
    let over = own.name(false, now).unwrap();
    assert_eq!(
        others.hear("lamp-b", &over.data(), now),
        Some(Say::On { name: false })
    );
}

/// A person's stop to one lamp ends what that one sends, and nothing of what another says of its own accord.
#[test]
fn another_lamps_own_answer_runs_on_past_a_stop_here() {
    let now = Instant::now();
    let (mut own, mut others) = (Speaking::default(), Others::default());
    own.says("say-a", now);
    others.hear("lamp-b", &Say::On { name: false }.data(), now);
    let told = own.stop(now).unwrap();
    assert!(matches!(told, Say::Off { .. }), "only its own ends");
    let here = ["lamp-b".to_owned()];
    assert!(others.over(&here, now).is_empty(), "the other still speaks");
}
