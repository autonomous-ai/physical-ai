//! What the app is shown of the lamp, as `world/state` has it (the product owner, 31 December, #13331: one source of truth for all programs). **The world says it**
//! ([`Fact::known`]). A part's own topic is asked only for as long as the world says nothing of it, as while `pai-world` begins anew: nobody's word then is no lamp
//! that was never set up.
//!
//! The person's light and the mute aren't among them: the app changes both and looks at them right after, builds its next light on the last one, and the "try" page
//! asks whether the light changed since it was opened. For that the ring's and the gate's own word is needed, in its order: a world that is one word behind would show
//! somebody who has just unmuted it "muted", or take its catching up for a change (Rooms A and Reviewer 6, 31 December).
use pai_bus::{Bus, StampClock};
use pai_msgs::{AirState, SaidAt, SetupMeeting, Voice, WorldNow, WorldState, WorldView};

/// One thing the app is shown, and how each of the two says it.
pub struct Fact<T> {
    source: fn(&Bus) -> Option<T>,
    world: fn(&WorldView) -> Option<T>,
}

/// What a new lamp has met, also once that is all of it.
pub const MEETING: Fact<SetupMeeting> = Fact {
    source: |bus| bus.latest(SetupMeeting::TOPIC).ok()??.parse().ok(),
    world: |world| now(world)?.meeting,
};

/// The newest reading of the air, whole, and when it was taken, on this boot's clock.
pub const AIR: Fact<SaidAt<AirState>> = Fact {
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

/// Whether a dance has the head now, for the page that waits until it is over. Of a `pai-world` that says nothing nobody knows of any.
pub fn dance_under_way(bus: &Bus) -> bool {
    let signals = good::<WorldView>(bus, WorldState::TOPIC).and_then(|world| world.signals);
    let acts = signals.and_then(|signals| signals.now.acts);
    let what = acts.and_then(|acts| acts.it.head.now?.what);
    what.is_some_and(|what| crate::onboarding_page::is_dance(&what))
}

/// Whether the voice is in the middle of nothing, for a report that waits until a talk is over: with all it holds, so a sentence that
/// stands still is no rest. None where nobody says it, and then the report goes: it may be of `pai-world` itself.
pub fn voice_rests(bus: &Bus) -> Option<bool> {
    let world = good::<WorldView>(bus, WorldState::TOPIC)?;
    let voice = world.signals.as_ref()?.steps.voice.last()?.it;
    Some(voice.with_what_it_holds() == Voice::Resting)
}

fn now(world: &WorldView) -> Option<&WorldNow> {
    Some(&world.signals.as_ref()?.now)
}

/// The newest on `topic`, while it is good.
fn good<T: serde::de::DeserializeOwned>(bus: &Bus, topic: &str) -> Option<T> {
    let said = bus.latest(topic).ok()??;
    (!said.expired).then(|| said.parse().ok())?
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{ActNow, VoiceState};
    use serde_json::{Value, json};

    /// The parts' own words, each as its writer says it.
    const MET: &str = r#"{"began_ms": 1, "ended_ms": 9, "greeted_ms": 2, "seen_ms": 2, "face_ms": 4, "petted_ms": 3, "called_ms": 5, "updating": false}"#;
    const AIR_SAID: &str = r#"{"pm1_0": 1.5, "pm2_5": 3.0, "pm4_0": 4.0, "pm10": 5.0, "humidity": 41.0, "temperature": 30.0, "co2_ppm": 700, "feel": "fresh"}"#;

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
        assert!(MEETING.known(Some(&bus)).is_none());
        assert!(AIR.known(Some(&bus)).is_none() && AIR.known(None).is_none());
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
            (MEETING.known(bus).unwrap().ended_ms, air.it.pm10)
        };
        let by_their_topics = (Some(9), Some(5.0));
        assert_eq!(shown(), by_their_topics);
        // A world that has just begun has none of it yet: no lamp without a first start.
        let mut view = pai_world::World::new().view(5_000_000, false);
        told(&view);
        assert_eq!(shown(), by_their_topics);

        let signals = view.signals.as_mut().unwrap();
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
        assert_eq!(shown(), (Some(7), Some(6.0)));
        assert_eq!(AIR.known(Some(&bus)).unwrap().at_us, 5_000_000);
    }

    /// By what `pai-world` makes of each part's own words: a dance, and no other act, holds the page; a voice that has more to say is at
    /// no rest. Each is over as its source says so or says nothing more, and of a world that says nothing nobody knows either.
    #[test]
    fn a_dance_and_the_voice_at_rest_come_from_the_world() {
        use pai_world::read::{Clock, Counts, Input, feed, gone};
        let folder = tempfile::tempdir().unwrap();
        let bus = Bus::new(folder.path()).unwrap();
        assert!(!dance_under_way(&bus) && voice_rests(&bus).is_none());
        let mut world = pai_world::World::new();
        let now = || Clock {
            now_us: pai_ipc::monotonic_us(),
            now_unix_ms: 1,
        };
        let hears = |world: &mut pai_world::World,
                     input,
                     topic: &str,
                     kind: &pai_bus::Declaration,
                     said: &str| {
            say(&bus, topic, kind, &of(said));
            let message = bus.latest(topic).unwrap().unwrap();
            feed(world, input, &message, now(), &mut Counts::default());
        };
        let told = |world: &mut pai_world::World| {
            let view = world.view(pai_ipc::monotonic_us(), false);
            say(
                &bus,
                WorldState::TOPIC,
                &WorldState::declaration(),
                &json!(view),
            );
            (dance_under_way(&bus), voice_rests(&bus))
        };
        let acts = |world: &mut pai_world::World, said: &str| {
            hears(
                world,
                Input::ActNow,
                ActNow::TOPIC,
                &ActNow::declaration(),
                said,
            );
        };
        let voice = |world: &mut pai_world::World, said: &str| {
            hears(
                world,
                Input::VoiceState,
                VoiceState::TOPIC,
                &VoiceState::declaration(),
                said,
            );
        };
        assert_eq!(told(&mut world), (false, None));
        acts(&mut world, DANCING);
        voice(&mut world, HOLDS);
        assert_eq!(told(&mut world), (true, Some(false)));
        acts(&mut world, &DANCING.replace("music_jazz", "greeting"));
        voice(&mut world, r#"{"state": "resting"}"#);
        assert_eq!(told(&mut world), (false, Some(true)));
        voice(&mut world, r#"{"state": "speaking"}"#);
        assert_eq!(told(&mut world), (false, Some(false)));
        gone(&mut world, Input::VoiceState, pai_ipc::monotonic_us());
        assert_eq!(told(&mut world), (false, None));
    }
}
