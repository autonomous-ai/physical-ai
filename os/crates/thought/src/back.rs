//! What the mind says back to the world (`mind/state`, contract 0.152): whether it can think
//! ([`crate::thinking`]) and what it attends to ([`crate::stream::Stream::attends`]). `pai-world`
//! passes it on, and nobody else reads it. No words.

use pai_msgs::{MindState, ThoughtAttends};

/// What `mind/state` last said.
#[derive(Debug, Default)]
pub struct Back {
    said: Option<MindState>,
}

impl Back {
    /// What to say at `now_us`: on a change, and again each [`MindState::EVERY`]. `why` is what keeps
    /// it from thinking, none while it can; `attends` is told only while it can.
    pub fn say(
        &mut self,
        why: Option<&str>,
        attends: Option<&ThoughtAttends>,
        now_us: u64,
    ) -> Option<MindState> {
        let attends = attends.filter(|_| why.is_none());
        let same = (self.said.as_ref()).filter(|said| said.why.as_deref() == why);
        if let Some(said) = same
            && said.attends.as_ref() == attends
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
        };
        self.said = Some(state.clone());
        Some(state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{AttendsTo, ThoughtNow};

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
        let first = back.say(None, None, 10).unwrap();
        assert!(first.thinking && first.attends.is_none());
        assert_eq!(back.say(None, None, 500_000), None);
        // What it attends to is a change; since when it thinks is not.
        let on = back.say(None, Some(&mug), 500_010).unwrap();
        assert_eq!((on.since_us, on.attends.as_ref()), (10, Some(&mug)));
        assert_eq!(back.say(None, Some(&mug), 1_500_009), None);
        let again = back.say(None, Some(&mug), 1_500_010).unwrap();
        assert_eq!((again.at_us, again.since_us), (1_500_010, 10));
        // Offline: said at once, and its head is on nothing of its own.
        let off = back.say(Some(ThoughtNow::OFFLINE), Some(&mug), 1_600_000);
        let off = off.unwrap();
        assert_eq!((off.thinking, off.since_us), (false, 1_600_000));
        assert_eq!(off.attends, None);
        let well = back.say(None, Some(&mug), 1_700_000).unwrap();
        assert_eq!((well.since_us, well.attends.is_some()), (1_700_000, true));
        for said in [first, on, again, off, well] {
            said.check().unwrap();
        }
    }
}
