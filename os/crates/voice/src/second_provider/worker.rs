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
            | ProviderInput::LampSaid {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::TurnOpened {
                request,
                privacy_generation,
            }
            | ProviderInput::Written {
                request,
                privacy_generation,
                ..
            }
            | ProviderInput::Talk {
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
                Some(Control::StartCapture | Control::ConnectReference { .. }) => {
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

/// The worker's flag when this route is the lamp's only voice
/// (`PAI_VOICE_ROUTE=second`): it says due reminders, and takes its input
/// late as the Live worker does.
pub const ONLY_VOICE_FLAG: &str = "--only-voice";

pub const GEMINI_SPEECH_FLAG: &str = "--gemini-speech";

/// The lamp's one voice (`PAI_SECOND_SPEECH`): every sentence it says, its
/// reminders and the skills' say, and never another's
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

    /// The worker's flags for these switches, in order.
    pub fn flags(&self) -> Vec<&'static str> {
        let mut flags = Vec::new();
        if self.only_voice {
            flags.push(ONLY_VOICE_FLAG);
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
        let only_voice = next(ONLY_VOICE_FLAG);
        let speech = SPEECHES
            .iter()
            .find(|(.., flag)| next(flag))
            .map(|(speech, ..)| *speech);
        (Self { only_voice, speech }, flags)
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
    match phonon_chosen(own_keys, credentials, crate::language::now()) {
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
/// cut: those not a core skill's). A core skill's function and the lamp's
/// own actions are never in it.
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

/// Why a line is let out with `PAI_SIMPLE_CALL`: it called the lamp.
pub(crate) const SIMPLE_CALLED: &str =
    "a detector wake, direct greeting, tap or computer turn called the lamp";

/// Why a line is let out with `PAI_SIMPLE_CALL`: begun within 20 s of the
/// end of the lamp's last words.
pub(crate) const SIMPLE_GOING_ON: &str =
    "begun within 20 s of the end of the lamp's last words (PAI_SIMPLE_CALL)";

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

/// The services' configuration as the files say it now: the installed one,
/// the unit's settings, language and chosen voice over it (#1712), then the
/// person's own keys, with `PAI_OWN_KEYS=on` (#2094); and the journal's lines
/// on those.
fn configured(
    file: &Path,
    own_keys_on: bool,
) -> io::Result<(crate::second_config::SecondConfig, Vec<String>)> {
    Ok(crate::second_config::load_from_path(file)?
        .with_environment(|name| pai_env::var_os(name))?
        .with_own_keys(
            own_keys_on,
            pai_env::var_os(crate::second_config::CREDENTIALS_ENV).as_deref(),
        ))
}

pub fn serve(
    channels: WorkerChannels,
    boots: WorkerBoots,
    provider_config: &Path,
    second_config: &Path,
    files: crate::provider_worker::Files,
    route: RouteFlags,
) -> io::Result<()> {
    let provider = Arc::new(crate::config::ProviderConfig::load(provider_config)?);
    let character = provider.instruction(false)?;
    let own_keys_on =
        pai_env::var_os(crate::second_config::OWN_KEYS_ENV).is_some_and(|value| value == "on");
    let chosen = crate::language::Chosen::now();
    let (config, lines) = configured(second_config, own_keys_on)?;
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
    // The names of the acts the lamp can do, as `act/library` says them.
    if let Some(root) = files.bus_root.as_deref() {
        crate::second_provider::net::key_terms::follow_acts(root);
    }
    // The owner's place's names too, with PAI_OWNER_PLACE=on (#4333).
    crate::owner_place::start_terms();
    // Each chat answer's tokens and each declined turn counted for the day,
    // with PAI_VOICE_DAY_TALLY=on (`day_tally`, #7347): numbers only.
    crate::day_tally::start_from_environment();
    let checked = checks_sounds(&files);
    let tools = files.tools;
    start_tasks(&tools);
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
    let texts_from = {
        let provider = provider.clone();
        // As kept now, in the language now; one unreadable leaves the first.
        let character = move || {
            provider
                .instruction(false)
                .unwrap_or_else(|_| character.clone())
        };
        (character, tools.clone())
    };
    let owner_faces = tools.who.clone();
    let owner_file = Some(PathBuf::from(crate::owner::FILE));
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
    let app_start = app_taker.map(|taker| crate::app_triggers::AppStart(taker));
    // The relay's routes, asked on the runtime below (#2882).
    let routes_task = net.routes_task();
    // Forgets reach the account's history (`PAI_HISTORY_FORGET`, #7771).
    let history_forget_task = net.history_forget_task();
    // Another language or voice chosen while this worker runs: the services
    // are made again as at its start, for the next line.
    let again = {
        let file = second_config.to_owned();
        let provider = provider.clone();
        move || {
            let (config, lines) = configured(&file, own_keys_on)?;
            for line in lines {
                eprintln!("pai-voice second: {line}");
            }
            services(config, &provider, route, credentials.as_deref())
        }
    };
    let net = crate::second_provider::in_language::InLanguage::new(net, chosen, again);
    let mut engine = Engine::new(Arc::new(net))
        .with_memory_scope(boots.own, face_cache.clone())
        .checking_sounds(checked)
        .ending_spoken_stops(files.spoken_stop_ends)
        .holding_hand_on(files.said_as_heard)
        .saying_the_limit();
    // Every line's words by its own number, for `hearing/line`.
    if files.bus_root.is_some() {
        engine = engine
            .telling_every_line(Arc::new(crate::hearing::words))
            .telling_words_so_far(Arc::new(crate::hearing::so_far))
            .telling_each_start(Arc::new(crate::hearing::begun));
    }
    // The owner's app-paired computers' daily notes counts (C157,
    // `PAI_SERVICE_RECORDS_SDK=on`): a thread of its own; off, nothing.
    crate::service_records::sdk_counts::start();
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
    // The answer's first piece goes after a few words, not the whole first
    // clause or sentence: Gemini's speech is asked a piece at a time, and the
    // configured voice waited for a 9-word clause on lamp-4ace (#1712).
    engine = engine.cutting_first_words(crate::second_provider::first_words_for(
        route.gemini_speech(),
    ));
    // The next line's speech to text kept connected (#1712), and the first
    // line's opened before it (#2135); not with Parakeet ([`keeps_a_listener`]).
    engine = engine.keeping_a_listener_ready(keep_listener);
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
        let language = crate::language::now().map_or("en", crate::language::Language::code);
        // Where the lamp is and what it speaks are read again at each line:
        // both may be set after the worker starts.
        let care = crate::care_line::Care::reading(crate::care_line::CareLines::installed());
        eprintln!(
            "pai-voice second: words of self-harm are answered with care and the care line for region {} in {language} (PAI_CARE_LINE)",
            care.region().as_deref().unwrap_or("not known")
        );
        let care = std::sync::Arc::new(care);
        // `pai-mind`'s model has the line's words, and is told when the voice says them.
        if let Some(root) = files.bus_root.as_deref()
            && let Err(error) = pai_bus::Bus::new(root).and_then(|bus| care.tell_on(&bus))
        {
            eprintln!("pai-voice second: the care line is not told on the bus: {error}");
        }
        engine = engine.caring(Some(care));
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
    // As the lamp's only voice this route keeps the room itself (#1712).
    if route.only_voice {
        engine = engine.keeping_room(keeping_room(
            files.attention && files.spoken_to,
            files.cut_ins_not_talk,
            files.room_file.as_deref(),
            files.bus_root.as_deref(),
        ));
    }
    if files.attention {
        let lines = Arc::new(Mutex::new(LineVoices::default()));
        // The connected services ask whose voice a line is in
        // (`crate::services::VoiceAsk`): a read in full only in the
        // conversation's or the owner's enrolled one, and a send begun in
        // the echo tail of the lamp's words only in the asker's.
        {
            let lines = lines.clone();
            crate::services::judging_voices(Arc::new(move |ask| {
                let mut lines = lines.lock().ok()?;
                let voices = lines.voices.as_mut()?;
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
        // Only as the lamp's only voice: a standby beside Live prints none.
        let model = files
            .same_voice
            .clone()
            .filter(|_| route.only_voice && files.same_voice_for_services);
        if checking_the_voice(&lines, model, services_on, |model| {
            crate::same_voice::Prints::beside_voice(model)
                .map(|prints| Box::new(prints) as Box<dyn crate::same_voice::Printer>)
        }) {
            // The owner's print, kept for the services' send gate, goes on a
            // sign-out with the services' tokens (`account/state`).
            crate::owner_voice::watch_sign_outs(files.bus_root.as_deref());
            if let Some(folder) = services_folder
                && let Ok(mut lines) = lines.lock()
            {
                lines.printing_only_while_linked(crate::services::Linked::new(folder));
            }
        }
        // Whom a line is for is `pai-call`'s to say (`PAI_SIMPLE_CALL=on`).
        if crate::second_provider::simple_call_on() {
            engine = engine.taking_simple_calls();
            if let Some(root) = files.bus_root.as_deref() {
                engine = engine.settling(crate::settled::start(root)?);
            }
        }
        // Talk left unanswered makes the room busy for the world's room word.
        if files.name_or_follow_up
            && let Ok(mut room) = crate::room_told::room().lock()
        {
            room.count_held_talk(true);
        }
        engine = engine.hearing(hearing_hook(&lines));
        // A camera close or a mute: no voice print of the caller outlives it.
        let forgets = lines.clone();
        engine = engine.forgetting_on_privacy(Box::new(move || {
            if let Ok(mut lines) = forgets.lock() {
                lines.privacy_changed();
            }
        }));
        engine = engine.telling_what_it_did(Arc::new(move |did| {
            if let Ok(mut lines) = lines.lock() {
                lines.lamp_did(did);
            }
        }));
        // pai-name's hearings, read on a subscriber of their own: the name
        // heard in a piece counts for the line going on from it (#1712).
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
                engine = engine
                    .knowing_the_name_heard(Arc::new(move |from_us| hearings.named_since(from_us)));
            }
            Err(why) => eprintln!(
                "pai-voice second: a name heard in a line cut short is not the next line's: pai-name's hearings {why} (#7891)"
            ),
        }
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

/// A voice make changed as its say-back waited for a yes (#7912), made
/// again for the line `request` that changed it, off that line's turn
/// (Heron's HOLD 3 on #7936: the turn is told the change at once), as a
/// make whose turn was cut says its line ([`made_running`]): through the
/// say service, its say-back's yes forced as usual.
pub(crate) fn run_remade(request: u64, work: crate::make_queue::Work) {
    run_remade_with(request, work, say_made_line);
}

/// [`run_remade`] with its `say`. A remake that failed with no line of its own (the part not
/// running, a brief refused, the judge's unclear ask with
/// `PAI_MAKE_NO_ASKS`, the same ask refused) says why (Twelve's and Heron's
/// HOLD on #7936): the person was told they'll hear when it's ready, so it
/// is said whatever they said since. One dropped
/// by their later no has no error and says nothing.
fn run_remade_with(
    request: u64,
    work: crate::make_queue::Work,
    say: impl FnOnce(String) + Send + 'static,
) {
    let work: crate::make_queue::Work = Box::new(move || {
        let answer = work();
        crate::make_skill_local::failed_unless_said(|| {
            crate::make_queue::failed_line(REMADE_LABEL, &answer.told)
        });
        answer
    });
    run_off_turn(request, work, say);
}

/// What a remake's failed line calls it ([`run_remade_with`]): "I couldn't
/// make it with your change: …".
const REMADE_LABEL: &str = "it with your change";

/// A make run with no turn waiting on it, on a thread of its own, its line
/// given to `say`.
fn run_off_turn(
    request: u64,
    work: crate::make_queue::Work,
    say: impl FnOnce(String) + Send + 'static,
) {
    let pending = crate::make_skill_local::Pending::begin();
    let running = std::thread::Builder::new()
        .name("pai-voice-made-again".into())
        .spawn(move || {
            let (answer, made) = make_on_this_thread(request, work, std::sync::Weak::new());
            let line = made
                .map(|(line, _)| line)
                .or_else(|| crate::make_queue::line_to_say(&answer.told));
            if let Some(line) = line {
                let line =
                    crate::skill_write_yes::said_by_the_say_service(request, &line).unwrap_or(line);
                say(line);
            }
            drop(pending);
        });
    if running.is_err() {
        eprintln!("pai-voice second: request {request}: a make again couldn't run: no thread");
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
            out.tell(now, now_us);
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

/// Each heard line's voice, printed for the linked services' judge alone
/// ([`checking_the_voice`]), and when the lamp's words end, for a write that
/// waits for its "send" (`crate::services`). It judges no line.
#[derive(Default)]
pub(crate) struct LineVoices {
    voices: Option<crate::same_voice::Voices<Box<dyn crate::same_voice::Printer>>>,
    /// Whether a service is linked, asked again as each line begins: a line is
    /// printed only while one is.
    linked: Option<Arc<crate::services::Linked>>,
    /// When the lamp's words sent will have been played, on the monotonic
    /// clock. A stop, or a line begun over them, ends them there.
    said_until_us: Option<u64>,
    /// The newest requests whose words were told: each with
    /// [`Self::said_until_us`] before its first words, and where its own end.
    /// One never heard takes the end back to the first.
    said_by: std::collections::VecDeque<(u64, Option<u64>, u64)>,
}

/// How many requests' told words [`LineVoices::said_by`] keeps.
const SAID_BY_KEPT: usize = 8;

/// The same-voice child, made by `start` with `model`, for the linked services'
/// judge: only while services are on, and never in the private room
/// (`person::private_room`), where no line is held to a voice. Whether it runs.
fn checking_the_voice(
    lines: &Mutex<LineVoices>,
    model: Option<PathBuf>,
    services_on: bool,
    start: impl FnOnce(PathBuf) -> std::io::Result<Box<dyn crate::same_voice::Printer>>,
) -> bool {
    let Some(model) = model else {
        return false;
    };
    let why_not = if crate::person::private_room() {
        Some("the lamp is a private room (PAI_PRIVATE_ROOM)".to_owned())
    } else if !services_on {
        Some("no linked services are on".to_owned())
    } else {
        match start(model) {
            Ok(printer) => {
                if let Ok(mut lines) = lines.lock() {
                    lines.voices =
                        Some(crate::same_voice::Voices::new(printer).for_services_only(true));
                }
                None
            }
            Err(error) => Some(error.to_string()),
        }
    };
    if let Some(why) = why_not {
        eprintln!("pai-voice second: no line's voice is printed: {why}");
        return false;
    }
    eprintln!(
        "pai-voice second: a line's voice is judged for the linked services only: a send's voice and a read in full, a heard line printed only while a service is linked"
    );
    // The owner's enrolled print, for the send gate alone (`crate::owner_voice`).
    crate::owner_voice::enable();
    true
}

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

/// Each spoken line's sound, to the services' prints ([`Engine::hearing`]).
fn hearing_hook(lines: &Arc<Mutex<LineVoices>>) -> crate::second_provider::Hearing {
    let lines = lines.clone();
    Arc::new(move |request, heard| {
        if let Ok(mut lines) = lines.lock() {
            lines.hear(request, heard);
        }
    })
}

impl LineVoices {
    /// Lines are printed only while a service is linked, as `linked` says: a
    /// link made or removed counts from the next line, with no restart.
    fn printing_only_while_linked(&mut self, linked: Arc<crate::services::Linked>) {
        if let Some(voices) = self.voices.take() {
            let open = linked.clone();
            self.voices = Some(voices.asking_only_while(move || open.now()));
            self.linked = Some(linked);
        }
    }

    /// A spoken line's sound. As it begins, a write waiting for its "send" is
    /// told, so it is timed from here and not from when its words come, and
    /// whether it began within the tail of the lamp's words.
    fn hear(&mut self, request: u64, heard: crate::second_provider::Heard<'_>) {
        use crate::second_provider::Heard;
        if let Heard::Began {
            over_the_lamps_voice,
        } = heard
        {
            // A line begun over the lamp's voice cut it.
            if over_the_lamps_voice {
                self.words_end_by(monotonic_us());
            }
            let in_tail = self.said_until_us.is_some_and(|until_us| {
                monotonic_us() <= until_us.saturating_add(super::own_echo::TAIL_US)
            });
            crate::services::voice_began(
                request,
                over_the_lamps_voice,
                in_tail,
                std::time::Instant::now(),
            );
            if let Some(linked) = &self.linked {
                linked.check();
            }
        }
        let Some(voices) = self.voices.as_mut() else {
            return;
        };
        match heard {
            Heard::Began {
                over_the_lamps_voice,
            } => voices.began(request, !over_the_lamps_voice),
            Heard::Samples(samples) => voices.heard(request, samples),
            Heard::Ended => voices.ended(request),
        }
    }

    /// The lamp's words end at `at_us` at the latest.
    fn words_end_by(&mut self, at_us: u64) {
        self.said_until_us = self.said_until_us.map(|until_us| until_us.min(at_us));
    }

    /// What the lamp did, for when its words end.
    pub(crate) fn lamp_did(&mut self, did: crate::second_provider::Did) {
        use crate::second_provider::Did;
        match did {
            Did::Spoke(_) => {}
            Did::Said(request, until_us) => {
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
                self.said_until_us = self.said_until_us.max(Some(until_us));
            }
            // Unless a later answer's words have moved the end on since.
            Did::Unheard(request) => {
                if let Some(&(_, before, own)) =
                    self.said_by.iter().rev().find(|(of, _, _)| *of == request)
                    && self.said_until_us == Some(own)
                {
                    self.said_until_us = before;
                }
            }
            Did::OwnLine(until_us) => {
                self.said_until_us = self.said_until_us.max(Some(until_us));
            }
            Did::WentQuiet(at_us) => self.words_end_by(at_us),
            Did::Stopped => self.words_end_by(monotonic_us()),
        }
    }

    /// The camera closed or reopened, or the microphone was muted or unmuted
    /// ([`Gate::install`]): the caller's print goes.
    pub(crate) fn privacy_changed(&mut self) {
        if let Some(voices) = self.voices.as_mut() {
            voices.forget_the_caller();
        }
        crate::voices_lately::forget();
    }
}

fn unix_ms(at: SystemTime) -> u64 {
    at.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis().try_into().unwrap_or(u64::MAX))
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
    character: impl Fn() -> String + Send + Sync + 'static,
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
            &character(),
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
    character: impl Fn() -> String + Send + Sync + 'static,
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
/// none is lost. Under the speech split, Nova's alone, once the lamp speaks. Nova
/// through the relay, and Deepgram's own address, keep one, as before.
fn keeps_a_listener(config: &crate::second_config::SecondConfig) -> bool {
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
    if let ProviderInput::Written { request, text, .. } = command {
        note(thread, *request, text);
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
/// request is dropped.
fn keeps_pending(event: &ProviderOutput, retired_through: u64) -> bool {
    output_request(event).is_none_or(|request| request > retired_through)
}

#[cfg(test)]
mod route_checks;

#[cfg(test)]
mod tests {

    /// C40: the pass is told `OBSERVE_KEPT` only for a job given `"kept"`.
    #[test]
    fn the_observation_prompt_tells_kept_only_with_kept() {
        let plain = observe_system_prompt(&serde_json::json!({"job":"j"}));
        assert!(!plain.contains(crate::remember::OBSERVE_KEPT));
        let kept =
            observe_system_prompt(&serde_json::json!({"job":"j","kept":[{"id":1,"text":"x"}]}));
        assert!(kept.ends_with(crate::remember::OBSERVE_KEPT));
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

    struct SilentVoice;
    impl crate::same_voice::Printer for SilentVoice {
        fn ask(&mut self, _request: u64, _samples: &[i16]) -> bool {
            true
        }
        fn answer(&mut self) -> Option<(u64, Result<Vec<f32>, String>)> {
            None
        }
    }

    /// The child starts only while the linked services are on and the room is
    /// not a private one, and its prints are the services' alone.
    #[test]
    fn the_services_alone_start_the_same_voice_for_themselves() {
        let starts = |services_on: bool| {
            let lines = Mutex::new(LineVoices::default());
            let mut started = false;
            let runs = super::checking_the_voice(
                &lines,
                Some(PathBuf::from("/models/campplus.onnx")),
                services_on,
                |_| {
                    started = true;
                    Ok(Box::new(SilentVoice) as Box<dyn crate::same_voice::Printer>)
                },
            );
            assert_eq!(lines.lock().unwrap().voices.is_some(), started);
            assert_eq!(runs, started);
            started
        };
        assert!(starts(true));
        assert!(!starts(false), "no services, no child");
        // The private room: no line is held to a voice, so no child.
        crate::person::set_private_room_for_test(Some(true));
        assert!(!starts(true), "the private room, no child");
        crate::person::set_private_room_for_test(None);
        // No model: nothing.
        let lines = Mutex::new(LineVoices::default());
        assert!(!super::checking_the_voice(&lines, None, true, |_| {
            unreachable!("no model, no child")
        }));
        // A child that did not start prints nothing.
        assert!(!super::checking_the_voice(
            &lines,
            Some(PathBuf::from("/models/campplus.onnx")),
            true,
            |_| Err(std::io::Error::other("no model")),
        ));
        assert!(lines.lock().unwrap().voices.is_none());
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
        let printing = LineVoices {
            voices: Some(crate::same_voice::Voices::new(
                Box::new(Voice(asked.clone())) as Box<dyn crate::same_voice::Printer>,
            )),
            ..LineVoices::default()
        };
        let lines = Arc::new(Mutex::new(printing));
        let hook = super::hearing_hook(&lines);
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
        // Without the gate, every line.
        line(1);
        assert_eq!(*asked.lock().unwrap(), [1]);
        let linked = crate::services::Linked::told(false);
        lines
            .lock()
            .unwrap()
            .printing_only_while_linked(linked.clone());
        line(2);
        line(3);
        assert_eq!(*asked.lock().unwrap(), [1], "no link, no print asked");
        linked.set(true);
        line(4);
        line(5);
        assert_eq!(*asked.lock().unwrap(), [1, 4, 5], "linked later: printed");
        linked.set(false);
        line(6);
        assert_eq!(*asked.lock().unwrap(), [1, 4, 5], "unlinked: no print");
    }

    /// When the lamp's words end, for a write that waits for its "send": the
    /// latest told end, an unheard answer's taken back, and a stop's by now.
    #[test]
    fn the_lamps_words_end_where_they_were_last_heard() {
        use crate::second_provider::Did;
        let mut lines = LineVoices::default();
        let later = monotonic_us() + 60_000_000;
        lines.lamp_did(Did::Said(1, later));
        lines.lamp_did(Did::Said(2, later + 5));
        assert_eq!(lines.said_until_us, Some(later + 5));
        lines.lamp_did(Did::Unheard(2));
        assert_eq!(lines.said_until_us, Some(later), "back to before its words");
        lines.lamp_did(Did::Stopped);
        assert!(lines.said_until_us.unwrap() <= monotonic_us());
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
    /// `LineVoices::privacy_changed`); a renewed authority with neither does not.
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
        crate::task_asked::keep_handed_by(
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
            quoted: false,
            news: true,
            moment: false,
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
            quoted: false,
            news: false,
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

    /// #9364: an agent's answer said as an add-on's quoted line is the lamp's
    /// own words said aloud too: kept as one of the lamp's lines, and every
    /// person's turn is told the words said, never a note.
    #[test]
    fn an_agents_quoted_answer_is_the_lamps_line() {
        let now = std::time::Instant::now();
        let quoted = ProviderInput::Written {
            moment: false,
            request: 2,
            session: 1,
            privacy_generation: 1,
            text: "Hermes: the report is done.".to_owned(),
            quoted: true,
            news: false,
        };
        let mut thread = crate::thread::Thread::new();
        keep_written(&mut thread, &quoted, true, None);
        thread.lamp_for(2, "Hermes says the report is done.", now, None);
        // The quoted line is the room's.
        let rooms = thread.recent_for(None, now, std::time::Duration::from_secs(600), 12);
        assert_eq!(rooms.len(), 1, "{rooms:?}");
        assert_eq!(rooms[0].lamp, "Hermes says the report is done.");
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
            quoted: false,
            news: false,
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
    /// at the desk (`PAI_DESK_OWNER_HOLD`): a nudge is the owner's own
    /// exchange, told back to the owner's turn once, as their own (not as
    /// the room's), with its note.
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
        let written = |request: u64, text: &str, quoted: bool| ProviderInput::Written {
            moment: false,
            request,
            session: 1,
            privacy_generation: 1,
            text: text.to_owned(),
            quoted,
            news: false,
        };
        let said = [
            (
                written(1, "(Sip of water: suggest a glass of water.)", false),
                "Time for some water.",
            ),
            (
                written(2, "Hermes: the report is done.", true),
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
        assert_eq!(told.len(), 1, "the owner's own lines only: {told:?}");
        assert_eq!(told[0].lamp, "Time for some water.");
        assert_eq!(
            told[0].written.as_deref(),
            Some("(Sip of water: suggest a glass of water.)")
        );
        assert_eq!(thread.kept_for_of(2), None, "nothing marked");
        // An agent's answer is the room's.
        let rooms: Vec<_> = thread
            .recent_for(None, now, window, 12)
            .into_iter()
            .map(|said| said.lamp)
            .collect();
        assert_eq!(rooms, ["Hermes says the report is done."]);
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
            let mut tick = super::keeping_room(false, false, Some(&first), None);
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
            let _tick = super::keeping_room(false, false, Some(&second), None);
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

    #[test]
    fn the_second_worker_takes_the_coordinators_flags() {
        let dir = Path::new("/run/pai-voice");
        let flags = strings(&[
            "--thread-file",
            "/run/pai-voice/thread.json",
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
                let _tick = super::keeping_room(false, cut_ins_not_talk, None, None);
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
                let _tick = super::keeping_room(true, false, None, None);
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

    /// #1712: the room this route keeps is told on the bus (`room/state`)
    /// at the worker's tick, as the Live worker tells its own.
    #[test]
    fn the_room_the_route_keeps_is_told_on_the_bus() {
        let root = std::env::temp_dir().join(format!("lamp-second-room-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut tick = super::keeping_room(false, false, None, Some(&root));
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
        config.agent_url = Some(crate::second_config::AgentUrl);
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
            || "You are a lamp.".into(),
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
#[path = "worker/simple_call_tests.rs"]
mod simple_call;
