//! The stream's mood answer (`thought/step`, contract 0.33) as a feeling.
//! `pai-thought` answers, each step, how the lamp feels; when that answer is
//! one of the feelings Mood names, Mood holds it for a short while in
//! `mood/state`'s `felt`, where the head, the ring and the next moment find
//! it. Only the name crosses: the answer's words end here.
use crate::engine::{Event, EventKind, MAX_EVENT_LEASE_US};
use pai_msgs::{FeltKind, ThoughtStep};

/// The feeling an answer names: the whole answer, or what stands before its
/// first comma ("glad, they are back"), is exactly the name. No word is
/// looked for inside a sentence, so "not glad" and "glad to be alone but
/// low" name nothing, as "calm" and an empty answer do.
pub fn named(answer: &str) -> Option<FeltKind> {
    let head = answer.split(',').next()?.trim().trim_end_matches('.');
    [
        ("glad", FeltKind::Glad),
        ("lively", FeltKind::Lively),
        ("low", FeltKind::Low),
    ]
    .into_iter()
    .find_map(|(name, kind)| head.eq_ignore_ascii_case(name).then_some(kind))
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
            ("Glad.", Some(FeltKind::Glad)),
            (" lively ", Some(FeltKind::Lively)),
            ("low, it is a quiet room", Some(FeltKind::Low)),
            ("", None),
            ("nothing", None),
            ("calm", None),
            ("calm, glad earlier", None),
            ("not glad", None),
            ("glad to be alone", None),
            ("gladly", None),
            ("slow", None),
        ] {
            assert_eq!(named(answer), kind, "{answer:?}");
        }
    }
}
