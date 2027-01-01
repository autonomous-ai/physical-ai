//! An entry of `world/state`'s `happened`, as its source said it (contract 0.592).
//!
//! The list is the one place that says what happened. A program that used to take a line from `hearing/line`, the lamp's words from `voice/line`, a judgment from
//! `call/verdict` or an act's end from `act/progress` takes the entry, and these give it the same message back: whatever it made of that message it makes of this one,
//! to the letter. What a list can't have is said at each.
use crate::{CallVerdict, Happened, LineSource, RobotOutcome, SaidLine, Went};
use serde::{Deserialize, Serialize};

/// What the talk made of a line (`mind/decision`). It stands with the line, so it takes no place of its own; whoever has told that line looks at it there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineBecame {
    /// Whoever said it got words or acts. Else nothing came of it.
    pub answered: bool,
    /// The model answered, and not a line of the lamp's own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_model: bool,
    /// All the lines that were answered together, this one too. Empty for one alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub together: Vec<String>,
}

impl Happened {
    /// What the lamp said, as `voice/line` said it. Of an announcement that was cut before anybody took it, `text` is what was heard.
    pub fn as_said(&self) -> Option<SaidLine> {
        let said = self.said.as_ref()?;
        // The voice says of a reply alone that it was cut, as it ends. Of the others the end says so, on its own.
        let cut = said.cut
            && (said.ended.is_none() || said.source.is_none_or(|by| by == LineSource::Reply));
        Some(SaidLine {
            withheld: said.withheld,
            private_read: said.withheld == Some(crate::memory_record::Withheld::PrivateRead),
            text: said.text.clone(),
            by: said.by,
            source: said.source.unwrap_or(LineSource::Reply),
            app: said.app.clone(),
            request: None,
            cut,
            scope: None,
            ask: self.r#ref.clone(),
            own: said.own,
            answers: said.answers.clone(),
        })
    }

    /// The judgment of a line, as `call/verdict` said it: of an entry of its own, or in the line's. Not in it: how sure the ear was of the name, what the lamp was at, and
    /// whether it is the line's second one.
    pub fn as_verdict(&self) -> Option<CallVerdict> {
        let called = (self.judged).or_else(|| self.heard.as_ref()?.called)?;
        let call = self.call.unwrap_or_default();
        Some(CallVerdict {
            said_to: self.said_to,
            name_confirmed: call.name_confirmed,
            seems_for_it: false,
            name_read: false,
            line: self.r#ref.clone()?,
            called,
            score: None,
            waited_ms: 0,
            at_us: self.at_us,
            kind: call.kind,
            settled: true,
            over: Vec::new(),
            stop_sound: false,
            ended_us: call.ended_us,
            again: None,
            care: self.heard.as_ref().is_some_and(|heard| heard.care),
        })
    }

    /// What an act came to, as its end said it.
    pub fn as_outcome(&self) -> Option<RobotOutcome> {
        let went = self.went.as_ref()?;
        Some(RobotOutcome {
            ask: self.r#ref.clone()?,
            cause: went.cause.clone(),
            who: went.who,
            what: went.what.clone(),
            outcome: went.outcome,
            effect: went.effect,
            changes: went.changes.clone(),
            why: went.why.clone(),
            by: went.by.clone(),
            by_ask: went.by_ask.clone(),
            from: went.from,
            at_us: self.at_us,
            took_ms: self.at_us.saturating_sub(self.since_us) / 1_000,
            undone: went.undone.clone(),
            heard: went.heard,
        })
    }

    /// The end of the lamp's own words, which the list tells with them: how they were cut. That words were said whole says `self.last`.
    pub fn as_end_of_words(&self) -> Option<RobotOutcome> {
        let cut = self.said.as_ref()?.ended.as_ref()?;
        Some(RobotOutcome {
            ask: self.r#ref.clone()?,
            cause: None,
            who: crate::Actor::Voice,
            what: RobotOutcome::SAY.to_owned(),
            outcome: Went::Cut,
            effect: None,
            changes: Vec::new(),
            why: cut.why.clone(),
            by: cut.by.clone(),
            by_ask: cut.by_ask.clone(),
            from: None,
            at_us: self.at_us,
            took_ms: 0,
            undone: Vec::new(),
            heard: cut.heard,
        })
    }
}
