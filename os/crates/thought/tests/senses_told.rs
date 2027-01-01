//! Every field of a sense is told to a model, or stands here with why not (#12964). A sense's word goes
//! through three hands before a model reads it: `pai-world` takes the field in, says it on `world/state`,
//! and `pai-mind` and `pai-thought` put it in words. One left out on the way was noticed by nobody: that it
//! waits for a hand, on 26 December, by an hour on its back. So the whole way is played here: two moments of
//! the whole lamp, one field of one message swapped, and what both models read compared.
//!
//! A message is written out whole, with no default: a new field doesn't compile until it has both values,
//! and is red until both models are told it, or it has its reason in [`UNTOLD`], or stands in [`NOT_YET`] with who
//! tells it next. One that only one of them is told stands in a list of its own with why. One told at last is red
//! until it leaves its list.
//!
//! What it doesn't show: every value of a field. It counts as told when two of them read differently.
use pai_bus::{Header, Kind, Message};
use pai_msgs::*;
use pai_world::{
    World,
    read::{BODY, Clock, Counts, Input, feed},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const NOW_US: u64 = 10_000_000_000;
const UNIX_MS: u64 = 1_900_000_000_000;
/// Every sense speaks once a second for so long, so that what builds up is there: music, a rising count.
/// What comes once comes in the last of them.
const SECONDS: u64 = 12;
/// The last time they spoke: just before the moment is told, as the shortest word lasts a third of a second.
const SAID_US: u64 = NOW_US - 50_000;

struct Sense {
    input: Input,
    /// The two moments' messages.
    said: [Value; 2],
    /// Whether a message is one its readers take.
    fits: fn(&Value) -> Result<(), String>,
    /// Its fields that fit only together, swapped as one.
    together: &'static [&'static str],
    /// An event: said as it comes, and not each second.
    once: bool,
}

impl Sense {
    fn once(self) -> Self {
        Self { once: true, ..self }
    }

    fn together(self, together: &'static [&'static str]) -> Self {
        Self { together, ..self }
    }

    /// The message of `moment` with each of its fields as the other moment has it.
    fn swapped(&self, moment: usize) -> Vec<(String, Value)> {
        let [own, other] = [&self.said[moment], &self.said[1 - moment]];
        let mut all = swaps(own, other, "", own, &mut Vec::new());
        all.retain(|(field, _)| {
            !self
                .together
                .contains(&field.split(['.', '[']).next().unwrap())
        });
        if !self.together.is_empty() {
            let mut swapped = own.clone();
            for field in self.together {
                swapped[*field] = other.get(*field).cloned().unwrap_or_default();
            }
            without_null(&mut swapped);
            all.push((self.together.join("+"), swapped));
        }
        all
    }
}

fn sense<T: Serialize + DeserializeOwned>(
    input: Input,
    said: [T; 2],
    fits: fn(&Value) -> Result<(), String>,
) -> Sense {
    let said = said.map(|one| serde_json::to_value(one).unwrap());
    for one in &said {
        fits(one).unwrap_or_else(|why| panic!("{input:?}: {why}: {one}"));
    }
    Sense {
        input,
        said,
        fits,
        together: &[],
        once: false,
    }
}

/// Whether it can be read as `T`, and `T` finds nothing wrong with it.
macro_rules! checked {
    ($type:ty) => {
        |one| {
            let one: $type = serde_json::from_value(one.clone()).map_err(|why| why.to_string())?;
            one.check().map_err(|why| why.0)
        }
    };
}
macro_rules! read {
    ($type:ty) => {
        |one| {
            let read = serde_json::from_value::<$type>(one.clone());
            read.map(drop).map_err(|why| why.to_string())
        }
    };
}

fn message(input: Input, body: &Value, at_us: u64, seq: u64) -> Message {
    let (topic, type_name) = input.topic_and_type();
    let source = match input {
        Input::Hand | Input::Motors => BODY,
        _ => "test",
    };
    Message {
        header: Header {
            topic: topic.into(),
            kind: Kind::Event,
            enc: pai_bus::JSON.into(),
            type_name: type_name.map(Into::into),
            source: source.into(),
            boot: "0123456789abcdef".into(),
            seq,
            at_us,
            at_unix_ms: unix_ms(at_us),
            expires_ms: None,
            clock: None,
        },
        payload: serde_json::to_vec(body).unwrap(),
        gap: 0,
        publisher_restarted: false,
        expired: false,
    }
}

fn unix_ms(at_us: u64) -> u64 {
    UNIX_MS - (NOW_US - at_us) / 1_000
}

/// What the talk and the thinking read at the end of it when the senses `speak` at `moment`, with the
/// field `swapped` of one of them as at the other moment.
fn told(moment: usize, speak: &[usize], swapped: Option<(usize, &str)>) -> [String; 2] {
    let mut world = World::new();
    let mut counts = Counts::default();
    let place = |input| Input::ALL.iter().position(|one| *one == input);
    for second in 0..SECONDS {
        let at_us = SAID_US - (SECONDS - 1 - second) * 1_000_000;
        let clock = Clock {
            now_us: at_us,
            now_unix_ms: unix_ms(at_us),
        };
        // The owner's yes to seen activity, and a lamp that is quiet: without them the world rightly takes
        // nothing of the desk, and no sound that may be its own.
        let yes = json!({"allowed": true});
        let consents = json!({"face_expressions": yes, "room_sounds": yes, "seen_activity": yes});
        for (input, body) in [
            (Input::Consent, consents),
            (Input::VoiceState, json!({"state": "resting"})),
        ] {
            feed(
                &mut world,
                input,
                &message(input, &body, at_us, second + 1),
                clock,
                &mut counts,
            );
        }
        let senses = senses(at_us, second);
        let mut speak = speak.to_vec();
        // As the program reads them.
        speak.sort_by_key(|n| place(senses[*n].input));
        for n in speak {
            let sense = &senses[n];
            if sense.once && second + 1 < SECONDS {
                continue;
            }
            let swapped = match swapped {
                Some((which, field)) if which == n => {
                    let mut swapped = sense.swapped(moment).into_iter();
                    swapped
                        .find(|(name, _)| name == field)
                        .map(|(_, body)| body)
                }
                _ => None,
            };
            let body = swapped.unwrap_or_else(|| sense.said[moment].clone());
            feed(
                &mut world,
                sense.input,
                &message(sense.input, &body, at_us, second + 1),
                clock,
                &mut counts,
            );
        }
    }
    assert_eq!((counts.unreadable, counts.refused, counts.late), (0, 0, 0));
    let events: Vec<String> = (world.take_events().iter())
        .map(|event| format!("{:?} {:?}", event.kind, event.r#ref))
        .collect();
    let mut view = world.view(NOW_US, false);
    view.state.at_ms = NOW_US / 1_000;
    let state: Value = serde_json::from_slice(&pai_world::wire(view).unwrap()).unwrap();
    let talk = pai_mind::prompt(&ActLibrary::default(), Some(&state), None, &[]);
    let lately = pai_mind::lately::note(
        &[],
        &pai_mind::lately::Told {
            world: Some(&state),
            private_room: true,
            now_us: NOW_US,
            ..Default::default()
        },
    );
    let view = pai_thought::stream::view(Some(&state), Some(true));
    let thinking = [
        view.picture,
        view.now.words(NOW_US),
        format!("{:?} {:?}", view.talk, view.owes),
        pai_thought::who::told(&state, None, |_| None).join("\n"),
        events.join("\n"),
    ];
    [talk + &lately, thinking.join("\n")]
}

/// Each place where `a` and `b` differ, as `a.b[].c`, with `whole` having `b`'s there.
fn swaps(
    a: &Value,
    b: &Value,
    at: &str,
    whole: &Value,
    path: &mut Vec<Step>,
) -> Vec<(String, Value)> {
    match (a, b) {
        (Value::Object(one), Value::Object(other)) => {
            let mut keys: Vec<&String> = one.keys().chain(other.keys()).collect();
            keys.sort();
            keys.dedup();
            keys.iter()
                .flat_map(|key| {
                    let null = Value::Null;
                    let (one, other) = (
                        one.get(*key).unwrap_or(&null),
                        other.get(*key).unwrap_or(&null),
                    );
                    let at = if at.is_empty() {
                        (*key).clone()
                    } else {
                        format!("{at}.{key}")
                    };
                    path.push(Step::Key((*key).clone()));
                    let found = swaps(one, other, &at, whole, path);
                    path.pop();
                    found
                })
                .collect()
        }
        (Value::Array(one), Value::Array(other))
            if one.len() == other.len() && one.first().is_some_and(Value::is_object) =>
        {
            let each = one.iter().zip(other).enumerate();
            each.flat_map(|(n, (one, other))| {
                path.push(Step::At(n));
                let found = swaps(one, other, &format!("{at}[]"), whole, path);
                path.pop();
                found
            })
            .collect()
        }
        _ if a == b => Vec::new(),
        _ => {
            let mut swapped = whole.clone();
            let mut place = &mut swapped;
            for step in path.iter() {
                place = match step {
                    Step::Key(key) => &mut place[key.as_str()],
                    Step::At(n) => &mut place[*n],
                };
            }
            *place = b.clone();
            // What isn't said is left out, as its writer leaves it out.
            if b.is_null() {
                without_null(&mut swapped);
            }
            vec![(at.to_owned(), swapped)]
        }
    }
}

enum Step {
    Key(String),
    At(usize),
}

fn without_null(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            fields.retain(|_, value| !value.is_null());
            fields.values_mut().for_each(without_null);
        }
        Value::Array(all) => all.iter_mut().for_each(without_null),
        _ => {}
    }
}

/// Every field of `value`, by its name in [`swaps`].
fn names(value: &Value, at: &str, all: &mut Vec<String>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                let at = if at.is_empty() {
                    key.clone()
                } else {
                    format!("{at}.{key}")
                };
                names(value, &at, all);
            }
        }
        Value::Array(each) if each.first().is_some_and(Value::is_object) => {
            for value in each {
                names(value, &format!("{at}[]"), all);
            }
        }
        _ => all.push(at.to_owned()),
    }
}

/// Each field of each sense, and whether a model is told it. None for one no swap ever changed.
fn fields() -> BTreeMap<String, Option<[bool; 2]>> {
    let senses = senses(SAID_US, SECONDS - 1);
    let mut all = BTreeMap::new();
    for (n, sense) in senses.iter().enumerate() {
        let topic = sense.input.topic_and_type().0;
        // Beside all the lamp's other senses, and by itself.
        let mut beside = vec![n];
        for (other, one) in senses.iter().enumerate() {
            if beside.iter().all(|with| senses[*with].input != one.input) {
                beside.push(other);
            }
        }
        for moment in [0, 1] {
            let mut fields = Vec::new();
            names(&sense.said[moment], "", &mut fields);
            let single = |field: &String| {
                !(sense
                    .together
                    .contains(&field.split(['.', '[']).next().unwrap()))
            };
            for field in fields.into_iter().filter(single) {
                all.entry(format!("{topic} {field}")).or_insert(None);
            }
            for speak in [&beside[..], &[n]] {
                let as_it_was = told(moment, speak, None);
                for (field, swapped) in sense.swapped(moment) {
                    let seen = all.entry(format!("{topic} {field}")).or_insert(None);
                    if *seen != Some([true; 2]) && (sense.fits)(&swapped).is_ok() {
                        let now = told(moment, speak, Some((n, &field)));
                        let [talk, thinking] = seen.unwrap_or_default();
                        *seen = Some([
                            talk || as_it_was[0] != now[0],
                            thinking || as_it_was[1] != now[1],
                        ]);
                    }
                }
            }
        }
    }
    // One that fits only with others is told or untold with them.
    let with_others = |field: &str| {
        senses.iter().any(|one| {
            let topic = one.input.topic_and_type().0;
            let field = field
                .strip_prefix(topic)
                .and_then(|field| field.strip_prefix(' '));
            let root = field.and_then(|field| field.split(['.', '[']).next());
            root.is_some_and(|root| one.together.contains(&root))
        })
    };
    all.retain(|field, told| told.is_some() || !with_others(field));
    all
}

#[test]
fn every_field_of_a_sense_is_told_or_says_why_not() {
    fn listed(
        lists: &'static [(&'static str, &'static [&'static str])],
    ) -> BTreeMap<&'static str, &'static str> {
        let each = lists.iter();
        each.flat_map(|(why, fields)| fields.iter().map(move |field| (*field, *why)))
            .collect()
    }
    let mut wrong = Vec::new();
    let mut untold = listed(UNTOLD);
    untold.extend(listed(NOT_YET));
    let mut one = [listed(THE_TALK_ALONE), listed(THE_THINKING_ALONE)];
    for (field, told) in fields() {
        let untold = untold.remove(field.as_str()).is_some();
        let alone = one
            .each_mut()
            .map(|one| one.remove(field.as_str()).is_some());
        let right = match told {
            Some([talk, thinking]) if talk == thinking => untold != talk && alone == [false, false],
            Some(told) => !untold && alone == told,
            // Always the same, for the reason given.
            None => untold,
        };
        if !right {
            let told = match told {
                None => "was never swapped: give it two values that fit",
                Some([true, true]) => "is told to both now, so its reason goes",
                Some([false, false]) => "is told to no model, and no reason is given",
                Some([true, false]) => "is told to the talk alone, and nobody says why",
                Some([false, true]) => "is told to the thinking alone, and nobody says why",
            };
            wrong.push(format!("{field} {told}"));
        }
    }
    for field in untold.keys().chain(one.iter().flat_map(BTreeMap::keys)) {
        wrong.push(format!("{field}: there is no such field"));
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// Whether what `pai-world` reads there is a sense, or why it is none. A new topic of its doesn't compile
/// until it stands here, and a sense is red until it is played above.
fn is_a_sense(input: Input) -> Result<(), &'static str> {
    match input {
        Input::Faces
        | Input::Bodies
        | Input::Familiar
        | Input::Presence
        | Input::NameHeard
        | Input::Press
        | Input::Hands
        | Input::StopHeard
        | Input::Desk
        | Input::StoodUp
        | Input::Pat
        | Input::Senses
        | Input::Sound
        | Input::Gesture
        | Input::Posture
        | Input::Touch
        | Input::TouchEnded
        | Input::Air
        | Input::HearingTurn
        | Input::HearingLine
        | Input::Health
        | Input::DoingNow
        | Input::Doing
        | Input::DoingMore
        | Input::HowTheySit
        | Input::Hand
        | Input::Motors
        | Input::HandRaised
        | Input::Sudden
        | Input::EyesLight => Ok(()),
        Input::Controls => {
            Err("the switches as they stand: a press is told as it is made, the slide by the gate")
        }
        Input::Camera => Err("gate/senses, read a second time"),
        Input::HearingHeard => Err("that sound comes in at all: what is heard has its own topics"),
        Input::VoiceState
        | Input::Line
        | Input::Played
        | Input::Answers
        | Input::Mind
        | Input::Talk
        | Input::Decision => Err("what it says and thinks itself"),
        // Told by the look that found it, to the thinking itself.
        Input::ForgetMark => Err("that something was forgotten, and never what"),
        Input::Found | Input::LookedAt => Err("what its own looks found, and where"),
        Input::Missed => Err("what others said on their own topics while it was gone"),
        // For the programs, as they were said (contract 0.590): none of it is of the room.
        Input::Volume
        | Input::Skills
        | Input::Online
        | Input::Paused
        | Input::ActNow
        | Input::TasksHold
        | Input::Lease
        | Input::MaySay
        | Input::Care
        | Input::Saying
        | Input::Word
        | Input::HeadSent
        | Input::Joints => Err("how the lamp itself stands, for its programs"),
        Input::Character | Input::Energy | Input::Language | Input::Place | Input::Voice => {
            Err("who the lamp is (contract 0.593)")
        }
        Input::BodyNow | Input::Turns | Input::Progress | Input::GateHold | Input::Stop => {
            Err("what it does, or is held from")
        }
        Input::OwnLight
        | Input::LightShow
        | Input::LightSign
        | Input::LightDrawn
        | Input::LightState => Err("its own light"),
        Input::Mood | Input::Focus => Err("what it feels, and whom it attends to"),
        Input::Tasks | Input::Work | Input::SignIn | Input::Due | Input::Next => {
            Err("what it was asked for")
        }
        Input::Mute
        | Input::Consent
        | Input::Forgot
        | Input::ForgotOne
        | Input::Verdict
        | Input::CallOpen => Err("what may be taken in, and what is to be let go"),
        Input::Zone | Input::Meeting | Input::Account | Input::UpdateStatus => {
            Err("what set-up and the app say")
        }
    }
}

#[test]
fn every_sense_is_played() {
    let senses = senses(SAID_US, SECONDS - 1);
    for input in Input::ALL {
        let played = senses.iter().any(|sense| sense.input == input);
        assert_eq!(played, is_a_sense(input).is_ok(), "{input:?}");
    }
}

fn stamp(sequence: u64, at_us: u64) -> ClockStamp {
    ClockStamp {
        clock_id: format!("clock-{sequence}"),
        at_us,
        sequence,
    }
}

/// A line somebody just said to the lamp.
fn line(at_us: u64, id: &str, words: Option<&str>) -> HearingLine {
    HearingLine {
        line: id.into(),
        r#final: true,
        called: Called {
            open: true,
            why: Some(CalledWhy::Name),
        },
        who: None,
        face: None,
        seen_by: None,
        not_by: Vec::new(),
        faced: false,
        start_us: at_us - 1_000_000,
        words: words.map(Into::into),
        until_us: None,
        name_in_line: None,
        words_before_name: false,
        since_name: false,
        another_voice: false,
        sound: None,
        voices: Vec::new(),
        person_sure: None,
        opened: None,
        care: false,
        harm: false,
        cut_answer: false,
        words_unknown: false,
        again: None,
        language: None,
        other_reading: None,
        first_words: None,
    }
}

fn pressed(
    at_us: u64,
    n: u64,
    source: ControlSource,
    gesture: Gesture,
    intent: ControlIntent,
    duration_us: u64,
) -> ControlGesture {
    ControlGesture {
        stamp: stamp(n, at_us - n),
        session_id: format!("s{n}"),
        source,
        name: format!("button{n}"),
        gesture,
        intent,
        duration_us,
        released_us: at_us - 10 * n,
        enabled: n == 1,
    }
}

/// A hand that rests on the lamp now.
fn held(at_us: u64, n: u64, source: TouchSource) -> TouchState {
    let strip = source == TouchSource::Strip;
    TouchState {
        stamp: stamp(n, at_us - n),
        session_id: format!("s{n}"),
        enabled: n == 1,
        sources: vec![TouchSourceState {
            source,
            name: format!("place{n}"),
            reader_session_id: Some(format!("r{n}")),
            ready: true,
            fault: None,
            observed_us: Some(at_us - 10 * n),
            armed: true,
            active: Some(true),
            contact_id: Some(n),
            began_us: Some(at_us - 2_000_000 * n),
            held_us: Some(1_000_000 * n),
            active_mask: Some(n as u16),
            active_names: (!strip).then(|| "pad1".into()).into_iter().collect(),
            position: strip.then_some(0.2 * n as f32),
            toward_pad: strip.then_some(n as u8),
            distance: if strip { 0.3 * n as f32 } else { 0.0 },
            speed: if strip { 0.4 * n as f32 } else { 0.0 },
        }],
        latest: Vec::new(),
        event_sequence: n,
        rejected_inputs: n,
    }
}

/// A hand on the lamp, let go of at none of its moments.
fn touched(
    at_us: u64,
    n: u64,
    source: TouchSource,
    gesture: TouchGesture,
    intent: TouchIntent,
) -> TouchEvent {
    TouchEvent {
        stamp: stamp(n, at_us - n),
        session_id: format!("s{n}"),
        reader_session_id: format!("r{n}"),
        enabled: n == 1,
        source,
        name: format!("place{n}"),
        contact_id: n,
        gesture,
        when_speaking: intent,
        when_quiet: intent,
        when_asleep: None,
        began_us: at_us - 1_500_000 - n,
        observed_us: at_us - 100_000 * n,
        released_us: None,
        active_mask: n as u16,
        active_names: Vec::new(),
        position: Some(0.2 * n as f32),
        toward_pad: Some(n as u8),
        distance: 0.3 * n as f32,
        speed: 0.4 * n as f32,
    }
}

/// The end of a hand on the lamp.
fn let_go(at_us: u64, n: u64, source: TouchSource, gesture: TouchGesture) -> TouchEnded {
    TouchEnded {
        stamp: stamp(n, at_us - n),
        session_id: format!("s{n}"),
        reader_session_id: format!("r{n}"),
        enabled: n == 1,
        source,
        name: format!("place{n}"),
        contact_id: n,
        gesture,
        began_us: at_us - 9_000_000 * n,
        ended_us: at_us - 3_000_000 * n,
        lost: n == 2,
    }
}

/// The lamp's senses at two moments that have nothing in common, as they speak at `at_us`, `second` after
/// they began to.
#[rustfmt::skip]
fn senses(at_us: u64, second: u64) -> Vec<Sense> {
    let second = second as u32;
    let ago = |ms: u64| at_us - ms * 1_000;
    vec![
        sense(Input::Faces, [
            Faces { faces: vec![Face {
                id: "7".into(), xmin: 0.1, ymin: 0.2, xmax: 0.3, ymax: 0.5, confidence: 0.9, yaw: Some(2.0),
                facing: Some(true), pitch: Some(1.0), looking: Some(true),
                speaking: Some(Speaking { state: SpeakingState::Yes, score: 0.9, from: Some(SpeakingFrom::Mesh), lips: Some(LipsRead { fit: 5.0, end_us: ago(100) }) }),
                follows: Some("3".into()),
            }] },
            Faces { faces: vec![Face {
                id: "8".into(), xmin: 0.6, ymin: 0.4, xmax: 0.9, ymax: 0.9, confidence: 0.7, yaw: Some(60.0),
                facing: Some(false), pitch: Some(30.0), looking: Some(false),
                speaking: Some(Speaking { state: SpeakingState::No, score: 0.1, from: Some(SpeakingFrom::Corners), lips: Some(LipsRead { fit: -2.0, end_us: ago(300) }) }),
                follows: None,
            }] },
        ], checked!(Faces)),
        sense(Input::Bodies, [
            Bodies { stamp: 1.0, model: "a".into(), bodies: vec![Body { score: 0.9, keypoints: vec![Keypoint { x: 0.2, y: 0.3, score: 0.9 }; 17] }] },
            Bodies { stamp: 2.0, model: "b".into(), bodies: vec![Body { score: 0.6, keypoints: vec![Keypoint { x: 0.8, y: 0.6, score: 0.5 }; 17] }] },
        ], checked!(Bodies)),
        sense(Input::Familiar, [
            HumanFamiliar { level: Some(FamiliarLevel::Close) },
            HumanFamiliar { level: Some(FamiliarLevel::New) },
        ], checked!(HumanFamiliar)),
        sense(Input::Presence, [
            RoomPresence { someone: true, someone_now: Some(true), nobody_s: 0, seen_empty: false, by: Some(SeenBy::Face) },
            RoomPresence { someone: false, someone_now: Some(false), nobody_s: 90, seen_empty: true, by: None },
        ], checked!(RoomPresence)),
        sense(Input::Presence, [
            RoomPresence { someone: true, someone_now: Some(true), nobody_s: 0, seen_empty: false, by: Some(SeenBy::Face) },
            RoomPresence { someone: false, someone_now: Some(false), nobody_s: 90, seen_empty: true, by: None },
        ], checked!(RoomPresence)).together(&["someone", "someone_now", "nobody_s", "seen_empty", "by"]),
        sense(Input::NameHeard, [
            NameHeard { hearing: 4, score: 0.9, ago_ms: 100, rising: true, greeted: None },
            NameHeard { hearing: 5, score: 0.6, ago_ms: 300, rising: false, greeted: None },
        ], checked!(NameHeard)).once(),
        sense(Input::Press, [
            pressed(at_us, 1, ControlSource::Button, Gesture::Tap, ControlIntent::Stop, 100_000),
            pressed(at_us, 2, ControlSource::Base, Gesture::Tap, ControlIntent::Stop, 200_000),
        ], checked!(ControlGesture)).once(),
        sense(Input::Press, [
            pressed(at_us, 1, ControlSource::Button, Gesture::Tap, ControlIntent::Stop, 100_000),
            pressed(at_us, 2, ControlSource::Button, Gesture::LongPress, ControlIntent::SoftwareMute, 2_500_000),
        ], checked!(ControlGesture)).together(&["gesture", "intent", "duration_us"]).once(),
        sense(Input::Hands, [
            held(at_us, 1, TouchSource::Strip),
            held(at_us, 2, TouchSource::Strip),
        ], checked!(TouchState)),
        sense(Input::Hands, [
            held(at_us, 1, TouchSource::Strip),
            held(at_us, 1, TouchSource::Head),
        ], checked!(TouchState)).together(&["sources"]),
        sense(Input::HearingTurn, [
            HearingTurn { line: "l-1".into(), state: TurnState::Speaking, since_us: ago(2_000), request: Some(1), words: None, began_after: false, },
            HearingTurn { line: "l-2".into(), state: TurnState::Pausing, since_us: ago(9_000), request: Some(2), words: None, began_after: false, },
        ], checked!(HearingTurn)),
        sense(Input::HearingTurn, [
            HearingTurn { line: "l-1".into(), state: TurnState::Ended, since_us: ago(2_000), request: None, words: Some(true), began_after: false, },
            HearingTurn { line: "l-1".into(), state: TurnState::Ended, since_us: ago(2_000), request: None, words: Some(false), began_after: false, },
        ], checked!(HearingTurn)),
        // Heard whole.
        sense(Input::HearingLine, [
            HearingLine { face: Some("7".into()), faced: true, opened: Some(OpenedBy::Person), sound: Some(HeardSound { as_answered: None, for_ms: 900, over_room_db: Some(12), heard_by: Some(HeardBy::Nova), early: true, voice: Some(1), finished: None, named: false, sure: None }),
                person_sure: Some(90), who: Some(0), ..line(at_us, "l-1", Some("is my tea ready")) },
            HearingLine { face: Some("8".into()), faced: false, opened: Some(OpenedBy::Touch), sound: Some(HeardSound { as_answered: None, for_ms: 2_900, over_room_db: Some(3), heard_by: Some(HeardBy::Parakeet), early: false, voice: Some(2), finished: None, named: false, sure: None }),
                person_sure: Some(20), who: Some(1), start_us: ago(5_000), called: Called { open: false, why: None }, ..line(at_us, "l-2", Some("what a day")) },
        ], checked!(HearingLine)).together(&["called"]).once(),
        // Words of need, and a second reading.
        sense(Input::HearingLine, [
            HearingLine { care: true, harm: true, again: Some(ReadAgain::Better), ..line(at_us, "l-1", Some("is my tea ready")) },
            HearingLine { care: true, harm: false, again: Some(ReadAgain::Coming), ..line(at_us, "l-1", Some("is my tea ready")) },
        ], checked!(HearingLine)).once(),
        sense(Input::HearingLine, [
            HearingLine { care: true, ..line(at_us, "l-1", Some("is my tea ready")) },
            HearingLine { care: false, ..line(at_us, "l-1", Some("is my tea ready")) },
        ], checked!(HearingLine)).once(),
        // With no words that could be read.
        sense(Input::HearingLine, [
            HearingLine { cut_answer: true, words_unknown: false, ..line(at_us, "l-1", None) },
            HearingLine { cut_answer: false, words_unknown: true, ..line(at_us, "l-1", None) },
        ], checked!(HearingLine)).once(),
        // The name is said while somebody speaks already.
        sense(Input::HearingLine, [
            HearingLine { r#final: false, until_us: Some(ago(300)), since_name: true, another_voice: true, ..line(at_us, "l-1", Some("is my tea")) },
            HearingLine { r#final: false, until_us: Some(ago(300)), since_name: true, another_voice: false, ..line(at_us, "l-1", Some("is my tea")) },
        ], checked!(HearingLine)).once(),
        sense(Input::HearingLine, [
            HearingLine { r#final: false, until_us: Some(ago(300)), since_name: true, ..line(at_us, "l-1", Some("is my tea")) },
            HearingLine { r#final: false, until_us: Some(ago(300)), since_name: false, ..line(at_us, "l-1", Some("is my tea")) },
        ], checked!(HearingLine)).once(),
        // At a pause.
        sense(Input::HearingLine, [
            HearingLine { r#final: false, until_us: Some(ago(300)), ..line(at_us, "l-1", Some("is my tea")) },
            HearingLine { r#final: false, until_us: Some(ago(100)), ..line(at_us, "l-1", Some("is my tea")) },
        ], checked!(HearingLine)).once(),
        // How it sounded as they stopped.
        sense(Input::HearingLine, [
            HearingLine { r#final: false, until_us: Some(ago(300)), sound: Some(HeardSound { as_answered: None, for_ms: 900, over_room_db: None, heard_by: None, early: false, voice: None, finished: Some(12), named: false, sure: None }), ..line(at_us, "l-1", Some("is my tea")) },
            HearingLine { r#final: false, until_us: Some(ago(300)), sound: Some(HeardSound { as_answered: None, for_ms: 900, over_room_db: None, heard_by: None, early: false, voice: None, finished: Some(96), named: false, sure: None }), ..line(at_us, "l-1", Some("is my tea")) },
        ], checked!(HearingLine)).once(),
        // The name read by itself.
        sense(Input::HearingLine, [
            HearingLine { sound: Some(HeardSound { as_answered: None, for_ms: 900, over_room_db: None, heard_by: None, early: false, voice: None, finished: None, named: true, sure: None }), ..line(at_us, "l-1", Some("is my tea ready")) },
            HearingLine { sound: Some(HeardSound { as_answered: None, for_ms: 900, over_room_db: None, heard_by: None, early: false, voice: None, finished: None, named: false, sure: None }), ..line(at_us, "l-1", Some("is my tea ready")) },
        ], checked!(HearingLine)).once(),
        sense(Input::HearingLine, [
            HearingLine { r#final: false, ..line(at_us, "l-1", Some("is my tea")) },
            line(at_us, "l-1", Some("is my tea")),
        ], checked!(HearingLine)).once(),
        sense(Input::Pat, [
            HeadPet { stamp: stamp(1, at_us), session_id: "s1".into(), reader_session_id: "r1".into(), enabled: true,
                contact_id: 1, began_us: ago(3_000), petted_us: ago(2_000), observed_us: ago(100), swaps: 6,
                swaps_per_second: 2.0, resting: false, ended: false },
            HeadPet { stamp: stamp(2, at_us - 1), session_id: "s2".into(), reader_session_id: "r2".into(), enabled: false,
                contact_id: 2, began_us: ago(3_500), petted_us: ago(2_500), observed_us: ago(200), swaps: 9,
                swaps_per_second: 3.0, resting: true, ended: true },
        ], checked!(HeadPet)),
        sense(Input::Pat, [
            HeadPet { stamp: stamp(1, at_us), session_id: "s1".into(), reader_session_id: "r1".into(), enabled: true,
                contact_id: 1, began_us: ago(3_000), petted_us: ago(2_000), observed_us: ago(100), swaps: 6,
                swaps_per_second: 2.0, resting: false, ended: false },
            HeadPet { stamp: stamp(1, at_us), session_id: "s1".into(), reader_session_id: "r1".into(), enabled: true,
                contact_id: 1, began_us: ago(3_000), petted_us: ago(2_000), observed_us: ago(100), swaps: 6,
                swaps_per_second: 2.0, resting: true, ended: true },
        ], checked!(HeadPet)),
        sense(Input::StopHeard, [
            StopHeard { score: 0.9, ago_ms: 200, word_us: ago(200), word: Some(StopWord::Stop), over: StopOver { words: true, r#move: false } },
            StopHeard { score: 0.7, ago_ms: 400, word_us: ago(400), word: Some(StopWord::Pause), over: StopOver { words: false, r#move: true } },
        ], checked!(StopHeard)).once(),
        sense(Input::Desk, [
            RoomActivity { state: Activity::LeaningIn, for_s: 600, sitting_s: 1_200, baseline: true, yawns: 1, left_by: None },
            RoomActivity { state: Activity::AtDesk, for_s: 60, sitting_s: 3_000, baseline: false, yawns: 2, left_by: None },
        ], checked!(RoomActivity)),
        // They sat there, and in the last seconds nobody does.
        sense(Input::Desk, [(60, Side::Left), (900, Side::Right)].map(|(for_s, side)| match u64::from(second) + 3 < SECONDS {
            true => RoomActivity { state: Activity::AtDesk, for_s: 900, sitting_s: 900, baseline: true, yawns: 0, left_by: None },
            false => RoomActivity { state: Activity::Away, for_s, sitting_s: 0, baseline: false, yawns: 0, left_by: Some(side) },
        }), checked!(RoomActivity)),
        sense(Input::StoodUp, [
            StoodUp { sitting_s: 4_000, side: Some(Side::Left) },
            StoodUp { sitting_s: 900, side: Some(Side::Right) },
        ], read!(StoodUp)).once(),
        sense(Input::Sound, [
            SoundClasses::Scored { model_id: "m1".into(),
                window: SoundWindow { start_us: ago(1_000), end_us: ago(40), completed_us: ago(10), capture_epoch: 1 },
                scores: SoundScores { speech: 0.0, music: 0.95, laughter: 0.95, door: 0.9, footsteps: 0.9 },
                own_voice: OwnVoiceEvidence::Clear, styles: vec![MusicStyle::Jazz],
                kinds: vec![SoundKind { name: "Cough".into(), score: 0.9 }] },
            SoundClasses::Scored { model_id: "m2".into(),
                window: SoundWindow { start_us: ago(1_100), end_us: ago(60), completed_us: ago(20), capture_epoch: 2 },
                scores: SoundScores { speech: 0.95, music: 0.0, laughter: 0.0, door: 0.0, footsteps: 0.0 },
                own_voice: OwnVoiceEvidence::Present, styles: vec![MusicStyle::Rock],
                kinds: vec![SoundKind { name: "Doorbell".into(), score: 0.6 }] },
        ], checked!(SoundClasses)),
        sense(Input::Sound, [
            SoundClasses::Unavailable { reason: SoundUnavailable::Privacy },
            SoundClasses::Scored { model_id: "m1".into(),
                window: SoundWindow { start_us: ago(1_000), end_us: ago(40), completed_us: ago(10), capture_epoch: 1 },
                scores: SoundScores { speech: 0.0, music: 0.95, laughter: 0.95, door: 0.0, footsteps: 0.0 },
                own_voice: OwnVoiceEvidence::Clear, styles: vec![MusicStyle::Jazz], kinds: vec![] },
        ], checked!(SoundClasses)).together(&["status", "reason", "model_id", "window", "scores", "own_voice", "styles", "kinds"]),
        sense(Input::Gesture, [
            BodyGesture { name: "nod".into(), state: GestureState::Began, source: Some("a1".into()), why: None, by: None, mark: Some("m1".into()) },
            BodyGesture { name: "shake".into(), state: GestureState::Dropped, source: Some("a2".into()), why: Some("cut".into()), by: Some("a3".into()), mark: None },
        ], read!(BodyGesture)).once(),
        sense(Input::Posture, [
            BodyPosture { stand: Stand::Standing, share: 80, aim: Aim { yaw_rad: 0.5, pitch_rad: 0.2 }, moving: true, at_us,
                since_us: ago(60_000), asked: Some(AskedStand { share: 80, at_unix_ms: unix_ms(at_us) - 60_000 }), by_hand: false, waits_for_hand: false },
            BodyPosture { stand: Stand::Folded, share: 5, aim: Aim { yaw_rad: -0.5, pitch_rad: -0.2 }, moving: false, at_us: at_us - 1,
                since_us: ago(600_000), asked: Some(AskedStand { share: 5, at_unix_ms: unix_ms(at_us) - 90_000 }), by_hand: true, waits_for_hand: true },
        ], checked!(BodyPosture)),
        sense(Input::Touch, [
            touched(at_us, 1, TouchSource::Strip, TouchGesture::Stroke, TouchIntent::Stroke),
            touched(at_us, 2, TouchSource::Strip, TouchGesture::Slide, TouchIntent::Slide),
        ], checked!(TouchEvent)).together(&["gesture", "when_speaking", "when_quiet"]).once(),
        sense(Input::Touch, [
            TouchEvent { active_names: vec!["pad1".into()], position: None, toward_pad: None, distance: 0.0, speed: 0.0, active_mask: 1,
                ..touched(at_us, 1, TouchSource::Head, TouchGesture::Stroke, TouchIntent::Stroke) },
            TouchEvent { active_mask: 1, ..touched(at_us, 2, TouchSource::Strip, TouchGesture::Stroke, TouchIntent::Stroke) },
        ], checked!(TouchEvent)).together(&["source", "active_names", "position", "toward_pad", "distance", "speed"]).once(),
        sense(Input::Touch, [
            TouchEvent { active_names: vec![], active_mask: 0, released_us: Some(ago(100)), began_us: ago(300), observed_us: ago(100), when_asleep: Some(TouchIntent::Wake),
                position: None, toward_pad: None, distance: 0.0, speed: 0.0, ..touched(at_us, 1, TouchSource::Head, TouchGesture::Tap, TouchIntent::Attend) },
            TouchEvent { active_names: vec!["pad1".into()], active_mask: 1, position: None, toward_pad: None, distance: 0.0, speed: 0.0,
                ..touched(at_us, 2, TouchSource::Head, TouchGesture::Stroke, TouchIntent::Stroke) },
        ], checked!(TouchEvent)).together(&["gesture", "when_speaking", "when_quiet", "when_asleep", "released_us", "began_us", "observed_us", "active_mask", "active_names"]).once(),
        sense(Input::TouchEnded, [
            let_go(at_us, 1, TouchSource::Head, TouchGesture::Stroke),
            let_go(at_us, 2, TouchSource::Head, TouchGesture::Hold),
        ], checked!(TouchEnded)).once(),
        sense(Input::TouchEnded, [
            let_go(at_us, 1, TouchSource::Strip, TouchGesture::Stroke),
            TouchEnded { enabled: true, ..let_go(at_us, 2, TouchSource::Head, TouchGesture::Stroke) },
        ], checked!(TouchEnded)).once(),
        sense(Input::Air, [
            AirState { pm1_0: Some(1.0), pm2_5: Some(2.0), pm4_0: Some(3.0), pm10: Some(4.0), humidity: Some(40.0), temperature: Some(21.0), co2_ppm: Some(500), feel: AirFeel::Fresh, dust: Some(AirDust::NotElevated), pm2_5_times_dust_mark: AirDust::times_mark(Some(2.0)) },
            AirState { pm1_0: Some(30.0), pm2_5: Some(60.0), pm4_0: Some(80.0), pm10: Some(90.0), humidity: Some(70.0), temperature: Some(29.0), co2_ppm: Some(2_600), feel: AirFeel::VeryStuffy, dust: Some(AirDust::Dusty), pm2_5_times_dust_mark: AirDust::times_mark(Some(60.0)) },
        ], checked!(AirState)).together(&["co2_ppm", "feel", "pm2_5", "dust", "pm2_5_times_dust_mark"]),
        // Within one band.
        sense(Input::Air, [
            AirState { pm1_0: None, pm2_5: Some(2.0), pm4_0: None, pm10: None, humidity: None, temperature: None, co2_ppm: Some(500), feel: AirFeel::Fresh, dust: Some(AirDust::NotElevated), pm2_5_times_dust_mark: AirDust::times_mark(Some(2.0)) },
            AirState { pm1_0: None, pm2_5: Some(9.0), pm4_0: None, pm10: None, humidity: None, temperature: None, co2_ppm: Some(500), feel: AirFeel::Fresh, dust: Some(AirDust::NotElevated), pm2_5_times_dust_mark: AirDust::times_mark(Some(9.0)) },
        ], checked!(AirState)).together(&["pm2_5", "pm2_5_times_dust_mark"]),
        sense(Input::Air, [
            AirState { pm1_0: None, pm2_5: None, pm4_0: None, pm10: None, humidity: None, temperature: None, co2_ppm: Some(500), feel: AirFeel::Fresh, dust: None, pm2_5_times_dust_mark: AirDust::times_mark(None) },
            AirState { pm1_0: None, pm2_5: None, pm4_0: None, pm10: None, humidity: None, temperature: None, co2_ppm: Some(700), feel: AirFeel::Fresh, dust: None, pm2_5_times_dust_mark: AirDust::times_mark(None) },
        ], checked!(AirState)),
        sense(Input::DoingNow, [
            HumanDoingNow { doing: DoingNow::Working, confidence: 0.9 },
            HumanDoingNow { doing: DoingNow::OnACall, confidence: 0.6 },
        ], checked!(HumanDoingNow)),
        sense(Input::Doing, [
            HumanDoing { drank_s_ago: 600, ate_s_ago: 1_200, break_s_ago: 1_000, last: Doing::Drinking, confidence: 0.9, seen: Some(DoingsSeen { looked_s: 1_200, watched_s: Some(168), drank: true, ate: true, broke: true }) },
            HumanDoing { drank_s_ago: 60, ate_s_ago: 100, break_s_ago: 300, last: Doing::Eating, confidence: 0.6, seen: Some(DoingsSeen { looked_s: 900, watched_s: Some(84), drank: false, ate: false, broke: false }) },
        ], checked!(HumanDoing)),
        sense(Input::DoingMore, [
            HumanDoingMore { tired_s_ago: 100, tired_seen: 1, drank_seen: 1, ate_seen: 1, desk_work_s_ago: 5, desk_work: DeskWork::Computer, desk_s: 300, celebrate_seen: 1 + second / 6, yawn_seen: 1, yawn_s_ago: 100, stretch_seen: 1, stretch_s_ago: 200 },
            HumanDoingMore { tired_s_ago: 400, tired_seen: 0, drank_seen: 3, ate_seen: 2, desk_work_s_ago: 50, desk_work: DeskWork::Reading, desk_s: 900, celebrate_seen: 0, yawn_seen: 0, yawn_s_ago: 400, stretch_seen: 0, stretch_s_ago: 500 },
        ], read!(HumanDoingMore)),
        sense(Input::HowTheySit, [
            HumanPosture { window_s: 300, bad_share: 0.8, region: PostureRegion::Neck },
            HumanPosture { window_s: 200, bad_share: 0.1, region: PostureRegion::Trunk },
        ], checked!(HumanPosture)),
        sense(Input::Hand, [
            Hand { pushed: true, since_us: 5_000_000, wanted: false },
            Hand { pushed: false, since_us: 0, wanted: true },
        ], read!(Hand)),
        sense(Input::Motors, [
            BodyMotors { motors: vec![Motor { name: "shoulder".into(), temperature_c: 40, load: 0.2 }], folds_at_c: 60 },
            BodyMotors { motors: vec![Motor { name: "elbow".into(), temperature_c: 55, load: 0.9 }], folds_at_c: 65 },
        ], checked!(BodyMotors)),
        sense(Input::HandRaised, [
            HumanGesture { kind: HumanGestureKind::RaisedHand, x: 0.2, y: 0.3, size: 0.1, confidence: 0.9, from: HumanGestureFrom::Hand },
            HumanGesture { kind: HumanGestureKind::ThumbsUp, x: 0.7, y: 0.6, size: 0.3, confidence: 0.6, from: HumanGestureFrom::Body },
        ], checked!(HumanGesture)).once(),
        sense(Input::Sudden, [
            SuddenSound { peak_db: -5.0, floor_db: -50.0, loud_ms: 100, short: true, ago_ms: 100 },
            SuddenSound { peak_db: -15.0, floor_db: -40.0, loud_ms: 900, short: false, ago_ms: 300 },
        ], checked!(SuddenSound)).once(),
        sense(Input::EyesLight, [
            EyesLight { luma: 0.05, dark: Some(true) },
            EyesLight { luma: 0.6, dark: Some(false) },
        ], read!(EyesLight)),
        sense(Input::Health, [
            Health { level: Level::Warn, message: "one part".into(), quiet_ms: 3_000, missing: vec![],
                items: vec![HealthItem { name: "body".into(), level: Level::Warn, message: "it is warm".into(), age_ms: 100 }] },
            Health { level: Level::Error, message: "one part".into(), quiet_ms: 3_000, missing: vec![],
                items: vec![HealthItem { name: "body".into(), level: Level::Error, message: "it is warm".into(), age_ms: 100 }] },
        ], checked!(Health)).together(&["level", "items"]),
        sense(Input::Health, [
            Health { level: Level::Warn, message: "one part".into(), quiet_ms: 3_000, missing: vec!["air".into()],
                items: vec![HealthItem { name: "body".into(), level: Level::Warn, message: "it is warm".into(), age_ms: 100 }] },
            Health { level: Level::Error, message: "two parts".into(), quiet_ms: 4_000, missing: vec!["ears".into()],
                items: vec![HealthItem { name: "eyes".into(), level: Level::Error, message: "no camera".into(), age_ms: 9_000 }] },
        ], checked!(Health)),
        sense(Input::Health, [
            Health { level: Level::Error, message: "two parts".into(), quiet_ms: 3_000, missing: vec![],
                items: vec![HealthItem { name: "eyes".into(), level: Level::Error, message: "no camera".into(), age_ms: 100 },
                    HealthItem { name: "body".into(), level: Level::Warn, message: "it is warm".into(), age_ms: 100 }] },
            Health { level: Level::Error, message: "two parts".into(), quiet_ms: 3_000, missing: vec![],
                items: vec![HealthItem { name: "eyes".into(), level: Level::Error, message: "no camera".into(), age_ms: 100 },
                    HealthItem { name: "body".into(), level: Level::Error, message: "it is warm".into(), age_ms: 100 }] },
        ], checked!(Health)),
        sense(Input::Senses, [
            GateSenses { open: true, why: None, name: false, },
            GateSenses { open: false, why: Some("slide".into()), name: false, },
        ], checked!(GateSenses)).together(&["open", "why"]),
    ]
}

/// What no model is told, and need not be, each with why.
#[rustfmt::skip]
const UNTOLD: &[(&str, &[&str])] = &[
    ("contract 0.390: for whoever waits until somebody has gone, a light, and for no model", &["room/presence seen_empty"]),
    ("contract 0.265: the thinking reads the better words from hearing/line itself, beside this view", &["hearing/line again"]),
    ("whose message it is and when it was made: its readers match and order by it", &[
        "body/gesture source", "body/posture at_us", "controls/pet contact_id", "controls/pet observed_us",
        "controls/pet reader_session_id", "controls/pet session_id", "controls/pet stamp.at_us",
        "controls/pet stamp.clock_id", "controls/pet stamp.sequence", 
        "controls/touch observed_us", "controls/touch reader_session_id", 
        "controls/touch_ended contact_id", "controls/touch_ended name", "controls/touch_ended reader_session_id",
        "controls/touch_ended session_id", "controls/touch_ended stamp.at_us", "controls/touch_ended stamp.clock_id",
        "controls/touch_ended stamp.sequence",
        "controls/touch stamp.at_us", "controls/touch stamp.clock_id", "controls/touch stamp.sequence",
        "ears/classes model_id", "ears/classes window.capture_epoch", "ears/classes window.completed_us",
        "ears/classes window.end_us", "ears/classes window.start_us", "humans/bodies/tracked model",
        "humans/bodies/tracked stamp", "humans/faces/tracked faces[].follows", "name/heard hearing",
        "robot/health quiet_ms", "stop/heard word_us",
    ]),
    ("how sure a sense is, or what it measured: its word, made from this, is what is told", &[
        "ears/sudden ago_ms", "ears/sudden floor_db", "ears/sudden loud_ms", "ears/sudden peak_db", "eyes/light luma",
        "humans/bodies/tracked bodies[].keypoints[].score", "humans/bodies/tracked bodies[].score",
        "humans/doing confidence", "humans/doing_now confidence", "humans/faces/tracked faces[].confidence",
        "humans/faces/tracked faces[].facing", "humans/faces/tracked faces[].pitch",
        "humans/faces/tracked faces[].speaking.from", "humans/faces/tracked faces[].speaking.lips.end_us",
        "humans/faces/tracked faces[].speaking.lips.fit", "humans/faces/tracked faces[].speaking.score",
        "humans/faces/tracked faces[].yaw", "humans/gestures confidence", "humans/gestures from",
        "name/heard ago_ms", "name/heard rising", "name/heard score", "room/activity baseline",
        "room/presence by", "room/presence nobody_s", "room/presence someone_now", "stop/heard ago_ms",
        "stop/heard score",
    ]),
    ("where in the picture: the head and the eyes go by it, and nobody is told a side while they are in view", &[
        "humans/bodies/tracked bodies[].keypoints[].x", "humans/bodies/tracked bodies[].keypoints[].y",
        "humans/faces/tracked faces[].xmax", "humans/faces/tracked faces[].xmin", "humans/gestures size",
        "humans/gestures x", "humans/gestures y",
    ]),
    ("how its own act goes: the act's end says it, to whoever asked for it", &[
        "body/gesture by", "body/gesture mark", "body/gesture why", "body/posture aim.pitch_rad",
        "body/posture aim.yaw_rad", "body/posture asked.at_unix_ms", "body/posture moving",
    ]),
    ("the motors: that one is too warm is told by the body's own word on robot/health", &[
        "body/motors folds_at_c", "body/motors motors[].load", "body/motors motors[].name",
        "body/motors motors[].temperature_c",
    ]),
    ("told already in other words: the hand from when it came, and that one is wanted by body/posture, a stop by its act's end, the health part by part", &[
        "body/hand since_us", "body/hand wanted", "robot/health message", "stop/heard over.move", "stop/heard over.words",
        "stop/heard word",
    ]),
    ("of the air, one word for the dust and the numbers for the rest are told: the other sizes of dust say no more", &[
        "air/state pm10", "air/state pm1_0", "air/state pm4_0",
    ]),
    ("whose message, and when, of the switches, the pads and the turn", &[
        "controls/gesture name", "controls/gesture released_us", "controls/gesture session_id",
        "controls/gesture source", "controls/gesture stamp.at_us", "controls/gesture stamp.clock_id",
        "controls/gesture stamp.sequence", "controls/touch_state event_sequence",
        "controls/touch_state rejected_inputs", "controls/touch_state session_id",
        "controls/touch_state sources[].observed_us", "controls/touch_state sources[].reader_session_id",
        "controls/touch_state stamp.at_us", "controls/touch_state stamp.clock_id",
        "controls/touch_state stamp.sequence", "hearing/turn line", "hearing/turn request",
    ]),
    ("what a press asks for is told by what it did: an act stopped by a hand, a mute", &[
        "controls/gesture duration_us", "controls/gesture enabled", "controls/gesture gesture+intent+duration_us",
    ]),
    ("a touch it still keeps for who asks late, as controls/touch said it", &["controls/touch_state latest"]),
    ("for whoever judges a line, not for who answers it: the judgment is told (call/verdict)", &[
        "hearing/line another_voice", "hearing/line called", "hearing/line opened", "hearing/line person_sure",
        "hearing/line sound.early", "hearing/line sound.finished", "hearing/line sound.for_ms", "hearing/line sound.heard_by", "hearing/line sound.named",
        "hearing/line since_name", "hearing/line sound.over_room_db", "hearing/line sound.voice", "hearing/line until_us", "hearing/turn words",
    ]),
    ("who said it is told by their lips and their voice, over the line's own seconds, and when, by its end", &[
        "hearing/line face", "hearing/line start_us", "hearing/line who",
    ]),
    ("the mind goes by it as it answers: words of harm, an answer that was cut, words it couldn't read", &[
        "hearing/line cut_answer", "hearing/line harm", "hearing/line words_unknown",
    ]),
    ("how a hand goes on: where it is, for how long, and that it pats, is told", &[
        "controls/pet began_us", "controls/touch_state sources[].active_mask",
        "controls/touch_state sources[].began_us", "controls/touch_state sources[].contact_id",
        "controls/touch_state sources[].distance", "controls/touch_state sources[].held_us",
        "controls/touch_state sources[].name", "controls/touch_state sources[].position",
        "controls/touch_state sources[].speed", "controls/touch_state sources[].toward_pad",
        "controls/pet petted_us", "controls/pet swaps", "controls/pet swaps_per_second", "controls/touch active_mask",
        "controls/touch began_us", "controls/touch distance", "controls/touch name", "controls/touch position",
        "controls/touch speed", "controls/touch toward_pad",
    ]),
    ("a yawn and a stretch are told apart, and this is the two together", &[
        "humans/doing_more tired_s_ago", "humans/doing_more tired_seen",
    ]),
    ("that they left, when and by which side is told from room/activity, and how long they sat while they do", &[
        "room/stood_up side", "room/stood_up sitting_s",
    ]),
    ("the vision owner's rule on #10529: what somebody does now holds the lamp's own words, and is told to nobody", &[
        "humans/doing_now doing",
    ]),
    ("the same as a time told beside it, or always 0", &["humans/doing last", "room/activity yawns"]),
];

/// What the talk is told and the thinking isn't, each with why.
#[rustfmt::skip]
const THE_TALK_ALONE: &[(&str, &[&str])] = &[
    ("contract 0.360: a hand on its head now is the thinking's too once its steps are counted with it", &[
        "controls/touch_state sources",
    ]),
    ("contract 0.572: the thinking hears of a hand as it comes, and the end of one is on the list alone", &[
        "controls/touch_ended enabled", "controls/touch_ended ended_us",
    ]),
    ("the thinking hears of it as it happens (slide_shut, slide_open), and of no state", &["gate/senses open+why"]),
    ("the thinking reads the lines themselves (hearing/line), beside this view", &[
        "hearing/line care", "hearing/line words",
    ]),
];

/// What the thinking is told and the talk isn't, each with why.
#[rustfmt::skip]
const THE_THINKING_ALONE: &[(&str, &[&str])] = &[
    ("one more touch is one more event to it; the talk is told the newest", &[
        "controls/touch contact_id", "controls/touch session_id",
    ]),
    ("an event names its line, and that somebody faced it as they said it is one", &[
        "hearing/line faced", "hearing/line line",
    ]),
];

/// What a model should be told and isn't yet, with who tells it and in which contract.
#[rustfmt::skip]
const NOT_YET: &[(&str, &[&str])] = &[
    ("Sounds, 0.370: what was heard, by name", &[
        "ears/classes kinds[].name", "ears/classes kinds[].score", "ears/classes scores.door",
        "ears/classes scores.footsteps",
    ]),
    ("Builder 4, 0.572: what the hand did, where and for how long, in the talk's words of what happened", &[
        "controls/touch_ended began_us", "controls/touch_ended gesture", "controls/touch_ended lost",
        "controls/touch_ended source",
    ]),
    ("Builder 3, 0.379: a head down on the desk", &["room/activity for_s", "room/activity state"]),
];
