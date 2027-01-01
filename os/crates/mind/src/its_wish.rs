//! What the lamp would like to tell them and found no room for, as others were talking (`waits` in `mind/state`, contract 0.612). The
//! talk has it before it, so that it comes up when somebody turns to the lamp anyway. That it told of it the talk says by a mark
//! beside those words, `[told stuffy-air]`, taught in this note alone, and `mind/decision` names it (`tells`): then it waits no more.
use crate::{ago, mind_in};
use pai_msgs::MindWish;
use serde_json::Value;
use std::time::Duration;

/// Before the name of the skill, in the mark.
pub const TOLD: &str = "told ";

/// Those that wait and that `person` may be told of: one for somebody waits for them.
pub fn waiting(world: Option<&Value>, person: Option<&str>) -> Vec<MindWish> {
    let mut waits = world
        .and_then(mind_in)
        .map_or(Vec::new(), |mind| mind.waits);
    waits.retain(|wish| {
        wish.people.is_empty() || person.is_some_and(|id| wish.people.iter().any(|one| one == id))
    });
    waits
}

/// `waits` as the talk is told them, each with what the lamp does there by itself (`by_itself`, by the skill's name). Empty for none.
pub fn note(waits: &[MindWish], by_itself: &[(String, String)], now_us: u64) -> String {
    let Some(first) = waits.first() else {
        return String::new();
    };
    let told = waits.iter().map(|wish| {
        let kind = (wish.kind.as_ref()).map_or(String::new(), |kind| format!(" ({kind})"));
        let does = by_itself.iter().find(|(name, _)| *name == wish.skill);
        let does = does.map_or(String::new(), |(_, does)| format!(": {}", does.trim()));
        let since = ago(Duration::from_micros(now_us.saturating_sub(wish.since_us)));
        format!("\n- {}{kind}, thought of {since}{does}", wish.skill)
    });
    format!(
        "\n\nWhat you'd like to tell them and found no room for yet, as others were talking:{}\n\
         Their words come first. When your answer tells them of one of these, because they ask about it or because it fits in right \
         behind, say how it is now, and write its mark just before those words: [{TOLD}{}]. Otherwise it waits.",
        told.collect::<String>(),
        first.skill
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn world() -> Value {
        json!({"signals": {"mind": {"at_us": 900_000_000, "thinking": true, "since_us": 1, "waits": [
            {"skill": "stuffy-air", "kind": "dusty", "since_us": 180_000_000},
            {"skill": "drink-water", "since_us": 840_000_000, "people": ["p-ana"]}]}}})
    }

    #[test]
    fn one_for_somebody_waits_for_them_and_one_of_the_room_for_anybody() {
        let world = world();
        let names = |person| {
            let waits = waiting(Some(&world), person);
            waits.into_iter().map(|wish| wish.skill).collect::<Vec<_>>()
        };
        assert_eq!(names(Some("p-ana")), ["stuffy-air", "drink-water"]);
        assert_eq!(names(Some("p-ben")), ["stuffy-air"]);
        assert_eq!(names(None), ["stuffy-air"]);
        assert!(waiting(None, None).is_empty());
    }

    #[test]
    fn it_is_told_with_its_mark_and_nothing_is_where_nothing_waits() {
        let by_itself = [(
            "stuffy-air".to_owned(),
            "You say when the air is dusty.".to_owned(),
        )];
        let told = note(&waiting(Some(&world()), None), &by_itself, 900_000_000);
        assert!(told.contains("- stuffy-air (dusty), thought of "), "{told}");
        assert!(told.contains(": You say when the air is dusty."), "{told}");
        assert!(told.contains("[told stuffy-air]"), "{told}");
        assert_eq!(note(&[], &by_itself, 900_000_000), "");
    }
}
