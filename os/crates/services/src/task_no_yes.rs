//! A skill’s spoken request and the run it belongs to. Neither grants a write.

/// How long after the owner's spoken ask it still counts as asked just
/// now: five minutes.
pub const WITHIN_MS: u64 = 5 * 60 * 1000;

/// The key pai-control puts on a run's call line to `pai-services` when
/// that run was minted for the owner's named ask (#8475, the first
/// builder's P1 on #8550): the run's own id, as the line's `run`. Set by
/// pai-control alone, from the hand-over's word at the mint, never from
/// what the run's script asked.
pub const ASKED_ALOUD_RUN: &str = "asked_aloud_run";
