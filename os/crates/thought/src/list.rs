//! What the thinking has taken from the world's list of what happened (`world/state`'s `happened`), and what a whole thought was told of it: one list, two numbers
//! (the PM and Stage on #13331, 31 December).
//!
//! The list holds 64 entries and is full after some two minutes at a desk, and a thought may come later than that. So each entry is taken as the world tells it, which is
//! far oftener, and is kept here until a thought that came whole was given it. What gave way in the list meanwhile is here still.
use pai_msgs::{Happened, WorldEventKind};
use serde_json::Value;

/// The kinds that are taken from the list. All else still comes from its own topic.
fn is_taken(kind: WorldEventKind) -> bool {
    kind == WorldEventKind::Found
}

/// How far it has come in the list.
#[derive(Debug, Default)]
pub struct Taken {
    /// The number of the newest entry that it has seen.
    n: u64,
    /// The newest that stood in the world as a thought began that came whole.
    told: Option<u64>,
}

impl Taken {
    /// Goes on where a thinking before this one had been told, by what that said last (`mind/state`'s `told`): what has happened since is new to this one as well.
    pub fn from(told: Option<u64>) -> Self {
        Self {
            n: told.unwrap_or(0),
            told,
        }
    }

    /// What is new in the list since it last looked, in its order. A list that counts lower than what was taken is of a lamp that began anew: then all of it is.
    pub fn takes(&mut self, world: &Value) -> Vec<Happened> {
        let happened = &world["happened"];
        let Some(n) = happened["n"].as_u64() else {
            return Vec::new();
        };
        if n < self.n {
            *self = Self::default();
        }
        let after = std::mem::replace(&mut self.n, n);
        let entries = happened["entries"].as_array().into_iter().flatten();
        entries
            .filter(|told| told["n"].as_u64().is_some_and(|n| n > after))
            // One that this program can't read is of a kind it doesn't know.
            .filter_map(|told| serde_json::from_value::<Happened>(told.clone()).ok())
            .filter(|told| is_taken(told.kind))
            .collect()
    }

    /// A thought came whole that was given `world` as it began.
    pub fn is_told(&mut self, world: &Value) {
        if let Some(n) = world["happened"]["n"].as_u64().filter(|n| *n <= self.n) {
            self.told = self.told.max(Some(n));
        }
    }

    /// The number of the last entry that a whole thought was told.
    pub fn told(&self) -> Option<u64> {
        self.told
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn list(n: u64, finds: &[u64]) -> Value {
        let find = |n: &u64| json!({"n": n, "kind": "found", "at_us": 100 + n, "since_us": 50, "found": {"what": format!("gone, cup {n}"), "thing": true}});
        let mut entries: Vec<_> = finds.iter().map(find).collect();
        entries.push(json!({"n": n, "kind": "laughed", "at_us": 500, "since_us": 500}));
        json!({"happened": {"n": n, "entries": entries}})
    }

    fn numbers(taken: Vec<Happened>) -> Vec<u64> {
        taken.into_iter().map(|told| told.n).collect()
    }

    /// Each find is taken once, however often the world says the list again and though it has long gone from it; a lamp that began anew counts from the start.
    #[test]
    fn each_entry_is_taken_once() {
        let mut taken = Taken::default();
        assert_eq!(numbers(taken.takes(&list(3, &[1, 2]))), [1, 2]);
        assert_eq!(numbers(taken.takes(&list(3, &[1, 2]))), [0; 0]);
        assert_eq!(numbers(taken.takes(&list(90, &[2, 40, 88]))), [40, 88]);
        // No world for a moment is no list that began anew.
        assert_eq!(numbers(taken.takes(&Value::Null)), [0; 0]);
        assert_eq!(numbers(taken.takes(&list(91, &[88]))), [0; 0]);
        assert_eq!(numbers(taken.takes(&list(2, &[1]))), [1]);
        assert_eq!(taken.told(), None);
    }

    /// Told is what stood there as a thought began, once that came whole. The next thinking goes on from there.
    #[test]
    fn what_was_told_is_not_new_to_the_next_one() {
        let mut taken = Taken::default();
        let began = list(5, &[1, 4]);
        taken.takes(&began);
        taken.takes(&list(9, &[4, 8]));
        assert_eq!(taken.told(), None);
        taken.is_told(&began);
        assert_eq!(taken.told(), Some(5));
        // One that had begun earlier takes nothing back.
        taken.is_told(&list(2, &[1]));
        assert_eq!(taken.told(), Some(5));
        let mut next = Taken::from(taken.told());
        assert_eq!(numbers(next.takes(&list(9, &[4, 8]))), [8]);
        assert_eq!(
            numbers(Taken::from(Some(700)).takes(&list(9, &[4, 8]))),
            [4, 8]
        );
    }
}
