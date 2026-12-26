// Feed each detector look through pai-eyes and pai-world, on the recording's clock.
// Input in frame order: microseconds x0 y0 x1 y1 score ... in fractions; timestamp alone for an empty frame.
// Empty line resets a scene. A "make" argument runs the clock model from eyes/src/pace/tests.rs.
use pai_eyes::{
    away::Away,
    bus_out::{Ids, message},
    faces::Face,
    pace::FirstSight,
};
use pai_msgs::{FacesAged, WorldEventKind};
use std::{
    collections::BTreeSet,
    io::{self, BufRead},
    time::Duration,
};
fn face(b: &[f32]) -> Face {
    let x = b[0] * 640.;
    let y = b[1] * 480.;
    let width = (b[2] - b[0]) * 640.;
    let height = (b[3] - b[1]) * 480.;
    Face {
        x,
        y,
        width,
        height,
        score: b[4],
        marks: [
            (x + width * 0.3, y + height * 0.4),
            (x + width * 0.7, y + height * 0.4),
            (x + width * 0.5, y + height * 0.55),
            (x + width * 0.35, y + height * 0.7),
            (x + width * 0.65, y + height * 0.7),
        ],
    }
}
struct Trial {
    ids: Ids,
    away: Away,
    world: pai_world::World,
    tracks: BTreeSet<String>,
    through: u64,
    events: Vec<u64>,
    first: Option<u64>,
}
impl Trial {
    fn new() -> Self {
        Self {
            ids: Ids::default(),
            away: Away::default(),
            world: pai_world::World::new(),
            tracks: BTreeSet::new(),
            through: 0,
            events: Vec::new(),
            first: None,
        }
    }
    fn look(&mut self, at: u64, found: &[Face]) -> usize {
        let msg = message(found, &[], (640, 480), &mut self.ids, at);
        let n = msg.faces.len();
        if n > 0 {
            self.first.get_or_insert(at);
        }
        for f in &msg.faces {
            self.tracks.insert(f.id.clone());
        }
        self.away.looked(
            at,
            msg.faces
                .iter()
                .filter(|f| f.shows_someone())
                .map(|f| f.ymax - f.ymin)
                .max_by(f32::total_cmp),
        );
        self.world.look(
            FacesAged {
                faces: msg,
                age_ms: Some(0),
                again: Default::default(),
            },
            at,
        );
        if let Some(p) = self.away.say(at) {
            self.world.presence(&p, at);
        }
        self.tick(at);
        n
    }
    fn tick(&mut self, at: u64) {
        let hist = self.world.view(at, false).happened.unwrap();
        for e in &hist.entries {
            if e.n > self.through && e.kind == WorldEventKind::FaceCame {
                self.events.push(at);
            }
        }
        self.through = hist.n;
    }
    fn report(&self) {
        println!("{} {:?} {:?}", self.tracks.len(), self.first, self.events);
    }
}
fn made() {
    for interval in [40_000u64, 66_667] {
        for i in 0..240 {
            let arrival = 1_200_000 + i * 5_000 + 1;
            let mut t = Trial::new();
            let mut burst = FirstSight::default();
            let (mut at, mut seen, mut following) = (0, 0, false);
            let mut turn = 0;
            while at < 4_000_000 {
                let captured = at / interval * interval;
                let mut found = vec![];
                if captured >= arrival {
                    let x =
                        0.15 + (i % 12) as f32 * 0.04 + (captured - arrival) as f32 * 0.000000012;
                    found.push(face(&[x, 0.2, x + 0.21, 0.58, 0.91]));
                }
                if t.look(at + 55_000, &found) > 0 {
                    seen += 1;
                    if seen == 3 {
                        turn = (at + 55_000).div_ceil(20_000) * 20_000;
                    }
                }
                burst.looked(!found.is_empty(), following);
                following |= !found.is_empty();
                at += burst
                    .every(Duration::from_millis(if following { 250 } else { 600 }))
                    .as_micros() as u64;
            }
            println!(
                "{} {} {} {} {} {}",
                interval,
                i,
                t.first.unwrap() - arrival,
                t.events.len(),
                t.events[0] - arrival,
                turn - arrival
            );
        }
    }
}
fn main() {
    if std::env::args().nth(1).is_some() {
        made();
        return;
    }
    let mut t = Trial::new();
    for l in io::stdin().lock().lines().map(Result::unwrap) {
        if l.is_empty() {
            t.report();
            t = Trial::new();
            continue;
        }
        let mut a = l.split_whitespace();
        let at = a.next().unwrap().parse::<u64>().unwrap();
        let coords = a.map(|s| s.parse::<f32>().unwrap()).collect::<Vec<_>>();
        t.look(at, &coords.chunks(5).map(face).collect::<Vec<_>>());
    }
    t.report();
}
