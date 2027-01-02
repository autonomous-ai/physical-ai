//! `pai.world.now()` names each field of `world/state` that a program gets, so that all of them stay when the
//! robot falls silent. `looked_at.txt` has those fields, and the bridge's own tests hold it to the types.

use std::collections::BTreeSet;

/// The names in the list `name` of a library's source.
fn listed<'a>(source: &'a str, name: &str) -> Vec<&'a str> {
    let list = source.split(&format!("{name} = ")).nth(1).unwrap_or("");
    let list = list.split([')', ']']).next().unwrap();
    list.split('"').skip(1).step_by(2).collect()
}

#[test]
fn both_libraries_name_every_field_a_program_gets() {
    let told = (include_str!("looked_at.txt").lines())
        .find_map(|line| line.strip_prefix("world/state:"))
        .unwrap();
    // The robot's own list of what it can't tell has a name of its own there.
    let told: BTreeSet<_> = told
        .split_whitespace()
        .filter(|name| *name != "unknown")
        .collect();
    for (library, source) in [
        ("Python", include_str!("../../python/src/pai/_world.py")),
        ("JavaScript", include_str!("../../js/src/world.js")),
    ] {
        let named: Vec<_> = ["FIELDS", "GROUPS", "BESIDE"]
            .iter()
            .flat_map(|list| listed(source, list))
            .collect();
        let each: BTreeSet<_> = named.iter().copied().collect();
        assert_eq!(each.len(), named.len(), "{library} names one twice");
        assert_eq!(each, told, "{library}");
    }
}
