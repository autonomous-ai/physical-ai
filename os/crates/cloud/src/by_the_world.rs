//! What the app is shown of the lamp, as `world/state` has it, held beside each part's own word for one build (the product owner, 31 December, #13331: one source of
//! truth for all programs). **The source still decides.** The journal says once whether the two agree, and again when that changes; then the source's way goes.
use pai_bus::Bus;
use pai_msgs::{
    AirState, Light, MutedBy, SetupMeeting, VoiceMute, WorldNow, WorldState, WorldView,
};
use std::collections::BTreeMap;
use std::sync::Mutex;

/// One thing the app is shown: its name in the journal, and how each of the two says it.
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

/// The newest reading of the air, whole.
pub const AIR: Fact<AirState> = Fact {
    name: "the air",
    source: |bus| good(bus, AirState::TOPIC),
    world: |world| Some(now(world)?.air.as_ref()?.it),
};

/// Whether it is muted, and by whom. Of a gate that is silent neither knows it.
pub const MUTE: Fact<(bool, Option<MutedBy>)> = Fact {
    name: "the mute",
    source: |bus| {
        good(bus, VoiceMute::GATE_TOPIC).map(|mute: VoiceMute| (mute.muted, mute.muted_by))
    },
    world: |world| {
        let mute = world.signals.as_ref()?.mute.as_ref()?;
        Some((mute.muted, mute.muted_by))
    },
};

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

impl<T: PartialEq + 'static> Fact<T> {
    fn agree(&self, bus: &Bus) -> bool {
        // The world first: what it says by now, the source has said already.
        let world =
            good::<WorldView>(bus, WorldState::TOPIC).and_then(|world| (self.world)(&world));
        world == (self.source)(bus)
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

    /// The four parts' own words, each as its writer says it.
    const LIGHT_SAID: &str = r#"{"on": true, "colour": "green", "level": 7}"#;
    const MET: &str = r#"{"began_ms": 1, "ended_ms": 9, "greeted_ms": 2, "seen_ms": 2, "face_ms": 4, "petted_ms": 3, "called_ms": 5, "updating": false}"#;
    const AIR_SAID: &str = r#"{"pm1_0": 1.5, "pm2_5": 3.0, "pm4_0": 4.0, "pm10": 5.0, "humidity": 41.0, "temperature": 30.0, "co2_ppm": 700, "feel": "fresh"}"#;
    const MUTED: &str = r#"{"muted": true, "muted_by": "button"}"#;

    fn say(bus: &Bus, topic: &str, kind: &pai_bus::Declaration, said: &Value) {
        let mut part = bus.publisher_declared(topic, kind, "part").unwrap();
        part.stamp_monotonic_clock();
        part.publish_json(pai_ipc::monotonic_us(), said).unwrap();
    }

    fn of<T: serde::de::DeserializeOwned>(said: &str) -> T {
        serde_json::from_str(said).unwrap()
    }

    /// Each fact is the same by the world as by its source, whole; and one that the world lacks, or has another way, isn't.
    #[test]
    fn what_the_app_is_shown_is_the_same_by_the_world() {
        let folder = tempfile::tempdir().unwrap();
        let bus = Bus::new(folder.path()).unwrap();
        let all = |bus: &Bus| {
            [
                LIGHT.agree(bus),
                MEETING.agree(bus),
                AIR.agree(bus),
                MUTE.agree(bus),
            ]
        };
        // Nobody says anything: neither knows it.
        assert_eq!(all(&bus), [true; 4]);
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
        assert_eq!(all(&bus), [false; 4]);

        let mut view = pai_world::World::new().view(5_000_000, false);
        let signals = view.signals.as_mut().unwrap();
        signals.mute = Some(of(MUTED));
        signals.now.light_kept = Some(pai_msgs::SaidAt {
            at_us: 5_000_000,
            it: of(LIGHT_SAID),
        });
        signals.now.meeting = Some(of(MET));
        signals.now.air = Some(pai_msgs::SaidAt {
            at_us: 5_000_000,
            it: of(AIR_SAID),
        });
        let told = |view: &WorldView| {
            say(
                &bus,
                WorldState::TOPIC,
                &WorldState::declaration(),
                &json!(view),
            )
        };
        told(&view);
        assert_eq!(all(&bus), [true; 4]);

        // Another light, a first start left out once all of it is met, one number less, and a mute that is nobody's.
        let signals = view.signals.as_mut().unwrap();
        signals.now.light_kept.as_mut().unwrap().it.colour = "red".into();
        signals.now.meeting = None;
        signals.now.air.as_mut().unwrap().it.pm10 = None;
        signals.mute.as_mut().unwrap().muted_by = None;
        told(&view);
        assert_eq!(all(&bus), [false; 4]);
    }
}
