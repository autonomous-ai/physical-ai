//! What the app is shown of the lamp, as `world/state` has it (the product owner, 31 December, #13331: one source of truth for all programs). **The world says it**
//! ([`Fact::known`]). A part's own topic is asked only for as long as the world says nothing of it, as while `pai-world` begins anew: nobody's word then is no "not
//! muted", and no lamp that was never set up.
//!
//! Two are still held beside their source for one build ([`Fact::beside`]): there the source decides, and the journal says once whether the two agree.
use pai_bus::{Bus, StampClock};
use pai_msgs::{
    ActNow, AirState, Light, SaidAt, SetupMeeting, Voice, VoiceMute, VoiceState, WorldNow,
    WorldState, WorldView,
};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// One thing the app is shown: its name, and how each of the two says it.
pub struct Fact<T> {
    name: &'static str,
    source: fn(&Bus) -> Option<T>,
    world: fn(&WorldView) -> Option<T>,
}

/// The light a person set, whoever has the ring.
pub const LIGHT: Fact<Light> = Fact {
    name: "the person's light",
    source: |bus| good(bus, Light::TOPICS[1]),
    world: |world| Some(now(world)?.light_kept.as_ref()?.it.clone()),
};

/// What a new lamp has met, also once that is all of it.
pub const MEETING: Fact<SetupMeeting> = Fact {
    name: "the first meeting",
    source: |bus| bus.latest(SetupMeeting::TOPIC).ok()??.parse().ok(),
    world: |world| now(world)?.meeting,
};

/// The newest reading of the air, whole, and when it was taken, on this boot's clock.
pub const AIR: Fact<SaidAt<AirState>> = Fact {
    name: "the air",
    source: |bus| {
        let said = bus.latest(AirState::TOPIC).ok()??;
        let now = bus.now();
        let age_us = match said.header.stamp_clock(&now) {
            StampClock::Monotonic => now.monotonic_us.saturating_sub(said.header.at_us),
            StampClock::OtherBoot => return None,
            StampClock::Wall => {
                let age_ms = now.unix_ms.saturating_sub(said.header.at_unix_ms);
                age_ms.saturating_mul(1_000)
            }
        };
        Some(SaidAt {
            at_us: now.monotonic_us.saturating_sub(age_us),
            it: said.parse().ok()?,
        })
    },
    world: |world| now(world)?.air.clone(),
};

/// The mute as the gate said it last, also of a gate that is gone.
pub const MUTE: Fact<VoiceMute> = Fact {
    name: "the mute",
    source: |bus| bus.latest(VoiceMute::GATE_TOPIC).ok()??.parse().ok(),
    world: |world| world.signals.as_ref()?.mute,
};

/// Whether a dance has the head now, for the page that waits until it is over. Without anybody to say what the lamp does, nobody knows.
pub const DANCE: Fact<bool> = Fact {
    name: "a dance under way",
    source: |bus| good(bus, ActNow::TOPIC).map(|acts| dances(&acts)),
    world: |world| Some(dances(&now(world)?.acts.as_ref()?.it)),
};

/// Whether the voice rests, for a report that waits until a talk is over: with all it holds, so a sentence that stands still is no rest.
pub const VOICE_RESTS: Fact<bool> = Fact {
    name: "the voice at rest",
    source: |bus| good(bus, VoiceState::TOPIC).map(|voice| rests(&voice)),
    world: |world| {
        let steps = &world.signals.as_ref()?.steps;
        steps.voice.last().map(|step| rests(&step.it))
    },
};

/// Whether what has the head is one of the library's dances.
pub fn dances(acts: &ActNow) -> bool {
    let what = acts.head.now.as_ref().and_then(|act| act.what.as_deref());
    what.is_some_and(crate::onboarding_page::is_dance)
}

/// Whether the voice is in the middle of nothing.
pub fn rests(voice: &VoiceState) -> bool {
    voice.with_what_it_holds() == Voice::Resting
}

fn now(world: &WorldView) -> Option<&WorldNow> {
    Some(&world.signals.as_ref()?.now)
}

/// The newest on `topic`, while it is good.
fn good<T: serde::de::DeserializeOwned>(bus: &Bus, topic: &str) -> Option<T> {
    let said = bus.latest(topic).ok()??;
    (!said.expired).then(|| said.parse().ok())?
}

/// By fact: whether it is being asked a second time, and what the journal was told last.
static HELD: Mutex<BTreeMap<&str, (bool, Option<bool>)>> = Mutex::new(BTreeMap::new());

impl<T> Fact<T> {
    fn by_the_world(&self, bus: &Bus) -> Option<T> {
        good::<WorldView>(bus, WorldState::TOPIC).and_then(|world| (self.world)(&world))
    }

    /// By the world, and by its own topic while the world doesn't say it.
    pub fn known(self, bus: Option<&Bus>) -> Option<T> {
        let bus = bus?;
        self.by_the_world(bus).or_else(|| (self.source)(bus))
    }
}

impl<T: PartialEq + 'static> Fact<T> {
    fn agree(&self, bus: &Bus) -> bool {
        // The world first: what it says by now, the source has said already.
        self.by_the_world(bus) == (self.source)(bus)
    }

    /// Holds the two beside each other as the app asks for it. Where they are apart they are asked once more after one of the world's own
    /// intervals, as it may still have been on its way. Nothing waits for that.
    pub fn beside(self, bus: Option<&Bus>) {
        let Some(bus) = bus else { return };
        if is_asked(self.name) {
            return;
        }
        if self.agree(bus) {
            tell(self.name, true);
            return;
        }
        set_asked(self.name, true);
        let bus = bus.clone();
        std::thread::spawn(move || {
            std::thread::sleep(WorldState::EVERY);
            let agree = self.agree(&bus);
            set_asked(self.name, false);
            tell(self.name, agree);
        });
    }
}

fn held() -> std::sync::MutexGuard<'static, BTreeMap<&'static str, (bool, Option<bool>)>> {
    HELD.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn is_asked(name: &str) -> bool {
    held().get(name).is_some_and(|(asked, _)| *asked)
}

fn set_asked(name: &'static str, asked: bool) {
    held().entry(name).or_default().0 = asked;
}

/// Never what either said.
fn tell(name: &'static str, agree: bool) {
    if held().entry(name).or_default().1.replace(agree) != Some(agree) {
        let how = if agree {
            "says it as its source does"
        } else {
            "says something else than its source"
        };
        eprintln!("pai-cloud: {name}: world/state {how}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    /// The parts' own words, each as its writer says it.
    const LIGHT_SAID: &str = r#"{"on": true, "colour": "green", "level": 7}"#;
    const MET: &str = r#"{"began_ms": 1, "ended_ms": 9, "greeted_ms": 2, "seen_ms": 2, "face_ms": 4, "petted_ms": 3, "called_ms": 5, "updating": false}"#;
    const AIR_SAID: &str = r#"{"pm1_0": 1.5, "pm2_5": 3.0, "pm4_0": 4.0, "pm10": 5.0, "humidity": 41.0, "temperature": 30.0, "co2_ppm": 700, "feel": "fresh"}"#;
    const MUTED: &str = r#"{"muted": true, "muted_by": "button"}"#;

    const DANCING: &str = r#"{"head": {"now": {"id": "a2", "from": "talk", "what": "music_jazz", "since_us": 1}, "waiting": []},
        "voice": {"now": null, "waiting": []}, "skills": {"now": null, "waiting": []}}"#;
    /// It lets somebody talk, and has more to say.
    const HOLDS: &str = r#"{"state": "listening", "holds": true}"#;

    fn say(bus: &Bus, topic: &str, kind: &pai_bus::Declaration, said: &Value) {
        let mut part = bus.publisher_declared(topic, kind, "part").unwrap();
        part.stamp_monotonic_clock();
        part.publish_json(pai_ipc::monotonic_us(), said).unwrap();
    }

    fn of<T: serde::de::DeserializeOwned>(said: &str) -> T {
        serde_json::from_str(said).unwrap()
    }

    /// The world goes; its own topic is asked while the world has no word of it. With neither nobody knows it.
    #[test]
    fn the_world_says_it_and_a_topic_only_while_the_world_does_not() {
        let folder = tempfile::tempdir().unwrap();
        let bus = Bus::new(folder.path()).unwrap();
        assert!(LIGHT.known(Some(&bus)).is_none() && MEETING.known(Some(&bus)).is_none());
        assert!(AIR.known(Some(&bus)).is_none() && MUTE.known(Some(&bus)).is_none());
        assert!(MUTE.known(None).is_none());
        say(
            &bus,
            Light::TOPICS[1],
            &Light::declaration(),
            &of(LIGHT_SAID),
        );
        say(
            &bus,
            SetupMeeting::TOPIC,
            &SetupMeeting::declaration(),
            &of(MET),
        );
        say(
            &bus,
            AirState::TOPIC,
            &AirState::declaration(),
            &of(AIR_SAID),
        );
        say(
            &bus,
            VoiceMute::GATE_TOPIC,
            &VoiceMute::declaration(),
            &of(MUTED),
        );
        let told = |view: &WorldView| {
            say(
                &bus,
                WorldState::TOPIC,
                &WorldState::declaration(),
                &json!(view),
            )
        };
        let shown = || {
            let bus = Some(&bus);
            let air = AIR.known(bus).unwrap();
            (
                LIGHT.known(bus).unwrap().colour,
                MEETING.known(bus).unwrap().ended_ms,
                air.it.pm10,
                MUTE.known(bus).unwrap().muted,
            )
        };
        let by_their_topics = ("green".to_owned(), Some(9), Some(5.0), true);
        assert_eq!(shown(), by_their_topics);
        // A world that has just begun has none of it yet: no light that is off, no lamp without a mute or a first start.
        let mut view = pai_world::World::new().view(5_000_000, false);
        told(&view);
        assert_eq!(shown(), by_their_topics);

        let signals = view.signals.as_mut().unwrap();
        signals.mute = Some(of(r#"{"muted": false}"#));
        signals.now.light_kept = Some(SaidAt {
            at_us: 5_000_000,
            it: Light {
                colour: "red".into(),
                ..of(LIGHT_SAID)
            },
        });
        signals.now.meeting = Some(SetupMeeting {
            ended_ms: Some(7),
            ..of(MET)
        });
        signals.now.air = Some(SaidAt {
            at_us: 5_000_000,
            it: AirState {
                pm10: Some(6.0),
                ..of(AIR_SAID)
            },
        });
        told(&view);
        assert_eq!(shown(), ("red".to_owned(), Some(7), Some(6.0), false));
        assert_eq!(AIR.known(Some(&bus)).unwrap().at_us, 5_000_000);
    }

    /// Those still held beside their source: the same by the world, and where it lacks them or has them otherwise, not.
    #[test]
    fn what_is_held_beside_its_source_is_the_same_by_the_world() {
        let folder = tempfile::tempdir().unwrap();
        let bus = Bus::new(folder.path()).unwrap();
        let both = |bus: &Bus| [DANCE.agree(bus), VOICE_RESTS.agree(bus)];
        assert_eq!(both(&bus), [true; 2]);
        say(&bus, ActNow::TOPIC, &ActNow::declaration(), &of(DANCING));
        say(
            &bus,
            VoiceState::TOPIC,
            &VoiceState::declaration(),
            &of(HOLDS),
        );
        assert_eq!(both(&bus), [false; 2]);
        let mut view = pai_world::World::new().view(5_000_000, false);
        let told = |view: &WorldView| {
            say(
                &bus,
                WorldState::TOPIC,
                &WorldState::declaration(),
                &json!(view),
            )
        };
        let signals = view.signals.as_mut().unwrap();
        signals.now.acts = Some(SaidAt {
            at_us: 5_000_000,
            it: of(DANCING),
        });
        let step = pai_msgs::Step {
            n: 1,
            at_us: 5_000_000,
            boot: String::new(),
            it: of(HOLDS),
        };
        signals.steps.voice = vec![step];
        told(&view);
        assert_eq!(both(&bus), [true; 2]);
        let signals = view.signals.as_mut().unwrap();
        signals.now.acts.as_mut().unwrap().it.head.now = None;
        signals.steps.voice[0].it = VoiceState::of(Voice::Resting);
        told(&view);
        assert_eq!(both(&bus), [false; 2]);
    }
}
