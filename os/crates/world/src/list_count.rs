//! For a count alone, in no build: what came onto the list of what happened, by kind and never by a word.
use pai_msgs::{WorldFact, WorldHappened};
use std::cmp::Reverse;
use std::collections::BTreeMap;

const SOON_US: u64 = 10_000_000;

#[derive(Debug, Default)]
pub struct ListCount {
    last: u64,
    all: BTreeMap<String, u32>,
    turned: BTreeMap<WorldFact, u64>,
    back: BTreeMap<String, u32>,
    oldest: Option<u64>,
    full: bool,
    reach_s: Vec<u64>,
}

impl ListCount {
    pub fn take(&mut self, list: &WorldHappened, now_us: u64) {
        for one in list.entries.iter().filter(|one| one.n > self.last) {
            let kind = format!("{:?}", one.kind);
            let name = match (one.rights, one.turned) {
                (Some(rights), _) => format!("{kind}: {:?}", rights.what),
                (_, Some(turned)) => {
                    let before = self.turned.insert(turned.fact, one.at_us);
                    if !turned.fact.is_seen_at()
                        && before.is_some_and(|before| one.at_us.saturating_sub(before) <= SOON_US)
                    {
                        *self.back.entry(format!("{:?}", turned.fact)).or_default() += 1;
                    }
                    format!("{kind}: {:?}, {}", turned.fact, turned.so)
                }
                _ => kind,
            };
            *self.all.entry(name).or_default() += 1;
        }
        self.last = self.last.max(list.n);
        if let Some(first) = list.entries.first() {
            self.full |= self.oldest.is_some_and(|before| first.n > before);
            self.oldest = Some(first.n);
            if self.full {
                self.reach_s
                    .push(now_us.saturating_sub(first.at_us) / 1_000_000);
            }
        }
    }

    pub fn text(&self) -> String {
        let mut reach = self.reach_s.clone();
        reach.sort_unstable();
        let at = |of: usize| reach.get(reach.len() / of).copied().unwrap_or(0);
        let mut out = format!(
            "{} entries\nFull, it reaches back {} s in the middle, {} at one in ten ({} pictures)\n\n| kind | entries |\n|---|---:|\n",
            self.all.values().sum::<u32>(),
            at(2),
            at(10),
            reach.len()
        );
        let mut rows: Vec<_> = self.all.iter().collect();
        rows.sort_by_key(|(_, count)| Reverse(**count));
        for (name, count) in rows {
            out.push_str(&format!("| {name} | {count} |\n"));
        }
        out.push_str(&format!(
            "\nA fact back within ten seconds: {:?}\n",
            self.back
        ));
        out
    }
}
