//! Whether someone is at the lamp, for the head to turn to who comes, and for a standing lamp to
//! stay up while they are there (#7301): `world/state`'s `here`, the one place that says so
//! (`docs/world.md`). A face lost for under a minute is no leaving there, so whoever bends down
//! and comes up again is not met twice.
//!
//! Read only with presence, from the topic's kept value at most ten times a second
//! ([`LOOK_EVERY`]). A value past its life ([`WorldState::LASTS`]), from the future, past its own
//! life on the bus or with no `here` isn't known: no arrival, and nobody to stay up for. On a
//! virtual lamp's scene, a value stamped on the scene's clock is judged by that clock
//! ([`PresenceIn::on_scene`]).

use pai_bus::{Bus, Message};
use pai_msgs::{WorldHere, WorldState};
use std::time::{Duration, Instant};

pub const TOPIC: &str = WorldState::TOPIC;
/// Ten times a second: `world/state` is said at once when `here` changes, and someone
/// there makes the lamp livelier ([`PresenceIn::someone`]). One file read each.
const LOOK_EVERY: Duration = Duration::from_millis(100);

/// The two parts of `world/state` read here: the rest is passed over, not kept.
#[derive(serde::Deserialize)]
struct Read {
    here: Option<WorldHere>,
    signals: Option<Signals>,
}

/// Whether somebody is in need (contract 0.339): after words that may mean they might harm
/// themselves. The body says of it no more than that it was held.
#[derive(serde::Deserialize)]
struct Signals {
    in_need_us: Option<u64>,
}

impl Read {
    fn someone(&self) -> Option<bool> {
        self.here.as_ref().map(|here| here.someone)
    }

    fn still(&self, now_us: u64) -> bool {
        (self.signals.as_ref())
            .and_then(|signals| signals.in_need_us)
            .is_some_and(|said_us| pai_care::still_in_need(said_us, now_us))
    }
}

/// Whether the lamp keeps still by `message`, the world's last word, however old: a world that is gone hasn't said
/// that they are well.
fn still_in(message: &Message, now_us: u64) -> bool {
    message.parse::<Read>().is_ok_and(|read| read.still(now_us))
}

/// What `message`, read at `now_us`, says while it is fresh; `None` when nothing is known.
fn read(message: &Message, now_us: u64) -> Option<Read> {
    if message.expired
        || message.header.at_us > now_us
        || now_us - message.header.at_us > WorldState::LASTS.as_micros() as u64
    {
        return None;
    }
    message.parse().ok()
}

/// What `message` says of someone at the lamp; `None` when it is not known. An arrival is a fresh `false`
/// becoming `true`.
pub fn someone_in(message: &Message, now_us: u64) -> Option<bool> {
    read(message, now_us)?.someone()
}

/// The body's end of `world/state`'s `here`, and of whether it keeps still.
pub struct PresenceIn {
    bus: Bus,
    /// On a virtual lamp's scene, the bus on its clock ([`Self::on_scene`]).
    scene: Option<Bus>,
    looked: Option<Instant>,
    someone: Option<bool>,
    still: bool,
}

impl PresenceIn {
    pub fn on(bus: Bus) -> Self {
        Self {
            bus,
            scene: None,
            looked: None,
            someone: None,
            still: false,
        }
    }

    /// On a scene, `pai-world` stamps on the scene's clock: a value stamped on that clock is
    /// judged by it, and any other by the host's, so an arrival in a scene is seen. A real lamp
    /// has one clock and no scene.
    pub fn on_scene(mut self, scene: Option<Bus>) -> Self {
        self.scene = scene;
        self
    }

    /// Whether someone is at the lamp, fresh, as last read ([`someone_in`]); `None` when it is not
    /// known. Never waits longer than a file read.
    pub fn someone(&mut self) -> Option<bool> {
        self.look();
        self.someone
    }

    /// Whether the lamp keeps still for somebody, by the world's last word ([`still_in`]).
    pub fn still(&mut self) -> bool {
        self.look();
        self.still
    }

    fn look(&mut self) {
        let now = Instant::now();
        if self.looked.is_none_or(|at| now - at >= LOOK_EVERY) {
            self.looked = Some(now);
            // The time is read after the message: one said in between isn't from the future.
            let mut said = self.bus.latest(TOPIC).ok().flatten();
            let mut now_us = pai_ipc::monotonic_us();
            if let Some(scene) = &self.scene
                && let Some(message) = said.as_mut()
                && message.header.clock.is_some()
                && message.header.clock.as_deref() == scene.this_boot()
            {
                let now = scene.now();
                message.expired = message.header.expired_by(&now);
                now_us = now.monotonic_us;
            }
            self.still = said.as_ref().is_some_and(|said| still_in(said, now_us));
            let said = said.as_ref().and_then(|message| read(message, now_us));
            self.someone = said.as_ref().and_then(Read::someone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::Kind;
    use serde_json::{Value, json};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn folder(name: &str) -> PathBuf {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "lamp-body-presence-{name}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn here(someone: bool) -> Value {
        json!({"people_in_view": 0, "here": {"someone": someone, "since_us": 1}, "seq": 7})
    }

    /// The last message said on a real bus, `value` at `at_us`.
    fn said(at_us: u64, value: Value) -> Message {
        let root = folder("said");
        let bus = Bus::new(&root).unwrap();
        let mut out = bus.publisher(TOPIC, Kind::Latest, "world").unwrap();
        out.publish_json(at_us, &value).unwrap();
        let message = bus.latest(TOPIC).unwrap().unwrap();
        let _ = std::fs::remove_dir_all(root);
        message
    }

    /// Someone or nobody, as the world says it within its life; an old value, one from the future
    /// and one that doesn't say it are not known, never nobody: a world that begins again is no
    /// arrival.
    #[test]
    fn someone_is_there_while_the_world_says_so() {
        let at = 10_000_000;
        let lasts = WorldState::LASTS.as_micros() as u64;
        assert_eq!(someone_in(&said(at, here(true)), at), Some(true));
        assert_eq!(someone_in(&said(at, here(true)), at + lasts), Some(true));
        assert_eq!(someone_in(&said(at, here(false)), at), Some(false));
        for (message, now, label) in [
            (said(at, here(true)), at + lasts + 1, "old"),
            (said(at, here(true)), at - 1, "future"),
            (said(at, json!({"people_in_view": 1})), at, "not said"),
            (said(at, json!({"here": {"by": "face"}})), at, "not valid"),
        ] {
            assert_eq!(someone_in(&message, now), None, "{label}");
        }
    }

    /// It keeps still by the world's last word, also when the world is gone, for as long as the need lasts.
    #[test]
    fn it_keeps_still_while_the_world_says_so() {
        let at = 10_000_000;
        let half_an_hour = pai_care::HOLD.as_micros() as u64;
        let still = |value: Value, now_us| still_in(&said(at, value), now_us);
        let world =
            |signals: Value| json!({"here": {"someone": true, "since_us": 1}, "signals": signals});
        assert!(still(world(json!({"in_need_us": at})), at));
        assert!(still(
            world(json!({"in_need_us": at})),
            at + half_an_hour - 1
        ));
        assert!(!still(world(json!({"in_need_us": at})), at + half_an_hour));
        assert!(!still(world(json!({})), at) && !still(here(true), at));
        // As `pai-world` writes it.
        let signals = pai_msgs::WorldSignals {
            in_need_us: Some(5),
            ..Default::default()
        };
        assert!(still(world(json!(signals)), at));
    }

    /// On a scene, an arrival the world says on its clock is read as one, and the same value is
    /// not fresh by the host's clock; a value on the host's clock is still judged by the host's.
    #[test]
    fn on_a_scene_a_world_stamped_on_its_clock_is_judged_by_it() {
        let root = folder("scene");
        let host = Bus::new(&root).unwrap();
        // A scene a few seconds in, far behind the host's clock.
        let scene_now = 4_000_000;
        let scene = Bus::new(&root)
            .unwrap()
            .clocks(|| 1_000, move || scene_now)
            .boot_id(Some("scene-presence-test"));
        assert!(pai_ipc::monotonic_us() > scene_now + WorldState::LASTS.as_micros() as u64);
        let mut out = scene.publisher(TOPIC, Kind::Latest, "world").unwrap();
        assert!(out.stamp_monotonic_clock());
        out.publish_json(scene_now - 100_000, &here(true)).unwrap();
        assert_eq!(PresenceIn::on(host.clone()).someone(), None);
        let mut on_scene = PresenceIn::on(host.clone()).on_scene(Some(scene.clone()));
        assert_eq!(on_scene.someone(), Some(true));
        let mut out = host.publisher(TOPIC, Kind::Latest, "world").unwrap();
        // This boot's clock where the bus knows the boot (a lamp), else the wall's.
        out.stamp_monotonic_clock();
        out.publish_json(pai_ipc::monotonic_us(), &here(true))
            .unwrap();
        let mut on_scene = PresenceIn::on(host).on_scene(Some(scene));
        assert_eq!(on_scene.someone(), Some(true));
        let _ = std::fs::remove_dir_all(root);
    }
}
