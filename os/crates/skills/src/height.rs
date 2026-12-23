//! A height a person asked ends when the lamp next sleeps (the PM's 18:23 on
//! #12464). The pose skill keeps a person's height on `body/stand_asked`, and
//! the bus keeps it until the next ask or power-up, so a 30% asked on 20 Dec
//! still stood the main test lamp at 30% on 23 Dec, across every restart of
//! the body. Now, when the lamp falls asleep by the one sleep rule
//! (`thought/state`: nobody seen or heard for 15 minutes), a kept height under
//! the stand as made is asked back to the stand as made, so the lamp wakes at
//! its full height. A reader of the ask can't do this alone: one started after
//! the lamp woke again can't tell that the ask came before a sleep.
//!
//! The ask is said again only as the stand as made (`StandAsked::MOST`), which
//! `pai-body` holds the same as no ask, under `pai-skills`' own name, as the
//! pose skill says it.
use pai_msgs::StandAsked;

/// Whether to ask the stand as made now, once a sleep.
#[derive(Debug, Default)]
pub struct HeightEnds {
    /// The sleep (its `since_us`) a kept height was last looked at for.
    looked_for: Option<u64>,
}

impl HeightEnds {
    pub fn new() -> Self {
        Self::default()
    }

    /// From the newest fresh `thought/state` (`asleep`, `since_us`), or none,
    /// and the share kept on `body/stand_asked`, or none: true once for each
    /// sleep, when the lamp is asleep and the kept share is under the stand
    /// as made. A sleep looked at once isn't looked at again, so a height
    /// asked while it still sleeps stays. Awake, or not known, asks nothing.
    pub fn due(&mut self, asleep: Option<(bool, u64)>, kept: Option<u8>) -> bool {
        let Some((true, since_us)) = asleep else {
            return false;
        };
        if self.looked_for == Some(since_us) {
            return false;
        }
        self.looked_for = Some(since_us);
        kept.is_some_and(|share| StandAsked { share }.check().is_ok() && share < StandAsked::MOST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The main test lamp: 30% kept since 20 Dec. It falls asleep: the stand
    /// as made is asked once, and not again while that sleep lasts.
    #[test]
    fn a_kept_height_ends_once_when_the_lamp_falls_asleep() {
        let mut ends = HeightEnds::new();
        assert!(!ends.due(Some((false, 10)), Some(30)), "awake: kept");
        assert!(!ends.due(None, Some(30)), "not known: kept");
        assert!(ends.due(Some((true, 20)), Some(30)), "asleep: ended");
        assert!(
            !ends.due(Some((true, 20)), Some(30)),
            "the same sleep: once"
        );
        // Woken and asleep again with a new height: that one ends too.
        assert!(!ends.due(Some((false, 30)), Some(60)));
        assert!(ends.due(Some((true, 40)), Some(60)));
    }

    /// Nothing kept, the stand as made, or a share the body wouldn't take:
    /// nothing to end, and that sleep isn't looked at again.
    #[test]
    fn nothing_is_asked_with_no_height_kept_under_the_stand_as_made() {
        for kept in [None, Some(100), Some(0), Some(101)] {
            let mut ends = HeightEnds::new();
            assert!(!ends.due(Some((true, 20)), kept), "{kept:?}");
        }
        let mut ends = HeightEnds::new();
        assert!(!ends.due(Some((true, 20)), None));
        // Asked while that sleep lasts (by a test, a tool): it stays.
        assert!(!ends.due(Some((true, 20)), Some(30)));
    }
}
