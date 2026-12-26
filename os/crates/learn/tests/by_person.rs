//! A known person's talk, all the way: the mind's own line (`pai_mind::journal_line`), memory's store
//! and the learner's round (contract 0.239). Only the bus, the pages and the model are stood in for.
use pai_learn::learner::{Learner, World};
use pai_memory::days::Days;
use pai_memory::days_protocol::answer;
use pai_memory::store::{LocalTime, Options};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const NOW: u64 = 1_791_892_800_000;
const ANA: &str = "p-00000000000000aa";
const BEN: &str = "p-00000000000000bb";
const CY: &str = "p-00000000000000cc";

/// Memory's store, the lists written, and an engine whose list is every line it was given.
struct Lamp {
    store: Days,
    lists: BTreeMap<String, Vec<String>>,
    through: BTreeMap<String, u64>,
}

impl Lamp {
    fn ask(&mut self, body: &Value) -> Value {
        let answer = answer(&mut self.store, body.to_string().as_bytes(), NOW);
        let answer: Value = serde_json::from_str(answer.line.trim()).unwrap();
        assert_eq!(answer["ok"], true, "{body}: {answer}");
        answer
    }

    fn talks(&mut self, minute: u64, heard: &str, person: Option<&str>) {
        let at = NOW - 3_600_000 + minute * 60_000;
        let line = pai_mind::journal_line(at, heard, "I see.", person.map(str::to_owned));
        self.ask(&line);
    }

    fn list(&self, who: &str) -> Vec<&str> {
        let list = self.lists.get(who).into_iter().flatten();
        list.map(String::as_str).collect()
    }
}

impl World for Lamp {
    fn recall(&mut self, body: Value) -> Result<Value, String> {
        Ok(self.ask(&body))
    }

    fn remember(&mut self, body: Value) -> Result<Value, String> {
        if body["begin"] == true {
            return Ok(json!({"ok": true, "from": 1}));
        }
        let who = body["person"].as_str().unwrap().to_owned();
        let list = serde_json::from_value(body["list"].clone()).unwrap();
        self.through
            .insert(who.clone(), body["through"].as_u64().unwrap());
        self.lists.insert(who, list);
        Ok(json!({"ok": true}))
    }

    fn page(&mut self, body: Value) -> Result<Value, String> {
        assert_eq!(body["page"], "learned");
        let id = body["who"].as_str().unwrap();
        let list = self.list(id);
        let text: String = list.iter().map(|line| format!("- {line}\n")).collect();
        let mut reply = match id {
            ANA => json!({"ok": true, "text": text, "who": "Ana"}),
            BEN => json!({"ok": true, "text": text, "who": null}),
            _ => json!({"ok": true, "text": text}), // Previous memory service.
        };
        reply["through"] = json!(self.through.get(id));
        Ok(reply)
    }

    fn engine(&mut self, input: &Value) -> Result<Vec<String>, String> {
        let mut list: Vec<String> = serde_json::from_value(input["list"].clone()).unwrap();
        let talk = input["talk"].as_array().unwrap();
        let request = pai_learn::list::ask(input).unwrap();
        let words = request[1]["content"].as_str().unwrap();
        let given: Value = serde_json::from_str(words).unwrap();
        assert!(![ANA, BEN, CY].iter().any(|id| words.contains(id)));
        for line in talk {
            let expected = match line["heard"].as_str().unwrap() {
                "I play chess" | "My sister is Eva" => json!("Ana"),
                _ => Value::Null,
            };
            assert_eq!(given.get("who"), Some(&expected));
        }
        list.extend((talk.iter()).map(|line| line["heard"].as_str().unwrap().to_owned()));
        Ok(list)
    }

    fn told(&self, _at_unix_ms: Option<u64>) -> Option<String> {
        None
    }
}

#[test]
fn what_a_known_person_told_the_lamp_reaches_their_own_list_and_nobody_elses() {
    let dir = tempfile::tempdir().unwrap();
    let options = Options {
        dir: dir.path().join("store"),
        keep_days: 30,
        local: LocalTime::Offset(0),
    };
    let mut lamp = Lamp {
        store: Days::open(options, NOW).unwrap(),
        through: BTreeMap::new(),
        lists: BTreeMap::from([("everyone".into(), vec!["Old mixed profile".into()])]),
    };
    let mut learner = Learner::default();
    lamp.talks(0, "I play chess", Some(ANA));
    lamp.talks(1, "I keep bees", Some(BEN));
    lamp.talks(2, "It is raining", None);
    learner.round(&mut lamp).unwrap().unwrap();
    assert_eq!(lamp.list(ANA), ["I play chess"]);
    assert_eq!(lamp.list(BEN), ["I keep bees"]);
    // The next round reads on from there: each line once.
    lamp.talks(3, "My sister is Eva", Some(ANA));
    lamp.talks(4, "I have a dog", Some(CY));
    learner.round(&mut lamp).unwrap().unwrap();
    assert_eq!(lamp.list(ANA), ["I play chess", "My sister is Eva"]);
    assert_eq!(lamp.list(BEN), ["I keep bees"]);
    assert_eq!(lamp.list(CY), ["I have a dog"]);
    assert_eq!(lamp.lists.len(), 4);
    assert_eq!(lamp.list("everyone"), ["Old mixed profile"]);
    lamp.talks(5, "I also play chess", None);
    assert!(learner.round(&mut lamp).unwrap().is_none());
}

/// Both conversations belong to the room. A name found in one can retrieve
/// the other without opening the other speaker's personal page.
#[test]
fn a_second_search_by_name_finds_another_speakers_line_as_theirs() {
    use pai_mind::{bus_door, remembered::Asked};
    let dir = tempfile::tempdir().unwrap();
    let mut lamp = Lamp {
        store: Days::open(
            Options {
                dir: dir.path().join("store"),
                keep_days: 30,
                local: LocalTime::Offset(0),
            },
            NOW,
        )
        .unwrap(),
        through: BTreeMap::new(),
        lists: BTreeMap::new(),
    };
    lamp.talks(0, "My tutor is Jules.", Some(ANA));
    lamp.talks(25, "Jules is moving to Lima.", Some(BEN));
    let mut search = |words: &str| {
        let mut q = bus_door::recall_ask(&Asked {
            person: Some(ANA.to_owned()),
            words: words.to_owned(),
            ..Default::default()
        });
        q["words_first"] = json!(true);
        bus_door::recalled_lines(&lamp.ask(&q), None).join("\n")
    };
    let first = search("tutor");
    assert!(
        first.contains("the person here now said: My tutor is Jules."),
        "{first}"
    );
    assert!(!first.contains("Lima"));
    let next = search("Jules");
    assert!(
        next.contains("somebody else said: Jules is moving to Lima."),
        "{next}"
    );
    assert!(!next.contains(BEN));
}
