//! The zero set again on five pretend servos, their shafts turned by a pretend hand.
use super::*;
use crate::inspection::Interest;
use std::{cell::Cell, collections::VecDeque, io, rc::Rc};

/// A lamp as its factory calibration left it: where each joint reads folded, its zero, and its ends.
const READS: [i32; 5] = [2_200, 2_067, 2_047, 1_900, 2_004];
const ZEROS: [i32; 5] = [-661, -1_740, 1_488, -1_765, -383];
const LIMITS: [(u16, u16); 5] = [
    (818, 3_270),
    (0, 4_095),
    (0, 4_095),
    (767, 3_383),
    (778, 2_447),
];
const FOLDED: Folded = Folded {
    home: [2_004, 1_900, 2_200],
    arm: [2_067, 2_047],
};
/// How far a hand can take a joint from the fold: to the ends the factory found, and the elbow only until it is straight.
fn hand_takes(joint: usize) -> (i32, i32) {
    match joint {
        1 => (0, 2_225),
        2 => (0, 1_300),
        _ => {
            let (low, high) = LIMITS[joint];
            (
                i32::from(low) + 20 - READS[joint],
                i32::from(high) - 20 - READS[joint],
            )
        }
    }
}

const fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// One joint taken from one place to another, counted from the fold, between two moments. It stays there.
#[derive(Clone, Copy)]
struct Move {
    from: Duration,
    until: Duration,
    joint: usize,
    to: i32,
}

struct Servos {
    time: Rc<Cell<Duration>>,
    /// Where each shaft is with the lamp folded, before its zero is taken off.
    shafts: [i32; 5],
    zeros: [i32; 5],
    limits: [(u16, u16); 5],
    torque: [u8; 5],
    unlocked: [bool; 5],
    moves: Vec<Move>,
    /// This one says nothing from then on.
    silent: Option<(usize, Duration)>,
    /// Every so many answers one is lost.
    loses: Option<u32>,
    answered: u32,
    /// This one reads that much further from then on.
    jumps: Option<(usize, Duration, i32)>,
    /// This one takes a new zero, and has its old one again when it is read.
    forgets: Option<usize>,
    /// This one doesn't hear what is written to its lock.
    stays_locked: Option<usize>,
    /// Every register written: servo, register, bytes.
    written: Vec<(u8, u8, Vec<u8>)>,
    incoming: VecDeque<u8>,
}

impl Servos {
    /// The factory's lamp, with each joint put back `off` its place on its shaft.
    fn off(off: [i32; 5]) -> Self {
        Self {
            time: Rc::new(Cell::new(Duration::ZERO)),
            shafts: std::array::from_fn(|at| READS[at] + ZEROS[at] + off[at]),
            zeros: ZEROS,
            limits: LIMITS,
            torque: [1; 5],
            unlocked: [false; 5],
            moves: Vec::new(),
            silent: None,
            loses: None,
            answered: 0,
            jumps: None,
            forgets: None,
            stays_locked: None,
            written: Vec::new(),
            incoming: VecDeque::new(),
        }
    }

    /// Its body has let go of all five.
    fn limp(mut self) -> Self {
        self.torque = [0; 5];
        self
    }

    fn hand(&self, joint: usize) -> i32 {
        let now = self.time.get();
        let mut at = 0;
        for step in self.moves.iter().filter(|step| step.joint == joint) {
            if now >= step.until {
                at = step.to;
            } else if now > step.from {
                let share =
                    (now - step.from).as_secs_f64() / (step.until - step.from).as_secs_f64();
                at += (f64::from(step.to - at) * share) as i32;
            }
        }
        at
    }

    fn reads(&self, joint: usize) -> u16 {
        let jumped = self
            .jumps
            .filter(|(which, from, _)| *which == joint && self.time.get() >= *from)
            .map_or(0, |(_, _, by)| by);
        let count = self.shafts[joint] + self.hand(joint) + jumped - self.zeros[joint];
        count.rem_euclid(4_096) as u16
    }

    fn answer(&mut self, id: u8, data: &[u8]) {
        let joint = usize::from(id) - 1;
        if (self.silent).is_some_and(|(which, from)| which == joint && self.time.get() >= from) {
            return;
        }
        self.answered += 1;
        if (self.loses).is_some_and(|every| self.answered.is_multiple_of(every)) {
            return;
        }
        let mut packet = vec![0xff, 0xff, id, data.len() as u8 + 2, 0];
        packet.extend(data);
        packet.push(checksum(&packet[2..]));
        self.incoming.extend(packet);
    }

    fn registers(&self, joint: usize, register: u8, count: u8) -> Vec<u8> {
        let (low, high) = self.limits[joint];
        match (register, count) {
            (POSITION_REGISTER, 2) => self.reads(joint).to_le_bytes().into(),
            (9, 4) => [low.to_le_bytes(), high.to_le_bytes()].concat(),
            (ZERO_REGISTER, 2 | 3) => {
                let zero = HomingOffset::new(self.zeros[joint]).unwrap();
                let [low, high] = zero.register_word().to_le_bytes();
                vec![low, high, 0][..count.into()].into()
            }
            (LOCK_REGISTER, 1) => vec![u8::from(!self.unlocked[joint])],
            (40, 8) => vec![self.torque[joint], 0, 0, 0, 0, 0, 0, 0],
            other => panic!("a read this must never send: {other:?}"),
        }
    }

    fn write_register(&mut self, id: u8, register: u8, data: &[u8]) {
        let joint = usize::from(id) - 1;
        match (register, data) {
            (40, [0]) => self.torque[joint] = 0,
            (LOCK_REGISTER, [value @ (0 | 1)]) => {
                self.unlocked[joint] = *value == 0;
            }
            (ZERO_REGISTER, [low, high]) => {
                assert!(self.unlocked[joint], "a zero written to a locked servo");
                assert_eq!(self.torque[joint], 0, "and to one that holds");
                let zero = HomingOffset::from_register(u16::from_le_bytes([*low, *high])).unwrap();
                if self.forgets != Some(joint) {
                    self.zeros[joint] = zero.get().into();
                }
            }
            other => panic!("a write this must never send: {other:?}"),
        }
        self.written.push((id, register, data.to_vec()));
    }

    /// The servos whose zero was written, in order.
    fn set(&self) -> Vec<u8> {
        let zeros = self
            .written
            .iter()
            .filter(|(_, at, _)| *at == ZERO_REGISTER);
        zeros.map(|(id, _, _)| *id).collect()
    }
}

impl PortIo for Servos {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        self.time.set(self.time.get() + Duration::from_micros(40));
        if self.incoming.is_empty() {
            return Err(io::ErrorKind::WouldBlock.into());
        }
        let count = bytes.len().min(self.incoming.len());
        for slot in &mut bytes[..count] {
            *slot = self.incoming.pop_front().unwrap();
        }
        Ok(count)
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.time.set(self.time.get() + Duration::from_micros(40));
        assert_eq!(bytes[..2], [0xff, 0xff]);
        let (id, rest) = (bytes[2], &bytes[5..bytes.len() - 1]);
        match bytes[4] {
            0x82 => {
                for id in &rest[2..] {
                    let data = self.registers(usize::from(*id) - 1, rest[0], rest[1]);
                    self.answer(*id, &data);
                }
            }
            0x02 => {
                let data = self.registers(usize::from(id) - 1, rest[0], rest[1]);
                self.answer(id, &data);
            }
            0x03 if rest[0] == LOCK_REGISTER && self.stays_locked == Some(usize::from(id) - 1) => {}
            0x03 => {
                self.write_register(id, rest[0], &rest[1..]);
                self.answer(id, &[]);
            }
            other => panic!("an instruction this must never send: {other:#04x}"),
        }
        Ok(bytes.len())
    }

    fn wait(&mut self, interest: Interest, maximum: Duration) -> io::Result<()> {
        if matches!(interest, Interest::Write) || self.incoming.is_empty() {
            self.time.set(self.time.get() + maximum);
        }
        Ok(())
    }
}

struct Clock {
    time: Rc<Cell<Duration>>,
    stopped_at: Option<Duration>,
}

impl Runtime for Clock {
    fn now(&self) -> Duration {
        self.time.get()
    }
    fn cancelled(&mut self) -> io::Result<bool> {
        Ok(self.stopped_at.is_some_and(|at| self.time.get() >= at))
    }
}

/// `way` on `servos`, with each word said at its moment: how it ended, and every step.
fn runs(servos: &mut Servos, way: Way, words: &[(Duration, Word)]) -> (End, Vec<Said>) {
    runs_after(servos, way, None, words)
}

/// The same, with the arm given into somebody's hands before where it lay at `lay`.
fn runs_after(
    servos: &mut Servos,
    way: Way,
    lay: Option<[u16; 2]>,
    words: &[(Duration, Word)],
) -> (End, Vec<Said>) {
    let time = servos.time.clone();
    let mut clock = Clock {
        time: time.clone(),
        stopped_at: None,
    };
    let mut words: VecDeque<_> = words.iter().copied().collect();
    let mut said = Vec::new();
    let end = run(
        servos,
        &mut clock,
        FOLDED,
        way,
        lay,
        &mut || {
            let due = words.front().is_some_and(|(at, _)| time.get() >= *at);
            due.then(|| words.pop_front().unwrap().1)
        },
        &mut |step| said.push(step),
    );
    (end, said)
}

fn quick(servos: &mut Servos) -> (End, Vec<Said>) {
    runs(servos, Way::Quick, &[])
}

/// The hand of somebody who does it right: from 6 s on each joint to both its ends, 2 s a way, and folded again. When it is
/// folded.
fn rounds(servos: &mut Servos) -> Duration {
    let mut now = Duration::from_secs(6);
    let mut go = |joint: usize, to: i32| {
        let from = now;
        now += Duration::from_secs(2);
        servos.moves.push(Move {
            from,
            until: now,
            joint,
            to,
        });
    };
    for joint in [2, 0, 1, 3, 4] {
        let (low, high) = hand_takes(joint);
        go(joint, high);
        if low != 0 {
            go(joint, low);
        }
    }
    for joint in [0, 3, 4, 1, 2] {
        go(joint, 0);
    }
    now
}

fn why(said: &[Said]) -> &str {
    match said.last() {
        Some(Said::Refused { why, .. }) => why,
        other => panic!("not refused: {other:?}"),
    }
}

/// #13226's customer: the shoulder reads a quarter turn under its fold. Its zero alone is set, the lamp lies let go, and
/// nothing else is written.
#[test]
fn a_joint_a_quarter_turn_off_is_taken_back() {
    for (joint, off) in [(1, -1_010), (1, -1_080), (2, -970), (2, -1_024)] {
        let mut each = [0; 5];
        each[joint] = off;
        let mut servos = Servos::off(each);
        let was = servos.reads(joint);
        let (end, said) = quick(&mut servos);
        assert_eq!(end, End::Set, "{said:?}");
        assert_eq!(i32::from(servos.reads(joint)), READS[joint], "{off}");
        assert_eq!(servos.set(), [joint as u8 + 1]);
        assert_eq!(servos.torque, [0; 5]);
        assert_eq!(servos.unlocked, [false; 5]);
        let name = ["shoulder", "elbow"][joint - 1];
        let now = servos.reads(joint);
        assert_eq!(
            said[0],
            Said::Set {
                joint: name,
                was,
                now
            }
        );
        let Said::Numbers { text } = &said[1] else {
            panic!("{said:?}");
        };
        let set = format!(", {name} set to {}", servos.zeros[joint]);
        assert!(text.starts_with("For support: base 2200 (zero -661), "));
        assert!(text.ends_with(&set), "{text}");
        assert_eq!(said.len(), 2);
    }
}

/// An arm that stands and holds itself keeps its power, and its number, whichever way is asked for: let go, it falls. Nothing
/// is said of a loose arm. One that is limp has nothing to lose, and goes the usual way.
#[test]
fn a_standing_arm_that_holds_itself_keeps_its_power() {
    let cancel = [(Duration::from_secs(30), Word::Cancel)];
    for way in [Way::Quick, Way::ByHand] {
        for up in [
            [0, 900, 700, 0, 0],
            [0, 0, 81, 0, 0],
            [0, 900, -1_024, 0, 0],
        ] {
            for torque in [[1; 5], [0, 1, 0, 0, 0], [0, 0, 1, 0, 0]] {
                let mut servos = Servos::off(up);
                servos.torque = torque;
                let (end, said) = runs(&mut servos, way, &cancel);
                assert_eq!(end, End::Refused, "{way:?} {up:?}");
                assert_eq!(servos.torque, torque, "{way:?} {up:?}: the arm falls");
                assert_eq!(servos.written, []);
                assert!(matches!(
                    &said[..],
                    [Said::Numbers { .. }, Said::Refused { why, loose: false }] if why == STANDS
                ));
            }
            let mut servos = Servos::off(up).limp();
            let (_, said) = runs(&mut servos, way, &cancel);
            assert_ne!(why(&said), STANDS, "{way:?} {up:?}");
        }
    }
}

/// The two numbers a servo doesn't keep, 0 as a new one's and -2,048 as too big, are missed by one.
#[test]
fn a_zero_a_servo_cannot_keep_is_missed_by_one() {
    for (before, after) in [(1_024, 1), (-1_024, -2_047)] {
        let mut servos = Servos::off([0; 5]);
        servos.zeros[1] = before;
        servos.shafts[1] = READS[1] + before - 1_024;
        assert_eq!(quick(&mut servos).0, End::Set);
        assert_eq!(servos.zeros[1], after);
        assert!((i32::from(servos.reads(1)) - READS[1]).abs() <= 1);
    }
}

/// Nothing is written beside torque off when it reads right, or as something else than one arm joint a quarter turn under
/// its fold. As far over it, the arm may just as well stand up.
#[test]
fn the_quick_way_changes_nothing_else() {
    let mut servos = Servos::off([0, 60, -70, 0, 0]);
    let (end, said) = quick(&mut servos);
    assert_eq!(end, End::Right);
    assert_eq!(said.last(), Some(&Said::NothingToDo));
    assert_eq!(servos.set(), [0; 0]);
    for (off, says) in [
        ([0, -500, 0, 0, 0], "a quarter turn off"),
        ([0, 1_024, 0, 0, 0], "a quarter turn off"),
        ([0, 0, 1_024, 0, 0], "a quarter turn off"),
        ([0, -1_024, -1_024, 0, 0], "a quarter turn off"),
        ([0, -1_024, 120, 0, 0], "a quarter turn off"),
        ([0, -1_024, 0, 0, 200], "the head does not lie"),
    ] {
        let mut servos = Servos::off(off).limp();
        let (end, said) = quick(&mut servos);
        assert_eq!(end, End::Refused, "{off:?}");
        assert!(why(&said).contains(says), "{off:?}: {}", why(&said));
        assert!(matches!(
            said.last(),
            Some(Said::Refused { loose: false, .. })
        ));
        assert_eq!(servos.set(), [0; 0]);
    }
}

/// Refused, too: a joint that moves, a servo that says nothing, folded numbers that aren't the factory's, and a stop.
#[test]
fn it_is_refused_while_something_moves_or_is_missing() {
    let mut servos = Servos::off([0, -1_024, 0, 0, 0]);
    servos.moves.push(Move {
        from: Duration::ZERO,
        until: Duration::from_secs(60),
        joint: 3,
        to: 600,
    });
    assert!(why(&quick(&mut servos).1).starts_with("the wrist was moving."));

    let mut servos = Servos::off([0, -1_024, 0, 0, 0]);
    servos.silent = Some((4, Duration::ZERO));
    assert_eq!(
        why(&quick(&mut servos).1),
        "the head servo does not answer."
    );
    assert_eq!(servos.written, []);

    let mut servos = Servos::off([0, -1_024, 0, 0, 0]);
    let own = Folded {
        arm: [2_067, 1_700],
        ..FOLDED
    };
    let mut clock = Clock {
        time: servos.time.clone(),
        stopped_at: None,
    };
    let mut said = Vec::new();
    let mut say = |step| said.push(step);
    let mut none = || None;
    let end = run(
        &mut servos,
        &mut clock,
        own,
        Way::Quick,
        None,
        &mut none,
        &mut say,
    );
    assert_eq!(end, End::Refused);
    clock.stopped_at = Some(Duration::ZERO);
    let end = run(
        &mut servos,
        &mut clock,
        FOLDED,
        Way::Quick,
        None,
        &mut none,
        &mut say,
    );
    assert_eq!(end, End::Refused);
    assert!(said[0] != said[1] && why(&said) == CANCELLED, "{said:?}");
    assert_eq!(servos.set(), [0; 0]);
}

/// An arm that was given into somebody's hands may still be there. The quick way takes it for folded only where it lay then,
/// whatever it reads: until then it counts as loose, and nothing is written.
#[test]
fn an_arm_given_away_before_is_folded_only_where_it_lay() {
    let there = |servos: &Servos| [servos.reads(1), servos.reads(2)];
    for (off, after) in [([0; 5], End::Right), ([0, -1_024, 0, 0, 0], End::Set)] {
        let mut servos = Servos::off(off);
        let lay = there(&servos);
        let (end, said) = runs_after(&mut servos, Way::Quick, Some(lay), &[]);
        assert_eq!(end, after, "{said:?}");
        // The same lamp, its elbow held up; or its shoulder up by a quarter turn, where a wrong zero reads it as folded.
        for lay in [[lay[0], lay[1] - 300], [lay[0] - 1_024, lay[1]]] {
            let mut servos = Servos::off(off);
            let (end, said) = runs_after(&mut servos, Way::Quick, Some(lay), &[]);
            assert_eq!(end, End::Refused);
            assert!(why(&said).contains("is not all the way down"), "{said:?}");
            assert!(matches!(
                said.last(),
                Some(Said::Refused { loose: true, .. })
            ));
            assert_eq!(servos.set(), [0; 0]);
        }
    }
    // Further down than it lay then it is folded as well: what it was given away from hadn't been. A joint raised by more
    // than half a turn reads as lower, too, and isn't.
    let mut servos = Servos::off([0; 5]);
    let [shoulder, elbow] = there(&servos);
    let lay = Some([shoulder + 100, elbow + 100]);
    let (end, said) = runs_after(&mut servos, Way::Quick, lay, &[]);
    assert_eq!(end, End::Right, "{said:?}");
    let mut servos = Servos::off([0; 5]);
    let lay = Some([shoulder + 4_096 - 2_300, elbow]);
    let (end, _) = runs_after(&mut servos, Way::Quick, lay, &[]);
    assert_eq!(end, End::Refused);
    // One that doesn't answer isn't even looked at.
    let mut servos = Servos::off([0; 5]);
    servos.silent = Some((0, Duration::ZERO));
    let (_, said) = runs_after(&mut servos, Way::ByHand, Some([2_067, 2_047]), &[]);
    assert!(matches!(
        said.last(),
        Some(Said::Refused { loose: true, .. })
    ));
}

/// A servo that stays locked would read its new zero right until the power goes: none is written to it.
#[test]
fn a_locked_servo_is_not_written_to() {
    let mut servos = Servos::off([0, -1_024, 0, 0, 0]);
    servos.stays_locked = Some(1);
    let (end, _) = quick(&mut servos);
    assert_eq!(end, End::NotKept);
    assert_eq!(servos.set(), [0; 0]);
}

/// A servo that doesn't keep its new zero has its old one written again, and no body starts on it.
#[test]
fn a_zero_that_is_not_kept_is_put_back() {
    let mut servos = Servos::off([0, -1_024, 0, 0, 0]);
    servos.forgets = Some(1);
    let (end, said) = quick(&mut servos);
    assert_eq!(end, End::NotKept);
    assert!(why(&said).ends_with("has its old one again."), "{said:?}");
    assert_eq!(servos.set(), [2; PUTS as usize + 1]);
    assert_eq!(servos.zeros, ZEROS);
    assert_eq!(servos.unlocked, [false; 5]);
}

/// By hand any joint is set by any angle: the arm by the fold, the others by their ends. Those that read right stay.
#[test]
fn by_hand_every_joint_is_set_that_reads_wrong() {
    for off in [
        [0, 500, 0, 0, 0],
        [0, -300, 1_700, 0, 0],
        [900, 0, 0, -1_200, 700],
        [-2_000, 1_024, 2_040, 1_900, -1_500],
    ] {
        let mut servos = Servos::off(off).limp();
        // The seam is no matter, and neither is an answer lost now and then.
        servos.loses = Some(37);
        let folded = rounds(&mut servos);
        let (end, said) = runs(
            &mut servos,
            Way::ByHand,
            &[(folded + ms(500), Word::Finish)],
        );
        assert_eq!(end, End::Set, "{off:?}: {said:?}");
        for (joint, right) in READS.iter().enumerate() {
            let reads = i32::from(servos.reads(joint));
            assert!((reads - right).abs() <= 25, "{off:?}: {joint} {reads}");
        }
        let wrong: Vec<_> = (1..=5)
            .filter(|id| off[usize::from(*id) - 1] != 0)
            .collect();
        let mut set = servos.set();
        set.sort_unstable();
        assert_eq!(set, wrong);
        let arm = [1, 2].map(|joint| (READS[joint] + off[joint]).rem_euclid(4_096) as u16);
        assert_eq!(said[..2], [Said::LetsGo { arm }, Said::Loose]);
        let done: Vec<_> = (said.iter())
            .filter_map(|step| match step {
                Said::Done { joint, .. } => Some(*joint),
                _ => None,
            })
            .collect();
        assert_eq!(done, ["elbow", "base", "shoulder", "wrist", "head"]);
        assert!(said.contains(&Said::AllDone));
        assert!(!said.iter().any(|step| matches!(step, Said::Again { .. })));
    }
}

/// All right already: every joint is moved, and nothing is written.
#[test]
fn by_hand_nothing_is_set_that_reads_right() {
    let mut servos = Servos::off([0; 5]);
    let folded = rounds(&mut servos);
    let (end, said) = runs(&mut servos, Way::ByHand, &[(folded, Word::Finish)]);
    assert_eq!((end, said.last()), (End::Right, Some(&Said::NothingToDo)));
    assert_eq!(servos.set(), [0; 0]);
}

/// Finished too soon, it says what is missing and goes on: a joint not moved yet, something that still moves, the arm not
/// folded as before, the base to one side. Put right, it is set all the same.
#[test]
fn by_hand_a_finish_too_soon_says_what_is_missing() {
    let mut servos = Servos::off([0, 500, 0, 0, 0]).limp();
    let folded = rounds(&mut servos);
    let from = Duration::from_secs;
    let mut go = |at: u64, joint: usize, to: i32| {
        servos.moves.push(Move {
            from: folded + from(at),
            until: folded + from(at + 2),
            joint,
            to,
        });
    };
    // The elbow left half up, then folded; the base turned aside, then straight.
    go(0, 2, 200);
    go(20, 2, 0);
    go(30, 0, 400);
    go(50, 0, 0);
    let words = [
        (from(11), Word::Finish),
        (folded, Word::Finish),
        (folded + from(10), Word::Finish),
        (folded + from(40), Word::Finish),
        (folded + from(60), Word::Finish),
    ];
    let (end, said) = runs(&mut servos, Way::ByHand, &words);
    assert_eq!(end, End::Set, "{said:?}");
    let again: Vec<_> = (said.iter())
        .filter_map(|step| match step {
            Said::Again { why, joint, left } => Some((*why, joint.clone(), left.clone())),
            _ => None,
        })
        .collect();
    let left = vec!["base", "shoulder", "wrist", "head"];
    assert_eq!(
        again,
        [
            (Again::NotDone, vec![], left),
            (Again::Moving, vec![], vec![]),
            (Again::NotFolded, vec!["elbow"], vec![]),
            (Again::NotStraight, vec!["base"], vec![]),
        ]
    );
    assert_eq!(i32::from(servos.reads(1)), READS[1]);
}

/// All the way down is the lower of the two rests: an arm that lay higher at the start, or that a hand folds a little less
/// well at the end, reads as right as it is.
#[test]
fn by_hand_the_lower_rest_is_the_fold() {
    // Where the arm lies at the start and at the end over its fold, and what is off besides: the zeros are set by that alone.
    for (start, end, off) in [
        (300, 0, 0),
        (70, 60, 0),
        (0, 75, 0),
        (300, 0, 500),
        (10, 70, 1_024),
    ] {
        let mut servos = Servos::off([0, off + start, off + start, 0, 0]).limp();
        let folded = rounds(&mut servos);
        for joint in [1, 2] {
            servos.moves.push(Move {
                from: folded,
                until: folded + Duration::from_secs(1),
                joint,
                to: end - start,
            });
        }
        let words = [(folded + Duration::from_secs(2), Word::Finish)];
        let (end_of_it, said) = runs(&mut servos, Way::ByHand, &words);
        if off == 0 {
            assert_eq!(end_of_it, End::Right, "{start} {end}: {said:?}");
            assert_eq!(servos.set(), [0; 0]);
        } else {
            assert_eq!(end_of_it, End::Set, "{start} {end}: {said:?}");
            for joint in [1, 2] {
                let over = i32::from(servos.reads(joint)) - READS[joint];
                assert_eq!(over, end - start.min(end), "{start} {end}");
            }
        }
    }
}

/// Refused by hand, nothing is written and the arm counts as loose: taken back, folded elsewhere five times, a servo gone,
/// a number that jumps, nobody there.
#[test]
fn by_hand_a_refusal_leaves_the_arm_loose() {
    let refused = |servos: &mut Servos, words: &[(Duration, Word)], says: &str| {
        let (end, said) = runs(servos, Way::ByHand, words);
        assert_eq!(end, End::Refused, "{said:?}");
        assert!(why(&said).contains(says), "{}", why(&said));
        assert!(matches!(
            said.last(),
            Some(Said::Refused { loose: true, .. })
        ));
        assert!(matches!(said[said.len() - 2], Said::Numbers { .. }));
        assert_eq!(servos.set(), [0; 0]);
        said
    };
    let from = Duration::from_secs;
    let mut servos = Servos::off([0, 500, 0, 0, 0]).limp();
    refused(&mut servos, &[(from(20), Word::Cancel)], CANCELLED);

    let mut servos = Servos::off([0, 500, 0, 0, 0]).limp();
    let folded = rounds(&mut servos);
    servos.moves.push(Move {
        from: folded,
        until: folded + from(1),
        joint: 1,
        to: 164,
    });
    let words = [2, 10, 20, 30, 40].map(|at| (folded + from(at), Word::Finish));
    let said = refused(&mut servos, &words, "the shoulder does not come back");
    let again = said
        .iter()
        .filter(|step| matches!(step, Said::Again { .. }));
    assert_eq!(again.count(), 4);

    let mut servos = Servos::off([0; 5]);
    rounds(&mut servos);
    servos.silent = Some((1, from(12)));
    refused(&mut servos, &[], "the shoulder servo stopped answering");

    let mut servos = Servos::off([0; 5]);
    rounds(&mut servos);
    servos.jumps = Some((2, from(9), 1_500));
    refused(&mut servos, &[], "the number of the elbow jumped");

    // `cancel` counts before a `finish` that waits with it.
    let mut servos = Servos::off([0, 500, 0, 0, 0]).limp();
    let folded = rounds(&mut servos);
    let both = [(folded, Word::Finish), (folded, Word::Cancel)];
    refused(&mut servos, &both, CANCELLED);

    // The first reminder after 25 s, then ever more seldom, until the time is up.
    let mut servos = Servos::off([0; 5]);
    let said = refused(&mut servos, &[], "the time is up.");
    let reminders = said
        .iter()
        .filter(|step| matches!(step, Said::Waiting { .. }));
    assert_eq!(reminders.count(), 6);
}

/// Every joint done and nobody there: what is still to do is said again and again, or whoever follows it takes it for gone.
#[test]
fn by_hand_the_last_word_is_said_again() {
    let mut servos = Servos::off([0; 5]);
    let folded = rounds(&mut servos);
    let (_, said) = runs(&mut servos, Way::ByHand, &[]);
    assert_eq!(why(&said), "the time is up.");
    let done = said.iter().filter(|step| **step == Said::AllDone).count();
    assert_eq!(done, 7);
    // What a finish found wrong stands as long as nobody is at it.
    let mut servos = Servos::off([0; 5]);
    rounds(&mut servos);
    servos.moves.push(Move {
        from: folded,
        until: folded + Duration::from_secs(1),
        joint: 0,
        to: 400,
    });
    let words = [(folded + Duration::from_secs(2), Word::Finish)];
    let (_, said) = runs(&mut servos, Way::ByHand, &words);
    let aside = Said::Again {
        why: Again::NotStraight,
        joint: vec!["base"],
        left: vec![],
    };
    assert_eq!(said.iter().filter(|step| **step == aside).count(), 7);
}

/// Taken back before the word, an arm that lies where it lay was in nobody's hands: the body may start again. Lifted before
/// the word, it may still be up.
#[test]
fn by_hand_an_arm_taken_too_early_is_loose() {
    let ends = |lifted: Option<(Duration, Duration)>, words: &[(Duration, Word)]| {
        let mut servos = Servos::off([0; 5]);
        servos.moves.extend(lifted.map(|(from, until)| Move {
            from,
            until,
            joint: 2,
            to: 400,
        }));
        let (_, said) = runs(&mut servos, Way::ByHand, words);
        assert!(!said.contains(&Said::Loose), "{said:?}");
        assert!(matches!(said[0], Said::LetsGo { .. }));
        match said.last() {
            Some(Said::Refused { why, loose }) => (why.clone(), *loose),
            other => panic!("{other:?}"),
        }
    };
    let cancel = [(ms(1_000), Word::Cancel)];
    assert_eq!(ends(None, &cancel), (CANCELLED.into(), false));
    // Lifted and held still, and lifted all the while.
    let early = Some((ms(500), ms(1_200)));
    assert_eq!(ends(early, &cancel), (CANCELLED.into(), true));
    let (why, loose) = ends(Some((ms(2_500), ms(4_500))), &[]);
    assert!(why.starts_with("the elbow was moving."), "{why}");
    assert!(loose);
}

/// Somebody who keeps moving a joint that is done has the last word again, too, before it is taken for gone.
#[test]
fn by_hand_nobody_waits_longer_than_the_app_does() {
    let mut servos = Servos::off([0; 5]);
    let folded = rounds(&mut servos);
    let from = |seconds: u64| folded + Duration::from_secs(seconds);
    for step in 0..40 {
        servos.moves.push(Move {
            from: from(20 * step),
            until: from(20 * step + 1),
            joint: 0,
            to: if step % 2 == 0 { 200 } else { 0 },
        });
    }
    let time = servos.time.clone();
    let mut clock = Clock {
        time: time.clone(),
        stopped_at: None,
    };
    let mut at = Vec::new();
    let mut say = |step: Said| {
        if step == Said::AllDone {
            at.push(time.get());
        }
    };
    let mut none = || None;
    let way = Way::ByHand;
    run(
        &mut servos,
        &mut clock,
        FOLDED,
        way,
        None,
        &mut none,
        &mut say,
    );
    assert!(at.len() >= 4, "{at:?}");
    let longest = at.windows(2).map(|pair| pair[1] - pair[0]).max().unwrap();
    assert!(longest <= REMIND_MOST + Duration::from_secs(1), "{at:?}");
}

/// Both ends off to one side, by far more here than there: which of the two is wrong isn't guessed at. Ends that were never
/// stored, neither.
#[test]
fn by_hand_ends_that_do_not_fit_are_refused() {
    let mut servos = Servos::off([0; 5]);
    let folded = rounds(&mut servos);
    for step in servos.moves.iter_mut().filter(|step| step.joint == 0) {
        step.to += match step.to {
            0 => 0,
            1.. => 600,
            _ => 200,
        };
    }
    let (end, said) = runs(&mut servos, Way::ByHand, &[(folded, Word::Finish)]);
    assert_eq!(end, End::Refused);
    assert!(
        why(&said).starts_with("the two ends of the base"),
        "{said:?}"
    );

    let mut servos = Servos::off([0; 5]);
    servos.limits[3] = (0, 4_095);
    let (_, said) = runs(&mut servos, Way::ByHand, &[]);
    assert!(why(&said).contains("not stored in this lamp"), "{said:?}");
}

/// The words the app reads, to the letter (`arm.calibrate.start`).
#[test]
fn each_step_is_said_as_the_app_reads_it() {
    let said = |step: Said| serde_json::to_string(&step).unwrap();
    let arm = [1_057, 2_049];
    assert_eq!(
        said(Said::LetsGo { arm }),
        r#"{"event":"lets_go","arm":[1057,2049]}"#
    );
    assert_eq!(said(Said::Loose), r#"{"event":"loose"}"#);
    assert_eq!(said(Said::AllDone), r#"{"event":"all_done"}"#);
    assert_eq!(said(Said::NothingToDo), r#"{"event":"nothing_to_do"}"#);
    let left = vec!["wrist", "head"];
    assert_eq!(
        said(Said::Done {
            joint: "base",
            left: left.clone()
        }),
        r#"{"event":"done","joint":"base","left":["wrist","head"]}"#
    );
    let again = |why, joint, left| said(Said::Again { why, joint, left });
    assert_eq!(
        again(Again::NotDone, vec![], left),
        r#"{"event":"again","why":"not_done","left":["wrist","head"]}"#
    );
    assert_eq!(
        again(Again::NotStraight, vec!["base"], vec![]),
        r#"{"event":"again","why":"not_straight","joint":["base"]}"#
    );
    assert_eq!(
        said(Said::Refused {
            why: CANCELLED.into(),
            loose: true
        }),
        r#"{"event":"refused","why":"cancelled.","loose":true}"#
    );
}
