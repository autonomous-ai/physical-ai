//! Deterministic handoff check. Synthetic boxes with invented or clip-derived readings.
mod comparison;
mod pairs;
mod rollover;
#[cfg(feature = "visitor")]
mod visit;
use pai_eyes::{
    bus_out::{self, Ids},
    faces::Face,
};
use pai_msgs::{ClockStamp, Doing, DoingSeen, ExpressionState, GateSenses};
use pai_msgs::{FacesAged, RoomPresence};
use pai_seen::{
    gate,
    keep::{Begin, Now, Seat},
    watch::Readings,
};
use pai_world::World;

const STEP: u64 = 250_000;
struct Desk {
    eyes: Ids,
    world: World,
    seat: Seat,
    readings: Readings,
    delivery: Option<u64>,
    at: u64,
}
#[derive(Debug)]
struct Read {
    camera: String,
    old_drink: bool,
    open: bool,
    follows: bool,
    again: bool,
    unlike: bool,
    track: String,
    visit: String,
    face: u64,
}
impl Desk {
    fn new() -> Self {
        let mut eyes = Ids::default();
        eyes.follows = true;
        Self {
            eyes,
            world: World::new(),
            seat: Seat::default(),
            readings: Readings::default(),
            delivery: None,
            at: 100_000_000,
        }
    }
    fn look(&mut self, x: Option<f32>, print: Option<usize>) -> Option<Read> {
        let value = print.map(|n| {
            let mut synthetic = [0.; pai_eyes::who::PRINT];
            synthetic[n] = 1.;
            synthetic
        });
        self.sample(x, value.as_ref().map(|v| v.as_slice()))
    }

    fn sample(&mut self, x: Option<f32>, print: Option<&[f32]>) -> Option<Read> {
        let boxes: Vec<_> = x
            .into_iter()
            .map(|x| Face {
                score: 0.99,
                x,
                y: 90.,
                width: 100.,
                height: 120.,
                marks: [(0., 0.); 5],
            })
            .collect();
        self.observe(&boxes, print)
    }

    fn observe(&mut self, boxes: &[Face], print: Option<&[f32]>) -> Option<Read> {
        self.at += STEP;
        // Keep the same order as main.rs. saw publishes before printed.
        let faces = bus_out::message(boxes, &[], (640, 480), &mut self.eyes, self.at);
        let mut seen = FacesAged {
            faces,
            age_ms: Some(0),
            again: Default::default(),
            unlike: Default::default(),
        };
        for face in &seen.faces.faces {
            let id = face.id.strip_prefix('f').unwrap().parse().unwrap();
            if let Some(was) = self.eyes.was(id) {
                seen.again.insert(face.id.clone(), format!("f{was}"));
            }
            let others: Vec<_> = self
                .eyes
                .unlike(id)
                .iter()
                .map(|n| format!("f{n}"))
                .collect();
            if !others.is_empty() {
                seen.unlike.insert(face.id.clone(), others);
            }
        }
        let link = seen.faces.faces.first().map(|f| {
            (
                f.id.clone(),
                f.follows.is_some(),
                seen.again.contains_key(&f.id),
                seen.unlike.contains_key(&f.id),
            )
        });
        self.readings.tracked(&seen, self.at);
        self.world.look(seen, self.at);
        let presence = RoomPresence {
            someone: true,
            someone_now: Some(true),
            nobody_s: 0,
            seen_empty: false,
            by: None,
        };
        self.world.presence(&presence, self.at);
        self.readings.presence(&presence, self.at, self.at);
        if let Some(value) = print {
            self.eyes.printed_at(0, value);
        }
        let snapshot = self.world.view(self.at, false);
        let at = self.at;
        let r = &mut self.readings;
        if self.delivery.is_none_or(|offset| (at / STEP) % 4 == offset) {
            r.numbers(
                serde_json::from_value(serde_json::to_value(&snapshot).unwrap()).unwrap(),
                at,
            );
        }
        r.sitting_of(self.seat.whose(), self.seat.face());
        r.privacy(
            &GateSenses {
                open: true,
                why: None,
                name: false,
            },
            at,
        );
        r.expression(
            &ExpressionState {
                stamp: ClockStamp {
                    clock_id: "test".into(),
                    at_us: at,
                    sequence: 1,
                },
                enabled: true,
                turn: None,
                request: None,
                behaviours: vec!["breath".into()],
                missing: vec![],
                warnings: vec![],
                body: false,
                light: false,
                asleep: Some(false),
                mood: None,
            },
            at,
        );
        let inputs = r.inputs(true, true, at);
        let desk = gate::may_request(&inputs);
        let plan = self.seat.step(
            &Now {
                now_us: at,
                inputs: &inputs,
                seen: &r.on_track(at),
                stood_up: false,
                forgot: false,
                posture_gate: desk,
                desk,
                watching: false,
            },
            &[],
            &Begin {
                arrived_us: 100_000_000,
                more: false,
                break_is_standing: false,
                stood_up_us: None,
            },
        );
        let (camera, follows, again, unlike) = link?;
        let p = snapshot
            .people
            .iter()
            .find(|p| p.ids.contains(&camera))
            .expect("matched face in world");
        Some(Read {
            old_drink: self
                .seat
                .sitting()
                .is_some_and(|s| s.doing(at).seen.is_some_and(|d| d.drank)),
            open: !plan.sitting.holds() && self.seat.sitting().is_some(),
            camera,
            follows,
            again,
            unlike,
            track: p.track.clone(),
            visit: p.visit.as_ref().expect("visit").id.clone(),
            face: p.face.as_ref().expect("world face").n,
        })
    }
}

fn run(offset: u64, gap: u64, label: &str, phase: u64, every: u64) {
    let mut desk = Desk::new();
    let mut tick = 0;
    let mut print = |n: usize| {
        let due = (tick % every == phase).then_some(n);
        tick += 1;
        due
    };
    let mut start = None;
    for _ in 0..(4 * every) {
        let sample = print(0);
        start = desk.look(Some(150.), sample.filter(|_| label != "none"));
    }
    let a = start.unwrap();
    assert!(a.open);
    desk.seat.sitting_mut().unwrap().saw(
        &[DoingSeen {
            what: Doing::Drinking,
            confidence: 1.,
        }],
        desk.at,
    );
    assert!(
        desk.seat
            .sitting()
            .unwrap()
            .doing(desk.at)
            .seen
            .unwrap()
            .drank
    );
    let mut old_visible = 0;
    let mut old_after_split = 0;
    let mut missing = 0;
    for _ in 0..gap {
        print(0);
        desk.look(None, None);
    }
    let mut first = None;
    let mut last = None;
    let mut separated = None;
    let mut samples = 0;
    for i in 0..(4 * every) {
        let n = usize::from(label == "different" || (label == "one_bad" && samples == 0));
        let sample = print(n).filter(|_| label != "none");
        samples += usize::from(sample.is_some());
        if let Some(view) = desk.look(Some(150. + offset as f32), sample) {
            old_visible += u32::from(view.open && view.old_drink);
            old_after_split += u32::from(view.open && view.old_drink && a.track != view.track);
            missing += u32::from(!view.old_drink);
            if a.visit != view.visit {
                separated.get_or_insert(i * STEP / 1000);
            }
            first.get_or_insert(a.visit == view.visit);
            last = Some(view);
        }
    }
    let b = last.unwrap();
    println!(
        "{offset},{gap},{label},{phase},{old_visible},{old_after_split},{missing},{},{},{},{},{},{},{},{},{},{},{}",
        b.open as u8,
        b.old_drink as u8,
        (a.camera != b.camera) as u8,
        b.follows as u8,
        b.again as u8,
        b.unlike as u8,
        (a.track == b.track) as u8,
        (a.visit == b.visit) as u8,
        (a.face == b.face) as u8,
        first.unwrap() as u8,
        separated.map(|v| v.to_string()).unwrap_or_default()
    );
}
fn main() {
    match std::env::args().nth(1).as_deref() {
        #[cfg(feature = "visitor")]
        Some("--visitor") => return visit::run(),
        Some("--seats") => return rollover::run(),
        Some("--recover") => return rollover::recover(),
        Some("--pairs") => return pairs::run(false),
        Some("--stay") => return pairs::run(true),
        None => (),
        _ => panic!("unknown mode"),
    }
    let every = pai_eyes::who::RECOGNISE_EVERY.as_micros() as u64 / STEP;
    println!(
        "dx,gap,label,phase,old_visible,old_after_split,missing,open,old,new_id,follows,again,unlike,same_track,same_visit,same_face,same_at_first,separate_ms"
    );
    for offset in [0, 80, 150] {
        for gap in [0, 1, 3, 5, 6, 7, 11, 15, 23, 43] {
            for phase in 0..every {
                for label in ["none", "same", "different", "one_bad"] {
                    run(offset, gap, label, phase, every);
                }
            }
        }
    }
}

#[cfg(test)]
mod readback {
    use super::*;
    use pai_eyes::who::{RECOGNISE_EVERY, SaidBy};

    #[test]
    fn drink_belongs_to_the_sitting() {
        for other in [false, true] {
            let mut d = Desk::new();
            for i in 0..32 {
                d.look(Some(150.), (i % 8 == 0).then_some(0));
            }
            d.seat.sitting_mut().unwrap().saw(
                &[DoingSeen {
                    what: Doing::Drinking,
                    confidence: 1.,
                }],
                d.at,
            );
            for _ in 0..7 {
                d.look(None, None);
            }
            let mut last = None;
            for i in 0..32 {
                last = d.look(Some(150.), (i % 8 == 1).then_some(usize::from(other)));
            }
            let end = last.unwrap();
            assert!(end.open);
            assert_eq!(end.old_drink, !other);
        }
    }

    // A second person can take the box without an empty look, or after
    // 1, 3 or 5 empty looks. Only the time of the *print* changes with phase.
    #[test]
    fn what_survives_within_one_box() {
        let every = RECOGNISE_EVERY.as_micros() as u64 / STEP;
        for gap in [0, 1, 3, 5] {
            for phase in 0..every {
                for label in ["same", "one_bad", "different", "none"] {
                    let mut desk = Desk::new();
                    let mut still = None;
                    let first = desk.at + STEP;
                    for i in 0..(4 * every) {
                        let due = i % every == phase && label != "none";
                        still = desk.look(Some(150.), due.then_some(0));
                    }
                    let a = still.unwrap();
                    let end = desk.at;
                    for _ in 0..gap {
                        desk.look(None, None);
                    }
                    let back = desk.at + STEP;
                    // Keep the sampling clock running through the empty views.
                    let mut samples = 0;
                    for i in 0..(4 * every) {
                        let due = (i + gap) % every == phase && label != "none";
                        let n = usize::from(
                            label == "different" || (label == "one_bad" && samples == 0),
                        );
                        let split = label == "different" && gap > 0 && samples >= 2;
                        samples += usize::from(due);
                        let b = desk.look(Some(150.), due.then_some(n)).unwrap();
                        assert_eq!(a.camera != b.camera, split);
                        assert_eq!(a.visit != b.visit, split);
                        assert_eq!(b.unlike, split);
                    }
                    // Exercise the existing private query. No print is written out.
                    let read = |face: &str, from_us, to_us| {
                        desk.eyes.print_of(&SaidBy {
                            face: face.to_owned(),
                            from_us,
                            to_us,
                        })
                    };
                    let last = format!("f{}", desk.eyes.id_at(0).unwrap());
                    let before = read(&a.camera, first, end);
                    let after = read(&last, back, desk.at);
                    let both = read(&a.camera, first, desk.at);
                    match label {
                        "different" => {
                            assert_eq!(samples, 4);
                            assert_eq!(before.unwrap()[0], 1.);
                            assert_eq!(after.unwrap()[1], 1.);
                            if gap == 0 {
                                assert!(both.is_none());
                            }
                        }
                        "same" => {
                            assert!(before.is_some());
                            assert_eq!(before, after);
                            assert_eq!(before, both);
                        }
                        "one_bad" => {
                            assert!(before.is_some());
                            assert!(after.is_none());
                            assert!(both.is_none());
                        }
                        _ => assert!(before.is_none() && after.is_none() && both.is_none()),
                    }
                }
            }
        }
    }
}
