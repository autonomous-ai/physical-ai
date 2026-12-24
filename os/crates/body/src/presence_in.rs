//! Whether someone is at the lamp, for a standing lamp to stay up while
//! they are (#7301): `room/presence` (`pai_msgs::RoomPresence`, said by
//! pai-eyes, `docs/presence.md`), a face seen or a voice said to the lamp
//! within 20 s, or nobody for how long.
//!
//! Read only with presence, from the topic's kept value at
//! most ten times a second ([`LOOK_EVERY`]). Someone is there while the eyes
//! say so, and through a glance away, by the one rule every reader that acts
//! on a leaving shares (`pai_msgs::HeldPresence`); its own `someone` is read
//! too, for an arrival ([`someone_in`]). A value past
//! its life (`RoomPresence::LASTS`), from the future, past its own life on
//! the bus or not valid is nobody: with the camera closed nothing is said,
//! and the lamp folds as it does today. On a virtual lamp's scene, a value
//! stamped on the scene's clock is judged by that clock
//! ([`PresenceIn::on_scene`]).

use pai_bus::{Bus, Message};
use pai_msgs::{HeldPresence, RoomPresence};
use std::time::{Duration, Instant};

pub const TOPIC: &str = RoomPresence::TOPIC;
/// Ten times a second: `room/presence` is said at once when `someone`
/// changes, and an arrival turns the head within a second of it
/// ([`PresenceIn::someone`], `gaze::ARRIVAL_US`). One file read each.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// What `message`, read at `now_us`, says of `someone` while it is fresh
/// ([`fresh`]); `None` when it is not known. An arrival
/// is a fresh `false` becoming `true` (the Dec 22 design's first second;
/// `room/presence` holds a reader whose face drops, so a person at the desk
/// who looks down and up is not met again).
pub fn someone_in(message: &Message, now_us: u64) -> Option<bool> {
    fresh(message, now_us).map(|said| said.someone)
}

/// `message`, read at `now_us`, while it is fresh ([`RoomPresence::LASTS`]);
/// `None` past its life, from the future, past its own life on the bus or
/// not valid.
fn fresh(message: &Message, now_us: u64) -> Option<RoomPresence> {
    if message.expired
        || message.header.at_us > now_us
        || now_us - message.header.at_us > RoomPresence::LASTS.as_micros() as u64
    {
        return None;
    }
    message
        .parse::<RoomPresence>()
        .ok()
        .filter(|said| said.check().is_ok())
}

/// The body's end of `room/presence`.
pub struct PresenceIn {
    bus: Bus,
    /// On a virtual lamp's scene, the bus on its clock ([`Self::on_scene`]).
    scene: Option<Bus>,
    looked: Option<Instant>,
    held: HeldPresence,
    present: bool,
    someone: Option<bool>,
}

impl PresenceIn {
    pub fn on(bus: Bus) -> Self {
        Self {
            bus,
            scene: None,
            looked: None,
            held: HeldPresence::default(),
            present: false,
            someone: None,
        }
    }

    /// On a scene, `room/presence` is said by the scene on its clock
    /// (`pai-sim`'s `scene.rs`): a value stamped on that clock is judged by
    /// it, and any other by the host's, so an arrival in a scene is seen.
    /// A real lamp has one clock and no scene.
    pub fn on_scene(mut self, scene: Option<Bus>) -> Self {
        self.scene = scene;
        self
    }

    /// Whether someone is at the lamp, as last read, a glance away held
    /// (`HeldPresence`). Never waits longer than a file read.
    pub fn present(&mut self) -> bool {
        self.look();
        self.present
    }

    /// `room/presence`'s own `someone`, fresh, as last read
    /// ([`someone_in`]). Never waits longer than a file read.
    pub fn someone(&mut self) -> Option<bool> {
        self.look();
        self.someone
    }

    fn look(&mut self) {
        let now = Instant::now();
        if self.looked.is_none_or(|at| now - at >= LOOK_EVERY) {
            self.looked = Some(now);
            let mut now_us = pai_ipc::monotonic_us();
            let mut said = self.bus.latest(TOPIC).ok().flatten();
            if let Some(scene) = &self.scene
                && let Some(message) = said.as_mut()
                && message.header.clock.is_some()
                && message.header.clock.as_deref() == scene.this_boot()
            {
                let now = scene.now();
                message.expired = message.header.expired_by(&now);
                now_us = now.monotonic_us;
            }
            self.present = said.as_ref().is_some_and(|message| {
                fresh(message, now_us)
                    .is_some_and(|said| self.held.read(said, message.header.at_us).someone)
            });
            self.someone = said
                .as_ref()
                .and_then(|message| someone_in(message, now_us));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::Kind;
    use std::sync::atomic::{AtomicU64, Ordering};

    /// The last message said on a real bus, `value` at `at_us`.
    fn said(at_us: u64, value: serde_json::Value) -> Message {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "lamp-body-presence-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut out = bus.publisher(TOPIC, Kind::Latest, "eyes").unwrap();
        out.publish_json(at_us, &value).unwrap();
        let message = bus.latest(TOPIC).unwrap().unwrap();
        let _ = std::fs::remove_dir_all(root);
        message
    }

    /// Someone said within the value's life is someone there, and nobody is
    /// nobody at once; an old value, one from the future and one that does
    /// not read are not known.
    #[test]
    fn someone_is_there_while_the_eyes_say_so() {
        let at = 10_000_000;
        let lasts = RoomPresence::LASTS.as_micros() as u64;
        let someone = serde_json::json!({"someone": true, "nobody_s": 0, "by": "face"});
        assert_eq!(someone_in(&said(at, someone.clone()), at), Some(true));
        assert_eq!(
            someone_in(&said(at, someone.clone()), at + lasts),
            Some(true)
        );
        let nobody = |seconds: u32| serde_json::json!({"someone": false, "nobody_s": seconds});
        assert_eq!(someone_in(&said(at, nobody(1)), at), Some(false));
        for (message, now, label) in [
            (said(at, someone.clone()), at + lasts + 1, "old"),
            (said(at, someone.clone()), at - 1, "future"),
            (
                said(at, serde_json::json!({"someone": true, "nobody_s": 5})),
                at,
                "not valid",
            ),
            (
                said(at, serde_json::json!({"level": 1})),
                at,
                "not presence",
            ),
        ] {
            assert_eq!(someone_in(&message, now), None, "{label}");
        }
    }

    /// Someone who glances away is still there, their own `someone` gone or
    /// not; from 20 s with nobody they left.
    #[test]
    fn a_glance_away_is_still_someone_there() {
        let root = std::env::temp_dir().join(format!("lamp-body-glance-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut out = bus.publisher(TOPIC, Kind::Latest, "eyes").unwrap();
        out.stamp_monotonic_clock();
        let mut there = PresenceIn::on(bus);
        let mut read = |someone: bool, nobody_s: u32| {
            let value = serde_json::json!({"someone": someone, "nobody_s": nobody_s});
            out.publish_json(pai_ipc::monotonic_us(), &value).unwrap();
            there.looked = None;
            (there.present(), there.someone())
        };
        assert_eq!(read(false, 4), (false, Some(false)), "nobody yet");
        assert_eq!(read(true, 0), (true, Some(true)));
        assert_eq!(read(false, 4), (true, Some(false)), "a glance away");
        assert_eq!(read(false, 20), (false, Some(false)), "left");
        assert_eq!(read(false, 21), (false, Some(false)));
        let _ = std::fs::remove_dir_all(root);
    }

    /// On a scene, an arrival the scene says on its clock is read as one,
    /// and the same value is not fresh by the host's clock; a value on the
    /// host's clock is still judged by the host's.
    #[test]
    fn on_a_scene_presence_stamped_on_its_clock_is_judged_by_it() {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "lamp-body-presence-scene-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let host = Bus::new(&root).unwrap();
        // A scene a few seconds in, far behind the host's clock.
        let scene_now = 4_000_000;
        let scene = Bus::new(&root)
            .unwrap()
            .clocks(|| 1_000, move || scene_now)
            .boot_id(Some("scene-presence-test"));
        assert!(pai_ipc::monotonic_us() > scene_now + RoomPresence::LASTS.as_micros() as u64);
        let someone = serde_json::json!({"someone": true, "nobody_s": 0, "by": "face"});
        let mut said = scene.publisher(TOPIC, Kind::Latest, "eyes").unwrap();
        assert!(said.stamp_monotonic_clock());
        said.publish_json(scene_now - 100_000, &someone).unwrap();
        let mut host_only = PresenceIn::on(host.clone());
        assert_eq!(host_only.someone(), None);
        assert!(!host_only.present());
        let mut on_scene = PresenceIn::on(host.clone()).on_scene(Some(scene.clone()));
        assert_eq!(on_scene.someone(), Some(true));
        assert!(on_scene.present());
        let mut said = host.publisher(TOPIC, Kind::Latest, "eyes").unwrap();
        // This boot's clock where the bus knows the boot (a lamp), else the wall's.
        said.stamp_monotonic_clock();
        said.publish_json(pai_ipc::monotonic_us(), &someone)
            .unwrap();
        let mut on_scene = PresenceIn::on(host).on_scene(Some(scene));
        assert_eq!(on_scene.someone(), Some(true));
        let _ = std::fs::remove_dir_all(root);
    }
}
