//! The person's mute asked of the gate (`gate/mute`,
//! `docs/brain-v3-contract.md`, "A person's mute, and what the senses may
//! take"): the voice's hand controls still decide every mute as before (the
//! button, a hand's sleep, a tap's lift, a spoken "go to sleep", the app's
//! clear, a paired computer's hold), and each change is asked of `pai-gate`,
//! which keeps it before it answers.
//!
//! - **A start never lifts.** The first mute the voice reads after it starts
//!   is asked only if it is a mute; a lift is asked only for a change seen
//!   while this voice runs. So no restart, update or start ever undoes a
//!   mute the gate keeps.
//! - **Never dropped.** A change not answered `kept: true` is kept and asked
//!   again every [`RETRY_EVERY`], the newest replacing an older one: kill the
//!   gate, press mute, start the gate, and the lamp stays muted.
//! - **Off the voice's paths.** The asks run on a thread of their own, so a
//!   slow gate or disk never holds the hand controls' reads or the audio.
use pai_bus::{Bus, service::Client};
use pai_msgs::{GateMute, GateMuteBy, GateMuteKept, VoiceMute};
use std::{
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

/// A change not answered `kept: true` is asked again this often.
pub const RETRY_EVERY: Duration = Duration::from_secs(1);
/// How long one ask waits for its answer: the gate syncs before it answers,
/// and an SD card's sync can take hundreds of milliseconds.
pub const ASK_WAITS: Duration = Duration::from_secs(2);

/// The ask for the voice's mute as `voice/mute` says it: a paired computer's
/// hold is a mute too, and the voice is who asks.
pub fn ask_for(said: &VoiceMute) -> GateMute {
    GateMute {
        muted: said.muted,
        reason: said.reason.filter(|_| said.muted),
        muted_by: said.muted_by.filter(|_| said.muted),
        by: GateMuteBy::Voice,
    }
}

/// The same mute, as the gate keeps it: what shuts the senses and why.
fn same(one: &GateMute, other: &GateMute) -> bool {
    (one.muted, one.reason, one.muted_by) == (other.muted, other.reason, other.muted_by)
}

/// What is owed to the gate.
#[derive(Debug, Default)]
pub struct Asks {
    /// The voice's mute as last seen.
    seen: Option<GateMute>,
    /// A change not yet answered `kept: true`, and when it was last asked.
    owed: Option<(GateMute, Option<Instant>)>,
}

impl Asks {
    /// The voice's mute as it is now.
    pub fn seen(&mut self, now: GateMute) {
        let changed = match &self.seen {
            // The first after a start: a mute is asked again, a lift never.
            None => now.muted,
            Some(was) => !same(was, &now),
        };
        if changed {
            self.owed = Some((now.clone(), None));
        }
        self.seen = Some(now);
    }

    /// The ask due at `at`, if one is: a change never asked, or one asked
    /// [`RETRY_EVERY`] ago and not yet kept.
    pub fn due(&self, at: Instant) -> Option<&GateMute> {
        match &self.owed {
            Some((ask, None)) => Some(ask),
            Some((ask, Some(asked))) if at.duration_since(*asked) >= RETRY_EVERY => Some(ask),
            _ => None,
        }
    }

    /// `asked` was asked at `at`, and the gate answered `answer`. Kept, and
    /// still the newest, it is owed no more.
    pub fn answered(
        &mut self,
        asked: &GateMute,
        at: Instant,
        answer: &Result<GateMuteKept, String>,
    ) {
        let Some((owed, when)) = &mut self.owed else {
            return;
        };
        if !same(owed, asked) {
            return;
        }
        match answer {
            Ok(kept) if kept.kept && kept.muted == asked.muted => self.owed = None,
            _ => *when = Some(at),
        }
    }

    /// Whether a change is waiting to be kept.
    pub fn owing(&self) -> bool {
        self.owed.is_some()
    }
}

/// Each ask's call id, unique across this process's asks.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// One ask of the gate on the bus at `root`: its answer, or why none.
/// `keep` false gives the wait up at once (the voice stopping).
pub fn ask(
    client: &mut Option<Client>,
    root: &Path,
    asked: &GateMute,
    keep: &dyn Fn() -> bool,
) -> Result<GateMuteKept, String> {
    if client.is_none() {
        let bus = Bus::new(root).map_err(|error| error.to_string())?;
        *client = Some(
            Client::new_private_from(
                &bus,
                GateMute::NAME,
                GateMute::STEM,
                "voice",
                GateMute::SERVER,
            )
            .map_err(|error| error.to_string())?,
        );
    }
    let Some(calls) = client.as_mut() else {
        return Err("no client".into());
    };
    let body = serde_json::to_value(asked).map_err(|error| error.to_string())?;
    let id = format!(
        "voice-mute-{}-{}",
        std::process::id(),
        ASKED.fetch_add(1, Ordering::Relaxed)
    );
    match calls.call_while(&id, &body, ASK_WAITS, keep) {
        Ok(answer) => serde_json::from_value(answer).map_err(|error| error.to_string()),
        Err(error) => {
            // A broken client is made again at the next ask.
            *client = None;
            Err(error.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{MuteReason, MutedBy};

    fn said(muted: bool, sleep: bool) -> VoiceMute {
        let by = if sleep {
            MutedBy::Sleep
        } else {
            MutedBy::Button
        };
        VoiceMute {
            muted,
            reason: (muted && sleep).then_some(MuteReason::Sleep),
            muted_by: muted.then_some(by),
            control: false,
            hears_name: false,
        }
    }

    fn kept(muted: bool) -> Result<GateMuteKept, String> {
        Ok(GateMuteKept { muted, kept: true })
    }

    /// A start never lifts: the first mute seen is asked only if it is a
    /// mute; a lift is asked only for a change seen since.
    #[test]
    fn a_start_never_asks_a_lift() {
        let at = Instant::now();
        let mut open = Asks::default();
        open.seen(ask_for(&said(false, false)));
        assert!(open.due(at).is_none(), "a start asked a lift");
        open.seen(ask_for(&said(false, false)));
        assert!(open.due(at).is_none(), "the same is no change");
        let mut muted = Asks::default();
        muted.seen(ask_for(&said(true, false)));
        assert!(
            muted.due(at).is_some_and(|ask| ask.muted),
            "a start's mute is asked again"
        );
        muted.answered(&ask_for(&said(true, false)), at, &kept(true));
        // A person's lift, seen while it runs.
        muted.seen(ask_for(&said(false, false)));
        let lift = muted.due(at).cloned().expect("the lift is asked");
        assert!(!lift.muted);
        assert!(lift.reason.is_none() && lift.muted_by.is_none());
        assert!(lift.check().is_ok());
    }

    /// Never dropped: refused or unanswered, a change is asked again after
    /// RETRY_EVERY, and a newer change replaces it; only a kept answer to the
    /// newest ends it.
    #[test]
    fn a_change_is_asked_again_until_kept() {
        let at = Instant::now();
        let mut asks = Asks::default();
        asks.seen(ask_for(&said(false, false)));
        asks.seen(ask_for(&said(true, false)));
        let mute = asks.due(at).cloned().expect("asked");
        asks.answered(&mute, at, &Err("the gate is down".into()));
        assert!(asks.due(at).is_none(), "not again at once");
        assert!(asks.due(at + RETRY_EVERY).is_some(), "again after a second");
        // A sleep comes before the mute is kept: the sleep is owed now.
        asks.seen(ask_for(&said(true, true)));
        let sleep = asks.due(at).cloned().expect("the newest at once");
        assert_eq!(sleep.reason, Some(MuteReason::Sleep));
        // A late answer to the older ask ends nothing.
        asks.answered(&mute, at, &kept(true));
        assert!(asks.owing());
        // An answer that isn't kept ends nothing either.
        let refused = Ok(GateMuteKept {
            muted: true,
            kept: false,
        });
        asks.answered(&sleep, at, &refused);
        assert!(asks.owing());
        asks.answered(&sleep, at, &kept(true));
        assert!(!asks.owing());
    }

    /// A paired computer's hold is a mute too, asked by the voice.
    #[test]
    fn a_computers_hold_is_asked_as_a_mute() {
        let hold = VoiceMute {
            muted: true,
            reason: None,
            muted_by: None,
            control: true,
            hears_name: false,
        };
        let ask = ask_for(&hold);
        assert!(ask.muted && ask.check().is_ok());
        assert_eq!(ask.by, GateMuteBy::Voice);
    }
}
