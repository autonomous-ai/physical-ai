//! Reading the senses' topics into a [`World`] (#9154): which topics, how
//! each message is taken, and what a source gone means for the states that
//! only it says.
use crate::World;
use crate::contract::{
    BodyPosture, FocusSeen, GateHold, HearingTurn, Impulses, LineSeen, MindDecision, RobotOutcome,
};
use pai_bus::{Message, Notice, Subscriber, monotonic_us};
use pai_msgs::{
    ActProgress, ActTurn, ActionDone, AirState, Bodies, BodyGesture, BodyMotors, BodyNow,
    CallVerdict, ConsentState, ControlGesture, ControlsState, ExpressionState, EyesLight, Faces,
    FacesAged, GateSenses, Hand, HeadPet, Health, HearingLine, HumanDoing, HumanDoingMore,
    HumanDoingNow, HumanFamiliar, HumanGesture, HumanPosture, Light, LightShow, MemoryForgot,
    MemoryForgotOne, MicrophonePrivacy, MindState, NameHeard, RoomActivity, RoomPresence, SaidLine,
    ScheduleDue, ScheduleNext, SetupMeeting, SetupZone, SoundClasses, Speech, StoodUp, StopHeard,
    SuddenSound, TalkState, TaskSignIn, TaskStatus, TasksProgress, TouchEvent, TouchState,
    VoiceMute, VoiceNow, VoicePlayout, VoiceState,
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
    NameRising,
    /// `name/nearing`: something like the name, from its first sign (contract 0.259).
    NameNearing,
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
    Said,
    Line,
    Playout,
    Mute,
    Privacy,
    Tasks,
    Due,
    Sound,
    /// Brain v3: the body's gestures, for the outcome bridge.
    Gesture,
    /// Brain v3: the command servers' receipts, for the outcome bridge.
    Action,
    /// Brain v3: `body/posture`.
    Posture,
    /// Brain v3: `controls/touch`.
    Touch,
    /// Brain v3: `air/state`.
    Air,
    /// Brain v3: `hearing/turn`.
    HearingTurn,
    /// Brain v3: `hearing/line`, a line over: what was said goes to `happened` alone.
    HearingLine,
    /// Brain v3: `call/verdict`, whether a line was for the lamp.
    Verdict,
    /// `memory/forgot` and `memory/forgot_one`: what was said before goes.
    Forgot,
    ForgotOne,
    /// Brain v3: `robot/outcome`, for a skill's run, work and an app's tool: an act's end is on `act/progress`.
    Outcome,
    /// Brain v3: `act/progress`, how each of the lamp's own acts goes (contract 0.216).
    Progress,
    /// Brain v3: `act/turns`, which asks are acts of the library's: told before any piece of one, a
    /// piece `pai-act` passes over too, of which `act/progress` has no `started`.
    Turns,
    /// Brain v3: `mind/decision`, the cause of the reply to a line.
    Decision,
    /// Brain v3: `expression/state`, for what the lamp feels.
    Mood,
    /// Brain v3: `robot/health`.
    Health,
    /// Brain v3: `skills/impulses`, what the lamp waits on.
    Impulses,
    /// Brain v3: `gate/hold`.
    GateHold,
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
    /// `setup/meeting`: what a new lamp has met.
    Meeting,
    /// `schedule/next`: the timers and reminders still to come.
    Next,
    /// `tasks/progress`: the work started, how each piece stands and who asked for it.
    Work,
    /// `tasks/sign_in`: how far signing a person's computer in has come.
    SignIn,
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
    /// Brain v3: `light/state`, the person's own light as the ring keeps it.
    LightState,
}

impl Input {
    pub const ALL: [Input; 66] = [
        Input::Faces,
        Input::Bodies,
        Input::Familiar,
        Input::Presence,
        Input::NameNearing,
        Input::NameRising,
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
        Input::VoiceState,
        Input::Said,
        Input::Line,
        Input::Playout,
        Input::Mute,
        Input::Privacy,
        Input::Tasks,
        Input::Due,
        Input::Sound,
        Input::Gesture,
        Input::Action,
        Input::Posture,
        Input::Touch,
        Input::Air,
        Input::HearingTurn,
        Input::HearingLine,
        Input::Verdict,
        Input::Forgot,
        Input::ForgotOne,
        // An act's turn before its pieces' ends: with both waiting, a look reads one after the other.
        Input::Turns,
        Input::Progress,
        Input::Outcome,
        Input::Decision,
        Input::Mood,
        Input::Health,
        Input::Impulses,
        Input::GateHold,
        Input::Focus,
        Input::DoingNow,
        Input::Doing,
        Input::DoingMore,
        Input::HowTheySit,
        Input::Zone,
        Input::Meeting,
        Input::Next,
        Input::Work,
        Input::SignIn,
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
            Input::BodyNow if cfg!(target_os = "linux") => Some(BodyNow::WRITERS),
            Input::Turns if cfg!(target_os = "linux") => Some(ActTurn::WRITERS),
            Input::Progress if cfg!(target_os = "linux") => Some(ActProgress::WRITERS),
            Input::StopHeard if cfg!(target_os = "linux") => Some(StopHeard::WRITERS),
            Input::Camera if cfg!(target_os = "linux") => Some(GateSenses::WRITERS),
            Input::Mind if cfg!(target_os = "linux") => Some(MindState::WRITERS),
            Input::Talk if cfg!(target_os = "linux") => Some(TalkState::WRITERS),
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
            Input::Outcome => return (RobotOutcome::TOPIC, None),
            Input::Turns => (ActTurn::TOPIC, ActTurn::TYPE),
            Input::Progress => (ActProgress::TOPIC, ActProgress::TYPE),
            Input::Decision => return (MindDecision::TOPIC, None),
            Input::Focus => return (FocusSeen::TOPIC, None),
            Input::Impulses => return (Impulses::TOPIC, None),
            Input::GateHold => return (GateHold::TOPIC, None),
            Input::Verdict => (CallVerdict::TOPIC, CallVerdict::TYPE),
            Input::Forgot => (MemoryForgot::TOPIC, MemoryForgot::TYPE),
            Input::ForgotOne => (MemoryForgotOne::TOPIC, MemoryForgotOne::TYPE),
            Input::Mood => (ExpressionState::TOPIC, ExpressionState::TYPE),
            Input::DoingNow => (HumanDoingNow::TOPIC, HumanDoingNow::TYPE),
            Input::Doing => (HumanDoing::TOPIC, HumanDoing::TYPE),
            Input::DoingMore => (HumanDoingMore::TOPIC, HumanDoingMore::TYPE),
            Input::HowTheySit => (HumanPosture::TOPIC, HumanPosture::TYPE),
            Input::Zone => (SetupZone::TOPIC, SetupZone::TYPE),
            Input::Meeting => (SetupMeeting::TOPIC, SetupMeeting::TYPE),
            Input::Next => (ScheduleNext::TOPIC, ScheduleNext::TYPE),
            Input::Work => (TasksProgress::TOPIC, TasksProgress::TYPE),
            Input::SignIn => (TaskSignIn::TOPIC, TaskSignIn::TYPE),
            Input::Consent => (ConsentState::TOPIC, ConsentState::TYPE),
            Input::Health => (Health::TOPIC, Health::TYPE),
            Input::Gesture => (BodyGesture::TOPIC, BodyGesture::TYPE),
            Input::Action => (ActionDone::TOPIC, ActionDone::TYPE),
            Input::Touch => (TouchEvent::TOPIC, TouchEvent::TYPE),
            Input::Air => (AirState::TOPIC, AirState::TYPE),
            Input::Hand => (Hand::TOPIC, Hand::TYPE),
            Input::HandRaised => (HumanGesture::TOPIC, HumanGesture::TYPE),
            Input::Sudden => (SuddenSound::TOPIC, SuddenSound::TYPE),
            Input::EyesLight => (EyesLight::TOPIC, EyesLight::TYPE),
            Input::LightShow => (LightShow::TOPIC, LightShow::TYPE),
            Input::LightDrawn => (LIGHT_DRAWN, Light::TYPE),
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
            Input::NameRising => (NameHeard::RISING_TOPIC, NameHeard::TYPE),
            Input::NameNearing => (NameHeard::NEARING_TOPIC, NameHeard::TYPE),
            Input::NameHeard => (NameHeard::TOPIC, NameHeard::TYPE),
            Input::VoiceState => (VoiceState::TOPIC, VoiceState::TYPE),
            Input::Said => (Speech::TOPICS[1], Speech::TYPE),
            Input::Line => (SaidLine::TOPIC, SaidLine::TYPE),
            Input::Playout => (VoicePlayout::TOPIC, VoicePlayout::TYPE),
            Input::Mute => (VoiceMute::GATE_TOPIC, VoiceMute::TYPE),
            Input::Privacy => (MicrophonePrivacy::TOPIC, MicrophonePrivacy::TYPE),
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
    /// Slide readings the voice's own check refuses: an unsound lease,
    /// another boot's, or a message and lease that disagree. Never taken.
    pub refused: u64,
    /// Sound slide readings whose lease had run out when they were read:
    /// the slide was so then, and is not known now. Never taken.
    pub late: u64,
}

/// What a message is judged by as it is read: the lamp's boot, whose
/// monotonic clock a slide reading's lease runs on, and the clocks now.
#[derive(Clone, Copy, Debug)]
pub struct Clock<'a> {
    /// `pai_bus::kernel_boot_id`, the id the voice's reader checks a lease
    /// by. None where it cannot be read: then no reading of the slide is
    /// taken, and it stays unknown.
    pub boot: Option<&'a str>,
    pub now_us: u64,
    pub now_unix_ms: u64,
}

impl<'a> Clock<'a> {
    /// The lamp's clocks, read now.
    pub fn now(boot: Option<&'a str>) -> Self {
        Self {
            boot,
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
pub fn feed(
    world: &mut World,
    input: Input,
    message: &Message,
    clock: Clock<'_>,
    counts: &mut Counts,
) {
    // The body and the air sensor stamp by the time since they started
    // (`docs/bus.md`: a stamp is its writer's own clock), which says nothing
    // beside the others' times and `now_us`: theirs are taken as they come.
    // So is the mute, which the gate says each second by the host's clock, on
    // a scene's desk too.
    let at = match input {
        Input::Gesture | Input::Hand | Input::Motors | Input::Air | Input::Mute => clock.now_us,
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
        Input::Privacy => return slide(world, message, clock, counts),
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
                if v.bodies.iter().any(pai_msgs::Body::shows_somebody) {
                    world.body_seen(at);
                }
            }
        }),
        Input::Controls => message.parse::<ControlsState>().map(|v| {
            if v.check().is_ok() {
                world.signals.controls(&v, at);
            }
        }),
        Input::NameRising => message
            .parse::<NameHeard>()
            .map(|v| world.signals.name(&v, false, at)),
        Input::NameNearing => message
            .parse::<NameHeard>()
            .map(|v| world.signals.nearly_name(&v, at)),
        Input::Familiar => message
            .parse::<HumanFamiliar>()
            .map(|v| world.familiar(&v, at)),
        Input::Presence => message
            .parse::<RoomPresence>()
            .map(|v| world.presence(&v, at)),
        Input::NameHeard => message.parse::<NameHeard>().map(|v| {
            world.signals.name(&v, true, at);
            world.name_heard(at);
        }),
        Input::VoiceState => message
            .parse::<VoiceState>()
            .map(|v| world.voice_state(&v, at)),
        Input::Said => message.parse::<Speech>().map(|v| world.said(&v, at)),
        Input::Line => message.parse::<SaidLine>().map(|v| world.line(&v, at)),
        Input::Playout => message
            .parse::<VoicePlayout>()
            .map(|v| world.playout(&v, at)),
        Input::Mute => message.parse::<VoiceMute>().map(|v| {
            world.signals.mute(&v, at);
            world.mute(&v, at);
        }),
        Input::Tasks => message.parse::<TaskStatus>().map(|v| world.tasks(&v)),
        Input::Due => message.parse::<ScheduleDue>().map(|v| {
            world.signals.due(&v);
            world.due(&v, at);
        }),
        Input::Sound => message.parse::<SoundClasses>().map(|v| world.sound(&v, at)),
        Input::Gesture => message
            .parse::<BodyGesture>()
            .map(|v| world.gesture(&v, at)),
        Input::Action => match ActionDone::from_message(message) {
            Ok(done) => {
                world.action(&done, at);
                Ok(())
            }
            Err(_) => {
                counts.unreadable += 1;
                return;
            }
        },
        Input::Posture => message
            .parse::<BodyPosture>()
            .map(|v| world.posture(&v, at)),
        Input::Touch => message.parse::<TouchEvent>().map(|v| {
            world.signals.touch(&v);
            world.touch(&v, at);
        }),
        Input::Press => message
            .parse::<ControlGesture>()
            .map(|v| world.signals.press(&v)),
        Input::Hands => message.parse::<TouchState>().map(|v| {
            if v.check().is_ok() {
                world.signals.held(&v, at);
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
            }
        }),
        Input::OwnLight => message.parse::<Light>().map(|v| {
            if v.check().is_ok() {
                world.signals.own_light(&v);
            }
        }),
        Input::Air => message.parse::<AirState>().map(|v| world.air(&v, at)),
        // The body alone says where a hand is, as pai-controls reads it
        // (`touch_runtime::pushed_now`): anyone else's is passed over.
        Input::Hand | Input::Motors if message.header.source != BODY => {
            counts.unreadable += 1;
            return;
        }
        Input::Hand => message.parse::<Hand>().map(|v| world.hand(&v, at)),
        Input::Motors => message.parse::<BodyMotors>().map(|v| world.motors(v, at)),
        Input::Mind => message
            .parse::<MindState>()
            .map(|v| world.signals.mind(v, at)),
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
        // Said by the voice (`pai-voice`'s `hearing.rs`).
        Input::HearingTurn => message.parse::<HearingTurn>().map(|v| {
            world.hearing_boot(&message.header.boot);
            world.hearing_turn(&v, at);
        }),
        Input::HearingLine => message.parse::<LineSeen>().and_then(|mut seen| {
            let mut line = message.parse::<HearingLine>();
            let whole = line.as_mut().ok().filter(|line| line.check().is_ok());
            if let Some(line) = whole {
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
        // By the clock here, whatever memory's own is: what was read by now is from before it.
        Input::Forgot => message
            .parse::<MemoryForgot>()
            .map(|_| world.forget(clock.now_us, message.header.at_us)),
        Input::ForgotOne => message
            .parse::<MemoryForgotOne>()
            .map(|_| world.forget(clock.now_us, message.header.at_us)),
        Input::Mood => message.parse::<ExpressionState>().map(|v| {
            if let Some(mood) = v.mood {
                world.mood(mood, at);
            }
        }),
        Input::Health => message.parse::<Health>().map(|v| world.health(&v, at)),
        Input::Impulses => message.parse::<Impulses>().map(|v| world.impulses(&v, at)),
        Input::GateHold => message.parse::<GateHold>().map(|v| world.gate_hold(&v, at)),
        Input::LightShow => message.parse::<LightShow>().map(|v| {
            if v.check().is_ok() {
                world.light_show(&v, at, clock.now_us, clock.now_unix_ms);
            }
        }),
        Input::LightDrawn => message.parse::<Light>().map(|v| world.light_drawn(v, at)),
        Input::LightState => message.parse::<Light>().map(|v| world.light_kept(v, at)),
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
                world.zone(v);
            }
        }),
        Input::Meeting => message.parse::<SetupMeeting>().map(|v| {
            if v.check().is_ok() {
                world.meeting(v);
            }
        }),
        Input::Work => message.parse::<TasksProgress>().map(|v| {
            if v.check().is_ok() {
                world.work(v);
            }
        }),
        Input::SignIn => message.parse::<TaskSignIn>().map(|v| {
            if v.check().is_ok() {
                world.sign_in(v);
            }
        }),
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
        // What pai-world published itself it took in as it made it.
        Input::Progress if message.header.source == crate::OUTCOMES => return,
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
        Input::Decision => message.parse::<MindDecision>().map(|v| {
            if v.check().is_ok() {
                world.decision(&v);
            }
        }),
        // What pai-world published itself it took in as it made it.
        Input::Outcome if message.header.source == crate::OUTCOMES => return,
        Input::Outcome => match message.parse::<RobotOutcome>() {
            Ok(outcome) if outcome.check().is_ok() => {
                // An act's end comes on `act/progress`: here, a skill's run, work and an app's tool.
                if ActProgress::of(&outcome).is_none() {
                    world.outcome(&outcome);
                }
                Ok(())
            }
            _ => {
                counts.unreadable += 1;
                return;
            }
        },
    };
    match read {
        Ok(()) => counts.received += 1,
        Err(_) => counts.unreadable += 1,
    }
}

/// A reading of the slide is taken only as the voice's own reader takes it
/// (`privacy_bus::LeaseReader`): `MicrophonePrivacy::from_message` on this
/// boot's clock, now. That refuses an unsound lease, one of another boot,
/// and a message whose header and lease disagree (#9161). A refused or late
/// reading stays out of the moment, so the slide stays unknown.
fn slide(world: &mut World, message: &Message, clock: Clock<'_>, counts: &mut Counts) {
    if message.parse::<MicrophonePrivacy>().is_err() {
        counts.unreadable += 1;
        return;
    }
    let Some(boot) = clock.boot else {
        counts.refused += 1;
        return;
    };
    match MicrophonePrivacy::from_message(message, boot, clock.now_us, clock.now_unix_ms) {
        Ok(privacy) => {
            world.privacy(&privacy, message.header.at_us);
            counts.received += 1;
        }
        Err(_) => {
            // Sound as it was sent, and only read after its lease ran out.
            let header = &message.header;
            let late =
                MicrophonePrivacy::from_message(message, boot, header.at_us, header.at_unix_ms)
                    .is_ok_and(|privacy| {
                        clock.now_us >= privacy.expires_at_us
                            || header.expired_at(clock.now_unix_ms)
                    });
            if late {
                counts.late += 1;
            } else {
                counts.refused += 1;
            }
        }
    }
}

/// `input`'s source is gone now. The states said only when they change,
/// whose publishers say they are alive between changes, are not known
/// without them; the rest are events, or run out by their own age.
pub fn gone(world: &mut World, input: Input, now_us: u64) {
    match input {
        Input::VoiceState => world.voice_gone(now_us),
        Input::Camera => world.signals.camera_gone(),
        Input::HearingTurn => world.hearing_gone(),
        Input::Verdict | Input::Talk => world.mind_gone(),
        _ => {}
    }
}

/// Takes what is waiting on every topic, without waiting, and what the bus
/// says of each topic's source. True if anything was read.
pub fn look(
    world: &mut World,
    ears: &mut [(Input, Subscriber)],
    boot: Option<&str>,
    counts: &mut Counts,
) -> bool {
    let now = || (monotonic_us(), unix_ms());
    look_on(world, ears, None, boot, counts, &now)
}

/// [`look`], on the clocks `now` gives, `(monotonic_us, unix_ms)`: the
/// host's, or the virtual lamp's scripted desk's (`--clock-file`, Brain v3's
/// rig), so a message stamped on the desk's clock is judged on it. With `ready`, as a wait on the
/// same `ears` gave it, only at those with a message waiting; without, at every one.
pub fn look_on(
    world: &mut World,
    ears: &mut [(Input, Subscriber)],
    ready: Option<&pai_bus::Ready>,
    boot: Option<&str>,
    counts: &mut Counts,
    now: &dyn Fn() -> (u64, u64),
) -> bool {
    let clock = |boot| {
        let (now_us, now_unix_ms) = now();
        Clock {
            boot,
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
                    if input == Input::Privacy {
                        newest_slide = Some(message);
                    } else {
                        feed(world, input, &message, clock(boot), counts);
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
            feed(world, input, &message, clock(boot), counts);
        }
        // Gone now, by the bus's latest word on the source: a gone and a
        // back noticed together are a source that began again, whose new
        // messages were just taken.
        let gone_now = subscriber
            .notices()
            .into_iter()
            .rev()
            .find(|notice| matches!(notice, Notice::SourceGone | Notice::SourceBack))
            == Some(Notice::SourceGone);
        // A hearing begun again too fast to have been gone, in the middle of a line.
        let another = input == Input::HearingTurn
            && ready.is_none()
            && world.owed_by_hearing().is_some_and(|owes| {
                (subscriber.sources()).is_ok_and(|all| all.iter().all(|one| one.boot != owes))
            });
        if gone_now || another {
            gone(world, input, now().0);
        }
    }
    any
}
