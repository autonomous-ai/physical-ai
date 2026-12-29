use super::*;

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn it_says_it_speaks_once_and_then_how_long() {
    let mut own = Speaking::default();
    let now = Instant::now();
    assert_eq!(own.says("say-1", 0, now), Some(Say::On { name: false }));
    assert_eq!(own.says("say-1", 0, now + SECOND), None);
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
    own.says("say-1", 0, now);
    assert_eq!(own.tick(now + AGAIN - SECOND), None);
    own.played("say-1", now + SECOND);
    assert_eq!(own.tick(now + AGAIN), Some(Say::On { name: false }));
    // An end that may have been lost is not waited for.
    assert_eq!(
        own.lost(now + AGAIN + SECOND),
        Some(Say::Off {
            ms: u64::try_from((AGAIN + SECOND).as_millis()).unwrap()
        })
    );
    assert_eq!(
        own.says("say-1", 0, now + AGAIN + SECOND),
        Some(Say::On { name: false })
    );
}

#[test]
fn a_persons_stop_ends_what_is_told_and_a_late_sentence_says_nothing() {
    let mut own = Speaking::default();
    let now = Instant::now();
    own.says("say-1", 0, now);
    assert_eq!(
        own.stop(u64::MAX, now + SECOND),
        Some(Say::Off { ms: 1000 })
    );
    assert_eq!(own.says("say-1", 0, now + SECOND), None);
    assert!(!own.under_way("say-1"));
    assert_eq!(
        own.says("say-2", 0, now + 2 * SECOND),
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
        others.hear("lamp-b", "boot-1", &said, now),
        Some(Say::On { name: false })
    );
    let again = Some(Say::On { name: false });
    assert_eq!(
        others.hear("lamp-b", "boot-1", &said, now),
        again,
        "each one is passed on"
    );
    let done = json!({"act": "speaking", "on": false, "ms": 70, "words": "zanzibar"});
    assert_eq!(
        others.hear("lamp-b", "boot-1", &done, now),
        Some(Say::Off { ms: 70 })
    );
    assert_eq!(others.hear("lamp-b", "boot-1", &done, now), None);
}

#[test]
fn a_lamp_that_falls_silent_or_leaves_is_no_longer_speaking() {
    let mut others = Others::default();
    let now = Instant::now();
    let on = Say::On { name: false }.data();
    others.hear("lamp-b", "boot-1", &on, now);
    others.hear("lamp-c", "boot-1", &on, now);
    let both = ["lamp-b".to_owned(), "lamp-c".to_owned()];
    assert!(others.over(&both, now + LASTS - SECOND).is_empty());
    assert_eq!(others.over(&both[..1], now + SECOND), ["lamp-c"]);
    assert_eq!(others.over(&both, now + LASTS), ["lamp-b"]);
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
    let on = own.says("say-1", 0, now).unwrap();
    others.hear("lamp-b", "boot-1", &on.data(), now);
    let named = own.name(true, now).unwrap();
    assert_eq!(
        named.data(),
        json!({"act": "speaking", "on": true, "name": true})
    );
    assert_eq!(
        others.hear("lamp-b", "boot-1", &named.data(), now),
        Some(Say::On { name: true })
    );
    assert_eq!(own.name(true, now), None, "told once");
    assert_eq!(
        others.hear("lamp-b", "boot-1", &named.data(), now),
        Some(Say::On { name: true })
    );
    let over = own.name(false, now).unwrap();
    assert_eq!(
        others.hear("lamp-b", "boot-1", &over.data(), now),
        Some(Say::On { name: false })
    );
}

/// A person's stop to one lamp ends what that one sends, and nothing of what another says of its own accord.
#[test]
fn another_lamps_own_answer_runs_on_past_a_stop_here() {
    let now = Instant::now();
    let (mut own, mut others) = (Speaking::default(), Others::default());
    own.says("say-a", 0, now);
    others.hear("lamp-b", "boot-1", &Say::On { name: false }.data(), now);
    let told = own.stop(u64::MAX, now).unwrap();
    assert!(matches!(told, Say::Off { .. }), "only its own ends");
    let here = ["lamp-b".to_owned()];
    assert!(others.over(&here, now).is_empty(), "the other still speaks");
}

/// The frames `own` would send for `say`, numbered, as the other lamp takes them.
fn framed(own: &mut Speaking, say: Option<Say>) -> Value {
    own.framed(say.expect("something to say"))
}

#[test]
fn every_on_has_a_number_and_a_length_and_ends_by_itself() {
    let now = Instant::now();
    let (mut own, mut others) = (Speaking::default(), Others::default());
    let say = own.says("say-1", 0, now);
    let on = framed(&mut own, say);
    assert_eq!(on["n"], 1);
    assert_eq!(on["for_ms"], u64::try_from(LASTS.as_millis()).unwrap());
    others.hear("lamp-b", "boot-1", &on, now);
    let here = ["lamp-b".to_owned()];
    assert!(others.over(&here, now + LASTS - SECOND).is_empty());
    // The "off" is lost, or the program was killed: it is over all the same.
    assert_eq!(others.over(&here, now + LASTS), ["lamp-b"]);
}

#[test]
fn it_is_renewed_while_the_speaker_plays_and_not_once_the_voice_is_dead() {
    let now = Instant::now();
    let mut own = Speaking::default();
    own.says("say-1", 0, now);
    own.played("say-1", now + AGAIN - SECOND);
    assert_eq!(own.tick(now + AGAIN), Some(Say::On { name: false }));
    // Nothing played since: the other lamp is left to run out.
    assert_eq!(own.tick(now + 2 * AGAIN), None);
    own.played("say-1", now + 3 * AGAIN);
    assert_eq!(own.tick(now + 3 * AGAIN), Some(Say::On { name: false }));
}

#[test]
fn an_on_that_comes_after_its_off_is_known_as_old() {
    let now = Instant::now();
    let (mut own, mut others) = (Speaking::default(), Others::default());
    let say = own.says("say-1", 0, now);
    let on = framed(&mut own, say);
    let say = own.ended("say-1", now + SECOND);
    let off = framed(&mut own, say);
    assert_eq!(others.hear("lamp-b", "boot-1", &off, now), None);
    assert_eq!(others.hear("lamp-b", "boot-1", &on, now), None);
    assert!(others.over(&[], now).is_empty(), "nobody is taken to speak");
    // Whatever length a frame claims, it is believed no longer than this lamp's own.
    let mut hour = on.clone();
    hour["for_ms"] = 3_600_000.into();
    let mut third = Others::default();
    third.hear("lamp-b", "boot-1", &hour, now);
    assert_eq!(third.over(&["lamp-b".to_owned()], now + LASTS), ["lamp-b"]);
    // Nor does one that claims none hold longer.
    let mut bare = hour.clone();
    bare.as_object_mut().unwrap().remove("for_ms");
    let mut fourth = Others::default();
    fourth.hear("lamp-b", "boot-1", &bare, now);
    assert!(
        fourth
            .over(&["lamp-b".to_owned()], now + LASTS - SECOND)
            .is_empty()
    );
    assert_eq!(fourth.over(&["lamp-b".to_owned()], now + LASTS), ["lamp-b"]);
    // A lamp started again counts from the start.
    assert_eq!(
        others.hear("lamp-b", "boot-2", &on, now),
        Some(Say::On { name: false })
    );
}

#[test]
fn two_lamps_of_one_name_are_two_and_one_ends_nothing_of_the_others() {
    let now = Instant::now();
    let mut others = Others::default();
    let here = ["lamp-a".to_owned()];
    let on = Say::On { name: false }.data();
    let off = Say::Off { ms: 5 }.data();
    assert_eq!(
        others.hear("lamp-a", "boot-1", &on, now),
        Some(Say::On { name: false })
    );
    assert_eq!(
        others.hear("lamp-a", "boot-2", &on, now),
        Some(Say::On { name: false })
    );
    assert_eq!(
        others.hear("lamp-a", "boot-2", &off, now),
        None,
        "one still speaks"
    );
    // One that never said it speaks says it stopped.
    assert_eq!(others.hear("lamp-a", "boot-3", &off, now), None);
    assert!(others.over(&here, now).is_empty());
    assert_eq!(
        others.hear("lamp-a", "boot-1", &off, now),
        Some(Say::Off { ms: 5 })
    );
}

/// Anything on a network can make up a lamp for each frame: what is kept of them runs out.
#[test]
fn what_is_kept_of_a_lamps_numbers_runs_out() {
    let now = Instant::now();
    let mut others = Others::default();
    let here = ["lamp-b".to_owned()];
    let off = json!({"act": "speaking", "on": false, "n": 1});
    for lamp in 0..90 {
        others.hear("lamp-b", &lamp.to_string(), &off, now);
    }
    others.over(&here, now + LASTS - SECOND);
    assert_eq!(others.last.len(), 90);
    others.over(&here, now + LASTS);
    assert!(others.last.is_empty());
}

/// The model that judges the words answers about a second after them: an answer begun meanwhile isn't what was stopped.
#[test]
fn a_stop_ends_what_began_before_it_was_said_and_nothing_after() {
    let mut own = Speaking::default();
    let now = Instant::now();
    own.says("old", 1_000, now);
    own.says("new", 3_000, now);
    assert_eq!(own.stop(2_000, now), None, "the new one goes on");
    assert!(!own.under_way("old") && own.under_way("new"));
    assert_eq!(own.says("old", 4_000, now), None);
    assert!(!own.under_way("old"), "a later sentence of the stopped one");
    assert!(own.ended("new", now + SECOND).is_some());
}

#[test]
fn what_goes_on_sounding_after_a_lost_message_is_told_again() {
    let mut own = Speaking::default();
    let now = Instant::now();
    own.says("say-1", 1_000, now);
    assert!(matches!(own.lost(now + SECOND), Some(Say::Off { .. })));
    assert_eq!(
        own.played("say-1", now + SECOND),
        Some(Say::On { name: false })
    );
    assert!(matches!(
        own.ended("say-1", now + 2 * SECOND),
        Some(Say::Off { .. })
    ));
    // Nothing it never said, nor one that is over, comes by sounding.
    assert_eq!(own.played("say-1", now + 2 * SECOND), None);
    assert_eq!(own.played("chime", now + 2 * SECOND), None);
}

#[test]
fn a_stop_holds_for_one_that_a_lost_message_had_let_go() {
    let mut own = Speaking::default();
    let now = Instant::now();
    own.says("say-1", 1_000, now);
    own.lost(now);
    own.stop(2_000, now);
    assert_eq!(own.played("say-1", now + SECOND), None);
}

/// Many answers a lost message let go, none of whose ends ever came, must not push the one just stopped out of what is kept.
#[test]
fn what_was_just_stopped_stays_stopped_past_many_let_go() {
    let mut own = Speaking::default();
    let now = Instant::now();
    for i in 0..16u64 {
        own.says(&format!("old-{i}"), i, now);
    }
    own.lost(now);
    own.says("a-new", 100, now);
    own.stop(200, now);
    assert_eq!(own.says("a-new", 300, now), None);
    assert!(!own.under_way("a-new"));
}

/// Of those let go, the one that began first is dropped, not the first by name.
#[test]
fn the_oldest_let_go_is_dropped_first() {
    let mut own = Speaking::default();
    let now = Instant::now();
    for i in 0..17u64 {
        own.says(&format!("say-{}", 9 + i), i, now);
    }
    own.lost(now);
    assert_eq!(own.played("say-9", now), None, "began first");
    assert!(own.played("say-10", now).is_some());
}
