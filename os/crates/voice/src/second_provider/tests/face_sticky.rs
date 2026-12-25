//! The sticky identity plan (`docs/face-recognition-sticky-identity-plan.md`):
//! what a line from a name the eyes hold (`PAI_FACE_STICKY`), or one held
//! with nobody in view (`PAI_FACE_NO_FACE_HOLD`), may run.
use super::*;
use crate::memory_scope::{RequestKey, RequestScope, ScopeSnapshot};

fn key(request: u64) -> RequestKey {
    RequestKey {
        worker: pai_turn_owner::BootId::new([61; 16]).unwrap(),
        session: 1,
        request,
    }
}

/// T9 (Friday's P2 on #7933): a carried line read as its person's (their
/// own face the one face in view through it,
/// `PAI_CONVERSATION_CARRIED_MEMORY`) is journalled in their record, and
/// the journal says so with counts only. A held line is kept out.
#[test]
fn a_carried_line_read_as_theirs_is_journalled() {
    let a = crate::remember::person_id("A");
    let line = worker::carried_journalled_line(7, 3);
    assert_eq!(
        line,
        "pai-voice second: request 7: a carried line read as its person's is journalled in their record (3 so far)"
    );
    let carried = RequestScope::new(key(7_814_001), ScopeSnapshot::room());
    let lease = carried.lease();
    assert!(lease.carry_conversation(&a));
    assert!(lease.read_carried());
    assert!(lease.reads_carried());
    assert!(!worker::keep_out_scoped(&lease));
    assert!(!crate::remember::kept_out(7_814_001));
    let held = RequestScope::new(key(7_814_003), ScopeSnapshot::held_of("A"));
    assert!(worker::keep_out_scoped(&held.lease()));
    assert!(crate::remember::kept_out(7_814_003));
}

/// #7814: a carried line journalled as its person's is logged once per
/// request, not once per output event: one answer's many events count 1, a
/// second request counts 2.
#[test]
fn a_carried_line_journalled_as_theirs_is_logged_once_per_request() {
    use std::sync::atomic::AtomicU64;
    let last = AtomicU64::new(u64::MAX);
    let count = AtomicU64::new(0);
    let logged: Vec<u64> = (0..49)
        .filter_map(|_| worker::carried_journalled_once(&last, &count, 7))
        .collect();
    assert_eq!(logged, [1]);
    assert_eq!(worker::carried_journalled_once(&last, &count, 8), Some(2));
    assert_eq!(worker::carried_journalled_once(&last, &count, 8), None);
    assert!(!worker::first_for_request(&last, 8));
    assert!(worker::first_for_request(&last, 9));
}
