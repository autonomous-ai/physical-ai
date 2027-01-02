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
    /// What voice said each line that gave the lamp work, by the number the ears gave it ([`crate::HeardSound::voice`],
    /// contract 0.505): who gave it needn't sit in front of the eyes to be asked about it.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub task_voices: std::collections::BTreeMap<String, u64>,
    /// The newest picture the eyes looked at. The picture itself comes from `camera/glimpse`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<WorldPicture>,
    /// The last number given, its entry still here or not. Lower than one a reader has taken, the
    /// lamp started again and so did the count.
    pub n: u64,
    pub entries: Vec<Happened>,
    /// The numbers of entries that were told and aren't so any more, the oldest first, the newest of them, as many as the list has places (contract 0.586): what
    /// was forgotten, words that were cut before a sound of them, what stood for a talk until its words came. One that is missing and isn't named here
    /// gave way to newer ones, and is as true as it was.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taken_back: Vec<u64>,
    /// What the lamp was to say and nobody heard to its end, as it was written, the newest [`Self::UNHEARD_KEPT`] (contract
    /// 0.589): each the entry it was before the cut, with `ended`. Its own entry has the words that were heard, or is gone where none
    /// were. For the talk, which goes on where it was cut: nobody heard these, so they are no part of what happened.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unheard: Vec<Happened>,
    /// Which forget of memory's this knows of (contract 0.238), by when memory told it: the header
    /// time of its `memory/forgot` or `memory/forgot_one`, the newest `pai-world` was told of. A
    /// `pai-world` begun after it says when it began. Nothing said by then is in the list, or in
    /// `signals.line`. A program that keeps what was made of this keeps the time beside it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
    /// Memory's own mark of the newest forget this is without ([`crate::MemoryPages`], contract 0.608). A `pai-world` that begins anew finds the same one at
    /// memory if nothing was forgotten in between, and goes on with the words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_mark: Option<String>,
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
    /// Of `facing` and `facing_away`: since when the eyes can't tell any more whether it is still so (contract 0.509).
    /// It stays with somebody who left the picture unseen. Gone once they can tell again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unsure_us: Option<u64>,
    /// Of the same two: since when the eyes can tell it again, after they couldn't (contract 0.509). As late as `since_us` if
    /// it was the first thing they saw then: nobody saw them turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again_us: Option<u64>,
    /// What it is about: a line for `heard` and `judged`, an ask for `said` and `outcome`, else as
    /// on `world/events`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#ref: Option<String>,
    /// Whose face it is about: of a line heard, and of what is told of one in view. It is written as
    /// it is told and stays so, since `ref` may be the first id of somebody who has another by now
    /// (contract 0.284).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<HappenedFace>,
    /// The numbers of those who were here before and whom that face is plainly not, by the eyes' prints of both (contract
    /// 0.504). A number that isn't here says nothing: the eyes couldn't tell. It may come after the entry was told.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unlike: Vec<u64>,
    /// Beside `face`, of what is told of one in view: whose face it was then, by memory's id (contract 0.478). Absent
    /// when the eyes didn't know them, and once memory forgot. A line heard has its own (`heard.person`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    /// Given exactly with `heard`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<HappenedLine>,
    /// Given exactly with `judged`: `pai-mind`'s last word on a line told before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judged: Option<Called>,
    /// Beside heard.called or its later judged entry, from the same verdict (0.425).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_to: Option<crate::SaidTo>,
    /// Whether the line was for the lamp, beside heard.called or its later judged entry, from the same verdict
    /// (`CallVerdict::to_the_lamp`). `called.open` alone doesn't say it: a stop is for the lamp and opens nothing.
    /// A reader asks [`WorldHappened::to_the_lamp`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_the_lamp: Option<bool>,
    /// Beside the same two, from the same verdict: what else it said of the line (contract 0.588). Absent when it said none of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call: Option<HappenedCall>,
    /// Given exactly with `said`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<HappenedSaid>,
    /// Given exactly with `sign`: what the ring showed over its light, and how it looked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign: Option<HappenedSign>,
    /// Given exactly with `outcome`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub went: Option<HappenedAct>,
    /// Given exactly with `put_right`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rights: Option<PutsRight>,
    /// Given exactly with `turned`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned: Option<FactTurned>,
    /// With `touch`: what the contact was that is over, from `since_us` till `at_us` (contract 0.572). An entry without it is an older
    /// `pai-world`'s, which told of a contact as it began and again as it became a stroke or a hold.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub touched: Option<HappenedTouch>,
    /// Given exactly with `found` (contract 0.584): it happened between `since_us`, when the lamp had last looked there, and `at_us`, when the
    /// picture was taken that shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<HappenedFind>,
}

/// What a look of the lamp's own found to be another in a place it had looked at before. A model wrote it by two pictures, and it may be wrong: what
/// the senses say of it stands beside it as facts, and whoever tells it on tells those too.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HappenedFind {
    /// The look's own words.
    pub what: String,
    /// A thing came, is gone, lies somewhere else, or is open, lit or done now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub thing: bool,
    /// Somebody came into the picture or went out of it. Neither: what somebody there does now.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub who: bool,
    /// By the eyes and ears nobody was there in between.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nobody_between: bool,
    /// Of `who`: the eyes saw nobody come or go.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unseen: bool,
    /// Of `who`: a second picture showed them too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub twice: bool,
}

impl HappenedFind {
    pub fn check(&self) -> Result<(), Invalid> {
        if self.what.trim().is_empty() || self.what.len() > crate::ThoughtStep::TEXT_MOST {
            return invalid("found.what: some words, and no more than a step's answer".into());
        }
        if !self.who && (self.unseen || self.twice) {
            return invalid("unseen and twice are of somebody who came or left".into());
        }
        Ok(())
    }
}

/// One find of a look, once, as it is made (`look/found`, contract 0.584). `pai-world` alone reads it and makes it an entry of `happened`; every
/// other program reads it there. It has the look's words, so it stays on the lamp ([`crate::STAYS_ON_THE_LAMP`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookFound {
    /// When the picture was taken that shows it.
    pub at_us: u64,
    /// When the lamp had last looked there.
    pub since_us: u64,
    #[serde(flatten)]
    pub find: HappenedFind,
    /// The newest forget known as the look was asked ([`crate::ThoughtStep::forgot_us`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
}

impl LookFound {
    pub const TYPE: &str = "pai_msgs/LookFound";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "look/found";
    /// The program that thinks.
    pub const WRITERS: &[pai_bus::Writer] = crate::ThoughtStep::WRITERS;

    pub fn declaration() -> pai_bus::Declaration {
        pai_bus::Declaration::new(Self::TYPE, Self::VERSION, pai_bus::Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.at_us == 0 || self.since_us > self.at_us {
            return invalid("at_us is 0 or before since_us".into());
        }
        self.find.check()
    }
}

/// What the settled verdict on a line says beside whether it opened a talk, as `call/verdict` has it (contract 0.588).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HappenedCall {
    /// A stop and a "wait" are for the lamp and open nothing: by this one tells them apart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<crate::CallKind>,
    /// The judge confirmed the lamp's name in its words.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub name_confirmed: bool,
    /// When the line ended: the time of a stop asked in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_us: Option<u64>,
}

impl HappenedCall {
    pub fn of(verdict: &crate::CallVerdict) -> Option<Self> {
        let said = Self {
            kind: verdict.kind,
            name_confirmed: verdict.name_confirmed,
            ended_us: verdict.ended_us,
        };
        (said != Self::default()).then_some(said)
    }
}

/// A hand on the lamp that is off again, or a button that was let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HappenedTouch {
    pub source: crate::TouchSource,
    /// What it was: the last that `controls/touch` told of it.
    pub gesture: crate::TouchGesture,
    /// The hand patted the head (`controls/pet`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub patted: bool,
    /// The pads stopped being read in the middle: it lasted till `at_us` at least, and nobody knows how much longer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lost: bool,
}

/// What is known by now of an entry that was told before (contract 0.571). That entry says it from now on as well, under its
/// old number; this one has a number of its own, so that whoever took the old one learns of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PutsRight {
    /// The entry's number. It may have gone from the list since.
    pub n: u64,
    pub what: PutRightWhat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PutRightWhat {
    /// Whoever came is somebody who was here before, by their name or the eyes' print.
    SameAsBefore,
    /// They were told as somebody who was here before, and are not that one.
    NotTheOneBefore,
    /// They are plainly not one or more of those who were here before (`unlike` has which), where nothing had been said of it. Whoever
    /// comes back after somebody else is that too, so it is no word for somebody new.
    SomebodyElse,
    /// Who said the line, or that nobody in view did, where it couldn't be told.
    WhoSaidIt,
    /// Who said the line was told otherwise.
    NotWhoSaidIt,
    /// The line was read a second time, and better: the entry has its new words, or none (contract 0.585).
    ItsWords,
    /// What the talk made of the line was told otherwise: answered, and then cut off before a word of it was heard (`became`, contract 0.592).
    WhatBecame,
}

impl PutRightWhat {
    /// Whether what was told before wasn't so. Else there is only more to it.
    pub fn was_told_otherwise(self) -> bool {
        matches!(
            self,
            Self::SameAsBefore | Self::NotTheOneBefore | Self::NotWhoSaidIt | Self::WhatBecame
        )
    }

    /// Of a line, and not of a face.
    pub fn is_of_a_line(self) -> bool {
        matches!(
            self,
            Self::WhoSaidIt | Self::NotWhoSaidIt | Self::ItsWords | Self::WhatBecame
        )
    }
}

/// A fact that turned, and how it stands now (contract 0.571).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactTurned {
    pub fact: WorldFact,
    /// Whether it is so now. Of what somebody was seen at, always.
    pub so: bool,
}

/// The facts that hold still on a lamp, by its own record, and that no other kind of entry tells. A dark picture is none: a
/// film on a screen turned it 32 times in 14 minutes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorldFact {
    /// Music plays in the room.
    Music,
    /// Somebody here is in need.
    InNeed,
    /// The lamp's own account is signed out.
    SignedOut,
    /// The ears can't make out sounds, though nobody shut them.
    CannotHear,
    /// Somebody at the desk was seen drinking.
    Drank,
    Ate,
    Yawned,
    Stretched,
    Celebrated,
}

impl WorldFact {
    /// What somebody did or said shows in it: it goes with a forget, as their words do.
    pub fn is_of_somebody(self) -> bool {
        self.is_seen_at() || self == Self::InNeed
    }

    /// Something somebody was seen at: it has happened, and is never over.
    pub fn is_seen_at(self) -> bool {
        matches!(
            self,
            Self::Drank | Self::Ate | Self::Yawned | Self::Stretched | Self::Celebrated
        )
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
    /// Whether the eyes saw who said it: `unseen` is one of its answers. Absent while they looked and can't tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen_by: Option<crate::SpeakerSeen>,
    /// With `nobody_in_view`: the numbers (`people[].face.n`) of the faces that were there while it was said, and didn't say it.
    /// So whose voice it resembles is no proof that it was one of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_by: Vec<u64>,
    /// Someone was turned to the lamp as it was said.
    pub faced: bool,
    /// Whether it was for the lamp, when `pai-mind` had settled it by then. Absent, it comes later
    /// as `judged`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub called: Option<Called>,
    /// By what the ears themselves took it for a call, whatever the mind has made of it since ([`HearingLine::called`], contract
    /// 0.589). Absent where they heard none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub called_by: Option<crate::CalledWhy>,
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
    /// Before anybody had settled whom it was for, it was taken as a call, a stop or a "wait" (contract 0.587): who waits for the lamp waits from
    /// then on. The settled word may be another, and counts from when it is there. It may come after the entry was told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub early: Option<crate::CallKind>,
    /// From here on as `hearing/line` said it, so that whoever takes the line from here needs no second source
    /// (contract 0.589): [`HearingLine::person_sure`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_sure: Option<u8>,
    /// [`HearingLine::harm`]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub harm: bool,
    /// [`HearingLine::cut_answer`]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut_answer: bool,
    /// [`HearingLine::voices`]
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voices: Vec<crate::VoiceOf>,
    /// [`HearingLine::words_before_name`]
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub words_before_name: bool,
    /// How its second reading stands, changed here as that ends, also where it brought no other words ([`HearingLine::again`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again: Option<crate::ReadAgain>,
    /// [`HearingLine::language`]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// [`HearingLine::other_reading`]: it goes as `words` go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_reading: Option<crate::OtherReading>,
    /// [`HearingLine::first_words`]: they go as `words` go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_words: Option<String>,
    /// What the talk made of it, once it has (contract 0.592).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub became: Option<crate::LineBecame>,
}

/// What the lamp said, as `voice/line` said it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HappenedSaid {
    /// Empty for care and for private reads. Neither leaves its words here.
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
    /// Where the words came from, as `voice/line` said it (contract 0.592). Absent from an older `pai-world`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<crate::LineSource>,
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
    /// As the outcome said it (contract 0.592).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<crate::OutcomeFrom>,
    /// How the ring looked for it, where it was a sign of the ring's (contract 0.487), by the program that drew it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looks: Option<crate::SignLooks>,
}

/// A sign the ring showed (contract 0.487). From when to when is the entry's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HappenedSign {
    pub what: crate::SignWhat,
    pub looks: crate::SignLooks,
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
            from: outcome.from,
            looks: None,
        }
    }
}

impl WorldHappened {
    /// The most entries kept beside the finds ([`Self::FOUND_KEPT`]): a reader that starts again catches up from them.
    pub const ENTRIES_MOST: usize = 64;
    /// The most bytes of words kept, the newest entry's always.
    pub const WORDS_MOST: usize = 32 * 1024;
    /// The newest finds stay whatever else comes, as many as one thought is told: what is gone from the desk is asked about minutes later.
    pub const FOUND_KEPT: usize = 12;
    pub const UNHEARD_KEPT: usize = 8;

    /// How far back the list tells what happened, by its oldest entry: what isn't there and is older had its time. A find stays longer than the
    /// others ([`Self::FOUND_KEPT`]), so one in front says nothing of what left behind it.
    pub fn reaches_back_to(&self) -> Option<&Happened> {
        self.entries.iter().find(|entry| entry.found.is_none())
    }

    /// Whether the line of `entry` was for the lamp, by the last word on it, which may stand in an entry of its own.
    /// None while nobody has said. A line that opened nothing, from a `pai-world` that didn't say more, may have been a
    /// stop, and is none too, unless it says whom else it was for.
    pub fn to_the_lamp(&self, entry: &Happened) -> Option<bool> {
        let later = (self.entries.iter().rev())
            .find(|one| one.judged.is_some() && one.r#ref.is_some() && one.r#ref == entry.r#ref);
        let (called, by) = match later {
            Some(later) => (later.judged?, later),
            None => (entry.heard.as_ref()?.called?, entry),
        };
        (by.to_the_lamp)
            .or(called.open.then_some(true))
            .or(by.said_to.map(|_| false))
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.entries.len() > Self::ENTRIES_MOST + Self::FOUND_KEPT {
            return invalid(format!(
                "at most {} entries, and the finds",
                Self::ENTRIES_MOST
            ));
        }
        if self.entries.windows(2).any(|two| two[0].n >= two[1].n) {
            return invalid("the numbers don't grow".into());
        }
        if self.entries.last().is_some_and(|last| last.n > self.n) {
            return invalid("n is the last number given".into());
        }
        if self.taken_back.len() > Self::ENTRIES_MOST + Self::FOUND_KEPT {
            return invalid("at most as many taken back as the list has places".into());
        }
        if (self.taken_back.iter())
            .any(|n| *n > self.n || self.entries.iter().any(|one| one.n == *n))
        {
            return invalid("taken_back has an entry's number that is none any more".into());
        }
        if self.unheard.len() > Self::UNHEARD_KEPT {
            return invalid(format!("at most {} unheard", Self::UNHEARD_KEPT));
        }
        if self
            .unheard
            .iter()
            .any(|one| one.said.as_ref().is_none_or(|said| said.ended.is_none()))
        {
            return invalid("unheard is of words that were cut".into());
        }
        self.entries.iter().try_for_each(Happened::check)
    }
}

/// Who said a line, in the three answers there are. It is asked by this alone ([`HappenedLine::said_by`]): a missing face is no
/// "nobody", and `unseen: false` is no "seen" (`docs/three-answers.md`).
///
/// An entry may change after it was told, under its own number: [`Self::Somebody`] stays, the other two may still change, also
/// into each other. A number tells which entries are new, and never that an old one is as it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaidBy<'a> {
    /// The eyes saw them say it: their passing id then, and memory's id where they were known.
    Somebody {
        face: &'a str,
        person: Option<&'a str>,
    },
    /// The eyes looked all through it, and nobody in view said it.
    NobodyInView,
    /// They didn't look all through it, or looked and can't tell, or nothing is known yet.
    CantTell,
}

impl<'a> SaidBy<'a> {
    pub(crate) fn of(
        face: Option<&'a str>,
        person: Option<&'a str>,
        seen_by: Option<crate::SpeakerSeen>,
    ) -> Self {
        match (face, seen_by) {
            (Some(face), _) => Self::Somebody { face, person },
            (None, Some(crate::SpeakerSeen::NobodyInView)) => Self::NobodyInView,
            (None, _) => Self::CantTell,
        }
    }
}

impl HappenedLine {
    /// What `hearing/line` says of a line that is over, and nothing the world adds. A field somebody adds to the line doesn't
    /// build here until it has a place in the list, or a reason to have none.
    pub fn of(line: &HearingLine) -> Self {
        let HearingLine {
            // The entry's own: `ref`, `since_us`.
            line: _,
            r#final: _,
            start_us: _,
            called: heard_as,
            seen_by,
            not_by,
            who,
            face,
            faced,
            words,
            // Of a line still open alone ([`HearingLine::check`]).
            until_us: _,
            name_in_line: _,
            since_name: _,
            another_voice: _,
            words_before_name,
            sound,
            voices,
            person_sure,
            opened,
            care,
            harm,
            cut_answer,
            words_unknown,
            again,
            language,
            other_reading,
            first_words,
            // Of the sound its words were read from, for who compares it with what the lamp said just then.
            read_from_us: _,
        } = line.clone();
        Self {
            words,
            who,
            face,
            person: None,
            unseen: false,
            seen_by,
            not_by,
            faced,
            called: None,
            called_by: heard_as.why,
            opened,
            sound,
            care,
            words_unknown,
            // The judge's, and so the world's.
            became: None,
            early: None,
            person_sure,
            harm,
            cut_answer,
            voices,
            words_before_name,
            again,
            language,
            other_reading,
            first_words,
        }
    }

    /// The line was read a second time: these are the words that count, and all that goes with them. Who said it, when, and
    /// how it sounded stay.
    pub fn read_again(&mut self, line: &HearingLine) {
        let new = Self::of(line);
        self.words = new.words;
        self.words_unknown = new.words_unknown;
        self.words_before_name = new.words_before_name;
        self.language = new.language;
        self.other_reading = new.other_reading;
        self.first_words = new.first_words;
        self.again = new.again;
        self.voices = new.voices;
        self.sound = new.sound.or(self.sound);
        self.person_sure = new.person_sure.or(self.person_sure);
        self.care |= new.care;
        self.harm |= new.harm;
        self.cut_answer |= new.cut_answer;
    }

    /// Who said it, as far as the eyes saw. `unseen` is the word of an older `pai-world`.
    pub fn said_by(&self) -> SaidBy<'_> {
        let older = self.unseen.then_some(crate::SpeakerSeen::NobodyInView);
        SaidBy::of(
            self.face.as_deref(),
            self.person.as_deref(),
            self.seen_by.or(older),
        )
    }
}

impl Happened {
    /// The line of this entry as `hearing/line` said it, with what the world knows of who said it. `called` is the ears' word, never
    /// the mind's verdict on it.
    pub fn line(&self) -> Option<HearingLine> {
        let heard = self.heard.clone()?;
        Some(HearingLine {
            line: self.r#ref.clone()?,
            r#final: true,
            called: Called {
                open: heard.called_by.is_some(),
                why: heard.called_by,
            },
            who: heard.who,
            face: heard.face,
            seen_by: heard.seen_by,
            not_by: heard.not_by,
            faced: heard.faced,
            start_us: self.since_us,
            words: heard.words,
            until_us: None,
            words_before_name: heard.words_before_name,
            name_in_line: None,
            since_name: false,
            another_voice: false,
            sound: heard.sound,
            voices: heard.voices,
            person_sure: heard.person_sure,
            opened: heard.opened,
            care: heard.care,
            harm: heard.harm,
            cut_answer: heard.cut_answer,
            words_unknown: heard.words_unknown,
            again: heard.again,
            language: heard.language,
            other_reading: heard.other_reading,
            first_words: heard.first_words,
            read_from_us: None,
        })
    }

    /// What somebody at the desk was seen at, which goes with their yes to see it: also a find that is of no thing and of nobody who came or left.
    pub fn is_of_doing(&self) -> bool {
        self.turned.is_some_and(|turned| turned.fact.is_seen_at())
            || (self.found.as_ref()).is_some_and(|found| !found.thing && !found.who)
    }

    /// The bytes of words in it.
    pub fn words(&self) -> usize {
        let heard = self.heard.as_ref().map_or(0, |line| {
            let other = line.other_reading.as_ref().map(|other| &other.words);
            [line.words.as_ref(), line.first_words.as_ref(), other]
                .into_iter()
                .flatten()
                .map(String::len)
                .sum()
        });
        heard
            + self.said.as_ref().map_or(0, |said| said.text.len())
            + self.found.as_ref().map_or(0, |found| found.what.len())
    }

    pub fn check(&self) -> Result<(), Invalid> {
        use WorldEventKind as K;
        if self.n == 0 || self.at_us == 0 {
            return invalid("n or at_us is 0".into());
        }
        if self.since_us > self.at_us {
            return invalid("since_us is after at_us".into());
        }
        for (name, given) in [("unsure_us", self.unsure_us), ("again_us", self.again_us)] {
            if let Some(us) = given
                && (!matches!(self.kind, K::Facing | K::FacingAway) || us < self.since_us)
            {
                return invalid(format!("{name} is of a turn, and comes after it"));
            }
        }
        if self.kind.is_speech_edge() {
            return invalid(format!("{:?} is how a line was spoken", self.kind));
        }
        for (kind, given) in [
            (K::Heard, self.heard.is_some()),
            (K::Judged, self.judged.is_some()),
            (K::Said, self.said.is_some()),
            (K::Outcome, self.went.is_some()),
            (K::Sign, self.sign.is_some()),
            (K::PutRight, self.rights.is_some()),
            (K::Turned, self.turned.is_some()),
            (K::Found, self.found.is_some()),
        ] {
            if given != (self.kind == kind) {
                return invalid(format!("{kind:?} and what it carries go together"));
            }
        }
        if self.touched.is_some() && self.kind != K::Touch {
            return invalid("touched is what a touch was".into());
        }
        if let Some(found) = &self.found {
            found.check()?;
        }
        if let Some(rights) = &self.rights
            && (rights.n == 0 || rights.n >= self.n || self.r#ref.is_some())
        {
            return invalid("it puts right an entry before it, named by its number alone".into());
        }
        if self
            .turned
            .is_some_and(|turned| turned.fact.is_seen_at() && !turned.so)
        {
            return invalid("what somebody was seen at is never over".into());
        }
        if let Some(person) = &self.person
            && (self.face.is_none() || self.heard.is_some() || !crate::known::is_person_id(person))
        {
            return invalid("person is memory's id for the face it is about".into());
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
            if !line.not_by.is_empty() && line.said_by() != SaidBy::NobodyInView {
                return invalid("heard.not_by is a line's that no face in view said".into());
            }
            let words = [&line.words, &line.first_words];
            if words
                .into_iter()
                .flatten()
                .any(|words| words.trim().is_empty() || words.len() > HearingLine::WORDS_MOST)
            {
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
        if let Some(for_it) = self.to_the_lamp {
            let called = (self.judged).or_else(|| self.heard.as_ref()?.called);
            if called.is_none_or(|called| called.open && !for_it)
                || for_it && self.said_to.is_some()
            {
                return invalid("to_the_lamp goes with a judgment, and says what it says".into());
            }
        }
        if let Some(called) = &self.judged {
            called.check()?;
        }
        if self.call.is_some()
            && (self.judged)
                .or_else(|| self.heard.as_ref()?.called)
                .is_none()
        {
            return invalid("call goes with a judgment".into());
        }
        if let Some(said) = &self.said {
            if said.ended.is_some() && !said.cut {
                return invalid("ended says how it was cut".into());
            }
            if said.withheld == Some(crate::memory_record::Withheld::PrivateRead) {
                if !said.text.is_empty() || said.by != LineBy::Skill || said.app.is_none() {
                    return invalid("a private read names its skill and has no text".into());
                }
            } else if said.text.trim().is_empty() && said.own != Some(OwnLine::Care) {
                return invalid("only care and private reads have no text".into());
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
