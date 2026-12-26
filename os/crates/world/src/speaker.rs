//! Who said a line: the hearing has its sound and the eyes have the mouths, and nobody else has both.
//! The eyes read each mouth over the last two seconds, so a face said a line when its mouth moved in
//! at least half of the looks that read it, and no other face in view may have: a mouth that wasn't read
//! may have moved. A line under the wrong name does more harm than one under none.
use pai_msgs::{FacedLooks, Faces, PersonSlot, SpeakingState, WorldView};
use std::collections::VecDeque;

/// Longer than any line.
const KEPT_US: u64 = 30_000_000;
/// Fewer looks than this over a line is too little to say whose mouth it was.
const FEWEST_LOOKS: usize = 3;
/// More lines than wait for their judgment at once.
const LINES_KEPT: usize = crate::PENDING_MOST;

/// Who the eyes saw saying a line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SaidBy {
    /// The eyes' own id of their face, and its place among the people in view.
    Face(String, PersonSlot),
    /// Nobody in view: none was there, or every mouth was still.
    Unseen,
    /// Somebody was in view, and it can't be told whether it was them.
    #[default]
    NotKnown,
}

/// A face in view, and what its mouth did.
#[derive(Clone, Debug)]
pub struct Mouth {
    /// The eyes' own id of the face now.
    pub id: String,
    /// Whose it is through a line: the eyes give a face they lost and found again another id.
    pub track: String,
    pub state: Option<SpeakingState>,
}

#[derive(Clone, Debug)]
struct Look {
    at_us: u64,
    /// The faces in view, nearest first.
    faces: Vec<Mouth>,
}

#[derive(Clone, Debug, Default)]
pub struct Mouths {
    looks: VecDeque<Look>,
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
        self.looks.push_back(Look { at_us, faces });
    }

    /// The camera shut, or the eyes began again, at `at_us`: an id from before is nobody's, and of a line
    /// said meanwhile nobody can tell who said it.
    pub fn forget(&mut self, at_us: u64) {
        self.looks.clear();
        self.lines.clear();
        self.faced = FacedLooks::default();
        self.blind_us = at_us;
    }

    /// `line` is being said, since `start_us`.
    pub fn saying(&mut self, line: &str, start_us: u64, now_us: u64) {
        let by = self.by(start_us, now_us);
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

    /// Who the eyes saw speaking from `start_us` to `end_us`.
    fn by(&self, start_us: u64, end_us: u64) -> SaidBy {
        if start_us <= self.blind_us {
            return SaidBy::NotKnown;
        }
        let during: Vec<&Look> = (self.looks.iter())
            .filter(|look| (start_us..=end_us).contains(&look.at_us))
            .collect();
        // A short line may have no look of its own: whoever was there just before is there still.
        let from = start_us.saturating_sub(pai_msgs::FACED_BEFORE_US);
        let near = (self.looks.iter()).filter(|look| (from..=end_us).contains(&look.at_us));
        let mut faces: Vec<&str> = Vec::new();
        for face in near.flat_map(|look| &look.faces) {
            if !faces.contains(&face.track.as_str()) {
                faces.push(&face.track);
            }
        }
        if faces.is_empty() {
            return SaidBy::Unseen;
        }
        if during.len() < FEWEST_LOOKS {
            return SaidBy::NotKnown;
        }
        let counted = |face: &str| {
            let mouth = |look: &&Look| {
                let seen = look.faces.iter().find(|seen| seen.track == face);
                // Out of view in a look counts against a face, as a still mouth does. One in view
                // whose mouth wasn't read says nothing.
                match seen.map(|seen| seen.state) {
                    None | Some(Some(SpeakingState::No)) => Some(false),
                    Some(Some(SpeakingState::Yes)) => Some(true),
                    Some(_) => None,
                }
            };
            let read: Vec<bool> = during.iter().filter_map(mouth).collect();
            (read.iter().filter(|moved| **moved).count(), read.len())
        };
        let mouths: Vec<(&str, (usize, usize))> =
            faces.iter().map(|face| (*face, counted(face))).collect();
        let spoke = |(_, (moved, read)): &&(&str, (usize, usize))| *moved > 0 && moved * 2 >= *read;
        // Counting each look that didn't read its mouth as one in which it may have moved.
        let may_have = |(_, (moved, read)): &&(&str, (usize, usize))| {
            (moved + during.len() - read) * 2 >= during.len()
        };
        let mut speakers = mouths.iter().filter(spoke);
        match (speakers.next(), speakers.next()) {
            (Some((face, _)), None) if mouths.iter().filter(may_have).count() == 1 => {
                // By the id they have now, or had last.
                let last = during.iter().rev().find_map(|look| {
                    let mut seen = look.faces.iter().take(WorldView::PEOPLE_MOST).enumerate();
                    let (place, seen) = seen.find(|(_, seen)| seen.track == *face)?;
                    Some((seen.id.clone(), PersonSlot::try_from(place).ok()?))
                });
                last.map_or(SaidBy::NotKnown, |(id, place)| SaidBy::Face(id, place))
            }
            (None, _)
                if mouths
                    .iter()
                    .all(|(_, (moved, read))| *moved == 0 && *read > 0) =>
            {
                SaidBy::Unseen
            }
            _ => SaidBy::NotKnown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const YES: Option<SpeakingState> = Some(SpeakingState::Yes);
    const NO: Option<SpeakingState> = Some(SpeakingState::No);
    const UNREAD: Option<SpeakingState> = Some(SpeakingState::Unknown);
    const S: u64 = 1_000_000;

    /// A line of 2 s begun at 10 s, one look each half second.
    fn by(looks: &[&[(&str, Option<SpeakingState>)]]) -> SaidBy {
        let mut mouths = Mouths::default();
        for (n, look) in looks.iter().enumerate() {
            let faces = look.iter().map(|(id, state)| Mouth {
                id: (*id).to_owned(),
                // "f1b" is "f1", found again.
                track: id[..2].to_owned(),
                state: *state,
            });
            let none = Faces { faces: Vec::new() };
            mouths.look(&none, faces.collect(), 10 * S + n as u64 * S / 2);
        }
        mouths.by(10 * S, 12 * S)
    }

    #[test]
    fn the_one_face_whose_mouth_moved_said_it_and_a_doubt_names_nobody() {
        let ana = |place| SaidBy::Face("f1".into(), place);
        assert_eq!(
            by(&[
                &[("f1", YES)],
                &[("f1", YES)],
                &[("f1", YES)],
                &[("f1", YES)]
            ]),
            ana(0)
        );
        // The other one sits nearer, and listens or chews now and then.
        let two: [&[_]; 4] = [
            &[("f2", NO), ("f1", YES)],
            &[("f2", YES), ("f1", YES)],
            &[("f2", NO), ("f1", UNREAD)],
            &[("f2", NO), ("f1", YES)],
        ];
        assert_eq!(by(&two), ana(1));
        // Her mouth can't be read, all through or but for one look, and the other one's moves: it may
        // have been her. One look that didn't read it leaves no such doubt.
        let chews = |hers: [Option<SpeakingState>; 4]| {
            let look = hers.map(|hers| [("f2", YES), ("f1", hers)]);
            by(&[&look[0], &look[1], &look[2], &look[3]])
        };
        assert_eq!(chews([UNREAD; 4]), SaidBy::NotKnown);
        assert_eq!(chews([NO, UNREAD, UNREAD, UNREAD]), SaidBy::NotKnown);
        let bo = SaidBy::Face("f2".into(), 0);
        assert_eq!(chews([NO, NO, UNREAD, NO]), bo);
        // Both spoke, or a mouth was never read: not known, and never taken for nobody.
        assert_eq!(
            by(&[
                &[("f2", YES), ("f1", YES)],
                &[("f2", YES), ("f1", YES)],
                &[("f2", YES), ("f1", YES)],
                &[("f2", YES), ("f1", YES)]
            ]),
            SaidBy::NotKnown
        );
        assert_eq!(
            by(&[
                &[("f2", NO), ("f1", UNREAD)],
                &[("f2", NO), ("f1", UNREAD)],
                &[("f2", NO), ("f1", UNREAD)],
                &[("f2", NO), ("f1", UNREAD)]
            ]),
            SaidBy::NotKnown
        );
        assert_eq!(
            by(&[
                &[("f1", None)],
                &[("f1", None)],
                &[("f1", None)],
                &[("f1", None)]
            ]),
            SaidBy::NotKnown
        );
        // Lost and found again in the middle of it: one person, by the id they have now.
        let again = SaidBy::Face("f1b".into(), 0);
        assert_eq!(
            by(&[
                &[("f1", YES)],
                &[("f1", YES)],
                &[("f1b", YES)],
                &[("f1b", YES)]
            ]),
            again
        );
        // Too few looks to say.
        assert_eq!(by(&[&[("f1", YES)], &[("f1", YES)]]), SaidBy::NotKnown);
        // They came in at its end alone.
        assert_eq!(by(&[&[], &[], &[], &[("f1", YES)]]), SaidBy::NotKnown);
        // Nobody in view, or nobody there whose mouth moved.
        assert_eq!(by(&[&[], &[], &[]]), SaidBy::Unseen);
        assert_eq!(by(&[]), SaidBy::Unseen);
        assert_eq!(
            by(&[
                &[("f1", NO), ("f2", NO)],
                &[("f1", NO), ("f2", NO)],
                &[("f1", NO), ("f2", NO)],
                &[("f1", NO), ("f2", NO)]
            ]),
            SaidBy::Unseen
        );
    }
}
