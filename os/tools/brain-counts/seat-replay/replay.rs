//! Re-run the desk part of pai-seen. No picture, name or raw message is printed.
use pai_msgs::{Faces, FacesAged, MemoryForgot, RoomPresence, StoodUp, WorldState};
use pai_seen::{
    gate::{self, Closed},
    keep::{Begin, Now, Seat, Step, Why},
    sitting::Sitting,
    watch::{Numbers, Readings},
};
use serde_json::value::RawValue;
use std::io::{self, BufRead};

const TICK: u64 = 100_000; // pai-seen serve, in microseconds

#[derive(Default)]
struct Batch {
    faces: Option<FacesAged>,
    presence: Option<(RoomPresence, u64)>,
    world: Option<Numbers>,
    stood: bool,
    forgot: bool,
}

#[derive(Default)]
struct Replay {
    read: Readings,
    seat: Seat,
    batch: Batch,
    picture: Option<FacesAged>,
    next: u64,
    // An unobserved chair with a sitting still held. Keep its exact clock.
    away: Option<(Sitting, Option<String>)>,
    // Only compare the last sole face before the gap with the first on return.
    pair: Option<(String, String)>,
    after_fresh: Option<Sitting>,
    count: Counts,
}

#[derive(Default, Debug, PartialEq)]
struct Counts {
    same: usize,
    saved: usize,
    fresh: usize,
    later_back: usize,
    again: usize,
    unlike: usize,
    expired: usize,
    ended: usize,
    unknown: usize,
}

impl Replay {
    fn tick(&mut self) {
        let at = self.next;
        self.next += TICK;
        let batch = std::mem::take(&mut self.batch);
        if let Some((presence, said)) = batch.presence {
            self.read.presence(&presence, said, at);
        }
        if let Some(faces) = batch.faces {
            self.read.tracked(&faces, at);
            self.picture = Some(faces);
        }
        if let Some(world) = batch.world {
            self.read.numbers(world, at);
        }
        self.read.sitting_of(self.seat.whose(), self.seat.face());
        let inputs = self.read.inputs(true, true, at);
        // serve gates a sitting on presence and faces alone, apart from capture.
        let desk = gate::may_request(&gate::Inputs {
            privacy_open: Some(true),
            asleep: Some(false),
            ..inputs
        });
        let before = self.seat.sitting().copied();
        let previous_face = if desk == Err(Closed::Nobody) && self.away.is_none() {
            self.seat.face().map(str::to_owned)
        } else {
            None
        };
        let plan = self.seat.step(
            &Now {
                now_us: at,
                inputs: &inputs,
                seen: &self.read.on_track(at),
                stood_up: batch.stood,
                forgot: batch.forgot,
                posture_gate: desk,
                desk,
                watching: false,
            },
            &[],
            // A distinct birth time tags each new Sitting. No drink, posture,
            // or name is injected. The tag never participates in identity.
            &Begin {
                arrived_us: at,
                more: false,
                break_is_standing: false,
                stood_up_us: None,
            },
        );
        if batch.stood || batch.forgot || plan.sitting == Step::Wiped(Why::Expired) {
            if self.away.take().is_some() {
                if batch.stood || batch.forgot {
                    self.count.ended += 1;
                } else {
                    self.count.expired += 1;
                }
            }
            self.after_fresh = None;
            self.pair = None;
            return;
        }
        if desk == Err(Closed::Nobody) && plan.sitting.holds() {
            self.after_fresh = None;
            self.pair = None;
            if self.away.is_none() {
                self.away = before.map(|clock| (clock, previous_face));
            }
            return;
        }
        if plan.sitting.holds() {
            return;
        }
        if desk.is_err() {
            // The lease ran out without an observable return.
            self.count.unknown += usize::from(self.away.take().is_some());
            self.after_fresh = None;
            self.pair = None;
            return;
        }
        let Some(current) = self.seat.sitting() else {
            return;
        };
        if let Some((old, previous)) = self.away.take() {
            if current == &old {
                self.count.same += 1;
            } else if current == &Sitting::new(at) {
                self.count.fresh += 1;
                self.after_fresh = Some(old);
                self.pair = previous.zip(self.seat.face().map(str::to_owned));
            } else {
                self.count.saved += 1;
            }
        } else if self.after_fresh.as_ref() == Some(current) {
            self.count.later_back += 1;
            self.after_fresh = None;
        }
        if let Some((before, after)) = &self.pair
            && let Some(picture) = &self.picture
        {
            if !picture.faces.faces.iter().any(|face| &face.id == after) {
                self.pair = None;
            } else if picture.again.get(after) == Some(before) {
                self.count.again += 1;
                self.pair = None;
            } else if picture
                .unlike
                .get(after)
                .is_some_and(|others| others.contains(before))
            {
                self.count.unlike += 1;
                self.pair = None;
            }
        }
    }

    fn advance(&mut self, at: u64, phase: u64) {
        if self.next == 0 {
            self.next = at.saturating_sub(phase).div_ceil(TICK) * TICK + phase;
        }
        while self.next < at {
            self.tick();
        }
    }
}

fn main() -> io::Result<()> {
    let mut runs: [Replay; 4] = std::array::from_fn(|_| Replay::default());
    let mut topics = [0usize; 5];
    let (mut invalid, mut late, mut last) = (0, 0, 0);
    for line in io::stdin().lock().lines() {
        let line = line?;
        let Ok((ms, said, topic, body)) =
            serde_json::from_str::<(u64, u64, &str, &RawValue)>(&line)
        else {
            invalid += 1;
            continue;
        };
        let at = ms * 1000 + TICK;
        late += usize::from(at < last);
        last = last.max(at);
        for (i, run) in runs.iter_mut().enumerate() {
            run.advance(last, i as u64 * TICK / 4);
        }
        macro_rules! read {
            ($ty:ty) => {
                match serde_json::from_str::<$ty>(body.get()) {
                    Ok(v) => v,
                    Err(_) => {
                        invalid += 1;
                        continue;
                    }
                }
            };
        }
        match topic {
            Faces::TOPIC => {
                let faces = read!(FacesAged);
                if faces.faces.check().is_err() {
                    invalid += 1;
                    continue;
                }
                for run in &mut runs {
                    run.batch.faces = Some(faces.clone());
                }
                topics[0] += 1;
            }
            RoomPresence::TOPIC => {
                let presence = read!(RoomPresence);
                if presence.check().is_err() {
                    invalid += 1;
                    continue;
                }
                for run in &mut runs {
                    run.batch.presence = Some((presence, said));
                }
                topics[1] += 1;
            }
            WorldState::TOPIC => {
                let world = read!(Numbers);
                for run in &mut runs {
                    run.batch.world = Some(world.clone());
                }
                topics[2] += 1;
            }
            StoodUp::TOPIC => {
                let _ = read!(StoodUp);
                for run in &mut runs {
                    run.batch.stood = true;
                }
                topics[3] += 1;
            }
            MemoryForgot::TOPIC => {
                if read!(MemoryForgot).check().is_err() {
                    invalid += 1;
                    continue;
                }
                for run in &mut runs {
                    run.batch.forgot = true;
                }
                topics[4] += 1;
            }
            _ => invalid += 1,
        }
    }
    println!("faces presence world stood forgot | invalid out_of_order");
    println!(
        "{} {} {} {} {} | {invalid} {late}",
        topics[0], topics[1], topics[2], topics[3], topics[4]
    );
    println!(
        "phase_ms openings same saved_other fresh later_back expired ended unknown pending fresh_again fresh_unlike fresh_unresolved"
    );
    let mut empty = false;
    for (i, run) in runs.iter_mut().enumerate() {
        run.tick();
        let n = &run.count;
        let total = n.same + n.saved + n.fresh;
        empty |= total == 0;
        println!(
            "{} {total} {} {} {} {} {} {} {} {} {} {} {}",
            i * 25,
            n.same,
            n.saved,
            n.fresh,
            n.later_back,
            n.expired,
            n.ended,
            n.unknown,
            usize::from(run.away.is_some()),
            n.again,
            n.unlike,
            n.fresh - n.again - n.unlike
        );
    }
    if topics[..3].contains(&0) || empty || invalid > 0 {
        return Err(io::Error::other(
            "missing topic, no openings or malformed data; count incomplete",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod continuity;
