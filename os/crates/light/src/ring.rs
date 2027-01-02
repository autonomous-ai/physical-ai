//! Draws the ring (`--draws CEILING`, `docs/light.md`): the loop of [`pai_ring_loop`], with the lamp's facts from the bus.
//!
//! The ring has one writer. It is this one only where the unit says so, once `pai-voice`, which drew it before, is gone;
//! while another has the ring's device, this asks again each second and draws nothing.
//!
//! | The ring needs | From |
//! |---|---|
//! | whether the lamp speaks | `voice/state`, and `voice/now` while its answer stands still as somebody speaks |
//! | how loud, as it sounds | `speaker/played` |
//! | whether it may hear, and why not | `gate/senses`, from the gate alone |
//! | that somebody speaks and it can't reach the internet | `hearing/turn`, `robot/online` |
//! | the person's light, for a lamp asleep | `light/state`, by the ring's own word |
//! | whether it hears, its name too, understands and speaks yet, after a start | `world/state`'s `self.ready` |
//! | that the body begins to fold or to rise, for a light that goes along with it | `world/state`'s `self.posture` |
//! | that somebody asked for their light since the start | `light/command`; the one it kept from before is never said there |
//!
//! **Until it is ready, the ring is the waking face's** (`pai_ring::waking`): this takes it for the lamp's own light only
//! then, so that light never says "talk to me" to somebody who isn't heard yet. A light somebody asks for meanwhile is
//! theirs, and takes the ring: a lamp that can't hear is still a lamp. Once this has had the ring it keeps it. A closed
//! slide, a mute and a lamp put to sleep are shown at once.
//!
//! The rest (the lights asked for, the feelings, the night, the caps, a hand on the head) the loop reads itself.
use pai_bus::{Bus, Message, Subscriber};
use pai_ipc::monotonic_us;
use pai_msgs::{
    GateSenses, HearingTurn, Light, Online, SignMoves, SignWhat, SpeakerPlayed, Voice, VoiceNow,
    VoicePlayout, VoiceState, WorldState, WorldView,
};
use pai_ring::{FrameSink, GuardedRing, PrivacyLook, PrivacyObservation};
use pai_ring_loop::ring_face::Lit;
use pai_ring_loop::ring_wire::{RingControl, RingEvent, RingFrame, RingPhase};
use pai_ring_loop::ring_worker::RingLink;
use pai_ring_loop::{
    ring_asleep, ring_light,
    ring_sign::{Sign, Signs},
    ring_way::Way,
};
use pai_turn_owner::{
    AdmissionState, AdmittedInput, BootId, CaptureState, Controller, MAX_INPUT_LEASE_US,
    MAX_OUTPUT_LEASE_US, MonoTime, OutputKind, Permission, Snapshot, TurnOwner,
};
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

/// Its name on the bus: its own, so that what the ring reads never waits behind what settles the light.
const NAME: &str = "light_ring";
/// The ring's authority is renewed, and a face asked for, this often: a frame of the ring.
const FRAME_US: u64 = 20_000;

/// Between two looks while the lamp may not hear.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
const LOOK: Duration = Duration::from_millis(10);

/// What the ring is told of the lamp.
pub struct Told {
    voice: Subscriber,
    answers: Subscriber,
    played: Subscriber,
    senses: Subscriber,
    line: Subscriber,
    online: Subscriber,
    light: Subscriber,
    asked: Subscriber,
    world: Subscriber,
    /// Tells what each face shows over the light: one through all of them. None where the bus takes it not, and the ring is
    /// drawn all the same.
    signs: Option<Signs>,
    speaks_until_us: u64,
    /// Until when it holds that its answer stands still, as somebody speaks; 0 while it sounds.
    silent_until_us: u64,
    /// The line somebody is saying, and until when they are if nobody says so again.
    open: Option<(String, u64)>,
    /// Until when it is known that the internet is out of reach.
    offline_until_us: u64,
    /// The newest stretch of its voice: how loud, and until when that is how loud it is.
    loud: (f32, u64),
    may_hear: Option<(GateSenses, u64)>,
    /// The world's last word on whether it hears, understands and speaks.
    ready: bool,
    /// Somebody has asked for their light since the lamp started.
    asked_for: bool,
    /// The person's light, as the ring last said it.
    theirs: Option<Theirs>,
    /// How their light goes along with the body, into a sleep and out of it.
    way: Way,
}

/// Whether the lamp may hear, as the ring shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hears {
    Yes,
    /// The slide is closed: the red breath.
    Slide,
    /// Somebody put it to sleep: the asleep face, or the person's light.
    Asleep,
    /// Muted another way, or the gate says nothing: no light says that it hears.
    No,
}

impl Told {
    pub fn on(bus: &Bus) -> io::Result<Self> {
        let mut told = Self {
            voice: bus.subscribe_typed(VoiceState::TOPIC, NAME, VoiceState::TYPE)?,
            answers: bus.subscribe_typed(VoiceNow::TOPIC, NAME, VoiceNow::TYPE)?,
            played: bus.subscribe_from(
                SpeakerPlayed::TOPIC,
                NAME,
                SpeakerPlayed::TYPE,
                SpeakerPlayed::WRITERS,
            )?,
            senses: bus.subscribe_from(
                GateSenses::TOPIC,
                NAME,
                GateSenses::TYPE,
                GateSenses::WRITERS,
            )?,
            line: bus.subscribe_typed(HearingTurn::TOPIC, NAME, HearingTurn::TYPE)?,
            online: bus.subscribe_typed(Online::TOPIC, NAME, Online::TYPE)?,
            light: bus.subscribe_typed(Light::TOPICS[1], NAME, Light::TYPE)?,
            asked: bus.subscribe_typed(Light::TOPICS[0], NAME, Light::TYPE)?,
            world: bus.subscribe_typed(WorldState::TOPIC, NAME, WorldState::TYPE)?,
            signs: Signs::on_bus(bus)
                .inspect_err(|error| eprintln!("pai-light: the ring's signs are not told: {error}"))
                .ok(),
            speaks_until_us: 0,
            silent_until_us: 0,
            open: None,
            offline_until_us: 0,
            loud: (0.0, 0),
            may_hear: None,
            ready: false,
            asked_for: false,
            theirs: None,
            way: Way::default(),
        };
        // Said before it began. The gate says its own again each second.
        if let Some(message) = told.voice.latest()?.filter(|message| !message.expired) {
            told.take(&message, monotonic_us());
        }
        if let Some(message) = told.asked.latest()? {
            told.take(&message, monotonic_us());
        }
        Ok(told)
    }

    /// Whatever came since the last look.
    pub fn look(&mut self) {
        let now_us = monotonic_us();
        while let Some(message) = self.next() {
            self.take(&message, now_us);
        }
    }

    fn next(&mut self) -> Option<Message> {
        let all = [
            &mut self.voice,
            &mut self.answers,
            &mut self.played,
            &mut self.senses,
            &mut self.line,
            &mut self.online,
            &mut self.light,
            &mut self.asked,
            &mut self.world,
        ];
        all.into_iter()
            .find_map(|from| from.recv(Duration::ZERO).ok().flatten())
    }

    fn take(&mut self, message: &Message, now_us: u64) {
        let lasts = |long: Duration| now_us + long.as_micros() as u64;
        match message.header.topic.as_str() {
            VoiceState::TOPIC => {
                if let Ok(said) = message.parse::<VoiceState>() {
                    let speaks = said.on_its_face() == Voice::Speaking;
                    self.speaks_until_us = if speaks { lasts(VoiceState::LASTS) } else { 0 };
                }
            }
            VoiceNow::TOPIC => {
                if let Ok(now) = message.parse::<VoiceNow>() {
                    self.silent_until_us = if now.silent {
                        lasts(VoiceNow::GOOD_FOR)
                    } else {
                        0
                    };
                }
            }
            SpeakerPlayed::TOPIC => {
                let played = message.parse::<SpeakerPlayed>().ok();
                if let Some(played) = played.filter(|played| played.check().is_ok()) {
                    // As long as the voice's own loudness was good for.
                    let ms = VoicePlayout::declaration().lifespan_ms.unwrap_or_default();
                    self.loud = (played.level, lasts(Duration::from_millis(ms)));
                }
            }
            HearingTurn::TOPIC => {
                let turn = message.parse::<HearingTurn>().ok();
                if let Some(turn) = turn.filter(|turn| turn.check().is_ok()) {
                    if turn.may_ask() {
                        self.open = Some((turn.line, lasts(HearingTurn::LASTS)));
                    } else {
                        // Only its own: the end of a line is told again once its words are read, and somebody may be
                        // saying the next one by then.
                        self.open.take_if(|(line, _)| *line == turn.line);
                    }
                }
            }
            Online::TOPIC => {
                let said = message.parse::<Online>().ok();
                let offline = said.is_some_and(|said| said.online == Some(false));
                // Said each second: three of them, as the voice's state.
                self.offline_until_us = if offline { lasts(VoiceState::LASTS) } else { 0 };
            }
            GateSenses::TOPIC => {
                let senses = message.parse::<GateSenses>().ok();
                let senses = senses.filter(|senses| senses.check().is_ok());
                // Its ears open for a moment in its sleep, and the sleep goes on.
                let asleep = (senses.as_ref())
                    .filter(|senses| senses.asleep() || senses.open)
                    .map(GateSenses::asleep);
                self.way.sleeps(asleep, now_us);
                self.may_hear = senses.map(|senses| (senses, lasts(GateSenses::LASTS)));
            }
            topic if topic == Light::TOPICS[0] => {
                self.asked_for |= message.parse::<Light>().is_ok();
            }
            WorldState::TOPIC if message.header.source == WorldState::SOURCE => {
                let lamp = message
                    .parse::<WorldView>()
                    .ok()
                    .and_then(|world| world.lamp);
                let lamp = lamp.filter(|_| !message.expired);
                if let Some(posture) = lamp.as_ref().and_then(|lamp| lamp.posture) {
                    self.way.stands(posture.stand, now_us);
                }
                self.ready = lamp.and_then(|lamp| lamp.ready) == Some(true);
            }
            // Said each second, and at once when it changes: from the app, or by a computer.
            topic if topic == Light::TOPICS[1] => {
                if message.header.source == ring_light::SOURCE
                    && let Ok(light) = message.parse::<Light>()
                {
                    let lit = Lit::of(true, &light.colour, light.level).filter(|_| light.on);
                    let was = self.theirs.replace((!light.on, lit));
                    if was.is_some_and(|was| was != (!light.on, lit)) {
                        self.way.theirs();
                    }
                }
            }
            _ => {}
        }
    }

    /// The person's light now. Before the ring has said it, what they last asked for, or had when the lamp was last on.
    fn theirs(&self, bus: &Bus) -> Theirs {
        self.theirs.unwrap_or_else(|| {
            let kept = Path::new(ring_light::KEEP_PATH);
            let off = ring_asleep::persons_light_off(Some(bus), kept);
            (off, ring_asleep::persons_light(bus))
        })
    }

    /// The sign of a lamp that `hears` no more, with the person's light as it `was` and the asleep `face` drawn or not. None
    /// where nothing says why it doesn't hear.
    fn dim_sign(&self, hears: Hears, (off, lit): Theirs, face: bool) -> Option<Sign> {
        let why = self
            .may_hear
            .as_ref()
            .and_then(|(senses, _)| senses.why.as_deref());
        let what = match (hears, why) {
            (Hears::Asleep, _) => SignWhat::Asleep,
            (Hears::No, Some("muted")) => SignWhat::Muted,
            _ => return None,
        };
        Some(if !face {
            Sign::of(what, None, SignMoves::Dark)
        } else if what == SignWhat::Asleep && !off && lit.is_some() {
            // Their light stays on.
            Sign::of(what, None, SignMoves::Still)
        } else {
            Sign::of(what, Some("warm"), SignMoves::Breathes)
        })
    }

    /// What face it shows over its own light, if any.
    fn face(&self, now_us: u64) -> Option<RingPhase> {
        let line_until_us = self.open.as_ref().map_or(0, |(_, until_us)| *until_us);
        if now_us < self.speaks_until_us && now_us >= self.silent_until_us {
            Some(RingPhase::Speaking)
        } else if now_us < line_until_us.min(self.offline_until_us) {
            // The offline breath: they were heard, and it can't answer.
            Some(RingPhase::Listening)
        } else {
            None
        }
    }

    /// On the scale of the ring's face.
    fn level(&self, now_us: u64) -> u8 {
        let (level, until_us) = self.loud;
        if now_us < until_us {
            (level * 255.0).round() as u8
        } else {
            0
        }
    }

    pub fn hears(&self, now_us: u64) -> Hears {
        match &self.may_hear {
            Some((senses, until_us)) if now_us < *until_us => match senses.why.as_deref() {
                _ if senses.open => Hears::Yes,
                Some("slide") => Hears::Slide,
                Some("put_to_sleep") => Hears::Asleep,
                _ => Hears::No,
            },
            _ => Hears::No,
        }
    }

    /// Whether the ring stays the waking face's, for a program that hasn't had it yet: nothing keeps the lamp from hearing
    /// but that it isn't ready, and nobody has asked for their light.
    pub fn wakes(&self, now_us: u64) -> bool {
        if self.asked_for {
            return false;
        }
        let muted = self.may_hear.as_ref().is_some_and(|(senses, until_us)| {
            now_us < *until_us && senses.why.as_deref() == Some("muted")
        });
        match self.hears(now_us) {
            Hears::Yes => !self.ready,
            Hears::No => !muted,
            Hears::Slide | Hears::Asleep => false,
        }
    }
}

/// What the loop is told while the lamp may hear: that it may show its light, and the speaking face while it speaks. It
/// ends the loop once the lamp may hear no more, or this program stops.
pub struct Awake<'a> {
    told: &'a mut Told,
    stop: Arc<AtomicBool>,
    controller: Controller,
    renewed_us: u64,
    said: Option<Snapshot>,
    /// The turn a face is shown in, and which face.
    turn: Option<(TurnOwner, RingPhase)>,
    asked_us: u64,
    ceiling: u16,
}

impl<'a> Awake<'a> {
    /// `ceiling` is the most a channel of the speaking face may be, as at rest.
    pub fn new(told: &'a mut Told, boot: BootId, ceiling: u16, stop: Arc<AtomicBool>) -> Self {
        Self {
            told,
            stop,
            controller: Controller::new(boot, now()),
            renewed_us: 0,
            said: None,
            turn: None,
            asked_us: 0,
            ceiling,
        }
    }

    /// The controller as the lamp is now: it may hear, and a turn is there while it shows a face.
    fn renew(&mut self) -> Result<Snapshot, pai_turn_owner::Error> {
        let at = now();
        let until = MonoTime::from_micros(at.as_micros() + MAX_INPUT_LEASE_US);
        let controller = &mut self.controller;
        controller.set_microphone_permission(at, Permission::Allowed)?;
        controller.set_capture(at, CaptureState::RetainingUntil(until))?;
        controller.set_admission(at, AdmissionState::OpenUntil(until))?;
        let face = self.told.face(at.as_micros());
        if let Some((owner, _)) = self.turn.filter(|(_, shown)| Some(*shown) != face) {
            controller.complete_turn(at, owner)?;
            self.turn = None;
        }
        if let (Some(face), None) = (face, self.turn) {
            let owner = controller.admit(at, AdmittedInput::NewTurn)?;
            if face == RingPhase::Speaking {
                controller.input_ended(at, owner)?;
                let words = controller.plan_output(at, owner, OutputKind::Speech, None)?;
                let words = controller.issue_output(at, words, MAX_OUTPUT_LEASE_US)?;
                controller.playback_started(at, words)?;
            }
            self.turn = Some((owner, face));
        }
        controller.snapshot(at)
    }

    fn face(
        &mut self,
        snapshot: Snapshot,
        owner: TurnOwner,
        phase: RingPhase,
    ) -> Result<RingFrame, pai_turn_owner::Error> {
        let at = now();
        let light = self
            .controller
            .plan_output(at, owner, OutputKind::Light, None)?;
        let permit = self
            .controller
            .issue_output(at, light, MAX_OUTPUT_LEASE_US)?;
        Ok(RingFrame {
            snapshot,
            permit,
            phase,
            ceiling: self.ceiling,
            requested_at_us: at.as_micros(),
            level: self.told.level(at.as_micros()),
            attending: false,
            offline: phase == RingPhase::Listening,
            listening: false,
            accent: 0,
            accent_at_us: 0,
            own_light: false,
        })
    }
}

fn now() -> MonoTime {
    MonoTime::from_micros(monotonic_us())
}

impl RingLink for Awake<'_> {
    fn receive_control(&mut self) -> io::Result<Option<RingControl>> {
        self.told.look();
        let now_us = monotonic_us();
        if self.stop.load(Ordering::Relaxed) || self.told.hears(now_us) != Hears::Yes {
            return Ok(Some(RingControl::Stop));
        }
        let turned = self.told.face(now_us) != self.turn.map(|(_, face)| face);
        if !turned && now_us.saturating_sub(self.renewed_us) < FRAME_US {
            return Ok(None);
        }
        self.renewed_us = now_us;
        let snapshot = self.renew().map_err(io::Error::other)?;
        self.said = Some(snapshot);
        Ok(Some(RingControl::Authority { snapshot }))
    }

    /// The face, a frame at a time. At rest the loop draws the lamp's own light by itself.
    fn receive_frame(&mut self) -> io::Result<Option<RingFrame>> {
        let now_us = monotonic_us();
        let (Some(snapshot), Some((owner, face))) = (self.said, self.turn) else {
            return Ok(None);
        };
        if now_us.saturating_sub(self.asked_us) < FRAME_US {
            return Ok(None);
        }
        self.asked_us = now_us;
        self.face(snapshot, owner, face)
            .map(Some)
            .map_err(io::Error::other)
    }

    /// Its frames are drawn in the pass that asks for them, so a receipt tells nothing new. What ends the loop is its
    /// error.
    fn publish(&mut self, _event: RingEvent) -> io::Result<()> {
        Ok(())
    }
}

/// The thread that draws, as the program sees it.
pub struct Drawing {
    thread: JoinHandle<()>,
    /// It draws nothing now: another has the ring, or a write failed.
    dark: Arc<AtomicBool>,
}

impl Drawing {
    /// Runs `draw`, which says in its flag when it draws nothing.
    pub fn of(draw: impl FnOnce(&AtomicBool) + Send + 'static) -> io::Result<Self> {
        let dark = Arc::new(AtomicBool::new(false));
        let says = Arc::clone(&dark);
        let thread = std::thread::Builder::new()
            .name("light-ring".into())
            .spawn(move || draw(&says))?;
        Ok(Self { thread, dark })
    }

    /// Whether the ring is drawn. An error once the thread has ended though nobody stopped it: the ring stays dark
    /// until this program starts again.
    pub fn draws(&self) -> io::Result<bool> {
        if self.thread.is_finished() {
            return Err(io::Error::other("the ring's thread has ended"));
        }
        Ok(!self.dark.load(Ordering::Relaxed))
    }

    /// Waits for its end, once it was told to stop.
    pub fn end(self) {
        let _ = self.thread.join();
    }
}

#[cfg(target_os = "linux")]
pub use on_the_lamp::start;

#[cfg(test)]
mod tests;

/// The slide's sign, in the look its owner chose.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn slide_sign(look: PrivacyLook) -> Sign {
    let (colour, moves) = match look {
        PrivacyLook::Red | PrivacyLook::Dim => (Some("red"), SignMoves::Breathes),
        PrivacyLook::Off => (None, SignMoves::Dark),
    };
    Sign::of(SignWhat::Slide, colour, moves)
}

/// The slide is closed: it can neither hear nor see, and the ring says so.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
struct Shut {
    boot: BootId,
    controller: Controller,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
impl Shut {
    fn new(boot: BootId) -> Self {
        let controller = Controller::new(boot, now());
        Self { boot, controller }
    }

    /// Draws `look` once more. A ring that doesn't take it is an error: a closed slide is never dark unsaid.
    fn show<S: FrameSink>(
        &mut self,
        ring: &mut GuardedRing<S>,
        look: PrivacyLook,
    ) -> io::Result<()> {
        let at = now();
        let shut = |error: pai_turn_owner::Error| io::Error::other(error);
        let controller = &mut self.controller;
        controller
            .set_microphone_permission(at, Permission::Denied)
            .map_err(shut)?;
        controller
            .set_camera_permission(at, Permission::Denied)
            .map_err(shut)?;
        let snapshot = controller.snapshot(at).map_err(shut)?;
        ring.install_authority(snapshot).map_err(io::Error::other)?;
        let closed = PrivacyObservation {
            controller_boot: self.boot,
            microphone_generation: snapshot.microphone_generation(),
            observed_at: at,
            expires_at: MonoTime::from_micros(
                at.as_micros() + pai_msgs::MICROPHONE_PRIVACY_FRESH_US,
            ),
            permitted: false,
            physical_muted: Some(true),
        };
        ring.show_privacy_look(Some(closed), look)
            .map_err(io::Error::other)?;
        if !ring.privacy_shown() {
            return Err(io::Error::other("it doesn't take the closed slide's look"));
        }
        Ok(())
    }
}

/// The person's light as they set it: whether it is off, and else the one that is on, if they ever set any.
type Theirs = (bool, Option<Lit>);

/// The ring as `face` has it for the person's light, for as long as the lamp `hears` no more than now. Another light of
/// theirs is taken over by that face, and it ends where there is none any more or none was. `light` goes on taking and saying theirs meanwhile.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn dim(
    bus: &Bus,
    told: &mut Told,
    hears: Hears,
    stop: &AtomicBool,
    mut light: Option<ring_light::RingLight>,
    face: impl FnOnce(Theirs) -> Option<ring_asleep::Asleep>,
) {
    told.look();
    let mut was = told.theirs(bus);
    let face = face(was);
    let sign = told.dim_sign(hears, was, face.is_some());
    while !stop.load(Ordering::Relaxed) && told.hears(monotonic_us()) == hears {
        let now = told.theirs(bus);
        if now != was {
            let turns = face.as_ref().zip(now.1.filter(|_| !now.0));
            if !turns.is_some_and(|(face, lit)| face.turns_to(lit)) {
                break;
            }
            was = now;
        }
        if let Some(light) = &mut light {
            light.tick(monotonic_us());
        }
        if let Some(signs) = &told.signs {
            signs.drew(monotonic_us(), sign.clone());
        }
        std::thread::sleep(LOOK);
        told.look();
    }
    // Black, and the ring let go, before another face takes it.
    if let Some(face) = face {
        face.stop();
    }
}

#[cfg(target_os = "linux")]
mod on_the_lamp {
    use super::*;
    use pai_ring_loop::{ring_caps, ring_sight, ring_worker};
    use std::thread::sleep;

    /// How soon it asks for the ring again, while another writer has it or a write failed.
    const AGAIN: Duration = Duration::from_secs(1);

    /// Draws the ring from a thread of its own until `stop`: a write to the ring can wait on the kernel, and what is
    /// asked of the light must not.
    pub fn start(bus: &Bus, ceiling: u16, stop: Arc<AtomicBool>) -> io::Result<Drawing> {
        let boot = one_of_its_own()?;
        let (bus, told) = (bus.clone(), Told::on(bus)?);
        Drawing::of(move |dark| draw(&bus, told, ceiling, boot, &stop, dark))
    }

    /// Names this start of the ring's one controller.
    fn one_of_its_own() -> io::Result<BootId> {
        use std::io::Read;
        let mut bytes = [0; 16];
        std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
        BootId::new(bytes).map_err(io::Error::other)
    }

    fn draw(
        bus: &Bus,
        mut told: Told,
        ceiling: u16,
        boot: BootId,
        stop: &Arc<AtomicBool>,
        dark: &AtomicBool,
    ) {
        let mut failed = None;
        let mut had = false;
        while !stop.load(Ordering::Relaxed) {
            told.look();
            if !had && told.wakes(monotonic_us()) {
                wakes(bus, &mut told, stop);
                continue;
            }
            let hears = told.hears(monotonic_us());
            let drawn = match hears {
                Hears::Yes => awake(bus, &mut told, ceiling, boot, stop).map(|()| true),
                Hears::Slide => slide(bus, &mut told, boot, stop).map(|()| true),
                Hears::Asleep | Hears::No => {
                    // Dark may be all there is to show, and the waking face goes only as it is asked to.
                    let gone = had || waking_face_goes().is_ok();
                    muted(bus, &mut told, hears, ceiling, stop);
                    Ok(gone)
                }
            };
            had |= matches!(drawn, Ok(true));
            // Once for each reason: another writer may have the ring for long.
            let why = drawn.err().map(|error| error.to_string());
            if let Some(why) = why.as_ref().filter(|why| failed.as_ref() != Some(*why)) {
                eprintln!("pai-light: the ring is not drawn, tried again each second: {why}");
            }
            dark.store(why.is_some(), Ordering::Relaxed);
            if why.is_some() {
                sleep(AGAIN);
            } else if failed.is_some() {
                eprintln!("pai-light: the ring is drawn again");
            }
            failed = why;
        }
    }

    /// The lamp's own light, and the speaking face.
    fn awake(
        bus: &Bus,
        told: &mut Told,
        ceiling: u16,
        boot: BootId,
        stop: &Arc<AtomicBool>,
    ) -> io::Result<()> {
        let said = |flags: Vec<String>| !flags.is_empty();
        let eye = ring_sight::arguments_from_environment();
        let keeps = said(ring_light::keep_arguments_from_environment());
        let (signs, way) = (told.signs.clone(), told.way.clone());
        ring_worker::run_continuous(
            Awake::new(told, boot, ceiling, Arc::clone(stop)),
            boot,
            ring_worker::RingOptions {
                resting: Some(ceiling),
                bus_root: Some(bus.root()),
                eye: !eye.is_empty(),
                eye_strong: eye.iter().any(|flag| flag == ring_sight::STRONG_FLAG),
                head_touch: head_touch(),
                light_requests: said(ring_light::arguments_from_environment()),
                light_keep: keeps.then(|| Path::new(ring_light::KEEP_PATH)),
                output_caps: said(ring_caps::arguments_from_environment()),
                signs: signs.as_ref(),
                way: Some(&way),
            },
        )
    }

    fn head_touch() -> bool {
        pai_env::var("PAI_HEAD_TOUCH").is_ok_and(|value| value == "on")
    }

    /// The person's light goes on being taken and said while the lamp is muted. Nothing of it is drawn.
    fn taken(bus: &Bus) -> Option<ring_light::RingLight> {
        ring_light::while_muted_from_environment(true, Some(bus.root()))
    }

    /// The ring is black, and nobody's: opening it asks the waking face to go.
    fn waking_face_goes() -> io::Result<()> {
        pai_ring::linux::open_asleep()?.shutdown()
    }

    /// The waking face goes on, and the person's light is taken and said meanwhile.
    fn wakes(bus: &Bus, told: &mut Told, stop: &AtomicBool) {
        let mut light = taken(bus);
        while !stop.load(Ordering::Relaxed) && told.wakes(monotonic_us()) {
            if let Some(light) = &mut light {
                light.tick(monotonic_us());
            }
            sleep(LOOK);
            told.look();
        }
    }

    /// The slide is closed: the red breath, or the look the person chose for it, for as long as the gate says so.
    fn slide(bus: &Bus, told: &mut Told, boot: BootId, stop: &AtomicBool) -> io::Result<()> {
        let mut light = taken(bus);
        let mut shut = Shut::new(boot);
        let (mut ring, _) = pai_ring::linux::open_privacy(boot)?;
        let chosen = pai_msgs::privacy_light::on_in_environment();
        while !stop.load(Ordering::Relaxed) && told.hears(monotonic_us()) == Hears::Slide {
            let look = match chosen
                .then(|| pai_msgs::privacy_light::read(Path::new(pai_msgs::privacy_light::PATH)))
            {
                Some(pai_msgs::privacy_light::Look::Dim) => pai_ring::PrivacyLook::Dim,
                Some(pai_msgs::privacy_light::Look::Off) => pai_ring::PrivacyLook::Off,
                _ => pai_ring::PrivacyLook::Red,
            };
            shut.show(&mut ring, look)?;
            if let Some(signs) = &told.signs {
                signs.drew(monotonic_us(), Some(slide_sign(look)));
            }
            if let Some(light) = &mut light {
                light.tick(monotonic_us());
            }
            sleep(LOOK);
            told.look();
        }
        ring.shutdown().map_err(io::Error::other).map(|_| ())
    }

    /// The limits on the light, as the awake ring takes them.
    fn limit(bus: &Bus) -> ring_asleep::Limit {
        if ring_caps::arguments_from_environment().is_empty() {
            return ring_asleep::unlimited();
        }
        let mut caps = ring_worker::open_caps(Some(bus.root()));
        Box::new(move |now_us| caps.tick(now_us))
    }

    /// Asleep: the person's light if one is on, else the asleep face. Muted another way: dark on a lamp with a slide,
    /// the asleep face on one without. It ends once that changes, or their light does.
    fn muted(bus: &Bus, told: &mut Told, hears: Hears, ceiling: u16, stop: &AtomicBool) {
        let slide = pai_env::var("PAI_PRIVACY_CONTROLS").is_ok_and(|route| route == "on");
        let way = told.way.clone();
        dim(
            bus,
            told,
            hears,
            stop,
            taken(bus),
            |(off, lit)| match hears {
                _ if off => None,
                Hears::Asleep => {
                    ring_asleep::Asleep::sleeping_within(ceiling, limit(bus), lit, way)
                }
                _ if !slide && ring_asleep::enabled_from_environment() => {
                    ring_asleep::Asleep::start(ceiling)
                }
                _ => None,
            },
        );
    }
}
