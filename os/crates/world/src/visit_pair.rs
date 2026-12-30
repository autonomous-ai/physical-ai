//! Count branch only. Compare starts in the same raw look, before either policy filters faces.
//! No link, name, time, image or position leaves the process.
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;

#[derive(Default)]
struct Pass {
    split: bool,
    slots: BTreeMap<String, usize>,
    observations: Vec<Observation>,
    cause: BTreeMap<String, &'static str>,
}

#[derive(Clone, Copy)]
struct Observation {
    near: bool,
    reason: &'static str,
    link: &'static str,
    start: Option<&'static str>,
}

thread_local! {
    static PASS: RefCell<Option<Pass>> = const { RefCell::new(None) };
}

pub(crate) fn pooled() -> bool {
    PASS.with_borrow(|pass| pass.as_ref().is_some_and(|p| !p.split))
}

pub(crate) fn begin(faces: &pai_msgs::Faces) {
    PASS.with_borrow_mut(|pass| {
        let Some(p) = pass else { return };
        p.slots.clear();
        p.cause.clear();
        for f in &faces.faces {
            p.slots.insert(f.id.clone(), p.observations.len());
            p.observations.push(Observation {
                near: f.ymax - f.ymin >= pai_msgs::SOMEONE_TALL,
                reason: "filtered",
                link: "-",
                start: None,
            });
        }
    });
}

/// What the existing matching code said of the link, even when no assignment changed.
pub(crate) fn link(id: &str, turned: &'static str) {
    PASS.with_borrow_mut(|pass| {
        if let Some(p) = pass
            && let Some(&slot) = p.slots.get(id)
        {
            p.observations[slot].link = turned;
        }
    });
}

/// The last assignment in this look, including a correction made for another face.
pub(crate) fn because(id: &str, why: &'static str) {
    PASS.with_borrow_mut(|pass| {
        if let Some(p) = pass {
            p.cause.insert(id.to_owned(), why);
        }
    });
}

pub(crate) fn seen(id: &str, start: Option<&'static str>) {
    PASS.with_borrow_mut(|pass| {
        let Some(p) = pass else { return };
        let obs = &mut p.observations[p.slots[id]];
        obs.start = start;
        obs.reason = p.cause.get(id).copied().unwrap_or("carried");
    });
}

fn compare(a: &[Observation], b: &[Observation]) -> String {
    assert_eq!(a.len(), b.len());
    let mut both = [0; 2];
    let mut counts = BTreeMap::new();
    for (old, new) in a.iter().zip(b) {
        assert_eq!(old.near, new.near);
        let range = if new.near { "near" } else { "far" };
        let key = match (old.start, new.start) {
            (None, None) => continue,
            (Some(_), Some(_)) => {
                both[usize::from(new.near)] += 1;
                continue;
            }
            (Some(kind), None) => (
                range, "pooled", kind, old.reason, new.reason, old.link, new.link,
            ),
            (None, Some(kind)) => (
                range, "split", kind, new.reason, old.reason, new.link, old.link,
            ),
        };
        *counts.entry(key).or_insert(0u64) += 1;
    }
    let [far, near] = both;
    let mut out = format!("Starts on the same observation in both: {near} near, {far} far\n");
    out.push_str("| range | starts only in | start | last assignment there | last assignment opposite | again there | again opposite | count |\n|---|---|---|---|---|---|---|---:|\n");
    for ((range, side, kind, why, other, link, opposite), n) in counts {
        out.push_str(&format!(
            "| {range} | {side} | {kind} | {why} | {other} | {link} | {opposite} | {n} |\n"
        ));
    }
    out
}

/// Run both versions sequentially against one immutable file. Only the face slots span passes.
pub fn paired(mut replay: impl FnMut() -> io::Result<()>) -> io::Result<String> {
    let mut run = |split| {
        crate::why::reset();
        PASS.set(Some(Pass {
            split,
            ..Default::default()
        }));
        let result = replay();
        let pass = PASS.take().unwrap();
        result.map(|()| pass.observations)
    };
    let pooled = run(false)?;
    let before = crate::why::table();
    let split = run(true)?;
    let after = crate::why::table();
    Ok(format!(
        "Pooled\n{before}\nSplit\n{after}\n{}",
        compare(&pooled, &split)
    ))
}
