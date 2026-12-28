//! Skills that are a part of another now, or none any more (#13006, 28 Dec: what isn't a help to a person is no skill, and two
//! for the same moment are one). A lamp that was set up before still has their folders and their switches.
use std::collections::BTreeSet;

/// Each with the skill it became, or none. Its folder is passed over, and whoever had turned it off has the other one off.
pub const BECAME: &[(&str, Option<&str>)] = &[
    ("dusty-air", Some("stuffy-air")),
    // The sensor feels the lamp's own warmth (#9608).
    ("room-humidity", None),
    ("room-temperature", None),
];

/// Whether `name` is no skill of its own any more.
pub fn is_over(name: &str) -> bool {
    BECAME.iter().any(|(was, _)| *was == name)
}

/// The names in `off` as the skills are now: none that is over, and in its place what it became. Which of them are new there.
/// The old name goes with it, so whoever turns the skill on again has it on.
pub fn carried(off: &mut BTreeSet<String>) -> Vec<&'static str> {
    let mut carried = Vec::new();
    for (was, now) in BECAME {
        if off.remove(*was)
            && let Some(now) = now
            && off.insert((*now).to_owned())
        {
            carried.push(*now);
        }
    }
    carried
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_became_a_skill_that_is_there() {
        for (was, now) in BECAME {
            assert!(now.is_none_or(|now| !is_over(now)), "{was}");
            let skills = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills");
            assert!(!skills.join(was).exists(), "{was} has its folder still");
            assert!(now.is_none_or(|now| skills.join(now).join("skill.toml").is_file()));
        }
    }

    #[test]
    fn off_is_carried_once() {
        let names = |names: &[&str]| -> BTreeSet<String> {
            names.iter().map(|n| (*n).to_owned()).collect()
        };
        let mut off = names(&["dusty-air", "room-humidity", "sit-back"]);
        assert_eq!(carried(&mut off), ["stuffy-air"]);
        assert_eq!(off, names(&["sit-back", "stuffy-air"]));
        off.remove("stuffy-air");
        assert!(carried(&mut off).is_empty(), "turned on again, it stays on");
        let mut both = names(&["dusty-air", "stuffy-air"]);
        assert!(carried(&mut both).is_empty());
        assert_eq!(both, names(&["stuffy-air"]));
    }
}
