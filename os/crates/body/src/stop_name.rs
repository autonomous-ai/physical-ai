//! Why the body stopped, by its fixed name ([`pai_msgs::body_stop::STOPS`]),
//! for `pai-body`'s stop note (`pai_ipc::stop_note`) and so for the crash
//! report. Read off the body's own stop: its kind, or for a refusal the
//! text it was given, so a
//! refusal's text changed here needs its row here changed with it; a text
//! with no row is `refused_other` (or `first_read_other`). The text itself
//! never leaves: only the name.
use crate::body::Stop;

/// What a first read's failure says, and its name. The first row that
/// matches wins.
const FIRST_READ: &[(&str, &[&str])] = &[
    ("first_read_timeout", &["a reply did not come in time"]),
    (
        "first_read_not_sent",
        &[
            "the request was not accepted in time",
            "the servo port accepted nothing",
        ],
    ),
    ("first_read_port_closed", &["the servo port closed"]),
    (
        "first_read_unexpected_bytes",
        &["unexpected bytes before a request"],
    ),
    ("first_read_noise", &["bytes of noise"]),
    ("first_read_trailing_bytes", &["bytes after the last reply"]),
    ("first_read_malformed", &["malformed status"]),
    ("first_read_unrequested_id", &["unrequested servo ID"]),
    ("first_read_duplicate_reply", &["duplicate reply from"]),
    ("first_read_servo_fault", &["status fault flags"]),
    ("first_read_parameter_count", &["parameters, expected"]),
    ("first_read_missing_replies", &["missing servo replies"]),
    ("first_read_out_of_range", &["outside 0..=4095"]),
    (
        "first_read_register_width",
        &["that is not one byte", "that is not two bytes"],
    ),
    (
        "first_read_request",
        &[
            "is outside 1..=244",
            "wraps the register address",
            "sync-read",
        ],
    ),
    ("first_read_test_miss", &["a read missed on purpose"]),
];

/// What another refusal says, and its name. The first row that matches
/// wins.
const REFUSED: &[(&str, &[&str])] = &[
    ("refused_pitch_window", &["pitch window"]),
    ("refused_stand_pitch", &["stand pitch"]),
    ("refused_own_limits", &["stores position limits"]),
    ("refused_arm_not_folded", &["the arm is not folded"]),
    ("refused_arm_outside_window", &["found without torque at"]),
    ("refused_fold_short", &["stopped short of folded"]),
    ("refused_fold_stopped", &["held where the fold stopped"]),
    ("refused_wake_stopped", &["held where the wake stopped"]),
    ("refused_across_seam", &["more than half a turn"]),
    ("refused_beyond_wake", &["more than waking brings back"]),
    ("refused_off_home", &["counts from its home"]),
    ("refused_moved_at_torque", &["when its torque came on"]),
    (
        "refused_moved_at_rest",
        &["moved while it was let go at rest"],
    ),
    ("refused_unplug", &["unplug preparation"]),
];

fn find(rows: &[(&'static str, &[&str])], text: &str) -> Option<&'static str> {
    rows.iter()
        .find(|(_, parts)| parts.iter().any(|part| text.contains(part)))
        .map(|(name, _)| *name)
}

/// The name of a refusal's `why`.
pub fn refused(why: &str) -> &'static str {
    match why.strip_prefix("first read: ") {
        Some(detail) => find(FIRST_READ, detail).unwrap_or(
            // The port's own error, in the system's words.
            if detail.starts_with("read: ") {
                "first_read_read_error"
            } else if detail.starts_with("write: ") {
                "first_read_write_error"
            } else {
                "first_read_other"
            },
        ),
        None => find(REFUSED, why).unwrap_or("refused_other"),
    }
}

/// The name of the body's stop; none for `Cancelled`, a stop asked for.
pub fn of_stop(stop: &Stop) -> Option<&'static str> {
    Some(match stop {
        Stop::Cancelled => return None,
        Stop::Refused { why } => refused(why),
        Stop::Load { .. } => "stopped_load",
        Stop::Tracking { .. } => "stopped_tracking",
        Stop::Status { .. } => "stopped_status",
        Stop::Drift { .. } => "stopped_drift",
        Stop::Temperature { .. } => "stopped_temperature",
        Stop::Bus { .. } => "stopped_bus",
        Stop::Window { .. } => "stopped_window",
        Stop::BadRead { .. } => "stopped_bad_read",
        Stop::BadTemperature { .. } => "stopped_bad_temperature",
        Stop::Overload { .. } => "stopped_overload",
    })
}

/// The name of a run's end, and the line that decided it where it is
/// known: the port step it could not be made ready at, then the body's own
/// stop (a refusal at start by its line), then a port not given back
/// cleanly. None for a run that ended as asked, with the port given back.
#[cfg(unix)]
pub fn of_result(
    result: &crate::linux::BodyResult,
) -> Option<(&'static str, Option<pai_ipc::stop_note::Site>)> {
    if let Some(error) = &result.port.preparation_error {
        return Some((port_step(error.operation), error.at));
    }
    let stopped = match &result.body {
        Some(body) => of_stop(&body.stop).map(|kind| (kind, body.stop_at)),
        None => Some(("other", None)),
    };
    stopped.or_else(|| (!result.port.cleanup.errors.is_empty()).then_some(("port_cleanup", None)))
}

/// A port step's name as the list has it: `other` for any not there.
pub fn port_step(operation: &str) -> &'static str {
    pai_msgs::body_stop::PORT_STEPS
        .iter()
        .copied()
        .find(|name| *name == operation)
        .unwrap_or("other")
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::body_stop::STOPS;

    /// Every name given is one of the list's.
    #[test]
    fn every_name_is_one_the_list_has() {
        for (name, _) in FIRST_READ.iter().chain(REFUSED) {
            assert!(STOPS.contains(name), "{name}");
        }
        for name in [
            "first_read_read_error",
            "first_read_write_error",
            "first_read_other",
            "refused_other",
            "port_cleanup",
            "other",
        ] {
            assert!(STOPS.contains(&name), "{name}");
        }
        for step in [
            "preflight",
            "pre_open_lock",
            "tty_open",
            "tty_identity",
            "tty_exclusive",
            "prior_termios",
            "configure_termios",
            "discard_waiting_input",
        ] {
            assert_eq!(port_step(step), step);
        }
        assert_eq!(port_step("first_read_timeout"), "other");
        assert_eq!(port_step("anything"), "other");
    }

    /// The first read's own causes each have a name, apart from the port's
    /// steps and the other refusals: the field case "first read: a reply
    /// did not come in time" is `first_read_timeout`.
    #[test]
    fn each_first_read_cause_has_its_own_name() {
        for (why, want) in [
            (
                "first read: a reply did not come in time",
                "first_read_timeout",
            ),
            (
                "first read: the request was not accepted in time",
                "first_read_not_sent",
            ),
            (
                "first read: the servo port accepted nothing",
                "first_read_not_sent",
            ),
            (
                "first read: the servo port closed",
                "first_read_port_closed",
            ),
            (
                "first read: read: Input/output error (os error 5)",
                "first_read_read_error",
            ),
            (
                "first read: write: Broken pipe (os error 32)",
                "first_read_write_error",
            ),
            (
                "first read: 3 unexpected bytes before a request",
                "first_read_unexpected_bytes",
            ),
            ("first read: 7 bytes of noise", "first_read_noise"),
            (
                "first read: bytes after the last reply",
                "first_read_trailing_bytes",
            ),
            (
                "first read: malformed status: status checksum 0x01, expected 0x02",
                "first_read_malformed",
            ),
            (
                "first read: unrequested servo ID 9",
                "first_read_unrequested_id",
            ),
            (
                "first read: duplicate reply from yaw",
                "first_read_duplicate_reply",
            ),
            (
                "first read: yaw status fault flags 0x20",
                "first_read_servo_fault",
            ),
            (
                "first read: yaw replied with 2 parameters, expected 8",
                "first_read_parameter_count",
            ),
            (
                "first read: missing servo replies: joint mask 0x04",
                "first_read_missing_replies",
            ),
            (
                "first read: joint 2 read 5000, outside 0..=4095",
                "first_read_out_of_range",
            ),
            (
                "first read: a force limit that is not two bytes",
                "first_read_register_width",
            ),
            ("first read: sync-read repeats yaw", "first_read_request"),
            (
                "first read: a read missed on purpose (--miss-from, a test input)",
                "first_read_test_miss",
            ),
            ("first read: /home/somebody said no", "first_read_other"),
            (
                "pitch window 1..=2 is outside the head pitch servo's own 3..=4",
                "refused_pitch_window",
            ),
            ("a reply did not come in time", "refused_other"),
        ] {
            assert_eq!(refused(why), want, "{why}");
        }
    }

    /// The other refusals the body gives, by their texts.
    #[test]
    fn each_other_refusal_has_its_name() {
        for (why, want) in [
            (
                "stand pitch 1 is outside its head pitch servo's own 2..=3, less 4",
                "refused_stand_pitch",
            ),
            (
                "roll stores position limits 9..=1, not a range in 0..=4095",
                "refused_own_limits",
            ),
            (
                "the arm is not folded: found shoulder 1",
                "refused_arm_not_folded",
            ),
            (
                "shoulder found without torque at 9, outside its window",
                "refused_arm_outside_window",
            ),
            (
                "the shoulder stopped short of folded while lowered: Load",
                "refused_fold_short",
            ),
            ("held where the fold stopped: Load", "refused_fold_stopped"),
            ("held where the wake stopped: Load", "refused_wake_stopped"),
            (
                "roll is 3000 counts from its home, more than half a turn: not woken across the seam",
                "refused_across_seam",
            ),
            (
                "yaw is 900 counts from its home, more than waking brings back (800)",
                "refused_beyond_wake",
            ),
            ("yaw is 900 counts from its home", "refused_off_home"),
            (
                "yaw moved 40 counts when its torque came on",
                "refused_moved_at_torque",
            ),
            ("moved while it was let go at rest", "refused_moved_at_rest"),
            (
                "unplug preparation cannot recover automatically from a slump",
                "refused_unplug",
            ),
            ("/home/somebody/secret", "refused_other"),
        ] {
            assert_eq!(refused(why), want, "{why}");
        }
    }

    /// Every fixed refusal text in the body's source has a name of its own,
    /// so a new one needs a row here.
    #[test]
    fn every_refusal_in_the_body_has_a_name() {
        let source = include_str!("body.rs");
        let mut read = 0;
        for start in [
            "refuse!(report, format!(",
            "refused(format!(",
            "why: format!(",
            "why: \"",
        ] {
            for rest in source.split(start).skip(1) {
                let Some(text) = rest
                    .trim_start()
                    .strip_prefix('"')
                    .and_then(|text| text.split('"').next())
                else {
                    continue;
                };
                // Placeholders only: another error passed on.
                let plain: String = text
                    .split('{')
                    .enumerate()
                    .map(|(n, part)| match n {
                        0 => part,
                        _ => part.split_once('}').map_or("", |(_, after)| after),
                    })
                    .collect();
                if !plain.contains(|c: char| c.is_ascii_alphabetic()) {
                    continue;
                }
                read += 1;
                if text.starts_with("first read: ") {
                    continue;
                }
                let named = refused(text);
                assert_ne!(named, "refused_other", "no name for {text:?}");
            }
        }
        assert!(read >= 10, "read only {read}");
    }

    #[test]
    fn a_stop_asked_for_has_no_name_and_each_other_kind_has_its_own() {
        assert_eq!(of_stop(&Stop::Cancelled), None);
        assert_eq!(
            of_stop(&Stop::Bus {
                detail: "/home/somebody".into()
            }),
            Some("stopped_bus")
        );
        assert_eq!(
            of_stop(&Stop::Temperature {
                joint: 1,
                temperature: 70
            }),
            Some("stopped_temperature")
        );
        assert_eq!(
            of_stop(&Stop::Refused {
                why: "first read: a reply did not come in time".into()
            }),
            Some("first_read_timeout")
        );
    }
}
