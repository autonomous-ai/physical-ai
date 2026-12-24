//! `world/state`'s `happened` (#12831): what happened around the lamp and what it did itself, in
//! order, each once, with the words. `pai-world` puts it together from what the senses and the
//! actors say, and judges none of it.
use crate::brain_v3::{check_code, check_id};
use crate::{
    Actor, Called, HeardSound, HearingLine, Invalid, LampsHeard, LampsInvited, LampsPlan,
    LampsSent, LineBy, OpenedBy, OwnLine, PersonSlot, RobotOutcome, Undone, Went, WorldEventKind,
    invalid,
};
use serde::{Deserialize, Serialize};

/// The kept list, oldest first. It holds what people said, so it stays on the lamp
/// ([`crate::FIELDS_STAY_ON_THE_LAMP`]) and no skill is given it ([`crate::WorldView::for_skills`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldHappened {
    /// The newest picture the eyes looked at. The picture itself comes from `camera/glimpse`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<WorldPicture>,
    /// The last number given, its entry still here or not. Lower than one a reader has taken, the
    /// lamp started again and so did the count.
    pub n: u64,
    pub entries: Vec<Happened>,
}

/// A picture by its time, never its bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldPicture {
    /// When it was taken, on the clock of `camera/glimpse`'s `at_us`.
    pub at_us: u64,
}

/// One thing that happened.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Happened {
    /// Its number. It only grows, also when `pai-world` starts again: a reader that keeps the last
    /// one it took is told nothing twice.
    pub n: u64,
    /// Never [`WorldEventKind::is_speech_edge`].
    pub kind: WorldEventKind,
    pub at_us: u64,
    /// When it began to be so, never after `at_us`: a line's first word; for an act, when it was
    /// asked for, which for words is before their first sound.
    pub since_us: u64,
    /// What it is about: a line for `heard` and `judged`, an ask for `said`, `outcome` and
    /// `lamps_sent`, a message for `lamp_said`, a code for `lamp_invited` and `lamps_plan`, else as
    /// on `world/events`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#ref: Option<String>,
    /// Given exactly with `heard`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<HappenedLine>,
    /// Given exactly with `judged`: `pai-call`'s last word on a line told before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judged: Option<Called>,
    /// Given exactly with `said`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<HappenedSaid>,
    /// Given exactly with `outcome`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub went: Option<HappenedAct>,
    /// Given exactly with `lamp_said` (contract 0.182, reserved), and so the three after it with
    /// `lamp_invited`, `lamps_plan` and `lamps_sent`: each as its topic said it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lamp: Option<LampsHeard>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invited: Option<LampsInvited>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<LampsPlan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent: Option<LampsSent>,
}

/// A line heard, as `hearing/line` said it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HappenedLine {
    /// Absent when none came: a sound with none in it, or speech to text that failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub who: Option<PersonSlot>,
    /// Whose face said it, by the eyes' own id (contract 0.137).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<String>,
    /// Who said it, by memory's id (contract 0.159), when the eyes knew whose that face is as the
    /// line was told. Absent, nobody knows who said it: a visitor, a voice from out of view, a
    /// doubt. Never a name, and never a guess from who is in view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    /// Someone was turned to the lamp as it was said.
    pub faced: bool,
    /// Whether it was for the lamp, when `pai-call` had settled it by then. Absent, it comes later
    /// as `judged`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub called: Option<Called>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<OpenedBy>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<HeardSound>,
    /// Its words say a person might harm themselves (contract 0.121): no reader keeps them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub care: bool,
}

/// What the lamp said, as `voice/line` said it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HappenedSaid {
    /// Empty only for the voice's own care line, whose words are never told.
    pub text: String,
    /// The line it answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<String>,
    /// It was cut short: `text` is what was written, not all of it said.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut: bool,
    pub by: LineBy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<OwnLine>,
    /// It answers a line with `care`, or is the voice's own care line.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub care: bool,
}

/// What an act came to, as `robot/outcome` said it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HappenedAct {
    pub who: Actor,
    pub what: String,
    pub outcome: Went,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_ask: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub undone: Vec<Undone>,
}

impl From<&RobotOutcome> for HappenedAct {
    fn from(outcome: &RobotOutcome) -> Self {
        Self {
            who: outcome.who,
            what: outcome.what.clone(),
            outcome: outcome.outcome,
            why: outcome.why.clone(),
            by: outcome.by.clone(),
            by_ask: outcome.by_ask.clone(),
            cause: outcome.cause.clone(),
            undone: outcome.undone.clone(),
        }
    }
}

impl WorldHappened {
    /// The most entries kept: a reader that starts again catches up from them.
    pub const ENTRIES_MOST: usize = 64;
    /// The most bytes of words kept, the newest entry's always.
    pub const WORDS_MOST: usize = 32 * 1024;

    pub fn check(&self) -> Result<(), Invalid> {
        if self.entries.len() > Self::ENTRIES_MOST {
            return invalid(format!("at most {} entries", Self::ENTRIES_MOST));
        }
        if self.entries.windows(2).any(|two| two[0].n >= two[1].n) {
            return invalid("the numbers don't grow".into());
        }
        if self.entries.last().is_some_and(|last| last.n > self.n) {
            return invalid("n is the last number given".into());
        }
        self.entries.iter().try_for_each(Happened::check)
    }
}

impl Happened {
    /// The bytes of words in it.
    pub fn words(&self) -> usize {
        let heard = self.heard.as_ref().and_then(|line| line.words.as_ref());
        heard.map_or(0, String::len)
            + self.said.as_ref().map_or(0, |said| said.text.len())
            + self.lamp.as_ref().map_or(0, |lamp| lamp.text.len())
    }

    pub fn check(&self) -> Result<(), Invalid> {
        use WorldEventKind as K;
        if self.n == 0 || self.at_us == 0 {
            return invalid("n or at_us is 0".into());
        }
        if self.since_us > self.at_us {
            return invalid("since_us is after at_us".into());
        }
        if self.kind.is_speech_edge() {
            return invalid(format!("{:?} is how a line was spoken", self.kind));
        }
        for (kind, given) in [
            (K::Heard, self.heard.is_some()),
            (K::Judged, self.judged.is_some()),
            (K::Said, self.said.is_some()),
            (K::Outcome, self.went.is_some()),
            (K::LampSaid, self.lamp.is_some()),
            (K::LampInvited, self.invited.is_some()),
            (K::LampsPlan, self.plan.is_some()),
            (K::LampsSent, self.sent.is_some()),
        ] {
            if given != (self.kind == kind) {
                return invalid(format!("{kind:?} and what it carries go together"));
            }
        }
        match &self.r#ref {
            Some(reference) => {
                check_id("ref", reference)?;
                let its = [
                    self.lamp.as_ref().map(|lamp| &lamp.id),
                    self.invited.as_ref().map(|invited| &invited.code),
                    self.plan.as_ref().map(|plan| &plan.code),
                    self.sent.as_ref().map(|sent| &sent.id),
                ];
                if its.into_iter().flatten().any(|id| id != reference) {
                    return invalid("ref is what it carries".into());
                }
            }
            None if matches!(
                self.kind,
                K::Heard
                    | K::Judged
                    | K::Outcome
                    | K::LampSaid
                    | K::LampInvited
                    | K::LampsPlan
                    | K::LampsSent
            ) =>
            {
                return invalid("it names its line, its ask or its code".into());
            }
            None => {}
        }
        if let Some(line) = &self.heard {
            if let Some(called) = &line.called {
                called.check()?;
            }
            if let Some(face) = &line.face {
                check_code("heard.face", face)?;
            }
            if line
                .person
                .as_ref()
                .is_some_and(|person| line.face.is_none() || !crate::known::is_person_id(person))
            {
                return invalid("heard.person is memory's id for the face that said it".into());
            }
            if line.words.as_ref().is_some_and(|words| {
                words.trim().is_empty() || words.len() > HearingLine::WORDS_MOST
            }) {
                return invalid("words: some, and no more than a line's".into());
            }
        }
        if let Some(called) = &self.judged {
            called.check()?;
        }
        if let Some(said) = &self.said {
            if said.text.trim().is_empty() && said.own != Some(OwnLine::Care) {
                return invalid("only the care line has no text".into());
            }
            if let Some(line) = &said.answers {
                check_id("said.answers", line)?;
            }
        }
        if let Some(lamp) = &self.lamp {
            lamp.check()?;
        }
        if let Some(invited) = &self.invited {
            invited.check()?;
        }
        if let Some(plan) = &self.plan {
            plan.check()?;
        }
        if let Some(sent) = &self.sent {
            sent.check()?;
        }
        if let Some(went) = &self.went {
            went.undone.iter().try_for_each(Undone::check)?;
        }
        Ok(())
    }
}
