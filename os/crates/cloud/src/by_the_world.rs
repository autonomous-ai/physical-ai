//! What the app is shown of the lamp, as `world/state` has it (the product owner, 31 December, #13331: one source of truth for all programs). **The world says it**
//! ([`Fact::known`]). A part's own topic is asked only for as long as the world says nothing of it, as while `pai-world` begins anew: nobody's word then is no lamp
//! that was never set up.
//!
//! The person's light and the mute aren't among them: the app changes both and looks at them right after, builds its next light on the last one, and the "try" page
//! asks whether the light changed since it was opened. For that the ring's and the gate's own word is needed, in its order: a world that is one word behind would show
//! somebody who has just unmuted it "muted", or take its catching up for a change (Rooms A and Reviewer 6, 31 December).
use pai_bus::{Bus, StampClock};
use pai_msgs::{
    ActNow, AirState, SaidAt, SetupMeeting, Voice, VoiceState, WorldNow, WorldState, WorldView,
};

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

/// Whether a dance has the head now, for the page that waits until it is over. Without anybody to say what the lamp does, nobody knows.
pub const DANCE: Fact<bool> = Fact {
    source: |bus| good(bus, ActNow::TOPIC).map(|acts| dances(&acts)),
    world: |world| Some(dances(&now(world)?.acts.as_ref()?.it)),
};

/// Whether the voice rests, for a report that waits until a talk is over: with all it holds, so a sentence that stands still is no rest.
pub const VOICE_RESTS: Fact<bool> = Fact {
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

    /// What the lamp does and how its voice stands, by the world first: one that lacks them leaves them to their topics, and with
    /// neither nobody knows.
    #[test]
    fn a_dance_and_the_voice_are_the_worlds_and_their_topics_only_while_it_lacks_them() {
        let folder = tempfile::tempdir().unwrap();
        let bus = Bus::new(folder.path()).unwrap();
        let both = || [DANCE.known(Some(&bus)), VOICE_RESTS.known(Some(&bus))];
        assert_eq!(both(), [None; 2]);
        say(&bus, ActNow::TOPIC, &ActNow::declaration(), &of(DANCING));
        let (topic, kind) = (VoiceState::TOPIC, VoiceState::declaration());
        say(&bus, topic, &kind, &of(HOLDS));
        let by_their_topics = [Some(true), Some(false)];
        assert_eq!(both(), by_their_topics);
        let told = |view: &WorldView| {
            let (topic, kind) = (WorldState::TOPIC, WorldState::declaration());
            say(&bus, topic, &kind, &json!(view));
        };
        // A world that has just begun has neither yet.
        let mut view = pai_world::World::new().view(5_000_000, false);
        told(&view);
        assert_eq!(both(), by_their_topics);
        let signals = view.signals.as_mut().unwrap();
        signals.now.acts = Some(SaidAt {
            at_us: 5_000_000,
            it: of(
                r#"{"head": {"now": null, "waiting": []}, "voice": {"now": null, "waiting": []},
                "skills": {"now": null, "waiting": []}}"#,
            ),
        });
        signals.steps.voice = vec![pai_msgs::Step {
            n: 1,
            at_us: 5_000_000,
            boot: String::new(),
            it: of(r#"{"state": "resting"}"#),
        }];
        told(&view);
        assert_eq!(both(), [Some(false), Some(true)]);
    }
}
