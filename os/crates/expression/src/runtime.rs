//! Bus transport around the injected-clock engine. No hardware is opened.
use crate::{Catalogue, Engine, Input, Output};
use pai_bus::{Bus, Message, Publisher, Subscriber};
use pai_msgs::{
    ClockStamp, ControlGesture, Diagnostic, ExpressionBody, ExpressionState, Faces, JointState,
    Level, Light, NameHeard, PersonActivity, RoomState, ScheduleDue, Speech, SuddenSound,
    TouchEvent, TouchState, VoiceMute, VoicePlayout, VoiceProgress, VoiceSound, VoiceState,
    VoiceTiming,
};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{SyncSender, TrySendError, sync_channel},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// Every input has a separate bounded drain so noisy text cannot starve a stop.
pub const INPUTS: [(&str, &str); 17] = [
    (VoiceTiming::TOPIC, VoiceTiming::TYPE),
    (VoiceProgress::TOPIC, VoiceProgress::TYPE),
    (VoicePlayout::TOPIC, VoicePlayout::TYPE),
    (VoiceSound::TOPIC, VoiceSound::TYPE),
    (JointState::TOPIC, JointState::TYPE),
    (Faces::TOPIC, Faces::TYPE),
    (VoiceState::TOPIC, VoiceState::TYPE),
    (RoomState::TOPIC, RoomState::TYPE),
    (Light::TOPICS[0], Light::TYPE),
    (Speech::TOPICS[0], Speech::TYPE),
    (Speech::TOPICS[1], Speech::TYPE),
    (NameHeard::TOPIC, NameHeard::TYPE),
    (SuddenSound::TOPIC, SuddenSound::TYPE),
    (ControlGesture::TOPIC, ControlGesture::TYPE),
    (ScheduleDue::TOPIC, ScheduleDue::TYPE),
    // Brain v3: the person's turn (`Engine::activity_of_turn`), the contract's
    // name only: pai-world's bridge says it from `voice/activity` until the
    // voice says it itself, so `voice/activity` is no longer read here.
    (pai_msgs::HearingTurn::TOPIC, pai_msgs::HearingTurn::TYPE),
    // Brain v3: the one picture, from `pai-world` (`docs/brain-v3.md`).
    (pai_msgs::WorldView::TOPIC, pai_msgs::WorldView::TYPE),
];
/// The head's topics (#711), and the voice's mute that says when the head
/// put it to sleep, read only with `serve --head-touch`.
pub const HEAD_INPUTS: [(&str, &str); 3] = [
    (TouchEvent::TOPIC, TouchEvent::TYPE),
    (TouchState::TOPIC, TouchState::TYPE),
    (VoiceMute::TOPIC, VoiceMute::TYPE),
];

/// Whether the last `voice/privacy` said is the privacy switch closed. It
/// is open only when that lease is valid and says `physical_muted: false`;
/// closed, unknown (the lamp can't listen then either), or a lease that
/// fails its check or doesn't parse, all count as closed, however late, so
/// no sender's trouble reads as open (the reviewer on #1282 and #1301).
/// Only never said counts as open, so a lamp without the route looks up as
/// before. Read at each request from the head and at each step of a look
/// up, never subscribed: the lease is said every 10 ms (#711). Only the
/// Controls privacy route (`PAI_PRIVACY_CONTROLS=on` or `no-slide`) says it
/// at all. A valid lease of a lamp with no slide (`no_slide`) is open: it
/// has no switch to close, as a lamp without the route.
pub fn privacy_muted_in(message: Option<pai_bus::Message>) -> bool {
    message.is_some_and(|message| {
        message
            .parse::<pai_msgs::MicrophonePrivacy>()
            .ok()
            .filter(|lease| lease.check().is_ok())
            .is_none_or(|lease| lease.physical_muted != Some(false) && !lease.no_slide)
    })
}

fn read_privacy_muted(bus: &Bus) -> bool {
    match bus.latest(pai_msgs::MicrophonePrivacy::TOPIC) {
        Ok(message) => privacy_muted_in(message),
        // A failed read is not the deliberate no-publisher compatibility case.
        Err(_) => true,
    }
}

/// What `gate/hold` holds of Expression (Brain v3, `docs/brain-v3-contract.md`),
/// asked of [`pai_msgs::GateHold::holds`] for the lamp's own acts, never
/// weighed here (#11791's whole read, point 1). Only the lamp's own acts
/// are held, each by its output; what a person does (a tap, a hand, a turn)
/// is answered under any hold, and what is asked of the body and the light
/// goes on (the breath, the turn's signs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GateHeld {
    /// `own`, `all` or `move`: no glance, drift or rest clip of its own begins.
    pub own_moves: bool,
    /// `own`, `all` or `light`: no rest clip of its own begins.
    pub own_light: bool,
}

impl GateHeld {
    fn said(self) -> String {
        let held: Vec<&str> = [
            (self.own_moves, "its own moves"),
            (self.own_light, "its own light"),
        ]
        .into_iter()
        .filter_map(|(held, name)| held.then_some(name))
        .collect();
        if held.is_empty() {
            "nothing".into()
        } else {
            held.join(", ")
        }
    }
}

/// A light ask made at `at_us` on the service's clock, as it goes: on a
/// scene, its stamp and `until_us` taken over to the host's clock
/// (`light_on_host`), the same time left; otherwise as it is.
fn on_host(
    light_on_host: Option<fn() -> u64>,
    at_us: u64,
    mut ask: pai_msgs::LightRequest,
) -> (u64, pai_msgs::LightRequest) {
    let Some(host_now) = light_on_host else {
        return (at_us, ask);
    };
    let host = host_now();
    ask.claim.until_us = host.saturating_add(ask.claim.until_us.saturating_sub(at_us));
    (host, ask)
}

/// What is asked of the body at `at_us` on the service's clock, as it goes: on
/// a scene, its lease and gaze taken over to the host's clock, the same time
/// left (`pai-body` judges both on the host's); otherwise as it is.
fn body_on_host(
    host_now: Option<fn() -> u64>,
    at_us: u64,
    body: &ExpressionBody,
) -> (u64, std::borrow::Cow<'_, ExpressionBody>) {
    let Some(host_now) = host_now else {
        return (at_us, std::borrow::Cow::Borrowed(body));
    };
    let host = host_now();
    let over = |time: &mut u64| *time = host.saturating_add(*time).saturating_sub(at_us);
    let mut body = body.clone();
    over(&mut body.lease.issued_us);
    over(&mut body.lease.apply_us);
    over(&mut body.lease.valid_until_us);
    if let Some(gaze) = &mut body.gaze {
        over(&mut gaze.observed_us);
        over(&mut gaze.valid_until_us);
    }
    (host, std::borrow::Cow::Owned(body))
}

/// How often `room/presence` is read for the notice: it is said every
/// second and at once on a change (`RoomPresence::EVERY`).
const PRESENCE_READ_US: u64 = 250_000;

/// The name pai-gate publishes under (`gate/src/main.rs`).
pub const GATE_SOURCE: &str = "gate";

/// What the gate holds, from the last `gate/hold`: nothing when there is
/// none, it has expired (the gate said nothing for 3 s, by the clock its
/// header names), it can't be read, or another program said it. So read,
/// as pai-world reads it, a lamp without the gate is held as it was before.
pub fn gate_held_in(message: Option<pai_bus::Message>) -> GateHeld {
    let Some(message) = message else {
        return GateHeld::default();
    };
    if message.expired || message.header.source != GATE_SOURCE {
        return GateHeld::default();
    }
    let Some(hold) = message
        .parse::<pai_msgs::GateHold>()
        .ok()
        .filter(|hold| hold.check().is_ok())
    else {
        return GateHeld::default();
    };
    use pai_msgs::{ActFor, Output};
    GateHeld {
        own_moves: hold.holds(ActFor::Own, Output::Move),
        own_light: hold.holds(ActFor::Own, Output::Light),
    }
}

/// How often `gate/hold` is read: a hand on the head must stop the body soon.
const GATE_READ_US: u64 = 100_000;

/// How often the live service reads the local time of day.
pub const DAYTIME_EVERY_US: u64 = 60_000_000;
const DRAIN_LIMIT: usize = 32;

pub fn rest_through_sounds_on(value: Option<&str>) -> bool {
    value == Some("on")
}

/// Preserve the source's monotonic stamp. The header binds the generic skill
/// and publisher incarnation; the engine checks clock, target and lease age.
pub fn rest_from_message(
    message: &Message,
    wall_ms: u64,
) -> io::Result<pai_msgs::ExpressionRestRequest> {
    use pai_msgs::ExpressionRestRequest;
    if message.header.topic != ExpressionRestRequest::TOPIC
        || message.header.type_name.as_deref() != Some(ExpressionRestRequest::TYPE)
        || message.header.kind != pai_bus::Kind::Event
        || message.expired
        || message.header.expired_at(wall_ms)
        || message.header.at_unix_ms > wall_ms.saturating_add(50)
        || message.payload.len() > 4096
    {
        return Err(invalid("invalid or expired rest transport"));
    }
    let request: ExpressionRestRequest = message
        .parse()
        .map_err(|error| invalid(error.to_string()))?;
    request
        .check()
        .map_err(|error| invalid(error.to_string()))?;
    if message.header.source != ExpressionRestRequest::SOURCE
        || message.header.boot != request.skill_session_id
        || message.header.seq != request.stamp.sequence
    {
        return Err(invalid(
            "rest publisher identity or sequence differs from its payload",
        ));
    }
    Ok(request)
}

fn invalid(why: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.into())
}

/// The host boot identity is independent of a publisher's process identity.
/// On non-Linux development hosts the caller must supply a test identity.
pub fn clock_id(given: Option<&str>) -> io::Result<String> {
    let id = match given {
        Some(id) => id.to_owned(),
        None => fs::read_to_string("/proc/sys/kernel/random/boot_id")
            .map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!("read boot clock identity (use --clock-id on a test host): {error}"),
                )
            })?
            .trim()
            .to_owned(),
    };
    if id.is_empty()
        || id.len() > 128
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-.".contains(&byte))
    {
        return Err(invalid(
            "clock identity must be 1..128 letters, digits, '_', '-' or '.'",
        ));
    }
    Ok(id)
}

/// The local minute of the day at `unix_ms`, `utc_offset_minutes` east of
/// UTC (420 for the lamps in Vietnam, which keep no summer time).
pub fn minute_of_day(unix_ms: u64, utc_offset_minutes: i32) -> u16 {
    let minutes = (unix_ms / 60_000) as i64 + i64::from(utc_offset_minutes);
    minutes.rem_euclid(1_440) as u16
}

pub fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            elapsed.as_millis().min(u64::MAX as u128) as u64
        })
}

/// Adapt older topics with millisecond wall-clock age, never their private
/// `header.at_us`. New timing messages keep their explicit monotonic stamps.
pub fn input_from_message(
    message: &Message,
    now_us: u64,
    now_unix_ms: u64,
    clock: &str,
    sequence: u64,
) -> io::Result<Input> {
    let topic = message.header.topic.as_str();
    let expected = INPUTS
        .iter()
        .chain(&HEAD_INPUTS)
        .find(|(name, _)| *name == topic)
        .ok_or_else(|| invalid(format!("unsupported expression input {topic}")))?
        .1;
    if message.header.type_name.as_deref() != Some(expected) {
        return Err(invalid(format!(
            "{topic} requires declared type {expected}"
        )));
    }
    if message.expired || message.header.expired_at(now_unix_ms) {
        return Err(invalid(format!("expired {topic}")));
    }
    let persistent_setting = topic == "light/command";
    if !persistent_setting && message.header.at_unix_ms > now_unix_ms.saturating_add(50) {
        return Err(invalid(format!("future wall timestamp on {topic}")));
    }
    let age_ms = now_unix_ms.saturating_sub(message.header.at_unix_ms);
    let limit_ms = match topic {
        JointState::TOPIC => 500,
        Faces::TOPIC => 2_000,
        // Said every second and kept three (#711).
        VoiceMute::TOPIC => 3_000,
        // Said every 100 ms while a line is open; over after five periods.
        pai_msgs::HearingTurn::TOPIC => pai_msgs::HearingTurn::LASTS.as_millis() as u64,
        "light/command" => 10_000,
        _ => 2_000,
    };
    if !persistent_setting && age_ms > limit_ms {
        return Err(invalid(format!("stale {topic}: {age_ms} ms")));
    }
    let stamp = ClockStamp {
        clock_id: clock.to_owned(),
        // A persistent setting was loaded now; it is not an observation
        // whose original age establishes authority over a live action.
        at_us: if persistent_setting {
            now_us
        } else {
            now_us.saturating_sub(age_ms.saturating_mul(1_000))
        },
        sequence,
    };
    Ok(match topic {
        VoiceTiming::TOPIC => Input::Voice(message.parse()?),
        VoiceProgress::TOPIC => Input::Progress(message.parse()?),
        PersonActivity::TOPIC => Input::Activity(message.parse()?),
        VoicePlayout::TOPIC => Input::Playout(message.parse()?),
        VoiceSound::TOPIC => Input::Sound(message.parse()?),
        JointState::TOPIC => Input::Joints {
            stamp,
            value: message.parse()?,
        },
        Faces::TOPIC => Input::Faces {
            stamp,
            value: message.parse()?,
        },
        VoiceState::TOPIC => Input::VoiceState {
            stamp,
            value: message.parse()?,
        },
        RoomState::TOPIC => Input::Room {
            stamp,
            value: message.parse()?,
        },
        pai_msgs::WorldView::TOPIC => Input::World {
            stamp,
            value: Box::new(message.parse()?),
        },
        "light/command" => Input::Light {
            stamp,
            value: message.parse()?,
        },
        "voice/heard" => Input::Heard {
            stamp,
            value: message.parse()?,
        },
        "voice/said" => Input::Said {
            stamp,
            value: message.parse()?,
        },
        NameHeard::TOPIC => Input::Name {
            stamp,
            value: message.parse()?,
        },
        SuddenSound::TOPIC => Input::Sudden {
            stamp,
            value: message.parse()?,
        },
        ControlGesture::TOPIC => Input::Touch {
            stamp,
            value: message.parse()?,
        },
        ScheduleDue::TOPIC => Input::Due {
            stamp,
            value: message.parse()?,
        },
        TouchEvent::TOPIC => Input::HeadTouch {
            stamp,
            value: message.parse()?,
        },
        TouchState::TOPIC => Input::HeadHand {
            stamp,
            value: message.parse()?,
        },
        VoiceMute::TOPIC => Input::VoiceMute {
            stamp,
            value: message.parse()?,
        },
        pai_msgs::HearingTurn::TOPIC => Input::Turn {
            stamp,
            value: message.parse()?,
        },
        _ => unreachable!("INPUTS, HEAD_INPUTS and this match list the same topics"),
    })
}

/// What Mood's last state says at `now_us` (#1670): the lamp's one breath's
/// phase, and how lively the idle layer's moves are. Both `None` for no
/// state, or one from anyone but Mood, not valid, before its stamp or past
/// its 2.5 s ([`pai_msgs::MoodState::fresh_in`]).
pub fn mood_in(message: Option<&pai_bus::Message>, now_us: u64) -> (Option<f64>, Option<f32>) {
    let Some(mood) = message.and_then(|message| pai_msgs::MoodState::fresh_in(message, now_us))
    else {
        return (None, None);
    };
    (
        mood.breath_at(now_us).map(|(phase, _)| phase),
        Some(mood.liveliness()),
    )
}

/// What `mood/state` says the lamp feels at `now_us`, for the head
/// (`feeling.rs`), good for as long as a state is: none asleep, or with no
/// fresh state ([`pai_msgs::MoodState::fresh_in`]).
pub fn felt_in(message: Option<&pai_bus::Message>, now_us: u64) -> Option<pai_msgs::Felt> {
    let mood = pai_msgs::MoodState::fresh_in(message?, now_us)?;
    let felt = mood.felt.filter(|_| !mood.asleep)?;
    Some(pai_msgs::Felt {
        until_us: now_us.saturating_add(pai_msgs::MOOD_STATE_TTL_US),
        ..felt
    })
}

/// Whether the one sleep rule says the lamp sleeps at `now_us`
/// (`mood/state`): `None` for no state, or one no reader may take
/// ([`pai_msgs::MoodState::fresh_in`]).
pub fn asleep_in(message: Option<&pai_bus::Message>, now_us: u64) -> Option<bool> {
    Some(pai_msgs::MoodState::fresh_in(message?, now_us)?.asleep)
}

/// The journal's line when the idle layer takes Mood's liveliness: only from
/// a fresh state, so with Mood off it says nothing (`pai_msgs::MoodTaken`).
pub fn liveliness_line(
    said: &mut pai_msgs::MoodTaken,
    liveliness: Option<f32>,
    now_us: u64,
) -> Option<String> {
    let Some(liveliness) = liveliness else {
        said.gone();
        return None;
    };
    said.due(liveliness, now_us)
        .then(|| format!("pai-expression: Mood's liveliness {liveliness:.2}"))
}

/// One owner, held by the OS even when the process is killed. The file is
/// deliberately not unlinked: another process may already be waiting on it.
pub fn owner_lock(root: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o660)
        .open(root.join("expression.lock"))?;
    file.try_lock().map_err(|error| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("expression owner lock: {error}"),
        )
    })?;
    Ok(file)
}

/// How the planner is, for the lamp's health: a warning only for what is
/// wrong with the planner or what it needs and lacks. What it notes about
/// one turn (an answer that came at short notice, so the look back was
/// shortened) is said in the message and is not a warning: such a note is
/// about a gesture, and a lamp whose gesture was shortened is well.
pub fn standing(counts: &Counts, fault: Option<&str>, state: &ExpressionState) -> (Level, String) {
    let noted = |message: &str| {
        if state.warnings.is_empty() {
            message.to_owned()
        } else {
            format!("{message}; noted: {}", state.warnings.join(", "))
        }
    };
    if counts.input_errors > 0 || counts.output_errors > 0 {
        (
            Level::Warn,
            "bus operations have failed; see error counters".to_owned(),
        )
    } else if counts.records_lost > 0 {
        (
            Level::Warn,
            "output record is incomplete; see records_lost".to_owned(),
        )
    } else if let Some(fault) = fault {
        (Level::Warn, fault.to_owned())
    } else if !state.enabled {
        (Level::Ok, noted("shadow mode; no actuator requests"))
    } else if state.missing.iter().any(|item| !waits_within_a_turn(item)) {
        (
            Level::Warn,
            format!("waiting for {}", state.missing.join(", ")),
        )
    } else if !state.missing.is_empty() {
        (
            Level::Ok,
            noted(&format!(
                "planning; this turn waits for {}",
                state.missing.join(", ")
            )),
        )
    } else {
        (
            Level::Ok,
            noted("planning expression; hardware execution is not confirmed"),
        )
    }
}

/// What a turn waits for in its ordinary course: the first sound of an
/// answer not yet scheduled, the level of sound not yet heard. Neither is
/// something the planner lacks, and neither is a warning for the lamp. On
/// lamp-4ace on 2026-10-14, acting in a talkative office where most turns
/// get no answer, "waiting for scheduled first audio" had the lamp report
/// a warning most of the time.
///
/// Fresh person activity is the same. The voice says whether a person is
/// speaking only of a turn it can keep (`crates/voice/src/expression_out.rs`:
/// `Listening` with `accepting_input`). It says `Listening` without it for
/// a moment after a person cut the lamp off with nothing taken yet, and
/// whenever it cannot keep what is heard; and a listening phase's first
/// ticks come before its first word of activity. A working lamp listens
/// without it every day, and nothing is wrong with the planner then: its
/// pause nod just does not come. The app's Lamp health row was reported
/// showing "expression: waiting for …" as a warning most of the time
/// (2026-10-29); this is the part of that which is ordinary.
///
/// What stays a warning is a part a working lamp always has, so its
/// absence means a part is not running or not publishing: measured body
/// lag (the catalogue's, fixed at start: none means never measured), the
/// light setting (kept once read: none means never read), fresh voice
/// timing (the voice says it again every 80 ms; stale at 500 ms in the
/// shipped catalogues), fresh measured joints (the body says them every
/// fourth 20 ms step whether or not the head moves; stale at 300 ms) and
/// fresh room state (the voice's worker says it again every second on
/// each tick; stale at 5 s).
fn waits_within_a_turn(item: &str) -> bool {
    matches!(
        item,
        "scheduled first audio"
            | "current actual playout level"
            | "fresh current or recent playout level"
            | "fresh person activity"
    )
}

#[derive(Default)]
pub struct Counts {
    pub accepted: u64,
    pub refused: u64,
    pub input_errors: u64,
    pub output_errors: u64,
    pub dropped: u64,
    pub steps: u64,
    pub longest_step_us: u64,
    pub records_lost: u64,
}

pub struct Service {
    engine: Engine,
    clock: String,
    inputs: Vec<Subscriber>,
    body: Publisher,
    state: Publisher,
    diagnostic: Publisher,
    sequence: u64,
    last_report: Option<u64>,
    last_state: Option<u64>,
    local: Option<crate::local_time::LocalTime>,
    last_daytime: Option<u64>,
    /// Asked before each time of day is given: only a clock it says is
    /// set gives one (`--kernel-clock`, #830). None: every clock does.
    clock_set: Option<fn() -> Option<bool>>,
    /// Mood's last state, read four times a second, for the lamp's one
    /// breath (#1670), and when it was last looked for.
    mood: Option<(Bus, Option<u64>, Option<pai_bus::Message>)>,
    /// The liveliness last said in the journal (`pai_msgs::MoodTaken`).
    mood_said: pai_msgs::MoodTaken,
    /// With `--head-touch`, where `voice/privacy` is read at each request
    /// from the head: a closed privacy switch is no look up (#711).
    privacy: Option<Bus>,
    /// The clock was last found not set: said once until it is.
    clock_unset: bool,
    /// The keeper's pause (`robot/pause`), read as the body reads it: paused,
    /// nothing is asked of the body or the light.
    pause: pai_body::pause_in::PauseIn,
    paused: bool,
    /// The character's energy level (#6893),
    /// read as the body reads it.
    energy: Option<pai_body::energy_in::EnergyIn>,
    rest: Option<(Subscriber, Publisher)>,
    /// The last rest refusal said in the journal, so a renewal refused for
    /// the same reason is not said again.
    rest_refusal_said: Option<String>,
    /// `gate/hold` (Brain v3): when it was last read, and what it holds.
    gate: Option<(Bus, Option<u64>)>,
    /// The feeling in the ring, beside the head's (`glow.rs`).
    glow: Option<(Publisher, crate::glow::Glow)>,
    /// The move a medium or a big feeling makes (`moves.rs`).
    moves: Option<(Publisher, crate::moves::Moves)>,
    /// The light's first answer to a person, on the glow's publisher
    /// (`notice.rs`).
    notice: crate::notice::Notice,
    /// `room/presence` for the notice's arrivals: the bus, when it was last
    /// read, and `someone` as then read (`None` not known).
    presence: Option<(Bus, Option<u64>, Option<bool>)>,
    /// `attention/focus` for the line the lamp hears now, with when it was said
    /// (`notice.rs`).
    hears: Option<(Subscriber, Option<(u64, crate::notice::Hears)>)>,
    /// On a virtual lamp's scene, the host's monotonic clock: the service
    /// steps on the scene's time, but the light's claims stay on the host's
    /// clock and boot (the contract's "On a scene's clock"), so each ask's
    /// `until_us` and stamp are taken over to it as it goes.
    light_on_host: Option<fn() -> u64>,
    /// The same for the body: its joints come stamped on the host's clock, and
    /// it takes `expression/body` on the host's.
    body_on_host: Option<fn() -> u64>,
    /// The local minute of the day last told to the planner, while known.
    minute: Option<u16>,
    held: GateHeld,
    unplug: Option<crate::unplug::Unplug>,
    pub counts: Counts,
    _lock: File,
}

impl Service {
    pub fn new(bus: &Bus, catalogue: Catalogue, enabled: bool, clock: &str) -> io::Result<Self> {
        Self::new_with_unplug(bus, catalogue, enabled, clock, pai_body::unplug::enabled())
    }

    fn new_with_unplug(
        bus: &Bus,
        catalogue: Catalogue,
        enabled: bool,
        clock: &str,
        unplug: bool,
    ) -> io::Result<Self> {
        let resting = catalogue.face_levels.resting;
        let resumable = catalogue.resumable_voice;
        // Make the root using the bus's directory permissions before locking.
        let state = bus.publisher_declared(
            ExpressionState::TOPIC,
            &ExpressionState::declaration(),
            "expression",
        )?;
        let lock = owner_lock(bus.root())?;
        let engine = Engine::new(catalogue, enabled, clock)
            .and_then(|engine| engine.with_session_id(state.boot().to_owned()))
            .map_err(|error| invalid(error.to_string()))?;
        Ok(Self {
            engine,
            clock: clock.to_owned(),
            inputs: INPUTS
                .iter()
                // A process selects one complete protocol. The other Voice
                // publications can continue serving legacy consumers without
                // becoming input refusals here or acquiring mixed authority.
                .filter(|(topic, _)| match *topic {
                    VoiceTiming::TOPIC | VoicePlayout::TOPIC => !resumable,
                    VoiceProgress::TOPIC | VoiceSound::TOPIC => resumable,
                    _ => true,
                })
                .map(|(topic, kind)| bus.subscribe_typed(topic, "expression", kind))
                .collect::<io::Result<_>>()?,
            body: bus.publisher_declared(
                ExpressionBody::TOPIC,
                &ExpressionBody::declaration(),
                "expression",
            )?,
            diagnostic: bus.publisher_declared(
                Diagnostic::TOPIC,
                &Diagnostic::declaration(),
                "expression",
            )?,
            state,
            sequence: 0,
            last_report: None,
            last_state: None,
            local: None,
            last_daytime: None,
            clock_set: None,
            mood: None,
            mood_said: pai_msgs::MoodTaken::default(),
            privacy: None,
            clock_unset: false,
            pause: pai_body::pause_in::PauseIn::on(bus.clone()),
            paused: false,
            energy: None,
            rest: None,
            rest_refusal_said: None,
            gate: None,
            glow: None,
            moves: None,
            notice: crate::notice::Notice::default(),
            presence: None,
            hears: None,
            light_on_host: None,
            body_on_host: None,
            minute: None,
            held: GateHeld::default(),
            unplug: unplug
                .then(|| crate::unplug::Unplug::new(bus, resting))
                .transpose()?,
            counts: Counts::default(),
            _lock: lock,
        })
    }

    /// Rest intake only; Expression retains its existing actuator writers.
    /// Manual sleep is followed even when the optional head animation is off.
    pub fn with_rest_requests(mut self, bus: &Bus) -> io::Result<Self> {
        use pai_msgs::{ExpressionRestRequest, ExpressionRestState};
        if self.rest.is_some() {
            return Ok(self);
        }
        self.rest = Some((
            bus.subscribe_typed(
                ExpressionRestRequest::TOPIC,
                "expression",
                ExpressionRestRequest::TYPE,
            )?,
            bus.publisher_declared(
                ExpressionRestState::TOPIC,
                &ExpressionRestState::declaration(),
                "expression",
            )?,
        ));
        if !self
            .inputs
            .iter()
            .any(|input| input.topic() == VoiceMute::TOPIC)
        {
            self.inputs.push(bus.subscribe_typed(
                VoiceMute::TOPIC,
                "expression",
                VoiceMute::TYPE,
            )?);
        }
        self.privacy = Some(bus.clone());
        self.engine = self.engine.with_rest_requests();
        Ok(self)
    }

    /// Obey the gate (Brain v3, `gate/hold`): while it holds `own`, nothing
    /// the lamp would start itself begins; `move` asks nothing of the body,
    /// `light` nothing of the light, and `all` neither.
    pub fn with_gate(mut self, bus: &Bus) -> Self {
        self.gate = Some((bus.clone(), None));
        self
    }

    /// Show the feeling in the ring too, together with the head (Brain v3,
    /// the amygdala's row): asked on `light/request` at `idle`, so any other
    /// light asked for comes before it. Where the light can't be asked for,
    /// the head still shows it.
    pub fn with_feeling_light(mut self, bus: &Bus) -> Self {
        match bus.publisher_declared(
            pai_msgs::LightRequest::TOPIC,
            &pai_msgs::LightRequest::declaration(),
            crate::glow::SOURCE,
        ) {
            Ok(asks) => {
                self.glow = Some((asks, crate::glow::Glow::default()));
                self.presence = Some((bus.clone(), None, None));
                let (topic, kind) = (crate::notice::Hears::TOPIC, crate::notice::Hears::TYPE);
                match bus.subscribe_typed(topic, "expression", kind) {
                    Ok(focus) => self.hears = Some((focus, None)),
                    Err(error) => eprintln!("pai-expression: no light for a line heard: {error}"),
                }
            }
            Err(error) => eprintln!("pai-expression: no feeling in the ring: {error}"),
        }
        self
    }

    /// Make the move of a medium or a big feeling (`moves.rs`), asked of `pai-act` on the bus this service reads,
    /// which on a scene is the scene's, as `pai-act` is on it.
    pub fn with_feeling_moves(mut self, bus: &Bus) -> Self {
        match bus.publisher_declared(
            pai_msgs::ActRequest::TOPIC,
            &pai_msgs::ActRequest::declaration(),
            crate::glow::SOURCE,
        ) {
            Ok(mut asks) => {
                // On a scene its stamps are the scene clock's, and `pai-act` judges them by it.
                asks.stamp_monotonic_clock();
                self.moves = Some((asks, crate::moves::Moves::default()));
            }
            Err(error) => eprintln!("pai-expression: no move for a feeling: {error}"),
        }
        self
    }

    /// On a scene (`--clock-file`, `--boot-id`): the light's asks go on
    /// `host`'s bus, stamped and claimed on `host_now`'s clock, while all the
    /// rest the service reads and says is on the scene's. `pai-light` reads
    /// `light/request` on the host's clock and refuses a claim on another.
    pub fn with_light_on_host(mut self, host: &Bus, host_now: fn() -> u64) -> Self {
        if let Some((asks, _)) = self.glow.as_mut() {
            match host.publisher_declared(
                pai_msgs::LightRequest::TOPIC,
                &pai_msgs::LightRequest::declaration(),
                crate::glow::SOURCE,
            ) {
                Ok(on_host) => {
                    *asks = on_host;
                    self.light_on_host = Some(host_now);
                }
                Err(error) => eprintln!("pai-expression: no feeling in the ring: {error}"),
            }
        }
        self
    }

    /// On a scene, the body is the host's as the light is: its joints are read
    /// from `host`, their age judged by the host's clock, and what is asked of
    /// it goes there, its lease on `host_now`'s clock. Read as the scene's,
    /// every joint reading was refused (`future wall timestamp`), so nothing
    /// was asked of the head and no feeling showed in it or in the ring.
    pub fn with_body_on_host(mut self, host: &Bus, host_now: fn() -> u64) -> io::Result<Self> {
        for input in &mut self.inputs {
            if input.topic() == JointState::TOPIC {
                *input = host.subscribe_typed(JointState::TOPIC, "expression", JointState::TYPE)?;
            }
        }
        self.body = host.publisher_declared(
            ExpressionBody::TOPIC,
            &ExpressionBody::declaration(),
            "expression",
        )?;
        self.body_on_host = Some(host_now);
        Ok(self)
    }

    /// `PAI_REST_THROUGH_SOUNDS=on` (#1672): asleep for the night, only the
    /// voice speaking wakes the lamp, not its thinking; its name stirs it.
    pub fn with_rest_through_sounds(mut self) -> Self {
        self.engine = self.engine.with_rest_through_sounds();
        self
    }

    /// Also read the head's requests and state from `--touch` Controls
    /// (#711): a hand kept on the head leans the lamp into it, a hold puts it
    /// to sleep and a tap wakes it. Where the voice says its mute
    /// (`voice/mute`), sleep follows the voice instead. Off unless asked for.
    pub fn with_head_touch(mut self, bus: &Bus) -> io::Result<Self> {
        for (topic, kind) in HEAD_INPUTS {
            self.inputs
                .push(bus.subscribe_typed(topic, "expression", kind)?);
        }
        self.privacy = Some(bus.clone());
        Ok(self)
    }

    /// Read the local time of day, from the wall clock this many minutes east
    /// of UTC, at once and every minute. Nothing the lamp feels asks for it:
    /// joy shows at any hour (`glow.rs`), and sleep has none.
    pub fn with_local_time(self, utc_offset_minutes: i32) -> Self {
        self.with_local(crate::local_time::LocalTime::Offset(utc_offset_minutes))
    }

    /// As [`Self::with_local_time`], with a zone whose offset is taken at each
    /// moment (#820), or a fixed offset.
    pub fn with_local(mut self, local: crate::local_time::LocalTime) -> Self {
        self.local = Some(local);
        self
    }

    /// Breathes the head with the lamp's one breath where Mood keeps it,
    /// and makes the idle layer's moves livelier or quieter as Mood says
    /// (#1670, `mood/state`): the same phase the ring's resting breath takes
    /// ([`pai_msgs::MoodState::breath_in`]). With no fresh mood, the plain
    /// breath on the boot clock, as before.
    pub fn with_mood_breath(mut self, bus: &Bus) -> Self {
        self.mood = Some((bus.clone(), None, None));
        self
    }

    /// Gives the time of day only while `set` says the clock is set. With
    /// none given the ring does not glow, so it never glows at night by a
    /// wrong clock (#830, `docs/offline.md`).
    pub fn with_clock_check(mut self, set: fn() -> Option<bool>) -> Self {
        self.clock_set = Some(set);
        self
    }

    /// Read the character's energy level (`character/energy`, #6893): above
    /// 1 a pause nod may come sooner after the last.
    pub fn with_energy(mut self, bus: &Bus) -> Self {
        self.energy = Some(pai_body::energy_in::EnergyIn::on(bus.clone()));
        self
    }

    /// The clock is injected here too: tests can use real sockets without
    /// sleeping through any behavior. Each valid topic has a bounded budget.
    pub fn step(&mut self, now: impl Fn() -> u64, wall_ms: u64) -> Output {
        let began = now();
        if let Some(energy) = self.energy.as_mut() {
            self.engine.set_energy(energy.level());
        }
        if self.rest.is_some() {
            self.engine.set_rest_paused(began, self.pause.paused());
            if let Some(bus) = &self.privacy {
                self.engine.set_privacy_muted(read_privacy_muted(bus));
            }
        }
        let mut felt = None;
        if let Some((bus, looked, state)) = self.mood.as_mut() {
            if looked.is_none_or(|at| began.saturating_sub(at) >= 250_000) {
                *looked = Some(began);
                // A bus that cannot be read is no mood.
                *state = bus.latest(pai_msgs::MoodState::TOPIC).ok().flatten();
            }
            let (phase, liveliness) = mood_in(state.as_ref(), began);
            if let Some(line) = liveliness_line(&mut self.mood_said, liveliness, began) {
                eprintln!("{line}");
            }
            self.engine.set_mood_breath(phase);
            self.engine.set_mood_liveliness(liveliness);
            self.engine
                .set_rule_asleep(asleep_in(state.as_ref(), began));
            felt = felt_in(state.as_ref(), began);
            self.engine.set_felt(felt.clone());
        }
        // The zone or offset given, and a minute since the last (#820).
        let due = self.local.is_some()
            && self
                .last_daytime
                .is_none_or(|last| began.saturating_sub(last) >= DAYTIME_EVERY_US);
        if due {
            self.last_daytime = Some(began);
            let set = self.clock_set.is_none_or(|set| set() == Some(true));
            if set == self.clock_unset {
                self.clock_unset = !set;
                if !set {
                    self.minute = None;
                }
                eprintln!(
                    "pai-expression: {}",
                    if set {
                        "the clock is set: the time of day is known again"
                    } else {
                        "the clock is not set: no time of day"
                    }
                );
            }
        }
        if due
            && !self.clock_unset
            && let Some(local) = &self.local
        {
            self.minute = Some(local.minute_of_day(wall_ms));
        }
        for input in &mut self.inputs {
            for _ in 0..DRAIN_LIMIT {
                let message = match input.recv(Duration::ZERO) {
                    Ok(Some(message)) => message,
                    Ok(None) => break,
                    Err(_) => {
                        self.counts.input_errors += 1;
                        break;
                    }
                };
                self.sequence = self.sequence.saturating_add(1);
                // A request from the head is weighed with the privacy
                // switch as it is now (#711).
                if message.header.topic == TouchEvent::TOPIC
                    && let Some(bus) = &self.privacy
                {
                    self.engine.set_privacy_muted(read_privacy_muted(bus));
                }
                let received = now();
                // The wall sample belongs to `began`, not this later receive.
                // Slow draining must age observations rather than renew them.
                let observed_wall_ms =
                    if self.body_on_host.is_some() && message.header.topic == JointState::TOPIC {
                        unix_ms()
                    } else {
                        wall_ms.saturating_add(received.saturating_sub(began) / 1_000)
                    };
                let parsed = input_from_message(
                    &message,
                    received,
                    observed_wall_ms,
                    &self.clock,
                    self.sequence,
                );
                let accepted = parsed.and_then(|value| {
                    self.engine
                        .ingest(received, value)
                        .map_err(|error| invalid(error.to_string()))
                });
                match accepted {
                    Ok(()) => self.counts.accepted += 1,
                    Err(why) => {
                        self.counts.refused += 1;
                        // Said for the first few and then ever more
                        // seldom: which input, and why, is how a fault
                        // in whoever publishes it is found on a lamp.
                        let refused = self.counts.refused;
                        // The topic too: a count alone doesn't say whether a
                        // face or the world view at an arrival was among them
                        // (the laptop Lead on #12464, 06:20).
                        if refused <= 5 || refused.is_power_of_two() {
                            eprintln!(
                                "pai-expression: refused an input on {} ({refused} so far): {why}",
                                message.header.topic
                            );
                        }
                    }
                }
            }
        }
        if let Some((requests, _)) = &mut self.rest {
            for _ in 0..DRAIN_LIMIT {
                let message = match requests.recv(Duration::ZERO) {
                    Ok(Some(message)) => message,
                    Ok(None) => break,
                    Err(_) => {
                        self.counts.input_errors += 1;
                        break;
                    }
                };
                let received = now();
                self.engine.set_rest_paused(received, self.pause.paused());
                if let Some(bus) = &self.privacy {
                    self.engine.set_privacy_muted(read_privacy_muted(bus));
                }
                let observed_wall = wall_ms.saturating_add(received.saturating_sub(began) / 1_000);
                match rest_from_message(&message, observed_wall).and_then(|request| {
                    self.engine
                        .ingest_rest_with_gap(received, request, message.gap > 0)
                        .map_err(|error| invalid(error.to_string()))
                }) {
                    Ok(()) => self.counts.accepted += 1,
                    Err(why) => {
                        self.counts.refused += 1;
                        // A skill renews every second: say a reason once, and
                        // again only when it changes, as row 7 on lamp-06c1
                        // had a refusal and no cause.
                        let why = why.to_string();
                        if self.rest_refusal_said.as_deref() != Some(why.as_str()) {
                            eprintln!(
                                "pai-expression: refused a rest ({} so far): {why}",
                                self.counts.refused
                            );
                            self.rest_refusal_said = Some(why);
                        }
                    }
                }
            }
        }
        // Read privacy again at the final planning boundary.
        if (self.engine.looking_up() || self.rest.is_some())
            && let Some(bus) = &self.privacy
        {
            self.engine.set_privacy_muted(read_privacy_muted(bus));
        }
        let at_us = now();
        if let Some((bus, looked)) = self.gate.as_mut()
            && looked.is_none_or(|at| at_us.saturating_sub(at) >= GATE_READ_US)
        {
            *looked = Some(at_us);
            let held = gate_held_in(bus.latest(pai_msgs::GateHold::TOPIC).ok().flatten());
            if held != self.held {
                eprintln!("pai-expression: the gate holds {}", held.said());
                self.held = held;
            }
            self.engine.set_own_held_by(held.own_moves, held.own_light);
        }
        // Paused by the keeper: no new request to the body or the light;
        // those already sent run out with their leases.
        let paused = self.pause.paused();
        self.engine.set_rest_paused(at_us, paused);
        let mut output = self.engine.tick(at_us);
        if paused != self.paused {
            self.paused = paused;
            eprintln!(
                "pai-expression: {}",
                if paused {
                    "paused by the keeper: nothing is asked of the body or the light"
                } else {
                    "resumed by the keeper"
                }
            );
        }
        if paused {
            output.light = None;
            output.body = None;
        }
        let unplug_request = self.unplug.as_mut().and_then(|unplug| {
            unplug.apply(
                &mut output,
                at_us,
                wall_ms.saturating_add(at_us.saturating_sub(began) / 1_000),
            )
        });
        // The turn's light is planned, not published (Brain v3): nothing read
        // `expression/light`, and the ring draws the turn and the unplug's
        // sleep itself. What the lamp feels is asked of the ring, in the
        // tick that planned the head, and never while nothing is asked of
        // the head: paused, or ready to unplug (`glow.rs`).
        let light_on_host = self.light_on_host;
        if let Some((asks, moves)) = &mut self.moves {
            let may = output.body.is_some() && !paused && self.engine.may_glow().begin;
            if let Some(ask) = moves.step(at_us, felt.as_ref(), may) {
                eprintln!("pai-expression: a feeling asks for {}", ask.action.what);
                account(&mut self.counts, asks.publish_json(at_us, &ask));
            }
        }
        if let Some((asks, glow)) = &mut self.glow {
            let may = if output.body.is_none() {
                crate::glow::May::default()
            } else {
                self.engine.may_glow()
            };
            let felt = felt.filter(|felt| at_us < felt.until_us);
            if let Some(ask) = glow.step(
                at_us,
                &self.clock,
                felt.map(|felt| felt.dials()),
                may,
                self.engine.person_light(),
            ) {
                let (stamp, ask) = on_host(light_on_host, at_us, ask);
                account(&mut self.counts, asks.publish_json(stamp, &ask));
            }
            // Someone comes to the lamp, or looks at it: the ring lifts at
            // once, before the head turns (the Dec 22 design, #11876 piece
            // 11). Not paused, not while the gate holds the lamp's own light,
            // not in shadow, not as the lamp is put down to unplug.
            if let Some((bus, looked, someone)) = self.presence.as_mut()
                && looked.is_none_or(|at| at_us.saturating_sub(at) >= PRESENCE_READ_US)
            {
                *looked = Some(at_us);
                *someone = bus
                    .latest(pai_msgs::RoomPresence::TOPIC)
                    .ok()
                    .flatten()
                    .and_then(|message| crate::notice::someone_in(&message, at_us));
            }
            let someone = self.presence.as_ref().and_then(|(_, _, someone)| *someone);
            // Each tick: the light answers before the head has moved.
            if let Some((focus, said)) = self.hears.as_mut() {
                while let Ok(Some(message)) = focus.recv(Duration::ZERO) {
                    *said = message
                        .parse()
                        .ok()
                        .map(|hears| (message.header.at_us, hears));
                }
            }
            let line = self.hears.as_ref().and_then(|(_, said)| {
                let (said_us, hears) = said.as_ref()?;
                (at_us.saturating_sub(*said_us) <= crate::notice::Hears::LASTS_US)
                    .then_some(hears.line.as_deref())?
            });
            let may =
                !paused && !self.held.own_light && self.engine.asks() && unplug_request.is_none();
            if let Some((why, ask)) = self.notice.step(
                at_us,
                &self.clock,
                line,
                someone,
                self.engine.faces_seen(),
                self.engine.face_confidence(),
                may,
                self.engine.person_light(),
            ) {
                eprintln!(
                    "pai-expression: the light lifts for {} at {at_us} us, level {}",
                    match why {
                        crate::notice::Why::Arrival => "an arrival",
                        crate::notice::Why::Look => "a look",
                        crate::notice::Why::Heard => "a line heard",
                    },
                    ask.light.level
                );
                let (stamp, ask) = on_host(light_on_host, at_us, ask);
                account(&mut self.counts, asks.publish_json(stamp, &ask));
            }
        }
        if let (Some(unplug), Some(request)) = (&mut self.unplug, unplug_request) {
            account(&mut self.counts, unplug.acknowledge(at_us, &request));
        }
        if let Some(body) = &output.body {
            let (stamp, body) = body_on_host(self.body_on_host, at_us, body);
            account(&mut self.counts, self.body.publish_json(stamp, &*body));
        }
        // Publish the current actuator requests before journal I/O. A slow
        // journal must not hold an already-stamped command behind a notice.
        for notice in self.engine.take_sleep_name_notices() {
            eprintln!("pai-expression: {notice}");
        }
        if let Some(why) = self.engine.take_rest_ended() {
            eprintln!("pai-expression: ended a skill's rest: {why}");
        }
        if self
            .last_state
            .is_none_or(|last| at_us.saturating_sub(last) >= 200_000)
        {
            if let Some((_, receipt)) = &mut self.rest
                && let Some(rest) = self.engine.rest_state(at_us)
            {
                account(&mut self.counts, receipt.publish_json(at_us, &rest));
            }
            account(
                &mut self.counts,
                self.state.publish_json(at_us, &output.state),
            );
            self.last_state = Some(at_us);
        }
        if self
            .last_report
            .is_none_or(|last| at_us.saturating_sub(last) >= 1_000_000)
        {
            let report = self.report(&output);
            account(
                &mut self.counts,
                self.diagnostic.publish_json(at_us, &report),
            );
            if self.body.alive().is_err() {
                self.counts.output_errors += 1;
            }
            self.last_report = Some(at_us);
        }
        self.counts.steps += 1;
        self.counts.longest_step_us = self.counts.longest_step_us.max(now().saturating_sub(began));
        output
    }

    fn report(&self, output: &Output) -> Diagnostic {
        let (level, message) = standing(&self.counts, self.engine.fault(), &output.state);
        let mut report = Diagnostic::new(level, "expression", &message);
        for (key, value) in [
            ("accepted", self.counts.accepted),
            ("refused", self.counts.refused),
            ("input_errors", self.counts.input_errors),
            ("output_errors", self.counts.output_errors),
            ("dropped", self.counts.dropped),
            ("steps", self.counts.steps),
            ("longest_step_us", self.counts.longest_step_us),
            ("records_lost", self.counts.records_lost),
        ] {
            report.values.push(pai_msgs::KeyValue {
                key: key.into(),
                value: value.to_string(),
            });
        }
        report
    }
}

fn account(counts: &mut Counts, result: io::Result<pai_bus::Published>) {
    match result {
        Ok(sent) => counts.dropped += sent.dropped as u64,
        Err(_) => counts.output_errors += 1,
    }
}

/// Optional bounded output record. A slow/full disk never holds the engine.
/// On shutdown the detached writer is not awaited; pending records may be lost.
pub struct Recorder {
    sender: SyncSender<crate::replay::TickRecord>,
    pub lost: Arc<AtomicU64>,
}

impl Recorder {
    pub fn new(path: &Path, max_bytes: u64) -> io::Result<Self> {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(path)?;
        let (sender, receiver) = sync_channel::<crate::replay::TickRecord>(16);
        let lost = Arc::new(AtomicU64::new(0));
        let worker_lost = Arc::clone(&lost);
        thread::Builder::new()
            .name("expression_record".into())
            .spawn(move || {
                let mut written = 0_u64;
                let mut failed = false;
                for record in receiver {
                    if failed {
                        worker_lost.fetch_add(1, Ordering::Relaxed);
                        continue;
                    }
                    let result = (|| -> io::Result<()> {
                        let mut bytes = serde_json::to_vec(&record)?;
                        bytes.push(b'\n');
                        if written.saturating_add(bytes.len() as u64) > max_bytes {
                            return Err(io::Error::other(
                                "expression record reached its size limit",
                            ));
                        }
                        file.write_all(&bytes)?;
                        written += bytes.len() as u64;
                        Ok(())
                    })();
                    if result.is_err() {
                        failed = true;
                        worker_lost.fetch_add(1, Ordering::Relaxed);
                    }
                }
            })?;
        Ok(Self { sender, lost })
    }

    pub fn record(&self, at_us: u64, output: Output) {
        match self
            .sender
            .try_send(crate::replay::TickRecord { at_us, output })
        {
            Ok(()) => {}
            Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {
                self.lost.fetch_add(1, Ordering::Relaxed);
            }
        }
    }
}

#[cfg(test)]
mod unplug_tests {
    use super::*;
    use pai_bus::Kind;
    use pai_msgs::{ExpressionFace, Voice, VoiceEvent, VoiceTiming};

    struct Fixture {
        root: std::path::PathBuf,
        bus: Bus,
        service: Service,
    }
    impl Fixture {
        fn new(enabled: bool, unplug: bool) -> Self {
            Self::with(enabled, unplug, Catalogue::builtin(), false)
        }
        /// `light_before`: the light was set before Expression started, as
        /// on a lamp whose light was last changed long ago.
        fn with(enabled: bool, unplug: bool, catalogue: Catalogue, light_before: bool) -> Self {
            Self::with_initial_voice(enabled, unplug, catalogue, light_before, true)
        }
        fn with_initial_voice(
            enabled: bool,
            unplug: bool,
            catalogue: Catalogue,
            light_before: bool,
            initial_voice: bool,
        ) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let root = std::path::Path::new("/tmp").join(format!(
                "ex-u-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let bus = Bus::new(&root).unwrap();
            let light = || {
                bus.publisher_declared(Light::TOPICS[0], &Light::declaration(), "test")
                    .unwrap()
                    .publish_json(1, &Light::new(true, "warm", 2).unwrap())
                    .unwrap();
            };
            if light_before {
                light();
            }
            let service =
                Service::new_with_unplug(&bus, catalogue, enabled, "test", unplug).unwrap();
            if !light_before {
                light();
            }
            if initial_voice {
                let mut voice = bus
                    .publisher_declared(VoiceTiming::TOPIC, &VoiceTiming::declaration(), "voice")
                    .unwrap();
                Self::publish_speaking(&mut voice);
            }
            Self { root, bus, service }
        }
        fn publish_speaking(voice: &mut Publisher) {
            voice
                .publish_json(
                    1,
                    &VoiceTiming {
                        stamp: ClockStamp {
                            clock_id: "test".into(),
                            at_us: 1_000_000,
                            sequence: 1,
                        },
                        session_id: "voice".into(),
                        turn: 1,
                        request: 1,
                        state: Voice::Speaking,
                        accepting_input: false,
                        event: VoiceEvent::State,
                        first_audio_us: None,
                    },
                )
                .unwrap();
        }
        fn say(&self, topic: &str, value: serde_json::Value) {
            let source = if topic == pai_body::unplug::STATE_TOPIC {
                "body"
            } else {
                "test"
            };
            let mut publisher = self.bus.publisher(topic, Kind::Latest, source).unwrap();
            publisher.expires_after(Some(Duration::from_millis(500)));
            publisher.publish_json(1_000_000, &value).unwrap();
        }
        fn request(&self, phase: &str, request: &str) {
            self.say(
                pai_body::unplug::REQUEST_TOPIC,
                serde_json::json!({"request":"r1"}),
            );
            self.say(
                pai_body::unplug::STATE_TOPIC,
                serde_json::json!({"request":request,"phase":phase,"why":""}),
            );
        }
        fn ack(&self) -> bool {
            self.bus
                .latest("expression/unplug_state")
                .unwrap()
                .is_some()
        }
        fn step(&mut self, wall: u64) -> Output {
            self.service.step(|| 1_000_000, wall)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn ready_presents_sleep_even_while_voice_speaks_then_acknowledges() {
        // This case's single speaking observation follows all Ready setup.
        let mut fixture =
            Fixture::with_initial_voice(true, true, Catalogue::builtin(), false, false);
        let mut voice = fixture
            .bus
            .publisher_declared(VoiceTiming::TOPIC, &VoiceTiming::declaration(), "voice")
            .unwrap();
        fixture.request("ready", "r1");
        Fixture::publish_speaking(&mut voice);
        let output = fixture.step(unix_ms());
        assert_eq!(output.light.unwrap().face, ExpressionFace::Resting);
        assert!(output.state.behaviours.contains(&"asleep".into()));
        assert!(output.body.is_none());
        let ack = fixture
            .bus
            .latest("expression/unplug_state")
            .unwrap()
            .unwrap();
        assert_eq!(ack.header.expires_ms, Some(500));
        assert_eq!(
            ack.parse::<serde_json::Value>().unwrap(),
            serde_json::json!({"request":"r1","asleep":true})
        );
    }

    /// lamp-52e6 on 2026-10-20 (#1699 try 3): the body said Ready and
    /// Expression never acknowledged asleep. Here everything comes as the
    /// lamp's services send it: its catalogue, declared publishers, live
    /// clocks, a light set before Expression started, and a voice whose
    /// last turn was cancelled or that says nothing fresh.
    #[test]
    fn body_ready_from_the_real_publishers_is_acknowledged_asleep() {
        for voice in [
            Some(VoiceEvent::State),
            Some(VoiceEvent::Cancelled),
            Some(VoiceEvent::Finished),
            None,
        ] {
            let catalogue = Catalogue::from_json(include_str!(
                "../../../deploy/lamp-4ace/expression-alive-lamp-4ace.json"
            ))
            .unwrap();
            let mut fixture = Fixture::with(true, true, catalogue, true);
            let bus = fixture.bus.clone();
            let now = pai_ipc::monotonic_us();
            if let Some(event) = voice {
                bus.publisher_declared(
                    pai_msgs::VoiceProgress::TOPIC,
                    &pai_msgs::VoiceProgress::declaration(),
                    "voice",
                )
                .unwrap()
                .publish_json(
                    now,
                    &pai_msgs::VoiceProgress {
                        timing: VoiceTiming {
                            stamp: ClockStamp {
                                clock_id: "test".into(),
                                at_us: now,
                                sequence: 2,
                            },
                            session_id: "voice".into(),
                            turn: 1,
                            request: 1,
                            state: Voice::Resting,
                            accepting_input: false,
                            event,
                            first_audio_us: None,
                        },
                        audio_generation: 1,
                        held: false,
                        ring: pai_msgs::RingTurn::default(),
                    },
                )
                .unwrap();
            }
            bus.publisher_declared(
                pai_body::unplug::Request::TOPIC,
                &pai_body::unplug::Request::declaration(),
                "skills",
            )
            .unwrap()
            .publish_json(now, &serde_json::json!({"request": "boot-1"}))
            .unwrap();
            bus.publisher_declared(
                pai_body::unplug::State::TOPIC,
                &pai_body::unplug::State::declaration(),
                "body",
            )
            .unwrap()
            .publish_json(
                pai_ipc::monotonic_us(),
                &serde_json::json!({"request": "boot-1", "phase": "ready", "why": ""}),
            )
            .unwrap();
            let output = fixture.service.step(pai_ipc::monotonic_us, unix_ms());
            assert!(fixture.ack(), "{voice:?} {:?}", output.state);
            assert!(output.body.is_none());
            assert!(output.state.behaviours.contains(&"asleep".into()));
            if let Some(light) = output.light {
                assert_eq!(light.face, ExpressionFace::Resting);
            }
        }
    }

    #[test]
    fn switch_off_shadow_failed_mismatch_and_stale_never_acknowledge() {
        for (enabled, unplug, phase, request, age) in [
            (true, false, "ready", "r1", 0),
            (false, true, "ready", "r1", 0),
            (true, true, "failed", "r1", 0),
            (true, true, "folding", "r1", 0),
            (true, true, "ready", "old", 0),
            (true, true, "ready", "r1", 501),
        ] {
            let mut fixture = Fixture::new(enabled, unplug);
            fixture.request(phase, request);
            let output = fixture.step(unix_ms() + age);
            assert!(!fixture.ack(), "{enabled} {unplug} {phase} {request} {age}");
            assert!(!output.state.behaviours.contains(&"ready to unplug".into()));
            if enabled && !unplug {
                assert_eq!(output.light.unwrap().face, ExpressionFace::Speaking);
            }
        }
    }

    #[test]
    fn a_matching_skills_cancel_hands_the_body_back() {
        let mut fixture = Fixture::new(true, true);
        fixture.request("ready", "r1");
        let latched = |fixture: &Fixture| fixture.service.unplug.as_ref().unwrap().latched;
        fixture.step(unix_ms());
        assert!(latched(&fixture));
        let bus = fixture.bus.clone();
        let cancel = |source: &str, request: &str| {
            bus.publisher(pai_body::unplug::CANCEL_TOPIC, Kind::Latest, source)
                .unwrap()
                .publish_json(1_000_000, &serde_json::json!({ "request": request }))
                .unwrap();
        };
        cancel("expression", "r1");
        cancel("skills", "r0");
        fixture.step(unix_ms());
        assert!(
            latched(&fixture),
            "foreign or other-request cancels keep the latch"
        );
        cancel("skills", "r1");
        let output = fixture.step(unix_ms());
        assert!(!latched(&fixture), "the body is handed back");
        assert!(!output.state.behaviours.contains(&"asleep".into()));
    }

    /// Ready to unplug, nothing is asked of the head, so the ring isn't
    /// asked to show a feeling either.
    #[test]
    fn a_lamp_ready_to_unplug_shows_no_feeling_in_the_ring() {
        use pai_msgs::{Familiarity, Felt, FeltKind, JointState, LightRequest, MoodState};
        for ready in [false, true] {
            let mut fixture =
                Fixture::with_initial_voice(true, true, Catalogue::builtin(), false, false);
            let bus = fixture.bus.clone();
            let noon = 12 * 60 - i32::from(minute_of_day(unix_ms(), 0));
            let asks = bus
                .publisher_declared(
                    LightRequest::TOPIC,
                    &LightRequest::declaration(),
                    "expression",
                )
                .unwrap();
            fixture.service.local = Some(crate::local_time::LocalTime::Offset(noon));
            fixture.service.mood = Some((bus.clone(), None, None));
            fixture.service.glow = Some((asks, crate::glow::Glow::default()));
            let mut ring = bus.subscribe(LightRequest::TOPIC, "ring").unwrap();
            let stamp = ClockStamp {
                clock_id: "test".into(),
                at_us: 1_000_000,
                sequence: 1,
            };
            bus.publisher_declared(VoiceTiming::TOPIC, &VoiceTiming::declaration(), "voice")
                .unwrap()
                .publish_json(
                    1,
                    &VoiceTiming {
                        stamp: stamp.clone(),
                        session_id: "voice".into(),
                        turn: 1,
                        request: 1,
                        state: Voice::Resting,
                        accepting_input: false,
                        event: VoiceEvent::State,
                        first_audio_us: None,
                    },
                )
                .unwrap();
            bus.publisher_declared(
                MoodState::TOPIC,
                &MoodState::declaration(),
                MoodState::SOURCE,
            )
            .unwrap()
            .publish_json(
                1,
                &MoodState {
                    stamp: stamp.clone(),
                    session_id: "mood".into(),
                    awake: 1.0,
                    energy: 0.4,
                    warmth: 0.6,
                    asleep: false,
                    attention: None,
                    familiarity: Familiarity::Unknown,
                    familiar: None,
                    breath: None,
                    felt: Some(Felt::named(FeltKind::Happy, 60_000_000)),
                },
            )
            .unwrap();
            bus.publisher_declared(JointState::TOPIC, &JointState::declaration(), "body")
                .unwrap()
                .publish_json(
                    1,
                    &JointState {
                        name: ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"]
                            .map(str::to_owned)
                            .to_vec(),
                        position: vec![0.; 5],
                        velocity: vec![0.; 5],
                        effort: vec![0.; 5],
                        commanded: vec![0.; 5],
                    },
                )
                .unwrap();
            if ready {
                fixture.request("ready", "r1");
            }
            let wall = unix_ms();
            for at_us in [1_000_000, 1_050_000, 1_100_000] {
                fixture.service.step(|| at_us, wall);
            }
            let asked = ring.recv(Duration::ZERO).unwrap().is_some();
            assert_eq!(asked, !ready, "ready to unplug: {ready}");
        }
    }

    /// On a scene the body stays on the host's clock and boot: its joints are
    /// fresh to a service on the scene's, and what is asked of the head comes
    /// on the host's clock with its whole lease left. The scene's morning is
    /// hours from the host's time, before it or after.
    #[test]
    fn on_a_scene_the_head_is_asked_on_the_hosts_clock() {
        const SCENE_US: u64 = 1_000_000;
        fn host_now() -> u64 {
            7_000_000_000
        }
        let hours = 9 * 3_600_000;
        for (name, scene_wall) in [("before", unix_ms() - hours), ("after", unix_ms() + hours)] {
            let root = std::path::Path::new("/tmp")
                .join(format!("ex-scene-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let host = Bus::new(&root).unwrap();
            let scene = host
                .clone()
                .clocks(move || scene_wall, || SCENE_US)
                .boot_id(Some("pai-sim-scene"));
            let mut service =
                Service::new_with_unplug(&scene, Catalogue::builtin(), true, "test", false)
                    .unwrap()
                    .with_body_on_host(&host, host_now)
                    .unwrap();
            let mut head = host
                .subscribe_typed(ExpressionBody::TOPIC, "body", ExpressionBody::TYPE)
                .unwrap();
            let mut voice = scene
                .publisher_declared(VoiceTiming::TOPIC, &VoiceTiming::declaration(), "voice")
                .unwrap();
            Fixture::publish_speaking(&mut voice);
            host.publisher_declared(JointState::TOPIC, &JointState::declaration(), "body")
                .unwrap()
                .publish_json(
                    host_now(),
                    &JointState {
                        name: ["base_yaw", "shoulder", "elbow", "head_roll", "head_pitch"]
                            .map(str::to_owned)
                            .to_vec(),
                        position: vec![0.; 5],
                        velocity: vec![0.; 5],
                        effort: vec![0.; 5],
                        commanded: vec![0.; 5],
                    },
                )
                .unwrap();
            let output = service.step(|| SCENE_US, scene_wall);
            let planned = output.body.expect("fresh joints, so the head is asked");
            let said = head
                .recv(Duration::ZERO)
                .unwrap()
                .expect("asked on the host's bus");
            assert_eq!(said.header.at_us, host_now(), "{name}");
            let asked: ExpressionBody = said.parse().unwrap();
            assert!(asked.check().is_ok(), "{name}: {asked:?}");
            assert_eq!(
                asked.lease.valid_until_us - host_now(),
                planned.lease.valid_until_us - SCENE_US,
                "{name}: the same time left"
            );
            assert_eq!(asked.lease.issued_us, host_now(), "{name}");
            assert_eq!(asked.offsets, planned.offsets, "{name}");
            drop(service);
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn closed_privacy_never_acknowledges() {
        let mut fixture = Fixture::new(true, true);
        fixture.request("ready", "r1");
        fixture.say(
            pai_msgs::MicrophonePrivacy::TOPIC,
            serde_json::json!({"physical_muted":true}),
        );
        assert!(
            !fixture
                .step(unix_ms())
                .state
                .behaviours
                .contains(&"ready to unplug".into())
        );
        assert!(!fixture.ack());
    }
}
