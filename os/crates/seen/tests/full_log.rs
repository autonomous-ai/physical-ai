//! A line of its log never holds it, and what a full log lost is counted (`pai_ipc::log_relay`).

#[test]
fn a_full_log_does_not_hold_it() {
    assert!(pai_ipc::log_relay::ends_with_a_full_log(env!(
        "CARGO_BIN_EXE_pai-seen"
    )));
}

/// Its counts live in the journal, so how many of its lines never got there has to stand there too.
#[cfg(target_os = "linux")]
#[test]
fn what_a_full_log_lost_is_counted() {
    let mut run = std::process::Command::new(env!("CARGO_BIN_EXE_pai-seen"));
    let root = tempfile::tempdir().unwrap();
    run.arg("serve").arg("--bus-root").arg(root.path());
    assert!(pai_ipc::log_relay::counts_what_a_full_log_lost(run));
}
