//! Review of what changed on the night of 2026-10-14
//! (`docs/voice-review-2026-10-14.md`): tests only.
//!
//! The note while the person is still speaking (`pai_voice::called`) and
//! the rule for whom the lamp answers (`pai_voice::attention`), each with
//! its clock passed in.
//! Worker-level tests of the same night are in
//! `src/provider_worker/tests/review_2026_10_14.rs`.
//!
//! The tests whose names begin `review_` show a fault and fail today. The
//! ones that begin `review_sound_` are edges that were tried and held.
use pai_voice::{
    attention::{Attention, NAME_BEFORE_US, Verdict},
    called::{Called, LEAST_SCORE},
    room_told::Room,
};

const SECOND: u64 = 1_000_000;

/// A new session in a busy room, and its first heard request is a line to
/// someone with a name like the lamp's ("Hey Liam, the meeting moved."):
/// the name part reports it plainly (three of ten such lines reached 0.98
/// on lamp-4ace, `docs/attention.md`). The model rightly says nothing, so
/// the voice takes a second look: a written turn of its own, which starts
/// a request on the session like any other. The model rightly says nothing
/// to that either. The next line of the two people's talk is then only the
/// second thing the session has heard, inside the two the rule was made
/// for ("the answers to other people's talk came on a new session's first
/// or second request"), but it is counted as the third, and the rule no
/// longer holds its answer. A hello or a look counts the same way; the
/// second look is what makes it happen in a busy room.
#[test]
fn review_the_lamps_own_second_look_does_not_use_up_a_new_sessions_held_requests() {
    use pai_voice::attention::own_request;
    use std::sync::atomic::Ordering;
    // Request numbers of this test alone: `own_request()` is one for the
    // whole process.
    let (line, look, talk) = (1_001, 1_002, 1_003);
    let mut attention = Attention::default();
    attention.name_heard(100 * SECOND);
    attention.began_at(line, 50, 100 * SECOND + 200_000);
    attention.heard("Hey Liam, the meeting moved.");
    // Nothing comes of it: no output, so nothing to decide.
    own_request().store(look, Ordering::Release);
    attention.began_at(look, 50, 105 * SECOND);
    // Nothing comes of the second look either.
    attention.began_at(talk, 50, 110 * SECOND);
    attention.heard("How was your weekend?");
    let verdict = attention.first_output(talk, Room::Busy, false);
    own_request().store(0, Ordering::Release);
    assert!(
        matches!(verdict, Some(Verdict::Hold(_))),
        "the session's second heard request in a busy room was not held: {verdict:?}"
    );
}

/// The note while the person is still speaking is offered once for a
/// request, never for a faint hearing, never for one that began more than
/// 1.5 s before the request was first seen open, and not for a request that
/// opens later however plain the hearing was.
#[test]
fn review_sound_the_note_is_offered_once_for_the_request_the_name_began() {
    let mut called = Called::default();
    called.name_heard(10 * SECOND, 1.0);
    assert_eq!(called.due(Some(1), 10 * SECOND + 300_000), Some(1));
    called.told(1);
    // Hearings go on coming: still once.
    called.name_heard(10 * SECOND + 900_000, 1.0);
    assert_eq!(called.due(Some(1), 11 * SECOND), None);
    // The next request opens after the window of the last hearing.
    assert_eq!(called.due(None, 12 * SECOND), None);
    assert_eq!(
        called.due(Some(2), 10 * SECOND + 900_000 + NAME_BEFORE_US + 1),
        None
    );
    // A faint one, in the middle of a request, tells nothing. (Under the
    // least score, which was 0.98 when this was written and is 0.9 now.)
    called.name_heard(13 * SECOND, LEAST_SCORE - 0.05);
    assert_eq!(called.due(Some(2), 13 * SECOND + 100_000), None);
}

/// Whom the lamp answers: the name heard counts for the request that
/// began with it and for no later one, across a new session too, and in a
/// quiet room or a running session it changes nothing.
#[test]
fn review_sound_a_name_heard_counts_for_its_own_request_only() {
    let mut attention = Attention::default();
    attention.name_heard(10 * SECOND);
    attention.began_at(1, 1, 10 * SECOND + 200_000);
    assert!(matches!(
        attention.first_output(1, Room::Busy, false),
        Some(Verdict::Play(_))
    ));
    // A new session's first request, ten seconds on: the hearing is old.
    attention.began_at(2, 2, 20 * SECOND);
    attention.heard("How was your weekend?");
    assert!(matches!(
        attention.first_output(2, Room::Busy, false),
        Some(Verdict::Hold(_))
    ));
    // Decided once, at the first output: a name heard after that changes
    // nothing for it.
    attention.name_heard(21 * SECOND);
    assert_eq!(attention.first_output(2, Room::Busy, false), None);
    assert!(attention.holds(2));
}
