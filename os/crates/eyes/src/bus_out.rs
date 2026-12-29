//! What the eyes say on the lamp's bus (`docs/bus.md`): the faces in view,
//! each with a passing id, where it is, and whether it is turned to the
//! lamp. `humans/faces/tracked`, the type `pai_msgs::Faces`.
//!
//! This is the sign a person gives, without meaning to, that they are
//! speaking to the lamp: they look at it. Nothing here decides anything
//! with it, and no picture, name or likeness leaves the process: a box, a
//! number for how sure the detector was, an angle and a yes or no.
//!
//! A message is good for [`LASTS`]: the eyes look a few times a second
//! while the camera is open, and a list that old says nothing about who is
//! there now. With the camera closed nothing is published, and the last
//! list is left to run out.
//!
//! With `PAI_PRESENCE=on` as well (#1677), whether anyone is at the lamp,
//! on `room/presence` ([`crate::away`]): the faces of each look that count
//! (sure or near, [`crate::away::face_counts`]) and a sure body on
//! `humans/bodies/tracked` ([`crate::bodies::sure`], holding someone a face
//! showed), said once a second while the eyes look. Sight alone: `pai-world`
//! adds who was heard.
use crate::{
    activity::{Judge, Look},
    away::Away,
    faces, facing, gaze,
    sitting::{self, Keeper, Sitting},
    speaking, who,
};
use pai_bus::{Bus, Publisher, Subscriber};
use pai_msgs::{
    Bodies, Diagnostic, Face, Faces, FacesAged, FamiliarLevel, HumanDoingNow, HumanFamiliar, Level,
    RoomActivity, RoomPresence, StoodUp, WorldState,
};
use serde::Serialize;
use std::{collections::VecDeque, io, time::Duration};

/// Where the eyes read whether to publish. `on` only.
pub const ENVIRONMENT: &str = "PAI_BUS";
/// Where the eyes read whether to say if anyone is at the lamp, with the
/// bus on. `on` only.
pub const PRESENCE_ENVIRONMENT: &str = "PAI_PRESENCE";
/// Where the eyes read whether to say what the person at the desk is doing
/// (#1678), with the bus on: `on`, or `place` ([`activity_by`]).
pub const ACTIVITY_ENVIRONMENT: &str = "PAI_ACTIVITY";

/// How the sitter is told from others while what they do is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivityBy {
    /// `on`: by face too, when the eyes have the recogniser (#1678's (d)).
    Face,
    /// `place` (#2834, the product's): by place only, no print ever taken,
    /// until the face path has its privacy read (eyes.md).
    Place,
}

/// What [`ACTIVITY_ENVIRONMENT`] asks for: `on` or `place` exactly, else
/// nothing is said.
pub fn activity_by(value: Option<&str>) -> Option<ActivityBy> {
    match value {
        Some("on") => Some(ActivityBy::Face),
        Some("place") => Some(ActivityBy::Place),
        _ => None,
    }
}
/// The name the eyes publish under.
pub const SOURCE: &str = "eyes";
/// How long a list of faces means anything.
pub const LASTS: Duration = Duration::from_secs(2);
/// A face is the one seen before if its box overlaps that one's by at
/// least this share of their union, and that one was seen this lately.
const SAME_OVERLAP: f32 = 0.2;
const SAME_WITHIN_US: u64 = 1_500_000;

/// A temporary face id stays the same for as long as a
/// face stays in view, nobody's once it has gone, and never a person's
/// name. A face is followed by where its box is, one look to the next, with
/// the head's own turn between the two taken out ([`Ids::aim`]).
#[derive(Debug, Default)]
pub struct Ids {
    next: u32,
    /// IDs are allocated in order. Only a match can put an ID from an earlier
    /// picture in this one. A new box is still just the tracker's candidate.
    before_look: u32,
    /// The id, the box (xmin, ymin, xmax, ymax) and when it was last seen.
    seen: Vec<(u32, [f32; 4], u64)>,
    /// Where the camera pointed when the next look's picture was taken
    /// (`speaking::JointHistory::aim_at`), and at the last look: a turn moves
    /// the whole picture, not the people. Unknown at either of the two, the
    /// boxes stay where they were in the picture.
    pub aim: Option<[f64; 2]>,
    aimed: Option<[f64; 2]>,
    /// Each face's mouth, when speaking is judged (`PAI_EYES_SPEAKING=on`).
    pub mouths: Option<speaking::Mouths>,
    /// The last look's ids, in the detector's order.
    last: Vec<u32>,
    /// When that look was.
    looked_us: u64,
    /// The last look's message: its faces, and those of them read speaking
    /// `yes`, whoever's guess (SPAN's from the voice too), as
    /// `humans/faces/tracked` says them: the activity read's call cue
    /// (#10529, `crate::activity::CallCue`).
    said: (usize, usize),
    /// Whether a new id follows the face it replaced ([`Ids::followed`]):
    /// only with `PAI_FACE_KNOWN_HOLD=on` and `PAI_FACE_REFOUND=on`
    /// ([`follows_from_environment`], #4885).
    pub follows: bool,
    /// Each new id and the id it follows, while both are kept.
    followed: Vec<(u32, u32)>,
    /// Each tracked face's gazes of the last moment, for its `looking`
    /// ([`gaze::Votes`]); forgotten with its id.
    gaze: gaze::Votes,
    /// The print of each person seen near while the camera is open, the sum of
    /// one from each time they came, by their newest id ([`Ids::printed`]): in
    /// memory only, and gone with the camera.
    prints: VecDeque<Here>,
    /// The newest prints read, each with the id its face had and the time of its look.
    read: VecDeque<FaceRead>,
    /// Each id whose print is that of a face that was here before under
    /// another, with that one's id, while the new one is kept.
    again: Vec<(u32, u32)>,
    /// How each face near enough for a print came out of its comparisons, while its id is kept, and those gone since they were
    /// last asked for ([`Ids::gone`]).
    compared: Vec<Compared>,
    gone: Vec<Compared>,
}

/// A line may have been attributed to the box before the prints revealed
/// a change of sitter. Keep both ids on that reading alone.
#[derive(Debug)]
struct FaceRead {
    at_look: u32,
    tracked: u32,
    at_us: u64,
    print: Vec<f32>,
}

/// What came of comparing one near face with those who were here before, told once it is gone. For the journal alone: of 54 large faces
/// that began a sitting anew the eyes had said nothing about 41 they had printed or could have, and nobody could tell why (28 Dec, #13080).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Compared {
    id: u32,
    since_us: u64,
    last_us: u64,
    prints: u32,
    /// The most people out of view that a print of it was held against at once.
    people: usize,
    /// How like the most alike of them it was, at its best.
    most: Option<f32>,
    /// Told to be somebody who was here before, and told not to be one of those ([`Ids::unlike`]).
    again: bool,
    unlike: bool,
}

impl Compared {
    /// Numbers alone: a passing id, never whose face it is or was like.
    fn told(&self) -> String {
        let ms = self.last_us.saturating_sub(self.since_us) / 1_000;
        let most = (self.most).map_or_else(
            || "nobody to be like".to_owned(),
            |how| format!("most alike {how:.2}"),
        );
        let said = match (self.again, self.unlike) {
            (true, _) => "here before",
            (false, true) => "somebody else",
            (false, false) => "nothing",
        };
        format!(
            "f{} is gone: near for {ms} ms, prints {}, held against {}, {most}, told {said}",
            self.id, self.prints, self.people
        )
    }
}

/// Whether passing ids are followed across a new track: both the hold and
/// the re-found check on (#4885), else never.
pub fn follows_from_environment() -> bool {
    follows_on(crate::who::known_hold_on(), crate::who::refound_on())
}

/// [`follows_from_environment`]'s rule: `PAI_FACE_KNOWN_HOLD` and
/// `PAI_FACE_REFOUND` both on.
pub fn follows_on(known_hold: bool, refound: bool) -> bool {
    known_hold && refound
}

/// Somebody who is or was in front of the camera while it is open, by their print.
#[derive(Debug)]
struct Here {
    /// Their newest id.
    id: u32,
    /// The newest of their ids that was told: a face found in one look alone never is ([`Ids::matched`]).
    told: Option<u32>,
    /// The sum of the prints read of them, each time they came.
    print: Vec<f32>,
    /// How many those are.
    times: usize,
    /// The last look they were in.
    seen_us: u64,
    /// Last look missing this face since its last accepted print.
    missing_us: Option<u64>,
    /// The retained face this track split from and when. Only later
    /// pictures can show that the split itself was mistaken.
    split_from: Option<(u32, u64)>,
    /// Those of [`Ids::prints`] who were in one look with them, by their newest ids: other people,
    /// however alike.
    beside: Vec<u32>,
}

/// A print at length one, so that each counts the same in a sum.
fn one_long(print: &[f32]) -> Vec<f32> {
    let long = print.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
    print.iter().map(|v| v / long).collect()
}

fn overlap(a: &[f32; 4], b: &[f32; 4]) -> f32 {
    let across = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0);
    let down = (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    let shared = across * down;
    let area = |r: &[f32; 4]| (r[2] - r[0]) * (r[3] - r[1]);
    shared / (area(a) + area(b) - shared).max(1e-6)
}

impl Ids {
    /// Gazes the gaze worker read since the last look (`gaze_worker`), each
    /// at its own look's time, into their faces' votes.
    pub fn gazed(&mut self, reads: &[gaze::Read]) {
        for read in reads {
            self.gaze.saw(read);
        }
    }

    /// For a face in the current picture, did the tracker match a previous box?
    fn matched(&self, id: u32) -> bool {
        id <= self.before_look
    }

    /// The ids of these boxes, in their order.
    pub fn of(&mut self, boxes: &[[f32; 4]], now_us: u64) -> Vec<u32> {
        self.before_look = self.next;
        self.seen
            .retain(|(_, _, at)| now_us.saturating_sub(*at) <= SAME_WITHIN_US);
        // Every box kept is where that face would be in this picture.
        if let (Some(was), Some(now)) = (self.aimed, self.aim) {
            let [across, down] = crate::full_look::picture_moved(was, now);
            for (_, [left, top, right, bottom], _) in &mut self.seen {
                *left += across;
                *right += across;
                *top += down;
                *bottom += down;
            }
        }
        self.aimed = self.aim.take();
        let kept = self.seen.len();
        let seen = &self.seen;
        let gone = (self.compared).extract_if(.., |one| !seen.iter().any(|(id, ..)| *id == one.id));
        self.gone.extend(gone);
        let mut taken = vec![false; kept];
        let mut ids = Vec::with_capacity(boxes.len());
        for found in boxes {
            let best = self
                .seen
                .iter()
                .enumerate()
                .filter(|(index, _)| !taken[*index])
                .map(|(index, (_, was, _))| (index, overlap(found, was)))
                .filter(|(_, share)| *share >= SAME_OVERLAP)
                .max_by(|a, b| a.1.total_cmp(&b.1));
            let id = match best {
                Some((index, _)) => {
                    taken[index] = true;
                    self.seen[index].1 = *found;
                    self.seen[index].2 = now_us;
                    self.seen[index].0
                }
                None => {
                    self.next += 1;
                    self.seen.push((self.next, *found, now_us));
                    taken.push(true);
                    self.next
                }
            };
            ids.push(id);
        }
        for here in &mut self.prints {
            if !ids.contains(&here.id) {
                here.missing_us = Some(now_us);
            }
        }
        self.last.clone_from(&ids);
        self.looked_us = now_us;
        for (id, _) in
            (ids.iter().zip(boxes)).filter(|(_, edges)| edges[3] - edges[1] >= who::NEAR_ENOUGH)
        {
            self.compared_of(*id).last_us = now_us;
        }
        self.together();
        let seen = &self.seen;
        self.again
            .retain(|(new, was)| seen.iter().any(|(id, ..)| id == new) && !ids.contains(was));
        if self.follows {
            self.follow(kept, &taken, boxes, &ids);
        }
        ids
    }

    /// Notes what each id made this look follows ([`Ids::followed`]): the
    /// first `kept` of `seen` were kept from before it, `taken` those seen
    /// in it again.
    fn follow(&mut self, kept: usize, taken: &[bool], boxes: &[[f32; 4]], ids: &[u32]) {
        let seen_again = |old: &u32| {
            self.seen[..kept]
                .iter()
                .zip(taken)
                .any(|((id, ..), taken)| id == old && *taken)
        };
        // A link lasts while the new id is kept, and ends if the old is seen.
        let ids_kept = |id: &u32| self.seen.iter().any(|(seen, ..)| seen == id);
        let mut followed = std::mem::take(&mut self.followed);
        followed.retain(|(new, old)| ids_kept(new) && !seen_again(old));
        let centre = |r: &[f32; 4]| ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
        let mut made = Vec::new();
        for (found, id) in boxes.iter().zip(ids) {
            if self.seen[..kept].iter().any(|(seen, ..)| seen == id) {
                continue;
            }
            let (x, y) = centre(found);
            let width = found[2] - found[0];
            let mut near = self.seen[..kept]
                .iter()
                .zip(taken)
                .filter(|((old, was, _), taken)| {
                    let (across, down) = centre(was);
                    !**taken
                        && !followed.iter().any(|(_, followed)| followed == old)
                        && (across - x).hypot(down - y) <= width
                })
                .map(|((old, ..), _)| *old);
            if let (Some(old), None) = (near.next(), near.next()) {
                made.push((*id, old));
            }
        }
        // Two new faces near one lost one: neither is it.
        for (new, old) in &made {
            if made.iter().filter(|(_, other)| other == old).count() == 1 {
                followed.push((*new, *old));
            }
        }
        self.followed = followed;
    }

    /// The id the face with passing id `new` is taken to be (#4885): when it
    /// came, the one id kept (seen within 1.5 s) but not seen in that look,
    /// and not followed already, whose box's centre was within the new box's
    /// width of the new box's centre. Two such ids, or two new faces near
    /// one, follow nothing. It lasts while `new` is kept, and the old id seen
    /// again ends it. Always none with [`Ids::follows`] off.
    pub fn followed(&self, new: u32) -> Option<u32> {
        self.followed
            .iter()
            .find(|(id, _)| *id == new)
            .map(|(_, old)| *old)
    }

    fn compared_of(&mut self, id: u32) -> &mut Compared {
        let at = (self.compared.iter()).position(|one| one.id == id);
        let at = at.unwrap_or_else(|| {
            self.compared.push(Compared {
                id,
                since_us: self.looked_us,
                last_us: self.looked_us,
                prints: 0,
                people: 0,
                most: None,
                again: false,
                unlike: false,
            });
            self.compared.len() - 1
        });
        &mut self.compared[at]
    }

    /// The near faces gone since this was last asked, each as the journal has it.
    pub fn gone(&mut self) -> Vec<String> {
        self.gone.drain(..).map(|one| one.told()).collect()
    }

    /// Across a gap, the box alone linked the two faces. Without another
    /// gap, the only change a pair can establish is a return to the exact
    /// face we split from. Keep the ids at the looks for `print_of`.
    fn replacement(&mut self, at: usize) -> Option<(Here, Option<u32>)> {
        let old = &self.prints[at];
        let (since, restore) = match old.missing_us {
            Some(missing) => (missing, None),
            None => {
                let (previous, split) = old.split_from?;
                (split, Some(previous))
            }
        };
        let mut reads = self
            .read
            .iter()
            .rev()
            .filter(|read| read.tracked == old.id && read.at_us > since);
        let current = reads.next()?;
        let before = reads.find(|read| read.at_us < current.at_us)?;
        if who::likeness(&before.print, &current.print) < who::SAME_PERSON {
            return None;
        }
        let print: Vec<_> = one_long(&before.print)
            .into_iter()
            .zip(one_long(&current.print))
            .map(|(a, b)| a + b)
            .collect();
        let pair = one_long(&print);
        if who::likeness(&one_long(&old.print), &pair) >= who::HOLD_LIKENESS {
            return None;
        }
        if let Some(id) = restore {
            let previous = self.prints.iter().find(|face| face.id == id)?;
            if previous.told != Some(id)
                || self.last.contains(&id)
                || old.beside.contains(&id)
                || who::likeness(&one_long(&previous.print), &pair) < who::SAME_PERSON
            {
                return None;
            }
        }
        let (old, first) = (old.id, before.at_us);
        let index = self.index_of(old)?;
        let tracked = self.seen.iter_mut().find(|(id, ..)| *id == old)?;
        self.next += 1;
        let id = self.next;
        tracked.0 = id;
        self.last[index] = id;
        let mut moved = 0;
        for read in &mut self.read {
            if read.tracked == old && read.at_us >= first {
                read.tracked = id;
                moved += 1;
            }
        }
        self.compared_of(old).prints -= moved;
        let new = self.compared_of(id);
        new.prints = moved;
        new.since_us = first;
        Some((
            Here {
                id,
                told: None,
                print,
                times: 2,
                seen_us: self.looked_us,
                missing_us: None,
                split_from: restore.is_none().then_some((old, self.looked_us)),
                beside: Vec::new(),
            },
            restore,
        ))
    }

    /// The eyes read this print of the face with id `id`, in the last look.
    /// Its first print says whether that face was here before under another
    /// id: the one most alike of those out of view, when the two are one
    /// person's ([`who::SAME_PERSON`]). A place in the picture can't say it
    /// once they moved, hid or turned away for longer than an id is kept.
    /// Two faces in one look are two people, however alike.
    pub fn printed(&mut self, id: u32, print: &[f32]) {
        if self.read.len() >= who::PRINTED_IDS_KEPT {
            self.read.pop_front();
        }
        self.read.push_back(FaceRead {
            at_look: id,
            tracked: id,
            at_us: self.looked_us,
            print: print.to_vec(),
        });
        self.compared_of(id).prints += 1;
        let mut restore = None;
        let mut here = match self.prints.iter().position(|here| here.id == id) {
            None => Here {
                id,
                told: self.matched(id).then_some(id),
                print: one_long(print),
                times: 1,
                seen_us: self.looked_us,
                missing_us: None,
                split_from: None,
                beside: Vec::new(),
            },
            Some(at) => {
                let here = &mut self.prints[at];
                // A single contrary print cannot displace the sitter. With one
                // print on each side we cannot tell which is the poor one.
                // Keep an uncertain reading out of either sum while the
                // identity across a gap can still be corrected. It may
                // be the first or the second member of the agreeing pair.
                let needed = if here.missing_us.is_some() || here.split_from.is_some() {
                    who::SAME_PERSON
                } else {
                    who::HOLD_LIKENESS
                };
                if here.times > 1 && who::likeness(&one_long(&here.print), print) < needed {
                    let Some((other, previous)) = self.replacement(at) else {
                        return;
                    };
                    restore = previous;
                    other
                } else {
                    here.missing_us = None;
                    for (all, one) in here.print.iter_mut().zip(one_long(print)) {
                        *all += one;
                    }
                    here.times += 1;
                    // Who they are is told once.
                    if self.again.iter().any(|(new, _)| *new == id) {
                        return;
                    }
                    let Some(here) = self.prints.remove(at) else {
                        return;
                    };
                    here
                }
            }
        };
        let id = here.id;
        let print = one_long(&here.print);
        // Whoever it is alike to and who isn't in view, the most alike first.
        let mut alike: Vec<(f32, u32)> = (self.prints.iter())
            // A correction rejoins only that earlier sum. The rejected
            // track keeps its own prints, even if a third face looks alike.
            .filter(|kept| restore.is_none_or(|id| kept.id == id))
            .filter(|kept| !self.last.contains(&kept.id))
            .map(|kept| (who::likeness(&one_long(&kept.print), &print), kept.id))
            .collect();
        alike.sort_by(|a, b| b.0.total_cmp(&a.0));
        let (people, most) = (alike.len(), alike.first().map(|(how, _)| *how));
        let compared = self.compared_of(id);
        compared.people = compared.people.max(people);
        compared.most = match (compared.most, most) {
            (Some(before), Some(now)) => Some(before.max(now)),
            (before, now) => before.or(now),
        };
        alike.retain(|(how, _)| *how >= who::SAME_PERSON);
        // One print a person, of all the times they came: one poor look
        // (turned, or cut by the picture's side) doesn't make a stranger of
        // them, nor two people, unless the two were ever seen together.
        let mut first = None;
        for (_, was) in alike {
            if here.beside.contains(&was) {
                continue;
            }
            let Some(at) = self.prints.iter().position(|kept| kept.id == was) else {
                continue;
            };
            let Some(kept) = self.prints.remove(at) else {
                continue;
            };
            // Whoever hears of it can only go on with one they were told.
            if let Some(told) = kept.told {
                first.get_or_insert(told);
            }
            for (all, one) in here.print.iter_mut().zip(kept.print) {
                *all += one;
            }
            here.times += kept.times;
            here.beside.extend(kept.beside);
            for other in &mut self.prints {
                for beside in &mut other.beside {
                    if *beside == was {
                        *beside = id;
                    }
                }
            }
        }
        if let Some(was) = first {
            self.again.push((id, was));
            here.told = here.told.or(Some(was));
        }
        // Room is made by whoever was seen longest ago, and not by who came first: that is whoever sits
        // there all day, and a busy room made them a stranger each time they turned away.
        if self.prints.len() >= who::PRINTED_IDS_KEPT
            && let Some((at, _)) =
                (self.prints.iter().enumerate()).min_by_key(|(_, kept)| kept.seen_us)
            && let Some(gone) = self.prints.remove(at)
        {
            here.beside.retain(|beside| *beside != gone.id);
            for other in &mut self.prints {
                other.beside.retain(|beside| *beside != gone.id);
            }
        }
        self.prints.push_back(here);
        self.together();
    }

    /// [`Ids::printed`], of the face at `index` of the last look.
    pub fn printed_at(&mut self, index: usize, print: &[f32]) {
        if let Some(id) = self.last.get(index) {
            self.printed(*id, print);
        }
    }

    /// Whoever of those kept are in the last look together are different people from now on.
    fn together(&mut self) {
        let (last, prints, looked_us) = (&self.last, &mut self.prints, self.looked_us);
        for here in prints.iter_mut().filter(|here| last.contains(&here.id)) {
            here.seen_us = looked_us;
            if here.id <= self.before_look {
                here.told = Some(here.id);
            }
        }
        let in_look: Vec<u32> = (prints.iter().map(|here| here.id))
            .filter(|id| last.contains(id))
            .collect();
        for here in prints.iter_mut().filter(|here| in_look.contains(&here.id)) {
            here.beside.extend(&in_look);
            here.beside.sort_unstable();
            here.beside.dedup();
            here.beside.retain(|beside| *beside != here.id);
        }
    }

    /// The nearest face of the last look that is near enough for a print and has none yet, by the
    /// `heights` of its faces: each is printed once, whoever sits nearer.
    pub fn unprinted(&self, heights: &[f32]) -> Option<usize> {
        let had = |id: &u32| self.prints.iter().any(|here| here.id == *id);
        (self.last.iter().zip(heights).enumerate())
            .filter(|(_, (id, height))| **height >= who::NEAR_ENOUGH && !had(id))
            .max_by(|a, b| a.1.1.total_cmp(b.1.1))
            .map(|(index, _)| index)
    }

    /// While a voice is heard, a face of the last look that is near enough for a print, with none read
    /// since that voice began, nor for as long as a check may take to come round: so there is a print of
    /// whoever says a line, read as they do ([`Ids::print_of`]). It may be anybody near, whatever their
    /// mouth looks like: a cup may be before it.
    pub fn may_speak(&self, heights: &[f32]) -> Option<usize> {
        let every_us = who::RECOGNISE_EVERY.as_micros() as u64;
        let began_us = self.mouths.as_ref()?.voice_began()?;
        let due = |id: &u32| {
            let read = self.read.iter().rfind(|read| read.tracked == *id);
            read.is_none_or(|read| {
                read.at_us < began_us || self.looked_us.saturating_sub(read.at_us) >= every_us
            })
        };
        (self.last.iter().zip(heights))
            .position(|(id, height)| *height >= who::NEAR_ENOUGH && due(id))
    }

    /// The print of whoever said a line, read while they said it: an id is handed on by place, so before
    /// and after the line it may be somebody else's. None when none was read then, or two people's.
    pub fn print_of(&self, said: &who::SaidBy) -> Option<Vec<f32>> {
        let id: u32 = said.face.strip_prefix('f')?.parse().ok()?;
        let mut during = (self.read.iter())
            .filter(|read| {
                (read.at_look == id || read.tracked == id)
                    && (said.from_us..=said.to_us).contains(&read.at_us)
            })
            .map(|read| &read.print);
        let first = during.next()?;
        during
            .all(|print| who::likeness(first, print) >= who::SAME_PERSON)
            .then(|| first.clone())
    }

    /// The id the face `new` had when it was here before ([`Self::printed`]).
    pub fn was(&self, new: u32) -> Option<u32> {
        (self.again.iter())
            .find(|(id, _)| *id == new)
            .map(|(_, was)| *was)
    }

    /// Those who were here before and are plainly somebody else than the face `id`: under
    /// [`who::HOLD_LIKENESS`], by all the prints read of each. One print often fails, so each has been read
    /// more than once: on people in films, one print against one said it of the same person in 11 to 21 of
    /// 100, and a few against a few in 0 to 2.
    pub fn unlike(&self, id: u32) -> Vec<u32> {
        let mut read = self.prints.iter().filter(|here| here.times > 1);
        let Some(this) = read.clone().find(|here| here.id == id) else {
            return Vec::new();
        };
        let this = one_long(&this.print);
        read.by_ref()
            .filter(|here| !self.last.contains(&here.id))
            .filter(|here| who::likeness(&one_long(&here.print), &this) < who::HOLD_LIKENESS)
            .filter_map(|here| here.told)
            .collect()
    }

    /// [`Ids::was`] of each face in the last look that has one, as it is told now. A print that matches on the last look somebody is in
    /// comes too late to be told: the journal then says how alike they were, and that nothing was (Arena on #13080, 29 Dec).
    fn tells_again(&mut self) -> Vec<(u32, u32)> {
        let told: Vec<_> = (self.last.iter())
            .filter(|id| self.matched(**id))
            .filter_map(|id| Some((*id, self.was(*id)?)))
            .collect();
        for (id, _) in &told {
            self.compared_of(*id).again = true;
        }
        told
    }

    /// [`Ids::unlike`] of each face in the last look that has any, as it is told now: the journal has it too ([`Ids::gone`]).
    fn tells_unlike(&mut self) -> Vec<(u32, Vec<u32>)> {
        let told: Vec<_> = (self.last.iter())
            .filter(|id| self.matched(**id))
            .map(|id| (*id, self.unlike(*id)))
            .filter(|(_, others)| !others.is_empty())
            .collect();
        for (id, _) in &told {
            self.compared_of(*id).unlike = true;
        }
        told
    }

    /// The camera closed, or somebody asked to be forgotten: nobody who was
    /// here is told again by their face.
    pub fn forget_prints(&mut self) {
        self.prints.clear();
        self.read.clear();
        self.again.clear();
    }

    /// Where the face with this passing id is in the last look, in the
    /// detector's order.
    pub fn index_of(&self, id: u32) -> Option<usize> {
        self.last.iter().position(|seen| *seen == id)
    }

    /// The passing id the last look gave the face at `index`, in the detector's order: also of a new one,
    /// which [`message`] leaves out until it is found again.
    pub fn id_at(&self, index: usize) -> Option<u32> {
        self.last.get(index).copied()
    }
}

/// A face's box as fractions of the picture: (xmin, ymin, xmax, ymax).
/// `filled` is how much of the detector's picture the camera frame fills.
pub fn edges(face: &faces::Face, filled: (usize, usize)) -> [f32; 4] {
    let (width, height) = (filled.0.max(1) as f32, filled.1.max(1) as f32);
    [
        (face.x / width).clamp(0.0, 1.0),
        (face.y / height).clamp(0.0, 1.0),
        ((face.x + face.width) / width).clamp(0.0, 1.0),
        ((face.y + face.height) / height).clamp(0.0, 1.0),
    ]
}

/// The faces the tracker matched, as the message. `filled` is how much of
/// the detector's picture the camera frame fills, in its units.
///
/// A face too narrow to measure, or with an eye or the nose outside the
/// picture, has no angle and no judgement: it counts neither for nor
/// against. The angle's sign is taken from which side of the eyes the nose
/// sits, positive to the picture's right, which is the face's own left if
/// the picture is not mirrored. That has not been checked against a person.
/// `opens` is the mesh's `mouth_open` for each face found, by its index,
/// where it was read (`--mouth-model`): the speaking judge then reads it.
pub fn message(
    found: &[faces::Face],
    opens: &[Option<f32>],
    filled: (usize, usize),
    ids: &mut Ids,
    now_us: u64,
) -> Faces {
    message_observed(found, opens, filled, ids, now_us, None)
}

/// At most one numeric record, for the same largest detection the mesh uses.
#[derive(Debug, Serialize)]
pub struct MouthObservation {
    pub at_us: u64,
    pub filled: [usize; 2],
    /// Unnormalized x, y, width, height in working-detector pixels.
    pub face_box_px: [f32; 4],
    pub face_count: usize,
    #[serde(flatten)]
    pub decision: speaking::MouthDiagnostic,
}

/// The id of the one face near enough to be someone at the lamp
/// (`who::NEAR_ENOUGH` of the picture's `height` tall), or `None` when there
/// is none or more than one (`PAI_EYES_SPEAKING_SPAN`, Light-ASD's veto).
fn alone_near(found: &[faces::Face], ids: &[u32], height: f32) -> Option<u32> {
    let mut near = found
        .iter()
        .zip(ids)
        .filter(|(face, _)| face.height / height >= crate::who::NEAR_ENOUGH)
        .map(|(_, id)| *id);
    match (near.next(), near.next()) {
        (Some(id), None) => Some(id),
        _ => None,
    }
}

fn message_observed(
    found: &[faces::Face],
    opens: &[Option<f32>],
    filled: (usize, usize),
    ids: &mut Ids,
    now_us: u64,
    mut diagnostic: Option<&mut Option<MouthObservation>>,
) -> Faces {
    let largest = diagnostic.as_ref().and_then(|_| {
        found
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.height.total_cmp(&b.1.height))
            .map(|(index, _)| index)
    });
    let (width, height) = (filled.0.max(1) as f32, filled.1.max(1) as f32);
    let boxes: Vec<[f32; 4]> = found.iter().map(|face| edges(face, filled)).collect();
    let numbers = ids.of(&boxes, now_us);
    // A track gone takes its gazes with it.
    ids.gaze.keep_only(&numbers, now_us);
    // PAI_EYES_SPEAKING_SPAN and Light-ASD's veto: the one face near enough
    // to be someone at the lamp, if exactly one is, and who the eyes take it
    // to be of those they lost: by its print, else by where it was found.
    let was: Vec<(u32, u32)> = (numbers.iter())
        .filter_map(|id| Some((*id, ids.was(*id).or_else(|| ids.followed(*id))?)))
        .collect();
    if let Some(mouths) = ids.mouths.as_mut() {
        let alone = alone_near(found, &numbers, height);
        let before = alone.and_then(|id| was.iter().find(|(new, _)| *new == id));
        mouths.set_alone(alone, before.map(|(_, was)| *was));
    }
    let faces = found
        .iter()
        .zip(&boxes)
        .zip(numbers)
        .enumerate()
        // A box with no size is not a face in the picture.
        .filter(|(_, ((_, edges), _))| edges[0] < edges[2] && edges[1] < edges[3])
        .filter_map(|(index, ((face, edges), id))| {
            let width_share = face.width / width;
            let from_middle = ((face.x + face.width / 2.0) / width * 2.0 - 1.0).abs();
            let measured = width_share >= facing::LEAST_WIDTH
                && facing::marks_seen(&face.marks, width, height);
            let turn = measured.then(|| facing::yaw_deg(&face.marks)).flatten();
            let to_the_right = face.marks[2].0 >= (face.marks[0].0 + face.marks[1].0) / 2.0;
            let speaking = ids.mouths.as_mut().map(|mouths| {
                let open = opens.get(index).copied().flatten();
                let said = if largest == Some(index)
                    && let Some(output) = diagnostic.as_deref_mut()
                {
                    let (result, decision) =
                        mouths.judge_with_diagnostics(id, &face.marks, turn, open, now_us);
                    *output = Some(MouthObservation {
                        at_us: now_us,
                        filled: [filled.0, filled.1],
                        face_box_px: [face.x, face.y, face.width, face.height],
                        face_count: found.len(),
                        decision,
                    });
                    result
                } else {
                    mouths.judge(id, &face.marks, turn, open, now_us)
                };
                pai_msgs::Speaking {
                    lips: mouths.lips(id),
                    ..said
                }
            });
            // The mouth and gaze can learn from the first picture. A reader
            // outside the eyes only sees a face once its track matches.
            if !ids.matched(id) {
                return None;
            }
            Some(Face {
                pitch: None,
                looking: ids.gaze.looking(id, now_us),
                speaking,
                follows: ids.followed(id).map(|old| format!("f{old}")),
                id: format!("f{id}"),
                xmin: edges[0],
                ymin: edges[1],
                xmax: edges[2],
                ymax: edges[3],
                confidence: face.score.clamp(0.0, 1.0),
                yaw: turn
                    .map(|degrees| degrees.to_radians() * if to_the_right { 1.0 } else { -1.0 }),
                facing: turn.map(|degrees| facing::facing(Some(degrees), width_share, from_middle)),
            })
        })
        .collect::<Vec<Face>>();
    ids.said = (
        faces.len(),
        faces
            .iter()
            .filter(|face| {
                face.speaking
                    .as_ref()
                    .is_some_and(|speaking| speaking.state == pai_msgs::SpeakingState::Yes)
            })
            .count(),
    );
    Faces { faces }
}

/// How the camera is, as far as the lamp's health is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Camera {
    /// Closed because seeing is not permitted now. That is the eyes
    /// working as they should: with the privacy switch closed, or nobody
    /// to look at, they do not look.
    Closed,
    Open,
    /// Permitted, and it does not open.
    NotOpening,
    /// It was open and stopped giving pictures.
    Failed,
}

/// The eyes' own report (`diagnostics`): well unless the camera cannot be
/// used when it may be, or people's records were set aside because this
/// build could not read them (`set_aside`, #1505), so that a person whose
/// face the lamp no longer knows is told why. A count, never a name. The
/// camera's warning comes first when there are both.
/// `resets` counts the camera's USB device reset since it last opened (#2126).
pub fn health(camera: Camera, set_aside: usize, resets: u32) -> Diagnostic {
    let (mut level, message, state) = match camera {
        Camera::Closed => (Level::Ok, "", "closed"),
        Camera::Open => (Level::Ok, "", "open"),
        Camera::NotOpening => (Level::Warn, "the camera does not open", "not opening"),
        Camera::Failed => (Level::Warn, "the camera stopped giving pictures", "failed"),
    };
    let mut message = message.to_owned();
    if resets > 0 && camera == Camera::NotOpening {
        let times = if resets == 1 {
            "once".to_owned()
        } else {
            format!("{resets} times")
        };
        message = format!("{message}; its USB device was reset {times}");
    }
    if set_aside > 0 {
        if message.is_empty() {
            message = format!("the eyes set aside {set_aside} people's records they couldn't read");
        }
        level = Level::Warn;
    }
    Diagnostic::new(level, SOURCE, &message)
        .with("camera", state)
        .with("set_aside", set_aside)
        .with("camera_resets", resets)
}

pub struct BusOut {
    faces: Publisher,
    health: Publisher,
    ids: Ids,
    alive_at_us: u64,
    /// When the next look's picture was taken ([`BusOut::set_taken`]).
    taken_us: Option<u64>,
    reported_at_us: Option<u64>,
    mouth_diagnostics: bool,
    /// With `PAI_PRESENCE=on`: whether anyone is at the lamp.
    presence: Option<Presence>,
    /// With the recogniser: how familiar the remembered person at the lamp
    /// is (#1670), said only while visits are counted (the owner's opt-in
    /// on `seen/opt_in`, `crate::visits`).
    familiar: Option<Publisher>,
    /// With `PAI_EYES_NPU`'s `,activity`: what the person at the desk is
    /// doing, as the activity read names it (#10529).
    doing_now: Option<Publisher>,
    /// With `PAI_ACTIVITY=on` or `place` (the product's): what the person
    /// at the desk is doing.
    activity: Option<ActivityOut>,
}

/// `room/activity` and `room/stood_up`, and what they are judged from.
struct ActivityOut {
    out: Publisher,
    stood: Publisher,
    judge: Judge,
    by: ActivityBy,
    /// Where the sitting is kept across a short restart (`sitting`), and
    /// the one the run before kept, until this run's first look tries it.
    keeper: Option<Keeper>,
    kept: Option<Sitting>,
}

/// `room/presence`, and what it is judged from.
struct Presence {
    out: Publisher,
    /// `world/state`, for whether somebody is at the lamp whom only their voice showed: the body
    /// is looked for then too ([`BusOut::someone`]).
    world: Subscriber,
    /// Until when the world's word that somebody is there holds.
    somebody_until_us: u64,
    /// The body in view on `humans/bodies/tracked`, the eyes' own runs
    /// read back off the bus as any reader reads them: a sure one holds
    /// someone, and a run with none ends a pause sooner ([`Away::body_run`]).
    bodies: Subscriber,
    away: Away,
    /// Whether the last value said someone, for the journal's line.
    said_someone: bool,
}

/// Of `world/state`, whether anybody is at the lamp.
#[derive(serde::Deserialize)]
struct WhoIsHere {
    #[serde(default)]
    here: Option<pai_msgs::WorldHere>,
}

const WORLD_LASTS_US: u64 = WorldState::LASTS.as_micros() as u64;

impl BusOut {
    /// The publisher, if the environment says `on` and the bus can be used.
    /// A bus that cannot is said once and the eyes go on without. With
    /// `familiar` (the recogniser), how familiar the remembered person at the
    /// lamp is is declared too (#1670; said only while visits are counted,
    /// `crate::visits`), and with `doing_now` (`PAI_EYES_NPU`'s
    /// `,activity`), what the person at the desk is doing (#10529).
    pub fn from_environment(familiar: bool, doing_now: bool) -> Option<Self> {
        if pai_env::var(ENVIRONMENT).ok().as_deref() != Some("on") {
            return None;
        }
        let (bus, mut out) = match Bus::from_environment().and_then(|bus| {
            let out = Self::on(&bus)?;
            Ok((bus, out))
        }) {
            Ok(both) => both,
            Err(error) => {
                eprintln!("pai-eyes: nothing is published on the bus: {error}");
                return None;
            }
        };
        // Without it, or if it can't be said, the faces are published as
        // before.
        if pai_env::var(PRESENCE_ENVIRONMENT).ok().as_deref() == Some("on")
            && let Err(error) = out.say_presence(&bus)
        {
            eprintln!("pai-eyes: whether anyone is at the lamp is not said: {error}");
        }
        if familiar && let Err(error) = out.say_familiar(&bus) {
            eprintln!("pai-eyes: how familiar the person at the lamp is is not said: {error}");
        }
        if let Some(by) = activity_by(pai_env::var(ACTIVITY_ENVIRONMENT).ok().as_deref())
            && let Err(error) = out.say_activity(&bus, by)
        {
            eprintln!("pai-eyes: what the person at the desk is doing is not said: {error}");
        }
        if doing_now && let Err(error) = out.say_doing_now(&bus) {
            eprintln!("pai-eyes: what the person at the desk is doing now is not said: {error}");
        }
        // What this process says, so a trial can tell a build or a switch
        // that didn't take from a behaviour that didn't come (#1722, 20 Oct
        // 01:11: a pai-eyes without activity said nothing of it).
        eprintln!("pai-eyes: {}", out.said());
        Some(out)
    }

    /// What is said on the bus, in words for the journal: the topics, and
    /// the switched ones that aren't said with the switch that would.
    pub fn said(&self) -> String {
        let mut topics = vec![Faces::TOPIC, Diagnostic::TOPIC];
        let mut off = Vec::new();
        match self.presence {
            Some(_) => topics.push(RoomPresence::TOPIC),
            None => off.push(format!("{} ({PRESENCE_ENVIRONMENT})", RoomPresence::TOPIC)),
        }
        if self.familiar.is_some() {
            topics.push(HumanFamiliar::TOPIC);
        }
        match self.activity {
            Some(_) => topics.extend([RoomActivity::TOPIC, StoodUp::TOPIC]),
            None => off.push(format!("{} ({ACTIVITY_ENVIRONMENT})", RoomActivity::TOPIC)),
        }
        if self.doing_now.is_some() {
            topics.push(HumanDoingNow::TOPIC);
        }
        let mut line = format!("said on the bus: {}", topics.join(", "));
        if !off.is_empty() {
            line.push_str(&format!("; not said: {}", off.join(", ")));
        }
        line
    }

    pub fn on(bus: &Bus) -> io::Result<Self> {
        let mut faces = bus.publisher_declared(Faces::TOPIC, &Faces::declaration(), SOURCE)?;
        faces.expires_after(Some(LASTS));
        let health =
            bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), SOURCE)?;
        Ok(Self {
            faces,
            health,
            ids: Ids {
                mouths: speaking::from_environment(),
                follows: follows_from_environment(),
                ..Ids::default()
            },
            alive_at_us: 0,
            taken_us: None,
            reported_at_us: None,
            mouth_diagnostics: false,
            presence: None,
            familiar: None,
            activity: None,
            doing_now: None,
        })
    }

    /// Whether `room/presence` is said (`PAI_PRESENCE=on`).
    pub fn says_presence(&self) -> bool {
        self.presence.is_some()
    }

    /// The newest look's picture's mean luma (`dark::luma`), for presence:
    /// a body run on a dark picture is no look at the room (`Away::lit`).
    pub fn light(&mut self, luma: f32) {
        if let Some(presence) = self.presence.as_mut() {
            presence.away.lit(luma);
        }
    }

    /// Whether a body is looked for though nobody is at the lamp ([`crate::away::Away::asks`]).
    pub fn asks_for_the_place(&mut self, now_us: u64) -> bool {
        (self.presence.as_mut()).is_some_and(|presence| presence.away.asks(now_us))
    }

    /// Whether somebody is at the lamp at `now_us`, so that their body is looked for: by the eyes'
    /// own `room/presence`, or by the world's word, which knows them by their voice alone too. One
    /// who calls from out of the picture is found by it.
    pub fn someone(&self, now_us: u64) -> bool {
        self.presence.as_ref().is_some_and(|presence| {
            now_us < presence.somebody_until_us
                || (presence.away.now(now_us)).is_some_and(|now| now.someone)
        })
    }

    /// Also say what the person at the desk is doing, on `room/activity`,
    /// and when they stand up and leave, on `room/stood_up` (#1678).
    pub fn say_activity(&mut self, bus: &Bus, by: ActivityBy) -> io::Result<()> {
        let mut out =
            bus.publisher_declared(RoomActivity::TOPIC, &RoomActivity::declaration(), SOURCE)?;
        out.expires_after(Some(RoomActivity::LASTS));
        let stood = bus.publisher_declared(StoodUp::TOPIC, &StoodUp::declaration(), SOURCE)?;
        let (keeper, kept) = sitting::at_start(pai_ipc::monotonic_us());
        self.activity = Some(ActivityOut {
            out,
            stood,
            judge: Judge::default(),
            by,
            keeper,
            kept,
        });
        Ok(())
    }

    /// With activity on, tell the sitter from others by face: the eyes'
    /// recogniser gives the prints the judge asks for (#1678's (d)). Not
    /// with `place`, which never takes a print.
    pub fn activity_by_face(&mut self) {
        if let Some(activity) = self.activity.as_mut()
            && activity.by == ActivityBy::Face
        {
            activity.judge = Judge::with_prints();
        }
    }

    /// The print the eyes read of the face at `index` of the last look
    /// ([`Ids::printed`]), said from the next look on.
    pub fn printed(&mut self, index: usize, print: &[f32]) {
        if let Some(id) = self.id_at(index) {
            self.ids.printed(id, print);
        }
    }

    /// The print of whoever said something ([`Ids::print_of`]).
    pub fn print_of(&self, said: &who::SaidBy) -> Option<Vec<f32>> {
        self.ids.print_of(said)
    }

    /// Whoever may be saying what is heard now, to be printed as they do ([`Ids::may_speak`]).
    pub fn may_speak(&self, heights: &[f32]) -> Option<usize> {
        self.ids.may_speak(heights)
    }

    /// The near faces gone since this was last asked, for the journal ([`Ids::gone`]).
    pub fn gone(&mut self) -> Vec<String> {
        self.ids.gone()
    }

    /// The face of the last look to print next, if one is due ([`Ids::unprinted`]).
    pub fn unprinted(&self, heights: &[f32]) -> Option<usize> {
        self.ids.unprinted(heights)
    }

    /// Somebody asked to be forgotten: the prints of who was here go, whose
    /// ever they are, for they have no name to tell them by.
    pub fn forget_who_was_here(&mut self) {
        self.ids.forget_prints();
    }

    /// The camera closed (not permitted, failed, or reopening): the
    /// sitter's prints go with it, and those of who was here.
    pub fn forget_prints(&mut self) {
        self.ids.forget_prints();
        if let Some(activity) = self.activity.as_mut() {
            activity.judge.forget_prints();
        }
    }

    /// Whether the judge would want a print now, asking nothing.
    pub fn activity_print_wanted(&self, now_us: u64) -> bool {
        self.activity
            .as_ref()
            .is_some_and(|activity| activity.judge.print_wanted(now_us))
    }

    /// Which face of the last look the judge wants printed, if any.
    pub fn activity_wants_print(&mut self, now_us: u64) -> Option<usize> {
        self.activity.as_mut()?.judge.wants_print(now_us)
    }

    /// The print asked for, or none if it could not be taken: in memory
    /// only, and the journal says what it decided, a number only.
    pub fn activity_printed(&mut self, now_us: u64, print: Option<&[f32]>) {
        if let Some(activity) = self.activity.as_mut()
            && let Some(line) = activity.judge.printed(now_us, print)
        {
            eprintln!("pai-eyes: {line}");
        }
    }

    /// Also say whether anyone is at the lamp, on `room/presence`, from the
    /// faces of each look (#1677) and the body in view.
    pub fn say_presence(&mut self, bus: &Bus) -> io::Result<()> {
        let mut out =
            bus.publisher_declared(RoomPresence::TOPIC, &RoomPresence::declaration(), SOURCE)?;
        out.expires_after(Some(RoomPresence::LASTS));
        let world = bus.subscribe_typed(WorldState::TOPIC, "eyes_presence", WorldState::TYPE)?;
        let bodies = bus.subscribe_typed(Bodies::TOPIC, "eyes_presence", Bodies::TYPE)?;
        self.presence = Some(Presence {
            out,
            world,
            somebody_until_us: 0,
            bodies,
            away: Away::default(),
            said_someone: false,
        });
        Ok(())
    }

    /// Also say how familiar the remembered person at the lamp is, on
    /// `humans/familiar` (#1670).
    pub fn say_familiar(&mut self, bus: &Bus) -> io::Result<()> {
        let mut out =
            bus.publisher_declared(HumanFamiliar::TOPIC, &HumanFamiliar::declaration(), SOURCE)?;
        out.expires_after(Some(HumanFamiliar::LASTS));
        self.familiar = Some(out);
        Ok(())
    }

    /// At each recognition: how familiar the remembered person at the lamp
    /// is, or `None` for nobody near, someone not remembered or not
    /// recognised. Nothing without [`Self::say_familiar`].
    pub fn familiar(&mut self, level: Option<FamiliarLevel>, now_us: u64) {
        if let Some(out) = self.familiar.as_mut() {
            let _ = out.publish_json(now_us, &HumanFamiliar { level });
        }
    }

    /// Also say what the person at the desk is doing, as the activity read
    /// names it, on `humans/doing_now` (#10529).
    pub fn say_doing_now(&mut self, bus: &Bus) -> io::Result<()> {
        let mut out =
            bus.publisher_declared(HumanDoingNow::TOPIC, &HumanDoingNow::declaration(), SOURCE)?;
        out.expires_after(Some(HumanDoingNow::LASTS));
        self.doing_now = Some(out);
        Ok(())
    }

    /// Whether `humans/doing_now` is said.
    pub fn says_doing_now(&self) -> bool {
        self.doing_now.is_some()
    }

    /// At each activity read: what the person at the desk is doing, a kind
    /// and a confidence only. Nothing without [`Self::say_doing_now`].
    pub fn doing_now(&mut self, read: HumanDoingNow, now_us: u64) {
        if let Some(out) = self.doing_now.as_mut() {
            let _ = out.publish_json(now_us, &read);
        }
    }

    /// Gaze can follow an answer only when this bus reads speaking faces.
    pub fn reads_speaking(&self) -> bool {
        self.ids.mouths.is_some()
    }

    /// Diagnostics observe an already enabled judge; they never enable inference
    /// or speaking publication. The existing nonblocking log relay owns output.
    pub fn enable_mouth_diagnostics(&mut self) -> Result<(), &'static str> {
        if !self.reads_speaking() {
            return Err("--mouth-diagnostics needs PAI_EYES_SPEAKING=on");
        }
        self.mouth_diagnostics = true;
        Ok(())
    }

    /// The frame's pixels this look's mouths were meshed from, per
    /// detector pixel (`speaking::Mouths::set_mesh_scale`).
    pub fn set_mesh_scale(&mut self, scale: f32) {
        if let Some(mouths) = self.ids.mouths.as_mut() {
            mouths.set_mesh_scale(scale);
        }
    }

    /// Whether the lamp's head was moving at this look, `None` unknown, and
    /// how old its frame was (`speaking::Mouths::set_head_moved`).
    pub fn set_head_moved(&mut self, moved: Option<bool>, frame_age_ms: u64) {
        if let Some(mouths) = self.ids.mouths.as_mut() {
            mouths.set_head_moved(moved, frame_age_ms);
        }
    }

    /// Where the camera pointed when the next look's picture was taken,
    /// `None` unknown ([`Ids::aim`]).
    pub fn set_aim(&mut self, aim: Option<[f64; 2]>) {
        self.ids.aim = aim;
    }

    /// `PAI_EYES_SPEAKING_ASD`: Light-ASD's verdicts for the speaking read
    /// (`speaking::Mouths::set_asd`).
    pub fn set_asd(&mut self, verdicts: std::sync::Arc<crate::asd::Verdicts>) {
        if let Some(mouths) = self.ids.mouths.as_mut() {
            mouths.set_asd(verdicts);
        }
    }

    /// The last look's faces near enough to be someone at the lamp
    /// ([`crate::who::NEAR_ENOUGH`] tall), each with its passing id and its
    /// box as shares of the frame (xmin, ymin, xmax, ymax): the faces
    /// Light-ASD crops (`crate::asd`).
    pub fn near_faces(&self) -> Vec<(u32, [f32; 4])> {
        self.ids
            .last
            .iter()
            .filter_map(|id| self.ids.seen.iter().find(|(seen, _, _)| seen == id))
            .filter(|(_, edges, _)| edges[3] - edges[1] >= crate::who::NEAR_ENOUGH)
            .map(|(id, edges, _)| (*id, *edges))
            .collect()
    }

    /// What the eyes' own ears heard as this look was taken
    /// (`speaking::Mouths::set_heard`).
    pub fn set_heard(&mut self, heard: crate::own_speech::Heard) {
        if let Some(mouths) = self.ids.mouths.as_mut() {
            mouths.set_heard(heard);
        }
    }

    /// Gazes read since the last look, for the next look's `looking`
    /// ([`Ids::gazed`]).
    pub fn gazed(&mut self, reads: &[gaze::Read]) {
        self.ids.gazed(reads);
    }

    /// When the next look's picture was taken, on the clock `saw`'s `now_us`
    /// is on (`photo::frame_us`: zero is not known): the faces are said with
    /// how old it is (`FacesAged`, contract 0.125).
    pub fn set_taken(&mut self, frame_us: u64) {
        self.taken_us = (frame_us > 0).then_some(frame_us);
    }

    /// One look: what the detector found in it.
    pub fn saw(
        &mut self,
        found: &[faces::Face],
        opens: &[Option<f32>],
        filled: (usize, usize),
        now_us: u64,
    ) {
        let mut diagnostic = None;
        let seen = message_observed(
            found,
            opens,
            filled,
            &mut self.ids,
            now_us,
            self.mouth_diagnostics.then_some(&mut diagnostic),
        );
        self.alive_at_us = now_us;
        // Taken, not kept: a look that says no time of its own has none.
        let age_ms = (self.taken_us.take())
            .and_then(|taken| now_us.checked_sub(taken))
            .and_then(|age| u32::try_from(age / 1_000).ok());
        let again = (self.ids.tells_again().into_iter())
            .map(|(id, was)| (format!("f{id}"), format!("f{was}")))
            .collect();
        let unlike = (self.ids.tells_unlike().into_iter())
            .map(|(id, others)| {
                let others = others.iter().map(|other| format!("f{other}")).collect();
                (format!("f{id}"), others)
            })
            .collect();
        let seen = FacesAged {
            faces: seen,
            age_ms,
            again,
            unlike,
        };
        let _ = self.faces.publish_json(now_us, &seen);
        if let Some(presence) = self.presence.as_mut() {
            // The faces published (a box with some size in the picture),
            // each judged sure or near by the detector's own height, not
            // the height cut by the picture's edge: a face at the desk cut
            // by the top or bottom scores lower (0.61 seen) and is still
            // near. The journal's height is the published, clamped one, as
            // `humans/faces/tracked` says it.
            let picture_tall = filled.1.max(1) as f32;
            let tallest = found
                .iter()
                .zip(&self.ids.last)
                .filter_map(|(face, &id)| self.ids.matched(id).then_some(face))
                .map(|face| (face, edges(face, filled)))
                .filter(|(_, edge)| edge[0] < edge[2] && edge[1] < edge[3])
                .filter(|(face, _)| {
                    crate::away::face_counts(face.score, face.height / picture_tall)
                })
                .map(|(_, edge)| edge[3] - edge[1])
                .max_by(f32::total_cmp);
            presence.away.looked(now_us, tallest);
        }
        if let Some(activity) = self.activity.as_mut() {
            let looks = Look::all(found, filled);
            // This run's first look: the sitting kept from before the
            // restart, taken back only if it finds the sitter (`sitting`).
            if let Some(kept) = activity.kept.take() {
                let taken = activity.judge.take_back(now_us, kept, &looks);
                eprintln!(
                    "pai-eyes: the sitting kept from before the restart {}",
                    if taken {
                        "taken back: the sitter is at their place"
                    } else {
                        "let go: no sitter at their place within its gap"
                    }
                );
            }
            activity.judge.looked(now_us, &looks);
        }
        if let Some(diagnostic) = diagnostic
            && let Ok(line) = serde_json::to_string(&diagnostic)
        {
            eprintln!("pai-eyes: mouth diagnostic {line}");
        }
    }

    /// The passing id the last look gave the face at `index` of what the
    /// detector found, only while speaking is judged: the eyes' `known-face`
    /// file names it beside the known person's name, so the voice can tell
    /// whether the face seen speaking is theirs.
    pub fn speaking_id(&self, index: usize) -> Option<String> {
        self.ids.mouths.as_ref()?;
        self.ids.last.get(index).map(|id| format!("f{id}"))
    }

    /// The last look's faces as said on `humans/faces/tracked`, and how
    /// many of them read speaking `yes` (none unless speaking is judged):
    /// the activity read's call cue (#10529).
    pub fn said_speaking(&self) -> (usize, usize) {
        self.ids.said
    }

    /// A new track needs another picture, including beside an established face.
    pub fn confirming(&self) -> bool {
        self.ids.last.iter().any(|&id| !self.ids.matched(id))
    }

    /// The passing id the last look gave the face at `index`.
    pub fn id_at(&self, index: usize) -> Option<u32> {
        self.ids.id_at(index)
    }

    /// Whether the face `id` (`f3`) is in the last look.
    pub fn in_view(&self, id: &str) -> bool {
        id.strip_prefix('f')
            .and_then(|number| number.parse().ok())
            .is_some_and(|number| self.ids.index_of(number).is_some())
    }

    /// With activity on, whether the sitter check says the sitter is not
    /// standing up (`activity::Judge::not_standing_up`); without it, false.
    pub fn activity_not_standing_up(&self) -> bool {
        self.activity
            .as_ref()
            .is_some_and(|activity| activity.judge.not_standing_up())
    }

    /// The passing id the face `id` (`f3`) follows ([`Ids::followed`]), only
    /// while speaking is judged, as [`Self::speaking_id`].
    pub fn followed_id(&self, id: &str) -> Option<String> {
        self.ids.mouths.as_ref()?;
        let number = id.strip_prefix('f')?.parse().ok()?;
        self.ids.followed(number).map(|old| format!("f{old}"))
    }

    /// Call from the loop whether or not the camera is open: with it closed
    /// nothing is published, and this is what says the eyes are still there.
    /// With `PAI_PRESENCE=on`, whether anyone is at the lamp is said from
    /// here, once a second while the eyes look.
    pub fn tick(&mut self, now_us: u64) {
        if now_us.saturating_sub(self.alive_at_us) >= 1_000_000 {
            self.alive_at_us = now_us;
            let _ = self.faces.alive();
        }
        if let Some(presence) = self.presence.as_mut() {
            while let Ok(Some(message)) = presence.world.recv(Duration::ZERO) {
                let here = message.parse::<WhoIsHere>().ok().and_then(|now| now.here);
                presence.somebody_until_us = match here.is_some_and(|here| here.someone) {
                    true => message.header.at_us.saturating_add(WORLD_LASTS_US),
                    false => 0,
                };
            }
            // Each body run, when it was said: a sure body holds someone a
            // face showed and begins nobody; a run with none is the
            // body looked for and nobody found (`Away::body_run`).
            while let Ok(Some(line)) = presence.bodies.recv(Duration::ZERO) {
                if let Ok(said) = line.parse::<Bodies>() {
                    let sure = said.bodies.iter().any(crate::bodies::sure);
                    let at_us = line.header.at_us.min(now_us);
                    presence.away.place_run(at_us, !said.bodies.is_empty());
                    presence.away.body_run(at_us, sure);
                }
            }
            let before = presence.said_someone;
            if let Some(now) = presence.away.say(now_us) {
                if now.someone && !before {
                    eprintln!("pai-eyes: someone at the lamp ({})", presence.away.cause());
                }
                if !now.someone && before {
                    eprintln!(
                        "pai-eyes: nobody at the lamp ({})",
                        presence.away.left(now_us)
                    );
                }
                presence.said_someone = now.someone;
                let _ = presence.out.publish_json(now_us, &now);
            }
        }
        if let Some(activity) = self.activity.as_mut() {
            if let Some(now) = activity.judge.say(now_us) {
                let _ = activity.out.publish_json(now_us, &now);
            }
            // A kept sitting the camera stayed closed past: let go, and its
            // file removed below.
            if activity
                .kept
                .is_some_and(|kept| now_us.saturating_sub(kept.last_face_us) > sitting::GAP_US)
            {
                activity.kept = None;
                eprintln!(
                    "pai-eyes: the sitting kept from before the restart let go: no look within its gap"
                );
            }
            // Not before the first look has tried the kept sitting, so a
            // restart before it does not lose the file.
            if activity.kept.is_none()
                && let Some(keeper) = activity.keeper.as_mut()
            {
                keeper.keep(activity.judge.sitting(now_us), now_us);
            }
            if let Some(up) = activity.judge.stood_up(now_us) {
                let _ = activity.stood.publish_json(now_us, &up);
            }
            // Numbers only, so a scripted sitting can set the lines (#1678).
            if let Some(line) = activity.judge.journal(now_us) {
                eprintln!("pai-eyes: {line}");
            }
            if let Some(line) = activity.judge.lost_journal() {
                eprintln!("pai-eyes: {line}");
            }
        }
    }

    /// Say how the eyes are. Call from the loop on every turn, whatever
    /// the camera is doing: it is said a little more often than once a
    /// second, as the topic promises, and no more.
    pub fn report(&mut self, camera: Camera, set_aside: usize, resets: u32, now_us: u64) {
        if self
            .reported_at_us
            .is_some_and(|at| now_us.saturating_sub(at) < 950_000)
        {
            return;
        }
        self.reported_at_us = Some(now_us);
        let _ = self
            .health
            .publish_json(now_us, &health(camera, set_aside, resets));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A face of this box in a 640 by 480 picture, its nose `nose` eye
    /// distances to the right of the point between its eyes.
    fn face(x: f32, y: f32, width: f32, height: f32, nose: f32) -> faces::Face {
        let (left, right) = (x + width * 0.3, x + width * 0.7);
        let eyes_y = y + height * 0.4;
        let middle = (left + right) / 2.0;
        faces::Face {
            score: 0.93,
            x,
            y,
            width,
            height,
            marks: [
                (left, eyes_y),
                (right, eyes_y),
                (middle + nose * (right - left), eyes_y + height * 0.2),
                (left, y + height * 0.8),
                (right, y + height * 0.8),
            ],
        }
    }
    const PICTURE: (usize, usize) = (640, 480);

    #[test]
    fn one_face_is_alone_only_when_no_other_face_is_near() {
        let height = PICTURE.1 as f32;
        let near = face(240.0, 120.0, 160.0, 200.0, 0.0);
        let other_near = face(40.0, 100.0, 120.0, 150.0, 0.0);
        // 0.10 of 480 is 48 px tall: one under it is not someone at the lamp.
        let far = face(500.0, 40.0, 30.0, 40.0, 0.0);
        assert_eq!(alone_near(&[near], &[7], height), Some(7));
        assert_eq!(alone_near(&[near, far], &[7, 8], height), Some(7));
        assert_eq!(alone_near(&[near, other_near], &[7, 8], height), None);
        assert_eq!(alone_near(&[far], &[8], height), None);
        assert_eq!(alone_near(&[], &[], height), None);
    }

    #[test]
    fn only_matches_reach_the_bus_even_when_the_detector_changes_order() {
        let mut ids = Ids::default();
        let a = face(50.0, 100.0, 100.0, 160.0, 0.0);
        let b = face(350.0, 100.0, 100.0, 160.0, 0.0);
        let mut look = |at, found: &[faces::Face]| {
            let said = message(found, &[], PICTURE, &mut ids, at);
            said.check().unwrap();
            said.faces.into_iter().map(|f| f.id).collect::<Vec<_>>()
        };
        assert!(look(0, &[a]).is_empty());
        assert_eq!(look(80_000, &[b, a]), ["f1"]);
        assert_eq!(look(160_000, &[a, b]), ["f1", "f2"]);
        assert_eq!(look(240_000, &[b]), ["f2"]);
        assert!(look(2_000_000, &[a]).is_empty());
        assert!(look(2_080_000, &[b]).is_empty());
        assert_eq!(look(2_160_000, &[b]), ["f4"]);
    }

    // Geometry tests start with an established track.
    fn tracked(
        found: &[faces::Face],
        opens: &[Option<f32>],
        filled: (usize, usize),
        ids: &mut Ids,
        at: u64,
    ) -> Faces {
        message(found, opens, filled, ids, at);
        message(found, opens, filled, ids, at + 1)
    }

    #[test]
    fn a_face_becomes_a_box_in_fractions_with_an_angle_and_whether_it_faces_the_lamp() {
        let mut ids = Ids::default();
        let seen = tracked(
            &[
                face(240.0, 120.0, 160.0, 200.0, 0.0),
                face(40.0, 100.0, 120.0, 150.0, 0.95),
            ],
            &[],
            PICTURE,
            &mut ids,
            0,
        );
        seen.check().unwrap();
        let [straight, at_the_edge] = &seen.faces[..] else {
            panic!("two faces")
        };
        assert_eq!(straight.id, "f1");
        assert!((straight.xmin - 0.375).abs() < 1e-4 && (straight.xmax - 0.625).abs() < 1e-4);
        assert!((straight.ymin - 0.25).abs() < 1e-4 && (straight.ymax - 0.6667).abs() < 1e-3);
        assert!((straight.confidence - 0.93).abs() < 1e-6);
        assert!(straight.yaw.unwrap().abs() < 0.02);
        assert_eq!(straight.facing, Some(true));
        // Nose nearly at one eye: turned well away, to the picture's right.
        // At the edge of the picture the lens shows that much turn on a
        // face looking straight at the lamp, and it still counts as facing.
        assert_eq!(at_the_edge.id, "f2");
        assert!(at_the_edge.yaw.unwrap() > 1.0, "{:?}", at_the_edge.yaw);
        assert_eq!(at_the_edge.facing, Some(true));
        // The same turn in the middle of the picture is a face turned away,
        // and the other way round it has the other sign.
        let turned = |nose| {
            tracked(
                &[face(260.0, 100.0, 120.0, 150.0, nose)],
                &[],
                PICTURE,
                &mut Ids::default(),
                0,
            )
        };
        assert_eq!(turned(0.95).faces[0].facing, Some(false));
        assert!(turned(0.95).faces[0].yaw.unwrap() > 1.0);
        assert!(turned(-0.95).faces[0].yaw.unwrap() < -1.0);
        assert_eq!(turned(-0.95).faces[0].facing, Some(false));
    }

    /// The face's gazes, voted over its last moment, are its `looking`; no
    /// gaze read is no `looking`, and a new track starts again.
    #[test]
    fn a_tracked_face_says_where_its_eyes_look_from_its_vote() {
        let mut ids = Ids::default();
        let one = [face(240.0, 120.0, 160.0, 200.0, 0.0)];
        let id = tracked(&one, &[], PICTURE, &mut ids, 0).faces[0].id.clone();
        let number: u32 = id[1..].parse().unwrap();
        // The worker's gaze of each look arrives by the next.
        let look = |ids: &mut Ids, gaze: Option<(f32, u64)>, at: u64| {
            if let Some((angle_deg, at_us)) = gaze {
                ids.gazed(&[gaze::Read {
                    id: number,
                    at_us,
                    angle_deg,
                }]);
            }
            message(&one, &[], PICTURE, ids, at).faces[0].looking
        };
        // One gaze is too few; two at 4 and 6 degrees: looking.
        assert_eq!(look(&mut ids, Some((4.0, 0)), 250_000), None);
        assert_eq!(look(&mut ids, Some((6.0, 250_000)), 500_000), Some(true));
        // A look whose gaze wasn't read keeps the vote of the moment.
        assert_eq!(look(&mut ids, None, 750_000), Some(true));
        // Turned away for most of the moment: away.
        for at in [750_000, 1_000_000, 1_250_000] {
            look(&mut ids, Some((30.0, at)), at + 250_000);
        }
        assert_eq!(
            look(&mut ids, Some((28.0, 1_500_000)), 1_750_000),
            Some(false)
        );
        // Under the line at 16 degrees (14, 14 and 13): looking again.
        for at in [2_600_000, 2_850_000] {
            look(&mut ids, Some((14.0, at)), at + 250_000);
        }
        assert_eq!(
            look(&mut ids, Some((13.0, 3_100_000)), 3_350_000),
            Some(true)
        );
        // No gaze for a second: no `looking`.
        assert_eq!(look(&mut ids, None, 4_500_000), None);
        // A look without the face: its gazes go with its track.
        message(&[], &[], PICTURE, &mut ids, 4_600_000);
        assert!(ids.gaze.looking(number, 4_600_000).is_none());
        assert_eq!(
            tracked(&one, &[], PICTURE, &mut ids, 9_000_000).faces[0].looking,
            None
        );
    }

    #[test]
    fn tracked_faces_omit_pitch_and_eye_direction() {
        let faces = [
            face(240.0, 120.0, 160.0, 200.0, 0.0),
            face(40.0, 100.0, 120.0, 150.0, 0.0),
            face(300.0, 200.0, 40.0, 50.0, 0.0),
        ];
        let seen = tracked(&faces, &[], PICTURE, &mut Ids::default(), 100);
        assert_eq!(seen.faces.len(), faces.len());
        assert!(
            seen.faces
                .iter()
                .all(|f| (f.pitch, f.looking) == (None, None))
        );
    }

    #[test]
    fn a_face_too_small_or_cut_off_has_no_angle_and_no_judgement() {
        let mut ids = Ids::default();
        // 40 of 640 across is under the least width that can be measured.
        let small = tracked(
            &[face(300.0, 200.0, 40.0, 50.0, 0.0)],
            &[],
            PICTURE,
            &mut ids,
            0,
        );
        assert_eq!((small.faces[0].yaw, small.faces[0].facing), (None, None));
        // An eye outside the picture was guessed, not seen.
        let cut = tracked(
            &[face(-60.0, 100.0, 160.0, 200.0, 0.0)],
            &[],
            PICTURE,
            &mut ids,
            0,
        );
        assert_eq!((cut.faces[0].yaw, cut.faces[0].facing), (None, None));
        assert_eq!(cut.faces[0].xmin, 0.0);
        cut.check().unwrap();
        // A box wholly outside has no size and is left out; none is a list of none.
        let outside = tracked(
            &[face(700.0, 100.0, 100.0, 100.0, 0.0)],
            &[],
            PICTURE,
            &mut ids,
            0,
        );
        assert!(outside.faces.is_empty());
        assert!(tracked(&[], &[], PICTURE, &mut ids, 0).faces.is_empty());
    }

    #[test]
    fn a_face_keeps_its_id_while_it_stays_and_a_new_one_gets_a_new_id() {
        let mut ids = Ids::default();
        let at = |x: f32| [x, 0.2, x + 0.2, 0.6];
        assert_eq!(ids.of(&[at(0.1)], 0), [1]);
        // It moved a little; another arrived.
        assert_eq!(ids.of(&[at(0.6), at(0.13)], 300_000), [2, 1]);
        // One look without the first, then it is back where it was.
        assert_eq!(ids.of(&[at(0.6)], 600_000), [2]);
        assert_eq!(ids.of(&[at(0.6), at(0.15)], 900_000), [2, 1]);
        // Gone for longer than a moment: whoever is there now is new, and
        // an id is never given again.
        assert_eq!(ids.of(&[at(0.15)], 3_000_000), [3]);
        // Two boxes on one old face: only one of them is that face.
        assert_eq!(ids.of(&[at(0.15), at(0.16)], 3_100_000), [3, 4]);
    }

    /// The lamp turns its head past two people sitting still: the picture
    /// moves by a fifth, and each keeps their id, also one missed for a look
    /// in the turn. Told no aim, both are new faces.
    #[test]
    fn a_turn_of_the_head_makes_nobody_new() {
        let at = |x: f32| [x, 0.2, x + 0.1, 0.4];
        // 304 counts of base yaw: 0.2 of the picture's width.
        let yaw = 304.0 * std::f64::consts::TAU / 4_096.0;
        let level = || Ids {
            aim: Some([0.0, 0.0]),
            ..Ids::default()
        };
        let mut ids = level();
        assert_eq!(ids.of(&[at(0.3), at(0.7)], 0), [1, 2]);
        ids.aim = Some([yaw / 2.0, 0.0]);
        assert_eq!(ids.of(&[at(0.6)], 250_000), [2]);
        ids.aim = Some([yaw, 0.0]);
        assert_eq!(ids.of(&[at(0.1), at(0.5)], 500_000), [1, 2]);
        // Somebody who comes to where one of them was is still new.
        assert_eq!(ids.of(&[at(0.1), at(0.3), at(0.5)], 750_000), [1, 3, 2]);
        // The head tilts down by a quarter of the picture's height: up they go.
        let down = 277.5 * std::f64::consts::TAU / 4_096.0;
        let mut ids = level();
        assert_eq!(ids.of(&[[0.4, 0.5, 0.5, 0.7]], 0), [1]);
        ids.aim = Some([0.0, down]);
        assert_eq!(ids.of(&[[0.4, 0.25, 0.5, 0.45]], 250_000), [1]);
        // No aim said at one of the two looks: by the picture alone.
        let mut ids = level();
        assert_eq!(ids.of(&[at(0.3)], 0), [1]);
        assert_eq!(ids.of(&[at(0.1)], 250_000), [2]);
        ids.aim = Some([yaw, 0.0]);
        assert_eq!(ids.of(&[at(0.1)], 500_000), [2]);
    }

    /// The journal's one line for each near face, once it is gone: how often it was printed, against how many it could be held,
    /// how alike it was at best, and whether that was told. No name in it, and none for a face too far off for a print.
    #[test]
    fn a_near_face_that_has_gone_says_what_came_of_comparing_it() {
        let at = |x: f32| [x, 0.2, x + 0.1, 0.4];
        let far = [0.9, 0.2, 0.93, 0.25];
        let mut ids = Ids::default();
        ids.of(&[at(0.1), far], 0);
        ids.printed(1, &print_of(1));
        ids.of(&[at(0.1), far], 1_000_000);
        assert_eq!(ids.gone(), Vec::<String>::new());
        // Somebody else, a little like them, and printed twice; then the first again; then one nobody got a print of.
        ids.of(&[at(0.1)], 4_000_000);
        assert_eq!(
            ids.gone(),
            [
                "f1 is gone: near for 1000 ms, prints 1, held against 0, nobody to be like, told nothing"
            ]
        );
        ids.printed(3, &print_of(2));
        ids.printed(3, &print_of(2));
        ids.of(&[at(0.1)], 7_000_000);
        ids.printed(4, &print_of(1));
        ids.of(&[at(0.1)], 7_250_000);
        assert_eq!(ids.tells_again(), [(4, 1)]);
        // A look alone: known by its print, and gone before anybody could be told.
        ids.of(&[at(0.1)], 10_000_000);
        ids.of(&[at(0.1)], 13_000_000);
        ids.printed(6, &print_of(1));
        ids.of(&[], 16_000_000);
        assert_eq!(ids.tells_again(), []);
        assert_eq!(
            ids.gone(),
            [
                "f3 is gone: near for 0 ms, prints 2, held against 1, most alike 0.36, told nothing",
                "f4 is gone: near for 250 ms, prints 1, held against 2, most alike 1.00, told here before",
                "f5 is gone: near for 0 ms, prints 0, held against 0, nobody to be like, told nothing",
                "f6 is gone: near for 0 ms, prints 1, held against 2, most alike 1.00, told nothing",
            ]
        );
        assert_eq!(ids.gone(), Vec::<String>::new(), "each once");
    }

    /// Plainly somebody else is an answer, and no silence.
    #[test]
    fn a_face_told_to_be_somebody_else_says_so_once_it_is_gone() {
        let at = |x: f32| [x, 0.2, x + 0.1, 0.4];
        let plainly = |whose: usize| {
            let mut print = vec![0.0; 128];
            print[whose] = 1.0;
            print
        };
        let mut ids = Ids::default();
        for (id, from_us) in [(1, 0), (2, 4_000_000)] {
            for look in 0..3 {
                assert_eq!(ids.of(&[at(0.1)], from_us + look * 250_000), [id]);
                ids.printed(id, &plainly(id as usize));
            }
            ids.of(&[at(0.1)], from_us + 750_000);
            assert_eq!(ids.tells_unlike().len(), usize::from(id == 2));
        }
        ids.of(&[], 8_000_000);
        let told: Vec<String> = ids.gone();
        assert!(
            told[0].ends_with("nobody to be like, told nothing"),
            "{told:?}"
        );
        assert!(
            told[1].ends_with("most alike 0.00, told somebody else"),
            "{told:?}"
        );
    }

    /// #4885: a face lost for one look and back with too little overlap to
    /// keep its id gets a new one that follows the old, only with the switch.
    #[test]
    fn a_face_back_on_a_new_id_follows_the_one_lost_beside_it() {
        let at = |x: f32| [x, 0.2, x + 0.2, 0.6];
        let mut ids = Ids {
            follows: true,
            ..Ids::default()
        };
        assert_eq!(ids.of(&[at(0.1)], 0), [1]);
        assert_eq!(ids.of(&[], 100_000), Vec::<u32>::new());
        // Back 0.15 across: overlap 0.14 of the union, under 0.2.
        assert_eq!(ids.of(&[at(0.25)], 200_000), [2]);
        assert_eq!(ids.followed(2), Some(1));
        assert_eq!(ids.followed(1), None);
        // It stays followed while it is in view.
        assert_eq!(ids.of(&[at(0.26)], 300_000), [2]);
        assert_eq!(ids.followed(2), Some(1));
        // With the switch off, the same looks follow nothing.
        let mut off = Ids::default();
        off.of(&[at(0.1)], 0);
        off.of(&[], 100_000);
        assert_eq!(off.of(&[at(0.25)], 200_000), [2]);
        assert_eq!(off.followed(2), None);
    }

    const SEAT: [f32; 4] = [0.1, 0.2, 0.3, 0.5];

    fn sitter(axis: usize) -> Vec<f32> {
        let mut print = vec![0.0; who::PRINT];
        print[axis] = 1.0;
        print
    }

    fn occupied() -> Ids {
        let mut ids = Ids {
            follows: true,
            ..Ids::default()
        };
        for t in [0, 1] {
            assert_eq!(ids.of(&[SEAT], t), [1]);
            ids.printed_at(0, &sitter(1));
        }
        ids
    }

    #[test]
    fn another_sitter_after_a_missing_look_gets_both_reads_and_the_first_can_return() {
        let mut ids = occupied();
        ids.of(&[], 2);
        for t in [3, 4] {
            assert_eq!(ids.of(&[SEAT], t), [1]);
            ids.printed_at(0, &sitter(2));
        }
        assert_eq!(ids.of(&[SEAT], 5), [2]);
        assert_eq!(ids.followed(2), None);
        assert_eq!(ids.tells_unlike(), [(2, vec![1])]);
        let said = |face: &str| who::SaidBy {
            face: face.into(),
            from_us: 3,
            to_us: 4,
        };
        assert_eq!(ids.print_of(&said("f2")), Some(sitter(2)));
        // The line may still carry the id published before the split.
        assert_eq!(ids.print_of(&said("f1")), Some(sitter(2)));
        // A line across the change under that id contains two people.
        assert_eq!(
            ids.print_of(&who::SaidBy {
                from_us: 1,
                ..said("f1")
            }),
            None
        );
        assert_eq!(
            ids.print_of(&who::SaidBy {
                from_us: 0,
                to_us: 1,
                ..said("f1")
            }),
            Some(sitter(1))
        );
        assert_eq!(
            ids.print_of(&who::SaidBy {
                from_us: 0,
                to_us: 1,
                ..said("f2")
            }),
            None
        );
        assert_eq!(ids.read.len(), 4);
        ids.of(&[], 6);
        for t in [7, 8] {
            ids.of(&[SEAT], t);
            ids.printed_at(0, &sitter(1));
        }
        assert_eq!(ids.of(&[SEAT], 9), [3]);
        assert_eq!(ids.tells_again(), [(3, 1)]);
        assert_eq!(ids.tells_unlike(), [(3, vec![2])]);
        assert_eq!(ids.print_of(&said("f1")), Some(sitter(2)));
        assert_eq!(ids.print_of(&said("f3")), None);
        ids.forget_prints();
        assert_eq!(ids.print_of(&said("f1")), None);
        assert_eq!(ids.print_of(&said("f2")), None);
    }

    fn after_split() -> Ids {
        let mut ids = occupied();
        ids.of(&[], 2);
        for t in [3, 4] {
            ids.of(&[SEAT], t);
            ids.printed_at(0, &sitter(2));
        }
        assert_eq!(ids.of(&[SEAT], 5), [2]);
        ids
    }

    #[test]
    fn only_a_pair_that_recognises_the_original_sitter_can_correct_a_split_in_view() {
        let mut ids = after_split();
        // One wrong print (read twice in the same picture) cannot undo the split.
        ids.printed_at(0, &sitter(1));
        ids.printed_at(0, &sitter(1));
        assert_eq!(ids.of(&[SEAT], 6), [2]);
        // A different pair that doesn't recognise the old sitter cannot either.
        for t in [7, 8] {
            ids.of(&[SEAT], t);
            ids.printed_at(0, &sitter(3));
            assert_eq!(ids.id_at(0), Some(2));
        }
        for t in [9, 10] {
            assert_eq!(ids.of(&[SEAT], t), [2]);
            ids.printed_at(0, &sitter(1));
        }
        assert_eq!(ids.of(&[SEAT], 11), [3]);
        assert_eq!(ids.tells_again(), [(3, 1)]);
        assert_eq!(ids.tells_unlike(), [(3, vec![2])]);
        // Only the two clear looks and the original pair belong to the old sitter.
        let restored = ids.prints.iter().find(|here| here.id == 3).unwrap();
        assert_eq!(restored.times, 4);
        assert_eq!(one_long(&restored.print), sitter(1));
        let line = |face: &str| who::SaidBy {
            face: face.into(),
            from_us: 9,
            to_us: 10,
        };
        for face in ["f2", "f3"] {
            assert_eq!(ids.print_of(&line(face)), Some(sitter(1)));
        }
        assert_eq!(ids.print_of(&line("f1")), None);
    }

    #[test]
    fn a_borderline_look_can_be_either_half_of_the_pair_that_corrects_a_split() {
        let mut profile = sitter(1);
        profile[2] = (who::HOLD_LIKENESS + who::SAME_PERSON) / 2.0;
        profile[1] = (1.0 - profile[2].powi(2)).sqrt();
        let clear = sitter(1);
        for (a, b) in [(&profile, &clear), (&clear, &profile)] {
            let mut ids = after_split();
            ids.printed_at(0, a);
            assert_eq!(ids.of(&[SEAT], 6), [2]);
            ids.printed_at(0, b);
            assert_eq!(ids.of(&[SEAT], 7), [3]);
            assert_eq!(ids.tells_again(), [(3, 1)]);
        }
    }

    #[test]
    fn forgetting_or_losing_the_earlier_print_ends_the_possible_correction() {
        for forget in [false, true] {
            let mut ids = after_split();
            ids.printed_at(0, &sitter(1));
            if forget {
                ids.forget_prints();
            } else {
                ids.prints.retain(|here| here.id != 1);
            }
            for t in [6, 7] {
                ids.of(&[SEAT], t);
                ids.printed_at(0, &sitter(1));
                assert_eq!(ids.id_at(0), Some(2));
            }
            assert!(ids.tells_again().is_empty());
        }
    }

    #[test]
    fn a_print_that_only_holds_a_continuous_track_cannot_confirm_a_return() {
        // A profile between the hold and recognition bars, followed by
        // a clearer view of the newcomer. Their combined print is unlike.
        let mut profile = sitter(2);
        profile[1] = (who::HOLD_LIKENESS + who::SAME_PERSON) / 2.0;
        profile[2] = (1.0 - profile[1].powi(2)).sqrt();
        for (missing, second, expected) in [(false, 2, 1), (true, 1, 1), (true, 2, 2)] {
            let mut ids = occupied();
            if missing {
                ids.of(&[], 2);
            }
            ids.of(&[SEAT], 3);
            ids.printed_at(0, &profile);
            assert_eq!(ids.id_at(0), Some(1));
            ids.of(&[SEAT], 4);
            ids.printed_at(0, &sitter(second));
            assert_eq!(ids.of(&[SEAT], 5), [expected]);
        }
    }

    #[test]
    fn the_interruption_belongs_to_one_face_even_when_the_detector_reorders_them() {
        let beside = [0.6, 0.2, 0.8, 0.5];
        let mut ids = Ids::default();
        for t in [0, 1] {
            assert_eq!(ids.of(&[SEAT, beside], t), [1, 2]);
            ids.printed_at(0, &sitter(1));
            ids.printed_at(1, &sitter(2));
        }
        assert_eq!(ids.of(&[beside], 2), [2]);
        for t in [3, 4] {
            assert_eq!(ids.of(&[beside, SEAT], t), [2, 1]);
            ids.printed_at(0, &sitter(4));
            ids.printed_at(1, &sitter(3));
        }
        assert_eq!(ids.of(&[SEAT, beside], 5), [3, 2]);
        assert_eq!(ids.unlike(3), [1]);
        assert_eq!(ids.index_of(1), None);
    }

    #[test]
    fn poor_prints_need_an_interruption_and_agreement_across_distinct_looks() {
        let mut ids = occupied();
        for t in [2, 3] {
            ids.of(&[SEAT], t);
            ids.printed_at(0, &sitter(2));
        }
        assert_eq!(ids.id_at(0), Some(1));
        ids.of(&[], 4);
        // The same picture can be printed for the voice and the name.
        for (t, axis) in [(5, 2), (5, 2), (6, 3), (7, 1), (8, 3), (9, 3)] {
            ids.of(&[SEAT], t);
            ids.printed_at(0, &sitter(axis));
            assert_eq!(ids.id_at(0), Some(1));
        }
        ids.of(&[], 10);
        ids.of(&[SEAT], 11);
        ids.printed_at(0, &sitter(2));
        ids.of(&[], 12);
        ids.of(&[SEAT], 13);
        ids.printed_at(0, &sitter(2));
        assert_eq!(ids.id_at(0), Some(1));
        ids.forget_prints();
        ids.of(&[SEAT], 14);
        ids.printed_at(0, &sitter(2));
        assert_eq!(ids.id_at(0), Some(1));
        assert!(ids.unlike(1).is_empty());
    }

    /// A print near `towards` of the axes: two of one axis are one person's.
    fn print_of(axis: usize) -> Vec<f32> {
        let mut print = vec![0.0; who::PRINT];
        (print[axis], print[who::PRINT - 1]) = (0.8, 0.6);
        print
    }

    /// Somebody who was away for longer than an id is kept, or moved past
    /// their own box, has a new id and is told as who they were. Somebody
    /// else at their place is not them, and nor is a face in the same look.
    #[test]
    fn a_face_that_was_here_is_told_again_by_its_print_and_nobody_else_is() {
        let at = |x: f32| [x, 0.2, x + 0.1, 0.4];
        let mut ids = Ids::default();
        assert_eq!(ids.of(&[at(0.1), at(0.5)], 0), [1, 2]);
        ids.printed(1, &print_of(1));
        ids.printed(2, &print_of(2));
        assert_eq!((ids.was(1), ids.was(2)), (None, None));
        assert_eq!(ids.of(&[at(0.1), at(0.5)], 250_000), [1, 2]);
        // The first is away a minute; somebody else sits at their place.
        for s in 1..60 {
            assert_eq!(ids.of(&[at(0.5)], s * 1_000_000), [2]);
        }
        assert_eq!(ids.of(&[at(0.1), at(0.5)], 60_000_000), [3, 2]);
        ids.printed(3, &print_of(3));
        assert_eq!(ids.was(3), None);
        // Back, and elsewhere in the picture.
        assert_eq!(ids.of(&[at(0.1), at(0.5), at(0.8)], 61_000_000), [3, 2, 4]);
        ids.printed(4, &print_of(1));
        assert_eq!(ids.was(4), Some(1));
        // For as long as the new id is kept, whatever a later print is like.
        ids.printed(4, &print_of(9));
        assert_eq!(ids.of(&[at(0.8)], 61_250_000), [4]);
        assert_eq!(ids.was(4), Some(1));
        assert_eq!(ids.of(&[], 65_000_000), Vec::<u32>::new());
        assert_eq!(ids.was(4), None);
        // Told by their newest id. A later print of one id changes nothing.
        assert_eq!(ids.of(&[at(0.3)], 66_000_000), [5]);
        ids.printed(5, &print_of(1));
        assert_eq!(ids.was(5), Some(4));
        // Alike, and both in one look: two people.
        assert_eq!(ids.of(&[at(0.3), at(0.7)], 66_250_000), [5, 6]);
        ids.printed(6, &print_of(1));
        assert_eq!(ids.was(6), None);
    }

    /// One print often fails, so somebody else is one whom two and more of each say so of: neither is told before that,
    /// a poor first print costs nobody who they are, and in one look nothing needs telling.
    #[test]
    fn somebody_else_is_told_once_both_were_read_more_than_once() {
        let at = |x: f32| [x, 0.2, x + 0.1, 0.4];
        // Two of these have nothing of one another.
        let plainly = |axis: usize| {
            let mut print = vec![0.0; who::PRINT];
            print[axis] = 1.0;
            print
        };
        let mut ids = Ids::default();
        let mut second = 0;
        let mut look = |ids: &mut Ids, boxes: &[[f32; 4]]| {
            second += 1;
            ids.of(boxes, second * 1_000_000)
        };
        assert_eq!(look(&mut ids, &[at(0.1)]), [1]);
        ids.printed(1, &plainly(1));
        for _ in 0..3 {
            assert!(look(&mut ids, &[]).is_empty());
        }
        // Read once each, and the first of them for good: nobody can tell.
        assert_eq!(look(&mut ids, &[at(0.1)]), [2]);
        ids.printed(2, &plainly(2));
        ids.printed(2, &plainly(2));
        assert_eq!((ids.was(2), ids.unlike(2)), (None, vec![]));
        // Found in a second look, so told.
        assert_eq!(look(&mut ids, &[at(0.1)]), [2]);
        for _ in 0..3 {
            assert!(look(&mut ids, &[]).is_empty());
        }
        // The next is read against the second, who was read twice.
        assert_eq!(look(&mut ids, &[at(0.1)]), [3]);
        ids.printed(3, &plainly(3));
        assert_eq!(ids.unlike(3), Vec::<u32>::new());
        ids.printed(3, &plainly(3));
        assert_eq!(ids.unlike(3), [2]);
        assert_eq!(look(&mut ids, &[at(0.1)]), [3]);
        for _ in 0..3 {
            assert!(look(&mut ids, &[]).is_empty());
        }
        // The second is back, and their first print fails.
        assert_eq!(look(&mut ids, &[at(0.1)]), [4]);
        ids.printed(4, &plainly(9));
        assert_eq!((ids.was(4), ids.unlike(4)), (None, vec![]));
        for _ in 0..3 {
            ids.printed(4, &plainly(2));
        }
        assert_eq!(ids.unlike(4), [3]);
        // Both in one look are two, and that needs no telling.
        assert_eq!(look(&mut ids, &[at(0.1), at(0.6)]), [4, 5]);
        ids.printed(5, &plainly(3));
        ids.printed(5, &plainly(3));
        assert_eq!(ids.was(5), Some(3));
        assert_eq!((ids.unlike(4), ids.unlike(5)), (vec![], vec![]));
        ids.forget_prints();
        assert_eq!(look(&mut ids, &[at(0.6)]), [5]);
        assert_eq!(ids.unlike(5), Vec::<u32>::new());
    }

    /// Whose yes it was goes by a print read as they said it. Whoever sat there before, and whoever comes
    /// after them, has the same id by the place, and another print.
    #[test]
    fn whoever_said_it_is_told_by_the_print_read_as_they_said_it() {
        const S: u64 = 1_000_000;
        let said = |face: &str, from_us, to_us| who::SaidBy {
            face: face.into(),
            from_us,
            to_us,
        };
        let one = [[0.1, 0.2, 0.2, 0.4]];
        let mut ids = Ids::default();
        // A child has sat there for a while.
        assert_eq!(ids.of(&one, S), [1]);
        ids.printed(1, &print_of(1));
        // A parent leans in front, says it, and sits back.
        assert_eq!(ids.of(&one, 2 * S), [1]);
        ids.printed(1, &print_of(2));
        assert_eq!(ids.of(&one, 16 * S / 5), [1]);
        ids.printed(1, &print_of(1));
        let line = said("f1", 3 * S / 2, 3 * S);
        assert_eq!(ids.print_of(&line), Some(print_of(2)));
        // None read as it was said, though one was just before and one between its end and its words.
        assert_eq!(ids.print_of(&said("f1", 11 * S / 5, 31 * S / 10)), None);
        // Both were there in one line: nobody can tell which of them said it.
        assert_eq!(ids.print_of(&said("f1", S, 3 * S)), None);
        // Another's id, no id at all, or the camera closed since.
        assert_eq!(ids.print_of(&said("f9", 0, 9 * S)), None);
        assert_eq!(ids.print_of(&said("x", 0, 9 * S)), None);
        ids.forget_prints();
        assert_eq!(ids.print_of(&line), None);
    }

    /// Each near face is printed as a voice begins, wherever it sits, and again while that goes on.
    #[test]
    fn whoever_may_be_speaking_is_printed_as_a_voice_begins() {
        const S: u64 = 1_000_000;
        let (two, near) = ([[0.1, 0.2, 0.2, 0.4], [0.6, 0.2, 0.8, 0.5]], [0.2, 0.3]);
        let mut ids = Ids {
            mouths: Some(speaking::Mouths::default()),
            ..Ids::default()
        };
        let mut at = |at_us: u64, voice: Option<u64>| {
            assert_eq!(ids.of(&two, at_us), [1, 2]);
            let heard = crate::own_speech::Heard::listening(voice);
            ids.mouths.as_mut().unwrap().set_heard(heard);
            let due = ids.may_speak(&near);
            // Too far off for a print, whoever speaks.
            assert_ne!(ids.may_speak(&[0.01, 0.3]), Some(0));
            if let Some(index) = due {
                ids.printed(index as u32 + 1, &print_of(1));
            }
            due
        };
        assert_eq!(at(S, None), None);
        // One a look, until each has its own.
        let voice = Some(S + S / 10);
        let told: Vec<_> = (2..5).map(|n| at(S + n * S / 10, voice)).collect();
        assert_eq!(told, [Some(0), Some(1), None]);
        // It goes on: again after two seconds.
        assert_eq!(at(2 * S + S / 2, voice), None);
        assert_eq!(at(3 * S + S / 4, voice), Some(0));
        assert_eq!(at(3 * S + S / 2, None), None);
        // Another voice.
        assert_eq!(at(4 * S, Some(4 * S)), Some(0));
        assert_eq!(at(4 * S + S / 5, Some(4 * S)), Some(1));
    }

    /// Who came in turned away once is still known by the looks before it.
    #[test]
    fn one_poor_look_does_not_make_a_stranger_of_somebody() {
        let mix = |a: f32, b: f32| {
            let mut print = vec![0.0; who::PRINT];
            (print[1], print[2]) = (a, b);
            print
        };
        // The poor one is alike enough to the good one, and no more; the last isn't to the poor one.
        let (good, poor, last) = (mix(1.0, 0.0), mix(0.45, 0.893), mix(0.95, -0.312));
        assert!(who::likeness(&good, &poor) >= who::SAME_PERSON);
        assert!(who::likeness(&poor, &last) < who::SAME_PERSON);
        let mut ids = Ids::default();
        for (n, print) in (1..).zip([&good, &good, &poor, &last]) {
            assert_eq!(
                ids.of(&[[0.1, 0.2, 0.2, 0.4]], u64::from(n) * 5_000_000),
                [n]
            );
            ids.printed(n, print);
            assert_eq!(ids.was(n), n.checked_sub(1).filter(|was| *was > 0));
            ids.of(&[[0.1, 0.2, 0.2, 0.4]], u64::from(n) * 5_000_000 + 250_000);
        }
    }

    /// One not recognised for once is kept as two, until a print is alike to both: then they are one
    /// again. Two who were in one look stay two, whatever a print is like, and also after one of
    /// them came back.
    #[test]
    fn two_kept_who_are_alike_become_one_unless_they_were_seen_together() {
        let mix = |a: f32, b: f32| {
            let mut print = vec![0.0; who::PRINT];
            (print[1], print[2]) = (a, b);
            print
        };
        let at = |x: f32| [x, 0.2, x + 0.1, 0.4];
        // The first two aren't alike, and the third is to both, more to the second.
        let (one, other, both) = (mix(1.0, 0.0), mix(0.0, 1.0), mix(0.6, 0.8));
        let mut ids = Ids::default();
        for (n, print) in (1..).zip([&one, &other, &both]) {
            assert_eq!(ids.of(&[at(0.1)], u64::from(n) * 5_000_000), [n]);
            ids.printed(n, print);
            ids.of(&[at(0.1)], u64::from(n) * 5_000_000 + 250_000);
        }
        assert_eq!((ids.was(3), ids.prints.len()), (Some(2), 1));

        let mut ids = Ids::default();
        ids.of(&[at(0.1), at(0.5)], 0);
        ids.printed(1, &one);
        ids.printed(2, &other);
        ids.of(&[at(0.1), at(0.5)], 250_000);
        // The second leaves and is back under a new id.
        ids.of(&[at(0.1)], 5_000_000);
        ids.of(&[at(0.5)], 10_000_000);
        ids.printed(3, &other);
        assert_eq!(ids.was(3), Some(2));
        ids.of(&[at(0.5)], 10_250_000);
        ids.of(&[at(0.8)], 15_000_000);
        ids.printed(4, &both);
        assert_eq!((ids.was(4), ids.prints.len()), (Some(3), 2));
        // Whoever is no longer kept is beside nobody.
        for n in 5..60_u32 {
            ids.of(&[at(0.1), at(0.5)], u64::from(n) * 5_000_000);
            let id = ids.last[0];
            ids.printed(id, &print_of(3 + n as usize));
        }
        let kept: Vec<u32> = ids.prints.iter().map(|here| here.id).collect();
        let mut beside = ids.prints.iter().flat_map(|here| &here.beside);
        assert!(beside.all(|id| kept.contains(id)));
    }

    /// Two at a table: the one further off is printed too, once, and a face too small never is.
    #[test]
    fn each_near_face_is_printed_once_the_nearest_first() {
        let at = |x: f32| [x, 0.2, x + 0.1, 0.4];
        let mut ids = Ids::default();
        ids.of(&[at(0.1), at(0.5), at(0.8)], 0);
        let heights = [0.2, 0.3, 0.05];
        assert_eq!(ids.unprinted(&heights), Some(1));
        ids.printed(2, &print_of(2));
        assert_eq!(ids.unprinted(&heights), Some(0));
        ids.printed(1, &print_of(1));
        assert_eq!(ids.unprinted(&heights), None);
        ids.forget_prints();
        assert_eq!(ids.unprinted(&heights), Some(1));
    }

    /// With the camera closed, or somebody forgotten, nobody is told again;
    /// and no more prints are kept than ids are.
    #[test]
    fn the_prints_of_who_was_here_go_with_the_camera_and_are_bounded() {
        let mut ids = Ids::default();
        ids.of(&[[0.1, 0.2, 0.2, 0.4]], 0);
        ids.printed(1, &print_of(1));
        ids.forget_prints();
        ids.of(&[[0.1, 0.2, 0.2, 0.4]], 5_000_000);
        ids.printed(2, &print_of(1));
        assert_eq!(ids.was(2), None);
        for n in 0..40 {
            ids.of(&[[0.1, 0.2, 0.2, 0.4]], 10_000_000 + n * 5_000_000);
            ids.printed(3 + u32::try_from(n).unwrap(), &print_of(3 + n as usize));
        }
        assert_eq!(ids.prints.len(), who::PRINTED_IDS_KEPT);
    }

    /// Six people around the lamp on 28 Dec, and 177 faces in fifty minutes: whoever sits there is known
    /// again as they turn back, however many passed behind them meanwhile.
    #[test]
    fn who_sits_there_is_known_again_however_many_passed_behind() {
        let (chair, behind) = ([0.1, 0.2, 0.3, 0.6], [0.6, 0.2, 0.7, 0.35]);
        let mut ids = Ids::default();
        ids.of(&[chair], 0);
        ids.printed(1, &print_of(1));
        let mut at = 0;
        for n in 0..who::PRINTED_IDS_KEPT {
            // Each passes through, and is out of view before the next.
            for look in 0..3 {
                at += 700_000;
                match look {
                    0 => {
                        ids.of(&[chair, behind], at);
                        let id = ids.last[1];
                        ids.printed(id, &print_of(2 + n));
                    }
                    _ => {
                        ids.of(&[chair], at);
                    }
                }
            }
        }
        assert_eq!(ids.last, [1], "they sat there all along");
        // They turn away for longer than an id is kept, and back.
        ids.of(&[], at + 3_000_000);
        ids.of(&[chair], at + 6_000_000);
        let back = ids.last[0];
        assert_ne!(back, 1);
        ids.printed(back, &print_of(1));
        assert_eq!(ids.was(back), Some(1));
    }

    /// A face found in one look alone is read for a print and never told. Who came back after it was told
    /// as that one, whom nobody had heard of, and so as somebody new (28 Dec: 82 of 156 in fifty minutes).
    #[test]
    fn who_was_here_is_told_by_an_id_that_was_told() {
        let at = |x: f32| [x, 0.2, x + 0.1, 0.4];
        let mut ids = Ids::default();
        ids.of(&[at(0.1)], 0);
        ids.printed(1, &print_of(1));
        ids.of(&[at(0.1)], 250_000);
        // Twice for one look alone, each time elsewhere: known, and out of view before anybody is told.
        for (id, at_us) in [(2, 5_000_000), (3, 10_000_000)] {
            assert_eq!(ids.of(&[at(0.5)], at_us), [id]);
            ids.printed(id, &print_of(1));
            assert!(!ids.matched(id));
            assert_eq!(ids.was(id), Some(1));
            ids.of(&[], at_us + 250_000);
        }
        // Back to stay.
        ids.of(&[at(0.8)], 15_000_000);
        ids.printed(4, &print_of(1));
        ids.of(&[at(0.8)], 15_250_000);
        assert_eq!((ids.matched(4), ids.was(4)), (true, Some(1)));
        // And the next time by this one, which was told.
        ids.of(&[at(0.2)], 20_000_000);
        ids.printed(5, &print_of(1));
        assert_eq!(ids.was(5), Some(4));
        // Somebody nobody was ever told of is no "again".
        ids.printed(5, &print_of(1));
        ids.of(&[at(0.5)], 25_000_000);
        ids.printed(6, &print_of(7));
        ids.of(&[at(0.1)], 30_000_000);
        ids.printed(7, &print_of(7));
        assert_eq!(ids.was(7), None);
    }

    /// #4885: two lost faces near the new one, a gap past the 1.5 s an id
    /// is kept, two new faces near one lost one, or a lost one far off,
    /// follow nothing.
    #[test]
    fn two_lost_faces_near_or_a_long_gap_follow_nothing() {
        let at = |x: f32| [x, 0.2, x + 0.2, 0.6];
        let on = || Ids {
            follows: true,
            ..Ids::default()
        };
        let mut two = on();
        assert_eq!(two.of(&[at(0.1), at(0.4)], 0), [1, 2]);
        assert_eq!(two.of(&[at(0.25)], 200_000), [3]);
        assert_eq!(two.followed(3), None);
        let mut late = on();
        late.of(&[at(0.1)], 0);
        assert_eq!(late.of(&[at(0.25)], 1_600_000), [2]);
        assert_eq!(late.followed(2), None);
        let mut both = on();
        both.of(&[at(0.4)], 0);
        assert_eq!(both.of(&[at(0.25), at(0.55)], 200_000), [2, 3]);
        assert_eq!((both.followed(2), both.followed(3)), (None, None));
        let mut far = on();
        far.of(&[at(0.1)], 0);
        assert_eq!(far.of(&[at(0.5)], 200_000), [2]);
        assert_eq!(far.followed(2), None);
        // The old face seen again: the new one no longer follows it.
        let mut again = on();
        again.of(&[at(0.1)], 0);
        again.of(&[at(0.25)], 200_000);
        assert_eq!(again.followed(2), Some(1));
        again.of(&[at(0.6), at(0.1)], 300_000);
        assert_eq!(again.followed(2), None);
    }

    /// #4885: the faces topic says what a face follows only with both the
    /// hold and the re-found check on; older readers ignore the field.
    #[test]
    fn the_topic_says_what_a_face_follows_only_with_both_switches() {
        assert!(follows_on(true, true));
        assert!(!follows_on(true, false));
        assert!(!follows_on(false, true));
        assert!(!follows_on(false, false));
        let first = [face(64.0, 96.0, 128.0, 192.0, 0.0)];
        let back = [face(160.0, 96.0, 128.0, 192.0, 0.0)];
        let said = |follows: bool| {
            let mut ids = Ids {
                follows,
                ..Ids::default()
            };
            tracked(&first, &[], PICTURE, &mut ids, 0);
            message(&[], &[], PICTURE, &mut ids, 100_000);
            serde_json::to_string(&tracked(&back, &[], PICTURE, &mut ids, 200_000)).unwrap()
        };
        let on = said(true);
        assert!(on.contains("\"follows\":\"f1\""), "{on}");
        let off = said(false);
        assert!(!off.contains("follows"), "{off}");
        // A reader that does not know the field reads the face as before.
        #[derive(serde::Deserialize)]
        struct Older {
            faces: Vec<OlderFace>,
        }
        #[derive(serde::Deserialize)]
        struct OlderFace {
            id: String,
        }
        let older: Older = serde_json::from_str(&on).unwrap();
        assert_eq!(older.faces[0].id, "f2");
    }

    #[test]
    fn each_look_is_published_and_lasts_two_seconds() {
        let root = std::path::PathBuf::from(format!("/tmp/leb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut out = BusOut::on(&bus).unwrap();
        out.saw(&[face(240.0, 120.0, 160.0, 200.0, 0.0)], &[], PICTURE, 5);
        let first: Faces = bus.latest(Faces::TOPIC).unwrap().unwrap().parse().unwrap();
        assert!(first.faces.is_empty());
        out.saw(&[face(240.0, 120.0, 160.0, 200.0, 0.0)], &[], PICTURE, 6);
        out.tick(6);
        let latest = bus.latest(Faces::TOPIC).unwrap().unwrap();
        let seen: Faces = latest.parse().unwrap();
        assert_eq!(seen.faces.len(), 1);
        assert_eq!(seen.faces[0].facing, Some(true));
        assert_eq!(latest.header.expires_ms, Some(2_000));
        // With the bus gone nothing fails.
        std::fs::remove_dir_all(&root).unwrap();
        out.saw(&[], &[], PICTURE, 7);
        out.tick(2_000_000);
        out.report(Camera::Open, 0, 0, 2_000_000);
    }

    /// The camera is in the head, so a face is a place in the room only with
    /// when its picture was taken: each look says its own picture's age, and
    /// one with no known time says none, never the last one's.
    #[test]
    fn a_look_says_how_old_its_picture_is() {
        let root = std::path::PathBuf::from(format!("/tmp/leg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut out = BusOut::on(&bus).unwrap();
        out.saw(
            &[face(240.0, 120.0, 160.0, 200.0, 0.0)],
            &[],
            PICTURE,
            900_000,
        );
        let mut said = |taken_us: Option<u64>, now_us: u64| {
            if let Some(taken_us) = taken_us {
                out.set_taken(taken_us);
            }
            let found = [face(240.0, 120.0, 160.0, 200.0, 0.0)];
            out.saw(&found, &[], PICTURE, now_us);
            let latest = bus.latest(Faces::TOPIC).unwrap().unwrap();
            assert_eq!(latest.parse::<Faces>().unwrap().faces.len(), 1);
            latest.parse::<FacesAged>().unwrap().age_ms
        };
        assert_eq!(said(Some(1_000_000), 1_180_500), Some(180));
        assert_eq!(said(None, 1_400_000), None, "not the last look's");
        assert_eq!(said(Some(0), 1_600_000), None, "no time of its own");
        assert_eq!(said(Some(2_000_000), 1_800_000), None, "ahead of now");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_eyes_are_well_with_the_camera_closed_or_open_and_warn_when_it_cannot_be_used() {
        for (camera, level, message, state) in [
            (Camera::Closed, Level::Ok, "", "closed"),
            (Camera::Open, Level::Ok, "", "open"),
            (
                Camera::NotOpening,
                Level::Warn,
                "the camera does not open",
                "not opening",
            ),
            (
                Camera::Failed,
                Level::Warn,
                "the camera stopped giving pictures",
                "failed",
            ),
        ] {
            let report = health(camera, 0, 0);
            assert_eq!(
                (report.level, report.name.as_str(), report.message.as_str()),
                (level, "eyes", message)
            );
            assert_eq!(report.values.len(), 3);
            assert_eq!(
                (
                    report.values[0].key.as_str(),
                    report.values[0].value.as_str()
                ),
                ("camera", state)
            );
        }
    }

    /// #1505: while people's records are set aside, the eyes say so at
    /// `Warn`, with the count and never a name; the camera's own warning
    /// comes first.
    #[test]
    fn set_aside_records_make_the_eyes_warn_with_a_count() {
        let report = health(Camera::Open, 2, 0);
        assert_eq!(report.level, Level::Warn);
        assert_eq!(
            report.message,
            "the eyes set aside 2 people's records they couldn't read"
        );
        assert!(
            report
                .values
                .iter()
                .any(|value| value.key == "set_aside" && value.value == "2"),
            "{:?}",
            report.values
        );
        let both = health(Camera::Failed, 1, 0);
        assert_eq!(both.level, Level::Warn);
        assert_eq!(both.message, "the camera stopped giving pictures");
        assert_eq!(health(Camera::Open, 0, 0).level, Level::Ok);
        // A stuck camera's resets are counted and said (#2126).
        assert_eq!(
            health(Camera::NotOpening, 0, 1).message,
            "the camera does not open; its USB device was reset once"
        );
        let stuck = health(Camera::NotOpening, 0, 2);
        assert_eq!(stuck.level, Level::Warn);
        assert_eq!(
            stuck.message,
            "the camera does not open; its USB device was reset 2 times"
        );
        assert!(
            stuck
                .values
                .iter()
                .any(|value| value.key == "camera_resets" && value.value == "2")
        );
    }

    #[test]
    fn how_the_eyes_are_is_said_about_once_a_second_whatever_the_camera_does() {
        let root = std::path::PathBuf::from(format!("/tmp/leh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut hears = bus
            .subscribe_typed(Diagnostic::TOPIC, "test", Diagnostic::TYPE)
            .unwrap();
        let mut out = BusOut::on(&bus).unwrap();
        // Three seconds of the loop, a turn every 5 ms: closed, then the
        // camera does not open.
        for turn in 0..600u64 {
            let camera = if turn < 300 {
                Camera::Closed
            } else {
                Camera::NotOpening
            };
            out.report(camera, 0, 0, turn * 5_000);
        }
        let mut said = Vec::new();
        while let Some(message) = hears.recv(std::time::Duration::from_millis(50)).unwrap() {
            said.push(message.parse::<Diagnostic>().unwrap());
        }
        assert_eq!(said.len(), 4, "{said:?}");
        assert_eq!(said[0].level, Level::Ok);
        assert_eq!(said[3].message, "the camera does not open");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// #1677: with presence on, each look makes
    /// `room/presence`, said once a second, good for three, and nothing once
    /// the looks stop.
    #[test]
    fn whether_anyone_is_at_the_lamp_is_said_from_the_looks() {
        let root = std::path::PathBuf::from(format!("/tmp/lep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut hears = bus
            .subscribe_typed(RoomPresence::TOPIC, "test", RoomPresence::TYPE)
            .unwrap();
        let mut out = BusOut::on(&bus).unwrap();
        let mut said = Vec::new();
        let mut take = |hears: &mut pai_bus::Subscriber| {
            while let Some(message) = hears.recv(Duration::ZERO).unwrap() {
                assert_eq!(message.header.expires_ms, Some(3_000));
                said.push(message.parse::<RoomPresence>().unwrap());
            }
        };
        // Without the switch, nothing is said.
        out.saw(&[], &[], PICTURE, 1_000_000);
        out.tick(1_000_000);
        take(&mut hears);
        out.say_presence(&bus).unwrap();
        // An empty room for 25 s, a look every 500 ms.
        let s = 1_000_000u64;
        // Read after each turn: a subscriber keeps only so many of a kept
        // topic's messages.
        for look in 0..50u64 {
            let at = 2 * s + look * s / 2;
            out.saw(&[], &[], PICTURE, at);
            out.tick(at);
            take(&mut hears);
        }
        // A face at 28 s.
        let seen = [face(240.0, 120.0, 160.0, 200.0, 0.0)];
        out.saw(&seen, &[], PICTURE, 28 * s - 80_000);
        out.saw(&seen, &[], PICTURE, 28 * s);
        out.tick(28 * s);
        take(&mut hears);
        // The looks stop: after 5 s nothing more is said.
        for turn in 0..20u64 {
            out.tick(28 * s + turn * s / 2);
            take(&mut hears);
        }
        assert_eq!(
            said.first(),
            Some(&RoomPresence {
                someone: false,
                someone_now: Some(false),
                nobody_s: 0,
                seen_empty: false,
                by: None,
            })
        );
        let came = (said.iter().position(|now| now.someone)).expect("the face is someone");
        assert_eq!(
            said[came - 1],
            RoomPresence {
                someone: false,
                someone_now: Some(false),
                nobody_s: 24,
                seen_empty: false,
                by: None,
            }
        );
        assert_eq!(came, 25, "once a second, then at once: {said:?}");
        // Someone from the face on, for as long as the eyes look.
        assert!(said[came..].iter().all(|now| now.someone), "{said:?}");
        assert_eq!(said[came].by, Some(pai_msgs::SeenBy::Face));
        assert_eq!(said.len(), came + 5, "{said:?}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Somebody the world knows by their voice alone is nobody on `room/presence`, which is sight; but
    /// their body is looked for, until the world says that they have gone, or says nothing any more.
    #[test]
    fn who_was_only_heard_is_looked_for_and_not_said_as_seen() {
        let root = std::path::PathBuf::from(format!("/tmp/lpa-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut hears = bus
            .subscribe_typed(RoomPresence::TOPIC, "test", RoomPresence::TYPE)
            .unwrap();
        let mut world = bus
            .publisher_declared(WorldState::TOPIC, &WorldState::declaration(), "world")
            .unwrap();
        let mut out = BusOut::on(&bus).unwrap();
        out.say_presence(&bus).unwrap();
        let s = 1_000_000u64;
        let mut look = |out: &mut BusOut, at: u64| {
            out.saw(&[], &[], PICTURE, at);
            out.tick(at);
            while let Some(message) = hears.recv(Duration::ZERO).unwrap() {
                assert!(!message.parse::<RoomPresence>().unwrap().someone);
            }
            out.someone(at)
        };
        assert!(!look(&mut out, s));
        let here = |someone: bool| serde_json::json!({"here": {"someone": someone, "since_us": 1}});
        world.publish_json(2 * s, &here(true)).unwrap();
        assert!(look(&mut out, 2 * s));
        world.publish_json(3 * s, &here(false)).unwrap();
        assert!(!look(&mut out, 3 * s));
        world.publish_json(4 * s, &here(true)).unwrap();
        assert!(look(&mut out, 6 * s));
        assert!(!look(&mut out, 7 * s), "a world that says nothing any more");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_small_steady_face_still_counts_as_someone() {
        let root = std::path::PathBuf::from(format!("/tmp/lpf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut hears = bus
            .subscribe_typed(RoomPresence::TOPIC, "test", RoomPresence::TYPE)
            .unwrap();
        let mut out = BusOut::on(&bus).unwrap();
        out.say_presence(&bus).unwrap();
        let s = 1_000_000u64;
        let mut last = None;
        for look in 0..60u64 {
            let at = s + look * s / 2;
            // 29 of 480 tall, at the picture's right, a pixel back and forth.
            let x = 540.0 + (look % 2) as f32;
            out.saw(&[face(x, 200.0, 24.0, 29.0, 0.0)], &[], PICTURE, at);
            out.tick(at);
            while let Some(message) = hears.recv(Duration::ZERO).unwrap() {
                last = Some(message.parse::<RoomPresence>().unwrap());
            }
        }
        assert_eq!(last.map(|now| now.someone), Some(true), "{last:?}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Head down writing: the face gone, the body run said on
    /// `humans/bodies/tracked` (the eyes' own, read back off the bus) holds
    /// someone a face showed; a body with nobody there, or an unsure one, is
    /// nobody. Runs with none after a body that held them alone are no
    /// leaving: the pause holds its 20 s (`Away::body_run`,
    /// `Away::seen_empty_ends`, `bodies::sure`).
    #[test]
    fn a_sure_body_on_its_topic_holds_someone_a_face_showed() {
        let root = std::path::PathBuf::from(format!("/tmp/lsb-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut out = BusOut::on(&bus).unwrap();
        out.say_presence(&bus).unwrap();
        let mut runs = bus
            .publisher_declared(Bodies::TOPIC, &Bodies::declaration(), SOURCE)
            .unwrap();
        // Both shoulders at 0.5, 0.3 of the frame apart; or the left at 0.1.
        let body = |sure: bool| Bodies {
            stamp: 1.0,
            bodies: vec![pai_msgs::Body {
                score: 0.4,
                keypoints: (0..17)
                    .map(|point| pai_msgs::Keypoint {
                        x: match point {
                            5 => 0.65,
                            6 => 0.35,
                            _ => 0.5,
                        },
                        y: 0.6,
                        score: if point == 5 && !sure { 0.1 } else { 0.5 },
                    })
                    .collect(),
            }],
            model: "movenet-lightning-i16-1".into(),
        };
        let s = 1_000_000u64;
        let someone = |out: &BusOut, at: u64| {
            let now = out.presence.as_ref().unwrap().away.now(at).unwrap();
            (now.someone, now.someone_now)
        };
        let mut look = |out: &mut BusOut, at: u64, sure: Option<bool>| {
            out.saw(&[], &[], PICTURE, at);
            if let Some(sure) = sure {
                runs.publish_json(at, &body(sure)).unwrap();
            }
            out.tick(at);
        };
        // A body with nobody there: nobody.
        look(&mut out, s, Some(true));
        look(&mut out, 2 * s, None);
        assert_eq!(someone(&out, 2 * s), (false, Some(false)), "a body alone");
        // A confirmed face at 3 s, then gone; a sure body each second to 30 s.
        out.saw(
            &[face(240.0, 120.0, 160.0, 200.0, 0.0)],
            &[],
            PICTURE,
            3 * s - 80_000,
        );
        out.saw(
            &[face(240.0, 120.0, 160.0, 200.0, 0.0)],
            &[],
            PICTURE,
            3 * s,
        );
        out.tick(3 * s);
        for second in 4..=30 {
            look(&mut out, second * s, Some(true));
        }
        assert_eq!(
            someone(&out, 30 * s),
            (true, Some(true)),
            "held by the body 27 s after the face"
        );
        // One shoulder unsure: no hold, and the runs are the body looked for
        // and nobody found. The body held them alone for 27 s (head down):
        // no leaving, so the pause holds 20 s after the last sure body.
        for second in 31..=50 {
            look(&mut out, second * s, Some(false));
        }
        assert_eq!(someone(&out, 34 * s), (true, Some(true)));
        assert_eq!(someone(&out, 35 * s), (true, Some(false)));
        assert_eq!(someone(&out, 49 * s), (true, Some(false)));
        assert_eq!(someone(&out, 50 * s), (false, Some(false)));
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A far face the detector is unsure of shows nobody at the lamp, now or
    /// held; one it is sure of, or a near one, does (`away::face_counts`).
    #[test]
    fn only_a_sure_or_near_face_is_someone() {
        let root = std::path::PathBuf::from(format!("/tmp/lsn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut out = BusOut::on(&bus).unwrap();
        out.say_presence(&bus).unwrap();
        let s = 1_000_000u64;
        // 24 of 480 tall: 0.05 of the picture.
        let far = |score: f32| faces::Face {
            score,
            ..face(500.0, 100.0, 20.0, 24.0, 0.0)
        };
        let someone = |out: &BusOut, at: u64| {
            let now = out.presence.as_ref().unwrap().away.now(at).unwrap();
            (now.someone, now.someone_now)
        };
        out.saw(&[far(0.62)], &[], PICTURE, s);
        assert_eq!(someone(&out, s), (false, Some(false)), "an unsure far face");
        out.saw(&[far(0.78)], &[], PICTURE, 2 * s);
        assert_eq!(someone(&out, 2 * s), (true, Some(true)), "a sure far face");
        // Near (0.20 of the picture), however unsure, on a judge begun again.
        out.presence.as_mut().unwrap().away = Away::default();
        let near = faces::Face {
            score: 0.61,
            ..face(240.0, 120.0, 80.0, 96.0, 0.0)
        };
        out.saw(&[near], &[], PICTURE, 10 * s - 80_000);
        assert_eq!(
            someone(&out, 10 * s - 80_000),
            (false, Some(false)),
            "a single near detection"
        );
        out.saw(&[near], &[], PICTURE, 10 * s);
        assert_eq!(someone(&out, 10 * s), (true, Some(true)), "a near face");
        // Near by the detector's own height, cut by the picture's top edge to
        // a sliver (from -90 to 6, 6 of 480 in the picture), and unsure: still
        // someone, its journal height the sliver's.
        out.presence.as_mut().unwrap().away = Away::default();
        let cut = faces::Face {
            score: 0.61,
            ..face(240.0, -90.0, 80.0, 96.0, 0.0)
        };
        out.saw(&[cut], &[], PICTURE, 20 * s - 80_000);
        out.saw(&[cut], &[], PICTURE, 20 * s);
        assert_eq!(
            someone(&out, 20 * s),
            (true, Some(true)),
            "a near face cut by the edge"
        );
        assert_eq!(
            out.presence.as_ref().unwrap().away.cause(),
            "face, 0.01 of the picture tall"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The journal's height is the published face's: a face cut by the
    /// picture's edge counts only what is in the picture, and a box with no
    /// size once clamped counts for nothing.
    #[test]
    fn the_journals_height_is_the_published_faces() {
        let root = std::path::PathBuf::from(format!("/tmp/lej-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut out = BusOut::on(&bus).unwrap();
        out.say_presence(&bus).unwrap();
        // 200 of 480 tall, from 400: 80 of it in the picture.
        out.saw(
            &[face(240.0, 400.0, 160.0, 200.0, 0.0)],
            &[],
            PICTURE,
            920_000,
        );
        out.saw(
            &[face(240.0, 400.0, 160.0, 200.0, 0.0)],
            &[],
            PICTURE,
            1_000_000,
        );
        let away = &out.presence.as_ref().unwrap().away;
        assert_eq!(away.cause(), "face, 0.17 of the picture tall");
        // Wholly below the picture, beside a face 96 tall: only the second counts.
        out.saw(
            &[face(40.0, 100.0, 80.0, 96.0, 0.0)],
            &[],
            PICTURE,
            1_920_000,
        );
        out.saw(
            &[
                face(240.0, 500.0, 300.0, 400.0, 0.0),
                face(40.0, 100.0, 80.0, 96.0, 0.0),
            ],
            &[],
            PICTURE,
            2_000_000,
        );
        let away = &out.presence.as_ref().unwrap().away;
        assert_eq!(away.cause(), "face, 0.20 of the picture tall");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// #1678: with activity on, each look's largest face makes
    /// `room/activity`, at the desk while the baseline comes in, said once a
    /// second and good for three; someone rising out of the chair and gone
    /// makes one `room/stood_up`.
    #[test]
    fn what_the_person_at_the_desk_does_is_said_from_the_looks() {
        let root = std::path::PathBuf::from(format!("/tmp/lea-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut hears = bus
            .subscribe_typed(RoomActivity::TOPIC, "test", RoomActivity::TYPE)
            .unwrap();
        let mut stood = bus
            .subscribe_typed(StoodUp::TOPIC, "test", StoodUp::TYPE)
            .unwrap();
        let mut out = BusOut::on(&bus).unwrap();
        out.say_activity(&bus, ActivityBy::Face).unwrap();
        let s = 1_000_000u64;
        let mut said = Vec::new();
        // Seated 30 s, a face 120 of 480 tall, a look every 500 ms.
        for look in 0..60u64 {
            let at = look * s / 2;
            out.saw(&[face(260.0, 180.0, 96.0, 120.0, 0.0)], &[], PICTURE, at);
            out.tick(at);
            while let Some(message) = hears.recv(Duration::ZERO).unwrap() {
                assert_eq!(message.header.expires_ms, Some(3_000));
                said.push(message.parse::<RoomActivity>().unwrap());
            }
        }
        assert!(said.len() >= 29, "{said:?}");
        assert!(
            said.iter()
                .all(|now| now.state == pai_msgs::Activity::AtDesk && !now.baseline)
        );
        assert_eq!(said.last().unwrap().sitting_s, 29);
        // Rising out of the chair over a second, then gone.
        for (k, top) in [180.0, 140.0, 100.0, 60.0].into_iter().enumerate() {
            let at = 30 * s + k as u64 * s / 4;
            let tall = 120.0 * (1.0 - 0.06 * k as f32);
            out.saw(&[face(260.0, top, tall * 0.8, tall, 0.0)], &[], PICTURE, at);
            out.tick(at);
        }
        for look in 0..8u64 {
            let at = 31 * s + look * s / 2;
            out.saw(&[], &[], PICTURE, at);
            out.tick(at);
        }
        let up = stood.recv(Duration::ZERO).unwrap().expect("stood up");
        assert_eq!(up.parse::<StoodUp>().unwrap().sitting_s, 30);
        assert_eq!(
            up.header.expires_ms,
            Some(5_000),
            "a departure's short life"
        );
        assert!(stood.recv(Duration::ZERO).unwrap().is_none(), "once");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// `PAI_ACTIVITY=place` (#2834, the product's): the person at the desk
    /// is said as with `on`, but followed by place only, so the judge never
    /// asks for a face print even when the eyes have the recogniser; `on`
    /// asks for the sitter's within the sitting's first looks.
    #[test]
    fn with_place_the_sitter_is_never_printed() {
        assert_eq!(activity_by(Some("on")), Some(ActivityBy::Face));
        assert_eq!(activity_by(Some("place")), Some(ActivityBy::Place));
        for off in [None, Some(""), Some("off"), Some("ON"), Some("yes")] {
            assert_eq!(activity_by(off), None, "{off:?}");
        }
        let root = std::path::PathBuf::from(format!("/tmp/lepl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let asked = |by: ActivityBy| {
            let mut out = BusOut::on(&bus).unwrap();
            out.say_activity(&bus, by).unwrap();
            // As main.rs does when the eyes have the recogniser.
            out.activity_by_face();
            let s = 1_000_000u64;
            let mut asked = 0;
            for look in 0..120u64 {
                let at = look * s / 2;
                out.saw(&[face(260.0, 180.0, 96.0, 120.0, 0.0)], &[], PICTURE, at);
                out.tick(at);
                if out.activity_wants_print(at).is_some() {
                    asked += 1;
                    out.activity_printed(at, Some(&[0.5; 128]));
                }
            }
            asked
        };
        assert!(
            asked(ActivityBy::Face) > 0,
            "on asks for the sitter's print"
        );
        assert_eq!(asked(ActivityBy::Place), 0, "place never does");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// #1722 (20 Oct 01:11): the start line says what is said, and which
    /// switched topics aren't with the switch that would say them.
    #[test]
    fn the_start_line_says_which_topics_are_said() {
        let root = std::path::PathBuf::from(format!("/tmp/lebl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut out = BusOut::on(&bus).unwrap();
        assert_eq!(
            out.said(),
            "said on the bus: humans/faces/tracked, diagnostics; not said: room/presence \
             (PAI_PRESENCE), room/activity (PAI_ACTIVITY)"
        );
        out.say_activity(&bus, ActivityBy::Face).unwrap();
        assert_eq!(
            out.said(),
            "said on the bus: humans/faces/tracked, diagnostics, room/activity, \
             room/stood_up; not said: room/presence (PAI_PRESENCE)"
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn diagnostics_preserve_bus_bytes_and_exclude_identity_and_media() {
        let mut off = Ids {
            mouths: Some(speaking::Mouths::default()),
            ..Ids::default()
        };
        let mut on = Ids {
            mouths: Some(speaking::Mouths::default()),
            ..Ids::default()
        };
        for look in 0..32u64 {
            let looks = [
                face(240.0, 120.0, 160.0, 200.0, 0.0),
                face(40.0, 100.0, 120.0, 150.0, 0.0),
            ];
            let opens = [Some(if look % 3 == 0 { 0.04 } else { 0.0 }), None];
            let expected = message(&looks, &opens, PICTURE, &mut off, look * 250_000);
            let mut detail = None;
            let actual = message_observed(
                &looks,
                &opens,
                PICTURE,
                &mut on,
                look * 250_000,
                Some(&mut detail),
            );
            assert_eq!(
                serde_json::to_vec(&expected).unwrap(),
                serde_json::to_vec(&actual).unwrap()
            );
            let detail = detail.unwrap();
            assert_eq!(detail.face_box_px, [240.0, 120.0, 160.0, 200.0]);
            assert_eq!(detail.face_count, 2);
            let record = serde_json::to_value(&detail).unwrap();
            let mut keys = record
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>();
            keys.sort_unstable();
            let mut allowed = [
                "at_us",
                "filled",
                "face_box_px",
                "face_count",
                "eyes_px",
                "window_mean_eyes_px",
                "window_looks",
                "window_span_us",
                "turn_deg",
                "jitter_rad",
                "reason",
                "mesh_current",
                "mesh_window_looks",
                "mouth_open",
                "window_reset",
                "speaking",
            ];
            allowed.sort_unstable();
            assert_eq!(keys, allowed);
            let speech = record["speaking"].as_object().unwrap();
            assert!(
                speech
                    .keys()
                    .all(|key| ["state", "score", "from"].contains(&key.as_str()))
            );
            assert!(serde_json::to_vec(&detail).unwrap().len() < 2_048);
        }
        let mut detail = None;
        message_observed(&[], &[], PICTURE, &mut on, 9_000_000, Some(&mut detail));
        assert!(detail.is_none(), "no face is not a judgement");
        message_observed(
            &[face(240.0, 120.0, 160.0, 200.0, 0.0)],
            &[],
            PICTURE,
            &mut Ids::default(),
            0,
            Some(&mut detail),
        );
        assert!(detail.is_none(), "diagnostics never enable the judge");
    }

    /// Each face tells how its own lips fit the sound in its newest read second, as read, whatever its
    /// mouth was judged; with none read, or once the camera closed, it says none.
    #[test]
    fn a_face_tells_how_its_lips_fit_the_newest_second_read() {
        let verdicts = std::sync::Arc::new(crate::asd::Verdicts::default());
        let mut mouths = speaking::Mouths::default();
        mouths.set_asd(std::sync::Arc::clone(&verdicts));
        let mut ids = Ids {
            mouths: Some(mouths),
            ..Ids::default()
        };
        let mut told = |now_us: u64| {
            let looks = [
                face(240.0, 120.0, 160.0, 200.0, 0.0),
                face(40.0, 100.0, 120.0, 150.0, 0.0),
            ];
            (message(&looks, &[None, None], PICTURE, &mut ids, now_us)
                .faces
                .into_iter())
            .map(|face| (face.id, face.speaking.unwrap()))
            .collect::<Vec<_>>()
        };
        told(0);
        assert!(told(250_000).iter().all(|(_, said)| said.lips.is_none()));
        verdicts.record(1, 400_000, &[-3.0, -1.0]);
        verdicts.record(1, 1_400_000, &[0.5, 1.5]);
        let read = told(1_500_000);
        assert_eq!(read[0].0, "f1");
        assert_ne!(read[0].1.state, pai_msgs::SpeakingState::Yes);
        assert_eq!(
            read[0].1.lips,
            Some(pai_msgs::LipsRead {
                fit: 1.0,
                end_us: 1_400_000
            })
        );
        assert_eq!(read[1].1.lips, None);
        verdicts.clear();
        assert!(told(1_750_000).iter().all(|(_, said)| said.lips.is_none()));
    }

    #[test]
    fn diagnostic_logging_is_off_by_default_and_cannot_enable_speaking() {
        let root = std::path::PathBuf::from(format!("/tmp/led-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let mut output = BusOut::on(&bus).unwrap();
        assert!(!output.mouth_diagnostics);
        output.ids.mouths = None;
        assert!(output.enable_mouth_diagnostics().is_err());
        assert!(!output.mouth_diagnostics);
        output.ids.mouths = Some(speaking::Mouths::default());
        assert!(output.enable_mouth_diagnostics().is_ok());
        assert!(output.mouth_diagnostics);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Explicit host CPU measurement, not a timing gate or a device claim.
    #[test]
    #[ignore = "host diagnostic cost report; run explicitly with --nocapture"]
    fn mouth_diagnostic_cost_report() {
        use std::{hint::black_box, time::Instant};
        let looks = [face(240.0, 120.0, 160.0, 200.0, 0.0)];
        let n = 10_000u64;
        for enabled in [false, true] {
            let mut ids = Ids {
                mouths: Some(speaking::Mouths::default()),
                ..Ids::default()
            };
            let began = Instant::now();
            let mut bytes = 0usize;
            for look in 0..n {
                let mut detail = None;
                let seen = message_observed(
                    &looks,
                    &[Some(if look % 3 == 0 { 0.04 } else { 0.0 })],
                    PICTURE,
                    &mut ids,
                    look * 250_000,
                    enabled.then_some(&mut detail),
                );
                bytes += black_box(serde_json::to_vec(&seen).unwrap()).len();
                if let Some(detail) = detail {
                    bytes += black_box(serde_json::to_vec(&detail).unwrap()).len();
                }
            }
            eprintln!(
                "mouth diagnostic cost enabled={enabled} looks={n} mean_us={:.3} formatted_bytes={bytes}; host only, no inference or journal writes",
                began.elapsed().as_secs_f64() * 1e6 / n as f64
            );
        }
    }

    /// #9157: `set_alone` reaches SPAN through `message`, and its guess
    /// is said as `heard`, never as a mouth seen talking.
    #[test]
    fn spans_guess_is_said_from_heard_and_never_seen_talking() {
        let mut ids = Ids {
            mouths: Some(speaking::Mouths::heard_for_tests(true)),
            ..Ids::default()
        };
        let looks = [face(240.0, 120.0, 160.0, 200.0, 0.0)];
        let mut last = None;
        for look in 0..16u64 {
            ids.mouths
                .as_mut()
                .unwrap()
                .set_heard(crate::own_speech::Heard::listening(Some(0)));
            let open = if look % 2 == 0 { 0.003 } else { 0.006 };
            let seen = message(&looks, &[Some(open)], PICTURE, &mut ids, look * 250_000);
            if look == 0 {
                assert!(seen.faces.is_empty());
                continue;
            }
            let said = seen.faces[0].speaking.unwrap();
            assert!(
                said.state != pai_msgs::SpeakingState::Yes
                    || said.from == Some(pai_msgs::SpeakingFrom::Heard),
                "{look}: {said:?}"
            );
            last = Some(seen);
        }
        let said = last.unwrap().faces[0].speaking.unwrap();
        assert_eq!(said.state, pai_msgs::SpeakingState::Yes);
        assert_eq!(said.from, Some(pai_msgs::SpeakingFrom::Heard));
        // Two near faces: nobody is alone, so nothing is guessed.
        let mut two = Ids {
            mouths: Some(speaking::Mouths::heard_for_tests(true)),
            ..Ids::default()
        };
        let both = [looks[0], face(20.0, 120.0, 160.0, 200.0, 0.0)];
        for look in 0..16u64 {
            two.mouths
                .as_mut()
                .unwrap()
                .set_heard(crate::own_speech::Heard::listening(Some(0)));
            let open = if look % 2 == 0 { 0.003 } else { 0.006 };
            let seen = message(
                &both,
                &[Some(open), Some(open)],
                PICTURE,
                &mut two,
                look * 250_000,
            );
            assert!(seen.faces.iter().all(|face| {
                face.speaking
                    .is_none_or(|said| said.from != Some(pai_msgs::SpeakingFrom::Heard))
            }));
        }
    }

    /// #9157: `BusOut::set_heard` reaches the speaking read: with HEARD,
    /// a talking face reads speaking only while a line is heard.
    #[test]
    fn a_line_heard_reaches_the_speaking_read() {
        let root = std::path::PathBuf::from(format!("/tmp/lelh-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let looks = [face(240.0, 120.0, 160.0, 200.0, 0.0)];
        let talking = [0.003, 0.03, 0.004, 0.022, 0.002, 0.035];
        for heard in [true, false] {
            let mut output = BusOut::on(&bus).unwrap();
            output.ids.mouths = Some(speaking::Mouths::heard_for_tests(false));
            let mut seen_talking = false;
            for look in 0..16u64 {
                output.set_heard(crate::own_speech::Heard::listening(heard.then_some(0)));
                output.saw(
                    &looks,
                    &[Some(talking[look as usize % talking.len()])],
                    PICTURE,
                    look * 250_000,
                );
                seen_talking |= output.said_speaking().1 > 0;
            }
            assert_eq!(seen_talking, heard, "a line heard: {heard}");
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// #9827's HOLD P2-2: the faces Light-ASD crops are the last look's
    /// faces at least `who::NEAR_ENOUGH` tall (a box's clamped height, 48 of
    /// 480 px is in, 47 is not), each with its passing id and its box as
    /// shares of the frame; a face still kept as seen but not in the last
    /// look is not among them.
    #[test]
    fn the_faces_light_asd_crops_are_the_last_looks_near_ones() {
        let root = std::path::PathBuf::from(format!("/tmp/lenf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let bus = Bus::new(&root).unwrap();
        let mut output = BusOut::on(&bus).unwrap();
        let near = face(240.0, 120.0, 160.0, 200.0, 0.0);
        let far = face(500.0, 40.0, 30.0, 40.0, 0.0);
        let at_bar = face(20.0, 0.0, 40.0, 48.0, 0.0);
        let under = face(100.0, 400.0, 40.0, 47.0, 0.0);
        output.saw(&[far, near, at_bar, under], &[None; 4], PICTURE, 0);
        let ids: Vec<u32> = (0..4).map(|index| output.id_at(index).unwrap()).collect();
        assert_eq!(
            output.near_faces(),
            vec![
                (ids[1], edges(&near, PICTURE)),
                (ids[2], edges(&at_bar, PICTURE)),
            ]
        );
        // The near face moved a little: the same id, its new box.
        let moved = face(250.0, 124.0, 160.0, 200.0, 0.0);
        output.saw(&[far, moved], &[None; 2], PICTURE, 250_000);
        assert_eq!(output.near_faces(), vec![(ids[1], edges(&moved, PICTURE))]);
        // Gone from the look, though its id is kept a while: none near.
        output.saw(&[far], &[None], PICTURE, 500_000);
        assert!(output.near_faces().is_empty());
        output.saw(&[], &[], PICTURE, 750_000);
        assert!(output.near_faces().is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn speaking_is_said_only_when_asked_for() {
        let looks = [
            face(240.0, 120.0, 160.0, 200.0, 0.0),
            face(40.0, 100.0, 120.0, 150.0, 0.0),
        ];
        let mut off = Ids::default();
        let text = serde_json::to_string(&message(&looks, &[], PICTURE, &mut off, 0)).unwrap();
        assert!(!text.contains("speaking"), "{text}");
        // A passing id is found where the detector put its face (#2270).
        let first = off.last[1];
        let moved = [looks[1], looks[0]];
        message(&moved, &[], PICTURE, &mut off, 100_000);
        assert_eq!(off.index_of(first), Some(0));
        assert_eq!(off.index_of(first + 100), None);
        let mut on = Ids {
            mouths: Some(speaking::Mouths::default()),
            ..Ids::default()
        };
        for look in 0..2u64 {
            let seen = message(&looks, &[], PICTURE, &mut on, look * 150_000);
            if look == 0 {
                assert!(seen.faces.is_empty());
                continue;
            }
            assert_eq!(seen.faces.len(), 2);
            for tracked in &seen.faces {
                // New faces: too few looks to tell yet.
                let said = tracked.speaking.expect("judged");
                assert_eq!(said.state, pai_msgs::SpeakingState::Unknown);
            }
            let text = serde_json::to_string(&seen).unwrap();
            assert_eq!(text.matches("\"speaking\":").count(), 2, "{text}");
        }
    }

    /// #1670: with familiarity on, each recognition says the level of the
    /// remembered person at the lamp, or none, from the eyes, good for five
    /// seconds; without it, nothing is said. No name is in it.
    #[test]
    fn how_familiar_the_person_at_the_lamp_is_is_said_only_when_switched_on() {
        let root = std::path::PathBuf::from(format!("/tmp/lef-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut hears = bus
            .subscribe_typed(HumanFamiliar::TOPIC, "test", HumanFamiliar::TYPE)
            .unwrap();
        let mut out = BusOut::on(&bus).unwrap();
        out.familiar(Some(FamiliarLevel::Close), 1_000_000);
        assert!(hears.recv(Duration::ZERO).unwrap().is_none());
        out.say_familiar(&bus).unwrap();
        out.familiar(Some(FamiliarLevel::Regular), 2_000_000);
        out.familiar(None, 4_000_000);
        let mut said = Vec::new();
        while let Some(message) = hears.recv(Duration::ZERO).unwrap() {
            assert_eq!(message.header.source, "eyes");
            assert_eq!(message.header.expires_ms, Some(5_000));
            let text = String::from_utf8_lossy(&message.payload).into_owned();
            assert!(!text.contains("name"), "{text}");
            said.push(message.parse::<HumanFamiliar>().unwrap().level);
        }
        assert_eq!(said, [Some(FamiliarLevel::Regular), None]);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// #10529: with the activity read on, each read says a kind and a
    /// confidence, from the eyes, good for 15 seconds; without it, nothing
    /// is said, and the journal's line names the topic only when it is.
    #[test]
    fn what_the_person_at_the_desk_is_doing_is_said_only_when_switched_on() {
        use pai_msgs::DoingNow;
        let root = std::path::PathBuf::from(format!("/tmp/ldn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut hears = bus
            .subscribe_typed(HumanDoingNow::TOPIC, "test", HumanDoingNow::TYPE)
            .unwrap();
        let mut out = BusOut::on(&bus).unwrap();
        let read = |doing, confidence| HumanDoingNow { doing, confidence };
        out.doing_now(read(DoingNow::Reading, 0.9), 1_000_000);
        assert!(hears.recv(Duration::ZERO).unwrap().is_none());
        assert!(!out.said().contains(HumanDoingNow::TOPIC));
        out.say_doing_now(&bus).unwrap();
        assert!(out.says_doing_now() && out.said().contains(HumanDoingNow::TOPIC));
        out.doing_now(read(DoingNow::OnACall, 0.6), 2_000_000);
        out.doing_now(read(DoingNow::None, 0.4), 7_000_000);
        let mut said = Vec::new();
        while let Some(message) = hears.recv(Duration::ZERO).unwrap() {
            assert_eq!(message.header.source, "eyes");
            assert_eq!(message.header.expires_ms, Some(15_000));
            let text = String::from_utf8_lossy(&message.payload).into_owned();
            // A kind and a confidence: nothing else.
            assert_eq!(text.matches(':').count(), 2, "{text}");
            said.push(message.parse::<HumanDoingNow>().unwrap());
        }
        assert_eq!(
            said,
            [read(DoingNow::OnACall, 0.6), read(DoingNow::None, 0.4)]
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
