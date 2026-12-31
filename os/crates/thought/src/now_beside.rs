//! How things stand now, by the world (`world/state`'s `signals.now`, contract 0.590) beside the topics it is still taken from: whether the lamp is online, what has the
//! voice, the head and its work, where the head was sent, and whether the head and the arm move (#13331, 31 December). The topics decide for this one train. What
//! stands otherwise for longer than the world takes to say it again is written in the journal, by its name.
use pai_msgs::{ActHolds, ActNow, HeadSent, Moving, SaidAt};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn now<T: for<'a> Deserialize<'a>>(world: &Value, field: &str) -> Option<T> {
    T::deserialize(&world["signals"]["now"][field]).ok()
}

/// What has the head and the voice and what waits for them, and when `pai-act` said so (`act/now`).
pub fn acts(world: &Value) -> Option<(u64, ActNow)> {
    let said: SaidAt<ActNow> = now(world, "acts")?;
    said.it.check().is_ok().then_some((said.at_us, said.it))
}

/// The asks that the lamp's work has (`act/holds/tasks`).
pub fn tasks_hold(world: &Value) -> Option<ActHolds> {
    now(world, "tasks_hold")
}

/// Whether the lamp reaches the internet; none while nobody knows.
pub fn online(world: &Value) -> Option<bool> {
    now::<SaidAt<pai_msgs::Online>>(world, "online")?.it.online
}

/// Since when the head stands, or that it turns; none where the body hasn't said so lately ([`crate::stream::View::stands`]).
pub fn stands(world: &Value) -> Option<Option<u64>> {
    let head: Moving = now(world, "head")?;
    Some((!head.moves).then_some(head.since_us))
}

/// Whether the arm moves so that somebody in the room sees it, and since when.
pub fn arm(world: &Value) -> Option<Moving> {
    now(world, "arm")
}

/// Where the head was sent last.
pub fn sent(world: &Value) -> Option<HeadSent> {
    now(world, "head_sent")
}

/// Each second the world is said again, with whatever a part has only said once more: what stands otherwise after two of them is another.
const STANDS_US: u64 = 2_500_000;

/// The two ways, held against each other at every look.
#[derive(Debug, Default)]
pub struct NowBeside {
    /// Since when each fact stands otherwise, and whether that was written.
    other: BTreeMap<&'static str, (u64, bool)>,
    /// Of each fact: at how many looks one of the two said something of it, how often it changed by its own topic, and how it stood last.
    held: BTreeMap<&'static str, (u64, u64, Value)>,
    others: u64,
    /// When the count was written last.
    told_us: Option<u64>,
}

impl NowBeside {
    /// The count, every ten minutes: that nothing is written else means that all agreed only where it says how much was held against each other, and that it changed
    /// meanwhile (Reviewer 5 on #13331). A fact nobody said anything of has a 0.
    pub fn count(&mut self, now_us: u64) -> Option<String> {
        const EVERY_US: u64 = 600_000_000;
        let told_us = *self.told_us.get_or_insert(now_us);
        if now_us.saturating_sub(told_us) < EVERY_US {
            return None;
        }
        self.told_us = Some(now_us);
        let each: Vec<_> = (self.held.iter())
            .map(|(fact, (looks, changed, _))| format!("{fact} {looks} looks, {changed} changes"))
            .collect();
        let stand: Vec<_> = (self.other.iter())
            .filter(|(_, (_, written))| *written)
            .map(|(fact, _)| *fact)
            .collect();
        let stand = match stand.is_empty() {
            true => "none".to_owned(),
            false => stand.join(", "),
        };
        Some(format!(
            "now beside, held so far: {}; {} times otherwise; otherwise now: {stand}",
            each.join(" · "),
            self.others
        ))
    }

    /// `topic` is `fact` by its own topic, `world` the same by the world. A line for the journal, once for each time that they part.
    pub fn holds(
        &mut self,
        now_us: u64,
        fact: &'static str,
        topic: &Value,
        world: &Value,
    ) -> Option<String> {
        let (looks, changed, was) =
            (self.held.entry(fact)).or_insert_with(|| (0, 0, topic.clone()));
        *looks += u64::from(!topic.is_null() || !world.is_null());
        if was != topic {
            (*changed, *was) = (*changed + 1, topic.clone());
        }
        if topic == world {
            self.other.remove(fact);
            return None;
        }
        let (since_us, written) = self.other.entry(fact).or_insert((now_us, false));
        if *written || now_us.saturating_sub(*since_us) < STANDS_US {
            return None;
        }
        *written = true;
        self.others += 1;
        let missing = |side: &Value| side.is_null();
        let how = match (missing(topic), missing(world)) {
            (false, true) => "not said by the world",
            (true, false) => "said by the world alone",
            _ => "another by the world",
        };
        Some(format!(
            "now beside: {fact}: {how} ({} times so far)",
            self.others
        ))
    }
}

/// What of `act/now` the thinking goes by: whose ask has a device, and which wait for it.
pub fn held(acts: Option<&ActNow>) -> Value {
    acts.map_or(Value::Null, |acts| {
        let ids = |one: &pai_msgs::ActQueue| {
            let all = one.now.iter().chain(&one.waiting);
            all.map(|held| held.id.clone()).collect::<Vec<_>>()
        };
        json!({"head": ids(&acts.head), "voice": ids(&acts.voice)})
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What differs for a moment is the way it takes to come; what stays is written, once until they agree again.
    #[test]
    fn what_stands_otherwise_is_written_once() {
        let mut beside = NowBeside::default();
        let mut at = |s: u64, world: &Value| {
            beside
                .holds(s * 1_000_000, "online", &json!(true), world)
                .is_some()
        };
        let said: Vec<bool> = [
            (0, json!(null)),
            (1, json!(true)),
            (2, json!(null)),
            (4, json!(null)),
            (5, json!(null)),
            (6, json!(null)),
            (7, json!(true)),
            (8, json!(false)),
            (11, json!(false)),
        ]
        .iter()
        .map(|(s, world)| at(*s, world))
        .collect();
        assert_eq!(
            said,
            [false, false, false, false, true, false, false, false, true]
        );
    }

    /// The count says of each fact how much was held and whether it ever changed, and what stands otherwise still. One that nobody ever said has none.
    #[test]
    fn how_much_was_held_is_written_every_ten_minutes() {
        let mut beside = NowBeside::default();
        let mut told = Vec::new();
        for s in 0..1_300_u64 {
            let at_us = s * 1_000_000;
            beside.holds(
                at_us,
                "online",
                &json!(s >= 100),
                &json!((100..700).contains(&s)),
            );
            beside.holds(at_us, "work's asks", &Value::Null, &Value::Null);
            told.extend(beside.count(at_us));
        }
        let wanted = |looks: u64, others: u64, now: &str| {
            format!(
                "now beside, held so far: online {looks} looks, 1 changes · work's asks 0 looks, 0 changes; {others} times otherwise; otherwise now: {now}"
            )
        };
        assert_eq!(told, [wanted(601, 0, "none"), wanted(1_201, 1, "online")]);
    }

    /// Each is read as its topic says it, and none of it from a world that doesn't say.
    #[test]
    fn each_fact_is_read_from_the_world() {
        let world = json!({"signals": {"now": {"online": {"at_us": 5, "online": true, "from": "voice"}, "head": {"moves": false, "since_us": 7},
            "arm": {"moves": true, "since_us": 8}, "head_sent": {"at_us": 9, "look": 3}}}});
        assert_eq!(
            (online(&world), stands(&world)),
            (Some(true), Some(Some(7)))
        );
        assert_eq!(
            (
                arm(&world).map(|arm| arm.moves),
                sent(&world).and_then(|sent| sent.look)
            ),
            (Some(true), Some(3))
        );
        assert!(acts(&world).is_none() && tasks_hold(&world).is_none());
        assert_eq!((online(&Value::Null), stands(&Value::Null)), (None, None));
    }
}
