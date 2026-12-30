//! For a count alone, in no build: what became of each "here before" the eyes said (`again`), and by which place in `view.rs` it was turned down.
use crate::view::STAY_US;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

type Visit = Option<(String, u64, u64)>;

#[derive(Default)]
struct Told {
    pairs: BTreeSet<(String, String)>,
    counts: BTreeMap<(bool, &'static str, &'static str), u32>,
}

static TOLD: Mutex<Option<Told>> = Mutex::new(None);

/// `id` was `was` before, whose visit was `lost`; after the look it is told under `now`. The first time only: the eyes say it again in each look.
pub(crate) fn told(
    id: &str,
    was: &str,
    lost: Visit,
    now: Visit,
    turned: &'static str,
    near: bool,
    at_us: u64,
) {
    let mut held = TOLD.lock().unwrap_or_else(|held| held.into_inner());
    let all = held.get_or_insert_default();
    if !all.pairs.insert((id.to_owned(), was.to_owned())) {
        return;
    }
    let when = match &lost {
        None => "not kept",
        Some((.., seen)) if at_us.saturating_sub(*seen) >= STAY_US => "last seen over a minute ago",
        Some(_) => "seen within the minute",
    };
    let visit = |visit: &Visit| {
        visit
            .as_ref()
            .map(|(track, since, _)| (track.clone(), *since))
    };
    let what = match (visit(&lost) == visit(&now), turned) {
        (true, _) => "one visit",
        (false, "gone on with" | "told as them already") => {
            "gone on with, and taken away in the same look by `unlike`"
        }
        (false, turned) => turned,
    };
    *all.counts.entry((near, when, what)).or_default() += 1;
}

/// The table, counts alone.
pub fn table() -> String {
    let held = TOLD.lock().unwrap_or_else(|held| held.into_inner());
    let mut text =
        "| the face | the visit it named | what became of it | |\n|---|---|---|---:|\n".to_owned();
    for ((near, when, what), n) in held.iter().flat_map(|all| &all.counts) {
        let near = if *near { "near" } else { "far" };
        text.push_str(&format!("| {near} | {when} | {what} | {n} |\n"));
    }
    text
}
