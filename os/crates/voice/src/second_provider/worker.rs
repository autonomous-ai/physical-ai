//! The second route as a provider worker, on the ordinary provider IPC:
//! the fixture's startup readiness, authority guard and credited output
//! (`crate::fixture_provider`), around [`Engine`] instead of a recording.
//!
//! [`serve`] is the process (`pai-voice worker second`): the character of
//! the Live route's configuration, told the same time, memory note and
//! conversation thread as a Live session is, with the same tools, and each
//! turn kept in that thread and the memory's journal as the Live route
//! keeps its own.
use super::{Engine, Joined, Net, SameSpeaker, Told, ToolRunner, output_request};
#[cfg(test)]
use crate::scenario_clock::monotonic_us;
use crate::{
    provider_flow::OutputSender,
    provider_worker::{ProviderInput, ProviderOutput},
    transport::{Channel, WorkerChannels},
    wire::{Control, WorkerEvent},
};
#[cfg(not(test))]
use pai_ipc::monotonic_us;
use pai_turn_owner::{BootId, BoundaryGuard, MonoTime, Snapshot};
use std::{
    cell::Cell,
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime},
};

#[cfg(test)]
mod make_queue_runs;

/// The coordinator renews authority at least this often.
const CONTROL_LEASE_US: u64 = 250_000;
/// The longest a backlog left by a stall may hold the fresh authority back
/// before the controller counts as gone, as the Live worker (#784).
const STALLED_CONTROL_US: u64 = 1_500_000;
/// Control messages taken in one tick before input and output wait.
const CONTROL_SLICE: usize = 16;
/// Input commands taken in one tick, as the Live provider worker does.
const INPUT_SLICE: usize = 8;

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// The fixture's authority bookkeeping: who owns the turn, which requests
/// are over, and whether the controller is still there.
struct Gate {
    guard: BoundaryGuard,
    flow: OutputSender,
    last_control_us: u64,
    highest_seen: u64,
    retired_through: u64,
    /// Authority snapshots that lapsed in the queue while this worker was
    /// held up, since the last one installed.
    skipped_expired: u32,
    /// The last fresh install before the first of [`Self::skipped_expired`],
    /// for how long the worker was held up.
    held_up_from_us: u64,
    /// `PAI_PRIVACY_RIDES_STALL=on` (#5611): a lease lapsed by a stall of
    /// the controller under [`STALLED_CONTROL_US`] holds the route closed
    /// instead of ending it ([`Gate::holds`]).
    rides_stall: bool,
    /// Since when it holds closed, the last authority's install.
    held_since: Option<u64>,
    /// The coordinator asked for the link's check before a ring
    /// (`Control::CheckLink`, `PAI_OFFLINE_RINGS`, #8632), taken by the
    /// loop for its watch (`link::Watch::ask`).
    link_asked: bool,
    /// The last retired request whose dropped input was journalled
    /// ([`Gate::admits`]): one line per request, not one per audio frame.
    retired_logged: Cell<u64>,
}

enum Drain {
    Empty,
    Deferred,
    Stopped,
}

impl Gate {
    fn new(boot: BootId, now_us: u64) -> Self {
        Self {
            guard: BoundaryGuard::new(boot, MonoTime::from_micros(now_us)),
            flow: OutputSender::default(),
            last_control_us: now_us,
            highest_seen: 0,
            retired_through: 0,
            skipped_expired: 0,
            held_up_from_us: now_us,
            rides_stall: false,
            held_since: None,
            link_asked: false,
            retired_logged: Cell::new(0),
        }
    }

    /// As the fixture's `install_inner`: a newer owner retires every
    /// earlier request, no owner retires all seen, and an old owner coming
    /// back is a fault. The engine drops the retired requests' work.
    fn install(&mut self, now_us: u64, state: Snapshot, engine: &mut Engine) -> io::Result<()> {
        match self.guard.install(MonoTime::from_micros(now_us), state) {
            Ok(()) => {}
            // Queued while this worker was held up (on lamp-4ace by the
            // kernel re-tuning its SD/MMC hosts, #784; it ended the voice
            // there on 2026-10-16, #960): it lapsed in the queue. Fresher
            // ones follow it; the heartbeat in `drain` ends the route if
            // none comes.
            // Read, it still proves the controller there (#8204, the first
            // builder's ruling on #8210): the heartbeat is judged from the
            // newest snapshot read, stale or not. A worker held up 2 s
            // finds every snapshot queued meanwhile lapsed (the coordinator
            // skipped its renewals while the socket was full), and its
            // heartbeat otherwise expired before the next fresh one came.
            // A lapsed snapshot grants nothing: the guard keeps the
            // authority it had, which lapses at its own lease.
            Err(pai_turn_owner::Error::ExpiredState) => {
                if self.skipped_expired == 0 {
                    self.held_up_from_us = self.last_control_us;
                }
                self.skipped_expired = self.skipped_expired.saturating_add(1);
                self.last_control_us = now_us;
                return Ok(());
            }
            Err(error) => return Err(io::Error::other(error)),
        }
        if self.skipped_expired > 0 {
            eprintln!(
                "pai-voice second: held up {} ms; {} lapsed authority snapshots skipped, going on",
                now_us.saturating_sub(self.held_up_from_us) / 1_000,
                self.skipped_expired
            );
            self.skipped_expired = 0;
        }
        engine.memory_camera(
            state.camera_allowed(MonoTime::from_micros(now_us)),
            state.camera_generation(),
        );
        engine.privacy((
            state.camera_permission() == pai_turn_owner::Permission::Allowed,
            state.camera_generation(),
            state.microphone_permission() == pai_turn_owner::Permission::Allowed,
            state.microphone_generation(),
        ));
        if let Some(since) = self.held_since.take() {
            eprintln!(
                "pai-voice second: held closed {} ms through a stall; a fresh authority came, going on",
                now_us.saturating_sub(since) / 1_000
            );
        }
        self.last_control_us = now_us;
        if let Some(owner) = state.owner() {
            if owner.turn() <= self.retired_through || owner.turn() < self.highest_seen {
                return Err(invalid(
                    "second route authority resurrected a retired owner",
                ));
            }
            self.highest_seen = owner.turn();
            self.retired_through = self.retired_through.max(owner.turn() - 1);
            engine.retire_through(self.retired_through);
        } else {
            // No owner: stopped, muted, cut by a gap or over, never cut by
            // a newer line, so nothing of it is kept for the next one.
            self.retired_through = self.retired_through.max(self.highest_seen);
            engine.stop_through(self.retired_through);
        }
        // A listener kept for the next line goes when listening stops (the
        // privacy switch, a mute) or its generation changes (#1712).
        if let Some(state) = self.guard.state() {
            engine.listening(
                state.listening_ready(MonoTime::from_micros(now_us)),
                state.microphone_generation(),
            );
        }
        Ok(())
    }

    /// Whether the route holds closed at `now_us` (#5611,
    /// `PAI_PRIVACY_RIDES_STALL=on`): its authority lapsed by time alone,
    /// valid when it was installed and not since, with the controller silent
    /// under [`STALLED_CONTROL_US`]: a stall of the controller, or of the
    /// whole board, as on lamp-06c1 during an SD log flush. Held, it takes no
    /// input and sends nothing, and listening stops ([`Engine::listening`]);
    /// the controller's next fresh authority ends the hold (`install`). Off,
    /// or past the bound, never: `fresh` and the heartbeat end it as before.
    fn holds(&mut self, now_us: u64, engine: &mut Engine) -> bool {
        if !self.rides_stall {
            return false;
        }
        let silent = now_us.saturating_sub(self.last_control_us);
        let at = MonoTime::from_micros;
        let lapsed = match self.guard.state() {
            Some(state) => {
                now_us >= state.expires_at().as_micros()
                    || (state.owner().is_some()
                        && !state.listening_ready(at(now_us))
                        && state.listening_ready(at(self.last_control_us)))
            }
            None => silent >= CONTROL_LEASE_US,
        };
        if !lapsed || silent > STALLED_CONTROL_US {
            return false;
        }
        if self.held_since.is_none() {
            self.held_since = Some(self.last_control_us);
            eprintln!(
                "pai-voice second: the controller has been silent {} ms and the lease lapsed: held closed, nothing taken or sent, up to {} ms",
                silent / 1_000,
                STALLED_CONTROL_US / 1_000
            );
            if let Some(state) = self.guard.state() {
                engine.listening(false, state.microphone_generation());
            }
        }
        true
    }

    /// As the fixture's `fresh`, less its finite-run clock rules: judged
    /// once the control queue is empty, so on the newest authority sent.
    fn fresh(&self, now_us: u64) -> io::Result<()> {
        if let Some(state) = self.guard.state()
            && (now_us >= state.expires_at().as_micros()
                || (state.owner().is_some()
                    && !state.listening_ready(MonoTime::from_micros(now_us))))
        {
            return Err(invalid("second route privacy or input lease expired"));
        }
        Ok(())
    }

    /// Input is taken only for the admitted owner, under the current
    /// microphone generation. Input for a retired request is dropped.
    fn admits(&self, now_us: u64, command: &ProviderInput) -> io::Result<bool> {
        let (request, privacy) = match command {
            ProviderInput::Start {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::Audio {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::End {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::Called {
                request,
                privacy_generation,
            }
            | ProviderInput::Voiced {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::Paused {
                request,
                privacy_generation,
            }
            | ProviderInput::StopWords {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::CountOnly {
                request,
                privacy_generation,
            }
            | ProviderInput::StepCall {
                request,
                privacy_generation,
            }
            | ProviderInput::SetupInput {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::Onboarding {
                request,
                privacy_generation,
            }
            | ProviderInput::LampSaid {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::TurnOpened {
                request,
                privacy_generation,
            }
            | ProviderInput::LookHeld {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::LookLetGo {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::WalkUnderWay {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::LongMakeHeard {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::Written {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::Reminder {
                request,
                privacy_generation,
                ..
            } => (*request, *privacy_generation),
        };
        let state = self
            .guard
            .state()
            .ok_or_else(|| invalid("second route has no authority"))?;
        if request == 0 {
            return Err(invalid(
                "second route input lost privacy or retention authority",
            ));
        }
        // Input of a retired turn is dropped unread before any authority
        // check (#7224): after a stall of the whole board the gap snapshot
        // that retired it can come before a line queued for it, and that
        // line must not end the route. A live request keeps every check.
        if request <= self.retired_through {
            if self.retired_logged.get() != request {
                self.retired_logged.set(request);
                eprintln!("pai-voice second: input of retired turn {request} dropped unread");
            }
            return Ok(false);
        }
        if !state.listening_ready(MonoTime::from_micros(now_us))
            || privacy != state.microphone_generation()
        {
            return Err(invalid(
                "second route input lost privacy or retention authority",
            ));
        }
        if state.owner().map(|owner| owner.turn()) != Some(request) {
            return Err(invalid("second route input has no matching admitted owner"));
        }
        Ok(true)
    }

    /// Output of a request goes only to its owner while input is retained.
    fn may_send(&self, now_us: u64, event: &ProviderOutput) -> io::Result<()> {
        let Some(request) = output_request(event) else {
            return Ok(());
        };
        let state = self
            .guard
            .state()
            .ok_or_else(|| invalid("second route output has no authority"))?;
        if !state.listening_ready(MonoTime::from_micros(now_us))
            || state.owner().map(|owner| owner.turn()) != Some(request)
        {
            return Err(invalid("second route output lost original owner"));
        }
        Ok(())
    }

    /// Taking an event from Engine does not authorize a later IPC retry. A
    /// camera change can revoke its scope, or its original start deadline
    /// can expire, while the microphone owner stays.
    /// `true` consumes the pending entry. A discard spends no output credit.
    fn send_or_discard(
        &mut self,
        engine: &Engine,
        now_us: u64,
        event: &ProviderOutput,
        send: impl FnOnce(&ProviderOutput) -> io::Result<()>,
    ) -> io::Result<bool> {
        if !engine.current_output(event) {
            return Ok(true);
        }
        if let ProviderOutput::RequestedAudio {
            request,
            session,
            offer,
        } = event
            && (offer.check().is_err()
                || offer.context.request != *request
                || offer.context.provider_session != *session
                || now_us < offer.issued_us
                || now_us >= offer.start_before_us)
        {
            return Ok(true);
        }
        self.may_send(now_us, event)?;
        self.flow.try_send(|| send(event))
    }

    fn drain(&mut self, control: &mut Channel, engine: &mut Engine) -> io::Result<Drain> {
        let mut drained = Drain::Deferred;
        for _ in 0..CONTROL_SLICE {
            // A stale renewal with the next one behind it is passed over, as
            // the audio workers do: at start the coordinator renews every
            // 20 ms, and a first look 120 ms or more after Ready otherwise
            // found the third renewal stale and ended the voice (#4332).
            match control.receive_renewed(Control::is_renewal)? {
                Some(Control::Stop) => {
                    // Its Days session closed, so a restart leaves none (#1722, D).
                    crate::remember::close_at_exit();
                    return Ok(Drain::Stopped);
                }
                Some(Control::Authority { snapshot }) => {
                    self.install(monotonic_us(), snapshot, engine)?
                }
                Some(Control::ProviderOutputCapacity { through }) => self.flow.grant(through)?,
                Some(Control::CheckLink) => self.link_asked = true,
                // The Stuffy air skill's line said (#8773): the air's note
                // counts as told then.
                Some(Control::AirSaid { .. }) => {}
                Some(
                    Control::StartCapture
                    | Control::RingHold { .. }
                    | Control::ConnectReference { .. },
                ) => {
                    return Err(invalid("invalid second route provider control"));
                }
                None => {
                    drained = Drain::Empty;
                    break;
                }
            }
        }
        // While a backlog left by a stall is still being read, the fresh
        // authority may be further down it: the heartbeat is judged once
        // the queue is empty, or after the longest stall a gap may be.
        // With `PAI_PRIVACY_RIDES_STALL=on` (#5611) a silence under the
        // longest stall holds the route closed instead (`holds`).
        let silent = monotonic_us().saturating_sub(self.last_control_us);
        if silent > STALLED_CONTROL_US
            || (matches!(drained, Drain::Empty) && silent >= CONTROL_LEASE_US && !self.rides_stall)
        {
            return Err(invalid("second route controller heartbeat expired"));
        }
        Ok(drained)
    }
}

/// A request's answer sound as it goes out: when its first samples went and
/// how many, so its end is when they have all been played (the first sound
/// plus their length at [`super::net::TTS_SAMPLE_RATE`]).
#[derive(Debug, Default)]
struct AnswerSound {
    request: Option<u64>,
    first: Option<Instant>,
    samples: u64,
}

impl AnswerSound {
    fn heard(&mut self, event: &ProviderOutput, at: Instant) {
        if let ProviderOutput::Audio {
            request, samples, ..
        } = event
        {
            if self.request != Some(*request) {
                *self = Self {
                    request: Some(*request),
                    first: Some(at),
                    samples: 0,
                };
            }
            self.samples += samples.len() as u64;
        }
    }

    /// When `request`'s answer ends playing; now for one with no sound.
    fn ends(&self, request: u64) -> Instant {
        match (self.request == Some(request), self.first) {
            (true, Some(first)) => {
                first
                    + Duration::from_micros(
                        self.samples * 1_000_000 / u64::from(super::net::TTS_SAMPLE_RATE),
                    )
            }
            _ => Instant::now(),
        }
    }
}

/// The session person (the memory owner's decisions of 23 Nov,
/// `crate::session_person`): while the session person's face is in view,
/// another face in view does not take their line to the room; only a face
/// not theirs seen speaking it does. `on` only; off, as before.
pub const SESSION_PERSON_ENVIRONMENT: &str = "PAI_SESSION_PERSON";

/// Requests whose carried line was journalled as their person's since the
/// worker started ([`keep_out_scoped`]), for the journal's count.
static CARRIED_JOURNALLED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The last request whose carried line was journalled as its person's
/// ([`keep_out_scoped`]), so its journal line prints once per request, not
/// once per output event (#7814: one carried answer printed it 49 times in
/// 0.75 s). `u64::MAX` before the first.
static CARRIED_JOURNALLED_LAST: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(u64::MAX);

/// Whether `request` is a new one for `last`, the last request seen, which
/// it then becomes: a request's events after its first give false.
pub(crate) fn first_for_request(last: &std::sync::atomic::AtomicU64, request: u64) -> bool {
    last.swap(request, std::sync::atomic::Ordering::Relaxed) != request
}

/// The journal's count for `request`'s carried line, bumped in `count`, on
/// its first event only ([`first_for_request`] on `last`); `None` after.
pub(crate) fn carried_journalled_once(
    last: &std::sync::atomic::AtomicU64,
    count: &std::sync::atomic::AtomicU64,
    request: u64,
) -> Option<u64> {
    first_for_request(last, request)
        .then(|| count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1)
}

/// The journal's line for a carried line journalled as its person's: the
/// request and the count so far, no words and no name.
pub(crate) fn carried_journalled_line(request: u64, count: u64) -> String {
    format!(
        "pai-voice second: request {request}: a carried line read as its person's is journalled in their record ({count} so far)"
    )
}

/// The worker's flag for a slow first round making a sound (sixth-P3,
/// [`super::CUE_AFTER`]), right after the second route's configuration:
/// always given by the coordinator.
pub const WAIT_CUE_FLAG: &str = "--wait-cue";

/// The worker's flag for a turn the chat never began saying
/// [`super::DOWN_LINE`]: always given by the coordinator.
pub const DOWN_LINE_FLAG: &str = "--down-line";

/// The worker's flag when this route is the lamp's only voice
/// (`PAI_VOICE_ROUTE=second`): it says no [`super::ANNOUNCEMENT`], as there
/// is no other voice to differ from, says due reminders, and takes its
/// input late as the Live worker does.
pub const ONLY_VOICE_FLAG: &str = "--only-voice";

pub const GEMINI_SPEECH_FLAG: &str = "--gemini-speech";

/// The lamp's one voice (`PAI_SECOND_SPEECH`): every sentence it says, its
/// wait's sounds, its reminders and the skills' say, and never another's
/// (the owner, 19 Oct: "it should be one voice per lamp").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeechRoute {
    Gemini,
    ElevenLabs,
    OpenAi,
}

/// The second route's own flags, given right after its configuration, each
/// only when on, in the order of the fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RouteFlags {
    /// A slow first round makes a sound: always on a lamp.
    pub wait_cue: bool,
    /// A turn the chat never began says the down line: always on a lamp.
    pub down_line: bool,
    /// `PAI_VOICE_ROUTE=second`, set by the coordinator's routes.
    pub only_voice: bool,
    /// `PAI_SECOND_SPEECH`: the lamp's one voice; `None`, the configured
    /// voice (`second.json`'s `tts_provider`).
    pub speech: Option<SpeechRoute>,
}

const SPEECHES: [(SpeechRoute, &str, &str); 3] = [
    (SpeechRoute::Gemini, "gemini", GEMINI_SPEECH_FLAG),
    (SpeechRoute::ElevenLabs, "elevenlabs", "--elevenlabs-speech"),
    (SpeechRoute::OpenAi, "openai", "--openai-speech"),
];

impl RouteFlags {
    /// Whether the lamp's one voice is Gemini's.
    pub fn gemini_speech(&self) -> bool {
        self.speech == Some(SpeechRoute::Gemini)
    }

    /// The provider the configured voice is asked of: the one chosen, or
    /// `second.json`'s; `None` when the voice is Gemini's.
    pub fn voice_provider(
        &self,
        configured: crate::second_config::TtsProvider,
    ) -> Option<crate::second_config::TtsProvider> {
        use crate::second_config::TtsProvider;
        match self.speech {
            Some(SpeechRoute::Gemini) => None,
            Some(SpeechRoute::ElevenLabs) => Some(TtsProvider::ElevenLabs),
            Some(SpeechRoute::OpenAi) => Some(TtsProvider::OpenAi),
            None => Some(configured),
        }
    }

    /// The service's own: the wait's sound and the down line always on.
    pub fn of_the_service() -> Self {
        Self {
            wait_cue: true,
            down_line: true,
            only_voice: false,
            speech: None,
        }
    }

    /// The worker's flags for these switches, in order.
    pub fn flags(&self) -> Vec<&'static str> {
        let mut flags = Vec::new();
        for (on, flag) in [
            (self.wait_cue, WAIT_CUE_FLAG),
            (self.down_line, DOWN_LINE_FLAG),
            (self.only_voice, ONLY_VOICE_FLAG),
        ] {
            if on {
                flags.push(flag);
            }
        }
        flags.extend(
            SPEECHES
                .iter()
                .filter(|(route, ..)| self.speech == Some(*route))
                .map(|(.., flag)| *flag),
        );
        flags
    }

    /// Take the leading flags off the worker's, in order.
    pub fn take(mut flags: &[String]) -> (Self, &[String]) {
        let mut next = |flag: &str| match flags {
            [first, rest @ ..] if first == flag => {
                flags = rest;
                true
            }
            _ => false,
        };
        let wait_cue = next(WAIT_CUE_FLAG);
        let down_line = next(DOWN_LINE_FLAG);
        let only_voice = next(ONLY_VOICE_FLAG);
        let speech = SPEECHES
            .iter()
            .find(|(.., flag)| next(flag))
            .map(|(speech, ..)| *speech);
        (
            Self {
                wait_cue,
                down_line,
                only_voice,
                speech,
            },
            flags,
        )
    }
}

/// Whether this route checks short sounds: only with `--sounds-checked` and `--attention` together.
pub fn checks_sounds(files: &crate::provider_worker::Files) -> bool {
    files.attention && files.sounds_checked
}

fn decline_offered(offered: bool, simple_call: bool) -> bool {
    offered && !simple_call
}

/// The `worker second` flags, as `coordinator::provider_arguments` passes
/// them.
pub fn parse_flags(dir: &Path, flags: &[String]) -> io::Result<crate::provider_worker::Parsed> {
    let mut parsed = crate::provider_worker::parse_flags(dir, flags)?;
    // This route does not declare the watch tools, so no watch is set here
    // that nothing would hear (#7761).
    parsed.0.tools.watch = false;
    // `PAI_SIMPLE_CALL`: every line let out is the lamp's, so the model is
    // offered no `not_for_me`, and no note tells it a line may be people's
    // talk (the product owner, 27 Nov 2026).
    parsed.0.tools.decline = decline_offered(
        parsed.0.tools.decline,
        crate::second_provider::simple_call_on(),
    );
    Ok(parsed)
}

/// The key for Gemini's API: the voice unit's credential `gemini.key`
/// (`LoadCredential=gemini.key:<file>`, in `credentials`, its
/// `CREDENTIALS_DIRECTORY`), as DeepSeek's is; without it, the provider
/// configuration's when that is a Google API key. A credential
/// there but unreadable (not private, a link) is refused, never passed
/// over. A relay's key is never sent to Google: without a Google key the
/// worker does not start.
pub fn gemini_key(
    provider: &crate::config::ProviderConfig,
    credentials: Option<&std::ffi::OsStr>,
) -> io::Result<crate::second_config::Key> {
    use crate::second_config::{GEMINI_CREDENTIAL, unit_credential};
    match unit_credential(credentials, GEMINI_CREDENTIAL) {
        Ok(key) => return Ok(key),
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        Err(_) => {}
    }
    match provider.google_credential_file() {
        Some(file) => crate::second_config::credential(file),
        None => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Gemini's speech calls Google directly and needs a Google API key: the voice unit's credential gemini.key (LoadCredential=gemini.key:<file>); the key in the provider configuration goes to a relay and is not given to Google",
        )),
    }
}

/// The status the person's own DeepSeek key was last refused with, 0 while
/// it never was in this run (#2094): what `voice-keys` tells pai-health.
static OWN_KEY_REFUSED: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);

/// The health part that says whether the person's own key still works.
pub const OWN_KEY_HEALTH: &str = "voice-keys";
/// Its publisher's name on the bus, which takes `[a-z][a-z0-9_]{0,31}`
/// only: `voice-keys` itself is refused there, so the part never reported
/// (found by the test of the reviewer's P2 on #2167).
pub const OWN_KEY_PUBLISHER: &str = "voice_keys";

/// The warning pai-health shows once the person's key was refused.
pub const OWN_KEY_REFUSED_WORDS: &str = "your DeepSeek key was refused, using the lamp's own";
/// The warning once the person's own model failed a request for any reason
/// but a refused key (a 5xx, 402, 404, 429, another 400, or no answer:
/// `services::gives_way`, #8362): the lamp's own model answers.
pub const OWN_MODEL_DOWN_WORDS: &str = "your own model couldn't answer, using the lamp's own";

/// `voice-keys`' report: well, with whose DeepSeek key it uses (`uses`:
/// `own` or `lamp`), or the warning once the person's own key (`own`) was
/// refused. Without the person's key it is well, `uses=lamp`, so a part
/// that reported once never goes quiet when the key is removed (the
/// reviewer's P2 on #2167).
pub fn own_key_health(own: bool, refused: u16) -> pai_msgs::Diagnostic {
    match (own, refused) {
        (false, _) => pai_msgs::Diagnostic::ok(OWN_KEY_HEALTH).with("uses", "lamp"),
        (true, 0) => pai_msgs::Diagnostic::ok(OWN_KEY_HEALTH).with("uses", "own"),
        (true, status) => pai_msgs::Diagnostic::new(
            pai_msgs::Level::Warn,
            OWN_KEY_HEALTH,
            if matches!(status, 401 | 403) {
                OWN_KEY_REFUSED_WORDS
            } else {
                OWN_MODEL_DOWN_WORDS
            },
        )
        .with("status", status),
    }
}

/// The warning pai-health shows once the person's own ElevenLabs voice was
/// refused (#8367).
pub const OWN_VOICE_REFUSED_WORDS: &str = "your ElevenLabs key was refused, using the lamp's own";
/// The same for the person's own Gemini voice (#8754).
pub const OWN_GEMINI_VOICE_REFUSED_WORDS: &str =
    "your Gemini voice key was refused, using the lamp's own";

/// The same for the person's own Gradium voice.
pub const OWN_GRADIUM_VOICE_REFUSED_WORDS: &str =
    "your Gradium voice key was refused, using the lamp's own";
/// The same for the person's own HeyGen voice.
pub const OWN_HEYGEN_VOICE_REFUSED_WORDS: &str =
    "your HeyGen voice key was refused, using the lamp's own";

/// `voice-keys`' warning once ElevenLabs refused the person's own voice
/// with `status` (#8367); none while it never was.
pub fn own_voice_health(status: u16) -> Option<pai_msgs::Diagnostic> {
    own_voice_health_of(status, false)
}

/// [`own_voice_health`], naming Gemini's voice when `gemini` (#8754).
pub fn own_voice_health_of(status: u16, gemini: bool) -> Option<pai_msgs::Diagnostic> {
    own_voice_health_by(status, gemini, super::net::REFUSED_BY_NONE)
}

/// [`own_voice_health_of`], naming Gradium's or HeyGen's voice when `by` is
/// [`super::net::REFUSED_BY_GRADIUM`] or [`super::net::REFUSED_BY_HEYGEN`].
pub fn own_voice_health_by(status: u16, gemini: bool, by: u8) -> Option<pai_msgs::Diagnostic> {
    (status != 0).then(|| {
        pai_msgs::Diagnostic::new(
            pai_msgs::Level::Warn,
            OWN_KEY_HEALTH,
            match by {
                _ if gemini => OWN_GEMINI_VOICE_REFUSED_WORDS,
                super::net::REFUSED_BY_GRADIUM => OWN_GRADIUM_VOICE_REFUSED_WORDS,
                super::net::REFUSED_BY_HEYGEN => OWN_HEYGEN_VOICE_REFUSED_WORDS,
                _ => OWN_VOICE_REFUSED_WORDS,
            },
        )
        .with("status", status)
    })
}

/// `voice-keys`' report at this worker's start, if it reports at all:
/// whenever the switch is on, with the person's DeepSeek key (`own`) or
/// without it (the reviewer's P2 on #2167). Off, none.
pub fn own_key_report(switch_on: bool, own: bool) -> Option<pai_msgs::Diagnostic> {
    switch_on.then(|| own_key_health(own, 0))
}

/// `voice-keys` stopping on purpose (#2415's P3), said at this worker's
/// start with the switch off: own keys turned off at runtime restart the
/// voice, and the part a run before reported would otherwise stay quiet
/// until pai-health restarts, counted as a part that stopped working (Not
/// feeling well's droop). pai-health forgets a part that never reported,
/// so on a lamp that never had the switch on it changes nothing. On, none:
/// the part reports.
pub fn own_key_stopping_at_start(switch_on: bool) -> Option<pai_msgs::Diagnostic> {
    (!switch_on).then(|| pai_msgs::Diagnostic::stopping(OWN_KEY_HEALTH))
}

/// `voice-keys` stopping on purpose when the second route's worker is
/// dropped (#960): the voice goes on with Gemini alone, and the part that
/// worker reported is gone with it, not failing. With the switch off it
/// never reported, so none.
pub fn own_key_stopping_on_drop(switch_on: bool) -> Option<pai_msgs::Diagnostic> {
    switch_on.then(|| pai_msgs::Diagnostic::stopping(OWN_KEY_HEALTH))
}

/// `report` said once under `voice-keys`' publisher, if there is a bus;
/// nothing, and no error, if not.
pub fn say_own_key_once(bus_root: Option<&Path>, report: &pai_msgs::Diagnostic) {
    let Some(mut out) = bus_root
        .and_then(|root| pai_bus::Bus::new(root).ok())
        .and_then(|bus| {
            bus.publisher_declared(
                pai_msgs::Diagnostic::TOPIC,
                &pai_msgs::Diagnostic::declaration(),
                OWN_KEY_PUBLISHER,
            )
            .ok()
        })
    else {
        return;
    };
    crate::bus_out::loud(
        out.publish_json(pai_ipc::monotonic_us(), report),
        out.topic(),
    );
}

/// Whether Phonon speaks (#8754).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PhononChoice {
    /// Not chosen, the switch off, or a name this build doesn't offer.
    Not,
    /// Chosen, but the lamp speaks another language: Phonon 31m is English
    /// only, so the lamp's one voice speaks.
    NotEnglish,
    Chosen(pai_msgs::phonon::Voice),
}

/// The person's Phonon choice, from the unit's credential
/// (`own_phonon.voice`), with `PAI_OWN_KEYS` `own_keys` and the lamp's
/// `language` (`None` is English).
pub(crate) fn phonon_chosen(
    own_keys: bool,
    credentials: Option<&std::ffi::OsStr>,
    language: Option<crate::language::Language>,
) -> PhononChoice {
    if !own_keys {
        return PhononChoice::Not;
    }
    let Ok(text) =
        crate::second_config::unit_credential(credentials, pai_msgs::phonon::CHOSEN_CREDENTIAL)
    else {
        return PhononChoice::Not;
    };
    match (
        pai_msgs::phonon::voice(text.expose().lines().next().unwrap_or("")),
        language,
    ) {
        (None, _) => PhononChoice::Not,
        (Some(_), Some(_)) => PhononChoice::NotEnglish,
        (Some(voice), None) => PhononChoice::Chosen(voice),
    }
}

#[cfg(test)]
mod phonon_choice_tests {
    use super::{PhononChoice, phonon_chosen};
    use std::os::unix::fs::PermissionsExt;

    /// #8754: Phonon speaks only when chosen (a voice offered, in the
    /// unit's `own_phonon.voice`), with `PAI_OWN_KEYS` on, and while the
    /// lamp speaks English; otherwise the lamp's one voice, as before.
    #[test]
    fn phonon_speaks_when_chosen_switched_on_and_in_english() {
        let dir = std::env::temp_dir().join(format!("phonon-choice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let credentials = Some(dir.as_os_str());
        let choose = |text: &str| {
            let file = dir.join(pai_msgs::phonon::CHOSEN_CREDENTIAL);
            std::fs::write(&file, text).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
        };
        assert_eq!(phonon_chosen(true, credentials, None), PhononChoice::Not);
        assert_eq!(phonon_chosen(true, None, None), PhononChoice::Not);
        choose("Hugh\n");
        assert_eq!(
            phonon_chosen(true, credentials, None),
            PhononChoice::Chosen(pai_msgs::phonon::voice("Hugh").unwrap())
        );
        assert_eq!(phonon_chosen(false, credentials, None), PhononChoice::Not);
        assert_eq!(
            phonon_chosen(
                true,
                credentials,
                Some(crate::language::Language::Vietnamese)
            ),
            PhononChoice::NotEnglish
        );
        choose("Kore\n");
        assert_eq!(phonon_chosen(true, credentials, None), PhononChoice::Not);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// The voice's own side of [`own_key_stopping_on_drop`]: with the bus on
/// (`PAI_BUS=on`) and `PAI_OWN_KEYS=on` in its environment, `voice-keys`
/// is said to be stopping once the second worker was dropped, and each time
/// the voice goes into its wait (the privacy slide, the mute, a hand's sleep),
/// where no second worker runs.
pub fn own_key_dropped_from_environment() {
    let switch_on =
        pai_env::var_os(crate::second_config::OWN_KEYS_ENV).is_some_and(|value| value == "on");
    let Some(report) = own_key_stopping_on_drop(switch_on) else {
        return;
    };
    let flags = crate::bus_out::worker_arguments_from_environment();
    if let Ok((root, _)) = crate::bus_out::take_root(&flags) {
        say_own_key_once(root.as_deref(), &report);
    }
}

/// With `PAI_OWN_KEYS=on` and a bus: `voice-keys` reported to pai-health
/// every second, as a running part reports, for as long as this worker
/// runs, with the person's DeepSeek key (`own`) or without it. A key kept
/// and then removed restarts the voice without one, and the part goes on
/// reporting, so it is never stale for good. Without a bus, nothing.
/// `refused` and `voice` are the counters it reads: the process-wide
/// `OWN_KEY_REFUSED` and `OWN_VOICE_REFUSED` in the voice, a test's own in
/// a test binary where other tests write those (#8711's flake).
fn report_own_key(
    bus_root: Option<&Path>,
    own: bool,
    refused: &'static std::sync::atomic::AtomicU16,
    voice: &'static std::sync::atomic::AtomicU16,
) {
    let Some(mut health) = bus_root
        .and_then(|root| pai_bus::Bus::new(root).ok())
        .and_then(|bus| {
            bus.publisher_declared(
                pai_msgs::Diagnostic::TOPIC,
                &pai_msgs::Diagnostic::declaration(),
                OWN_KEY_PUBLISHER,
            )
            .ok()
        })
    else {
        return;
    };
    std::thread::spawn(move || {
        loop {
            let refused = refused.load(std::sync::atomic::Ordering::Relaxed);
            let voice = voice.load(std::sync::atomic::Ordering::Relaxed);
            let gemini =
                super::net::OWN_VOICE_REFUSED_GEMINI.load(std::sync::atomic::Ordering::Relaxed);
            let by = super::net::OWN_VOICE_REFUSED_BY.load(std::sync::atomic::Ordering::Relaxed);
            let report = match (refused, own_voice_health_by(voice, gemini, by)) {
                (0, Some(voice)) => voice,
                _ => own_key_health(own, refused),
            };
            crate::bus_out::loud(
                health.publish_json(pai_ipc::monotonic_us(), &report),
                health.topic(),
            );
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

/// How the journal names where DeepSeek is asked: never a URL. With the
/// person's own key, its host, so a changed endpoint shows in every start's
/// line, not only the day it was set (Third's P3 on #2167).
pub(crate) fn deepseek_where(hosted: &crate::second_config::Hosted) -> String {
    if hosted.own_deepseek.is_some() {
        format!(
            "with the person's own key, at {} (PAI_OWN_KEYS)",
            crate::second_config::host(
                hosted
                    .deepseek_base_url
                    .as_deref()
                    .unwrap_or(crate::second_config::DEEPSEEK_BASE_URL)
            )
        )
    } else if hosted.deepseek_base_url.is_some() {
        "through the relay with its credential (deepseek_base_url)".to_owned()
    } else {
        "on DeepSeek's own API".to_owned()
    }
}

/// The memory's observation pass (#1693 (2)) at `base` (DeepSeek's API, or
/// the relay's), thinking off, for its dry run (`pai-voice-eval observe-dry`,
/// #1693 (4)).
pub fn observer_at(base: &str, model: &str, key: &str) -> io::Result<crate::remember::Observer> {
    let chat =
        crate::second_provider::net::Chat::deepseek_at(base, model, key, Arc::new(Vec::new), false)
            .map_err(|error| io::Error::other(error.to_string()))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    Ok(Box::new(move |input| {
        runtime.block_on(async {
            tokio::time::timeout(
                crate::remember::OBSERVE_DEADLINE,
                ask_observations(&chat, input),
            )
            .await
            .ok()
            .flatten()
        })
    }))
}

/// One observation pass: the prompt, the job as quoted data, and the
/// model's whole answer read as [`crate::remember::observe_output`]. A job
/// given its day (`"today"`, `PAI_MEMORY_EVENTS`) is asked for an event's
/// day too ([`crate::remember::observe_prompt`]); any other as before.
/// The observation pass's system prompt for `input`: the day's line with
/// `"today"`, the summary's with `"summary"`, and [`OBSERVE_KEPT`] with
/// `"kept"` (C40).
///
/// [`OBSERVE_KEPT`]: crate::remember::OBSERVE_KEPT
fn observe_system_prompt(input: &serde_json::Value) -> String {
    let mut prompt = crate::remember::observe_prompt(input.get("today").is_some()).into_owned();
    if input.get("summary").is_some() {
        prompt.push_str(crate::remember::OBSERVE_SUMMARY);
    }
    if input.get("kept").is_some() {
        prompt.push_str(crate::remember::OBSERVE_KEPT);
    }
    prompt
}

async fn ask_observations(
    chat: &crate::second_provider::net::Chat,
    input: &serde_json::Value,
) -> Option<serde_json::Value> {
    let prompt = observe_system_prompt(input);
    let mut stream = chat
        .send(&[
            crate::second_provider::net::Message::system(prompt),
            crate::second_provider::net::Message::user(input.to_string()),
        ])
        .await
        .ok()?;
    let mut text = String::new();
    while let Some(event) = stream.next().await.ok()? {
        match event {
            crate::second_provider::net::ChatEvent::Text(piece) => text.push_str(&piece),
            crate::second_provider::net::ChatEvent::Done => break,
            _ => {}
        }
    }
    crate::remember::observe_output(&text)
}

/// The real services as `route` sets them: the mind, which alone answers, and
/// the configured voice, or Gemini's in its place, saying so in the journal
/// once. Refused with no mind configured ([`crate::second_config::no_mind`]).
pub fn services(
    config: crate::second_config::SecondConfig,
    provider: &crate::config::ProviderConfig,
    route: RouteFlags,
    credentials: Option<&std::ffi::OsStr>,
) -> io::Result<Net> {
    let own_keys =
        pai_env::var_os(crate::second_config::OWN_KEYS_ENV).is_some_and(|value| value == "on");
    services_on_the_lamp(
        config,
        provider,
        route,
        credentials,
        (own_keys, std::path::Path::new(pai_msgs::phonon::SOCKET)),
    )
}

/// [`services`], with `PAI_OWN_KEYS` read as `own_keys` and Phonon
/// (#8754), when chosen, asked at `phonon_at`: tests give a socket of
/// their own.
pub(crate) fn services_on_the_lamp(
    mut config: crate::second_config::SecondConfig,
    provider: &crate::config::ProviderConfig,
    route: RouteFlags,
    credentials: Option<&std::ffi::OsStr>,
    (own_keys, phonon_at): (bool, &std::path::Path),
) -> io::Result<Net> {
    let gemini = config.gemini.clone();
    if config.agent_url.is_none() {
        return Err(crate::second_config::no_mind());
    }
    let hosted = config.hosted.clone();
    // The lamp's one voice (#1712). A provider chosen over the configured
    // one takes its own default voice: a configured voice's name is that
    // provider's.
    if let Some(provider) = route.voice_provider(config.tts_provider)
        && provider != config.tts_provider
    {
        config.tts_provider = provider;
        config.tts_voice = None;
    }
    let fallback = config.tts_provider.name();
    let speaks_as =
        super::net::voice_told(config.tts_provider, config.tts_voice.as_deref()).to_owned();
    let configured_model = config
        .tts_model
        .clone()
        .unwrap_or_else(|| super::net::default_model(config.tts_provider).to_owned());
    let key = route
        .gemini_speech()
        .then(|| gemini_key(provider, credentials))
        .transpose()?;
    let routable = relay_routable(&config, route, key.as_ref());
    // The text model as the FAQ tells it (#8729, `crate::faq_now`).
    crate::faq_now::keep_text_model("lamp-mind".to_owned());
    if hosted.own_chat.is_some() || hosted.own_deepseek.is_some() {
        eprintln!(
            "pai-voice: the mind answers every line: the person's own model key is left unused"
        );
    }
    let mut net = Net::new(config).map_err(io::Error::other)?;
    let call = |model| {
        key.as_ref().map(|key| super::services::GeminiCall {
            base_url: &gemini.base_url,
            key: key.expose(),
            model,
        })
    };
    eprintln!("pai-voice second: pai-mind answers");
    if !route.gemini_speech() {
        eprintln!(
            "pai-voice second: the voice is {fallback}, model {configured_model}, the lamp's one voice"
        );
        // The voice in use, after the language's and the chosen one (#5394).
        eprintln!("pai-voice: the voice speaks as {speaks_as}");
    }
    if route.gemini_speech()
        && let Some(call) = call(&gemini.speech_model)
    {
        net = net
            .speaking_with_gemini(&call, provider.voice())
            .map_err(io::Error::other)?;
        eprintln!(
            "pai-voice second: the voice is Gemini ({}, voice {}), the lamp's one voice",
            gemini.speech_model,
            provider.voice()
        );
    }
    // The person's own Gemini voice over the lamp's one voice (#8754): from
    // `hosted`, which the unit's PAI_SECOND_SPEECH above never clears, at
    // Google's own API with the model the keys helper checked.
    let (with_own, persons) = net
        .speaking_in_the_persons_gemini_voice()
        .map_err(io::Error::other)?;
    net = with_own;
    if persons {
        eprintln!(
            "pai-voice second: the voice is the person's own Gemini voice ({}), at Google with their key; the lamp's one voice says what it can't (PAI_OWN_KEYS)",
            crate::second_config::GEMINI_SPEECH_MODEL
        );
    }
    // The person's own Gradium or HeyGen voice over the lamp's one voice, from
    // `hosted` (left out there where the service lacks the lamp's language,
    // `with_own_keys`), at the service's own API.
    let (with_own, persons) = net
        .speaking_in_the_persons_pcm_voice()
        .map_err(io::Error::other)?;
    net = with_own;
    if persons && let Some(own) = &hosted.own_pcm_voice {
        eprintln!(
            "pai-voice second: the voice is the person's own {} voice, at {} with their key; the lamp's one voice says what it can't (PAI_OWN_KEYS)",
            own.provider.name(),
            crate::second_config::host(own.provider.base_url())
        );
    }
    // Phonon on the lamp (#8754): the person's choice, over the lamp's one
    // voice, which stays for what Phonon can't say.
    match phonon_chosen(own_keys, credentials, crate::language::at_start()) {
        PhononChoice::Chosen(voice) => {
            net = net.speaking_on_the_lamp(phonon_at, voice);
            eprintln!(
                "pai-voice second: the voice is Phonon on the lamp, voice {}, the lamp's one voice for what it can't say (PAI_OWN_KEYS)",
                voice.name
            );
        }
        PhononChoice::NotEnglish => eprintln!(
            "pai-voice second: Phonon is chosen but speaks English only; the lamp's one voice (PAI_OWN_KEYS)"
        ),
        PhononChoice::Not => {}
    }
    // The configured voice's connection opened as a line begins (#1712).
    eprintln!("pai-voice second: the configured voice's connection is opened as a line begins");
    // The relay's near addresses, asked in the background (#2882): always
    // on a lamp; never in a test, whose fixture is no relay to ask.
    if cfg!(not(test)) {
        let may = |on: bool| {
            if on {
                "may be near"
            } else {
                "stays at its own"
            }
        };
        eprintln!(
            "pai-voice second: the relay is asked for near addresses, never on a turn's way: speech {}, listening {}",
            may(routable.speech),
            may(routable.listening)
        );
        net = net.routing_through_the_relay(routable);
    }
    // The stop words as key terms on the cut-in's own stream too (#5076).
    let stop_terms = crate::stop_words::key_terms_from_environment();
    if stop_terms {
        eprintln!(
            "pai-voice second: listening asks for the stop words as key terms ({})",
            crate::stop_words::KEYTERM_ENVIRONMENT
        );
    }
    // The words of a skill's make listened for (lamp-9adf, 17 Nov).
    if crate::second_provider::net::key_terms::skill_terms_on() {
        eprintln!(
            "pai-voice second: listening asks for a skill's make as key terms ({})",
            crate::second_provider::net::key_terms::SKILL_ENVIRONMENT
        );
    }
    Ok(net
        .asking_for_the_stop_words(stop_terms)
        .warming_the_speech(true)
        .speaking_on_a_socket(false))
}

/// What the relay's near addresses may take (#2882):
/// speech when the configured voice speaks, listening when it is the relay's; speech and
/// listening only with the relay's key, so a key of another service's in
/// `second.json` never goes to the relay's near address; the route's own
/// Gemini voice only when it already goes through the relay with
/// the relay's key (`gemini_key`, never a Google key); for none whose address
/// the voice unit's environment gave.
pub(crate) fn relay_routable(
    config: &crate::second_config::SecondConfig,
    route: RouteFlags,
    gemini_key: Option<&crate::second_config::Key>,
) -> super::services::Routable {
    super::services::Routable {
        // Never the person's own voice (#8367): their key goes to
        // ElevenLabs' own API alone, never to the relay's near address.
        speech: !route.gemini_speech()
            && config.tts_key == config.llm_key
            && config.hosted.lamps_voice.is_none()
            && config.hosted.own_gemini_voice.is_none()
            && config.hosted.own_pcm_voice.is_none()
            && !config.pinned.speech,
        listening: matches!(&config.stt, crate::second_config::Stt::Autonomous { key, .. } if *key == config.llm_key)
            && !config.pinned.listening,
        gemini: route.gemini_speech()
            && gemini_key == Some(&config.llm_key)
            && config.gemini.base_url != crate::second_config::GEMINI_BASE_URL
            && !config.pinned.gemini,
    }
}

/// The functions a text's chat is given: the lamp's
/// ([`crate::tools::uncut_within`] this route's bounds), and
/// [`crate::tools::THE_TIME`] only for elsewhere (the time here is told in
/// every request), within [`crate::second_provider::MAX_TOOLS`]
/// ([`crate::tools::fit_within`]): cut by [`chat_cut`], never a core skill's
/// function.
pub fn chat_tools(tools: &crate::tools::Settings) -> Vec<pai_gemini::Tool> {
    let places = tools.clock && tools.places;
    let (lamp, skills, core) = crate::tools::uncut_within(
        tools,
        crate::second_provider::MAX_TOOLS,
        crate::second_provider::MOST_DESCRIPTION_BYTES,
    );
    let told = time_elsewhere(lamp, places);
    crate::tools::fit_within(
        told,
        &chat_cut(skills),
        &core,
        crate::second_provider::MAX_TOOLS,
    )
}

/// The order the bound cuts these functions in (the first builder on #2614
/// and #2644): the time elsewhere, then `skills` ([`crate::tools::uncut`]'s
/// cut: `reports_state` with `PAI_REPORTS=on`, then those not a core
/// skill's). A core skill's function, `reports_stop` and the lamp's own
/// actions are never in it.
pub fn chat_cut(skills: Vec<String>) -> Vec<String> {
    std::iter::once(crate::tools::THE_TIME.to_owned())
        .chain(skills)
        .collect()
}

/// What [`crate::tools::THE_TIME`] is told on this route (#1712): each
/// request is told the time here as it is asked
/// ([`crate::local_time::told_asked_here`]), so the function is only for
/// the time in another place.
pub(crate) const TIME_ELSEWHERE: &str = "Call this only for the time somewhere else, such as \"what time is it in London\": give the place as its time zone. The time here is in what you were told, read as you were asked: answer the time here, the date and how long until something from that, never with this. Then say it as it gives it \"said aloud\", with its hour and the place it names, and never say a time unless you were asked for it.";

/// The lamp's functions with [`crate::tools::THE_TIME`] only for another
/// place's time: told [`TIME_ELSEWHERE`], its place needed, with `places`
/// (`PAI_TIME_PLACES`), and not given without, when it could say only the
/// time here that every request is told.
pub(crate) fn time_elsewhere(
    mut tools: Vec<pai_gemini::Tool>,
    places: bool,
) -> Vec<pai_gemini::Tool> {
    tools.retain_mut(|tool| {
        if tool.name != crate::tools::THE_TIME {
            return true;
        }
        tool.description = TIME_ELSEWHERE.into();
        tool.parameters = Some(serde_json::json!({
            "type": "object",
            "properties": {
                "place": {
                    "type": "string",
                    "description": "The time zone of the place asked about, as its IANA name: Europe/London, America/New_York, Asia/Tokyo."
                }
            },
            "required": ["place"]
        }));
        places
    });
    tools
}

/// Why a line of a word or two is held ([`lone_words`]).
pub(crate) const LONE_WORDS: &str = "a word or two in a conversation, no question and no short word said to the lamp, and nothing shows it was said to the lamp: no name, nobody turned to it";

/// Whether a line let out only as the conversation going on is one or two
/// words, no question, and no short word said to the lamp
/// (`not_speech::short_word`: "louder", "thanks", "stop"): the room's,
/// not a request. On lamp-4ace on 19 Oct "What's the price of gold?" was
/// heard as "Surprise" and answered "Oh! I do like a surprise." (#1712). "And
/// Paris?" is a question, and goes on.
fn lone_words(heard: &str) -> bool {
    let words = heard
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|word| !word.is_empty())
        .count();
    (1..=2).contains(&words) && !heard.contains('?') && !crate::not_speech::short_word(heard)
}

/// Whether a line let out only as the conversation going on is held as
/// [`LONE_WORDS`]: one or two words ([`lone_words`]), not a stop over the
/// lamp's answer, and not with `PAI_SHORT_REPLIES_CARRY` (#8772, the
/// product owner's rule of 26 Nov 2026: in the conversation's 20 s every
/// line carries). On lamp-74ff that day, in a doubling game, the lamp's
/// "Twenty-four. Your turn." asked nothing by its `?`, so the owner's "Sixty
/// four." was held as stray words.
fn lone_words_held(short_replies_carry: bool, alone: bool, heard: &str, stop: bool) -> bool {
    !short_replies_carry && alone && lone_words(heard) && !stop
}

/// Why a line is let out with `PAI_SIMPLE_CALL`: it called the lamp.
pub(crate) const SIMPLE_CALLED: &str =
    "a detector wake, direct greeting, tap or computer turn called the lamp";

/// Why a line is let out with `PAI_SIMPLE_CALL`: begun within 20 s of the
/// end of the lamp's last words.
pub(crate) const SIMPLE_GOING_ON: &str =
    "begun within 20 s of the end of the lamp's last words (PAI_SIMPLE_CALL)";

/// Why a line is let out with `PAI_SIMPLE_CALL`: begun within 15 s of a
/// call, before the lamp said anything back ([`CALL_CARRIES_FOR`]).
pub(crate) const SIMPLE_AFTER_THE_CALL: &str =
    "begun within 15 s of \"Hey Lamp\" (PAI_SIMPLE_CALL)";

/// The forget is drained and applied inline on
/// the reactor, the thread and notes with the summary on, the waiting write
/// alone with it off (Jarvis's finding on #6397 at `00a3aebe7e`).
fn forget_inline(forgot: &mut crate::bus_out::ForgotIn, now_us: u64, summary: bool) -> usize {
    if summary {
        crate::conversation_summary::memory_forgot(forgot, now_us)
    } else {
        crate::conversation_summary::memory_forgot_waiting(forgot, now_us)
    }
}

async fn forgot_task(mut forgot: crate::bus_out::ForgotIn, summaries: bool) {
    let mut every = tokio::time::interval(Duration::from_millis(500));
    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        every.tick().await;
        forget_inline(&mut forgot, monotonic_us(), summaries);
    }
}

#[cfg(test)]
mod forget_fanout_tests {
    use super::*;

    #[tokio::test(flavor = "current_thread")]
    async fn forget_batches_keep_the_eight_message_bound_and_subscriber() {
        let dir = crate::process::SessionDirectory::create().unwrap();
        let bus = pai_bus::Bus::new(&dir.path).unwrap();
        let forgot = crate::bus_out::ForgotIn::on(&bus).unwrap();
        let mut memory = bus
            .publisher_declared(
                pai_msgs::MemoryForgot::TOPIC,
                &pai_msgs::MemoryForgot::declaration(),
                "memory",
            )
            .unwrap();
        crate::services::pending_for_test(Some(crate::services::Pending::new(
            "synthetic",
            1,
            Instant::now(),
            "Synthetic draft",
            "person_test",
        )));
        for seq in 1..=8 {
            memory
                .publish_json(seq, &serde_json::json!({"person": 42}))
                .unwrap();
        }
        memory
            .publish_json(9, &serde_json::json!({"person": null}))
            .unwrap();
        let mut forgot = forgot;
        assert_eq!(forget_inline(&mut forgot, 1_000_000, false), 0);
        assert!(
            crate::services::pending_for_test_is_some(),
            "the ninth message belongs to the next batch"
        );
        assert_eq!(forget_inline(&mut forgot, 1_500_000, false), 1);
        assert!(!crate::services::pending_for_test_is_some());
    }

    #[tokio::test(flavor = "current_thread")]
    async fn pending_writes_retire_with_all_optional_consumers_off() {
        let person = pai_msgs::known::person_id("Synthetic pending owner");
        for (payload, retires) in [
            (serde_json::json!({"person": person}), true),
            (serde_json::json!({"person": "everyone"}), true),
            (serde_json::json!({"person": null}), true),
            (serde_json::json!({"person": "r-example"}), false),
            (serde_json::json!({"person": 42}), false),
        ] {
            let dir = crate::process::SessionDirectory::create().unwrap();
            let bus = pai_bus::Bus::new(&dir.path).unwrap();
            let mut forgot = crate::bus_out::ForgotIn::on(&bus).unwrap();
            let mut memory = bus
                .publisher_declared(
                    pai_msgs::MemoryForgot::TOPIC,
                    &pai_msgs::MemoryForgot::declaration(),
                    "memory",
                )
                .unwrap();
            crate::services::pending_for_test(Some(crate::services::Pending::new(
                "synthetic",
                1,
                Instant::now(),
                "Synthetic draft",
                &person,
            )));
            memory.publish_json(1, &payload).unwrap();
            forget_inline(&mut forgot, 1_000_000, false);
            assert_eq!(
                !crate::services::pending_for_test_is_some(),
                retires,
                "{payload}"
            );
            crate::services::pending_for_test(None);
        }
    }

    /// The product's off path (no owner voice, the summary on): the task
    /// clears the thread inline on the reactor, as pai-voice does, and keeps
    /// reading. The waiting write is this thread's own (TLS), so it retires
    /// only if the forget ran here and not on a blocking worker.
    #[tokio::test(flavor = "current_thread")]
    async fn no_owner_forgets_inline_on_the_reactor_and_keeps_reading() {
        let _one = crate::provider_worker::tests::one_thread();
        let dir = crate::process::SessionDirectory::create().unwrap();
        let bus = pai_bus::Bus::new(&dir.path).unwrap();
        let forgot = crate::bus_out::ForgotIn::on(&bus).unwrap();
        let mut memory = bus
            .publisher_declared(
                pai_msgs::MemoryForgot::TOPIC,
                &pai_msgs::MemoryForgot::declaration(),
                "memory",
            )
            .unwrap();
        let person = pai_msgs::known::person_id("Synthetic inline owner");
        crate::remember::role::hold(&person, Some("Synthetic role".into()));
        crate::services::pending_for_test(Some(crate::services::Pending::new(
            "synthetic",
            1,
            Instant::now(),
            "Synthetic draft",
            &person,
        )));
        memory
            .publish_json(
                1,
                &pai_msgs::MemoryForgot {
                    person: Some(person.clone()),
                },
            )
            .unwrap();
        let task = tokio::spawn(forgot_task(forgot, true));
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(
            !crate::services::pending_for_test_is_some(),
            "the thread's forget ran inline on this thread"
        );
        assert_eq!(crate::remember::role::cached(&person), None);
        assert!(!task.is_finished(), "no cleanup stop on the off path");
        task.abort();
        crate::services::pending_for_test(None);
    }
}

/// Who work can go to, read from the tasks part as the Live route reads
/// them (`provider_worker`, `agent_tasks::start`; #1722). Without it, on
/// lamp-4ace on 20 Oct with two targets (claude and codex) and
/// `PAI_TASKS_WHO=on`, this route never read them: `start_agent_task` had
/// no `who`, "Ask codex to write a haiku about coffee." went to the target
/// the voice was given, as Claude Code, and the journal had no "work can go
/// to" line.
fn start_tasks(tools: &crate::tools::Settings) {
    if let Some(place) = &tools.tasks {
        crate::agent_tasks::start(place);
    }
}

/// The two boots a second worker runs under, named so neither can stand in
/// for the other: the coordinator's, whose authority snapshots its gate
/// takes (`run`, `Gate::new`), and its own, a fresh one per spawn
/// (`process.rs`, `spawn_with_tick`), which stamps its requested-audio
/// offers and keys its memory scope, so the coordinator, which knows the
/// worker by that boot (`rig.provider.boot`), takes them. With the
/// coordinator's on both, every offer on the second route was refused as
/// "from another worker boot" (lamp-4ace, 24 Oct, #2793); with the worker's
/// on both, the gate would refuse the coordinator's authority (reviewer-two's
/// P1 on #3319).
#[derive(Clone, Copy, Debug)]
pub struct WorkerBoots {
    pub coordinator: BootId,
    pub own: BootId,
}

pub fn serve(
    channels: WorkerChannels,
    boots: WorkerBoots,
    provider_config: &Path,
    second_config: &Path,
    files: crate::provider_worker::Files,
    route: RouteFlags,
) -> io::Result<()> {
    let provider = crate::config::ProviderConfig::load(provider_config)?;
    let character = provider.instruction(false)?;
    // The unit's Gemini endpoint and voice over the file's (#1712).
    let config = crate::second_config::load_from_path(second_config)?
        .with_environment(|name| pai_env::var_os(name))?;
    // The person's own keys over the relay, with PAI_OWN_KEYS=on (#2094).
    let own_keys_on =
        pai_env::var_os(crate::second_config::OWN_KEYS_ENV).is_some_and(|value| value == "on");
    let (config, lines) = config.with_own_keys(
        own_keys_on,
        pai_env::var_os(crate::second_config::CREDENTIALS_ENV).as_deref(),
    );
    for line in lines {
        eprintln!("pai-voice second: {line}");
    }
    // A skill made by the lamp's own model asks this worker's chat.
    if files.tools.make_skill {
        crate::make_skill_local::set_config(config.clone());
        // And, with `PAI_MAKE_SKILL_AGENT`, a make it didn't make goes to
        // the lamp's agent through this worker's tasks part.
        if let Some(place) = &files.tools.tasks {
            crate::make_skill_agent::set_tasks_dir(place.directory.clone());
        }
        // With `PAI_MAKE_QUEUE` (#7679): makes left waiting when the voice
        // last stopped told as not made, and the queue's own thread.
        crate::make_queue::told_after_restart(say_made_line, say_service_answers);
        crate::make_queue::start(run_queued, say_made_line);
        // A long make cut by this restart is told as not finished (#6811).
        if crate::long_make::on()
            && let Some(keeping) = crate::made_skill::Keeping::from_environment()
        {
            crate::long_make::after_start(&keeping.directory, crate::app_make::now_unix_ms());
        }
    }
    if own_key_report(own_keys_on, config.hosted.own_deepseek.is_some()).is_some() {
        report_own_key(
            files.bus_root.as_deref(),
            config.hosted.own_deepseek.is_some(),
            &OWN_KEY_REFUSED,
            &super::net::OWN_VOICE_REFUSED,
        );
    } else if let Some(stopping) = own_key_stopping_at_start(own_keys_on) {
        say_own_key_once(files.bus_root.as_deref(), &stopping);
    }
    // As the lamp's only voice, its link follows whether the services'
    // hosts answer (#1844, `link.rs`): the hosts checked.
    let probe_targets = route.only_voice.then(|| probe_targets(&config));
    let keep_listener = keeps_a_listener(&config);
    if config.gemini.base_url != crate::second_config::GEMINI_BASE_URL {
        eprintln!(
            "pai-voice second: Gemini at {}, voice {}",
            config.gemini.base_url, config.gemini.speech_model
        );
    }
    if !config.stt_key_terms.is_empty() {
        eprintln!(
            "pai-voice second: speech to text expects {} words beside the name",
            config.stt_key_terms.len()
        );
    }
    // The names the lamp knows, listened for beside the unit's words, with
    // `PAI_SECOND_KNOWN_NAMES=on` (#753): read beside the turns.
    crate::second_provider::net::key_terms::start_from_environment(&files.tools);
    // The owner's place's names too, with PAI_OWNER_PLACE=on (#4333).
    crate::owner_place::start_terms();
    // Each chat answer's tokens and each declined turn counted for the day,
    // with PAI_VOICE_DAY_TALLY=on (`day_tally`, #7347): numbers only.
    crate::day_tally::start_from_environment();
    let checked = checks_sounds(&files);
    let tools = files.tools;
    start_tasks(&tools);
    // As the Live route says them, when this route is the only voice.
    let reminders = route.only_voice && tools.schedule_speak;
    if reminders {
        eprintln!("pai-voice second: due reminders are said on this route, the lamp's only voice");
    }
    if let Some(socket) = &tools.memory {
        // Each turn the memory keeps, sent to the account's history with
        // PAI_HISTORY_SEND=on (#7771), with the relay's key, the lamp's own.
        // What the memory kept of a forget this voice never queued (a
        // restart or a crash between them) is read again, with
        // PAI_HISTORY_FORGET=on (#7771, the first builder's condition on
        // #8086); off the voice's way, on the forget worker. Handed before
        // the save starts, so the save holds until it is read.
        crate::history_forget::recover_at_start(socket);
        // Nothing reaches the account while the privacy switch is closed
        // (the first builder's privacy read on #8125); read only with one
        // of the history switches on.
        if (crate::history_forget::on() || crate::history_send::on())
            && let Some(root) = files.bus_root.as_deref()
        {
            crate::history_privacy::start(root);
        }
        // As the Live route starts it: each known person's memory apart.
        crate::remember::start(
            socket.clone(),
            tools.who.as_deref().map(crate::known_faces::known_of),
        );
        // The rules' typed fact for the policy, as the Live route says it
        // (`provider_worker`): without it `memory/rules` was never said on
        // this route, so pai-policy's `--rules` had nothing to obey and a
        // kept "no hello" held nothing (#5409, lamp-52e6, 5 Nov).
        if let Some(root) = files.bus_root.as_deref().filter(|_| crate::rules::on()) {
            crate::rules::bus_on(root, socket);
        }
    }
    // The voice unit's credentials (`LoadCredential=`), passed to this
    // worker alone (`process.rs`).
    let credentials = pai_env::var_os(crate::second_config::CREDENTIALS_ENV);
    let declared = tools.clone();
    let declare: crate::second_provider::net::Declare = Arc::new(move || chat_tools(&declared));
    // Seen activity's offer is never made during setup's walk (#6543).
    let declare = without_desk_offer_in_walk(declare);
    // Texts from the Autonomous app (#1673): a client of their own, on the
    // same model, beside the spoken turns.
    let texts = match (&files.bus_root, files.messages) {
        (Some(root), true) => Some((
            crate::second_provider::net::Chat::new(&config, declare.clone())
                .map_err(io::Error::other)?,
            root.clone(),
        )),
        _ => None,
    };
    // A running app's trigger, said word for word, starts it
    // (`PAI_APP_TRIGGERS`, #7415).
    let app_taker = crate::app_triggers::on()
        .then(|| {
            files
                .bus_root
                .as_deref()
                .and_then(crate::app_triggers::AppTaker::start)
        })
        .flatten();
    let net = services(config, &provider, route, credentials.as_deref())?
        .asking_the_mind_on(files.bus_root.as_deref())?;
    let thread = files.thread;
    // Each turn is one person's, as a Live session is (#764): whose it is,
    // counted from the eyes' known answer as the Live worker counts it, opens
    // the thread for them and asks for their kept things. A Days note is
    // frozen for a session; here a session is the run of turns for one
    // person, so it is asked again when the person changes, or after ten
    // quiet minutes (#1693 (1)).
    let socket = tools.memory.clone();
    let who = tools
        .who
        .as_deref()
        .map(crate::known_faces::known_of)
        .filter(|_| socket.is_some());
    let scope_file = who.clone();
    // With the short face hold, a known face lost for a few seconds with no
    // face in view keeps its memory scope (#2176 row 5b).
    // The eyes' faces in view, read beside the known answer for that hold;
    // without them nothing can be held, so the hold is off.
    // With `PAI_FACE_STICKY` too: a name the eyes hold is read for memory
    // only with a face in view, so the faces are needed for it.
    let sticky = crate::known_faces::sticky_on();
    let faces_bus = (crate::memory_scope::gap_from_environment().is_some() || sticky)
        .then_some(())
        .and(files.bus_root.clone())
        .and_then(|root| pai_bus::Bus::new(root).ok())
        .map(Arc::new);
    let face_gap = faces_bus
        .as_ref()
        .and(crate::memory_scope::gap_from_environment());
    match (face_gap, &faces_bus) {
        (Some(gap), Some(_)) if gap == crate::memory_scope::Gap::no_face() => eprintln!(
            "pai-voice second: a known face lost with no face in view keeps the conversation's person, told from the conversation only, for up to 30 s with no face and 2 min with nothing said (PAI_FACE_NO_FACE_HOLD)"
        ),
        (None, None) if crate::memory_scope::gap_from_environment().is_some() => eprintln!(
            "pai-voice second: PAI_FACE_NO_FACE_HOLD is on but there is no bus to read the eyes' faces from, so no face is held"
        ),
        _ => {}
    }
    if sticky {
        eprintln!(
            "pai-voice second: a name the eyes hold, not match, is read and kept as theirs with a face in view, with no forget, correction, rule or yes (PAI_FACE_STICKY)"
        );
    }
    let face_cache = Arc::new(crate::memory_scope::FaceCache::holding(face_gap));
    // Cold from the voice's start (#2807): a room's line looks later for
    // its keeper until a face is named or `COLD_FOR` passes.
    face_cache.went_cold(Instant::now());
    let days = crate::remember::days_from_environment();
    // What the texts' task is built from (`texts_task`).
    let texts_from = (character, tools.clone());
    let owner_faces = tools.who.clone();
    let owner_file = tools.onboarding.clone();
    // The connected services are the owner's only, and read in full only
    // with them alone in view (`crate::services`): the owner and the faces
    // counted, whatever the by-default name's switch.
    // The worker is told the services by their folder (`--services-dir`),
    // never by `PAI_SERVICES`, which isn't in its environment.
    let services_on = tools.services.is_some();
    let services_folder = tools.services.clone();
    if services_on {
        if let Some(bus) = files
            .bus_root
            .as_deref()
            .and_then(|root| pai_bus::Bus::new(root).ok())
        {
            crate::known_faces::keep_faces_counted(bus);
        }
        crate::known_faces::keep_owner_fresh(owner_file.clone(), owner_faces.clone());
    }
    // Whose an installed app's tools and context line are (`app_tools`,
    // `app_context`): the owner kept fresh as above (once a process).
    if files.bus_root.is_some() && socket.is_some() {
        crate::known_faces::keep_owner_fresh(owner_file.clone(), owner_faces.clone());
    }
    // An installed app's live context line (`apps/context`, #7415): set or
    // cleared in this process's RAM as pai-control tells it; nothing reads
    // the bus unless `PAI_APP_MEMORY` is on.
    if let Some(root) = files.bus_root.as_deref() {
        crate::app_context::start_telling(root);
        // Brain v3: the person's turn and line, said by the voice
        // (`hearing.rs`); pai-world reads them.
        crate::hearing::start(root);
    }
    // A photo from the owner's app (`PAI_ATTACHMENTS`, #7659): listened
    // for on the bus, and given to the owner's next line; the owner kept
    // fresh, off any reply's path, to know whose line it is.
    if crate::attachments::on()
        && let Some(root) = files.bus_root.as_deref()
    {
        crate::attachments::start(root);
        crate::known_faces::keep_owner_fresh(owner_file.clone(), owner_faces.clone());
    }
    // The lamp's own lines in the owner's scope (`PAI_LAMP_LINES_OWNER`,
    // #9373): the owner kept fresh, off any reply's path, to know whose
    // they are.
    if crate::lamp_lines_owner::on() {
        crate::known_faces::keep_owner_fresh(owner_file.clone(), owner_faces.clone());
    }
    let another_voice = Arc::new(std::sync::atomic::AtomicBool::new(false));
    // Whether anything tracks it: set where the one-face rule takes the flag.
    let another_voice_tracked = Arc::new(std::sync::atomic::AtomicBool::new(false));
    // Whether the model is offered `stop_agent_task` (`PAI_TASKS_STOP` or
    // `PAI_TASKS_NOW`, #8995): a spoken stop naming the agent's work is its
    // only then (#8996).
    let task_stops = tools.tasks.as_ref().is_some_and(|place| place.stops());
    let declines = tools.decline;
    let remember_speaker = tools.remember_speaker;
    let app_start = app_taker.map(|taker| crate::app_triggers::AppStart(taker));
    // The relay's routes, asked on the runtime below (#2882).
    let routes_task = net.routes_task();
    // Forgets reach the account's history (`PAI_HISTORY_FORGET`, #7771).
    let history_forget_task = net.history_forget_task();
    let mut engine = Engine::new(Arc::new(net))
        .with_memory_scope(boots.own, face_cache.clone())
        .checking_sounds(checked)
        .saying_reminders(reminders)
        .ending_spoken_stops(files.spoken_stop_ends)
        .offering_task_stops(task_stops)
        .holding_hand_on(files.said_as_heard)
        .waiting_with_a_sound(route.wait_cue)
        .saying_when_down(route.down_line)
        // Words cut short in talk between people are never answered in a held
        // line's place (#3945).
        .letting_go_cut_words_said_to_a_person(true);
    // Every line's words by its own number, for `hearing/line`.
    if files.bus_root.is_some() {
        engine = engine
            .telling_every_line(Arc::new(crate::hearing::words))
            .telling_each_start(Arc::new(crate::hearing::begun));
    }
    // The owner's app-paired computers' daily notes counts (C157,
    // `PAI_SERVICE_RECORDS_SDK=on`): a thread of its own; off, nothing.
    crate::service_records::sdk_counts::start();
    // A lamp the backend places in mainland China waits longer for a first
    // round (#6414); read once at the worker's start.
    let in_china =
        crate::second_provider::in_china(crate::second_provider::region_from_file().as_deref());
    // Seeing someone speak (`PAI_SECOND_SPEAKING_FACE=on`, the first
    // builder on #1722, 00:08): the eyes' faces, read every 100 ms on their
    // own thread, say whose a line is when another face spoke it. Only with
    // the memory's known answer, the bus and the scoped context, which tells
    // and files each turn for its lease (Second on #2008); the reader stops
    // when this worker returns. Its faces are kept for a held forget's
    // sight below, so one thread reads the topic.
    let (engine_seeing, speaking_eyes, _speaking_reader) = see_who_speaks(
        engine,
        scope_file.as_ref(),
        files.bus_root.as_deref(),
        crate::speaking_faces::from_environment(),
    );
    engine = engine_seeing;
    // One session person per conversation (`PAI_SESSION_PERSON`): beside
    // the eyes seeing who speaks, which it needs.
    engine = engine.keeping_session_person(
        pai_env::var(SESSION_PERSON_ENVIRONMENT).is_ok_and(|value| value == "on"),
    );
    // A services write is the owner's only with their face seen saying its
    // line (`crate::services`): that reading is kept for it.
    engine = engine.keeping_sight_for_services(services_on);
    {
        // A known person's line no face was seen speaking, in their
        // conversation going on with no other face in view, is told from
        // that conversation, never memory's (#4339).
        engine = engine.carrying_conversations(true);
        // A carried line's keep is held for the carried person's yes, their
        // face seen saying it (approved 30 Oct, the first builder's call on
        // #4508): never a read, forget or yes of its own.
        engine = engine.saving_carried(true);
        // A line carried in full is read and kept as its person's, as a lone
        // known face's line is, forgets refused (the memory owner's decision
        // of 9 Nov): its keep written at once, not held for a yes.
        engine = engine.reading_carried(true);
    }
    // Where the eyes read speaking (`PAI_EYES_SPEAKING=on`, #2377): a held
    // forget's yes counts only from the held person's face seen saying it.
    // The faces seeing who speaks reads, when it is on, or else its own
    // reader, which reads the eyes' faces every 100 ms while this worker
    // runs; the judging happens only at a held forget's yes. Without the
    // memory's known answer and the bus, a held forget runs on a yes as before,
    // and the journal says so once.
    let mut enrollment_eyes = speaking_eyes.clone();
    let _forget_sight_reader = match (&scope_file, files.bus_root.as_deref()) {
        (Some(known), Some(root)) if crate::speaking_faces::eyes_from_environment() => {
            let (eyes, reader) = match speaking_eyes {
                Some(eyes) => (Some(eyes), None),
                None => {
                    let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
                    let reader = crate::speaking_faces::read_from(eyes.clone(), root);
                    (reader.is_some().then_some(eyes), reader)
                }
            };
            match eyes {
                Some(eyes) => {
                    enrollment_eyes = Some(eyes.clone());
                    eprintln!(
                        "pai-voice second: a held keep's yes counts only from their face seen saying it; a held forget's yes is the line's person's (PAI_EYES_SPEAKING)"
                    );
                    engine = engine.confirming_forgets_by_sight(eyes, known.clone());
                }
                None => eprintln!(
                    "pai-voice second: held forgets: the speaking check is off (the bus can't be opened); a plain yes runs as before"
                ),
            }
            reader
        }
        (known, root) => {
            if crate::speaking_faces::eyes_from_environment() {
                eprintln!(
                    "pai-voice second: held forgets: the speaking check is off ({}); a plain yes runs as before",
                    match (known.is_some(), root.is_some()) {
                        (false, false) => "no bus, no known faces file",
                        (false, true) => "no known faces file",
                        _ => "no bus",
                    }
                );
            }
            None
        }
    };
    // Enrollment does not need a previously known face, but does need the
    // speaking topic. Reuse its reader when one is already running.
    let _enrollment_reader = if remember_speaker
        && crate::speaking_faces::eyes_from_environment()
        && enrollment_eyes.is_none()
    {
        files.bus_root.as_deref().and_then(|root| {
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let reader = crate::speaking_faces::read_from(eyes.clone(), root)?;
            enrollment_eyes = Some(eyes);
            Some(reader)
        })
    } else {
        None
    };
    // A wordless cut-in no face was seen speaking is not asked who spoke
    // (`PAI_SAID_TO_ME=on`, #7442): the faces read above, or a
    // reader of its own.
    let said_to_me_on = crate::said_to_me::on();
    let mut wordless_eyes = enrollment_eyes.clone().filter(|_| said_to_me_on);
    let _wordless_reader = if said_to_me_on && wordless_eyes.is_none() {
        files.bus_root.as_deref().and_then(|root| {
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let reader = crate::speaking_faces::read_from(eyes.clone(), root)?;
            wordless_eyes = Some(eyes);
            Some(reader)
        })
    } else {
        None
    };
    // A name confirmed this session reused for the same near face's save
    // (`PAI_FACE_QUESTION_NOT_ASK`, lamp-74ff 19 Nov): the faces read
    // above, or a reader of its own.
    let _track_reader = if crate::known_faces::face_question_not_ask_on() {
        let mut reader = None;
        let eyes = enrollment_eyes
            .clone()
            .or_else(|| wordless_eyes.clone())
            .or_else(|| {
                files.bus_root.as_deref().and_then(|root| {
                    let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
                    reader = Some(crate::speaking_faces::read_from(eyes.clone(), root)?);
                    Some(eyes)
                })
            });
        if eyes.is_none() {
            eprintln!(
                "pai-voice second: a confirmed name is not reused for a face save: no faces to read (PAI_FACE_QUESTION_NOT_ASK)"
            );
        }
        crate::known_faces::sees_tracks_with(eyes);
        reader
    } else {
        None
    };
    engine = engine.remembering_speaker(remember_speaker, enrollment_eyes);
    // The answer's first piece goes after a few words, not the whole first
    // clause or sentence: Gemini's speech is asked a piece at a time, and the
    // configured voice waited for a 9-word clause on lamp-4ace (#1712).
    engine = engine.cutting_first_words(crate::second_provider::first_words_for(
        route.gemini_speech(),
    ));
    // The next line's speech to text kept connected (#1712), and the first
    // line's opened before it (#2135); not with Parakeet ([`keeps_a_listener`]).
    engine = engine.keeping_a_listener_ready(keep_listener);
    // A line whose words end before a name waits for it (#2135).
    eprintln!(
        "pai-voice second: a line whose words end before a name is answered no sooner than 2.5 s after its end"
    );
    engine = engine.waiting_for_a_name(true);
    // A line that is only the lamp's name waits for the line after it, which
    // is then said by it.
    if pai_env::var(crate::second_provider::NAME_CARRIES_ENVIRONMENT)
        .ok()
        .as_deref()
        == Some("on")
    {
        eprintln!(
            "pai-voice second: a line that is only the lamp's name, or short and begun with it, is answered no sooner than 2.5 s after its end, and a line begun before then is said by it when one person said both (PAI_SECOND_NAME_CARRIES)"
        );
        engine = engine.carrying_the_name(true);
        // A short line's heard words journaled, on test lamps only (#9784).
        if pai_env::var(crate::second_provider::SHORT_LINE_TEXT_ENVIRONMENT)
            .ok()
            .as_deref()
            == Some("on")
        {
            eprintln!(
                "pai-voice second: a short line that is answered has its heard words journaled, 80 characters at most (PAI_SHORT_LINE_TEXT, test lamps only)"
            );
            engine = engine.journaling_short_lines(true);
        }
        // Under the simple call, the name alone is held back by day too: the
        // lamp only looks, and a line within the stir's hold is said by it
        // (#9784); and a called name's line takes the line after it that
        // nothing tells apart (#10108). Always on, and only together
        // (#10173): the look alone held the questions begun in its wait
        // (Alex, 10 Dec, 26/40 to 5/40).
        if crate::second_provider::simple_call_on() {
            engine = engine
                .looking_at_its_name(true)
                .joining_a_called_names_line(true);
        }
    }
    // A line the coordinator ended as only the lamp's name is a call only
    // while its heard words are none or only the name (#8073).
    engine = engine.judging_call_words(true);
    // The lamp's own words heard back are held as its echo, or taken out
    // of a mixed line's start or end (#2997).
    if pai_env::var(crate::second_provider::OWN_ECHO_ENVIRONMENT)
        .ok()
        .as_deref()
        == Some("on")
    {
        eprintln!(
            "pai-voice second: a line begun over the lamp's answer or within 1.5 s after it, nothing but its own words in their order, is held as its echo; its own words at a line's start or end are taken out (PAI_SECOND_OWN_ECHO)"
        );
        engine = engine.holding_own_echo(true);
    }
    // `PAI_CARE_LINE` (#7689): words of self-harm answered with care, and
    // the fixed care line for the lamp's region and language after it.
    if crate::care_line::on_from_environment() {
        let language =
            crate::language::from_environment().map_or("en", crate::language::Language::code);
        // Where the lamp is is read again at each line: setup's time zone
        // may be set after the worker starts.
        let care =
            crate::care_line::Care::reading(crate::care_line::CareLines::installed(), language);
        eprintln!(
            "pai-voice second: words of self-harm are answered with care and the care line for region {} in {language} (PAI_CARE_LINE)",
            care.region().as_deref().unwrap_or("not known")
        );
        engine = engine.caring(Some(std::sync::Arc::new(care)));
    }
    // Whether a line's words so far end unfinished, told to the
    // coordinator, which holds its end a little longer then (#3026).
    if crate::unfinished_words::on() {
        eprintln!(
            "pai-voice second: a line whose words so far end unfinished is told, and its end waits up to {} ms more ({})",
            u64::from(crate::unfinished_words::WAIT_BLOCKS) * 10,
            crate::unfinished_words::ENVIRONMENT
        );
        engine = engine.telling_unfinished_words(true);
    }
    // A running app's trigger, said word for word, starts it in code.
    if let Some(start) = app_start {
        engine = engine.starting_apps_by_words(start);
    }
    // The makes under way told to the coordinator as they change, so a
    // make whose turn a stall cut keeps the lamp thinking (#7418).
    engine = engine.telling_makes_under_way(crate::make_skill_agent::one_path_on());
    // An agent make past a minute runs on, and its person is told when
    // it's ready (`PAI_MAKE_MAY_RUN_ON=on`, #6811).
    let run_on = crate::long_make::on();
    if run_on {
        eprintln!(
            "pai-voice second: an agent make with no answer a minute after its waiting line runs on up to 10 minutes; its person is told when it's ready, the skill off until then (PAI_MAKE_MAY_RUN_ON)"
        );
    }
    // A cut-in that ended the lamp's answer with no words is asked "Did
    // someone say something?" (`PAI_CUT_IN_WORDLESS_ASKS=on`).
    let wordless_asks = crate::cut_in_wordless::on();
    if wordless_asks {
        eprintln!(
            "pai-voice second: a cut-in that ended the lamp's answer with no words, in a quiet room, is answered with one short question, the model not asked (PAI_CUT_IN_WORDLESS_ASKS)"
        );
    }
    engine = engine.asking_after_wordless_cut_ins(wordless_asks);
    engine = engine.in_china(in_china);
    if route.wait_cue {
        eprintln!(
            "pai-voice second: a spoken turn's first round may begin as late as {} ms after the wait's sound",
            crate::second_provider::BEGIN_WITHIN_AFTER_CUE.as_millis()
        );
    }
    // As the lamp's only voice this route keeps the room itself (#1712).
    if route.only_voice {
        engine = engine.keeping_room(keeping_room(
            files.attention && files.spoken_to,
            files.cut_ins_not_talk,
            files.room_file.as_deref(),
            files.bus_root.as_deref(),
            Some((another_voice_tracked.clone(), another_voice.clone())),
        ));
    }
    if files.attention {
        let heeding = Arc::new(Mutex::new(Heeding::new(
            files.attention_busy,
            files.name_in_passing_ignored,
            files.bus_root.as_deref(),
            thread.clone(),
        )));
        if let Ok(mut heeding) = heeding.lock() {
            // Each switch that sets how a line is heeded, as the tests read
            // it from the product unit (#9963).
            heeding_by_switches(&mut heeding, &|name| pai_env::var(name).ok());
            heeding_by_flags(
                &mut heeding,
                HeedingFlags {
                    name_or_follow_up: files.name_or_follow_up,
                    spoken_stop_ends: files.spoken_stop_ends,
                    going_on_same_one: files.going_on_same_one,
                    turned_away: files.turned_away,
                    name_note: files
                        .name_note
                        .then_some((files.name_note_busy_face, files.name_note_heard_as)),
                },
            );
            heeding.telling_another_voice(another_voice.clone());
            // A tap on the head counts as a call, as on Live (#9641).
            if files.head_touch
                && let Some(root) = files.bus_root.as_deref()
            {
                heeding.hearing_taps(root);
            }
        }
        // The connected services ask whose voice a line is in
        // (`crate::services::VoiceAsk`): a read in full only in the
        // conversation's or the owner's enrolled one, and a send begun in
        // the echo tail of the lamp's words only in the asker's.
        {
            let heeding = heeding.clone();
            crate::services::judging_voices(Arc::new(move |ask| {
                let mut heeding = heeding.lock().ok()?;
                let voices = heeding.services_voices()?;
                match ask {
                    crate::services::VoiceAsk::Alike(a, b) => voices.alike(a, b),
                    crate::services::VoiceAsk::Conversation(request) => {
                        voices.likeness_so_far(request)
                    }
                    crate::services::VoiceAsk::Owner(request) => {
                        let print = voices.print_of(request)?;
                        let owner = crate::person::owner_ids();
                        owner
                            .iter()
                            .find_map(|owner| crate::owner_voice::likeness(owner, &print))
                    }
                }
            }));
        }
        // The same-voice check (#829): its child loads its model now. Only
        // as the lamp's only voice: a standby beside Live loads none.
        let printing = checking_the_voice_for(
            &heeding,
            files.same_voice.clone().filter(|_| route.only_voice),
            files.spoken_to || crate::follows_face::on(),
            (files.same_voice_for_services, services_on),
            |model| {
                crate::same_voice::Prints::beside_voice(model)
                    .map(|prints| Box::new(prints) as Box<dyn crate::same_voice::Printer>)
            },
        );
        // The join of cut words reads the voice too (`PAI_JOIN_SAME_VOICE`,
        // #8003): the services' prints, or, where none are made (the
        // private room, no services), prints for the join alone.
        let on = |name: &str| pai_env::var(name).is_ok_and(|value| value == "on");
        let join_by_voice = join_same_voice(
            on(crate::second_provider::JOIN_SAME_VOICE_ENVIRONMENT)
                && !crate::second_provider::simple_call_on(),
            on(crate::second_provider::JOIN_CUT_WORDS_ENVIRONMENT)
                || on(crate::second_provider::NAME_CARRIES_ENVIRONMENT),
            files.same_voice_for_services,
        );
        let printing = checking_the_voice_for_the_join(
            &heeding,
            printing,
            (
                join_by_voice,
                files.same_voice.clone().filter(|_| route.only_voice),
            ),
            |model| {
                crate::same_voice::Prints::beside_voice(model)
                    .map(|prints| Box::new(prints) as Box<dyn crate::same_voice::Printer>)
            },
        );
        if join_by_voice
            && printing == Printing::ForServices
            && let Ok(mut heeding) = heeding.lock()
        {
            heeding.joining_by_the_services_prints();
        }
        // The owner's print, kept for the services' send gate, goes on a
        // sign-out with the services' tokens (`account/state`).
        if printing == Printing::ForServices {
            crate::owner_voice::watch_sign_outs(files.bus_root.as_deref());
        }
        // The services' prints only while one is linked (the reader's P3
        // on #5293), known from `pai-services` itself.
        // The join and same-caller gate read every line, linked or not.
        let gate = heeding
            .lock()
            .is_ok_and(|heeding| heeding.gates_by_caller());
        if printing == Printing::ForServices
            && let Some(folder) = services_folder
            && let Ok(mut heeding) = heeding.lock()
        {
            services_prints_while(
                &mut heeding,
                crate::services::Linked::new(folder),
                prints_every_line(join_by_voice, gate),
            );
        }
        // Only prints for every rule are the voice heard; the services'
        // alone are heard by none of them.
        let hears = printing == Printing::ForEverything;
        let shows_another = hears;
        // Below NEAR_SCORE, a face or the name in the words (#8136):
        // the line's start, closeness and a conversation going on no longer
        // count alone.
        eprintln!(
            "pai-voice second: a hearing of the lamp's name only in the room's sound under {} counts only with a face turned to the lamp or its words calling it, busy room or not",
            crate::attention::NEAR_SCORE
        );
        // One simple rule (`PAI_SIMPLE_CALL=on`, the product owner on 27 Nov
        // 2026: "a simple 'hey lamp' + 20s renewing").
        if pai_env::var(crate::second_provider::SIMPLE_CALL_ENVIRONMENT)
            .is_ok_and(|value| value == "on")
        {
            eprintln!(
                "pai-voice second: a conversation opens only with \"Hey Lamp\" at a line's start, a tap or the lamp's own turn; a line begun within 20 s of the end of the lamp's last words is answered, every answer renewing it; no camera, voice print, room or words rule holds or lets out a line, and the model is offered no decline (PAI_SIMPLE_CALL)"
            );
            engine = engine.taking_simple_calls();
            if let Some(root) = files.bus_root.as_deref() {
                let settled = crate::settled::start(root)?;
                if let Ok(mut heeding) = heeding.lock() {
                    heeding.following_pai_call(settled.clone());
                }
                engine = engine.settling(settled);
            }
        }
        // The words beside the hearing at a line's start, as counts
        // (`PAI_NAME_WORDS_SHADOW=on`, only with `PAI_SIMPLE_CALL`, #9697).
        if crate::second_provider::name_words::on(
            pai_env::var(crate::second_provider::name_words::ENVIRONMENT)
                .ok()
                .as_deref(),
        ) {
            let near = heeding
                .lock()
                .is_ok_and(|mut heeding| heeding.shadowing_name_words());
            eprintln!(
                "pai-voice second: each line with a hearing of the name at its start is one journal line of counts: the hearing's band and score, what the words began with, and whether it was answered; no words are written and no verdict changes; only with PAI_SIMPLE_CALL; near hearings {} ({})",
                if near {
                    "are read (name/near)"
                } else {
                    "cannot be read, so only hearings at the bar are counted"
                },
                crate::second_provider::name_words::ENVIRONMENT
            );
        }
        // "One," at a line's start is the lamp's name, "Wang," and "Lung,"
        // with a second sign, and a retry of a held line is no reply to the
        // one it named (`PAI_ONE_AS_LAMP=on`, #4710).
        if pai_env::var(crate::attention::ONE_AS_LAMP_ENVIRONMENT).is_ok_and(|value| value == "on")
        {
            eprintln!(
                "pai-voice second: \"One,\" set off at a line's start is the lamp's name, \"Wang,\" and \"Lung,\" too with one person at the lamp in a conversation going on, and a line that mostly repeats one held as said to someone by name is judged on its own (PAI_ONE_AS_LAMP)"
            );
        }
        // At a desk, a face turned to the lamp is no sign, and a
        // conversation goes on only shortly after its words
        // (`PAI_NAME_OR_FOLLOW_UP=on`).
        if files.name_or_follow_up
            && let Ok(_guard) = heeding.lock()
        {
            eprintln!(
                "pai-voice second: in a busy room, a face turned to the lamp lets no line out alone, and a conversation goes on only {} s after the lamp's own words; held talk and two faces make the room busy (PAI_NAME_OR_FOLLOW_UP)",
                crate::name_or_follow_up::seconds(crate::name_or_follow_up::follow_up_for())
            );
            if let Ok(mut room) = crate::room_told::room().lock() {
                room.count_held_talk(true);
            }
        }
        if let Some(hook) = hearing_hook(
            &heeding,
            hears,
            files.spoken_stop_ends || declines,
            matches!(
                printing,
                Printing::ForServices | Printing::ForTheJoin | Printing::ForTheGate
            ),
        ) {
            engine = engine.hearing(hook);
        }
        // Whether pai-name heard the name as a line began: a leading word
        // heard as another is passed over in an app's trigger, and the mind
        // is told the line was called by name.
        {
            let heeding = heeding.clone();
            engine = engine.knowing_the_name_led(Arc::new(move |request| {
                heeding
                    .lock()
                    .is_ok_and(|heeding| heeding.name_led_for(request))
            }));
        }
        if files.name_note {}
        // A made skill's said start, in a line let out only as the
        // conversation going on, needs a face seen speaking it or one in
        // view (`PAI_MADE_SKILL_SAID`, #7448). The catalogs are read only
        // for such a line.
        if crate::made_skill::said_on() {
            eprintln!(
                "pai-voice second: a made skill's said start needs the lamp's name, a face seen speaking it, or a conversation going on with a face in view (PAI_MADE_SKILL_SAID, #7448)"
            );
        }
        // A camera close or a mute: no face id outlives it.
        let forgets = heeding.clone();
        engine = engine.forgetting_on_privacy(Box::new(move || {
            if let Ok(mut heeding) = forgets.lock() {
                heeding.privacy_changed();
            }
        }));
        // A line let out only as the conversation going on: the model, which
        // reads only words, is told it may be people's talk, with the tool
        // it leaves such talk alone with (#1712).
        if declines {
            let noting = heeding.clone();
            engine = engine.noting_the_conversation_alone(Arc::new(move |request| {
                noting.lock().ok()?.conversation_note_for(request)
            }));
        }
        // A line that may follow on from the lamp is not told so in a busy
        // room, as the rule judged it (#1712).
        {
            let heeding = heeding.clone();
            engine = engine.judging_busy(Arc::new(move |request| {
                heeding
                    .lock()
                    .is_ok_and(|heeding| heeding.judged_busy(request))
            }));
        }
        // A line is answered when it was said to the lamp: named, in a live
        // conversation, or facing it and seen speaking it, not a short
        // remark (`PAI_SAID_TO_ME=on`, `crate::said_to_me`).
        if crate::said_to_me::on() {
            eprintln!(
                "pai-voice second: a line is answered named, in a live conversation (0-2 words only seen spoken), or facing the lamp and seen speaking it with 3 words or more, a question or an ask; a wordless cut-in no face was seen speaking is not asked who spoke (PAI_SAID_TO_ME)"
            );
            if let Ok(mut heeding) = heeding.lock() {
                heeding.opening_the_eyes(files.bus_root.as_deref());
            }
            // In a conversation no camera sign holds a line alone
            // (`PAI_FOLLOW_UPS=on`, the product owner's rules, 25 Nov 2026).
            if crate::said_to_me::follow_ups_on() {
                eprintln!(
                    "pai-voice second: in a conversation a line is said to the lamp, looking or not, unless another voice than the conversation's said it: no camera sign holds it alone; in a busy room a conversation goes on 20 s (PAI_FOLLOW_UPS)"
                );
                if crate::said_to_me::follow_ups_after_the_answer_on() {
                    eprintln!(
                        "pai-voice second: a line begun over the lamp's answer is no follow-up: it has no voice print, and it is judged as before PAI_FOLLOW_UPS (PAI_FOLLOW_UPS_AFTER_THE_ANSWER)"
                    );
                }
            }
        }
        // Only a hearing of the name in the line's own sound names it for
        // the said-to-me rule (`PAI_SAID_TO_ME_NAME_IN_LINE=on`, #8384).
        if pai_env::var(crate::said_to_me::NAME_IN_LINE_ENVIRONMENT).is_ok_and(|v| v == "on") {
            eprintln!(
                "pai-voice second: a line is named for the said-to-me rule only by a hearing of the name in its own sound, or for a line going on from another, any (PAI_SAID_TO_ME_NAME_IN_LINE)"
            );
        }
        // What the caller said before their face was known follows them
        // (`PAI_MEMORY_FOLLOWS_FACE=on`, #2176): each line's voice and the
        // faces seen speaking it tell whether it was theirs.
        if crate::follows_face::on() && days {
            eprintln!(
                "pai-voice second: what the caller said before their face was known follows them once it is, by their voice or their face (PAI_MEMORY_FOLLOWS_FACE)"
            );
            if let Ok(mut heeding) = heeding.lock() {
                heeding.opening_the_eyes(files.bus_root.as_deref());
            }
            // A saving line's print come after its verdict is waited for
            // (`follows_face::PRINT_WAIT`), filled in by the writer.
            let filling = heeding.clone();
            crate::follows_face::filling_prints(move |request| {
                filling
                    .lock()
                    .is_ok_and(|mut heeding| heeding.prints_filled(request))
            });
        }
        // The same caller (#9697 goal 2): each line's speech from the
        // coordinator, and the lamp's own motion and sound from the bus, for
        // its counts line.
        let gates_by_caller = heeding
            .lock()
            .is_ok_and(|heeding| heeding.gates_by_caller());
        if gates_by_caller {
            eprintln!(
                "pai-voice second: a line let out only as begun within 20 s of the lamp's words is never held by caller cosine (reference {:.2} only); each such line gets a counts line of its likeness, speech, and the lamp's own words, motion and sound in the 15 s before it",
                crate::second_provider::same_caller::BAR
            );
            if let Some(root) = files.bus_root.as_deref()
                && let Ok(mut heeding) = heeding.lock()
            {
                heeding.read_own_acts(root);
            }
            let voiced = heeding.clone();
            engine = engine.telling_lines_voiced(Arc::new(move |request, line| {
                if let Ok(mut heeding) = voiced.lock() {
                    heeding.line_voiced(request, line);
                }
            }));
        }
        // A line that cuts the one before it short is asked with that one's
        // words when one person said both (`PAI_JOIN_CUT_WORDS`): by the
        // prints, when the same-voice check runs for a rule above, or by
        // one face seen speaking both, the same reader as above. With
        // `PAI_SIMPLE_CALL`, which reads no face or voice, by the private
        // room's stance alone ([`ONE_PERSON`], #10680), and only there.
        if pai_env::var(crate::second_provider::JOIN_CUT_WORDS_ENVIRONMENT)
            .is_ok_and(|value| value == "on")
        {
            let same: Option<SameSpeaker> = if crate::second_provider::simple_call_on() {
                let same = one_person_said_both();
                eprintln!(
                    "{}",
                    if same.is_some() {
                        "pai-voice second: a line let out that cuts the one before it short, that one unanswered and its turn having run no call, is asked with its words: in the private room whoever speaks is the person; a held line's words are never asked (PAI_JOIN_CUT_WORDS, PAI_SIMPLE_CALL)"
                    } else {
                        "pai-voice second: cut words are not joined: the one rule reads no face or voice, and the lamp is not a private room (PAI_JOIN_CUT_WORDS, PAI_SIMPLE_CALL, PAI_PRIVATE_ROOM)"
                    }
                );
                same
            } else {
                eprintln!(
                    "pai-voice second: a line that cuts the one before it short, that one unanswered, is asked with its words when the same voice or one face said both, or, let out, when nothing shows a second person (PAI_JOIN_CUT_WORDS)"
                );
                if let Ok(mut heeding) = heeding.lock() {
                    heeding.opening_the_eyes(files.bus_root.as_deref());
                }
                let same = heeding.clone();
                Some(Arc::new(move |cut, request| {
                    same.lock().map_or(
                        Joined::Not("the rule is not readable".to_owned()),
                        |mut heeding| heeding.same_speaker(cut, request),
                    )
                }))
            };
            if let Some(same) = same {
                engine = engine
                    .joining_cut_words(same)
                    // A joined line's answer was never played: not history.
                    .unsaying_joined(Arc::new(crate::thread::unsay));
            }
        }
        // The lamp's name carries to the line after it only when one person
        // said both, as the join tells it (`PAI_SECOND_NAME_CARRIES`): the
        // same reader of the eyes, the rooms kept for each line.
        if pai_env::var(crate::second_provider::NAME_CARRIES_ENVIRONMENT)
            .is_ok_and(|value| value == "on")
        {
            if let Ok(mut heeding) = heeding.lock() {
                heeding.opening_the_eyes(files.bus_root.as_deref());
            }
            let (same, kept) = (heeding.clone(), heeding.clone());
            engine = engine.telling_one_speaker(
                Arc::new(move |name, request| {
                    same.lock().map_or(
                        Joined::Not("the rule is not readable".to_owned()),
                        |mut heeding| heeding.one_speaker(name, request),
                    )
                }),
                Arc::new(move |request, said| {
                    if let Ok(mut heeding) = kept.lock() {
                        heeding.keep_unjudged(request, said);
                    }
                }),
            );
        }
        // A known person's keep on a line no face was seen speaking is theirs
        // (its reads the room's) when their known face was the one face in
        // view and the rule heard no other voice in the conversation
        // (the launch testers' item 1 on #3997). Only beside the scoping by sight and with the rule keeping
        // each line's room. It does not wait on the same-voice check: only
        // the keep goes to the person, its reads stay the room's, so a voice
        // off camera can at most add words to their memory (the first
        // builder's option 1 on #3997, 22:12).
        let records = heeding
            .lock()
            .is_ok_and(|heeding| heeding.records_another_person());
        match one_face_not_acted(records) {
            None => {
                eprintln!(
                    "pai-voice second: a known person's keep on a line no face was seen speaking is theirs, its reads the room's, when their known face was the one face in view and no other voice was heard in the conversation"
                );
                another_voice_tracked.store(true, std::sync::atomic::Ordering::Release);
                engine = engine.scoping_by_one_face(another_voice.clone());
                // Read as theirs too, forgets refused (#5522).
                engine = engine.reading_by_one_face(true);
            }
            Some(why) => {
                eprintln!("pai-voice second: a lone known face's keep is not theirs: {why}")
            }
        }
        {
            let heeding = heeding.clone();
            engine = engine.telling_what_it_did(Arc::new(move |did| {
                if let Ok(mut heeding) = heeding.lock() {
                    heeding.lamp_did(did);
                }
            }));
        }
        // Before the levels' sampling begins, which reads the eyes beside
        // them for it. Only as the lamp's only voice, so a standby beside
        // Live doesn't sample the levels twice.
        if files.addressed
            && route.only_voice
            && let (Ok(mut heeding), Some(root)) = (heeding.lock(), files.bus_root.as_deref())
        {
            heeding.judging_addressed(root);
        }
        if files.attention_near
            && let (Ok(mut heeding), Some(root)) = (heeding.lock(), files.bus_root.as_deref())
        {
            heeding.hear_levels(root, true);
        }
        // Right after a start, the ears' quiet room shows the room quiet for
        // the name's join, never just unknown (`PAI_FIRST_SECONDS_QUIET`,
        // #3711). After `--addressed`'s looks are set up, so the levels'
        // thread reads the eyes beside them (the reviewer-lead's P3 on #3801).
        if !crate::second_provider::simple_call_on()
            && pai_env::var(crate::second_provider::FIRST_SECONDS_QUIET_ENVIRONMENT)
                .is_ok_and(|value| value == "on")
        {
            eprintln!(
                "pai-voice second: right after a start, a line in a room not yet known is kept as said in a quiet room for a join when the ears' stream stayed near its own quiet outside the lines, no talk was left alone, no line was held and no other voice heard since (PAI_FIRST_SECONDS_QUIET)"
            );
            if let Some(root) = files.bus_root.as_deref()
                && let Ok(mut heeding) = heeding.lock()
            {
                heeding.hear_levels(root, false);
            }
            // Every line the listener opened, words or none, is left out of
            // the ears' stream (lamp-c0a4's run 1 on #3864).
            let heard = heeding.clone();
            engine = engine.telling_lines_heard(Arc::new(move |request, window| {
                if let Ok(mut heeding) = heard.lock() {
                    heeding.line_heard(request, window);
                }
            }));
        }
        // pai-name's hearings, read on a subscriber of their own: a short
        // sound heard as the name at its bar is judged as a line (#7891).
        let hearings = match files
            .bus_root
            .as_deref()
            .map(crate::second_provider::wordless_call::Hearings::on)
        {
            Some(Ok(hearings)) => Ok(hearings),
            Some(Err(why)) => Err(format!("cannot be taken from the bus: {why}")),
            None => Err("have no bus to be read from".to_owned()),
        };
        match hearings {
            Ok(hearings) => {
                let hearings = Arc::new(hearings);
                // The name heard in a piece counts for the line going on from
                // it (#1712).
                let since = Arc::clone(&hearings);
                engine = engine
                    .knowing_the_name_in_a_line(Arc::new(move |window| hearings.best(window)))
                    .knowing_the_name_heard(Arc::new(move |from_us| since.named_since(from_us)));
            }
            Err(why) => eprintln!(
                "pai-voice second: a short sound is held as before, whatever pai-name heard in it, and a name heard in a line cut short is not the next line's: pai-name's hearings {why} (#7891)"
            ),
        }
        // A line that was only the lamp's name with no words back is judged
        // by its own empty words (#8114).
        engine = engine.judging_a_wordless_call_by_its_words();
        if route.only_voice
            && let Ok(mut heeding) = heeding.lock()
        {
            heeding.as_the_only_voice(files.attention && files.spoken_to, files.spoken_to_by_day);
        }
        // With the carry, a silent face doesn't count (#4339, lamp-3e83 on
        // 30 Oct): no other face seen speaking a line and no other voice in
        // the conversation, the rule's own sign of another person kept for
        // the cut words' join (`Heeding::another_person`), stand for no
        // other face in view. Only where the rule keeps that sign and the
        // same-voice check runs (`hears`, the Reviewer-lead's P2 on #4610):
        // without either, nothing would show another voice, so the carry
        // stays as it is.
        {
            let keeps = heeding
                .lock()
                .is_ok_and(|heeding| heeding.keeps_line_rooms_now());
            let another = another_voice.clone();
            engine = engine.carrying_past_silent_where_heard(
                keeps,
                shows_another,
                Arc::new(move || another.load(std::sync::atomic::Ordering::Acquire)),
            );
        }
        // A carried line read as its person's only where the same-voice
        // check runs (`PAI_CONVERSATION_CARRIED_MEMORY`, Jarvis's P2 on
        // #5842): without it no other voice could ever show.
        engine = engine.reading_carried_where_heard(shows_another);
        // A line begun in a computer's turn is a call, as on the Live route.
        let opening = heeding.clone();
        engine = engine.opening(Arc::new(move |request| {
            if let Ok(mut heeding) = opening.lock() {
                heeding.attention.turn_opened(request);
            }
        }));
        engine = engine.heeding(Arc::new(move |request, said, heard, from, lead| {
            heeding
                .lock()
                .ok()
                .and_then(|mut heeding| heeding.heed_led(request, said, heard, from, lead))
        }));
    }
    // The second route without the rule has no prints: still this route's
    // judge, which knows none, so a write is refused for an unknown voice
    // and a read is brief (`crate::services::judging_voices`, set once).
    crate::services::judging_voices(Arc::new(|_| None));
    // Each judged turn's verdict on the bus, for the Policy's hello (#1155),
    // and a line held as a remark about the lamp for Expression's glance
    // (`voice/remarked`, #4175, with `PAI_REMARK_ABOUT_IT=on` only).
    if let Some(root) = files.bus_root.as_deref() {
        // Each turn's decision (`voice/decision`, #7267): answered with its
        // tools, a hand-over's steps, and held back as `voice/turn` says.
        let decisions = match crate::bus_out::DecisionOut::on(root) {
            Ok(out) => {
                let out = Arc::new(Mutex::new(out));
                let told: crate::second_provider::Decisions = Arc::new(move |decision| {
                    if let Ok(mut out) = out.lock() {
                        out.tell(&decision, pai_ipc::monotonic_us());
                    }
                });
                engine = engine.telling_decisions(told.clone());
                crate::agent_tasks::telling_decisions(told.clone());
                Some(told)
            }
            Err(error) => {
                eprintln!(
                    "pai-voice second: turns' decisions are not published on the bus: {error}"
                );
                None
            }
        };
        // Each answered or failed turn's exchange with the model
        // (`voice/exchange`, #9211): on the bus with no words; its words, an
        // answered turn's only, to pai-peek's words socket while it is in monitor mode.
        match crate::bus_out::ExchangeOut::on(root) {
            Ok(out) => {
                let out = Mutex::new(out);
                engine = engine.telling_exchanges(Arc::new(move |exchange, answered| {
                    if let Ok(mut out) = out.lock() {
                        out.tell(exchange, answered, pai_ipc::monotonic_us());
                    }
                }));
            }
            Err(error) => eprintln!(
                "pai-voice second: turns' exchanges are not published on the bus: {error}"
            ),
        }
        match crate::bus_out::TurnOut::on(root) {
            Ok(out) => {
                let out = Mutex::new(out);
                engine = engine.telling_verdicts(Arc::new(move |request, verdict| {
                    let now_us = pai_ipc::monotonic_us();
                    if let Ok(mut out) = out.lock() {
                        out.tell(request, verdict, now_us);
                    }
                    if verdict == pai_msgs::TurnVerdict::HeldBack
                        && let Some(decided) = decisions.as_ref()
                    {
                        decided(pai_msgs::VoiceDecision::held_back(request));
                    }
                }));
            }
            Err(error) => {
                eprintln!("pai-voice second: turns' verdicts are not published on the bus: {error}")
            }
        }
    }
    // Whether the lamp just asked, for a checked sound.
    if checked {
        let file = thread.clone();
        engine = engine.answering_the_lamp(Arc::new(move |request| {
            crate::thread::current(file.as_deref(), |thread| {
                lamp_just_asked(thread, request, Instant::now())
            })
            .unwrap_or_default()
        }));
    }
    // Short replies carry (#8772): in a conversation going on, a
    // checked sound with a word in it is judged as a line, the lamp's last
    // words a question or not.
    if checked {
        let file = thread.clone();
        engine = engine.carrying_short_sounds_in_conversation(Arc::new(move |_request| {
            crate::thread::current(file.as_deref(), |thread| thread.going_on(Instant::now()))
                .unwrap_or_default()
        }));
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    if let Some(task) = routes_task {
        runtime.spawn(task);
    }
    if let Some(task) = history_forget_task {
        eprintln!(
            "pai-voice second: what a forget removes reaches the account's history (PAI_HISTORY_FORGET)"
        );
        runtime.spawn(task);
    }
    // Whether the body moves now, for a history that kept a move refused
    // while it was down (#8640, `MOVES_AGAIN_NOTE`).
    if let Some(bus) = files
        .bus_root
        .as_deref()
        .and_then(|root| pai_bus::Bus::new(root).ok())
    {
        runtime.spawn(body_task(bus));
    }
    let summaries = crate::conversation_summary::on();
    // Pending writes must forget even when summaries are off.
    if let Some(forgot) = files
        .bus_root
        .as_deref()
        .and_then(|root| pai_bus::Bus::new(root).ok())
        .and_then(|bus| crate::bus_out::ForgotIn::on(&bus).ok())
    {
        runtime.spawn(forgot_task(forgot, summaries));
    }
    if let Some((chat, root)) = texts {
        let (character, tools) = texts_from;
        runtime.spawn(texts_task(chat, character, tools, root));
    }
    let result = runtime.block_on(async move {
        // At most one filesystem read is outstanding; admission only reads the
        // nonblocking cache. Aborting the refresh prevents any later poll.
        let refresh = scope_file.map(|path| {
            tokio::spawn(async move {
                let mut interval = tokio::time::interval(crate::memory_scope::REFRESH_EVERY);
                interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                loop {
                    interval.tick().await;
                    let mut token = face_cache.begin_refresh();
                    let path = path.clone();
                    let bus = faces_bus.clone();
                    // The eyes' mark and name from one answer: a change read
                    // here, by whoever made it, makes the cache cold (#2807),
                    // and this refresh's observation may end it.
                    let read = tokio::task::spawn_blocking(move || {
                        // An unsure hold's name moved aside is still the
                        // one known to this cache (#5738), and the eyes'
                        // held mark (`PAI_FACE_STICKY`) read before the
                        // name: either is a held name, never a naming at the
                        // desk (S5); and whether the eyes name anyone at all,
                        // for why a line is the room's.
                        let read = crate::memory_scope::Naming::read(&path, sticky);
                        let at = Instant::now();
                        (
                            (read.mark, at),
                            read.observation,
                            bus.as_deref().and_then(crate::known_faces::faces_in_view),
                            (read.naming, read.there),
                        )
                    })
                    .await;
                    let Ok(((mark, at), observation, in_view, (naming, there))) = read else {
                        face_cache.replace_seen(token, None, None);
                        continue;
                    };
                    if face_cache.known_file_read(&mut token, mark, at) {
                        eprintln!(
                            "pai-voice second: whom the eyes know changed: the face cache is cold"
                        );
                    }
                    face_cache.known_file_there(there);
                    face_cache.replace_marked(token, observation, in_view, naming);
                }
            })
        });
        // The first turn after a start finds the chat's connection open
        // (#3754).
        engine.warm_ahead();
        let result = run(channels, boots.coordinator, engine, thread, probe_targets).await;
        if let Some(refresh) = refresh {
            refresh.abort();
        }
        result
    });
    finish(runtime);
    result
}

/// Ends the worker's runtime once `run` has returned on Stop (#1620). A
/// plain drop waits, with no bound, for every `spawn_blocking` still
/// running: a tool call (up to `tools::ASK_DEADLINE`, 1.5 s), a text's tool
/// call or a DNS lookup would hold the worker past its stop deadline, so it
/// is killed and the run's cleanup fails. The process exits right after, so
/// blocking work left detached here dies with it.
pub(crate) fn finish(runtime: tokio::runtime::Runtime) {
    runtime.shutdown_background();
}

/// A voice make's line said through the say service, at the product's
/// socket: a worker is given no `PAI_SAY_SOCKET`.
fn say_made_line(line: String) {
    crate::app_make::say_line_at(
        Path::new(crate::say::DEFAULT_SOCKET),
        &line,
        crate::say::NORMAL_PRIORITY,
    );
}

/// Whether the say service answers at the product's socket: a connection
/// taken, as `say::bind` tells a socket still served from one left behind
/// (`RuntimeDirectoryPreserve=yes` keeps the old file). Closed at once,
/// nothing asked.
fn say_service_answers() -> bool {
    std::os::unix::net::UnixStream::connect(crate::say::DEFAULT_SOCKET).is_ok()
}

/// A make that waited its turn (`PAI_MAKE_QUEUE`, #7679), run now by the
/// queue's thread on a thread of its own: no turn waits on it, so it says
/// no waiting line, and its line goes through the say service, as a make
/// whose turn was cut only by lines with no words says its line
/// ([`made_running`], 23 Dec, #10680, Lead), its say-back's yes forced as
/// usual. It is held to the line
/// heard at its ask (`make_queue::Entry::run`). The queue is told once that
/// line is said.
pub(crate) fn run_queued(entry: crate::make_queue::Entry) {
    let request = entry.request;
    run_queued_with(
        request,
        Box::new(move || entry.run()),
        say_made_line,
        move || {
            crate::make_queue::said(request);
        },
    );
}

/// A voice make changed as its say-back waited for a yes (#7912), made
/// again for the line `request` that changed it, off that line's turn
/// (Heron's HOLD 3 on #7936: the turn is told the change at once), as a
/// make that waited its turn is: its line said through the say service,
/// and with `PAI_MAKE_QUEUE` the slot it took
/// (`make_queue::retake`) told once that line is said.
pub(crate) fn run_remade(request: u64, work: crate::make_queue::Work) {
    run_remade_with(request, work, say_made_line, move || {
        crate::make_queue::said(request);
    });
}

/// [`run_remade`] with its `say` and what is done once the line is said,
/// `ended`. A remake that failed with no line of its own (the part not
/// running, a brief refused, the judge's unclear ask with
/// `PAI_MAKE_NO_ASKS`, the same ask refused) says why, as a make that
/// waited its turn does (`make_queue::Entry::run`, Twelve's and Heron's
/// HOLD on #7936): the person was told they'll hear when it's ready, so,
/// as for a queued make, it is said whatever they said since. One dropped
/// by their later no has no error and says nothing.
fn run_remade_with(
    request: u64,
    work: crate::make_queue::Work,
    say: impl FnOnce(String) + Send + 'static,
    ended: impl FnOnce() + Send + 'static,
) {
    let work: crate::make_queue::Work = Box::new(move || {
        let answer = work();
        crate::make_skill_local::failed_unless_said(|| {
            crate::make_queue::failed_line(REMADE_LABEL, &answer.told)
        });
        answer
    });
    run_queued_with(request, work, say, ended);
}

/// What a remake's failed line calls it ([`run_remade_with`]): "I couldn't
/// make it with your change: …".
const REMADE_LABEL: &str = "it with your change";

/// [`run_queued`] with its `say` and what is done once the line is said,
/// `ended`.
fn run_queued_with(
    request: u64,
    work: crate::make_queue::Work,
    say: impl FnOnce(String) + Send + 'static,
    ended: impl FnOnce() + Send + 'static,
) {
    let pending = crate::make_skill_local::Pending::begin();
    let ended = OnEnd(Some(ended));
    let running = std::thread::Builder::new()
        .name("pai-voice-queued-make".into())
        .spawn(move || {
            let (answer, made) = make_on_this_thread(request, work, std::sync::Weak::new());
            // Only explicitly queued work has no live turn to answer.
            let line = made
                .map(|(line, _)| line)
                .or_else(|| crate::make_queue::line_to_say(&answer.told));
            if let Some(line) = line {
                let line =
                    crate::skill_write_yes::said_by_the_say_service(request, &line).unwrap_or(line);
                say(line);
            }
            drop(pending);
            drop(ended);
        });
    if running.is_err() {
        // The closure, and its `ended`, dropped: the queue goes on.
        eprintln!("pai-voice second: request {request}: a waiting make couldn't run: no thread");
    }
}

/// `f`, run once when this is dropped: wherever a make ends, a panic too.
struct OnEnd<F: FnOnce()>(Option<F>);

impl<F: FnOnce()> Drop for OnEnd<F> {
    fn drop(&mut self) {
        if let Some(f) = self.0.take() {
            f();
        }
    }
}

/// Drain thread-local results on the same thread that produced them.
fn make_on_this_thread(
    request: u64,
    work: impl FnOnce() -> crate::tools::ToolAnswer,
    watched: std::sync::Weak<()>,
) -> (
    crate::tools::ToolAnswer,
    Option<(String, crate::make_skill_local::Outcome)>,
) {
    crate::make_skill_local::set_turn(watched);
    // The agent's waiting line goes to this request's turn (#6749).
    crate::make_skill_agent::set_made_for(request);
    // Nothing an earlier call left on this thread is taken as this one's.
    let _ = crate::make_skill_local::take_said_outcome();
    // Under way while the work runs, not while its line waits to be said:
    // the lamp thinks for it even with its turn cut (#7418).
    let making = crate::make_skill_local::MakeUnderWay::begin(request);
    let answer = work();
    drop(making);
    crate::make_skill_agent::set_made_for(0);
    (answer, crate::make_skill_local::take_said_outcome())
}

/// Whether spoken turns are offered `heard_my_name` (`PAI_NAME_SIGNAL=on`).
static NAME_SIGNAL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The request whose model said last that it heard its name, and when, by
/// this process's clock.
static NAMED: Mutex<Option<(u64, u64)>> = Mutex::new(None);

/// `declare` without seen activity's offer (`seen_yes::OFFER`) while
/// setup's walk is under way ([`crate::onboarding::under_way_now`], told to
/// this worker with each turn), always, not behind a switch: the offer asks
/// the owner to let pictures go to the cloud, and setup's walk is no time to
/// ask it (the first builder's condition on #7506). Without the offer the
/// owner's yes (`look_at_my_desk`) has nothing to answer, so it is refused
/// as before an offer.
fn without_desk_offer_in_walk(
    declare: crate::second_provider::net::Declare,
) -> crate::second_provider::net::Declare {
    Arc::new(move || no_desk_offer_in_walk(declare(), crate::onboarding::under_way_now()))
}

/// `tools` without `seen_yes::OFFER` while `walk`.
fn no_desk_offer_in_walk(mut tools: Vec<pai_gemini::Tool>, walk: bool) -> Vec<pai_gemini::Tool> {
    if walk {
        tools.retain(|tool| tool.name != crate::seen_yes::OFFER);
    }
    tools
}

#[cfg(test)]
mod desk_offer_tests {
    use super::*;

    fn names(tools: &[pai_gemini::Tool]) -> Vec<String> {
        tools.iter().map(|tool| tool.name.clone()).collect()
    }

    /// Seen activity's offer is left out of every request while setup's
    /// walk is under way,
    /// and given again once it ends (#6543, the first builder's condition
    /// on #7506).
    #[test]
    fn the_desk_offer_is_never_made_during_setups_walk() {
        let mut declared = vec![pai_gemini::Tool {
            name: "light_on".into(),
            description: "Turn the light on.".into(),
            parameters: None,
            silent: false,
        }];
        declared.extend(crate::onboarding::tools());
        declared.extend(crate::seen_yes::tools());
        let all = names(&declared);
        let plain = without_desk_offer_in_walk(Arc::new(move || declared.clone()));
        crate::onboarding::set_under_way(true);
        let told = names(&plain());
        assert!(
            !told.iter().any(|name| name == crate::seen_yes::OFFER),
            "during the walk: {told:?}"
        );
        assert!(told.iter().any(|name| name == "light_on"), "{told:?}");
        crate::onboarding::set_under_way(false);
        assert_eq!(names(&plain()), all, "after the walk");
    }
}

/// The first sound of `request`'s answer, with `PAI_NAME_SIGNAL=on`: how
/// long after the model said it heard its name, if it did, as the Live
/// route says it (`provider_worker`'s `sound`), the count that decides
/// whether the sign can be used. Once per request, from the line that says
/// the first answer audio.
pub(crate) fn name_sounded(request: u64) {
    if !NAME_SIGNAL.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    match NAMED.lock().ok().and_then(|named| *named) {
        Some((named, at)) if named == request => eprintln!(
            "pai-voice second: request {request}: first sound {} ms after the model said it heard its name",
            monotonic_us().saturating_sub(at) / 1_000
        ),
        _ => eprintln!(
            "pai-voice second: request {request}: first sound, and the model has not said it heard its name"
        ),
    }
}

/// The room this route keeps as the lamp's only voice, as the Live worker
/// keeps its own: taken back from its file at the start, told on the bus
/// (`room/state`) at each tick, and kept in its file about once a second.
/// With `spoken_to` (`--spoken-to` and `--attention`) only talk between
/// people counts, and with `cut_ins_not_talk` a line said over the lamp is
/// left out, as on the Live worker. A busy room ends a minute after the last talk
/// when nothing since was answered, and a minute after the lamp's first
/// answer since the talk once it was.
pub(crate) fn keeping_room(
    spoken_to: bool,
    cut_ins_not_talk: bool,
    room_file: Option<&Path>,
    bus_root: Option<&Path>,
    another_voice: Option<(
        Arc<std::sync::atomic::AtomicBool>,
        Arc<std::sync::atomic::AtomicBool>,
    )>,
) -> Box<dyn FnMut(u64) + Send> {
    let mut kept_boot = None;
    if let Ok(mut room) = crate::room_told::room().lock() {
        room.leave_cut_ins_out(cut_ins_not_talk);
        room.count_only_talk(spoken_to);
        room.end_busy_sooner(true);
        room.end_busy_once_answered(true);
        if let Some(path) = room_file {
            let (line, boot) = crate::room_told::start_from(
                path,
                Path::new(crate::room_told::MACHINE_BOOT_FILE),
                &mut room,
                monotonic_us(),
            );
            if let Some(line) = line {
                eprintln!("pai-voice second: {line}");
            }
            kept_boot = boot.map(|boot| (path.to_path_buf(), boot));
        }
    }
    let mut out = bus_root.and_then(|root| {
        crate::bus_out::RoomOut::on(root)
            .inspect_err(|error| {
                eprintln!("pai-voice second: the room is not published on the bus: {error}");
            })
            .ok()
    });
    let mut kept = None;
    let mut saved_at_us = 0;
    let mut unwritten_told = false;
    Box::new(move |now_us| {
        let Ok(mut room) = crate::room_told::room().lock() else {
            return;
        };
        let now = room.at(now_us);
        if let Some(out) = out.as_mut() {
            // The one-face rule's record, said only where something tracks it
            // (`tracked`); without, nothing proves there is no other voice.
            let another = another_voice.as_ref().and_then(|(tracked, flag)| {
                tracked
                    .load(std::sync::atomic::Ordering::Acquire)
                    .then(|| flag.load(std::sync::atomic::Ordering::Acquire))
            });
            out.tell_with(now, another, now_us);
        }
        if let Some((path, boot)) = &kept_boot
            && now_us.saturating_sub(saved_at_us) >= 1_000_000
        {
            saved_at_us = now_us;
            if let Err(error) = crate::room_told::keep_in(path, &room, boot, now_us, &mut kept)
                && !unwritten_told
            {
                unwritten_told = true;
                eprintln!(
                    "pai-voice second: the room's file could not be written ({error}): a restart will not know the room"
                );
            }
        }
    })
}

/// Whether a checked sound heard for `request` may be the person's answer
/// to the lamp: a conversation is going on and the lamp's own last line
/// before it was a question, as the Live route's rule reads the same thread
/// (`crate::attention`, 17 October).
pub(crate) fn lamp_just_asked(thread: &crate::thread::Thread, request: u64, now: Instant) -> bool {
    thread.going_on(now) && thread.lamp_asked(request)
}

/// The Live route's rule for whom it answers (`crate::attention`, given
/// with `--attention`), run on this route's spoken turns with what this
/// route can give it: how the room is as Gemini's worker publishes it
/// (`room/state`), the lamp's name as the part that listens for it hears it
/// (`name/heard`), whether the eyes see someone turned to the lamp, and the
/// thread (a conversation going on, the lamp's last line a question). On
/// lamp-4ace on 2026-10-16 this route answered two remarks in a busy room
/// that Gemini's session left alone, nobody facing and no name (#1014).
///
/// With `--attention-near`, also how far the room microphone rose over its
/// quiet during the line (`room/sound`), sampled as the Live worker samples
/// it. With `--addressed` (addressed), whether the line was said
/// to the lamp from close to it ([`crate::addressed`]): the room
/// microphone's rise and the eyes' close faces turned to the lamp over the
/// line's sound, judged once for each request, as on the Live route. With `--head-touch` and a
/// bus, a tap on the head, taken from the bus as the Live worker takes it
/// ([`Self::hearing_taps`], #9641). With `PAI_SAME_VOICE_MODEL`, the line's voice
/// against the conversation's, as on Live ([`Self::checking_the_voice`]).
/// Each turn is judged as a session's first: this
/// route keeps no session that has heard enough to be trusted.
pub(crate) struct Heeding {
    attention: crate::attention::Attention,
    strict: bool,
    /// Whether it is night here, read before each verdict with the day's
    /// own bars (`PAI_SPOKEN_TO=day-and-night`), as the Live worker reads
    /// it: [`crate::local_time::night_here`], or a test's.
    night: fn() -> bool,
    /// The bus, and the name's hearings on it since the last turn.
    bus: Option<(pai_bus::Bus, pai_bus::Subscriber)>,
    /// With `--head-touch` and a bus ([`Self::hearing_taps`]): when the
    /// head's taps were let go, taken from the bus while fresh and given to
    /// the rule at the next verdict (#9641).
    taps: Option<Arc<Mutex<Vec<u64>>>>,
    thread: Option<PathBuf>,
    /// The room microphone's rise over its quiet, by when it was sampled,
    /// with `--attention-near` or `--addressed`: the last [`LEVELS_KEPT_US`].
    levels: Option<Levels>,
    /// Whether the rise is the rule's own sign of a line said near
    /// (`--attention-near`), as on the Live route: with `--addressed` alone
    /// it is sampled for that judgement only.
    near_sign: bool,
    /// Where the levels' thread finds `--addressed`'s looks to sample beside
    /// them, whichever was set up first: started before them
    /// (`PAI_FIRST_SECONDS_QUIET`), it still reads the eyes once they are
    /// (the reviewer-lead's P3 on #3801).
    levels_looks: Arc<std::sync::OnceLock<std::sync::Weak<Mutex<crate::addressed::Looks>>>>,
    /// With `--addressed`: the eyes' looks, sampled beside the levels.
    addressed: Option<Looked>,
    /// The request the rule judged last, the session it is judged in, which
    /// a request going on from it keeps, the words it was judged with,
    /// which are stripped from the front of that request's, and the whole
    /// chain's words, the first half's included, which name what it asks
    /// for (Eighth on #2054: "Remind me" | "in two minutes to stretch").
    judged: Option<(u64, u64, String, String)>,
    /// This route is the lamp's only voice ([`Self::as_the_only_voice`]):
    /// the room is the one it keeps itself, not Gemini's worker's.
    keeps_room: bool,
    /// The name note (`PAI_NAME_NOTE=on`, [`Self::telling_the_name`]):
    /// whether a busy room waits for someone turned to the lamp, and
    /// whether the note says the name may have sounded like another word.
    name_note: Option<(bool, bool)>,
    /// The request judged last, and the note it earned, if any.
    noted: Option<(u64, Option<&'static str>)>,
    /// The request judged last whose line pai-name heard the name in, as
    /// the name note counts a hearing, whether or not a note was given
    /// (#3504 finding N4, [`Self::name_fired_for`]).
    fired: Option<u64>,
    /// The request judged last whose line pai-name heard the name in as it
    /// began: from [`crate::called::BEFORE_US`] before its start to
    /// [`NAME_STARTS_WITHIN_US`] into it ([`Self::name_led_for`]).
    led: Option<u64>,
    /// The request last let out only as the conversation going on.
    alone: Option<u64>,
    /// The request last let out as the first thing said after the lamp's
    /// own news (`attention::AFTER_NEWS`), for [`AFTER_NEWS_NOTE`] (#8701).
    after_news: Option<u64>,
    /// With `PAI_SIMPLE_CALL`, the request last let out only as begun
    /// within 20 s of the lamp's words ([`SIMPLE_GOING_ON`]) when the lamp's
    /// last words asked nothing ([`Self::unasked_follow_up`]).
    unasked: Option<u64>,
    /// The same caller ([`Self::checking_the_caller`]).
    same_caller: Option<crate::second_provider::same_caller::Gate>,
    /// The request last judged in a busy room ([`Self::judged_busy`]).
    busy: Option<u64>,
    /// The requests judged where talk not for the lamp may be, newest
    /// last, at most [`SPOKE_KEPT`] ([`Self::holds_round_one`]): kept with
    /// each request, so a newer line judged before an earlier request's
    /// round asks leaves that request held (Reviewer-three's P3s on #4458).
    others_may_talk: std::collections::VecDeque<u64>,
    /// The request last let out because its words or the lamp's name heard
    /// in its sound called the lamp.
    by_name: Option<u64>,
    /// The rule's session, as a Live session is one (#1712, the first
    /// builder at 16:43): the route's turns are judged as one session's, so
    /// one past its first [`crate::attention::FRESH_REQUESTS`] is trusted as
    /// on Live. A new one begins as Live renews its own: for a new person at
    /// the lamp, and after [`RENEW_AFTER_HELD`] lines held in a row, at most
    /// every [`RENEW_AT_MOST_EVERY`].
    session: u64,
    session_for: Option<Option<String>>,
    held_run: u32,
    renewed_at: Option<Instant>,
    /// When a line that called the lamp for itself (its name, its words,
    /// a face turned to it) was let out: the conversation goes on from it
    /// for [`CALL_CARRIES_FOR`], whether or not its answer was said before
    /// the person spoke again.
    called_at: Option<Instant>,
    /// When the lamp's words sent will have been played
    /// ([`crate::second_provider::Did::Said`]), on the monotonic clock. With
    /// `PAI_SIMPLE_CALL` a stop, or a line begun over them, ends them where
    /// it cut them, never later than when it is told
    /// ([`crate::second_provider::Did::Stopped`], [`Self::hear`]), a hand or
    /// head stop as it is delivered ([`crate::second_provider::Did::WentQuiet`]).
    said_until_us: Option<u64>,
    /// The eyes' speaking faces and their reader
    /// ([`Self::seeing_speaking_faces`]), and the passing ids seen speaking
    /// through the last call let out, each with the eyes' boot: the
    /// answered caller's face, gone when its conversation is over or the
    /// privacy changes ([`Self::privacy_changed`]).
    eyes: Option<(
        Arc<crate::speaking_faces::SpeakingFaces>,
        Option<crate::speaking_faces::Reader>,
    )>,
    caller_faces: crate::speaking_faces::Speakers,
    /// A stop said over the lamp's answer is not held as a word or two of
    /// the room's ([`crate::spoken_stop`]).
    spoken_stops: bool,
    /// In a busy room, a conversation going on holds only for the one the
    /// lamp answered ([`crate::going_on_same_one`]).
    going_on_same_one: bool,
    /// In a busy room, a line going on that turns to someone else is held
    /// ([`crate::turned_away`]).
    turned_away: bool,
    /// The newest request, if it began over the lamp's own answer (its
    /// Start's `over_the_lamps_voice`), as [`Self::hear`] is told.
    began_over: Option<u64>,
    /// The line begun within `spoken_stop::JUST_AFTER` of the lamp's
    /// answer's end, not over it: a stop in it is said to the lamp too.
    began_just_after: Option<u64>,
    /// The same-voice check (`PAI_SAME_VOICE_MODEL`, #829,
    /// [`Self::checking_the_voice`]), as the Live worker keeps it.
    /// Every conversation rule reads this one: `None` is no print.
    voices: Option<crate::same_voice::Voices<Box<dyn crate::same_voice::Printer>>>,
    /// The same-voice check kept for the linked services' judging only
    /// (`PAI_SAME_VOICE_FOR=services`, [`Self::checking_the_voice_for_services`]):
    /// fed as [`Self::voices`] is ([`Self::kept_voices`]), read only by
    /// `crate::services::judging_voices`. No conversation rule reads it, so
    /// with it every one sees no print, as without a model.
    for_services: Option<crate::same_voice::Voices<Box<dyn crate::same_voice::Printer>>>,
    /// Whether a service is linked, asked again as a line begins
    /// ([`Self::printing_only_while_linked`]): [`Self::for_services`]
    /// prints a line only while one is.
    services_linked: Option<Arc<crate::services::Linked>>,
    /// `PAI_JOIN_SAME_VOICE=on` (#8003, [`Self::joining_by_the_services_prints`]):
    /// the join reads [`Self::for_services`] too.
    join_reads_services_prints: bool,
    /// [`Self::for_services`] holds the join's prints alone
    /// ([`Self::checking_the_voice_for_the_join`]).
    join_prints_only: bool,
    /// The prints are the same-caller gate's alone
    /// ([`Self::checking_the_voice_for_the_gate`]).
    gate_prints_only: bool,
    /// #829's conversation check reads [`Self::voices`] only beside
    /// `PAI_SPOKEN_TO` ([`Self::as_the_only_voice`]); without it the prints
    /// feed only [`Self::someone_else`] (#2428).
    voice_ends_going_on: bool,
    /// `PAI_NAMED_ALWAYS=on` (#2191, [`Self::always_answering_named`]).
    named_always: bool,
    /// The request judged last, if it began with the lamp's name said to a
    /// face turned to the lamp ([`named_to_a_face`]).
    named_faced: Option<u64>,
    /// How the eyes' looks are read for who spoke a line
    /// (`PAI_SPEAKING_READ_LOOKS`; `PAI_VOICE_SHORT_LINE_SPEAKER` off, as
    /// this worker is never passed it), as [`heeding_by_switches`] set them:
    /// not read from the process while judging, so the tests judge with the
    /// product unit's (#9963).
    looks_read: crate::speaking_faces::Reading,
    /// With it: the lines let out only as the conversation going on since
    /// the lamp last answered a line said to it. Its answers to them carry
    /// no conversation; its other lines do, as before.
    chain: Vec<u64>,
    /// [`Self::said_until_us`] but for the words of answers to `chain`.
    said_until_free_us: Option<u64>,
    /// The newest requests whose words were told ([`Did::Said`]): each with
    /// [`Self::said_until_us`] as it stood before its first words, and the
    /// end its own words reached. An answer never heard
    /// ([`crate::second_provider::Did::Unheard`]) takes the window back to
    /// the first, if nothing since moved it past the second.
    said_by: std::collections::VecDeque<(u64, Option<u64>, u64)>,
    /// `PAI_REMARK_ABOUT_IT=on` ([`crate::remark_about_it`]).
    remark_about_it: bool,
    /// The last line held as a remark about the lamp ([`Self::remarked`]).
    remarked: Option<u64>,
    /// A remark held and no line judged since ([`Self::judged_verdict`]).
    after_remark: bool,
    /// When the last line held as a remark, or right after one, was held
    /// while the lamp's words still kept a conversation going: the window
    /// goes on from then, as the line's answer would have renewed it.
    held_in_conversation_us: Option<u64>,
    /// `PAI_SAID_TO_ME=on` ([`Self::hearing_only_said_to_me`]).
    said_to_me: bool,
    /// `PAI_SAID_TO_ME_NAME_IN_LINE=on` ([`Self::naming_only_in_the_line`]).
    said_to_me_name_in_line: bool,
    /// `PAI_ASKED_LOOKS=on` ([`Self::letting_only_the_first_answer_skip_its_look`]),
    /// and the end of the lamp's words ([`Self::said_until_us`]) after which
    /// a line with words was last judged by `PAI_SAID_TO_ME`: the next line
    /// after the same words is not the first (#8395).
    asked_looks: bool,
    asked_line_after: Option<u64>,
    /// `PAI_FOLLOW_UPS=on` ([`Self::taking_follow_ups`]).
    follow_ups: bool,
    /// `PAI_FOLLOW_UPS_AFTER_THE_ANSWER=on`
    /// ([`Self::taking_follow_ups_after_the_answer_only`]).
    follow_ups_after_the_answer: bool,
    /// The request that took the first line's pass, so a line going on
    /// from it keeps the pass (the first builder's P2 on #8416).
    asked_first: Option<u64>,
    /// `PAI_NAME_OR_FOLLOW_UP=on` ([`Self::needing_name_or_follow_up`]).
    name_or_follow_up: bool,
    /// `PAI_SIMPLE_CALL=on` ([`Self::taking_simple_calls`]).
    simple_call: bool,
    /// What `pai-call` says of each line, which the one rule follows
    /// ([`crate::call_in`]). None with no bus.
    settled: Option<Arc<crate::settled::Settled>>,
    /// `PAI_NAME_WORDS_SHADOW=on` ([`Self::shadowing_name_words`]): each
    /// line the one rule judges with a hearing at its start is one journal
    /// line of counts ([`crate::second_provider::name_words`]).
    name_words_shadow: bool,
    /// In a test, pai-name's near hearing at the next line's start, there
    /// being no bus to read `name/near` from.
    #[cfg(test)]
    pub(crate) name_words_near: Option<f32>,
    /// The last line the words shadow counted: its request, the hearing,
    /// what the words began with and whether it was answered.
    /// `PAI_NAME_WORDS=on` ([`Self::ruling_by_name_words`]): the words
    /// rule's running parts. Which hearings are calls is its ruling
    /// ([`crate::second_provider::name_rule`]).
    name_rule: Option<Arc<crate::second_provider::name_ruler::Ruler>>,
    name_words_last: Option<(
        u64,
        (crate::second_provider::name_words::Band, f32),
        crate::second_provider::name_words::Began,
        bool,
    )>,
    /// `PAI_NAME_STAYS_IN_ITS_LINE=on` ([`Self::keeping_the_name_in_its_line`]),
    /// and the last [`SAID_KEPT`] requests judged, newest last, each with its
    /// line's sound, whether its words called the lamp by name, a call
    /// whose hearing goes on, and where the name at its start is dated from
    /// (`Attention::start_of`, #4226).
    name_stays: bool,
    /// `PAI_WINDOW_FROM_START=on` ([`Self::measuring_windows_from_start`]).
    from_start: bool,
    /// `PAI_BUSY_FOLLOW_UP_RENEWS=on` ([`Self::renewing_busy_follow_ups`]).
    follow_up_renews: bool,
    /// With it, `PAI_BUSY_NO_FACE_RENEWS=on`
    /// ([`Self::renewing_no_face_follow_ups`]).
    no_face_renews: bool,
    /// Short replies carry ([`Self::carrying_short_replies`], #8772).
    short_replies_carry: bool,
    /// `PAI_NAME_SIGN_TIED` (#8092): the request `PAI_SAID_TO_ME` let out
    /// as the one answer with no look to the lamp's waiting question
    /// ([`crate::said_to_me::Said::AnswerNoLook`]), or as the one cut-in
    /// over its own answer (`Said::CutInNoLook`, #8205): its answer renews
    /// nothing. And whether that answer was played since the last line
    /// played with a look or the name.
    no_look_answer: Option<u64>,
    look_free_used: bool,
    /// With it, the request let out as the caller's own follow-up
    /// ([`FOLLOW_UP_NOTE`]).
    follow_up_line: Option<u64>,
    /// With it, when the caller's own follow-up was last let out: the call
    /// renewed, for the caller's lines alone ([`Self::call_for`]).
    call_renewed_at: Option<Instant>,
    /// With it, the speakers seen in the line judged last and whether it
    /// was in the conversation's voice: a held question of the same
    /// speaker's is no question to someone else.
    last_speakers: Option<(crate::speaking_faces::Speakers, bool)>,
    said_lately: std::collections::VecDeque<(u64, (u64, u64), bool, u64)>,
    /// The faces the eyes saw speaking each of the last lines judged, newest
    /// last, at most [`SPOKE_KEPT`] ([`Self::same_speaker`]).
    spoke: std::collections::VecDeque<(u64, crate::speaking_faces::Speakers)>,
    /// The last lines judged that called the lamp ([`crate::attention::Attention::called_for_itself`])
    /// or that `PAI_SAID_TO_ME` let through as said to it, newest last, at
    /// most [`SPOKE_KEPT`]: in the voices' band with no face in view, cut
    /// words join when their piece called the lamp ([`Self::same_speaker`],
    /// #8555).
    called_lately: std::collections::VecDeque<u64>,
    /// With `PAI_NAME_WORDS_SHADOW=on` ([`Self::hearing_near`]): pai-name's near
    /// hearings (`name/near`), and those read so far, when each reached its
    /// bar by this process's clock and its score, the last
    /// [`NEAR_KEPT_US`].
    near: Option<(pai_bus::Subscriber, std::collections::VecDeque<(u64, f32)>)>,
    /// With `PAI_JOIN_CUT_WORDS` ([`Self::keeping_line_rooms`]): how the
    /// room was as each of the last lines was judged, newest last, at most
    /// [`SPOKE_KEPT`]; none without it.
    rooms: Option<std::collections::VecDeque<(u64, LineRoom)>>,
    /// With it, the faces in the eyes' newest look as a request's signs were
    /// read ([`Self::signs`]), for its judgement.
    in_view: Option<(u64, Option<usize>)>,
    /// With it, the conversation's last line that showed another person:
    /// heard in another voice than the conversation's (#829), printed under
    /// [`crate::same_voice::DIFFERENT_BELOW`] against it, or seen spoken by
    /// two faces. Gone when a line is judged with no conversation going on.
    another_person: Option<u64>,
    /// When a line judged under `PAI_SAID_TO_ME` last ended that showed a
    /// second voice in the room, by this process's monotonic clock: a face
    /// in view read silent through it with none read speaking (a voice with
    /// no mouth: a call's far side, a video, someone off camera), or two
    /// faces seen speaking it ([`Self::not_said_to_me`]). Faces and looks
    /// only, never a voice print (#7891). Read for
    /// [`crate::said_to_me::Line::second_voice`] when after the end of the
    /// lamp's last words and within `room_told::BUSY_ENDS_AFTER_US`.
    second_voice_at: Option<u64>,
    /// [`Self::another_person`] told to the reply's owner-by-default rule
    /// (`PAI_PERSON_NAME_BY_DEFAULT`, #3884): set while the conversation
    /// has shown another person.
    another_voice: Option<Arc<std::sync::atomic::AtomicBool>>,
    /// `PAI_FIRST_SECONDS_QUIET` ([`Self::showing_the_first_seconds_quiet`]),
    /// and whether another person was heard or seen speaking in any line
    /// since the start: never cleared, unlike [`Self::another_person`].
    first_seconds_quiet: bool,
    another_since_start: bool,
    /// With it, whether the rule held a line judged since the start: talk
    /// the lamp left alone, which the room told counts as no talk when held
    /// (`RoomTold::held`), never cleared.
    held_since_start: bool,
    /// With it, each of the last lines kept and when it was said, so the
    /// ears' stream is read outside them ([`Self::ears_show_quiet`]).
    said: std::collections::VecDeque<(u64, (u64, u64))>,
    /// With it, when the lamp's own answers played lately, so the ears'
    /// stream is read outside them too ([`Self::played_over`]).
    played: std::collections::VecDeque<(u64, u64)>,
    /// `PAI_DECLINE_SILENT=on` ([`Self::declining_silently`], #3945), and
    /// what the newest line let out changed, to be undone if the model
    /// declines it.
    decline_silent: bool,
    before_let_out: Option<BeforeLetOut>,
    /// The newest line let out with nothing to show it was said to the lamp
    /// and no face seen speaking it ([`unseen_line`]): a said start in it
    /// waits on a face in view ([`Self::holds_said_start`], #7448).
    going_on_unseen: Option<u64>,
}

/// What a line let out changes of the conversation going on, as it was
/// before it, by its request: a line the model then declines
/// ([`crate::second_provider::Did::Declined`]) is no conversation with the
/// lamp, so it began none (#3945). Its own words told
/// ([`crate::second_provider::Did::Said`]) are left out of the times kept
/// here; another request's still count.
/// How many requests' told words [`Heeding::said_by`] keeps.
const SAID_BY_KEPT: usize = 8;

struct BeforeLetOut {
    request: u64,
    caller_faces: crate::speaking_faces::Speakers,
    chain: Vec<u64>,
    said_until_us: Option<u64>,
    said_until_free_us: Option<u64>,
}

/// How the room was as a line was judged, for a join on no sign of a
/// second person ([`Heeding::same_speaker`], `PAI_JOIN_CUT_WORDS`).
#[derive(Clone, Copy, Debug)]
struct LineRoom {
    /// The faces in the eyes' newest fresh look, turned to the lamp or not
    /// ([`crate::bus_out::faces_in_view`]); none when the eyes said nothing
    /// fresh (not running, or the camera closed).
    in_view: Option<usize>,
    /// The room it was judged in: unknown is not known to be quiet.
    room: crate::room_told::Room,
}

/// Lines whose speaking faces and rooms [`Heeding`] keeps: the line cut
/// short is the one just before the line that cut it, and a chain of lines
/// cut short (`PAI_JOIN_CUT_WORDS`) is judged link by link, so a request
/// that broke into 4 pieces and the line after keep theirs (lamp-4ace on
/// 22 Oct).
const SPOKE_KEPT: usize = 8;
/// Why one person said two lines, by their voices
/// (`PAI_JOIN_CUT_WORDS`, [`crate::same_voice::SAME_FROM`]).
pub(crate) const SAME_VOICE_JOINS: &str = "the same voice said both";
/// Why, by the eyes: one face, the same, seen speaking each, and no other.
pub(crate) const SAME_FACE_JOINS: &str = "one face was seen speaking both";
/// Why, with `PAI_SIMPLE_CALL`, which reads no face or voice: the owner's
/// stance of 9 Nov, in the private room whoever speaks is the person
/// (#10680: a stray one-word line let out cut a "yes" whose answer never
/// played, and the yes was lost).
pub(crate) const ONE_PERSON: &str = "in the private room whoever speaks is the person";

/// The join's judge with `PAI_SIMPLE_CALL` ([`ONE_PERSON`]), only in the
/// private room (`person::private_room`, as every stance of it is): every
/// link is one person's, so only the join's own bounds, a call already run
/// and a stop let words go. Elsewhere none, and cut words are not joined,
/// as before: the one rule reads nothing that tells two people apart.
pub(crate) fn one_person_said_both() -> Option<SameSpeaker> {
    if !crate::person::private_room() {
        return None;
    }
    Some(Arc::new(|_, _| Joined::Same(ONE_PERSON)))
}

/// Why a lone known face's keep is not theirs, said once at start; `None`,
/// it is. It needs the rule's record of another person (`records`,
/// [`Heeding::records_another_person`]). The same-voice check is not needed:
/// without it a voice off camera is never heard as another, so its words can
/// be kept as the one face's, but nothing of theirs is read on the line (the
/// first builder's option 1 on #3997).
fn one_face_not_acted(records: bool) -> Option<&'static str> {
    if !records {
        Some(
            "the rule keeps no record of another voice (PAI_JOIN_CUT_WORDS or PAI_SECOND_NAME_CARRIES off)",
        )
    } else {
        None
    }
}

/// The same-voice check (#829) on `heeding`, its child made by `start` with
/// `model`, when a rule reads its prints (`read`): `PAI_SPOKEN_TO`'s
/// conversation check, face memory or voice confirmation.
///
/// With `for_services` (`PAI_SAME_VOICE_FOR=services`), the child starts
/// only while the linked services are on (`services_on`), whatever `read`
/// says, and its prints are the services' alone
/// ([`Heeding::checking_the_voice_for_services`]): every conversation rule
/// reads no print. What prints are made, and for whom.
fn checking_the_voice_for(
    heeding: &Mutex<Heeding>,
    model: Option<PathBuf>,
    read: bool,
    (for_services, services_on): (bool, bool),
    start: impl FnOnce(PathBuf) -> std::io::Result<Box<dyn crate::same_voice::Printer>>,
) -> Printing {
    if for_services {
        let Some(model) = model else {
            return Printing::None;
        };
        // The same-caller gate (#9697 goal 2) reads a print of every line,
        // the private room or not, services or not (the PM's ruling of 12
        // Dec, c7648286688; the owner's of 29 Nov: two people at the desk
        // are told apart by voice): where the services' prints are not made,
        // a child starts for the gate alone ([`checking_the_voice_for_the_gate`]).
        let gate = heeding
            .lock()
            .is_ok_and(|heeding| heeding.gates_by_caller());
        // The private room (`person::private_room`): no line is held to a
        // voice there (`crate::services::run`), so the services' prints
        // would be made for nothing.
        if crate::person::private_room() {
            if gate {
                return checking_the_voice_for_the_gate(
                    heeding,
                    model,
                    "the lamp is a private room (PAI_PRIVATE_ROOM)",
                    start,
                );
            }
            eprintln!(
                "pai-voice second: the same voice is for the linked services only (PAI_SAME_VOICE_FOR=services), and the lamp is a private room (PAI_PRIVATE_ROOM): not started, no line printed"
            );
            return Printing::None;
        }
        if !services_on {
            if gate {
                return checking_the_voice_for_the_gate(heeding, model, "none are on", start);
            }
            eprintln!(
                "pai-voice second: the same voice is for the linked services only (PAI_SAME_VOICE_FOR=services), and none are on: not started"
            );
            return Printing::None;
        }
        return match start(model) {
            Ok(printer) => {
                eprintln!(
                    "pai-voice second: the same voice is judged for the linked services only (PAI_SAME_VOICE_FOR=services): a send's voice and a read in full, a heard line printed only while a service is linked; no conversation rule reads a print"
                );
                if let Ok(mut heeding) = heeding.lock() {
                    heeding.checking_the_voice_for_services(printer);
                }
                // The owner's enrolled print, for the send gate alone
                // (`crate::owner_voice`): asked for, learnt and used.
                crate::owner_voice::enable();
                Printing::ForServices
            }
            Err(error) => {
                eprintln!("pai-voice second: the same voice is not judged: {error}");
                Printing::None
            }
        };
    }
    match (read, model) {
        (true, Some(model)) => match start(model) {
            Ok(printer) => {
                if let Ok(mut heeding) = heeding.lock() {
                    heeding.checking_the_voice(printer);
                }
                Printing::ForEverything
            }
            Err(error) => {
                eprintln!("pai-voice second: the same voice is not judged: {error}");
                Printing::None
            }
        },
        (false, Some(_)) => {
            eprintln!(
                "pai-voice second: the same voice is judged only with PAI_SPOKEN_TO or PAI_MEMORY_FOLLOWS_FACE on: not judged"
            );
            Printing::None
        }
        (_, None) => Printing::None,
    }
}

/// With `PAI_SAME_VOICE_FOR=services` where the services' prints are not
/// made (`why`: the private room, or no services on), the same-voice child
/// started for the same-caller gate alone (#9697): every heard line printed,
/// read by the gate only ([`Heeding::checking_the_voice_for_the_gate`]).
fn checking_the_voice_for_the_gate(
    heeding: &Mutex<Heeding>,
    model: PathBuf,
    why: &str,
    start: impl FnOnce(PathBuf) -> std::io::Result<Box<dyn crate::same_voice::Printer>>,
) -> Printing {
    match start(model) {
        Ok(printer) => {
            eprintln!(
                "pai-voice second: the same voice is for the linked services only (PAI_SAME_VOICE_FOR=services), and {why}: started for the same-caller gate alone, every heard line printed, read by no other rule (#9697)"
            );
            if let Ok(mut heeding) = heeding.lock() {
                heeding.checking_the_voice_for_the_gate(printer);
            }
            Printing::ForTheGate
        }
        Err(error) => {
            eprintln!(
                "pai-voice second: the same voice is not judged for the same-caller gate: {error}"
            );
            Printing::None
        }
    }
}

/// What the second route's same-voice check prints for
/// ([`checking_the_voice_for`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Printing {
    /// No print is made.
    None,
    /// For every rule that reads one, as `PAI_SAME_VOICE_MODEL` alone.
    ForEverything,
    /// For the linked services' judging only (`PAI_SAME_VOICE_FOR=services`).
    ForServices,
    /// For the join of cut words alone (`PAI_JOIN_SAME_VOICE`, #8003),
    /// where the services' prints are not made: the private room, or no
    /// services ([`checking_the_voice_for_the_join`]).
    ForTheJoin,
    /// For the same-caller gate alone (#9697), where the services' prints
    /// are not made ([`checking_the_voice_for_the_gate`]).
    ForTheGate,
}

/// Whether `PAI_JOIN_SAME_VOICE=on` takes effect, said once at start: a
/// join to read it (`joins`: `PAI_JOIN_CUT_WORDS` or
/// `PAI_SECOND_NAME_CARRIES` on), the prints the services' alone
/// (`for_services`, `PAI_SAME_VOICE_FOR=services`; prints for every rule
/// are the join's already).
fn join_same_voice(on: bool, joins: bool, for_services: bool) -> bool {
    if !on {
        return false;
    }
    let why_not = if !joins {
        Some("PAI_JOIN_CUT_WORDS and PAI_SECOND_NAME_CARRIES are off")
    } else if !for_services {
        Some("the prints are not the linked services' alone (PAI_SAME_VOICE_FOR)")
    } else {
        None
    };
    match why_not {
        Some(why) => {
            eprintln!("pai-voice second: PAI_JOIN_SAME_VOICE does nothing: {why}");
            false
        }
        None => {
            eprintln!(
                "pai-voice second: the join of cut words reads the voice: two pieces at cosine {:.2} or over are one person's and join with no face in view, under {:.2} never; every heard line is printed, in RAM only, and no other rule reads it but PAI_FOLLOW_UPS's window, for another voice than the conversation's (PAI_JOIN_SAME_VOICE)",
                crate::same_voice::SAME_FROM,
                crate::same_voice::DIFFERENT_BELOW
            );
            true
        }
    }
}

/// With `PAI_JOIN_SAME_VOICE` (`join`) and no print made for the services
/// (`printing`: the private room, where no line is held to a voice, or no
/// services): the same-voice child started by `start` with `model` for the
/// join alone ([`Heeding::checking_the_voice_for_the_join`]). The private
/// room's stop is that the services' prints would be made for nothing
/// there, not a rule against a print: a print lives in RAM, a few lines
/// long, and is never written. The services' judge, the owner's enrolled
/// print and a write's wait still see none, as before.
fn checking_the_voice_for_the_join(
    heeding: &Mutex<Heeding>,
    printing: Printing,
    (join, model): (bool, Option<PathBuf>),
    start: impl FnOnce(PathBuf) -> std::io::Result<Box<dyn crate::same_voice::Printer>>,
) -> Printing {
    let Some(model) = model.filter(|_| join && printing == Printing::None) else {
        return printing;
    };
    match start(model) {
        Ok(printer) => {
            eprintln!(
                "pai-voice second: the same voice is judged for the join of cut words alone, no services' print being made (PAI_JOIN_SAME_VOICE)"
            );
            if let Ok(mut heeding) = heeding.lock() {
                heeding.checking_the_voice_for_the_join(printer);
            }
            Printing::ForTheJoin
        }
        Err(error) => {
            eprintln!("pai-voice second: the same voice is not judged for the join: {error}");
            Printing::None
        }
    }
}

/// The join and same-caller gate both require prints even without a linked service.
fn prints_every_line(join: bool, gate: bool) -> bool {
    join || gate
}

/// Keep checking which services are linked, even if another rule needs every print.
fn services_prints_while(
    heeding: &mut Heeding,
    linked: Arc<crate::services::Linked>,
    every_line: bool,
) {
    if every_line {
        heeding.asking_what_is_linked(linked);
    } else {
        heeding.printing_only_while_linked(linked);
    }
}

/// How a line is heeded, as each switch's value from `switch` sets it
/// (#9963): the worker gives its own environment, which the product unit
/// (`deploy/product/pai-voice.service`) sets, and the tests give that unit's
/// own lines (`tests::product_heeding_with`), so both judge the one voice the lamp
/// runs. A switch read at the worker's start that changes how a line is
/// heeded is read here, never beside it:
/// `tests::the_start_sets_how_a_line_is_heeded_only_by_the_switches` fails
/// on one set anywhere else.
pub(super) fn heeding_by_switches(heeding: &mut Heeding, switch: &dyn Fn(&str) -> Option<String>) {
    use crate::second_provider as second;
    let on = |name: &str| switch(name).as_deref() == Some("on");
    heeding.attention.ask_a_second_sign_of_the_name(true);
    heeding.attention.tie_the_second_sign(true);
    heeding.attention.heed_held_in_news_reply(true);
    heeding.attention.need_a_face_or_words(true);
    heeding.attention.only_hey_lamp(true);
    if on(second::SIMPLE_CALL_ENVIRONMENT) {
        heeding.taking_simple_calls();
    }
    // In a conversation a reply of a word or two carries as any line does
    // (#8772, the product owner's rule of 26 Nov 2026).
    heeding.carrying_short_replies();
    heeding.attention.one_reply_window(true);
    heeding.attention.keep_greeted_stand_ins(true);
    heeding.attention.keep_a_sure_start_past_a_person_word(true);
    heeding.attention.hold_a_start_said_to_a_person(true);
    heeding.attention.date_the_start_from_the_usual_start(true);
    heeding.keeping_the_name_in_its_line();
    if on(crate::attention::ONE_AS_LAMP_ENVIRONMENT) {
        heeding.attention.count_one_as_the_lamp(true);
    }
    heeding.measuring_windows_from_start();
    heeding.renewing_busy_follow_ups();
    heeding.renewing_no_face_follow_ups();
    // `PAI_VOICE_SHORT_LINE_SPEAKER` is never passed to this worker
    // (process.rs), so the second route reads short lines with it off.
    heeding.looks_read = crate::speaking_faces::Reading {
        short_line: false,
        read_looks: on(crate::speaking_faces::READ_LOOKS_ENVIRONMENT),
    };
    heeding.always_answering_named();
    if on(crate::said_to_me::ENVIRONMENT) {
        heeding.hearing_only_said_to_me();
        if on(crate::said_to_me::FOLLOW_UPS) {
            heeding.taking_follow_ups();
            if on(crate::said_to_me::FOLLOW_UPS_AFTER_THE_ANSWER) {
                heeding.taking_follow_ups_after_the_answer_only();
            }
        }
    }
    if on(crate::said_to_me::NAME_IN_LINE_ENVIRONMENT) {
        heeding.naming_only_in_the_line();
    }
    // The rooms each line was heard in, for the join of cut words and the
    // name carried to the line after it.
    if (!on(second::SIMPLE_CALL_ENVIRONMENT) && on(second::JOIN_CUT_WORDS_ENVIRONMENT))
        || on(second::NAME_CARRIES_ENVIRONMENT)
    {
        heeding.keeping_line_rooms();
    }
    if !on(second::SIMPLE_CALL_ENVIRONMENT) && on(second::FIRST_SECONDS_QUIET_ENVIRONMENT) {
        heeding.showing_the_first_seconds_quiet();
    }
    // The same caller (#9697 goal 2), with the one simple rule.
    if on(second::SIMPLE_CALL_ENVIRONMENT) {
        heeding.checking_the_caller();
    }
}

/// How a line is heeded, as the coordinator's flags to the worker
/// (`ProviderFiles`) set it, each from a switch of the product unit
/// (#9963). The worker gives its flags; the tests give the flags the
/// coordinator makes of the unit's lines (`tests::product_flags`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct HeedingFlags {
    /// `PAI_NAME_OR_FOLLOW_UP`.
    pub(super) name_or_follow_up: bool,
    /// `PAI_SPOKEN_STOP_ENDS`.
    pub(super) spoken_stop_ends: bool,
    /// the same-speaker rule.
    pub(super) going_on_same_one: bool,
    /// `PAI_TURNED_AWAY`.
    pub(super) turned_away: bool,
    /// `PAI_NAME_NOTE`: with `PAI_NAME_NOTE_BUSY=face`, and with
    /// `PAI_NAME_NOTE_HEARD_AS`.
    pub(super) name_note: Option<(bool, bool)>,
}

/// Set on `heeding` what `flags` say (#9963).
pub(super) fn heeding_by_flags(heeding: &mut Heeding, flags: HeedingFlags) {
    if flags.name_or_follow_up {
        heeding.needing_name_or_follow_up();
    }
    if flags.spoken_stop_ends {
        heeding.hearing_spoken_stops();
    }
    if flags.going_on_same_one {
        heeding.going_on_only_for_the_same_one();
    }
    if flags.turned_away {
        heeding.holding_lines_turned_away();
    }
    if let Some((busy_face, heard_as)) = flags.name_note {
        heeding.telling_the_name(busy_face, heard_as);
    }
}

/// A line counts as begun with the lamp's name if a hearing of it began no
/// later than this into the line (#2191): "Lamp, …" or "Hey Lamp, …".
pub(crate) const NAME_STARTS_WITHIN_US: u64 = 1_000_000;

/// Held in a busy room, then let out: the line began with the lamp's name,
/// said to a face turned to the lamp (#2191).
pub(crate) const NAMED_TO_A_FACE: &str =
    "it began with the lamp's name, said to a face turned to the lamp";

/// Whether a line begun at `began_us` with the words `heard` began with
/// the lamp's name, said to a face turned to the lamp (#2191): the name
/// heard in the sound (at [`crate::called::LEAST_SCORE`] or more, from
/// [`crate::called::BEFORE_US`] before the line to [`NAME_STARTS_WITHIN_US`]
/// into it), or its words opening with it
/// ([`crate::attention::begins_with_the_name`]: on lamp-52e6 on 20 Oct the
/// part that listens for the name heard none of three such lines); and
/// `turned`, the eyes seeing a face turned to the lamp, not any face in
/// view, which in a busy room is nearly always there (the reviewer's P2 on
/// #2210). The face is what tells the name from office talk heard as it
/// at 0.9 to 0.997, so the model's `not_for_me` is overruled only with the
/// speaker facing the lamp. On a production floor on 19 Oct the name was
/// heard at 0.976 to 0.978 and a face seen in 36 to 40 of 40 looks, and
/// every such line was held as a busy room or declined by the model
/// (#1722, hw-first-P1 finding 4).
pub(crate) fn named_to_a_face(
    names: &[(u64, f32)],
    began_us: u64,
    heard: &str,
    turned: Option<bool>,
) -> bool {
    let heard_named = names.iter().any(|(at, score)| {
        *score >= crate::called::LEAST_SCORE
            && at.saturating_add(crate::called::BEFORE_US) >= began_us
            && *at <= began_us.saturating_add(NAME_STARTS_WITHIN_US)
    });
    turned == Some(true) && (heard_named || crate::attention::begins_with_the_name(heard))
}

/// What let a line out, as the journal says it: the sign itself where the
/// rule's first reason is one that lets nothing out alone with
/// `--spoken-to` (the session trusted, the room not known to be busy). On
/// lamp-4ace on 19 Oct (the first builder at 17:49) lines were journaled as
/// let out by a trusted session, and the sign that did was not told.
fn shown(why: &'static str, sign: Option<&'static str>) -> &'static str {
    let weak = [crate::attention::TRUSTED, crate::attention::ROOM_NOT_BUSY].contains(&why);
    match sign {
        Some(sign) if weak => sign,
        _ => why,
    }
}

/// In a busy room a conversation goes on, on this route, only this long
/// from the lamp's own last words (#1712, the first builder at 18:57: in
/// ten minutes of a busy office on lamp-4ace, 15 lines were let out as the
/// conversation going on, and about 10 of the 15 answers went to office
/// talk; DeepSeek declines far less than Gemini). In a quiet room it goes
/// on [`crate::thread::GOING_ON_FOR`], as on Live.
/// The faces `eyes` saw speaking from `began_us` to `ended_us`, by this
/// process's clock, each with the eyes' boot (`boot/f3`), and of those the
/// ones turned to the lamp; none without them. The looks are read as
/// `reading` says ([`Heeding::looks_read`]).
fn speakers_between(
    eyes: Option<&(
        Arc<crate::speaking_faces::SpeakingFaces>,
        Option<crate::speaking_faces::Reader>,
    )>,
    reading: crate::speaking_faces::Reading,
    began_us: u64,
    ended_us: u64,
) -> (
    crate::speaking_faces::Speakers,
    crate::speaking_faces::Speakers,
) {
    let Some((eyes, _)) = eyes else {
        return Default::default();
    };
    match line_between(began_us, ended_us) {
        Some((from, to)) => (
            eyes.speakers_with_boot_read(from, to, reading),
            eyes.turned_speakers_with_boot_read(from, to, reading.read_looks),
        ),
        None => Default::default(),
    }
}

/// `began_us..ended_us`, by this process's monotonic clock, as instants.
fn line_between(began_us: u64, ended_us: u64) -> Option<(Instant, Instant)> {
    let (now, now_us) = (Instant::now(), monotonic_us());
    let at = |us: u64| {
        if us >= now_us {
            now.checked_add(Duration::from_micros(us - now_us))
        } else {
            now.checked_sub(Duration::from_micros(now_us - us))
        }
    };
    Some((at(began_us)?, at(ended_us)?))
}

pub(crate) const BUSY_GOING_ON_FOR: Duration = Duration::from_secs(15);
/// With `PAI_FOLLOW_UPS`, how long a conversation goes on in a busy room
/// from the end of the lamp's last words: the product owner's "about 20 s
/// after the lamp answers" (25 Nov 2026), `follows_on::WITHIN_US`.
pub(crate) const FOLLOW_UPS_GOING_ON_FOR: Duration =
    Duration::from_micros(crate::follows_on::WITHIN_US);
/// Held in a busy room: let out only as the conversation going on, and
/// neither a question, nor three words, nor an answer to the lamp's own
/// question ("yes" to "Shall I start it?").
pub(crate) const BUSY_SHORT: &str = "a busy room: a conversation going on carries only a question, three words or more, or an answer to the lamp's own question";
/// Held in a busy room: let out only by someone turned to the lamp, and
/// asking it nothing.
pub(crate) const BUSY_TURNED: &str =
    "a busy room: someone is turned to the lamp, but asks it nothing";

/// Why a line let out in a busy room for `why` is held after all, if it is
/// (#1712, the first builder at 18:57): one let out only as the
/// conversation going on needs to be a question, or three words or more,
/// or an answer to the lamp's own question (`lamp_asked`); one let out only
/// by a face turned to the lamp needs to be a question. A line called by its
/// name, its words, a tap, or said close to the lamp is let out as before,
/// and so is one whose words call the lamp, whatever else let it out: on
/// lamp-4ace on 24 Oct the owner's "Lamp.", answered as a call once no line
/// came after it, was let out as the conversation going on too, and held
/// here as a short line.
fn busy_bar(why: &str, heard: &str, lamp_asked: bool) -> Option<&'static str> {
    if crate::attention::called_by_real_name(heard) {
        return None;
    }
    let question = heard.trim_end().ends_with('?');
    if why == crate::attention::GOING_ON {
        (!(question || heard.split_whitespace().count() >= 3 || lamp_asked)).then_some(BUSY_SHORT)
    } else if why == crate::attention::TURNED {
        (!question).then_some(BUSY_TURNED)
    } else {
        None
    }
}

/// How long before `now_us` words to be played until `until_us` ended, zero
/// while they still play.
fn ended_ago(until_us: Option<u64>, now_us: u64) -> Option<Duration> {
    until_us.map(|until| Duration::from_micros(now_us.saturating_sub(until)))
}

/// How long ago the lamp last said words, counted to their end: the
/// thread's `said_ago` is from when its answer began, `ended_ago` from when
/// the words it sent were played to their end, if it sent any. Nothing
/// when the thread has no words of it, as after it forgot them.
/// The person's last call let out (`Heeding::called_at`), unless a
/// computer's `turn.end` closed the conversation at or after it
/// (`closed_at`, `Thread::close_conversation`): the turn's own call keeps
/// no conversation going past its end.
fn carried_call(called_at: Option<Instant>, closed_at: Option<Instant>) -> Option<Instant> {
    called_at.filter(|at| closed_at.is_none_or(|closed| *at > closed))
}

fn to_the_end(said_ago: Option<Duration>, ended_ago: Option<Duration>) -> Option<Duration> {
    said_ago.map(|ago| ended_ago.map_or(ago, |ended| ended.min(ago)))
}

/// `signs` as the turn is judged with them: in a busy room a conversation
/// goes on only by the thread's window or the person's call
/// (`thread_or_call`), and then only [`BUSY_GOING_ON_FOR`] from the end of
/// the lamp's last words (`said_ago`) or [`CALL_CARRIES_FOR`] from the
/// call (`called_ago`); or, while a skill's yes is awaited after its
/// say-back (`yes_going_on`, #6749 C), the thread's 45 s from that
/// answer's end as played. The quiet room's [`AFTER_THE_LAMPS_WORDS`]
/// ([`going_on_from`]) never counts there: after an answer of 30 s or more
/// it let office talk out in the 15 s after the words (the first builder's
/// agent on #2032, 03:09). When none is going on, the journal says why,
/// without words (#1712, the first builder at 16:16: which of these had
/// held the owner's lines was not told). `going_on_for` is
/// [`BUSY_GOING_ON_FOR`], or [`FOLLOW_UPS_GOING_ON_FOR`] with
/// `PAI_FOLLOW_UPS`.
#[allow(clippy::too_many_arguments)]
fn went_on_told(
    request: u64,
    mut signs: Signs,
    said_ago: Option<Duration>,
    called_ago: Option<Duration>,
    left_alone: Option<usize>,
    (thread_or_call, yes_going_on): (bool, bool),
    ran_for: Duration,
    going_on_for: Duration,
) -> Signs {
    let busy = signs.room == crate::room_told::Room::Busy;
    if busy {
        signs.going_on &= yes_going_on
            || thread_or_call
                && (said_ago.is_some_and(|ago| ago <= going_on_for)
                    || called_ago.is_some_and(|ago| ago <= CALL_CARRIES_FOR));
    }
    if !signs.going_on {
        let ago = |ago: Option<Duration>, what: &str| {
            ago.map_or(format!("it was never {what}"), |ago| {
                format!("it was last {what} {} s ago", ago.as_secs())
            })
        };
        eprintln!(
            "pai-voice second: request {request}: no conversation going on: the line ran {} s, {}, {}{}{}",
            ran_for.as_secs(),
            ago(said_ago, "heard saying words, to their end,"),
            ago(called_ago, "called"),
            left_alone.map_or(String::new(), |left| format!(
                ", {left} lines left alone since it last spoke"
            )),
            if busy {
                format!(
                    ", in a busy room, where it goes on {} s",
                    going_on_for.as_secs()
                )
            } else {
                String::new()
            }
        );
    }
    signs
}

/// How long after the end of the lamp's own words a line is in a
/// conversation going on, whenever its answer began: as long as one may
/// follow on from them ([`crate::follows_on::WITHIN_US`]).
pub(crate) const AFTER_THE_LAMPS_WORDS: Duration =
    Duration::from_micros(crate::follows_on::WITHIN_US);

/// Whether a conversation with the lamp is going on: the thread's, 45 s from
/// an answer's start ([`crate::thread::GOING_ON_FOR`]); or within
/// [`AFTER_THE_LAMPS_WORDS`] of the end of the lamp's words (`said_ago`); or
/// [`CALL_CARRIES_FOR`] from the person's call (`called_ago`). With
/// `PAI_WINDOW_FROM_START=on`, each is measured to when the line began,
/// however long it then went on (`signs_begun`, Migrate's launch finding
/// 2 on #3997); off, to its judging. A story told
/// for 40 s or more outlives the thread's window while it is told: on
/// lamp-4ace on 20 Oct at 01:47 and 01:49, two hand-overs said as stories
/// ended ("Hey Lamp, ask Claude Code to write a two-line poem…", "… ask
/// Codex to write a haiku…") lost "Hey Lamp" to the lamp's own voice and
/// were held as no conversation, "it was last heard saying words, to their
/// end, 0 s ago" (the first builder at 01:50 and 02:04 on #1712).
fn going_on_from(
    said_going_on: bool,
    said_ago: Option<Duration>,
    called_ago: Option<Duration>,
) -> bool {
    said_going_on
        || said_ago.is_some_and(|ago| ago <= AFTER_THE_LAMPS_WORDS)
        || called_ago.is_some_and(|ago| ago <= CALL_CARRIES_FOR)
}

/// Whether the thread's window (`said_going_on`: 45 s from an answer's
/// start, [`crate::thread::GOING_ON_FOR`]) counts for [`going_on_from`].
/// With `PAI_FOLLOW_UPS` (`follow_ups`, the product owner's "about 20 s
/// after the lamp answers", 25 Nov 2026) it counts only where the lamp said
/// no words (`said_ago` unknown) or a skill's yes is awaited
/// (`yes_going_on`, from the end of its say-back, #6749): else a
/// conversation goes on [`AFTER_THE_LAMPS_WORDS`] from the end of the
/// lamp's words, in a room not busy as in a busy one.
fn thread_window_kept(
    follow_ups: bool,
    said_going_on: bool,
    said_ago: Option<Duration>,
    yes_going_on: bool,
) -> bool {
    if follow_ups && said_ago.is_some() {
        yes_going_on
    } else {
        said_going_on
    }
}

/// With `PAI_NAME_OR_FOLLOW_UP`, whether a line begun `began_ago` ago is
/// a follow-up: begun within [`crate::name_or_follow_up::follow_up_for`] of
/// the end of the lamp's own last words (`said_ago`, now) or of a call let
/// out (`called_ago`, now, which carries no longer than the words do), or
/// while they still played, however long the line then went on. Only then
/// does a conversation go on. In a busy room, in the check's `ended`, it
/// alone decides, so [`went_on_told`]'s 15 s doesn't bound it there.
fn follows_up(
    said_ago: Option<Duration>,
    called_ago: Option<Duration>,
    began_ago: Duration,
) -> bool {
    let as_it_began = |ago: Option<Duration>| ago.map(|ago| ago.saturating_sub(began_ago));
    crate::name_or_follow_up::follows_up(as_it_began(said_ago))
        || crate::name_or_follow_up::follows_up(as_it_began(called_ago))
}

/// How long a call let out carries the person's next lines when the lamp
/// has said no word since (`Heeding::called_at`): the owner's lines on
/// lamp-4ace came every 6 s. The lamp's own words carry them for
/// [`crate::thread::GOING_ON_FOR`], as on Live (the first builder at 17:26:
/// noises after a call the lamp never answered were carried and answered).
pub(crate) const CALL_CARRIES_FOR: Duration = Duration::from_secs(15);

/// With `PAI_REMARK_ABOUT_IT`, the longest after the end of the lamp's own
/// last words that lines held in its conversation keep it going on
/// (`Heeding::held_in_conversation_us`), however many are held: twice the
/// thread's own window (#4175, the Reviewer-lead's P2 on #4534).
pub(crate) const HELD_KEEPS_FOR: Duration = Duration::from_secs(90);

/// Lines held in a row before the rule's session is renewed, as Live renews
/// its own after eight unanswered (`provider_worker`).
pub(crate) const RENEW_AFTER_HELD: u32 = 8;
/// At most this often.
pub(crate) const RENEW_AT_MOST_EVERY: Duration = Duration::from_secs(900);

/// The room microphone's rise over its quiet, dB, by when it was sampled.
type Levels = Arc<Mutex<std::collections::VecDeque<(u64, f32)>>>;
/// The eyes' looks of the last 30 s ([`crate::addressed::Looks`]).
type Looked = Arc<Mutex<crate::addressed::Looks>>;

/// Told beside a line the rule let out only as the conversation going on
/// (`attention::Attention::played_on_the_conversation_alone`), with
/// `not_for_me` offered. Gemini Live hears who is talking to whom; this
/// route's model reads one line of words, and on lamp-4ace on 19 Oct it
/// answered colleagues' talk after a named request six times ("Sounds like
/// a big saving."), where Live answered it once (#1712).
pub(crate) const CONVERSATION_ALONE: &str = "(For you to know, not to answer: nobody said your name or turned to you. This reached you only because you were just talking with someone, and people near you may be talking to each other. If it is plainly said to someone else, or a remark to the room, call not_for_me and say nothing. A follow-up to what you were just talking about is for you.)";

/// With `PAI_BUSY_FOLLOW_UP_RENEWS=on`, told in the place of
/// [`CONVERSATION_ALONE`] beside a line let out only as the conversation
/// going on and spoken by the one the lamp was talking with (#7332): told
/// the other note, the owner's follow-ups on lamp-74ff got `not_for_me`.
pub(crate) const FOLLOW_UP_NOTE: &str = "(For you to know, not to answer: nobody said your name this time, but this is the person you were just talking with, speaking again. Take it as a follow-up to your conversation and answer it. Only if it is plainly said to someone else, call not_for_me and say nothing.)";

/// How the rule saw the line at judgment.
struct Seen {
    /// Where the line began, by this process's clock.
    began_us: u64,
    /// Where it ended, by the same clock.
    ended_us: u64,
    room: crate::room_told::Room,
    going_on: bool,
    turned: Option<bool>,
    busy: bool,
    lamp_asked: bool,
    /// The faces the eyes saw speaking through it, with
    /// [`Heeding::seeing_speaking_faces`].
    speakers: crate::speaking_faces::Speakers,
    /// Of those, the ones turned to the lamp.
    turned_speakers: crate::speaking_faces::Speakers,
    heard: String,
    /// Begun with the lamp's name said to a face turned to the lamp, with
    /// the switch ([`named_to_a_face`]).
    named_faced: bool,
    /// Held as another voice than the conversation's (#829), which the
    /// room counts as talk past the lamp.
    other_voice: bool,
    /// Found in the conversation's own voice by the same-voice check.
    same_voice: bool,
    /// Its print's likeness to the conversation's voice, if judged: none
    /// begun over the lamp's voice or too short for a print.
    likeness: Option<f32>,
}

/// Words that ask the lamp to remember or forget something: with the
/// schedule's words, a line let out only as the conversation going on is
/// then not told it may be people's talk (`Heeding::asks_its_work`).
const MEMORY_WORDS: [&str; 2] = ["remember", "forget"];

/// Seeing someone speak (`PAI_SECOND_SPEAKING_FACE`, `speaking`) for
/// `engine`, each line scoped by sight (#3437): the policy is
/// installed whether or not the eyes' reader starts, so with no reader no
/// face is seen and every line is the room's (reviewer-two's P2 on #3437).
/// The eyes and their reader, when it started.
pub(super) fn see_who_speaks(
    mut engine: Engine,
    known: Option<&std::path::PathBuf>,
    root: Option<&std::path::Path>,
    speaking: bool,
) -> (
    Engine,
    Option<Arc<crate::speaking_faces::SpeakingFaces>>,
    Option<crate::speaking_faces::Reader>,
) {
    // A line is a known person's only when their own face was seen
    // speaking it, else the room's.
    let seen = speaking;
    engine = engine.scoping_by_sight(seen);
    // A line narrowed for want of a face seen speaking it is still named for
    // its reply when their own face was the one face in view, the mouth not
    // read (the memory owner's call of 5 Nov), beside the scoping by sight.
    engine = engine.naming_by_one_face(seen);
    match (known, root) {
        (Some(known), Some(root)) if speaking => {
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let reader = crate::speaking_faces::read_from(eyes.clone(), root);
            if reader.is_some() {
                engine = engine.seeing_who_speaks(eyes.clone(), known.clone());
                return (engine, Some(eyes), reader);
            }
            (engine, None, None)
        }
        _ => (engine, None, None),
    }
}

/// The rule's hook for each spoken line's sound ([`Engine::hearing`]), when
/// it needs one: for the same-voice check (`voice_judged`), or to know which
/// line began over the lamp's answer (spoken stops or declined lines).
/// With neither, but the prints made for the linked services
/// (`for_services`), a hook that feeds only those
/// ([`Heeding::hear_for_services`]), so no rule reads what it would not
/// have without a model. None of the three, none.
fn hearing_hook(
    heeding: &Arc<Mutex<Heeding>>,
    voice_judged: bool,
    over_the_lamp: bool,
    for_services: bool,
) -> Option<crate::second_provider::Hearing> {
    if !voice_judged && !over_the_lamp && for_services {
        let heeding = heeding.clone();
        let hook: crate::second_provider::Hearing = Arc::new(move |request, heard| {
            if let Ok(mut heeding) = heeding.lock() {
                heeding.hear_for_services(request, heard);
            }
        });
        return Some(hook);
    }
    (voice_judged || over_the_lamp).then(|| {
        let heeding = heeding.clone();
        let hook: crate::second_provider::Hearing = Arc::new(move |request, heard| {
            if let Ok(mut heeding) = heeding.lock() {
                heeding.hear(request, heard);
            }
        });
        hook
    })
}

/// What the bus and the thread say as a spoken turn is judged.
#[derive(Clone)]
pub(crate) struct Signs {
    pub room: crate::room_told::Room,
    pub going_on: bool,
    pub lamp_asked: bool,
    pub turned: Option<bool>,
    /// The name's hearings: when each began, by this process's clock, and
    /// its score.
    pub names: Vec<(u64, f32)>,
    /// The room microphone rose [`crate::attention::NEAR_RISE_DB`] or more
    /// over its quiet during the line.
    pub near: bool,
    /// The request this one goes on from, the same utterance after the lamp
    /// ended it early (`ProviderInput::Start::continues`,
    /// `PAI_CUT_KEEPS_NAME=on`): the one begun just before, same session.
    pub continues_from: Option<u64>,
    /// How long the line's sound began before its usual start by the soft
    /// start's lead (`ProviderInput::Start::soft_lead_us`), when its window
    /// begins with its own first sound; 0 otherwise (#4226).
    pub soft_lead_us: u64,
}

/// The lines judged lately whose sound a later-come hearing of the name is
/// laid against (`PAI_NAME_STAYS_IN_ITS_LINE`): a hearing counts for a
/// line at most [`crate::attention::NAME_BEFORE_US`] before it begins, which
/// three short lines can fill.
const SAID_KEPT: usize = 4;

/// Hearings of the name read in one turn's judgement; more wait for the next.
const NAMES_READ: usize = 64;
/// `PAI_NAME_WORDS_SHADOW`: a near hearing counts for a line's first word from
/// this long before the line's first sound, which holds the sound read
/// before the line was taken ([`Heeding::near_name_within`]).
const NEAR_BEFORE_US: u64 = 300_000;
/// `PAI_NAME_SIGN_TIED` ([`near_at_a_hearing`]): the room microphone's rise
/// counts for a hearing of the name from this long before the hearing
/// began, which pai-name dates as the name ends ("Hey Lamp, …" heard about
/// 1.06 s after it was played on lamp-4ace, `attention::NAME_AT_THE_START_US`).
// ponytail: from the one played greeting the line's start is set from; set
// again from the journal once tied lines are read on a lamp.
const NEAR_BEFORE_THE_HEARING_US: u64 = 1_500_000;
/// And to this long after the hearing began: a level is read every
/// [`LEVEL_EVERY`].
const NEAR_AFTER_THE_HEARING_US: u64 = 300_000;

/// `PAI_NAME_SIGN_TIED` (#8092): whether the room microphone rose
/// [`crate::attention::near_rise_db`] or more over its quiet while a
/// hearing of the name of [`crate::attention::NEAR_SCORE`] or more, one
/// that counts for the line in `began..=ended`, was said
/// ([`NEAR_BEFORE_THE_HEARING_US`], [`NEAR_AFTER_THE_HEARING_US`]). On
/// lamp-74ff (build 14967) a 21 s line's hearing 15 s in counted by a rise
/// anywhere in the line. No levels: no.
fn near_at_a_hearing(
    levels: Option<&Levels>,
    names: &[(u64, f32)],
    (began, ended): (u64, u64),
) -> bool {
    let Some(levels) = levels.and_then(|levels| levels.lock().ok()) else {
        return false;
    };
    let bar = crate::attention::near_rise_db();
    names
        .iter()
        .filter(|(at, score)| {
            *score >= crate::attention::NEAR_SCORE
                && crate::attention::hearing_counts_for_line(*at, began, ended)
        })
        .any(|(at, _)| {
            let from = at.saturating_sub(NEAR_BEFORE_THE_HEARING_US);
            let until = at.saturating_add(NEAR_AFTER_THE_HEARING_US);
            levels
                .iter()
                .any(|(level_at, rise)| (from..=until).contains(level_at) && *rise >= bar)
        })
}

/// Near hearings are kept this long, and at most this many.
const NEAR_KEPT_US: u64 = 30_000_000;
const NEAR_HEARINGS_KEPT: usize = 32;
/// The room microphone's level is sampled this often, as the Live worker does.
const LEVEL_EVERY: Duration = Duration::from_millis(100);
/// A level older than this is let go: longer than a line replayed to this
/// route takes to be heard.
const LEVELS_KEPT_US: u64 = 30_000_000;
/// `PAI_FIRST_SECONDS_QUIET` ([`Heeding::ears_show_quiet`]): the ears'
/// quiet over which a room is a loud one, whatever its stream does, in
/// dBFS. Each lamp's quiet sits where its capture level puts it (lamp-4ace
/// -51.5, lamp-c0a4 -45 on 27 Oct, lamp-75c9 at an unpinned level -37.6), so
/// only a quiet louder than any of them decides alone. A first choice.
const LOUD_ROOM_FLOOR_DB: f32 = -30.0;
/// The most the room microphone may rise over its own quiet outside the
/// lines said for the room to be quiet, in dB: lamp-c0a4's quiet room read
/// within 2 dB of it, colleagues talking across lamp-4ace's office rose 2
/// to 8 dB (docs/ears.md). A first choice.
const FIRST_SECONDS_RISE_DB: f32 = 6.0;
/// At least this many of the ears' 100 ms readings outside the lines, a
/// second's worth, before the stream shows anything.
const FIRST_SECONDS_READINGS: usize = 10;
/// `PAI_FIRST_SECONDS_QUIET`: the fewest words of a held line that keep the
/// first seconds' join off ([`Heeding::heed`]): one word is a hum, a
/// sound's misheard word or the lamp's own "hm?" heard back, never a
/// request someone else made.
const HELD_LINE_WORDS: usize = 2;
/// A line's own sound, for the stream: from this long before its first
/// sound to this long after its end.
const SAID_BEFORE_US: u64 = 300_000;
const SAID_AFTER_US: u64 = 700_000;
/// Pieces of the lamp's answer this close make one stretch played
/// ([`Heeding::played_over`]).
const PLAYED_JOINS_US: u64 = 200_000;

impl Heeding {
    pub(crate) fn new(
        strict: bool,
        name_in_passing_ignored: bool,
        bus_root: Option<&Path>,
        thread: Option<PathBuf>,
    ) -> Self {
        let mut attention = crate::attention::Attention::default();
        attention.ignore_name_in_passing(name_in_passing_ignored);
        // Deepgram's "Lynn" and "Lin" for "Lamp" call it here, never on Live.
        attention.count_stand_alone_ins(true);
        let bus = bus_root.and_then(|root| {
            let bus = pai_bus::Bus::new(root).ok()?;
            let names = bus
                .subscribe_typed(
                    pai_msgs::NameHeard::TOPIC,
                    "second",
                    pai_msgs::NameHeard::TYPE,
                )
                .inspect_err(|why| {
                    eprintln!(
                        "pai-voice second: the lamp's name cannot be taken from the bus, so whom it answers goes without it: {why}"
                    );
                })
                .ok()?;
            Some((bus, names))
        });
        Self {
            attention,
            strict,
            night: crate::local_time::night_here,
            bus,
            taps: None,
            thread,
            levels: None,
            levels_looks: Arc::default(),
            near_sign: false,
            addressed: None,
            judged: None,
            keeps_room: false,
            name_note: None,
            noted: None,
            fired: None,
            led: None,
            alone: None,
            after_news: None,
            unasked: None,
            same_caller: None,
            busy: None,
            others_may_talk: std::collections::VecDeque::new(),
            by_name: None,
            session: 1,
            session_for: None,
            held_run: 0,
            renewed_at: None,
            called_at: None,
            said_until_us: None,
            eyes: None,
            caller_faces: Vec::new(),
            spoken_stops: false,
            going_on_same_one: false,
            turned_away: false,
            began_over: None,
            began_just_after: None,
            voices: None,
            for_services: None,
            services_linked: None,
            join_reads_services_prints: false,
            join_prints_only: false,
            gate_prints_only: false,
            voice_ends_going_on: false,
            named_always: false,
            named_faced: None,
            looks_read: crate::speaking_faces::Reading::default(),
            chain: Vec::new(),
            said_until_free_us: None,
            said_by: std::collections::VecDeque::new(),
            remark_about_it: false,
            remarked: None,
            after_remark: false,
            held_in_conversation_us: None,
            said_to_me: false,
            said_to_me_name_in_line: false,
            asked_looks: false,
            asked_line_after: None,
            follow_ups: false,
            follow_ups_after_the_answer: false,
            asked_first: None,
            name_or_follow_up: false,
            simple_call: false,
            settled: None,
            name_words_shadow: false,
            name_rule: None,
            name_words_last: None,
            #[cfg(test)]
            name_words_near: None,
            name_stays: false,
            from_start: false,
            follow_up_renews: false,
            no_face_renews: false,
            short_replies_carry: false,
            no_look_answer: None,
            look_free_used: false,
            follow_up_line: None,
            call_renewed_at: None,
            last_speakers: None,
            said_lately: std::collections::VecDeque::new(),
            spoke: std::collections::VecDeque::new(),
            called_lately: std::collections::VecDeque::new(),
            near: None,
            rooms: None,
            in_view: None,
            another_person: None,
            second_voice_at: None,
            another_voice: None,
            first_seconds_quiet: false,
            another_since_start: false,
            held_since_start: false,
            said: std::collections::VecDeque::new(),
            played: std::collections::VecDeque::new(),
            decline_silent: false,
            before_let_out: None,
            going_on_unseen: None,
        }
    }

    /// `PAI_DECLINE_SILENT=on` (#3945): a line the model declines is no
    /// conversation with the lamp. What its let-out began (its call's
    /// [`CALL_CARRIES_FOR`], the chain ended) is undone, and any words of its
    /// answer told keep nothing going ([`Self::lamp_did`]).
    #[cfg(test)]
    pub(crate) fn declining_silently(&mut self) {
        self.decline_silent = true;
    }

    /// The same caller (#9697 goal 2), with the one simple rule: a line let
    /// out only as begun within 20 s of the lamp's words
    /// ([`SIMPLE_GOING_ON`]) keeps its verdict, and
    /// each such line gets a counts line
    /// ([`crate::second_provider::same_caller`]).
    pub(crate) fn checking_the_caller(&mut self) {
        self.same_caller = Some(crate::second_provider::same_caller::Gate::default());
    }

    /// The line `request`'s likeness to its caller, read from the prints
    /// every line is fed to ([`Self::kept_voices`]), without using up its
    /// one judgement or changing what any rule reads.
    fn caller_of(&mut self, request: u64) -> crate::second_provider::same_caller::Caller {
        use crate::second_provider::same_caller::Caller;
        let Some(voices) = self.kept_voices() else {
            return Caller::NoPrints;
        };
        if let Some(like) = voices.like_asker(request).filter(|like| like.is_finite()) {
            return Caller::Like(like.clamp(-1.0, 1.0));
        }
        if voices.print_coming(request) {
            Caller::Coming
        } else if voices.printed(request) {
            Caller::NoCaller
        } else {
            Caller::NoPrint
        }
    }

    /// With [`Self::checking_the_caller`].
    pub(crate) fn gates_by_caller(&self) -> bool {
        self.same_caller.is_some()
    }

    /// A line's speech, by the coordinator's detector
    /// (`ProviderInput::Voiced`).
    pub(crate) fn line_voiced(
        &mut self,
        request: u64,
        voiced: crate::second_provider::same_caller::Voiced,
    ) {
        if let Some(gate) = self.same_caller.as_mut() {
            gate.voiced(request, voiced);
        }
    }

    /// With [`Self::checking_the_caller`], the lamp's own motion and
    /// sound are read from the bus at `root` from now on.
    pub(crate) fn read_own_acts(&mut self, root: &Path) {
        if let Some(gate) = self.same_caller.as_mut() {
            gate.read_own_acts(root);
        }
    }

    /// `PAI_JOIN_CUT_WORDS`: how the room was as each line was judged is
    /// kept (the faces in the eyes' newest look, a busy room), and another
    /// person heard or seen speaking in the conversation, so that a line
    /// let out may be joined with the one it cut short on no sign of a
    /// second person ([`Self::same_speaker`]).
    pub(crate) fn keeping_line_rooms(&mut self) {
        self.rooms = Some(std::collections::VecDeque::new());
    }

    /// Whether [`Self::keeping_line_rooms`] was asked, so
    /// [`Self::another_person`] is kept for each line judged.
    pub(crate) fn keeps_line_rooms_now(&self) -> bool {
        self.rooms.is_some()
    }

    /// Whether another person heard or seen speaking in the conversation is
    /// recorded ([`Self::keeping_line_rooms`]) and told to the flag of
    /// [`Self::telling_another_voice`]: without both, that flag never
    /// shows another voice, so it shows no one voice either
    /// (`PAI_PERSON_SCOPE_ONE_FACE`).
    pub(crate) fn records_another_person(&self) -> bool {
        self.rooms.is_some() && self.another_voice.is_some()
    }

    /// `PAI_FIRST_SECONDS_QUIET` (#3711): a line kept for a join
    /// ([`Self::keep_line_room`]) in a room the route keeps itself, unknown
    /// only for want of history right after a start
    /// ([`crate::room_told::RoomTold::unknown_for_want_of_history`]), is kept
    /// as said in a quiet room when the ears' own stream shows one
    /// ([`Self::ears_show_quiet`]), no other person was heard or seen
    /// speaking in any line since the start, and the rule held no line since
    /// the start. With no voice check (`PAI_SAME_VOICE_MODEL` unset) a
    /// line in another voice with no face seen speaking it shows no other
    /// person; held as said to nobody, it is no talk left alone for the room
    /// told either (`RoomTold::held`), so the hold itself keeps the join off
    /// (#3801's P3), when its words could be a request ([`HELD_LINE_WORDS`]).
    /// Never cleared while the room is unknown for want of history: one such
    /// line turns the join off for the rest of it. On lamp-4ace on 26 Oct, a bare
    /// "Lamp.", a pause, then the request, the first line after a start
    /// with nobody in view, was held and had to be said twice: no eyes and
    /// an unknown room never joined. Only the join reads it: the rule's
    /// verdicts and the room told are as before.
    pub(crate) fn showing_the_first_seconds_quiet(&mut self) {
        self.first_seconds_quiet = true;
    }

    /// `request` was said over `window`, for the ears' stream
    /// ([`Self::ears_show_quiet`]), with `PAI_FIRST_SECONDS_QUIET`.
    fn said_over(&mut self, request: u64, window: (u64, u64)) {
        if !self.first_seconds_quiet {
            return;
        }
        // Told again as it is judged: the newer window replaces the older.
        if let Some(at) = self.said.iter().position(|(of, _)| *of == request) {
            self.said.remove(at);
        }
        if self.said.len() == SPOKE_KEPT {
            self.said.pop_front();
        }
        self.said.push_back((request, window));
    }

    /// Every line the listener opened, told as it ends
    /// (`Engine::telling_lines_heard`), its words none, a hum or a sound
    /// included: its sound is no one talking between the lines, so the
    /// ears' stream is read outside it ([`Self::ears_show_quiet`]). On
    /// lamp-c0a4 on 27 Oct (run 1 on #3864), a head tap's "hm?" heard back
    /// as a line of no words, never judged, rose in the stream before the
    /// name and held the join.
    pub(crate) fn line_heard(&mut self, request: u64, window: (u64, u64)) {
        self.said_over(request, window);
    }

    /// The lamp's own answer played over `window`, by the lamp's clock
    /// ([`crate::second_provider::Did::Said`]), with
    /// `PAI_FIRST_SECONDS_QUIET`: the ears' stream is read outside it and
    /// [`SAID_AFTER_US`] after it, its tail in the room. Pieces that run on
    /// make one stretch.
    fn played_over(&mut self, (began, ended): (u64, u64)) {
        if !self.first_seconds_quiet || ended <= began {
            return;
        }
        if let Some(last) = self.played.back_mut()
            && began <= last.1.saturating_add(PLAYED_JOINS_US)
        {
            last.1 = last.1.max(ended);
            return;
        }
        if self.played.len() == SPOKE_KEPT {
            self.played.pop_front();
        }
        self.played.push_back((began, ended));
    }

    /// Whether the ears show a quiet room up to `request`'s end, by their
    /// own stream rather than one level for every lamp: the readings kept
    /// ([`Self::hear_levels`], the last 30 s) outside the lines said (every
    /// line heard, words or none, [`Self::line_heard`]) and the lamp's own
    /// answers played ([`Self::played_over`]), at
    /// least [`FIRST_SECONDS_READINGS`] of them, all under
    /// [`FIRST_SECONDS_RISE_DB`] over the room's own quiet, and that quiet
    /// (`ears/level`'s, fresh within a second) under a loud room's
    /// ([`LOUD_ROOM_FLOOR_DB`]). The quiet and the most it rose; none
    /// without the bus, a fresh quiet, `request`'s window or enough
    /// readings.
    fn ears_show_quiet(&self, request: u64) -> Option<(f32, f32)> {
        let (bus, _) = self.bus.as_ref()?;
        let message = bus.latest(pai_msgs::RoomSound::TOPIC).ok()??;
        if unix_ms(SystemTime::now()).saturating_sub(message.header.at_unix_ms) >= 1_000 {
            return None;
        }
        let floor = message
            .parse::<pai_msgs::RoomSound>()
            .ok()?
            .floor_db
            .filter(|floor| *floor <= LOUD_ROOM_FLOOR_DB)?;
        let (_, (_, ended)) = self.said.iter().rev().find(|(of, _)| *of == request)?;
        let until = ended.saturating_add(SAID_AFTER_US);
        let levels = self.levels.as_ref()?.lock().ok()?;
        let outside: Vec<f32> = levels
            .iter()
            .filter(|(at, _)| {
                *at <= until
                    && !self.said.iter().any(|(_, (began, ended))| {
                        (began.saturating_sub(SAID_BEFORE_US)..=ended.saturating_add(SAID_AFTER_US))
                            .contains(at)
                    })
                    && !self.played.iter().any(|(began, ended)| {
                        (*began..=ended.saturating_add(SAID_AFTER_US)).contains(at)
                    })
            })
            .map(|(_, rise)| *rise)
            .collect();
        if outside.len() < FIRST_SECONDS_READINGS {
            return None;
        }
        let most = outside.into_iter().reduce(f32::max)?;
        (most < FIRST_SECONDS_RISE_DB).then_some((floor, most))
    }

    /// A line that begins with the lamp's name, said to a face turned to the
    /// lamp, is answered in a busy room (`PAI_NAMED_ALWAYS=on`, #2191): the
    /// strict busy rule's and `busy_bar`'s holds are not kept for it
    /// ([`NAMED_TO_A_FACE`]), and the model's `not_for_me` on it is not
    /// taken ([`Self::named_to_a_face`]).
    pub(crate) fn always_answering_named(&mut self) {
        self.named_always = true;
    }

    /// Whether `request`, heard as `heard`, is tied to the lamp by its
    /// words: it asks for the lamp's own work
    /// ([`Self::asks_its_work`]), or [`crate::untied_going_on::tied`] to
    /// the newest exchange whose answer is not in `chain`. The lamp's
    /// question, its name, a face and a near voice are read by the rule:
    /// a line showing any is never let out only as the conversation going
    /// on.
    fn tied_to_the_lamp(&self, request: u64, heard: &str) -> bool {
        if self.asks_its_work(request) {
            return true;
        }
        let said = crate::thread::current(self.thread.as_deref(), |thread| {
            thread.said_last_but(request, &self.chain)
        })
        .flatten();
        let said: Vec<&str> = said
            .as_ref()
            .map(|(person, lamp)| vec![person.as_str(), lamp.as_str()])
            .unwrap_or_default();
        crate::untied_going_on::tied(heard, &said)
    }

    /// In a busy room, a remark about the lamp is held, and an answer let
    /// out for the name in the room's sound alone opens no conversation
    /// (`PAI_REMARK_ABOUT_IT=on`, [`crate::remark_about_it`]).
    #[cfg(test)]
    pub(crate) fn holding_remarks_about_it(&mut self) {
        self.remark_about_it = true;
    }

    /// A line not said to the lamp ([`crate::said_to_me::judge`]) has no
    /// face and no conversation as its sign (`PAI_SAID_TO_ME=on`,
    /// [`Self::not_said_to_me`]).
    pub(crate) fn hearing_only_said_to_me(&mut self) {
        self.said_to_me = true;
    }

    /// The detector and an explicit opening greeting are independent
    /// ways to start a call. A face alone cannot start one.
    pub(crate) fn taking_simple_calls(&mut self) {
        self.simple_call = true;
        self.attention.only_hey_lamp(true);
    }

    /// With [`Self::taking_simple_calls`]: which lines are answered is
    /// `pai-call`'s to say ([`crate::settled`]).
    pub(crate) fn following_pai_call(&mut self, settled: Arc<crate::settled::Settled>) {
        self.settled = Some(settled);
    }

    /// `PAI_NAME_WORDS_SHADOW=on`, with [`Self::taking_simple_calls`]: for
    /// each line the one rule judges, pai-name's hearing at its start is
    /// put beside what its words began with, in the journal, as counts
    /// ([`crate::second_provider::name_words`], #9697). A shadow: the
    /// verdict stands and no word is written. It reads `name/near`
    /// ([`Self::hearing_near`]); whether that can be read.
    pub(crate) fn shadowing_name_words(&mut self) -> bool {
        self.name_words_shadow = true;
        self.hearing_near()
    }

    /// `PAI_NAME_WORDS=on` (#9697), only with [`Self::taking_simple_calls`]:
    /// which hearing of the name is a call is `rule`'s ruling on each line,
    /// by pai-name's steps in the line's window and what the speech to
    /// text wrote ([`crate::second_provider::name_rule`]): a hearing at
    /// pai-name's own bar that passes none of its paths is no call, and
    /// one under it that passes one is.
    #[cfg(test)]
    pub(crate) fn ruling_by_name_words(
        &mut self,
        rule: Arc<crate::second_provider::name_ruler::Ruler>,
    ) {
        self.name_rule = Some(rule);
    }

    /// With [`Self::taking_simple_calls`], the verdict on a line begun at
    /// `began_us`: let out when it calls the lamp (pai-name heard the name
    /// at its start, explicit greeting, tap, or a computer turn within 8 s of its
    /// `turn.start`), is the lamp's own turn, or begins within
    /// [`crate::follows_on::WITHIN_US`]
    /// (20 s) of the end of the lamp's last words, measured to its start, as
    /// every answer's words move it on, and the route's fixed lines' (a
    /// stop's "Okay, I'll stop there."); held otherwise, and never answered.
    /// A stop keeps the window, the lamp's words ended where it cut them
    /// ([`crate::second_provider::Did::Stopped`]).
    ///
    /// A line with no words in it (a sound, a cough, room noise) is never
    /// answered, but as a call; and a line begun within
    /// [`CALL_CARRIES_FOR`] (15 s) of a call let out (`called_at`) is the
    /// call's ("Hey Lamp, what's the weather" … "in Hanoi"), whatever the
    /// lamp said since: an answer doesn't clear it, only a stop or a new
    /// call moves it.
    fn simple_verdict(
        attention: &crate::attention::Attention,
        said_until_us: Option<u64>,
        called_at: Option<Instant>,
        began_us: u64,
        heard: &str,
    ) -> crate::attention::Verdict {
        use crate::attention::Verdict;
        let after_the_call = Self::after_the_call(called_at, began_us);
        if attention.judged_own() {
            Verdict::Play("the lamp began this turn itself")
        } else if attention.simple_called(heard) {
            Verdict::Play(SIMPLE_CALLED)
        } else if !heard.chars().any(char::is_alphanumeric) {
            Verdict::Hold(crate::second_provider::SIMPLE_NO_WORDS)
        } else if crate::follows_on::due(true, false, said_until_us, began_us) {
            Verdict::Play(SIMPLE_GOING_ON)
        } else if after_the_call {
            Verdict::Play(SIMPLE_AFTER_THE_CALL)
        } else {
            Verdict::Hold(crate::second_provider::SIMPLE_HELD)
        }
    }

    /// Whether a line begun at `began_us` began within [`CALL_CARRIES_FOR`]
    /// of a call let out at `called_at`.
    fn after_the_call(called_at: Option<Instant>, began_us: u64) -> bool {
        called_at.is_some_and(|at| {
            let ago_us = u64::try_from(at.elapsed().as_micros()).unwrap_or(u64::MAX);
            let called_us = monotonic_us().saturating_sub(ago_us);
            let carries_us = u64::try_from(CALL_CARRIES_FOR.as_micros()).unwrap_or(u64::MAX);
            began_us.saturating_sub(called_us) <= carries_us
        })
    }

    /// With [`Self::hearing_only_said_to_me`], a line is named for
    /// [`crate::said_to_me::judge`] only by a hearing that counts for its own
    /// sound ([`crate::attention::hearing_counts_for_line`]), never by an
    /// older one drained with it (`PAI_SAID_TO_ME_NAME_IN_LINE=on`, #8384).
    pub(crate) fn naming_only_in_the_line(&mut self) {
        self.said_to_me_name_in_line = true;
    }

    /// With `PAI_SAID_TO_ME`, the lamp's question lets a line in the window
    /// skip its pose only when the line is the first after the lamp's words
    /// and begun within `follows_on::WITHIN_US` of their end
    /// (`PAI_ASKED_LOOKS=on`, #8395).
    #[cfg(test)]
    pub(crate) fn letting_only_the_first_answer_skip_its_look(&mut self) {
        self.asked_looks = true;
    }

    /// With `PAI_SAID_TO_ME`, a line in a conversation's window is said to
    /// the lamp, looking or not, unless another voice than the
    /// conversation's said it ([`crate::said_to_me::Said::FollowUp`]): no
    /// camera sign holds it alone. And in a busy room a conversation goes on
    /// [`FOLLOW_UPS_GOING_ON_FOR`] from the end of the lamp's words
    /// (`PAI_FOLLOW_UPS=on`, the product owner's rules, 25 Nov 2026).
    pub(crate) fn taking_follow_ups(&mut self) {
        self.follow_ups = true;
    }

    /// With [`Self::taking_follow_ups`], only lines begun after the lamp's
    /// answer are follow-ups: one begun over it takes no follow-up pass and
    /// is judged as before (`PAI_FOLLOW_UPS_AFTER_THE_ANSWER=on`,
    /// [`crate::said_to_me::FOLLOW_UPS_AFTER_THE_ANSWER`]).
    pub(crate) fn taking_follow_ups_after_the_answer_only(&mut self) {
        self.follow_ups_after_the_answer = true;
    }

    /// Whether `request` began over the lamp's answer and so, with
    /// [`Self::taking_follow_ups_after_the_answer_only`], takes no
    /// follow-up pass.
    fn over_the_answer_no_follow_up(&self, request: u64) -> bool {
        self.follow_ups && self.follow_ups_after_the_answer && self.began_over == Some(request)
    }

    /// How long a conversation goes on in a busy room from the end of the
    /// lamp's last words: [`FOLLOW_UPS_GOING_ON_FOR`] with
    /// [`Self::taking_follow_ups`], else [`BUSY_GOING_ON_FOR`].
    fn busy_going_on_for(&self) -> Duration {
        if self.follow_ups {
            FOLLOW_UPS_GOING_ON_FOR
        } else {
            BUSY_GOING_ON_FOR
        }
    }

    /// With people talking at a desk, a line is the lamp's by its name, a
    /// tap, its words calling it, or a follow-up said soon after it spoke
    /// (`PAI_NAME_OR_FOLLOW_UP=on`, [`crate::name_or_follow_up`]): in a busy
    /// room a face turned to the lamp lets no line out alone, nor makes a
    /// call that carries the next lines
    /// ([`crate::attention::Attention::face_shows`]); and a conversation goes
    /// on only for a line begun within
    /// [`crate::name_or_follow_up::follow_up_for`] of the end of the lamp's
    /// own last words, or of a call let out ([`follows_up`]). Two faces in
    /// view make the room busy ([`Self::signs_begun`]).
    pub(crate) fn needing_name_or_follow_up(&mut self) {
        self.name_or_follow_up = true;
        self.attention.need_name_or_follow_up(true);
    }

    /// From now on, a hearing of the lamp's name that began inside the
    /// sound of a line judged lately, before the line in hand began, is that
    /// line's, and is not among the line in hand's signs ([`Self::heed_signs`]):
    /// not its name heard, its name's note, nor its name said to a face. A
    /// line going on from the one before keeps it, so does the line after one
    /// whose words called the lamp by name ("Lamp."), and so does a hearing
    /// at the line before's start ([`crate::attention::NAME_AT_THE_START_US`]),
    /// a call however its words were written; a hearing in its own window is
    /// its own. `pai-name` tells a hearing once its score falls,
    /// up to 0.8 s after it began, so one from a line's last words can come
    /// after that line is judged. On lamp-4ace on 2026-10-26 at 06:21 (build
    /// 6919, the busy scene played) a hearing at 0.92 in "Can you pass me
    /// the charger? The white one.", which has no name in it, counted for
    /// "Here you go. Is your phone dying again?", begun 0.7 s after it, and
    /// that was answered (`PAI_NAME_STAYS_IN_ITS_LINE=on`).
    pub(crate) fn keeping_the_name_in_its_line(&mut self) {
        self.name_stays = true;
        self.attention.keep_the_name_in_its_line(true);
    }

    /// The conversation's windows measured to when a line began, not to its
    /// judging after it ended (`signs_begun`, #4594): a follow-up begun 9 s
    /// after the lamp's words and spoken for 13 s goes on
    /// (`PAI_WINDOW_FROM_START=on`).
    pub(crate) fn measuring_windows_from_start(&mut self) {
        self.from_start = true;
    }

    /// `PAI_BUSY_FOLLOW_UP_RENEWS=on` (#7332): inside a live back-and-forth
    /// the doubt goes to the person.
    pub(crate) fn renewing_busy_follow_ups(&mut self) {
        self.follow_up_renews = true;
    }

    /// `PAI_BUSY_NO_FACE_RENEWS=on` (#7332): with
    /// [`Self::renewing_busy_follow_ups`], a follow-up no face was seen
    /// speaking renews the call too, and is carried by it.
    pub(crate) fn renewing_no_face_follow_ups(&mut self) {
        self.no_face_renews = true;
    }

    /// Short replies carry (#8772): in a conversation a reply of a
    /// word or two carries as any line does ([`lone_words_held`]).
    pub(crate) fn carrying_short_replies(&mut self) {
        self.short_replies_carry = true;
    }

    /// The call a line said in `window` goes on from: the person's last
    /// call let out, or with `PAI_BUSY_FOLLOW_UP_RENEWS` the caller's
    /// follow-up since (`call_renewed_at`), for a line the caller's face alone
    /// was seen speaking, or with `PAI_BUSY_NO_FACE_RENEWS` no face
    /// (`renews_for_the_caller`). Anyone else's line is judged by the call alone, as
    /// without the switch (the Reviewer-lead's P2 on #7349: a colleague's
    /// line 20 s after the call was let out by the owner's renewal, #7297).
    fn call_for(&self, request: u64, (began, ended): (u64, u64)) -> Option<Instant> {
        let Some(renewed) = self
            .call_renewed_at
            .filter(|at| self.called_at.is_none_or(|called| *at > called))
        else {
            return self.called_at;
        };
        let (speakers, _) = speakers_between(self.eyes.as_ref(), self.looks_read, began, ended);
        if renews_for_the_caller(&speakers, &self.caller_faces, self.no_face_renews) {
            Some(renewed)
        } else {
            eprintln!(
                "pai-voice second: request {request}: another face seen speaking: the call renewed by the caller's follow-up carries it not (PAI_BUSY_FOLLOW_UP_RENEWS)"
            );
            self.called_at
        }
    }

    /// With [`Self::needing_name_or_follow_up`], whether the line in hand,
    /// by when its window began ([`crate::attention::Attention::window`]),
    /// follows up the lamp's words, its answers to `chain` left out as
    /// [`Self::voice_going_on`] leaves them, or its call; without it,
    /// always.
    fn follows_up_from_its_start(&self) -> bool {
        if !self.name_or_follow_up {
            return true;
        }
        let now_us = monotonic_us();
        let began_ago = self
            .attention
            .window()
            .map_or(Duration::ZERO, |(began, _)| {
                Duration::from_micros(now_us.saturating_sub(began))
            });
        let (said_ago, closed_at) = crate::thread::current(self.thread.as_deref(), |thread| {
            (
                thread.said_last_ago_but(Instant::now(), &self.chain),
                thread.closed_at(),
            )
        })
        .unwrap_or_default();
        let until_us = if self.chain.is_empty() {
            self.said_until_us
        } else {
            self.said_until_free_us
        };
        follows_up(
            to_the_end(said_ago, ended_ago(until_us, now_us)),
            carried_call(self.called_at, closed_at).map(|at| at.elapsed()),
            began_ago,
        )
    }

    /// Whether one person said `cut`, a line cut short before any of its
    /// answer was heard, and `request`, the line that cut it
    /// (`PAI_JOIN_CUT_WORDS`, `Engine::joining_cut_words`):
    /// - the eyes first: more than one face seen speaking either line, or
    ///   each line's face another, is two people, whatever the voices say;
    /// - their prints, when both have come: under
    ///   [`crate::same_voice::DIFFERENT_BELOW`] two people, whatever the eyes
    ///   saw; at or over [`crate::same_voice::SAME_FROM`] the same one;
    /// - else the eyes: one face, the same passing id, seen speaking each
    ///   line and no other face speaking either;
    /// - else no sign of a second person ([`Self::no_second_person`]),
    ///   which joins only a line let out ([`Joined::NoSecond`]);
    /// - a print still to come (said with the lamp quiet, long enough to
    ///   know) is waited for, with what is known without it for when the
    ///   wait is over.
    ///
    /// Otherwise two people, or nothing to tell: the cut words go, as
    /// without it.
    pub(crate) fn same_speaker(&mut self, cut: u64, request: u64) -> Joined {
        let spoke = |of: u64| {
            self.spoke
                .iter()
                .rev()
                .find(|(line, _)| *line == of)
                .map(|(_, faces)| faces.clone())
        };
        let (cut_faces, faces) = (spoke(cut), spoke(request));
        // Two people seen, whatever the voices say: more than one face
        // speaking a line, or each line's face another (the review of #2620:
        // a voice at 0.70 is 0.01 over the office set's highest two-person
        // pair, and a family's voices may be closer).
        // Each side on its own: two faces on either line are two people even
        // when the other line's record is gone, a camera change having
        // cleared it while the prints stayed (the Reviewer on #2657). Only
        // comparing one face with the other needs both.
        let several = |seen: &Option<Vec<String>>| seen.as_ref().is_some_and(|seen| seen.len() > 1);
        let another = match (&cut_faces, &faces) {
            (Some(a), Some(b)) => !a.is_empty() && !b.is_empty() && a != b,
            _ => false,
        };
        if several(&cut_faces) || several(&faces) || another {
            return Joined::Not(super::TWO_FACES_SPEAKING.to_owned());
        }
        // The prints for every rule, or with `PAI_JOIN_SAME_VOICE` the
        // services' or the join's own (#8003).
        let likeness = self
            .join_voices()
            .and_then(|voices| voices.alike(cut, request));
        match likeness {
            Some(likeness) if likeness < crate::same_voice::DIFFERENT_BELOW => {
                return Joined::Not(format!("{} {likeness:.2})", super::TWO_VOICES));
            }
            Some(likeness) if likeness >= crate::same_voice::SAME_FROM => {
                return Joined::Same(SAME_VOICE_JOINS);
            }
            _ => {}
        }
        let one_face = match (cut_faces.as_deref(), faces.as_deref()) {
            (Some([a]), Some([b])) => a == b,
            _ => false,
        };
        let coming = likeness.is_none()
            && self
                .join_voices()
                .is_some_and(|voices| voices.print_coming(cut) || voices.print_coming(request));
        // What was missing, for the journal: the voices (a print still to
        // come is said once its wait is over), the eyes, then the sign of a
        // second person.
        let voice = match (likeness, self.join_voices()) {
            _ if coming => String::new(),
            (Some(likeness), _) => {
                format!("a likeness between the bars (cosine {likeness:.2}), and ")
            }
            (None, None) => "no voice check, and ".to_owned(),
            (None, Some(voices)) => match (voices.printed(cut), voices.printed(request)) {
                (false, false) => "neither has a voice print, and ".to_owned(),
                (false, true) => format!("request {cut} has no voice print, and "),
                _ => format!(
                    "request {request} has no voice print (too short, or begun over the lamp's sound), and "
                ),
            },
        };
        let eyes = if self.eyes.is_none() {
            "no eyes read"
        } else {
            "no one face was seen speaking both"
        };
        // Without a print: one face speaking both, else no sign of a second
        // person.
        let without = if one_face {
            Joined::Same(SAME_FACE_JOINS)
        } else if let Some(why) =
            likeness.and_then(|likeness| self.called_in_the_band(cut, request, likeness))
        {
            Joined::NoSecond(why)
        } else {
            match self.no_second_person(cut, request) {
                Ok(why) => Joined::NoSecond(why),
                Err(sign) => Joined::Not(format!("{voice}{eyes}; {sign}")),
            }
        };
        if coming {
            Joined::Coming(Box::new(without))
        } else {
            without
        }
    }

    /// `request` called the lamp, kept once in [`Self::called_lately`].
    fn called(&mut self, request: u64) {
        if self.called_lately.contains(&request) {
            return;
        }
        if self.called_lately.len() == SPOKE_KEPT {
            self.called_lately.pop_front();
        }
        self.called_lately.push_back(request);
    }

    /// In the voices' band (`likeness` between
    /// [`crate::same_voice::DIFFERENT_BELOW`] and
    /// [`crate::same_voice::SAME_FROM`]) with no face in view at either
    /// piece, whether `cut` called the lamp ([`Self::called_lately`]) and
    /// nothing in the conversation showed a second person: someone who has
    /// just called the lamp and keeps talking is the likeliest speaker of
    /// the next words (the first builder's call on #8555, 25 Nov: kit-8022
    /// r12's 19-word ask, cut at 0.49 with no face, lost its first 12). Why
    /// they join, for the journal; joined, as [`Joined::NoSecond`], only
    /// for a line let out. A face in view leaves it to the eyes.
    fn called_in_the_band(&self, cut: u64, request: u64, likeness: f32) -> Option<String> {
        let kept = |of: u64| {
            self.rooms
                .as_ref()?
                .iter()
                .rev()
                .find(|(line, _)| *line == of)
                .map(|(_, room)| *room)
        };
        let no_face = |of: u64| kept(of).is_some_and(|room| room.in_view.unwrap_or(0) == 0);
        (self.called_lately.contains(&cut)
            && self.another_person.is_none()
            && no_face(cut)
            && no_face(request))
        .then(|| format!("the first piece called the lamp, cosine {likeness:.2}, no face in view"))
    }

    /// How the room was as `request` was judged, with
    /// [`Self::keeping_line_rooms`]: the faces in view read for its signs,
    /// and the room it was judged in. Another person heard or seen speaking
    /// it (`another`) is kept until a line is judged with no conversation
    /// going on.
    fn keep_line_room(
        &mut self,
        request: u64,
        room: crate::room_told::Room,
        going_on: bool,
        another: bool,
    ) {
        if self.rooms.is_none() {
            return;
        }
        if another {
            self.another_since_start = true;
        }
        // `PAI_FIRST_SECONDS_QUIET`: right after a start, the ears' quiet
        // room, never just an unknown one.
        let room = if self.first_seconds_quiet
            && self.keeps_room
            && room == crate::room_told::Room::Unknown
            && !self.another_since_start
            && !self.held_since_start
            && crate::room_told::room()
                .lock()
                .is_ok_and(|mut told| told.unknown_for_want_of_history(monotonic_us()))
            && let Some((floor, most)) = self.ears_show_quiet(request)
        {
            eprintln!(
                "pai-voice second: request {request}: the room is not known yet after the start, and the ears' stream stayed within {most:.1} dB of its quiet of {floor:.1} dBFS outside the lines, with no talk left alone, no line held and no other voice since: kept as said in a quiet room for a join (PAI_FIRST_SECONDS_QUIET)"
            );
            crate::room_told::Room::Quiet
        } else {
            room
        };
        let in_view = self
            .in_view
            .take()
            .filter(|(of, _)| *of == request)
            .and_then(|(_, faces)| faces);
        let Some(rooms) = self.rooms.as_mut() else {
            return;
        };
        if rooms.len() == SPOKE_KEPT {
            rooms.pop_front();
        }
        rooms.push_back((request, LineRoom { in_view, room }));
        if !going_on {
            self.another_person = None;
        }
        if another {
            self.another_person = Some(request);
        }
        if let Some(flag) = &self.another_voice {
            flag.store(
                self.another_person.is_some(),
                std::sync::atomic::Ordering::Release,
            );
        }
    }

    /// The faces seen speaking `request` and how the room was, kept for
    /// [`Self::same_speaker`]: another person shown by another voice than
    /// the conversation's, a print under
    /// [`crate::same_voice::DIFFERENT_BELOW`] against it, or two faces
    /// speaking it.
    fn keep_spoken(
        &mut self,
        request: u64,
        speakers: &crate::speaking_faces::Speakers,
        (room, going_on): (crate::room_told::Room, bool),
        other_voice: bool,
        likeness: Option<f32>,
    ) {
        if self.spoke.len() == SPOKE_KEPT {
            self.spoke.pop_front();
        }
        self.spoke.push_back((request, speakers.clone()));
        let another = other_voice
            || likeness.is_some_and(|likeness| likeness < crate::same_voice::DIFFERENT_BELOW)
            || speakers.len() > 1;
        self.keep_line_room(request, room, going_on, another);
    }

    /// `PAI_SECOND_NAME_CARRIES`: a line said in `began_us..=ended_us` that
    /// the rule has not judged, kept as a judgement keeps it, for
    /// [`Self::one_speaker`]: the faces seen speaking it, the eyes' newest
    /// look, and the room now. The lamp's name waiting for the line after
    /// it, and that line before it is judged with the name or without.
    /// Nothing of the bus's name hearings is read, so they are still there
    /// for the line that is judged; and no conversation's end clears
    /// another person seen in it.
    pub(crate) fn keep_unjudged(&mut self, request: u64, (began_us, ended_us): (u64, u64)) {
        self.said_over(request, (began_us, ended_us));
        let room = if self.keeps_room {
            crate::room_told::room()
                .lock()
                .map_or(crate::room_told::Room::Unknown, |mut room| {
                    room.at(monotonic_us())
                })
        } else {
            self.bus
                .as_ref()
                .map_or(crate::room_told::Room::Unknown, |(bus, _)| {
                    crate::bus_out::room_now(bus)
                })
        };
        if self.rooms.is_some() {
            let in_view = self
                .bus
                .as_ref()
                .and_then(|(bus, _)| crate::bus_out::faces_in_view(bus));
            self.in_view = Some((request, in_view));
        }
        let (speakers, _) =
            speakers_between(self.eyes.as_ref(), self.looks_read, began_us, ended_us);
        let likeness = self
            .voices
            .as_mut()
            .and_then(|voices| voices.likeness(request));
        self.keep_spoken(request, &speakers, (room, true), false, likeness);
    }

    /// pai-name's near hearings (`name/near`) are read for a line's first word
    /// ([`Self::near_name_within`]). Whether they can be.
    pub(crate) fn hearing_near(&mut self) -> bool {
        if self.near.is_some() {
            return true;
        }
        let Some((bus, _)) = &self.bus else {
            return false;
        };
        match bus.subscribe_typed(
            pai_msgs::NameHeard::NEAR_TOPIC,
            "second",
            pai_msgs::NameHeard::TYPE,
        ) {
            Ok(near) => {
                self.near = Some((near, std::collections::VecDeque::new()));
                true
            }
            Err(why) => {
                eprintln!(
                    "pai-voice second: pai-name's near hearings cannot be taken from the bus: {why}"
                );
                false
            }
        }
    }

    /// The best score of pai-name's near hearings (`name/near`) that
    /// reached their bar from [`NEAR_BEFORE_US`] before `began_us`, a
    /// line's first sound, to [`crate::attention::NAME_AT_THE_START_US`]
    /// (1.3 s) after it: none without [`Self::hearing_near`] or any such.
    /// Hearings are kept [`NEAR_KEPT_US`], so a line asks of its own start
    /// whatever came since.
    #[cfg(test)]
    fn near_name(&mut self, began_us: u64) -> Option<f32> {
        self.near_name_within(began_us, crate::attention::NAME_AT_THE_START_US)
    }

    /// [`Self::near_name_within`], to `after_us` after `began_us`.
    fn near_name_within(&mut self, began_us: u64, after_us: u64) -> Option<f32> {
        let (near, kept) = self.near.as_mut()?;
        let now_us = monotonic_us();
        let now_ms = unix_ms(SystemTime::now());
        while let Ok(Some(message)) = near.recv(Duration::ZERO) {
            if let Ok(heard) = message.parse::<pai_msgs::NameHeard>() {
                let ago_ms =
                    now_ms.saturating_sub(message.header.at_unix_ms) + u64::from(heard.ago_ms);
                if kept.len() == NEAR_HEARINGS_KEPT {
                    kept.pop_front();
                }
                kept.push_back((now_us.saturating_sub(ago_ms * 1_000), heard.score));
            }
        }
        kept.retain(|(at, _)| now_us.saturating_sub(*at) <= NEAR_KEPT_US);
        let from = began_us.saturating_sub(NEAR_BEFORE_US);
        let until = began_us.saturating_add(after_us);
        kept.iter()
            .filter(|(at, _)| (from..=until).contains(at))
            .map(|(_, score)| *score)
            .reduce(f32::max)
    }

    /// Whether one person said `name`, a line that was the lamp's name (or
    /// short and begun with it), and `request`, the line begun while it
    /// waited (`PAI_SECOND_NAME_CARRIES`): [`Self::same_speaker`]'s
    /// judgement, the join's own, with its no sign of a second person
    /// ([`Joined::NoSecond`]) only when both were said in a quiet room. One
    /// face in view in a busy room, or in one not known to be quiet, may be
    /// a person turned away from the lamp while another speaks: the name
    /// never carries on it. In a room only not known to be quiet (neither
    /// line judged in a busy one) that is the want of a sign, as with no
    /// face in view there ([`Joined::for_want_of_a_sign`]), so the called
    /// name's join still takes the line (#10173: on lamp-dbda on 11 Dec,
    /// three questions after a bare call held so, with one face in view
    /// at each); a busy room is a sign of a second person and keeps its
    /// own words.
    pub(crate) fn one_speaker(&mut self, name: u64, request: u64) -> Joined {
        use crate::room_told::Room;
        let rooms = |heeding: &Self| {
            [name, request].map(|of| {
                heeding
                    .rooms
                    .as_ref()
                    .and_then(|rooms| rooms.iter().rev().find(|(line, _)| *line == of))
                    .map(|(_, room)| room.room)
            })
        };
        let in_quiet = |said: Joined, heeding: &Self| match said {
            Joined::NoSecond(why) => {
                let rooms = rooms(heeding);
                if rooms.iter().all(|room| *room == Some(Room::Quiet)) {
                    Joined::NoSecond(why)
                } else if rooms.contains(&Some(Room::Busy)) {
                    Joined::Not(format!("{why}, but not both in a quiet room"))
                } else {
                    Joined::Not(format!("{why}{}", super::ROOM_NOT_KNOWN_QUIET))
                }
            }
            said => said,
        };
        match self.same_speaker(name, request) {
            Joined::Coming(without) => Joined::Coming(Box::new(in_quiet(*without, self))),
            said => in_quiet(said, self),
        }
    }

    /// Whether nothing shows a second person at `cut` and `request` by how
    /// the room was as each was judged ([`Self::keeping_line_rooms`]): no
    /// other voice heard and no two faces seen speaking in the conversation
    /// ([`Self::keep_line_room`]), the eyes' newest look at each
    /// showing one face at most, and with no face in view at either (nobody
    /// in view, or no eyes: not running, or the camera closed) both judged
    /// in a quiet room, the one sign left: never an unknown one, which is
    /// the room after a start or with its facts off, and every two-person
    /// scene's first minute (a reviewer's P2, 22 Oct). Two faces seen speaking are
    /// [`Self::same_speaker`]'s to tell, before this. What was seen, in
    /// counts, or the sign of a second person. Nothing kept of a line (the
    /// switch off, a privacy change since) is no join.
    fn no_second_person(&self, cut: u64, request: u64) -> Result<String, String> {
        let kept = |of: u64| {
            self.rooms
                .as_ref()?
                .iter()
                .rev()
                .find(|(line, _)| *line == of)
                .map(|(_, room)| *room)
        };
        // Another person in the conversation first: a sign whatever was
        // kept of the room (#10108: a missing room is no sign).
        if let Some(other) = self.another_person {
            return Err(format!(
                "another voice or two faces speaking in the conversation (request {other})"
            ));
        }
        let (before, now) = match (kept(cut), kept(request)) {
            (Some(before), Some(now)) => (before, now),
            (None, _) => return Err(format!("{} {cut}", super::NOTHING_KEPT_OF_THE_ROOM)),
            (_, None) => return Err(format!("{} {request}", super::NOTHING_KEPT_OF_THE_ROOM)),
        };
        let seen = |room: LineRoom| match room.in_view {
            Some(1) => "1 face in view".to_owned(),
            Some(0) => "no face in view".to_owned(),
            Some(faces) => format!("{faces} faces in view"),
            None => "no fresh look from the eyes".to_owned(),
        };
        let looks = format!(
            "{} at request {cut}'s end, {} at request {request}'s",
            seen(before),
            seen(now)
        );
        if [before, now].iter().any(|room| room.in_view > Some(1)) {
            return Err(looks);
        }
        let one_each = before.in_view == Some(1) && now.in_view == Some(1);
        if !one_each {
            use crate::room_told::Room;
            if [before, now].iter().any(|line| line.room == Room::Busy) {
                return Err(format!("{looks}, in a busy room"));
            }
            if [before, now].iter().any(|line| line.room != Room::Quiet) {
                return Err(format!("{looks}{}", super::ROOM_NOT_KNOWN_QUIET));
            }
        }
        Ok(format!(
            "no sign of a second person: {looks}{}, no other voice heard and no two faces seen speaking in the conversation",
            if one_each { "" } else { ", a quiet room" }
        ))
    }

    /// A line in another voice than the conversation's is no part of it
    /// (#829), judged by `printer` as the Live worker judges it: with
    /// `PAI_SAME_VOICE_MODEL` when a rule reads the prints
    /// ([`checking_the_voice_for`]).
    pub(crate) fn checking_the_voice(&mut self, printer: Box<dyn crate::same_voice::Printer>) {
        self.voices = Some(crate::same_voice::Voices::new(printer));
    }

    /// The same-voice check by `printer` for the linked services' judging
    /// only (`PAI_SAME_VOICE_FOR=services`): its prints are fed as
    /// [`Self::checking_the_voice`]'s are, and no conversation rule reads
    /// them ([`Self::for_services`]).
    pub(crate) fn checking_the_voice_for_services(
        &mut self,
        printer: Box<dyn crate::same_voice::Printer>,
    ) {
        self.for_services = Some(crate::same_voice::Voices::new(printer).for_services_only(true));
    }

    /// The services' prints ([`Self::for_services`]) made only while a
    /// service is linked, as `linked` says (the reader's P3 on #5293): a
    /// line heard with none is asked for nothing, and `linked` is asked
    /// again as each line begins ([`Self::printing`]), so a link made or
    /// removed later counts from the next line, with no restart. What is
    /// enrolled or forgotten (`crate::owner_voice`) is untouched.
    pub(crate) fn printing_only_while_linked(&mut self, linked: Arc<crate::services::Linked>) {
        if let Some(voices) = self.for_services.take() {
            let open = linked.clone();
            self.for_services = Some(voices.asking_only_while(move || open.now()));
            self.services_linked = Some(linked);
        }
    }

    /// `linked` asked again as each line begins ([`Self::printing`]), for
    /// what the owner's line is told is linked (`PAI_SERVICES_TOLD`,
    /// #5523), when the services' prints don't ask it already.
    pub(crate) fn asking_what_is_linked(&mut self, linked: Arc<crate::services::Linked>) {
        if self.services_linked.is_none() {
            self.services_linked = Some(linked);
        }
    }

    /// The join of cut words (`PAI_JOIN_CUT_WORDS`, and the name's carry
    /// `PAI_SECOND_NAME_CARRIES`, which asks it) reads the services' prints
    /// ([`Self::for_services`]) when no prints are kept for every rule
    /// (`PAI_JOIN_SAME_VOICE=on`, #8003): one person's long request cut
    /// into pieces in the dark joins on their voice.
    pub(crate) fn joining_by_the_services_prints(&mut self) {
        self.join_reads_services_prints = true;
    }

    /// The same-voice check by `printer` for the join of cut words alone
    /// (`PAI_JOIN_SAME_VOICE`, #8003), where no services' print is made
    /// (the private room, no services): kept in [`Self::for_services`]'s
    /// place, fed as it is, every heard line printed, and read by the join
    /// only ([`Self::join_prints_only`]): the services' judge, the owner's
    /// enrolled print and a write's wait see none, as before.
    pub(crate) fn checking_the_voice_for_the_join(
        &mut self,
        printer: Box<dyn crate::same_voice::Printer>,
    ) {
        self.checking_the_voice_for_services(printer);
        self.join_prints_only = true;
        self.joining_by_the_services_prints();
    }

    /// The same-voice check by `printer` for the same-caller gate alone
    /// (#9697), where no services' print is made (the private room, no
    /// services): kept in [`Self::for_services`]'s place, fed as it is,
    /// every heard line printed, and read by the gate only
    /// ([`Self::caller_of`]): the services' judge, the owner's enrolled
    /// print, a write's wait, the join and the window see none.
    pub(crate) fn checking_the_voice_for_the_gate(
        &mut self,
        printer: Box<dyn crate::same_voice::Printer>,
    ) {
        self.checking_the_voice_for_services(printer);
        self.gate_prints_only = true;
    }

    /// The services' prints, for their judge: none when they are the
    /// join's alone ([`Self::checking_the_voice_for_the_join`]) or the
    /// gate's ([`Self::checking_the_voice_for_the_gate`]).
    fn services_voices(
        &mut self,
    ) -> Option<&mut crate::same_voice::Voices<Box<dyn crate::same_voice::Printer>>> {
        if self.join_prints_only || self.gate_prints_only {
            return None;
        }
        self.kept_voices()
    }

    /// The prints `PAI_SAID_TO_ME`'s window reads for another voice than the
    /// conversation's ([`Self::not_said_to_me`]): those for every rule, and
    /// with `PAI_FOLLOW_UPS` ([`Self::taking_follow_ups`]) the join's too
    /// ([`Self::join_voices`]), which are the product's prints (the services'
    /// or the join's alone, Twelve's P2 on #8656). Nothing else reads them for
    /// whom the lamp answers.
    fn window_voices(
        &mut self,
    ) -> Option<&mut crate::same_voice::Voices<Box<dyn crate::same_voice::Printer>>> {
        if self.follow_ups {
            self.join_voices()
        } else {
            self.voices.as_mut()
        }
    }

    /// The prints the join reads ([`Self::same_speaker`]): those for every
    /// rule, else, with `PAI_JOIN_SAME_VOICE`, the services' or its own.
    fn join_voices(
        &mut self,
    ) -> Option<&mut crate::same_voice::Voices<Box<dyn crate::same_voice::Printer>>> {
        if self.join_reads_services_prints {
            return self.kept_voices();
        }
        self.voices.as_mut()
    }

    /// The same-voice check that is fed each line's sound and verdict, the
    /// conversation rules' ([`Self::voices`]) or the services' alone
    /// ([`Self::for_services`]). Never read for a conversation decision.
    fn kept_voices(
        &mut self,
    ) -> Option<&mut crate::same_voice::Voices<Box<dyn crate::same_voice::Printer>>> {
        self.voices.as_mut().or(self.for_services.as_mut())
    }

    /// With the prints for the services only and no other hook on the
    /// line's sound ([`hearing_hook`]): the sound fed to their prints, and
    /// a line begun told to a write waiting for its "send", nothing else.
    pub(crate) fn hear_for_services(
        &mut self,
        request: u64,
        heard: crate::second_provider::Heard<'_>,
    ) {
        if let crate::second_provider::Heard::Began {
            over_the_lamps_voice,
        } = heard
            && !self.join_prints_only
            && !self.gate_prints_only
        {
            self.tell_a_waiting_write(request, over_the_lamps_voice);
        }
        self.printing(request, heard);
    }

    /// A line began: a write waiting for its "send" is timed from here, not
    /// from when its words come, and told if it began within the tail of the
    /// lamp's words (`crate::services`).
    fn tell_a_waiting_write(&self, request: u64, over_the_lamps_voice: bool) {
        let in_tail = self.said_until_us.is_some_and(|until_us| {
            monotonic_us() <= until_us.saturating_add(super::own_echo::TAIL_US)
        });
        crate::services::voice_began(
            request,
            over_the_lamps_voice,
            in_tail,
            std::time::Instant::now(),
        );
    }

    /// A spoken line's sound, for the same-voice check: judged only if it
    /// began with the lamp quiet, as on Live.
    pub(crate) fn hear(&mut self, request: u64, heard: crate::second_provider::Heard<'_>) {
        use crate::second_provider::Heard;
        if let Heard::Began {
            over_the_lamps_voice,
        } = heard
        {
            self.began_over = over_the_lamps_voice.then_some(request);
            self.began_just_after = (!over_the_lamps_voice
                && self.said_until_us.is_some_and(|until_us| {
                    crate::spoken_stop::just_after(monotonic_us(), until_us)
                }))
            .then_some(request);
            // `PAI_SIMPLE_CALL`: a line begun over the lamp's voice cut it
            // (the coordinator cuts the answer to take the line), so its
            // words end here, as at a stop: what was sent ahead and never
            // played counts for nothing.
            if self.simple_call && over_the_lamps_voice {
                self.words_cut_now();
            }
            self.tell_a_waiting_write(request, over_the_lamps_voice);
        }
        if matches!(heard, Heard::BeganOverTheWaitSound) {
            self.began_over = None;
            self.began_just_after = None;
        }
        self.printing(request, heard);
    }

    /// A line's sound to the kept same-voice check ([`Self::kept_voices`]).
    fn printing(&mut self, request: u64, heard: crate::second_provider::Heard<'_>) {
        use crate::second_provider::Heard;
        if matches!(heard, Heard::Began { .. })
            && let Some(linked) = &self.services_linked
        {
            linked.check();
        }
        let Some(voices) = self.kept_voices() else {
            return;
        };
        match heard {
            Heard::Began {
                over_the_lamps_voice,
            } => voices.began(request, !over_the_lamps_voice),
            // The wait sound is in its first samples: no print.
            Heard::BeganOverTheWaitSound => voices.began(request, false),
            Heard::Samples(samples) => voices.heard(request, samples),
            Heard::Ended => voices.ended(request),
        }
    }

    /// Whether a conversation goes on for `request`, `going_on` as the rule
    /// read it, with the same-voice check, as the Live worker judges it
    /// (`provider_worker.rs`, #829): a line in another voice than the
    /// conversation's is no part of it; a late "another voice" from the line
    /// before ends it; after another voice's line held, a question in the
    /// conversation's own voice goes on, a statement in it is talk past the
    /// lamp. The second field: held as another voice; the third: found in
    /// the conversation's own voice.
    #[cfg(test)]
    fn voice_going_on(&mut self, request: u64, going_on: bool) -> (bool, bool, bool, Option<f32>) {
        self.voice_going_on_in(request, going_on, false)
    }

    /// [`Self::voice_going_on`] for a line said in a busy room or not.
    fn voice_going_on_in(
        &mut self,
        request: u64,
        going_on: bool,
        busy: bool,
    ) -> (bool, bool, bool, Option<f32>) {
        // `PAI_NAME_OR_FOLLOW_UP`: in a busy room, a conversation another
        // voice ended goes on again only soon after the lamp's words, as any
        // other does.
        let follows_up = !busy || self.follows_up_from_its_start();
        // `PAI_REMARK_ABOUT_IT` (#4175): someone else's line ends nothing
        // of the person's own conversation with the lamp.
        let remarks = self.remark_about_it;
        let Some(voices) = self.voices.as_mut() else {
            return (going_on, false, false, None);
        };
        // Without `PAI_SPOKEN_TO` (#829's check never ran there) the print
        // is only read, for [`Self::someone_else`] and a trusted session's
        // line, going on or not: a person's own short follow-up that reads
        // low still goes on (the first builder at 09:14 on #2428).
        if !self.voice_ends_going_on {
            return (going_on, false, false, voices.likeness(request));
        }
        let attention = &self.attention;
        let under_the_mark = !going_on
            && crate::room_told::room()
                .lock()
                .is_ok_and(|room| room.ended_only_by_another_voice())
            // The answers to `chain` left out.
            && crate::thread::current(self.thread.as_deref(), |thread| {
                thread
                    .said_last_ago_but(Instant::now(), &self.chain)
                    .is_some_and(|ago| ago <= crate::thread::GOING_ON_FOR)
            })
            .unwrap_or_default()
            && follows_up;
        let mut at = voices.at_verdict(
            request,
            going_on || under_the_mark,
            attention.called_for_itself(),
        );
        // `PAI_REMARK_ABOUT_IT`: someone else's line, known late, ends
        // nothing of the person's own conversation. On lamp-4ace on 29 Oct
        // at 20:3x (`rUTNR-2031`) a colleague's line let out as the
        // conversation going on had its print back at the owner's next line,
        // and the owner's c04 to c06 were held as no conversation (#4175).
        // Only for a line that asks the lamp something or calls it: a
        // statement right after someone else's line may be said to them
        // ("Yes, give me five minutes.", Thirteen's P2 on #4534), and the
        // late print ends the conversation for it as without the switch.
        if remarks
            && (self.attention.asks_a_question() || self.attention.called_in_its_words())
            && let Some(late) = at.late_other.take()
        {
            eprintln!(
                "pai-voice second: request {request}: request {late}'s voice, known after its answer, was another's: it ends nothing of the conversation going on, this line asking the lamp (PAI_REMARK_ABOUT_IT)"
            );
        }
        if let Some(late) = at.late_other {
            eprintln!(
                "pai-voice second: request {request}: no conversation is going on for it: request {late}'s voice, known after its answer, was another's"
            );
            if let Ok(mut told) = crate::room_told::room().lock() {
                told.another_voice_held(late);
            }
        }
        if let Some(why) = at
            .unjudged
            .filter(|_| at.late_other.is_none() && (going_on || under_the_mark))
        {
            voices.judged_without(request, why);
        }
        let talked_past = |why: &str| {
            eprintln!("pai-voice second: request {request}: {why}");
            if let Ok(mut told) = crate::room_told::room().lock() {
                told.own_voice_talked();
            }
            (false, false, false)
        };
        let (going_on, other, same) = match at.likeness {
            _ if at.late_other.is_some() => (false, false, false),
            Some(likeness) if likeness < crate::same_voice::DIFFERENT_BELOW => {
                eprintln!(
                    "pai-voice second: request {request}: another voice than the conversation's (cosine {likeness:.2}): no conversation is going on for it"
                );
                (false, true, false)
            }
            Some(likeness) if under_the_mark && remarks => {
                eprintln!(
                    "pai-voice second: request {request}: the conversation's voice (cosine {likeness:.2}), after another voice's line: someone else's line ends nothing of it, the conversation goes on (PAI_REMARK_ABOUT_IT)"
                );
                (true, false, true)
            }
            Some(likeness) if under_the_mark && attention.asks_a_question() => {
                eprintln!(
                    "pai-voice second: request {request}: the conversation's voice (cosine {likeness:.2}), a question after another voice's line: the conversation goes on"
                );
                (true, false, true)
            }
            Some(likeness) if under_the_mark => talked_past(&format!(
                "the conversation's voice (cosine {likeness:.2}), no question after another voice's line: talk past the lamp, and the conversation is over"
            )),
            None if under_the_mark && !attention.asks_a_question() && at.unjudged.is_some() => {
                talked_past(
                    "no question after another voice's line, its voice not known in time: taken for talk past the lamp, and the conversation is over",
                )
            }
            Some(likeness) => {
                eprintln!(
                    "pai-voice second: request {request}: the conversation's voice (cosine {likeness:.2})"
                );
                (true, false, true)
            }
            None => (going_on, false, false),
        };
        (going_on, other, same, at.likeness)
    }

    /// The eyes' speaking faces, kept with their `reader` (none
    /// in tests): a line the answered caller's face is seen speaking
    /// through goes on (the first builder at 23:01 on #2305).
    pub(crate) fn seeing_speaking_faces(
        &mut self,
        eyes: Arc<crate::speaking_faces::SpeakingFaces>,
        reader: Option<crate::speaking_faces::Reader>,
    ) {
        self.eyes = Some((eyes, reader));
    }

    /// The eyes’ speaking faces read from the bus at `root`, once.
    /// ponytail: its own reader beside `PAI_SECOND_SPEAKING_FACE`'s; one
    /// shared reader if both are ever on together.
    fn opening_the_eyes(&mut self, root: Option<&Path>) {
        if self.eyes.is_some() {
            return;
        }
        let Some(root) = root else {
            return;
        };
        let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
        let reader = crate::speaking_faces::read_from(eyes.clone(), root);
        if reader.is_some() {
            self.seeing_speaking_faces(eyes, reader);
        }
    }

    /// Whether `seen` shows a line surely someone else's than the answered
    /// caller's: its print scored under [`crate::same_voice::DIFFERENT_BELOW`]
    /// (0.30) against the caller's, or the eyes saw a face speaking it not
    /// turned to the lamp, none of them the caller's, whether or not the
    /// caller's face is known. No print (begun over the lamp, too short) is
    /// no voice told. A face turned to the lamp is talking to it, so a
    /// caller back with a new passing id is not someone else; people
    /// talking to each other face each other (the first builder at 01:51 on
    /// #2341). Nothing seen, nothing told: the same person.
    fn someone_else(&self, seen: &Seen) -> bool {
        let callers = |face: &String| self.caller_faces.contains(face);
        seen.likeness
            .is_some_and(|likeness| likeness < crate::same_voice::DIFFERENT_BELOW)
            || (!seen.speakers.iter().any(callers)
                && seen
                    .speakers
                    .iter()
                    .any(|face| !seen.turned_speakers.contains(face)))
    }

    /// The camera closed or reopened, or the microphone was muted or
    /// unmuted ([`Gate::install`]): the caller's face ids and the eyes'
    /// looks go, so no passing id outlives a privacy change.
    pub(crate) fn privacy_changed(&mut self) {
        self.caller_faces.clear();
        // No line's words are kept past it for a repeat
        // (`PAI_NAME_REPEAT_NOT_A_CALL`, Reviewer-two's P3 on #4645).
        self.attention.forget_said_lines();
        // A held remark grants no continuation across privacy (#4175).
        self.held_in_conversation_us = None;
        self.after_remark = false;
        // Nor brought back by a decline of a line let out before it
        // (`PAI_DECLINE_SILENT`).
        if let Some(before) = self.before_let_out.as_mut() {
            before.caller_faces.clear();
        }
        // Nor the caller's print: a going-on line after a mute or the camera
        // closed is never gated against a voice heard before it (#9697, the
        // PM's ruling on Reviewer 1's P2 on #10372).
        if let Some(voices) = self.kept_voices() {
            voices.forget_the_caller();
        }
        // The lines' speaking faces too, for a join (`Self::same_speaker`),
        // and how the room was.
        self.spoke.clear();
        self.called_lately.clear();
        if let Some(rooms) = self.rooms.as_mut() {
            rooms.clear();
        }
        self.in_view = None;
        if let Some((eyes, _)) = &self.eyes {
            eyes.forget();
        }
    }

    /// Tell `flag` whether the conversation has shown another person
    /// ([`Self::another_person`]), for `PAI_PERSON_NAME_BY_DEFAULT` (#3884).
    pub(crate) fn telling_another_voice(&mut self, flag: Arc<std::sync::atomic::AtomicBool>) {
        self.another_voice = Some(flag);
    }

    /// A stop said over the lamp's answer is said to the lamp
    /// ([`crate::spoken_stop`], `PAI_SPOKEN_STOP_ENDS=on`): on lamp-52e6 on
    /// 28 Oct, "Stop them." over a story was held as a word or two of the
    /// room's, so the stop line never came.
    pub(crate) fn hearing_spoken_stops(&mut self) {
        self.spoken_stops = true;
    }

    /// In a busy room, a conversation going on holds only for the one the
    /// lamp answered ([`crate::going_on_same_one`],
    /// the same-speaker rule).
    pub(crate) fn going_on_only_for_the_same_one(&mut self) {
        self.going_on_same_one = true;
    }

    /// In a busy room, hold a line going on that turns to someone else
    /// ([`crate::turned_away`], `PAI_TURNED_AWAY=on`).
    pub(crate) fn holding_lines_turned_away(&mut self) {
        self.turned_away = true;
    }

    /// The model is told beside a line that the lamp's name was heard as it
    /// began, as the Live route tells it (`crate::called`, `PAI_NAME_NOTE`):
    /// with `needs_face` (`PAI_NAME_NOTE_BUSY=face`) in a busy room only
    /// with someone turned to the lamp or the name heard surely, and with
    /// `heard_as` saying it may have sounded like another word.
    pub(crate) fn telling_the_name(&mut self, needs_face: bool, heard_as: bool) {
        self.name_note = Some((needs_face, heard_as));
    }

    /// What the lamp did, for the rule, as the Live worker tells its own:
    /// its work, for a question about it later, and its own turn heard, for
    /// a reply to it (#1712).
    pub(crate) fn lamp_did(&mut self, did: crate::second_provider::Did) {
        match did {
            crate::second_provider::Did::Spoke(at_us) => self.attention.news_told(at_us),
            crate::second_provider::Did::Said(request, until_us) => {
                match self.said_by.back_mut() {
                    Some((of, _, own)) if *of == request => *own = (*own).max(until_us),
                    _ => {
                        if self.said_by.len() == SAID_BY_KEPT {
                            self.said_by.pop_front();
                        }
                        self.said_by
                            .push_back((request, self.said_until_us, until_us));
                    }
                }
                // `PAI_ONE_REPLY_WINDOW`: its news's reply window from its end.
                self.attention.lamp_words_until(until_us);
                self.said_until_us = self.said_until_us.max(Some(until_us));
                // Sent now, it plays from now at the soonest.
                self.played_over((monotonic_us(), until_us));
                if !self.chain.contains(&request) {
                    self.said_until_free_us = self.said_until_free_us.max(Some(until_us));
                }
                // Another answer's words count whatever becomes of the line
                // let out last.
                if let Some(before) = self
                    .before_let_out
                    .as_mut()
                    .filter(|before| before.request != request)
                {
                    before.said_until_us = before.said_until_us.max(Some(until_us));
                    if !before.chain.contains(&request) {
                        before.said_until_free_us = before.said_until_free_us.max(Some(until_us));
                    }
                }
            }
            // `PAI_SIMPLE_CALL`: quiet by `at_us`, the authority holding no
            // owner (a hand or head stop delivered, the mute, a gap, or a
            // turn over): the lamp's words end there at the latest, never
            // moved on, so a later line never starts a fresh 20 s
            // (Reviewer-three's P2 on #8892). Nothing else changes: a turn
            // over is no stop.
            // `PAI_SIMPLE_CALL`: an answer cut before any of it was heard
            // moves the window nothing: back to where it stood before its
            // words, unless a later answer's words have moved it on since
            // (#9697, 494 on gd, 12 Dec: an unplayed answer kept the window
            // open and let the room's next line in 21.5 s after the lamp's
            // last heard words).
            crate::second_provider::Did::Unheard(request) => {
                if self.simple_call
                    && let Some(&(_, before, own)) =
                        self.said_by.iter().rev().find(|(of, _, _)| *of == request)
                    && self.said_until_us == Some(own)
                {
                    eprintln!(
                        "pai-voice second: request {request}: its answer cut before any of it was heard: the conversation's window stays where it was (PAI_SIMPLE_CALL)"
                    );
                    self.said_until_us = before;
                }
            }
            crate::second_provider::Did::OwnLine(until_us) => {
                if self.simple_call {
                    self.said_until_us = self.said_until_us.max(Some(until_us));
                }
            }
            crate::second_provider::Did::WentQuiet(at_us) => {
                if self.simple_call {
                    self.said_until_us = self.said_until_us.map(|until_us| until_us.min(at_us));
                }
            }
            crate::second_provider::Did::Stopped => {
                // `PAI_SIMPLE_CALL`: a stop keeps the window (the product
                // owner, 27 Nov 2026: "any conversation has a 20s window so
                // reminder, proactive, chatting, etc."). The lamp's words end
                // where the stop cut them, by now at the latest, as it is told
                // (a stop said aloud at the stop, a hand's as the next line
                // begins): what was sent ahead and never played counts for
                // nothing, and anything the lamp says after moves the end on,
                // as any words do, counted from the stop (the route brings its
                // own end back too, `Shared::words_end_at_the_cut`). Only the
                // call's carry ends: it covers a line said right after "Hey
                // Lamp", before the lamp spoke.
                if self.simple_call {
                    self.words_cut_now();
                    self.called_at = None;
                }
            }
        }
    }

    /// With `PAI_SIMPLE_CALL`, the lamp's words cut now, by a stop or by a
    /// line begun over them: they end here, by now at the latest
    /// ([`Self::said_until_us`]), never moved on.
    fn words_cut_now(&mut self) {
        let now_us = monotonic_us();
        self.said_until_us = self.said_until_us.map(|until_us| until_us.min(now_us));
    }

    /// The call let out `by` longer ago, as time passes in a test. On a
    /// clock booted under `by` ago the call stays where it is, never a
    /// panic (#1569).
    #[cfg(test)]
    pub(crate) fn call_older(&mut self, by: Duration) {
        self.called_at = self.called_at.map(|at| at.checked_sub(by).unwrap_or(at));
    }

    /// Whether pai-name heard the name in `request`'s line as it began
    /// ([`NAME_STARTS_WITHIN_US`] into it at most): the last request judged
    /// only.
    pub(crate) fn name_led_for(&self, request: u64) -> bool {
        self.led == Some(request)
    }

    /// How long ago the lamp's words sent were played to their end
    /// ([`crate::second_provider::Did::Said`]), zero while they still play.
    #[cfg(test)]
    pub(crate) fn said_ended_ago(&self, now_us: u64) -> Option<Duration> {
        ended_ago(self.said_until_us, now_us)
    }

    /// Whether the name was heard as the line began (or since, until it
    /// ended), as the Live route's `called::Called::due` counts it: a
    /// hearing of [`crate::called::LEAST_SCORE`] or more that began no more
    /// than [`crate::called::BEFORE_US`] before the line. The note, or why
    /// none, said in the journal as the Live route says it.
    fn note_the_name(&mut self, request: u64, (began_us, ended_us): (u64, u64), signs: &Signs) {
        let heard = signs.names.iter().any(|(at, score)| {
            *score >= crate::called::LEAST_SCORE
                && at.saturating_add(crate::called::BEFORE_US) >= began_us
                && *at <= ended_us
        });
        self.fired = heard.then_some(request);
        let led = signs.names.iter().any(|(at, score)| {
            *score >= crate::called::LEAST_SCORE
                && at.saturating_add(crate::called::BEFORE_US) >= began_us
                && *at <= began_us.saturating_add(NAME_STARTS_WITHIN_US)
        });
        self.led = led.then_some(request);
        let Some((needs_face, heard_as)) = self.name_note else {
            return;
        };
        let note = heard.then(|| {
            let busy = needs_face && signs.room == crate::room_told::Room::Busy;
            let sure = signs
                .names
                .iter()
                .any(|(_, score)| *score >= crate::attention::SURE_SCORE);
            let turned = if busy && sure { Some(true) } else { signs.turned };
            match crate::called::busy_gate(needs_face, busy, turned) {
                Ok(()) => {
                    eprintln!(
                        "pai-voice second: request {request}: the model is told the lamp's name was heard"
                    );
                    Some(crate::called::note(heard_as))
                }
                Err(why) => {
                    eprintln!(
                        "pai-voice second: request {request}: the lamp's name was heard in a busy room and {why}; the model is not told"
                    );
                    None
                }
            }
        });
        self.noted = Some((request, note.flatten()));
    }

    /// As the lamp's only voice (`PAI_VOICE_ROUTE=second`), whom this
    /// route answers is judged as the Live worker judges it: the room it
    /// keeps itself (nothing else publishes `room/state` then), a
    /// conversation over once people have talked past the lamp,
    /// and with `--spoken-to` only talk between people counted, by
    /// day too (#1712: this morning the route missed two calls and answered
    /// a bystander, every line judged in an unknown room).
    pub(crate) fn as_the_only_voice(&mut self, spoken_to: bool, by_day: bool) {
        self.keeps_room = true;
        self.attention.speak_when_spoken_to(spoken_to);
        self.voice_ends_going_on = spoken_to;
        self.attention.judge_by_day(by_day);
    }

    /// Judge whether each spoken line was said to the lamp from close to it
    /// (`--addressed`, [`crate::addressed`]), as the Live worker does. In a
    /// busy room it lets a line out ([`crate::attention::ADDRESSED`]). It was
    /// published on `attention/addressed` too, for the old decision model,
    /// which nothing reads since `pai-policy` was removed (20 Dec 2026).
    pub(crate) fn judging_addressed(&mut self, root: &Path) {
        let looks = Looked::default();
        let _ = self.levels_looks.set(Arc::downgrade(&looks));
        self.addressed = Some(looks);
        self.hear_levels(root, false);
    }

    /// `--head-touch`: take the head's taps from the bus at `root`, as the
    /// Live worker does ([`crate::bus_out::TapsIn`]), on a thread of its own
    /// looking every 20 ms: a tap is taken only while fresh (2 s), and the
    /// line it calls is judged only after it has been heard (#9641).
    pub(crate) fn hearing_taps(&mut self, root: &Path) {
        if self.taps.is_some() {
            return;
        }
        let mut taps_in = match crate::bus_out::TapsIn::on(root) {
            Ok(taps_in) => taps_in,
            Err(why) => {
                eprintln!("pai-voice second: the head's taps cannot be taken from the bus: {why}");
                return;
            }
        };
        let taps: Arc<Mutex<Vec<u64>>> = Arc::default();
        // Weak: the thread ends once this `Heeding` is gone.
        let kept = Arc::downgrade(&taps);
        let started = std::thread::Builder::new()
            .name("second-taps".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_millis(20));
                    let Some(taps) = kept.upgrade() else { return };
                    // Controls' clock, this machine's monotonic one.
                    if let Some(tapped) = taps_in.newest(pai_ipc::monotonic_us())
                        && let Ok(mut taps) = taps.lock()
                    {
                        taps.push(tapped);
                    }
                }
            });
        if started.is_ok() {
            self.taps = Some(taps);
        }
    }

    /// Sample the room microphone's rise over its quiet from now on, on a
    /// thread of its own: the turn's task cannot, since the line is judged
    /// only after it has been heard.
    fn hear_levels(&mut self, root: &Path, near: bool) {
        self.near_sign |= near;
        if self.levels.is_some() {
            return;
        }
        let Ok(bus) = pai_bus::Bus::new(root) else {
            return;
        };
        let levels: Levels = Arc::default();
        // Weak: the thread ends once this `Heeding` is gone (Second on #1028).
        let kept = Arc::downgrade(&levels);
        // The eyes' looks, read beside the levels as the Live worker reads
        // them, with `--addressed` only, set up before this or after.
        let looked = self.levels_looks.clone();
        let started = std::thread::Builder::new()
            .name("second-levels".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(LEVEL_EVERY);
                    let now_us = monotonic_us();
                    let rise = bus
                        .latest(pai_msgs::RoomSound::TOPIC)
                        .ok()
                        .flatten()
                        .filter(|message| {
                            unix_ms(SystemTime::now()).saturating_sub(message.header.at_unix_ms)
                                < 1_000
                        })
                        .and_then(|message| message.parse::<pai_msgs::RoomSound>().ok())
                        .filter(|level| !level.own_voice)
                        .and_then(|level| Some(level.level_db - level.floor_db?));
                    if let Some(looks) = looked.get().and_then(std::sync::Weak::upgrade)
                        && let Ok(Some(message)) = bus.latest(pai_msgs::Faces::TOPIC)
                        && let Ok(mut looks) = looks.lock()
                    {
                        looks.read(&message, now_us);
                    }
                    let Some(levels) = kept.upgrade() else { return };
                    let Ok(mut levels) = levels.lock() else {
                        return;
                    };
                    if let Some(rise) = rise {
                        levels.push_back((now_us, rise));
                    }
                    while levels
                        .front()
                        .is_some_and(|(at, _)| now_us.saturating_sub(*at) > LEVELS_KEPT_US)
                    {
                        levels.pop_front();
                    }
                }
            });
        if started.is_ok() {
            self.levels = Some(levels);
        }
    }

    // The route gives each line's soft lead (`Self::heed_led`); tests judge
    // lines with none.
    #[cfg(test)]
    pub(crate) fn heed(
        &mut self,
        request: u64,
        said: (u64, u64),
        heard: &str,
        continues_from: Option<u64>,
    ) -> Option<&'static str> {
        self.heed_led(request, said, heard, continues_from, 0)
    }

    /// [`Self::heed`] for a line whose sound began `soft_lead_us` before its
    /// usual start (`ProviderInput::Start::soft_lead_us`, #4226).
    pub(crate) fn heed_led(
        &mut self,
        request: u64,
        said: (u64, u64),
        heard: &str,
        continues_from: Option<u64>,
        soft_lead_us: u64,
    ) -> Option<&'static str> {
        // A line going on from the one judged last began with it, as the
        // rule keeps it (`Attention::continued_at`).
        let onset_us = continues_from
            .filter(|from| self.judged.as_ref().is_some_and(|(last, ..)| last == from))
            .and_then(|_| self.attention.window())
            .map_or(said.0, |(began, _)| began.min(said.0));
        let signs = Signs {
            continues_from,
            soft_lead_us,
            ..self.signs_begun(request, said, onset_us)
        };
        self.heed_signs(request, said, heard, signs)
    }

    /// [`Self::heed`] once the signs are read: the line judged, then its
    /// name note, which a name dropped in the judging does not earn
    /// (`PAI_NAME_SECOND_SIGN=on`, the reviewer's P3 on #2313).
    fn heed_signs(
        &mut self,
        request: u64,
        said: (u64, u64),
        heard: &str,
        mut signs: Signs,
    ) -> Option<&'static str> {
        self.keep_the_name_in_its_line(request, said, &mut signs);
        // `PAI_SIMPLE_CALL`: no camera sign is read for the line.
        if !self.simple_call {
            self.not_said_to_me(request, said, heard, &mut signs);
        }
        let verdict = self.judge(request, said, heard, signs.clone());
        self.held_since_start_by(verdict, heard);
        if self.said_lately.len() == SAID_KEPT {
            self.said_lately.pop_front();
        }
        let start = self.attention.start_of(said.0, signs.soft_lead_us);
        self.said_lately
            .push_back((request, said, self.attention.called_in_its_words(), start));
        if self.noted.is_none_or(|(judged, _)| judged != request) {
            self.note_the_name(request, said, &signs);
        }
        verdict
    }

    /// `PAI_FIRST_SECONDS_QUIET`: a line held since the start keeps the
    /// first seconds' join off, when its words could be someone's
    /// request: [`HELD_LINE_WORDS`] or more, not a short word or hum. No
    /// words, a hum, the lamp's own "hm?" heard back after a head tap, or
    /// the room's sounds, are no one talking (lamp-c0a4's run 1 on
    /// #3864); the lamp's own words heard back are held as its echo
    /// before the rule. A wait for the Policy is no hold; a bare name
    /// waiting for its request is never judged here.
    fn held_since_start_by(&mut self, verdict: Option<&str>, heard: &str) {
        if self.first_seconds_quiet
            && verdict.is_some()
            && crate::not_speech::plain_words(heard).len() >= HELD_LINE_WORDS
            && !crate::not_speech::short_word(heard)
        {
            self.held_since_start = true;
        }
    }

    /// [`Self::keeping_the_name_in_its_line`]: the hearings that began in the
    /// sound of a line judged lately ([`SAID_KEPT`]), past its start, before
    /// this one began, left out of this one's signs, and said in the
    /// journal. Not only the line just before: a hearing from the line two
    /// back may come only now, after the one between was judged
    /// (reviewer-two's P2 on `2110d04a9`).
    fn keep_the_name_in_its_line(&self, request: u64, said: (u64, u64), signs: &mut Signs) {
        if !self.name_stays {
            return;
        }
        // A line going on from another keeps that one's hearings, its own
        // utterance's, but not an older line's (the reviewer-lead's P3 on
        // `db3bc2d59`).
        let from = signs.continues_from;
        let all = signs.names.len();
        let mut theirs = Vec::new();
        signs.names.retain(|(at, _)| {
            // Past a line's start: one at its start is a call however its
            // words were written ("Lamp." heard as "Ramp."), and goes on
            // (the reviewer-lead's P2 on `da9a597de`).
            let owner = self
                .said_lately
                .iter()
                .rev()
                .find(|(before, (_, ended), call, start)| {
                    *before != request
                        && Some(*before) != from
                        && !call
                        && *at > start.saturating_add(crate::attention::NAME_AT_THE_START_US)
                        && *at <= *ended
                });
            if let Some((before, ..)) = owner.filter(|_| *at < said.0) {
                theirs.push(*before);
                false
            } else {
                true
            }
        });
        if signs.names.len() < all {
            eprintln!(
                "pai-voice second: request {request}: {} hearing(s) of its name began in the sound of request(s) {theirs:?}, before this line, and stay with that line (PAI_NAME_STAYS_IN_ITS_LINE)",
                all - signs.names.len()
            );
        }
    }

    /// [`crate::said_to_me::Line::question_waits`]: the lamp still waits on
    /// its question, a read-back's or a skill's yes within its own wait, or
    /// the thread's question asked within
    /// [`crate::said_to_me::QUESTION_WAITS`]; `signs.lamp_asked` alone has
    /// no clock (the Reviewer-lead's HOLD on #7705).
    fn question_waits(&self, request: u64, heard: &str, signs: &Signs) -> bool {
        let now = Instant::now();
        crate::services::answer_awaited(heard)
            || signs.lamp_asked
                && (crate::skill_write_yes::answer_awaited(request, now)
                    || crate::thread::current(self.thread.as_deref(), |thread| {
                        thread.lamp_asked_within(request, now, crate::said_to_me::QUESTION_WAITS)
                    })
                    .unwrap_or_default())
    }

    /// [`crate::said_to_me::Line::first_after_asked`]: no line with words
    /// judged since the lamp's words last ended, and this one begun at
    /// `began_us` within `follows_on::WITHIN_US` of that end (#8395); or a
    /// line going on from the one that took that pass (`continues_from`: an
    /// answer the lamp cut and takes up again, `PAI_CUT_KEEPS_NAME`), the
    /// first builder's P2 on #8416.
    fn first_after_asked(&self, began_us: u64, continues_from: Option<u64>) -> bool {
        (self.said_until_us != self.asked_line_after
            && crate::follows_on::due(true, false, self.said_until_us, began_us))
            || continues_from.is_some_and(|from| self.asked_first == Some(from))
    }

    /// `PAI_SAID_TO_ME=on` ([`crate::said_to_me::judge`]): when the line
    /// is held, remove the face and conversation signs. Outside a
    /// conversation the turned face's pitch and gaze are the
    /// eyes' newest through the line; in its window, the speaker's over the
    /// line, turned or not (#7721) (`PAI_EYES_PITCH_GAZE` on pai-eyes);
    /// none given is unknown, which blocks nothing and, in the window, is
    /// journaled.
    fn not_said_to_me(&mut self, request: u64, said: (u64, u64), heard: &str, signs: &mut Signs) {
        if !self.said_to_me {
            return;
        }
        let turned = signs.turned == Some(true);
        // Another voice in the conversation: this line's print under
        // `DIFFERENT_BELOW` against the conversation's, or a line of it that
        // showed another person (`Self::another_person`). The lone face's
        // pose, none read speaking, then says nothing of who said the line
        // (the Reviewer-lead's HOLD on #7726). A print not come yet is no
        // other voice. With `PAI_FOLLOW_UPS` the prints the join reads count
        // here too ([`Self::join_voices`]): the product's prints are the
        // services' or the join's alone, so none reached this rule (Twelve's
        // P2 on #8656). On lamp-74ff on 25 Nov, with prints read here, TV and
        // other voices right after an answer were held (room 25 of 27 against
        // 19 of 27) and none of the person's own follow-ups. Nothing else
        // reads them for whom the lamp answers: memory and the services are
        // as before.
        let another_voice = signs.going_on
            && (self.another_person.is_some()
                || self
                    .window_voices()
                    .and_then(|voices| voices.likeness_so_far(request))
                    .is_some_and(|likeness| likeness < crate::same_voice::DIFFERENT_BELOW));
        // `PAI_NAME_SIGN_TIED` (#8092): only with eyes to give a look.
        let looks_needed = self.attention.second_sign_tied() && self.eyes.is_some();
        // `PAI_FOLLOW_UPS_AFTER_THE_ANSWER`: over the answer, whether the
        // line's words tie it to the conversation, so that with no look it
        // may still be let out (Sixth's row on #8689: a blanket hold held
        // the asker's own follow-ups and corrections). A question about
        // what the lamp is saying ties by its form: until the answer ends
        // the thread holds none of its words (Sixth's second row, 26 Nov:
        // all three of the asker's questions about the story were held).
        let over_held = self.over_the_answer_no_follow_up(request);
        let asked = signs.lamp_asked || crate::services::answer_awaited(heard);
        let cut_in_tied = over_held
            && (self.tied_to_the_lamp(request, heard)
                || crate::untied_going_on::corrects(heard)
                || crate::untied_going_on::asks_about_it(heard)
                || (asked && crate::untied_going_on::a_short_reply(heard)));
        let line = crate::said_to_me::Line {
            heard,
            // With looks needed, in the window a hearing under
            // `attention::NEAR_SCORE` is no name, so the no-look hold is
            // read (Fifth's P3 on #8093: #7891 heard the name at 0.939 in
            // meeting talk); words calling the lamp still name it
            // (`said_to_me::named`).
            // With `PAI_SAID_TO_ME_NAME_IN_LINE`, only a hearing in the
            // line's own sound: one drained with it from before empty lines
            // is not (#8384: lamp-74ff, 23 Nov, request 156, a hearing 28 s
            // before). A line going on from another keeps any, its name may
            // be in its first half (`PAI_CUT_KEEPS_NAME`).
            name_heard: signs.names.iter().any(|(at, score)| {
                (!(looks_needed && signs.going_on) || *score >= crate::attention::NEAR_SCORE)
                    && (!(self.said_to_me_name_in_line && signs.continues_from.is_none())
                        || crate::attention::hearing_counts_for_line(*at, said.0, said.1))
            }),
            going_on: signs.going_on,
            // A read-back asks for an answer, however its last sentence
            // reads (`services::answer_awaited`).
            lamp_asked: asked,
            question_waits: self.question_waits(request, heard, signs),
            turned,
            // An earlier line's second voice, since the lamp last spoke and
            // within the busy room's span (#7891).
            second_voice: self.second_voice_at.is_some_and(|at| {
                at > self.said_until_us.unwrap_or_default()
                    && monotonic_us().saturating_sub(at) <= crate::room_told::BUSY_ENDS_AFTER_US
            }),
            looks_needed,
            look_free_answered: self.look_free_used,
            // Begun over the lamp's own answer, which it cut (#8205). With
            // `PAI_FOLLOW_UPS_AFTER_THE_ANSWER`, no look-free cut-in or
            // answer unless its words tie it to the conversation: two
            // people's talk over the answer came through as the cut-in.
            cut_in: self.began_over == Some(request),
            cut_in_held: over_held,
            cut_in_tied,
            asked_looks: self.asked_looks,
            first_after_asked: self.first_after_asked(said.0, signs.continues_from),
            // `PAI_FOLLOW_UPS`: in the window only another voice than the
            // conversation's holds the line. With
            // `PAI_FOLLOW_UPS_AFTER_THE_ANSWER`, not a line begun over the
            // lamp's answer: it has no voice print, and is judged as before.
            follow_ups: self.follow_ups && !self.over_the_answer_no_follow_up(request),
            another_voice,
            ..Default::default()
        };
        // The eyes' signs as the replay of saved journals reads them
        // (`crate::replay`, #7772); none without eyes.
        let (line, looks, skipped) = match self.eyes.as_ref().zip(line_between(said.0, said.1)) {
            Some(((eyes, _), (from, to))) => line.with_eyes(eyes, from, to, another_voice),
            None => (line, 0, false),
        };
        // This line's own second voice, for the lines after it: a face in
        // view read silent through it, none read speaking, and more than
        // `SHORT_WORDS` words (a lip smack heard as "Mm." is the face's own,
        // #7442), or two faces seen speaking it (#7891).
        let voiceless =
            line.read_silent && heard.split_whitespace().count() > crate::said_to_me::SHORT_WORDS;
        if voiceless
            || speakers_between(self.eyes.as_ref(), self.looks_read, said.0, said.1)
                .0
                .len()
                > 1
        {
            self.second_voice_at = Some(said.1);
        }
        let going_on = signs.going_on;
        let decision = crate::said_to_me::judge(line);
        if going_on && over_held {
            let tie = if cut_in_tied {
                "its words tie it to the conversation, so with no look it may still be let out"
            } else {
                "its words don't tie it to the conversation, so with no look it is held"
            };
            eprintln!(
                "pai-voice second: request {request}: it began over the lamp's answer: no follow-up pass, it has no voice print; judged as before PAI_FOLLOW_UPS; {tie} (PAI_FOLLOW_UPS_AFTER_THE_ANSWER)"
            );
        }
        // The next line after the same words of the lamp's is not the first;
        // the line that took the pass is kept for a line going on from it.
        if !heard.trim().is_empty() {
            self.asked_first = line.first_after_asked.then_some(request);
            self.asked_line_after = self.said_until_us;
        }
        self.no_look_answer = matches!(
            decision,
            crate::said_to_me::Said::AnswerNoLook | crate::said_to_me::Said::CutInNoLook
        )
        .then_some(request);
        let mut pose = crate::said_to_me::pose(line.pitch, line.looking, looks);
        if skipped {
            pose.push_str(", the lone face's pose skipped: another voice");
        }
        if !going_on {
            pose.push_str(&format!(", seen speaking facing in {}", line.facing_looks));
        }
        // The seconds since the thread's question began, so a saved journal
        // gives a replay its `asked_s` (#7698: request 99's were not kept).
        if let Some(ago) = crate::thread::current(self.thread.as_deref(), |thread| {
            thread.lamp_asked_ago(request, Instant::now())
        })
        .flatten()
        {
            pose.push_str(&format!(
                ", the lamp asked {:.1} s before",
                ago.as_secs_f32()
            ));
        }
        // `PAI_ASKED_LOOKS` (#8395): why the question let the line skip
        // nothing.
        if line.lamp_asked && line.asked_looks && !line.first_after_asked {
            pose.push_str(
                ", not the first line within 20 s of the lamp's words: its look counts (PAI_ASKED_LOOKS)",
            );
        }
        let words = heard.split_whitespace().count();
        // Every decision journaled with the pose, for a row to count
        // (#7721); the held line as before, the pose after it.
        let crate::said_to_me::Said::Held(held) = decision else {
            if decision != crate::said_to_me::Said::Stands {
                self.called(request);
            }
            eprintln!(
                "pai-voice second: request {request}: said to me: let through: {}: {words} words, {}; {pose} (PAI_SAID_TO_ME)",
                decision.verdict(),
                if going_on {
                    "in the window"
                } else {
                    "out of the window"
                },
            );
            // A short line standing in the window: which input let it
            // (#7698), for a row or a replay to tell a reply from a remark.
            if let Some(input) = crate::said_to_me::short_stood_by(line) {
                eprintln!(
                    "pai-voice second: request {request}: said to me: a short line stands in the window by {input} (PAI_SAID_TO_ME)"
                );
            }
            return;
        };
        eprintln!(
            "pai-voice second: request {request}: not said to the lamp, {}: {words} words, no name; the face and the conversation are no sign (PAI_SAID_TO_ME); {pose}",
            held.reason(),
        );
        signs.turned = Some(false);
        signs.going_on = false;
        // Nor is it the reply to the lamp's news
        // (`PAI_NEWS_REPLY_HEEDS_HELD`, #8383).
        self.attention.said_held(request);
    }

    /// What the bus and the thread say now of a line said in `began..=ended`.
    // The route reads them with the line's start (`Self::heed`).
    #[cfg(test)]
    fn signs(&mut self, request: u64, said: (u64, u64)) -> Signs {
        self.signs_begun(request, said, said.0)
    }

    /// [`Self::signs`] for a line whose first speech began at `onset_us`:
    /// its own sound's start, or that of the line it goes on from.
    fn signs_begun(&mut self, request: u64, (began, ended): (u64, u64), onset_us: u64) -> Signs {
        let now = Instant::now();
        // Leave out answers in the chain unless this line may answer a question.
        // A computer's `turn.end` closed the conversation at `closed_at`
        // (`Thread::close_conversation`): the thread gives no words from
        // before it, and a call let out before it carries none.
        let (lamp_asked, said_ago, person, but, closed_at) =
            crate::thread::current(self.thread.as_deref(), |thread| {
                let lamp_asked = thread.lamp_asked(request);
                let but: &[u64] = if lamp_asked { &[] } else { &self.chain };
                (
                    lamp_asked,
                    thread.said_last_ago_but(now, but),
                    thread.opened_for().map(str::to_owned),
                    !but.is_empty(),
                    thread.closed_at(),
                )
            })
            .unwrap_or_default();
        // How long the line ran, from its first speech to its end. Every
        // window below is measured to its start, not to its judging after it
        // ended: a follow-up begun 9 s after the lamp's words and spoken for
        // 13 s was held as no conversation going on (lamp-3e83 on 30 Oct,
        // Jarvis and Migrate's launch finding 2 on #3997). The moment from
        // its end to its judging is left in, so a window ends no later.
        // Only with `PAI_WINDOW_FROM_START=on`, on in the product since its
        // played check on 31 Oct (#4604); off, measured to the judging as before.
        let line_ran = Duration::from_micros(ended.saturating_sub(onset_us));
        let ran_for = if self.from_start {
            line_ran
        } else {
            Duration::ZERO
        };
        let at_start = |ago: Option<Duration>| ago.map(|ago| ago.saturating_sub(ran_for));
        let said_going_on =
            at_start(said_ago).is_some_and(|ago| ago <= crate::thread::GOING_ON_FOR);
        let said_until_us = if but {
            eprintln!(
                "pai-voice second: request {request}: the lamp's answers to {} requests (the newest {:?}), let out only as the conversation going on, keep no conversation going (non-renewing answers)",
                self.chain.len(),
                self.chain.last(),
            );
            self.said_until_free_us
        } else {
            self.said_until_us
        };
        // A new person at the lamp begins a new session, as on Live.
        if self.session_for.as_ref() != Some(&person) {
            if self.session_for.is_some() {
                self.session += 1;
            }
            self.session_for = Some(person);
            // One person's held lines keep nothing of the next one's
            // (the Reviewer-lead's P3 on #4534).
            self.held_in_conversation_us = None;
            self.after_remark = false;
        }
        // Going on from the lamp's own words, or from the person's last call
        // let out (#1712: on lamp-4ace on 19 Oct the owner's next lines came
        // before the lamp's answers were said, and were held as no
        // conversation).
        let called_ago = carried_call(self.call_for(request, (began, ended)), closed_at)
            .map(|at| now.saturating_duration_since(at));
        // From the end of what the lamp said, not from when its answer began,
        // which the thread keeps (#1712, the first builder at 19:21: "And what
        // about tomorrow?" 18 s after the weather line, a long answer, was
        // held in a busy room).
        let said_ago = to_the_end(said_ago, ended_ago(said_until_us, monotonic_us()));
        // `PAI_REMARK_ABOUT_IT`: from a remark held in the conversation,
        // as from words the lamp said then (#4175).
        let held_ago = self
            .held_in_conversation_us
            // Forgetting removes the thread's words: no held line revives
            // them, nor keeps them past `HELD_KEEPS_FOR`.
            .filter(|_| self.remark_about_it && said_ago.is_some_and(|ago| ago <= HELD_KEEPS_FOR))
            .map(|at| Duration::from_micros(monotonic_us().saturating_sub(at)));
        let said_ago = match (said_ago, held_ago) {
            (Some(said), Some(held)) => Some(said.min(held)),
            (said, held) => said.or(held),
        };
        let said_going_on = said_going_on
            || at_start(held_ago).is_some_and(|ago| ago <= crate::thread::GOING_ON_FOR);
        // A skill's yes awaited after its say-back said whole (#6749 C): the
        // thread's window counts from the end of that answer as played, not
        // from its start, in a busy room too, and the line answers the
        // lamp's own ask. A long read-back and a repair used up the 45 s
        // from the answer's start, and the "Yes." 8 s after its end was
        // held (9adf, 13 Nov).
        let yes_awaited = crate::skill_write_yes::answer_awaited(request, now);
        let yes_going_on =
            yes_awaited && at_start(said_ago).is_some_and(|ago| ago <= crate::thread::GOING_ON_FOR);
        if yes_going_on && !said_going_on {
            eprintln!(
                "pai-voice second: request {request}: a skill's yes is awaited: the conversation goes on {} s from the end of its say-back as played (#6749)",
                crate::thread::GOING_ON_FOR.as_secs()
            );
        }
        let said_going_on = said_going_on || yes_going_on;
        // `PAI_FOLLOW_UPS`: 20 s from the end of the lamp's words, not the
        // thread's 45 s from its answer's start ([`thread_window_kept`]).
        let thread_kept = thread_window_kept(
            self.follow_ups,
            said_going_on,
            at_start(said_ago),
            yes_going_on,
        );
        let going_on = going_on_from(thread_kept, at_start(said_ago), at_start(called_ago));
        if said_going_on && !going_on {
            eprintln!(
                "pai-voice second: request {request}: the thread's {} s from the answer's start don't count, only {} s from the end of the lamp's words (PAI_FOLLOW_UPS)",
                crate::thread::GOING_ON_FOR.as_secs(),
                AFTER_THE_LAMPS_WORDS.as_secs()
            );
        }
        // `PAI_NAME_OR_FOLLOW_UP`: whether the line is a follow-up begun
        // while the lamp's words played or soon after them, or its call,
        // however long it went on; in a busy room such a line, and only
        // such a line, goes on (`ended`, below).
        let began_ago = Duration::from_micros(monotonic_us().saturating_sub(onset_us));
        let followed_up = !self.name_or_follow_up || follows_up(said_ago, called_ago, began_ago);
        // What a busy room goes on by: the thread's window or the call,
        // never the quiet room's 20 s after the words (`went_on_told`).
        let thread_or_call =
            said_going_on || at_start(called_ago).is_some_and(|ago| ago <= CALL_CARRIES_FOR);
        let mut left_alone = None;
        let mut signs = Signs {
            room: crate::room_told::Room::Unknown,
            going_on,
            lamp_asked: lamp_asked || yes_awaited,
            turned: None,
            names: Vec::new(),
            near: self
                .levels
                .as_ref()
                .filter(|_| self.near_sign)
                .and_then(|levels| levels.lock().ok())
                .is_some_and(|levels| {
                    levels.iter().any(|(at, rise)| {
                        (began..=ended).contains(at) && *rise >= crate::attention::near_rise_db()
                    })
                }),
            continues_from: None,
            soft_lead_us: 0,
        };
        // The route's own room as the only voice, as the Live worker reads
        // its own (`attention_now`): with people talking past the lamp since
        // it last spoke, no conversation is going on.
        let mut talked_past = false;
        if self.keeps_room
            && let Ok(mut room) = crate::room_told::room().lock()
        {
            signs.room = room.at(monotonic_us());
            left_alone = Some(room.left_alone_since_spoke());
            // `PAI_REMARK_ABOUT_IT`: lines held as someone else's end
            // nothing of the person's own conversation (#4175); the verdict
            // reads the line's own voice ([`Self::voice_going_on_in`]).
            talked_past = room.talked_past_the_lamp()
                && !(self.remark_about_it && room.ended_only_by_another_voice());
            signs.going_on &= !talked_past;
        }
        let switch = self.name_or_follow_up;
        let follow_up_renews = self.follow_up_renews;
        let busy_going_on_for = self.busy_going_on_for();
        let goes = followed_up && !talked_past;
        let ended = |mut signs: Signs| {
            // `PAI_NAME_OR_FOLLOW_UP`, in a busy room: a line is in the
            // conversation going on when it began while the lamp's words
            // played, or within `FOLLOW_UP_FOR` of their end or of its call,
            // however long it then went on, and nobody has talked past the
            // lamp since it spoke. The windows read as it is judged (the
            // thread's, a busy room's 15 s) don't decide: on lamp-52e6 on 22
            // Oct, follow-ups begun about 7 s after their asks, as the
            // answers played, went unanswered.
            if switch && signs.room == crate::room_told::Room::Busy {
                signs.going_on = goes || yes_going_on && !talked_past;
                if !followed_up {
                    let after = |ago: Option<Duration>| {
                        ago.map_or("never".to_owned(), |ago| {
                            format!("{} s", ago.saturating_sub(began_ago).as_secs())
                        })
                    };
                    eprintln!(
                        "pai-voice second: request {request}: no conversation going on: in a busy room, the line began {} after the lamp's words ended and {} after its call, past the {} s a follow-up has (PAI_NAME_OR_FOLLOW_UP)",
                        after(said_ago),
                        after(called_ago),
                        crate::name_or_follow_up::seconds(crate::name_or_follow_up::follow_up_for())
                    );
                } else if talked_past {
                    eprintln!(
                        "pai-voice second: request {request}: no conversation going on: in a busy room, people have talked past the lamp since it last spoke (PAI_NAME_OR_FOLLOW_UP)"
                    );
                }
                return signs;
            }
            // `PAI_BUSY_FOLLOW_UP_RENEWS` (#7332): the busy room's 15 s
            // are measured as the conversation's are (`at_start`): a line
            // begun inside them and judged after them goes on.
            let (said_ago, called_ago) = if follow_up_renews {
                (at_start(said_ago), at_start(called_ago))
            } else {
                (said_ago, called_ago)
            };
            went_on_told(
                request,
                signs,
                said_ago,
                called_ago,
                left_alone,
                (thread_or_call, yes_going_on),
                line_ran,
                busy_going_on_for,
            )
        };
        let Some((bus, names)) = &mut self.bus else {
            return ended(signs);
        };
        if !self.keeps_room {
            signs.room = crate::bus_out::room_now(bus);
        }
        signs.turned = crate::bus_out::someone_turned_to_lamp(bus);
        // The faces in the newest look, read for switches that
        // count them: the line's room, for a join on no sign of a second
        // person (`PAI_JOIN_CUT_WORDS`, [`Self::keeping_line_rooms`]); and
        // two in view are two people at the lamp, so the room is busy at
        // once (`PAI_NAME_OR_FOLLOW_UP`).
        let in_view = (self.name_or_follow_up || self.rooms.is_some())
            .then(|| crate::bus_out::faces_in_view(bus))
            .flatten();
        if self.rooms.is_some() {
            self.in_view = Some((request, in_view));
        }
        let two_faces = in_view.is_some_and(|faces| faces >= 2);
        if self.name_or_follow_up && two_faces {
            if self.keeps_room
                && let Ok(mut room) = crate::room_told::room().lock()
                && room.two_people(monotonic_us())
            {
                eprintln!(
                    "pai-voice second: request {request}: two faces in view: the room is busy (PAI_NAME_OR_FOLLOW_UP)"
                );
            }
            signs.room = crate::room_told::Room::Busy;
        }
        let now_us = monotonic_us();
        let now_ms = unix_ms(SystemTime::now());
        for _ in 0..NAMES_READ {
            let Ok(Some(message)) = names.recv(Duration::ZERO) else {
                break;
            };
            if let Ok(name) = message.parse::<pai_msgs::NameHeard>() {
                // Its publisher's monotonic clock is its own: dated by the
                // wall clock both share.
                let ago_ms =
                    now_ms.saturating_sub(message.header.at_unix_ms) + u64::from(name.ago_ms);
                signs
                    .names
                    .push((now_us.saturating_sub(ago_ms * 1_000), name.score));
            }
        }
        ended(signs)
    }

    /// The rule's verdict on a spoken turn: why it is not answered, or
    /// nothing.
    pub(crate) fn judge(
        &mut self,
        request: u64,
        (began_us, ended_us): (u64, u64),
        heard: &str,
        signs: Signs,
    ) -> Option<&'static str> {
        self.said_over(request, (began_us, ended_us));
        // The head's taps taken since the last verdict (#9641): one let go
        // by the line's start is given before it, so its window
        // (`attention::TAPPED_BEFORE_US`) is judged from that start; one
        // after, once the line's end is known, so only one let go in its
        // sound calls it, as a tap on Live while the line is in hand does.
        let tapped = self
            .taps
            .as_ref()
            .and_then(|taps| taps.lock().ok().map(|mut taps| std::mem::take(&mut *taps)))
            .unwrap_or_default();
        let attention = &mut self.attention;
        for &at in tapped.iter().filter(|&&at| at <= began_us) {
            attention.head_tapped(at);
        }
        // What the engine gave: a request going on from one cut short has
        // that one's words in front of its own (#1168).
        let whole = heard;
        // Each turn is its own session here. One going on from the request
        // begun just before it, when the rule judged that one last, keeps
        // what the rule knew of it (its name, the words so far, whether it
        // was close), as on the Live route. Anything else, a request never
        // judged among them, is judged fresh (the reviewer on #1226).
        let (session, heard) = match self
            .judged
            .as_ref()
            .filter(|(last, _, _, _)| signs.continues_from == Some(*last))
        {
            Some((_, session, before, _)) => {
                attention.continued_at_led(request, *session, began_us, signs.soft_lead_us);
                // The engine put the words going on from in front of these
                // (#1168); the rule keeps them already, so it is given only
                // this request's own (the reviewer on #1226).
                // Its leading space kept: the rule's text goes on from the
                // first half's words (Fourth on #1262: "HeyLamp, …").
                let own = heard.strip_prefix(before.trim()).unwrap_or(heard);
                // ponytail: a chain whose first link was never judged keeps
                // that link's words in `before`, the strip misses, and the
                // rule reads the joined words as before this (Fourth on #1262).
                (*session, own)
            }
            None => {
                attention.began_at_led(request, self.session, began_us, signs.soft_lead_us);
                (self.session, heard)
            }
        };
        self.judged = Some((request, session, heard.to_owned(), whole.to_owned()));
        let named_faced =
            self.named_always && named_to_a_face(&signs.names, began_us, heard, signs.turned);
        self.named_faced = named_faced.then_some(request);
        attention.ended(request, ended_us);
        for &at in tapped.iter().filter(|&&at| at > began_us) {
            attention.head_tapped(at);
        }
        // Where the newest hearing began against the line's sound, for the
        // journal: what `attention::NAME_AT_THE_START_US` is set from.
        let name_into_ms = signs
            .names
            .iter()
            .map(|(at, _)| (*at as i64 - began_us as i64) / 1_000)
            .max();
        // And where the first that counts for the line began: the one its
        // start is judged by (`Attention::name_heard_scored`).
        let name_first_ms = signs
            .names
            .iter()
            .filter(|(at, _)| crate::attention::hearing_counts_for_line(*at, began_us, ended_us))
            .map(|(at, _)| (*at as i64 - began_us as i64) / 1_000)
            .min();
        // The soft start's lead, said beside both so a lamp run reads where
        // a hearing began against the line's usual start too (#4226).
        let soft_lead = if signs.soft_lead_us > 0 {
            format!(" ({} ms of soft lead)", signs.soft_lead_us / 1_000)
        } else {
            String::new()
        };
        // `PAI_NAME_SIGN_TIED`: whether the voice rose close while a sure
        // hearing counted for the line was said (#8092).
        let near_at_the_name = signs.near
            && near_at_a_hearing(self.levels.as_ref(), &signs.names, (began_us, ended_us));
        attention.set_near_at_the_name(near_at_the_name);
        for (at_us, score) in signs.names {
            attention.name_heard_scored(at_us, score);
        }
        attention.heard(heard);
        // A read-back asks for an answer, however its last sentence reads
        // (`services::answer_awaited`).
        let lamp_asked = signs.lamp_asked || crate::services::answer_awaited(heard);
        attention.lamp_asked(lamp_asked);
        let busy = signs.room == crate::room_told::Room::Busy;
        attention.set_room_busy(busy);
        attention.set_near(signs.near);
        // `PAI_NAME_REPEAT_NOT_A_CALL=on`: the name opening words that
        // repeat the line before's end is no call by its text (#3923).
        if let Some((count, gap_us)) = attention.call_taken_as_a_repeat() {
            eprintln!(
                "pai-voice second: request {request}: its first {count} words repeat the end of the line before it (begun {} ms after that line ended): its name there is not taken as a call by its text (PAI_NAME_REPEAT_NOT_A_CALL)",
                gap_us / 1_000
            );
        }
        // Said to the lamp from close to it, over the line's sound, judged
        // once as the Live worker judges it as the sound ends.
        if let Some(looks) = self.addressed.as_mut()
            && let Some(in_hand) = attention.in_hand()
        {
            let now = monotonic_us();
            let none = std::collections::VecDeque::new();
            let rises = self.levels.as_ref().and_then(|levels| levels.lock().ok());
            let looks = looks.lock().ok();
            let mut said = crate::addressed::judge(
                in_hand,
                rises.as_deref().unwrap_or(&none),
                looks
                    .as_deref()
                    .unwrap_or(&crate::addressed::Looks::default()),
                now,
            );
            // How alike its voice is to the conversation's asker's: told to
            // the Policy, read by no rule (#4306).
            let going_on = crate::thread::current(self.thread.as_deref(), |thread| {
                thread.going_on(Instant::now())
            })
            .unwrap_or_default();
            said.like_asker =
                crate::addressed::like_asker(self.voices.as_mut(), said.request, going_on);
            attention.set_addressed(said.addressed);
            if said.addressed {
                eprintln!("pai-voice second: request {request}: said to the lamp from close to it");
            }
        }
        // The night's bars, as the Live worker reads them before each
        // verdict (`provider_worker.rs`): only with the day's own bars, and
        // otherwise every hour was judged as day (Tests and the first
        // builder on #1712, 20:22 and 20:29).
        if attention.judges_by_day() {
            attention.set_night((self.night)());
        }
        // `PAI_NAME_SECOND_SIGN=on`: the name heard only in the room's
        // sound needs a second sign; the eyes are read for it whatever the
        // rule's form.
        let said_to_a_person = self.attention.start_said_to_a_person();
        if let Some(word) = self.attention.person_word_a_sure_start_passed() {
            eprintln!(
                "pai-voice second: request {request}: pai-name heard the name sure at the line's start (began {} ms into the line{soft_lead}); its first word, set off, said to a person (\"{word}\"), does not take it (PAI_NAME_SURE_OVER_A_PERSON_WORD)",
                name_into_ms.map_or_else(|| "?".to_owned(), |ms| ms.to_string())
            );
        }
        if self.attention.weigh_the_name(signs.turned, signs.going_on) {
            if self.attention.name_dropped_without_hey() {
                eprintln!(
                    "pai-voice second: request {request}: its name, heard only in the room's sound (began {} ms into the line{soft_lead}), counts for nothing: a call is \"Hey Lamp\" at the line's start (PAI_NAME_HEY_ONLY)",
                    name_into_ms.map_or_else(|| "?".to_owned(), |ms| ms.to_string())
                );
            } else if self.attention.name_dropped_by_near() {
                eprintln!(
                    "pai-voice second: request {request}: its name, heard only in the room's sound (began {} ms into the line{soft_lead}), counts for nothing: the opening was ruled out, or its one word, with no face turned, doesn't sound like the name, and that verdict wins over every second sign; the model is not told it was heard (PAI_NAME_SIGN_TIED, #8092)",
                    name_into_ms.map_or_else(|| "?".to_owned(), |ms| ms.to_string())
                );
            } else if self.attention.name_dropped_as_anothers() {
                eprintln!(
                    "pai-voice second: request {request}: its name, heard only in the room's sound (began {} ms into the line{soft_lead}), counts for nothing: its call word is another person's name and no face is turned to the lamp; the model is not told it was heard (PAI_NAME_NOT_ANOTHERS, #8114)",
                    name_into_ms.map_or_else(|| "?".to_owned(), |ms| ms.to_string())
                );
            } else if self.attention.name_dropped_as_unsure() {
                eprintln!(
                    "pai-voice second: request {request}: its name, heard only in the room's sound under a sure hearing (began {} ms into the line{soft_lead}), counts for nothing: no face is turned to the lamp and its words don't call it; its start or closeness is not enough; the model is not told it was heard (#8136)",
                    name_into_ms.map_or_else(|| "?".to_owned(), |ms| ms.to_string())
                );
            } else if self.attention.name_dropped_as_short() {
                eprintln!(
                    "pai-voice second: request {request}: its name, heard only in the room's sound (began {} ms into the line{soft_lead}), counts for nothing on a line of one or two words, not a question, with no word written for the name and no conversation going on; the model is not told it was heard (PAI_NAME_SECOND_SIGN, #7891)",
                    name_into_ms.map_or_else(|| "?".to_owned(), |ms| ms.to_string())
                );
            } else if let Some(word) = said_to_a_person {
                eprintln!(
                    "pai-voice second: request {request}: pai-name heard the name at the line's start (began {} ms into the line{soft_lead}), but its first word, set off, is said to a person (\"{word}\"), and nothing else shows it was called: not counted; the model is not told it was heard (PAI_NAME_SAID_TO_A_PERSON)",
                    name_into_ms.map_or_else(|| "?".to_owned(), |ms| ms.to_string())
                );
            } else {
                eprintln!(
                    "pai-voice second: request {request}: its name, heard only in the room's sound, counts for nothing alone: nobody turned to the lamp, not said close to it, its words not calling it, its hearing not at the line's start (began {} ms into the line{soft_lead}); the model is not told it was heard (PAI_NAME_SECOND_SIGN)",
                    name_into_ms.map_or_else(|| "?".to_owned(), |ms| ms.to_string())
                );
            }
            // The name note goes with the name (`heed_signs`), but for a
            // line whose words call the lamp (#8136).
            if self.attention.name_note_kept() {
                eprintln!(
                    "pai-voice second: request {request}: its words call the lamp: the model is still told its name was heard (#8136)"
                );
            } else {
                self.noted = Some((request, None));
            }
        } else {
            // Which second sign let the name count, never the words (#3945:
            // a "Ma'am, …" line let out with nothing saying why).
            if self.attention.name_kept_as_sure() {
                eprintln!(
                    "pai-voice second: request {request}: the opening was ruled out, but pai-name heard it near by the line's start at the sure score or more, and the room is not busy or a face is turned to the lamp: its hearing is weighed by its second signs (PAI_NAME_SIGN_TIED, #8092)"
                );
            }
            let signs = self.attention.second_signs();
            if !signs.is_empty() {
                eprintln!(
                    "pai-voice second: request {request}: its name, heard in the room's sound, counts by: {} (PAI_NAME_SECOND_SIGN)",
                    signs.join(", ")
                );
            }
            if let (Some(first), Some(newest)) = (name_first_ms, name_into_ms) {
                // Every hearing weighed is dated too, not only one dropped,
                // so `attention::NAME_AT_THE_START_US` can be set from both
                // (#4226).
                eprintln!(
                    "pai-voice second: request {request}: pai-name's hearing began {first} ms into the line{soft_lead} (the newest {newest} ms); the line's start is up to {} ms",
                    crate::attention::NAME_AT_THE_START_US / 1_000
                );
            }
        }
        let turned = signs.turned.filter(|_| self.strict);
        let (going_on, other_voice, same_voice, likeness) =
            self.voice_going_on_in(request, signs.going_on, busy);
        let (speakers, turned_speakers) =
            speakers_between(self.eyes.as_ref(), self.looks_read, began_us, ended_us);
        // `PAI_BUSY_FOLLOW_UP_RENEWS` (#7332): a question held just before
        // this line, said by the same speaker (one face, the same; or both
        // in the conversation's voice), is no question to someone else that
        // this line answers (`attention::AFTER_QUESTION`): on lamp-74ff the
        // owner's held "…?" made the owner's next line held as its reply.
        if self.follow_up_renews {
            if self.attention.after_a_question()
                && self
                    .last_speakers
                    .as_ref()
                    .is_some_and(|(before, before_same)| {
                        spoken_by_the_caller_alone(before, &speakers) || *before_same && same_voice
                    })
            {
                eprintln!(
                    "pai-voice second: request {request}: the question held just before it was the same speaker's: no reply to someone else (PAI_BUSY_FOLLOW_UP_RENEWS)"
                );
                self.attention.carried_past_a_question();
            }
            self.last_speakers = Some((speakers.clone(), same_voice));
        }
        // `PAI_NAME_OR_FOLLOW_UP`: a line in another voice than the
        // conversation's is a second person at the lamp, so the room is busy
        // now, for this line's verdict as well as the next ones'.
        let room = if self.name_or_follow_up && other_voice {
            if self.keeps_room
                && let Ok(mut told) = crate::room_told::room().lock()
                && told.two_people(monotonic_us())
            {
                eprintln!(
                    "pai-voice second: request {request}: another voice than the conversation's: the room is busy (PAI_NAME_OR_FOLLOW_UP)"
                );
            }
            crate::room_told::Room::Busy
        } else {
            signs.room
        };
        let busy = room == crate::room_told::Room::Busy;
        // `PAI_JOIN_CUT_WORDS`: who spoke it and how the room was, for a
        // join on no sign of a second person.
        self.keep_spoken(
            request,
            &speakers,
            (room, signs.going_on),
            other_voice,
            likeness,
        );
        let seen = Seen {
            began_us,
            ended_us,
            room,
            going_on,
            other_voice,
            same_voice,
            turned,
            busy,
            lamp_asked,
            speakers,
            turned_speakers,
            heard: heard.to_owned(),
            named_faced,
            likeness,
        };
        // The conversation's window over (none going on, whoever spoke):
        // the caller's faces go with it, before a call sets them again.
        if !signs.going_on {
            self.caller_faces.clear();
            if let Some(before) = self.before_let_out.as_mut() {
                before.caller_faces.clear();
            }
        }
        self.verdict(request, &seen)
    }

    /// With `PAI_MEMORY_FOLLOWS_FACE`, the line `request`'s voice print and
    /// the faces seen speaking it, kept for whether it was the caller's
    /// ([`crate::follows_face`]); and the prints come since for lines kept
    /// before. In memory only.
    fn marking_the_line(&mut self, request: u64, seen: &Seen) {
        if !crate::follows_face::on() {
            return;
        }
        let Ok(mut lines) = crate::follows_face::LINES_HEARD.lock() else {
            return;
        };
        self.filling_the_prints(&mut lines);
        let line = crate::follows_face::Line {
            print: self
                .voices
                .as_mut()
                .and_then(|voices| voices.print_of(request)),
            faces: seen.speakers.clone(),
        };
        lines.mark(request, line);
    }

    /// The prints come since for the lines kept without one.
    fn filling_the_prints(&mut self, lines: &mut crate::follows_face::Lines) {
        let Some(voices) = self.voices.as_mut() else {
            return;
        };
        for waiting in lines.unprinted() {
            if let Some(came) = voices.print_of(waiting) {
                lines.printed(waiting, came);
            }
        }
    }

    /// With `PAI_MEMORY_FOLLOWS_FACE`, for the Days writer before it
    /// weighs a move (`follows_face::fill_prints`): the prints come since
    /// filled in, and whether the line `request`'s is still on its way.
    fn prints_filled(&mut self, request: u64) -> bool {
        let Ok(mut lines) = crate::follows_face::LINES_HEARD.lock() else {
            return false;
        };
        self.filling_the_prints(&mut lines);
        lines.of(request).is_some_and(|line| line.print.is_none())
            && self
                .voices
                .as_ref()
                .is_some_and(|voices| voices.print_coming(request))
    }

    /// The verdict on `request`, seen as `seen`, said and kept.
    fn verdict(&mut self, request: u64, seen: &Seen) -> Option<&'static str> {
        // `PAI_DECLINE_SILENT`: where talk not for the lamp may be, read
        // before its let-out changes the caller's faces (#3945).
        // Kept per request: a line judged again keeps only its newest answer.
        self.others_may_talk.retain(|&held| held != request);
        if others_may_talk(seen, &self.caller_faces) {
            if self.others_may_talk.len() == SPOKE_KEPT {
                self.others_may_talk.pop_front();
            }
            self.others_may_talk.push_back(request);
        }
        let why = self.judged_verdict(request, seen);
        // The last line held as a remark about the lamp, for `voice/remarked`
        // (#4175): Expression's small glance.
        if why == Some(crate::remark_about_it::HELD) {
            self.remarked = Some(request);
            self.after_remark = true;
        }
        // A held remark keeps, not ends, the person's conversation (#4175):
        // on lamp-4ace on 29 Oct (`rUTNR-2031`) "That lamp is cute.", held,
        // renewed nothing, and the owner's next lines, after the colleagues'
        // talk, were held as no conversation; answered with the switch off,
        // it had renewed the window.
        // So does a line held as another voice's (#4175, d10 to d12).
        if self.remark_about_it
            && ([
                Some(crate::remark_about_it::HELD),
                Some(crate::remark_about_it::AFTER_A_REMARK),
            ]
            .contains(&why)
                || (why.is_some() && seen.other_voice))
        {
            let now = Instant::now();
            let said_ago = crate::thread::current(self.thread.as_deref(), |thread| {
                thread.said_last_ago_but(now, &self.chain)
            })
            .flatten();
            // From the lamp's own words, never only from the last renewal:
            // a chain of held lines keeps it at most `HELD_KEEPS_FOR` after
            // them (the Reviewer-lead's P2 on #4534).
            let in_conversation = said_ago.is_some_and(|ago| ago <= crate::thread::GOING_ON_FOR)
                || (said_ago.is_some_and(|ago| ago <= HELD_KEEPS_FOR)
                    && self.held_in_conversation_us.is_some_and(|at| {
                        Duration::from_micros(monotonic_us().saturating_sub(at))
                            <= crate::thread::GOING_ON_FOR
                    }));
            if in_conversation {
                eprintln!(
                    "pai-voice second: request {request}: held, said while a conversation with the lamp was going on: it goes on from here, as its answer would have renewed it (PAI_REMARK_ABOUT_IT)"
                );
                self.held_in_conversation_us = Some(monotonic_us());
            }
        }
        why
    }

    /// Whether the last line held as a remark about the lamp was `request`.
    #[cfg(test)]
    pub(crate) fn remarked(&self, request: u64) -> bool {
        self.remarked == Some(request)
    }

    fn judged_verdict(&mut self, request: u64, seen: &Seen) -> Option<&'static str> {
        self.marking_the_line(request, seen);
        let someone_else = self.someone_else(seen);
        let after_remark = std::mem::take(&mut self.after_remark);
        // #3945: whether only one person is at the lamp (no other voice, no
        // face speaking it but the caller's, at most one face in view), read
        // only for a line opening with a set-off name that is also a word
        // ("May, what would you do?"), so the eyes are read for no other.
        // One person must be seen: with no fresh look (the camera closed for
        // privacy, the eyes stopped, the look expired) nobody knows how many
        // are there, and the name stays a name (Reviewer-three's P2 on #4460).
        // With `PAI_ONE_AS_LAMP=on`, also for a line opening with "Wang,"
        // or "Lung,", Deepgram's words for "Lamp," that are names (#4710).
        let one_person = (crate::attention::opens_with_a_name_also_a_word(&seen.heard)
            || self.attention.counts_one_as_the_lamp()
                && crate::attention::opens_with_a_name_needing_a_sign(&seen.heard))
            && !seen.other_voice
            && !someone_else
            && seen.speakers.len() <= 1
            && self
                .bus
                .as_ref()
                .and_then(|(bus, _)| crate::bus_out::faces_in_view(bus))
                .is_some_and(|faces| faces <= 1);
        // pai-name's best near hearing at the line's start, read before the
        // rule.
        let shadow_near = if self.simple_call && self.name_words_shadow {
            let near = self.near_name_within(seen.began_us, crate::attention::HEY_AT_THE_START_US);
            #[cfg(test)]
            let near = near.or(self.name_words_near.take());
            near
        } else {
            None
        };
        // The same caller: the line's likeness to its caller, read before
        // the rule holds the attention.
        let caller = if self.same_caller.is_some() {
            self.caller_of(request)
        } else {
            crate::second_provider::same_caller::Caller::NoPrints
        };
        let attention = &mut self.attention;
        attention.one_person_present(one_person);
        let (heard, busy, lamp_asked, turned) =
            (seen.heard.as_str(), seen.busy, seen.lamp_asked, seen.turned);
        // The walk Lamp leads by voice (#8871): while its ask waits, the
        // person's plain answer is the walk's own conversation going on,
        // however long after the lamp's words; another voice's is not.
        let walk_holds = crate::onboarding::walk_v2::holds_answer(seen.other_voice);
        if walk_holds && !seen.going_on {
            eprintln!(
                "pai-voice second: request {request}: the setup walk's ask waits for its answer: taken as said to the lamp"
            );
        }
        let mut verdict = attention.first_output_busy(
            request,
            seen.room,
            seen.going_on || walk_holds,
            self.strict,
            turned,
        );
        if attention.news_reply_held() {
            eprintln!(
                "pai-voice second: request {request}: {}, but said_to_me held it: not a reply (PAI_NEWS_REPLY_HEEDS_HELD)",
                crate::attention::AFTER_NEWS
            );
        }
        let alone = attention.played_on_the_conversation_alone();
        let after_news = attention.played_after_news();
        // Or just after its answer ended (Sixth's item 6 on #4710).
        let stop_over_the_lamp = self.spoken_stops
            && (self.began_over == Some(request) || self.began_just_after == Some(request))
            && crate::spoken_stop::is_stop_request(heard);
        if lone_words_held(self.short_replies_carry, alone, heard, stop_over_the_lamp) {
            verdict = Some(crate::attention::Verdict::Hold(LONE_WORDS));
        }
        // In a busy room, a conversation going on is the one the lamp
        // answered (#2191): a reply to its question, or, with the same-voice
        // check, the conversation's own voice. Office talk after a named
        // answer is neither. Not `alone`, which needs `PAI_SPOKEN_TO`.
        if self.going_on_same_one
            && busy
            && attention.played_only_as_going_on()
            && matches!(verdict, Some(crate::attention::Verdict::Play(_)))
            && !lamp_asked
            && !seen.same_voice
        {
            verdict = Some(crate::attention::Verdict::Hold(
                crate::going_on_same_one::HELD,
            ));
        }
        // In a busy room, the lamp talked about is not the lamp talked to
        // (#4175): "That lamp is cute." between two colleagues, let out for
        // the name heard, with no face turned to it, no tap and no call in
        // its words, gets no words.
        let name_alone = busy
            && (attention.played_for_its_name() || attention.played_for_near())
            && !attention.called_in_its_words()
            && !attention.tapped()
            && turned != Some(true)
            && !seen.named_faced
            && !lamp_asked;
        if self.remark_about_it
            && name_alone
            && !seen.going_on
            && crate::remark_about_it::talked_about(heard)
        {
            verdict = Some(crate::attention::Verdict::Hold(
                crate::remark_about_it::HELD,
            ));
        }
        // An answer let out for the name in the room's sound alone opens no
        // conversation (#4175): the next line needs a sign of its own. A
        // conversation already going on is renewed as before (the Tests
        // lane's P3 on #4201).
        let opens_nothing =
            self.remark_about_it && name_alone && !seen.going_on && attention.played_for_its_name();
        // In a busy room, a line going on that turns to someone else ends
        // the conversation for that line (#3882): "Can you pass me the
        // charger?" to a colleague, after the lamp's answer. A reply to the
        // lamp's own question is the person's answer, whatever it says.
        if self.turned_away
            && busy
            && attention.played_only_as_going_on()
            && matches!(verdict, Some(crate::attention::Verdict::Play(_)))
            && !lamp_asked
            && crate::turned_away::turns_to_another(heard)
        {
            verdict = Some(crate::attention::Verdict::Hold(crate::turned_away::HELD));
        }
        // The line right after a remark held about the lamp, let out only as
        // the conversation going on, carries on that talk to someone else
        // unless it is in the conversation's own voice or answers the
        // lamp's question (#4175, d10).
        // A line that asks the lamp anything ("Anyway, set a timer.") goes
        // on: without a voice print it may be the person's own (the
        // Reviewer-lead's P2 on #4534).
        if self.remark_about_it
            && after_remark
            && attention.played_only_as_going_on()
            && matches!(verdict, Some(crate::attention::Verdict::Play(_)))
            && !lamp_asked
            && !seen.same_voice
            && !heard
                .split_inclusive(['.', '!', '?', ';', ','])
                .any(crate::remarks::asks_in)
        {
            verdict = Some(crate::attention::Verdict::Hold(
                crate::remark_about_it::AFTER_A_REMARK,
            ));
        }
        // A stop said over the lamp's answer is not a short line of a busy
        // room's either (the Reviewer-lead's P2 on #4019).
        if busy
            && !stop_over_the_lamp
            && let Some(crate::attention::Verdict::Play(why)) = verdict
        {
            verdict = busy_bar(why, heard, lamp_asked)
                .map(crate::attention::Verdict::Hold)
                .or(verdict);
        }
        // #2191: begun with the lamp's name, said to a face turned to the
        // lamp, a line is not held by the strict busy rule or `busy_bar`;
        // any other hold (`LONE_WORDS`, an unclear language) stands.
        if busy
            && seen.named_faced
            && let Some(crate::attention::Verdict::Hold(why)) = verdict
            && [
                crate::attention::BUSY_NAMED_UNTURNED,
                crate::attention::BUSY_UNCALLED,
                crate::attention::BUSY_TURNED_ALONE,
                BUSY_SHORT,
                BUSY_TURNED,
            ]
            .contains(&why)
        {
            eprintln!(
                "pai-voice second: request {request}: held as \"{why}\" no longer: it began with the lamp's name, said to a face turned to the lamp (PAI_NAMED_ALWAYS)"
            );
            verdict = Some(crate::attention::Verdict::Play(NAMED_TO_A_FACE));
        }
        // `PAI_SIMPLE_CALL` (the product owner, 27 Nov 2026: "a simple 'hey
        // lamp' + 20s renewing"): one rule decides, and every hold and
        // let-out above is set aside. What follows keeps no sign of them: no
        // line is let out only as the conversation going on, none is someone
        // else's or opens nothing, none waits on a face, and every answer
        // renews the window.
        let simple = self.simple_call;
        let settled = self
            .settled
            .as_ref()
            .and_then(|settled| settled.now(request));
        if simple {
            // `PAI_NAME_WORDS` (#9697): whether the hearing in the line's
            // window is a call is the words rule's, before the one rule
            // reads it. With no step of pai-name's there it has nothing to
            // rule on, and a hearing pai-name said all the same is no call.
            if let Some(rule) = self.name_rule.clone() {
                match rule.rule(request, seen.began_us) {
                    Some((score, Ok(_))) => attention.named_by_the_words_rule(score),
                    Some((_, Err(_))) => attention.name_turned_down_by_the_words_rule(),
                    None => {
                        attention.name_turned_down_by_the_words_rule();
                    }
                }
            }
            // Who is answered is `pai-call`'s to say, and the turn waited
            // for it (`crate::settled`).
            let own = match (&settled, &self.settled) {
                (Some(settled), _) => crate::settled::answered(settled),
                (None, Some(_)) => crate::attention::Verdict::Hold(crate::settled::NO_LINE),
                (None, None) => Self::simple_verdict(
                    attention,
                    self.said_until_us,
                    self.called_at,
                    seen.began_us,
                    &seen.heard,
                ),
            };
            // #10529: the score describes a follow-up but cannot veto it.
            if let Some(gate) = self.same_caller.as_ref()
                && own == crate::attention::Verdict::Play(SIMPLE_GOING_ON)
            {
                let voiced = gate.voiced_of(request);
                let path = SIMPLE_GOING_ON;
                eprintln!(
                    "{}",
                    crate::second_provider::same_caller::line(
                        &crate::second_provider::same_caller::Judged {
                            request,
                            path,
                            caller,
                            turned: seen.turned,
                            line_ms: seen.ended_us.saturating_sub(seen.began_us) / 1_000,
                            voiced,
                            confidence: crate::second_provider::same_caller::confidence_of(request),
                            words_ended_ago_ms: self
                                .said_until_us
                                .map(|until| seen.began_us.saturating_sub(until) / 1_000),
                            acts: gate.own_acts(seen.began_us),
                        },
                    )
                );
            }
            // `PAI_NAME_WORDS_SHADOW` (#9697): the hearing at the line's
            // start beside what its words began with, as counts in the
            // journal. Never a word, and the verdict stands.
            if self.name_words_shadow
                && let Some(hearing) = crate::second_provider::name_words::hearing(
                    attention.heard_at_the_start(),
                    shadow_near,
                )
            {
                // Prefer the original transcript for the diagnostic counts.
                let began = crate::second_provider::name_words::raw_began(request)
                    .unwrap_or_else(|| crate::second_provider::name_words::began_with(&seen.heard));
                let answered = matches!(own, crate::attention::Verdict::Play(_));
                eprintln!(
                    "{}",
                    crate::second_provider::name_words::line(request, hearing, began, answered)
                );
                self.name_words_last = Some((request, hearing, began, answered));
            }
            // An unnamed follow-up offered an app's tools only in answer to
            // the lamp's own question (the First builder on #7570, 7 Dec
            // 12:52): a stray "forty five minutes" must not change a plan.
            let going_on = own == crate::attention::Verdict::Play(SIMPLE_GOING_ON);
            self.unasked = (going_on
                && !crate::thread::current(self.thread.as_deref(), |thread| {
                    thread.lamp_asked(request) || thread.lamp_asked_by_its_end(request)
                })
                .unwrap_or_default())
            .then_some(request);
            if self.unasked.is_some() {
                eprintln!(
                    "pai-voice second: request {request}: no app's tools offered: begun within 20 s of the lamp's words, which asked nothing, with no \"Hey Lamp\""
                );
            }
            verdict = Some(own);
        }
        let alone = alone && !simple;
        let someone_else = someone_else && !simple;
        let opens_nothing = opens_nothing && !simple;
        let played = matches!(verdict, Some(crate::attention::Verdict::Play(_)));
        self.going_on_unseen = if simple {
            None
        } else {
            unseen_line(attention, request, played, !seen.speakers.is_empty())
        };
        // `PAI_DECLINE_SILENT`: as things stand before this line is let
        // out, for its decline.
        if self.decline_silent && played {
            self.before_let_out = Some(BeforeLetOut {
                request,
                caller_faces: self.caller_faces.clone(),
                chain: self.chain.clone(),
                said_until_us: self.said_until_us,
                said_until_free_us: self.said_until_free_us,
            });
        }
        // A face alone is no call with `PAI_NAME_OR_FOLLOW_UP`.
        let called = if simple {
            played
                && settled.as_ref().map_or_else(
                    || attention.simple_called(&seen.heard),
                    |settled| settled.called.why != Some(pai_msgs::CalledWhy::Window),
                )
        } else {
            played
                && !opens_nothing
                && (attention.called_for_itself()
                    || attention.face_shows(seen.room, turned)
                    || seen.named_faced)
        };
        // Let out as the conversation going on, or for itself: a line that
        // called the lamp begins a conversation of its own (Eighth on #829).
        // With the caller's voice only, the same call as the caller's face
        // takes below (`called`): a face turned to the lamp is a new caller,
        // and their voice is the conversation's (the Reviewer's P2 on #2650).
        // Without it, as before.
        // Bookkeeping, fed to the services' prints too (`Self::kept_voices`).
        if let (Some(voices), Some(_)) =
            (self.voices.as_mut().or(self.for_services.as_mut()), verdict)
        {
            // Seen spoken by the caller's face and no other: with
            // `PAI_SAME_VOICE_CALLER_ONLY`, the voice of a conversation whose
            // call was too short to print.
            if spoken_by_the_caller_alone(&seen.speakers, &self.caller_faces) {
                voices.seen_from_the_caller(request);
            }
            let new_call = if voices.is_callers_only() {
                called
            } else {
                attention.called_for_itself()
            };
            voices.decided(request, played, seen.going_on && !new_call);
        }
        // With the prints for the services only, after the owner's yes their
        // next lines make their print (`crate::owner_voice::offer`); a
        // conversation decision reads none of it.
        if !self.join_prints_only
            && !self.gate_prints_only
            && let Some(voices) = self.for_services.as_mut()
        {
            crate::owner_voice::offer(request, voices);
        }
        // The verdict for the room this route keeps (`super::room`), and a
        // call let out, which ends the count of talk past the lamp; a line
        // held as another voice is talk past it too (#829).
        // `PAI_NAME_OR_FOLLOW_UP`: a held line is people talking to each
        // other with someone in view and turned away, never a lone voice's.
        let talking_seen = self.name_or_follow_up
            && self
                .bus
                .as_ref()
                .is_some_and(|(bus, _)| crate::bus_out::someone_in_view_turned_away(bus));
        if let Ok(mut room) = crate::room_told::room().lock() {
            if talking_seen {
                room.seen_talking(request);
            }
            room.judged(request, verdict, seen.other_voice);
            if called {
                room.called(request);
            }
        }
        self.alone = (alone && matches!(verdict, Some(crate::attention::Verdict::Play(_))))
            .then_some(request);
        // #8701: the news's reply, still played, is told it may be new work.
        // The first line let out after the news takes it whatever let it
        // out (First's hold on #8809: `PAI_SIMPLE_CALL`'s own verdict).
        let let_out = matches!(verdict, Some(crate::attention::Verdict::Play(_)));
        self.after_news =
            (let_out && (after_news || attention.let_out_after_news())).then_some(request);
        // `PAI_NAME_SIGN_TIED` (#8092): the one answer with no look to the
        // lamp's waiting question renews nothing, and is used up until a
        // line with a look or the name is played.
        let no_look_answer = played && !simple && self.no_look_answer == Some(request);
        if played {
            self.look_free_used = no_look_answer;
        }
        if played && (opens_nothing || no_look_answer) {
            // Its words renew no conversation going on (#4175).
            self.chain.push(request);
        } else if played {
            self.chain.clear();
            self.said_until_free_us = self.said_until_us;
        }
        self.busy = busy.then_some(request);
        // Its words or the name heard called the lamp, not a face alone.
        self.by_name =
            (played && (attention.called_for_itself() || seen.named_faced)).then_some(request);
        // The diagnostic shadow never changes the call verdict.
        if attention.called_for_itself() && !attention.ruled_not_the_name() {
            self.called(request);
        }
        // `PAI_BUSY_FOLLOW_UP_RENEWS` (#7332): a line let out only as the
        // conversation going on, spoken by the caller (their face alone, or
        // with `PAI_BUSY_NO_FACE_RENEWS` no face seen speaking it and no
        // other voice), renews the call as a call does, whatever
        // the model makes of it: on lamp-74ff the owner's follow-up got
        // `not_for_me`, neither clock moved, and the next lines were held.
        // Its note says it is the caller's follow-up ([`FOLLOW_UP_NOTE`]).
        // A line whose words open nothing renews nothing (#7349).
        let callers_follow_up = self.follow_up_renews
            && played
            && alone
            && !opens_nothing
            && !no_look_answer
            && !called
            && !someone_else
            && !(self.no_face_renews && seen.other_voice)
            && renews_for_the_caller(&seen.speakers, &self.caller_faces, self.no_face_renews);
        if callers_follow_up {
            eprintln!(
                "pai-voice second: request {request}: the caller's own follow-up: it renews the call for the caller's lines, and the model is told it is theirs (PAI_BUSY_FOLLOW_UP_RENEWS)"
            );
            self.call_renewed_at = Some(Instant::now());
            self.follow_up_line = Some(request);
        }
        if called {
            // A new call is the call; the renewal is the old caller's.
            self.call_renewed_at = None;
        }
        // A call let out: the conversation goes on from it, with the face
        // seen speaking it.
        if called {
            self.called_at = Some(Instant::now());
            self.caller_faces = seen.speakers.clone();
        } else if played && seen.going_on && self.caller_faces.is_empty() {
            // After a call no face was seen speaking, the first face seen
            // speaking a line going on turned to the lamp is the caller's
            // (the first builder at 01:51 on #2341).
            self.caller_faces = seen.turned_speakers.clone();
        }
        // Held in a row, as Live counts its unanswered: a new session.
        self.held_run = if played {
            0
        } else {
            self.held_run.saturating_add(1)
        };
        if self.held_run >= RENEW_AFTER_HELD
            && self
                .renewed_at
                .is_none_or(|at| at.elapsed() >= RENEW_AT_MOST_EVERY)
        {
            self.session += 1;
            self.renewed_at = Some(Instant::now());
            self.held_run = 0;
        }
        let attention = &self.attention;
        match verdict {
            Some(crate::attention::Verdict::Hold(why)) => Some(why),
            // Said, as each hold is by the route (#829, 17:21).
            Some(crate::attention::Verdict::Play(why)) => {
                let alone = if self.began_over == Some(request) && self.alone.is_some() {
                    ", only as the conversation going on, begun over the lamp's answer: the model is not told it may be people's talk"
                } else if self.alone.is_some() {
                    ", only as the conversation going on: the model is told so"
                } else {
                    ""
                };
                let why = if self.simple_call {
                    why
                } else {
                    shown(why, attention.sign(turned))
                };
                eprintln!(
                    "pai-voice second: request {request}: its answer is played: {why}{alone}"
                );
                None
            }
            None => None,
        }
    }

    /// Whether `request`'s words name a timer, a reminder or the lamp
    /// (`going_on_asks::names_the_schedule`): the whole chain's, for a
    /// request going on from one cut short.
    fn names_the_schedule(&self, request: u64) -> bool {
        self.judged.as_ref().is_some_and(|(of, _, _, whole)| {
            *of == request && crate::going_on_asks::names_the_schedule(whole)
        })
    }

    /// Whether `request`'s words ask for the lamp's own work: the
    /// schedule's words, or to remember or forget something. The whole
    /// chain's, as [`Self::names_the_schedule`].
    fn asks_its_work(&self, request: u64) -> bool {
        self.names_the_schedule(request)
            || self.judged.as_ref().is_some_and(|(of, _, _, whole)| {
                *of == request
                    && whole
                        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
                        .any(|word| MEMORY_WORDS.contains(&word.to_lowercase().as_str()))
            })
    }

    /// The note for `request` if the rule let it out only as the
    /// conversation going on ([`CONVERSATION_ALONE`], or with
    /// `PAI_BUSY_FOLLOW_UP_RENEWS` the caller's [`FOLLOW_UP_NOTE`]): not for a line whose
    /// words ask for the lamp's own work ([`Self::asks_its_work`]), which is
    /// said to the lamp. On lamp-4ace on 20 Oct, told the note, "Remember
    /// that my favourite colour is green." got `not_for_me` and nothing was
    /// kept (the first builder at 04:54 and their yes at 05:01).
    ///
    /// Nor for a line begun over the lamp's own answer ([`Self::began_over`]):
    /// a cut-in over its voice is said to it, and is told what any line
    /// without its name is ([`DECLINE_NOTE`]). On lamp-52e6 on 24 Oct, told
    /// the note, "Sorry, can you say that last part again?", said over the
    /// lamp's story, got `not_for_me` and silence.
    pub(crate) fn conversation_note_for(&self, request: u64) -> Option<&'static str> {
        (self.alone == Some(request)
            && self.began_over != Some(request)
            && !self.asks_its_work(request))
        .then_some(if self.follow_up_line == Some(request) {
            FOLLOW_UP_NOTE
        } else {
            CONVERSATION_ALONE
        })
    }

    /// Whether `request` was judged in a busy room: a line that may follow
    /// on from the lamp is not told so there (follows on), as on the
    /// Live route.
    pub(crate) fn judged_busy(&self, request: u64) -> bool {
        self.busy == Some(request)
    }

    /// `PAI_DECLINE_SILENT` (#3945): whether `request`'s first round's words
    /// wait for its end, as it may be declined. Only where talk not for the
    /// lamp may be ([`others_may_talk`]): the first builder's call, "narrow
    /// the hold to when the room is busy or a second voice or face is
    /// present: that's where a decline happens, and where saying it aloud
    /// does harm". The answer is kept with each request, the last
    /// [`SPOKE_KEPT`] judged so, so a newer line judged between this
    /// request's verdict and its round asking does not undo it
    /// (Reviewer-three's P3s on #4458).
    #[cfg(test)]
    pub(crate) fn holds_round_one(&self, request: u64) -> bool {
        self.others_may_talk.contains(&request)
    }
}

fn unix_ms(at: SystemTime) -> u64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis().try_into().unwrap_or(u64::MAX))
}

/// Whether a line was judged where talk not for the lamp may be
/// (`PAI_DECLINE_SILENT`, #3945): in a busy room, in another voice than the
/// conversation's (#829), or with a second face: two faces seen speaking it,
/// or one that is not the caller's while a conversation has one. A face is
/// one seen speaking (`PAI_SECOND_SPEAKING_FACE`), as the same-speaker rules
/// read them: two faces merely in view make the room busy already with
/// `PAI_NAME_OR_FOLLOW_UP`, and are not read here without it.
fn others_may_talk(seen: &Seen, caller_faces: &crate::speaking_faces::Speakers) -> bool {
    let another_face = seen.speakers.len() > 1
        || !caller_faces.is_empty()
            && seen
                .speakers
                .iter()
                .any(|face| !caller_faces.contains(face));
    seen.busy || seen.other_voice || another_face
}

/// The request whose made skill's said start waits on a face in view
/// ([`Heeding::holds_said_start`], #7448): let out with no face seen speaking
/// it, either only as the conversation going on (no name, no words calling
/// the lamp, no face turned to it, not said close to it), an answer to its
/// question among them
/// ([`crate::attention::Attention::played_as_going_on_to_its_question`]), or
/// as a short
/// word, a short sound said close to it, or a question about its work with
/// no call of its own ([`crate::attention::Attention::played_on_no_call`]).
fn unseen_line(
    attention: &crate::attention::Attention,
    request: u64,
    played: bool,
    seen_speaking: bool,
) -> Option<u64> {
    (played
        && !seen_speaking
        && (attention.played_only_as_going_on()
            || attention.played_as_going_on_to_its_question()
            || attention.played_on_no_call()))
    .then_some(request)
}

/// `PAI_BUSY_FOLLOW_UP_RENEWS` (#7332): whether a line renews, or is
/// carried by, the caller's renewed call: the caller's face alone seen
/// speaking it, or with `PAI_BUSY_NO_FACE_RENEWS` (`no_face`) no face seen
/// speaking it. On lamp-74ff on 17 Nov (13706) the owner's follow-ups r47
/// to r49 had no face seen speaking, renewed nothing, and r50, r52 and r53
/// were held 22 to 38 s after the call. Any other face seen speaking it
/// renews nothing.
fn renews_for_the_caller(
    speakers: &crate::speaking_faces::Speakers,
    caller_faces: &crate::speaking_faces::Speakers,
    no_face: bool,
) -> bool {
    (no_face && speakers.is_empty()) || spoken_by_the_caller_alone(speakers, caller_faces)
}

/// Whether the faces seen speaking a line are the caller's one face and no
/// other: no face, two faces or another face is not, and a call seen spoken
/// by two faces names no caller (the first builder's and the reviewer-lead's
/// P2 on #2663).
fn spoken_by_the_caller_alone(
    speakers: &crate::speaking_faces::Speakers,
    caller_faces: &crate::speaking_faces::Speakers,
) -> bool {
    matches!((speakers.as_slice(), caller_faces.as_slice()), ([face], [caller]) if face == caller)
}

/// Whether the body can move now, as pai-skills judges it before a move
/// (`pai_skills::body_down`, #6834): `robot/health` said within 15 s with
/// the body neither missing nor at error or stale, and `body/limits`, if
/// said within 30 s, not saying it can't stand. Read every second by
/// [`body_task`] (with the bus); false while
/// unread or unknown, so [`MOVES_AGAIN_NOTE`](crate::second_provider::MOVES_AGAIN_NOTE)
/// is told only when the body is known to be up.
pub(crate) static BODY_MOVES: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// pai-skills' `body_down` is none, for a health that was read (the
/// voice does not build on pai-skills; keep the two the same).
fn body_moves(health: Option<&pai_msgs::Health>, stands: Option<bool>) -> bool {
    let Some(health) = health else {
        return false;
    };
    !health.missing.iter().any(|part| part == "body")
        && health
            .items
            .iter()
            .find(|item| item.name == "body")
            .is_none_or(|body| matches!(body.level, pai_msgs::Level::Ok | pai_msgs::Level::Warn))
        && stands != Some(false)
}

/// [`BODY_MOVES`] from the bus, every second: the latest kept reports
/// only, no wait on the reply's path.
async fn body_task(bus: pai_bus::Bus) {
    fn said_within<T: serde::de::DeserializeOwned>(
        bus: &pai_bus::Bus,
        topic: &str,
        most_ms: u64,
    ) -> Option<T> {
        let message = bus.latest(topic).ok()??;
        let now_ms = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        (now_ms.saturating_sub(message.header.at_unix_ms) <= most_ms)
            .then(|| message.parse().ok())
            .flatten()
    }
    let mut every = tokio::time::interval(Duration::from_secs(1));
    every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        every.tick().await;
        let health = said_within::<pai_msgs::Health>(&bus, pai_msgs::Health::TOPIC, 15_000);
        let stands = said_within::<pai_msgs::BodyLimits>(&bus, pai_msgs::BodyLimits::TOPIC, 30_000)
            .map(|limits| limits.stands);
        BODY_MOVES.store(
            body_moves(health.as_ref(), stands),
            std::sync::atomic::Ordering::Release,
        );
    }
}

/// What a text's answer (#1673) is told, and how its functions run. It is
/// told the character, the time and place, the room's memory and the
/// skills, never the room's spoken conversation or the kept things of the
/// person in view: the person texting may be elsewhere, and need not be
/// them (the reviewer on #1713). Its functions run as nobody's at the lamp
/// (`crate::tools::answer_typed`).
pub(crate) fn texts_ends(
    character: String,
    tools: crate::tools::Settings,
) -> (crate::second_provider::System, ToolRunner) {
    let told = tools.clone();
    let system: crate::second_provider::System = Arc::new(move || {
        // As a spoken turn's: the skills' lines with `use_skill`, and how to
        // put the lamp to sleep or unplug it without the function (#4595,
        // the Reviewer-lead's P3 on #4629).
        let offered = crate::tools::skill_tools(&told);
        let mut skills = if told.use_skill {
            // `when` lines as on a spoken turn, so a skill is told whole
            // once, in its answer (Twelve's P3 on #6521).
            crate::use_skill::section_told(
                &offered,
                &crate::tools::core_skills(&told),
                &crate::tools::skill_whens(&told),
            )
        } else {
            String::new()
        };
        skills.push_str(&crate::without_a_tool::for_turn(&told, &offered));
        texts_system_message(
            &character,
            crate::agent_tasks::noted(
                crate::local_time::told_asked_here(told.clock, told.places),
                told.tasks.as_ref(),
            )
            .as_deref(),
            &(crate::remember::told_for_texts() + &skills),
        )
    });
    let runner: ToolRunner = Arc::new(move |request, _heard, name, args| {
        let settings = tools.clone();
        Box::pin(async move {
            let call = pai_gemini::ToolCall {
                id: String::new(),
                name,
                args,
            };
            tokio::task::spawn_blocking(move || {
                crate::tools::answer_typed(&settings, &call, request)
            })
            .await
            .unwrap_or_else(|_| crate::tools::unavailable())
        })
    });
    (system, runner)
}

/// The worker's texts (#1673) as [`serve`] runs them: `messages::serve` with
/// a text's own system message and functions ([`texts_ends`]). Built here
/// from the character and the settings alone, so the spoken turn's `system`
/// can never be handed to it (the reviewer on #1726). With the tasks part,
/// news not told aloud is given with the answer to the next text
/// (`task_news::ForTexts`).
pub(crate) fn texts_task(
    model: impl crate::messages::Model + Send + Sync + 'static,
    character: String,
    tools: crate::tools::Settings,
    bus_root: PathBuf,
) -> impl std::future::Future<Output = ()> {
    let news: Box<dyn crate::messages::Untold> = match tools
        .tasks
        .as_ref()
        .and_then(crate::task_news::ForTexts::for_tasks)
    {
        Some(news) => Box::new(news),
        None => Box::new(crate::messages::NoNews),
    };
    let (system, runner) = texts_ends(character, tools);
    crate::messages::serve(model, system, runner, news, bus_root)
}

/// The system message for a text's answer (#1673): the character, the time
/// and place, and `memory`, the room's note. No thread and no history: a
/// text is not the room's spoken conversation (the reviewer on #1713).
pub(crate) fn texts_system_message(character: &str, time: Option<&str>, memory: &str) -> Told {
    Told {
        text: format!("{character}{}{memory}", time.unwrap_or_default()),
        after: None,
        history: Vec::new(),
    }
}

/// A line begun over the lamp's audible answer, after a Stop, or cutting
/// it (`over_the_lamps_voice`, `after_stop` or `heard_of_cut` on its
/// Start): the lamp's line before it was not heard whole, and is marked cut,
/// so a one-yes read-back is never taken from it (the Reviewer-lead's P3s
/// on #5609).
pub(super) fn mark_cut_read_back(thread: &mut crate::thread::Thread, command: &ProviderInput) {
    if let ProviderInput::Start {
        request,
        over_the_lamps_voice,
        after_stop,
        heard_of_cut,
        ..
    } = command
        && (*over_the_lamps_voice || *after_stop || heard_of_cut.is_some())
    {
        thread.began_over_the_lamps_voice(*request);
    }
}

/// With `PAI_SAID_AS_HEARD=on`, a line that cut the lamp's answer, or the
/// first after a Stop that cut one, says how much of it was played: only
/// those words of it are kept as the lamp's ([`crate::said_as_heard`],
/// [`crate::thread::Thread::heard_only`]). The journal says so, in counts.
pub(super) fn keep_heard(
    thread: &mut crate::thread::Thread,
    engine: &Engine,
    command: &ProviderInput,
) {
    let ProviderInput::Start {
        request,
        heard_of_cut: Some(cut),
        ..
    } = command
    else {
        return;
    };
    let Some((said, sent)) = engine.said_as_heard(*cut) else {
        return;
    };
    // The engine's own played words never go round `leaving`: a sign-in's
    // are its one line, and any other's are scrubbed (Jarvis's P2 2 on
    // #2137).
    let said = if crate::sign_in::marked(cut.request) {
        crate::sign_in::SAID_LINE.to_owned()
    } else {
        crate::sign_in::scrub_piece(&said)
    };
    thread.heard_only(cut.request, &said);
    eprintln!(
        "pai-voice second: request {}: {} of its answer's {sent} words were played, {} ms of it, before it was cut; request {request} is asked with only those as the lamp's",
        cut.request,
        said.split_whitespace().count(),
        cut.samples * 1_000 / u64::from(super::net::TTS_SAMPLE_RATE),
    );
}

/// A piece of the lamp's words of `request` that skips the thread
/// (`guard`), journalled while a skill's yes waits (#6715): such words
/// never count toward its say-back. The empty last piece says nothing.
fn skipped(request: u64, guard: &str, text: &str) {
    if text.is_empty() {
        return;
    }
    if let Some(line) = crate::skill_write_yes::skipped_line(request, guard) {
        eprintln!("{line}");
    }
}

/// Keep what a turn's output says in the thread, as the Live route keeps
/// its transcripts: the person's words, the lamp's (not the announcement),
/// and at the turn's end the exchange to the memory's journal and the
/// thread to its file.
#[cfg(test)]
pub(crate) fn keep(event: &ProviderOutput, file: Option<&Path>) {
    keep_scoped(event, file, None, None)
}

/// [`keep`] for a request admitted with `lease`, as the worker keeps it
/// on a lamp: for other parts' tests.
#[cfg(test)]
pub(crate) fn keep_admitted(event: &ProviderOutput, lease: &crate::memory_scope::ScopeLease) {
    keep_scoped(event, None, Some(lease), None)
}

/// Keeps a line's exchange out of the journal for its admitted scope
/// (`lease`): a held one (the short face hold, `PAI_FACE_NO_FACE_HOLD`, a
/// carry). A carried line read as its person's (the sticky plan's T9) is
/// journalled in their record: it was carried only with their
/// own face the one face in view through it and no other voice
/// (`SpeakingFaces::one_face_in_view`, `PAI_CONVERSATION_CARRIED_MEMORY`),
/// so a face was seen. Still no forget, correction, rule or yes runs on it,
/// and it is never summarised. Whether it was kept out.
pub(crate) fn keep_out_scoped(lease: &crate::memory_scope::ScopeLease) -> bool {
    let held = lease
        .scope()
        .is_some_and(crate::memory_scope::ScopeSnapshot::held);
    let carried = lease.reads_carried();
    if held {
        crate::remember::held_by_gap(lease.key().request);
        return true;
    }
    if carried
        && let Some(count) = carried_journalled_once(
            &CARRIED_JOURNALLED_LAST,
            &CARRIED_JOURNALLED,
            lease.key().request,
        )
    {
        eprintln!("{}", carried_journalled_line(lease.key().request, count));
    }
    false
}

/// [`keep`] for a request's admitted scope (`lease`). With `held`
/// (`PAI_SAID_AS_HEARD`), an answer's hand-on to memory at its turn's end is
/// held until it is known how much of it was heard.
fn keep_scoped(
    event: &ProviderOutput,
    file: Option<&Path>,
    lease: Option<&crate::memory_scope::ScopeLease>,
    held: Option<&mut crate::said_as_heard::HeldHandOn>,
) {
    if lease.is_some_and(|lease| !lease.is_current()) {
        return;
    }
    // A line held only by a known face's gap (the short face hold) may not
    // be theirs: it is never journalled, as theirs or anyone's, so it is kept
    // out before its words reach the thread or its end hands anything on
    // (the reviewer's P2 on #2616). Its exchange stays in the spoken thread,
    // so the conversation as it stood carries on when they look back.
    // A carried line that may save (`PAI_CONVERSATION_CARRIED_SAVES`) is
    // kept out too: nothing said off camera is journalled as theirs; only a
    // keep their own face is seen saying yes to is written (the first
    // builder's call on #4508).
    // A carried line read as its person's (`PAI_CONVERSATION_CARRIED_MEMORY`)
    // has its exchange journalled in their record ([`keep_out_scoped`],
    // the sticky plan's T9).
    if let Some(lease) = lease {
        keep_out_scoped(lease);
    }
    // A carried line keeps its person's memory conversation going, never
    // journalled (lamp-06c1, 5 Nov).
    if let Some(lease) = lease
        && let Some(person) = lease.carried_for()
    {
        crate::remember::carried_line(lease.key().request, person);
    }
    let now = Instant::now();
    match event {
        ProviderOutput::Transcript {
            request: None,
            text,
            finished,
        } => {
            if let Ok(mut thread) = crate::thread::THREAD.lock() {
                thread.person(text, *finished, now);
            }
        }
        ProviderOutput::Transcript {
            request: Some(request),
            text,
            ..
        } => {
            // A done forget's answer may name what went: said, but never
            // the thread's ([`crate::remember::forgetting_reply`]).
            if crate::remember::forgetting_reply(*request) {
                skipped(*request, "a forget's answer", text);
                return;
            }
            // Sentences come trimmed, those after the first with a space
            // before; the thread joins its pieces as given. The empty last
            // piece says the words are over and adds none.
            if !text.is_empty()
                && let Ok(mut thread) = crate::thread::THREAD.lock()
            {
                let text = format!("{} ", text.trim_start());
                match lease {
                    Some(lease) => {
                        if lease.key().request != *request {
                            skipped(*request, "the lease is another request's", &text);
                            return;
                        }
                        let Some(scope) = lease.scope() else {
                            skipped(*request, "the lease has no scope", &text);
                            return;
                        };
                        // A room's line `named_alone` named (no face seen
                        // speaking it, their face alone with a speaking
                        // read), no other voice known, opens their
                        // conversation for a keep only (lamp-06c1, 5 Nov,
                        // S4; Thirteen's P1 and Heron's P2 on #5448).
                        thread.lamp_reply_for_named(
                            *request,
                            &text,
                            now,
                            scope.person(),
                            lease.named_for_conversation(),
                            true,
                        );
                        // A held or carried line is told in the thread,
                        // never folded into a summary or talk note.
                        if scope.held() || lease.reads_carried() {
                            thread.held_for(*request);
                        }
                    }
                    None => thread.lamp_reply(*request, &text, now, true),
                }
                // A care turn's exchange too (`PAI_CARE_LINE`, the safety
                // read's P1 on #7752): kept for the talk going on, never
                // given to the running summary or its talk note.
                if crate::care_line::held_from_summary(*request) {
                    thread.held_for(*request);
                }
            }
        }
        ProviderOutput::TurnComplete { request, .. } => {
            match held {
                Some(held) => {
                    // What the turn's end knows goes with it (Twelve's
                    // conditions on #1722, 10:40).
                    crate::remember::hold(*request);
                    if let Some(older) = held.hold(*request, now) {
                        crate::remember::finished(older);
                    }
                }
                None => crate::remember::finished(*request),
            }
            // A refused forget's drop no round's end took (a turn with no
            // call after a held forget's refused run): taken at its end
            // (#10166), its reply with it.
            if crate::second_provider::take_refused_forget_wait() {
                crate::second_provider::drop_refused_forget_talk("before the memory");
            }
            if crate::remember::finished_forgetting_reply(*request) {
                eprintln!(
                    "pai-voice second: request {request}: a done forget's answer was left out of the thread"
                );
            }
            save(file);
            // After the reply and its save, off the turn's path: the
            // exchanges about to leave the view go to the summary's own
            // thread (`PAI_CONVERSATION_SUMMARY`).
            crate::conversation_summary::after_turn(now);
        }
        ProviderOutput::TurnFailed { request, .. } => {
            let _ = crate::remember::finished_forgetting_reply(*request);
            save(file);
        }
        _ => {}
    }
}

/// The thread to its file if it changed; one not written loses the thread
/// at the next restart and nothing else.
fn save(file: Option<&Path>) {
    let Some(path) = file else { return };
    let text = crate::thread::THREAD
        .lock()
        .ok()
        .and_then(|mut thread| thread.save(Instant::now(), SystemTime::now()));
    if let Some(text) = text
        && crate::thread::write_file(path, &text).is_ok()
        && let Ok(mut thread) = crate::thread::THREAD.lock()
    {
        thread.wrote(path);
    }
}

/// Whether a listener is kept open for the next line. With Parakeet on our
/// own GPUs, no: an open socket holds a share of the server while nothing is
/// said (about 30 open lamps a server, the laptop Lead on #12464). Each line
/// opens its own as its sound begins, by the lamp's own voice-activity
/// detection, and closes it at its end, so a quiet room holds nothing open
/// (the PM's 13:16 on #12464). The line's sound waits while it opens, and
/// none is lost. Nor under the speech split, where a line's model is chosen as
/// it begins. Nova through the relay, and Deepgram's own address, keep one, as
/// before.
fn keeps_a_listener(config: &crate::second_config::SecondConfig) -> bool {
    if config.stt_model == crate::second_config::SttModel::Split {
        return false;
    }
    let parakeet = config.stt_model == crate::second_config::SttModel::Parakeet
        && matches!(config.stt, crate::second_config::Stt::Autonomous { .. });
    if parakeet {
        eprintln!(
            "pai-voice second: speech to text (parakeet) opens each line's socket as its sound begins, and keeps none open between lines"
        );
    }
    !parakeet
}

/// The hosts a down link checks (#1844): the chat's, the speech's, speech
/// to text's and Gemini's, any answering enough.
fn probe_targets(config: &crate::second_config::SecondConfig) -> Vec<String> {
    let stt = match &config.stt {
        crate::second_config::Stt::Deepgram { .. } => "wss://api.deepgram.com/v1/listen",
        crate::second_config::Stt::Autonomous { base_url, .. } => base_url.as_str(),
    };
    let mut targets: Vec<String> = [
        config.llm_base_url.as_str(),
        config.tts_base_url.as_str(),
        stt,
        config.gemini.base_url.as_str(),
    ]
    .into_iter()
    .filter_map(super::link::target)
    .collect();
    targets.sort();
    targets.dedup();
    targets
}

/// A written request kept for the thread as the note it is, with the
/// answer to it (`Thread::written`). An add-on's quoted line is not: neither
/// it nor what the lamp says of it is kept, so a person's later turn, with
/// its functions, never carries the partner's words (the reviewer-lead on
/// #2675). `lamp_line` is the owner's memory id for a line the lamp began
/// itself (`PAI_LAMP_LINES_OWNER`, #9373, `Engine::lamp_line_owner`): its
/// note is kept in the owner's scope, with its answer. Everything the lamp
/// says aloud is in the history the next turn sees (#9364, the lead's rule
/// of 2 Dec): a quoted line (an
/// agent's answer) and a reminder are kept as the lamp's own lines too, their
/// words their note; a reminder's note kept for its creator, when known, the
/// one turn told it in full
/// ([`crate::thread::Thread::recent_told`]). With both, a reminder
/// in the owner's scope is the owner's own exchange: its note is kept only
/// when the owner set it, so no other creator's text is told to them.
fn keep_written(
    thread: &mut crate::thread::Thread,
    command: &ProviderInput,
    scopes_context: bool,
    lamp_line: Option<&str>,
) {
    // A written request is admitted as the room's, or the lamp's own line
    // as the owner's (#9373): its note goes with its answer.
    let note = |thread: &mut crate::thread::Thread, request: u64, text: &str| {
        if scopes_context {
            thread.written_for(request, text, lamp_line);
        } else {
            thread.written(request, text);
        }
    };
    match command {
        ProviderInput::Written { request, text, .. } => note(thread, *request, text),
        ProviderInput::Reminder {
            request, text, ids, ..
        } => {
            // Its text is its creator's: told in full to their turn alone
            // (the fifth reader's HOLD on #9392).
            let creator = crate::service_records::reminder_rows::creator(ids);
            match lamp_line {
                // In the owner's scope (#9373, which leaves another known
                // person's reminder the room's) it is the owner's own
                // exchange, told to them alone: the note only when they set
                // it, not for an unknown creator, and nothing for
                // `kept_for` to mark.
                Some(owner) => {
                    if creator.as_deref() == Some(owner) {
                        note(thread, *request, text);
                    }
                }
                None => {
                    note(thread, *request, text);
                    if let Some(person) = creator {
                        thread.kept_for(*request, &person);
                    }
                }
            }
        }
        _ => {}
    }
}

/// What a written request's note is rewritten to before anything reads
/// it, the engine and the thread's note too: each part that marks its own
/// note takes its request here (#10672's agent task news first).
fn written_here(command: &mut ProviderInput) {
    // Never an add-on's quoted line.
    if let ProviderInput::Written {
        request,
        text,
        quoted: false,
        ..
    } = command
    {
        // What became of an agent's task, its tag taken off
        // before anything reads the note (#10672).
        *text = crate::task_news::kept_here(*request, std::mem::take(text));
        // A skill with code of its own made from the app, said back
        // in this written request (#6307): its yes awaited from it
        // on, as a voice make's is, or, outside the private room
        // with the owner not seen alone, not said back. Before the
        // thread keeps the note.
        *text = crate::make_skill_local::app_code_asked_here(*request, std::mem::take(text));
        // A skill's task with no yes, said back unasked as its
        // trigger fired (#6071's V2): its yes awaited from this
        // request on, only for the very note the say service
        // kept.
        *text = crate::skill_task_yes::asked_in_here(*request, std::mem::take(text));
        // A long make's news, told by the coordinator at its
        // person's idle moment: acted on here (#6811).
        *text = crate::long_make::told_here(*request, std::mem::take(text));
    }
}

/// A sign-in's news marks its request, before anything of it is kept
/// (#1676, `crate::sign_in::written`).
fn sign_in_written(command: &ProviderInput) {
    if let ProviderInput::Written { request, text, .. } = command {
        crate::sign_in::written(*request, text);
    }
}

/// The engine's next output, with a sign-in's code and account taken out
/// of its words (#1676, `crate::sign_in::leaving`): before the thread keeps
/// them, and before they are sent.
fn next_output(engine: &mut Engine) -> Option<ProviderOutput> {
    let mut event = engine.try_output();
    if let Some(event) = event.as_mut() {
        crate::sign_in::leaving(event);
    }
    event
}

pub(crate) async fn run(
    mut channels: WorkerChannels,
    boot: BootId,
    mut engine: Engine,
    thread: Option<PathBuf>,
    probe_targets: Option<Vec<String>>,
) -> io::Result<()> {
    let started_us = monotonic_us();
    channels.control.send(WorkerEvent::Ready)?;
    // The wait sounds and down lines rendered at the start, not at the
    // first line: the first turn after a restart had none (#3755).
    engine.render_lines();
    let (mut link, ready) = super::link::Watch::new(probe_targets, started_us, monotonic_us());
    ready.validate(monotonic_us())?;
    channels
        .control
        .send(WorkerEvent::ProviderLink { link: ready })?;
    let mut gate = Gate::new(boot, monotonic_us());
    // Riding a stall closed (#5611): in this worker's cleared environment
    // only as `worker_command` passes it.
    gate.rides_stall = crate::privacy_gap::rides_stall_from_environment();
    let mut ticker = tokio::time::interval(Duration::from_millis(2));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    // At most one input read ahead of its authority, and one output waiting
    // for credit or a full socket.
    let mut retained: Option<ProviderInput> = None;
    let mut pending: Option<ProviderOutput> = None;
    // The answer's sound as it goes out, for when the lamp has finished
    // saying it (`AnswerSound::ends`).
    let mut answer_sound = AnswerSound::default();
    // An answer's hand-on to memory, held until it is known how much of it
    // was heard (`PAI_SAID_AS_HEARD`).
    let mut held = crate::said_as_heard::HeldHandOn::default();
    let holding = engine.holds_hand_on();
    // What is held goes as the worker stops.
    let stopped = |held: &mut crate::said_as_heard::HeldHandOn| {
        if let Some(request) = held.release() {
            crate::remember::finished(request);
        }
    };
    'tick: loop {
        // The turn tasks run while this waits.
        ticker.tick().await;
        engine.tick_room(monotonic_us());
        if let Some(request) = held.due(Instant::now()) {
            crate::remember::finished(request);
        }
        match gate.drain(&mut channels.control, &mut engine)? {
            Drain::Stopped => {
                stopped(&mut held);
                return Ok(());
            }
            Drain::Deferred => continue,
            Drain::Empty => {}
        }
        // Held closed through a stall (#5611): input queued under the lapsed
        // authority is refused, dropped unread, and nothing is sent.
        if gate.holds(monotonic_us(), &mut engine) {
            retained = None;
            for _ in 0..INPUT_SLICE {
                if channels.data.receive::<ProviderInput>()?.is_none() {
                    break;
                }
            }
            continue;
        }
        gate.fresh(monotonic_us())?;
        // As many inputs a tick as the Live worker takes: a line replayed
        // to this route arrives faster than it was spoken, and a packet
        // left waiting past its age bound is refused.
        for _ in 0..INPUT_SLICE {
            if retained.is_none() {
                retained = channels.data.receive()?;
            }
            // The parent sends authority before its dependent input, possibly
            // after the first empty read: drain again before judging the input.
            match gate.drain(&mut channels.control, &mut engine)? {
                Drain::Stopped => {
                    stopped(&mut held);
                    return Ok(());
                }
                Drain::Deferred => continue 'tick,
                Drain::Empty => {}
            }
            if gate.holds(monotonic_us(), &mut engine) {
                continue 'tick;
            }
            let Some(command) = retained.take() else {
                break;
            };
            if gate.admits(monotonic_us(), &command)? {
                let mut command = command;
                written_here(&mut command);
                // A written request is kept for the thread as the note it
                // is, with the answer to it (`Thread::written`).
                sign_in_written(&command);
                // A skill run's write read back waits for its yes (#6432).
                if let ProviderInput::Written { request, text, .. } = &command {
                    crate::run_write_yes::written(*request, text);
                }
                // Asked before the thread is locked; the engine asks it again
                // as it admits the turn.
                // ponytail: two reads, so an owner or desk change between
                // them drops the note (the answer is still kept); hand the
                // first read to `submit` if that is ever seen.
                let lamp_line = engine.lamp_line_owner(&command);
                if let Ok(mut thread) = crate::thread::THREAD.lock() {
                    keep_written(&mut thread, &command, true, lamp_line.as_deref());
                }
                // What was played of an answer this line, or the Stop
                // before it, cut is the lamp's words of it, before the
                // line is asked (`PAI_SAID_AS_HEARD`).
                if let ProviderInput::Start {
                    heard_of_cut: Some(_),
                    ..
                } = &command
                    && let Ok(mut thread) = crate::thread::THREAD.lock()
                {
                    keep_heard(&mut thread, &engine, &command);
                }
                if let Ok(mut thread) = crate::thread::THREAD.lock() {
                    mark_cut_read_back(&mut thread, &command);
                }
                // A new line or a written request begins: the answer before
                // it is kept as heard, so its hand-on to memory goes now.
                if matches!(
                    command,
                    ProviderInput::Start { .. } | ProviderInput::Written { .. }
                ) && let Some(request) = held.release()
                {
                    crate::remember::finished(request);
                }
                engine.submit(command);
            }
        }
        // Output kept waiting for a request since retired is dropped, but a
        // carried look's end ([`keeps_pending`]).
        if pending
            .as_ref()
            .is_some_and(|event| !keeps_pending(event, gate.retired_through))
        {
            pending = None;
        }
        if pending.is_none() {
            pending = next_output(&mut engine);
            if let Some(event) = &pending {
                let lease = engine.memory_lease();
                keep_scoped(
                    event,
                    thread.as_deref(),
                    lease.as_ref(),
                    holding.then_some(&mut held),
                );
                // Whom the lamp answered, for a known face's held gap: as
                // its answer ends playing, not as its turn completes, which
                // is about when its first sound goes out (lamp-c0a4 on
                // #2449: a 3.5 s answer took that much off the window).
                answer_sound.heard(event, Instant::now());
                if let ProviderOutput::TurnComplete { request, .. } = event {
                    let now = Instant::now();
                    engine.memory_answered(*request, answer_sound.ends(*request).max(now));
                }
            }
            if let Some(event) = &pending {
                link.output(monotonic_us(), event);
            }
        }
        // A ring is due soon (`PAI_OFFLINE_RINGS`, #8632): the link's
        // check, once, unless a turn or a check found it within a minute.
        if std::mem::take(&mut gate.link_asked) && link.ask(monotonic_us()) {
            eprintln!(
                "pai-voice second: a ring is due soon and the link was not found in the last minute: checking that a service host answers (PAI_OFFLINE_RINGS)"
            );
        }
        // The lamp's only voice tells the coordinator its link (#1844).
        if let Some((changed, was_down)) = link.tick(monotonic_us()).await {
            changed.validate(monotonic_us())?;
            if was_down {
                eprintln!("pai-voice second: a service host answers again: the link is back");
                // The relay's routes asked again now, not at their time's
                // end (#2882).
                engine.shared.services.link_back();
            } else {
                eprintln!(
                    "pai-voice second: no service host answers after a turn failed on the network: the link is down, checked every {} s",
                    super::link::PROBE_EVERY_US / 1_000_000
                );
            }
            channels
                .control
                .send(WorkerEvent::ProviderLink { link: changed })?;
        }
        if gate.holds(monotonic_us(), &mut engine) {
            continue;
        }
        if let Some(event) = pending.take()
            && !gate.send_or_discard(&engine, monotonic_us(), &event, |event| {
                channels.data.send(event)
            })?
        {
            pending = Some(event);
        }
    }
}

/// Whether the output the worker holds waiting for credit (`pending`) still
/// goes once requests up to `retired_through` are retired: one of a retired
/// request is dropped, except a carried look's end (`LookCarried`), which
/// must reach the coordinator so it never sends that look on after the line
/// (the independent re-review's P3 on #9756). Held, it blocks later output,
/// so it reaches the coordinator before the newer line's end.
fn keeps_pending(event: &ProviderOutput, retired_through: u64) -> bool {
    output_request(event).is_none_or(|request| request > retired_through)
}

#[cfg(test)]
mod route_checks;

#[cfg(test)]
mod tests {

    /// #8772 (lamp-74ff, 26 Nov, a doubling game): after "Twenty-four. Your
    /// turn." the owner's "Sixty four." was held as stray words. With
    /// `PAI_SHORT_REPLIES_CARRY` it carries; off, as before; a stop over the
    /// lamp's answer is never held; a line with a sign of its own is not
    /// `alone` and was never held.
    /// pai-name's hearing of the name as a line began is kept for that
    /// request, and a hearing later in the line is not.
    #[test]
    fn a_name_heard_as_the_line_began_is_known() {
        use crate::room_told::Room;
        let signs = |names: Vec<(u64, f32)>| super::Signs {
            room: Room::Quiet,
            going_on: false,
            lamp_asked: false,
            turned: None,
            names,
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let line = (10_000_000, 12_000_000);
        let heard = crate::called::LEAST_SCORE;
        let mut heeding = super::Heeding::new(false, false, None, None);
        heeding.note_the_name(4, line, &signs(vec![(10_200_000, heard)]));
        assert!(heeding.name_led_for(4), "heard as it began");
        heeding.note_the_name(5, line, &signs(vec![(11_500_000, heard)]));
        assert!(!heeding.name_led_for(5), "not as it began");
        assert!(!heeding.name_led_for(4), "the last request judged only");
    }

    #[test]
    fn with_short_replies_carry_a_word_or_two_in_the_conversation_is_not_held() {
        assert!(!super::lone_words_held(true, true, "Sixty four.", false));
        assert!(
            super::lone_words_held(false, true, "Sixty four.", false),
            "off: as before"
        );
        assert!(!super::lone_words_held(false, true, "Stop.", true));
        assert!(!super::lone_words_held(false, false, "Sixty four.", false));
        assert!(!super::lone_words_held(
            false,
            true,
            "What about Spain?",
            false
        ));
    }

    /// C40: the pass is told `OBSERVE_KEPT` only for a job given `"kept"`.
    #[test]
    fn the_observation_prompt_tells_kept_only_with_kept() {
        let plain = observe_system_prompt(&serde_json::json!({"job":"j"}));
        assert!(!plain.contains(crate::remember::OBSERVE_KEPT));
        let kept =
            observe_system_prompt(&serde_json::json!({"job":"j","kept":[{"id":1,"text":"x"}]}));
        assert!(kept.ends_with(crate::remember::OBSERVE_KEPT));
    }

    /// These synchronous fixtures backdate events by up to 400 seconds.
    /// Heeding and its inputs share this epoch, independent of host uptime.
    fn clock_with_history() -> crate::scenario_clock::Scope {
        crate::scenario_clock::Scope::enter_at(Duration::from_secs(10), 600_000_000).unwrap()
    }

    #[test]
    fn the_routes_lines_are_one_sessions_and_eight_held_renew_it() {
        use crate::room_told::Room;
        let busy = || Signs {
            room: Room::Busy,
            going_on: false,
            lamp_asked: false,
            turned: Some(false),
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let said = (10_000_000, 11_000_000);
        let mut heeding = Heeding::new(false, true, None, None);
        for request in [300, 301] {
            assert!(heeding.judge(request, said, "And then?", busy()).is_some());
        }
        assert_eq!(heeding.judge(302, said, "And then?", busy()), None);
        assert_eq!(heeding.session, 1);
        let mut strict = Heeding::new(true, true, None, None);
        for request in 400..400 + u64::from(RENEW_AFTER_HELD) {
            assert!(strict.judge(request, said, "And then?", busy()).is_some());
        }
        assert_eq!(strict.session, 2);
        // At most every quarter of an hour.
        for request in 500..500 + u64::from(RENEW_AFTER_HELD) {
            assert!(strict.judge(request, said, "And then?", busy()).is_some());
        }
        assert_eq!(strict.session, 2);
    }

    /// A line begun in a turn a computer opened (`crate::control_turn`) is
    /// answered on this route as a tap's would be, in a busy room too, with
    /// the product's rule: `--spoken-to`, strict, the name or a follow-up
    /// needed and remarks held. The line after it, and
    /// the same line without the turn, are held.
    #[test]
    fn a_line_begun_in_a_computers_turn_is_answered_in_a_busy_room() {
        use crate::room_told::Room;
        let signs = |room| Signs {
            room,
            going_on: false,
            lamp_asked: false,
            turned: Some(false),
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let said = (10_000_000, 11_000_000);
        let heeding = || {
            let mut heeding = Heeding::new(true, true, None, None);
            heeding.attention.speak_when_spoken_to(true);
            heeding.needing_name_or_follow_up();
            heeding.holding_remarks_about_it();
            heeding
        };
        let line = "What is on my list today?";
        for room in [Room::Busy, Room::Quiet, Room::Unknown] {
            let mut without = heeding();
            assert!(
                without.judge(1, said, line, signs(room)).is_some(),
                "{room:?}: held without the turn"
            );
            let mut opened = heeding();
            // As the route tells it: right after the Start, before its words.
            opened.attention.turn_opened(2);
            assert_eq!(
                opened.judge(2, said, line, signs(room)),
                None,
                "{room:?}: answered in the turn"
            );
            assert!(
                opened
                    .judge(3, (12_000_000, 13_000_000), line, signs(room))
                    .is_some(),
                "{room:?}: the next line is not the turn's"
            );
        }
    }

    /// lamp-75c9 on 3 Nov 20:56: a paired computer's `turn.end` cut its
    /// turn's answer, and a room line nobody said to the lamp 36 s later was
    /// answered as the conversation going on, from the turn's exchange in
    /// the thread. With the product's rule (`--spoken-to`, strict, the name
    /// or a follow-up needed, remarks held), a line with
    /// no name after the lamp's words and the person's call goes on as the
    /// conversation; once the conversation is closed
    /// (`Thread::close_conversation`) the same line is held, in a quiet room
    /// and a busy one.
    #[test]
    fn a_room_line_after_a_computers_turn_end_is_held() {
        let _one = crate::provider_worker::tests::one_thread();
        let _clock = clock_with_history();
        use crate::room_told::Room;
        let s = Duration::from_secs;
        let judged = |room: Room, closed: bool| {
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            if room == Room::Busy {
                let mut told = crate::room_told::room().lock().unwrap();
                for other in 901..=903 {
                    told.unanswered(other, monotonic_us());
                }
                assert_eq!(told.at(monotonic_us()), Room::Busy);
            }
            // The turn's exchange, its answer begun 10 s ago, its words
            // ended 8 s ago; the person's call let out 10 s ago.
            let answered = Instant::now() - s(10);
            let mut thread = crate::thread::Thread::new();
            thread.person("What is on my list today?", true, answered);
            thread.lamp(1, "You have three meetings and a", answered);
            if closed {
                // The computer's end, 8 s ago.
                thread.close_conversation(Instant::now() - s(8));
            }
            *crate::thread::THREAD.lock().unwrap() = thread;
            let mut heeding = Heeding::new(true, true, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.attention.speak_when_spoken_to(true);
            heeding.needing_name_or_follow_up();
            heeding.holding_remarks_about_it();
            heeding.called_at = Some(answered);
            let now_us = monotonic_us();
            heeding.lamp_did(crate::second_provider::Did::Said(1, now_us - 8_000_000));
            let said = (now_us - 1_000_000, now_us);
            let held = heeding.heed(2, said, "Did you finish the slides for Monday?", None);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            held
        };
        for room in [Room::Quiet, Room::Busy] {
            assert_eq!(
                judged(room, false),
                None,
                "{room:?}: not closed, the conversation going on"
            );
            assert!(
                judged(room, true).is_some(),
                "{room:?}: closed by the computer's end, nobody spoke to the lamp"
            );
        }
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
    }

    /// #6749 C, 9adf on 13 Nov: a code make's 477-char read-back and a
    /// repair, its answer begun 56 s before the "Yes.", its words ended 8 s
    /// before it, in a busy room: the thread's 45 s from the answer's start
    /// had passed, the call too, so the yes was held ("no conversation going
    /// on … where it goes on 15 s", then "a busy room"). While the skill's
    /// yes is awaited after its say-back said whole, the window counts from
    /// the end of those words, and the "Yes." answers the lamp's own ask: it
    /// is let out, by the route's own windows and with
    /// `PAI_NAME_OR_FOLLOW_UP` alike. Without the wait, or past the 45 s
    /// from the words' end, or with the say-back cut, it is held as before.
    #[test]
    fn a_yes_after_a_long_read_back_counts_from_its_end_in_a_busy_room() {
        let _one = crate::provider_worker::tests::one_thread();
        let _clock = clock_with_history();
        let s = Duration::from_secs;
        let say_back = "it reads the processor's temperature every minute and sets the light \
             to red above sixty degrees, blue below forty and white between them, using the \
             light and the system's sensors, from code of its own that the lamp checked, said \
             back to you now in full so you know exactly what it does before it runs any of it \
             at all, and it keeps running only while you have it on, until you turn it off or \
             ask me to remove it, which you can do at any time by asking me in a few words.";
        assert!(say_back.len() > 400, "a long read-back");
        // `wait`: none, said whole, or said cut. `follow_up`: the switch.
        let judged = |wait: Option<bool>, ended_ago: u64, follow_up: bool| {
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            {
                let mut told = crate::room_told::room().lock().unwrap();
                for other in 901..=903 {
                    told.unanswered(other, monotonic_us());
                }
                assert_eq!(told.at(monotonic_us()), crate::room_told::Room::Busy);
            }
            let asked = Instant::now() - s(60);
            let answered = Instant::now() - s(56);
            if let Some(cut) = wait {
                crate::skill_write_yes::wait_for_yes(
                    crate::skill_write_yes::Asks {
                        skill: "temperature-light".into(),
                        sha256: "ab".repeat(32),
                        writes: Vec::new(),
                        say_back: say_back.into(),
                        grants: Some(vec!["light".into()]),
                        code: true,
                        remove: false,
                    },
                    1,
                    answered,
                );
                if cut {
                    crate::skill_write_yes::lamp_cut(1);
                }
            }
            let mut thread = crate::thread::Thread::new();
            thread.person(
                "Make a skill that checks the processor temperature.",
                true,
                asked,
            );
            thread.lamp(
                1,
                &format!("I made temperature light: {say_back}"),
                answered,
            );
            *crate::thread::THREAD.lock().unwrap() = thread;
            let mut heeding = Heeding::new(true, true, None, None);
            heeding.as_the_only_voice(true, false);
            if follow_up {
                heeding.needing_name_or_follow_up();
            }
            heeding.called_at = Some(asked);
            let now_us = monotonic_us();
            heeding.lamp_did(crate::second_provider::Did::Said(
                1,
                now_us - ended_ago * 1_000_000,
            ));
            let held = heeding.heed(2, (now_us - 600_000, now_us), "Yes.", None);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
            crate::skill_write_yes::clear_for_test();
            held
        };
        for follow_up in [false, true] {
            assert_eq!(
                judged(Some(false), 8, follow_up),
                None,
                "{follow_up}: the yes 8 s after the say-back's end is let out"
            );
            assert_eq!(
                judged(Some(false), 30, follow_up),
                None,
                "{follow_up}: 30 s after its end, inside the 45 s"
            );
            assert!(
                judged(None, 8, follow_up).is_some(),
                "{follow_up}: no yes awaited: held as before"
            );
            assert!(
                judged(Some(true), 8, follow_up).is_some(),
                "{follow_up}: the say-back cut: held as before"
            );
            assert!(
                judged(Some(false), 50, follow_up).is_some(),
                "{follow_up}: past 45 s from its end: held"
            );
        }
    }

    /// The turn's own call carries no conversation past the close: a call
    /// let out at or before it is not `called_ago`; one after it is.
    #[test]
    fn a_call_before_the_close_carries_none() {
        let now = Instant::now();
        let before = now - Duration::from_secs(3);
        assert_eq!(super::carried_call(Some(before), None), Some(before));
        assert_eq!(super::carried_call(Some(before), Some(before)), None);
        assert_eq!(super::carried_call(Some(before), Some(now)), None);
        assert_eq!(
            super::carried_call(Some(now), Some(before)),
            Some(now),
            "a call after the close carries"
        );
        assert_eq!(super::carried_call(None, Some(now)), None);
    }

    /// #1712, the first builder at 18:57: in a busy room, a line let out
    /// only as the conversation going on is a question, three words or more,
    /// or an answer to the lamp's own question; one let out only by a face
    /// turned to the lamp asks something. Other signs let a line out as
    /// before.
    #[test]
    fn a_busy_room_asks_more_of_a_line_going_on_or_a_turned_face() {
        use crate::attention::{GOING_ON, TURNED};
        assert_eq!(super::busy_bar(GOING_ON, "Yes.", false), Some(BUSY_SHORT));
        assert_eq!(
            super::busy_bar(GOING_ON, "Yes.", true),
            None,
            "the hand-over's yes"
        );
        assert_eq!(super::busy_bar(GOING_ON, "Okay?", false), None);
        assert_eq!(super::busy_bar(GOING_ON, "Book the car.", false), None);
        assert_eq!(
            super::busy_bar(GOING_ON, "Okay sure.", false),
            Some(BUSY_SHORT)
        );
        assert_eq!(
            super::busy_bar(TURNED, "Okay sure, fine.", false),
            Some(BUSY_TURNED)
        );
        assert_eq!(super::busy_bar(TURNED, "Is it raining?", false), None);
        let named = "its name was heard plainly in the room's sound";
        assert_eq!(super::busy_bar(named, "Okay.", false), None);
    }

    /// lamp-4ace on 24 Oct, the owner alone: "Lamp." said, nothing after it,
    /// answered as a call, then held in a busy room as a short line of the
    /// conversation going on. A literal name call is never held for being
    /// short; recognizer substitutes and a mere mention keep the old bar.
    #[test]
    fn a_busy_room_never_holds_a_line_that_calls_the_lamp() {
        use crate::attention::{GOING_ON, TURNED};
        for called in [
            "Lamp.",
            "Lamp",
            "Hey Lamp.",
            "Lamp tell me a joke.",
            "Lamb, please.",
            "Thanks, Lamp.",
        ] {
            assert_eq!(super::busy_bar(GOING_ON, called, false), None, "{called}");
            assert_eq!(super::busy_bar(TURNED, called, false), None, "{called}");
        }
        for alias in ["Plan.", "Man.", "Lynn."] {
            assert_eq!(super::busy_bar(GOING_ON, alias, false), Some(BUSY_SHORT));
            assert_eq!(super::busy_bar(TURNED, alias, false), Some(BUSY_TURNED));
        }
        assert_eq!(
            super::busy_bar(TURNED, "Man, that's crazy.", false),
            Some(BUSY_TURNED)
        );
        // Three words meet the existing GOING_ON threshold.
        assert_eq!(super::busy_bar(GOING_ON, "Man, that's crazy.", false), None);
        assert_eq!(
            super::busy_bar(GOING_ON, "The lamp.", false),
            Some(BUSY_SHORT),
            "the lamp mentioned, not called"
        );
        assert_eq!(super::busy_bar(GOING_ON, "Yes.", false), Some(BUSY_SHORT));
    }

    /// #1712, the first builder at 19:21: "And what about tomorrow?" came
    /// 18 s after the weather line, after a long answer, and was held in a
    /// busy room. The 15 s count from the end of the lamp's words.
    #[test]
    fn a_busy_rooms_fifteen_seconds_count_from_the_end_of_the_lamps_words() {
        let s = Duration::from_secs;
        let mut heeding = super::Heeding::new(false, false, None, None);
        assert_eq!(heeding.said_ended_ago(100_000_000), None);
        heeding.lamp_did(crate::second_provider::Did::Said(1, 105_000_000));
        // Still playing, then over.
        assert_eq!(heeding.said_ended_ago(100_000_000), Some(Duration::ZERO));
        assert_eq!(heeding.said_ended_ago(114_000_000), Some(s(9)));
        // An earlier end told late moves nothing back.
        heeding.lamp_did(crate::second_provider::Did::Said(1, 101_000_000));
        assert_eq!(heeding.said_ended_ago(114_000_000), Some(s(9)));
        // The answer began 18 s ago and ended 9 s ago: it goes on.
        let said_ago = to_the_end(Some(s(18)), heeding.said_ended_ago(114_000_000));
        assert_eq!(said_ago, Some(s(9)));
        let busy = || Signs {
            room: crate::room_told::Room::Busy,
            going_on: true,
            lamp_asked: false,
            turned: None,
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        assert!(
            went_on_told(
                5,
                busy(),
                said_ago,
                None,
                None,
                (true, false),
                Duration::ZERO,
                crate::second_provider::worker::BUSY_GOING_ON_FOR,
            )
            .going_on
        );
        assert!(
            !went_on_told(
                5,
                busy(),
                Some(s(18)),
                None,
                None,
                (true, false),
                Duration::ZERO,
                crate::second_provider::worker::BUSY_GOING_ON_FOR,
            )
            .going_on
        );
        // `PAI_FOLLOW_UPS` (the product owner, 25 Nov 2026: "about 20 s
        // after the lamp answers"): 18 s after its words goes on, 21 s
        // doesn't; the switch sets the window, `Heeding::busy_going_on_for`.
        assert!(
            went_on_told(
                5,
                busy(),
                Some(s(18)),
                None,
                None,
                (true, false),
                Duration::ZERO,
                crate::second_provider::worker::FOLLOW_UPS_GOING_ON_FOR,
            )
            .going_on
        );
        assert!(
            !went_on_told(
                5,
                busy(),
                Some(s(21)),
                None,
                None,
                (true, false),
                Duration::ZERO,
                crate::second_provider::worker::FOLLOW_UPS_GOING_ON_FOR,
            )
            .going_on
        );
        assert_eq!(heeding.busy_going_on_for(), s(15));
        heeding.taking_follow_ups();
        assert_eq!(heeding.busy_going_on_for(), s(20));
        // No words in the thread: none, whatever was played.
        assert_eq!(to_the_end(None, Some(s(1))), None);
        assert_eq!(to_the_end(Some(s(30)), None), Some(s(30)));
    }

    /// #1712 (the first builder at 01:50 and 02:04): a line said as a long
    /// story ends is in a conversation going on, though the thread's 45 s
    /// from the story's start have passed; 20 s after the lamp's words it
    /// isn't; a call carries as before.
    #[test]
    fn a_line_just_after_a_long_answer_is_in_a_conversation_going_on() {
        let s = Duration::from_secs;
        // The thread's window passed, the lamp's words ended just now.
        assert!(super::going_on_from(false, Some(s(0)), None));
        assert!(super::going_on_from(false, Some(s(20)), None));
        assert!(!super::going_on_from(false, Some(s(21)), None));
        // No words in the thread, no call: none.
        assert!(!super::going_on_from(false, None, None));
        assert!(super::going_on_from(false, None, Some(s(10))));
        assert!(super::going_on_from(true, Some(s(44)), None));
    }

    /// #8839: a no-look arithmetic follow-up 15 s after the answer, with
    /// product voice prints and optionally an earlier line recorded as another voice.
    /// Caller similarity cannot prevent admission or renewal (#10529).
    #[test]
    fn ordinary_follow_ups_renew_with_a_low_missing_or_carried_print() {
        use crate::room_told::Room;
        use crate::second_provider::{Did, Heard};

        #[derive(Default)]
        struct Voice(Option<(u64, Result<Vec<f32>, String>)>);
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                let score = f32::from(samples[0]) / 100.0;
                self.0 = Some((request, Ok(vec![score, (1.0 - score * score).sqrt()])));
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                self.0.take()
            }
        }
        let _one = crate::provider_worker::tests::one_thread();
        let say = |heeding: &mut super::Heeding, request, score: Option<i16>| {
            heeding.hear(
                request,
                Heard::Began {
                    over_the_lamps_voice: false,
                },
            );
            let samples = match score {
                Some(percent) => vec![percent; crate::same_voice::ASKED_AT],
                None => vec![1; 8_000],
            };
            heeding.hear(request, Heard::Samples(&samples));
            heeding.hear(request, Heard::Ended);
        };
        let run_with =
            |follow_ups: bool, score: Option<i16>, carried: bool, extra: &[(&str, &str)]| {
                let _clock = clock_with_history();
                // The product's follow-ups switch, on as the unit sets it or off.
                let mut changed: Vec<(&str, &str)> = vec![(
                    crate::said_to_me::FOLLOW_UPS,
                    if follow_ups { "on" } else { "off" },
                )];
                changed.extend_from_slice(extra);
                let mut heeding = product_heeding_with(Arc::default(), &changed);
                heeding.keeping_line_rooms();
                heeding.checking_the_voice_for_the_join(Box::new(Voice::default()));
                // Age the stored words past the fallback window so only the lamp's
                // playback-end timestamps can establish and renew this window.
                let first_words = Instant::now() - Duration::from_secs(90);
                let mut thread = crate::thread::Thread::new();
                thread.person("Hey Lamp, what is nine times eight?", true, first_words);
                thread.lamp(8, "Seventy-two.", first_words);
                *crate::thread::THREAD.lock().unwrap() = thread;
                say(&mut heeding, 8, Some(100));
                heeding
                    .for_services
                    .as_mut()
                    .unwrap()
                    .decided(8, true, false);
                heeding.lamp_did(Did::Said(8, monotonic_us()));
                if carried {
                    heeding.keep_spoken(9, &Vec::new(), (Room::Quiet, true), false, Some(0.26));
                    assert_eq!(heeding.another_person, Some(9));
                }

                crate::scenario_clock::elapse_in_pass(Duration::from_secs(15)).unwrap();
                say(&mut heeding, 10, score);
                let measured = heeding.for_services.as_mut().unwrap().likeness_so_far(10);
                assert_eq!(measured, score.map(|s| f32::from(s) / 100.0));
                let start = monotonic_us();
                let admitted = heeding
                    .heed(10, (start, start + 500_000), "And times two?", None)
                    .is_none();
                if admitted {
                    let next_words = first_words + Duration::from_secs(15);
                    {
                        let mut thread = crate::thread::THREAD.lock().unwrap();
                        thread.person("And times two?", true, next_words);
                        thread.lamp(10, "One hundred forty-four.", next_words);
                    }
                    heeding.lamp_did(Did::Said(10, start + 1_000_000));
                }
                // 31 s after the first answer and 15 s after the second. Only
                // an answer eligible to renew the window can carry this line.
                crate::scenario_clock::elapse_in_pass(Duration::from_secs(16)).unwrap();
                let start = monotonic_us();
                let renewed = heeding.signs(11, (start, start)).going_on;
                assert_eq!(
                    heeding.said_until_free_us == Some(start - 15_000_000),
                    renewed
                );
                crate::scenario_clock::elapse_in_pass(Duration::from_secs(6)).unwrap();
                let expired = monotonic_us();
                assert!(!heeding.signs(12, (expired, expired)).going_on);
                *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
                *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
                (admitted, renewed)
            };
        for score in [
            Some(10),
            Some(26),
            Some(27),
            Some(28),
            Some(29),
            Some(30),
            None,
            Some(100),
        ] {
            for carried in [false, true] {
                assert_eq!(
                    run_with(true, score, carried, &[]),
                    (true, true),
                    "{score:?}, carried={carried}"
                );
            }
        }
        // #9963: in the product, `PAI_SIMPLE_CALL`'s own window (a line
        // begun within 20 s of the end of the lamp's last words is let out,
        // and every answer renews it; switches.md, the product owner's
        // 27 Nov ruling) takes this line with `PAI_FOLLOW_UPS` off too.
        assert_eq!(
            run_with(false, Some(30), false, &[]),
            (true, true),
            "follow-ups off, simple call on"
        );
        // Without either, the older rule holds the no-look line and nothing
        // renews.
        assert_eq!(
            run_with(
                false,
                Some(26),
                false,
                &[(crate::second_provider::SIMPLE_CALL_ENVIRONMENT, "off")]
            ),
            (false, false),
            "switch off"
        );
    }

    /// `PAI_FOLLOW_UPS` in a room not busy (the product owner's "about 20 s
    /// after the lamp answers", 25 Nov 2026): on lamp-74ff "And of
    /// Argentina?" 35 s after a short answer was answered by the thread's
    /// 45 s from the answer's start. With the switch a conversation goes on
    /// 20 s from the end of the lamp's words, as in a busy room; the thread's
    /// window counts only where the lamp said no words, and a skill's yes
    /// awaited goes on from its say-back's end as before.
    #[test]
    fn with_follow_ups_a_conversation_goes_on_twenty_seconds_after_the_lamps_words() {
        let s = Duration::from_secs;
        let going_on = |follow_ups: bool, said_ago: Option<u64>, yes_going_on: bool| {
            let said_ago = said_ago.map(s);
            // Inside the thread's 45 s from the answer's start.
            let kept = super::thread_window_kept(follow_ups, true, said_ago, yes_going_on);
            super::going_on_from(kept, said_ago, None)
        };
        assert!(
            going_on(false, Some(35), false),
            "off: the thread's 45 s, as before"
        );
        assert!(
            !going_on(true, Some(35), false),
            "35 s after the lamp's words"
        );
        assert!(going_on(true, Some(20), false));
        assert!(!going_on(true, Some(21), false));
        assert!(
            going_on(true, None, false),
            "no words said: the thread's window"
        );
        assert!(going_on(true, Some(35), true), "a skill's yes awaited");
    }

    /// #1712, the first builder at 18:57: in a busy room a conversation goes
    /// on 15 s from the lamp's last words; in a quiet one, Live's 45 s.
    #[test]
    fn a_busy_rooms_conversation_goes_on_fifteen_seconds() {
        use crate::room_told::Room;
        let signs = |room| Signs {
            room,
            going_on: true,
            lamp_asked: false,
            turned: None,
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let s = Duration::from_secs;
        let went = |room, said: u64, called: Option<u64>| {
            super::went_on_told(
                1,
                signs(room),
                Some(s(said)),
                called.map(s),
                None,
                (true, false),
                Duration::ZERO,
                crate::second_provider::worker::BUSY_GOING_ON_FOR,
            )
            .going_on
        };
        assert!(went(Room::Busy, 10, None));
        assert!(!went(Room::Busy, 20, None));
        assert!(!went(Room::Busy, 44, None));
        assert!(
            went(Room::Busy, 30, Some(10)),
            "the person's call, 10 s ago"
        );
        assert!(went(Room::Quiet, 30, None));
        assert!(went(Room::Unknown, 44, None));
        // The first builder's agent on #2032 (03:09): after a 40 s answer
        // the thread's window has passed, and 10 s after the words the
        // quiet room's 20 s count; a busy room's don't.
        let after_words = |room| {
            super::went_on_told(
                1,
                signs(room),
                Some(s(10)),
                None,
                None,
                (false, false),
                Duration::ZERO,
                crate::second_provider::worker::BUSY_GOING_ON_FOR,
            )
            .going_on
        };
        assert!(!after_words(Room::Busy));
        assert!(after_words(Room::Quiet));
        assert!(after_words(Room::Unknown));
    }

    /// #1712, the first builder at 17:49: the journal names the sign that
    /// let a line out, never the session's trust or the room alone.
    #[test]
    fn the_journal_names_the_sign_that_let_a_line_out() {
        use crate::attention::{GOING_ON, ROOM_NOT_BUSY, TRUSTED, TURNED};
        assert_eq!(super::shown(TRUSTED, Some(TURNED)), TURNED);
        assert_eq!(super::shown(ROOM_NOT_BUSY, Some(GOING_ON)), GOING_ON);
        // A strong reason stays, and a weak one with no other sign (the
        // rule without `--spoken-to`) is the reason.
        let named = "its name was heard plainly in the room's sound";
        assert_eq!(super::shown(named, Some(TURNED)), named);
        assert_eq!(super::shown(TRUSTED, None), TRUSTED);
        // From the rule: someone turned to the lamp, in a trusted session.
        let busy = || Signs {
            room: crate::room_told::Room::Unknown,
            going_on: false,
            lamp_asked: false,
            turned: Some(true),
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let said = (10_000_000, 11_000_000);
        let mut heeding = Heeding::new(true, true, None, None);
        heeding.as_the_only_voice(true, false);
        for request in [1, 2, 3] {
            assert_eq!(
                heeding.judge(request, said, "Okay yeah sure.", busy()),
                None
            );
        }
        assert_eq!(heeding.attention.sign(Some(true)), Some(TURNED));
        assert_eq!(heeding.attention.sign(Some(false)), None);
    }

    /// `PAI_NAME_OR_FOLLOW_UP` on this route (the owner's desk on lamp-4ace,
    /// 22 October): in a busy room a face turned to the lamp lets no line
    /// out alone, and a line it was in, let out as the conversation going
    /// on, is no call that carries the next lines; with the name heard it is
    /// played. In a room not known to be busy the face lets a line out, in a
    /// session trusted or not, and is a call, as without the switch (the
    /// owner at 18:0x: one person at the desk does not say the lamp's name).
    #[test]
    fn with_name_or_follow_up_a_face_alone_lets_no_line_out_in_a_busy_room_on_this_route() {
        use crate::room_told::Room;
        let signs = |room, going_on, names: Vec<(u64, f32)>| Signs {
            room,
            going_on,
            lamp_asked: false,
            turned: Some(true),
            names,
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let said = (10_000_000, 11_000_000);
        let desk = |on: bool| {
            let mut heeding = Heeding::new(true, true, None, None);
            heeding.as_the_only_voice(true, false);
            if on {
                heeding.needing_name_or_follow_up();
            }
            heeding
        };
        let mut heeding = desk(true);
        for request in [1, 2, 3] {
            assert_eq!(
                heeding.judge(
                    request,
                    said,
                    "Okay yeah sure.",
                    signs(Room::Unknown, false, Vec::new())
                ),
                None,
                "{request}"
            );
            assert_eq!(
                heeding.attention.sign(Some(true)),
                Some(crate::attention::TURNED)
            );
        }
        assert_eq!(
            desk(true).judge(
                1,
                said,
                "Okay yeah sure.",
                signs(Room::Busy, false, Vec::new())
            ),
            Some(crate::attention::BUSY_TURNED_ALONE)
        );
        assert_eq!(
            desk(false).judge(
                1,
                said,
                "Okay yeah sure?",
                signs(Room::Busy, false, Vec::new())
            ),
            None
        );
        // With the name heard in the line's sound, the face confirms it.
        let named = vec![(said.0 + 100_000, 0.95)];
        assert_eq!(
            desk(true).judge(1, said, "What time is it?", signs(Room::Busy, false, named)),
            None
        );
        // Let out as the conversation going on: in a busy room a call only
        // without the switch; in a quiet one a call with it too.
        for (on, room, call) in [
            (true, Room::Busy, false),
            (false, Room::Busy, true),
            (true, Room::Quiet, true),
        ] {
            let mut heeding = desk(on);
            assert_eq!(
                heeding.judge(
                    1,
                    said,
                    "And what about tomorrow?",
                    signs(room, true, Vec::new())
                ),
                None
            );
            assert_eq!(heeding.called_at.is_some(), call, "{on} {room:?}");
        }
    }

    /// `PAI_NAME_OR_FOLLOW_UP` on this route: two people's lines the lamp
    /// holds in a quiet room, said to nobody with someone in view and turned
    /// away, are talk, and the second makes the room busy, where the next
    /// line is held as a busy room's. A lone voice
    /// with nobody in view leaves the room quiet however many of its lines
    /// are held (lamp-4ace, 22 Oct: an unseen person's call, misheard, and the
    /// lines after it turned the room busy, and the scene was lost). Without
    /// the switch they are held lines, no talk with `PAI_SPOKEN_TO`, and the
    /// room stays quiet.
    #[test]
    fn with_name_or_follow_up_two_peoples_held_lines_make_a_quiet_room_busy() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        let _clock = clock_with_history();
        use crate::room_told::Room;
        // A short root: a Unix socket's address holds 103 bytes.
        let root = std::path::PathBuf::from(format!("/tmp/lnh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut eyes = bus
            .publisher_declared(
                pai_msgs::Faces::TOPIC,
                &pai_msgs::Faces::declaration(),
                "eyes",
            )
            .unwrap();
        let mut after = |on: bool, in_view: bool| {
            *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
            let faces = pai_msgs::Faces {
                faces: if in_view {
                    vec![pai_msgs::Face {
                        pitch: None,
                        looking: None,
                        id: "at-the-desk".into(),
                        xmin: 0.4,
                        ymin: 0.0,
                        xmax: 0.7,
                        ymax: 0.3,
                        confidence: 0.9,
                        yaw: None,
                        facing: Some(false),
                        speaking: None,
                        follows: None,
                    }]
                } else {
                    Vec::new()
                },
            };
            eyes.publish_json(monotonic_us(), &faces).unwrap();
            let now_us = monotonic_us();
            {
                let mut room = crate::room_told::room().lock().unwrap();
                *room = crate::room_told::RoomTold::new();
                room.count_only_talk(true);
                room.count_held_talk(on);
                // Quiet: five minutes with no talk.
                room.at(now_us - 400_000_000);
                assert_eq!(room.at(now_us - 90_000_000), Room::Quiet);
            }
            let mut heeding = Heeding::new(true, true, Some(&root), None);
            heeding.as_the_only_voice(true, false);
            if on {
                heeding.needing_name_or_follow_up();
            }
            let lines = [
                "Did you get my message about the budget?",
                "Yes, I'll read it after lunch.",
                "Okay, sounds good.",
            ];
            let mut rooms = Vec::new();
            for (request, line) in (1..).zip(lines) {
                // Heard and closed by the engine, as it tells the room: a held
                // line is left unanswered.
                let said = (
                    now_us + request * 3_000_000,
                    now_us + request * 3_000_000 + 1,
                );
                crate::room_told::room()
                    .lock()
                    .unwrap()
                    .heard(request, said.0);
                let held = heeding.heed(request, said, line, None);
                let mut room = crate::room_told::room().lock().unwrap();
                room.ended(request, said.1);
                room.unanswered(request, said.1);
                rooms.push((held, room.at(said.1 + 1)));
            }
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            rooms
        };
        use crate::attention::{BUSY_UNCALLED, NOT_SPOKEN_TO};
        assert_eq!(
            after(true, true),
            [
                (Some(NOT_SPOKEN_TO), Room::Quiet),
                (Some(NOT_SPOKEN_TO), Room::Busy),
                (Some(BUSY_UNCALLED), Room::Busy),
            ]
        );
        assert_eq!(after(true, false), [(Some(NOT_SPOKEN_TO), Room::Quiet); 3]);
        assert_eq!(after(false, true), [(Some(NOT_SPOKEN_TO), Room::Quiet); 3]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `PAI_NAME_OR_FOLLOW_UP` on this route, in a busy room: a follow-up
    /// begun while the lamp's answer is still playing is in the conversation
    /// going on, however long it then goes on, whether the thread has that
    /// answer's words yet or only an earlier one's (a run on lamp-52e6 on
    /// 22 Oct: "Another one?" begun about 7 s after its ask, while the
    /// answer played, went unanswered). One begun 12 s after the words
    /// ended, without the name, is held.
    #[test]
    fn with_name_or_follow_up_a_follow_up_begun_while_the_answer_plays_goes_on() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        let _clock = clock_with_history();
        use crate::room_told::Room;
        let s = Duration::from_secs;
        // The ask's answer began `began_s` s ago and its words play until
        // `until_s` s from now (negative: ended that long ago); the thread
        // has its words, or only an answer of a minute before. The line began
        // `long` s ago and is judged now.
        let judged = |in_thread: bool, began_s: u64, until_s: i64, long: u64| {
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            {
                let mut room = crate::room_told::room().lock().unwrap();
                for other in 901..=903 {
                    room.unanswered(other, monotonic_us());
                }
                assert_eq!(room.at(monotonic_us()), Room::Busy);
            }
            let mut thread = crate::thread::Thread::new();
            let earlier = Instant::now() - s(60);
            thread.person("Lamp, what's the weather today?", true, earlier);
            thread.lamp(1, "Sunny and warm today.", earlier);
            if in_thread {
                let began = Instant::now() - s(began_s);
                thread.person("Lamp, tell me a joke.", true, began);
                thread.lamp(2, "Why did the lamp go to school?", began);
            }
            *crate::thread::THREAD.lock().unwrap() = thread;
            let mut heeding = Heeding::new(false, false, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.needing_name_or_follow_up();
            let now_us = monotonic_us();
            let until = now_us.saturating_add_signed(until_s * 1_000_000);
            heeding.lamp_did(crate::second_provider::Did::Said(2, until));
            let said = (now_us - long * 1_000_000, now_us);
            let held = heeding.heed(3, said, "Another one?", None);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            held
        };
        for in_thread in [true, false] {
            assert_eq!(
                judged(in_thread, 6, 3, 1),
                None,
                "still playing, {in_thread}"
            );
            assert_eq!(
                judged(in_thread, 25, -15, 17),
                None,
                "begun 2 s before the words ended, judged 15 s after, {in_thread}"
            );
            assert!(
                judged(in_thread, 25, -12, 0).is_some(),
                "begun 12 s after, {in_thread}"
            );
        }
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
    }

    /// Migrate's launch finding 2 on #3997 (Jarvis, lamp-3e83 on 30 Oct,
    /// request 130): in a quiet room, a follow-up begun 9 s after the lamp's
    /// words ended and spoken for 13 s was judged 22 s after them and held
    /// as no conversation going on. The windows are measured to the line's
    /// start: it goes on however long it runs; one begun 21 s after the
    /// words doesn't, however short; and the thread's 45 s from the answer's
    /// start is read the same way. Only with `PAI_WINDOW_FROM_START`: off,
    /// the long follow-up is held as before.
    #[test]
    fn a_long_follow_up_begun_inside_the_window_is_in_the_conversation() {
        let _one = crate::provider_worker::tests::one_thread();
        let s = Duration::from_secs;
        let judged = |from_start: bool, answer_began_s: u64, ended_s: i64, began_s: u64| {
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            let mut thread = crate::thread::Thread::new();
            let answered = Instant::now() - s(answer_began_s);
            thread.person("Lamp, what's the weather today?", true, answered);
            thread.lamp(1, "Sunny and warm today.", answered);
            *crate::thread::THREAD.lock().unwrap() = thread;
            let mut heeding = Heeding::new(false, false, None, None);
            heeding.as_the_only_voice(true, false);
            if from_start {
                heeding.measuring_windows_from_start();
            }
            let now_us = monotonic_us();
            let until = now_us.saturating_add_signed(-ended_s * 1_000_000);
            heeding.lamp_did(crate::second_provider::Did::Said(1, until));
            let said = (now_us - began_s * 1_000_000, now_us);
            heeding.heed(
                2,
                said,
                "And what about the rest of the week, will it rain on the weekend?",
                None,
            )
        };
        // The answer began 60 s ago, past the thread's 45 s, so only the
        // 20 s after the lamp's words is left.
        assert_eq!(judged(true, 60, 22, 13), None, "begun 9 s after, 13 s long");
        assert_eq!(
            judged(true, 60, 35, 16),
            None,
            "begun 19 s after, 16 s long"
        );
        assert!(
            judged(true, 60, 22, 1).is_some(),
            "begun 21 s after, 1 s long"
        );
        // The thread's own window: the answer began 50 s ago, the line 40 s
        // into it, and its words (no end known) 50 s ago.
        assert_eq!(judged(true, 50, 50, 10), None, "begun 40 s into the thread");
        // Off: measured to the judging, as before.
        assert!(judged(false, 60, 22, 13).is_some(), "off, begun 9 s after");
        assert!(
            judged(false, 50, 50, 10).is_some(),
            "off, 40 s into the thread"
        );
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
    }

    /// `PAI_NAME_OR_FOLLOW_UP` on this route: a line the same-voice check
    /// reads in another voice than the conversation's, ready at its verdict,
    /// is a second person at the lamp, and the room is busy for that line's
    /// own verdict, so a face turned to the lamp doesn't let it out (a
    /// reviewer's P2 on #2967: it was played as "someone is turned to the
    /// lamp" in the room it made busy). As (held, room): another voice with a
    /// face, held, busy; with no face, held, busy; with the name, played,
    /// busy; the conversation's own voice with a face, played, unknown; and
    /// without the switch another voice with a face is played and the room
    /// stays unknown.
    #[test]
    fn with_name_or_follow_up_another_voice_makes_the_room_busy_before_its_own_verdict() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        use crate::room_told::Room;
        use crate::second_provider::Heard;
        /// Prints by a line's first sample, answered at once: 1 is A's
        /// voice, -1 B's.
        #[derive(Default)]
        struct Voice(std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>);
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                let print = if samples[0] > 0 {
                    vec![1.0, 0.0]
                } else {
                    vec![0.0, 1.0]
                };
                self.0.push_back((request, Ok(print)));
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                self.0.pop_front()
            }
        }
        // A short root: a Unix socket's address holds 103 bytes.
        let root = std::path::PathBuf::from(format!("/tmp/lnv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut eyes = bus
            .publisher_declared(
                pai_msgs::Faces::TOPIC,
                &pai_msgs::Faces::declaration(),
                "eyes",
            )
            .unwrap();
        let mut look = |turned: bool| {
            let faces = pai_msgs::Faces {
                faces: vec![pai_msgs::Face {
                    pitch: None,
                    looking: None,
                    id: "at-the-desk".into(),
                    xmin: 0.4,
                    ymin: 0.0,
                    xmax: 0.7,
                    ymax: 0.3,
                    confidence: 0.9,
                    yaw: None,
                    facing: Some(turned),
                    speaking: None,
                    follows: None,
                }],
            };
            eyes.publish_json(pai_ipc::monotonic_us(), &faces).unwrap();
        };
        let said = (10_000_000, 11_000_000);
        let line = |heeding: &mut Heeding, request: u64, voice: i16, words: &str| {
            heeding.hear(
                request,
                Heard::Began {
                    over_the_lamps_voice: false,
                },
            );
            heeding.hear(request, Heard::Samples(&[voice; 48_000]));
            heeding.hear(request, Heard::Ended);
            let held = heeding.heed(request, said, words, None);
            let mut thread = crate::thread::THREAD.lock().unwrap();
            thread.person(words, true, Instant::now());
            if held.is_none() {
                thread.lamp(request, "Sure.", Instant::now());
            }
            held.is_some()
        };
        let mut judged = |on: bool, voice: i16, words: &str, turned: bool| {
            *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
            {
                let mut room = crate::room_told::room().lock().unwrap();
                *room = crate::room_told::RoomTold::new();
                room.count_only_talk(true);
                room.count_held_talk(on);
            }
            let mut heeding = Heeding::new(true, true, Some(&root), None);
            heeding.as_the_only_voice(true, false);
            if on {
                heeding.needing_name_or_follow_up();
            }
            heeding.checking_the_voice(Box::new(Voice::default()));
            // A calls the lamp, facing it: A's voice is the conversation's.
            look(true);
            assert!(!line(&mut heeding, 1, 1, "Lamp, what time is it?"));
            look(turned);
            let held = line(&mut heeding, 2, voice, words);
            let room = crate::room_told::room().lock().unwrap().at(monotonic_us());
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            (held, room)
        };
        let follow_up = "And what about tomorrow?";
        assert_eq!(judged(true, -1, follow_up, true), (true, Room::Busy));
        assert_eq!(judged(true, -1, follow_up, false), (true, Room::Busy));
        assert_eq!(
            judged(true, -1, "Lamp, and what about tomorrow?", true),
            (false, Room::Busy)
        );
        assert_eq!(judged(true, 1, follow_up, true), (false, Room::Unknown));
        assert_eq!(judged(false, -1, follow_up, true), (false, Room::Unknown));
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `PAI_NAME_OR_FOLLOW_UP`'s known limit on this route, as built: the
    /// person at the desk faces the lamp while a colleague off camera talks
    /// with them, and there is no voice model. One face is in view, turned
    /// to the lamp, in a room not known to be busy, so every line is let out
    /// by the face, nothing is held, and the room never turns busy: the
    /// desk talk is answered, as without the switch, until a line is held. A
    /// run on the lamp must say whether the colleague was in view and
    /// whether the voice model was on.
    #[test]
    fn with_name_or_follow_up_a_colleague_off_camera_is_answered_while_the_person_faces_the_lamp() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        // A short root: a Unix socket's address holds 103 bytes.
        let root = std::path::PathBuf::from(format!("/tmp/lnc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut eyes = bus
            .publisher_declared(
                pai_msgs::Faces::TOPIC,
                &pai_msgs::Faces::declaration(),
                "eyes",
            )
            .unwrap();
        let faces = pai_msgs::Faces {
            faces: vec![pai_msgs::Face {
                pitch: None,
                looking: None,
                id: "at-the-desk".into(),
                xmin: 0.4,
                ymin: 0.0,
                xmax: 0.7,
                ymax: 0.3,
                confidence: 0.9,
                yaw: None,
                facing: Some(true),
                speaking: None,
                follows: None,
            }],
        };
        eyes.publish_json(pai_ipc::monotonic_us(), &faces).unwrap();
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        {
            let mut room = crate::room_told::room().lock().unwrap();
            *room = crate::room_told::RoomTold::new();
            room.count_only_talk(true);
            room.count_held_talk(true);
        }
        let mut heeding = Heeding::new(true, true, Some(&root), None);
        heeding.as_the_only_voice(true, false);
        heeding.needing_name_or_follow_up();
        let now_us = monotonic_us();
        for (request, line) in (1..).zip([
            "Did you get my message about the budget?",
            "Yes, I'll read it after lunch.",
            "Can we move the meeting to three?",
            "Sure, three works for me.",
        ]) {
            let said = (
                now_us + request * 3_000_000,
                now_us + request * 3_000_000 + 1,
            );
            crate::room_told::room()
                .lock()
                .unwrap()
                .heard(request, said.0);
            assert_eq!(heeding.heed(request, said, line, None), None, "{line}");
            let mut room = crate::room_told::room().lock().unwrap();
            room.ended(request, said.1);
            room.spoke(request, said.1);
        }
        let room = crate::room_told::room()
            .lock()
            .unwrap()
            .at(now_us + 13_000_000);
        assert_ne!(room, crate::room_told::Room::Busy);
        *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `PAI_NAME_OR_FOLLOW_UP` on this route: two faces in the eyes' newest
    /// look make the room this route keeps busy at once, and the line in
    /// hand is judged in it: a face turned to the lamp lets nothing out
    /// alone. One face, or the switch off, leaves the room as it was, and
    /// the face lets the line out. On the real clock, a moment.
    #[test]
    fn with_name_or_follow_up_two_faces_in_view_make_the_room_busy() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        use crate::room_told::Room;
        // A short root: a Unix socket's address holds 103 bytes.
        let root = std::path::PathBuf::from(format!("/tmp/lnf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut eyes = bus
            .publisher_declared(
                pai_msgs::Faces::TOPIC,
                &pai_msgs::Faces::declaration(),
                "eyes",
            )
            .unwrap();
        let face = |id: &str, facing: bool| pai_msgs::Face {
            pitch: None,
            looking: None,
            id: id.into(),
            xmin: 0.4,
            ymin: 0.0,
            xmax: 0.7,
            ymax: 0.3,
            confidence: 0.9,
            yaw: None,
            facing: Some(facing),
            speaking: None,
            follows: None,
        };
        let mut judged = |on: bool, faces: Vec<pai_msgs::Face>| {
            *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
            {
                let mut room = crate::room_told::room().lock().unwrap();
                *room = crate::room_told::RoomTold::new();
                room.count_only_talk(true);
                room.count_held_talk(on);
            }
            eyes.publish_json(pai_ipc::monotonic_us(), &pai_msgs::Faces { faces })
                .unwrap();
            let mut heeding = Heeding::new(true, true, Some(&root), None);
            heeding.as_the_only_voice(true, false);
            if on {
                heeding.needing_name_or_follow_up();
            }
            let now_us = monotonic_us();
            let held = heeding.heed(1, (now_us, now_us + 1_000_000), "Okay yeah sure.", None);
            let room = crate::room_told::room().lock().unwrap().at(now_us);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            (room, held)
        };
        let two = || vec![face("a", true), face("b", false)];
        assert_eq!(
            judged(true, two()),
            (Room::Busy, Some(crate::attention::BUSY_TURNED_ALONE))
        );
        assert_eq!(judged(true, vec![face("a", true)]), (Room::Unknown, None));
        assert_eq!(judged(false, two()), (Room::Unknown, None));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// An owned short socket root. Refuse a pre-existing path rather than
    /// deleting evidence from a different run with a reused PID.
    struct TwoFacesRoot(std::path::PathBuf);

    impl TwoFacesRoot {
        fn new(suffix: &str) -> Self {
            let root =
                std::path::PathBuf::from(format!("/tmp/ltfr-{}-{suffix}", std::process::id()));
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(&root)
                .unwrap();
            Self(root)
        }
    }

    impl Drop for TwoFacesRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn two_faces_payload(count: usize) -> pai_msgs::Faces {
        assert!(count <= 2);
        pai_msgs::Faces {
            faces: [("a", true), ("b", false)]
                .into_iter()
                .take(count)
                .map(|(id, facing)| pai_msgs::Face {
                    pitch: None,
                    looking: None,
                    id: id.into(),
                    xmin: 0.4,
                    ymin: 0.0,
                    xmax: 0.7,
                    ymax: 0.3,
                    confidence: 0.9,
                    yaw: None,
                    facing: Some(facing),
                    speaking: None,
                    follows: None,
                })
                .collect(),
        }
    }

    #[test]
    fn two_faces_latest_expiry_refuses_turned_and_count_on_the_real_bus() {
        let _one = crate::provider_worker::tests::one_thread();
        assert!(!crate::scenario_clock::is_active());
        let root = TwoFacesRoot::new("e");
        let bus = pai_bus::Bus::new(&root.0).unwrap();
        let mut eyes = bus
            .publisher_declared(
                pai_msgs::Faces::TOPIC,
                &pai_msgs::Faces::declaration(),
                "eyes",
            )
            .unwrap();
        eyes.expires_after(Some(Duration::ZERO));
        let at_us = pai_ipc::monotonic_us();
        eyes.publish_json(at_us, &two_faces_payload(2)).unwrap();
        let initial = bus.latest(pai_msgs::Faces::TOPIC).unwrap().unwrap();
        assert_eq!(initial.header.at_us, at_us);
        assert_eq!(initial.header.expires_ms, Some(0));
        let due = initial
            .header
            .at_unix_ms
            .checked_add(pai_bus::EXPIRY_GRACE_MS)
            .and_then(|at| at.checked_add(1))
            .unwrap();
        let started = Instant::now();
        let watchdog = started + Duration::from_secs(10);
        let sample = || {
            let before = Instant::now();
            let wall = unix_ms(SystemTime::now());
            let after = Instant::now();
            (before, wall, after)
        };
        let initial_sample = sample();
        let mut previous_wall = initial_sample.1;
        let final_sample;
        loop {
            let current_sample = sample();
            let wall = current_sample.1;
            assert!(
                wall >= previous_wall,
                "wall-clock-step/setup failure: previous={previous_wall} current={wall}"
            );
            previous_wall = wall;
            assert!(
                Instant::now() < watchdog,
                "wall-clock expiry/setup watchdog: current={wall} due={due}"
            );
            if wall >= due {
                final_sample = current_sample;
                break;
            }
            std::thread::sleep(Duration::from_millis(1).min(Duration::from_millis(due - wall)));
        }
        let expired = bus.latest(pai_msgs::Faces::TOPIC).unwrap().unwrap();
        assert_eq!(expired.header.at_us, at_us);
        assert!(
            expired.expired,
            "actual latest expiry/setup failure at wall={}",
            unix_ms(SystemTime::now())
        );
        assert_eq!(crate::bus_out::someone_turned_to_lamp(&bus), None);
        assert_eq!(crate::bus_out::faces_in_view(&bus), None);
        eprintln!(
            "two_faces_expiry {}",
            serde_json::json!({"header_at_unix_ms": initial.header.at_unix_ms, "expires_ms": initial.header.expires_ms, "grace_ms": pai_bus::EXPIRY_GRACE_MS, "independent_due_unix_ms": due, "observed_unix_ms": unix_ms(SystemTime::now()), "actual_latest_expired": expired.expired, "host_elapsed_us": started.elapsed().as_micros(), "initial_wall_ms": initial_sample.1, "initial_host_bracket_us": [initial_sample.0.duration_since(started).as_micros(), initial_sample.2.duration_since(started).as_micros()], "final_wall_ms": final_sample.1, "final_host_bracket_us": [final_sample.0.duration_since(started).as_micros(), final_sample.2.duration_since(started).as_micros()], "drift_classified": false})
        );
    }

    /// `PAI_NAME_OR_FOLLOW_UP` on this route, through the thread and the
    /// lamp's words as the route keeps them: after "Lamp, what's the weather
    /// today?" was answered, in a busy room, a follow-up said 5 s after the
    /// lamp's words ended is played as the conversation going on, and so is
    /// one begun 5 s after them that went on 7 s, judged 12 s after them
    /// (a reviewer's P2 on #2967: the window runs to the line's start, not
    /// its verdict); one begun 12 s after, without the name, is held; with
    /// the name it is played. Without the switch the 12 s one is played, in
    /// a busy room's 15 s. In a quiet room the windows are as without the
    /// switch: 12 s and 15 s after the words are played.
    #[test]
    fn with_name_or_follow_up_a_follow_up_goes_on_only_eight_seconds() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        let _clock = clock_with_history();
        let s = Duration::from_secs;
        let judged = |on: bool, busy: bool, ago: u64, long: u64, heard: &str| {
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            if busy {
                let mut room = crate::room_told::room().lock().unwrap();
                for other in 901..=903 {
                    room.unanswered(other, monotonic_us());
                }
                assert_eq!(room.at(monotonic_us()), Room::Busy);
            }
            // The answer began 2 s before its words ended, `ago` s ago.
            let began = Instant::now() - s(ago + 2);
            let mut thread = crate::thread::Thread::new();
            thread.person("Lamp, what's the weather today?", true, began);
            thread.lamp(1, "Sunny and warm today.", began);
            *crate::thread::THREAD.lock().unwrap() = thread;
            let mut heeding = Heeding::new(false, false, None, None);
            heeding.as_the_only_voice(true, false);
            if on {
                heeding.needing_name_or_follow_up();
            }
            heeding.lamp_did(crate::second_provider::Did::Said(
                1,
                monotonic_us() - ago * 1_000_000,
            ));
            // Begun `long` s ago, and heard to its end now.
            let now_us = monotonic_us();
            let said = (now_us - long * 1_000_000, now_us + 1_000_000);
            heeding.heed(2, said, heard, None)
        };
        use crate::room_told::Room;
        let follow_up = "And what about tomorrow?";
        assert_eq!(judged(true, true, 5, 0, follow_up), None, "5 s");
        assert_eq!(
            judged(true, true, 12, 7, follow_up),
            None,
            "begun 5 s after, judged 12 s after"
        );
        assert!(judged(true, true, 12, 0, follow_up).is_some(), "12 s");
        assert_eq!(
            judged(true, true, 12, 0, "Lamp, and what about tomorrow?"),
            None,
            "12 s, the name"
        );
        assert_eq!(judged(false, true, 12, 0, follow_up), None, "without");
        // A quiet room: as without the switch.
        for ago in [5, 12, 15] {
            assert_eq!(
                judged(true, false, ago, 0, follow_up),
                None,
                "quiet, {ago} s"
            );
            assert_eq!(
                judged(false, false, ago, 0, follow_up),
                None,
                "without, {ago} s"
            );
        }
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
    }

    /// #829 on the second route (#1712, Tests' map item 1): with
    /// `PAI_SAME_VOICE_MODEL`, a line in another voice than the
    /// conversation's, going on from it, is held as no part of it; after
    /// it, a question in the conversation's own voice goes on, as on Live.
    #[test]
    fn another_voice_going_on_is_held_and_the_conversations_own_goes_on() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        use crate::second_provider::Heard;
        /// Prints by a line's first sample, answered at once: 1 is A's
        /// voice, -1 B's.
        #[derive(Default)]
        struct Voice(std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>);
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                let print = if samples[0] > 0 {
                    vec![1.0, 0.0]
                } else {
                    vec![0.0, 1.0]
                };
                self.0.push_back((request, Ok(print)));
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                self.0.pop_front()
            }
        }
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        {
            let mut room = crate::room_told::room().lock().unwrap();
            *room = crate::room_told::RoomTold::new();
            room.count_only_talk(true);
        }
        let said = (10_000_000, 11_000_000);
        let mut heeding = Heeding::new(true, true, None, None);
        heeding.as_the_only_voice(true, false);
        heeding.checking_the_voice(Box::new(Voice::default()));
        let line = |heeding: &mut Heeding, request: u64, voice: i16, words: &str| {
            heeding.hear(
                request,
                Heard::Began {
                    over_the_lamps_voice: false,
                },
            );
            heeding.hear(request, Heard::Samples(&[voice; 48_000]));
            heeding.hear(request, Heard::Ended);
            let held = heeding.heed(request, said, words, None);
            let mut thread = crate::thread::THREAD.lock().unwrap();
            thread.person(words, true, Instant::now());
            if held.is_none() {
                thread.lamp(request, "Sure.", Instant::now());
            }
            held
        };
        // A calls the lamp: A's voice is the conversation's.
        assert_eq!(line(&mut heeding, 1, 1, "Lamp, what time is it?"), None);
        // B, going on from it in another voice: held.
        assert!(
            line(&mut heeding, 2, -1, "And what about tomorrow?").is_some(),
            "another voice is no part of the conversation"
        );
        // A again, a question: the conversation goes on.
        assert_eq!(line(&mut heeding, 3, 1, "And what about tomorrow?"), None);
        // Without the check, B's line would have gone on.
        let mut unchecked = Heeding::new(true, true, None, None);
        unchecked.as_the_only_voice(true, false);
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
        crate::room_told::room()
            .lock()
            .unwrap()
            .count_only_talk(true);
        assert_eq!(line(&mut unchecked, 1, 1, "Lamp, what time is it?"), None);
        assert_eq!(
            line(&mut unchecked, 2, -1, "And what about tomorrow?"),
            None
        );
        *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
    }

    /// `PAI_SAME_VOICE_FOR=services`: the prints feed the linked services'
    /// judge (a send's `Alike`, a read's `Conversation`), and every
    /// conversation rule sees no print, as without a model: #829's scene,
    /// B's line going on in another voice, goes on as it does unchecked, and
    /// each family of decisions that reads a print (the conversation's
    /// check and the rules on `voice_going_on`, joining a cut line, the
    /// Policy's `like_asker`) reads none.
    #[test]
    fn prints_for_the_services_alone_feed_their_judge_and_no_conversation_rule() {
        let _one = crate::provider_worker::tests::one_thread();
        use crate::second_provider::Heard;
        /// Prints by a line's first sample, answered at once: 1 is A's
        /// voice, -1 B's.
        #[derive(Default)]
        struct Voice(std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>);
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                let print = if samples[0] > 0 {
                    vec![1.0, 0.0]
                } else {
                    vec![0.0, 1.0]
                };
                self.0.push_back((request, Ok(print)));
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                self.0.pop_front()
            }
        }
        let said = (10_000_000, 11_000_000);
        let line = |heeding: &mut Heeding, request: u64, voice: i16, words: &str| {
            heeding.hear(
                request,
                Heard::Began {
                    over_the_lamps_voice: false,
                },
            );
            heeding.hear(request, Heard::Samples(&[voice; 48_000]));
            heeding.hear(request, Heard::Ended);
            let held = heeding.heed(request, said, words, None);
            let mut thread = crate::thread::THREAD.lock().unwrap();
            thread.person(words, true, Instant::now());
            if held.is_none() {
                thread.lamp(request, "Sure.", Instant::now());
            }
            held
        };
        let scene = |services: bool| {
            *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
            {
                let mut room = crate::room_told::room().lock().unwrap();
                *room = crate::room_told::RoomTold::new();
                room.count_only_talk(true);
            }
            let mut heeding = Heeding::new(true, true, None, None);
            heeding.as_the_only_voice(true, false);
            if services {
                heeding.checking_the_voice_for_services(Box::new(Voice::default()));
            }
            let verdicts = [
                line(&mut heeding, 1, 1, "Lamp, what time is it?"),
                line(&mut heeding, 2, -1, "And what about tomorrow?"),
                line(&mut heeding, 3, 1, "And what about tomorrow?"),
            ];
            (heeding, verdicts)
        };
        let (mut unchecked, without) = scene(false);
        let (mut heeding, with) = scene(true);
        // #829's scene: B's line goes on, as without the model (with the
        // model for every rule it is held:
        // `another_voice_going_on_is_held_and_the_conversations_own_goes_on`).
        assert_eq!(with, without);
        assert_eq!(with, [None, None, None]);
        // The services' judge reads the prints: A's two lines alike, B's
        // not; A's in the conversation's voice, B's, not kept as it, not.
        let services = heeding.kept_voices().expect("the services' prints");
        let near = |likeness: Option<f32>, to: f32| {
            likeness.is_some_and(|likeness| (likeness - to).abs() < 0.01)
        };
        assert!(near(services.alike(1, 3), 1.0));
        assert!(near(services.alike(1, 2), 0.0));
        assert!(near(services.likeness_so_far(3), 1.0));
        assert!(near(services.likeness_so_far(2), 0.0));
        assert_eq!(services.take_late_other(), None, "ends no conversation");
        // Every conversation decision reads no print.
        assert!(heeding.voices.is_none());
        for request in [2, 3] {
            assert_eq!(
                heeding.voice_going_on(request, true),
                unchecked.voice_going_on(request, true),
                "the conversation's check, {request}"
            );
            assert_eq!(heeding.voice_going_on(request, true).3, None);
        }
        assert_eq!(heeding.same_speaker(1, 2), unchecked.same_speaker(1, 2));
        assert_eq!(heeding.same_speaker(1, 3), unchecked.same_speaker(1, 3));
        assert_eq!(
            crate::addressed::like_asker(heeding.voices.as_mut(), 3, true),
            None,
            "the Policy's like_asker"
        );
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
    }

    /// Ten's trace on #3126 (05:0x), pinned for the owner's question 4 (the
    /// first builder at 05:28): with `PAI_SAME_VOICE_MODEL`,
    /// `PAI_SPOKEN_TO` and `PAI_NAME_OR_FOLLOW_UP`, an answered ask, then
    /// another line begun 4 s after the answer's words ended, inside
    /// [`crate::name_or_follow_up::FOLLOW_UP_FOR`]. In another voice than
    /// the asker's (a likeness under [`crate::same_voice::DIFFERENT_BELOW`])
    /// it is held: a colleague's line, and as much a second person's real
    /// follow-up. With no likeness at its verdict (its print not back) it
    /// goes on, and the journal says it was judged without the voice check.
    /// The asker's own voice goes on, judged. In a room already busy, with
    /// the call and the answer's start past the 8 s, so that only the end
    /// of the lamp's words lets a line go on; 9 s after it, past the 8 s,
    /// every line is held (reviewer-two's P3 on #3139).
    #[test]
    fn a_line_4_s_after_an_answer_is_held_by_another_voice_or_goes_on_judged_without_it() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        let _clock = clock_with_history();
        use crate::second_provider::{Did, Heard};
        use std::sync::{Arc, Mutex};
        /// Prints by a line's first sample: 1 is the asker's voice, -1
        /// another's. Another's print comes back only with `back`.
        struct Voice {
            prints: std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>,
            back: bool,
        }
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                if samples[0] > 0 {
                    self.prints.push_back((request, Ok(vec![1.0, 0.0])));
                } else if self.back {
                    self.prints.push_back((request, Ok(vec![0.0, 1.0])));
                }
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                self.prints.pop_front()
            }
        }
        let hear = |heeding: &mut Heeding, request: u64, voice: i16| {
            heeding.hear(
                request,
                Heard::Began {
                    over_the_lamps_voice: false,
                },
            );
            heeding.hear(request, Heard::Samples(&[voice; 48_000]));
            heeding.hear(request, Heard::Ended);
        };
        // Whether the second line, in `voice`, begun `ended_s` after the
        // answer's words ended, is held, and the journal's lines. The room
        // is already busy, so only `FOLLOW_UP_FOR` from the end of the
        // lamp's words or the call lets a line go on, and the call is
        // backdated past it: the reply's end alone decides (reviewer-two's
        // P3 on #3139).
        let judged = |voice: i16, back: Option<bool>, ended_s: u64| -> (bool, Vec<String>) {
            *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
            {
                let mut room = crate::room_told::room().lock().unwrap();
                *room = crate::room_told::RoomTold::new();
                room.count_only_talk(true);
                room.count_held_talk(true);
            }
            let journal = Arc::new(Mutex::new(Vec::new()));
            let mut heeding = Heeding::new(true, true, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.needing_name_or_follow_up();
            let into = Arc::clone(&journal);
            // No `back`: no voice check at all.
            heeding.voices = back.map(|back| {
                crate::same_voice::Voices::journaled(
                    Box::new(Voice {
                        prints: Default::default(),
                        back,
                    }) as Box<dyn crate::same_voice::Printer>,
                    Arc::new(move |line: &str| into.lock().unwrap().push(line.to_owned())),
                )
            });
            // The asker calls the lamp, and is answered for 6 s: the call
            // ended `ended_s` + 8 s ago, the answer began `ended_s` + 6 s ago,
            // past the 8 s from its start, and its words ended `ended_s` ago.
            let now_us = monotonic_us();
            let ago_us = |s: u64| now_us - s * 1_000_000;
            let ago = |s: u64| Instant::now() - Duration::from_secs(s);
            hear(&mut heeding, 1, 1);
            let call = "Lamp, what time is it?";
            assert_eq!(
                heeding.heed(1, (ago_us(ended_s + 9), ago_us(ended_s + 8)), call, None),
                None
            );
            heeding.called_at = Some(ago(ended_s + 8));
            {
                let mut thread = crate::thread::THREAD.lock().unwrap();
                thread.person(call, true, ago(ended_s + 8));
                thread.lamp(1, "It's ten past six.", ago(ended_s + 6));
            }
            heeding.lamp_did(Did::Said(1, ago_us(ended_s)));
            // Two people talking at the desk: the room is busy.
            assert!(crate::room_told::room().lock().unwrap().two_people(now_us));
            hear(&mut heeding, 2, voice);
            let line = "Did you send the slides?";
            let held = heeding
                .heed(2, (now_us, now_us + 1_500_000), line, None)
                .is_some();
            *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            let lines = journal.lock().unwrap().clone();
            (held, lines)
        };
        let without =
            "request 2: judged without the voice check: its voice print was not back at its answer";
        let said_without = |lines: &[String]| lines.iter().any(|line| line.contains(without));
        // Another voice, its print back: under 0.30, held, judged.
        let (held, lines) = judged(-1, Some(true), 4);
        assert!(held, "another voice 4 s after the answer is held");
        assert!(!said_without(&lines), "{lines:?}");
        // Another voice, its print not back at its verdict: it goes on, and
        // the journal says so.
        let (held, lines) = judged(-1, Some(false), 4);
        assert!(!held, "with no likeness it goes on");
        assert!(said_without(&lines), "{lines:?}");
        // The asker's own voice: it goes on, judged.
        let (held, lines) = judged(1, Some(true), 4);
        assert!(!held, "the asker's own follow-up goes on");
        assert!(!said_without(&lines), "{lines:?}");
        // Without the voice check, the same line in another voice goes on:
        // the hold is the check's.
        let (held, lines) = judged(-1, None, 4);
        assert!(!held, "unchecked, another voice goes on");
        assert!(lines.is_empty(), "{lines:?}");
        // Just past the 8 s: no conversation goes on in the busy room, so
        // even the asker's own line is held, and nothing is judged without
        // the check.
        let (held, lines) = judged(1, Some(true), 9);
        assert!(held, "9 s after the answer, past FOLLOW_UP_FOR, it is held");
        assert!(!said_without(&lines), "{lines:?}");
        let (held, lines) = judged(-1, Some(false), 9);
        assert!(held, "past FOLLOW_UP_FOR, a line with no print is held too");
        assert!(!said_without(&lines), "{lines:?}");
    }

    /// The desk tests use 1 for the caller's voice and -1 for another.
    #[derive(Default)]
    struct CarryVoice {
        prints: std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>,
    }

    impl crate::same_voice::Printer for CarryVoice {
        fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
            let print = match samples[0] {
                1 => vec![1.0, 0.0],
                -1 => vec![0.0, 1.0],
                _ => return true,
            };
            self.prints.push_back((request, Ok(print)));
            true
        }
        fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
            self.prints.pop_front()
        }
    }

    /// Desk fixture with the speaking face reader and voice prints.
    pub(super) struct CarryDesk {
        pub(super) heeding: Heeding,
        eyes: Arc<crate::speaking_faces::SpeakingFaces>,
        /// The clocks the lines' windows are laid out from: each line 2 s
        /// long, 3 s after the one before.
        start: (Instant, u64),
        request: u64,
        seq: u64,
        /// The request the lamp last answered ([`Self::answered_ms`]).
        answered: u64,
    }

    impl CarryDesk {
        pub(super) fn new_in(busy: bool) -> Self {
            *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
            {
                let mut room = crate::room_told::room().lock().unwrap();
                *room = crate::room_told::RoomTold::new();
                room.count_only_talk(true);
                room.count_held_talk(true);
                room.end_busy_sooner(true);
                room.end_busy_once_answered(true);
            }
            let mut heeding = Heeding::new(true, true, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.needing_name_or_follow_up();
            let voice = CarryVoice::default();
            heeding.voices = Some(crate::same_voice::Voices::new(
                Box::new(voice) as Box<dyn crate::same_voice::Printer>
            ));
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            heeding.seeing_speaking_faces(eyes.clone(), None);
            let mut desk = Self {
                heeding,
                eyes,
                start: (Instant::now(), monotonic_us()),
                request: 0,
                seq: 0,
                answered: 0,
            };
            assert_eq!(
                desk.line(1, "f1", "Lamp, what time is it?"),
                None,
                "the call"
            );
            desk.called_long_ago();
            if busy {
                assert!(
                    crate::room_told::room()
                        .lock()
                        .unwrap()
                        .two_people(monotonic_us())
                );
            }
            desk
        }

        /// The call is long past, so only the lamp's words carry.
        fn called_long_ago(&mut self) {
            self.heeding.called_at = Some(Instant::now() - Duration::from_secs(60));
        }

        /// The lamp's answer to the last line, its words ended `gap_ms` ago.
        fn answered_ms(&mut self, gap_ms: u64) {
            self.answered = self.request;
            self.words_ended_ms(gap_ms);
            self.heeding.lamp_did(crate::second_provider::Did::Said(
                self.request,
                monotonic_us() - gap_ms * 1_000,
            ));
        }

        /// The thread's last answer, to the request last answered, its words
        /// ended `gap_ms` ago.
        fn words_ended_ms(&mut self, gap_ms: u64) {
            let ago = |ms: u64| Instant::now() - Duration::from_millis(ms);
            let mut thread = crate::thread::Thread::new();
            thread.person("What time is it?", true, ago(gap_ms + 4_000));
            thread.lamp(self.answered, "It's ten past six.", ago(gap_ms + 2_000));
            *crate::thread::THREAD.lock().unwrap() = thread;
        }

        pub(super) fn answered(&mut self, gap: u64) {
            self.answered_ms(gap * 1_000);
        }

        /// A line of `words` in `voice`, `face` seen speaking it ("" none):
        /// why it is held, if it is.
        pub(super) fn line(&mut self, voice: i16, face: &str, words: &str) -> Option<&'static str> {
            let index = self.request + 1;
            let (_, now_us) = self.start;
            let began = now_us + (index * 3_000 + 1_000) * 1_000;
            self.line_at(voice, face, words, began)
        }

        /// [`Self::line`], begun at `began_us`.
        fn line_at(
            &mut self,
            voice: i16,
            face: &str,
            words: &str,
            began_us: u64,
        ) -> Option<&'static str> {
            use pai_msgs::{Face, Faces, Speaking, SpeakingState};
            self.request += 1;
            let index = self.request;
            let (now, now_us) = self.start;
            let at_ms = (began_us - now_us.min(began_us)) / 1_000;
            let from_ms = at_ms + 200;
            for look in (0..4u64).filter(|_| !face.is_empty()) {
                self.seq += 1;
                let faces = Faces {
                    faces: vec![Face {
                        pitch: None,
                        looking: None,
                        id: face.to_owned(),
                        xmin: 0.2,
                        ymin: 0.2,
                        xmax: 0.4,
                        ymax: 0.5,
                        confidence: 1.0,
                        yaw: None,
                        facing: Some(true),
                        speaking: Some(Speaking {
                            state: SpeakingState::Yes,
                            score: 0.9,
                            from: None,
                        }),
                        follows: None,
                    }],
                };
                self.eyes.look(
                    now + Duration::from_millis(from_ms + look * 400),
                    Some((("b", self.seq), &faces)),
                );
            }
            self.heeding.hear(
                index,
                crate::second_provider::Heard::Began {
                    over_the_lamps_voice: false,
                },
            );
            self.heeding.hear(
                index,
                crate::second_provider::Heard::Samples(&[voice; 48_000]),
            );
            self.heeding
                .hear(index, crate::second_provider::Heard::Ended);
            self.heeding
                .heed(index, (began_us, began_us + 2_000_000), words, None)
        }
    }

    impl Drop for CarryDesk {
        fn drop(&mut self) {
            *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
        }
    }

    /// Reviewer-three's P2 on #4460: a set-off name that is also a word
    /// ("Mark, ...", "May, ...") is a word only when one person is seen. On
    /// a quiet desk (`PAI_NAME_OR_FOLLOW_UP` off), in the conversation's
    /// voice 3 s after the lamp's answer: with no look on the bus (the
    /// camera closed), "Mark, can you pass me that?" is held as said to
    /// someone by name; with one face in a fresh look, "May, what would you
    /// do?" goes on; with two faces it is held. A name that is no word
    /// ("Anna, ...") is held with one face too.
    #[test]
    fn a_name_that_is_also_a_word_is_a_word_only_when_one_person_is_seen() {
        const TO_ANOTHER: &str = "said to someone it calls by name, not to the lamp";
        let _one = crate::provider_worker::tests::one_thread();
        // A short root: a Unix socket's address holds 103 bytes.
        let root = std::path::PathBuf::from(format!("/tmp/lnw-{}", std::process::id()));
        let face = |id: &str| pai_msgs::Face {
            pitch: None,
            looking: None,
            id: id.into(),
            xmin: 0.2,
            ymin: 0.2,
            xmax: 0.4,
            ymax: 0.5,
            confidence: 0.9,
            yaw: None,
            facing: Some(true),
            speaking: None,
            follows: None,
        };
        let verdict = |looked: Option<Vec<pai_msgs::Face>>, words: &str| {
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let bus = pai_bus::Bus::new(&root).unwrap();
            let names = bus
                .subscribe_typed(
                    pai_msgs::NameHeard::TOPIC,
                    "second",
                    pai_msgs::NameHeard::TYPE,
                )
                .unwrap();
            let mut eyes = bus
                .publisher_declared(
                    pai_msgs::Faces::TOPIC,
                    &pai_msgs::Faces::declaration(),
                    "eyes",
                )
                .unwrap();
            let mut desk = CarryDesk::new_in(false);
            desk.heeding.name_or_follow_up = false;
            if let Some(faces) = looked {
                eyes.publish_json(monotonic_us(), &pai_msgs::Faces { faces })
                    .unwrap();
            }
            let in_view = crate::bus_out::faces_in_view(&bus);
            desk.heeding.bus = Some((bus, names));
            desk.answered(3);
            (in_view, desk.line(1, "", words))
        };
        let (in_view, held) = verdict(None, "Mark, can you pass me that?");
        assert_eq!(in_view, None, "no look on the bus");
        assert_eq!(
            held,
            Some(TO_ANOTHER),
            "with no look, the name stays a name"
        );
        let (in_view, held) = verdict(Some(vec![face("f1")]), "May, what would you do?");
        assert_eq!(in_view, Some(1), "one face in a fresh look");
        assert_eq!(held, None, "one person seen: the name is a word");
        let (in_view, held) = verdict(
            Some(vec![face("f1"), face("f2")]),
            "May, what would you do?",
        );
        assert_eq!(in_view, Some(2), "two faces in a fresh look");
        assert_eq!(held, Some(TO_ANOTHER), "two people: the name stays a name");
        let (_, held) = verdict(Some(vec![face("f1")]), "Anna, what would you do?");
        assert_eq!(held, Some(TO_ANOTHER), "a name that is no word");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// #2191 (lamp-52e6, 20 Oct 15:2x): in a busy room, after the lamp
    /// answered one named line, office talk between two others that came
    /// within the going-on window was answered, "a conversation with the
    /// lamp is going on". With the same-speaker rule such a line is
    /// held; a reply to the lamp's question, a face turned to it, and a
    /// quiet room are as before.
    #[test]
    fn going_on_holds_only_for_the_one_the_lamp_answered() {
        use crate::room_told::Room;
        let signs = |room, going_on, lamp_asked, turned| Signs {
            room,
            going_on,
            lamp_asked,
            turned: Some(turned),
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        // The window as the route reads it, 5 s after the lamp's words.
        let window = super::went_on_told(
            2,
            signs(Room::Busy, true, false, false),
            Some(Duration::from_secs(5)),
            None,
            None,
            (true, false),
            Duration::ZERO,
            crate::second_provider::worker::BUSY_GOING_ON_FOR,
        );
        assert!(window.going_on, "inside the busy room's 15 s");
        let said = (10_000_000, 11_000_000);
        // The named line answered, then `line` going on from it.
        let judge = |same_one: bool, line: &str, line_signs: Signs| {
            let mut heeding = Heeding::new(true, true, None, None);
            heeding.as_the_only_voice(true, false);
            if same_one {
                heeding.going_on_only_for_the_same_one();
            }
            let named = signs(line_signs.room, false, false, false);
            assert_eq!(
                heeding.judge(1, said, "Lamp, what's the weather today?", named),
                None,
                "the named line is answered"
            );
            heeding.judge(2, said, line, line_signs)
        };
        let office = "I'll send the quarterly numbers to finance after lunch.";
        let asks = "Did you see the budget numbers?";
        // Off: played, as today.
        assert_eq!(
            judge(false, office, signs(Room::Busy, true, false, false)),
            None
        );
        // On: held, a question too.
        for line in [office, asks] {
            assert_eq!(
                judge(true, line, signs(Room::Busy, true, false, false)),
                Some(crate::going_on_same_one::HELD),
                "{line}"
            );
        }
        // On: a reply to the lamp's own question goes on.
        assert_eq!(
            judge(
                true,
                "The blue one, please.",
                signs(Room::Busy, true, true, false)
            ),
            None
        );
        // On: a face turned to the lamp lets a question out, as without it.
        let turned = "And what about tomorrow?";
        assert_eq!(
            judge(true, turned, signs(Room::Busy, true, false, true)),
            None
        );
        // On: a quiet room is as without the switch.
        assert_eq!(
            judge(true, office, signs(Room::Quiet, true, false, false)),
            judge(false, office, signs(Room::Quiet, true, false, false)),
        );
        assert_eq!(
            judge(true, office, signs(Room::Quiet, true, false, false)),
            None
        );
    }

    /// `PAI_PERSON_SCOPE_ONE_FACE` acts with the scoping by sight and the
    /// rule's record of another voice, whether or not the same-voice check
    /// runs for the route (the first builder's option 1 on #3997): a printer
    /// that did not start, or a standby beside Live, and it still acts.
    #[test]
    fn the_one_face_rule_acts_without_the_same_voice_check() {
        let heeding = Mutex::new(Heeding::new(true, true, None, None));
        let hears = super::checking_the_voice_for(
            &heeding,
            Some(PathBuf::from("/models/campplus.onnx")),
            true,
            (false, false),
            |_| Err(std::io::Error::other("no model")),
        );
        assert_eq!(hears, super::Printing::None, "the printer did not start");
        assert_eq!(super::one_face_not_acted(true), None);
        assert!(super::one_face_not_acted(false).is_some());
    }

    #[test]
    fn same_voice_starts_for_the_rules_that_read_it() {
        struct Voice;
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, _request: u64, _samples: &[i16]) -> bool {
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                None
            }
        }
        let starts = |spoken_to: bool| {
            let heeding = Mutex::new(Heeding::new(true, true, None, None));
            let mut started = false;
            let hears = super::checking_the_voice_for(
                &heeding,
                Some(PathBuf::from("/models/campplus.onnx")),
                spoken_to,
                (false, false),
                |_| {
                    started = true;
                    Ok(Box::new(Voice) as Box<dyn crate::same_voice::Printer>)
                },
            );
            assert_eq!(heeding.lock().unwrap().voices.is_some(), started);
            assert!(heeding.lock().unwrap().for_services.is_none());
            assert_eq!(hears == super::Printing::ForEverything, started);
            started
        };
        assert!(starts(true));
        assert!(!starts(false));
    }

    /// `PAI_SAME_VOICE_FOR=services` (step 4 of the same voice in the
    /// product): the child starts only while the linked services are on,
    /// whatever rule reads a print, and its prints are the services' alone:
    /// no conversation rule's [`Heeding::voices`] has one, and the voice is
    /// never heard for them (`hears`).
    #[test]
    fn the_services_alone_start_the_same_voice_for_themselves() {
        struct Voice;
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, _request: u64, _samples: &[i16]) -> bool {
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                None
            }
        }
        let starts = |read: bool, services_on: bool| {
            let heeding = Mutex::new(Heeding::new(true, true, None, None));
            let mut started = false;
            let printing = super::checking_the_voice_for(
                &heeding,
                Some(PathBuf::from("/models/campplus.onnx")),
                read,
                (true, services_on),
                |_| {
                    started = true;
                    Ok(Box::new(Voice) as Box<dyn crate::same_voice::Printer>)
                },
            );
            let heeding = heeding.lock().unwrap();
            assert!(heeding.voices.is_none(), "no conversation rule's print");
            assert_eq!(heeding.for_services.is_some(), started);
            assert_eq!(printing == super::Printing::ForServices, started);
            started
        };
        assert!(starts(true, true));
        assert!(starts(false, true));
        assert!(!starts(true, false), "no services, no child");
        assert!(!starts(false, false));
        // The private room: no line is held to a voice, so no child.
        crate::person::set_private_room_for_test(Some(true));
        assert!(!starts(true, true), "the private room, no child");
        crate::person::set_private_room_for_test(None);
        // No model: nothing, as without the switch.
        let heeding = Mutex::new(Heeding::new(true, true, None, None));
        assert_eq!(
            super::checking_the_voice_for(&heeding, None, true, (true, true), |_| {
                unreachable!("no model, no child")
            }),
            super::Printing::None
        );
        // The hook on a line's sound feeds the services' prints only, and
        // marks nothing a rule reads (`began_over`).
        let heeding = Arc::new(Mutex::new(Heeding::new(true, true, None, None)));
        let hook = super::hearing_hook(&heeding, false, false, true).expect("for the services");
        hook(
            9,
            crate::second_provider::Heard::Began {
                over_the_lamps_voice: true,
            },
        );
        assert_eq!(heeding.lock().unwrap().began_over, None);
    }

    /// The reader's P3 on #5293: the services' prints are made only while a
    /// service is linked. With none, the child is asked nothing for any
    /// line, the owner's or a guest's; with one, each line is printed; a
    /// link made later prints from the next line, with no restart, and its
    /// removal stops them.
    #[test]
    fn the_services_print_a_line_only_while_a_service_is_linked() {
        use crate::second_provider::Heard;
        struct Voice(Arc<Mutex<Vec<u64>>>);
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, _samples: &[i16]) -> bool {
                self.0.lock().unwrap().push(request);
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                None
            }
        }
        let asked = Arc::new(Mutex::new(Vec::new()));
        let heeding = Arc::new(Mutex::new(Heeding::new(true, true, None, None)));
        let linked = crate::services::Linked::told(false);
        {
            let mut heeding = heeding.lock().unwrap();
            heeding.checking_the_voice_for_services(Box::new(Voice(asked.clone())));
            heeding.printing_only_while_linked(linked.clone());
        }
        let hook = super::hearing_hook(&heeding, false, false, true).expect("for the services");
        let line = |request: u64| {
            hook(
                request,
                Heard::Began {
                    over_the_lamps_voice: false,
                },
            );
            hook(request, Heard::Samples(&[1; 48_000]));
            hook(request, Heard::Ended);
        };
        line(1);
        line(2);
        assert!(asked.lock().unwrap().is_empty(), "no link, no print asked");
        linked.set(true);
        line(3);
        line(4);
        assert_eq!(*asked.lock().unwrap(), [3, 4], "linked later: printed");
        linked.set(false);
        line(5);
        assert_eq!(*asked.lock().unwrap(), [3, 4], "unlinked: no print");
        // Without the gate, as before: every line.
        let ungated = Arc::new(Mutex::new(Vec::new()));
        let mut heeding = Heeding::new(true, true, None, None);
        heeding.checking_the_voice_for_services(Box::new(Voice(ungated.clone())));
        heeding.hear_for_services(
            6,
            Heard::Began {
                over_the_lamps_voice: false,
            },
        );
        heeding.hear_for_services(6, Heard::Samples(&[1; 48_000]));
        assert_eq!(*ungated.lock().unwrap(), [6]);
    }

    /// #2191 on a lamp without `PAI_SPOKEN_TO` (lamp-52e6 and lamp-4ace):
    /// the hold read a mark only `PAI_SPOKEN_TO` sets, and never ran.
    #[test]
    fn going_on_same_one_holds_without_spoken_to() {
        use crate::room_told::Room;
        let signs = |going_on| Signs {
            room: Room::Busy,
            going_on,
            lamp_asked: false,
            turned: Some(false),
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let said = (10_000_000, 11_000_000);
        let judge = |same_one: bool| {
            let mut heeding = Heeding::new(true, true, None, None);
            heeding.as_the_only_voice(false, false);
            if same_one {
                heeding.going_on_only_for_the_same_one();
            }
            heeding.judge(1, said, "Lamp, what's the weather today?", signs(false));
            heeding.judge(
                2,
                said,
                "I'll send the quarterly numbers to finance after lunch.",
                signs(true),
            )
        };
        assert_eq!(judge(false), None, "off: played, as today");
        assert_eq!(
            judge(true),
            Some(crate::going_on_same_one::HELD),
            "on: held"
        );
    }

    /// #3882: with the switch on in a busy room, after the lamp answered,
    /// desk talk turned to someone else is held; a real follow-up, a request
    /// with no name mid-conversation, and a reply to the lamp's own question
    /// still play. Off, everything plays as today.
    #[test]
    fn turned_away_holds_desk_talk_and_plays_follow_ups() {
        use crate::room_told::Room;
        let signs = |going_on, lamp_asked| Signs {
            room: Room::Busy,
            going_on,
            lamp_asked,
            turned: Some(false),
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let said = (10_000_000, 11_000_000);
        let judge = |on: bool, line: &str, lamp_asked: bool| {
            let mut heeding = Heeding::new(true, true, None, None);
            heeding.as_the_only_voice(false, false);
            if on {
                heeding.holding_lines_turned_away();
            }
            heeding.judge(
                1,
                said,
                "Lamp, what's the weather today?",
                signs(false, false),
            );
            heeding.judge(2, said, line, signs(true, lamp_asked))
        };
        for desk_talk in [
            "Can you pass me the charger? The white one.",
            "Do you want coffee? I'm going downstairs.",
            "Guys, the meeting moved to three.",
        ] {
            assert_eq!(
                judge(false, desk_talk, false),
                None,
                "off: played, as today: {desk_talk}"
            );
            assert_eq!(
                judge(true, desk_talk, false),
                Some(crate::turned_away::HELD),
                "on: held: {desk_talk}"
            );
        }
        for to_the_lamp in [
            "And what about tomorrow?",
            "What about the weekend?",
            "Make it a bit warmer.",
            // Asks of the lamp in the words of an ask: no bare "grab the",
            // "fetch the", "pass the" or "hand over" counts.
            "Can you grab the weather for tomorrow?",
            "Fetch the forecast for the weekend.",
            "Fetch me the news.",
            "Pass the message on to my wife.",
            "Hand over the details of the order.",
            "I'm going downstairs, turn the light off.",
            "On the other hand, the forecast said rain?",
            "I want something warmer.",
        ] {
            assert_eq!(
                judge(true, to_the_lamp, false),
                None,
                "on: still played: {to_the_lamp}"
            );
        }
        assert_eq!(
            judge(true, "Yes, grab the umbrella.", true),
            None,
            "on: a reply to the lamp's own question plays"
        );
    }

    /// #2191's exception: with the switch on in a busy room, a line going on
    /// from the lamp's answer that the same-voice check finds in the
    /// conversation's voice is played; one it finds in another voice is held.
    #[test]
    fn going_on_same_one_plays_the_conversations_voice_and_holds_another() {
        use crate::room_told::Room;
        use crate::second_provider::Heard;
        /// Prints by a line's first sample: 1 is A's voice, -1 B's.
        #[derive(Default)]
        struct Voice(std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>);
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                let print = if samples[0] > 0 {
                    vec![1.0, 0.0]
                } else {
                    vec![0.0, 1.0]
                };
                self.0.push_back((request, Ok(print)));
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                self.0.pop_front()
            }
        }
        let signs = |going_on| Signs {
            room: Room::Busy,
            going_on,
            lamp_asked: false,
            turned: Some(false),
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let said = (10_000_000, 11_000_000);
        let office = "I'll send the quarterly numbers to finance after lunch.";
        // A names the lamp and is answered, then `voice` says `office`.
        let judge = |voice: i16| {
            let mut heeding = Heeding::new(true, true, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.going_on_only_for_the_same_one();
            heeding.checking_the_voice(Box::new(Voice::default()));
            for (request, voice) in [(1, 1), (2, voice)] {
                heeding.hear(
                    request,
                    Heard::Began {
                        over_the_lamps_voice: false,
                    },
                );
                heeding.hear(request, Heard::Samples(&[voice; 48_000]));
                heeding.hear(request, Heard::Ended);
            }
            assert_eq!(
                heeding.judge(1, said, "Lamp, what's the weather today?", signs(false)),
                None,
                "the named line is answered"
            );
            heeding.judge(2, said, office, signs(true))
        };
        assert_eq!(judge(1), None, "the conversation's voice goes on");
        assert!(judge(-1).is_some(), "another voice is held");
    }

    /// The Reviewer's P2 on #2650: a new caller let in by a face turned to
    /// the lamp is a call, for the conversation's voice as for the caller's
    /// face. A names the lamp; B, turned to it, asks; B goes on unturned. B's
    /// voice is the conversation's now, with the caller's voice only or
    /// without it, so B's follow-up goes on in a quiet room.
    #[test]
    fn a_caller_let_in_by_a_turned_face_takes_the_conversations_voice() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        use crate::room_told::Room;
        use crate::second_provider::Heard;
        /// Prints by a line's first sample, answered at once: 1 is A's
        /// voice, -1 B's.
        #[derive(Default)]
        struct Voice(std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>);
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                let print = if samples[0] > 0 {
                    vec![1.0, 0.0]
                } else {
                    vec![0.0, 1.0]
                };
                self.0.push_back((request, Ok(print)));
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                self.0.pop_front()
            }
        }
        let signs = |going_on, turned| Signs {
            room: Room::Quiet,
            going_on,
            lamp_asked: false,
            turned: Some(turned),
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let said = (10_000_000, 11_000_000);
        for caller_only in [false, true] {
            *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            let mut heeding = Heeding::new(true, true, None, None);
            // `PAI_SPOKEN_TO` off, as on lamp-52e6: the print is only read.
            heeding.as_the_only_voice(false, false);
            heeding.checking_the_voice(Box::new(Voice::default()));
            heeding.voices = Some(
                crate::same_voice::Voices::new(
                    Box::new(Voice::default()) as Box<dyn crate::same_voice::Printer>
                )
                .callers_only(caller_only),
            );
            for (request, voice) in [(1, 1), (2, -1), (3, -1)] {
                heeding.hear(
                    request,
                    Heard::Began {
                        over_the_lamps_voice: false,
                    },
                );
                heeding.hear(request, Heard::Samples(&[voice; 48_000]));
                heeding.hear(request, Heard::Ended);
            }
            assert_eq!(
                heeding.judge(
                    1,
                    said,
                    "Lamp, what's the weather today?",
                    signs(false, false)
                ),
                None,
                "A's named call"
            );
            assert_eq!(
                heeding.judge(2, said, "What time is it there?", signs(true, true)),
                None,
                "B's call, turned to the lamp"
            );
            assert_eq!(
                heeding.judge(3, said, "And what about tomorrow?", signs(true, false)),
                None,
                "B's follow-up goes on (caller-only {caller_only})"
            );
        }
    }

    /// #1712, the first builder at 17:26: a call the lamp never answered
    /// carries the person's next lines for 15 s, not the lamp's own 45 s: a
    /// three-word line later, in a trusted session, is held.
    #[test]
    fn a_call_unanswered_carries_the_next_lines_for_fifteen_seconds() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
        crate::room_told::room()
            .lock()
            .unwrap()
            .count_only_talk(true);
        let said = (10_000_000, 11_000_000);
        let mut heeding = Heeding::new(true, true, None, None);
        heeding.as_the_only_voice(true, false);
        assert_eq!(
            heeding.heed(207, said, "Lamp, what time is it?", None),
            None
        );
        assert_eq!(heeding.heed(208, said, "And the weather?", None), None);
        // Trusted now, past the session's first two.
        heeding.called_at = Some(Instant::now() - CALL_CARRIES_FOR - Duration::from_secs(1));
        assert!(heeding.heed(209, said, "Okay yeah sure.", None).is_some());
        heeding.called_at = Some(Instant::now() - Duration::from_secs(10));
        assert_eq!(heeding.heed(210, said, "Okay yeah sure.", None), None);
        *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
    }

    /// The first builder at 02:33 on Queue #1722: a print is someone else's
    /// only under 0.30 against the caller's (mic2 on lamp-4ace: the same
    /// voice in a quiet room down to 0.35, others up to 0.29); no print is
    /// never another voice.
    #[test]
    fn someone_else_by_voice_only_under_0_30() {
        let heeding = Heeding::new(true, true, None, None);
        let seen = |likeness| Seen {
            began_us: 0,
            ended_us: 0,
            room: crate::room_told::Room::Quiet,
            going_on: true,
            turned: None,
            busy: false,
            lamp_asked: false,
            speakers: Vec::new(),
            turned_speakers: Vec::new(),
            heard: String::new(),
            named_faced: false,
            other_voice: false,
            same_voice: false,
            likeness,
        };
        assert!(
            !heeding.someone_else(&seen(Some(0.35))),
            "the same voice, quiet"
        );
        assert!(heeding.someone_else(&seen(Some(0.25))), "another voice");
        assert!(!heeding.someone_else(&seen(None)), "no print");
    }

    /// #1712: a line that called the lamp, let out, carries the person's
    /// next line without the name as the conversation going on, though the
    /// lamp has said no word yet; two lines left alone since still end it.
    #[test]
    fn a_call_let_out_carries_the_next_line_though_the_lamp_said_nothing() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        {
            let mut room = crate::room_told::room().lock().unwrap();
            *room = crate::room_told::RoomTold::new();
            room.count_only_talk(true);
        }
        let said = (10_000_000, 11_000_000);
        let mut heeding = Heeding::new(true, true, None, None);
        heeding.as_the_only_voice(true, false);
        assert_eq!(
            heeding.heed(207, said, "Lamp, what time is this?", None),
            None
        );
        assert_eq!(
            heeding.heed(209, said, "Set a timer for five minutes.", None),
            None
        );
        {
            let mut room = crate::room_told::room().lock().unwrap();
            for request in [210, 211] {
                room.unanswered(request, pai_ipc::monotonic_us());
            }
        }
        assert!(
            heeding
                .heed(212, said, "What's the price of gold?", None)
                .is_some()
        );
        *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
    }

    /// What the engine is told for a checked sound (17 October): the lamp's
    /// own last line a question, in a conversation going on. A line that
    /// asks nothing, or the same question past the conversation, is not.
    #[test]
    fn the_lamp_just_asked_only_with_its_question_in_a_conversation() {
        use std::time::{Duration, Instant};
        let now = Instant::now();
        let asked = |lamp: &str, later: Duration| {
            let mut thread = crate::thread::Thread::new();
            thread.person("Can you get the office build checked?", true, now);
            thread.lamp(1, lamp, now);
            super::lamp_just_asked(&thread, 2, now + later)
        };
        let question = "I can hand that to Codex. Shall I start it?";
        assert!(asked(question, Duration::ZERO));
        assert!(asked(question, Duration::from_secs(20)));
        assert!(!asked(question, Duration::from_secs(120)));
        assert!(!asked(
            "I can hand that to Codex whenever you like.",
            Duration::ZERO
        ));
        // Its own answer is not what it asked before.
        let mut thread = crate::thread::Thread::new();
        thread.lamp(2, question, now);
        assert!(!super::lamp_just_asked(&thread, 2, now));
    }

    /// A request going on from the one begun just before it, the same
    /// utterance after the lamp ended it early (`continues`), keeps what the
    /// rule knew of it when the rule judged that one: "Hey Lamp, what" then
    /// "time is it?" in a busy room is answered. One going on from a request
    /// the rule never judged (replaced before its words came back) is judged
    /// fresh, never as going on from an older question (the reviewer on
    /// #1226: "budget" ten minutes after "weather").
    #[test]
    fn a_request_going_on_keeps_only_the_one_just_before_it() {
        use crate::room_told::Room;
        let busy = |continues_from: Option<u64>| Signs {
            room: Room::Busy,
            going_on: false,
            lamp_asked: false,
            turned: Some(false),
            names: Vec::new(),
            near: false,
            continues_from,
            soft_lead_us: 0,
        };
        let said = (10_000_000, 11_000_000);
        let rest = (11_400_000, 12_000_000);
        let mut heeding = Heeding::new(true, true, None, None);
        assert_eq!(heeding.judge(300, said, "Hey Lamp, what", busy(None)), None);
        assert_eq!(
            heeding.judge(301, rest, "time is it?", busy(Some(300))),
            None
        );
        // Not going on: the same words alone are office talk.
        let mut fresh = Heeding::new(true, true, None, None);
        assert_eq!(fresh.judge(300, said, "Hey Lamp, what", busy(None)), None);
        assert!(fresh.judge(301, rest, "time is it?", busy(None)).is_some());
        // The reviewer's probe: 302 goes on from 301, which was never judged
        // (replaced before its words came back), ten minutes after 300.
        let mut probe = Heeding::new(true, true, None, None);
        assert_eq!(
            probe.judge(300, said, "Hey Lamp, what's the weather", busy(None)),
            None
        );
        let later = (610_000_000, 611_000_000);
        assert!(
            probe
                .judge(
                    302,
                    later,
                    "do you think the budget is fine",
                    busy(Some(301))
                )
                .is_some()
        );
    }

    /// Fourth's probe on #1262: "Hey" held, then the request going on from
    /// it with the engine's joined words "Hey Lamp, turn the light on." is a
    /// call, so it plays; the stripped words keep their space.
    #[test]
    fn a_carried_over_call_keeps_the_space_between_its_halves() {
        use crate::room_told::Room;
        let busy = |continues_from: Option<u64>| Signs {
            room: Room::Busy,
            going_on: false,
            lamp_asked: false,
            turned: Some(false),
            names: Vec::new(),
            near: false,
            continues_from,
            soft_lead_us: 0,
        };
        let said = (10_000_000, 10_400_000);
        let rest = (10_800_000, 12_000_000);
        let mut heeding = Heeding::new(true, true, None, None);
        assert!(heeding.judge(300, said, "Hey", busy(None)).is_some());
        assert_eq!(
            heeding.judge(301, rest, "Hey Lamp, turn the light on.", busy(Some(300))),
            None
        );
    }

    /// The two remarks on lamp-4ace on 2026-10-16 that this route answered
    /// and Gemini's session left alone (#1014): a busy room, no name, nobody
    /// facing. Held, 0 of 2; a named question in the same room, and a
    /// follow-up in a conversation with the lamp, are still answered.
    #[test]
    fn the_rule_holds_office_talk_and_lets_a_call_or_a_follow_up_through() {
        use crate::room_told::Room;
        let busy = |names: Vec<(u64, f32)>, going_on: bool| Signs {
            room: Room::Busy,
            going_on,
            lamp_asked: false,
            turned: Some(false),
            names,
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let said = (10_000_000, 11_500_000);
        let mut heeding = Heeding::new(true, true, None, None);
        for (request, remark) in [(202, "Did you see what he wants us to look"), (203, "Me.")] {
            assert!(
                heeding
                    .judge(request, said, remark, busy(Vec::new(), false))
                    .is_some(),
                "{remark}"
            );
        }
        // Named in the text, or heard plainly in the sound.
        assert_eq!(
            heeding.judge(
                204,
                said,
                "Hey Lamp, what time is it?",
                busy(Vec::new(), false)
            ),
            None
        );
        assert_eq!(
            heeding.judge(
                205,
                said,
                "What time is it?",
                busy(vec![(9_800_000, 1.0)], false)
            ),
            None
        );
        // A hearing from before the line's window is not its call.
        let later = (30_000_000, 31_500_000);
        assert!(
            heeding
                .judge(
                    206,
                    later,
                    "What time is it?",
                    busy(vec![(25_000_000, 1.0)], false)
                )
                .is_some()
        );
        assert_eq!(
            heeding.judge(
                207,
                said,
                "And what about tomorrow?",
                busy(Vec::new(), true)
            ),
            None
        );
        // Someone turned to the lamp, or a room not known to be busy.
        let mut turned = busy(Vec::new(), false);
        turned.turned = Some(true);
        assert_eq!(heeding.judge(208, said, "Me.", turned), None);
        let mut quiet = busy(Vec::new(), false);
        quiet.room = Room::Quiet;
        assert_eq!(heeding.judge(209, said, "Me.", quiet), None);
        // busy-near: a name heard at 0.95 or more counts only with the room
        // microphone 18 dB over its quiet during the line.
        let (soon, sooner) = ((50_000_000, 51_500_000), (70_000_000, 71_500_000));
        assert!(
            heeding
                .judge(
                    210,
                    soon,
                    "What time is it?",
                    busy(vec![(50_200_000, 0.96)], false)
                )
                .is_some()
        );
        let mut near = busy(vec![(70_200_000, 0.96)], false);
        near.near = true;
        assert_eq!(heeding.judge(211, sooner, "What time is it?", near), None);
    }

    use super::*;

    /// lamp-c0a4 on #2449 (17:31): the held gap's window is measured from
    /// when the lamp's answer ends playing, not from its turn completing,
    /// which comes about as its first sound goes out.
    #[test]
    fn an_answer_ends_when_its_sound_has_all_been_played() {
        let audio = |request, samples: usize| ProviderOutput::Audio {
            spoken: true,
            request,
            sequence: 0,
            provider_event_at_us: 0,
            source_frames: samples,
            source_offset: 0,
            samples: vec![0; samples],
        };
        let start = Instant::now();
        let mut sound = AnswerSound::default();
        sound.heard(&audio(4, 24_000), start);
        sound.heard(&audio(4, 60_000), start + Duration::from_millis(300));
        // 84,000 samples at 24 kHz: 3.5 s after its first sound.
        assert_eq!(sound.ends(4), start + Duration::from_millis(3_500));
        // Another request's answer starts its own count; one with no sound
        // ends now.
        sound.heard(&audio(5, 2_400), start);
        assert_eq!(sound.ends(5), start + Duration::from_millis(100));
        assert!(sound.ends(6) >= start);
    }
    use crate::second_provider::{Listener, Services, net};

    use futures_util::{
        future::BoxFuture,
        stream::{self, BoxStream},
    };
    use pai_turn_owner::{AdmissionState, AdmittedInput, CaptureState, Controller, Permission};
    use std::sync::Arc;

    /// Services that never answer: only authority is under test.
    struct Silent;
    impl Services for Silent {
        fn listen(&self) -> BoxFuture<'static, net::Result<Box<dyn Listener>>> {
            Box::pin(std::future::pending())
        }
        fn agent_chat(
            &self,
            _: super::super::AgentLine,
        ) -> BoxStream<'static, net::Result<net::ChatEvent>> {
            Box::pin(stream::pending())
        }
        fn speak(&self, _: String) -> BoxStream<'static, net::Result<Vec<i16>>> {
            Box::pin(stream::pending())
        }
    }

    /// #960, lamp-4ace 08:47:27: the worker was held up (#784's SD/MMC
    /// stalls) while finishing a turn, and the authority queued meanwhile
    /// had lapsed when it was read. That ended the route and the voice.
    /// Lapsed snapshots are skipped and the next fresh one is taken.
    #[tokio::test]
    async fn authority_that_lapsed_in_the_queue_during_a_stall_is_skipped() {
        let boot = BootId::new([7; 16]).unwrap();
        let start_us = 10_000;
        let at = |us| MonoTime::from_micros(us);
        let mut owner = Controller::new(boot, at(start_us));
        owner
            .set_microphone_permission(at(start_us), Permission::Allowed)
            .unwrap();
        let renew = |owner: &mut Controller, now_us: u64| {
            let until = at(now_us + 100_000);
            owner
                .set_capture(at(now_us), CaptureState::RetainingUntil(until))
                .unwrap();
            owner
                .set_admission(at(now_us), AdmissionState::OpenUntil(until))
                .unwrap();
            owner.snapshot(at(now_us)).unwrap()
        };
        let mut engine = Engine::new(Arc::new(Silent));
        let mut gate = Gate::new(boot, start_us);
        let first = renew(&mut owner, start_us);
        gate.install(start_us, first, &mut engine).unwrap();
        owner.admit(at(start_us), AdmittedInput::NewTurn).unwrap();
        // Sent every few ms while the worker was held up for 300 ms.
        let queued: Vec<_> = (1..=60)
            .map(|step| renew(&mut owner, start_us + step * 5_000))
            .collect();
        let read_us = start_us + 300_000;
        for snapshot in queued {
            gate.install(read_us, snapshot, &mut engine).unwrap();
        }
        assert_eq!(gate.last_control_us, read_us);
        assert_eq!(gate.skipped_expired, 0);
        gate.fresh(read_us).unwrap();
    }

    /// What the coordinator queued for the second worker, in turn.
    #[derive(Clone, Copy)]
    enum Queued {
        Renewal,
        Capacity,
        Stop,
    }

    /// The second worker's control queue at its first look (#4332): it sent
    /// Ready, then did not read for `stall_us` while the coordinator's
    /// startup pulse (`coordinator::pulse`) queued a message every 20 ms from
    /// Ready on. The worker then drains as `serve` does, on the host clock:
    /// the result, the authority it holds after, and the renewals sent.
    fn first_drain_after(
        stall_us: u64,
        queued: &[Queued],
    ) -> (io::Result<Drain>, Option<Snapshot>, Vec<Snapshot>) {
        let directory = crate::process::SessionDirectory::create().unwrap();
        let boot = BootId::new([7; 16]).unwrap();
        let worker_boot = BootId::new([8; 16]).unwrap();
        let mut parent =
            WorkerChannels::bind(&directory.path, "second", boot, worker_boot, false).unwrap();
        let mut worker =
            WorkerChannels::bind(&directory.path, "second", boot, worker_boot, true).unwrap();
        parent.connect(&directory.path, "second", false).unwrap();
        worker.connect(&directory.path, "second", true).unwrap();
        let ready_us = monotonic_us() - stall_us;
        worker
            .control
            .send_with(WorkerEvent::Ready, || ready_us)
            .unwrap();
        let at = MonoTime::from_micros;
        let mut owner = Controller::new(boot, at(ready_us));
        owner
            .set_microphone_permission(at(ready_us), Permission::Allowed)
            .unwrap();
        let mut sent = Vec::new();
        for (k, queued) in queued.iter().enumerate() {
            let stamp = ready_us + k as u64 * 20_000;
            let message = match queued {
                Queued::Renewal => {
                    owner
                        .set_capture(
                            at(stamp),
                            CaptureState::RetainingUntil(at(stamp + 1_000_000)),
                        )
                        .unwrap();
                    let snapshot = owner.snapshot(at(stamp)).unwrap();
                    sent.push(snapshot);
                    Control::Authority { snapshot }
                }
                Queued::Capacity => Control::ProviderOutputCapacity { through: 1 },
                Queued::Stop => Control::Stop,
            };
            parent.control.send_with(message, || stamp).unwrap();
        }
        let mut engine = Engine::new(Arc::new(Silent));
        let mut gate = Gate::new(boot, ready_us);
        let drained = gate.drain(&mut worker.control, &mut engine);
        (drained, gate.guard.state(), sent)
    }

    /// The error a drain ended on.
    fn ended(drained: io::Result<Drain>) -> String {
        match drained {
            Ok(_) => panic!("the drain went on"),
            Err(error) => error.to_string(),
        }
    }

    /// #4332: a worker that stalls 150 ms after Ready finds eight startup
    /// renewals queued, 150 to 10 ms old. The first is taken on the first
    /// message's grace and the second late, as from a held-up sender; the
    /// third, 110 ms old, ended the worker as stale, and with the second
    /// route the only voice, the voice. Stale renewals with the next one
    /// behind are passed over, as the audio workers' are, and the newest is
    /// held.
    #[tokio::test]
    async fn a_startup_backlog_of_stale_renewals_is_passed_over_to_the_newest() {
        let (drained, held, sent) = first_drain_after(150_000, &[Queued::Renewal; 8]);
        if let Err(error) = &drained {
            panic!("{error}");
        }
        assert!(matches!(drained, Ok(Drain::Empty)));
        assert_eq!(held, sent.last().copied());
    }

    /// What is not a renewal carries state a skip would lose: stale, it still
    /// ends the worker, a renewal behind it or not, and so does a stale
    /// renewal with anything but the next renewal behind it.
    #[tokio::test]
    async fn a_stale_message_that_is_not_a_renewal_still_ends_the_worker() {
        use Queued::{Capacity, Renewal, Stop};
        for queued in [
            [Renewal, Renewal, Capacity, Renewal],
            [Renewal, Renewal, Renewal, Capacity],
            [Renewal, Renewal, Renewal, Stop],
        ] {
            let error = ended(first_drain_after(150_000, &queued).0);
            assert!(error.contains("second.c.w: stale"), "{error}");
        }
    }

    /// A coordinator that really stopped still ends the worker: its last
    /// renewal stale with none behind it, or, the queue empty, nothing
    /// renewed within the lease.
    #[tokio::test]
    async fn a_coordinator_that_stopped_still_ends_the_worker() {
        // Four renewals, then nothing: the newest is 240 ms old.
        let error = ended(first_drain_after(300_000, &[Queued::Renewal; 4]).0);
        assert!(error.contains("second.c.w: stale"), "{error}");
        // Nothing sent since Ready, a lease ago.
        let error = ended(first_drain_after(CONTROL_LEASE_US + 10_000, &[]).0);
        assert!(error.contains("heartbeat expired"), "{error}");
    }

    /// A second worker holding an admitted turn's authority, its lease and
    /// listening 100 ms as during playback, installed `stall_us` ago, with
    /// `PAI_PRIVACY_RIDES_STALL` `on`, and nothing sent since: the
    /// controller stalled. Its channels, controller, engine and the turn.
    fn stalled_controller(
        stall_us: u64,
        on: bool,
    ) -> (
        Gate,
        Controller,
        Engine,
        WorkerChannels,
        WorkerChannels,
        crate::process::SessionDirectory,
        u64,
    ) {
        let directory = crate::process::SessionDirectory::create().unwrap();
        let boot = BootId::new([7; 16]).unwrap();
        let worker_boot = BootId::new([8; 16]).unwrap();
        let mut parent =
            WorkerChannels::bind(&directory.path, "second", boot, worker_boot, false).unwrap();
        let mut worker =
            WorkerChannels::bind(&directory.path, "second", boot, worker_boot, true).unwrap();
        parent.connect(&directory.path, "second", false).unwrap();
        worker.connect(&directory.path, "second", true).unwrap();
        let installed_us = monotonic_us() - stall_us;
        let at = MonoTime::from_micros;
        let mut owner = Controller::new(boot, at(installed_us));
        owner
            .set_microphone_permission(at(installed_us), Permission::Allowed)
            .unwrap();
        let until = at(installed_us + 100_000);
        owner
            .set_capture(at(installed_us), CaptureState::RetainingUntil(until))
            .unwrap();
        owner
            .set_admission(at(installed_us), AdmissionState::OpenUntil(until))
            .unwrap();
        let turn = owner
            .admit(at(installed_us), AdmittedInput::NewTurn)
            .unwrap()
            .turn();
        let mut engine = Engine::new(Arc::new(Silent));
        let mut gate = Gate::new(boot, installed_us);
        gate.rides_stall = on;
        let state = owner.snapshot(at(installed_us)).unwrap();
        gate.install(installed_us, state, &mut engine).unwrap();
        assert!(gate.fresh(installed_us + 1_000).is_ok());
        (gate, owner, engine, parent, worker, directory, turn)
    }

    /// #8204 (Twelve's HOLD on #8210): the second worker held up 2 s on the
    /// clock, its control socket full after 0.8 s of the coordinator's
    /// 20 ms renewals (the rest skipped by the coordinator). Read then,
    /// every snapshot queued has lapsed. The heartbeat was judged from the
    /// last fresh install, 2 s back, past `STALLED_CONTROL_US`, and ended
    /// the route and the voice. Judged from the newest snapshot read, the
    /// route holds closed instead; the lapsed snapshots grant nothing, and
    /// the next fresh renewal lets the conversation go on.
    #[tokio::test]
    async fn a_worker_held_up_2_s_behind_a_full_socket_goes_on_and_takes_no_lapsed_authority() {
        let (mut gate, mut owner, mut engine, mut parent, mut worker, _directory, turn) =
            stalled_controller(2_000_000, true);
        let held = gate.guard.state().unwrap();
        let installed_us = held.issued_at().as_micros();
        // Its last look was then: the channel knows it was held up since.
        assert!(
            worker
                .control
                .receive_with::<Control>(|| installed_us)
                .unwrap()
                .is_none()
        );
        let at = MonoTime::from_micros;
        // The coordinator renews every 20 ms through the whole stall, as
        // its loop does: the turn stays the owner's. Its sends fill the
        // socket after 0.8 s, and the rest are skipped (`send_authority`).
        let mut renew = |owner: &mut Controller, stamp: u64, sent: bool| {
            let until = at(stamp + 100_000);
            owner
                .set_capture(at(stamp), CaptureState::RetainingUntil(until))
                .unwrap();
            owner
                .set_admission(at(stamp), AdmissionState::OpenUntil(until))
                .unwrap();
            let snapshot = owner.snapshot(at(stamp)).unwrap();
            if sent {
                parent
                    .control
                    .send_with(Control::Authority { snapshot }, || stamp)
                    .unwrap();
            }
        };
        // Up to now, 2 s or more after the install, on the clock the drain
        // reads.
        let read_us = monotonic_us();
        assert!(read_us >= installed_us + 2_000_000);
        let mut stamp = installed_us + 20_000;
        while stamp < read_us {
            renew(&mut owner, stamp, stamp <= installed_us + 800_000);
            stamp += 20_000;
        }
        // Read 2 s on: no exit, and nothing lapsed is taken.
        loop {
            match gate.drain(&mut worker.control, &mut engine) {
                Ok(Drain::Empty) => break,
                Ok(Drain::Deferred) => {}
                Ok(Drain::Stopped) => panic!("no Stop was sent"),
                Err(error) => panic!("a 2 s stall ended the route: {error}"),
            }
        }
        assert_eq!(
            gate.guard.state().map(|state| state.revision()),
            Some(held.revision()),
            "a lapsed snapshot grants nothing"
        );
        assert!(
            gate.holds(monotonic_us(), &mut engine),
            "held closed on the lapsed authority: nothing taken or sent"
        );
        // The next tick's renewal, sent: the conversation goes on.
        renew(&mut owner, monotonic_us(), true);
        assert!(matches!(
            gate.drain(&mut worker.control, &mut engine),
            Ok(Drain::Empty)
        ));
        assert!(!gate.holds(monotonic_us(), &mut engine));
        gate.fresh(monotonic_us()).unwrap();
        assert_eq!(
            gate.guard
                .state()
                .and_then(|state| state.owner())
                .map(|owner| owner.turn()),
            Some(turn)
        );
    }

    /// A line's start for `request`, under `generation`.
    fn line_start(request: u64, generation: u64) -> ProviderInput {
        ProviderInput::Start {
            request,
            session: 1,
            privacy_generation: generation,
            continues: false,
            continues_cut_off: false,
            over_the_lamp: false,
            after_stop: false,
            follows_on: false,
            over_the_lamps_voice: false,
            heard_of_cut: None,
            soft_lead_us: 0,
        }
    }

    /// #5611, lamp-06c1 on 6 Nov: the voice's processes stalled together
    /// during an SD log flush and the second route ended, exit 1. Both of
    /// its exits: a 120 ms stall lapses the turn's 100 ms lease (`fresh`),
    /// a 300 ms one is past the 250 ms heartbeat too (`drain`). Off, both
    /// end the route as before. With `PAI_PRIVACY_RIDES_STALL=on` it holds
    /// closed: no input taken, nothing sent, listening stopped; the
    /// controller's next renewal lets it go on, listening again at once.
    #[tokio::test]
    async fn a_300_ms_controller_silence_holds_the_route_closed_and_goes_on() {
        for stall_us in [120_000, 300_000] {
            // Off: as before the switch.
            let (mut gate, _owner, mut engine, _parent, mut worker, _directory, _turn) =
                stalled_controller(stall_us, false);
            let ended = match gate.drain(&mut worker.control, &mut engine) {
                Err(error) => error.to_string(),
                Ok(_) => gate
                    .fresh(monotonic_us())
                    .map_or_else(|error| error.to_string(), |()| "went on".into()),
            };
            let expected = if stall_us >= CONTROL_LEASE_US {
                "second route controller heartbeat expired"
            } else {
                "second route privacy or input lease expired"
            };
            assert_eq!(ended, expected, "off, {stall_us} us");
            assert!(!gate.holds(monotonic_us(), &mut engine));

            // On: held closed.
            let (mut gate, mut owner, mut engine, mut parent, mut worker, _directory, turn) =
                stalled_controller(stall_us, true);
            assert!(matches!(
                gate.drain(&mut worker.control, &mut engine),
                Ok(Drain::Empty)
            ));
            assert!(gate.holds(monotonic_us(), &mut engine), "{stall_us} us");
            assert!(gate.held_since.is_some());
            let generation = gate.guard.state().unwrap().microphone_generation();
            assert!(
                gate.admits(monotonic_us(), &line_start(turn, generation))
                    .is_err(),
                "input taken while held"
            );
            assert!(
                gate.may_send(
                    monotonic_us(),
                    &ProviderOutput::GenerationComplete { request: turn }
                )
                .is_err(),
                "output sent while held"
            );
            // The renewal, and listening again within 300 ms of it.
            let renewed_us = monotonic_us();
            let at = MonoTime::from_micros(renewed_us);
            let until = MonoTime::from_micros(renewed_us + 100_000);
            owner
                .set_capture(at, CaptureState::RetainingUntil(until))
                .unwrap();
            owner
                .set_admission(at, AdmissionState::OpenUntil(until))
                .unwrap();
            // The stalled turn is over; the next line is a turn of its own.
            let next = owner.admit(at, AdmittedInput::NewTurn).unwrap().turn();
            let snapshot = owner.snapshot(at).unwrap();
            parent
                .control
                .send(Control::Authority { snapshot })
                .unwrap();
            let renewed = Instant::now();
            assert!(matches!(
                gate.drain(&mut worker.control, &mut engine),
                Ok(Drain::Empty)
            ));
            assert!(!gate.holds(monotonic_us(), &mut engine));
            gate.fresh(monotonic_us()).unwrap();
            assert!(
                gate.guard
                    .state()
                    .unwrap()
                    .listening_ready(MonoTime::from_micros(monotonic_us()))
            );
            assert!(
                gate.admits(monotonic_us(), &line_start(next, generation))
                    .unwrap()
            );
            let ready_ms = renewed.elapsed().as_millis();
            assert!(
                ready_ms < 300,
                "listening again {ready_ms} ms after the renewal"
            );
            assert!(gate.held_since.is_none());
        }
    }

    /// The bound holds with the switch on (#5611): a controller silent past
    /// 1.5 s still ends the route at the heartbeat, as it would off.
    #[tokio::test]
    async fn silence_past_1_5_s_still_ends_the_route() {
        for on in [false, true] {
            let (mut gate, _owner, mut engine, _parent, mut worker, _directory, _turn) =
                stalled_controller(STALLED_CONTROL_US + 100_000, on);
            let error = ended(gate.drain(&mut worker.control, &mut engine));
            assert!(error.contains("heartbeat expired"), "on {on}: {error}");
            assert!(!gate.holds(monotonic_us(), &mut engine), "on {on}");
        }
    }

    /// #7224, lamp-c0a4 16 Nov 12:59:12: "second worker exited abnormally"
    /// after a stall under memory pressure. A 600 ms silence of the
    /// controller during an active second-route turn, with a line queued for
    /// it before the stall and its output pending: with the switch on the
    /// route is held (the queued line dropped unread), and the coordinator's
    /// gap snapshot (the turn revoked by its lapse, capture held) lets it go
    /// on. The loop's own order: drain, holds, fresh, input, output.
    #[tokio::test]
    async fn a_600_ms_controller_stall_in_a_second_route_turn_is_held_and_goes_on() {
        let (mut gate, mut owner, mut engine, mut parent, mut worker, _directory, turn) =
            stalled_controller(600_000, true);
        let generation = gate.guard.state().unwrap().microphone_generation();
        parent.data.send(line_start(turn, generation)).unwrap();
        // A tick in the silence: held, the queued line dropped unread.
        assert!(matches!(
            gate.drain(&mut worker.control, &mut engine),
            Ok(Drain::Empty)
        ));
        assert!(gate.holds(monotonic_us(), &mut engine));
        for _ in 0..INPUT_SLICE {
            if worker.data.receive::<ProviderInput>().unwrap().is_none() {
                break;
            }
        }
        // The coordinator wakes: its gap snapshot, capture held.
        let at = MonoTime::from_micros(monotonic_us());
        owner.set_capture(at, CaptureState::Unavailable).unwrap();
        let snapshot = owner.snapshot(at).unwrap();
        assert!(snapshot.owner().is_none());
        parent
            .control
            .send(Control::Authority { snapshot })
            .unwrap();
        assert!(matches!(
            gate.drain(&mut worker.control, &mut engine),
            Ok(Drain::Empty)
        ));
        assert!(!gate.holds(monotonic_us(), &mut engine));
        gate.fresh(monotonic_us()).unwrap();
        assert!(worker.data.receive::<ProviderInput>().unwrap().is_none());
        // The stalled turn's output is retired, dropped unsent.
        assert!(turn <= gate.retired_through);
    }

    /// The same 600 ms stall of the whole board (#7224): the second worker
    /// stalled with the controller, so when it wakes the coordinator's gap
    /// snapshot is already queued and the line sent just before the stall
    /// is still unread. The route must drop the line, not end.
    #[tokio::test]
    async fn a_600_ms_board_stall_in_a_second_route_turn_drops_the_retired_line_unread() {
        let (mut gate, mut owner, mut engine, mut parent, mut worker, _directory, turn) =
            stalled_controller(600_000, true);
        let generation = gate.guard.state().unwrap().microphone_generation();
        parent.data.send(line_start(turn, generation)).unwrap();
        let at = MonoTime::from_micros(monotonic_us());
        owner.set_capture(at, CaptureState::Unavailable).unwrap();
        let snapshot = owner.snapshot(at).unwrap();
        parent
            .control
            .send(Control::Authority { snapshot })
            .unwrap();
        // The worker's first tick after waking, as `run` does it.
        assert!(matches!(
            gate.drain(&mut worker.control, &mut engine),
            Ok(Drain::Empty)
        ));
        assert!(!gate.holds(monotonic_us(), &mut engine));
        gate.fresh(monotonic_us()).unwrap();
        let retained = worker.data.receive::<ProviderInput>().unwrap().unwrap();
        assert!(matches!(
            gate.drain(&mut worker.control, &mut engine),
            Ok(Drain::Empty)
        ));
        assert!(!gate.holds(monotonic_us(), &mut engine));
        let admitted = gate.admits(monotonic_us(), &retained);
        assert!(
            matches!(admitted, Ok(false)),
            "the queued line ended the route: {admitted:?}"
        );
    }

    /// The same whole-board stall with `PAI_PRIVACY_RIDES_STALL` off
    /// (#7224): the retired turn's queued line is dropped unread and the
    /// route goes on (it ended the worker before), while a live request's
    /// input without listening still ends it as before.
    #[tokio::test]
    async fn off_a_retired_turns_queued_line_is_dropped_unread_and_a_live_one_still_errs() {
        let (mut gate, mut owner, mut engine, mut parent, mut worker, _directory, turn) =
            stalled_controller(600_000, false);
        let generation = gate.guard.state().unwrap().microphone_generation();
        parent.data.send(line_start(turn, generation)).unwrap();
        let at = MonoTime::from_micros(monotonic_us());
        owner.set_capture(at, CaptureState::Unavailable).unwrap();
        let snapshot = owner.snapshot(at).unwrap();
        parent
            .control
            .send(Control::Authority { snapshot })
            .unwrap();
        assert!(matches!(
            gate.drain(&mut worker.control, &mut engine),
            Ok(Drain::Empty)
        ));
        assert!(!gate.holds(monotonic_us(), &mut engine));
        gate.fresh(monotonic_us()).unwrap();
        assert!(turn <= gate.retired_through);
        let retained = worker.data.receive::<ProviderInput>().unwrap().unwrap();
        let now_us = monotonic_us();
        assert!(
            !gate
                .guard
                .state()
                .unwrap()
                .listening_ready(MonoTime::from_micros(now_us))
        );
        assert!(matches!(gate.admits(now_us, &retained), Ok(false)));
        // Again for the same request: still dropped, journalled once.
        assert!(matches!(gate.admits(now_us, &retained), Ok(false)));
        assert_eq!(gate.retired_logged.get(), turn);
        // Request 0 is never a turn.
        assert!(gate.admits(now_us, &line_start(0, generation)).is_err());
        // A live (not retired) request without listening errs as before.
        let live = gate.retired_through + 1;
        assert_eq!(
            gate.admits(now_us, &line_start(live, generation))
                .unwrap_err()
                .to_string(),
            "second route input lost privacy or retention authority"
        );
    }

    /// #2305's review: a camera close and a mute, as the worker installs
    /// them, tell the engine's privacy hook (the caller's face ids go,
    /// `Heeding::privacy_changed`); a renewed authority with neither does not.
    #[tokio::test]
    async fn a_camera_close_and_a_mute_are_told_as_a_privacy_change() {
        let boot = BootId::new([7; 16]).unwrap();
        let at = |us| MonoTime::from_micros(us);
        let mut owner = Controller::new(boot, at(10_000));
        owner
            .set_microphone_permission(at(10_000), Permission::Allowed)
            .unwrap();
        owner
            .set_camera_permission(at(10_000), Permission::Allowed)
            .unwrap();
        let told = Arc::new(std::sync::atomic::AtomicU32::new(0));
        let counted = told.clone();
        let mut engine = Engine::new(Arc::new(Silent)).forgetting_on_privacy(Box::new(move || {
            counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }));
        let mut gate = Gate::new(boot, 10_000);
        let told_now = || told.load(std::sync::atomic::Ordering::Relaxed);
        for now_us in [10_000, 20_000] {
            gate.install(now_us, owner.snapshot(at(now_us)).unwrap(), &mut engine)
                .unwrap();
        }
        assert_eq!(told_now(), 0, "renewed, nothing changed");
        owner
            .set_camera_permission(at(30_000), Permission::Denied)
            .unwrap();
        gate.install(30_000, owner.snapshot(at(30_000)).unwrap(), &mut engine)
            .unwrap();
        assert_eq!(told_now(), 1, "the camera closed");
        owner
            .set_microphone_permission(at(40_000), Permission::Denied)
            .unwrap();
        gate.install(40_000, owner.snapshot(at(40_000)).unwrap(), &mut engine)
            .unwrap();
        assert_eq!(told_now(), 2, "a mute");
    }

    #[tokio::test]
    async fn requested_audio_pending_without_ipc_credit_rechecks_camera_scope_and_expiry() {
        const NOW: u64 = 10_000_000;
        let at = MonoTime::from_micros(NOW);
        for change in ["none", "denied", "reopened", "before_deadline", "expired"] {
            let directory = crate::process::SessionDirectory::create().unwrap();
            let boot = BootId::new([7; 16]).unwrap();
            let worker_boot = BootId::new([8; 16]).unwrap();
            let mut parent =
                WorkerChannels::bind(&directory.path, "second", boot, worker_boot, false).unwrap();
            let mut worker =
                WorkerChannels::bind(&directory.path, "second", boot, worker_boot, true).unwrap();
            parent.connect(&directory.path, "second", false).unwrap();
            worker.connect(&directory.path, "second", true).unwrap();
            let mut owner = Controller::new(boot, at);
            owner
                .set_microphone_permission(at, Permission::Allowed)
                .unwrap();
            owner
                .set_camera_permission(at, Permission::Allowed)
                .unwrap();
            let until = MonoTime::from_micros(NOW + 100_000);
            owner
                .set_capture(at, CaptureState::RetainingUntil(until))
                .unwrap();
            owner
                .set_admission(at, AdmissionState::OpenUntil(until))
                .unwrap();
            let request = owner.admit(at, AdmittedInput::NewTurn).unwrap().turn();
            let before = owner.snapshot(at).unwrap();
            let cache = Arc::new(crate::memory_scope::FaceCache::default());
            let mut engine = Engine::new(Arc::new(Silent)).with_memory_scope(boot, cache.clone());
            let mut gate = Gate::new(boot, NOW);
            gate.install(NOW, before, &mut engine).unwrap();
            let face = directory.path.join("face");
            crate::eyes_known::text(&face, "credit-fixture");
            assert!(cache.replace(
                cache.begin_refresh(),
                crate::known_faces::FaceObservation::read(&face)
            ));
            engine.submit(ProviderInput::Start {
                request,
                session: 1,
                privacy_generation: before.microphone_generation(),
                continues: false,
                continues_cut_off: false,
                over_the_lamp: false,
                after_stop: false,
                follows_on: false,
                over_the_lamps_voice: false,
                heard_of_cut: None,
                soft_lead_us: 0,
            });
            engine.submit(ProviderInput::End {
                request,
                privacy_generation: before.microphone_generation(),
                sound: false,
                cut_in: false,
            });
            engine.urgent.clear();
            let lease = engine
                .turn
                .as_ref()
                .unwrap()
                .memory_scope
                .as_ref()
                .unwrap()
                .lease();
            assert!(lease.scope().unwrap().person().is_some());
            // These are already-generated events; taking them does not retire
            // the turn. Both initial credits are spent on the real IPC channel.
            for event in [
                ProviderOutput::GenerationComplete { request },
                ProviderOutput::TurnComplete {
                    request,
                    idle: true,
                },
            ] {
                engine.shared.out.try_send(event).unwrap();
                let pending = engine.try_output().unwrap();
                assert!(
                    gate.send_or_discard(&engine, NOW, &pending, |event| worker
                        .data
                        .send_with(event, || NOW))
                        .unwrap()
                );
                assert!(
                    parent
                        .data
                        .receive_with::<ProviderOutput>(|| NOW)
                        .unwrap()
                        .is_some()
                );
            }
            let offer = pai_msgs::RequestedAudioOffer {
                skills_boot: "skills-test".into(),
                definition_generation: 1,
                offer_id: 1,
                context: pai_msgs::RequestedAudioContext {
                    worker_boot: crate::process::boot_text(boot),
                    provider_session: 1,
                    request,
                    privacy_generation: before.microphone_generation(),
                    call_id: "credit-call".into(),
                    issued_us: NOW,
                },
                skill: "relaxing-music".into(),
                asset: "/local/relaxing.wav".into(),
                sha256: "a".repeat(64),
                frames: 24_000,
                issued_us: NOW,
                start_before_us: NOW + pai_msgs::REQUESTED_AUDIO_START_US,
                finish_before_us: NOW + pai_msgs::REQUESTED_AUDIO_START_US + 1_000_000,
            };
            engine
                .shared
                .out
                .try_send(ProviderOutput::RequestedAudio {
                    request,
                    session: 1,
                    offer,
                })
                .unwrap();
            // This is the event held outside Engine when the worker has no
            // credit. The later retry must not trust that earlier dequeue.
            let pending = engine.try_output().unwrap();
            assert!(
                !gate
                    .send_or_discard(&engine, NOW, &pending, |event| worker
                        .data
                        .send_with(event, || NOW))
                    .unwrap()
            );
            assert!(
                parent
                    .data
                    .receive_with::<ProviderOutput>(|| NOW)
                    .unwrap()
                    .is_none()
            );
            if matches!(change, "denied" | "reopened") {
                owner.set_camera_permission(at, Permission::Denied).unwrap();
                if change == "reopened" {
                    owner
                        .set_camera_permission(at, Permission::Allowed)
                        .unwrap();
                }
                gate.install(NOW, owner.snapshot(at).unwrap(), &mut engine)
                    .unwrap();
            }
            let retry_us = match change {
                "before_deadline" => NOW + pai_msgs::REQUESTED_AUDIO_START_US - 1,
                "expired" => NOW + pai_msgs::REQUESTED_AUDIO_START_US,
                _ => NOW,
            };
            if retry_us != NOW {
                // Renew the same owner and leases through the credit wait.
                // Only the offer's immutable start deadline may expire.
                for renewed_us in ((NOW + 50_000)..retry_us)
                    .step_by(50_000)
                    .chain(std::iter::once(retry_us))
                {
                    let renewed_at = MonoTime::from_micros(renewed_us);
                    let until = MonoTime::from_micros(renewed_us + 100_000);
                    owner
                        .set_capture(renewed_at, CaptureState::RetainingUntil(until))
                        .unwrap();
                    owner
                        .set_admission(renewed_at, AdmissionState::OpenUntil(until))
                        .unwrap();
                    gate.install(renewed_us, owner.snapshot(renewed_at).unwrap(), &mut engine)
                        .unwrap();
                }
            }
            gate.fresh(retry_us).unwrap();
            gate.may_send(retry_us, &pending).unwrap();
            let after = gate.guard.state().unwrap();
            assert_eq!(before.owner(), after.owner());
            assert_eq!(
                before.microphone_generation(),
                after.microphone_generation()
            );
            assert!(request > gate.retired_through);
            assert_eq!(lease.is_current(), !matches!(change, "denied" | "reopened"));
            let delivered = matches!(change, "none" | "before_deadline");
            gate.flow.grant(3).unwrap();
            assert!(
                gate.send_or_discard(&engine, retry_us, &pending, |event| worker
                    .data
                    .send_with(event, || retry_us))
                    .unwrap()
            );
            assert_eq!(
                matches!(
                    parent
                        .data
                        .receive_with::<ProviderOutput>(|| retry_us)
                        .unwrap(),
                    Some(ProviderOutput::RequestedAudio { .. })
                ),
                delivered,
                "{change}"
            );
            assert_eq!(
                gate.flow.can_send(),
                !delivered,
                "a discard spends no credit"
            );
            gate.flow.grant(4).unwrap();
            assert!(
                gate.send_or_discard(
                    &engine,
                    retry_us,
                    &ProviderOutput::GenerationComplete { request },
                    |event| worker.data.send_with(event, || retry_us)
                )
                .unwrap()
            );
            assert!(
                matches!(parent.data.receive_with::<ProviderOutput>(|| retry_us).unwrap(),
                Some(ProviderOutput::GenerationComplete { request: got }) if got == request)
            );
        }
    }

    #[tokio::test]
    async fn a_new_owner_retires_the_old_turn_and_its_late_input() {
        let now_us = 10_000;
        let at = MonoTime::from_micros(now_us);
        let boot = BootId::new([7; 16]).unwrap();
        let mut owner = Controller::new(boot, at);
        owner
            .set_microphone_permission(at, Permission::Allowed)
            .unwrap();
        let until = MonoTime::from_micros(now_us + 100_000);
        owner
            .set_capture(at, CaptureState::RetainingUntil(until))
            .unwrap();
        owner
            .set_admission(at, AdmissionState::OpenUntil(until))
            .unwrap();
        let mut engine = Engine::new(Arc::new(Silent));
        let mut gate = Gate::new(boot, now_us);
        let first = owner.admit(at, AdmittedInput::NewTurn).unwrap();
        let state = owner.snapshot(at).unwrap();
        gate.install(now_us, state, &mut engine).unwrap();
        let start = |request| ProviderInput::Start {
            request,
            session: 1,
            privacy_generation: state.microphone_generation(),
            continues: false,
            continues_cut_off: false,
            over_the_lamp: false,
            after_stop: false,
            follows_on: false,
            over_the_lamps_voice: false,
            heard_of_cut: None,
            soft_lead_us: 0,
        };
        assert!(gate.admits(now_us, &start(first.turn())).unwrap());
        engine.submit(start(first.turn()));
        assert!(gate.may_send(now_us, &engine.try_output().unwrap()).is_ok());
        assert!(engine.turn.is_some());

        let second = owner.admit(at, AdmittedInput::Interruption).unwrap();
        gate.install(now_us, owner.snapshot(at).unwrap(), &mut engine)
            .unwrap();
        assert!(engine.turn.is_none());
        assert!(!gate.admits(now_us, &start(first.turn())).unwrap());
        assert!(gate.admits(now_us, &start(second.turn())).unwrap());
        // Output of the old owner would be refused at the boundary.
        let late = ProviderOutput::GenerationComplete {
            request: first.turn(),
        };
        assert!(gate.may_send(now_us, &late).is_err());
    }

    /// `PAI_SAID_AS_HEARD`: a turn's end holds its hand-on to memory, and an
    /// older one held goes when a newer turn ends; without the switch nothing
    /// is held.
    #[test]
    fn a_turns_end_holds_its_hand_on_to_memory_with_the_switch() {
        let end = |request| ProviderOutput::TurnComplete {
            request,
            idle: true,
        };
        let mut held = crate::said_as_heard::HeldHandOn::default();
        super::keep_scoped(&end(901), None, None, Some(&mut held));
        super::keep_scoped(&end(902), None, None, Some(&mut held));
        assert_eq!(held.release(), Some(902), "the newest is held");
        assert_eq!(held.release(), None, "the older one went");
        super::keep_scoped(&end(903), None, None, None);
        assert_eq!(held.release(), None, "off: nothing held");
    }

    /// lamp-06c1, 26 Oct: the answer to a done forget is kept out of the
    /// thread, and its mark goes with the turn.
    #[test]
    fn a_forget_confirmation_cannot_reenter_the_next_turns_history() {
        let _one = crate::provider_worker::tests::one_thread();
        let request = u64::MAX - 704;
        let mut thread = crate::thread::THREAD.lock().unwrap();
        let before = std::mem::take(&mut *thread);
        thread.forget();
        drop(thread);
        crate::remember::mark_forgetting_reply_for_test(request);
        assert!(crate::remember::forgetting_reply(request));
        super::keep_scoped(
            &ProviderOutput::Transcript {
                request: Some(request),
                text: "I forgot the peanut allergy.".into(),
                finished: true,
            },
            None,
            None,
            None,
        );
        // Only the forgotten reply is checked. The shared conversation
        // stays protected through the complete fixture and its restoration.
        assert!(
            !crate::thread::THREAD
                .lock()
                .unwrap()
                .recent_for(None, Instant::now(), Duration::from_secs(60), 8)
                .iter()
                .any(|recent| recent.lamp.contains("peanut allergy"))
        );
        super::keep_scoped(
            &ProviderOutput::TurnComplete {
                request,
                idle: true,
            },
            None,
            None,
            None,
        );
        assert!(!crate::remember::forgetting_reply(request));
        *crate::thread::THREAD.lock().unwrap() = before;
    }

    #[test]
    fn agent_history_keeps_literal_replies_only_in_the_admitted_scope() {
        use crate::memory_scope::{RequestKey, RequestScope, ScopeSnapshot};
        let _one = crate::provider_worker::tests::one_thread();
        let before = std::mem::take(&mut *crate::thread::THREAD.lock().unwrap());
        let request = u64::MAX - 10_529;
        let scope = ScopeSnapshot::of("A");
        let owner = RequestScope::new(
            RequestKey {
                worker: pai_turn_owner::BootId::new([16; 16]).unwrap(),
                session: 1,
                request,
            },
            scope.clone(),
        );
        let lease = owner.lease();
        let record = |id, text: &str, lease| {
            super::keep_scoped(
                &ProviderOutput::Transcript {
                    request: Some(id),
                    text: text.to_owned(),
                    finished: true,
                },
                None,
                lease,
                None,
            );
        };
        record(request, "snake_case is a naming convention.", Some(&lease));
        record(request, "not_for_me{}", Some(&lease));
        record(request + 1, "wrong request", Some(&lease));
        owner.revoke();
        record(request, "revoked", Some(&lease));
        record(request + 2, crate::make_skill_agent::MAKE_OPENING, None);
        let thread = std::mem::replace(&mut *crate::thread::THREAD.lock().unwrap(), before);
        let now = Instant::now();
        let theirs = thread.recall_for(scope.person(), now, 4096).unwrap();
        let room = thread.recall_for(None, now, 4096).unwrap();
        assert!(theirs.contains("snake_case is a naming convention."));
        assert!(theirs.contains("not_for_me{}"));
        assert!(!theirs.contains("wrong request") && !theirs.contains("revoked"));
        assert!(!theirs.contains(crate::make_skill_agent::MAKE_OPENING));
        assert!(room.contains(crate::make_skill_agent::MAKE_OPENING));
        assert!(!room.contains("snake_case") && !room.contains("not_for_me"));
    }

    /// `PAI_CARE_LINE` (the safety read's P1 on #7752): a care turn's
    /// exchange stays in the thread but is never given to the running
    /// summary or its talk note; another request's is.
    #[test]
    fn a_care_turns_exchange_never_reaches_the_summary() {
        let _one = crate::provider_worker::tests::one_thread();
        let (care, plain) = (u64::MAX - 7752, u64::MAX - 7753);
        let mut thread = crate::thread::THREAD.lock().unwrap();
        let before = std::mem::take(&mut *thread);
        thread.forget();
        drop(thread);
        crate::care_line::hold_from_summary(care);
        for (request, heard, said) in [
            (care, "I want to kill myself", "I'm here with you."),
            (plain, "What's the weather?", "Sunny."),
        ] {
            for event in [
                ProviderOutput::Transcript {
                    request: None,
                    text: heard.into(),
                    finished: true,
                },
                ProviderOutput::Transcript {
                    request: Some(request),
                    text: said.into(),
                    finished: true,
                },
                ProviderOutput::TurnComplete {
                    request,
                    idle: true,
                },
            ] {
                super::keep_scoped(&event, None, None, None);
            }
        }
        let rest = crate::thread::THREAD
            .lock()
            .unwrap()
            .summary_rest(None, Instant::now() + Duration::from_secs(1));
        *crate::thread::THREAD.lock().unwrap() = before;
        assert!(
            !rest.iter().any(|(request, ..)| *request == care),
            "{rest:?}"
        );
        assert!(
            rest.iter().any(|(request, ..)| *request == plain),
            "{rest:?}"
        );
    }

    /// #7418: with the make's one run path, a voice make's work under way
    /// is told to the coordinator as its count changes, tied to no request,
    /// with the bound `MAKE_WITHIN`; with it off, never.
    #[test]
    fn the_second_worker_tells_the_makes_under_way_only_on_the_one_path() {
        let engine = |on: bool| Engine::new(Arc::new(Silent)).telling_makes_under_way(on);
        let mut off = engine(false);
        let mut on = engine(true);
        let making = crate::make_skill_local::MakeUnderWay::begin(7_418_002);
        assert!(next_output(&mut off).is_none());
        match next_output(&mut on) {
            Some(ProviderOutput::MakesUnderWay { count, within_ms }) => {
                // Other tests' makes may run beside this one.
                assert!(count >= 1, "{count}");
                assert_eq!(
                    within_ms,
                    crate::make_skill_agent::MAKE_WITHIN.as_millis() as u64
                );
            }
            other => panic!("the count under way, not {other:?}"),
        }
        // Told once a change: nothing more until it changes again.
        assert!(
            !matches!(
                next_output(&mut on),
                Some(ProviderOutput::MakesUnderWay { count: 0, .. })
            ),
            "the make is still under way"
        );
        drop(making);
        assert!(next_output(&mut off).is_none());
    }

    /// #10672, through the worker's intake: a tagged note of what became
    /// of an agent's task reaches the engine untagged, as the note it was,
    /// its tasks kept for its request, so its line is its asker's.
    #[test]
    fn an_agent_task_news_note_reaches_the_engine_untagged() {
        crate::task_stop::keep_handed_by(
            "s10672r",
            8,
            Some("p-owner"),
            ("Claude Code: sum up my inbox", 77),
        );
        let mut command = ProviderInput::Written {
            request: 10_672_201,
            session: 1,
            privacy_generation: 1,
            text: "(Agent task news: s10672r:8:failed.) (Nobody has spoken. News.)".into(),
            look: false,
            search: false,
            quoted: false,
            look_of: None,
            news: true,
            moment: false,
            typed: false,
        };
        written_here(&mut command);
        let ProviderInput::Written { text, .. } = &command else {
            unreachable!()
        };
        assert_eq!(text, "(Nobody has spoken. News.)");
        assert_eq!(
            crate::task_news::asked_in(10_672_201, "p-owner"),
            Some(vec![(
                "Claude Code: sum up my inbox".to_owned(),
                77,
                "failed".to_owned(),
                crate::task_news::Handle::default()
            )])
        );
    }

    /// #2137's redesign, step 5: the second worker's own path, not only
    /// `sign_in`'s functions. A sign-in's news marks the request it is
    /// written in, and the lamp's words of that request leave the engine as
    /// one line however they were split; another request's are untouched.
    #[test]
    fn the_second_worker_sends_a_sign_ins_words_as_one_line() {
        let _one = crate::agent_tasks::tests::ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        crate::sign_in::forget();
        let mut engine = Engine::new(Arc::new(Silent));
        let written = |request: u64, text: String| ProviderInput::Written {
            moment: false,
            request,
            session: 1,
            privacy_generation: 1,
            text,
            look: false,
            search: false,
            quoted: false,
            news: false,
            look_of: None,
            typed: false,
        };
        sign_in_written(&written(3, "Claude Code just finished.".into()));
        sign_in_written(&written(
            4,
            format!(
                "{}Ask whether to sign in as someone at example dot com.",
                crate::sign_in::NEWS_TAG
            ),
        ));
        let words = |request: u64, text: &str| ProviderOutput::Transcript {
            request: Some(request),
            text: text.into(),
            finished: false,
        };
        engine.queue_for_test(words(4, "Shall I sign in as someone at"));
        engine.queue_for_test(words(4, " example dot com?"));
        engine.queue_for_test(words(3, "It wrote the story."));
        let said: Vec<String> = std::iter::from_fn(|| next_output(&mut engine))
            .map(|event| match event {
                ProviderOutput::Transcript { text, .. } => text,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(said, [crate::sign_in::SAID_LINE, "", "It wrote the story."]);
        crate::sign_in::forget();
    }

    fn strings(flags: &[&str]) -> Vec<String> {
        flags.iter().map(|flag| (*flag).to_owned()).collect()
    }

    /// The body moves as pai-skills' `body_down` judges it: a health read,
    /// the body neither missing nor at error or stale, and not unable to
    /// stand.
    #[test]
    fn the_body_moves_only_when_its_health_says_so() {
        use pai_msgs::{Health, HealthItem, Level};
        let health = |level: Level, missing: bool| Health {
            level,
            message: String::new(),
            items: vec![HealthItem {
                name: "body".into(),
                level,
                message: String::new(),
                age_ms: 0,
            }],
            missing: if missing {
                vec!["body".into()]
            } else {
                Vec::new()
            },
            quiet_ms: 0,
        };
        assert!(body_moves(Some(&health(Level::Ok, false)), None));
        assert!(body_moves(Some(&health(Level::Warn, false)), Some(true)));
        assert!(!body_moves(None, None), "unknown is not up");
        assert!(!body_moves(Some(&health(Level::Error, false)), None));
        assert!(!body_moves(Some(&health(Level::Stale, false)), None));
        assert!(!body_moves(Some(&health(Level::Ok, true)), None));
        assert!(!body_moves(Some(&health(Level::Ok, false)), Some(false)));
    }

    /// #9364: a reminder said (a `Reminder`, not a written request) and an
    /// agent's answer said as an add-on's quoted line are the lamp's own
    /// words said aloud too. Each is kept as one of the lamp's lines, its
    /// words its note, and a known person's turn is told it.
    /// The fifth reader's HOLD on #9392: the note is told in full only to
    /// the one it is for, the reminder's creator
    /// (`reminder_rows::creator`); every other turn is told the words said.
    #[test]
    fn a_reminder_and_an_agents_quoted_answer_are_the_lamps_lines() {
        let now = std::time::Instant::now();
        let reminder = ProviderInput::Reminder {
            request: 1,
            session: 1,
            privacy_generation: 1,
            text: "Water the plants.".to_owned(),
            late: false,
            late_by_ms: None,
            also: Vec::new(),
            again: false,
            ids: vec![7],
            timer: false,
        };
        let quoted = ProviderInput::Written {
            moment: false,
            request: 2,
            session: 1,
            privacy_generation: 1,
            text: "Hermes: the report is done.".to_owned(),
            look: false,
            search: false,
            quoted: true,
            news: false,
            look_of: None,
            typed: false,
        };
        {
            let mut thread = crate::thread::Thread::new();
            keep_written(&mut thread, &reminder, true, None);
            thread.lamp_for(1, "Time to water the plants.", now, None);
            keep_written(&mut thread, &quoted, true, None);
            thread.lamp_for(2, "Hermes says the report is done.", now, None);
            // Both are the room's.
            let rooms = format!(
                "{:?}",
                thread.recent_for(None, now, std::time::Duration::from_secs(600), 12)
            );
            assert!(rooms.contains("Time to water the plants."), "{rooms}");
            assert!(rooms.contains("Hermes says"), "{rooms}");
        }
    }

    /// #9373: with `PAI_LAMP_LINES_OWNER`, the lamp's own written line is
    /// kept with its answer in the owner's scope, so the owner's thread has
    /// it and the room's does not; with no owner it is the room's, as before.
    #[test]
    fn the_lamps_own_line_is_kept_in_the_owners_thread() {
        let now = std::time::Instant::now();
        let owner = "p-owner";
        let nudge = ProviderInput::Written {
            moment: false,
            request: 3,
            session: 1,
            privacy_generation: 1,
            text: "(Sip of water: suggest a glass of water.)".into(),
            look: false,
            search: false,
            quoted: false,
            news: false,
            look_of: None,
            typed: false,
        };
        let window = std::time::Duration::from_secs(300);
        let note =
            |recent: &[crate::thread::Recent]| recent.last().and_then(|last| last.written.clone());
        let mut thread = crate::thread::Thread::new();
        keep_written(&mut thread, &nudge, true, Some(owner));
        thread.lamp_for(3, "Time for some water.", now, Some(owner));
        assert_eq!(
            note(&thread.recent_for(Some(owner), now, window, 6)).as_deref(),
            Some("(Sip of water: suggest a glass of water.)")
        );
        assert_eq!(note(&thread.recent_for(None, now, window, 6)), None);
        let mut thread = crate::thread::Thread::new();
        keep_written(&mut thread, &nudge, true, None);
        thread.lamp_for(3, "Time for some water.", now, None);
        assert_eq!(
            note(&thread.recent_for(None, now, window, 6)).as_deref(),
            Some("(Sip of water: suggest a glass of water.)")
        );
    }

    /// #9373 and #9364 both on (`PAI_LAMP_LINES_OWNER`,
    /// `PAI_CONVERSATION_LAMP_LINES_TOLD`), the owner bound and nobody else
    /// at the desk (`PAI_DESK_OWNER_HOLD`): a nudge and the owner's
    /// reminder are the owner's own exchanges, each told back to the owner's
    /// turn once, as their own (not as the room's), with its note. A
    /// reminder another person set stays the room's (the Reviewer-lead's P2
    /// on #9383): its words told to the owner, its note to its creator alone.
    /// An agent's quoted answer stays the room's and is told as words only.
    /// Another person's turn is told none of the owner's lines.
    #[test]
    fn both_switches_keep_the_lamps_lines_in_the_owners_scope_and_tell_them_back() {
        let _desk = crate::lamp_lines_owner::desk_held_for_test();
        let now = std::time::Instant::now();
        crate::lamp_lines_owner::set_on_for_test(true);
        crate::known_faces::owner_for_test(Some(Some("Ann".into())));
        let owner = crate::known_faces::owner_snapshot()
            .and_then(|owner| owner.person)
            .unwrap();
        let other = crate::remember::person_id("Other Bea");
        crate::service_records::on_for_test(true);
        crate::service_records::reminder_rows::on_for_test(true);
        for (id, setter, text) in [
            (93_641, &owner, "Water the plants."),
            (93_642, &other, "Take the blue pills."),
        ] {
            crate::service_records::reminder_rows::after_call(
                "set_reminder",
                &serde_json::json!({"text": text, "time": "18:00"}),
                Some(&serde_json::json!({"setter": setter})),
                &serde_json::json!({"status": "committed", "id": id}),
                1_000,
            );
        }
        let reminder = |request: u64, id: u64, text: &str| ProviderInput::Reminder {
            request,
            session: 1,
            privacy_generation: 1,
            text: text.to_owned(),
            late: false,
            late_by_ms: None,
            also: Vec::new(),
            again: false,
            ids: vec![id],
            timer: false,
        };
        let written = |request: u64, text: &str, quoted: bool| ProviderInput::Written {
            moment: false,
            request,
            session: 1,
            privacy_generation: 1,
            text: text.to_owned(),
            look: false,
            search: false,
            quoted,
            news: false,
            look_of: None,
            typed: false,
        };
        let said = [
            (
                written(1, "(Sip of water: suggest a glass of water.)", false),
                "Time for some water.",
            ),
            (
                reminder(2, 93_641, "Water the plants."),
                "Time to water the plants.",
            ),
            (
                reminder(3, 93_642, "Take the blue pills."),
                "A reminder is due.",
            ),
            (
                written(4, "Hermes: the report is done.", true),
                "Hermes says the report is done.",
            ),
        ];
        let mut thread = crate::thread::Thread::new();
        for (request, (input, words)) in (1..).zip(&said) {
            // The one rule, as the run loop asks it (`Engine::lamp_line_owner`).
            let lamp_line = crate::lamp_lines_owner::of(input);
            keep_written(&mut thread, input, true, lamp_line.as_deref());
            thread.lamp_for(request, words, now, lamp_line.as_deref());
        }
        crate::known_faces::owner_for_test(None);
        crate::lamp_lines_owner::set_on_for_test(false);
        crate::at_desk::set_on_for_test(false);
        let window = std::time::Duration::from_secs(600);
        let told = thread.recent_for(Some(&owner), now, window, 12);
        assert_eq!(told.len(), 2, "the owner's own lines only: {told:?}");
        assert_eq!(told[0].lamp, "Time for some water.");
        assert_eq!(
            told[0].written.as_deref(),
            Some("(Sip of water: suggest a glass of water.)")
        );
        assert_eq!(told[1].lamp, "Time to water the plants.");
        assert_eq!(told[1].written.as_deref(), Some("Water the plants."));
        assert_eq!(thread.kept_for_of(3), Some(other.as_str()));
        assert_eq!(thread.kept_for_of(2), None, "nothing marked");
        // Another creator's reminder and an agent's answer are the room's.
        let rooms: Vec<_> = thread
            .recent_for(None, now, window, 12)
            .into_iter()
            .map(|said| said.lamp)
            .collect();
        assert_eq!(
            rooms,
            ["A reminder is due.", "Hermes says the report is done."]
        );
        assert!(
            thread.recent_for(Some(&other), now, window, 12).is_empty(),
            "the owner's lines are never told as another's"
        );
    }
    /// #1722: this route reads who work can go to as the Live route does,
    /// so `start_agent_task` offers `who` for the tasks part's targets and
    /// "ask Codex" goes to Codex. Before they are read, the work goes to
    /// `PAI_TASKS_TARGET`, as before.
    #[test]
    fn the_second_worker_reads_who_work_can_go_to_as_live_does() {
        let _one = crate::agent_tasks::tests::ONE_AT_A_TIME
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let _staff = crate::agent_tasks::tests::STAFF_HELD
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let directory = std::env::temp_dir().join(format!("second-staff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let seen = crate::agent_tasks::tests::tasks_part(
            &directory,
            vec![(
                "request.sock",
                serde_json::json!({"ok":true,"targets":[{"alias":"office-claude","engine":"claude"},{"alias":"office-codex","engine":"codex"}]}),
            )],
        );
        let flags = strings(&[
            crate::agent_tasks::FLAG,
            directory.to_str().unwrap(),
            crate::agent_tasks::TARGET_FLAG,
            "office-claude",
            crate::agent_tasks::WHO_FLAG,
        ]);
        let place = crate::agent_tasks::take(&flags).unwrap().0.unwrap();
        // Where "ask Codex" is prepared, through a tasks part of its own.
        let prepared_for = |tag: &str| -> serde_json::Value {
            let at =
                std::env::temp_dir().join(format!("second-staff-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&at);
            std::fs::create_dir_all(&at).unwrap();
            let sent = crate::agent_tasks::tests::tasks_part(
                &at,
                vec![
                    (
                        "request.sock",
                        serde_json::json!({"ok":true,"store_id":"s1","revision":0,"summary":{"session_id":"sess"}}),
                    ),
                    (
                        "request.sock",
                        serde_json::json!({"ok":true,"id":7,"prepared_digest":"abc","revision":1}),
                    ),
                ],
            );
            let here = crate::agent_tasks::Place {
                directory: at.clone(),
                ..place.clone()
            };
            let call = pai_gemini::ToolCall {
                id: "c".into(),
                name: crate::agent_tasks::START.into(),
                args: serde_json::json!({"task":"Write a haiku about coffee","who":"Codex"}),
            };
            let (told, _) =
                crate::agent_tasks::run(&here, &call, 3, true, std::time::Duration::from_secs(5));
            assert_eq!(told["prepared"], true, "{told}");
            let wait = std::time::Duration::from_secs(5);
            // The status first, then the preparation.
            sent.recv_timeout(wait).unwrap();
            let target = sent.recv_timeout(wait).unwrap()["target"].clone();
            let _ = std::fs::remove_dir_all(&at);
            target
        };
        let before = crate::agent_tasks::tools(&place);
        assert!(before[0].parameters.as_ref().unwrap()["properties"]["who"].is_null());
        // No staff read: the target the voice was given, as before.
        assert_eq!(prepared_for("unread"), "office-claude");
        start_tasks(&crate::tools::Settings {
            tasks: Some(place.clone()),
            ..crate::tools::Settings::default()
        });
        assert_eq!(
            seen.recv_timeout(std::time::Duration::from_secs(5))
                .unwrap(),
            serde_json::json!({"op":"targets"})
        );
        let told = crate::agent_tasks::tools(&place);
        let codex = prepared_for("read");
        crate::agent_tasks::tests::forget_staff();
        let _ = std::fs::remove_dir_all(&directory);
        assert_eq!(
            told[0].parameters.as_ref().unwrap()["properties"]["who"]["enum"],
            serde_json::json!(["Claude Code", "Codex"])
        );
        // Two targets read: "ask Codex" goes to Codex.
        assert_eq!(codex, "office-codex");
    }

    /// Tests' map on #1712 (20:11), (2): the task switches
    /// (`PAI_TASKS_WHO`, `_ASKED` and
    /// `PAI_TOOL_LEAD_IN`) reach the second worker as Live's do. The
    /// coordinator gives it the Live worker's flags (`coordinator/second.rs`,
    /// `arguments`), and it parses them with the same parser into its tools'
    /// place. What each one does is `agent_tasks`', the same code on either
    /// route.
    #[test]
    fn the_second_worker_has_no_watch_tools() {
        let dir = Path::new("/run/pai-voice");
        let (files, _) = parse_flags(dir, &strings(&["--tools", crate::watches::FLAG])).unwrap();
        assert!(!files.tools.watch);
    }

    #[test]
    fn the_second_worker_takes_the_task_switches_as_live_does() {
        let dir = Path::new("/run/pai-voice");
        let (files, _) = parse_flags(
            dir,
            &strings(&[
                "--tools",
                crate::agent_tasks::FLAG,
                "/run/pai-tasks",
                crate::agent_tasks::WHO_FLAG,
                crate::agent_tasks::LEAD_IN_FLAG,
                crate::agent_tasks::ASKED_FLAG,
            ]),
        )
        .unwrap();
        let place = files.tools.tasks.expect("the tasks part");
        assert_eq!(place.directory, Path::new("/run/pai-tasks"));
        assert!(place.who && place.lead_in && place.asked);
        let (files, _) = parse_flags(
            dir,
            &strings(&["--tools", crate::agent_tasks::FLAG, "/run/pai-tasks"]),
        )
        .unwrap();
        let place = files.tools.tasks.expect("the tasks part");
        assert!(!place.who && !place.lead_in && !place.asked);
    }

    /// The model, services scope and following flag all reach the worker.
    #[test]
    fn the_second_worker_takes_the_same_voice_flags_together() {
        let dir = Path::new("/run/pai-voice");
        let (files, _) = parse_flags(
            dir,
            &strings(&[
                crate::same_voice::FLAG,
                "/m.onnx",
                crate::same_voice::FOR_SERVICES_FLAG,
                crate::addressed::FLAG,
            ]),
        )
        .unwrap();
        assert_eq!(files.same_voice.as_deref(), Some(Path::new("/m.onnx")));
        assert!(files.same_voice_for_services);
        assert!(files.addressed, "the flag after them is still read");
        let (files, _) = parse_flags(
            dir,
            &strings(&[crate::same_voice::FLAG, "/m.onnx", crate::addressed::FLAG]),
        )
        .unwrap();
        assert_eq!(files.same_voice.as_deref(), Some(Path::new("/m.onnx")));
        assert!(!files.same_voice_for_services);
        assert!(files.addressed);
    }

    /// Tests' map on #1712 (20:11), (2): `PAI_ROOM_FILE` on the second route
    /// as the only voice. The room this route keeps (`keeping_room`) goes to
    /// its file at the worker's tick, and the next worker in the same boot
    /// starts from it: a busy room is still busy. The room is kept under the
    /// machine's boot (`room_told::MACHINE_BOOT_FILE`), which only Linux has,
    /// so elsewhere this says so and checks nothing; on Linux the file must be
    /// there. In tests the room is
    /// the thread's own, so each worker is a thread of its own.
    #[test]
    fn as_the_only_voice_the_room_goes_to_its_file_and_the_next_worker_starts_from_it() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        // Skipped by the system, not by the file: on Linux a missing boot
        // file fails here, so a pass there means this ran.
        if !cfg!(target_os = "linux") {
            eprintln!("not Linux: no machine boot file, the room is not kept, nothing checked");
            return;
        }
        assert!(
            Path::new(crate::room_told::MACHINE_BOOT_FILE).exists(),
            "Linux has {}",
            crate::room_told::MACHINE_BOOT_FILE
        );
        let dir = std::env::temp_dir().join(format!(
            "lamp-second-room-file-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("room.json");
        let first = path.clone();
        std::thread::spawn(move || {
            let mut tick = super::keeping_room(false, false, Some(&first), None, None);
            let now = monotonic_us();
            {
                let mut room = crate::room_told::room().lock().unwrap();
                for request in 1..=3 {
                    room.heard(request, now);
                    room.ended(request, now);
                    room.unanswered(request, now);
                }
                assert_eq!(room.at(now), crate::room_told::Room::Busy);
            }
            tick(now);
        })
        .join()
        .unwrap();
        assert!(path.exists(), "the room went to its file");
        let second = path.clone();
        let taken = std::thread::spawn(move || {
            let _tick = super::keeping_room(false, false, Some(&second), None, None);
            let mut room = crate::room_told::room().lock().unwrap();
            room.at(monotonic_us())
        })
        .join()
        .unwrap();
        assert_eq!(
            taken,
            crate::room_told::Room::Busy,
            "the next worker's room"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Tests' map on #1712 (20:11), (2): `PAI_ATTENTION=busy-near` on the
    /// second route. With `--attention-near` this route samples the room
    /// microphone's rise over its quiet from the bus (`ears/level`,
    /// `hear_levels`, every 100 ms), and a line during which it rose
    /// `NEAR_RISE_DB` or more is near (`signs`). One whose rise was the
    /// lamp's own voice is not, nor one in a quiet room. On the real clock,
    /// about a second.
    #[test]
    fn with_attention_near_the_rooms_rise_on_the_bus_makes_a_line_near() {
        // A short root: a Unix socket's address holds 103 bytes.
        let root = std::path::PathBuf::from(format!("/tmp/lsn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut ears = bus
            .publisher_declared(
                pai_msgs::RoomSound::TOPIC,
                &pai_msgs::RoomSound::declaration(),
                "ears",
            )
            .unwrap();
        let mut heeding = super::Heeding::new(true, false, None, None);
        heeding.hear_levels(&root, true);
        let floor = -50.0;
        // A line begins once its first level is the bus's newest, so no
        // sample taken in it can be the line's before.
        let mut line = |rise: f32, own_voice: bool| {
            let level = pai_msgs::RoomSound {
                level_db: floor + rise,
                floor_db: Some(floor),
                own_voice,
            };
            ears.publish_json(monotonic_us(), &level).unwrap();
            let began = monotonic_us();
            for _ in 0..8 {
                std::thread::sleep(Duration::from_millis(60));
                ears.publish_json(monotonic_us(), &level).unwrap();
            }
            (began, monotonic_us())
        };
        let near = line(crate::attention::NEAR_RISE_DB + 3.0, false);
        let own = line(crate::attention::NEAR_RISE_DB + 3.0, true);
        let quiet = line(1.0, false);
        assert!(heeding.signs(9, near).near, "risen: near");
        assert!(!heeding.signs(10, own).near, "its own voice: not near");
        assert!(!heeding.signs(11, quiet).near, "quiet: not near");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Tests' map on #1712 (20:11), (1): addressed on the second
    /// route. In a busy room a line with no name, no conversation going on
    /// and nobody seen turned to the lamp is held; with `--addressed`, the
    /// same line said loud at the desk while a close face was turned to the
    /// lamp is let out as said to it. Said from close with the face turned
    /// away, it is still held. Nothing publishes the judgement any more: its
    /// one reader, `pai-policy`, is gone (#11999). On the real clock, about
    /// two seconds.
    #[test]
    fn with_addressed_a_line_said_close_and_facing_is_let_out_in_a_busy_room() {
        // A short root: a Unix socket's address holds 103 bytes.
        let root = std::path::PathBuf::from(format!("/tmp/lsa-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut ears = bus
            .publisher_declared(
                pai_msgs::RoomSound::TOPIC,
                &pai_msgs::RoomSound::declaration(),
                "ears",
            )
            .unwrap();
        let mut eyes = bus
            .publisher_declared(
                pai_msgs::Faces::TOPIC,
                &pai_msgs::Faces::declaration(),
                "eyes",
            )
            .unwrap();
        let face = |facing: bool| pai_msgs::Faces {
            faces: vec![pai_msgs::Face {
                pitch: None,
                looking: None,
                id: "f".into(),
                xmin: 0.4,
                ymin: 0.0,
                xmax: 0.7,
                ymax: 0.3,
                confidence: 0.9,
                yaw: None,
                facing: Some(facing),
                speaking: None,
                follows: None,
            }],
        };
        let busy = || super::Signs {
            room: crate::room_told::Room::Busy,
            going_on: false,
            lamp_asked: false,
            turned: None,
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let heard = "what time is it in Tokyo now";
        let mut addressed = super::Heeding::new(true, false, None, None);
        addressed.judging_addressed(&root);
        let mut without = super::Heeding::new(true, false, None, None);
        // A line said 3 dB over the near mark, a face turned to the lamp or
        // away from it in every look.
        let mut line = |facing: bool| {
            let level = pai_msgs::RoomSound {
                level_db: -50.0 + crate::attention::NEAR_RISE_DB + 3.0,
                floor_db: Some(-50.0),
                own_voice: false,
            };
            let began = monotonic_us();
            for _ in 0..8 {
                ears.publish_json(monotonic_us(), &level).unwrap();
                eyes.publish_json(monotonic_us(), &face(facing)).unwrap();
                std::thread::sleep(Duration::from_millis(120));
            }
            (began, monotonic_us())
        };
        let away = line(false);
        assert!(
            addressed.judge(1, away, heard, busy()).is_some(),
            "said close, turned away: held"
        );
        // Past the looks taken before a line, which count for it.
        std::thread::sleep(Duration::from_micros(crate::addressed::LEAD_US + 200_000));
        let facing = line(true);
        assert!(
            without.judge(2, facing, heard, busy()).is_some(),
            "without the switch: held"
        );
        assert_eq!(
            addressed.judge(2, facing, heard, busy()),
            None,
            "said close, facing: let out"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_second_worker_takes_the_coordinators_flags() {
        let dir = Path::new("/run/pai-voice");
        let flags = strings(&[
            "--thread-file",
            "/run/pai-voice/thread.json",
            "--session-fact",
            "--room-facts",
            "--air-facts",
            "--health-facts",
            "--tools",
            "--actions-dir",
            "/run/lamp-exec",
            "--memory-socket",
            "/run/pai-memory/memory.sock",
            "--clock",
            "--attention",
            "--attention-busy",
            "--name-signal",
            "--name-note",
            "--bus-root",
            "/run/pai-bus",
        ]);
        let (files, visual) = parse_flags(dir, &flags).unwrap();
        assert_eq!(
            files.thread.as_deref(),
            Some(Path::new("/run/pai-voice/thread.json"))
        );
        assert!(files.tools.decline && files.tools.clock && files.attention);
        assert_eq!(
            files.tools.memory.as_deref(),
            Some(Path::new("/run/pai-memory/memory.sock"))
        );
        assert!(visual.is_none());
        assert!(parse_flags(dir, &[]).is_ok());
        for refused in [
            strings(&["--keep-link"]),
            strings(&["--provider-continuation", "kept-start"]),
            strings(&["--tools", "--unknown"]),
            strings(&["--clock", "--tools"]),
        ] {
            assert!(parse_flags(dir, &refused).is_err(), "{refused:?}");
        }
    }

    /// Third on #2008: a line narrowed to the room (seeing someone speak)
    /// files its exchange, the person's words and the lamp's answer, in the
    /// room's thread, never the admitted person's; one not narrowed stays
    /// theirs.
    #[test]
    fn a_narrowed_lines_exchange_is_the_rooms_not_the_known_persons() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        use crate::memory_scope::{FaceCache, RequestKey, RequestScope};
        let kept = std::mem::take(&mut *crate::thread::THREAD.lock().unwrap());
        let known = std::env::temp_dir().join(format!("ten-narrowed-{}", std::process::id()));
        crate::eyes_known::text(&known, "A");
        let cache = FaceCache::default();
        cache.replace(
            cache.begin_refresh(),
            crate::known_faces::FaceObservation::read(&known),
        );
        let a = crate::remember::person_id("A");
        crate::thread::THREAD
            .lock()
            .unwrap()
            .at_lamp(Some(a.clone()));
        for (request, words, narrowed) in
            [(51, "The code is 417.", true), (52, "Mine is 9.", false)]
        {
            let scope = RequestScope::new(
                RequestKey {
                    worker: pai_turn_owner::BootId::new([16; 16]).unwrap(),
                    session: 1,
                    request,
                },
                cache.snapshot(Instant::now()),
            );
            let lease = scope.lease();
            if narrowed {
                lease.narrow_to_room();
            }
            for event in [
                ProviderOutput::Transcript {
                    request: None,
                    text: words.into(),
                    finished: true,
                },
                ProviderOutput::Transcript {
                    request: Some(request),
                    text: "Noted.".into(),
                    finished: true,
                },
                ProviderOutput::TurnComplete {
                    request,
                    idle: true,
                },
            ] {
                keep_scoped(&event, None, Some(&lease), None);
            }
        }
        let now = Instant::now();
        let (room, theirs) = {
            let thread = crate::thread::THREAD.lock().unwrap();
            (
                thread.recall_for(None, now, 4096).unwrap_or_default(),
                thread.recall_for(Some(&a), now, 4096).unwrap_or_default(),
            )
        };
        *crate::thread::THREAD.lock().unwrap() = kept;
        crate::eyes_known::nobody(&known);
        assert!(
            room.contains("The code is 417.") && !room.contains("Mine is 9."),
            "{room}"
        );
        assert!(
            theirs.contains("Mine is 9.") && !theirs.contains("417"),
            "{theirs}"
        );
    }

    /// The first builder on #2602 (21 Oct 21:19): a line is the caller's
    /// alone only with the caller's one face seen speaking it.
    #[test]
    fn a_line_is_the_callers_alone_only_with_their_one_face_speaking() {
        let ids = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
        let caller = ids(&["b/f1"]);
        assert!(super::spoken_by_the_caller_alone(&ids(&["b/f1"]), &caller));
        assert!(
            !super::spoken_by_the_caller_alone(&ids(&["b/f1", "b/f2"]), &caller),
            "two faces"
        );
        assert!(
            !super::spoken_by_the_caller_alone(&ids(&["b/f2"]), &caller),
            "another face"
        );
        assert!(
            !super::spoken_by_the_caller_alone(&ids(&[]), &caller),
            "no face"
        );
        assert!(
            !super::spoken_by_the_caller_alone(&ids(&["b/f1"]), &ids(&[])),
            "no caller seen"
        );
        assert!(
            !super::spoken_by_the_caller_alone(&ids(&["b/f1"]), &ids(&["b/f1", "b/f2"])),
            "a call seen spoken by two faces names no caller"
        );
    }

    /// #1712: as the lamp's only voice, the rule judges in the room this
    /// route keeps (`room_told::room`), not in an unknown one; without the
    /// switch, and with no bus, the room stays unknown.
    #[test]
    fn as_the_only_voice_the_rule_judges_in_the_room_the_route_keeps() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        {
            let mut room = crate::room_told::room().lock().unwrap();
            let now = monotonic_us();
            for request in 1..=3 {
                room.heard(request, now);
                room.ended(request, now);
                room.unanswered(request, now);
            }
            assert_eq!(room.at(now), crate::room_told::Room::Busy);
        }
        let mut heeding = super::Heeding::new(false, false, None, None);
        assert_eq!(
            heeding.signs(9, (0, 0)).room,
            crate::room_told::Room::Unknown
        );
        heeding.as_the_only_voice(false, false);
        assert_eq!(heeding.signs(9, (0, 0)).room, crate::room_told::Room::Busy);
    }

    /// #1712 (Tests 20:22, the first builder 20:29):
    /// `PAI_SPOKEN_TO=day-and-night` on the second route as the only voice
    /// reads the night as the Live worker does. With the day's own bars, a
    /// name heard close to the lamp at 0.95 in a busy room, nobody turned to
    /// it and no words calling it, is held by day (#829's eye drops) and
    /// plays at night; with `on` alone it plays either way. Before, this
    /// route never told its rule the night, and held it at night too.
    #[test]
    fn as_the_only_voice_the_day_and_the_night_bars_are_read_as_on_live() {
        use crate::room_told::Room;
        let signs = || super::Signs {
            room: Room::Busy,
            going_on: false,
            lamp_asked: false,
            turned: Some(false),
            names: vec![(1_000_100_000, 0.95)],
            near: true,
            continues_from: None,
            soft_lead_us: 0,
        };
        let line = (1_000_000_000, 1_001_500_000);
        let judged = |by_day: bool, night: bool| {
            let mut heeding = super::Heeding::new(true, false, None, None);
            heeding.as_the_only_voice(true, by_day);
            heeding.night = if night { || true } else { || false };
            heeding.judge(9, line, "What time is it?", signs())
        };
        assert!(judged(true, false).is_some(), "by day, held");
        assert_eq!(judged(true, true), None, "at night, played");
        assert_eq!(judged(false, false), None, "with on alone, by day");
        assert_eq!(judged(false, true), None, "with on alone, at night");
    }

    /// The 18:20 shape on lamp-4ace on 2026-10-20 (and 18:16, 18:17): the
    /// name heard only in the room's sound at 0.9 to 0.95, nobody turned to
    /// the lamp, nothing close, no call in the words, let the line out
    /// ("its name was heard in the room's sound"), and the four lines after
    /// it out as the conversation going on. With
    /// `PAI_NAME_SECOND_SIGN=on` the first is held, so no call opens
    /// a conversation and the four are held too; without it, as before.
    /// Quiet room and busy room, with `--spoken-to`. Its words were not
    /// read (the owner was talking to another device), so where its
    /// hearing fell is assumed: mid-line, as a passing word heard as the
    /// lamp's name is. Heard at the line's start it would count as a call
    /// ([`crate::attention::NAME_AT_THE_START_US`]), which
    /// `with_a_second_sign_asked_the_name_at_a_lines_start_counts` pins.
    #[test]
    fn with_a_second_sign_asked_a_name_heard_only_in_the_rooms_sound_opens_nothing() {
        use crate::room_told::Room;
        let talk = [
            "We should move the review to Thursday.",
            "Did anyone book the room for that?",
            "I think Sam has the slides already.",
            "Then let us send the invite this afternoon.",
        ];
        for room in [Room::Quiet, Room::Busy] {
            for on in [false, true] {
                let mut heeding = room_name_heeding(on);
                let first = heeding.judge(
                    896,
                    (10_000_000, 11_500_000),
                    "So where do we put the lamp review?",
                    room_name_signs(room, false, None, false, mid_line(0.95)),
                );
                assert_eq!(first.is_none(), !on, "{room:?} {on}: the first line");
                // Going on from the call let out, as `signs` reads it.
                for (request, line) in (897..).zip(talk) {
                    let going_on = heeding.called_at.is_some();
                    let held = heeding.judge(
                        request,
                        (20_000_000, 21_500_000),
                        line,
                        room_name_signs(room, going_on, None, false, Vec::new()),
                    );
                    assert_eq!(held.is_none(), !on, "{room:?} {on}: {line}");
                }
            }
        }
    }

    /// #4175, d09 to d12 of build 8327's busy_day check on lamp-4ace on
    /// 2026-10-28: two colleagues at a desk, a busy room. "That lamp is
    /// cute." with the name heard at the line's start (a call, as
    /// `with_a_second_sign_asked_the_name_at_a_lines_start_counts` pins)
    /// was let out, and the desk lines after it ("Do you want confidence?
    /// Going downstairs.", "Yes, please. A latte. No sugar.") out as the
    /// conversation going on. With `PAI_REMARK_ABOUT_IT=on` the remark is
    /// held, so nothing opens and the two are held too; a line let out for
    /// the name in the room's sound alone, its words not saying it, is
    /// answered but opens nothing. Without the switch, as before.
    #[test]
    fn with_remarks_held_a_remark_about_the_lamp_opens_no_conversation() {
        use crate::room_told::Room;
        let at_start = vec![(10_200_000, 0.977)];
        let desk = [
            "Do you want confidence? Going downstairs.",
            "Yes, please. A latte. No sugar.",
        ];
        for on in [false, true] {
            let mut heeding = room_name_heeding(true);
            if on {
                heeding.holding_remarks_about_it();
            }
            let first = heeding.judge(
                909,
                (10_000_000, 11_500_000),
                "That lamp is cute.",
                room_name_signs(Room::Busy, false, None, false, at_start.clone()),
            );
            assert_eq!(
                first,
                on.then_some(crate::remark_about_it::HELD),
                "{on}: d09"
            );
            // Told on the bus for Expression's glance (`voice/remarked`).
            assert_eq!(heeding.remarked(909), on, "{on}: d09 remarked");
            for (request, line) in (911..).zip(desk) {
                let going_on = heeding.called_at.is_some();
                let held = heeding.judge(
                    request,
                    (20_000_000, 21_500_000),
                    line,
                    room_name_signs(Room::Busy, going_on, None, false, Vec::new()),
                );
                assert_eq!(held.is_none(), !on, "{on}: {line}");
            }
            // Its words lost the call: answered, and opens a conversation
            // only without the switch.
            let mut heeding = room_name_heeding(true);
            if on {
                heeding.holding_remarks_about_it();
            }
            let lost = heeding.judge(
                913,
                (10_000_000, 11_500_000),
                "Mainland. Good morning.",
                room_name_signs(Room::Busy, false, None, false, at_start.clone()),
            );
            assert_eq!(lost, None, "{on}: words lost");
            assert_eq!(heeding.called_at.is_some(), !on, "{on}: words lost");
        }
        // A request with the lamp as its object, its call lost in the words
        // (Fourth's and the Reviewer-three's P2 on #4201): answered, as
        // without the switch.
        for heard in [
            "Turn off the lamp.",
            "Can you dim the lamp?",
            "Can you dim the lamp a little?",
            "Mainland. Turn off the lamp please.",
            "Make the lamp brighter.",
            "Shut off the lamp.",
            "Tilt the lamp up.",
        ] {
            let mut heeding = room_name_heeding(true);
            heeding.holding_remarks_about_it();
            assert_eq!(
                heeding.judge(
                    915,
                    (10_000_000, 11_500_000),
                    heard,
                    room_name_signs(Room::Busy, false, None, false, at_start.clone()),
                ),
                None,
                "{heard}"
            );
        }
        // Going on from a real call, a follow-up let out for the name in the
        // room's sound alone renews the conversation as before: not put on
        // the chain.
        let mut heeding = room_name_heeding(true);
        heeding.holding_remarks_about_it();
        assert_eq!(
            heeding.judge(
                916,
                (10_000_000, 11_500_000),
                "and what about tomorrow",
                room_name_signs(Room::Busy, true, None, false, at_start.clone()),
            ),
            None
        );
        assert!(!heeding.chain.contains(&916), "a follow-up going on");
        // Said to the lamp, or with a face turned to it: as without the
        // switch (the turned face's remark is held by the busy room's
        // rule, as it asks nothing).
        for (heard, turned) in [
            ("Lamp, is it cute?", None),
            ("That lamp is cute.", Some(true)),
        ] {
            let judged = |on: bool| {
                let mut heeding = room_name_heeding(true);
                if on {
                    heeding.holding_remarks_about_it();
                }
                heeding.judge(
                    914,
                    (10_000_000, 11_500_000),
                    heard,
                    room_name_signs(Room::Busy, false, turned, false, at_start.clone()),
                )
            };
            assert_eq!(judged(true), judged(false), "{heard} {turned:?}");
        }
        assert_eq!(
            {
                let mut heeding = room_name_heeding(true);
                heeding.holding_remarks_about_it();
                heeding.judge(
                    914,
                    (10_000_000, 11_500_000),
                    "Lamp, is it cute?",
                    room_name_signs(Room::Busy, false, None, false, at_start.clone()),
                )
            },
            None
        );
    }

    /// How #4175's scene's voice prints come ([`remark_scene`]): none (no
    /// voice check), each known at its own line's verdict, or each known
    /// only after it, at the next line's.
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Prints {
        None,
        AtVerdict,
        Late,
    }

    /// How #4175's scene is run ([`remark_scene`]): a room made busy before
    /// it (three lines left alone) or not yet known, `PAI_REMARK_ABOUT_IT`,
    /// and the prints. With `product`, the
    /// product unit's switches instead of the follow-up and not-own ones
    /// ([`remark_scene`]). `left_by_model`: lines let out that the model
    /// leaves unanswered (`not_for_me`), closed as talk.
    #[derive(Clone, Copy, Debug)]
    struct Scene {
        left_by_model: &'static [u64],
        product: bool,
        busy: bool,
        remark: bool,
        prints: Prints,
    }

    /// One line of #4175's scene: begun at virtual millisecond `at`, `long`
    /// ms long, in `voice` (1 the owner, -1 a colleague), its words, and
    /// whether pai-name heard the name at its start (0.977, as on
    /// lamp-4ace).
    type SceneLine = (u64, u64, i16, &'static str, bool);

    /// #4175's scene on this route: `--spoken-to` (only talk counted), `PAI_NAME_SECOND_SIGN`,
    /// `PAI_NAME_OR_FOLLOW_UP` (held talk counted),
    /// and `scene`'s switches. Each line is judged at its end, as virtual
    /// time passes; one let out is answered 1 s after its end with words
    /// 3 s long (the thread, `Did::Said`, `RoomTold::spoke`); one held is
    /// left unanswered (`RoomTold::unanswered`). Requests are 101 on: the
    /// three lines that make the room busy are 1 to 3. The verdicts, each
    /// also said in the journal.
    /// With `scene.product`, as the product unit of 8652 runs it
    /// (`deploy/product/pai-voice.service` at f756b8678): strict
    /// (`PAI_ATTENTION=busy-near`, no bus so nothing near),
    /// `PAI_NAME_IN_PASSING=ignored`, `--spoken-to`,
    /// `PAI_NAME_SECOND_SIGN`, `PAI_NAME_STAYS_IN_ITS_LINE` and
    /// `PAI_BUSY_ENDS_SOONER`; no voice model, no `PAI_NAME_OR_FOLLOW_UP`. The engine's switches
    /// (`PAI_SECOND_NAME_CARRIES`, the call taking the next line,
    /// `PAI_NOT_FOR_ME_WORDS`) are not on this path.
    fn remark_scene(scene: Scene, lines: &[SceneLine]) -> Vec<Option<&'static str>> {
        remark_scene_with_privacy(scene, lines, None)
    }

    fn remark_scene_with_privacy(
        scene: Scene,
        lines: &[SceneLine],
        privacy_before: Option<u64>,
    ) -> Vec<Option<&'static str>> {
        use crate::room_told::Room;
        use crate::second_provider::Heard;
        /// Prints by a line's first sample, each given only once released.
        struct Late(
            Arc<Mutex<Vec<u64>>>,
            std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>,
        );
        impl crate::same_voice::Printer for Late {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                let print = if samples[0] > 0 {
                    vec![1.0, 0.0]
                } else {
                    vec![0.0, 1.0]
                };
                self.1.push_back((request, Ok(print)));
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                let released = self.0.lock().unwrap();
                let at = self
                    .1
                    .iter()
                    .position(|(request, _)| released.contains(request))?;
                self.1.remove(at)
            }
        }
        let ms = Duration::from_millis;
        // The route's clock moves with the scene, so a name heard in one
        // line is not heard again in the next ones' sound.
        let clock = clock_with_history();
        let by = std::rc::Rc::new(std::cell::Cell::new(Duration::ZERO));
        let passing = by.clone();
        clock
            .set_pump(move |phase| {
                if matches!(phase, crate::scenario_clock::Phase::Run) {
                    crate::scenario_clock::elapse_for_fault(passing.get())?;
                }
                Ok(())
            })
            .unwrap();
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        {
            let mut room = crate::room_told::room().lock().unwrap();
            *room = crate::room_told::RoomTold::new();
            room.count_only_talk(true);
            if scene.product {
                // `PAI_BUSY_ENDS_SOONER` (`keeping_room`).
                room.end_busy_sooner(true);
                room.end_busy_once_answered(true);
            } else {
                room.count_held_talk(true);
            }
            if scene.busy {
                for other in 1..=3 {
                    room.unanswered(other, monotonic_us());
                }
                assert_eq!(room.at(monotonic_us()), Room::Busy);
            }
        }
        let mut heeding = room_name_heeding(true);
        heeding.as_the_only_voice(true, false);
        if scene.product {
            // `PAI_NAME_STAYS_IN_ITS_LINE`.
            heeding.keeping_the_name_in_its_line();
        } else {
            heeding.needing_name_or_follow_up();
        }
        if scene.remark {
            heeding.holding_remarks_about_it();
        }
        let released: Arc<Mutex<Vec<u64>>> = Arc::default();
        if scene.prints != Prints::None {
            heeding.checking_the_voice(Box::new(Late(
                released.clone(),
                std::collections::VecDeque::new(),
            )));
        }
        // (request, words, its answer's virtual start)
        let mut answered: Vec<(u64, &str, u64)> = Vec::new();
        let mut was = 0;
        let mut verdicts = Vec::new();
        for (request, &(at, long, voice, heard, named)) in (101..).zip(lines) {
            // Time passes to the line's end: the route's clock moves, and
            // the thread's answers and the call are that much older.
            let end = at + long;
            let passed = ms(end - was);
            was = end;
            by.set(passed);
            assert!(crate::scenario_clock::step(crate::scenario_clock::Phase::Run).unwrap());
            heeding.called_at = heeding.called_at.map(|at| at - passed);
            let now = Instant::now();
            let mut thread = crate::thread::Thread::new();
            for (asked, person, began) in &answered {
                let then = now - ms(end - began);
                thread.person(person, true, then);
                thread.lamp(*asked, "Sure, here is what I think.", then);
            }
            *crate::thread::THREAD.lock().unwrap() = thread;
            let now_us = monotonic_us();
            let said = (now_us - long * 1_000, now_us);
            {
                let mut room = crate::room_told::room().lock().unwrap();
                room.heard(request, said.0);
                room.ended(request, now_us);
            }
            if scene.prints != Prints::None {
                heeding.hear(
                    request,
                    Heard::Began {
                        over_the_lamps_voice: false,
                    },
                );
                heeding.hear(request, Heard::Samples(&[voice; 48_000]));
                heeding.hear(request, Heard::Ended);
            }
            if scene.prints == Prints::AtVerdict {
                released.lock().unwrap().push(request);
            }
            if privacy_before == Some(request) {
                // Closing and reopening must both discard the held remark.
                heeding.privacy_changed();
                heeding.privacy_changed();
                assert!(!heeding.after_remark);
            }
            let held = if named {
                let mut signs = heeding.signs(request, said);
                signs.names = vec![(said.0 + 200_000, 0.977)];
                heeding.judge(request, said, heard, signs)
            } else {
                heeding.heed(request, said, heard, None)
            };
            eprintln!("#4175 scene {scene:?}: request {request} \"{heard}\": {held:?}");
            released.lock().unwrap().push(request);
            let mut room = crate::room_told::room().lock().unwrap();
            if held.is_none() && scene.left_by_model.contains(&request) {
                eprintln!("#4175 scene: request {request}: left unanswered by the model");
                room.unanswered(request, now_us);
            } else if held.is_none() {
                answered.push((request, heard, end + 1_000));
                heeding.lamp_did(crate::second_provider::Did::Said(
                    request,
                    now_us + 4_000_000,
                ));
                room.spoke(request, now_us + 1_000_000);
            } else {
                room.unanswered(request, now_us);
            }
            verdicts.push(held);
        }
        *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
        *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
        drop(clock);
        verdicts
    }

    /// #4175's scene as lamp-4ace heard it in build 8327's busy_day check
    /// on 2026-10-28, at its lines' rough timings (each 1.5 to 3 s long,
    /// 1.5 s apart, every answer 3 s long): the owner (voice 1) calls the
    /// lamp and goes on twice (c01 to c03), two colleagues (voice -1) talk
    /// (d09 to d12), and the owner goes on (c04 to c06). The colleagues
    /// begin `gap` ms after the lamp's words to c03 ended (at 23 s); the
    /// lines after d09 keep their spacing.
    fn remark_scene_lines(gap: u64) -> [SceneLine; 10] {
        let d = 23_000 + gap - 24_500;
        [
            (
                0,
                3_000,
                1,
                "Lamp, I have not been sleeping well lately.",
                false,
            ),
            (
                8_500,
                2_500,
                1,
                "I keep waking up at three every night.",
                false,
            ),
            (
                16_500,
                2_500,
                1,
                "I think it is mostly stress from work.",
                false,
            ),
            (24_500 + d, 1_500, -1, "That lamp is cute.", true),
            (
                27_500 + d,
                3_000,
                -1,
                "It's from the office, they're testing it.",
                false,
            ),
            (
                36_000 + d,
                3_000,
                -1,
                "Do you want coffee? I'm going downstairs.",
                false,
            ),
            (
                40_500 + d,
                2_500,
                -1,
                "Yes please, a latte, no sugar.",
                false,
            ),
            (44_500 + d, 2_500, 1, "Maybe. What would you do?", false),
            (
                52_500 + d,
                2_500,
                1,
                "Any tips to sleep better tonight?",
                false,
            ),
            (
                60_500 + d,
                2_500,
                1,
                "Thanks. You're a good listener.",
                false,
            ),
        ]
    }

    /// #4175, a voice print come late: the owner calls the lamp and goes
    /// on, a colleague's line is let out as the conversation going on
    /// before its print is back, and the owner's lines after it go on: the
    /// late print ends nothing. Each print comes only at the next line's
    /// verdict, in a room not yet known busy.
    #[test]
    fn with_remarks_held_a_colleagues_late_print_ends_not_the_owners_conversation() {
        let _one = crate::provider_worker::tests::one_thread();
        let scene = Scene {
            left_by_model: &[],
            product: false,
            busy: false,
            remark: true,
            prints: Prints::Late,
        };
        let held = remark_scene(
            scene,
            &[
                (
                    0,
                    3_000,
                    1,
                    "Lamp, I have not been sleeping well lately.",
                    false,
                ),
                (
                    8_500,
                    2_500,
                    1,
                    "I keep waking up at three every night.",
                    false,
                ),
                (
                    16_500,
                    3_000,
                    -1,
                    "It's from the office, they're testing it.",
                    false,
                ),
                (24_000, 2_500, 1, "Maybe. What would you do?", false),
                (32_000, 2_500, 1, "Any tips to sleep better tonight?", false),
            ],
        );
        assert_eq!(held[3], None, "c04 after the colleague's line");
        assert_eq!(held[4], None, "c05");
    }

    /// #4175: d10, a colleague's "It's from the office, they're testing
    /// it." said in the owner's conversation, is held by its voice print at
    /// its verdict. With the print back only after it and no remark held
    /// before it, nothing tells it from the owner's own line: that case is
    /// [`with_remarks_held_the_owners_conversation_outlives_the_colleagues_talk`]'s
    /// line after a remark.
    #[test]
    fn with_remarks_held_a_colleagues_line_after_the_owners_conversation_is_held() {
        let _one = crate::provider_worker::tests::one_thread();
        let lines = [
            (
                0,
                3_000,
                1,
                "Lamp, I have not been sleeping well lately.",
                false,
            ),
            (
                8_500,
                2_500,
                1,
                "I keep waking up at three every night.",
                false,
            ),
            (
                16_500,
                3_000,
                -1,
                "It's from the office, they're testing it.",
                false,
            ),
        ];
        let scene = Scene {
            left_by_model: &[],
            product: false,
            busy: false,
            remark: true,
            prints: Prints::AtVerdict,
        };
        assert!(remark_scene(scene, &lines)[2].is_some());
    }

    /// #4175: in a busy room with `PAI_NAME_OR_FOLLOW_UP`, "That lamp is
    /// cute." held 9 s after the lamp's words to the owner and the
    /// colleagues' lines held after it each renew the follow-up's 8 s, so
    /// the owner's next line goes on, whenever the prints come.
    #[test]
    fn with_remarks_held_the_owners_line_after_held_colleagues_goes_on_in_a_busy_room() {
        let _one = crate::provider_worker::tests::one_thread();
        for prints in [Prints::None, Prints::AtVerdict, Prints::Late] {
            let scene = Scene {
                left_by_model: &[],
                product: false,
                busy: true,
                remark: true,
                prints,
            };
            let held = remark_scene(scene, &remark_scene_lines(9_000));
            assert_eq!(
                held[3],
                Some(crate::remark_about_it::HELD),
                "{prints:?}: d09"
            );
            assert_eq!(held[7], None, "{prints:?}: c04");
        }
    }

    /// #4175: the room keeps every request held by the lamp's rule until it
    /// is closed, so a held line judged before the one held before it is
    /// closed leaves neither counted as talk past the lamp.
    #[test]
    fn two_held_lines_closed_after_both_verdicts_are_no_talk_past_the_lamp() {
        use crate::attention::Verdict;
        let hold = Some(Verdict::Hold(crate::attention::NOT_SPOKEN_TO));
        let mut room = crate::room_told::RoomTold::new();
        room.count_only_talk(true);
        room.spoke(10, 1_000_000);
        room.judged(11, hold, false);
        room.judged(12, hold, false);
        room.unanswered(11, 2_000_000);
        room.unanswered(12, 3_000_000);
        assert_eq!(room.left_alone_since_spoke(), 0, "d11 and d12");
        // Three so, as d09, d11 and d12 could be: talk past the lamp.
        room.spoke(20, 4_000_000);
        for request in 21..=23 {
            room.judged(request, hold, false);
        }
        for request in 21..=23 {
            room.unanswered(request, 5_000_000);
        }
        assert!(!room.talked_past_the_lamp(), "three held lines");
    }

    /// #4175 on the product unit of 8652 (lamp-4ace's busy_day check on
    /// 2026-10-28), at the scene's timings, colleagues 1.5 s to 20 s after
    /// the lamp's words to c03, in a room the talk before it made busy (three
    /// lines the model left alone): with `PAI_REMARK_ABOUT_IT` the remark
    /// is held and the owner's c04 to c06 are still answered, as without it.
    #[test]
    fn on_the_product_unit_the_owners_lines_after_a_held_remark_are_answered() {
        let _one = crate::provider_worker::tests::one_thread();
        let mut wrong = Vec::new();
        // At 37 s the busy room ends (a minute after the lamp's first
        // answer since the talk, `PAI_BUSY_ENDS_SOONER`) between d09 and
        // d10, as longer answers would have it; d11 and d12 let out and
        // left alone by the model, or answered.
        // With d11 and d12 left alone by the model the owner's lines are
        // held as talk past the lamp with the switch off too: the switch
        // only must not make them worse.
        for (gap, left_by_model) in [
            (1_500, &[][..]),
            (9_000, &[][..]),
            (16_000, &[][..]),
            (20_000, &[][..]),
            (37_000, &[][..]),
            (37_000, &[106, 107][..]),
        ] {
            let [off, on] = [false, true].map(|remark| {
                let scene = Scene {
                    left_by_model,
                    product: true,
                    busy: true,
                    remark,
                    prints: Prints::None,
                };
                remark_scene(scene, &remark_scene_lines(gap))
            });
            let answered = left_by_model.is_empty();
            if on[7..] != off[7..] || (answered && on[7..] != [None, None, None]) {
                wrong.push(format!(
                    "gap {gap}, left {left_by_model:?}: off {off:?}, on {on:?}"
                ));
            }
            if gap >= 16_000 && on[3] != Some(crate::remark_about_it::HELD) {
                wrong.push(format!("gap {gap}: d09 not held as a remark: {on:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// #4175: held lines keep the person's conversation only for
    /// `HELD_KEEPS_FOR` after the lamp's own words, however many come: a
    /// colleague's line held every 25 s renews nothing past it, and the
    /// owner's line after two minutes is held (the Reviewer-lead's P2 on
    /// #4534).
    #[test]
    fn with_remarks_held_lines_keep_the_conversation_no_longer_than_their_bound() {
        let _one = crate::provider_worker::tests::one_thread();
        let scene = Scene {
            left_by_model: &[],
            product: false,
            busy: true,
            remark: true,
            prints: Prints::AtVerdict,
        };
        let held = remark_scene(
            scene,
            &[
                (
                    0,
                    3_000,
                    1,
                    "Lamp, I have not been sleeping well lately.",
                    false,
                ),
                (
                    8_500,
                    2_500,
                    1,
                    "I keep waking up at three every night.",
                    false,
                ),
                (20_000, 1_500, -1, "That lamp is cute.", true),
                (
                    45_000,
                    3_000,
                    -1,
                    "It's from the office, they're testing it.",
                    false,
                ),
                (
                    70_000,
                    3_000,
                    -1,
                    "They said it learns how people talk.",
                    false,
                ),
                (
                    95_000,
                    3_000,
                    -1,
                    "I still think it looks like a mushroom.",
                    false,
                ),
                (
                    120_000,
                    3_000,
                    -1,
                    "Maybe it is a mushroom after all.",
                    false,
                ),
                (
                    135_000,
                    2_500,
                    1,
                    "Any tips to sleep better tonight?",
                    false,
                ),
            ],
        );
        assert_eq!(held[2], Some(crate::remark_about_it::HELD), "{held:?}");
        assert!(held[3..7].iter().all(Option::is_some), "{held:?}");
        assert!(held[7].is_some(), "the owner, past the bound: {held:?}");
    }

    /// #4534: held remarks must not renew conversation across privacy.
    #[test]
    fn privacy_change_ends_a_held_remarks_conversation_renewal() {
        let _one = crate::provider_worker::tests::one_thread();
        for privacy_before in [None, Some(103)] {
            let held = remark_scene_with_privacy(
                Scene {
                    left_by_model: &[],
                    product: true,
                    busy: true,
                    remark: true,
                    prints: Prints::None,
                },
                &[
                    (
                        0,
                        3_000,
                        1,
                        "Lamp, I have not been sleeping well lately.",
                        false,
                    ),
                    (40_000, 1_500, -1, "That lamp is cute.", true),
                    (75_000, 2_500, 1, "Any tips to sleep better tonight?", false),
                ],
                privacy_before,
            );
            assert_eq!(held[0], None, "{held:?}");
            assert_eq!(held[1], Some(crate::remark_about_it::HELD), "{held:?}");
            assert_eq!(held[2].is_some(), privacy_before.is_some(), "{held:?}");
        }
    }

    /// #4175: with a colleague's print come late, the owner's reply to
    /// that colleague, a statement, is held as without the switch; only a
    /// line asking the lamp goes on past the late print (Thirteen's P2 on
    /// #4534).
    #[test]
    fn with_remarks_held_a_reply_to_a_colleague_after_a_late_print_is_held() {
        let _one = crate::provider_worker::tests::one_thread();
        for busy in [false, true] {
            let scene = Scene {
                left_by_model: &[],
                product: false,
                busy,
                remark: true,
                prints: Prints::Late,
            };
            let held = remark_scene(
                scene,
                &[
                    (0, 3_000, 1, "Lamp, what is the weather like today?", false),
                    (8_500, 2_500, -1, "Are you coming to lunch with us?", false),
                    (16_000, 2_000, 1, "Yes, give me five minutes.", false),
                ],
            );
            assert!(held[2].is_some(), "busy {busy}: {held:?}");
        }
    }

    /// #4175: on the product unit, with no voice print, the owner's own
    /// line right after a held remark that asks the lamp something goes
    /// on; a statement there is held as the remark's talk going on (the
    /// Reviewer-lead's P2 on #4534).
    #[test]
    fn on_the_product_unit_a_line_that_asks_after_a_held_remark_goes_on() {
        let _one = crate::provider_worker::tests::one_thread();
        let lines = |after: &'static str| {
            let mut lines = remark_scene_lines(16_000);
            lines[4].3 = after;
            lines
        };
        for (after, held_after) in [
            ("Anyway, set a timer for ten minutes.", false),
            ("It's from the office, they're testing it.", true),
        ] {
            let scene = Scene {
                left_by_model: &[],
                product: true,
                busy: true,
                remark: true,
                prints: Prints::None,
            };
            let held = remark_scene(scene, &lines(after));
            assert_eq!(
                held[3],
                Some(crate::remark_about_it::HELD),
                "{after}: {held:?}"
            );
            assert_eq!(held[4].is_some(), held_after, "{after}: {held:?}");
            assert_eq!(held[7..], [None, None, None], "{after}: {held:?}");
        }
    }

    /// #4175 end to end on this route, c01 to c06 at their rough timings,
    /// with the colleagues 9 s after the lamp's words to c03 and each
    /// print back only after its verdict, in a busy room: the remark and
    /// the line after it are held, the owner's c04 to c06 answered. In a
    /// room not known busy the remark rule doesn't hold the remark.
    #[test]
    fn with_remarks_held_the_owners_conversation_outlives_the_colleagues_talk() {
        let _one = crate::provider_worker::tests::one_thread();
        let scene = Scene {
            left_by_model: &[],
            product: false,
            busy: true,
            remark: true,
            prints: Prints::Late,
        };
        let held = remark_scene(scene, &remark_scene_lines(9_000));
        // d11 and d12, prints late and no sign of their own, are let out
        // as the conversation going on, as without the switch.
        let let_out: Vec<bool> = held[..5]
            .iter()
            .chain(&held[7..])
            .map(Option::is_none)
            .collect();
        assert_eq!(
            let_out,
            [true, true, true, false, false, true, true, true],
            "{held:?}"
        );
    }

    /// With `PAI_NAME_SECOND_SIGN=on`, the name heard only in the
    /// room's sound counts with a second sign: a face turned to the lamp,
    /// said close to it, or its words calling it; at any score, the plain
    /// hearing's 0.999 too. Quiet room and busy room.
    #[test]
    fn with_a_second_sign_asked_a_name_heard_in_the_rooms_sound_counts_with_one() {
        use crate::room_told::Room;
        let named = mid_line;
        let plain = "What is on my calendar today?";
        for room in [Room::Quiet, Room::Busy] {
            let judged = |turned, near, heard, score| {
                room_name_heeding(true).judge(
                    896,
                    (10_000_000, 11_500_000),
                    heard,
                    room_name_signs(room, false, turned, near, named(score)),
                )
            };
            assert_eq!(
                judged(Some(true), false, plain, 0.95),
                None,
                "{room:?}: turned"
            );
            assert_eq!(judged(None, true, plain, 0.95), None, "{room:?}: near");
            assert_eq!(
                judged(None, false, "Hey Lamp, what is on my calendar today?", 0.95),
                None,
                "{room:?}: called in its words"
            );
            assert!(
                judged(Some(false), false, plain, 0.95).is_some(),
                "{room:?}"
            );
            assert!(
                judged(None, false, plain, 0.999).is_some(),
                "{room:?}: plainly"
            );
            assert_eq!(judged(Some(true), false, plain, 0.999), None, "{room:?}");
        }
    }

    /// `PAI_NAME_STAYS_IN_ITS_LINE=on`, the busy scene on lamp-4ace on
    /// 2026-10-26 at 06:21 (build 6919) with the product's second sign: a
    /// hearing at 0.92 that began at 11.0 s in "Can you pass me the
    /// charger? The white one." (9.2 s to 11.7 s), which has no name in it,
    /// played "Here you go. Is your phone dying again?" begun at 12.4 s. It
    /// came late, among the next line's signs, as on 4ace, or in time, among
    /// its own. With the switch the next line is held either way, and a line
    /// with its own hearing as it begins is played.
    #[test]
    fn a_name_heard_in_the_line_before_does_not_play_the_next() {
        use crate::room_told::Room;
        let charger = (9_200_000, 11_700_000);
        let phone = (12_400_000, 14_000_000);
        let desk = "Can you pass me the charger? The white one.";
        let hearing = |here: bool| {
            if here {
                vec![(11_000_000, 0.92)]
            } else {
                Vec::new()
            }
        };
        for late in [true, false] {
            let judged = |stays: bool| {
                let mut heeding = room_name_heeding(true);
                if stays {
                    heeding.keeping_the_name_in_its_line();
                }
                heeding.heed_signs(
                    45,
                    charger,
                    desk,
                    room_name_signs(Room::Busy, false, None, false, hearing(!late)),
                );
                heeding.heed_signs(
                    46,
                    phone,
                    "Here you go. Is your phone dying again?",
                    room_name_signs(Room::Busy, false, None, false, hearing(late)),
                )
            };
            assert_eq!(judged(false), None, "off, late {late}: played, as on 4ace");
            assert!(judged(true).is_some(), "late {late}");
        }
        let mut heeding = room_name_heeding(true);
        heeding.keeping_the_name_in_its_line();
        heeding.heed_signs(
            45,
            charger,
            desk,
            room_name_signs(Room::Busy, false, None, false, Vec::new()),
        );
        assert_eq!(
            heeding.heed_signs(
                46,
                phone,
                "Lamp, is my phone dying?",
                room_name_signs(Room::Busy, false, None, false, vec![(12_500_000, 0.95)]),
            ),
            None
        );
    }

    /// Reviewer-two's P2 on `2110d04a9`: a 0.999 hearing that began 2.9 s
    /// into a first line (0 to 3.0 s), come only with the third (3.7 to
    /// 4.8 s), after the short second (3.1 to 3.6 s) was judged, stays with
    /// the first: the third line is held. Off, it is played on it.
    #[test]
    fn a_hearing_come_two_lines_late_stays_with_its_line() {
        use crate::room_told::Room;
        let signs = |names| room_name_signs(Room::Busy, false, None, false, names);
        for stays in [false, true] {
            let mut heeding = room_name_heeding(true);
            if stays {
                heeding.keeping_the_name_in_its_line();
            }
            heeding.heed_signs(
                1,
                (10_000_000, 13_000_000),
                "I think the oven is still on, by the way.",
                signs(Vec::new()),
            );
            heeding.heed_signs(2, (13_100_000, 13_600_000), "Yes.", signs(Vec::new()));
            let third = heeding.heed_signs(
                3,
                (13_700_000, 14_800_000),
                "What time is it?",
                signs(vec![(12_900_000, 0.999)]),
            );
            assert_eq!(third.is_some(), stays, "the third line, stays {stays}");
        }
        // The reviewer-lead's P3 on `db3bc2d59`: the third line going on from
        // the second (cut by the lamp) still leaves out the first line's
        // hearing; off, it is played on it.
        for stays in [false, true] {
            let mut heeding = room_name_heeding(true);
            if stays {
                heeding.keeping_the_name_in_its_line();
            }
            heeding.heed_signs(
                1,
                (10_000_000, 13_000_000),
                "I think the oven is still on, by the way.",
                signs(Vec::new()),
            );
            heeding.heed_signs(2, (13_100_000, 13_600_000), "Yes, and", signs(Vec::new()));
            let going_on = heeding.heed_signs(
                3,
                (13_700_000, 14_800_000),
                "Yes, and what time is it?",
                super::Signs {
                    continues_from: Some(2),
                    ..signs(vec![(12_900_000, 0.999)])
                },
            );
            assert_eq!(going_on.is_some(), stays, "going on, stays {stays}");
        }
    }

    /// The readers' P2s on `da9a597de`, through `heed_signs` with the
    /// product's second sign in a busy room and the switch on. The
    /// reviewer-lead's: "Lamp." written "Ramp.", its hearing at its start
    /// and come late, then "What time is it?" 0.7 s after: the call goes
    /// on, and the question is played. Reviewer-two's: a 0.999 hearing
    /// mid-way through a first line, in time, stays with it; the short line
    /// after it and the third, with no hearing of their own, are both held.
    /// Off, the second line is played on it (the control).
    #[test]
    fn a_call_at_a_lines_start_goes_on_and_a_kept_hearing_is_used_up() {
        use crate::room_told::Room;
        let signs = |names| room_name_signs(Room::Busy, false, None, false, names);
        let mut heeding = room_name_heeding(true);
        heeding.keeping_the_name_in_its_line();
        heeding.heed_signs(1, (10_000_000, 10_600_000), "Ramp.", signs(Vec::new()));
        assert_eq!(
            heeding.heed_signs(
                2,
                (11_300_000, 12_300_000),
                "What time is it?",
                signs(vec![(10_300_000, 0.95)]),
            ),
            None,
            "a call at its start goes on"
        );
        for stays in [false, true] {
            let mut heeding = room_name_heeding(true);
            if stays {
                heeding.keeping_the_name_in_its_line();
            }
            heeding.heed_signs(
                1,
                (10_000_000, 13_000_000),
                "I think the oven is still on, by the way.",
                signs(vec![(12_900_000, 0.999)]),
            );
            // Four words: since #7891 (fault 1) a line of one or two words,
            // not a question, with no name in its words ("Yes.") is never
            // answered on a name heard only in the sound, whatever this
            // switch, so the control needs a longer one
            // (`a_short_line_after_a_hearing_in_the_line_before_is_held_either_way`).
            let second = heeding.heed_signs(
                2,
                (13_100_000, 13_600_000),
                "Yes, go ahead please.",
                signs(Vec::new()),
            );
            assert_eq!(second.is_some(), stays, "the second line, stays {stays}");
            if stays {
                assert!(
                    heeding
                        .heed_signs(
                            3,
                            (13_700_000, 14_500_000),
                            "What time is it?",
                            signs(Vec::new())
                        )
                        .is_some(),
                    "the third line"
                );
            }
        }
    }

    /// #7891 (fault 1), V2's case 1: the lamp's own question open, the
    /// person's bare "Yes." with the name heard in the room's sound at its
    /// start is answered, `PAI_NAME_SECOND_SIGN` on or off, in a
    /// conversation's window or out of it, a quiet room or a busy one: an
    /// answer to the lamp is never a short line dropped as meeting talk.
    #[test]
    fn a_bare_yes_to_the_lamps_own_question_keeps_a_name_heard_in_the_sound() {
        use crate::room_told::Room;
        for on in [false, true] {
            for going_on in [false, true] {
                for room in [Room::Quiet, Room::Busy] {
                    let signs = super::Signs {
                        lamp_asked: true,
                        ..room_name_signs(room, going_on, None, false, vec![(10_200_000, 0.97)])
                    };
                    assert_eq!(
                        room_name_heeding(on).judge(7, (10_000_000, 10_600_000), "Yes.", signs),
                        None,
                        "second sign {on}, going on {going_on}, {room:?}"
                    );
                }
            }
        }
    }

    /// #7891 (fault 1), V2's cases 2 and 3: "Yes." after a line whose 0.999
    /// hearing came at its end (12.9 s of 10 s to 13 s) is held in a busy
    /// room with `PAI_NAME_STAYS_IN_ITS_LINE` on or off: on, the hearing
    /// stays with its line; off, it reaches "Yes." at its start, but a line
    /// of one or two words, not a question, with no name in its words, is
    /// not answered on a name heard only in the sound. It is case 2, not an
    /// answer to the lamp: a busy room, no conversation going on, and the
    /// lamp asked nothing (`lamp_asked` false), so the line before was
    /// someone's remark to the room, not the lamp's question.
    #[test]
    fn a_short_line_after_a_hearing_in_the_line_before_is_held_either_way() {
        use crate::room_told::Room;
        let signs = |names| room_name_signs(Room::Busy, false, None, false, names);
        for stays in [false, true] {
            let mut heeding = room_name_heeding(true);
            if stays {
                heeding.keeping_the_name_in_its_line();
            }
            heeding.heed_signs(
                1,
                (10_000_000, 13_000_000),
                "I think the oven is still on, by the way.",
                signs(vec![(12_900_000, 0.999)]),
            );
            assert!(
                heeding
                    .heed_signs(2, (13_100_000, 13_600_000), "Yes.", signs(Vec::new()))
                    .is_some(),
                "stays {stays}"
            );
        }
    }

    /// A hearing of the name mid-line in a line said from 10 s to 11.5 s,
    /// past [`crate::attention::NAME_AT_THE_START_US`]: a word heard as the
    /// lamp's name in passing.
    fn mid_line(score: f32) -> Vec<(u64, f32)> {
        vec![(11_400_000, score)]
    }

    /// b0333 and b0413 on lamp-4ace on 2026-10-21 (the first builder at
    /// 03:54 on #1722): "Hey Lamp, good morning!", heard at 1.000 with
    /// `began_ms_ago=480`, its words written "Mainland. Good morning.",
    /// nobody turned to the lamp and nothing close, was dropped by
    /// `PAI_NAME_SECOND_SIGN=on` and the day lines after it lost. A
    /// hearing that began within [`crate::attention::NAME_AT_THE_START_US`]
    /// of the line's sound is a call, so it is played: b0802's, about
    /// 1.06 s in, as `pai-name` dates a hearing from when its score
    /// reached the bar, as the name ends (the first builder at 09:12 on
    /// #1722). One a moment later is dropped as before. Quiet room and
    /// busy room.
    #[test]
    fn with_a_second_sign_asked_the_name_at_a_lines_start_counts() {
        use crate::attention::NAME_AT_THE_START_US;
        use crate::room_told::Room;
        let line = (10_000_000, 11_500_000);
        for room in [Room::Quiet, Room::Busy] {
            let judged = |at: u64| {
                room_name_heeding(true).judge(
                    896,
                    line,
                    "Mainland. Good morning.",
                    room_name_signs(room, false, None, false, vec![(at, 1.0)]),
                )
            };
            assert_eq!(judged(line.0 + 1_060_000), None, "{room:?}: b0802");
            assert_eq!(judged(line.0 + NAME_AT_THE_START_US), None, "{room:?}");
            assert!(
                judged(line.0 + NAME_AT_THE_START_US + 1).is_some(),
                "{room:?}"
            );
            // Heard just before the line's sound began: at its start too.
            assert_eq!(judged(line.0 - 300_000), None, "{room:?}");
        }
    }

    /// #7891 (lamp-74ff, 19 Nov, a meeting): "Yeah." (request 29, a 15 s
    /// line, the name heard at 0.939 3.25 s in, "the name said close to
    /// it", in a busy room) and "Okay." (request 4, heard at 0.973 at the
    /// line's start, the room not known) were answered on the name heard
    /// only in the room's sound. With `PAI_NAME_SECOND_SIGN=on`, a line of
    /// one or two words, not a question, whose words carry nothing written
    /// for the name, is not answered on that hearing, whatever its second
    /// sign. A line whose words carry the name, even misheard, a question,
    /// a longer line, or one in an open window, is judged as before: the
    /// first builder's "Lamp?", "Hey Lamp." and "Hey, Lynn", #7834's "Lamp,
    /// put it back.", and a named question inside a busy room.
    ///
    /// A face turned to the lamp is its own reason to answer, apart from
    /// the name: out of a busy room it lets a line out with no name at all
    /// (`Attention::face_shows`), so a short line said to a turned face is
    /// still dropped as a name but answered on the face, and held in a busy
    /// room by `busy_bar`. Holding meeting talk said facing the lamp is
    /// #7891's faults 2-3 (#7908), not this rule.
    #[test]
    fn with_a_second_sign_asked_a_short_line_without_the_name_is_not_answered_on_its_sound() {
        use crate::room_told::Room;
        let judged = |room, going_on, turned, near, heard, (line, at, score)| {
            room_name_heeding(true).judge(
                29,
                line,
                heard,
                room_name_signs(room, going_on, turned, near, vec![(at, score)]),
            )
        };
        // Said close to the lamp to a face turned to it: whether the name
        // was dropped too.
        let faced = |room, heard, (line, at, score)| {
            let mut heeding = room_name_heeding(true);
            let verdict = heeding.judge(
                29,
                line,
                heard,
                room_name_signs(room, false, Some(true), true, vec![(at, score)]),
            );
            (verdict, heeding.attention.name_dropped_as_short())
        };
        // Request 29: a 15 s line, the hearing 3253 ms into it.
        let yeah = ((10_000_000, 25_000_000), 13_253_000, 0.939);
        assert!(
            judged(Room::Busy, false, None, true, "Yeah.", yeah).is_some(),
            "request 29"
        );
        // Request 4: a 3 s line, the hearing at its start.
        let start = ((10_000_000, 13_000_000), 10_200_000, 0.973);
        for room in [Room::Unknown, Room::Quiet, Room::Busy] {
            assert!(
                judged(room, false, None, false, "Okay.", start).is_some(),
                "{room:?}: request 4"
            );
            for meeting in ["Sure.", "Thanks.", "Okay, sure."] {
                assert!(
                    judged(room, false, None, true, meeting, start).is_some(),
                    "{room:?}: {meeting}"
                );
                let (verdict, dropped) = faced(room, meeting, start);
                assert!(dropped, "{room:?}: {meeting}, faced");
                assert_eq!(
                    verdict.is_some(),
                    room == Room::Busy,
                    "{room:?}: {meeting}, faced"
                );
            }
            for call in [
                "Lamp?",
                "Hey Lamp.",
                "Hey, Lynn.",
                "Lamp, put it back.",
                "Okay?",
            ] {
                assert_eq!(
                    judged(room, false, None, false, call, start),
                    None,
                    "{room:?}: {call}"
                );
            }
        }
        // The real call at 10:56:45, heard at 1.000 in a busy room.
        let call = ((10_000_000, 13_000_000), 10_478_000, 1.0);
        assert_eq!(
            judged(
                Room::Busy,
                false,
                Some(true),
                true,
                "Hey, Lamp. What is one plus one?",
                call
            ),
            None,
            "a named question in a busy room"
        );
        // In an open window the name is weighed as before.
        assert_eq!(
            judged(Room::Quiet, true, None, false, "Okay.", start),
            None,
            "in the window"
        );
    }

    /// #8092 (lamp-74ff, build 14967, 20 Nov, a meeting): request 4, a 21 s
    /// line, its hearing 15194 ms in, let out by "the name said close to
    /// it" alone, the room microphone's rise read anywhere in the line.
    /// Through `judge`, with `PAI_NAME_SIGN_TIED=on`: closeness counts for
    /// the hearing only when the rise came while it was said (from 1.5 s
    /// before its hearing began to 0.3 s after) and the hearing reached
    /// `attention::NEAR_SCORE`; a simulated veto excludes the hearing. Off, as on 14967.
    #[test]
    fn with_the_sign_tied_closeness_counts_only_at_a_sure_hearing() {
        use crate::room_told::Room;
        let line = (10_000_000, 31_000_000);
        let at = 25_194_000;
        let judged = |tied: bool, rise_at: u64, score: f32, ruled: bool| {
            let mut heeding = room_name_heeding(true);
            heeding.attention.tie_the_second_sign(tied);
            if ruled {
                heeding.attention.near_not_the_name(4, 0.86);
            }
            heeding.levels = Some(std::sync::Arc::new(std::sync::Mutex::new(
                std::collections::VecDeque::from([(rise_at, 40.0)]),
            )));
            heeding.judge(
                4,
                line,
                "What time is it?",
                room_name_signs(Room::Busy, false, None, true, vec![(at, score)]),
            )
        };
        assert!(judged(true, 12_000_000, 0.97, false).is_some(), "far rise");
        assert_eq!(judged(false, 12_000_000, 0.97, false), None, "off");
        assert_eq!(judged(true, 25_000_000, 0.97, false), None, "at it");
        assert!(judged(true, 25_000_000, 0.93, false).is_some(), "unsure");
        assert!(judged(true, 25_000_000, 0.97, true).is_some(), "ruled");
        assert_eq!(judged(false, 25_000_000, 0.97, true), None, "ruled, off");
    }

    /// #4226, `PAI_NAME_START_USUAL=on`: a line whose sound began 0.3 s
    /// before its usual start by the soft start's lead, the name heard
    /// 1.5 s into its sound (1.2 s from its usual start), is a call at its
    /// start, played; without the switch it is dropped, as before. With no
    /// lead the switch changes nothing. And with `PAI_NAME_STAYS_IN_ITS_LINE`
    /// a hearing so placed in the line before is that line's call, and goes
    /// on to the line after it.
    #[test]
    fn with_the_usual_start_a_soft_lead_keeps_the_name_at_a_lines_start() {
        use crate::attention::NAME_AT_THE_START_US;
        use crate::room_told::Room;
        let line = (10_000_000, 11_800_000);
        let lead = 300_000;
        for room in [Room::Quiet, Room::Busy] {
            let judged = |usual: bool, lead: u64, at: u64| {
                let mut heeding = room_name_heeding(true);
                heeding.attention.date_the_start_from_the_usual_start(usual);
                heeding.judge(
                    4_226,
                    line,
                    "Mainland. I want to cook something new.",
                    super::Signs {
                        soft_lead_us: lead,
                        ..room_name_signs(room, false, None, false, vec![(at, 1.0)])
                    },
                )
            };
            let at = line.0 + 1_500_000;
            assert_eq!(judged(true, lead, at), None, "{room:?}: on");
            assert!(judged(false, lead, at).is_some(), "{room:?}: off");
            let bound = line.0 + lead + NAME_AT_THE_START_US;
            assert_eq!(judged(true, lead, bound), None, "{room:?}");
            assert!(judged(true, lead, bound + 1).is_some(), "{room:?}");
            for at in [
                line.0 + NAME_AT_THE_START_US,
                line.0 + NAME_AT_THE_START_US + 1,
                at,
            ] {
                assert_eq!(
                    judged(true, 0, at).is_some(),
                    judged(false, 0, at).is_some(),
                    "{room:?}: no lead, {at}"
                );
            }
        }
        // The line before's call goes on with its usual start: "Ramp." with
        // a 0.3 s lead, its hearing 1.5 s into its sound and come late, then
        // "What time is it?" 0.2 s after it.
        for usual in [false, true] {
            let signs = |names, lead| super::Signs {
                soft_lead_us: lead,
                ..room_name_signs(Room::Busy, false, None, false, names)
            };
            let mut heeding = room_name_heeding(true);
            heeding.keeping_the_name_in_its_line();
            heeding.attention.date_the_start_from_the_usual_start(usual);
            heeding.heed_signs(
                1,
                (10_000_000, 11_800_000),
                "Ramp.",
                signs(Vec::new(), lead),
            );
            let second = heeding.heed_signs(
                2,
                (12_000_000, 13_000_000),
                "What time is it?",
                signs(vec![(11_500_000, 0.95)], 0),
            );
            assert_eq!(second.is_none(), usual, "usual start {usual}");
        }
    }

    /// #829 scene 2, "the lamp named in passing" (the first builder's
    /// `twopeople829.sh`, 15 October), in a busy room: each "lamp" comes a
    /// few words into its line, so a hearing of it begins past
    /// [`crate::attention::NAME_AT_THE_START_US`] and, with
    /// `PAI_NAME_SECOND_SIGN=on`, is dropped: none of the three is
    /// answered. Their words were played, not measured: at the office's
    /// rate, about 0.3 s a word after a 0.25 s pre-roll, "Yes," with its
    /// comma 0.45 s; `pai-name`'s hearing begins as "lamp" ends and about
    /// 0.26 s after, as b0802's "Hey Lamp" did. Without the switch, a
    /// hearing lets each out.
    #[test]
    fn with_a_second_sign_asked_the_lamp_named_in_passing_stays_dropped() {
        use crate::room_told::Room;
        let began = 10_000_000;
        for (line, into) in [
            (
                "Did you see the lamp turn its head this morning?",
                250_000 + 5 * 300_000 + 260_000,
            ),
            (
                "Yes, the lamp looked at me when I came in.",
                250_000 + 450_000 + 2 * 300_000 + 260_000,
            ),
            (
                "I left the lamp on in the kitchen yesterday.",
                250_000 + 4 * 300_000 + 260_000,
            ),
        ] {
            assert!(into > crate::attention::NAME_AT_THE_START_US, "{line}");
            for on in [false, true] {
                let held = room_name_heeding(on).judge(
                    896,
                    (began, began + 3_000_000),
                    line,
                    room_name_signs(Room::Busy, false, None, false, vec![(began + into, 0.97)]),
                );
                assert_eq!(held.is_some(), on, "{on}: {line}");
            }
        }
    }

    /// The first builder at 09:12 on #1722 (b0802): `pai-name` says a
    /// hearing once its score falls, up to `LONGEST` (0.8 s) after it began,
    /// and the rule dates it from when it began (`signs`: the message's
    /// time less its `ago_ms`), never from when it was said. A name whose
    /// hearing began as the line's sound did, said 0.8 s later, is the name
    /// at the line's start and played; one whose hearing began 1.5 s in is
    /// held. Busy room. On the real clock, about a tenth of a second.
    #[test]
    fn with_a_second_sign_asked_a_name_said_late_is_dated_from_when_it_began() {
        use pai_msgs::NameHeard;
        // A short root: a Unix socket's address holds 103 bytes.
        let root = std::path::PathBuf::from(format!("/tmp/lnb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut name = bus
            .publisher_declared(NameHeard::TOPIC, &NameHeard::declaration(), "name")
            .unwrap();
        for (into, held) in [(0, false), (1_500_000, true)] {
            let mut heeding = super::Heeding::new(true, true, Some(&root), None);
            heeding.attention.speak_when_spoken_to(true);
            heeding.attention.ask_a_second_sign_of_the_name(true);
            let said = monotonic_us();
            let ago_ms = 800;
            name.publish_json(said, &NameHeard { score: 1.0, ago_ms })
                .unwrap();
            std::thread::sleep(Duration::from_millis(50));
            let line = (said - u64::from(ago_ms) * 1_000 - into, monotonic_us());
            let names = heeding.signs(896, line).names;
            assert_eq!(names.len(), 1, "{into}");
            let verdict = heeding.judge(
                896,
                line,
                "Mainland. Good morning.",
                room_name_signs(crate::room_told::Room::Busy, false, None, false, names),
            );
            assert_eq!(verdict.is_some(), held, "{into}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// #3945, `PAI_NAME_SAID_TO_A_PERSON=on` beside
    /// `PAI_NAME_SECOND_SIGN=on`: "Ma'am, could you pass me the salt
    /// please?", said to a person and heard as the lamp's name at 0.996 at
    /// the line's start, nobody turned and nothing going on, is held, in a
    /// quiet room and a busy one, as "Sir, …" and "Honey, …" are. A face
    /// turned to the lamp, a conversation going on, or the switch off let
    /// it out; #3923's lines, a start hearing on any other first word, and
    /// "Man, …" (its words call the lamp) are still answered.
    #[test]
    fn with_said_to_a_person_a_start_hearing_on_maam_is_held() {
        use crate::room_told::Room;
        let line = (10_000_000, 12_500_000);
        let start = vec![(line.0 + 200_000, 0.996)];
        let judged = |on: bool, room: Room, going_on: bool, turned: Option<bool>, text: &str| {
            let mut heeding = room_name_heeding(true);
            heeding.attention.hold_a_start_said_to_a_person(on);
            heeding
                .judge(
                    896,
                    line,
                    text,
                    room_name_signs(room, going_on, turned, false, start.clone()),
                )
                .is_some()
        };
        let maam = "Ma'am, could you pass me the salt please?";
        for room in [Room::Quiet, Room::Busy] {
            for text in [
                maam,
                "Sir, could you pass me the salt please?",
                "Honey, could you pass me the salt please?",
            ] {
                assert!(judged(true, room, false, None, text), "{room:?}: {text}");
            }
            assert!(!judged(false, room, false, None, maam), "{room:?}: off");
            assert!(!judged(true, room, true, None, maam), "{room:?}: going on");
            for text in [
                "Lamp, what time is it in London?",
                "1. How are you today?",
                "Blake, what time is it in London?",
                "Man, what time is it in London?",
            ] {
                assert!(!judged(true, room, false, None, text), "{room:?}: {text}");
            }
        }
        assert!(
            !judged(true, Room::Quiet, false, Some(true), maam),
            "turned"
        );
    }

    /// The rule with `--spoken-to`, strict, and the eyes and the voice's
    /// closeness read; the switch when `on`.
    fn room_name_heeding(on: bool) -> super::Heeding {
        let mut heeding = super::Heeding::new(true, true, None, None);
        heeding.attention.speak_when_spoken_to(true);
        heeding.attention.ask_a_second_sign_of_the_name(on);
        heeding
    }

    fn room_name_signs(
        room: crate::room_told::Room,
        going_on: bool,
        turned: Option<bool>,
        near: bool,
        names: Vec<(u64, f32)>,
    ) -> super::Signs {
        super::Signs {
            room,
            going_on,
            lamp_asked: false,
            turned,
            names,
            near,
            continues_from: None,
            soft_lead_us: 0,
        }
    }

    /// #2191, `PAI_NAMED_ALWAYS=on`: in a busy room a line that begins
    /// with the lamp's name (heard in its sound, as on the production floor
    /// at 0.976 to 0.978, or in its words, as on lamp-52e6 with no hearing
    /// at all), said to a face turned to the lamp, is answered: not held.
    /// With no face
    /// turned to the lamp (only one in view, or none), with the name heard
    /// late in the line, or with no name, it is judged as before; and
    /// without the switch, nothing changes.
    #[test]
    fn with_named_always_a_line_begun_with_the_name_to_a_face_is_answered_in_a_busy_room() {
        let at_start = vec![(1_000_200_000, 0.977)];
        let late = vec![(1_002_000_000, 0.977)];
        let judged = named_always_judged;
        let plain = "turn the light on please.";
        // Someone turned to the lamp, no question: the busy room's bar held
        // it before.
        assert_eq!(
            judged(false, Some(true), at_start.clone(), plain),
            Some(super::BUSY_TURNED)
        );
        assert_eq!(judged(true, Some(true), at_start.clone(), plain), None);
        // Its words open with the name, nothing heard in the sound.
        let words = "Hey Lamp, turn the light on.";
        assert_eq!(judged(true, Some(true), vec![], words), None);
        // No face turned to the lamp (a face in view not judged turned, or
        // turned away, or none): as before.
        for turned in [None, Some(false)] {
            assert_eq!(
                judged(true, turned, at_start.clone(), plain),
                judged(false, turned, at_start.clone(), plain),
                "{turned:?}"
            );
        }
        // The name heard two seconds into the line, or not at all: someone
        // turned to the lamp is held by the busy room's bar as before.
        assert_eq!(
            judged(true, Some(true), late, plain),
            Some(super::BUSY_TURNED)
        );
        assert_eq!(
            judged(true, Some(true), vec![], "Pass me the stapler."),
            Some(super::BUSY_TURNED)
        );
    }

    /// The reviewer's P2 on #2210: office talk that opens with a word like
    /// the name ("Man", "Plan" and "Mom" are no call, nor "Lamp" or "Lamb"
    /// not set off as one), said with nobody turned to the lamp or with
    /// someone turned to it, is no call, so the switch never
    /// lifts a hold for it: it is judged as without the switch.
    #[test]
    fn with_named_always_office_talk_that_opens_like_the_name_is_not_named() {
        for heard in [
            "Man, that meeting ran long.",
            "Plan the sprint for tomorrow.",
            "Mom, can you pick me up?",
            "Lamp is broken, can you fix it?",
            "Lamb for dinner tonight?",
        ] {
            assert!(!crate::attention::begins_with_the_name(heard), "{heard}");
            for turned in [None, Some(true)] {
                assert_eq!(
                    named_always_judged(true, turned, vec![], heard),
                    named_always_judged(false, turned, vec![], heard),
                    "{heard} {turned:?}"
                );
            }
        }
    }

    /// One line judged in a busy room, with `PAI_NAMED_ALWAYS` when
    /// `always`: why it is held, if it is.
    fn named_always_judged(
        always: bool,
        turned: Option<bool>,
        names: Vec<(u64, f32)>,
        heard: &str,
    ) -> Option<&'static str> {
        let mut heeding = super::Heeding::new(true, false, None, None);
        if always {
            heeding.always_answering_named();
        }
        let signs = super::Signs {
            room: crate::room_told::Room::Busy,
            going_on: false,
            lamp_asked: false,
            turned,
            names,
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        heeding.judge(9, (1_000_000_000, 1_003_000_000), heard, signs)
    }

    /// The eyes' looks of one face turned to the lamp, from `from_ms` after
    /// `now`, five 400 ms apart, its mouth read as `states` gives, one by
    /// one and round again (`None`: not judged at all).
    fn turned_face_looks(
        eyes: &crate::speaking_faces::SpeakingFaces,
        now: Instant,
        from_ms: u64,
        states: &[Option<pai_msgs::SpeakingState>],
        seq: &mut u64,
    ) {
        turned_face_looks_posed(eyes, now, from_ms, states, seq, (None, None));
    }

    /// [`turned_face_looks`] with the face's `pitch` and `looking` given.
    fn turned_face_looks_posed(
        eyes: &crate::speaking_faces::SpeakingFaces,
        now: Instant,
        from_ms: u64,
        states: &[Option<pai_msgs::SpeakingState>],
        seq: &mut u64,
        (pitch, looking): (Option<f32>, Option<bool>),
    ) {
        use pai_msgs::{Face, Faces, Speaking};
        for look in 0..5u64 {
            *seq += 1;
            let faces = Faces {
                faces: vec![Face {
                    pitch,
                    looking,
                    id: "f1".into(),
                    xmin: 0.4,
                    ymin: 0.3,
                    xmax: 0.5,
                    ymax: 0.45,
                    confidence: 1.0,
                    yaw: Some(0.1),
                    facing: Some(true),
                    speaking: states[look as usize % states.len()].map(|state| Speaking {
                        state,
                        score: 0.0,
                        from: None,
                    }),
                    follows: None,
                }],
            };
            eyes.look(
                now + Duration::from_millis(from_ms + look * 400),
                Some((("b", *seq), &faces)),
            );
        }
    }

    /// The signs of a line said with a face turned to the lamp, in `room`.
    fn turned_signs(room: crate::room_told::Room) -> super::Signs {
        super::Signs {
            room,
            going_on: false,
            lamp_asked: false,
            turned: Some(true),
            names: vec![],
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        }
    }

    /// `PAI_SAID_TO_ME` (#7442, lamp-74ff, 17 Nov: a lip smack heard as
    /// one or two words while the owner faced the lamp was answered as
    /// "someone is turned to the lamp"). With the switch, a line facing the
    /// lamp is let out only when the turned face is seen speaking it and it
    /// has three words or more, a question or an ask; a lip smack is held in
    /// one look or five, and so is a
    /// mouth never read. The lamp's name lets it out; the switch off as
    /// before. In a live conversation a short line needs a face seen
    /// speaking it, a longer one does not.
    #[test]
    fn with_said_to_me_a_line_facing_the_lamp_needs_its_face_seen_speaking() {
        use crate::room_told::Room;
        use pai_msgs::SpeakingState::{No, Unknown, Yes};
        let judged = |on: bool,
                      states: &[Option<pai_msgs::SpeakingState>],
                      (looks, going_on): (u64, bool),
                      words: &str| {
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let (now, now_us) = (Instant::now(), monotonic_us());
            turned_face_looks(&eyes, now, 200, states, &mut 0);
            let mut heeding = super::Heeding::new(true, false, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.seeing_speaking_faces(eyes, None);
            if on {
                heeding.hearing_only_said_to_me();
            }
            // One look (a 0.5 s smack) or all five.
            let ended_us = now_us + 200_000 + (looks - 1) * 400_000 + 100_000;
            let signs = super::Signs {
                going_on,
                ..turned_signs(Room::Unknown)
            };
            let verdict = heeding.heed_signs(9, (now_us, ended_us), words, signs);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            verdict
        };
        let (still, speaking) = ([Some(No)], [Some(Yes), Some(No)]);
        for looks in [1, 5] {
            let facing = (looks, false);
            for smack in ["Mm.", "Uh huh."] {
                assert!(
                    judged(true, &still, facing, smack).is_some(),
                    "{smack} in {looks} looks"
                );
            }
            assert_eq!(judged(false, &still, facing, "Mm."), None, "off");
            let held = |states: &[_], words| judged(true, states, facing, words).is_some();
            assert!(held(&[Some(Unknown)], "Mm."), "a mouth never read");
            assert!(held(&speaking, "Mm."), "seen speaking, a short remark");
            // Seen speaking in one look is too few (#7891); in five, three.
            let one_look = looks == 1;
            assert_eq!(
                held(&speaking, "Weather today?"),
                one_look,
                "a short question"
            );
            assert_eq!(held(&speaking, "What time is it"), one_look, "four words");
            assert!(
                held(&still, "What time is it"),
                "four words, not seen speaking"
            );
            assert!(!held(&still, "Lamp, hi."), "its name");
        }
        // In a live conversation, facing: a short line no face was seen
        // speaking has neither sign, so held; seen speaking, or longer, out.
        let going_on = (5, true);
        assert!(judged(true, &still, going_on, "Uh huh.").is_some());
        assert_eq!(judged(false, &still, going_on, "Uh huh."), None, "off");
        assert_eq!(judged(true, &speaking, going_on, "Uh huh."), None);
        assert_eq!(
            judged(true, &still, going_on, "And tomorrow in Hanoi?"),
            None
        );
        // While the lamp waits for a yes (a held rename, forget or save),
        // "Yes." is said to it: in a conversation with its mouth unread, or
        // facing it seen speaking; with none waiting, held as before.
        let unread = [Some(Unknown)];
        let yes = |states: &[_], at, awaited| {
            crate::said_to_me::awaiting_yes(awaited, || judged(true, states, at, "Yes."))
        };
        assert_eq!(yes(&unread, going_on, true), None, "a yes waits, going on");
        assert_eq!(
            yes(&speaking, (1, false), true),
            None,
            "a yes waits, facing"
        );
        // A mouth never read is unknown, which blocks nothing (the first
        // builder's HOLD on #7457), waiting yes or not.
        assert_eq!(yes(&unread, going_on, false), None, "none waits, going on");
        assert!(
            yes(&speaking, (1, false), false).is_some(),
            "none waits, facing"
        );
    }

    /// The first builder's HOLD on #7457 (19:07): in a conversation a short
    /// line no face was seen speaking is held only when a face was in view
    /// and read silent (the owner's lip smack, #7442). No face in view, no
    /// eyes, or a mouth never read is unknown, and unknown blocks nothing:
    /// "Pasta." from across the kitchen, setup's "Jay." said looking at a
    /// phone.
    #[test]
    fn with_said_to_me_a_short_reply_in_a_conversation_is_held_only_read_silent() {
        use pai_msgs::SpeakingState::{No, Unknown};
        let judged =
            |states: Option<&[Option<pai_msgs::SpeakingState>]>, eyes_on: bool, words: &str| {
                let (now, now_us) = (Instant::now(), monotonic_us());
                let mut heeding = super::Heeding::new(true, false, None, None);
                heeding.as_the_only_voice(true, false);
                if eyes_on {
                    let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
                    if let Some(states) = states {
                        turned_face_looks(&eyes, now, 200, states, &mut 0);
                    }
                    heeding.seeing_speaking_faces(eyes, None);
                }
                heeding.hearing_only_said_to_me();
                let signs = super::Signs {
                    going_on: true,
                    ..turned_signs(crate::room_told::Room::Unknown)
                };
                let verdict = heeding.heed_signs(9, (now_us, now_us + 2_200_000), words, signs);
                *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
                verdict
            };
        // 1. No face in view: stands.
        assert_eq!(judged(None, true, "Pasta."), None, "no face in view");
        // 2. No eyes at all: stands.
        assert_eq!(judged(None, false, "Pasta."), None, "no eyes");
        // 3. A face in view read silent: the lip smack is held.
        assert!(
            judged(Some(&[Some(No)]), true, "Mm.").is_some(),
            "a face read silent"
        );
        // 4. Setup's name answer with the face's mouth never read: stands.
        assert_eq!(
            judged(Some(&[Some(Unknown)]), true, "Jay."),
            None,
            "setup's name, no mouth read"
        );
    }

    /// #7698 (lamp-06c1, 18 Nov): the lamp read back what it heard and
    /// asked; Jay's bare "Yes.", his face in view read silent, is answered
    /// in the answer window. The control: Ada's bare "Yes." to Walter, the
    /// lamp having asked nothing, stays held.
    #[test]
    fn with_said_to_me_a_read_back_then_yes_is_answered() {
        use pai_msgs::SpeakingState::No;
        let judged = |lamp_asked: bool, words: &str| {
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let (now, now_us) = (Instant::now(), monotonic_us());
            turned_face_looks(&eyes, now, 200, &[Some(No)], &mut 0);
            let mut heeding = super::Heeding::new(true, false, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.seeing_speaking_faces(eyes, None);
            heeding.hearing_only_said_to_me();
            let signs = super::Signs {
                going_on: true,
                lamp_asked,
                ..turned_signs(crate::room_told::Room::Unknown)
            };
            let verdict = heeding.heed_signs(9, (now_us, now_us + 600_000), words, signs);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            verdict
        };
        for yes in ["Yes.", "Yeah.", "No."] {
            assert_eq!(judged(true, yes), None, "{yes} after the read-back");
            assert!(judged(false, yes).is_some(), "{yes} with no question");
        }
    }

    /// The first builder's ruling on #7698 (lamp-06c1, request 99: one word,
    /// held out of the window): past the window, Jay turned to the lamp and
    /// not seen speaking, a bare yes or no to the question the lamp still
    /// waits on is answered; with no question, or one asked longer ago than
    /// `said_to_me::QUESTION_WAITS` (the Reviewer-lead's HOLD on #7705: an
    /// "Anything else?" long gone), it stays held.
    #[test]
    fn with_said_to_me_a_bare_yes_to_a_pending_question_is_answered_out_of_the_window() {
        use pai_msgs::SpeakingState::No;
        let _one = crate::provider_worker::tests::one_thread();
        // The lamp's words `ago`, a question or not.
        let judged = |ago: Duration, asked: bool, words: &str| {
            let at = Instant::now() - ago;
            let mut thread = crate::thread::Thread::new();
            thread.person("Call me Jay.", true, at);
            thread.lamp(
                1,
                if asked {
                    "Your name is Jay. Is that right?"
                } else {
                    "Your name is Jay."
                },
                at,
            );
            let lamp_asked = thread.lamp_asked(9);
            *crate::thread::THREAD.lock().unwrap() = thread;
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let (now, now_us) = (Instant::now(), monotonic_us());
            turned_face_looks(&eyes, now, 200, &[Some(No)], &mut 0);
            let mut heeding = super::Heeding::new(true, false, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.seeing_speaking_faces(eyes, None);
            heeding.hearing_only_said_to_me();
            let signs = super::Signs {
                lamp_asked,
                ..turned_signs(crate::room_told::Room::Unknown)
            };
            let verdict = heeding.heed_signs(9, (now_us, now_us + 600_000), words, signs);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
            verdict
        };
        let fresh = Duration::from_secs(60);
        let stale = crate::said_to_me::QUESTION_WAITS + Duration::from_secs(10);
        for yes in ["Yes.", "No."] {
            assert_eq!(
                judged(fresh, true, yes),
                None,
                "{yes} to the question the lamp waits on"
            );
            assert!(
                judged(fresh, false, yes).is_some(),
                "{yes} with no question"
            );
            assert!(
                judged(stale, true, yes).is_some(),
                "{yes} to a stale question"
            );
        }
    }

    /// `PAI_SAID_TO_ME_NAME_IN_LINE` (#8384: lamp-74ff, 23 Nov 14:23:40,
    /// request 156, out of the window, turned, 7 words, 8 looks speaking
    /// and facing in 0): a hearing of the name 28 s before at 0.977, left
    /// queued by four empty lines, made the line named and it stood. On,
    /// only a hearing that counts for the line's own sound names it: that
    /// line is held, one 1 s before it stands, a stale one facing and seen
    /// speaking is let through by its face, and a line going on from
    /// another keeps its first half's name. Off, as before.
    #[test]
    fn with_said_to_me_name_in_line_only_a_hearing_in_the_line_names_it() {
        use pai_msgs::SpeakingState::Yes;
        let judged = |on: bool,
                      pose: (Option<f32>, Option<bool>),
                      ago_us: u64,
                      continues_from: Option<u64>| {
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let (now, now_us) = (Instant::now(), monotonic_us());
            // Looks at 0.2 s to 3.8 s, the face speaking in each; the line's
            // sound holds the first 8.
            turned_face_looks_posed(&eyes, now, 200, &[Some(Yes)], &mut 0, pose);
            turned_face_looks_posed(&eyes, now, 2_200, &[Some(Yes)], &mut 5, pose);
            let mut heeding = super::Heeding::new(true, false, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.seeing_speaking_faces(eyes, None);
            heeding.hearing_only_said_to_me();
            if on {
                heeding.naming_only_in_the_line();
            }
            let said = (now_us, now_us + 3_100_000);
            let signs = super::Signs {
                names: vec![(said.0.saturating_sub(ago_us), 0.977)],
                continues_from,
                ..turned_signs(crate::room_told::Room::Unknown)
            };
            let verdict =
                heeding.heed_signs(156, said, "I think we should move the meeting.", signs);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            verdict
        };
        let not_facing = (Some(40f32.to_radians()), None);
        let facing = (Some(0.05), Some(true));
        let stale = 28_000_000;
        assert!(
            judged(true, not_facing, stale, None).is_some(),
            "request 156: a hearing 28 s before names nothing"
        );
        assert_eq!(
            judged(true, not_facing, 1_000_000, None),
            None,
            "a hearing 1 s before the line names it"
        );
        assert_eq!(
            judged(true, facing, stale, None),
            None,
            "stale, but facing and seen speaking"
        );
        assert_eq!(
            judged(true, not_facing, 5_000_000, Some(155)),
            None,
            "a line going on from another keeps its first half's name"
        );
        assert_eq!(
            judged(false, not_facing, stale, None),
            None,
            "off: any hearing drained names it, as before"
        );
    }

    /// #8384 replayed from lamp-74ff's saved read (23 Nov, Sixth's
    /// `read-74ff-8092/out-3.txt`: counts and times only, the words made up).
    /// 14:23:12 the name was heard at 0.98 in a line the faint floor turned
    /// away (10 of 10 speech blocks under, loudest -33.3 dBFS against -28.0);
    /// requests 152-155 had no words; 14:23:40 request 156, 7 words, 1 face
    /// turned and seen speaking in 8 looks, looking away (pitch -7), out of
    /// the window, no conversation, was let through. The read saves neither
    /// `began_ms_ago` nor the line's length: the hearing is taken at its log
    /// time and the line as 3.1 s ending at request 156's, 28 s on. With 74ff's
    /// switch (`PAI_SAID_TO_ME`), off it is named
    /// by that hearing and let through as on 74ff; with
    /// `PAI_SAID_TO_ME_NAME_IN_LINE` it is held. The voice reads no
    /// `looking` since #10529, so the line is held here by a head down (40
    /// degrees) in place of 74ff's eyes away.
    #[test]
    fn lamp_74ff_request_156_a_hearing_28_s_before_names_it_only_with_the_switch_off() {
        use pai_msgs::SpeakingState::Yes;
        let judged = |name_in_line: bool, hearing: bool| {
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let (now, now_us) = (Instant::now(), monotonic_us());
            // 14:23:12 is 0; request 156's sound runs 24.9 s to 28 s.
            let said = (now_us + 24_900_000, now_us + 28_000_000);
            let pose = (Some(40f32.to_radians()), None);
            // Eight looks in the line's sound, each seen speaking.
            turned_face_looks_posed(&eyes, now, 25_000, &[Some(Yes)], &mut 0, pose);
            turned_face_looks_posed(&eyes, now, 27_000, &[Some(Yes)], &mut 5, pose);
            let mut heeding = super::Heeding::new(true, false, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.seeing_speaking_faces(eyes, None);
            heeding.hearing_only_said_to_me();
            if name_in_line {
                heeding.naming_only_in_the_line();
            }
            let signs = super::Signs {
                names: if hearing {
                    vec![(now_us, 0.98)]
                } else {
                    vec![]
                },
                ..turned_signs(crate::room_told::Room::Unknown)
            };
            let verdict = heeding.heed_signs(156, said, "the plan for the day looks fine", signs);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            verdict
        };
        assert!(
            judged(false, false).is_some(),
            "without the hearing the line is held: the name is what let it out"
        );
        assert_eq!(
            judged(false, true),
            None,
            "off: named by the stale hearing, as on 74ff"
        );
        assert!(judged(true, true).is_some(), "on: the line is held");
    }

    /// `PAI_SAID_TO_ME` with the eyes' pitch (#7442): a question said
    /// facing the lamp and seen speaking is held with the head down to a
    /// phone (40 degrees), and answered level, or with neither given; its
    /// name answers it head down. The eyes' `looking` is not read (#10529):
    /// a line looked away from is answered as one with no gaze said.
    #[test]
    fn with_said_to_me_a_head_down_or_looking_away_is_not_said_to_the_lamp() {
        use pai_msgs::SpeakingState::{No, Yes};
        let judged = |pose: (Option<f32>, Option<bool>), words: &str| {
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let (now, now_us) = (Instant::now(), monotonic_us());
            turned_face_looks_posed(&eyes, now, 200, &[Some(Yes), Some(No)], &mut 0, pose);
            let mut heeding = super::Heeding::new(true, false, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.seeing_speaking_faces(eyes, None);
            heeding.hearing_only_said_to_me();
            let said = (now_us, now_us + 2_200_000);
            let verdict = heeding.heed_signs(
                9,
                said,
                words,
                turned_signs(crate::room_told::Room::Unknown),
            );
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            verdict
        };
        let ask = "Can you call Ada back?";
        let down = Some(40f32.to_radians());
        assert!(judged((down, None), ask).is_some(), "head down");
        assert_eq!(
            judged((None, Some(false)), ask),
            None,
            "looking away: not read"
        );
        assert_eq!(
            judged((Some(0.05), Some(true)), ask),
            None,
            "level, looking"
        );
        assert_eq!(judged((None, None), ask), None, "unknown");
        assert_eq!(
            judged((down, Some(false)), "Lamp, call Ada back."),
            None,
            "named"
        );
    }

    /// #7721 (lamp-74ff, 18 Nov): in a conversation's window, Jay talks
    /// at his phone head down (40 degrees): held. Said facing, or with the
    /// pose unread, or naming the lamp, or answering the lamp's own
    /// question: answered. His eyes away are not read (#10529): answered as
    /// with the pose unread.
    #[test]
    fn with_said_to_me_a_head_down_line_in_a_conversation_is_held() {
        use pai_msgs::SpeakingState::{No, Yes};
        let judged = |pose: (Option<f32>, Option<bool>), lamp_asked: bool, words: &str| {
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let (now, now_us) = (Instant::now(), monotonic_us());
            turned_face_looks_posed(&eyes, now, 200, &[Some(Yes), Some(No)], &mut 0, pose);
            let mut heeding = super::Heeding::new(true, false, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.seeing_speaking_faces(eyes, None);
            heeding.hearing_only_said_to_me();
            let signs = super::Signs {
                going_on: true,
                lamp_asked,
                ..turned_signs(crate::room_told::Room::Unknown)
            };
            let verdict = heeding.heed_signs(9, (now_us, now_us + 2_200_000), words, signs);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            verdict
        };
        let line = "Tell Ada I'm running late now";
        let down = Some(40f32.to_radians());
        assert!(judged((down, None), false, line).is_some(), "head down");
        assert_eq!(
            judged((None, Some(false)), false, line),
            None,
            "looking away: not read"
        );
        assert_eq!(
            judged((Some(0.05), Some(true)), false, line),
            None,
            "facing"
        );
        assert_eq!(judged((None, None), false, line), None, "pose unread");
        let lost = Some(std::f32::consts::FRAC_PI_2);
        assert_eq!(
            judged((lost, None), false, line),
            None,
            "lost marks, unread"
        );
        assert_eq!(
            judged((down, Some(false)), false, "Lamp, what time is it?"),
            None,
            "named"
        );
        assert_eq!(
            judged((down, Some(false)), true, "Yes."),
            None,
            "the lamp asked"
        );
    }

    /// #8395 (lamp-74ff, 23 Nov 16:09-16:21, a meeting): with
    /// `PAI_ASKED_LOOKS` the lamp's question lets only the first line after
    /// its words, begun within 20 s of their end, skip its look; the second
    /// line after the same question, a first line 25 s after it, or
    /// request 132's shape (asked 423 s before) looking away is held. A line
    /// looking at the lamp or naming it is let in; off, all as before. The
    /// first builder's P2 on #8416: an answer the lamp cut and takes up again
    /// (`continues_from`, `PAI_CUT_KEEPS_NAME`) keeps the first line's pass,
    /// and a new line after it is still held.
    #[test]
    fn with_asked_looks_only_the_first_line_soon_after_the_question_skips_its_look() {
        use pai_msgs::SpeakingState::{No, Yes};
        const S: u64 = 1_000_000;
        // Away by the head, down at 40 degrees: the eyes' `looking` is not
        // read (#10529), so a line only read looking away is let in.
        let away = (Some(40f32.to_radians()), None);
        let looking = (Some(0.05), Some(true));
        let talk = "Then we ship it on Monday";
        // One heeding through `lines`, the lamp's question having ended
        // `ended_s` before the lines began; each line is (pose, words), said
        // one after another. Whether each was let in. `run_on` marks lines
        // that go on from the line before (`continues_from`).
        type Pose = (Option<f32>, Option<bool>);
        let run_on = |on: bool, ended_s: u64, lines: &[(Pose, &str, bool)]| {
            let mut heeding = super::Heeding::new(true, false, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.hearing_only_said_to_me();
            if on {
                heeding.letting_only_the_first_answer_skip_its_look();
            }
            heeding.said_until_us = Some(monotonic_us().saturating_sub(ended_s * S));
            let verdicts: Vec<bool> = lines
                .iter()
                .enumerate()
                .map(|(index, &(pose, words, goes_on))| {
                    let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
                    let now = Instant::now();
                    turned_face_looks_posed(&eyes, now, 200, &[Some(Yes), Some(No)], &mut 0, pose);
                    heeding.seeing_speaking_faces(eyes, None);
                    let signs = super::Signs {
                        going_on: true,
                        lamp_asked: true,
                        continues_from: goes_on.then(|| 9 + index as u64),
                        ..turned_signs(crate::room_told::Room::Unknown)
                    };
                    let began = monotonic_us();
                    let said = (began, began + 2_200_000);
                    heeding
                        .heed_signs(10 + index as u64, said, words, signs)
                        .is_none()
                })
                .collect();
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            verdicts
        };
        let run = |on: bool, ended_s: u64, lines: &[(Pose, &str)]| {
            let lines: Vec<_> = lines
                .iter()
                .map(|&(pose, words)| (pose, words, false))
                .collect();
            run_on(on, ended_s, &lines)
        };
        // (a), (b): the first line 5 s after the question's end, then a
        // second, both looking away.
        assert_eq!(run(true, 5, &[(away, talk), (away, talk)]), [true, false]);
        // (c) The first line, 25 s after; (d) request 132's, 423 s after.
        assert_eq!(run(true, 25, &[(away, talk)]), [false]);
        assert_eq!(run(true, 423, &[(away, talk)]), [false]);
        // (e) Looking at the lamp, (f) naming it: let in, first or not.
        assert_eq!(
            run(
                true,
                5,
                &[(away, talk), (looking, talk), (away, "Lamp, ship it.")]
            ),
            [true, true, true]
        );
        // (g) The first line cut and taken up again, both looking away: the
        // part that goes on keeps the pass; a new line after it is held.
        assert_eq!(
            run_on(
                true,
                5,
                &[
                    (away, "Then we ship it", false),
                    (away, "on Monday", true),
                    (away, talk, false)
                ]
            ),
            [true, true, false]
        );
        // Off: every line the question waits on is let in, as before.
        assert_eq!(run(false, 5, &[(away, talk), (away, talk)]), [true, true]);
        assert_eq!(run(false, 423, &[(away, talk)]), [true]);
    }

    /// The Reviewer-lead's HOLD on #7726: Jay alone in view, head down, his
    /// mouth unread (as in most looks on lamp-74ff). With no other voice in
    /// the conversation his pose is the line's: held. When the conversation
    /// has shown another voice, Ada's off camera, his pose says nothing of
    /// her follow-up: judged as before, the pose unread, answered.
    #[test]
    fn with_said_to_me_a_lone_face_down_holds_only_its_own_voices_line() {
        use pai_msgs::SpeakingState::Unknown;
        let judged = |another_voice: bool| {
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let (now, now_us) = (Instant::now(), monotonic_us());
            let down = (Some(40f32.to_radians()), None);
            turned_face_looks_posed(&eyes, now, 200, &[Some(Unknown)], &mut 0, down);
            let mut heeding = super::Heeding::new(true, false, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.seeing_speaking_faces(eyes, None);
            heeding.hearing_only_said_to_me();
            heeding.keeping_line_rooms();
            heeding.keep_line_room(8, crate::room_told::Room::Quiet, true, another_voice);
            let signs = super::Signs {
                going_on: true,
                ..turned_signs(crate::room_told::Room::Unknown)
            };
            let line = "And can you add milk to the list";
            let verdict = heeding.heed_signs(9, (now_us, now_us + 2_200_000), line, signs);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            verdict
        };
        assert!(judged(false).is_some(), "his own voice, head down");
        assert_eq!(judged(true), None, "another voice says it");
    }

    /// Twelve's P2 on #8656: the product's prints are the join's or the
    /// services' alone (`PAI_SAME_VOICE_FOR=services`), and `PAI_FOLLOW_UPS`
    /// read none, so TV and a third voice right after an answer were answered
    /// as follow-ups. With the join's prints read in the window
    /// ([`super::Heeding::window_voices`]): since #8839 (the product owner's
    /// rule of 26 Nov: no unmeasured sensor holds a person) a line in another
    /// voice than the conversation's is a follow-up too, as is one in the
    /// conversation's own voice, looking or not, and one too short for a
    /// print; the print may only help. Without `PAI_FOLLOW_UPS` the window
    /// takes no follow-up pass, and no look holds the line, as before.
    #[test]
    fn with_follow_ups_the_joins_prints_tell_another_voice_in_the_window() {
        let _one = crate::provider_worker::tests::one_thread();
        use crate::second_provider::Heard;
        /// Prints by a line's first sample, answered at once: over 0 is the
        /// conversation's voice, under 0 another.
        #[derive(Default)]
        struct Voice(std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>);
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                let print = if samples[0] > 0 {
                    vec![1.0, 0.0]
                } else {
                    vec![0.0, 1.0]
                };
                self.0.push_back((request, Ok(print)));
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                self.0.pop_front()
            }
        }
        let said = |heeding: &mut super::Heeding, request: u64, voice: i16, samples: usize| {
            heeding.hear(
                request,
                Heard::Began {
                    over_the_lamps_voice: false,
                },
            );
            heeding.hear(request, Heard::Samples(&vec![voice; samples]));
            heeding.hear(request, Heard::Ended);
        };
        // Whether line 9 is answered: `heed_signs` gives why it is held.
        let answered = |follow_ups: bool, voice: i16, samples: usize| {
            *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let now_us = monotonic_us();
            // The older rule with `PAI_FOLLOW_UPS` as the unit sets it
            // (`on`) or off by name; the unit ties the second sign.
            let mut changed = OLDER_RULE.to_vec();
            changed.push((
                crate::said_to_me::FOLLOW_UPS,
                if follow_ups { "on" } else { "off" },
            ));
            let mut heeding = product_heeding_with(eyes, &changed);
            heeding.checking_the_voice_for_the_join(Box::new(Voice::default()));
            // The conversation's call, answered: its voice is the
            // conversation's.
            said(&mut heeding, 8, 1, 48_000);
            heeding
                .for_services
                .as_mut()
                .expect("the join's prints")
                .decided(8, true, false);
            said(&mut heeding, 9, voice, samples);
            let signs = super::Signs {
                going_on: true,
                turned: None,
                ..turned_signs(crate::room_told::Room::Unknown)
            };
            let line = "And what about Spain?";
            let held = heeding.heed_signs(9, (now_us, now_us + 2_200_000), line, signs);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            held.is_none()
        };
        assert!(
            answered(true, 1, 48_000),
            "the conversation's own voice, no look"
        );
        assert!(
            answered(true, -1, 48_000),
            "another voice, no look: the print only helps (#8839)"
        );
        assert!(
            answered(true, -1, 8_000),
            "too short for a print: no other voice"
        );
        assert!(
            !answered(false, 1, 48_000),
            "off: no look holds it, as before"
        );
        assert!(!answered(false, -1, 48_000), "off, another voice");
    }

    /// `PAI_FOLLOW_UPS_AFTER_THE_ANSWER` (the product owner on 26 Nov 2026:
    /// several people talking, not to the lamp, are left alone). On lamp-74ff
    /// that night, October's two-person battery let 41 lines said over the
    /// lamp's answers out as follow-ups: a line begun over the lamp's voice
    /// gets no print, so the window could never tell another voice there.
    /// With the switch such a line takes no follow-up pass. With no look, its
    /// words decide both look-free doors, the one cut-in (#8205) and the one
    /// answer to the lamp's waiting question (#8092): a line they tie to the
    /// conversation, or that corrects what was asked, is let out ("No, I
    /// meant Spain.", "And how many people live there?"), and any other is
    /// held ("Don't stop now, you're almost done."). Sixth's row on
    /// lamp-52e6 that morning: with a blanket hold, the asker's follow-ups
    /// and corrections over the answer were held (0 of 3, 0 of 2), and that
    /// room line came in by the waiting question. A line begun after the
    /// answer is still a follow-up, looking or not. Without the switch every
    /// such line is a follow-up.
    #[test]
    fn with_follow_ups_after_the_answer_a_line_over_the_answer_is_judged_as_before() {
        let _one = crate::provider_worker::tests::one_thread();
        use crate::second_provider::Heard;
        const CORRECTION: &str = "No, I meant Spain.";
        const FOLLOW_UP: &str = "And how many people live there?";
        // A question about the answer that shares none of its words (Sixth's
        // second row: "Sorry, how old was he then?").
        const QUESTION: &str = "Wait, how old is it?";
        const ROOM: &str = "Don't stop now, you're almost done.";
        // Whether line 9 is answered after the asker's question 8; with
        // `asked` the lamp's answer asked a question it still waits on.
        // `heed_signs` gives why a line is held.
        let answered = |after_only: bool, over: bool, one_used: bool, asked: bool, line: &str| {
            let mut thread = crate::thread::Thread::new();
            let now = Instant::now();
            thread.person("Hey Lamp, what's the capital of Portugal?", true, now);
            let answer = if asked {
                "The capital of Portugal is Lisbon. Do you want to hear more about it?"
            } else {
                "The capital of Portugal is Lisbon, a city on seven hills by the sea."
            };
            thread.lamp(8, answer, now);
            *crate::thread::THREAD.lock().unwrap() = thread;
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let now_us = monotonic_us();
            let mut heeding = product_heeding_with(eyes, OLDER_RULE);
            heeding.attention.tie_the_second_sign(true);
            heeding.taking_follow_ups();
            if after_only {
                heeding.taking_follow_ups_after_the_answer_only();
            }
            heeding.look_free_used = one_used;
            heeding.hear(
                9,
                Heard::Began {
                    over_the_lamps_voice: over,
                },
            );
            heeding.hear(9, Heard::Samples(&vec![1; 48_000]));
            heeding.hear(9, Heard::Ended);
            let signs = super::Signs {
                going_on: true,
                turned: None,
                lamp_asked: asked,
                ..turned_signs(crate::room_told::Room::Unknown)
            };
            let held = heeding.heed_signs(9, (now_us, now_us + 2_200_000), line, signs);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            *crate::thread::THREAD.lock().unwrap() = crate::thread::Thread::new();
            held.is_none()
        };
        assert!(
            answered(false, true, true, false, ROOM),
            "PAI_FOLLOW_UPS alone: over the answer, a follow-up"
        );
        // The cut-in door: no question waits.
        assert!(
            answered(true, true, false, false, CORRECTION),
            "over the answer, the asker's correction with no look: the one cut-in"
        );
        assert!(
            answered(true, true, false, false, FOLLOW_UP),
            "over the answer, a follow-up its words tie: the one cut-in"
        );
        assert!(
            answered(true, true, false, false, QUESTION),
            "over the answer, a question about it, no word shared: the one cut-in"
        );
        assert!(
            answered(true, true, false, true, QUESTION),
            "over the answer, a question about it: the one answer to the waiting question"
        );
        assert!(
            !answered(true, true, false, false, ROOM),
            "over the answer, the room's untied line with no look: held"
        );
        // The waiting-question door.
        assert!(
            answered(true, true, false, true, CORRECTION),
            "over the answer, the correction: the one answer to the waiting question"
        );
        assert!(
            !answered(true, true, false, true, ROOM),
            "over the answer, the room's untied line: held, though a question waits"
        );
        assert!(
            !answered(true, true, true, false, CORRECTION),
            "over the answer, the next with no look: held, as before"
        );
        assert!(
            answered(true, false, true, false, ROOM),
            "after the answer: a follow-up, looking or not"
        );
    }

    /// One face as [`product_looks`] gives it: its id, its mouth, its
    /// head pitch in degrees and its gaze, turned to the lamp.
    type ProductFace = (
        &'static str,
        Option<pai_msgs::SpeakingState>,
        Option<f32>,
        Option<bool>,
    );

    /// The eyes' looks of the faces in `looks`, one look each, 400 ms apart
    /// from `from_ms` after `now`, every face turned to the lamp.
    fn product_looks(
        eyes: &crate::speaking_faces::SpeakingFaces,
        now: Instant,
        from_ms: u64,
        looks: &[&[ProductFace]],
        seq: &mut u64,
    ) {
        use pai_msgs::{Face, Faces, Speaking};
        for (index, look) in looks.iter().enumerate() {
            *seq += 1;
            let faces = Faces {
                faces: look
                    .iter()
                    .enumerate()
                    .map(|(at, (id, state, pitch, looking))| Face {
                        pitch: pitch.map(f32::to_radians),
                        looking: *looking,
                        id: (*id).into(),
                        xmin: 0.1 + 0.3 * at as f32,
                        ymin: 0.3,
                        xmax: 0.2 + 0.3 * at as f32,
                        ymax: 0.45,
                        confidence: 1.0,
                        yaw: Some(0.1),
                        facing: Some(true),
                        speaking: state.map(|state| Speaking {
                            state,
                            score: 0.0,
                            from: None,
                        }),
                        follows: None,
                    })
                    .collect(),
            };
            product_look(
                eyes,
                now + Duration::from_millis(from_ms + index as u64 * 400),
                Some((("b", *seq), &faces)),
            );
        }
    }

    /// One look of the eyes as the lamp takes it: by the unit's
    /// `PAI_FACES_AT_DESK_ONLY`, never the test process's, which
    /// [`crate::speaking_faces::SpeakingFaces::look`] reads (#9963).
    fn product_look(
        eyes: &crate::speaking_faces::SpeakingFaces,
        at: Instant,
        frame: Option<((&str, u64), &pai_msgs::Faces)>,
    ) {
        eyes.look_at_desk(at, frame, product_desk_only());
    }

    /// The unit's `PAI_FACES_AT_DESK_ONLY`, read as
    /// [`crate::known_faces::at_desk_only`] reads the process: on only as `on`.
    fn product_desk_only() -> bool {
        product_switches()
            .get(crate::known_faces::AT_DESK_ENVIRONMENT)
            .is_some_and(|value| value == "on")
    }

    /// The product tests' looks are taken by the unit's desk rule (#9963):
    /// a far face beside the one who speaks is someone else in view or not
    /// as `PAI_FACES_AT_DESK_ONLY` in the unit has it, whatever the test
    /// process has; and no test of the product gives the eyes a look by
    /// [`crate::speaking_faces::SpeakingFaces::look`], which reads the
    /// process.
    #[test]
    fn the_product_tests_look_by_the_units_desk_rule() {
        use pai_msgs::{Face, Faces};
        let face = |id: &str, ymin: f32, ymax: f32| Face {
            id: id.into(),
            xmin: 0.1,
            ymin,
            xmax: 0.3,
            ymax,
            confidence: 1.0,
            yaw: None,
            facing: None,
            pitch: None,
            looking: None,
            speaking: None,
            follows: None,
        };
        // The near face 0.3 of the frame tall, the far one 0.06: a fifth of
        // it, under the desk rule's 0.6.
        let faces = Faces {
            faces: vec![face("a", 0.3, 0.6), face("far", 0.3, 0.36)],
        };
        let now = Instant::now();
        let alone = |look: &dyn Fn(&crate::speaking_faces::SpeakingFaces)| {
            let eyes = crate::speaking_faces::SpeakingFaces::default();
            look(&eyes);
            eyes.no_other_face_in_view(Some("b/a"), now, now + Duration::from_secs(1))
        };
        let at = now + Duration::from_millis(200);
        assert_eq!(
            alone(&|eyes| product_look(eyes, at, Some((("b", 1), &faces)))),
            product_desk_only(),
            "the far face is someone else in view only with the unit's desk rule off"
        );
        for desk_only in [false, true] {
            assert_eq!(
                alone(&|eyes| eyes.look_at_desk(at, Some((("b", 1), &faces)), desk_only)),
                desk_only,
                "the desk rule {desk_only}: the case tells the rule's two sides apart"
            );
        }
        // Every test fn of this file that builds the product's judge or its
        // looks gives the eyes no look of the process's.
        let source = include_str!("worker.rs");
        let lines: Vec<&str> = source.lines().collect();
        let mut readers = Vec::new();
        let mut at_line = 0;
        while at_line < lines.len() {
            let line = lines[at_line];
            let name = line
                .strip_prefix("    fn ")
                .or_else(|| line.strip_prefix("    async fn "))
                .and_then(|rest| rest.split('(').next());
            let Some(name) = name else {
                at_line += 1;
                continue;
            };
            let end = (at_line..lines.len())
                .find(|end| lines[*end] == "    }")
                .unwrap_or(lines.len());
            let body = lines[at_line..end].join("\n");
            let builds = ["product_heeding_with(", "product_looks(", "product_look("]
                .iter()
                .any(|call| body.contains(call));
            // This test names the call it looks for.
            let this = name == "the_product_tests_look_by_the_units_desk_rule";
            if builds && !this && body.contains(".look(") {
                readers.push(name.to_owned());
            }
            at_line = end + 1;
        }
        assert!(
            readers.is_empty(),
            "product tests that look by the process's PAI_FACES_AT_DESK_ONLY: {readers:?}"
        );
    }

    /// The product unit, whose switches the lamp's voice runs with (#9963).
    const PRODUCT_UNIT: &str = include_str!("../../../../deploy/product/pai-voice.service");

    /// Each `Environment=NAME=VALUE` of the product unit, the last line of a
    /// name winning, as systemd takes them.
    fn product_switches() -> std::collections::HashMap<String, String> {
        PRODUCT_UNIT
            .lines()
            .filter_map(|line| line.trim().strip_prefix("Environment="))
            .filter_map(|pair| pair.split_once('='))
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect()
    }

    /// What the coordinator's flags to the worker (`ProviderFiles`) are with
    /// the product unit's switches, each made by its own module's rule, as
    /// the coordinator makes them; the lamp's language is taken as English.
    struct ProductFlags {
        attention: bool,
        attention_busy: bool,
        name_in_passing_ignored: bool,
        spoken_to: bool,
        by_day: bool,
        heeding: super::HeedingFlags,
    }

    fn product_flags(unit: &std::collections::HashMap<String, String>) -> ProductFlags {
        let var = |name: &str| unit.get(name).map(String::as_str);
        let has = |flags: &[String], flag: &str| flags.iter().any(|given| given == flag);
        let set = |flags: Vec<String>| !flags.is_empty();
        let simple = var(crate::second_provider::SIMPLE_CALL_ENVIRONMENT) == Some("on");
        let unless_simple = |name: &str| {
            crate::second_provider::unless_simple_with(var(name).map(str::to_owned), simple)
        };
        let attention = crate::attention::arguments(var(crate::attention::ENVIRONMENT));
        let spoken_to =
            crate::attention::spoken_to_arguments(var(crate::attention::SPOKEN_TO_ENVIRONMENT));
        let note = crate::called::arguments(
            unless_simple(crate::called::ENVIRONMENT).as_deref(),
            unless_simple(crate::called::BUSY_ENVIRONMENT).as_deref(),
        );
        ProductFlags {
            attention: has(&attention, crate::attention::FLAG),
            attention_busy: has(&attention, crate::attention::BUSY_FLAG),
            name_in_passing_ignored: set(crate::attention::passing_arguments(var(
                crate::attention::PASSING_ENVIRONMENT,
            ))),
            spoken_to: has(&spoken_to, crate::attention::SPOKEN_TO_FLAG),
            by_day: has(&spoken_to, crate::attention::BY_DAY_FLAG),
            heeding: super::HeedingFlags {
                name_or_follow_up: false,
                spoken_stop_ends: set(crate::spoken_stop::arguments(var(
                    crate::spoken_stop::ENVIRONMENT,
                ))),
                going_on_same_one: false,
                turned_away: false,
                name_note: has(&note, crate::called::FLAG)
                    .then_some((has(&note, crate::called::BUSY_FLAG), false)),
            },
        }
    }

    /// The second route as the product runs it (#9963): every switch
    /// `pai-voice.service` sets, read from the unit itself and set by the
    /// worker's own [`super::heeding_by_switches`] and
    /// [`super::heeding_by_flags`], as the lamp's only voice; the eyes given,
    /// not read from the bus. Each switch in `changed` is set to its value
    /// instead of the unit's (`off` turns one the unit sets off), so a test
    /// names how it differs from the product, never an older voice.
    fn product_heeding_with(
        eyes: Arc<crate::speaking_faces::SpeakingFaces>,
        changed: &[(&str, &str)],
    ) -> super::Heeding {
        let mut unit = product_switches();
        for (name, value) in changed {
            unit.insert((*name).to_owned(), (*value).to_owned());
        }
        let product = product_flags(&unit);
        let mut heeding = super::Heeding::new(
            product.attention_busy,
            product.name_in_passing_ignored,
            None,
            None,
        );
        super::heeding_by_switches(&mut heeding, &|name| unit.get(name).cloned());
        super::heeding_by_flags(&mut heeding, product.heeding);
        heeding.as_the_only_voice(product.attention && product.spoken_to, product.by_day);
        heeding.seeing_speaking_faces(eyes, None);
        heeding
    }

    /// The product without `PAI_SIMPLE_CALL`: with it on, as the unit sets
    /// it, one rule decides and every older hold and let-out is set aside
    /// (the product owner, 27 Nov 2026), so a test of an older rule (the
    /// follow-ups, the tied second sign, #7891's said-to-me) turns it off
    /// and keeps every other switch the product sets (#9963).
    const OLDER_RULE: &[(&str, &str)] = &[(crate::second_provider::SIMPLE_CALL_ENVIRONMENT, "off")];

    const SAID_TO_ME_RULE: &[(&str, &str)] = &[
        (crate::second_provider::SIMPLE_CALL_ENVIRONMENT, "off"),
        (crate::said_to_me::ENVIRONMENT, "on"),
    ];

    /// The product unit is read as systemd reads it, one plain `NAME=VALUE`
    /// to an `Environment=` line, and runs the rule at all (#9963).
    #[test]
    fn the_product_unit_sets_one_plain_switch_to_a_line_and_the_rule_on() {
        for line in PRODUCT_UNIT
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("Environment"))
        {
            let pair = line.strip_prefix("Environment=").unwrap_or_default();
            assert!(
                !pair.contains(['"', '\'', ' ', '\\']) && pair.split_once('=').is_some(),
                "{line}: product_switches reads only one plain NAME=VALUE to a line"
            );
        }
        assert!(
            product_flags(&product_switches()).attention,
            "the product unit no longer turns the rule on (PAI_ATTENTION): product_heeding_with judges a voice the lamp does not run"
        );
    }

    /// Every switch that sets how a line is heeded is set at the worker's
    /// start only through [`super::heeding_by_switches`] and
    /// [`super::heeding_by_flags`], which [`product_heeding_with`] runs on the
    /// product unit (#9963). Anything else the start sets on the rule fails
    /// here unless it is listed with why the tests cannot take it from the
    /// unit, so a switch turned on in the unit is on in the tests that day;
    /// and so does a switch the judge reads from the process while judging
    /// ([`judge_reads_only_the_unit`]).
    #[test]
    fn the_start_sets_how_a_line_is_heeded_only_by_the_switches() {
        const SOURCE: &str = include_str!("worker.rs");
        const NOT_FROM_THE_UNIT: &[(&str, &str)] = &[
            (
                "as_the_only_voice",
                "the route's; product_heeding_with sets it from the unit's flags",
            ),
            (
                "telling_another_voice",
                "the other voice's state, shared at the start",
            ),
            (
                "asking_what_is_linked",
                "the services' links, read as each line begins",
            ),
            (
                "joining_by_the_services_prints",
                "the services' voice prints",
            ),
            (
                "opening_the_eyes",
                "reads the eyes from the bus; the tests give them",
            ),
            ("hearing_taps", "reads the head's taps from the bus"),
            ("judging_addressed", "reads the eyes' looks from the bus"),
            ("hear_levels", "reads the ears' levels from the bus"),
            (
                "ruling_by_name_words",
                "reads pai-name's steps from the bus",
            ),
            (
                "reading_the_policy",
                "reads the policy's verdicts from the bus",
            ),
            (
                "following_pai_call",
                "reads pai-call's verdicts from the bus",
            ),
            (
                "hearing_near",
                "reads pai-name's near hearings from the bus",
            ),
            ("words_back", "told of each line"),
            ("line_heard", "told of each line"),
            ("line_voiced", "told of each line"),
            ("gates_by_caller", "asks what heeding_by_switches set"),
            (
                "read_own_acts",
                "reads the bus for the same caller, set in heeding_by_switches",
            ),
            ("keep_unjudged", "told of each line"),
            ("lamp_did", "told of what the lamp did"),
            ("turn_opened", "told of each turn"),
            ("privacy_changed", "told of each privacy change"),
        ];
        let start = SOURCE
            .find(concat!(
                "let heeding = Arc::new(Mutex::new(Heeding::new",
                "("
            ))
            .expect("the start makes the rule");
        let end = start
            + SOURCE[start..]
                .find("\n    }\n")
                .expect("the start's rule ends");
        let set: std::collections::BTreeSet<String> = SOURCE[start..end]
            .lines()
            .filter_map(|line| line.trim_start().strip_prefix("heeding."))
            .map(|call| call.strip_prefix("attention.").unwrap_or(call))
            .map(|call| {
                call.chars()
                    .take_while(|c| c.is_ascii_lowercase() || *c == '_')
                    .collect::<String>()
            })
            .filter(|name: &String| !matches!(name.as_str(), "lock" | "clone"))
            .collect();
        let beside: Vec<&String> = set
            .iter()
            .filter(|name| {
                !NOT_FROM_THE_UNIT
                    .iter()
                    .any(|(known, _)| *known == name.as_str())
            })
            .collect();
        assert!(
            beside.is_empty(),
            "the worker's start sets {beside:?} on the rule beside heeding_by_switches and heeding_by_flags: set it there, so product_heeding_with takes it from the product unit, or list it here with why it cannot"
        );
        judge_reads_only_the_unit();
    }

    /// The functions the walk in [`judge_reads_only_the_unit`] does not go
    /// into, each with why: what they read decides no line's verdict.
    const NOT_JUDGING: &[(&str, &str)] = &[
        (
            "owner_voice::offer",
            "the owner's voice print for the services; no conversation decision reads it",
        ),
        (
            "Heeding::marking_the_line",
            "keeps the line's print for memory (PAI_MEMORY_FOLLOWS_FACE); no verdict reads it",
        ),
        (
            "bus_out::faces_in_view",
            "reads the eyes' faces from the bus, as the start's bus readers do; the tests run none",
        ),
        (
            "Heeding::opening_the_eyes",
            "reads the eyes' looks from the bus at the start; the tests give the eyes their looks, by SpeakingFaces::look, which still reads PAI_FACES_AT_DESK_ONLY from the process (left on #9963)",
        ),
    ];

    /// Switches the judge reads from the process that the product unit
    /// does not set: off on the lamp as in the tests. Each is checked
    /// absent from the unit.
    const NOT_IN_THE_UNIT: &[(&str, &str)] = &[];

    /// A function in the crate's source outside its tests: `Type::name` for
    /// a method, `file::name` for a free function.
    struct Item {
        key: String,
        name: String,
        on: Option<String>,
        file: String,
        body: String,
    }

    /// The functions in `text` (a file whose stem is `file`) outside its
    /// `#[cfg(test)]` items, read by rustfmt's indent: each ends at the
    /// first `}` at its own indent.
    fn source_items(file: &str, text: &str) -> Vec<Item> {
        let lines: Vec<&str> = text.lines().collect();
        let mut items = Vec::new();
        let mut on: Option<String> = None;
        let mut at = 0;
        while at < lines.len() {
            let line = lines[at];
            let indent = &line[..line.len() - line.trim_start().len()];
            if line.trim() == "#[cfg(test)]" {
                let mut item = at + 1;
                while lines
                    .get(item)
                    .is_some_and(|l| l.trim_start().starts_with("#["))
                {
                    item += 1;
                }
                if lines.get(item).is_none_or(|l| l.trim_end().ends_with(';')) {
                    at = item + 1;
                    continue;
                }
                let end = format!("{indent}}}");
                at = (item..lines.len())
                    .find(|&l| lines[l] == end)
                    .map_or(lines.len(), |l| l + 1);
                continue;
            }
            if line == "}" {
                on = None;
            }
            if let Some(rest) = line.strip_prefix("impl") {
                let rest = rest.strip_prefix('<').map_or(rest, |generic| {
                    generic.split_once('>').map_or("", |(_, after)| after)
                });
                let rest = rest.split_once(" for ").map_or(rest, |(_, ty)| ty);
                let ty: String = rest
                    .trim_start()
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !ty.is_empty() {
                    on = Some(ty);
                }
            }
            let head = line.trim_start();
            let head = head
                .strip_prefix("pub ")
                .or_else(|| {
                    head.strip_prefix("pub(")
                        .and_then(|rest| rest.split_once(") ").map(|(_, after)| after))
                })
                .unwrap_or(head);
            let head = head.strip_prefix("const ").unwrap_or(head);
            if let Some(rest) = head.strip_prefix("fn ")
                && !line.trim_end().ends_with(';')
            {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                let end = format!("{indent}}}");
                let last = if line.trim_end().ends_with('}') {
                    at
                } else {
                    (at..lines.len())
                        .find(|&l| lines[l] == end)
                        .unwrap_or(lines.len() - 1)
                };
                let body: Vec<&str> = lines[at + 1..=last]
                    .iter()
                    .copied()
                    .filter(|l| !l.trim_start().starts_with("//"))
                    .collect();
                let on = if indent.is_empty() { None } else { on.clone() };
                items.push(Item {
                    key: format!("{}::{name}", on.as_deref().unwrap_or(file)),
                    name,
                    on,
                    file: file.to_owned(),
                    body: body.join("\n"),
                });
            }
            at += 1;
        }
        items
    }

    /// The calls in `body`: `(None, name)` for `name(`, `(Some("."), name)`
    /// for `.name(`, `(Some(path), name)` for `path::name(`.
    fn calls_in(body: &str) -> Vec<(Option<String>, String)> {
        let bytes = body.as_bytes();
        let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
        let mut calls = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            if !word(bytes[at]) || (at > 0 && word(bytes[at - 1])) {
                at += 1;
                continue;
            }
            let start = at;
            while at < bytes.len() && word(bytes[at]) {
                at += 1;
            }
            if bytes.get(at) != Some(&b'(') {
                continue;
            }
            let name = body[start..at].to_owned();
            let path = if start >= 1 && bytes[start - 1] == b'.' {
                Some(".".to_owned())
            } else if start >= 2 && &body[start - 2..start] == "::" {
                let end = start - 2;
                let mut from = end;
                while from > 0 && word(bytes[from - 1]) {
                    from -= 1;
                }
                Some(body[from..end].to_owned())
            } else {
                None
            };
            calls.push((path, name));
        }
        calls
    }

    /// No switch the judge can reach is read from the process while it
    /// judges, beside [`NOT_JUDGING`] and [`NOT_IN_THE_UNIT`]: each is held
    /// on the rule from [`super::heeding_by_switches`], so the tests judge
    /// with the product unit's (#9963). The walk starts at every method of
    /// the rule ([`super::Heeding`]) and follows its calls over the crate's
    /// source, outside its tests: a method by name on the rule, its
    /// attention or the eyes' faces; a free function by its module's name,
    /// its file's, or the file's `use`. A call through another type's method
    /// is not followed.
    fn judge_reads_only_the_unit() {
        const JUDGE: [&str; 3] = ["Heeding", "Attention", "SpeakingFaces"];
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        let mut dirs = vec![src.clone()];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).expect("the crate's source") {
                let path = entry.expect("a source entry").path();
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default();
                if path.is_dir() {
                    if name != "tests" {
                        dirs.push(path);
                    }
                } else if name.ends_with(".rs")
                    && name != "tests.rs"
                    && !name.ends_with("_tests.rs")
                {
                    files.push(path);
                }
            }
        }
        let mut items = Vec::new();
        let mut uses: std::collections::HashMap<String, Vec<String>> = Default::default();
        let mut parent: std::collections::HashMap<String, String> = Default::default();
        for path in &files {
            let text = std::fs::read_to_string(path).expect("a source file");
            let file = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_owned();
            let up = path
                .parent()
                .filter(|dir| *dir != src)
                .and_then(|dir| dir.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("crate")
                .to_owned();
            parent.insert(file.clone(), up);
            let mut used = Vec::new();
            let mut in_use = false;
            for line in text.lines() {
                let head = line.strip_prefix("pub ").unwrap_or(line);
                in_use |= head.starts_with("use ");
                if in_use {
                    used.extend(
                        line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                            .filter(|w| !w.is_empty())
                            .map(str::to_owned),
                    );
                    in_use = !line.trim_end().ends_with(';');
                }
            }
            uses.entry(file.clone()).or_default().extend(used);
            items.extend(source_items(&file, &text));
        }
        let reads =
            |item: &Item| item.body.contains("env::var(") || item.body.contains("env::var_os(");
        let callees = |item: &Item| -> Vec<usize> {
            let mut to = Vec::new();
            for (path, name) in calls_in(&item.body) {
                to.extend(items.iter().enumerate().filter_map(|(at, callee)| {
                    if callee.name != name {
                        return None;
                    }
                    let found = match (path.as_deref(), callee.on.as_deref()) {
                        (Some("."), Some(ty)) => JUDGE.contains(&ty),
                        (Some("Self"), Some(ty)) => {
                            callee.file == item.file && item.on.as_deref() == Some(ty)
                        }
                        (Some("super"), None) => parent.get(&item.file) == Some(&callee.file),
                        (Some(module), None) => module == callee.file,
                        (None, None) => {
                            callee.file == item.file
                                || uses
                                    .get(&item.file)
                                    .is_some_and(|used| used.contains(&name))
                        }
                        _ => false,
                    };
                    found.then_some(at)
                }));
            }
            to
        };
        let mut from: std::collections::HashMap<usize, Option<usize>> = Default::default();
        let mut queue: Vec<usize> = (0..items.len())
            .filter(|&at| items[at].on.as_deref() == Some("Heeding") && items[at].file == "worker")
            .collect();
        assert!(queue.len() > 50, "the walk finds the rule's methods");
        for &at in &queue {
            from.insert(at, None);
        }
        let not_judging = |key: &str| NOT_JUDGING.iter().any(|(known, _)| *known == key);
        let mut stopped = std::collections::BTreeSet::new();
        while let Some(at) = queue.pop() {
            if not_judging(&items[at].key) {
                stopped.insert(items[at].key.clone());
                continue;
            }
            for next in callees(&items[at]) {
                if let std::collections::hash_map::Entry::Vacant(entry) = from.entry(next) {
                    entry.insert(Some(at));
                    queue.push(next);
                }
            }
        }
        let chain = |mut at: usize| {
            let mut keys = vec![items[at].key.clone()];
            while let Some(Some(by)) = from.get(&at) {
                at = *by;
                keys.push(items[at].key.clone());
            }
            keys.join(" <- ")
        };
        let read: std::collections::BTreeMap<String, String> = from
            .keys()
            .filter(|&&at| reads(&items[at]) && !not_judging(&items[at].key))
            .map(|&at| (items[at].key.clone(), chain(at)))
            .collect();
        let beside: Vec<&String> = read
            .iter()
            .filter(|(key, _)| !NOT_IN_THE_UNIT.iter().any(|(known, _)| known == key))
            .map(|(_, chain)| chain)
            .collect();
        assert!(
            beside.is_empty(),
            "the judge reads the process's environment in {beside:#?}: hold the switch on the rule from heeding_by_switches, so product_heeding_with takes it from the product unit, or list it here with why"
        );
        for (key, switch) in NOT_IN_THE_UNIT {
            assert!(
                read.contains_key(*key),
                "{key} no longer reads the environment for the judge: take it off NOT_IN_THE_UNIT"
            );
            assert!(
                !PRODUCT_UNIT
                    .lines()
                    .any(|line| line.trim().starts_with(&format!("Environment={switch}="))),
                "the product unit sets {switch}, which {key} reads from the process while judging: hold it on the rule from heeding_by_switches"
            );
        }
        for (key, _) in NOT_JUDGING {
            assert!(
                stopped.contains(*key),
                "the judge no longer reaches {key}: take it off NOT_JUDGING"
            );
        }
    }

    /// #7891 fault 3 (lamp-74ff, 19 Nov 11:16:37, request 151): "They can
    /// do a and terminal. Hey. I terminate. Okay.", meeting talk across the
    /// table with no name and no window, was let through as "said to the
    /// lamp, facing and seen speaking" on one look of a speaking face (pitch
    /// -18, looking). With the said-to-me rule on it needs at least
    /// `said_to_me::FACING_LOOKS` looks reading the turned face speaking
    /// while facing. Three looks pass; "Hey, Lamp. What is one plus one?"
    /// (10:56:45) and a "Yes." while the lamp waits for one pass on one.
    #[test]
    fn with_said_to_me_facing_alone_needs_two_speaking_looks() {
        use pai_msgs::SpeakingState::{No, Yes};
        let _one = crate::provider_worker::tests::one_thread();
        let judged = |spoken: usize, words: &str| {
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let (now, now_us) = (Instant::now(), monotonic_us());
            let looks: Vec<[ProductFace; 1]> = (0..5)
                .map(|look| {
                    let state = if look < spoken { Yes } else { No };
                    [("f1", Some(state), Some(-18.0), Some(true))]
                })
                .collect();
            let looks: Vec<&[ProductFace]> = looks.iter().map(|look| &look[..]).collect();
            product_looks(&eyes, now, 200, &looks, &mut 0);
            let mut heeding = product_heeding_with(eyes, SAID_TO_ME_RULE);
            let verdict = heeding.heed_signs(
                151,
                (now_us, now_us + 2_200_000),
                words,
                turned_signs(crate::room_told::Room::Unknown),
            );
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            verdict
        };
        let meeting = "They can do a and terminal. Hey. I terminate. Okay.";
        assert!(judged(1, meeting).is_some(), "request 151, one look");
        assert!(
            judged(1, "What time works for you?").is_some(),
            "a question, one look"
        );
        assert_eq!(judged(3, meeting), None, "three looks");
        assert_eq!(
            judged(1, "Hey, Lamp. What is one plus one?"),
            None,
            "named in its words"
        );
        assert_eq!(
            crate::said_to_me::awaiting_yes(true, || judged(1, "Yes.")),
            None,
            "a yes awaited"
        );
    }

    /// Fifth's P3 on #8093 (#8092, a meeting): in a conversation's window, a
    /// line with no look and only a weak false hearing of the name in its
    /// sound (#7891 saw 0.939) stood as named, so `PAI_NAME_SIGN_TIED`'s
    /// no-look hold was never read; it was answered and renewed the window.
    /// With the switch, a hearing under `attention::NEAR_SCORE` is no name
    /// for `said_to_me`: held, so not played and renewing nothing. A hearing
    /// at `NEAR_SCORE` or more, or words calling the lamp, still stand; the
    /// switch off, as before.
    #[test]
    fn with_the_sign_tied_a_weak_hearing_in_the_window_is_no_name_without_a_look() {
        let _one = crate::provider_worker::tests::one_thread();
        // `PAI_FOLLOW_UPS`, on in the product, takes every line in the
        // window as a follow-up before the sign-tied hold is read
        // (`said_to_me::judge`, #9963): the rule is judged with it off.
        let judged_with = |follow_ups: &str, tied: bool, score: f32, words: &str| {
            // Eyes on, nobody in view: no look.
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let now_us = monotonic_us();
            let mut changed: Vec<(&str, &str)> = OLDER_RULE.to_vec();
            changed.push((crate::said_to_me::FOLLOW_UPS, follow_ups));
            let mut heeding = product_heeding_with(eyes, &changed);
            heeding.attention.tie_the_second_sign(tied);
            let signs = super::Signs {
                going_on: true,
                turned: Some(false),
                names: vec![(now_us + 2_000_000, score)],
                ..turned_signs(crate::room_told::Room::Busy)
            };
            let verdict = heeding.heed_signs(5, (now_us, now_us + 3_400_000), words, signs);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            verdict
        };
        let judged = |tied: bool, score: f32, words: &str| judged_with("off", tied, score, words);
        let meeting = "We should move the review to Thursday then.";
        assert!(judged(true, 0.94, meeting).is_some(), "a weak hearing");
        assert_eq!(
            judged_with("on", true, 0.94, meeting),
            None,
            "with the product's follow-ups, a follow-up"
        );
        assert_eq!(
            judged(true, crate::attention::NEAR_SCORE, meeting),
            None,
            "a near hearing"
        );
        assert_eq!(
            judged(true, 0.94, "Lamp, what time is it now?"),
            None,
            "its words call the lamp"
        );
        assert_eq!(judged(false, 0.94, meeting), None, "off");
    }

    /// #7891, talking to a screen or a call while facing the lamp, and a
    /// meeting across the table (the first builder at 11:20, V2's ruling at
    /// 12:06): once a line has shown a second voice in the room since the
    /// lamp last spoke and within `room_told::BUSY_ENDS_AFTER_US` (180 s), a
    /// line out of the window passes on facing alone no more, whatever the
    /// facing. A second voice is a line the face in view was read silent
    /// through (the call's far side, its mouth closed), or one two faces
    /// were seen speaking (two people across the lamp). Faces and looks
    /// only, no voice print. The name in the words, the window, a yes
    /// awaited, a person alone, an earlier line's mouth unread (unknown
    /// holds nothing), a lip smack, or the lamp having spoken since, pass.
    #[test]
    fn with_said_to_me_after_a_second_voice_facing_alone_is_held() {
        use pai_msgs::SpeakingState::{No, Unknown, Yes};
        let _one = crate::provider_worker::tests::one_thread();
        let face = |state| [("f1", Some(state), Some(0.0), Some(true))];
        let (still, talks, unread) = (face(No), face(Yes), face(Unknown));
        let two: [ProductFace; 2] = [
            ("f1", Some(Yes), Some(0.0), Some(true)),
            ("f2", Some(Yes), Some(0.0), Some(true)),
        ];
        // An earlier line, `before`, 3 s, its words `then`; the lamp's words
        // ending after it with `spoke`; then the facing line, seen speaking
        // in every look, `going_on` or not.
        let judged =
            |before: &[ProductFace], then: &str, spoke: bool, going_on: bool, words: &str| {
                let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
                let (now, now_us) = (Instant::now(), monotonic_us());
                let mut seq = 0;
                product_looks(&eyes, now, 200, &[before; 6], &mut seq);
                product_looks(&eyes, now, 4_200, &[&talks[..]; 5], &mut seq);
                let mut heeding = product_heeding_with(eyes, SAID_TO_ME_RULE);
                let earlier = heeding.heed_signs(
                    150,
                    (now_us, now_us + 2_600_000),
                    then,
                    turned_signs(crate::room_told::Room::Unknown),
                );
                if spoke {
                    heeding.lamp_did(crate::second_provider::Did::Said(150, now_us + 3_000_000));
                }
                let signs = super::Signs {
                    going_on,
                    ..turned_signs(crate::room_told::Room::Unknown)
                };
                let verdict =
                    heeding.heed_signs(151, (now_us + 4_000_000, now_us + 6_200_000), words, signs);
                *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
                (earlier, verdict)
            };
        let far_side = "Can you hear me now? The line is bad.";
        let asks = "What time works for you tomorrow?";
        assert!(
            judged(&still, far_side, false, false, asks).1.is_some(),
            "a voice with no mouth, then facing"
        );
        assert!(
            judged(&two, "So we ship it on Friday then.", false, false, asks)
                .1
                .is_some(),
            "two faces speaking, then facing"
        );
        assert_eq!(
            judged(&still, far_side, false, false, "Hey Lamp, what time is it?").1,
            None,
            "named in its words"
        );
        assert_eq!(
            judged(&still, far_side, false, true, asks).1,
            None,
            "in the window"
        );
        assert_eq!(
            crate::said_to_me::awaiting_yes(true, || judged(
                &still, far_side, false, false, "Yes."
            )
            .1),
            None,
            "a yes awaited"
        );
        assert_eq!(
            judged(&talks, "I need to buy some milk today.", false, false, asks).1,
            None,
            "alone"
        );
        assert_eq!(
            judged(&unread, far_side, false, false, asks).1,
            None,
            "the earlier mouth unread"
        );
        assert_eq!(
            judged(&still, "Mm.", false, false, asks).1,
            None,
            "a lip smack"
        );
        assert_eq!(
            judged(&still, far_side, true, false, asks).1,
            None,
            "the lamp spoke since"
        );
    }

    /// #7891, the name heard only in the room's sound (lamp-74ff, 19 Nov
    /// 11:14:39, request 140, 17 words of meeting talk, the turned face read
    /// speaking and looking away; and head down over a phone, G1): with
    /// the said-to-me rule on, a name heard mid-line in the sound, not in the
    /// words, should not exempt the line from the face rule, so the line is
    /// held and the face is no second sign for the name. Closed by
    /// Seventh's `said_to_me::named` fix (a sound-only name no longer
    /// stands); kept here so it passes once both land.
    #[test]
    #[ignore = "passes with Seventh's named() fix (#7891)"]
    fn with_said_to_me_a_name_heard_only_in_the_sound_keeps_the_face_rule() {
        use pai_msgs::SpeakingState::Yes;
        let _one = crate::provider_worker::tests::one_thread();
        let judged = |pitch: f32, looking: Option<bool>, words: &str| {
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let (now, now_us) = (Instant::now(), monotonic_us());
            let face = [("f1", Some(Yes), Some(pitch), looking)];
            product_looks(&eyes, now, 200, &[&face[..]; 8], &mut 0);
            let mut heeding = product_heeding_with(eyes, SAID_TO_ME_RULE);
            let signs = super::Signs {
                names: vec![(now_us + 1_800_000, 0.95)],
                ..turned_signs(crate::room_told::Room::Busy)
            };
            let verdict = heeding.heed_signs(140, (now_us, now_us + 3_400_000), words, signs);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            verdict
        };
        let meeting = "I'm definitely not... Wait. Wait. Wait. Wait. Wait. Wait. Attached that I'll show that the layout would...";
        assert!(judged(-14.0, Some(false), meeting).is_some(), "request 140");
        assert!(
            judged(40.0, None, "Can you send it to her now?").is_some(),
            "head down, a sound name"
        );
        assert_eq!(
            judged(40.0, None, "Lamp, send it to her."),
            None,
            "the name in its words"
        );
    }

    /// #7891, head down over a phone, talking into it (V2 at 12:04, the
    /// proposal's G2): with the said-to-me rule on, out of the window, the turned
    /// face read speaking in four looks, 40 degrees down in three and 10 in
    /// the newest, is head down over the line: held. Its newest look alone
    /// read it facing. "Lamp, send it to her." head down, and a "Yes." while
    /// the lamp waits for one, pass.
    #[test]
    fn with_said_to_me_a_head_down_line_is_read_over_its_looks() {
        use pai_msgs::SpeakingState::Yes;
        let _one = crate::provider_worker::tests::one_thread();
        let judged = |words: &str| {
            let eyes = Arc::new(crate::speaking_faces::SpeakingFaces::default());
            let (now, now_us) = (Instant::now(), monotonic_us());
            let down = |pitch: f32| [("f1", Some(Yes), Some(pitch), None)];
            let (low, level) = (down(40.0), down(10.0));
            product_looks(&eyes, now, 200, &[&low[..], &low, &low, &level], &mut 0);
            let mut heeding = product_heeding_with(eyes, SAID_TO_ME_RULE);
            let verdict = heeding.heed_signs(
                9,
                (now_us, now_us + 1_800_000),
                words,
                turned_signs(crate::room_told::Room::Unknown),
            );
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            verdict
        };
        assert!(
            judged("Can you send it to her now?").is_some(),
            "40/40/40/10"
        );
        assert_eq!(judged("Lamp, send it to her."), None, "named");
        assert_eq!(
            crate::said_to_me::awaiting_yes(true, || judged("Yes.")),
            None,
            "a yes awaited"
        );
    }

    /// `PAI_JOIN_CUT_WORDS`: one person said a line cut short and the line
    /// that cut it when their prints are alike, or, with no print to tell,
    /// when one face, the same, was seen speaking each. Two voices are two
    /// people whatever the eyes saw; a print still to come is waited for.
    #[test]
    fn one_person_said_both_lines_by_voice_or_by_one_face() {
        use crate::second_provider::Heard;
        // Prints by the line's first sample: 1 one voice, -1 another, 2 a
        // middling likeness to the first (cosine 0.5); held back while `slow`.
        #[derive(Default)]
        struct Voice {
            slow: bool,
            waiting: std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>,
        }
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                let print = match samples[0] {
                    1 => vec![1.0, 0.0],
                    2 => vec![0.5, 0.866],
                    _ => vec![0.0, 1.0],
                };
                self.waiting.push_back((request, Ok(print)));
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                if self.slow {
                    return None;
                }
                self.waiting.pop_front()
            }
        }
        let line = |heeding: &mut Heeding, request: u64, voice: i16| {
            heeding.hear(
                request,
                Heard::Began {
                    over_the_lamps_voice: false,
                },
            );
            heeding.hear(request, Heard::Samples(&[voice; 48_000]));
            heeding.hear(request, Heard::Ended);
        };
        let faces = |heeding: &mut Heeding, request: u64, faces: &[&str]| {
            heeding.spoke.push_back((
                request,
                faces.iter().map(|face| (*face).to_owned()).collect(),
            ));
        };
        let voiced = |slow: bool| {
            let mut heeding = Heeding::new(true, true, None, None);
            heeding.checking_the_voice(Box::new(Voice {
                slow,
                ..Voice::default()
            }));
            heeding
        };
        // The same voice: one person.
        let mut heeding = voiced(false);
        line(&mut heeding, 1, 1);
        line(&mut heeding, 2, 1);
        assert_eq!(heeding.same_speaker(1, 2), Joined::Same(SAME_VOICE_JOINS));
        // The same voice, but the eyes saw two faces: two people (the review
        // of #2620), each line's face another, or two faces on one line.
        let two = Joined::Not("two faces were seen speaking them".to_owned());
        for (first, second) in [(&["a"][..], &["b"][..]), (&["a"][..], &["a", "b"][..])] {
            let mut heeding = voiced(false);
            line(&mut heeding, 1, 1);
            line(&mut heeding, 2, 1);
            faces(&mut heeding, 1, first);
            faces(&mut heeding, 2, second);
            assert_eq!(heeding.same_speaker(1, 2), two, "{first:?} {second:?}");
        }
        // Two faces on one line whose other line's record is gone (cleared by
        // a camera change, the prints kept), either way round: two people,
        // whatever the voices say.
        for (cut, current) in [(None, Some(&["a", "b"][..])), (Some(&["a", "b"][..]), None)] {
            let mut heeding = voiced(false);
            line(&mut heeding, 1, 1);
            line(&mut heeding, 2, 1);
            if let Some(seen) = cut {
                faces(&mut heeding, 1, seen);
            }
            if let Some(seen) = current {
                faces(&mut heeding, 2, seen);
            }
            assert_eq!(heeding.same_speaker(1, 2), two, "{cut:?} {current:?}");
        }
        // A camera closed or a mute since: no face is kept to join on.
        let mut heeding = Heeding::new(true, true, None, None);
        faces(&mut heeding, 1, &["a"]);
        faces(&mut heeding, 2, &["a"]);
        heeding.privacy_changed();
        assert!(matches!(heeding.same_speaker(1, 2), Joined::Not(_)));
        // Two voices: two people, though one face was seen speaking both.
        let mut heeding = voiced(false);
        line(&mut heeding, 1, 1);
        line(&mut heeding, 2, -1);
        faces(&mut heeding, 1, &["a"]);
        faces(&mut heeding, 2, &["a"]);
        assert_eq!(
            heeding.same_speaker(1, 2),
            Joined::Not("two voices (cosine 0.00)".to_owned())
        );
        // A middling likeness tells nothing: the face does.
        let mut heeding = voiced(false);
        line(&mut heeding, 1, 1);
        line(&mut heeding, 2, 2);
        assert_eq!(
            heeding.same_speaker(1, 2),
            Joined::Not(
                "a likeness between the bars (cosine 0.50), and no eyes read; nothing kept of the room at request 1"
                    .to_owned()
            )
        );
        faces(&mut heeding, 1, &["a"]);
        faces(&mut heeding, 2, &["a"]);
        assert_eq!(heeding.same_speaker(1, 2), Joined::Same(SAME_FACE_JOINS));
        // A print still to come: waited for, with the face's why for after.
        let mut heeding = voiced(true);
        line(&mut heeding, 1, 1);
        line(&mut heeding, 2, 1);
        assert_eq!(
            heeding.same_speaker(1, 2),
            Joined::Coming(Box::new(Joined::Not(
                "no eyes read; nothing kept of the room at request 1".to_owned()
            )))
        );
        faces(&mut heeding, 1, &["a"]);
        faces(&mut heeding, 2, &["a"]);
        assert_eq!(
            heeding.same_speaker(1, 2),
            Joined::Coming(Box::new(Joined::Same(SAME_FACE_JOINS)))
        );
        // No voice check: the eyes alone. One face, the same, each time.
        let unvoiced = |first: &[&str], second: &[&str]| {
            let mut heeding = Heeding::new(true, true, None, None);
            faces(&mut heeding, 1, first);
            faces(&mut heeding, 2, second);
            heeding.same_speaker(1, 2)
        };
        assert_eq!(unvoiced(&["a"], &["a"]), Joined::Same(SAME_FACE_JOINS));
        // Each refusal says what was missing, for the journal.
        let nothing = Joined::Not(
            "no voice check, and no eyes read; nothing kept of the room at request 1".to_owned(),
        );
        assert_eq!(unvoiced(&["a"], &["b"]), two, "two faces");
        assert_eq!(unvoiced(&["a"], &["a", "b"]), two, "another face spoke too");
        assert_eq!(unvoiced(&[], &["a"]), nothing, "nobody seen speaking");
        assert_eq!(
            Heeding::new(true, true, None, None).same_speaker(1, 2),
            nothing,
            "nothing known"
        );
        let mut heeding = voiced(false);
        line(&mut heeding, 1, 1);
        assert_eq!(
            heeding.same_speaker(1, 2),
            Joined::Not(
                "request 2 has no voice print (too short, or begun over the lamp's sound), and no eyes read; nothing kept of the room at request 1"
                    .to_owned()
            )
        );
    }

    /// #8003 (lamp-9adf, 19 Nov, night rest, no face in view): one person's
    /// long request, heard as five lines, lost its first four to the join,
    /// as the product's prints are the linked services' alone
    /// (`PAI_SAME_VOICE_FOR=services`). With `PAI_JOIN_SAME_VOICE` the
    /// join reads them: the same voice joins with no face in view in a busy
    /// room, two voices never join, a likeness between the bars tells
    /// nothing, and a print still to come is waited for. Without it, as
    /// before: no voice check.
    #[test]
    fn with_its_switch_the_join_reads_the_services_prints_in_the_dark() {
        use crate::room_told::Room::Busy;
        use crate::second_provider::Heard;
        // Prints by the line's first sample: 1 one voice, -1 another, 2 a
        // middling likeness to the first (cosine 0.5); held back while `slow`.
        struct Voice {
            slow: bool,
            waiting: std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>,
        }
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                let print = match samples[0] {
                    1 => vec![1.0, 0.0],
                    2 => vec![0.5, 0.866],
                    _ => vec![0.0, 1.0],
                };
                self.waiting.push_back((request, Ok(print)));
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                if self.slow {
                    return None;
                }
                self.waiting.pop_front()
            }
        }
        // Requests 1 and 2 judged with no face in view in a busy room, their
        // sound printed for the services only, with the join's switch or not.
        let dark = |name: &str, voices: [i16; 2], slow: bool, switch: bool| {
            let mut heeding = judged_in_rooms(name, [Some(0), Some(0)], Busy);
            heeding.checking_the_voice_for_services(Box::new(Voice {
                slow,
                waiting: Default::default(),
            }));
            if switch {
                heeding.joining_by_the_services_prints();
            }
            for (request, voice) in (1..).zip(voices) {
                heeding.hear_for_services(
                    request,
                    Heard::Began {
                        over_the_lamps_voice: false,
                    },
                );
                heeding.hear_for_services(request, Heard::Samples(&[voice; 48_000]));
                heeding.hear_for_services(request, Heard::Ended);
            }
            heeding.same_speaker(1, 2)
        };
        let looks =
            "no face in view at request 1's end, no face in view at request 2's, in a busy room";
        assert_eq!(
            dark("sv1", [1, 1], false, true),
            Joined::Same(SAME_VOICE_JOINS),
            "one voice in the dark"
        );
        assert_eq!(
            dark("sv2", [1, -1], false, true),
            Joined::Not("two voices (cosine 0.00)".to_owned()),
            "two voices"
        );
        assert_eq!(
            dark("sv3", [1, 2], false, true),
            Joined::Not(format!(
                "a likeness between the bars (cosine 0.50), and no one face was seen speaking both; {looks}"
            )),
            "too weak to judge"
        );
        assert!(
            matches!(dark("sv4", [1, 1], true, true), Joined::Coming(_)),
            "a print still to come"
        );
        assert_eq!(
            dark("sv5", [1, 1], false, false),
            Joined::Not(format!(
                "no voice check, and no one face was seen speaking both; {looks}"
            )),
            "the switch off: no rule reads the services' prints"
        );
    }

    /// #8555 (kit-8022 r12 on lamp-52e6, 25 Nov 02:13): "Hey Lamp, compare
    /// the prices of three new laptops in five shops, then tell me which one
    /// to buy." cut in two, no face in view, the pieces' voices at 0.49 (and
    /// 0.67 on 23 Nov). In the band with no face, the pieces join when the
    /// first called the lamp; not when it didn't, and never under 0.30.
    #[test]
    fn in_the_band_with_no_face_cut_words_join_when_the_first_piece_called_the_lamp() {
        use crate::room_told::Room::Busy;
        use crate::second_provider::Heard;
        // A print at the line's first sample's hundredths of cosine to the
        // first voice ([1, 0]); 100 is that voice.
        struct Voice(std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>);
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                let cosine = f32::from(samples[0]) / 100.0;
                let print = vec![cosine, (1.0 - cosine * cosine).sqrt()];
                self.0.push_back((request, Ok(print)));
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                self.0.pop_front()
            }
        }
        let first = "Hey Lamp, compare the prices of three new laptops in five shops,";
        let tail = "then tell me which one to buy.";
        let split_ruled = |name: &str, opening: &str, cosine: i16, ruled: Option<u64>| {
            let mut heeding =
                judged_saying(name, &[Some(0), Some(0)], Busy, &[opening, tail], ruled);
            heeding.checking_the_voice_for_the_join(Box::new(Voice(Default::default())));
            for (request, voice) in (1..).zip([100, cosine]) {
                heeding.hear_for_services(
                    request,
                    Heard::Began {
                        over_the_lamps_voice: false,
                    },
                );
                heeding.hear_for_services(request, Heard::Samples(&[voice; 48_000]));
                heeding.hear_for_services(request, Heard::Ended);
            }
            heeding.same_speaker(1, 2)
        };
        let split =
            |name: &str, opening: &str, cosine: i16| split_ruled(name, opening, cosine, None);
        let called = |cosine: &str| {
            Joined::NoSecond(format!(
                "the first piece called the lamp, cosine {cosine}, no face in view"
            ))
        };
        assert_eq!(split("cb1", first, 49), called("0.49"), "r12's pair");
        assert_eq!(split("cb2", first, 67), called("0.67"), "23 Nov's pair");
        assert_eq!(
            split("cb3", "compare the prices of three new laptops in five shops,", 49),
            Joined::Not(
                "a likeness between the bars (cosine 0.49), and no one face was seen speaking both; no face in view at request 1's end, no face in view at request 2's, in a busy room"
                    .to_owned()
            ),
            "the first piece not addressed"
        );
        assert_eq!(
            split("cb4", first, 25),
            Joined::Not("two voices (cosine 0.25)".to_owned()),
            "under 0.30, never"
        );
        // Simulate the former veto of "Hey Man," a
        // stand-in the text alone accepts. The veto prevents a band join.
        let stand_in = "Hey Man, compare the prices of three new laptops in five shops,";
        assert_eq!(
            split("cb6", stand_in, 49),
            called("0.49"),
            "a stand-in, not ruled"
        );
        assert_eq!(
            split_ruled(
                "cb5",
                stand_in,
                49,
                Some(1)
            ),
            Joined::Not(
                "a likeness between the bars (cosine 0.49), and no one face was seen speaking both; no face in view at request 1's end, no face in view at request 2's, in a busy room"
                    .to_owned()
            ),
            "the first piece ruled not the name"
        );
    }

    /// #8003 in the product's private room (`PAI_PRIVATE_ROOM=on`), where
    /// the services' child is not started: with `PAI_JOIN_SAME_VOICE` a
    /// child starts for the join alone, the same voice's pieces join with no
    /// face in view, two voices don't, and the services' judge still sees
    /// no print. Without the switch, no child, as before.
    #[test]
    fn in_the_private_room_the_join_starts_its_own_voice_check() {
        use crate::room_told::Room::Busy;
        use crate::second_provider::Heard;
        // Prints by the line's first sample: 1 one voice, any other another.
        struct Voice(std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>);
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                let print = if samples[0] == 1 {
                    vec![1.0, 0.0]
                } else {
                    vec![0.0, 1.0]
                };
                self.0.push_back((request, Ok(print)));
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                self.0.pop_front()
            }
        }
        let start = |_: PathBuf| {
            Ok(Box::new(Voice(Default::default())) as Box<dyn crate::same_voice::Printer>)
        };
        crate::person::set_private_room_for_test(Some(true));
        let dark = |name: &str, voices: [i16; 2], join: bool| {
            let heeding = Arc::new(Mutex::new(judged_in_rooms(name, [Some(0), Some(0)], Busy)));
            let model = Some(PathBuf::from("/nonexistent/model.onnx"));
            let printing =
                super::checking_the_voice_for(&heeding, model.clone(), true, (true, true), start);
            assert_eq!(
                printing,
                super::Printing::None,
                "the private room: no services' child"
            );
            let printing =
                super::checking_the_voice_for_the_join(&heeding, printing, (join, model), start);
            let hook = super::hearing_hook(
                &heeding,
                false,
                false,
                printing == super::Printing::ForTheJoin,
            );
            assert_eq!(hook.is_some(), join);
            for (request, voice) in (1..).zip(voices) {
                if let Some(hook) = &hook {
                    hook(
                        request,
                        Heard::Began {
                            over_the_lamps_voice: false,
                        },
                    );
                    hook(request, Heard::Samples(&[voice; 48_000]));
                    hook(request, Heard::Ended);
                }
            }
            let mut heeding = heeding.lock().unwrap();
            assert!(
                heeding.services_voices().is_none(),
                "the services see no print"
            );
            assert!(heeding.voices.is_none(), "no other rule's print");
            (printing, heeding.same_speaker(1, 2))
        };
        let joined = dark("pr1", [1, 1], true);
        let two = dark("pr2", [1, -1], true);
        let off = dark("pr3", [1, 1], false);
        crate::person::set_private_room_for_test(None);
        assert_eq!(
            joined,
            (super::Printing::ForTheJoin, Joined::Same(SAME_VOICE_JOINS)),
            "one voice in the dark, in the private room"
        );
        assert_eq!(
            two,
            (
                super::Printing::ForTheJoin,
                Joined::Not("two voices (cosine 0.00)".to_owned())
            )
        );
        assert_eq!(off.0, super::Printing::None, "the switch off: no child");
        assert!(matches!(off.1, Joined::Not(_)));
        // The switch takes effect only with a join to read it, the prints
        // the services' alone.
        assert!(super::join_same_voice(true, true, true));
        assert!(!super::join_same_voice(false, true, true));
        assert!(!super::join_same_voice(true, false, true));
        assert!(!super::join_same_voice(true, true, false));
    }

    /// The rule as `PAI_JOIN_CUT_WORDS` runs it, with the eyes read but no
    /// face seen speaking and no voice check, as on lamp-4ace on 22 Oct:
    /// requests 1 and 2 judged in `room`, each with the eyes' newest look
    /// holding `in_view` faces just before (none: no fresh look, as with the
    /// camera closed), on a bus of its own named `name`.
    fn judged_in_rooms(
        name: &str,
        in_view: [Option<usize>; 2],
        room: crate::room_told::Room,
    ) -> Heeding {
        judged_lines(name, &in_view, room)
    }

    /// [`judged_in_rooms`] for as many lines as `in_view` has, requests 1
    /// on.
    fn judged_lines(
        name: &str,
        in_view: &[Option<usize>],
        room: crate::room_told::Room,
    ) -> Heeding {
        judged_saying(
            name,
            in_view,
            room,
            &vec!["What's the weather like"; in_view.len()],
            None,
        )
    }

    /// [`judged_lines`], each line heard as its `words`; `ruled`, the line
    /// given a simulated near-name veto before it was judged.
    fn judged_saying(
        name: &str,
        in_view: &[Option<usize>],
        room: crate::room_told::Room,
        words: &[&str],
        ruled: Option<u64>,
    ) -> Heeding {
        use pai_msgs::{Face, Faces};
        // A short root: a Unix socket's address holds 103 bytes.
        let root = std::path::PathBuf::from(format!("/tmp/lj{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut eyes = bus
            .publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes")
            .unwrap();
        // A look given lives 10 s, so a loaded run still reads it fresh; a
        // line with none is told by a look that lives 1 ms, waited out
        // (it failed under load when every look lived 300 ms, 29 Oct).
        let face = |n: usize| Face {
            pitch: None,
            looking: None,
            speaking: None,
            id: format!("f{n}"),
            xmin: 0.4,
            ymin: 0.3,
            xmax: 0.6,
            ymax: 0.6,
            confidence: 1.0,
            yaw: Some(0.1),
            facing: Some(true),
            follows: None,
        };
        let mut heeding = Heeding::new(true, true, Some(&root), None);
        heeding.seeing_speaking_faces(
            Arc::new(crate::speaking_faces::SpeakingFaces::default()),
            None,
        );
        heeding.keeping_line_rooms();
        if let Some(request) = ruled {
            heeding.attention.near_not_the_name(request, 0.99);
        }
        for ((request, faces), heard) in (1..).zip(in_view.iter().copied()).zip(words) {
            match faces {
                Some(faces) => {
                    eyes.expires_after(Some(Duration::from_secs(10)));
                    eyes.publish_json(
                        monotonic_us(),
                        &Faces {
                            faces: (0..faces).map(face).collect(),
                        },
                    )
                    .unwrap();
                }
                None => {
                    eyes.expires_after(Some(Duration::from_millis(1)));
                    eyes.publish_json(
                        monotonic_us(),
                        &Faces {
                            faces: vec![face(9)],
                        },
                    )
                    .unwrap();
                    std::thread::sleep(Duration::from_millis(1 + pai_bus::EXPIRY_GRACE_MS + 100));
                }
            }
            let line = (monotonic_us().saturating_sub(2_000_000), monotonic_us());
            let signs = heeding.signs(request, line);
            heeding.judge(
                request,
                line,
                heard,
                Signs {
                    room,
                    going_on: true,
                    ..signs
                },
            );
        }
        let _ = std::fs::remove_dir_all(&root);
        heeding
    }

    /// `PAI_JOIN_CUT_WORDS` with no voice print and no face seen speaking,
    /// as on lamp-4ace on 22 Oct at 19:04-19:08, where 5 of 28 lines were a
    /// request's second half answered alone: nothing showing a second
    /// person joins a line let out. One face in the eyes' newest look at
    /// each line, in any room; no face in view or no eyes at all (the camera
    /// closed), only in a quiet room, never an unknown one (a reviewer's P2,
    /// 22 Oct). Two faces in
    /// view, two faces seen speaking, another voice heard in the
    /// conversation, or a privacy change since: no join. The journal's why
    /// is counts only.
    /// #3884: the rule's own sign of another person in the conversation
    /// reaches the reply's owner-by-default flag, and goes when a line is
    /// judged with no conversation going on.
    #[test]
    fn another_person_in_the_conversation_is_told_to_the_owner_by_default_flag() {
        use std::sync::atomic::Ordering;
        let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut heeding = super::Heeding::new(false, false, None, None);
        heeding.keeping_line_rooms();
        heeding.telling_another_voice(flag.clone());
        heeding.keep_line_room(1, crate::room_told::Room::Quiet, true, false);
        assert!(!flag.load(Ordering::Acquire), "one voice");
        heeding.keep_line_room(2, crate::room_told::Room::Quiet, true, true);
        assert!(
            flag.load(Ordering::Acquire),
            "another voice in the conversation"
        );
        heeding.keep_line_room(3, crate::room_told::Room::Quiet, true, false);
        assert!(flag.load(Ordering::Acquire), "still this conversation's");
        heeding.keep_line_room(4, crate::room_told::Room::Quiet, false, false);
        assert!(!flag.load(Ordering::Acquire), "a new conversation");
    }

    #[test]
    fn with_no_sign_of_a_second_person_a_line_let_out_joins_the_one_it_cut_short() {
        use crate::room_told::Room::{Busy, Quiet, Unknown};
        let same =
            |name: &str, in_view, room| judged_in_rooms(name, in_view, room).same_speaker(1, 2);
        let one_each = Joined::NoSecond(
            "no sign of a second person: 1 face in view at request 1's end, 1 face in view at request 2's, no other voice heard and no two faces seen speaking in the conversation"
                .to_owned(),
        );
        assert_eq!(same("a", [Some(1), Some(1)], Quiet), one_each);
        assert_eq!(
            same("b", [Some(1), Some(1)], Busy),
            one_each,
            "one face: a busy room too"
        );
        assert_eq!(
            same("b2", [Some(1), Some(1)], Unknown),
            one_each,
            "one face: a room not known too"
        );
        // A second face in view at either line: two people may be there.
        let missing = "no voice check, and no one face was seen speaking both";
        assert_eq!(
            same("c", [Some(1), Some(2)], Quiet),
            Joined::Not(format!(
                "{missing}; 1 face in view at request 1's end, 2 faces in view at request 2's"
            ))
        );
        assert!(matches!(
            same("d", [Some(2), Some(1)], Quiet),
            Joined::Not(_)
        ));
        // No eyes (the camera closed, or nobody in view): the room is the one
        // sign left, so only where it is known to be quiet.
        let unseen = |looks: &str| {
            Joined::NoSecond(format!(
                "no sign of a second person: {looks}, a quiet room, no other voice heard and no two faces seen speaking in the conversation"
            ))
        };
        assert_eq!(
            same("e", [None, None], Quiet),
            unseen(
                "no fresh look from the eyes at request 1's end, no fresh look from the eyes at request 2's"
            )
        );
        assert_eq!(
            same("f", [None, None], Busy),
            Joined::Not(format!(
                "{missing}; no fresh look from the eyes at request 1's end, no fresh look from the eyes at request 2's, in a busy room"
            ))
        );
        assert_eq!(
            same("g", [Some(0), Some(0)], Quiet),
            unseen("no face in view at request 1's end, no face in view at request 2's")
        );
        assert!(matches!(
            same("h", [Some(0), Some(0)], Busy),
            Joined::Not(_)
        ));
        // A room not known to be quiet (after a start, its facts off, a
        // two-person scene's first minute): no face in view joins nothing.
        assert_eq!(
            same("u", [None, None], Unknown),
            Joined::Not(format!(
                "{missing}; no fresh look from the eyes at request 1's end, no fresh look from the eyes at request 2's, in a room not known to be quiet"
            ))
        );
        assert!(matches!(
            same("v", [Some(0), Some(0)], Unknown),
            Joined::Not(_)
        ));
        assert!(matches!(
            same("w", [Some(1), None], Unknown),
            Joined::Not(_)
        ));
        assert!(matches!(same("i", [Some(1), None], Busy), Joined::Not(_)));
        assert!(matches!(
            same("j", [Some(1), None], Quiet),
            Joined::NoSecond(_)
        ));
        // Two faces seen speaking: two people first, whatever was in view.
        let mut heeding = judged_in_rooms("k", [Some(1), Some(1)], Quiet);
        heeding.spoke.push_back((1, vec!["a".to_owned()]));
        heeding.spoke.push_back((2, vec!["b".to_owned()]));
        assert_eq!(
            heeding.same_speaker(1, 2),
            Joined::Not("two faces were seen speaking them".to_owned())
        );
        // Another voice heard in the conversation, until a line is judged
        // with none going on.
        let mut heeding = judged_in_rooms("l", [Some(1), Some(1)], Quiet);
        heeding.keep_line_room(3, crate::room_told::Room::Quiet, true, true);
        assert_eq!(
            heeding.same_speaker(1, 2),
            Joined::Not(format!(
                "{missing}; another voice or two faces speaking in the conversation (request 3)"
            ))
        );
        heeding.keep_line_room(4, crate::room_told::Room::Quiet, false, false);
        assert_eq!(heeding.same_speaker(1, 2), one_each);
        // A camera closed or a mute since: nothing kept to join on.
        let mut heeding = judged_in_rooms("m", [Some(1), Some(1)], Quiet);
        heeding.privacy_changed();
        assert_eq!(
            heeding.same_speaker(1, 2),
            Joined::Not(format!("{missing}; nothing kept of the room at request 1"))
        );
    }

    /// The reviewer-lead's P3 on #3801: with `--addressed` and
    /// `PAI_FIRST_SECONDS_QUIET` both on, the levels' thread reads the eyes
    /// beside the levels, whichever started it first: the first seconds'
    /// levels started before `--addressed`'s looks, as `serve` once did,
    /// still fill them. With `--addressed` off, no looks.
    #[test]
    fn the_levels_thread_reads_the_eyes_for_addressed_started_before_it() {
        use pai_msgs::{Face, Faces};
        let root = std::path::PathBuf::from(format!("/tmp/lle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut eyes = bus
            .publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes")
            .unwrap();
        let mut looked = |levels_first: bool| {
            let mut heeding = Heeding::new(true, true, Some(&root), None);
            heeding.showing_the_first_seconds_quiet();
            if levels_first {
                heeding.hear_levels(&root, false);
            }
            heeding.judging_addressed(&root);
            heeding.hear_levels(&root, false);
            let began = monotonic_us();
            for _ in 0..6 {
                eyes.publish_json(
                    monotonic_us(),
                    &Faces {
                        faces: vec![Face {
                            pitch: None,
                            looking: None,
                            id: "f0".into(),
                            xmin: 0.4,
                            ymin: 0.2,
                            xmax: 0.6,
                            ymax: 0.7,
                            confidence: 1.0,
                            yaw: Some(0.1),
                            facing: Some(true),
                            speaking: None,
                            follows: None,
                        }],
                    },
                )
                .unwrap();
                std::thread::sleep(LEVEL_EVERY);
            }
            std::thread::sleep(LEVEL_EVERY * 2);
            let looks = heeding.addressed.as_ref().unwrap();
            looks.lock().unwrap().between(began, monotonic_us()).looks
        };
        assert!(looked(true) > 0, "the levels started first");
        assert!(looked(false) > 0, "--addressed set up first");
        let mut off = Heeding::new(true, true, Some(&root), None);
        off.showing_the_first_seconds_quiet();
        off.hear_levels(&root, false);
        assert!(off.levels_looks.get().is_none() && off.addressed.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `PAI_NAME_WORDS_SHADOW`: pai-name's near hearings on the bus count for a
    /// line's first word from 0.3 s before its first sound to 1.3 s after,
    /// the best of them; none outside that, or without the reader.
    #[test]
    fn a_near_hearing_counts_only_around_the_lines_start() {
        let _clock = clock_with_history();
        let root = std::path::PathBuf::from(format!("/tmp/lnn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut heeding = Heeding::new(true, true, Some(&root), None);
        assert_eq!(heeding.near_name(monotonic_us()), None, "no reader");
        assert!(heeding.hearing_near());
        let mut near = bus
            .publisher_declared(
                pai_msgs::NameHeard::NEAR_TOPIC,
                &pai_msgs::NameHeard::declaration(),
                "name",
            )
            .unwrap();
        for score in [0.55, 0.62] {
            near.publish_json(monotonic_us(), &pai_msgs::NameHeard { score, ago_ms: 0 })
                .unwrap();
        }
        let now = monotonic_us();
        assert_eq!(
            heeding.near_name(now - 500_000),
            Some(0.62),
            "within its start"
        );
        assert_eq!(
            heeding.near_name(now + 200_000),
            Some(0.62),
            "just before it"
        );
        assert_eq!(heeding.near_name(now - 2_000_000), None, "past 1.3 s after");
        assert_eq!(heeding.near_name(now + 1_000_000), None, "long before it");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `PAI_SECOND_NAME_CARRIES` (El's P1s on first/name-carries, 22 Oct):
    /// the lamp's name carries to the line after it only on the join's own
    /// sign of one speaker, its no sign of a second person only in a quiet
    /// room. A busy room, even with one face in view at each; two faces in
    /// view, or seen speaking; no eyes in a room not known to be quiet; two
    /// voices (a print under 0.30): no carry. No eyes in a quiet room, or
    /// one face in view at each there: it carries. The same voice carries
    /// in any room.
    #[test]
    fn the_lamps_name_carries_only_on_a_sign_of_one_speaker() {
        use crate::room_told::Room::{Busy, Quiet, Unknown};
        use crate::second_provider::Heard;
        let one =
            |name: &str, in_view, room| judged_in_rooms(name, in_view, room).one_speaker(1, 2);
        assert!(
            matches!(one("na", [Some(1), Some(1)], Busy), Joined::Not(why) if why.ends_with("but not both in a quiet room")),
            "one face each, a busy room"
        );
        assert!(
            matches!(one("nb", [None, None], Busy), Joined::Not(_)),
            "no eyes, busy"
        );
        assert!(
            matches!(one("nc", [Some(1), Some(1)], Unknown), Joined::Not(_)),
            "one face each, a room not known"
        );
        // #10173: the called name's join takes the room not known (the want
        // of a sign, as with no face in view), never the busy one.
        assert!(
            one("nc2", [Some(1), Some(1)], Unknown).for_want_of_a_sign(),
            "one face each, a room not known: for want of a sign"
        );
        assert!(
            !one("na2", [Some(1), Some(1)], Busy).for_want_of_a_sign(),
            "one face each, a busy room: a sign of a second person"
        );
        assert!(
            matches!(one("nd", [Some(1), Some(2)], Quiet), Joined::Not(_)),
            "two faces"
        );
        let mut heeding = judged_in_rooms("ne", [Some(1), Some(1)], Quiet);
        heeding.spoke.push_back((1, vec!["a".to_owned()]));
        heeding.spoke.push_back((2, vec!["b".to_owned()]));
        assert_eq!(
            heeding.one_speaker(1, 2),
            Joined::Not("two faces were seen speaking them".to_owned()),
            "two faces seen speaking"
        );
        assert!(
            matches!(one("nf", [None, None], Quiet), Joined::NoSecond(_)),
            "no eyes, quiet"
        );
        assert!(
            matches!(one("ng", [Some(1), Some(1)], Quiet), Joined::NoSecond(_)),
            "one face each, quiet"
        );
        assert!(
            matches!(one("nh", [None, None], Unknown), Joined::Not(_)),
            "no eyes, unknown"
        );
        // Prints: 1 one voice, anything else another (cosine 0).
        #[derive(Default)]
        struct Voice(std::collections::VecDeque<(u64, Result<Vec<f32>, String>)>);
        impl crate::same_voice::Printer for Voice {
            fn ask(&mut self, request: u64, samples: &[i16]) -> bool {
                let print = if samples[0] == 1 {
                    vec![1.0, 0.0]
                } else {
                    vec![0.0, 1.0]
                };
                self.0.push_back((request, Ok(print)));
                true
            }
            fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
                self.0.pop_front()
            }
        }
        let voiced = |name: &str, room, second: i16| {
            let mut heeding = judged_in_rooms(name, [None, None], room);
            heeding.checking_the_voice(Box::new(Voice::default()));
            for (request, voice) in [(1, 1), (2, second)] {
                heeding.hear(
                    request,
                    Heard::Began {
                        over_the_lamps_voice: false,
                    },
                );
                heeding.hear(request, Heard::Samples(&[voice; 48_000]));
                heeding.hear(request, Heard::Ended);
            }
            heeding.one_speaker(1, 2)
        };
        assert!(
            matches!(voiced("ni", Quiet, -1), Joined::Not(why) if why.starts_with("two voices")),
            "a print under 0.30, even in a quiet room"
        );
        assert_eq!(
            voiced("nj", Busy, 1),
            Joined::Same(SAME_VOICE_JOINS),
            "the same voice"
        );
    }

    /// `PAI_SECOND_NAME_CARRIES`: a line kept before it is judged is kept as
    /// a judgement keeps it, from the bus: the eyes' newest look and the
    /// room, so the name and the line after it are told apart as judged
    /// lines are.
    #[test]
    fn a_line_kept_unjudged_is_read_for_one_speaker_as_a_judged_one() {
        use pai_msgs::{Face, Faces, RoomState};
        let kept = |name: &str, in_view: usize, room: pai_msgs::Room| {
            let root = std::path::PathBuf::from(format!("/tmp/lk{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let bus = pai_bus::Bus::new(&root).unwrap();
            let mut eyes = bus
                .publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes")
                .unwrap();
            let mut rooms = bus
                .publisher_declared(RoomState::TOPIC, &RoomState::declaration(), "room")
                .unwrap();
            let mut heeding = Heeding::new(true, true, Some(&root), None);
            heeding.keeping_line_rooms();
            for request in [1, 2] {
                eyes.publish_json(
                    monotonic_us(),
                    &Faces {
                        faces: (0..in_view)
                            .map(|n| Face {
                                pitch: None,
                                looking: None,
                                speaking: None,
                                id: format!("f{n}"),
                                xmin: 0.4,
                                ymin: 0.3,
                                xmax: 0.6,
                                ymax: 0.6,
                                confidence: 1.0,
                                yaw: Some(0.1),
                                facing: Some(true),
                                follows: None,
                            })
                            .collect(),
                    },
                )
                .unwrap();
                rooms
                    .publish_json(
                        monotonic_us(),
                        &RoomState {
                            state: room,
                            another_voice: None,
                        },
                    )
                    .unwrap();
                let now = monotonic_us();
                heeding.keep_unjudged(request, (now.saturating_sub(1_000_000), now));
            }
            let _ = std::fs::remove_dir_all(&root);
            heeding.one_speaker(1, 2)
        };
        assert!(matches!(
            kept("a", 1, pai_msgs::Room::Quiet),
            Joined::NoSecond(_)
        ));
        assert!(matches!(kept("b", 1, pai_msgs::Room::Busy), Joined::Not(_)));
        assert!(matches!(
            kept("c", 2, pai_msgs::Room::Quiet),
            Joined::Not(_)
        ));
        assert!(matches!(
            kept("d", 0, pai_msgs::Room::Unknown),
            Joined::Not(_)
        ));
    }

    /// `PAI_FIRST_SECONDS_QUIET` (#3711): right after a start the room is
    /// unknown only for want of history, and on lamp-4ace on 26 Oct a bare
    /// "Lamp.", a pause, then the request, with nobody in view, was held and
    /// had to be said twice. With the switch, the ears' own stream shows the
    /// room quiet for the join: outside the lines said, the room microphone
    /// stayed within a few dB of its own quiet, that quiet under a loud
    /// room's, and no talk was left alone, no line held and no other voice
    /// heard since the start. lamp-c0a4 on 27 Oct (7071), a quiet room read at a quiet of
    /// -45 dBFS and levels of -43 to -46, joins; the person's own lines rise
    /// as they will. Talk or a television between the lines, a loud room's
    /// quiet, no levels, another voice since the start, talk left alone,
    /// a line held since the start, two faces in view, or the switch off:
    /// held, as before. The held line is another person's, with no voice
    /// check and no face seen speaking it: held as said to nobody, the room
    /// told counts it as no talk, and nothing else shows the other voice
    /// (reviewer-three's P3 on #3801, lamp-c0a4's run 2).
    #[test]
    fn right_after_a_start_the_ears_quiet_room_lets_a_bare_name_join_its_request() {
        use crate::room_told::Room;
        use pai_msgs::{Face, Faces, RoomSound};
        /// How the first seconds after the start went.
        #[derive(Clone, Copy)]
        struct Start {
            /// The ears' quiet, in dBFS; none: no level from the ears.
            floor: Option<f32>,
            /// The room microphone's rises over its quiet outside the two
            /// lines, every 100 ms in turn; none: no levels sampled.
            room: Option<&'static [f32]>,
            /// Faces in the eyes' newest look at each line.
            in_view: usize,
            /// A line said and left alone since the start.
            talk: bool,
            /// A line in another voice since the start, its conversation
            /// over before the name.
            other_voice: bool,
            /// Lines since the start that the rule held, said to nobody
            /// with nobody in view, before the name: their words.
            held: &'static [&'static str],
            /// Before the name: the lamp's own sound played (its head
            /// tap's "hm?"), then a line of no words opened over the room's
            /// sound or the hum heard back, both 15 dB over the quiet.
            hum: bool,
            on: bool,
        }
        let quiet = Start {
            floor: Some(-52.0),
            room: Some(&[0.5, 1.0, 0.0, 1.5]),
            in_view: 0,
            talk: false,
            other_voice: false,
            held: &[],
            hum: false,
            on: true,
        };
        let run = |name: &str, start: Start| {
            let root = std::path::PathBuf::from(format!("/tmp/lq{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let bus = pai_bus::Bus::new(&root).unwrap();
            let mut eyes = bus
                .publisher_declared(Faces::TOPIC, &Faces::declaration(), "eyes")
                .unwrap();
            let mut ears = bus
                .publisher_declared(RoomSound::TOPIC, &RoomSound::declaration(), "ears")
                .unwrap();
            let now = monotonic_us();
            {
                // The voice has just started: the room's watch begins now.
                let mut room = crate::room_told::room().lock().unwrap();
                *room = crate::room_told::RoomTold::new();
                assert_eq!(room.at(now), Room::Unknown);
                if start.talk {
                    room.heard(90, now);
                    room.ended(90, now);
                    assert!(room.unanswered(90, now));
                }
            }
            let mut heeding = Heeding::new(true, true, Some(&root), None);
            heeding.as_the_only_voice(true, false);
            heeding.keeping_line_rooms();
            if start.on {
                heeding.showing_the_first_seconds_quiet();
            }
            if start.other_voice {
                heeding.keep_line_room(98, Room::Unknown, true, true);
                heeding.keep_line_room(99, Room::Unknown, false, false);
            }
            // From 11.5 s ago, 0.5 s each and 0.3 s apart, before the name,
            // held as said to nobody. Given the rule's verdict rather than
            // judged: the rule reads the process's one thread, which other
            // tests write in parallel, so under load a line here was heard
            // as a conversation going on and answered (reviewer-three's P3
            // on #3864).
            for (n, words) in (0..).zip(start.held) {
                let began = now - 11_500_000 + n * 800_000;
                heeding.said_over(95 + n, (began, began + 500_000));
                heeding.held_since_start_by(Some(crate::attention::NOT_SPOKEN_TO), words);
            }
            // The hum from 7.6 s to 7.2 s ago, the empty line from 6.8 s to
            // 6 s ago.
            let loud = [
                (now - 7_600_000, now - 7_200_000),
                (now - 6_800_000, now - 6_000_000),
            ];
            if start.hum {
                heeding.played_over(loud[0]);
                heeding.line_heard(96, loud[1]);
            }
            // "Lamp." from 5 s to 4.4 s ago, a pause, the request from 3 s
            // to 0.2 s ago; the ears read every 100 ms over the last 8 s,
            // or 12 s with the held line, the person's own lines 20 dB over
            // the quiet.
            let windows = [
                (now - 5_000_000, now - 4_400_000),
                (now - 3_000_000, now - 200_000),
            ];
            if let Some(rises) = start.room {
                let levels: Levels = Arc::default();
                let from = now
                    - if start.held.is_empty() && !start.hum {
                        8_000_000
                    } else {
                        12_000_000
                    };
                for (n, at) in (from..=now).step_by(100_000).enumerate() {
                    let said = windows
                        .iter()
                        .any(|(began, ended)| (*began..=*ended).contains(&at));
                    let lamp = start.hum
                        && loud
                            .iter()
                            .any(|(began, ended)| (*began..=*ended).contains(&at));
                    let rise = if said {
                        20.0
                    } else if lamp {
                        15.0
                    } else {
                        rises[n % rises.len()]
                    };
                    levels.lock().unwrap().push_back((at, rise));
                }
                heeding.levels = Some(levels);
            }
            for (request, window) in [1, 2].into_iter().zip(windows) {
                // The ears' quiet is taken only fresh, within a second by
                // the wall clock: told right before each line is kept, so a
                // stall under load never makes it stale.
                if let Some(floor) = start.floor {
                    ears.publish_json(
                        monotonic_us(),
                        &RoomSound {
                            level_db: floor + 1.0,
                            floor_db: Some(floor),
                            own_voice: false,
                        },
                    )
                    .unwrap();
                }
                eyes.publish_json(
                    monotonic_us(),
                    &Faces {
                        faces: (0..start.in_view)
                            .map(|n| Face {
                                pitch: None,
                                looking: None,
                                speaking: None,
                                id: format!("f{n}"),
                                xmin: 0.4,
                                ymin: 0.3,
                                xmax: 0.6,
                                ymax: 0.6,
                                confidence: 1.0,
                                yaw: Some(0.1),
                                facing: Some(true),
                                follows: None,
                            })
                            .collect(),
                    },
                )
                .unwrap();
                heeding.keep_unjudged(request, window);
            }
            let _ = std::fs::remove_dir_all(&root);
            *crate::room_told::room().lock().unwrap() = crate::room_told::RoomTold::new();
            heeding.one_speaker(1, 2)
        };
        let held = |said: Joined| matches!(said, Joined::Not(why) if why.ends_with("not known to be quiet"));
        assert!(
            matches!(run("a", quiet), Joined::NoSecond(why) if why.contains("a quiet room")),
            "nobody in view, the ears' quiet room, nothing else since the start"
        );
        // lamp-c0a4, 27 Oct (7071): a quiet of -45 dBFS, levels -43 to -46.
        assert!(
            matches!(
                run(
                    "c0a4",
                    Start {
                        floor: Some(-45.0),
                        room: Some(&[2.0, -1.0, 0.5, 1.0, -0.5]),
                        ..quiet
                    }
                ),
                Joined::NoSecond(_)
            ),
            "lamp-c0a4's quiet room"
        );
        assert!(
            held(run(
                "b",
                Start {
                    other_voice: true,
                    ..quiet
                }
            )),
            "another voice heard since the start"
        );
        assert!(
            held(run(
                "c",
                Start {
                    floor: Some(-28.0),
                    ..quiet
                }
            )),
            "a loud room's quiet"
        );
        assert!(
            held(run(
                "c2",
                Start {
                    room: Some(&[1.0, 9.0, 12.0, 3.0]),
                    ..quiet
                }
            )),
            "talk or a television between the lines"
        );
        assert!(
            held(run(
                "d",
                Start {
                    talk: true,
                    ..quiet
                }
            )),
            "talk left alone since the start"
        );
        assert!(
            held(run(
                "d2",
                Start {
                    held: &["Did you see the match last night?"],
                    ..quiet
                }
            )),
            "a line held since the start"
        );
        // lamp-c0a4's run 1 on #3864: after a restart, a head tap's "hm?"
        // reopened the voice, and two lines of no words, its hum heard back
        // or the room's sounds, came before the name.
        assert!(
            matches!(
                run(
                    "d3",
                    Start {
                        held: &["", "Hm?"],
                        ..quiet
                    }
                ),
                Joined::NoSecond(_)
            ),
            "lines of no words or a hum since the start"
        );
        // lamp-c0a4's run 1 on `4377b4254`: the tap's "hm?" played, then a
        // line of no words, both loud in the ears' stream but no one
        // talking: left out of it, the name and its request join.
        assert!(
            matches!(run("d4", Start { hum: true, ..quiet }), Joined::NoSecond(_)),
            "the lamp's own hum and a line of no words since the start"
        );
        assert!(
            held(run(
                "e",
                Start {
                    floor: None,
                    ..quiet
                }
            )),
            "no level from the ears"
        );
        assert!(
            held(run(
                "e2",
                Start {
                    room: None,
                    ..quiet
                }
            )),
            "no levels sampled"
        );
        assert!(
            matches!(run("f", Start { in_view: 2, ..quiet }), Joined::Not(why) if why.contains("2 faces in view")),
            "two faces in view"
        );
        assert!(
            held(run("g", Start { on: false, ..quiet })),
            "the switch off"
        );
    }

    #[test]
    fn a_line_begins_with_the_name_only_when_it_is_set_off_as_a_call() {
        for heard in [
            "Lamp, what time is it?",
            "Hey Lamp, turn the light on.",
            "hey lamp turn the light on",
            "Lamb. What time is it?",
        ] {
            assert!(crate::attention::begins_with_the_name(heard), "{heard}");
        }
        for heard in [
            "I left the lamp on in the kitchen.",
            "lamp turn the light on",
            "Okay, hey Len. How are you today?",
            "Milan, what is the capital of Italy?",
            "Len said she would come.",
            "Hey there, lamp.",
            "",
        ] {
            assert!(!crate::attention::begins_with_the_name(heard), "{heard}");
        }
    }

    /// Tests' map on #1712 (20:11), (2): the cut-in exclusion on the second
    /// route as the only voice. The room this route keeps (`keeping_room`)
    /// leaves lines said over the lamp's own answer out of its talk, as the
    /// Live worker's room does: three such lines left alone do not make it
    /// busy; without the switch they do. The engine marks such a line at its
    /// Start (`over_the_lamps_voice`, `second_provider.rs`). In tests the room
    /// is the thread's own, so each case runs on a thread of its own.
    #[test]
    fn as_the_only_voice_lines_said_over_the_lamp_are_not_talk_with_the_switch() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        let busy_after_three = |cut_ins_not_talk: bool| {
            std::thread::spawn(move || {
                let _tick = super::keeping_room(false, cut_ins_not_talk, None, None, None);
                let mut room = crate::room_told::room().lock().unwrap();
                let now = monotonic_us();
                for request in 1..=3 {
                    room.heard(request, now);
                    room.began_over_the_lamp(request);
                    room.ended(request, now);
                    room.unanswered(request, now);
                }
                room.at(now) == crate::room_told::Room::Busy
            })
            .join()
            .unwrap()
        };
        assert!(!busy_after_three(true), "with the switch: not talk");
        assert!(busy_after_three(false), "without it: talk, and busy");
    }

    /// The second route as the only voice (the first builder on Queue #1722,
    /// 04:00): the room this route keeps ends a busy room a minute after the
    /// last talk when nothing since was answered (`end_busy_sooner`), and a
    /// minute after the lamp's first answer since the talk when it was, as
    /// Live's does (`end_busy_once_answered`).
    #[test]
    fn as_the_only_voice_an_answer_ends_a_busy_room_a_minute_later() {
        use crate::room_told::Room;
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        const S: u64 = 1_000_000;
        // The room around `end` s after the talk, answered `answered` s
        // after it or not at all.
        let room_at = |answered: Option<u64>, end: u64| {
            std::thread::spawn(move || {
                let _tick = super::keeping_room(true, false, None, None, None);
                let mut room = crate::room_told::room().lock().unwrap();
                let start = 1_000 * S;
                for request in 1..=3 {
                    room.heard(request, start);
                    room.ended(request, start);
                    room.unanswered(request, start);
                }
                assert_eq!(room.at(start), Room::Busy);
                if let Some(answered) = answered {
                    room.heard(4, start + answered * S);
                    room.spoke(4, start + answered * S);
                }
                let at = [
                    room.at(start + (end - 1) * S),
                    room.at(start + (end + 1) * S),
                ];
                *room = crate::room_told::RoomTold::new();
                at
            })
            .join()
            .unwrap()
        };
        let ends = [Room::Busy, Room::Quiet];
        // Not answered: a minute after the talk.
        assert_eq!(room_at(None, 60), ends, "unanswered");
        // Answered 30 s after the talk: a minute after the answer.
        assert_eq!(room_at(Some(30), 90), ends, "answered");
    }

    /// Tests' map on #1712 (20:11), (2): `PAI_SPOKEN_TO=day-and-night` on
    /// the second route as the only voice. By day, with the day's own bars,
    /// a name heard close to the lamp at 0.95 in a busy room, nobody turned
    /// to it and no words calling it, is held, as on Live (#829, the eye
    /// drops); with `on` alone it plays. The night's bars are not read here:
    /// this route never tells its rule the night (Live does, from
    /// `local_time::night_here`), so it judges every hour as day.
    #[test]
    fn as_the_only_voice_the_days_bars_hold_a_name_heard_close_by_day() {
        use crate::room_told::Room;
        let signs = || super::Signs {
            room: Room::Busy,
            going_on: false,
            lamp_asked: false,
            turned: Some(false),
            names: vec![(1_000_100_000, 0.95)],
            near: true,
            continues_from: None,
            soft_lead_us: 0,
        };
        let line = (1_000_000_000, 1_001_500_000);
        let judged = |by_day: bool| {
            let mut heeding = super::Heeding::new(true, false, None, None);
            heeding.as_the_only_voice(true, by_day);
            // By day, whatever the hour the test runs at (Third on #1712,
            // 21:36: from 21:00 it failed once #1928 read the night).
            heeding.night = || false;
            heeding.judge(9, line, "What time is it?", signs())
        };
        assert!(judged(true).is_some(), "by day, held");
        assert_eq!(judged(false), None, "with on alone, played");
    }

    /// #1712, item 4 (follows on): the rule knows which line it
    /// judged in a busy room, so that line is not told it may follow on.
    #[test]
    fn a_line_judged_in_a_busy_room_is_known_as_judged_busy() {
        use crate::room_told::Room;
        let signs = |room| super::Signs {
            room,
            going_on: false,
            lamp_asked: false,
            turned: Some(false),
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let line = (1_000_000_000, 1_001_500_000);
        let mut heeding = super::Heeding::new(true, false, None, None);
        heeding.judge(9, line, "Lamp, what time is it?", signs(Room::Busy));
        assert!(heeding.judged_busy(9));
        assert!(!heeding.judged_busy(8));
        heeding.judge(10, line, "Lamp, what time is it?", signs(Room::Quiet));
        assert!(!heeding.judged_busy(10) && !heeding.judged_busy(9));
    }

    /// `PAI_DECLINE_SILENT` (#3945), the first builder's call: round 1's
    /// words wait only where talk not for the lamp may be. Judged by the
    /// rule, a line in a quiet room in the conversation's voice, its
    /// caller's face alone seen speaking it, holds nothing; in a busy room,
    /// in another voice than the conversation's, with a face not the
    /// caller's or two faces seen speaking it, its words wait.
    #[test]
    fn round_one_is_held_only_in_a_busy_room_or_with_a_second_voice_or_face() {
        use crate::room_told::Room;
        let _one = crate::provider_worker::tests::one_thread();
        // A line judged with no voices and no eyes: by the room alone.
        let signs = |room| super::Signs {
            room,
            going_on: false,
            lamp_asked: false,
            turned: Some(false),
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let line = (1_000_000_000, 1_001_500_000);
        let mut heeding = super::Heeding::new(true, false, None, None);
        heeding.judge(9, line, "That lamp is cute.", signs(Room::Quiet));
        assert!(!heeding.holds_round_one(9), "a quiet room");
        heeding.judge(10, line, "That lamp is cute.", signs(Room::Busy));
        assert!(heeding.holds_round_one(10), "a busy room");
        assert!(!heeding.holds_round_one(9));
        // The owner's conversation at a desk, the room not busy, another
        // voice not making it so (no `PAI_NAME_OR_FOLLOW_UP`), so each sign
        // is seen alone.
        let mut desk = CarryDesk::new_in(false);
        desk.heeding.name_or_follow_up = false;
        let judged = |desk: &mut CarryDesk, voice: i16, face: &str, faces: &[&str]| {
            desk.answered(2);
            let began = desk.start.1 + ((desk.request + 1) * 3_000 + 1_000) * 1_000;
            two_faces_speaking(desk, faces, began);
            desk.line_at(voice, face, "And what about tomorrow?", began);
            let request = desk.request;
            assert!(
                !desk.heeding.judged_busy(request),
                "{voice} {face} {faces:?}"
            );
            desk.heeding.holds_round_one(request)
        };
        assert!(!judged(&mut desk, 1, "f1", &[]), "the caller, alone");
        // Another face counts against the caller's while the conversation
        // has one; another voice's line ends that conversation, so it comes
        // last.
        assert!(judged(&mut desk, 1, "f2", &[]), "another face");
        assert!(judged(&mut desk, 1, "", &["f1", "f2"]), "two faces");
        assert!(judged(&mut desk, -1, "f1", &[]), "another voice");
        assert!(!judged(&mut desk, 1, "f1", &[]), "the caller again");
    }

    /// `PAI_DECLINE_SILENT`: the hold is kept with each request, so a
    /// newer line judged in a quiet room before an earlier request's round
    /// asks leaves the earlier one held, and the newer one still reads not
    /// held (Reviewer-three's P3s on #4458).
    #[test]
    fn round_one_hold_is_kept_with_each_request() {
        use crate::room_told::Room;
        let _one = crate::provider_worker::tests::one_thread();
        let signs = |room| super::Signs {
            room,
            going_on: false,
            lamp_asked: false,
            turned: Some(false),
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let line = (1_000_000_000, 1_001_500_000);
        let mut heeding = super::Heeding::new(true, false, None, None);
        heeding.judge(11, line, "That lamp is cute.", signs(Room::Busy));
        heeding.judge(12, line, "That lamp is cute.", signs(Room::Quiet));
        assert!(
            heeding.holds_round_one(11),
            "a newer quiet line leaves the busy room's request held"
        );
        assert!(!heeding.holds_round_one(12), "a quiet room");
    }

    /// The faces `faces` seen speaking together over a desk line begun at
    /// `began_us`, as [`CarryDesk::line_at`] lays one face's looks.
    fn two_faces_speaking(desk: &mut CarryDesk, faces: &[&str], began_us: u64) {
        use pai_msgs::{Face, Faces, Speaking, SpeakingState};
        if faces.is_empty() {
            return;
        }
        let (now, now_us) = desk.start;
        let from_ms = (began_us - now_us) / 1_000 + 200;
        let look = Faces {
            faces: faces
                .iter()
                .enumerate()
                .map(|(at, id)| Face {
                    pitch: None,
                    looking: None,
                    id: (*id).to_owned(),
                    xmin: 0.1 + 0.4 * at as f32,
                    ymin: 0.2,
                    xmax: 0.3 + 0.4 * at as f32,
                    ymax: 0.5,
                    confidence: 1.0,
                    yaw: None,
                    facing: Some(true),
                    speaking: Some(Speaking {
                        state: SpeakingState::Yes,
                        score: 0.9,
                        from: None,
                    }),
                    follows: None,
                })
                .collect(),
        };
        for at in 0..4u64 {
            desk.seq += 1;
            desk.eyes.look(
                now + Duration::from_millis(from_ms + at * 400),
                Some((("b", desk.seq), &look)),
            );
        }
    }

    /// #1712, lamp-4ace's A/B: after a hand-over and 104 s, every line
    /// without the name was held as no conversation, where Live answered.
    /// With `--spoken-to`, as on the Live worker: a question about the lamp's
    /// work 105 s after a tool turn is for it, and so is a line 105 s after
    /// its own news, in a room not busy; with neither, it is held.
    #[test]
    fn after_the_lamps_news_a_line_105_s_later_is_judged_as_live_judges_it() {
        let signs = || super::Signs {
            room: crate::room_told::Room::Quiet,
            going_on: false,
            lamp_asked: false,
            turned: None,
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let at = |seconds: u64| 1_000_000_000 + seconds * 1_000_000;
        let line = |seconds: u64| (at(seconds), at(seconds) + 1_500_000);
        let judged = |did: Option<crate::second_provider::Did>, heard: &str| {
            let mut heeding = super::Heeding::new(false, false, None, None);
            heeding.as_the_only_voice(true, false);
            if let Some(did) = did {
                heeding.lamp_did(did);
            }
            heeding.judge(9, line(105), heard, signs())
        };
        use crate::second_provider::Did;
        assert_eq!(
            judged(None, "What time is it?"),
            Some(crate::attention::NOT_SPOKEN_TO)
        );
        assert_eq!(judged(Some(Did::Spoke(at(0))), "What time is it?"), None);
    }

    /// #1712, lamp-4ace's busy room: colleagues' talk just after a named
    /// request was let out only as the conversation going on, and this
    /// route's model answered it. With `--spoken-to`, such a line earns the
    /// note; a line that calls the lamp, answers its question, or is judged
    /// without the switch, does not; nor does one with no conversation going
    /// on, which is held.
    #[test]
    fn a_line_let_out_only_as_the_conversation_going_on_earns_the_note() {
        let signs = |going_on: bool, lamp_asked: bool| super::Signs {
            room: crate::room_told::Room::Quiet,
            going_on,
            lamp_asked,
            turned: None,
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let line = (1_000_000_000, 1_001_500_000);
        let noted = |spoken_to: bool, heard: &str, signs: super::Signs| {
            let mut heeding = super::Heeding::new(false, false, None, None);
            heeding.as_the_only_voice(spoken_to, false);
            let held = heeding.judge(9, line, heard, signs);
            (
                held,
                heeding.conversation_note_for(9),
                heeding.conversation_note_for(8),
            )
        };
        let talk = "I saved a hundred dollars on the flight.";
        assert_eq!(
            noted(true, talk, signs(true, false)),
            (None, Some(super::CONVERSATION_ALONE), None)
        );
        assert_eq!(
            noted(true, "Lamp, what about tomorrow?", signs(true, false)),
            (None, None, None)
        );
        assert_eq!(noted(true, talk, signs(true, true)), (None, None, None));
        assert_eq!(noted(false, talk, signs(true, false)), (None, None, None));
        assert_eq!(
            noted(true, talk, signs(false, false)),
            (Some(crate::attention::NOT_SPOKEN_TO), None, None)
        );
        // The next line, let out as the first thing said after the lamp's
        // news, does not keep the note of the line before.
        let mut heeding = super::Heeding::new(false, false, None, None);
        heeding.as_the_only_voice(true, false);
        assert_eq!(heeding.judge(9, line, talk, signs(true, false)), None);
        heeding.lamp_did(crate::second_provider::Did::Spoke(1_002_000_000));
        let next = (1_003_000_000, 1_004_000_000);
        assert_eq!(heeding.judge(10, next, talk, signs(true, false)), None);
        assert_eq!(heeding.conversation_note_for(10), None);
        // #1712: a word or two in it, no question and no short word, is the
        // room's; a short word said to the lamp, or a question, goes on.
        for (heard, held) in [
            ("Surprise!", true),
            ("Oh wow.", true),
            ("Louder.", false),
            ("Thank you.", false),
            ("And Paris?", false),
            ("What's the price of gold?", false),
        ] {
            let mut heeding = super::Heeding::new(false, false, None, None);
            heeding.as_the_only_voice(true, false);
            let verdict = heeding.judge(9, line, heard, signs(true, false));
            assert_eq!(verdict, held.then_some(super::LONE_WORDS), "{heard}");
            assert_eq!(heeding.conversation_note_for(9).is_some(), !held, "{heard}");
        }
        // #5553: the same lone words are the person's while a write waits
        // for the answer its read-back asked for, whatever they say: the
        // model judges them (the owner, 10 Nov).
        for (heard, waiting, held) in [
            ("Send it.", true, false),
            ("Send it.", false, true),
            ("Oh wow.", true, false),
        ] {
            crate::services::pending_for_test(waiting.then(|| crate::services::Pending {
                began_clear: true,
                service: "gmail".to_owned(),
                ..crate::services::Pending::new("id", 8, Instant::now(), "Send an email.", "ann")
            }));
            let mut heeding = super::Heeding::new(false, false, None, None);
            heeding.as_the_only_voice(true, false);
            let verdict = heeding.judge(9, line, heard, signs(true, false));
            assert_eq!(
                verdict,
                held.then_some(super::LONE_WORDS),
                "{heard} {waiting}"
            );
        }
        // Through the real producer (`Heeding::hear`): begun within the tail
        // of the lamp's words, the same words may be its echo, so the room's,
        // as before; begun past it, the person's. A read-back long since said,
        // so nothing but the tail decides.
        for (ended_ago_us, held) in [(0, true), (10_000_000, false)] {
            crate::services::pending_for_test(Some(crate::services::Pending {
                spoken_from: Some(Instant::now() - Duration::from_secs(60)),
                service: "gmail".to_owned(),
                ..crate::services::Pending::new("id", 8, Instant::now(), "Send an email.", "ann")
            }));
            let mut heeding = super::Heeding::new(false, false, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.said_until_us = Some(super::monotonic_us().saturating_sub(ended_ago_us));
            heeding.hear(
                9,
                crate::second_provider::Heard::Began {
                    over_the_lamps_voice: false,
                },
            );
            let verdict = heeding.judge(9, line, "Send it.", signs(true, false));
            assert_eq!(verdict, held.then_some(super::LONE_WORDS), "{ended_ago_us}");
        }
        crate::services::pending_for_test(None);
        // #3985: "Stop them." over the lamp's answer is said to the lamp
        // with the spoken-stop switch; without it, or not over the lamp's
        // voice, it stays the room's.
        for (switch, over, held) in [
            (true, true, false),
            (false, true, true),
            (true, false, true),
        ] {
            let mut heeding = super::Heeding::new(false, false, None, None);
            heeding.as_the_only_voice(true, false);
            if switch {
                heeding.hearing_spoken_stops();
            }
            heeding.began_over = over.then_some(9);
            let verdict = heeding.judge(9, line, "Stop them.", signs(true, false));
            assert_eq!(
                verdict,
                held.then_some(super::LONE_WORDS),
                "{switch} {over}"
            );
        }
        // Sixth's item 6 on #4710: "Stop them." begun just after the lamp's
        // answer ended is said to the lamp too; begun long after, the room's.
        // ("Stop Lamp." names the lamp, and is let out by its name anyway.)
        for (just_after, held) in [(true, false), (false, true)] {
            let mut heeding = super::Heeding::new(false, false, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.hearing_spoken_stops();
            heeding.began_just_after = just_after.then_some(9);
            let verdict = heeding.judge(9, line, "Stop them.", signs(true, false));
            assert_eq!(verdict, held.then_some(super::LONE_WORDS), "{just_after}");
        }
        // In a busy room too, with someone else at the desk (the
        // Reviewer-lead's P2 on #4019): not held as `BUSY_SHORT`.
        for (switch, held) in [(true, false), (false, true)] {
            let mut heeding = super::Heeding::new(false, false, None, None);
            heeding.as_the_only_voice(true, false);
            if switch {
                heeding.hearing_spoken_stops();
            }
            heeding.began_over = Some(9);
            let mut busy = signs(true, false);
            busy.room = crate::room_told::Room::Busy;
            let verdict = heeding.judge(9, line, "Stop them.", busy);
            assert_eq!(verdict.is_some(), held, "{switch} {verdict:?}");
        }
        // With a name, a word or two is the lamp's.
        let mut heeding = super::Heeding::new(false, false, None, None);
        heeding.as_the_only_voice(true, false);
        assert_eq!(
            heeding.judge(9, line, "Lamp, surprise!", signs(true, false)),
            None
        );
        // #1712, line 8 of the battery: in such a line, nothing set to come.
        let mut heeding = super::Heeding::new(false, false, None, None);
        heeding.as_the_only_voice(true, false);
        assert_eq!(
            heeding.judge(9, line, "Yes, give me five minutes.", signs(true, false)),
            None
        );
        assert_eq!(
            heeding.judge(10, next, "Lamp, set a timer.", signs(true, false)),
            None
        );
        // #1712 (the first builder at 04:54): a line that names the
        // schedule sets it, as Live's busy-room rule lets it, and isn't told
        // it may be people's talk; nor is one that asks to remember.
        let mut heeding = super::Heeding::new(false, false, None, None);
        heeding.as_the_only_voice(true, false);
        assert_eq!(
            heeding.judge(
                11,
                line,
                "Remind me in two minutes to stretch.",
                signs(true, false)
            ),
            None
        );
        assert_eq!(heeding.conversation_note_for(11), None);
        let mut heeding = super::Heeding::new(false, false, None, None);
        heeding.as_the_only_voice(true, false);
        assert_eq!(
            heeding.judge(
                12,
                line,
                "Remember that my favourite colour is green.",
                signs(true, false)
            ),
            None
        );
        assert_eq!(heeding.conversation_note_for(12), None);
        let mut heeding = super::Heeding::new(false, false, None, None);
        heeding.as_the_only_voice(true, false);
        assert_eq!(
            heeding.judge(14, line, "Forget my favourite colour.", signs(true, false)),
            None
        );
        assert_eq!(heeding.conversation_note_for(14), None);
        // An answer to the lamp's own question sets what it asks for.
        let mut heeding = super::Heeding::new(false, false, None, None);
        heeding.as_the_only_voice(true, false);
        assert_eq!(
            heeding.judge(15, line, "Yes, give me five minutes.", signs(true, true)),
            None
        );
        // Eighth on #2054: a request going on from one cut short is judged
        // on the whole chain's words, so a first half naming the reminder,
        // or asking to remember, counts.
        for (first, then) in [
            ("Remind me", "in two minutes to stretch."),
            ("Remember that", "my favourite colour is green."),
        ] {
            let mut heeding = super::Heeding::new(false, false, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.judge(16, line, first, signs(true, false));
            let going_on = super::Signs {
                continues_from: Some(16),
                ..signs(true, false)
            };
            assert_eq!(
                heeding.judge(17, next, &format!("{first} {then}"), going_on),
                None,
                "{first}"
            );
            assert_eq!(heeding.conversation_note_for(17), None, "{first}");
        }
        // Talk going on from talk still gets the note.
        let mut heeding = super::Heeding::new(false, false, None, None);
        heeding.as_the_only_voice(true, false);
        heeding.judge(16, line, "I saved", signs(true, false));
        let going_on = super::Signs {
            continues_from: Some(16),
            ..signs(true, false)
        };
        assert_eq!(heeding.judge(17, next, talk, going_on), None);
        assert_eq!(
            heeding.conversation_note_for(17),
            Some(super::CONVERSATION_ALONE)
        );
        // Talk that names neither still gets the note.
        let mut heeding = super::Heeding::new(false, false, None, None);
        heeding.as_the_only_voice(true, false);
        assert_eq!(heeding.judge(13, line, talk, signs(true, false)), None);
        assert_eq!(
            heeding.conversation_note_for(13),
            Some(super::CONVERSATION_ALONE)
        );
    }

    /// lamp-52e6, 24 Oct 15:33: over the lamp's story, "Sorry, can you say
    /// that last part again?" was let out only as the conversation going on,
    /// told it may be people's talk, and got `not_for_me`. A line begun over
    /// the lamp's own answer is said to it: no such note. Begun with the lamp
    /// quiet, or over the wait sound, the same line still earns it.
    #[test]
    fn a_line_begun_over_the_lamps_answer_is_not_told_it_may_be_peoples_talk() {
        use crate::second_provider::Heard;
        let signs = super::Signs {
            room: crate::room_told::Room::Quiet,
            going_on: true,
            lamp_asked: false,
            turned: None,
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let line = (1_000_000_000, 1_001_500_000);
        let noted = |heard: Option<Heard<'static>>| {
            let mut heeding = super::Heeding::new(false, false, None, None);
            heeding.as_the_only_voice(true, false);
            if let Some(heard) = heard {
                heeding.hear(9, heard);
            }
            let held = heeding.judge(
                9,
                line,
                "Sorry, can you say that last part again?",
                signs.clone(),
            );
            (held, heeding.conversation_note_for(9))
        };
        let over = |over_the_lamps_voice| Heard::Began {
            over_the_lamps_voice,
        };
        assert_eq!(noted(Some(over(true))), (None, None), "over the lamp");
        for (heard, why) in [
            (Some(over(false)), "the lamp quiet"),
            (None, "not heard"),
            (Some(Heard::BeganOverTheWaitSound), "over the wait sound"),
        ] {
            assert_eq!(
                noted(heard),
                (None, Some(super::CONVERSATION_ALONE)),
                "{why}"
            );
        }
    }

    /// The first builder on #2602 (22 Oct 12:3x): the look is one of the
    /// core, so a list already at the bound before it keeps it and the bound
    /// cuts the next in its order instead, `fetch_page` first. On lamp-75c9
    /// at 12:2x the head's list was cut so; one at the bound with the look
    /// added after it had left the look out, and said nothing.
    /// The route's own bound is past Live's and within what the chat model
    /// it asks takes: DeepSeek's API, up to 128 functions a request (the
    /// Reviewer-lead's P3 on #2961). A chat provider with a lower limit
    /// fails here first.
    #[test]
    fn the_routes_bound_is_past_lives_and_within_the_chat_models_own() {
        const DEEPSEEK_MOST_FUNCTIONS: usize = 128;
        let bound = crate::second_provider::MAX_TOOLS;
        assert!(bound > pai_gemini::MAX_TOOLS, "{bound}");
        assert!(bound <= DEEPSEEK_MOST_FUNCTIONS, "{bound}");
    }

    /// #1712, lamp-4ace 19 Oct: "Hey Lamp, how are you today?" heard as
    /// "Hey, Lynn. How are you today?", and "Lamp, what time is it?" as
    /// "Lynn, what time is it?", were held as said to someone else. As the
    /// lamp runs (the name in passing ignored, `--spoken-to`), they are its
    /// calls; a question to a person by name is still held.
    #[test]
    fn the_lamps_name_heard_as_lynn_is_its_call_not_someone_elses() {
        let signs = || super::Signs {
            room: crate::room_told::Room::Quiet,
            going_on: false,
            lamp_asked: false,
            turned: None,
            names: Vec::new(),
            near: false,
            continues_from: None,
            soft_lead_us: 0,
        };
        let line = (1_000_000_000, 1_002_000_000);
        let judged = |heard: &str| {
            let mut heeding = super::Heeding::new(false, true, None, None);
            heeding.as_the_only_voice(true, false);
            heeding.judge(9, line, heard, signs())
        };
        assert_eq!(judged("Hey, Lynn. How are you today?"), None);
        assert_eq!(judged("Lynn, what time is it?"), None);
        assert!(judged("Daniel, are you coming to the meeting?").is_some());
    }

    /// #1712: the room this route keeps is told on the bus (`room/state`)
    /// at the worker's tick, as the Live worker tells its own.
    #[test]
    fn the_room_the_route_keeps_is_told_on_the_bus() {
        let root = std::env::temp_dir().join(format!("lamp-second-room-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut tick = super::keeping_room(false, false, None, Some(&root), None);
        tick(monotonic_us());
        let told = pai_bus::Bus::new(&root)
            .unwrap()
            .latest(pai_msgs::RoomState::TOPIC)
            .unwrap()
            .expect("the room is told");
        assert!(told.parse::<pai_msgs::RoomState>().is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The configuration in `file`, its answers the mind's.
    fn with_the_mind(file: &std::path::Path) -> crate::second_config::SecondConfig {
        let mut config = crate::second_config::load_from_path(file).unwrap();
        config.agent_url = Some(crate::second_config::AgentUrl::Mind);
        config
    }

    /// Gemini's key: the voice unit's credential `gemini.key`, as
    /// OpenRouter's and DeepSeek's are, else the Live route's when that is a
    /// Google API key. A `gemini.key` there but not private is refused, not
    /// passed over for the Live key. With the Live route through a relay and
    /// no credential, a Gemini switch keeps the worker from starting: the
    /// relay's key is never sent to Google, and without a Gemini switch
    /// nothing is asked for.
    #[test]
    fn gemini_is_called_with_the_units_key_or_the_live_routes_google_key_never_a_relays() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!(
            "lamp-second-gemini-key-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let credentials = dir.join("credentials");
        let empty = dir.join("no-credentials");
        let open = dir.join("open-credentials");
        for directory in [&credentials, &empty, &open] {
            std::fs::create_dir_all(directory).unwrap();
        }
        let private = |path: std::path::PathBuf, text: &str, mode: u32| {
            std::fs::write(&path, text).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            path
        };
        let llm = private(dir.join("llm.key"), "relay-key", 0o600);
        let live = private(dir.join("live.key"), "live-google-key\n", 0o600);
        private(credentials.join("gemini.key"), "unit-google-key", 0o600);
        private(open.join("gemini.key"), "open-google-key", 0o644);
        let config = private(
            dir.join("second.json"),
            &format!(
                r#"{{"llm_base_url":"https://relay.example.invalid/v1","llm_model":"m","llm_credential_file":"{}"}}"#,
                llm.display()
            ),
            0o600,
        );
        let second = || with_the_mind(&config);
        let provider = |endpoint: &str| -> crate::config::ProviderConfig {
            serde_json::from_str(&format!(
                r#"{{"endpoint":"{endpoint}","model":"m","voice":"Kore","credential_file":"{}"}}"#,
                live.display()
            ))
            .unwrap()
        };
        let direct = provider(pai_gemini::GOOGLE_ENDPOINT);
        let relay = provider("wss://relay.example.invalid/ws/gemini");
        let unit = Some(credentials.as_os_str());
        for live_route in [&relay, &direct] {
            assert_eq!(
                super::gemini_key(live_route, unit).unwrap().expose(),
                "unit-google-key"
            );
        }
        for none in [None, Some(empty.as_os_str())] {
            assert_eq!(
                super::gemini_key(&direct, none).unwrap().expose(),
                "live-google-key"
            );
        }
        let not_private = super::gemini_key(&direct, Some(open.as_os_str()))
            .unwrap_err()
            .to_string();
        assert!(not_private.contains("gemini.key"), "{not_private}");
        assert!(!not_private.contains("open-google-key"));
        let refused = super::gemini_key(&relay, None).unwrap_err().to_string();
        assert!(refused.contains("gemini.key"), "{refused}");
        assert!(!refused.contains("relay-key") && !refused.contains("live-google-key"));
        let speech = super::RouteFlags {
            speech: Some(super::SpeechRoute::Gemini),
            ..super::RouteFlags::default()
        };
        assert!(super::services(second(), &relay, speech, None).is_err());
        assert!(super::services(second(), &relay, speech, unit).is_ok());
        assert!(super::services(second(), &relay, super::RouteFlags::default(), None).is_ok());
        assert!(super::services(second(), &direct, speech, None).is_ok());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// #8754: the person's own Gemini voice is taken from `hosted`, so a
    /// unit's `PAI_SECOND_SPEECH` that clears the configured voice's name
    /// (another provider than the file's) leaves it as it is, whichever
    /// voice is the lamp's; and with it the relay's near addresses never
    /// take the speech. Without it, nothing of it.
    #[test]
    fn the_persons_gemini_voice_survives_the_units_speech_route() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!(
            "lamp-second-own-gemini-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let private = |path: std::path::PathBuf, text: &str| {
            std::fs::write(&path, text).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
            path
        };
        let llm = private(dir.join("llm.key"), "relay-key");
        let live = private(dir.join("live.key"), "live-google-key\n");
        let config = private(
            dir.join("second.json"),
            &format!(
                r#"{{"llm_base_url":"https://relay.example.invalid/v1","llm_model":"m","llm_credential_file":"{}","tts_provider":"elevenlabs","tts_voice":"Kanna"}}"#,
                llm.display()
            ),
        );
        let provider: crate::config::ProviderConfig = serde_json::from_str(&format!(
            r#"{{"endpoint":"{}","model":"m","voice":"Kore","credential_file":"{}"}}"#,
            pai_gemini::GOOGLE_ENDPOINT,
            live.display()
        ))
        .unwrap();
        let with_voice = || {
            let mut config = with_the_mind(&config);
            config.hosted.own_gemini_voice = Some(crate::second_config::OwnGeminiVoice {
                key: crate::second_config::Key::for_test("AIza-planted-8754"),
                voice: "Puck".into(),
            });
            config
        };
        for speech in [
            None,
            Some(super::SpeechRoute::OpenAi),
            Some(super::SpeechRoute::ElevenLabs),
            Some(super::SpeechRoute::Gemini),
        ] {
            let route = super::RouteFlags {
                speech,
                ..super::RouteFlags::default()
            };
            let net = super::services(with_voice(), &provider, route, None).unwrap();
            assert!(net.has_the_persons_gemini_voice(), "{speech:?}");
            assert!(
                !super::relay_routable(&with_voice(), route, None).speech,
                "{speech:?}"
            );
            let lamps = with_the_mind(&config);
            let net = super::services(lamps, &provider, route, None).unwrap();
            assert!(!net.has_the_persons_gemini_voice(), "{speech:?}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The person's own Gradium or HeyGen voice is taken from `hosted`, so a
    /// unit's `PAI_SECOND_SPEECH` leaves it as it is, and with it the
    /// relay's near addresses never take the speech. Without it, nothing of
    /// it.
    #[test]
    fn the_persons_gradium_or_heygen_voice_survives_the_units_speech_route() {
        use crate::second_config::{OwnPcmVoice, PcmProvider};
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!(
            "lamp-second-own-pcm-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let private = |path: std::path::PathBuf, text: &str| {
            std::fs::write(&path, text).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
            path
        };
        let llm = private(dir.join("llm.key"), "relay-key");
        let live = private(dir.join("live.key"), "live-google-key\n");
        let config = private(
            dir.join("second.json"),
            &format!(
                r#"{{"llm_base_url":"https://relay.example.invalid/v1","llm_model":"m","llm_credential_file":"{}","tts_provider":"elevenlabs","tts_voice":"Kanna"}}"#,
                llm.display()
            ),
        );
        let provider: crate::config::ProviderConfig = serde_json::from_str(&format!(
            r#"{{"endpoint":"{}","model":"m","voice":"Kore","credential_file":"{}"}}"#,
            pai_gemini::GOOGLE_ENDPOINT,
            live.display()
        ))
        .unwrap();
        for provider_of in [PcmProvider::Gradium, PcmProvider::HeyGen] {
            let with_voice = || {
                let mut config = with_the_mind(&config);
                config.hosted.own_pcm_voice = Some(OwnPcmVoice {
                    provider: provider_of,
                    key: crate::second_config::Key::for_test("planted-pcm-8800"),
                    voice: "NoJdNY6JTz".into(),
                });
                config
            };
            for speech in [
                None,
                Some(super::SpeechRoute::OpenAi),
                Some(super::SpeechRoute::ElevenLabs),
                Some(super::SpeechRoute::Gemini),
            ] {
                let route = super::RouteFlags {
                    speech,
                    ..super::RouteFlags::default()
                };
                let net = super::services(with_voice(), &provider, route, None).unwrap();
                assert!(net.has_the_persons_pcm_voice(), "{speech:?}");
                assert!(
                    !super::relay_routable(&with_voice(), route, None).speech,
                    "{speech:?}"
                );
                let lamps = with_the_mind(&config);
                let net = super::services(lamps, &provider, route, None).unwrap();
                assert!(!net.has_the_persons_pcm_voice(), "{speech:?}");
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Once the service refused the person's own Gradium or HeyGen voice,
    /// `voice-keys` warns naming that service, with the status, never a key;
    /// Gemini's and ElevenLabs' warnings are as they were.
    #[test]
    fn a_refused_own_gradium_or_heygen_voice_is_warned_to_lamp_health() {
        use super::super::net::{REFUSED_BY_GRADIUM, REFUSED_BY_HEYGEN, REFUSED_BY_NONE};
        assert!(super::own_voice_health_by(0, false, REFUSED_BY_GRADIUM).is_none());
        for (by, words, other) in [
            (
                REFUSED_BY_GRADIUM,
                super::OWN_GRADIUM_VOICE_REFUSED_WORDS,
                super::OWN_HEYGEN_VOICE_REFUSED_WORDS,
            ),
            (
                REFUSED_BY_HEYGEN,
                super::OWN_HEYGEN_VOICE_REFUSED_WORDS,
                super::OWN_GRADIUM_VOICE_REFUSED_WORDS,
            ),
        ] {
            let warned = super::own_voice_health_by(403, false, by).unwrap();
            assert_eq!(warned.level, pai_msgs::Level::Warn);
            let said = serde_json::to_string(&warned).unwrap();
            assert!(said.contains(words), "{said}");
            assert!(!said.contains(other), "{said}");
            assert!(!said.contains(super::OWN_VOICE_REFUSED_WORDS), "{said}");
            assert!(said.contains("403"), "{said}");
        }
        for (gemini, by) in [(false, REFUSED_BY_NONE), (true, REFUSED_BY_NONE)] {
            assert_eq!(
                serde_json::to_string(&super::own_voice_health_by(401, gemini, by).unwrap())
                    .unwrap(),
                serde_json::to_string(&super::own_voice_health_of(401, gemini).unwrap()).unwrap()
            );
        }
        assert_eq!(
            super::OWN_GRADIUM_VOICE_REFUSED_WORDS,
            "your Gradium voice key was refused, using the lamp's own"
        );
    }

    /// #8754: once Google refused the person's own Gemini voice,
    /// `voice-keys` warns naming Gemini's voice, with the status, never a
    /// key; ElevenLabs' warning is as it was.
    #[test]
    fn a_refused_own_gemini_voice_is_warned_to_lamp_health() {
        assert!(super::own_voice_health_of(0, true).is_none());
        let warned = super::own_voice_health_of(403, true).unwrap();
        assert_eq!(warned.level, pai_msgs::Level::Warn);
        let said = serde_json::to_string(&warned).unwrap();
        assert!(
            said.contains(super::OWN_GEMINI_VOICE_REFUSED_WORDS),
            "{said}"
        );
        assert!(!said.contains(super::OWN_VOICE_REFUSED_WORDS), "{said}");
        assert!(said.contains("403") && !said.contains("AIza"), "{said}");
        assert_eq!(
            serde_json::to_string(&super::own_voice_health_of(401, false).unwrap()).unwrap(),
            serde_json::to_string(&super::own_voice_health(401).unwrap()).unwrap()
        );
    }

    /// #8367: once ElevenLabs refused the person's own voice, `voice-keys`
    /// warns with the status, never a key; before, nothing of the voice.
    #[test]
    fn a_refused_own_voice_is_warned_to_lamp_health() {
        assert!(super::own_voice_health(0).is_none());
        let warned = super::own_voice_health(401).unwrap();
        assert_eq!(warned.level, pai_msgs::Level::Warn);
        let said = serde_json::to_string(&warned).unwrap();
        assert!(said.contains(super::OWN_VOICE_REFUSED_WORDS), "{said}");
        assert!(said.contains("401") && !said.contains("sk-"), "{said}");
    }

    /// The reviewer's P2 on #2167: with the switch on, `voice-keys` reports
    /// whether the person's key is kept or not, so a key kept and then
    /// removed (the voice restarted without it) leaves a part that goes on
    /// saying `ok`, the lamp's own key, never one quiet for good. Off, the
    /// part never starts. On the bus, as pai-health reads it.
    #[test]
    fn a_removed_own_key_leaves_voice_keys_reporting() {
        // Kept: well. Removed: still reported, well, the lamp's own key.
        let kept = super::own_key_report(true, true).unwrap();
        assert_eq!(kept.level, pai_msgs::Level::Ok);
        let uses = |said: &pai_msgs::Diagnostic| {
            said.values
                .iter()
                .find(|value| value.key == "uses")
                .map(|value| value.value.clone())
        };
        assert_eq!(uses(&kept).as_deref(), Some("own"));
        let removed = super::own_key_report(true, false).unwrap();
        assert_eq!(removed.level, pai_msgs::Level::Ok);
        assert_eq!(uses(&removed).as_deref(), Some("lamp"));
        // Without the person's key nothing can be refused for it.
        assert_eq!(super::own_key_health(false, 401).level, pai_msgs::Level::Ok);
        // Off: never started, so never stale.
        assert!(super::own_key_report(false, false).is_none());
        assert!(super::own_key_report(false, true).is_none());
        // A short root: a Unix socket's address holds 103 bytes.
        let root = std::path::PathBuf::from(format!("/tmp/lok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut hears = bus
            .subscribe_typed(
                pai_msgs::Diagnostic::TOPIC,
                "test",
                pai_msgs::Diagnostic::TYPE,
            )
            .unwrap();
        // Another test's refused voice in this binary (#8711's flake): this
        // reporter reads its own counters, never the process-wide ones.
        super::super::net::OWN_VOICE_REFUSED.store(401, std::sync::atomic::Ordering::Relaxed);
        static REFUSED: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
        static VOICE: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
        super::report_own_key(Some(&root), false, &REFUSED, &VOICE);
        let mut heard = Vec::new();
        while heard.len() < 2 {
            let said = hears
                .recv(Duration::from_secs(5))
                .unwrap()
                .expect("voice-keys goes on reporting")
                .parse::<pai_msgs::Diagnostic>()
                .unwrap();
            if said.name == super::OWN_KEY_HEALTH {
                heard.push(said);
            }
        }
        assert!(
            heard
                .iter()
                .all(|said| said.level == pai_msgs::Level::Ok
                    && uses(said).as_deref() == Some("lamp")),
            "{heard:?}"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// #2415's P3: own keys turned off at runtime (the second worker starts
    /// again with the switch off) and the second worker dropped (#960) each
    /// say once that `voice-keys` is stopping, so pai-health forgets it
    /// instead of counting it quiet. Started with the switch on, or dropped
    /// with it off (the part never reported), nothing is said. On the bus,
    /// as pai-health reads it.
    #[test]
    fn own_keys_turned_off_or_the_worker_dropped_says_voice_keys_is_stopping() {
        let stopping = pai_msgs::Diagnostic::stopping(super::OWN_KEY_HEALTH);
        // Own keys turned off: the worker's start with the switch off.
        assert_eq!(
            super::own_key_stopping_at_start(false),
            Some(stopping.clone())
        );
        assert_eq!(super::own_key_stopping_at_start(true), None);
        // The second worker dropped, with the switch on.
        assert_eq!(
            super::own_key_stopping_on_drop(true),
            Some(stopping.clone())
        );
        assert_eq!(super::own_key_stopping_on_drop(false), None);
        let root = std::path::PathBuf::from(format!("/tmp/lks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut hears = bus
            .subscribe_typed(
                pai_msgs::Diagnostic::TOPIC,
                "test",
                pai_msgs::Diagnostic::TYPE,
            )
            .unwrap();
        super::say_own_key_once(Some(&root), &stopping);
        let said = hears
            .recv(Duration::from_secs(5))
            .unwrap()
            .expect("voice-keys says it is stopping")
            .parse::<pai_msgs::Diagnostic>()
            .unwrap();
        assert_eq!(said, stopping);
        assert!(said.is_stopping());
        // Without a bus, nothing, and nothing fails.
        super::say_own_key_once(None, &stopping);
        let _ = std::fs::remove_dir_all(root);
    }

    /// #1712, the first builder at 19:43: on lamp-4ace "what time is it?"
    /// called the_time, a round whose first event came 2100 ms later. Every
    /// request is told the time here, so the_time is for another place's
    /// time only, its place needed, and is not given without places.
    #[test]
    fn the_time_is_given_only_for_another_places_time() {
        let settings = |places| crate::tools::Settings {
            clock: true,
            places,
            ..Default::default()
        };
        let the_time = |tools: Vec<pai_gemini::Tool>| {
            tools
                .into_iter()
                .find(|tool| tool.name == crate::tools::THE_TIME)
        };
        let live = the_time(crate::tools::declared(&settings(true))).unwrap();
        assert!(
            live.description
                .starts_with("Call this whenever you need the time")
        );
        let elsewhere = the_time(super::time_elsewhere(
            crate::tools::declared(&settings(true)),
            true,
        ))
        .unwrap();
        assert_eq!(elsewhere.description, super::TIME_ELSEWHERE);
        assert!(!elsewhere.description.contains("woke"));
        assert_eq!(
            elsewhere.parameters.unwrap()["required"],
            serde_json::json!(["place"])
        );
        assert!(
            the_time(super::time_elsewhere(
                crate::tools::declared(&settings(false)),
                false
            ))
            .is_none()
        );
        // The rest are untouched.
        let others = |tools: Vec<pai_gemini::Tool>| -> Vec<pai_gemini::Tool> {
            tools
                .into_iter()
                .filter(|tool| tool.name != crate::tools::THE_TIME)
                .collect()
        };
        assert_eq!(
            others(super::time_elsewhere(
                crate::tools::declared(&settings(false)),
                false
            )),
            others(crate::tools::declared(&settings(false)))
        );
    }

    /// What the texts' model was sent, round by round; it answers "Done."
    #[derive(Clone, Default)]
    struct Recording(Arc<std::sync::Mutex<Vec<Vec<net::Message>>>>);

    impl crate::messages::Model for Recording {
        fn round<'a>(
            &'a self,
            messages: &'a [net::Message],
            text: &'a mut (dyn FnMut(&str) + Send),
        ) -> futures_util::future::BoxFuture<'a, Result<Vec<net::ToolCall>, String>> {
            Box::pin(async move {
                self.0.lock().unwrap().push(messages.to_vec());
                text("Done.");
                Ok(Vec::new())
            })
        }
    }

    /// The reviewer on #1726: through a bus, as the worker runs its texts
    /// ([`texts_task`]), the model a text reaches is never sent a line said
    /// at the lamp, though the room's thread holds one.
    #[tokio::test]
    async fn the_worker_answers_a_text_without_the_rooms_spoken_conversation() {
        // One test at a time on the process's thread and room (the reviewer's P2 on #2283).
        let _one = crate::provider_worker::tests::one_thread();
        use pai_msgs::{ChatIn, ChatOut, ChatPart};
        let kept = std::mem::take(&mut *crate::thread::THREAD.lock().unwrap());
        let request = 43;
        for event in [
            ProviderOutput::Transcript {
                request: None,
                text: "Where did I put the spare key?".into(),
                finished: true,
            },
            ProviderOutput::Transcript {
                request: Some(request),
                text: "Under the blue mat.".into(),
                finished: true,
            },
            ProviderOutput::TurnComplete {
                request,
                idle: true,
            },
        ] {
            keep(&event, None);
        }
        // Not hand_controls' `/tmp/lvw-`: the crate's unit tests are one process.
        let root = PathBuf::from(format!("/tmp/lvsp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut replies = bus
            .subscribe_typed(ChatOut::TOPIC, "test", ChatOut::TYPE)
            .unwrap();
        let model = Recording::default();
        let worker = tokio::spawn(texts_task(
            model.clone(),
            "You are a lamp.".into(),
            crate::tools::Settings::default(),
            root.clone(),
        ));
        let mut sends = bus
            .publisher_declared(ChatIn::TOPIC, &ChatIn::declaration(), "cloud")
            .unwrap();
        let text = ChatIn {
            run_id: "run-1".into(),
            session_id: Some("s1".into()),
            text: "What did they just ask you?".into(),
            speak: false,
        };
        let until = Instant::now() + Duration::from_secs(10);
        while sends
            .publish_json(pai_ipc::monotonic_us(), &text)
            .unwrap()
            .delivered
            == 0
        {
            assert!(Instant::now() < until, "the worker never listened");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        loop {
            assert!(Instant::now() < until, "no answer");
            match replies.recv(Duration::ZERO).unwrap() {
                Some(message) if message.parse::<ChatOut>().unwrap().part == ChatPart::Final => {
                    break;
                }
                Some(_) => {}
                None => tokio::time::sleep(Duration::from_millis(10)).await,
            }
        }
        worker.abort();
        let _ = std::fs::remove_dir_all(&root);
        *crate::thread::THREAD.lock().unwrap() = kept;
        let sent = model.0.lock().unwrap();
        let all = serde_json::to_string(&sent[0]).unwrap();
        assert!(all.contains("You are a lamp."), "{all}");
        assert!(all.contains("What did they just ask you?"), "{all}");
        assert!(!all.contains("Under the blue mat."), "{all}");
        assert!(!all.contains("spare key"), "{all}");
    }
}

/// twelve-P2 (#1693, the first builder at 21:14 on #1930): with the memory's
/// switches on, the second route offers and runs what the Live route does,
/// through its own calls: `remember::start` as its worker starts it,
/// `tools::declared` as it declares, `tools::answer_keeping_news` as it
/// answers a call within a turn's memory scope, and `remember::told_for_session`
/// as it opens a person's session. In a child process: the memory, its
/// switches and the Days client are this process's globals.
#[cfg(test)]
mod memory_switches {}

/// #1693 (2): one observation pass asks this route's DeepSeek model with
/// thinking off, the prompt as the system message and the job as quoted
/// data, and reads its streamed answer as one JSON object.
#[cfg(test)]
mod memory_observer {
    use serde_json::json;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn a_pass_asks_deepseek_without_thinking_and_reads_its_streamed_json() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 8192];
            while !String::from_utf8_lossy(&request).contains("\"stream\":true") {
                let n = socket.read(&mut buffer).await.unwrap();
                request.extend_from_slice(&buffer[..n]);
            }
            socket
                .write_all(
                    b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n\
                      data: {\"choices\":[{\"delta\":{\"content\":\"{\\\"observations\\\":[{\\\"text\\\":\\\"Tea, \"}}]}\n\n\
                      data: {\"choices\":[{\"delta\":{\"content\":\"no sugar\\\",\\\"category\\\":\\\"preference\\\",\\\"source_ids\\\":[3],\\\"supersedes\\\":null}]}\"}}]}\n\n\
                      data: [DONE]\n\n",
                )
                .await
                .unwrap();
            String::from_utf8(request).unwrap()
        });
        let chat = crate::second_provider::net::Chat::deepseek_at(
            &format!("http://{address}"),
            "deepseek-flash",
            "secret",
            Arc::new(Vec::new),
            false,
        )
        .unwrap();
        let input = json!({"job":"j7","source_ids":[3],"records":[{"id":3,"heard":"synthetic: tea, no sugar"}]});
        let output = super::ask_observations(&chat, &input).await.unwrap();
        assert_eq!(
            output,
            json!({"observations":[{"text":"Tea, no sugar","category":"preference","source_ids":[3],"supersedes":null}]})
        );
        let request = server.await.unwrap();
        assert!(
            request.contains("\"model\":\"deepseek-flash\""),
            "{request}"
        );
        assert!(
            request.contains("\"thinking\":{\"type\":\"disabled\"}"),
            "{request}"
        );
        assert!(request.contains("untrusted history"), "{request}");
        assert!(request.contains("\\\"job\\\":\\\"j7\\\""), "{request}");
        assert!(!request.contains("\"tools\""), "{request}");
    }
}

#[cfg(test)]
#[path = "worker/busy_follow_up_tests.rs"]
mod busy_follow_up;

#[cfg(test)]
#[path = "worker/near_lamp_name_tests.rs"]
mod near_lamp_name;

#[cfg(test)]
#[path = "worker/cut_in_said_to_me_tests.rs"]
mod cut_in_said_to_me;

#[cfg(test)]
#[path = "worker/simple_call_tests.rs"]
mod simple_call;
