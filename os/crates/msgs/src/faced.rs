//! Whether someone was turned to the lamp as a line was said (`hearing/line`'s `faced`, contract
//! 0.141), from the eyes' looks: for whoever says the line, the voice and the virtual lamp's.
use crate::{Faces, SpeakingState};
use std::collections::VecDeque;

/// The looks of a line are read from this long before it began: the eyes look every 250 to
/// 600 ms, so a short line still has a look or two.
pub const FACED_BEFORE_US: u64 = 1_000_000;
/// At most this many looks with someone turned to the lamp are remembered: a minute or more of
/// them, longer than a line.
const FACED_KEPT: usize = 256;

/// When the eyes saw a face turned to the lamp: times only, no face and no id.
#[derive(Clone, Debug, Default)]
pub struct FacedLooks(VecDeque<u64>);

impl FacedLooks {
    /// A look of the eyes, read at `at_us`. Where the eyes read where somebody looks
    /// (`looking`), that says it: a head turned roughly this way isn't yet a look at the
    /// lamp. Where they didn't, their head does (`facing`). A face whose mouth they saw still doesn't count:
    /// someone at the desk while others talk. A mouth not read does.
    pub fn look(&mut self, faces: &Faces, at_us: u64) {
        let turned = faces.faces.iter().any(|face| {
            let still = face.speaking.as_ref().map(|speaking| speaking.state);
            face.looking.or(face.facing) == Some(true) && still != Some(SpeakingState::No)
        });
        if turned {
            self.0.push_back(at_us);
            if self.0.len() > FACED_KEPT {
                self.0.pop_front();
            }
        }
    }

    /// Whether someone was turned to the lamp as a line begun at `start_us` and over at `end_us`
    /// was said.
    pub fn during(&self, start_us: u64, end_us: u64) -> bool {
        let from = start_us.saturating_sub(FACED_BEFORE_US);
        self.0.iter().any(|look| (from..=end_us).contains(look))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: u64 = 1_000_000;

    fn seen(faces: serde_json::Value) -> Faces {
        serde_json::from_value(json!({ "faces": faces })).unwrap()
    }

    fn face(facing: bool, mouth: Option<&str>) -> serde_json::Value {
        let mut face = json!({"id": "f1", "xmin": 0.3, "ymin": 0.2, "xmax": 0.6, "ymax": 0.6,
            "confidence": 0.9, "facing": facing});
        if let Some(state) = mouth {
            face["speaking"] = json!({"state": state, "score": 0.0});
        }
        face
    }

    #[test]
    fn a_line_is_faced_by_someone_turned_to_the_lamp_as_it_was_said() {
        let told = |faces: serde_json::Value| {
            let mut looks = FacedLooks::default();
            looks.look(&seen(faces), 10 * S);
            looks
        };
        for mouth in [Some("yes"), Some("unknown"), None] {
            let looks = told(json!([face(true, mouth)]));
            assert!(looks.during(9 * S, 11 * S), "{mouth:?}");
            // A short line after the look has it; one long after, or over before it, hasn't.
            assert!(looks.during(11 * S, 11 * S), "{mouth:?}");
            assert!(!looks.during(12 * S, 13 * S), "{mouth:?}");
            assert!(!looks.during(8 * S, 9 * S), "{mouth:?}");
        }
        assert!(!told(json!([face(true, Some("no"))])).during(9 * S, 11 * S));
        assert!(!told(json!([face(false, Some("yes"))])).during(9 * S, 11 * S));
        assert!(!told(json!([])).during(9 * S, 11 * S));
        // Their eyes say it where they were read, whichever way the head is.
        let read = |facing: bool, looking: bool, mouth| {
            let mut face = face(facing, mouth);
            face["looking"] = json!(looking);
            face
        };
        assert!(told(json!([read(false, true, None)])).during(9 * S, 11 * S));
        assert!(!told(json!([read(true, false, None)])).during(9 * S, 11 * S));
        assert!(!told(json!([read(true, true, Some("no"))])).during(9 * S, 11 * S));
        // One glance within the line is enough.
        let mut looks = told(json!([read(true, false, None)]));
        looks.look(&seen(json!([read(true, true, None)])), 11 * S);
        assert!(looks.during(9 * S, 12 * S));
        // Only the largest face's eyes are read: the other's head still says it.
        let two = json!([read(true, false, None), face(true, None)]);
        assert!(told(two).during(9 * S, 11 * S));
        // Anyone of several will do.
        let two = json!([face(false, Some("yes")), face(true, None)]);
        assert!(told(two).during(9 * S, 11 * S));
    }
}
