//! The camera's newest picture for the stream: `camera/glimpse`, a private call `pai-eyes`
//! serves and `pai-thought` alone may ask (`pai_msgs::camera_glimpse`, #12667). It is asked on a
//! thread of its own, one call at a time, so the step loop never waits on the camera: the loop
//! says when it wants a picture ([`crate::stream::Stream::wants_picture`]) and takes what came at
//! its next tick. A picture is never journaled or printed; the journal says only how many were
//! asked and given, once a minute.
use pai_bus::Bus;
use pai_bus::service::Client;
use pai_msgs::camera_glimpse::{Glimpse, MOST_BYTES, NONE, SERVER, SERVICE, TYPE};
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
#[derive(Clone, PartialEq, Eq)]
pub enum Given {
    /// A picture, its JPEG, and how much of it changed since the one before (in percent; none
    /// when there was none before it). And the same view larger ([`NEWEST`]), if the eyes gave it.
    Picture(Vec<u8>, Option<u8>, Option<Vec<u8>>),
    /// The camera has none: shut, muted, or its frame stale. The stream sees nothing now.
    NoPicture,
    /// No answer, or one the stream may not show: asked again when due.
    Failed,
}

/// The size only: a picture is never printed.
impl std::fmt::Debug for Given {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Picture(jpeg, ..) => write!(f, "Picture({} bytes)", jpeg.len()),
            Self::NoPicture => f.write_str("NoPicture"),
            Self::Failed => f.write_str("Failed"),
        }
    }
}

/// The asking side, held by the step loop.
pub struct Glimpses {
    want: SyncSender<()>,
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
            calls.serve(|| {
                if client.is_none() {
                    client = Bus::new(&root)
                        .and_then(|bus| {
                            Client::new_private_from(&bus, SERVICE, TYPE, source, SERVER)
                        })
                        .ok();
                }
                let Some(open) = client.as_mut() else {
                    return Given::Failed;
                };
                n += 1;
                let mut one = |id: String, longest: u32| {
                    open.call_attached(&id, &json!({ "longest": longest }), None, MOST_BYTES, WAIT)
                };
                match one(format!("glimpse-{n}"), LONGEST) {
                    Ok((answer, attached)) => match given_of(&answer, attached) {
                        // Without the larger one the small one goes, as it did before.
                        Given::Picture(jpeg, changed_pct, _) => {
                            let large = one(format!("glimpse-{n}-newest"), NEWEST);
                            let large = match large.map(|(answer, jpeg)| given_of(&answer, jpeg)) {
                                Ok(Given::Picture(jpeg, ..)) => Some(jpeg),
                                _ => None,
                            };
                            Given::Picture(jpeg, changed_pct, large)
                        }
                        given => given,
                    },
                    Err(error) if error.to_string().contains(NONE) => Given::NoPicture,
                    Err(_) => {
                        // Opened afresh at the next ask.
                        client = None;
                        Given::Failed
                    }
                }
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
        if self.want.try_send(()).is_ok() {
            self.in_flight = true;
            self.asked = Some(Instant::now());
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
        let until = now + pai_msgs::GateSenses::LASTS.saturating_sub(waited);
        self.until = (senses.as_ref())
            .is_some_and(|senses| senses.open)
            .then_some(until);
        let asleep = |senses: &pai_msgs::GateSenses| {
            !senses.open && senses.why.as_deref() == Some(pai_msgs::GateSenses::PUT_TO_SLEEP)
        };
        self.sent_to_sleep = senses.as_ref().is_some_and(asleep).then_some(until);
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
    wanted: Receiver<()>,
    give: SyncSender<Given>,
}

impl Calls {
    /// Answers each want with `one` until the loop is gone, and says the counts once a minute.
    pub fn serve(self, mut one: impl FnMut() -> Given) {
        let (mut asked, mut given) = (0u64, 0u64);
        let mut said = Instant::now();
        while self.wanted.recv().is_ok() {
            let answer = one();
            asked += 1;
            given += u64::from(matches!(answer, Given::Picture(..)));
            if self.give.send(answer).is_err() {
                return;
            }
            if said.elapsed() >= SAID_EVERY {
                eprintln!(
                    "pai-thought: camera/glimpse: {asked} asked, {given} given in the last minute"
                );
                (asked, given) = (0, 0);
                said = Instant::now();
            }
        }
    }
}

/// What an answer gives the stream: a picture only when it is a `Glimpse` its check passes,
/// with a JPEG of at most [`MOST_BYTES`] attached.
pub fn given_of(answer: &serde_json::Value, attached: Option<Vec<u8>>) -> Given {
    let Ok(glimpse) = serde_json::from_value::<Glimpse>(answer.clone()) else {
        return Given::Failed;
    };
    match attached {
        Some(jpeg) if glimpse.check() && !jpeg.is_empty() && jpeg.len() <= MOST_BYTES => {
            Given::Picture(jpeg, glimpse.changed_pct, None)
        }
        _ => Given::Failed,
    }
}
