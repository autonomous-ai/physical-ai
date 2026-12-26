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
    json!({"talk": "t-1", "n": 1, "text": text, "answers_line": LINE, "cause": LINE, "start_before_us": soon(),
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

/// What the way in pieces costs, beside the seconds a model and a voice take:
/// from a piece's ask at the door to its words at the route, across both of
/// the voice's processes' services.
#[test]
fn a_pieces_words_reach_the_route_in_milliseconds() {
    let (mut lamp, talks) = lamp();
    let mut coming = None;
    let mut took = Vec::new();
    for n in 1..=200 {
        let piece = if n == 1 {
            first("word 1")
        } else {
            next(n, &format!("word {n}"), None)
        };
        let started = Instant::now();
        lamp.client
            .goal(&format!("m-{n}"), &piece, WAIT)
            .unwrap()
            .unwrap();
        let coming = coming.get_or_insert_with(|| talks.answer(LINE));
        assert_eq!(words(coming), Some(format!("word {n}")));
        took.push(started.elapsed());
    }
    let begins = took[0];
    took.sort();
    let at = |share: usize| took[(took.len() - 1) * share / 100];
    eprintln!(
        "a talk's first piece {begins:?}; of 200, median {:?}, p99 {:?}",
        at(50),
        at(99)
    );
    assert!(at(50) < POLL, "median {:?}", at(50));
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

/// Its asker hears that a talk written whole was stopped, once the turn saying it is cut.
#[test]
fn its_asker_stops_a_talk_written_whole_while_it_is_said() {
    let (mut lamp, talks) = lamp();
    let id = (lamp.client).goal("d-1", &first("One two."), WAIT);
    let id = id.unwrap().unwrap();
    let mut coming = talks.answer(LINE);
    assert_eq!(words(&mut coming).as_deref(), Some("One two."));
    (lamp.client)
        .goal("d-2", &next(2, " Three four.", Some("whole")), WAIT)
        .unwrap()
        .unwrap();
    lamp.sounds("One two.");
    lamp.phrases.piece(TURN, Some(" Three four."));
    lamp.phrases.samples(TURN, SECOND);
    lamp.played(1_200);
    let phrases = Arc::clone(&lamp.phrases);
    // The coordinator's part: it cuts the turn it is told of.
    let cutting = thread::spawn(move || {
        let by = Instant::now() + WAIT;
        while !phrases.asker_stopped(TURN) {
            assert!(Instant::now() < by, "the turn is never cut");
            thread::sleep(POLL);
        }
        phrases.tick(None, None, pai_ipc::monotonic_us());
    });
    lamp.client.cancel("d-stop", &id, WAIT).unwrap();
    cutting.join().unwrap();
    let outcome = lamp.outcome();
    assert_eq!(outcome.outcome, Went::Cut);
    assert_eq!(outcome.heard, Some(7));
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

/// Under the gate's hold, as just after a stop, an answer's words are held back, and the word that
/// a line gets none is not.
#[test]
fn a_talk_with_nothing_to_say_is_taken_under_a_hold() {
    let (mut lamp, talks) = lamp();
    lamp.gate(&["all"]);
    let held = lamp.client.goal("d-1", &first("The "), WAIT).unwrap();
    assert_eq!(held, Err("held".into()));
    let mut nothing = first("");
    nothing["ended"] = json!("whole");
    lamp.client.goal("d-2", &nothing, WAIT).unwrap().unwrap();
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

    // With no time to begin by, nothing would end one no turn takes.
    let mut endless = first("One.");
    endless["talk"] = json!("t-2");
    endless.as_object_mut().unwrap().remove("start_before_us");
    let refused = lamp.client.goal("e-4", &endless, WAIT);
    assert_eq!(refused.unwrap().unwrap_err(), "invalid_piece");
    // A talk's piece that is refused has no end of its own: the talk has it. The first is its ask.
    let end = lamp.outcome();
    let told = (end.ask.as_str(), end.outcome, end.why.as_deref());
    assert_eq!(told, ("e-4", Went::Dropped, Some("invalid_piece")));

    let mut other = Fixture::new();
    let refused = other.client.goal("f-1", &first("One."), WAIT);
    assert_eq!(refused.unwrap().unwrap_err(), "not allowed");
}

impl Fixture {
    /// Whether the voice was asked for a turn for the talk `name`, and
    /// whether as an answer.
    fn turn_asked(&mut self, name: &str) -> Option<bool> {
        let now_us = pai_ipc::monotonic_us();
        self.says.poll(now_us);
        let answers = self.says.mind_answers();
        let (taken, ticket) = self.says.take_talk(now_us)?;
        assert_eq!(taken, name);
        ticket.begun(now_us);
        // Held past the test: a ticket let go ends its say.
        std::mem::forget(ticket);
        Some(answers)
    }
}

#[test]
fn every_talk_has_a_turn_opened_for_it_an_answer_and_a_remark() {
    let (mut answering, _talks) = lamp();
    let goal = answering.client.goal("f-1", &first("Oh, hello."), WAIT);
    goal.unwrap().unwrap();
    assert_eq!(answering.turn_asked(LINE), Some(true));
    let (mut lamp, talks) = lamp();
    let mut remark = first("It's raining.");
    remark.as_object_mut().unwrap().remove("answers_line");
    remark["cause"] = Value::Null;
    lamp.client.goal("g-1", &remark, WAIT).unwrap().unwrap();
    assert_eq!(lamp.turn_asked("t-1"), Some(false));
    assert_eq!(
        words(&mut talks.answer("t-1")).as_deref(),
        Some("It's raining.")
    );
    // Nobody's line is said to be answered by it.
    lamp.phrases.observe(&ProviderOutput::Answering {
        request: TURN,
        of: "t-1".into(),
    });
    assert_eq!(lamp.phrases.answering(Some(TURN)), None);
    assert_eq!(lamp.phrases.ask_of("t-1").as_deref(), Some("g-1"));
}

/// A note of the lamp's own still has its turn open and says its answer there:
/// the turn asked for the talk is never opened, and the talk goes on.
#[test]
fn a_talk_another_turn_says_lets_its_own_turn_go() {
    let (mut lamp, talks) = lamp();
    lamp.client
        .goal("n-1", &first("Oh, hello."), WAIT)
        .unwrap()
        .unwrap();
    lamp.says.poll(pai_ipc::monotonic_us());
    assert!(lamp.says.talk_next());
    let mut coming = talks.answer(LINE);
    assert_eq!(words(&mut coming).as_deref(), Some("Oh, hello."));
    lamp.phrases.observe(&ProviderOutput::Answering {
        request: TURN,
        of: LINE.into(),
    });
    lamp.phrases.answering(Some(TURN));
    let by = Instant::now() + WAIT;
    while lamp.says.talk_next() {
        assert!(Instant::now() < by, "it still waits for a turn");
        thread::sleep(POLL);
        lamp.says.poll(pai_ipc::monotonic_us());
    }
    lamp.client
        .goal("n-2", &next(2, " Come in.", Some("whole")), WAIT)
        .unwrap()
        .unwrap();
    assert_eq!(words(&mut coming).as_deref(), Some(" Come in."));
    lamp.sounds("Oh, hello. Come in.");
    lamp.played(1_000);
    lamp.phrases.ended(TURN, PhrasesEnd::Done, 1);
    assert_eq!(lamp.outcome().outcome, Went::Did);
}

/// A due reminder is asked at a person's rank: the voice knows it as what a
/// person asked for, and a remark of the lamp's own as none.
#[test]
fn a_talk_at_a_persons_rank_is_known_as_what_a_person_asked_for() {
    for (priority, theirs) in [(Priority::Person, true), (Priority::Conversation, false)] {
        let (mut lamp, _talks) = lamp();
        let mut due = first("Your tea is ready.");
        due.as_object_mut().unwrap().remove("answers_line");
        due["cause"] = json!("due-s1-4-1");
        due["claim"] = claimed(None, "talker", priority, soon())["claim"].clone();
        lamp.client.goal("p-1", &due, WAIT).unwrap().unwrap();
        lamp.says.poll(pai_ipc::monotonic_us());
        assert!(lamp.says.talk_next());
        assert_eq!(lamp.says.for_person_next(), theirs, "{priority:?}");
        // It starts in a pause of the talk, as an answer does, and a remark at a second's quiet.
        assert_eq!(lamp.says.starts_in_a_pause(), theirs, "{priority:?}");
        assert_eq!(lamp.turn_asked("t-1"), Some(false));
    }
}

#[test]
fn a_talk_whose_own_turn_never_begins_ends_as_that_does() {
    let (mut lamp, _talks) = lamp();
    lamp.client
        .goal("i-1", &first("Oh, hello."), WAIT)
        .unwrap()
        .unwrap();
    lamp.says.poll(pai_ipc::monotonic_us());
    let (_, ticket) = lamp.says.take_talk(pai_ipc::monotonic_us()).unwrap();
    ticket.answer(crate::say::Outcome::Refused("the lamp is muted".into()));
    let outcome = lamp.outcome();
    assert_eq!((outcome.outcome, outcome.heard), (Went::Dropped, Some(0)));
}
