//! What the thinking has taken from the world's list of what happened (`world/state`'s `happened`), and what a whole thought was told of it: one list, two numbers
//! (the PM and Stage on #13331, 31 December).
//!
//! The list holds 64 entries and is full after some two minutes at a desk, and a thought may come later than that. So each entry is taken as the world tells it, which is
//! far oftener, and is kept here until a thought that came whole was given it. What gave way in the list meanwhile is here still.
use pai_msgs::{Happened, WorldEventKind, WorldHappened};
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
    /// The entries taken, by number, with when each was so: one that the world takes back is let go of here as well.
    kept: Vec<(u64, u64)>,
    /// When its own finds were so that no entry has named yet. It has them already: the entry only gives each its number, and nothing waits for one that never comes, as
    /// where the world went down with it (Reviewer 5 on #13331).
    own: Vec<u64>,
}

/// What the list brings.
#[derive(Debug, Default)]
pub struct News {
    pub new: Vec<Happened>,
    /// When those were so that were taken and aren't so any more (contract 0.586): their yes to be seen at it is gone, or it was forgotten.
    pub taken_back: Vec<u64>,
}

impl Taken {
    /// Goes on where a thinking before this one had been told, by what that said last (`mind/state`'s `told`): what has happened since is new to this one as well.
    pub fn from(told: Option<u64>) -> Self {
        Self {
            n: told.unwrap_or(0),
            told,
            kept: Vec::new(),
            own: Vec::new(),
        }
    }

    /// A look of this thinking's own found something at `at_us`, and it is taken as found.
    pub fn finds(&mut self, at_us: u64) {
        self.own.push(at_us);
        let most = WorldHappened::FOUND_KEPT;
        self.own.drain(..self.own.len().saturating_sub(most));
    }

    /// What is new in the list since it last looked, in its order. A list that counts lower than what was taken is of a lamp that began anew: then all of it is.
    pub fn takes(&mut self, world: &Value) -> News {
        let happened = &world["happened"];
        let Some(n) = happened["n"].as_u64() else {
            return News::default();
        };
        if n < self.n {
            let own = std::mem::take(&mut self.own);
            *self = Self {
                own,
                ..Self::default()
            };
        }
        let after = std::mem::replace(&mut self.n, n);
        let entries = happened["entries"].as_array().into_iter().flatten();
        let new: Vec<Happened> = entries
            .filter(|told| told["n"].as_u64().is_some_and(|n| n > after))
            // One that this program can't read is of a kind it doesn't know.
            .filter_map(|told| serde_json::from_value::<Happened>(told.clone()).ok())
            .filter(|told| is_taken(told.kind))
            .collect();
        let back = happened["taken_back"].as_array();
        let is_back = |n: u64| back.is_some_and(|back| back.iter().any(|one| *one == n));
        let gone = self.kept.extract_if(.., |(n, _)| is_back(*n));
        let taken_back = gone.map(|(_, at_us)| at_us).collect();
        self.kept
            .extend(new.iter().map(|told| (told.n, told.at_us)));
        // As many as may ever stand in the list: one that was taken back longer ago the world names no more either.
        let most = WorldHappened::ENTRIES_MOST + WorldHappened::FOUND_KEPT;
        self.kept.drain(..self.kept.len().saturating_sub(most));
        let mut new = new;
        new.retain(|told| {
            let its = self.own.iter().position(|at_us| *at_us == told.at_us);
            its.map(|at| self.own.remove(at)).is_none()
        });
        News { new, taken_back }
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

    fn numbers(taken: News) -> Vec<u64> {
        taken.new.into_iter().map(|told| told.n).collect()
    }

    /// One that the world takes back goes here too, once, though it had been taken; one that only gave way to newer ones stays.
    #[test]
    fn what_the_world_takes_back_is_let_go_of() {
        let mut taken = Taken::default();
        taken.takes(&list(5, &[1, 4]));
        let mut world = list(9, &[8]);
        world["happened"]["taken_back"] = json!([2, 4]);
        for back in [vec![104], vec![]] {
            assert_eq!(taken.takes(&world).taken_back, back);
        }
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

    /// Its own find is taken as it is found; its entry isn't new then, and is let go of like any other once the world takes it back.
    #[test]
    fn its_own_find_only_gets_its_number_from_the_list() {
        let mut taken = Taken::default();
        taken.finds(104);
        assert_eq!(numbers(taken.takes(&list(5, &[1, 4]))), [1]);
        let mut world = list(6, &[1]);
        world["happened"]["taken_back"] = json!([4]);
        assert_eq!(taken.takes(&world).taken_back, [104]);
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
