//! Other lamps (`docs/lamps.md`), from `pai-lamps` alone: what they say, what they ask of this lamp and
//! what becomes of it, as entries of `happened`. Told as they came, judged nowhere.
use crate::happened::{List, entry};
use pai_msgs::{
    Happened, LampsHeard, LampsInvited, LampsPlan, LampsPlanState, LampsSent, WorldEventKind,
};

/// The plan told last: a kept topic says the same one again.
#[derive(Debug, Default)]
pub(crate) struct Lamps {
    plan: Option<(String, LampsPlanState, Vec<String>)>,
}

impl Lamps {
    pub(crate) fn heard(&self, list: &mut List, said: LampsHeard, at_us: u64) {
        list.add(Happened {
            lamp: Some(said.clone()),
            ..entry(WorldEventKind::LampSaid, at_us, at_us, Some(said.id))
        });
    }

    pub(crate) fn invited(&self, list: &mut List, asked: LampsInvited, at_us: u64) {
        list.add(Happened {
            invited: Some(asked.clone()),
            ..entry(WorldEventKind::LampInvited, at_us, at_us, Some(asked.code))
        });
    }

    pub(crate) fn sent(&self, list: &mut List, sent: LampsSent, at_us: u64) {
        list.add(Happened {
            sent: Some(sent.clone()),
            ..entry(WorldEventKind::LampsSent, at_us, at_us, Some(sent.id))
        });
    }

    pub(crate) fn plan(&mut self, list: &mut List, plan: LampsPlan, at_us: u64) {
        let now = Some((plan.code.clone(), plan.state, plan.with.clone()));
        if self.plan == now {
            return;
        }
        self.plan = now;
        list.add(Happened {
            plan: Some(plan.clone()),
            ..entry(WorldEventKind::LampsPlan, at_us, at_us, Some(plan.code))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(id: &str) -> LampsHeard {
        LampsHeard {
            id: id.into(),
            from: "lamp-1a2b".into(),
            to: None,
            mine: true,
            text: "Lunch!".into(),
            in_a_row: 1,
            at_us: 5,
        }
    }

    fn plan(state: LampsPlanState) -> LampsPlan {
        LampsPlan {
            code: "ab12".into(),
            ask: "a-1".into(),
            at_us: 5,
            by: "lamp-1a2b".into(),
            with: vec!["lamp-1a2b".into()],
            index: 1,
            of: 2,
            actions: vec![pai_msgs::LampsAct {
                kind: pai_msgs::LampsActKind::Body,
                what: "nod".into(),
                args: Default::default(),
            }],
            digest: None,
            start_us: 90,
            state,
            why: (state == LampsPlanState::Off).then(|| "person".into()),
        }
    }

    #[test]
    fn a_plan_said_again_is_told_once_and_its_change_is_told() {
        let (mut lamps, mut list) = (Lamps::default(), List::default());
        lamps.heard(&mut list, heard("m1"), 5);
        for at_us in [10, 20, 30] {
            lamps.plan(&mut list, plan(LampsPlanState::Agreed), at_us);
        }
        lamps.plan(&mut list, plan(LampsPlanState::Off), 40);
        let told = list.told();
        let kinds: Vec<_> = told.entries.iter().map(|told| told.kind).collect();
        use WorldEventKind as K;
        assert_eq!(kinds, [K::LampSaid, K::LampsPlan, K::LampsPlan]);
        assert!(told.check().is_ok());
    }

    #[test]
    fn a_forget_takes_a_lamps_words_too() {
        let (lamps, mut list) = (Lamps::default(), List::default());
        lamps.heard(&mut list, heard("m1"), 5);
        assert_eq!(list.told().entries.len(), 1);
        list.forget(6);
        lamps.heard(&mut list, heard("m2"), 7);
        let told = list.told();
        assert_eq!(told.entries.len(), 1);
        assert_eq!(told.entries[0].r#ref.as_deref(), Some("m2"));
    }
}
