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

/// A held line is kept out of the journal.
#[test]
fn a_held_line_is_kept_out_of_the_journal() {
    let held = RequestScope::new(key(7_814_003), ScopeSnapshot::held_of("A"));
    assert!(worker::keep_out_scoped(&held.lease()));
    assert!(crate::remember::kept_out(7_814_003));
}
