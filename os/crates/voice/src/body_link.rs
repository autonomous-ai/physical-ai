//! Tells the lamp's body what the lamp is doing: one small datagram, never
//! waited for. A body that is absent, slow or stopped changes nothing here,
//! and nothing comes back.
//!
//! The body is a separate process (`pai-body` in `pai-body`) that owns the
//! servo port. This side only names a mood and a voice level; what moves, how
//! far and whether at all is decided there.
use crate::ring_wire::RingPhase;
use std::{io, os::unix::net::UnixDatagram, path::PathBuf};

/// The body's socket, when the service is to tell one. Unset: nothing is sent.
pub const ENVIRONMENT: &str = "PAI_BODY_MOOD_SOCKET";
/// A change of mood is told at once; an unchanged one this often, so that
/// the voice level arrives and the body knows this side is alive.
const REPEAT_US: u64 = 40_000;

/// Turns in a row the lamp did not answer after which its head stops
/// lifting for what it hears: the talk around it is not for it.
const SETTLE_AFTER: u8 = 2;
/// Turns in a row the lamp did not answer after which the room counts as
/// busy with other people's talk ([`Attention::busy`]).
const BUSY_AFTER: u8 = 3;
/// Quiet after which that is forgotten and the next voice gets its head again.
const FORGET_US: u64 = 30_000_000;

/// Whether what the lamp has been hearing lately was for it. A lamp beside
/// two people talking to each other looks up at the first sentences and then
/// settles; it does not lift its head and look away at every one. The light
/// still shows that it hears, and it still answers when it is spoken to: the
/// answer brings the head back and clears this.
#[derive(Default)]
pub struct Attention {
    /// The turn in progress and whether the lamp has had anything to say in it.
    turn: Option<(u64, bool)>,
    unanswered: u8,
    ended_us: u64,
    /// A turn let through only for the model to judge (a short sound in a
    /// quiet room, [`crate::not_speech::sent_anyway`]): left unanswered it is
    /// not someone else's talk, and does not count toward a busy room.
    uncounted: Option<u64>,
    /// When the room last counted as busy ([`Attention::busy_lately`]).
    busy_at_us: Option<u64>,
}

impl Attention {
    /// Call every tick with the turn that owns the lamp, if any, and whether
    /// an answer to it has arrived.
    pub fn observe(&mut self, turn: Option<(u64, bool)>, now_us: u64) {
        if self.turn.map(|(id, _)| id) != turn.map(|(id, _)| id)
            && let Some((id, answered)) = self.turn
        {
            self.unanswered = if answered {
                0
            } else if self.uncounted == Some(id) {
                self.unanswered
            } else {
                self.unanswered.saturating_add(1)
            };
            self.ended_us = now_us;
        }
        self.turn = turn;
        if turn.is_some_and(|(_, answered)| answered)
            || (turn.is_none() && now_us.saturating_sub(self.ended_us) >= FORGET_US)
        {
            self.unanswered = 0;
        }
        if self.busy() {
            self.busy_at_us = Some(now_us);
        }
    }

    /// The turn `turn` was let through only for the model to judge: if it
    /// ends unanswered it is not counted.
    pub fn not_counted(&mut self, turn: u64) {
        self.uncounted = Some(turn);
    }

    /// The head stays down for listening and thinking.
    pub fn settled(&self) -> bool {
        self.unanswered >= SETTLE_AFTER
    }

    /// People are talking to each other around the lamp: the last three
    /// things it heard went unanswered. Someone who then does speak to it
    /// is not to lose their answer to the next voice in the room.
    pub fn busy(&self) -> bool {
        self.unanswered >= BUSY_AFTER
    }

    /// [`Attention::busy`] now, or at any time in the last 180 s (room_told's
    /// `BUSY_ENDS_AFTER_US`, borrowed, not measured): the lamp's own line
    /// counts as an answer and clears `busy` as soon as it is heard, and 30 s
    /// of quiet forget it, but the room it began in was busy all the same
    /// (the lamp's own line over talk, #2602's design).
    pub fn busy_lately(&self, now_us: u64) -> bool {
        self.busy()
            || self
                .busy_at_us
                .is_some_and(|at| now_us.saturating_sub(at) < crate::room_told::BUSY_ENDS_AFTER_US)
    }
}

pub struct BodyLink {
    socket: UnixDatagram,
    path: PathBuf,
    last: Option<(&'static str, u64)>,
    /// When `{"quiet":true}` was last told, while the lamp keeps still.
    quiet_at: Option<u64>,
}

impl BodyLink {
    pub fn from_environment() -> Option<Self> {
        let path = pai_env::var_os(ENVIRONMENT).filter(|path| !path.is_empty())?;
        Self::to(path.into()).ok()
    }

    pub fn to(path: PathBuf) -> io::Result<Self> {
        let socket = UnixDatagram::unbound()?;
        socket.set_nonblocking(true)?;
        Ok(Self {
            socket,
            path,
            last: None,
            quiet_at: None,
        })
    }

    /// Whether the lamp keeps still for someone (the care hold,
    /// #7689): told `{"quiet":true}` as often as a mood,
    /// so a body hearing none lets it go as it lets a mood go, and
    /// `{"quiet":false}` once when it ends. A datagram of its own, so a body
    /// built before it drops it and keeps the mood. It says nothing of why,
    /// and goes only to the body's socket. The body lets in root and five
    /// named units there, the PhysicalAI SDK's bridge among them (an app's
    /// program reaches the socket through it, with a mood or a named
    /// gesture); the bridge has no path that sends this one, and only the
    /// voice does.
    pub fn quiet(&mut self, on: bool, now_us: u64) {
        let message: &[u8] = if on {
            if self
                .quiet_at
                .is_some_and(|at| now_us.saturating_sub(at) < REPEAT_US)
            {
                return;
            }
            self.quiet_at = Some(now_us);
            br#"{"quiet":true}"#
        } else if self.quiet_at.take().is_some() {
            br#"{"quiet":false}"#
        } else {
            return;
        };
        let _ = self.socket.send_to(message, &self.path);
    }

    /// `phase` is the phase of the turn that owns the lamp, or none between
    /// turns. `level` is the voice in play, as for the ring's face.
    pub fn tell(&mut self, phase: Option<RingPhase>, level: u8, now_us: u64) {
        let mood = match phase {
            None => "resting",
            Some(RingPhase::Listening) => "listening",
            Some(RingPhase::Waiting) => "thinking",
            Some(RingPhase::Speaking) => "speaking",
        };
        if self
            .last
            .is_some_and(|(told, at)| told == mood && now_us.saturating_sub(at) < REPEAT_US)
        {
            return;
        }
        self.last = Some((mood, now_us));
        let message = format!(r#"{{"mood":"{mood}","level":{level}}}"#);
        // Nobody listening, a full queue, a missing path: all the same here.
        let _ = self.socket.send_to(message.as_bytes(), &self.path);
    }

    /// Ask the body for one gesture by name. Whether it makes it is the
    /// body's to decide: a lamp that is not standing makes none.
    pub fn gesture(&mut self, name: &str) {
        let message = format!(r#"{{"gesture":"{name}"}}"#);
        let _ = self.socket.send_to(message.as_bytes(), &self.path);
    }
}

/// Where the eyes hear the camera's grant, when the service is to let a
/// camera look: the product sets `voice/camera_permit`
/// ([`pai_msgs::CameraPermit::TOPIC`]). Unset or empty: nothing is said,
/// the eyes stay shut and the lamp takes no look ([`eyes_named`]). Until
/// #10152 it was the eyes' permit socket's path; a unit from before that
/// still names it, and the grant goes on the topic all the same (said once).
pub const EYES_ENVIRONMENT: &str = "PAI_EYES_PERMIT_SOCKET";

/// Whether this voice is given eyes ([`EYES_ENVIRONMENT`] set): the camera
/// is let open while the microphone is, and a look's picture is taken from
/// the eyes' `camera/image` (`look_topic`, #10152). Without them the lamp
/// takes no look.
pub fn eyes_named() -> bool {
    pai_env::var_os(EYES_ENVIRONMENT).is_some_and(|path| !path.is_empty())
}

/// Said once a process: [`EYES_ENVIRONMENT`] names something other than the
/// topic (a unit from before #10152 names the eyes' permit socket), which is
/// not used.
fn say_old_eyes_setting() {
    static SAID: std::sync::Once = std::sync::Once::new();
    let named = pai_env::var_os(EYES_ENVIRONMENT).unwrap_or_default();
    if named != pai_msgs::CameraPermit::TOPIC {
        SAID.call_once(|| {
            eprintln!(
                "pai-voice: {EYES_ENVIRONMENT} names {named:?}, which is no longer used: the camera's grant is said on {} (#10152)",
                pai_msgs::CameraPermit::TOPIC
            );
        });
    }
}

/// Permission is repeated this often. The eyes close by themselves when it
/// has not come for a second and a half.
const PERMIT_REPEAT_US: u64 = 500_000;

/// A no is said this many times in all, [`NO_AGAIN_AFTER`] apart, so that
/// one lost on a full queue still closes the camera at once and not on the
/// eyes' 1.5 s (the strict-topics study's risk, #10152). Anything said
/// meanwhile stops the rest: a no never comes after a newer yes.
const NO_TIMES: u32 = 3;
const NO_AGAIN_AFTER: std::time::Duration = std::time::Duration::from_millis(10);

/// What a test's eyes link said, and when (`EyesLink::logging`).
#[cfg(test)]
pub(crate) type SaidLog = std::sync::Arc<std::sync::Mutex<Vec<(bool, u64)>>>;
/// Each look a test's eyes link was asked for, by its id (`EyesLink::asking`).
#[cfg(test)]
pub(crate) type AskedLog = std::sync::Arc<std::sync::Mutex<Vec<u64>>>;

/// Tells the lamp's eyes (`pai-eyes`, a separate process that owns the
/// camera) whether they may be open: they may exactly while the microphone
/// is permitted. Yes is repeated; no is said at once, and said again twice
/// 10 ms later unless something newer was said. A voice cycle
/// that ends (a mute, a fault, the service's stop) says no as it goes
/// ([`EyesLink::close`], also on drop), so the camera does not wait out the
/// eyes' 1.5 s on a privacy close (#1802). A service killed outright says
/// nothing more, and the eyes close on that 1.5 s.
///
/// It is said on the bus's `voice/camera_permit` (`pai_msgs::CameraPermit`,
/// #10152), whose one writer the eyes take is this service run as root, as
/// the kernel names each message's sender. Each message is one datagram to
/// the eyes' subscriber, never waited on, as the eyes' permit socket's was.
/// A no is said again twice, 10 ms apart, from a thread of its own
/// ([`NO_TIMES`]), so the caller still never waits.
pub struct EyesLink {
    bus: pai_bus::Bus,
    /// The grant's publisher and what has been said on it, shared with the
    /// thread that says a no again.
    out: std::sync::Arc<std::sync::Mutex<Grants>>,
    last: Option<(bool, u64)>,
    /// A look's keeper (#10152): its still is taken by the voice from
    /// `camera/image`, never asked of the eyes. When the bus could be read
    /// it is told every ask and every yes or no.
    topic: Option<crate::look_topic::TopicLook>,
    /// What a test hears it said, and when (`EyesLink::logging`).
    #[cfg(test)]
    said: Option<SaidLog>,
    /// Each look a test's link was asked for (`EyesLink::asking`).
    #[cfg(test)]
    asked: Option<AskedLog>,
}

/// The grant's publisher and its count of what was said.
#[derive(Default)]
struct Grants {
    /// None while the bus's root could not be used, tried again at each yes
    /// or no.
    publisher: Option<pai_bus::Publisher>,
    /// Said once: the publisher could not be made.
    failed: bool,
    /// Grants said so far: a no's repeat goes only while it is still the
    /// last thing said.
    said: u64,
}

impl Grants {
    /// The publisher, made now if it is not yet: declared, so the eyes hold
    /// it to its type and lifespan, and stamped with this boot's monotonic
    /// clock, which a step of the wall clock does not move.
    fn publisher(&mut self, bus: &pai_bus::Bus) -> Option<&mut pai_bus::Publisher> {
        if self.publisher.is_none() {
            use pai_msgs::CameraPermit;
            match bus.publisher_declared(CameraPermit::TOPIC, &CameraPermit::declaration(), "voice")
            {
                Ok(mut out) => {
                    out.stamp_monotonic_clock();
                    self.publisher = Some(out);
                }
                Err(error) => {
                    if !std::mem::replace(&mut self.failed, true) {
                        eprintln!(
                            "pai-voice: the camera's grant can't be said on {}: {error}; the eyes stay shut until it can",
                            CameraPermit::TOPIC
                        );
                    }
                }
            }
        }
        self.publisher.as_mut()
    }

    /// One grant, never waited on: nobody listening, a full queue or a root
    /// that can't be used are all the same here.
    fn say(&mut self, bus: &pai_bus::Bus, grant: &pai_msgs::CameraPermit) {
        self.said += 1;
        if let Some(out) = self.publisher(bus)
            && let Err(error) = out.publish_json(pai_bus::monotonic_us(), grant)
        {
            // The bus says a trouble once, not with every message: a root it
            // can't use, or more subscribers than it sends to, which can
            // keep the eyes from hearing (docs/bus.md, "Writers checked").
            eprintln!("pai-voice: the camera's grant: {error}");
        }
    }
}

impl EyesLink {
    /// The eyes, when [`EYES_ENVIRONMENT`] names them, on the lamp's bus
    /// (`PAI_BUS_ROOT`, else `/run/pai-bus`), with a look's keeper there.
    pub fn from_environment() -> Option<Self> {
        if !eyes_named() {
            return None;
        }
        say_old_eyes_setting();
        let mut link = Self::on(pai_bus::Bus::from_environment().ok()?);
        link.topic = crate::look_topic::TopicLook::from_environment();
        Some(link)
    }

    /// The eyes' grant said on `bus`'s `voice/camera_permit`.
    pub fn on(bus: pai_bus::Bus) -> Self {
        let link = Self {
            bus,
            out: std::sync::Arc::default(),
            last: None,
            topic: None,
            #[cfg(test)]
            said: None,
            #[cfg(test)]
            asked: None,
        };
        link.grants().publisher(&link.bus);
        link
    }

    fn grants(&self) -> std::sync::MutexGuard<'_, Grants> {
        self.out
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// One grant to the eyes, never waited on. A plain no is said again
    /// twice, 10 ms apart, on a thread of its own, while nothing newer has
    /// been said ([`NO_TIMES`]).
    fn say(&mut self, grant: pai_msgs::CameraPermit) {
        let said = {
            let mut grants = self.grants();
            grants.say(&self.bus, &grant);
            grants.said
        };
        if grant.allowed || grant.close_receipt.is_some() {
            return;
        }
        let (out, bus) = (std::sync::Arc::clone(&self.out), self.bus.clone());
        let _ = std::thread::Builder::new()
            .name("eyes-no".into())
            .spawn(move || {
                for _ in 1..NO_TIMES {
                    std::thread::sleep(NO_AGAIN_AFTER);
                    let mut grants = out.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                    if grants.said != said {
                        return;
                    }
                    if let Some(publisher) = grants.publisher(&bus) {
                        crate::bus_out::loud(
                            publisher.publish_json(pai_bus::monotonic_us(), &grant),
                            publisher.topic(),
                        );
                    }
                }
            });
    }

    /// A test's link that also notes each yes or no it says, with the
    /// time it says it on the loop test's clock.
    #[cfg(test)]
    pub(crate) fn logging(mut self, said: SaidLog) -> Self {
        self.said = Some(said);
        self
    }

    /// A test's link that also notes the id of each look it is asked for.
    #[cfg(test)]
    pub(crate) fn asking(mut self, asked: AskedLog) -> Self {
        self.asked = Some(asked);
        self
    }

    pub fn permit(&mut self, allowed: bool, now_us: u64) {
        if self.last.is_some_and(|(told, at)| {
            told == allowed && (!allowed || now_us.saturating_sub(at) < PERMIT_REPEAT_US)
        }) {
            return;
        }
        self.last = Some((allowed, now_us));
        // The look's keeper is told first: a no drops its look and its
        // still before the eyes hear it.
        if let Some(topic) = self.topic.as_ref() {
            topic.permit(allowed);
        }
        self.say(pai_msgs::CameraPermit {
            allowed,
            close_receipt: None,
        });
        #[cfg(test)]
        if let Some(said) = &self.said {
            said.lock()
                .unwrap()
                .push((allowed, crate::scenario_clock::monotonic_us()));
        }
    }

    /// No, now, whatever was said last and when, unless no was the last
    /// thing said: whether it was said now. Never waited on (#1802): the
    /// first datagram goes at once, its two repeats from a thread of their
    /// own.
    pub fn close(&mut self) -> bool {
        if self.last.is_some_and(|(told, _)| !told) {
            return false;
        }
        self.permit(false, 0);
        true
    }

    /// After [`EyesLink::close`]: ask the eyes to say on `eyes/camera_closed`
    /// that the camera is shut for this close, once it is (#1802): a no
    /// again, with the close's token.
    pub fn ask_close_receipt(&mut self, close: u64) {
        self.say(pai_msgs::CameraPermit {
            allowed: false,
            close_receipt: Some(close),
        });
    }

    /// One full look (#836), whose still comes marked with `id`: the
    /// voice's own keeper takes the first `camera/image` frame after the
    /// head settles (`look_topic`, #10152). The eyes are never asked for a
    /// still. A side asked (#941) is not made: the frame is the camera's
    /// own size, and the journal says so.
    pub fn look_full(&mut self, id: u64, side: Option<u32>) {
        if let Some(side) = side {
            eprintln!(
                "pai-voice: a look at {side} across is asked; a look's picture from camera/image is the camera's own size"
            );
        }
        if let Some(topic) = self.topic.as_ref() {
            topic.ask(id);
        }
        #[cfg(test)]
        if let Some(asked) = &self.asked {
            asked.lock().unwrap().push(id);
        }
    }
}

impl Drop for EyesLink {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #7689 (b): the care hold tells the body `{"quiet":true}` as often as
    /// a mood and `{"quiet":false}` once as it ends; with no hold, nothing.
    /// The datagram is that and nothing more: no word of why.
    #[test]
    fn the_care_hold_tells_the_body_quiet_and_its_end_once() {
        let path = std::env::temp_dir().join(format!("lamp-body-quiet-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let body = UnixDatagram::bind(&path).unwrap();
        body.set_nonblocking(true).unwrap();
        let mut link = BodyLink::to(path.clone()).unwrap();
        link.quiet(false, 0);
        assert!(told(&body).is_empty(), "no hold, nothing told");
        link.quiet(true, 1_000);
        link.quiet(true, 1_000 + REPEAT_US / 2);
        link.quiet(true, 1_000 + REPEAT_US);
        assert_eq!(told(&body), [r#"{"quiet":true}"#; 2]);
        link.quiet(false, 2 * REPEAT_US);
        link.quiet(false, 3 * REPEAT_US);
        assert_eq!(told(&body), [r#"{"quiet":false}"#]);
        let _ = std::fs::remove_file(&path);
    }

    /// A bus of a test's own under `/tmp` (a socket's path must be short),
    /// and the eyes' subscriber on it, taking every grant as the eyes take
    /// the voice's.
    fn eyes_bus(name: &str) -> (PathBuf, pai_bus::Bus, pai_bus::Subscriber) {
        let root = PathBuf::from(format!("/tmp/lvel-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = pai_bus::Bus::new(&root)
            .unwrap()
            .rescan_every(std::time::Duration::ZERO);
        let eyes = bus
            .subscribe_typed(
                pai_msgs::CameraPermit::TOPIC,
                "eyes",
                pai_msgs::CameraPermit::TYPE,
            )
            .unwrap();
        (root, bus, eyes)
    }

    /// Every datagram a socket has been sent so far.
    fn told(socket: &UnixDatagram) -> Vec<String> {
        let mut datagram = [0u8; 64];
        let mut told = Vec::new();
        while let Ok(length) = socket.recv(&mut datagram) {
            told.push(String::from_utf8_lossy(&datagram[..length]).into_owned());
        }
        told
    }

    /// Every grant the eyes have been told so far, as `(allowed,
    /// close_receipt)`.
    fn granted(eyes: &mut pai_bus::Subscriber) -> Vec<(bool, Option<u64>)> {
        let mut told = Vec::new();
        while let Some(message) = eyes.recv(std::time::Duration::ZERO).unwrap() {
            let grant: pai_msgs::CameraPermit = message.parse().unwrap();
            told.push((grant.allowed, grant.close_receipt));
        }
        told
    }

    const YES: (bool, Option<u64>) = (true, None);
    const NO: (bool, Option<u64>) = (false, None);

    /// Every grant told once a no's repeats have had their time.
    fn settled(eyes: &mut pai_bus::Subscriber) -> Vec<(bool, Option<u64>)> {
        std::thread::sleep(NO_AGAIN_AFTER * (NO_TIMES + 3));
        granted(eyes)
    }

    /// `told` with a no's repeats folded into the no they repeat.
    fn folded(mut told: Vec<(bool, Option<u64>)>) -> Vec<(bool, Option<u64>)> {
        told.dedup_by(|this, before| *this == NO && *before == NO);
        told
    }

    #[test]
    fn a_closing_cycle_tells_the_eyes_no_at_once_and_only_once() {
        let (root, bus, mut eyes) = eyes_bus("close");
        let mut link = EyesLink::on(bus.clone());
        link.permit(true, 0);
        let started = std::time::Instant::now();
        // Just after a yes: a close does not wait for a repeat to fall due.
        assert!(link.close());
        // A close that waited for a repeat to fall due would take
        // PERMIT_REPEAT_US; the bound is that, not 50 ms, which a loaded
        // macOS runner can miss on a send that never waits.
        assert!(started.elapsed() < std::time::Duration::from_micros(PERMIT_REPEAT_US));
        assert_eq!(settled(&mut eyes), [YES, NO, NO, NO]);
        // No is said once: a second close and a drop after it add nothing.
        assert!(!link.close());
        drop(link);
        assert!(settled(&mut eyes).is_empty());
        // A cycle that ends while permitted (a mute's early return, a fault)
        // says no as it goes, its repeats outliving the link.
        let mut link = EyesLink::on(bus);
        link.permit(true, 0);
        drop(link);
        assert_eq!(settled(&mut eyes), [YES, NO, NO, NO]);
        drop(eyes);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_close_with_no_eyes_listening_neither_waits_nor_fails() {
        let root = PathBuf::from(format!("/tmp/lvel-absent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mut link = EyesLink::on(pai_bus::Bus::new(&root).unwrap());
        link.permit(true, 0);
        let started = std::time::Instant::now();
        assert!(link.close());
        drop(link);
        // The send never blocks; the bound only has to catch a close that
        // waited for a repeat (PERMIT_REPEAT_US), not a loaded runner.
        assert!(started.elapsed() < std::time::Duration::from_micros(PERMIT_REPEAT_US));
        // Nor does a root that can't be used: nothing is said, nothing fails.
        let mut link = EyesLink::on(pai_bus::Bus::new("/dev/null/lvel").unwrap());
        link.permit(true, 0);
        assert!(link.close());
        link.ask_close_receipt(1);
        drop(link);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_close_receipt_is_asked_for_after_the_no_in_one_exact_message() {
        let (root, bus, mut eyes) = eyes_bus("receipt");
        let mut link = EyesLink::on(bus);
        link.permit(true, 0);
        assert!(link.close());
        link.ask_close_receipt(42);
        // The receipt's ask is newer than the no: no repeat comes after it.
        assert_eq!(folded(settled(&mut eyes)), [YES, NO, (false, Some(42))]);
        drop(link);
        assert!(settled(&mut eyes).is_empty());
        drop(eyes);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A no is said three times, 10 ms apart, so one lost on a full queue is
    /// still heard at once; the caller never waits for the repeats; and a
    /// yes said meanwhile stops them, so no no ever follows a newer yes.
    #[test]
    fn a_no_is_said_three_times_10_ms_apart_and_a_newer_yes_stops_the_rest() {
        let (root, bus, mut eyes) = eyes_bus("thrice");
        let mut link = EyesLink::on(bus);
        link.permit(true, 1);
        let started = std::time::Instant::now();
        link.permit(false, 2);
        assert!(
            started.elapsed() < NO_AGAIN_AFTER,
            "the caller waited for a repeat"
        );
        let mut stamps = Vec::new();
        let waited = std::time::Instant::now();
        while stamps.len() < 4 && waited.elapsed() < std::time::Duration::from_secs(2) {
            if let Some(message) = eyes.recv(std::time::Duration::from_millis(100)).unwrap() {
                let grant: pai_msgs::CameraPermit = message.parse().unwrap();
                stamps.push((grant.allowed, message.header.at_us));
            }
        }
        let told: Vec<bool> = stamps.iter().map(|(allowed, _)| *allowed).collect();
        assert_eq!(told, [true, false, false, false]);
        for pair in stamps[1..].windows(2) {
            assert!(
                pair[1].1.saturating_sub(pair[0].1) >= 9_000,
                "repeats 10 ms apart: {stamps:?}"
            );
        }
        // A yes at once after a no: whatever repeat went first, none comes
        // after the yes.
        link.permit(true, 3);
        link.permit(false, 4);
        link.permit(true, 5);
        let told = settled(&mut eyes);
        assert_eq!(folded(told.clone()), [YES, NO, YES], "{told:?}");
        drop((link, eyes));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The grant goes on `voice/camera_permit` as the voice's, declared as
    /// its type with its 1.5 s lifespan, and stamped with this boot's
    /// monotonic clock where the bus knows the boot, so a step of the wall
    /// clock neither ages nor freshens it.
    #[test]
    fn the_grant_is_declared_and_said_as_the_voices() {
        use pai_msgs::CameraPermit;
        let (root, bus, mut eyes) = eyes_bus("declared");
        let mut link = EyesLink::on(bus.clone());
        assert_eq!(
            bus.declaration(CameraPermit::TOPIC).unwrap(),
            Some(CameraPermit::declaration())
        );
        link.permit(true, 0);
        let message = eyes
            .recv(std::time::Duration::from_secs(5))
            .unwrap()
            .unwrap();
        let header = &message.header;
        assert_eq!(header.source, "voice");
        assert_eq!(header.type_name.as_deref(), Some(CameraPermit::TYPE));
        assert_eq!(header.expires_ms, Some(1_500));
        assert_eq!(header.clock.as_deref(), bus.this_boot());
        assert!(!message.expired);
        drop(link);
        drop(eyes);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    /// A full look is never asked of the eyes (#10152), with the bus or
    /// without, a side asked or not; the keeper takes the ask and every yes
    /// or no, and the eyes still hear the yes and no.
    fn a_look_from_the_topic_never_asks_the_eyes_and_the_keeper_hears_the_camera() {
        use pai_msgs::ImageRef;
        let root = std::path::PathBuf::from(format!("/tmp/lt-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let (still, image) = (root.join("look.jpg"), root.join("camera.jpg"));
        let bus = pai_bus::Bus::new(root.join("bus"))
            .unwrap()
            .rescan_every(std::time::Duration::ZERO);
        let mut eyes = bus
            .subscribe_typed(
                pai_msgs::CameraPermit::TOPIC,
                "eyes",
                pai_msgs::CameraPermit::TYPE,
            )
            .unwrap();
        let mut out = bus
            .publisher_declared(ImageRef::TOPIC, &ImageRef::declaration(), "eyes")
            .unwrap();
        let mut link = EyesLink::on(bus.clone());
        link.topic = Some(
            crate::look_topic::TopicLook::start(
                pai_bus::Bus::new(root.join("bus")).unwrap(),
                still.clone(),
                image.clone(),
            )
            .unwrap(),
        );
        link.permit(true, 1);
        assert_eq!(granted(&mut eyes), [YES]);
        link.look_full(21, Some(2_048));
        // A frame as the eyes say it: 1280 by 960, its header only.
        let mut frame = vec![0xff, 0xd8, 0xff, 0xc0, 0, 11, 8, 0x03, 0xc0, 0x05, 0x00];
        frame.extend_from_slice(&[1, 1, 0x11, 0, 0xff, 0xda, 0, 2, 0xff, 0xd9]);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        let id = || {
            std::fs::read(&still)
                .ok()
                .and_then(|jpeg| crate::sight::still_id(&jpeg))
        };
        while id() != Some(21) && std::time::Instant::now() < deadline {
            std::fs::write(&image, &frame).unwrap();
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs_f64();
            let said = ImageRef {
                path: image.to_string_lossy().into_owned(),
                width: 1280,
                height: 960,
                encoding: "jpeg".into(),
                stamp,
            };
            out.publish_json(pai_ipc::monotonic_us(), &said).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(id(), Some(21));
        // Nothing was asked of the eyes.
        assert!(granted(&mut eyes).is_empty());
        // A no: the still is gone before the eyes hear it.
        assert!(link.close());
        assert!(!still.exists());
        assert_eq!(settled(&mut eyes), [NO, NO, NO]);
        // With no keeper, still nothing asked of the eyes, a side asked or not.
        let mut alone = EyesLink::on(bus);
        alone.look_full(22, None);
        alone.look_full(u64::MAX, Some(4_096));
        assert!(granted(&mut eyes).is_empty());
        drop((link, alone, eyes));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_turn_let_through_only_to_be_judged_does_not_make_the_room_busy() {
        let mut room = Attention::default();
        let mut now = 0;
        let mut turn = |room: &mut Attention, id: u64, answered: bool, judged_only: bool| {
            room.observe(Some((id, false)), now);
            if judged_only {
                room.not_counted(id);
            }
            room.observe(Some((id, answered)), now + 1);
            now += 1_000_000;
            room.observe(None, now);
        };
        // Short sounds, each left alone by the model: never busy.
        for id in 1..=5 {
            turn(&mut room, id, false, true);
        }
        assert!(!room.busy());
        // Three things said and not answered are someone else's talk.
        for id in 6..=8 {
            turn(&mut room, id, false, false);
        }
        assert!(room.busy());
        // A short sound in between neither adds to it nor clears it.
        turn(&mut room, 9, false, true);
        assert!(room.busy());
        // An answer clears it.
        turn(&mut room, 10, true, false);
        assert!(!room.busy());
    }

    #[test]
    fn a_gesture_is_asked_of_the_body_in_exactly_this_text() {
        let path = std::env::temp_dir().join(format!("lamp-body-gesture-{}", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let body = UnixDatagram::bind(&path).unwrap();
        body.set_nonblocking(true).unwrap();
        let mut link = BodyLink::to(path.clone()).unwrap();
        link.gesture("nod");
        let mut datagram = [0u8; 64];
        let length = body.recv(&mut datagram).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(&datagram[..length], br#"{"gesture":"nod"}"#);
    }

    #[test]
    fn the_eyes_are_told_yes_twice_a_second_and_no_once_at_once() {
        let (root, bus, mut eyes) = eyes_bus("twice");
        let mut link = EyesLink::on(bus);
        // Every 10 ms for a second and a quarter while permitted, then not.
        for step in 0..125u64 {
            link.permit(true, step * 10_000);
        }
        for step in 125..200u64 {
            link.permit(false, step * 10_000);
        }
        link.permit(true, 2_000_000);
        let told = settled(&mut eyes);
        drop((link, eyes));
        std::fs::remove_dir_all(&root).unwrap();
        // The yes after the no stops its repeats (one may have gone first).
        assert_eq!(folded(told), vec![YES, YES, YES, NO, YES]);
    }

    /// One turn: heard, thought about, perhaps answered, then over.
    fn turn(attention: &mut Attention, now: &mut u64, id: u64, answered: bool) {
        for step in 0..3 {
            *now += 500_000;
            attention.observe(Some((id, answered && step == 2)), *now);
        }
        *now += 500_000;
        attention.observe(None, *now);
    }

    #[test]
    fn the_head_settles_after_two_turns_it_did_not_answer_and_comes_back_for_one_it_does() {
        let mut attention = Attention::default();
        let mut now = 0;
        assert!(!attention.settled());
        turn(&mut attention, &mut now, 1, false);
        assert!(!attention.settled(), "one sentence is not a conversation");
        turn(&mut attention, &mut now, 2, false);
        assert!(attention.settled());
        // Spoken to: the answer arrives and the head is free again at once,
        // while that turn is still in progress.
        attention.observe(Some((3, false)), now + 1);
        assert!(attention.settled());
        attention.observe(Some((3, true)), now + 2);
        assert!(!attention.settled());
        turn(&mut attention, &mut now, 3, true);
        assert!(!attention.settled());
        // One turn replacing another before any answer counts each of them.
        attention.observe(Some((4, false)), now + 3);
        attention.observe(Some((5, false)), now + 4);
        attention.observe(None, now + 5);
        assert!(attention.settled());
    }

    #[test]
    fn a_room_is_busy_after_three_things_unanswered_until_the_lamp_answers_or_it_goes_quiet() {
        let mut room = Attention::default();
        let mut now = 0;
        turn(&mut room, &mut now, 1, false);
        turn(&mut room, &mut now, 2, false);
        assert!(!room.busy(), "a person who paused twice is not a busy room");
        turn(&mut room, &mut now, 3, false);
        assert!(room.busy());
        // The question put to the lamp in that room: busy while it waits
        // for its own answer, and not once the answer has begun.
        room.observe(Some((4, false)), now + 1);
        assert!(room.busy());
        room.observe(Some((4, true)), now + 2);
        assert!(!room.busy());
        turn(&mut room, &mut now, 4, true);
        turn(&mut room, &mut now, 5, false);
        assert!(!room.busy());
        // Left alone for half a minute, it is no longer busy either.
        turn(&mut room, &mut now, 6, false);
        turn(&mut room, &mut now, 7, false);
        assert!(room.busy());
        room.observe(None, now + FORGET_US);
        assert!(!room.busy());
    }

    #[test]
    fn a_room_busy_lately_stays_so_for_three_minutes_after_it_was_last_busy() {
        let mut room = Attention::default();
        let mut now = 0;
        assert!(!room.busy_lately(now));
        for id in 1..=3 {
            turn(&mut room, &mut now, id, false);
        }
        assert!(room.busy() && room.busy_lately(now));
        let busy_at = now;
        // The lamp's own line is heard: an answer, so no longer busy now.
        room.observe(Some((4, true)), busy_at + 1);
        assert!(!room.busy());
        assert!(room.busy_lately(busy_at + 30_000_000));
        assert!(!room.busy_lately(busy_at + 181_000_000));
    }

    #[test]
    fn half_a_minute_of_quiet_gives_the_next_voice_the_head_again() {
        let mut attention = Attention::default();
        for id in 1..=3 {
            attention.observe(Some((id, false)), id * 1_000_000);
            attention.observe(None, id * 1_000_000 + 500_000);
        }
        assert!(attention.settled());
        attention.observe(None, 3_500_000 + FORGET_US - 1);
        assert!(attention.settled());
        attention.observe(None, 3_500_000 + FORGET_US);
        assert!(!attention.settled());
        // A long turn is not quiet.
        let mut attention = Attention::default();
        attention.observe(Some((1, false)), 0);
        attention.observe(None, 1);
        attention.observe(Some((2, false)), 2);
        attention.observe(Some((2, false)), 2 + 2 * FORGET_US);
        attention.observe(None, 3 + 2 * FORGET_US);
        assert!(attention.settled());
    }
    use std::sync::atomic::{AtomicU32, Ordering};

    fn listener() -> (UnixDatagram, PathBuf) {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "lamp-body-{}-{}.sock",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_file(&path);
        let socket = UnixDatagram::bind(&path).unwrap();
        socket.set_nonblocking(true).unwrap();
        (socket, path)
    }

    fn received(socket: &UnixDatagram) -> Vec<String> {
        let mut messages = Vec::new();
        let mut bytes = [0u8; 128];
        while let Ok(length) = socket.recv(&mut bytes) {
            messages.push(String::from_utf8(bytes[..length].to_vec()).unwrap());
        }
        messages
    }

    #[test]
    fn each_mood_is_told_at_once_and_an_unchanged_one_only_now_and_then() {
        let (socket, path) = listener();
        let mut link = BodyLink::to(path.clone()).unwrap();
        link.tell(None, 0, 1_000);
        link.tell(Some(RingPhase::Listening), 90, 1_001);
        // The same mood again within the interval: not repeated.
        link.tell(Some(RingPhase::Listening), 200, 20_000);
        link.tell(Some(RingPhase::Listening), 210, 41_001);
        link.tell(Some(RingPhase::Waiting), 0, 41_002);
        link.tell(Some(RingPhase::Speaking), 255, 41_003);
        assert_eq!(
            received(&socket),
            [
                r#"{"mood":"resting","level":0}"#,
                r#"{"mood":"listening","level":90}"#,
                r#"{"mood":"listening","level":210}"#,
                r#"{"mood":"thinking","level":0}"#,
                r#"{"mood":"speaking","level":255}"#,
            ]
        );
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_body_that_is_not_there_changes_nothing() {
        let (socket, path) = listener();
        drop(socket);
        std::fs::remove_file(&path).unwrap();
        let mut link = BodyLink::to(path).unwrap();
        for at in 0..100 {
            link.tell(Some(RingPhase::Speaking), 255, 1 + at * 50_000);
        }
    }
}
