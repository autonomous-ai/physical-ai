//! Reading the senses' topics into a [`World`] (#9154): which topics, how
//! each message is taken, and what a source gone means for the states that
//! only it says.
use crate::World;
use crate::contract::{BodyPosture, FocusSeen, GateHold, HearingTurn, LineSeen, MindDecision};
use pai_bus::{Message, Notice, Subscriber, monotonic_us};
use pai_msgs::{
    AccountState, ActHolds, ActNow, ActProgress, ActRequest, ActTurn, AirState, Bodies,
    BodyGesture, BodyLease, BodyMotors, BodyNow, CallOpen, CallVerdict, ConsentState,
    ControlGesture, ControlsState, Energy, ExpressionState, EyesLight, Faces, FacesAged,
    GateMaySay, GateSenses, GateStop, Hand, HeadPet, Health, HearingLine, HearingWord, HumanDoing,
    HumanDoingMore, HumanDoingNow, HumanFamiliar, HumanGesture, HumanPosture, JointState, Light,
    LightShow, LightSign, LookAt, LookFound, MemoryForgot, MemoryForgotOne, MemoryPages, MindState,
    Missed, NameHeard, Online, Pause, RoomActivity, RoomPresence, SaidLine, ScheduleDue,
    ScheduleNext, SetupCharacter, SetupLanguage, SetupMeeting, SetupPlace, SetupVoice, SetupZone,
    SkillsChanged, SoundClasses, SpeakerPlayed, SpeakerVolume, StoodUp, StopHeard, SuddenSound,
    TalkState, TaskSignIn, TaskStatus, TasksProgress, TouchEnded, TouchEvent, TouchState,
    VoiceCare, VoiceMute, VoiceNow, VoiceSaying, VoiceState, body_command,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The body's name on the bus, the only sender of `body/hand` taken.
pub const BODY: &str = "body";

/// `light/show`'s one writer, as the ring and the stream name it.
pub const LIGHT_SHOWN_BY: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-light.service", "pai")];

/// What the ring drew at rest, said on change and each second by the
/// voice's ring worker, and not at all while it draws something else.
pub const LIGHT_DRAWN: &str = "light/drawn";

/// At most this many messages are taken from one topic in one look.
pub const MOST_AT_ONCE: usize = 64;

/// Each topic pai-world reads, and what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Faces,
    /// Where somebody whose face is out of the picture is.
    Bodies,
    Familiar,
    Presence,
    /// The first sign of the lamp's name, while it is still being said.
    NameHeard,
    /// The slide, and a press that says stop.
    Controls,
    /// Any press.
    Press,
    /// Where a hand is on the lamp now.
    Hands,
    StopHeard,
    /// Whether the camera may be open now.
    Camera,
    /// `light/command`: the light a person set.
    OwnLight,
    /// `body/now`, from the body alone.
    BodyNow,
    /// `room/activity` and `room/stood_up`, from the eyes.
    Desk,
    StoodUp,
    /// `controls/pet`.
    Pat,
    VoiceState,
    Line,
    Played,
    Mute,
    Senses,
    Tasks,
    Due,
    Sound,
    /// Brain v3: the body's gestures.
    Gesture,
    /// Brain v3: `body/posture`.
    Posture,
    /// Brain v3: `controls/touch`.
    Touch,
    /// `controls/touch_ended`, once for each contact: it goes to `happened` alone (contract 0.572).
    TouchEnded,
    /// Brain v3: `air/state`.
    Air,
    /// Brain v3: `hearing/turn`.
    HearingTurn,
    /// Brain v3: `hearing/line`, a line over: what was said goes to `happened` alone.
    HearingLine,
    /// Brain v3: `call/verdict`, whether a line was for the lamp.
    Verdict,
    /// Brain v3: `call/open`, whether a line begun now needs no name.
    CallOpen,
    /// `memory/forgot` and `memory/forgot_one`: what was said before goes.
    Forgot,
    ForgotOne,
    /// Brain v3: `act/progress`, how each of the lamp's own acts goes (contract 0.216).
    Progress,
    /// Brain v3: `act/turns`, which asks are acts of the library's: told before any piece of one, a
    /// piece `pai-act` passes over too, of which `act/progress` has no `started`.
    Turns,
    /// Brain v3: `mind/decision`, the cause of the reply to a line.
    Decision,
    /// Memory's mark of its newest forget, on `memory/pages`.
    ForgetMark,
    /// What a look of the lamp's own found.
    Found,
    Volume,
    /// Whether the skills are there to say how they stand: `remembered` asks them.
    Skills,
    /// What was said while this program was gone.
    Missed,
    /// The twelve of `signals.now` (contract 0.590).
    Online,
    Paused,
    ActNow,
    TasksHold,
    Lease,
    MaySay,
    Care,
    Saying,
    Word,
    HeadSent,
    Joints,
    /// Where one looked, for the room.
    LookedAt,
    /// Brain v3: `expression/state`, for what the lamp feels.
    Mood,
    /// Brain v3: `robot/health`.
    Health,
    /// Brain v3: `gate/hold`.
    GateHold,
    /// A person's stop, as `pai-gate` asks it on `act/request`.
    Stop,
    /// Brain v3: `attention/focus`, who the lamp attends to.
    Focus,
    /// Brain v3: `humans/doing_now`, for `open` and `world/doing` only
    /// (contract 0.5, #10529).
    DoingNow,
    /// `humans/doing`: when the one at the desk was last seen drinking, eating or on a break, for
    /// `signals.desk` alone (contract 0.314).
    Doing,
    /// `humans/doing_more` and `humans/posture`, for the same.
    DoingMore,
    HowTheySit,
    /// `setup/zone`: the time zone a person gave the lamp.
    Zone,
    /// `setup/character`, `character/energy`, `setup/language`, `setup/voice` and `setup/place`: who the lamp is and where
    /// it lives, for `world/me` alone.
    Character,
    Energy,
    Language,
    Voice,
    Place,
    /// `setup/meeting`: what a new lamp has met.
    Meeting,
    /// Progress through microphone input, with no audio or words.
    HearingHeard,
    /// The updater's own report of its current round.
    UpdateStatus,
    /// `schedule/next`: the timers and reminders still to come.
    Next,
    /// `tasks/progress`: the work started, how each piece stands and who asked for it.
    Work,
    /// `tasks/sign_in`: how far signing a person's computer in has come.
    SignIn,
    /// `account/state`: whether the lamp's own account is signed out.
    Account,
    /// `consent/state`, from its one writer only: the seen-activity yes that
    /// [`Input::DoingNow`] is read under.
    Consent,
    /// Brain v3: `body/hand`, a hand on the body, from the body alone
    /// (contract 0.10).
    Hand,
    /// Brain v3: `body/motors`, how the lamp's motors are, from the body alone (contract 0.144).
    Motors,
    /// Brain v3: `mind/state`, what the mind says of itself (contract 0.152).
    Mind,
    /// Brain v3: `talk/state`, the talk's answer so far (contract 0.162).
    Talk,
    /// `voice/now`, the line the voice answers now.
    Answers,
    /// Brain v3: `humans/gestures`, a hand raised to the lamp.
    HandRaised,
    /// Brain v3: `ears/sudden`, a sound that rose out of the room's quiet.
    Sudden,
    /// Brain v3: `eyes/light`, whether what the eyes see is dark (contract 0.301).
    EyesLight,
    /// Brain v3: `light/show`, the light at rest and who asked for it, from
    /// `pai-light` alone (contract 0.115).
    LightShow,
    /// Brain v3: `light/drawn`, what the ring drew.
    LightDrawn,
    /// The sign the ring shows over it (contract 0.487).
    LightSign,
    /// Brain v3: `light/state`, the person's own light as the ring keeps it.
    LightState,
}

/// What the work of the lamp has (`ActHolds::topic`).
const TASKS_HOLD: &str = "act/holds/tasks";
/// Who sends the head to what the lamp attends to. The bridge writes the same topic, for a computer's aims.
const TURNS_THE_HEAD: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-attention.service", "pai")];

impl Input {
    pub const ALL: [Input; 89] = [
        Input::Faces,
        Input::Bodies,
        Input::Familiar,
        Input::Presence,
        Input::NameHeard,
        Input::Controls,
        Input::Press,
        Input::Hands,
        Input::StopHeard,
        Input::Camera,
        Input::OwnLight,
        Input::BodyNow,
        Input::Desk,
        Input::StoodUp,
        Input::Pat,
        // Behind what says that it was a pat.
        Input::TouchEnded,
        Input::VoiceState,
        Input::Line,
        Input::Played,
        Input::Mute,
        Input::Senses,
        Input::Tasks,
        Input::Due,
        Input::Sound,
        Input::Gesture,
        Input::Posture,
        Input::Touch,
        Input::Air,
        Input::HearingTurn,
        Input::HearingLine,
        Input::Verdict,
        Input::CallOpen,
        Input::Forgot,
        Input::ForgotOne,
        Input::ForgetMark,
        // An act's turn before its pieces' ends: with both waiting, a look reads one after the other.
        Input::Turns,
        Input::Progress,
        Input::Decision,
        // Behind the forgets: one that it doesn't know of is let go.
        Input::Found,
        Input::Volume,
        Input::Skills,
        Input::Missed,
        Input::Online,
        Input::Paused,
        Input::ActNow,
        Input::TasksHold,
        Input::Lease,
        Input::MaySay,
        Input::Care,
        Input::Saying,
        Input::Word,
        Input::HeadSent,
        Input::Joints,
        Input::LookedAt,
        Input::Mood,
        Input::Health,
        Input::GateHold,
        Input::Stop,
        Input::Focus,
        Input::DoingNow,
        Input::Doing,
        Input::DoingMore,
        Input::HowTheySit,
        Input::Zone,
        Input::Character,
        Input::Energy,
        Input::Language,
        Input::Voice,
        Input::Place,
        Input::Meeting,
        Input::HearingHeard,
        Input::UpdateStatus,
        Input::Next,
        Input::Work,
        Input::SignIn,
        Input::Account,
        Input::Consent,
        Input::Hand,
        Input::Motors,
        Input::Mind,
        Input::Talk,
        Input::Answers,
        Input::HandRaised,
        Input::Sudden,
        Input::EyesLight,
        Input::LightShow,
        Input::LightDrawn,
        Input::LightSign,
        Input::LightState,
    ];

    /// The only senders a topic is taken from, when it names them: the
    /// consents come from the voice alone (`ConsentState::WRITERS`), and
    /// whose light it is from `pai-light` alone, as the ring takes it, and
    /// what the mind says of itself from the program that thinks. Off Linux
    /// no sender is named, so there these two are taken as they come.
    pub fn writers(self) -> Option<&'static [pai_bus::Writer]> {
        match self {
            Input::Consent => Some(ConsentState::WRITERS),
            Input::LightShow if cfg!(target_os = "linux") => Some(LIGHT_SHOWN_BY),
            // One that says stop stops every motor: `pai-gate` takes it from here.
            Input::Verdict if cfg!(target_os = "linux") => Some(CallVerdict::WRITERS),
            Input::CallOpen if cfg!(target_os = "linux") => Some(CallOpen::WRITERS),
            Input::BodyNow if cfg!(target_os = "linux") => Some(BodyNow::WRITERS),
            Input::Turns if cfg!(target_os = "linux") => Some(ActTurn::WRITERS),
            Input::Progress if cfg!(target_os = "linux") => Some(ActProgress::WRITERS),
            Input::StopHeard if cfg!(target_os = "linux") => Some(StopHeard::WRITERS),
            Input::Stop if cfg!(target_os = "linux") => Some(GateStop::WRITERS),
            Input::Played if cfg!(target_os = "linux") => Some(SpeakerPlayed::WRITERS),
            Input::Camera if cfg!(target_os = "linux") => Some(GateSenses::WRITERS),
            Input::ForgetMark if cfg!(target_os = "linux") => Some(MemoryPages::WRITERS),
            Input::Skills if cfg!(target_os = "linux") => Some(SkillsChanged::WRITERS),
            Input::Found if cfg!(target_os = "linux") => Some(LookFound::WRITERS),
            Input::Missed if cfg!(target_os = "linux") => Some(Missed::WRITERS),
            Input::ActNow if cfg!(target_os = "linux") => Some(ActNow::WRITERS),
            Input::Lease if cfg!(target_os = "linux") => Some(BodyLease::WRITERS),
            Input::MaySay if cfg!(target_os = "linux") => Some(GateMaySay::WRITERS),
            Input::Care if cfg!(target_os = "linux") => Some(VoiceCare::WRITERS),
            Input::Word if cfg!(target_os = "linux") => Some(HearingWord::WRITERS),
            Input::HeadSent if cfg!(target_os = "linux") => Some(TURNS_THE_HEAD),
            Input::LookedAt if cfg!(target_os = "linux") => Some(LookAt::WRITERS),
            Input::Mind if cfg!(target_os = "linux") => Some(MindState::WRITERS),
            Input::Talk if cfg!(target_os = "linux") => Some(TalkState::WRITERS),
            Input::Senses if cfg!(target_os = "linux") => Some(GateSenses::WRITERS),
            _ => None,
        }
    }

    /// Its topic, and the type it is read as. The contract's topics not yet
    /// in `pai_msgs` are read untyped: a type name of ours that differs from
    /// their writer's would stop pai-world at its start
    /// (`Bus::subscribe_typed`), so each message is read by its shape.
    pub fn topic_and_type(self) -> (&'static str, Option<&'static str>) {
        let (topic, type_name) = match self {
            Input::Posture => return (BodyPosture::TOPIC, None),
            Input::Motors => return (BodyMotors::TOPIC, None),
            Input::Mind => return (MindState::TOPIC, None),
            Input::Talk => return (TalkState::TOPIC, None),
            Input::Answers => (VoiceNow::TOPIC, VoiceNow::TYPE),
            Input::HearingTurn => return (HearingTurn::TOPIC, None),
            Input::HearingLine => return (HearingLine::TOPIC, None),
            Input::Turns => (ActTurn::TOPIC, ActTurn::TYPE),
            Input::Progress => (ActProgress::TOPIC, ActProgress::TYPE),
            Input::ForgetMark => (MemoryPages::TOPIC, MemoryPages::TYPE),
            Input::Found => (LookFound::TOPIC, LookFound::TYPE),
            Input::Volume => (SpeakerVolume::TOPIC, SpeakerVolume::TYPE),
            Input::Skills => (SkillsChanged::TOPIC, SkillsChanged::TYPE),
            Input::Missed => (Missed::TOPIC, Missed::TYPE),
            Input::Online => (Online::TOPIC, Online::TYPE),
            Input::Paused => (Pause::TOPIC, Pause::TYPE),
            Input::ActNow => (ActNow::TOPIC, ActNow::TYPE),
            Input::Lease => (BodyLease::TOPIC, BodyLease::TYPE),
            Input::MaySay => (GateMaySay::TOPIC, GateMaySay::TYPE),
            Input::Care => (VoiceCare::TOPIC, VoiceCare::TYPE),
            Input::Saying => (VoiceSaying::TOPIC, VoiceSaying::TYPE),
            Input::Word => (HearingWord::TOPIC, HearingWord::TYPE),
            Input::Joints => (JointState::TOPIC, JointState::TYPE),
            Input::TasksHold => (TASKS_HOLD, ActHolds::TYPE),
            Input::HeadSent => (body_command::GAZE_TOPIC, body_command::GAZE_TYPE),
            Input::LookedAt => (LookAt::TOPIC, LookAt::TYPE),
            Input::Decision => return (MindDecision::TOPIC, None),
            Input::Focus => return (FocusSeen::TOPIC, None),
            Input::GateHold => return (GateHold::TOPIC, None),
            Input::Stop => (ActRequest::TOPIC, ActRequest::TYPE),
            Input::Verdict => (CallVerdict::TOPIC, CallVerdict::TYPE),
            Input::CallOpen => (CallOpen::TOPIC, CallOpen::TYPE),
            Input::Forgot => (MemoryForgot::TOPIC, MemoryForgot::TYPE),
            Input::ForgotOne => (MemoryForgotOne::TOPIC, MemoryForgotOne::TYPE),
            Input::Mood => (ExpressionState::TOPIC, ExpressionState::TYPE),
            Input::DoingNow => (HumanDoingNow::TOPIC, HumanDoingNow::TYPE),
            Input::Doing => (HumanDoing::TOPIC, HumanDoing::TYPE),
            Input::DoingMore => (HumanDoingMore::TOPIC, HumanDoingMore::TYPE),
            Input::HowTheySit => (HumanPosture::TOPIC, HumanPosture::TYPE),
            Input::Zone => (SetupZone::TOPIC, SetupZone::TYPE),
            Input::Character => (SetupCharacter::TOPIC, SetupCharacter::TYPE),
            Input::Energy => (Energy::TOPIC, Energy::TYPE),
            Input::Language => (SetupLanguage::TOPIC, SetupLanguage::TYPE),
            Input::Voice => (SetupVoice::TOPIC, SetupVoice::TYPE),
            Input::Place => (SetupPlace::TOPIC, SetupPlace::TYPE),
            Input::Meeting => (SetupMeeting::TOPIC, SetupMeeting::TYPE),
            Input::HearingHeard => (pai_msgs::HearingHeard::TOPIC, pai_msgs::HearingHeard::TYPE),
            Input::UpdateStatus => (pai_msgs::UpdateStatus::TOPIC, pai_msgs::UpdateStatus::TYPE),
            Input::Next => (ScheduleNext::TOPIC, ScheduleNext::TYPE),
            Input::Work => (TasksProgress::TOPIC, TasksProgress::TYPE),
            Input::SignIn => (TaskSignIn::TOPIC, TaskSignIn::TYPE),
            Input::Account => (AccountState::TOPIC, AccountState::TYPE),
            Input::Consent => (ConsentState::TOPIC, ConsentState::TYPE),
            Input::Health => (Health::TOPIC, Health::TYPE),
            Input::Gesture => (BodyGesture::TOPIC, BodyGesture::TYPE),
            Input::Touch => (TouchEvent::TOPIC, TouchEvent::TYPE),
            Input::TouchEnded => (TouchEnded::TOPIC, TouchEnded::TYPE),
            Input::Air => (AirState::TOPIC, AirState::TYPE),
            Input::Hand => (Hand::TOPIC, Hand::TYPE),
            Input::HandRaised => (HumanGesture::TOPIC, HumanGesture::TYPE),
            Input::Sudden => (SuddenSound::TOPIC, SuddenSound::TYPE),
            Input::EyesLight => (EyesLight::TOPIC, EyesLight::TYPE),
            Input::LightShow => (LightShow::TOPIC, LightShow::TYPE),
            Input::LightDrawn => (LIGHT_DRAWN, Light::TYPE),
            Input::LightSign => (LightSign::TOPIC, LightSign::TYPE),
            Input::LightState => (Light::TOPICS[1], Light::TYPE),
            Input::Faces => (Faces::TOPIC, Faces::TYPE),
            Input::Bodies => (Bodies::TOPIC, Bodies::TYPE),
            Input::Controls => (ControlsState::TOPIC, ControlsState::TYPE),
            Input::Press => (ControlGesture::TOPIC, ControlGesture::TYPE),
            Input::Hands => (TouchState::TOPIC, TouchState::TYPE),
            Input::StopHeard => (StopHeard::TOPIC, StopHeard::TYPE),
            Input::Camera => (GateSenses::TOPIC, GateSenses::TYPE),
            Input::OwnLight => (Light::TOPICS[0], Light::TYPE),
            Input::BodyNow => (BodyNow::TOPIC, BodyNow::TYPE),
            Input::Desk => (RoomActivity::TOPIC, RoomActivity::TYPE),
            Input::StoodUp => (StoodUp::TOPIC, StoodUp::TYPE),
            Input::Pat => (HeadPet::TOPIC, HeadPet::TYPE),
            Input::Familiar => (HumanFamiliar::TOPIC, HumanFamiliar::TYPE),
            Input::Presence => (RoomPresence::TOPIC, RoomPresence::TYPE),
            Input::NameHeard => (NameHeard::TOPIC, NameHeard::TYPE),
            Input::VoiceState => (VoiceState::TOPIC, VoiceState::TYPE),
            Input::Line => (SaidLine::TOPIC, SaidLine::TYPE),
            Input::Played => (SpeakerPlayed::TOPIC, SpeakerPlayed::TYPE),
            Input::Mute => (VoiceMute::GATE_TOPIC, VoiceMute::TYPE),
            Input::Senses => (GateSenses::TOPIC, GateSenses::TYPE),
            Input::Tasks => (TaskStatus::TOPIC, TaskStatus::TYPE),
            Input::Due => (ScheduleDue::TOPIC, ScheduleDue::TYPE),
            Input::Sound => (SoundClasses::TOPIC, SoundClasses::TYPE),
        };
        (topic, Some(type_name))
    }
}

/// What pai-world has read and passed over, for its diagnostic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Messages taken into the moment.
    pub received: u64,
    /// Payloads that were not their topic's type: passed over unread.
    pub unreadable: u64,
    /// Reads that failed.
    pub failing: u64,
    /// Words of the gate's that fail their own check. Never taken.
    pub refused: u64,
    /// Words of the gate's read after they had run out: the slide was so then, and is not known now.
    /// Never taken.
    pub late: u64,
}

/// What a message is judged by as it is read: the clocks now.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub now_us: u64,
    pub now_unix_ms: u64,
}

impl Clock {
    /// The lamp's clocks, read now.
    pub fn now() -> Self {
        Self {
            now_us: monotonic_us(),
            now_unix_ms: unix_ms(),
        }
    }
}

/// The wall clock, in ms since 1970.
pub fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Takes one message on `input`'s topic into `world`. A payload that is
/// not its type is counted and passed over: nothing of it is said, as it
/// may hold what was heard.
pub fn feed(world: &mut World, input: Input, message: &Message, clock: Clock, counts: &mut Counts) {
    // The body stamps by the time since it started
    // (`docs/bus.md`: a stamp is its writer's own clock), which says nothing
    // beside the others' times and `now_us`: its messages are taken as they come.
    // So is the mute, which the gate says each second by the host's clock, on
    // a scene's desk too.
    let at = match input {
        Input::Gesture | Input::Hand | Input::Motors | Input::Mute | Input::Joints => clock.now_us,
        _ => message.header.at_us,
    };
    // The first state of a voice begun again: the one before it is gone,
    // with the window it kept.
    if message.publisher_restarted && input == Input::Turns {
        world.acts_gone();
    }
    if message.publisher_restarted && input == Input::VoiceState {
        world.voice_gone(at);
    }
    // A mind begun again too fast to have been gone: it says how its talk stands each second.
    if message.publisher_restarted && matches!(input, Input::Talk | Input::Verdict) {
        world.mind_gone();
    }
    let read = match input {
        Input::Senses => return senses(world, message, clock, counts),
        Input::Faces => message.parse::<FacesAged>().map(|v| {
            world.eyes_boot(&message.header.boot, at);
            let age_ms = v.age_ms;
            world.look(v, at);
            if let Some(age_ms) = age_ms {
                world.picture(at.saturating_sub(u64::from(age_ms) * 1_000));
            }
        }),
        Input::Bodies => message.parse::<Bodies>().map(|v| {
            if v.check().is_ok() {
                world.signals.bodies(&v, at);
                let sure = v.bodies.iter().filter(|body| body.shows_somebody());
                if let Some(body) = sure.max_by(|a, b| a.score.total_cmp(&b.score)) {
                    world.body_seen(body, at);
                }
            }
        }),
        Input::Controls => message.parse::<ControlsState>().map(|v| {
            if v.check().is_ok() {
                world.signals.controls(&v, at);
            }
        }),
        Input::Familiar => message
            .parse::<HumanFamiliar>()
            .map(|v| world.familiar(&v, at)),
        Input::Presence => message
            .parse::<RoomPresence>()
            .map(|v| world.presence(&v, at)),
        Input::NameHeard => message.parse::<NameHeard>().map(|v| {
            world.signals.name(&v, at);
        }),
        Input::VoiceState => message.parse::<VoiceState>().map(|v| {
            world.steps.voice(&v, at, &message.header.boot);
            world.voice_state(&v, at);
        }),
        Input::Line => message.parse::<SaidLine>().map(|v| world.line(&v, at)),
        Input::Played => message.parse::<SpeakerPlayed>().map(|v| {
            if v.check().is_ok() {
                world.played(&v, at);
            }
        }),
        Input::Mute => message.parse::<VoiceMute>().map(|v| {
            world.signals.mute(&v, at);
            world.mute(&v, at);
        }),
        Input::Tasks => message.parse::<TaskStatus>().map(|v| {
            world.tasks(&v);
            world.now_said.agents(v);
        }),
        Input::Due => message
            .parse::<ScheduleDue>()
            .map(|v| world.signals.due(&v, at)),
        Input::Sound => message.parse::<SoundClasses>().map(|v| world.sound(&v, at)),
        Input::Gesture => message
            .parse::<BodyGesture>()
            .map(|v| world.gesture(&v, at)),
        Input::Posture => message
            .parse::<BodyPosture>()
            .map(|v| world.posture(&v, at)),
        Input::Touch => message.parse::<TouchEvent>().map(|v| {
            world.signals.touch(&v, at);
            world.touch(&v, at);
        }),
        Input::TouchEnded => message.parse::<TouchEnded>().map(|v| {
            if v.check().is_ok() {
                world.touch_ended(&v, at);
            }
        }),
        Input::Press => message
            .parse::<ControlGesture>()
            .map(|v| world.signals.press(&v)),
        Input::Hands => message.parse::<TouchState>().map(|v| {
            if v.check().is_ok() {
                let lies = world.signals.held(&v, at);
                world.hands_lie(&lies, at);
            }
        }),
        Input::StopHeard => message.parse::<StopHeard>().map(|v| {
            if v.check().is_ok() {
                world.signals.stop_heard(&v, at);
            }
        }),
        Input::Camera => message
            .parse::<GateSenses>()
            .map(|v| world.camera(&v, at))
            .inspect_err(|_| world.signals.camera_gone()),
        Input::BodyNow => message.parse::<BodyNow>().map(|v| {
            if v.check().is_ok() {
                world.signals.body_now(&v, at);
                world.now_said.body(v, at);
            }
        }),
        Input::Desk => message.parse::<RoomActivity>().map(|v| {
            if v.check().is_ok() {
                world.signals.desk(&v, at);
            }
        }),
        Input::StoodUp => message
            .parse::<StoodUp>()
            .map(|v| world.signals.stood_up(&v, at)),
        Input::Pat => message.parse::<HeadPet>().map(|v| {
            if v.check().is_ok() {
                world.signals.pat(&v, at);
                world.patted(&v, at);
            }
        }),
        Input::OwnLight => message.parse::<Light>().map(|v| {
            if v.check().is_ok() {
                world.signals.own_light(&v);
            }
        }),
        Input::Air => message.parse::<AirState>().map(|v| {
            // pai-air stamps from its own start. The bus also gives the time
            // of publication, so a kept reading needn't look new on arrival.
            let age_ms = clock.now_unix_ms.saturating_sub(message.header.at_unix_ms);
            if let Some(sent) = clock.now_us.checked_sub(age_ms.saturating_mul(1_000)) {
                world.air(&v, sent);
                world.now_said.air(v, sent);
            }
        }),
        // The body alone says where a hand is, as pai-controls reads it
        // (`touch_runtime::pushed_now`): anyone else's is passed over.
        Input::Hand | Input::Motors | Input::Joints if message.header.source != BODY => {
            counts.unreadable += 1;
            return;
        }
        Input::Hand => message.parse::<Hand>().map(|v| world.hand(&v, at)),
        Input::Motors => message.parse::<BodyMotors>().map(|v| world.motors(v, at)),
        Input::Mind => message.parse::<MindState>().map(|v| {
            if let Some(near) = v.near.filter(|_| v.check().is_ok()) {
                world.looked_near(&near, at);
            }
            world.signals.mind(v, at);
        }),
        Input::Talk => message
            .parse::<TalkState>()
            .map(|v| world.signals.talk(v, at)),
        Input::Answers => message
            .parse::<VoiceNow>()
            .map(|v| world.signals.answers(&v, at)),
        Input::HandRaised => message
            .parse::<HumanGesture>()
            .map(|v| world.gesture_seen(&v, at)),
        Input::EyesLight => message
            .parse::<EyesLight>()
            .map(|v| world.eyes_light(&v, at)),
        Input::Sudden => message.parse::<SuddenSound>().map(|v| {
            world.signals.sudden(&v, at);
            eprintln!("pai-world: a sudden sound: {}", world.sudden(&v, at));
        }),
        // Said by `pai-hear`.
        Input::HearingTurn => message.parse::<HearingTurn>().map(|v| {
            world.hearing_boot(&message.header.boot);
            if v.check().is_ok() {
                world.steps.turn(&v, at, &message.header.boot);
            }
            world.hearing_turn(&v, at);
        }),
        Input::HearingLine => message.parse::<LineSeen>().and_then(|mut seen| {
            let mut line = message.parse::<HearingLine>();
            let whole = line.as_mut().ok().filter(|line| line.check().is_ok());
            if let Some(line) = whole {
                world.steps.line(line, at, &message.header.boot);
                world.seen_said(line, at);
                seen.faced = line.faced;
                world.hearing_line(&seen, at);
                world.line_over(line, at);
            } else {
                world.hearing_line(&seen, at);
            }
            line.map(|_| ())
        }),
        Input::Verdict => message.parse::<CallVerdict>().map(|v| {
            if v.check().is_ok() {
                world.verdict(&v, at);
            }
        }),
        Input::CallOpen => message.parse::<CallOpen>().map(|said| {
            if said.check().is_ok() {
                world.signals.opens(&said, at);
            }
        }),
        // By the clock here, whatever memory's own is: what was read by now is from before it.
        Input::Forgot => message
            .parse::<MemoryForgot>()
            .map(|_| world.forget(clock.now_us, message.header.at_us)),
        Input::ForgotOne => message
            .parse::<MemoryForgotOne>()
            .map(|_| world.forget(clock.now_us, message.header.at_us)),
        Input::Mood => message.parse::<ExpressionState>().map(|v| {
            // As the ring and the ears take it: not with Expression switched off.
            world.now_said.asleep(v.asleep.map(|_| v.says_asleep()), at);
            if let Some(mood) = v.mood {
                world.mood(mood, at);
            }
        }),
        Input::Health => message.parse::<Health>().map(|v| world.health(&v, at)),
        Input::GateHold => message.parse::<GateHold>().map(|v| world.gate_hold(&v, at)),
        // What anybody else asks there is no stop.
        Input::Stop => message.parse::<ActRequest>().map(|_| {
            if let Some(stop) = GateStop::read(message) {
                world.signals.stopped(&stop);
            }
        }),
        Input::LightShow => message.parse::<LightShow>().map(|v| {
            if v.check().is_ok() {
                world.light_show(&v, at, clock.now_us, clock.now_unix_ms);
                world.now_said.most_light_asked(v.more_at_ms, at);
            }
        }),
        Input::LightDrawn => message.parse::<Light>().map(|v| {
            world.now_said.light_drawn(v.clone(), at);
            world.light_drawn(v, at);
        }),
        Input::LightSign => message.parse::<LightSign>().map(|v| {
            if v.check().is_ok() {
                world.light_sign(v, at);
            }
        }),
        Input::LightState => message.parse::<Light>().map(|v| {
            world.now_said.light_kept(v.clone(), at);
            world.light_kept(v, at);
        }),
        Input::Focus => message.parse::<FocusSeen>().map(|v| world.focus(&v, at)),
        Input::DoingNow => message
            .parse::<HumanDoingNow>()
            .map(|v| world.doing_now(&v, at)),
        Input::Doing => message.parse::<HumanDoing>().map(|v| {
            if v.check().is_ok() {
                world.last_seen_doing(&v, at);
            }
        }),
        Input::DoingMore => message
            .parse::<HumanDoingMore>()
            .map(|v| world.seen_doing_more(&v, at)),
        Input::HowTheySit => message.parse::<HumanPosture>().map(|v| {
            if v.check().is_ok() {
                world.how_they_sit(&v, at);
            }
        }),
        Input::Zone => message.parse::<SetupZone>().map(|v| {
            if v.check().is_ok() {
                world.me.said(|me| me.zone = Some(v.clone()));
                world.zone(v);
            }
        }),
        Input::Character => message
            .parse::<SetupCharacter>()
            .map(|v| world.me.said(|me| me.character = Some(v))),
        Input::Energy => message
            .parse::<Energy>()
            .map(|v| world.me.said(|me| me.energy = Some(v))),
        Input::Language => message
            .parse::<SetupLanguage>()
            .map(|v| world.me.said(|me| me.language = Some(v))),
        Input::Voice => message
            .parse::<SetupVoice>()
            .map(|v| world.me.said(|me| me.voice = Some(v))),
        Input::Place => message
            .parse::<SetupPlace>()
            .map(|v| world.me.said(|me| me.place = Some(v))),
        Input::HearingHeard => {
            if message.publisher_restarted || message.expired {
                world.hearing_stopped();
            }
            message.parse::<pai_msgs::HearingHeard>().map(|v| {
                if !message.expired && v.check().is_ok() {
                    world.steps.heard(&v, at, &message.header.boot);
                    world.heard_through(v.until_us, clock.now_us);
                }
            })
        }
        Input::UpdateStatus => {
            // The updater uses the wall clock, including for the kept value at startup.
            let age = clock.now_unix_ms.saturating_sub(message.header.at_unix_ms);
            let left = pai_msgs::UpdateStatus::LASTING.saturating_sub(Duration::from_millis(age));
            world.update_phase(None);
            message.parse::<pai_msgs::UpdateStatus>().map(|status| {
                if !message.expired && !left.is_zero() && status.round.is_some() {
                    let until = clock.now_us.saturating_add(crate::signals::us(left));
                    let phase = serde_json::from_value(serde_json::Value::String(status.now)).ok();
                    world.update_phase(phase.map(|p| (until, p)));
                }
            })
        }
        Input::Meeting => message.parse::<SetupMeeting>().map(|v| {
            if v.check().is_ok() {
                world.now_said.meeting(v);
                world.meeting(v);
            }
        }),
        Input::Work => message.parse::<TasksProgress>().map(|v| {
            if v.check().is_ok() {
                world.work(v);
                world.work_by(&message.header.boot);
            }
        }),
        Input::SignIn => message.parse::<TaskSignIn>().map(|v| {
            if v.check().is_ok() {
                world.sign_in(v);
            }
        }),
        Input::Account => message
            .parse::<AccountState>()
            .map(|v| world.account(v, at)),
        Input::Next => message.parse::<ScheduleNext>().map(|v| {
            if v.check().is_ok() {
                world.next(v, at);
            }
        }),
        Input::Consent => match message.parse::<ConsentState>() {
            Ok(consent) if consent.check().is_ok() => {
                world.consent(&consent, at);
                Ok(())
            }
            _ => {
                counts.unreadable += 1;
                return;
            }
        },
        Input::Turns => message.parse::<ActTurn>().map(|turn| {
            if turn.check().is_ok() {
                world.act_turn(&turn);
            }
        }),
        Input::Progress => match message.parse::<ActProgress>() {
            Ok(act) if act.check().is_ok() => {
                world.act_goes(&act);
                Ok(())
            }
            _ => {
                counts.unreadable += 1;
                return;
            }
        },
        Input::Volume => (message.parse()).map(|v| world.now_said.volume(v)),
        Input::Skills => message.parse::<SkillsChanged>().map(|_| ()),
        Input::Online => (message.parse()).map(|v| world.now_said.online(v, at)),
        Input::Paused => (message.parse()).map(|v| world.now_said.paused(v)),
        Input::ActNow => (message.parse()).map(|v| world.now_said.acts(v, at)),
        Input::TasksHold => (message.parse()).map(|v| world.now_said.tasks_hold(v)),
        Input::Lease => (message.parse()).map(|v| world.now_said.lease(v, at)),
        Input::MaySay => (message.parse()).map(|v| world.now_said.may_say(v, at)),
        Input::Care => (message.parse()).map(|v| world.now_said.care(v)),
        Input::Saying => (message.parse()).map(|v| world.now_said.saying(v)),
        Input::Word => (message.parse()).map(|v| world.now_said.word(v, at)),
        // Of where the head goes only what it is for: the rest is the body's.
        Input::HeadSent => message.json().map(|aim| {
            let look = aim["thing"]["look"].as_u64();
            let look = look.and_then(|look| u32::try_from(look).ok());
            world.now_said.head_sent(at, look);
        }),
        Input::Joints => (message.parse()).map(|v| world.now_said.joints(&v, at)),
        Input::ForgetMark => message.parse::<MemoryPages>().map(|v| {
            if v.check().is_ok() {
                world.forgot_mark(&v.forgot, at, message.header.at_us);
            }
        }),
        Input::Found => message.parse::<LookFound>().map(|v| {
            if v.check().is_ok() {
                world.found(v);
            }
        }),
        Input::Missed => message.parse::<Missed>().and_then(|missed| {
            if missed.check().is_ok() {
                self::missed(world, missed, at)?;
            }
            Ok(())
        }),
        Input::LookedAt => message.parse::<LookAt>().map(|v| {
            if v.check().is_ok() {
                let ago_ms = clock.now_us.saturating_sub(v.at_us) / 1_000;
                world.looked(&v, clock.now_unix_ms.saturating_sub(ago_ms));
            }
        }),
        Input::Decision => message.parse::<MindDecision>().map(|v| {
            if v.check().is_ok() {
                world.decision(&v, at);
            }
        }),
    };
    match read {
        Ok(()) => {
            world.said_on(input.topic_and_type().0, at);
            counts.received += 1;
        }
        Err(_) => counts.unreadable += 1,
    }
}

/// What was said while this program was gone, taken as if it had come then. What stands in the list already is passed over: it may have been read by the
/// one before this, and taken over from it.
fn missed(world: &mut World, missed: Missed, told_us: u64) -> std::io::Result<()> {
    let (at, body) = (missed.at_us, missed.body);
    let named = |field: &str| body[field].as_str().map(str::to_owned);
    match missed.topic.as_str() {
        HearingLine::TOPIC => {
            let mut seen: LineSeen = serde_json::from_value(body.clone())?;
            let mut line: HearingLine = serde_json::from_value(body)?;
            // Its better words come under the same name: only what says nothing else is known.
            if line.check().is_ok() && !world.tells_line(&line) {
                // Whoever goes by the steps takes it from there: a question that ended in the gap is judged and answered.
                if let Some(boot) = &missed.boot {
                    world.steps.line_missed(&line, at, boot, told_us);
                }
                world.seen_said(&mut line, at);
                seen.faced = line.faced;
                world.hearing_line(&seen, at);
                world.line_over(&line, at);
            }
        }
        SaidLine::TOPIC => {
            let kind = pai_msgs::WorldEventKind::Said;
            if !named("ask").is_some_and(|ask| world.tells(kind, &ask)) {
                world.line(&serde_json::from_value(body)?, at);
            }
        }
        LookFound::TOPIC => {
            let found: LookFound = serde_json::from_value(body)?;
            if found.check().is_ok() && !world.tells_find(&found) {
                world.found(found);
            }
        }
        CallVerdict::TOPIC => {
            let verdict: CallVerdict = serde_json::from_value(body)?;
            if verdict.check().is_ok() {
                world.verdict(&verdict, at);
            }
        }
        MindDecision::TOPIC => {
            let decision: MindDecision = serde_json::from_value(body)?;
            if decision.check().is_ok() {
                world.decision(&decision, at);
            }
        }
        _ => {
            let kind = pai_msgs::WorldEventKind::Outcome;
            let act: ActProgress = serde_json::from_value(body)?;
            if act.check().is_ok() && !world.tells(kind, &act.id) {
                world.act_goes(&act);
            }
        }
    }
    Ok(())
}

/// The gate's word on the senses, taken only while it lasts: one read later is of a slide that may have
/// moved since, so it stays unknown.
fn senses(world: &mut World, message: &Message, clock: Clock, counts: &mut Counts) {
    match message.parse::<GateSenses>() {
        Err(_) => counts.unreadable += 1,
        Ok(senses) if senses.check().is_err() => counts.refused += 1,
        Ok(_) if message.header.expired_at(clock.now_unix_ms) => counts.late += 1,
        Ok(senses) => {
            world.senses(&senses, message.header.at_us);
            counts.received += 1;
        }
    }
}

/// `input`'s source is gone now. The states said only when they change,
/// whose publishers say they are alive between changes, are not known
/// without them; the rest are events, or run out by their own age.
pub fn gone(world: &mut World, input: Input, now_us: u64) {
    match input {
        Input::VoiceState => {
            world.steps.voice_gone();
            world.voice_gone(now_us);
        }
        Input::Camera => {
            world.signals.camera_gone();
            world.hearing_stopped();
        }
        Input::HearingHeard => {
            world.steps.hearing_gone();
            world.hearing_stopped();
        }
        Input::UpdateStatus => world.update_phase(None),
        Input::HearingTurn => world.hearing_gone(),
        Input::Verdict | Input::Talk => world.mind_gone(),
        Input::Work => world.tasks_gone(),
        // One under way that nobody goes on with is none.
        Input::SignIn => world.sign_in_gone(),
        Input::Gesture => world.body_gone(now_us),
        _ => {}
    }
}

/// Takes what is waiting on every topic, without waiting, and what the bus
/// says of each topic's source. True if anything was read.
pub fn look(world: &mut World, ears: &mut [(Input, Subscriber)], counts: &mut Counts) -> bool {
    let now = || (monotonic_us(), unix_ms());
    look_on(world, ears, None, counts, &now)
}

/// [`look`], on the clocks `now` gives, `(monotonic_us, unix_ms)`: the
/// host's, or the virtual lamp's scripted desk's (`--clock-file`, Brain v3's
/// rig), so a message stamped on the desk's clock is judged on it. With `ready`, as a wait on the
/// same `ears` gave it, only at those with a message waiting; without, at every one.
pub fn look_on(
    world: &mut World,
    ears: &mut [(Input, Subscriber)],
    ready: Option<&pai_bus::Ready>,
    counts: &mut Counts,
    now: &dyn Fn() -> (u64, u64),
) -> bool {
    let clock = || {
        let (now_us, now_unix_ms) = now();
        Clock {
            now_us,
            now_unix_ms,
        }
    };
    let mut any = false;
    for (at, (input, subscriber)) in ears.iter_mut().enumerate() {
        if ready.is_some_and(|ready| ready.one.get(at) == Some(&false)) {
            continue;
        }
        let input = *input;
        // Of the slide's readings waiting, the newest is the truth: each
        // is whole, as the voice's own reader takes them.
        let mut newest_slide = None;
        for _ in 0..MOST_AT_ONCE {
            match subscriber.recv(Duration::ZERO) {
                Ok(Some(message)) => {
                    any = true;
                    if input == Input::Senses {
                        newest_slide = Some(message);
                    } else {
                        feed(world, input, &message, clock(), counts);
                    }
                }
                Ok(None) => break,
                Err(_) => {
                    counts.failing += 1;
                    break;
                }
            }
        }
        if let Some(message) = newest_slide {
            feed(world, input, &message, clock(), counts);
        }
        // Gone now, by the bus's latest word on the source: a gone and a
        // back noticed together are a source that began again, whose new
        // messages were just taken.
        let notices = subscriber.notices();
        let (topic, _) = input.topic_and_type();
        let promises = subscriber.declaration().map(|it| it.period().is_some());
        world.now_said.the_bus_says(topic, promises, &notices);
        let gone_now = notices
            .into_iter()
            .rev()
            .find(|notice| matches!(notice, Notice::SourceGone | Notice::SourceBack))
            == Some(Notice::SourceGone);
        // A hearing begun again too fast to have been gone, in the middle of a line.
        let another = input == Input::HearingTurn
            && ready.is_none()
            && world.owed_by_hearing().is_some_and(|owes| {
                (subscriber.sources()).is_ok_and(|all| {
                    // With nobody there at all the bus says itself that it is gone.
                    !all.is_empty() && all.iter().all(|one| one.boot != owes)
                })
            });
        if gone_now || another {
            gone(world, input, now().0);
        }
    }
    any
}
