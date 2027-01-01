//! The facts that hold still and that nothing else in `happened` tells (contract 0.571): each turn of one is an entry, so that
//! what came and went between two looks of a reader isn't lost to them.
use pai_msgs::{CannotListen, FactTurned, WorldFact, WorldView};
use std::collections::BTreeMap;

/// How each stood when it was last known.
#[derive(Debug, Default)]
pub(crate) struct Facts {
    so: BTreeMap<WorldFact, bool>,
    /// What somebody at the desk was seen at, by its count or its time.
    seen: BTreeMap<WorldFact, u64>,
}

impl Facts {
    /// Which turned with this view, and since when. A fact known for the first time has turned from nothing, and one that can't
    /// be told now stands as it did. Whether `music` plays the view alone can't say: it has none where nobody can tell, too.
    pub(crate) fn turned(
        &mut self,
        view: &WorldView,
        music: Option<bool>,
    ) -> Vec<(FactTurned, u64)> {
        let mut turned = Vec::new();
        let music = (WorldFact::Music, music.map(|so| (so, None)));
        for (fact, now) in stands(view).into_iter().chain([music]) {
            let Some((so, since_us)) = now else { continue };
            if self.so.insert(fact, so).is_some_and(|was| was != so) {
                turned.push((FactTurned { fact, so }, since_us.unwrap_or(u64::MAX)));
            }
        }
        for (fact, now) in seen_at(view) {
            // Counted anew as they stand up for a moment: fewer than before is no drink.
            let was = self.seen.insert(fact, now);
            if was.is_some_and(|was| now > was) {
                turned.push((FactTurned { fact, so: true }, u64::MAX));
            }
        }
        turned
    }

    /// What somebody was seen at is let go of: what is told of it next is where the count begins.
    pub(crate) fn doing_gone(&mut self) {
        self.seen.clear();
    }
}

/// Whether a fact is so, and since when where that is said.
type Stands = Option<(bool, Option<u64>)>;

/// Each fact as it stands. None where nobody can tell.
fn stands(view: &WorldView) -> [(WorldFact, Stands); 3] {
    let signals = view.signals.as_ref();
    let hears = signals
        .and_then(|signals| signals.listening)
        .and_then(|now| {
            match now.cannot {
                // Shut on purpose, or only just begun: neither is news of its ears.
                Some(CannotListen::Shut | CannotListen::Starting) => None,
                cannot => Some((cannot.is_some(), Some(now.since_us))),
            }
        });
    let lamp = view.lamp.as_ref();
    [
        (
            WorldFact::InNeed,
            signals.map(|signals| (signals.in_need_us.is_some(), signals.in_need_us)),
        ),
        (
            WorldFact::SignedOut,
            lamp.map(|lamp| (lamp.signed_out_since_us.is_some(), lamp.signed_out_since_us)),
        ),
        (WorldFact::CannotHear, hears),
    ]
}

/// What the one at the desk was seen at this sitting: nothing while nobody looks for it.
fn seen_at(view: &WorldView) -> Vec<(WorldFact, u64)> {
    let more = (view.signals.as_ref())
        .and_then(|signals| signals.desk.as_ref())
        .and_then(|desk| desk.seen_more);
    more.map_or_else(Vec::new, |more| {
        vec![
            (WorldFact::Drank, more.drank_times.into()),
            (WorldFact::Ate, more.ate_times.into()),
            (WorldFact::Yawned, more.yawned_us.unwrap_or(0)),
            (WorldFact::Stretched, more.stretched_us.unwrap_or(0)),
            (WorldFact::Celebrated, more.celebrated_us.unwrap_or(0)),
        ]
    })
}
