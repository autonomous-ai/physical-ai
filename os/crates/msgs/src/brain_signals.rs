//! `world/state`'s `signals` (contract 0.149, #12831): the newest of what the senses
//! said, as they said it, for the programs that move or stop the lamp by it. They read this one
//! topic and no sense of their own. `pai-world` passes it on and works nothing out. It stays on
//! the lamp ([`crate::FIELDS_STAY_ON_THE_LAMP`]), no skill is given it
//! ([`crate::WorldView::for_skills`]), and no model is told it as a whole: the mind names each
//! field it takes.
use crate::brain_v3::check_id;
use crate::invalid;
use crate::{
    Activity, Body, CallVerdict, ControlGesture, DeskWork, FacesAged, HearingLine, HearingTurn,
    HumanPosture, Invalid, Light, MindState, ScheduleNotice, StoodUp, StopBy, StopHeard,
    SuddenSound, TouchEvent, TouchSource, VoiceMute,
};
use serde::{Deserialize, Serialize};

/// Why the minds have no running view of the room. A desk preference does
/// not close the physical slide or decide permission for a single picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EyesShutBy {
    Desk,
    Slide,
    Mute,
}

/// A reason World knows, for as long as the same source keeps saying it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EyesShut {
    pub why: EyesShutBy,
    /// On the monotonic clock, only if World saw the change from open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_us: Option<u64>,
}

/// Whether the lamp could make out sounds in the room (contract 0.497), as `ears/classes` says it. That it heard
/// none is one thing and that it couldn't tell another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listening {
    /// Since when it can, or can't, on the monotonic clock.
    pub since_us: u64,
    /// Why it can't. Absent while it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cannot: Option<CannotListen>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CannotListen {
    /// Muted, asleep, or the slide is closed.
    Shut,
    /// For the first moment after a start or after it was shut.
    Starting,
    /// Too much else to do.
    Busy,
    /// Nothing comes from the microphone.
    NoSound,
    /// What tells sounds apart doesn't work.
    Broken,
}

impl CannotListen {
    /// Of what `pai-ears` said. None while the lamp's own voice is louder: that is a moment, and it still listens.
    pub fn of(why: crate::SoundUnavailable) -> Option<Self> {
        use crate::SoundUnavailable as Why;
        Some(match why {
            Why::Privacy => Self::Shut,
            Why::WarmingUp => Self::Starting,
            Why::Overloaded => Self::Busy,
            Why::DeviceGap => Self::NoSound,
            Why::InvalidModel | Why::InferenceFailed => Self::Broken,
            Why::OwnVoice | Why::OwnVoiceUnknown => return None,
        })
    }
}

fn is_nothing(now: &crate::WorldNow) -> bool {
    *now == crate::WorldNow::default()
}

/// Each is absent until it was said, and once it no longer holds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldSignals {
    /// What else parts of the lamp say of how things stand now, and who has fallen silent (contract 0.590).
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub now: crate::WorldNow,
    /// Whether it can make out sounds in the room now. Absent while nobody says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listening: Option<Listening>,
    /// The eyes' newest look, one with nobody in it too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub faces: Option<SaidAt<FacesAged>>,
    /// The surest body in view: where somebody whose face is out of the picture is. It names
    /// nobody, since the eyes don't match a body to a face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<SaidAt<Body>>,
    /// The line being said, and the newest one once it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<HearingTurn>,
    /// The line being said, with its words so far (contract 0.158), so that the mind can begin on
    /// it. Absent once its final words are there: those are in `happened`, and only they count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<HearingLine>,
    /// Each step of what the hearing and the voice said, for whoever has to miss none.
    #[serde(default, skip_serializing_if = "WorldSteps::is_empty")]
    pub steps: WorldSteps,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<NameSaid>,
    /// `pai-mind`'s newest word on a line, an early one too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<CallVerdict>,
    /// A line begun now is for the lamp without its name (`call/open`, contract 0.435). Absent while it isn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open: Option<crate::EarOpen>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<StopAsked>,
    /// The lamp was told to wait, and nobody has spoken to it or touched it since (`gate/hold`,
    /// contract 0.346).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told_to_wait: Option<crate::ToldToWait>,
    /// `pai-stop`'s newest hearing. Whether it stops the lamp is `pai-gate`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_heard: Option<SaidAt<StopHeard>>,
    /// Absent while the controls say nothing of a slide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slide: Option<SlideSaid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub touch: Option<TouchEvent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub press: Option<ControlGesture>,
    /// Where a hand is on the lamp now.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<HandHeld>,
    /// Whether a hand is on its head, also when none is (contract 0.360). Absent from an older
    /// `pai-world` alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<HeadFelt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sudden: Option<SaidAt<SuddenSound>>,
    /// The reminder that is due.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<ScheduleNotice>,
    /// Spoken deliveries from schedule/due, oldest first (contract 0.430).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub told: Vec<crate::ScheduleTold>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mute: Option<VoiceMute>,
    /// The camera may be open now: only while the gate says so (`gate/senses`).
    #[serde(default)]
    pub camera: bool,
    /// The reason for no view, when known. Absence never grants a look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eyes_shut: Option<EyesShut>,
    /// The light a person set (`light/command`), also while a feeling or a skill has the ring.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own_light: Option<Light>,
    /// Since when the body sits at rest the way it sits now (`body/now`, contract 0.148).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sits_since_us: Option<u64>,
    /// Why the strain guard seated the arm and how it can rise again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arm_seat: Option<crate::ArmSeat>,
    /// What the person at the lamp's face shows, against how they sat down (`room/activity`):
    /// leaning in, say. Absent once the eyes no longer say it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desk: Option<AtDesk>,
    /// Somebody stood up and left just now, and by which side of the picture (`room/stood_up`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stood_up: Option<SaidAt<StoodUp>>,
    /// A hand is patting the head now (`controls/pet`). Absent once it is let go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pat: Option<PatNow>,
    /// What the mind last said of itself, whole (contract 0.152). Once it has stopped speaking,
    /// `gone`, also one never heard. Absent for pai-world's first 3 s, until it has spoken.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mind: Option<MindState>,
    /// The line of a person's the lamp answers now (contract 0.162). Absent while it answers nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talk: Option<WorldTalk>,
    /// What the talk looks up on the web for somebody (`talk/state`'s `looking`, contract 0.315).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub looking: Vec<crate::TalkLook>,
    /// Somebody here is in need, since when (`talk/state`'s `in_need_us`, contract 0.339).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_need_us: Option<u64>,
    /// The last complete scheduled call, on this boot's clock. No words or identity.
    /// World leaves it out after a person stirs or speaks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rang: Option<crate::Rang>,
    /// When the eyes or a hand last showed somebody stir (contract 0.479): a touch, a hand raised, nearer or
    /// further, turning to the lamp or away. Not that the eyes found or lost them: they do that with a sleeper too. Never
    /// by ear: a radio says words too. Absent until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stirred_us: Option<u64>,
    /// Whose face has gone out of view, the newest first, four at most (contract 0.484). Nobody still in view under another
    /// id. Absent while the eyes don't look.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gone: Vec<WorldGone>,
    /// What the talk waits for from somebody (`talk/state`'s `waits_for`, contract 0.388).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<crate::TalkWait>,
    /// The answers the talk keeps the rest of ([`crate::TalkState::keeps`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keeps: Vec<String>,
    /// What the voice last said of the answer it is at, whole (`voice/now`, contract 0.589): whether it is still owed, whether it
    /// stands still, and how much of it was heard. Absent once the voice has said nothing for [`crate::VoiceNow::GOOD_FOR`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<crate::VoiceNow>,
    /// The rest of `schedule/due` (contract 0.589), beside `due` and `told`. Absent as they are once the schedule says nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schedule: Option<ScheduleStands>,
}

/// What `schedule/due` says beside its oldest notice and what was told of late: how the schedule stands, and what waits in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleStands {
    pub store_id: String,
    pub revision: u64,
    pub enabled: bool,
    pub ready: bool,
    pub pending: u32,
    pub waiting_for_clock: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill: Option<ScheduleNotice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub yours: Vec<ScheduleNotice>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub missed_skill: bool,
}

impl ScheduleStands {
    /// Of what the schedule said. How late a notice is by now is the reader's to work out, as with `due`: it is no change.
    pub fn of(due: &crate::ScheduleDue) -> Self {
        let crate::ScheduleDue {
            // The world has its own clock, and `due` and `told` stand beside this.
            stamp: _,
            oldest: _,
            told: _,
            store_id,
            revision,
            enabled,
            ready,
            pending,
            waiting_for_clock,
            skill,
            yours,
            missed_skill,
        } = due.clone();
        let still = |notice: ScheduleNotice| ScheduleNotice {
            late_by_ms: None,
            ..notice
        };
        Self {
            store_id,
            revision,
            enabled,
            ready,
            pending,
            waiting_for_clock,
            skill: skill.map(still),
            yours: yours.into_iter().map(still).collect(),
            missed_skill,
        }
    }
}

/// The newest messages of the hearing and the voice, each whole as its writer said it, in order: [`WorldSignals::line`] and
/// [`WorldSignals::turn`] hold one alone, and a pause told between two `world/state` would be told to nobody. Absent in a quiet
/// room but for what is so all the time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldSteps {
    /// `hearing/line`, a line still being said and one that is over alike, oldest first, for [`Self::HELD`], at most [`Self::MOST`].
    /// Who said it is as the hearing has it: what the eyes add is in `signals.line` and `happened`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Step<HearingLine>>,
    /// `hearing/turn` in the same way, each once, `at_us` being when it was last said to be so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub turns: Vec<Step<HearingTurn>>,
    /// `hearing/heard`. Absent once nobody says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<Step<crate::HearingHeard>>,
    /// `voice/state` in the same way as the turns: the last is what it is at. None once nobody says it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voice: Vec<Step<crate::VoiceState>>,
}

impl WorldSteps {
    pub const MOST: usize = 8;
    /// As long as a `world/state` is good for.
    pub const HELD: std::time::Duration = crate::WorldState::LASTS;

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn check(&self) -> Result<(), Invalid> {
        fn grow<T>(steps: &[Step<T>]) -> bool {
            steps.len() <= WorldSteps::MOST && steps.windows(2).all(|two| two[0].n < two[1].n)
        }
        if !grow(&self.lines) || !grow(&self.turns) || !grow(&self.voice) {
            return invalid("signals.steps are too many, or out of order".into());
        }
        (self.lines.iter()).try_for_each(|step| step.it.check())?;
        (self.turns.iter()).try_for_each(|step| step.it.check())?;
        (self.heard.as_ref()).map_or(Ok(()), |step| step.it.check())
    }
}

/// A message as it was said, and which it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step<T> {
    /// It only grows, also when `pai-world` starts again: a reader that keeps the last one it took is told nothing twice.
    pub n: u64,
    /// When its writer said it, on this boot's clock.
    pub at_us: u64,
    /// Which start of its writer said it: another one knows nothing of a line this one had open.
    pub boot: String,
    #[serde(flatten)]
    pub it: T,
}

/// A face that has gone out of view, as it was last seen: looking aside and walking out are told apart by this, not by a time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldGone {
    /// Its number, as `people[].face.n` had it and a line heard has it.
    pub n: u64,
    /// The numbers it had before, as `people[].face.was`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub was: Vec<u64>,
    /// Whose it was, by memory's id, where the eyes knew them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person: Option<String>,
    /// When it was last in a look, on this boot's clock.
    pub last_us: u64,
    /// Its middle in the picture then, how wide it was, and how far it had moved across in the last second it was in view:
    /// below 0 to the left, which is the lamp's own left too. All as shares of the picture.
    pub at: crate::WorldPlace,
    pub wide: f64,
    pub moved: f64,
}

/// The talk under way (contract 0.162): the line the talk is at (`talk/state`), else the one the voice
/// still answers (`voice/now`), with the talk's own words to it. What the person said is in
/// `happened`, by the line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldTalk {
    pub line: String,
    /// Since when it is answered.
    pub since_us: u64,
    /// The answer so far, also what the voice has still to say; empty before its first words, and once
    /// memory forgot something since it began.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub said: String,
    /// [`crate::TalkState::withheld`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withheld: Option<crate::memory_record::Withheld>,
    /// [`crate::TalkState::forgot_us`], of an answer whose words are here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forgot_us: Option<u64>,
}

/// A message that has no time of its own, and when it was said.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SaidAt<T> {
    pub at_us: u64,
    #[serde(flatten)]
    pub it: T,
}

/// Something like the lamp's name (`name/heard`), from its first sign on: the newest hearing, and
/// how sure `pai-name` is of it so far. Whether it is a call is `pai-mind`'s to say.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameSaid {
    /// Which hearing, the same while it is told again ([`crate::NameHeard::hearing`]).
    #[serde(default)]
    pub hearing: u64,
    /// When the sound was that it is so sure of.
    pub began_us: u64,
    /// When it was told last.
    pub at_us: u64,
    /// 0 to 100, the surest it was so far.
    pub sure_percent: u8,
    /// It is still being said, and may get surer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rising: bool,
}

/// The newest stop a person asked for. What to do about it is `pai-gate`'s: it takes each `id`
/// once.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StopAsked {
    /// The line's for one said, `said-<at_us>` for one said before any line began, `touch-<at_us>`
    /// for a press.
    pub id: String,
    pub by: StopBy,
    /// It ends what was asked before this, and nothing asked after: when the press began, or, for one
    /// said, when its line ended, or when it was heard in a line still open. Never when its line
    /// began, which can be long before.
    pub said_us: u64,
    pub at_us: u64,
}

/// The microphone slide as `controls/state` has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlideSaid {
    Open,
    Closed,
    /// It is wired and can't be read.
    Fault,
    NotWired,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandHeld {
    pub source: TouchSource,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub began_us: Option<u64>,
}

/// What the pads on its head feel. An empty [`WorldSignals::held`] doesn't tell "no hand" from "the
/// pads aren't read", and a lamp that was told neither said that it felt one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadFelt {
    /// None while nobody can say: the pads aren't read, touch is switched off, or the body pushes
    /// against something itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hand: Option<bool>,
    /// Since when it is so: the hand came, the last one left, or the pads began to be read. None while
    /// nobody can say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since_us: Option<u64>,
    /// With none there, when the last one let go (contract 0.404). None when none was felt since
    /// `pai-world` began: that the pads are read from now on is no hand that left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_us: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AtDesk {
    pub state: Activity,
    /// The eyes know this sitting well enough to say "leaning in" and "head down" ([`crate::RoomActivity::baseline`]). False says that they can't
    /// yet, and not that nobody does.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub baseline: bool,
    /// Since when, to the second the eyes give it in.
    pub since_us: u64,
    /// Since when they have sat there, to the second too, a short look away forgiven
    /// ([`crate::RoomActivity::SITTING_GAP_S`]). None while nobody sits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sitting_since_us: Option<u64>,
    /// When whoever sat there before was last seen there, and with the chair empty, when anybody was
    /// (contract 0.314). None when the lamp saw nobody sit there before, since it began to look.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sat_until_us: Option<u64>,
    /// With somebody sitting there: the eyes stopped looking for a while since `sat_until_us`, or today when
    /// nobody was seen there (contract 0.454). The slide was shut, the lamp muted or asleep. Then nobody knows
    /// that the chair was empty.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unwatched: bool,
    /// With the chair empty: the side of the picture they left by, when the eyes saw them stand up and
    /// go (`room/stood_up`). None when it wasn't seen, or was near the middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_by: Option<crate::Side>,
    /// Whether nobody had sat there today before this sitting. None while nobody sits, and when the
    /// lamp began to look only today and has seen nobody before them: then it can't know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_today: Option<bool>,
    /// When they were last seen drinking, eating and taking a break, this sitting. None without the
    /// owner's yes to seen activity, and while nobody looks for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen: Option<LastSeen>,
    /// What else they were seen at since they sat down (`humans/doing_more`). None as `last_seen`, and
    /// while `pai-seen` doesn't look for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen_more: Option<SeenMore>,
    /// How they have sat lately (`humans/posture`). None as `seen_more`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub posture: Option<HumanPosture>,
    /// The last time they had their head down this sitting, a short look up forgiven as a short look away
    /// is ([`crate::RoomActivity::SITTING_GAP_S`], contract 0.379). None when it wasn't down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_down: Option<HeadDown>,
}

/// From when to when somebody at the desk had their head down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadDown {
    pub since_us: u64,
    /// When they looked up. None while it is down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until_us: Option<u64>,
}

/// When the one at the desk was last seen doing each since they sat down, none for what wasn't seen,
/// and what work they were seen at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenMore {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub yawned_us: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stretched_us: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub celebrated_us: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<SeenAtWork>,
    /// How often they were seen drinking and eating since `pai-seen` has counted: it begins anew when
    /// they stand up for a moment.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub drank_times: u32,
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub ate_times: u32,
}

/// Work at the desk, as a coarse kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeenAtWork {
    pub what: DeskWork,
    /// When it was last seen.
    pub last_us: u64,
    /// For how long in all, as far as it was seen: `pai-seen` counts anew when they stand up for a moment.
    pub for_s: u32,
}

/// When the one at the desk was last seen doing each (`humans/doing`), none for what wasn't seen
/// `since_us`. The eyes look now and then, so a sip can go unseen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastSeen {
    /// Since when they have looked for it: within a sitting too they begin again, as when somebody
    /// stands up for a moment.
    pub since_us: u64,
    /// Of the time since then, the seconds their eyes were on it. Absent where it isn't said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watched_s: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drank_us: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ate_us: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub break_us: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatNow {
    /// The same hand's on `controls/touch`.
    pub contact_id: u64,
    pub began_us: u64,
    /// The hand lies still between two strokes.
    pub resting: bool,
}

impl WorldSignals {
    pub(crate) fn check(&self) -> Result<(), Invalid> {
        self.now.check()?;
        if self
            .arm_seat
            .is_some_and(|seat| seat.since_us == 0 || seat.head_hold_us == 0)
        {
            return invalid("signals.arm_seat start or hold is 0".into());
        }
        if let Some(stop) = &self.stop {
            check_id("signals.stop.id", &stop.id)?;
        }
        if let Some(told) = &self.told_to_wait {
            check_id("signals.told_to_wait.line", &told.line)?;
        }
        crate::ScheduleTold::check_list(&self.told)?;
        if let Some(due) = &self.due {
            due.check()?;
        }
        if let Some(mind) = &self.mind {
            mind.check()?;
        }
        if let Some(line) = &self.line {
            line.check()?;
            if line.r#final {
                return invalid("signals.line is a line still being said".into());
            }
        }
        self.steps.check()?;
        if let Some(talk) = &self.talk {
            check_id("signals.talk.line", &talk.line)?;
        }
        self.looking.iter().try_for_each(crate::TalkLook::check)?;
        (self.waits_for.as_ref()).map_or(Ok(()), crate::TalkWait::check)?;
        (self.keeps.iter()).try_for_each(|of| check_id("signals.keeps", of))?;
        Ok(())
    }
}
