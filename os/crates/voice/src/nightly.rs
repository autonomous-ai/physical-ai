//! Whether a recall is told a person's weekly chapters (`docs/memory-days.md`, "Weekly chapters").
//! The night that writes them is `pai-learn`'s (contract 0.295).
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the lamp has its nights: `on` only.
pub const ENVIRONMENT: &str = "PAI_MEMORY_NIGHTLY";
/// Weekly chapters (B2): `on` only, and only with [`ENVIRONMENT`] on. A
/// recall of a known person's naming a day or span is told their chapters of
/// it ([`chapters_on`]).
pub const CHAPTERS_ENVIRONMENT: &str = "PAI_MEMORY_WEEKLY_CHAPTERS";

static CHAPTERS: AtomicBool = AtomicBool::new(false);

/// Whether a recall is told chapters: [`CHAPTERS_ENVIRONMENT`] and
/// [`ENVIRONMENT`] both `on` when the voice started. Off, one load.
pub fn chapters_on() -> bool {
    CHAPTERS.load(Ordering::Relaxed)
}

/// Reads both switches. Only ever switches it on, never off.
pub fn chapters_from_environment() {
    let on = |name: &str| pai_env::var(name).ok().as_deref() == Some("on");
    if on(ENVIRONMENT) && on(CHAPTERS_ENVIRONMENT) {
        CHAPTERS.store(true, Ordering::Relaxed);
    }
}
