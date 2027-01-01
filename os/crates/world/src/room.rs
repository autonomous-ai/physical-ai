//! What the lamp knows of the place it stands in ([`pai_msgs::RoomKnown`], contract 0.601): the directions it has looked in and the things its looks have found there. It puts together what the looks
//! said and judges nothing.
//!
//! - **A place is a direction and not a stand of the head.** A look belongs to one it knows where the middle of each of the two lies in the other's picture; so the same desk from a little
//!   beside is the same desk (Quiet on #13331, 31 December: by the stand 24 of 34 "new" places weren't).
//! - **A thing is the same one** where a look at the same direction, or at one that overlaps it, names it by words of which one name has all that the other has: "the red cup" and "a small red
//!   cup". By another word for it, "a mug", it is a second one: then it is taken for new once too often, and nothing is lost.
//! - **Nobody stands in it.** What a look says of people it says to `happened`, beside what the senses have.
//! - **A forget takes every thing,** as nobody can tell which has what was forgotten. The directions stay: there are no words in them.
use pai_msgs::{LookAt, LookedLast, RoomKnown, RoomPlace, RoomThing};
use std::collections::BTreeMap;

/// As long as the thinking keeps its own descriptions of a day (`pai-thought`'s `seen::KEEPS_MS`): what no look has spoken of since goes.
const KEEPS_MS: u64 = 24 * 60 * 60 * 1000;
/// How far apart, in pictures, the middles of two may lie for a thing in the one to be the thing in the other: as long as the two have anything in common.
const SAME_THING_WITHIN: f32 = 1.0;
/// The same for a place: each one's middle lies in the other's picture. So places need no letting go: one that is new lies further than this from all
/// there are, and with every joint through its whole turn there is room for 148 of them, some 10 kB; 53 while the aim stays within one turn up and down.
const SAME_PLACE_WITHIN: f32 = 0.5;
/// The room goes over the bus in one piece. Of more than this, in bytes of words, the one spoken of longest ago goes first, a gone one before one that is there.
const MOST_BYTES: usize = 32 * 1024;

#[derive(Clone, Debug, Default)]
pub(crate) struct Kept {
    room: RoomKnown,
    /// Where it looks now, and when it last did, on both clocks.
    now: Option<(u32, u64, u64)>,
    /// The newest forget memory told of, by its own time: a look asked before it says nothing here.
    forgot_us: u64,
    /// Of each thing that stands there: the picture since which it does, by the look's own time.
    stands_us: BTreeMap<u32, u64>,
}

impl Kept {
    /// A look that has its answer. `wall_ms`: when its picture was taken, on the wall clock.
    pub(crate) fn looked(&mut self, look: &LookAt, wall_ms: u64) {
        if self.now.is_some_and(|(_, at_us, _)| at_us > look.at_us) {
            return;
        }
        let before = self.room.clone();
        let place = self.place(look, wall_ms);
        if let Some((was, _, looked_ms)) = self.now
            && was != place
        {
            self.leaves(was, looked_ms);
        }
        self.now = Some((place, look.at_us, wall_ms));
        if look.forgot_us.unwrap_or(0) >= self.forgot_us {
            for (how, what, lies) in look.thing.as_deref().into_iter().flat_map(parts) {
                self.finds(look, (how, what, lies), place, wall_ms);
            }
        }
        self.lets_go(wall_ms);
        let known: Vec<u32> = self.room.things.iter().map(|thing| thing.n).collect();
        self.stands_us.retain(|n, _| known.contains(n));
        self.changed(&before);
    }

    /// Memory told of a forget at `told_us`.
    pub(crate) fn forgets(&mut self, told_us: u64) {
        let before = self.room.clone();
        self.forgot_us = self.forgot_us.max(told_us);
        self.room.things.clear();
        self.stands_us.clear();
        self.changed(&before);
    }

    /// The room as an earlier start last said it. What it had of things goes where a forget may have come since.
    pub(crate) fn take_up(&mut self, room: RoomKnown, nothing_forgotten: bool) {
        self.room = room;
        if !nothing_forgotten {
            self.forgets(self.forgot_us);
        }
    }

    pub(crate) fn room(&self) -> &RoomKnown {
        &self.room
    }

    pub(crate) fn last(&self) -> Option<LookedLast> {
        let (place, looked_us, _) = self.now?;
        Some(LookedLast {
            n: self.room.n,
            place,
            looked_us,
        })
    }

    fn changed(&mut self, before: &RoomKnown) {
        self.room.n += u64::from(self.room != *before);
    }

    fn place(&mut self, look: &LookAt, wall_ms: u64) -> u32 {
        let at = look.pose.map(|pose| pose.aims());
        let known = (self.room.places.iter())
            .filter_map(|place| Some((apart(place.at, at)?, place.n)))
            .filter(|(apart, _)| *apart <= SAME_PLACE_WITHIN)
            .min_by(|(one, _), (other, _)| one.total_cmp(other));
        if let Some((_, n)) = known {
            return n;
        }
        let n = self.room.places.last().map_or(1, |place| place.n + 1);
        self.room.places.push(RoomPlace {
            n,
            at,
            since_ms: wall_ms,
            looked_ms: wall_ms,
        });
        n
    }

    fn leaves(&mut self, n: u32, looked_ms: u64) {
        if let Some(place) = self.room.places.iter_mut().find(|place| place.n == n) {
            place.looked_ms = place.looked_ms.max(looked_ms);
        }
    }

    fn finds(
        &mut self,
        look: &LookAt,
        (how, what, lies): (How, &str, &str),
        place: u32,
        wall_ms: u64,
    ) {
        let gone = how == How::Gone;
        let same = (self.room.things.iter())
            .rposition(|thing| self.overlap(thing.place, place) && is_same(&thing.what, what))
            // What stood there in the older picture can't be new: "a box" beside the red box is a second one, and said to be the first it would be hidden. But a cup that
            // came since that picture is new in each direction it is seen from, and still one cup. One that had gone is back.
            .filter(|at| {
                let thing = &self.room.things[*at];
                let stood =
                    |older: u64| (self.stands_us.get(&thing.n)).is_none_or(|since| *since <= older);
                how != How::New || thing.gone || !look.since_us.is_some_and(stood)
            });
        let Some(at) = same else {
            let n = self.room.things.last().map_or(1, |thing| thing.n + 1);
            // One first spoken of as moved had stood there all along (Quiet on #13331).
            let since = if how == How::New { look.at_us } else { 0 };
            self.stands_us.insert(n, since);
            self.room.things.push(RoomThing {
                n,
                what: what.to_owned(),
                lies: lies.to_owned(),
                place,
                gone,
                since_ms: wall_ms,
                older: how != How::New,
                told_ms: wall_ms,
            });
            return;
        };
        let thing = &mut self.room.things[at];
        if thing.gone && !gone {
            self.stands_us.insert(thing.n, look.at_us);
        }
        // The shorter name is the thing's own: "moved, red box from the left to the right" has its way in it.
        if what.len() < thing.what.len() {
            thing.what = what.to_owned();
        }
        if !lies.is_empty() {
            thing.lies = lies.to_owned();
        }
        (thing.place, thing.gone) = (place, gone);
        thing.told_ms = thing.told_ms.max(wall_ms);
    }

    /// Whether the pictures of two places have anything in common.
    fn overlap(&self, one: u32, other: u32) -> bool {
        let at =
            |n: u32| (self.room.places.iter().find(|place| place.n == n)).map(|place| place.at);
        one == other
            || (at(one).zip(at(other)))
                .and_then(|(one, other)| apart(one, other))
                .is_some_and(|apart| apart < SAME_THING_WITHIN)
    }

    fn lets_go(&mut self, now_ms: u64) {
        (self.room.things).retain(|thing| now_ms.saturating_sub(thing.told_ms) < KEEPS_MS);
        let bytes = |thing: &RoomThing| thing.what.len() + thing.lies.len();
        while self.room.things.iter().map(bytes).sum::<usize>() > MOST_BYTES {
            let oldest = (self.room.things.iter().enumerate())
                .min_by_key(|(_, thing)| (!thing.gone, thing.told_ms))
                .map(|(at, _)| at);
            let Some(oldest) = oldest else { return };
            self.room.things.remove(oldest);
        }
    }
}

/// How far the middles of two pictures lie apart, in pictures, the wider way of the two. A body that doesn't say how it stands has one place.
fn apart(one: Option<[f32; 2]>, other: Option<[f32; 2]>) -> Option<f32> {
    match (one, other) {
        (Some(one), Some(other)) => Some((one[0] - other[0]).abs().max((one[1] - other[1]).abs())),
        (None, None) => Some(0.0),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    New,
    Gone,
    /// It lies somewhere else, or is open, lit or done now.
    Other,
}

/// What a look's line on a thing says: how, which, and where, for each thing in it ("gone, a mug, by the lamp; new, a book, on the left").
fn parts(line: &str) -> impl Iterator<Item = (How, &str, &str)> {
    line.split(';').filter_map(|part| {
        let part = part.trim_matches(|c: char| !c.is_alphanumeric());
        let (how, rest) = part.split_once(|c: char| !c.is_alphanumeric())?;
        let how = match how.to_ascii_lowercase().as_str() {
            "new" => How::New,
            "gone" => How::Gone,
            "moved" | "changed" => How::Other,
            _ => return None,
        };
        let (what, lies) = rest.split_once(',').unwrap_or((rest, ""));
        let bare = |text: &'_ str| text.trim_matches(|c: char| !c.is_alphanumeric()).len();
        (bare(what) > 0).then_some((how, trimmed(what), trimmed(lies)))
    })
}

fn trimmed(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | '.' | '"' | '*'))
}

/// Whether two names are of one thing: all that the shorter says the longer says too, but for the article before it.
fn is_same(one: &str, other: &str) -> bool {
    let (one, other) = (words(one), words(other));
    let (short, long) = if one.len() <= other.len() {
        (&one, &other)
    } else {
        (&other, &one)
    };
    !short.is_empty() && short.iter().all(|word| long.contains(word))
}

fn words(name: &str) -> Vec<String> {
    (name.split(|c: char| !c.is_alphanumeric()))
        .map(str::to_lowercase)
        .filter(|word| !matches!(word.as_str(), "" | "a" | "an" | "the"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::head_settle::Pose;

    /// Turned to the right by so many pictures' widths.
    fn turned(widths: f64) -> Pose {
        let level = |base_yaw: f64| Pose {
            base_yaw,
            shoulder: 0.2,
            elbow: 0.4,
            head_roll: 0.0,
            head_pitch: 0.1,
        };
        let one = f64::from(level(1.0).aims()[0] - level(0.0).aims()[0]);
        level(widths / one)
    }

    fn look(second: u64, widths: f64, thing: &str) -> LookAt {
        LookAt {
            at_us: second * 1_000_000,
            since_us: None,
            pose: Some(turned(widths)),
            thing: Some(thing.to_owned()).filter(|thing| !thing.is_empty()),
            forgot_us: None,
        }
    }

    fn after(looks: &[(u64, f64, &str)]) -> Kept {
        let mut kept = Kept::default();
        for (at, (second, widths, thing)) in looks.iter().enumerate() {
            // As the thinking has it: the older picture is the last one of that direction.
            let older = looks[..at].iter().rev().find(|(_, was, _)| was == widths);
            let look = LookAt {
                since_us: older.map(|(second, ..)| second * 1_000_000),
                ..look(*second, *widths, thing)
            };
            look.check().unwrap();
            kept.looked(&look, second * 1_000);
            kept.room.check().unwrap();
        }
        kept
    }

    fn things(kept: &Kept) -> Vec<(&str, bool, bool)> {
        let told = |thing: &'_ RoomThing| (thing.gone, thing.is_first_seen());
        (kept.room.things.iter())
            .map(|thing| (thing.what.as_str(), told(thing).0, told(thing).1))
            .collect()
    }

    /// The head goes a little beside and back, as each act of its own has it do: that is the desk it knows. Another corner is another place.
    #[test]
    fn a_place_is_a_direction() {
        let kept = after(&[
            (1, 0.0, ""),
            (2, 0.1, ""),
            (3, -0.2, ""),
            (4, 1.4, ""),
            (5, 0.05, ""),
        ]);
        let places: Vec<_> = (kept.room.places.iter())
            .map(|place| (place.n, place.since_ms, place.looked_ms))
            .collect();
        // Of the one it looks at now the last look stands beside the room.
        assert_eq!(places, [(1, 1_000, 3_000), (2, 4_000, 4_000)]);
        let last = kept.last().unwrap();
        assert_eq!(
            (last.place, last.looked_us, last.n),
            (1, 5_000_000, kept.room.n)
        );
    }

    /// That it looked once more and all was as before changes nothing: whoever has the room by its number needn't ask again.
    #[test]
    fn a_look_that_finds_nothing_leaves_the_number() {
        let mut kept = after(&[(1, 0.0, ""), (2, 0.0, "new, a red cup, at the left")]);
        let n = kept.room.n;
        kept.looked(&look(3, 0.0, ""), 3_000);
        assert_eq!(
            (kept.room.n, kept.last().unwrap().looked_us),
            (n, 3_000_000)
        );
        kept.looked(&look(4, 0.0, "gone, the red cup"), 4_000);
        assert_eq!(kept.room.n, n + 1);
    }

    #[test]
    fn a_cup_that_is_back_is_no_new_one() {
        let new = "new, a red cup, at the left";
        assert_eq!(
            things(&after(&[(1, 0.0, ""), (2, 0.0, new)])),
            [("a red cup", false, true)]
        );
        let looks = [
            (1, 0.0, ""),
            (2, 0.0, new),
            (3, 0.0, "gone, the red cup, at the left"),
            // From a little beside.
            (4, 0.6, "new, a small red cup, by the lamp"),
        ];
        let back = after(&looks);
        assert_eq!(things(&back), [("a red cup", false, false)]);
        let thing = &back.room.things[0];
        assert_eq!(
            (thing.since_ms, thing.told_ms, thing.lies.as_str()),
            (2_000, 4_000, "by the lamp")
        );
        assert_eq!(things(&after(&looks[..3])), [("a red cup", true, false)]);
        // In another corner it is another cup, and so is a blue one, or one it has another word for.
        for other in [
            (4, 1.7, new),
            (4, 0.0, "new, a blue cup"),
            (4, 0.0, "new, a mug"),
        ] {
            let mut looks = looks[..3].to_vec();
            looks.push(other);
            assert_eq!(things(&after(&looks)).len(), 2, "{other:?}");
        }
    }

    /// A second box is put beside the first. Once one of them goes, the newest that its name fits is the one.
    #[test]
    fn what_is_new_beside_one_that_stands_there_is_another() {
        let mut looks = vec![
            (1, 0.0, ""),
            (2, 0.0, "new, a red box, at the left"),
            (3, 0.0, "new, a box, at the right"),
        ];
        let both = [("a red box", false, true), ("a box", false, true)];
        assert_eq!(things(&after(&looks)), both);
        looks.push((4, 0.0, "moved, the box, to the middle"));
        looks.push((5, 0.0, "gone, the box"));
        looks.push((6, 0.0, "new, a box, at the right"));
        let kept = after(&looks);
        assert_eq!(
            things(&kept),
            [("a red box", false, true), ("a box", false, false)]
        );
        assert_eq!(kept.room.things[1].since_ms, 3_000);
    }

    /// A cup is put down, and the head has turned a little: the older picture there is from before the cup, so it's called new once more, and is the same.
    #[test]
    fn what_came_since_the_older_picture_is_one_from_wherever_it_is_seen() {
        let mut looks = vec![
            (1, 0.0, ""),
            (2, 0.8, ""),
            (3, 0.0, "new, a cup, in the middle"),
            (4, 0.8, "new, a cup, at the left"),
        ];
        assert_eq!(things(&after(&looks)), [("a cup", false, false)]);
        // From here on the older picture shows the first, so the next is another.
        looks.push((5, 0.8, "new, a cup, at the right"));
        assert_eq!(things(&after(&looks)).len(), 2);
    }

    /// A box nobody had spoken of is moved. It stood in every older picture, so one called new from beside is another.
    #[test]
    fn what_was_first_spoken_of_as_moved_had_stood_there() {
        let looks = [
            (1, 0.0, ""),
            (2, 0.8, ""),
            (3, 0.0, "moved, the box, to the middle"),
            (4, 0.8, "new, a box, at the left"),
        ];
        assert_eq!(
            things(&after(&looks)),
            [("the box", false, false), ("a box", false, true)]
        );
    }

    /// What was there before anybody spoke of it isn't new because it is spoken of.
    #[test]
    fn what_goes_or_moves_had_been_there() {
        let kept = after(&[
            (1, 0.0, "gone, a mug, by the lamp; new, a book, on the left"),
            (2, 0.0, "moved, the plant from the left to the right"),
            (3, 0.0, "changed, the screen, lit now"),
        ]);
        let first: Vec<_> = things(&kept).iter().map(|(.., first)| *first).collect();
        assert_eq!(first, [false, true, false, false]);
        assert_eq!(kept.room.things[0].lies, "by the lamp");
        // Its way isn't its name, once a look has the name alone.
        let mut kept = kept;
        kept.looked(&look(4, 0.0, "gone, the plant"), 4_000);
        assert_eq!(kept.room.things[2].what, "the plant");
        assert_eq!(things(&kept).len(), 4);
    }

    #[test]
    fn a_forget_takes_the_things_and_what_was_on_its_way() {
        let mut kept = after(&[(1, 0.0, "new, a letter, at the left")]);
        kept.forgets(5_000_000);
        assert!(kept.room.things.is_empty() && kept.room.places.len() == 1);
        // Asked before the mind knew of it.
        kept.looked(&look(6, 0.0, "gone, the letter"), 6_000);
        assert!(kept.room.things.is_empty());
        let knows = LookAt {
            forgot_us: Some(5_000_000),
            ..look(7, 0.0, "new, a cup")
        };
        kept.looked(&knows, 7_000);
        assert_eq!(things(&kept), [("a cup", false, true)]);
    }

    /// A lamp that has looked everywhere its joints could ever turn it, again and again, knows no more places than fit there.
    #[test]
    fn places_are_as_many_as_fit_and_no_more() {
        let mut kept = Kept::default();
        let mut seed = 7_u64;
        let mut any = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            ((seed >> 33) as f64 / f64::from(1_u32 << 31) - 0.5) * std::f64::consts::TAU
        };
        for second in 1..=20_000 {
            let pose = Pose {
                base_yaw: any(),
                shoulder: any(),
                elbow: any(),
                head_roll: any(),
                head_pitch: any(),
            };
            let look = LookAt {
                pose: Some(pose),
                ..look(second, 0.0, "")
            };
            kept.looked(&look, second * 1_000);
        }
        let known = kept.room().places.len();
        assert!((40..=148).contains(&known), "{known}");
        let bytes = serde_json::to_vec(kept.room()).unwrap().len();
        assert!(bytes < 148 * 80, "{known} places, {bytes} bytes");
        eprintln!("{known} places, {bytes} bytes");
    }

    #[test]
    fn a_day_and_one_message_is_all_it_keeps() {
        let mut kept = after(&[(1, 0.0, "new, a cup")]);
        kept.looked(&look(2, 0.0, ""), KEEPS_MS + 1_000);
        assert!(kept.room.things.is_empty());
        let mut kept = Kept::default();
        for n in 0..400_u64 {
            let name = format!("new, thing {n}, {}", "somewhere ".repeat(12));
            kept.looked(&look(n + 1, 0.0, &name), n + 1);
        }
        let bytes = serde_json::to_vec(&kept.room).unwrap().len();
        assert!(bytes < 60_000 && kept.room.things.len() > 200, "{bytes}");
        assert_eq!(kept.room.things.last().unwrap().what, "thing 399");
    }

    /// What is no line of the look's form names nothing, and a body that doesn't say how it stands has one place.
    #[test]
    fn what_cannot_be_read_is_no_thing() {
        let none = ["a red cup", "new", "new, ", "nothing", "", "came, a man"];
        for line in none {
            assert_eq!(parts(line).count(), 0, "{line}");
        }
        let mut kept = Kept::default();
        for second in [1, 2] {
            let look = LookAt {
                pose: None,
                ..look(second, 0.0, "")
            };
            kept.looked(&look, second * 1_000);
        }
        assert_eq!((kept.room.places.len(), kept.room.places[0].at), (1, None));
    }
}
