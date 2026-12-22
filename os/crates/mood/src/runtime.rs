//! One state owner and one bounded transport worker. Bus/filesystem stalls
//! cannot delay the reducer; stalled publication expires at the consumer.
use crate::{
    engine::{Engine, Event},
    input::{INPUTS, InputAdapter},
    needs::{IMPULSES_TOPIC, Impulses, Needs, NeedsState, Seen},
};
use jiff::Timestamp;
use pai_bus::{Bus, Publisher, Subscriber};
use pai_local_time::LocalTime;
use pai_msgs::{ClockStamp, Diagnostic, Level, MoodState, ThoughtStep};
use serde::Serialize;
use std::{
    fs::{self, File, OpenOptions},
    io,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, SyncSender, TrySendError},
    },
    thread,
    time::{Duration, Instant},
};

pub const TICK: Duration = Duration::from_millis(5);
pub const INPUT_QUEUE: usize = 64;
pub const DRAIN_PER_TOPIC: usize = 4;
pub const MAX_BATCH: usize = 128;
pub const SHUTDOWN_WAIT: Duration = Duration::from_millis(200);
const MIN_PUBLISH_US: u64 = 20_000;
const HEARTBEAT_US: u64 = 1_000_000;
const OUTPUT_MAX_AGE_US: u64 = 250_000;
/// The world view, which the needs read. A step's `did` is read from its
/// `self.last[]` (contract 0.1), not from `robot/outcome`: the kept view
/// carries it within a tenth of a second, and each bus handle more lengthens
/// the worker's stop past its bound.
const WORLD_TOPIC: &str = "world/state";
const WORLD_TYPE: &str = "pai_msgs/WorldState";

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

#[derive(Clone, Debug)]
pub struct Config {
    pub bus_root: PathBuf,
    pub zone: Option<String>,
    pub clock_id: Option<String>,
    pub run_for: Option<Duration>,
    /// The virtual lamp's scene clock (`pai-sim scene-clock`): its file
    /// ("MONOTONIC_US WALL_MS") and its boot id, as `pai-bus --clock-file
    /// --boot-id` takes them. Both, or neither.
    pub scene_clock: Option<(PathBuf, String)>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bus_root: PathBuf::from(pai_bus::DEFAULT_ROOT),
            zone: None,
            clock_id: None,
            run_for: None,
            scene_clock: None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub now_us: u64,
    pub unix_ms: u64,
    pub local_minute: Option<u16>,
}

pub trait Clock: Send + Sync + 'static {
    fn clock_id(&self) -> &str;
    fn sample(&self) -> io::Result<Sample>;
    /// The bus at `root`, stamping and judging by this clock.
    fn bus(&self, root: &Path) -> io::Result<Bus> {
        Bus::new(root)
    }
    /// Whether Mood's messages say in their headers that they are on this
    /// clock (`clock`, the boot id), so a reader on it judges them by it and
    /// the scene's checks see one clock (`one-clock`). The host's clock does
    /// not, as before.
    fn stamps_its_clock(&self) -> bool {
        false
    }
}

/// The virtual lamp's scene clock (`sim/src/scene.rs`): a file the scene
/// player moves, "MONOTONIC_US WALL_MS", read at each use, so a desk played
/// fast moves Mood's time too: company builds over the scene's hours, not the
/// host's seconds. Its bus stamps and judges by it under the scene's boot id,
/// as `pai-bus --clock-file --boot-id` does.
pub struct SceneClock {
    id: String,
    boot: String,
    zone: LocalTime,
    reading: Arc<SceneReading>,
}

/// The scene clock's file, read at each use, with its last good reading kept:
/// a file gone or half written mid-run (the scene's folder removed) holds the
/// time where it was, never sends it back to nothing (as `pai-posture`, #11859).
struct SceneReading {
    path: PathBuf,
    last: Mutex<(u64, u64)>,
}

impl SceneReading {
    fn read(path: &Path) -> io::Result<(u64, u64)> {
        let text = fs::read_to_string(path)?;
        let mut words = text.split_whitespace();
        let mut number = || -> io::Result<u64> {
            words
                .next()
                .and_then(|word| word.parse().ok())
                .ok_or_else(|| invalid("a scene clock is two numbers, MONOTONIC_US WALL_MS"))
        };
        Ok((number()?, number()?))
    }

    /// `(monotonic_us, wall_ms)` now, or the last good reading.
    fn now(&self) -> (u64, u64) {
        let mut last = self
            .last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Ok(read) = Self::read(&self.path) {
            *last = read;
        }
        *last
    }
}

impl SceneClock {
    pub fn new(path: &Path, boot: &str, zone: &str, given_id: Option<&str>) -> io::Result<Self> {
        let id = given_id.unwrap_or(boot).to_owned();
        ClockStamp {
            clock_id: id.clone(),
            at_us: 0,
            sequence: 0,
        }
        .check()
        .map_err(io::Error::other)?;
        let first = SceneReading::read(path)?;
        Ok(Self {
            id,
            boot: boot.to_owned(),
            zone: LocalTime::zone(zone)?,
            reading: Arc::new(SceneReading {
                path: path.to_owned(),
                last: Mutex::new(first),
            }),
        })
    }
}

impl Clock for SceneClock {
    fn clock_id(&self) -> &str {
        &self.id
    }

    fn sample(&self) -> io::Result<Sample> {
        let (now_us, unix_ms) = self.reading.now();
        Ok(Sample {
            now_us,
            unix_ms,
            local_minute: Some(self.zone.minute_of_day(unix_ms)),
        })
    }

    fn bus(&self, root: &Path) -> io::Result<Bus> {
        let (wall, monotonic) = (Arc::clone(&self.reading), Arc::clone(&self.reading));
        Ok(Bus::new(root)?
            .clocks(move || wall.now().1, move || monotonic.now().0)
            .boot_id(Some(&self.boot)))
    }

    fn stamps_its_clock(&self) -> bool {
        true
    }
}

pub struct SystemClock {
    id: String,
    zone: LocalTime,
}

impl SystemClock {
    pub fn new(zone: &str, given_id: Option<&str>) -> io::Result<Self> {
        let id = match given_id {
            Some(id) => id.to_owned(),
            None if cfg!(target_os = "linux") => {
                fs::read_to_string("/proc/sys/kernel/random/boot_id")?
                    .trim()
                    .to_owned()
            }
            None => return Err(invalid("supply --clock-id on this development host")),
        };
        ClockStamp {
            clock_id: id.clone(),
            at_us: 0,
            sequence: 0,
        }
        .check()
        .map_err(io::Error::other)?;
        // An IANA name, or `system`: the lamp's own zone, followed as it
        // changes (#1670, as Schedule and Skills take it).
        let zone = LocalTime::zone(zone)?;
        Ok(Self { id, zone })
    }
}

impl Clock for SystemClock {
    fn clock_id(&self) -> &str {
        &self.id
    }

    fn sample(&self) -> io::Result<Sample> {
        let tick = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
        let seconds =
            u64::try_from(tick.tv_sec).map_err(|_| invalid("negative monotonic clock"))?;
        let nanos = u64::try_from(tick.tv_nsec).map_err(|_| invalid("negative monotonic clock"))?;
        let now_us = seconds
            .checked_mul(1_000_000)
            .and_then(|value| value.checked_add(nanos / 1_000))
            .ok_or_else(|| invalid("monotonic clock overflow"))?;
        let wall = Timestamp::now();
        let unix_ms =
            u64::try_from(wall.as_millisecond()).map_err(|_| invalid("wall clock before 1970"))?;
        Ok(Sample {
            now_us,
            unix_ms,
            local_minute: Some(self.zone.minute_of_day(unix_ms)),
        })
    }
}

#[derive(Default)]
pub struct Counters {
    received: AtomicU64,
    rejected: AtomicU64,
    queue_dropped: AtomicU64,
    read_errors: AtomicU64,
    publish_errors: AtomicU64,
    diagnostic_errors: AtomicU64,
    published: AtomicU64,
    old_outputs: AtomicU64,
}

#[derive(Default, Debug, Serialize)]
pub struct Report {
    pub enabled: bool,
    pub steps: u64,
    pub accepted: u64,
    pub engine_rejected: u64,
    pub received: u64,
    pub rejected: u64,
    pub queue_dropped: u64,
    pub read_errors: u64,
    pub publish_errors: u64,
    pub diagnostic_errors: u64,
    pub published: u64,
    pub old_outputs: u64,
}

impl Report {
    fn finish(mut self, counts: &Counters) -> Self {
        self.received = counts.received.load(Ordering::Relaxed);
        self.rejected = counts.rejected.load(Ordering::Relaxed);
        self.queue_dropped = counts.queue_dropped.load(Ordering::Relaxed);
        self.read_errors = counts.read_errors.load(Ordering::Relaxed);
        self.publish_errors = counts.publish_errors.load(Ordering::Relaxed);
        self.diagnostic_errors = counts.diagnostic_errors.load(Ordering::Relaxed);
        self.published = counts.published.load(Ordering::Relaxed);
        self.old_outputs = counts.old_outputs.load(Ordering::Relaxed);
        self
    }
}

/// Poll returns at most MAX_BATCH metadata events. It must discard raw payloads
/// before returning. Only this worker may touch the bus or any persisted output.
pub trait Transport: Send + 'static {
    fn session_id(&self) -> &str;
    fn poll(&mut self, counts: &Counters) -> io::Result<Vec<Event>>;
    fn publish(&mut self, state: &MoodState, counts: &Counters) -> io::Result<()>;
    /// What the needs read: the newest world view, and acts done. A
    /// transport without them gives none, and the needs only build.
    fn poll_world(&mut self, _counts: &Counters) -> io::Result<Vec<WorldInput>> {
        Ok(Vec::new())
    }
    /// The state with the needs, and the lamp's own impulses. A transport
    /// without them publishes the state alone.
    fn publish_needs(&mut self, out: &Output, counts: &Counters) -> io::Result<()> {
        self.publish(&out.state, counts)
    }
}

/// What the needs take from the bus.
#[derive(Clone, Debug, PartialEq)]
pub enum WorldInput {
    /// One `world/state`.
    World(Seen),
    /// An act ended with `did`: its ask's id and its cause. The bus gives
    /// these through the world view's `self.last[]`; a transport may give
    /// them sooner.
    Did(Vec<String>),
}

/// One publication: `mood/state` with the needs, and `mood/impulses`.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub state: MoodState,
    pub needs: Needs,
    pub impulses: Impulses,
    /// Whether `mood/impulses` is said with this state: with every one, so
    /// each second at least (the state's heartbeat), empty while no need
    /// stands. The choice and anyone reading the bus see the wire live, not
    /// only in the hours a need stands (the PM's 12:11, all arrows green). One
    /// write a second, beside the state's, keeps the worker's stop bound.
    pub say_impulses: bool,
}

/// `mood/state` as written: today's state, and the needs beside it as an
/// optional field that today's readers pass over (contract 0.1).
#[derive(Serialize)]
struct StateWithNeeds<'a> {
    #[serde(flatten)]
    state: &'a MoodState,
    needs: &'a Needs,
}

enum Input {
    Mood(Event),
    World(WorldInput),
}

struct BusTransport<C> {
    clock: Arc<C>,
    inputs: Vec<Subscriber>,
    adapter: InputAdapter,
    output: Publisher,
    impulses: Publisher,
    world: Subscriber,
    /// The stream's steps, from `pai-thought` alone (the kernel names the
    /// sender): only the feeling its mood answer names is taken.
    steps: Subscriber,
    diagnostic: Publisher,
    diagnostic_at: Option<u64>,
    // Fields drop in declaration order. Keep the lock until bus/socket Drops
    // finish, including when their filesystem cleanup itself cannot complete.
    _owner: File,
}

fn owner_lock(root: &Path) -> io::Result<File> {
    if !root.is_absolute() {
        return Err(invalid("bus root must be absolute"));
    }
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o770)
        .create(root)?;
    let owner = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o660)
        .open(root.join("mood.lock"))?;
    owner.try_lock().map_err(|error| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("Mood already has an owner: {error}"),
        )
    })?;
    Ok(owner)
}

impl<C: Clock> BusTransport<C> {
    fn new(root: &Path, clock: Arc<C>) -> io::Result<Self> {
        let owner = owner_lock(root)?;
        let bus = clock.bus(root)?;
        let mut output =
            bus.publisher_declared(MoodState::TOPIC, &MoodState::declaration(), "mood")?;
        // Written with each state, empty while no impulse stands. A set a
        // stopped mood left kept lapses by its own lifespan (3 s).
        let mut impulses =
            bus.publisher_declared(IMPULSES_TOPIC, &Impulses::declaration(), "mood")?;
        let world = bus.subscribe_typed(WORLD_TOPIC, "mood", WORLD_TYPE)?;
        let steps = bus.subscribe_from(
            ThoughtStep::TOPIC,
            "mood",
            ThoughtStep::TYPE,
            ThoughtStep::WRITERS,
        )?;
        let mut diagnostic =
            bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), "mood")?;
        if clock.stamps_its_clock() {
            output.stamp_monotonic_clock();
            impulses.stamp_monotonic_clock();
            diagnostic.stamp_monotonic_clock();
        }
        let inputs = INPUTS
            .iter()
            .map(|spec| bus.subscribe_typed(spec.topic, "mood", spec.type_name))
            .collect::<io::Result<Vec<_>>>()?;
        let adapter = InputAdapter::new(clock.clock_id().to_owned()).map_err(io::Error::other)?;
        Ok(Self {
            _owner: owner,
            clock,
            inputs,
            adapter,
            output,
            impulses,
            world,
            steps,
            diagnostic,
            diagnostic_at: None,
        })
    }
}

impl<C: Clock> Transport for BusTransport<C> {
    fn session_id(&self) -> &str {
        self.output.boot()
    }

    fn poll(&mut self, counts: &Counters) -> io::Result<Vec<Event>> {
        self.adapter.expire(self.clock.sample()?.now_us);
        let mut events = Vec::with_capacity(INPUTS.len() * DRAIN_PER_TOPIC);
        for (input, spec) in self.inputs.iter_mut().zip(INPUTS.iter()) {
            for _ in 0..DRAIN_PER_TOPIC {
                // recv may internally skip an invalid flood. Isolation keeps
                // the engine alive, but this is not a hard syscall deadline.
                let message = match input.recv(Duration::ZERO) {
                    Ok(Some(message)) => message,
                    Ok(None) => break,
                    Err(_) => {
                        counts.read_errors.fetch_add(1, Ordering::Relaxed);
                        break;
                    }
                };
                counts.received.fetch_add(1, Ordering::Relaxed);
                if !input
                    .declaration()
                    .is_some_and(|value| spec.accepts_declaration(value))
                {
                    counts.rejected.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
                // Sample after receiving, not before an unbounded I/O call.
                let now = self.clock.sample()?;
                match self.adapter.ingest(&message, now.now_us, now.unix_ms) {
                    Ok(batch) if events.len() + batch.len() <= MAX_BATCH => events.extend(batch),
                    Ok(batch) => {
                        counts
                            .queue_dropped
                            .fetch_add(batch.len() as u64, Ordering::Relaxed);
                    }
                    Err(_) => {
                        counts.rejected.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            // Drain notices so this process does not accumulate diagnostics.
            let _ = input.notices();
        }
        self.poll_steps(&mut events, counts);
        Ok(events)
    }

    fn publish(&mut self, state: &MoodState, counts: &Counters) -> io::Result<()> {
        state.check().map_err(io::Error::other)?;
        self.output.publish_json(state.stamp.at_us, state)?;
        self.diagnose(state, counts);
        Ok(())
    }

    fn poll_world(&mut self, counts: &Counters) -> io::Result<Vec<WorldInput>> {
        let mut inputs = Vec::new();
        // The world view is kept: only the newest counts.
        let mut newest = None;
        for _ in 0..DRAIN_PER_TOPIC {
            match self.world.recv(Duration::ZERO) {
                Ok(Some(message)) => newest = Some(message),
                Ok(None) => break,
                Err(_) => {
                    counts.read_errors.fetch_add(1, Ordering::Relaxed);
                    break;
                }
            }
        }
        let _ = self.world.notices();
        if let Some(message) = newest {
            counts.received.fetch_add(1, Ordering::Relaxed);
            match message.json() {
                Ok(world) => inputs.push(WorldInput::World(Seen::from_world(&world))),
                Err(_) => {
                    counts.rejected.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        Ok(inputs)
    }

    fn publish_needs(&mut self, out: &Output, counts: &Counters) -> io::Result<()> {
        let state = &out.state;
        state.check().map_err(io::Error::other)?;
        self.output.publish_json(
            state.stamp.at_us,
            &StateWithNeeds {
                state,
                needs: &out.needs,
            },
        )?;
        if out.say_impulses {
            out.impulses.check().map_err(io::Error::other)?;
            self.impulses
                .publish_json(state.stamp.at_us, &out.impulses)?;
        }
        self.diagnose(state, counts);
        Ok(())
    }
}

impl<C: Clock> BusTransport<C> {
    /// The feelings the stream's new steps name. A step is parsed, its mood
    /// answer read for a name, and the rest dropped here.
    fn poll_steps(&mut self, events: &mut Vec<Event>, counts: &Counters) {
        for _ in 0..DRAIN_PER_TOPIC {
            let message = match self.steps.recv(Duration::ZERO) {
                Ok(Some(message)) => message,
                Ok(None) => break,
                Err(_) => {
                    counts.read_errors.fetch_add(1, Ordering::Relaxed);
                    break;
                }
            };
            counts.received.fetch_add(1, Ordering::Relaxed);
            match message.parse::<ThoughtStep>() {
                Ok(step) if step.check().is_ok() => {
                    if events.len() < MAX_BATCH {
                        events.extend(crate::step::feeling(&step));
                    }
                }
                _ => {
                    counts.rejected.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        let _ = self.steps.notices();
    }

    fn diagnose(&mut self, state: &MoodState, counts: &Counters) {
        if self
            .diagnostic_at
            .is_none_or(|last| state.stamp.at_us.saturating_sub(last) >= HEARTBEAT_US)
        {
            let errors = counts
                .read_errors
                .load(Ordering::Relaxed)
                .saturating_add(counts.publish_errors.load(Ordering::Relaxed))
                .saturating_add(counts.diagnostic_errors.load(Ordering::Relaxed));
            let dropped = counts.queue_dropped.load(Ordering::Relaxed);
            let level = if errors > 0 || dropped > 0 {
                Level::Warn
            } else {
                Level::Ok
            };
            let diagnostic = Diagnostic::new(
                level,
                "mood",
                "transient character metadata; no input or output permission",
            )
            .with("received", counts.received.load(Ordering::Relaxed))
            .with("rejected", counts.rejected.load(Ordering::Relaxed))
            .with("queue_dropped", dropped)
            .with("io_errors", errors);
            if self
                .diagnostic
                .publish_json(state.stamp.at_us, &diagnostic)
                .is_err()
            {
                counts.diagnostic_errors.fetch_add(1, Ordering::Relaxed);
            }
            self.diagnostic_at = Some(state.stamp.at_us);
        }
    }
}

fn send_batch(
    batch: impl IntoIterator<Item = Input>,
    sender: &SyncSender<Input>,
    counts: &Counters,
) -> bool {
    for event in batch.into_iter().take(MAX_BATCH) {
        match sender.try_send(event) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                counts.queue_dropped.fetch_add(1, Ordering::Relaxed);
            }
            Err(TrySendError::Disconnected(_)) => return false,
        }
    }
    true
}

fn changed(last: &MoodState, next: &MoodState) -> bool {
    last.asleep != next.asleep
        || last.attention != next.attention
        || (last.awake - next.awake).abs() >= 0.01
        || (last.energy - next.energy).abs() >= 0.01
        || (last.warmth - next.warmth).abs() >= 0.01
        || last.felt != next.felt
}

struct StopOnDrop(Arc<AtomicBool>);
impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// Injected transport/clock runner used by deterministic and slow-I/O tests.
/// A shutdown timeout is an error: exit this process before starting another.
pub fn run<C: Clock, T: Transport>(
    config: &Config,
    clock: Arc<C>,
    mut transport: T,
    stop: Arc<AtomicBool>,
) -> io::Result<Report> {
    let _stop_on_drop = StopOnDrop(stop.clone());
    let started = Instant::now();
    let sample = clock.sample()?;
    let mut engine = Engine::new(
        clock.clock_id().to_owned(),
        sample.now_us,
        sample.local_minute,
    )
    .map_err(io::Error::other)?;
    let session = transport.session_id().to_owned();
    let mut needs = NeedsState::new(&session, sample.now_us);
    let latest = Arc::new(Mutex::new(None::<Output>));
    let counts = Arc::new(Counters::default());
    let (sender, receiver) = mpsc::sync_channel(INPUT_QUEUE);
    let worker_latest = latest.clone();
    let worker_counts = counts.clone();
    let worker_stop = stop.clone();
    let worker_clock = clock.clone();
    let worker =
        thread::Builder::new()
            .name("mood-bus".into())
            .spawn(move || -> io::Result<()> {
                while !worker_stop.load(Ordering::Acquire) {
                    let batch = transport.poll(&worker_counts)?;
                    let world = transport.poll_world(&worker_counts)?;
                    if worker_stop.load(Ordering::Acquire) {
                        break;
                    }
                    let inputs = world
                        .into_iter()
                        .map(Input::World)
                        .chain(batch.into_iter().map(Input::Mood));
                    if !send_batch(inputs, &sender, &worker_counts) {
                        break;
                    }
                    let output = worker_latest
                        .try_lock()
                        .ok()
                        .and_then(|mut slot| slot.take());
                    if let Some(out) = output {
                        let now = worker_clock.sample()?;
                        let at_us = out.state.stamp.at_us;
                        if at_us > now.now_us || now.now_us - at_us > OUTPUT_MAX_AGE_US {
                            worker_counts.old_outputs.fetch_add(1, Ordering::Relaxed);
                        } else if transport.publish_needs(&out, &worker_counts).is_ok() {
                            worker_counts.published.fetch_add(1, Ordering::Relaxed);
                        } else {
                            worker_counts.publish_errors.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    thread::sleep(TICK);
                }
                Ok(())
            })?;
    let mut report = Report {
        enabled: true,
        ..Report::default()
    };
    let mut last: Option<MoodState> = None;
    let mut last_impulses = Impulses { impulses: vec![] };
    let mut sequence = 0u64;
    let mut failure = None;
    let loop_result = (|| -> io::Result<()> {
        while !stop.load(Ordering::Acquire)
            && config.run_for.is_none_or(|limit| started.elapsed() < limit)
        {
            if worker.is_finished() {
                failure = Some(io::Error::other("Mood transport worker stopped"));
                break;
            }
            for input in receiver.try_iter().take(INPUT_QUEUE) {
                let now = clock.sample()?;
                engine
                    .advance(now.now_us, now.local_minute)
                    .map_err(io::Error::other)?;
                needs.advance(now.now_us, engine.asleep());
                match input {
                    Input::Mood(event) => match engine.apply(now.now_us, event) {
                        Ok(_) => report.accepted = report.accepted.saturating_add(1),
                        Err(_) => report.engine_rejected = report.engine_rejected.saturating_add(1),
                    },
                    Input::World(WorldInput::World(seen)) => needs.world(seen),
                    Input::World(WorldInput::Did(ids)) => ids.iter().for_each(|id| needs.did(id)),
                }
            }
            let now = clock.sample()?;
            engine
                .advance(now.now_us, now.local_minute)
                .map_err(io::Error::other)?;
            needs.advance(now.now_us, engine.asleep());
            needs.decide();
            let impulses = needs.impulses();
            report.steps = report.steps.saturating_add(1);
            let next_sequence = sequence
                .checked_add(1)
                .ok_or_else(|| io::Error::other("Mood sequence exhausted"))?;
            let state = engine
                .snapshot(now.now_us, next_sequence, &session)
                .map_err(io::Error::other)?;
            let should_publish = last.as_ref().is_none_or(|old| {
                let age = now.now_us.saturating_sub(old.stamp.at_us);
                age >= HEARTBEAT_US
                    || (age >= MIN_PUBLISH_US
                        && (changed(old, &state) || impulses != last_impulses))
            });
            if should_publish && let Ok(mut slot) = latest.try_lock() {
                sequence = next_sequence;
                *slot = Some(Output {
                    state: state.clone(),
                    needs: needs.needs(),
                    say_impulses: true,
                    impulses: impulses.clone(),
                });
                last = Some(state);
                last_impulses = impulses;
            }
            thread::sleep(TICK);
        }
        Ok(())
    })();
    stop.store(true, Ordering::Release);
    drop(receiver);
    let shutdown = Instant::now();
    while !worker.is_finished() && shutdown.elapsed() < SHUTDOWN_WAIT {
        thread::sleep(TICK);
    }
    if !worker.is_finished() {
        return Err(io::Error::other(
            "Mood bus I/O did not stop; exit this process before restarting",
        ));
    }
    worker
        .join()
        .map_err(|_| io::Error::other("Mood bus worker panicked"))??;
    loop_result?;
    if let Some(error) = failure {
        return Err(error);
    }
    Ok(report.finish(&counts))
}

/// The mood owner publishes metadata and has no actuator handles.
/// Clock/zone and bus attachment perform synchronous startup I/O; the worker
/// shutdown bound begins after attachment, not during those startup syscalls.
pub fn serve(config: Config, stop: Arc<AtomicBool>) -> io::Result<Report> {
    let zone = config
        .zone
        .as_deref()
        .ok_or_else(|| invalid("--zone is required"))?;
    if let Some((file, boot)) = &config.scene_clock {
        let clock = Arc::new(SceneClock::new(
            file,
            boot,
            zone,
            config.clock_id.as_deref(),
        )?);
        let transport = BusTransport::new(&config.bus_root, clock.clone())?;
        return run(&config, clock, transport, stop);
    }
    let clock = Arc::new(SystemClock::new(zone, config.clock_id.as_deref())?);
    let transport = BusTransport::new(&config.bus_root, clock.clone())?;
    run(&config, clock, transport, stop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::{Declaration, Kind};

    #[test]
    fn diagnostic_failure_does_not_reclassify_a_successful_mood_publication() {
        let root = tempfile::Builder::new()
            .prefix("mod")
            .tempdir_in("/tmp")
            .unwrap();
        let clock = Arc::new(SystemClock::new("UTC", Some("diagnostic-test")).unwrap());
        let mut transport = BusTransport::new(root.path(), clock.clone()).unwrap();
        let obstruction = root.path().join(Diagnostic::TOPIC).join("subs");
        if obstruction.is_dir() {
            fs::remove_dir_all(&obstruction).unwrap();
        }
        fs::write(obstruction, b"authored non-directory obstruction").unwrap();
        let now = clock.sample().unwrap();
        let engine = Engine::new(clock.clock_id().into(), now.now_us, now.local_minute).unwrap();
        let state = engine
            .snapshot(now.now_us, 1, transport.session_id())
            .unwrap();
        let counts = Counters::default();
        transport.publish(&state, &counts).unwrap();
        assert_eq!(counts.diagnostic_errors.load(Ordering::Relaxed), 1);
        let retained: MoodState = Bus::new(root.path())
            .unwrap()
            .latest(MoodState::TOPIC)
            .unwrap()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(retained, state);
    }

    #[test]
    fn a_scene_clock_gone_mid_run_keeps_its_last_good_reading() {
        let root = tempfile::Builder::new()
            .prefix("mos")
            .tempdir_in("/tmp")
            .unwrap();
        let file = root.path().join("scene-clock");
        fs::write(&file, "7000000 1766232000000\n").unwrap();
        let clock = SceneClock::new(&file, "pai-sim-scene", "UTC", None).unwrap();
        assert_eq!(clock.sample().unwrap().now_us, 7_000_000);
        fs::write(&file, "9000000 1766232002000\n").unwrap();
        assert_eq!(clock.sample().unwrap().now_us, 9_000_000);
        fs::write(&file, "half").unwrap();
        assert_eq!(clock.sample().unwrap().now_us, 9_000_000);
        fs::remove_file(&file).unwrap();
        let held = clock.sample().unwrap();
        assert_eq!((held.now_us, held.unix_ms), (9_000_000, 1_766_232_002_000));
        assert_eq!(clock.clock_id(), "pai-sim-scene");
    }

    /// On the scene clock Mood's messages say so in their headers, at the
    /// scene's time, so the scene's checks see one clock (`one-clock`); on
    /// the host's clock they say nothing of it, as before.
    #[test]
    fn on_the_scene_clock_the_state_is_stamped_as_its_own() {
        let root = tempfile::Builder::new()
            .prefix("mot")
            .tempdir_in("/tmp")
            .unwrap();
        let file = root.path().join("scene-clock");
        fs::write(&file, "7000000 1766232000000\n").unwrap();
        let scene = Arc::new(SceneClock::new(&file, "pai-sim-scene", "UTC", None).unwrap());
        let bus_root = root.path().join("bus");
        fs::create_dir(&bus_root).unwrap();
        let mut transport = BusTransport::new(&bus_root, scene.clone()).unwrap();
        let now = scene.sample().unwrap();
        let engine = Engine::new(scene.clock_id().into(), now.now_us, now.local_minute).unwrap();
        let state = engine
            .snapshot(now.now_us, 1, transport.session_id())
            .unwrap();
        transport.publish(&state, &Counters::default()).unwrap();
        let said = scene
            .bus(&bus_root)
            .unwrap()
            .latest(MoodState::TOPIC)
            .unwrap()
            .unwrap();
        assert_eq!(said.header.clock.as_deref(), Some("pai-sim-scene"));
        assert_eq!(said.header.at_us, 7_000_000);
        assert!(
            !SystemClock::new("UTC", Some("host-test"))
                .unwrap()
                .stamps_its_clock()
        );
    }

    #[test]
    fn needs_read_the_world_and_go_out_beside_the_state() {
        let root = tempfile::Builder::new()
            .prefix("mod")
            .tempdir_in("/tmp")
            .unwrap();
        let clock = Arc::new(SystemClock::new("UTC", Some("needs-test")).unwrap());
        let mut transport = BusTransport::new(root.path(), clock.clone()).unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let now = clock.sample().unwrap();
        let mut world = bus
            .publisher_declared(
                WORLD_TOPIC,
                &Declaration::new(WORLD_TYPE, 1, Kind::Latest),
                "world",
            )
            .unwrap();
        world
            .publish_json(
                now.now_us,
                &serde_json::json!({"here": {"someone": true, "since_us": 1}, "privacy": "open",
                "people": [{"facing": true, "near": true}],
                "self": {"last": [
                    {"ask": "body-1", "cause": "company-x-1-lean", "act": "gesture",
                        "outcome": "cut"},
                    {"ask": "body-2", "cause": "company-x-1-lean", "act": "gesture",
                        "outcome": "did"}
                ]}}),
            )
            .unwrap();
        let counts = Counters::default();
        let inputs = transport.poll_world(&counts).unwrap();
        assert_eq!(inputs.len(), 1, "{inputs:?}");
        let WorldInput::World(seen) = &inputs[0] else {
            panic!("the world: {inputs:?}")
        };
        assert!(seen.looked_back && !seen.held);
        assert_eq!(
            seen.done,
            vec!["body-2".to_owned(), "company-x-1-lean".to_owned()]
        );

        let engine = Engine::new(clock.clock_id().into(), now.now_us, now.local_minute).unwrap();
        let mut needs =
            NeedsState::new(transport.session_id(), now.now_us).with_levels(0.9, 0.2, 0.1);
        needs.world(seen.clone());
        needs.advance(now.now_us + 31_000_000, false);
        needs.decide();
        let out = Output {
            state: engine
                .snapshot(now.now_us, 1, transport.session_id())
                .unwrap(),
            needs: needs.needs(),
            impulses: needs.impulses(),
            say_impulses: true,
        };
        assert_eq!(out.impulses.impulses.len(), 1);
        transport.publish_needs(&out, &counts).unwrap();
        let state = bus.latest(MoodState::TOPIC).unwrap().unwrap();
        let read: MoodState = state.parse().unwrap();
        assert_eq!(read, out.state, "today's readers read the state as before");
        assert_eq!(state.json().unwrap()["needs"]["company"], 0.9);
        let impulses: Impulses = bus
            .latest(IMPULSES_TOPIC)
            .unwrap()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(impulses, out.impulses);
    }

    /// A step from `pai-thought` whose mood answer names a feeling comes in
    /// as that name alone; the same step from any other unit is refused, and
    /// one that names none gives nothing.
    #[test]
    fn only_the_streams_own_step_gives_a_feeling_and_only_its_name() {
        use crate::engine::EventKind;
        use pai_msgs::{FeltKind, StepAnswers, StepCause};
        let root = tempfile::Builder::new()
            .prefix("mot")
            .tempdir_in("/tmp")
            .unwrap();
        let clock = Arc::new(SystemClock::new("UTC", Some("step-test")).unwrap());
        let mut transport = BusTransport::new(root.path(), clock.clone()).unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let mut thought = bus
            .publisher_declared(ThoughtStep::TOPIC, &ThoughtStep::declaration(), "thought")
            .unwrap();
        let mut taken = |unit: &'static str, mood: &str| -> Vec<EventKind> {
            transport.steps = bus
                .subscribe_from_naming(
                    ThoughtStep::TOPIC,
                    "mood",
                    ThoughtStep::TYPE,
                    ThoughtStep::WRITERS,
                    Box::new(move |_| {
                        Some(pai_bus::caller::Caller {
                            pid: std::process::id(),
                            uid: 0,
                            unit: Some(unit.into()),
                        })
                    }),
                )
                .unwrap();
            let step = ThoughtStep {
                id: "run-1".into(),
                at_us: clock.sample().unwrap().now_us,
                cause: StepCause::Clock,
                cause_id: None,
                answers: StepAnswers {
                    mood: mood.into(),
                    ..StepAnswers::default()
                },
                actions: Vec::new(),
            };
            thought.publish_json(step.at_us, &step).unwrap();
            transport
                .poll(&Counters::default())
                .unwrap()
                .into_iter()
                .map(|event| event.kind)
                .collect()
        };
        assert_eq!(
            taken("pai-thought.service", "glad"),
            [EventKind::Named(FeltKind::Glad)]
        );
        assert_eq!(taken("pai-thought.service", "calm"), []);
        assert_eq!(taken("pai-thought.service", "glad, they are back"), []);
        assert_eq!(taken("pai-skills.service", "glad"), []);
    }
}
