//! What the mind says back to the world (`mind/state`, contract 0.152): whether it can think
//! ([`crate::thinking`]), what it attends to ([`crate::stream::Stream::attends`]) and what it noticed
//! ([`Noticed`], 0.162). `pai-world` passes it on, and nobody else reads it.

use pai_msgs::{MindNotice, MindReason, MindState, MindWithheld, ThoughtAttends};

/// What the thinking knows that the talk doesn't see for itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Noticed {
    pub aware: Option<MindNotice>,
    pub saw: Option<MindNotice>,
    pub people: Option<MindNotice>,
    pub chose: Vec<MindReason>,
    pub withheld: Option<MindWithheld>,
    /// The last entry of the world's list that a whole thought was told ([`crate::list::Taken::told`]).
    pub told: Option<u64>,
    /// Whether somebody is at its own desk by what it saw there ([`crate::describe::Describer::near`]).
    pub near: Option<pai_msgs::NearBy>,
    /// What it keeps until there is room for it ([`crate::stream::Stream::wishes`]).
    pub waits: Vec<pai_msgs::MindWish>,
    /// What it has told of that is so still.
    pub said: Vec<pai_msgs::MindSaid>,
}

/// What `mind/state` last said.
#[derive(Debug, Default)]
pub struct Back {
    said: Option<MindState>,
    /// The wishes it was made of.
    wished: Vec<pai_msgs::MindWish>,
}

impl Back {
    /// What to say at `now_us`: on a change, and again each [`MindState::EVERY`]. `why` is what keeps
    /// it from thinking, none while it can; `attends` is told only while it can.
    pub fn say(
        &mut self,
        why: Option<&str>,
        attends: Option<&ThoughtAttends>,
        noticed: Noticed,
        now_us: u64,
    ) -> Option<MindState> {
        let attends = attends.filter(|_| why.is_none());
        // Asleep it is aware of nothing, and wakes to a fresh conversation. But its small look goes on, and that somebody sits down near it is
        // what `pai-world` tells it by, and so what it wakes for (`near`): an arm and a sleeve have no other sign.
        let noticed = if why == Some(MindState::ASLEEP) {
            Noticed {
                withheld: noticed.withheld,
                told: noticed.told,
                waits: noticed.waits,
                said: noticed.said,
                near: noticed.near,
                ..Noticed::default()
            }
        } else {
            noticed
        };
        let same = (self.said.as_ref()).filter(|said| said.why.as_deref() == why);
        if let Some(said) = same
            && said.attends.as_ref() == attends
            && (&said.aware, &said.saw) == (&noticed.aware, &noticed.saw)
            && (&said.people, &said.chose) == (&noticed.people, &noticed.chose)
            && (said.withheld, said.near, said.told)
                == (noticed.withheld, noticed.near, noticed.told)
            && self.wished == noticed.waits
            && said.said == noticed.said
            && now_us.saturating_sub(said.at_us) < MindState::EVERY.as_micros() as u64
        {
            return None;
        }
        let state = MindState {
            at_us: now_us,
            thinking: why.is_none(),
            why: why.map(str::to_owned),
            since_us: same.map_or(now_us, |said| said.since_us),
            attends: attends.cloned(),
            aware: noticed.aware,
            saw: noticed.saw,
            people: noticed.people,
            chose: noticed.chose,
            withheld: noticed.withheld,
            told: noticed.told,
            near: noticed.near,
            waits: (noticed.waits.iter())
                .filter(|wish| wish.check(now_us).is_ok())
                .cloned()
                .collect(),
            said: noticed.said,
        };
        // One wish that nobody may say is left out: refused as a whole, the world would have nothing at all of the thinking (Stage on #13392).
        self.wished = noticed.waits;
        self.said = Some(state.clone());
        Some(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::AttendsTo;

    #[test]
    fn it_is_said_on_a_change_and_each_second_and_attends_only_while_it_thinks() {
        let mug = ThoughtAttends {
            step: "r1-1".into(),
            to: AttendsTo::Thing,
            since_us: 5,
            said_at_us: None,
            seen_at_us: Some(4),
            at: None,
        };
        let mut back = Back::default();
        let first = back.say(None, None, Noticed::default(), 10).unwrap();
        assert!(first.thinking && first.attends.is_none());
        assert_eq!(back.say(None, None, Noticed::default(), 500_000), None);
        // What it attends to is a change; since when it thinks is not.
        let on = back
            .say(None, Some(&mug), Noticed::default(), 500_010)
            .unwrap();
        assert_eq!((on.since_us, on.attends.as_ref()), (10, Some(&mug)));
        assert_eq!(
            back.say(None, Some(&mug), Noticed::default(), 1_500_009),
            None
        );
        let again = back
            .say(None, Some(&mug), Noticed::default(), 1_500_010)
            .unwrap();
        assert_eq!((again.at_us, again.since_us), (1_500_010, 10));
        // Offline: said at once, and its head is on nothing of its own.
        let off = back.say(
            Some(MindState::OFFLINE),
            Some(&mug),
            Noticed::default(),
            1_600_000,
        );
        let off = off.unwrap();
        assert_eq!((off.thinking, off.since_us), (false, 1_600_000));
        assert_eq!(off.attends, None);
        let well = back
            .say(None, Some(&mug), Noticed::default(), 1_700_000)
            .unwrap();
        assert_eq!((well.since_us, well.attends.is_some()), (1_700_000, true));
        for said in [first, on, again, off, well] {
            said.check().unwrap();
        }
    }

    /// A wish that nobody may say, as of a kind with a name that is none, is left out, and the rest is told; the same again isn't said at every look.
    #[test]
    fn a_wish_that_cant_be_said_is_left_out_and_keeps_nothing_back() {
        let wish = |kind: &str| pai_msgs::MindWish {
            skill: "stuffy-air".into(),
            kind: Some(kind.into()),
            since_us: 5,
            people: Vec::new(),
        };
        let mut back = Back::default();
        for (kind, told) in [("no name\n", 0), ("dusty", 1)] {
            let noticed = || Noticed {
                waits: vec![wish(kind)],
                ..Noticed::default()
            };
            let said = back.say(None, None, noticed(), 10).unwrap();
            said.check().unwrap();
            assert_eq!(said.waits.len(), told);
            assert_eq!(back.say(None, None, noticed(), 20), None);
        }
    }

    /// Asleep it is aware of nothing, but what it was told may still not be kept.
    #[test]
    fn what_it_noticed_is_said_on_a_change_and_goes_as_it_falls_asleep() {
        let noticed = |what: &str| Noticed {
            aware: Some(MindNotice {
                at_us: 5,
                what: what.into(),
                forgot_us: None,
            }),
            withheld: Some(MindWithheld {
                at_us: 5,
                why: pai_msgs::memory_record::Withheld::Care,
            }),
            ..Noticed::default()
        };
        let mut back = Back::default();
        let first = back.say(None, None, noticed("Sam is back."), 10).unwrap();
        assert_eq!(first.aware, noticed("Sam is back.").aware);
        assert_eq!(back.say(None, None, noticed("Sam is back."), 11), None);
        let next = back.say(None, None, noticed("Sam sat down."), 12).unwrap();
        // Not able to think for a while, it still knows it.
        let offline = Some(MindState::OFFLINE);
        let off = back
            .say(offline, None, noticed("Sam sat down."), 13)
            .unwrap();
        assert_eq!(off.aware, next.aware);
        let asleep = Some(MindState::ASLEEP);
        let slept = back
            .say(asleep, None, noticed("Sam sat down."), 14)
            .unwrap();
        assert_eq!((slept.aware, slept.withheld), (None, next.withheld));
        // Somebody sits down as an arm and a sleeve: told all the same, or nobody ever woke it.
        let near = Some(pai_msgs::NearBy {
            at_us: 15,
            asked_us: None,
            somebody: true,
        });
        let sits = Noticed {
            near,
            ..Noticed::default()
        };
        assert_eq!(back.say(asleep, None, sits, 16).unwrap().near, near);
    }
}
