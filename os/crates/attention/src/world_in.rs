//! What pai-attention takes from the lamp's one picture (`world/state`).
//!
//! `pai-world` says the picture at every change and once a second, so the
//! mind's same word (`mind`, contract 0.152) comes many times, and a word said
//! again can be a second old by the time it is read. How long ago the mind
//! chose what it attends to, and took the picture that shows it, is counted
//! once, as it comes: counted at each repeat, an old choice would look newer
//! than whoever came after it.
use crate::Attention;
use pai_msgs::{Actor, ThoughtAttends, WorldView};

/// What was taken from the pictures so far.
#[derive(Clone, Debug, Default)]
pub struct WorldIn {
    /// When the mind said the newest word taken (`MindState::at_us`).
    mind_at: Option<u64>,
    /// What it attends to, and on this part's own clock when it chose that
    /// and when the picture it names was taken.
    attends: Option<(ThoughtAttends, u64, Option<u64>)>,
}

impl WorldIn {
    /// Gives `attention` what `view` says, read at `now_us` on this part's own
    /// clock.
    pub fn feed(&mut self, attention: &mut Attention, view: &WorldView, now_us: u64) {
        attention.conversation(view.state.conversation_open);
        attention.lamp_speaks(view.lamp.as_ref().is_some_and(|lamp| {
            lamp.doing
                .iter()
                .any(|act| act.who == Actor::Voice && act.what == "speaking")
        }));
        let Some(mind) = &view.mind else {
            return;
        };
        // The same word again is no sign that the mind still speaks.
        if self.mind_at.replace(mind.at_us) == Some(mind.at_us) {
            return;
        }
        let Some(said) = &mind.attends else {
            self.attends = None;
            attention.attends_to_nothing();
            return;
        };
        if self.attends.as_ref().is_none_or(|(was, ..)| was != said) {
            // Both on the mind's own clock, so the age is right on any other.
            let at = |at: u64| now_us.saturating_sub(mind.at_us.saturating_sub(at));
            self.attends = Some((
                said.clone(),
                at(said.said_at_us.unwrap_or(said.since_us)),
                said.seen_at_us.map(at),
            ));
        }
        if let Some((said, chosen, taken)) = &self.attends {
            attention.attends_aged(
                said,
                taken.map(|at| now_us.saturating_sub(at)),
                Some(now_us.saturating_sub(*chosen)),
                now_us,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{Faces, MindState};
    use serde_json::json;

    const S: u64 = 1_000_000;
    const T0: u64 = 1_000 * S;
    /// The mind's clock is behind this part's, as on a desk.
    const BEHIND: u64 = 900 * S;

    /// The picture with the mind's word of `at_us`, its own clock's time, in it.
    fn view(at_us: u64, attends: Option<serde_json::Value>) -> WorldView {
        let mind: MindState = serde_json::from_value(json!({
            "at_us": at_us, "thinking": true, "since_us": 1, "attends": attends,
        }))
        .unwrap();
        mind.check().unwrap();
        WorldView {
            mind: Some(mind),
            ..serde_json::from_value(json!({
                "people_in_view": 0, "known_in_view": 0, "facing_lamp": 0,
                "someone_talking": false, "talking_to": "unknown", "voices_recent": 0,
                "lamp_last_spoke_ms_ago": null, "lamp_last_spoke_kind": null,
                "conversation_open": false, "window_left_ms": 0, "tasks_running": 0,
                "privacy": "open", "muted": false, "quiet_hours": false, "room": "quiet",
                "at_ms": 1, "seq": 1,
            }))
            .unwrap()
        }
    }

    fn mug(since_us: u64) -> Option<serde_json::Value> {
        Some(json!({
            "step": "s-1", "to": "thing", "since_us": since_us, "seen_at_us": since_us,
            "at": { "x": 0.75, "y": 0.5 },
        }))
    }

    fn look(attention: &mut Attention, at: u64) {
        let faces: Faces = serde_json::from_value(json!({ "faces": [{
            "id": "a", "xmin": 0.4, "ymin": 0.3, "xmax": 0.6, "ymax": 0.5,
            "confidence": 0.9, "looking": true,
        }] }))
        .unwrap();
        attention.faces(&faces, at);
    }

    /// Somebody comes 500 ms after the stream chose the mug, and its word comes
    /// again a second later, read late: they are still news to it.
    #[test]
    fn a_choice_said_again_stays_older_than_whoever_came_after_it() {
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        let its = T0 - BEHIND;
        world.feed(&mut attention, &view(its, mug(its)), T0);
        let aim = attention.aim(T0);
        assert_eq!(aim.thing.map(|thing| thing.look), Some(1));
        look(&mut attention, T0 + S / 2);
        assert!(!attention.aim(T0 + S / 2).let_go, "they have just come");
        for second in 1..=5 {
            let read = T0 + second * S + 900_000;
            world.feed(&mut attention, &view(its + second * S, mug(its)), read);
            look(&mut attention, read);
            let aim = attention.aim(read);
            assert!(!aim.let_go, "second {second}");
            assert_eq!(aim.thing, None, "second {second}");
        }
    }

    /// Said again it is the same look, its picture older each time.
    #[test]
    fn a_thing_said_again_is_one_look_and_its_picture_ages() {
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        let its = T0 - BEHIND;
        for second in 0..4 {
            let read = T0 + second * S;
            world.feed(&mut attention, &view(its + second * S, mug(its - S)), read);
            let thing = attention.aim(read).thing.unwrap();
            assert_eq!(
                (thing.look, u64::from(thing.age_ms)),
                (1, 1_000 + 1_000 * second)
            );
        }
    }

    /// A mind that can't think, or attends to nothing it has named, lets the
    /// head go at once; one that speaks no more does as its last word runs out,
    /// however often the picture repeats it.
    #[test]
    fn a_mind_that_stops_holds_the_head_on_nothing() {
        let (mut attention, mut world) = (Attention::new(), WorldIn::default());
        let its = T0 - BEHIND;
        world.feed(&mut attention, &view(its, mug(its)), T0);
        assert!(attention.aim(T0).thing.is_some());
        world.feed(&mut attention, &view(its + S, None), T0 + S);
        assert_eq!(attention.aim(T0 + S).thing, None);
        world.feed(&mut attention, &view(its + 2 * S, mug(its)), T0 + 2 * S);
        assert!(attention.aim(T0 + 2 * S).thing.is_some());
        for second in 3..=6 {
            let read = T0 + second * S;
            world.feed(&mut attention, &view(its + 2 * S, mug(its)), read);
        }
        assert_eq!(attention.aim(T0 + 6 * S).thing, None);
    }
}
