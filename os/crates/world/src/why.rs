//! For a count alone, in no build: what became of each "here before" the eyes said (`again`), and by which place in `view.rs` it was turned down.
use crate::view::STAY_US;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

type Visit = Option<(String, u64, u64)>;

#[derive(Default)]
struct Told {
    pairs: BTreeSet<(String, String)>,
    counts: BTreeMap<(bool, &'static str, &'static str), u32>,
    visits: BTreeSet<(String, u64)>,
    begun: [u32; 2],
    /// Of these, those whose very face stood in another visit in the look before: with the same beginning, so that it has another name alone, or with another one.
    renamed: [u32; 2],
    moved: [u32; 2],
    stands: BTreeMap<String, (String, u64)>,
}

static TOLD: Mutex<Option<Told>> = Mutex::new(None);

/// `id` was `was` before, whose visit was `lost`; right after that word it was told under `then`, and after the look, with each `unlike` in it, under `now`. The
/// first time only: the eyes say it again in each look.
pub(crate) fn told(
    (id, was): (&str, &str),
    (lost, then, now): (Visit, Visit, Visit),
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
    let (lost, then, now) = (visit(&lost), visit(&then), visit(&now));
    // Only where both are there: two faces that are nobody by the eyes' own bar have no visit, and that's none in common (Learn).
    let what = match (&lost, &now) {
        (None, _) => "the old number is not kept",
        (_, None) => "the new face is nobody by the eyes' own bar",
        _ if now != then => "taken away in the same look by `unlike`",
        _ if now == lost => "one visit",
        // The same person by the world, whose visit had begun anew since that number (Mirror PM, Learn).
        (Some((a, _)), Some((b, _))) if a == b && turned == "told as them already" => {
            "told as them, and their visit had begun anew before this look"
        }
        _ => turned,
    };
    *all.counts.entry((near, when, what)).or_default() += 1;
}

pub(crate) fn reset() {
    *TOLD.lock().unwrap_or_else(|held| held.into_inner()) = None;
}

/// Each visit that a face of the look is told under, near or not as it began.
pub(crate) fn visit(id: &str, visit: Visit, near: bool) {
    let mut held = TOLD.lock().unwrap_or_else(|held| held.into_inner());
    let all = held.get_or_insert_default();
    let Some((track, since, _)) = visit else {
        return;
    };
    let stood = all.stands.insert(id.to_owned(), (track.clone(), since));
    if !all.visits.insert((track, since)) {
        crate::visit_pair::seen(id, None);
        return;
    }
    crate::visit_pair::seen(
        id,
        Some(match stood {
            Some((_, before)) if before == since => "rename",
            Some(_) => "different beginning",
            None => "first for id",
        }),
    );
    let near = usize::from(near);
    all.begun[near] += 1;
    match stood {
        Some((_, before)) if before == since => all.renamed[near] += 1,
        Some(_) => all.moved[near] += 1,
        None => {}
    }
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
    let [far, near] = held.as_ref().map_or([0; 2], |all| all.begun);
    text.push_str(&format!("\nVisits begun in all: {near} near, {far} far\n"));
    for (says, of) in [
        (
            "the same face with the same beginning, under another name",
            held.as_ref().map(|all| all.renamed),
        ),
        (
            "the same face with another beginning",
            held.as_ref().map(|all| all.moved),
        ),
    ] {
        let [far, near] = of.unwrap_or_default();
        text.push_str(&format!("- of these {says}: {near} near, {far} far\n"));
    }
    text
}
