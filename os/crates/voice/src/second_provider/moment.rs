//! A moment's silence is the model's own choice (#10683). A skill's own
//! note marked `moment` by pai-skills' trigger run is framed as a moment
//! here ([`crate::say::moment_turn`]), and only that turn is offered
//! [`crate::say::STAY_QUIET`]. The model's
//! call of it, never the words of its answer, ends the turn: the round's
//! other calls (a glance) run, no round follows, and the say is answered
//! `unsaid` when none of the answer's words went out.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_moments_own_call_leaves_it_unsaid() {
        let written = |moment, quoted| Asker::Written {
            looking: false,
            search: false,
            quoted,
            news: false,
            moment,
            typed: false,
        };
        assert!(of_asker(written(true, false)));
        // Unmarked, quoted, or a person's line: no moment.
        assert!(!of_asker(written(false, false)));
        assert!(!of_asker(written(true, true)));
        assert!(!of_asker(Asker::Spoken));
        assert!(quiet_call(true, crate::say::STAY_QUIET));
        assert!(!quiet_call(false, crate::say::STAY_QUIET));
        assert!(!quiet_call(true, "look_at"));
    }
}
