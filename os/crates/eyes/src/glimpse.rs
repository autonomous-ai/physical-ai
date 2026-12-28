//! `camera/glimpse` (`pai_msgs::camera_glimpse`; the PM's 15:15 and 15:17 on
//! #12464): the camera's newest picture, small, for the stream to show its
//! model every few seconds while it is awake.
//!
//! - **The camera loop keeps the newest frame** ([`Shelf::frame`]) as the
//!   camera made it, under the permission's hold it was read under, the same
//!   way `camera/image` keeps its file: a frame read under a hold that has
//!   ended goes at the loop's next turn ([`Shelf::alive`]), and everything
//!   goes when the camera closes ([`Shelf::closed`]). It is in this process's
//!   memory only, never written anywhere.
//! - **A thread of its own answers the call** ([`serve`]): it decodes that
//!   frame at a DCT scale, shrinks it to the longest side asked and encodes
//!   it as a JPEG, so a look never waits on it. The camera's permission is
//!   asked again as it answers: a frame read under a hold that is no longer
//!   the permission's is never given, whether or not the loop has turned. Nothing is decoded or encoded
//!   unless the stream asks, and a frame older than
//!   [`camera_glimpse::FRESH`] is no picture.
//! - **Asked not to look, it gives none** (contract 0.168): each answer needs the yes to seen
//!   activity as `consent/state` holds it now, so taking that yes back ends the
//!   thinking's pictures too. No yes heard is no, as for every reader of it. One picture needs none:
//!   the one the talk asks because a person just asked what only a picture tells (contract 0.402).
//! - **Only `pai-thought`, `pai-control` for an agent that asks to see, and `pai-mind` for the
//!   talk, may ask** ([`camera_glimpse::CALLERS`], the kernel naming each caller), and
//!   the picture goes to who asked alone, attached to the reply: never on a
//!   topic, never in the journal, which says counts only.
use crate::{camera_image, look_decode, permit::Permit, speaking::JointHistory};
use pai_bus::{Bus, service::Server};
use pai_msgs::camera_glimpse::{self, Glimpse, GlimpseAsk, Larger, STREAM, TALK};
use pai_msgs::head_settle::Pose;
use std::{
    io,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant, SystemTime},
};

/// The JPEG quality of a glimpse: small, and enough for a model to read a
/// scene.
pub const QUALITY: u8 = 75;

/// This thread's own name on `consent/state`.
const CONSENT_SUBSCRIBER: &str = "eyes_glimpse_consent";

/// A picture in coarse cells, the mean brightness of each: enough to say how much of it changed,
/// and no picture.
pub const CELLS_WIDE: usize = 16;
pub const CELLS_HIGH: usize = 12;
type Cells = [u8; CELLS_WIDE * CELLS_HIGH];
/// How far a cell's mean brightness (0 to 255) moves to count as changed: above the camera's
/// noise, which a cell's mean takes out. A first number, not measured on a lamp yet.
pub const CELL_STEP: u8 = 8;

/// The mean brightness of each cell of `rgb`.
fn cells(rgb: &[u8], width: usize, height: usize) -> Cells {
    let mut sums = [(0u64, 0u64); CELLS_WIDE * CELLS_HIGH];
    for (at, pixel) in rgb.chunks_exact(3).enumerate().take(width * height) {
        let (x, y) = (at % width, at / width);
        let cell = &mut sums[y * CELLS_HIGH / height * CELLS_WIDE + x * CELLS_WIDE / width];
        cell.0 +=
            (u64::from(pixel[0]) * 77 + u64::from(pixel[1]) * 150 + u64::from(pixel[2]) * 29) >> 8;
        cell.1 += 1;
    }
    sums.map(|(sum, n)| (sum / n.max(1)) as u8)
}

/// Whether the stream asks, which alone moves what [`changed_pct`] counts from. No unit is named off
/// a lamp, where one user runs every part.
fn is_the_stream(unit: Option<&str>) -> bool {
    unit.is_none_or(|unit| unit == STREAM.unit)
}

/// Whether the wish about being watched lets `ask` have a picture: `watches`, or the asking itself, when
/// the talk says that a person just did. From another part that says nothing.
fn wished(ask: GlimpseAsk, unit: Option<&str>, watches: bool) -> bool {
    watches || ask.they_asked && unit.is_none_or(|unit| unit == TALK.unit)
}

/// How much changed between two pictures, in percent of the cells: any change at all is at
/// least 1.
fn changed_pct(before: &Cells, now: &Cells) -> u8 {
    let changed = before
        .iter()
        .zip(now)
        .filter(|(before, now)| before.abs_diff(**now) >= CELL_STEP)
        .count();
    (changed * 100).div_ceil(before.len()) as u8
}

/// The camera's newest frame, as it made it.
#[derive(Default)]
struct Newest {
    jpeg: Vec<u8>,
    /// When it was captured, on the shelf's clock (0: no frame).
    at_us: u64,
    /// The permission's hold it was read under.
    hold: u64,
    /// The frame of the picture the thinking was given last, for its larger one.
    kept: Option<Kept>,
    /// The camera shut, its permission changed hands or the yes to being looked at went since that picture, if only
    /// for a moment: the thinking is told so when it asks for the larger one, and lets go of what it has.
    ended_since: bool,
}

impl Newest {
    /// Every frame goes, as the camera or its permission does.
    fn ended(&mut self) {
        *self = Self {
            ended_since: true,
            ..Self::default()
        };
    }
}

/// A frame kept for the larger picture of it, asked for once a moment is sent (contract 0.535): only while the
/// camera it came from is open under the same hold, for [`camera_glimpse::KEPT`], and for one picture.
struct Kept {
    jpeg: Vec<u8>,
    at_us: u64,
    hold: u64,
}

/// The newest frame, shared by the camera loop that keeps it and the thread
/// that answers the call.
#[derive(Clone)]
pub struct Shelf {
    newest: Arc<Mutex<Newest>>,
    /// What the body said of its joints lately: how it stood at a frame.
    joints: Arc<Mutex<JointHistory>>,
    /// The time its frames are stamped with, and judged fresh by.
    now_us: Arc<dyn Fn() -> u64 + Send + Sync>,
}

/// On the lamp's own clock.
impl Default for Shelf {
    fn default() -> Self {
        Self::on(pai_ipc::monotonic_us)
    }
}

impl Shelf {
    /// One on another clock: a scene's, on which what is said there is stamped too.
    pub fn on(now_us: impl Fn() -> u64 + Send + Sync + 'static) -> Self {
        Self {
            newest: Arc::default(),
            joints: Arc::default(),
            now_us: Arc::new(now_us),
        }
    }

    /// Keep `jpeg`, captured at `captured_us` (0 when the driver gave no
    /// time: now) and read under `hold`, in place of the frame before.
    pub fn frame(&self, jpeg: &[u8], captured_us: u64, hold: u64) {
        let at_us = if captured_us > 0 {
            captured_us
        } else {
            (self.now_us)()
        };
        let mut newest = self.newest.lock().unwrap_or_else(PoisonError::into_inner);
        newest.jpeg.clear();
        newest.jpeg.extend_from_slice(jpeg);
        newest.at_us = at_us;
        newest.hold = hold;
        if newest.kept.take_if(|kept| kept.hold != hold).is_some() {
            newest.ended_since = true;
        }
    }

    /// What the body said of its joints at `at_unix_ms`, beside the frames.
    pub fn joints(&self, joints: &pai_msgs::JointState, at_unix_ms: u64, expired: bool) {
        (self.joints.lock().unwrap_or_else(PoisonError::into_inner))
            .push(joints, at_unix_ms, expired);
    }

    /// How the lamp stood at a frame captured at `at_unix_ms`.
    fn pose_at(&self, at_unix_ms: u64) -> Option<Pose> {
        (self.joints.lock().unwrap_or_else(PoisonError::into_inner)).pose_at(at_unix_ms)
    }

    /// The permission's hold now: a frame kept under another goes at once.
    pub fn alive(&self, held: Option<u64>) {
        let mut newest = self.newest.lock().unwrap_or_else(PoisonError::into_inner);
        if newest.at_us > 0 && held != Some(newest.hold) {
            newest.ended();
        }
    }

    /// The camera closed: the frame goes, its memory with it.
    pub fn closed(&self) {
        (self.newest.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .ended();
    }

    /// The newest frame's bytes and capture time, if it is fresh at `now_us`
    /// and the permission's hold now, `held`, is still the one it was read
    /// under: asked as the call is answered, not only at the camera loop's
    /// next turn, so a camera taken back is never shown a moment later
    /// (Reviewer 1 on #12667). A frame whose hold has ended goes at once.
    fn fresh(&self, now_us: u64, held: Option<u64>) -> Option<(Vec<u8>, u64)> {
        let mut newest = self.newest.lock().unwrap_or_else(PoisonError::into_inner);
        if newest.at_us > 0 && held != Some(newest.hold) {
            newest.ended();
        }
        let fresh = camera_glimpse::FRESH.as_micros() as u64;
        (newest.at_us > 0 && now_us.saturating_sub(newest.at_us) <= fresh)
            .then(|| (newest.jpeg.clone(), newest.at_us))
    }

    /// Keeps the frame of the picture just made for the thinking, in place of the one before. Not when the
    /// camera has shut or changed hands while it was made: with it shut there is no kept frame at all.
    fn keep(&self, jpeg: Vec<u8>, at_us: u64, hold: Option<u64>) {
        let mut newest = self.newest.lock().unwrap_or_else(PoisonError::into_inner);
        let hold = hold.filter(|hold| newest.at_us > 0 && newest.hold == *hold);
        newest.kept = hold.map(|hold| Kept { jpeg, at_us, hold });
        newest.ended_since = newest.kept.is_none();
    }

    /// The kept frame taken at `at_us`, given once, if the permission's hold now is still its own.
    fn kept(&self, at_us: u64, now_us: u64, held: Option<u64>) -> Option<Vec<u8>> {
        self.let_go_of_kept(now_us, held);
        let mut newest = self.newest.lock().unwrap_or_else(PoisonError::into_inner);
        (newest.kept.take_if(|kept| kept.at_us == at_us)).map(|kept| kept.jpeg)
    }

    /// Lets the kept frame go once its hold has ended or nobody would show it any more.
    fn let_go_of_kept(&self, now_us: u64, held: Option<u64>) {
        let most = camera_glimpse::KEPT.as_micros() as u64;
        let mut newest = self.newest.lock().unwrap_or_else(PoisonError::into_inner);
        let ended = (newest.kept.take_if(|kept| held != Some(kept.hold))).is_some();
        newest.ended_since |= ended;
        (newest.kept).take_if(|kept| now_us.saturating_sub(kept.at_us) > most);
    }

    /// Whether the camera is open under the permission's hold now, and has been, with the yes to being looked at,
    /// since the thinking's last picture.
    fn open_since(&self, held: Option<u64>) -> bool {
        let newest = self.newest.lock().unwrap_or_else(PoisonError::into_inner);
        newest.at_us > 0 && held == Some(newest.hold) && !newest.ended_since
    }

    fn keeps(&self) -> bool {
        let newest = self.newest.lock().unwrap_or_else(PoisonError::into_inner);
        newest.kept.is_some()
    }

    fn none_kept(&self) {
        self.newest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .kept = None;
    }

    #[cfg(test)]
    fn kept_bytes(&self) -> usize {
        let newest = self.newest.lock().unwrap();
        newest.kept.as_ref().map_or(0, |kept| kept.jpeg.capacity())
    }
}

/// Bind `camera/glimpse` on `bus` and answer it on a thread of its own from
/// `shelf`, until the bus goes.
/// Each answer is given under the camera's permission as `permit` holds it
/// then, and by the person's yes to being looked at ([`wished`]).
pub fn start(bus: &Bus, shelf: Shelf, permit: Permit) -> io::Result<()> {
    let consent = pai_msgs::ConsentFollow::start(bus, CONSENT_SUBSCRIBER)?;
    let mut server = Server::bind_private(
        bus,
        camera_glimpse::SERVICE,
        camera_glimpse::TYPE,
        crate::bus_out::SOURCE,
        camera_glimpse::CALLERS,
    )?;
    std::thread::Builder::new()
        .name("bus-glimpse".into())
        .spawn(move || {
            serve(&mut server, &shelf, &|| permit.held(), &|| {
                may_look(&consent)
            })
        })?;
    Ok(())
}

/// Whether the person lets the lamp look at them now.
fn may_look(consent: &pai_msgs::ConsentFollow) -> bool {
    consent.allowed(pai_msgs::consent::SEEN_ACTIVITY)
}

/// The calls' counts and the time their pictures took, said once a minute.
#[derive(Default)]
struct Told {
    given: u32,
    none: u32,
    spent: Duration,
    bytes: usize,
}

/// Answer `camera/glimpse` from `shelf` until the bus goes, each frame only
/// while `held()`, the camera's permission's hold now, is still its own, and by whether the lamp
/// `watches()`, as they wish.
pub fn serve(
    server: &mut Server,
    shelf: &Shelf,
    held: &dyn Fn() -> Option<u64>,
    watches: &dyn Fn() -> bool,
) {
    let mut told = Told::default();
    let mut told_at = Instant::now();
    // The picture the stream was given last, in cells, and when it was captured: never the
    // picture itself.
    let mut before: Option<(u64, Cells)> = None;
    loop {
        // While a frame is kept, looked at as often as the yes itself is: it goes with it, not at the next ask.
        let wait = match shelf.keeps() {
            true => pai_msgs::ConsentFollow::WAIT,
            false => Duration::from_secs(1),
        };
        let call = match server.recv(wait) {
            Ok(call) => call,
            Err(error) => {
                eprintln!(
                    "pai-eyes: camera/glimpse: the bus gave an error ({error}); no picture is given until the eyes start again"
                );
                return;
            }
        };
        if told_at.elapsed() >= Duration::from_secs(60) {
            if told.given + told.none > 0 {
                eprintln!(
                    "pai-eyes: camera/glimpse: {} pictures given in the last minute, {} ms each, {} bytes each; {} asked with none to give",
                    told.given,
                    told.spent.as_millis() / u128::from(told.given.max(1)),
                    told.bytes / told.given.max(1) as usize,
                    told.none
                );
            }
            told = Told::default();
            told_at = Instant::now();
        }
        shelf.let_go_of_kept((shelf.now_us)(), held().filter(|_| watches()));
        let Some(call) = call else { continue };
        let began = Instant::now();
        let stream = is_the_stream(call.caller.unit.as_deref());
        let answer = camera_glimpse::asked(&call.body)
            .ok_or_else(|| "a size from 160 to 1280, or none".to_owned())
            .and_then(|ask| {
                if !wished(ask, call.caller.unit.as_deref(), watches()) {
                    return Err(camera_glimpse::NONE.to_owned());
                }
                let (now_us, hold) = ((shelf.now_us)(), held());
                let frame = match ask.of_us {
                    Some(at_us) if stream => {
                        let kept = shelf.kept(at_us, now_us, hold).map(|jpeg| (jpeg, at_us));
                        if kept.is_none() && shelf.open_since(hold) {
                            return Err(camera_glimpse::GONE.to_owned());
                        }
                        kept
                    }
                    Some(_) => None,
                    None => shelf.fresh(now_us, hold),
                };
                let (jpeg, at_us) = frame.ok_or_else(|| camera_glimpse::NONE.to_owned())?;
                let now_unix_us = SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .map_or(0, |since| since.as_micros() as u64);
                let at_unix_ms = (camera_image::stamp(at_us, now_us, now_unix_us) * 1_000.0) as u64;
                let (mut said, mut picture, now) = glimpse(&jpeg, ask.longest, at_us, at_unix_ms)?;
                said.pose = shelf.pose_at(at_unix_ms);
                // One frame in both sizes: what is measured on the one is true of the other.
                if let Some(larger) = ask.larger {
                    let (larger, jpeg, _) = glimpse(&jpeg, larger, at_us, at_unix_ms)?;
                    said.larger = Some(Larger {
                        width: larger.width,
                        height: larger.height,
                        from: picture.len(),
                    });
                    picture.extend(jpeg);
                }
                if stream && ask.of_us.is_none() {
                    let fresh = camera_glimpse::FRESH.as_micros() as u64;
                    said.changed_pct = before
                        .as_ref()
                        .filter(|(was_us, _)| at_us.saturating_sub(*was_us) <= fresh)
                        .map(|(_, was)| changed_pct(was, &now));
                    before = Some((at_us, now));
                    shelf.keep(jpeg, at_us, hold);
                }
                Ok((said, picture))
            });
        match answer {
            Ok((said, picture)) => {
                told.given += 1;
                told.spent += began.elapsed();
                told.bytes += picture.len();
                let body = serde_json::to_value(&said).unwrap_or_default();
                let _ = server.reply_attached(call, Ok(body), Some(picture.as_slice()));
            }
            // The camera is fine and the thinking has its picture still: nothing goes with that.
            Err(why) if why == camera_glimpse::GONE => {
                told.none += 1;
                let _ = server.reply(call, Err(why));
            }
            Err(why) => {
                // A shut camera takes the frame, and what is kept of its light goes with it. So does a taken
                // back yes to being looked at.
                before = None;
                if stream || !watches() {
                    shelf.none_kept();
                }
                told.none += 1;
                let _ = server.reply(call, Err(why));
            }
        }
        server.forget_kept();
    }
}

/// The glimpse of `jpeg`, the camera's frame captured at `at_us`
/// (`at_unix_ms`): decoded at a DCT scale, shrunk to `longest` on its longest
/// side (never enlarged) and encoded at [`QUALITY`].
pub fn glimpse(
    jpeg: &[u8],
    longest: u32,
    at_us: u64,
    at_unix_ms: u64,
) -> Result<(Glimpse, Vec<u8>, Cells), String> {
    let (rgb, width, height) = look_decode::rgb_at_least(jpeg, longest as usize)?;
    let (rgb, width, height) = shrink(&rgb, width, height, longest as usize);
    let (Ok(w16), Ok(h16)) = (u16::try_from(width), u16::try_from(height)) else {
        return Err("a picture too large".to_owned());
    };
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, QUALITY)
        .encode(&rgb, w16, h16, jpeg_encoder::ColorType::Rgb)
        .map_err(|error| format!("jpeg: {error:?}"))?;
    if out.len() > camera_glimpse::MOST_BYTES {
        return Err("a picture too large".to_owned());
    }
    let said = Glimpse {
        width: width as u32,
        height: height as u32,
        at_us,
        at_unix_ms,
        changed_pct: None,
        pose: None,
        larger: None,
    };
    Ok((said, out, cells(&rgb, width, height)))
}

/// `rgb`, `width` by `height`, shrunk to `longest` on its longest side by
/// the mean of the pixels each new one covers, keeping its shape; as it is
/// when it is no longer.
pub fn shrink(rgb: &[u8], width: usize, height: usize, longest: usize) -> (Vec<u8>, usize, usize) {
    let side = width.max(height);
    if side <= longest || longest == 0 {
        return (rgb.to_vec(), width, height);
    }
    let to_w = (width * longest / side).max(1);
    let to_h = (height * longest / side).max(1);
    let mut out = Vec::with_capacity(to_w * to_h * 3);
    for y in 0..to_h {
        let (y0, y1) = (
            y * height / to_h,
            ((y + 1) * height / to_h).max(y * height / to_h + 1),
        );
        for x in 0..to_w {
            let (x0, x1) = (
                x * width / to_w,
                ((x + 1) * width / to_w).max(x * width / to_w + 1),
            );
            let mut sum = [0u32; 3];
            for row in y0..y1 {
                for column in x0..x1 {
                    let at = (row * width + column) * 3;
                    for (channel, total) in sum.iter_mut().enumerate() {
                        *total += u32::from(rgb[at + channel]);
                    }
                }
            }
            let count = ((y1 - y0) * (x1 - x0)) as u32;
            out.extend(sum.map(|total| ((total + count / 2) / count) as u8));
        }
    }
    (out, to_w, to_h)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Asked not to look, the lamp's thinking gets no picture (contract 0.168): only a yes to
    /// seen activity heard from the voice lets one go, and a no takes it away again.
    #[test]
    fn no_picture_is_given_without_the_yes_to_be_looked_at() {
        use pai_msgs::{Consent, ConsentFollow, ConsentState};
        let root = std::env::temp_dir().join(format!("glimpse-consent-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap().boot_id(Some("glimpse-consent"));
        let heard = bus
            .subscribe_typed(ConsentState::TOPIC, CONSENT_SUBSCRIBER, ConsentState::TYPE)
            .unwrap();
        let follow = ConsentFollow::hear(heard).unwrap();
        assert!(!may_look(&follow), "nothing heard yet");
        let mut out = bus
            .publisher_declared(ConsentState::TOPIC, &ConsentState::declaration(), "voice")
            .unwrap();
        out.stamp_monotonic_clock();
        for looking in [true, false, true] {
            let state = ConsentState {
                seen_activity: Consent {
                    allowed: looking,
                    no: !looking,
                    ..Consent::default()
                },
                ..ConsentState::default()
            };
            let began = Instant::now();
            while may_look(&follow) != looking {
                out.publish_json(pai_bus::monotonic_us(), &state).unwrap();
                assert!(began.elapsed() < Duration::from_secs(5), "{looking}");
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Not watching, the one picture a person asked the talk for is given, and the thinking and the
    /// agents have none, whatever they say of who asked.
    #[test]
    fn asked_not_to_watch_only_a_persons_own_question_has_a_picture() {
        for caller in camera_glimpse::CALLERS {
            for they_asked in [true, false] {
                let ask = GlimpseAsk {
                    longest: camera_glimpse::LONGEST,
                    larger: None,
                    of_us: None,
                    they_asked,
                };
                assert!(wished(ask, Some(caller.unit), true));
                assert_eq!(
                    wished(ask, Some(caller.unit), false),
                    they_asked && *caller == TALK,
                    "{} {they_asked}",
                    caller.unit
                );
            }
        }
    }

    /// A JPEG of `width` by `height`, its left half red and its right half
    /// blue, as an encoder makes it.
    fn jpeg(width: u16, height: u16) -> Vec<u8> {
        let rgb: Vec<u8> = (0..usize::from(height))
            .flat_map(|_| {
                (0..usize::from(width)).flat_map(move |x| {
                    if x < usize::from(width) / 2 {
                        [220u8, 30, 30]
                    } else {
                        [30, 60, 220]
                    }
                })
            })
            .collect();
        let mut out = Vec::new();
        jpeg_encoder::Encoder::new(&mut out, 90)
            .encode(&rgb, width, height, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        out
    }

    #[test]
    fn a_frame_is_shrunk_to_the_side_asked_keeping_its_shape() {
        let (said, picture, _) = glimpse(&jpeg(1280, 720), 640, 5, 6).unwrap();
        assert_eq!(
            (said.width, said.height, said.at_us, said.at_unix_ms),
            (640, 360, 5, 6)
        );
        assert!(said.check());
        let decoded = crate::picture::Picture::from_jpeg_full(&picture).unwrap().1;
        assert_eq!((decoded.width, decoded.height), (640, 360));
        // Its halves are still red and blue.
        let at = |x: usize, y: usize| &decoded.rgb[(y * 640 + x) * 3..][..3];
        assert!(
            at(100, 180)[0] > 180 && at(100, 180)[2] < 80,
            "{:?}",
            at(100, 180)
        );
        assert!(
            at(540, 180)[2] > 180 && at(540, 180)[0] < 80,
            "{:?}",
            at(540, 180)
        );
        let (small, _, _) = glimpse(&jpeg(1280, 960), 320, 0, 0).unwrap();
        assert_eq!((small.width, small.height), (320, 240));
    }

    /// The whole frame at its own size, as the talk asks for it, is given whatever it shows: noise
    /// takes the most bytes, and a dark room's picture is half made of it.
    #[test]
    fn a_whole_frame_of_noise_is_not_too_large() {
        let mut seed = 1u32;
        let noise: Vec<u8> = (0..1280 * 960 * 3)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .collect();
        let mut frame = Vec::new();
        jpeg_encoder::Encoder::new(&mut frame, 95)
            .encode(&noise, 1280, 960, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        let (said, picture, _) = glimpse(&frame, camera_glimpse::MOST_SIDE, 0, 0).unwrap();
        assert_eq!((said.width, said.height), (1280, 960));
        assert!(picture.len() > 512 * 1024, "{}", picture.len());
    }

    #[test]
    fn what_changed_is_said_in_percent_of_the_picture() {
        let grey = vec![100u8; 160 * 120 * 3];
        let still = cells(&grey, 160, 120);
        assert_eq!(changed_pct(&still, &still), 0);
        // Noise under the step in every pixel changes nothing.
        let noisy = vec![100 + CELL_STEP - 1; grey.len()];
        assert_eq!(changed_pct(&still, &cells(&noisy, 160, 120)), 0);
        // A hand over one cell of 192 (10 by 10 pixels), then the whole picture.
        let mut hand = grey.clone();
        for y in 0..10 {
            hand[y * 160 * 3..][..30].fill(200);
        }
        assert_eq!(changed_pct(&still, &cells(&hand, 160, 120)), 1);
        assert_eq!(
            changed_pct(&still, &cells(&vec![200; grey.len()], 160, 120)),
            100
        );
    }

    #[test]
    fn a_picture_for_the_talk_or_an_agent_does_not_move_what_changed() {
        for caller in camera_glimpse::CALLERS {
            assert_eq!(is_the_stream(Some(caller.unit)), *caller == STREAM);
        }
    }

    #[test]
    fn a_frame_is_never_enlarged() {
        let (said, _, _) = glimpse(&jpeg(320, 240), 640, 0, 0).unwrap();
        assert_eq!((said.width, said.height), (320, 240));
    }

    #[test]
    fn the_shrink_takes_the_mean_of_what_each_pixel_covers() {
        // Two by two, black and white in a check, shrunk to one: grey.
        let rgb = [0, 0, 0, 255, 255, 255, 255, 255, 255, 0, 0, 0];
        assert_eq!(shrink(&rgb, 2, 2, 1), (vec![128, 128, 128], 1, 1));
        assert_eq!(shrink(&rgb, 2, 2, 2), (rgb.to_vec(), 2, 2));
    }

    /// A scene's clock is far from the computer's: a frame is stamped and judged by the one it was given.
    #[test]
    fn a_frame_is_stamped_and_fresh_by_the_shelfs_own_clock() {
        use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
        let clock = Arc::new(AtomicU64::new(5_000_000));
        let reads = Arc::clone(&clock);
        let shelf = Shelf::on(move || reads.load(SeqCst));
        shelf.frame(b"frame", 0, 7);
        clock.fetch_add(1_000, SeqCst);
        let given = shelf.fresh((shelf.now_us)(), Some(7));
        assert_eq!(given, Some((b"frame".to_vec(), 5_000_000)));
        clock.fetch_add(camera_glimpse::FRESH.as_micros() as u64, SeqCst);
        assert!(shelf.fresh((shelf.now_us)(), Some(7)).is_none());
    }

    #[test]
    fn a_frame_is_given_only_while_fresh_and_held() {
        let shelf = Shelf::default();
        let held = Some(7);
        assert!(
            shelf.fresh(pai_ipc::monotonic_us(), held).is_none(),
            "none kept yet"
        );
        let now = pai_ipc::monotonic_us();
        shelf.frame(b"frame", now, 7);
        assert_eq!(shelf.fresh(now, held), Some((b"frame".to_vec(), now)));
        let stale = now + camera_glimpse::FRESH.as_micros() as u64 + 1;
        assert!(
            shelf.fresh(stale, held).is_none(),
            "older than FRESH is no picture"
        );
        // The same hold keeps it; another, or none, takes it at the loop's turn.
        shelf.alive(Some(7));
        assert!(shelf.fresh(now, held).is_some());
        shelf.alive(Some(8));
        assert!(shelf.fresh(now, held).is_none());
        shelf.frame(b"frame", now, 7);
        shelf.alive(None);
        assert!(shelf.fresh(now, held).is_none());
        // The camera taken back with no turn of the loop since (Reviewer 1 on
        // #12667): the ask is answered no picture, and the frame is gone for
        // the next ask too.
        shelf.frame(b"frame", now, 7);
        assert!(shelf.fresh(now, None).is_none(), "taken back: no picture");
        assert!(shelf.fresh(now, held).is_none(), "and it is gone");
        shelf.frame(b"frame", now, 7);
        assert!(
            shelf.fresh(now, Some(8)).is_none(),
            "another hold: no picture"
        );
        assert!(shelf.newest.lock().unwrap().jpeg.capacity() == 0);
        // A close takes it, and its bytes with it.
        shelf.frame(b"frame", now, 7);
        shelf.closed();
        assert!(shelf.fresh(now, held).is_none());
        assert!(shelf.newest.lock().unwrap().jpeg.capacity() == 0);
    }

    /// The eyes' answers as they go over the bus: a camera's shelf, the hold of its permission now (0 for
    /// none), and one who asks.
    struct Answering {
        shelf: Shelf,
        held: Arc<std::sync::atomic::AtomicU64>,
        /// Whether they let the lamp look at them (1).
        watched: Arc<std::sync::atomic::AtomicU64>,
        client: pai_bus::service::Client,
        asks: u32,
    }

    impl Answering {
        /// The thinking asks.
        fn start(name: &str) -> Self {
            Self::by(name, STREAM, Shelf::default())
        }

        fn by(name: &str, who: pai_bus::Writer, shelf: Shelf) -> Self {
            use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
            let root = std::env::temp_dir().join(format!("glimpse-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            let bus = Bus::new(&root).unwrap().boot_id(Some("glimpse"));
            let (service, ty) = (camera_glimpse::SERVICE, camera_glimpse::TYPE);
            // As the kernel would name them on a lamp.
            let caller = pai_bus::service::Caller {
                uid: 0,
                pid: 1,
                unit: Some(who.unit.into()),
            };
            let mut server = Server::bind_private_for_test(
                &bus,
                service,
                ty,
                "eyes",
                &[pai_bus::Writer::new(who.unit, "root")],
                caller,
            )
            .unwrap();
            let (held, watched) = (Arc::new(AtomicU64::new(7)), Arc::new(AtomicU64::new(1)));
            let (serves, holds, watches) = (shelf.clone(), held.clone(), watched.clone());
            std::thread::spawn(move || {
                let held = || Some(holds.load(SeqCst)).filter(|hold| *hold > 0);
                let watches = || watches.load(SeqCst) == 1;
                serve(&mut server, &serves, &held, &watches);
            });
            let client =
                pai_bus::service::Client::new_private(&bus, service, ty, "thought").unwrap();
            Self {
                shelf,
                held,
                watched,
                client,
                asks: 0,
            }
        }

        fn hold(&self, hold: u64) {
            self.held.store(hold, std::sync::atomic::Ordering::SeqCst);
        }

        /// What an ask is answered: the picture's own words and its JPEGs, or none.
        #[allow(clippy::type_complexity)]
        fn ask(&mut self, body: serde_json::Value) -> Option<(Glimpse, Vec<u8>, Option<Vec<u8>>)> {
            self.asks += 1;
            let (most, within) = (2 * camera_glimpse::MOST_BYTES, Duration::from_secs(5));
            match (self.client).call_attached(
                &format!("ask-{}", self.asks),
                &body,
                None,
                most,
                within,
            ) {
                Ok((said, attached)) => {
                    let said: Glimpse = serde_json::from_value(said).unwrap();
                    let (picture, larger) = said.pictures(attached.unwrap()).unwrap();
                    Some((said, picture, larger))
                }
                Err(error) => {
                    let why = error.to_string();
                    let known = [camera_glimpse::NONE, camera_glimpse::GONE];
                    assert!(known.contains(&why.as_str()), "{why}");
                    None
                }
            }
        }

        /// The word an ask is refused by.
        fn refused(&mut self, body: serde_json::Value) -> String {
            self.asks += 1;
            let (most, within) = (camera_glimpse::MOST_BYTES, Duration::from_secs(5));
            (self.client)
                .call_attached(&format!("ask-{}", self.asks), &body, None, most, within)
                .expect_err("a picture")
                .to_string()
        }
    }

    /// A camera's frame, 1280 by 960, that no other `seed` makes: slopes, edges and noise.
    fn room(seed: u32) -> Vec<u8> {
        static MADE: Mutex<std::collections::BTreeMap<u32, Vec<u8>>> =
            Mutex::new(std::collections::BTreeMap::new());
        let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
        made.entry(seed).or_insert_with(|| drawn(seed)).clone()
    }

    fn drawn(seed: u32) -> Vec<u8> {
        let mut noise = seed;
        let rgb: Vec<u8> = (0..960u32)
            .flat_map(|y| (0..1280u32).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let grain = (noise >> 29) as u8;
                let edge = if (x / (37 + seed) + y / 53).is_multiple_of(2) {
                    60
                } else {
                    0
                };
                [
                    (x * 180 / 1280) as u8 + edge + grain,
                    (y * 180 / 960) as u8 + edge + grain,
                    ((x + y + seed * 40) % 180) as u8 + edge + grain,
                ]
            })
            .collect();
        let mut out = Vec::new();
        jpeg_encoder::Encoder::new(&mut out, 90)
            .encode(&rgb, 1280, 960, jpeg_encoder::ColorType::Rgb)
            .unwrap();
        out
    }

    /// The large picture made when it is asked for is, byte for byte, the one that came beside the small one:
    /// of the same frame, though the camera has gone on since.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_large_picture_asked_for_later_is_the_same_to_the_byte() {
        let mut eyes = Answering::start("same");
        for seed in 1..=3 {
            eyes.shelf.frame(&room(seed), pai_ipc::monotonic_us(), 7);
            let both = eyes
                .ask(serde_json::json!({"longest": 320, "larger": 800}))
                .unwrap();
            let (small, picture, none) = eyes.ask(serde_json::json!({"longest": 320})).unwrap();
            assert_eq!((&picture, none), (&both.1, None));
            // The camera's next frame, before the large one is asked for.
            eyes.shelf
                .frame(&room(seed + 100), pai_ipc::monotonic_us(), 7);
            let ask = serde_json::json!({"longest": 800, "of_us": small.at_us});
            let (large, picture, _) = eyes.ask(ask).unwrap();
            assert!(
                Some(&picture) == both.2.as_ref(),
                "another picture, frame {seed}"
            );
            assert_eq!((large.width, large.height), (800, 600));
            assert_eq!(large.at_us, small.at_us);
            assert!(large.at_unix_ms.abs_diff(small.at_unix_ms) < 50);
        }
    }

    impl Answering {
        /// The thinking is given a small picture, and the ask for its large one is named: a frame is kept.
        fn given(&mut self) -> serde_json::Value {
            self.hold(7);
            self.shelf.frame(&room(1), pai_ipc::monotonic_us(), 7);
            let (small, ..) = self.ask(serde_json::json!({"longest": 320})).unwrap();
            assert!(self.shelf.kept_bytes() > 0, "nothing kept");
            // The camera goes on.
            self.shelf.frame(&room(2), pai_ipc::monotonic_us(), 7);
            serde_json::json!({"longest": 800, "of_us": small.at_us})
        }
    }

    /// The camera's permission ends with a frame kept for its large picture: it is gone, and nothing is made of it
    /// afterwards, also when the permission comes back.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_kept_frame_goes_with_the_cameras_permission() {
        let mut eyes = Answering::start("hold");
        type Ends = (&'static str, fn(&Answering));
        let ends: [Ends; 6] = [
            // Taken back, with no turn of the camera's loop since.
            ("taken back", |eyes| eyes.hold(0)),
            ("another hold", |eyes| eyes.hold(8)),
            ("another hold's frame", |eyes| {
                eyes.hold(8);
                eyes.shelf.frame(b"frame", pai_ipc::monotonic_us(), 8);
            }),
            ("the loop heard it", |eyes| eyes.shelf.alive(None)),
            ("camera shut", |eyes| eyes.shelf.closed()),
            ("asked not to look", |eyes| {
                eyes.watched.store(0, std::sync::atomic::Ordering::SeqCst);
            }),
        ];
        for (how, end) in ends {
            let large = eyes.given();
            assert!(eyes.ask(large).is_some(), "{how}: kept until then");
            let large = eyes.given();
            end(&eyes);
            assert!(eyes.ask(large.clone()).is_none(), "{how}: a picture of it");
            assert_eq!(eyes.shelf.kept_bytes(), 0, "{how}: still in memory");
            // Back with everything as it was, and a new frame: not the old one.
            eyes.watched.store(1, std::sync::atomic::Ordering::SeqCst);
            eyes.hold(7);
            eyes.shelf.frame(&room(3), pai_ipc::monotonic_us(), 7);
            assert!(eyes.ask(large).is_none(), "{how}: back with the permission");
        }
    }

    /// With the camera shut there is no kept frame at all, not one, whenever it shuts.
    #[cfg(target_os = "linux")]
    #[test]
    fn with_the_camera_shut_no_frame_is_kept() {
        let mut eyes = Answering::start("shut");
        eyes.given();
        // At once, with nobody asking.
        eyes.shelf.closed();
        assert_eq!(eyes.shelf.kept_bytes(), 0);
        // Asked while it is shut: none, and none kept.
        assert!(eyes.ask(serde_json::json!({"longest": 320})).is_none());
        assert_eq!(eyes.shelf.kept_bytes(), 0);
        // It shuts while the small picture is being made.
        let now = pai_ipc::monotonic_us();
        eyes.shelf.frame(b"frame", now, 7);
        let (jpeg, at_us) = eyes.shelf.fresh(now, Some(7)).unwrap();
        eyes.shelf.closed();
        eyes.shelf.keep(jpeg.clone(), at_us, Some(7));
        assert_eq!(eyes.shelf.kept_bytes(), 0);
        // And has opened again under another hold by then.
        eyes.shelf.frame(b"frame", now, 8);
        eyes.shelf.keep(jpeg.clone(), at_us, Some(7));
        assert_eq!(eyes.shelf.kept_bytes(), 0);
        // Opened under another hold with one kept: gone at once, before anybody asks or looks.
        let shelf = Shelf::default();
        shelf.frame(b"frame", now, 7);
        shelf.keep(jpeg, now, Some(7));
        assert!(shelf.kept_bytes() > 0);
        shelf.frame(b"frame", now, 8);
        assert_eq!(shelf.kept_bytes(), 0);
    }

    /// The kept frame is for one picture, and goes when nobody would show it any more, asked for or not.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_kept_frame_is_given_once_and_only_while_a_moment_would_show_it() {
        use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
        let mut eyes = Answering::start("once");
        let large = eyes.given();
        assert!(eyes.ask(large.clone()).is_some());
        assert_eq!(eyes.shelf.kept_bytes(), 0);
        assert!(eyes.ask(large).is_none());

        let clock = Arc::new(AtomicU64::new(5_000_000));
        let reads = Arc::clone(&clock);
        let shelf = Shelf::on(move || reads.load(SeqCst));
        let mut eyes = Answering::by("kept", STREAM, shelf);
        eyes.shelf.frame(&room(1), 0, 7);
        assert!(eyes.ask(serde_json::json!({"longest": 320})).is_some());
        assert!(eyes.shelf.kept_bytes() > 0);
        clock.fetch_add(camera_glimpse::KEPT.as_micros() as u64 + 1, SeqCst);
        let began = Instant::now();
        while eyes.shelf.kept_bytes() > 0 {
            assert!(began.elapsed() < Duration::from_secs(5), "still kept");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// sim-2's hard cases. An ask for a frame that isn't kept any more, with the camera fine, is refused by a word of
    /// its own, so that nobody takes it for a shut camera, and costs the thinking nothing it still has.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_frame_that_is_gone_is_no_shut_camera_and_takes_nothing_with_it() {
        let mut eyes = Answering::start("gone");
        let ask = |of_us: u64| serde_json::json!({"longest": 800, "of_us": of_us});
        for wrong in [1, u64::MAX / 2] {
            let good = eyes.given();
            assert_eq!(eyes.refused(ask(wrong)), camera_glimpse::GONE);
            assert!(
                eyes.ask(good).is_some(),
                "asked for {wrong}, the good one is gone"
            );
        }
        // A newer small one was made and never came to the thinking, which asks for the older.
        let older = eyes.given();
        let (newer, ..) = eyes.ask(serde_json::json!({"longest": 320})).unwrap();
        assert_eq!(eyes.refused(older), camera_glimpse::GONE);
        assert!(eyes.ask(ask(newer.at_us)).is_some());
        // Given, and never came: asked for again.
        let once = eyes.given();
        assert!(eyes.ask(once.clone()).is_some());
        assert_eq!(eyes.refused(once), camera_glimpse::GONE);
        // With the camera shut, or its permission taken back, it is no picture, as every ask is.
        let shut = eyes.given();
        eyes.shelf.closed();
        assert_eq!(eyes.refused(shut), camera_glimpse::NONE);
        let taken_back = eyes.given();
        eyes.hold(0);
        assert_eq!(eyes.refused(taken_back), camera_glimpse::NONE);
        // Also when all is well again by the time it asks, and a new frame there: what it has is of before.
        let shut = eyes.given();
        eyes.shelf.closed();
        eyes.shelf.frame(&room(3), pai_ipc::monotonic_us(), 7);
        assert_eq!(eyes.refused(shut), camera_glimpse::NONE);
        let changed_hands = eyes.given();
        eyes.hold(8);
        eyes.shelf.frame(&room(3), pai_ipc::monotonic_us(), 8);
        assert_eq!(eyes.refused(changed_hands), camera_glimpse::NONE);
        // And with its next picture that is over.
        eyes.given();
        assert_eq!(eyes.refused(ask(1)), camera_glimpse::GONE);
    }

    /// sim-2's: the yes to being looked at goes, with nobody asking, and comes back. The kept frame went with it.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_kept_frame_goes_when_the_yes_goes_and_not_at_the_next_ask() {
        use std::sync::atomic::Ordering::SeqCst;
        let mut eyes = Answering::start("yes");
        eyes.given();
        let large = eyes.given();
        eyes.watched.store(0, SeqCst);
        let began = Instant::now();
        while eyes.shelf.kept_bytes() > 0 {
            assert!(began.elapsed() < Duration::from_millis(600), "still kept");
            std::thread::sleep(Duration::from_millis(10));
        }
        eyes.watched.store(1, SeqCst);
        let why = eyes.refused(large);
        assert_eq!(
            why,
            camera_glimpse::NONE,
            "the thinking keeps its small ones"
        );
    }

    /// 100 moments as the lamp makes them: a small picture, then the large one of its frame, over the bus, each timed.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "a measurement"]
    fn a_hundred_moments_timed() {
        let mut eyes = Answering::start("time");
        let frames: Vec<Vec<u8>> = (1..=10).map(room).collect();
        for round in 1..=3 {
            let (mut small, mut large) = (Vec::new(), Vec::new());
            for n in 0..100 {
                eyes.shelf
                    .frame(&frames[n % 10], pai_ipc::monotonic_us(), 7);
                let began = Instant::now();
                let (said, ..) = eyes.ask(serde_json::json!({"longest": 320})).unwrap();
                small.push(began.elapsed().as_secs_f64() * 1e3);
                let began = Instant::now();
                let ask = serde_json::json!({"longest": 800, "of_us": said.at_us});
                eyes.ask(ask).expect("no large picture");
                large.push(began.elapsed().as_secs_f64() * 1e3);
            }
            for (name, mut took) in [("small", small), ("large", large)] {
                took.sort_by(f64::total_cmp);
                let late = took.iter().filter(|ms| **ms >= 500.0).count();
                println!(
                    "round {round} {name}: middle {:.1} ms, 95th {:.1}, longest {:.1}; 500 ms or more: {late} of 100",
                    took[50], took[95], took[99]
                );
            }
        }
    }

    /// Nobody but the thinking has a frame kept for them, nor is given the one kept for it.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_frame_is_kept_for_the_thinking_alone() {
        for (n, who) in camera_glimpse::CALLERS.iter().enumerate() {
            if *who == STREAM {
                continue;
            }
            let mut eyes = Answering::by(&format!("o{n}"), *who, Shelf::default());
            let now = pai_ipc::monotonic_us();
            eyes.shelf.frame(&room(1), now, 7);
            assert!(eyes.ask(serde_json::json!({"longest": 320})).is_some());
            assert_eq!(eyes.shelf.kept_bytes(), 0, "{}", who.unit);
            eyes.shelf.keep(room(1), now, Some(7));
            let ask = serde_json::json!({"longest": 800, "of_us": now});
            assert!(eyes.ask(ask).is_none(), "{}", who.unit);
            // Refused, it takes nothing from the thinking either.
            assert!(eyes.shelf.kept_bytes() > 0, "{}", who.unit);
        }
    }

    #[test]
    fn only_the_stream_the_agents_door_and_the_talk_may_ask_and_only_the_eyes_answer() {
        assert_eq!(
            camera_glimpse::CALLERS,
            &[
                pai_bus::Writer::new("pai-thought.service", "root"),
                pai_bus::Writer::new("pai-control.service", "pai"),
                pai_bus::Writer::new("pai-mind.service", "pai"),
            ]
        );
        assert_eq!(
            camera_glimpse::SERVER,
            &[pai_bus::Writer::new("pai-eyes.service", "pai")]
        );
    }
}
