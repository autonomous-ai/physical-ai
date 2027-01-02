//! A program run with a log that takes no more: for the tests of the programs that write one.
use std::io::Write as _;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

/// A log that takes no more, as the journal's stream when the journal doesn't keep up; and its other end, which nobody reads.
fn full() -> (UnixStream, UnixStream) {
    let (unread, mut full) = UnixStream::pair().unwrap();
    full.set_nonblocking(true).unwrap();
    while full.write(&[b'\n'; 1_024]).is_ok() {}
    full.set_nonblocking(false).unwrap();
    (unread, full)
}

/// Whether the program at `path`, given a flag it doesn't know, says so and ends though its log takes no
/// more: one that writes past the relay waits on that line for good.
pub fn ends_with_a_full_log(path: &str) -> bool {
    let (_unread, full) = full();
    let mut program = std::process::Command::new(path)
        .arg("--no-such-flag")
        .stdin(std::process::Stdio::null())
        .stderr(OwnedFd::from(full))
        .spawn()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(20);
    while Instant::now() < until {
        if program.try_wait().unwrap().is_some() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    program.kill().unwrap();
    program.wait().unwrap();
    false
}

/// Whether the program `run`, which has to stay up, says how many lines of its log were dropped once a log that took no more is read again: with that number not
/// one of them is missing. More lines are written into its own stderr than the relay holds.
#[cfg(target_os = "linux")]
pub fn counts_what_a_full_log_lost(mut run: std::process::Command) -> bool {
    use std::io::Read as _;
    const LINES: usize = 6_000;
    struct Ends(std::process::Child);
    impl Drop for Ends {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let (mut unread, full) = full();
    let program = Ends(
        run.stdin(std::process::Stdio::null())
            .stderr(OwnedFd::from(full))
            .spawn()
            .unwrap(),
    );
    // Drops this end's copy of the log, too.
    drop(run);
    let until = Instant::now() + Duration::from_secs(20);
    let own = format!("/proc/{}/fd/2", program.0.id());
    // Its own pipe, once the relay is there: before, it is the log itself.
    while !std::fs::read_link(&own).is_ok_and(|to| to.to_string_lossy().starts_with("pipe:")) {
        if Instant::now() > until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut log = std::fs::OpenOptions::new().write(true).open(&own).unwrap();
    for at in 0..LINES {
        writeln!(log, "counted {at:05} of a log that takes no more").unwrap();
    }
    unread
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    let (mut came, mut buffer) = (Vec::new(), [0; 8_192]);
    while Instant::now() < until {
        match unread.read(&mut buffer) {
            Ok(0) => return false,
            Ok(n) => came.extend_from_slice(&buffer[..n]),
            Err(_) => {}
        }
        let said = String::from_utf8_lossy(&came);
        let lost: usize = said
            .lines()
            .filter_map(|line| {
                line.split_once(" log lines dropped because the journal")?
                    .0
                    .rsplit(' ')
                    .next()?
                    .parse::<usize>()
                    .ok()
            })
            .sum();
        let here = said
            .lines()
            .filter(|line| line.starts_with("counted "))
            .count();
        // Its own first lines may be among the lost ones.
        if lost > 0 && here + lost >= LINES {
            return here < LINES;
        }
    }
    false
}
