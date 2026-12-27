//! Words stay here until the final reading and its own settled verdict meet.
//! The door tells a computer only which of its registered phrases matched.
use pai_msgs::{CallVerdict, HearingLine, ReadAgain, WorldHappened};
use serde_json::Value;
use std::collections::VecDeque;

#[derive(Default)]
pub(crate) struct Phrases(VecDeque<(String, Pending)>);

// Watch is Debug. Never print a pending sentence.
impl std::fmt::Debug for Phrases {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Phrases").field(&self.0.len()).finish()
    }
}

#[derive(Default)]
enum Pending {
    #[default]
    Waiting,
    Words(String),
    Called,
    Done,
}

impl Phrases {
    fn entry(&mut self, id: &str) -> &mut Pending {
        if let Some(i) = self.0.iter().position(|(line, _)| line == id) {
            return &mut self.0[i].1;
        }
        // Bound partial joins and spent ids to the same history the lamp carries.
        if self.0.len() == WorldHappened::ENTRIES_MOST {
            self.0.pop_front();
        }
        self.0.push_back((id.to_owned(), Pending::Waiting));
        &mut self.0.back_mut().unwrap().1
    }

    pub(crate) fn line(&mut self, payload: &Value) -> Option<String> {
        let heard: HearingLine = serde_json::from_value(payload.clone()).ok()?;
        heard.check().ok()?;
        if !heard.r#final || heard.again == Some(ReadAgain::Coming) {
            return None;
        }
        let state = self.entry(&heard.line);
        if matches!(state, Pending::Done) {
            return None;
        }
        let words = heard
            .said_whole()
            .filter(|text| !heard.care && !heard.harm && !pai_care::said_harm(text));
        let Some(words) = words else {
            *state = Pending::Done;
            return None;
        };
        if matches!(state, Pending::Called) {
            *state = Pending::Done;
            return Some(words.to_owned());
        }
        *state = Pending::Words(words.to_owned());
        None
    }

    pub(crate) fn verdict(&mut self, payload: &Value) -> Option<String> {
        let verdict: CallVerdict = serde_json::from_value(payload.clone()).ok()?;
        verdict.check().ok()?;
        let called = verdict.to_the_lamp()?;
        let state = self.entry(&verdict.line);
        if !called {
            *state = Pending::Done;
            return None;
        }
        match std::mem::replace(state, Pending::Done) {
            Pending::Words(words) => Some(words),
            Pending::Done => None,
            _ => {
                *state = Pending::Called;
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn line() -> Value {
        json!({"line":"l-1","start_us":1,"final":true,"called":{"open":false},"words":"Lights please!"})
    }
    fn verdict() -> Value {
        json!({"line":"l-1","settled":true,"called":{"open":true,"why":"name"},"waited_ms":1,"at_us":1001})
    }

    #[test]
    fn correction_and_verdict_in_either_order_only_once() {
        for first in [false, true] {
            let mut p = Phrases::default();
            let mut heard = line();
            let yes = verdict();
            let mut early = yes.clone();
            early["settled"] = json!(false);
            assert_eq!(p.verdict(&early), None);
            heard["again"] = json!("coming");
            assert_eq!(p.line(&heard), None);
            if first {
                assert_eq!(p.verdict(&yes), None);
            }
            heard["again"] = json!("better");
            heard["words"] = json!("Good night lamp");
            let mut got = p.line(&heard);
            if !first {
                assert_eq!(got, None);
                assert!(!format!("{p:?}").contains("Good night"));
                got = p.verdict(&yes);
            }
            assert_eq!(got.as_deref(), Some("Good night lamp"));
            assert_eq!(p.line(&heard), None);
            assert_eq!(p.verdict(&yes), None);
        }
    }
    #[test]
    fn different_line_revoked_care_typed_and_incomplete_never_match() {
        for (field, value) in [
            ("line", json!("other")),
            ("care", json!(true)),
            ("opened", json!("typed")),
            ("final", json!(false)),
            ("again", json!("coming")),
            ("words", json!("")),
        ] {
            let mut p = Phrases::default();
            let mut heard = line();
            heard[field] = value;
            assert_eq!(p.line(&heard), None);
            assert_eq!(p.verdict(&verdict()), None, "{field}");
        }
        let mut p = Phrases::default();
        let mut no = verdict();
        no["called"] = json!({"open":false});
        assert_eq!(p.line(&line()), None);
        assert_eq!(p.verdict(&no), None);
        assert_eq!(p.verdict(&verdict()), None);
    }
}
