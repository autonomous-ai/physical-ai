//! When would the small look be asked, by which rule, over films that lie as pictures? No model is asked: a moment is hit if a picture taken while it is to be seen is one that is asked of.
//!
//!     when_it_looks FOLDER...    each FOLDER/pictures/<milliseconds>.jpg, three a second, and FOLDER/moments.txt: a line "from until kind" each, in seconds
//!
//! Prints a line of JSON for each film and rule. The rules are held against the program's own measure (`another::Grey::differs`): of 100 cells, how many show something else than the picture last asked of.
use pai_thought::another::Grey;
use std::path::Path;

/// How long a question takes, in the middle: while one is out no other is asked.
const TAKES_MS: u64 = 1_500;

struct Rule {
    name: &'static str,
    /// Asked again after so long, where anything differs from the last one asked of.
    every_ms: u64,
    /// And already after so long, where so many cells of 100 do.
    sooner: Option<(u64, usize)>,
    /// Behind such a one the next waits its whole time (Look-up, #13270, 31 December).
    never_twice: bool,
}

const RULES: [Rule; 13] = [
    Rule {
        name: "10 s, or 3 s and 10 cells, never twice",
        every_ms: 10_000,
        sooner: Some((3_000, 10)),
        never_twice: true,
    },
    Rule {
        name: "10 s, or 3 s and 20 cells, never twice",
        every_ms: 10_000,
        sooner: Some((3_000, 20)),
        never_twice: true,
    },
    Rule {
        name: "10 s, or 2 s and 50 cells",
        every_ms: 10_000,
        sooner: Some((2_000, 50)),
        never_twice: false,
    },
    Rule {
        name: "as today, 10 s",
        every_ms: 10_000,
        sooner: None,
        never_twice: false,
    },
    Rule {
        name: "5 s",
        every_ms: 5_000,
        sooner: None,
        never_twice: false,
    },
    Rule {
        name: "10 s, or 3 s and 5 cells",
        every_ms: 10_000,
        sooner: Some((3_000, 5)),
        never_twice: false,
    },
    Rule {
        name: "10 s, or 3 s and 10 cells",
        every_ms: 10_000,
        sooner: Some((3_000, 10)),
        never_twice: false,
    },
    Rule {
        name: "10 s, or 3 s and 20 cells",
        every_ms: 10_000,
        sooner: Some((3_000, 20)),
        never_twice: false,
    },
    Rule {
        name: "10 s, or 3 s and 30 cells",
        every_ms: 10_000,
        sooner: Some((3_000, 30)),
        never_twice: false,
    },
    Rule {
        name: "10 s, or 5 s and 10 cells",
        every_ms: 10_000,
        sooner: Some((5_000, 10)),
        never_twice: false,
    },
    Rule {
        name: "10 s, or 3 s and 50 cells",
        every_ms: 10_000,
        sooner: Some((3_000, 50)),
        never_twice: false,
    },
    Rule {
        name: "10 s, or once it's free and 50 cells",
        every_ms: 10_000,
        sooner: Some((0, 50)),
        never_twice: false,
    },
    Rule {
        name: "3 s",
        every_ms: 3_000,
        sooner: None,
        never_twice: false,
    },
];

fn asked(pictures: &[(u64, Grey)], rule: &Rule, starts_ms: u64) -> Vec<u64> {
    let mut out: Vec<u64> = Vec::new();
    let mut last: Option<&Grey> = None;
    let mut was_sooner = false;
    for (at, grey) in pictures {
        let began = out.last().copied();
        // The first picture stands before the film; the turns of ten seconds may lie anywhere in it.
        if began.is_none() && *at < starts_ms {
            last.get_or_insert(grey);
            continue;
        }
        let since = began.map_or(u64::MAX, |began| at - began);
        if since < TAKES_MS {
            continue;
        }
        let cells = last.map_or(100, |last| grey.differs(last));
        let sooner = !(rule.never_twice && was_sooner)
            && rule
                .sooner
                .is_some_and(|(after, least)| since >= after && cells >= least);
        if cells > 0 && (since >= rule.every_ms || sooner) {
            out.push(*at);
            was_sooner = since < rule.every_ms;
            last = Some(grey);
        }
    }
    out
}

fn film(folder: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut pictures = Vec::new();
    for entry in std::fs::read_dir(folder.join("pictures"))? {
        let path = entry?.path();
        let Some(at) = path
            .file_stem()
            .and_then(|stem| stem.to_str()?.parse().ok())
        else {
            continue;
        };
        pictures.push((at, Grey::of(&std::fs::read(&path)?).ok_or("no picture")?));
    }
    pictures.sort_by_key(|(at, _)| *at);
    let long = pictures.last().ok_or("no pictures")?.0;
    let moments: Vec<(f64, f64, String)> = std::fs::read_to_string(folder.join("moments.txt"))?
        .lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            Some((
                parts.next()?.parse().ok()?,
                parts.next()?.parse().ok()?,
                parts.next()?.to_owned(),
            ))
        })
        .collect();
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    for rule in &RULES {
        // From ten starts a second apart, as nobody knows where in its ten seconds the lamp is when something happens.
        for start in 0..10 {
            let looks = asked(&pictures, rule, start * 1_000);
            let behind: Vec<serde_json::Value> = moments
                .iter()
                .map(|(from, until, kind)| {
                    let hit = looks.iter().map(|at| *at as f64 / 1e3).find(|at| at >= from && at <= until);
                    serde_json::json!({"kind": kind, "from": from, "until": until, "behind": hit.map(|at| at - from)})
                })
                .collect();
            println!(
                "{}",
                serde_json::json!({"film": name, "rule": rule.name, "start": start, "long_s": long as f64 / 1e3, "looks": looks.len(), "moments": behind})
            );
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    std::env::args()
        .skip(1)
        .try_for_each(|folder| film(Path::new(&folder)))
}
