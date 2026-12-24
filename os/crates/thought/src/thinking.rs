//! Whether the stream can think, for those who act in its place while it can't (`thought/now`,
//! contract 0.119): `pai-act` folds a lamp nobody can think for, once nobody is there.

use pai_msgs::ThoughtNow;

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

/// What `thought/now` says, and when it last said it.
#[derive(Debug, Default)]
pub struct Thinking {
    unanswered: bool,
    said: Option<(ThoughtNow, u64)>,
}

impl Thinking {
    /// An ask of the model ended: answered, whatever the answer was worth, or not.
    pub fn asked(&mut self, answered: bool) {
        self.unanswered = !answered;
    }

    /// Whether it can think now.
    pub fn thinks(&self, known: Known) -> bool {
        self.why(known).is_none()
    }

    /// What keeps it from thinking now.
    pub fn why(&self, known: Known) -> Option<&'static str> {
        if !known.model {
            Some(ThoughtNow::NO_MODEL)
        } else if known.asleep {
            Some(ThoughtNow::ASLEEP)
        } else if known.online == Some(false) {
            Some(ThoughtNow::OFFLINE)
        } else if !known.world {
            Some(ThoughtNow::NO_WORLD)
        } else if self.unanswered {
            Some(ThoughtNow::UNANSWERED)
        } else {
            None
        }
    }

    /// What to say at `now_us`: on a change, and again each [`ThoughtNow::EVERY`].
    pub fn say(&mut self, known: Known, now_us: u64) -> Option<ThoughtNow> {
        let why = self.why(known).map(str::to_owned);
        let since_us = match &self.said {
            Some((said, at)) if said.why == why => {
                if now_us.saturating_sub(*at) < ThoughtNow::EVERY.as_micros() as u64 {
                    return None;
                }
                said.since_us
            }
            _ => now_us,
        };
        let now = ThoughtNow {
            thinking: why.is_none(),
            why,
            since_us,
        };
        self.said = Some((now.clone(), now_us));
        Some(now)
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

    /// Said on a change with its new time, and again each second with the time it had.
    #[test]
    fn it_says_whether_it_can_think_on_a_change_and_each_second() {
        let mut thinking = Thinking::default();
        let first = thinking.say(WELL, 10).unwrap();
        assert_eq!(
            (first.thinking, first.why, first.since_us),
            (true, None, 10)
        );
        assert_eq!(thinking.say(WELL, 500_000), None);
        assert_eq!(thinking.say(WELL, 1_000_010).unwrap().since_us, 10);
        // The model doesn't answer: said at once, and until it answers.
        thinking.asked(false);
        let cut = thinking.say(WELL, 1_100_000).unwrap();
        assert!(!cut.thinking && cut.check().is_ok());
        assert_eq!(cut.why.as_deref(), Some(ThoughtNow::UNANSWERED));
        assert_eq!(cut.since_us, 1_100_000);
        thinking.asked(false);
        assert_eq!(thinking.say(WELL, 1_200_000), None);
        thinking.asked(true);
        assert!(thinking.say(WELL, 1_300_000).unwrap().thinking);
    }

    #[test]
    fn it_says_what_keeps_it_from_thinking() {
        for (known, why) in [
            (
                Known {
                    model: false,
                    ..WELL
                },
                ThoughtNow::NO_MODEL,
            ),
            (
                Known {
                    asleep: true,
                    ..WELL
                },
                ThoughtNow::ASLEEP,
            ),
            (
                Known {
                    online: Some(false),
                    ..WELL
                },
                ThoughtNow::OFFLINE,
            ),
            (
                Known {
                    world: false,
                    ..WELL
                },
                ThoughtNow::NO_WORLD,
            ),
        ] {
            let now = Thinking::default().say(known, 1).unwrap();
            assert_eq!(now.why.as_deref(), Some(why));
            assert_eq!(now.check(), Ok(()));
        }
        // Whether it is online isn't known: no reason not to think.
        let unknown = Known {
            online: None,
            ..WELL
        };
        assert!(Thinking::default().say(unknown, 1).unwrap().thinking);
    }
}
