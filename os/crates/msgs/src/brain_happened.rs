//! `world/state`'s `happened` (#12831): what happened around the lamp and what it did itself, in
//! order, each once, with the words. `pai-world` puts it together from what the senses and the
//! actors say, and judges none of it.
use crate::brain_v3::{check_code, check_id};
use crate::{
    Actor, Called, Change, Effect, HeardSound, HearingLine, Invalid, LineBy, OpenedBy, OwnLine,
    PersonSlot, RobotOutcome, Undone, Went, WorldEventKind, invalid,
};
use serde::{Deserialize, Serialize};

/// How long the minds refer back to the lamp's own words and deeds, including
/// an announcement that the person can still ask Schedule to repeat.
pub const OWN_KEEPS: std::time::Duration = std::time::Duration::from_secs(600);

/// The kept list, oldest first. It holds what people said, so it stays on the lamp
/// ([`crate::FIELDS_STAY_ON_THE_LAMP`]) and no skill is given it ([`crate::WorldView::for_skills`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldHappened {
    /// What face said each line that gave the lamp unnamed work. The
    /// number belongs only to this world. The words are not kept here.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub task_faces: std::collections::BTreeMap<String, u64>,
    /// The newest picture the eyes looked at. The picture itself comes from `camera/glimpse`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<WorldPicture>,
    /// The last number given, its entry still here or not. Lower than one a reader has taken, the
    /// lamp started again and so did the count.
    pub n: u64,
    pub entries: Vec<Happened>,
    /// Which forget of memory's this knows of (contract 0.238), by when memory told it: the header
    /// time of its `memory/forgot` or `memory/forgot_one`, the newest `pai-world` was told of. A
    /// `pai-world` begun after it says when it began. Nothing said by then is in the list, or in
    /// `signals.line`. A program that keeps what was made of this keeps the time beside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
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
    /// What it is about: a line for `heard` and `judged`, an ask for `said` and `outcome`, else as
    /// on `world/events`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#ref: Option<String>,
    /// Whose face it is about: of a line heard, and of what is told of one in view. It is written as
    /// it is told and stays so, since `ref` may be the first id of somebody who has another by now
    /// (contract 0.284).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<HappenedFace>,
    /// Given exactly with `heard`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<HappenedLine>,
    /// Given exactly with `judged`: `pai-mind`'s last word on a line told before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judged: Option<Called>,
    /// Beside heard.called or its later judged entry, from the same verdict (0.425).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_to: Option<crate::SaidTo>,
    /// Given exactly with `said`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<HappenedSaid>,
    /// Given exactly with `outcome`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub went: Option<HappenedAct>,
    /// What a sound was like, surest first: always with `sound`, and with `sudden_sound` when the sound model had a name
    /// for it (contract 0.370).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sounded_like: Vec<SoundGuess>,
    /// Of `sound`: it goes on. Another entry takes the place of this one once it is over, with when it was heard last.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub goes_on: bool,
}

/// What a sound was like, by the sound model's own name for it ("Dog", "Alarm clock"; contract 0.370). A guess: how sure
/// the model is stands beside it wherever it is told.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundGuess {
    pub name: String,
    pub sure_percent: u8,
}

impl SoundGuess {
    /// The most told of one sound: the right name is often the second or third.
    pub const MOST: usize = 3;

    pub(crate) fn check(guesses: &[Self], kind: WorldEventKind) -> Result<(), Invalid> {
        let sound = matches!(kind, WorldEventKind::Sound | WorldEventKind::SuddenSound);
        let named =
            |guess: &Self| !guess.name.is_empty() && (1..=100).contains(&guess.sure_percent);
        if guesses.len() > Self::MOST
            || !(guesses.is_empty() || sound)
            || (guesses.is_empty() && kind == WorldEventKind::Sound)
            || !guesses.iter().all(named)
            || !guesses.is_sorted_by(|a, b| a.sure_percent >= b.sure_percent)
        {
            return invalid(format!(
                "sounded_like: of a sound, at most {} names, surest first",
                Self::MOST
            ));
        }
        Ok(())
    }

    /// How a model is told: " that sounded like Dog (84% sure) or Bark (61% sure)"; nothing for a sound with no name.
    pub fn in_words(guesses: &[Self]) -> String {
        let each: Vec<String> = (guesses.iter())
            .map(|guess| format!("{} ({}% sure)", guess.name, guess.sure_percent))
            .collect();
        if each.is_empty() {
            return String::new();
        }
        format!(" that sounded like {}", each.join(" or "))
    }
}

/// The very face something is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HappenedFace {
    /// Its number ([`crate::WorldFace::n`]), never given to another.
    pub n: u64,
    /// With `known`: how long they had been out of view before, in seconds, when they were here
    /// before since `pai-world` began (`people[].away_s`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away_s: Option<u32>,
}

/// A line heard, as `hearing/line` said it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HappenedLine {
    /// Absent when none came: a sound with none in it, or, with `words_unknown`, speech to text
    /// that failed.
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
    /// The eyes looked all through it, and nobody in view said it: none was there, or nobody's lips fit it
    /// (contract 0.373). Absent, `face` did, or it can't be told.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unseen: bool,
    /// Someone was turned to the lamp as it was said.
    pub faced: bool,
    /// Whether it was for the lamp, when `pai-mind` had settled it by then. Absent, it comes later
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
    /// What was said is not known (contract 0.165).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub words_unknown: bool,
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
    /// How it was cut, as its ask's end said it (contract 0.234); the entry's `at_us` is then when.
    /// Absent when the voice told no such end, or later: that is then an `outcome` of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<HappenedCut>,
    pub by: LineBy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<OwnLine>,
    /// It answers a line with `care`, or is the voice's own care line.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub care: bool,
    /// Why no record may have `text`, as its decision said (contract 0.235): whoever keeps this
    /// list anywhere leaves the words out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withheld: Option<crate::memory_record::Withheld>,
}

/// How the lamp's words were cut.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HappenedCut {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Who cut it: `person` for a sound the voice took as somebody's, or a part's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_ask: Option<String>,
    /// How many of its characters were played, to the last word before the cut, spaces left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<u32>,
}

impl From<&RobotOutcome> for HappenedCut {
    fn from(outcome: &RobotOutcome) -> Self {
        Self {
            why: outcome.why.clone(),
            by: outcome.by.clone(),
            by_ask: outcome.by_ask.clone(),
            heard: outcome.heard,
        }
    }
}

/// What an act came to, as `act/progress` said it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HappenedAct {
    pub who: Actor,
    pub what: String,
    pub outcome: Went,
    /// What it changed (0.420).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<Effect>,
    /// Each thing it was about, before and after (0.420).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<Change>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_ask: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    /// The line, touch or app's ask in which a person asked for it, as `act/turns` says, or its request where it is
    /// work (contract 0.429). Absent: nobody is known to have. What it answers alone, as a nod in a reply does, is
    /// `cause`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<String>,
    /// Of a talk: how many of its characters were played, spaces left out (contract 0.234).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub undone: Vec<Undone>,
}

impl HappenedAct {
    /// A whole talk or one of the lines spoken by the voice. Speaker
    /// settings have the same actor but are deeds in their own right.
    pub fn is_speech(&self) -> bool {
        self.who == Actor::Voice
            && (matches!(self.what.as_str(), "talk" | RobotOutcome::SAY)
                || self.what.starts_with("say."))
    }
}

impl From<&RobotOutcome> for HappenedAct {
    fn from(outcome: &RobotOutcome) -> Self {
        Self {
            who: outcome.who,
            what: outcome.what.clone(),
            outcome: outcome.outcome,
            effect: outcome.effect,
            changes: outcome.changes.clone(),
            why: outcome.why.clone(),
            by: outcome.by.clone(),
            by_ask: outcome.by_ask.clone(),
            cause: outcome.cause.clone(),
            // Work's request names a line only where a person asked for it there (`TasksRequest::cause`).
            asked_by: outcome
                .cause
                .clone()
                .filter(|_| outcome.who == Actor::Tasks),
            heard: outcome.heard,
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
        heard.map_or(0, String::len) + self.said.as_ref().map_or(0, |said| said.text.len())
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
        ] {
            if given != (self.kind == kind) {
                return invalid(format!("{kind:?} and what it carries go together"));
            }
        }
        SoundGuess::check(&self.sounded_like, self.kind)?;
        if self.goes_on && self.kind != K::Sound {
            return invalid("only a sound goes on".into());
        }
        match &self.r#ref {
            Some(reference) => check_id("ref", reference)?,
            None if matches!(self.kind, K::Heard | K::Judged | K::Outcome) => {
                return invalid("it names its line or its ask".into());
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
            if line.unseen && line.face.is_some() {
                return invalid("heard.unseen is a line's that no face in view said".into());
            }
            if line.words.as_ref().is_some_and(|words| {
                words.trim().is_empty() || words.len() > HearingLine::WORDS_MOST
            }) {
                return invalid("words: some, and no more than a line's".into());
            }
        }
        if self.said_to.is_some()
            && self
                .judged
                .or_else(|| self.heard.as_ref()?.called)
                .is_none_or(|called| called.open)
        {
            return invalid("said_to needs the judgment that the line was not for the lamp".into());
        }
        if let Some(called) = &self.judged {
            called.check()?;
        }
        if let Some(said) = &self.said {
            if said.ended.is_some() && !said.cut {
                return invalid("ended says how it was cut".into());
            }
            if said.text.trim().is_empty() && said.own != Some(OwnLine::Care) {
                return invalid("only the care line has no text".into());
            }
            if let Some(line) = &said.answers {
                check_id("said.answers", line)?;
            }
        }
        if let Some(went) = &self.went {
            went.undone.iter().try_for_each(Undone::check)?;
        }
        Ok(())
    }
}
