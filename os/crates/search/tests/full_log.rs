//! A line of its log never holds it (`pai_ipc::log_relay`). Whoever asks for something to be looked up would get no answer.

#[test]
fn a_full_log_does_not_hold_it() {
    assert!(pai_ipc::log_relay::ends_with_a_full_log(env!(
        "CARGO_BIN_EXE_pai-search"
    )));
}

/// Why it ended is its last line, and it still reaches the log. Written once `main` has returned it's lost in one run of three, so more than one is asked.
#[test]
fn its_last_line_is_not_lost() {
    for _ in 0..20 {
        let ended = std::process::Command::new(env!("CARGO_BIN_EXE_pai-search"))
            .arg("--no-such-flag")
            .output()
            .unwrap();
        assert_eq!(ended.status.code(), Some(1));
        let said = String::from_utf8(ended.stderr).unwrap();
        assert!(said.contains("usage: pai-search"), "{said:?}");
    }
}
