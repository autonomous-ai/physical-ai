//! A talk in pieces, from the door to the route that says it, and back from
//! what the speaker played ([`super::super::talk`]).
use super::*;
use crate::{
    phrases::Playing,
    provider_worker::ProviderOutput,
    second_provider::{TalkEvent, Talks},
};
use futures_util::{StreamExt, stream::BoxStream};
use pai_msgs::PhrasesEnd;

const LINE: &str = "h-9.8-7";
const ACT: &str = "pai-act.service";
/// The voice's own number for that line's turn.
const TURN: u64 = 41;
const SECOND: usize = pai_audio::RENDER_RATE as usize;

fn first(text: &str) -> Value {
    json!({"talk": "t-1", "n": 1, "text": text, "answers_line": LINE, "cause": LINE,
        "claim": claimed(None, "talker", Priority::Conversation, soon())["claim"]})
}

fn next(n: u32, text: &str, ended: Option<&str>) -> Value {
    let mut body = json!({"talk": "t-1", "n": n, "text": text});
    if let Some(ended) = ended {
        body["ended"] = json!(ended);
    }
    body
}

/// The door, and the route's talks behind it.
fn lamp() -> (Fixture, Talks) {
    let lamp = Fixture::as_unit(ACT);
    let talks = Talks::default();
    talks.serve_for_test(&lamp.bus);
    (lamp, talks)
}

type Coming = BoxStream<'static, Result<TalkEvent, crate::second_provider::TalkError>>;

/// The next words the route has to say, past the line's name.
fn words(coming: &mut Coming) -> Option<String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        loop {
            match coming.next().await? {
                Ok(TalkEvent::Text(words)) => return Some(words),
                Ok(TalkEvent::Done) | Err(_) => return None,
                Ok(_) => {}
            }
        }
    })
}

impl Fixture {
    /// The turn `TURN` answers [`LINE`], and `words` sound for a second.
    fn sounds(&self, words: &str) {
        self.phrases.observe(&ProviderOutput::Answering {
            request: TURN,
            of: LINE.into(),
        });
        self.phrases.answering(Some(TURN));
        self.phrases.piece(TURN, Some(words));
        self.phrases.samples(TURN, SECOND);
        self.phrases.piece_over(TURN);
    }

    /// The speaker has `ms` of it.
    fn played(&self, ms: u64) {
        let now = pai_ipc::monotonic_us();
        let playing = Playing {
            handed: ms * SECOND as u64 / 1_000,
            until_us: now,
        };
        self.phrases.tick(Some(TURN), Some(playing), now);
    }
}

#[test]
fn a_talk_is_said_as_it_comes_and_has_one_outcome_with_all_of_it_heard() {
    let (mut lamp, talks) = lamp();
    let id = lamp.client.goal("a-1", &first("Oh, hello."), WAIT);
    id.unwrap().unwrap();
    // Before its next words are asked for.
    let mut coming = talks.answer(LINE);
    assert_eq!(words(&mut coming).as_deref(), Some("Oh, hello."));
    lamp.client
        .goal("a-2", &next(2, " Come in.", Some("whole")), WAIT)
        .unwrap()
        .unwrap();
    let taken = lamp.client.result(WAIT).unwrap().unwrap();
    assert_eq!(taken.body, json!({"outcome": "taken"}));
    assert_eq!(words(&mut coming).as_deref(), Some(" Come in."));
    assert_eq!(words(&mut coming), None);

    lamp.sounds("Oh, hello. Come in.");
    lamp.played(1_000);
    lamp.phrases.ended(TURN, PhrasesEnd::Done, 1);
    let outcome = lamp.outcome();
    assert_eq!((outcome.ask.as_str(), outcome.outcome), ("a-1", Went::Did));
    assert_eq!(outcome.heard, Some(16));
    lamp.no_outcome();
}

#[test]
fn a_talk_cut_short_says_how_much_was_heard() {
    let (mut lamp, talks) = lamp();
    lamp.client
        .goal("b-1", &first("One two."), WAIT)
        .unwrap()
        .unwrap();
    let mut coming = talks.answer(LINE);
    assert_eq!(words(&mut coming).as_deref(), Some("One two."));
    lamp.sounds("One two.");
    lamp.phrases.piece(TURN, Some(" Three four."));
    lamp.phrases.samples(TURN, SECOND);
    lamp.played(1_200);
    // A person talks over it: the reply is another's now, and the route lets
    // the talk go.
    lamp.phrases.tick(None, None, pai_ipc::monotonic_us());
    drop(coming);
    let outcome = lamp.outcome();
    assert_eq!(outcome.outcome, Went::Cut);
    assert_eq!(outcome.heard, Some(7));
    // More of it is refused, so its writer stops.
    let refused = lamp.client.goal("b-2", &next(2, " Five.", None), WAIT);
    assert_eq!(refused.unwrap().unwrap_err(), "cut");
}

#[test]
fn its_asker_stops_a_talk_no_turn_has_taken() {
    let (mut lamp, talks) = lamp();
    let id = lamp.client.goal("c-1", &first("Never mind."), WAIT);
    let id = id.unwrap().unwrap();
    lamp.client.cancel("c-stop", &id, WAIT).unwrap();
    let outcome = lamp.outcome();
    assert_eq!(outcome.heard, Some(0));
    assert_ne!(outcome.outcome, Went::Did);
    assert_eq!(
        words(&mut talks.answer(LINE)).as_deref(),
        Some("Never mind.")
    );
}

#[test]
fn a_talk_with_nothing_to_say_is_over_at_once() {
    let (mut lamp, talks) = lamp();
    let mut body = first("");
    body["ended"] = json!("whole");
    lamp.client.goal("d-1", &body, WAIT).unwrap().unwrap();
    let outcome = lamp.outcome();
    assert_eq!((outcome.outcome, outcome.heard), (Went::Did, Some(0)));
    assert_eq!(words(&mut talks.answer(LINE)), None);
}

#[test]
fn a_piece_missing_or_from_another_part_is_refused() {
    let (mut lamp, _talks) = lamp();
    let unknown = lamp.client.goal("e-0", &next(2, "Late.", None), WAIT);
    assert!(unknown.unwrap().is_err());
    lamp.client
        .goal("e-1", &first("One."), WAIT)
        .unwrap()
        .unwrap();
    let gap = lamp.client.goal("e-3", &next(3, "Three.", None), WAIT);
    assert_eq!(gap.unwrap().unwrap_err(), "piece_missing");

    let mut other = Fixture::new();
    let refused = other.client.goal("f-1", &first("One."), WAIT);
    assert_eq!(refused.unwrap().unwrap_err(), "not allowed");
}
