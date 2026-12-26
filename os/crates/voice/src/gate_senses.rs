//! The gate's word on capture: `gate/senses` from `pai-gate`
//! (`docs/brain-v3-contract.md`, "A person's mute, and what the senses may
//! take", 0.29; Scholes on #11876, 21 Dec 12:59).
//!
//! - **And, never instead.** On the Controls privacy route the voice opens
//!   its microphones and the camera only when its own reading (the slide and
//!   its own mute, exactly as before) and a fresh `gate/senses` both say
//!   open. Its own path still closes first, so closing is never slower than
//!   before; only opening can wait on the gate.
//! - **Fresh, and the gate's.** A value is taken only from
//!   `pai-gate.service` as `pai` ([`GateSenses::WRITERS`], the bus's writer
//!   check), and is good for [`GateSenses::LASTS`] after it was read, timed
//!   on this host's clock as it arrives. Nothing heard yet, a value gone
//!   stale, one that can't be read or one that says shut: closed. So a gate
//!   that is down, killed or replaced by another writer leaves the
//!   microphones and the camera closed until a fresh `open` comes.
//! - **Closed the way a mute closes.** A shut gate ends a conversation by
//!   the mute's own path (the controller's revocation published first, the
//!   eyes told no, the run's workers closed), and the wait between runs
//!   opens again only once the gate says open ([`Senses::open`]). It is
//!   never the person's mute: nothing here writes the mute record or says
//!   `voice/mute`, so the gate, which follows `voice/mute`, never keeps a
//!   shut of its own as a person's mute.
//! - **Only where the gate can open.** On the direct GPIO route the slide is
//!   read by the voice alone and the gate says `slide_elsewhere` for ever, so
//!   the reader is started only on the Controls route ([`Senses::start`]);
//!   until then nothing is asked of the gate.
use pai_bus::{Bus, Subscriber};
use pai_msgs::GateSenses;
use std::{
    io,
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

/// The name the voice reads `gate/senses` under.
pub const READER: &str = "voice_gate";
/// How long one read waits before the reader looks at the time again, so a
/// gate gone silent is said within this of going stale.
const LOOK_EVERY: Duration = Duration::from_millis(100);
/// A subscription that failed is tried again this often, closed meanwhile.
const RETRY_EVERY: Duration = Duration::from_secs(1);
/// How long a run leaves a shut to the voice's own reading, when the voice
/// reads that reason itself ([`own_path`]): its own path, a hop shorter, then
/// ends the run as the slide's or the person's mute, with what that does (an
/// onboarding step's close among it), and only if it hasn't by then does the
/// gate end it. Ten times what the voice's own slide reading takes.
pub const OWN_PATH_FIRST_US: u64 = 1_000_000;

/// Whether the voice's own reading closes on this shut too: the slide, and a
/// person's mute or sleep, which the gate follows from `voice/mute`.
fn own_path(why: &str) -> bool {
    matches!(why, "slide" | "muted" | "put_to_sleep")
}

/// What the voice's capture asks of the gate now, for the journal and the
/// run's record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Word {
    /// Not asked: the reader isn't started (the direct GPIO route, a test).
    NotAsked,
    /// A fresh `open`.
    Open,
    /// A fresh `shut`, with its why (`slide`, `muted`, `controls_gone`, ...).
    Shut(String),
    /// Nothing from the gate yet.
    Unheard,
    /// The newest is older than [`GateSenses::LASTS`].
    Stale,
}

impl Word {
    /// Whether capture may open on this word.
    pub fn open(&self) -> bool {
        matches!(self, Self::NotAsked | Self::Open)
    }

    /// The word as the journal and a record say it.
    pub fn said(&self) -> String {
        match self {
            Self::NotAsked => "not asked".to_owned(),
            Self::Open => "open".to_owned(),
            Self::Shut(why) => format!("shut ({why})"),
            Self::Unheard => "unheard".to_owned(),
            Self::Stale => "stale".to_owned(),
        }
    }
}

#[derive(Debug, Default)]
struct Newest {
    /// When it was read, on this host's monotonic clock.
    at_us: u64,
    open: bool,
    why: Option<String>,
    /// When the gate began saying this shut, with this why: its republishes
    /// keep it, a change of why or a gap past [`GateSenses::LASTS`] begins it again.
    shut_since_us: u64,
}

#[derive(Debug, Default)]
struct Shared {
    /// Capture waits on the gate: the reader was started.
    asked: AtomicBool,
    /// When the newest value said open, as read; 0 when it said shut, could
    /// not be read, or none came. The one thing [`Senses::open`] reads, so a
    /// look from the conversation's loop takes no lock.
    open_at_us: AtomicU64,
    newest: Mutex<Option<Newest>>,
}

/// The voice's reading of `gate/senses`, shared by the wait and the runs.
#[derive(Clone, Debug, Default)]
pub struct Senses(Arc<Shared>);

static PROCESS: OnceLock<Senses> = OnceLock::new();

impl Senses {
    /// The voice's own.
    pub fn process() -> Self {
        PROCESS.get_or_init(Self::default).clone()
    }

    /// From now on capture waits on the gate, read on the bus at `root` on a
    /// thread of its own: closed until a fresh `open` is heard. Started once;
    /// a second start changes nothing.
    pub fn start(&self, root: PathBuf) {
        if self.0.asked.swap(true, Ordering::AcqRel) {
            return;
        }
        eprintln!(
            "pai-voice: capture also waits on gate/senses from pai-gate.service: closed until it says open"
        );
        let senses = self.clone();
        let started = thread::Builder::new()
            .name("voice-gate".into())
            .spawn(move || senses.read(root));
        if let Err(error) = started {
            // Never started: never heard, so capture stays closed.
            eprintln!(
                "pai-voice: the gate/senses reader could not start ({error}): the microphones and the camera stay closed"
            );
        }
    }

    /// Whether capture may open at `now_us` on the gate's word: always where
    /// it isn't asked; else only on a fresh `open`.
    pub fn open(&self, now_us: u64) -> bool {
        if !self.0.asked.load(Ordering::Acquire) {
            return true;
        }
        let at_us = self.0.open_at_us.load(Ordering::Acquire);
        fresh(at_us, now_us)
    }

    /// Whether the gate holds a run's capture shut at `now_us`: as
    /// [`Self::open`] says, except that a fresh shut the voice's own reading
    /// closes on too ([`own_path`]: the slide, a person's mute or sleep) is
    /// left to that reading for [`OWN_PATH_FIRST_US`] from when it began, so
    /// the slide's mute stays the slide's whichever word reaches the voice
    /// first. Unheard, stale, unreadable and every other why hold at once.
    pub fn holds(&self, now_us: u64) -> bool {
        if self.open(now_us) {
            return false;
        }
        let newest = self.0.newest.lock().unwrap_or_else(PoisonError::into_inner);
        !newest.as_ref().is_some_and(|newest| {
            !newest.open
                && fresh(newest.at_us, now_us)
                && newest.why.as_deref().is_some_and(own_path)
                && now_us.saturating_sub(newest.shut_since_us) < OWN_PATH_FIRST_US
        })
    }

    /// The gate's word at `now_us`, for the journal and a record.
    pub fn word(&self, now_us: u64) -> Word {
        if !self.0.asked.load(Ordering::Acquire) {
            return Word::NotAsked;
        }
        let newest = self.0.newest.lock().unwrap_or_else(PoisonError::into_inner);
        match newest.as_ref() {
            None => Word::Unheard,
            Some(newest) if !fresh(newest.at_us, now_us) => Word::Stale,
            Some(Newest { open: true, .. }) => Word::Open,
            Some(Newest { why, .. }) => {
                Word::Shut(why.clone().unwrap_or_else(|| "unreadable".to_owned()))
            }
        }
    }

    /// A value read at `at_us`: `Some` as the gate said it, `None` when it
    /// could not be read, which is a shut.
    pub(crate) fn heard(&self, senses: Option<&GateSenses>, at_us: u64) {
        // 0 is "never": a clock read as 0 is taken as its first microsecond.
        let at_us = at_us.max(1);
        let open = senses.is_some_and(|senses| senses.open);
        let why = match senses {
            Some(senses) => senses.why.clone(),
            None => Some("unreadable".to_owned()),
        };
        // Shut first, then the record: a look between the two never opens
        // on a shut value.
        if !open {
            self.0.open_at_us.store(0, Ordering::Release);
        }
        let mut newest = self.0.newest.lock().unwrap_or_else(PoisonError::into_inner);
        let shut_since_us = match newest.as_ref() {
            Some(was) if !open && !was.open && was.why == why && fresh(was.at_us, at_us) => {
                was.shut_since_us
            }
            _ => at_us,
        };
        *newest = Some(Newest {
            at_us,
            open,
            why,
            shut_since_us,
        });
        drop(newest);
        if open {
            self.0.open_at_us.store(at_us, Ordering::Release);
        }
    }

    /// For a test: asked, as [`Self::start`] makes it, with no reader.
    #[cfg(test)]
    pub(crate) fn asked_for_test() -> Self {
        let senses = Self::default();
        senses.0.asked.store(true, Ordering::Release);
        senses
    }

    fn read(&self, root: PathBuf) {
        let mut said = None;
        let mut failed = None;
        loop {
            match subscribe(&root) {
                Ok(mut subscriber) => {
                    failed = None;
                    if let Err(error) = self.take(&mut subscriber, &mut said) {
                        eprintln!(
                            "pai-voice: gate/senses could not be read ({error}): closed, subscribed again"
                        );
                    }
                }
                Err(error) => {
                    self.say_change(&mut said);
                    // Said once for each fault, not each second.
                    let why = error.to_string();
                    if failed.as_ref() != Some(&why) {
                        eprintln!(
                            "pai-voice: gate/senses could not be subscribed ({why}): closed, tried again every {} s",
                            RETRY_EVERY.as_secs()
                        );
                        failed = Some(why);
                    }
                }
            }
            // Whatever ended the reads, nothing stale can open meanwhile: a
            // value is good only for `GateSenses::LASTS` from when it was read.
            thread::sleep(RETRY_EVERY);
        }
    }

    fn take(&self, subscriber: &mut Subscriber, said: &mut Option<Word>) -> io::Result<()> {
        loop {
            if let Some(message) = subscriber.recv(LOOK_EVERY)? {
                let at_us = pai_ipc::monotonic_us();
                let senses = message
                    .parse::<GateSenses>()
                    .ok()
                    .filter(|senses| senses.check().is_ok());
                self.heard(senses.as_ref(), at_us);
            }
            self.say_change(said);
        }
    }

    /// The journal says each change of the word, a gate gone stale too.
    fn say_change(&self, said: &mut Option<Word>) {
        let word = self.word(pai_ipc::monotonic_us());
        if said.as_ref() == Some(&word) {
            return;
        }
        if word.open() {
            eprintln!("pai-voice: gate/senses open: capture may open with the voice's own yes");
        } else {
            eprintln!(
                "pai-voice: gate/senses {}: the microphones and the camera stay closed until it says open",
                word.said()
            );
        }
        *said = Some(word);
    }
}

/// Whether a value read at `at_us` (0: none) is still good at `now_us`.
fn fresh(at_us: u64, now_us: u64) -> bool {
    at_us != 0 && now_us.saturating_sub(at_us) < GateSenses::LASTS.as_micros() as u64
}

fn subscribe(root: &std::path::Path) -> io::Result<Subscriber> {
    Bus::new(root)?.subscribe_from(
        GateSenses::TOPIC,
        READER,
        GateSenses::TYPE,
        GateSenses::WRITERS,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(open: bool, why: Option<&str>) -> GateSenses {
        GateSenses {
            open,
            why: why.map(str::to_owned),
        }
    }

    const LASTS_US: u64 = GateSenses::LASTS.as_micros() as u64;

    /// Not started, nothing is asked of the gate: the direct GPIO route and
    /// a test of the voice without a gate open as before.
    #[test]
    fn not_asked_is_as_before() {
        let senses = Senses::default();
        assert!(senses.open(5));
        assert_eq!(senses.word(5), Word::NotAsked);
    }

    /// Asked and nothing heard: closed (the boot's first wait, a gate that
    /// never started).
    #[test]
    fn asked_and_unheard_is_closed() {
        let senses = Senses::asked_for_test();
        assert!(!senses.open(10_000_000));
        assert_eq!(senses.word(10_000_000), Word::Unheard);
    }

    /// A fresh open opens; it goes stale after its time, as a killed gate's
    /// does, and a fresh open after that opens again.
    #[test]
    fn a_fresh_open_opens_for_its_time_and_a_return_reopens() {
        let senses = Senses::asked_for_test();
        let at = 1_000_000;
        senses.heard(Some(&said(true, None)), at);
        assert!(senses.open(at));
        assert!(senses.open(at + LASTS_US - 1));
        assert_eq!(senses.word(at + LASTS_US - 1), Word::Open);
        assert!(!senses.open(at + LASTS_US));
        assert_eq!(senses.word(at + LASTS_US), Word::Stale);
        let back = at + LASTS_US + 7_000_000;
        senses.heard(Some(&said(true, None)), back);
        assert!(senses.open(back + 1));
    }

    /// A shut closes at once whatever came before, with its why; the
    /// second's republish of an open doesn't stretch an older one past a
    /// shut.
    #[test]
    fn a_shut_closes_at_once_with_its_why() {
        let senses = Senses::asked_for_test();
        senses.heard(Some(&said(true, None)), 1_000);
        senses.heard(Some(&said(false, Some("controls_gone"))), 2_000);
        assert!(!senses.open(2_001));
        assert_eq!(senses.word(2_001), Word::Shut("controls_gone".to_owned()));
        senses.heard(Some(&said(false, Some("muted"))), 3_000);
        assert_eq!(senses.word(3_001).said(), "shut (muted)");
    }

    /// A shut the voice reads itself (the slide) is left to the voice's own
    /// path for its first second, the gate's republishes not beginning it
    /// again; after that, or for any other why, the gate holds the run shut.
    #[test]
    fn a_run_leaves_the_slide_to_the_voices_own_path_for_a_second() {
        let senses = Senses::asked_for_test();
        let at = 5_000_000;
        senses.heard(Some(&said(false, Some("slide"))), at);
        assert!(!senses.open(at + 1));
        assert!(!senses.holds(at + 1));
        // The second's republish keeps when it began.
        senses.heard(Some(&said(false, Some("slide"))), at + 600_000);
        assert!(!senses.holds(at + OWN_PATH_FIRST_US - 1));
        assert!(senses.holds(at + OWN_PATH_FIRST_US));
        // A change of why begins it again: a person's mute, also the voice's.
        senses.heard(Some(&said(false, Some("muted"))), at + 2_000_000);
        assert!(!senses.holds(at + 2_000_001));
        // The gate's own reasons hold at once.
        for why in ["controls_gone", "slide_fault", "unknown", "slide_elsewhere"] {
            let senses = Senses::asked_for_test();
            senses.heard(Some(&said(false, Some(why))), at);
            assert!(senses.holds(at + 1), "{why}");
        }
        // Unheard, stale and unreadable hold at once too.
        let unheard = Senses::asked_for_test();
        assert!(unheard.holds(at));
        let stale = Senses::asked_for_test();
        stale.heard(Some(&said(false, Some("slide"))), at);
        assert!(stale.holds(at + LASTS_US));
        let unreadable = Senses::asked_for_test();
        unreadable.heard(None, at);
        assert!(unreadable.holds(at + 1));
        // Not asked, or open: nothing held.
        assert!(!Senses::default().holds(at));
        let open = Senses::asked_for_test();
        open.heard(Some(&said(true, None)), at);
        assert!(!open.holds(at + 1));
    }

    /// A value from the gate that can't be read is a shut, never an open.
    #[test]
    fn an_unreadable_value_is_a_shut() {
        let senses = Senses::asked_for_test();
        senses.heard(Some(&said(true, None)), 1_000);
        senses.heard(None, 2_000);
        assert!(!senses.open(2_001));
        assert_eq!(senses.word(2_001), Word::Shut("unreadable".to_owned()));
    }

    /// A lamp built without a slide: the gate's open says `no_slide`, and it
    /// opens.
    #[test]
    fn the_gates_no_slide_opens() {
        let senses = Senses::asked_for_test();
        senses.heard(Some(&said(true, Some("no_slide"))), 1_000);
        assert!(senses.open(1_001));
    }

    /// A clock that reads 0 still never opens on "nothing heard".
    #[test]
    fn an_open_read_at_zero_is_kept_as_heard() {
        let senses = Senses::asked_for_test();
        senses.heard(Some(&said(true, None)), 0);
        assert!(senses.open(1));
    }

    /// The one writer taken is the gate's own unit, run as `pai`, as its
    /// product unit runs it.
    #[test]
    fn the_writer_is_the_gates_unit_as_pai() {
        assert_eq!(
            GateSenses::WRITERS,
            &[pai_bus::Writer::new("pai-gate.service", "pai")]
        );
        let unit = include_str!("../../../deploy/product/pai-gate.service");
        assert!(
            unit.lines().any(|line| line == "User=pai"),
            "pai-gate runs as another user now"
        );
    }

    /// Only the gate's unit's `gate/senses` is taken: another part's, even
    /// one that says open, is passed over and the voice stays closed; the
    /// gate's own opens it (Scholes's test 5). The kernel's naming is stood
    /// in for, run as root here, since a test machine has no `pai` user.
    #[test]
    fn only_the_gates_own_value_is_taken() {
        const AS_ROOT: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-gate.service", "root")];
        // A short root: a socket's address holds about 103 bytes, and
        // macOS's temp folder alone is some 50.
        let root = PathBuf::from(format!(
            "/tmp/pvg-{}-{}",
            std::process::id(),
            pai_ipc::monotonic_us() % 1_000_000
        ));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let as_gate = Arc::new(AtomicBool::new(false));
        let naming = Arc::clone(&as_gate);
        let mut subscriber = bus
            .subscribe_from_naming(
                GateSenses::TOPIC,
                READER,
                GateSenses::TYPE,
                AS_ROOT,
                Box::new(move |_| {
                    let unit = if naming.load(Ordering::Acquire) {
                        "pai-gate.service"
                    } else {
                        "pai-skills.service"
                    };
                    Some(pai_bus::caller::Caller {
                        pid: std::process::id(),
                        uid: 0,
                        unit: Some(unit.to_owned()),
                    })
                }),
            )
            .unwrap();
        let mut publisher = bus
            .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate")
            .unwrap();
        let senses = Senses::asked_for_test();
        let open = said(true, None);
        let mut pass = |senses: &Senses| {
            publisher
                .publish_json(pai_ipc::monotonic_us(), &open)
                .unwrap();
            if let Some(message) = subscriber.recv(Duration::from_millis(20)).unwrap() {
                senses.heard(
                    message.parse::<GateSenses>().ok().as_ref(),
                    pai_ipc::monotonic_us(),
                );
            }
        };
        for _ in 0..25 {
            pass(&senses);
        }
        assert!(
            !senses.open(pai_ipc::monotonic_us()),
            "another part's open was taken"
        );
        as_gate.store(true, Ordering::Release);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !senses.open(pai_ipc::monotonic_us()) && std::time::Instant::now() < deadline {
            pass(&senses);
        }
        assert!(
            senses.open(pai_ipc::monotonic_us()),
            "the gate's open was never taken"
        );
        assert!(subscriber.refused() > 0, "nothing was refused");
        let _ = std::fs::remove_dir_all(&root);
    }
}
