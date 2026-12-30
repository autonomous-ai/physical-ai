//! For a count alone, in no build: what came onto the list of what happened, by kind and never by a word.
use pai_msgs::{PutRightWhat, WorldEventKind as K, WorldFact, WorldView};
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
    /// How far back the oldest of its own acts lies, and the oldest line, in a full list.
    acts_s: Vec<u64>,
    lines_s: Vec<u64>,
    began: Option<u64>,
    /// Each face told as come, with when, and whether it was near.
    came: BTreeMap<u64, (u64, bool)>,
    /// Somebody the eyes see is plainly none of those before: near, far, and how long after they came.
    nobody_before: [u32; 2],
    late_ms: Vec<u64>,
    came_near: [u32; 2],
    /// The comings and goings, each with what else was known in that moment.
    ways: Vec<String>,
    last_left: Option<u64>,
    after: Option<u64>,
}

impl ListCount {
    pub fn take(&mut self, view: &WorldView, now_us: u64) {
        let Some(list) = &view.happened else { return };
        let began = *self.began.get_or_insert(now_us);
        let clock = |at: u64| {
            let s = at.saturating_sub(began) / 1_000_000;
            format!("{:02}:{:02}", s / 60, s % 60)
        };
        for one in list.entries.iter().filter(|one| one.n > self.last) {
            let n = one.face.map(|face| face.n);
            let near = (view.people.iter())
                .any(|person| person.near && person.face.as_ref().map(|face| face.n) == n);
            let now_new = match (one.kind, one.rights.map(|rights| rights.what)) {
                (K::FaceCame, _) => {
                    self.came_near[usize::from(near)] += 1;
                    if let Some(n) = n {
                        self.came.insert(n, (one.at_us, near));
                    }
                    !one.unlike.is_empty()
                }
                (K::PutRight, Some(PutRightWhat::SomebodyElse)) => true,
                _ => false,
            };
            if now_new {
                self.nobody_before[usize::from(near)] += 1;
                let came = n
                    .and_then(|n| self.came.get(&n))
                    .map_or(one.at_us, |came| came.0);
                self.late_ms.push(one.at_us.saturating_sub(came) / 1_000);
            }
            if one
                .rights
                .is_some_and(|rights| rights.what == PutRightWhat::SameAsBefore)
                && let Some(after) = self
                    .after
                    .take_if(|after| one.at_us.saturating_sub(*after) < 60_000_000)
            {
                self.ways.push(format!(
                    "{} | the one who came {} s ago is one from before",
                    clock(one.at_us),
                    one.at_us.saturating_sub(after) / 1_000_000
                ));
            }
            if matches!(one.kind, K::Arrived | K::Left) {
                let signals = view.signals.as_ref();
                let desk = signals.and_then(|signals| signals.desk.as_ref());
                let body = signals.and_then(|signals| signals.body.as_ref());
                let gap = self
                    .last_left
                    .map(|left| one.since_us.saturating_sub(left) / 1_000_000);
                let head = view
                    .lamp
                    .as_ref()
                    .and_then(|lamp| lamp.posture.as_ref())
                    .is_some();
                self.ways.push(format!(
                    "{} | {:?} | since {} | at the desk: {} | a body seen {} s ago | {}{}",
                    clock(one.at_us),
                    one.kind,
                    clock(one.since_us),
                    desk.map_or("nobody says".to_owned(), |desk| format!(
                        "{:?} for {} s, sat until {} s ago",
                        desk.state,
                        now_us.saturating_sub(desk.since_us) / 1_000_000,
                        desk.sat_until_us
                            .map_or("?".to_owned(), |at| (now_us.saturating_sub(at) / 1_000_000)
                                .to_string())
                    )),
                    body.map_or("?".to_owned(), |body| (now_us.saturating_sub(body.at_us)
                        / 1_000_000)
                        .to_string()),
                    match (one.kind, gap) {
                        (K::Arrived, Some(gap)) => format!("{gap} s after they were last seen"),
                        _ => String::new(),
                    },
                    if head {
                        ""
                    } else {
                        " | no word of its own head"
                    },
                ));
                if one.kind == K::Left {
                    self.last_left = Some(one.since_us);
                } else {
                    self.after = Some(one.at_us);
                }
            }
        }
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
                let back = |at: u64| now_us.saturating_sub(at) / 1_000_000;
                let act = list.entries.iter().find(|one| one.went.is_some());
                self.acts_s.extend(act.map(|one| back(one.at_us)));
                let line = list.entries.iter().find(|one| one.heard.is_some());
                self.lines_s.extend(line.map(|one| back(one.at_us)));
                self.reach_s
                    .push(now_us.saturating_sub(first.at_us) / 1_000_000);
            }
        }
    }

    pub fn text(&self) -> String {
        let mut reach = self.reach_s.clone();
        reach.sort_unstable();
        let mut acts = self.acts_s.clone();
        acts.sort_unstable();
        let mut lines = self.lines_s.clone();
        lines.sort_unstable();
        let one_in = |all: &[u64], of: usize| all.get(all.len() / of).copied().unwrap_or(0);
        let more = format!(
            "; its oldest act {} s and {}, the oldest line {} s and {}",
            one_in(&acts, 2),
            one_in(&acts, 10),
            one_in(&lines, 2),
            one_in(&lines, 10)
        );
        let at = |of: usize| reach.get(reach.len() / of).copied().unwrap_or(0);
        let mut out = format!(
            "{} entries\nFull, it reaches back {} s in the middle, {} at one in ten ({} pictures){}\n\n| kind | entries |\n|---|---:|\n",
            self.all.values().sum::<u32>(),
            at(2),
            at(10),
            reach.len(),
            more
        );
        let mut rows: Vec<_> = self.all.iter().collect();
        rows.sort_by_key(|(_, count)| Reverse(**count));
        for (name, count) in rows {
            out.push_str(&format!("| {name} | {count} |\n"));
        }
        let mut late = self.late_ms.clone();
        late.sort_unstable();
        let at = |of: usize| late.get(late.len() / of).copied().unwrap_or(0) as f32 / 1000.0;
        out.push_str(&format!(
            "\n\"Another person\", as told by `face_came`: {} near, {} far\nThe eyes say of them they are unlike at least one from before: {} near, {} far; {:.1} s after they came in the middle, {:.1} at one in ten the latest\n\n",
            self.came_near[1], self.came_near[0], self.nobody_before[1], self.nobody_before[0], at(2),
            late.get(late.len() * 9 / 10).copied().unwrap_or(0) as f32 / 1000.0
        ));
        out.push_str(&self.ways.join("\n"));
        out.push_str(&format!(
            "\n\nA fact back within ten seconds: {:?}\n",
            self.back
        ));
        out
    }
}
