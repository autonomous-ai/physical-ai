//! A line of its log never holds it (`pai_ipc::log_relay`). A paired computer or a skill would get no answer.

#[test]
fn a_full_log_does_not_hold_it() {
    assert!(pai_ipc::log_relay::ends_with_a_full_log(env!(
        "CARGO_BIN_EXE_pai-control"
    )));
}
