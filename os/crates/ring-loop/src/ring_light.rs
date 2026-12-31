//! The lamp's own light on the bus (`docs/bus.md`): the ring's owner takes
//! what is asked for on `light/command` and says what it shows on
//! `light/state`, both `pai_msgs::Light`.
//!
//! Whoever wants the light changed (the actions program, when someone
//! says "make your light blue") publishes the light wanted and reads the
//! state back; it never writes the ring. The newest wanted light is kept
//! by the bus, so a ring that starts later, or again, takes up the light
//! that was last asked for.
//!
//! The self-test asks for a colour on `light/test`, not `light/command`:
//! it is shown for [`TEST_HOLDS_US`] at most, then the person's light
//! again, and any `light/command` ends it at once. So a test never writes
//! over the person's light, and `light/state` goes on saying the person's.
//! What the ring actually drew is said on `light/drawn`, from the ring's
//! own write receipts: a draw it refused (the privacy switch, a turn)
//! says nothing (#812).
//!
//! `pai-light` settles what is asked for (`docs/light.md`) and says it on
//! `light/show`; the ring draws that, taken from `pai-light.service` alone:
//! the person's own light, and with `PAI_LIGHT_REQUESTS=on` (#940) the one
//! light asked for on `light/request` that is shown over it, while its claim
//! holds and `light/show` is not stale. The ring settles nothing itself. While
//! `light/show` has not been heard for [`SHOW_LASTS_US`], or never, it takes
//! `light/command` itself, so a person can always turn their lamp on or off
//! without `pai-light`, and it shows no request (Scholes on #11876).
//!
//! `light/state` says the person's light the ring has taken, whatever is over
//! it, and `light/drawn` what was drawn. Once a request's light has been shown
//! on resting frames for [`REACHED_AFTER_US`] running, the ring says so on
//! `light/reached`, naming its asker, and again each time the asker renews it
//! while it is shown, so a skill can wait for the light it asked for: only the
//! program that draws knows it. A turn's face has colours of its own and never
//! shows the lamp's light, so nothing is reached inside a turn (the reviewer
//! on #1166).
//!
//! With `PAI_LIGHT_KEEP=on` (the first builder on #1464) the person's light
//! is also kept on disk ([`KEEP_PATH`]), written when it changes, at most
//! once a second, so a lamp set warm at level 3 wakes up at level 3: the bus
//! keeps it only in `/run`, which a restart empties. At start the bus's
//! value comes first, so a light asked for since is never undone, then the
//! kept one, then the first. Only the person's light is kept: a test, a
//! request or a turn's face never is.
//!
//! Nothing here can stop the ring. A bus that cannot be used leaves the
//! lamp with the light it has, and a request that is not a light there is
//! (a colour that does not exist, a level outside 1 to 5) is passed over.
use crate::{ring_face::Lit, ring_sign::Sign};
use pai_bus::{Bus, Publisher, Subscriber, Writer};
use pai_msgs::{
    Claim, Light, LightPattern, LightReached, LightRequest, LightShow, PatternKind, Priority,
    SignMoves, SignWhat, VoiceLevel,
};
use std::{io, path::Path, time::Duration};

/// The name the ring's owner publishes under.
pub const SOURCE: &str = "ring";
/// Who asks for the lights the lamp's own mind wants (`pai-act`).
const MIND: &str = "pai-act";
/// The one program `light/show` is drawn from, as it runs on a lamp.
const SHOWN_BY: &[Writer] = &[Writer::new("pai-light.service", "pai")];
/// `light/show` settles the light this long after the last one was read; then
/// the ring takes `light/command` itself.
pub const SHOW_LASTS_US: u64 = LightShow::LASTS_MS * 1_000;
/// A `light/command` that `pai-light` has not answered on `light/show` within
/// this is taken as if it were not there, so a person who asks just as it
/// stops does not wait for [`SHOW_LASTS_US`]. It answers within milliseconds.
const ANSWERED_WITHIN_US: u64 = 200_000;
/// What is asked for is looked at this often: on about every pass of the
/// ring's loop (`ring_worker`'s 2 ms; a pass that drew a cue frame reads
/// its clock late, so the next can come under 2 ms and wait a pass, which
/// only happens inside a turn, whose face does not show the light; El on
/// #1900). `pai-actions` answers a light call only
/// once this says it shows the light, and the model speaks after that
/// answer, so the person hears this wait on every light call. It was 50 ms
/// (#1806).
const LOOK_EVERY_US: u64 = 2_000;
/// What is shown is said this often when nothing changes, as the topic
/// promises, and a state means nothing this long after it was said: a
/// ring that has stopped is not a light that can be asked for.
const SAY_EVERY_US: u64 = 1_000_000;
const STATE_LASTS: Duration = Duration::from_secs(3);
/// The topic a self-test asks for a colour on.
pub const TEST_TOPIC: &str = "light/test";
/// The topic what was drawn is said on.
pub const DRAWN_TOPIC: &str = "light/drawn";
/// A test colour is shown this long at most.
pub const TEST_HOLDS_US: u64 = 2_000_000;
/// At most this many requests are taken in one look.
const MOST_AT_ONCE: usize = 8;
/// A request's light counts as reached once resting frames have shown it
/// for this long running: five of the face's 70 ms fade times
/// (`ring_face::EASE_US`), so 99% of the way.
pub const REACHED_AFTER_US: u64 = 350_000;
/// Frames further apart than this begin the count again: the face eases at
/// most 100 ms in one step (`ring_face::LONGEST_STEP_US`), so after a stall
/// the light is not as far along as the time says.
const FRAMES_APART_US: u64 = 100_000;
/// The switch for lights asked for that lapse (#940), off unless `on`.
pub const REQUESTS_ENVIRONMENT: &str = "PAI_LIGHT_REQUESTS";
const REQUESTS_FLAG: &str = "--light-requests";
/// The switch for keeping the person's light across a restart, off unless
/// `on`, and where it is kept (the reset wipes it).
pub const KEEP_ENVIRONMENT: &str = "PAI_LIGHT_KEEP";
pub const KEEP_PATH: &str = "/var/lib/pai/light/person.json";
const KEEP_FLAG: &str = "--light-keep";
/// The kept light is written at most this often.
pub const KEEP_EVERY_US: u64 = 1_000_000;

/// The ring worker's flag for lights asked for that lapse, with
/// `PAI_LIGHT_REQUESTS=on`.
pub fn arguments_from_environment() -> Vec<String> {
    requests_arguments(pai_env::var(REQUESTS_ENVIRONMENT).ok().as_deref())
}

fn requests_arguments(value: Option<&str>) -> Vec<String> {
    match value {
        Some("on") => vec![REQUESTS_FLAG.to_owned()],
        _ => Vec::new(),
    }
}

/// Take a leading `--light-requests` off the ring worker's flags.
pub fn take(flags: &[String]) -> (bool, &[String]) {
    match flags {
        [flag, rest @ ..] if flag == REQUESTS_FLAG => (true, rest),
        _ => (false, flags),
    }
}

/// Removed (the owner's 11 Dec "remove all switches", Queue #9075): the
/// dev lamp's `PAI_RING_EVERY_PULSE`, every pulse played. A pulse is one a
/// minute per asker ([`LightPattern::PULSE_GAP_US`]) everywhere. Kept, with
/// no flags, only because the coordinator still asks for them.
pub fn every_pulse_arguments_from_environment() -> Vec<String> {
    Vec::new()
}

/// The ring worker's flag for keeping the person's light, with
/// `PAI_LIGHT_KEEP=on`.
pub fn keep_arguments_from_environment() -> Vec<String> {
    keep_arguments(pai_env::var(KEEP_ENVIRONMENT).ok().as_deref())
}

fn keep_arguments(value: Option<&str>) -> Vec<String> {
    match value {
        Some("on") => vec![KEEP_FLAG.to_owned(), KEEP_PATH.to_owned()],
        _ => Vec::new(),
    }
}

/// Take a leading `--light-keep PATH` off the ring worker's flags.
pub fn take_keep(flags: &[String]) -> (Option<&Path>, &[String]) {
    match flags {
        [flag, path, rest @ ..] if flag == KEEP_FLAG => (Some(Path::new(path)), rest),
        _ => (None, flags),
    }
}

/// The person's light for the voice's muted wait (#1816), with
/// a ring and the bus available. The ring
/// worker, which owns it in a session, does not run while the microphones
/// are off, so the app's light row found the light not running. The same
/// light as the ring worker's, kept on disk where [`KEEP_ENVIRONMENT`] says,
/// with no requests; a self-test colour is read but, like everything here,
/// never drawn. It draws nothing: whatever the wait shows on
/// the ring (the privacy face, the asleep face, dark) stays. A bus that
/// cannot be used is said once, and the wait goes on without it.
pub fn while_muted_from_environment(ring: bool, root: Option<&Path>) -> Option<RingLight> {
    let keep = pai_env::var(KEEP_ENVIRONMENT).ok();
    while_muted(ring, root, keep.as_deref())
}

fn while_muted(ring: bool, root: Option<&Path>, keep: Option<&str>) -> Option<RingLight> {
    if !ring {
        return None;
    }
    let keep = (keep == Some("on")).then(|| Path::new(KEEP_PATH));
    match RingLight::on_keeping(root?, keep) {
        Ok((light, _)) => Some(light),
        Err(error) => {
            eprintln!("pai-light: the person's light is not said while muted: {error}");
            None
        }
    }
}

/// The light kept at `path`, if it is one there is.
pub(crate) fn kept_on_disk(path: &Path) -> Option<Light> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<Light>(&text)
        .ok()
        .filter(|light| lit(light).is_some())
}

/// Write `light` to `path` whole: a file beside it, then a rename.
fn keep_on_disk(path: &Path, light: &Light) -> io::Result<()> {
    let mut beside = path.as_os_str().to_owned();
    beside.push(".new");
    let beside = std::path::PathBuf::from(beside);
    std::fs::write(
        &beside,
        serde_json::to_vec(light).map_err(io::Error::other)?,
    )?;
    std::fs::rename(&beside, path)
}

/// Where the person's light is kept, what was last written and when, and
/// whether the last write failed (said once until one succeeds).
struct Keep {
    path: std::path::PathBuf,
    written: Option<Light>,
    written_at_us: Option<u64>,
    failing: bool,
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The light before anyone has asked for one, as the message.
pub fn first() -> Light {
    Light {
        on: true,
        colour: "warm".into(),
        level: 1,
    }
}

/// A message as the face's own light, if it is one there is.
pub fn lit(light: &Light) -> Option<Lit> {
    light.check().ok()?;
    Lit::of(light.on, &light.colour, light.level)
}

pub struct RingLight {
    /// The person's `light/command`, for while `pai-light` says nothing.
    asked: Subscriber,
    /// The newest one read that `light/show` has not answered: the light,
    /// its wall-clock stamp, and when it was read.
    unanswered: Option<(Light, u64, u64)>,
    /// What `pai-light` settled; none when it can't be heard, as when it
    /// says nothing.
    show: Option<Subscriber>,
    /// When the newest `light/show` was read, and the stamp it gives the
    /// person's light.
    showed_at_us: Option<u64>,
    person_at_ms: Option<u64>,
    /// The stamp of a light the ring took itself, and when it did, until
    /// `light/show` has that one or a later one.
    took_alone: Option<(u64, u64)>,
    shown: Publisher,
    tests: Subscriber,
    drawn: Publisher,
    now: Light,
    /// A self-test's colour, until when it is shown,
    /// and when it was asked for, on the wall clock.
    testing: Option<(Light, u64, u64)>,
    /// When the newest light the person asked for was asked (wall clock,
    /// as the bus stamps it). A test asked no later is never shown.
    asked_at_ms: u64,
    looked_at_us: u64,
    said_at_us: Option<u64>,
    /// The light last said drawn, and when.
    drew: Option<(Light, u64)>,
    /// The clock claims are on, when lights asked for that lapse are shown.
    requests: Option<String>,
    /// The request `pai-light` last said is shown, and when it was taken.
    asking: Option<(LightRequest, u64)>,
    /// The light as the lamp chose it, while it has the feeling's breath in it ([`LightShow::chosen`]).
    chosen: Option<Light>,
    /// The light of the request shown now.
    requested: Option<Light>,
    /// How slowly the shown request asked to be faded into, in ms (#1677).
    fading: Option<u32>,
    /// The shown request's own pixels, a paired computer's `light` with
    /// `rgb` or `pixels` (docs/control.md): drawn as given at rest.
    pixels: Option<Vec<[u8; 3]>>,
    /// The shown request's pattern, its asker and light, and since when it
    /// moves (#940 item 3): from the first resting frame that draws it, and
    /// a renewal keeps that, so a pulse plays once and is seen.
    moving: Option<Moving>,
    /// When each asker's last pulse began: a second inside
    /// [`LightPattern::PULSE_GAP_US`] is drawn as already played.
    pulses: Vec<(String, u64)>,
    /// Where a request's light is said reached, when switched on.
    reached: Option<Publisher>,
    /// Where the person's light is kept across a restart, when switched on.
    keep: Option<Keep>,
    /// The request the face shows, until its light is said reached.
    reaching: Option<Reaching>,
    /// How loud somebody speaks to the lamp, as `pai-hear` says it, and until when that is so.
    voice: Option<Subscriber>,
    heard: (u8, u64),
    /// Whether the sign held now has gone with a voice already ([`RingLight::voice`]).
    went: bool,
    /// What `pai-light` last said of its hearing somebody ([`LightShow::hears`]), and whether the light that stands shows it now.
    hears: Option<Claim>,
    hearing: bool,
}

/// A shown request's pattern, and its asker and light, so that only a new
/// one starts it again, and since when on the ring's clock: none until a
/// resting frame draws it, but for one that goes with an act's beat.
struct Moving {
    source: String,
    light: Light,
    pattern: LightPattern,
    since_us: Option<u64>,
}

/// At most this many askers' pulses are remembered: more than a minute's
/// worth of every asker `pai-light` holds (twice its most, which the tests
/// check).
const MOST_PULSES: usize = 32;

/// A request's light the face shows: its asker, the light, since when
/// resting frames have shown it running, the last such frame, whether it
/// has been said reached, and whether its asker renewed it since.
struct Reaching {
    source: String,
    light: Light,
    drawn_since_us: Option<u64>,
    last_frame_us: Option<u64>,
    said: bool,
    renewed: bool,
}

/// How loud somebody speaks to the lamp, as `pai-hear` alone may say it. Without it the ring lights as ever.
fn hears_voice(bus: &Bus) -> Option<Subscriber> {
    let by = VoiceLevel::WRITERS;
    (bus.subscribe_from(VoiceLevel::TOPIC, SOURCE, VoiceLevel::TYPE, by))
        .inspect_err(|error| {
            eprintln!(
                "pai-light ring: {} is not heard: {error}",
                VoiceLevel::TOPIC
            );
        })
        .ok()
}

impl RingLight {
    /// The ring's light on the bus under `root`, and the light to begin
    /// with: the one last asked for, if the bus keeps one that there is,
    /// or else the first.
    pub fn on(root: &Path) -> io::Result<(Self, Lit)> {
        Self::on_keeping(root, None)
    }

    /// As [`RingLight::on`], and with `keep` the person's light is kept
    /// there across a restart: begun with when the bus keeps none.
    pub fn on_keeping(root: &Path, keep: Option<&Path>) -> io::Result<(Self, Lit)> {
        let show =
            Bus::new(root)?.subscribe_from(LightShow::TOPIC, SOURCE, LightShow::TYPE, SHOWN_BY);
        let show = show
            .inspect_err(|error| {
                eprintln!(
                    "pai-light ring: {} is not heard, so no light asked for that lapses is shown: \
                     {error}",
                    LightShow::TOPIC
                )
            })
            .ok();
        Self::reading(root, keep, show)
    }

    /// As [`RingLight::on_keeping`], with `light/show` read from `show`: for
    /// a test, where no service has a name.
    pub fn reading(
        root: &Path,
        keep: Option<&Path>,
        show: Option<Subscriber>,
    ) -> io::Result<(Self, Lit)> {
        let bus = Bus::new(root)?;
        let [wanted, state] = Light::TOPICS;
        let asked = bus.subscribe_typed(wanted, SOURCE, Light::TYPE)?;
        let mut shown = bus.publisher_declared(state, &Light::declaration(), SOURCE)?;
        shown.expires_after(Some(STATE_LASTS));
        let tests = bus.subscribe_typed(TEST_TOPIC, SOURCE, Light::TYPE)?;
        let voice = hears_voice(&bus);
        let mut drawn = bus.publisher_declared(DRAWN_TOPIC, &Light::declaration(), SOURCE)?;
        drawn.expires_after(Some(STATE_LASTS));
        let kept = bus
            .latest(wanted)
            .ok()
            .flatten()
            .and_then(|message| message.parse::<Light>().ok())
            .filter(|light| lit(light).is_some());
        let on_disk = keep.and_then(kept_on_disk);
        // What is on disk is already kept; a light from the bus is written.
        let written = kept.is_none().then(|| on_disk.clone()).flatten();
        let now = kept.or(on_disk).unwrap_or_else(first);
        let begins = lit(&now).unwrap_or(Lit::first());
        Ok((
            Self {
                asked,
                unanswered: None,
                show,
                showed_at_us: None,
                person_at_ms: None,
                took_alone: None,
                shown,
                tests,
                drawn,
                now,
                testing: None,
                asked_at_ms: 0,
                looked_at_us: 0,
                said_at_us: None,
                drew: None,
                requests: None,
                asking: None,
                chosen: None,
                requested: None,
                fading: None,
                pixels: None,
                moving: None,
                pulses: Vec::new(),
                reached: None,
                reaching: None,
                voice,
                heard: (0, 0),
                went: false,
                hears: None,
                hearing: false,
                keep: keep.map(|path| Keep {
                    path: path.to_owned(),
                    written,
                    written_at_us: None,
                    failing: false,
                }),
            },
            begins,
        ))
    }

    /// With `voice/level` read from `voice`: for a test, as `show` is in [`RingLight::reading`].
    pub fn with_voice(mut self, voice: Subscriber) -> Self {
        self.voice = Some(voice);
        self
    }

    /// Write the person's light where it is kept, when it is not what was
    /// last written there and a second has gone since the last write: the
    /// last change of a burst is written a second after the one before.
    fn keep(&mut self, now_us: u64) {
        let Some(keep) = self.keep.as_mut() else {
            return;
        };
        if keep.written.as_ref() == Some(&self.now)
            || keep
                .written_at_us
                .is_some_and(|at| now_us.saturating_sub(at) < KEEP_EVERY_US)
        {
            return;
        }
        keep.written_at_us = Some(now_us);
        match keep_on_disk(&keep.path, &self.now) {
            Ok(()) => {
                keep.written = Some(self.now.clone());
                keep.failing = false;
            }
            Err(error) => {
                if !keep.failing {
                    eprintln!(
                        "pai-light ring: the person's light is not kept across a restart: {error}"
                    );
                }
                keep.failing = true;
            }
        }
    }

    /// Also show the lights asked for that lapse that `pai-light` says are
    /// shown, whose claims are on the monotonic clock `clock_id`.
    pub fn take_requests(&mut self, root: &Path, clock_id: &str) -> io::Result<()> {
        let bus = Bus::new(root)?;
        let reached =
            bus.publisher_declared(LightReached::TOPIC, &LightReached::declaration(), SOURCE)?;
        self.requests = Some(clock_id.to_owned());
        self.reached = Some(reached);
        Ok(())
    }

    /// Whether `light/show` settles the light at `now_us`.
    fn shown_by_light(&self, now_us: u64) -> bool {
        self.showed_at_us
            .is_some_and(|at| now_us.saturating_sub(at) < SHOW_LASTS_US)
    }

    /// The person's own light is `light`, asked for at `at_ms`: it ends any
    /// test asked for by then, even one for the light already shown. The face's light, if that
    /// changed it.
    fn person(&mut self, light: Light, at_ms: u64) -> Option<Lit> {
        let face = lit(&light)?;
        let ended = self.testing.take_if(|(_, _, asked)| *asked <= at_ms);
        let changed = ended.is_some() || light != self.now;
        self.now = light;
        self.asked_at_ms = self.asked_at_ms.max(at_ms);
        changed.then_some(face)
    }

    /// Take what `pai-light` settled since the last look.
    fn look_at_show(&mut self, now_us: u64) -> Option<Lit> {
        let mut changed = None;
        for _ in 0..MOST_AT_ONCE {
            let Some(Ok(Some(message))) = self.show.as_mut().map(|show| show.recv(Duration::ZERO))
            else {
                break;
            };
            let Ok(show) = message.parse::<LightShow>() else {
                continue;
            };
            if message.expired || show.check().is_err() {
                continue;
            }
            self.showed_at_us = Some(now_us);
            // Said again each second: only another light, or the same one
            // asked for again, is the person asking. None since the lamp
            // started: the ring goes on with the one it has. Nor is one from
            // before a light the ring took itself, which `pai-light` missed;
            // the one still unanswered is newer, whatever its stamp says
            // after the clock was set back.
            let show_person = show.person.clone();
            if let Some((person, at)) = show.person.zip(show.person_at_ms)
                && (self.took_alone.is_none_or(|(mine, _)| at >= mine)
                    || self.unanswered.as_ref().is_some_and(|asked| asked.1 == at))
            {
                self.took_alone = None;
                if person != self.now || Some(at) != self.person_at_ms {
                    changed = self.person(person, at).or(changed);
                    self.person_at_ms = Some(at);
                }
            }
            if self.unanswered.as_ref().is_some_and(|(light, at, _)| {
                Some(*at) == show.person_at_ms && show_person.as_ref() == Some(light)
            }) {
                self.unanswered = None;
            }
            // A request it says beside a light from before that one gives way
            // to it, for as long as `pai-light` may take to read it.
            let behind = self
                .took_alone
                .is_some_and(|(_, took)| now_us.saturating_sub(took) < SHOW_LASTS_US);
            let asking = show
                .request
                .zip(show.taken_at_us)
                .filter(|(request, _)| !behind || request.claim.priority >= Priority::Person);
            // The same asker asking the same light again: said again once
            // shown, so an asker that asks twice is not left waiting (the
            // sixth on #1166).
            if let (Some((request, at)), Some(reaching)) = (&asking, self.reaching.as_mut())
                && reaching.source == request.claim.source
                && reaching.light == request.light
                && self.asking.as_ref().is_some_and(|(_, was)| was != at)
            {
                reaching.renewed = true;
            }
            self.chosen = show.chosen;
            self.hears = show.hears;
            self.asking = asking;
        }
        changed
    }

    fn look_at_voice(&mut self, now_us: u64) {
        let Some(voice) = &mut self.voice else {
            return;
        };
        let lasts_us = VoiceLevel::declaration().lifespan_ms.unwrap_or_default() * 1_000;
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = voice.recv(Duration::ZERO) else {
                break;
            };
            if let Ok(said) = message.parse::<VoiceLevel>()
                && !message.expired
                && said.check().is_ok()
            {
                self.heard = (said.level, now_us + lasts_us);
            }
        }
        // They spoke before it was known that the line is the lamp's, too: that ends in no whole ring either.
        self.went = (self.listens() || self.hearing) && (self.went || now_us < self.heard.1);
    }

    /// How loud they are who say a line of which it isn't known yet whom it is for, while the light held now shows that it
    /// hears them. Nobody saying how loud means silent.
    pub fn hears(&self, now_us: u64) -> Option<u8> {
        let (level, until_us) = self.heard;
        let its = self.sign().is_some_and(|sign| sign.what == SignWhat::Hears);
        its.then_some(if now_us < until_us { level } else { 0 })
    }

    /// Whether the light held now is the sign that the lamp listens to somebody: it was called, or a touch opened its ear.
    fn listens(&self) -> bool {
        self.sign()
            .is_some_and(|sign| matches!(sign.what, SignWhat::Called | SignWhat::Touched))
    }

    /// How loud they are, while the light held now is the sign that the lamp listens to them. None as it thinks, and for a
    /// line that may be somebody else's. Once the sign has gone with a voice, nobody saying how loud it is means that they
    /// are silent, for as long as the sign stands: their line is over, and the whole ring would light up as they fell silent.
    pub fn voice(&self, now_us: u64) -> Option<u8> {
        let (level, until_us) = self.heard;
        self.listens().then_some(())?;
        if now_us < until_us {
            return Some(level);
        }
        self.went.then_some(0)
    }

    /// Take the person's `light/command` where `pai-light` does not.
    fn look_at_commands(&mut self, now_us: u64) -> Option<Lit> {
        for _ in 0..MOST_AT_ONCE {
            let Ok(Some(message)) = self.asked.recv(Duration::ZERO) else {
                break;
            };
            let Ok(asked) = message.parse::<Light>() else {
                continue;
            };
            // The newest that is a light there is, is the one taken.
            let at = message.header.at_unix_ms;
            if lit(&asked).is_some() {
                self.unanswered = Some((asked, at, now_us));
                // A test asked for before it is passed over from here on.
                self.asked_at_ms = self.asked_at_ms.max(at);
            }
        }
        let settled = self.shown_by_light(now_us);
        if settled
            && self.unanswered.as_ref().is_some_and(|(light, at, _)| {
                // The bus stamps milliseconds: another light asked for in
                // the same one is not the one answered.
                Some(*at) == self.person_at_ms && *light == self.now
            })
        {
            self.unanswered = None;
        }
        let (light, at, _) = self.unanswered.take_if(|(_, _, read)| {
            !settled || now_us.saturating_sub(*read) >= ANSWERED_WITHIN_US
        })?;
        self.took_alone = Some((at, now_us));
        self.person_at_ms = Some(at);
        // As `pai-light` would: it ends a request below a person's.
        self.asking
            .take_if(|(request, _)| request.claim.priority < Priority::Person);
        self.person(light, at)
    }

    /// Call from the ring's loop with its clock. A light to show from now
    /// on, if another than the one shown was asked for since the last
    /// call. What is shown is said when it changes and once a second.
    pub fn tick(&mut self, now_us: u64) -> Option<Lit> {
        self.keep(now_us);
        let mut changed = None;
        let mut requested_changed = false;
        if now_us.saturating_sub(self.looked_at_us) >= LOOK_EVERY_US {
            self.looked_at_us = now_us;
            changed = self.look_at_show(now_us);
            changed = self.look_at_commands(now_us).or(changed);
            self.look_at_voice(now_us);
            for _ in 0..MOST_AT_ONCE {
                let Ok(Some(message)) = self.tests.recv(Duration::ZERO) else {
                    break;
                };
                // A test asked for more than a second ago, kept by the bus
                // for a ring that started since, is not shown.
                if message.expired || unix_ms().saturating_sub(message.header.at_unix_ms) > 1_000 {
                    continue;
                }
                // The person's request is the newer wish: a test asked at
                // or before it, in this look or a later one, is passed over.
                // The bus stamps milliseconds, so a tie goes to the person.
                if message.header.at_unix_ms <= self.asked_at_ms {
                    continue;
                }
                let Ok(test) = message.parse::<Light>() else {
                    continue;
                };
                if let Some(face) = lit(&test) {
                    self.testing = Some((
                        test,
                        now_us.saturating_add(TEST_HOLDS_US),
                        message.header.at_unix_ms,
                    ));
                    changed = Some(face);
                }
            }
        }
        if let Some((_, until, _)) = self.testing
            && now_us >= until
        {
            self.testing = None;
            changed = lit(&self.now);
        }
        let settled = self.shown_by_light(now_us);
        if let Some(clock_id) = &self.requests {
            let shown = self
                .asking
                .as_ref()
                .map(|(request, _)| request)
                .filter(|request| settled && request.claim.holds_at(clock_id, now_us));
            self.fading = shown.and_then(|request| request.fade_ms);
            self.pixels = shown.and_then(|request| request.pixels.clone());
            // Its pattern, started afresh only for a new asker, light or
            // pattern.
            let wanted = shown.and_then(|request| {
                request
                    .pattern
                    .map(|pattern| (request.claim.source.as_str(), &request.light, pattern))
            });
            let same = match (&self.moving, wanted) {
                (Some(moving), Some((source, light, pattern))) => {
                    moving.source == source && moving.light == *light && moving.pattern == pattern
                }
                (None, None) => true,
                _ => false,
            };
            if !same {
                self.moving = wanted.map(|(source, light, pattern)| Moving {
                    source: source.to_owned(),
                    light: light.clone(),
                    pattern,
                    // An act's beat runs on the head's time, also under the face of a voice that speaks.
                    since_us: pattern.in_the_beat_since(now_us),
                });
            }
            let light = shown.map(|request| &request.light);
            if light != self.requested.as_ref() {
                self.requested = light.cloned();
                requested_changed = true;
            }
            // The request on the face, unless a test is over it: a new asker
            // or a new light is reached afresh.
            let on_face = shown.filter(|_| self.testing.is_none());
            let same = match (on_face, &self.reaching) {
                (Some(request), Some(reaching)) => {
                    request.claim.source == reaching.source && request.light == reaching.light
                }
                (None, None) => true,
                _ => false,
            };
            if !same {
                self.reaching = on_face.map(|request| Reaching {
                    source: request.claim.source.clone(),
                    light: request.light.clone(),
                    drawn_since_us: None,
                    last_frame_us: None,
                    said: false,
                    renewed: false,
                });
            }
        }
        // Over a light that is out, or that somebody draws pixel by pixel, nothing of it would be seen.
        self.hearing = (self.requests.as_ref().zip(self.hears.as_ref()))
            .is_some_and(|(clock_id, claim)| settled && claim.holds_at(clock_id, now_us))
            && self.testing.is_none()
            && self.pixels.is_none()
            && self.face().on;
        // A request taken, lapsed or overruled changes the face as well, and
        // what changed is always given as the face shows it.
        if changed.is_some() || requested_changed {
            changed = lit(self.face());
        }
        let due = self
            .said_at_us
            .is_none_or(|at| now_us.saturating_sub(at) >= SAY_EVERY_US);
        if changed.is_some() || due {
            self.said_at_us = Some(now_us);
            crate::loud(
                self.shown.publish_json(now_us, &self.now),
                self.shown.topic(),
            );
        }
        changed
    }

    /// The light the ring is showing, as it says it.
    pub fn now(&self) -> &Light {
        &self.now
    }

    /// How the face's light moves, and since when (#940 item 3): the shown
    /// request's pattern, none under a self-test or for the person's light.
    pub fn pattern(&self) -> Option<(LightPattern, u64)> {
        let moving = self.moving.as_ref().filter(|_| self.testing.is_none())?;
        Some((moving.pattern, moving.since_us?))
    }

    /// How slowly the face comes into its light, in ms (#1677): the shown
    /// request's fade, as a skill's light going out when nobody is there
    /// asks it; none under a self-test, for the person's light or for a
    /// request that asks none.
    pub fn fade(&self) -> Option<u32> {
        self.fading.filter(|_| self.testing.is_none())
    }

    /// The shown request's own pixels, if it draws them itself: none under
    /// a self-test or for the person's light.
    pub fn pixels(&self) -> Option<&[[u8; 3]]> {
        self.pixels.as_deref().filter(|_| self.testing.is_none())
    }

    /// A resting frame drew the face at `drawn_at_us`, showing the lamp's
    /// own light or not: the shown request's pattern starts on the first
    /// that does, never under a self-test. A pulse from an asker whose last
    /// began within [`LightPattern::PULSE_GAP_US`] starts as already played
    /// (the first builder on #940: "something came" twice is a nag), and
    /// the minute counts from what was drawn, so a pulse a turn hid, or an
    /// outranked one, is not counted (the reviewer on #1494).
    fn start_moving(&mut self, drawn_at_us: u64, own_light: bool) {
        let Some(moving) = self
            .moving
            .as_mut()
            .filter(|moving| own_light && moving.since_us.is_none() && self.testing.is_none())
        else {
            return;
        };
        let mut since_us = drawn_at_us;
        if moving.pattern.kind == PatternKind::Pulse {
            let gap = LightPattern::PULSE_GAP_US;
            self.pulses
                .retain(|(_, at)| drawn_at_us.saturating_sub(*at) < gap);
            if self.pulses.iter().any(|(asker, _)| *asker == moving.source) {
                since_us = drawn_at_us.saturating_sub(u64::from(moving.pattern.period_ms) * 1_000);
                eprintln!(
                    "pai-light: ring: a second pulse from {} within a minute is not played",
                    moving.source
                );
            } else if self.pulses.len() < MOST_PULSES {
                self.pulses.push((moving.source.clone(), drawn_at_us));
            }
        }
        moving.since_us = Some(since_us);
    }

    /// The light a request holds on the face now, as the face's light: none
    /// under a self-test, for the person's own light, or without requests.
    pub fn held(&self) -> Option<Lit> {
        self.requested
            .as_ref()
            .filter(|_| self.testing.is_none())
            .and_then(lit)
    }

    /// Whether the lamp's own mind ([`MIND`]) turned the light down: its request holds, and is off, at the lowest level
    /// or under the person's. The speaking face covers the light, so its words are drawn dimmer
    /// ([`crate::ring_face::Face::dims_words`]). A skill's light changes no words.
    pub fn dims_words(&self) -> bool {
        (self.requested.as_ref()).is_some_and(|light| {
            // As it was chosen: what it feels may breathe up from there.
            let light = self.chosen.as_ref().unwrap_or(light);
            let mind = (self.asking.as_ref()).is_some_and(|(ask, _)| {
                [MIND, LightRequest::SAID].contains(&ask.claim.source.as_str())
            });
            let under = self.now.on && light.level < self.now.level;
            let down = !light.on || light.level == 1 || under;
            mind && down && self.testing.is_none()
        })
    }

    /// Whether the light held now is what the lamp feels ([`LightRequest::FEELING`]), or one it chose itself with that
    /// in it: the face then gives it the
    /// feeling's colour and shape ([`crate::ring_face::Face::feeling`]).
    pub fn feeling(&self) -> bool {
        let its = (self.asking.as_ref()).is_some_and(|(ask, _)| {
            self.chosen.is_some() || ask.claim.source == LightRequest::FEELING
        });
        its && self.requested.is_some() && self.testing.is_none()
    }

    /// The level of the light the lamp chose, while what it feels breathes in it ([`crate::ring_face::Face::chosen`]).
    pub fn chosen(&self) -> Option<u8> {
        let chosen = self.chosen.as_ref().filter(|_| self.feeling())?;
        Some(chosen.level)
    }

    /// Whether an act of the lamp's own draws the ring itself now, each pixel of it, as a dance does. It is there to be
    /// looked at, so the speaking face gives way to it. A light of one colour that the lamp's mind asks for is only the
    /// light it speaks over.
    pub fn performs(&self) -> bool {
        let mind = (self.asking.as_ref()).is_some_and(|(ask, _)| ask.claim.source == MIND);
        mind && self.requested.is_some() && self.pixels().is_some()
    }

    /// The sign the light held now is, if it was asked for as one, or that it hears somebody, which goes with any light
    /// but the signs that it listens or thinks.
    pub fn sign(&self) -> Option<Sign> {
        let ask = self.asking.as_ref().filter(|_| self.testing.is_none());
        let asked = (ask.zip(self.requested.as_ref()))
            .and_then(|((ask, _), light)| Sign::asked(ask, light, &self.now));
        let answers = asked.as_ref().is_some_and(|sign| {
            matches!(
                sign.what,
                SignWhat::Called | SignWhat::Touched | SignWhat::Thinks
            )
        });
        if self.hearing && !answers {
            return Some(Sign::of(SignWhat::Hears, None, SignMoves::WithVoice));
        }
        asked
    }

    /// The light given to the face now: a test's, a request's that holds,
    /// or the person's.
    pub fn face(&self) -> &Light {
        self.testing
            .as_ref()
            .map(|(test, ..)| test)
            .or(self.requested.as_ref())
            .unwrap_or(&self.now)
    }

    /// A resting frame written at `drawn_at_us`, showing the lamp's own
    /// light or not (a tap's listening face, the face closing after a turn):
    /// a request's light shown for [`REACHED_AFTER_US`] running is said
    /// reached, and again after its asker renewed it.
    fn reach(&mut self, drawn_at_us: u64, own_light: bool) {
        let Some(reaching) = self.reaching.as_mut() else {
            return;
        };
        let stalled = reaching
            .last_frame_us
            .is_some_and(|last| drawn_at_us.saturating_sub(last) > FRAMES_APART_US);
        reaching.last_frame_us = Some(drawn_at_us);
        if !own_light || stalled {
            reaching.drawn_since_us = None;
        }
        if !own_light {
            return;
        }
        let since = *reaching.drawn_since_us.get_or_insert(drawn_at_us);
        if drawn_at_us.saturating_sub(since) < REACHED_AFTER_US
            || (reaching.said && !reaching.renewed)
        {
            return;
        }
        reaching.said = true;
        reaching.renewed = false;
        if let Some(reached) = self.reached.as_mut() {
            crate::loud(
                reached.publish_json(
                    drawn_at_us,
                    &LightReached {
                        source: reaching.source.clone(),
                        light: reaching.light.clone(),
                    },
                ),
                reached.topic(),
            );
        }
    }

    /// Call when the ring wrote a resting frame, at the write's own time,
    /// with whether the face showed its own light in it
    /// ([`crate::ring_face::Face::rests_on_its_light`]). What it drew is
    /// said when it changes and once a second.
    pub fn drew(&mut self, drawn_at_us: u64, own_light: bool) {
        self.reach(drawn_at_us, own_light);
        self.start_moving(drawn_at_us, own_light);
        let light = self.face().clone();
        if self.drew.as_ref().is_some_and(|(last, at)| {
            *last == light && drawn_at_us.saturating_sub(*at) < SAY_EVERY_US
        }) {
            return;
        }
        crate::loud(
            self.drawn.publish_json(drawn_at_us, &light),
            self.drawn.topic(),
        );
        self.drew = Some((light, drawn_at_us));
    }
}

/// The ring's light with the `pai-light` it draws from, for tests: each tick
/// `pai-light` looks first, as it does within milliseconds on a lamp.
#[cfg(test)]
pub(crate) mod rig {
    use super::*;
    use pai_light::Asks;
    use std::ops::{Deref, DerefMut};

    const _: () = assert!(super::MOST_PULSES == 2 * pai_light::requests::MOST_SOURCES);

    /// The clock the claims in these tests are on.
    pub const CLOCK: &str = "boot-test";

    pub struct Rig {
        pub ring: RingLight,
        /// None once `pai-light` has stopped.
        pub asks: Option<Asks>,
    }

    impl Rig {
        pub fn on(root: &Path) -> io::Result<(Self, Lit)> {
            Self::on_keeping(root, None)
        }

        pub fn on_keeping(root: &Path, keep: Option<&Path>) -> io::Result<(Self, Lit)> {
            let (ring, begins) = ring(root, keep)?;
            let asks = Some(Asks::on(&Bus::new(root)?, CLOCK)?);
            Ok((Self { ring, asks }, begins))
        }

        pub fn tick(&mut self, now_us: u64) -> Option<Lit> {
            if let Some(asks) = &mut self.asks {
                asks.look(now_us);
            }
            self.ring.tick(now_us)
        }
    }

    /// The ring alone, taking `light/show` from whoever says it.
    pub fn ring(root: &Path, keep: Option<&Path>) -> io::Result<(RingLight, Lit)> {
        let bus = Bus::new(root)?;
        let show = bus.subscribe_typed(LightShow::TOPIC, SOURCE, LightShow::TYPE)?;
        let (ring, begins) = RingLight::reading(root, keep, Some(show))?;
        let voice = bus.subscribe_typed(VoiceLevel::TOPIC, SOURCE, VoiceLevel::TYPE)?;
        Ok((ring.with_voice(voice), begins))
    }

    impl Deref for Rig {
        type Target = RingLight;
        fn deref(&self) -> &RingLight {
            &self.ring
        }
    }

    impl DerefMut for Rig {
        fn deref_mut(&mut self) -> &mut RingLight {
            &mut self.ring
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{rig::Rig, *};
    use pai_bus::Kind;
    use pai_msgs::LightOutranked;

    /// How far these tests move the ring's clock at a time: past a look,
    /// as when a look was every 50 ms (#1806).
    const STEP_US: u64 = 50_000;

    struct Root(std::path::PathBuf);
    impl Root {
        fn new(name: &str) -> Self {
            let root = std::path::PathBuf::from(format!("/tmp/lv-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn light(on: bool, colour: &str, level: u8) -> Light {
        Light {
            on,
            colour: colour.into(),
            level,
        }
    }

    fn state(bus: &Bus) -> Option<Light> {
        bus.latest(Light::TOPICS[1])
            .unwrap()
            .map(|message| message.parse().unwrap())
    }

    /// Tick until the ring has taken a new light, for a second at most.
    fn taken(ring: &mut Rig, from_us: &mut u64) -> Option<Lit> {
        let started = std::time::Instant::now();
        while started.elapsed() < Duration::from_secs(5) {
            *from_us += STEP_US;
            if let Some(lit) = ring.tick(*from_us) {
                return Some(lit);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        None
    }

    #[test]
    fn the_light_while_muted_needs_a_ring_and_a_bus() {
        let root = Root::new("light-while-muted");
        assert!(while_muted(false, Some(&root.0), None).is_none());
        assert!(while_muted(true, None, None).is_none());
        let light = while_muted(true, Some(&root.0), None).unwrap();
        assert_eq!(light.now(), &first());
    }

    #[test]
    fn the_ring_begins_with_the_first_light_and_says_what_it_shows() {
        let root = Root::new("light-first");
        let (mut ring, begins) = Rig::on(&root.0).unwrap();
        assert_eq!(begins, Lit::first());
        assert_eq!(ring.now(), &first());
        let bus = Bus::new(&root.0).unwrap();
        // Nothing is said until its loop runs.
        assert_eq!(state(&bus), None);
        assert_eq!(ring.tick(10_000), None);
        assert_eq!(state(&bus), Some(light(true, "warm", 1)));
        // Declared as the type has it, and good for three seconds.
        let said = bus.latest(Light::TOPICS[1]).unwrap().unwrap();
        assert_eq!(said.header.source, "ring");
        assert_eq!(said.header.expires_ms, Some(3_000));
        assert_eq!(
            bus.declaration(Light::TOPICS[1]).unwrap(),
            Some(Light::declaration())
        );
    }

    /// A light asked for is taken at the ring's next pass of its loop, not
    /// at a later look: `pai-actions` answers the voice only once the
    /// ring says it shows it (#1806; looks were 50 ms apart).
    #[test]
    fn a_light_asked_for_is_taken_at_the_rings_next_pass() {
        let root = Root::new("light-pass");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut asks = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut at = 0u64;
        ring.tick(at);
        asks.publish_json(1, &light(true, "blue", 3)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "blue", 3));
        // That pass looked. The next light asked is taken one pass on.
        asks.publish_json(2, &light(true, "red", 3)).unwrap();
        assert_eq!(ring.tick(at + 2_000), Lit::of(true, "red", 3));
        assert_eq!(state(&bus), Some(light(true, "red", 3)));
    }

    #[test]
    fn a_light_asked_for_is_taken_shown_and_said_at_once() {
        let root = Root::new("light-asked");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut asks = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut at = 0u64;
        ring.tick(at);
        asks.publish_json(1, &light(true, "blue", 3)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "blue", 3));
        assert_eq!(state(&bus), Some(light(true, "blue", 3)));
        // The same again changes nothing.
        asks.publish_json(2, &light(true, "blue", 3)).unwrap();
        for _ in 0..5 {
            at += STEP_US;
            assert_eq!(ring.tick(at), None);
            std::thread::sleep(Duration::from_millis(2));
        }
        // Off keeps the colour it would be.
        asks.publish_json(3, &light(false, "blue", 3)).unwrap();
        let off = taken(&mut ring, &mut at).unwrap();
        assert!(!off.on);
        assert_eq!(state(&bus), Some(light(false, "blue", 3)));
        // Several at once: the newest is the one shown.
        for (n, colour) in ["red", "green", "pink"].into_iter().enumerate() {
            asks.publish_json(4 + n as u64, &light(true, colour, 5))
                .unwrap();
        }
        let mut last = None;
        while let Some(lit) = taken(&mut ring, &mut at) {
            last = Some(lit);
            if ring.now().colour == "pink" {
                break;
            }
        }
        assert_eq!(last, Lit::of(true, "pink", 5));
        assert_eq!(state(&bus), Some(light(true, "pink", 5)));
    }

    #[test]
    fn what_is_not_a_light_there_is_is_passed_over() {
        let root = Root::new("light-odd");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut asks = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut at = 0u64;
        ring.tick(at);
        asks.publish_json(1, &light(true, "mauve", 2)).unwrap();
        asks.publish_json(2, &light(true, "blue", 9)).unwrap();
        asks.publish_json(3, &serde_json::json!({"rgb": [0, 0, 255]}))
            .unwrap();
        for _ in 0..10 {
            at += STEP_US;
            assert_eq!(ring.tick(at), None);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(ring.now(), &first());
        // And a light there is, after them, is taken.
        asks.publish_json(4, &light(true, "cyan", 2)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "cyan", 2));
    }

    #[test]
    fn a_ring_that_starts_later_takes_up_the_light_last_asked_for() {
        let root = Root::new("light-kept");
        let bus = Bus::new(&root.0).unwrap();
        let mut asks = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        asks.publish_json(1, &light(true, "purple", 4)).unwrap();
        let (mut ring, begins) = Rig::on(&root.0).unwrap();
        assert_eq!(Some(begins), Lit::of(true, "purple", 4));
        ring.tick(1_000);
        assert_eq!(state(&bus), Some(light(true, "purple", 4)));
        drop(ring);
        // A kept request that is not a light there is: the first light.
        let other = Root::new("light-kept-odd");
        let bus = Bus::new(&other.0).unwrap();
        let mut asks = bus
            .publisher(Light::TOPICS[0], Kind::Latest, "old")
            .unwrap();
        asks.publish_json(1, &serde_json::json!({"rgb": [1, 2, 3]}))
            .unwrap();
        // A topic declared by an older program as no type at all cannot be
        // subscribed to as a light: the ring goes on without the bus.
        match Rig::on(&other.0) {
            Ok((_, begins)) => assert_eq!(begins, Lit::first()),
            Err(error) => assert!(!error.to_string().is_empty()),
        }
    }

    #[test]
    fn what_it_shows_is_said_again_every_second_and_not_more_often() {
        let root = Root::new("light-said");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut hears = bus
            .subscribe_typed(Light::TOPICS[1], "test", Light::TYPE)
            .unwrap();
        // Three seconds of the ring's loop, a tick every 2 ms.
        for tick in 0..1_500u64 {
            ring.tick(tick * 2_000);
        }
        let mut said = 0;
        while hears.recv(Duration::from_millis(50)).unwrap().is_some() {
            said += 1;
        }
        assert_eq!(said, 3);
    }

    #[test]
    fn a_test_colour_is_shown_for_a_while_and_never_touches_the_persons_light() {
        let root = Root::new("light-test");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut asks = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut tests = bus
            .publisher_declared(TEST_TOPIC, &Light::declaration(), "selftest")
            .unwrap();
        let mut at = 0u64;
        ring.tick(at);
        asks.publish_json(1, &light(true, "blue", 2)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "blue", 2));
        // Asked in a later millisecond: a test in the same one as the
        // person's request ties, and the person wins a tie.
        std::thread::sleep(Duration::from_millis(2));
        tests.publish_json(1, &light(true, "red", 3)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "red", 3));
        assert_eq!(ring.face(), &light(true, "red", 3));
        // The person's light is still what is said, and still what is asked.
        assert_eq!(state(&bus), Some(light(true, "blue", 2)));
        let asked: Light = bus
            .latest(Light::TOPICS[0])
            .unwrap()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(asked, light(true, "blue", 2));
        // After its hold, the person's light again.
        at += TEST_HOLDS_US;
        assert_eq!(ring.tick(at), Lit::of(true, "blue", 2));
        assert_eq!(ring.face(), &light(true, "blue", 2));
    }

    #[test]
    fn the_persons_request_ends_a_test_at_once_even_for_the_light_already_asked() {
        let root = Root::new("light-test-ends");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut asks = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut tests = bus
            .publisher_declared(TEST_TOPIC, &Light::declaration(), "selftest")
            .unwrap();
        let mut at = 0u64;
        ring.tick(at);
        tests.publish_json(1, &light(true, "green", 3)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "green", 3));
        // The light the ring already had: it still ends the test.
        asks.publish_json(1, &first()).unwrap();
        assert_eq!(taken(&mut ring, &mut at), lit(&first()));
        assert_eq!(ring.face(), &first());
        asks.publish_json(2, &light(false, "pink", 5)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(false, "pink", 5));
        assert_eq!(ring.face(), &light(false, "pink", 5));
    }

    #[test]
    fn what_is_drawn_is_said_only_when_drawn_on_change_and_every_second() {
        let root = Root::new("light-drawn");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut hears = bus
            .subscribe_typed(DRAWN_TOPIC, "test", Light::TYPE)
            .unwrap();
        // Ticks with no write: nothing drawn is said.
        for tick in 0..100u64 {
            ring.tick(tick * 2_000);
        }
        assert!(hears.recv(Duration::from_millis(50)).unwrap().is_none());
        // Writes every 25 ms for two seconds: said twice, the same light.
        for n in 0..80u64 {
            ring.drew(1_000_000 + n * 25_000, true);
        }
        let mut said = Vec::new();
        while let Some(message) = hears.recv(Duration::from_millis(50)).unwrap() {
            said.push((message.header.at_us, message.parse::<Light>().unwrap()));
        }
        assert_eq!(said.len(), 2, "{said:?}");
        assert_eq!(said[0], (1_000_000, first()));
        // A changed light is said at its first write.
        let mut tests = bus
            .publisher_declared(TEST_TOPIC, &Light::declaration(), "selftest")
            .unwrap();
        tests.publish_json(1, &light(true, "cyan", 4)).unwrap();
        let mut at = 3_000_000;
        taken(&mut ring, &mut at).unwrap();
        ring.drew(3_100_000, true);
        let message = hears.recv(Duration::from_millis(200)).unwrap().unwrap();
        assert_eq!(message.parse::<Light>().unwrap(), light(true, "cyan", 4));
    }

    #[test]
    fn a_test_older_than_the_persons_request_in_the_same_look_is_passed_over() {
        let root = Root::new("light-test-order");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut asks = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut tests = bus
            .publisher_declared(TEST_TOPIC, &Light::declaration(), "selftest")
            .unwrap();
        let mut at = 0u64;
        ring.tick(at);
        // Both before one look: the test first, the person 27 ms later.
        tests.publish_json(1, &light(true, "red", 3)).unwrap();
        std::thread::sleep(Duration::from_millis(27));
        asks.publish_json(1, &light(false, "blue", 5)).unwrap();
        std::thread::sleep(Duration::from_millis(5));
        at += STEP_US;
        assert_eq!(ring.tick(at), Lit::of(false, "blue", 5));
        assert_eq!(ring.face(), &light(false, "blue", 5));
        // And it stays the person's: the test is not taken later either.
        for _ in 0..5 {
            at += STEP_US;
            ring.tick(at);
        }
        assert_eq!(ring.face(), &light(false, "blue", 5));
        // The same, with the person asking for the light already set.
        tests.publish_json(2, &light(true, "green", 3)).unwrap();
        std::thread::sleep(Duration::from_millis(5));
        asks.publish_json(2, &light(false, "blue", 5)).unwrap();
        std::thread::sleep(Duration::from_millis(5));
        at += STEP_US;
        ring.tick(at);
        assert_eq!(ring.face(), &light(false, "blue", 5));
        // A test asked after the person's request is still shown.
        std::thread::sleep(Duration::from_millis(5));
        tests.publish_json(3, &light(true, "cyan", 2)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "cyan", 2));
    }

    fn request(
        source: &str,
        priority: pai_msgs::Priority,
        until_us: u64,
        colour: &str,
    ) -> LightRequest {
        LightRequest {
            claim: pai_msgs::Claim {
                source: source.into(),
                priority,
                clock_id: "boot-test".into(),
                until_us,
            },
            light: light(true, colour, 4),
            pattern: None,
            fade_ms: None,
            pixels: None,
            drawn: None,
            id: None,
            cause: None,
            gone: None,
        }
    }

    #[test]
    fn the_switch_is_one_flag_taken_off_the_ring_workers_flags() {
        assert_eq!(requests_arguments(Some("on")), ["--light-requests"]);
        assert!(requests_arguments(Some("1")).is_empty());
        assert!(requests_arguments(None).is_empty());
        let flags = ["--light-requests".to_owned(), "--x".to_owned()];
        assert_eq!(take(&flags), (true, &flags[1..]));
        assert_eq!(take(&flags[1..]), (false, &flags[1..]));
    }

    /// The reviewer on #993: off unless switched on. A ring without
    /// `take_requests` takes no `light/request` at all: the same glow that a
    /// switched-on ring shows leaves this one on the person's light, and
    /// says nothing on `light/outranked` either, though the person's light
    /// is what it shows (the reviewer on #1466).
    #[test]
    fn without_the_switch_a_light_request_changes_nothing() {
        let root = Root::new("light-request-off");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut outranked = bus.subscribe(LightOutranked::TOPIC, "skills").unwrap();
        let mut asks = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut glows = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        let mut at = 0u64;
        ring.tick(at);
        asks.publish_json(1, &light(true, "blue", 2)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "blue", 2));
        let glow = request(
            "skill:welcome",
            pai_msgs::Priority::Skill,
            at + 10_000_000,
            "green",
        );
        glows.publish_json(1, &glow).unwrap();
        for _ in 0..10 {
            at += STEP_US;
            assert_eq!(ring.tick(at), None);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(ring.face(), &light(true, "blue", 2));
        assert!(
            outranked.recv(Duration::ZERO).unwrap().is_none(),
            "nothing said on light/outranked without the switch"
        );
    }

    /// #940: a skill's glow is shown over the person's light while its
    /// claim holds, and the person's light comes back by itself when it
    /// lapses; `light/state` says the person's light all along.
    #[test]
    fn a_light_asked_for_that_lapses_is_shown_and_gives_the_persons_light_back() {
        let root = Root::new("light-request");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        ring.take_requests(&root.0, "boot-test").unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut asks = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut glows = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        let mut at = 0u64;
        ring.tick(at);
        asks.publish_json(1, &light(true, "blue", 2)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "blue", 2));
        // The person's own light is held by no skill (El on #1722).
        assert_eq!(ring.held(), None);
        std::thread::sleep(Duration::from_millis(2));
        let until = at + 10_000_000;
        glows
            .publish_json(
                1,
                &request("skill:welcome", pai_msgs::Priority::Skill, until, "green"),
            )
            .unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "green", 4));
        assert_eq!(ring.face(), &light(true, "green", 4));
        assert_eq!(ring.held(), Lit::of(true, "green", 4));
        assert_eq!(state(&bus), Some(light(true, "blue", 2)));
        // From another boot, it is not shown.
        let mut other = request("skill:other", pai_msgs::Priority::Safety, until, "red");
        other.claim.clock_id = "boot-two".into();
        glows.publish_json(2, &other).unwrap();
        for _ in 0..5 {
            at += STEP_US;
            assert_eq!(ring.tick(at), None);
            std::thread::sleep(Duration::from_millis(2));
        }
        // Its time passes: the person's light again, with no one asking.
        assert_eq!(ring.tick(until), Lit::of(true, "blue", 2));
        assert_eq!(ring.face(), &light(true, "blue", 2));
        assert_eq!(ring.held(), None, "given back");
    }

    /// The light goes with a voice only in the sign that the lamp listens to it, and stays down as they fall silent until that
    /// sign ends.
    #[test]
    fn only_the_sign_of_a_call_or_a_touch_goes_with_the_voice() {
        use pai_msgs::ActRequest;
        for (cause, goes) in [
            (None, false),
            (Some(ActRequest::CALLED), true),
            (Some(ActRequest::TOUCHED), true),
            (Some(ActRequest::THINKS), false),
            (Some(ActRequest::NOTICED), false),
        ] {
            let root = Root::new(&format!("v-{}", cause.unwrap_or("none")));
            let (mut ring, _) = Rig::on(&root.0).unwrap();
            ring.take_requests(&root.0, "boot-test").unwrap();
            let bus = Bus::new(&root.0).unwrap();
            let mut asks = bus
                .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "act")
                .unwrap();
            let mut levels = bus
                .publisher_declared(VoiceLevel::TOPIC, &VoiceLevel::declaration(), "hear")
                .unwrap();
            let mut at = 0u64;
            ring.tick(at);
            // The source of a call itself is taken from `pai-act` alone.
            let source = format!("expression-its-{}", cause.unwrap_or("glow"));
            let priority = pai_msgs::Priority::Conversation;
            let mut ask = request(&source, priority, 10_000_000, "green");
            (ask.id, ask.cause) = (Some("l-1".into()), cause.map(str::to_owned));
            asks.publish_json(1, &ask).unwrap();
            let shown = taken(&mut ring, &mut at);
            assert_eq!(shown, Lit::of(true, "green", 4), "{cause:?}");
            assert_eq!(ring.voice(at), None, "{cause:?}: nobody speaks");
            let said = VoiceLevel {
                level: 90,
                clock_id: "boot-test".into(),
                at_us: 1,
            };
            levels.publish_json(1, &said).unwrap();
            std::thread::sleep(Duration::from_millis(5));
            at += STEP_US;
            ring.tick(at);
            assert_eq!(ring.voice(at), goes.then_some(90), "{cause:?}");
            // Their line is over: silent, and no whole ring, for as long as the sign stands.
            at += 250_000;
            assert_eq!(ring.voice(at), goes.then_some(0), "{cause:?}: silent now");
            ring.tick(at);
            assert_eq!(ring.voice(at), goes.then_some(0), "{cause:?}: still");
            // Another sign is another beginning.
            let mut next = request(&source, priority, 10_000_000, "blue");
            (next.id, next.cause) = (Some("l-2".into()), Some(ActRequest::THINKS.to_owned()));
            asks.publish_json(1, &next).unwrap();
            assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "blue", 4));
            ring.tick(at + STEP_US);
            assert_eq!(ring.voice(at + STEP_US), None, "{cause:?}: it thinks");
        }
    }

    /// Resting frames at the ring's 25 ms pace from `at` for `for_us`,
    /// showing the lamp's own light or not, and each light said reached,
    /// with when.
    fn rested_for(
        ring: &mut Rig,
        reached: &mut pai_bus::Subscriber,
        at: &mut u64,
        for_us: u64,
        own_light: bool,
    ) -> Vec<(u64, LightReached)> {
        let until = *at + for_us;
        let mut said = Vec::new();
        while *at < until {
            ring.drew(*at, own_light);
            while let Some(message) = reached.recv(Duration::ZERO).unwrap() {
                said.push((*at, message.parse().unwrap()));
            }
            *at += 25_000;
        }
        said
    }

    /// Ticks enough for whatever was published to be read.
    fn looked(ring: &mut Rig, at: &mut u64) {
        for _ in 0..5 {
            *at += STEP_US;
            ring.tick(*at);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// #1146: a request's light shown on resting frames for 350 ms running
    /// is said reached, naming its asker, so a skill can wait for its
    /// light. Not before a frame shows it, not on a frame whose face is
    /// another (a tap's), counted again after a stall, said again when its
    /// asker renews it, afresh for a new light or after a self-test over it,
    /// and never for a light the person's own ended first.
    #[test]
    fn a_requests_light_shown_long_enough_is_said_reached() {
        let root = Root::new("light-reached");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        ring.take_requests(&root.0, "boot-test").unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut reached = bus.subscribe(LightReached::TOPIC, "test").unwrap();
        let mut asks = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut tests = bus
            .publisher_declared(TEST_TOPIC, &Light::declaration(), "test")
            .unwrap();
        let mut glows = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        let mut at = 0u64;
        ring.tick(at);
        let white = |level: u8| {
            let mut asked = request(
                "skill:desk-tutor",
                pai_msgs::Priority::Skill,
                25_000_000,
                "white",
            );
            asked.light.level = level;
            asked
        };
        let white_5 = LightReached {
            source: "skill:desk-tutor".into(),
            light: light(true, "white", 5),
        };
        glows.publish_json(1, &white(5)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "white", 5));
        // Taken, but with no frame drawn nothing is said, however long; nor
        // while a tap's listening face is over it.
        at += 2_000_000;
        ring.tick(at);
        assert!(reached.recv(Duration::ZERO).unwrap().is_none());
        assert!(rested_for(&mut ring, &mut reached, &mut at, 1_000_000, false).is_empty());
        // Shown for 200 ms, a 150 ms stall, then the count begins again.
        assert!(rested_for(&mut ring, &mut reached, &mut at, 200_000, true).is_empty());
        at += 150_000;
        let again = at;
        let said = rested_for(&mut ring, &mut reached, &mut at, 1_000_000, true);
        assert_eq!(said, [(again + REACHED_AFTER_US, white_5.clone())]);
        // Renewed, the same light: said again at the next frame, once.
        glows.publish_json(2, &white(5)).unwrap();
        looked(&mut ring, &mut at);
        let said = rested_for(&mut ring, &mut reached, &mut at, 1_000_000, true);
        assert_eq!(said.len(), 1, "{said:?}");
        assert_eq!(said[0].1, white_5);
        // A new light from the same asker, a dim: reached afresh.
        glows.publish_json(3, &white(2)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "white", 2));
        let said = rested_for(&mut ring, &mut reached, &mut at, 1_000_000, true);
        assert_eq!(said.len(), 1);
        assert_eq!(said[0].1.light, light(true, "white", 2));
        // A self-test's colour over it: nothing while it shows, and the
        // request's light, back after it, is reached afresh.
        tests.publish_json(1, &light(true, "cyan", 2)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "cyan", 2));
        assert!(rested_for(&mut ring, &mut reached, &mut at, 1_000_000, true).is_empty());
        at += TEST_HOLDS_US;
        assert_eq!(ring.tick(at), Lit::of(true, "white", 2));
        let said = rested_for(&mut ring, &mut reached, &mut at, 1_000_000, true);
        assert_eq!(said.len(), 1);
        // A new light, then the person's own before it is reached: never.
        glows.publish_json(4, &white(4)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "white", 4));
        assert!(rested_for(&mut ring, &mut reached, &mut at, 100_000, true).is_empty());
        std::thread::sleep(Duration::from_millis(2));
        asks.publish_json(1, &light(true, "blue", 3)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "blue", 3));
        assert!(rested_for(&mut ring, &mut reached, &mut at, 1_000_000, true).is_empty());
    }

    /// A request that lapses before it is shown long enough is never said
    /// reached.
    #[test]
    fn a_request_that_lapses_first_is_never_said_reached() {
        let root = Root::new("light-reached-lapse");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        ring.take_requests(&root.0, "boot-test").unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut reached = bus.subscribe(LightReached::TOPIC, "test").unwrap();
        let mut glows = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        let mut at = 0u64;
        ring.tick(at);
        let until = at + 600_000;
        glows
            .publish_json(
                1,
                &request("skill:brief", pai_msgs::Priority::Skill, until, "green"),
            )
            .unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "green", 4));
        // Shown for 200 ms, then it lapses: the person's light again.
        assert!(rested_for(&mut ring, &mut reached, &mut at, 200_000, true).is_empty());
        at = at.max(until);
        assert!(ring.tick(at).is_some());
        assert!(rested_for(&mut ring, &mut reached, &mut at, 1_000_000, true).is_empty());
    }

    /// The person comes first: their own light ends a skill's glow, which
    /// stays ended while the skill renews it.
    #[test]
    fn the_persons_light_ends_a_skills_glow_and_its_renewals() {
        let root = Root::new("light-request-person");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        ring.take_requests(&root.0, "boot-test").unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut asks = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut glows = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        let mut at = 0u64;
        ring.tick(at);
        let glow = |at: u64| {
            request(
                "skill:focus",
                pai_msgs::Priority::Skill,
                at + 5_000_000,
                "purple",
            )
        };
        glows.publish_json(1, &glow(at)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "purple", 4));
        std::thread::sleep(Duration::from_millis(2));
        asks.publish_json(1, &light(true, "white", 5)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "white", 5));
        std::thread::sleep(Duration::from_millis(2));
        glows.publish_json(2, &glow(at)).unwrap();
        for _ in 0..5 {
            at += STEP_US;
            assert_eq!(ring.tick(at), None);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(ring.face(), &light(true, "white", 5));
    }

    /// #1677: the shown request's fade goes to the face while it is shown,
    /// never under a self-test, and none once it is given back; a fade out
    /// of bounds is not a request the ring takes.
    #[test]
    fn a_requests_fade_goes_to_the_face_while_it_is_shown() {
        let root = Root::new("light-fade");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        ring.take_requests(&root.0, "boot-test").unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut glows = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        let mut tests = bus
            .publisher_declared(TEST_TOPIC, &Light::declaration(), "selftest")
            .unwrap();
        let skill = pai_msgs::Priority::Skill;
        let out = |until_us, fade_ms| {
            let mut asked = request("skill:light-out", skill, until_us, "warm");
            asked.light.on = false;
            asked.fade_ms = fade_ms;
            asked
        };
        let mut at = 0u64;
        ring.tick(at);
        assert_eq!(ring.fade(), None, "the person's light");
        glows
            .publish_json(1, &out(20_000_000, Some(30_000)))
            .unwrap();
        looked(&mut ring, &mut at);
        assert_eq!(ring.face(), &light(false, "warm", 4));
        assert_eq!(ring.fade(), Some(30_000));
        // A self-test over it is drawn as ever, and the fade comes back after.
        tests.publish_json(2, &light(true, "red", 2)).unwrap();
        looked(&mut ring, &mut at);
        assert_eq!(ring.fade(), None);
        at += TEST_HOLDS_US;
        looked(&mut ring, &mut at);
        assert_eq!(ring.fade(), Some(30_000));
        // Given back: the person's light, at the face's own ease.
        glows.publish_json(3, &out(0, Some(30_000))).unwrap();
        looked(&mut ring, &mut at);
        assert_eq!(ring.face(), &first());
        assert_eq!(ring.fade(), None);
        // Past a minute it is not a fade: the request is passed over.
        glows
            .publish_json(4, &out(at + 20_000_000, Some(60_001)))
            .unwrap();
        looked(&mut ring, &mut at);
        assert_eq!((ring.face(), ring.fade()), (&first(), None));
    }

    /// #940 item 3: the shown request's pattern goes to the face from the
    /// first resting frame that draws it; a renewal keeps that, a self-test
    /// hides it, and a second pulse from the same asker within a minute of
    /// one drawn is drawn as already played (the first builder on #940). A
    /// pulse no frame drew (a turn's face over it) is not counted (the
    /// reviewer on #1494).
    #[test]
    fn a_requests_pattern_moves_from_its_first_draw_and_pulses_once_a_minute() {
        let root = Root::new("light-pattern");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        ring.take_requests(&root.0, "boot-test").unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut glows = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        let mut tests = bus
            .publisher_declared(TEST_TOPIC, &Light::declaration(), "selftest")
            .unwrap();
        let skill = pai_msgs::Priority::Skill;
        let with = |source: &str, until_us, kind, period_ms| {
            let mut asked = request(source, skill, until_us, "green");
            asked.pattern = Some(LightPattern {
                kind,
                period_ms,
                low: 1,
                beat_ms: None,
                high_us: None,
            });
            asked
        };
        let mut at = 0u64;
        ring.tick(at);
        assert_eq!(ring.pattern(), None, "the person's light is steady");
        let breath = with("skill:calm", 20_000_000, PatternKind::Breathe, 6_000);
        glows.publish_json(1, &breath).unwrap();
        looked(&mut ring, &mut at);
        assert_eq!(ring.pattern(), None, "not drawn yet");
        ring.drew(at, false);
        assert_eq!(ring.pattern(), None, "a turn's face drew over it");
        ring.drew(at, true);
        let (pattern, since) = ring.pattern().unwrap();
        assert_eq!((pattern.kind, since), (PatternKind::Breathe, at));
        // A renewal keeps when it began.
        glows.publish_json(2, &breath).unwrap();
        looked(&mut ring, &mut at);
        ring.drew(at, true);
        assert_eq!(ring.pattern().unwrap().1, since);
        // A self-test over it is steady, and the breath goes on after it.
        tests.publish_json(3, &light(true, "red", 2)).unwrap();
        looked(&mut ring, &mut at);
        ring.drew(at, true);
        assert_eq!(ring.pattern(), None);
        at += TEST_HOLDS_US;
        looked(&mut ring, &mut at);
        assert_eq!(ring.pattern().unwrap().1, since);
        // With an act's beat it goes from when it was asked, whatever face is over it: the head moves already.
        let mut with_an_act = breath.clone();
        with_an_act.pattern.as_mut().unwrap().beat_ms = Some(1_200);
        glows.publish_json(4, &with_an_act).unwrap();
        looked(&mut ring, &mut at);
        ring.drew(at, false);
        let (pattern, since) = ring.pattern().expect("under a voice too");
        assert_eq!(pattern.beat_ms, Some(1_200));
        looked(&mut ring, &mut at);
        ring.drew(at, true);
        assert_eq!(ring.pattern().unwrap().1, since, "and goes on at rest");
        // And where it says when the head is high, half a beat before each such moment it is at its lowest.
        let high_us = at + 5_000_000;
        with_an_act.pattern.as_mut().unwrap().high_us = Some(high_us);
        glows.publish_json(4, &with_an_act).unwrap();
        looked(&mut ring, &mut at);
        let since = ring.pattern().unwrap().1;
        assert_eq!((high_us - since) % 1_200_000, 600_000);
        assert!(since <= at && at - since < 1_200_000, "{since} {at}");
        // Given back: steady again.
        glows
            .publish_json(4, &with("skill:calm", 0, PatternKind::Breathe, 6_000))
            .unwrap();
        looked(&mut ring, &mut at);
        assert_eq!(ring.pattern(), None);
        // A pulse plays from its first draw; the same skill's next within a
        // minute is drawn as played, another skill's is not.
        let pulse = |source: &str, at: u64| with(source, at + 5_000_000, PatternKind::Pulse, 4_000);
        // Asked, looked at, and drawn by a resting frame of the lamp's own
        // light or another face: how long ago its pulse began, if it did.
        let mut shown = |ring: &mut Rig, at: &mut u64, number, source: &str, own| {
            // Ticked first, as the ring always is: what lapsed is gone.
            looked(ring, at);
            glows.publish_json(number, &pulse(source, *at)).unwrap();
            looked(ring, at);
            ring.drew(*at, own);
            ring.pattern().map(|(_, since)| *at - since)
        };
        assert_eq!(shown(&mut ring, &mut at, 5, "skill:news", true), Some(0));
        at += 10_000_000;
        assert_eq!(
            shown(&mut ring, &mut at, 6, "skill:news", true),
            Some(4_000_000),
            "within the minute: played already"
        );
        at += 10_000_000;
        assert_eq!(shown(&mut ring, &mut at, 7, "skill:mail", true), Some(0));
        at += LightPattern::PULSE_GAP_US;
        assert_eq!(
            shown(&mut ring, &mut at, 8, "skill:news", true),
            Some(0),
            "a minute on, it plays"
        );
        // A pulse only a turn's face drew is not counted: the next plays.
        at += 10_000_000;
        assert_eq!(shown(&mut ring, &mut at, 9, "skill:quiet", false), None);
        at += 10_000_000;
        assert_eq!(shown(&mut ring, &mut at, 10, "skill:quiet", true), Some(0));
    }

    /// #940: two skills ask for the light at once. The newer is shown and
    /// the other is told on `light/outranked` what is over it, once, and
    /// again after its renewal; it is shown by itself once the winner's
    /// lease ends, and under the person's light it is told it is theirs.
    #[test]
    fn a_skill_whose_light_is_not_shown_is_told_what_is_over_it() {
        let root = Root::new("light-outranked");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        ring.take_requests(&root.0, "boot-test").unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut outranked = bus.subscribe(LightOutranked::TOPIC, "skills").unwrap();
        let mut asks = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut glows = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        let told = |outranked: &mut pai_bus::Subscriber| {
            let mut said = Vec::new();
            while let Some(message) = outranked.recv(Duration::ZERO).unwrap() {
                let told: LightOutranked = message.parse().unwrap();
                said.push(format!("{} by {}", told.source, told.by));
            }
            said
        };
        let mut at = 0u64;
        ring.tick(at);
        let skill = pai_msgs::Priority::Skill;
        let tutor = request("skill:tutor", skill, 10_000_000, "white");
        glows.publish_json(1, &tutor).unwrap();
        looked(&mut ring, &mut at);
        assert!(told(&mut outranked).is_empty(), "alone, it is shown");
        glows
            .publish_json(2, &request("skill:stretch", skill, 1_500_000, "green"))
            .unwrap();
        looked(&mut ring, &mut at);
        assert_eq!(ring.face(), &light(true, "green", 4));
        assert_eq!(told(&mut outranked), ["skill:tutor by skill:stretch"]);
        looked(&mut ring, &mut at);
        assert!(told(&mut outranked).is_empty(), "said once");
        // Its renewal is told again, and the newer still shown.
        glows.publish_json(3, &tutor).unwrap();
        looked(&mut ring, &mut at);
        assert_eq!(ring.face(), &light(true, "green", 4));
        assert_eq!(told(&mut outranked), ["skill:tutor by skill:stretch"]);
        // The winner's lease ends: the loser is shown by itself, told
        // nothing.
        at = 1_500_000;
        looked(&mut ring, &mut at);
        assert_eq!(ring.face(), &light(true, "white", 4));
        assert!(told(&mut outranked).is_empty());
        asks.publish_json(4, &light(true, "blue", 2)).unwrap();
        looked(&mut ring, &mut at);
        assert_eq!(ring.face(), &light(true, "blue", 2));
        assert_eq!(told(&mut outranked), ["skill:tutor by person"]);
    }

    /// The ring's own socket on `topic`, for a datagram made by hand.
    fn sockets(root: &Path, topic: &str) -> Vec<std::path::PathBuf> {
        std::fs::read_dir(root.join(topic).join("subs"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|kind| kind == "sock"))
            .collect()
    }

    /// A person's light from `actions`, stamped `at_unix_ms` by its wall
    /// clock whatever the time is.
    fn person_at(root: &Path, seq: u64, at_unix_ms: u64, colour: &str) {
        let mut bytes = serde_json::to_vec(&serde_json::json!({
            "topic": Light::TOPICS[0], "kind": "latest", "enc": "json", "type": Light::TYPE,
            "source": "actions", "boot": "0123456789abcdef", "seq": seq,
            "at_us": seq, "at_unix_ms": at_unix_ms
        }))
        .unwrap();
        bytes.push(b'\n');
        bytes.extend(serde_json::to_vec(&light(true, colour, 2)).unwrap());
        // To `pai-light` and the ring both, as the bus sends it.
        let socket = std::os::unix::net::UnixDatagram::unbound().unwrap();
        for reader in sockets(root, Light::TOPICS[0]) {
            socket.send_to(&bytes, reader).unwrap();
        }
    }

    /// The reviewer on #993 (11:35): the wall clock set back. A person's
    /// light stamped earlier than one before it is still the person asking,
    /// and a request sent after it in a later look is not held off by the
    /// older, later-stamped light.
    #[test]
    fn a_clock_set_back_neither_hides_the_persons_light_nor_holds_a_glow_off() {
        let root = Root::new("light-request-clock");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        ring.take_requests(&root.0, "boot-test").unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut glows = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        let mut at = 0u64;
        ring.tick(at);
        let now_ms = unix_ms();
        // Before the clock went back: a light stamped an hour ahead.
        person_at(&root.0, 1, now_ms + 3_600_000, "blue");
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "blue", 2));
        // A glow asked after it, in a later look, with today's earlier stamp.
        let glow = |at: u64| {
            request(
                "skill:focus",
                pai_msgs::Priority::Skill,
                at + 5_000_000,
                "purple",
            )
        };
        glows.publish_json(1, &glow(at)).unwrap();
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "purple", 4));
        // The clock is back: the person's next light is stamped earlier
        // than the first, and still ends the glow.
        person_at(&root.0, 2, now_ms, "white");
        assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "white", 2));
        glows.publish_json(2, &glow(at)).unwrap();
        for _ in 0..5 {
            at += STEP_US;
            assert_eq!(ring.tick(at), None);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(ring.face(), &light(true, "white", 2));
    }

    fn kept(path: &Path) -> Option<Light> {
        serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
    }

    /// The first builder on #1464: with `PAI_LIGHT_KEEP=on` a lamp set blue
    /// at level 3 wakes up blue at level 3. The bus's value, a light asked
    /// for since, comes before the kept one; a kept file that is not a light
    /// is passed over; a burst of changes writes at most once a second and
    /// never loses the last; only the person's light is kept.
    #[test]
    fn the_persons_light_is_kept_across_a_restart_when_switched_on() {
        let disk = Root::new("light-keep-disk");
        let path = disk.0.join("person.json");
        let blue = light(true, "blue", 3);
        let mut at = 0u64;
        {
            let root = Root::new("light-keep-1");
            let (mut ring, begins) = Rig::on_keeping(&root.0, Some(&path)).unwrap();
            assert_eq!(begins, Lit::first());
            let bus = Bus::new(&root.0).unwrap();
            let mut asks = bus
                .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
                .unwrap();
            let mut tests = bus
                .publisher_declared(TEST_TOPIC, &Light::declaration(), "selftest")
                .unwrap();
            asks.publish_json(1, &light(true, "red", 5)).unwrap();
            assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "red", 5));
            // The first tick wrote the first light; red waits its second.
            assert_eq!(kept(&path), Some(first()));
            std::thread::sleep(Duration::from_millis(2));
            asks.publish_json(2, &blue).unwrap();
            assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "blue", 3));
            ring.tick(at + 1);
            assert_eq!(kept(&path), Some(first()));
            // A second on, the last of the burst is written, not red.
            at += KEEP_EVERY_US;
            ring.tick(at);
            assert_eq!(kept(&path), Some(blue.clone()));
            // A self-test's colour is shown, never kept.
            std::thread::sleep(Duration::from_millis(2));
            tests.publish_json(3, &light(true, "green", 5)).unwrap();
            assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "green", 5));
            at += KEEP_EVERY_US;
            ring.tick(at);
            assert_eq!(kept(&path), Some(blue.clone()));
        }
        // A restart: the bus is empty, the kept light is begun with, and
        // said on `light/state` as the person's.
        let root = Root::new("light-keep-2");
        let (mut ring, begins) = Rig::on_keeping(&root.0, Some(&path)).unwrap();
        assert_eq!(begins, Lit::of(true, "blue", 3).unwrap());
        assert_eq!(ring.now(), &blue);
        ring.tick(at + STEP_US);
        assert_eq!(state(&Bus::new(&root.0).unwrap()), Some(blue.clone()));
        // Switched off, nothing on disk is read.
        let off = Root::new("light-keep-off");
        assert_eq!(Rig::on(&off.0).unwrap().1, Lit::first());
        // A light the bus keeps comes first, and is then written.
        let asked = Root::new("light-keep-bus");
        Bus::new(&asked.0)
            .unwrap()
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap()
            .publish_json(1, &light(true, "purple", 2))
            .unwrap();
        let (mut ring, begins) = Rig::on_keeping(&asked.0, Some(&path)).unwrap();
        assert_eq!(begins, Lit::of(true, "purple", 2).unwrap());
        ring.tick(1);
        assert_eq!(kept(&path), Some(light(true, "purple", 2)));
        // Not a light there is: the first.
        for text in ["nonsense", r#"{"on":true,"colour":"violet","level":3}"#] {
            std::fs::write(&path, text).unwrap();
            let root = Root::new("light-keep-bad");
            assert_eq!(
                Rig::on_keeping(&root.0, Some(&path)).unwrap().1,
                Lit::first()
            );
        }
    }

    #[test]
    fn the_keep_switch_is_off_unless_on_and_its_flag_is_taken() {
        assert!(keep_arguments(None).is_empty());
        assert!(keep_arguments(Some("off")).is_empty());
        let on = keep_arguments(Some("on"));
        assert_eq!(on, ["--light-keep", KEEP_PATH]);
        let rest = ["--other".to_owned()];
        let flags: Vec<String> = on.iter().cloned().chain(rest.clone()).collect();
        assert_eq!(take_keep(&flags), (Some(Path::new(KEEP_PATH)), &rest[..]));
        assert_eq!(take_keep(&rest), (None, &rest[..]));
    }

    /// The summed channels of a frame.
    fn brightness(frame: &[pai_ring::Rgb; pai_ring::PIXEL_COUNT]) -> u32 {
        frame
            .iter()
            .map(|pixel| u32::from(pixel.red) + u32::from(pixel.green) + u32::from(pixel.blue))
            .sum()
    }

    /// The mean of a face resting steady in warm at `level`, at the
    /// product's ceiling (24), after it has eased in.
    fn steady_warm(level: u8) -> u32 {
        let mut face = crate::ring_face::Face::new();
        face.light(Lit::of(true, "warm", level).unwrap());
        let frames: Vec<u32> = (0..800u64)
            .map(|frame| {
                brightness(&face.render(crate::ring_face::Mood::Resting, 0, frame * 25_000, 24))
            })
            .collect();
        frames[200..].iter().sum::<u32>() / 600
    }

    /// Row 7 on lamp-06c1 (#1672): the person's light was warm 3, and the
    /// evening glow it resolved to is warm 3 breathing down to 2 every 10 s
    /// for 20 s. Through the ring's own loop at its 25 ms resting pace and
    /// the product's ceiling, the face swings from about level 2's glow to
    /// about level 3's: the breath is drawn, a level deep.
    #[test]
    fn the_evening_glow_over_a_warm_three_breathes_down_to_level_two_and_back() {
        let root = Root::new("light-evening");
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        ring.take_requests(&root.0, "boot-test").unwrap();
        let bus = Bus::new(&root.0).unwrap();
        let mut asks = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut glows = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        let mut face = crate::ring_face::Face::new();
        let mut at = 0u64;
        ring.tick(at);
        asks.publish_json(1, &light(true, "warm", 3)).unwrap();
        face.light(taken(&mut ring, &mut at).unwrap());
        let mut evening = request(
            "skill:bedtime-morning",
            pai_msgs::Priority::Skill,
            at + 30_000_000,
            "warm",
        );
        evening.light.level = 3;
        evening.pattern = Some(LightPattern {
            kind: PatternKind::Breathe,
            period_ms: 10_000,
            low: 2,
            beat_ms: None,
            high_us: None,
        });
        glows.publish_json(2, &evening).unwrap();
        // Until the ring has taken the request off the bus, on the clock it
        // was asked at, so the frames below are the breath's and none wait.
        // A pattern begins on its first resting frame, so each wait draws
        // one.
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while ring.pattern().is_none() && std::time::Instant::now() < deadline {
            at += STEP_US;
            if let Some(lit) = ring.tick(at) {
                face.light(lit);
            }
            ring.drew(at, true);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(
            ring.pattern().is_some(),
            "the ring took the evening's request"
        );
        let mut drawn = Vec::new();
        let until = at + 20_000_000;
        while at < until {
            if let Some(lit) = ring.tick(at) {
                face.light(lit);
            }
            face.pattern(ring.pattern());
            let frame = face.render(crate::ring_face::Mood::Resting, 0, at, 24);
            ring.drew(at, face.rests_on_its_light(at));
            drawn.push(brightness(&frame));
            at += 25_000;
        }
        assert!(ring.pattern().is_some(), "the breath is the face's");
        let (two, three) = (steady_warm(2), steady_warm(3));
        // After the first second, while the ring has taken it.
        let breathing = &drawn[40..];
        let (least, most) = (
            *breathing.iter().min().unwrap(),
            *breathing.iter().max().unwrap(),
        );
        assert!(two < three, "{two} under {three}");
        assert!(least * 10 <= two * 12, "{least} against level 2's {two}");
        assert!(most * 10 >= three * 9, "{most} against level 3's {three}");
    }

    /// A glow of `colour` for `skill:glow` until `until_us`.
    fn glow(colour: &str, until_us: u64) -> LightRequest {
        LightRequest {
            claim: pai_msgs::Claim {
                source: "skill:glow".into(),
                priority: pai_msgs::Priority::Skill,
                clock_id: super::rig::CLOCK.into(),
                until_us,
            },
            light: light(true, colour, 3),
            pattern: None,
            fade_ms: None,
            pixels: None,
            drawn: None,
            id: None,
            cause: None,
            gone: None,
        }
    }

    /// Scholes on #11876: with no `pai-light`, the person still turns their
    /// lamp on, off or another colour, and no request is shown; once it runs
    /// it settles the light, and taking over changes nothing seen.
    #[test]
    fn without_pai_light_the_persons_light_is_taken_and_no_request() {
        let root = Root::new("light-alone");
        let bus = Bus::new(&root.0).unwrap();
        let (mut ring, _) = super::rig::ring(&root.0, None).unwrap();
        ring.take_requests(&root.0, super::rig::CLOCK).unwrap();
        let mut person = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut skills = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        let mut at = STEP_US;
        skills.publish_json(1, &glow("red", 20_000_000)).unwrap();
        person.publish_json(1, &light(true, "blue", 2)).unwrap();
        assert_eq!(ring.tick(at), Lit::of(true, "blue", 2));
        assert_eq!(state(&bus), Some(light(true, "blue", 2)));
        person.publish_json(2, &light(false, "blue", 2)).unwrap();
        at += STEP_US;
        assert_eq!(ring.tick(at), Lit::of(false, "blue", 2));
        assert_eq!(ring.held(), None, "no request without pai-light");
        // It starts: the same light, nothing changed on the ring.
        let asks = pai_light::Asks::on(&bus, super::rig::CLOCK).unwrap();
        let mut both = Rig {
            ring,
            asks: Some(asks),
        };
        for _ in 0..5 {
            at += STEP_US;
            assert_eq!(both.tick(at), None, "taking over is not seen");
        }
        assert!(both.shown_by_light(at));
        // And it settles what comes next: the person's light, and a request.
        // Both from askers that have looked for their readers since
        // `pai-light` started: one that has not is read a moment later, and
        // the person's light read after a request ends it.
        let mut person = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        person.publish_json(3, &light(true, "green", 4)).unwrap();
        assert_eq!(taken(&mut both, &mut at), Lit::of(true, "green", 4));
        let mut skills = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        skills.publish_json(2, &glow("red", 20_000_000)).unwrap();
        assert_eq!(taken(&mut both, &mut at), Lit::of(true, "red", 3));
        assert_eq!(both.asking.as_ref().unwrap().0.claim.source, "skill:glow");
        assert_eq!(state(&bus), Some(light(true, "green", 4)));
    }

    /// `pai-light` killed while a request is shown: the request ends once
    /// what it said is stale, though its claim has longer left, the person's
    /// light is what is left, and they can change it.
    #[test]
    fn a_pai_light_that_dies_leaves_the_persons_light_and_no_request() {
        let root = Root::new("light-dies");
        let bus = Bus::new(&root.0).unwrap();
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        ring.take_requests(&root.0, super::rig::CLOCK).unwrap();
        let mut person = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut skills = bus
            .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
            .unwrap();
        let mut at = STEP_US;
        person.publish_json(1, &light(true, "blue", 2)).unwrap();
        assert_eq!(ring.tick(at), Lit::of(true, "blue", 2));
        at += STEP_US;
        skills.publish_json(1, &glow("red", 20_000_000)).unwrap();
        assert_eq!(ring.tick(at), Lit::of(true, "red", 3));
        ring.asks = None;
        let died = at;
        while at + STEP_US < died + SHOW_LASTS_US {
            at += STEP_US;
            assert_eq!(ring.tick(at), None, "{} us after", at - died);
        }
        at = died + SHOW_LASTS_US;
        assert_eq!(ring.tick(at), Lit::of(true, "blue", 2));
        assert_eq!(ring.held(), None);
        person.publish_json(2, &light(false, "blue", 2)).unwrap();
        at += STEP_US;
        assert_eq!(ring.tick(at), Lit::of(false, "blue", 2));
    }

    /// A person who asks just as `pai-light` stops waits 0.2 s, not until
    /// what it last said is stale; one it answers is taken once.
    #[test]
    fn a_light_pai_light_does_not_answer_is_taken_soon() {
        let root = Root::new("light-unanswered");
        let bus = Bus::new(&root.0).unwrap();
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        let mut person = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut at = STEP_US;
        person.publish_json(1, &light(true, "blue", 2)).unwrap();
        assert_eq!(ring.tick(at), Lit::of(true, "blue", 2));
        assert!(ring.unanswered.is_none(), "answered on light/show");
        ring.asks = None;
        person.publish_json(2, &light(true, "pink", 5)).unwrap();
        let asked = at + STEP_US;
        for _ in 0..4 {
            at += STEP_US;
            assert_eq!(ring.tick(at), None, "{} us after", at - asked);
        }
        at = asked + ANSWERED_WITHIN_US;
        assert_eq!(ring.tick(at), Lit::of(true, "pink", 5));
        assert_eq!(state(&bus), Some(light(true, "pink", 5)));
    }

    /// Two lights asked for in one millisecond carry one stamp. The second,
    /// which `pai-light` stopped before reading, is still taken.
    #[test]
    fn a_light_stamped_as_the_one_before_it_is_not_taken_as_answered() {
        let root = Root::new("light-one-stamp");
        let bus = Bus::new(&root.0).unwrap();
        let (mut ring, _) = Rig::on(&root.0).unwrap();
        let mut person = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut at = STEP_US;
        person.publish_json(1, &light(true, "blue", 2)).unwrap();
        assert_eq!(ring.tick(at), Lit::of(true, "blue", 2));
        ring.asks = None;
        let stamp = ring.person_at_ms.unwrap();
        at += STEP_US;
        ring.unanswered = Some((light(true, "pink", 5), stamp, at));
        assert_eq!(ring.tick(at), None);
        at += ANSWERED_WITHIN_US;
        assert_eq!(ring.tick(at), Lit::of(true, "pink", 5));
    }

    /// A light the ring took itself, as `pai-light` missed it, stays: what
    /// `light/show` still says from before it is not the person asking again.
    /// Once `pai-light` has it, or a later one, `light/show` settles it.
    #[test]
    fn a_light_taken_alone_is_not_undone_by_the_one_before_it() {
        let root = Root::new("light-behind");
        let bus = Bus::new(&root.0).unwrap();
        let (mut ring, _) = super::rig::ring(&root.0, None).unwrap();
        let mut person = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut show = bus
            .publisher_declared(LightShow::TOPIC, &LightShow::declaration(), "light")
            .unwrap();
        let mut say = |light: Light, at_ms: u64| {
            let show_now = LightShow {
                person: Some(light),
                person_at_ms: Some(at_ms),
                request: None,
                taken_at_us: None,
                chosen: None,
                more_at_ms: None,
                hears: None,
                under: None,
            };
            show.publish_json(1, &show_now).unwrap();
        };
        let mut at = STEP_US;
        say(light(false, "blue", 2), 1_000);
        assert_eq!(ring.tick(at), Lit::of(false, "blue", 2));
        person.publish_json(1, &light(true, "green", 4)).unwrap();
        at += STEP_US;
        assert_eq!(ring.tick(at), None);
        at += ANSWERED_WITHIN_US;
        assert_eq!(ring.tick(at), Lit::of(true, "green", 4));
        let green_at = ring.asked_at_ms;
        for _ in 0..3 {
            say(light(false, "blue", 2), 1_000);
            at += STEP_US;
            assert_eq!(ring.tick(at), None, "the light before it, said again");
        }
        assert_eq!(ring.now(), &light(true, "green", 4));
        say(light(true, "green", 4), green_at);
        at += STEP_US;
        assert_eq!(ring.tick(at), None, "the same light, settled");
        say(light(true, "pink", 5), green_at + 1);
        at += STEP_US;
        assert_eq!(ring.tick(at), Lit::of(true, "pink", 5));
        // A wall clock set back since: `light/show` is followed again.
        say(light(true, "red", 1), 500);
        at += STEP_US;
        assert_eq!(ring.tick(at), Lit::of(true, "red", 1));
    }

    /// What `light/show` says: the person's light, blue at 2, asked for at
    /// 1 s, and `request` over it.
    fn blue_with(request: Option<LightRequest>) -> LightShow {
        LightShow {
            person: Some(light(true, "blue", 2)),
            person_at_ms: Some(1_000),
            taken_at_us: request.as_ref().map(|_| 1),
            chosen: None,
            more_at_ms: None,
            hears: None,
            under: None,
            request,
        }
    }

    /// Scholes on #12193: a self-test and the person's light keep the order
    /// they were asked in while `pai-light` has yet to answer, and its late
    /// answer to the light doesn't cut short a test asked for after it.
    #[test]
    fn a_test_and_the_persons_light_keep_their_order_while_unanswered() {
        let root = Root::new("light-order");
        let bus = Bus::new(&root.0).unwrap();
        let (mut ring, _) = super::rig::ring(&root.0, None).unwrap();
        let mut show = bus
            .publisher_declared(LightShow::TOPIC, &LightShow::declaration(), "light")
            .unwrap();
        let mut person = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let mut tests = bus
            .publisher_declared(TEST_TOPIC, &Light::declaration(), "selftest")
            .unwrap();
        let mut at = STEP_US;
        show.publish_json(1, &blue_with(None)).unwrap();
        assert_eq!(ring.tick(at), Lit::of(true, "blue", 2));
        // The test first, then the person: the test is never shown.
        tests.publish_json(1, &light(true, "red", 5)).unwrap();
        std::thread::sleep(Duration::from_millis(3));
        person.publish_json(1, &light(true, "green", 4)).unwrap();
        at += STEP_US;
        assert_eq!(ring.tick(at), None, "the test was asked for before");
        at += ANSWERED_WITHIN_US;
        assert_eq!(ring.tick(at), Lit::of(true, "green", 4));
        // The person first, then the test: the late answer leaves it.
        let green_at = ring.asked_at_ms;
        std::thread::sleep(Duration::from_millis(3));
        tests.publish_json(2, &light(true, "red", 5)).unwrap();
        at += STEP_US;
        assert_eq!(ring.tick(at), Lit::of(true, "red", 5));
        let answer = LightShow {
            person: Some(light(true, "green", 4)),
            person_at_ms: Some(green_at),
            ..blue_with(None)
        };
        show.publish_json(2, &answer).unwrap();
        at += STEP_US;
        assert_eq!(ring.tick(at), None, "the test goes on");
        assert_eq!(ring.face(), &light(true, "red", 5));
        at += TEST_HOLDS_US;
        assert_eq!(ring.tick(at), Lit::of(true, "green", 4));
        // The same with the answer in time: the light is under the test.
        person.publish_json(2, &light(true, "pink", 1)).unwrap();
        std::thread::sleep(Duration::from_millis(3));
        tests.publish_json(3, &light(true, "red", 5)).unwrap();
        at += STEP_US;
        assert_eq!(ring.tick(at), Lit::of(true, "red", 5));
        let answer = LightShow {
            person: Some(light(true, "pink", 1)),
            person_at_ms: Some(ring.asked_at_ms),
            ..blue_with(None)
        };
        show.publish_json(3, &answer).unwrap();
        at += STEP_US;
        assert_eq!(ring.now(), &light(true, "green", 4));
        ring.tick(at);
        assert_eq!(ring.now(), &light(true, "pink", 1));
        assert_eq!(ring.face(), &light(true, "red", 5), "the test goes on");
    }

    /// Scholes on #12193: "turn it off" while a glow shows and `pai-light`
    /// has just died, or missed it, ends the glow at once, and what
    /// `light/show` still says doesn't bring it back. A request of a
    /// person's own stays.
    #[test]
    fn a_light_taken_alone_ends_the_request_shown_over_it() {
        let root = Root::new("light-over");
        let bus = Bus::new(&root.0).unwrap();
        let (mut ring, _) = super::rig::ring(&root.0, None).unwrap();
        ring.take_requests(&root.0, super::rig::CLOCK).unwrap();
        let mut show = bus
            .publisher_declared(LightShow::TOPIC, &LightShow::declaration(), "light")
            .unwrap();
        let mut person = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        let glowing = blue_with(Some(glow("red", 20_000_000)));
        let mut at = STEP_US;
        show.publish_json(1, &glowing).unwrap();
        assert_eq!(ring.tick(at), Lit::of(true, "red", 3));
        person.publish_json(1, &light(false, "blue", 2)).unwrap();
        at += STEP_US;
        assert_eq!(ring.tick(at), None);
        at += ANSWERED_WITHIN_US;
        assert_eq!(ring.tick(at), Lit::of(false, "blue", 2));
        show.publish_json(2, &glowing).unwrap();
        at += STEP_US;
        assert_eq!(ring.tick(at), None, "the glow stays gone");
        let mut hand = glow("white", 20_000_000);
        hand.claim.priority = Priority::Person;
        show.publish_json(3, &blue_with(Some(hand))).unwrap();
        at += STEP_US;
        assert_eq!(ring.tick(at), Lit::of(true, "white", 3));
    }

    /// Scholes on #12193: `light/show` that can't be heard at all is as one
    /// that says nothing. The person's light still works.
    #[test]
    fn a_ring_that_cannot_hear_light_show_still_takes_the_persons_light() {
        let root = Root::new("light-deaf");
        let bus = Bus::new(&root.0).unwrap();
        let (mut ring, _) = RingLight::reading(&root.0, None, None).unwrap();
        let mut person = bus
            .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
            .unwrap();
        person.publish_json(1, &light(true, "green", 4)).unwrap();
        assert_eq!(ring.tick(STEP_US), Lit::of(true, "green", 4));
        assert_eq!(state(&bus), Some(light(true, "green", 4)));
    }

    /// The one writer the ring takes `light/show` from is the unit as it is
    /// shipped: its name and its user.
    #[test]
    fn the_writer_of_light_show_is_the_shipped_unit() {
        let [writer] = SHOWN_BY else {
            panic!("one writer: {SHOWN_BY:?}");
        };
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy/product");
        let unit = std::fs::read_to_string(folder.join(writer.unit)).unwrap();
        let user = format!("User={}", writer.user);
        assert!(unit.lines().any(|line| line == user), "{user}");
    }

    /// On a lamp `light/show` is drawn from `pai-light.service` alone: said
    /// by anyone else (here nobody the kernel names) it settles nothing.
    #[test]
    fn a_light_show_from_anyone_else_is_not_drawn() {
        let root = Root::new("light-other");
        let bus = Bus::new(&root.0).unwrap();
        let (mut ring, _) = RingLight::on(&root.0).unwrap();
        let mut other = bus
            .publisher_declared(LightShow::TOPIC, &LightShow::declaration(), "light")
            .unwrap();
        other
            .publish_json(
                1,
                &LightShow {
                    person: Some(light(true, "red", 5)),
                    person_at_ms: Some(1),
                    request: None,
                    taken_at_us: None,
                    chosen: None,
                    more_at_ms: None,
                    hears: None,
                    under: None,
                },
            )
            .unwrap();
        assert_eq!(ring.tick(STEP_US), None);
        assert!(!ring.shown_by_light(STEP_US));
        assert_eq!(ring.now(), &first());
    }

    /// A light the lamp chose, with what it feels in it, has the feeling's shape; and turned down by its own mind it dims
    /// its words, though the breath goes up from there.
    #[test]
    fn a_light_it_chose_has_the_feelings_shape_and_dims_its_words_as_chosen() {
        for (chosen, feels, dims) in [
            (Some(light(true, "warm", 1)), true, true),
            (Some(light(true, "warm", 2)), true, false),
            (None, false, false),
        ] {
            let root = Root::new(&format!("light-chosen-{feels}-{dims}"));
            let mut out = Bus::new(&root.0)
                .unwrap()
                .publisher_declared(LightShow::TOPIC, &LightShow::declaration(), "light")
                .unwrap();
            let (mut ring, _) = super::rig::ring(&root.0, None).unwrap();
            ring.take_requests(&root.0, "boot-test").unwrap();
            let level = chosen.as_ref().map(|light| light.level);
            let mut asked = request(MIND, pai_msgs::Priority::Skill, 10_000_000, "warm");
            asked.light.level = 2;
            let show = LightShow {
                person: Some(light(true, "warm", 1)),
                person_at_ms: Some(1),
                request: Some(asked),
                taken_at_us: Some(1),
                chosen,
                more_at_ms: None,
                hears: None,
                under: None,
            };
            out.publish_json(1, &show).unwrap();
            ring.tick(STEP_US);
            assert_eq!((ring.feeling(), ring.dims_words()), (feels, dims));
            assert_eq!(ring.chosen(), level);
        }
    }

    /// A dance's pixels, and no computer's or skill's, nor a light of one colour, for as long as they are asked. And only
    /// the light of a feeling is one.
    #[test]
    fn only_an_act_that_draws_the_ring_itself_performs() {
        for (source, drawn, performs) in [
            (MIND, true, true),
            (MIND, false, false),
            ("control:mac", true, false),
            ("skill:welcome", true, false),
            (LightRequest::FEELING, false, false),
        ] {
            let root = Root::new(&format!(
                "light-performs-{performs}-{drawn}-{}",
                source.len()
            ));
            let (mut ring, _) = Rig::on(&root.0).unwrap();
            ring.take_requests(&root.0, "boot-test").unwrap();
            let bus = Bus::new(&root.0).unwrap();
            let mut asks = bus
                .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
                .unwrap();
            let mut at = 0u64;
            ring.tick(at);
            assert!(!ring.performs());
            let until = at + 10_000_000;
            let mut asked = request(source, pai_msgs::Priority::Skill, until, "blue");
            asked.pixels = drawn.then(|| vec![[0, 0, 255]; LightRequest::PIXELS]);
            asks.publish_json(1, &asked).unwrap();
            assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "blue", 4));
            assert_eq!(ring.performs(), performs, "{source} {drawn}");
            assert_eq!(ring.feeling(), source == LightRequest::FEELING, "{source}");
            ring.tick(until);
            assert!(!ring.performs() && !ring.feeling(), "over");
        }
    }

    /// Only a light the lamp's own mind turned down dims its words: not a brighter one, a skill's, or a lapsed one.
    #[test]
    fn a_light_the_mind_turned_down_dims_its_words() {
        for (source, level, dims) in [
            (MIND, 1, true),
            (MIND, 2, true),
            (MIND, 3, false),
            (MIND, 5, false),
            ("skill:welcome", 1, false),
        ] {
            let root = Root::new(&format!("light-dims-{level}-{dims}"));
            let (mut ring, _) = Rig::on(&root.0).unwrap();
            ring.take_requests(&root.0, "boot-test").unwrap();
            let bus = Bus::new(&root.0).unwrap();
            let mut asks = bus
                .publisher_declared(Light::TOPICS[0], &Light::declaration(), "actions")
                .unwrap();
            let mut glows = bus
                .publisher_declared(LightRequest::TOPIC, &LightRequest::declaration(), "skills")
                .unwrap();
            let mut at = 0u64;
            ring.tick(at);
            asks.publish_json(1, &light(true, "warm", 3)).unwrap();
            assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "warm", 3));
            assert!(!ring.dims_words());
            std::thread::sleep(Duration::from_millis(2));
            let until = at + 10_000_000;
            let mut asked = request(source, pai_msgs::Priority::Skill, until, "blue");
            asked.light.level = level;
            glows.publish_json(1, &asked).unwrap();
            assert_eq!(taken(&mut ring, &mut at), Lit::of(true, "blue", level));
            assert_eq!(ring.dims_words(), dims, "{source} at {level}");
            // Over a light the person put off, a light at 2 is one turned up.
            if level == 2 {
                ring.now.on = false;
                assert!(!ring.dims_words());
            }
            ring.tick(until);
            assert!(!ring.dims_words());
        }
    }
}
