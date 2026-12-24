//! Piece 8's check (the PM's 00:43 on #11876, c7961332076): trial 3's forty cases, answered by
//! Qwen 4 with the shipped opening (`os/deploy/robots/lamp/thought/`), each read by the real
//! parser. The answers are a synthetic fixture: trial 3's made-up cases, and the model's text for
//! each case's test moment (`fixtures/opening40-qwen.jsonl`, one JSON object a line:
//! `{id, family, text}`). It shows whether the model writes a record, actions block included,
//! that `record::parse` accepts.
use pai_mind::think::record::{self, Kind};
use serde_json::Value;

const FIXTURE: &str = include_str!("fixtures/opening40-qwen.jsonl");

/// The answers the parser refuses, by case id, with the reason it gives. Pinned, so a parser
/// change that takes or refuses another of them shows here.
const REFUSED: &[(&str, &str)] = &[];

/// How many of the forty name their mood with one of the four words (contract 0.41), pinned.
const MOOD_CLOSED: usize = 40;

fn answers() -> Vec<(String, String, String)> {
    FIXTURE
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let row: Value = serde_json::from_str(line).expect("a fixture line is JSON");
            let field = |name: &str| row[name].as_str().expect("a string field").to_owned();
            (field("id"), field("family"), field("text"))
        })
        .collect()
}

#[test]
fn the_forty_answers_are_read_by_the_real_parser() {
    let all = answers();
    assert_eq!(
        all.len(),
        40,
        "one answer for each of trial 3's forty cases"
    );
    let mut refused = Vec::new();
    let (mut with_actions, mut kinds, mut moods) = (0, std::collections::BTreeMap::new(), 0);
    for (id, _, text) in &all {
        match record::parse(text) {
            Ok(r) => {
                if !r.actions.is_empty() {
                    with_actions += 1;
                }
                for action in &r.actions {
                    *kinds.entry(format!("{:?}", action.kind)).or_insert(0) += 1;
                }
                if ["glad", "lively", "low", "calm"].contains(&r.answers.mood.as_str()) {
                    moods += 1;
                }
            }
            Err(why) => refused.push((id.clone(), why.0)),
        }
    }
    eprintln!(
        "opening40: {} parsed, {} refused, {with_actions} with actions, kinds {kinds:?}, {moods} moods of the four",
        all.len() - refused.len(),
        refused.len()
    );
    let pinned: Vec<(String, &str)> = REFUSED
        .iter()
        .map(|(id, why)| (id.to_string(), *why))
        .collect();
    assert_eq!(refused, pinned, "the refused answers, and why");
    assert_eq!(
        moods, MOOD_CLOSED,
        "answers whose mood is one of the four words"
    );
}

#[test]
fn no_answer_asks_an_act_the_contract_refuses() {
    for (id, _, text) in answers() {
        let Ok(r) = record::parse(&text) else {
            continue;
        };
        for action in &r.actions {
            assert!(action.check().is_ok(), "{id}: {action:?}");
            if action.kind == Kind::Note {
                assert!(
                    !action.what.to_ascii_lowercase().starts_with("about them:"),
                    "{id}: untyped"
                );
            }
        }
    }
}
