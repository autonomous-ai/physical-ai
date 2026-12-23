//! A pause said over the lamp's words (the brain v3 plan's piece F, #12464):
//! `pai-call` judges the line one (`call/verdict`'s `kind: "pause"`, contract
//! 0.56) and the coordinator cuts the speech at once ([`PauseIn`]). That is all
//! the voice does: `pai-mind` holds what it was saying, and decides at the
//! next line whether to go on with it.
use std::{
    io,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

use pai_bus::Bus;
use pai_msgs::{CallKind, CallVerdict};

/// A verdict older than this when read is not acted on: `call/verdict` is
/// kept, so a voice that starts late reads an old one.
const FRESH_US: u64 = 1_000_000;
/// How often the bus is looked at.
const LOOK_EVERY_US: u64 = 20_000;
/// The reader's name on the bus.
const SUBSCRIBER: &str = "voice_pause";

/// When the coordinator last cut the lamp's speech for a pause, on the host's
/// monotonic clock.
#[cfg(not(test))]
static CUT_AT_US: AtomicU64 = AtomicU64::new(0);
// A test's own: the suite's other tests run beside it in one process.
#[cfg(test)]
thread_local! {
    static CUT_AT_US: AtomicU64 = const { AtomicU64::new(0) };
}
/// How long after that cut the line that asked for it is still being read.
const ITS_LINE_WITHIN_US: u64 = 10_000_000;

#[cfg(not(test))]
fn on_cut_at<T>(with: impl FnOnce(&AtomicU64) -> T) -> T {
    with(&CUT_AT_US)
}
#[cfg(test)]
fn on_cut_at<T>(with: impl FnOnce(&AtomicU64) -> T) -> T {
    CUT_AT_US.with(with)
}

/// The lamp's speech was cut for a pause at `now_us`.
pub fn cut_at(now_us: u64) {
    on_cut_at(|at| at.store(now_us, Ordering::Relaxed));
}

/// Whether a pause cut the lamp's speech just before `now_us`: the line that
/// asked for it is no stop, so the voice answers it with no fixed line.
pub fn just_cut(now_us: u64) -> bool {
    let at = on_cut_at(|at| at.load(Ordering::Relaxed));
    at > 0 && now_us.saturating_sub(at) <= ITS_LINE_WITHIN_US
}

/// `call/verdict`, read for a pause.
pub struct PauseIn {
    verdicts: pai_bus::Subscriber,
    looked_at_us: Option<u64>,
    /// When the pause last taken was said: each is acted on once.
    taken_at_us: u64,
}

impl PauseIn {
    pub fn on(root: &Path) -> io::Result<Self> {
        let bus = Bus::new(root)?;
        #[cfg(target_os = "linux")]
        let verdicts = bus.subscribe_from(
            CallVerdict::TOPIC,
            SUBSCRIBER,
            CallVerdict::TYPE,
            CallVerdict::WRITERS,
        )?;
        // Off Linux no sender is named, so a writer list would take nothing.
        #[cfg(not(target_os = "linux"))]
        let verdicts = bus.subscribe_typed(CallVerdict::TOPIC, SUBSCRIBER, CallVerdict::TYPE)?;
        Ok(Self {
            verdicts,
            looked_at_us: None,
            taken_at_us: 0,
        })
    }

    /// The reader, if the bus is switched on and can be used; without it
    /// nothing is a pause.
    pub fn from_environment() -> Option<Self> {
        if pai_env::var(crate::bus_out::ENVIRONMENT).ok().as_deref() != Some("on") {
            return None;
        }
        let root = pai_env::var_os(pai_bus::ROOT_VARIABLE)
            .filter(|root| !root.is_empty())
            .unwrap_or_else(|| pai_bus::DEFAULT_ROOT.into());
        Self::on(Path::new(&root))
            .inspect_err(|error| {
                eprintln!("pai-voice: a pause is not taken from the bus: {error}");
            })
            .ok()
    }

    /// Whether a new pause came, said within [`FRESH_US`] of `now_us`. Never
    /// waits, and looks at the bus at most every 20 ms.
    pub fn asked(&mut self, now_us: u64) -> bool {
        if self
            .looked_at_us
            .is_some_and(|at| now_us.saturating_sub(at) < LOOK_EVERY_US)
        {
            return false;
        }
        self.looked_at_us = Some(now_us);
        let mut asked = false;
        for _ in 0..8 {
            let Ok(Some(message)) = self.verdicts.recv(Duration::ZERO) else {
                break;
            };
            if let Ok(verdict) = message.parse::<CallVerdict>()
                && verdict.kind == Some(CallKind::Pause)
                && verdict.at_us > self.taken_at_us
                && now_us.saturating_sub(verdict.at_us) < FRESH_US
            {
                self.taken_at_us = verdict.at_us;
                asked = true;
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
            };
            call.publish_json(at_us, &verdict).unwrap();
        };
        assert!(!pauses.asked(1_000_000), "none said");
        said(2_000_000, Some(CallKind::Stop));
        said(2_000_001, Some(CallKind::Start));
        said(2_000_002, None);
        assert!(!pauses.asked(2_100_000), "no pause among them");
        said(3_000_000, Some(CallKind::Pause));
        assert!(pauses.asked(3_050_000));
        said(3_000_000, Some(CallKind::Pause));
        assert!(!pauses.asked(3_100_000), "the same one said again");
        said(4_000_000, Some(CallKind::Pause));
        assert!(!pauses.asked(5_000_000), "a second old");
        let _ = std::fs::remove_dir_all(&root);
    }
}
