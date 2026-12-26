//! The head without the old voice (`pai-voice`), through the engine with the product's settings: what `pai-speak`,
//! `pai-sound` and `pai-hear` say, made into turns.
use pai_expression::{
    Catalogue, Engine, Input, Output,
    new_voice::{NewVoice, SPEAKS},
};
use pai_msgs::{
    ClockStamp, HearingTurn, JointState, Light, PlayedEnd, Room, RoomState, SpeakerPlayed,
    TurnState, Voice, VoiceState,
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
        self.voice.state(at, SPEAKS, &VoiceState { state });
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

    fn line(&mut self, at: u64, line: &str, state: TurnState) -> Vec<Input> {
        let stamp = self.stamp(at);
        let value = HearingTurn {
            line: line.into(),
            state,
            since_us: at,
            request: None,
            words: None,
        };
        let inputs = self.voice.with(at, Input::Turn { stamp, value });
        self.give(at, inputs)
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
    lamp.parts(0, Voice::Resting);
    assert_eq!(states(&lamp.voice.turns(0)), [(1, Voice::Resting)]);
    let one = lamp.line(100_000, "one", TurnState::Speaking);
    assert_eq!(states(&one), [(2, Voice::Listening)]);
    let ended = lamp.line(200_000, "one", TurnState::Ended);
    assert!(matches!(ended[0], Input::Turn { .. }), "the end first");
    assert_eq!(states(&ended), [(2, Voice::Resting)]);
    // Its answer sounds in the same turn.
    lamp.parts(300_000, Voice::Speaking);
    let spoken = lamp.voice.turns(300_000);
    assert_eq!(states(&spoken), [(2, Voice::Speaking)]);
    lamp.give(300_000, spoken);
    // Somebody talks over it: it is dropped, `pai-speak` still says that it speaks, and the lamp listens.
    let mut dropped = heard(300_000, 320_000, 0.5, Vec::new());
    dropped.ended = Some(PlayedEnd::Dropped);
    let gone = lamp.voice.played(320_000, &dropped);
    lamp.give(320_000, gone);
    let over = lamp.line(340_000, "two", TurnState::Speaking);
    assert_eq!(
        states(&over),
        [(2, Voice::Listening), (3, Voice::Listening)]
    );
}

#[test]
fn with_the_old_voice_there_nothing_is_made_here() {
    let mut lamp = Lamp::new(true);
    let state = Voice::Speaking;
    lamp.voice.state(0, "voice", &VoiceState { state });
    assert!(lamp.voice.turns(0).is_empty());
    let played = heard(0, TICK, 0.5, vec![0.5]);
    assert!(lamp.voice.played(TICK, &played).is_empty());
    // Nor once `pai-speak` has been silent for as long as its word lasts.
    lamp.voice.state(0, SPEAKS, &VoiceState { state });
    assert!(!lamp.voice.turns(0).is_empty());
    let lasts = VoiceState::LASTS.as_micros() as u64;
    assert!(lamp.voice.turns(lasts).is_empty());
}
