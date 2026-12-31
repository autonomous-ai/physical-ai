//! A line of its log never holds it (`pai_ipc::log_relay`). A restart asked from the app is answered "yes", then said in the log, and only then done.
use std::io::{Read as _, Write as _};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const KEEPER: &str = env!("CARGO_BIN_EXE_pai-keeper");

#[test]
fn a_full_log_does_not_hold_it() {
    assert!(pai_ipc::log_relay::ends_with_a_full_log(KEEPER));
}

/// Asked something else than a restart, so that none is begun here: it answers, says so in its log, and ends.
#[test]
fn an_ask_from_the_app_gets_past_the_line_behind_its_answer() {
    let (_unread, mut full) = UnixStream::pair().unwrap();
    full.set_nonblocking(true).unwrap();
    while full.write(&[b'\n'; 1_024]).is_ok() {}
    full.set_nonblocking(false).unwrap();
    let mut keeper = Command::new(KEEPER)
        .arg("restart-asked")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(OwnedFd::from(full))
        .spawn()
        .unwrap();
    keeper.stdin.take().unwrap().write_all(b"{}\n").unwrap();
    let until = Instant::now() + Duration::from_secs(20);
    let ended = loop {
        if let Some(ended) = keeper.try_wait().unwrap() {
            break Some(ended);
        }
        if Instant::now() >= until {
            keeper.kill().unwrap();
            keeper.wait().unwrap();
            break None;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut answer = String::new();
    keeper.stdout.unwrap().read_to_string(&mut answer).unwrap();
    assert!(answer.contains("refused"), "{answer:?}");
    assert!(ended.is_some_and(|ended| ended.success()), "{ended:?}");
}

/// Why it ended is its last line, and it still reaches the log. Written once `main` has returned it's lost in one run of three, so more than one is asked.
#[test]
fn its_last_line_is_not_lost() {
    for _ in 0..20 {
        let ended = Command::new(KEEPER).arg("--no-such-flag").output().unwrap();
        assert_eq!(ended.status.code(), Some(2));
        let said = String::from_utf8(ended.stderr).unwrap();
        assert!(said.contains("restart-asked reads one request"), "{said:?}");
        assert!(said.ends_with("pointing at itself.\n"), "{said:?}");
    }
}
