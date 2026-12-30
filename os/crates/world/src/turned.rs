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
    /// be told now stands as it did.
    pub(crate) fn turned(&mut self, view: &WorldView) -> Vec<(FactTurned, u64)> {
        let mut turned = Vec::new();
        for (fact, now) in stands(view) {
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
}

/// Whether a fact is so, and since when where that is said.
type Stands = Option<(bool, Option<u64>)>;

/// Each fact as it stands. None where nobody can tell.
fn stands(view: &WorldView) -> [(WorldFact, Stands); 4] {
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
    let (lamp, heard) = (view.lamp.as_ref(), view.heard.as_ref());
    [
        (
            WorldFact::Music,
            // Nothing heard yet is no music: the first of the day has begun, too.
            Some((
                heard.is_some_and(|heard| heard.music_playing_s.is_some()),
                None,
            )),
        ),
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
