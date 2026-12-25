//! The owner's face linked to the name typed at setup, by their own words
//! (#7501, `docs/memory.md`, "The owner's face and typed name").
//!
//! On a lamp set up before onboarding kept an owner (`onboarding::Progress::owner`,
//! 29 Oct), or whose owner's face was saved outside "who you are", the
//! owners are the typed name alone (`person::by_default_owner`). When the
//! owner's face is kept under another name, its memory id is not one of
//! `person::owner_ids`, so the lamp holds their name back, reads none of
//! their services outside the private room, and their own "forget
//! everything" leaves the typed name's rows (`remember::owner_forgets_rows_of`).
//!
//! The start-up line ([`startup_line`]) is said whatever the switch, so the
//! lamps in this state can be counted.

/// The switch: `on` for the link to be taken. Anything else: never.
pub const ENVIRONMENT: &str = "owner linking";

#[cfg(test)]
thread_local! {
    static ON_FOR_TEST: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Tests: [`on`] answers `on` on this thread; `None` reads the environment.
#[cfg(test)]
pub(crate) fn on_for_test(on: Option<bool>) {
    ON_FOR_TEST.with(|cell| cell.set(on));
}

/// Whether a test enabled owner linking.
pub fn on() -> bool {
    #[cfg(test)]
    if let Some(on) = ON_FOR_TEST.with(std::cell::Cell::get) {
        return on;
    }
    false
}

/// Whether two names are the same, as the eyes match one (any case, the
/// ends trimmed).
fn same_name(one: &str, other: &str) -> bool {
    one.trim().to_lowercase() == other.trim().to_lowercase()
}

/// The start-up line that says a lamp is in the state [`taken`] mends: a
/// typed name, no owner kept, and the eyes knowing faces none of which is
/// kept under the typed name. Said once a run, names never in it, so
/// Backend can count the lamps; `None` otherwise.
pub fn startup_line(typed: Option<&str>, kept: Option<&str>, names: &[String]) -> Option<String> {
    let typed = typed?;
    if kept.is_some() || names.is_empty() || names.iter().any(|name| same_name(name, typed)) {
        return None;
    }
    Some(format!(
        "pai-voice: owner: typed name only, no face linked ({} known faces; owner linking {})",
        names.len(),
        if on() { "on" } else { "off" }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TYPED: &str = "Typed Name";
    const FACE: &str = "Face Name";

    /// The start-up line: said when a typed name has no owner kept and none
    /// of the eyes' faces is under it, whatever the switch; never a name.
    #[test]
    fn the_startup_line_counts_a_lamp_with_the_typed_name_only() {
        let names = vec![FACE.to_owned(), "Guest".to_owned()];
        on_for_test(Some(false));
        let line = startup_line(Some(TYPED), None, &names).unwrap();
        assert_eq!(
            line,
            "pai-voice: owner: typed name only, no face linked (2 known faces; owner linking off)"
        );
        assert!(!line.contains(TYPED) && !line.contains(FACE));
        on_for_test(Some(true));
        assert!(
            startup_line(Some(TYPED), None, &names)
                .unwrap()
                .ends_with("owner linking on)")
        );
        on_for_test(None);
        // An owner kept, the typed name among the faces, no faces, or no
        // typed name: not said.
        assert_eq!(startup_line(Some(TYPED), Some(FACE), &names), None);
        let typed_face = vec!["typed name".to_owned()];
        assert_eq!(startup_line(Some(TYPED), None, &typed_face), None);
        assert_eq!(startup_line(Some(TYPED), None, &[]), None);
        assert_eq!(startup_line(None, None, &names), None);
    }
}
