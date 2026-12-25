//! The words a due reminder is said by. This grants no input or output permits.
use super::ReminderDeferral;

/// Whether a due item's `text`, and the others said with it, can be said.
pub(super) fn checked(text: &str, also: &[String]) -> Result<(), ReminderDeferral> {
    let invalid = |text: &str| {
        text.trim().is_empty() || text.len() > 300 || text.chars().any(char::is_control)
    };
    if invalid(text) || also.len() > crate::reminders::MAX_JOINED || also.iter().any(|t| invalid(t))
    {
        return Err(ReminderDeferral::Invalid);
    }
    Ok(())
}

/// Whether a due item is said as due now: alone (nothing joined), not
/// again, and on time (its lateness known, and under [`ON_TIME_MS`] when
/// late).
pub(super) fn plain(also: &[String], late: bool, late_by_ms: Option<u64>, again: bool) -> bool {
    also.is_empty() && !again && late_by_ms.is_some_and(|ms| !late || ms < ON_TIME_MS)
}

/// Late by less than this, a due item is said as on time: a creature does
/// not count seconds (the first builder, 2026-10-16: a five-minute timer
/// was said as "about eleven seconds late").
const ON_TIME_MS: u64 = 3 * 60_000;
