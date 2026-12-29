//! Capture by the gate's word (`gate/senses`): the lamp's microphone on Linux, `bus:mic1` on any system. Bus/filesystem work stays on one
//! bounded pump; it cannot stall revocation in the microphone owner.
use crate::{Arguments, NAME, log};
#[cfg(target_os = "linux")]
use alsa::{
    Direction, ValueOr,
    pcm::{Access, Format, HwParams, PCM},
};
use pai_bus::{Bus, Message, Notice, Subscriber, service::Server};
#[cfg(target_os = "linux")]
use pai_ears::{BLOCK, RATE};
use pai_ears::{
    Settings,
    classes::{Classified, Model},
    own_sound::OwnSound,
    privacy::{Capture, CaptureOwner, Emission, PublicationGate, SensesGate},
    somebody,
};
use pai_msgs::{
    Audio, Diagnostic, GateSenses, Level, RoomSound, Somebody, SoundClasses, SpeakerPlayed,
    SuddenSound, Voice, VoiceState,
};
use std::{
    io,
    path::Path,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const TICK: Duration = Duration::from_millis(2);
const BATCH: usize = 16;
const CAPACITY: usize = 16;
const RETRY_US: u64 = 2_000_000;

enum Device {
    #[cfg(target_os = "linux")]
    Alsa(PCM),
    Bus(Box<pai_ears::bus_input::BusInput>),
    #[cfg(test)]
    StandIn(stand_in::Ring),
}

impl Device {
    fn open(name: &str, bus_root: Option<&Path>) -> io::Result<Self> {
        #[cfg(test)]
        if name.starts_with(stand_in::PREFIX) {
            return stand_in::Ring::open(name).map(Self::StandIn);
        }
        if pai_ears::bus_input::is_bus_device(name) {
            let bus = match bus_root {
                Some(root) => Bus::new(root)?,
                None => Bus::from_environment()?,
            };
            return pai_ears::bus_input::BusInput::on(&bus).map(|input| Self::Bus(Box::new(input)));
        }
        Self::room(name)
    }

    #[cfg(not(target_os = "linux"))]
    fn room(name: &str) -> io::Result<Self> {
        Err(io::Error::other(format!(
            "listening to {name} needs the lamp's Linux"
        )))
    }

    #[cfg(target_os = "linux")]
    fn room(name: &str) -> io::Result<Self> {
        // Unlike the compatibility path, no read waits for a complete block.
        let pcm = PCM::new(name, Direction::Capture, true).map_err(io::Error::other)?;
        {
            let hardware = HwParams::any(&pcm).map_err(io::Error::other)?;
            hardware
                .set_access(Access::RWInterleaved)
                .map_err(io::Error::other)?;
            hardware
                .set_format(Format::s16())
                .map_err(io::Error::other)?;
            hardware.set_channels(1).map_err(io::Error::other)?;
            hardware
                .set_rate(RATE, ValueOr::Nearest)
                .map_err(io::Error::other)?;
            hardware
                .set_period_size_near(BLOCK as i64, ValueOr::Nearest)
                .map_err(io::Error::other)?;
            hardware
                .set_buffer_size_near(BLOCK as i64 * 10)
                .map_err(io::Error::other)?;
            pcm.hw_params(&hardware).map_err(io::Error::other)?;
        }
        if pcm
            .hw_params_current()
            .map_err(io::Error::other)?
            .get_rate()
            .map_err(io::Error::other)?
            != RATE
        {
            return Err(io::Error::other("room microphone rate is not 16 kHz"));
        }
        pcm.start().map_err(io::Error::other)?;
        Ok(Self::Alsa(pcm))
    }
}

impl Capture for Device {
    fn read(&mut self, samples: &mut [i16]) -> io::Result<usize> {
        match self {
            Self::Bus(input) => input.read(samples),
            #[cfg(test)]
            Self::StandIn(ring) => ring.read(samples),
            #[cfg(target_os = "linux")]
            Self::Alsa(pcm) => match pcm.io_i16().and_then(|reader| reader.readi(samples)) {
                Ok(count) => Ok(count),
                Err(error)
                    if io::Error::from_raw_os_error(error.errno()).kind()
                        == io::ErrorKind::WouldBlock =>
                {
                    Ok(0)
                }
                Err(error) => Err(io::Error::other(error)),
            },
        }
    }

    fn discard(&mut self) -> io::Result<()> {
        match self {
            #[cfg(target_os = "linux")]
            Self::Alsa(pcm) => PCM::drop(pcm).map_err(io::Error::other),
            Self::Bus(input) => input.discard(),
            #[cfg(test)]
            Self::StandIn(_) => Ok(()),
        }
    }
}

struct Input {
    message: Message,
    fence: u64,
}

enum Output {
    Sound {
        emission: Emission,
        fence: u64,
        at_us: u64,
    },
    Health {
        open: bool,
        failures: u64,
        /// [`pai_ears::privacy::health_words`].
        words: &'static str,
        observed_us: u64,
    },
}

struct Shared {
    export: bool,
    pcm: pai_ears::pcm::SharedMailbox,
    publication: PublicationGate,
    /// The voice says that it speaks. Its state goes with the old voice; the sound itself is below.
    speaking: AtomicBool,
    /// The lamp itself sounds until then ([`OwnSound`]).
    sounds_until_us: AtomicU64,
    stop: AtomicBool,
}

impl Shared {
    /// Whether what the microphone hears at `now_us` has the lamp's own sound in it.
    fn own(&self, now_us: u64) -> bool {
        self.speaking.load(Ordering::Acquire)
            || now_us < self.sounds_until_us.load(Ordering::Acquire)
    }

    fn new(export: bool) -> Self {
        Self {
            export,
            pcm: pai_ears::pcm::SharedMailbox::new(export),
            publication: PublicationGate::default(),
            speaking: AtomicBool::new(false),
            sounds_until_us: AtomicU64::new(0),
            stop: AtomicBool::new(false),
        }
    }
    fn revoke(&self) {
        self.publication.fence();
        self.pcm.invalidate();
    }
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            duration.as_millis().min(u128::from(u64::MAX)) as u64
        })
}

fn input(
    subscriber: &mut Subscriber,
    gate: &mut SensesGate,
    sender: &SyncSender<Input>,
    shared: &Shared,
) -> io::Result<bool> {
    let before = (
        subscriber.malformed(),
        subscriber.expired(),
        subscriber.wrong_type(),
        subscriber.repeated(),
    );
    let message = subscriber.recv(Duration::ZERO)?;
    let after = (
        subscriber.malformed(),
        subscriber.expired(),
        subscriber.wrong_type(),
        subscriber.repeated(),
    );
    if before != after {
        gate.close();
        shared.revoke();
    }
    // A gate that is late closes by its last word running out.
    if subscriber.notices().contains(&Notice::SourceGone) {
        gate.close();
        shared.revoke();
    }
    let Some(message) = message else {
        return Ok(false);
    };
    let previous = gate.epoch();
    let valid = gate.observe(&message, pai_ipc::monotonic_us()).is_ok();
    if !valid || previous != gate.epoch() || message.publisher_restarted {
        shared.revoke();
    }
    if !valid {
        return Ok(true);
    }
    let fence = shared.publication.generation();
    match sender.try_send(Input { message, fence }) {
        Ok(()) => {}
        Err(TrySendError::Full(_)) => {
            gate.close();
            shared.revoke();
        }
        Err(TrySendError::Disconnected(_)) => return Err(io::Error::other("capture owner ended")),
    }
    Ok(true)
}

/// `gate/senses`, from its one writer (`pai-gate.service`), checked by the kernel on a lamp.
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_senses(bus: &Bus) -> io::Result<Subscriber> {
    bus.subscribe_from(
        GateSenses::TOPIC,
        "ears_privacy",
        GateSenses::TYPE,
        GateSenses::WRITERS,
    )
}

/// Off Linux no kernel names a writer, and a test on Linux is no `pai-gate.service`: typed only.
#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe_senses(bus: &Bus) -> io::Result<Subscriber> {
    bus.subscribe_typed(GateSenses::TOPIC, "ears_privacy", GateSenses::TYPE)
}

/// `speaker/played`, from its one writer (`pai-sound.service`) on a lamp, as [`subscribe_senses`].
#[cfg(all(target_os = "linux", not(test)))]
fn subscribe_played(bus: &Bus) -> io::Result<Subscriber> {
    let writers = SpeakerPlayed::WRITERS;
    bus.subscribe_from(
        SpeakerPlayed::TOPIC,
        "ears_own",
        SpeakerPlayed::TYPE,
        writers,
    )
}

#[cfg(not(all(target_os = "linux", not(test))))]
fn subscribe_played(bus: &Bus) -> io::Result<Subscriber> {
    bus.subscribe_typed(SpeakerPlayed::TOPIC, "ears_own", SpeakerPlayed::TYPE)
}

fn connected(
    bus: &Bus,
    clock_id: &str,
    gate: &mut SensesGate,
    sender: &SyncSender<Input>,
    output: &Receiver<Output>,
    classes: Option<&Receiver<Classified>>,
    shared: &Shared,
) -> io::Result<()> {
    let mut privacy = subscribe_senses(bus)?;
    let mut played = subscribe_played(bus)?;
    let mut own = OwnSound::default();
    let mut levels = bus.publisher_declared(RoomSound::TOPIC, &RoomSound::declaration(), NAME)?;
    let mut sudden =
        bus.publisher_declared(SuddenSound::TOPIC, &SuddenSound::declaration(), NAME)?;
    let mut health = bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), NAME)?;
    let mut classes = match classes {
        Some(receiver) => Some((
            receiver,
            bus.publisher_declared(SoundClasses::TOPIC, &SoundClasses::declaration(), NAME)?,
        )),
        None => None,
    };
    let mut audio = None;
    let mut audio_retry = pai_ears::pcm::ExportRetry::default();
    let mut looked = 0;
    loop {
        if shared.stop.load(Ordering::Acquire) {
            return Ok(());
        }
        let drained = pai_ears::pcm::drain_privacy(|| input(&mut privacy, gate, sender, shared))?;
        if !drained {
            gate.close();
            shared.revoke();
        }
        // Optional export faults must not tear down healthy metadata/capture.
        // Filesystem work precedes PCM access, followed by another bounded
        // privacy drain: a mute queued during slow preparation wins.
        if shared.export && drained && audio_retry.ready(pai_ipc::monotonic_us()) {
            let prepared = (|| {
                if audio.is_none() {
                    shared.pcm.invalidate(); // No replay across publisher recovery.
                    audio = Some(pai_ears::pcm::audio_publisher(bus, NAME)?);
                }
                audio.as_mut().expect("created").prepare_guarded_event()
            })();
            let publication = match prepared {
                Err(error) => Err(error),
                Ok(()) => {
                    let drained =
                        pai_ears::pcm::drain_privacy(|| input(&mut privacy, gate, sender, shared))?;
                    if !drained {
                        gate.close();
                        shared.revoke();
                        Ok(())
                    } else {
                        (|| {
                            if let Some(pcm) = shared
                                .pcm
                                .take(&shared.publication, pai_ipc::monotonic_us())
                            {
                                let at_us = pcm.captured_at_us();
                                if let Some(packet) =
                                    pcm.pack(&shared.publication, pai_ipc::monotonic_us())?
                                    && let Some(bytes) = packet.bytes_if_allowed(
                                        &shared.publication,
                                        pai_ipc::monotonic_us(),
                                    )
                                {
                                    match audio.as_mut().expect("prepared").publish_bytes_guarded(
                                        at_us,
                                        Audio::ENCODING,
                                        bytes,
                                        || {
                                            packet.allows(
                                                &shared.publication,
                                                pai_ipc::monotonic_us(),
                                            )
                                        },
                                    ) {
                                        Ok(_) => {}
                                        // Never retry a possibly partially delivered block.
                                        Err(error)
                                            if error.kind() == io::ErrorKind::PermissionDenied => {}
                                        Err(error) => return Err(error),
                                    }
                                }
                            }
                            Ok(())
                        })()
                    }
                }
            };
            match publication {
                Ok(()) => {
                    if audio_retry.recovered() {
                        log("optional mic1 audio export recovered");
                    }
                }
                Err(_) => {
                    audio = None;
                    shared.pcm.invalidate();
                    if audio_retry.failed(pai_ipc::monotonic_us()) {
                        log(
                            "optional mic1 audio export unavailable; metadata continues; retry in 2 s",
                        );
                    }
                }
            }
        } else if shared.export {
            shared.pcm.invalidate();
        }
        // Only bounded metadata is queued, never PCM. A blocked publication
        // stops the gate's word; the independent owner then closes on expiry.
        for _ in 0..BATCH {
            match output.try_recv() {
                Ok(Output::Sound {
                    emission,
                    fence,
                    at_us,
                }) => {
                    if let Some(level) = emission.heard.level
                        && shared.publication.allows(
                            emission.permit,
                            fence,
                            pai_ipc::monotonic_us(),
                        )
                    {
                        levels.publish_json(at_us, &level)?;
                    }
                    if let Some(sound) = emission.heard.sudden
                        && shared.publication.allows(
                            emission.permit,
                            fence,
                            pai_ipc::monotonic_us(),
                        )
                    {
                        sudden.publish_json(at_us, &sound)?;
                        log(&crate::sudden_line(&sound));
                    }
                }
                Ok(Output::Health {
                    open,
                    failures,
                    words,
                    observed_us,
                }) => {
                    let report = Diagnostic::new(Level::Ok, NAME, words)
                        .with("privacy_controls", "on")
                        .with("capture_open_observed", open)
                        .with("capture_observed_us", observed_us)
                        .with("capture_clock_id", clock_id)
                        .with("capture_failures", failures);
                    health.publish_json(observed_us, &report)?;
                    sudden.alive()?;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
        // Scores leave only while their capture era still holds authority
        // now; the header keeps the audio's end, never the publish time.
        if let Some((receiver, publisher)) = classes.as_mut() {
            for _ in 0..BATCH {
                let Ok(classified) = receiver.try_recv() else {
                    break;
                };
                let now = pai_ipc::monotonic_us();
                if classified.publishable(&shared.publication, now) {
                    let at_us = match &classified.classes {
                        SoundClasses::Scored { window, .. } => window.end_us,
                        SoundClasses::Unavailable { .. } => now,
                    };
                    publisher.publish_json(at_us, &classified.classes)?;
                }
            }
        }
        for _ in 0..BATCH {
            let Some(message) = played.recv(Duration::ZERO)? else {
                break;
            };
            if let Ok(sound) = message.parse::<SpeakerPlayed>()
                && sound.check().is_ok()
            {
                own.played(&sound, pai_ipc::monotonic_us());
                shared
                    .sounds_until_us
                    .store(own.until_us(), Ordering::Release);
            }
        }
        let now = pai_ipc::monotonic_us();
        if now.saturating_sub(looked) >= 100_000 {
            looked = now;
            let state = bus.latest(VoiceState::TOPIC)?.and_then(|message| {
                unix_ms()
                    .checked_sub(message.header.at_unix_ms)
                    .is_some_and(|age| age < 3_000)
                    .then(|| message.parse::<VoiceState>().ok())
                    .flatten()
            });
            let speaking = state
                .as_ref()
                .is_some_and(|state| state.state == Voice::Speaking);
            shared.speaking.store(speaking, Ordering::Release);
        }
        thread::park_timeout(TICK);
    }
}

fn pump(
    bus: Bus,
    clock_id: String,
    sender: SyncSender<Input>,
    output: Receiver<Output>,
    classes: Option<Receiver<Classified>>,
    shared: Arc<Shared>,
) {
    let mut gate = SensesGate::new(clock_id.clone());
    while !shared.stop.load(Ordering::Acquire) {
        gate.close();
        shared.revoke();
        let _ = connected(
            &bus,
            &clock_id,
            &mut gate,
            &sender,
            &output,
            classes.as_ref(),
            &shared,
        );
        shared.revoke();
        shared.speaking.store(false, Ordering::Release);
        if !shared.stop.load(Ordering::Acquire) {
            thread::park_timeout(Duration::from_millis(250));
        }
    }
}

/// Where the person's yes to room sounds is taken from, on a lamp with no
/// slide.
enum RoomSoundsYes {
    /// `consent/state`, from the voice's service alone
    /// (`pai_msgs::ConsentFollow`): a lamp's microphone, always. The
    /// consent folder is never read.
    Topic(pai_msgs::ConsentFollow),
    /// The developer's own yes file on a developer's computer
    /// (`--device bus:mic1` with `PAI_EARS_ROOM_SOUNDS_FILE`, in no product
    /// unit): the simulator keeps it in its own folder, never under
    /// `/var/lib`, as no voice there is a service the kernel can name.
    Developer(std::path::PathBuf),
}

impl RoomSoundsYes {
    /// Whether the yes holds now: one atomic read on the topic.
    fn holds(&self) -> bool {
        match self {
            Self::Topic(follow) => follow.allowed(pai_msgs::consent::ROOM_SOUNDS),
            Self::Developer(path) => pai_msgs::consent::allowed(
                path,
                pai_msgs::consent::ROOM_SOUNDS,
                pai_msgs::consent::noticing_by_default(),
            ),
        }
    }

    /// Where it is taken from, for the journal.
    fn named(&self) -> String {
        match self {
            Self::Topic(_) => pai_msgs::ConsentState::TOPIC.to_owned(),
            Self::Developer(path) => path.display().to_string(),
        }
    }
}

/// Room sound classes (#1669): model loading and inference run on their own
/// thread, never on capture or the pump; capture only offers blocks. On a
/// lamp with no slide (`route`, `PAI_PRIVACY_CONTROLS=no-slide`) only while
/// the person's yes (`yes`, asked every `YES_EVERY_US`) holds (the lead's
/// decision, First on #1722 at 07:33): with none, capture's blocks are
/// refused before anything is copied; a yes starts it, and a no drops its
/// window, says `privacy` and waits for the next, all with no restart. On no route but
/// `on` and `no-slide`: no thread, no model, no handoff for capture and no
/// publisher for the pump.
fn start_classes(
    route: Option<&str>,
    yes: impl FnOnce() -> RoomSoundsYes,
    model: Arc<OneModel>,
    shared: &Arc<Shared>,
) -> io::Result<(
    Option<pai_ears::classes::Handoff>,
    Option<Receiver<Classified>>,
)> {
    let yes = match pai_ears::classes::start(route) {
        pai_ears::classes::Start::NotOnThisRoute => {
            log("the sound classes need PAI_PRIVACY_CONTROLS=on or no-slide: no classifier runs");
            return Ok((None, None));
        }
        pai_ears::classes::Start::OnYes => Some(yes()),
        pai_ears::classes::Start::Start => None,
    };
    let (handoff, intake) = pai_ears::classes::handoff();
    let (send_classes, receive_classes) = mpsc::sync_channel(4);
    let worker_shared = shared.clone();
    if let Some(yes) = &yes {
        intake.admit(false);
        log(&format!(
            "the sound classes on a lamp with no slide: they run only while the yes to room sounds holds on {}",
            yes.named()
        ));
    }
    thread::Builder::new()
        .name("ears-classes".into())
        .spawn(move || {
            let mut said_yes = None;
            loop {
                if worker_shared.stop.load(Ordering::Acquire) {
                    return;
                }
                if let Some(yes) = &yes
                    && !yes.holds()
                {
                    if said_yes != Some(false) {
                        said_yes = Some(false);
                        log(&format!(
                            "no yes to room sounds on {}: the classifier holds no sound and waits for one",
                            yes.named()
                        ));
                    }
                    intake.admit(false);
                    thread::sleep(Duration::from_micros(pai_ears::classes::YES_EVERY_US));
                    continue;
                }
                if yes.is_some() && said_yes != Some(true) {
                    said_yes = Some(true);
                    log("a yes to room sounds: the classifier runs");
                }
                let scorer = model.get();
                intake.admit(true);
                let ended = pai_ears::classes::serve(
                    &intake,
                    &worker_shared.publication,
                    &worker_shared.stop,
                    pai_ipc::monotonic_us,
                    scorer.map(|model| |features: &[f32]| model.score(features)),
                    |classified| {
                        // A stalled pump drops results; they would go stale.
                        let _ = send_classes.try_send(classified);
                    },
                    || yes.as_ref().is_none_or(RoomSoundsYes::holds),
                );
                intake.admit(yes.is_none());
                if ended != pai_ears::classes::Ended::NoYes {
                    return;
                }
            }
        })?;
    log(
        "ears/classes scores mic1 locally; at most one patch of one capture era (under 2 s) is held in memory, none written",
    );
    Ok((Some(handoff), Some(receive_classes)))
}

/// The one model of [`start_classes`]' thread and [`start_somebody`]'s, loaded by whichever needs it
/// first and kept after.
struct OneModel {
    path: Option<String>,
    loaded: OnceLock<Option<Model>>,
}

impl OneModel {
    fn new(path: Option<String>) -> Arc<Self> {
        Arc::new(Self {
            path,
            loaded: OnceLock::new(),
        })
    }

    fn get(&self) -> Option<&Model> {
        self.loaded
            .get_or_init(|| {
                pai_ears::classes::model_from(self.path.as_deref())
                    .inspect_err(|error| log(&format!("ears/classes says invalid_model: {error}")))
                    .ok()
            })
            .as_ref()
    }
}

/// How long a wait for a call lasts before the stop is looked at again.
const STOP_SEEN: Duration = Duration::from_secs(1);
/// The pause after a call that could not be received or answered, so that a broken socket never
/// keeps the thread spinning.
const AFTER_A_FAULT: Duration = Duration::from_millis(100);

/// `ears/somebody` on a thread of its own, so that a long line's sound never holds up the room's:
/// answered only while the microphones are open. It needs no yes to room sounds, so its model is
/// loaded without one: it is given what the hearing took as a line, never the room, and keeps
/// nothing (the PM on #12964, 26 Dec 08:14).
fn start_somebody(bus: &Bus, model: Arc<OneModel>, shared: Arc<Shared>) -> io::Result<()> {
    let mut server = Server::bind_private(
        bus,
        Somebody::SERVICE,
        Somebody::TYPE,
        NAME,
        Somebody::CALLERS,
    )?;
    thread::Builder::new()
        .name("ears-somebody".into())
        .spawn(move || {
            let frontend = pai_ears::classes::Frontend::new();
            let model = model.get();
            let mut kept = somebody::Kept::default();
            while !shared.stop.load(Ordering::Acquire) {
                let open = || shared.publication.opening(pai_ipc::monotonic_us());
                if let Err(error) =
                    somebody::serve_one(&mut server, &frontend, model, &mut kept, open, STOP_SEEN)
                {
                    log(&format!("{}: {error}", Somebody::SERVICE));
                    thread::sleep(AFTER_A_FAULT);
                }
            }
        })?;
    Ok(())
}

/// How long the route may go with no open word from the gate before it is
/// said, once.
const NO_PERMISSION_SAID_AFTER_US: u64 = 10_000_000;

/// The once-only line for a route that never opens (Third's yes on #1722,
/// 04:37): with the senses not open for 10 s since the start or the last
/// open word, it is said once in the process's life, so a lamp whose gate
/// doesn't run says why it hears nothing, instead of waiting silently.
#[derive(Default)]
struct Unpermitted {
    since_us: Option<u64>,
    said: bool,
}

impl Unpermitted {
    fn note(&mut self, permitted: bool, now_us: u64) -> Option<&'static str> {
        if permitted {
            self.since_us = None;
            return None;
        }
        let since = *self.since_us.get_or_insert(now_us);
        if self.said || now_us.saturating_sub(since) < NO_PERMISSION_SAID_AFTER_US {
            return None;
        }
        self.said = true;
        Some(
            "the gate has not said that the senses are open for 10 s: the microphone stays closed until it \
             does (muted, the slide closed or not read, or pai-gate not running)",
        )
    }
}

/// Where the person's yes to room sounds is taken from: `consent/state` on
/// `bus`, except on a developer's computer (`--device bus:mic1`, in no product
/// unit), where `PAI_EARS_ROOM_SOUNDS_FILE` names an absolute path of the developer's own (the simulator keeps it
/// in its own folder, never under `/var/lib`). On a lamp's microphone the variable is not read.
fn room_sounds_yes(device: &str, bus: &Bus) -> RoomSoundsYes {
    match room_sounds_file_given(device, pai_env::var_os("PAI_EARS_ROOM_SOUNDS_FILE")) {
        Some(path) => RoomSoundsYes::Developer(path),
        None => RoomSoundsYes::Topic(
            pai_msgs::ConsentFollow::start(bus, pai_ears::classes::CONSENT_SUBSCRIBER)
                .unwrap_or_else(|error| {
                    log(&format!(
                        "{} can't be heard ({error}): no yes to room sounds, so no classifier runs",
                        pai_msgs::ConsentState::TOPIC
                    ));
                    pai_msgs::ConsentFollow::default()
                }),
        ),
    }
}

/// The developer's own yes file, on a bus microphone only.
fn room_sounds_file_given(
    device: &str,
    given: Option<std::ffi::OsString>,
) -> Option<std::path::PathBuf> {
    given
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute() && pai_ears::bus_input::is_bus_device(device))
}

pub(super) fn run(arguments: &Arguments) -> io::Result<()> {
    let bus = match &arguments.bus {
        Some(root) => Bus::new(root)?,
        None => Bus::from_environment()?,
    };
    let clock_id = pai_bus::kernel_boot_id()
        .ok_or_else(|| io::Error::other("this system's boot id cannot be read"))?
        .to_owned();
    let mut owner = CaptureOwner::<Device>::new(
        clock_id.clone(),
        Settings {
            rise_db: arguments.rise_db,
            ..Settings::default()
        },
    );
    let export = pai_ears::pcm::export_enabled(
        pai_env::var("PAI_BUS_AUDIO").ok().as_deref(),
        pai_env::var("PAI_PRIVACY_CONTROLS").ok().as_deref(),
    )?;
    let shared = Arc::new(Shared::new(export));
    let revoke_before_close = shared.clone();
    owner.before_close(move || {
        // This also covers discard performed inside read/observe failures:
        // the pump must lose authority before a driver can block teardown.
        revoke_before_close
            .publication
            .update(None, revoke_before_close.publication.generation());
        revoke_before_close.pcm.invalidate();
    });
    let (send_input, input) = mpsc::sync_channel(CAPACITY);
    let (output, receive_output) = mpsc::sync_channel(CAPACITY);
    let model = OneModel::new(pai_env::var("PAI_EARS_CLASSES_MODEL").ok());
    let (classes, receive_classes) = start_classes(
        pai_env::var("PAI_PRIVACY_CONTROLS").ok().as_deref(),
        || room_sounds_yes(&arguments.device, &bus),
        model.clone(),
        &shared,
    )?;
    if classes.is_some()
        && let Err(error) = start_somebody(&bus, model, shared.clone())
    {
        log(&format!("{} isn't served: {error}", Somebody::SERVICE));
    }
    let pump_shared = shared.clone();
    let worker = thread::Builder::new()
        .name("ears-privacy-bus".into())
        .spawn(move || {
            pump(
                bus,
                clock_id,
                send_input,
                receive_output,
                receive_classes,
                pump_shared,
            )
        })?;
    log("privacy controls on; microphone waits for the gate's word that the senses are open");
    if export {
        log(
            "PAI_BUS_AUDIO=on: raw mic1/audio export enabled while the gate keeps the senses open; bus recorders may retain PCM",
        );
    }
    let result = (|| {
        let mut seen_fence = shared.publication.generation();
        let mut failures = 0u64;
        let mut does_not_open = false;
        let mut retry_at = 0u64;
        // Whether the microphone has brought a block since it last failed.
        let mut brought = false;
        let mut reported = 0u64;
        let mut unpermitted = Unpermitted::default();
        loop {
            let fence = shared.publication.generation();
            if fence != seen_fence || fence == u64::MAX {
                owner.invalidate()?;
                shared.pcm.invalidate();
                seen_fence = fence;
            }
            let mut drained = false;
            for _ in 0..BATCH {
                match input.try_recv() {
                    Ok(input) if input.fence == seen_fence => {
                        // Malformed input is optional loss, but capture is
                        // mandatory closed until a later fresh valid word.
                        if owner
                            .observe(&input.message, pai_ipc::monotonic_us())
                            .is_err()
                        {
                            shared.publication.update(None, seen_fence);
                            owner.invalidate()?;
                            shared.pcm.invalidate();
                        }
                    }
                    Ok(_) => {
                        shared.publication.update(None, seen_fence);
                        owner.invalidate()?;
                        shared.pcm.invalidate();
                    }
                    Err(TryRecvError::Empty) => {
                        drained = true;
                        break;
                    }
                    Err(TryRecvError::Disconnected) => {
                        return Err(io::Error::other("privacy pump ended"));
                    }
                }
            }
            if !drained || seen_fence != shared.publication.generation() {
                shared.publication.update(None, seen_fence);
                owner.invalidate()?;
                shared.pcm.invalidate();
            }
            // The gate's words were read up to here; an opening below may take long.
            let heard = pai_ipc::monotonic_us();
            let permit = owner.maintain(pai_ipc::monotonic_us())?;
            if let Some(line) = unpermitted.note(permit.is_some(), pai_ipc::monotonic_us()) {
                log(line);
            }
            shared.publication.update(permit, seen_fence);
            shared
                .pcm
                .discard_invalid(&shared.publication, pai_ipc::monotonic_us());
            if pai_ipc::monotonic_us() >= retry_at {
                match owner.tick_export_while(
                    pai_ipc::monotonic_us,
                    || Device::open(&arguments.device, arguments.bus.as_deref()),
                    shared.own(pai_ipc::monotonic_us()),
                    || seen_fence == shared.publication.generation(),
                    |samples, permit, sequence, captured_at_us| {
                        let stamp = pai_ears::pcm::CaptureStamp {
                            permit,
                            fence: seen_fence,
                            sequence,
                            captured_at_us,
                        };
                        shared.pcm.offer(
                            samples,
                            &shared.publication,
                            stamp,
                            pai_ipc::monotonic_us(),
                        );
                        if let Some(classes) = &classes {
                            classes.offer(
                                samples,
                                &shared.publication,
                                stamp,
                                shared.own(pai_ipc::monotonic_us()),
                                pai_ipc::monotonic_us(),
                            );
                        }
                    },
                ) {
                    Ok(Some(emission)) => {
                        brought = true;
                        let permit = owner.maintain(pai_ipc::monotonic_us())?;
                        shared.publication.update(permit, seen_fence);
                        if shared.publication.allows(
                            emission.permit,
                            seen_fence,
                            pai_ipc::monotonic_us(),
                        ) {
                            let _ = output.try_send(Output::Sound {
                                emission,
                                fence: seen_fence,
                                at_us: pai_ipc::monotonic_us(),
                            });
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        // A microphone that was bringing sound is taken up again at once, as pai-sound's is: an overrun
                        // must not cost 2 s. One that does not open, or fails before it has brought a block, is tried
                        // every 2 s, and said once.
                        let at_once = std::mem::take(&mut brought);
                        if at_once {
                            log(&format!(
                                "the microphone failed: {error}; opened again at once"
                            ));
                        } else if !does_not_open {
                            log(&format!(
                                "the microphone failed: {error}; tried again in 2 s"
                            ));
                        }
                        does_not_open |= !at_once;
                        failures = failures.saturating_add(1);
                        retry_at = if at_once {
                            0
                        } else {
                            pai_ipc::monotonic_us().saturating_add(RETRY_US)
                        };
                        shared.publication.update(None, seen_fence);
                        owner.invalidate()?;
                        shared.pcm.invalidate();
                    }
                }
            }
            if owner.is_open() {
                does_not_open = false;
            }
            if pai_ipc::monotonic_us().saturating_sub(reported) >= 950_000 {
                reported = pai_ipc::monotonic_us();
                let _ = output.try_send(Output::Health {
                    open: owner.is_open(),
                    failures,
                    words: pai_ears::privacy::health_words(
                        owner.is_open(),
                        does_not_open,
                        owner.word(),
                        heard,
                    ),
                    observed_us: reported,
                });
            }
            thread::park_timeout(TICK);
        }
    })();
    shared.revoke();
    let close = owner.invalidate();
    shared.stop.store(true, Ordering::Release);
    worker.thread().unpark();
    // Bus filesystem work may be blocked. The handle is already gone; process
    // exit, rather than an unbounded join, ends that one remaining thread.
    if worker.is_finished() {
        let _ = worker.join();
    }
    close.and(result)
}

/// A stand-in for a card's microphone, for the tests: it holds 200 ms, as the ALSA ring asked for above, and says EPIPE,
/// as ALSA does, to a reader that comes back later than that.
#[cfg(test)]
mod stand_in {
    use std::{
        io,
        sync::atomic::{AtomicU64, Ordering},
        time::{Duration, Instant},
    };

    pub const PREFIX: &str = "stand-in:";
    /// A microphone that reads.
    pub const READS: &str = "stand-in:reads";
    /// One that is never opened.
    pub const REFUSED: &str = "stand-in:refused";
    /// The next read is held up this long, once.
    pub static HOLD_MS: AtomicU64 = AtomicU64::new(0);
    pub static REFUSALS: AtomicU64 = AtomicU64::new(0);
    const HOLDS: u64 = 3_200;

    pub struct Ring {
        opened: Instant,
        taken: u64,
    }

    impl Ring {
        pub fn open(name: &str) -> io::Result<Self> {
            if name == REFUSED {
                REFUSALS.fetch_add(1, Ordering::SeqCst);
                return Err(io::Error::other("refused"));
            }
            Ok(Self {
                opened: Instant::now(),
                taken: 0,
            })
        }

        pub fn read(&mut self, samples: &mut [i16]) -> io::Result<usize> {
            let held = HOLD_MS.swap(0, Ordering::SeqCst);
            if held > 0 {
                std::thread::sleep(Duration::from_millis(held));
            }
            let brought = self.opened.elapsed().as_micros() as u64 * 16 / 1_000;
            let waiting = brought.saturating_sub(self.taken);
            if waiting > HOLDS {
                return Err(io::Error::from_raw_os_error(32));
            }
            let count = samples.len().min(waiting as usize);
            for (at, sample) in samples[..count].iter_mut().enumerate() {
                *sample = if at % 2 == 0 { 100 } else { -100 };
            }
            self.taken += count as u64;
            Ok(count)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The whole program on a bus of its own with a stand-in for its microphone, under a gate that keeps the senses open
    /// for `for_ms`. What it says on `ears/level`, by when; `at_ms` does something on the way.
    fn levels_of(device: &str, for_ms: u64, at_ms: u64, at: impl FnOnce()) -> Vec<u64> {
        let root = std::env::temp_dir().join(format!(
            "ears-stand-in-{}-{}",
            std::process::id(),
            device.replace(':', "-")
        ));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let mut gate = bus
            .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate")
            .unwrap();
        let mut levels = bus.subscribe(RoomSound::TOPIC, "test").unwrap();
        let arguments = Arguments {
            device: device.to_owned(),
            rise_db: Settings::default().rise_db,
            bus: Some(root.clone()),
        };
        // It never ends by itself: it goes with the test's process.
        thread::spawn(move || run(&arguments));
        let began = std::time::Instant::now();
        let (mut said, mut told, mut at) = (Vec::new(), None, Some(at));
        while began.elapsed() < Duration::from_millis(for_ms) {
            if told.is_none_or(|told: std::time::Instant| told.elapsed().as_millis() >= 200) {
                told = Some(std::time::Instant::now());
                let word = GateSenses {
                    open: true,
                    why: None,
                    name: false,
                };
                gate.publish_json(pai_bus::monotonic_us(), &word).unwrap();
            }
            if began.elapsed() >= Duration::from_millis(at_ms)
                && let Some(at) = at.take()
            {
                at();
            }
            while let Some(message) = levels.recv(Duration::ZERO).unwrap() {
                said.push(message.header.at_us);
            }
            thread::sleep(Duration::from_millis(5));
        }
        let _ = std::fs::remove_dir_all(root);
        said
    }

    /// 29 Dec on a lamp: no `ears/level` for 2.4 s. A reader held up past the card's 200 ms loses the microphone, and
    /// takes the sound up again at once.
    #[test]
    fn an_overrun_is_taken_up_again_at_once() {
        let said = levels_of(stand_in::READS, 4_500, 1_000, || {
            stand_in::HOLD_MS.store(300, Ordering::SeqCst);
        });
        let longest = said.windows(2).map(|two| two[1] - two[0]).max().unwrap();
        eprintln!(
            "ears/level: longest hole {} ms of {} said",
            longest / 1_000,
            said.len()
        );
        assert!(said.len() > 15, "{}", said.len());
        // The wait this replaces is 2 s by itself; a busy machine alone can make a hole of well over one.
        assert!(longest < 2_000_000, "a hole of {} ms", longest / 1_000);
    }

    /// One that can't be opened is still tried every 2 s, not at once again and again.
    #[test]
    fn a_microphone_that_does_not_open_is_tried_every_two_seconds() {
        assert!(levels_of(stand_in::REFUSED, 3_000, 0, || {}).is_empty());
        let tried = stand_in::REFUSALS.load(Ordering::SeqCst);
        assert!((1..=2).contains(&tried), "{tried}");
    }

    /// No classifier on any route but `on` and `no-slide`: no thread, no
    /// handoff, no publisher, and the yes is never asked for.
    #[test]
    fn classes_start_nothing_off_their_routes() {
        let shared = Arc::new(Shared::new(false));
        for route in [None, Some("off"), Some("ON")] {
            let (handoff, receiver) = start_classes(
                route,
                || panic!("asked for a yes"),
                OneModel::new(None),
                &shared,
            )
            .unwrap();
            assert!(handoff.is_none() && receiver.is_none(), "{route:?}");
        }
        assert_eq!(
            Arc::strong_count(&shared),
            1,
            "no thread holds the shared state"
        );
    }

    /// On a lamp with no slide the classifier takes capture's blocks only
    /// while the yes to room sounds holds on `consent/state`: none with no
    /// message, one said long ago, or a no; a yes starts it within 2 s and
    /// a no stops it within 1 s, saying `privacy`, with no restart; and a
    /// voice that stops saying it stops it within 3 s.
    #[test]
    fn with_no_slide_classes_follow_the_yes_on_the_topic() {
        use pai_msgs::{Consent, ConsentFollow, ConsentState};
        use std::time::Instant;
        let root = std::env::temp_dir().join(format!("ears-consent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap().boot_id(Some("consent-test"));
        let follow = ConsentFollow::hear(
            bus.subscribe_typed(
                ConsentState::TOPIC,
                pai_ears::classes::CONSENT_SUBSCRIBER,
                ConsentState::TYPE,
            )
            .unwrap(),
        )
        .unwrap();
        let shared = Arc::new(Shared::new(false));
        let (handoff, receiver) = start_classes(
            Some("no-slide"),
            || RoomSoundsYes::Topic(follow),
            OneModel::new(None),
            &shared,
        )
        .unwrap();
        let (handoff, receiver) = (handoff.unwrap(), receiver.unwrap());
        thread::sleep(Duration::from_millis(300));
        assert!(!handoff.admitting(), "no message");
        let mut out = bus
            .publisher_declared(ConsentState::TOPIC, &ConsentState::declaration(), "voice")
            .unwrap();
        out.stamp_monotonic_clock();
        let yes = ConsentState {
            room_sounds: Consent {
                allowed: true,
                by: Some(pai_msgs::consent::BY_APP.into()),
                at_unix_s: Some(1),
                ..Consent::default()
            },
            ..ConsentState::default()
        };
        out.publish_json(pai_bus::monotonic_us().saturating_sub(5_000_000), &yes)
            .unwrap();
        thread::sleep(Duration::from_millis(300));
        assert!(!handoff.admitting(), "a stale message");
        let mut until = |admitting: bool, state: &ConsentState, within: Duration| {
            let began = Instant::now();
            while handoff.admitting() != admitting {
                out.publish_json(pai_bus::monotonic_us(), state).unwrap();
                assert!(began.elapsed() < within, "{admitting} not followed");
                thread::sleep(Duration::from_millis(20));
            }
            began.elapsed()
        };
        let started = until(true, &yes, Duration::from_secs(2));
        // A kept no to room sounds, with a yes to everything else.
        let no = ConsentState {
            room_sounds: Consent {
                no: true,
                ..Consent::default()
            },
            face_expressions: yes.room_sounds.clone(),
            seen_activity: yes.room_sounds.clone(),
        };
        let stopped = until(false, &no, Duration::from_secs(1));
        let said: Vec<_> = receiver
            .try_iter()
            .map(|classified| classified.classes)
            .collect();
        assert!(
            said.iter().any(|classes| matches!(
                classes,
                SoundClasses::Unavailable {
                    reason: pai_msgs::SoundUnavailable::Privacy
                }
            )),
            "{said:?}"
        );
        // A yes again, then the voice says nothing more.
        until(true, &yes, Duration::from_secs(2));
        let quiet = Instant::now();
        while handoff.admitting() {
            assert!(
                quiet.elapsed() < Duration::from_millis(3_300),
                "not run out"
            );
            thread::sleep(Duration::from_millis(10));
        }
        eprintln!(
            "ears/classes: a yes followed in {started:?}, a no in {stopped:?}, a stopped voice in {:?}",
            quiet.elapsed()
        );
        shared.stop.store(true, Ordering::Release);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn the_yes_is_the_topics_unless_the_bus_microphone_names_a_developer_file() {
        let given = || Some(std::ffi::OsString::from("/d/consent/room-sounds.json"));
        assert_eq!(
            room_sounds_file_given("bus:mic1", given()),
            Some(std::path::PathBuf::from("/d/consent/room-sounds.json"))
        );
        assert_eq!(room_sounds_file_given("plug:device_micro1", given()), None);
        assert_eq!(room_sounds_file_given("bus:mic1", None), None);
        assert_eq!(
            room_sounds_file_given("bus:mic1", Some("relative/file".into())),
            None
        );
    }

    /// Third's yes (04:37): said once, after 10 s with no permission, and
    /// never again in the process's life; a permission in between starts the
    /// 10 s again.
    #[test]
    fn no_permission_is_said_once_after_ten_seconds() {
        let mut unpermitted = Unpermitted::default();
        let s = |seconds: u64| seconds * 1_000_000;
        assert_eq!(unpermitted.note(false, s(0)), None);
        assert_eq!(unpermitted.note(true, s(9)), None);
        assert_eq!(unpermitted.note(false, s(10)), None, "permitted at 9 s");
        assert_eq!(unpermitted.note(false, s(19)), None);
        assert!(
            unpermitted
                .note(false, s(20))
                .is_some_and(|line| line.contains("the gate has not said"))
        );
        assert_eq!(unpermitted.note(false, s(60)), None, "once only");
        assert_eq!(unpermitted.note(true, s(61)), None);
        assert_eq!(
            unpermitted.note(false, s(200)),
            None,
            "once in the process's life"
        );
    }
}
