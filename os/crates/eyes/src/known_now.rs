//! The one known at the lamp, as the eyes answer it on the bus's `eyes/who`
//! (`{"known":true}`, [`pai_msgs::known::KNOWN_ASK`], and
//! `{"tellable_check":[ids]}`), in this process's memory alone (#10152).
//!
//! It replaces the `known` file and its siblings the eyes kept in
//! `/run/pai-eyes` (`--known-file`): the name and id (`known`), the face
//! beside it (`known-face`), the held mark (`known-held`), the name moved
//! aside while held unsure (`known-unsure`, `known-unsure-face`) and the
//! names of those who said yes to being named (`tellable`). The required-face
//! v2 record (`known-required-face-v2`) went with the eyes' required-face
//! trial, so the answer's `v2` is never given here. Each part keeps the
//! `Instant` it was written or renewed at, as each file kept its modified
//! time, so every reader keeps the bounds it had: a name is answered with
//! its age, and the reader decides ([`pai_msgs::known::FRESH`]). The
//! changes are the files' own, made at once: no reader ever sees half of
//! one, so the order the files were written in (the name before the face,
//! the held mark before the name) no longer matters.
//!
//! A reader that must hear a change as soon as the file would have shown
//! it keeps a wait on the bus's `eyes/known` (`{"known_wait":REV}`,
//! [`Waiters`]): answered at once when its count is old, again as soon as
//! any part changes or is renewed, and at least every
//! [`pai_msgs::known::SUBSCRIBE_HEARTBEAT`]. The who socket's subscription
//! (`{"known_subscribe":true}`) went with that socket (#10152).
use pai_msgs::known::{FRESH, KnownAnswer, KnownFace, KnownUnsure, PhotoFace, SUBSCRIBE_HEARTBEAT};
use std::time::Instant;

/// Whose a wait is, as the caller check named it
/// (`who_callers::Asker`): its share of the room, and how much it is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    /// pai-voice: its few processes (three read today), with room for a
    /// restart's new ones before the old are dropped.
    Voice,
    /// pai-skills: its one wait, and one for a restart.
    Skills,
    /// pai-world: its one wait, and one for a restart.
    World,
    /// Root by hand (a person's check, the lamp kit's count).
    ByHand,
}

impl Of {
    /// The most waits of this caller kept at once.
    pub const fn most(self) -> usize {
        match self {
            Self::Voice => 5,
            Self::Skills | Self::World => 2,
            Self::ByHand => 1,
        }
    }

    /// What of `answer` it is told: the voice and root by hand all of it, the
    /// skills the name, its id and its age alone ([`KnownAnswer::for_skills`]),
    /// pai-world the ids, the faces and the ages, and no name
    /// ([`KnownAnswer::for_world`]).
    pub fn told(self, answer: KnownAnswer) -> KnownAnswer {
        match self {
            Self::Voice | Self::ByHand => answer,
            Self::Skills => answer.for_skills(),
            Self::World => answer.for_world(),
        }
    }
}

/// One name kept: the old `known` file's words and the face beside them.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Record {
    name: String,
    id: Option<String>,
    face: Option<String>,
    /// When it was written or last renewed.
    at: Instant,
}

impl Record {
    fn new(name: &str, id: Option<&str>, face: Option<&str>) -> Self {
        Self {
            name: name.to_owned(),
            id: id.map(str::to_owned),
            face: face.map(str::to_owned),
            at: Instant::now(),
        }
    }
}

/// The one known at the lamp, and the names that may be said.
#[derive(Debug, Default)]
pub struct KnownNow {
    /// The name of the one known at the lamp (the old `known`).
    record: Option<Record>,
    /// The one known held unsure, moved aside so no reader of the name sees
    /// them (the old `known-unsure`, [`Self::hold_unsure`]).
    unsure: Option<Record>,
    /// The held mark: the name kept by a hold, not matched (the old
    /// `known-held`, [`Self::mark_held`]).
    held: Option<Instant>,
    /// The name is held by the place alone ([`Self::goes_by_place`]).
    by_place: bool,
    /// Everybody else in view who is known, as (passing id, memory's id), and
    /// when they were matched ([`crate::others`], [`Self::keep_others`]).
    others: Vec<(String, String)>,
    others_at: Option<Instant>,
    /// The passing id of the face at the lamp that came from a photo, whether its person was asked
    /// about it, and when it was matched ([`Self::keep_photo`]).
    photo: Option<(String, bool, Instant)>,
    /// The names of those who said yes to being named (the old `tellable`).
    tellable: Vec<String>,
    /// Each change of `tellable` counted (the old file's modified time).
    names_rev: u64,
    /// Each change or renewal of any part counted: a wait is answered
    /// again when it moves ([`Waiters::turn`]).
    revision: u64,
    /// What who is known was at the last change, renewals aside, and when
    /// it changed (`pai_ipc::monotonic_us`).
    said: Option<Said>,
    changed_us: Option<u64>,
}

/// The parts of the answer a change is told by: not their ages.
type Said = (
    Option<(String, Option<String>, Option<String>)>,
    Option<(String, Option<String>, Option<String>)>,
    bool,
    bool,
    u64,
);

impl KnownNow {
    /// The name of the one known at the lamp, replaced whole, or nobody;
    /// and while speaking is judged their face's passing id, which goes
    /// with the name. With `PAI_MEMORY_STABLE_ID=on`, their memory id
    /// beside it. A let-go also ends an unsure hold and the held mark; a
    /// match or a print's keep decides an unsure hold and clears the held
    /// mark.
    pub fn keep(&mut self, name: Option<&str>, id: Option<&str>, face: Option<&str>) {
        self.record = name.map(|name| Record::new(name, id, face));
        self.unsure = None;
        self.held = None;
        self.touched();
    }

    /// [`Self::keep`] for a name kept by a hold (`PAI_FACE_STICKY`): the
    /// held mark set and left in place.
    pub fn keep_held(&mut self, name: &str, id: Option<&str>, face: Option<&str>) {
        self.mark_held();
        self.record = Some(Record::new(name, id, face));
        self.unsure = None;
        self.touched();
    }

    /// A check's named person: a real match with [`Self::keep`], a T7
    /// rematch (`rematched`) with [`Self::keep_held`], read and kept as
    /// theirs but never a forget, correction or rule (Friday's P1 on #7933).
    /// Nobody: let go.
    pub fn keep_found(
        &mut self,
        name: Option<&str>,
        id: Option<&str>,
        face: Option<&str>,
        rematched: bool,
    ) {
        match name {
            Some(name) if rematched => self.keep_held(name, id, face),
            _ => self.keep(name, id, face),
        }
    }

    /// An unsure check (`who::Unprinted::Unsure`, #5738): the name and its
    /// face move aside, so no reader of the name sees the one held; already
    /// unsure, renewed. Nobody known, nothing to hold.
    pub fn hold_unsure(&mut self) {
        if self.unsure.is_none() {
            let Some(record) = self.record.take() else {
                return;
            };
            self.unsure = Some(record);
        }
        if let Some(unsure) = self.unsure.as_mut() {
            unsure.at = Instant::now();
        }
        self.touched();
    }

    /// Whether the one known is held unsure now ([`Self::hold_unsure`]).
    pub fn is_unsure(&self) -> bool {
        self.unsure.is_some()
    }

    /// The held face's passing id while unsure, for a print that keeps
    /// them on it.
    pub fn unsure_face(&self) -> Option<String> {
        self.unsure
            .as_ref()
            .and_then(|unsure| unsure.face.clone())
            .filter(|face| !face.is_empty())
    }

    /// A held check (a miss within the hold): the name and its face stay
    /// as they are, renewed now, so a reader keeps naming the one held
    /// until the hold lets them go (#7146).
    pub fn renew(&mut self) {
        if let Some(record) = self.record.as_mut() {
            record.at = Instant::now();
            self.touched();
        }
    }

    /// The held mark set or renewed, with the name's renewal.
    pub fn mark_held(&mut self) {
        self.held = Some(Instant::now());
        self.touched();
    }

    /// Everybody else in view who is known, as matched at `at`. Counted only
    /// when it is others than before, so matching them again wakes no wait: a
    /// wait hears their new age with the one known's renewal, or its heartbeat.
    pub fn keep_others(&mut self, others: Vec<(String, String)>, at: Instant) {
        self.others_at = Some(at);
        if self.others != others {
            self.others = others;
            self.touched();
        }
    }

    /// The face from a photo at the lamp and whether its person was asked about it, as matched at
    /// `at`; or none. Counted as [`Self::keep_others`] is.
    pub fn keep_photo(&mut self, face: Option<(&str, bool)>, at: Instant) {
        let was = self.photo.as_ref();
        let same = was.map(|(face, asked, _)| (face.as_str(), *asked)) == face;
        self.photo = face.map(|(face, asked)| (face.to_owned(), asked, at));
        if !same {
            self.touched();
        }
    }

    /// Whether the name is held by the place alone now (`who::Held::by_place`): then it is nobody's for
    /// whoever goes by it ([`KnownAnswer::by_place`]), until a print reads them again.
    pub fn goes_by_place(&mut self, by_place: bool) {
        if self.by_place != by_place {
            self.by_place = by_place;
            self.touched();
        }
    }

    /// Its person has been asked about the face kept by [`Self::keep_photo`].
    pub fn photo_asked(&mut self) {
        if let Some((face, _, at)) = self.photo.take() {
            self.photo = Some((face, true, at));
            self.touched();
        }
    }

    /// One look, and whether each passing id is in it: another in view who is out of it is nobody known until
    /// the next check reads them, as somebody else may have their id by then.
    pub fn others_looked(&mut self, in_view: impl Fn(&str) -> bool) {
        let before = self.others.len();
        self.others.retain(|(face, _)| in_view(face));
        if self.others.len() != before {
            self.touched();
        }
    }

    /// The names of those who said yes to being named, as they are now;
    /// counted only when they change (#4493).
    pub fn keep_tellable(&mut self, names: &[String]) {
        if self.tellable != names {
            self.tellable = names.to_vec();
            self.names_rev += 1;
            self.touched();
        }
    }

    /// After any change or renewal: counted, and when what is said changed
    /// (not only an age), its time taken.
    fn touched(&mut self) {
        self.revision += 1;
        let part = |record: &Option<Record>| {
            record
                .as_ref()
                .map(|record| (record.name.clone(), record.id.clone(), record.face.clone()))
        };
        let said = (
            part(&self.record),
            part(&self.unsure),
            self.held.is_some(),
            self.by_place,
            self.names_rev,
        );
        if self.said.as_ref() != Some(&said) {
            self.said = Some(said);
            self.changed_us = Some(pai_ipc::monotonic_us());
        }
    }

    /// Each change or renewal of any part, counted.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether each of `named`, memory ids, is still someone who said yes
    /// ([`pai_msgs::known::tellable_among`]), as the names are now.
    pub fn tellable_check(&self, named: &[String]) -> bool {
        pai_msgs::known::tellable_among(&self.tellable, named)
    }

    /// The answer to `{"known":true}` at `now`, in full: the voice's (and
    /// root's by hand). Each part with its age as of `now`.
    pub fn answer(&self, now: Instant) -> KnownAnswer {
        let age_ms = |at: Instant| {
            u64::try_from(now.saturating_duration_since(at).as_millis()).unwrap_or(u64::MAX)
        };
        KnownAnswer {
            name: self.record.as_ref().map(|record| record.name.clone()),
            id: self.record.as_ref().and_then(|record| record.id.clone()),
            face: self.record.as_ref().and_then(|record| record.face.clone()),
            held: self
                .held
                .is_some_and(|at| now.saturating_duration_since(at) < FRESH),
            by_place: self.by_place && self.record.is_some(),
            unsure: self.unsure.as_ref().map(|unsure| KnownUnsure {
                name: unsure.name.clone(),
                id: unsure.id.clone(),
                face: unsure.face.clone(),
                age_ms: age_ms(unsure.at),
            }),
            v2: None,
            faces: self
                .others
                .iter()
                .zip(self.others_at.into_iter().cycle())
                .map(|((face, id), at)| KnownFace {
                    id: id.clone(),
                    face: face.clone(),
                    age_ms: age_ms(at),
                })
                .collect(),
            photo: self.photo.as_ref().map(|(face, asked, at)| PhotoFace {
                face: face.clone(),
                asked: *asked,
                age_ms: age_ms(*at),
            }),
            age_ms: self.record.as_ref().map(|record| age_ms(record.at)),
            changed_us: self.changed_us,
            names_rev: self.names_rev,
            rev: None,
        }
    }
}

/// One wait for who is known on the bus ([`pai_msgs::known::KNOWN_WAIT`]):
/// its call, kept until it is answered, whose it is, the count it was last
/// given, and since when it waits.
#[derive(Debug)]
struct Waiter<R> {
    call: R,
    of: Of,
    after: Option<u64>,
    since: Instant,
}

/// The waits for who is known on the eyes' bus service (`eyes/known`,
/// `{"known_wait":REV}`, #10152): the subscription's form there. A reader
/// keeps one call waiting and asks again as each is answered, so it hears
/// each change at the turn of the eyes' loop that made it, as a subscriber
/// did. Each caller within its own share ([`Of::most`]; a buggy caller
/// asking in a loop never takes the room the others keep): one past it is
/// given its call back, to be answered busy. A wait is answered at once when the count it names is not the
/// eyes' own ([`KnownNow::revision`]; a first wait names none), at the
/// loop's next turn after any change or renewal, and at the latest a
/// [`SUBSCRIBE_HEARTBEAT`] after it came. Answering is the caller's
/// (`answer`): a call whose caller is gone is the bus's to drop.
#[derive(Debug)]
pub struct Waiters<R> {
    waiting: Vec<Waiter<R>>,
    refused: u64,
}

impl<R> Default for Waiters<R> {
    fn default() -> Self {
        Self {
            waiting: Vec::new(),
            refused: 0,
        }
    }
}

impl<R> Waiters<R> {
    /// A wait `of` a caller after the count `after`: answered at once when
    /// that is not the eyes' count, else kept; given back when that
    /// caller's share is taken (to be answered busy).
    pub fn add(
        &mut self,
        call: R,
        of: Of,
        after: Option<u64>,
        known: &KnownNow,
        now: Instant,
        answer: &mut impl FnMut(R, KnownAnswer),
    ) -> Result<(), R> {
        if after != Some(known.revision()) {
            answer(call, waited(of, known, now));
            return Ok(());
        }
        if self.of(of) >= of.most() {
            self.refused += 1;
            return Err(call);
        }
        self.waiting.push(Waiter {
            call,
            of,
            after,
            since: now,
        });
        Ok(())
    }

    /// One turn of the eyes' loop: each wait answered whose count is not the
    /// eyes' own now, or that has waited a heartbeat.
    pub fn turn(
        &mut self,
        known: &KnownNow,
        now: Instant,
        answer: &mut impl FnMut(R, KnownAnswer),
    ) {
        let revision = known.revision();
        let mut kept = Vec::with_capacity(self.waiting.len());
        for waiter in std::mem::take(&mut self.waiting) {
            if waiter.after != Some(revision)
                || now.saturating_duration_since(waiter.since) >= SUBSCRIBE_HEARTBEAT
            {
                answer(waiter.call, waited(waiter.of, known, now));
            } else {
                kept.push(waiter);
            }
        }
        self.waiting = kept;
    }

    /// Every wait answered now, whatever its count: before the bus's kept
    /// calls are let go.
    pub fn answer_all(
        &mut self,
        known: &KnownNow,
        now: Instant,
        answer: &mut impl FnMut(R, KnownAnswer),
    ) {
        for waiter in std::mem::take(&mut self.waiting) {
            answer(waiter.call, waited(waiter.of, known, now));
        }
    }

    /// How many wait now.
    pub fn len(&self) -> usize {
        self.waiting.len()
    }

    /// Whether none does.
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    /// How many of `of` wait now.
    pub fn of(&self, of: Of) -> usize {
        self.waiting.iter().filter(|waiter| waiter.of == of).count()
    }

    /// Refused (no room) since the eyes started.
    pub fn refused(&self) -> u64 {
        self.refused
    }
}

/// A wait's answer: the answer as `of` is told it, with the eyes' count.
fn waited(of: Of, known: &KnownNow, now: Instant) -> KnownAnswer {
    of.told(KnownAnswer {
        rev: Some(known.revision()),
        ..known.answer(now)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Contract 0.374: a name held by the place alone is nobody's for the world and the skills, whoever
    /// waits hears it at once, and another in view who was gone is nobody known too.
    #[test]
    fn a_name_by_the_place_is_told_at_once_and_is_nobodys() {
        let id = "p-be9688998f085098";
        let mut known = KnownNow::default();
        let mut waiters = Waiters::default();
        let start = Instant::now();
        known.keep(Some("Ada"), Some(id), Some("f1"));
        known.keep_others(
            vec![("f2".to_owned(), "p-094a367b026246fb".to_owned())],
            start,
        );
        // Each wait asks again with the count it was given, and hears what changed.
        let mut told = |known: &KnownNow, after: Option<u64>| {
            let mut heard = None;
            waiters
                .add(1, Of::World, after, known, start, &mut |_, said| {
                    heard = Some(said)
                })
                .unwrap();
            waiters.turn(known, start, &mut |_, said| heard = Some(said));
            let told = heard.expect("told in the same turn");
            let faces: Vec<_> = told.faces.into_iter().map(|one| one.face).collect();
            (told.id, told.face, faces, told.rev)
        };
        let hers = (Some(id.to_owned()), Some("f1".to_owned()));
        let first = told(&known, None);
        assert_eq!((first.0, first.1), hers);
        assert_eq!(first.2, ["f2"]);
        known.goes_by_place(true);
        let held = told(&known, first.3);
        assert_eq!((held.0, held.1), (None, None));
        assert_eq!(held.2, ["f2"]);
        // The voice is told both, as it holds the name on purpose.
        let voice = known.answer(start);
        assert_eq!((voice.name.as_deref(), voice.by_place), (Some("Ada"), true));
        known.goes_by_place(false);
        let back = told(&known, held.3);
        assert_eq!((back.0, back.1), hers);
        // The other one is out of one look.
        known.others_looked(|_| true);
        assert_eq!(known.answer(start).faces.len(), 1);
        known.others_looked(|face| face == "f1");
        assert!(told(&known, back.3).2.is_empty());
        // Nobody known is nobody by the place.
        known.goes_by_place(true);
        known.keep(None, None, None);
        assert!(!known.answer(start).by_place);
    }

    /// The bus's waits (#10152): answered at once for a count not the eyes'
    /// own, kept for their own, answered at the turn after a change or a
    /// heartbeat on, each caller within its share, the skills told their cut.
    #[test]
    fn a_wait_is_answered_at_a_change_or_a_heartbeat_and_kept_within_its_share() {
        let mut known = KnownNow::default();
        let mut waiters = Waiters::default();
        let start = Instant::now();
        let mut answered: Vec<(u32, KnownAnswer)> = Vec::new();
        // A first wait names no count: answered at once, with the count.
        waiters
            .add(1, Of::Voice, None, &known, start, &mut |call, said| {
                answered.push((call, said))
            })
            .unwrap();
        let rev = answered[0].1.rev;
        assert_eq!(rev, Some(known.revision()));
        // A wait on the eyes' own count is kept.
        for call in 2..7 {
            waiters
                .add(call, Of::Voice, rev, &known, start, &mut |call, said| {
                    answered.push((call, said))
                })
                .unwrap();
        }
        assert_eq!(waiters.len(), 5);
        // Past the voice's share: given back, to be answered busy.
        assert_eq!(
            waiters.add(7, Of::Voice, rev, &known, start, &mut |call, said| answered
                .push((call, said))),
            Err(7)
        );
        assert_eq!(waiters.refused(), 1);
        waiters
            .add(8, Of::Skills, rev, &known, start, &mut |call, said| {
                answered.push((call, said))
            })
            .unwrap();
        // No change, no heartbeat: nothing.
        waiters.turn(
            &known,
            start + Duration::from_millis(500),
            &mut |call, said| answered.push((call, said)),
        );
        assert_eq!(answered.len(), 1);
        // A change: every wait answered at the turn, the skills their cut.
        known.keep(Some("Ada"), Some("p1"), Some("f1"));
        waiters.turn(
            &known,
            start + Duration::from_millis(600),
            &mut |call, said| answered.push((call, said)),
        );
        assert_eq!(answered.len(), 7);
        assert!(waiters.is_empty());
        let (_, skills) = answered.iter().find(|(call, _)| *call == 8).unwrap();
        assert_eq!(skills.name.as_deref(), Some("Ada"));
        assert_eq!(skills.face, None);
        assert_eq!(skills.rev, Some(known.revision()));
        let (_, voice) = answered.iter().find(|(call, _)| *call == 2).unwrap();
        assert_eq!(voice.face.as_deref(), Some("f1"));
        // A wait on the new count waits a heartbeat at most.
        let rev = Some(known.revision());
        let at = start + Duration::from_secs(2);
        waiters
            .add(9, Of::ByHand, rev, &known, at, &mut |call, said| {
                answered.push((call, said))
            })
            .unwrap();
        waiters.turn(
            &known,
            at + Duration::from_millis(999),
            &mut |call, said| answered.push((call, said)),
        );
        assert_eq!(answered.len(), 7);
        waiters.turn(&known, at + SUBSCRIBE_HEARTBEAT, &mut |call, said| {
            answered.push((call, said))
        });
        assert_eq!(answered.len(), 8);
        // A count the eyes no longer have (a restart): answered at once.
        waiters
            .add(
                10,
                Of::Voice,
                Some(u64::MAX),
                &known,
                at,
                &mut |call, said| answered.push((call, said)),
            )
            .unwrap();
        assert_eq!(answered.len(), 9);
        // All answered before the bus lets its kept calls go.
        waiters
            .add(11, Of::Voice, rev, &known, at, &mut |call, said| {
                answered.push((call, said))
            })
            .unwrap();
        waiters.answer_all(&known, at, &mut |call, said| answered.push((call, said)));
        assert_eq!(answered.len(), 10);
        assert!(waiters.is_empty());
    }

    /// A match, its renewal, a let-go: the name and face together, aged
    /// from their last write; the held mark and an unsure hold end with a
    /// match or a let-go.
    #[test]
    fn the_one_known_is_kept_renewed_and_let_go_as_the_files_were() {
        let mut known = KnownNow::default();
        let now = Instant::now();
        assert_eq!(known.answer(now), KnownAnswer::default(), "nobody");
        known.keep(
            Some("Generated Person"),
            Some("p-0000000000000001"),
            Some("f3"),
        );
        let said = known.answer(Instant::now());
        assert_eq!(said.name.as_deref(), Some("Generated Person"));
        assert_eq!(said.id.as_deref(), Some("p-0000000000000001"));
        assert_eq!(said.face.as_deref(), Some("f3"));
        assert!(!said.held && said.unsure.is_none());
        let later = Instant::now() + Duration::from_secs(3);
        assert!(known.answer(later).age_ms.unwrap() >= 3_000, "aged");
        known.renew();
        assert!(
            known.answer(Instant::now()).age_ms.unwrap() < 1_000,
            "renewed"
        );
        // Held: the mark with the renewal, cleared by a match.
        known.mark_held();
        known.renew();
        assert!(known.answer(Instant::now()).held);
        assert!(!known.answer(Instant::now() + FRESH).held, "a stale mark");
        known.keep(Some("Generated Person"), None, None);
        assert!(!known.answer(Instant::now()).held, "a match clears it");
        assert_eq!(known.answer(Instant::now()).face, None, "no face given");
        known.keep_found(Some("Generated Person"), None, Some("f4"), true);
        assert!(known.answer(Instant::now()).held, "a rematch is held");
        known.keep(None, None, None);
        let answer = known.answer(Instant::now());
        assert_eq!(
            answer,
            KnownAnswer {
                changed_us: answer.changed_us,
                ..KnownAnswer::default()
            }
        );
    }

    /// Unsure: the name moves aside, so no reader of the name sees it, with
    /// its face; renewed while unsure; a print's keep or a let-go decides.
    #[test]
    fn an_unsure_hold_moves_the_name_aside_until_a_print_decides() {
        let mut known = KnownNow::default();
        known.hold_unsure();
        assert!(!known.is_unsure(), "nobody known, nothing to hold");
        known.keep(Some("Generated Person"), None, Some("f3"));
        known.hold_unsure();
        assert!(known.is_unsure());
        let said = known.answer(Instant::now());
        assert_eq!((said.name, said.face, said.age_ms), (None, None, None));
        let unsure = said.unsure.expect("held aside");
        assert_eq!(unsure.name, "Generated Person");
        assert_eq!(unsure.face.as_deref(), Some("f3"));
        assert_eq!(known.unsure_face().as_deref(), Some("f3"));
        known.renew();
        assert!(
            known.is_unsure(),
            "a renewal of the name renews nothing aside"
        );
        known.hold_unsure();
        assert!(known.answer(Instant::now()).unsure.unwrap().age_ms < 1_000);
        known.keep(Some("Generated Person"), None, Some("f3"));
        assert!(!known.is_unsure(), "a print decides");
        assert_eq!(
            known.answer(Instant::now()).name.as_deref(),
            Some("Generated Person")
        );
        known.hold_unsure();
        known.keep(None, None, None);
        assert!(!known.is_unsure() && known.answer(Instant::now()).unsure.is_none());
    }

    /// The names that may be said change the count only when they change;
    /// a check is every one named among them, never an empty or unbounded
    /// one.
    #[test]
    fn the_names_that_may_be_said_are_counted_and_checked_without_a_name_out() {
        let mut known = KnownNow::default();
        let rev = |known: &KnownNow| known.answer(Instant::now()).names_rev;
        assert_eq!(rev(&known), 0);
        let names = vec!["Generated Person".to_owned()];
        known.keep_tellable(&names);
        assert_eq!(rev(&known), 1);
        known.keep_tellable(&names);
        assert_eq!(rev(&known), 1, "the same names: no change");
        let id = pai_msgs::known::person_id("Generated Person");
        assert!(known.tellable_check(std::slice::from_ref(&id)));
        assert!(!known.tellable_check(&[]));
        assert!(!known.tellable_check(&[pai_msgs::known::person_id("Other")]));
        known.keep_tellable(&[]);
        assert_eq!(rev(&known), 2, "taken back");
        assert!(!known.tellable_check(&[id]));
    }

    /// A forget lets go the one known as the eyes' loop does on its answer
    /// (`keep(None, None, None)`, main.rs): known fresh and held, or held
    /// unsure, an ask right after it is answered nobody, and a wait already
    /// kept on `eyes/known` is answered nobody at that same turn, with no
    /// camera frame between (Reviewer 3's HOLD on #10686).
    #[test]
    fn a_forget_lets_go_a_fresh_or_unsure_one_for_the_next_ask_and_a_wait_at_once() {
        for unsure in [false, true] {
            let mut known = KnownNow::default();
            known.keep(
                Some("Generated Person"),
                Some("p-0000000000000001"),
                Some("f3"),
            );
            if unsure {
                known.hold_unsure();
            } else {
                known.mark_held();
            }
            let start = Instant::now();
            let mut waiters = Waiters::default();
            let mut answered: Vec<(Of, KnownAnswer)> = Vec::new();
            let rev = Some(known.revision());
            for of in [Of::Voice, Of::Skills, Of::World] {
                waiters
                    .add(of, of, rev, &known, start, &mut |of, said| {
                        answered.push((of, said))
                    })
                    .unwrap();
            }
            assert!(answered.is_empty(), "all wait on the eyes' own count");
            // The forget, and no look after it.
            known.keep(None, None, None);
            let asked = known.answer(start);
            assert_eq!(
                asked,
                KnownAnswer {
                    changed_us: asked.changed_us,
                    names_rev: asked.names_rev,
                    ..KnownAnswer::default()
                },
                "an ask right after the forget (unsure: {unsure})"
            );
            // The same turn, no heartbeat due: each wait is answered nobody.
            waiters.turn(&known, start, &mut |of, said| answered.push((of, said)));
            assert_eq!(answered.len(), 3, "unsure: {unsure}");
            assert!(waiters.is_empty());
            for (of, said) in &answered {
                assert_eq!(
                    (
                        said.name.as_deref(),
                        said.id.as_deref(),
                        said.unsure.is_some(),
                        said.held
                    ),
                    (None, None, false, false),
                    "{of:?} (unsure: {unsure})"
                );
            }
        }
    }

    /// Everybody else known is told to pai-world by id and never by name, the
    /// skills hear of none, and only other people than before wake a wait: the
    /// same again has its new age and wakes nobody.
    #[test]
    fn everybody_else_is_told_to_the_world_and_only_a_change_wakes_a_wait() {
        let mut known = KnownNow::default();
        let start = Instant::now();
        known.keep(
            Some("Generated Person"),
            Some("p-0000000000000001"),
            Some("f1"),
        );
        let changed = known.answer(start).changed_us;
        let other = || vec![("f2".to_owned(), "p-0000000000000002".to_owned())];
        let revision = known.revision();
        known.keep_others(other(), start);
        assert_eq!(known.revision(), revision + 1);
        let later = start + Duration::from_secs(2);
        known.keep_others(other(), later);
        assert_eq!(known.revision(), revision + 1, "matched again");
        let now = later + Duration::from_millis(300);
        let world = Of::World.told(known.answer(now));
        assert_eq!(
            world.faces,
            [KnownFace {
                id: "p-0000000000000002".into(),
                face: "f2".into(),
                age_ms: 300,
            }]
        );
        assert_eq!((world.name, world.face.as_deref()), (None, Some("f1")));
        assert!(Of::Skills.told(known.answer(now)).faces.is_empty());
        // The one known is as they were, and so is when that changed.
        assert_eq!(known.answer(now).changed_us, changed);
        known.keep(None, None, None);
        assert_eq!(known.answer(now).faces.len(), 1, "still in view");
        known.keep_others(Vec::new(), now);
        assert_eq!(known.revision(), revision + 3);
        assert!(known.answer(now).faces.is_empty());
    }

    /// A face from a photo is told to pai-world by its passing id and whether its person was asked,
    /// with no name and nobody known; the skills hear nothing of it. Only another face than before,
    /// or the asking, wakes a wait.
    #[test]
    fn a_face_from_a_photo_is_told_to_the_world_alone_until_its_person_said() {
        let mut known = KnownNow::default();
        let start = Instant::now();
        known.keep(None, None, None);
        let revision = known.revision();
        known.keep_photo(Some(("f4", false)), start);
        let later = start + Duration::from_secs(2);
        known.keep_photo(Some(("f4", false)), later);
        assert_eq!(known.revision(), revision + 1, "matched again");
        let world = Of::World.told(known.answer(later + Duration::from_millis(300)));
        let photo = |asked| PhotoFace {
            face: "f4".into(),
            asked,
            age_ms: 300,
        };
        assert_eq!(
            (world.photo, world.name, world.id),
            (Some(photo(false)), None, None)
        );
        assert_eq!(Of::Skills.told(known.answer(later)).photo, None);
        known.photo_asked();
        assert_eq!(known.revision(), revision + 2);
        let world = Of::World.told(known.answer(later + Duration::from_millis(300)));
        assert_eq!(world.photo, Some(photo(true)));
        known.keep_photo(None, later);
        assert_eq!(known.revision(), revision + 3);
        assert_eq!(Of::World.told(known.answer(later)).photo, None);
    }

    /// A renewal is sent (its age is new) but is no change of who is known:
    /// the change's time stays the last change's.
    #[test]
    fn a_renewal_is_sent_but_is_no_change() {
        let mut known = KnownNow::default();
        known.keep(Some("Generated Person"), None, None);
        let changed = known.answer(Instant::now()).changed_us;
        assert!(changed.is_some());
        let revision = known.revision();
        known.renew();
        assert!(known.revision() > revision, "sent again");
        assert_eq!(known.answer(Instant::now()).changed_us, changed);
        known.keep(Some("Generated Person"), None, None);
        assert_eq!(
            known.answer(Instant::now()).changed_us,
            changed,
            "the same name kept again"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
        known.keep(Some("Other Person"), None, None);
        assert!(known.answer(Instant::now()).changed_us > changed);
    }
}
