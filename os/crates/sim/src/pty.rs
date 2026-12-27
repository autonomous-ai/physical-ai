//! A pseudo-terminal the real `pai-body` opens as its servo port, with the
//! simulated bus on the other end.
use crate::servo::Bus;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{OFlags, fcntl_setfl};
use rustix::io::Errno;
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
#[cfg(not(target_os = "macos"))]
use rustix::termios::{OptionalActions, tcgetattr, tcsetattr};
use std::{
    fs::File,
    io::{self, Read, Write},
    os::fd::OwnedFd,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// The pty's master side and the name of its slave.
pub struct Port {
    master: File,
    pub slave: PathBuf,
}

impl Port {
    pub fn open() -> io::Result<Port> {
        let master: OwnedFd =
            openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).map_err(io::Error::from)?;
        fcntl_setfl(&master, OFlags::NONBLOCK).map_err(io::Error::from)?;
        grantpt(&master).map_err(io::Error::from)?;
        unlockpt(&master).map_err(io::Error::from)?;
        let name = ptsname(&master, Vec::new()).map_err(io::Error::from)?;
        // Raw on this side too, so nothing is echoed back to the body. macOS
        // refuses termios on a pty's master (ENOTTY, so `pai-sim run` ended
        // at start), and a mode set through its slave is reset when the last
        // slave closes: there the body's own open makes the port raw, as
        // pai-body does on every port it opens.
        #[cfg(not(target_os = "macos"))]
        {
            let mut modes = tcgetattr(&master).map_err(io::Error::from)?;
            modes.make_raw();
            tcsetattr(&master, OptionalActions::Now, &modes).map_err(io::Error::from)?;
        }
        Ok(Port {
            master: File::from(master),
            slave: PathBuf::from(name.to_string_lossy().into_owned()),
        })
    }

    /// Serves `bus` on the port until `stop` says so: what the body writes is
    /// fed to the bus, its answers written back, and time passes by the clock.
    pub fn serve(&mut self, bus: &mut Bus, link: &Path, stop: impl Fn() -> bool) -> io::Result<()> {
        let mut last = Instant::now();
        // Whether a body has had the slave open since the port was made.
        let mut opened = false;
        let mut buffer = [0u8; 512];
        let mut held = Held::default();
        // When this port's first reply went: the body's start (its first read, then taking hold of the joints) ends the
        // run on ONE late or missing reply, so no reply is held back in the first second after it (a reply held back by a
        // mistake would end a start that a late one would not).
        let mut first_reply: Option<Instant> = None;
        while !stop() {
            if let Some(line) = held.round_starts(Instant::now()) {
                eprintln!("{line}");
            }
            match self.master.read(&mut buffer) {
                Ok(n) if n > 0 => {
                    // What the body wrote is carried out always; the reply goes only if the body can still be waiting for it.
                    let reply = bus.feed(&buffer[..n]);
                    if !reply.is_empty() {
                        let since_poll = held.since_poll(Instant::now());
                        let age = first_reply.map(|at| at.elapsed());
                        if too_late(since_poll, age) {
                            if let Some(line) = held.late_reply(Instant::now(), since_poll) {
                                eprintln!("{line}");
                            }
                        } else {
                            write_all(&mut self.master, &reply)?;
                            first_reply.get_or_insert_with(Instant::now);
                        }
                    }
                }
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                // The slave side is closed until the body opens it.
                Err(e) if e.raw_os_error() == Some(Errno::IO.raw_os_error()) => {}
                Err(e) => return Err(e),
            }
            let now = Instant::now();
            // The step is work, so it is timed with the read: `work` counts the round's time up to the step's end.
            held.work(|| bus.step(now.duration_since(last).as_secs_f64()));
            last = now;
            // Wake the moment the body writes (a reply must not wait for a
            // timer: under load the body's deadline is missed), else after 2 ms
            // to move the servos. Closed on the other side, nothing wakes it:
            // look again after 5 ms.
            let mut fds = [PollFd::new(&self.master, PollFlags::IN)];
            held.polls(Instant::now());
            let waited = poll(
                &mut fds,
                Some(&Timespec {
                    tv_sec: 0,
                    tv_nsec: 2_000_000,
                }),
            );
            held.waited_until(Instant::now());
            let hung_up = fds[0].revents().contains(PollFlags::HUP);
            if waited.is_ok() && !hung_up {
                opened = true;
            }
            if hung_up {
                if opened {
                    // The body let go of the port (it ended). Its exclusive
                    // open stays on this pty, so the next body's open would
                    // fail with EBUSY: serve a fresh pty under the same link.
                    *self = Port::open()?;
                    relink(&self.slave, link)?;
                    opened = false;
                    first_reply = None;
                }
                std::thread::sleep(Duration::from_millis(5));
            } else if waited.is_err() {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        Ok(())
    }
}

/// How long a round of the serving loop may take before pai-sim says the servos were not served: pai-body ends its run when
/// 25 reads in a row (half a second) get no reply, so a loop held off for 700 ms stops the body ("a reply did not come in
/// time", peter-actor, 21 Dec). A round is a read, the bus's step and the wait for the body's next write (at most 2 ms).
const HELD: Duration = Duration::from_millis(250);

/// How long the body waits for a request's reply (`EXCHANGE` in pai-body's `body.rs`, which `a_copy_of_the_bodys_wait_is_the_bodys`
/// reads, so that a change there fails here): a request it wrote longer ago than this it has given up on.
const BODY_WAITS: Duration = Duration::from_millis(12);

/// Whether a reply to what was just read is too late to send: the loop was last at its poll more than the body's wait
/// ago, so a request read now may be one the body gave up on, and a reply to it would be taken for the answer to its next
/// request (then that request's own reply is "unexpected bytes before a request", `body.rs`'s `expect_quiet`, which ends
/// the run). A real servo bus never replies late: it answers within about a millisecond, or not at all. A quiet moment
/// is not a hold (a poll waits at most 2 ms), and nothing is held back at the body's start ([`START`] from the port's first
/// reply, `since_first_reply`; None before it): a start ends on one late or missing reply, and a hold at the start is a
/// limit this does not lift. The body ends a run later on about 13 late replies in a row (25 reads missed, half a second).
fn too_late(since_poll: Option<Duration>, since_first_reply: Option<Duration>) -> bool {
    since_first_reply.is_some_and(|age| age >= START)
        && since_poll.is_some_and(|gap| gap > BODY_WAITS)
}

/// How long after a port's first reply the body is starting (its first read, then taking hold of the joints, about 100 ms
/// of waiting and ten writes): a reply is never held back in it.
const START: Duration = Duration::from_secs(1);

/// The three parts of the serving loop's last round, so that a round held past [`HELD`] says where the time went: in the
/// read and the bus (our own work), or in the wait (the thread was not given the CPU back after its poll).
#[derive(Default)]
struct Held {
    start: Option<Instant>,
    worked: Duration,
    waited: Duration,
    worked_at: Option<Instant>,
    said: Option<Instant>,
    /// When the loop's last poll began, and how many replies were left unsent for being late, in all and since a line said.
    poll_began: Option<Instant>,
    late: u32,
    late_unsaid: u32,
    late_said: Option<Instant>,
}

impl Held {
    /// A round starts at `now`: the one before it is judged by the time since its own start, and a line says it if it
    /// was held (at most one a second).
    fn round_starts(&mut self, now: Instant) -> Option<String> {
        let mut line = None;
        if let Some(start) = self.start {
            let round = now.duration_since(start);
            let quiet = self
                .said
                .is_none_or(|at| now.duration_since(at) >= Duration::from_secs(1));
            if round >= HELD && quiet {
                line = Some(format!(
                    "pai-sim: the servo bus was not served for {} ms (the read and the bus's step took {} ms, the wait for the body {} ms; {} late replies left unsent so far): pai-body ends its run when its reads go unanswered for half a second",
                    round.as_millis(),
                    self.worked.as_millis(),
                    self.waited.as_millis(),
                    self.late
                ));
                self.said = Some(now);
            }
        }
        self.start = Some(now);
        line
    }

    /// Runs `step` (the bus's) as the last of the round's own work: its time counts as work, not as the wait.
    fn work(&mut self, step: impl FnOnce()) {
        step();
        self.worked_until(Instant::now());
    }

    fn polls(&mut self, now: Instant) {
        self.poll_began = Some(now);
    }

    /// How long ago the loop's last poll began.
    fn since_poll(&self, now: Instant) -> Option<Duration> {
        self.poll_began.map(|at| now.duration_since(at))
    }

    /// A reply was left unsent for being late: counted, and said at most once in 10 s (never silent).
    fn late_reply(&mut self, now: Instant, since_poll: Option<Duration>) -> Option<String> {
        self.late += 1;
        self.late_unsaid += 1;
        let quiet = self
            .late_said
            .is_none_or(|at| now.duration_since(at) >= Duration::from_secs(10));
        if !quiet {
            return None;
        }
        self.late_said = Some(now);
        let unsaid = std::mem::take(&mut self.late_unsaid);
        Some(format!(
            "pai-sim: {unsaid} servo bus replies were left unsent ({} in all): the loop had been held {} ms, so the body had given up on those requests, and a late reply would be read as the answer to its next one",
            self.late,
            since_poll.map_or(0, |gap| gap.as_millis())
        ))
    }

    fn worked_until(&mut self, now: Instant) {
        if let Some(start) = self.start {
            self.worked = now.duration_since(start);
        }
        self.worked_at = Some(now);
    }

    fn waited_until(&mut self, now: Instant) {
        if let Some(at) = self.worked_at {
            self.waited = now.duration_since(at);
        }
    }
}

fn write_all(file: &mut File, mut bytes: &[u8]) -> io::Result<()> {
    while !bytes.is_empty() {
        match file.write(bytes) {
            Ok(n) => bytes = &bytes[n..],
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_micros(200));
            }
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Points `link` at `slave`, in one step.
pub fn relink(slave: &Path, link: &Path) -> io::Result<()> {
    let next = link.with_extension("new");
    let _ = std::fs::remove_file(&next);
    std::os::unix::fs::symlink(slave, &next)?;
    std::fs::rename(&next, link)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A port opens on every Unix pai-sim runs on (on macOS the master's
    // termios call ended `pai-sim run` at start), and what a body writes on
    // its raw slave reaches the bus's side unchanged.
    #[test]
    fn a_port_opens_and_a_raw_slaves_bytes_reach_the_master() {
        let mut port = Port::open().expect("the pty opens");
        assert!(port.slave.exists(), "{}", port.slave.display());
        let mut slave = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&port.slave)
            .expect("the slave opens");
        let mut modes = rustix::termios::tcgetattr(&slave).expect("the slave's modes");
        modes.make_raw();
        rustix::termios::tcsetattr(&slave, rustix::termios::OptionalActions::Now, &modes)
            .expect("the slave is raw");
        let packet = [0xff, 0xff, 0x01, 0x02, 0x01, 0xfb, b'\n', b'\r', 0x03];
        slave.write_all(&packet).expect("the body's write");
        let mut got = Vec::new();
        let mut buffer = [0u8; 64];
        let until = Instant::now() + Duration::from_secs(2);
        while got.len() < packet.len() && Instant::now() < until {
            match port.master.read(&mut buffer) {
                Ok(n) => got.extend_from_slice(&buffer[..n]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(e) => panic!("the master's read: {e}"),
            }
        }
        assert_eq!(got, packet);
    }

    #[test]
    fn a_slow_step_counts_as_work_not_as_the_wait_for_the_body() {
        let mut held = Held::default();
        let t0 = Instant::now();
        held.round_starts(t0);
        // The bus's step takes at least 300 ms (a held process; a sleep may wake later, never sooner, so only that bound is
        // asserted). The wait is then measured from the step's end, by instants the test gives, so it is exactly 2 ms.
        held.work(|| std::thread::sleep(Duration::from_millis(300)));
        let stepped = held.worked_at.expect("the step's end is marked");
        held.waited_until(stepped + Duration::from_millis(2));
        assert!(
            held.worked >= Duration::from_millis(300),
            "the step is work: {:?}",
            held.worked
        );
        assert_eq!(held.waited, Duration::from_millis(2), "not the wait");
        let line = held
            .round_starts(stepped + Duration::from_millis(3))
            .expect("a round of 300 ms and more is said");
        assert!(line.contains("body 2 ms"), "{line}");
    }

    #[test]
    fn a_round_held_past_250_ms_is_said_once_a_second_with_where_the_time_went() {
        let t0 = Instant::now();
        let mut held = Held::default();
        assert!(
            held.round_starts(t0).is_none(),
            "the first round has no one before it"
        );
        held.worked_until(t0 + Duration::from_millis(1));
        held.waited_until(t0 + Duration::from_millis(701));
        let t1 = t0 + Duration::from_millis(702);
        let line = held.round_starts(t1).expect("a 702 ms round is said");
        assert!(
            line.contains("702 ms") && line.contains("took 1 ms") && line.contains("body 700 ms"),
            "{line}"
        );
        // A round of 2 ms is not said, and a second held round within a second of the first is not either.
        assert!(held.round_starts(t1 + Duration::from_millis(2)).is_none());
        assert!(held.round_starts(t1 + Duration::from_millis(600)).is_none());
        let late = t1 + Duration::from_millis(1100);
        assert!(
            held.round_starts(late).is_some(),
            "said again after a second"
        );
    }

    #[test]
    fn a_copy_of_the_bodys_wait_is_the_bodys() {
        let body = include_str!("../../body/src/body.rs");
        let wait = format!(
            "const EXCHANGE: Duration = Duration::from_millis({});",
            BODY_WAITS.as_millis()
        );
        assert!(
            body.contains(&wait),
            "pai-body's EXCHANGE changed: BODY_WAITS in pty.rs must follow it"
        );
    }

    #[test]
    fn a_reply_is_too_late_only_after_a_hold_longer_than_the_bodys_wait_and_a_first_reply() {
        let ms = |n| Some(Duration::from_millis(n));
        let running = Some(START);
        assert!(!too_late(None, running));
        // A quiet moment: a poll waits 2 ms, a round is a few ms.
        assert!(!too_late(ms(5), running));
        assert!(
            !too_late(ms(12), running),
            "the body is still waiting at 12 ms"
        );
        assert!(too_late(ms(13), running));
        assert!(
            !too_late(ms(400), None),
            "the body's first read of a run is always answered"
        );
        assert!(
            !too_late(ms(400), Some(START - Duration::from_millis(1))),
            "so is its start"
        );
    }

    // A pty with a body's side to write on and read from, and the serving loop on the other, on a thread of its own. `hold`
    // is called at the top of each round of the loop, where a held thread would be held.
    fn served<T>(hold: impl Fn() + Sync, body: impl FnOnce(&mut std::fs::File) -> T) -> T {
        let mut port = Port::open().expect("the pty opens");
        let mut slave = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&port.slave)
            .expect("the slave opens");
        let mut modes = rustix::termios::tcgetattr(&slave).expect("the slave's modes");
        modes.make_raw();
        rustix::termios::tcsetattr(&slave, rustix::termios::OptionalActions::Now, &modes)
            .expect("the slave is raw");
        let done = std::sync::atomic::AtomicBool::new(false);
        let link = std::env::temp_dir().join(format!("pai-sim-pty-test-{}", std::process::id()));
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let mut bus = Bus::new([2000, 2100, 2200, 2048, 2048], [(0, 4095); 5]);
                let _ = port.serve(&mut bus, &link, || {
                    hold();
                    done.load(std::sync::atomic::Ordering::Relaxed)
                });
            });
            let out = body(&mut slave);
            done.store(true, std::sync::atomic::Ordering::Relaxed);
            out
        })
    }

    const PING: [u8; 6] = [0xff, 0xff, 0x01, 0x02, 0x01, 0xfb];
    const PING_REPLY: [u8; 6] = [0xff, 0xff, 0x01, 0x02, 0x00, 0xfc];

    /// What the slave is given in `wait`, stopping when `want` bytes are in.
    fn given(slave: &mut std::fs::File, wait: Duration, want: usize) -> Vec<u8> {
        let mut got = Vec::new();
        let until = Instant::now() + wait;
        while got.len() < want && Instant::now() < until {
            let mut fds = [PollFd::new(&*slave, PollFlags::IN)];
            let left = until.saturating_duration_since(Instant::now());
            let spec = Timespec {
                tv_sec: 0,
                tv_nsec: i64::from(left.subsec_nanos().min(20_000_000)),
            };
            if poll(&mut fds, Some(&spec)).is_ok_and(|n| n > 0) {
                let mut buffer = [0u8; 64];
                if let Ok(n) = slave.read(&mut buffer) {
                    got.extend_from_slice(&buffer[..n]);
                }
            }
        }
        got
    }

    #[test]
    fn a_request_read_after_a_hold_is_carried_out_but_gets_no_late_reply() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let hold_next = AtomicBool::new(false);
        // The loop stands, and the request is written while it does: the hold ends only after that, however slow the machine.
        let holding = AtomicBool::new(false);
        let written = AtomicBool::new(false);
        let (first, held, after) = served(
            || {
                if hold_next.swap(false, Ordering::SeqCst) {
                    holding.store(true, Ordering::SeqCst);
                    while !written.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    std::thread::sleep(Duration::from_millis(40));
                }
            },
            |slave| {
                slave.write_all(&PING).expect("the first request");
                let first = given(slave, Duration::from_secs(5), 6);
                // The body's start is over a second after its first reply.
                std::thread::sleep(START + Duration::from_millis(100));
                // The loop is held 40 ms; the request is read after it, which the body (12 ms) has given up on.
                hold_next.store(true, Ordering::SeqCst);
                while !holding.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                slave.write_all(&PING).expect("the held request");
                written.store(true, Ordering::SeqCst);
                let held = given(slave, Duration::from_millis(300), 1);
                slave.write_all(&PING).expect("the next request");
                let after = given(slave, Duration::from_secs(5), 6);
                (first, held, after)
            },
        );
        assert_eq!(first, PING_REPLY, "the first read is answered");
        assert!(held.is_empty(), "a late reply went out: {held:?}");
        assert_eq!(after, PING_REPLY, "the next request, in time, is answered");
    }

    #[test]
    fn a_reply_after_a_5_ms_wait_still_goes_out() {
        let hold_next = std::sync::atomic::AtomicBool::new(false);
        let got = served(
            || {
                if hold_next.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(5));
                }
            },
            |slave| {
                slave.write_all(&PING).expect("the first request");
                let _ = given(slave, Duration::from_secs(5), 6);
                hold_next.store(true, std::sync::atomic::Ordering::Relaxed);
                slave.write_all(&PING).expect("the request");
                given(slave, Duration::from_secs(5), 6)
            },
        );
        assert_eq!(got, PING_REPLY);
    }

    #[test]
    fn a_request_in_the_first_second_after_a_first_reply_is_answered_even_after_a_hold() {
        let hold_next = std::sync::atomic::AtomicBool::new(false);
        let got = served(
            || {
                if hold_next.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(40));
                }
            },
            |slave| {
                slave.write_all(&PING).expect("the first request");
                let _ = given(slave, Duration::from_secs(5), 6);
                hold_next.store(true, std::sync::atomic::Ordering::Relaxed);
                slave.write_all(&PING).expect("the start's next request");
                given(slave, Duration::from_secs(5), 6)
            },
        );
        assert_eq!(got, PING_REPLY, "a start is never held back");
    }

    #[test]
    fn the_first_request_of_a_port_is_answered_even_after_a_hold() {
        let hold_next = std::sync::atomic::AtomicBool::new(true);
        let got = served(
            || {
                if hold_next.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(40));
                }
            },
            |slave| {
                slave.write_all(&PING).expect("the request");
                given(slave, Duration::from_secs(5), 6)
            },
        );
        assert_eq!(got, PING_REPLY);
    }

    #[test]
    fn a_reply_left_unsent_is_counted_and_said_once_in_ten_seconds() {
        let mut held = Held::default();
        let t0 = Instant::now();
        let gap = Some(Duration::from_millis(40));
        let first = held.late_reply(t0, gap).expect("the first is said");
        assert!(
            first.contains("1 servo bus replies") && first.contains("held 40 ms"),
            "{first}"
        );
        assert!(held.late_reply(t0 + Duration::from_secs(1), gap).is_none());
        assert!(held.late_reply(t0 + Duration::from_secs(2), gap).is_none());
        let again = held
            .late_reply(t0 + Duration::from_secs(11), gap)
            .expect("said again");
        assert!(
            again.contains("3 servo bus replies") && again.contains("(4 in all)"),
            "{again}"
        );
    }
}
