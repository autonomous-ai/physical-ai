//! The stream's mood answer (`thought/step`, contract 0.33) as a feeling.
//! The mood answer is a closed one: `glad`, `lively`, `low` or `calm`
//! (contract 0.41). Mood holds each of the first three for a short while in
//! `mood/state`'s `felt`, where the head and the ring find it. Only the name
//! crosses: any other text ends here.
use crate::engine::{Event, EventKind, MAX_EVENT_LEASE_US};
use pai_msgs::{FeltKind, ThoughtStep};

/// The feeling an answer names: the whole answer is the name, in any case.
/// `calm` and an empty answer name none, and neither does an answer outside
/// the set: no word is looked for in it.
pub fn named(answer: &str) -> Option<FeltKind> {
    let answer = answer.trim();
    [
        ("glad", FeltKind::Glad),
        ("lively", FeltKind::Lively),
        ("low", FeltKind::Low),
    ]
    .into_iter()
    .find_map(|(name, kind)| answer.eq_ignore_ascii_case(name).then_some(kind))
}

/// A step's feeling as the engine takes it, dated when the step began: a
/// step begun before the lamp fell asleep, or longer ago than the lease,
/// changes nothing.
pub fn feeling(step: &ThoughtStep) -> Option<Event> {
    Some(Event {
        observed_us: step.at_us,
        valid_until_us: step.at_us.saturating_add(MAX_EVENT_LEASE_US),
        kind: EventKind::Named(named(&step.answers.mood)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_answer_that_is_a_feelings_name_names_it() {
        for (answer, kind) in [
            ("glad", Some(FeltKind::Glad)),
            ("Glad", Some(FeltKind::Glad)),
            (" lively ", Some(FeltKind::Lively)),
            ("low", Some(FeltKind::Low)),
            ("glad, they are back", None),
            ("low, it is a quiet room", None),
            ("", None),
            ("nothing", None),
            ("calm", None),
            ("not glad", None),
            ("glad to be alone", None),
            ("gladly", None),
            ("slow", None),
        ] {
            assert_eq!(named(answer), kind, "{answer:?}");
        }
    }
}
