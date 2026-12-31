//! A person's stop (on `act/request` since contract 0.151, `docs/skills.md`, "Ended by a
//! person's stop"): every run under way when it comes ends, a person's own
//! included. The body and the voice end a move or a line themselves; this is
//! for what only the run holds: a light kept for a while, a pose asked again
//! each second, a show's next frame, and the steps still to come.
//!
//! One thread takes each stop once and counts it; a run remembers the count
//! it began at ([`Stops`]). It is taken from `pai-gate.service` alone. A
//! warning (`gate::WARNINGS`) goes on: a stop is never for safety's acts.
use pai_bus::{Bus, Subscriber};
use pai_msgs::{ActRequest, GateStop};
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// How many stops this program has taken.
static TAKEN: AtomicU64 = AtomicU64::new(0);
/// When the newest of them was asked (`GateStop::said`), 0 before any.
static STOPPED_US: AtomicU64 = AtomicU64::new(0);

/// A person's stop was asked at `at_us`.
pub fn said(at_us: u64) {
    STOPPED_US.fetch_max(at_us, Ordering::Release);
}

/// Whether what a run is for was asked before the newest stop (contract
/// 0.122). Never for one that doesn't say when it was asked.
pub fn asked_before(said_us: Option<u64>) -> bool {
    said_us.is_some_and(|asked| asked < STOPPED_US.load(Ordering::Acquire))
}

/// Which stops count: each once. A writer-checked subscriber never reads the
/// kept value, so one said before this program started never does.
#[derive(Default)]
struct Taker {
    last: Option<String>,
}

impl Taker {
    fn take(&mut self, stop: &GateStop) -> bool {
        if stop.check().is_err() || self.last.as_ref() == Some(&stop.id) {
            return false;
        }
        self.last = Some(stop.id.clone());
        true
    }
}

/// Take the stops said on `bus` from now on, on a thread of its own.
pub fn listen(bus: &Bus) -> io::Result<()> {
    count(
        bus.subscribe_from(
            ActRequest::TOPIC,
            "skills_stop",
            ActRequest::TYPE,
            GateStop::WRITERS,
        )?,
        &TAKEN,
    )
}

/// Counts in `taken` each stop `stops` brings.
fn count(mut stops: Subscriber, taken: &'static AtomicU64) -> io::Result<()> {
    std::thread::Builder::new()
        .name("skills-stop".into())
        .spawn(move || {
            let mut taker = Taker::default();
            loop {
                match stops.recv(Duration::from_secs(60)) {
                    Ok(Some(message)) => {
                        if let Some(stop) = GateStop::read(&message)
                            && taker.take(&stop)
                        {
                            // Before the count: a run that sees the one knows the other.
                            said(stop.said());
                            taken.fetch_add(1, Ordering::Release);
                            eprintln!(
                                "pai-skills: a person's stop: every run asked before it ends"
                            );
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("pai-skills: {} not received: {error}", ActRequest::TOPIC);
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }
            }
        })?;
    Ok(())
}

/// What a run knows of stops: whether one was asked since the run was, or, for
/// a run that doesn't say when it was asked, whether one came since it began.
#[derive(Clone, Copy)]
pub struct Stops {
    said_us: Option<u64>,
    taken: &'static AtomicU64,
    began: u64,
    never: bool,
}

/// Why a run ended, in its Done.
pub const WHY: &str = "a person's stop";

impl Stops {
    /// From now on, for a run of `skill`, asked at `said_us` if that is known.
    pub fn for_run(skill: &str, said_us: Option<u64>) -> Self {
        Self::counted(&TAKEN, crate::gate::warning(skill)).asked_at(said_us)
    }

    /// Any stop from now on, also where it ends nothing: somebody said it.
    pub fn said_since() -> Self {
        Self::counted(&TAKEN, false)
    }

    /// The same, for a run asked at `said_us`.
    pub fn asked_at(self, said_us: Option<u64>) -> Self {
        Self { said_us, ..self }
    }

    /// As [`Self::for_run`], by a count of the caller's own.
    pub fn counted(taken: &'static AtomicU64, never: bool) -> Self {
        Self {
            said_us: None,
            taken,
            began: taken.load(Ordering::Acquire),
            never,
        }
    }

    pub fn came(&self) -> bool {
        !self.never
            && match self.said_us {
                Some(_) => asked_before(self.said_us),
                None => self.taken.load(Ordering::Acquire) != self.began,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::StopBy;

    #[test]
    fn a_stop_counts_once() {
        let stop = |id: &str| GateStop {
            id: id.into(),
            by: StopBy::Said,
            at_us: 10_000_000,
            said_us: None,
        };
        let mut taker = Taker::default();
        assert!(taker.take(&stop("line-1")));
        assert!(!taker.take(&stop("line-1")));
        assert!(taker.take(&stop("line-2")));
        assert!(!taker.take(&stop("")));
    }

    /// Through the bus: `pai-gate`'s stop ends the run, another program's
    /// does not.
    #[test]
    fn a_stop_counts_from_the_gate_alone() {
        use std::sync::{Arc, atomic::AtomicBool};
        static COUNT: AtomicU64 = AtomicU64::new(0);
        // As root here, the one name a Mac can take: checked by unit.
        const AS_ROOT: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-gate.service", "root")];
        let dir = tempfile::Builder::new()
            .prefix("st")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let gate = Arc::new(AtomicBool::new(false));
        let naming = Arc::clone(&gate);
        let stops = bus
            .subscribe_from_naming(
                ActRequest::TOPIC,
                "skills_stop",
                ActRequest::TYPE,
                AS_ROOT,
                Box::new(move |_| {
                    let unit = if naming.load(Ordering::Acquire) {
                        "pai-gate.service"
                    } else {
                        "pai-eyes.service"
                    };
                    Some(pai_bus::caller::Caller {
                        pid: std::process::id(),
                        uid: 0,
                        unit: Some(unit.to_owned()),
                    })
                }),
            )
            .unwrap();
        count(stops, &COUNT).unwrap();
        let run = Stops::counted(&COUNT, false);
        let mut out = bus
            .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), "gate")
            .unwrap();
        let mut say = |id: &str| {
            let stop = GateStop {
                id: id.into(),
                by: StopBy::Said,
                at_us: 7,
                said_us: None,
            };
            out.publish_json(7, &stop.asks()).unwrap();
        };
        say("line-1");
        std::thread::sleep(Duration::from_millis(300));
        assert!(!run.came());
        gate.store(true, Ordering::Release);
        say("line-2");
        for _ in 0..100 {
            if run.came() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the gate's stop never ended the run");
    }

    #[test]
    fn a_run_ends_on_a_stop_after_it_began_and_a_warning_never() {
        static COUNT: AtomicU64 = AtomicU64::new(4);
        let run = Stops::counted(&COUNT, false);
        let warning = Stops::counted(&COUNT, true);
        assert!(!run.came());
        COUNT.fetch_add(1, Ordering::Release);
        assert!(run.came() && !warning.came());
        assert!(!Stops::counted(&COUNT, false).came());
    }
}
