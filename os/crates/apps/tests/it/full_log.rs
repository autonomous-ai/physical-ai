//! A line of its log never holds the apps' folders or their boot start up (`pai_ipc::log_relay`): no app would start, and the unit is waited for.
use std::io::Write as _;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const MANAGE: &str = env!("CARGO_BIN_EXE_pai-apps-manage");

/// The code it ends with where its log takes no more, or none if it stands still. Each of these says one line and touches nothing.
fn ends_with_a_full_log(args: &[&str]) -> Option<i32> {
    let (_unread, mut full) = UnixStream::pair().unwrap();
    full.set_nonblocking(true).unwrap();
    while full.write(&[b'\n'; 1_024]).is_ok() {}
    full.set_nonblocking(false).unwrap();
    let mut manage = Command::new(MANAGE)
        .args(args)
        .env_remove("PAI_STORE_APPS")
        .stdin(Stdio::null())
        .stderr(OwnedFd::from(full))
        .spawn()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(20);
    while Instant::now() < until {
        if let Some(ended) = manage.try_wait().unwrap() {
            return ended.code();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    manage.kill().unwrap();
    manage.wait().unwrap();
    None
}

#[test]
fn a_full_log_holds_neither_the_folders_nor_the_boot_start() {
    assert_eq!(ends_with_a_full_log(&["folders", "one too many"]), Some(2));
    assert_eq!(ends_with_a_full_log(&["start-all"]), Some(0));
}

/// Its last line still reaches the log.
#[test]
fn its_last_line_is_not_lost() {
    for _ in 0..20 {
        let ended = Command::new(MANAGE)
            .args(["folders", "one too many"])
            .output()
            .unwrap();
        let said = String::from_utf8(ended.stderr).unwrap();
        assert!(said.ends_with("folders takes no argument\n"), "{said:?}");
    }
}
