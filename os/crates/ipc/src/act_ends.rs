//! Where a part tells how its acts go (`act/progress`), and where a program that waits for an act's end
//! hears it.
use pai_bus::{Bus, Message, Publisher, Subscriber};
use pai_msgs::{ActProgress, RobotOutcome};
use std::io;
use std::time::{Duration, Instant};

pub struct ActEnds(Publisher);

impl ActEnds {
    /// The topic declared on `bus` as `source`.
    pub fn on(bus: &Bus, source: &str) -> io::Result<Self> {
        let declared = ActProgress::declaration();
        bus.publisher_declared(ActProgress::TOPIC, &declared, source)
            .map(Self)
    }

    /// Stamped on the bus's own clock, for a scene; whether it can be.
    pub fn stamp_monotonic_clock(&mut self) -> bool {
        self.0.stamp_monotonic_clock()
    }

    /// An act that waits or started.
    pub fn goes_on(&mut self, act: &ActProgress) -> io::Result<()> {
        self.0.publish_json(act.at_us, act).map(drop)
    }

    /// An act's end.
    pub fn tell(&mut self, at_us: u64, end: &RobotOutcome) -> io::Result<()> {
        self.tell_for(at_us, end, None)
    }

    /// [`Self::tell`], for an act of the work `task`.
    pub fn tell_for(
        &mut self,
        at_us: u64,
        end: &RobotOutcome,
        task: Option<u64>,
    ) -> io::Result<()> {
        let act = ActProgress {
            task,
            ..ActProgress::of(end)
        };
        self.0.publish_json(at_us, &act).map(drop)
    }
}

/// The ends on `act/progress`, without what waits or only started.
pub struct Ends(Subscriber);

impl Ends {
    pub fn on(bus: &Bus, name: &str) -> io::Result<Self> {
        bus.subscribe_typed(ActProgress::TOPIC, name, ActProgress::TYPE)
            .map(Self)
    }

    /// The next end within `wait`, its message holding it as a [`RobotOutcome`]. What is no act's word is
    /// passed over.
    pub fn recv(&mut self, wait: Duration) -> io::Result<Option<Message>> {
        let until = Instant::now() + wait;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let Some(mut message) = self.0.recv(left)? else {
                return Ok(None);
            };
            let act = message.parse::<ActProgress>().ok();
            if let Some(end) = act.and_then(|act| act.end()) {
                message.payload = serde_json::to_vec(&end)?;
                return Ok(Some(message));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{ActStatus, Actor, Went};

    /// An end comes out as it went in, whoever did it, and what only started isn't one.
    #[test]
    fn an_end_is_heard_as_it_was_told_whoever_did_it() {
        let root = std::env::temp_dir().join(format!("act-ends-{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut acts = bus.subscribe(ActProgress::TOPIC, "test").unwrap();
        let mut heard = Ends::on(&bus, "test_ends").unwrap();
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
            end(Actor::Apps, "a-5", Went::Did, None),
        ];
        let begins = ActProgress::started(("a-1", None), Actor::Body, "move.nod".to_owned(), 80, 0);
        ends.goes_on(&begins).unwrap();
        for (n, end) in told.iter().enumerate() {
            ends.tell_for(90, end, (n == 0).then_some(7)).unwrap();
        }
        let wait = Duration::from_millis(200);
        for end in &told {
            let heard: RobotOutcome = heard.recv(wait).unwrap().unwrap().parse().unwrap();
            assert_eq!(heard, *end);
        }
        assert!(heard.recv(Duration::from_millis(20)).unwrap().is_none());
        let mut next = || -> ActProgress { acts.recv(wait).unwrap().unwrap().parse().unwrap() };
        assert_eq!(next(), begins);
        let (first, second) = (next(), next());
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
        let _ = std::fs::remove_dir_all(&root);
    }
}
