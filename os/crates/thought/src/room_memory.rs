//! Whether the lamp knows what it sees, by every view of its room that it remembers and not by the last one from the same stand of the arm (the PM on #13392, 1 January: 155 places
//! "never seen" an hour in one office, and 1 to 4 by this). Grey pictures alone, on the lamp; no words, no model, and it knows no people.
//!
//! This is `os/tools/brain-counts/looks/room/room_memory.py` in the program, and is held against it picture by picture (`examples/room_memory.rs`). In five steps:
//! 1. Where the remembered views lie under this one: by the picture itself, a phase correlation against each. The [`TOP`] highest are tried, and the two newest as they lie.
//! 2. A view counts only where it lies right: more than [`TRUST`] of what both show must be alike. Near things move against far ones as the arm lifts, so each spot may lie up to
//!    [`OFF`] points aside.
//! 3. Alike is structure and contrast in windows an eighth of the picture high, never brightness: a lamp turned up is no news.
//! 4. A spot is known if any view that lies right shows it so. What none shows is new, and so is what lies past them all, once that is wider than a window.
//! 5. New counts only once it has been still for [`REST_S`]: a hand that moves isn't a thing, the cup it leaves behind is.
//!
//! What it remembers (Mirror PM's `what_it_loses.py` beside the script):
//! - A view vouches only for what was known and for the spot that was asked about, whole. A second thing put down a moment later stays new.
//! - A spot keeps its states, each by the views that show it so: as it was before anything came, with the cup, without. Whenever it is in another than last that is told, however
//!   often. Which one, the points say in which the two differ: the most of a spot is what lies around the thing.
//! - A view lies in one place, where it fits best, and shows only what it shows with all that lies around it in the window.
//!
//! With people in the picture: what lies in their boxes is watched, as things are put down before somebody, but has to be still for [`BESIDE_S`]; what lay under them is no knowledge of
//! the room once they have moved. By the side, where a wide lens is bent, and past all it remembers, a spot stays new and is asked once it is [`EDGE`] of the picture, or has stood
//! there for [`STOOD_S`] where something else was known. Where there is no contrast nothing is there to look at.
//!
//! It keeps no colours and holds outlines against each other, not light: a red cup for a blue one of the same shape in the same place it can't tell, nor a white box just where a light patch of
//! that size had been.
//!
//! Before a plain wall the picture is taken to have turned after a thing that moves, and then the thing seems to lie still: a look too many, and nothing lost. Asked to follow only what
//! most of the picture follows it found 161 of 202 things on film, for 168, with as many looks; so it stays (1 January).
use pai_msgs::head_settle::Pose;
use rustfft::{Fft, FftPlanner, num_complex::Complex};
use std::collections::BTreeMap;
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
/// The same beside somebody, or before them: they move all the time.
const BESIDE_S: f32 = 2.5;
/// How much of the picture's side is bent, and things there are cut.
const RIM: f32 = 0.15;
/// How large a spot has to be there, or past all it remembers.
const EDGE: f32 = 0.03;
/// Or how long it has stood there, in seconds, where something else was known.
const STOOD_S: f32 = 5.0;
/// The least contrast in a window in which there is anything.
const PLAIN: f32 = 40.0;
/// How much of the room it has to see to say where it looks, if no view lies right: else somebody fills the picture.
const ROOM_SEEN: f32 = 0.3;
const TOP: usize = 6;
const OFF: isize = 2;
const TRUST: f32 = 0.6;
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
    /// The spot is in a state it has been in before: told in the words of then, and no model is asked.
    Back,
    /// Something known is gone and nothing is there now, a bare table: told, and no model is asked.
    Bare,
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
    /// Which place of the room it is and in which of its states now, so that words can be kept by it. None where nothing was known, or in the first picture.
    pub place: Option<Place>,
    /// The views that show it as it was before this, the newest first. None where no view that lies under this one does.
    pub was: Vec<Was>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub spot: u32,
    pub state: u32,
}

/// A remembered view: when its picture was taken, and how far aside a spot of the newest one lies in it, to the right and down, in shares of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Was {
    pub at_us: u64,
    pub aside: [f32; 2],
}

struct View {
    at_us: u64,
    /// When it last lay under a picture.
    seen_us: u64,
    /// How the lamp stood, where the body has said so.
    pose: Option<Pose>,
    grey: Vec<f32>,
    mean: Vec<f32>,
    spread: Vec<f32>,
    waves: Vec<Complex<f32>>,
    /// Where somebody was.
    somebody: Vec<bool>,
    /// Which points it vouches for: all of them if none are named.
    shows: Option<Vec<bool>>,
    /// The spots it shows, in the order they came: which points they are here, and in which of their states.
    spots: Vec<Shown>,
}

#[derive(Clone)]
struct Shown {
    spot: u32,
    points: Vec<bool>,
    state: u32,
}

/// A part of the room in which something has come or gone.
struct Changes {
    /// The state it was in last, of how many.
    now: u32,
    many: u32,
    /// When the first change was seen.
    since_us: u64,
    /// For how long it has looked like another of them.
    other_s: f32,
}

/// A spot in the newest picture: its points, and for each state the view that shows it most like that.
struct Here {
    spot: u32,
    points: Vec<bool>,
    like: Vec<(u32, Vec<f32>)>,
}

/// A view that lies right: which, where, how much of it is alike, and how well it knows each point, below nothing where it doesn't show it.
struct Lies {
    which: usize,
    aside: Aside,
    right: f32,
    alike: Vec<f32>,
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
    /// For how long each point has been new and still, in seconds.
    new_s: Vec<f32>,
    /// By its number, the first one 1.
    spots: BTreeMap<u32, Changes>,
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
            spots: BTreeMap::new(),
        }
    }

    /// How many views it remembers.
    pub fn views(&self) -> usize {
        self.views.len()
    }

    /// Whether it still remembers the view taken then: whoever keeps the pictures themselves keeps those.
    pub fn remembers(&self, at_us: u64) -> bool {
        self.views.iter().any(|view| view.at_us == at_us)
    }

    /// The picture taken at `at_us`, a byte a point, with somebody in each of those boxes (from the left, from the top, how wide, how high, in shares of the picture), the lamp standing as
    /// `pose` says: what is in it that the room hadn't, once that has been still.
    pub fn sees(
        &mut self,
        at_us: u64,
        grey: &[u8],
        people: &[[f32; 4]],
        pose: Option<Pose>,
    ) -> Option<Spot> {
        let mut view = self.view(at_us, grey);
        view.pose = pose;
        view.somebody = self.boxes(people);
        if self.views.is_empty() {
            self.new_s.fill(0.0);
            self.before = Some(view.again());
            self.views.push(view);
            return Some(Spot {
                kind: Kind::New,
                share: 1.0,
                past: 1.0,
                points: vec![true; self.high * self.wide],
                place: None,
                was: Vec::new(),
            });
        }
        let lies = self.holds_against_all(&view);
        for one in &lies {
            self.views[one.which].seen_us = at_us;
        }
        let room = view.somebody.iter().filter(|is| !**is).count();
        if lies.is_empty() && (room as f32) < ROOM_SEEN * view.somebody.len() as f32 {
            self.before = Some(view.again());
            self.new_s.fill(0.0);
            return None;
        }
        let mut known = vec![-1.0_f32; self.high * self.wide];
        for one in &lies {
            (known.iter_mut().zip(&one.alike)).for_each(|(known, like)| *known = known.max(*like));
        }
        let unlike: Vec<bool> = known.iter().map(|known| *known < LIKE).collect();
        let (still, since_s) = self.counts_what_is_still(&view, &unlike);
        self.before = Some(view.again());
        let mut here = self.spots_in(&lies);
        // Not one that somebody is before.
        here.retain(|one| share_of(&one.points, |point| !view.somebody[point]) > 0.6);
        if let Some((points, share, past)) = self.ripe(&known, &view.somebody) {
            let piece = self.in_one_piece(&unlike, &still, &points);
            view.shows = Some(self.vouches(&self.beside(&unlike, &piece, &points)));
            // All of the thing, also what has been still for a moment less, or the look goes to its edge; and no further than a window, or it is half the table.
            let near = self.grown(&points, self.side);
            let points: Vec<bool> = (0..points.len())
                .map(|at| points[at] || piece[at] && near[at])
                .collect();
            let shows = (0..points.len()).filter(|at| points[*at] && view.spread[*at] > PLAIN);
            let is_bare = (shows.count() as f32) < AREA * points.len() as f32;
            let states: BTreeMap<u32, u32> = (self
                .spots
                .iter()
                .map(|(spot, changes)| (*spot, changes.now)))
            .collect();
            let spot = (past < 0.5 * share).then(|| self.changed(&mut here, &lies, &points, at_us));
            let was = spot.map_or_else(Vec::new, |spot| {
                let before = states.get(&spot).map(|state| Place {
                    spot,
                    state: *state,
                });
                self.was(&lies, &points, before)
            });
            let place = spot.map(|spot| self.place(spot));
            self.remember(view, &here, spot);
            self.new_s.fill(0.0);
            // Where nothing was known a bare spot is no news.
            let kind = match is_bare {
                true => spot.map(|_| Kind::Bare)?,
                false => Kind::New,
            };
            return Some(Spot {
                kind,
                share,
                past,
                points,
                place,
                was,
            });
        }
        let (back, before) = self.in_another_state(&here, &still, since_s)?;
        let was = self.was(&lies, &here[back].points, Some(before));
        let place = Some(self.place(before.spot));
        view.shows = Some(self.vouches(&unlike));
        self.remember(view, &here, Some(here[back].spot));
        let points = here.swap_remove(back).points;
        Some(Spot {
            kind: Kind::Back,
            share: points.iter().filter(|is| **is).count() as f32 / points.len() as f32,
            past: 0.0,
            points,
            place,
            was,
        })
    }

    /// That spot as it is now.
    fn place(&self, spot: u32) -> Place {
        let state = self.spots[&spot].now;
        Place { spot, state }
    }

    /// The views under this one that show all of those points, the newest first, as they were `before` where they are a spot already. One that didn't vouch for them, or had somebody there, shows nothing of them.
    fn was(&self, lies: &[Lies], points: &[bool], before: Option<Place>) -> Vec<Was> {
        let shows = |one: &&Lies| {
            let mut spots = self.views[one.which].spots.iter();
            let is_so = before.is_none_or(|place| {
                spots.any(|shown| (shown.spot, shown.state) == (place.spot, place.state))
            });
            is_so && share_of(points, |point| one.alike[point] >= 0.0) > 0.9
        };
        let was = |one: &Lies| Was {
            at_us: self.views[one.which].at_us,
            aside: [
                one.aside.1 as f32 / self.wide as f32,
                one.aside.0 as f32 / self.high as f32,
            ],
        };
        let mut all: Vec<_> = lies.iter().filter(shows).map(was).collect();
        all.sort_by_key(|was| std::cmp::Reverse(was.at_us));
        all
    }

    /// Something new lies at `points`: the spot that is there already is in a state it hasn't been in, or it is a spot from now on, and the views that lie here show it as it was before.
    fn changed(&mut self, here: &mut Vec<Here>, lies: &[Lies], points: &[bool], at_us: u64) -> u32 {
        let points = self.grown(points, 2);
        let count = |points: &[bool]| points.iter().filter(|is| **is).count();
        let known = here.iter().find(|one| {
            let both = (one.points.iter().zip(&points)).filter(|(one, other)| **one && **other);
            both.count() as f32 > 0.3 * count(&one.points).min(count(&points)) as f32
        });
        let spot = match known {
            Some(one) => one.spot,
            None => {
                let spot = self.spots.keys().next_back().map_or(1, |last| last + 1);
                let changes = Changes {
                    now: 0,
                    many: 1,
                    since_us: at_us,
                    other_s: 0.0,
                };
                self.spots.insert(spot, changes);
                for one in lies {
                    self.belongs(one, spot, &points);
                }
                spot
            }
        };
        if let Some(changes) = self.spots.get_mut(&spot) {
            (changes.now, changes.many, changes.other_s) = (changes.many, changes.many + 1, 0.0);
        }
        let now = Here {
            spot,
            points,
            like: Vec::new(),
        };
        match here.iter_mut().find(|one| one.spot == spot) {
            Some(one) => *one = now,
            None => here.push(now),
        }
        spot
    }

    /// Which of the spots `here` has been in another of its states for long enough, and how it was before. It is in that one now.
    fn in_another_state(
        &mut self,
        here: &[Here],
        still: &[bool],
        since_s: f32,
    ) -> Option<(usize, Place)> {
        for (at, one) in here.iter().enumerate() {
            let now = self.spots[&one.spot].now;
            let rests = share_of(&one.points, |point| still[point]) > 0.6;
            let other = rests.then(|| other(one, now)).flatten();
            let changes = self.spots.get_mut(&one.spot)?;
            changes.other_s = other.map_or(0.0, |_| changes.other_s + since_s);
            if let Some(other) = other.filter(|_| changes.other_s >= REST_S) {
                (changes.now, changes.other_s) = (other, 0.0);
                let before = Place {
                    spot: one.spot,
                    state: now,
                };
                return Some((at, before));
            }
        }
        None
    }

    /// Remembers it, with the spots it shows as they are now. All but the one that is `told` may be about to be told: the picture shows how it is, and not how it was told last.
    fn remember(&mut self, mut view: View, here: &[Here], told: Option<u32>) {
        for one in here {
            let now = self.spots[&one.spot].now;
            let state = match (told == Some(one.spot), other(one, now)) {
                (true, _) => Some(now),
                (false, Some(other)) => Some(other),
                (false, None) => (one.like.iter().find(|(state, _)| *state == now))
                    .filter(|(_, like)| share_of(&one.points, |point| like[point] >= LIKE) >= 0.9)
                    .map(|_| now),
            };
            if let Some(state) = state {
                view.spots.push(Shown {
                    spot: one.spot,
                    points: one.points.clone(),
                    state,
                });
            }
        }
        self.views.push(view);
        // The one that hasn't lain under a picture for longest goes, and not the oldest: that may be the usual one.
        if self.views.len() > KEEP
            && let Some(least) =
                (0..self.views.len()).min_by_key(|which| self.views[*which].seen_us)
        {
            self.views.remove(least);
        }
    }

    /// `points` of the newest picture are the `spot` in that view too, as it was before anything came there.
    fn belongs(&mut self, one: &Lies, spot: u32, points: &[bool]) {
        let (down, right) = one.aside;
        let there = self.moved(points, (-down, -right));
        let count = |points: &[bool]| points.iter().filter(|is| **is).count() as f32;
        if count(&there) <= 0.6 * count(points) {
            return;
        }
        let shown = Shown {
            spot,
            points: there,
            state: 0,
        };
        let spots = &mut self.views[one.which].spots;
        match spots.iter_mut().find(|one| one.spot == spot) {
            Some(one) => *one = shown,
            None => spots.push(shown),
        }
    }

    /// The spots that can be seen whole in the newest picture.
    fn spots_in(&mut self, lies: &[Lies]) -> Vec<Here> {
        let mut here: Vec<Here> = Vec::new();
        // The newest view has the last word on where it is.
        let mut by_age: Vec<_> = lies.iter().collect();
        by_age.sort_by_key(|one| one.which);
        for one in by_age {
            for shown in &self.views[one.which].spots {
                let points = self.moved(&shown.points, one.aside);
                let count = |points: &[bool]| points.iter().filter(|is| **is).count() as f32;
                if count(&points) <= 0.6 * count(&shown.points) {
                    continue;
                }
                match here.iter_mut().find(|one| one.spot == shown.spot) {
                    Some(one) => one.points = points,
                    None => here.push(Here {
                        spot: shown.spot,
                        points,
                        like: Vec::new(),
                    }),
                }
            }
        }
        for spot in &mut here {
            for one in lies {
                let view = &self.views[one.which];
                let is_there = |view: &View| view.spots.iter().any(|shown| shown.spot == spot.spot);
                if !is_there(view) && view.at_us < self.spots[&spot.spot].since_us {
                    self.belongs(one, spot.spot, &spot.points);
                }
                let shown = self.views[one.which].spots.iter();
                let Some(shown) = shown.into_iter().find(|shown| shown.spot == spot.spot) else {
                    continue;
                };
                if share_of(&spot.points, |point| one.alike[point] >= 0.0) <= 0.6 {
                    continue;
                }
                // One view by itself: of several each point finds one that it is like.
                let whole = |alike: &[f32]| share_of(&spot.points, |point| alike[point] >= LIKE);
                match spot
                    .like
                    .iter_mut()
                    .find(|(state, _)| *state == shown.state)
                {
                    Some((_, like)) => {
                        if whole(&one.alike) > whole(like) {
                            like.clone_from(&one.alike);
                        }
                    }
                    None => spot.like.push((shown.state, one.alike.clone())),
                }
            }
        }
        here
    }

    /// Where somebody is: half a window more on each side, as what is compared there has some of them in it.
    fn boxes(&self, people: &[[f32; 4]]) -> Vec<bool> {
        let more = (self.side / 2 + 1) as isize;
        let mut there = vec![false; self.high * self.wide];
        for [left, top, wide, high] in people {
            let from = |at: f32, size: usize| ((at * size as f32) as isize - more).max(0) as usize;
            let until = |at: f32, size: usize| {
                (((at * size as f32) as isize + more + 1).max(0) as usize).min(size)
            };
            for row in from(*top, self.high)..until(top + high, self.high) {
                for column in from(*left, self.wide)..until(left + wide, self.wide) {
                    there[row * self.wide + column] = true;
                }
            }
        }
        there
    }

    /// All that is unlike and still in one piece with those points.
    fn in_one_piece(&self, unlike: &[bool], still: &[bool], points: &[bool]) -> Vec<bool> {
        let mut piece = vec![false; unlike.len()];
        let mut next: Vec<usize> = (0..unlike.len())
            .filter(|at| points[*at] && unlike[*at] && still[*at])
            .collect();
        next.iter().for_each(|at| piece[*at] = true);
        while let Some(at) = next.pop() {
            for near in self.around(at, 1) {
                if unlike[near] && still[near] && !piece[near] {
                    piece[near] = true;
                    next.push(near);
                }
            }
        }
        piece
    }

    /// What is unlike and wasn't asked about: neither in that piece nor right around the points.
    fn beside(&self, unlike: &[bool], piece: &[bool], points: &[bool]) -> Vec<bool> {
        let near = self.grown(points, self.side / 2);
        let open = |at: usize| unlike[at] && !piece[at] && !near[at];
        (0..unlike.len()).map(open).collect()
    }

    /// All but those, where they are as large as a thing: a rim a few points wide lies along one and is none.
    fn vouches(&self, open: &[bool]) -> Vec<bool> {
        let things = self.opened(open, ((self.side / 2) | 1) / 2, 0);
        self.grown(&things, 1).iter().map(|thing| !thing).collect()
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
            seen_us: at_us,
            pose: None,
            grey,
            mean,
            spread,
            waves,
            somebody: vec![false; self.high * self.wide],
            shows: None,
            spots: Vec::new(),
        }
    }

    /// The views that lie right.
    fn holds_against_all(&self, view: &View) -> Vec<Lies> {
        let many = self.views.len();
        let newest = (many.saturating_sub(2)..many).map(|which| (which, (0, 0)));
        let tries: Vec<_> = self.lies(view).into_iter().chain(newest).collect();
        let mut lies: Vec<Lies> = Vec::new();
        for (which, aside) in tries {
            let far = |by: isize, size: usize| by.unsigned_abs() as f32 > size as f32 * ASIDE;
            if far(aside.0, self.high) || far(aside.1, self.wide) {
                continue;
            }
            let other = &self.views[which];
            let mut alike = self.best(view, other, aside);
            let reached = alike.iter().filter(|like| **like >= 0.0).count();
            let same = alike.iter().filter(|like| **like > LIKE).count();
            let right = same as f32 / reached.max(1) as f32;
            if (reached as f32) < REACHES * alike.len() as f32 || right < TRUST {
                continue;
            }
            for (at, like) in alike.iter_mut().enumerate() {
                // What lay under somebody is no knowledge of the room; under them again it is.
                if !view.somebody[at] && self.there(&other.somebody, aside, at) {
                    *like = -1.0;
                }
            }
            if let Some(shows) = &other.shows {
                for (at, like) in alike.iter_mut().enumerate() {
                    if !self.there(shows, aside, at) {
                        *like = -1.0;
                    }
                }
            }
            let one = Lies {
                which,
                aside,
                right,
                alike,
            };
            // It lies in one place only.
            match lies.iter_mut().find(|one| one.which == which) {
                Some(was) if right > was.right => *was = one,
                Some(_) => {}
                None => lies.push(one),
            }
        }
        lies
    }

    /// Counts on for how long each point has been unlike all it knows, while it stays as it was in the picture before. Which points are still, and how long that was ago.
    fn counts_what_is_still(&mut self, view: &View, unlike: &[bool]) -> (Vec<bool>, f32) {
        let Some(before) = &self.before else {
            return (vec![false; unlike.len()], 0.0);
        };
        let (_, aside) = self.lies_on(view, before);
        let follows = aside.0.abs() < self.most.0 - 3 && aside.1.abs() < self.most.1 - 3;
        let mut same = self.alike(view, before, (0, 0));
        if follows && aside != (0, 0) {
            let moved = self.alike(view, before, aside);
            (same.iter_mut().zip(&moved)).for_each(|(same, moved)| *same = same.max(*moved));
        }
        let still: Vec<bool> = same.iter().map(|same| *same > STILL).collect();
        let since_s = view.at_us.saturating_sub(before.at_us) as f32 / 1e6;
        let older = |at| match follows {
            true => self.from(at, aside).map_or(0.0, |from| self.new_s[from]),
            false => 0.0,
        };
        self.new_s = (0..unlike.len())
            .map(|at| match unlike[at] && still[at] {
                true => older(at) + since_s,
                false => 0.0,
            })
            .collect();
        (still, since_s)
    }

    /// Which points have been new for long enough, how much of the picture that is, and how much of it no view shows. What is a point or two wide is none, nor a strip past all it
    /// remembers that is narrower than a window. The rim isn't asked.
    fn ripe(&self, known: &[f32], somebody: &[bool]) -> Option<(Vec<bool>, f32, f32)> {
        let rim = self.side / 2;
        let old: Vec<bool> = (self.new_s.iter().zip(somebody))
            .map(|(age, somebody)| *age >= if *somebody { BESIDE_S } else { REST_S })
            .collect();
        let mut points = self.opened(&old, 1, rim);
        let strip: Vec<bool> = (points.iter().zip(known))
            .map(|(is, known)| *is && *known < 0.0)
            .collect();
        let wide = self.opened(&strip, rim, 0);
        for at in 0..points.len() {
            points[at] &= !strip[at] || wide[at];
        }
        let inner = ((self.high - 2 * rim) * (self.wide - 2 * rim)) as f32;
        let share = points.iter().filter(|is| **is).count() as f32 / inner;
        let past = (points.iter().zip(known)).filter(|(is, known)| **is && **known < 0.0);
        let past = past.count() as f32 / inner;
        let side = |size: usize| (size as f32 * RIM) as usize;
        let (above, beside) = (side(self.high), side(self.wide));
        let middle = |at: usize| {
            (above..self.high - above).contains(&(at / self.wide))
                && (beside..self.wide - beside).contains(&(at % self.wide))
        };
        let of_the_known = |is_so: &dyn Fn(usize) -> bool| {
            let all = (0..points.len()).filter(|at| points[*at] && known[*at] >= 0.0 && is_so(*at));
            all.count() as f32 / inner
        };
        let seen = of_the_known(&middle);
        let stood = of_the_known(&|at| self.new_s[at] >= STOOD_S);
        (seen.max(stood) >= AREA || share - seen >= EDGE).then_some((points, share, past))
    }

    /// `points` without what is thinner than `by` points to each side, within so much of the picture's rim; past that they are as if they were.
    fn opened(&self, points: &[bool], by: usize, rim: usize) -> Vec<bool> {
        let is_inner = |at: usize| {
            (rim..self.high - rim).contains(&(at / self.wide))
                && (rim..self.wide - rim).contains(&(at % self.wide))
        };
        let holds =
            |at: usize| is_inner(at) && self.around(at, by).all(|at| !is_inner(at) || points[at]);
        let left: Vec<bool> = (0..points.len()).map(holds).collect();
        let near = |at: usize| is_inner(at) && self.around(at, by).any(|at| left[at]);
        (0..points.len()).map(near).collect()
    }

    /// The points up to `by` from that one, itself among them.
    fn around(&self, at: usize, by: usize) -> impl Iterator<Item = usize> + use<> {
        let (row, column, wide) = (at / self.wide, at % self.wide, self.wide);
        let columns = column.saturating_sub(by)..(column + by + 1).min(self.wide);
        let rows = row.saturating_sub(by)..(row + by + 1).min(self.high);
        rows.flat_map(move |row| columns.clone().map(move |column| row * wide + column))
    }

    /// Where the views lie that this picture may be of, by their waves: the likeliest first.
    fn lies(&self, view: &View) -> Vec<(usize, Aside)> {
        let mut all: Vec<_> = (self.views.iter().enumerate())
            .filter(|(_, other)| may_reach(view, other))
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

    /// Those points as they lie here, of a view so far aside.
    fn moved(&self, points: &[bool], aside: Aside) -> Vec<bool> {
        (0..points.len())
            .map(|at| self.there(points, aside, at))
            .collect()
    }

    /// For each point how much of `other`, so far aside, is in `view`: 1 the same, 0 nothing, below nothing where it doesn't reach.
    fn alike(&self, view: &View, other: &View, aside: Aside) -> Vec<f32> {
        let size = self.high * self.wide;
        let from: Vec<Option<usize>> = (0..size).map(|at| self.from(at, aside)).collect();
        let both: Vec<f32> = (from.iter().zip(&view.grey))
            .map(|(from, grey)| from.map_or(0.0, |from| other.grey[from] * grey))
            .collect();
        // Only what it shows with all that lies around it in the window: past its own edge there is nothing.
        let half = self.side / 2;
        let whole = |at: usize, by: isize, size: usize| {
            let shown = 0.max(-by)..(size as isize).min(size as isize - by);
            let at = at as isize;
            (shown.start == 0 || at - half as isize >= shown.start)
                && (shown.end == size as isize || at + (half as isize) < shown.end)
        };
        let is_whole = |at: usize| {
            whole(at / self.wide, aside.0, self.high) && whole(at % self.wide, aside.1, self.wide)
        };
        (self.boxed(&both).iter().enumerate())
            .map(|(at, both)| match from[at].filter(|_| is_whole(at)) {
                None => -1.0,
                Some(from) => {
                    let together = both - view.mean[at] * other.mean[from];
                    let alike =
                        (2.0 * together + FLAT) / (view.spread[at] + other.spread[from] + FLAT);
                    // The opposite of it is nothing like it; below 0 is what the view doesn't reach (the PM on #13392, 1 January).
                    alike.max(0.0)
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
        let near = |at: usize| self.around(at, by).any(|at| points[at]);
        (0..points.len()).map(near).collect()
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

/// How far a radian of each joint moves the picture, in shares of its width and of its height: fitted on 3,051 pairs of the lamp's own pictures, with 0.002 and 0.005 left over (the PM, 1 January).
const TURNS: [f64; 2] = [0.46, 0.46];
const TILTS: [f64; 3] = [-0.52, 0.58, -0.57];

/// Whether that view may show any of this picture that counts, by how the lamp stood at both. Where the body didn't say it is tried.
fn may_reach(view: &View, other: &View) -> bool {
    let (Some(now), Some(was)) = (view.pose, other.pose) else {
        return true;
    };
    let turned = [now.base_yaw - was.base_yaw, now.head_roll - was.head_roll];
    let tilted = [
        now.shoulder - was.shoulder,
        now.elbow - was.elbow,
        now.head_pitch - was.head_pitch,
    ];
    let moved = |by: &[f64], shares: &[f64]| {
        let all = by.iter().zip(shares).map(|(by, share)| by * share);
        all.sum::<f64>().abs() as f32
    };
    // A tenth of the picture more than it is tried at: the joints say it well, and not to the point.
    let most = ASIDE + 0.1;
    moved(&turned, &TURNS) < most && moved(&tilted, &TILTS) < most
}

/// How much of `points` is so.
fn share_of(points: &[bool], is_so: impl Fn(usize) -> bool) -> f32 {
    let all = (0..points.len()).filter(|at| points[*at]);
    let (so, many) = all.fold((0, 0_usize), |(so, many), at| {
        (so + usize::from(is_so(at)), many + 1)
    });
    so as f32 / many.max(1) as f32
}

/// In which other state than `now` a spot is, if in one: by the points where the two differ.
fn other(here: &Here, now: u32) -> Option<u32> {
    let shows = |like: &[f32], point: usize| like[point] >= LIKE;
    let share = |like: &[f32]| share_of(&here.points, |point| shows(like, point));
    let mut best: Option<(&(u32, Vec<f32>), f32)> = None;
    for one in &here.like {
        let share = share(&one.1);
        if best.is_none_or(|(_, most)| share > most) {
            best = Some((one, share));
        }
    }
    let ((state, best), share) = best.filter(|((state, _), _)| *state != now)?;
    let is_other = match here.like.iter().find(|(state, _)| *state == now) {
        None => share >= 0.9,
        Some((_, was)) => {
            let only = |one: &[f32], other: &[f32]| {
                share_of(&here.points, |point| {
                    shows(one, point) && !shows(other, point)
                })
            };
            only(best, was) >= 0.25 && only(was, best) <= 0.05
        }
    };
    is_other.then_some(*state)
}

impl View {
    /// The same picture once more, to hold the next one against.
    fn again(&self) -> Self {
        Self {
            at_us: self.at_us,
            seen_us: self.seen_us,
            pose: self.pose,
            grey: self.grey.clone(),
            mean: self.mean.clone(),
            spread: self.spread.clone(),
            waves: self.waves.clone(),
            somebody: self.somebody.clone(),
            shows: None,
            spots: Vec::new(),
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
                said.extend(lamp.sees(*at_us, &view(room, turn, 1.0), &[], None));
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

        // It goes and comes and goes, and each time that is told, in a state the room has been in before.
        for room in [&empty, &cup, &empty] {
            let told: Vec<_> = round(room).iter().map(|spot| spot.kind).collect();
            assert!(
                told.contains(&Kind::Back) && !told.contains(&Kind::New),
                "{told:?}"
            );
        }
        assert_eq!(round(&empty), [], "told once");
    }

    /// A cup comes while it looks elsewhere, and goes: each time it says which picture showed the place as it was, where in that one, and that it's the same place.
    #[test]
    fn it_says_how_the_spot_was_before() {
        let (empty, cup) = (room(), with_a_cup(room()));
        let (mut lamp, mut at_us) = (Room::new(HIGH, WIDE), 0);
        // By the time of each picture, whether the cup was there and from where it was seen.
        let mut taken = BTreeMap::new();
        let mut told = Vec::new();
        for has_cup in [false, false, true, true, false, true] {
            let now = if has_cup { &cup } else { &empty };
            for turn in [TURNS[0], TURNS[2], TURNS[1]] {
                for _ in 0..5 {
                    at_us += 500_000;
                    taken.insert(at_us, (has_cup, turn));
                    let spot = lamp.sees(at_us, &view(now, turn, 1.0), &[], None);
                    told.extend(
                        spot.filter(|_| at_us > 15_000_000)
                            .map(|spot| (at_us, spot)),
                    );
                }
            }
        }
        assert_eq!(told.len(), 3, "it comes, goes and comes");
        for (at_us, spot) in &told {
            let was = spot.was[0];
            assert!(
                spot.was
                    .is_sorted_by_key(|was| std::cmp::Reverse(was.at_us))
            );
            let ((is_there, now), (was_there, then)) = (taken[at_us], taken[&was.at_us]);
            assert_ne!(is_there, was_there, "as it was before this");
            assert!(lamp.remembers(was.at_us));
            // What stands so far down here stands further down there by what the head has turned up since.
            let right = (now.1 as f32 - then.1 as f32) / WIDE as f32;
            let down = (now.0 as f32 - then.0 as f32) / HIGH as f32;
            let [by_right, by_down] = was.aside;
            assert!(
                (by_right - right).abs() < 0.03 && (by_down - down).abs() < 0.03,
                "{was:?} {right} {down}"
            );
        }
        let places: Vec<_> = told.iter().map(|(_, spot)| spot.place.unwrap()).collect();
        let place = |state| Place { spot: 1, state };
        assert_eq!(
            places,
            [place(1), place(0), place(1)],
            "one place, and two ways it is"
        );
    }

    /// Dark where it was light and light where it was dark is as unlike as can be, and no place it has never seen.
    #[test]
    fn the_opposite_is_unlike_and_not_out_of_reach() {
        let lamp = Room::new(HIGH, WIDE);
        let seen = view(&room(), TURNS[0], 1.0);
        let opposite: Vec<u8> = seen.iter().map(|point| 255 - point).collect();
        let (one, other) = (lamp.view(1, &seen), lamp.view(2, &opposite));
        let alike = lamp.alike(&one, &other, (0, 0));
        assert!(alike.iter().all(|like| *like >= 0.0));
        assert!(alike.iter().filter(|like| **like < LIKE).count() > alike.len() * 9 / 10);
    }

    /// By the joints a view from quite another stand isn't even tried, and one from beside is.
    #[test]
    fn only_what_may_reach_is_tried() {
        let lamp = Room::new(HIGH, WIDE);
        let at = |base_yaw: f64| Pose {
            base_yaw,
            shoulder: 0.2,
            elbow: 0.4,
            head_roll: 0.0,
            head_pitch: 0.1,
        };
        let view = |yaw: f64| {
            let mut view = lamp.view(1, &[7; HIGH * WIDE]);
            view.pose = Some(at(yaw));
            view
        };
        let (here, beside, elsewhere) = (view(0.0), view(1.0), view(1.6));
        assert!(may_reach(&here, &beside) && !may_reach(&here, &elsewhere));
        let unknown = View {
            pose: None,
            ..view(1.6)
        };
        assert!(may_reach(&here, &unknown));
    }

    /// Phone and keys: the second is put down as the first is about to be asked of, and is asked of by itself.
    #[test]
    fn a_second_thing_a_moment_later_is_told_as_well() {
        let empty = room();
        let first = with_a_cup(room());
        let mut both = first.clone();
        for line in &mut both[70..88] {
            line[176..182].fill(20.0);
            line[182..190].fill(235.0);
        }
        let mut lamp = Room::new(HIGH, WIDE);
        let mut at_us = 0;
        let mut sees = |room: &[Vec<f32>], times: usize| -> Vec<usize> {
            let mut said = Vec::new();
            for _ in 0..times {
                at_us += 500_000;
                let spot = lamp.sees(at_us, &view(room, TURNS[0], 1.0), &[], None);
                said.extend(spot.map(|spot| {
                    let columns = (0..HIGH * WIDE)
                        .filter(|at| spot.points[*at])
                        .map(|at| at % WIDE);
                    let many = columns.clone().count();
                    TURNS[0].1 + columns.sum::<usize>() / many
                }));
            }
            said
        };
        sees(&empty, 6);
        assert!(sees(&first, 1).is_empty());
        let said = sees(&both, 10);
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(
            said[0].abs_diff(157) <= 4 && said[1].abs_diff(183) <= 4,
            "{said:?}"
        );
    }

    #[test]
    fn a_lamp_turned_down_is_no_news() {
        let room = room();
        let mut lamp = Room::new(HIGH, WIDE);
        for n in 0..6 {
            lamp.sees(n * 500_000, &view(&room, TURNS[0], 1.0), &[], None);
        }
        for n in 6..12 {
            assert_eq!(
                lamp.sees(n * 500_000, &view(&room, TURNS[0], 0.6), &[], None),
                None
            );
        }
    }
}
