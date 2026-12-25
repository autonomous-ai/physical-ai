//! Brain v3's asks (`docs/brain-v3-contract.md`, "Services"): `mind/hear`,
//! `mind/words`, `mind/moment`, `skills/run` and `body/move`, each a bus service
//! (`docs/bus-services.md`) with the type stem [`MindHearRequest::STEM`]
//! and so on: a `<stem>Request` on `<name>/request` and a `<stem>Reply` on
//! `<name>/reply`, both version 1 events, as `pai_bus::service` declares
//! them. Nothing serves or calls them yet.
//!
//! Every ask to an actor (`skills/run`, `body/move`) carries an id, its
//! cause and today's [`Claim`] (`arbitration.rs`, contract 0.1): its
//! priority, lowest first `idle`, `skill`, `conversation`, `safety`,
//! `person`, its source and until when on which clock. The actor that takes
//! it ends it with exactly one `robot/outcome` whose `ask` is that id.
use crate::brain_v3::{
    Called, Fact, Opening, PersonSlot, check_code, check_face, check_facts, check_id, check_name,
    check_skill, is_code,
};
use crate::{Claim, Invalid, invalid};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

fn check_ask(
    id: &str,
    cause: Option<&str>,
    claim: &Claim,
    renews: Option<&str>,
) -> Result<(), Invalid> {
    check_id("id", id)?;
    if let Some(cause) = cause {
        check_id("cause", cause)?;
    }
    if let Some(renewed) = renews {
        check_id("renews", renewed)?;
        if renewed == id {
            return invalid("a renewal has a fresh id of its own".into());
        }
    }
    claim.check()
}

/// Taken, or refused with a short code: an answer is one exactly when it
/// is not taken.
fn check_answer(accepted: bool, why: Option<&str>) -> Result<(), Invalid> {
    match why {
        Some(_) if accepted => invalid("an accepted ask says no why".into()),
        Some(why) => check_code("why", why),
        None if accepted => Ok(()),
        None => invalid("a refusal says why".into()),
    }
}

/// The declaration of a service's request or reply topic: a version 1
/// event of that type, as `pai_bus::service` makes it.
fn service_declaration(type_name: &str) -> Declaration {
    Declaration::new(type_name, 1, Kind::Event)
}

/// A person's line, handed to the mind (`mind/hear`, asked by `pai-voice`,
/// served by `pai-mind`). The only ask with a person's words: a private
/// service (`Server::bind_private`, `Client::new_private`), so no observer
/// sees a request. Accepted or busy within 100 ms; the caller then takes the
/// answer's words as they are written, by [`MindWordsRequest`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindHearRequest {
    /// The line's id, as `hearing/line` carries it.
    pub line: String,
    /// What the person said. Empty only with `cut`: a sound cut that answer and no words came of
    /// it, and the mind says what is said now, if anything (contract 0.110).
    pub words: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub who: Option<PersonSlot>,
    /// The eyes' own id of the face `who` is, as `hearing/line`'s `face` (contract 0.140).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<String>,
    pub called: Called,
    pub start_us: u64,
    /// The mind's answer that was cut last, and how much of it was heard, so
    /// the mind can go on with it. Absent when none was, or from a voice
    /// before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut: Option<CutHeard>,
    /// The lines called before this one and never asked, as this one began over them, oldest
    /// first: each a line of its own (contract 0.117).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<EarlierLine>,
    /// The voice makes this a care turn: this line or one in `earlier` says a person might harm
    /// themselves, or asks who to call after one. The mind journals neither its words nor its
    /// answer (contract 0.121).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub care: bool,
    /// What `pai-call` settled of the line beside its call (contract 0.122): for the mind, which
    /// judges by the words whether it was a stop. Absent when nobody settled it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<LineWas>,
    /// Its words are those speech to text had while the line was being said, as
    /// `hearing/line`'s `sound.early` has it (contract 0.133).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub early: bool,
}

/// What a line was said over, and when it ended ([`MindHearRequest::was`]), as its settled
/// `call/verdict` says.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineWas {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub over: Vec<crate::OverWhat>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stop_sound: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_us: Option<u64>,
}

impl From<&crate::CallVerdict> for LineWas {
    fn from(settled: &crate::CallVerdict) -> Self {
        Self {
            over: settled.over.clone(),
            stop_sound: settled.stop_sound,
            ended_us: settled.ended_us,
        }
    }
}

/// A line asked beside a newer one ([`MindHearRequest::earlier`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EarlierLine {
    pub line: String,
    pub words: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub who: Option<PersonSlot>,
    /// As [`MindHearRequest::face`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<String>,
    pub called: Called,
    pub start_us: u64,
    /// As [`MindHearRequest::early`].
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub early: bool,
}

impl EarlierLine {
    fn check(&self) -> Result<(), Invalid> {
        check_id("earlier.line", &self.line)?;
        if self.words.trim().is_empty() || self.words.len() > MindHearRequest::WORDS_MOST {
            return invalid(format!(
                "earlier.words: 1 to {} bytes",
                MindHearRequest::WORDS_MOST
            ));
        }
        self.called.check()?;
        check_face(self.face.as_deref(), self.who)?;
        if self.start_us == 0 {
            return invalid("earlier.start_us is 0".into());
        }
        Ok(())
    }
}

/// How much of a cut answer was heard ([`MindHearRequest::cut`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CutHeard {
    /// The line it answered.
    pub line: String,
    /// How many of its characters were played, to the last word before the cut, spaces left out.
    pub heard: u32,
    /// None of it was played at all, as the line came first (0.131). `heard` 0 without it is an
    /// answer cut in its first words.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unheard: bool,
}

impl MindHearRequest {
    pub const TYPE: &str = "pai_msgs/MindHearRequest";
    pub const VERSION: u32 = 1;
    pub const SERVICE: &str = "mind/hear";
    pub const STEM: &str = "pai_msgs/MindHear";
    pub const TOPIC: &str = "mind/hear/request";
    /// It carries a person's words.
    pub const PRIVATE: bool = true;
    /// Accepted or busy within this.
    pub const ANSWER_MS: u32 = 100;
    /// The most bytes of words.
    pub const WORDS_MOST: usize = 4_000;

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("line", &self.line)?;
        if (self.words.trim().is_empty() && self.cut.is_none())
            || self.words.len() > Self::WORDS_MOST
        {
            return invalid(format!("words: 1 to {} bytes", Self::WORDS_MOST));
        }
        self.called.check()?;
        check_face(self.face.as_deref(), self.who)?;
        if self.start_us == 0 {
            return invalid("start_us is 0".into());
        }
        if let Some(cut) = &self.cut {
            check_id("cut.line", &cut.line)?;
        }
        for earlier in &self.earlier {
            earlier.check()?;
            if earlier.line == self.line {
                return invalid("an earlier line is not this one".into());
            }
        }
        Ok(())
    }
}

/// The mind's answer to a line: taken, or `busy`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindHearReply {
    pub accepted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl MindHearReply {
    pub const TYPE: &str = "pai_msgs/MindHearReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "mind/hear/reply";
    pub const BUSY: &str = "busy";

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_answer(self.accepted, self.why.as_deref())
    }
}

/// How the mind's answer to a line ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerEnd {
    /// All of it went out; with no words, the mind chose to say nothing.
    Whole,
    /// A newer line, or the caller, stopped it.
    Cut,
    /// The model failed or its words broke off.
    Failed,
}

/// The words of the mind's answer to a line it took (`mind/words`, asked by
/// `pai-voice`, served by `pai-mind`): those after the first `from` pieces.
/// Asked again after each reply until one says how the answer ended, so the
/// words come back as they are written and no topic ever carries them: a
/// private service, as `mind/hear` is.
///
/// The mind replies at once when it has more words or the answer has ended,
/// else within [`Self::HOLD_MS`] with none. `stop` ends the answer (the lamp
/// was talked over, told to stop, or touched). A caller that asks nothing for
/// [`Self::GONE_MS`], from the line's taking on, has stopped it too. A line
/// the mind is not answering is refused with [`Self::UNKNOWN`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindWordsRequest {
    /// The line's id, as its `mind/hear` had it.
    pub line: String,
    /// How many pieces the caller has: an ask made again gives the same ones.
    pub from: u32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stop: bool,
}

impl MindWordsRequest {
    pub const TYPE: &str = "pai_msgs/MindWordsRequest";
    pub const VERSION: u32 = 1;
    pub const SERVICE: &str = "mind/words";
    pub const STEM: &str = "pai_msgs/MindWords";
    pub const TOPIC: &str = "mind/words/request";
    /// Its answer is the lamp's words to a person.
    pub const PRIVATE: bool = true;
    /// The longest an ask is held for words not written yet.
    pub const HOLD_MS: u32 = 500;
    /// A caller silent this long, from the line's taking on, is gone.
    pub const GONE_MS: u32 = 3_000;
    /// The refusal for a line the mind is not answering.
    pub const UNKNOWN: &str = "unknown_line";

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("line", &self.line)
    }
}

/// The next words, in order, each piece as the model wrote it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindWordsReply {
    pub words: Vec<String>,
    /// The phrases something goes with, apart from the words: never in them,
    /// so the voice can't say one. The voice tells when each plays
    /// (`voice/phrase`, under the line's id).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<crate::WordMark>,
    /// Given with the last of the words, and not before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<AnswerEnd>,
    /// Why it `failed`, when the caller can say something of it
    /// ([`MindWordsReply::USAGE_LIMIT`]); absent for any other failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// When the model answers again, in seconds since 1970 UTC, if its
    /// service said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_at: Option<i64>,
}

impl MindWordsReply {
    /// The model's service has given all it gives until `back_at`.
    pub const USAGE_LIMIT: &str = "usage_limit";
    pub const TYPE: &str = "pai_msgs/MindWordsReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "mind/words/reply";

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }
}

/// One piece of a talk, as the words are written: what a `voice/say` carries beside its line's own
/// fields, and what `pai-voice` hands on inside itself. The first piece's ask is the whole talk's: its
/// `robot/outcome` is the talk's one, and to cancel it stops the talk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TalkPiece {
    /// The talk's id, the same on each of its pieces.
    pub talk: String,
    /// 1 for the first, then one more for each. One sent again is said once.
    pub n: u32,
    /// The words written since the piece before, spaces and all: seldom a whole sentence, and none at
    /// all in a piece that only ends the talk.
    #[serde(default)]
    pub text: String,
    /// The phrases something goes with, `at` counted over the whole talk's words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<crate::WordMark>,
    /// Given with the last of the words, and not before. Never [`AnswerEnd::Cut`]: who asks no more
    /// for a talk cancels its ask.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<AnswerEnd>,
    /// As [`MindWordsReply::why`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// As [`MindWordsReply::back_at`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_at: Option<i64>,
}

impl TalkPiece {
    /// The most bytes one piece's words have, as any `voice/say`'s.
    pub const MOST_BYTES: usize = 900;

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("talk", &self.talk)?;
        if self.n == 0 {
            return invalid("a talk's pieces count from 1".into());
        }
        if self.text.len() > Self::MOST_BYTES {
            return invalid(format!("over {} bytes of words", Self::MOST_BYTES));
        }
        if self.ended == Some(AnswerEnd::Cut) {
            return invalid("a talk is stopped by cancelling its ask".into());
        }
        if self.ended != Some(AnswerEnd::Failed) && (self.why.is_some() || self.back_at.is_some()) {
            return invalid("only a talk that failed says why".into());
        }
        if self.text.is_empty() && self.marks.is_empty() && self.ended.is_none() {
            return invalid("a piece with nothing in it".into());
        }
        if let Some(why) = &self.why {
            check_code("why", why)?;
        }
        self.marks.iter().try_for_each(crate::WordMark::check)
    }
}

/// Everything waiting, at an opening (`mind/moment`, asked by `pai-policy`,
/// served by `pai-mind`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindMomentRequest {
    /// The impulses let through to the mind, by id.
    pub impulses: Vec<String>,
    pub opening: Opening,
    /// How long the mind has, in milliseconds.
    pub deadline_ms: u32,
    /// What the stream wants said (contract 0.33): the mind words it, as
    /// it words every line. With one, `impulses` may be empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talk: Option<MindTalk>,
}

/// A step's `talk` (contract 0.33): what to say, never the words, from
/// `pai-choice`, which asks it only while speech is open, one at a time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindTalk {
    /// The action's own id (`<step id>-<n>`): the reply's `taken` names it.
    pub id: String,
    /// What to say, as the stream wrote it ("greet him").
    pub what: String,
    /// The person's line it answers, asked only when `pai-call` said that
    /// line was for the lamp; none for the lamp's own line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<String>,
    /// What the stream thought would go with it (contract 0.97), as the step's action had it:
    /// [`Self::FEELING`], [`Self::MOVES`], [`Self::LIGHT`]. The talker keeps, changes or drops it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<String, serde_json::Value>,
    /// Work for the lamp's agent the talk offers (contract 0.109), a step's `task`: the mind has
    /// it prepared, asks the person whether to start it, and keeps the offer for their yes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task: Option<String>,
}

impl MindTalk {
    /// The most bytes of `what`: a step's own bound on an action's text
    /// ([`crate::ThoughtStep::TEXT_MOST`]), so every talk a step may ask
    /// is one the mind takes.
    pub const WHAT_MOST: usize = crate::ThoughtStep::TEXT_MOST;
    /// How the lamp feels saying it, in one word.
    pub const FEELING: &str = "feeling";
    /// The moves that would go with it, by name.
    pub const MOVES: &str = "moves";
    /// The light that would, as a light action's `what`.
    pub const LIGHT: &str = "light";
    /// The step's work for the agent, in its talk's args on `act/request`: `pai-act` sends it on
    /// as [`Self::task`], and never in `args`.
    pub const TASK: &str = "task";
    /// The `what` of a talk that is nothing but the offer of its `task` (contract 0.109): with no
    /// work to offer it isn't said, unless it answers a person's line.
    pub const OFFER_TASK: &str = "offer to hand this to your agent";

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("talk", &self.id)?;
        let bytes = serde_json::to_vec(&self.args).map_or(usize::MAX, |args| args.len());
        if self.args.len() > crate::ThoughtStep::ARGS_MOST
            || bytes > crate::ThoughtStep::ARGS_BYTES_MOST
        {
            return invalid("talk: more args than a step's action has".into());
        }
        if self.what.trim().is_empty() || self.what.len() > Self::WHAT_MOST {
            return invalid(format!("talk: what is 1 to {} bytes", Self::WHAT_MOST));
        }
        if let Some(task) = &self.task
            && (task.trim().is_empty() || task.len() > Self::WHAT_MOST)
        {
            return invalid(format!("talk: task is 1 to {} bytes", Self::WHAT_MOST));
        }
        if let Some(line) = &self.answers {
            check_id("answers", line)?;
        }
        Ok(())
    }
}

impl MindMomentRequest {
    pub const TYPE: &str = "pai_msgs/MindMomentRequest";
    pub const VERSION: u32 = 1;
    pub const SERVICE: &str = "mind/moment";
    pub const STEM: &str = "pai_msgs/MindMoment";
    pub const TOPIC: &str = "mind/moment/request";
    /// The most impulses in one moment, as `skills/impulses` holds.
    pub const MOST: usize = crate::Impulses::MOST;

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if let Some(talk) = &self.talk {
            talk.check()?;
            if self.impulses.contains(&talk.id) {
                return invalid(format!("talk {} is an impulse too", talk.id));
            }
        }
        let fewest = usize::from(self.talk.is_none());
        if self.impulses.len() < fewest || self.impulses.len() > Self::MOST {
            return invalid(format!("impulses: {fewest} to {}", Self::MOST));
        }
        for (at, id) in self.impulses.iter().enumerate() {
            check_id("impulse", id)?;
            if self.impulses[..at].contains(id) {
                return invalid(format!("impulse {id} twice"));
            }
        }
        if self.deadline_ms == 0 {
            return invalid("deadline_ms is 0".into());
        }
        Ok(())
    }
}

/// What the mind took of a moment, and whether it said anything.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindMomentReply {
    pub taken: Vec<String>,
    pub said: bool,
    /// Why nothing was said, by its short code; never when it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The `voice/say` ask that carries the first words; [`crate::MindDecision::says`] names every
    /// one, and their ends are the talk's. Without `said`, the voice was asked and gave no answer:
    /// that ask's own end tells whether they were said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub say: Option<String>,
}

impl MindMomentReply {
    pub const TYPE: &str = "pai_msgs/MindMomentReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "mind/moment/reply";

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    /// Its own sense: at most as many as a moment asks, no id twice, and
    /// nothing said of nothing taken.
    pub fn check(&self) -> Result<(), Invalid> {
        if self.taken.len() > MindMomentRequest::MOST {
            return invalid(format!(
                "taken {}: at most {}",
                self.taken.len(),
                MindMomentRequest::MOST
            ));
        }
        for (at, id) in self.taken.iter().enumerate() {
            check_id("taken", id)?;
            if self.taken[..at].contains(id) {
                return invalid(format!("taken {id} twice"));
            }
        }
        if self.said && self.taken.is_empty() {
            return invalid("said something of no impulse".into());
        }
        if let Some(why) = &self.why
            && (self.said || !is_code(why))
        {
            return invalid("why is a short code, of what wasn't said".into());
        }
        if let Some(say) = &self.say {
            check_id("say", say)?;
        }
        Ok(())
    }

    /// An answer to `asked`: it takes only what was asked.
    pub fn check_answers(&self, asked: &MindMomentRequest) -> Result<(), Invalid> {
        self.check()?;
        let talk = asked.talk.as_ref().map(|talk| talk.id.as_str());
        match self
            .taken
            .iter()
            .find(|id| !asked.impulses.contains(id) && talk != Some(id.as_str()))
        {
            Some(id) => invalid(format!("took {id}, which was not asked")),
            None => Ok(()),
        }
    }
}

/// Run a skill (`skills/run`, asked by `pai-policy` and `pai-mind`, served
/// by `pai-skills`). Its arguments are numbers, states and yes or no only.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SkillsRunRequest {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    pub claim: Claim,
    /// The ask this renews (contract 0.5): a new call with a fresh id, the
    /// same source, cause and priority and a later `until_us`, sent before
    /// the claim lapses. The actor extends the act without starting it
    /// again; a renewal has no outcome of its own, the act ends with one
    /// under the first ask's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renews: Option<String>,
    pub skill: String,
    /// The impulse this runs, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub impulse: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub args: BTreeMap<String, Fact>,
    /// When the person asked for it, as [`BodyMoveRequest::said_us`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_us: Option<u64>,
}

impl SkillsRunRequest {
    pub const TYPE: &str = "pai_msgs/SkillsRunRequest";
    pub const VERSION: u32 = 1;
    pub const SERVICE: &str = "skills/run";
    pub const STEM: &str = "pai_msgs/SkillsRun";
    pub const TOPIC: &str = "skills/run/request";

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_ask(
            &self.id,
            self.cause.as_deref(),
            &self.claim,
            self.renews.as_deref(),
        )?;
        check_skill(&self.skill)?;
        if let Some(impulse) = &self.impulse {
            check_id("impulse", impulse)?;
        }
        check_facts(&self.args)
    }
}

/// Taken, or refused with a short code. How the run went is a
/// `robot/outcome`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsRunReply {
    pub accepted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl SkillsRunReply {
    pub const TYPE: &str = "pai_msgs/SkillsRunReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "skills/run/reply";

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_answer(self.accepted, self.why.as_deref())
    }
}

/// Play a named move (`body/move`, asked by `pai-mind` and `pai-skills`,
/// served by `pai-body`). Later than the first loop: until then the body's
/// present entrances stay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyMoveRequest {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<String>,
    pub claim: Claim,
    /// The ask this renews (contract 0.5): a new call with a fresh id, the
    /// same source, cause and priority and a later `until_us`, sent before
    /// the claim lapses. The actor extends the act without starting it
    /// again; a renewal has no outcome of its own, the act ends with one
    /// under the first ask's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renews: Option<String>,
    /// The move, by name (`nod`, `look_left`).
    pub r#move: String,
    /// The move itself, when a skill drew it (contract 0.30, from
    /// `pai-skills`, or from `pai-act`, which passes a skill's on unread):
    /// `move` then only names it, and is never one of the body's own names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawn: Option<DrawnMove>,
    /// When what it was made for was asked, on the lamp's one clock
    /// (`act/request`'s `at_us`; stage 1, seam 1): a move asked before a
    /// person's stop ([`crate::GateStop::at_us`]) never plays after it. Absent,
    /// not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_at_us: Option<u64>,
    /// When the person asked for it, as [`crate::GateStop::said_us`] says of
    /// their stop: the end of their line (contract 0.122). A stop ends what
    /// was asked before it, and nothing asked after it. Absent, nobody is
    /// known to have asked, as for a move of the lamp's own: a stop ends it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_us: Option<u64>,
    /// The ask whose move this one takes the place of (stage 1, seam 1), as `pai-act` gives the head
    /// its turns: `Some(None)`, null on the wire, says that nothing should be playing. The body checks
    /// it against what plays and weighs no rank: another's move there drops this one, why
    /// [`BodyMoveRequest::PLAYING`]. One that has already ended stands for nothing. Absent, the body
    /// ranks the two by their claims, as before.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "said_or_null"
    )]
    pub instead: Option<Option<String>>,
    /// How lively the move is, 1 to 5 (contract 0.64, piece Q): the
    /// asker's choice for this move alone, sized and paced as the energy
    /// level sizes and paces a built-in clip. Taken by the curious moves
    /// (`peek`, `tilt`, `perk_up`, `bob`; absent, as drawn: 1) and v1's
    /// recorded moves (contract 0.65; absent, as recorded: 5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
}

/// A field that is there, null or not: absent stays `None` by its `default`.
fn said_or_null<'de, D: serde::Deserializer<'de>>(
    from: D,
) -> Result<Option<Option<String>>, D::Error> {
    Option::deserialize(from).map(Some)
}

/// A move sent whole on [`BodyMoveRequest`]: how far each joint is from the
/// lamp's pose at each step, in servo counts (pitch, roll, yaw, shoulder,
/// elbow), beginning and ending at nothing. The body holds it to its own
/// reach and speeds, and refuses one it cannot play.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawnMove {
    /// Between two frames.
    pub step_ms: u16,
    pub frames: Vec<[i16; 5]>,
    /// From here on, in ms, the move is on its way home and a newer one may
    /// take over. Absent, only at its end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand_over_at_ms: Option<u32>,
}

impl DrawnMove {
    /// Ten seconds of the shortest steps, 40 ms, and the first frame.
    pub const MOST_FRAMES: usize = 251;

    /// Shape only: what a joint may do is the body's to judge.
    pub fn check(&self) -> Result<(), Invalid> {
        if (2..=Self::MOST_FRAMES).contains(&self.frames.len()) {
            Ok(())
        } else {
            invalid(format!(
                "a drawn move has {} frames, not 2 to {}",
                self.frames.len(),
                Self::MOST_FRAMES
            ))
        }
    }
}

impl BodyMoveRequest {
    pub const TYPE: &str = "pai_msgs/BodyMoveRequest";
    pub const VERSION: u32 = 1;
    pub const SERVICE: &str = "body/move";
    pub const STEM: &str = "pai_msgs/BodyMove";
    pub const TOPIC: &str = "body/move/request";
    /// Why an ask was dropped that said its `instead`: another ask's move plays than the one it named.
    pub const PLAYING: &str = "playing";
    /// Up to the height in force: the lamp's own, or the one a person asked.
    pub const STAND: &str = "stand";
    /// Down to the folded pose.
    pub const FOLD: &str = "fold";
    /// Out of the way it sits at rest, and into another (contract 0.148).
    pub const SHIFT: &str = "shift";
    /// The moves every body plays by name on `body/move`, the ones the mind may ask: a nod, a
    /// headshake, a look each way, and a look at the person (`look_at_face`: the head turned to
    /// the largest face in view, as a skill's `look_at = "face"`; with none in view, its outcome
    /// says so), and a small lean toward the person (`lean`, contract 0.39: how it looks is the
    /// body's), and a curious kid's moves (contract 0.64, piece Q): a quick `peek` toward
    /// something new, a listener's `tilt`, a `perk_up` when someone comes and a playful `bob`,
    /// each at the asker's `level`; and fifteen of v1's recorded moves by v1's names (contract 0.65),
    /// played as recorded without a `level`. A body's own recorded moves may add more, but none
    /// of these is refused for its name. And how it stands (contract 0.119): [`Self::STAND`] and
    /// [`Self::FOLD`], each done when the lamp is there, and kept until another changes it. And
    /// [`Self::SHIFT`] (contract 0.148): another way of sitting at the same height, kept as the last was.
    pub const NAMED: [&str; 46] = [
        Self::STAND,
        Self::FOLD,
        Self::SHIFT,
        "nod",
        "headshake",
        "look_left",
        "look_right",
        "look_up",
        "look_down",
        "look_at_face",
        "lean",
        "peek",
        "tilt",
        "perk_up",
        "bob",
        // v1's recorded moves by v1's own names (contract 0.65, piece Q): the body's clip cut from
        // each recording, at the asker's `level`, or as recorded (5) without one.
        "acknowledge",
        "confused",
        "curious",
        "excited",
        "fear",
        "greeting",
        "happy_wiggle",
        "laugh",
        "listening",
        "sad",
        "scanning",
        "shock",
        "shy",
        "sleepy",
        "stretching",
        // v1's `goodbye` and `playful` (contract 0.69), never mood-socket gestures.
        "goodbye",
        "playful",
        // v1's `idle` (contract 0.86), the calm feeling's move.
        "idle",
        // v1's eight music dances.
        "music_chill",
        "music_classical",
        "music_groove",
        "music_hiphop",
        "music_hype",
        "music_jazz",
        "music_rock",
        "music_waltz",
        // Whole-arm looks shaped like v1's aim presets (contract 0.71, piece Q; `pai-body`'s `aim`):
        // down at a page on the desk, at the person, up at the wall ahead, and to either side.
        "aim_desk",
        "aim_user",
        "aim_wall",
        "aim_left",
        "aim_right",
    ];

    /// Of each [`Self::NAMED`] move that has frames of its own, the first four bytes of the SHA-256
    /// of its step and frames as the body takes it when no level is asked (before its energy level
    /// and variation). `pai-body`'s test fails,
    /// with the new table, when a clip changes. A move made from the lamp's own pose has none.
    pub const DIGESTS: [(&str, &str); 37] = [
        ("nod", "908976eb"),
        ("headshake", "7bab5120"),
        ("look_left", "bc098b2e"),
        ("look_right", "3c741c5f"),
        ("look_up", "8f00bf66"),
        ("look_down", "72e530eb"),
        ("lean", "82ee8c4d"),
        ("peek", "f16ca00a"),
        ("tilt", "3076a46a"),
        ("perk_up", "b06fa608"),
        ("bob", "f0cbf999"),
        ("acknowledge", "b7c017e1"),
        ("confused", "437a5a37"),
        ("curious", "cb4a1799"),
        ("excited", "d818859e"),
        ("fear", "79a3b478"),
        ("greeting", "43bb607a"),
        ("happy_wiggle", "32718af0"),
        ("laugh", "99e5c7b0"),
        ("listening", "b13c6838"),
        ("sad", "7f22a08c"),
        ("scanning", "f053e0f7"),
        ("shock", "84413a84"),
        ("shy", "69b8b5f2"),
        ("sleepy", "5357bec6"),
        ("stretching", "4307efef"),
        ("goodbye", "a01c35db"),
        ("playful", "92faf03c"),
        ("idle", "94594066"),
        ("music_chill", "aaaa3729"),
        ("music_classical", "0642ad25"),
        ("music_groove", "a8150067"),
        ("music_hiphop", "3356cb47"),
        ("music_hype", "a779d158"),
        ("music_jazz", "3b8b1f82"),
        ("music_rock", "8704f836"),
        ("music_waltz", "715bf645"),
    ];

    /// The digest of the move of this name, if it has one.
    pub fn digest(name: &str) -> Option<&'static str> {
        Self::DIGESTS
            .iter()
            .find(|(of, _)| *of == name)
            .map(|(_, digest)| *digest)
    }

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_ask(
            &self.id,
            self.cause.as_deref(),
            &self.claim,
            self.renews.as_deref(),
        )?;
        check_name("move", &self.r#move)?;
        if self.level.is_some_and(|level| !(1..=5).contains(&level)) {
            return invalid("a move's level is 1 to 5".into());
        }
        if let Some(Some(instead)) = &self.instead {
            check_id("instead", instead)?;
        }
        self.drawn.as_ref().map_or(Ok(()), DrawnMove::check)
    }
}

/// Ends one move asked on `body/move` and nothing else (stage 1, seam 1): the same service, with
/// `end` where an ask has its `move`; a call with a `move` is an ask. Playing, it eases out and is told `cut`; waiting, it is told
/// `dropped`; either way why [`BodyMoveEnd::WHY`], under its own id. Only the unit that asked a move
/// may end it. Refused [`BodyMoveEnd::OVER`] when no such move is open, as it has already ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyMoveEnd {
    /// This call's own id.
    pub id: String,
    /// The ask to end, by its id.
    pub end: String,
}

impl BodyMoveEnd {
    /// The `why` of the outcome of a move ended so.
    pub const WHY: &str = "withdrawn";
    /// Why it is refused when the move is no longer open.
    pub const OVER: &str = "over";

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("id", &self.id)?;
        check_id("end", &self.end)
    }
}

/// Taken, or refused with a short code. How the move went is a
/// `robot/outcome`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BodyMoveReply {
    pub accepted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

impl BodyMoveReply {
    pub const TYPE: &str = "pai_msgs/BodyMoveReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "body/move/reply";

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_answer(self.accepted, self.why.as_deref())
    }
}

/// A skill's brief for the mind (`skills/brief`, contract 0.7, asked by
/// `pai-mind`, served by `pai-skills`): the skill's own line on how its
/// impulses are to be worded, from its manifest. It is words, so a private
/// service (`Server::bind_private`, `Client::new_private`): no observer sees
/// it. The mind keeps it for the skill until the skill changes.
///
/// `all` (contract 0.36, the stream): the list of every skill on the lamp
/// for the stream's opening, asked by `pai-thought` with `skill` empty. The
/// stream picks when a skill runs (`skills/run`); this list says what each
/// does and the steps a run may name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsBriefRequest {
    /// The skill asked of; empty when `all`.
    pub skill: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all: bool,
}

impl SkillsBriefRequest {
    pub const TYPE: &str = "pai_msgs/SkillsBriefRequest";
    pub const VERSION: u32 = 1;
    pub const SERVICE: &str = "skills/brief";
    pub const STEM: &str = "pai_msgs/SkillsBrief";
    pub const TOPIC: &str = "skills/brief/request";
    /// Its answer is words.
    pub const PRIVATE: bool = true;

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        match (self.all, self.skill.is_empty()) {
            (true, true) => Ok(()),
            (true, false) => invalid("the list (`all`) names no skill".into()),
            (false, _) => check_skill(&self.skill),
        }
    }
}

/// The skill's brief, or none: a skill with no brief gets one plain line
/// from the mind. For `all`, `brief` is null and `skills` holds the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsBriefReply {
    /// At most [`SkillsBriefReply::BRIEF_MOST`] bytes, one line; null when
    /// the skill has none.
    #[serde(default)]
    pub brief: Option<String>,
    /// Every skill on the lamp, for `all` (contract 0.36); empty otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<SkillListed>,
}

/// One skill in the stream's list: its name, what it does, the steps a
/// `skills/run` may name in `args.on` (none for a skill of one), and what
/// else it takes in `args` (contract 0.118).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillListed {
    pub skill: String,
    /// One line of at most [`SkillsBriefReply::BRIEF_MOST`] bytes.
    pub does: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<String>,
    /// What `skills/run` takes in `args` for it, checked there as listed
    /// here; none for a skill that takes nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<SkillTakes>,
}

/// One thing a skill takes in `args`, from its manifest's `[choice]` or
/// `[flag]`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillTakes {
    /// Its key in `args`.
    pub name: String,
    /// What it means, one line of at most [`SkillsBriefReply::BRIEF_MOST`]
    /// bytes.
    pub about: String,
    /// The values it may have; empty when it is true or false.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub one_of: Vec<String>,
}

impl SkillListed {
    pub fn check(&self) -> Result<(), Invalid> {
        check_skill(&self.skill)?;
        if !one_line(&self.does, SkillsBriefReply::BRIEF_MOST) {
            return invalid(format!(
                "{}: what a skill does is 1 to {} bytes, one line",
                self.skill,
                SkillsBriefReply::BRIEF_MOST
            ));
        }
        if self.on.iter().any(|on| !one_line(on, 64)) {
            return invalid(format!(
                "{}: a step's name is 1 to 64 bytes, one line",
                self.skill
            ));
        }
        for takes in &self.takes {
            if !one_line(&takes.name, 64)
                || !one_line(&takes.about, SkillsBriefReply::BRIEF_MOST)
                || takes.one_of.iter().any(|one| !one_line(one, 64))
            {
                return invalid(format!(
                    "{}: what it takes is a name and values of 1 to 64 bytes and what it means, \
                     each one line",
                    self.skill
                ));
            }
        }
        Ok(())
    }
}

/// `text` is 1 to `most` bytes, not blank, with no control character.
fn one_line(text: &str, most: usize) -> bool {
    !text.trim().is_empty() && text.len() <= most && !text.chars().any(char::is_control)
}

impl SkillsBriefReply {
    pub const TYPE: &str = "pai_msgs/SkillsBriefReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "skills/brief/reply";
    /// The most bytes of a brief.
    pub const BRIEF_MOST: usize = 300;

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        match &self.brief {
            Some(brief)
                if brief.trim().is_empty()
                    || brief.len() > Self::BRIEF_MOST
                    || brief.chars().any(char::is_control) =>
            {
                invalid(format!(
                    "a brief is 1 to {} bytes, one line, or none",
                    Self::BRIEF_MOST
                ))
            }
            _ => Ok(()),
        }?;
        self.skills.iter().try_for_each(SkillListed::check)
    }
}

/// The asks' request and reply topics.
pub fn brain_ask_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (MindHearRequest::TOPIC, MindHearRequest::declaration()),
        (MindHearReply::TOPIC, MindHearReply::declaration()),
        (MindWordsRequest::TOPIC, MindWordsRequest::declaration()),
        (MindWordsReply::TOPIC, MindWordsReply::declaration()),
        (MindMomentRequest::TOPIC, MindMomentRequest::declaration()),
        (MindMomentReply::TOPIC, MindMomentReply::declaration()),
        (SkillsRunRequest::TOPIC, SkillsRunRequest::declaration()),
        (SkillsRunReply::TOPIC, SkillsRunReply::declaration()),
        (BodyMoveRequest::TOPIC, BodyMoveRequest::declaration()),
        (BodyMoveReply::TOPIC, BodyMoveReply::declaration()),
        (SkillsBriefRequest::TOPIC, SkillsBriefRequest::declaration()),
        (SkillsBriefReply::TOPIC, SkillsBriefReply::declaration()),
    ]
}
