//! A timer or a reminder that is due while no mind is there is told all the same, in plain words
//! (`docs/act.md`, "With no mind").
//!
//! `pai-mind` tells what `schedule/due` names, and acknowledges it. Gone, it can't. What was asked for is a
//! promise, and its plain words ([`pai_msgs::ring_words`]) need no model: so they are asked for here, under a
//! name the mind gives its own asks for it too. A mind that comes back finds that ask, or its end, and doesn't
//! tell it again; and what the mind before asked for is waited for here. Nothing is counted: the schedule says each
//! second what is due, and that is when it is looked at.

use pai_msgs::{
    ActFrom, ActRequest, RobotOutcome, ScheduleDue, ScheduleNotice, ScheduledKind, Went,
};
use serde_json::{Value, json};

/// What there is to do for what is due.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Do {
    /// These words, in English, asked for as an ask whose id begins so.
    Say(String, String),
    /// It was told by this ask: `pai-schedule` takes this and lets it go.
    Told(String, Value),
}

/// What is due, and how telling it went.
#[derive(Debug, Default)]
pub struct Rung {
    /// `schedule/due` as said last, until it is looked at.
    due: Option<ScheduleDue>,
    /// How each ask for it begins, once it was looked at.
    begins: Option<String>,
    /// The ask it was told by.
    told: Option<String>,
    /// How it begins was heard, and the voice couldn't make the rest.
    begun: bool,
}

impl Rung {
    /// `schedule/due` as it is now.
    pub fn read(&mut self, due: ScheduleDue) {
        self.due = due.check().is_ok().then_some(due);
        // Whose ends are looked for: kept while a mind is there too, which may go before it acknowledged.
        let begins = self.due.as_ref().and_then(ScheduleDue::asks_begin);
        if begins != self.begins {
            *self = Self {
                due: self.due.take(),
                begins,
                ..Self::default()
            };
        }
    }

    /// An ask ended so. A person who stops it has had it.
    pub fn ended(&mut self, end: &RobotOutcome) {
        let Some(begins) = &self.begins else { return };
        if !end.ask.starts_with(begins.as_str()) {
            return;
        }
        let heard = end.outcome == Went::Did && end.heard != Some(0);
        self.told = (heard || end.stopped_by_a_person()).then(|| end.ask.clone());
        self.begun = end.outcome == Went::Failed && end.heard.is_some_and(|heard| heard > 0);
    }

    /// What there is to do while no mind is there, once for each word of the schedule. `asked`: the asks
    /// there are. `online`: the internet can be reached, which the voice needs for words it hasn't kept.
    pub fn due(&mut self, asked: &[String], online: Option<bool>) -> Option<Do> {
        let due = self.due.take()?;
        let begins = self.begins.as_ref()?;
        let notice = due.oldest.as_ref()?;
        if let Some(ask) = &self.told {
            return Some(Do::Told(ask.clone(), acknowledged(&due, notice, ask)));
        }
        if asked.iter().any(|ask| ask.starts_with(begins.as_str()))
            || self.begun && online == Some(false)
        {
            return None;
        }
        // It sounded during a call: its words are held until the talk can say them.
        if notice.rang {
            return None;
        }
        // One with no words is no line of the lamp's: only a mind can do it.
        let words = notice.words.as_ref()?;
        let kind = match words.kind {
            ScheduledKind::Timer => "timer",
            ScheduledKind::Reminder => "reminder",
            ScheduledKind::Skill => return None,
        };
        let words = pai_msgs::ring_words(kind, &words.text);
        Some(Do::Say(begins.clone(), words))
    }

    /// Whether the schedule said something since it was last looked at.
    pub fn waits(&self) -> bool {
        self.due.as_ref().is_some_and(|due| due.oldest.is_some())
    }
}

/// What `pai-schedule` takes as the word that `notice` was told by `ask`.
fn acknowledged(due: &ScheduleDue, notice: &ScheduleNotice, ask: &str) -> Value {
    let guard = json!({"store_id": due.store_id, "revision": due.revision, "request_id": ask});
    json!({"op": "ack", "guard": guard, "id": notice.id, "delivery": notice.delivery})
}

/// The ask to say `words`, all there is, asked by nobody's line: by what is due.
pub fn request(begins: &str, words: String, now_us: u64) -> ActRequest {
    let id = format!("{begins}{now_us}");
    let mut request = crate::alone_request(&id, words, now_us);
    if let Some(piece) = &mut request.piece {
        piece.talk.clone_from(&id);
    }
    request.from = ActFrom::Talk;
    request.asked_by = Some(id.clone());
    request.action.what = "tell what is due".to_owned();
    request.action.answers = None;
    let tells = json!([begins.trim_end_matches('-')]);
    (request.action.args).insert(ActRequest::TELLS.to_owned(), tells);
    // They set it to sound at its time: on a lamp they put to sleep too.
    (request.action.args).insert(ActRequest::RINGS.to_owned(), json!(true));
    request.id = id;
    request
}

#[cfg(test)]
mod tests {
    use super::*;

    fn due(delivery: u64, revision: u64, words: Value) -> ScheduleDue {
        let mut oldest = json!({"id": 7, "delivery": delivery, "due_unix_ms": 1, "late": false});
        if !words.is_null() {
            oldest["words"] = words;
        }
        serde_json::from_value(json!({
            "stamp": {"clock_id": "boot", "at_us": 1, "sequence": 1},
            "store_id": "0123456789abcdef0123456789abcdef", "revision": revision, "enabled": true,
            "ready": true, "pending": 1, "waiting_for_clock": 0, "oldest": oldest,
        }))
        .unwrap()
    }

    fn end(ask: &str, outcome: &str, more: Value) -> RobotOutcome {
        let mut end = json!({"ask": ask, "who": "voice", "what": "talk", "outcome": outcome, "at_us": 1,
            "took_ms": 1});
        end.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        serde_json::from_value(end).unwrap()
    }

    const BEGINS: &str = "due-01234567-7-1-";

    #[test]
    fn it_is_told_once_and_then_acknowledged() {
        let mut rung = Rung::default();
        let rice = json!({"kind": "timer", "text": "rice"});
        rung.read(due(1, 4, rice.clone()));
        let says = Some(Do::Say(BEGINS.into(), "Your timer is done. rice".into()));
        assert_eq!(rung.due(&[], None), says);
        assert_eq!(
            rung.due(&[], None),
            None,
            "once for each word of the schedule"
        );
        // It is being said, by this program's ask or by one of the mind that went.
        let ask = format!("{BEGINS}55");
        rung.read(due(1, 4, rice.clone()));
        assert_eq!(rung.due(std::slice::from_ref(&ask), None), None);
        // No sound of it came: it is still owed.
        rung.ended(&end(&ask, "dropped", json!({"why": "no_words"})));
        rung.read(due(1, 4, rice.clone()));
        assert_eq!(rung.due(&[], None), says);
        rung.ended(&end("due-01234567-7-12-5", "did", json!({"heard": 3})));
        rung.read(due(1, 4, rice.clone()));
        assert_eq!(rung.due(&[], None), says, "another one's end");
        rung.ended(&end(&ask, "did", json!({"heard": 24})));
        // The schedule changed meanwhile: it is told with the revision it has now.
        rung.read(due(1, 5, rice.clone()));
        let Some(Do::Told(by, body)) = rung.due(&[], None) else {
            panic!("told")
        };
        assert_eq!(by, ask);
        assert_eq!(
            body,
            json!({"op": "ack", "id": 7, "delivery": 1, "guard": {
                "store_id": "0123456789abcdef0123456789abcdef", "revision": 5, "request_id": ask}})
        );
        // The next one of the same series is a new one.
        rung.read(due(2, 6, json!({"kind": "reminder", "text": "tea"})));
        assert_eq!(
            rung.due(&[], None),
            Some(Do::Say(
                "due-01234567-7-2-".into(),
                "You have a reminder. tea".into()
            ))
        );
    }

    /// Rebrand on #13006: it rang during a call, its words were to wait, and the mind went.
    #[test]
    fn what_rang_during_a_call_isnt_said_and_a_fresh_one_is() {
        let mut rung = Rung::default();
        let reminder = json!({"kind": "reminder", "text": "Check the calendar"});
        rung.read(due(1, 4, reminder.clone()));
        // The mind's own ring, without words.
        rung.ended(&end(&format!("{BEGINS}55"), "did", json!({"heard": 0})));
        let mut held = due(1, 5, reminder.clone());
        held.oldest.as_mut().unwrap().rang = true;
        rung.read(held.clone());
        assert_eq!(rung.due(&[], Some(true)), None);
        rung.read(held.clone());
        assert_eq!(rung.due(&[], Some(true)), None, "nor later");
        // The next alert goes before it, and is told.
        rung.read(due(2, 6, json!({"kind": "timer", "text": "rice"})));
        assert!(matches!(rung.due(&[], Some(true)), Some(Do::Say(..))));
        // Said whole already, it is let go.
        rung.read(held.clone());
        rung.ended(&end(&format!("{BEGINS}77"), "did", json!({"heard": 40})));
        rung.read(held);
        assert!(matches!(rung.due(&[], Some(true)), Some(Do::Told(..))));
    }

    #[test]
    fn a_stop_ends_it_and_what_the_voice_cannot_make_waits_for_it() {
        let mut rung = Rung::default();
        let rice = json!({"kind": "timer", "text": "rice"});
        let ask = format!("{BEGINS}55");
        rung.read(due(1, 4, rice.clone()));
        rung.ended(&end(&ask, "failed", json!({"heard": 19})));
        assert_eq!(
            rung.due(&[], Some(false)),
            None,
            "it isn't begun over and over"
        );
        rung.read(due(1, 4, rice.clone()));
        assert!(matches!(rung.due(&[], Some(true)), Some(Do::Say(..))));
        rung.ended(&end(
            &ask,
            "cut",
            json!({"heard": 2, "why": RobotOutcome::SPOKEN_STOP}),
        ));
        rung.read(due(1, 4, rice));
        assert!(matches!(rung.due(&[], None), Some(Do::Told(..))));
        // What only a mind can do waits for one.
        rung.read(due(2, 4, Value::Null));
        assert!(rung.waits());
        assert_eq!(rung.due(&[], None), None);
    }
}
