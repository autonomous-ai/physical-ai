//! What a unit of the time before `pai-` is called today, and the other way round: the one place that knows.
//! Most only changed `lamp-` for `pai-`. Three took the agreed design's names later (#12831, 25 Dec 2026).

const TODAY: &[(&str, &str)] = &[
    ("lampos.target", "pai.target"),
    ("lampos.slice", "pai.slice"),
    ("lamp-mind.service", "pai-talk.service"),
    ("lamp-thought.service", "pai-think.service"),
    ("lamp-expression.service", "pai-mood.service"),
];

/// The name of today of a `lamp-` or `lampos-` unit; none for any other.
pub(crate) fn today(old: &str) -> Option<String> {
    if let Some((_, new)) = TODAY.iter().find(|(was, _)| *was == old) {
        return Some((*new).to_owned());
    }
    let stem = old
        .strip_prefix("lamp-")
        .or_else(|| old.strip_prefix("lampos-"))?;
    Some(format!("pai-{stem}"))
}

/// The `lamp-` name a `pai-` unit had; none for any other. The target and the slice aren't asked for.
pub(crate) fn before(new: &str) -> Option<String> {
    if let Some((old, _)) = TODAY.iter().find(|(_, now)| *now == new) {
        return Some((*old).to_owned());
    }
    new.strip_prefix("pai-").map(|stem| format!("lamp-{stem}"))
}

#[cfg(test)]
mod tests {
    use super::{before, today};

    #[test]
    fn a_unit_is_known_by_both_its_names() {
        for (old, new) in [
            ("lamp-body.service", "pai-body.service"),
            ("lamp-expression.service", "pai-mood.service"),
            ("lamp-thought.service", "pai-think.service"),
            ("lamp-mind.service", "pai-talk.service"),
        ] {
            assert_eq!(today(old).as_deref(), Some(new));
            assert_eq!(before(new).as_deref(), Some(old));
        }
        assert_eq!(
            today("lampos-parts.slice").as_deref(),
            Some("pai-parts.slice")
        );
        assert_eq!(today("pai-body.service"), None);
        assert_eq!(before("lamp-body.service"), None);
    }
}
