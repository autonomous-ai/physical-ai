//! A program run with a log that takes no more: for the tests of the programs that write one.
use std::io::Write as _;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

/// Whether the program at `path`, given a flag it doesn't know, says so and ends though its log takes no
/// more: one that writes past the relay waits on that line for good.
pub fn ends_with_a_full_log(path: &str) -> bool {
    // As the journal's stream when the journal doesn't keep up.
    let (_unread, mut full) = UnixStream::pair().unwrap();
    full.set_nonblocking(true).unwrap();
    while full.write(&[b'\n'; 1_024]).is_ok() {}
    full.set_nonblocking(false).unwrap();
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
