//! How each skill it did was taken: what they did or said after it, as far as it was seen. Told only when
//! each was last done, the model came to somebody who took no notice of any hint with the next one every
//! quarter of an hour. No count and no pause is behind it: what to make of a hint that nobody took up is
//! the model's to judge.
use pai_mind::now::for_how_long;

/// The most of them told, the newest: room is the only limit.
const MOST: usize = 12;

/// A skill it did by itself, and the first thing they did after it and before the next one.
#[derive(Clone, Debug)]
struct Done {
    at_us: u64,
    skill: String,
    then: Option<(&'static str, u64)>,
}

/// Those done, oldest first. No words of theirs are kept, only that they spoke.
#[derive(Clone, Debug, Default)]
pub(crate) struct Taken(Vec<Done>);

impl Taken {
    pub(crate) fn done(&mut self, skill: &str, at_us: u64) {
        self.0.push(Done {
            at_us,
            skill: skill.to_owned(),
            then: None,
        });
        let past = self.0.len().saturating_sub(MOST);
        self.0.drain(..past);
    }

    /// Nothing from before a forget is told.
    pub(crate) fn forget(&mut self) {
        self.0.clear();
    }

    /// What they did at `at_us`: it belongs to the newest skill done before it.
    fn then(&mut self, what: &'static str, at_us: u64) {
        let before = self.0.iter_mut().rev().find(|done| done.at_us < at_us);
        if let Some(done) = before
            && done.then.is_none_or(|(_, first)| at_us < first)
        {
            done.then = Some((what, at_us));
        }
    }

    /// They said something to the lamp at `at_us`.
    pub(crate) fn said(&mut self, at_us: u64) {
        self.then("they spoke to you", at_us);
    }

    /// What the eyes last saw of whoever sits `at` the desk.
    pub(crate) fn seen(&mut self, at: &pai_msgs::AtDesk) {
        let seen = at.last_seen.unwrap_or_default();
        let more = at.seen_more.unwrap_or_default();
        for (what, at_us) in [
            ("they drank", seen.drank_us),
            ("they ate", seen.ate_us),
            ("they took a break", seen.break_us),
            ("they stretched", more.stretched_us),
        ] {
            if let Some(at_us) = at_us {
                self.then(what, at_us);
            }
        }
    }

    /// One line on those done since `sat_us`, when they sat down; none without any.
    pub(crate) fn told(&self, sat_us: u64, now_us: u64) -> Option<String> {
        const NOTHING: &str = "they sat on as before and said nothing to it";
        let mut told: Vec<(Vec<String>, Option<String>)> = Vec::new();
        for done in self.0.iter().filter(|done| done.at_us >= sat_us) {
            let ago = for_how_long(now_us.saturating_sub(done.at_us));
            let one = format!("{} {ago} ago", done.skill);
            let then = done.then.map(|(what, at_us)| {
                let after = for_how_long(at_us.saturating_sub(done.at_us));
                format!("{what} {after} later")
            });
            match told.last_mut() {
                Some((alike, None)) if then.is_none() => alike.push(one),
                _ => told.push((vec![one], then)),
            }
        }
        let told: Vec<String> = (told.iter())
            .map(|(alike, then)| {
                let then = then.as_deref().unwrap_or(NOTHING);
                format!("{}: {then}", alike.join(", "))
            })
            .collect();
        (!told.is_empty()).then(|| {
            format!(
                "What you did of these since they sat down, and what they did then: {}.\n",
                told.join("; ")
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60_000_000;

    #[test]
    fn what_they_did_belongs_to_the_newest_skill_before_it() {
        let mut taken = Taken::default();
        assert_eq!(taken.told(0, MIN), None);
        taken.done("light-out", 5 * MIN);
        taken.done("rest-your-eyes", 20 * MIN);
        taken.done("posture", 25 * MIN);
        taken.done("sip-of-water", 40 * MIN);
        let desk = |drank_us: u64| -> pai_msgs::AtDesk {
            serde_json::from_value(serde_json::json!({"state": "at_desk", "since_us": 10 * MIN,
                "sitting_since_us": 10 * MIN, "last_seen": {"since_us": 10 * MIN, "drank_us": drank_us}}))
            .unwrap()
        };
        taken.seen(&desk(42 * MIN));
        // A second sip isn't what came of the hint.
        taken.seen(&desk(50 * MIN));
        taken.done("stand-up", 55 * MIN);
        taken.said(56 * MIN);
        assert_eq!(
            taken.told(10 * MIN, 60 * MIN).unwrap(),
            "What you did of these since they sat down, and what they did then: rest-your-eyes 40 min \
             ago, posture 35 min ago: they sat on as before and said nothing to it; sip-of-water 20 min \
             ago: they drank 2 min later; stand-up 5 min ago: they spoke to you 1 min later.\n"
        );
        taken.forget();
        assert_eq!(taken.told(10 * MIN, 60 * MIN), None);
    }

    #[test]
    fn a_long_day_keeps_the_newest() {
        let mut taken = Taken::default();
        for n in 1..=MOST as u64 + 3 {
            taken.done("posture", n * MIN);
        }
        assert_eq!(taken.0.len(), MOST);
        assert_eq!(taken.0[0].at_us, 4 * MIN);
    }
}
