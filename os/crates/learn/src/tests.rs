use super::*;
use pai_msgs::Happened;

/// `world/state` whose list goes up to `n` and still has `entries`.
fn world(n: u64, entries: &[(u64, WorldEventKind)]) -> World {
    let entries = entries.iter().map(|(n, kind)| Happened {
        n: *n,
        kind: *kind,
        at_us: 1,
        since_us: 1,
        r#ref: None,
        face: None,
        heard: None,
        said_to: None,
        judged: None,
        said: None,
        went: None,
    });
    World {
        happened: Some(WorldHappened {
            task_faces: Default::default(),
            picture: None,
            n,
            entries: entries.collect(),
            forgot_us: None,
        }),
    }
}

/// A line counts once, and not one from before it started; nothing else in the list is a line.
#[test]
fn somebody_is_heard_once_for_each_new_line() {
    use WorldEventKind::{Heard as Line, Left};
    let mut heard = Heard::default();
    assert!(!heard.hears(&World::default()), "a world with no list");
    assert!(!heard.hears(&world(1, &[(1, Line)])), "from before");
    assert!(heard.hears(&world(2, &[(1, Line), (2, Line)])));
    assert!(!heard.hears(&world(2, &[(1, Line), (2, Line)])), "again");
    assert!(!heard.hears(&world(3, &[(2, Line), (3, Left)])));
    // The lamp started again, and the count with it.
    assert!(heard.hears(&world(1, &[(1, Line)])));
}

/// A dropped picture costs no line if the next picture still carries it, even when
/// the latest event in that picture is something else.
#[test]
fn a_line_in_a_skipped_picture_still_breaks_the_quiet_once() {
    use WorldEventKind::{Heard as Line, Left};
    let mut heard = Heard::default();
    assert!(!heard.hears(&world(1, &[(1, Line)])));
    let after_gap = world(3, &[(1, Line), (2, Line), (3, Left)]);
    assert!(heard.hears(&after_gap));
    assert!(!heard.hears(&after_gap));
}
