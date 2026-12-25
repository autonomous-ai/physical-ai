//! A person's stop (on `act/request` since contract 0.151, `docs/body.md`), straight
//! from `pai-gate` and not by `pai-act`: the motors stop on it without waiting on any other part.
//! Looked at once a step and never waited for. Taken from `pai-gate.service`
//! alone (`GateStop::WRITERS`), by datagram only: a writer-checked subscriber
//! never reads the kept value, so a stop said before the body started is
//! never acted on.

use pai_bus::{Bus, Subscriber};
use pai_msgs::{ActRequest, GateStop};
use std::{io, time::Duration};

/// What the body keeps of the stops it was told: the last one acted on, and
/// when, on the body's own clock.
#[derive(Debug, Default)]
pub struct Stops {
    acted: Option<String>,
    at_us: Option<u64>,
    /// The newest one's times.
    newest: Option<When>,
}

impl Stops {
    /// A stop read at `now_us`: whether it is a new one to act on now. Each
    /// stop's `id` is acted on once.
    pub fn take(&mut self, stop: &GateStop, now_us: u64) -> bool {
        if stop.check().is_err() || self.acted.as_deref() == Some(stop.id.as_str()) {
            return false;
        }
        self.acted = Some(stop.id.clone());
        self.at_us = Some(now_us);
        let was = self.newest.unwrap_or_default();
        self.newest = Some(When {
            at_us: was.at_us.max(stop.at_us),
            said_us: was.said_us.max(stop.said()),
        });
        true
    }

    /// The times of the newest stop acted on: it ends the moves asked before it, and one of them on
    /// its way isn't played (contract 0.122).
    pub fn newest(&self) -> Option<When> {
        self.newest
    }

    /// Whether `now_us` is within [`GateStop::HOLDS`] of the newest stop
    /// acted on: the lamp starts no shift at rest, as the gate holds its own
    /// acts for that long.
    pub fn holding(&self, now_us: u64) -> bool {
        self.at_us
            .is_some_and(|at| now_us.saturating_sub(at) < GateStop::HOLDS.as_micros() as u64)
    }
}

/// A stop's two times, on the lamp's one clock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct When {
    /// When the gate took it (`GateStop::at_us`).
    pub at_us: u64,
    /// When the person asked it (`GateStop::said`): a second or more earlier for one a model found
    /// in their words.
    pub said_us: u64,
}

/// The body's end of a person's stop.
pub struct StopIn {
    stops: Subscriber,
    kept: Stops,
}

impl StopIn {
    pub fn on(bus: &Bus) -> io::Result<Self> {
        Ok(Self {
            stops: bus.subscribe_from(
                ActRequest::TOPIC,
                crate::bus_out::SOURCE,
                ActRequest::TYPE,
                GateStop::WRITERS,
            )?,
            kept: Stops::default(),
        })
    }

    /// Whether a new stop came since the last look, and if so when the person
    /// asked it. Never waits.
    pub fn stopped(&mut self, now_us: u64) -> Option<u64> {
        let mut stopped = false;
        for _ in 0..8 {
            let Ok(Some(message)) = self.stops.recv(Duration::ZERO) else {
                break;
            };
            if let Some(stop) = GateStop::read(&message) {
                stopped |= self.kept.take(&stop, now_us);
            }
        }
        self.newest().filter(|_| stopped).map(|stop| stop.said_us)
    }

    /// [`Stops::holding`].
    pub fn holding(&self, now_us: u64) -> bool {
        self.kept.holding(now_us)
    }

    /// [`Stops::newest`].
    pub fn newest(&self) -> Option<When> {
        self.kept.newest()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::{Writer, caller::Caller};
    use pai_msgs::StopBy;

    fn stop(id: &str) -> GateStop {
        GateStop {
            id: id.into(),
            by: StopBy::Said,
            at_us: 7,
            said_us: None,
        }
    }

    const HOLDS_US: u64 = GateStop::HOLDS.as_micros() as u64;

    #[test]
    fn each_stop_is_acted_on_once_and_holds_the_shifts_for_a_while() {
        let mut stops = Stops::default();
        assert!(!stops.holding(0));
        assert!(stops.take(&stop("line-1"), 1_000));
        // Said again (the gate's kept value, a second datagram): the same one.
        assert!(!stops.take(&stop("line-1"), 2_000));
        assert!(stops.holding(1_000 + HOLDS_US - 1));
        assert!(!stops.holding(1_000 + HOLDS_US));
        assert!(stops.take(&stop("touch-1"), 10_000_000));
        assert!(stops.holding(10_000_000));
        // The newest one's own time, which an older one read late doesn't take back.
        let newest = |stops: &Stops| stops.newest().map(|stop| (stop.at_us, stop.said_us));
        assert_eq!(newest(&stops), Some((7, 7)));
        let at = |id: &str, at_us| GateStop { at_us, ..stop(id) };
        assert!(stops.take(&at("line-2", 90), 10_000_001));
        assert!(stops.take(&at("line-3", 80), 10_000_002));
        assert_eq!(newest(&stops), Some((90, 90)));
        // Asked at its line's end, and taken a second later: by when it was asked.
        let late = GateStop {
            said_us: Some(95),
            ..at("line-4", 1_000)
        };
        assert!(stops.take(&late, 10_000_003));
        assert_eq!(newest(&stops), Some((1_000, 95)));
        // One that doesn't check is none.
        assert!(!stops.take(&stop("a line"), 11_000_000));
    }

    /// On a scene `pai-gate` says its stop on the scene's clock: read on that
    /// clock it is taken, once; the host's takes it for another boot's.
    #[test]
    fn a_stop_said_on_a_scene_s_clock_is_taken_by_a_body_on_that_clock() {
        const GATE_AS_ROOT: &[Writer] = &[Writer::new("pai-gate.service", "root")];
        let root = std::path::PathBuf::from(format!("/tmp/lbst-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let host = Bus::new(&root)
            .unwrap()
            .boot_id(Some("host"))
            .clocks(|| 1_000, || 9_000_000);
        let scene = Bus::new(&root)
            .unwrap()
            .boot_id(Some("pai-sim-scene"))
            .clocks(|| 1_000, || 2_000_000);
        let on = |bus: &Bus, name: &str| StopIn {
            stops: bus
                .subscribe_from_naming(
                    ActRequest::TOPIC,
                    name,
                    ActRequest::TYPE,
                    GATE_AS_ROOT,
                    Box::new(|_| {
                        Some(Caller {
                            unit: Some("pai-gate.service".into()),
                            uid: 0,
                            pid: std::process::id(),
                        })
                    }),
                )
                .unwrap(),
            kept: Stops::default(),
        };
        let (mut by_host, mut by_scene) = (on(&host, "by_host"), on(&scene, "by_scene"));
        let mut gate = scene
            .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), "gate")
            .unwrap();
        assert!(gate.stamp_monotonic_clock());
        // The gate asks nothing else today; if it did, that is no stop.
        let mut other = stop("line-0").asks();
        other.action.what = "nod".into();
        gate.publish_json(2_000_000, &other).unwrap();
        assert!(by_scene.stopped(8_000_000).is_none());
        gate.publish_json(2_000_000, &stop("line-1").asks())
            .unwrap();
        assert!(by_host.stopped(9_000_000).is_none());
        assert!(by_scene.stopped(9_000_000).is_some());
        assert!(by_scene.stopped(9_020_000).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
