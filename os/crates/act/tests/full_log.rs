//! A log that takes no more holds nothing up: `act/now` goes on being said, so the body doesn't take
//! `pai-act` for gone and end what plays.
use pai_msgs::ActNow;
use std::io::{ErrorKind, Write as _};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn a_full_log_holds_no_turn_of_the_loop() {
    let root = std::env::temp_dir().join(format!("act-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    // As the journal's stream when the journal doesn't keep up.
    let (_unread, mut full) = UnixStream::pair().unwrap();
    full.set_nonblocking(true).unwrap();
    while match full.write(&[b'\n'; 1_024]) {
        Ok(_) => true,
        Err(error) => {
            assert_eq!(error.kind(), ErrorKind::WouldBlock);
            false
        }
    } {}
    full.set_nonblocking(false).unwrap();
    let mut act = Command::new(env!("CARGO_BIN_EXE_pai-act"))
        .arg("--bus-root")
        .arg(&root)
        .env("PAI_STALLS_DIR", &root)
        .stdin(Stdio::null())
        .stderr(OwnedFd::from(full))
        .spawn()
        .unwrap();
    let bus = pai_bus::Bus::new(&root).unwrap();
    let mut told = Vec::new();
    let until = Instant::now() + Duration::from_secs(20);
    while told.len() < 3 && Instant::now() < until {
        if let Ok(Some(said)) = bus.latest(ActNow::TOPIC)
            && told.last() != Some(&said.header.seq)
        {
            told.push(said.header.seq);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    act.kill().unwrap();
    act.wait().unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(told.len(), 3, "{told:?}");
}
