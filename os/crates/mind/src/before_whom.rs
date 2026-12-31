//! Whom the lamp had in view as it said something, for the question whether its words did a thing already ([`crate::moment`]).
//!
//! "Hello!" was said to one who had come, and half a minute later, to two others, the same thought was "done already":
//! the question asks "for the same person?", and nothing told it who that had been (films before a real lamp, 31 Dec,
//! #13270). The world's list doesn't say it either: who comes within a minute of one who was lost is taken for that one
//! until the eyes can tell the two apart, with no event till then. So it goes by the number of each face, which no other
//! gets, and says no more of it than the eyes know.
use crate::moment::SAID_KEPT;
use crate::{Mind, Sayer};
use pai_msgs::WorldView;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Mutex;

/// By the ask they were said with, the newest last. No words and no names.
#[derive(Default)]
pub(crate) struct BeforeWhom(Mutex<VecDeque<(String, Vec<Sayer>)>>);

fn people(world: &Value) -> &[Value] {
    world["people"].as_array().map_or(&[], Vec::as_slice)
}

/// Whether `one` of the people in view in `world` was among `then`; none when the eyes can't tell.
fn was_there(one: &Value, then: &[Sayer], world: &Value) -> Option<bool> {
    let now = Sayer::in_view(one);
    let was = one["face"]["was"].as_array();
    // The eyes' print says that a face is another's as soon as they are sure, in what is told of it.
    let entries = world["happened"]["entries"].as_array();
    let isnt = |n: Option<u64>| {
        let (Some(n), Some(own)) = (n, now.face_n) else {
            return false;
        };
        (entries.into_iter().flatten())
            .filter(|entry| entry["face"]["n"] == own)
            .filter_map(|entry| entry["unlike"].as_array())
            .any(|unlike| unlike.iter().any(|other| *other == n))
    };
    let same = |other: &Sayer| {
        now.is(other, Some(world)).or_else(|| {
            let n = other.face_n;
            let again = was.is_some_and(|was| was.iter().any(|had| had.as_u64() == n));
            (again && n.is_some())
                .then_some(true)
                .or_else(|| isnt(n).then_some(false))
        })
    };
    let all: Vec<Option<bool>> = then.iter().map(same).collect();
    if all.contains(&Some(true)) {
        return Some(true);
    }
    all.iter().all(|is| *is == Some(false)).then_some(false)
}

/// What is to be said of who is in view in `world`, where `then` were in view: none when it is the same ones, or nobody
/// was seen at one of the two times.
fn told(then: &[Sayer], world: &Value) -> Option<&'static str> {
    let now = people(world);
    let numbered = |one: &Sayer| one.face_n.is_some();
    // With as many as the world tells of there may have been more.
    let all_told = then.len() < WorldView::PEOPLE_MOST;
    if then.is_empty() || now.is_empty() || !all_told || !then.iter().all(numbered) {
        return None;
    }
    if !now.iter().map(Sayer::in_view).all(|one| numbered(&one)) {
        return None;
    }
    let there: Vec<Option<bool>> = now.iter().map(|one| was_there(one, then, world)).collect();
    let others = there.iter().filter(|there| **there == Some(false)).count();
    if there.iter().all(|there| *there == Some(true)) {
        return None;
    }
    Some(match now.len() {
        1 if others == 1 => "The one in view now wasn't in view then.",
        1 => {
            "The one in view now came into view after that. The lamp's eyes can't tell whether it is somebody who was \
             in view then."
        }
        all if others == all => "None of those in view now was in view then.",
        // More than there were: one at least is new, whichever it is.
        all if others > 0 || all > then.len() => {
            "At least one of those in view now wasn't in view then."
        }
        _ => {
            "Of those in view now, somebody came into view after that. The lamp's eyes can't tell whether it is \
             somebody who was in view then."
        }
    })
}

impl BeforeWhom {
    /// The voice took the words of `ask`, with `world` as it was.
    pub(crate) fn said(&self, ask: &str, world: Option<&Value>) {
        let Some(world) = world else { return };
        let then = people(world).iter().map(Sayer::in_view).collect();
        if let Ok(mut kept) = self.0.lock() {
            kept.push_back((ask.to_owned(), then));
            while kept.len() > SAID_KEPT {
                kept.pop_front();
            }
        }
    }
}

impl Mind {
    /// Of a line of the lamp's own, by what it was said for ([`crate::Own::of`]): whether who is in view in `world` was so as
    /// it was said. None when they were, and of a line that others said.
    pub(crate) fn others_since(
        &self,
        of: &[String],
        world: Option<&Value>,
    ) -> Option<&'static str> {
        let kept = self.before_whom.0.lock().ok()?;
        let (_, then) = kept.iter().rev().find(|(ask, _)| of.contains(ask))?;
        told(then, world?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ANA: &str = "p-0123456789abcdef";
    const BEN: &str = "p-0000000000000013";

    fn view(faces: &[Value], entries: Value) -> Value {
        json!({"people": faces, "happened": {"n": 9, "entries": entries}})
    }

    fn face(n: u64) -> Value {
        json!({"track": "f1", "face": {"n": n, "ids": ["f1"]}})
    }

    fn named(n: u64, person: &str) -> Value {
        json!({"track": "f1", "person": person, "face": {"n": n, "ids": ["f1"]}})
    }

    fn since(then: &[Value], now: &Value) -> Option<&'static str> {
        let kept = BeforeWhom::default();
        kept.said("m-1-s1", Some(&view(then, json!([]))));
        let kept = kept.0.lock().unwrap();
        told(&kept[0].1, now)
    }

    /// The world takes the second for the first, with one track and no event: the number alone is another.
    #[test]
    fn who_wasnt_there_is_told_as_far_as_the_eyes_know() {
        let none = json!([]);
        let to = |faces: &[Value]| since(&[face(1)], &view(faces, none.clone()));
        assert_eq!(to(&[face(1)]), None);
        assert_eq!(to(&[]), None);
        assert!(to(&[face(2)]).unwrap().contains("can't tell"));
        let apart = json!([{"kind": "face_came", "face": {"n": 2}, "unlike": [1]}]);
        let plain = since(&[face(1)], &view(&[face(2)], apart));
        assert_eq!(plain, Some("The one in view now wasn't in view then."));
        let mut back = face(2);
        back["face"]["was"] = json!([1]);
        assert_eq!(to(&[back]), None);
        // Two where there was one: one of them is new, whoever that is.
        let new = "At least one of those in view now wasn't in view then.";
        assert_eq!(to(&[face(1), face(2)]), Some(new));
        assert_eq!(to(&[face(2), face(3)]), Some(new));
    }

    #[test]
    fn a_name_says_it_before_a_number_does() {
        let none = json!([]);
        let to = |one: Value| since(&[named(1, ANA)], &view(&[one], none.clone()));
        assert_eq!(to(named(2, ANA)), None);
        let other = Some("The one in view now wasn't in view then.");
        assert_eq!(to(named(2, BEN)), other);
        assert!(to(face(2)).unwrap().contains("can't tell"));
        let both = [named(3, BEN), named(4, "p-0000000000000014")];
        let all = Some("None of those in view now was in view then.");
        assert_eq!(since(&[named(1, ANA)], &view(&both, none.clone())), all);
    }

    /// Nobody seen then, a world that gives no numbers, or as many as it tells of: nothing is said.
    #[test]
    fn what_wasnt_seen_is_not_told() {
        let now = view(&[face(9)], json!([]));
        assert_eq!(since(&[], &now), None);
        assert_eq!(since(&[json!({"track": "f1"})], &now), None);
        let four = [face(1), face(2), face(3), face(4)];
        assert_eq!(since(&four, &now), None);
        assert_eq!(
            since(&[face(1)], &view(&[json!({"track": "f2"})], json!([]))),
            None
        );
    }
}
