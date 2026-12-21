//! Once per process, for a part the coordinator starts at each
//! conversation's start (a head sleep and wake begins a new conversation).

use std::sync::atomic::{AtomicBool, Ordering};

/// Whether this is the first time `flag` is claimed: true once, then false.
pub(crate) fn first(flag: &AtomicBool) -> bool {
    !flag.swap(true, Ordering::AcqRel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flag_is_first_once() {
        let flag = AtomicBool::new(false);
        assert!(first(&flag));
        for _ in 0..100 {
            assert!(!first(&flag));
        }
    }
}
