//! What the voice's save to the account's history needs of the Days store
//! (#7771, the first builder's 17:09 ruling on #7957), beside the store's
//! epoch (`Days::history_epoch`, `pai_msgs::history_turn_id`):
//!
//! - **`history_issued`**: the epoch, and the last id given in each scope
//!   (`next_id - 1`), never a word.
//! - **`exchanges_after`**: a scope's exchanges after an id, oldest first,
//!   at most [`MOST_EXCHANGES`] and about [`MOST_TEXT_BYTES`] of text, so a
//!   voice that restarted sends what the server never took. Memory stays the
//!   one copy of the words: the voice keeps only a mark per scope.
//!
//! And what `pai-learn` reads the talk by (contract 0.239): **`said_by`** and
//! **`said_after`**, by who said a line and not by the scope it stands in.
//! What a known person says stands with the room's lines, with who said it,
//! so it is on both lists. Lines go by their number in the whole store.
use crate::days::{Days, Result};
use crate::search;
use crate::store::{self, Person};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

/// The request that tells the epoch and each scope's last id.
pub const ISSUED_OP: &str = "history_issued";
/// The most exchanges one `exchanges_after` gives.
pub const MOST_EXCHANGES: u64 = 100;
/// About the most text one `exchanges_after` gives; one exchange always.
pub const MOST_TEXT_BYTES: usize = 48 * 1024;

impl Days {
    /// The last id given in each scope, `next_id - 1`.
    pub fn issued(&self) -> Result<Vec<(String, u64)>> {
        let mut statement = self
            .db
            .prepare("SELECT person,next_id FROM people ORDER BY person")?;
        let rows = statement
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u64>(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows
            .into_iter()
            .map(|(person, next)| (person, next.saturating_sub(1)))
            .collect())
    }

    /// `person`'s exchanges after `after`, oldest first: at most `limit`
    /// (and [`MOST_EXCHANGES`]), stopping once about [`MOST_TEXT_BYTES`] of
    /// text is given; and whether more follow.
    pub fn exchanges_after(
        &self,
        person: &Person,
        after: u64,
        limit: u64,
    ) -> Result<(Vec<Value>, bool)> {
        let limit = limit.clamp(1, MOST_EXCHANGES);
        let mut statement = self.db.prepare(
            "SELECT id,at_unix_ms,heard,said FROM entries WHERE person=?1 AND kind='exchange' AND id>?2 ORDER BY id LIMIT ?3",
        )?;
        let rows = statement
            .query_map(params![person.as_str(), after, limit + 1], line)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(paged(rows, limit))
    }

    /// Everybody who said something, and the room, each with the number their
    /// newest `back` lines come after.
    pub fn said_by(&self, back: u64) -> Result<Vec<(String, u64)>> {
        let mut everybody = self.db.prepare(
            "SELECT DISTINCT person FROM entries WHERE kind='exchange' UNION SELECT DISTINCT speaker FROM speakers WHERE speaker!=?1",
        )?;
        let guest = [pai_msgs::known::GUEST_SPEAKER];
        let everybody = everybody
            .query_map(guest, |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut start = self.db.prepare(&format!(
            "SELECT coalesce((SELECT rid FROM ({SAID_BY}) ORDER BY rid DESC LIMIT 1 OFFSET ?3),0)"
        ))?;
        (everybody.into_iter())
            .map(|who| {
                let after = start.query_row(params![who, 0, back], |r| r.get(0))?;
                Ok((who, after))
            })
            .collect()
    }

    /// What `person` said after the line numbered `after`, oldest first: with
    /// the room's lines of theirs; the room's are all that stand with it.
    /// Paged as [`Self::exchanges_after`].
    pub fn said_after(
        &self,
        person: &Person,
        after: u64,
        limit: u64,
    ) -> Result<(Vec<Value>, bool)> {
        let limit = limit.clamp(1, MOST_EXCHANGES);
        let mut statement = self.db.prepare(&format!(
            "SELECT rid,at_unix_ms,heard,said FROM ({SAID_BY}) ORDER BY rid LIMIT ?3"
        ))?;
        let rows = statement
            .query_map(params![person.as_str(), after, limit + 1], line)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(paged(rows, limit))
    }
}

impl Days {
    /// The room's `lines`, each by its id and its time, were said by
    /// `speaker`, whom the eyes know only now. A line that is gone, that has
    /// somebody already, or whose time is another's stays as it is. How many
    /// got them.
    pub fn whose(&mut self, speaker: &str, lines: &[(u64, u64)]) -> Result<usize> {
        if !pai_msgs::known::is_person_id(speaker) {
            return Err(crate::nightly::bad(
                "a speaker is the id of one person the eyes know",
            ));
        }
        let tx = self.db.transaction()?;
        let mut theirs = 0;
        for (id, at) in lines {
            theirs += tx.execute(
                "INSERT INTO speakers(rid,speaker) SELECT rid,?1 FROM entries WHERE person=?2 AND id=?3 AND at_unix_ms=?4 AND kind='exchange' AND rid NOT IN (SELECT rid FROM speakers)",
                params![speaker, Person::EVERYONE, id, at],
            )?;
        }
        tx.commit()?;
        Ok(theirs)
    }
}

impl Days {
    /// What the lamp looked up for the room's line `id` of the time `at` and told them, beside what
    /// it answered at once: a line that is gone, or whose time is another's, gets nothing. Whether
    /// it did.
    pub fn found(&mut self, id: u64, at: u64, text: &str) -> Result<bool> {
        let tx = self.db.transaction()?;
        let line = tx
            .query_row(
                "SELECT rid,heard,said,text FROM entries WHERE person=?1 AND id=?2 AND at_unix_ms=?3 AND kind='exchange'",
                params![Person::EVERYONE, id, at],
                |r| Ok((r.get::<_, u64>(0)?, [r.get(1)?, r.get(2)?, r.get(3)?])),
            )
            .optional()?;
        let Some((rid, [heard, said, before])): Option<(u64, [String; 3])> = line else {
            return Ok(false);
        };
        // Two things may be looked up for one line.
        let text = store::whole(&format!("{before} {text}"));
        tx.execute(
            "UPDATE entries SET text=?2 WHERE rid=?1",
            params![rid, text],
        )?;
        tx.execute(
            "UPDATE search SET body=?2 WHERE rowid=?1",
            params![rid, search::text(&format!("{heard} {said} {text}"))],
        )?;
        tx.commit()?;
        Ok(true)
    }
}

impl Days {
    /// They left there what the lamp asked them in the exchange `number` of the time `at`. One that is gone, whose time is
    /// another's or that isn't `speaker`'s stays as it is. Whether it has the mark now.
    pub fn left_there(&mut self, speaker: &str, number: u64, at: u64) -> Result<bool> {
        if !pai_msgs::known::is_person_id(speaker) {
            return Err(crate::nightly::bad(
                "a speaker is the id of one person the eyes know",
            ));
        }
        // In one statement, so that no forget comes between the look and the mark.
        let marked = self.db.execute(
            "INSERT OR REPLACE INTO left_there(rid) SELECT e.rid FROM entries e WHERE e.rid=?1 AND e.at_unix_ms=?2 AND e.kind='exchange' AND e.active=1 AND (e.person=?3 OR (e.person=?4 AND EXISTS (SELECT 1 FROM speakers s WHERE s.rid=e.rid AND s.speaker=?3)))",
            params![number, at, speaker, Person::EVERYONE],
        )?;
        Ok(marked == 1)
    }
}

/// The exchanges of who is `?1` after the number `?2`.
const SAID_BY: &str = "SELECT rid,at_unix_ms,heard,said FROM entries WHERE kind='exchange' AND person=?1 AND rid>?2 UNION ALL SELECT e.rid,e.at_unix_ms,e.heard,e.said FROM speakers s JOIN entries e ON e.rid=s.rid WHERE s.speaker=?1 AND s.rid>?2 AND e.kind='exchange' AND e.person!=?1";

/// An exchange's id or number, its time, what was heard and what was said.
type Line = (u64, u64, String, String);

fn line(row: &rusqlite::Row<'_>) -> rusqlite::Result<Line> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
}

/// At most `limit` of `rows` and about [`MOST_TEXT_BYTES`] of text, and
/// whether more follow.
fn paged(rows: Vec<Line>, limit: u64) -> (Vec<Value>, bool) {
    let mut given = Vec::new();
    let mut bytes = 0usize;
    let mut more = rows.len() as u64 > limit;
    for (id, at_unix_ms, heard, said) in rows.into_iter().take(limit as usize) {
        let size = heard.len() + said.len();
        if !given.is_empty() && bytes + size > MOST_TEXT_BYTES {
            more = true;
            break;
        }
        bytes += size;
        given.push(json!({"id":id,"at_unix_ms":at_unix_ms,"heard":heard,"said":said}));
    }
    (given, more)
}

#[cfg(test)]
mod tests {
    use crate::days::Days;
    use crate::days_protocol::answer;
    use crate::store::LocalTime;
    use crate::store::Options as DaysOptions;
    use serde_json::{Value, json};
    use std::path::{Path, PathBuf};

    const NOON: u64 = 1_760_356_800_000;

    fn dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("lamp-memory-history-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn open(dir: &Path) -> Days {
        Days::open(
            DaysOptions {
                dir: dir.to_path_buf(),
                keep_days: 30,
                local: LocalTime::Offset(0),
            },
            NOON,
        )
        .unwrap()
    }

    fn ask(store: &mut Days, line: Value) -> Value {
        let answer = answer(store, line.to_string().as_bytes(), NOON);
        serde_json::from_str(answer.line.trim()).unwrap()
    }

    /// The epoch `history_issued` tells is kept across a reopen, and new
    /// after a reset (the database gone).
    #[test]
    fn the_issued_epoch_lives_and_dies_with_the_store() {
        let dir = dir("id");
        let first = {
            let mut store = open(&dir);
            ask(&mut store, json!({"op":"history_issued"}))["epoch"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        assert!(pai_msgs::is_history_epoch(&first), "{first}");
        let again = {
            let mut store = open(&dir);
            ask(&mut store, json!({"op":"history_issued"}))["epoch"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        assert_eq!(first, again);
        std::fs::remove_dir_all(&dir).unwrap();
        let mut store = open(&dir);
        let reset = ask(&mut store, json!({"op":"history_issued"}))["epoch"]
            .as_str()
            .unwrap()
            .to_owned();
        assert_ne!(first, reset);
        drop(store);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `history_issued` tells each scope's last id; `exchanges_after` a scope's
    /// exchanges after an id, oldest first, paged, never a kept thing.
    #[test]
    fn exchanges_after_an_id_are_given_oldest_first() {
        let dir = dir("after");
        let mut store = open(&dir);
        for n in 1..=5u64 {
            let line = json!({"op":"append","person":"p-a","at_unix_ms":NOON + n,"heard":format!("h{n}"),"said":format!("s{n}")});
            assert_eq!(ask(&mut store, line)["id"], n);
        }
        ask(
            &mut store,
            json!({"op":"remember","person":"p-a","at_unix_ms":NOON,"text":"tea"}),
        );
        ask(
            &mut store,
            json!({"op":"append","at_unix_ms":NOON,"heard":"room","said":"hi"}),
        );
        let told = ask(&mut store, json!({"op":"history_issued"}));
        assert_eq!(told["issued"]["p-a"], 6, "{told}");
        assert_eq!(told["issued"]["everyone"], 1, "{told}");
        let page = ask(
            &mut store,
            json!({"op":"exchanges_after","person":"p-a","after":2,"limit":2}),
        );
        assert_eq!(page["more"], true, "{page}");
        let ids: Vec<u64> = page["exchanges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].as_u64().unwrap())
            .collect();
        assert_eq!(ids, [3, 4]);
        assert_eq!(page["exchanges"][0]["heard"], "h3");
        assert_eq!(page["exchanges"][0]["said"], "s3");
        assert_eq!(page["exchanges"][0]["at_unix_ms"], NOON + 3);
        let rest = ask(
            &mut store,
            json!({"op":"exchanges_after","person":"p-a","after":4,"limit":20}),
        );
        assert_eq!(rest["more"], false, "{rest}");
        assert_eq!(rest["exchanges"].as_array().unwrap().len(), 1, "{rest}");
        let room = ask(&mut store, json!({"op":"exchanges_after","after":0}));
        assert_eq!(room["exchanges"][0]["heard"], "room", "{room}");
        drop(store);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Contract 0.239: a room line gets its person once the eyes know them, by its id and time
    /// both; one that has somebody, or is gone, stays as it is.
    #[test]
    fn a_line_from_before_a_face_was_known_gets_its_person_once() {
        const ANA: &str = "p-00000000000000aa";
        const BEN: &str = "p-00000000000000bb";
        let dir = dir("whose");
        let mut store = open(&dir);
        for n in 0..3 {
            let line =
                json!({"op":"append","at_unix_ms":NOON + n,"heard":format!("h{n}"),"said":"ok"});
            ask(&mut store, line);
        }
        let mut whose = |who: &str, lines: Value| {
            ask(
                &mut store,
                json!({"op":"whose","speaker":who,"lines":lines}),
            )
        };
        assert_eq!(
            whose(ANA, json!([[1, NOON], [2, NOON], [9, NOON]]))["theirs"],
            1
        );
        assert_eq!(whose(BEN, json!([[1, NOON], [3, NOON + 2]]))["theirs"], 1);
        assert_eq!(whose("guest", json!([[2, NOON + 1]]))["ok"], false);
        for (who, heard) in [(ANA, "h0"), (BEN, "h2")] {
            let theirs = ask(
                &mut store,
                json!({"op":"said_after","person":who,"after":0}),
            );
            let lines = theirs["exchanges"].as_array().unwrap();
            assert_eq!((lines.len(), &lines[0]["heard"]), (1, &json!(heard)));
        }
        let gone = ask(&mut store, json!({"op":"forget_said","speaker":ANA}));
        assert_eq!(gone["ok"], true, "{gone}");
        let room = ask(&mut store, json!({"op":"said_after","after":0}));
        assert_eq!(room["exchanges"].as_array().unwrap().len(), 2, "{room}");
        drop(store);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// What was looked up for a line stands with it, is found by its own words, and goes with it, or by
    /// itself when only it names what is forgotten.
    #[test]
    fn what_was_found_stands_with_the_line_it_was_asked_in() {
        let dir = dir("found");
        let mut store = open(&dir);
        let line = json!({"op":"append","at_unix_ms":NOON,"heard":"is the museum open?","said":"One moment."});
        ask(&mut store, line);
        let mut found = |id: u64, at: u64| {
            let text = "On Fridays until nine.";
            ask(
                &mut store,
                json!({"op":"found","id":id,"at_unix_ms":at,"text":text}),
            )["found"]
                .clone()
        };
        assert_eq!(found(1, NOON), true);
        assert_eq!(found(1, NOON + 1), false, "another line's time");
        assert_eq!(found(2, NOON), false, "no such line");
        for words in ["museum", "nine"] {
            let told = ask(&mut store, json!({"op":"recall","query":words}));
            let entries = told["entries"].as_array().unwrap();
            assert_eq!(entries.len(), 1, "{words}: {told}");
            assert_eq!(entries[0]["said"], "One moment.");
            assert_eq!(entries[0]["found"], "On Fridays until nine.");
        }
        let more = json!({"op":"found","id":1,"at_unix_ms":NOON,"text":"It costs ten."});
        assert_eq!(ask(&mut store, more)["found"], true);
        let told = ask(&mut store, json!({"op":"recall","query":"museum"}));
        assert_eq!(
            told["entries"][0]["found"], "On Fridays until nine. It costs ten.",
            "two things looked up for one line"
        );
        let extra = format!("{}The entrance is on Hawthorne.", "Open. ".repeat(210));
        ask(
            &mut store,
            json!({"op":"found","id":1,"at_unix_ms":NOON,"text":extra}),
        );
        let long = ask(&mut store, json!({"op":"recall","query":"Hawthorne"}));
        assert_eq!(
            long["entries"][0]["found"],
            format!("On Fridays until nine. It costs ten. {extra}")
        );
        let gone = ask(&mut store, json!({"op":"forget_about","about":[["nine"]]}));
        assert_eq!(
            (&gone["removed"], &gone["kept_lines"]),
            (&json!(0), &json!(1)),
            "{gone}"
        );
        let told = ask(&mut store, json!({"op":"recall","query":"nine"}));
        assert_eq!(told["entries"], json!([]), "{told}");
        // What was found and said back goes; the line it was asked in names none of it, and stays.
        let told = ask(&mut store, json!({"op":"recall","query":"museum"}));
        let entries = told["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1, "{told}");
        assert_eq!(entries[0]["heard"], "is the museum open?", "{told}");
        assert_eq!(entries[0]["said"], "", "{told}");
        assert!(entries[0]["found"].is_null(), "{told}");
        let gone = ask(
            &mut store,
            json!({"op":"forget_about","about":[["museum"]]}),
        );
        assert_eq!(gone["removed"], 1, "{gone}");
        let told = ask(&mut store, json!({"op":"recall","query":"museum"}));
        assert_eq!(told["entries"], json!([]), "{told}");
        drop(store);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Contract 0.239: a line of a known person's stands with the room's, as the mind writes it, and
    /// comes back when that person's talk is asked for, in the order it was said, beside the lines
    /// kept under them. Nobody else's does, and a guest is nobody.
    #[test]
    fn a_persons_talk_is_found_by_who_said_it_wherever_it_stands() {
        const ANA: &str = "p-00000000000000aa";
        const BEN: &str = "p-00000000000000bb";
        let dir = dir("said");
        let mut store = open(&dir);
        for (n, (heard, extra)) in [
            ("before", json!({"person": ANA})),
            ("nobody", json!({})),
            ("ana one", json!({"speaker": ANA})),
            (
                "a guest",
                json!({"speaker": pai_msgs::known::GUEST_SPEAKER}),
            ),
            ("ben", json!({"speaker": BEN})),
            ("ana two", json!({"speaker": ANA})),
        ]
        .into_iter()
        .enumerate()
        {
            let mut line =
                json!({"op":"append","at_unix_ms":NOON + n as u64,"heard":heard,"said":"ok"});
            let all = line.as_object_mut().unwrap();
            all.extend(extra.as_object().unwrap().clone());
            assert_eq!(ask(&mut store, line)["ok"], true, "{heard}");
        }
        let mut after = |ask_: Value| -> (Vec<String>, u64, bool) {
            let page = ask(&mut store, ask_);
            let lines = page["exchanges"].as_array().unwrap();
            let heard = |line: &Value| line["heard"].as_str().unwrap().to_owned();
            let newest = lines.last().map_or(0, |line| line["id"].as_u64().unwrap());
            (
                lines.iter().map(heard).collect(),
                newest,
                page["more"] == true,
            )
        };
        let (first, newest, more) =
            after(json!({"op":"said_after","person":ANA,"after":0,"limit":2}));
        assert_eq!(
            (first, more),
            (vec!["before".into(), "ana one".to_owned()], true)
        );
        let (rest, _, more) = after(json!({"op":"said_after","person":ANA,"after":newest}));
        assert_eq!((rest, more), (vec!["ana two".to_owned()], false));
        assert_eq!(
            after(json!({"op":"said_after","person":BEN,"after":0})).0,
            ["ben"]
        );
        let (room, _, _) = after(json!({"op":"said_after","after":0}));
        assert_eq!(room, ["nobody", "ana one", "a guest", "ben", "ana two"]);
        let said = ask(&mut store, json!({"op":"said_by","back":1}))["said"].clone();
        let everybody: Vec<&String> = said.as_object().unwrap().keys().collect();
        assert_eq!(everybody, ["everyone", ANA, BEN], "{said}");
        let newest = json!({"op":"said_after","person":ANA,"after":said[ANA]});
        assert_eq!(
            ask(&mut store, newest)["exchanges"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(said[BEN], 0, "all of a person who said less");
        drop(store);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
