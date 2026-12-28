//! `pai-stop`: listen to what the microphone hears, on the bus, for "stop",
//! "wait" and "hold on", and say so at once on `stop/heard`, unless the
//! lamp is saying the word itself. See `docs/stop-word.md`. It runs until
//! SIGTERM or SIGINT, and then says that it stops on purpose.
use pai_bus::{Bus, Notice, Subscriber, monotonic_us};
use pai_msgs::{
    ActNow, Acting, Audio, BodyLease, BodyNow, BodyPosture, Diagnostic, Level, MicrophoneSound,
    SkillEvent, StopHeard, StopLooked, Voice as VoiceIs, VoiceState,
};
use pai_name::{
    follows::{Follows, Source},
    hear::{Hearer, STEP},
    own::{self, take},
    quiet::{LEAD, Quiet},
    said::GAP,
};
use pai_stop::{
    Bar, LEAST, LEAST_OVER_A_MOVE, LEAST_OVER_ITS_VOICE, LISTENS_ON_US, MODEL, Nears, Once,
    STEP_MS,
    again::{self, Hint, Kept},
    own::stop_words,
    speech::Speech as Speaks,
};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// The name it publishes under, and reports as.
const NAME: &str = "stop";
/// What it listens to: the microphone with the lamp's own voice taken out,
/// and a person who speaks over it kept.
const SOUND: &str = Audio::OVER_VOICE_TOPIC;
const USAGE: &str = "usage: pai-stop --models ABSOLUTE_DIR [--bus-root ABSOLUTE_DIR]\n\
  --models      a directory holding melspectrogram.onnx and embedding_model.onnx, pai-name's\n\
  --bus-root    the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)";
/// How often it says how it is on `diagnostics`.
const REPORT: Duration = Duration::from_millis(950);
/// How far apart the scores are, in milliseconds.
const SCORE_MS: usize = STEP / 16;

fn log(line: &str) {
    eprintln!("pai-stop: {line}");
}

/// What the lamp says, read before each hearing is judged.
struct Voice {
    says: own::Voice,
    state: Subscriber,
    posture: Subscriber,
    skills: Subscriber,
    acts: Subscriber,
    acting: Acting,
    /// What the body itself is at: a move that plays, and who holds it. For
    /// [`StopHeard::over`] alone; the bar counts skills and acts.
    now: Subscriber,
    lease: Subscriber,
    body: Acting,
    /// When it last did what somebody or something set going.
    acted_us: Option<u64>,
    /// Until when the models run ([`LISTENS_ON_US`]).
    listens_until_us: u64,
    speaking: bool,
    /// When the lamp last spoke: the bar is lower over its voice ([`Bar`]).
    spoke_us: Option<u64>,
}

impl Voice {
    fn on(bus: &Bus) -> std::io::Result<Self> {
        Ok(Self {
            says: own::Voice::on(bus, NAME, stop_words)?,
            state: bus.subscribe_typed(VoiceState::TOPIC, NAME, VoiceState::TYPE)?,
            posture: bus.subscribe_typed(BodyPosture::TOPIC, NAME, BodyPosture::TYPE)?,
            skills: bus.subscribe_typed(SkillEvent::TOPIC, NAME, SkillEvent::TYPE)?,
            acts: bus.subscribe_from(ActNow::TOPIC, NAME, ActNow::TYPE, ActNow::WRITERS)?,
            acting: Acting::new(),
            now: bus.subscribe_typed(BodyNow::TOPIC, NAME, BodyNow::TYPE)?,
            lease: bus.subscribe_typed(BodyLease::TOPIC, NAME, BodyLease::TYPE)?,
            body: Acting::new(),
            acted_us: None,
            listens_until_us: 0,
            speaking: false,
            spoke_us: None,
        })
    }

    /// Whether the lamp speaks, moves, runs a skill or shows what somebody asked for, or did a moment ago.
    fn listens(&self) -> bool {
        let now_us = monotonic_us();
        // A body nobody tells of may be moving.
        now_us <= self.listens_until_us || self.acting.moves(now_us).is_none()
    }

    /// Whether the lamp speaks.
    fn speaks(&self, now_us: u64) -> bool {
        self.speaking
            || self
                .says
                .own
                .sounds_until_us()
                .is_some_and(|us| now_us <= us)
    }

    /// What the lamp was doing as it heard a word, for the log.
    fn doing(&self, now_us: u64) -> &'static str {
        match self.acting.moves(now_us) {
            _ if self.speaks(now_us) => "speaking",
            Some(true) => "moving",
            _ if self.acting.runs(now_us) => "skill",
            _ if self.acting.acts(now_us) => "act",
            None => "unknown",
            Some(false) => "just_after",
        }
    }

    fn read(&mut self) {
        let speaking = &mut self.speaking;
        take(&mut self.state, |message| {
            if let Ok(state) = message.parse::<VoiceState>() {
                *speaking = state.with_what_it_holds() == VoiceIs::Speaking;
            }
        });
        let (acting, body) = (&mut self.acting, &mut self.body);
        take(&mut self.posture, |message| {
            if let Ok(posture) = message.parse::<BodyPosture>() {
                acting.posture(&posture, monotonic_us());
                body.posture(&posture, monotonic_us());
            }
        });
        take(&mut self.now, |message| {
            if let Ok(now) = message.parse::<BodyNow>() {
                body.body(&now, monotonic_us());
            }
        });
        take(&mut self.lease, |message| {
            if let Ok(lease) = message.parse::<BodyLease>() {
                body.lease(&lease, monotonic_us());
            }
        });
        take(&mut self.skills, |message| {
            if let Ok(event) = message.parse::<SkillEvent>() {
                acting.skill(&event, monotonic_us());
            }
        });
        take(&mut self.acts, |message| {
            if let Ok(act) = message.parse::<ActNow>()
                && act.check().is_ok()
            {
                acting.act(&act, monotonic_us());
            }
        });
        self.says.read();
        let now_us = monotonic_us();
        if self.speaks(now_us) {
            self.spoke_us = Some(now_us);
        }
        if self.acting.set_going(now_us) || self.body.set_going(now_us) {
            self.acted_us = Some(now_us);
        }
        let moves = self.acting.moves(now_us) == Some(true);
        if self.speaking || moves || self.acting.runs(now_us) || self.acting.acts(now_us) {
            self.listens_until_us = self.listens_until_us.max(now_us + LISTENS_ON_US);
        }
        if let Some(sounds_us) = self.says.own.sounds_until_us() {
            self.listens_until_us = self.listens_until_us.max(sounds_us + LISTENS_ON_US);
        }
    }
}

/// Counted between two reports, and since it started.
#[derive(Default)]
struct Counts {
    steps: u64,
    busy: Duration,
    lost: u64,
    heard: u64,
    own: u64,
    /// The model's words with nobody speaking.
    bare: u64,
    /// Hints over its voice that were looked at again, and those that came while one still was.
    looked: u64,
    not_looked: u64,
}

fn report(
    resting: bool,
    coming: bool,
    source_gone: bool,
    failed: Option<&str>,
    counts: &Counts,
) -> Diagnostic {
    let (level, message) = match failed {
        Some(why) => (Level::Error, format!("its models stopped working: {why}")),
        None if source_gone => (
            Level::Warn,
            "no sound reaches it: the voice is not putting the microphone's sound on the bus"
                .to_owned(),
        ),
        None => (Level::Ok, String::new()),
    };
    let each_ms = counts.busy.as_secs_f64() * 1e3 / counts.steps.max(1) as f64;
    Diagnostic::new(level, NAME, &message)
        .with("resting", resting)
        .with("sound", if coming { "coming" } else { "none" })
        .with("heard", counts.heard)
        .with("its_own_words", counts.own)
        .with("no_speech", counts.bare)
        .with("looked_again", counts.looked)
        .with("not_looked_again", counts.not_looked)
        .with("ms_a_step", format!("{each_ms:.1}"))
        .with("sound_lost", counts.lost)
}

/// The model, and what it hears with.
fn hearer(models: &Path) -> std::io::Result<again::Model> {
    Hearer::load_stop(models, MODEL)
        .and_then(|hearer| hearer.with_step_ms(STEP_MS))
        .and_then(|hearer| hearer.with_lead(LEAD))
        .map(Quiet::new)
        .map_err(std::io::Error::other)
}

/// Looks at hints again on a thread of its own, so that listening never waits for it. One at a time: a hint that comes while one
/// is looked at isn't kept for later, when nobody would need it any more.
fn looks_again(bus: &Bus, models: &Path) -> std::io::Result<mpsc::SyncSender<Hint>> {
    let (gives, hints) = mpsc::sync_channel(0);
    let (bus, hearer) = (bus.clone(), hearer(models)?);
    std::thread::Builder::new()
        .name("looks-again".into())
        .spawn(move || {
            if let Err(error) = again::run(&bus, NAME, hearer, &hints, log) {
                log(&format!("no hint is looked at again: {error}"));
            }
        })?;
    Ok(gives)
}

fn run(models: &Path, root: PathBuf) -> std::io::Result<()> {
    let started = Instant::now();
    let mut hearer = hearer(models)?;
    let bus = Bus::new(root)?;
    let looks = looks_again(&bus, models)?;
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    let mut heard = bus.publisher_declared(StopHeard::TOPIC, &StopHeard::declaration(), NAME)?;
    let mut health = bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), NAME)?;
    let mut voice = Voice::on(&bus)?;
    let mut sound = bus.subscribe_typed(SOUND, NAME, Audio::TYPE)?;
    log(&format!(
        "started loaded_ms={} listening_to={SOUND} least={LEAST} over_its_voice={LEAST_OVER_ITS_VOICE} over_a_move={LEAST_OVER_A_MOVE} step_ms={STEP_MS}",
        started.elapsed().as_millis()
    ));
    let mut bar = Bar::default();
    let mut once = Once::default();
    let mut hints = Once::default();
    let mut kept = Kept::default();
    let mut bare = Once::default();
    let mut speaks = Speaks::new();
    let mut nears = Nears::default();
    let mut source = Source::default();
    let mut counts = Counts::default();
    let mut last_sound: Option<Instant> = None;
    let mut source_gone = false;
    let mut failed: Option<String> = None;
    let mut reported: Option<Instant> = None;
    let mut resting = true;
    while !stop.load(Ordering::Relaxed) {
        let message = sound.recv(Duration::from_millis(100))?;
        let now = Instant::now();
        for notice in sound.notices() {
            match notice {
                Notice::SourceGone => source_gone = true,
                Notice::SourceBack => source_gone = false,
                _ => {}
            }
        }
        voice.read();
        if resting == voice.listens() {
            resting = !resting;
            // What it held is of before the rest.
            hearer.forget();
            bar.forget();
            once.forget();
            hints.forget();
            kept.forget();
            bare.forget();
            speaks.forget();
            nears = Nears::default();
        }
        if reported.is_none_or(|at| now.duration_since(at) >= REPORT) {
            reported = Some(now);
            let coming = last_sound.is_some_and(|at| now.duration_since(at) < GAP);
            let _ = health.publish_json(
                monotonic_us(),
                &report(resting, coming, source_gone, failed.as_deref(), &counts),
            );
            // Alive while no word is heard, so that a quiet hour never
            // takes the topic for gone (#891).
            let _ = heard.alive();
            (counts.steps, counts.busy, counts.lost) = (0, Duration::ZERO, 0);
        }
        if let Some(message) = message
            && failed.is_none()
        {
            match MicrophoneSound::split(&message.payload) {
                Ok((MicrophoneSound { audio: header, own }, samples))
                    if header.sample_rate == 16_000
                        && header.channels == 1
                        && header.sample_format == Audio::S16LE
                        && samples.len().is_multiple_of(2) =>
                {
                    let follows = source.block(
                        &message.header.source,
                        &message.header.boot,
                        header.sequence,
                        message.header.at_us,
                    );
                    if follows != Follows::On {
                        counts.lost += u64::from(follows == Follows::Lost);
                        hearer.forget();
                        bar.forget();
                        once.forget();
                        hints.forget();
                        kept.forget();
                        bare.forget();
                        speaks.forget();
                        nears = Nears::default();
                    }
                    last_sound = Some(now);
                    if resting {
                        continue;
                    }
                    let block: Vec<i16> = samples
                        .chunks_exact(2)
                        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]))
                        .collect();
                    speaks.hear(&block, own);
                    kept.hear(&block);
                    match hearer.hear(&block) {
                        Ok(given) => {
                            counts.busy += now.elapsed();
                            counts.steps += given.scores.len() as u64;
                            let steps = given.scores.len();
                            for (at, score) in given.scores.iter().enumerate() {
                                let now_us = monotonic_us();
                                let least = bar.at(
                                    score.name,
                                    voice.spoke_us,
                                    voice.acting.performs(now_us),
                                    now_us,
                                );
                                if let Some(best) = nears.score(score.name, least) {
                                    log(&format!(
                                        "near a stop word: score={best:.3} lamp={}",
                                        voice.doing(now_us)
                                    ));
                                }
                                // A word counts from the step there is
                                // speech with it, if its score is still up.
                                let spoke = speaks.spoke();
                                if bare.score(score.name, least, now) && !spoke {
                                    counts.bare += 1;
                                    log(&format!(
                                        "a stop word with no speech: score={:.3} lamp={}",
                                        score.name,
                                        voice.doing(monotonic_us())
                                    ));
                                }
                                let with_speech = if spoke { score.name } else { 0.0 };
                                // Under its own voice a hint is enough to look again.
                                if least <= LEAST_OVER_ITS_VOICE
                                    && hints.score(with_speech, StopLooked::HINT, now)
                                    && let Some(sound) = kept.all()
                                {
                                    let until_us = message.header.at_us;
                                    let hint = Hint {
                                        word_us: until_us.max(1),
                                        until_us,
                                        sound,
                                    };
                                    match looks.try_send(hint) {
                                        Ok(()) => counts.looked += 1,
                                        Err(_) => counts.not_looked += 1,
                                    }
                                }
                                if !once.score(with_speech, least, now) {
                                    continue;
                                }
                                let score = score.name.clamp(0.0, 1.0);
                                if let Some(own) = voice.says.own.word_at(monotonic_us()) {
                                    counts.own += 1;
                                    log(&format!(
                                        "its own word: score={score:.3} heard_s={:.1} due_s={:.1} pace_learnt={} placed={}",
                                        own.heard_s, own.due_s, own.learnt, own.placed
                                    ));
                                    continue;
                                }
                                counts.heard += 1;
                                let ago_ms =
                                    u32::try_from((steps - 1 - at) * SCORE_MS).unwrap_or(u32::MAX);
                                // The block's stamp is its end, as `pai-hear` reads it.
                                let word_us = (message.header.at_us)
                                    .saturating_sub(u64::from(ago_ms) * 1_000)
                                    .max(1);
                                let _ = heard.publish_json(
                                    monotonic_us(),
                                    &StopHeard {
                                        score,
                                        ago_ms,
                                        word_us,
                                        word: None,
                                        over: pai_stop::over(
                                            voice.spoke_us,
                                            voice.acted_us,
                                            monotonic_us(),
                                        ),
                                    },
                                );
                                log(&format!(
                                    "heard a stop word: score={score:.3} lamp={}",
                                    voice.doing(monotonic_us())
                                ));
                            }
                        }
                        Err(why) => {
                            log(&format!("its models stopped working: {why}"));
                            failed = Some(why);
                        }
                    }
                }
                // Not sound of the kind this listens to: passed over.
                _ => counts.lost += 1,
            }
        }
    }
    // Stopped on purpose: pai-health forgets the part rather than count its
    // silence as a part that stopped working.
    let _ = health.publish_json(monotonic_us(), &Diagnostic::stopping(NAME));
    log("stopped on purpose");
    Ok(())
}

fn main() -> ExitCode {
    let mut root = pai_env::var_os("PAI_BUS_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/run/pai-bus"));
    let mut models = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--bus-root", Some(value)) => root = PathBuf::from(value),
            ("--models", Some(value)) => models = Some(PathBuf::from(value)),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    let Some(models) = models.filter(|models| models.is_absolute() && root.is_absolute()) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match run(&models, root) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log(&format!("stopped: {error}"));
            ExitCode::FAILURE
        }
    }
}
