//! How the lamp sleeps at night by the one sleep rule,
//! and what stirs and wakes it, with `PAI_REST_THROUGH_SOUNDS=on` and without
//! (#1672). No bus, lamp or wall-clock wait: one injected clock.
use pai_expression::{Catalogue, Engine as Expression, Input, Output};
use pai_msgs::{
    ClockStamp, ControlGesture, ControlIntent, ControlSource, Faces, Gesture, JointState, Light,
    NameHeard, PersonActivity, Room, RoomState, ScheduleDue, ScheduleNotice, Voice, VoiceEvent,
    VoiceProgress, VoiceTiming,
};

const CLOCK: &str = "night-sleep-boot";
const EXPRESSION: &str = "expression-night";
const TICK: u64 = 100_000;
const SECOND: u64 = 1_000_000;
const MINUTE: u64 = 60 * SECOND;
/// One look of the eyes with nobody there (docs/eyes.md).
const LOOK: u64 = 600_000;
const START: u64 = 1_000 * SECOND;
/// 22:30 local.
const START_MINUTE: u64 = 22 * 60 + 30;

/// Today's catalogue, as the product installs it.
fn catalogue() -> Catalogue {
    Catalogue::from_json(include_str!(
        "../../../../deploy/product/settings/expression.json"
    ))
    .unwrap()
}

/// When each route fell asleep, began to settle, began to wake, and
/// released a rest (the head rising with no wake clip).
#[derive(Default, Debug)]
struct Seen {
    asleep: Vec<u64>,
    falling: Vec<u64>,
    waking: Vec<u64>,
    releasing: Vec<u64>,
    /// When a stir at its name began (`PAI_REST_THROUGH_SOUNDS=on`).
    stirring: Vec<u64>,
    was_asleep: bool,
    was_falling: bool,
    was_waking: bool,
    was_releasing: bool,
    was_stirring: bool,
}

impl Seen {
    fn note(&mut self, now: u64, output: &Output) {
        let named = |name: &str| output.state.behaviours.iter().any(|it| it == name);
        let asleep = output.state.asleep == Some(true);
        let falling = named("falling asleep");
        let waking = named("waking");
        let releasing = named("releasing rest");
        let stirring = named("stirring");
        for (on, was, at) in [
            (stirring, self.was_stirring, &mut self.stirring),
            (asleep, self.was_asleep, &mut self.asleep),
            (falling, self.was_falling, &mut self.falling),
            (waking, self.was_waking, &mut self.waking),
            (releasing, self.was_releasing, &mut self.releasing),
        ] {
            if on && !was {
                at.push(now);
            }
        }
        self.was_asleep = asleep;
        self.was_falling = falling;
        self.was_waking = waking;
        self.was_releasing = releasing;
        self.was_stirring = stirring;
    }

    /// One settle, and since then no wake, no release and no settle again:
    /// the head never moved.
    fn still_down(&self) {
        assert!(self.was_asleep, "{self:?}");
        assert_eq!(self.asleep.len(), 1, "{self:?}");
        assert_eq!(self.falling.len(), 1, "settled again: {self:?}");
        assert!(self.waking.is_empty(), "{self:?}");
        assert!(self.releasing.is_empty(), "{self:?}");
    }
}

struct Night {
    now: u64,
    sequence: u64,
    voice: Voice,
    turn: u64,
    expression: Expression,
    seen: Seen,
}

impl Night {
    fn new() -> Self {
        let expression = Expression::new(catalogue(), true, CLOCK)
            .unwrap()
            .with_session_id(EXPRESSION)
            .unwrap()
            .with_rest_requests();
        let mut night = Self {
            now: START,
            sequence: 0,
            voice: Voice::Resting,
            turn: 1,
            expression,
            seen: Seen::default(),
        };
        let stamp = night.stamp();
        night.send(Input::Light {
            stamp,
            value: Light::new(true, "warm", 1).unwrap(),
        });
        night.parts();
        night
    }

    /// With `PAI_REST_THROUGH_SOUNDS=on` (#1672).
    fn through_sounds(mut self) -> Self {
        self.expression = self.expression.with_rest_through_sounds();
        self
    }

    fn stamp(&mut self) -> ClockStamp {
        self.sequence += 1;
        ClockStamp {
            clock_id: CLOCK.into(),
            at_us: self.now,
            sequence: self.sequence,
        }
    }

    fn send(&mut self, input: Input) {
        self.expression.ingest(self.now, input).unwrap();
    }

    fn say_voice(&mut self) {
        let timing = VoiceTiming {
            stamp: self.stamp(),
            session_id: "voice-one".into(),
            turn: self.turn,
            request: self.turn * 10 + 1,
            state: self.voice,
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
    }

    /// The voice, fresh joints and a quiet room, as said every 100 ms.
    fn parts(&mut self) {
        self.say_voice();
        let stamp = self.stamp();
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
        let stamp = self.stamp();
        self.send(Input::Room {
            stamp,
            value: RoomState {
                state: Room::Quiet,
                another_voice: None,
            },
        });
    }

    fn set_voice(&mut self, state: Voice) {
        self.voice = state;
        self.turn += 1;
        self.say_voice();
    }

    fn step(&mut self) {
        self.now += TICK;
        let since = self.now - START;
        self.parts();
        if since.is_multiple_of(LOOK) {
            let stamp = self.stamp();
            self.send(Input::Faces {
                stamp,
                value: Faces { faces: Vec::new() },
            });
        }
        let expression = self.expression.tick(self.now);
        self.seen.note(self.now, &expression);
    }

    /// Run until local `hour:minute` (past midnight counts on).
    fn until(&mut self, hour: u64, minute: u64) {
        let mut at = hour * 60 + minute;
        if at < START_MINUTE {
            at += 1_440;
        }
        let until = START + (at - START_MINUTE) * MINUTE;
        while self.now < until {
            self.step();
        }
    }

    fn run(&mut self, micros: u64) {
        let until = self.now + micros;
        while self.now < until {
            self.step();
        }
    }

    fn touch(&mut self) {
        let stamp = self.stamp();
        let value = ControlGesture {
            stamp: stamp.clone(),
            session_id: "controls-one".into(),
            source: ControlSource::Base,
            name: "base".into(),
            gesture: Gesture::Tap,
            intent: ControlIntent::Stop,
            duration_us: 120_000,
            released_us: self.now - 10_000,
            enabled: true,
        };
        self.send(Input::Touch { stamp, value });
    }

    fn due(&mut self, id: u64) {
        let stamp = self.stamp();
        let value = ScheduleDue {
            told: Vec::new(),
            stamp: stamp.clone(),
            store_id: "0123456789abcdef0123456789abcdef".into(),
            revision: id,
            enabled: true,
            ready: true,
            pending: 1,
            waiting_for_clock: 0,
            skill: None,
            yours: Vec::new(),
            missed_skill: false,
            oldest: Some(ScheduleNotice {
                words: None,
                rang: false,
                id,
                delivery: 1,
                due_unix_ms: 1_760_000_000_000,
                late_by_ms: None,
                late: false,
                wake: false,
            }),
        };
        self.send(Input::Due { stamp, value });
    }

    /// Its name, heard with the person's speech (`name_requires_speech`).
    fn name(&mut self) {
        self.set_voice(Voice::Listening);
        let mut stamp = self.stamp();
        let activity = PersonActivity {
            stamp: stamp.clone(),
            session_id: "voice-one".into(),
            turn: self.turn,
            request: self.turn * 10 + 1,
            speaking: true,
        };
        self.send(Input::Activity(activity));
        self.run(4 * TICK);
        stamp = self.stamp();
        self.send(Input::Name {
            stamp,
            value: NameHeard {
                hearing: 0,
                score: 0.97,
                ago_ms: 400,
                rising: false,
                greeted: None,
            },
        });
    }
}

fn clock(now: u64) -> String {
    let minute = (START_MINUTE + (now - START) / MINUTE) % 1_440;
    let second = (now - START) % MINUTE;
    format!(
        "{:02}:{:02}:{:04.1}",
        minute / 60,
        minute % 60,
        second as f64 / 1e6
    )
}

/// Asleep by the one sleep rule, at 23:10 (#1672's wakes, night row of
/// 28 to 29 Oct on lamp-06c1).
fn asleep_at_ten_past(through: bool) -> Night {
    let mut night = Night::new();
    if through {
        night = night.through_sounds();
    }
    night.expression.set_rule_asleep(Some(true));
    night.until(23, 10);
    assert_eq!(night.seen.asleep.len(), 1, "{:?}", night.seen);
    night
}

/// A line heard as the voice hears it at night: listening while it lasts,
/// thinking while its words are written down at its end, then resting with
/// no answer. What it wrote down is not Expression's to read, so a sound of no
/// words and a line not said to the lamp are the same to it.
fn line_with_no_answer(night: &mut Night) {
    night.set_voice(Voice::Listening);
    night.run(2 * SECOND);
    night.set_voice(Voice::Thinking);
    night.run(SECOND);
    night.set_voice(Voice::Resting);
}

/// (a) A sound heard as no words, its line ending in thinking (00:43:38 and
/// 01:51:37 on lamp-06c1), or one not said to the lamp, its answer held back
/// (03:35:52): with the switch it sleeps on, the head
/// never lifting. Without it, it wakes, as before.
#[test]
fn with_the_switch_a_sound_of_no_words_ending_in_thinking_does_not_wake_the_lamp() {
    let mut night = asleep_at_ten_past(true);
    line_with_no_answer(&mut night);
    night.until(23, 20);
    night.seen.still_down();

    let mut night = asleep_at_ten_past(false);
    line_with_no_answer(&mut night);
    night.until(23, 20);
    assert_eq!(night.seen.waking.len(), 1, "{:?}", night.seen);
}

/// (b) The lamp's own answer wakes it, as it begins to speak.
#[test]
fn with_the_switch_its_own_answer_wakes_it() {
    let mut night = asleep_at_ten_past(true);
    night.set_voice(Voice::Listening);
    night.run(2 * SECOND);
    night.set_voice(Voice::Thinking);
    night.run(SECOND);
    night.seen.still_down();
    let speaks = night.now;
    night.set_voice(Voice::Speaking);
    night.run(2 * SECOND);
    night.set_voice(Voice::Resting);
    night.run(5 * SECOND);
    let waking = &night.seen.waking;
    assert_eq!(waking.len(), 1, "{:?}", night.seen);
    assert!(
        (speaks..=speaks + 2 * TICK).contains(&waking[0]),
        "woke at {}",
        clock(waking[0])
    );
}

/// (c) The first builder on #4285 (03:5x): "stir at the name, wake on the
/// answer". Its name, counted (heard with the person's speech), stirs it
/// within half a second and does not wake it; with no answer it settles
/// back and the sleep is unbroken. Its answer within the 5 s wakes it.
/// Without the switch, the name wakes it, as before.
#[test]
fn with_the_switch_its_name_stirs_it_and_only_the_answer_wakes_it() {
    let mut night = asleep_at_ten_past(true);
    night.name();
    let named = night.now;
    night.run(2 * SECOND);
    night.set_voice(Voice::Thinking);
    night.run(SECOND);
    night.set_voice(Voice::Resting);
    night.until(23, 20);
    {
        let seen = &night.seen;
        assert_eq!(seen.stirring.len(), 1, "{seen:?}");
        assert!(
            seen.stirring[0] - named <= 5 * TICK,
            "stirred at +{} us",
            seen.stirring[0] - named
        );
        assert!(!seen.was_stirring, "still stirred: {seen:?}");
        seen.still_down();
    }

    let mut night = asleep_at_ten_past(true);
    night.name();
    night.run(2 * SECOND);
    let speaks = night.now;
    night.set_voice(Voice::Speaking);
    night.run(2 * SECOND);
    night.set_voice(Voice::Resting);
    night.run(5 * SECOND);
    assert_eq!(night.seen.stirring.len(), 1, "{:?}", night.seen);
    let waking = &night.seen.waking;
    assert_eq!(waking.len(), 1, "{:?}", night.seen);
    assert!((speaks..=speaks + 2 * TICK).contains(&waking[0]));

    let mut night = asleep_at_ten_past(false);
    night.name();
    night.run(2 * SECOND);
    night.set_voice(Voice::Resting);
    night.run(5 * SECOND);
    assert!(night.seen.stirring.is_empty(), "{:?}", night.seen);
    assert_eq!(night.seen.waking.len(), 1, "{:?}", night.seen);
}

/// (d) A tap wakes it, and a reminder newly due, as before.
#[test]
fn with_the_switch_a_tap_or_a_reminder_wakes_it() {
    let mut night = asleep_at_ten_past(true);
    night.touch();
    night.run(5 * SECOND);
    assert_eq!(night.seen.waking.len(), 1, "{:?}", night.seen);

    let mut night = asleep_at_ten_past(true);
    night.due(7);
    night.run(5 * SECOND);
    assert_eq!(night.seen.waking.len(), 1, "{:?}", night.seen);
}
