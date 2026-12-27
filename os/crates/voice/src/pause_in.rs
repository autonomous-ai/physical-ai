//! A pause said over the lamp's words (the brain v3 plan's piece F, #12464):
//! `pai-call` judges the line one (`call/verdict`'s `kind: "pause"`, contract
//! 0.56), or `pai-gate` holds the lamp for a word that may be a stop
//! (`gate/hold`'s `maybe_stop`, contract 0.308), and the coordinator cuts the
//! speech at once ([`PauseIn`]). That is all
//! the voice does: `pai-mind` holds what it was saying, and decides at the
//! next line whether to go on with it. A stop said is cut in the same place,
//! from `pai-gate` (`act/request`, contract 0.151), so one that only `pai-call`
//! hears ends the speech too; a press the voice reads itself.
use std::{
    io,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use pai_body::gate_hold_in::Holds;
use pai_bus::Bus;
use pai_msgs::{ActRequest, CallKind, CallVerdict, GateHold, GateStop, StopBy};

/// A verdict older than this when read is not acted on: `call/verdict` is
/// kept, so a voice that starts late reads an old one.
const FRESH_US: u64 = 1_000_000;
/// How often the bus is looked at.
const LOOK_EVERY_US: u64 = 20_000;
/// The reader's name on the bus.
const SUBSCRIBER: &str = "voice_pause";

/// When `pai-call`'s last pause came, on the host's monotonic clock.
#[cfg(not(test))]
static JUDGED_AT_US: AtomicU64 = AtomicU64::new(0);
// A test's own: the suite's other tests run beside it in one process.
#[cfg(test)]
thread_local! {
    static JUDGED_AT_US: AtomicU64 = const { AtomicU64::new(0) };
}

#[cfg(not(test))]
fn on_judged_at<T>(with: impl FnOnce(&AtomicU64) -> T) -> T {
    with(&JUDGED_AT_US)
}
#[cfg(test)]
fn on_judged_at<T>(with: impl FnOnce(&AtomicU64) -> T) -> T {
    JUDGED_AT_US.with(with)
}

/// A pause came at `now_us`.
pub fn judged_at(now_us: u64) {
    on_judged_at(|at| at.store(now_us, Ordering::Relaxed));
}

/// What was asked of the lamp's speech since the last look.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    pub pause: bool,
    /// The pause is `pai-gate`'s, for a word heard by its sound (`pai-stop`):
    /// no line may have it yet.
    pub by_its_sound: bool,
    pub stop: Option<GateStop>,
    /// `pai-act` is gone, and nobody else can end what the lamp is saying.
    pub act_left: bool,
}

/// Whether `stop` ends the answer to `line`, begun at `began_us` when that is
/// known: all of them but the answer to the line it was asked in ("Stop, what
/// time is it?" is answered), and to one said after it (contract 0.122).
pub fn ends_answer(stop: &GateStop, line: Option<&str>, began_us: Option<u64>) -> bool {
    line != Some(stop.id.as_str()) && began_us.is_none_or(|began| began < stop.said())
}

/// `call/verdict` and `gate/hold`, read for a pause, a person's stop on `act/request`, and
/// whether `pai-act` is there.
pub struct PauseIn {
    act: pai_body::act_in::ActIn,
    verdicts: pai_bus::Subscriber,
    stops: pai_bus::Subscriber,
    hold: pai_bus::Subscriber,
    holds: Holds,
    /// Whether it held for a word that may be a stop at the last look.
    maybe_stop: bool,
    /// The stop last taken: each is acted on once.
    stopped: String,
    looked_at_us: Option<u64>,
    /// When the pause last taken was said: each is acted on once.
    taken_at_us: u64,
}

impl PauseIn {
    pub fn on(root: &Path) -> io::Result<Self> {
        let bus = Bus::new(root)?;
        #[cfg(all(target_os = "linux", not(test)))]
        let verdicts = bus.subscribe_from(
            CallVerdict::TOPIC,
            SUBSCRIBER,
            CallVerdict::TYPE,
            CallVerdict::WRITERS,
        )?;
        #[cfg(all(target_os = "linux", not(test)))]
        let stops = bus.subscribe_from(
            ActRequest::TOPIC,
            SUBSCRIBER,
            ActRequest::TYPE,
            GateStop::WRITERS,
        )?;
        #[cfg(all(target_os = "linux", not(test)))]
        let hold = bus.subscribe_from(
            GateHold::TOPIC,
            SUBSCRIBER,
            GateHold::TYPE,
            GateStop::WRITERS,
        )?;
        // Off Linux no sender is named, and a test on Linux is neither
        // program, so a writer list would take nothing.
        #[cfg(not(all(target_os = "linux", not(test))))]
        let verdicts = bus.subscribe_typed(CallVerdict::TOPIC, SUBSCRIBER, CallVerdict::TYPE)?;
        #[cfg(not(all(target_os = "linux", not(test))))]
        let stops = bus.subscribe_typed(ActRequest::TOPIC, SUBSCRIBER, ActRequest::TYPE)?;
        #[cfg(not(all(target_os = "linux", not(test))))]
        let hold = bus.subscribe_typed(GateHold::TOPIC, SUBSCRIBER, GateHold::TYPE)?;
        Ok(Self {
            act: pai_body::act_in::ActIn::on(bus, None),
            verdicts,
            stops,
            hold,
            holds: Holds::default(),
            maybe_stop: false,
            stopped: String::new(),
            looked_at_us: None,
            taken_at_us: 0,
        })
    }

    /// The reader, if the bus is switched on and can be used; without it
    /// nothing is a pause, and a stop is heard only by the voice itself.
    pub fn from_environment() -> Option<Self> {
        if pai_env::var(crate::bus_out::ENVIRONMENT).ok().as_deref() != Some("on") {
            return None;
        }
        let root = pai_env::var_os(pai_bus::ROOT_VARIABLE)
            .filter(|root| !root.is_empty())
            .unwrap_or_else(|| pai_bus::DEFAULT_ROOT.into());
        Self::on(Path::new(&root))
            .inspect_err(|error| {
                eprintln!(
                    "pai-voice: a pause and the gate's stop are not taken from the bus: {error}"
                );
            })
            .ok()
    }

    /// Whether a new pause came, said within [`FRESH_US`] of `now_us`, and
    /// whether a new stop did, and whether `pai-act` went. Never waits, and
    /// looks at the bus at most every 20 ms.
    pub fn asked(&mut self, now_us: u64) -> Asked {
        if self
            .looked_at_us
            .is_some_and(|at| now_us.saturating_sub(at) < LOOK_EVERY_US)
        {
            return Asked::default();
        }
        self.looked_at_us = Some(now_us);
        let mut asked = Asked {
            act_left: self.act.left(),
            ..Asked::default()
        };
        for _ in 0..8 {
            let Ok(Some(message)) = self.verdicts.recv(Duration::ZERO) else {
                break;
            };
            if let Ok(verdict) = message.parse::<CallVerdict>()
                && verdict.kind == Some(CallKind::Pause)
                && !verdict.settled
                && verdict.at_us > self.taken_at_us
                && now_us.saturating_sub(verdict.at_us) < FRESH_US
            {
                self.taken_at_us = verdict.at_us;
                asked.pause = true;
            }
        }
        for _ in 0..8 {
            let Ok(Some(message)) = self.hold.recv(Duration::ZERO) else {
                break;
            };
            if let Ok(hold) = message.parse::<GateHold>() {
                self.holds.take(&hold, now_us);
            }
        }
        let maybe_stop = self.holds.maybe_stop(now_us);
        asked.by_its_sound = maybe_stop && !self.maybe_stop;
        asked.pause |= asked.by_its_sound;
        self.maybe_stop = maybe_stop;
        for _ in 0..8 {
            let Ok(Some(message)) = self.stops.recv(Duration::ZERO) else {
                break;
            };
            if let Some(stop) = GateStop::read(&message)
                && stop.by == StopBy::Said
                && stop.id != self.stopped
                && stop.fresh(now_us)
            {
                self.stopped.clone_from(&stop.id);
                asked.stop = Some(stop);
            }
        }
        asked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pause is acted on once, only while it is new, and no other kind is.
    #[test]
    fn a_pause_on_the_bus_is_taken_once_while_fresh() {
        let root = Path::new("/tmp").join(format!("vp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut pauses = PauseIn::on(&root).unwrap();
        let mut call = bus
            .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
            .unwrap();
        let mut said = |at_us: u64, kind: Option<CallKind>| {
            let verdict = CallVerdict {
                line: "line-1".into(),
                called: pai_msgs::Called {
                    open: true,
                    why: Some(pai_msgs::CalledWhy::Window),
                },
                score: None,
                waited_ms: 0,
                at_us,
                kind,
                settled: false,
                over: Vec::new(),
                stop_sound: false,
                ended_us: None,
                said_to: None,
                name_confirmed: false,
                seems_for_it: false,
                again: None,
            };
            call.publish_json(at_us, &verdict).unwrap();
        };
        assert!(!pauses.asked(1_000_000).pause, "none said");
        said(2_000_000, Some(CallKind::Stop));
        said(2_000_001, Some(CallKind::Start));
        said(2_000_002, None);
        assert!(!pauses.asked(2_100_000).pause, "no pause among them");
        said(3_000_000, Some(CallKind::Pause));
        assert!(pauses.asked(3_050_000).pause);
        said(3_000_000, Some(CallKind::Pause));
        assert!(!pauses.asked(3_100_000).pause, "the same one said again");
        said(4_000_000, Some(CallKind::Pause));
        assert!(!pauses.asked(5_000_000).pause, "a second old");
        // A word that may be a stop: as the gate begins to hold for it, and not as it says so again.
        let mut holds = bus
            .publisher_declared(GateHold::TOPIC, &GateHold::declaration(), "gate")
            .unwrap();
        let mut held = |why: Option<&str>, at_us: u64| {
            let hold = GateHold {
                scopes: why.iter().map(|_| "move".to_owned()).collect(),
                why: why.map(str::to_owned),
                word_us: None,
                told_to_wait: None,
            };
            holds.publish_json(at_us, &hold).unwrap();
        };
        let maybe = Some(GateHold::MAYBE_STOP);
        for (why, at_us, pause) in [
            (None, 6_000_000, false),
            (maybe, 6_100_000, true),
            (maybe, 7_100_000, false),
            (None, 7_500_000, false),
            (maybe, 8_000_000, true),
        ] {
            held(why, at_us);
            assert_eq!(pauses.asked(at_us + 50_000).pause, pause, "{at_us}");
        }
        // A stop said is taken once while fresh; a press is not taken here.
        let mut gate = bus
            .publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), "gate")
            .unwrap();
        let mut stopped = |id: &str, by: StopBy, at_us: u64| {
            let stop = GateStop {
                id: id.into(),
                by,
                at_us,
                said_us: None,
            };
            gate.publish_json(at_us, &stop.asks()).unwrap();
        };
        stopped("touch-1", StopBy::Touch, 20_000_000);
        assert_eq!(pauses.asked(20_050_000), Asked::default());
        stopped("line-9", StopBy::Said, 21_000_000);
        assert!(pauses.asked(21_050_000).stop.is_some());
        stopped("line-9", StopBy::Said, 21_100_000);
        assert!(pauses.asked(21_150_000).stop.is_none(), "the same one");
        stopped("line-10", StopBy::Said, 22_000_000);
        assert!(pauses.asked(23_000_000).stop.is_none(), "an old one");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The answer that asked for the stop goes on, as does one to a line said
    /// after it; what was being said to an earlier line ends.
    #[test]
    fn a_stop_ends_every_answer_but_its_own_lines_and_later_ones() {
        let stop = GateStop {
            id: "line-2".into(),
            by: StopBy::Said,
            at_us: 12_000_000,
            said_us: Some(10_000_000),
        };
        assert!(!ends_answer(&stop, Some("line-2"), Some(9_000_000)));
        assert!(!ends_answer(&stop, Some("line-3"), Some(11_000_000)));
        assert!(ends_answer(&stop, Some("line-1"), Some(1_000_000)));
        // The lamp's own words answer no line.
        assert!(ends_answer(&stop, None, None));
    }
}
