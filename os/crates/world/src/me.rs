//! Who the lamp is and where it lives (the part `me`, contract 0.593), kept from the settings' own topics.
use pai_msgs::WorldMe;

/// The newest of each setting.
#[derive(Debug, Default)]
pub struct Me(WorldMe);

impl Me {
    /// One setting as its topic says it now. What its topic's own check refuses changes nothing.
    pub fn said(&mut self, sets: impl FnOnce(&mut WorldMe)) {
        let mut next = self.0.clone();
        sets(&mut next);
        if next.check().is_ok() {
            self.0 = next;
        }
    }

    pub fn now(&self) -> &WorldMe {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{Energy, SetupCharacter};

    #[test]
    fn a_word_its_topic_would_refuse_leaves_the_last_good_one() {
        let lively = |level| Energy {
            level,
            chosen: true,
        };
        let mut me = Me::default();
        me.said(|me| me.energy = Some(lively(4)));
        me.said(|me| me.energy = Some(lively(9)));
        me.said(|me| {
            me.character = Some(SetupCharacter {
                words: Some(String::new()),
            })
        });
        assert_eq!(
            (me.now().energy, &me.now().character),
            (Some(lively(4)), &None)
        );
    }
}
