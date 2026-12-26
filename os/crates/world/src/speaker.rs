//! Who said a line: the hearing has its sound and the eyes have the faces, and nobody else has both.
//! The eyes tell once a second how well each near face's lips fit the sound (`LipsRead`, contract
//! 0.354). Over the seconds of a line, the one whose lips fit it said it, clearly better than anybody
//! else in view. Somebody in view who wasn't read may have said it. A line under the wrong name does
//! more harm than one under none.
use pai_msgs::{FacedLooks, Faces, LipsRead, PersonSlot, WorldView};
use std::collections::VecDeque;

/// Longer than any line.
const KEPT_US: u64 = 30_000_000;
/// What one read of the lips covers.
const SECOND_US: u64 = 1_000_000;
/// Lips that fit a line this well, on the mean of its seconds, said it. Counted on lines of two people in
/// view in two recorded meetings, and of one before a television (docs/world.md).
const SAID_IT: f32 = -0.75;
/// And this much better than anybody else's in view.
const AHEAD: f32 = 0.75;
/// Under this they didn't: the eyes' own bar for a mouth that moves to somebody else's words
/// (`SPAN_ASD_VETO`).
const DID_NOT: f32 = -1.75;
/// More lines than wait for their judgment at once.
const LINES_KEPT: usize = crate::PENDING_MOST;

/// Who the eyes saw saying a line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SaidBy {
    /// The eyes' own id of their face as they said it, and their place among the people in view: none
    /// once they have left, as it is somebody else's then.
    Face(String, Option<PersonSlot>),
    /// Nobody in view: none was there, or nobody's lips fit it.
    Unseen,
    /// Somebody was in view, and it can't be told whether it was them.
    #[default]
    NotKnown,
}

/// A face in view, and how its lips fit the sound.
#[derive(Clone, Debug)]
pub struct Mouth {
    /// The eyes' own id of the face now.
    pub id: String,
    /// The face, as the eyes tell it: the first of the ids that follow each other. Whose it is, is asked
    /// when a line is judged: by then more is known than as it was seen.
    pub face: String,
    /// The newest second read of it, told again in each look until the next.
    pub lips: Option<LipsRead>,
}

#[derive(Clone, Debug)]
struct Look {
    at_us: u64,
    /// The faces in view, nearest first.
    faces: Vec<Mouth>,
}

/// One second of somebody's lips against the sound.
#[derive(Clone, Debug)]
struct Read {
    /// The eyes' own id of the face as it was read.
    id: String,
    face: String,
    lips: LipsRead,
}

/// A line, and who said it.
#[derive(Clone, Debug)]
struct Said {
    line: String,
    start_us: u64,
    end_us: u64,
    by: SaidBy,
}

/// How much of the second that ended at `second_us` was said from `start_us` to `end_us`.
fn shared(second_us: u64, start_us: u64, end_us: u64) -> u64 {
    let from = start_us.max(second_us.saturating_sub(SECOND_US));
    end_us.min(second_us).saturating_sub(from)
}

#[derive(Clone, Debug, Default)]
pub struct Mouths {
    looks: VecDeque<Look>,
    /// Each second once, however many looks told it.
    reads: VecDeque<Read>,
    /// When somebody was turned to the lamp.
    faced: FacedLooks,
    /// The newest lines.
    lines: VecDeque<Said>,
    /// When the camera last shut or the eyes began again: nothing seen before counts any more.
    blind_us: u64,
}

impl Mouths {
    /// `faces`, nearest first, as the eyes gave them in `look`.
    pub fn look(&mut self, look: &Faces, faces: Vec<Mouth>, at_us: u64) {
        self.faced.look(look, at_us);
        while (self.looks.front()).is_some_and(|look| at_us.saturating_sub(look.at_us) > KEPT_US) {
            self.looks.pop_front();
        }
        while (self.reads.front())
            .is_some_and(|read| at_us.saturating_sub(read.lips.end_us) > KEPT_US)
        {
            self.reads.pop_front();
        }
        for face in &faces {
            let Some(lips) = face.lips else { continue };
            let told = |read: &Read| read.face == face.face && read.lips.end_us == lips.end_us;
            if !self.reads.iter().any(told) {
                let (id, face) = (face.id.clone(), face.face.clone());
                self.reads.push_back(Read { id, face, lips });
            }
        }
        self.looks.push_back(Look { at_us, faces });
    }

    /// The camera shut, or the eyes began again, at `at_us`: an id from before is nobody's, and of a line
    /// said meanwhile nobody can tell who said it.
    pub fn forget(&mut self, at_us: u64) {
        self.looks.clear();
        self.reads.clear();
        self.lines.clear();
        self.faced = FacedLooks::default();
        self.blind_us = at_us;
    }

    /// `line` was said from `start_us` to `end_us`, or is being said and got so far. `whose` tells which
    /// faces are one person's, by what is known of them now.
    pub fn saying(
        &mut self,
        line: &str,
        start_us: u64,
        end_us: u64,
        whose: impl Fn(&str) -> String,
    ) {
        let by = self.by(line, start_us, end_us, whose);
        self.said(line, start_us, end_us, by);
    }

    /// `by` said `line`.
    pub fn said(&mut self, line: &str, start_us: u64, end_us: u64, by: SaidBy) {
        let line = line.to_owned();
        let said = Said {
            line,
            start_us,
            end_us,
            by,
        };
        if let Some(was) = self.lines.iter_mut().find(|was| was.line == said.line) {
            *was = said;
            return;
        }
        if self.lines.len() == LINES_KEPT {
            self.lines.pop_front();
        }
        self.lines.push_back(said);
    }

    pub fn said_by(&self, line: &str) -> Option<&SaidBy> {
        Some(&self.lines.iter().find(|said| said.line == line)?.by)
    }

    /// Whether somebody was turned to the lamp as a line was said.
    pub fn faced(&self, start_us: u64, end_us: u64) -> bool {
        self.faced.during(start_us, end_us)
    }

    /// The seconds whose sound is `line`'s, said from `start_us` to `end_us`: half of the second or more, or
    /// half of a line shorter than one, and more than any other line has of it. How well lips fit a
    /// second tells of whoever spoke for most of it.
    fn seconds(&self, line: &str, start_us: u64, end_us: u64) -> impl Fn(&Read) -> bool {
        let half_us = SECOND_US.min(end_us.saturating_sub(start_us)) / 2;
        move |read| {
            let its = shared(read.lips.end_us, start_us, end_us);
            let mut others = self.lines.iter().filter(|said| said.line != line);
            its > 0
                && its >= half_us
                && others.all(|said| shared(read.lips.end_us, said.start_us, said.end_us) < its)
        }
    }

    /// Who the eyes saw saying `line`, from `start_us` to `end_us`.
    fn by(&self, line: &str, start_us: u64, end_us: u64, whose: impl Fn(&str) -> String) -> SaidBy {
        if start_us <= self.blind_us {
            return SaidBy::NotKnown;
        }
        // A short line may have no look of its own: whoever was there just before is there still.
        let from_us = start_us.saturating_sub(pai_msgs::FACED_BEFORE_US);
        let since = |from_us: u64| {
            let looks = self.looks.iter();
            looks.filter(move |look| (from_us..=end_us).contains(&look.at_us))
        };
        if since(from_us).all(|look| look.faces.is_empty()) {
            return SaidBy::Unseen;
        }
        let mut looks: Vec<&Look> = since(start_us).collect();
        if looks.is_empty() {
            looks = since(from_us).collect();
        }
        let of = |look: &Look, person: &str| {
            let place = look
                .faces
                .iter()
                .position(|seen| whose(&seen.face) == person)?;
            Some((look.faces[place].id.clone(), place))
        };
        // Whoever was out of view for more than half of it can't be told to have said it.
        let mut people: Vec<String> = Vec::new();
        for face in looks.iter().flat_map(|look| &look.faces) {
            let person = whose(&face.face);
            let seen = looks.iter().filter(|look| of(look, &person).is_some());
            if !people.contains(&person) && seen.count() * 2 >= looks.len() {
                people.push(person);
            }
        }
        let its = self.seconds(line, start_us, end_us);
        // A second told under two ids of one person counts once.
        let fit = |person: &str| {
            let mut fits: Vec<LipsRead> = Vec::new();
            for read in self.reads.iter().filter(|read| its(read)) {
                let told = fits.iter().any(|fit| fit.end_us == read.lips.end_us);
                if !told && whose(&read.face) == person {
                    fits.push(read.lips);
                }
            }
            let sum: f32 = fits.iter().map(|lips| lips.fit).sum();
            (!fits.is_empty()).then(|| sum / fits.len() as f32)
        };
        let fits = people.iter().map(|person| Some((person, fit(person)?)));
        let Some(mut fits) = fits.collect::<Option<Vec<_>>>() else {
            return SaidBy::NotKnown;
        };
        fits.sort_by(|a, b| b.1.total_cmp(&a.1));
        match fits[..] {
            [(person, best), ref others @ ..]
                if best >= SAID_IT && others.iter().all(|(_, fit)| best - fit >= AHEAD) =>
            {
                // By the id their lips were last read under, and where they are now: whoever is in their
                // place at the end of it may have come as they left.
                let theirs = |read: &&Read| its(read) && whose(&read.face) == *person;
                let last = self.reads.iter().filter(theirs);
                let last = last.max_by_key(|read| read.lips.end_us);
                let now = self.looks.back().and_then(|look| of(look, person));
                let place = now.map(|(_, place)| place);
                let place = place.filter(|place| *place < WorldView::PEOPLE_MOST);
                last.map_or(SaidBy::NotKnown, |read| {
                    SaidBy::Face(
                        read.id.clone(),
                        place.and_then(|place| PersonSlot::try_from(place).ok()),
                    )
                })
            }
            [(_, best), ..] if best < DID_NOT => SaidBy::Unseen,
            _ => SaidBy::NotKnown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;
    /// A second in which lips fit the sound, one in which they move to something else, and one that
    /// could be either.
    const FITS: Option<f32> = Some(1.0);
    const NOT: Option<f32> = Some(-3.0);
    const HALF: Option<f32> = Some(-1.2);

    /// The looks and reads of the seconds that end at 9, 10, 11, 12 and 13 s, each told a second after it
    /// ended, in two looks. A line is said from 10 to 12 s: the third and fourth are its own.
    fn seen(seconds: [&[(&str, Option<f32>)]; 5]) -> Mouths {
        let mut mouths = Mouths::default();
        for (n, faces) in seconds.iter().enumerate() {
            let end_us = (9 + n as u64) * S;
            for at_us in [end_us + S, end_us + S + S / 2] {
                let faces = faces.iter().map(|(id, fit)| Mouth {
                    id: (*id).to_owned(),
                    face: (*id).to_owned(),
                    lips: fit.map(|fit| LipsRead { fit, end_us }),
                });
                let none = Faces { faces: Vec::new() };
                mouths.look(&none, faces.collect(), at_us);
            }
        }
        mouths
    }

    /// "f1b" is "f1", known again by a print or a name.
    fn whose(face: &str) -> String {
        face[..2].to_owned()
    }

    impl Mouths {
        fn told(&self, start_us: u64, end_us: u64) -> SaidBy {
            self.by("l-1", start_us, end_us, whose)
        }
    }

    /// The same faces all along, with what was read in the line's own two seconds.
    fn by(faces: &[(&str, [Option<f32>; 2])]) -> SaidBy {
        let of = |n: usize| faces.iter().map(move |(id, fits)| (*id, fits[n]));
        let (one, two): (Vec<_>, Vec<_>) = (of(0).collect(), of(1).collect());
        // Before and after it they all talk.
        let round: Vec<_> = faces.iter().map(|(id, _)| (*id, FITS)).collect();
        seen([&round, &round, &one, &two, &round]).told(10 * S, 12 * S)
    }

    #[test]
    fn the_one_whose_lips_fit_the_line_said_it_and_a_doubt_names_nobody() {
        let ana = |place| SaidBy::Face("f1".into(), Some(place));
        assert_eq!(by(&[("f1", [FITS, FITS])]), ana(0));
        // The other one sits nearer, and chews or listens.
        assert_eq!(by(&[("f2", [NOT, NOT]), ("f1", [FITS, FITS])]), ana(1));
        // One poor second leaves no doubt, a whole poor line does.
        assert_eq!(by(&[("f2", [NOT, NOT]), ("f1", [FITS, HALF])]), ana(1));
        let poor = by(&[("f2", [NOT, NOT]), ("f1", [HALF, HALF])]);
        assert_eq!(poor, SaidBy::NotKnown);
        // A cup hid their lips as they began (Rebrand, #12964): what was read after it tells.
        let cup = by(&[("f2", [NOT, NOT]), ("f1", [None, FITS])]);
        assert_eq!(cup, ana(1));
        // Both fit it as well: at once, or nobody can tell.
        let both = by(&[("f2", [FITS, FITS]), ("f1", [FITS, FITS])]);
        assert_eq!(both, SaidBy::NotKnown);
        // The other one wasn't read: it may have been them. Nor was anybody.
        let unread = by(&[("f2", [None, None]), ("f1", [FITS, FITS])]);
        assert_eq!(unread, SaidBy::NotKnown);
        assert_eq!(by(&[("f1", [None, None])]), SaidBy::NotKnown);
        // Nobody's lips fit it, or nobody is in view.
        let nobody = by(&[("f2", [NOT, NOT]), ("f1", [NOT, NOT])]);
        assert_eq!(nobody, SaidBy::Unseen);
        assert_eq!(seen([&[]; 5]).told(10 * S, 12 * S), SaidBy::Unseen);
        assert_eq!(Mouths::default().told(10 * S, 12 * S), SaidBy::Unseen);
    }

    /// Two take turns with no pause between their lines: each is told by its own seconds, though the
    /// reads come a second late and the other's lie right beside them.
    #[test]
    fn a_line_goes_by_its_own_seconds_alone() {
        let ana = [("f1", FITS), ("f2", NOT)];
        let bo = [("f1", NOT), ("f2", FITS)];
        let mouths = seen([&ana, &ana, &ana, &bo, &bo]);
        let said = |from: u64, to: u64| mouths.told(from * S / 10, to * S / 10);
        assert_eq!(said(90, 110), SaidBy::Face("f1".into(), Some(0)));
        assert_eq!(said(110, 130), SaidBy::Face("f2".into(), Some(1)));
        // Shorter than a second, and no longer than the half of one.
        assert_eq!(said(102, 107), SaidBy::Face("f1".into(), Some(0)));
        assert_eq!(said(112, 117), SaidBy::Face("f2".into(), Some(1)));
    }

    #[test]
    fn somebody_found_again_is_one_person_and_a_late_comer_said_nothing() {
        // Lost and found again in the middle of it: by the id they had at its end.
        let mouths = seen([
            &[("f1", FITS)],
            &[("f1", FITS)],
            &[("f1b", FITS)],
            &[("f1b", FITS)],
            &[("f1b", FITS)],
        ]);
        assert_eq!(
            mouths.told(10 * S, 13 * S),
            SaidBy::Face("f1b".into(), Some(0))
        );
        // Somebody comes into their place at its end, as the eyes take it: the words are not that id's.
        let ana = [("f1", FITS)];
        let mouths = seen([&ana, &ana, &ana, &[("f1b", None)], &[("f1b", None)]]);
        assert_eq!(
            mouths.told(10 * S, 13 * S),
            SaidBy::Face("f1".into(), Some(0))
        );
        // Somebody passes by at its end: they are no doubt about who said it.
        let ana = [("f1", FITS)];
        let passes = [("f1", FITS), ("f3", None)];
        let mouths = seen([&ana, &ana, &ana, &passes, &passes]);
        assert_eq!(
            mouths.told(10 * S, 13 * S),
            SaidBy::Face("f1".into(), Some(0))
        );
        // And with nobody else there, it can't be told.
        let mouths = seen([&[], &[], &[], &ana, &ana]);
        assert_eq!(mouths.told(10 * S, 13 * S), SaidBy::NotKnown);
    }

    /// A short answer right after somebody's words (Rebrand, #12964): the second it began in is mostly
    /// theirs, and says nothing of who gave it.
    #[test]
    fn a_second_tells_of_one_line_alone() {
        let ana = [("f1", FITS), ("f2", NOT)];
        let bo = [("f1", NOT), ("f2", FITS)];
        let mut mouths = seen([&ana, &ana, &ana, &bo, &bo]);
        let said = |mouths: &mut Mouths, line: &str, from: u64, to: u64| {
            mouths.saying(line, from * S / 10, to * S / 10, whose);
            mouths.said_by(line).cloned().unwrap()
        };
        let by_ana = SaidBy::Face("f1".into(), Some(0));
        // Ana until 10.6 s, Bo from then until 11.2 s: neither second is mostly his.
        assert_eq!(said(&mut mouths, "l-1", 80, 106), by_ana);
        assert_eq!(said(&mut mouths, "l-2", 106, 112), SaidBy::NotKnown);
        // He goes on, and has seconds of his own.
        let by_bo = SaidBy::Face("f2".into(), Some(1));
        assert_eq!(said(&mut mouths, "l-2", 106, 130), by_bo);
        assert_eq!(said(&mut mouths, "l-1", 80, 106), by_ana);
    }
}
