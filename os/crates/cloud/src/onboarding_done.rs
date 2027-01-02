//! The app told once that the lamp's first talk is over (#5812, the design on
//! #1711; contract 0.212): one unasked `data` reply on `fd_channel`, kind
//! [`KIND`], data `{"at": <unix ms>}`, as `harness.sign_in.state` is pushed.
//! `at` is when the talk ended (`pai_msgs::SetupMeeting::ended_ms`, gone with a
//! factory reset) and the app's dedupe key.
//!
//! Read off `setup/meeting` every [`EVERY`], sent
//! only while connected, kept until the broker's ack (sent again on the next
//! connection otherwise), and once acked written to [`FILE`] in pai-cloud's
//! state folder, so a restart never sends it again. No date (a talk not
//! over) sends nothing. A lamp set up before 0.212 says no `setup/meeting`: its
//! date is the one kept here ([`acked_at`]). Off unless
//! [`ENVIRONMENT`] is `on`, as the product's unit sets it (the lead's call,
//! 9 Nov); `system.info` then says `onboarding_done_supported`.
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The kind the app opens Skills on, once per `(device id, at)`.
pub const KIND: &str = "onboarding.done";

/// The file, in `STATE_DIRECTORY`, that holds the `at` the broker acked.
pub const FILE: &str = "onboarding-done";

/// How often it is looked at.
pub const EVERY: Duration = Duration::from_secs(1);

/// [`FILE`]'s path while the switch is on, set once at start ([`switch`]).
static KEPT_IN: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Turns it on, kept in `file`, or off (`None`): pai-cloud's start, with
/// the switch on and a state folder.
pub fn switch(file: Option<PathBuf>) {
    *KEPT_IN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = file;
}

/// [`switch`]'s setting: where the acked date is kept, while it is on.
pub fn kept_in() -> Option<PathBuf> {
    KEPT_IN
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone()
}

/// The date the broker acked, kept in `file`.
pub fn acked_at(file: &std::path::Path) -> Option<u64> {
    std::fs::read_to_string(file).ok()?.trim().parse().ok()
}

/// The reply's `data`.
pub fn data(at: u64) -> Value {
    json!({ "at": at })
}

/// What was told of the talk's end: the date acked (from [`FILE`] at the
/// start), and the one handed to the client and not yet acked.
pub struct Done {
    file: PathBuf,
    sent: Option<u64>,
    flying: Option<u64>,
    looked: Option<Instant>,
}

impl Done {
    pub fn new(file: PathBuf) -> Self {
        let sent = acked_at(&file);
        Self {
            file,
            sent,
            flying: None,
            looked: None,
        }
    }

    /// The date to send now, if one is known that the broker has neither
    /// acked nor holds: `read` gives it, at most every
    /// [`EVERY`].
    pub fn due(&mut self, now: Instant, read: impl FnOnce() -> Option<u64>) -> Option<u64> {
        if self.looked.is_some_and(|looked| now < looked + EVERY) {
            return None;
        }
        self.looked = Some(now);
        read().filter(|at| self.sent != Some(*at) && self.flying != Some(*at))
    }

    /// `at` was handed to the client.
    pub fn handed(&mut self, at: u64) {
        self.flying = Some(at);
    }

    /// The broker acked `at`: kept in [`FILE`]. The journal's line.
    pub fn acked(&mut self, at: u64) -> String {
        if self.flying == Some(at) {
            self.flying = None;
        }
        self.sent = Some(at);
        match std::fs::write(&self.file, at.to_string()) {
            Ok(()) => format!("{KIND}: acked by the broker, at {at} kept"),
            Err(error) => format!(
                "{KIND}: acked by the broker, at {at} not kept ({}): said again after a restart",
                error.kind()
            ),
        }
    }

    /// The connection went before the ack: sent again on the next one.
    pub fn lost(&mut self) {
        self.flying = None;
        self.looked = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_due_until_acked_and_again_after_a_loss() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        let mut done = Done::new(file.clone());
        let t = Instant::now();
        assert_eq!(data(9), json!({"at": 9}));
        assert_eq!(acked_at(&file), None);
        assert_eq!(done.due(t, || None), None);
        assert_eq!(done.due(t + EVERY, || Some(7)), Some(7));
        // Looked at no more often than every second.
        assert_eq!(done.due(t + EVERY, || Some(7)), None);
        done.handed(7);
        assert_eq!(done.due(t + 2 * EVERY, || Some(7)), None);
        done.lost();
        assert_eq!(done.due(t + 2 * EVERY, || Some(7)), Some(7));
        done.handed(7);
        assert!(done.acked(7).contains("kept"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "7");
        assert_eq!(done.due(t + 3 * EVERY, || Some(7)), None);
        // A restart reads it back; a new setup's date is sent.
        assert_eq!(acked_at(&file), Some(7));
        let mut again = Done::new(file);
        assert_eq!(again.due(t, || Some(7)), None);
        assert_eq!(again.due(t + EVERY, || Some(8)), Some(8));
    }
}
