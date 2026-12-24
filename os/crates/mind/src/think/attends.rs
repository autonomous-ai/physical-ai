//! What the lamp attends to, for those who place its head when nothing else does
//! (`thought/attends`, contract 0.143): a state the stream holds from step to step until it names
//! another ([`crate::think::stream::Stream::attends`]). No words: what the thing is stays on `thought/step`.

use pai_msgs::ThoughtAttends;

/// What `thought/attends` last said, and when.
#[derive(Debug, Default)]
pub struct Attending {
    said: Option<(ThoughtAttends, u64)>,
}

impl Attending {
    /// What to say at `now_us` of what is held now: on a change, and again each
    /// [`ThoughtAttends::EVERY`]. Nothing while none is held, or the stream can't think: what was
    /// said then goes stale, and nobody's head stays on a thing nobody thinks of.
    pub fn say(&mut self, held: Option<&ThoughtAttends>, now_us: u64) -> Option<ThoughtAttends> {
        let Some(held) = held else {
            self.said = None;
            return None;
        };
        if let Some((said, at)) = &self.said
            && said == held
            && now_us.saturating_sub(*at) < ThoughtAttends::EVERY.as_micros() as u64
        {
            return None;
        }
        self.said = Some((held.clone(), now_us));
        Some(held.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::AttendsTo;

    #[test]
    fn it_is_said_on_a_change_and_each_second_and_not_while_nothing_is_held() {
        let mug = ThoughtAttends {
            step: "r1-1".into(),
            to: AttendsTo::Thing,
            since_us: 5,
            said_at_us: None,
            seen_at_us: Some(4),
            at: None,
        };
        let mut attending = Attending::default();
        assert_eq!(attending.say(None, 10), None);
        assert_eq!(attending.say(Some(&mug), 10), Some(mug.clone()));
        assert_eq!(attending.say(Some(&mug), 900_000), None);
        assert_eq!(attending.say(Some(&mug), 1_000_010), Some(mug.clone()));
        let person = ThoughtAttends {
            step: "r1-2".into(),
            to: AttendsTo::Person,
            ..mug.clone()
        };
        assert_eq!(
            attending.say(Some(&person), 1_000_020),
            Some(person.clone())
        );
        // Let go, then the same one again: said at once.
        assert_eq!(attending.say(None, 1_000_030), None);
        assert_eq!(attending.say(Some(&person), 1_000_040), Some(person));
    }
}
