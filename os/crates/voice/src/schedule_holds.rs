//! The second route's hearing rule holds the schedule's calls on a line let
//! out only as the conversation going on (`worker::Heeding::holds_call`,
//! #1712), and keeps a request's change of the schedule whole across its chat
//! rounds ([`Change`], Fifth's gate on lamp-52e6 at 16714): what is held, and
//! what the model is told of a call held.
//!
//! It was `policy_holds`, beside the old Policy's hold on the lamp's actions
//! (`PAI_POLICY_HOLDS_ACTIONS`, #800), which no unit switched on; that went
//! with the old Policy (the PM's "the voice only shrinks"), and this is what
//! the rule itself still uses.
use serde_json::{Value, json};

/// What the model is told of an action held.
pub const HELD: &str = "Not done: it was not clear that was said to you. Do not call it again for this request. Say nothing at all.";
/// The schedule's functions that are held: those that set something to
/// come or take it away. On lamp-4ace on 16 October "Yes, give me five
/// minutes", said to someone else, set a five-minute timer (the first
/// builder on #908). Listing what is set, and changing one already set
/// (`repeat_reminder`, `snooze_reminder`), are not held (the first builder,
/// 05:57).
/// `move_reminder` (#8840) is held as a set is: it sets the one moved at
/// its new time.
pub const SCHEDULE_HELD: [&str; 4] = [
    "set_timer",
    "set_reminder",
    "cancel_reminder",
    pai_actions::schedule::MOVE,
];

/// Of [`SCHEDULE_HELD`], the two that only set something to come.
pub const SETS_TO_COME: [&str; 2] = ["set_timer", "set_reminder"];

/// Of [`SCHEDULE_HELD`], the two that take away what was set: a cancel, and
/// a move, which takes the one moved from its old time (#8840).
pub const TAKES_AWAY: [&str; 2] = ["cancel_reminder", pai_actions::schedule::MOVE];

/// A request's change of the schedule, kept whole on the second route
/// (Fifth's gate on lamp-52e6 at 16714, 29 Nov 07:01). There the hearing
/// rule holds a set on a line let out only as the conversation going on
/// (`worker::Heeding::holds_call`, #1712), and since #8840 lets a cancel or
/// a move said back to the lamp run. "Actually, make it ten." listed the
/// timers, cancelled the five-minute one and had its `set_timer` held, in
/// three chat rounds of one request: no timer was left, and the lamp said
/// "I swapped the five-minute timer for ten." So, across all of a
/// request's rounds, in their order:
/// - a set the rule holds runs once a cancel or a move of the same request
///   took its one away (the schedule answered `cancelled` or `moved` true;
///   never one that failed, found nothing, or kept the old one), so the
///   change runs whole;
/// - a cancel or a move the rule lets run is held once a call of the same
///   request in [`SCHEDULE_HELD`] was held, so nothing changes.
///
/// A line with no cancel or move that took something away in its request
/// still sets nothing, and "Actually, cancel that." still cancels. Every
/// other call is as the rule judged it.
///
/// A cancel and a move are kept apart: a move that moved its one set it
/// again at its new time (pai-actions' `move_one`), so it leaves nothing
/// missing, and each cancel is judged against the sets run after it: only a
/// cancel no later set replaced leaves one missing
/// ([`Self::cancelled_unreplaced`], Reviewer-three's two P2s on #9003).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Change {
    /// A cancel or a move of the request took its one away (`cancelled` or
    /// `moved` true).
    took_away: bool,
    /// The cancels of the request that took their one away and that no set
    /// run after them has replaced yet: one each, a set replacing the
    /// earliest still open.
    unreplaced: u32,
    /// A call of the request in [`SCHEDULE_HELD`] was held.
    held: bool,
}

/// What a request's [`Change`] makes of a call the hearing rule judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judged {
    /// As the rule judged it: held, or not.
    AsTheRule(bool),
    /// A set the rule held, run: a cancel or a move of its request took its
    /// one away, so the change runs whole.
    Whole,
    /// A cancel or a move the rule let run, held: a schedule call of its
    /// request was held, so nothing changes.
    Unchanged,
}

impl Judged {
    /// Whether the call is held.
    pub fn held(self) -> bool {
        matches!(self, Self::AsTheRule(true) | Self::Unchanged)
    }
}

impl Change {
    /// What becomes of the request's call of `name`, which the hearing rule
    /// holds or not (`held`), judged in the order the request's calls come.
    pub fn judge(&mut self, name: &str, held: bool) -> Judged {
        let judged = if held && self.took_away && SETS_TO_COME.contains(&name) {
            Judged::Whole
        } else if !held && self.held && TAKES_AWAY.contains(&name) {
            Judged::Unchanged
        } else {
            Judged::AsTheRule(held)
        };
        self.held |= judged.held() && SCHEDULE_HELD.contains(&name);
        judged
    }

    /// The request's call of `name` ran, answered `told`: a cancel or a move
    /// that took its one away lets the request's sets run; a cancel that
    /// did leaves one to replace, and a set that ran replaces one. A move
    /// replaces its own one, and none cancelled before or after it.
    pub fn ran(&mut self, name: &str, told: &Value) {
        match name {
            "cancel_reminder" if told["cancelled"] == true => {
                self.took_away = true;
                self.unreplaced += 1;
            }
            pai_actions::schedule::MOVE if told["moved"] == true => self.took_away = true,
            _ if SETS_TO_COME.contains(&name)
                && matches!(told["status"].as_str(), Some("committed" | "already_set")) =>
            {
                self.unreplaced = self.unreplaced.saturating_sub(1);
            }
            _ => {}
        }
    }

    /// Whether a cancel of the request took its one away and no set run
    /// after it has replaced it, whatever changed before it. Only then is a
    /// held set the missing replacement ("I cancelled the old one, but
    /// didn't set the new one."); after only a move, nothing is missing
    /// (Reviewer-three's two P2s on #9003).
    pub fn cancelled_unreplaced(self) -> bool {
        self.unreplaced > 0
    }
}

/// What the model is told of an action held.
pub fn held() -> Value {
    json!({"done": false, "next": HELD})
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fifth's gate on lamp-52e6 at 16714: a request's change of the
    /// schedule runs whole or not at all, across its rounds and in their
    /// order. A set the hearing rule holds runs after a cancel or a move
    /// that took its one away, never after one that failed, found nothing
    /// or kept the old one; a cancel or a move after a held set is held.
    #[test]
    fn a_requests_change_of_the_schedule_runs_whole_or_not_at_all() {
        use pai_actions::schedule::MOVE;
        // The list, the cancel, then the set the rule holds: it runs.
        let mut change = Change::default();
        assert_eq!(
            change.judge("list_reminders", false),
            Judged::AsTheRule(false)
        );
        assert_eq!(
            change.judge("cancel_reminder", false),
            Judged::AsTheRule(false)
        );
        change.ran(
            "cancel_reminder",
            &json!({"status": "committed", "id": 7, "cancelled": true}),
        );
        assert_eq!(change.judge("set_timer", true), Judged::Whole);
        assert!(change.took_away);
        // After a move that moved, the same.
        let mut change = Change::default();
        change.ran(MOVE, &json!({"moved": true, "status": "committed"}));
        assert_eq!(change.judge("set_reminder", true), Judged::Whole);
        // Nothing taken away: the set stays held.
        for (name, told) in [
            ("cancel_reminder", json!({"error": "no such reminder"})),
            (
                "cancel_reminder",
                json!({"cancelled": false, "matches": []}),
            ),
            (MOVE, json!({"moved": false, "old_kept": true})),
            ("list_reminders", json!({"items": []})),
            ("set_timer", json!({"cancelled": true})),
        ] {
            let mut change = Change::default();
            change.ran(name, &told);
            assert!(!change.took_away, "{name} {told}");
            assert_eq!(
                change.judge("set_timer", true),
                Judged::AsTheRule(true),
                "{name} {told}"
            );
        }
        // The set held first: a cancel or a move after it is held too.
        let mut change = Change::default();
        assert_eq!(change.judge("set_timer", true), Judged::AsTheRule(true));
        assert_eq!(change.judge("cancel_reminder", false), Judged::Unchanged);
        assert_eq!(change.judge(MOVE, false), Judged::Unchanged);
        // Every other call is as the rule judged it.
        assert_eq!(
            change.judge("list_reminders", false),
            Judged::AsTheRule(false)
        );
        assert_eq!(change.judge("the_time", false), Judged::AsTheRule(false));
        assert!(Judged::AsTheRule(true).held() && Judged::Unchanged.held());
        assert!(!Judged::AsTheRule(false).held() && !Judged::Whole.held());
    }

    /// Reviewer-three's two P2s on #9003: only a cancel that took its one
    /// away with no set run after it to replace it leaves one missing,
    /// whatever completed before it. A move that moved set its own one again
    /// at its new time, and replaces no other.
    #[test]
    fn only_a_cancel_with_nothing_run_after_it_leaves_one_missing() {
        use pai_actions::schedule::MOVE;
        let cancelled = json!({"status": "committed", "id": 7, "cancelled": true});
        let moved = json!({"moved": true, "status": "committed", "id": 8, "old_id": 7});
        let set = json!({"status": "committed", "id": 9, "clock": "07:11"});
        let after = |ran: &[(&str, &Value)]| {
            let mut change = Change::default();
            for (name, told) in ran {
                change.ran(name, told);
            }
            change.cancelled_unreplaced()
        };
        assert!(after(&[("cancel_reminder", &cancelled)]));
        assert!(!after(&[(MOVE, &moved)]), "a move is its own replacement");
        assert!(!after(&[
            ("cancel_reminder", &cancelled),
            ("set_timer", &set)
        ]));
        assert!(
            after(&[("cancel_reminder", &cancelled), (MOVE, &moved)]),
            "a move replaces only its own one"
        );
        assert!(after(&[
            ("cancel_reminder", &cancelled),
            ("set_reminder", &json!({"error": "not set"})),
        ]));
        assert!(!after(&[("cancel_reminder", &json!({"cancelled": false}))]));
        assert!(!after(&[]));
        // An earlier completed change never hides a later cancel's missing
        // set: each cancel is judged against the sets run after it.
        assert!(after(&[
            ("cancel_reminder", &cancelled),
            ("set_timer", &set),
            ("cancel_reminder", &cancelled),
        ]));
        assert!(after(&[(MOVE, &moved), ("cancel_reminder", &cancelled)]));
        assert!(after(&[
            ("cancel_reminder", &cancelled),
            ("cancel_reminder", &cancelled),
            ("set_timer", &set),
        ]));
        assert!(!after(&[
            ("cancel_reminder", &cancelled),
            ("cancel_reminder", &cancelled),
            ("set_timer", &set),
            ("set_reminder", &set),
        ]));
    }
}
