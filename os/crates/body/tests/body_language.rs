//! The 30 feelings and signals the lamp's body language is to have
//! (team/goals/Goals.md, "Body"), each with the move that shows it: a built-in
//! clip or one of the acts (`os/acts/acts`). A name with no move is listed as missing, so
//! the count is what the build holds, not a number kept by hand.

use std::collections::BTreeSet;
use std::path::Path;

/// (feeling or signal, its move; `None` while it has none). No move stands for
/// two of them.
const LANGUAGE: [(&str, Option<&str>); 30] = [
    // Feelings.
    ("happy", Some("happy")),
    ("excited", Some("excited")),
    ("sad", Some("droop")),
    ("shy", Some("shy")),
    ("curious", Some("curious")),
    ("surprised", Some("surprised")),
    ("confused", Some("confused")),
    ("sleepy", Some("sleepy")),
    ("caring", Some("caring")),
    ("proud", None),
    ("playful", Some("playful")),
    ("bored", None),
    ("grumpy", None),
    ("scared", Some("scared")),
    ("calm", Some("idle")),
    // Signals.
    ("hello", Some("greeting")),
    ("goodbye", Some("goodbye")),
    ("yes", Some("nod")),
    ("no", Some("headshake")),
    ("thinking", Some("thinking")),
    ("listening", Some("listening")),
    ("acknowledge", Some("acknowledge")),
    ("laugh", Some("laugh")),
    ("shrug", None),
    ("sorry", None),
    ("thank you", None),
    // Doing.
    ("dance", Some("dance_chill")),
    ("stretch", Some("stretching")),
    ("look around", Some("scanning")),
    ("yawn", Some("yawn")),
];

/// The acts, by name.
fn acts() -> BTreeSet<String> {
    let acts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../acts/acts");
    std::fs::read_dir(acts)
        .unwrap()
        .filter_map(|file| {
            let path = file.unwrap().path();
            (path.extension()? == "py").then(|| path.file_stem()?.to_str().map(String::from))?
        })
        .collect()
}

#[test]
fn each_of_the_thirty_has_its_own_move_or_is_listed_as_missing() {
    let acts = acts();
    let mut taken = BTreeSet::new();
    let mut missing = Vec::new();
    for (word, shown_by) in LANGUAGE {
        let Some(name) = shown_by else {
            assert!(
                pai_body::clips::named(word).is_none() && !acts.contains(word),
                "{word} has a move now: name it in LANGUAGE"
            );
            missing.push(word);
            continue;
        };
        assert!(
            pai_body::clips::named(name).is_some() || acts.contains(name),
            "{word}: no clip or act called {name}"
        );
        assert!(taken.insert(name), "{name} stands for two of the thirty");
    }
    assert_eq!(
        missing,
        ["proud", "bored", "grumpy", "shrug", "sorry", "thank you"]
    );
    assert_eq!(taken.len(), 24);
}
