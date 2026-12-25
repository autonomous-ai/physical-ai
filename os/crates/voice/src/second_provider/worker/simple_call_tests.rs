//! What `PAI_SIMPLE_CALL` turns off beside whom a line is for (`pai-call` says that).
use super::*;

#[test]
fn simple_call_removes_the_decline_tool() {
    assert!(!decline_offered(true, true));
    assert!(decline_offered(true, false));
    assert!(!decline_offered(false, false));
}

/// The audit's #10 and the switches read through
/// [`crate::second_provider::unless_simple`] (the second look, the name
/// note, the room's facts, the cut-in notes and asks, the other language):
/// off with the rule, as set without it.
#[test]
fn simple_call_turns_the_switches_read_through_it_off() {
    use crate::second_provider::unless_simple_with;
    assert_eq!(unless_simple_with(Some("on".into()), true), None);
    assert_eq!(
        unless_simple_with(Some("on".into()), false).as_deref(),
        Some("on")
    );
    assert_eq!(unless_simple_with(None, false), None);
}
