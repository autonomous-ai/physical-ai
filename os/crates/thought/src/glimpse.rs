//! The camera's newest picture for the stream: `camera/glimpse`, a private call `pai-eyes`
//! serves and `pai-thought` alone may ask (`pai_msgs::camera_glimpse`, #12667). It is asked on a
//! thread of its own, one call at a time, so the step loop never waits on the camera: the loop
//! says when it wants a picture ([`crate::stream::Stream::wants_picture`]) and takes what came at
//! its next tick. A picture is never journaled or printed; the journal says only how many were
//! asked and given, once a minute.
use crate::stream::Frame;
use pai_bus::Bus;
use pai_bus::service::{Attached, Client};
use pai_msgs::camera_glimpse::{GONE, Glimpse, MOST_BYTES, NONE, SERVER, SERVICE, TYPE};
use serde_json::json;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::time::{Duration, Instant};

/// The picture's longest side, in pixels, asked of `camera/glimpse` (the PM's 23:49 on #12464,
/// from the first benchmark: at 512 it read a scene no better).
pub const LONGEST: u32 = 320;
/// The same for the newest picture of a moment, in which the model says where a thing is: it
/// pointed at the thing in 32 of 32 at this size and in 11 of 32 at [`LONGEST`] (Builder 4's
/// count on #12872).
pub const NEWEST: u32 = 800;

/// The most one call may take.
pub const WAIT: Duration = Duration::from_millis(500);
/// The time between two asks, so the last few pictures are a third of a second apart (the PM's
/// 23:49 on #12464).
pub const AT_MOST_EVERY: Duration = Duration::from_millis(333);
/// How often the journal says the counts.
const SAID_EVERY: Duration = Duration::from_secs(60);

/// What one call gave.
#[derive(Clone, PartialEq)]
pub enum Given {
    /// A picture, with all the eyes say of it: when it was taken, not when it came.
    Picture(Frame),
    /// The larger one ([`NEWEST`]) of the picture taken at that time, as a moment is about to show it, or none
    /// when it couldn't be had: then the moment shows the small one.
    Larger(u64, Option<Vec<u8>>),
    /// The camera has none: shut, muted, or its frame stale. The stream sees nothing now.
    NoPicture,
    /// No answer, or one the stream may not show: asked again when due.
    Failed,
}

/// The size only: a picture is never printed.
impl std::fmt::Debug for Given {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Picture(frame) => write!(f, "Picture({} bytes)", frame.jpeg.len()),
            Self::Larger(at_us, jpeg) => {
                write!(
                    f,
                    "Larger({at_us}, {:?} bytes)",
                    jpeg.as_ref().map(Vec::len)
                )
            }
            Self::NoPicture => f.write_str("NoPicture"),
            Self::Failed => f.write_str("Failed"),
        }
    }
}

/// The asking side, held by the step loop.
pub struct Glimpses {
    /// The newest picture, or the larger one of the picture taken then.
    want: SyncSender<Option<u64>>,
    given: Receiver<Given>,
    in_flight: bool,
    /// The answer on its way is let go when it comes ([`Self::forget`]).
    passing: bool,
    asked: Option<Instant>,
}

impl Glimpses {
    /// Asks on a thread of its own, on the bus at `root`, as `source`.
    pub fn start(root: PathBuf, source: &'static str) -> Self {
        Self::start_with(move |calls| {
            let mut client: Option<Client> = None;
            let mut n = 0u64;
            calls.serve(|of_us| {
                if client.is_none() {
                    client = Bus::new(&root)
                        .and_then(|bus| {
                            Client::new_private_from(&bus, SERVICE, TYPE, source, SERVER)
                        })
                        .ok();
                }
                let failed = of_us.map_or(Given::Failed, |at_us| Given::Larger(at_us, None));
                let Some(open) = client.as_mut() else {
                    return failed;
                };
                n += 1;
                // The larger one is of the same frame, so what the eyes measured on it is true of the one shown.
                let ask = match of_us {
                    None => json!({ "longest": LONGEST }),
                    Some(at_us) => json!({"longest": NEWEST, "of_us": at_us}),
                };
                let id = format!("glimpse-{n}");
                let answer = open.call_attached(&id, &ask, None, MOST_BYTES, WAIT);
                if answer.as_ref().is_err_and(|error| !refused(error)) {
                    // Opened afresh at the next ask.
                    client = None;
                }
                answered(answer, of_us)
            });
        })
    }

    /// [`Self::start`] with the thread's work given: a test stands in for the camera.
    pub fn start_with(work: impl FnOnce(Calls) + Send + 'static) -> Self {
        let (want, wanted) = mpsc::sync_channel(1);
        let (give, given) = mpsc::sync_channel(1);
        let started = std::thread::Builder::new()
            .name("glimpse".into())
            .spawn(move || work(Calls { wanted, give }))
            .is_ok();
        Self {
            want,
            given,
            // A thread that never started is never asked.
            in_flight: !started,
            passing: false,
            asked: None,
        }
    }

    /// Asks for a picture, unless a call is on its way or one was asked within
    /// [`AT_MOST_EVERY`].
    pub fn ask(&mut self) {
        if self.in_flight || self.asked.is_some_and(|at| at.elapsed() < AT_MOST_EVERY) {
            return;
        }
        if self.want.try_send(None).is_ok() {
            self.in_flight = true;
            self.asked = Some(Instant::now());
        }
    }

    /// Asks for the larger one of the picture taken at `at_us`, unless a call is on its way: asked again at the
    /// loop's next look. A moment waits for it, so it needn't be a third of a second after the last.
    pub fn ask_larger(&mut self, at_us: u64) {
        if !self.in_flight && self.want.try_send(Some(at_us)).is_ok() {
            self.in_flight = true;
        }
    }

    /// Something was forgotten: a picture asked for before it is never taken, since it would be
    /// timed as it comes, after the forget.
    pub fn forget(&mut self) {
        self.passing = self.in_flight;
    }

    /// What the last call gave, once it has.
    pub fn taken(&mut self) -> Option<Given> {
        match self.given.try_recv() {
            Ok(given) => {
                self.in_flight = false;
                (!std::mem::take(&mut self.passing)).then_some(given)
            }
            Err(TryRecvError::Empty) => None,
            // The thread is gone: never wait on it again.
            Err(TryRecvError::Disconnected) => {
                self.in_flight = true;
                None
            }
        }
    }
}

/// `gate/senses`' reader: on Linux it takes the permission only from the gate's
/// service, as the eyes do (`GateSenses::WRITERS`), so a picture goes only while the camera may
/// be open (blue's privacy read on #12668).
#[cfg(target_os = "linux")]
pub fn permits(bus: &Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    use pai_msgs::GateSenses;
    bus.subscribe_from(
        GateSenses::TOPIC,
        name,
        GateSenses::TYPE,
        GateSenses::WRITERS,
    )
}

/// Off Linux no sender is named, so a writer list would take nothing.
#[cfg(not(target_os = "linux"))]
pub fn permits(bus: &Bus, name: &str) -> std::io::Result<pai_bus::Subscriber> {
    use pai_msgs::GateSenses;
    bus.subscribe_typed(GateSenses::TOPIC, name, GateSenses::TYPE)
}

/// Whether the camera may be open now: the gate's last word is an open younger than its life. A
/// shut ends it at once; with no word yet, it is shut, as the gate starts.
#[derive(Default)]
pub struct Permit {
    until: Option<Instant>,
    /// Somebody sent the lamp to sleep, by the gate's word, and until when that word holds.
    sent_to_sleep: Option<Instant>,
    /// The gate said shut since the last look ([`Self::look`]), whatever it said after that.
    was_shut: bool,
}

/// What one look at the permission says ([`Permit::look`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    /// Pictures may be asked for and shown.
    pub open: bool,
    /// Whatever was seen before goes, and what is on its way: shut now, or shut since the last look, however short.
    pub lets_go: bool,
}

impl Permit {
    /// One word of the gate's, read at `now`: an open holds for `GateSenses::LASTS` from when it
    /// was said, by its stamp on `clock`, not from its reading. A shut ends it, and so does a
    /// word that can't be read.
    pub fn said(&mut self, word: &pai_bus::Message, clock: &pai_bus::Now<'_>, now: Instant) {
        let waited = match word.header.stamp_clock(clock) {
            pai_bus::StampClock::Monotonic => {
                Duration::from_micros(clock.monotonic_us.saturating_sub(word.header.at_us))
            }
            _ => Duration::ZERO,
        };
        let senses = word.parse::<pai_msgs::GateSenses>().ok();
        let senses = senses.filter(|senses| senses.check().is_ok());
        self.was_shut |= !senses.as_ref().is_some_and(|senses| senses.open);
        let until = now + pai_msgs::GateSenses::LASTS.saturating_sub(waited);
        self.until = (senses.as_ref())
            .is_some_and(|senses| senses.open)
            .then_some(until);
        let asleep = |senses: &pai_msgs::GateSenses| {
            !senses.open && senses.why.as_deref() == Some(pai_msgs::GateSenses::PUT_TO_SLEEP)
        };
        self.sent_to_sleep = senses.as_ref().is_some_and(asleep).then_some(until);
    }

    /// The loop's look, once a turn after every word was read: the gate may have said shut and open again since the
    /// last. `eyes_shut` is a person's wish that the lamp doesn't look.
    pub fn look(&mut self, now: Instant, eyes_shut: bool) -> Look {
        let open = self.open(now) && !eyes_shut;
        let was_shut = std::mem::take(&mut self.was_shut);
        Look {
            open,
            lets_go: was_shut || !open,
        }
    }

    /// Whether it sleeps because somebody told it to: not for the slide or a mute.
    pub fn sent_to_sleep(&self, now: Instant) -> bool {
        self.sent_to_sleep.is_some_and(|until| now < until)
    }

    pub fn open(&self, now: Instant) -> bool {
        self.until.is_some_and(|until| now < until)
    }
}

/// The thread's side: each want, and where its answer goes.
pub struct Calls {
    wanted: Receiver<Option<u64>>,
    give: SyncSender<Given>,
}

impl Calls {
    /// Answers each want with `one` (the larger one's time, or none for the newest picture) until the loop is
    /// gone, and says the counts once a minute.
    pub fn serve(self, mut one: impl FnMut(Option<u64>) -> Given) {
        let (mut asked, mut given, mut larger) = (0u64, 0u64, 0u64);
        let mut said = Instant::now();
        while let Ok(of_us) = self.wanted.recv() {
            let answer = one(of_us);
            asked += u64::from(of_us.is_none());
            given += u64::from(matches!(answer, Given::Picture(_)));
            larger += u64::from(matches!(answer, Given::Larger(_, Some(_))));
            if self.give.send(answer).is_err() {
                return;
            }
            if said.elapsed() >= SAID_EVERY {
                eprintln!(
                    "pai-thought: camera/glimpse: {asked} asked, {given} given in the last minute, and {larger} larger ones for a moment"
                );
                (asked, given, larger) = (0, 0, 0);
                said = Instant::now();
            }
        }
    }
}

/// Whether the eyes answered, with a refusal: the call itself went through.
fn refused(error: &std::io::Error) -> bool {
    let why = error.to_string();
    why.contains(NONE) || why.contains(GONE)
}

/// What came of an ask for the newest picture, or for the larger one of the picture taken at `of_us`. With the camera
/// shut, or a person's yes to being looked at taken back, every picture goes, whatever was asked for. A larger one
/// that isn't to be had otherwise ([`GONE`], no answer in time) costs the moment nothing but its size.
pub fn answered(answer: std::io::Result<Attached>, of_us: Option<u64>) -> Given {
    match (answer, of_us) {
        (Err(error), _) if error.to_string().contains(NONE) => Given::NoPicture,
        (Ok((said, attached)), None) => given_of(&said, attached),
        (Err(_), None) => Given::Failed,
        (Ok((said, attached)), Some(at_us)) => match given_of(&said, attached) {
            Given::Picture(frame) if frame.at_us == at_us => Given::Larger(at_us, Some(frame.jpeg)),
            _ => Given::Larger(at_us, None),
        },
        (Err(_), Some(at_us)) => Given::Larger(at_us, None),
    }
}

/// What an answer gives the stream: a picture only when it is a `Glimpse` its check passes,
/// with the JPEGs it says attached, each of at most [`MOST_BYTES`].
pub fn given_of(answer: &serde_json::Value, attached: Option<Vec<u8>>) -> Given {
    let Ok(glimpse) = serde_json::from_value::<Glimpse>(answer.clone()) else {
        return Given::Failed;
    };
    if !glimpse.check() {
        return Given::Failed;
    }
    match attached.and_then(|attached| glimpse.pictures(attached)) {
        Some((jpeg, large)) => Given::Picture(Frame {
            at_us: glimpse.at_us,
            jpeg,
            changed_pct: glimpse.changed_pct,
            large,
            pose: glimpse.pose,
        }),
        None => Given::Failed,
    }
}
