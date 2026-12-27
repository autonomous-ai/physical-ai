//! Latest gaze and mood targets. Only the body applies them, under the
//! same arbitration, stillness and lease rules as the datagram inputs.

use crate::{
    gaze::{Seen, Sight},
    gesture::Mood,
};
use pai_bus::{Bus, Declaration, Header, Kind, Message, Now, StampClock, Subscriber, Writer};
use pai_msgs::body_command;
use serde::{Deserialize, Serialize};
use std::{
    io,
    time::{Duration, Instant},
};

// The Connect SDK bridge is started only in developer mode. Its clients
// may publish both targets, but only the bridge itself has this identity.
const BRIDGE: Writer = Writer::new("pai-bridge.service", "pai");
/// pai-attention as it runs on a lamp: the head's aim, from the focused face
/// after each look (Brain v3: `body/gaze_command`'s one writer of the aim).
pub const ATTENTION: Writer = Writer::new("pai-attention.service", "pai");
/// The senders `body/gaze_command` is taken from: the aim and the bridge's. A skill's look
/// is asked of pai-act.
pub const GAZE: &[Writer] = &[ATTENTION, BRIDGE];
const MOOD: &[Writer] = &[Writer::new("pai-voice.service", "root"), BRIDGE];

/// Which aim the body takes in a step, of the topic's (`body/gaze_command`:
/// pai-attention's aim) and the gaze socket's datagram (the
/// simulator's stand-in face, the developer bridge's
/// `body/gaze`; the eyes send none).
/// The gaze turns to the middle of its last three sights, so two
/// sources taking turns would decide it between them: two people near swing
/// the head from one to the other, and one stray look sent twice fills two of
/// the three places. So while the topic has said anything, a face or no face,
/// within [`Aims::TOPIC_HOLDS`], its word is the only one: the socket is
/// still read and its datagrams are dropped, until a second after the topic's
/// last word.
#[derive(Debug, Default)]
pub struct Aims {
    /// When the topic last said something, on the body's monotonic clock.
    topic_us: Option<u64>,
}

impl Aims {
    /// How long the topic's last word keeps the socket's out.
    pub const TOPIC_HOLDS_US: u64 = 1_000_000;

    /// The aim for this step at `now_us`: `topic`, the topic's newest this
    /// step, and `socket`, the newest datagram this step.
    pub fn pick<T>(&mut self, now_us: u64, topic: Option<T>, socket: Option<T>) -> Option<T> {
        if topic.is_some() {
            self.topic_us = Some(now_us);
            return topic;
        }
        let topic_holds = self
            .topic_us
            .is_some_and(|at| now_us.saturating_sub(at) < Self::TOPIC_HOLDS_US);
        if topic_holds { None } else { socket }
    }
}

/// The bus tolerates 50 ms of skew. Commands must still be within their
/// own lifetime at intake, on the clock selected by the bus.
fn fresh(header: &Header, now: Now<'_>) -> bool {
    let Some(lifetime @ 1..=body_command::MAX_AGE_MS) = header.expires_ms else {
        return false;
    };
    match header.stamp_clock(&now) {
        StampClock::Monotonic => now
            .monotonic_us
            .checked_sub(header.at_us)
            .is_some_and(|age| age <= lifetime * 1_000),
        StampClock::Wall => now
            .unix_ms
            .checked_sub(header.at_unix_ms)
            .is_some_and(|age| age <= lifetime),
        StampClock::OtherBoot => false,
    }
}

/// How long ago a fresh message was sent, on the clock [`fresh`] judged it by:
/// what it waited on the bus and in the queue before this step read it.
fn waited(header: &Header, now: Now<'_>) -> Duration {
    match header.stamp_clock(&now) {
        StampClock::Monotonic => {
            Duration::from_micros(now.monotonic_us.saturating_sub(header.at_us))
        }
        StampClock::Wall => Duration::from_millis(now.unix_ms.saturating_sub(header.at_unix_ms)),
        StampClock::OtherBoot => Duration::ZERO,
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MoodCommand {
    pub mood: Mood,
    pub level: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toward: Option<f32>,
}

impl MoodCommand {
    pub const TOPIC: &'static str = body_command::MOOD_TOPIC;
    pub const TYPE: &'static str = body_command::MOOD_TYPE;

    pub fn declaration() -> Declaration {
        body_command::mood()
    }

    pub fn reading_toward(self) -> Option<f32> {
        self.toward
            .filter(|x| self.mood == Mood::Reading && x.abs() <= 1.0)
    }
}

impl Seen {
    pub const TOPIC: &'static str = body_command::GAZE_TOPIC;
    pub const TYPE: &'static str = body_command::GAZE_TYPE;

    pub fn declaration() -> Declaration {
        body_command::gaze()
    }
}

pub struct Targets<T> {
    input: Subscriber,
    expected: &'static str,
    decode: fn(&Message, Duration) -> Option<T>,
    /// A virtual lamp's scene ([`Targets::on_scene`]): the same topic read
    /// on the scene's clock, for what the scene's parts stamp on it.
    scene: Option<Subscriber>,
}

impl Targets<MoodCommand> {
    pub fn moods(bus: &Bus) -> io::Result<Self> {
        Self::on(bus, MoodCommand::TOPIC, MoodCommand::TYPE, MOOD, |m, _| {
            m.parse().ok()
        })
    }
}

/// An aim as `body/gaze_command` carries it: the look, and how old its
/// picture is when that is known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aimed {
    pub seen: Seen,
    pub age: Option<Duration>,
    /// The face is there, and the head isn't to follow it (contract 0.143).
    pub let_go: bool,
    /// The thing to look at instead (contract 0.134).
    pub thing: Option<Thing>,
}

/// A thing in a picture: from its middle, -1 to 1 across and down, and how old
/// that picture is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thing {
    pub x: f32,
    pub y: f32,
    pub age: Duration,
    /// Which look it is: the same number is the same look said again.
    pub look: u32,
    /// How long ago the stream turned to it. `None` when not said.
    pub named: Option<Duration>,
}

impl From<Seen> for Aimed {
    /// One with no picture's age, as the gaze socket's are.
    fn from(seen: Seen) -> Self {
        Self {
            seen,
            age: None,
            let_go: false,
            thing: None,
        }
    }
}

impl Targets<Aimed> {
    pub fn gaze(bus: &Bus) -> io::Result<Self> {
        // Only explicit null releases a look. A missing field is malformed.
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Command {
            #[serde(deserialize_with = "Deserialize::deserialize")]
            face: Option<Sight>,
            #[serde(default)]
            age_ms: Option<u32>,
            #[serde(default)]
            let_go: bool,
            #[serde(default)]
            thing: Option<Place>,
        }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Place {
            x: f32,
            y: f32,
            age_ms: u32,
            look: u32,
            #[serde(default)]
            named_ms: Option<u32>,
        }
        Self::on(bus, Seen::TOPIC, Seen::TYPE, GAZE, |m, waited| {
            let Command {
                face,
                age_ms,
                let_go,
                thing,
            } = m.parse().ok()?;
            let thing = match thing {
                Some(at) if ![at.x, at.y].iter().all(|part| part.abs() <= 1.0) => return None,
                thing => thing.map(|at| Thing {
                    x: at.x,
                    y: at.y,
                    age: Duration::from_millis(at.age_ms.into()) + waited,
                    look: at.look,
                    named: at
                        .named_ms
                        .map(|ms| Duration::from_millis(ms.into()) + waited),
                }),
            };
            Some(Aimed {
                seen: Seen { face },
                // Said as the aim was sent: its wait since is added.
                age: age_ms.map(|ms| Duration::from_millis(ms.into()) + waited),
                let_go,
                thing,
            })
        })
    }
}

impl<T> Targets<T> {
    fn on(
        bus: &Bus,
        topic: &str,
        expected: &'static str,
        writers: &'static [Writer],
        decode: fn(&Message, Duration) -> Option<T>,
    ) -> io::Result<Self> {
        // Checked subscriptions never read the unauthenticated retained file.
        let input = bus.subscribe_from(topic, crate::ask::SOURCE, expected, writers)?;
        Ok(Self {
            input,
            expected,
            decode,
            scene: None,
        })
    }

    /// On a scene (`pai-sim scene-clock`), the topic is read on the scene's
    /// clock too (`scene`: a bus on it, [`crate::claims::SceneClock::bus`]).
    /// The contract's "On a scene's clock" puts the topics a part reads and
    /// publishes there, so `pai-attention`'s aim comes stamped as the scene's
    /// boot, which a reader on the host's clock takes for another boot's and
    /// drops unseen. A target on the host's clock (a skill's look, the
    /// bridge's) is still read on the host's. On a lamp there is no scene,
    /// and nothing changes.
    pub fn on_scene(mut self, scene: Option<&Bus>) -> io::Result<Self> {
        if let Some(scene) = scene {
            let writers = self.input.writers().unwrap_or_default();
            self.scene = Some(scene.subscribe_from(
                self.input.topic(),
                crate::ask::SOURCE,
                self.expected,
                writers,
            )?);
        }
        Ok(self)
    }

    /// At most one sample per step: the newest of what is already queued.
    pub fn newest(&mut self) -> Option<T> {
        self.newest_before(Instant::now() + Duration::from_micros(500), 32)
    }

    /// What is already queued is read whatever the clock says, so a thread
    /// preempted here does not return an older sample while a newer one
    /// waits. These reads run on the 20 ms servo loop, so `most` bounds
    /// them, rejected traffic included. `deadline` bounds only the look for
    /// what arrived while the queue was read.
    fn newest_before(&mut self, deadline: Instant, most: usize) -> Option<T> {
        let (expected, decode) = (self.expected, self.decode);
        let host = Self::newest_of(&mut self.input, expected, decode, deadline, most);
        // On a scene its parts' word is the scene's, and taken first.
        let scene = self
            .scene
            .as_mut()
            .and_then(|input| Self::newest_of(input, expected, decode, deadline, most));
        scene.or(host)
    }

    fn newest_of(
        input: &mut Subscriber,
        expected: &'static str,
        decode: fn(&Message, Duration) -> Option<T>,
        deadline: Instant,
        most: usize,
    ) -> Option<T> {
        let mut target = None;
        let mut left = most;
        while let Ok(Some(message)) = input.recv_queued(&mut left) {
            target = Self::accept(input, expected, decode, &message).or(target);
        }
        for _ in 0..left {
            let Ok(Some(message)) = input.recv_with_deadline(Duration::ZERO, deadline) else {
                break;
            };
            target = Self::accept(input, expected, decode, &message).or(target);
        }
        target
    }

    fn accept(
        input: &Subscriber,
        expected: &'static str,
        decode: fn(&Message, Duration) -> Option<T>,
        message: &Message,
    ) -> Option<T> {
        let (h, now) = (&message.header, input.now());
        let wanted = h.kind == Kind::Latest
            && h.type_name.as_deref() == Some(expected)
            && fresh(h, now)
            && message.payload.len() <= 512;
        wanted.then(|| decode(message, waited(h, now))).flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            Self(PathBuf::from(format!(
                "/tmp/lbt-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            )))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    // The host need not have a pai account. Substitute root for that
    // account only in the fixture, after checking the actual subscription.
    fn fixture<T>(bus: &Bus, mut targets: Targets<T>, unit: &'static str, uid: u32) -> Targets<T> {
        const TEST_GAZE: &[Writer] = &[
            Writer::new(GAZE[0].unit, "root"),
            Writer::new(GAZE[1].unit, "root"),
        ];
        let writers = targets.input.writers().unwrap();
        let listed = if targets.input.topic() == Seen::TOPIC {
            assert_eq!(
                writers,
                &[
                    Writer::new("pai-attention.service", "pai"),
                    Writer::new("pai-bridge.service", "pai"),
                ]
            );
            TEST_GAZE
        } else {
            assert_eq!(
                writers,
                &[
                    Writer::new("pai-voice.service", "root"),
                    Writer::new("pai-bridge.service", "pai"),
                ]
            );
            MOOD
        };
        targets.input = bus
            .subscribe_from_naming(
                targets.input.topic(),
                "fixture",
                targets.expected,
                listed,
                Box::new(move |_| {
                    Some(pai_bus::caller::Caller {
                        unit: Some(unit.into()),
                        uid,
                        pid: std::process::id(),
                    })
                }),
            )
            .unwrap();
        targets
    }

    #[test]
    fn commands_need_the_right_unit_and_uid_even_with_a_plausible_source() {
        for (gaze_unit, mood_unit, uid) in [
            ("pai-voice.service", "pai-eyes.service", 0),
            ("pai-attention.service", "pai-voice.service", 1),
            ("pai-other.service", "pai-other.service", 0),
        ] {
            let root = Scratch::new();
            let bus = Bus::new(&root.0).unwrap();
            let mut gaze = fixture(&bus, Targets::gaze(&bus).unwrap(), gaze_unit, uid);
            let mut mood = fixture(&bus, Targets::moods(&bus).unwrap(), mood_unit, uid);
            let mut eyes = bus
                .publisher_declared(Seen::TOPIC, &Seen::declaration(), "eyes")
                .unwrap();
            let mut voice = bus
                .publisher_declared(MoodCommand::TOPIC, &MoodCommand::declaration(), "voice")
                .unwrap();
            eyes.publish_json(1, &Seen { face: None }).unwrap();
            voice
                .publish_json(1, &json!({"mood":"reading","level":0}))
                .unwrap();
            assert_eq!(gaze.newest(), None);
            assert_eq!(mood.newest(), None);
            assert_eq!((gaze.input.refused(), mood.input.refused()), (1, 1));
        }
    }

    /// The head's aim is pai-attention's (Brain v3): its sight is taken, and
    /// the same from pai-eyes or pai-skills, which send no aim, is refused on the topic.
    #[test]
    fn the_aim_is_taken_from_attention_and_not_from_the_eyes() {
        let sight = Seen {
            face: Some(Sight {
                x: 0.4,
                y: -0.2,
                size: 0.2,
                turned: 0.0,
            }),
        };
        for (unit, taken) in [
            ("pai-attention.service", true),
            ("pai-eyes.service", false),
            ("pai-skills.service", false),
        ] {
            let root = Scratch::new();
            let bus = Bus::new(&root.0).unwrap();
            let mut gaze = fixture(&bus, Targets::gaze(&bus).unwrap(), unit, 0);
            let mut attention = bus
                .publisher_declared(Seen::TOPIC, &Seen::declaration(), "attention")
                .unwrap();
            attention.publish_json(1, &sight).unwrap();
            assert_eq!(gaze.newest(), taken.then_some(sight.into()), "{unit}");
            assert_eq!(gaze.input.refused(), u64::from(!taken), "{unit}");
        }
    }

    /// The product camera's turn, and the default reach, as a lamp with no
    /// `--gaze` of its own looks.
    fn product_gaze() -> crate::gaze::Gaze {
        crate::gaze::Gaze::new(
            crate::gaze::Looking::new(crate::gaze::PRODUCT_TURN, [250, 120]).unwrap(),
        )
    }

    fn at(x: f32) -> Seen {
        Seen {
            face: Some(Sight {
                x,
                y: 0.0,
                size: 0.2,
                turned: 0.0,
            }),
        }
    }

    /// A listening lamp for `seconds`, stepped every 20 ms with a look every
    /// 260 ms: at each look `socket` gives a datagram's sight, and 40 ms later
    /// `topic` gives pai-attention's aim, each from where a person is (across
    /// the picture at the start) and where the head has turned since. The
    /// yaw offset after each step.
    fn listen(
        seconds: u64,
        mut socket: impl FnMut(u64, f32) -> Option<Seen>,
        mut topic: impl FnMut(u64, f32) -> Option<Seen>,
    ) -> Vec<f32> {
        let (mut gaze, mut aims) = (product_gaze(), Aims::default());
        let mut yaw = 0.0_f32;
        let mut said = Vec::new();
        for step in 0..seconds * 50 {
            let now_us = 1_000_000 + step * 20_000;
            let look = (now_us % 260_000) / 20_000;
            // How far the head's turn has moved the picture: `turn` counts
            // for a half-picture.
            let shown = yaw / f32::from(crate::gaze::PRODUCT_TURN[0]);
            let eyes = if look == 0 {
                socket(now_us, shown)
            } else {
                None
            };
            let attention = if look == 2 {
                topic(now_us, shown)
            } else {
                None
            };
            let seen = aims.pick(now_us, attention, eyes);
            yaw = gaze.step(
                seen,
                crate::gesture::Mood::Listening,
                true,
                5_000_000,
                now_us,
            )[0];
            said.push(yaw);
        }
        said
    }

    /// How many times the yaw starts to move one way after the other.
    fn swings(yaw: &[f32]) -> usize {
        let moves: Vec<f32> = yaw
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|d| d.abs() > 0.01)
            .collect();
        moves
            .windows(2)
            .filter(|w| w[0].signum() != w[1].signum())
            .count()
    }

    /// Builder 4's P1 on #11994: one person each side, the eyes on the larger
    /// (left) and the focus on the other (right). The head turns to the
    /// focus, and stays: it never swings back.
    #[test]
    fn two_people_two_aims_the_head_turns_once_to_the_topics_face() {
        let yaw = listen(
            20,
            |_, shown| Some(at((-0.3 - shown).clamp(-1.0, 1.0))),
            |_, shown| Some(at((0.3 - shown).clamp(-1.0, 1.0))),
        );
        assert_eq!(swings(&yaw), 0, "{yaw:?}");
        // At the focus: under the gaze's near line from the picture's middle.
        let shown = 0.3 - yaw.last().unwrap() / f32::from(crate::gaze::PRODUCT_TURN[0]);
        assert!(shown.abs() <= 0.15, "{shown} {yaw:?}");
    }

    /// Reviewer 4's case: one person ahead, and one look in it puts a face at
    /// the far corner, which both the eyes and pai-attention send. Taken from
    /// one source it is one sight of three, and the head doesn't move.
    #[test]
    fn one_stray_look_sent_by_both_moves_nothing() {
        let stray = |now_us: u64, shown: f32| {
            let x = if (3_000_000..3_260_000).contains(&now_us) {
                0.95
            } else {
                0.0
            };
            Some(at((x - shown).clamp(-1.0, 1.0)))
        };
        let yaw = listen(10, stray, stray);
        assert!(yaw.iter().all(|y| *y == 0.0), "{yaw:?}");
    }

    /// Builder 4's second case: the focus is across the room, so the topic
    /// says no face after every look, while the eyes send the near face. The
    /// head follows the topic's word: it doesn't turn.
    #[test]
    fn no_face_on_the_topic_is_a_word_too() {
        let yaw = listen(
            10,
            |_, shown| Some(at((0.6 - shown).clamp(-1.0, 1.0))),
            |_, _| Some(Seen { face: None }),
        );
        assert!(yaw.iter().all(|y| *y == 0.0), "{yaw:?}");
    }

    /// pai-attention stopped: a second after its last word, the socket's is
    /// taken again.
    #[test]
    fn a_second_after_the_topics_last_word_the_socket_is_taken_again() {
        let mut aims = Aims::default();
        let (eyes, attention) = (at(-0.5), at(0.5));
        assert_eq!(aims.pick(0, Some(attention), Some(eyes)), Some(attention));
        assert_eq!(aims.pick(999_999, None, Some(eyes)), None);
        assert_eq!(aims.pick(1_000_000, None, Some(eyes)), Some(eyes));
        // With no topic at all, the socket's is taken as before.
        assert_eq!(Aims::default().pick(5, None, Some(eyes)), Some(eyes));
    }

    #[test]
    fn no_sender_identity_never_falls_back_to_the_retained_file() {
        let root = Scratch::new();
        let bus = Bus::new(&root.0).unwrap();
        let mut gaze = Targets::gaze(&bus).unwrap();
        let mut eyes = bus
            .publisher_declared(Seen::TOPIC, &Seen::declaration(), "eyes")
            .unwrap();
        eyes.publish_json(1, &Seen { face: None }).unwrap();
        assert_eq!(gaze.newest(), None);
        assert_eq!(gaze.input.refused(), 1);
        assert_eq!(gaze.newest(), None);
    }

    /// On a virtual lamp's scene, pai-attention's aim comes stamped on the
    /// scene's clock and boot: read on that clock, where a reader on the
    /// host's alone drops it as another boot's (run 4 of #12358's
    /// `thought-step`: "no face in view"). A skill's look on the host's clock
    /// is taken either way, and a stale aim on the scene's clock is stale.
    #[test]
    fn on_a_scene_an_aim_stamped_on_its_clock_is_taken() {
        const ATTENTION_AS_ROOT: &[Writer] = &[Writer::new("pai-attention.service", "root")];
        for on_scene in [false, true] {
            let root = Scratch::new();
            let host = || {
                Bus::new(&root.0)
                    .unwrap()
                    .boot_id(Some("boot"))
                    .clocks(|| 9_000, || 9_000_000)
            };
            let scene = || {
                Bus::new(&root.0)
                    .unwrap()
                    .boot_id(Some("pai-sim-scene"))
                    .clocks(|| 1_000, || 2_000_000)
            };
            let bus = host();
            let targets = Targets::gaze(&bus).unwrap();
            let gaze = fixture(&bus, targets, "pai-attention.service", 0);
            let scene_bus = scene();
            let mut gaze = gaze.on_scene(on_scene.then_some(&scene_bus)).unwrap();
            assert_eq!(gaze.scene.is_some(), on_scene);
            if on_scene {
                // The scene's reader, named as the fixture names the host's.
                gaze.scene = Some(
                    scene_bus
                        .subscribe_from_naming(
                            Seen::TOPIC,
                            "fixture",
                            Seen::TYPE,
                            ATTENTION_AS_ROOT,
                            Box::new(|_| {
                                Some(pai_bus::caller::Caller {
                                    unit: Some("pai-attention.service".into()),
                                    uid: 0,
                                    pid: std::process::id(),
                                })
                            }),
                        )
                        .unwrap(),
                );
            }
            let mut attention = scene()
                .publisher_declared(Seen::TOPIC, &Seen::declaration(), "attention")
                .unwrap();
            assert!(attention.stamp_monotonic_clock());
            attention.publish_json(2_000_000, &face_at(0.2)).unwrap();
            assert_eq!(gaze.newest(), on_scene.then(|| face_at(0.2).into()));
            attention.publish_json(1_000_000, &face_at(0.3)).unwrap();
            assert_eq!(gaze.newest(), None);
            let mut skill = host()
                .publisher_declared(Seen::TOPIC, &Seen::declaration(), "skill")
                .unwrap();
            assert!(skill.stamp_monotonic_clock());
            skill.publish_json(9_000_000, &face_at(0.4)).unwrap();
            assert_eq!(gaze.newest(), Some(face_at(0.4).into()));
        }
    }

    #[test]
    fn intake_has_no_grace_on_either_clock() {
        for age in [250_u64, 251, 275] {
            let root = Scratch::new();
            let bus = Bus::new(&root.0)
                .unwrap()
                .boot_id(Some("boot"))
                .clocks(|| 1000, || 1_000_000);
            let mut gaze = fixture(&bus, Targets::gaze(&bus).unwrap(), "pai-bridge.service", 0);
            let mut mood = fixture(&bus, Targets::moods(&bus).unwrap(), "pai-voice.service", 0);
            let earlier = Bus::new(&root.0)
                .unwrap()
                .boot_id(Some("boot"))
                .clocks(move || 1000 - age, || 0);
            let mut eyes = earlier
                .publisher_declared(Seen::TOPIC, &Seen::declaration(), "eyes")
                .unwrap();
            // Keep wall time current so the monotonic check cannot pass
            // accidentally by using the wall time of the same sample.
            let mut voice = bus
                .publisher_declared(MoodCommand::TOPIC, &MoodCommand::declaration(), "voice")
                .unwrap();
            assert!(voice.stamp_monotonic_clock());
            eyes.publish_json(1, &Seen { face: None }).unwrap();
            voice
                .publish_json(1_000_000 - age * 1000, &json!({"mood":"reading","level":0}))
                .unwrap();
            assert_eq!(gaze.newest().is_some(), age == 250);
            assert_eq!(mood.newest().is_some(), age == 250);
        }
    }

    #[test]
    fn latest_gaze_is_one_observation_and_null_is_a_real_release() {
        // An aim is good for a quarter of a second. On the machine's own clock a test that stood still for longer
        // found it too old, and rightly: here time goes on only where the test says so.
        static NOW_MS: AtomicU64 = AtomicU64::new(9_000);
        let root = Scratch::new();
        let bus = Bus::new(&root.0).unwrap().clocks(
            || NOW_MS.load(Ordering::Relaxed),
            || NOW_MS.load(Ordering::Relaxed) * 1_000,
        );
        let mut input = fixture(
            &bus,
            Targets::gaze(&bus).unwrap(),
            "pai-attention.service",
            0,
        );
        let mut eyes = bus
            .publisher_declared(Seen::TOPIC, &Seen::declaration(), "eyes")
            .unwrap();
        assert_eq!(
            bus.declaration(Seen::TOPIC).unwrap(),
            Some(Seen::declaration())
        );
        let face = Seen {
            face: Some(Sight {
                x: 0.2,
                y: -0.3,
                size: 0.4,
                turned: 0.0,
            }),
        };
        let gone = Seen { face: None };
        eyes.publish_json(1, &gone).unwrap();
        eyes.publish_json(2, &face).unwrap();
        assert_eq!(input.newest(), Some(face.into()));
        assert_eq!(input.newest(), None);
        eyes.publish_json(3, &json!({})).unwrap();
        assert_eq!(input.newest(), None);
        eyes.publish_json(4, &gone).unwrap();
        assert_eq!(input.newest(), Some(gone.into()));
        assert_eq!(input.newest(), None);
        // With its picture's age, as pai-attention says it.
        let mut aged = serde_json::to_value(face).unwrap();
        aged["age_ms"] = json!(180);
        eyes.publish_json(5, &aged).unwrap();
        let aimed = input.newest().expect("the aim");
        assert_eq!(aimed.seen, face);
        let said = Duration::from_millis(180);
        assert!(aimed.age.is_some_and(|age| age >= said), "{aimed:?}");
        // What it waited in the queue is part of its picture's age.
        eyes.publish_json(6, &aged).unwrap();
        NOW_MS.fetch_add(40, Ordering::Relaxed);
        let age = input.newest().and_then(|aimed| aimed.age).expect("an age");
        assert_eq!(age, said + Duration::from_millis(40));
        // There, and the head isn't to follow them.
        assert!(!aimed.let_go);
        aged["let_go"] = json!(true);
        eyes.publish_json(7, &aged).unwrap();
        let aimed = input.newest().expect("the aim");
        assert_eq!((aimed.seen, aimed.let_go), (face, true));
        // A thing to look at, with its own picture's age (0.134); one outside
        // the picture is no aim.
        aged["thing"] = json!({"x": -0.1, "y": 0.6, "age_ms": 1_500, "look": 1});
        eyes.publish_json(8, &aged).unwrap();
        let thing = input.newest().and_then(|aimed| aimed.thing).expect("it");
        assert_eq!((thing.x, thing.y), (-0.1, 0.6));
        assert!(thing.age >= Duration::from_millis(1_500), "{thing:?}");
        aged["thing"] = json!({"x": -1.1, "y": 0.6, "age_ms": 1_500, "look": 2});
        eyes.publish_json(9, &aged).unwrap();
        assert_eq!(input.newest(), None);
    }

    fn face_at(x: f32) -> Seen {
        Seen {
            face: Some(Sight {
                x,
                y: -0.3,
                size: 0.4,
                turned: 0.0,
            }),
        }
    }

    // The deadline has passed before the first read, as it has for a thread
    // that was preempted, and the bus clocks stand still: nothing here
    // depends on how long anything takes.
    #[test]
    fn two_queued_samples_give_the_newer_one_with_the_deadline_already_passed() {
        let root = Scratch::new();
        let bus = Bus::new(&root.0).unwrap().clocks(|| 1000, || 0);
        let mut input = fixture(
            &bus,
            Targets::gaze(&bus).unwrap(),
            "pai-attention.service",
            0,
        );
        let mut eyes = bus
            .publisher_declared(Seen::TOPIC, &Seen::declaration(), "eyes")
            .unwrap();
        eyes.publish_json(1, &Seen { face: None }).unwrap();
        eyes.publish_json(2, &face_at(0.2)).unwrap();
        let passed = Instant::now();
        assert_eq!(input.newest_before(passed, 32), Some(face_at(0.2).into()));
        assert_eq!(input.newest_before(passed, 32), None);
    }

    #[test]
    fn one_step_reads_no_more_of_the_queue_than_its_share() {
        let root = Scratch::new();
        let bus = Bus::new(&root.0).unwrap().clocks(|| 1000, || 0);
        let mut input = fixture(
            &bus,
            Targets::gaze(&bus).unwrap(),
            "pai-attention.service",
            0,
        );
        let mut eyes = bus
            .publisher_declared(Seen::TOPIC, &Seen::declaration(), "eyes")
            .unwrap();
        for (at, x) in [(1, 0.1), (2, 0.2), (3, 0.3)] {
            eyes.publish_json(at, &face_at(x)).unwrap();
        }
        let passed = Instant::now();
        assert_eq!(input.newest_before(passed, 2), Some(face_at(0.2).into()));
        assert_eq!(input.newest_before(passed, 2), Some(face_at(0.3).into()));
    }

    #[test]
    fn mood_targets_only_and_no_replay_on_start_or_expiry() {
        let root = Scratch::new();
        let bus = Bus::new(&root.0).unwrap().clocks(|| 1000, || 0);
        let mut voice = bus
            .publisher_declared(MoodCommand::TOPIC, &MoodCommand::declaration(), "voice")
            .unwrap();
        let pose = MoodCommand {
            mood: Mood::Reading,
            level: 64,
            toward: Some(-0.5),
        };
        voice.publish_json(1, &pose).unwrap();
        let mut input = fixture(&bus, Targets::moods(&bus).unwrap(), "pai-voice.service", 0);
        assert_eq!(input.newest(), None);
        // Start a publisher after subscription so discovery needs no sleep.
        let mut skill = bus
            .publisher_declared(MoodCommand::TOPIC, &MoodCommand::declaration(), "skills")
            .unwrap();
        for value in [
            json!({"gesture":"nod"}),
            json!({"quiet":false}),
            json!({"mood":"speaking","level":256}),
            json!({"mood":"resting","level":0,"replace":true}),
        ] {
            skill.publish_json(2, &value).unwrap();
            assert_eq!(input.newest(), None);
        }
        skill.publish_json(3, &pose).unwrap();
        assert_eq!(input.newest(), Some(pose));
        assert_eq!(pose.reading_toward(), Some(-0.5));
        assert_eq!(input.newest(), None);
        for age in [None, Some(Duration::from_secs(2))] {
            skill.expires_after(age);
            skill.publish_json(4, &pose).unwrap();
            assert_eq!(input.newest(), None);
        }
        let earlier = Bus::new(&root.0).unwrap().clocks(|| 100, || 0);
        let mut stale = earlier
            .publisher_declared(MoodCommand::TOPIC, &MoodCommand::declaration(), "old")
            .unwrap();
        stale.publish_json(5, &pose).unwrap();
        assert_eq!(input.newest(), None);
    }

    #[test]
    fn wrong_kind_or_missing_type_cannot_command_a_body() {
        let root = Scratch::new();
        let bus = Bus::new(&root.0).unwrap();
        let mut gaze = fixture(
            &bus,
            Targets::gaze(&bus).unwrap(),
            "pai-attention.service",
            0,
        );
        let mut eyes = bus
            .publisher_declared(
                Seen::TOPIC,
                &Declaration::new(Seen::TYPE, 1, Kind::Event).lasting(Duration::from_millis(100)),
                "eyes",
            )
            .unwrap();
        eyes.publish_json(1, &Seen { face: None }).unwrap();
        assert_eq!(gaze.newest(), None);
        let mut moods = fixture(&bus, Targets::moods(&bus).unwrap(), "pai-voice.service", 0);
        let mut raw = bus
            .publisher(MoodCommand::TOPIC, Kind::Latest, "raw")
            .unwrap();
        raw.expires_after(Some(Duration::from_millis(100)));
        raw.publish_json(2, &json!({"mood":"listening","level":7}))
            .unwrap();
        assert_eq!(moods.newest(), None);
    }
}
