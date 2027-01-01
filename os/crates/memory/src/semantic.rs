//! Finding a known person's kept things by meaning (#9388, chunk 1), off
//! unless `PAI_MEMORY_SEMANTIC=on`: "what am I allergic to?" finds
//! "allergic to peanuts" though they share few words.
//!
//! [`Semantic`] is the only thing the rest of memory calls. It takes ids,
//! words and a person, never vectors: a backend keeps its own. The backend
//! is chosen in one place, [`from_env`], by `PAI_MEMORY_SEMANTIC_BACKEND`
//! (`local`, the default, or `cloud`): [`local::Local`] runs a model on the
//! lamp and keeps its vectors in the Days database; [`cloud::Cloud`] is the
//! place a relay-backed hosted memory goes, not connected yet.
//!
//! Days calls it at three points: each kept thing of a known person is
//! indexed as it is written ([`Days::add`](crate::days::Days)); every kept
//! thing removed, by any path, is told to [`Semantic::forget`] before the
//! request's answer ([`Days::semantic_forgotten`]); `{"op":"semantic"}`
//! asks [`Semantic::find`] ([`Days::semantic_find`]). Off, none of it runs,
//! nothing is written and `semantic` is an unknown op, as before.
pub mod cloud;
pub mod local;

use crate::{
    days::{Days, Error, Result},
    store::Person,
};
use rusqlite::Connection;
use std::path::Path;

/// `on` turns it on; unset, empty or `off` leaves it off.
pub const SWITCH: &str = "PAI_MEMORY_SEMANTIC";
/// `local` (the default) or `cloud`; the app sets it later.
pub const BACKEND: &str = "PAI_MEMORY_SEMANTIC_BACKEND";
/// The local model's directory: [`local::MODEL_FILE`] and
/// [`local::TOKENIZER_FILE`].
pub const MODEL: &str = "PAI_MEMORY_SEMANTIC_MODEL";
/// Their pinned SHA-256s, lower-case hex.
pub const MODEL_SHA256: &str = "PAI_MEMORY_SEMANTIC_MODEL_SHA256";
pub const TOKENIZER_SHA256: &str = "PAI_MEMORY_SEMANTIC_TOKENIZER_SHA256";

/// The most a `semantic` request answers.
pub const MOST_FOUND: usize = 20;

/// A meaning search's backend. A person is a known person's own scope or
/// the room's (contract 0.239), never a rules scope.
pub trait Semantic: Send {
    /// `local` or `cloud`, for the start line.
    fn name(&self) -> &'static str;
    /// Made ready on the Days database once, as the switch is read.
    fn open(&mut self, _db: &Connection) -> Result<()> {
        Ok(())
    }
    /// `person`'s kept thing `id`, with its words, findable from now on.
    /// Called inside the transaction that writes it.
    fn index(&mut self, db: &Connection, person: &Person, id: u64, text: &str) -> Result<()>;
    /// `person`'s kept things `ids` are gone from Days: let them go too.
    fn forget(&mut self, db: &Connection, person: &Person, ids: &[u64]) -> Result<()>;
    /// At most `k` of `person`'s kept things by meaning, closest first,
    /// each with its score; with `exchanges`, their exchanges too when the
    /// backend indexes them (exchange indexing).
    fn find(
        &mut self,
        db: &Connection,
        person: &Person,
        query: &str,
        k: usize,
        exchanges: bool,
    ) -> Result<Vec<(u64, f32)>>;
    /// [`Self::find`], its question waited on at most `within` (a turn's
    /// hits, `PAI_MEMORY_HITS_MEANING`): none when it is not ready by
    /// then. A backend that can't cut answers whole.
    fn find_within(
        &mut self,
        db: &Connection,
        person: &Person,
        query: &str,
        k: usize,
        exchanges: bool,
        _within: std::time::Duration,
    ) -> Result<Option<Vec<(u64, f32)>>> {
        self.find(db, person, query, k, exchanges).map(Some)
    }
    /// [`Self::find`] in each of `scopes`, for one question: a backend that
    /// reads it on the lamp reads it once. With `days`, the first and the last,
    /// the closest of those days: of the closest of all time, a day long ago
    /// may have none. A backend that can't tell a day finds as without.
    /// A local model reports how long the caller waited for the query vector, before
    /// comparing it with stored vectors. Other backends leave the measurement absent.
    fn find_in(
        &mut self,
        db: &Connection,
        scopes: &[&Person],
        query: &str,
        _days: Option<(&str, &str)>,
        k: usize,
        _vector_wait: &mut Option<std::time::Duration>,
    ) -> Result<Vec<Vec<(u64, f32)>>> {
        (scopes.iter())
            .map(|scope| self.find(db, scope, query, k, true))
            .collect()
    }
    /// The question's vector is begun beside whatever else is asked, for the
    /// find of the same question that comes next.
    fn begin(&mut self, _query: &str) {}
    /// Ready to read when the backend has made what it was given, so that the
    /// memory's loop comes to [`Self::idle`] then.
    fn made(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        None
    }
    /// Nobody asks anything now: what isn't findable yet may be made so.
    fn idle(&mut self, _db: &Connection, _scopes: &[Person]) -> Result<()> {
        Ok(())
    }
}

/// The backend the environment asks for, or none while the switch is off.
/// One that can't start is an error to say; memory serves on without it.
pub fn from_env(
    get: impl Fn(&str) -> Option<String>,
) -> std::result::Result<Option<Box<dyn Semantic>>, String> {
    match get(SWITCH).as_deref() {
        None | Some("" | "off") => return Ok(None),
        Some("on") => {}
        Some(_) => return Err(format!("{SWITCH} is not on or off")),
    }
    match get(BACKEND).as_deref() {
        None | Some("" | "local") => {
            let (Some(dir), Some(model), Some(tokenizer)) =
                (get(MODEL), get(MODEL_SHA256), get(TOKENIZER_SHA256))
            else {
                return Err(format!(
                    "the local backend needs {MODEL}, {MODEL_SHA256} and {TOKENIZER_SHA256}"
                ));
            };
            Ok(Some(Box::new(
                local::Local::open(Path::new(&dir), &model, &tokenizer)?.with_exchanges(true),
            )))
        }
        Some("cloud") => Ok(Some(Box::new(cloud::Cloud))),
        Some(_) => Err(format!("{BACKEND} is not local or cloud")),
    }
}

/// Each kept thing removed while the switch is on, by any path, in the
/// transaction that removes it; told to the backend after the request.
const GONE: &str = "CREATE TEMP TABLE IF NOT EXISTS semantic_gone(person TEXT NOT NULL, id INTEGER NOT NULL);
CREATE TEMP TRIGGER IF NOT EXISTS semantic_gone_kept AFTER DELETE ON main.entries WHEN old.kind='kept'
BEGIN INSERT INTO semantic_gone(person,id) VALUES(old.person,old.id); END;";

fn known(person: &Person) -> bool {
    pai_msgs::known::is_person_id(person.as_str())
}

/// Whose lines are found by meaning: a known person's own and the room's.
fn findable(person: &Person) -> bool {
    known(person) || person.as_str() == Person::EVERYONE
}

/// [`Days::add`](crate::days::Days)'s call: a known person's kept thing (or,
/// with exchange indexing, an exchange's `heard`) is indexed in its own write. A failure never costs the keep: a local
/// vector missing is made at the next find.
pub(crate) fn index(
    backend: &mut Option<Box<dyn Semantic>>,
    db: &Connection,
    person: &Person,
    id: u64,
    text: &str,
) {
    if let Some(backend) = backend
        && !text.is_empty()
        && findable(person)
    {
        let _ = backend.index(db, person, id, text);
    }
}

impl Days {
    /// Switches meaning search on with `backend` ([`from_env`]).
    pub fn enable_semantic(&mut self, mut backend: Box<dyn Semantic>) -> Result<()> {
        backend.open(&self.db)?;
        self.db.execute_batch(GONE)?;
        self.semantic = Some(backend);
        Ok(())
    }

    pub fn semantic_on(&self) -> bool {
        self.semantic.is_some()
    }

    /// `person`'s own active kept things closest in meaning to `query`, at
    /// most `limit`: what `{"op":"semantic"}` answers, whose reader (the
    /// voice's recall, #9388 chunk 2) tells kept things only, so an exchange
    /// found by exchange indexing never takes a kept thing's place. Whatever a
    /// backend gives, only ids that are still this person's own active kept
    /// things are answered.
    pub fn semantic_find(
        &mut self,
        person: &Person,
        query: &str,
        limit: usize,
    ) -> Result<Vec<(u64, f32)>> {
        self.semantic_find_in(person, query, limit.min(MOST_FOUND), false)
    }

    /// [`Self::semantic_find`], with `exchanges` their own active exchanges
    /// too (with exchange indexing): a fused search's meaning list, which ranks
    /// lines of every kind.
    pub(crate) fn semantic_find_in(
        &mut self,
        person: &Person,
        query: &str,
        limit: usize,
        exchanges: bool,
    ) -> Result<Vec<(u64, f32)>> {
        Ok(self
            .semantic_find_within(person, query, limit, exchanges, None)?
            .unwrap_or_default())
    }

    /// [`Self::semantic_find_in`]; with `within`, none when the backend's
    /// question is not ready by then ([`Semantic::find_within`]).
    pub fn semantic_find_within(
        &mut self,
        person: &Person,
        query: &str,
        limit: usize,
        exchanges: bool,
        within: Option<std::time::Duration>,
    ) -> Result<Option<Vec<(u64, f32)>>> {
        if !known(person) {
            return Err(Error::new(
                "bad_person",
                "only a known person's own kept things are found by meaning",
            ));
        }
        if query.trim().is_empty() {
            return Err(Error::new("bad_request", "a semantic search needs a query"));
        }
        let Some(backend) = self.semantic.as_mut() else {
            return Err(Error::new("unknown_op", "the memory operation is unknown"));
        };
        let query = crate::search::past_address(query);
        let found = match within {
            None => backend.find(&self.db, person, query, limit, exchanges)?,
            Some(within) => {
                match backend.find_within(&self.db, person, query, limit, exchanges, within)? {
                    Some(found) => found,
                    None => return Ok(None),
                }
            }
        };
        let mut own = self.db.prepare(
            "SELECT EXISTS(SELECT 1 FROM entries WHERE person=?1 AND id=?2 AND (kind='kept' OR (?3 AND kind='exchange')) AND active=1)",
        )?;
        let mut answer = Vec::new();
        for (id, score) in found {
            if answer.len() < limit
                && own.query_row(rusqlite::params![person.as_str(), id, exchanges], |r| {
                    r.get::<_, bool>(0)
                })?
            {
                answer.push((id, score));
            }
        }
        Ok(Some(answer))
    }

    /// The lines of each of `scopes` closest in meaning to `query`, at most
    /// `limit` in each, closest first: kept things and exchanges. None in any
    /// while meaning search is off or can't answer: words and names still do.
    pub(crate) fn meant_in(
        &mut self,
        scopes: &[&Person],
        query: &str,
        days: Option<(&str, &str)>,
        limit: usize,
        vector_wait: &mut Option<std::time::Duration>,
    ) -> Vec<Vec<u64>> {
        let found = (self.semantic.as_mut())
            .filter(|_| scopes.iter().all(|scope| findable(scope)))
            .and_then(|backend| {
                backend
                    .find_in(&self.db, scopes, query, days, limit, vector_wait)
                    .ok()
            });
        found.map_or_else(
            || vec![Vec::new(); scopes.len()],
            |found| {
                (found.into_iter())
                    .map(|one| {
                        (one.into_iter())
                            .filter(|&(_, score)| score > 0.0)
                            .map(|(id, _)| id)
                            .collect()
                    })
                    .collect()
            },
        )
    }

    /// The question's meaning begun ([`Semantic::begin`]).
    pub(crate) fn meaning_begins(&mut self, query: &str) {
        if let Some(backend) = self.semantic.as_mut() {
            backend.begin(query);
        }
    }

    /// Ready to read when [`Self::semantic_idle`] has more to do ([`Semantic::made`]).
    pub fn semantic_made(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        self.semantic.as_ref()?.made()
    }

    /// Nobody asks anything now: lines not findable by meaning yet, as those
    /// from before the room's were, are made so ([`Semantic::idle`]).
    pub fn semantic_idle(&mut self) -> Result<()> {
        let Some(backend) = self.semantic.as_mut() else {
            return Ok(());
        };
        let scopes: Vec<Person> = self
            .db
            .prepare("SELECT person FROM people ORDER BY person")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .iter()
            .filter_map(|person| Person::new(person))
            .filter(findable)
            .collect();
        backend.idle(&self.db, &scopes)
    }

    /// Tells the backend the known people's kept things removed since the
    /// last time, after each request. One it can't take is told again
    /// after the next.
    pub fn semantic_forgotten(&mut self) {
        let Some(backend) = self.semantic.as_mut() else {
            return;
        };
        let Ok(gone) = self
            .db
            .prepare("SELECT DISTINCT person,id FROM semantic_gone ORDER BY person,id")
            .and_then(|mut rows| {
                rows.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u64>(1)?)))?
                    .collect::<rusqlite::Result<Vec<_>>>()
            })
        else {
            return;
        };
        let mut people: std::collections::BTreeMap<String, Vec<u64>> = Default::default();
        for (person, id) in gone {
            people.entry(person).or_default().push(id);
        }
        for (person, ids) in people {
            let told = match Person::new(&person) {
                Some(person) if known(&person) => backend.forget(&self.db, &person, &ids).is_ok(),
                // The room's, a guest's or a rules scope: never indexed.
                _ => true,
            };
            if told {
                let _ = self
                    .db
                    .execute("DELETE FROM semantic_gone WHERE person=?1", [&person]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        local::{Embed, Local},
        *,
    };
    use crate::store::{Kind, LocalTime, Options};
    use serde_json::json;
    use std::{
        fs,
        sync::{Arc, Mutex},
    };

    const NOW: u64 = 1_791_892_800_000;
    const WIDTH: usize = 64;

    /// A deterministic stand-in for the model: a bag of words, each word
    /// first read as its meaning by a small table, so a question in other
    /// words lands on the same dimensions. No model file is needed.
    fn fake(text: &str) -> std::result::Result<Vec<f32>, String> {
        let mut vector = vec![0f32; WIDTH];
        for word in text
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
        {
            let meaning = match word {
                "dessert" | "pudding" | "crumble" | "cake" | "sweet" => "sweet",
                "allergic" | "allergy" | "allergies" | "peanuts" | "nuts" => "allergy",
                "job" | "work" | "architect" | "engineer" => "work",
                "breakfast" | "porridge" | "eat" => "breakfast",
                "dish" | "meal" | "dinner" | "cooking" | "crab" | "salad" => "food",
                "what" | "which" | "do" | "i" | "my" | "am" | "is" | "to" | "a" | "the"
                | "like" | "love" => continue,
                other => other,
            };
            let at = meaning
                .bytes()
                .fold(7usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize))
                % WIDTH;
            vector[at] += 1.0;
        }
        Ok(vector)
    }

    fn open(name: &str) -> (Days, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("lamp-semantic-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let options = Options {
            dir: dir.clone(),
            keep_days: 30,
            local: LocalTime::Offset(0),
        };
        (Days::open(options, NOW).unwrap(), dir)
    }

    fn on(store: &mut Days) {
        store
            .enable_semantic(Box::new(Local::new("fake", Box::new(fake))))
            .unwrap();
    }

    fn on_with_exchanges(store: &mut Days) {
        let backend = Local::new("fake", Box::new(fake)).with_exchanges(true);
        store.enable_semantic(Box::new(backend)).unwrap();
    }

    fn vectors(store: &Days) -> u64 {
        store
            .db
            .query_row("SELECT count(*) FROM semantic_vectors", [], |r| r.get(0))
            .unwrap()
    }

    /// Known people's active kept things with no vector yet.
    fn missing(store: &Days) -> Vec<String> {
        store
            .db
            .prepare("SELECT DISTINCT e.person FROM entries e WHERE e.kind='kept' AND e.active=1 AND e.person LIKE 'p-%' AND NOT EXISTS (SELECT 1 FROM semantic_vectors v WHERE v.rid=e.rid)")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    /// Finds until the embedding thread has made every known person's
    /// vectors: a find never makes one itself.
    fn ready(store: &mut Days) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let people = missing(store);
            if people.is_empty() {
                return;
            }
            assert!(std::time::Instant::now() < until, "never made: {people:?}");
            for person in people {
                store
                    .semantic_find(&Person::new(&person).unwrap(), "anything", 1)
                    .unwrap();
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn olivia() -> Person {
        Person::new("p-b2471d941bf88836").unwrap()
    }

    fn minh() -> Person {
        Person::new("p-0123456789abcdef").unwrap()
    }

    fn ids(found: Vec<(u64, f32)>) -> Vec<u64> {
        found.into_iter().map(|(id, _)| id).collect()
    }

    #[test]
    fn a_question_in_other_words_finds_the_person_s_own_kept_thing() {
        let (mut store, dir) = open("meaning");
        on(&mut store);
        let crumble = store
            .remember(&olivia(), NOW, "I love apple crumble")
            .unwrap();
        store.remember(&olivia(), NOW, "My car is blue").unwrap();
        let peanuts = store
            .remember(&olivia(), NOW, "Allergic to peanuts")
            .unwrap();
        ready(&mut store);
        assert_eq!(
            ids(store
                .semantic_find(&olivia(), "which dessert do I like?", 1)
                .unwrap()),
            [crumble]
        );
        assert_eq!(vectors(&store), 3, "each made once");
        assert_eq!(
            ids(store
                .semantic_find(&olivia(), "what am I allergic to?", 1)
                .unwrap()),
            [peanuts]
        );
        // The words share none: whole-word search finds nothing.
        let ask = crate::store::Ask {
            query: Some("dessert"),
            day: None,
            limit: 6,
            max_bytes: 2400,
        };
        assert!(store.recall(&olivia(), &ask).unwrap().is_empty());
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_the_person_s_own_scope_is_searched() {
        let (mut store, dir) = open("scope");
        on(&mut store);
        let room = Person::everyone();
        store
            .remember(&minh(), NOW, "pudding is my favourite")
            .unwrap();
        store.remember(&room, NOW, "the dessert is cake").unwrap();
        ready(&mut store);
        let mine = store.remember(&olivia(), NOW, "my car is blue").unwrap();
        ready(&mut store);
        let found = ids(store.semantic_find(&olivia(), "dessert", 5).unwrap());
        assert_eq!(found, [mine], "Minh's and the room's are never found");
        for scope in [
            room,
            Person::new("r-b2471d941bf88836").unwrap(),
            Person::new("guest").unwrap(),
        ] {
            let refused = store.semantic_find(&scope, "dessert", 5).unwrap_err();
            assert_eq!(refused.code, "bad_person", "{}", scope.as_str());
        }
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_replaced_kept_thing_is_found_by_its_new_version_only() {
        let (mut store, dir) = open("replaced");
        on(&mut store);
        let old = store
            .remember(&olivia(), NOW, "I work as an engineer")
            .unwrap();
        let new = store
            .remember_replacing(&olivia(), NOW, "I work as an architect", &[], old, &[old])
            .unwrap();
        ready(&mut store);
        assert_eq!(
            ids(store.semantic_find(&olivia(), "my job", 5).unwrap()),
            [new]
        );
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// With exchanges indexed, what a person said is found by
    /// meaning, their own only, and a find never writes; off, exchanges
    /// are never indexed.
    #[test]
    fn an_exchange_is_found_by_meaning_only_with_the_switch() {
        let breakfast = "what do I eat for breakfast";
        for exchanges in [true, false] {
            let (mut store, dir) = open(&format!("exchanges-{exchanges}"));
            store
                .enable_semantic(Box::new(
                    Local::new("fake", Box::new(fake)).with_exchanges(exchanges),
                ))
                .unwrap();
            let said = store
                .append(
                    &olivia(),
                    NOW,
                    "I have porridge every morning at seven",
                    "Okay.",
                    &[],
                )
                .unwrap();
            // Another person's, the room's, and one with none of the person's words.
            let minh_said = store
                .append(&minh(), NOW, "porridge for breakfast", "Okay.", &[])
                .unwrap();
            store
                .append(
                    &Person::everyone(),
                    NOW,
                    "porridge for breakfast",
                    "Okay.",
                    &[],
                )
                .unwrap();
            let lamp_only = store
                .append(&olivia(), NOW, "", "Breakfast is porridge.", &[])
                .unwrap();
            let car = store.remember(&olivia(), NOW, "My car is blue").unwrap();
            let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
            let found = loop {
                let found = ids(store
                    .semantic_find_in(&olivia(), breakfast, 5, true)
                    .unwrap());
                if found.len() == if exchanges { 2 } else { 1 } {
                    break found;
                }
                assert!(std::time::Instant::now() < until, "never made: {found:?}");
                std::thread::sleep(std::time::Duration::from_millis(5));
            };
            if exchanges {
                assert_eq!(found, [said, car], "never the lamp's own words");
                assert!(!found.contains(&lamp_only));
                let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
                while ids(store.semantic_find_in(&minh(), breakfast, 5, true).unwrap())
                    != [minh_said]
                {
                    assert!(std::time::Instant::now() < until, "Minh's never made");
                }
                let written = vectors(&store);
                store
                    .semantic_find_in(&olivia(), breakfast, 5, true)
                    .unwrap();
                assert_eq!(vectors(&store), written, "a find never writes");
                store.remember(&olivia(), NOW, "My bike is red").unwrap();
                assert!(vectors(&store) >= 3, "the next write writes what was held");
            } else {
                assert_eq!(found, [car], "only kept things, as before");
                assert_eq!(vectors(&store), 1);
            }
            drop(store);
            fs::remove_dir_all(dir).unwrap();
        }
    }

    /// `{"op":"semantic"}` (`semantic_find`), what the voice's recall asks
    /// without fused recall and reads for kept things only,
    /// answers kept things only with exchanges indexed:
    /// closer exchanges never push a kept thing out of its places.
    #[test]
    fn exchanges_never_crowd_kept_things_out_of_the_semantic_op() {
        let (mut store, dir) = open("exchanges-crowd");
        store
            .enable_semantic(Box::new(
                Local::new("fake", Box::new(fake)).with_exchanges(true),
            ))
            .unwrap();
        let mut said = vec![];
        for n in 0..6 {
            let heard = format!("porridge for breakfast, I eat porridge {n}");
            said.push(store.append(&olivia(), NOW, &heard, "Okay.", &[]).unwrap());
        }
        let kept = store
            .remember(&olivia(), NOW, "Breakfast is toast")
            .unwrap();
        let question = "what do I eat for breakfast";
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        // The fused search's list holds the exchanges, closer than the kept thing.
        let fused = loop {
            let found = ids(store
                .semantic_find_in(&olivia(), question, 3, true)
                .unwrap());
            if found.len() == 3 && found.iter().all(|id| said.contains(id)) {
                break found;
            }
            assert!(std::time::Instant::now() < until, "never made: {found:?}");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert!(!fused.contains(&kept));
        // The op the voice's recall asks: the kept thing, never an exchange.
        loop {
            let found = ids(store.semantic_find(&olivia(), question, 3).unwrap());
            assert!(found.iter().all(|id| !said.contains(id)), "{found:?}");
            if found == [kept] {
                break;
            }
            assert!(
                std::time::Instant::now() < until,
                "kept never made: {found:?}"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// A backend that records what it is told to forget, the seam a cloud
    /// backend takes.
    type Gone = Arc<Mutex<Vec<(String, Vec<u64>)>>>;
    struct Told(Gone);

    impl Semantic for Told {
        fn name(&self) -> &'static str {
            "told"
        }
        fn index(&mut self, _: &Connection, _: &Person, _: u64, _: &str) -> Result<()> {
            Ok(())
        }
        fn forget(&mut self, _: &Connection, person: &Person, ids: &[u64]) -> Result<()> {
            self.0
                .lock()
                .unwrap()
                .push((person.as_str().into(), ids.to_vec()));
            Ok(())
        }
        fn find(
            &mut self,
            _: &Connection,
            _: &Person,
            _: &str,
            _: usize,
            _: bool,
        ) -> Result<Vec<(u64, f32)>> {
            Ok(vec![])
        }
    }

    /// Every path that removes kept things removes their vectors in its own
    /// transaction (the cascade), and tells the backend after it.
    #[test]
    fn every_forget_removes_the_vectors_and_is_told() {
        type Forget = fn(&mut Days, &[u64]);
        let paths: [(&str, Forget); 6] = [
            ("forget one item", |s, ids| {
                s.forget(&olivia(), ids[0]).unwrap();
            }),
            ("forget the last kept", |s, _| {
                s.forget_last(&olivia(), Some(Kind::Kept)).unwrap();
            }),
            ("forget everything of a person", |s, _| {
                s.forget_all(Some(&olivia())).unwrap();
            }),
            ("forget everything", |s, _| {
                s.forget_all(None).unwrap();
            }),
            ("the app's removal of a person", |s, _| {
                s.forget_person(&olivia()).unwrap();
            }),
            ("any other delete of an entry", |s, _| {
                s.db.execute("DELETE FROM entries WHERE kind='kept'", [])
                    .unwrap();
            }),
        ];
        for (name, forget) in paths {
            let (mut store, dir) = open("forget");
            on(&mut store);
            let a = store
                .remember(&olivia(), NOW, "allergic to peanuts")
                .unwrap();
            let b = store
                .remember(&olivia(), NOW + 1, "I love apple crumble")
                .unwrap();
            ready(&mut store);
            assert_eq!(vectors(&store), 2, "{name}");
            forget(&mut store, &[a, b]);
            let left: u64 = store
                .db
                .query_row("SELECT count(*) FROM entries WHERE kind='kept'", [], |r| {
                    r.get(0)
                })
                .unwrap();
            assert_eq!(
                vectors(&store),
                left,
                "{name}: no vector outlives its kept thing"
            );
            assert!(left < 2, "{name}: something was forgotten");
            store.semantic_forgotten();
            // Told: the same path with a backend that keeps its own.
            let told = Arc::new(Mutex::new(Vec::new()));
            store.enable_semantic(Box::new(Told(told.clone()))).unwrap();
            let c = store
                .remember(&olivia(), NOW + 2, "my car is blue")
                .unwrap();
            forget(&mut store, &[c]);
            store.semantic_forgotten();
            let told = told.lock().unwrap().clone();
            assert!(
                told.iter()
                    .any(|(person, ids)| person == olivia().as_str() && !ids.is_empty()),
                "{name}: {told:?}"
            );
            store.semantic_forgotten();
            let again: u64 = store
                .db
                .query_row("SELECT count(*) FROM semantic_gone", [], |r| r.get(0))
                .unwrap();
            assert_eq!(again, 0, "{name}: told once");
            drop(store);
            fs::remove_dir_all(dir).unwrap();
        }
    }

    /// A keep is never held by the model (#9388, the lead's call of 7 Dec):
    /// with the embedding thread stuck and its queue full, a keep still
    /// returns at once, the dropped ones are counted, and the next find
    /// makes them. A vector made for a row forgotten meanwhile is never
    /// written.
    #[test]
    fn a_full_index_queue_drops_and_never_blocks_the_keep() {
        let (gate, held) = std::sync::mpsc::channel::<()>();
        let held = Mutex::new(held);
        let stuck = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let stuck_for_embed = stuck.clone();
        let embed = Box::new(move |text: &str| {
            if stuck_for_embed.load(std::sync::atomic::Ordering::SeqCst) {
                let _ = held.lock().unwrap().recv();
            }
            fake(text)
        });
        let mut local = Local::with_queue("fake", embed, 2);
        let (mut store, dir) = open("queue");
        local.open(&store.db).unwrap();
        let person = olivia();
        let mut kept = vec![];
        // The keeps' own writes (a sync each) are not counted: only what
        // `index` adds to them.
        let mut indexing = std::time::Duration::ZERO;
        for n in 0..10u64 {
            let text = format!("kept thing {n}");
            let id = store.remember(&person, NOW + n, &text).unwrap();
            let started = std::time::Instant::now();
            local.index(&store.db, &person, id, &text).unwrap();
            indexing += started.elapsed();
            kept.push(id);
        }
        // `index` only tries the queue. A blocking send on the full queue
        // would hang this test until the gate opens below, which is never.
        // A send with a timeout of about 0.7 s or more per send (7 drops)
        // would trip this 5 s bound; build load would have to add 5 s to
        // ten calls that take about 1.5 ms (8075ed0d05, logged).
        eprintln!("ten index calls took {indexing:?}");
        assert!(indexing < std::time::Duration::from_secs(5), "{indexing:?}");
        // Two queued and at most one taken by the stuck thread.
        assert!(local.dropped() >= 7, "{}", local.dropped());
        assert_eq!(vectors(&store), 0, "nothing embedded on the keep");
        // One forgotten while queued: its late vector is never written.
        store.forget(&person, kept[0]).unwrap();
        stuck.store(false, std::sync::atomic::Ordering::SeqCst);
        drop(gate);
        // The dropped are queued again by later finds, and made off them.
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while local
            .find(&store.db, &person, "kept thing", 20, false)
            .unwrap()
            .len()
            < 9
        {
            assert!(std::time::Instant::now() < until, "{}", vectors(&store));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        local.settle(&store.db).unwrap();
        assert_eq!(vectors(&store), 9, "no vector for the forgotten row");
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// A write of what was made findable can fail: the disk is full, or somebody else reads the database.
    /// Nothing of it is lost, no line is embedded again, and the database isn't left in the middle of a write.
    #[test]
    fn what_could_not_be_written_is_written_later() {
        let (mut store, dir) = open("write-fails");
        let asked = Arc::new(Mutex::new(0));
        let counted = Arc::clone(&asked);
        let embed: Embed = Box::new(move |text: &str| {
            *counted.lock().unwrap() += 1;
            fake(text)
        });
        let mut local = Local::new("fake", embed).with_exchanges(true);
        local.open(&store.db).unwrap();
        for n in 0..3 {
            let text = format!("kept thing {n}");
            let id = store.remember(&olivia(), NOW + n, &text).unwrap();
            local.index(&store.db, &olivia(), id, &text).unwrap();
        }
        let before = vectors(&store);
        let reader = Connection::open(dir.join(crate::days::DATABASE)).unwrap();
        reader.execute_batch("BEGIN").unwrap();
        let _: u64 = reader
            .query_row("SELECT count(*) FROM entries", [], |r| r.get(0))
            .unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while local.settle(&store.db).is_ok() {
            assert!(std::time::Instant::now() < until, "nothing to write");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(store.db.is_autocommit(), "no write is left begun");
        assert_eq!(vectors(&store), before);
        reader.execute_batch("COMMIT").unwrap();
        while vectors(&store) < 3 {
            assert!(std::time::Instant::now() < until, "{}", vectors(&store));
            local.idle(&store.db, &[olivia()]).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(*asked.lock().unwrap(), 3, "each line once");
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// A backlog is never embedded by a find (#9388): with BACKLOG kept
    /// before the switch was on, every find embeds its question alone on
    /// the caller's thread and answers from the vectors there are; the
    /// embedding thread fills the rest, each line once, and a later find
    /// answers all. Checked by which thread embedded what and by counts
    /// (a 400 ms bound per find failed under build load). The one clock is
    /// a hang guard. That the question goes ahead of the fill is tested in
    /// local.rs, by order alone.
    #[test]
    fn a_find_never_embeds_the_backlog_and_answers_once_it_is_filled() {
        // More than twice FILL_PER_FIND, so later finds ask while the fill
        // is still running.
        const BACKLOG: u64 = 40;
        let (mut store, dir) = open("backlog");
        for n in 0..BACKLOG {
            store
                .remember(&olivia(), NOW + n, &format!("kept thing {n}"))
                .unwrap();
        }
        type Calls = Arc<Mutex<Vec<(std::thread::ThreadId, String)>>>;
        let calls: Calls = Default::default();
        let told = calls.clone();
        // A slow model, so the fill is still running while later finds ask.
        let slow = Box::new(move |text: &str| {
            told.lock()
                .unwrap()
                .push((std::thread::current().id(), text.to_owned()));
            std::thread::sleep(std::time::Duration::from_millis(50));
            fake(text)
        });
        store
            .enable_semantic(Box::new(Local::new("fake", slow)))
            .unwrap();
        let caller = std::thread::current().id();
        // What one find embedded on the caller's thread: its question only,
        // and how many fill lines started between the find's start and it,
        // logged for every find. The question goes first (`asking`,
        // local.rs). This test used to bound that count at 4. CI tripped it
        // at 7 on two loaded ARM64 runners (#9674: runs 48601980724 and
        // 48605392856, 11 Dec), with the settle before `asking` stalled,
        // so it is dropped, as this note said it should be. The two local.rs
        // tests (`a_question_starts_before_the_next_queued_line`,
        // `a_queued_line_waits_while_a_question_is_asking`) catch the same
        // faults by order, without a clock.
        let find = |store: &mut Days| {
            let before = calls.lock().unwrap().len();
            let found = store
                .semantic_find(&olivia(), "kept thing", MOST_FOUND)
                .unwrap();
            let calls = calls.lock().unwrap();
            let inline: Vec<String> = calls[before..]
                .iter()
                .filter(|(thread, _)| *thread == caller)
                .map(|(_, text)| text.clone())
                .collect();
            assert_eq!(inline, ["kept thing"], "only the question, inline");
            let ahead = calls[before..]
                .iter()
                .take_while(|(thread, _)| *thread != caller)
                .count();
            eprintln!("{ahead} fill lines started before the question");
            found
        };
        let filling = std::time::Instant::now();
        let first = find(&mut store);
        // Nothing the embedding thread made is written before the next
        // find's settle: the first answers from no vectors at all.
        assert!(first.is_empty(), "{first:?}");
        assert_eq!(vectors(&store), 0, "nothing made inline");
        // A hang guard only: each line waits for a find's question, so the
        // fill moves about one line per find cycle, about 4 s here, logged
        // below.
        let until = filling + std::time::Duration::from_secs(60);
        loop {
            let found = find(&mut store);
            // A find settles before it searches: it answers from exactly
            // the vectors written by then.
            let made = vectors(&store);
            assert_eq!(found.len() as u64, made.min(MOST_FOUND as u64), "{made}");
            if made == BACKLOG {
                break;
            }
            assert!(std::time::Instant::now() < until, "{made}");
            // A pause between finds so the loop does not spin; its length
            // changes nothing checked.
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        eprintln!("the fill took {:?}", filling.elapsed());
        // Each backlog line embedded once, all off the caller's thread.
        let mut lines: Vec<String> = calls
            .lock()
            .unwrap()
            .iter()
            .filter(|(thread, _)| *thread != caller)
            .map(|(_, text)| text.clone())
            .collect();
        lines.sort();
        let mut kept: Vec<String> = (0..BACKLOG).map(|n| format!("kept thing {n}")).collect();
        kept.sort();
        assert_eq!(lines, kept);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Count query embeddings separately from indexing by resetting after ready.
    fn counting() -> (Embed, Arc<Mutex<usize>>) {
        let asked = Arc::new(Mutex::new(0));
        let count = asked.clone();
        let embed: Embed = Box::new(move |text: &str| {
            *count.lock().unwrap() += 1;
            fake(text)
        });
        (embed, asked)
    }

    #[test]
    fn each_search_embeds_its_own_question() {
        const QUESTION: &str = "which dessert do I like?";
        let (mut store, dir) = open("repeat-query");
        let (embed, asked) = counting();
        store
            .enable_semantic(Box::new(Local::new("fake", embed)))
            .unwrap();
        let crumble = store
            .remember(&olivia(), NOW, "I love apple crumble")
            .unwrap();
        ready(&mut store);
        *asked.lock().unwrap() = 0;
        let first = store.semantic_find(&olivia(), QUESTION, 1).unwrap();
        let again = store
            .semantic_find(&olivia(), "  WHICH dessert   do I like?", 1)
            .unwrap();
        assert_eq!(ids(first.clone()), [crumble]);
        assert_eq!(first, again);
        // The same query still searches only Minh's entries.
        assert!(
            store
                .semantic_find(&minh(), QUESTION, 1)
                .unwrap()
                .is_empty()
        );
        assert_eq!(*asked.lock().unwrap(), 3);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn forgetting_drops_only_the_forgotten_lines_vector() {
        const QUESTION: &str = "what am I allergic to?";
        let (mut store, dir) = open("repeat-forget");
        let (embed, asked) = counting();
        store
            .enable_semantic(Box::new(Local::new("fake", embed)))
            .unwrap();
        let peanuts = store
            .remember(&olivia(), NOW, "Allergic to peanuts")
            .unwrap();
        let nuts = store
            .remember(&olivia(), NOW + 1, "allergic to nuts in cake too")
            .unwrap();
        store
            .remember(&olivia(), NOW + 2, "My car is blue")
            .unwrap();
        ready(&mut store);
        *asked.lock().unwrap() = 0;
        let before = ids(store.semantic_find(&olivia(), QUESTION, 5).unwrap());
        assert!(
            before.contains(&peanuts) && before.contains(&nuts),
            "{before:?}"
        );
        store.forget(&olivia(), peanuts).unwrap();
        store.semantic_forgotten();
        assert_eq!(vectors(&store), 2, "only the forgotten line's vector went");
        let after = ids(store.semantic_find(&olivia(), QUESTION, 5).unwrap());
        assert!(!after.contains(&peanuts), "{after:?}");
        assert!(after.contains(&nuts), "{after:?}");
        assert_eq!(*asked.lock().unwrap(), 2);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Off: no table, no temporary table, no vector; `semantic` is the
    /// unknown op it always was, byte for byte.
    #[test]
    fn off_writes_nothing_and_the_op_is_unknown() {
        let (mut store, dir) = open("off");
        store
            .remember(&olivia(), NOW, "allergic to peanuts")
            .unwrap();
        store.forget_all(Some(&olivia())).unwrap();
        let tables: u64 = store
            .db
            .query_row(
                "SELECT (SELECT count(*) FROM sqlite_master WHERE name LIKE 'semantic%')+(SELECT count(*) FROM sqlite_temp_master WHERE name LIKE 'semantic%')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tables, 0);
        let line = |store: &mut Days, op: &str| {
            let request = format!(
                r#"{{"op":"{op}","person":"p-b2471d941bf88836","query":"dessert","limit":3}}"#
            );
            crate::days_protocol::answer(store, request.as_bytes(), NOW).line
        };
        let semantic = line(&mut store, "semantic");
        assert_eq!(semantic, line(&mut store, "no_such_op"));
        on(&mut store);
        let crumble = store.remember(&olivia(), NOW, "apple crumble").unwrap();
        ready(&mut store);
        let answer: serde_json::Value =
            serde_json::from_str(&line(&mut store, "semantic")).unwrap();
        assert_eq!(answer["ok"], true, "{answer}");
        assert_eq!(answer["found"][0]["id"], crumble, "{answer}");
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_backend_is_chosen_in_one_place() {
        let env = |pairs: &'static [(&'static str, &'static str)]| {
            move |key: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| v.to_string())
            }
        };
        assert!(from_env(env(&[])).unwrap().is_none());
        assert!(
            from_env(env(&[(SWITCH, "off"), (BACKEND, "cloud")]))
                .unwrap()
                .is_none()
        );
        assert!(from_env(env(&[(SWITCH, "yes")])).is_err());
        assert!(
            from_env(env(&[(SWITCH, "on")])).is_err(),
            "local needs its model"
        );
        assert!(from_env(env(&[(SWITCH, "on"), (BACKEND, "mem0")])).is_err());
        let cloud = from_env(env(&[(SWITCH, "on"), (BACKEND, "cloud")]))
            .unwrap()
            .unwrap();
        assert_eq!(cloud.name(), "cloud");
        let wrong = from_env(env(&[
            (SWITCH, "on"),
            (MODEL, "/nonexistent"),
            (MODEL_SHA256, "00"),
            (TOKENIZER_SHA256, "00"),
        ]));
        assert!(wrong.is_err());
        // Cloud is not connected: a find says so, a keep still keeps.
        let (mut store, dir) = open("cloud");
        store.enable_semantic(cloud).unwrap();
        store
            .remember(&olivia(), NOW, "allergic to peanuts")
            .unwrap();
        assert_eq!(
            store
                .semantic_find(&olivia(), "allergy", 3)
                .unwrap_err()
                .code,
            "unavailable"
        );
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// With a real model at `PAI_MEMORY_SEMANTIC_TEST_MODEL` (a directory
    /// of `model.onnx` and `tokenizer.json`, with their SHA-256s in
    /// `PAI_MEMORY_SEMANTIC_TEST_MODEL_SHA256` and
    /// `PAI_MEMORY_SEMANTIC_TEST_TOKENIZER_SHA256`); skipped without one.
    #[test]
    fn the_real_model_finds_by_meaning_when_present() {
        let get = |key: &str| pai_env::var(key).ok();
        let (Some(model), Some(model_sha), Some(tokenizer_sha)) = (
            get("PAI_MEMORY_SEMANTIC_TEST_MODEL"),
            get("PAI_MEMORY_SEMANTIC_TEST_MODEL_SHA256"),
            get("PAI_MEMORY_SEMANTIC_TEST_TOKENIZER_SHA256"),
        ) else {
            eprintln!("skipped: no PAI_MEMORY_SEMANTIC_TEST_MODEL");
            return;
        };
        let (mut store, dir) = open("model");
        store
            .enable_semantic(Box::new(
                Local::open(Path::new(&model), &model_sha, &tokenizer_sha).unwrap(),
            ))
            .unwrap();
        let peanuts = store
            .remember(&olivia(), NOW, "I'm allergic to peanuts")
            .unwrap();
        let crumble = store
            .remember(&olivia(), NOW, "My favourite pudding is apple crumble")
            .unwrap();
        store.remember(&olivia(), NOW, "My car is blue").unwrap();
        ready(&mut store);
        assert_eq!(
            ids(store
                .semantic_find(&olivia(), "what can't I eat?", 1)
                .unwrap()),
            [peanuts]
        );
        assert_eq!(
            ids(store
                .semantic_find(&olivia(), "which dessert do I like?", 1)
                .unwrap()),
            [crumble]
        );
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// #9681: what a recall asks, six words as an ask of a18's.
    fn searched(store: &mut Days, person: &Person, query: &str, limit: usize) -> Vec<String> {
        let ask = crate::store::Ask {
            query: Some(query),
            day: None,
            limit,
            max_bytes: 2400,
        };
        let recall = crate::days::Wider {
            fused: true,
            ..Default::default()
        };
        store
            .search_wider(person, &ask, false, recall)
            .unwrap()
            .into_iter()
            .map(|record| record.text)
            .collect()
    }

    const CRAB: &str = "the crab salad at the Gull and Lantern was lovely, I'd go again";
    const A18: &str = "best dish yesterday cooking dinner meal";

    /// #9681, the a18 shape: no word shared, so the keyword search alone
    /// finds nothing; fused, meaning search finds the line.
    #[test]
    fn fused_recall_finds_a_line_sharing_no_word_by_meaning() {
        let (mut store, dir) = open("fused-meaning");
        on(&mut store);
        store.remember(&olivia(), NOW, CRAB).unwrap();
        ready(&mut store);
        assert!(searched(&mut store, &olivia(), A18, 6).is_empty(), "off");
        store.enable_recall_fused();
        assert_eq!(searched(&mut store, &olivia(), A18, 6), [CRAB]);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// #9681: the lines naming a place asked about rank first, though
    /// other lines share its words in lower case.
    #[test]
    fn fused_recall_ranks_the_line_naming_the_place_first() {
        let (mut store, dir) = open("fused-names");
        store.enable_recall_fused();
        for line in [
            "a gull took my chips by the lantern",
            "the lantern gull lantern gull ornament",
        ] {
            store.remember(&olivia(), NOW, line).unwrap();
        }
        store.remember(&olivia(), NOW, CRAB).unwrap();
        assert_eq!(
            searched(&mut store, &olivia(), "the Gull and Lantern", 1),
            [CRAB]
        );
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// #9681: another person's line that fits better, by words, meaning
    /// and names, is never given.
    #[test]
    fn fused_recall_never_gives_another_person_s_line() {
        let (mut store, dir) = open("fused-scope");
        on(&mut store);
        store.enable_recall_fused();
        store.remember(&minh(), NOW, CRAB).unwrap();
        store.remember(&olivia(), NOW, "my car is blue").unwrap();
        ready(&mut store);
        for query in [A18, "the Gull and Lantern crab salad"] {
            let found = searched(&mut store, &olivia(), query, 6);
            assert!(!found.iter().any(|text| text == CRAB), "{query}: {found:?}");
        }
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// #9773 (pre-review of #9923, P3-1): a query of only common words,
    /// searched for its `also` words, asks no meaning search (fusion reads
    /// the query alone and needs its own words); a query with a word of its
    /// own still does.
    #[test]
    fn a_common_words_query_with_also_asks_no_meaning_search() {
        const COMMON: &str = "what is it";
        assert!(crate::search::query_with(COMMON, true).is_none());
        let (mut store, dir) = open("also-common");
        let (embed, asked) = counting();
        store
            .enable_semantic(Box::new(Local::new("fake", embed)))
            .unwrap();
        store.enable_recall_fused();
        store
            .remember(&olivia(), NOW, "the green sponge is by the tap")
            .unwrap();
        ready(&mut store);
        let also = vec!["sponge".to_owned()];
        let wider = crate::days::Wider {
            fused: true,
            second: true,
            ..Default::default()
        };
        for (query, embeds) in [(COMMON, 0), ("green sponge", 1)] {
            *asked.lock().unwrap() = 0;
            let ask = crate::store::Ask {
                query: Some(query),
                day: None,
                limit: 5,
                max_bytes: 2400,
            };
            let found = store
                .search_wider_more(&olivia(), &ask, &also, false, wider)
                .unwrap()
                .0;
            assert_eq!(found.len(), 1, "{query}");
            assert_eq!(*asked.lock().unwrap(), embeds, "{query}");
        }
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// The product's pairing (pre-review of #9924, P2-3): a fused search with
    /// the correction pull on. The change goes just before its line, and the
    /// tail is cut back to the limit (#10529: fusion's order, no match-count
    /// re-rank nor fixed meaning places).
    #[test]
    fn a_correction_pull_in_a_fused_search_puts_the_change_before_its_line() {
        const SOAP: &str = "the dish soap is under the sink";
        const CHANGE: &str = "I moved it from the sink to the cupboard instead";
        const MEAL: &str = "crab salad for dinner, a lovely meal";
        const CLASS: &str = "a cooking class on Tuesday evening";
        const DAY: u64 = 86_400_000;
        let (mut store, dir) = open("fused-pull");
        on(&mut store);
        store.enable_recall_fused();
        store.enable_correction_pull();
        store.remember(&olivia(), NOW - 2 * DAY, SOAP).unwrap();
        // An exchange: its words are `heard`, so `searched` gives its empty
        // `text`, "" below.
        store
            .append(&olivia(), NOW - DAY, CHANGE, "Noted.", &[])
            .unwrap();
        for n in 0..12 {
            let line = format!("dish rack number {n} by the window needs a screw");
            store.remember(&olivia(), NOW, &line).unwrap();
        }
        store.remember(&olivia(), NOW, MEAL).unwrap();
        store.remember(&olivia(), NOW, CLASS).unwrap();
        ready(&mut store);
        let found = searched(&mut store, &olivia(), "dish soap", 5);
        assert_eq!(found.len(), 5, "{found:?}");
        let soap = found.iter().position(|text| text == SOAP).unwrap();
        assert!(soap > 0 && found[soap - 1].is_empty(), "{found:?}");
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// RL's HOLD at cb2250e34e, P2 2: a recall fused on a name alone, with
    /// meaning search finding nothing above 0, keeps fusion's order: the line
    /// the name and a word both found first.
    #[test]
    fn a_names_only_fusion_keeps_its_order() {
        const BOAT: &str = "a long boat trip on the lake, the boat trip of the year";
        const ODILE: &str = "Odile came along with us";
        let (mut store, dir) = open("names-only");
        let boat = store.remember(&olivia(), NOW, BOAT).unwrap();
        store.remember(&olivia(), NOW, ODILE).unwrap();
        store.enable_semantic(Box::new(Unlike(boat))).unwrap();
        store.enable_recall_fused();
        let order = searched(&mut store, &olivia(), "Did Odile enjoy the boat trip", 5);
        assert_eq!(order, [ODILE, BOAT]);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// A name is found in the word index whatever letters it is written with, also one whose
    /// small letters are more than its capital ("İ").
    #[test]
    fn a_line_with_a_name_is_found_in_any_spelling_of_letters() {
        let (mut store, dir) = open("names-letters");
        store.enable_recall_fused();
        for name in [
            "İpek", "Zoë", "Đức", "Łukasz", "Ægir", "Анна", "Ωmega", "Straßer",
        ] {
            let line = format!("{name} came along with us");
            store.remember(&olivia(), NOW, &line).unwrap();
            assert_eq!(searched(&mut store, &olivia(), name, 1), [line]);
        }
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// A meaning search whose one line is no closer than unrelated (0).
    struct Unlike(u64);

    impl Semantic for Unlike {
        fn name(&self) -> &'static str {
            "unlike"
        }
        fn index(&mut self, _: &Connection, _: &Person, _: u64, _: &str) -> Result<()> {
            Ok(())
        }
        fn forget(&mut self, _: &Connection, _: &Person, _: &[u64]) -> Result<()> {
            Ok(())
        }
        fn find(
            &mut self,
            _: &Connection,
            _: &Person,
            _: &str,
            _: usize,
            _: bool,
        ) -> Result<Vec<(u64, f32)>> {
            Ok(vec![(self.0, 0.0)])
        }
    }

    /// A meaning search that fails.
    struct Broken;

    impl Semantic for Broken {
        fn name(&self) -> &'static str {
            "broken"
        }
        fn index(&mut self, _: &Connection, _: &Person, _: u64, _: &str) -> Result<()> {
            Ok(())
        }
        fn forget(&mut self, _: &Connection, _: &Person, _: &[u64]) -> Result<()> {
            Ok(())
        }
        fn find(
            &mut self,
            _: &Connection,
            _: &Person,
            _: &str,
            _: usize,
            _: bool,
        ) -> Result<Vec<(u64, f32)>> {
            Err(Error::new("broken", "no model"))
        }
    }

    /// #9681: with meaning search off or failing, a fused recall ranks
    /// keyword and names only, and never fails.
    #[test]
    fn fused_recall_without_meaning_search_keeps_words_and_names() {
        for broken in [false, true] {
            let (mut store, dir) = open(&format!("fused-without-{broken}"));
            if broken {
                store.enable_semantic(Box::new(Broken)).unwrap();
            }
            store.enable_recall_fused();
            store.remember(&olivia(), NOW, CRAB).unwrap();
            assert!(searched(&mut store, &olivia(), A18, 6).is_empty());
            assert_eq!(searched(&mut store, &olivia(), "Lantern", 6), [CRAB]);
            assert_eq!(searched(&mut store, &olivia(), "crab", 6), [CRAB]);
            drop(store);
            fs::remove_dir_all(dir).unwrap();
        }
    }

    /// A meaning search that counts its finds and always finds `id`.
    struct Counted(Arc<std::sync::atomic::AtomicUsize>, u64);

    impl Semantic for Counted {
        fn name(&self) -> &'static str {
            "counted"
        }
        fn index(&mut self, _: &Connection, _: &Person, _: u64, _: &str) -> Result<()> {
            Ok(())
        }
        fn forget(&mut self, _: &Connection, _: &Person, _: &[u64]) -> Result<()> {
            Ok(())
        }
        fn find(
            &mut self,
            _: &Connection,
            _: &Person,
            _: &str,
            _: usize,
            _: bool,
        ) -> Result<Vec<(u64, f32)>> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(vec![(self.1, 1.0)])
        }
    }

    /// The ids a protocol line's answer gives, and its `more`.
    fn answered(store: &mut Days, request: &str) -> (Vec<u64>, serde_json::Value) {
        let line = crate::days_protocol::answer(store, request.as_bytes(), NOW).line;
        let answer: serde_json::Value = serde_json::from_str(&line).unwrap();
        let ids = answer["entries"]
            .as_array()
            .unwrap_or_else(|| panic!("{answer}"))
            .iter()
            .map(|entry| entry["id"].as_u64().unwrap())
            .collect();
        (ids, answer["more"].clone())
    }

    /// #9681, Reviewer 1's P2-1: a turn's hits (`search` without `fused`)
    /// never ask meaning search nor rank by fusion, the switch on; only a
    /// recall's `"fused":true` does.
    #[test]
    fn a_turn_s_search_never_asks_meaning_search_or_fuses() {
        let (mut store, dir) = open("fused-turn");
        let crab = store.remember(&olivia(), NOW, CRAB).unwrap();
        let car = store.remember(&olivia(), NOW, "my car is blue").unwrap();
        let finds = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        store
            .enable_semantic(Box::new(Counted(finds.clone(), crab)))
            .unwrap();
        store.enable_recall_fused();
        let turn = r#"{"op":"search","person":"p-b2471d941bf88836","query":"blue","limit":6}"#;
        assert_eq!(answered(&mut store, turn).0, [car]);
        assert_eq!(finds.load(std::sync::atomic::Ordering::SeqCst), 0);
        let recall = r#"{"op":"search","person":"p-b2471d941bf88836","query":"blue","limit":6,"fused":true}"#;
        let (found, _) = answered(&mut store, recall);
        assert!(found.contains(&car) && found.contains(&crab), "{found:?}");
        assert_eq!(finds.load(std::sync::atomic::Ordering::SeqCst), 1);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// #9681 with #9390 F2: the conversation going on (`not_ids`) is never
    /// given by meaning or names either, as the keyword search never gives it.
    #[test]
    fn a_fused_recall_never_gives_the_conversation_going_on() {
        let (mut store, dir) = open("fused-not-ids");
        let crab = store.remember(&olivia(), NOW, CRAB).unwrap();
        let finds = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        store
            .enable_semantic(Box::new(Counted(finds.clone(), crab)))
            .unwrap();
        store.enable_recall_fused();
        for query in ["blue", "Lantern"] {
            let recall = format!(
                r#"{{"op":"search","person":"p-b2471d941bf88836","query":"{query}","limit":6,"fused":true,"stem":true,"not_ids":[{crab}]}}"#
            );
            assert!(answered(&mut store, &recall).0.is_empty(), "{query}");
        }
        assert_eq!(finds.load(std::sync::atomic::Ordering::SeqCst), 2);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// #9681, Reviewer 1's P2-2: fused at the most a search gives (50), with
    /// nothing found by meaning or names, 51 matches of a span still say
    /// `more`, as unfused.
    #[test]
    fn a_fused_search_at_the_most_still_says_more() {
        let (mut store, dir) = open("fused-more");
        store.enable_recall_fused();
        for i in 0..51 {
            store
                .append(
                    &olivia(),
                    NOW - i * 1000,
                    &format!("an otter {i}"),
                    "ok",
                    &[],
                )
                .unwrap();
        }
        for fused in ["", r#","fused":true"#] {
            let request = format!(
                r#"{{"op":"search","person":"p-b2471d941bf88836","query":"otter","day_from":"2026-10-13","day_to":"2026-10-13","limit":50,"max_bytes":16384{fused}}}"#
            );
            let (found, more) = answered(&mut store, &request);
            assert_eq!(found.len(), 50, "{fused}");
            assert_eq!(more, true, "{fused}");
        }
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// A turn's hits with `PAI_MEMORY_HITS_MEANING` (`meaning_within_ms`)
    /// for a store holding [`CRAB`] and "my car is blue", Olivia's own:
    /// `extra` is added to the request.
    fn hits(store: &mut Days, extra: &str) -> Vec<u64> {
        let request = format!(
            r#"{{"op":"search","person":"p-b2471d941bf88836","query":"{A18} blue","limit":6,"fused":true,"meaning_within_ms":250{extra}}}"#
        );
        answered(store, &request).0
    }

    /// #9771's hits switch: a meaning made within the bound adds the line
    /// that shares no word, beside the keyword hit; the conversation going
    /// on (`not_ids`) is still never given.
    #[test]
    fn hits_meaning_in_time_adds_the_line_sharing_no_word() {
        let (mut store, dir) = open("hits-meaning");
        on(&mut store);
        let crab = store.remember(&olivia(), NOW, CRAB).unwrap();
        let car = store.remember(&olivia(), NOW, "my car is blue").unwrap();
        ready(&mut store);
        store.enable_recall_fused();
        let found = hits(&mut store, "");
        assert!(found.contains(&crab) && found.contains(&car), "{found:?}");
        let found = hits(&mut store, &format!(r#","stem":true,"not_ids":[{crab}]"#));
        assert_eq!(found, [car]);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// #9388's `meant` (the voice's the told lines by meaning): with it, a
    /// fused hits search marks the line only meaning found, never the
    /// keyword hit; without it, or unfused, no entry says `meant`.
    #[test]
    fn hits_meant_marks_only_the_line_meaning_alone_found() {
        let (mut store, dir) = open("hits-meant");
        on(&mut store);
        let crab = store.remember(&olivia(), NOW, CRAB).unwrap();
        let car = store.remember(&olivia(), NOW, "my car is blue").unwrap();
        ready(&mut store);
        store.enable_recall_fused();
        let entries = |store: &mut Days, request: &str| -> Vec<(u64, serde_json::Value)> {
            let line = crate::days_protocol::answer(store, request.as_bytes(), NOW).line;
            let answer: serde_json::Value = serde_json::from_str(&line).unwrap();
            answer["entries"]
                .as_array()
                .unwrap_or_else(|| panic!("{answer}"))
                .iter()
                .map(|entry| (entry["id"].as_u64().unwrap(), entry["meant"].clone()))
                .collect()
        };
        let fused = format!(
            r#"{{"op":"search","person":"p-b2471d941bf88836","query":"{A18} blue","limit":6,"fused":true,"meaning_within_ms":250"#
        );
        let mut marked = entries(&mut store, &format!(r#"{fused},"meant":true}}"#));
        marked.sort_by_key(|(id, _)| *id);
        let mut want = vec![
            (crab, serde_json::json!(true)),
            (car, serde_json::Value::Null),
        ];
        want.sort_by_key(|(id, _)| *id);
        assert_eq!(marked, want);
        for request in [
            format!("{fused}}}"),
            format!(
                r#"{{"op":"search","person":"p-b2471d941bf88836","query":"{A18} blue","limit":6,"meant":true}}"#
            ),
        ] {
            let found = entries(&mut store, &request);
            assert!(
                found.iter().all(|(_, meant)| meant.is_null()),
                "{request}: {found:?}"
            );
        }
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// The voice's the sentence meaning question (`meaning_query`):
    /// a fused hits search asks its meaning search with the line heard in
    /// place of its query, so a line only that line means is found (and
    /// marked); the keyword hit is found by the query as before. Absent or
    /// blank, or unfused, the query as before.
    #[test]
    fn hits_meaning_query_asks_meaning_with_the_line_heard() {
        let (mut store, dir) = open("hits-meaning-query");
        on(&mut store);
        let crab = store.remember(&olivia(), NOW, CRAB).unwrap();
        let car = store.remember(&olivia(), NOW, "my car is blue").unwrap();
        ready(&mut store);
        store.enable_recall_fused();
        let asked = |store: &mut Days, query: &str, extra: &str| -> Vec<(u64, serde_json::Value)> {
            let request = format!(
                r#"{{"op":"search","person":"p-b2471d941bf88836","query":"{query}","limit":6,"fused":true,"meaning_within_ms":250,"meant":true{extra}}}"#
            );
            let line = crate::days_protocol::answer(store, request.as_bytes(), NOW).line;
            let answer: serde_json::Value = serde_json::from_str(&line).unwrap();
            let mut found: Vec<_> = answer["entries"]
                .as_array()
                .unwrap_or_else(|| panic!("{answer}"))
                .iter()
                .map(|entry| (entry["id"].as_u64().unwrap(), entry["meant"].clone()))
                .collect();
            found.sort_by_key(|(id, _)| *id);
            found
        };
        let ids = |store: &mut Days, extra: &str| asked(store, "blue", extra);
        let before = vec![(car, serde_json::Value::Null)];
        assert_eq!(ids(&mut store, ""), before);
        assert_eq!(ids(&mut store, r#","meaning_query":"  ""#), before);
        let mut want = vec![
            (crab, serde_json::json!(true)),
            (car, serde_json::Value::Null),
        ];
        want.sort_by_key(|(id, _)| *id);
        assert_eq!(
            ids(
                &mut store,
                r#","meaning_query":"was the dinner a good meal?""#
            ),
            want
        );
        // A blank line heard asks meaning with the query: "meal" means the
        // crab salad line, which a blank question would not find.
        let meant = vec![(crab, serde_json::json!(true))];
        assert_eq!(asked(&mut store, "meal", ""), meant);
        assert_eq!(asked(&mut store, "meal", r#","meaning_query":"  ""#), meant);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    const SLOW_TEST: &str =
        "semantic::tests::hits_meaning_past_its_bound_tells_the_keywords_and_says_so";

    /// #9771's hits switch: a question's embedding past the bound is not
    /// waited on; the keyword hit is answered within it and the cut is
    /// journalled. The test runs itself again to read its own journal.
    #[test]
    fn hits_meaning_past_its_bound_tells_the_keywords_and_says_so() {
        if pai_env::var("PAI_TEST_HITS_MEANING_CHILD").is_err() {
            let ran = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", SLOW_TEST, "--nocapture", "--test-threads=1"])
                .env("PAI_TEST_HITS_MEANING_CHILD", "1")
                .output()
                .unwrap();
            let (stdout, stderr) = (
                String::from_utf8_lossy(&ran.stdout),
                String::from_utf8_lossy(&ran.stderr),
            );
            assert!(ran.status.success(), "{}\n{stdout}{stderr}", ran.status);
            assert!(stdout.contains("1 passed"), "did not run\n{stdout}{stderr}");
            assert!(
                stderr.contains("pai-memory: hits meaning cut at 250 ms, keywords told"),
                "{stderr}"
            );
            return;
        }
        // The question's embedding sleeps past the bound; the kept lines'
        // do not.
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = asked.clone();
        let slow = move |text: &str| {
            if text.contains("yesterday") {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(1500));
            }
            fake(text)
        };
        let (mut store, dir) = open("hits-meaning-slow");
        store
            .enable_semantic(Box::new(Local::new("slow", Box::new(slow))))
            .unwrap();
        store.remember(&olivia(), NOW, CRAB).unwrap();
        let car = store.remember(&olivia(), NOW, "my car is blue").unwrap();
        ready(&mut store);
        store.enable_recall_fused();
        let started = std::time::Instant::now();
        assert_eq!(hits(&mut store, ""), [car]);
        let took = started.elapsed();
        assert!(took < std::time::Duration::from_millis(1000), "{took:?}");
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// #9771, RL: a run of late embeds never piles up threads. While a cut
    /// question's embed still runs, the next bounded find starts none and
    /// answers none at once; once it ends, a bounded find embeds again.
    #[test]
    fn a_bounded_find_while_a_cut_embed_runs_starts_none() {
        use std::time::{Duration, Instant};
        let (release, gate) = std::sync::mpsc::channel::<()>();
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = asked.clone();
        let slow = move |text: &str| {
            if text.contains("slow") {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                let _ = gate.recv_timeout(Duration::from_secs(10));
            }
            fake(text)
        };
        let (mut store, dir) = open("hits-meaning-busy");
        store
            .enable_semantic(Box::new(Local::new("slow", Box::new(slow))))
            .unwrap();
        let first = store.semantic_find_within(
            &olivia(),
            "slow one",
            5,
            false,
            Some(Duration::from_millis(20)),
        );
        assert!(first.unwrap().is_none());
        // Without the guard this one would spawn and wait its whole 5 s.
        let started = Instant::now();
        let second = store.semantic_find_within(
            &olivia(),
            "slow two",
            5,
            false,
            Some(Duration::from_secs(5)),
        );
        assert!(second.unwrap().is_none());
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "{:?}",
            started.elapsed()
        );
        release.send(()).unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        while store
            .semantic_find_within(&olivia(), "quick", 5, false, Some(Duration::from_secs(5)))
            .unwrap()
            .is_none()
        {
            assert!(Instant::now() < until, "the guard was never let go");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// #9771, RL: an embed that panics in a cut question's thread leaves
    /// nothing stuck. The next bounded find embeds again, and the embedding
    /// thread still makes a kept thing's vector (its backlog is not held by
    /// a stuck `asking` or a poisoned model).
    #[test]
    fn a_panicking_cut_embed_leaves_nothing_stuck() {
        use std::time::{Duration, Instant};
        let breaks = |text: &str| {
            if text.contains("breaks") {
                panic!("the model breaks");
            }
            fake(text)
        };
        let (mut store, dir) = open("hits-meaning-panic");
        store
            .enable_semantic(Box::new(Local::new("breaks", Box::new(breaks))))
            .unwrap();
        let broken = store.semantic_find_within(
            &olivia(),
            "this one breaks",
            5,
            false,
            Some(Duration::from_secs(5)),
        );
        assert!(broken.is_err(), "{broken:?}");
        let kept = store
            .remember(&olivia(), NOW, "allergic to peanuts")
            .unwrap();
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            let found = store
                .semantic_find_within(
                    &olivia(),
                    "my allergies",
                    5,
                    false,
                    Some(Duration::from_secs(5)),
                )
                .unwrap();
            if found.is_some_and(|found| ids(found).contains(&kept)) {
                break;
            }
            assert!(
                Instant::now() < until,
                "stuck after the panic: {} vectors",
                vectors(&store)
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// #9771, the Lead: an embed that panics on a backlog line skips that
    /// line and the embedding thread keeps going, so a later kept thing
    /// still gets its vector; a find whose own question panics answers an
    /// error instead of ending the server's thread.
    #[test]
    fn a_panicking_backlog_embed_skips_its_line_and_the_backlog_goes_on() {
        use std::time::{Duration, Instant};
        let panics = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = panics.clone();
        let breaks = move |text: &str| {
            if text.contains("breaks") {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                panic!("the model breaks");
            }
            fake(text)
        };
        let (mut store, dir) = open("backlog-panic");
        // The newest is made first, so the other's vector comes only after the panic.
        let kept = store
            .remember(&olivia(), NOW, "allergic to peanuts")
            .unwrap();
        store
            .remember(&olivia(), NOW + 1, "this kept line breaks the model")
            .unwrap();
        store
            .enable_semantic(Box::new(Local::new("breaks", Box::new(breaks))))
            .unwrap();
        assert!(store.semantic_find(&olivia(), "what breaks", 5).is_err());
        let until = Instant::now() + Duration::from_secs(10);
        while !ids(store.semantic_find(&olivia(), "my allergies", 5).unwrap()).contains(&kept) {
            assert!(
                Instant::now() < until,
                "the backlog stopped: {} vectors",
                vectors(&store)
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(panics.load(std::sync::atomic::Ordering::SeqCst) >= 2);
        assert_eq!(vectors(&store), 1, "no vector for the line that panics");
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// An op as `memory/recall` and `memory/remember` hand it to the store.
    fn op(store: &mut Days, ask: serde_json::Value) -> serde_json::Value {
        let answer = crate::days_protocol::answer(store, ask.to_string().as_bytes(), NOW);
        serde_json::from_str(&answer.line).unwrap()
    }

    /// Until every findable line has its vector, by the idle look alone.
    fn caught_up(store: &mut Days) {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let left = |store: &Days| -> u64 {
            let left = "SELECT count(*) FROM entries e WHERE NOT EXISTS (SELECT 1 FROM semantic_vectors v WHERE v.rid=e.rid)";
            store.db.query_row(left, [], |r| r.get(0)).unwrap()
        };
        while left(store) > 0 {
            assert!(std::time::Instant::now() < until, "not caught up");
            store.semantic_idle().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    const SAM: &str = "p-00000000000000aa";
    const MIA: &str = "p-00000000000000bb";

    /// A day is asked for its own closest lines first: as many lines as the ask takes
    /// are closer, and none of them is of that day.
    #[test]
    fn a_day_is_found_by_meaning_among_its_own_lines() {
        const DAY: u64 = 86_400_000;
        let (mut store, dir) = open("a-day-by-meaning");
        for (heard, at) in [
            ("the crab salad was lovely", NOW - 2 * DAY),
            ("I like crab for dinner", NOW - 2 * DAY + 1),
            ("somebody made a meal", NOW - DAY),
            ("the car is blue", NOW - DAY + 1),
        ] {
            let ask = json!({"op": "append", "at_unix_ms": at, "heard": heard, "said": "Okay."});
            assert_eq!(op(&mut store, ask)["ok"], true);
        }
        on_with_exchanges(&mut store);
        caught_up(&mut store);
        let mut find = |day: Option<&str>, limit: u64| -> Vec<String> {
            let mut ask = json!({"op": "recall", "query": "which dish", "fused": true,
                "with_room": true, "limit": limit, "max_bytes": 32768, "recall_v2": true});
            if let Some(day) = day {
                ask["day_from"] = json!(day);
                ask["day_to"] = json!(day);
            }
            let found = op(&mut store, ask);
            let entries = found["entries"].as_array().unwrap();
            let heard = |entry: &serde_json::Value| entry["heard"].as_str().unwrap().to_owned();
            entries.iter().map(heard).collect()
        };
        assert_eq!(
            find(None, 2),
            ["the crab salad was lovely", "I like crab for dinner"]
        );
        let day = Some("2026-10-12");
        assert_eq!(find(day, 1), ["somebody made a meal"]);
        // What else was said on it comes too where there is room.
        assert_eq!(find(day, 2), ["somebody made a meal", "the car is blue"]);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// With no head start, even a failed embedding costs its wait. Without a local
    /// model there is no duration to report, which differs from a ready vector.
    #[test]
    fn vector_wait_includes_a_slow_failed_embedding() {
        use std::time::Duration;
        let (mut store, dir) = open("vector-wait");
        let ask = json!({"op":"recall","with_room":true,"fused":true,"query":"violin"});
        let plain = op(&mut store, ask.clone());
        assert!(plain.get("vector_wait_us").is_none());
        let delay = Duration::from_millis(20);
        let model = Local::new(
            "unavailable",
            Box::new(move |_| {
                std::thread::sleep(delay);
                Err("failed".to_owned())
            }),
        );
        store.enable_semantic(Box::new(model)).unwrap();
        let mut timed = op(&mut store, ask);
        let wait = timed
            .as_object_mut()
            .unwrap()
            .remove("vector_wait_us")
            .unwrap();
        assert!(u128::from(wait.as_u64().unwrap()) >= delay.as_micros());
        assert_eq!(timed, plain);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Contract 0.239: what words find is there at once, whatever the model takes, and asking for
    /// it begins the question's meaning: the ask that follows waits for that one and makes no other.
    #[test]
    fn a_slow_model_never_takes_what_words_found_with_it() {
        use std::sync::{Arc, Mutex, mpsc};
        let (go, gate) = mpsc::channel::<()>();
        let questions = Arc::new(Mutex::new(0));
        let counted = Arc::clone(&questions);
        let embed = move |text: &str| {
            if text == "a dish and a car" {
                *counted.lock().unwrap() += 1;
                gate.recv().unwrap();
            }
            fake(text)
        };
        let (mut store, dir) = open("slow-model");
        for (heard, at) in [("the crab salad was lovely", 1), ("which car is it", 2)] {
            let kept =
                json!({"op": "append", "at_unix_ms": NOW + at, "heard": heard, "said": "Okay."});
            assert_eq!(op(&mut store, kept)["ok"], true);
        }
        let backend = Local::new("slow", Box::new(embed)).with_exchanges(true);
        store.enable_semantic(Box::new(backend)).unwrap();
        caught_up(&mut store);
        let ask = json!({"op": "recall", "query": "a dish and a car", "fused": true,
            "with_room": true, "recall_v2": true, "stem": true});
        let mut first = ask.clone();
        first["words_first"] = json!(true);
        let heard = |found: serde_json::Value| -> Vec<String> {
            let entries = found["entries"].as_array().unwrap();
            let heard = |entry: &serde_json::Value| entry["heard"].as_str().unwrap().to_owned();
            entries.iter().map(heard).collect()
        };
        // Answered while the model is held, asked again too.
        for _ in 0..2 {
            let words = op(&mut store, first.clone());
            assert!(words.get("vector_wait_us").is_none());
            assert_eq!(heard(words), ["which car is it"]);
        }
        go.send(()).unwrap();
        let reply = crate::days_protocol::answer(&mut store, ask.to_string().as_bytes(), NOW);
        let whole: serde_json::Value = serde_json::from_str(&reply.line).unwrap();
        let wait = whole["vector_wait_us"].as_u64().unwrap();
        assert!(reply.log.ends_with(&format!(" vector_wait_us={wait}")));
        assert!(!reply.log.contains("car"));
        assert_eq!(heard(whole).len(), 2, "by meaning too");
        let another = op(
            &mut store,
            json!({"op": "recall", "with_room":true, "fused": true, "day":"2026-10-13"}),
        );
        assert!(another.get("vector_wait_us").is_none());
        assert_eq!(
            *questions.lock().unwrap(),
            1,
            "the question went through the model once"
        );
        let alone = op(
            &mut store,
            json!({"op": "recall", "query": "car", "words_first": true}),
        );
        assert_eq!(alone["ok"], false);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Contract 0.239: whoever speaks is given their own lines and the room's in one list by time,
    /// found by meaning too, each saying whose it is as far as memory knows. Another person's own is
    /// never in it, also for nobody known. Lines from before the room's were indexed are caught up on.
    #[test]
    fn a_recall_with_the_room_finds_theirs_and_the_rooms_by_meaning_and_says_whose() {
        let (mut store, dir) = open("with-room");
        let room = |heard: &str, speaker: Option<&str>, at: u64| {
            json!({"op": "append", "at_unix_ms": NOW + at, "heard": heard, "said": "Okay.",
                   "speaker": speaker})
        };
        for ask in [
            room("the crab salad was lovely", Some(SAM), 1),
            room("I had cake for dinner", Some(MIA), 2),
            room("nobody knows who made a meal", None, 3),
            room(
                "a guest was cooking",
                Some(pai_msgs::known::GUEST_SPEAKER),
                4,
            ),
            room("the car is blue", Some(SAM), 5),
            json!({"op": "remember", "person": SAM, "at_unix_ms": NOW + 6, "text": "a dish with crab"}),
            json!({"op": "remember", "person": MIA, "at_unix_ms": NOW + 7, "text": "a secret dinner"}),
        ] {
            let done = op(&mut store, ask);
            assert_eq!(done["ok"], true, "{done}");
        }
        on_with_exchanges(&mut store);
        caught_up(&mut store);
        let mut find = |person: Option<&str>| -> Vec<(String, Option<String>)> {
            let mut ask = json!({"op": "recall", "query": "which dish yesterday", "fused": true,
                "with_room": true, "limit": 200, "max_bytes": 32768, "recall_v2": true,
                "stem": true, "told_first": true});
            if let Some(person) = person {
                ask["person"] = json!(person);
            }
            let found = op(&mut store, ask);
            assert_eq!(found["ok"], true, "{found}");
            let entries = found["entries"].as_array().unwrap();
            // Another one's id is there for their name, and nobody else's is.
            for entry in entries {
                let id = entry[crate::days_protocol::SPEAKER_ID].as_str();
                assert_eq!(id.is_some(), entry["speaker"] == "other", "{entry}");
                assert!(id.is_none() || id != person, "{entry}");
            }
            let mut numbers: Vec<u64> = entries.iter().map(|e| e["id"].as_u64().unwrap()).collect();
            numbers.sort_unstable();
            numbers.dedup();
            assert_eq!(numbers.len(), entries.len(), "each has a number of its own");
            (entries.iter())
                .map(|entry| {
                    let words = [&entry["heard"], &entry["text"]]
                        .into_iter()
                        .find_map(|w| w.as_str());
                    let whose = entry["speaker"].as_str().map(str::to_owned);
                    (words.unwrap().to_owned(), whose)
                })
                .collect()
        };
        let line = |words: &str, whose: Option<&str>| (words.to_owned(), whose.map(str::to_owned));
        assert_eq!(
            find(Some(SAM)),
            [
                line("the crab salad was lovely", Some("this")),
                line("I had cake for dinner", Some("other")),
                line("nobody knows who made a meal", None),
                line("a guest was cooking", None),
                line("a dish with crab", Some("this")),
            ]
        );
        assert_eq!(
            find(None),
            [
                line("the crab salad was lovely", Some("other")),
                line("I had cake for dinner", Some("other")),
                line("nobody knows who made a meal", None),
                line("a guest was cooking", None),
            ]
        );
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// The mind's recall of a room line by line, `question` asked: the words of each line the
    /// question found, best first (`rank`), and whether it answered.
    fn ranked(store: &mut Days, question: &str) -> (bool, Vec<String>) {
        let found = op(
            store,
            json!({"op": "recall", "query": question, "fused": true, "with_room": true,
                   "limit": 200, "max_bytes": 32768, "recall_v2": true, "stem": true,
                   "told_first": true}),
        );
        let mut entries: Vec<&serde_json::Value> = (found["entries"].as_array().into_iter())
            .flatten()
            .filter(|entry| entry["rank"].is_u64())
            .collect();
        entries.sort_by_key(|entry| entry["rank"].as_u64());
        let words = entries
            .iter()
            .map(|entry| entry["heard"].as_str().unwrap().to_owned());
        (found["ok"] == true, words.collect())
    }

    /// Where `line` is in `ranked`, from 1.
    fn rank_of(ranked: &[String], line: &str) -> Option<usize> {
        ranked.iter().position(|one| one == line).map(|at| at + 1)
    }

    const CAKE: &str = "Hey, Lamp. My sister dropped off a lemon cake.";
    const MARTHA: &str = "Hey, Lamp. Martha is my cousin from Leeds.";

    /// A room of lines heard as the lamp hears them, each beginning with its name, and
    /// [`CAKE`], which shares no word with "what sweet thing do I like" but its meaning; other
    /// lines share "like" and nothing of its meaning, or only the lamp's name.
    fn heard_room(store: &mut Days) {
        let lines = [
            CAKE,
            MARTHA,
            "Hey, Lamp. Martha rang about the party.",
            "Hey, Lamp. I saw Martha at the shops.",
            "Hey, Lamp. I like the rain.",
            "Hey, Lamp. I would like a nap.",
            "Hey, Lamp. We like jazz.",
            "Hey, Lamp. I like this song.",
            "Hey, Lamp. Thanks, Lamp.",
            "Hey, Lamp. Thanks, Lamp.",
            "Hey, Lamp. Thanks, Lamp.",
            "Hey, Lamp. Turn it up.",
        ];
        for (at, heard) in lines.into_iter().enumerate() {
            let done = op(
                store,
                json!({"op": "append", "at_unix_ms": NOW + at as u64, "heard": heard, "said": "Okay."}),
            );
            assert_eq!(done["ok"], true, "{done}");
        }
    }

    /// M15 (kit-minilm-share-0101, Nova, 1 Jan): a line found only by meaning, the closest in
    /// meaning of all, is among the first three (the mind's "(closest)"), before the lines that
    /// only share a word of the question. It came 65th to 112th of 200: the lamp's name in the
    /// question found every line as a word and as a name, and made the short lines saying it the
    /// closest in meaning; and two lists' agreement far down outranked one list's first.
    #[test]
    fn a_line_found_only_by_meaning_is_among_the_closest_before_word_look_alikes() {
        let (mut store, dir) = open("meaning-closest");
        heard_room(&mut store);
        on_with_exchanges(&mut store);
        caught_up(&mut store);
        let (ok, found) = ranked(&mut store, "Hey Lamp, what sweet thing do I like?");
        assert!(ok);
        let cake = rank_of(&found, CAKE);
        assert!(cake.is_some_and(|rank| rank <= 3), "{found:?}");
        // Of the four lines sharing only "like", one may come first: a list's first is as good
        // as another's. The others come after it.
        let likes = found.iter().filter(|line| line.contains(" like ")).count();
        let after = found[cake.unwrap()..]
            .iter()
            .filter(|line| line.contains(" like "))
            .count();
        assert_eq!((likes, after >= 3), (4, true), "{found:?}");
        assert_eq!(
            rank_of(&found, "Hey, Lamp. Thanks, Lamp."),
            None,
            "{found:?}"
        );
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// A question by a name still has the lines naming it first, by words and names, the one that
    /// is closest in meaning among them.
    #[test]
    fn a_question_by_a_name_has_the_lines_naming_it_first() {
        let (mut store, dir) = open("meaning-by-name");
        heard_room(&mut store);
        on_with_exchanges(&mut store);
        caught_up(&mut store);
        let (ok, found) = ranked(&mut store, "Hey Lamp, who is Martha?");
        assert!(ok);
        assert!(
            rank_of(&found, MARTHA).is_some_and(|rank| rank <= 3),
            "{found:?}"
        );
        let mut first: Vec<&str> = found.iter().take(3).map(String::as_str).collect();
        first.sort_unstable();
        assert_eq!(
            first,
            [
                "Hey, Lamp. I saw Martha at the shops.",
                "Hey, Lamp. Martha is my cousin from Leeds.",
                "Hey, Lamp. Martha rang about the party.",
            ],
            "{found:?}"
        );
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// The opening may be said in any of the hearing's forms: each gives the same lines in the same
    /// order as "Hey Lamp,".
    #[test]
    fn every_opening_that_calls_the_lamp_gives_the_same_ranks() {
        let (mut store, dir) = open("meaning-openings");
        heard_room(&mut store);
        on_with_exchanges(&mut store);
        caught_up(&mut store);
        for question in ["what sweet thing do I like?", "who is Martha?"] {
            let (_, first) = ranked(&mut store, &format!("Hey Lamp, {question}"));
            assert!(!first.is_empty(), "{question}");
            for opening in ["Okay, hey Lamp,", "Hello Lamp,", "Lamp,", "Lamp ơi,"] {
                let (ok, found) = ranked(&mut store, &format!("{opening} {question}"));
                assert!(ok);
                assert_eq!(found, first, "{opening} {question}");
            }
        }
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// "lamp" past the opening is a word as any other: a question about a lamp finds it.
    #[test]
    fn a_question_about_a_lamp_finds_the_lamp_line() {
        const HALL: &str = "Hey, Lamp. The lamp in the hall flickers.";
        let (mut store, dir) = open("meaning-a-lamp");
        heard_room(&mut store);
        let done = op(
            &mut store,
            json!({"op": "append", "at_unix_ms": NOW + 100, "heard": HALL, "said": "Okay."}),
        );
        assert_eq!(done["ok"], true, "{done}");
        on_with_exchanges(&mut store);
        caught_up(&mut store);
        // A line whose only "Lamp" is its opening. The word index holds each heard line whole, so a
        // line that says the name again past it ("Hey, Lamp. Thanks, Lamp.") may still come first:
        // the limit docs/memory.md states.
        let greeting_only = |line: &str| !crate::search::past_address(line).contains("amp");
        for question in ["where is my lamp?", "Hey Lamp, which lamp flickers?"] {
            let (ok, found) = ranked(&mut store, question);
            assert!(ok);
            let hall = rank_of(&found, HALL).unwrap_or_else(|| panic!("{question}: {found:?}"));
            let first_greeting = found.iter().position(|line| greeting_only(line));
            assert!(
                first_greeting.is_none_or(|at| hall <= at),
                "{question}: {found:?}"
            );
        }
        let (_, found) = ranked(&mut store, "Hey Lamp, which lamp flickers?");
        assert_eq!(rank_of(&found, HALL), Some(1), "{found:?}");
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// A question of only common words past the opening ("what do you remember about me?") is asked
    /// of meaning alone, and what meaning finds is the answer, by the recall and by the search; with
    /// no meaning search, nothing.
    #[test]
    fn a_question_of_only_common_words_is_answered_by_meaning_alone() {
        let (mut store, dir) = open("meaning-alone");
        heard_room(&mut store);
        let cake = op(
            &mut store,
            json!({"op": "append", "at_unix_ms": NOW + 200, "heard": "Hey, Lamp. I told you about my cake.", "said": "Okay."}),
        )["id"]
            .as_u64()
            .unwrap();
        let finds = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let questions = [
            "Hey Lamp, what do you remember about me?",
            "Hey Lamp, what did I tell you?",
            "Hey Lamp, where is it?",
        ];
        for question in questions {
            let (ok, found) = ranked(&mut store, question);
            assert!(ok && found.is_empty(), "no meaning search: {found:?}");
        }
        store
            .enable_semantic(Box::new(Counted(finds.clone(), cake)))
            .unwrap();
        for question in questions {
            let (ok, found) = ranked(&mut store, question);
            assert!(ok);
            assert_eq!(
                found,
                ["Hey, Lamp. I told you about my cake."],
                "{question}"
            );
        }
        assert_eq!(finds.load(std::sync::atomic::Ordering::SeqCst), 3);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
        // The search, a known person's own, with the second version's common words.
        let (mut store, dir) = open("meaning-alone-search");
        store.enable_recall_fused();
        store.remember(&olivia(), NOW, "my car is blue").unwrap();
        let tea = store.remember(&olivia(), NOW, "my tea is jasmine").unwrap();
        let finds = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        store
            .enable_semantic(Box::new(Counted(finds.clone(), tea)))
            .unwrap();
        let wider = crate::days::Wider {
            fused: true,
            second: true,
            ..Default::default()
        };
        for question in questions {
            let ask = crate::store::Ask {
                query: Some(question),
                day: None,
                limit: 6,
                max_bytes: 2400,
            };
            let found: Vec<String> = (store.search_wider(&olivia(), &ask, false, wider).unwrap())
                .into_iter()
                .map(|record| record.text)
                .collect();
            assert_eq!(found, ["my tea is jasmine"], "{question}");
        }
        assert_eq!(finds.load(std::sync::atomic::Ordering::SeqCst), 3);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// A blank question asks nothing, whatever the meaning question says, as before.
    #[test]
    fn a_blank_question_asks_nothing_by_meaning() {
        let (mut store, dir) = open("blank-meaning");
        store.enable_recall_fused();
        let tea = store.remember(&olivia(), NOW, "my tea is jasmine").unwrap();
        let finds = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        store
            .enable_semantic(Box::new(Counted(finds.clone(), tea)))
            .unwrap();
        let wider = crate::days::Wider {
            fused: true,
            second: true,
            meaning_query: Some("which drink do I like?"),
            ..Default::default()
        };
        for blank in ["", "   "] {
            let ask = crate::store::Ask {
                query: Some(blank),
                day: None,
                limit: 6,
                max_bytes: 2400,
            };
            let found = store.search_wider(&olivia(), &ask, false, wider).unwrap();
            assert!(found.is_empty(), "{blank:?}: {found:?}");
        }
        assert_eq!(finds.load(std::sync::atomic::Ordering::SeqCst), 0);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// A blank question with `day_lines` and a day gives that day's lines, as before, and asks
    /// nothing by meaning.
    #[test]
    fn a_blank_question_on_a_day_gives_its_lines() {
        let (mut store, dir) = open("blank-day-lines");
        store.enable_recall_fused();
        let tea = store.remember(&olivia(), NOW, "my tea is jasmine").unwrap();
        store
            .append(
                &olivia(),
                NOW + 1,
                "Hey Lamp, the car is blue.",
                "Okay.",
                &[],
            )
            .unwrap();
        let finds = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        store
            .enable_semantic(Box::new(Counted(finds.clone(), tea)))
            .unwrap();
        let wider = crate::days::Wider {
            fused: true,
            second: true,
            day_lines: true,
            meaning_query: Some("which drink do I like?"),
            ..Default::default()
        };
        let ask = crate::store::Ask {
            query: Some("  "),
            day: crate::store::Day::parse("2026-10-13"),
            limit: 6,
            max_bytes: 2400,
        };
        let found = store.search_wider(&olivia(), &ask, false, wider).unwrap();
        let heard: Vec<&str> = found.iter().map(|record| record.heard.as_str()).collect();
        assert!(heard.contains(&"Hey Lamp, the car is blue."), "{heard:?}");
        assert_eq!(finds.load(std::sync::atomic::Ordering::SeqCst), 0);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// A recall without the room reads its question past the call, as one with it does.
    #[test]
    fn a_recall_of_their_own_lines_reads_past_the_call() {
        let (mut store, dir) = open("recall-own-call");
        for (at, heard) in [
            "Hey, Lamp. My coat is on the hook.",
            "Hey, Lamp. Thanks, Lamp.",
        ]
        .into_iter()
        .enumerate()
        {
            let done = op(
                &mut store,
                json!({"op": "append", "person": "p-b2471d941bf88836",
                       "at_unix_ms": NOW + at as u64, "heard": heard, "said": "Okay."}),
            );
            assert_eq!(done["ok"], true, "{done}");
        }
        let found = op(
            &mut store,
            json!({"op": "recall", "person": "p-b2471d941bf88836",
                   "query": "Hey Lamp, where is my coat?", "recall_v2": true, "stem": true,
                   "limit": 10}),
        );
        let heard: Vec<&str> = (found["entries"].as_array().into_iter().flatten())
            .filter_map(|entry| entry["heard"].as_str())
            .collect();
        assert_eq!(heard, ["Hey, Lamp. My coat is on the hook."], "{found}");
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// The correction pull with heard lines, each beginning with the lamp's name: a change is pulled
    /// to the line it shares a word with, not to every line for "hey" and "lamp".
    #[test]
    fn the_correction_pull_reads_heard_lines_past_their_opening() {
        const DAY: u64 = 86_400_000;
        let (mut store, dir) = open("pull-opening");
        store.enable_recall_fused();
        store.enable_correction_pull();
        let tea = "Hey, Lamp. My tea is jasmine.";
        let car = "Hey, Lamp. Actually, the car is red now.";
        let mint = "Okay, hey Lamp, actually my tea is mint now.";
        for (at, heard) in [
            (NOW - 2 * DAY, tea),
            (NOW - DAY, car),
            (NOW - DAY + 1, mint),
        ] {
            store.append(&olivia(), at, heard, "Okay.", &[]).unwrap();
        }
        let ask = crate::store::Ask {
            query: Some("jasmine"),
            day: None,
            limit: 6,
            max_bytes: 2400,
        };
        let wider = crate::days::Wider {
            fused: true,
            ..Default::default()
        };
        let heard: Vec<String> = (store.search_wider(&olivia(), &ask, false, wider).unwrap())
            .into_iter()
            .map(|record| record.heard)
            .collect();
        assert!(heard.iter().any(|line| line == mint), "{heard:?}");
        assert!(heard.iter().any(|line| line == tea), "{heard:?}");
        assert!(!heard.iter().any(|line| line == car), "{heard:?}");
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// The question can't be embedded: the recall answers by words and names, as before, and
    /// the lamp's name still finds nothing.
    #[test]
    fn a_question_that_can_t_be_embedded_is_answered_by_words_and_names() {
        let (mut store, dir) = open("meaning-fails");
        heard_room(&mut store);
        // Every heard line is embedded; no question is (each ends with a question mark).
        let embed = |text: &str| match text.ends_with('?') {
            true => Err("no vector".to_owned()),
            false => fake(text),
        };
        let backend = Local::new("fake", Box::new(embed)).with_exchanges(true);
        store.enable_semantic(Box::new(backend)).unwrap();
        caught_up(&mut store);
        let (ok, found) = ranked(&mut store, "Hey Lamp, who is Martha?");
        assert!(ok);
        assert!(
            rank_of(&found, MARTHA).is_some_and(|rank| rank <= 3),
            "{found:?}"
        );
        assert_eq!(found.len(), 3, "only the lines naming her: {found:?}");
        let (ok, found) = ranked(&mut store, "Hey Lamp, what sweet thing do I like?");
        assert!(ok);
        assert_eq!(
            rank_of(&found, CAKE),
            None,
            "words alone can't find it: {found:?}"
        );
        assert_eq!(found.len(), 4, "the lines saying like: {found:?}");
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Contract 0.239: a correction names a line by its number in the whole store, as each person's
    /// ids are counted from 1 by themselves. What it doesn't fit is refused and nothing is written.
    /// A line that was only said is replaced as a kept thing is: in Brain v3 most of what is told is
    /// only said, and the told line stayed current beside its correction (M4, 29-30 Dec).
    #[test]
    fn a_correction_reaches_the_line_it_names_in_whosever_scope() {
        let (mut store, dir) = open("correct");
        for person in [json!(SAM), json!("everyone")] {
            let kept = op(
                &mut store,
                json!({"op": "remember", "person": person, "at_unix_ms": NOW,
                "text": format!("the name of {person} is Anna")}),
            );
            assert_eq!(kept["id"], 1, "the same id in each scope");
        }
        op(
            &mut store,
            json!({"op": "append", "at_unix_ms": NOW, "heard": "her name is Anna"}),
        );
        let ask = json!({"op": "recall", "person": SAM, "query": "name", "with_room": true});
        let found = op(&mut store, ask.clone());
        let entries = found["entries"].as_array().unwrap().clone();
        assert_eq!(entries.len(), 3, "{found}");
        let shown: Vec<_> = entries.iter().map(|entry| entry["id"].clone()).collect();
        let correct = |number: &serde_json::Value, shown: &[serde_json::Value]| {
            json!({"op": "correct", "at_unix_ms": NOW + 1, "text": "her name is Hannah",
                   "replaces": number, "shown": shown, "speaker": SAM})
        };
        for entry in &entries {
            let refused = op(&mut store, correct(&entry["id"], &[]));
            assert_eq!(refused["reason"], "not_shown", "{refused}");
            let done = op(&mut store, correct(&entry["id"], &shown));
            assert_eq!(
                (&done["ok"], &done["replaced"]),
                (&json!(true), &entry["id"]),
                "{done}"
            );
            let again = op(&mut store, correct(&entry["id"], &shown));
            assert_eq!(again["error"], "changed_since", "{again}");
        }
        let after = op(&mut store, ask);
        let entries = after["entries"].as_array().unwrap();
        assert!(!after.to_string().contains("Anna"), "{after}");
        let texts: Vec<_> = entries.iter().map(|entry| &entry["text"]).collect();
        assert_eq!(texts, [&json!("her name is Hannah"); 3], "{after}");
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// M4 on Jade (kit-nova-1229, 30 Dec: said.jsonl:17 told, :45 corrected, :72 the corrected
    /// fact gone after "forget the kitchen"): a fact told only by saying it, corrected, then the old
    /// word forgotten. The told line is the room's exchange, never kept;
    /// the correction names it by the number a recall gave and takes its place, so recall finds
    /// the new fact alone, and "forget the bakery" takes the old line and leaves the new fact.
    #[test]
    fn a_correction_takes_the_place_of_a_told_line_and_outlives_a_forget_of_the_old_word() {
        let (mut store, dir) = open("correct-told");
        let said = |heard: &str, said: &str, at: u64| json!({"op": "append", "at_unix_ms": at, "heard": heard, "said": said});
        let told = op(
            &mut store,
            said(
                "Hey Lamp, my sister Ffion works at the bakery.",
                "Oh! A bakery. Does she bring home the bread?",
                NOW,
            ),
        );
        assert_eq!(told["ok"], true, "{told}");
        let ask = json!({"op": "recall", "query": "Ffion", "with_room": true});
        let found = op(&mut store, ask.clone());
        let [line] = found["entries"].as_array().unwrap().as_slice() else {
            panic!("{found}");
        };
        assert_eq!(line["kind"], "exchange", "{found}");
        let number = line["id"].clone();
        let right = "Ffion works at the library now";
        let done = op(
            &mut store,
            json!({"op": "correct", "at_unix_ms": NOW + 1, "text": right,
                   "replaces": number, "shown": [number]}),
        );
        assert_eq!(
            (&done["ok"], &done["replaced"]),
            (&json!(true), &number),
            "{done}"
        );
        op(
            &mut store,
            said(
                "Hey Lamp, actually Ffion works at the library now.",
                "Oh! Ffion's at the library now, not the bakery.",
                NOW + 2,
            ),
        );
        let texts = |found: &serde_json::Value| -> Vec<String> {
            let entries = found["entries"].as_array().unwrap().iter();
            entries
                .map(|entry| format!("{} {}", entry["heard"], entry["text"]))
                .collect()
        };
        let after = op(&mut store, ask.clone());
        assert!(
            texts(&after)
                .iter()
                .all(|text| !text.contains("at the bakery")),
            "{after}"
        );
        assert!(
            texts(&after).iter().any(|text| text.contains(right)),
            "{after}"
        );
        let forgot = op(
            &mut store,
            json!({"op": "forget_about", "about": [["bakery"]]}),
        );
        assert_ne!(forgot["removed"], 0, "{forgot}");
        let after = op(&mut store, ask);
        assert!(
            texts(&after).iter().any(|text| text.contains(right)),
            "{after}"
        );
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Up to 200 lines, and never more than one message of the bus takes, also of words that take
    /// more room written down than said. The other recalls keep their own most.
    #[test]
    fn a_recall_with_the_room_gives_as_many_as_one_message_takes() {
        let (mut store, dir) = open("room-most");
        // Hundreds of writes, none of which has to outlive a power cut.
        store.db.execute_batch("PRAGMA synchronous=OFF").unwrap();
        for n in 0..260 {
            let heard = format!("dinner {n}");
            op(
                &mut store,
                json!({"op": "append", "at_unix_ms": NOW + n, "heard": heard}),
            );
        }
        let ask = |more: &str| {
            json!({"op": "recall", "query": "dinner", "limit": 200, "max_bytes": 32768, "stem": true,
                   more: true})
        };
        let count = |found: serde_json::Value| found["entries"].as_array().unwrap().len();
        let found = op(&mut store, ask("with_room"));
        assert_eq!(found["more"], true);
        assert_eq!(count(found), 200);
        assert_eq!(count(op(&mut store, ask("recall_v2"))), 50);
        for n in 0..200 {
            let heard = format!("supper {n} {}", "\"".repeat(200));
            op(
                &mut store,
                json!({"op": "append", "at_unix_ms": NOW + 300 + n, "heard": heard}),
            );
        }
        let mut ask = ask("with_room");
        ask["query"] = json!("supper");
        let found = op(&mut store, ask);
        assert!(found.to_string().len() < pai_bus::MOST_BYTES);
        assert_eq!(found["more"], true);
        assert!(count(found) > 60);
        drop(store);
        fs::remove_dir_all(dir).unwrap();
    }
}
