//! Whether the stream can think, for those who act in its place while it can't (contract 0.119):
//! `pai-act` folds a lamp nobody can think for, once nobody is there. [`crate::back`] says it.

use pai_msgs::MindState;

/// What the loop knows of itself at one look.
#[derive(Clone, Copy, Debug, Default)]
pub struct Known {
    /// It has a model to ask.
    pub model: bool,
    /// `robot/online`, when it was said.
    pub online: Option<bool>,
    /// There is a fresh `world/state` to think about.
    pub world: bool,
    /// It sleeps by itself ([`crate::sleep`]).
    pub asleep: bool,
}

/// Whether the model answers, beside what the loop [`Known`].
#[derive(Debug, Default)]
pub struct Thinking {
    unanswered: bool,
    /// The journal has it that the model can't be reached.
    said_unreached: bool,
}

impl Thinking {
    /// An ask of the model ended: answered, whatever the answer was worth, or not.
    pub fn asked(&mut self, answered: bool) {
        self.unanswered = !answered;
    }

    /// The chat at start got no answer, and the journal says so.
    pub fn unreached_at_start(&mut self) {
        self.asked(false);
        self.said_unreached = true;
    }

    /// Whether the journal still has it that the model can't be reached, and it has answered since: to be said once. After a power cut the
    /// lamp is up before its network is, and the check that reads that line held a lamp that thought well for one that needs a restart
    /// (E26 on #13122, 29 Dec).
    pub fn answers_by_now(&mut self) -> bool {
        !self.unanswered && std::mem::take(&mut self.said_unreached)
    }

    /// What keeps it from thinking now; none while it can.
    pub fn why(&self, known: Known) -> Option<&'static str> {
        if !known.model {
            Some(MindState::NO_MODEL)
        } else if known.online == Some(false) {
            Some(MindState::OFFLINE)
        } else if !known.world {
            Some(MindState::NO_WORLD)
        } else if known.asleep {
            Some(MindState::ASLEEP)
        } else if self.unanswered {
            Some(MindState::UNANSWERED)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WELL: Known = Known {
        model: true,
        online: Some(true),
        world: true,
        asleep: false,
    };

    /// The model doesn't answer: it can't think until it does.
    #[test]
    fn a_model_that_doesnt_answer_keeps_it_from_thinking() {
        let mut thinking = Thinking::default();
        assert_eq!(thinking.why(WELL), None);
        thinking.asked(false);
        assert_eq!(thinking.why(WELL), Some(MindState::UNANSWERED));
        thinking.asked(true);
        assert_eq!(thinking.why(WELL), None);
    }

    /// Not reached at start, before the network was there: the first answer takes that back, once. Steps without one don't, nor does an
    /// answer where it was reached at start.
    #[test]
    fn the_first_answer_takes_back_that_it_cant_be_reached() {
        let mut thinking = Thinking::default();
        thinking.asked(true);
        assert!(!thinking.answers_by_now());
        thinking.unreached_at_start();
        assert_eq!(thinking.why(WELL), Some(MindState::UNANSWERED));
        assert!(!thinking.answers_by_now());
        thinking.asked(false);
        assert!(!thinking.answers_by_now());
        thinking.asked(true);
        assert!(thinking.answers_by_now());
        assert!(!thinking.answers_by_now());
        assert_eq!(thinking.why(WELL), None);
    }

    #[test]
    fn it_says_what_keeps_it_from_thinking() {
        for (known, why) in [
            (
                Known {
                    model: false,
                    ..WELL
                },
                MindState::NO_MODEL,
            ),
            (
                Known {
                    online: Some(false),
                    ..WELL
                },
                MindState::OFFLINE,
            ),
            (
                Known {
                    world: false,
                    ..WELL
                },
                MindState::NO_WORLD,
            ),
        ] {
            assert_eq!(Thinking::default().why(known), Some(why));
            assert!(MindState::WHYS.contains(&why));
        }
        // Whether it is online isn't known: no reason not to think.
        let unknown = Known {
            online: None,
            ..WELL
        };
        assert_eq!(Thinking::default().why(unknown), None);
    }
}
