//! Who said a line: the hearing has its sound and the eyes have the faces, and nobody else has both.
//! The eyes tell once a second how well each near face's lips fit the sound (`LipsRead`, contract
//! 0.354). Over the seconds of a line, the one whose lips fit it said it, clearly better than anybody
//! else in view. Somebody in view who wasn't read may have said it. A line under the wrong name does
//! more harm than one under none.
use pai_msgs::{FacedLooks, Faces, LipsRead, PersonSlot, WorldView};
use std::collections::VecDeque;

/// Longer than any line.
pub(crate) const KEPT_US: u64 = 30_000_000;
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
    Face {
        /// The eyes' own id of their face as they said it.
        face: String,
        /// Their place among the people in view: none once they have left, as it is somebody else's then.
        who: Option<PersonSlot>,
        /// When their lips were last read in it: the eyes may give the id to somebody else later.
        at_us: u64,
    },
    /// Nobody in view: the eyes looked all through it, and none was there, or the lips of everybody who was
    /// there at any time in it were read and didn't fit it. With the passing ids of those who were there.
    Unseen(Vec<String>),
    /// The eyes didn't look all through it: nobody knows who was there.
    NotLooked,
    /// Somebody was in view, and it can't be told whether it was them.
    #[default]
    NotKnown,
}

/// A face in view, and how its lips fit the sound.
#[derive(Clone, Debug)]
pub struct Mouth {
    /// The eyes' own id of the face. Whose it is, is asked when a line is judged: by then more is known
    /// than as it was seen.
    pub id: String,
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
    id: String,
    lips: LipsRead,
}

impl SaidBy {
    /// As a line tells it; nothing where they looked and can't tell.
    pub fn told(&self) -> Option<pai_msgs::SpeakerSeen> {
        use pai_msgs::SpeakerSeen;
        match self {
            Self::Face { .. } => Some(SpeakerSeen::Face),
            Self::Unseen(_) => Some(SpeakerSeen::NobodyInView),
            Self::NotLooked => Some(SpeakerSeen::NotLooked),
            Self::NotKnown => None,
        }
    }
}

impl Read {
    /// Whether more than half of its second is in what was said from `start_us` to `end_us`: how well lips
    /// fit a second tells of whoever spoke for most of it, and so of one line and never of two.
    fn tells_of(&self, start_us: u64, end_us: u64) -> bool {
        let from = start_us.max(self.lips.end_us.saturating_sub(SECOND_US));
        end_us.min(self.lips.end_us).saturating_sub(from) * 2 > SECOND_US
    }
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
    /// Those of them that are over and of which more may be read yet, each from when to when it was said: its last
    /// second is read after its end.
    unread: VecDeque<(String, u64, u64)>,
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
            let told = |read: &Read| read.id == face.id && read.lips.end_us == lips.end_us;
            if !self.reads.iter().any(told) {
                let id = face.id.clone();
                self.reads.push_back(Read { id, lips });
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
        self.unread.clear();
        self.faced = FacedLooks::default();
        self.blind_us = at_us;
    }

    /// `line` was said from `start_us` to `end_us`, or is being said and got so far. `whose` tells who
    /// had an id at a time, by what is known of them now.
    pub fn saying(
        &mut self,
        line: &str,
        start_us: u64,
        end_us: u64,
        whose: impl Fn(&str, u64) -> String,
    ) {
        let by = self.by(start_us, end_us, whose);
        self.said(line, by);
    }

    /// `line` is over, said from `start_us` to `end_us`.
    pub fn over(
        &mut self,
        line: &str,
        start_us: u64,
        end_us: u64,
        whose: impl Fn(&str, u64) -> String,
    ) {
        self.saying(line, start_us, end_us, whose);
        self.unread.retain(|(id, ..)| id != line);
        if self.unread.len() == LINES_KEPT {
            self.unread.pop_front();
        }
        self.unread.push_back((line.to_owned(), start_us, end_us));
    }

    /// The lines that were over, and of which what was read since tells something else: who said it, or that nobody in
    /// view did, or that this isn't known after all. That goes for a name too, until the line is read to its end: a
    /// listener led after four seconds of somebody out of view, and no more after the fifth (Rooms 16, 29 Dec, #13080).
    pub fn told_late(&mut self, whose: impl Fn(&str, u64) -> String) -> Vec<String> {
        let mut told = Vec::new();
        for (line, start_us, end_us) in std::mem::take(&mut self.unread) {
            // What was seen of it goes from here on: what was told of it stays, or nobody in view becomes nobody looked.
            let from_us = start_us.saturating_sub(pai_msgs::FACED_BEFORE_US);
            if (self.looks.back()).is_some_and(|look| look.at_us.saturating_sub(from_us) > KEPT_US)
            {
                continue;
            }
            let by = self.by(start_us, end_us, &whose);
            // Nothing said after it has been read yet: more of its own may come, for as long as what was seen
            // of it is kept.
            let more = !(self.reads.iter()).any(|read| read.lips.end_us > end_us + SECOND_US);
            // The same face stays as it was told: where they sit by now is no news of who said it.
            let same = match (self.said_by(&line), &by) {
                (Some(SaidBy::Face { face: was, .. }), SaidBy::Face { face, .. }) => was == face,
                (was, by) => was == Some(by),
            };
            if !same {
                self.said(&line, by);
                told.push(line.clone());
            }
            if more {
                self.unread.push_back((line, start_us, end_us));
            }
        }
        told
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

    /// Who the eyes saw saying what was said from `start_us` to `end_us`.
    fn by(&self, start_us: u64, end_us: u64, whose: impl Fn(&str, u64) -> String) -> SaidBy {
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
            return match self.looked_through(start_us, end_us) {
                true => SaidBy::Unseen(Vec::new()),
                false => SaidBy::NotLooked,
            };
        }
        let mut looks: Vec<&Look> = since(start_us).collect();
        if looks.is_empty() {
            looks = since(from_us).collect();
        }
        let place = |look: &Look, person: &str| {
            let mut faces = look.faces.iter();
            faces.position(|seen| whose(&seen.id, look.at_us) == person)
        };
        // Whoever was out of view for more than half of it can't be told to have said it, nor not to have.
        let mut people: Vec<String> = Vec::new();
        let mut in_passing: Vec<String> = Vec::new();
        let seen = |look: &&Look| {
            look.faces
                .iter()
                .map(|face| whose(&face.id, look.at_us))
                .collect::<Vec<_>>()
        };
        for person in looks.iter().flat_map(seen) {
            let seen = looks.iter().filter(|look| place(look, &person).is_some());
            let list = match seen.count() * 2 >= looks.len() {
                true => &mut people,
                false => &mut in_passing,
            };
            if !list.contains(&person) {
                list.push(person);
            }
        }
        // A second told under two ids of one person counts once.
        let fit = |person: &str| {
            let mut fits: Vec<&Read> = Vec::new();
            for read in self
                .reads
                .iter()
                .filter(|read| read.tells_of(start_us, end_us))
            {
                let end_us = read.lips.end_us;
                let told = fits.iter().any(|fit| fit.lips.end_us == end_us);
                if !told && whose(&read.id, end_us) == person {
                    fits.push(read);
                }
            }
            let newest = *fits.iter().max_by_key(|read| read.lips.end_us)?;
            let sum: f32 = fits.iter().map(|read| read.lips.fit).sum();
            Some((sum / fits.len() as f32, newest))
        };
        let fits = people.iter().map(|person| {
            let (fit, newest) = fit(person)?;
            Some((person, fit, newest))
        });
        let Some(mut fits) = fits.collect::<Option<Vec<_>>>() else {
            return SaidBy::NotKnown;
        };
        fits.sort_by(|a, b| b.1.total_cmp(&a.1));
        match fits[..] {
            [(person, best, read), ref others @ ..]
                if best >= SAID_IT && others.iter().all(|(_, fit, _)| best - fit >= AHEAD) =>
            {
                let now = self.looks.back().and_then(|look| place(look, person));
                let now = now.filter(|place| *place < WorldView::PEOPLE_MOST);
                SaidBy::Face {
                    face: read.id.clone(),
                    who: now.and_then(|place| PersonSlot::try_from(place).ok()),
                    at_us: read.lips.end_us,
                }
            }
            [(_, best, _), ..]
                if best < DID_NOT
                    && (in_passing.iter())
                        .all(|person| fit(person).is_some_and(|(fit, _)| fit < DID_NOT))
                    && self.looked_through(start_us, end_us) =>
            {
                let mut there: Vec<String> = (looks.iter())
                    .flat_map(|look| look.faces.iter().map(|face| face.id.clone()))
                    .collect();
                there.sort();
                there.dedup();
                SaidBy::Unseen(there)
            }
            _ => SaidBy::NotKnown,
        }
    }

    /// Whether the eyes looked all through what was said: no second of it is without a look, and it has one
    /// of its own.
    fn looked_through(&self, start_us: u64, end_us: u64) -> bool {
        let looks = self.looks.iter().map(|look| look.at_us);
        let mut own = looks
            .filter(|at_us| (start_us..=end_us).contains(at_us))
            .peekable();
        own.peek().is_some()
            && own
                .chain([end_us])
                .try_fold(start_us, |from_us, at_us| {
                    (at_us - from_us <= SECOND_US).then_some(at_us)
                })
                .is_some()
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
                    lips: fit.map(|fit| LipsRead { fit, end_us }),
                });
                let none = Faces { faces: Vec::new() };
                mouths.look(&none, faces.collect(), at_us);
            }
        }
        mouths
    }

    /// "f1b" is "f1", known again by a print or a name.
    fn whose(id: &str, _: u64) -> String {
        id[..2].to_owned()
    }

    impl Mouths {
        fn told(&self, start_us: u64, end_us: u64) -> SaidBy {
            match self.by(start_us, end_us, whose) {
                SaidBy::Face { face, who, .. } => SaidBy::Face {
                    face,
                    who,
                    at_us: 0,
                },
                by => by,
            }
        }
    }

    fn face(id: &str, place: usize) -> SaidBy {
        SaidBy::Face {
            face: id.to_owned(),
            who: PersonSlot::try_from(place).ok(),
            at_us: 0,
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
        let ana = |place| face("f1", place);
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
        assert!(
            matches!(&nobody, SaidBy::Unseen(there) if !there.is_empty()),
            "{nobody:?}"
        );
        assert_eq!(
            seen([&[]; 5]).told(10 * S, 12 * S),
            SaidBy::Unseen(Vec::new())
        );
        assert_eq!(Mouths::default().told(10 * S, 12 * S), SaidBy::NotLooked);
    }

    /// Two words with nobody in view, and one look in them: what is told of them stays when that look is let go.
    #[test]
    fn what_was_seen_of_a_line_is_judged_only_while_it_is_kept() {
        let (start_us, end_us) = (114 * S / 10, 116 * S / 10);
        let mut mouths = seen([&[]; 5]);
        mouths.over("l1", start_us, end_us, whose);
        let nobody = SaidBy::Unseen(Vec::new());
        assert_eq!(mouths.said_by("l1"), Some(&nobody));
        let none = Faces { faces: Vec::new() };
        for after_us in (1..40 * S).step_by(S as usize / 5) {
            mouths.look(&none, Vec::new(), end_us + 3 * S + after_us);
            assert!(mouths.told_late(whose).is_empty(), "{after_us}");
        }
        assert_eq!(mouths.said_by("l1"), Some(&nobody));
        assert!(mouths.unread.is_empty());
    }

    /// Two listen to somebody out of view, and one of them leads until the last second is read (Rooms 16's stretch, 29 Dec,
    /// #13080): named meanwhile, and then no more. Whose lips fit it to its end stays named, and is told once.
    #[test]
    fn a_name_stands_until_a_line_is_read_to_its_end() {
        let listen = [
            [-1.164, -0.956],
            [-0.820, -0.508],
            [-0.864, 0.628],
            [-0.234, 0.907],
            [-0.249, -1.671],
        ];
        let (yes, no) = (1.0, -3.0);
        for (fits, last) in [
            (listen, SaidBy::NotKnown),
            ([[no, yes]; 5], face("f2", 1)),
            (
                [[no, yes], [no, yes], [no, yes], [no, yes], [no, no]],
                face("f2", 1),
            ),
        ] {
            let mut mouths = Mouths::default();
            // Said from 10 to 15 s. Each second is read one second after it ended.
            let look = |mouths: &mut Mouths, at_s: u64| {
                let read = |n: usize| {
                    let lips = (at_s.checked_sub(12)).and_then(|second| {
                        let fit = fits.get(second as usize)?[n];
                        let end_us = (at_s - 1) * S;
                        Some(LipsRead { fit, end_us })
                    });
                    let id = ["f1", "f2"][n].to_owned();
                    Mouth { id, lips }
                };
                let none = Faces { faces: Vec::new() };
                mouths.look(&none, vec![read(0), read(1)], at_s * S);
            };
            (10..=15).for_each(|at_s| look(&mut mouths, at_s));
            mouths.over("l1", 10 * S, 15 * S, whose);
            let named = |mouths: &Mouths| match mouths.said_by("l1") {
                Some(SaidBy::Face { face, who, .. }) => SaidBy::Face {
                    face: face.clone(),
                    who: *who,
                    at_us: 0,
                },
                by => by.cloned().unwrap_or_default(),
            };
            assert_eq!(named(&mouths), face("f2", 1), "before the last second");
            let mut told = 0;
            for at_s in 16..=20 {
                look(&mut mouths, at_s);
                told += mouths.told_late(whose).len();
            }
            assert_eq!(named(&mouths), last);
            assert_eq!(told, usize::from(last == SaidBy::NotKnown));
        }
    }

    /// Two take turns with no pause between their lines: each is told by its own seconds, though the
    /// reads come a second late and the other's lie right beside them.
    #[test]
    fn a_line_goes_by_its_own_seconds_alone() {
        let ana = [("f1", FITS), ("f2", NOT)];
        let bo = [("f1", NOT), ("f2", FITS)];
        let mouths = seen([&ana, &ana, &ana, &bo, &bo]);
        let said = |from: u64, to: u64| mouths.told(from * S / 10, to * S / 10);
        assert_eq!(said(90, 110), face("f1", 0));
        assert_eq!(said(110, 130), face("f2", 1));
        // Shorter than a second, with most of one in it. Shorter than that, nobody can tell.
        assert_eq!(said(102, 108), face("f1", 0));
        assert_eq!(said(112, 118), face("f2", 1));
        assert_eq!(said(102, 107), SaidBy::NotKnown);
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
        assert_eq!(mouths.told(10 * S, 13 * S), face("f1b", 0));
        // Somebody passes by at its end: they are no doubt about who said it.
        let ana = [("f1", FITS)];
        let passes = [("f1", FITS), ("f3", None)];
        let mouths = seen([&ana, &ana, &ana, &passes, &passes]);
        assert_eq!(mouths.told(10 * S, 13 * S), face("f1", 0));
        // And with nobody else there, it can't be told.
        let mouths = seen([&[], &[], &[], &ana, &ana]);
        assert_eq!(mouths.told(10 * S, 13 * S), SaidBy::NotKnown);
    }

    /// A few words right before or after somebody else's (Rooms A and Rebrand, #12964): the second they
    /// share is mostly the other's, or nobody's, whichever line is asked about first.
    #[test]
    fn a_second_tells_of_one_line_alone() {
        let ana = [("f1", FITS), ("f2", NOT)];
        let bo = [("f1", NOT), ("f2", FITS)];
        let (by_ana, by_bo) = (face("f1", 0), face("f2", 1));
        let said = |mouths: &Mouths, from: u64, to: u64| mouths.told(from * S / 10, to * S / 10);
        // Ana until 10.6 s, then Bo: until 11.2 s neither second is mostly his.
        let after = seen([&ana, &ana, &ana, &bo, &bo]);
        assert_eq!(said(&after, 80, 106), by_ana);
        assert_eq!(said(&after, 106, 112), SaidBy::NotKnown);
        assert_eq!(said(&after, 106, 130), by_bo);
        // Ana from 10 s to 10.4 s, then Bo: that second is mostly his.
        let before = seen([&ana, &ana, &bo, &bo, &bo]);
        assert_eq!(said(&before, 100, 104), SaidBy::NotKnown);
        assert_eq!(said(&before, 104, 130), by_bo);
        // Half of it each: nobody's.
        assert_eq!(said(&before, 100, 105), SaidBy::NotKnown);
        assert_eq!(said(&before, 105, 110), SaidBy::NotKnown);
    }
}
