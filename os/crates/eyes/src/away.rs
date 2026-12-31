//! Whether anyone is at the lamp, as the eyes say it on `room/presence`
//! (#1677, `docs/presence.md`): someone while a face was seen
//! within [`RoomPresence::SOMEONE_WITHIN_S`], or nobody, and for how
//! long; and `someone_now`, the same within [`RoomPresence::NOW_WITHIN_S`]
//! only. A tracked face counts only after a match, when sure or near
//! ([`face_counts`]): a far face it is unsure of is most often no face at
//! all (the empty desk's six evenings, 5 Dec: 23 faces with nobody there,
//! each read as someone for 20 s; #10725's asset `lampos-rows-10725`,
//! `offline/presence-sources.txt`, part C).
//!
//! The body in view (`humans/bodies/tracked`, the eyes' own runs read back
//! off the bus) does two things ([`Away::body_run`]). A sure body
//! ([`crate::bodies::sure`]) holds someone a face showed, as a
//! face would, for a person whose face is out of view (head down writing,
//! turned away); it never begins anyone. And runs that find nobody to hold
//! end the 20 s pause: the 20 s is held while the eyes can't tell a glance
//! away from a leaving, not once they have looked and seen the room empty
//! ([`LOOKED_RUNS`]). How soon depends on what showed someone last
//! ([`Away::seen_empty_ends`]): a face that left with no sure body seen
//! after it, 3.5 s after it ([`FACE_LEFT_US`]); a body seen after the face
//! 5 s after it ([`RoomPresence::NOW_WITHIN_S`]); a body that
//! held someone alone for [`BODY_ALONE_US`] or more, not at all: the pause
//! holds its 20 s. A run on a dark picture ([`Away::lit`]) is no look: the
//! body runs on the plain picture, where MoveNet sees nothing in a dim
//! room. With no body runs (no NPU), the pause is 20 s as before.
//! It is sight alone: a voice
//! from out of view shows somebody too, and `pai-world` puts the two together
//! (`world/state`'s `here`, contract 0.324). The body's runs are gated on
//! either (`bodies::Worker::offer`). Pure arithmetic on the times it is
//! given: the bus is `bus_out`'s.
//!
//! Nothing is said while the eyes are not looking (the camera closed by the
//! privacy switch, a mute or the voice gone, or stalled): nobody can be said
//! to be away then, so the last value runs out and a reader knows nothing.
//! Looks are 250 to 600 ms apart while the camera is open, so none for
//! [`BLIND_AFTER_US`] is not looking, as Expression counts the eyes quiet
//! (`crates/expression/src/alive.rs`, `EYES_QUIET_US`). When looks come back
//! after that, the count of nobody begins again from then: what happened
//! while the eyes were shut is not known.
use pai_msgs::{RoomPresence, SeenBy};

/// No look for this long: the eyes are not looking.
pub const BLIND_AFTER_US: u64 = 5_000_000;

#[cfg(test)]
use pai_msgs::SOMEONE_TALL as NEAR_TALL;
/// Whether a face of `confidence`, `tall` a share of the picture's height (the detector's own, before
/// the picture's edge cuts it), shows someone at the lamp: the one bar the world's list has too.
pub use pai_msgs::shows_someone as face_counts;

/// A sure body holds someone at most this long after the last face. After
/// that it only says that the place isn't empty ([`Place`]).
pub const BODY_HOLDS_AT_MOST_US: u64 = RoomPresence::BODY_HOLDS_AT_MOST.as_micros() as u64;

/// The body looked for and nobody found: this many runs since the newest
/// evidence with no sure body to hold it, the first and last at least
/// [`LOOKED_OVER_US`] apart. Past [`Away::seen_empty_ends`] that is nobody,
/// not a pause to hold through: the room is seen empty. Runs are 2 to 4 a
/// second while someone is there.
pub const LOOKED_RUNS: u32 = 3;
/// See [`LOOKED_RUNS`].
pub const LOOKED_OVER_US: u64 = 1_000_000;

/// A face that left with no sure body seen after it, the room then seen
/// empty: nobody this long after the face. At the presence material's
/// leavings (a cut to black, a walk to the whiteboard) the face and the body
/// go together, and each is scored from 3 s after the change: 5 s held each
/// 1 to 2 s too long. 3 s would be the scorer's own grace to the
/// tenth, with no room for the lamp saying it a little late; 3.5 s gave the
/// same on both bodies blocks as 3 s (1,108 and 1,109 of 1,122), one second
/// fewer on the lamp's desk sessions (4,014 of 4,030) and 20 more on AMI's
/// close-ups (29,475 of 30,800, where 5 s gave 29,520) (#11586's
/// pre-release asset `lampos-rows-11586`, `analysis/tuning-lamp-block.txt`,
/// `tuning-offline-sets.txt`, `heldout.txt`).
pub const FACE_LEFT_US: u64 = 3_500_000;

/// A sure body held at least this long after the newest face is
/// a body seen after it: the person was still in view with their face out
/// of it, and the room seen empty ends someone only past
/// [`RoomPresence::NOW_WITHIN_S`], as before. This rule was chosen on
/// #11135's lamp-9e5f block, not on the tuning recordings, where a 3 s end
/// for every evidence tied it: on that block, head down, MoveNet found a
/// sure body a second after the face went, then none for 4.7 s, then sure
/// again (`lampos-rows-11586`, `analysis/head-down-heldout-245-285.txt`),
/// and a 3 s end lost 17 seconds there. A run on the face's own frame is
/// said within a few hundredths of a second of its look, a later look's at
/// least 250 ms after it; 0.25 s and 0.5 s were the same on the tuning
/// recordings, and 0.5 s leaves room for a run said late.
pub const BODY_AFTER_US: u64 = 500_000;

/// A sure body that held someone alone this long, no face since:
/// head down writing, or turned away. The room seen empty is then no
/// leaving: MoveNet loses a bent or turned body as it loses a leaving one,
/// so the pause holds its [`RoomPresence::SOMEONE_WITHIN_S`] as it does
/// without body runs; readers that act on a leaving wait those 20 s anyway
/// (`pai_msgs::HeldPresence`). Chosen on the tuning recordings, as [`FACE_LEFT_US`]: 1 s
/// and 3 s gave the material's block the same, but 1 s held 15 more
/// false-present seconds on the lamp's desk sessions (people standing up
/// and leaving), 3 s none.
pub const BODY_ALONE_US: u64 = 3_000_000;

/// What the body runs say of the place itself, whoever counts as there: a body in view that holds nobody
/// any more, a person asleep for longer than [`BODY_HOLDS_AT_MOST_US`] or a coat, is a body in it.
#[derive(Clone, Copy, Debug, Default)]
struct Place {
    /// The runs in a row that found no body, with no face seen meanwhile and in enough light: the
    /// first's time, the last's, and how many.
    empty: Option<(u64, u64, u32)>,
    /// When a run was last asked for it.
    asked_us: Option<u64>,
}

impl Place {
    fn run(&mut self, at_us: u64, body: bool) {
        self.empty = (!body).then(|| match self.empty {
            Some((first, last, runs)) => (first, last.max(at_us), runs.saturating_add(1)),
            None => (at_us, at_us, 1),
        });
    }

    /// Nobody in it for as long as the eyes hold a pause: MoveNet loses a bent body for some seconds.
    fn seen_empty(&self) -> bool {
        self.empty.is_some_and(|(first, last, runs)| {
            runs >= LOOKED_RUNS && last - first >= seconds_us(RoomPresence::SOMEONE_WITHIN_S)
        })
    }
}

/// The evidence so far, and what was last said.
#[derive(Debug, Default)]
pub struct Away {
    /// Since when the eyes have been looking this time, and their last look.
    looking: Option<(u64, u64)>,
    /// When a face was last seen, and its height as a share of the picture.
    someone_at_us: Option<u64>,
    face_tall: Option<f32>,
    /// When a sure body in view last held someone ([`Away::body_run`]).
    body_at_us: Option<u64>,
    /// The body runs since the newest evidence that found nobody to hold:
    /// the first's time, the last's, and how many.
    looked_us: Option<(u64, u64, u32)>,
    /// Whether anybody is in the place at all, counted or not.
    place: Place,
    /// Whether the newest look's picture was dark ([`Away::lit`]).
    dark: bool,
    /// Whether someone was said to be there, and now, and when it was said.
    said: Option<(bool, Option<bool>, u64)>,
}

impl Away {
    /// A look at `now_us`, with the height of its largest face that counts
    /// ([`face_counts`]) as a share of the picture, if it found one.
    pub fn looked(&mut self, now_us: u64, face: Option<f32>) {
        let since = match self.looking {
            Some((since, last)) if now_us.saturating_sub(last) < BLIND_AFTER_US => since,
            // Who came while they were shut isn't known.
            _ => {
                self.place = Place::default();
                now_us
            }
        };
        self.looking = Some((since, now_us));
        if let Some(tall) = face {
            self.place.empty = None;
            self.face_tall = Some(tall);
            self.someone_at_us = Some(now_us);
        }
    }

    /// The newest look's picture's mean luma (`dark::luma`): under
    /// `dark::DARK_UNDER` the body runs, on the plain picture, see nothing
    /// in a dim room, so a run that finds nobody then is no look at the room
    /// (CLAUDE.md's rule 8: a lamp that dims its own room and then takes the
    /// dark for nobody acts like a machine). Unknown, it is lit.
    pub fn lit(&mut self, luma: f32) {
        self.dark = luma < crate::dark::DARK_UNDER;
        if self.dark {
            self.place.empty = None;
        }
    }

    /// A body run said at `at_us`, for the place alone: `found` if it found a body, sure or not. One it
    /// isn't sure of holds nobody and is no empty place: of recorded looks at somebody with no face in
    /// view only 36 of 64 were sure, and whoever sleeps over the desk stays as they lie (Reviewer 1).
    pub fn place_run(&mut self, at_us: u64, found: bool) {
        if self.looking.is_some_and(|(since, _)| at_us >= since) && !self.dark {
            self.place.run(at_us, found);
        }
    }

    /// A body run said at `at_us` on `humans/bodies/tracked` (when it was
    /// said, never later than now), `sure` if it found a sure body
    /// (`bodies::sure`). A sure body holds someone a face showed
    /// and never begins anyone: it counts only while someone is at the lamp
    /// then, and within [`BODY_HOLDS_AT_MOST_US`] of the last face. Any other run since the newest evidence,
    /// on a picture that was not dark ([`Away::lit`]), is the body looked for
    /// and nobody found to hold ([`LOOKED_RUNS`]). A
    /// run said after nobody was said at or after its time comes too late:
    /// it would turn a leaving already said back into someone.
    pub fn body_run(&mut self, at_us: u64, sure: bool) {
        let Some((since, _)) = self.looking else {
            return;
        };
        if self
            .said
            .is_some_and(|(someone, _, said_us)| !someone && said_us >= at_us)
        {
            return;
        }
        let (Some(shown), Some(latest)) = (
            self.someone_at_us.filter(|at| *at >= since),
            self.latest(since),
        ) else {
            return;
        };
        let held = at_us.saturating_sub(shown) < BODY_HOLDS_AT_MOST_US;
        if sure && held && self.someone_at(latest, at_us) {
            if self.body_at_us.is_none_or(|at| at_us >= at) {
                self.body_at_us = Some(at_us);
            }
            return;
        }
        if at_us > latest && !self.dark {
            self.looked_us = Some(match self.looked_us {
                Some((first, last, runs)) if first > latest => {
                    (first, last.max(at_us), runs.saturating_add(1))
                }
                _ => (at_us, at_us, 1),
            });
        }
    }

    /// Whether a body is looked for at `now_us` with nobody at the lamp: until the place is seen empty,
    /// and in enough light. As often as presence is said, and not as while somebody is there: a coat
    /// that stays all night is looked at all night.
    pub fn asks(&mut self, now_us: u64) -> bool {
        let every = RoomPresence::EVERY.as_micros() as u64;
        let due = (self.place.asked_us).is_none_or(|at| now_us.saturating_sub(at) >= every);
        let asks = due
            && !self.dark
            && !self.place.seen_empty()
            && self.now(now_us).is_some_and(|now| !now.someone);
        if asks {
            self.place.asked_us = Some(now_us);
        }
        asks
    }

    /// Whether someone is at the lamp at `at_us`, from the newest evidence
    /// at `latest`: within [`RoomPresence::SOMEONE_WITHIN_S`], a pause held
    /// while the eyes can't tell; but once the body was looked for since and
    /// nobody found ([`LOOKED_RUNS`] runs over [`LOOKED_OVER_US`]), nobody
    /// past [`Away::seen_empty_ends`]: the room is seen empty.
    fn someone_at(&self, latest: u64, at_us: u64) -> bool {
        let age = at_us.saturating_sub(latest);
        age < seconds_us(RoomPresence::SOMEONE_WITHIN_S)
            && !(self.looked_since(latest)
                && self.seen_empty_ends().is_some_and(|after| age >= after))
    }

    /// Whether the body was looked for and nobody found since `latest`
    /// ([`LOOKED_RUNS`] runs over [`LOOKED_OVER_US`]).
    fn looked_since(&self, latest: u64) -> bool {
        self.looked_us.is_some_and(|(first, last, runs)| {
            first > latest && runs >= LOOKED_RUNS && last - first >= LOOKED_OVER_US
        })
    }

    /// Why nobody is at the lamp at `now_us`, for the journal's line at a
    /// leaving: the room seen empty, so long after what showed someone last
    /// ([`Away::seen_empty_ends`]), or nothing for the 20 s. Counts only.
    pub fn left(&self, now_us: u64) -> String {
        let Some(latest) = self.looking.and_then(|(since, _)| self.latest(since)) else {
            return "nothing since the eyes began looking".into();
        };
        match self.seen_empty().filter(|(after, _)| {
            self.looked_since(latest) && now_us.saturating_sub(latest) >= *after
        }) {
            Some((after, what)) => format!(
                "the room seen empty, {} s after {what}",
                after as f64 / 1_000_000.0
            ),
            None if self.dark => format!(
                "nothing for {} s, the picture dark",
                RoomPresence::SOMEONE_WITHIN_S
            ),
            None => format!("nothing for {} s", RoomPresence::SOMEONE_WITHIN_S),
        }
    }

    /// How long after the newest evidence a room seen empty ends someone,
    /// by what showed them last; none when it doesn't, and the pause holds:
    /// - a sure body that held them alone for [`BODY_ALONE_US`] or more:
    ///   none (head down, turned away);
    /// - a sure body seen after the newest face ([`BODY_AFTER_US`]):
    ///   [`RoomPresence::NOW_WITHIN_S`];
    /// - a face with no sure body seen after it: [`FACE_LEFT_US`].
    pub fn seen_empty_ends(&self) -> Option<u64> {
        self.seen_empty().map(|(after, _)| after)
    }

    /// [`Away::seen_empty_ends`], with what showed someone last, for the
    /// journal.
    fn seen_empty(&self) -> Option<(u64, &'static str)> {
        let alone = match (self.someone_at_us, self.body_at_us) {
            (Some(shown), Some(body)) => body.checked_sub(shown),
            _ => None,
        };
        let now = seconds_us(RoomPresence::NOW_WITHIN_S);
        match alone {
            Some(alone) if alone >= BODY_ALONE_US => None,
            Some(alone) if alone >= BODY_AFTER_US => Some((now, "a body seen after the face")),
            _ => Some((FACE_LEFT_US, "a face with no body seen after it")),
        }
    }

    /// The newest evidence since the eyes began looking at `since`: a face,
    /// or a body holding them; none with no face since.
    fn latest(&self, since: u64) -> Option<u64> {
        let shown = self.someone_at_us.filter(|at| *at >= since)?;
        Some(
            self.body_at_us
                .filter(|at| *at >= since)
                .map_or(shown, |body| body.max(shown)),
        )
    }

    /// Why someone is there, for the journal: a face, and how tall.
    pub fn cause(&self) -> String {
        match self.face_tall {
            Some(tall) => format!("face, {tall:.2} of the picture tall"),
            None => "nothing".into(),
        }
    }

    /// Whether anyone is at the lamp at `now_us`, while the eyes look.
    pub fn now(&self, now_us: u64) -> Option<RoomPresence> {
        let (since, last) = self.looking?;
        if now_us.saturating_sub(last) >= BLIND_AFTER_US {
            return None;
        }
        // Evidence from before the eyes began looking this time is not
        // counted: who came and went while they were shut is not known.
        let from = self.latest(since);
        if let Some(at) = from.filter(|at| self.someone_at(*at, now_us)) {
            return Some(RoomPresence {
                someone: true,
                someone_now: Some(
                    now_us.saturating_sub(at) < seconds_us(RoomPresence::NOW_WITHIN_S),
                ),
                nobody_s: 0,
                seen_empty: false,
                by: Some(SeenBy::Face),
            });
        }
        // Nobody now either: a face that left with the room seen empty ends
        // `someone` at 3.5 s, and `someone_now` never says someone then.
        let away_us = now_us.saturating_sub(from.unwrap_or(since));
        Some(RoomPresence {
            someone: false,
            someone_now: Some(false),
            nobody_s: u32::try_from(away_us / 1_000_000).unwrap_or(u32::MAX),
            seen_empty: self.place.seen_empty(),
            by: None,
        })
    }

    /// What to say at `now_us`, if anything: once a second while the eyes
    /// look ([`RoomPresence::EVERY`]), and at once when `someone` or
    /// `someone_now` changes.
    pub fn say(&mut self, now_us: u64) -> Option<RoomPresence> {
        let Some(now) = self.now(now_us) else {
            self.said = None;
            return None;
        };
        let every = RoomPresence::EVERY.as_micros() as u64;
        let due = self.said.is_none_or(|(someone, someone_now, at)| {
            someone != now.someone
                || someone_now != now.someone_now
                || now_us.saturating_sub(at) >= every
        });
        due.then(|| {
            self.said = Some((now.someone, now.someone_now, now_us));
            now
        })
    }
}

fn seconds_us(seconds: u32) -> u64 {
    u64::from(seconds) * 1_000_000
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    /// Looks every 500 ms from `from` to `to` (s), with a face or not.
    fn looks(away: &mut Away, from: u64, to: u64, face: bool) {
        let mut at = from * S;
        while at < to * S {
            away.looked(at, face.then_some(0.25));
            at += S / 2;
        }
    }

    /// Someone shown by a face (and now or not), or nobody for so long.
    fn present(someone: bool, now: bool, nobody_s: u32) -> Option<RoomPresence> {
        Some(RoomPresence {
            someone,
            someone_now: Some(now),
            nobody_s,
            seen_empty: false,
            by: someone.then_some(SeenBy::Face),
        })
    }

    #[test]
    fn nothing_is_said_before_the_eyes_look_or_once_they_stop() {
        let mut away = Away::default();
        assert_eq!(away.say(0), None);
        looks(&mut away, 10, 20, false);
        assert_eq!(away.now(20 * S), present(false, false, 10));
        // The last look at 19.5 s: still looking at 24.4, not at 24.5.
        assert_eq!(away.now(24 * S + 400_000), present(false, false, 14));
        assert_eq!(away.now(24 * S + 500_000), None);
    }

    #[test]
    fn a_face_is_someone_for_twenty_seconds_and_now_for_five() {
        let mut away = Away::default();
        looks(&mut away, 0, 30, true);
        assert_eq!(away.now(30 * S), present(true, true, 0));
        // The last face at 29.5 s; then empty looks. Now for 5 s after it,
        // someone for 20.
        looks(&mut away, 30, 60, false);
        assert_eq!(away.now(34 * S), present(true, true, 0));
        assert_eq!(
            away.now(34 * S + 500_000),
            present(true, false, 0),
            "not seen now"
        );
        assert_eq!(away.now(49 * S), present(true, false, 0), "a look away");
        assert_eq!(away.now(49 * S + 500_000), present(false, false, 20));
        assert_eq!(away.now(59 * S + 500_000), present(false, false, 30));
        looks(&mut away, 60, 90, false);
        assert_eq!(away.now(89 * S), present(false, false, 59));
        // A face again, and how tall.
        looks(&mut away, 90, 91, true);
        assert_eq!(away.now(91 * S), present(true, true, 0));
        assert_eq!(away.cause(), "face, 0.25 of the picture tall");
    }

    #[test]
    fn after_the_eyes_were_shut_nobody_counts_again_from_when_they_look_again() {
        let mut away = Away::default();
        looks(&mut away, 0, 600, false);
        assert_eq!(away.now(600 * S), present(false, false, 600));
        // Shut for a minute (a mute), then looking again: who came and
        // went meanwhile is not known.
        looks(&mut away, 660, 700, false);
        assert_eq!(away.now(700 * S), present(false, false, 40));
        // A gap under five seconds (a stall, a camera reopened) counts on.
        looks(&mut away, 704, 710, false);
        assert_eq!(away.now(710 * S), present(false, false, 50));
        // A face seen just before the eyes shut is not someone after.
        let mut seen = Away::default();
        looks(&mut seen, 0, 10, true);
        looks(&mut seen, 16, 20, false);
        assert_eq!(seen.now(20 * S), present(false, false, 4));
    }

    #[test]
    fn it_is_said_once_a_second_and_at_once_when_someone_comes_or_goes() {
        let mut away = Away::default();
        let mut said = Vec::new();
        // The loop turns every 100 ms; a look every 500 ms; a face from 30 s.
        for turn in 0..600u64 {
            let at = turn * S / 10;
            if turn % 5 == 0 {
                away.looked(at, (300..310).contains(&turn).then_some(0.25));
            }
            if let Some(now) = away.say(at) {
                now.check().unwrap();
                said.push((at, now));
            }
        }
        // Once a second for a minute, and at once where someone came and went.
        let came = said
            .iter()
            .position(|(_, now)| now.someone)
            .expect("someone came");
        assert_eq!(said[came].0, 30 * S, "said at once");
        assert_eq!(said[came].1.someone_now, Some(true));
        assert_eq!(
            said[came - 1],
            (
                29 * S,
                RoomPresence {
                    someone: false,
                    someone_now: Some(false),
                    nobody_s: 29,
                    seen_empty: false,
                    by: None,
                }
            )
        );
        // Not seen now from 5 s after the last face (30.5 s), said at once.
        let unseen = said
            .iter()
            .position(|(_, now)| now.someone && now.someone_now == Some(false))
            .map(|at| said[at])
            .unwrap();
        assert_eq!(
            unseen,
            (
                S * 355 / 10,
                RoomPresence {
                    someone: true,
                    someone_now: Some(false),
                    nobody_s: 0,
                    seen_empty: false,
                    by: Some(SeenBy::Face),
                }
            )
        );
        // Someone until 20 s after the last face, nobody then.
        let went = said
            .iter()
            .rposition(|(_, now)| now.someone)
            .map(|at| said[at + 1])
            .unwrap();
        assert_eq!(
            went,
            (
                S * 505 / 10,
                RoomPresence {
                    someone: false,
                    someone_now: Some(false),
                    nobody_s: 20,
                    seen_empty: false,
                    by: None,
                }
            )
        );
        assert!(said.windows(2).all(|pair| pair[1].0 - pair[0].0 <= S));
        assert_eq!(said.len(), 61, "{said:?}");
    }

    #[test]
    fn a_face_counts_when_sure_or_near() {
        // A far face the detector is unsure of, as the empty desk's evenings
        // found them: no one.
        assert!(!face_counts(0.62, 0.04));
        assert!(!face_counts(0.69, 0.099));
        // Sure, however small: someone across the room facing the lamp.
        assert!(face_counts(0.70, 0.03));
        // Near, however unsure: a guest at the desk turned sideways.
        assert!(face_counts(0.65, 0.18));
        assert!(face_counts(0.61, NEAR_TALL));
    }

    /// Head down writing, or turned away: the face gone, the body in view.
    #[test]
    fn a_sure_body_holds_someone_a_face_showed() {
        let mut away = Away::default();
        looks(&mut away, 0, 10, true);
        // The face gone at 9.5 s; a sure body every 2 s until 40 s.
        let mut at = 10 * S;
        while at < 60 * S {
            away.looked(at, None);
            if at <= 40 * S && at.is_multiple_of(2 * S) {
                away.body_run(at, true);
            }
            at += S / 2;
        }
        let held = away.now(40 * S).unwrap();
        assert_eq!(
            (held.someone, held.someone_now, held.nobody_s, held.by),
            (true, Some(true), 0, Some(SeenBy::Face)),
            "the face's by, held by the body"
        );
        assert_eq!(away.now(44 * S), present(true, true, 0));
        assert_eq!(
            away.now(45 * S),
            present(true, false, 0),
            "not now 5 s after the last body"
        );
        assert_eq!(away.now(59 * S + S / 2), present(true, false, 0));
        assert_eq!(
            away.now(60 * S),
            present(false, false, 20),
            "nobody 20 s after it"
        );
        assert_eq!(away.cause(), "face, 0.25 of the picture tall");
    }

    /// A body run on a frame from just before a leaving was said, read just
    /// after: nobody stays nobody, never someone again.
    #[test]
    fn a_body_read_after_nobody_was_said_is_too_late() {
        let mut away = Away::default();
        let mut said = Vec::new();
        for turn in 0..300u64 {
            let at = turn * S / 10;
            if turn % 5 == 0 {
                away.looked(at, (turn < 10).then_some(0.25));
            }
            // The face's last look at 0.5 s; nobody said at 20.5 s. A body
            // from 20.45 s is read at 20.6 s.
            if turn == 206 {
                away.body_run(S * 2045 / 100, true);
            }
            if let Some(now) = away.say(at) {
                said.push(now.someone);
            }
        }
        let went = said.iter().position(|someone| !someone).unwrap();
        assert!(said[went..].iter().all(|someone| !someone), "{said:?}");
    }

    /// The face gone and the body looked for: runs that find nobody to hold
    /// (no body, or one not sure) end the pause 3.5 s after the face, not 20:
    /// a face that left with no body seen after it ([`FACE_LEFT_US`]).
    /// Fewer runs, or runs within a second, are not a look: the pause holds.
    #[test]
    fn the_body_looked_for_and_nobody_found_ends_the_pause() {
        let mut away = Away::default();
        looks(&mut away, 0, 10, true);
        let mut at = 10 * S;
        while at < 30 * S {
            away.looked(at, None);
            away.body_run(at, false);
            at += S / 2;
        }
        assert_eq!(away.seen_empty_ends(), Some(FACE_LEFT_US));
        assert_eq!(away.now(12 * S + S / 2), present(true, true, 0));
        assert_eq!(
            away.now(13 * S),
            present(false, false, 3),
            "nobody now either"
        );
        assert_eq!(away.now(29 * S), present(false, false, 19));
        // A face again: someone, and the runs before it count no more.
        away.looked(30 * S, Some(0.25));
        looks(&mut away, 30, 37, false);
        assert_eq!(away.now(34 * S), present(true, true, 0));
        assert_eq!(away.now(36 * S), present(true, false, 0));
        // Two runs, half a second apart: the pause holds its 20 s.
        let mut few = Away::default();
        looks(&mut few, 0, 10, true);
        few.body_run(10 * S, false);
        few.body_run(10 * S + S / 2, false);
        looks(&mut few, 10, 30, false);
        assert_eq!(few.now(29 * S), present(true, false, 0));
        assert_eq!(few.now(29 * S + S / 2), present(false, false, 20));
    }

    /// The camera closes: a body run from its last frames, read after the
    /// last look, says nothing once the looks stop, and when they come back
    /// it counts for nothing, as a face from before would.
    #[test]
    fn a_body_run_read_after_the_last_look_as_the_camera_closes_changes_nothing() {
        let mut away = Away::default();
        // The last look at 9.5 s, with a face.
        looks(&mut away, 0, 10, true);
        away.body_run(9 * S + 800_000, true);
        away.body_run(16 * S, true);
        assert_eq!(away.now(14 * S), present(true, true, 0));
        assert_eq!(away.now(14 * S + S / 2), None, "not looking");
        assert_eq!(away.now(17 * S), None, "not looking");
        // Looking again from 30 s, nobody in view: nobody, counted from 30 s.
        looks(&mut away, 30, 32, false);
        assert_eq!(away.now(32 * S), present(false, false, 2));
    }

    #[test]
    fn a_body_never_begins_anyone() {
        // An empty room: a body (a poster, a coat) is nobody.
        let mut away = Away::default();
        looks(&mut away, 0, 30, false);
        away.body_run(29 * S, true);
        assert_eq!(away.now(30 * S), present(false, false, 30));
        // Someone left 20 s ago: a body after that begins nobody again.
        let mut left = Away::default();
        looks(&mut left, 0, 10, true);
        looks(&mut left, 10, 40, false);
        left.body_run(30 * S, true);
        assert_eq!(left.now(31 * S), present(false, false, 21));
        // A face from before the eyes were shut holds no body after.
        let mut shut = Away::default();
        looks(&mut shut, 0, 10, true);
        looks(&mut shut, 16, 20, false);
        shut.body_run(17 * S, true);
        assert_eq!(shut.now(18 * S), present(false, false, 2));
    }

    #[test]
    fn a_body_holds_at_most_ten_minutes_after_the_last_face() {
        let mut away = Away::default();
        looks(&mut away, 0, 1, true);
        // The face at 0.5 s, then a body every 5 s for 15 minutes, looks
        // every 500 ms, fed up to each moment asked about.
        let mut at = S;
        let mut feed = |away: &mut Away, to: u64| {
            while at <= to {
                away.looked(at, None);
                if at.is_multiple_of(5 * S) {
                    away.body_run(at, true);
                }
                at += S / 2;
            }
        };
        // The last body that counts: 600 s, under 600 s after the face. The
        // runs after it hold nobody, and the body held them alone, so the
        // pause holds its 20 s: nobody at 620 s.
        feed(&mut away, 600 * S);
        assert_eq!(away.now(600 * S), present(true, true, 0));
        feed(&mut away, 619 * S + S / 2);
        assert_eq!(away.now(619 * S + S / 2), present(true, false, 0));
        feed(&mut away, 620 * S);
        assert_eq!(away.now(620 * S), present(false, false, 20));
        feed(&mut away, 899 * S + S / 2);
        assert_eq!(away.now(899 * S), present(false, false, 299));
    }

    /// Looks every 500 ms from `from` to `to` (s) with no face, and a body
    /// run on each: sure while `sure` says so.
    fn runs(away: &mut Away, from: u64, to: u64, sure: impl Fn(u64) -> bool) {
        let mut at = from * S;
        while at < to * S {
            away.looked(at, None);
            away.place_run(at, sure(at));
            away.body_run(at, sure(at));
            at += S / 2;
        }
    }

    /// Head down on lamp-9e5f (16 Dec, 250 to 256 s of the material): the
    /// face gone, a sure body a second after it, then none for 4.7 s, then
    /// sure again. A body seen after the face keeps the 5 s: the person is
    /// held through MoveNet's gap.
    #[test]
    fn a_body_seen_after_the_face_ends_no_sooner_than_five_seconds() {
        let mut away = Away::default();
        looks(&mut away, 0, 10, true);
        // The face's last look at 9.5 s; a sure body at 10.5 s, none to 15 s,
        // sure from 15 s.
        runs(&mut away, 10, 15, |at| at == 10 * S + S / 2);
        assert_eq!(
            away.seen_empty_ends(),
            Some(seconds_us(RoomPresence::NOW_WITHIN_S))
        );
        assert_eq!(away.now(14 * S + S / 2), present(true, true, 0));
        runs(&mut away, 15, 20, |_| true);
        assert_eq!(away.now(20 * S), present(true, true, 0));
        // A body a quarter second after the face, on the face's own frame
        // said late: the face's 3.5 s.
        let mut same = Away::default();
        looks(&mut same, 0, 10, true);
        same.body_run(9 * S + 3 * S / 4, true);
        runs(&mut same, 10, 20, |_| false);
        assert_eq!(same.seen_empty_ends(), Some(FACE_LEFT_US));
        assert_eq!(same.now(13 * S), present(true, true, 0));
        assert_eq!(same.now(13 * S + S / 4), present(false, false, 3));
    }

    /// Head down writing for a while, held by the body alone: the body lost
    /// then is no leaving, and the pause holds its 20 s.
    #[test]
    fn a_body_that_held_them_alone_keeps_the_twenty_second_pause() {
        let empty = |nobody_s| {
            present(false, false, nobody_s).map(|now| RoomPresence {
                seen_empty: true,
                ..now
            })
        };
        let mut away = Away::default();
        looks(&mut away, 0, 10, true);
        // Sure from 10 s to 14 s (alone 4.5 s past the face at 9.5 s), then
        // runs that find none.
        runs(&mut away, 10, 40, |at| at <= 14 * S);
        assert_eq!(away.seen_empty_ends(), None);
        assert_eq!(away.now(18 * S + S / 2), present(true, true, 0));
        assert_eq!(away.now(19 * S), present(true, false, 0));
        assert_eq!(away.now(33 * S + S / 2), present(true, false, 0));
        assert_eq!(away.now(34 * S), empty(20));
        // Alone 3 s to the tenth (to 12.5 s): the pause, not the body's 5 s.
        let mut three = Away::default();
        looks(&mut three, 0, 10, true);
        runs(&mut three, 10, 40, |at| at <= 12 * S + S / 2);
        assert_eq!(three.seen_empty_ends(), None);
        assert_eq!(three.now(17 * S + S / 2), present(true, false, 0));
        assert_eq!(three.now(32 * S + S / 2), empty(20));
        // Alone under 3 s (to 12 s, 2.5 s past the face): the body's 5 s.
        let mut short = Away::default();
        looks(&mut short, 0, 10, true);
        runs(&mut short, 10, 30, |at| at <= 12 * S);
        assert_eq!(short.now(16 * S + S / 2), present(true, true, 0));
        assert_eq!(short.now(17 * S), present(false, false, 5));
        // The face again resets it: a face that leaves then ends at 3.5 s.
        looks(&mut away, 40, 41, true);
        runs(&mut away, 41, 50, |_| false);
        assert_eq!(away.seen_empty_ends(), Some(FACE_LEFT_US));
        assert_eq!(away.now(44 * S), present(false, false, 3));
    }

    /// The journal's line at a leaving says why.
    #[test]
    fn a_leaving_says_why() {
        let mut face = Away::default();
        looks(&mut face, 0, 10, true);
        runs(&mut face, 10, 20, |_| false);
        assert_eq!(
            face.left(13 * S),
            "the room seen empty, 3.5 s after a face with no body seen after it"
        );
        let mut body = Away::default();
        looks(&mut body, 0, 10, true);
        runs(&mut body, 10, 20, |at| at == 11 * S);
        assert_eq!(
            body.left(16 * S),
            "the room seen empty, 5 s after a body seen after the face"
        );
        // No body runs: the 20 s.
        let mut no_runs = Away::default();
        looks(&mut no_runs, 0, 10, true);
        looks(&mut no_runs, 10, 40, false);
        assert_eq!(no_runs.left(30 * S), "nothing for 20 s");
        // Runs on a dark picture: the 20 s, and why.
        let mut dark = Away::default();
        looks(&mut dark, 0, 10, true);
        dark.lit(30.0);
        runs(&mut dark, 10, 31, |_| false);
        assert_eq!(dark.left(30 * S), "nothing for 20 s, the picture dark");
        assert_eq!(
            Away::default().left(0),
            "nothing since the eyes began looking"
        );
    }

    /// A dim room: the body runs on the plain picture see nothing, and a run
    /// that finds nobody then is no look at the room. The pause holds its
    /// 20 s; lit again, the runs count again.
    #[test]
    fn in_a_dark_picture_a_run_that_finds_nobody_is_no_look() {
        let mut away = Away::default();
        looks(&mut away, 0, 10, true);
        away.lit(crate::dark::DARK_UNDER - 1.0);
        runs(&mut away, 10, 31, |_| false);
        assert_eq!(away.now(29 * S), present(true, false, 0));
        assert_eq!(away.now(29 * S + S / 2), present(false, false, 20));
        // Lit: a face, then the room seen empty ends it at 3.5 s.
        away.lit(crate::dark::DARK_UNDER);
        looks(&mut away, 40, 41, true);
        runs(&mut away, 41, 50, |_| false);
        assert_eq!(away.now(44 * S), present(false, false, 3));
    }

    /// Whatever ends `someone`, `someone_now` never says someone while it
    /// is false (`RoomPresence::check`).
    #[test]
    fn someone_now_never_outlasts_someone() {
        let mut away = Away::default();
        let mut at = 0;
        while at < 60 * S {
            away.looked(at, (at < 10 * S).then_some(0.25));
            if at >= 10 * S {
                away.body_run(at, false);
            }
            if let Some(now) = away.say(at) {
                now.check().unwrap();
            }
            at += S / 10;
        }
    }

    /// The eyes as they are used, a look every 500 ms from `from` to `to` (s): a body is looked for while
    /// someone is there and while the place asks. Told: how many runs that took, and whether the place was
    /// last said to be seen empty.
    fn lives(away: &mut Away, (from, to): (u64, u64), face: bool, body: bool) -> (u32, bool) {
        lives_as(away, (from, to), face, (body, body))
    }

    /// The same with a body found that is sure or not.
    fn lives_as(
        away: &mut Away,
        (from, to): (u64, u64),
        face: bool,
        (found, sure): (bool, bool),
    ) -> (u32, bool) {
        let (mut runs, mut empty) = (0, false);
        for half in from * 2..to * 2 {
            let at = half * S / 2;
            away.looked(at, face.then_some(0.25));
            if away.now(at).unwrap().someone || away.asks(at) {
                away.place_run(at, found);
                away.body_run(at, sure);
                runs += 1;
            }
            if let Some(now) = away.say(at) {
                now.check().unwrap();
                empty = now.seen_empty;
                assert!(!(now.someone && empty), "{half}");
            }
        }
        (runs, empty)
    }

    /// Somebody falls asleep at the desk, their face down. After ten minutes their body counts for nobody
    /// any more, and the place is not empty for it. It is, 20 s after they went.
    #[test]
    fn a_place_with_a_body_that_no_longer_counts_is_not_seen_empty() {
        let mut away = Away::default();
        assert!(!lives(&mut away, (0, 60), true, true).1);
        assert!(!lives(&mut away, (60, 700), false, true).1);
        assert!(!away.now(700 * S).unwrap().someone, "past the ten minutes");
        let (runs, empty) = lives(&mut away, (700, 1_300), false, true);
        assert!(!empty);
        assert!((590..=600).contains(&runs), "once a second: {runs}");
        // Slumped further, one shoulder in view: found, and never sure.
        let mut slumped = Away::default();
        lives(&mut slumped, (0, 60), true, true);
        lives(&mut slumped, (60, 660), false, true);
        assert!(!lives_as(&mut slumped, (660, 1_300), false, (true, false)).1);
        assert!(!slumped.now(1_300 * S).unwrap().someone);
        assert!(lives(&mut slumped, (1_300, 1_325), false, false).1);
        assert!(!lives(&mut away, (1_300, 1_320), false, false).1);
        assert!(lives(&mut away, (1_320, 1_325), false, false).1);
        // Known, it isn't looked for any more, until a face is seen.
        assert_eq!(lives(&mut away, (1_325, 1_400), false, false), (0, true));
        assert!(!lives(&mut away, (1_400, 1_402), true, true).1);
        // They walk out: nobody at once, and seen empty after the 20 s.
        assert!(!lives(&mut away, (1_402, 1_420), false, false).1);
        assert!(lives(&mut away, (1_420, 1_425), false, false).1);
    }

    /// MoveNet loses a bent body for some seconds, and a look in the dark sees none: neither is an empty
    /// place. Nor is one that the eyes haven't looked at since they were shut.
    #[test]
    fn a_lost_body_and_the_dark_are_no_empty_place() {
        let mut away = Away::default();
        lives(&mut away, (0, 60), true, true);
        lives(&mut away, (60, 700), false, true);
        for turn in 0..20 {
            let from = 700 + turn * 20;
            assert!(!lives(&mut away, (from, from + 15), false, false).1);
            assert!(!lives(&mut away, (from + 15, from + 20), false, true).1);
        }
        assert!(lives(&mut away, (1_100, 1_130), false, false).1);
        away.lit(0.0);
        assert_eq!(lives(&mut away, (1_130, 1_800), false, false), (0, false));
        away.lit(100.0);
        assert!(!lives(&mut away, (1_800, 1_815), false, false).1);
        assert!(lives(&mut away, (1_815, 1_825), false, false).1);
        // Shut for a minute.
        assert!(!lives(&mut away, (1_885, 1_900), false, false).1);
        assert!(lives(&mut away, (1_900, 1_910), false, false).1);
    }
}
