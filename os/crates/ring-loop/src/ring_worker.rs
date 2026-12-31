//! Sole, bounded ring writer. Control authority is never renewed by frame data.
use crate::{
    ring_face::{Face, Lit, Mood},
    ring_light::RingLight,
    ring_sight::RingSight,
    ring_sign::{Over, Sign, Signs},
    ring_way::Way,
    ring_wire::{
        RingBlankReason, RingControl, RingEvent, RingFeedback, RingFrame, RingPhase, RingRejection,
    },
};
use pai_ipc::monotonic_us;
use pai_msgs::{SignMoves, SignWhat};
use pai_ring::{
    BlankReason, BlankReceipt, ChannelCeiling, Failure, FrameSink, GuardedRing, PIXEL_COUNT,
};
use pai_turn_owner::{BootId, BoundaryGuard, Error as AuthorityError, MonoTime, OutputKind};
use std::{io, time::Duration};

pub const CONTROL_BUDGET: usize = 16;
pub const FRAME_MAX_AGE_US: u64 = 100_000;
pub const INITIAL_AUTHORITY_US: u64 = 250_000;
// The active directed clock starts after this worker. Reserve time for privacy
// worker startup, input readiness and cooperative shutdown. Authority still
// expires independently; this ceiling does not extend any permission lease.
// 30 s past the longest directed run, which the voice holds it to (`ring_link` in `pai-voice`).
pub const MAX_RUNTIME_US: u64 = 630 * 1_000_000;
const TICK_US: u64 = 2_000;
/// A resting frame is painted this often: forty a second, enough for a slow
/// breath and little enough to leave the loop to cues and control.
const RESTING_INTERVAL_US: u64 = 25_000;

/// Nonblocking operations only; errors, including feedback backpressure, fail
/// closed. This seam permits deterministic cross-channel ordering tests.
pub trait RingLink {
    fn receive_control(&mut self) -> io::Result<Option<RingControl>>;
    fn receive_frame(&mut self) -> io::Result<Option<RingFrame>>;
    fn publish(&mut self, event: RingEvent) -> io::Result<()>;
}

fn now() -> MonoTime {
    MonoTime::from_micros(monotonic_us())
}

/// What a ring that runs all day takes from the bus: the lamp's own light
/// ([`crate::ring_light`]), and with the eye ([`crate::ring_face`], task 34),
/// where the person is ([`crate::ring_sight`]). A ring with neither has
/// [`Senses::default`].
#[derive(Default)]
pub struct Senses {
    /// Enabled cap intake, dark until a complete valid snapshot is accepted.
    pub caps: Option<crate::ring_caps::RingCaps>,
    pub light: Option<(RingLight, Lit)>,
    pub eye: bool,
    /// The strong eye ([`Face::eye_strong`]), only with `eye`.
    pub eye_strong: bool,
    pub sight: Option<RingSight>,
    /// A hand kept on the head, for its countdown ([`crate::ring_head`]).
    pub head: Option<crate::ring_head::RingHead>,
    /// The lamp's inner state, for the eye's pace at rest
    /// ([`crate::ring_mood`]).
    pub mood: Option<crate::ring_mood::RingMood>,
    pub unplug: Option<crate::ring_unplug::RingUnplug>,
    /// Tells what the ring shows over the light ([`crate::ring_sign`]).
    pub signs: Option<Signs>,
    /// Expression's night sleep, for the asleep face at rest (#3748) ([`crate::ring_night`]).
    pub night: Option<crate::ring_night::RingNight>,
    /// An update's breath and its one look after (#7516): only with
    /// `PAI_RING_UPDATE=on` ([`crate::ring_update`]).
    pub update: Option<crate::ring_update::RingUpdate>,
    /// The primary button held: from 2 s to 5 s the face's sleep cue
    /// ([`crate::ring_face::Face::button`], #9208); with `PAI_SHUTDOWN=on`,
    /// held 5 to 15 s ([`pai_msgs::shutdown_hold`]), the ring shows
    /// [`shutdown_warning`] in place of its face (#3697).
    pub button: Option<crate::ring_head::RingHead>,
    /// The light's way with the body, as the lamp wakes ([`crate::ring_way`]).
    pub way: Option<Way>,
    /// The reset button held, for the reset's red (#5929): from 2 s it
    /// blinks, from 5 s it stays ([`reset_warning`]), in place of the face.
    pub reset: Option<crate::ring_head::RingHead>,
}

/// The shutdown's warning while the primary button is held in its window
/// (#3697, `docs/shutdown.md`): the whole ring in the setup light's amber
/// ([`SetupLook::Failed`]), steady, no brighter than the setup light. Released
/// there, the lamp turns off; held past it, the warning goes and nothing is
/// asked.
pub fn shutdown_warning() -> [pai_ring::Rgb; PIXEL_COUNT] {
    use pai_ring::setup::{SetupLook, setup_pixels};
    setup_pixels(SetupLook::Failed, SetupLook::Failed, 1.0, 1.0)
}

/// The reset's red at full (#5929): the whole ring, no brighter than the
/// setup light ([`pai_ring::setup::PEAK_CHANNEL`]), and a colour the setup
/// light never shows, so it is not read as setup.
pub fn reset_warning_lit() -> [pai_ring::Rgb; PIXEL_COUNT] {
    [pai_ring::Rgb::new(pai_ring::setup::PEAK_CHANNEL, 0, 0); PIXEL_COUNT]
}

/// From the reset hold's 2 s the red blinks, this long lit then this long
/// dark, counted on Controls' own `held_us`, so it needs no clock of its own.
const RESET_BLINK_US: u64 = 500_000;
/// When the red begins: the hold is counting toward a reset.
const RESET_WARN_FROM_US: u64 = 2_000_000;

/// While the reset button is held (`held`, as Controls last said; #5929):
/// nothing under 2 s; from 2 s the red blinks, counting; from 5 s
/// ([`pai_controls::touch::RESET_HOLD_US`]) it stays lit: let go now and
/// the lamp resets. Let go before, the red goes and nothing happens.
pub fn reset_warning(held: Option<u64>) -> Option<[pai_ring::Rgb; PIXEL_COUNT]> {
    reset_cue(held, false)
}

/// The reset pinhole's short press (`docs/setup.md`, "Setting the Wi-Fi
/// again"): let go from 1 s and before 4 s, setup's hotspot opens. While it
/// is held there the whole ring shows setup's own soft white
/// ([`pai_ring::setup::SetupLook::Waiting`], the hotspot's look), no colour
/// of the reset's red, the shutdown's amber or the sleep's blue.
pub fn setup_press_cue() -> [pai_ring::Rgb; PIXEL_COUNT] {
    [pai_ring::setup::SetupLook::Waiting.colour(); PIXEL_COUNT]
}

/// [`reset_warning`], and with `setup_press` (its switch,
/// [`pai_msgs::SETUP_PRESS_SWITCH`], on) the press's window first: from 1 s
/// to 4 s [`setup_press_cue`]; the red then blinks from 4 s, not 2 s, and
/// stays lit from 5 s as before.
pub fn reset_cue(held: Option<u64>, setup_press: bool) -> Option<[pai_ring::Rgb; PIXEL_COUNT]> {
    if setup_press && held.is_some_and(pai_msgs::setup_press) {
        return Some(setup_press_cue());
    }
    let from = if setup_press {
        pai_msgs::SETUP_PRESS_UNDER_US
    } else {
        RESET_WARN_FROM_US
    };
    let held = held.filter(|&held| held >= from)?;
    let lit = held >= pai_controls::touch::RESET_HOLD_US
        || ((held - from) / RESET_BLINK_US).is_multiple_of(2);
    Some(if lit {
        reset_warning_lit()
    } else {
        [pai_ring::Rgb::new(0, 0, 0); PIXEL_COUNT]
    })
}

/// The power button's sleep hold (#9036, #9208): released from 2 s to 5 s,
/// it puts the lamp to sleep. While it is held there, the whole ring shows
/// a clear blue, steady, plainly seen in room light (Leo and V2, 1 Dec:
/// a dimmed face under the ambient ceiling of 30 was not seen): let go now
/// and the lamp sleeps. It is drawn under the ring's hard cap only (120 on
/// lamp-52e6), past the ambient ceiling (30 there). Leo saw (15, 45, 120)
/// and found it too bright, so it is half that. Blue is no colour of the reset's red or the shutdown's amber. Past
/// 5 s it goes: the hold no longer sleeps (the shutdown's amber, with its
/// switch, from 5 s).
pub const SLEEP_CUE: pai_ring::Rgb = pai_ring::Rgb::new(8, 24, 64);
const SLEEP_CUE_FROM_US: u64 = 2_000_000;
const SLEEP_CUE_TO_US: u64 = 5_000_000;

/// [`SLEEP_CUE`] over the whole ring while the primary button is held
/// `held` in the sleep hold's window, else `None`.
pub fn sleep_cue(held: u64) -> Option<[pai_ring::Rgb; PIXEL_COUNT]> {
    (SLEEP_CUE_FROM_US..SLEEP_CUE_TO_US)
        .contains(&held)
        .then_some([SLEEP_CUE; PIXEL_COUNT])
}

/// Startup Ready is emitted only after the sink accepted its initial black frame.
/// The caller owns process supervision; a kernel SPI write cannot be preempted.
pub fn run_with_sink(
    link: impl RingLink,
    controller_boot: BootId,
    sink: impl FrameSink,
) -> io::Result<()> {
    run_with_sink_resting(link, controller_boot, sink, None)
}

/// As [`run_with_sink`], and with `resting` set the ring also shows a
/// resting face under that ceiling whenever no turn owns the lamp and the
/// microphone is permitted. See [`GuardedRing::show_resting`].
pub fn run_with_sink_resting(
    mut link: impl RingLink,
    controller_boot: BootId,
    sink: impl FrameSink,
    resting: Option<u16>,
) -> io::Result<()> {
    let resting = match resting.map(ChannelCeiling::new).transpose() {
        Ok(resting) => resting,
        Err(error) => return report_start_failure(&mut link, io::Error::other(error)),
    };
    match GuardedRing::new(sink, controller_boot) {
        Ok(ring) => run_guarded(
            link,
            controller_boot,
            ring,
            false,
            resting,
            Senses::default(),
        ),
        Err(error) => report_start_failure(&mut link, io::Error::other(error)),
    }
}

#[cfg(target_os = "linux")]
pub fn run(mut link: impl RingLink, controller_boot: BootId) -> io::Result<()> {
    let senses = Senses::default();
    match pai_ring::linux::open(controller_boot) {
        Ok((ring, _configuration)) => run_guarded(link, controller_boot, ring, false, None, senses),
        Err(error) => report_start_failure(&mut link, error),
    }
}

/// The bounded directed worker uses the same caps as the continuous worker.
#[cfg(target_os = "linux")]
pub fn run_with_caps(
    mut link: impl RingLink,
    controller_boot: BootId,
    bus_root: Option<&std::path::Path>,
) -> io::Result<()> {
    let senses = Senses {
        caps: Some(open_caps(bus_root)),
        ..Senses::default()
    };
    match pai_ring::linux::open(controller_boot) {
        Ok((ring, _configuration)) => run_guarded(link, controller_boot, ring, false, None, senses),
        Err(error) => report_start_failure(&mut link, error),
    }
}

/// The limits on what the ring shows, from the bus: dark while they can't be read.
#[cfg(target_os = "linux")]
pub fn open_caps(bus_root: Option<&std::path::Path>) -> crate::ring_caps::RingCaps {
    let opened = bus_root
        .ok_or_else(|| io::Error::other("output caps require --bus-root"))
        .and_then(|root| {
            boot_clock().and_then(|clock| crate::ring_caps::RingCaps::on(root, &clock))
        });
    match opened {
        Ok(caps) => caps,
        Err(error) => {
            eprintln!(
                "pai-light ring: output caps unavailable; ordinary output stays dark: {error}"
            );
            crate::ring_caps::RingCaps::dark()
        }
    }
}

/// What the continuous ring runs with, as `pai-light` is started.
#[cfg(target_os = "linux")]
#[derive(Clone, Copy, Debug, Default)]
pub struct RingOptions<'a> {
    pub resting: Option<u16>,
    pub bus_root: Option<&'a std::path::Path>,
    pub eye: bool,
    pub eye_strong: bool,
    pub head_touch: bool,
    pub light_requests: bool,
    pub light_keep: Option<&'a std::path::Path>,
    pub output_caps: bool,
    /// Tells the signs; whoever draws other faces too keeps the same one for them ([`Signs`]).
    pub signs: Option<&'a Signs>,
    /// The light's way with the body: the one that the sleep's face draws by too.
    pub way: Option<&'a Way>,
}

/// Supervisor-only lifetime selection. This removes the finite test ceiling,
/// not the parent transport or initial-lease watchdogs; an installed
/// authority that runs out holds the ring dark until a fresh one (#1178).
/// With `bus_root`, the lamp's own light is taken from the bus there and
/// what the ring shows is said on it ([`crate::ring_light`]); a bus that
/// cannot be used is said once and the ring runs without. With `eye`, the
/// face is the eye ([`crate::ring_face`]), and looks where the eyes on the
/// same bus see a person ([`crate::ring_sight`]). With `head_touch`, a hand
/// kept on the head dims it, a countdown to sleep ([`crate::ring_head`]).
/// With a bus, the face at rest breathes the lamp's one breath where Mood
/// keeps it on that bus ([`crate::ring_mood`]). With `light_requests`, lights asked for that lapse are shown over the
/// person's (`pai_light::requests`, #940). With `light_keep`, the
/// person's light is kept there across a restart ([`crate::ring_light`]).
#[cfg(target_os = "linux")]
pub fn run_continuous(
    mut link: impl RingLink,
    controller_boot: BootId,
    options: RingOptions<'_>,
) -> io::Result<()> {
    let RingOptions {
        resting,
        bus_root,
        eye,
        eye_strong,
        head_touch,
        light_requests,
        light_keep,
        output_caps,
        signs,
        way,
    } = options;
    let caps = output_caps.then(|| open_caps(bus_root));
    let light = bus_root.and_then(|root| match RingLight::on_keeping(root, light_keep) {
        Ok((mut light, begins)) => {
            // Without them the ring still shows the person's light.
            if light_requests
                && let Err(error) = boot_clock().and_then(|clock| light.take_requests(root, &clock))
            {
                eprintln!("pai-light ring: lights asked for that lapse are not taken: {error}");
            }
            Some((light, begins))
        }
        Err(error) => {
            eprintln!("pai-light ring: the lamp's light is not on the bus: {error}");
            None
        }
    });
    let sight = bus_root
        .filter(|_| eye)
        .and_then(|root| match RingSight::on(root) {
            Ok(sight) => Some(sight),
            Err(error) => {
                eprintln!("pai-light ring: the eye cannot see where people are: {error}");
                None
            }
        });
    let head =
        bus_root.filter(|_| head_touch).and_then(|root| {
            match crate::ring_head::RingHead::on(root) {
                Ok(head) => Some(head),
                Err(error) => {
                    eprintln!("pai-light ring: the head's hand cannot be read: {error}");
                    None
                }
            }
        });
    // Keep the plain breath when the shared mood is stale.
    let mood = bus_root.and_then(|root| match crate::ring_mood::RingMood::on(root) {
        Ok(mood) => Some(mood),
        Err(error) => {
            eprintln!("pai-light ring: the lamp's inner state cannot be read: {error}");
            None
        }
    });
    let unplug = bus_root
        .filter(|_| pai_body::unplug::enabled())
        .map(crate::ring_unplug::RingUnplug::on)
        .transpose()?;
    let night = bus_root.map(crate::ring_night::RingNight::on).transpose()?;
    let update = bus_root
        .filter(|_| crate::ring_update::enabled())
        .map(crate::ring_update::RingUpdate::on)
        .transpose()?;
    // Whenever there is a bus: the button's sleep hold has no switch
    // (#9036), so its cue reads the button whatever the shutdown's (#9208);
    // the shutdown's warning stays behind its switch (#3697), in the loop.
    let button = bus_root
        .map(|root| crate::ring_head::RingHead::on_source(root, pai_msgs::TouchSource::Primary))
        .transpose()?;
    // Whenever there is a bus: the reset button is on wherever it is wired.
    let reset = bus_root
        .map(|root| crate::ring_head::RingHead::on_source(root, pai_msgs::TouchSource::Reset))
        .transpose()?;
    let senses = Senses {
        caps,
        signs: signs.cloned(),
        way: way.cloned(),
        unplug,
        night,
        update,
        button,
        reset,
        light,
        eye,
        eye_strong,
        sight,
        head,
        mood,
    };
    let resting = match resting.map(ChannelCeiling::new).transpose() {
        Ok(resting) => resting,
        Err(error) => return report_start_failure(&mut link, io::Error::other(error)),
    };
    match pai_ring::linux::open(controller_boot) {
        Ok((ring, _configuration)) => {
            run_guarded(link, controller_boot, ring, true, resting, senses)
        }
        Err(error) => report_start_failure(&mut link, error),
    }
}

/// The host's boot, the clock a light request's claim is on.
#[cfg(target_os = "linux")]
fn boot_clock() -> io::Result<String> {
    Ok(std::fs::read_to_string("/proc/sys/kernel/random/boot_id")?
        .trim()
        .to_owned())
}

fn check_runtime(started: u64, at: u64, continuous: bool) -> io::Result<()> {
    let age = at
        .checked_sub(started)
        .ok_or_else(|| io::Error::other("ring worker clock regressed"))?;
    if !continuous && age >= MAX_RUNTIME_US {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "ring worker duration expired",
        ));
    }
    Ok(())
}

/// No authority within [`INITIAL_AUTHORITY_US`] of the start ends the ring.
/// An installed one that ran out with no renewal does not (#1178): whether
/// it has, as `Ok(true)`. The ring's own guard blanks a cue whose lease ran
/// out and refuses every frame and rest under it, so the ring is dark until
/// a fresh one comes; a voice whose loop was held up a moment goes on.
fn check_authority(started: u64, at: u64, expires_at: Option<u64>) -> io::Result<bool> {
    match expires_at {
        Some(expires) => Ok(at >= expires),
        None if at.saturating_sub(started) >= INITIAL_AUTHORITY_US => Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "ring authority never came",
        )),
        None => Ok(false),
    }
}

/// The ring held dark while its loop is alive (#1178), and since when, for
/// the journal: its authority ran out with no renewal, or a newer one came
/// past its time. That newer one may have revoked what the older lease
/// allows, so nothing is painted until one newer than it installs.
#[derive(Default)]
struct Lapse {
    ran_out_us: Option<u64>,
    /// The revision of the newest successor that came too late, and when.
    late: Option<(u64, u64)>,
}

impl Lapse {
    /// Whether frames and rest are held back for a successor that came late.
    fn dark(&self) -> bool {
        self.late.is_some()
    }
}

fn report_start_failure(link: &mut impl RingLink, error: io::Error) -> io::Result<()> {
    let _ = link.publish(RingEvent::Fault {
        code: bounded(&format!("ring startup: {error}")),
    });
    Err(error)
}

/// As [`run_with_sink_resting`], with the senses an all-day ring takes from
/// the bus, for host tests of the same loop the device's worker runs.
pub fn run_with_sink_senses(
    mut link: impl RingLink,
    controller_boot: BootId,
    sink: impl FrameSink,
    resting: Option<u16>,
    senses: Senses,
) -> io::Result<()> {
    let resting = match resting.map(ChannelCeiling::new).transpose() {
        Ok(resting) => resting,
        Err(error) => return report_start_failure(&mut link, io::Error::other(error)),
    };
    match GuardedRing::new(sink, controller_boot) {
        Ok(ring) => run_guarded(link, controller_boot, ring, false, resting, senses),
        Err(error) => report_start_failure(&mut link, io::Error::other(error)),
    }
}

fn run_guarded(
    mut link: impl RingLink,
    controller_boot: BootId,
    mut ring: GuardedRing<impl FrameSink>,
    continuous: bool,
    resting: Option<ChannelCeiling>,
    senses: Senses,
) -> io::Result<()> {
    let result = (|| {
        link.publish(RingEvent::Ready)?;
        service(
            &mut link,
            &mut ring,
            controller_boot,
            continuous,
            resting,
            senses,
        )
    })();
    if let Err(original) = result {
        // GuardedRing already performs its sole cleanup on a write fault. Do
        // not turn that failure into repeated cleanup writes. A transport/control
        // fault gets exactly one control_lost blank, before feedback is attempted.
        let mut detail = format!("ring worker: {original}");
        if !ring.is_faulted() && !ring.is_stopped() {
            match ring.control_lost() {
                Ok(receipt) => {
                    if let Err(error) = blanked(&mut link, receipt) {
                        detail.push_str(&format!("; cleanup receipt: {error}"));
                    }
                }
                Err(error) => detail.push_str(&format!("; cleanup: {error}")),
            }
        }
        let code = bounded(&detail);
        if let Err(error) = link.publish(RingEvent::Fault { code: code.clone() }) {
            return Err(io::Error::other(format!("{code}; fault feedback: {error}")));
        }
        return Err(io::Error::other(code));
    }
    Ok(())
}

fn bounded(text: &str) -> String {
    text.chars().take(512).collect()
}

fn blanked(link: &mut impl RingLink, receipt: BlankReceipt) -> io::Result<()> {
    say(blank_line(receipt.reason, receipt.faded));
    let reason = match receipt.reason {
        BlankReason::Shutdown => RingBlankReason::Shutdown,
        BlankReason::ControlLost => RingBlankReason::ControlLost,
        BlankReason::AuthorityLost(reason) => RingBlankReason::AuthorityLost {
            reason: reason.into(),
        },
        BlankReason::Startup | BlankReason::ExplicitOff => {
            return Err(io::Error::other("unexpected worker blank reason"));
        }
    };
    link.publish(RingEvent::Ring {
        report: RingFeedback::Blanked {
            reason,
            write_started_at_us: receipt.write.started_at().as_micros(),
            write_finished_at_us: receipt.write.finished_at().as_micros(),
        },
    })
}

fn reject(link: &mut impl RingLink, frame: RingFrame, reason: RingRejection) -> io::Result<()> {
    link.publish(RingEvent::Ring {
        report: RingFeedback::Rejected {
            owner: frame.permit.owner(),
            phase: frame.phase,
            requested_at_us: frame.requested_at_us,
            reason,
        },
    })
}

/// True means Stop completed. Exhausting the shared control budget defers data;
/// it never proves that the queue was empty or permits a frame write.
fn controls(
    link: &mut impl RingLink,
    ring: &mut GuardedRing<impl FrameSink>,
    guard: &mut BoundaryGuard,
    remaining: &mut usize,
    lapse: &mut Lapse,
) -> io::Result<bool> {
    while *remaining > 0 {
        let Some(command) = link.receive_control()? else {
            return Ok(false);
        };
        *remaining -= 1;
        match command {
            RingControl::Stop => {
                if let Some(receipt) = ring.shutdown().map_err(io::Error::other)? {
                    blanked(link, receipt)?;
                }
                return Ok(true);
            }
            RingControl::Authority { snapshot } => {
                if guard.state().is_some_and(|current| {
                    current.revision() == snapshot.revision() && current != snapshot
                }) {
                    return Err(io::Error::other(
                        "ring authority conflicts at same revision",
                    ));
                }
                match guard.install(now(), snapshot) {
                    Ok(()) => {}
                    // These packets cannot extend either installed lease.
                    Err(AuthorityError::StaleSnapshot) => continue,
                    Err(AuthorityError::ExpiredState)
                        if guard
                            .state()
                            .is_some_and(|current| snapshot.revision() <= current.revision()) =>
                    {
                        continue;
                    }
                    // A newer state that came past its time (the voice's loop
                    // held up a moment, #1178) may revoke privacy or
                    // ownership. Never keep displaying under the older allowed
                    // lease: blank now, and paint nothing until one newer than
                    // it installs. The ring goes on.
                    Err(AuthorityError::ExpiredState) => {
                        // Blanked once: the ring is dark from the first, and
                        // more writes would only add to a bus under stress.
                        if lapse.late.is_none() {
                            let receipt = ring.lapse().map_err(io::Error::other)?;
                            blanked(link, receipt)?;
                        }
                        let at = monotonic_us();
                        let since = match lapse.late {
                            Some((_, since)) => since,
                            None => {
                                eprintln!(
                                    "pai-light ring: a newer authority came {} ms past its time; dark until a fresh one",
                                    at.saturating_sub(snapshot.expires_at().as_micros()) / 1_000
                                );
                                at
                            }
                        };
                        let newest = lapse.late.map_or(snapshot.revision(), |(late, _)| {
                            late.max(snapshot.revision())
                        });
                        lapse.late = Some((newest, since));
                        continue;
                    }
                    Err(error) => return Err(io::Error::other(error)),
                }
                if let Some(receipt) = ring.install_authority(snapshot).map_err(io::Error::other)? {
                    blanked(link, receipt)?;
                }
                if let Some((late, since)) = lapse.late
                    && snapshot.revision() > late
                {
                    eprintln!(
                        "pai-light ring: a fresh authority {} ms after one came late; it goes on",
                        monotonic_us().saturating_sub(since) / 1_000
                    );
                    lapse.late = None;
                }
            }
            RingControl::Foreign => {
                return Err(io::Error::other("invalid ring control command"));
            }
        }
    }
    Ok(false)
}

fn service(
    link: &mut impl RingLink,
    ring: &mut GuardedRing<impl FrameSink>,
    controller_boot: BootId,
    continuous: bool,
    resting: Option<ChannelCeiling>,
    senses: Senses,
) -> io::Result<()> {
    let started = monotonic_us();
    let mut guard = BoundaryGuard::new(controller_boot, now());
    let mut pending = None;
    // One face for cues and for rest, so that each eases into the other.
    let mut face = Face::new();
    // The lamp's own light, which is that face at rest: the one last asked
    // for on the bus, and from here on whatever is asked for.
    let Senses {
        mut caps,
        light,
        eye,
        eye_strong,
        mut sight,
        signs,
        mut head,
        mut mood,
        mut unplug,
        mut night,
        mut update,
        mut button,
        mut reset,
        way,
    } = senses;
    // The shutdown's warning only with its switch (#3697); the button's
    // sleep cue whatever it is (#9208).
    let shutdown = pai_msgs::shutdown_switched_on();
    // The reset pinhole's short press and its cue only with its switch.
    let setup_press = pai_msgs::setup_press_switched_on();
    // How far the button's sleep cue has been said for this hold (#9208).
    let mut cue_said = 0u8;
    let mut light = light.map(|(light, begins)| {
        face.light(begins);
        light
    });
    face.eye(eye);
    face.eye_strong(eye_strong);
    let mut rested_at = 0u64;
    // Whether the last resting frame was painted: an update's look is drawn
    // only over a ring already showing its rest (#7516).
    let mut rested = false;
    // How much of the resting light an update's look leaves, from the last pass.
    let mut update_share = 1.0;
    // The update's look itself, and a hand on the head, for what the ring says of its sign.
    let mut update_look = crate::ring_update::Look::Plain;
    let mut hand = None;
    // From zero, so a late startup black write in GuardedRing::new is said too.
    let mut late_said = LateSaid::default();
    let mut lapse = Lapse::default();
    // Dark until a cap snapshot arrives, then eased to it, as every change
    // after (#8615).
    let mut cap = CapEase::new(if caps.is_some() { 0 } else { 120 });
    let mut cap_ceiling = cap.now(monotonic_us());
    // The brightest channel written is said every RING_SAID_WINDOW_US, when lit (#8615).
    let mut peak_said_at = monotonic_us();
    // A pass of this loop, or a gap between two, of
    // 50 ms or more is recorded, against its lease (#1178).
    let mut stalls = pai_ipc::stalls::Stalls::from_environment("ring");
    loop {
        // A late SPI write (the SD/MMC host re-tuning holds the bus) is a
        // late frame; only a run of them lasting 2 s ends the ring (#911,
        // #1620). Said at most once a minute, with how long the run has been.
        if let Some(line) = late_said.line(ring.late_writes(), ring.last_late(), monotonic_us()) {
            eprintln!("{line}");
        }
        let tick = monotonic_us();
        let stall_pass = stalls.begin();
        let mut budget = CONTROL_BUDGET;
        if controls(link, ring, &mut guard, &mut budget, &mut lapse)? {
            return Ok(());
        }
        if let Some(receipt) = ring.tick().map_err(io::Error::other)? {
            blanked(link, receipt)?;
        }
        let at = monotonic_us();
        check_runtime(started, at, continuous)?;
        let ran_out = check_authority(
            started,
            at,
            guard.state().map(|state| state.expires_at().as_micros()),
        )?;
        match (ran_out, lapse.ran_out_us) {
            (true, None) => {
                eprintln!(
                    "pai-light ring: its authority ran out with no renewal; dark until a fresh one"
                );
                lapse.ran_out_us = Some(at);
            }
            (false, Some(since)) => {
                eprintln!(
                    "pai-light ring: a fresh authority {} ms after the last ran out; it goes on",
                    at.saturating_sub(since) / 1_000
                );
                lapse.ran_out_us = None;
            }
            _ => {}
        }
        // The lamp's breath and feeling, on every pass: a feeling that comes in
        // the middle of the lamp's words colours them (`ring_face`).
        let breath = mood.as_mut().and_then(|mood| mood.tick(at));
        face.feels(mood.as_ref().and_then(|mood| mood.felt()));
        // The head is optional input: read after revocation and expiry, and
        // only a bounded few at a time (#849 review).
        if let Some(head) = head.as_mut() {
            hand = head.tick(at);
            face.hand(hand);
        }
        if let Some(button) = button.as_mut() {
            let began = button.began();
            face.finger(button.tick(at).is_some(), began);
        }
        if at.saturating_sub(peak_said_at) >= RING_SAID_WINDOW_US {
            peak_said_at = at;
            let (peak, fades) = (ring.take_peak(), ring.take_fades());
            if peak > 0 || fades > 0 {
                say(peak_line(
                    peak,
                    resting.map(|ceiling| ceiling.get()),
                    cap_ceiling,
                    fades,
                ));
            }
        }
        if let Some(caps) = caps.as_mut() {
            if cap.toward(caps.tick(at), at) {
                say(format!(
                    "pai-light ring: cap {} -> {}, eased over {} ms",
                    cap.from,
                    cap.to,
                    CAP_EASE_US / 1_000
                ));
            }
            cap_ceiling = cap.now(at);
            // A tighter cap must not leave an earlier bright frame latched
            // while no new turn frame arrives: the strip is dimmed to it as
            // it eases, never blanked (#8615).
            ring.dim(ChannelCeiling::new(cap_ceiling).map_err(io::Error::other)?)
                .map_err(io::Error::other)?;
        }
        if budget > 0 && pending.is_none() {
            pending = link.receive_frame()?;
        }
        // One shared budget, including controls that arrived during the data
        // receive. A pending frame cannot create another fresh budget or lease.
        if controls(link, ring, &mut guard, &mut budget, &mut lapse)? {
            return Ok(());
        }
        if let Some(frame) = pending {
            let at = monotonic_us();
            let reason = if frame.requested_at_us == 0
                || frame.requested_at_us > at
                || frame.permit.issued_at().as_micros() > frame.requested_at_us
                || frame.snapshot.issued_at().as_micros() > frame.requested_at_us
            {
                Some(RingRejection::FutureRequest)
            } else if at - frame.requested_at_us >= FRAME_MAX_AGE_US {
                Some(RingRejection::ExpiredRequest)
            } else if frame.ceiling > 120 {
                Some(RingRejection::InvalidCeiling)
            } else if RingPhase::from_snapshot(frame.snapshot) != Some(frame.phase) {
                Some(RingRejection::PhaseMismatch)
            } else {
                None
            };
            if let Some(reason) = reason {
                pending = None;
                reject(link, frame, reason)?;
            } else if budget > 0
                && let Some(state) = guard.state()
            {
                if frame.snapshot.boot() != controller_boot {
                    pending = None;
                    reject(link, frame, RingRejection::WrongBoot)?;
                } else if frame.snapshot.revision() <= state.revision() {
                    if frame.snapshot.revision() == state.revision() && frame.snapshot != state {
                        return Err(io::Error::other("ring snapshot conflicts at same revision"));
                    }
                    pending = None;
                    // Heartbeats can overtake data. Never install its old state:
                    // require matching owner/phase and check the original permit
                    // against the latest priority authority at the final boundary.
                    if frame.snapshot.owner() != state.owner() {
                        reject(link, frame, RingRejection::StaleOwner)?;
                    } else if RingPhase::from_snapshot(state) != Some(frame.phase) {
                        reject(link, frame, RingRejection::PhaseMismatch)?;
                    } else if lapse.dark() {
                        // A newer authority came late: nothing under the older.
                        reject(link, frame, RingRejection::ExpiredState)?;
                    } else if let Err(reason) = guard.check(now(), frame.permit, OutputKind::Light)
                    {
                        reject(link, frame, reason.into())?;
                    } else {
                        let on_its_light = on_its_light(&frame, light.as_ref());
                        // The lamp's own light is as bright in a turn as at rest.
                        let most = match resting.filter(|_| on_its_light) {
                            Some(resting) => frame.ceiling.min(u16::from(resting.get())),
                            None => frame.ceiling,
                        };
                        let ceiling =
                            ChannelCeiling::new(most.min(cap_ceiling)).map_err(io::Error::other)?;
                        if let Some(sight) = sight.as_mut() {
                            face.toward(sight.tick(monotonic_us()));
                        }
                        face.accent(frame.accent, frame.accent_at_us);
                        let at = monotonic_us();
                        let pressed = button.as_mut().and_then(|button| button.tick_now(at));
                        if let Some(line) = button_cue_line(&mut cue_said, pressed) {
                            say(line);
                        }
                        let off = pressed.filter(|_| shutdown);
                        let again = reset.as_mut().and_then(|reset| reset.tick(at));
                        let warning = warning_with(off, again, setup_press);
                        let held = held_sign(pressed, shutdown, again, setup_press);
                        // The sleep cue under the ring's hard cap only, past
                        // the ambient ceiling, to be seen in room light.
                        let (warning, ceiling) = match (warning, pressed.and_then(sleep_cue)) {
                            (None, Some(cue)) => (
                                Some(cue),
                                ChannelCeiling::new(cap_ceiling).map_err(io::Error::other)?,
                            ),
                            (warning, _) => (warning, ceiling),
                        };
                        let presentation = unplug
                            .as_ref()
                            .filter(|_| face.lit().on && warning.is_none())
                            .and_then(|unplug| unplug.prepare(at));
                        let pixels = warning.unwrap_or_else(|| {
                            if let Some(presentation) = &presentation {
                                return presentation.pixels;
                            }
                            if !on_its_light {
                                return draw(&mut face, &frame, at, ceiling.get());
                            }
                            face.hears();
                            let share = with_the_body(&face, way.as_ref(), light.as_ref(), at);
                            let share = share.unwrap_or(update_share);
                            own_light(&mut face, at, ceiling.get(), share, night.as_mut())
                        });
                        let own = on_its_light && warning.is_none() && presentation.is_none();
                        let rests = own && face.rests_on_its_light(at);
                        let sign = held.or_else(|| {
                            if presentation.is_some() {
                                return Some(folds());
                            }
                            if !on_its_light {
                                return face_sign(frame.mood());
                            }
                            let over = Over {
                                light: light.as_ref(),
                                rests,
                                asleep: night.as_ref().is_some_and(|night| night.shows()),
                                hand: hand.is_some(),
                                update: update_look,
                            };
                            over.sign()
                        });
                        match ring.show(&pixels, ceiling, frame.permit) {
                            Ok(write) => {
                                if let (Some(unplug), Some(presentation)) =
                                    (unplug.as_mut(), presentation.as_ref())
                                {
                                    unplug.drew(write.finished_at().as_micros(), presentation)?;
                                }
                                if let Some(light) = light.as_mut().filter(|_| own) {
                                    light.drew(write.finished_at().as_micros(), rests);
                                }
                                if let Some(signs) = signs.as_ref() {
                                    signs.drew(write.finished_at().as_micros(), sign);
                                }
                                link.publish(RingEvent::Ring {
                                    report: RingFeedback::Presented {
                                        owner: frame.permit.owner(),
                                        phase: frame.phase,
                                        requested_at_us: frame.requested_at_us,
                                        write_started_at_us: write.started_at().as_micros(),
                                        write_finished_at_us: write.finished_at().as_micros(),
                                    },
                                })?;
                            }
                            Err(error) => match error.cause {
                                Failure::Authority(reason)
                                    if error.cleanup_error.is_none() && !ring.is_faulted() =>
                                {
                                    // A deadline can cross the final device check.
                                    // GuardedRing reconciles it; no fabricated
                                    // successful blank/write timestamp is emitted.
                                    reject(link, frame, reason.into())?;
                                }
                                _ => return Err(io::Error::other(error)),
                            },
                        }
                    }
                }
            }
        }
        // Rest only when no cue is waiting and control still has budget: a
        // resting frame never delays a cue or a revocation. The ring refuses
        // it, with no write, unless nobody owns the lamp and it may listen.
        let at = monotonic_us();
        if let Some(light) = light.as_mut() {
            if let Some(asked) = light.tick(at) {
                face.light(asked);
            }
            face.pattern(light.pattern());
            face.feeling(light.feeling());
            face.chosen(light.chosen());
            face.voice(light.voice(at));
            face.overhears(light.hears(at));
            face.fade(light.fade(), at);
            face.pixels(light.pixels());
            face.dims_words(light.dims_words());
        }
        // An update's look (#7516), over the resting face only: never over
        // the person's light off, the night's sleep, or a light asked for.
        let look = update
            .as_mut()
            .map_or(crate::ring_update::Look::Plain, |update| {
                let held = light.as_ref().is_some_and(|light| {
                    light.held().is_some()
                        || light.pixels().is_some()
                        || light.fade().is_some()
                        || light.pattern().is_some()
                });
                let can = if held {
                    crate::ring_update::Can::Held
                } else if rested && face.lit().on && !update.asleep() && face.rests_on_its_light(at)
                {
                    crate::ring_update::Can::Draw
                } else {
                    crate::ring_update::Can::Wait
                };
                update.tick(at, can)
            });
        let update_breath;
        (update_breath, update_share) = crate::ring_update::shaped(look, face.lit());
        update_look = look;
        // With neither, the face keeps the plain breath, as before.
        if update.is_some() || mood.is_some() {
            face.breath(update_breath.or(breath));
        }
        // In a turn the voice asks for each frame, the lamp's own light too. A
        // resting frame made then and refused would still draw the face to rest.
        let in_turn = guard.state().is_some_and(|state| state.owner().is_some());
        rested &= !in_turn;
        if let Some(ceiling) = resting
            && !in_turn
            && pending.is_none()
            && budget > 0
            && !lapse.dark()
            && at.saturating_sub(rested_at) >= RESTING_INTERVAL_US
        {
            rested_at = at;
            let ceiling = ChannelCeiling::new(u16::from(ceiling.get()).min(cap_ceiling))
                .map_err(io::Error::other)?;
            let pressed = button.as_mut().and_then(|button| button.tick_now(at));
            if let Some(line) = button_cue_line(&mut cue_said, pressed) {
                say(line);
            }
            let off = pressed.filter(|_| shutdown);
            let again = reset.as_mut().and_then(|reset| reset.tick(at));
            let warning = warning_with(off, again, setup_press);
            let mut sign = held_sign(pressed, shutdown, again, setup_press);
            let shown_at;
            // The sleep cue under the ring's hard cap only (as above).
            let (warning, ceiling) = match (warning, pressed.and_then(sleep_cue)) {
                (None, Some(cue)) => (
                    Some(cue),
                    ChannelCeiling::new(cap_ceiling).map_err(io::Error::other)?,
                ),
                (warning, _) => (warning, ceiling),
            };
            let presentation = unplug
                .as_ref()
                .filter(|_| face.lit().on && warning.is_none())
                .and_then(|unplug| unplug.prepare(at));
            if let RestWins::Warning(pixels) = rest_wins(warning, presentation.is_some()) {
                rested = false;
                shown_at = ring
                    .show_resting(&pixels, ceiling)
                    .map_err(io::Error::other)?
                    .map(|receipt| receipt.finished_at().as_micros());
            } else if let (Some(unplug), Some(presentation)) =
                (unplug.as_mut(), presentation.as_ref())
            {
                rested = false;
                sign = Some(folds());
                shown_at = ring
                    .show_resting(&presentation.pixels, ceiling)
                    .map_err(io::Error::other)?
                    .map(|receipt| receipt.finished_at().as_micros());
                if let Some(at) = shown_at {
                    unplug.drew(at, presentation)?;
                }
            } else {
                let share = with_the_body(&face, way.as_ref(), light.as_ref(), at);
                let share = share.unwrap_or(update_share);
                let pixels = own_light(&mut face, at, ceiling.get(), share, night.as_mut());
                let own_light = face.rests_on_its_light(at);
                let over = Over {
                    light: light.as_ref(),
                    rests: own_light,
                    asleep: night.as_ref().is_some_and(|night| night.shows()),
                    hand: hand.is_some(),
                    update: update_look,
                };
                sign = over.sign();
                shown_at = rest(ring, &pixels, ceiling, own_light, light.as_mut())?;
                rested = shown_at.is_some();
            }
            if let (Some(signs), Some(at)) = (signs.as_ref(), shown_at) {
                signs.drew(at, sign);
            }
        }
        stall_pass.done();
        if let Some(wait) = TICK_US.checked_sub(monotonic_us().saturating_sub(tick)) {
            std::thread::sleep(Duration::from_micros(wait));
        }
    }
}

/// The sign of the button held now, by the same times as its picture ([`warning_with`], [`sleep_cue`]).
fn held_sign(
    button: Option<u64>,
    shutdown: bool,
    reset: Option<u64>,
    setup_press: bool,
) -> Option<Sign> {
    if reset_cue(reset, setup_press).is_some() {
        return Some(if setup_press && reset.is_some_and(pai_msgs::setup_press) {
            Sign::of(SignWhat::WillOpenSetup, Some("white"), SignMoves::Still)
        } else if reset.is_some_and(|held| held >= pai_controls::touch::RESET_HOLD_US) {
            Sign::of(SignWhat::WillReset, Some("red"), SignMoves::Still)
        } else {
            Sign::of(SignWhat::WillReset, Some("red"), SignMoves::Blinks)
        });
    }
    let button = button?;
    if shutdown && pai_msgs::shutdown_hold(button) {
        return Some(Sign::of(
            SignWhat::WillTurnOff,
            Some("orange"),
            SignMoves::Still,
        ));
    }
    sleep_cue(button).map(|_| Sign::of(SignWhat::WillSleep, Some("blue"), SignMoves::Still))
}

fn folds() -> Sign {
    Sign::of(SignWhat::Folds, Some("warm"), SignMoves::Breathes)
}

/// The sign of a face that covers the light. Its colours as it speaks are its feeling's, and have none of the ten names.
fn face_sign(mood: Mood) -> Option<Sign> {
    match mood {
        Mood::Speaking => Some(Sign::of(SignWhat::Speaks, None, SignMoves::WithVoice)),
        Mood::Offline => Some(Sign::of(
            SignWhat::Offline,
            Some("warm"),
            SignMoves::Breathes,
        )),
        Mood::Resting | Mood::Listening | Mood::Thinking => None,
    }
}

/// A cap change is eased over this long, up or down, instead of stepping
/// the ring's light (#8615).
const CAP_EASE_US: u64 = 200_000;

/// The output cap as the ring applies it: from where it was to the newest
/// cap over [`CAP_EASE_US`], linearly.
pub(crate) struct CapEase {
    from: u16,
    to: u16,
    since_us: u64,
}

impl CapEase {
    pub(crate) fn new(value: u16) -> Self {
        Self {
            from: value,
            to: value,
            since_us: 0,
        }
    }

    /// `true` when the target changed.
    pub(crate) fn toward(&mut self, target: u16, at_us: u64) -> bool {
        if target == self.to {
            return false;
        }
        self.from = self.now(at_us);
        self.to = target;
        self.since_us = at_us;
        true
    }

    pub(crate) fn now(&self, at_us: u64) -> u16 {
        let elapsed = at_us.saturating_sub(self.since_us).min(CAP_EASE_US);
        let (from, to) = (i64::from(self.from), i64::from(self.to));
        let value = from + (to - from) * elapsed as i64 / CAP_EASE_US as i64;
        value as u16
    }
}

/// What a resting frame shows, first that holds: the shutdown's warning,
/// then the unplug's presentation, then the face, whose own light may be a
/// paired computer's pixels (docs/control.md, "The ring, pixel by pixel").
/// So nothing a computer asks for covers the warning or the unplug.
#[derive(Debug, PartialEq)]
enum RestWins {
    Warning([pai_ring::Rgb; PIXEL_COUNT]),
    Unplug,
    Face,
}

fn rest_wins(warning: Option<[pai_ring::Rgb; PIXEL_COUNT]>, unplugging: bool) -> RestWins {
    match (warning, unplugging) {
        (Some(pixels), _) => RestWins::Warning(pixels),
        (None, true) => RestWins::Unplug,
        (None, false) => RestWins::Face,
    }
}

/// [`reset_warning`] while the reset button is held (`reset`), else
/// [`shutdown_warning`] while the primary button is held (`held`, as
/// Controls last said) in the shutdown's window, or `None`.
#[cfg(test)]
fn warning(held: Option<u64>, reset: Option<u64>) -> Option<[pai_ring::Rgb; PIXEL_COUNT]> {
    warning_with(held, reset, false)
}

/// [`warning`], the reset's cue with the setup press's switch as given
/// ([`reset_cue`]).
fn warning_with(
    held: Option<u64>,
    reset: Option<u64>,
    setup_press: bool,
) -> Option<[pai_ring::Rgb; PIXEL_COUNT]> {
    reset_cue(reset, setup_press).or_else(|| {
        held.filter(|&held| pai_msgs::shutdown_hold(held))
            .map(|_| shutdown_warning())
    })
}

/// The button's sleep cue in the journal (#9208), once per hold at each
/// mark, so a ROW reads it: its blue from 2 s, and past 5 s its end.
/// `said` is how far this hold has been said; a release starts it over.
fn button_cue_line(said: &mut u8, held: Option<u64>) -> Option<String> {
    let Some(held) = held else {
        *said = 0;
        return None;
    };
    let mark = match held {
        5_000_000.. => 2,
        2_000_000.. => 1,
        _ => 0,
    };
    if mark <= *said {
        return None;
    }
    *said = mark;
    Some(match mark {
        1 => format!(
            "pai-light ring: the button's sleep cue: blue, held {} ms",
            held / 1_000
        ),
        _ => format!(
            "pai-light ring: the button's sleep cue ends, held {} ms: the hold no longer sleeps",
            held / 1_000
        ),
    })
}

/// Late writes are said at most this often.
const LATE_SAID_EVERY_US: u64 = 60_000_000;

/// Each ring black and cap change is journalled, numbers and names only
/// (#8615), so a flicker can be read from the lamp: at most
/// [`RING_SAID_MAX`] lines per [`RING_SAID_WINDOW_US`]. A conversation ends a
/// cue a few times a minute, so 20 per 10 s says every real one, and a loop
/// of blanks from a fault is held to 2 lines a second.
const RING_SAID_MAX: u32 = 20;
const RING_SAID_WINDOW_US: u64 = 10_000_000;

struct RingSaid {
    window_us: u64,
    said: u32,
    unsaid: u32,
}

impl RingSaid {
    const fn new() -> Self {
        Self {
            window_us: 0,
            said: 0,
            unsaid: 0,
        }
    }

    fn line(&mut self, now_us: u64, text: String) -> Option<String> {
        if now_us.saturating_sub(self.window_us) >= RING_SAID_WINDOW_US {
            self.window_us = now_us;
            self.said = 0;
        }
        if self.said >= RING_SAID_MAX {
            self.unsaid += 1;
            return None;
        }
        self.said += 1;
        Some(match std::mem::take(&mut self.unsaid) {
            0 => text,
            unsaid => format!("{text} ({unsaid} unsaid before it)"),
        })
    }
}

static RING_SAID: std::sync::Mutex<RingSaid> = std::sync::Mutex::new(RingSaid::new());

fn say(text: String) {
    let line = match RING_SAID.lock() {
        Ok(mut said) => said.line(monotonic_us(), text),
        Err(poisoned) => poisoned.into_inner().line(monotonic_us(), text),
    };
    if let Some(line) = line {
        eprintln!("{line}");
    }
}

fn peak_line(peak: u8, ceiling: Option<u8>, cap: u16, fades: u32) -> String {
    let ceiling = ceiling.map_or("none".to_owned(), |ceiling| ceiling.to_string());
    format!(
        "pai-light ring: lit up to {peak} in the last {} s, ceiling {ceiling}, cap {cap}, {fades} fades begun",
        RING_SAID_WINDOW_US / 1_000_000
    )
}

fn blank_line(reason: BlankReason, faded: Option<(u32, u64)>) -> String {
    match faded {
        Some((steps, us)) => format!(
            "pai-light ring: black, {reason:?}, after a fade of {steps} steps over {} ms",
            us / 1_000
        ),
        None => format!("pai-light ring: black, {reason:?}, at once"),
    }
}

/// The journal of late SPI writes: the newest one, at most once a minute,
/// with how many went unsaid since the last line.
#[derive(Default)]
struct LateSaid {
    /// Late writes seen so far.
    seen: u64,
    /// Of them, the ones counted into a line.
    said: u64,
    at_us: Option<u64>,
}

impl LateSaid {
    fn line(
        &mut self,
        late_writes: u64,
        last: Option<pai_ring::LateWrite>,
        now_us: u64,
    ) -> Option<String> {
        if late_writes == self.seen {
            return None;
        }
        self.seen = late_writes;
        let last = last?;
        if self
            .at_us
            .is_some_and(|at| now_us.saturating_sub(at) < LATE_SAID_EVERY_US)
        {
            return None;
        }
        let unsaid = late_writes - self.said - 1;
        self.said = late_writes;
        self.at_us = Some(now_us);
        let mut line = format!(
            "pai-light ring: SPI write {} us, over {} us, late for {} ms",
            last.elapsed_us,
            pai_ring::WRITE_BUDGET_US,
            last.run_us / 1_000
        );
        if unsaid > 0 {
            line.push_str(&format!(" ({unsaid} more since the last line)"));
        }
        Some(line)
    }
}

/// Paints the resting frame and, only if the ring wrote it, says the light
/// drawn, and gives when: a frame it refused (the privacy switch, a turn) says nothing.
/// `own_light`: whether the face shows the lamp's own light in it, for a
/// requested light's reach (`light/reached`).
fn rest<S: FrameSink>(
    ring: &mut GuardedRing<S>,
    pixels: &[pai_ring::Rgb; PIXEL_COUNT],
    ceiling: ChannelCeiling,
    own_light: bool,
    light: Option<&mut RingLight>,
) -> io::Result<Option<u64>> {
    let Some(receipt) = ring
        .show_resting(pixels, ceiling)
        .map_err(io::Error::other)?
    else {
        // Nothing painted (a cue up, a turn owning the lamp, a lease
        // lapsed).
        return Ok(None);
    };
    if let Some(light) = light {
        light.drew(receipt.finished_at().as_micros(), own_light);
    }
    Ok(Some(receipt.finished_at().as_micros()))
}

/// Whether a turn's frame is the lamp's own light: one that shows no face, or one of its words while an
/// act of its own draws the ring, as a dance they asked for does. Who speaks over it is listened to, by its face.
fn on_its_light(frame: &RingFrame, light: Option<&RingLight>) -> bool {
    let speaks = frame.phase == RingPhase::Speaking && !frame.attending;
    frame.own_light || speaks && light.is_some_and(RingLight::performs)
}

/// How much of the person's light the body's way leaves, as the lamp wakes. None once it is over, and over any other
/// light: an update's look waits for the end of the way, so that the two together go no lower than one level.
fn with_the_body(
    face: &Face,
    way: Option<&Way>,
    light: Option<&RingLight>,
    at_us: u64,
) -> Option<f32> {
    let theirs = !light.is_some_and(|light| light.held().is_some() || light.pixels().is_some());
    way.filter(|_| theirs && face.lit().on)
        .map(|way| way.share(face.lit(), at_us))
        .filter(|share| *share < 1.0)
}

/// The lamp's own light at `at_us`, at rest or in a turn that shows no face:
/// `share` of it under an update's look or on the body's way, and asleep at night with the asleep face easing
/// in; the person's light, on, wins, as at a hand's sleep (#3748).
fn own_light(
    face: &mut Face,
    at_us: u64,
    ceiling: u8,
    share: f32,
    night: Option<&mut crate::ring_night::RingNight>,
) -> [pai_ring::Rgb; PIXEL_COUNT] {
    let pixels = face.render(Mood::Resting, 0, at_us, ceiling);
    let pixels = crate::ring_update::scaled(&pixels, share, ceiling);
    let lit = face.lit().on;
    match night.map_or(0.0, |night| night.tick(at_us, !lit)) {
        share if share > 0.0 => crate::ring_night::over(&pixels, share, at_us),
        _ => pixels,
    }
}

/// A frame's face at `at_us`. A frame of the head tap's "hm?" starts the
/// tap's window at rest (#711), so only a tap the voice answers gets the
/// listening face after its turn.
fn draw(
    face: &mut Face,
    frame: &RingFrame,
    at_us: u64,
    ceiling: u8,
) -> [pai_ring::Rgb; PIXEL_COUNT] {
    if frame.listening {
        face.hum_frame(frame.permit.owner().turn(), at_us);
    }
    face.render(frame.mood(), frame.level, at_us, ceiling)
}

#[cfg(test)]
mod drawn_tests {
    use super::*;
    use crate::ring_light::DRAWN_TOPIC;
    use pai_bus::Bus;
    use pai_msgs::Light;
    use pai_turn_owner::{AdmissionState, CaptureState, Controller, Permission};

    struct Sink(usize);
    impl FrameSink for Sink {
        fn write_frame(&mut self, _: &pai_ring::EncodedFrame) -> io::Result<()> {
            self.0 += 1;
            Ok(())
        }
    }

    fn ring_with(permission: Permission, turn: bool) -> GuardedRing<Sink> {
        let boot = crate::test_rig::new_boot().unwrap();
        let mut controller = Controller::new(boot, now());
        controller
            .set_microphone_permission(now(), Permission::Allowed)
            .unwrap();
        let until = MonoTime::from_micros(now().as_micros() + 500_000);
        controller
            .set_capture(now(), CaptureState::RetainingUntil(until))
            .unwrap();
        controller
            .set_admission(now(), AdmissionState::OpenUntil(until))
            .unwrap();
        if turn {
            let owner = controller
                .admit(now(), pai_turn_owner::AdmittedInput::NewTurn)
                .unwrap();
            controller.input_ended(now(), owner).unwrap();
        }
        // Closed after the input was ready, as the switch closes it.
        controller
            .set_microphone_permission(now(), permission)
            .unwrap();
        let mut ring = GuardedRing::new(Sink(0), boot).unwrap();
        ring.install_authority(controller.snapshot(now()).unwrap())
            .unwrap();
        ring
    }

    /// A frame of a new turn's waiting phase, the hum's when `listening`.
    fn turn_frame(listening: bool) -> RingFrame {
        let boot = crate::test_rig::new_boot().unwrap();
        let mut controller = Controller::new(boot, now());
        controller
            .set_microphone_permission(now(), Permission::Allowed)
            .unwrap();
        let until = MonoTime::from_micros(now().as_micros() + 500_000);
        controller
            .set_capture(now(), CaptureState::RetainingUntil(until))
            .unwrap();
        controller
            .set_admission(now(), AdmissionState::OpenUntil(until))
            .unwrap();
        let owner = controller
            .admit(now(), pai_turn_owner::AdmittedInput::NewTurn)
            .unwrap();
        controller.input_ended(now(), owner).unwrap();
        let plan = controller
            .plan_output(now(), owner, OutputKind::Light, None)
            .unwrap();
        let permit = controller.issue_output(now(), plan, 100_000).unwrap();
        let snapshot = controller.snapshot(now()).unwrap();
        RingFrame {
            snapshot,
            permit,
            phase: RingPhase::from_snapshot(snapshot).unwrap(),
            ceiling: 40,
            requested_at_us: monotonic_us(),
            level: 0,
            attending: false,
            offline: false,
            listening,
            accent: 0,
            accent_at_us: 0,
            own_light: false,
        }
    }

    /// First on #705, 17 Oct 07:26: the face at rest after a tap only when
    /// the voice's hum plays. Drawn, a hum's frame opens the tap's window,
    /// so the resting frames after it are not the lamp's own light until
    /// the window and its settle are over; another turn's frame opens none.
    #[test]
    fn only_a_frame_of_the_hum_opens_the_taps_window_at_rest() {
        let at = 5_000_000_000;
        let end = at + crate::ring_face::TAP_LISTENS_US + 600_000;
        let mut face = Face::new();
        draw(&mut face, &turn_frame(false), at, 40);
        assert!(face.rests_on_its_light(at + 1));
        draw(&mut face, &turn_frame(true), at, 40);
        assert!(!face.rests_on_its_light(at + 1));
        assert!(!face.rests_on_its_light(end - 1));
        assert!(face.rests_on_its_light(end));
    }

    #[test]
    fn a_draw_the_ring_refuses_says_nothing_and_one_it_makes_says_the_light() {
        let root = std::path::PathBuf::from(format!("/tmp/lv-drawn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let (mut light, _) = RingLight::on(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let pixels = [pai_ring::Rgb::new(6, 4, 2); PIXEL_COUNT];
        let ceiling = ChannelCeiling::new(40).unwrap();
        // The privacy switch closed: refused, nothing drawn is said.
        let mut closed = ring_with(Permission::Denied, false);
        rest(&mut closed, &pixels, ceiling, true, Some(&mut light)).unwrap();
        assert!(bus.latest(DRAWN_TOPIC).unwrap().is_none());
        // A turn owns the lamp: refused, nothing said either.
        let mut owned = ring_with(Permission::Allowed, true);
        rest(&mut owned, &pixels, ceiling, true, Some(&mut light)).unwrap();
        assert!(bus.latest(DRAWN_TOPIC).unwrap().is_none());
        // Allowed and nobody owns the lamp: drawn, and said.
        let mut open = ring_with(Permission::Allowed, false);
        rest(&mut open, &pixels, ceiling, true, Some(&mut light)).unwrap();
        let drawn: Light = bus.latest(DRAWN_TOPIC).unwrap().unwrap().parse().unwrap();
        assert_eq!(&drawn, light.face());
        std::fs::remove_dir_all(root).unwrap();
    }

    /// A turn's frames every 20 ms for 700 ms, its phase waiting, then the end.
    struct Turn {
        controller: Controller,
        owner: pai_turn_owner::TurnOwner,
        own_light: bool,
        speaks: bool,
        began_us: u64,
        asked_us: u64,
        frame: Option<RingFrame>,
    }
    impl RingLink for Turn {
        fn receive_control(&mut self) -> io::Result<Option<RingControl>> {
            let at = monotonic_us();
            if at >= self.began_us + 700_000 {
                return Ok(Some(RingControl::Stop));
            }
            if at < self.asked_us + 20_000 {
                return Ok(None);
            }
            self.asked_us = at;
            let plan = self
                .controller
                .plan_output(now(), self.owner, OutputKind::Light, None)
                .unwrap();
            let permit = self.controller.issue_output(now(), plan, 100_000).unwrap();
            let snapshot = self.controller.snapshot(now()).unwrap();
            assert_eq!(snapshot.playback().is_some(), self.speaks);
            self.frame = Some(RingFrame {
                snapshot,
                permit,
                phase: RingPhase::from_snapshot(snapshot).unwrap(),
                requested_at_us: monotonic_us(),
                own_light: self.own_light,
                ..turn_frame(false)
            });
            Ok(Some(RingControl::Authority { snapshot }))
        }
        fn receive_frame(&mut self) -> io::Result<Option<RingFrame>> {
            Ok(self.frame.take())
        }
        fn publish(&mut self, _: RingEvent) -> io::Result<()> {
            Ok(())
        }
    }

    /// A turn just taken, which may go on for longer than [`Turn`]'s frames.
    fn admitted() -> (
        pai_turn_owner::BootId,
        Controller,
        pai_turn_owner::TurnOwner,
    ) {
        let boot = crate::test_rig::new_boot().unwrap();
        let mut controller = Controller::new(boot, now());
        controller
            .set_microphone_permission(now(), Permission::Allowed)
            .unwrap();
        let until = MonoTime::from_micros(now().as_micros() + 900_000);
        controller
            .set_capture(now(), CaptureState::RetainingUntil(until))
            .unwrap();
        controller
            .set_admission(now(), AdmissionState::OpenUntil(until))
            .unwrap();
        let owner = controller
            .admit(now(), pai_turn_owner::AdmittedInput::NewTurn)
            .unwrap();
        (boot, controller, owner)
    }

    /// In a turn that shows no face the ring goes on in the lamp's own light: one asked for meanwhile
    /// is drawn, and said on `light/drawn`. A turn with a face says nothing of it.
    #[test]
    fn a_turn_with_no_face_shows_the_light_asked_for_meanwhile() {
        for own_light in [true, false] {
            let root = std::path::PathBuf::from(format!(
                "/tmp/lv-own-light-{own_light}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let light = RingLight::on(&root).unwrap();
            let bus = Bus::new(&root).unwrap();
            let asked = Light::new(true, "blue", 4).unwrap();
            let declared = Light::declaration();
            bus.publisher_declared(Light::TOPICS[0], &declared, "actions")
                .unwrap()
                .publish_json(monotonic_us(), &asked)
                .unwrap();
            let (boot, controller, owner) = admitted();
            let link = Turn {
                controller,
                owner,
                own_light,
                speaks: false,
                began_us: monotonic_us(),
                asked_us: 0,
                frame: None,
            };
            let senses = Senses {
                light: Some(light),
                ..Senses::default()
            };
            run_with_sink_senses(link, boot, Sink(0), Some(40), senses).unwrap();
            let drawn = bus.latest(DRAWN_TOPIC).unwrap();
            let drawn = drawn.map(|message| message.parse::<Light>().unwrap());
            assert_eq!(drawn, own_light.then_some(asked));
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    /// While the lamp speaks, a dance's own pixels are what the ring shows; over a light of one colour that its mind
    /// asked for it shows its speaking face.
    #[test]
    fn a_dance_is_seen_while_the_lamp_speaks() {
        for dances in [true, false] {
            let root =
                std::path::PathBuf::from(format!("/tmp/lv-dance-{dances}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            let mut light = crate::ring_light::rig::ring(&root, None).unwrap();
            light.0.take_requests(&root, "boot-test").unwrap();
            let asked = pai_msgs::LightRequest {
                claim: pai_msgs::Claim {
                    source: "pai-act".into(),
                    priority: pai_msgs::Priority::Skill,
                    clock_id: "boot-test".into(),
                    until_us: monotonic_us() + 5_000_000,
                },
                light: Light::new(true, "green", 4).unwrap(),
                pattern: None,
                fade_ms: None,
                pixels: dances.then(|| vec![[0, 255, 0]; pai_msgs::LightRequest::PIXELS]),
                drawn: None,
                id: None,
                cause: None,
                gone: None,
            };
            let show = pai_msgs::LightShow {
                person: None,
                person_at_ms: None,
                request: Some(asked.clone()),
                taken_at_us: Some(monotonic_us()),
                chosen: None,
                more_at_ms: None,
                hears: None,
                under: None,
            };
            let bus = Bus::new(&root).unwrap();
            let declared = pai_msgs::LightShow::declaration();
            bus.publisher_declared(pai_msgs::LightShow::TOPIC, &declared, "light")
                .unwrap()
                .publish_json(monotonic_us(), &show)
                .unwrap();
            let (boot, mut controller, owner) = admitted();
            controller.input_ended(now(), owner).unwrap();
            let speech = controller
                .plan_output(now(), owner, OutputKind::Speech, None)
                .unwrap();
            let speech = controller.issue_output(now(), speech, 100_000).unwrap();
            controller.playback_started(now(), speech).unwrap();
            let link = Turn {
                controller,
                owner,
                own_light: false,
                speaks: true,
                began_us: monotonic_us(),
                asked_us: 0,
                frame: None,
            };
            let senses = Senses {
                light: Some(light),
                ..Senses::default()
            };
            run_with_sink_senses(link, boot, Sink(0), Some(40), senses).unwrap();
            let drawn = bus.latest(DRAWN_TOPIC).unwrap();
            let drawn = drawn.map(|message| message.parse::<Light>().unwrap());
            assert_eq!(drawn, dances.then_some(asked.light));
            std::fs::remove_dir_all(root).unwrap();
        }
    }

    /// A paired computer's pixels reach the ring only as a resting frame:
    /// with the privacy switch closed (the mute's red breath is the privacy
    /// worker's, `privacy_indicator.rs`) or a turn owning the lamp, the ring
    /// writes nothing of them, so they can never cover either.
    #[test]
    fn a_computers_pixels_are_never_drawn_while_muted_or_in_a_turn() {
        let mut face = Face::default();
        face.pixels(Some(&[[255, 0, 0]; PIXEL_COUNT]));
        let pixels = face.render(Mood::Resting, 0, 1_000_000, 120);
        assert_eq!(pixels[5], pai_ring::Rgb::new(120, 0, 0));
        let ceiling = ChannelCeiling::new(120).unwrap();
        let mut muted = ring_with(Permission::Denied, false);
        assert!(muted.show_resting(&pixels, ceiling).unwrap().is_none());
        let mut owned = ring_with(Permission::Allowed, true);
        assert!(owned.show_resting(&pixels, ceiling).unwrap().is_none());
        let mut open = ring_with(Permission::Allowed, false);
        assert!(open.show_resting(&pixels, ceiling).unwrap().is_some());
    }

    /// #8635, the First builder's addition: a hand's warm glow is the face's,
    /// so with the privacy switch closed (the privacy worker's red breath is
    /// the one shown then) or a turn owning the lamp the ring writes nothing
    /// of it at rest; open, it is drawn.
    #[test]
    fn a_hands_glow_is_never_drawn_over_privacy_or_a_turn() {
        let mut face = Face::default();
        face.hand(Some(200_000));
        let pixels = (0..10)
            .map(|frame| face.render(Mood::Resting, 0, 1_000_000 + frame * 20_000, 60))
            .last()
            .unwrap();
        assert!(pixels.iter().any(|pixel| pixel.red > 0));
        let ceiling = ChannelCeiling::new(60).unwrap();
        let mut muted = ring_with(Permission::Denied, false);
        assert!(muted.show_resting(&pixels, ceiling).unwrap().is_none());
        let mut owned = ring_with(Permission::Allowed, true);
        assert!(owned.show_resting(&pixels, ceiling).unwrap().is_none());
        let mut open = ring_with(Permission::Allowed, false);
        assert!(open.show_resting(&pixels, ceiling).unwrap().is_some());
    }

    /// The shutdown's warning and the unplug's presentation win over the
    /// face, and so over a computer's pixels in it.
    #[test]
    fn the_shutdown_warning_and_the_unplug_win_over_a_computers_pixels() {
        let warning = shutdown_warning();
        assert_eq!(rest_wins(Some(warning), true), RestWins::Warning(warning));
        assert_eq!(rest_wins(Some(warning), false), RestWins::Warning(warning));
        assert_eq!(rest_wins(None, true), RestWins::Unplug);
        assert_eq!(rest_wins(None, false), RestWins::Face);
    }

    /// #1166: a requested light is reached only on resting frames the ring
    /// wrote. With the privacy switch closed every frame is refused and
    /// nothing is said; drawn, it is said once 350 ms have shown it.
    #[test]
    fn a_requested_light_is_reached_only_on_resting_frames_the_ring_draws() {
        use pai_msgs::{Claim, LightReached, LightRequest, Priority};
        use std::time::Instant;
        let root = std::path::PathBuf::from(format!("/tmp/lv-reach-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let (mut light, _) = crate::ring_light::rig::Rig::on(&root).unwrap();
        light.take_requests(&root, "boot-test").unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut reached = bus.subscribe(LightReached::TOPIC, "test").unwrap();
        let mut glows = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        let asked = Light::new(true, "white", 5).unwrap();
        glows
            .publish_json(
                1,
                &LightRequest {
                    claim: Claim {
                        source: "skill:desk-tutor".into(),
                        priority: Priority::Skill,
                        clock_id: "boot-test".into(),
                        until_us: monotonic_us() + 20_000_000,
                    },
                    light: asked.clone(),
                    pattern: None,
                    fade_ms: None,
                    pixels: None,
                    drawn: None,
                    id: None,
                    cause: None,
                    gone: None,
                },
            )
            .unwrap();
        let started = Instant::now();
        while light.face() != &asked {
            assert!(started.elapsed() < Duration::from_secs(5), "never taken");
            light.tick(monotonic_us());
            std::thread::sleep(Duration::from_millis(2));
        }
        let pixels = [pai_ring::Rgb::new(6, 4, 2); PIXEL_COUNT];
        let ceiling = ChannelCeiling::new(40).unwrap();
        // The privacy switch closed: half a second of refused frames.
        let mut closed = ring_with(Permission::Denied, false);
        for _ in 0..20 {
            rest(&mut closed, &pixels, ceiling, true, Some(&mut light.ring)).unwrap();
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(reached.recv(Duration::ZERO).unwrap().is_none());
        // Drawn every 20 ms (a ring made afresh within each authority's
        // half second): said once, 350 ms on.
        let first = Instant::now();
        let mut open = ring_with(Permission::Allowed, false);
        let mut made = Instant::now();
        let said = loop {
            assert!(first.elapsed() < Duration::from_secs(3), "never said");
            if made.elapsed() > Duration::from_millis(200) {
                open = ring_with(Permission::Allowed, false);
                made = Instant::now();
            }
            rest(&mut open, &pixels, ceiling, true, Some(&mut light.ring)).unwrap();
            if let Some(message) = reached.recv(Duration::ZERO).unwrap() {
                break message.parse::<LightReached>().unwrap();
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        assert!(first.elapsed() >= Duration::from_micros(crate::ring_light::REACHED_AFTER_US));
        assert_eq!(
            (said.source.as_str(), said.light),
            ("skill:desk-tutor", asked)
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod late_said_tests {
    use super::*;
    use pai_ring::LateWrite;

    #[test]
    fn late_writes_are_said_at_most_once_a_minute_with_the_unsaid_counted() {
        let late = |elapsed_us, run_us| Some(LateWrite { elapsed_us, run_us });
        let mut said = LateSaid::default();
        assert_eq!(said.line(0, None, 1), None);
        assert_eq!(
            said.line(1, late(13_180, 340_000), 1_000).as_deref(),
            Some("pai-light ring: SPI write 13180 us, over 10000 us, late for 340 ms")
        );
        // The same count again, and two more within the minute: nothing.
        assert_eq!(said.line(1, late(13_180, 340_000), 2_000), None);
        assert_eq!(said.line(2, late(14_000, 360_000), 3_000), None);
        assert_eq!(said.line(3, late(12_000, 12_000), 59_000_999), None);
        assert_eq!(
            said.line(4, late(11_500, 11_500), 60_001_000).as_deref(),
            Some(
                "pai-light ring: SPI write 11500 us, over 10000 us, late for 11 ms (2 more since the last line)"
            )
        );
    }
}

#[cfg(test)]
mod ring_said_tests {
    use super::*;
    use pai_turn_owner::Error as Denial;

    #[test]
    fn a_black_says_its_reason_and_whether_it_faded() {
        assert_eq!(
            blank_line(
                BlankReason::AuthorityLost(Denial::StaleOwner),
                Some((8, 200_400))
            ),
            "pai-light ring: black, AuthorityLost(StaleOwner), after a fade of 8 steps over 200 ms"
        );
        assert_eq!(
            blank_line(BlankReason::AuthorityLost(Denial::PrivacyClosed), None),
            "pai-light ring: black, AuthorityLost(PrivacyClosed), at once"
        );
    }

    #[test]
    fn the_brightest_channel_written_is_said_with_its_ceiling_and_cap() {
        assert_eq!(
            peak_line(60, Some(60), 120, 2),
            "pai-light ring: lit up to 60 in the last 10 s, ceiling 60, cap 120, 2 fades begun"
        );
        assert_eq!(
            peak_line(24, None, 24, 0),
            "pai-light ring: lit up to 24 in the last 10 s, ceiling none, cap 24, 0 fades begun"
        );
    }

    #[test]
    fn ring_lines_are_held_to_20_per_10_s_with_the_unsaid_counted() {
        let mut said = RingSaid::new();
        let line = |n: u32| format!("line {n}");
        for n in 0..RING_SAID_MAX {
            assert_eq!(said.line(1_000 + u64::from(n), line(n)), Some(line(n)));
        }
        assert_eq!(said.line(2_000, line(20)), None);
        assert_eq!(said.line(9_999_999, line(21)), None);
        assert_eq!(
            said.line(10_001_000, line(22)).as_deref(),
            Some("line 22 (2 unsaid before it)")
        );
        assert_eq!(said.line(10_002_000, line(23)).as_deref(), Some("line 23"));
    }
}

#[cfg(test)]
mod lifetime_tests {
    use super::*;
    #[test]
    fn private_continuous_option_only_removes_finite_worker_ceiling() {
        assert!(check_runtime(1, MAX_RUNTIME_US + 1, false).is_err());
        for at in [MAX_RUNTIME_US + 1, 86_400_000_001, 604_800_000_001] {
            assert!(check_runtime(1, at, true).is_ok());
        }
        assert!(check_runtime(2, 1, true).is_err());
        let late = 700_000_000;
        assert!(check_runtime(1, late, true).is_ok());
        assert!(!check_authority(1, late, Some(late + 100_000)).unwrap());
        // An installed authority that ran out holds the ring dark, and never
        // ends it (#1178); none at all past the start's allowance does.
        assert!(check_authority(1, late, Some(late)).unwrap());
        assert!(check_authority(1, late, None).is_err());
        assert!(check_authority(1, INITIAL_AUTHORITY_US + 1, None).is_err());
        assert!(!check_authority(1, INITIAL_AUTHORITY_US, None).unwrap());
    }
}

#[cfg(test)]
mod shutdown_warning_tests {
    use super::*;
    use pai_controls::{input::Level, touch::*};
    use pai_msgs::{ClockStamp, TouchSource, TouchState};

    #[test]
    fn the_warning_shows_only_while_the_button_is_held_in_the_shutdown_window() {
        for (held, shows) in [
            (None, false),
            (Some(1_000_000), false),
            (Some(3_000_000), false),
            (Some(4_999_999), false),
            (Some(5_000_000), true),
            (Some(6_000_000), true),
            (Some(15_000_000), true),
            (Some(15_000_001), false),
            (Some(20_000_000), false),
        ] {
            assert_eq!(warning(held, None).is_some(), shows, "{held:?}");
        }
        // The setup light's amber, the whole ring, no brighter than it.
        let amber = shutdown_warning();
        assert!(
            amber
                .iter()
                .all(|pixel| *pixel == amber[0] && pixel.red == 24 && pixel.blue == 0),
            "{:?}",
            amber[0]
        );
    }

    /// Whenever a held button has a picture it has its sign, and never without one, at each moment of the hold.
    #[test]
    fn a_held_button_has_a_sign_as_long_as_its_picture() {
        use SignWhat::{WillOpenSetup, WillReset, WillSleep, WillTurnOff};
        let tenths = |n: u64| Some(n * 100_000);
        for (shutdown, setup) in [(true, true), (true, false), (false, true), (false, false)] {
            for held in (0..=200).map(tenths).chain([None]) {
                for (button, reset) in [(held, None), (None, held), (Some(3_000_000), held)] {
                    let picture = warning_with(button.filter(|_| shutdown), reset, setup)
                        .or(button.and_then(sleep_cue));
                    let sign = held_sign(button, shutdown, reset, setup);
                    let case = format!("{button:?} {reset:?} {shutdown} {setup}");
                    assert_eq!(sign.is_some(), picture.is_some(), "{case}");
                }
            }
        }
        let what = |button, reset| held_sign(button, true, reset, true).map(|sign| sign.what);
        assert_eq!(what(tenths(10), None), None);
        assert_eq!(what(tenths(30), None), Some(WillSleep));
        assert_eq!(what(tenths(80), None), Some(WillTurnOff));
        assert_eq!(what(None, tenths(20)), Some(WillOpenSetup));
        assert_eq!(what(None, tenths(60)), Some(WillReset));
    }

    /// The ring reads the primary button's time from Controls' own touch
    /// state, as Controls' touch engine says it while the button is held.
    #[test]
    fn the_primary_buttons_time_is_read_from_controls_touch_state() {
        let mut engine = TouchEngine::new(
            TouchConfig {
                enabled: true,
                primary: Some("primary99".into()),
                ..TouchConfig::default()
            },
            "boot",
            "controls",
        )
        .unwrap();
        let mut state = None;
        for (sequence, at) in (0..=6_000_000u64).step_by(50_000).enumerate() {
            let sample = GpioSample {
                stamp: ClockStamp {
                    clock_id: "boot".into(),
                    at_us: at,
                    sequence: sequence as u64 + 1,
                },
                session_id: "gpio".into(),
                primary: Some(at > 0),
                reset: None,
                head_pads: Vec::<Level>::new(),
            };
            engine.ingest_gpio(at, sample).unwrap();
            state = Some(engine.tick(at).state);
        }
        let state: TouchState = state.unwrap();
        let root = std::path::PathBuf::from(format!("/tmp/lrw-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut said = bus
            .publisher_declared(TouchState::TOPIC, &TouchState::declaration(), "controls")
            .unwrap();
        said.publish_json(1, &state).unwrap();
        let message = bus.latest(TouchState::TOPIC).unwrap().unwrap();
        let held = crate::ring_head::held_of(&message, TouchSource::Primary).map(|(held, _)| held);
        assert_eq!(held, Some(5_950_000));
        assert!(warning(held, None).is_some());
        assert_eq!(crate::ring_head::held_of(&message, TouchSource::Head), None);
        drop(said);
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod reset_warning_tests {
    use super::*;

    /// #9208: the sleep cue is the whole ring in a soft blue from 2 s to
    /// 5 s; the reset's red still wins, and from 5 s the shutdown's amber.
    #[test]
    fn the_button_sleep_cue_is_blue_from_two_seconds_to_five_and_under_the_reset() {
        assert_eq!(sleep_cue(1_999_999), None);
        assert_eq!(sleep_cue(2_000_000), Some([SLEEP_CUE; PIXEL_COUNT]));
        assert_eq!(sleep_cue(4_999_999), Some([SLEEP_CUE; PIXEL_COUNT]));
        assert_eq!(
            sleep_cue(5_000_000),
            None,
            "past 5 s the hold no longer sleeps"
        );
        let blue = SLEEP_CUE;
        assert!(blue.blue > blue.red && blue.blue > blue.green, "blue");
        assert!(
            blue.blue > 30,
            "above the ambient ceiling of 30, so it is seen"
        );
        // As the loop takes them: the reset's red first, then the sleep cue.
        let reset = warning(None, Some(5_000_000));
        assert_eq!(
            warning(None, Some(5_000_000)).or_else(|| sleep_cue(3_000_000)),
            reset
        );
        // With the shutdown's switch, 5 s and on is its amber, not blue.
        assert_eq!(
            warning(Some(6_000_000), None).or_else(|| sleep_cue(6_000_000)),
            Some(shutdown_warning())
        );
    }

    /// #9208: the cue's two marks are said once each per hold, the blue at
    /// 2 s and the end past 5 s, and a release starts it over.
    #[test]
    fn the_button_sleep_cue_is_said_once_at_each_mark_per_hold() {
        let mut said = 0;
        assert_eq!(button_cue_line(&mut said, Some(1_500_000)), None);
        let blink = button_cue_line(&mut said, Some(2_010_000)).unwrap();
        assert!(blink.ends_with("blue, held 2010 ms"), "{blink}");
        assert_eq!(button_cue_line(&mut said, Some(3_000_000)), None);
        let end = button_cue_line(&mut said, Some(5_020_000)).unwrap();
        assert!(end.contains("ends, held 5020 ms"), "{end}");
        assert_eq!(button_cue_line(&mut said, Some(9_000_000)), None);
        assert_eq!(button_cue_line(&mut said, None), None);
        assert!(
            button_cue_line(&mut said, Some(2_000_000)).is_some(),
            "a new hold"
        );
    }
    use pai_controls::{input::Level, touch::*};
    use pai_msgs::{ClockStamp, TouchSource, TouchState};

    /// Nothing under 2 s; from 2 s the red blinks, half a second lit and half
    /// dark by Controls' own count; from 5 s it stays lit, however long.
    #[test]
    fn the_reset_hold_blinks_red_from_two_seconds_and_holds_from_five() {
        let red = reset_warning_lit();
        assert!(
            red.iter()
                .all(|pixel| *pixel == pai_ring::Rgb::new(24, 0, 0)),
            "{:?}",
            red[0]
        );
        let dark = [pai_ring::Rgb::new(0, 0, 0); PIXEL_COUNT];
        for (held, shown) in [
            (None, None),
            (Some(0), None),
            (Some(1_999_999), None),
            (Some(2_000_000), Some(red)),
            (Some(2_499_999), Some(red)),
            (Some(2_500_000), Some(dark)),
            (Some(2_999_999), Some(dark)),
            (Some(3_000_000), Some(red)),
            (Some(4_999_999), Some(dark)),
            (Some(5_000_000), Some(red)),
            (Some(5_600_000), Some(red)),
            (Some(60_000_000), Some(red)),
        ] {
            assert_eq!(warning(None, held), shown, "{held:?}");
        }
    }

    /// With the setup press's switch: setup's white from 1 s to 4 s, the red
    /// blinking from 4 s and lit from 5 s; nothing under 1 s.
    #[test]
    fn with_the_setup_press_the_pinhole_shows_white_then_red() {
        let white = setup_press_cue();
        let red = reset_warning_lit();
        let dark = [pai_ring::Rgb::new(0, 0, 0); PIXEL_COUNT];
        assert_ne!(white, red);
        assert_ne!(white[0], SLEEP_CUE);
        assert_ne!(white, shutdown_warning());
        for (held, shown) in [
            (Some(999_999), None),
            (Some(1_000_000), Some(white)),
            (Some(2_500_000), Some(white)),
            (Some(3_999_999), Some(white)),
            (Some(4_000_000), Some(red)),
            (Some(4_500_000), Some(dark)),
            (Some(5_000_000), Some(red)),
            (Some(60_000_000), Some(red)),
        ] {
            assert_eq!(warning_with(None, held, true), shown, "{held:?}");
        }
        // Off, as before: the red from 2 s.
        assert_eq!(warning_with(None, Some(2_000_000), false), Some(red));
        assert_eq!(warning_with(None, Some(1_500_000), false), None);
    }

    /// Only one button is held at a time in practice; if both read held,
    /// the reset's red is shown, the act that wipes.
    #[test]
    fn the_reset_red_wins_over_the_shutdown_amber() {
        assert_eq!(
            warning(Some(6_000_000), Some(6_000_000)),
            Some(reset_warning_lit())
        );
        assert_eq!(
            warning(Some(6_000_000), Some(1_000_000)),
            Some(shutdown_warning())
        );
        assert_eq!(
            rest_wins(warning(None, Some(5_000_000)), true),
            RestWins::Warning(reset_warning_lit())
        );
    }

    fn reset_state(pressed: impl Fn(u64) -> bool, until: u64) -> TouchState {
        let mut engine = TouchEngine::new(
            TouchConfig {
                enabled: true,
                reset: Some("reset100".into()),
                ..TouchConfig::default()
            },
            "boot",
            "controls",
        )
        .unwrap();
        let mut state = None;
        for (sequence, at) in (0..=until).step_by(50_000).enumerate() {
            let sample = GpioSample {
                stamp: ClockStamp {
                    clock_id: "boot".into(),
                    at_us: at,
                    sequence: sequence as u64 + 1,
                },
                session_id: "gpio".into(),
                primary: None,
                reset: Some(pressed(at)),
                head_pads: Vec::<Level>::new(),
            };
            engine.ingest_gpio(at, sample).unwrap();
            state = Some(engine.tick(at).state);
        }
        state.unwrap()
    }

    fn reset_held(state: &TouchState, tag: &str) -> Option<u64> {
        let root = std::path::PathBuf::from(format!("/tmp/lrr-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = pai_bus::Bus::new(&root).unwrap();
        let mut said = bus
            .publisher_declared(TouchState::TOPIC, &TouchState::declaration(), "controls")
            .unwrap();
        said.publish_json(1, state).unwrap();
        let message = bus.latest(TouchState::TOPIC).unwrap().unwrap();
        let held = crate::ring_head::held_of(&message, TouchSource::Reset).map(|(held, _)| held);
        drop(said);
        std::fs::remove_dir_all(root).unwrap();
        held
    }

    /// The ring reads the reset button's time from Controls' touch state.
    #[test]
    fn the_reset_buttons_time_is_read_from_controls_touch_state() {
        // Released 1.5 s (armed), then held 3 s.
        let state = reset_state(|at| at >= 1_500_000, 4_500_000);
        let held = reset_held(&state, "held");
        assert_eq!(held, Some(3_000_000));
        assert!(warning(None, held).is_some());
    }

    /// A reset line that rests pressed from the start never arms (#1167):
    /// Controls gives it no time, so the ring shows no red.
    #[test]
    fn a_reset_line_resting_pressed_shows_no_red() {
        let state = reset_state(|_| true, 6_000_000);
        let held = reset_held(&state, "stuck");
        assert_eq!(held, None);
        assert_eq!(warning(None, held), None);
    }
}
