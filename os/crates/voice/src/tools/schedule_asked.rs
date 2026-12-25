//! Words that plainly ask for a timer or a reminder: `skill_named` reads
//! them to tell an ask from a skill's name.

/// The plain asks, at a sentence's start, and whether each is a timer's,
/// which may take its length with "for" ("a timer for ten minutes"); a
/// reminder's takes it only with "in", so "remind me to exercise for ten
/// minutes" says what to do, not when (reviewer-two's P2 on `50e0a193b`).
pub(crate) const ASKS: &[(&[&str], bool)] = &[
    (&["remind", "me"], false),
    (&["set", "a", "timer"], true),
    (&["set", "a", "reminder"], false),
    (&["set", "an", "alarm"], false),
    (&["start", "a", "timer"], true),
    (&["timer", "for"], true),
    (&["wake", "me"], false),
];
