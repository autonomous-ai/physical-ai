//! Whom the lamp had in view as it said something, for the question whether its words did a thing already ([`crate::moment`]).
//!
//! "Hello!" was said to one who had come, and half a minute later, to two others, the same thought was "done already"
//! (films before a real lamp, 31 Dec, #13270). What nobody there has heard isn't said to them yet, so that question gets
//! only the lines that somebody who is there now was in view for. Told in a sentence behind the line that they weren't, it
//! still took 7 to 15 hellos of 20 for done (Reviewer 5's count, print 4634).
//!
//! The world's list doesn't say who was there: who comes within a minute of one who was lost is taken for that one until
//! the eyes can tell the two apart. So it goes by the number of each face, which no other gets, and only by what the eyes
//! are sure of.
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
    // The eyes' print says that a face is another's as soon as they are sure, in what is told of it. They compare a face with
    // those before it, so of two the later one says it, whichever of them is in view now.
    let entries = world["happened"]["entries"].as_array();
    let says = |one: u64, other: u64| {
        (entries.into_iter().flatten())
            .filter(|entry| entry["face"]["n"] == one)
            .filter_map(|entry| entry["unlike"].as_array())
            .any(|unlike| unlike.iter().any(|n| *n == other))
    };
    let isnt = |n: Option<u64>| {
        let (Some(n), Some(own)) = (n, now.face_n) else {
            return false;
        };
        says(own, n) || says(n, own)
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

/// Whether it is sure that nobody in view in `world` was among `then`. Not when nobody was seen at one of the two times, nor
/// while a new face may be one of them: whoever turned away and is back has heard it.
fn all_others(then: &[Sayer], world: &Value) -> bool {
    let now = people(world);
    // With as many as the world tells of there may be more.
    let all_told = |people: usize| (1..WorldView::PEOPLE_MOST).contains(&people);
    (all_told(then.len()) && all_told(now.len()))
        && then.iter().all(|one| one.face_n.is_some())
        && now.iter().all(|one| {
            Sayer::in_view(one).face_n.is_some() && was_there(one, then, world) == Some(false)
        })
}

impl BeforeWhom {
    /// The voice took the words of `ask`, with `world` as it was.
    fn said(&self, ask: &str, world: Option<&Value>) {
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
    /// The voice took the words of `ask`, with `world` as it was: in answer to `line`, if they are one. Whoever an answer was
    /// for has heard it, seen or not. So where the one who said the line isn't surely among those in view, nobody can tell
    /// later that who stands there then hasn't, and none is kept.
    pub(crate) fn said_to_who_was_there(
        &self,
        ask: &str,
        line: Option<&str>,
        world: Option<&Value>,
    ) {
        let seen = line.is_none_or(|line| {
            let (Some(by), Some(world)) = (self.sayer_of(line), world) else {
                return false;
            };
            let mut now = people(world).iter().map(Sayer::in_view);
            now.any(|one| one.is(&by, Some(world)) == Some(true))
        });
        self.before_whom.said(ask, world.filter(|_| seen));
    }

    /// Of a line of the lamp's own, by what it was said for ([`crate::Own::of`]): whether nobody who is in view in `world`
    /// was so as it was said, as far as the eyes are sure.
    pub(crate) fn said_to_others(&self, of: &[String], world: Option<&Value>) -> bool {
        let (Ok(kept), Some(world)) = (self.before_whom.0.lock(), world) else {
            return false;
        };
        let then = kept.iter().rev().find(|(ask, _)| of.contains(ask));
        then.is_some_and(|(_, then)| all_others(then, world))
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

    fn others(then: &[Value], now: &Value) -> bool {
        let kept = BeforeWhom::default();
        kept.said("m-1-s1", Some(&view(then, json!([]))));
        let kept = kept.0.lock().unwrap();
        all_others(&kept[0].1, now)
    }

    /// A number alone says nothing yet: the eyes' print or a name does.
    #[test]
    fn only_who_surely_was_not_there_is_another() {
        let apart = json!([{"kind": "face_came", "face": {"n": 2}, "unlike": [1]},
            {"kind": "face_came", "face": {"n": 3}, "unlike": [1]}]);
        let to = |faces: &[Value], told: &Value| others(&[face(1)], &view(faces, told.clone()));
        assert!(!to(&[face(1)], &apart));
        assert!(!to(&[], &apart), "nobody there now");
        assert!(to(&[face(2)], &apart));
        // The second was greeted, and the first is back: it is the second's entry that says it.
        let back = view(&[face(1)], apart.clone());
        assert!(others(&[face(2)], &back), "said of the later one alone");
        assert!(!to(&[face(2)], &json!([])), "it may be the same one, back");
        let mut back = face(2);
        back["face"]["was"] = json!([1]);
        assert!(!to(&[back], &json!([])));
        assert!(to(&[face(2), face(3)], &apart), "two others");
        assert!(!to(&[face(1), face(2)], &apart), "one of them heard it");
        assert!(!to(&[face(2), face(4)], &apart), "one of them may have");
    }

    #[test]
    fn a_name_says_it_before_a_number_does() {
        let to = |now: &[Value]| others(&[named(1, ANA)], &view(now, json!([])));
        assert!(!to(&[named(2, ANA)]));
        assert!(to(&[named(2, BEN)]));
        assert!(!to(&[face(2)]));
        assert!(to(&[named(3, BEN), named(4, "p-0000000000000014")]));
    }

    /// Nobody seen then, a world that gives no numbers, or as many as it tells of, then or now: it isn't sure.
    #[test]
    fn what_was_not_seen_is_not_sure() {
        let ben = |n| named(n, BEN);
        let now = view(&[ben(9)], json!([]));
        assert!(!others(&[], &now));
        assert!(!others(&[json!({"track": "f1"})], &now));
        let four = |ana| [named(1, ana), named(2, ana), named(3, ana), named(4, ana)];
        assert!(!others(&four(ANA), &now));
        assert!(!others(&[ben(9)], &view(&four(ANA), json!([]))));
        assert!(others(&[named(1, ANA)], &now));
    }
}
