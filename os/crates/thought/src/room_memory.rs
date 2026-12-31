//! Whether the lamp knows what it sees, by every view of its room that it remembers and not by the last one from the same stand of the arm (the PM on #13392, 1 January: 155 places
//! "never seen" an hour in one office, and 1 to 4 by this). Grey pictures alone, on the lamp; no words, no model, and it knows no people.
//!
//! This is `os/tools/brain-counts/looks/room/room_memory.py` in the program, and is held against it picture by picture (`examples/room_memory.rs`). In five steps:
//! 1. Where the remembered views lie under this one: by the picture itself, a phase correlation against each. The [`TOP`] highest are tried, and the two newest as they lie.
//! 2. A view counts only where it lies right: more than [`TRUST`] of what both show must be alike. Near things move against far ones as the arm lifts, so each spot may lie up to
//!    [`OFF`] points aside.
//! 3. Alike is structure and contrast in windows an eighth of the picture high, never brightness: a lamp turned up is no news.
//! 4. A spot is known if any view that lies right shows it so. What none shows is new, and so is what lies past them all.
//! 5. New counts only once it has been still for [`REST_S`]: a hand that moves isn't a thing, the cup it leaves behind is.
//!
//! Before a plain wall the picture is taken to have turned after a thing that moves, and then the thing seems to lie still: a look too many, and nothing lost. Asked to follow only what
//! most of the picture follows it found 161 of 202 things on film, for 168, with as many looks; so it stays (1 January).
use rustfft::{Fft, FftPlanner, num_complex::Complex};
use std::sync::Arc;

/// So that two empty spots are alike, whatever their grain.
const FLAT: f32 = 60.0;
/// How alike a spot is to one it knows, 1 the same and 0 nothing.
const LIKE: f32 = 0.45;
/// The least share of the picture that is a spot.
const AREA: f32 = 0.003;
/// How long it has been still, in seconds.
const REST_S: f32 = 1.0;
/// The most views it remembers.
const KEEP: usize = 150;
const TOP: usize = 6;
const OFF: isize = 2;
const TRUST: f32 = 0.5;
/// How alike a spot is to itself in the picture before, to be still.
const STILL: f32 = 0.6;
/// How much of this picture a view has to reach, to be held against it.
const REACHES: f32 = 0.15;
/// How far aside a view may lie, as a share of the picture.
const ASIDE: f32 = 0.6;

/// What a picture has that the room hadn't.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// None of its views shows it: one look, at this spot.
    New,
    /// A thing that was new is gone, and the spot is as before: told, and no model is asked.
    Back,
}

/// A spot of the newest picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub kind: Kind,
    /// How much of the picture it is.
    pub share: f32,
    /// How much of the picture lies past all it remembers, of that.
    pub past: f32,
    /// Which points it is, a row after the other; all of them in the first picture ever.
    pub points: Vec<bool>,
}

struct View {
    at_us: u64,
    grey: Vec<f32>,
    mean: Vec<f32>,
    spread: Vec<f32>,
    waves: Vec<Complex<f32>>,
    /// Where the thing is that this view was remembered for.
    spot: Option<Vec<bool>>,
}

/// How far a remembered view lies aside: what stands at (row, column) here stands so many rows down and columns to the right there.
type Aside = (isize, isize);

struct Waves {
    along: Arc<dyn Fft<f32>>,
    down: Arc<dyn Fft<f32>>,
    back_along: Arc<dyn Fft<f32>>,
    back_down: Arc<dyn Fft<f32>>,
}

/// The room as its views have it.
pub struct Room {
    high: usize,
    wide: usize,
    /// The side of a window in which two spots are held against each other.
    side: usize,
    window: Vec<f32>,
    /// How far aside a view can be cut.
    most: Aside,
    waves: Waves,
    views: Vec<View>,
    before: Option<View>,
    /// For how long each point has been new and still, in seconds, and the same of what is gone.
    new_s: Vec<f32>,
    gone_s: Vec<f32>,
}

impl Room {
    /// For pictures of this size.
    pub fn new(high: usize, wide: usize) -> Self {
        let mut planner = FftPlanner::new();
        let hann = |at: usize, many: usize| {
            0.5 - 0.5 * (std::f64::consts::TAU * at as f64 / (many - 1) as f64).cos()
        };
        let window = (0..high * wide)
            .map(|at| (hann(at / wide, high) * hann(at % wide, wide)) as f32)
            .collect();
        let most = |size: usize| (size as f32 * ASIDE) as isize + OFF + 1;
        Self {
            high,
            wide,
            side: ((high / 8) | 1).max(5),
            window,
            most: (most(high), most(wide)),
            waves: Waves {
                along: planner.plan_fft_forward(wide),
                down: planner.plan_fft_forward(high),
                back_along: planner.plan_fft_inverse(wide),
                back_down: planner.plan_fft_inverse(high),
            },
            views: Vec::new(),
            before: None,
            new_s: vec![0.0; high * wide],
            gone_s: vec![0.0; high * wide],
        }
    }

    /// How many views it remembers.
    pub fn views(&self) -> usize {
        self.views.len()
    }

    /// The picture taken at `at_us`, a byte a point: what is in it that the room hadn't, once that has been still.
    pub fn sees(&mut self, at_us: u64, grey: &[u8]) -> Option<Spot> {
        let view = self.view(at_us, grey);
        if self.views.is_empty() {
            self.new_s.fill(0.0);
            self.gone_s.fill(0.0);
            self.before = Some(view.again());
            self.views.push(view);
            return Some(Spot {
                kind: Kind::New,
                share: 1.0,
                past: 1.0,
                points: vec![true; self.high * self.wide],
            });
        }
        let (known, gone, lie) = self.holds_against_all(&view);
        self.counts_what_is_still(&view, &known, &gone);
        self.before = Some(view.again());
        for kind in [Kind::New, Kind::Back] {
            let Some((ripe, share, past)) = self.ripe(kind, &known) else {
                continue;
            };
            if kind == Kind::Back {
                // Told once.
                for (which, aside, _) in &lie {
                    let has = (self.views[*which].spot.as_ref())
                        .is_some_and(|spot| self.any_of(spot, *aside, &ripe));
                    if has {
                        self.views[*which].spot = None;
                    }
                }
            }
            let is_thing = kind == Kind::New && past < 0.5 * share;
            let spot = is_thing.then(|| self.grown(&ripe, 2));
            self.views.push(View { spot, ..view });
            if self.views.len() > KEEP {
                self.views.remove(0);
            }
            self.new_s.fill(0.0);
            self.gone_s.fill(0.0);
            return Some(Spot {
                kind,
                share,
                past,
                points: ripe,
            });
        }
        None
    }

    fn view(&self, at_us: u64, grey: &[u8]) -> View {
        let grey: Vec<f32> = grey.iter().map(|point| f32::from(*point)).collect();
        let grey = self.softened(&grey);
        let many = grey.len() as f32;
        let mean_all = grey.iter().sum::<f32>() / many;
        let spread_all = grey.iter().map(|at| (at - mean_all).powi(2)).sum::<f32>() / many;
        let deep = spread_all.sqrt() + 4.0;
        let mut waves: Vec<_> = (grey.iter().zip(&self.window))
            .map(|(at, window)| Complex::new((at - mean_all) / deep * window, 0.0))
            .collect();
        self.transform(&mut waves, &self.waves.along, &self.waves.down);
        let mean = self.boxed(&grey);
        let squares: Vec<f32> = grey.iter().map(|at| at * at).collect();
        let spread = (self.boxed(&squares).iter().zip(&mean))
            .map(|(square, mean)| (square - mean * mean).max(0.0))
            .collect();
        View {
            at_us,
            grey,
            mean,
            spread,
            waves,
            spot: None,
        }
    }

    /// How well each point is known by the views that lie right, below nothing where none reaches; which points show again what was there before a thing came; and where those
    /// views lie, each with how much of it is alike.
    #[allow(clippy::type_complexity)]
    fn holds_against_all(&self, view: &View) -> (Vec<f32>, Vec<bool>, Vec<(usize, Aside, f32)>) {
        let many = self.views.len();
        let newest = (many.saturating_sub(2)..many).map(|which| (which, (0, 0)));
        let tries: Vec<_> = self.lies(view).into_iter().chain(newest).collect();
        let mut held: Vec<(usize, Aside, f32, Vec<f32>)> = Vec::new();
        for (which, aside) in tries {
            let far = |by: isize, size: usize| by.unsigned_abs() as f32 > size as f32 * ASIDE;
            if far(aside.0, self.high) || far(aside.1, self.wide) {
                continue;
            }
            let alike = self.best(view, &self.views[which], aside);
            let reached = alike.iter().filter(|like| **like >= 0.0).count();
            let same = alike.iter().filter(|like| **like > LIKE).count();
            if (reached as f32) < REACHES * alike.len() as f32
                || (same as f32) < TRUST * reached as f32
            {
                continue;
            }
            let right = same as f32 / reached as f32;
            match held.iter_mut().find(|one| one.0 == which) {
                Some(one) => {
                    if right > one.2 {
                        (one.1, one.2) = (aside, right);
                    }
                    (one.3.iter_mut().zip(&alike)).for_each(|(was, now)| *was = was.max(*now));
                }
                None => held.push((which, aside, right, alike)),
            }
        }
        // From old to new: a newer view has the last word on what is gone.
        held.sort_by_key(|one| one.0);
        let size = self.high * self.wide;
        let (mut known, mut gone) = (vec![-1.0_f32; size], vec![false; size]);
        for (which, aside, _, alike) in &held {
            if let Some(spot) = &self.views[*which].spot {
                for at in 0..size {
                    if self.there(spot, *aside, at) {
                        gone[at] =
                            alike[at] < LIKE && (gone[at] || alike[at] >= 0.0 && known[at] >= LIKE);
                    }
                }
            }
            (known.iter_mut().zip(alike)).for_each(|(known, like)| *known = known.max(*like));
        }
        let lie = held
            .into_iter()
            .map(|(which, aside, right, _)| (which, aside, right));
        (known, gone, lie.collect())
    }

    /// Counts on for how long each point has been new, and gone, while it stays as it was in the picture before.
    fn counts_what_is_still(&mut self, view: &View, known: &[f32], gone: &[bool]) {
        let Some(before) = &self.before else {
            return;
        };
        let (_, aside) = self.lies_on(view, before);
        let follows = aside.0.abs() < self.most.0 - 3 && aside.1.abs() < self.most.1 - 3;
        let mut same = self.alike(view, before, (0, 0));
        if follows && aside != (0, 0) {
            let moved = self.alike(view, before, aside);
            (same.iter_mut().zip(&moved)).for_each(|(same, moved)| *same = same.max(*moved));
        }
        let since_s = view.at_us.saturating_sub(before.at_us) as f32 / 1e6;
        let count = |was: &[f32], counts: &dyn Fn(usize) -> bool| -> Vec<f32> {
            let older = |at| match follows {
                true => self.from(at, aside).map_or(0.0, |from| was[from]),
                false => 0.0,
            };
            (0..was.len())
                .map(|at| match counts(at) && same[at] > STILL {
                    true => older(at) + since_s,
                    false => 0.0,
                })
                .collect()
        };
        let new_s = count(&self.new_s, &|at| known[at] < LIKE);
        let gone_s = count(&self.gone_s, &|at| gone[at]);
        (self.new_s, self.gone_s) = (new_s, gone_s);
    }

    /// Which points have been so for long enough, how much of the picture that is, and how much of it no view reaches. What is a point or two wide is none. The rim isn't asked.
    fn ripe(&self, kind: Kind, known: &[f32]) -> Option<(Vec<bool>, f32, f32)> {
        let ages = match kind {
            Kind::New => &self.new_s,
            Kind::Back => &self.gone_s,
        };
        let rim = self.side / 2;
        let is_inner = |row: usize, column: usize| {
            (rim..self.high - rim).contains(&row) && (rim..self.wide - rim).contains(&column)
        };
        // Each point with those beside it, past the rim as if they were: away with what is thin, and what is left as large as before.
        let beside = |of: &[bool], outside: bool, all: bool| -> Vec<bool> {
            (0..of.len())
                .map(|at| {
                    let (row, column) = (at / self.wide, at % self.wide);
                    if !is_inner(row, column) {
                        return false;
                    }
                    let mut near = (row - 1..=row + 1)
                        .flat_map(|row| (column - 1..=column + 1).map(move |column| (row, column)))
                        .map(|(row, column)| match is_inner(row, column) {
                            true => of[row * self.wide + column],
                            false => outside,
                        });
                    if all {
                        near.all(|is| is)
                    } else {
                        near.any(|is| is)
                    }
                })
                .collect()
        };
        let old: Vec<bool> = ages.iter().map(|age| *age >= REST_S).collect();
        let ripe = beside(&beside(&old, true, true), false, false);
        let inner = ((self.high - 2 * rim) * (self.wide - 2 * rim)) as f32;
        let share = ripe.iter().filter(|is| **is).count() as f32 / inner;
        let past = (ripe.iter().zip(known)).filter(|(is, known)| **is && **known < 0.0);
        let past = past.count() as f32 / inner;
        (share >= AREA).then_some((ripe, share, past))
    }

    /// Where the views lie that this picture may be of, by their waves: the likeliest first.
    fn lies(&self, view: &View) -> Vec<(usize, Aside)> {
        let mut all: Vec<_> = (self.views.iter().enumerate())
            .map(|(which, other)| (which, self.lies_on(view, other)))
            .collect();
        all.sort_by(|(_, (one, _)), (_, (other, _))| other.total_cmp(one));
        let best = all.into_iter().take(TOP);
        best.map(|(which, (_, aside))| (which, aside)).collect()
    }

    /// How surely `other` lies aside of `view`, and how far.
    fn lies_on(&self, view: &View, other: &View) -> (f32, Aside) {
        let mut both: Vec<_> = (other.waves.iter().zip(&view.waves))
            .map(|(other, view)| {
                let both = other * view.conj();
                both / (both.norm() + 1e-6)
            })
            .collect();
        self.transform(&mut both, &self.waves.back_along, &self.waves.back_down);
        let (at, peak) = (both.iter().enumerate())
            .map(|(at, wave)| (at, wave.re))
            .fold(
                (0, f32::MIN),
                |best, one| if one.1 > best.1 { one } else { best },
            );
        let turned = |by: usize, size: usize| match by > size / 2 {
            true => by as isize - size as isize,
            false => by as isize,
        };
        let aside = (
            turned(at / self.wide, self.high),
            turned(at % self.wide, self.wide),
        );
        (peak / both.len() as f32, aside)
    }

    fn transform(
        &self,
        points: &mut [Complex<f32>],
        along: &Arc<dyn Fft<f32>>,
        down: &Arc<dyn Fft<f32>>,
    ) {
        along.process(points);
        let mut columns = vec![Complex::default(); points.len()];
        for (at, point) in points.iter().enumerate() {
            columns[at % self.wide * self.high + at / self.wide] = *point;
        }
        down.process(&mut columns);
        for (at, point) in points.iter_mut().enumerate() {
            *point = columns[at % self.wide * self.high + at / self.wide];
        }
    }

    /// Where what stands at `at` stands in a view that lies so far aside, if it reaches there.
    fn from(&self, at: usize, (down, right): Aside) -> Option<usize> {
        let row = (at / self.wide).checked_add_signed(down)?;
        let column = (at % self.wide).checked_add_signed(right)?;
        (row < self.high && column < self.wide).then(|| row * self.wide + column)
    }

    fn there(&self, spot: &[bool], aside: Aside, at: usize) -> bool {
        self.from(at, aside).is_some_and(|from| spot[from])
    }

    fn any_of(&self, spot: &[bool], aside: Aside, points: &[bool]) -> bool {
        (0..points.len()).any(|at| points[at] && self.there(spot, aside, at))
    }

    /// For each point how much of `other`, so far aside, is in `view`: 1 the same, 0 nothing, below nothing where it doesn't reach.
    fn alike(&self, view: &View, other: &View, aside: Aside) -> Vec<f32> {
        let size = self.high * self.wide;
        let from: Vec<Option<usize>> = (0..size).map(|at| self.from(at, aside)).collect();
        let both: Vec<f32> = (from.iter().zip(&view.grey))
            .map(|(from, grey)| from.map_or(0.0, |from| other.grey[from] * grey))
            .collect();
        (self.boxed(&both).iter().enumerate())
            .map(|(at, both)| match from[at] {
                None => -1.0,
                Some(from) => {
                    let together = both - view.mean[at] * other.mean[from];
                    (2.0 * together + FLAT) / (view.spread[at] + other.spread[from] + FLAT)
                }
            })
            .collect()
    }

    /// The same with each point up to [`OFF`] aside of that, as it fits it best.
    fn best(&self, view: &View, other: &View, (down, right): Aside) -> Vec<f32> {
        let ways = (-OFF..=OFF).step_by(OFF as usize);
        let near = ways.flat_map(|by| (-OFF..=OFF).step_by(OFF as usize).map(move |to| (by, to)));
        let near = near.map(|(by, to)| (down + by, right + to));
        let near =
            near.filter(|(down, right)| down.abs() < self.most.0 && right.abs() < self.most.1);
        near.map(|aside| self.alike(view, other, aside))
            .reduce(|mut best, one| {
                (best.iter_mut().zip(&one)).for_each(|(best, one)| *best = best.max(*one));
                best
            })
            .unwrap_or_else(|| vec![-1.0; self.high * self.wide])
    }

    /// `points` and all within `by` of them.
    fn grown(&self, points: &[bool], by: usize) -> Vec<bool> {
        (0..points.len())
            .map(|at| {
                let (row, column) = (at / self.wide, at % self.wide);
                let rows = row.saturating_sub(by)..(row + by + 1).min(self.high);
                rows.into_iter().any(|row| {
                    (column.saturating_sub(by)..(column + by + 1).min(self.wide))
                        .any(|column| points[row * self.wide + column])
                })
            })
            .collect()
    }

    /// Each point with a quarter of those beside it: the camera's grain.
    fn softened(&self, points: &[f32]) -> Vec<f32> {
        self.each_way(points, |line, at| {
            let last = line.len() - 1;
            let before = line[at.abs_diff(1)];
            let behind = line[if at == last { last - 1 } else { at + 1 }];
            0.25 * before + 0.5 * line[at] + 0.25 * behind
        })
    }

    /// The mean of the window about each point; past the rim lies what lies before it, as in a mirror.
    fn boxed(&self, points: &[f32]) -> Vec<f32> {
        let half = self.side / 2;
        let (high, wide) = (self.high, self.wide);
        let mirrored = |at: isize, size: usize| {
            let last = size as isize - 1;
            (if at < 0 {
                -at
            } else if at > last {
                2 * last - at
            } else {
                at
            }) as usize
        };
        let mut along = vec![0.0_f32; points.len()];
        for (line, out) in points.chunks_exact(wide).zip(along.chunks_exact_mut(wide)) {
            let at = |at: isize| f64::from(line[mirrored(at, wide)]);
            let mut sum: f64 = (0..self.side)
                .map(|by| at(by as isize - half as isize))
                .sum();
            for (column, out) in out.iter_mut().enumerate() {
                *out = sum as f32;
                let column = column as isize;
                sum += at(column + half as isize + 1) - at(column - half as isize);
            }
        }
        let row = |at: isize| &along[mirrored(at, high) * wide..][..wide];
        let mut sums = vec![0.0_f64; wide];
        for by in 0..self.side {
            (sums.iter_mut().zip(row(by as isize - half as isize)))
                .for_each(|(sum, at)| *sum += f64::from(*at));
        }
        let all = (self.side * self.side) as f64;
        let mut out = Vec::with_capacity(points.len());
        for at in 0..high as isize {
            out.extend(sums.iter().map(|sum| (sum / all) as f32));
            let (comes, goes) = (row(at + half as isize + 1), row(at - half as isize));
            for (sum, (comes, goes)) in sums.iter_mut().zip(comes.iter().zip(goes)) {
                *sum += f64::from(*comes) - f64::from(*goes);
            }
        }
        out
    }

    fn each_way(&self, points: &[f32], of: impl Fn(&[f32], usize) -> f32) -> Vec<f32> {
        let mut along = Vec::with_capacity(points.len());
        for line in points.chunks_exact(self.wide) {
            along.extend((0..self.wide).map(|at| of(line, at)));
        }
        let mut out = vec![0.0; points.len()];
        let mut column = vec![0.0; self.high];
        for x in 0..self.wide {
            (0..self.high).for_each(|y| column[y] = along[y * self.wide + x]);
            (0..self.high).for_each(|y| out[y * self.wide + x] = of(&column, y));
        }
        out
    }
}

impl View {
    /// The same picture once more, to hold the next one against.
    fn again(&self) -> Self {
        Self {
            at_us: self.at_us,
            grey: self.grey.clone(),
            mean: self.mean.clone(),
            spread: self.spread.clone(),
            waves: self.waves.clone(),
            spot: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HIGH: usize = 96;
    const WIDE: usize = 128;

    /// A room larger than a picture: soft shapes of every light, from numbers that are always the same.
    fn room() -> Vec<Vec<f32>> {
        let mut seed = 7_u64;
        let mut any = || {
            seed = (seed.wrapping_mul(6_364_136_223_846_793_005))
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 40) as f32 / (1 << 24) as f32
        };
        let coarse: Vec<Vec<f32>> = (0..26)
            .map(|_| (0..39).map(|_| any() * 220.0 + 15.0).collect())
            .collect();
        // From one of these to the next as softly as light falls off.
        let at = |y: usize, x: usize| {
            let (row, column) = (y as f32 / 8.0, x as f32 / 8.0);
            let (top, left) = (row as usize, column as usize);
            let (down, right) = (row.fract(), column.fract());
            let line =
                |row: usize| coarse[row][left] * (1.0 - right) + coarse[row][left + 1] * right;
            line(top) * (1.0 - down) + line(top + 1) * down
        };
        (0..200)
            .map(|y| (0..300).map(|x| at(y, x)).collect())
            .collect()
    }

    fn with_a_cup(mut room: Vec<Vec<f32>>) -> Vec<Vec<f32>> {
        for line in &mut room[95..113] {
            line[150..156].fill(20.0);
            line[156..164].fill(235.0);
        }
        room
    }

    /// What it sees of the room from there, in so much light.
    fn view(room: &[Vec<f32>], (y, x): (usize, usize), light: f32) -> Vec<u8> {
        (room[y..y + HIGH].iter())
            .flat_map(|line| line[x..x + WIDE].iter().map(move |at| (at * light) as u8))
            .collect()
    }

    const TURNS: [(usize, usize); 5] = [(50, 80), (50, 88), (56, 70), (46, 95), (50, 80)];

    /// All it says while it looks round once, two pictures a second.
    fn looks_round(lamp: &mut Room, at_us: &mut u64, room: &[Vec<f32>]) -> Vec<Spot> {
        let mut said = Vec::new();
        for turn in TURNS {
            for _ in 0..5 {
                *at_us += 500_000;
                said.extend(lamp.sees(*at_us, &view(room, turn, 1.0)));
            }
        }
        said
    }

    #[test]
    fn it_knows_its_room_and_what_comes_and_goes_in_it() {
        let (empty, cup) = (room(), with_a_cup(room()));
        let (mut lamp, mut at_us) = (Room::new(HIGH, WIDE), 0);
        let mut round = |room: &[Vec<f32>]| looks_round(&mut lamp, &mut at_us, room);
        assert!(!round(&empty).is_empty(), "all is new at first");
        assert_eq!(round(&empty), [], "its head has turned, and that is all");

        let came = round(&cup);
        assert_eq!(came.len(), 1, "one look");
        assert_eq!(came[0].kind, Kind::New);
        // Where the cup is, as it is seen from the first turn.
        let points: Vec<_> = (0..HIGH * WIDE).filter(|at| came[0].points[*at]).collect();
        let middle =
            |of: fn(usize) -> usize| points.iter().map(|at| of(*at)).sum::<usize>() / points.len();
        assert!(middle(|at| at / WIDE).abs_diff(104 - 50) <= 4);
        assert!(middle(|at| at % WIDE).abs_diff(157 - 80) <= 4);
        assert_eq!(round(&cup), [], "it is known now");

        let went: Vec<_> = round(&empty).iter().map(|spot| spot.kind).collect();
        assert!(
            went.contains(&Kind::Back) && !went.contains(&Kind::New),
            "{went:?}"
        );
        assert_eq!(round(&empty), [], "told once");
    }

    #[test]
    fn a_lamp_turned_down_is_no_news() {
        let room = room();
        let mut lamp = Room::new(HIGH, WIDE);
        for n in 0..6 {
            lamp.sees(n * 500_000, &view(&room, TURNS[0], 1.0));
        }
        for n in 6..12 {
            assert_eq!(lamp.sees(n * 500_000, &view(&room, TURNS[0], 0.6)), None);
        }
    }
}
