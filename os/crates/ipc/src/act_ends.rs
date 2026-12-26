//! Where a part tells how its acts go: `act/progress`, and each end on `robot/outcome` too for as long
//! as somebody still reads that. One end goes in and both are made from it.
use pai_bus::{Bus, Publisher, Subscriber};
use pai_msgs::{ActProgress, RobotOutcome};
use std::io;

pub struct ActEnds {
    outcome: Publisher,
    progress: Publisher,
}

impl ActEnds {
    /// Both topics declared on `bus` as `source`.
    pub fn on(bus: &Bus, source: &str) -> io::Result<Self> {
        Ok(Self {
            outcome: bus.publisher_declared(
                RobotOutcome::TOPIC,
                &RobotOutcome::declaration(),
                source,
            )?,
            progress: bus.publisher_declared(
                ActProgress::TOPIC,
                &ActProgress::declaration(),
                source,
            )?,
        })
    }

    /// Both stamped on the bus's own clock, for a scene; whether both can be.
    pub fn stamp_monotonic_clock(&mut self) -> bool {
        self.outcome.stamp_monotonic_clock() & self.progress.stamp_monotonic_clock()
    }

    /// An act that waits or started, told on `act/progress` alone: the old topic has only ends.
    pub fn goes_on(&mut self, act: &ActProgress) -> io::Result<()> {
        self.progress.publish_json(act.at_us, act).map(drop)
    }

    /// `end`, told on both.
    pub fn tell(&mut self, at_us: u64, end: &RobotOutcome) -> io::Result<()> {
        self.tell_for(at_us, end, None)
    }

    /// [`Self::tell`], for an act of the work `task`. One topic that can't be written keeps nothing
    /// from the other.
    pub fn tell_for(
        &mut self,
        at_us: u64,
        end: &RobotOutcome,
        task: Option<u64>,
    ) -> io::Result<()> {
        let old = self.outcome.publish_json(at_us, end).map(drop);
        let act = ActProgress::of(end).ok_or(io::ErrorKind::InvalidInput)?;
        let progress = ActProgress { task, ..act };
        old.and(self.progress.publish_json(at_us, &progress).map(drop))
    }
}

/// `act/progress` as `name` reads it: on a lamp, only from the parts that do the acts, as the kernel
/// names them.
#[cfg(all(target_os = "linux", not(any(test, feature = "test-seam"))))]
pub fn subscribe(bus: &Bus, name: &str) -> io::Result<Subscriber> {
    let (topic, kind) = (ActProgress::TOPIC, ActProgress::TYPE);
    bus.subscribe_from(topic, name, kind, ActProgress::WRITERS)
}

/// Off Linux, and in a test, no sender is named, so a writer list would take nothing.
#[cfg(not(all(target_os = "linux", not(any(test, feature = "test-seam")))))]
pub fn subscribe(bus: &Bus, name: &str) -> io::Result<Subscriber> {
    bus.subscribe_typed(ActProgress::TOPIC, name, ActProgress::TYPE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{ActStatus, Actor, Went};
    use std::time::Duration;

    /// One end in, one on each topic, of the same act and the same moment: a skill's run and work too.
    #[test]
    fn one_end_is_told_on_both_topics_whoever_did_it() {
        let root = std::env::temp_dir().join(format!("act-ends-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut old = bus.subscribe(RobotOutcome::TOPIC, "test").unwrap();
        let mut new = bus.subscribe(ActProgress::TOPIC, "test").unwrap();
        let mut ends = ActEnds::on(&bus, "body").unwrap();
        let end = |who, ask: &str, outcome, why: Option<&str>| RobotOutcome {
            ask: ask.into(),
            cause: Some("line-1".into()),
            who,
            what: "move.nod".into(),
            outcome,
            why: why.map(str::to_owned),
            by: None,
            by_ask: None,
            from: None,
            at_us: 90,
            took_ms: 4,
            undone: Vec::new(),
            heard: None,
        };
        let told = [
            end(Actor::Body, "a-1", Went::Did, None),
            end(Actor::Body, "a-2", Went::Dropped, Some("held")),
            end(Actor::Tasks, "a-3", Went::Did, None),
            end(Actor::Skills, "a-4", Went::Cut, Some("stopped")),
        ];
        for (n, end) in told.iter().enumerate() {
            ends.tell_for(90, end, (n == 0).then_some(7)).unwrap();
        }
        let wait = Duration::from_millis(200);
        for end in &told {
            let heard: RobotOutcome = old.recv(wait).unwrap().unwrap().parse().unwrap();
            assert_eq!(heard, *end);
        }
        let mut heard = || -> ActProgress { new.recv(wait).unwrap().unwrap().parse().unwrap() };
        let acts: Vec<ActProgress> = told.iter().map(|_| heard()).collect();
        // A reader of the new topic has the same end.
        for (act, end) in acts.iter().zip(&told) {
            assert_eq!(act.end().as_ref(), Some(end));
        }
        let (first, second) = (&acts[0], &acts[1]);
        assert_eq!(
            (first.id.as_str(), first.status, first.began, first.task),
            ("a-1", ActStatus::Done, true, Some(7))
        );
        assert_eq!(
            (
                second.id.as_str(),
                second.status,
                second.began,
                second.why.as_deref()
            ),
            ("a-2", ActStatus::Stopped, false, Some("held"))
        );
        assert!(new.recv(Duration::from_millis(20)).unwrap().is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
