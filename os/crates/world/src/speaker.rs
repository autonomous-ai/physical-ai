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
    /// The eyes' own id of their face, and its place among the people in view.
    Face(String, PersonSlot),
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
    /// Whose it is through a line: the eyes give a face they lost and found again another id.
    pub track: String,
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
    track: String,
    lips: LipsRead,
}

#[derive(Clone, Debug, Default)]
pub struct Mouths {
    looks: VecDeque<Look>,
    /// Each second once, however many looks told it.
    reads: VecDeque<Read>,
    /// When somebody was turned to the lamp.
    faced: FacedLooks,
    /// The newest lines, by their id.
    lines: VecDeque<(String, SaidBy)>,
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
            let told = |read: &Read| read.track == face.track && read.lips.end_us == lips.end_us;
            if !self.reads.iter().any(told) {
                let track = face.track.clone();
                self.reads.push_back(Read { track, lips });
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

    /// `line` was said from `start_us` to `end_us`, or is being said and got so far.
    pub fn saying(&mut self, line: &str, start_us: u64, end_us: u64) {
        let by = self.by(start_us, end_us);
        self.said(line, by);
    }

    /// `by` said `line`.
    pub fn said(&mut self, line: &str, by: SaidBy) {
        if let Some((_, was)) = self.lines.iter_mut().find(|(id, _)| id == line) {
            *was = by;
            return;
        }
        if self.lines.len() == LINES_KEPT {
            self.lines.pop_front();
        }
        self.lines.push_back((line.to_owned(), by));
    }

    pub fn said_by(&self, line: &str) -> Option<&SaidBy> {
        let (_, by) = self.lines.iter().find(|(id, _)| id == line)?;
        Some(by)
    }

    /// Whether somebody was turned to the lamp as a line was said.
    pub fn faced(&self, start_us: u64, end_us: u64) -> bool {
        self.faced.during(start_us, end_us)
    }

    /// How well the lips of `face` fit what was said from `start_us` to `end_us`: the mean of the seconds
    /// that belong to it, by when they were, whenever they were read. One belongs to it with half of
    /// itself, or with half of a line shorter than a second.
    fn fit(&self, face: &str, start_us: u64, end_us: u64) -> Option<f32> {
        let half_us = SECOND_US.min(end_us.saturating_sub(start_us)) / 2;
        let of_it = |read: &&Read| {
            let from = start_us.max(read.lips.end_us.saturating_sub(SECOND_US));
            let shared = end_us.min(read.lips.end_us).saturating_sub(from);
            read.track == face && shared > 0 && shared >= half_us
        };
        let fits = || self.reads.iter().filter(of_it).map(|read| read.lips.fit);
        let seconds = fits().count();
        (seconds > 0).then(|| fits().sum::<f32>() / seconds as f32)
    }

    /// Who the eyes saw saying what was said from `start_us` to `end_us`.
    fn by(&self, start_us: u64, end_us: u64) -> SaidBy {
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
        // Whoever was out of view for more than half of it can't be told to have said it.
        let mut faces: Vec<&str> = Vec::new();
        for face in looks.iter().flat_map(|look| &look.faces) {
            let seen = |look: &&&Look| look.faces.iter().any(|seen| seen.track == face.track);
            if !faces.contains(&face.track.as_str())
                && looks.iter().filter(seen).count() * 2 >= looks.len()
            {
                faces.push(&face.track);
            }
        }
        let fits = (faces.iter()).map(|face| Some((*face, self.fit(face, start_us, end_us)?)));
        let Some(mut fits) = fits.collect::<Option<Vec<_>>>() else {
            return SaidBy::NotKnown;
        };
        fits.sort_by(|a, b| b.1.total_cmp(&a.1));
        match fits[..] {
            [(face, best), ref others @ ..]
                if best >= SAID_IT && others.iter().all(|(_, fit)| best - fit >= AHEAD) =>
            {
                // By the id they had as they said it, at its end.
                let last = looks.iter().rev().find_map(|look| {
                    let mut seen = look.faces.iter().take(WorldView::PEOPLE_MOST).enumerate();
                    let (place, seen) = seen.find(|(_, seen)| seen.track == face)?;
                    Some((seen.id.clone(), PersonSlot::try_from(place).ok()?))
                });
                last.map_or(SaidBy::NotKnown, |(id, place)| SaidBy::Face(id, place))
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
                    // "f1b" is "f1", found again.
                    track: id[..2].to_owned(),
                    lips: fit.map(|fit| LipsRead { fit, end_us }),
                });
                let none = Faces { faces: Vec::new() };
                mouths.look(&none, faces.collect(), at_us);
            }
        }
        mouths
    }

    /// The same faces all along, with what was read in the line's own two seconds.
    fn by(faces: &[(&str, [Option<f32>; 2])]) -> SaidBy {
        let of = |n: usize| faces.iter().map(move |(id, fits)| (*id, fits[n]));
        let (one, two): (Vec<_>, Vec<_>) = (of(0).collect(), of(1).collect());
        // Before and after it they all talk.
        let round: Vec<_> = faces.iter().map(|(id, _)| (*id, FITS)).collect();
        seen([&round, &round, &one, &two, &round]).by(10 * S, 12 * S)
    }

    #[test]
    fn the_one_whose_lips_fit_the_line_said_it_and_a_doubt_names_nobody() {
        let ana = |place| SaidBy::Face("f1".into(), place);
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
        assert_eq!(seen([&[]; 5]).by(10 * S, 12 * S), SaidBy::Unseen);
        assert_eq!(Mouths::default().by(10 * S, 12 * S), SaidBy::Unseen);
    }

    /// Two take turns with no pause between their lines: each is told by its own seconds, though the
    /// reads come a second late and the other's lie right beside them.
    #[test]
    fn a_line_goes_by_its_own_seconds_alone() {
        let ana = [("f1", FITS), ("f2", NOT)];
        let bo = [("f1", NOT), ("f2", FITS)];
        let mouths = seen([&ana, &ana, &ana, &bo, &bo]);
        let said = |from: u64, to: u64| mouths.by(from * S / 10, to * S / 10);
        assert_eq!(said(90, 110), SaidBy::Face("f1".into(), 0));
        assert_eq!(said(110, 130), SaidBy::Face("f2".into(), 1));
        // Shorter than a second, and no longer than the half of one.
        assert_eq!(said(102, 107), SaidBy::Face("f1".into(), 0));
        assert_eq!(said(112, 117), SaidBy::Face("f2".into(), 1));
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
        assert_eq!(mouths.by(10 * S, 13 * S), SaidBy::Face("f1b".into(), 0));
        // Somebody passes by at its end: they are no doubt about who said it.
        let ana = [("f1", FITS)];
        let passes = [("f1", FITS), ("f3", None)];
        let mouths = seen([&ana, &ana, &ana, &passes, &passes]);
        assert_eq!(mouths.by(10 * S, 13 * S), SaidBy::Face("f1".into(), 0));
        // And with nobody else there, it can't be told.
        let mouths = seen([&[], &[], &[], &ana, &ana]);
        assert_eq!(mouths.by(10 * S, 13 * S), SaidBy::NotKnown);
    }
}
