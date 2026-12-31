//! Brain v3's asks (`docs/brain-v3-contract.md`, "Services"): `mind/hear`,
//! `mind/moment`, `skills/run` and `body/move`, each a bus service
//! (`docs/bus-services.md`) with the type stem [`MindHearRequest::STEM`]
//! and so on: a `<stem>Request` on `<name>/request` and a `<stem>Reply` on
//! `<name>/reply`, both version 1 events, as `pai_bus::service` declares
//! them. Nothing serves or calls them yet.
//!
//! Every ask to an actor (`skills/run`, `body/move`) carries an id, its
//! cause and today's [`Claim`] (`arbitration.rs`, contract 0.1): its
//! priority, lowest first `idle`, `skill`, `conversation`, `safety`,
//! `person`, its source and until when on which clock. The actor that takes
//! it ends it with exactly one end on `act/progress` whose `ask` is that id.
use crate::brain_v3::{
    Fact, Opening, check_code, check_facts, check_id, check_name, check_skill, is_code,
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

/// A note the lamp or one of its programs wrote for the talker to word (`mind/hear`, asked by
/// `pai-cloud`, served by `pai-mind`): a line of the app's set-up page to be worded. Nobody said it, so it is on no `hearing/line`; a person's line never comes
/// here (contract 0.153). Private, as it carries words. Its answer is a talk whose `answers_line`
/// is `line`. The one thing said here of a person's line is its second reading (`again`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindHearRequest {
    /// The note's id, its asker's own; with `again`, the heard line's.
    pub line: String,
    /// Empty only with `again`.
    pub words: String,
    /// It belongs to a care turn: the mind journals neither it nor its answer (contract 0.121).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub care: bool,
    /// Not a note: the second reading of a person's line is over (the speech split, whose final
    /// `hearing/line` says `sound.heard_by` `parakeet`). `words` are the better ones, or none when it
    /// brought none, or none was made. Said once for each such line, however its turn ends: the mind
    /// answers the line then.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// With `again` and no `words`: the reading was made to its end, and there were no words in the
    /// line's sound (contract 0.232). Without it, none was made, or it failed or came late.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub none_heard: bool,
}

impl MindHearRequest {
    pub const TYPE: &str = "pai_msgs/MindHearRequest";
    pub const VERSION: u32 = 1;
    pub const SERVICE: &str = "mind/hear";
    pub const STEM: &str = "pai_msgs/MindHear";
    pub const TOPIC: &str = "mind/hear/request";
    pub const PRIVATE: bool = true;
    /// The most bytes of words.
    pub const WORDS_MOST: usize = 4_000;

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("line", &self.line)?;
        let none = self.words.trim().is_empty() && !self.again;
        if none || self.words.len() > Self::WORDS_MOST {
            return invalid(format!("words: 1 to {} bytes", Self::WORDS_MOST));
        }
        if self.none_heard && !(self.again && self.words.trim().is_empty()) {
            return invalid("none_heard is said of a second reading with no words".into());
        }
        Ok(())
    }
}

/// The mind has the note, and says it by a talk.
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

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_answer(self.accepted, self.why.as_deref())
    }
}

/// How a talk's words ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerEnd {
    /// All of it went out; with no words, the mind chose to say nothing.
    Whole,
    /// A newer line, or who asked for it, stopped it.
    Cut,
    /// The model failed or its words broke off.
    Failed,
}

/// One piece of a talk, as the words are written: what a `voice/say` carries beside its line's own
/// fields. The first piece's ask is the whole talk's: its
/// `act/progress` is the talk's one, and to cancel it stops the talk.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TalkPiece {
    /// The words written up to here are whole for now: what the voice holds of them, waiting for a sentence's
    /// end or more words, it says at once. More may still follow, and the talk is still open. Sent as the model's
    /// words stop before a call or a look back, so a short reply isn't held until those are over.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub whole_so_far: bool,
    /// Keep this answer together, even when another line is ready between sentences.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unbroken: bool,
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
    /// Why it `failed`, when the voice can say something of it
    /// ([`TalkPiece::USAGE_LIMIT`]); absent for any other failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// When the model answers again, in seconds since 1970 UTC, if its
    /// service said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_at: Option<i64>,
    /// Why no record may have the talk's words from here on (contract 0.235): the voice keeps them out
    /// of its memory and its summary. Absent when any may.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withheld: Option<crate::memory_record::Withheld>,
    /// Which of the lamp's own fixed sentences the talk is, when no model wrote its words: with the
    /// first piece. The voice says it on `voice/line` ([`crate::SaidLine::own`]). Absent for any other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<crate::OwnLine>,
}

impl TalkPiece {
    /// The model's service has given all it gives until `back_at`.
    pub const USAGE_LIMIT: &str = "usage_limit";
    /// The most bytes one piece's words have, as any `voice/say`'s.
    pub const MOST_BYTES: usize = 900;

    /// The words of the next piece, taken off `text`: as many as one has.
    pub fn next_words(text: &mut String) -> String {
        let rest = text.split_off(text.floor_char_boundary(Self::MOST_BYTES));
        std::mem::replace(text, rest)
    }

    /// Whether it is a whole answer with no words and no marks: its line gets none.
    pub fn has_nothing(&self) -> bool {
        self.n == 1
            && self.text.is_empty()
            && self.marks.is_empty()
            && self.ended == Some(AnswerEnd::Whole)
    }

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
        if self.text.is_empty()
            && self.marks.is_empty()
            && self.ended.is_none()
            && !self.whole_so_far
        {
            return invalid("a piece with nothing in it".into());
        }
        if let Some(why) = &self.why {
            check_code("why", why)?;
        }
        self.marks.iter().try_for_each(crate::WordMark::check)
    }
}

/// What the lamp's stream of thought wants said (`mind/moment`, contract 0.33),
/// asked by `pai-act` in its turn, served by `pai-mind`: the mind words it, as
/// it words every line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindMomentRequest {
    /// What the stream wants said (contract 0.33): the mind words it, as it words every line.
    pub talk: MindTalk,
    pub opening: Opening,
    /// How long the mind has, in milliseconds.
    pub deadline_ms: u32,
}

/// Whether a line that nobody asked for fits the moment (`mind/moment`, `{"fits": {id, words}}`, contract 0.394): a
/// skill's, whose words are its own. The mind words nothing: its reply takes the line's id, or says why it is left unsaid.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineFits {
    /// The line's ask on `act/request`.
    pub id: String,
    pub words: String,
}

impl LineFits {
    /// The field of the request's body.
    pub const ARG: &str = "fits";

    /// The one `body` asks of; none when it asks something else, an error when it can't be read.
    pub fn of(body: &serde_json::Value) -> Option<Result<Self, Invalid>> {
        let asked = Self::deserialize(body.get(Self::ARG)?);
        Some(match asked {
            Ok(asked) if asked.words.len() <= TalkPiece::MOST_BYTES => {
                check_id("fits", &asked.id).map(|()| asked)
            }
            _ => invalid("fits is an id and the line's words".into()),
        })
    }
}

/// A step's `talk` (contract 0.33): what to say, never the words, from
/// `pai-act`, which asks it only while speech is open, one at a time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MindTalk {
    /// The action's own id (`<step id>-<n>`): the reply's `taken` names it.
    pub id: String,
    /// What to say, as the stream wrote it ("greet him").
    pub what: String,
    /// The person's line it answers, asked only when `pai-mind` said that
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
    /// [`crate::ActRequest::withheld`], as the ask for it had it (contract 0.162).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withheld: Option<crate::memory_record::Withheld>,
    /// [`crate::ActRequest::forgot_us`], as the ask for it had it (contract 0.238).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
}

impl MindTalk {
    /// A step choosing to call again after a scheduled wake-up. Only the stream supplies
    /// the playback receipt, and only the talk that made it can spend it.
    pub const WAKE_AGAIN: &str = "wake_again";
    pub const RANG_US: &str = "rang_us";
    /// The most bytes of `what`: as many as a skill's note may have, and more than a step writes
    /// ([`crate::ThoughtStep::TEXT_MOST`]), so every talk that may be asked is one the mind takes.
    pub const WHAT_MOST: usize = TalkPiece::MOST_BYTES;
    /// How the lamp feels saying it, in one word.
    pub const FEELING: &str = "feeling";
    /// The moves that would go with it, by name.
    pub const MOVES: &str = "moves";
    /// The light that would, as a light action's `what`.
    pub const LIGHT: &str = "light";
    /// When the step that chose it began, on this boot's clock (contract 0.233): what the lamp said
    /// since, the stream didn't know.
    pub const CHOSEN_US: &str = "chosen_us";
    /// Why the thinking picked the skill whose line this is, in its own words (contract 0.326). `pai-act`
    /// keeps it from the pick, whose args have it, and never sends it to `skills/run`, which takes codes.
    pub const WHY: &str = "why";
    /// The line the step was about, by its `hearing/line` id, when it wasn't known to be said to the lamp, or was told
    /// in an earlier moment. Judged said to the lamp, the talk answers it, and this isn't said beside that, unless the
    /// talk came to nothing with it.
    pub const HEARD: &str = "heard";
    /// The look-up of the thinking's own that this tells of (contract 0.423). In a record it is the words it was
    /// looked up by; `pai-thought` puts the look-up's id there, and the voice reads its pages by it
    /// ([`crate::thought_found`]).
    pub const LOOKED_UP: &str = "looked_up";
    /// Which of the things to be done once this talk does (contract 0.433), by what would take it back
    /// ([`crate::memory_asked::TakeBack`]). The voice says it only while that still stands, and one that is between the
    /// two of them only while they are alone.
    pub const ASKED: &str = "asked";
    /// The step's work for the agent, in its talk's args on `act/request`: `pai-act` sends it on
    /// as [`Self::task`], and never in `args`.
    pub const TASK: &str = "task";
    /// The `what` of a talk that is nothing but the offer of its `task` (contract 0.109): with no
    /// work to offer it isn't said, unless it answers a person's line.
    pub const OFFER_TASK: &str = "offer to hand this to your agent";
    /// The `what` of a talk that is the question whether a computer may sign in as the account its
    /// owner approved (0.235): the mind asks for the account as it words it, and with none waiting
    /// it isn't said.
    pub const SIGN_IN: &str = "sign_in";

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
    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        self.talk.check()?;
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

    /// Its own sense: at most the one talk, and nothing said of nothing taken.
    pub fn check(&self) -> Result<(), Invalid> {
        if self.taken.len() > 1 {
            return invalid(format!("taken {}: at most 1", self.taken.len()));
        }
        for id in &self.taken {
            check_id("taken", id)?;
        }
        if self.said && self.taken.is_empty() {
            return invalid("said something of no talk".into());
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
        match self.taken.iter().find(|id| **id != asked.talk.id) {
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
    /// In `args`: whether the person said yes to what the skill asks once it began (contract 0.320):
    /// true, false for a no, and left out when nobody asked them. `pai-act` passes it on from the talk
    /// alone, for a person's line.
    pub const SAID_YES: &str = "said_yes";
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
/// `act/progress`.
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
    /// How far a look goes, 1 to 5, the asker's choice for this one: 1 is
    /// a glance, and absent it goes far enough to see the thing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
    /// Who asks, as `pai-act` was asked by them (contract 0.194). It names the asker from the
    /// caller the kernel names, so the body takes it from `pai-act` alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<crate::ActFrom>,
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
    /// How it goes from one frame to the next (0.197). Absent, `smooth`.
    #[serde(default, skip_serializing_if = "DrawnPath::is_smooth")]
    pub path: DrawnPath,
    /// It is for the lamp as it is: it never stands a folded lamp up, nor turns one round that is
    /// folding. The body drops it there, why `not_standing`. Left out when false: the lamp stands
    /// up for it first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub as_it_is: bool,
}

impl DrawnMove {
    /// How far a joint has to come back, as a share of its whole way, to have turned.
    const TURNS_BACK: f32 = 0.25;

    /// How long one there-and-back of the move is, by the joint that goes the furthest in all. None for a move that doesn't go
    /// there and back at least twice: a sinking or a bow has no beat.
    pub fn beat_ms(&self) -> Option<u32> {
        let steps = u32::try_from(self.beat_steps()?.0).ok()?;
        Some(steps * u32::from(self.step_ms))
    }

    /// Its beat ([`Self::beat_ms`]), how long after it begins the head is first high in it, and how long it goes on: to half a
    /// beat after its last turn, though the move may take longer to come to rest. All in ms. The elbow lifts the
    /// head and a nod its face: between them they say when it is high, on the 3D lamp to a twentieth of a beat for every
    /// recording in which that can be seen.
    pub fn beat(&self) -> Option<(u32, u32, u32)> {
        let (steps, last) = self.beat_steps()?;
        let high = |frame: &[i16; 5]| f32::from(frame[4]) - f32::from(frame[0]);
        // How it goes by itself, a slow rise or sinking of the whole left out.
        let mean =
            |frames: &[[i16; 5]]| frames.iter().map(high).sum::<f32>() / frames.len().max(1) as f32;
        let (mut along, mut across) = (0.0, 0.0);
        for (n, frame) in self.frames.iter().enumerate() {
            let from = n.saturating_sub(steps / 2);
            let to = (n + steps / 2 + 1).min(self.frames.len());
            let at = high(frame) - mean(&self.frames[from..to]);
            let (sin, cos) = (std::f32::consts::TAU * n as f32 / steps as f32).sin_cos();
            along += at * cos;
            across += at * sin;
        }
        let part = (across.atan2(along) / std::f32::consts::TAU).rem_euclid(1.0);
        let every_ms = self.beat_ms()?;
        let over = (last + steps / 2).min(self.frames.len());
        let over_ms = u32::try_from(over).ok()? * u32::from(self.step_ms);
        Some((every_ms, (part * every_ms as f32) as u32, over_ms))
    }

    /// One there-and-back in steps ([`Self::beat_ms`]), and the step in which it turns for the last time.
    fn beat_steps(&self) -> Option<(usize, usize)> {
        let way = |joint: usize| -> u32 {
            let steps = self.frames.windows(2);
            steps
                .map(|two| u32::from(two[1][joint].abs_diff(two[0][joint])))
                .sum()
        };
        let joint = (0..5).max_by_key(|joint| way(*joint))?;
        let goes = || {
            let at = self.frames.iter().map(|frame| f32::from(frame[joint]));
            at.enumerate()
        };
        let (_, first) = goes().next()?;
        let whole = goes().fold((first, first), |(low, high), (_, at)| {
            (low.min(at), high.max(at))
        });
        let back = (whole.1 - whole.0) * Self::TURNS_BACK;
        // Where it turned: the furthest it had been, once it has come back from there.
        let (mut high, mut low, mut turns) = ((0, first), (0, first), Vec::new());
        let mut rises = None;
        for (n, at) in goes() {
            if at > high.1 {
                high = (n, at);
            }
            if at < low.1 {
                low = (n, at);
            }
            if rises != Some(false) && high.1 - at > back {
                turns.push(high.0);
                (rises, low) = (Some(false), (n, at));
            } else if rises != Some(true) && at - low.1 > back {
                turns.push(low.0);
                (rises, high) = (Some(true), (n, at));
            }
        }
        let mut spans: Vec<usize> = turns.windows(3).map(|three| three[2] - three[0]).collect();
        // Twice there and back has four turns at the least.
        if spans.len() < 2 {
            return None;
        }
        spans.sort_unstable();
        let steps = spans[spans.len() / 2];
        Some((steps, *turns.last()?)).filter(|_| steps > 0)
    }
}

/// How a [`DrawnMove`] goes from one frame to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DrawnPath {
    /// Along a smooth path through the frames: a few poses somebody drew.
    #[default]
    Smooth,
    /// Straight from one to the next: a recording, its frames close together.
    Straight,
}

impl DrawnPath {
    fn is_smooth(&self) -> bool {
        *self == Self::Smooth
    }
}

impl DrawnMove {
    /// Twenty seconds of the shortest steps, 20 ms, and the first frame.
    pub const MOST_FRAMES: usize = 1_001;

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
    /// The words a step may ask the body for in its own way, first in what it says ("glance at the
    /// door"); `pai-act` reads them, and asks for one of [`Self::NAMED`].
    pub const WORDS: [&str; 3] = ["turn away", "glance", "look"];
    /// The body's own moves, all that `body/move` plays by name: how it stands ([`Self::STAND`] and
    /// [`Self::FOLD`], contract 0.119, each done when the lamp is there and kept until another changes
    /// it) and sits ([`Self::SHIFT`], 0.148), a look each way and at the person (`look_at_face`: the
    /// head turned to the largest face in view; with none in view, its outcome says so), and the
    /// whole-arm looks (0.71): down at a page on the desk, at the person, at the wall ahead, to either
    /// side, high up, and down ahead. They go by where the lamp stands and who is there, which no
    /// file can hold.
    ///
    /// Every other move is an act of the library (`act/library`), asked for by its name there and
    /// sent here drawn: the library is the only list of moves (contract 0.357).
    pub const NAMED: [&str; 15] = [
        Self::STAND,
        Self::FOLD,
        Self::SHIFT,
        "look_left",
        "look_right",
        "look_up",
        "look_down",
        "look_at_face",
        "aim_desk",
        "aim_user",
        "aim_wall",
        "aim_left",
        "aim_right",
        "aim_up",
        "aim_down",
    ];
    /// Whether `name` is the body's own: one of its moves, or a word for one.
    pub fn is_own(name: &str) -> bool {
        Self::NAMED.contains(&name) || Self::WORDS.contains(&name)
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
/// `act/progress`.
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

/// The local time an installed skill asks to run. A date relative to
/// installation would start over each time the list was read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SkillTime {
    Daily { time: String },
    Weekdays { time: String },
    Weekly { weekday: String, time: String },
    Days { days: Vec<String>, time: String },
}

/// A temporary pause of a skill's own initiative. The deadline is fixed
/// for the duration of the pause, even when the reader caches this list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillRest {
    /// End on the lamp's monotonic clock, in microseconds.
    pub until_us: u64,
    pub reason: SkillRestReason,
}

/// Why the next suggestion is held back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillRestReason {
    Snoozed,
    /// The skill's stop.done value for what the person already did.
    Done(String),
    Unnoticed,
}

/// Presentation only. The position is across the whole list, even if only
/// some skills are installed. A section never grants access or changes a switch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillSection {
    pub group: String,
    pub order: std::num::NonZeroU16,
}

impl SkillSection {
    pub fn valid(&self) -> bool {
        one_line(&self.group, 80)
    }

    /// Ordered pages first. A stable sort keeps the previous order for other pages.
    pub fn position(section: Option<&Self>) -> u32 {
        section.map_or(u32::MAX, |s| u32::from(s.order.get()))
    }
}

/// One skill in the stream's list: its name, what it does, the steps a
/// `skills/run` may name in `args.on` (none for a skill of one), and what
/// else it takes in `args` (contract 0.118).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillListed {
    pub skill: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<SkillSection>,
    /// One line of at most [`SkillsBriefReply::BRIEF_MOST`] bytes.
    pub does: String,
    /// When it is for, for whoever picks its moment (contract 0.326): its author's own line, else what
    /// it does and then its triggers in words. One line of at most [`SkillListed::WHEN_MOST`] bytes.
    /// Absent for one whose moment nobody picks: a warning starts itself, another only by a person's
    /// word or at its set time, and a small act of the robot's own is its thinking's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// What it does unasked, in the words a person would use for it, whoever starts it: the thinking, the
    /// skill itself, its set time or another program (contract 0.513). One line of at most
    /// [`SkillListed::WHEN_MOST`] bytes. Absent for one that waits to be asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_itself: Option<String>,
    /// The same triggers as numbers (contract 0.489), one for each way it starts: whoever picks its moment
    /// tells what is so now beside what is asked. Empty for one whose author says `when` in words, and
    /// for what no number says.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub starts: Vec<SkillStart>,
    /// A person can request it through its own function. The moment
    /// picker uses `when` independently. Absent is no.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
    /// An agent does it by its page (contract 0.200): it is started as work
    /// (`tasks/request {skill}`), never on `skills/run`. Absent is no.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub page: bool,
    /// When it last ran, by the wall clock in milliseconds, whoever asked for it
    /// (contract 0.326). Absent for one that hasn't, and for a page, whose work is `pai-tasks`'.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub did_ms: Option<u64>,
    /// Outward parts of that run and how each went. Older lamps kept just the time.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub did_parts: Vec<(crate::DidWhat, crate::Went)>,
    /// Its own time, while it is on. Absent for a skill without a set time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedule: Option<SkillTime>,
    /// It needs the camera, and its owner hasn't said yes to that (contract 0.206): started, it is
    /// refused with `camera_not_allowed`. Absent is no.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub camera_waits: bool,
    /// It reads or writes one of the owner's linked accounts (contract 0.578): its `[permissions]`
    /// name a service. `pai-control` lets such work reach the account only with the person's line,
    /// so it is started for what somebody said, never by the thinking alone. Absent is no.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub account: bool,
    /// How it stands (contract 0.296). Absent for one that is part of the robot itself, which nobody turns off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned: Option<crate::SkillTurn>,
    /// Current pause, more precise than the switch alone. No pause on older lists is reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<SkillRest>,
    /// Every name `skills/run` could take in `args.on`, in its author's order, also those that are off now (contract 0.609): the first is
    /// the one that whoever picks it starts from. Empty where there is nothing to choose.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
    /// Its kinds by name, for `skills/run` `args.on`: those that aren't off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<String>,
    /// Its kinds with a switch of their own (contract 0.520), also those that are off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<SkillKindListed>,
    /// What `skills/run` takes in `args` for it, checked there as listed
    /// here; none for a skill that takes nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<SkillTakes>,
}

/// One kind of a skill that can be off by itself (contract 0.520).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillKindListed {
    /// Its name among the skill's steps.
    pub kind: String,
    /// The name `skills/turn` takes for it alone: what it was called as a skill of its own, or the skill's own name with
    /// [`Self::ALONE`]. Several kinds may be turned by one.
    pub skill: String,
    pub turned: crate::SkillTurn,
    /// The fact that tells it is so: a path in `world/state` that says this kind's name then. Whoever picks a kind
    /// leaves it out without that. Absent for one that no such fact tells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<String>,
    /// What it does for somebody, in the words a person would use for it. One line of at most
    /// [`SkillsBriefReply::BRIEF_MOST`] bytes. Absent where its author says nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub does: Option<String>,
}

impl SkillKindListed {
    /// Whether `does` is a line of [`Self::does`].
    pub fn fits(does: &str) -> bool {
        one_line(does, SkillsBriefReply::BRIEF_MOST)
    }

    /// Behind a skill's own name, what it was before it had kinds, without the others: its name by itself is all of it.
    pub const ALONE: &str = "-alone";
}

/// One way a skill starts, as far as its file says it in numbers (contract 0.489).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillStart {
    /// All of these at once, what sets it off first.
    pub needs: Vec<SkillNeed>,
    /// It asks for something more that no number says, a pat or the lamp's name: that stands in `when` alone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_words: bool,
    /// It starts as the first of `needs` comes to be so, with the others so already, and not again while that
    /// goes on.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub once: bool,
    /// With `once`, for how long it may still start when something else it asks for held it back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait_s: Option<u32>,
    /// At most once in this many seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub between_s: Option<u32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub once_a_day: bool,
}

/// One thing a [`SkillStart`] asks for. Each length is in seconds, 0 for no while at all.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SkillNeed {
    /// Somebody is there, for this long, and came after nobody was for `away_s`.
    Here { for_s: u32, away_s: u32 },
    /// Nobody is there.
    Gone { for_s: u32 },
    /// Nobody is in view, who may be there all the same.
    OutOfView { for_s: u32 },
    /// Somebody has just stood up, after sitting this long.
    StoodUp { sat_s: u32 },
    /// Music plays.
    Music { for_s: u32 },
    /// CO₂ in ppm.
    Co2 { over: u32, for_s: u32 },
    /// PM2.5 in µg/m³.
    Dust { over: u32, for_s: u32 },
    /// Local minutes of the day, `to` left out, on these days (0 is Monday; none named is every day).
    /// The hours after midnight belong to the day it opened.
    Clock {
        from: u16,
        to: u16,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        days: Vec<u8>,
    },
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
    /// The most bytes of `when`: what it does and its triggers in words, each whole.
    pub const WHEN_MOST: usize = 2 * SkillsBriefReply::BRIEF_MOST + 2;

    pub fn check(&self) -> Result<(), Invalid> {
        check_skill(&self.skill)?;
        if self
            .section
            .as_ref()
            .is_some_and(|section| !section.valid())
        {
            return invalid("a skill group is one line of up to 80 bytes".into());
        }
        if let Some(rest) = &self.rest {
            if rest.until_us == 0 || self.turned == Some(crate::SkillTurn::Off) {
                return invalid("a resting skill needs a deadline and cannot be off".into());
            }
            if let SkillRestReason::Done(how) = &rest.reason
                && (how.is_empty()
                    || how.len() > 32
                    || !how.as_bytes()[0].is_ascii_lowercase()
                    || !how
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_'))
            {
                return invalid("a done rest names its stop choice".into());
            }
        }
        if !self.did_parts.is_empty() && self.did_ms.is_none() {
            return invalid("a skill's last parts go with the time they were tried".into());
        }
        if self.schedule.is_some() && self.turned.is_some_and(|t| t != crate::SkillTurn::On) {
            return invalid("only an enabled skill has its own schedule".into());
        }
        if !one_line(&self.does, SkillsBriefReply::BRIEF_MOST) {
            return invalid(format!(
                "{}: what a skill does is 1 to {} bytes, one line",
                self.skill,
                SkillsBriefReply::BRIEF_MOST
            ));
        }
        if (self.when.as_deref()).is_some_and(|when| !one_line(when, Self::WHEN_MOST)) {
            return invalid(format!(
                "{}: when a skill is for is 1 to {} bytes, one line",
                self.skill,
                Self::WHEN_MOST
            ));
        }
        if (self.by_itself.as_deref()).is_some_and(|does| !one_line(does, Self::WHEN_MOST)) {
            return invalid(format!(
                "{}: what a skill does by itself is 1 to {} bytes, one line",
                self.skill,
                Self::WHEN_MOST
            ));
        }
        for kind in &self.kinds {
            check_skill(&kind.skill)?;
            if !kind.does.as_deref().is_none_or(SkillKindListed::fits) {
                return invalid(format!("{}: what a kind does is one line", kind.skill));
            }
        }
        if (self.kinds.iter()).any(|kind| !one_line(&kind.kind, 64))
            || (self.steps.iter().chain(&self.on)).any(|on| !one_line(on, 64))
        {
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

/// A skill opened as its run starts (`skills/open`, contract 0.188), asked by
/// `pai-tasks` alone and served by `pai-skills`: private, since a skill made on
/// the robot can hold what a person said.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsOpenRequest {
    pub skill: String,
}

impl SkillsOpenRequest {
    pub const TYPE: &str = "pai_msgs/SkillsOpenRequest";
    pub const VERSION: u32 = 1;
    pub const SERVICE: &str = "skills/open";
    pub const STEM: &str = "pai_msgs/SkillsOpen";
    pub const TOPIC: &str = "skills/open/request";
    pub const PRIVATE: bool = true;

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_skill(&self.skill)
    }
}

/// The skill as its run starts. One that isn't there, or is off, is an error
/// with its code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsOpenReply {
    /// The whole of its `SKILL.md`.
    pub page: String,
    /// Where its script and its other files are, read only: an absolute path.
    pub folder: String,
}

impl SkillsOpenReply {
    pub const TYPE: &str = "pai_msgs/SkillsOpenReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "skills/open/reply";

    pub fn declaration() -> Declaration {
        service_declaration(Self::TYPE)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.page.trim().is_empty() || !self.folder.starts_with('/') {
            return invalid("an opened skill has a page and its folder's whole path".into());
        }
        Ok(())
    }
}

/// The asks' request and reply topics.
pub fn brain_ask_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (MindHearRequest::TOPIC, MindHearRequest::declaration()),
        (MindHearReply::TOPIC, MindHearReply::declaration()),
        (MindMomentRequest::TOPIC, MindMomentRequest::declaration()),
        (MindMomentReply::TOPIC, MindMomentReply::declaration()),
        (SkillsRunRequest::TOPIC, SkillsRunRequest::declaration()),
        (SkillsRunReply::TOPIC, SkillsRunReply::declaration()),
        (BodyMoveRequest::TOPIC, BodyMoveRequest::declaration()),
        (BodyMoveReply::TOPIC, BodyMoveReply::declaration()),
        (SkillsBriefRequest::TOPIC, SkillsBriefRequest::declaration()),
        (SkillsBriefReply::TOPIC, SkillsBriefReply::declaration()),
        (
            crate::SkillsTurnRequest::TOPIC,
            crate::SkillsTurnRequest::declaration(),
        ),
        (
            crate::SkillsTurnReply::TOPIC,
            crate::SkillsTurnReply::declaration(),
        ),
        (
            crate::VoiceSetRequest::TOPIC,
            crate::VoiceSetRequest::declaration(),
        ),
        (
            crate::VoiceSetReply::TOPIC,
            crate::VoiceSetReply::declaration(),
        ),
        (
            crate::ServicesLinkedRequest::TOPIC,
            crate::ServicesLinkedRequest::declaration(),
        ),
        (
            crate::ServicesLinkedReply::TOPIC,
            crate::ServicesLinkedReply::declaration(),
        ),
        (
            crate::ServicesReadRequest::TOPIC,
            crate::ServicesReadRequest::declaration(),
        ),
        (
            crate::ServicesReadReply::TOPIC,
            crate::ServicesReadReply::declaration(),
        ),
        (
            crate::ServicesChangeRequest::TOPIC,
            crate::ServicesChangeRequest::declaration(),
        ),
        (
            crate::ServicesChangeReply::TOPIC,
            crate::ServicesChangeReply::declaration(),
        ),
        (SkillsOpenRequest::TOPIC, SkillsOpenRequest::declaration()),
        (SkillsOpenReply::TOPIC, SkillsOpenReply::declaration()),
    ]
}
