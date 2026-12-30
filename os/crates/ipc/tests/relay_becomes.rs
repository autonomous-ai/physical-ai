//! A guarded part that becomes another program (`log_relay::replace_with`), as an updater does that puts its old build back.
//! Each test runs its own binary again, as the part, with only itself selected.
use pai_ipc::log_relay;
use std::io::Write as _;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const ROLE: &str = "PAI_IPC_RELAY_BECOMES";

/// This binary with only `test` selected, as `role`.
fn as_role(test: &str, role: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([test, "--exact", "--nocapture", "--test-threads", "1"])
        .env(ROLE, role);
    command
}

fn role() -> Option<String> {
    std::env::var(ROLE).ok()
}

#[test]
fn the_next_program_without_a_guard_says_its_lines_and_ends_well() {
    const NAME: &str = "the_next_program_without_a_guard_says_its_lines_and_ends_well";
    match role().as_deref() {
        Some("guarded") => {
            let _log = log_relay::guard();
            eprintln!("the first program's last line");
            let error = log_relay::replace_with(&mut as_role(NAME, "plain"));
            panic!("it came back: {error}");
        }
        Some(_) => {
            eprintln!("the next program's first line");
            std::process::exit(7);
        }
        None => {}
    }
    let out = as_role(NAME, "guarded").output().unwrap();
    assert_eq!(
        (
            String::from_utf8_lossy(&out.stderr).as_ref(),
            out.status.code()
        ),
        (
            "the first program's last line\nthe next program's first line\n",
            Some(7)
        )
    );
}

#[test]
fn a_program_that_cannot_be_started_leaves_the_guard_on() {
    const NAME: &str = "a_program_that_cannot_be_started_leaves_the_guard_on";
    if role().is_some() {
        let _log = log_relay::guard();
        let error = log_relay::replace_with(&mut Command::new("/no/such/program"));
        // Past the relay this line would wait for good.
        eprintln!("still here: {error}");
        std::process::exit(if error.kind() == std::io::ErrorKind::NotFound {
            7
        } else {
            1
        });
    }
    // A log that takes no more, and its other end, which nobody reads.
    let (_unread, mut full) = UnixStream::pair().unwrap();
    full.set_nonblocking(true).unwrap();
    while full.write(&[b'\n'; 1_024]).is_ok() {}
    full.set_nonblocking(false).unwrap();
    let mut part = as_role(NAME, "guarded")
        .stdout(Stdio::null())
        .stderr(OwnedFd::from(full))
        .spawn()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(20);
    let ended = loop {
        if let Some(status) = part.try_wait().unwrap() {
            break status.code();
        }
        if Instant::now() > until {
            part.kill().unwrap();
            part.wait().unwrap();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(ended, Some(7));
}
