//! The energy level the character keeps (#6893, `crate::energy`), as the world says it.
use pai_msgs::WorldMe;

/// The level the world last said: 0, which the body takes for 1, until it has said one. While it says none the last goes on.
#[derive(Debug, Default)]
pub struct EnergySaid(u8);

impl EnergySaid {
    /// `me` is who the lamp is, as last known (`pai_ipc::world_parts::Me::now`).
    pub fn level(&mut self, me: Option<&WorldMe>) -> u8 {
        if let Some(energy) = me.and_then(|me| me.energy) {
            self.0 = energy.level;
        }
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Before the world has said it the lamp is as calm as it can be, and one begun anew that doesn't know yet changes nothing.
    #[test]
    fn the_level_is_the_worlds_and_calm_until_it_says_one() {
        let says = |body: serde_json::Value| WorldMe::of(&body).unwrap();
        let mut said = EnergySaid::default();
        for none in [None, Some(says(serde_json::json!({})))] {
            assert_eq!(crate::energy::taken(said.level(none.as_ref())), 1);
        }
        let four = says(serde_json::json!({"energy": {"level": 4, "chosen": true}}));
        assert_eq!(said.level(Some(&four)), 4);
        assert_eq!(said.level(Some(&says(serde_json::json!({})))), 4);
        assert_eq!(said.level(None), 4);
        let calm = says(serde_json::json!({"energy": {"level": 1, "chosen": true}}));
        assert_eq!(said.level(Some(&calm)), 1);
    }
}
