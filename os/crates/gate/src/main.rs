//! pai-gate: reads `controls/state` and `call/verdict` and says
//! `gate/senses` and `gate/hold`, on change and over and over, and
//! `act/request` once for each person's stop, those a model found in the words
//! among them (it serves `gate/ask_stop`; `docs/brain-v3.md`,
//! `docs/brain-v3-contract.md`). It only closes: it has no camera,
//! microphone, speaker or motor of its own. It runs until SIGTERM or
//! SIGINT, and then says that it stops on purpose.
use pai_bus::service::{Request, Server};
use pai_bus::{Bus, Message, Subscriber, Writer, monotonic_us, service};
use pai_gate::Gate;
use pai_msgs::{
    ActNow, ActRequest, CallOpen, CallVerdict, ControlsState, Diagnostic, GateAskStopReply,
    GateAskStopRequest, GateHold, GateMaySay, GateMuteBy, GateMuteReply, GateMuteRequest,
    GateSenses, GateStop, HearingHeard, HearingTurn, Level, NameHeard, StopHeard, StopSettled,
    TouchEvent, VoiceMute, VoiceState,
};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// The name pai-gate gives the bus, as publisher and as reader.
const NAME: &str = "gate";
/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "gate";
const USAGE: &str = "usage: pai-gate [--bus-root ABSOLUTE_DIR] [--state-dir ABSOLUTE_DIR] [--clock-file FILE --boot-id ID]\n\
       pai-gate --turned-off STATE_DIR   ends a sleep kept there, as the lamp is turned off\n\
  --bus-root    the bus's directory (default PAI_BUS_ROOT, or /run/pai-bus)\n\
  --state-dir   where a person's mute is kept (contract 0.19); without it the mute is\n\
                the voice's alone, and the gate reads none\n\
  --clock-file  with --boot-id: run on another clock, as the virtual lamp's scripted\n\
                desk does (pai-sim scene-clock: DIR/scene-clock and pai-sim-scene): its\n\
                stamps, its judging of others' and its own time are the file's\n\
                (\"MONOTONIC_US WALL_MS\"), read at each use, under that boot id";
/// Nothing waiting: rest this long before looking again. The slide's
/// reading comes ten times a second.
const REST: Duration = Duration::from_millis(20);
/// The most messages taken from one topic before looking at the other.
const MOST_AT_ONCE: usize = 64;
/// The hold and the mute are said again this often, and pai-gate says how it is.
const EVERY_US: u64 = 1_000_000;
/// A shut of the senses is said this many times, a pass of the loop ([`REST`])
/// apart, so one lost on a reader's full queue still closes at once.
const SHUT_TIMES: u32 = 3;

/// What was read since it started.
#[derive(Debug, Default)]
struct Counts {
    received: u64,
    unreadable: u64,
    failing: u64,
}

/// Takes what is waiting on `subscriber`, without waiting, and gives each
/// message to `feed`, which says whether it could be read.
fn take(
    subscriber: &mut Subscriber,
    counts: &mut Counts,
    mut feed: impl FnMut(&Message) -> bool,
) -> bool {
    let mut any = false;
    for _ in 0..MOST_AT_ONCE {
        match subscriber.recv(Duration::ZERO) {
            Ok(Some(message)) => {
                any = true;
                if feed(&message) {
                    counts.received += 1;
                } else {
                    counts.unreadable += 1;
                }
            }
            Ok(None) => break,
            Err(_) => {
                counts.failing += 1;
                break;
            }
        }
    }
    any
}

/// Another clock to run on: a file of `MONOTONIC_US WALL_MS`, and its boot id.
struct Clock {
    file: PathBuf,
    boot: String,
}

/// The clock file read at each use, its last good reading kept: a file gone
/// or half there mid-run (the scene's folder removed) holds the time where it
/// was, never sends it back to nothing (as `pai-posture`).
struct Reading {
    file: PathBuf,
    last: Mutex<(u64, u64)>,
}

impl Reading {
    fn read(file: &Path) -> Option<(u64, u64)> {
        let text = std::fs::read_to_string(file).ok()?;
        let mut words = text.split_whitespace();
        Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
    }

    /// `(monotonic_us, wall_ms)` now.
    fn now(&self) -> (u64, u64) {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(read) = Self::read(&self.file) {
            *last = read;
        }
        *last
    }
}

/// Off a lamp no kernel or no unit names who speaks: a Mac, the virtual lamp's container.
fn off_a_lamp() -> bool {
    let container = std::env::var("LAMPOS_CONTAINER").as_deref() == Ok("1");
    service::GUESSES_SAME_USER_CALLERS || container
}

/// Who may ask: `named`, and [`off_a_lamp`] this process's own user, as `act/ask` takes its own.
fn callers(named: &[Writer]) -> Vec<Writer> {
    let mut callers = named.to_vec();
    if off_a_lamp() {
        callers.push(Writer::same_user());
    }
    callers
}

fn run(root: PathBuf, state: Option<PathBuf>, clock: Option<Clock>) -> std::io::Result<()> {
    let mut bus = Bus::new(root)?;
    // On the host's clock, as every ask is, also where the scene has another.
    let hosts = bus.clone();
    let mut asks = service::Server::bind_private(
        &bus,
        GateAskStopRequest::SERVICE,
        GateAskStopRequest::STEM,
        NAME,
        &callers(GateAskStopRequest::CALLERS),
    )?;
    // This process's time: the host's monotonic clock, or the file's.
    let clock_now: Box<dyn Fn() -> u64> = match &clock {
        None => Box::new(monotonic_us),
        Some(clock) => {
            let Some(first) = Reading::read(&clock.file) else {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!(
                        "{} is not a clock: two numbers, MONOTONIC_US WALL_MS",
                        clock.file.display()
                    ),
                ));
            };
            let reading = Arc::new(Reading {
                file: clock.file.clone(),
                last: Mutex::new(first),
            });
            let (wall, monotonic) = (Arc::clone(&reading), Arc::clone(&reading));
            bus = bus
                .clocks(move || wall.now().1, move || monotonic.now().0)
                .boot_id(Some(&clock.boot));
            Box::new(move || reading.now().0)
        }
    };
    let stop = Arc::new(AtomicBool::new(false));
    signal_hook::flag::register(signal_hook::consts::SIGTERM, Arc::clone(&stop))?;
    signal_hook::flag::register(signal_hook::consts::SIGINT, Arc::clone(&stop))?;
    // The slide opens every sense: taken from the services that run `pai-controls` alone.
    let (topic, of) = (ControlsState::TOPIC, ControlsState::TYPE);
    let mut controls = if off_a_lamp() {
        bus.subscribe_typed(topic, NAME, of)?
    } else {
        bus.subscribe_from(topic, NAME, of, ControlsState::WRITERS)?
    };
    // A stop said acts on every motor: taken from `pai-call` alone.
    let mut verdicts = bus.subscribe_from(
        CallVerdict::TOPIC,
        NAME,
        CallVerdict::TYPE,
        CallVerdict::WRITERS,
    )?;
    // Held for at once, so from `pai-stop` alone.
    let mut heard =
        bus.subscribe_from(StopHeard::TOPIC, NAME, StopHeard::TYPE, StopHeard::WRITERS)?;
    // What it was lets the lamp go on, so from `pai-mind` alone.
    let mut settled = bus.subscribe_from(
        StopSettled::TOPIC,
        NAME,
        StopSettled::TYPE,
        StopSettled::WRITERS,
    )?;
    // Both open the ears of a lamp put to sleep, so each from its writer alone: that a line may begin after a touch, and
    // that one has begun.
    let mut ears = bus.subscribe_from(CallOpen::TOPIC, NAME, CallOpen::TYPE, CallOpen::WRITERS)?;
    let mut turns = bus.subscribe_typed(HearingTurn::TOPIC, NAME, HearingTurn::TYPE)?;
    // How far the ear has listened: past a sound like its name nobody spoke, or nobody listens at all.
    let mut listened = bus.subscribe_typed(HearingHeard::TOPIC, NAME, HearingHeard::TYPE)?;
    // Off Linux no kernel names a sender, so it is read by its type alone there.
    let (topic, of) = (ActNow::TOPIC, ActNow::TYPE);
    let mut acts = if off_a_lamp() {
        bus.subscribe_typed(topic, NAME, of)?
    } else {
        bus.subscribe_from(topic, NAME, of, ActNow::WRITERS)?
    };
    // A hand on its head while it speaks, or does what somebody asked of it, means stop.
    let mut touches = bus.subscribe_typed(TouchEvent::TOPIC, NAME, TouchEvent::TYPE)?;
    // It opens the senses of a sleeping lamp, so from `pai-name` alone.
    let (topic, of) = (NameHeard::TOPIC, NameHeard::TYPE);
    let mut names = if off_a_lamp() {
        bus.subscribe_typed(topic, NAME, of)?
    } else {
        bus.subscribe_from(topic, NAME, of, NameHeard::WRITERS)?
    };
    let mut voices = bus.subscribe_typed(VoiceState::TOPIC, NAME, VoiceState::TYPE)?;
    let mut senses_out =
        bus.publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), NAME)?;
    let mut may_out =
        bus.publisher_declared(GateMaySay::TOPIC, &GateMaySay::declaration(), NAME)?;
    let mut hold_out = bus.publisher_declared(GateHold::TOPIC, &GateHold::declaration(), NAME)?;
    let mut muted_out =
        bus.publisher_declared(VoiceMute::GATE_TOPIC, &VoiceMute::declaration(), NAME)?;
    let mut stop_out =
        bus.publisher_declared(ActRequest::TOPIC, &ActRequest::declaration(), NAME)?;
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), NAME)?;
    // The camera's and the microphones' permission says which clock it was
    // given on, so a yes that waited in a queue has aged all that while.
    senses_out.stamp_monotonic_clock();
    if clock.is_some() {
        // Its stamps are that clock's, so a reader on it judges them by it,
        // and the scene's checks see one clock (`one-clock`).
        hold_out.stamp_monotonic_clock();
        may_out.stamp_monotonic_clock();
        muted_out.stamp_monotonic_clock();
        stop_out.stamp_monotonic_clock();
        diagnostics.stamp_monotonic_clock();
    }
    let mut gate = Gate::new();
    // Begun again while it held for a word, it holds on.
    if let Ok(Some(message)) = bus.latest(GateHold::TOPIC)
        && !message.expired
        && let Ok(hold) = message.parse::<GateHold>()
        && hold.check().is_ok()
    {
        gate.held_before(&hold);
    }
    // Begun again on a lamp asleep, it knows since when: what sounds since then was let through.
    if let Ok(Some(message)) = bus.latest(GateMaySay::TOPIC)
        && let Ok(may) = message.parse::<GateMaySay>()
        && may.check().is_ok()
    {
        gate.let_say_before(&may);
    }
    // A person's mute, read before the gate first says anything (contract
    // 0.19). With no state folder, none is kept and none is taken.
    // The mute as it stands, for `gate/muted`: what the senses are shut for, beside the slide.
    let mut standing = pai_gate::mute::Standing::from(pai_gate::mute::Record::open());
    let mut muting = standing.now().clone();
    // `gate/mute`, the person's mute asked of the gate (contract 0.19): served
    // only where a mute is kept.
    let mut mutes: Option<Server> = None;
    match &state {
        Some(dir) => {
            // The voice's record as systemd hands it over (`LoadCredential`), else
            // where it lies (a developer's machine): carried into the gate's
            // folder once, as the gate's own user, then read with it until then.
            let voice = std::env::var_os("CREDENTIALS_DIRECTORY")
                .map(|dir| PathBuf::from(dir).join(pai_gate::mute::VOICE_CREDENTIAL))
                .unwrap_or_else(|| PathBuf::from(pai_gate::mute::VOICE_RECORD));
            match pai_gate::mute::carry_over(dir, &voice) {
                Ok(true) => eprintln!("pai-gate: the voice's mute record carried over"),
                Ok(false) => {}
                // Read from the voice's record itself, then: never open.
                Err(error) => eprintln!("pai-gate: the carry-over failed: {error}"),
            }
            let boot = (clock.as_ref().map(|clock| clock.boot.as_str())).or(hosts.this_boot());
            if let Some(boot) = boot {
                // Ended on the disk before the new mark takes the old one's place: cut off in between, it ends at the next start.
                if pai_gate::mute::power_went(dir, boot) {
                    let ended = pai_gate::mute::ends_with_the_power(dir, wall_ms());
                    eprintln!("pai-gate: the power went, and a sleep with it: {ended:?}");
                }
                if let Err(error) = pai_gate::mute::runs(dir, boot) {
                    eprintln!("pai-gate: no mark that it runs: {error}");
                }
            }
            let mute = pai_gate::mute::load(dir, &voice);
            eprintln!("pai-gate: a person's mute, as kept: {mute:?}");
            gate.muted(mute);
            let kept = pai_gate::mute::read(dir);
            standing = pai_gate::mute::Standing::from(pai_gate::mute::standing(mute, kept));
            muting = standing.now().clone();
            mutes = Some(Server::bind_private(
                &hosts,
                GateMuteRequest::SERVICE,
                GateMuteRequest::STEM,
                NAME,
                &callers(GateMuteRequest::CALLERS),
            )?);
        }
        None => {
            eprintln!("pai-gate: no --state-dir: no mute is kept here");
            gate.muted(pai_gate::Mute::Open);
        }
    }
    // Begun again with the slide closed: asleep still, by its own last word, until the controls are heard.
    let last = bus.latest(VoiceMute::GATE_TOPIC).ok().flatten();
    if !standing.now().muted
        && last.is_some_and(|last| last.parse::<VoiceMute>().is_ok_and(|said| said.asleep()))
    {
        gate.slide_was_closed();
    }
    let mut counts = Counts::default();
    let mut said: Option<(GateSenses, GateHold, Option<VoiceMute>, u64)> = None;
    let mut may_said: Option<(GateMaySay, u64)> = None;
    // When the senses were last said, and how often as they are, shut.
    let mut senses_at: Option<u64> = None;
    let mut shut_said = 0;
    let mut trouble_said = 0;
    eprintln!(
        "pai-gate: started, gate/senses, gate/hold and gate/muted said on change and over and over, a person's stop on act/request"
    );
    // A stop is said the moment it is read, before anything else this pass.
    let mut say_stop = |stop: Option<GateStop>, now: u64| {
        if let Some(stop) = stop.filter(|stop| stop.check().is_ok()) {
            eprintln!("pai-gate: a person's stop ({:?}, {})", stop.by, stop.id);
            let _ = stop_out.publish_json(now, &stop.asks());
        }
    };
    while !stop.load(Ordering::Relaxed) {
        // Each input is timed by when it is read, on this process's clock
        // (the host's, or the scene's): a publisher's stamp may be on
        // another clock, and a state arrives within milliseconds of being
        // said.
        let mut any = take(&mut controls, &mut counts, |message| {
            match message.parse::<ControlsState>() {
                Ok(state) if state.check().is_ok() => {
                    let now = clock_now();
                    say_stop(gate.controls(&state, now), now);
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut heard, &mut counts, |message| {
            match message.parse::<StopHeard>() {
                Ok(word) if word.check().is_ok() => {
                    gate.heard(&word);
                    true
                }
                _ => false,
            }
        });
        // A line before the ear closes behind it.
        any |= take(&mut turns, &mut counts, |message| {
            match message.parse::<HearingTurn>() {
                Ok(turn) if turn.check().is_ok() => {
                    gate.turn(&turn, clock_now());
                    true
                }
                _ => false,
            }
        });
        // After the lines: one that has begun is known before the ear is past it.
        any |= take(&mut listened, &mut counts, |message| {
            match message.parse::<HearingHeard>() {
                Ok(said) if said.check().is_ok() => {
                    if message.publisher_restarted {
                        gate.ear_began_again();
                    }
                    if !message.expired {
                        gate.listened(&said, clock_now());
                    }
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut ears, &mut counts, |message| {
            match message.parse::<CallOpen>() {
                Ok(said) if said.check().is_ok() => {
                    gate.ear(&said, clock_now());
                    true
                }
                _ => false,
            }
        });
        if turns.source_gone() {
            gate.deaf();
        }
        // Before the verdicts: a stop is said before its word is settled, so it is read in the same pass, and
        // nothing goes on between the two.
        any |= take(&mut settled, &mut counts, |message| {
            match message.parse::<StopSettled>() {
                Ok(known) => {
                    gate.settled(&known);
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut verdicts, &mut counts, |message| {
            let verdict =
                (message.parse::<CallVerdict>().ok()).filter(|verdict| verdict.check().is_ok());
            if message.gap > 0 || message.publisher_restarted {
                gate.missed_a_verdict(verdict.as_ref());
            }
            match verdict {
                Some(verdict) => {
                    let now = clock_now();
                    say_stop(gate.verdict(&verdict, now), now);
                    true
                }
                None => false,
            }
        });
        if gate.spoken_awake() {
            let lift = GateMuteRequest {
                muted: false,
                reason: None,
                muted_by: None,
                by: GateMuteBy::Head,
            };
            let next = standing.now().after(&lift, wall_ms());
            let kept = state.as_deref().map(|dir| standing.take(dir, next));
            eprintln!("pai-gate: spoken to in its sleep: awake, kept {kept:?}");
            gate.muted(standing.now().mute());
            muting = standing.now().clone();
        }
        // Nobody judges: the mind is starting again, or gone.
        if settled.source_gone() {
            let now = clock_now();
            say_stop(gate.unjudged(now), now);
        }
        while let Ok(Some(call)) = asks.recv(Duration::ZERO) {
            any = true;
            let now = clock_now();
            let ask = serde_json::from_value::<GateAskStopRequest>(call.body.clone())
                .ok()
                .filter(|ask| ask.check().is_ok() && ask.said_us <= now);
            let answer = match ask {
                Some(ask) => {
                    let stop = gate.ask_stop(&ask, now);
                    let said = stop.is_some();
                    say_stop(stop, now);
                    serde_json::to_value(GateAskStopReply { said }).map_err(|_| "failed".into())
                }
                None => Err("bad_request".into()),
            };
            if let Err(error) = asks.reply(call, answer) {
                eprintln!("pai-gate: an ask to stop not answered: {error}");
            }
        }
        any |= take(&mut voices, &mut counts, |message| {
            match message.parse::<VoiceState>() {
                Ok(state) => {
                    gate.voice(state, clock_now());
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut acts, &mut counts, |message| {
            match message.parse::<ActNow>() {
                Ok(act) if act.check().is_ok() => {
                    gate.act(&act, clock_now());
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut touches, &mut counts, |message| {
            match message.parse::<TouchEvent>() {
                Ok(touch) => {
                    let now = clock_now();
                    say_stop(gate.touched(&touch, now), now);
                    true
                }
                _ => false,
            }
        });
        // Kept below, as a hand's lift is: it opens only then. A mute asked in this same pass comes first.
        let mut woken = false;
        any |= take(&mut names, &mut counts, |message| {
            match message.parse::<NameHeard>() {
                Ok(heard) if heard.check().is_ok() => {
                    woken |= gate.woken_by(&heard, message.header.at_us, clock_now());
                    true
                }
                _ => false,
            }
        });
        // A person's mute asked: shut at once, before it is kept; a lift
        // opens only once kept (below, after the senses are said).
        let mut asked: Vec<(Request, Option<GateMuteRequest>)> = Vec::new();
        if let Some(server) = mutes.as_mut() {
            loop {
                match server.recv(Duration::ZERO) {
                    Ok(Some(request)) => {
                        any = true;
                        let ask = serde_json::from_value::<GateMuteRequest>(request.body.clone())
                            .ok()
                            .filter(|ask| ask.check().is_ok());
                        if let Some(ask) = ask.as_ref().filter(|ask| ask.muted) {
                            let next = standing.now().after(ask, wall_ms());
                            gate.muted(next.mute());
                            muting = next;
                        }
                        asked.push((request, ask));
                    }
                    Ok(None) => break,
                    Err(_) => {
                        counts.failing += 1;
                        break;
                    }
                }
            }
        }
        // Before the slide is known an unmuted lamp isn't said to be awake: it may be asleep by it.
        let closed = gate.slide_closed();
        if closed == Some(true)
            && let Some(next) = standing.now().slide_closes(wall_ms())
        {
            eprintln!("pai-gate: the slide is closed: the sleep ends as it opens");
            standing.becomes(next);
            gate.muted(standing.now().mute());
            muting = standing.now().clone();
        }
        let muted = (closed.is_some() || muting.muted).then(|| muting.says(closed == Some(true)));
        let now = clock_now();
        let senses = gate.senses(now);
        let hold = gate.hold(now);
        // Before the senses, as the mute is.
        let may = gate.may_say(now);
        let every = GateSenses::EVERY.as_micros() as u64;
        if let Some(may) = may
            && may_said
                .as_ref()
                .is_none_or(|(was, at)| *was != may || now.saturating_sub(*at) >= every)
        {
            let _ = may_out.publish_json(now, &may);
            may_said = Some((may, now));
        }
        let due = match &said {
            None => true,
            Some((was_senses, was_hold, was_muted, at)) => {
                *was_senses != senses
                    || *was_hold != hold
                    || *was_muted != muted
                    || now.saturating_sub(*at) >= EVERY_US
            }
        };
        if due {
            let changed = said.as_ref().is_none_or(|(was_senses, was_hold, ..)| {
                *was_senses != senses || *was_hold != hold
            });
            if changed {
                eprintln!(
                    "pai-gate: senses {}, hold [{}]{}",
                    match (&senses.open, &senses.why) {
                        (true, _) => "open".to_owned(),
                        (false, why) => format!("shut ({})", why.as_deref().unwrap_or("")),
                    },
                    hold.scopes.join(", "),
                    hold.why
                        .as_deref()
                        .map(|why| format!(" ({why})"))
                        .unwrap_or_default()
                );
            }
            // Before the senses: whoever sees them shut or open finds the mute said already.
            if let Some(muted) = muted.filter(|muted| muted.check().is_ok()) {
                let _ = muted_out.publish_json(now, &muted);
            }
            if hold.check().is_ok() {
                let _ = hold_out.publish_json(now, &hold);
            }
            let trouble = counts.unreadable + counts.failing;
            let diagnostic = if trouble > trouble_said {
                Diagnostic::new(Level::Warn, HEALTH_NAME, "a message could not be read")
            } else {
                Diagnostic::ok(HEALTH_NAME)
            }
            .with("received", counts.received)
            .with("unreadable", counts.unreadable)
            .with("failing", counts.failing);
            trouble_said = trouble;
            let _ = diagnostics.publish_json(now, &diagnostic);
            if changed && !senses.open {
                shut_said = 0;
            }
            said = Some((senses.clone(), hold, muted, now));
            senses_at = None;
        }
        let again = !senses.open && shut_said < SHUT_TIMES;
        if (again || senses_at.is_none_or(|at| now.saturating_sub(at) >= every))
            && senses.check().is_ok()
        {
            let _ = senses_out.publish_json(now, &senses);
            senses_at = Some(now);
            shut_said = shut_said.saturating_add(1);
        }
        // Each ask kept, synced, and only then answered `kept: true`; a lift
        // opens the senses only now. One that can't be written leaves the mute.
        if let (Some(server), Some(dir)) = (mutes.as_mut(), state.as_deref()) {
            for (request, ask) in asked {
                let answer = match ask {
                    None => Err("gate/mute takes {muted, reason, muted_by, by}".to_owned()),
                    Some(ask) => {
                        let next = standing.now().after(&ask, wall_ms());
                        let taken = standing.take(dir, next);
                        eprintln!(
                            "pai-gate: a person's mute asked: {:?}, {}",
                            standing.now().mute(),
                            match &taken {
                                Ok(true) => "kept".to_owned(),
                                Ok(false) => "not on the disk yet".to_owned(),
                                Err(error) => format!("the lift can't be kept: {error}"),
                            }
                        );
                        gate.muted(standing.now().mute());
                        muting = standing.now().clone();
                        match taken {
                            Ok(kept) => serde_json::to_value(GateMuteReply {
                                muted: muting.says(gate.slide_closed() == Some(true)).muted,
                                kept,
                            })
                            .map_err(|error| error.to_string()),
                            Err(error) => {
                                Err(format!("still muted, the lift can't be kept: {error}"))
                            }
                        }
                    }
                };
                if let Err(error) = server.reply(request, answer) {
                    eprintln!("pai-gate: a gate/mute answer could not be sent: {error}");
                }
            }
        }
        if woken
            && let Some(dir) = state.as_deref()
            && let Some(next) = standing.now().woken(wall_ms())
        {
            match standing.take(dir, next) {
                Ok(_) => eprintln!("pai-gate: asleep, it heard its name: it wakes"),
                Err(error) => eprintln!(
                    "pai-gate: it heard its name, and the sleep's end can't be kept: {error}"
                ),
            }
            gate.muted(standing.now().mute());
            muting = standing.now().clone();
        }
        if let Some(dir) = state.as_deref()
            && standing.keep_in(dir)
        {
            eprintln!("pai-gate: the mute is on the disk now");
        }
        if !any {
            thread::sleep(REST);
        }
    }
    // Nobody reads the slide or a mute from here on, so the senses shut now and
    // not once the last open runs out. A reader names a sender while it runs,
    // so the gate stays a pass after each.
    let shut = GateSenses {
        open: false,
        why: Some(GateSenses::STOPPING.to_owned()),
        name: false,
    };
    for _ in 0..SHUT_TIMES {
        let _ = senses_out.publish_json(clock_now(), &shut);
        thread::sleep(REST);
    }
    if let Some(Err(error)) = state.as_deref().map(pai_gate::mute::stops) {
        eprintln!("pai-gate: its mark stays, as if the power had gone: {error}");
    }
    // Stopped on purpose: pai-health forgets the part rather than count its
    // silence as a part that stopped working.
    let _ = diagnostics.publish_json(clock_now(), &Diagnostic::stopping(HEALTH_NAME));
    eprintln!("pai-gate: stopped on purpose");
    Ok(())
}

/// Milliseconds since 1970, for a record's `at_ms`.
fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

fn main() -> ExitCode {
    // A line of its log never holds it up (`pai_ipc::log_relay`).
    let _log = pai_ipc::log_relay::guard();
    let mut root = pai_env::var_os("PAI_BUS_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/run/pai-bus"));
    let (mut clock_file, mut boot, mut state) = (None, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match (arg.as_str(), args.next()) {
            ("--bus-root", Some(value)) => root = PathBuf::from(value),
            ("--clock-file", Some(value)) => clock_file = Some(PathBuf::from(value)),
            ("--boot-id", Some(value)) => boot = Some(value),
            ("--state-dir", Some(value)) => state = Some(PathBuf::from(value)),
            // Asked by the shutdown (`pai-setup shutdown-now`), with the gate stopped: only the plug turns it on again.
            ("--turned-off", Some(dir)) if Path::new(&dir).is_absolute() => {
                return match pai_gate::mute::ends_with_the_power(Path::new(&dir), wall_ms()) {
                    Ok(true) => {
                        println!("its sleep ends here");
                        ExitCode::SUCCESS
                    }
                    Ok(false) => {
                        println!("no sleep to end");
                        ExitCode::SUCCESS
                    }
                    Err(error) => {
                        eprintln!("pai-gate: the sleep stays: {error}");
                        ExitCode::FAILURE
                    }
                };
            }
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    if !root.is_absolute() {
        eprintln!("pai-gate: --bus-root must be absolute\n{USAGE}");
        return ExitCode::from(2);
    }
    if state
        .as_deref()
        .is_some_and(|state: &Path| !state.is_absolute())
    {
        eprintln!("pai-gate: --state-dir must be absolute\n{USAGE}");
        return ExitCode::from(2);
    }
    let clock = match (clock_file, boot) {
        (None, None) => None,
        (Some(file), Some(boot)) => Some(Clock { file, boot }),
        _ => {
            eprintln!("pai-gate: --clock-file and --boot-id go together\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(root, state, clock) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pai-gate: stopped: {error}");
            ExitCode::FAILURE
        }
    }
}
