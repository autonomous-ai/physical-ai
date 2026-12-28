//! Whether the camera may be open: the gate's word on `gate/senses`
//! (`pai_msgs::GateSenses`; `docs/brain-v3-contract.md`, "`gate/senses` is
//! the capture permission"). The camera is open only while the newest word
//! says open and is younger than [`STALE`], and a shut closes it at once. A
//! gate gone silent closes it too, once its last word has run out.
//!
//! Only the gate says any of it: the eyes subscribe with the topic's one
//! writer, `pai-gate.service` run as `pai` ([`pai_msgs::GateSenses::WRITERS`],
//! `pai_bus::Bus::subscribe_from`). Each datagram's sender is named by the
//! kernel (`SO_PASSCRED` and `SCM_CREDENTIALS`, its pid's cgroup read then,
//! `pai_bus::caller`), and one from anyone else is passed over before a byte
//! of it is read: it never opens, keeps, extends or closes the camera. Each
//! is counted ([`Permit::refused`]) and each sender said once in the journal,
//! by its unit and uid only. A sender the kernel could not name (off Linux,
//! or one gone before its datagram was read) is refused too. The topic's kept
//! file, which any group member could write, is never read: after the eyes
//! start, the camera opens with the gate's next word, within half a second.
//!
//! Until 26 Dec 2026 the voice gave this grant on `voice/camera_permit`
//! (#10152), which it still says for its other readers.

use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use pai_bus::{Bus, Header, Now, StampClock, Subscriber};
use pai_msgs::GateSenses;

/// A permission older than this has run out.
pub const STALE: Duration = GateSenses::LASTS;

/// The eyes' subscriber's name on `gate/senses`.
pub const SUBSCRIBER: &str = "eyes_permit";

/// How long the permit thread waits on the topic at a time: only how often
/// it brings [`Permit::refused`] up to date while nothing comes.
const WAIT: Duration = Duration::from_millis(500);

/// The eyes' subscription to the camera's grant, from the gate's service
/// alone ([`GateSenses::WRITERS`]), made as the eyes start so that the
/// gate's publisher finds it at once: [`Permit::hear`] reads it.
pub fn subscribe(bus: &Bus) -> io::Result<Subscriber> {
    bus.subscribe_from(
        GateSenses::TOPIC,
        SUBSCRIBER,
        GateSenses::TYPE,
        GateSenses::WRITERS,
    )
}

/// The newest permission heard, if it has not been taken back.
///
/// A thread of its own waits on the topic and stamps each permission with
/// when the gate gave it ([`given_at`]): not when the eyes got round to it,
/// nor when it reached them. One that queued up while the camera was blocked
/// opening, or in the socket's queue, has aged all that time and cannot
/// renew a permission that has run out.
#[derive(Debug, Default, Clone)]
pub struct Permit {
    last_us: Arc<Mutex<Option<u64>>>,
    at: Arc<Mutex<Option<Instant>>>,
    /// Which hold this is ([`Permit::held`]): one more at each close and at
    /// each permission after one ran out, changed only under `at`'s lock.
    hold: Arc<AtomicU64>,
    /// Datagrams refused for their sender, as the subscriber counted them.
    refused: Arc<AtomicU64>,
    /// Set and signalled at each grant taken ([`Permit::apply`]): the loop's
    /// sleep ([`Permit::wait`]) ends at once (`pace`).
    wake: Arc<(Mutex<bool>, Condvar)>,
}

/// Wakes the loop's [`Permit::wait`].
fn ring(wake: &(Mutex<bool>, Condvar)) {
    let (heard, ring) = wake;
    *heard
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
    ring.notify_all();
}

/// When a grant read at `arrived` was given: by its header's stamp, when the
/// header says it is this boot's monotonic clock (the gate's always is), so
/// a grant that waited in a queue has aged all that while and lasts
/// [`STALE`] from its sending, never from its reading; by `arrived` for a
/// header that names no such clock. `None` for one older than this
/// process's clock can say, which has long run out.
pub fn given_at(header: &Header, now: &Now<'_>, arrived: Instant) -> Option<Instant> {
    if header.stamp_clock(now) != StampClock::Monotonic {
        return Some(arrived);
    }
    arrived.checked_sub(Duration::from_micros(
        now.monotonic_us.saturating_sub(header.at_us),
    ))
}

impl Permit {
    /// Hears the grant on `subscriber` from now on, from whoever it takes it
    /// from: [`subscribe`]'s, the gate's service alone, on a lamp; a test's
    /// own. If the topic fails, nothing renews the permission and the camera
    /// closes once it has run out.
    pub fn hear(mut subscriber: Subscriber) -> io::Result<Self> {
        let permit = Permit::default();
        let reader = permit.clone();
        std::thread::Builder::new()
            .name("permit".into())
            .spawn(move || {
                loop {
                    let message = match subscriber.recv(WAIT) {
                        Ok(message) => message,
                        Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                        Err(error) => {
                            eprintln!(
                                "pai-eyes: the camera's grant can't be read any more ({error}): nothing renews it, and the camera closes once the last one runs out"
                            );
                            break;
                        }
                    };
                    let arrived = Instant::now();
                    reader.refused.store(subscriber.refused(), Ordering::Relaxed);
                    // Nothing came, or a word that had run out.
                    let Some(message) = message else {
                        continue;
                    };
                    // The gate's word that doesn't read as one is no yes: shut.
                    let open = message
                        .parse::<GateSenses>()
                        .is_ok_and(|senses| senses.check().is_ok() && senses.may_see());
                    reader.apply(open, &message.header, &subscriber.now(), arrived);
                }
            })?;
        Ok(permit)
    }

    // The gate's word, `open` or shut. A queued yes cannot undo a newer no. Each grant taken wakes the loop's
    // sleep at once ([`Permit::wait`]).
    pub(crate) fn apply(
        &self,
        open: bool,
        header: &Header,
        now: &Now<'_>,
        arrived: Instant,
    ) -> bool {
        let stamp = if header.stamp_clock(now) == StampClock::Monotonic {
            header.at_us
        } else {
            now.monotonic_us
        };
        let given = given_at(header, now, arrived);
        let mut last = self.last_us.lock().unwrap_or_else(|p| p.into_inner());
        if open
            && (last.is_some_and(|v| stamp <= v) || given.is_none_or(|at| at.elapsed() >= STALE))
        {
            return false;
        }
        *last = Some(last.map_or(stamp, |v| v.max(stamp)));
        let mut at = self.at.lock().unwrap_or_else(|p| p.into_inner());
        if !open || at.is_none_or(|at| at.elapsed() >= STALE) {
            self.hold.fetch_add(1, Ordering::Relaxed);
        }
        *at = if open { given } else { None };
        ring(&self.wake);
        true
    }

    /// Sleeps up to `most`, or until a grant is taken (a permission given or
    /// taken back; [`Permit::apply`]): whether one was.
    /// One taken since the last wait ends this one at once.
    pub fn wait(&self, most: Duration) -> bool {
        let (heard, ring) = &*self.wake;
        let mut heard = heard
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if !*heard {
            heard = ring
                .wait_timeout_while(heard, most, |heard| !*heard)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
        }
        std::mem::replace(&mut *heard, false)
    }

    /// Datagrams refused so far for their sender (not the gate's service).
    pub fn refused(&self) -> u64 {
        self.refused.load(Ordering::Relaxed)
    }

    /// How long the permission holds from now, or `None` with none: the
    /// loop sleeps no longer, so one that runs out (the gate gone) closes
    /// the camera on time.
    pub fn remaining(&self) -> Option<Duration> {
        self.at
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .and_then(|at| STALE.checked_sub(at.elapsed()))
    }

    /// Whether the camera may be open now.
    pub fn holds(&self) -> bool {
        self.at
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .is_some_and(|at| at.elapsed() < STALE)
    }

    /// The hold the camera may be open under now, or `None`: another once
    /// it was taken back or ran out, though it is given again.
    pub fn held(&self) -> Option<u64> {
        let at = self
            .at
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        at.is_some_and(|at| at.elapsed() < STALE)
            .then(|| self.hold.load(Ordering::Relaxed))
    }

    /// A camera that has just opened, kept only if the permission still
    /// holds: an open can take longer than a permission lasts, and one taken
    /// back meanwhile closes the camera before any frame is read.
    pub fn opened<P>(&self, port: P, close: impl FnOnce(P)) -> Option<P> {
        if self.holds() {
            Some(port)
        } else {
            close(port);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::caller::Caller;
    use pai_bus::{Bus, Namer, Publisher, Writer};

    const GATE_UNIT: &str = "pai-gate.service";
    /// The gate's unit as root: a Mac and a CI machine have no `pai`.
    const GATE: &[Writer] = &[Writer::new(GATE_UNIT, "root")];

    /// How long the camera takes to open in these tests, unless said.
    const OPENING: Duration = Duration::from_millis(100);

    /// A bus of the test's own, removed after.
    struct Root(std::path::PathBuf);

    impl Root {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let root = std::env::temp_dir().join(format!(
                "lep{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&root);
            Self(root)
        }

        fn bus(&self) -> Bus {
            Bus::new(&self.0).unwrap().rescan_every(Duration::ZERO)
        }

        /// A publisher of the grant, as the gate's.
        fn gate(&self) -> Publisher {
            let mut gate = self
                .bus()
                .publisher_declared(GateSenses::TOPIC, &GateSenses::declaration(), "gate")
                .unwrap();
            assert!(gate.stamp_monotonic_clock() || cfg!(not(target_os = "linux")));
            gate
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn senses(open: bool) -> GateSenses {
        GateSenses {
            open,
            why: (!open).then(|| "slide".to_owned()),
            name: false,
        }
    }

    fn say(gate: &mut Publisher, open: bool) {
        say_at(gate, open, pai_bus::monotonic_us());
    }

    /// A grant stamped as given at `at_us` on this boot's monotonic clock.
    fn say_at(gate: &mut Publisher, open: bool, at_us: u64) {
        gate.publish_json(at_us, &senses(open)).unwrap();
    }

    /// This process named as `unit` run as `uid`, as the kernel names the
    /// gate's process on a lamp: on Linux only a sender the kernel named as
    /// this very process; off Linux, where the kernel names nobody, the test
    /// stands in for it.
    fn named_as(uid: u32, unit: &'static str) -> Namer {
        Box::new(move |kernel: Option<&Caller>| {
            let this = if cfg!(target_os = "linux") {
                kernel.is_some_and(|kernel| kernel.pid == std::process::id())
            } else {
                kernel.is_none()
            };
            this.then(|| Caller {
                pid: std::process::id(),
                uid,
                unit: Some(unit.to_owned()),
            })
        })
    }

    /// The eyes hearing the topic from the gate's unit (`GATE`),
    /// this test's process named as `unit` run as `uid`.
    fn eyes_hearing(root: &Root, uid: u32, unit: &'static str) -> Permit {
        let subscriber = root
            .bus()
            .subscribe_from_naming(
                GateSenses::TOPIC,
                SUBSCRIBER,
                GateSenses::TYPE,
                GATE,
                named_as(uid, unit),
            )
            .unwrap();
        Permit::hear(subscriber).unwrap()
    }

    fn until(what: &str, done: impl Fn() -> bool) {
        let waited = Instant::now();
        while !done() {
            assert!(waited.elapsed() < Duration::from_secs(2), "never {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn permitted(root: &Root) -> (Permit, Publisher) {
        let permit = eyes_hearing(root, 0, GATE_UNIT);
        let mut gate = root.gate();
        say(&mut gate, true);
        until("heard", || permit.holds());
        (permit, gate)
    }

    /// The loop's sleep (`pace`) ends the moment the gate takes the camera
    /// back, not at its end: a 10 s sleep ends within the second this test
    /// allows (about 20 ms on the Mac), with the permission already gone. With nothing heard it
    /// sleeps its whole time and says so.
    #[test]
    fn the_loops_sleep_ends_when_the_gate_takes_the_camera_back() {
        let root = Root::new();
        let (permit, mut gate) = permitted(&root);
        // The grant itself woke a wait; nothing since.
        let _ = permit.wait(Duration::ZERO);
        let began = Instant::now();
        assert!(!permit.wait(Duration::from_millis(30)));
        assert!(began.elapsed() >= Duration::from_millis(30));
        let sender = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            say(&mut gate, false);
            gate
        });
        let began = Instant::now();
        assert!(permit.wait(Duration::from_secs(10)));
        assert!(
            began.elapsed() < Duration::from_millis(1_000),
            "{:?}",
            began.elapsed()
        );
        assert!(!permit.holds());
        drop(sender.join().unwrap());
    }

    /// A datagram heard before the wait ends the next wait at once.
    #[test]
    fn a_word_heard_between_waits_ends_the_next_at_once() {
        let root = Root::new();
        let (permit, mut gate) = permitted(&root);
        say(&mut gate, false);
        until("heard", || !permit.holds());
        let began = Instant::now();
        assert!(permit.wait(Duration::from_secs(10)));
        assert!(began.elapsed() < Duration::from_millis(100));
    }

    /// Renewing a permission keeps its hold. Closing it or letting it expire ends that hold.
    #[test]
    fn each_close_and_each_permission_after_one_ran_out_is_another_hold() {
        let root = Root::new();
        let (permit, mut gate) = permitted(&root);
        let first = permit.held().unwrap();
        say(&mut gate, true);
        std::thread::sleep(OPENING);
        assert_eq!(permit.held(), Some(first));
        say(&mut gate, false);
        until("closed", || permit.held().is_none());
        say(&mut gate, true);
        until("heard", || permit.held().is_some());
        let second = permit.held().unwrap();
        assert_ne!(second, first);
        *permit.at.lock().unwrap() = Instant::now().checked_sub(STALE + OPENING);
        assert_eq!(permit.held(), None);
        say(&mut gate, true);
        until("heard", || permit.held().is_some());
        assert_ne!(permit.held(), Some(second));
        assert_eq!(permit.refused(), 0);
    }

    /// A yes lasts 1.5 s from when the gate gave it, by its stamp, not from
    /// when the eyes read it: one read 1.2 s after it was given, still inside
    /// its lifespan, is taken (a new hold), and has run out 0.3 s later. Read
    /// as fresh, it would have held the camera up to 2.7 s after it was given.
    #[test]
    fn a_grant_is_as_old_as_its_stamp_not_its_reading() {
        let root = Root::new();
        let permit = eyes_hearing(&root, 0, GATE_UNIT);
        let mut gate = root.gate();
        if root.bus().this_boot().is_none() {
            return; // no boot id here: no stamp on this clock to age by.
        }
        let given = pai_bus::monotonic_us().saturating_sub(1_200_000);
        say_at(&mut gate, true, given);
        until("taken", || permit.hold.load(Ordering::Relaxed) == 1);
        assert_eq!(permit.refused(), 0);
        std::thread::sleep(Duration::from_millis(400));
        assert!(!permit.holds(), "a yes given 1.6 s ago still holds");
        assert_eq!(permit.held(), None);
        // A yes given now holds, as always, as another hold.
        say(&mut gate, true);
        until("held", || permit.holds());
        assert_eq!(permit.held(), Some(2));
    }

    /// The stamp is what ages a grant only when it is this boot's monotonic
    /// clock; a header that says no clock (an older gate, a tool) is aged
    /// from its reading, as before.
    #[test]
    fn a_grant_with_no_monotonic_stamp_is_aged_from_its_reading() {
        let header = |clock: Option<&str>| Header {
            topic: GateSenses::TOPIC.into(),
            kind: pai_bus::Kind::Latest,
            enc: pai_bus::JSON.into(),
            type_name: Some(GateSenses::TYPE.into()),
            source: "gate".into(),
            boot: "0123456789abcdef".into(),
            seq: 1,
            at_us: 1_000_000,
            at_unix_ms: 1,
            expires_ms: Some(1_500),
            clock: clock.map(str::to_owned),
        };
        let now = Now {
            unix_ms: 2,
            monotonic_us: 2_400_000,
            boot_id: Some("this-boot"),
        };
        let arrived = Instant::now();
        assert_eq!(given_at(&header(None), &now, arrived), Some(arrived));
        assert_eq!(
            given_at(&header(Some("this-boot")), &now, arrived),
            arrived.checked_sub(Duration::from_millis(1_400))
        );
    }

    #[test]
    fn a_permission_taken_back_during_the_open_closes_the_camera() {
        let root = Root::new();
        let (permit, mut gate) = permitted(&root);
        // The camera is opening; meanwhile the gate says no.
        say(&mut gate, false);
        std::thread::sleep(OPENING);
        let mut closed = false;
        assert_eq!(permit.opened("port", |_| closed = true), None);
        assert!(closed);
    }

    #[test]
    fn a_permission_run_out_during_the_open_closes_the_camera() {
        let root = Root::new();
        let (permit, _voice) = permitted(&root);
        // An open 100 ms longer than a permission outlives it.
        *permit.at.lock().unwrap() = Instant::now().checked_sub(STALE + OPENING);
        let mut closed = false;
        assert_eq!(permit.opened("port", |_| closed = true), None);
        assert!(closed);
    }

    #[test]
    fn a_renewal_sent_early_in_a_long_open_has_run_out_when_it_returns() {
        let root = Root::new();
        let (permit, mut gate) = permitted(&root);
        // About 40 ms into an open of 1.6 s comes the last renewal: the gate
        // service then stops. When the open returns, that renewal is over
        // [`STALE`] old, however late the eyes read it.
        std::thread::sleep(Duration::from_millis(40));
        say(&mut gate, true);
        std::thread::sleep(STALE + OPENING);
        let mut closed = false;
        assert_eq!(permit.opened("port", |_| closed = true), None);
        assert!(closed);
    }

    /// The one word taken is the gate's, as `pai`.
    #[test]
    fn the_eyes_take_the_cameras_grant_from_the_gate_alone() {
        assert_eq!(GateSenses::WRITERS, &[Writer::new(GATE_UNIT, "pai")]);
    }

    /// A word of the gate's own that can't be read, or that shuts and says no
    /// why, is no yes: the camera closes at once, not when the last yes runs out.
    #[test]
    fn a_word_that_cannot_be_read_closes_the_camera() {
        for wrong in [
            serde_json::json!({"allowed": true}),
            serde_json::json!({"open": false}),
        ] {
            let root = Root::new();
            let (permit, mut gate) = permitted(&root);
            gate.publish_json(pai_bus::monotonic_us(), &wrong).unwrap();
            until("closed", || !permit.holds());
            assert_eq!(permit.held(), None, "{wrong}");
        }
    }

    #[test]
    fn a_permission_that_still_holds_keeps_the_camera_open() {
        let root = Root::new();
        let (permit, mut gate) = permitted(&root);
        say(&mut gate, true);
        std::thread::sleep(OPENING);
        let mut closed = false;
        assert_eq!(permit.opened("port", |_| closed = true), Some("port"));
        assert!(!closed);
    }

    /// The product's check: this test is not pai-gate.service run as root
    /// (off Linux the kernel names no sender at all), so nothing it says is
    /// taken: the camera stays closed. A kept value it
    /// wrote is never read in place of a datagram.
    #[test]
    fn a_grant_from_anyone_but_the_gate_service_is_refused_and_the_camera_stays_closed() {
        let root = Root::new();
        let permit = Permit::hear(subscribe(&root.bus()).unwrap()).unwrap();
        let mut forger = root.gate();
        say(&mut forger, true);
        until("refused", || permit.refused() >= 1);
        assert!(root.0.join(GateSenses::TOPIC).join("latest").exists());
        std::thread::sleep(Duration::from_millis(50));
        assert!(!permit.holds());
        assert_eq!(permit.held(), None);
        let mut closed = false;
        assert_eq!(permit.opened("port", |_| closed = true), None);
        assert!(closed, "a camera opened meanwhile is shut at once");
        // Neither a renewal nor a no is taken: either would begin another hold.
        say(&mut forger, true);
        say(&mut forger, false);
        say(&mut forger, true);
        until("refused", || permit.refused() >= 4);
        std::thread::sleep(Duration::from_millis(50));
        assert!(!permit.holds());
        assert_eq!(permit.hold.load(Ordering::Relaxed), 0);
        assert_eq!(permit.refused(), 4);
    }

    /// The unit and the user, both, as the kernel names them: the gate's
    /// service as root is taken; another unit as root, or the gate's unit as
    /// lampos, is refused and the camera stays closed.
    #[test]
    fn the_gate_service_s_grants_are_taken_and_another_unit_s_refused() {
        let root = Root::new();
        let (permit, mut gate) = permitted(&root);
        say(&mut gate, false);
        until("closed", || !permit.holds());
        assert_eq!(permit.held(), None);
        assert_eq!(permit.refused(), 0);
        for (uid, unit) in [(0, "pai-skills.service"), (990, GATE_UNIT)] {
            let root = Root::new();
            let permit = eyes_hearing(&root, uid, unit);
            let mut other = root.gate();
            say(&mut other, true);
            say(&mut other, false);
            until("refused", || permit.refused() >= 2);
            std::thread::sleep(Duration::from_millis(20));
            assert!(!permit.holds(), "{unit} as {uid}");
            assert_eq!(permit.hold.load(Ordering::Relaxed), 0, "{unit} as {uid}");
        }
    }

    /// Another part's no closes nothing. While the lamp is private the gate
    /// says no (a mute's close): the camera stays closed, another part's yes in
    /// the meantime opens nothing, nor does the time passing, and only the
    /// gate's next yes opens it again.
    #[test]
    fn while_private_only_the_gates_next_yes_opens_the_camera() {
        let root = Root::new();
        // Which sender the kernel names, in turn: the gate's service as
        // root, or, while `other` is set, pai-skills as root.
        let other = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let naming = Arc::clone(&other);
        let gate_named = named_as(0, GATE_UNIT);
        let subscriber = root
            .bus()
            .subscribe_from_naming(
                GateSenses::TOPIC,
                SUBSCRIBER,
                GateSenses::TYPE,
                GATE,
                Box::new(move |kernel| {
                    let mut named = gate_named(kernel);
                    if naming.load(Ordering::SeqCst)
                        && let Some(named) = named.as_mut()
                    {
                        named.unit = Some("pai-skills.service".into());
                    }
                    named
                }),
            )
            .unwrap();
        let permit = Permit::hear(subscriber).unwrap();
        let mut gate = root.gate();
        say(&mut gate, true);
        until("opened", || permit.holds());
        let opened = permit.held();
        other.store(true, Ordering::SeqCst);
        let mut skills = root.gate();
        say(&mut skills, false);
        until("refused", || permit.refused() >= 1);
        assert_eq!(permit.held(), opened, "another part's no closed it");
        other.store(false, Ordering::SeqCst);
        // Private: the gate says no at once.
        say(&mut gate, false);
        until("closed", || !permit.holds());
        other.store(true, Ordering::SeqCst);
        for _ in 0..3 {
            say(&mut skills, true);
        }
        until("refused", || permit.refused() >= 4);
        other.store(false, Ordering::SeqCst);
        std::thread::sleep(OPENING);
        assert!(!permit.holds());
        assert_eq!(permit.held(), None);
        // The time passing opens nothing either: only a yes does.
        *permit.at.lock().unwrap() = None;
        assert!(!permit.holds());
        say(&mut gate, true);
        until("opened again", || permit.holds());
        assert_eq!(permit.refused(), 4);
    }

    /// The grant's latency over the topic, from the gate's publish to the
    /// eyes' permit changing (a yes: it holds; a no: it does not), `N` pairs
    /// (`PAI_GRANT_BENCH_N`, 500 unless set) after one to warm up: p50, p95
    /// and the most, in microseconds. The publisher reads `subs/` with every
    /// message, as the gate's does at its two a second, and the eyes'
    /// subscriber checks each sender as a lamp's does (on Linux the kernel's
    /// credentials and the sender's cgroup are read for each). A bench, run by
    /// hand or by the lamp kit:
    /// `cargo test -p pai-eyes --lib -- --ignored --exact permit::tests::grant_latency --nocapture`.
    #[test]
    #[ignore = "a bench: run by hand or by the lamp kit"]
    fn grant_latency() {
        let pairs: usize = pai_env::var("PAI_GRANT_BENCH_N")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(500);
        let root = Root::new();
        let permit = eyes_hearing(&root, 0, GATE_UNIT);
        let mut gate = root.gate();
        let (mut yes, mut no) = (Vec::new(), Vec::new());
        let acted = |wanted: bool, from: Instant| {
            while permit.holds() != wanted {
                assert!(from.elapsed() < Duration::from_secs(2), "never acted");
                std::hint::spin_loop();
            }
            from.elapsed()
        };
        for pair in 0..=pairs {
            let from = Instant::now();
            say(&mut gate, true);
            let took_yes = acted(true, from);
            let from = Instant::now();
            say(&mut gate, false);
            let took_no = acted(false, from);
            if pair > 0 {
                yes.push(took_yes);
                no.push(took_no);
            }
        }
        assert_eq!(permit.refused(), 0);
        let said = |taken: &mut Vec<Duration>| {
            taken.sort();
            let at = |share: f64| {
                taken[((taken.len() as f64 * share) as usize).min(taken.len() - 1)].as_micros()
            };
            format!(
                "p50={} p95={} max={}",
                at(0.50),
                at(0.95),
                taken.last().unwrap().as_micros()
            )
        };
        println!(
            "grant_latency transport=topic n={pairs} yes_us {} no_us {}",
            said(&mut yes),
            said(&mut no)
        );
    }
}
