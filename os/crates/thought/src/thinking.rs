//! Whether the stream can think, for those who act in its place while it can't (contract 0.119):
//! `pai-act` folds a lamp nobody can think for, once nobody is there. [`crate::back`] says it.

use pai_msgs::MindState;

/// What the loop knows of itself at one look.
#[derive(Clone, Copy, Debug, Default)]
pub struct Known {
    /// It has a model to ask.
    pub model: bool,
    pub asleep: bool,
    /// `robot/online`, when it was said.
    pub online: Option<bool>,
    /// There is a fresh `world/state` to think about.
    pub world: bool,
}

/// Whether the model answers, beside what the loop [`Known`].
#[derive(Debug, Default)]
pub struct Thinking {
    unanswered: bool,
}

impl Thinking {
    /// An ask of the model ended: answered, whatever the answer was worth, or not.
    pub fn asked(&mut self, answered: bool) {
        self.unanswered = !answered;
    }

    /// What keeps it from thinking now; none while it can.
    pub fn why(&self, known: Known) -> Option<&'static str> {
        if !known.model {
            Some(MindState::NO_MODEL)
        } else if known.asleep {
            Some(MindState::ASLEEP)
        } else if known.online == Some(false) {
            Some(MindState::OFFLINE)
        } else if !known.world {
            Some(MindState::NO_WORLD)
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
        asleep: false,
        online: Some(true),
        world: true,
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
                    asleep: true,
                    ..WELL
                },
                MindState::ASLEEP,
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
