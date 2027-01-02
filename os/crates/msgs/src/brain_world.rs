//! Brain v3's world (`docs/brain-v3-contract.md`): what `world/state`
//! gains, the world's events, the learning's notes and the gate's two
//! kept states. Nothing publishes them yet.
//!
//! `world/state` keeps today's [`WorldState`] as it is: the contract's
//! fields travel beside it in the same message, under the same type, as
//! [`WorldView`] writes them. A reader of today's state reads a view as
//! one and passes over the fields it does not know; a reader of the view
//! reads today's state with every addition absent.
use crate::brain_v3::{
    Actor, AskedStand, Stand, TurnState, Went, check_code, check_id, check_name, check_unit,
};
use crate::{
    AirFeel, FamiliarLevel, Invalid, Light, MusicStyle, PatternKind, TouchGesture, WorldState,
    invalid,
};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Of a face somebody added from a photo: whether its person was asked if it may be kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhotoAsk {
    ToAsk,
    /// Asked, and they haven't said yes or no.
    Asked,
}

/// One person the world view holds: states, and memory's id for one the eyes know, never a name. What they are
/// doing (`humans/doing_now`) is not here (contract 0.3): it stays on the
/// lamp, away from skills and the bridge, until the vision owner says how it
/// may reach the mind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldPerson {
    /// The eyes' track id for the face, or the hearing's for a voice not
    /// seen.
    pub track: String,
    /// The passing ids their face has had, newest last (contract 0.139): a
    /// face the eyes lost and found again has another. So a reader that has
    /// an id, as `hearing/line`'s `face`, finds whose it was, wherever they
    /// stand by then. An id in no list is a face no longer held.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<String>,
    /// Their very face (contract 0.270), whoever `track` and `ids` take them for: those go on by
    /// the time alone too, for whoever comes just after one was lost. What is written down of a
    /// person goes by this. It stays on the lamp, and no skill or model is given it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<WorldFace>,
    /// Memory's id for them (contract 0.159; [`crate::known::is_person_id`]), while the eyes know
    /// whose this face is: what `memory/people/<person>` is told by ([`crate::person_topic`]).
    /// Never a name. It stays on the lamp, and no skill or model is given it. None is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    /// The eyes recognise them.
    pub known: bool,
    /// How familiar, while known and counted (`humans/familiar`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub familiar: Option<FamiliarLevel>,
    /// Within reach of the lamp.
    pub near: bool,
    /// Seen turned to the lamp. False too while the eyes can't tell: [`Self::turned`] has the three answers.
    pub facing: bool,
    /// Which way they were seen turned. Absent while the eyes can't tell: a face too small, cut by the picture's side, or
    /// turned so that its marks can't be read (`docs/three-answers.md`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turned: Option<SeenTurned>,
    /// Since when the eyes can tell that again, after they couldn't (contract 0.509). Absent while they can't, and if they always
    /// could.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub again_us: Option<u64>,
    /// Since when their face has been turned to the lamp, by their head ([`crate::Face::is_toward`]): until that turns
    /// away for more than a bad look. `facing` goes by their eyes and says in turn yes and no of somebody at a screen. Absent while it is turned
    /// away, and until the eyes could tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toward_us: Option<u64>,
    /// Talking now.
    pub speaking: bool,
    /// How long they have been there, in seconds.
    pub here_s: u32,
    /// How long they had been out of the lamp's view before that, in seconds (contract 0.245):
    /// only of one the eyes know, who was here before since `pai-world` began. None is not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away_s: Option<u32>,
    /// Somebody added their face from a photo, and they have not said yet whether it may be kept:
    /// whether the lamp has asked them. Never the name it was added under. It stays on the lamp, and
    /// no skill is given it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<PhotoAsk>,
    /// This stay of theirs, by a name of its own (contract 0.481). It stays on the lamp, and no skill or model is given
    /// it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visit: Option<WorldVisit>,
}

impl WorldPerson {
    /// Which way they were seen turned. An older `pai-world` says `facing` alone: its yes was seen, its no may not have been.
    pub fn seen_turned(&self) -> Option<SeenTurned> {
        self.turned.or(self.facing.then_some(SeenTurned::To))
    }
}

/// Which way somebody was seen turned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeenTurned {
    /// To the lamp.
    To,
    Away,
}

/// Whether the eyes saw who said a line. Not known, or not known yet, is no answer of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeakerSeen {
    /// The one with the line's `face`.
    Face,
    /// They looked all through it, and nobody in view said it.
    NobodyInView,
    /// They were shut, or didn't look all through it.
    NotLooked,
}

/// One stay of one person at the lamp: a hello is for that, and for no other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldVisit {
    /// `visit-<when they came>-<the passing id they came with>`. The same through a look aside, a face lost and found again under another
    /// passing id, and once the eyes know who it is; another once they come back after having been away.
    pub id: String,
    /// The lamp has said something since they came, and it was heard.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spoken: bool,
}

impl WorldVisit {
    /// The visits in `world` in which the lamp has said nothing yet: whoever asks to speak now may be saying hello.
    pub fn without_a_word(world: &serde_json::Value) -> Vec<String> {
        let people = world["people"].as_array();
        (people.into_iter().flatten())
            .filter(|one| one["visit"]["spoken"] != true)
            .filter_map(|one| one["visit"]["id"].as_str())
            .map(str::to_owned)
            .collect()
    }
}

/// One face, for as long as the eyes hold it: by their word alone, never by a guess.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldFace {
    /// Its number, never given to another face, also not once the eyes begin again.
    pub n: u64,
    /// The passing ids it has had since the eyes began, newest last.
    pub ids: Vec<String>,
    /// The numbers it had when it was here before, by the eyes' print of it alone, the oldest first (contract 0.483): who asked
    /// something, went and is back. Never by place or time. A print can be wrongly alike, so nothing that is written down of a
    /// person goes by this: that goes by `n`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub was: Vec<u64>,
}

/// An act under way, as `pai-world` holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfDoing {
    pub who: Actor,
    pub what: String,
    pub since_us: u64,
    /// Of an act of the library's: the line, touch or app's ask in which a person asked for it. Absent:
    /// the lamp's own idea, or one marked in its words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<String>,
}

/// One of the lamp's own last acts, with its outcome's ids (contract 0.1):
/// something owed is confirmed from the kept state as well as from the
/// `act/progress` event, so a lost event never makes the lamp say it
/// twice, or not at all.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastAct {
    /// The outcome's ask id.
    pub ask: String,
    /// The outcome's cause: for something owed, the impulse's id. Written
    /// as null when there is none, as `pai-world` writes it.
    #[serde(default)]
    pub cause: Option<String>,
    pub act: String,
    pub outcome: Went,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Who cut it or came before it, and which ask of theirs, as its outcome
    /// says (contract 0.115); absent when it doesn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_ask: Option<String>,
    /// How many letters of its words were heard, as the voice says at its end; absent for anything else. 0 is a sound alone:
    /// a timer that rang while they were on the phone (contract 0.538).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<u32>,
}

/// The lamp's posture, as `body/posture` last said it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfPosture {
    pub stand: Stand,
    /// From folded (0) to standing (100), in percent.
    pub share: u8,
    /// When `stand` became what it is, on the host's monotonic clock, as
    /// `body/posture` said it (contract 0.82); 0 when it didn't.
    #[serde(default)]
    pub since_us: u64,
    /// The stand a person asked, which the body holds in place of its own,
    /// or null (contract 0.82).
    #[serde(default)]
    pub asked: Option<AskedStand>,
    /// A hand left it where it is, as `body/posture` said it (contract 0.82).
    #[serde(default)]
    pub by_hand: bool,
    /// It can't get up or move by itself and waits for somebody's help (contract 0.355). What for, the
    /// body says in `self.unwell`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waits_for_hand: bool,
}

/// Whether a hand is pushing the lamp, as `body/hand` last said it from
/// `pai-body` (contract 0.10). `since_us` is when it began to be so, on the
/// host's monotonic clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHand {
    pub pushed: bool,
    pub since_us: u64,
}

/// One of the lamp's motors, as `body/motors` last said it (contract 0.144).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfMotor {
    pub name: String,
    pub temperature_c: u8,
    /// What it read when the lamp last stood up or folded; null when that isn't known.
    #[serde(default)]
    pub was_c: Option<u8>,
}

/// How the lamp's motors are (`self.motors`, contract 0.144).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfMotors {
    pub motors: Vec<SelfMotor>,
    /// The body sits down by itself once any motor reads this.
    pub folds_at_c: u8,
}

/// A part of the lamp that isn't well (`self.unwell`, contract 0.321), as `robot/health` said it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfUnwell {
    /// The part, as it names itself on `diagnostics`.
    pub part: String,
    /// `warn` for one that works, though something is off; any other for one that doesn't.
    pub level: crate::Level,
    /// What is the matter, in the part's own words or `pai-health`'s for one that says nothing.
    pub says: String,
    /// Since when, on the host's monotonic clock.
    pub since_us: u64,
}

/// Whether all of the lamp works (`self.condition`, contract 0.614), in the one word that a skill's `[seen]` is held against. Which part, and what is the
/// matter with it, `self.unwell` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelfCondition {
    /// Each part works, though one may not work as it should.
    Well,
    /// A part doesn't work, or has stopped answering.
    Failed,
}

/// Whom the lamp's light burns for (`self.light_for`, contract 0.614).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightFor {
    Somebody,
    /// Nobody is at the lamp, by [`WorldHere::someone`].
    Nobody,
}

/// Something the lamp is waiting on: an impulse held, an answer from the
/// mind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    pub kind: String,
    pub since_us: u64,
}

/// Live facts for the phone and the first conversation. None of these are
/// saved in the record of what the lamp has met.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstStart {
    pub hearing: FirstHearing,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update: Option<FirstUpdatePhase>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirstHearing {
    Starting,
    Slide,
    Muted,
    Listening,
}

/// The active phases of `update/status`. A check alone promises no installation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirstUpdatePhase {
    Checking,
    Fetching,
    Switching,
    Watching,
    Restoring,
}

/// The lamp itself (`self` on the wire).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldSelf {
    /// The acts under way.
    #[serde(default)]
    pub doing: Vec<SelfDoing>,
    /// Its last acts, newest last, at most 8: each one that began.
    #[serde(default)]
    pub last: Vec<LastAct>,
    /// The last asks that never began (`dropped`), newest last, at most 8,
    /// each with why (contract 0.115): kept apart, so however many are passed
    /// over, none takes the place of something the lamp did.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passed: Vec<LastAct>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mood: Option<crate::Mood>,
    /// Its health, as a short code (`ok`, `hot`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<String>,
    /// Each part that isn't well, the worst first, at most [`Self::LIST_MOST`]. For the mind alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unwell: Vec<SelfUnwell>,
    /// Whether all of it works (contract 0.614). Absent while nobody says the lamp's health, and while none has failed and one has said nothing yet: that one may
    /// only be starting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub condition: Option<SelfCondition>,
    /// With a part that doesn't work: since when the last of them hasn't, so that a second one is told from the first. Absent when nobody heard it fail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_since_us: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posture: Option<SelfPosture>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<Waiting>,
    /// A hand on the body: absent (null) while the body says nothing fresh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand: Option<SelfHand>,
    /// How its motors are (contract 0.144): absent while the body says nothing fresh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motors: Option<SelfMotors>,
    /// Its light, and whose it is (contract 0.115): absent while `pai-light`
    /// says nothing fresh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<WorldLight>,
    /// Whom that light burns for (contract 0.614). Absent while it is off or a skill's, and while nobody knows whether anybody is there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light_for: Option<LightFor>,
    /// The sign the ring shows over that light now, by the word of the program that draws it (`light/sign`, contract 0.487).
    /// Absent: none, or nobody says. It stays on the lamp, and no skill is given it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign: Option<crate::LightSign>,
    /// The timers and reminders still to come (contract 0.189): absent while `pai-schedule` says
    /// nothing fresh, and with no items when none is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timers: Option<crate::ScheduleNext>,
    /// The work started since the lamp's start, open or ended, how each stands and who asked for it
    /// (contract 0.184): absent until `pai-tasks` has said it, and empty when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks: Option<Vec<crate::TaskWork>>,
    /// Whose numbers those are (`tasks/progress`, contract 0.589). Absent as `tasks` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks_from: Option<TasksFrom>,
    /// What a new lamp has not met yet (`setup/meeting`, contract 0.212): absent once all of it has
    /// happened, and on a lamp set up before it was told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meeting: Option<crate::SetupMeeting>,
    /// It hears, it knows its name, it understands and it speaks, each by a sign of its own (contract 0.442): sound that
    /// goes on behind an open gate, `pai-name` in `robot/health`, `talk/state` and `voice/state`. False until all are there, and while
    /// one is missing: the slide shut, a mute, a part that is gone. Not whether it reaches the internet
    /// (`robot/online`). Absent from an older `pai-world`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready: Option<bool>,
    /// When it was ready for the first time since its ears were last opened, on this boot's clock. Words that began before
    /// that were nobody's to answer: a lamp that said "I'm still starting" hasn't said that it hears. A sign that stands
    /// still for a moment doesn't begin it anew: in the middle of its hello, that would have it say it twice. Absent until it
    /// was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready_us: Option<u64>,
    /// What is true now during setup's first meeting.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_start: Option<FirstStart>,
    /// How far signing a person's computer in has come (contract 0.235): absent while there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sign_in: Option<crate::TaskSignIn>,
    /// Since when the lamp's own account has been signed out (`account/state`, contract 0.343): nothing
    /// that goes over it works, its models among it. Absent while it is signed in, and when nobody says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_out_since_us: Option<u64>,
}

/// The light the lamp shows at rest (`world/state`'s `self.light`, from
/// `light/show` and the ring's own `light/drawn`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldLight {
    #[serde(flatten)]
    pub light: Light,
    /// How it moves, if it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<PatternKind>,
    pub whose: LightOwner,
    /// The skill that asked, by name as a code, when `whose` is `skill`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<String>,
    /// The ask it came of, when that had an id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
    /// The line, touch or app's ask in which a person asked the lamp for it, as `act/turns` says. Absent: nobody is
    /// known to have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_by: Option<String>,
    /// Since when it has been this light for this asker, on the lamp's
    /// monotonic clock; for the person's own, when they asked. Absent when
    /// that was before the lamp started, which isn't known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_us: Option<u64>,
    /// Whether the ring shows it now, as the ring last said in the last few
    /// seconds: not while a talk's face or the mute light is over it.
    pub drawn: bool,
}

/// Who asked for the light that shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightOwner {
    /// The person's own light.
    Person,
    /// The lamp itself, through `pai-act`; `ask` says which act.
    Lamp,
    /// Its feeling (`pai-expression`).
    Mood,
    Skill,
    /// A paired computer.
    Computer,
    /// The app, showing a light before it is chosen.
    App,
    /// Another part of the lamp.
    Part,
}

impl LightOwner {
    /// Whether a claim's `source` is the light's answer to a call, or that the lamp thinks
    /// (`ActRequest::CALLED`), or that it notices someone (`ActRequest::NOTICED`) or starts
    /// at a sound (`ActRequest::STARTLED`), or that work waits for somebody (`ActRequest::WAITS`): a sign over a light,
    /// for as long as a line is said and answered, or a face is new.
    /// `self.light` stays the light under it, which is the one anybody means by the lamp's light.
    pub fn is_a_sign(source: &str) -> bool {
        source == crate::LightRequest::CALLED
            || source.strip_prefix("expression-").is_some_and(|cause| {
                use crate::ActRequest;
                [ActRequest::NOTICED, ActRequest::STARTLED, ActRequest::WAITS].contains(&cause)
            })
    }

    /// Whose a request is, by its claim's `source`. The one place that reads
    /// it: every other part takes `self.light`.
    pub fn of(source: &str) -> Self {
        match source {
            "pai-act"
            | crate::LightRequest::THEIRS
            | crate::LightRequest::OWN
            | crate::LightRequest::SAID => Self::Lamp,
            // The lamp's own agent (`ActRequest::agents`).
            _ if source.starts_with("agent:") => Self::Lamp,
            "cloud" => Self::App,
            _ if source.starts_with("expression") => Self::Mood,
            _ if source.starts_with("skill:") => Self::Skill,
            _ if source.starts_with("control:") => Self::Computer,
            _ => Self::Part,
        }
    }
}

/// Which store the numbers of `self.tasks` belong to, and since when that tasks part runs: an ask from before it that no work
/// names was lost as the part before it ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TasksFrom {
    pub store_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_us: Option<u64>,
    /// Which run of that part said it, as the bus names its publisher: whoever waits for one of its ends asks the bus whether it is
    /// still there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot: Option<String>,
}

impl WorldSelf {
    /// The most last acts held.
    pub const LAST_MOST: usize = 8;
    /// The most acts under way, and things waited on.
    pub const LIST_MOST: usize = 16;
    /// The most bytes of what a part says is the matter: `pai-health`'s own bound.
    pub const SAYS_MOST: usize = 160;

    pub fn check(&self) -> Result<(), Invalid> {
        if self.doing.len() > Self::LIST_MOST || self.waiting.len() > Self::LIST_MOST {
            return invalid(format!(
                "self: at most {} acts under way and things waited on",
                Self::LIST_MOST
            ));
        }
        for act in &self.doing {
            check_name("self.doing.what", &act.what)?;
        }
        for (list, acts) in [("self.last", &self.last), ("self.passed", &self.passed)] {
            if acts.len() > Self::LAST_MOST {
                return invalid(format!(
                    "{list} has {}: at most {}",
                    acts.len(),
                    Self::LAST_MOST
                ));
            }
        }
        if let Some(light) = &self.light {
            light.light.check()?;
            if let Some(skill) = &light.skill {
                check_code("self.light.skill", skill)?;
            }
            if let Some(ask) = &light.ask {
                check_id("self.light.ask", ask)?;
            }
            if let Some(by) = &light.asked_by {
                check_id("self.light.asked_by", by)?;
            }
        }
        for last in self.last.iter().chain(&self.passed) {
            check_id("self.last.ask", &last.ask)?;
            if let Some(cause) = &last.cause {
                check_id("self.last.cause", cause)?;
            }
            check_name("self.last.act", &last.act)?;
            if let Some(why) = &last.why {
                check_code("self.last.why", why)?;
            }
            if let Some(by) = &last.by {
                check_code("self.last.by", by)?;
            }
            if let Some(by_ask) = &last.by_ask {
                check_id("self.last.by_ask", by_ask)?;
            }
        }
        if let Some(mood) = &self.mood {
            mood.check()?;
        }
        if let Some(health) = &self.health {
            check_code("self.health", health)?;
        }
        if self.unwell.len() > Self::LIST_MOST {
            return invalid(format!("self.unwell: at most {}", Self::LIST_MOST));
        }
        for one in &self.unwell {
            check_code("self.unwell.part", &one.part)?;
            if one.says.len() > Self::SAYS_MOST || one.says.contains(char::is_control) {
                return invalid(format!(
                    "self.unwell.says: one line of at most {} bytes",
                    Self::SAYS_MOST
                ));
            }
        }
        if let Some(posture) = &self.posture
            && posture.share > 100
        {
            return invalid(format!("self.posture.share is {}: 0 to 100", posture.share));
        }
        for waiting in &self.waiting {
            check_code("self.waiting.kind", &waiting.kind)?;
        }
        if let Some(timers) = &self.timers {
            timers.check()?;
        }
        Ok(())
    }
}

/// The newest touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldTouch {
    /// What kind, as `controls/touch` names it.
    pub kind: TouchGesture,
    pub ms_ago: u64,
    /// Where (contract 0.371). None from an older `pai-world` alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<crate::TouchSource>,
    /// The hand went to and fro over the head: a pat (`controls/pet`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub patted: bool,
}

impl WorldTouch {
    /// Whether it was a pat on the head: a tap, or a hand that went to and fro. A touch that only began is none yet, and
    /// one that pushes the head never comes to more ([`TouchGesture::Touch`]). A hand that stays may as well hold the
    /// lamp fast, and nothing tells the two apart.
    pub fn a_pat(&self) -> bool {
        self.source == Some(crate::TouchSource::Head)
            && (self.patted || self.kind == TouchGesture::Tap)
    }
}

/// Why the world has no current air reading. Silence alone says nothing about the hardware.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AirUnavailable {
    SensorNotFitted,
    NoReadingNow,
}

/// The air, as `air/state` last said it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldAir {
    pub feel: AirFeel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub co2_ppm: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pm2_5_ug_m3: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dust: Option<crate::AirDust>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pm2_5_times_dust_mark: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside_warm_lamp_base_celsius: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inside_warm_lamp_base_humidity_percent: Option<f32>,
    /// Since when it has felt so (contract 0.326). Absent when nobody heard it turn: it was so when
    /// `pai-world` began to hear of the air, or heard of it again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_us: Option<u64>,
    /// Since when it has been stuffy at all (contract 0.490), while it is stuffy or very stuffy: `since_us` begins anew as it gets worse or
    /// better. Absent when nobody heard that begin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stuffy_since_us: Option<u64>,
    /// Since when it has been dusty (contract 0.613), while `dust` says so. Absent when nobody heard that begin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dusty_since_us: Option<u64>,
}

/// A hold in force, as `gate/hold` and the actors say it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldHold {
    pub scope: String,
    pub why: String,
}

/// Why the lamp attends to a face, in the order that wins
/// (`attention/focus`, `docs/attention-focus.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FocusWhy {
    Called,
    /// They say the line the lamp hears now (contract 0.142).
    Heard,
    Speaking,
    Facing,
    Arrived,
}

/// Who the lamp attends to (`world/state`'s `focus`, from `pai-attention`):
/// the face's track, as `people[].track` has it, never a name, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldFocus {
    pub track: String,
    pub why: FocusWhy,
    /// The line they say now, when the lamp hears one of theirs, as
    /// `hearing/turn` names it. It stays on the lamp ([`WorldView::FOCUS_LINE`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
}

/// Whether someone is at the lamp, seen (`room/presence`), heard saying something to it or felt by
/// their hand on it, held a minute past the last sign: out of the camera's view is not a leaving, and one stay
/// keeps its `since_us` through it.
///
/// A face seen across the room alone is nobody at the lamp (contract 0.539): they have come once they are near it, say
/// something to it or lay a hand on it, and stay so for as long as the eyes see them. Until then they stand in
/// [`WorldView::people`] beside a `someone` that is false.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldHere {
    pub someone: bool,
    /// Since when it has been so, on the host's monotonic clock.
    pub since_us: u64,
    /// With someone here: since when nobody had been, before they came (contract 0.271). Absent
    /// when that isn't known: nobody left since `pai-world` started, or the eyes had stopped looking.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nobody_since_us: Option<u64>,
    /// With someone here: the eyes stopped looking for a while since `since_us`, for longer than a stay is held
    /// (contract 0.454). Somebody was here then and is now; whether they were in between nobody knows.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unwatched: bool,
    /// With someone here: when somebody last said something to the lamp whom the eyes didn't see
    /// saying it, so that they may still be there beside whoever is in view. Absent when nobody did
    /// since someone came.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard_us: Option<u64>,
    /// With someone here: when a hand was last on the lamp with nobody in view, as in a dark room, so
    /// that whoever it was may still be there. Absent when there was none since someone came.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub felt_us: Option<u64>,
    /// With someone here of whom nothing but the lamp's own look has told since they came, no face near it, no voice and no hand on it: when
    /// the picture was taken in which it last saw them ([`crate::NearBy`], contract 0.580), an arm at the keyboard or a back. Stands as long as
    /// that stay, so that a look never takes for a proof of what it sees what another look has said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looked_us: Option<u64>,
    /// With nobody in view: when the eyes last saw somebody. Absent while they see somebody. Told from
    /// their first word of it on: a look away is told so too, and is no leaving.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unseen_since_us: Option<u64>,
    /// With nobody in view, and nobody heard, felt or seen by a look who may still be there (`heard_us`, `felt_us`, `looked_us`):
    /// the last sign of anybody. `someone` goes on for as long as a stay is held, so whoever has to know of
    /// an empty desk goes by this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sign_us: Option<u64>,
    /// With nobody in view, once whoever spoke is no longer taken to be there (then it is `heard_us`): when somebody the eyes
    /// didn't see last said something to the lamp (contract 0.537). It says for how
    /// long nobody has spoken to it, never that somebody may still be there, as `heard_us` does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_heard_us: Option<u64>,
    /// The eyes have looked at the place since they last saw somebody and there is nobody in it
    /// (`RoomPresence::seen_empty`, contract 0.390). `someone` false alone doesn't say so: whoever sleeps
    /// there with their face down is no longer counted, and is there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub seen_empty: bool,
}

/// Where the line a person is saying to the lamp is, as `hearing/turn` says
/// it: absent with no line open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldTurn {
    pub state: TurnState,
    pub since_us: u64,
    /// It is part of a talk with the lamp: begun in one, or the lamp was called in it. A television's
    /// line, or people's among themselves, is open too (contract 0.355).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub of_a_talk: bool,
    /// A talk with the lamp is open without this line too: the lamp thinks of an answer or says it, the time after its
    /// words isn't over, or it was called just now (contract 0.560). `conversation_open` says so for the line's own sake
    /// as well, for as long as it is said: whoever holds a line for a talk goes by this, or each keeps the other open.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub talk_without_it: bool,
}

/// `world/state` with Brain v3's additions: today's [`WorldState`], and
/// beside it the people, whether someone is here, their line, the lamp itself, the touch, the air
/// and the holds, each absent until `pai-world` fills it. The same topic,
/// type and declaration as [`WorldState`]. The words are in `happened`, `signals.line` and `signals.steps` alone, which
/// stay on the lamp, as `signals` does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldView {
    #[serde(flatten)]
    pub state: WorldState,
    /// At most 4.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<WorldPerson>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub here: Option<WorldHere>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<WorldTurn>,
    #[serde(rename = "self", default, skip_serializing_if = "Option::is_none")]
    pub lamp: Option<WorldSelf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub touch: Option<WorldTouch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air: Option<WorldAir>,
    /// Absent whenever there is a reading, and on older publishers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air_unavailable: Option<AirUnavailable>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hold: Vec<WorldHold>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<WorldFocus>,
    /// The room lately: its voices and its music.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<WorldHeard>,
    /// What someone near showed the lamp lately, from `pai-eyes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<WorldSeen>,
    /// What changed lately, in one short line of `pai-world`'s own words, each with how long ago
    /// (contract 0.90): never a word a person said, never a name. Absent when nothing did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub news: Option<String>,
    /// For how many whole seconds the eyes have looked without a stop (contracts 0.115, 0.454), absent
    /// while they don't: an age that is
    /// absent hasn't happened in that time, which after a start is not "never".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watching_s: Option<u64>,
    /// The time zone the lamp is in (`Asia/Ho_Chi_Minh`), once a person has given one
    /// (`setup/zone`). Absent before: the image's own zone says nothing of where the lamp is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<String>,
    /// What the senses said, for the programs that act by it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signals: Option<crate::WorldSignals>,
    /// What just happened, with the words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened: Option<crate::WorldHappened>,
    /// Which of its parts are so now (contract 0.600), once it has any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<crate::WorldParts>,
    /// The names of the public fields and groups above whose 0, false or absence only stands in for what is missing
    /// or too old (contract 0.607). Said even when empty, so that a reader tells it from an older writer.
    #[serde(default)]
    pub unknown: Vec<String>,
}

/// The room lately (`world/state`'s `heard`). Ages only: no sound and no words. A laugh and music,
/// from `pai-ears`, are hints beside the words and the frames, never alone (the Dec 22 build,
/// piece 16; contract 0.102).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldHeard {
    /// How long ago a laugh was last heard in the room (`ears/classes`),
    /// at most [`WorldHeard::LAUGH_KEPT_MS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub laughed_ms_ago: Option<u64>,
    /// How long music has been playing in the room, in whole seconds
    /// (`ears/classes`): only while it plays, once it has for
    /// [`WorldHeard::MUSIC_HELD_S`]. Never the lamp's own sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music_playing_s: Option<u64>,
    /// How long ago the music that was told last was heard for the last time (contract 0.471): only once it
    /// is known to have stopped, and until other music is told or the room's sound isn't known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music_stopped_ms_ago: Option<u64>,
    /// Which styles that music sounds most like, likeliest first
    /// (`ears/classes`' `styles`): an order, not a sureness, and there is one
    /// for music that is none of the four too. Its name says so, since a model
    /// reads it as it is. Only while music is told.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub music_style_guess_best_first: Vec<MusicStyle>,
    /// How long ago a person's words were last heard in the room, said to the lamp or not
    /// (contract 0.90). Kept however long the quiet is; absent until someone has spoken since
    /// `pai-world` began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoke_ms_ago: Option<u64>,
    /// How long ago the lamp last heard its name (`name/heard`, contract 0.115). Kept however
    /// long ago; absent until it has been called since `pai-world` began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub called_ms_ago: Option<u64>,
    /// How long ago somebody last said something to the lamp, by `pai-mind`'s last word on each line: with its name or without, seen or
    /// not. Kept however long ago; absent until somebody has since `pai-world` began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_to_it_ms_ago: Option<u64>,
    /// Since when somebody has a part in the talk that is open with the lamp: they called it or said something to it since that talk began, or its
    /// voice answers a line. `conversation_open` is so behind any words of the lamp's, a remark of its own in a room where nobody speaks too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talks_us: Option<u64>,
}

impl WorldHeard {
    /// A laugh is told this long after it.
    pub const LAUGH_KEPT_MS: u64 = 60_000;
    /// Music is told once it has played this long: not a ringtone, nor a
    /// moment of talk that sounded like it.
    pub const MUSIC_HELD_S: u64 = 10;
}

/// A place in the camera's picture, each from 0 to 1 from the top left, in
/// hundredths.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldPlace {
    pub x: f64,
    pub y: f64,
}

/// What the lamp's eyes last saw of someone (`world/state`'s `seen`): a
/// face, and a hand raised to it. Ages, and where a face now gone was last:
/// never who it was, how sure the eyes were or where a hand was.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldSeen {
    /// How long ago the eyes last said a raised hand (`humans/gestures`), at
    /// most [`WorldSeen::HAND_KEPT_MS`]. They say it once it has been held
    /// long enough, and not again while they follow it, so a hand still up
    /// grows old too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raised_hand_ms_ago: Option<u64>,
    /// How long ago a face was last in view (contract 0.115), 0 while one is.
    /// Kept however long ago; absent until one has been seen since
    /// `pai-world` began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face_ms_ago: Option<u64>,
    /// Where in the picture that face was last, its middle, so the lamp can
    /// tell which way they went (contract 0.115). Absent while one is in view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face_at: Option<WorldPlace>,
    /// Whether what its eyes see is dark (contract 0.301). Absent while they don't look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<SeenLight>,
}

/// Whether what the eyes see is dark, by their own word (`eyes/light`'s `dark`), and since when, as
/// far as they saw it turn. It is the picture that is dark, not always the room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenLight {
    pub dark: bool,
    /// When it turned so. Absent when the eyes didn't see it turn: it was so when they began to
    /// look, and nobody knows since when.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_us: Option<u64>,
    /// When it had turned the other way before that. Absent when they didn't see that one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_us: Option<u64>,
}

impl WorldSeen {
    /// A raised hand is told this long after it.
    pub const HAND_KEPT_MS: u64 = 60_000;
}

impl WorldView {
    pub const TYPE: &str = WorldState::TYPE;
    pub const VERSION: u32 = WorldState::VERSION;
    pub const TOPIC: &str = WorldState::TOPIC;
    /// The most people held.
    pub const PEOPLE_MOST: usize = 4;
    /// The most holds.
    pub const HOLDS_MOST: usize = 16;
    /// The longest `news`, in bytes.
    pub const NEWS_MOST: usize = 200;
    /// The field of `self` that stays on the lamp, as a dotted path.
    pub const FELT: &str = "self.mood.felt";
    /// The parts that stay on the lamp whole: the words, and what the senses said.
    pub const HAPPENED: &str = "happened";
    /// Which parts there are: a person's is named by memory's id for them.
    pub const PARTS: &str = "parts";
    /// Memory's id for each of the people ([`WorldPerson::person`]).
    pub const PERSON: &str = "people.person";
    /// Whose very face each one's is (contract 0.270).
    pub const FACE: &str = "people.face";
    /// Whose face somebody added from a photo, and hasn't said whether it may be kept
    /// ([`WorldPerson::photo`]).
    pub const PHOTO: &str = "people.photo";
    /// This stay of theirs, by its name (contract 0.481), as [`Self::PHOTO`] stays on the lamp.
    pub const VISIT: &str = "people.visit";
    /// Since when the eyes can tell again which way they are turned ([`WorldPerson::again_us`]): for the lamp's own judgment.
    pub const AGAIN: &str = "people.again_us";
    /// Since when their face is turned to the lamp ([`WorldPerson::toward_us`]), and when somebody last said something to it
    /// ([`WorldHeard::said_to_it_ms_ago`]): for the lamp's own judgment as well.
    pub const TOWARD: &str = "people.toward_us";
    pub const SAID_TO_IT: &str = "heard.said_to_it_ms_ago";
    /// [`WorldHeard::talks_us`].
    pub const TALKS: &str = "heard.talks_us";
    /// Which line the one attended to says ([`WorldFocus::line`]).
    pub const FOCUS_LINE: &str = "focus.line";
    pub const SIGNALS: &str = "signals";
    /// The timers and reminders still to come (contract 0.189): what people asked for, in their words.
    pub const TIMERS: &str = "self.timers";
    /// The work under way and ended, and who asked for it (contract 0.184).
    pub const TASKS: &str = "self.tasks";
    /// Whose numbers those are goes with them.
    pub const TASKS_FROM: &str = "self.tasks_from";
    /// How far signing a person's computer in has come (contract 0.235).
    pub const SIGN_IN: &str = "self.sign_in";
    /// What is the matter with which of its parts, in words.
    pub const UNWELL: &str = "self.unwell";
    /// The sign the ring shows ([`WorldSelf::sign`]).
    pub const SIGN: &str = "self.sign";
    /// That the lamp's account is signed out (contract 0.343).
    pub const SIGNED_OUT: &str = "self.signed_out_since_us";

    /// A message on `topic` as skills may see it: `world/state` and `schedule/due` without private fields, whoever
    /// has said yes to what. Any other message is passed as it came.
    pub fn for_skills<'a>(topic: &str, payload: &'a [u8]) -> std::borrow::Cow<'a, [u8]> {
        use std::borrow::Cow;
        if topic == crate::ScheduleDue::TOPIC {
            return crate::leaving_the_lamp(topic, payload);
        }
        let private = [
            Self::HAPPENED,
            Self::PARTS,
            Self::SIGNALS,
            Self::PERSON,
            Self::FACE,
            Self::PHOTO,
            Self::VISIT,
            Self::AGAIN,
            Self::TOWARD,
            Self::SAID_TO_IT,
            Self::TALKS,
            Self::FOCUS_LINE,
            Self::TIMERS,
            Self::TASKS,
            Self::TASKS_FROM,
            Self::SIGN_IN,
            Self::UNWELL,
            Self::SIGN,
            Self::SIGNED_OUT,
        ];
        (topic == Self::TOPIC)
            .then(|| crate::without(payload, &private))
            .flatten()
            .map_or(Cow::Borrowed(payload), Cow::Owned)
    }

    /// Today's state, with nothing added.
    pub fn from_state(state: WorldState) -> Self {
        Self {
            state,
            people: Vec::new(),
            here: None,
            turn: None,
            lamp: None,
            touch: None,
            air: None,
            air_unavailable: None,
            hold: Vec::new(),
            focus: None,
            heard: None,
            seen: None,
            news: None,
            watching_s: None,
            zone: None,
            signals: None,
            happened: None,
            parts: None,
            unknown: Vec::new(),
        }
    }

    pub fn declaration() -> Declaration {
        WorldState::declaration()
    }

    pub fn check(&self) -> Result<(), Invalid> {
        self.state.check()?;
        if let Some(parts) = &self.parts {
            parts.check()?;
        }
        if let Some(news) = &self.news
            && (news.is_empty() || news.len() > Self::NEWS_MOST || news.contains('\n'))
        {
            return invalid(format!("news: one line of 1 to {} bytes", Self::NEWS_MOST));
        }
        if self
            .zone
            .as_deref()
            .is_some_and(|zone| !crate::setup_zone::named(zone))
        {
            return invalid("zone: an IANA name".into());
        }
        if self.people.len() > Self::PEOPLE_MOST {
            return invalid(format!(
                "{} people: at most {}",
                self.people.len(),
                Self::PEOPLE_MOST
            ));
        }
        for (at, person) in self.people.iter().enumerate() {
            check_id("people.track", &person.track)?;
            if self.people[..at]
                .iter()
                .any(|before| before.track == person.track)
            {
                return invalid(format!("track {} twice", person.track));
            }
            for id in person.face.iter().flat_map(|face| &face.ids) {
                check_id("people.face.ids", id)?;
            }
            for id in &person.ids {
                check_id("people.ids", id)?;
                if self.people[..at].iter().any(|p| p.ids.contains(id)) {
                    return invalid(format!("face {id} is two people's"));
                }
            }
            if let Some(who) = &person.person
                && !crate::known::is_person_id(who)
            {
                return invalid(format!("track {}: person is not memory's id", person.track));
            }
            if person.familiar.is_some() && !person.known {
                return invalid(format!("track {}: familiar but not known", person.track));
            }
        }
        if let Some(lamp) = &self.lamp {
            lamp.check()?;
        }
        if self.hold.len() > Self::HOLDS_MOST {
            return invalid(format!(
                "{} holds: at most {}",
                self.hold.len(),
                Self::HOLDS_MOST
            ));
        }
        for hold in &self.hold {
            check_code("hold.scope", &hold.scope)?;
            check_code("hold.why", &hold.why)?;
        }
        if let Some(focus) = &self.focus {
            check_id("focus.track", &focus.track)?;
            if let Some(line) = &focus.line {
                check_id("focus.line", line)?;
            }
        }
        if let Some(signals) = &self.signals {
            signals.check()?;
        }
        if let Some(happened) = &self.happened {
            happened.check()?;
        }
        Ok(())
    }
}

/// What happened or changed, as the world saw it. A fact, never what it
/// means for the lamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorldEventKind {
    Arrived,
    Left,
    Paused,
    Touch,
    Outcome,
    /// A hand began to push the body (`body/hand`, contract 0.10).
    HandOn,
    /// The hand let go.
    HandOff,
    /// A face came into view; `ref` is its track, as for the six after it.
    FaceCame,
    FaceGone,
    /// The eyes recognise them.
    Known,
    /// Turned to the lamp.
    Facing,
    FacingAway,
    /// Within reach of the lamp.
    Near,
    MovedBack,
    /// Someone began to talk, to the lamp or not.
    Talking,
    TalkingOver,
    /// A talk with the lamp opened.
    Conversation,
    ConversationOver,
    RoomQuiet,
    RoomBusy,
    /// The air feels different.
    Air,
    TaskBegan,
    TaskEnded,
    Muted,
    Unmuted,
    /// The microphone slide.
    SlideShut,
    SlideOpen,
    QuietHours,
    QuietHoursOver,
    /// The lamp's health is another.
    Health,
    /// A laugh began in the room (`ears/classes`), after none for
    /// a few seconds (the Dec 22 build, piece 16).
    Laughed,
    /// It heard its name (`name/heard`): one each time, also in the middle
    /// of a conversation.
    Called,
    /// A line said by someone turned to the lamp is over (`hearing/line`,
    /// final), whoever it was for; `ref` is the line's id. One heard with
    /// nobody turned to the lamp says nothing here.
    FacedLine,
    /// Someone near raised a hand to the lamp (`humans/gestures`), after none
    /// for a few seconds.
    HandRaised,
    /// A short sound rose suddenly out of the room's quiet (`ears/sudden`: a
    /// knock, a clap, something dropped), after none for a few seconds and
    /// not while a gesture of the lamp's own played.
    SuddenSound,
    /// A line is over, with its words: in `world/state`'s `happened` alone, as the two
    /// after it (contract 0.149).
    Heard,
    /// Whether a line told before was for the lamp.
    Judged,
    /// The lamp said something.
    Said,
    /// A sign of the ring's that is over (contract 0.487), in `happened` alone, with what it was.
    Sign,
    /// What an entry told before is put right or added to (contract 0.571), in `happened` alone, with which one it was.
    PutRight,
    /// A fact of the world's turned that no other kind tells (contract 0.571), in `happened` alone, with which one.
    Turned,
    /// `pai-world` began anew (contract 0.571), in `happened` alone: nobody knows what was between `since_us`, when it last said
    /// how things stood, and `at_us`. The entries before it are from then, without a word and without whoever was there.
    Anew,
    /// A look of the lamp's own found something else in a place than it had last seen there (contract 0.584), in `happened` alone, with what.
    Found,
}

impl WorldEventKind {
    /// How a change is told to a model, in `pai-world`'s own words (`news`, contract 0.90) and in the
    /// talk's list of what happened: never a word a person said. Nothing for the lamp's own doing, and
    /// for what the rest of the picture says better (where a line is, how long since anyone spoke).
    pub fn in_words(self) -> Option<&'static str> {
        Some(match self {
            Self::Arrived => "someone arrived",
            Self::Left => "everyone left",
            Self::Touch => "you were touched",
            Self::HandOn => "a hand took hold of you",
            Self::HandOff => "the hand let go",
            Self::FaceCame => "a face came into view",
            Self::FaceGone => "a face went out of view",
            Self::Known => "you recognised someone",
            Self::Facing => "someone turned to you",
            Self::FacingAway => "someone turned away",
            Self::Near => "someone came close",
            Self::MovedBack => "someone moved back",
            Self::Laughed => "someone laughed",
            Self::HandRaised => "someone raised a hand",
            Self::SuddenSound => "there was a sudden sound",
            Self::Called => "someone said your name",
            Self::Conversation => "a talk with you began",
            Self::ConversationOver => "the talk with you ended",
            Self::RoomQuiet => "the room went quiet",
            Self::RoomBusy => "the room got busy",
            Self::Air => "the air changed",
            Self::TaskEnded => "a task ended",
            Self::Muted => "you were muted",
            Self::Unmuted => "you were unmuted",
            Self::SlideShut => "your slide was shut",
            Self::SlideOpen => "your slide was opened",
            Self::QuietHours => "quiet hours began",
            Self::QuietHoursOver => "quiet hours ended",
            Self::Outcome
            | Self::TaskBegan
            | Self::Paused
            | Self::Talking
            | Self::TalkingOver
            | Self::FacedLine
            | Self::Heard
            | Self::Judged
            | Self::Said
            | Self::Sign
            | Self::PutRight
            | Self::Turned
            | Self::Anew
            | Self::Found
            | Self::Health => return None,
        })
    }

    /// The lamp's own doing, not news from the room: the end of one of its
    /// acts, or a task it began. A thought begun at once on one could act
    /// again and never stop: it is for the next moment. A task's end is
    /// news: its result came.
    pub fn is_the_lamps_own(self) -> bool {
        matches!(self, Self::Outcome | Self::TaskBegan)
    }

    /// Told in `happened` alone, with its words or its judgment.
    pub fn is_of_the_list_alone(self) -> bool {
        matches!(
            self,
            Self::Heard
                | Self::Judged
                | Self::Said
                | Self::Sign
                | Self::PutRight
                | Self::Turned
                | Self::Anew
                | Self::Found
        )
    }

    /// How a line was spoken, which `happened` leaves out: its `heard`
    /// tells the line.
    pub fn is_speech_edge(self) -> bool {
        matches!(
            self,
            Self::Talking | Self::TalkingOver | Self::Paused | Self::FacedLine
        )
    }

    /// Whether the stream starts a step at once on it (the PM's list,
    /// #12464 c7972389981 and c7972805912): someone comes, goes or looks, a
    /// face comes into view or is known (0.245), a touch, its name, a laugh, a hand raised to it,
    /// a sudden sound. All else waits for
    /// the next step, a task's end too: the talker says its news at once.
    /// Any line heard brings several events (`talking`, `paused`,
    /// `conversation` and their ends), and in a room full of talk a step on
    /// each would leave no rhythm: only a line said by someone turned to the
    /// lamp starts one, as their look does (c7973968596).
    pub fn starts_a_step(self) -> bool {
        matches!(
            self,
            Self::Arrived
                | Self::Left
                | Self::FaceCame
                | Self::Known
                | Self::Facing
                | Self::Touch
                | Self::Called
                | Self::Laughed
                | Self::FacedLine
                | Self::HandRaised
                | Self::SuddenSound
        )
    }

    /// Whether the stream starts a step at once on it while the lamp is alone: anything that happens, a line with nobody
    /// turned to it, a hand on its arm, the air, its slide. In an empty room there is no rhythm of talk to keep
    /// ([`Self::starts_a_step`]), and whatever happens there is news. Only its own doing is none.
    pub fn starts_a_step_alone(self) -> bool {
        !self.is_the_lamps_own() && !self.is_of_the_list_alone()
    }

    /// Whether its `ref`, when it has one, names something with an id (a track, a line, an ask) that a step can be
    /// about. A change of the air or the health has its new value there instead (`stuffy`), which is no id.
    pub fn ref_is_an_id(self) -> bool {
        !matches!(self, Self::Air | Self::Health)
    }

    /// Whether it says only that a face came, went or turned: `ref` is its track.
    pub fn is_of_a_face(self) -> bool {
        matches!(
            self,
            Self::FaceCame
                | Self::FaceGone
                | Self::Facing
                | Self::FacingAway
                | Self::Near
                | Self::MovedBack
        )
    }

    /// Whether it says only that somebody is talking, which the lines heard (`hearing/line`) say
    /// themselves, with the words: the stream tells it as it comes, and not again among what has
    /// happened.
    pub fn is_of_a_line(self) -> bool {
        matches!(
            self,
            Self::Talking
                | Self::TalkingOver
                | Self::Paused
                | Self::Conversation
                | Self::ConversationOver
                | Self::Called
                | Self::FacedLine
        )
    }
}

/// Something that happened, or a change in the picture (`world/events`).
/// Each also shows in the kept state, so a lost event costs nothing. Written
/// by `pai-world`; `pai-thought` steps at once on some
/// ([`WorldEventKind::starts_a_step`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldEvent {
    pub kind: WorldEventKind,
    pub at_us: u64,
    /// What it is about: a track, an outcome's ask, or the new value of
    /// `air` (its feel, `stuffy`) or `health` (its code). Written as null
    /// when there is none, as `pai-world` writes it.
    #[serde(default)]
    pub r#ref: Option<String>,
    /// When it began to be so, on the same clock as `at_us` and never after
    /// it (contract 0.115): some changes are told only once they have held a
    /// while, and `left` a minute and more after the last sign of anyone.
    /// Always written by `pai-world`; absent from an older one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_us: Option<u64>,
}

impl WorldEvent {
    pub const TYPE: &str = "pai_msgs/WorldEvent";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "world/events";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.at_us == 0 {
            return invalid("at_us is 0".into());
        }
        if let Some(reference) = &self.r#ref {
            check_id("ref", reference)?;
        }
        if self.since_us.is_some_and(|since| since > self.at_us) {
            return invalid("since_us is after at_us".into());
        }
        if self.kind.is_of_the_list_alone() {
            return invalid(format!("{:?} is told in happened alone", self.kind));
        }
        Ok(())
    }
}

/// Whether the senses may take anything in (`gate/senses`). Written by
/// `pai-gate` (later), read by every sense.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateSenses {
    pub open: bool,
    /// Why, as a short code; always given when shut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Shut, but its own name may be listened for: a lamp put to sleep, by a word or a hand. The sound for it goes to
    /// `pai-name` alone ([`crate::Audio::SLEEP_TOPIC`]). Absent is no, and it lasts no longer than the rest of the word.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub name: bool,
}

impl GateSenses {
    pub const TYPE: &str = "pai_msgs/GateSenses";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "gate/senses";
    /// A value older than this means nothing: a sense that hears no fresh
    /// `gate/senses` takes nothing in (contract, "A sense with no gate takes
    /// nothing in").
    /// The one bound for every reader: a camera, a picture that leaves the
    /// lamp, a microphone. One word may be lost within it, not two.
    pub const LASTS: Duration = Duration::from_millis(1_500);
    /// Said again this often while nothing changes, and at once on a change.
    pub const EVERY: Duration = Duration::from_millis(500);
    /// `why` while the ears are open on a lamp that somebody sent to sleep, as a hand has just touched it. The sleep still
    /// stands (`gate/muted`), so the eyes stay shut ([`Self::may_see`]).
    pub const TOUCHED: &str = "touched";
    /// `why` while the ears are open on such a lamp because its name was at least nearly heard, until it is known whether anybody spoke to it.
    /// Nobody has asked for anything yet, so nothing shows it, and whoever hears the room is the only reader that is given it.
    pub const LIKE_ITS_NAME: &str = "like_its_name";
    /// `why` as the gate is stopped on purpose: nobody reads the slide or a
    /// person's mute from then on.
    pub const STOPPING: &str = "gate_stopping";
    /// `why` while the lamp sleeps because somebody sent it to sleep.
    pub const PUT_TO_SLEEP: &str = "put_to_sleep";
    /// The one unit a sense takes it from: `pai-gate.service`, run as `pai`
    /// (`deploy/product/pai-gate.service`). Any other part, root in another
    /// unit and a login shell are refused, so nothing but the gate can open
    /// the senses (`pai_bus::Bus::subscribe_from`; bus.md, "Writers checked").
    pub const WRITERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-gate.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    /// Whether the camera may look: on a sleeping lamp the ears open alone.
    pub fn may_see(&self) -> bool {
        self.open && !self.asleep()
    }

    /// Whether it sleeps because somebody sent it to sleep, also while its ears are open.
    pub fn asleep(&self) -> bool {
        matches!(
            self.why.as_deref(),
            Some(Self::PUT_TO_SLEEP | Self::TOUCHED | Self::LIKE_ITS_NAME)
        )
    }

    pub fn check(&self) -> Result<(), Invalid> {
        // Never of a mute or a closed slide: then nothing is listened for.
        if self.name && (self.open || self.why.as_deref() != Some(Self::PUT_TO_SLEEP)) {
            return invalid("only a lamp put to sleep hears its name alone".into());
        }
        match &self.why {
            Some(why) => check_code("why", why),
            None if self.open => Ok(()),
            None => invalid("shut senses say why".into()),
        }
    }

    /// The privacy slide, as `why` tells it: the slide's reason comes before a mute's, so a lamp shut by
    /// a mute has its slide open. A lamp with no slide counts as open. Whether anything may be taken in is
    /// `open`, not this.
    pub fn slide(&self) -> crate::SlideState {
        match self.why.as_deref() {
            Some("slide") => crate::SlideState::Closed,
            Some("muted" | "put_to_sleep") => crate::SlideState::Open,
            _ if self.open => crate::SlideState::Open,
            _ => crate::SlideState::Unknown,
        }
    }
}

/// What the lamp may say, least first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaySay {
    /// Not a sound: muted, or the slide closed.
    Nothing,
    /// Only what a person set to sound at its time, an alarm, a timer, a reminder, and a warning: put
    /// to sleep, or awake with senses that a fault shuts.
    Set,
    All,
}

/// What the lamp may say now (`gate/may_say`, contract 0.367), written by `pai-gate`. [`GateSenses`] is
/// what may come in; neither follows from the other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateMaySay {
    pub may: MaySay,
    /// When a person asked for less than before, on the host's monotonic clock, while they want it: what
    /// was asked to be said before that ends, what is asked after it goes by [`Self::may`]. None where
    /// nobody asked, as in a fault: what sounds goes to its end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ends_before_us: Option<u64>,
}

impl GateMaySay {
    pub const TYPE: &str = "pai_msgs/GateMaySay";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "gate/may_say";
    pub const WRITERS: &[pai_bus::Writer] = GateSenses::WRITERS;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(GateSenses::EVERY)
            .lasting(GateSenses::LASTS)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.ends_before_us == Some(0) {
            return invalid("ends_before_us is 0".into());
        }
        if self.may == MaySay::All && self.ends_before_us.is_some() {
            return invalid("nothing ends where all may be said".into());
        }
        Ok(())
    }

    /// `may`, and nobody asked for less.
    pub fn of(may: MaySay) -> Self {
        Self {
            may,
            ends_before_us: None,
        }
    }

    /// Whether something may begin to sound. `rings`: a person set it to sound at its time.
    pub fn lets(&self, rings: bool) -> bool {
        match self.may {
            MaySay::Nothing => false,
            MaySay::Set => rings,
            MaySay::All => true,
        }
    }

    /// Whether what was asked at `asked_us` ends, sounding or not.
    pub fn ends(&self, asked_us: u64) -> bool {
        self.ends_before_us.is_some_and(|ends| asked_us < ends)
    }
}

/// How a person asked a stop ([`GateStop`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopBy {
    /// A line `pai-mind` judged a stop (`call/verdict`'s `kind: "stop"`).
    Said,
    /// A press the controls read as a stop (`controls/state`'s
    /// `latest_stop`).
    Touch,
    /// A line `pai-mind` judged a "wait" (`kind: "pause"`, contract 0.346). It ends what a stop ends:
    /// the lamp stands at ease, and what it was at can be asked for again. Nothing is held after it,
    /// work for an agent goes on, and `gate/hold` says that the lamp was told to wait.
    Wait,
}

/// A person's stop (contract 0.57), as `pai-gate` alone asks it on
/// `act/request` since 0.151 ([`GateStop::asks`], [`GateStop::of`]):
/// every output's act under way when it comes ends now, a person's own
/// included, which no `gate/hold` scope ever holds. After it the gate also
/// holds `all` (why `stop`) for [`GateStop::HOLDS`], so what was in hand
/// doesn't start again as it ends; `pai-thought` is told of the stop, and
/// decides when the lamp is itself again. Said once for each stop, and never
/// kept: a reader acts on each `id` once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateStop {
    /// The stop's id: the line's for a stop said on a line, `said-<at_us>`
    /// (the verdict's) for one said before any line began, `touch-<n>` for a
    /// press, and `wait-` before either of the first two for a "wait".
    pub id: String,
    pub by: StopBy,
    /// When the gate took it, on the host's monotonic clock.
    pub at_us: u64,
    /// When the person asked, on the same clock (contract 0.122): a stop ends
    /// what was asked before it, and nothing asked after. The model that
    /// judged the words answers about a second after them, and what was asked
    /// meanwhile isn't what they stopped. Absent from a gate before it: read
    /// it by [`GateStop::said`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_us: Option<u64>,
}

impl GateStop {
    /// A stop, or the verdict that says it, older than this when read is not
    /// acted on.
    pub const FRESH: Duration = Duration::from_secs(1);
    /// How long `gate/hold` holds `all` after a stop.
    pub const HOLDS: Duration = Duration::from_secs(3);
    /// `gate/hold`'s why while it holds after a stop.
    pub const WHY: &str = "stop";
    /// Its one writer, as `gate/senses`' ([`GateSenses::WRITERS`]): a reader
    /// that ends what it does on a stop takes it from `pai-gate` alone.
    pub const WRITERS: &[pai_bus::Writer] = GateSenses::WRITERS;

    /// The request that asks it.
    pub fn asks(&self) -> crate::ActRequest {
        let what = match self.by {
            StopBy::Said => Self::SAID,
            StopBy::Touch => Self::TOUCH,
            StopBy::Wait => Self::WAIT,
        };
        crate::ActRequest {
            id: self.id.clone(),
            at_us: self.at_us,
            cause: None,
            asked_by: Some(self.id.clone()),
            from: crate::ActFrom::Gate,
            action: crate::StepAction {
                kind: crate::ActionKind::Stop,
                what: what.into(),
                answers: None,
                args: Default::default(),
            },
            when: None,
            withheld: None,
            forgot_us: None,
            drawn: None,
            piece: None,
            said_us: Some(self.said()),
            caller: None,
            task: None,
        }
    }

    /// The stop `request` asks, none if it asks anything else.
    pub fn of(request: &crate::ActRequest) -> Option<Self> {
        if request.action.kind != crate::ActionKind::Stop {
            return None;
        }
        let by = match request.action.what.as_str() {
            Self::SAID => StopBy::Said,
            Self::TOUCH => StopBy::Touch,
            Self::WAIT => StopBy::Wait,
            _ => return None,
        };
        Some(Self {
            id: request.id.clone(),
            by,
            at_us: request.at_us,
            said_us: request.said_us,
        })
    }

    /// [`Self::of`] a message on `act/request`, none if it is out of its bounds.
    pub fn read(message: &pai_bus::Message) -> Option<Self> {
        let request = message.parse::<crate::ActRequest>().ok()?;
        request.check().ok().and_then(|()| Self::of(&request))
    }

    const SAID: &str = "said";
    const TOUCH: &str = "touch";
    const WAIT: &str = "wait";

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("id", &self.id)?;
        if self.at_us == 0 {
            return invalid("at_us is 0".into());
        }
        if self
            .said_us
            .is_some_and(|said| said == 0 || said > self.at_us)
        {
            return invalid("said_us is from 1 to at_us".into());
        }
        Ok(())
    }

    /// When the person asked it: what was asked before this ends.
    pub fn said(&self) -> u64 {
        self.said_us.unwrap_or(self.at_us)
    }

    /// Whether it is fresh enough to act on at `now_us`, on the gate's
    /// clock: taken within [`GateStop::FRESH`]. A reader also keeps the last
    /// `id` it acted on, so it never acts on one stop twice.
    pub fn fresh(&self, now_us: u64) -> bool {
        now_us.saturating_sub(self.at_us) < Self::FRESH.as_micros() as u64
    }
}

/// The model that answered a line found it a stop, and asks `pai-gate` to say
/// so to every program (`gate/ask_stop`, contract 0.122). A service, so an ask
/// that is lost is known and asked again: when no stop was heard in the sound,
/// nothing else stops the lamp. Private, as it names who may ask; no words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateAskStopRequest {
    /// The line it was asked in.
    pub line: String,
    /// When that line ended, on the host's monotonic clock.
    pub said_us: u64,
}

impl GateAskStopRequest {
    pub const SERVICE: &str = "gate/ask_stop";
    pub const STEM: &str = "pai_msgs/GateAskStop";
    pub const TYPE: &str = "pai_msgs/GateAskStopRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "gate/ask_stop/request";
    /// Its one asker, as the kernel names it: the talker, for a line that was
    /// called.
    pub const CALLERS: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-mind.service", "pai")];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_id("line", &self.line)?;
        if self.said_us == 0 {
            return invalid("said_us is 0".into());
        }
        Ok(())
    }
}

/// `gate/ask_stop`'s answer: the lamp is stopped, for this ask or already.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateAskStopReply {
    /// The stop was asked for it. False when a stop asked no earlier than
    /// this one had already ended everything it would end: an ask repeated,
    /// or a press since.
    pub said: bool,
}

impl GateAskStopReply {
    pub const TYPE: &str = "pai_msgs/GateAskStopReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "gate/ask_stop/reply";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }
}

/// `gate/mute`: a person's mute or its lift, asked of the gate, which keeps it
/// before it answers (contract 0.19, 0.21; "A person's mute, and what the
/// senses may take"). A private call: taken only from
/// [`GateMuteRequest::CALLERS`]. A mute shuts `gate/senses` at once, is then
/// synced, and only then answered `kept: true`; refused, the asker keeps its
/// ask and asks again. Only a person's lift (`muted: false`) clears a mute.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateMuteRequest {
    pub muted: bool,
    /// Only while muted: `sleep` for a person putting the lamp to sleep,
    /// which a tap on the head lifts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<crate::MuteReason>,
    /// Only while muted: who or what muted, as `voice/mute` says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub muted_by: Option<crate::MutedBy>,
    /// Who asked.
    pub by: GateMuteBy,
}

/// Who asks for a mute or its lift on `gate/mute`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateMuteBy {
    /// The base's button (`pai-controls`).
    Button,
    /// The head (`pai-controls`).
    Head,
    /// A paired computer (`pai-control`): its lift lifts its own mute alone.
    Computer,
    /// The app's `mic.set` (`pai-cloud`), which only lifts.
    App,
    /// A person's "go to sleep" (`pai-mind`), which only mutes: a muted lamp hears nobody.
    Said,
}

impl GateMuteRequest {
    pub const SERVICE: &str = "gate/mute";
    pub const STEM: &str = "pai_msgs/GateMute";
    pub const TYPE: &str = "pai_msgs/GateMuteRequest";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "gate/mute/request";
    /// Its askers, as the kernel names them.
    pub const CALLERS: &[pai_bus::Writer] = &[
        pai_bus::Writer::new("pai-controls.service", "pai"),
        pai_bus::Writer::new("pai-control.service", "pai"),
        pai_bus::Writer::new("pai-cloud.service", "pai"),
        pai_bus::Writer::new("pai-mind.service", "pai"),
    ];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if !self.muted && (self.reason.is_some() || self.muted_by.is_some()) {
            return invalid("a lift says no reason and no muted_by".into());
        }
        Ok(())
    }
}

/// `gate/mute`'s answer: the mute as `gate/muted` now has it, so a lift with the slide closed is still
/// `muted`. `kept: false` is a mute that shuts the senses and
/// isn't on the disk yet, which the gate goes on trying. A lift that couldn't be kept is refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateMuteReply {
    pub muted: bool,
    pub kept: bool,
}

impl GateMuteReply {
    pub const TYPE: &str = "pai_msgs/GateMuteReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "gate/mute/reply";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Event)
    }
}

/// A scope of `gate/hold` (contract 0.9): what of the lamp's own acts is
/// held. No scope ever holds what is owed (a reminder, a timer, a task's
/// news) or what a person asked: [`GateHold::holds`] says so for every
/// reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateScope {
    /// Everything the lamp would start by itself, on every output: what
    /// `pai-gate` holds while the lamp sleeps.
    Own,
    /// The lamp's own speech and sound.
    Speak,
    /// The lamp's own moves.
    Move,
    /// The lamp's own light.
    Light,
    /// Every output of the lamp's own: as `own`, named for a reader that
    /// holds outputs.
    All,
}

impl GateScope {
    pub const EVERY: [Self; 5] = [Self::Own, Self::Speak, Self::Move, Self::Light, Self::All];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Own => "own",
            Self::Speak => "speak",
            Self::Move => "move",
            Self::Light => "light",
            Self::All => "all",
        }
    }

    pub fn parse(scope: &str) -> Option<Self> {
        Self::EVERY
            .into_iter()
            .find(|known| known.as_str() == scope)
    }
}

/// Whose an act is, as the gate weighs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActFor {
    /// Something the lamp starts by itself: the only kind a hold holds.
    Own,
    /// Something owed: never held.
    Owed,
    /// Something a person asked: never held. Every act the mind calls in
    /// answer to a line said to the lamp is one, whatever its output.
    Person,
}

/// An output an act uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Speak,
    Move,
    Light,
}

/// What every actor and the choice must hold (`gate/hold`), written by
/// `pai-gate`. A reader asks [`GateHold::holds`], never the scopes itself,
/// so that no reader holds what is owed or what a person asked. Every act
/// the mind calls in answer to a person's line is [`ActFor::Person`]
/// (contract 0.9).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateHold {
    /// What is held, by [`GateScope`]'s names (`own`, `speak`, `move`,
    /// `light`, `all`); none when nothing is.
    pub scopes: Vec<String>,
    /// Why, as a short code; always given when anything is held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// With [`GateHold::MAYBE_STOP`], the newest word it holds for ([`crate::StopHeard::word_us`],
    /// contract 0.338), until `stop/settled` has reached it. `pai-mind` finds here a word it never read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word_us: Option<u64>,
    /// The lamp was told to wait, and nobody has spoken to it or touched it since (contract 0.346).
    /// Nothing is held for it: what it was at is over ([`StopBy::Wait`]), and whoever acts knows why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told_to_wait: Option<ToldToWait>,
}

/// A "wait" said to the lamp (`gate/hold`, and `world/state`'s signals).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToldToWait {
    /// The line it was said in, or, before any line began, `said-<at_us>` as [`GateStop::id`] has it.
    pub line: String,
    /// When it was said.
    pub since_us: u64,
}

impl GateHold {
    pub const TYPE: &str = "pai_msgs/GateHold";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "gate/hold";
    /// Said again this often, and at once on a change.
    pub const EVERY: Duration = Duration::from_secs(1);
    /// A hold older than this holds nothing.
    pub const LASTS: Duration = Duration::from_secs(3);
    pub const SCOPES_MOST: usize = 16;
    /// `why` while it holds `move` because the lamp may have been
    /// told to stop (contracts 0.67 and 0.403): the stop model heard "stop" or "wait" and
    /// the line isn't known yet for what it was.
    pub const MAYBE_STOP: &str = "maybe_stop";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.scopes.len() > Self::SCOPES_MOST {
            return invalid(format!(
                "{} scopes: at most {}",
                self.scopes.len(),
                Self::SCOPES_MOST
            ));
        }
        // A scope this version does not know is passed over by
        // `scope_list`, not refused: a newer gate's scope never makes this
        // reader drop the whole hold (contract 0.9).
        for scope in &self.scopes {
            check_code("scope", scope)?;
        }
        if self.word_us.is_some() && self.why.as_deref() != Some(Self::MAYBE_STOP) {
            return invalid("only what may be a stop is held for a word".into());
        }
        if let Some(told) = &self.told_to_wait {
            check_id("told_to_wait.line", &told.line)?;
        }
        match &self.why {
            Some(why) => check_code("why", why),
            None if self.scopes.is_empty() => Ok(()),
            None => invalid("a hold says why".into()),
        }
    }

    /// The scopes held, by name; any it does not know left out.
    pub fn scope_list(&self) -> Vec<GateScope> {
        self.scopes
            .iter()
            .filter_map(|scope| GateScope::parse(scope))
            .collect()
    }

    /// Whether this hold holds an act `for` someone on `output` (contract
    /// 0.9): only the lamp's own acts are ever held, by `own` or `all`
    /// whatever their output, or by their output's own scope. What is owed
    /// and what a person asked are never held, under any scope.
    pub fn holds(&self, act: ActFor, output: Output) -> bool {
        if act != ActFor::Own {
            return false;
        }
        self.scope_list().into_iter().any(|scope| match scope {
            GateScope::Own | GateScope::All => true,
            GateScope::Speak => output == Output::Speak,
            GateScope::Move => output == Output::Move,
            GateScope::Light => output == Output::Light,
        })
    }
}

/// What the person at the lamp is doing (`world/doing`, contract 0.5, the
/// vision owner's rule on #10529): the kind the eyes read on
/// `humans/doing_now`, passed on by `pai-world` for the recordings: no program goes by it since 2 January 2027. Kept,
/// said on change and each second while the reading is fresh (15 s at most)
/// and the owner's seen-activity yes holds; cleared at once (`kind` `none`)
/// when either ends. It never leaves the lamp
/// ([`crate::STAYS_ON_THE_LAMP`]) and no skill reads it (pai-skills'
/// `NEVER_READ`); `world/state` carries no kind.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldDoing {
    /// The track of the person it is of, as `world/state`'s `people[]` names
    /// it (the nearest face); null when cleared, or with no face in view.
    pub track: Option<String>,
    /// The kind, as a short code (`working`, `on_a_call`), or
    /// [`WorldDoing::NONE`] when cleared.
    pub kind: String,
    /// How sure the eyes are, from 0 to 1; 0 when cleared.
    pub sure: f32,
    /// How long this kind has held, in whole seconds; 0 when cleared.
    pub since_s: u32,
}

impl WorldDoing {
    pub const TYPE: &str = "pai_msgs/WorldDoing";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "world/doing";
    /// The kind of a cleared value: nothing is known.
    pub const NONE: &str = "none";
    /// Said each second while it holds.
    pub const EVERY: Duration = Duration::from_secs(1);
    /// Not renewed for three periods, it means nothing.
    pub const LASTS: Duration = Duration::from_secs(3);

    /// Nothing known: the reading ran out or the yes lapsed.
    pub fn cleared() -> Self {
        Self {
            track: None,
            kind: Self::NONE.into(),
            sure: 0.0,
            since_s: 0,
        }
    }

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_code("kind", &self.kind)?;
        if let Some(track) = &self.track {
            check_id("track", track)?;
        }
        check_unit("sure", self.sure)?;
        if self.kind == Self::NONE
            && (self.track.is_some() || self.sure != 0.0 || self.since_s != 0)
        {
            return invalid("a cleared value has no track, no sureness and no time".into());
        }
        Ok(())
    }
}

/// The world's, the learning's and the gate's Brain v3 topics. `world/state`
/// is not among them: it is declared once, as [`WorldState`]'s.
pub fn brain_world_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (WorldEvent::TOPIC, WorldEvent::declaration()),
        (WorldDoing::TOPIC, WorldDoing::declaration()),
        (GateSenses::TOPIC, GateSenses::declaration()),
        (GateMaySay::TOPIC, GateMaySay::declaration()),
        (GateHold::TOPIC, GateHold::declaration()),
        (GateAskStopRequest::TOPIC, GateAskStopRequest::declaration()),
        (GateAskStopReply::TOPIC, GateAskStopReply::declaration()),
        (GateMuteRequest::TOPIC, GateMuteRequest::declaration()),
        (GateMuteReply::TOPIC, GateMuteReply::declaration()),
        (MemoryAhead::TOPIC, MemoryAhead::declaration()),
    ]
}

/// Where a line's recall ahead of the turn is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AheadState {
    Recalling,
    Ready,
    /// No line kept, or its recall found nothing or failed.
    None,
}

/// Whether memory holds a recall for the line now open (`memory/ahead`,
/// contract 0.5): kept, from `pai-memory`, for `pai-mind`. No words and no
/// person's id: what was recalled is fetched by the private ask
/// `memory/recall {ahead: line}`, the caller's own line, answered at once
/// from what is kept. Only for a line placed on the one known person in
/// view, while the eyes still know them there.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryAhead {
    /// The line's id; null when no line is kept.
    #[serde(default)]
    pub line: Option<String>,
    /// Recalled for a person the eyes know (never who).
    pub known: bool,
    pub state: AheadState,
    /// How many entries were recalled.
    pub entries: u32,
    /// How long the recall took, once it is done; null before.
    #[serde(default)]
    pub took_ms: Option<u32>,
    pub at_us: u64,
}

impl MemoryAhead {
    pub const TYPE: &str = "pai_msgs/MemoryAhead";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "memory/ahead";
    /// Said on a change and once a second.
    pub const EVERY: Duration = Duration::from_secs(1);

    /// The newest replaces the last; promised each second, as `pai-memory`
    /// declares it.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest).every(Self::EVERY)
    }

    /// A recall, under way or ready, is only for a known person in view
    /// (contract 0.5): an unknown person's line is `none`. A ready recall
    /// has a line and a time; none recalled has no entries.
    pub fn check(&self) -> Result<(), Invalid> {
        if let Some(line) = &self.line {
            check_id("line", line)?;
        }
        match self.state {
            AheadState::Ready | AheadState::Recalling if !self.known => {
                invalid("a recall is only for a known person: an unknown one's is none".into())
            }
            AheadState::Ready if self.line.is_none() || self.took_ms.is_none() => {
                invalid("a ready recall names its line and how long it took".into())
            }
            AheadState::Recalling if self.line.is_none() => {
                invalid("a recall under way names its line".into())
            }
            AheadState::None if self.entries > 0 => {
                invalid("nothing recalled has no entries".into())
            }
            _ if self.at_us == 0 => invalid("at_us is 0".into()),
            _ => Ok(()),
        }
    }
}
