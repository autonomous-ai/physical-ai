//! The owner's yes to being seen, followed by `pai-eyes` on a thread of its
//! own ([`start`]; #6543, docs/seen.md): taken from `consent/state`, never
//! written; turned off by a forget; and said back once when it turns on and
//! once when it turns off. Whether it stands is said to the rest of
//! `pai-eyes` at every step ([`Standing`]): visits are counted only while it
//! does.
//!
//! It asks for no picture and sends nothing: what the person at the desk is
//! doing is read by the eyes on the lamp (`humans/doing_now`).
use crate::{
    BUS_NAME, HEALTH_NAME, opt_in,
    said_back::{self, BusSay, SaidBack},
    standing::Standing,
};
use pai_bus::{Bus, Subscriber, monotonic_us};
use pai_msgs::{Diagnostic, Level, MemoryForgot};
use std::{
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// One step of the loop.
const TICK: Duration = Duration::from_millis(100);
/// Messages read from one topic in one step at most.
const DRAIN: usize = 64;
/// How often `diagnostics` is said.
const HEALTH_EVERY: Duration = Duration::from_secs(1);

/// How long after it ends or panics the loop is begun again: what its unit
/// waited (`RestartSec=5s`).
const AGAIN: Duration = Duration::from_secs(5);

/// What the loop is given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// Its own folder: what was said back ([`opt_in::STATE_FOLDER`]).
    pub state_folder: PathBuf,
}

/// Runs the loop on a thread of its own for as long as the process runs, and
/// gives whether the opt-in stands. Nothing it does ends the caller: a loop
/// that ends or panics is begun again after [`AGAIN`], and until then the
/// opt-in counts as no.
pub fn start(bus: Bus, config: Config) -> io::Result<Standing> {
    let standing = Standing::default();
    let told = standing.clone();
    std::thread::Builder::new()
        .name("seen".into())
        .spawn(move || {
            let never = AtomicBool::new(false);
            keep_going(&told, AGAIN, || serve(&bus, &config, &told, &never));
        })?;
    Ok(standing)
}

/// Runs `serve` until it ends as told to, and again `again` after it fails
/// or panics. However it ends, the opt-in is no from that moment.
fn keep_going(standing: &Standing, again: Duration, mut serve: impl FnMut() -> io::Result<()>) {
    loop {
        let ended = catch_unwind(AssertUnwindSafe(&mut serve));
        standing.say(false);
        let why = match ended {
            Ok(Ok(())) => return,
            Ok(Err(error)) => error.to_string(),
            Err(_) => "it panicked".to_owned(),
        };
        eprintln!("pai-seen: stopped ({why}): no visit is counted; again in {again:?}");
        std::thread::sleep(again);
    }
}

fn unix_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Whether any `memory/forgot` came, reading at most [`DRAIN`].
fn forgot(subscriber: &mut Subscriber) -> bool {
    let mut any = false;
    for _ in 0..DRAIN {
        match subscriber.recv(Duration::ZERO) {
            Ok(Some(message)) => {
                any |= message
                    .parse::<MemoryForgot>()
                    .is_ok_and(|forgot| forgot.check().is_ok());
            }
            Ok(None) | Err(_) => break,
        }
    }
    let _ = subscriber.notices();
    any
}

/// "on" or "off", for the journal.
fn said_word(said: opt_in::Said) -> &'static str {
    match said {
        opt_in::Said::On { .. } => "on",
        opt_in::Said::Off => "off",
    }
}

/// Whether the opt-in stands, for the journal and `diagnostics`.
fn stands_word(stands: bool) -> &'static str {
    if stands { "stands" } else { "does not stand" }
}

fn serve(bus: &Bus, config: &Config, standing: &Standing, stop: &AtomicBool) -> io::Result<()> {
    serve_following(bus, config, standing, stop, |bus| {
        opt_in::Topic::start(bus).unwrap_or_else(|error| {
            eprintln!(
                "pai-seen: {} can't be heard ({error}): the opt-in is off",
                pai_msgs::ConsentState::TOPIC
            );
            opt_in::Topic::default()
        })
    })
}

/// [`serve`] with the opt-in taken as `follow` takes it on the bus: the
/// product's from the voice's service alone, a test's from its own
/// publisher.
fn serve_following(
    bus: &Bus,
    config: &Config,
    standing: &Standing,
    stop: &AtomicBool,
    follow: impl FnOnce(&Bus) -> opt_in::Topic,
) -> io::Result<()> {
    let mut forgets = bus.subscribe_typed(MemoryForgot::TOPIC, BUS_NAME, MemoryForgot::TYPE)?;
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), BUS_NAME)?;
    // The opt-in from `consent/state`, the voice's service alone, held on a
    // thread of its own; the consent folder is never read here.
    let opt_in_now = follow(bus);
    let record = opt_in::Record::in_folder(&config.state_folder);
    // The opt-in as the last good message said it, for the line said back;
    // none until the first, so a start says nothing back before it knows.
    let mut known = opt_in::Known::default();
    let mut latch = opt_in::OptIn::default();
    let mut mouth = BusSay::new(bus.clone());
    let mut said_back = SaidBack::default();
    let mut said_at: Option<Instant> = None;
    let mut last_stood = None;
    while !stop.load(Ordering::Relaxed) {
        if forgot(&mut forgets) {
            latch.forgot(unix_s());
            eprintln!(
                "pai-seen: a forget came: the opt-in is off until its kept yes is removed or given again"
            );
        }
        // The opt-in as `consent/state` says it now, at every step: a no is
        // taken within a second. With no good message (none heard yet, the
        // last run out, or one that can't be read) it does not stand, and
        // the line said back waits on the last one known: a voice restarting
        // is no person's off.
        let opt_in::Step {
            kept,
            stands,
            said_back: owed,
        } = known.step(opt_in_now.now(), &mut latch);
        standing.say(stands);
        if last_stood != Some(stands) {
            eprintln!("pai-seen: the opt-in {}", stands_word(stands));
            last_stood = Some(stands);
        }
        let step = match owed {
            Some(on) => said_back.step(on, &kept, &record, &mut mouth, monotonic_us()),
            None => said_back::Step::Idle,
        };
        match step {
            said_back::Step::Asked(said) => {
                eprintln!("pai-seen: saying the opt-in back: {}", said_word(said))
            }
            said_back::Step::Said(said, Ok(())) => {
                eprintln!("pai-seen: the opt-in was said back: {}", said_word(said))
            }
            said_back::Step::Said(said, Err(error)) => eprintln!(
                "pai-seen: the opt-in was said back ({}), but that could not be kept: {error}",
                said_word(said)
            ),
            said_back::Step::NotSaid(said, why) => eprintln!(
                "pai-seen: the opt-in was not said back ({}: {why}); asked again later",
                said_word(said)
            ),
            said_back::Step::Withdrawn(said) => eprintln!(
                "pai-seen: the opt-in's {} line, not begun, is no longer owed: withdrawn",
                said_word(said)
            ),
            said_back::Step::Idle | said_back::Step::Waiting => {}
        }
        if said_at.is_none_or(|at| at.elapsed() >= HEALTH_EVERY) {
            let health =
                Diagnostic::new(Level::Ok, HEALTH_NAME, "").with("opt_in", stands_word(stands));
            let _ = diagnostics.publish_json(monotonic_us(), &health);
            said_at = Some(Instant::now());
        }
        std::thread::sleep(TICK);
    }
    let _ = diagnostics.publish_json(monotonic_us(), &Diagnostic::stopping(HEALTH_NAME));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The opt-in as the eyes read it while the loop runs, from
    /// `consent/state` (here a test's publisher in the voice's place): no
    /// before any yes, yes within a second of the voice saying it, no within
    /// a second of its no, no once the voice says nothing more (its last
    /// message run out), and no at once as the loop ends.
    #[test]
    fn the_opt_in_stands_as_it_is_given_and_taken_back() {
        use pai_msgs::{Consent, ConsentFollow, ConsentState};
        use std::sync::Arc;
        let root = std::env::temp_dir().join(format!("seen-serve-opt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let state = root.join("state");
        std::fs::create_dir_all(&state).unwrap();
        let bus = Bus::new(root.join("bus")).unwrap();
        let mut voice = bus
            .publisher_declared(ConsentState::TOPIC, &ConsentState::declaration(), "voice")
            .unwrap();
        voice.stamp_monotonic_clock();
        let config = Config {
            state_folder: state,
        };
        let stop = Arc::new(AtomicBool::new(false));
        let standing = Standing::default();
        let serving = {
            let (stop, bus, told) = (stop.clone(), bus.clone(), standing.clone());
            std::thread::spawn(move || {
                keep_going(&told, Duration::from_millis(10), || {
                    serve_following(&bus, &config, &told, &stop, |bus| {
                        opt_in::Topic::following(
                            ConsentFollow::hear(
                                bus.subscribe_typed(
                                    ConsentState::TOPIC,
                                    "seen_test",
                                    ConsentState::TYPE,
                                )
                                .unwrap(),
                            )
                            .unwrap(),
                        )
                    })
                });
            })
        };
        let said = |at: u64| ConsentState {
            seen_activity: Consent {
                allowed: true,
                by: Some(pai_msgs::consent::BY_VOICE.into()),
                at_unix_s: Some(at),
                ..Consent::default()
            },
            ..ConsentState::default()
        };
        // How long until it stands as `want`, within `within`, the voice
        // saying `state` (if any) every 100 ms meanwhile.
        let mut until = |want: bool, state: Option<&ConsentState>, within: Duration| {
            let started = Instant::now();
            let mut voice_said: Option<Instant> = None;
            while started.elapsed() < within {
                if let Some(state) = state
                    && voice_said.is_none_or(|at| at.elapsed() >= Duration::from_millis(100))
                {
                    voice.publish_json(pai_bus::monotonic_us(), state).unwrap();
                    voice_said = Some(Instant::now());
                }
                if standing.on() == want {
                    return Some(started.elapsed());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            None
        };
        let none = ConsentState::default();
        assert!(
            until(true, Some(&none), Duration::from_millis(1_500)).is_none(),
            "no yes without a yes"
        );
        let on = until(true, Some(&said(9)), Duration::from_secs(4)).expect("yes once said");
        assert!(on <= Duration::from_secs(1), "{on:?}");
        let off = until(false, Some(&none), Duration::from_secs(4)).expect("no once said");
        assert!(off <= Duration::from_secs(1), "{off:?}");
        until(true, Some(&said(10)), Duration::from_secs(4)).expect("yes again");
        // The voice says nothing more: no once its last message runs out.
        let quiet = until(false, None, Duration::from_secs(5)).expect("no once run out");
        assert!(quiet <= Duration::from_millis(3_500), "{quiet:?}");
        until(true, Some(&said(11)), Duration::from_secs(4)).expect("yes again");
        stop.store(true, Ordering::Relaxed);
        let stopped = Instant::now();
        serving.join().unwrap();
        assert!(!standing.on(), "no as it ends");
        assert!(stopped.elapsed() < Duration::from_secs(1));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A loop that fails or panics is begun again and never ends its
    /// caller; until it says so again the opt-in is no.
    #[test]
    fn a_loop_that_fails_or_panics_is_begun_again_with_the_opt_in_off() {
        let standing = Standing::default();
        let mut runs = 0;
        keep_going(&standing, Duration::ZERO, || {
            assert!(!standing.on(), "off as run {runs} begins");
            standing.say(true);
            runs += 1;
            match runs {
                1 => Err(io::Error::other("the bus is gone")),
                2 => panic!("a fault in the loop"),
                _ => Ok(()),
            }
        });
        assert_eq!(runs, 3);
        assert!(!standing.on());
    }
}
