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
        while !stop() {
            if let Some(line) = held.round_starts(Instant::now()) {
                eprintln!("{line}");
            }
            match self.master.read(&mut buffer) {
                Ok(n) if n > 0 => {
                    let reply = bus.feed(&buffer[..n]);
                    if !reply.is_empty() {
                        write_all(&mut self.master, &reply)?;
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

/// The three parts of the serving loop's last round, so that a round held past [`HELD`] says where the time went: in the
/// read and the bus (our own work), or in the wait (the thread was not given the CPU back after its poll).
#[derive(Default)]
struct Held {
    start: Option<Instant>,
    worked: Duration,
    waited: Duration,
    worked_at: Option<Instant>,
    said: Option<Instant>,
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
                    "pai-sim: the servo bus was not served for {} ms (the read and the bus's step took {} ms, the wait for the body {} ms): pai-body ends its run when its reads go unanswered for half a second",
                    round.as_millis(),
                    self.worked.as_millis(),
                    self.waited.as_millis()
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
}
