//! A glance at a sudden sound (`ears/sudden`): head only, asked of `pai-act`
//! once, its move read from the startle skill's own file (#2822).
use pai_expression::{Behaviour, Catalogue, Engine, Input, Keyframe, Output, Trigger, startle};
use pai_msgs::{
    ActFrom, ActRequest, BodyOffsets, ClockStamp, Drawn, JointState, Light, Room, RoomState,
    SuddenSound, Voice, VoiceEvent, VoiceProgress, VoiceTiming,
};

const CLOCK: &str = "sudden-test-boot";
const GLANCE: &str = "glance at a sound";

fn pose(head_pitch: f64, head_roll: f64) -> BodyOffsets {
    BodyOffsets {
        head_pitch,
        head_roll,
        ..BodyOffsets::ZERO
    }
}

/// The startle as Expression reads it: from its skill's own file (#2822).
fn glance() -> Behaviour {
    startle::parse(include_str!("../../../../../skills/startle/skill.toml")).unwrap()
}

/// The glance the catalogues carried before #2822, frame for frame.
fn catalogues_glance_before() -> Behaviour {
    let frame = |at_us, offsets| Keyframe {
        at_us,
        offsets,
        brightness: 0.0,
    };
    Behaviour {
        name: GLANCE.into(),
        trigger: Trigger::Sudden,
        weight: 1.0,
        delay_us: 0,
        cooldown_us: 30_000_000,
        stroke_us: 200_000,
        repeat: false,
        hold: false,
        quiet_only: false,
        stop_when_concentrating: true,
        states: vec![Voice::Resting, Voice::Listening, Voice::Thinking],
        continue_in: vec![],
        keyframes: vec![
            frame(0, BodyOffsets::ZERO),
            frame(250_000, pose(-0.07, 0.0)),
            frame(800_000, pose(-0.07, 0.03)),
            frame(1_600_000, BodyOffsets::ZERO),
        ],
    }
}

fn catalogue(with_glance: bool) -> Catalogue {
    catalogue_from(include_str!("../../rest-behaviours.json"), with_glance)
}

fn catalogue_from(text: &str, with_glance: bool) -> Catalogue {
    let mut value = Catalogue::from_json(text).unwrap();
    // This is an injected zero lag for planner tests, not a motor measurement.
    value.timing.body_lag_us = Some(0);
    if with_glance {
        value.behaviours.push(glance());
    }
    value.check().unwrap();
    value
}

struct Lamp {
    engine: Engine,
    sequence: u64,
    state: Voice,
    /// The body says where its joints are.
    joints: bool,
}

impl Lamp {
    fn new(with_glance: bool, state: Voice) -> Self {
        Self::with(catalogue(with_glance), state)
    }

    fn with(catalogue: Catalogue, state: Voice) -> Self {
        let mut lamp = Self {
            engine: Engine::new(catalogue, true, CLOCK).unwrap(),
            sequence: 0,
            joints: true,
            state,
        };
        let stamp = lamp.stamp(0);
        lamp.send(Input::Light {
            stamp,
            value: Light::new(true, "blue", 2).unwrap(),
        });
        lamp.step(0);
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

    fn send(&mut self, input: Input) {
        let at = input.stamp().at_us;
        self.engine.ingest(at, input).unwrap();
    }

    /// The voice's state, fresh joints and a quiet room, then a tick.
    fn step(&mut self, at: u64) -> Output {
        let timing = VoiceTiming {
            stamp: self.stamp(at),
            session_id: "voice-one".into(),
            turn: 1,
            request: 11,
            state: self.state,
            accepting_input: true,
            event: VoiceEvent::State,
            first_audio_us: None,
        };
        self.send(Input::Progress(VoiceProgress {
            timing,
            audio_generation: 1,
            held: false,
            ring: pai_msgs::RingTurn::default(),
        }));
        if self.joints {
            let stamp = self.stamp(at);
            self.send(Input::Joints {
                stamp,
                value: JointState {
                    name: ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"]
                        .map(str::to_owned)
                        .to_vec(),
                    position: vec![0.0; 5],
                    commanded: vec![],
                    velocity: vec![],
                    effort: vec![],
                },
            });
        }
        let stamp = self.stamp(at);
        self.send(Input::Room {
            stamp,
            value: RoomState {
                state: Room::Quiet,
                another_voice: None,
            },
        });
        self.engine.tick(at)
    }

    fn sound(&mut self, at: u64, short: bool) {
        let stamp = self.stamp(at);
        self.send(Input::Sudden {
            stamp,
            value: SuddenSound {
                peak_db: -18.0,
                floor_db: -52.0,
                loud_ms: if short { 60 } else { 300 },
                short,
                ago_ms: 300,
            },
        });
    }

    /// Ticks every 100 ms from `from` to `to`: what it asks of `pai-act`. The offsets never show it.
    fn watch(&mut self, from: u64, to: u64) -> Vec<ActRequest> {
        let mut asked = Vec::new();
        for at in (from..=to).step_by(100_000) {
            let out = self.step(at);
            assert!(!out.state.behaviours.iter().any(|name| name == GLANCE));
            // Listening and thinking have a posture of their own.
            let lifted = out.body.unwrap().offsets.head_pitch.abs();
            assert!(self.state != Voice::Resting || lifted < 1e-9, "{lifted}");
            let glance = self.engine.take_glance();
            asked.extend(glance.map(|(heard, clip, head)| {
                assert!(head, "it is free");
                startle::ask(clip, heard, at)
            }));
        }
        asked
    }
}

#[test]
fn a_short_sudden_sound_asks_for_one_glance_whole_and_named() {
    let mut lamp = Lamp::new(true, Voice::Resting);
    lamp.step(1_000_000);
    lamp.sound(1_000_000, true);
    let asked = lamp.watch(1_000_000, 3_400_000);
    let [ask] = &asked[..] else {
        panic!("{asked:?}");
    };
    ask.check().unwrap();
    assert_eq!(ask.id, "glance-1000000");
    assert_eq!(ask.from, ActFrom::Expression);
    assert_eq!(ask.action.what, startle::ASKED_AS);
    // `pai-body` refuses a drawn move under a name of its own.
    assert!(!pai_msgs::BodyMoveRequest::NAMED.contains(&startle::ASKED_AS));
    let Some(Drawn::Move(drawn)) = &ask.drawn else {
        panic!("{ask:?}");
    };
    // As the skill draws it: 0.07 rad up, 0.03 to the side, back where it was at 1.6 s.
    let farthest = |joint: usize| drawn.frames.iter().map(|frame| frame[joint].abs()).max();
    assert_eq!([0, 1, 2, 3, 4].map(farthest), [46, 20, 0, 0, 0].map(Some));
    assert!(drawn.frames.iter().all(|frame| frame[0] <= 0), "only up");
    assert_eq!((drawn.frames[0], drawn.frames[32]), ([0; 5], [0; 5]));
    assert_eq!((drawn.frames.len(), drawn.step_ms), (33, 50));
    assert!(drawn.as_it_is, "a knock never stands a folded lamp up");
}

#[test]
fn a_second_sound_inside_the_cooldown_gets_nothing_and_one_after_it_a_glance() {
    let mut lamp = Lamp::new(true, Voice::Listening);
    lamp.sound(500_000, true);
    assert_eq!(lamp.watch(500_000, 2_200_000).len(), 1);
    lamp.sound(4_000_000, true);
    assert!(lamp.watch(4_000_000, 5_800_000).is_empty());
    lamp.sound(31_000_000, true);
    assert_eq!(lamp.watch(31_000_000, 32_800_000).len(), 1);
}

#[test]
fn a_sound_that_went_on_gets_no_glance() {
    let mut lamp = Lamp::new(true, Voice::Resting);
    lamp.sound(500_000, false);
    assert!(lamp.watch(500_000, 2_200_000).is_empty());
}

#[test]
fn a_sound_while_the_lamp_thinks_gets_a_glance_as_a_person_would() {
    let mut lamp = Lamp::new(true, Voice::Listening);
    lamp.step(100_000);
    lamp.state = Voice::Thinking;
    lamp.step(200_000);
    lamp.sound(300_000, true);
    assert_eq!(lamp.watch(300_000, 1_900_000).len(), 1);
}

/// The ring starts where the head can't: a body that says nothing, as one that is off.
#[test]
fn with_no_body_it_still_starts_at_a_sound_once() {
    let mut lamp = Lamp::new(true, Voice::Resting);
    lamp.joints = false;
    lamp.step(1_000_000);
    lamp.sound(1_000_000, true);
    let starts: Vec<bool> = (1..=24)
        .filter_map(|step| {
            lamp.step(1_000_000 + step * 100_000);
            lamp.engine.take_glance().map(|(_, _, head)| head)
        })
        .collect();
    assert_eq!(starts, [false]);
}

#[test]
fn without_the_skills_startle_nothing_glances() {
    let mut with = Lamp::new(false, Voice::Resting);
    with.sound(500_000, true);
    assert!(with.watch(500_000, 2_200_000).is_empty());
}

#[test]
fn a_glance_that_moves_the_body_or_lasts_or_repeats_is_refused() {
    let mut moving = catalogue(false);
    let mut clip = glance();
    clip.keyframes[1].offsets.base_yaw = 0.05;
    moving.behaviours.push(clip);
    assert!(moving.check().is_err());
    let mut speaking = catalogue(false);
    let mut clip = glance();
    clip.states = vec![Voice::Speaking];
    speaking.behaviours.push(clip);
    assert!(speaking.check().is_err());
    let mut eager = catalogue(false);
    let mut clip = glance();
    clip.cooldown_us = 1_000_000;
    eager.behaviours.push(clip);
    assert!(eager.check().is_err());
}

#[test]
fn the_startle_skills_file_is_the_glance_the_catalogues_had() {
    assert_eq!(glance(), catalogues_glance_before());
}

#[test]
fn the_product_asks_for_the_skills_glance() {
    let product = include_str!("../../../../deploy/product/settings/expression.json");
    let mut lamp = Lamp::with(catalogue_from(product, true), Voice::Resting);
    lamp.step(1_000_000);
    lamp.sound(1_000_000, true);
    let glances = (1..=24).filter(|step| {
        lamp.step(1_000_000 + step * 100_000);
        lamp.engine.take_glance().is_some()
    });
    assert_eq!(glances.count(), 1);
}

/// No fallback: a catalogue file's own sudden clip (one written before
/// #2822 and kept on a lamp) is named and dropped, never played.
#[test]
fn a_catalogues_own_sudden_clip_is_never_played() {
    let mut written: serde_json::Value =
        serde_json::from_str(include_str!("../../rest-behaviours.json")).unwrap();
    let behaviours = written["behaviours"].as_array_mut().unwrap();
    let at = behaviours.len();
    behaviours.push(serde_json::to_value(catalogues_glance_before()).unwrap());
    let (read, unread) = Catalogue::from_json_naming(&written.to_string()).unwrap();
    assert!(
        read.behaviours
            .iter()
            .all(|clip| clip.trigger != Trigger::Sudden)
    );
    assert_eq!(
        unread,
        [format!("behaviours[{at}] (the startle is its skill's)")]
    );
    let mut lamp = Lamp::with(catalogue_from(&written.to_string(), false), Voice::Resting);
    lamp.sound(500_000, true);
    assert!(lamp.watch(500_000, 2_200_000).is_empty());
    // Old catalogues with a retired remark also load without adding a clip.
    written["behaviours"][at]["trigger"] = "remarked".into();
    let (legacy, unread) = Catalogue::from_json_naming(&written.to_string()).unwrap();
    assert_eq!(legacy.behaviours.len(), at);
    assert_eq!(unread.len(), 1);
    // And none of the lamp's catalogues carries one any more.
    for text in [
        include_str!("../../../../deploy/product/settings/expression.json"),
        include_str!("../../../../deploy/lamp-4ace/expression-rest-lamp-4ace.json"),
        include_str!("../../../../deploy/lamp-4ace/expression-alive-lamp-4ace.json"),
        include_str!("../../../../deploy/lamp-4ace/expression-alive-name-speech-lamp-4ace.json"),
        include_str!("../../alive-behaviours.json"),
    ] {
        assert!(Catalogue::from_json_naming(text).unwrap().1.is_empty());
    }
}

/// A skill file without `[startle]`, or with a startle that moves the
/// body, is no startle.
#[test]
fn a_skill_file_without_a_bounded_startle_is_refused() {
    let file = include_str!("../../../../../skills/startle/skill.toml");
    let cut = file.find("[startle]").unwrap();
    assert!(startle::parse(&file[..cut]).is_err());
    assert!(startle::parse(&file.replacen("shoulder = 0.0", "shoulder = 0.1", 2)).is_err());
    assert!(
        startle::parse(&file.replace("cooldown_us = 30000000", "cooldown_us = 1000000")).is_err()
    );
}

#[test]
fn held_by_the_gate_a_sound_gets_no_glance_then_or_after_the_hold_ends() {
    // `gate/hold`'s `own` (the lamp asleep, Brain v3): a glance at a sound
    // is the lamp's own act, so none begins; the sound is let go, and the
    // hold ending does not bring a late glance.
    let mut lamp = Lamp::new(true, Voice::Resting);
    lamp.step(1_000_000);
    lamp.engine.set_own_held(true);
    lamp.sound(1_000_000, true);
    assert!(lamp.watch(1_000_000, 2_400_000).is_empty());
    lamp.engine.set_own_held(false);
    assert!(lamp.watch(2_500_000, 3_500_000).is_empty());
    // A sound after the hold ends gets its glance, as before.
    lamp.sound(6_000_000, true);
    assert_eq!(lamp.watch(6_000_000, 7_400_000).len(), 1);
}

/// A hold on the lamp's own light alone (`gate/hold` `light`) holds no
/// move: a glance at a sound is a move, so it begins; one on its own moves
/// (`move`) holds it (`GateHold::holds`, #11791's whole read, point 1).
#[test]
fn a_light_hold_lets_a_glance_begin_and_a_move_hold_does_not() {
    for (moves, light, glances) in [(false, true, true), (true, false, false)] {
        let mut lamp = Lamp::new(true, Voice::Resting);
        lamp.step(1_000_000);
        lamp.engine.set_own_held_by(moves, light);
        lamp.sound(1_000_000, true);
        let asked = lamp.watch(1_000_000, 2_400_000);
        assert_eq!(!asked.is_empty(), glances, "moves {moves} light {light}");
    }
}
