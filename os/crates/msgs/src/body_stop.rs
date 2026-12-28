//! Why `pai-body` stopped, by a fixed name: the kinds its stop note
//! (`pai_ipc::stop_note`) may say, and the crash report's `stop.kind`
//! (`pai-cloud`'s `reports::crash_body`) for it. A fixed list, so no text of
//! the body's reaches a report (`docs/body.md`, "Why it stopped").

/// The steps of making the servo port ready (`linux::Owner::prepare`), by
/// the name the step it stopped at has. [`STOPS`] opens with them.
pub const PORT_STEPS: &[&str] = &[
    "preflight",
    "pre_open_lock",
    "tty_open",
    "tty_identity",
    "tty_exclusive",
    "prior_termios",
    "configure_termios",
    "discard_waiting_input",
];

/// Why `pai-body` stopped.
pub const STOPS: &[&str] = &[
    // The servo port could not be made ready, by the step it stopped at
    // ([`PORT_STEPS`]).
    "preflight",
    "pre_open_lock",
    "tty_open",
    "tty_identity",
    "tty_exclusive",
    "prior_termios",
    "configure_termios",
    "discard_waiting_input",
    // The run ended as asked, but giving the port back failed.
    "port_cleanup",
    // The first read of the servos failed, by what the wire did.
    "first_read_timeout",
    "first_read_not_sent",
    "first_read_port_closed",
    "first_read_read_error",
    "first_read_write_error",
    "first_read_unexpected_bytes",
    "first_read_noise",
    "first_read_trailing_bytes",
    "first_read_malformed",
    "first_read_unrequested_id",
    "first_read_duplicate_reply",
    "first_read_servo_fault",
    "first_read_parameter_count",
    "first_read_missing_replies",
    "first_read_out_of_range",
    "first_read_register_width",
    "first_read_request",
    "first_read_test_miss",
    "first_read_other",
    // The body would not start, or would not go on, for another reason
    // of its own (`body::Stop::Refused`).
    "refused_pitch_window",
    "refused_stand_pitch",
    "refused_own_limits",
    "refused_arm_not_folded",
    "refused_arm_outside_window",
    "refused_fold_short",
    "refused_fold_stopped",
    "refused_wake_stopped",
    "refused_across_seam",
    "refused_beyond_wake",
    "refused_off_home",
    "refused_moved_at_torque",
    "refused_moved_at_rest",
    "refused_unplug",
    "refused_other",
    // The body ran, then stopped itself (`body::Stop`).
    "stopped_load",
    "stopped_tracking",
    "stopped_status",
    "stopped_drift",
    "stopped_temperature",
    "stopped_bus",
    "stopped_window",
    "stopped_bad_read",
    "stopped_bad_temperature",
    "stopped_overload",
    // `pai-body` could not set up a part of its own before the body ran,
    // or say its result after.
    "unplug",
    "inspection_config",
    "mood_socket",
    "lease_socket",
    "stop_signal",
    "limits",
    "gaze_socket",
    "gaze",
    "standing",
    "output",
    // None of these.
    "other",
];

/// `kind` as the list has it; none for any other text.
pub fn kind(kind: &str) -> Option<&'static str> {
    STOPS.iter().copied().find(|name| *name == kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_name_is_once_and_a_plain_token() {
        assert!(STOPS.starts_with(PORT_STEPS));
        for &name in STOPS {
            assert_eq!(
                STOPS.iter().filter(|other| **other == name).count(),
                1,
                "{name}"
            );
            assert!(
                name.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
                "{name}"
            );
            assert_eq!(kind(name), Some(name));
        }
        assert_eq!(kind("a reply did not come in time"), None);
        assert_eq!(kind("panic"), None);
    }
}
