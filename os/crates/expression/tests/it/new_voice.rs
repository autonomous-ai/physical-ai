//! The head without the old voice (`pai-voice`), through the engine with the product's settings: what `pai-speak` and
//! `pai-sound` say, made into turns.
use pai_expression::{
    Catalogue, Engine, Input, Output,
    new_voice::{NewVoice, SPEAKS},
};
use pai_msgs::{
    ClockStamp, JointState, Light, PlayedEnd, Room, RoomState, SpeakerPlayed, Voice, VoiceEvent,
    VoiceNow, VoiceState,
};

const CLOCK: &str = "new-voice-test";
const TICK: u64 = 20_000;
/// What `pai-sound` has in hand of an answer: eight stretches.
const IN_HAND: u64 = 8;

struct Lamp {
    engine: Engine,
    voice: NewVoice,
    sequence: u64,
    /// Whether the turns are given to the engine: without them, today's head.
    turns: bool,
}

impl Lamp {
    fn new(turns: bool) -> Self {
        let product = include_str!("../../../../deploy/product/settings/expression.json");
        let catalogue = Catalogue::from_json(product).unwrap();
        let mut lamp = Self {
            engine: Engine::new(catalogue, true, CLOCK).unwrap(),
            voice: NewVoice::new(CLOCK, "boot"),
            sequence: 0,
            turns,
        };
        let stamp = lamp.stamp(0);
        let value = Light::new(true, "warm", 2).unwrap();
        lamp.engine
            .ingest(0, Input::Light { stamp, value })
            .unwrap();
        lamp
    }

    fn stamp(&mut self, at_us: u64) -> ClockStamp {
        self.sequence += 1;
        ClockStamp {
            clock_id: CLOCK.into(),
            at_us,
            sequence: self.sequence,
        }
    }

    fn give(&mut self, at: u64, inputs: Vec<Input>) -> Vec<Input> {
        if self.turns {
            for input in &inputs {
                self.engine.ingest(at, input.clone()).unwrap();
            }
        }
        inputs
    }

    /// `pai-speak`'s word, and the body's and the room's, as often as they come.
    fn parts(&mut self, at: u64, state: Voice) {
        self.voice.state(at, SPEAKS, &VoiceState::of(state));
        let stamp = self.stamp(at);
        let names = ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"];
        let value = JointState {
            name: names.map(str::to_owned).to_vec(),
            position: vec![0.0; 5],
            commanded: vec![],
            velocity: vec![],
            effort: vec![],
        };
        self.engine
            .ingest(at, Input::Joints { stamp, value })
            .unwrap();
        let stamp = self.stamp(at);
        let value = RoomState {
            state: Room::Quiet,
            another_voice: None,
        };
        self.engine
            .ingest(at, Input::Room { stamp, value })
            .unwrap();
    }

    /// `pai-speak` says `state`: the turns that makes.
    fn says(&mut self, at: u64, state: Voice) -> Vec<(u64, Voice)> {
        self.parts(at, state);
        let turns = self.voice.turns(at);
        states(&self.give(at, turns))
    }

    fn tick(&mut self, at: u64) -> Output {
        let turns = self.voice.turns(at);
        self.give(at, turns);
        self.engine.tick(at)
    }
}

/// An answer's sound: a stressed word about every 1.1 s, a half-second pause every 3 s.
fn level(at: u64) -> f32 {
    let into_sentence = at % 3_000_000;
    if into_sentence >= 2_500_000 {
        0.0
    } else if into_sentence % 1_100_000 < 140_000 {
        0.8
    } else if (at / TICK) % 10 < 6 {
        0.35
    } else {
        0.1
    }
}

fn heard(from_us: u64, to_us: u64, told: f32, coming: Vec<f32>) -> SpeakerPlayed {
    SpeakerPlayed {
        of: Some("say-1".into()),
        from: from_us * 24 / 1_000,
        to: to_us * 24 / 1_000,
        start_us: from_us,
        end_us: to_us,
        level: told,
        coming,
        ended: None,
    }
}

const BEGAN: u64 = 1_000_000;
const ENDED: u64 = 9_000_000;

/// Eight seconds of an answer, told as `pai-sound` tells it: each stretch once it was heard.
fn answer(lamp: &mut Lamp, ahead: bool) -> Vec<(u64, Output)> {
    let mut outputs = Vec::new();
    for at in (0..ENDED + 1_500_000).step_by(TICK as usize) {
        let speaking = (BEGAN..ENDED).contains(&at);
        if at % 500_000 == 0 {
            let state = if speaking {
                Voice::Speaking
            } else {
                Voice::Resting
            };
            lamp.parts(at, state);
        } else if at % 100_000 == 0 {
            // The body speaks more often than `pai-speak`.
            let stamp = lamp.stamp(at);
            let names = ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"];
            let value = JointState {
                name: names.map(str::to_owned).to_vec(),
                position: vec![0.0; 5],
                commanded: vec![],
                velocity: vec![],
                effort: vec![],
            };
            lamp.engine
                .ingest(at, Input::Joints { stamp, value })
                .unwrap();
        }
        if (BEGAN + TICK..=ENDED).contains(&at) {
            let from = at - TICK;
            let of = |start: u64| level(start - BEGAN);
            let coming = (0..IN_HAND).map(|n| at + n * TICK);
            let coming = coming.take_while(|start| ahead && *start < ENDED);
            let played = heard(from, at, of(from), coming.map(of).collect());
            let inputs = lamp.voice.played(at, &played);
            lamp.give(at, inputs);
        }
        outputs.push((at, lamp.tick(at)));
    }
    outputs
}

fn named(output: &Output, name: &str) -> bool {
    output
        .state
        .behaviours
        .iter()
        .any(|planned| planned == name)
}

fn starts(outputs: &[(u64, Output)], name: &str) -> usize {
    let began = |w: &&[(u64, Output)]| !named(&w[0].1, name) && named(&w[1].1, name);
    outputs.windows(2).filter(began).count()
}

#[test]
fn it_nods_and_sways_as_it_speaks_and_settles_after() {
    let outputs = answer(&mut Lamp::new(true), true);
    let nods = starts(&outputs, "nodding on a stressed word");
    assert!((2..=3).contains(&nods), "{nods}");
    assert!(starts(&outputs, "swaying between sentences") >= 1);
    let mut after = outputs.iter().filter(|(at, _)| *at >= ENDED);
    assert!(after.any(|(_, output)| named(output, "settling as it finishes")));

    // Without the turns the head stands still, as it does today.
    let dead = answer(&mut Lamp::new(false), true);
    assert!(dead.iter().all(|(_, output)| output.body.is_none()));
}

fn states(inputs: &[Input]) -> Vec<(u64, Voice)> {
    let states = inputs.iter().filter_map(|input| match input {
        Input::Progress(said) => Some((said.timing.turn, said.timing.state)),
        _ => None,
    });
    states.collect()
}

#[test]
fn each_line_is_a_turn_and_talking_over_it_ends_the_last() {
    let mut lamp = Lamp::new(true);
    let of = |turn| move |state| (turn, state);
    let (listens, thinks) = (Voice::Listening, Voice::Thinking);
    assert_eq!(lamp.says(0, Voice::Resting), [of(1)(Voice::Resting)]);
    // The line, the thought and the answer are one turn.
    assert_eq!(lamp.says(100_000, listens), [of(2)(listens)]);
    assert_eq!(lamp.says(200_000, thinks), [of(2)(thinks)]);
    assert_eq!(
        lamp.says(300_000, Voice::Speaking),
        [of(2)(Voice::Speaking)]
    );
    // Somebody talks over it: the answer is dropped, and the lamp listens.
    let mut dropped = heard(300_000, 320_000, 0.5, Vec::new());
    dropped.ended = Some(PlayedEnd::Dropped);
    let gone = lamp.voice.played(320_000, &dropped);
    lamp.give(320_000, gone);
    lamp.voice.answers(340_000, &now(true));
    let over = lamp.says(340_000, listens);
    assert_eq!(over, [of(2)(listens), of(3)(listens)]);
    lamp.voice.answers(350_000, &now(false));
    // Something it says by itself, after it had rested, is a turn of its own.
    for (at, state, turn) in [
        (400_000, thinks, 3),
        (500_000, Voice::Resting, 3),
        (600_000, Voice::Speaking, 4),
    ] {
        assert_eq!(lamp.says(at, state), [(turn, state)]);
    }
}

fn now(silent: bool) -> VoiceNow {
    VoiceNow {
        answers: Some("l-1".into()),
        at_us: 1,
        owed: false,
        silent,
        heard: None,
    }
}

/// Somebody talks over an answer, and `pai-speak` lets them: its state is still that it speaks. The lamp listens
/// meanwhile, and goes on in the same turn when the line wasn't for it.
#[test]
fn an_answer_that_stands_still_shows_a_lamp_that_listens() {
    let mut lamp = Lamp::new(true);
    let (listens, speaks) = (Voice::Listening, Voice::Speaking);
    lamp.says(0, Voice::Resting);
    assert_eq!(lamp.says(100_000, listens), [(2, listens)]);
    assert_eq!(lamp.says(200_000, speaks), [(2, speaks)]);
    lamp.voice.answers(300_000, &now(true));
    let turns = lamp.voice.turns(300_000);
    let cut = turns.iter().filter(|input| {
        matches!(input, Input::Progress(said) if said.timing.event == VoiceEvent::Interrupted)
    });
    assert_eq!(cut.count(), 1);
    assert_eq!(
        states(&lamp.give(300_000, turns)),
        [(2, listens), (3, listens)]
    );
    // What is still in the speaker sounds to its end.
    let tail = lamp
        .voice
        .played(320_000, &heard(300_000, 320_000, 0.5, vec![0.5]));
    assert_eq!(states(&tail), [(3, speaks)]);
    lamp.give(320_000, tail);
    let after = lamp.voice.turns(360_000);
    assert_eq!(states(&after).last(), Some(&(4, listens)));
    lamp.give(360_000, after);
    lamp.voice.answers(500_000, &now(false));
    assert_eq!(lamp.says(500_000, speaks), [(4, speaks)]);
    // Nobody said for as long as that holds that it still stands still.
    lamp.voice.answers(600_000, &now(true));
    let until = 600_000 + VoiceNow::GOOD_FOR.as_micros() as u64;
    let mut at = 600_000;
    assert_eq!(lamp.says(at, speaks), [(4, listens), (5, listens)]);
    while at + 100_000 < until {
        at += 100_000;
        let still = lamp.says(at, speaks);
        assert!(still.iter().all(|turn| *turn == (5, listens)), "{at}");
    }
    assert_eq!(lamp.says(until, speaks), [(5, speaks)]);
}

/// An answer said to its end, and somebody speaks right after it: nobody interrupted the lamp.
#[test]
fn a_line_right_after_the_answer_interrupts_nothing() {
    let mut lamp = Lamp::new(true);
    lamp.says(0, Voice::Speaking);
    let listens = Voice::Listening;
    assert_eq!(lamp.says(100_000, listens), [(2, listens)]);
}

#[test]
fn with_the_old_voice_there_nothing_is_made_here() {
    let mut lamp = Lamp::new(true);
    let state = Voice::Speaking;
    lamp.voice.state(0, "voice", &VoiceState::of(state));
    assert!(lamp.voice.turns(0).is_empty());
    let played = heard(0, TICK, 0.5, vec![0.5]);
    assert!(lamp.voice.played(TICK, &played).is_empty());
    // Nor once `pai-speak` has been silent for as long as its word lasts.
    lamp.voice.state(0, SPEAKS, &VoiceState::of(state));
    assert!(!lamp.voice.turns(0).is_empty());
    let lasts = VoiceState::LASTS.as_micros() as u64;
    assert!(lamp.voice.turns(lasts).is_empty());
}

/// A line dropped with nobody talking, and another right after it: nothing of the first is left for the head to move
/// to, and every moment of the second is taken.
#[test]
fn a_dropped_line_leaves_nothing_and_the_next_is_heard_whole() {
    let mut lamp = Lamp::new(true);
    lamp.says(0, Voice::Thinking);
    let first = heard(0, TICK, 0.8, vec![0.8; IN_HAND as usize]);
    let inputs = lamp.voice.played(TICK, &first);
    lamp.give(TICK, inputs);
    assert!(lamp.engine.queued_playout_frames() > 0);

    let mut dropped = heard(TICK, 2 * TICK, 0.8, Vec::new());
    dropped.ended = Some(PlayedEnd::Dropped);
    let inputs = lamp.voice.played(2 * TICK, &dropped);
    lamp.give(2 * TICK, inputs);
    assert_eq!(lamp.engine.queued_playout_frames(), 0);

    let next = heard(3 * TICK, 4 * TICK, 0.2, vec![0.2; IN_HAND as usize]);
    let inputs = lamp.voice.played(4 * TICK, &next);
    // Each is taken: `give` refuses nothing.
    lamp.give(4 * TICK, inputs);
    assert_eq!(lamp.engine.queued_playout_frames(), IN_HAND as usize);
}
