//! Who the lamp is and where it lives (`world/me`), kept from the settings' own topics and said only when one changes.
use pai_msgs::WorldMe;

/// The newest of each setting, and what was last said of them.
#[derive(Debug, Default)]
pub struct Me {
    now: WorldMe,
    told: Option<WorldMe>,
}

impl Me {
    /// One setting as its topic says it now. What its topic's own check refuses changes nothing.
    pub fn said(&mut self, sets: impl FnOnce(&mut WorldMe)) {
        let mut next = self.now.clone();
        sets(&mut next);
        if next.check().is_ok() {
            self.now = next;
        }
    }

    /// What the start before this one last said holds until a setting's topic says otherwise: with nobody to say it again, it
    /// isn't unknown because `pai-world` began anew.
    pub fn takes_up(&mut self, left: WorldMe) {
        if left.check().is_ok() {
            self.now = left;
        }
    }

    /// To be said now: at first, and whenever a setting is another than was last said.
    pub fn changed(&mut self) -> Option<WorldMe> {
        if self.told.as_ref() == Some(&self.now) {
            return None;
        }
        self.told = Some(self.now.clone());
        self.told.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{Energy, SetupCharacter, SetupLanguage};

    fn speaks(code: Option<&str>) -> SetupLanguage {
        SetupLanguage {
            language: code.map(str::to_owned),
        }
    }

    #[test]
    fn it_is_said_at_first_and_then_only_when_a_setting_changes() {
        let mut me = Me::default();
        assert_eq!(
            me.changed(),
            Some(WorldMe::default()),
            "nothing known is said too"
        );
        me.said(|me| me.language = Some(speaks(Some("vi"))));
        assert_eq!(me.changed().unwrap().language, Some(speaks(Some("vi"))));
        // The energy comes every five seconds, the same each time.
        for _ in 0..3 {
            me.said(|me| {
                me.energy = Some(Energy {
                    level: 4,
                    chosen: true,
                })
            });
        }
        assert!(me.changed().is_some());
        me.said(|me| {
            me.energy = Some(Energy {
                level: 4,
                chosen: true,
            })
        });
        assert_eq!(me.changed(), None);
        me.said(|me| me.language = Some(speaks(None)));
        assert_eq!(
            me.changed().unwrap().language,
            Some(speaks(None)),
            "set to none is said"
        );
    }

    #[test]
    fn a_word_its_topic_would_refuse_leaves_the_last_good_one() {
        let mut me = Me::default();
        me.said(|me| {
            me.energy = Some(Energy {
                level: 4,
                chosen: true,
            })
        });
        me.said(|me| {
            me.energy = Some(Energy {
                level: 9,
                chosen: true,
            })
        });
        me.said(|me| {
            me.character = Some(SetupCharacter {
                words: Some(String::new()),
            })
        });
        let now = me.changed().unwrap();
        assert_eq!((now.energy.unwrap().level, now.character), (4, None));
    }

    #[test]
    fn a_new_start_goes_on_from_what_the_last_one_said() {
        let mut me = Me::default();
        me.takes_up(WorldMe {
            language: Some(speaks(Some("ja"))),
            ..WorldMe::default()
        });
        me.said(|me| me.energy = Some(Energy::default()));
        let now = me.changed().unwrap();
        assert_eq!(
            (now.language, now.energy),
            (Some(speaks(Some("ja"))), Some(Energy::default()))
        );
    }
}
